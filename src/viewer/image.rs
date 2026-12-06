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
}

impl Format {
    pub fn name(self) -> &'static str {
        match self {
            Format::Png => "PNG",
            Format::Jpeg => "JPEG",
            Format::Gif => "GIF",
            Format::WebP => "WebP",
            Format::Bmp => "BMP",
        }
    }

    fn decoder(self) -> ImageFormat {
        match self {
            Format::Png => ImageFormat::Png,
            Format::Jpeg => ImageFormat::Jpeg,
            Format::Gif => ImageFormat::Gif,
            Format::WebP => ImageFormat::WebP,
            Format::Bmp => ImageFormat::Bmp,
        }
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

/// The longest side of an image.
const MAX_SIDE: u32 = 65_535;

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

/// A frame (its cells and the background) and the picture fitted to it.
type LastFit = (u16, u16, [u8; 3], Arc<Fitted>);

/// An image made small enough for any screen, kept to be drawn.
pub struct Picture {
    width: u32,
    height: u32,
    /// Four bytes a pixel, row by row.
    rgba: Vec<u8>,
    /// The last frame it was fitted to.
    fitted: RefCell<Option<LastFit>>,
    /// Tells this picture from any other the program made.
    serial: u64,
}

impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Picture({} x {})", self.width, self.height)
    }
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
    fn new(width: u32, height: u32, rgba: Vec<u8>) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Picture {
            width,
            height,
            rgba,
            fitted: RefCell::new(None),
            serial: NEXT.fetch_add(1, Ordering::Relaxed),
        }
    }

    /// A number no other picture has.
    pub fn serial(&self) -> u64 {
        self.serial
    }

    /// Its size in pixels, as it is kept.
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Its pixels in RGBA at `width` by `height`, for the terminal's
    /// graphics: as they are at its own size, else resampled.
    pub fn scaled(&self, width: u32, height: u32) -> Vec<u8> {
        if (width, height) == (self.width, self.height) {
            return self.rgba.clone();
        }
        let Some(image) = ::image::RgbaImage::from_raw(self.width, self.height, self.rgba.clone())
        else {
            return vec![0; width as usize * height as usize * 4];
        };
        let filter = ::image::imageops::FilterType::CatmullRom;
        ::image::imageops::resize(&image, width, height, filter).into_raw()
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
        if let Some((c, r, b, fitted)) = &*self.fitted.borrow()
            && (*c, *r, *b) == (cols, rows, bg)
        {
            return fitted.clone();
        }
        let fitted = Arc::new(self.fit_now(cols, rows, bg));
        *self.fitted.borrow_mut() = Some((cols, rows, bg, fitted.clone()));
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
                let (mut sum, mut alpha) = ([0u32; 3], 0u32);
                for sy in y0..y1 {
                    for sx in x0..x1 {
                        let (p, a) = self.over(sx, sy, bg);
                        for i in 0..3 {
                            sum[i] += p[i];
                        }
                        alpha += a;
                    }
                }
                let n = (y1 - y0) * (x1 - x0);
                if alpha > 0 {
                    pixels[(y * w + x) as usize] = Some(sum.map(|s| ((s + n / 2) / n) as u8));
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
pub fn decode(data: &[u8], limits: Limits) -> Result<(Info, Picture), String> {
    let format = detect(data).ok_or("Not an image that can be shown")?;
    let name = format.name();
    let mut reader = ImageReader::with_format(Cursor::new(data), format.decoder());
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
    Ok((info, Picture::new(w, h, rgba.into_raw())))
}

/// One image is decoded at a time in the whole program: a reading left behind
/// by Esc ends before the next one takes its memory.
pub(crate) static DECODING: Mutex<()> = Mutex::new(());

/// Reads and decodes an image, for the thread that does it. `None` when
/// `stop` was set before it began, or when the decoder panicked.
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
    crate::panic_guard::catch(|| decode(&data, limits))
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
        img.write_to(&mut out, format.decoder()).unwrap();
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
}
