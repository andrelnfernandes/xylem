//! The viewer's side of the process that decodes an image: starts one for
//! each image, sends it the bytes, and checks what comes back against the
//! limits asked (`protocol`). `stop` kills the process, whatever it is
//! doing.

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use super::protocol::{Answer, MAX_REQUEST, max_answer, memory, request};
use super::worker::ARG;
use crate::viewer::image::{Info, Limits, Picture};
use crate::viewer::worker::process::{Death, Process};

/// How long a decoding may take: a day. Esc, or the cursor on another file,
/// stops it before.
const NO_DEADLINE: Duration = Duration::from_secs(24 * 60 * 60);

/// What a decoding ends with when the process answers what is no answer.
pub const NOT_AN_ANSWER: &str = "The reader of the image answered something that is not an answer";

/// Decodes `data` in a process apart, within `limits`. `None` when `stop`
/// ended it.
pub fn decode(
    data: &[u8],
    limits: Limits,
    stop: &AtomicBool,
) -> Option<Result<(Info, Picture), String>> {
    if data.len() as u64 > u64::from(MAX_REQUEST) - 64 {
        return Some(Err(format!(
            "Image file over the limit of {} MiB",
            limits.file >> 20
        )));
    }
    decode_with(data, limits, memory(limits, data.len()), stop)
}

/// The same, in a process that may take `memory` bytes.
fn decode_with(
    data: &[u8],
    limits: Limits,
    memory: u64,
    stop: &AtomicBool,
) -> Option<Result<(Info, Picture), String>> {
    let frame = request(limits, data);
    let answer = Process::start(ARG, Path::new("-"), memory)
        .and_then(|mut process| process.ask_frame(&frame, max_answer(limits), NO_DEADLINE, stop));
    let frame = match answer {
        Ok(frame) => frame,
        Err(Death::Cancelled) => return None,
        Err(death) => return Some(Err(died(death))),
    };
    Some(match Answer::decode(&frame, limits) {
        Ok(Answer::Decoded {
            info,
            size,
            original,
            rgba,
        }) => Picture::from_rgba(size.0, size.1, rgba, original)
            .map(|picture| (info, picture))
            .ok_or_else(|| NOT_AN_ANSWER.to_string()),
        Ok(Answer::Refused(why)) => Err(why),
        Err(_) => Err(NOT_AN_ANSWER.to_string()),
    })
}

/// How the process died, for the viewer's note.
fn died(death: Death) -> String {
    let how = match death {
        Death::OutOfMemory => "it ran out of the memory it may use",
        Death::TooLong => "it took too long",
        Death::Cancelled => "cancelled",
        Death::Crashed => "it stopped",
        Death::Start => "it could not be started",
        Death::Forbidden => "it tried something it may not do, and was stopped",
    };
    format!("The reader of the image failed: {how}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewer::image::tests::encoded;
    use crate::viewer::image::{self, AUTOVIEW, Format};

    fn gradient(x: u32, y: u32) -> [u8; 4] {
        [x as u8, y as u8, (x + y) as u8, 255]
    }

    #[test]
    fn the_process_gives_the_picture_that_decoding_here_gives() {
        let stop = AtomicBool::new(false);
        for format in [
            Format::Png,
            Format::Jpeg,
            Format::Gif,
            Format::WebP,
            Format::Bmp,
        ] {
            // Larger than what is kept, so the picture is a smaller copy.
            let data = encoded(format, AUTOVIEW.keep + 200, 300, gradient);
            let (info, picture) = decode(&data, AUTOVIEW, &stop).unwrap().unwrap();
            let (here_info, here) = image::decode(&data, AUTOVIEW).unwrap();
            assert_eq!(info, here_info, "{format:?}");
            assert_eq!(picture.size(), here.size(), "{format:?}");
            assert_eq!(picture.original(), here.original(), "{format:?}");
            assert_eq!(picture.into_rgba(), here.into_rgba(), "{format:?}");
        }
    }

    #[test]
    fn what_the_decoder_refuses_comes_back_in_its_words() {
        let stop = AtomicBool::new(false);
        let mut png = encoded(Format::Png, 8, 8, gradient);
        png.truncate(40);
        let why = decode(&png, AUTOVIEW, &stop).unwrap().unwrap_err();
        assert!(why.starts_with("Cannot read this PNG image: "), "{why}");
        // Over the pixels Autoview takes: refused by the header alone.
        let big = encoded(Format::Png, 4000, 2001, |_, _| [0, 0, 0, 255]);
        let why = decode(&big, AUTOVIEW, &stop).unwrap().unwrap_err();
        assert!(why.contains("over the limit of 8 million"), "{why}");
    }

    /// A ceiling the process starts under but cannot decode 8 million
    /// pixels within.
    const TIGHT: u64 = 24 << 20;

    #[test]
    fn a_process_out_of_its_memory_dies_alone_and_the_viewer_says_so() {
        let stop = AtomicBool::new(false);
        // 8 million pixels are 32 MiB in RGBA.
        let data = encoded(Format::Png, 4000, 2000, |_, _| [9, 9, 9, 255]);
        let why = decode_with(&data, AUTOVIEW, TIGHT, &stop)
            .unwrap()
            .unwrap_err();
        assert!(why.starts_with("The reader of the image failed: "), "{why}");
        // The same image with the memory of a real request.
        assert!(decode(&data, AUTOVIEW, &stop).unwrap().is_ok());
    }

    /// What the process costs over decoding here: `cargo test --release
    /// image_process_measure -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn image_process_measure() {
        let stop = AtomicBool::new(false);
        let noise = |x: u32, y: u32| {
            let v = x
                .wrapping_mul(2_654_435_761)
                .wrapping_add(y.wrapping_mul(40_503));
            [(v >> 8) as u8, (v >> 16) as u8, (v >> 24) as u8, 255]
        };
        let why = decode_with(
            &encoded(Format::Png, 4000, 2000, |_, _| [9, 9, 9, 255]),
            AUTOVIEW,
            TIGHT,
            &stop,
        );
        println!("out of memory: {:?}", why.unwrap().unwrap_err());
        let graphics = image::Limits {
            keep: image::KEEP_GRAPHICS,
            ..image::VIEW
        };
        for (name, format, w, h, limits) in [
            ("icon PNG 64x64, Autoview", Format::Png, 64, 64, AUTOVIEW),
            ("PNG 1920x1080, Autoview", Format::Png, 1920, 1080, AUTOVIEW),
            (
                "JPEG 4000x2000, Autoview",
                Format::Jpeg,
                4000,
                2000,
                AUTOVIEW,
            ),
            ("JPEG 8000x6000, V", Format::Jpeg, 8000, 6000, image::VIEW),
            (
                "JPEG 8000x6000, V with graphics",
                Format::Jpeg,
                8000,
                6000,
                graphics,
            ),
        ] {
            let data = encoded(format, w, h, noise);
            let median = |run: &dyn Fn()| {
                let mut times: Vec<f64> = (0..7)
                    .map(|_| {
                        let began = std::time::Instant::now();
                        run();
                        began.elapsed().as_secs_f64() * 1000.0
                    })
                    .collect();
                times.sort_by(f64::total_cmp);
                times[3]
            };
            let here = median(&|| drop(image::decode(&data, limits).unwrap()));
            let apart = median(&|| drop(decode(&data, limits, &stop).unwrap().unwrap()));
            println!(
                "{name} ({} KiB): here {here:.1} ms, process {apart:.1} ms",
                data.len() >> 10
            );
        }
    }

    #[test]
    fn stop_ends_a_process_that_waits() {
        // A process given nothing waits for its request; with `stop` set,
        // the wait kills it at its next look, 20 ms later.
        let stop = AtomicBool::new(true);
        let mut process = Process::start(ARG, Path::new("-"), 256 << 20).unwrap();
        let began = std::time::Instant::now();
        let ended = process.wait_frame(64, NO_DEADLINE, &stop);
        assert_eq!(ended.unwrap_err(), Death::Cancelled);
        assert!(began.elapsed() < Duration::from_secs(5));
    }
}
