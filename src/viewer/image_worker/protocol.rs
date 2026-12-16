//! What the viewer and the process that decodes an image say to each other:
//! one request and one answer, each a frame (`crate::viewer::worker::frames`).
//!
//! The answer comes from a process that read a hostile file, so nothing in
//! it is believed: [`Answer::decode`] takes the limits the request gave and
//! refuses a picture that is not within them.

use std::io;

use crate::viewer::image::{Format, Info, Limits, MAX_SIDE, VIEW};
use crate::viewer::pdf::protocol::{Fields, bad};

/// The bytes of a request before those of the image.
const REQUEST_HEAD: usize = 8 + 8 + 4;

/// The largest request: the largest file V reads as an image, and the
/// limits before it.
pub const MAX_REQUEST: u32 = (VIEW.file as usize + REQUEST_HEAD) as u32;

/// The longest text of an answer that is a refusal.
pub const MAX_ERROR: usize = 512;

/// The bytes of an answer besides the pixels and the text.
const ANSWER_HEAD: usize = 64;

/// The words [`Info::color`] may be, in the order the answer numbers them.
pub const COLORS: [&str; 11] = [
    "gray",
    "gray with alpha",
    "RGB",
    "RGBA",
    "gray, 16 bits",
    "gray with alpha, 16 bits",
    "RGB, 16 bits",
    "RGBA, 16 bits",
    "RGB, floating point",
    "RGBA, floating point",
    "color",
];

/// The formats the process decodes, in the order the answer numbers them.
const FORMATS: [Format; 5] = [
    Format::Png,
    Format::Jpeg,
    Format::Gif,
    Format::WebP,
    Format::Bmp,
];

/// The memory the process may take to decode `len` bytes within `limits`:
/// the bytes, what the decoder may ask for, the pixels decoded and their
/// copy in RGBA (four bytes each), and the program itself.
pub fn memory(limits: Limits, len: usize) -> u64 {
    const PROGRAM: u64 = 128 << 20;
    PROGRAM
        .saturating_add(len as u64)
        .saturating_add(limits.alloc)
        .saturating_add(limits.pixels.saturating_mul(8))
}

/// The most pixels the picture kept may have: no side over `keep`, and no
/// more than the image may have.
fn kept_pixels(limits: Limits) -> u64 {
    let keep = u64::from(limits.keep.clamp(1, MAX_SIDE));
    (keep * keep).min(limits.pixels)
}

/// The largest answer to a request with `limits`.
pub fn max_answer(limits: Limits) -> u32 {
    let bytes = kept_pixels(limits)
        .saturating_mul(4)
        .saturating_add((ANSWER_HEAD + MAX_ERROR) as u64);
    u32::try_from(bytes).unwrap_or(u32::MAX)
}

/// A request: the image, and what decoding it may take.
pub fn request(limits: Limits, image: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(REQUEST_HEAD + image.len());
    out.extend_from_slice(&limits.pixels.to_le_bytes());
    out.extend_from_slice(&limits.alloc.to_le_bytes());
    out.extend_from_slice(&limits.keep.to_le_bytes());
    out.extend_from_slice(image);
    out
}

/// The limits and the image of a request. The limits come from the viewer,
/// but the process holds them to those of V all the same.
pub fn parse_request(frame: &[u8]) -> io::Result<(Limits, &[u8])> {
    let mut f = Fields::new(frame);
    let pixels = f.u64()?.min(VIEW.pixels);
    let alloc = f.u64()?.min(VIEW.alloc);
    let keep = f.u32()?.clamp(1, MAX_SIDE);
    let limits = Limits {
        file: VIEW.file,
        pixels,
        alloc,
        keep,
    };
    Ok((limits, f.bytes))
}

/// What the process answers.
#[derive(Debug, PartialEq, Eq)]
pub enum Answer {
    /// What the header says, and the picture kept: its size, the size of
    /// the image the right way up, and its pixels in RGBA.
    Decoded {
        info: Info,
        size: (u32, u32),
        original: (u32, u32),
        rgba: Vec<u8>,
    },
    /// Why there is no picture, in words for the viewer's note.
    Refused(String),
}

/// A text of the process as the note shows it: printable ASCII, cut.
fn plain(text: &str) -> String {
    text.chars()
        .filter(|c| c.is_ascii_graphic() || *c == ' ')
        .take(MAX_ERROR)
        .collect()
}

impl Answer {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match self {
            Answer::Decoded {
                info,
                size,
                original,
                rgba,
            } => {
                out.reserve(ANSWER_HEAD + rgba.len());
                out.push(0);
                let format = FORMATS.iter().position(|f| *f == info.format);
                out.push(format.unwrap_or(FORMATS.len()) as u8);
                let color = COLORS.iter().position(|c| *c == info.color);
                out.push(color.unwrap_or(COLORS.len() - 1) as u8);
                out.push(u8::from(info.animated));
                out.push(u8::from(info.frames.is_some()));
                for n in [
                    info.width,
                    info.height,
                    info.frames.unwrap_or(0),
                    size.0,
                    size.1,
                    original.0,
                    original.1,
                ] {
                    out.extend_from_slice(&n.to_le_bytes());
                }
                out.extend_from_slice(rgba);
            }
            Answer::Refused(why) => {
                out.push(1);
                out.extend_from_slice(plain(why).as_bytes());
            }
        }
        out
    }

    /// Reads an answer to a request with `limits`; an error for anything a
    /// decoding within them could not have given.
    pub fn decode(frame: &[u8], limits: Limits) -> io::Result<Answer> {
        let mut f = Fields::new(frame);
        match f.u8()? {
            0 => {
                let format = *FORMATS
                    .get(usize::from(f.u8()?))
                    .ok_or_else(|| bad("format"))?;
                let color = *COLORS
                    .get(usize::from(f.u8()?))
                    .ok_or_else(|| bad("color"))?;
                let flag = |b: u8| match b {
                    0 => Ok(false),
                    1 => Ok(true),
                    _ => Err(bad("flag")),
                };
                let animated = flag(f.u8()?)?;
                let counted = flag(f.u8()?)?;
                let (width, height, frames) = (f.u32()?, f.u32()?, f.u32()?);
                let size = (f.u32()?, f.u32()?);
                let original = (f.u32()?, f.u32()?);
                let side = |n: u32| (1..=MAX_SIDE).contains(&n);
                if !side(width)
                    || !side(height)
                    || u64::from(width) * u64::from(height) > limits.pixels
                {
                    return Err(bad("image over its limits"));
                }
                // Turned on its side or not, the image is the one of the
                // header.
                if original != (width, height) && original != (height, width) {
                    return Err(bad("size of the image"));
                }
                let keep = limits.keep.clamp(1, MAX_SIDE);
                let kept = u64::from(size.0) * u64::from(size.1);
                if size.0 == 0
                    || size.1 == 0
                    || size.0 > keep
                    || size.1 > keep
                    || kept > kept_pixels(limits)
                    || f.bytes.len() as u64 != kept * 4
                {
                    return Err(bad("picture over its limits"));
                }
                Ok(Answer::Decoded {
                    info: Info {
                        format,
                        width,
                        height,
                        color,
                        animated,
                        frames: counted.then_some(frames),
                    },
                    size,
                    original,
                    rgba: f.bytes.to_vec(),
                })
            }
            1 => {
                if f.bytes.len() > MAX_ERROR {
                    return Err(bad("text too long"));
                }
                let text = std::str::from_utf8(f.bytes).map_err(|_| bad("text not UTF-8"))?;
                Ok(Answer::Refused(plain(text)))
            }
            _ => Err(bad("not an answer")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewer::image::AUTOVIEW;

    fn decoded(size: (u32, u32), original: (u32, u32)) -> Answer {
        Answer::Decoded {
            info: Info {
                format: Format::Gif,
                width: original.0,
                height: original.1,
                color: "RGBA",
                animated: true,
                frames: Some(3),
            },
            size,
            original,
            rgba: vec![7; (size.0 * size.1 * 4) as usize],
        }
    }

    #[test]
    fn an_answer_comes_back_as_it_was_sent() {
        let answer = decoded((4, 2), (400, 200));
        assert_eq!(Answer::decode(&answer.encode(), AUTOVIEW).unwrap(), answer);
        let refused = Answer::Refused("Cannot read this PNG image: bad header".into());
        assert_eq!(
            Answer::decode(&refused.encode(), AUTOVIEW).unwrap(),
            refused
        );
    }

    #[test]
    fn a_request_comes_back_held_to_the_limits_of_v() {
        let frame = request(AUTOVIEW, b"bytes");
        let (limits, image) = parse_request(&frame).unwrap();
        assert_eq!(image, b"bytes");
        assert_eq!(
            (limits.pixels, limits.alloc, limits.keep),
            (AUTOVIEW.pixels, AUTOVIEW.alloc, AUTOVIEW.keep)
        );
        let greedy = Limits {
            file: u64::MAX,
            pixels: u64::MAX,
            alloc: u64::MAX,
            keep: u32::MAX,
        };
        let frame = request(greedy, b"");
        let (limits, _) = parse_request(&frame).unwrap();
        assert_eq!(
            (limits.pixels, limits.alloc, limits.keep),
            (VIEW.pixels, VIEW.alloc, MAX_SIDE)
        );
        assert!(parse_request(&frame[..REQUEST_HEAD - 1]).is_err());
    }

    #[test]
    fn an_answer_outside_the_limits_asked_is_refused() {
        // More pixels than the image may have.
        let big = decoded((2, 2), (4000, 4000));
        assert!(Answer::decode(&big.encode(), AUTOVIEW).is_err());
        // A picture with a side over what is kept.
        let wide = decoded((AUTOVIEW.keep + 1, 1), (2000, 1000));
        assert!(Answer::decode(&wide.encode(), AUTOVIEW).is_err());
        // Pixels that are not as many as the size says.
        let mut short = decoded((4, 2), (400, 200)).encode();
        short.pop();
        assert!(Answer::decode(&short, AUTOVIEW).is_err());
        // A size that is not the header's, either way up.
        let mut other = decoded((4, 2), (400, 200));
        if let Answer::Decoded { original, .. } = &mut other {
            *original = (300, 200);
        }
        assert!(Answer::decode(&other.encode(), AUTOVIEW).is_err());
        // No pixels, an unknown format, a tag that is none.
        assert!(Answer::decode(&decoded((0, 0), (400, 200)).encode(), AUTOVIEW).is_err());
        let mut odd = decoded((4, 2), (400, 200)).encode();
        odd[1] = 9;
        assert!(Answer::decode(&odd, AUTOVIEW).is_err());
        assert!(Answer::decode(&[2], AUTOVIEW).is_err());
        assert!(Answer::decode(&[], AUTOVIEW).is_err());
    }

    #[test]
    fn a_refusal_shows_only_plain_text_within_its_length() {
        let mut frame = vec![1];
        frame.extend_from_slice("bad \u{1b}[31m\u{202e}file".as_bytes());
        assert_eq!(
            Answer::decode(&frame, AUTOVIEW).unwrap(),
            Answer::Refused("bad [31mfile".into())
        );
        let mut long = vec![1];
        long.extend(std::iter::repeat_n(b'a', MAX_ERROR + 1));
        assert!(Answer::decode(&long, AUTOVIEW).is_err());
    }

    #[test]
    fn the_largest_answer_holds_the_picture_kept() {
        let most = u64::from(AUTOVIEW.keep) * u64::from(AUTOVIEW.keep) * 4;
        assert!(u64::from(max_answer(AUTOVIEW)) > most);
        assert!(u64::from(max_answer(AUTOVIEW)) < most + 4096);
        // Kept whole: no more than the image may have.
        let whole = Limits {
            keep: MAX_SIDE,
            ..VIEW
        };
        assert!(u64::from(max_answer(whole)) < VIEW.pixels * 4 + 4096);
    }
}
