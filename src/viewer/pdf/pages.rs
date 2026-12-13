//! The pages of a PDF for the comic reader (docs/plans/viewer-pdf.md, stage
//! 2): a PDF is one more source of pages there, as a ZIP or a RAR is, so its
//! pages turn, show two side by side, go to the width of the screen and are
//! remembered as a comic's are. Each page is drawn by the PDF process at the
//! size it shows at; asked whole (to enlarge it), at the most pixels allowed.

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use super::client::{self, Failure, Pdf};
use super::protocol::{MAX_PIXELS, MAX_SCALE, MAX_SIDE, Refusal, Region, Render};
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

/// The end of what Autoview says of a PDF whose first page it does not
/// show: V does.
pub const PDF_IN_V: &str = "V shows it as a PDF";

/// The time Autoview gives a PDF to open, and then to draw its first page
/// (decision 2 of docs/plans/viewer-pdf.md).
pub const COVER_TIME: Duration = Duration::from_secs(2);

/// The largest PDF Autoview opens: the cursor passes over files, and the
/// process reads the whole file.
pub const COVER_FILE: u64 = 128 << 20;

/// The memory of the process of Autoview.
const COVER_MEMORY: u64 = 512 << 20;

/// The first page of the PDF at `path`, small, for Autoview: `keep` pixels
/// on its longest side, `pixels` at most, each step within [`COVER_TIME`].
/// `None` when it was left behind (the cursor went on).
pub fn cover(
    path: &Path,
    keep: u32,
    pixels: u64,
    stop: &AtomicBool,
) -> Option<Result<(image::Info, image::Picture), String>> {
    if std::fs::metadata(path).is_ok_and(|m| m.len() > COVER_FILE) {
        return Some(Err(format!(
            "A PDF over {} MiB is not drawn here: {PDF_IN_V}",
            COVER_FILE >> 20
        )));
    }
    let settings = client::Settings {
        memory: COVER_MEMORY,
        open_time: COVER_TIME,
    };
    let mut pdf = match Pdf::open(path, "", settings, stop) {
        Ok(pdf) => pdf,
        Err(Failure::Cancelled) => return None,
        Err(Failure::Refused(Refusal::Password)) => {
            return Some(Err(format!("A PDF with a password: {PDF_IN_V}")));
        }
        Err(Failure::TooLong) => {
            return Some(Err(format!(
                "The PDF took too long to open here: {PDF_IN_V}"
            )));
        }
        Err(failure) => return Some(Err(open_failure(&failure))),
    };
    let count = pdf.pages().len();
    let Some(&size) = pdf.pages().first() else {
        return Some(Err("No pages in this PDF".into()));
    };
    let (scale, original) = scale(size, None, keep, false);
    let (w, h) = (f64::from(size.0.max(1.0)), f64::from(size.1.max(1.0)));
    let within = (pixels as f64 / (w * h)).sqrt() as f32;
    let render = Render {
        page: 0,
        scale: scale.min(within),
        turns: 0,
        region: None,
        max_pixels: pixels.min(MAX_PIXELS),
    };
    match pdf.render(&render, COVER_TIME, stop) {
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
        Err(failure) => {
            let pages = if count == 1 { "page" } else { "pages" };
            Some(Err(format!(
                "A PDF of {count} {pages}; its first could not be drawn here ({failure}): {PDF_IN_V}"
            )))
        }
    }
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
    let mut largest = (MAX_PIXELS as f64 / (w * h))
        .sqrt()
        .min(f64::from(MAX_SCALE))
        .min(side / w.max(h))
        // A pixel of the page each way, at least: a hostile size cannot
        // make it nothing.
        .max(1.0 / w.min(h));
    // The process rounds each side, at the scale as it goes in the request
    // (an `f32`): 4898.98 pixels a side of a page of 1000 points became
    // 4899, and 4899 squared is over the ceiling, so the page was refused.
    // A little smaller until it fits, rounded.
    let fits = |scale: f64| {
        let s = f64::from(scale as f32);
        (w * s).round() * (h * s).round() <= MAX_PIXELS as f64
    };
    for _ in 0..64 {
        if fits(largest) {
            break;
        }
        largest *= 0.9999;
    }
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

/// How the pages of a PDF are shown, besides the zoom (stage 3): turned by
/// quarter turns clockwise (`>` and `<`), with the white margins cut (`X`),
/// and with the colors turned over (`N`, night).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct View {
    pub turns: u8,
    pub crop: bool,
    pub night: bool,
}

/// A part of a page, from 0 to 1 across and down: left, top, right, bottom.
pub type Part = (f64, f64, f64, f64);

/// The side, in pixels, of the small drawing the margins are found on.
const CROP_SIDE: f64 = 300.0;

/// What is left of the margin around the ink, from 0 to 1 of the page: the
/// text does not touch the edge of the screen.
const CROP_ROOM: f64 = 0.02;

/// A pixel is ink when one of its colors is under this (the page is drawn
/// on white; anti-aliasing leaves near-white pixels at the edges).
const INK: u8 = 230;

/// Where the ink is on a page drawn as `rgba` (`width` x `height`, on
/// white), with [`CROP_ROOM`] around it: `None` on a blank page.
pub fn ink_part(rgba: &[u8], width: u32, height: u32) -> Option<Part> {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 || rgba.len() < w * h * 4 {
        return None;
    }
    let ink = |x: usize, y: usize| {
        let at = (y * w + x) * 4;
        rgba[at..at + 3].iter().any(|&c| c < INK)
    };
    let rows: Vec<usize> = (0..h).filter(|&y| (0..w).any(|x| ink(x, y))).collect();
    let (&top, &bottom) = (rows.first()?, rows.last()?);
    let left = (0..w).find(|&x| (top..=bottom).any(|y| ink(x, y)))?;
    let right = (0..w).rev().find(|&x| (top..=bottom).any(|y| ink(x, y)))?;
    let (fw, fh) = (w as f64, h as f64);
    Some((
        (left as f64 / fw - CROP_ROOM).max(0.0),
        (top as f64 / fh - CROP_ROOM).max(0.0),
        ((right + 1) as f64 / fw + CROP_ROOM).min(1.0),
        ((bottom + 1) as f64 / fh + CROP_ROOM).min(1.0),
    ))
}

/// `part` of a page as it is once the page turns `turns` quarters
/// clockwise.
pub fn turn_part(part: Part, turns: u8) -> Part {
    let (x0, y0, x1, y1) = part;
    match turns % 4 {
        1 => (1.0 - y1, x0, 1.0 - y0, x1),
        2 => (1.0 - x1, 1.0 - y1, 1.0 - x0, 1.0 - y0),
        3 => (y0, 1.0 - x1, y1, 1.0 - x0),
        _ => part,
    }
}

/// What the thread that reads the pages of a PDF learns once a page: where
/// its ink is (for `X`) and its links.
#[derive(Default)]
pub struct Cache {
    crops: HashMap<usize, Part>,
    links: HashMap<usize, Vec<super::protocol::Link>>,
}

/// The links of page `index`, asked once. None when they could not be read:
/// the page shows without them.
fn links_of<'a>(
    pdf: &mut Pdf,
    links: &'a mut HashMap<usize, Vec<super::protocol::Link>>,
    index: usize,
    stop: &AtomicBool,
) -> &'a [super::protocol::Link] {
    links.entry(index).or_insert_with(|| {
        u32::try_from(index)
            .ok()
            .and_then(|page| pdf.links(page, stop).ok())
            .unwrap_or_default()
    })
}

/// The links of a page as they fall on its picture: turned with it, and
/// within the part of it drawn. Those outside it are left out.
pub fn place_links(
    links: &[super::protocol::Link],
    turns: u8,
    part: Option<Part>,
) -> Vec<image::Link> {
    use super::protocol::Target;
    links
        .iter()
        .filter_map(|l| {
            let area = place(l.area, turns, part)?;
            let to = match &l.target {
                Target::Page { page, down } => image::LinkTo::Page {
                    index: *page as usize,
                    down: down.map(f64::from),
                },
                Target::Uri(uri) => image::LinkTo::Uri(uri.clone()),
                Target::Other(kind) => image::LinkTo::Other(kind.clone()),
            };
            Some(image::Link { area, to })
        })
        .collect()
}

/// A box of the page as drawn (with its `/Rotate`) where it falls on its
/// picture: turned with it, and within the part of it drawn. `None` when it
/// falls outside.
fn place(area: (f32, f32, f32, f32), turns: u8, part: Option<Part>) -> Option<Part> {
    let (x0, y0, x1, y1) = area;
    let area = turn_part(
        (f64::from(x0), f64::from(y0), f64::from(x1), f64::from(y1)),
        turns,
    );
    let area = match part {
        None => area,
        Some((px0, py0, px1, py1)) => {
            let (w, h) = ((px1 - px0).max(1e-9), (py1 - py0).max(1e-9));
            (
                (area.0 - px0) / w,
                (area.1 - py0) / h,
                (area.2 - px0) / w,
                (area.3 - py0) / h,
            )
        }
    };
    (area.2 > 0.0 && area.3 > 0.0 && area.0 < 1.0 && area.1 < 1.0).then_some(area)
}

/// The color a match is marked with, and how much of it goes over the page.
const MARK: [u8; 3] = [255, 200, 0];
const MARK_ALPHA: u32 = 110;

/// Paints `marks` (boxes of the page as drawn) over a picture of `width` x
/// `height`, in translucent yellow, where they fall on it.
pub(crate) fn paint_marks(
    rgba: &mut [u8],
    width: u32,
    height: u32,
    marks: &[(f32, f32, f32, f32)],
    turns: u8,
    part: Option<Part>,
) {
    let (w, h) = (f64::from(width), f64::from(height));
    for mark in marks {
        let Some((x0, y0, x1, y1)) = place(*mark, turns, part) else {
            continue;
        };
        let px = |v: f64, of: f64| (v * of).clamp(0.0, of) as u32;
        let (left, right) = (px(x0, w), px(x1, w).max(px(x0, w) + 1).min(width));
        let (top, bottom) = (px(y0, h), px(y1, h).max(px(y0, h) + 1).min(height));
        for y in top..bottom {
            for x in left..right {
                let at = ((y * width + x) * 4) as usize;
                for (c, m) in rgba[at..at + 3].iter_mut().zip(MARK) {
                    *c = ((u32::from(*c) * (255 - MARK_ALPHA) + u32::from(m) * MARK_ALPHA) / 255)
                        as u8;
                }
            }
        }
    }
}

/// Where the ink is on page `index`, the page not turned: drawn small once
/// and kept in `crops` (by the thread that reads the pages). `None` when it
/// could not be drawn (Esc, or a failure, which the page itself will say).
fn crop_of(
    pdf: &mut Pdf,
    crops: &mut HashMap<usize, Part>,
    index: usize,
    size: (f32, f32),
    stop: &AtomicBool,
) -> Option<Part> {
    if let Some(part) = crops.get(&index) {
        return Some(*part);
    }
    let longest = f64::from(size.0.max(size.1).max(1.0));
    let render = Render {
        page: u32::try_from(index).ok()?,
        scale: (CROP_SIDE / longest) as f32,
        turns: 0,
        region: None,
        max_pixels: MAX_PIXELS,
    };
    let small = pdf.render(&render, client::DRAW_TIME, stop).ok()?;
    let part = ink_part(&small.rgba, small.width, small.height).unwrap_or((0.0, 0.0, 1.0, 1.0));
    crops.insert(index, part);
    Some(part)
}

/// Draws page `index` (from 0) of `size` points as `view` says, the size it
/// shows at (see [`scale`]), or whole to enlarge it: the picture, and what
/// the header says of it. `None` when it was left behind (Esc, or the page
/// turned).
#[allow(clippy::too_many_arguments)]
pub fn read(
    pdf: &mut Pdf,
    cache: &mut Cache,
    index: usize,
    view: View,
    marks: &[(f32, f32, f32, f32)],
    fit: Option<(u32, u32)>,
    keep: u32,
    whole: bool,
    stop: &AtomicBool,
) -> Option<Result<(image::Info, image::Picture), String>> {
    let size = *pdf.pages().get(index)?;
    let turned = if view.turns % 2 == 1 {
        (size.1, size.0)
    } else {
        size
    };
    let part = if view.crop {
        crop_of(pdf, &mut cache.crops, index, size, stop).map(|p| turn_part(p, view.turns))
    } else {
        None
    };
    let (pw, ph) = part.map_or((1.0, 1.0), |(x0, y0, x1, y1)| (x1 - x0, y1 - y0));
    let shown = (
        (f64::from(turned.0) * pw) as f32,
        (f64::from(turned.1) * ph) as f32,
    );
    let (scale, original) = scale(shown, fit, keep, whole);
    let region = part.map(|(x0, y0, _, _)| Region {
        x: (x0 * f64::from(turned.0) * f64::from(scale)).round() as u32,
        y: (y0 * f64::from(turned.1) * f64::from(scale)).round() as u32,
        width: (f64::from(shown.0) * f64::from(scale)).round().max(1.0) as u32,
        height: (f64::from(shown.1) * f64::from(scale)).round().max(1.0) as u32,
    });
    let render = Render {
        page: u32::try_from(index).ok()?,
        scale,
        turns: view.turns % 4,
        region,
        max_pixels: MAX_PIXELS,
    };
    match pdf.render(&render, client::DRAW_TIME, stop) {
        Ok(mut p) => {
            if view.night {
                night(&mut p.rgba);
            }
            paint_marks(&mut p.rgba, p.width, p.height, marks, view.turns, part);
            let info = image::Info {
                format: image::Format::Pdf,
                width: original.0,
                height: original.1,
                color: "RGB",
                animated: false,
                frames: None,
            };
            let mut picture = image::Picture::from_rgba(p.width, p.height, p.rgba, original)?;
            let links = links_of(pdf, &mut cache.links, index, stop);
            picture.set_links(place_links(links, view.turns, part));
            Some(Ok((info, picture)))
        }
        Err(Failure::Cancelled) => None,
        Err(failure) => Some(Err(format!("This page could not be drawn: {failure}"))),
    }
}

/// The colors turned over: white paper goes black and black ink light, for
/// reading in the dark. The images of the page turn too, as in other
/// readers.
pub fn night(rgba: &mut [u8]) {
    for pixel in rgba.as_chunks_mut::<4>().0 {
        for c in &mut pixel[..3] {
            *c = 255 - *c;
        }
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

    /// A white page of `w` x `h` with ink at the pixels given.
    fn page(w: u32, h: u32, ink: &[(u32, u32)]) -> Vec<u8> {
        let mut rgba = vec![255; (w * h * 4) as usize];
        for &(x, y) in ink {
            let at = ((y * w + x) * 4) as usize;
            rgba[at..at + 3].copy_from_slice(&[0, 0, 0]);
        }
        rgba
    }

    #[test]
    fn the_margins_are_where_there_is_no_ink() {
        let near = |a: Part, b: Part| {
            (a.0 - b.0).abs() < 1e-9
                && (a.1 - b.1).abs() < 1e-9
                && (a.2 - b.2).abs() < 1e-9
                && (a.3 - b.3).abs() < 1e-9
        };
        // Ink from (20, 30) to (79, 59) of 100 x 100, with 2% around it.
        let rgba = page(100, 100, &[(20, 30), (79, 59), (50, 45)]);
        let part = ink_part(&rgba, 100, 100).unwrap();
        assert!(near(part, (0.18, 0.28, 0.82, 0.62)), "{part:?}");
        // Near white (anti-aliasing at an edge) is not ink.
        let mut faint = page(10, 10, &[]);
        faint[..3].copy_from_slice(&[240, 240, 240]);
        assert_eq!(ink_part(&faint, 10, 10), None);
        // At the edges: no room past the page.
        let part = ink_part(&page(10, 10, &[(0, 0), (9, 9)]), 10, 10).unwrap();
        assert!(near(part, (0.0, 0.0, 1.0, 1.0)), "{part:?}");
        // Short bytes: nothing.
        assert_eq!(ink_part(&[0; 8], 10, 10), None);
    }

    #[test]
    fn a_part_turns_with_the_page() {
        let part = (0.1, 0.2, 0.3, 0.6);
        // A quarter turn clockwise: the top left goes to the top right.
        assert_eq!(turn_part(part, 1), (0.4, 0.1, 0.8, 0.3));
        let back = (0..4).fold(part, |p, _| turn_part(p, 1));
        assert!((back.0 - part.0).abs() < 1e-9 && (back.3 - part.3).abs() < 1e-9);
        for turns in 0..4 {
            let a = (0..turns).fold(part, |p, _| turn_part(p, 1));
            let b = turn_part(part, turns);
            assert!(
                (a.0 - b.0).abs() < 1e-9 && (a.2 - b.2).abs() < 1e-9,
                "{turns}"
            );
        }
    }

    #[test]
    fn links_turn_with_the_page_and_fall_on_the_part_drawn() {
        use super::super::protocol::{Link, Target};
        let links = [
            Link {
                area: (0.0, 0.5, 0.2, 1.0),
                target: Target::Page {
                    page: 2,
                    down: None,
                },
            },
            Link {
                area: (0.9, 0.0, 1.0, 0.1),
                target: Target::Uri("u".into()),
            },
        ];
        let areas =
            |placed: Vec<image::Link>| -> Vec<Part> { placed.iter().map(|l| l.area).collect() };
        let same = |a: Part, b: Part| {
            [(a.0, b.0), (a.1, b.1), (a.2, b.2), (a.3, b.3)]
                .iter()
                .all(|(x, y)| (x - y).abs() < 1e-6)
        };
        let placed = areas(place_links(&links, 0, None));
        assert!(same(placed[0], (0.0, 0.5, 0.2, 1.0)) && same(placed[1], (0.9, 0.0, 1.0, 0.1)));
        // A quarter turn: the bottom left goes to the top left.
        let turned = areas(place_links(&links, 1, None));
        assert!((turned[0].0 - 0.0).abs() < 1e-6 && (turned[0].3 - 0.2).abs() < 1e-6);
        // The left half drawn: the first is twice as wide; the second, in
        // the right half, is left out.
        let cut = place_links(&links, 0, Some((0.0, 0.0, 0.5, 1.0)));
        assert_eq!(cut.len(), 1);
        assert!((cut[0].area.2 - 0.4).abs() < 1e-6);
        assert_eq!(
            cut[0].to,
            image::LinkTo::Page {
                index: 2,
                down: None
            }
        );
    }

    #[test]
    fn night_turns_the_colors_over_and_keeps_alpha() {
        let mut rgba = vec![255, 255, 255, 255, 0, 10, 200, 255];
        night(&mut rgba);
        assert_eq!(rgba, [0, 0, 0, 255, 255, 245, 55, 255]);
    }

    #[test]
    fn a_page_drawn_whole_keeps_to_the_ceiling_once_rounded() {
        // A square page of 1000 points: whole, 4898.98 pixels a side,
        // rounded by the process to 4899, and 4899 squared is over the
        // ceiling (found in a real PDF, 2026-12-12).
        for size in [
            (1000.0, 1000.0),
            (612.0, 792.0),
            (595.0, 842.0),
            (999.0, 1001.0),
        ] {
            let (s, original) = scale(size, Some((1920, 1080)), 0, true);
            let w = (f64::from(size.0) * f64::from(s)).round() as u64;
            let h = (f64::from(size.1) * f64::from(s)).round() as u64;
            assert!(w * h <= MAX_PIXELS, "{size:?}: {w} x {h}");
            assert!(u64::from(original.0) * u64::from(original.1) <= MAX_PIXELS);
        }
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
