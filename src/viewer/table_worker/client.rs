//! The viewer's side of the process that reads a table: starts it, asks for
//! the reading, and gives the sink what comes, checked (`protocol`). The
//! deadline and Esc of the budget are kept here: when either comes the
//! process is killed, whatever it was doing.

use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

use super::protocol::{
    Answer, Ended, Format, MAX_EVENTS, MAX_MEMORY, MAX_REQUEST, Part, READY, Refusal, Replay,
    Request,
};
use super::worker::ARG;
use crate::viewer::records::{
    Book, Budget, Cell, End, PARQUET_NOT_OPENED, Progress, RecordSink, RowSource, SHEET_NOT_OPENED,
    SqlitePart,
};
use crate::viewer::worker::process::{Death, Process};

/// How long a reading with no deadline waits for a frame: a day. Esc stops
/// it before.
const NO_DEADLINE: Duration = Duration::from_secs(24 * 60 * 60);

/// How long the process has to start, read the request, open the file and
/// shut itself in. Esc stops the wait before.
const START_TIME: Duration = Duration::from_secs(5);

/// What a reading ends with when the process answers what is no answer.
pub const NOT_AN_ANSWER: &str = "The reader of the table answered something that is not an answer";

/// The memory of a process that reads for Autoview, which runs on whatever
/// file the cursor passes over.
pub const AUTOVIEW_MEMORY: u64 = 256 << 20;

/// Whether the processes that read tables are shut in: where the kernel
/// enforces the seccomp filter (Linux on x86_64 and aarch64; asked of the
/// kernel once, not taken from the name of the system), unless the
/// configuration turned that off (`sandbox`).
pub fn shut_in() -> bool {
    use crate::viewer::worker::process::{sandbox_on, shut_here, shut_in_enough};
    // The option first: with it off, no process is started to ask.
    sandbox_on() && shut_in_enough(true, shut_here())
}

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
    ended(ask(path, Request::Read { format, part }, budget, sink))
}

/// Reads a sheet (by position) of a spreadsheet in a process apart, as
/// `records::read_spreadsheet_here` does here. The limit of what the file
/// unpacks to goes with the request, and the process checks it.
pub fn read_sheet(
    path: &Path,
    book: Book,
    sheet: usize,
    budget: &Budget,
    sink: &mut dyn RecordSink,
) -> Result<End, String> {
    // As in `read`: only to say why it cannot be opened.
    std::fs::File::open(path).map_err(|e| format!("{SHEET_NOT_OPENED}: {e}"))?;
    let request = Request::Read {
        format: Format::of(book),
        part: Part::Sheet {
            index: sheet as u64,
            unpacked: budget.unpacked(),
        },
    };
    ended(ask(path, request, budget, sink))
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
    ended(ask(path, request, budget, sink))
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
        ended(ask(&self.path, request, &budget, &mut records))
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
        match ask(&self.path, request, &budget, &mut Nothing)? {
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
    budget: &Budget,
    sink: &mut dyn RecordSink,
) -> Result<Got, String> {
    let memory = budget.memory().unwrap_or(MAX_MEMORY).min(MAX_MEMORY);
    static NEVER: AtomicBool = AtomicBool::new(false);
    let stop = budget.stop().unwrap_or(&NEVER);
    // Over before it starts: no process at all.
    if budget.over() {
        return Ok(Got::Ended(Ok(End::OutOfTime)));
    }
    let not_opened = match request.format().and_then(Format::book) {
        Some(_) => SHEET_NOT_OPENED,
        None => PARQUET_NOT_OPENED,
    };
    let request = request.encode();
    if request.len() > MAX_REQUEST as usize {
        return Err(QUERY_TOO_LONG.to_string());
    }
    let started = Instant::now();
    let mut process = Process::start(ARG, path, memory).map_err(died)?;
    // The process says when it has started and shut itself in, before it
    // reads the file. That wait has a time of its own, which the file
    // cannot stretch, and is not taken from the time of the reading.
    // The ceiling is the one of the frames that follow: the thread that
    // reads them may take the size of the next before it is asked for here.
    match process.ask_frame(&request, MAX_EVENTS, START_TIME, stop) {
        Ok(frame) if frame == READY => {}
        Ok(_) => {
            process.kill();
            return Err(NOT_AN_ANSWER.to_string());
        }
        Err(Death::TooLong | Death::Cancelled) => return Ok(Got::Ended(Ok(End::OutOfTime))),
        Err(death) => return Err(died(death)),
    }
    let budget = &budget.later(started.elapsed());
    let mut replay = Replay::default();
    // The first frame answers the request already sent.
    let mut next: Option<Vec<u8>> = None;
    loop {
        // Between frames, as a reader here looks between records: a frame
        // that is already there would come before the wait looked at Esc.
        if budget.over() {
            return Ok(Got::Ended(Ok(End::OutOfTime)));
        }
        let time = budget.time_left().unwrap_or(NO_DEADLINE);
        let frame = match &next {
            None => process.wait_frame(MAX_EVENTS, time, stop),
            Some(request) => process.ask_frame(request, MAX_EVENTS, time, stop),
        };
        let frame = match frame {
            Ok(frame) => frame,
            // As a reader here ends when its budget is over.
            Err(Death::TooLong | Death::Cancelled) => return Ok(Got::Ended(Ok(End::OutOfTime))),
            Err(death) => return Err(died(death)),
        };
        match replay.frame(&frame, sink) {
            Ok(Answer::More) => next = Some(Request::Next.encode()),
            Ok(Answer::Ended(ended)) => return Ok(Got::Ended(ended)),
            Ok(Answer::Counted(rows)) => return Ok(Got::Counted(rows)),
            // The process is ended as it is dropped: it has no more to say
            // that anyone wants.
            Ok(Answer::Stopped) => return Ok(Got::Ended(Ok(End::Refused))),
            Ok(Answer::Failed(Refusal::Unreadable)) => {
                return Err(format!("{not_opened}: it could not be read"));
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
        let ended = ended(ask(
            &path,
            request,
            &forever().with_memory(128 << 20),
            &mut kept,
        ));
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
        // A name that a URI would read otherwise. Windows takes no `?` in
        // the name of a file.
        let name = if cfg!(windows) {
            "a b#c%41é.db"
        } else {
            "a b#c?d%41é.db"
        };
        let path = tmp.path().join(name);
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

    /// An `.ods` with the tables given, as the XML of each.
    fn ods(path: &Path, tables: &str) {
        use std::io::Write;
        let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("mimetype", options).unwrap();
        zip.write_all(b"application/vnd.oasis.opendocument.spreadsheet")
            .unwrap();
        zip.start_file("META-INF/manifest.xml", options).unwrap();
        zip.write_all(b"<manifest/>").unwrap();
        zip.start_file("content.xml", options).unwrap();
        write!(
            zip,
            r#"<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0"><office:body><office:spreadsheet>{tables}</office:spreadsheet></office:body></office:document-content>"#
        )
        .unwrap();
        zip.finish().unwrap();
    }

    /// A row of an `.ods`: a text, a number and `empty` cells with nothing.
    fn ods_row(text: &str, number: f64, empty: usize) -> String {
        format!(
            r#"<table:table-row><table:table-cell office:value-type="string"><text:p>{text}</text:p></table:table-cell><table:table-cell office:value-type="float" office:value="{number}"/><table:table-cell table:number-columns-repeated="{empty}"/></table:table-row>"#
        )
    }

    /// A sheet of 1,048,576 rows of 20 numbers, in a file of a few hundred
    /// bytes: the reader of `.ods` keeps a cell in memory for each, some
    /// 600 MiB, before it gives a row.
    const REPEATED: &str = r#"<table:table table:name="s"><table:table-row table:number-rows-repeated="1048576"><table:table-cell table:number-columns-repeated="20" office:value-type="float" office:value="1"/></table:table-row></table:table>"#;

    fn sheet_here(path: &Path, sheet: usize, unpacked: u64) -> (Ended, Kept) {
        let mut kept = Kept::default();
        let budget = Budget::cancellable(unpacked, Arc::new(AtomicBool::new(false)));
        let book = Book::of(path).unwrap();
        let ended =
            crate::viewer::records::read_spreadsheet_here(path, book, sheet, budget, &mut kept);
        (ended, kept)
    }

    fn sheet_apart(path: &Path, sheet: usize, unpacked: u64) -> (Ended, Kept) {
        let mut kept = Kept::default();
        let budget = Budget::cancellable(unpacked, Arc::new(AtomicBool::new(false)));
        let book = Book::of(path).unwrap();
        let ended = read_sheet(path, book, sheet, &budget, &mut kept);
        (ended, kept)
    }

    #[test]
    fn a_sheet_reads_the_same_through_the_process() {
        let tmp = crate::testing::tempdir();
        let book = tmp.path().join("book.ods");
        // Rows enough for several frames, and a second sheet.
        let rows: String = (0..3000)
            .map(|i| ods_row(&format!("row {i:0600}"), i as f64 / 2.0, 3))
            .collect();
        ods(
            &book,
            &format!(
                r#"<table:table table:name="first">{rows}</table:table><table:table table:name="second é">{}</table:table>"#,
                ods_row("only", 7.0, 300)
            ),
        );
        let xls = tmp.path().join("book.xls");
        let made = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/data/book.xls");
        std::fs::copy(made, &xls).unwrap();
        let not = tmp.path().join("not.ods");
        std::fs::write(&not, "not a spreadsheet, whatever its name says").unwrap();
        let not_xls = tmp.path().join("not.xls");
        std::fs::write(&not_xls, "nor is this one").unwrap();

        // The last of each is a sheet the file has not.
        for (path, sheets) in [(&book, 0..3), (&xls, 0..2), (&not, 0..1), (&not_xls, 0..1)] {
            for sheet in sheets {
                let (ended, kept) = sheet_apart(path, sheet, u64::MAX);
                let (expected, here) = sheet_here(path, sheet, u64::MAX);
                assert_eq!(ended, expected, "{path:?} {sheet}");
                assert!(kept.events == here.events, "{path:?} {sheet}");
            }
        }
        let (ended, kept) = sheet_apart(&book, 0, u64::MAX);
        assert_eq!(ended, Ok(End::Complete));
        assert_eq!(kept.records(), 3000);
        let (ended, kept) = sheet_apart(&xls, 0, u64::MAX);
        assert_eq!(ended, Ok(End::Complete));
        assert_eq!(kept.records(), 4);

        // The limit of what the file unpacks to is checked by the process.
        let (ended, kept) = sheet_apart(&book, 0, 1 << 20);
        assert_eq!(ended, sheet_here(&book, 0, 1 << 20).0);
        assert!(ended.unwrap_err().contains("over the limit of 1 MiB"));
        assert!(kept.events.is_empty());

        // No file at all: said here, in the system's words.
        let none = tmp.path().join("none.ods");
        let (ended, _) = sheet_apart(&none, 0, u64::MAX);
        assert_eq!(ended, sheet_here(&none, 0, u64::MAX).0);
        assert!(ended.unwrap_err().starts_with(SHEET_NOT_OPENED));
    }

    #[test]
    fn a_sheet_that_repeats_a_row_ends_at_the_ceiling_of_memory() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("repeated.ods");
        ods(&path, REPEATED);
        assert!(std::fs::metadata(&path).unwrap().len() < 4096);
        let mut kept = Kept::default();
        let request = Request::Read {
            format: Format::Ods,
            part: Part::Sheet {
                index: 0,
                unpacked: u64::MAX,
            },
        };
        let ended = ended(ask(
            &path,
            request,
            &forever().with_memory(256 << 20),
            &mut kept,
        ));
        assert_eq!(ended, Err(died(Death::OutOfMemory)));
        assert_eq!(kept.records(), 0);
    }

    /// Esc while the reader builds the sheet, which nothing in it looks at.
    #[test]
    fn esc_while_a_sheet_is_built_ends_the_process() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("repeated.ods");
        ods(&path, REPEATED);
        let flag = Arc::new(AtomicBool::new(false));
        let budget = Budget::cancellable(u64::MAX, flag.clone());
        let esc = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            flag.store(true, Ordering::Relaxed);
            Instant::now()
        });
        let mut kept = Kept::default();
        let ended = read_sheet(&path, Book::Ods, 0, &budget, &mut kept);
        let after = esc.join().unwrap().elapsed();
        assert_eq!(ended, Ok(End::OutOfTime));
        assert_eq!(kept.records(), 0);
        assert!(after < Duration::from_secs(1), "{after:?}");
    }

    /// Not a test: what the process costs a sheet. `cargo test --release
    /// sheet_process_measure -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn sheet_process_measure() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("large.ods");
        let rows: String = (0..100_000)
            .map(|i| ods_row(&format!("row {i:040}"), i as f64, 3))
            .collect();
        ods(
            &path,
            &format!(r#"<table:table table:name="s">{rows}</table:table>"#),
        );
        let small = tmp.path().join("small.ods");
        ods(
            &small,
            &format!(
                r#"<table:table table:name="s">{}</table:table>"#,
                ods_row("only", 1.0, 3)
            ),
        );
        eprintln!("{} bytes", std::fs::metadata(&path).unwrap().len());
        for round in 0..3 {
            for (name, path) in [("small", &small), ("large", &path)] {
                let started = Instant::now();
                let (ended, kept) = sheet_here(path, 0, u64::MAX);
                let here = started.elapsed();
                assert_eq!(ended, Ok(End::Complete));
                let started = Instant::now();
                let (ended, apart) = sheet_apart(path, 0, u64::MAX);
                let process = started.elapsed();
                assert_eq!(ended, Ok(End::Complete));
                assert_eq!(kept.records(), apart.records());
                eprintln!("round {round} {name}: here {here:.1?}, process {process:.1?}");
            }
        }
        // What a small file can ask for: 95 cells in each of 1,048,576
        // rows, the most cells the reader takes, at the real ceiling.
        let most = tmp.path().join("most.ods");
        ods(
            &most,
            r#"<table:table table:name="s"><table:table-row table:number-rows-repeated="1048576"><table:table-cell table:number-columns-repeated="95" office:value-type="float" office:value="1"/></table:table-row></table:table>"#,
        );
        let started = Instant::now();
        let (ended, kept) = sheet_apart(&most, 0, u64::MAX);
        eprintln!(
            "most: {ended:?} after {:.1?}, {} records",
            started.elapsed(),
            kept.records()
        );
    }

    /// A file of 1.7 KB the fuzzer made (fuzz/README.md): a page in
    /// DELTA_BYTE_ARRAY says it holds about 2^56 values, and the `parquet` crate
    /// asks for memory for them all before it looks at the page. That ends
    /// the process, and only it.
    #[test]
    fn a_page_that_asks_for_petabytes_ends_the_process_alone() {
        let known =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("fuzz/known/parquet/delta-byte-array-count");
        // The folder is not in the package that goes to crates.io.
        if !known.is_file() {
            return;
        }
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("t.parquet");
        std::fs::copy(known, &path).unwrap();
        let mut kept = Kept::default();
        let ended = read(&path, PARQUET, &forever(), &mut kept);
        assert_eq!(ended, Err(died(Death::OutOfMemory)));
        assert_eq!(kept.records(), 0);
    }

    /// Another the fuzzer made, of 1.4 KB: a page of data says its values
    /// are in a dictionary, and the column has no dictionary page. The
    /// `parquet` crate panics (`expect`), which ends the reading with an
    /// error.
    #[test]
    fn a_page_with_no_dictionary_ends_the_reading_with_an_error() {
        let known = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("fuzz/known/parquet/dictionary-page-missing");
        if !known.is_file() {
            return;
        }
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("t.parquet");
        std::fs::copy(known, &path).unwrap();
        let mut kept = Kept::default();
        let ended = read(&path, PARQUET, &forever(), &mut kept);
        assert_eq!(ended, Err(super::super::worker::PANICKED.to_string()));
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
