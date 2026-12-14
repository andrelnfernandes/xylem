//! The viewer's side of the process that reads a table: starts it, asks for
//! the reading, and gives the sink what comes, checked (`protocol`). The
//! deadline and Esc of the budget are kept here: when either comes the
//! process is killed, whatever it was doing.

use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use super::protocol::{Answer, Format, MAX_EVENTS, MAX_MEMORY, Refusal, Replay, Request};
use super::worker::ARG;
use crate::viewer::records::{Budget, End, PARQUET_NOT_OPENED, RecordSink};
use crate::viewer::worker::process::{Death, Process};

/// How long a reading with no deadline waits for a frame: a day. Esc stops
/// it before.
const NO_DEADLINE: Duration = Duration::from_secs(24 * 60 * 60);

/// What a reading ends with when the process answers what is no answer.
pub const NOT_AN_ANSWER: &str = "The reader of the table answered something that is not an answer";

/// Reads `path` as `format` in a process apart, as the reader of `records`
/// for that format does here: the same calls on `sink`, the same end.
pub fn read(
    path: &Path,
    format: Format,
    budget: &Budget,
    sink: &mut dyn RecordSink,
) -> Result<End, String> {
    read_within(path, format, MAX_MEMORY, budget, sink)
}

fn read_within(
    path: &Path,
    format: Format,
    memory: u64,
    budget: &Budget,
    sink: &mut dyn RecordSink,
) -> Result<End, String> {
    static NEVER: AtomicBool = AtomicBool::new(false);
    let stop = budget.stop().unwrap_or(&NEVER);
    // Over before it starts: no process at all.
    if budget.over() {
        return Ok(End::OutOfTime);
    }
    // Opened here only to say why it cannot be, in the system's words: the
    // process opens its own, and nothing is read from this one.
    std::fs::File::open(path).map_err(|e| format!("{PARQUET_NOT_OPENED}: {e}"))?;
    let mut process = Process::start(ARG, path, memory).map_err(died)?;
    let mut replay = Replay::default();
    let mut request = Request::Read { format };
    loop {
        // Between frames, as a reader here looks between records: a frame
        // that is already there would come before the wait looked at Esc.
        if budget.over() {
            return Ok(End::OutOfTime);
        }
        let time = budget.time_left().unwrap_or(NO_DEADLINE);
        let frame = match process.ask_frame(&request.encode(), MAX_EVENTS, time, stop) {
            Ok(frame) => frame,
            // As a reader here ends when its budget is over.
            Err(Death::TooLong | Death::Cancelled) => return Ok(End::OutOfTime),
            Err(death) => return Err(died(death)),
        };
        match replay.frame(&frame, sink) {
            Ok(Answer::More) => request = Request::Next,
            Ok(Answer::Ended(ended)) => return ended,
            // The process is ended as it is dropped: it has no more to say
            // that anyone wants.
            Ok(Answer::Stopped) => return Ok(End::Refused),
            Ok(Answer::Failed(Refusal::Unreadable)) => {
                return Err(format!("{PARQUET_NOT_OPENED}: it could not be read"));
            }
            Ok(Answer::Failed(Refusal::BadRequest)) | Err(_) => {
                process.kill();
                return Err(NOT_AN_ANSWER.to_string());
            }
        }
    }
}

/// How a process that died is told, as an error of the reading.
fn died(death: Death) -> String {
    let how = match death {
        Death::OutOfMemory => "it ran out of memory",
        Death::TooLong => "it took too long",
        Death::Cancelled => "cancelled",
        Death::Crashed => "it stopped",
        Death::Start => "it could not be started",
        Death::Forbidden => "it tried something it may not do, and was stopped",
    };
    format!("The reader of the table failed: {how}")
}

#[cfg(test)]
mod tests {
    use super::super::protocol::testing::Kept;
    use super::super::worker::tests::{parquet, straight};
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::Ordering;
    use std::time::Instant;

    fn forever() -> Budget {
        Budget::cancellable(u64::MAX, Arc::new(AtomicBool::new(false)))
    }

    const PARQUET: Format = Format::Parquet;

    #[test]
    fn the_process_gives_what_the_reader_gives() {
        let tmp = crate::testing::tempdir();
        // One frame, and several.
        for (name, rows, width) in [("small.parquet", 100, 4), ("large.parquet", 3000, 1000)] {
            let path = tmp.path().join(name);
            parquet(&path, rows, width);
            let mut kept = Kept::default();
            let ended = read(&path, PARQUET, &forever(), &mut kept);
            let (expected, events) = straight(&path);
            assert_eq!(ended, expected, "{name}");
            assert_eq!(ended, Ok(End::Complete));
            assert_eq!(kept.records(), rows);
            assert!(kept.events == events, "{name}");
        }
    }

    #[test]
    fn a_sink_that_has_enough_ends_the_reading() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("t.parquet");
        parquet(&path, 3000, 1000);
        // In the first frame, and in a later one.
        for stop in [10, 2500] {
            let mut kept = Kept {
                stop: Some(stop),
                ..Kept::default()
            };
            let ended = read(&path, PARQUET, &forever(), &mut kept);
            assert_eq!(ended, Ok(End::Refused));
            assert_eq!(kept.records(), stop);
        }
    }

    #[test]
    fn the_errors_of_the_reader_come_through() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("t.parquet");
        std::fs::write(&path, "not a table at all").unwrap();
        let mut kept = Kept::default();
        let ended = read(&path, PARQUET, &forever(), &mut kept);
        assert!(ended.is_err());
        assert_eq!(ended, straight(&path).0);

        let missing = tmp.path().join("none.parquet");
        let ended = read(&missing, PARQUET, &forever(), &mut kept);
        assert!(ended.unwrap_err().starts_with(PARQUET_NOT_OPENED));
        assert!(kept.events.is_empty());
    }

    #[test]
    fn the_budget_ends_the_process() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("t.parquet");
        parquet(&path, 3000, 1000);

        // Over before it starts: no process at all.
        let mut kept = Kept::default();
        let over = Budget::new(Duration::ZERO, u64::MAX);
        assert_eq!(read(&path, PARQUET, &over, &mut kept), Ok(End::OutOfTime));
        assert!(kept.events.is_empty());

        // Stopped by someone else, as Esc does, in the middle: the sink
        // sets the flag itself at a record of the second frame.
        struct Stops {
            kept: Kept,
            at: usize,
            flag: Arc<AtomicBool>,
        }
        impl RecordSink for Stops {
            fn sheets(&mut self, names: &[String], current: usize) {
                self.kept.sheets(names, current);
            }
            fn columns(&mut self, names: &[String]) {
                self.kept.columns(names);
            }
            fn columns_cut(&mut self) {}
            fn record(
                &mut self,
                cells: &[crate::viewer::records::Cell<'_>],
            ) -> std::ops::ControlFlow<()> {
                if self.kept.records() == self.at {
                    self.flag.store(true, Ordering::Relaxed);
                }
                self.kept.record(cells)
            }
        }
        let flag = Arc::new(AtomicBool::new(false));
        let mut sink = Stops {
            kept: Kept::default(),
            at: 1500,
            flag: flag.clone(),
        };
        let budget = Budget::cancellable(u64::MAX, flag);
        let started = Instant::now();
        let ended = read(&path, PARQUET, &budget, &mut sink);
        assert_eq!(ended, Ok(End::OutOfTime));
        // What had come in that frame was given; no frame after it.
        assert!(sink.kept.records() > 1500 && sink.kept.records() < 3000);
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    /// A Parquet file of one page of 128 MiB: 128 texts of 1 MiB, no
    /// dictionary.
    fn one_page(path: &Path) {
        use arrow_array::{RecordBatch, StringArray};
        use arrow_schema::{DataType, Field, Schema};
        use parquet::arrow::arrow_writer::ArrowWriter;
        use parquet::file::properties::WriterProperties;

        let schema = Arc::new(Schema::new(vec![Field::new("s", DataType::Utf8, false)]));
        let properties = WriterProperties::builder()
            .set_dictionary_enabled(false)
            .set_data_page_size_limit(1 << 30)
            .set_data_page_row_count_limit(usize::MAX)
            .set_max_row_group_row_count(Some(usize::MAX))
            .build();
        let file = std::fs::File::create(path).unwrap();
        let mut writer = ArrowWriter::try_new(file, schema.clone(), Some(properties)).unwrap();
        let text = "0123456789abcdef".repeat(1 << 16);
        let texts = StringArray::from_iter_values((0..128).map(|_| text.as_str()));
        let batch = RecordBatch::try_new(schema, vec![Arc::new(texts)]).unwrap();
        writer.write(&batch).unwrap();
        writer.close().unwrap();
    }

    /// Esc while the process is inside one page, before any frame: the
    /// reader here would finish the page first (it looks at its budget
    /// between records); the process is killed at the next look of the wait.
    /// With no Esc the first record of this file takes 160 ms in a debug
    /// build, ten times the wait before the flag.
    #[test]
    fn esc_in_the_middle_of_a_page_ends_the_process() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("page.parquet");
        one_page(&path);

        let flag = Arc::new(AtomicBool::new(false));
        let budget = Budget::cancellable(u64::MAX, flag.clone());
        let esc = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(15));
            flag.store(true, Ordering::Relaxed);
            Instant::now()
        });
        let mut kept = Kept::default();
        let ended = read(&path, PARQUET, &budget, &mut kept);
        let after = esc.join().unwrap().elapsed();
        assert_eq!(ended, Ok(End::OutOfTime));
        assert_eq!(kept.records(), 0, "the page was not over yet");
        assert!(after < Duration::from_millis(500), "{after:?}");
        eprintln!("back {after:.1?} after Esc");
    }

    /// A file that asks for more memory than the process may have: the
    /// process dies at its ceiling, and the reading ends saying so.
    #[test]
    fn the_ceiling_of_memory_ends_the_reading() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("page.parquet");
        one_page(&path);
        let mut kept = Kept::default();
        let ended = read_within(&path, PARQUET, 128 << 20, &forever(), &mut kept);
        assert_eq!(ended, Err(died(Death::OutOfMemory)));
        assert_eq!(kept.records(), 0);
    }

    /// `XY_TABLE_ROWS=2000000 cargo test --release table_process_measure --
    /// --ignored --nocapture`. What the pipe costs: a Parquet file read by
    /// the reader here, and by the process. `XY_TABLE_FILE` names a file
    /// to write it to and keep.
    #[test]
    #[ignore]
    fn table_process_measure() {
        struct Counts(usize, usize);
        impl RecordSink for Counts {
            fn sheets(&mut self, _: &[String], _: usize) {}
            fn columns(&mut self, _: &[String]) {}
            fn columns_cut(&mut self) {}
            fn record(
                &mut self,
                cells: &[crate::viewer::records::Cell<'_>],
            ) -> std::ops::ControlFlow<()> {
                self.0 += 1;
                if let Some(crate::viewer::records::Cell::Text(t)) = cells.get(1) {
                    self.1 += t.len();
                }
                if Some(self.0) == self.stop() {
                    return std::ops::ControlFlow::Break(());
                }
                std::ops::ControlFlow::Continue(())
            }
        }
        impl Counts {
            fn stop(&self) -> Option<usize> {
                std::env::var("XY_TABLE_STOP").ok()?.parse().ok()
            }
        }
        let rows: usize = std::env::var("XY_TABLE_ROWS")
            .ok()
            .and_then(|n| n.parse().ok())
            .unwrap_or(1_000_000);
        let tmp = crate::testing::tempdir();
        let path = std::env::var_os("XY_TABLE_FILE")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| tmp.path().join("t.parquet"));
        parquet(&path, rows, 40);
        let size = std::fs::metadata(&path).unwrap().len();
        eprintln!("{rows} rows, {} MiB on disk", size >> 20);
        for round in 0..3 {
            let mut here = Counts(0, 0);
            let started = Instant::now();
            crate::viewer::records::read_parquet(&path, forever(), &mut here).unwrap();
            let straight = started.elapsed();
            let mut there = Counts(0, 0);
            let started = Instant::now();
            read(&path, PARQUET, &forever(), &mut there).unwrap();
            let process = started.elapsed();
            assert_eq!((here.0, here.1), (there.0, there.1));
            eprintln!(
                "round {round}: {} rows, {} MiB of text: here {straight:.0?}, process {process:.0?}",
                here.0,
                here.1 >> 20
            );
        }
    }

    /// The real process, shut in: it reads its table, and can do nothing
    /// else (the probes are `sandbox`'s own tests).
    #[cfg(target_os = "linux")]
    #[test]
    fn the_process_reads_shut_in() {
        assert!(crate::viewer::worker::process::sandbox_on());
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("t.parquet");
        parquet(&path, 5000, 200);
        let mut kept = Kept::default();
        let ended = read(&path, PARQUET, &forever(), &mut kept);
        assert_eq!(ended, Ok(End::Complete));
        assert_eq!(kept.records(), 5000);
    }
}
