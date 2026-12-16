//! The process that decodes an image: `xy --image-worker MEMORY - [free]`.
//! It puts the ceiling on its own memory, shuts itself in
//! (`crate::viewer::worker::sandbox`), reads one request from its standard
//! input, decodes the image in it and writes the answer. It opens no file:
//! the bytes of the image come in the request.
//!
//! The time is the viewer's to keep: it kills the process on Esc, or when
//! the cursor moves on. Nothing here looks at a clock.

use std::io::{self, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};

use super::protocol::{Answer, MAX_REQUEST, parse_request};
use crate::viewer::image;
use crate::viewer::worker::frames::{read_frame, write_frame};
use crate::viewer::worker::limits;
use crate::viewer::worker::sandbox::{self, Calls};

/// The argument that starts this process.
pub const ARG: &str = "--image-worker";

/// What a decoding that panicked is answered with.
pub const PANICKED: &str = "The reader of the image failed on this file";

/// Runs the process; the exit code.
pub fn run(mut args: impl Iterator<Item = std::ffi::OsString>) -> i32 {
    let Some(memory) = args.next().and_then(|m| m.to_str()?.parse::<u64>().ok()) else {
        return 2;
    };
    // Where the other processes take the path of their file: this one has
    // none, and only the tests give it one to try to open.
    let path = args.next();
    let free = args
        .next()
        .is_some_and(|a| a == crate::viewer::worker::FREE);
    limits::apply(memory);
    // A panic is answered as a refusal. Its message alone goes to stderr,
    // which the viewer keeps the end of: a backtrace would open files, which
    // the process may not do.
    std::panic::set_hook(Box::new(|info| {
        let _ = writeln!(io::stderr(), "{info}");
    }));
    // Before a byte of the image is read.
    if !free {
        sandbox::shut_in(None, Calls::Stream);
    }
    #[cfg(debug_assertions)]
    if let (Some(what), Some(path)) = (args.next(), &path) {
        return sandbox::probe(&what.to_string_lossy(), std::path::Path::new(path));
    }
    let _ = path;
    let Ok(Some(frame)) = read_frame(&mut io::stdin().lock(), MAX_REQUEST) else {
        return 2;
    };
    let answer = answer(&frame);
    match write_frame(&mut io::stdout().lock(), &answer.encode()) {
        Ok(()) => 0,
        Err(_) => 1,
    }
}

/// The answer to the request in `frame`.
pub fn answer(frame: &[u8]) -> Answer {
    let Ok((limits, bytes)) = parse_request(frame) else {
        return Answer::Refused("Not a request to read an image".into());
    };
    match catch_unwind(AssertUnwindSafe(|| image::decode(bytes, limits))) {
        Ok(Ok((info, picture))) => {
            let (size, original) = (picture.size(), picture.original());
            Answer::Decoded {
                info,
                size,
                original,
                rgba: picture.into_rgba(),
            }
        }
        Ok(Err(why)) => Answer::Refused(why),
        Err(_) => Answer::Refused(PANICKED.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewer::image::tests::encoded;
    use crate::viewer::image::{AUTOVIEW, Format};
    use crate::viewer::image_worker::protocol::request;

    #[test]
    fn a_request_is_answered_with_the_picture_or_with_why_not() {
        let png = encoded(Format::Png, 6, 3, |_, _| [1, 2, 3, 255]);
        let Answer::Decoded {
            info,
            size,
            original,
            rgba,
        } = answer(&request(AUTOVIEW, &png))
        else {
            panic!("not decoded");
        };
        assert_eq!((info.width, info.height), (6, 3));
        assert_eq!((size, original), ((6, 3), (6, 3)));
        assert_eq!(rgba.len(), 6 * 3 * 4);
        assert_eq!(&rgba[..4], [1, 2, 3, 255]);

        let Answer::Refused(why) = answer(&request(AUTOVIEW, b"not an image")) else {
            panic!("decoded");
        };
        assert_eq!(why, "Not an image that can be shown");
        // Cut before its limits end.
        assert!(matches!(answer(&[0; 3]), Answer::Refused(_)));
    }
}
