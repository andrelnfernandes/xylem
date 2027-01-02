//! iTerm2's image protocol (`OSC 1337 ; File`,
//! docs/plans/terminal-graphics-plan.md): a picture written as an image file
//! in base64, painted at the cursor over the cells it is given.
//!
//! The file is always one Xylem makes, from pixels it decoded and scaled
//! itself: a PNG or a JPEG of the size of the frame, never the bytes of the
//! file being viewed. Two things of the protocol are fixed here and tested:
//!
//! - `inline=1` comes first, always. Without it the terminal does not show
//!   the image: it saves it as a file in the user's downloads.
//! - No `name`: no file name ever reaches the terminal.

use image::ImageEncoder;
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType, PngEncoder};

/// The most bytes of the file: a megabyte once in base64, the lowest ceiling
/// of a sequence among the terminals (iTerm2's documentation gives 1,048,576
/// bytes).
pub(super) const MOST_FILE: usize = 768 << 10;

/// The longest side of the picture sent, in pixels: iTerm2 3.7.8 refuses
/// more than 8192.
pub(super) const MOST_SIDE: usize = 8192;

/// The quality of the JPEG of a photograph, and the ones tried after it
/// when the file is over [`MOST_FILE`].
const QUALITY: u8 = 85;
const LOWER: [u8; 2] = [75, 60];
/// The quality of the JPEG a page falls back to when its PNG is too large.
const PAGE_QUALITY: u8 = 90;

/// What a picture is, for how it is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Text and lines (a page of a PDF or of a book): exact pixels matter.
    Page,
    /// A photograph or a drawing: fewer bytes matter.
    Photo,
}

fn png(rgb: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    let mut file = Vec::new();
    PngEncoder::new_with_quality(&mut file, CompressionType::Fast, FilterType::Adaptive)
        .write_image(rgb, width, height, image::ExtendedColorType::Rgb8)
        .ok()?;
    Some(file)
}

/// As [`png`], of pixels of four bytes: what is transparent in them stays
/// so in the terminal.
fn png_alpha(rgba: &[u8], width: u32, height: u32) -> Option<Vec<u8>> {
    let mut file = Vec::new();
    PngEncoder::new_with_quality(&mut file, CompressionType::Fast, FilterType::Adaptive)
        .write_image(rgba, width, height, image::ExtendedColorType::Rgba8)
        .ok()?;
    Some(file)
}

fn jpeg(rgb: &[u8], width: u32, height: u32, quality: u8) -> Option<Vec<u8>> {
    let mut file = Vec::new();
    JpegEncoder::new_with_quality(&mut file, quality)
        .write_image(rgb, width, height, image::ExtendedColorType::Rgb8)
        .ok()?;
    Some(file)
}

/// The image file for `rgb`: a PNG for a page (its text exact), a JPEG for
/// a photograph (a tenth of the bytes); at a lower quality while it is over
/// [`MOST_FILE`]. On a slow link everything is a JPEG of the lower quality
/// from the start. `None` when nothing fits.
fn file(rgb: &[u8], width: u32, height: u32, kind: Kind, slow: bool) -> Option<Vec<u8>> {
    let fits = |file: &Vec<u8>| file.len() <= MOST_FILE;
    let first = match (kind, slow) {
        (_, true) => None,
        (Kind::Page, false) => png(rgb, width, height).filter(fits),
        (Kind::Photo, false) => jpeg(rgb, width, height, QUALITY).filter(fits),
    };
    if first.is_some() {
        return first;
    }
    let after: &[u8] = match (kind, slow) {
        (Kind::Page, false) => &[PAGE_QUALITY, LOWER[0], LOWER[1]],
        _ => &LOWER,
    };
    after
        .iter()
        .find_map(|&quality| jpeg(rgb, width, height, quality).filter(fits))
}

/// `rgb`, `width` by `height` pixels of three bytes, as one sequence that
/// paints it over `cols` by `rows` cells from the cursor. `None` when the
/// bytes are not that many, a side is over [`MOST_SIDE`], or no file of it
/// fits in [`MOST_FILE`].
///
/// `rgba`, when given, is the same picture with what is transparent in it
/// (the color behind it is not known exactly): it goes as a PNG that keeps
/// that, when one fits; else `rgb`, which has a color near the one behind.
///
/// The size goes in cells, so the terminal fits the picture to them whatever
/// its pixels are. `slow` says the link is a slow one. `doNotMoveCursor` is
/// WezTerm's and mintty's; where it is not known the cursor moves, which is
/// why the caller saves it and puts it back.
pub(super) fn encode(
    rgb: &[u8],
    rgba: Option<&[u8]>,
    (width, height): (usize, usize),
    (cols, rows): (u16, u16),
    kind: Kind,
    slow: bool,
) -> Option<Vec<u8>> {
    let pixels = width.checked_mul(height)?;
    let right =
        rgb.len() == pixels.checked_mul(3)? && rgba.is_none_or(|rgba| rgba.len() == pixels * 4);
    if !right || width == 0 || height == 0 || cols == 0 || rows == 0 {
        return None;
    }
    if width > MOST_SIDE || height > MOST_SIDE {
        return None;
    }
    let (w, h) = (width as u32, height as u32);
    let clear = rgba
        .filter(|_| !slow)
        .and_then(|rgba| png_alpha(rgba, w, h))
        .filter(|file| file.len() <= MOST_FILE);
    let file = match clear {
        Some(file) => file,
        None => file(rgb, w, h, kind, slow)?,
    };
    let mut out = format!(
        "\x1b]1337;File=inline=1;width={cols};height={rows};preserveAspectRatio=0;doNotMoveCursor=1:"
    )
    .into_bytes();
    out.extend_from_slice(data_encoding::BASE64.encode(&file).as_bytes());
    out.push(0x07);
    Some(out)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    /// The file a sequence carries, and the cells it is painted over.
    pub(in crate::graphics) fn parts(sequence: &[u8]) -> (Vec<u8>, (u16, u16)) {
        let text = std::str::from_utf8(sequence).unwrap();
        let body = text.strip_prefix("\x1b]1337;File=").expect("the start");
        let body = body.strip_suffix('\x07').expect("the end");
        let (keys, data) = body.split_once(':').unwrap();
        let value = |name: &str| {
            keys.split(';')
                .find_map(|k| k.strip_prefix(name)?.strip_prefix('='))
                .unwrap()
                .parse::<u16>()
                .unwrap()
        };
        let file = data_encoding::BASE64.decode(data.as_bytes()).unwrap();
        (file, (value("width"), value("height")))
    }

    fn noise(width: usize, height: usize) -> Vec<u8> {
        let mut state = 0x9e37_79b9_7f4a_7c15u64;
        (0..width * height * 3)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                (state >> 32) as u8
            })
            .collect()
    }

    #[test]
    fn the_sequence_shows_the_image_and_never_saves_it() {
        let rgb = [255u8, 0, 0, 0, 255, 0, 0, 0, 255, 9, 9, 9];
        let sequence = encode(&rgb, None, (2, 2), (7, 3), Kind::Page, false).unwrap();
        let text = std::str::from_utf8(&sequence).unwrap();
        // Byte for byte up to the file: `inline=1` first, no name, the size
        // in cells.
        assert!(text.starts_with(
            "\x1b]1337;File=inline=1;width=7;height=3;preserveAspectRatio=0;doNotMoveCursor=1:"
        ));
        assert!(!text.contains("name=") && !text.contains("inline=0"));
        // After the keys, only base64 and the bell that ends it.
        let data = text.split_once(':').unwrap().1;
        let (data, end) = data.split_at(data.len() - 1);
        assert_eq!(end, "\x07");
        assert!(
            data.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b))
        );
    }

    #[test]
    fn a_page_is_a_png_with_its_pixels_exact_and_a_photo_a_jpeg() {
        let (w, h) = (16, 8);
        let rgb = noise(w, h);
        let (file, cells) = parts(&encode(&rgb, None, (w, h), (4, 2), Kind::Page, false).unwrap());
        assert_eq!(cells, (4, 2));
        assert!(file.starts_with(b"\x89PNG\r\n\x1a\n"));
        let back = image::load_from_memory(&file).unwrap().into_rgb8();
        assert_eq!((back.width(), back.height()), (16, 8));
        assert_eq!(back.into_raw(), rgb);
        let (file, _) = parts(&encode(&rgb, None, (w, h), (4, 2), Kind::Photo, false).unwrap());
        assert!(file.starts_with(&[0xff, 0xd8, 0xff]));
        let back = image::load_from_memory(&file).unwrap();
        assert_eq!((back.width(), back.height()), (16, 8));
    }

    #[test]
    fn a_page_too_large_as_a_png_goes_as_a_jpeg_under_the_ceiling() {
        // Noise does not compress: 800 by 600 is 1.4 MiB of pixels.
        let (w, h) = (800, 600);
        let rgb = noise(w, h);
        assert!(png(&rgb, w as u32, h as u32).unwrap().len() > MOST_FILE);
        let (file, _) = parts(&encode(&rgb, None, (w, h), (80, 30), Kind::Page, false).unwrap());
        assert!(file.starts_with(&[0xff, 0xd8, 0xff]));
        assert!(file.len() <= MOST_FILE);
    }

    #[test]
    fn what_is_transparent_stays_so_in_a_png_when_one_fits() {
        // Two pixels, the second transparent; `rgb` has a guess behind it.
        let rgba = [200u8, 10, 10, 255, 0, 0, 0, 0];
        let rgb = [200u8, 10, 10, 1, 2, 3];
        let sequence = encode(&rgb, Some(&rgba), (2, 1), (2, 1), Kind::Photo, false).unwrap();
        let (file, _) = parts(&sequence);
        let back = image::load_from_memory(&file).unwrap().into_rgba8();
        assert_eq!(back.into_raw(), rgba);
        // Too large as a PNG, or on a slow link: the guess, as a JPEG.
        let (w, h) = (800, 600);
        let noise = noise(w, h);
        let with_alpha: Vec<u8> = noise
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|p| [p[0], p[1], p[2], 255])
            .collect();
        let big = encode(
            &noise,
            Some(&with_alpha),
            (w, h),
            (80, 30),
            Kind::Photo,
            false,
        );
        assert!(parts(&big.unwrap()).0.starts_with(&[0xff, 0xd8, 0xff]));
        let slow = encode(&rgb, Some(&rgba), (2, 1), (2, 1), Kind::Photo, true).unwrap();
        assert!(parts(&slow).0.starts_with(&[0xff, 0xd8, 0xff]));
        // Pixels that are not of the size are refused.
        assert_eq!(
            encode(&rgb, Some(&rgba[..4]), (2, 1), (2, 1), Kind::Photo, false),
            None
        );
    }

    #[test]
    fn what_cannot_be_a_picture_is_not_written() {
        let rgb = [1u8, 2, 3];
        assert!(encode(&rgb, None, (1, 1), (1, 1), Kind::Photo, false).is_some());
        assert_eq!(encode(&rgb, None, (1, 1), (0, 1), Kind::Photo, false), None);
        assert_eq!(encode(&rgb, None, (1, 1), (1, 0), Kind::Photo, false), None);
        assert_eq!(encode(&rgb, None, (2, 1), (1, 1), Kind::Photo, false), None);
        assert_eq!(encode(&[], None, (0, 0), (1, 1), Kind::Photo, false), None);
        assert_eq!(
            encode(&[], None, (MOST_SIDE + 1, 0), (1, 1), Kind::Page, false),
            None
        );
    }
}
