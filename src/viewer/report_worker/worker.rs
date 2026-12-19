//! The process that reads a file into a report:
//! `xy --report-worker MEMORY PATH [free]`. It puts the ceiling on its own
//! memory, opens the file when the viewer gave it one (`PATH` is `-` when
//! the bytes come in the request), shuts itself in
//! (`crate::viewer::worker::sandbox`), reads one request and writes the
//! answer.
//!
//! The time is the viewer's to keep: it kills the process when the time is
//! up. Nothing here looks at a clock: the request says what time it is.

use std::fs::File;
use std::io::{self, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use super::protocol::{Answer, MAX_REQUEST, Request};
use crate::viewer::doc_events::Report;
use crate::viewer::worker::frames::{read_frame, write_frame};
use crate::viewer::worker::limits;
use crate::viewer::worker::sandbox::{self, Calls};
use crate::viewer::{binaries, certs};

/// The argument that starts this process.
pub const ARG: &str = "--report-worker";

/// The path given when the process has no file to open.
pub const NO_FILE: &str = "-";

/// What a reading that panicked is answered with.
pub const PANICKED: &str = "The reader of the report failed on this file";

/// Runs the process; the exit code.
pub fn run(mut args: impl Iterator<Item = std::ffi::OsString>) -> i32 {
    let Some(memory) = args.next().and_then(|m| m.to_str()?.parse::<u64>().ok()) else {
        return 2;
    };
    let Some(path) = args.next() else {
        return 2;
    };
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
    // Opened before the process is shut in; nothing of it is read yet.
    let file = (path != NO_FILE)
        .then(|| crate::viewer::open_regular(Path::new(&path)))
        .transpose();
    if !free {
        // With a file, the reader goes here and there in it; with none, the
        // bytes come in the request and it reads its input and no more.
        let opened = file.as_ref().ok().and_then(Option::as_ref);
        let calls = if opened.is_some() {
            Calls::Seeks
        } else {
            Calls::Stream
        };
        sandbox::shut_in(opened, calls);
    }
    #[cfg(debug_assertions)]
    if let Some(what) = args.next() {
        return sandbox::probe(&what.to_string_lossy(), Path::new(&path));
    }
    let Ok(Some(frame)) = read_frame(&mut io::stdin().lock(), MAX_REQUEST) else {
        return 2;
    };
    let answer = answer(&frame, file);
    match write_frame(&mut io::stdout().lock(), &answer.encode()) {
        Ok(()) => 0,
        Err(_) => 1,
    }
}

/// The answer to the request in `frame`; `file` is the file the process
/// was started with, or why it could not be opened.
pub fn answer(frame: &[u8], file: io::Result<Option<File>>) -> Answer {
    let Ok(request) = Request::decode(frame) else {
        return Answer::Refused("Not a request to read a report".into());
    };
    let read = catch_unwind(AssertUnwindSafe(|| -> Result<Report, String> {
        match request {
            Request::Certs { name, now, data } => certs::report(name, data, now),
            Request::Binary { cut, data } => binaries::report_bytes(data, cut),
            Request::Torrent { data } => crate::viewer::torrent::report(data),
            Request::BinaryFile { limit } => match file {
                Ok(Some(file)) => binaries::report_file(file, limit),
                Ok(None) => Err("No file to read".into()),
                Err(e) => Err(format!("Cannot read the file: {e}")),
            },
        }
    }));
    match read {
        Ok(Ok(report)) => Answer::Report(report),
        Ok(Err(why)) => Answer::Refused(why),
        Err(_) => Answer::Refused(PANICKED.into()),
    }
}
