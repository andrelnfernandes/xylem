//! The viewer's side of the process that reads a report: starts one for
//! each file, asks for the report and checks what comes back (`protocol`).
//! The process has the time of the reading and no more: it is killed when
//! the time is up.

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use super::protocol::{Answer, MAX_ANSWER, MAX_DATA, Request};
use super::worker::{ARG, NO_FILE};
use crate::viewer::doc_events::Report;
use crate::viewer::worker::process::{Death, Process};

/// What the process is given besides the time of the reading, to start and
/// shut itself in: on a busy machine that alone can take longer than the
/// 100 ms Autoview gives a reading.
const START_TIME: Duration = Duration::from_secs(2);

/// What a reading ends with when the process answers what is no answer.
pub const NOT_AN_ANSWER: &str = "The reader of the report answered something that is not an answer";

/// The memory of the process, besides what it reads: the program, and the
/// report it builds.
const MEMORY: u64 = 384 << 20;

/// The report on the certificates and keys in `data`, a file called
/// `name`, read within `time`.
pub fn certs(name: &str, data: &[u8], time: Duration) -> Result<Report, String> {
    let data = &data[..data.len().min(MAX_DATA)];
    let now = chrono::Utc::now().timestamp();
    ask(
        Path::new(NO_FILE),
        &Request::Certs { name, now, data },
        data.len() as u64,
        time,
    )
}

/// The report on the executable in `data`; `cut` says the file goes on
/// after it. More than [`MAX_DATA`] bytes are reported on by their start.
pub fn binary(data: &[u8], cut: bool, time: Duration) -> Result<Report, String> {
    let cut = cut || data.len() > MAX_DATA;
    let data = &data[..data.len().min(MAX_DATA)];
    ask(
        Path::new(NO_FILE),
        &Request::Binary { cut, data },
        data.len() as u64,
        time,
    )
}

/// The report on the torrent in `data`.
pub fn torrent(data: &[u8], time: Duration) -> Result<Report, String> {
    let data = &data[..data.len().min(MAX_DATA)];
    ask(
        Path::new(NO_FILE),
        &Request::Torrent { data },
        data.len() as u64,
        time,
    )
}

/// The report on the executable in the file at `path`, read where the
/// report needs it, up to `limit` bytes in all.
pub fn binary_file(path: &Path, limit: u64, time: Duration) -> Result<Report, String> {
    // Opened here only to say why it cannot be, in the system's words: the
    // process opens its own.
    crate::viewer::open_regular(path).map_err(|e| format!("Cannot read the file: {e}"))?;
    ask(path, &Request::BinaryFile { limit }, limit, time)
}

fn ask(path: &Path, request: &Request<'_>, read: u64, time: Duration) -> Result<Report, String> {
    // What it reads, twice: as it came and as the reader copies parts of it.
    let memory = MEMORY.saturating_add(read.saturating_mul(2));
    let stop = AtomicBool::new(false);
    let frame = Process::start(ARG, path, memory)
        .and_then(|mut process| {
            process.ask_frame(
                &request.encode(),
                MAX_ANSWER,
                time.saturating_add(START_TIME),
                &stop,
            )
        })
        .map_err(died)?;
    match Answer::decode(&frame) {
        Ok(Answer::Report(report)) => Ok(report),
        Ok(Answer::Refused(why)) => Err(why),
        Err(_) => Err(NOT_AN_ANSWER.to_string()),
    }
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
    format!("The reader of the report failed: {how}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewer::markdown::Doc;
    use crate::viewer::{binaries, certs};

    const TIME: Duration = Duration::from_secs(30);
    const BUDGET: usize = 64 << 20;

    fn lines(doc: &Doc) -> Vec<String> {
        (0..doc.line_count())
            .map(|i| doc.line(i).to_string())
            .collect()
    }

    #[test]
    fn the_process_gives_the_report_on_a_certificate_that_reading_here_gives() {
        let pem = include_bytes!("../../../tests/data/cert.pem");
        let apart = certs("cert.pem", pem, TIME).unwrap().doc(TIME, BUDGET, 80);
        let here = certs::render(Path::new("cert.pem"), pem, TIME, BUDGET, 80).unwrap();
        assert!(lines(&here).len() > 5);
        assert_eq!(lines(&apart), lines(&here));
    }

    #[test]
    fn what_a_reader_refuses_comes_back_in_its_words() {
        let why = certs("a.pem", b"nothing of the kind", TIME).err().unwrap();
        assert_eq!(why, "No certificate or key this viewer can read");
        let why = binary(b"nothing of the kind", false, TIME).err().unwrap();
        assert_eq!(why, "Not a binary this viewer can read");
        let gone = Path::new("no-such-file-here");
        let why = binary_file(gone, 1 << 20, TIME).err().unwrap();
        assert!(why.starts_with("Cannot read the file: "), "{why}");
    }

    #[test]
    fn the_process_gives_the_report_on_a_binary_from_its_bytes_and_from_its_file() {
        let me = std::env::current_exe().unwrap();
        let limit = 256 << 20;
        let apart = binary_file(&me, limit, TIME).unwrap().doc(TIME, BUDGET, 80);
        let here = binaries::render_file(&me, limit, TIME, BUDGET, 80).unwrap();
        assert!(lines(&here).len() > 5);
        assert_eq!(lines(&apart), lines(&here));

        // Its start alone, as Autoview reads it: both say it was cut.
        use std::io::Read;
        let mut head = Vec::new();
        std::fs::File::open(&me)
            .unwrap()
            .take(1 << 20)
            .read_to_end(&mut head)
            .unwrap();
        match (
            binary(&head, true, TIME),
            binaries::render(&head, true, TIME, BUDGET, 80),
        ) {
            (Ok(apart), Ok(here)) => {
                assert_eq!(lines(&apart.doc(TIME, BUDGET, 80)), lines(&here));
            }
            (Err(apart), Err(here)) => assert_eq!(apart, here),
            (apart, here) => panic!("{:?} here, {:?} apart", here.is_ok(), apart.is_ok()),
        }
    }

    /// What the process costs over reading here: `cargo test --lib
    /// report_process_measure -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn report_process_measure() {
        let median = |run: &dyn Fn()| {
            let mut times: Vec<f64> = (0..9)
                .map(|_| {
                    let began = std::time::Instant::now();
                    run();
                    began.elapsed().as_secs_f64() * 1000.0
                })
                .collect();
            times.sort_by(f64::total_cmp);
            times[4]
        };
        let pem = include_bytes!("../../../tests/data/cert.pem");
        let path = Path::new("cert.pem");
        let here = median(&|| drop(certs::render(path, pem, TIME, BUDGET, 80).unwrap()));
        let apart = median(&|| drop(certs("cert.pem", pem, TIME).unwrap().doc(TIME, BUDGET, 80)));
        println!("certificate: here {here:.1} ms, process {apart:.1} ms");
        let me = std::env::current_exe().unwrap();
        let size = std::fs::metadata(&me).unwrap().len() >> 20;
        let limit = 256 << 20;
        let here = median(&|| drop(binaries::render_file(&me, limit, TIME, BUDGET, 80).unwrap()));
        let apart = median(&|| {
            drop(binary_file(&me, limit, TIME).unwrap().doc(TIME, BUDGET, 80));
        });
        println!("binary of {size} MiB from its file: here {here:.1} ms, process {apart:.1} ms");
    }

    #[test]
    fn a_process_out_of_its_time_is_killed_and_the_viewer_says_so() {
        // Given nothing, the process waits for its request until the time
        // is up.
        let stop = AtomicBool::new(false);
        let mut process = Process::start(ARG, Path::new(NO_FILE), MEMORY).unwrap();
        let ended = process.wait_frame(MAX_ANSWER, Duration::from_millis(50), &stop);
        assert_eq!(
            died(ended.unwrap_err()),
            "The reader of the report failed: it took too long"
        );
    }
}
