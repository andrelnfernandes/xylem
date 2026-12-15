//! The viewer's side of the process that reads a table: starts it, asks for
//! the reading, and gives the sink what comes, checked (`protocol`). The
//! deadline and Esc of the budget are kept here: when either comes the
//! process is killed, whatever it was doing.

use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use super::protocol::{
    Answer, Ended, Format, MAX_EVENTS, MAX_MEMORY, MAX_REQUEST, Part, Refusal, Replay, Request,
};
use super::worker::ARG;
use crate::viewer::records::{
    Budget, Cell, End, PARQUET_NOT_OPENED, Progress, RecordSink, RowSource, SqlitePart,
};
use crate::viewer::worker::process::{Death, Process};

/// How long a reading with no deadline waits for a frame: a day. Esc stops
/// it before.
const NO_DEADLINE: Duration = Duration::from_secs(24 * 60 * 60);

/// What a reading ends with when the process answers what is no answer.
pub const NOT_AN_ANSWER: &str = "The reader of the table answered something that is not an answer";

/// What a typed query over the largest request ends with.
const QUERY_TOO_LONG: &str = "SQL statement error: the query is too long";

/// Reads `path` as `format` in a process apart, as the reader of `records`
/// for that format does here: the same calls on `sink`, the same end.
pub fn read(
    path: &Path,
    format: Format,
    budget: &Budget,
    sink: &mut dyn RecordSink,
) -> Result<End, String> {
    // Opened here only to say why it cannot be, in the system's words: the
    // process opens its own, and nothing is read from this one.
    std::fs::File::open(path).map_err(|e| format!("{PARQUET_NOT_OPENED}: {e}"))?;
    let part = Part::First;
    ended(ask(
        path,
        Request::Read { format, part },
        MAX_MEMORY,
        budget,
        sink,
    ))
}

/// Reads a part of a database in a process apart, as `records::read_sqlite`
/// does here.
pub fn read_sqlite(
    path: &Path,
    part: SqlitePart<'_>,
    budget: &Budget,
    sink: &mut dyn RecordSink,
) -> Result<End, String> {
    let request = Request::Read {
        format: Format::Sqlite,
        part: Part::of(part),
    };
    ended(ask(path, request, MAX_MEMORY, budget, sink))
}

/// A table, view or query of a database, read from any of its rows by a
/// process apart: one process for each reading and for each count, which
/// ends with it.
pub struct SqliteApart {
    path: PathBuf,
    part: Part,
}

impl SqliteApart {
    pub fn new(path: &Path, part: SqlitePart<'_>) -> Self {
        SqliteApart {
            path: path.to_path_buf(),
            part: Part::of(part),
        }
    }
}

/// Gives a sink the records alone: a window was told its columns when the
/// table was first read.
struct Records<'a>(&'a mut dyn RecordSink);

impl RecordSink for Records<'_> {
    fn sheets(&mut self, _: &[String], _: usize) {}
    fn columns(&mut self, _: &[String]) {}
    fn columns_cut(&mut self) {}
    fn record(&mut self, cells: &[Cell<'_>]) -> ControlFlow<()> {
        self.0.record(cells)
    }
}

impl RowSource for SqliteApart {
    fn read_from(
        &mut self,
        from: usize,
        budget: Budget,
        sink: &mut dyn RecordSink,
    ) -> Result<End, String> {
        let request = Request::Window {
            format: Format::Sqlite,
            part: self.part.clone(),
            from: from as u64,
        };
        let mut records = Records(sink);
        ended(ask(&self.path, request, MAX_MEMORY, &budget, &mut records))
    }

    fn count(&mut self, budget: Budget, _: &mut Progress<'_>) -> Result<Option<usize>, String> {
        let request = Request::Count {
            format: Format::Sqlite,
            part: self.part.clone(),
        };
        struct Nothing;
        impl RecordSink for Nothing {
            fn sheets(&mut self, _: &[String], _: usize) {}
            fn columns(&mut self, _: &[String]) {}
            fn columns_cut(&mut self) {}
            fn record(&mut self, _: &[Cell<'_>]) -> ControlFlow<()> {
                ControlFlow::Break(())
            }
        }
        match ask(&self.path, request, MAX_MEMORY, &budget, &mut Nothing)? {
            Got::Counted(rows) => Ok(Some(usize::try_from(rows).unwrap_or(usize::MAX))),
            Got::Ended(Ok(End::OutOfTime)) => Ok(None),
            Got::Ended(Err(error)) => Err(error),
            Got::Ended(Ok(_)) => Err(NOT_AN_ANSWER.to_string()),
        }
    }
}

/// What a process answered at last.
enum Got {
    Ended(Ended),
    Counted(u64),
}

/// The end of a reading; a count where a reading was asked is no answer.
fn ended(got: Result<Got, String>) -> Result<End, String> {
    match got? {
        Got::Ended(ended) => ended,
        Got::Counted(_) => Err(NOT_AN_ANSWER.to_string()),
    }
}

/// Starts a process on `path`, asks `request` of it and gives `sink` what
/// it answers, until the answer ends, the sink has enough or the budget is
/// over. The process ends with the call.
fn ask(
    path: &Path,
    request: Request,
    memory: u64,
    budget: &Budget,
    sink: &mut dyn RecordSink,
) -> Result<Got, String> {
    static NEVER: AtomicBool = AtomicBool::new(false);
    let stop = budget.stop().unwrap_or(&NEVER);
    // Over before it starts: no process at all.
    if budget.over() {
        return Ok(Got::Ended(Ok(End::OutOfTime)));
    }
    let mut request = request.encode();
    if request.len() > MAX_REQUEST as usize {
        return Err(QUERY_TOO_LONG.to_string());
    }
    let mut process = Process::start(ARG, path, memory).map_err(died)?;
    let mut replay = Replay::default();
    loop {
        // Between frames, as a reader here looks between records: a frame
        // that is already there would come before the wait looked at Esc.
        if budget.over() {
            return Ok(Got::Ended(Ok(End::OutOfTime)));
        }
        let time = budget.time_left().unwrap_or(NO_DEADLINE);
        let frame = match process.ask_frame(&request, MAX_EVENTS, time, stop) {
            Ok(frame) => frame,
            // As a reader here ends when its budget is over.
            Err(Death::TooLong | Death::Cancelled) => return Ok(Got::Ended(Ok(End::OutOfTime))),
            Err(death) => return Err(died(death)),
        };
        match replay.frame(&frame, sink) {
            Ok(Answer::More) => request = Request::Next.encode(),
            Ok(Answer::Ended(ended)) => return Ok(Got::Ended(ended)),
            Ok(Answer::Counted(rows)) => return Ok(Got::Counted(rows)),
            // The process is ended as it is dropped: it has no more to say
            // that anyone wants.
            Ok(Answer::Stopped) => return Ok(Got::Ended(Ok(End::Refused))),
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
        let request = Request::Read {
            format: PARQUET,
            part: Part::First,
        };
        let ended = ended(ask(&path, request, 128 << 20, &forever(), &mut kept));
        assert_eq!(ended, Err(died(Death::OutOfMemory)));
        assert_eq!(kept.records(), 0);
    }

    /// A database of `rows` rows in table `t` (a number, a text and a
    /// blob), a second table and a view.
    fn database(path: &Path, rows: usize) -> rusqlite::Connection {
        let mut conn = rusqlite::Connection::open(path).unwrap();
        conn.execute_batch(
            "CREATE TABLE t (n INTEGER PRIMARY KEY, s TEXT, b BLOB); \
             CREATE TABLE other (x REAL); INSERT INTO other VALUES (1.5), (NULL); \
             CREATE VIEW odd AS SELECT n, s FROM t WHERE n % 2 = 1;",
        )
        .unwrap();
        let tx = conn.transaction().unwrap();
        for n in 0..rows as i64 {
            tx.execute(
                "INSERT INTO t VALUES (?1, ?2, ?3)",
                rusqlite::params![n, format!("row {n:0100}"), n.to_le_bytes()],
            )
            .unwrap();
        }
        tx.commit().unwrap();
        conn
    }

    /// What the reader of `records` gives with no process between.
    fn sqlite_here(path: &Path, part: SqlitePart<'_>) -> (Ended, Kept) {
        let mut kept = Kept::default();
        let ended = crate::viewer::records::read_sqlite(path, part, forever(), &mut kept);
        (ended, kept)
    }

    #[test]
    fn a_database_reads_the_same_through_the_process() {
        let tmp = crate::testing::tempdir();
        // A name that a URI would read otherwise.
        let path = tmp.path().join("a b#c?d%41é.db");
        drop(database(&path, 30_000));
        for part in [
            SqlitePart::First,
            SqlitePart::Table("t"),
            SqlitePart::Table("odd"),
            SqlitePart::Query("SELECT s, n * 2 AS twice FROM t WHERE n < 10 ORDER BY n DESC"),
            // Errors: of the query, and of what only reads.
            SqlitePart::Query("SELECT nothing FROM nowhere"),
            SqlitePart::Query("DELETE FROM t"),
            SqlitePart::Query("SELECT 1; SELECT 2"),
        ] {
            let mut kept = Kept::default();
            let ended = read_sqlite(&path, part, &forever(), &mut kept);
            let (expected, here) = sqlite_here(&path, part);
            assert_eq!(ended, expected, "{part:?}");
            assert!(kept.events == here.events, "{part:?}");
        }
        let mut kept = Kept::default();
        assert_eq!(
            read_sqlite(&path, SqlitePart::Table("t"), &forever(), &mut kept),
            Ok(End::Complete)
        );
        assert_eq!(kept.records(), 30_000);

        // Not a database, and no file at all: the reader's own errors.
        let not = tmp.path().join("not.db");
        std::fs::write(&not, "not a database, whatever its name says").unwrap();
        for path in [not, tmp.path().join("none.db")] {
            let mut kept = Kept::default();
            let ended = read_sqlite(&path, SqlitePart::First, &forever(), &mut kept);
            assert!(ended.is_err());
            assert_eq!(ended, sqlite_here(&path, SqlitePart::First).0);
        }
    }

    #[test]
    fn a_window_and_a_count_come_from_the_process() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("t.db");
        drop(database(&path, 30_000));
        let table = SqlitePart::Table("t");
        let mut rows = SqliteApart::new(&path, table);
        assert_eq!(rows.count(forever(), &mut |_, _| ()), Ok(Some(30_000)));

        // From a row on, to the end: the records alone, and the same ones.
        let mut kept = Kept::default();
        assert_eq!(
            rows.read_from(29_000, forever(), &mut kept),
            Ok(End::Complete)
        );
        let conn = &mut crate::viewer::records::open_sqlite(&path).unwrap();
        let query = crate::viewer::records::SqliteQuery::new(conn, table).unwrap();
        let mut here = Kept::default();
        query.read_from(conn, 29_000, forever(), &mut here).unwrap();
        assert_eq!(kept.records(), 1000);
        assert!(kept.events == here.events);

        // A window takes what it shows and no more; the same source again.
        let mut kept = Kept {
            stop: Some(50),
            ..Kept::default()
        };
        assert_eq!(rows.read_from(10, forever(), &mut kept), Ok(End::Refused));
        assert_eq!(kept.records(), 50);

        // A typed query: counted, and refused when it does more than read.
        let typed = SqlitePart::Query("SELECT n FROM t WHERE n < 7; -- the first");
        let mut rows = SqliteApart::new(&path, typed);
        assert_eq!(rows.count(forever(), &mut |_, _| ()), Ok(Some(7)));
        let mut writes = SqliteApart::new(&path, SqlitePart::Query("DROP TABLE t"));
        assert!(writes.count(forever(), &mut |_, _| ()).is_err());
        assert!(
            writes
                .read_from(0, forever(), &mut Kept::default())
                .is_err()
        );

        // Over before it starts, and a query longer than a request.
        let over = Budget::new(Duration::ZERO, u64::MAX);
        assert_eq!(rows.count(over, &mut |_, _| ()), Ok(None));
        let long = format!("SELECT '{}'", "x".repeat(MAX_REQUEST as usize));
        let mut kept = Kept::default();
        assert_eq!(
            read_sqlite(&path, SqlitePart::Query(&long), &forever(), &mut kept),
            Err(QUERY_TOO_LONG.to_string())
        );
    }

    /// A sort of more rows than SQLite keeps in memory by default would go
    /// to a temporary file, which the process may not create.
    #[test]
    fn a_large_sort_stays_in_memory() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("t.db");
        drop(database(&path, 200_000));
        let sorted = SqlitePart::Query("SELECT s, n FROM t ORDER BY s DESC, b");
        let mut kept = Kept {
            stop: Some(3),
            ..Kept::default()
        };
        assert_eq!(
            read_sqlite(&path, sorted, &forever(), &mut kept),
            Ok(End::Refused)
        );
        let grouped = SqlitePart::Query("SELECT s, count(*) FROM t GROUP BY s ORDER BY 2, 1");
        let mut rows = SqliteApart::new(&path, grouped);
        assert_eq!(rows.count(forever(), &mut |_, _| ()), Ok(Some(200_000)));
    }

    /// A database in WAL mode, with changes not yet in the database file
    /// and its writer still there: read as it was at the last checkpoint,
    /// with nothing created beside it, and the pending changes said.
    #[test]
    fn a_database_in_wal_is_read_as_it_is_on_disk() {
        use crate::viewer::records::sqlite_pending;
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("t.db");
        let writer = database(&path, 10);
        assert_eq!(sqlite_pending(&path), None);
        writer
            .query_row("PRAGMA journal_mode = WAL", [], |_| Ok(()))
            .unwrap();
        writer
            .execute_batch(
                "PRAGMA wal_checkpoint(TRUNCATE); INSERT INTO t VALUES (100, 'new', NULL);",
            )
            .unwrap();
        assert!(sqlite_pending(&path).unwrap().contains("WAL"));
        let before: Vec<_> = std::fs::read_dir(tmp.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();

        let mut kept = Kept::default();
        let ended = read_sqlite(&path, SqlitePart::Table("t"), &forever(), &mut kept);
        assert_eq!(ended, Ok(End::Complete));
        assert_eq!(kept.records(), 10, "the row in the WAL is not seen");
        let mut after: Vec<_> = std::fs::read_dir(tmp.path())
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        let mut before = before;
        before.sort();
        after.sort();
        assert_eq!(before, after);

        // Its writer gone, the WAL is in the database and its file removed.
        drop(writer);
        assert_eq!(sqlite_pending(&path), None);
        let mut kept = Kept::default();
        read_sqlite(&path, SqlitePart::Table("t"), &forever(), &mut kept).unwrap();
        assert_eq!(kept.records(), 11);

        // The same database, still in WAL mode, in a folder where nothing
        // can be created.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(tmp.path(), std::fs::Permissions::from_mode(0o555)).unwrap();
            let mut kept = Kept::default();
            let ended = read_sqlite(&path, SqlitePart::Table("t"), &forever(), &mut kept);
            std::fs::set_permissions(tmp.path(), std::fs::Permissions::from_mode(0o755)).unwrap();
            assert_eq!(ended, Ok(End::Complete));
            assert_eq!(kept.records(), 11);
        }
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

    /// `cargo build --release && XY_TABLE_ROWS=1000000 cargo test --release
    /// sqlite_process_measure -- --ignored --nocapture`. What a process for
    /// each reading costs on a database: the first rows, a window far from
    /// the start, and the count, here and through the process.
    #[test]
    #[ignore]
    fn sqlite_process_measure() {
        use crate::viewer::records::{SqliteQuery, open_sqlite, read_sqlite_on};
        let rows: usize = std::env::var("XY_TABLE_ROWS")
            .ok()
            .and_then(|n| n.parse().ok())
            .unwrap_or(1_000_000);
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("t.db");
        drop(database(&path, rows));
        let size = std::fs::metadata(&path).unwrap().len();
        eprintln!("{rows} rows, {} MiB on disk", size >> 20);
        let table = SqlitePart::Table("t");
        let window = || Kept {
            stop: Some(2000),
            ..Kept::default()
        };
        for round in 0..3 {
            let started = Instant::now();
            let conn = &mut open_sqlite(&path).unwrap();
            read_sqlite_on(conn, table, forever(), &mut window()).unwrap();
            let first = started.elapsed();
            let started = Instant::now();
            let query = SqliteQuery::new(conn, table).unwrap();
            query
                .read_from(conn, rows / 2, forever(), &mut window())
                .unwrap();
            let far = started.elapsed();
            let started = Instant::now();
            query.count(conn, forever()).unwrap();
            let count = started.elapsed();
            eprintln!("round {round} here:    first {first:.1?}, far {far:.1?}, count {count:.1?}");

            let started = Instant::now();
            read_sqlite(&path, table, &forever(), &mut window()).unwrap();
            let first = started.elapsed();
            let mut apart = SqliteApart::new(&path, table);
            let started = Instant::now();
            apart.read_from(rows / 2, forever(), &mut window()).unwrap();
            let far = started.elapsed();
            let started = Instant::now();
            apart.count(forever(), &mut |_, _| ()).unwrap();
            let count = started.elapsed();
            eprintln!("round {round} process: first {first:.1?}, far {far:.1?}, count {count:.1?}");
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
