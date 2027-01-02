//! Sixel (docs/plans/sixel.md): a picture written as pixels painted at the
//! cursor, in at most 256 colors, six rows of pixels to a band.
//!
//! Xylem only writes Sixel, from pixels it decoded and scaled itself: no byte
//! of a file goes into the sequence. What is written is kept small and plain,
//! for the reader of Sixel in a terminal is code that has had memory flaws
//! (Windows Terminal fixed several in 2026):
//!
//! - the width and the height said are those of the pixels sent;
//! - no repeat is longer than the width;
//! - every color used is defined in the picture itself (Windows Terminal
//!   keeps the colors of the picture before);
//! - there is no line feed anywhere (ConPTY would add a carriage return to
//!   it, inside the sequence too);
//! - no `-` follows the last band: it would take the cursor one line down,
//!   and scroll the screen at its end.

/// The most colors of a picture: what every terminal with Sixel has, and all
/// that Windows Terminal has.
pub(super) const COLORS: usize = 256;

/// A repeat (`! n`) is written from this many equal sixels on: under it, the
/// sixels themselves are no longer.
const REPEAT_FROM: usize = 4;

/// The 256 colors of `rgb` (three bytes a pixel) and the color of each pixel
/// among them. Where `painted` says false the pixel is not painted: it has
/// no say in the colors, and its own is not used.
///
/// The colors come from NeuQuant, which reads one pixel in `sample`: the
/// whole of a small picture, one in 30 of a large one (a page of 1600 by
/// 1000 takes 43 ms so, against 101 ms with one in 10, for the same size
/// written; measured on 2027-01-01). `dither` spreads the error of each
/// pixel to the ones after it (Floyd-Steinberg): better for a photograph,
/// worse for text, whose letters get dots around them.
fn quantize(
    rgb: &[u8],
    width: usize,
    height: usize,
    dither: bool,
    painted: Option<&[bool]>,
) -> (Vec<[u8; 3]>, Vec<u8>) {
    let pixels = width * height;
    let is_painted = |i: usize| painted.is_none_or(|p| p[i]);
    let sample = match pixels {
        0..=99_999 => 1,
        100_000..=499_999 => 10,
        _ => 30,
    };
    let rgba: Vec<u8> = rgb
        .as_chunks::<3>()
        .0
        .iter()
        .enumerate()
        .filter(|(i, _)| is_painted(*i))
        .flat_map(|(_, p)| [p[0], p[1], p[2], 255])
        .collect();
    if rgba.is_empty() {
        return (vec![[0; 3]], vec![0; pixels]);
    }
    let quant = color_quant::NeuQuant::new(sample, COLORS, &rgba);
    let palette: Vec<[u8; 3]> = quant.color_map_rgb().as_chunks::<3>().0.to_vec();
    // The color nearest to one of 32768 (five bits a channel), found once.
    let mut nearest = vec![u16::MAX; 1 << 15];
    let mut index_of = |c: [u8; 3]| -> u8 {
        let key =
            (usize::from(c[0] >> 3) << 10) | (usize::from(c[1] >> 3) << 5) | usize::from(c[2] >> 3);
        if nearest[key] == u16::MAX {
            nearest[key] = quant.index_of(&[c[0], c[1], c[2], 255]) as u16;
        }
        nearest[key] as u8
    };
    let mut indexes = vec![0u8; pixels];
    if !dither {
        for (i, p) in rgb.as_chunks::<3>().0.iter().enumerate() {
            if is_painted(i) {
                indexes[i] = index_of([p[0], p[1], p[2]]);
            }
        }
        return (palette, indexes);
    }
    // The error of this row and of the next, sixteenths of a level, with one
    // place more at each end.
    let mut this = vec![[0i32; 3]; width + 2];
    let mut next = vec![[0i32; 3]; width + 2];
    for y in 0..height {
        next.fill([0; 3]);
        for x in 0..width {
            if !is_painted(y * width + x) {
                continue;
            }
            let p = &rgb[(y * width + x) * 3..];
            let e = this[x + 1];
            let c = [0, 1, 2].map(|i| (i32::from(p[i]) + e[i] / 16).clamp(0, 255) as u8);
            let index = index_of(c);
            indexes[y * width + x] = index;
            let q = palette[usize::from(index)];
            for i in 0..3 {
                let d = i32::from(c[i]) - i32::from(q[i]);
                this[x + 2][i] += d * 7;
                next[x][i] += d * 3;
                next[x + 1][i] += d * 5;
                next[x + 2][i] += d;
            }
        }
        std::mem::swap(&mut this, &mut next);
    }
    (palette, indexes)
}

/// `rgb`, `width` by `height` pixels of three bytes, as one Sixel sequence.
/// With no `painted`, every pixel is painted, and the picture covers what
/// was there before; with it, the pixels it says false for are left as the
/// terminal has them (what is behind the picture shows there). `None` when
/// the bytes are not that many, or there is no pixel.
pub(super) fn encode(
    rgb: &[u8],
    width: usize,
    height: usize,
    dither: bool,
    painted: Option<&[bool]>,
) -> Option<Vec<u8>> {
    let pixels = width.checked_mul(height)?;
    if width == 0 || height == 0 || rgb.len() != pixels.checked_mul(3)? {
        return None;
    }
    if painted.is_some_and(|p| p.len() != pixels) {
        return None;
    }
    let (palette, indexes) = quantize(rgb, width, height, dither, painted);
    Some(write(&palette, &indexes, width, height, painted))
}

/// The sequence for `indexes`, the color of each pixel in `palette`; a pixel
/// `painted` says false for is in no color.
fn write(
    palette: &[[u8; 3]],
    indexes: &[u8],
    width: usize,
    height: usize,
    painted: Option<&[bool]>,
) -> Vec<u8> {
    use std::io::Write;
    let mut out = Vec::with_capacity(indexes.len() / 2 + 4096);
    let is_painted = |i: usize| painted.is_none_or(|p| p[i]);
    // P2 = 1: a pixel not painted keeps what is under it: the rows under
    // the picture in its last band, and the pixels `painted` leaves out.
    let _ = write!(out, "\x1bP0;1;0q\"1;1;{width};{height}");
    let mut used = [false; COLORS];
    for (at, &i) in indexes.iter().enumerate() {
        if is_painted(at) {
            used[usize::from(i)] = true;
        }
    }
    // A color is said in hundredths of each channel.
    let percent = |v: u8| (u32::from(v) * 100 + 127) / 255;
    for (i, c) in palette.iter().enumerate().filter(|(i, _)| used[*i]) {
        let _ = write!(
            out,
            "#{i};2;{};{};{}",
            percent(c[0]),
            percent(c[1]),
            percent(c[2])
        );
    }
    // The six rows of a band, for each color in it: one byte a column, a
    // bit a row.
    let mut bits = vec![0u8; palette.len().max(1) * width];
    let mut in_band = [false; COLORS];
    let mut colors: Vec<usize> = Vec::with_capacity(COLORS);
    let bands = height.div_ceil(6);
    for band in 0..bands {
        for &c in &colors {
            bits[c * width..(c + 1) * width].fill(0);
            in_band[c] = false;
        }
        colors.clear();
        for row in 0..6 {
            let y = band * 6 + row;
            if y >= height {
                break;
            }
            for x in 0..width {
                if !is_painted(y * width + x) {
                    continue;
                }
                let c = usize::from(indexes[y * width + x]);
                bits[c * width + x] |= 1 << row;
                if !in_band[c] {
                    in_band[c] = true;
                    colors.push(c);
                }
            }
        }
        for (n, &c) in colors.iter().enumerate() {
            if n > 0 {
                // Back to the start of the band, for the next color.
                out.push(b'$');
            }
            let _ = write!(out, "#{c}");
            let row = &bits[c * width..(c + 1) * width];
            // What is after the last pixel of this color is left out.
            let end = row.iter().rposition(|b| *b != 0).map_or(0, |e| e + 1);
            let mut x = 0;
            while x < end {
                let sixel = row[x];
                let run = row[x..end].iter().take_while(|b| **b == sixel).count();
                if run >= REPEAT_FROM {
                    let _ = write!(out, "!{run}");
                    out.push(63 + sixel);
                } else {
                    out.extend(std::iter::repeat_n(63 + sixel, run));
                }
                x += run;
            }
        }
        if band + 1 < bands {
            out.push(b'-');
        }
    }
    out.extend_from_slice(b"\x1b\\");
    out
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use proptest::prelude::*;

    /// What a sequence paints, read back: the size said and, for each pixel,
    /// its color (`None` where nothing was painted). Only what [`write`]
    /// makes; anything else is a panic of the test.
    pub(in crate::graphics) fn decode(sixel: &[u8]) -> (usize, usize, Vec<Option<[u8; 3]>>) {
        let text = std::str::from_utf8(sixel).unwrap();
        let body = text.strip_prefix("\x1bP0;1;0q\"1;1;").expect("the start");
        let body = body.strip_suffix("\x1b\\").expect("the end");
        let digits = |s: &str| {
            s.chars()
                .take_while(char::is_ascii_digit)
                .collect::<String>()
        };
        let w = digits(body);
        let rest = body[w.len()..].strip_prefix(';').unwrap();
        let h = digits(rest);
        let mut rest = &rest[h.len()..];
        let (width, height) = (w.parse::<usize>().unwrap(), h.parse::<usize>().unwrap());
        let mut palette = [None; COLORS];
        let mut pixels = vec![None; width * height];
        let (mut x, mut band, mut color) = (0usize, 0usize, 0usize);
        while let Some(c) = rest.chars().next() {
            rest = &rest[1..];
            match c {
                '#' => {
                    let n = digits(rest);
                    rest = &rest[n.len()..];
                    color = n.parse().unwrap();
                    assert!(color < COLORS);
                    if let Some(after) = rest.strip_prefix(";2;") {
                        let mut channel = [0u8; 3];
                        let mut after = after;
                        for (i, slot) in channel.iter_mut().enumerate() {
                            let n = digits(after);
                            after = &after[n.len()..];
                            let percent: u32 = n.parse().unwrap();
                            assert!(percent <= 100);
                            *slot = ((percent * 255 + 50) / 100) as u8;
                            if i < 2 {
                                after = after.strip_prefix(';').unwrap();
                            }
                        }
                        palette[color] = Some(channel);
                        rest = after;
                    }
                }
                '$' => x = 0,
                '-' => {
                    x = 0;
                    band += 1;
                }
                '!' | '?'..='~' => {
                    let (run, sixel) = if c == '!' {
                        let n = digits(rest);
                        rest = &rest[n.len()..];
                        let sixel = rest.as_bytes()[0];
                        rest = &rest[1..];
                        (n.parse::<usize>().unwrap(), sixel)
                    } else {
                        (1, c as u8)
                    };
                    assert!(run <= width, "a repeat of {run} in a width of {width}");
                    assert!((63..=126).contains(&sixel));
                    let rgb = palette[color].expect("a color used is defined");
                    for _ in 0..run {
                        assert!(x < width, "past the width");
                        for row in 0..6 {
                            if (sixel - 63) >> row & 1 == 1 {
                                let y = band * 6 + row;
                                assert!(y < height, "under the height");
                                pixels[y * width + x] = Some(rgb);
                            }
                        }
                        x += 1;
                    }
                }
                other => panic!("{other:?} in a sixel"),
            }
        }
        (width, height, pixels)
    }

    /// A color as Sixel says it: in hundredths.
    fn said(c: [u8; 3]) -> [u8; 3] {
        c.map(|v| (((u32::from(v) * 100 + 127) / 255 * 255 + 50) / 100) as u8)
    }

    #[test]
    fn a_picture_of_one_color_is_one_repeat_a_band() {
        let palette = [[255, 0, 0], [0, 0, 255]];
        // 8 by 7: a band of six rows and one of one.
        let sixel = write(&palette, &[0; 56], 8, 7, None);
        assert_eq!(
            String::from_utf8(sixel).unwrap(),
            "\x1bP0;1;0q\"1;1;8;7#0;2;100;0;0#0!8~-#0!8@\x1b\\"
        );
        // Two colors, side by side, in one band of two rows: the second is
        // written from the start of the band, over what the first left empty.
        let sixel = write(&palette, &[0, 0, 1, 1, 0, 0, 1, 1], 4, 2, None);
        assert_eq!(
            String::from_utf8(sixel).unwrap(),
            "\x1bP0;1;0q\"1;1;4;2#0;2;100;0;0#1;2;0;0;100#0BB$#1??BB\x1b\\"
        );
    }

    #[test]
    fn what_is_written_paints_every_pixel_in_its_color() {
        // A picture of few colors: each is one of the 256, so the pixels
        // come back as they went, but for the hundredths.
        let colors = [[0u8, 0, 0], [255, 255, 255], [200, 30, 30], [30, 200, 30]];
        let (w, h) = (37, 23);
        let rgb: Vec<u8> = (0..w * h)
            .flat_map(|i| colors[(i % w / 5 + i / w / 4) % 4])
            .collect();
        let sixel = encode(&rgb, w, h, false, None).unwrap();
        let (dw, dh, pixels) = decode(&sixel);
        assert_eq!((dw, dh), (w, h));
        for (i, pixel) in pixels.iter().enumerate() {
            let sent = [rgb[i * 3], rgb[i * 3 + 1], rgb[i * 3 + 2]];
            let got = pixel.expect("every pixel is painted");
            let far = (0..3).any(|c| got[c].abs_diff(said(sent)[c]) > 12);
            assert!(!far, "pixel {i}: {sent:?} came back {got:?}");
        }
    }

    #[test]
    fn what_cannot_be_a_picture_is_not_written() {
        assert_eq!(encode(&[], 0, 0, false, None), None);
        assert_eq!(encode(&[1, 2, 3], 1, 0, false, None), None);
        assert_eq!(encode(&[1, 2, 3], 2, 1, false, None), None);
        assert_eq!(encode(&[1, 2], 1, 1, false, None), None);
        assert!(encode(&[1, 2, 3], 1, 1, false, None).is_some());
    }

    #[test]
    fn a_pixel_left_out_is_not_painted_and_has_no_color() {
        // A white picture with a margin of one pixel left out all around:
        // the margin comes back unpainted, and its color (red, here) is
        // nowhere in what is written.
        let (w, h) = (6, 9);
        let inside = |i: usize| (1..w - 1).contains(&(i % w)) && (1..h - 1).contains(&(i / w));
        let rgb: Vec<u8> = (0..w * h)
            .flat_map(|i| {
                if inside(i) {
                    [255, 255, 255]
                } else {
                    [255, 0, 0]
                }
            })
            .collect();
        let painted: Vec<bool> = (0..w * h).map(inside).collect();
        for dither in [false, true] {
            let sixel = encode(&rgb, w, h, dither, Some(&painted)).unwrap();
            let (dw, dh, pixels) = decode(&sixel);
            assert_eq!((dw, dh), (w, h));
            for (i, pixel) in pixels.iter().enumerate() {
                assert_eq!(pixel.is_some(), inside(i), "pixel {i}");
                assert!(pixel.is_none_or(|c| c[1] > 200), "pixel {i}: {pixel:?}");
            }
        }
        // Nothing painted at all: a sequence with no pixel.
        let none = encode(&rgb, w, h, false, Some(&vec![false; w * h])).unwrap();
        assert!(decode(&none).2.iter().all(Option::is_none));
        // A list that is not of the pixels is refused.
        assert_eq!(encode(&rgb, w, h, false, Some(&[true])), None);
    }

    proptest! {
        /// Whatever the pixels, the sequence has only the bytes of Sixel, no
        /// line feed, no repeat longer than the width, no `-` at its end, and
        /// paints every pixel (`decode` panics on the rest).
        #[test]
        fn any_picture_is_written_plainly(
            (w, h) in (1usize..40, 1usize..40),
            seed in any::<u64>(),
            dither in any::<bool>(),
            flat in any::<bool>(),
        ) {
            let mut state = seed | 1;
            let rgb: Vec<u8> = (0..w * h * 3)
                .map(|_| {
                    state ^= state << 13;
                    state ^= state >> 7;
                    state ^= state << 17;
                    if flat { (state >> 60) as u8 * 16 } else { (state >> 32) as u8 }
                })
                .collect();
            let sixel = encode(&rgb, w, h, dither, None).unwrap();
            let body = &sixel[2..sixel.len() - 2];
            prop_assert!(body.iter().all(|b| (0x21..=0x7e).contains(b)));
            prop_assert!(!sixel.contains(&b'\n') && !sixel.contains(&b'\r'));
            prop_assert!(body.last() != Some(&b'-'));
            let (dw, dh, pixels) = decode(&sixel);
            prop_assert_eq!((dw, dh), (w, h));
            prop_assert!(pixels.iter().all(Option::is_some));
        }
    }
}
