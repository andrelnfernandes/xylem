//! The pages of a PDF for the comic reader (docs/plans/viewer-pdf.md, stage
//! 2): a PDF is one more source of pages there, as a ZIP or a RAR is, so its
//! pages turn, show two side by side, go to the width of the screen and are
//! remembered as a comic's are. Each page is drawn by the PDF process at the
//! size it shows at; asked whole (to enlarge it), at the most pixels allowed.

use std::path::Path;
use std::sync::atomic::AtomicBool;

use super::client::{self, Failure, Pdf};
use super::protocol::{MAX_PIXELS, MAX_SCALE, MAX_SIDE, Refusal, Render};
use crate::viewer::image;

/// How far into the file `%PDF-` may be: the specification lets bytes come
/// before it, and readers look in the first 1024.
pub const HEAD: usize = 1024;

/// Whether `head`, the first bytes of a file, are those of a PDF.
pub fn is_pdf(head: &[u8]) -> bool {
    memchr::memmem::find(&head[..head.len().min(HEAD)], b"%PDF-").is_some()
}

/// Opens the PDF at `path` in its process.
pub fn open(path: &Path, password: &str, stop: &AtomicBool) -> Result<Pdf, Failure> {
    Pdf::open(path, password, client::Settings::default(), stop)
}

/// What went wrong opening it, for the screen.
pub fn open_failure(failure: &Failure) -> String {
    match failure {
        Failure::Refused(Refusal::Invalid) => "Not a PDF that can be read".into(),
        Failure::Refused(Refusal::TooBig) => format!(
            "A PDF over the limit of {} MiB, or of pages",
            super::protocol::MAX_FILE >> 20
        ),
        other => format!("Cannot read this PDF: {other}"),
    }
}

/// The scale a page of `size` points is drawn at, and the size it has whole
/// (the most it is ever drawn at). `fit`, the pixels of the frame it shows
/// in whole; without it (no graphics), `keep` pixels on its longest side;
/// `whole`, the largest it can be.
pub fn scale(
    size: (f32, f32),
    fit: Option<(u32, u32)>,
    keep: u32,
    whole: bool,
) -> (f32, (u32, u32)) {
    let (w, h) = (f64::from(size.0.max(1.0)), f64::from(size.1.max(1.0)));
    let side = f64::from(MAX_SIDE.min(image::MAX_SIDE));
    let largest = (MAX_PIXELS as f64 / (w * h))
        .sqrt()
        .min(f64::from(MAX_SCALE))
        .min(side / w.max(h))
        // A pixel of the page each way, at least: a hostile size cannot
        // make it nothing.
        .max(1.0 / w.min(h));
    let asked = match (whole, fit) {
        (true, _) => largest,
        (false, Some((fw, fh))) => (f64::from(fw) / w).min(f64::from(fh) / h),
        (false, None) => f64::from(keep) / w.max(h),
    };
    let scale = asked.min(largest).max(1.0 / w.min(h));
    // A page too long for the ceilings at a pixel a point is refused by the
    // process; what it would be whole stays within them all the same.
    let original = (
        (w * largest).round().clamp(1.0, side) as u32,
        (h * largest).round().clamp(1.0, side) as u32,
    );
    (scale as f32, original)
}

/// Draws page `index` (from 0) at `scale`: the picture, and what the header
/// says of it. `None` when it was left behind (Esc, or the page turned).
pub fn draw(
    pdf: &mut Pdf,
    index: usize,
    scale: f32,
    original: (u32, u32),
    stop: &AtomicBool,
) -> Option<Result<(image::Info, image::Picture), String>> {
    let render = Render {
        page: u32::try_from(index).ok()?,
        scale,
        turns: 0,
        region: None,
        max_pixels: MAX_PIXELS,
    };
    match pdf.render(&render, client::DRAW_TIME, stop) {
        Ok(p) => {
            let info = image::Info {
                format: image::Format::Pdf,
                width: original.0,
                height: original.1,
                color: "RGB",
                animated: false,
                frames: None,
            };
            let picture = image::Picture::from_rgba(p.width, p.height, p.rgba, original)?;
            Some(Ok((info, picture)))
        }
        Err(Failure::Cancelled) => None,
        Err(failure) => Some(Err(format!("This page could not be drawn: {failure}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pdf_is_told_by_its_first_bytes() {
        assert!(is_pdf(b"%PDF-1.7\n"));
        // Some bytes before it are allowed, within the first 1024.
        let mut late = vec![b' '; 1000];
        late.extend_from_slice(b"%PDF-1.4");
        assert!(is_pdf(&late));
        let mut too_late = vec![b' '; 1024];
        too_late.extend_from_slice(b"%PDF-1.4");
        assert!(!is_pdf(&too_late));
        assert!(!is_pdf(b"%!PS-Adobe"));
        assert!(!is_pdf(b""));
    }

    #[test]
    fn a_page_is_drawn_at_the_size_it_shows_at_and_whole_within_the_ceilings() {
        let a4 = (595.0, 842.0);
        // In a frame of 1000 x 1000 pixels: as tall as it.
        let (s, original) = scale(a4, Some((1000, 1000)), 0, false);
        assert!((f64::from(s) * 842.0 - 1000.0).abs() < 1.0);
        let pixels = u64::from(original.0) * u64::from(original.1);
        assert!(pixels <= MAX_PIXELS && pixels > MAX_PIXELS * 9 / 10);
        // Whole: the size of the original.
        let (s, whole) = scale(a4, Some((1000, 1000)), 0, true);
        assert_eq!(whole, original);
        assert!((f64::from(s) * 842.0 - f64::from(original.1)).abs() < 1.0);
        // Without graphics: `keep` on its longest side.
        let (s, _) = scale(a4, None, 400, false);
        assert!((f64::from(s) * 842.0 - 400.0).abs() < 1.0);
        // A frame larger than the whole page: never more than whole.
        let (s, _) = scale(a4, Some((100_000, 100_000)), 0, false);
        assert!(f64::from(s) * 842.0 <= f64::from(original.1) + 1.0);
    }

    #[test]
    fn a_hostile_page_size_keeps_to_the_ceilings() {
        for size in [
            (1.0, 1.0),
            (14_400.0, 14_400.0),
            (1.0, 14_400.0),
            (0.0, 0.0),
            (1e30, 1e-30),
        ] {
            let (s, original) = scale(size, Some((3840, 2160)), 4096, true);
            assert!(s.is_finite() && s > 0.0, "{size:?}");
            assert!(original.0 <= MAX_SIDE && original.1 <= MAX_SIDE, "{size:?}");
        }
    }
}
