//! Images in the viewer (docs/plans/viewer-images.md): PNG, JPEG, GIF, WebP
//! and BMP, decoded by the `image` crate with only those decoders, all in
//! Rust, and drawn in half blocks.
//!
//! An image file is hostile. The header is read first, and an image with more
//! pixels than the limit is never decoded: the crate holds only the width and
//! the height as strict limits, so the count is checked here. Decoding has no
//! point where it can stop, so it runs on a thread of its own, one at a time
//! in the whole program, and what is kept of it is a small picture.

use std::cell::RefCell;
use std::io::{Cursor, Read};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use ::image::metadata::Orientation;
use ::image::{ColorType, DynamicImage, ImageDecoder, ImageFormat, ImageReader};

/// The formats read, each told by the first bytes of the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Png,
    Jpeg,
    Gif,
    WebP,
    Bmp,
    /// A page of a PDF, drawn by the PDF process (`super::pdf`): never told
    /// by [`detect`] nor decoded here.
    Pdf,
    /// A page of an EPUB, laid out and drawn by the book's process
    /// (`super::typeset`): never told nor decoded here either.
    Book,
}

impl Format {
    pub fn name(self) -> &'static str {
        match self {
            Format::Png => "PNG",
            Format::Jpeg => "JPEG",
            Format::Gif => "GIF",
            Format::WebP => "WebP",
            Format::Bmp => "BMP",
            Format::Pdf => "PDF",
            Format::Book => "EPUB",
        }
    }

    fn decoder(self) -> Option<ImageFormat> {
        Some(match self {
            Format::Png => ImageFormat::Png,
            Format::Jpeg => ImageFormat::Jpeg,
            Format::Gif => ImageFormat::Gif,
            Format::WebP => ImageFormat::WebP,
            Format::Bmp => ImageFormat::Bmp,
            Format::Pdf | Format::Book => return None,
        })
    }
}

/// The format of an image, by its first bytes and never by its name.
pub fn detect(data: &[u8]) -> Option<Format> {
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some(Format::Png)
    } else if data.starts_with(b"\xff\xd8\xff") {
        Some(Format::Jpeg)
    } else if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        Some(Format::Gif)
    } else if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP") {
        Some(Format::WebP)
    } else if data.starts_with(b"BM") {
        // The size of the header that follows, one of those BMP has had.
        let dib = u32::from_le_bytes(data.get(14..18)?.try_into().ok()?);
        matches!(dib, 12 | 40 | 52 | 56 | 64 | 108 | 124).then_some(Format::Bmp)
    } else {
        None
    }
}

/// A PNG whose signature shows it went through a conversion of line ends, as
/// if it were text: what happened to it, in words. The signature holds a CR
/// LF and a lone LF to tell exactly this, and such a file is damaged all
/// through, so nothing reads it as an image any more.
pub fn converted_as_text(data: &[u8]) -> Option<&'static str> {
    if data.starts_with(b"\x89PNG\n\x1a\n") {
        Some("A PNG image damaged as text: each CR LF in it became LF")
    } else if data.starts_with(b"\x89PNG\r\r\n\x1a\r\n") {
        Some("A PNG image damaged as text: each LF in it became CR LF")
    } else {
        None
    }
}

/// What a reading may take.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Bytes of the file.
    pub file: u64,
    /// Pixels of the image: over it, nothing is decoded.
    pub pixels: u64,
    /// Bytes the decoder may ask for.
    pub alloc: u64,
    /// The longest side of the picture kept.
    pub keep: u32,
}

/// With V: 64 million pixels is 256 MiB in RGBA, and holds a photo of 50
/// megapixels.
pub const VIEW: Limits = Limits {
    file: 256 << 20,
    pixels: 64_000_000,
    alloc: 512 << 20,
    keep: KEEP,
};

/// In Autoview, which reads whatever the cursor passes over: 8 million pixels
/// is 32 MiB in RGBA.
pub const AUTOVIEW: Limits = Limits {
    file: 16 << 20,
    pixels: 8_000_000,
    alloc: 64 << 20,
    keep: KEEP,
};

/// The longest side of an image; as `keep`, the whole image is kept.
pub const MAX_SIDE: u32 = 65_535;

/// The longest side of the picture kept for half blocks: more than any screen
/// shows in them, and 4 MiB at most.
const KEEP: u32 = 1024;

/// The longest side of the picture kept for the terminal's graphics, which
/// show each pixel of the screen: 64 MiB at most, while the viewer is open.
pub const KEEP_GRAPHICS: u32 = 4096;

/// How many times a small image grows to fill the frame.
const MAX_GROW: u32 = 16;

/// What the header says of an image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Info {
    pub format: Format,
    pub width: u32,
    pub height: u32,
    /// The kind of color, in words.
    pub color: &'static str,
    /// The image moves, and only its first frame is shown; how many frames it
    /// has, when that is known without decoding them.
    pub animated: bool,
    pub frames: Option<u32>,
}

impl Info {
    /// For the header of the viewer: `PNG 800 x 600, RGBA`.
    pub fn describe(&self) -> String {
        let mut s = format!(
            "{} {} x {}, {}",
            self.format.name(),
            self.width,
            self.height,
            self.color
        );
        match (self.animated, self.frames) {
            (true, Some(n)) => s.push_str(&format!(", frame 1 of {n}")),
            (true, None) => s.push_str(", first frame"),
            _ => {}
        }
        s
    }
}

fn color_name(color: ColorType) -> &'static str {
    match color {
        ColorType::L8 => "gray",
        ColorType::La8 => "gray with alpha",
        ColorType::Rgb8 => "RGB",
        ColorType::Rgba8 => "RGBA",
        ColorType::L16 => "gray, 16 bits",
        ColorType::La16 => "gray with alpha, 16 bits",
        ColorType::Rgb16 => "RGB, 16 bits",
        ColorType::Rgba16 => "RGBA, 16 bits",
        ColorType::Rgb32F => "RGB, floating point",
        ColorType::Rgba32F => "RGBA, floating point",
        _ => "color",
    }
}

/// The frames of a GIF, walking its blocks without decoding any; `None` when
/// the file ends or goes wrong before its trailer. Bounded by the bytes.
fn gif_frames(data: &[u8]) -> Option<u32> {
    let table = |flags: u8| {
        if flags & 0x80 != 0 {
            3usize << ((flags & 7) + 1)
        } else {
            0
        }
    };
    let mut at = 13 + table(*data.get(10)?);
    let mut frames = 0u32;
    // Skips data sub-blocks, each with its length before it, up to the empty one.
    let skip = |mut at: usize| loop {
        let len = *data.get(at)? as usize;
        at += 1 + len;
        if len == 0 {
            return Some(at);
        }
    };
    loop {
        match *data.get(at)? {
            0x3b => return Some(frames),
            0x21 => at = skip(at + 2)?,
            0x2c => {
                frames = frames.saturating_add(1);
                let flags = *data.get(at + 9)?;
                // The descriptor, the local color table, the code size.
                at = skip(at + 10 + table(flags) + 1)?;
            }
            _ => return None,
        }
    }
}

/// A WebP that says in its header that it is animated.
fn webp_animated(data: &[u8]) -> bool {
    data.get(12..16) == Some(b"VP8X") && data.get(20).is_some_and(|flags| flags & 0x02 != 0)
}

/// A part of a picture, in its own pixels: left, top, width and height.
pub type Part = (u32, u32, u32, u32);

/// A frame (its cells and the background), the part of the picture shown in
/// it and at what size (`None`: the whole picture, fitted), and the result.
/// A picture made smaller beforehand: its size and its pixels in RGBA.
type Prepared = ((u32, u32), Vec<u8>);

type LastFit = (u16, u16, [u8; 3], Option<(Part, (u32, u32))>, Arc<Fitted>);

/// What of a picture the viewer shows: how large, and around which point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// Pixels of the screen for each pixel of the image; `None` fits the
    /// whole picture to the frame.
    pub scale: Option<f64>,
    /// The point of the picture in the middle of the frame, each from 0 to 1.
    pub center: (f64, f64),
    /// With no `scale`: the picture as wide as the frame, its height going
    /// past it (W in a comic). The scale follows the frame as it changes.
    pub width: bool,
    /// Only this part of the picture shows, from 0 to 1 (left, top, right,
    /// bottom): a part picked with the mouse, with nothing of the page
    /// around it.
    pub bounds: Option<(f64, f64, f64, f64)>,
}

impl Default for View {
    fn default() -> Self {
        View {
            scale: None,
            center: (0.5, 0.5),
            width: false,
            bounds: None,
        }
    }
}

impl View {
    /// The picture is not fitted whole: enlarged, or as wide as the frame.
    pub fn enlarged(&self) -> bool {
        self.scale.is_some() || self.width
    }
}

/// The scale that fits a whole picture of `original` pixels in a frame of
/// half blocks of `frame` pixels: a picture smaller than the frame grows by a
/// whole number of times, a larger one shrinks by its proportion.
pub fn blocks_fit(original: (u32, u32), frame: (u32, u32)) -> f64 {
    if original.0 == 0 || original.1 == 0 {
        return 1.0;
    }
    if original.0 <= frame.0 && original.1 <= frame.1 {
        let grow = (frame.0 / original.0).min(frame.1 / original.1);
        return f64::from(grow.clamp(1, MAX_GROW));
    }
    (f64::from(frame.0) / f64::from(original.0)).min(f64::from(frame.1) / f64::from(original.1))
}

/// The most a picture is enlarged: pixels of the screen for one of the image.
pub const MAX_SCALE: f64 = 16.0;

/// What a frame shows of a picture under a [`View`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shown {
    /// The part of the picture kept that shows, in its pixels.
    pub part: Part,
    /// Its size on the frame, in pixels of the frame.
    pub out: (u32, u32),
    /// Pixels of the frame for each pixel of the image as it was in the file.
    pub scale: f64,
    /// The scale that fits the whole picture in the frame.
    pub fit: f64,
    /// The point in the middle, kept inside the picture.
    pub center: (f64, f64),
    /// How much of the width and of the height shows, from 0 to 1.
    pub span: (f64, f64),
}

/// Places a picture in a frame of `frame` pixels. `original` is its size in
/// the file and `kept` the size of the picture kept, which may be smaller;
/// `fit` is the scale that shows it whole. The part that shows never leaves
/// the picture: at an edge, the point in the middle moves back in.
pub fn layout(
    original: (u32, u32),
    kept: (u32, u32),
    frame: (u32, u32),
    fit: f64,
    view: View,
) -> Option<Shown> {
    if original.0 == 0 || original.1 == 0 || kept.0 == 0 || kept.1 == 0 {
        return None;
    }
    if frame.0 == 0 || frame.1 == 0 || !fit.is_finite() || fit <= 0.0 {
        return None;
    }
    let scale = match view.scale {
        Some(s) if s.is_finite() && s > 0.0 => s.min(MAX_SCALE),
        _ if view.width => (f64::from(frame.0) / f64::from(original.0)).min(MAX_SCALE),
        _ => fit,
    };
    // The part that may show: the bounds, sane, or the whole picture.
    let (lo, hi) = match view.bounds {
        Some((x0, y0, x1, y1))
            if [x0, y0, x1, y1].iter().all(|v| v.is_finite()) && x0 < x1 && y0 < y1 =>
        {
            (
                (x0.clamp(0.0, 1.0), y0.clamp(0.0, 1.0)),
                (x1.clamp(0.0, 1.0), y1.clamp(0.0, 1.0)),
            )
        }
        _ => ((0.0, 0.0), (1.0, 1.0)),
    };
    let axis = |size: u32, kept: u32, room: u32, center: f64, lo: f64, hi: f64| {
        let size_f = f64::from(size);
        let (first, last) = (
            lo * size_f,
            (hi * size_f).max(lo * size_f + 1.0).min(size_f),
        );
        // Pixels of the image that fit across the frame at this scale.
        let seen = (f64::from(room) / scale).min(last - first);
        let center = if center.is_finite() { center } else { 0.5 };
        // Never `clamp`: rounding can leave `last - seen` a hair under
        // `first`, and `clamp` panics on that.
        let start = (center * size_f - seen / 2.0).min(last - seen).max(first);
        let out = ((seen * scale).round() as u32).clamp(1, room);
        // The same part, in the pixels of the picture kept.
        let k = f64::from(kept) / size_f;
        let from = ((start * k).floor() as u32).min(kept - 1);
        let len = ((seen * k).ceil() as u32).clamp(1, kept - from);
        let middle = (start + seen / 2.0) / size_f;
        (from, len, out, middle, seen / size_f)
    };
    let (x, w, out_w, cx, span_x) = axis(original.0, kept.0, frame.0, view.center.0, lo.0, hi.0);
    let (y, h, out_h, cy, span_y) = axis(original.1, kept.1, frame.1, view.center.1, lo.1, hi.1);
    Some(Shown {
        part: (x, y, w, h),
        out: (out_w, out_h),
        scale,
        fit,
        center: (cx, cy),
        span: (span_x, span_y),
    })
}

/// The least part of a side of the picture a part picked with the mouse
/// takes, from 0 to 1: a smaller one is made this large, around its middle.
pub const MIN_PICK: f64 = 0.01;

/// A point of a frame of `frame` pixels, `at`, as a point of the picture from
/// 0 to 1 on each side, when the frame shows what `shown` says, in its
/// middle. A point off the picture is taken to its nearest edge.
pub fn picture_point(shown: &Shown, frame: (u32, u32), at: (f64, f64)) -> (f64, f64) {
    let axis = |frame: u32, out: u32, center: f64, span: f64, at: f64| {
        let out = f64::from(out.max(1));
        let start = (f64::from(frame) - out) / 2.0;
        let along = ((at - start) / out).clamp(0.0, 1.0);
        (center - span / 2.0 + along * span).clamp(0.0, 1.0)
    };
    (
        axis(frame.0, shown.out.0, shown.center.0, shown.span.0, at.0),
        axis(frame.1, shown.out.1, shown.center.1, shown.span.1, at.1),
    )
}

/// The view that shows the part of the picture between the corners `a` and
/// `b` (each from 0 to 1, in any order), and nothing around it, whole in a
/// frame of `frame` pixels: as large as it fits, without stretching it, in
/// the middle. The whole picture, or nearly, gives the whole picture.
pub fn framing(
    a: (f64, f64),
    b: (f64, f64),
    original: (u32, u32),
    frame: (u32, u32),
    fit: f64,
) -> View {
    let side = |a: f64, b: f64| {
        let (lo, hi) = (a.min(b).clamp(0.0, 1.0), a.max(b).clamp(0.0, 1.0));
        let len = (hi - lo).max(MIN_PICK);
        let middle = ((lo + hi) / 2.0).min(1.0 - len / 2.0).max(len / 2.0);
        (middle, len)
    };
    let (cx, w) = side(a.0, b.0);
    let (cy, h) = side(a.1, b.1);
    let bounds = (cx - w / 2.0, cy - h / 2.0, cx + w / 2.0, cy + h / 2.0);
    let scale = (f64::from(frame.0) / (w * f64::from(original.0.max(1))))
        .min(f64::from(frame.1) / (h * f64::from(original.1.max(1))))
        .min(MAX_SCALE);
    let whole = w >= 1.0 - MIN_PICK && h >= 1.0 - MIN_PICK;
    if !scale.is_finite() || whole {
        return View::default();
    }
    let scale = scale.max(fit);
    View {
        scale: Some(scale),
        center: (cx, cy),
        width: false,
        bounds: Some(bounds),
    }
}

/// An image made small enough for any screen, kept to be drawn.
pub struct Picture {
    width: u32,
    height: u32,
    /// Four bytes a pixel, row by row.
    rgba: Vec<u8>,
    /// The last frame it was fitted to.
    fitted: RefCell<Option<LastFit>>,
    /// The whole picture made smaller beforehand, in the thread that read
    /// it, for the size the screen will ask (see [`Picture::prepare`]).
    prepared: RefCell<Option<Prepared>>,
    /// Parts of it found by whoever read it, from 0 to 1 (left, top, right,
    /// bottom): the panels of a page of a comic, in the order they are read.
    parts: Vec<(f64, f64, f64, f64)>,
    /// The same parts in the order of a page read from right to left.
    parts_rtl: Vec<(f64, f64, f64, f64)>,
    /// Two pages joined (see [`Picture::join`]): where the left one ends,
    /// from 0 to 1 across.
    spine: Option<f64>,
    /// The links on it (a page of a PDF), from 0 to 1 like the parts.
    links: Vec<Link>,
    /// Tells this picture from any other the program made.
    serial: u64,
    /// The size of the image in the file, the right way up: this picture may
    /// be a smaller copy of it.
    original: (u32, u32),
}

impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Picture({} x {})", self.width, self.height)
    }
}

/// A link on a picture of a page: where it is (left, top, right, bottom,
/// from 0 to 1) and where it leads.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub area: (f64, f64, f64, f64),
    pub to: LinkTo,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LinkTo {
    /// A page of the same document (from 0), and how far down it.
    Page { index: usize, down: Option<f64> },
    /// An address outside, as the file says it (shown, never opened).
    Uri(String),
    /// Any other action, by its kind (shown, never done).
    Other(String),
    /// A call of a note of a book, by the part and fragment of the note; the
    /// page it is on, to go to when its text is not known.
    Note {
        call: String,
        part: String,
        fragment: String,
        page: Option<usize>,
    },
    /// A place of a book not in its pages.
    Nowhere,
}

/// A picture fitted to a frame of cells: each cell shows two pixels, one over
/// the other.
#[derive(Debug, PartialEq, Eq)]
pub struct Fitted {
    /// The first cell, from the corner of the frame, and the cells taken.
    pub x: u16,
    pub y: u16,
    pub cols: u16,
    pub rows: u16,
    /// `cols` by `rows * 2` pixels; `None` where the picture is transparent,
    /// or has no pixel (the row under an odd height).
    pixels: Vec<Option<[u8; 3]>>,
}

impl Fitted {
    /// The upper and the lower pixel of a cell: `None` shows what is behind
    /// the picture.
    pub fn cell(&self, col: u16, row: u16) -> (Option<[u8; 3]>, Option<[u8; 3]>) {
        let at = |line: usize| self.pixels[line * self.cols as usize + col as usize];
        (at(row as usize * 2), at(row as usize * 2 + 1))
    }
}

impl Picture {
    fn new(width: u32, height: u32, rgba: Vec<u8>, original: (u32, u32)) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Picture {
            width,
            height,
            rgba,
            fitted: RefCell::new(None),
            prepared: RefCell::new(None),
            parts: Vec::new(),
            parts_rtl: Vec::new(),
            spine: None,
            links: Vec::new(),
            serial: NEXT.fetch_add(1, Ordering::Relaxed),
            original,
        }
    }

    /// A picture of pixels made elsewhere (a page of a PDF): RGBA, four
    /// bytes a pixel, row by row. `original` is the size it would have whole.
    /// `None` when the bytes are not that many.
    pub fn from_rgba(
        width: u32,
        height: u32,
        rgba: Vec<u8>,
        original: (u32, u32),
    ) -> Option<Picture> {
        let len = u64::from(width) * u64::from(height) * 4;
        (width > 0 && height > 0 && rgba.len() as u64 == len)
            .then(|| Picture::new(width, height, rgba, original))
    }

    pub fn set_links(&mut self, links: Vec<Link>) {
        self.links = links;
    }

    pub fn links(&self) -> &[Link] {
        &self.links
    }

    /// The link at a point of the picture (from 0 to 1): the smallest of
    /// those over it, as links nest.
    pub fn link_at(&self, point: (f64, f64)) -> Option<&LinkTo> {
        self.links
            .iter()
            .filter(|l| {
                let (x0, y0, x1, y1) = l.area;
                (x0..=x1).contains(&point.0) && (y0..=y1).contains(&point.1)
            })
            .min_by(|a, b| {
                let size = |l: &Link| (l.area.2 - l.area.0) * (l.area.3 - l.area.1);
                size(a).total_cmp(&size(b))
            })
            .map(|l| &l.to)
    }

    /// The size of the image in the file, the right way up.
    pub fn original(&self) -> (u32, u32) {
        self.original
    }

    /// This picture is a smaller copy of the image in the file.
    pub fn reduced(&self) -> bool {
        self.width < self.original.0 || self.height < self.original.1
    }

    /// The pixels of `part` in RGBA at `out` pixels: each one the mean of
    /// those it stands for when the part is made smaller, and a square of
    /// one pixel when it is made larger, so an enlarged image shows its
    /// pixels as they are.
    pub fn sample(&self, part: Part, out: (u32, u32)) -> Vec<u8> {
        let (px, py, pw, ph) = part;
        let (ow, oh) = (out.0 as usize, out.1 as usize);
        let mut pixels = vec![0u8; ow * oh * 4];
        let inside = pw > 0
            && ph > 0
            && u64::from(px) + u64::from(pw) <= u64::from(self.width)
            && u64::from(py) + u64::from(ph) <= u64::from(self.height);
        if !inside || ow == 0 || oh == 0 {
            return pixels;
        }
        // The columns of the part each column of the result stands for.
        let spans = |len: u32, out: usize| -> Vec<(u32, u32)> {
            (0..out as u64)
                .map(|i| {
                    let from = (i * u64::from(len) / out as u64) as u32;
                    let to = ((i + 1) * u64::from(len)).div_ceil(out as u64) as u32;
                    (from, to.clamp(from + 1, len))
                })
                .collect()
        };
        let (cols, rows) = (spans(pw, ow), spans(ph, oh));
        let width = self.width as usize;
        for (y, &(y0, y1)) in rows.iter().enumerate() {
            for (x, &(x0, x1)) in cols.iter().enumerate() {
                // The light of each color (see `light_table`), weighed by its
                // alpha, so that a transparent pixel does not darken its
                // neighbors.
                let (mut sum, mut alpha) = ([0u64; 3], 0u64);
                for sy in y0..y1 {
                    let row = (py + sy) as usize * width;
                    for sx in x0..x1 {
                        let at = (row + (px + sx) as usize) * 4;
                        let a = u64::from(self.rgba[at + 3]);
                        for (i, total) in sum.iter_mut().enumerate() {
                            *total += u64::from(light(self.rgba[at + i])) * a;
                        }
                        alpha += a;
                    }
                }
                let n = u64::from(y1 - y0) * u64::from(x1 - x0);
                let to = (y * ow + x) * 4;
                // All transparent: nothing to weigh, and the pixel stays so.
                for (i, total) in sum.iter().enumerate() {
                    let mean = (total + alpha / 2).checked_div(alpha);
                    pixels[to + i] = mean.map_or(0, |light| level(light as u32));
                }
                pixels[to + 3] = ((alpha + n / 2) / n) as u8;
            }
        }
        pixels
    }

    /// A part of the picture in a frame of `cols` by `rows` cells, in half
    /// blocks: `out` pixels of it (two to a cell, one over the other), in the
    /// middle of the frame. What is transparent is left out; what is partly
    /// so is mixed with `bg`.
    pub fn fit_part(
        &self,
        cols: u16,
        rows: u16,
        bg: [u8; 3],
        part: Part,
        out: (u32, u32),
    ) -> Arc<Fitted> {
        let key = Some((part, out));
        if let Some((c, r, b, k, fitted)) = &*self.fitted.borrow()
            && (*c, *r, *b, *k) == (cols, rows, bg, key)
        {
            return fitted.clone();
        }
        let (w, h) = (out.0.min(u32::from(cols)), out.1.min(u32::from(rows) * 2));
        let rgba = self.sample(part, (w, h));
        let out_rows = h.div_ceil(2);
        let mut pixels = vec![None; (w * out_rows * 2) as usize];
        for (i, p) in rgba.as_chunks::<4>().0.iter().enumerate() {
            let a = u32::from(p[3]);
            if a > 0 {
                pixels[i] = Some([0, 1, 2].map(|c| {
                    ((u32::from(p[c]) * a + u32::from(bg[c]) * (255 - a) + 127) / 255) as u8
                }));
            }
        }
        let fitted = Arc::new(Fitted {
            x: ((u32::from(cols) - w) / 2) as u16,
            y: ((u32::from(rows) - out_rows) / 2) as u16,
            cols: w as u16,
            rows: out_rows as u16,
            pixels,
        });
        *self.fitted.borrow_mut() = Some((cols, rows, bg, key, fitted.clone()));
        fitted
    }

    /// Its pixels in RGBA on a canvas of `frame` pixels, for a place of
    /// whole cells: the picture in the middle, as large as fits with its
    /// proportions, never more than `grow` times its size; around it, nothing.
    pub fn boxed(&self, frame: (u32, u32), grow: f64) -> Vec<u8> {
        let (fw, fh) = (frame.0 as usize, frame.1 as usize);
        let mut canvas = vec![0u8; fw * fh * 4];
        if self.width == 0 || self.height == 0 || fw == 0 || fh == 0 {
            return canvas;
        }
        let scale = (f64::from(frame.0) / f64::from(self.width))
            .min(f64::from(frame.1) / f64::from(self.height))
            .min(grow.max(0.0));
        let w = ((f64::from(self.width) * scale).round() as u32).clamp(1, frame.0);
        let h = ((f64::from(self.height) * scale).round() as u32).clamp(1, frame.1);
        let pixels = self.scaled(w, h);
        let (w, h) = (w as usize, h as usize);
        let (x, y) = ((fw - w) / 2, (fh - h) / 2);
        for row in 0..h {
            let from = row * w * 4;
            let to = ((y + row) * fw + x) * 4;
            canvas[to..to + w * 4].copy_from_slice(&pixels[from..from + w * 4]);
        }
        canvas
    }

    /// Whether the picture is ink on paper: dark marks, with no color, on a
    /// ground that is light or lets the screen through (a formula, a glyph).
    /// Such a picture can be drawn in the color of the text around it.
    pub fn is_ink(&self) -> bool {
        const LIGHT: u32 = 200;
        const DARK: u32 = 128;
        const GRAY: u8 = 24;
        const SEEN: u8 = 16;
        let (pixels, _) = self.rgba.as_chunks::<4>();
        if pixels.is_empty() || self.width == 0 || self.height == 0 {
            return false;
        }
        let luma = |p: &[u8; 4]| {
            (u32::from(p[0]) * 299 + u32::from(p[1]) * 587 + u32::from(p[2]) * 114) / 1000
        };
        // The ground, by the corners.
        let (w, h) = (self.width as usize, self.height as usize);
        let corners = [0, w - 1, (h - 1) * w, h * w - 1];
        let ground = corners.iter().all(|&i| {
            pixels
                .get(i)
                .is_some_and(|p| p[3] < SEEN || luma(p) >= LIGHT)
        });
        let mut dark = false;
        let gray = pixels.iter().filter(|p| p[3] >= SEEN).all(|p| {
            dark |= luma(p) < DARK;
            p[0].abs_diff(p[1])
                .max(p[1].abs_diff(p[2]))
                .max(p[0].abs_diff(p[2]))
                <= GRAY
        });
        ground && gray && dark
    }

    /// As [`boxed`](Self::boxed), with the picture as ink of the color `ink`:
    /// each pixel as opaque as it is dark, so the light ground lets the
    /// screen through. For a picture that [`is_ink`](Self::is_ink).
    pub fn boxed_ink(&self, frame: (u32, u32), grow: f64, ink: [u8; 3]) -> Vec<u8> {
        let mut canvas = self.boxed(frame, grow);
        let (pixels, _) = canvas.as_chunks_mut::<4>();
        for p in pixels {
            let luma =
                (u32::from(p[0]) * 299 + u32::from(p[1]) * 587 + u32::from(p[2]) * 114) / 1000;
            let alpha = (255 - luma.min(255)) * u32::from(p[3]) / 255;
            *p = [ink[0], ink[1], ink[2], alpha as u8];
        }
        canvas
    }

    /// A number no other picture has.
    pub fn serial(&self) -> u64 {
        self.serial
    }

    /// Its pixels in RGBA, four bytes each, row by row.
    pub(crate) fn into_rgba(self) -> Vec<u8> {
        self.rgba
    }

    /// Its size in pixels, as it is kept.
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Its pixels in RGBA at `width` by `height`, for the terminal's
    /// graphics: as they are at its own size, else resampled.
    /// The parts found in it (see [`Picture::set_parts`]).
    pub fn parts(&self) -> &[(f64, f64, f64, f64)] {
        &self.parts
    }

    /// Where the left page ends, from 0 to 1 across, in two pages joined.
    pub fn spine(&self) -> Option<f64> {
        self.spine
    }

    /// The parts found, from left to right (`ltr`) and from right to left
    /// (`rtl`, the same ones in the order a manga is read).
    #[cfg(test)]
    pub fn set_parts(&mut self, parts: Vec<(f64, f64, f64, f64)>) {
        self.parts_rtl = parts.clone();
        self.parts = parts;
    }

    pub fn set_parts_both(
        &mut self,
        ltr: Vec<(f64, f64, f64, f64)>,
        rtl: Vec<(f64, f64, f64, f64)>,
    ) {
        self.parts = ltr;
        self.parts_rtl = rtl;
    }

    /// The parts found, in the order of a page read from right to left.
    pub fn parts_rtl(&self) -> &[(f64, f64, f64, f64)] {
        &self.parts_rtl
    }

    /// The picture at most `side` pixels a side, in RGBA, and its size: to
    /// look at it, not to show it. Made by the image crate's own code, built
    /// optimized even in a debug build (see `scaled`).
    pub fn small(&self, side: u32) -> Option<(Vec<u8>, u32, u32)> {
        let image = ::image::RgbaImage::from_raw(self.width, self.height, self.rgba.clone())?;
        let image = ::image::DynamicImage::ImageRgba8(image);
        let small = if self.width > side || self.height > side {
            image.thumbnail(side, side)
        } else {
            image
        };
        let (w, h) = (small.width(), small.height());
        Some((small.into_rgba8().into_raw(), w, h))
    }

    /// Makes the whole picture `size` pixels beforehand, so that
    /// [`Picture::scaled`] gives it at once when the screen asks that size.
    pub fn prepare(&self, size: (u32, u32)) {
        if size != (self.width, self.height) && size.0 > 0 && size.1 > 0 {
            let rgba = self.scaled(size.0, size.1);
            *self.prepared.borrow_mut() = Some((size, rgba));
        }
    }

    /// Whether the picture was made `size` pixels beforehand.
    #[cfg(test)]
    pub fn prepared(&self) -> Option<(u32, u32)> {
        self.prepared.borrow().as_ref().map(|(size, _)| *size)
    }

    pub fn scaled(&self, width: u32, height: u32) -> Vec<u8> {
        if (width, height) == (self.width, self.height) {
            return self.rgba.clone();
        }
        if let Some((size, rgba)) = &*self.prepared.borrow()
            && *size == (width, height)
        {
            return rgba.clone();
        }
        resample(&self.rgba, (self.width, self.height), (width, height))
    }

    /// Its pixels at `size`, for joining it to another: as they are, or the
    /// copy made beforehand when it is of that size or larger (much less to
    /// resample than the whole page), else resampled from the whole.
    fn pixels_at(&self, size: (u32, u32)) -> std::borrow::Cow<'_, [u8]> {
        use std::borrow::Cow;
        if size == (self.width, self.height) {
            return Cow::Borrowed(&self.rgba);
        }
        if let Some((at, rgba)) = &*self.prepared.borrow()
            && at.0 >= size.0
            && at.1 >= size.1
        {
            return Cow::Owned(if *at == size {
                rgba.clone()
            } else {
                resample(rgba, *at, size)
            });
        }
        Cow::Owned(resample(&self.rgba, (self.width, self.height), size))
    }

    /// Two pages side by side, as one picture, at the same height and each
    /// with its proportions: the taller one is made as high as the other.
    /// At `size` pixels when it is given (the size it shows at, made from
    /// the copies made beforehand), else at the pixels the pages have, within
    /// `most` pixels. Its parts are those of the left page and then those of
    /// the right one; a page with none is one part, the whole page.
    pub fn join(left: &Picture, right: &Picture, size: Option<(u32, u32)>, most: u64) -> Picture {
        let original = joined_original(left.original, right.original);
        // The share of the left page in the width.
        let share = f64::from(width_at(left.original, original.1)) / f64::from(original.0);
        let (width, height) = size.unwrap_or_else(|| {
            let height = left.height.min(right.height).max(1);
            let mut wide = width_at(left.original, height) + width_at(right.original, height);
            let mut high = height;
            let pixels = u64::from(wide) * u64::from(high);
            if pixels > most {
                let f = (most as f64 / pixels as f64).sqrt();
                high = ((f64::from(high) * f) as u32).max(1);
                wide = width_at(left.original, high) + width_at(right.original, high);
            }
            (wide, high)
        });
        let (width, height) = (width.max(2), height.max(1));
        let left_w = ((f64::from(width) * share).round() as u32).clamp(1, width - 1);
        let right_w = width - left_w;
        let (a, b) = (
            left.pixels_at((left_w, height)),
            right.pixels_at((right_w, height)),
        );
        let (lw, rw) = (left_w as usize * 4, right_w as usize * 4);
        let mut rgba = Vec::with_capacity((lw + rw) * height as usize);
        for row in 0..height as usize {
            rgba.extend_from_slice(&a[row * lw..(row + 1) * lw]);
            rgba.extend_from_slice(&b[row * rw..(row + 1) * rw]);
        }
        let mut joined = Picture::new(width, height, rgba, original);
        joined.spine = Some(share);
        // A page whose panels were not found (art that runs to its edges,
        // with no gutters across it) is one panel, the whole page: `]` goes
        // through it too, and does not leap to the other page.
        let whole = [(0.0, 0.0, 1.0, 1.0)];
        let or_whole = |parts: &[(f64, f64, f64, f64)]| -> Vec<(f64, f64, f64, f64)> {
            if parts.is_empty() {
                whole.to_vec()
            } else {
                parts.to_vec()
            }
        };
        let on_left = |parts: Vec<(f64, f64, f64, f64)>| {
            parts
                .into_iter()
                .map(|(x0, y0, x1, y1)| (x0 * share, y0, x1 * share, y1))
                .collect::<Vec<_>>()
        };
        let on_right = |parts: Vec<(f64, f64, f64, f64)>| {
            let x = |v: f64| share + v * (1.0 - share);
            parts
                .into_iter()
                .map(|(x0, y0, x1, y1)| (x(x0), y0, x(x1), y1))
                .collect::<Vec<_>>()
        };
        // From left to right: the left page, then the right one; from right
        // to left: the right page first, each in its own order.
        joined.parts = on_left(or_whole(&left.parts));
        joined.parts.extend(on_right(or_whole(&right.parts)));
        joined.parts_rtl = on_right(or_whole(&right.parts_rtl));
        joined.parts_rtl.extend(on_left(or_whole(&left.parts_rtl)));
        // The links of the two pages, where each went.
        let with = |links: &[Link], areas: Vec<(f64, f64, f64, f64)>| {
            links
                .iter()
                .zip(areas)
                .map(|(l, area)| Link {
                    area,
                    to: l.to.clone(),
                })
                .collect::<Vec<_>>()
        };
        let areas = |links: &[Link]| links.iter().map(|l| l.area).collect::<Vec<_>>();
        joined.links = with(&left.links, on_left(areas(&left.links)));
        joined
            .links
            .extend(with(&right.links, on_right(areas(&right.links))));
        joined
    }

    /// One pixel over the background `bg`, by its alpha, and that alpha.
    fn over(&self, x: u32, y: u32, bg: [u8; 3]) -> ([u32; 3], u32) {
        let at = (y as usize * self.width as usize + x as usize) * 4;
        let p = &self.rgba[at..at + 4];
        let a = u32::from(p[3]);
        let color =
            [0, 1, 2].map(|i| (u32::from(p[i]) * a + u32::from(bg[i]) * (255 - a) + 127) / 255);
        (color, a)
    }

    /// The picture fitted to a frame of `cols` by `rows` cells, whole and with
    /// its proportions, in the middle of it. A picture smaller than the frame
    /// grows by a whole number of times, each pixel a square; a larger one
    /// shrinks, each pixel shown the mean of those it stands for. What is
    /// transparent is left out, for the screen behind it to show; what is
    /// partly so is mixed with `bg`, the color of that screen when it is
    /// known.
    pub fn fit(&self, cols: u16, rows: u16, bg: [u8; 3]) -> Arc<Fitted> {
        if let Some((c, r, b, None, fitted)) = &*self.fitted.borrow()
            && (*c, *r, *b) == (cols, rows, bg)
        {
            return fitted.clone();
        }
        let fitted = Arc::new(self.fit_now(cols, rows, bg));
        *self.fitted.borrow_mut() = Some((cols, rows, bg, None, fitted.clone()));
        fitted
    }

    fn fit_now(&self, cols: u16, rows: u16, bg: [u8; 3]) -> Fitted {
        let (room_w, room_h) = (u32::from(cols), u32::from(rows) * 2);
        if room_w == 0 || room_h == 0 || self.width == 0 || self.height == 0 {
            return Fitted {
                x: 0,
                y: 0,
                cols: 0,
                rows: 0,
                pixels: Vec::new(),
            };
        }
        let (w, h) = if self.width <= room_w && self.height <= room_h {
            let grow = (room_w / self.width)
                .min(room_h / self.height)
                .clamp(1, MAX_GROW);
            (self.width * grow, self.height * grow)
        } else {
            // The side that fills the frame, and the other by the proportion.
            let (sw, sh) = (u64::from(self.width), u64::from(self.height));
            let (rw, rh) = (u64::from(room_w), u64::from(room_h));
            if sw * rh >= sh * rw {
                (room_w, ((sh * rw + sw / 2) / sw).clamp(1, rh) as u32)
            } else {
                (((sw * rh + sh / 2) / sh).clamp(1, rw) as u32, room_h)
            }
        };
        let out_rows = h.div_ceil(2);
        let mut pixels = vec![None; (w * out_rows * 2) as usize];
        for y in 0..h {
            // The source rows this row stands for: at least one.
            let y0 = (u64::from(y) * u64::from(self.height) / u64::from(h)) as u32;
            let y1 = ((u64::from(y + 1) * u64::from(self.height)).div_ceil(u64::from(h)) as u32)
                .clamp(y0 + 1, self.height);
            for x in 0..w {
                let x0 = (u64::from(x) * u64::from(self.width) / u64::from(w)) as u32;
                let x1 = ((u64::from(x + 1) * u64::from(self.width)).div_ceil(u64::from(w)) as u32)
                    .clamp(x0 + 1, self.width);
                let (mut sum, mut alpha) = ([0u64; 3], 0u32);
                for sy in y0..y1 {
                    for sx in x0..x1 {
                        let (p, a) = self.over(sx, sy, bg);
                        for i in 0..3 {
                            sum[i] += u64::from(light(p[i] as u8));
                        }
                        alpha += a;
                    }
                }
                let n = (y1 - y0) * (x1 - x0);
                if alpha > 0 {
                    pixels[(y * w + x) as usize] =
                        Some(sum.map(|s| level(((s + u64::from(n) / 2) / u64::from(n)) as u32)));
                }
            }
        }
        Fitted {
            x: ((room_w - w) / 2) as u16,
            y: ((u32::from(rows) - out_rows) / 2) as u16,
            cols: w as u16,
            rows: out_rows as u16,
            pixels,
        }
    }
}

/// The light of each level of a channel, from 0 to 65535. A level is not a
/// measure of light (sRGB): level 128 gives a fifth of the light of 255, not
/// half. The mean of several pixels is taken of their light, as the eye
/// takes it of a picture seen from afar: taken of the levels, a thin dark
/// line on white comes out too dark, and a thin light one on black too
/// faint (a chessboard of black and white made half the size is the gray
/// 188, not 128).
fn light_table() -> &'static [u16; 256] {
    static TABLE: std::sync::OnceLock<[u16; 256]> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        std::array::from_fn(|level| {
            let v = level as f64 / 255.0;
            let light = if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            };
            (light * 65535.0).round() as u16
        })
    })
}

/// The light of a level (see [`light_table`]).
pub(crate) fn light(level: u8) -> u32 {
    u32::from(light_table()[usize::from(level)])
}

/// The level whose light is nearest to `light`: a level comes back as
/// itself.
pub(crate) fn level(light: u32) -> u8 {
    let table = light_table();
    let above = table.partition_point(|l| u32::from(*l) < light).min(255);
    let below = above.saturating_sub(1);
    let far = |i: usize| u32::from(table[i]).abs_diff(light);
    (if far(below) <= far(above) {
        below
    } else {
        above
    }) as u8
}

/// The width of an image of `size` made `height` high, with its proportions.
fn width_at(size: (u32, u32), height: u32) -> u32 {
    let w = u64::from(size.0) * u64::from(height) / u64::from(size.1.max(1));
    (w as u32).max(1)
}

/// The size of two pages of `left` and `right` pixels side by side, at the
/// height of the lower one (see [`Picture::join`]).
pub fn joined_original(left: (u32, u32), right: (u32, u32)) -> (u32, u32) {
    let height = left.1.min(right.1).max(1);
    (width_at(left, height) + width_at(right, height), height)
}

/// `rgba`, of `from` pixels, at `to` pixels.
fn resample(rgba: &[u8], from: (u32, u32), to: (u32, u32)) -> Vec<u8> {
    let (width, height) = to;
    let filter = ::image::imageops::FilterType::CatmullRom;
    let blank = || vec![0; width as usize * height as usize * 4];
    // In a debug build, the resizing of `DynamicImage`, which the image
    // crate builds optimized (Cargo.toml): the generic one would be built
    // here, unoptimized, and took 5 s for a page of 3840 x 5373. It needs
    // the pixels copied.
    #[cfg(debug_assertions)]
    {
        let Some(image) = ::image::RgbaImage::from_raw(from.0, from.1, rgba.to_vec()) else {
            return blank();
        };
        let image = ::image::DynamicImage::ImageRgba8(image);
        image
            .resize_exact(width, height, filter)
            .into_rgba8()
            .into_raw()
    }
    // Optimized, the pixels are lent, never copied: a page of a comic is
    // tens of MiB.
    #[cfg(not(debug_assertions))]
    {
        let Some(image) =
            ::image::ImageBuffer::<::image::Rgba<u8>, &[u8]>::from_raw(from.0, from.1, rgba)
        else {
            return blank();
        };
        ::image::imageops::resize(&image, width, height, filter).into_raw()
    }
}

/// Where the bytes of an image are.
pub enum Source {
    Bytes(Vec<u8>),
    File(PathBuf),
}

/// What the image crate says went wrong, as plain text: it may quote the file.
fn plain(e: impl std::fmt::Display) -> String {
    e.to_string()
        .chars()
        .filter(|c| c.is_ascii_graphic() || *c == ' ')
        .take(160)
        .collect()
}

/// Decodes `data`: its header first, and its pixels only if they are within
/// `limits`.
/// The size in pixels the header of an image says, from the first bytes of
/// the file (`head`): nothing of the image is decoded. `None` when the bytes
/// are of no image known, the header does not end in them, or it says no
/// pixels or a side over [`MAX_SIDE`].
pub fn size_of(head: &[u8]) -> Option<(u32, u32)> {
    let format = detect(head)?;
    let reader = ImageReader::with_format(Cursor::new(head), format.decoder()?);
    let (width, height) = reader.into_dimensions().ok()?;
    let fits = |side: u32| (1..=MAX_SIDE).contains(&side);
    (fits(width) && fits(height)).then_some((width, height))
}

pub fn decode(data: &[u8], limits: Limits) -> Result<(Info, Picture), String> {
    let format = detect(data).ok_or("Not an image that can be shown")?;
    let name = format.name();
    let decoder = format.decoder().ok_or("Not an image that can be shown")?;
    let mut reader = ImageReader::with_format(Cursor::new(data), decoder);
    let mut bounds = ::image::Limits::default();
    bounds.max_image_width = Some(MAX_SIDE);
    bounds.max_image_height = Some(MAX_SIDE);
    bounds.max_alloc = Some(limits.alloc);
    reader.limits(bounds);
    let wrong = |e| format!("Cannot read this {name} image: {}", plain(e));
    let mut decoder = reader.into_decoder().map_err(wrong)?;
    let (width, height) = decoder.dimensions();
    if width == 0 || height == 0 {
        return Err(format!("This {name} image has no pixels"));
    }
    if u64::from(width) * u64::from(height) > limits.pixels {
        return Err(format!(
            "{name} image of {width} x {height} pixels, over the limit of {} million",
            limits.pixels / 1_000_000
        ));
    }
    let info = Info {
        format,
        width,
        height,
        color: color_name(decoder.color_type()),
        animated: match format {
            Format::Gif => gif_frames(data).is_none_or(|n| n > 1),
            Format::WebP => webp_animated(data),
            _ => false,
        },
        frames: match format {
            Format::Gif => gif_frames(data),
            _ => None,
        },
    };
    // How a camera held sideways says which side is up.
    let turned = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let image = DynamicImage::from_decoder(decoder).map_err(wrong)?;
    let mut small = if width > limits.keep || height > limits.keep {
        image.thumbnail(limits.keep, limits.keep)
    } else {
        image
    };
    small.apply_orientation(turned);
    let rgba = small.into_rgba8();
    let (w, h) = rgba.dimensions();
    // Turned on its side, the image in the file is as tall as it was wide.
    let lying = (w > h) != (width > height) && width != height;
    let original = if lying {
        (height, width)
    } else {
        (width, height)
    };
    Ok((info, Picture::new(w, h, rgba.into_raw(), original)))
}

/// One image is decoded at a time in the whole program: a reading left behind
/// by Esc ends before the next one takes its memory.
pub(crate) static DECODING: Mutex<()> = Mutex::new(());

/// Reads an image and has it decoded in a process apart
/// (`super::image_worker`), for the thread that waits for it. `None` when
/// `stop` was set before it began or while it was decoded.
pub fn read(
    source: Source,
    limits: Limits,
    stop: &AtomicBool,
) -> Option<Result<(Info, Picture), String>> {
    let _one = DECODING.lock().unwrap_or_else(|e| e.into_inner());
    if stop.load(Ordering::Relaxed) {
        return None;
    }
    let data = match source {
        Source::Bytes(data) => data,
        Source::File(path) => {
            let read = std::fs::File::open(&path).and_then(|file| {
                let mut data = Vec::new();
                file.take(limits.file + 1).read_to_end(&mut data)?;
                Ok(data)
            });
            match read {
                Ok(data) if data.len() as u64 > limits.file => {
                    return Some(Err(format!(
                        "Image file over the limit of {} MiB",
                        limits.file >> 20
                    )));
                }
                Ok(data) => data,
                Err(e) => return Some(Err(format!("Cannot read the file: {e}"))),
            }
        }
    };
    // A fuzz target is not `xy`, and cannot be started as the process:
    // there the image is decoded here, as it was before the process.
    if cfg!(fuzzing) {
        return crate::panic_guard::catch(|| decode(&data, limits));
    }
    super::image_worker::client::decode(&data, limits, stop)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use ::image::{ImageBuffer, Rgba};

    /// An image of `w` by `h` in `format`, each pixel from `pixel`.
    pub(crate) fn encoded(
        format: Format,
        w: u32,
        h: u32,
        pixel: impl Fn(u32, u32) -> [u8; 4],
    ) -> Vec<u8> {
        let img = ImageBuffer::from_fn(w, h, |x, y| Rgba(pixel(x, y)));
        let img = match format {
            // These have no alpha.
            Format::Jpeg | Format::Bmp => DynamicImage::ImageRgba8(img).into_rgb8().into(),
            _ => DynamicImage::ImageRgba8(img),
        };
        let mut out = Cursor::new(Vec::new());
        img.write_to(&mut out, format.decoder().unwrap()).unwrap();
        out.into_inner()
    }

    const ALL: [Format; 5] = [
        Format::Png,
        Format::Jpeg,
        Format::Gif,
        Format::WebP,
        Format::Bmp,
    ];

    fn red_left_blue_right(x: u32, _: u32) -> [u8; 4] {
        if x < 4 {
            [255, 0, 0, 255]
        } else {
            [0, 0, 255, 255]
        }
    }

    #[test]
    fn every_color_named_is_one_the_process_can_answer() {
        use crate::viewer::image_worker::protocol::COLORS;
        for color in [
            ColorType::L8,
            ColorType::La8,
            ColorType::Rgb8,
            ColorType::Rgba8,
            ColorType::L16,
            ColorType::La16,
            ColorType::Rgb16,
            ColorType::Rgba16,
            ColorType::Rgb32F,
            ColorType::Rgba32F,
        ] {
            assert!(COLORS.contains(&color_name(color)), "{color:?}");
        }
    }

    #[test]
    fn the_size_of_an_image_comes_from_its_first_bytes_alone() {
        for format in [
            Format::Png,
            Format::Jpeg,
            Format::Gif,
            Format::WebP,
            Format::Bmp,
        ] {
            let data = encoded(format, 13, 30, |_, _| [10, 20, 30, 255]);
            assert_eq!(size_of(&data), Some((13, 30)), "{format:?}");
            // The start of the file is enough (a JPEG says its size after
            // its tables), and the first bytes alone are not.
            let head = if format == Format::Jpeg {
                data.len() - 4
            } else {
                64
            };
            assert_eq!(
                size_of(&data[..head.min(data.len())]),
                Some((13, 30)),
                "{format:?}"
            );
            assert_eq!(size_of(&data[..10]), None, "{format:?}");
        }
        assert_eq!(size_of(b"<svg width='13' height='30'/>"), None);
        assert_eq!(size_of(b""), None);
        // A header that says more than a picture may have.
        let mut png = encoded(Format::Png, 4, 4, |_, _| [0, 0, 0, 255]);
        png[16..20].copy_from_slice(&70_000u32.to_be_bytes());
        assert_eq!(size_of(&png), None);
        png[16..20].copy_from_slice(&0u32.to_be_bytes());
        assert_eq!(size_of(&png), None);
    }

    #[test]
    fn ink_on_paper_is_told_from_a_picture_with_color_or_a_dark_ground() {
        let picture = |pixel: fn(u32, u32) -> [u8; 4]| {
            decode(&encoded(Format::Png, 6, 6, pixel), VIEW).unwrap().1
        };
        // Black marks on white, and on nothing; gray ones too.
        assert!(
            picture(|x, y| if (2..4).contains(&x) && (2..4).contains(&y) {
                [0, 0, 0, 255]
            } else {
                [255, 255, 255, 255]
            })
            .is_ink()
        );
        assert!(
            picture(|x, y| if (2..4).contains(&x) && (2..4).contains(&y) {
                [0, 0, 0, 255]
            } else {
                [0, 0, 0, 0]
            })
            .is_ink()
        );
        assert!(
            picture(|x, y| if (2..4).contains(&x) && (2..4).contains(&y) {
                [40, 44, 48, 255]
            } else {
                [250, 250, 245, 255]
            })
            .is_ink()
        );
        // A mark with color; a dark ground; nothing dark at all.
        assert!(
            !picture(|x, y| if (2..4).contains(&x) && (2..4).contains(&y) {
                [200, 0, 0, 255]
            } else {
                [255, 255, 255, 255]
            })
            .is_ink()
        );
        assert!(
            !picture(|x, y| if (2..4).contains(&x) && (2..4).contains(&y) {
                [255, 255, 255, 255]
            } else {
                [0, 0, 0, 255]
            })
            .is_ink()
        );
        assert!(!picture(|_, _| [255, 255, 255, 255]).is_ink());
        assert!(!picture(|_, _| [0, 0, 0, 0]).is_ink());
        // A photograph: color everywhere.
        assert!(!picture(|x, y| [(x * 40) as u8, (y * 40) as u8, 90, 255]).is_ink());
    }

    #[test]
    fn ink_takes_the_color_given_and_is_as_opaque_as_the_picture_is_dark() {
        let data = encoded(Format::Png, 4, 2, |x, _| match x {
            0 => [0, 0, 0, 255],
            1 => [128, 128, 128, 255],
            2 => [255, 255, 255, 255],
            _ => [0, 0, 0, 0],
        });
        let (_, picture) = decode(&data, VIEW).unwrap();
        // At its own size, with a row of nothing above and below.
        let canvas = picture.boxed_ink((4, 4), 1.0, [10, 20, 30]);
        let pixel = |x: usize, y: usize| &canvas[(y * 4 + x) * 4..(y * 4 + x) * 4 + 4];
        assert_eq!(pixel(0, 1), [10, 20, 30, 255], "black: all ink");
        assert_eq!(pixel(1, 1), [10, 20, 30, 127], "gray: half");
        assert_eq!(pixel(2, 1), [10, 20, 30, 0], "white: none");
        assert_eq!(pixel(3, 1)[3], 0, "what was nothing stays nothing");
        assert_eq!((pixel(0, 0)[3], pixel(0, 3)[3]), (0, 0));
    }

    #[test]
    fn a_picture_is_boxed_in_the_middle_with_its_proportions() {
        let data = encoded(Format::Png, 4, 2, |_, _| [200, 100, 50, 255]);
        let (_, picture) = decode(&data, VIEW).unwrap();
        // A frame of 10 by 10: twice its size at most, so 8 by 4, centered.
        let canvas = picture.boxed((10, 10), 2.0);
        assert_eq!(canvas.len(), 10 * 10 * 4);
        let alpha = |x: usize, y: usize| canvas[(y * 10 + x) * 4 + 3];
        assert_eq!(
            (alpha(0, 0), alpha(1, 3), alpha(8, 6), alpha(9, 9)),
            (0, 255, 255, 0)
        );
        assert_eq!(
            (alpha(1, 2), alpha(1, 7), alpha(0, 5), alpha(9, 5)),
            (0, 0, 0, 0)
        );
        // A frame smaller than it: made smaller, whole, 2 by 1 in the middle.
        let small = picture.boxed((2, 4), 2.0);
        let alpha = |x: usize, y: usize| small[(y * 2 + x) * 4 + 3];
        assert_eq!(
            (alpha(0, 0), alpha(0, 1), alpha(1, 1), alpha(0, 2)),
            (0, 255, 255, 0)
        );
        assert!(picture.boxed((0, 5), 2.0).is_empty());
    }

    #[test]
    fn each_format_is_told_by_its_first_bytes_and_decoded() {
        for format in ALL {
            let data = encoded(format, 8, 6, red_left_blue_right);
            assert_eq!(detect(&data), Some(format), "{format:?}");
            let (info, picture) = decode(&data, VIEW).unwrap();
            assert_eq!((info.format, info.width, info.height), (format, 8, 6));
            assert!(!info.animated, "{format:?}");
            // 8 by 6 pixels in a frame of 8 by 3 cells: one pixel each.
            let fitted = picture.fit(8, 3, [0, 0, 0]);
            assert_eq!((fitted.cols, fitted.rows, fitted.x, fitted.y), (8, 3, 0, 0));
            let left = fitted.cell(0, 0).0.unwrap();
            let right = fitted.cell(7, 2).0.unwrap();
            // JPEG is not exact.
            assert!(left[0] > 200 && left[2] < 60, "{format:?} {left:?}");
            assert!(right[2] > 200 && right[0] < 60, "{format:?} {right:?}");
        }
    }

    #[test]
    fn a_png_converted_as_text_is_told_by_its_signature() {
        let good = encoded(Format::Png, 4, 4, |_, _| [1, 2, 3, 255]);
        assert_eq!(converted_as_text(&good), None);
        // CR LF to LF, as a checkout or a commit with the wrong attributes
        // does: the signature loses its CR.
        let to_lf = [&b"\x89PNG\n\x1a\n"[..], &good[8..]].concat();
        assert_eq!(detect(&to_lf), None);
        assert_eq!(
            converted_as_text(&to_lf),
            Some("A PNG image damaged as text: each CR LF in it became LF")
        );
        // LF to CR LF, the other way.
        let to_crlf = [&b"\x89PNG\r\r\n\x1a\r\n"[..], &good[8..]].concat();
        assert_eq!(detect(&to_crlf), None);
        assert_eq!(
            converted_as_text(&to_crlf),
            Some("A PNG image damaged as text: each LF in it became CR LF")
        );
        for other in [
            &b""[..],
            b"\x89PNG",
            b"\x89PNG\n",
            b"PNG\n\x1a\n",
            b"\xff\xd8\xff",
        ] {
            assert_eq!(converted_as_text(other), None, "{other:?}");
        }
    }

    #[test]
    fn a_view_shows_the_whole_picture_or_a_part_that_never_leaves_it() {
        let whole = View::default();
        // 400 by 200 in a frame of 100 by 100: fitted by the width.
        let s = layout((400, 200), (400, 200), (100, 100), 0.25, whole).unwrap();
        assert_eq!((s.part, s.out), ((0, 0, 400, 200), (100, 50)));
        assert_eq!((s.scale, s.center, s.span), (0.25, (0.5, 0.5), (1.0, 1.0)));
        // At one pixel for one: 100 by 100 pixels of it show, from the middle.
        let actual = View {
            scale: Some(1.0),
            center: (0.5, 0.5),
            ..View::default()
        };
        let s = layout((400, 200), (400, 200), (100, 100), 0.25, actual).unwrap();
        assert_eq!((s.part, s.out), ((150, 50, 100, 100), (100, 100)));
        assert_eq!(s.span, (0.25, 0.5));
        // Past an edge: the part stays inside, and the middle comes back.
        let corner = View {
            scale: Some(1.0),
            center: (2.0, -1.0),
            ..View::default()
        };
        let s = layout((400, 200), (400, 200), (100, 100), 0.25, corner).unwrap();
        assert_eq!(s.part, (300, 0, 100, 100));
        assert_eq!(s.center, (0.875, 0.25));
        // Twice as large: half as many pixels, each two of the frame.
        let twice = View {
            scale: Some(2.0),
            center: (0.5, 0.5),
            ..View::default()
        };
        let s = layout((400, 200), (400, 200), (100, 100), 0.25, twice).unwrap();
        assert_eq!((s.part, s.out), ((175, 75, 50, 50), (100, 100)));
        // The picture kept is a quarter of the image: the same part of it.
        let s = layout((400, 200), (100, 50), (100, 100), 0.25, actual).unwrap();
        assert_eq!((s.part, s.out), ((37, 12, 25, 25), (100, 100)));
        // Smaller than the frame at that scale: all of it, at its size.
        let s = layout((40, 20), (40, 20), (100, 100), 2.0, twice).unwrap();
        assert_eq!((s.part, s.out), ((0, 0, 40, 20), (80, 40)));
        // Never more than the largest scale, whatever is asked.
        let huge = View {
            scale: Some(1e9),
            center: (0.5, 0.5),
            ..View::default()
        };
        let s = layout((400, 200), (400, 200), (100, 100), 0.25, huge).unwrap();
        assert_eq!(s.scale, MAX_SCALE);
        // Nothing to place.
        for (original, kept, frame, fit) in [
            ((0, 5), (1, 1), (9, 9), 1.0),
            ((5, 5), (0, 1), (9, 9), 1.0),
            ((5, 5), (5, 5), (0, 9), 1.0),
            ((5, 5), (5, 5), (9, 9), 0.0),
            ((5, 5), (5, 5), (9, 9), f64::NAN),
        ] {
            assert_eq!(layout(original, kept, frame, fit, whole), None);
        }
        // A view with no sense in it is the whole picture, in the middle.
        let nonsense = View {
            scale: Some(f64::NAN),
            center: (f64::NAN, f64::INFINITY),
            ..View::default()
        };
        let s = layout((400, 200), (400, 200), (100, 100), 0.25, nonsense).unwrap();
        assert_eq!(s.part, (0, 0, 400, 200));
    }

    #[test]
    fn a_point_of_the_frame_is_a_point_of_the_picture_past_the_empty_bands() {
        let near = |a: (f64, f64), b: (f64, f64)| {
            assert!(
                (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9,
                "{a:?} {b:?}"
            );
        };
        // A page twice as tall as wide, whole, with empty bands each side.
        let view = View::default();
        let whole = layout((1000, 2000), (1000, 2000), (1000, 1000), 0.5, view).unwrap();
        near(
            picture_point(&whole, (1000, 1000), (250.0, 0.0)),
            (0.0, 0.0),
        );
        near(
            picture_point(&whole, (1000, 1000), (750.0, 1000.0)),
            (1.0, 1.0),
        );
        near(
            picture_point(&whole, (1000, 1000), (500.0, 500.0)),
            (0.5, 0.5),
        );
        // In an empty band, or off the frame: the nearest edge.
        near(
            picture_point(&whole, (1000, 1000), (100.0, 500.0)),
            (0.0, 0.5),
        );
        near(
            picture_point(&whole, (1000, 1000), (2000.0, -50.0)),
            (1.0, 0.0),
        );
        // Enlarged twice: a quarter of the height shows, from the middle.
        let view = View {
            scale: Some(2.0),
            ..View::default()
        };
        let part = layout((1000, 2000), (1000, 2000), (1000, 1000), 0.5, view).unwrap();
        near(
            picture_point(&part, (1000, 1000), (0.0, 0.0)),
            (0.25, 0.375),
        );
    }

    #[test]
    fn with_bounds_only_that_part_shows_and_the_frame_around_it_is_empty() {
        // The upper right quarter of a tall page: 500 by 1000 of its pixels.
        let view = View {
            scale: Some(1.0),
            bounds: Some((0.5, 0.0, 1.0, 0.5)),
            ..View::default()
        };
        let shown = layout((1000, 2000), (1000, 2000), (1000, 1000), 0.5, view).unwrap();
        assert_eq!(shown.part, (500, 0, 500, 1000));
        assert_eq!(shown.out, (500, 1000), "nothing of the page beside it");
        assert!((shown.center.0 - 0.75).abs() < 1e-9);
        // Enlarged past the frame, it still never leaves the part.
        let large = View {
            scale: Some(4.0),
            center: (0.0, 1.0),
            ..view
        };
        let shown = layout((1000, 2000), (1000, 2000), (1000, 1000), 0.5, large).unwrap();
        assert_eq!(shown.part, (500, 750, 250, 250));
        // Bounds that make no sense: the whole picture, around its middle.
        let nonsense = View {
            bounds: Some((0.8, 0.0, 0.2, f64::NAN)),
            ..view
        };
        let shown = layout((1000, 2000), (1000, 2000), (1000, 1000), 0.5, nonsense).unwrap();
        assert_eq!(shown.part, (0, 500, 1000, 1000));
    }

    #[test]
    fn a_part_picked_shows_whole_in_the_frame_whichever_way_it_was_drawn() {
        // From the lower right to the upper left: half of each side.
        let view = framing((0.6, 0.6), (0.1, 0.1), (1000, 2000), (1000, 1000), 0.5);
        assert_eq!(view.scale, Some(1.0), "its height fits, its width has room");
        assert!((view.center.0 - 0.35).abs() < 1e-9 && (view.center.1 - 0.35).abs() < 1e-9);
        assert!(!view.width);
        let (x0, y0, x1, y1) = view.bounds.unwrap();
        for (got, want) in [(x0, 0.1), (y0, 0.1), (x1, 0.6), (y1, 0.6)] {
            assert!((got - want).abs() < 1e-9, "{:?}", view.bounds);
        }
        // A point is made a part of MIN_PICK, never an endless zoom.
        let dot = framing((0.5, 0.5), (0.5, 0.5), (1000, 2000), (1000, 1000), 0.5);
        assert_eq!(dot.scale, Some(MAX_SCALE.min(50.0)));
        // At an edge, the part stays inside the picture.
        let edge = framing((1.0, 0.5), (1.0, 0.5), (1000, 2000), (1000, 1000), 0.5);
        assert!(edge.center.0 <= 1.0 - MIN_PICK / 2.0 + 1e-9);
        // The whole page, or more: the whole picture.
        let all = framing((-1.0, 0.0), (2.0, 1.0), (1000, 2000), (1000, 1000), 0.5);
        assert_eq!(all, View::default());
    }

    #[test]
    fn as_wide_as_the_frame_a_tall_picture_goes_past_it_and_follows_its_size() {
        let width = View {
            width: true,
            center: (0.5, 0.0),
            ..View::default()
        };
        // A page of 100 by 300 in a frame of 400 by 200: four times, the top
        // quarter of its height showing.
        let s = layout((100, 300), (100, 300), (400, 200), 0.5, width).unwrap();
        assert_eq!(s.scale, 4.0);
        assert_eq!(s.out, (400, 200));
        assert_eq!(s.part, (0, 0, 100, 50));
        // A narrower frame: the scale goes with it.
        let s = layout((100, 300), (100, 300), (200, 200), 0.5, width).unwrap();
        assert_eq!(s.scale, 2.0);
        // A scale set wins over the width.
        let set = View {
            scale: Some(1.0),
            ..width
        };
        assert_eq!(
            layout((100, 300), (100, 300), (400, 200), 0.5, set)
                .unwrap()
                .scale,
            1.0
        );
        assert!(width.enlarged() && !View::default().enlarged());
    }

    #[test]
    fn half_blocks_fit_a_small_picture_by_whole_times_and_a_large_one_by_its_proportion() {
        assert_eq!(blocks_fit((2, 2), (10, 8)), 4.0);
        assert_eq!(blocks_fit((2, 2), (200, 200)), 16.0);
        assert_eq!(blocks_fit((10, 8), (10, 8)), 1.0);
        assert_eq!(blocks_fit((400, 200), (100, 100)), 0.25);
        assert_eq!(blocks_fit((0, 0), (100, 100)), 1.0);
    }

    #[test]
    fn the_mean_of_pixels_is_taken_of_their_light() {
        // A level comes back as itself, and more light is never a lower
        // level.
        for v in 0..=255u8 {
            assert_eq!(level(light(v)), v);
        }
        assert!(light_table().windows(2).all(|w| w[0] < w[1]));
        assert_eq!((light(0), light(255)), (0, 65535));
        assert_eq!(level(70000), 255);
        // A chessboard of black and white, in half blocks a quarter of its
        // size: the gray that gives half the light.
        let data = encoded(Format::Png, 8, 8, |x, y| {
            let v = if (x + y) % 2 == 0 { 0 } else { 255 };
            [v, v, v, 255]
        });
        let (_, picture) = decode(&data, VIEW).unwrap();
        let fitted = picture.fit(4, 2, [0, 0, 0]);
        assert_eq!((fitted.cols, fitted.rows), (4, 2));
        for row in 0..2 {
            for col in 0..4 {
                assert_eq!(fitted.cell(col, row), (Some([188; 3]), Some([188; 3])));
            }
        }
        // A thin black line on white keeps its weight: one row in four.
        let data = encoded(Format::Png, 4, 4, |_, y| {
            let v = if y == 0 { 0 } else { 255 };
            [v, v, v, 255]
        });
        let (_, picture) = decode(&data, VIEW).unwrap();
        assert_eq!(picture.sample((0, 0, 4, 4), (1, 1))[..3], [225; 3]);
    }

    #[test]
    fn a_part_is_sampled_by_the_mean_when_smaller_and_pixel_by_pixel_when_larger() {
        // Four columns: black, white, red, and a transparent one.
        let data = encoded(Format::Png, 4, 2, |x, _| match x {
            0 => [0, 0, 0, 255],
            1 => [255, 255, 255, 255],
            2 => [255, 0, 0, 255],
            _ => [0, 255, 0, 0],
        });
        let (_, picture) = decode(&data, VIEW).unwrap();
        assert_eq!((picture.original(), picture.reduced()), ((4, 2), false));
        // As it is.
        let same = picture.sample((0, 0, 4, 2), (4, 2));
        assert_eq!(
            &same[..16],
            [0, 0, 0, 255, 255, 255, 255, 255, 255, 0, 0, 255, 0, 0, 0, 0]
        );
        // Half the width: black with white is the gray of half their light
        // (188, not the 128 halfway between the two levels); red with
        // nothing stays red, half there.
        let half = picture.sample((0, 0, 4, 2), (2, 1));
        assert_eq!(half, [188, 188, 188, 255, 255, 0, 0, 128]);
        // The two middle columns, three times as large: each pixel a square.
        let large = picture.sample((1, 0, 2, 1), (6, 3));
        for y in 0..3 {
            for x in 0..6 {
                let p = &large[(y * 6 + x) * 4..(y * 6 + x) * 4 + 4];
                let want = if x < 3 {
                    [255, 255, 255, 255]
                } else {
                    [255, 0, 0, 255]
                };
                assert_eq!(p, want, "{x},{y}");
            }
        }
        // A part that is not in the picture, or no room: nothing, no panic.
        assert_eq!(picture.sample((3, 0, 5, 1), (2, 2)), vec![0; 16]);
        assert_eq!(picture.sample((0, 0, 0, 0), (2, 2)), vec![0; 16]);
        assert!(picture.sample((0, 0, 4, 2), (0, 5)).is_empty());

        // In half blocks: the part in the middle of the frame, the
        // transparent column left out.
        let fitted = picture.fit_part(6, 2, [0, 0, 0], (2, 0, 2, 2), (4, 4));
        assert_eq!((fitted.cols, fitted.rows, fitted.x, fitted.y), (4, 2, 1, 0));
        assert_eq!(fitted.cell(0, 0), (Some([255, 0, 0]), Some([255, 0, 0])));
        assert_eq!(fitted.cell(3, 1), (None, None));
        // The same again is the same fitting; the whole picture is another.
        assert!(Arc::ptr_eq(
            &fitted,
            &picture.fit_part(6, 2, [0, 0, 0], (2, 0, 2, 2), (4, 4))
        ));
        assert!(!Arc::ptr_eq(&fitted, &picture.fit(6, 2, [0, 0, 0])));
    }

    #[test]
    fn a_picture_kept_smaller_knows_the_size_of_the_image() {
        let data = encoded(Format::Png, 3000, 1500, |_, _| [5, 5, 5, 255]);
        let (_, picture) = decode(&data, VIEW).unwrap();
        assert_eq!(picture.size(), (1024, 512));
        assert_eq!(
            (picture.original(), picture.reduced()),
            ((3000, 1500), true)
        );
        let whole = Limits {
            keep: MAX_SIDE,
            ..VIEW
        };
        let (_, picture) = decode(&data, whole).unwrap();
        assert_eq!(picture.size(), (3000, 1500));
        assert!(!picture.reduced());
    }

    #[test]
    fn what_is_not_an_image_is_not_detected() {
        for data in [
            &b""[..],
            b"BM",
            b"BMW is a car maker, not a bitmap",
            b"RIFF\0\0\0\0WAVE",
            b"GIF90a",
            b"\x89PNG",
            b"plain text",
        ] {
            assert_eq!(detect(data), None, "{data:?}");
        }
    }

    #[test]
    fn an_image_over_the_pixel_limit_is_not_decoded() {
        // A PNG header that declares 60,000 by 60,000 pixels, and no pixels.
        let mut data = encoded(Format::Png, 1, 1, |_, _| [0; 4]);
        data[16..20].copy_from_slice(&60_000u32.to_be_bytes());
        data[20..24].copy_from_slice(&60_000u32.to_be_bytes());
        // The CRC of IHDR is wrong now: the decoder may refuse it for that
        // or for its size, but never decodes it.
        let started = std::time::Instant::now();
        assert!(decode(&data, VIEW).is_err());
        assert!(started.elapsed() < std::time::Duration::from_secs(5));

        let small = Limits { pixels: 10, ..VIEW };
        let data = encoded(Format::Bmp, 4, 4, |_, _| [9, 9, 9, 255]);
        let why = decode(&data, small).unwrap_err();
        assert_eq!(
            why,
            "BMP image of 4 x 4 pixels, over the limit of 0 million"
        );
    }

    #[test]
    fn a_large_image_is_kept_small_with_its_proportions() {
        let data = encoded(Format::Png, 3000, 1500, |x, _| {
            if x < 1500 {
                [255, 255, 255, 255]
            } else {
                [0, 0, 0, 255]
            }
        });
        let (info, picture) = decode(&data, VIEW).unwrap();
        assert_eq!((info.width, info.height), (3000, 1500));
        assert_eq!((picture.width, picture.height), (1024, 512));
        // In 100 by 40 cells (100 by 80 pixels) it takes the width: 100 by 50
        // pixels, 25 rows, in the middle.
        let fitted = picture.fit(100, 40, [0, 0, 0]);
        assert_eq!(
            (fitted.cols, fitted.rows, fitted.x, fitted.y),
            (100, 25, 0, 7)
        );
        assert_eq!(fitted.cell(10, 10).0, Some([255, 255, 255]));
        assert_eq!(fitted.cell(90, 10).1, Some([0, 0, 0]));
        // The same frame again is the same fitting, not a new one.
        assert!(Arc::ptr_eq(&fitted, &picture.fit(100, 40, [0, 0, 0])));
        // In a tall frame it still takes the width.
        let tall = picture.fit(20, 60, [0, 0, 0]);
        assert_eq!((tall.cols, tall.rows, tall.x, tall.y), (20, 5, 0, 27));
    }

    #[test]
    fn a_small_image_grows_by_whole_pixels_and_alpha_shows_what_is_behind() {
        let data = encoded(Format::Png, 2, 2, |x, y| match (x, y) {
            (0, 0) => [255, 0, 0, 255],
            (1, 0) => [0, 255, 0, 0],
            (0, 1) => [0, 0, 255, 255],
            _ => [255, 255, 255, 128],
        });
        let (_, picture) = decode(&data, VIEW).unwrap();
        // 10 by 4 cells is 10 by 8 pixels: four times, 8 by 8, 4 rows.
        let fitted = picture.fit(10, 4, [10, 20, 30]);
        assert_eq!((fitted.cols, fitted.rows, fitted.x, fitted.y), (8, 4, 1, 0));
        assert_eq!(fitted.cell(0, 0), (Some([255, 0, 0]), Some([255, 0, 0])));
        assert_eq!(fitted.cell(3, 1).0, Some([255, 0, 0]));
        // Transparent: no pixel, whatever the background given.
        assert_eq!(fitted.cell(4, 0), (None, None));
        assert_eq!(fitted.cell(0, 2).0, Some([0, 0, 255]));
        // Half transparent: half way to the background.
        assert_eq!(fitted.cell(7, 3).1, Some([133, 138, 143]));
        // No more than sixteen times.
        let big = picture.fit(200, 100, [0, 0, 0]);
        assert_eq!((big.cols, big.rows), (32, 16));
    }

    #[test]
    fn an_odd_height_ends_in_half_a_row() {
        let data = encoded(Format::Png, 4, 3, |_, _| [255, 255, 255, 255]);
        let (_, picture) = decode(&data, VIEW).unwrap();
        let fitted = picture.fit(4, 2, [1, 2, 3]);
        assert_eq!((fitted.cols, fitted.rows), (4, 2));
        assert_eq!(fitted.cell(0, 1), (Some([255, 255, 255]), None));
        // No room at all.
        assert_eq!(picture.fit(0, 5, [0, 0, 0]).cols, 0);
        assert_eq!(picture.fit(5, 0, [0, 0, 0]).rows, 0);
    }

    /// A GIF of `frames` frames of 2 by 2, written by hand.
    fn gif(frames: usize) -> Vec<u8> {
        let mut g = b"GIF89a\x02\x00\x02\x00\x80\x00\x00".to_vec();
        g.extend([0, 0, 0, 255, 255, 255]);
        for _ in 0..frames {
            g.extend(b"\x21\xf9\x04\x00\x0a\x00\x00\x00");
            g.extend(b"\x2c\x00\x00\x00\x00\x02\x00\x02\x00\x00");
            g.extend(b"\x02\x03\x84\x11\x05\x00");
        }
        g.push(0x3b);
        g
    }

    #[test]
    fn a_gif_says_its_frames_and_shows_the_first() {
        assert_eq!(gif_frames(&gif(1)), Some(1));
        assert_eq!(gif_frames(&gif(7)), Some(7));
        // Cut before its trailer: not known.
        let cut = gif(3);
        assert_eq!(gif_frames(&cut[..cut.len() - 4]), None);
        assert_eq!(gif_frames(b"GIF89a"), None);

        let (info, picture) = decode(&gif(7), VIEW).unwrap();
        assert!(info.animated);
        assert_eq!(info.describe(), "GIF 2 x 2, RGBA, frame 1 of 7");
        assert_eq!((picture.width, picture.height), (2, 2));
        let (one, _) = decode(&gif(1), VIEW).unwrap();
        assert_eq!(one.describe(), "GIF 2 x 2, RGBA");
    }

    #[test]
    fn a_file_over_the_limit_is_not_read_and_a_stopped_reading_does_nothing() {
        let dir = crate::testing::tempdir();
        let path = dir.path().join("a.png");
        let data = encoded(Format::Png, 4, 4, |_, _| [1, 2, 3, 255]);
        std::fs::write(&path, &data).unwrap();
        let go = AtomicBool::new(false);
        let (info, _) = read(Source::File(path.clone()), VIEW, &go)
            .unwrap()
            .unwrap();
        assert_eq!(info.describe(), "PNG 4 x 4, RGBA");

        let tiny = Limits { file: 10, ..VIEW };
        let why = read(Source::File(path.clone()), tiny, &go)
            .unwrap()
            .unwrap_err();
        assert_eq!(why, "Image file over the limit of 0 MiB");

        let stop = AtomicBool::new(true);
        assert!(read(Source::File(path), VIEW, &stop).is_none());
        let gone = read(Source::File(dir.path().join("none.png")), VIEW, &go)
            .unwrap()
            .unwrap_err();
        assert!(gone.starts_with("Cannot read the file: "), "{gone}");
    }

    /// No file, whatever its bytes, makes the reader panic or take long:
    /// every image cut at every length, and with each byte of its start
    /// changed.
    #[test]
    fn cut_and_damaged_images_are_refused_or_shown_never_worse() {
        let started = std::time::Instant::now();
        let small = Limits {
            pixels: 1 << 20,
            alloc: 64 << 20,
            ..VIEW
        };
        for format in ALL {
            let data = encoded(format, 9, 7, |x, y| [x as u8 * 20, y as u8 * 30, 99, 255]);
            for cut in 0..data.len() {
                let _ = decode(&data[..cut], small);
            }
            for at in 0..data.len().min(200) {
                for change in [0x00, 0xff, 0x80, data[at].wrapping_add(1)] {
                    let mut bad = data.clone();
                    bad[at] = change;
                    if let Ok((info, picture)) = decode(&bad, small) {
                        assert!(u64::from(info.width) * u64::from(info.height) <= small.pixels);
                        picture.fit(40, 20, [0, 0, 0]);
                    }
                }
            }
        }
        assert!(started.elapsed() < std::time::Duration::from_secs(60));
    }

    fn flat(w: u32, h: u32, color: [u8; 4]) -> Picture {
        Picture::new(w, h, color.repeat((w * h) as usize), (w, h))
    }

    #[test]
    fn two_pages_join_side_by_side_at_the_height_of_the_lower() {
        let mut left = flat(4, 6, [255, 0, 0, 255]);
        left.set_parts(vec![(0.0, 0.0, 1.0, 0.5), (0.0, 0.5, 1.0, 1.0)]);
        // Twice as high: made 6 high, so 4 wide.
        let mut right = flat(8, 12, [0, 0, 255, 255]);
        right.set_parts(vec![(0.5, 0.0, 1.0, 1.0)]);
        let joined = Picture::join(&left, &right, None, u64::MAX);
        assert_eq!(joined.size(), (8, 6));
        assert_eq!(joined.original(), (8, 6));
        assert_eq!(joined.spine(), Some(0.5));
        assert_eq!(left.spine(), None);
        assert_eq!(joined_original((4, 6), (8, 12)), (8, 6));
        let at = |x: u32, y: u32| {
            let i = ((y * 8 + x) * 4) as usize;
            joined.rgba[i..i + 4].to_vec()
        };
        assert_eq!(at(3, 5), vec![255, 0, 0, 255]);
        assert_eq!(at(4, 0), vec![0, 0, 255, 255]);
        // From right to left: the right page first, each in its own order.
        let mut l2 = flat(4, 6, [1; 4]);
        l2.set_parts_both(
            vec![(0.0, 0.0, 0.5, 1.0), (0.5, 0.0, 1.0, 1.0)],
            vec![(0.5, 0.0, 1.0, 1.0), (0.0, 0.0, 0.5, 1.0)],
        );
        let r2 = flat(4, 6, [2; 4]);
        let pair = Picture::join(&l2, &r2, None, u64::MAX);
        assert_eq!(
            pair.parts_rtl(),
            &[
                (0.5, 0.0, 1.0, 1.0),
                (0.25, 0.0, 0.5, 1.0),
                (0.0, 0.0, 0.25, 1.0)
            ]
        );
        // The panels of the left page, then those of the right one.
        assert_eq!(
            joined.parts(),
            &[
                (0.0, 0.0, 0.5, 0.5),
                (0.0, 0.5, 0.5, 1.0),
                (0.75, 0.0, 1.0, 1.0)
            ]
        );
    }

    #[test]
    fn a_joined_picture_keeps_within_its_pixels_or_takes_the_size_asked() {
        let (left, right) = (flat(40, 60, [1; 4]), flat(40, 60, [2; 4]));
        let joined = Picture::join(&left, &right, None, 80 * 60 / 4);
        assert_eq!(joined.size(), (40, 30));
        assert_eq!(joined.original(), (80, 60));
        assert!(joined.reduced());
        // The size it shows at, from the copies made beforehand.
        left.prepare((20, 30));
        right.prepare((20, 30));
        let shown = Picture::join(&left, &right, Some((30, 23)), u64::MAX);
        assert_eq!(shown.size(), (30, 23));
        assert_eq!(shown.rgba.len(), 30 * 23 * 4);
        // A page with no panels found is one, the whole page.
        let mut panels = flat(4, 6, [3; 4]);
        panels.set_parts(vec![(0.0, 0.0, 1.0, 0.5)]);
        assert_eq!(
            Picture::join(&left, &panels, None, u64::MAX).parts(),
            &[(0.0, 0.0, 0.5, 1.0), (0.5, 0.0, 1.0, 0.5)]
        );
        assert_eq!(
            Picture::join(&panels, &left, None, u64::MAX).parts(),
            &[(0.0, 0.0, 0.5, 0.5), (0.5, 0.0, 1.0, 1.0)]
        );
        // Too small to part in two: still two pixels wide.
        assert_eq!(Picture::join(&left, &right, Some((0, 0)), 9).size(), (2, 1));
    }
}
