//! The process that reads a table: `xy --table-worker MEMORY PATH [free]`,
//! as the PDF's (`crate::viewer::pdf::worker`). It puts the ceiling on its
//! own memory, reads the first request (which says what the file is), opens
//! the file, shuts itself in (`crate::viewer::worker::sandbox`) before
//! reading a byte of it, then answers the requests on stdin, on stdout. It
//! reads one file in its life.
//!
//! The time is the viewer's to keep: it kills the process when the time is
//! up or on Esc. Nothing here looks at a clock.

use std::fs::File;
use std::io::{self, BufWriter, Read, Write};
use std::ops::ControlFlow;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use super::protocol::{
    BATCH_BYTES, Batch, Ended, FIRST_BATCH_BYTES, Format, MAX_REQUEST, Part, READY, Refusal,
    Request,
};
use crate::viewer::records::{self, Budget, Cell, RecordSink, Structure};
use crate::viewer::worker::frames::{read_frame, write_frame};
use crate::viewer::worker::limits;
use crate::viewer::worker::sandbox::{self, Calls};

/// The argument that starts this process.
pub const ARG: &str = "--table-worker";

/// What a reading that panicked ends with.
pub const PANICKED: &str = "The reader failed on this file";
/// What a reading ends with at a record over `protocol::MAX_RECORD`.
pub const TOO_LARGE: &str = "A record is too large to be read";

/// The file, opened before the process was shut in, as the first request
/// asked to read it.
enum Opened {
    /// A file read through its descriptor; `None` if it could not be opened.
    File(Option<File>),
    /// A database, or why it could not be opened.
    Sqlite(Result<rusqlite::Connection, String>),
}

/// Runs the process; the exit code.
pub fn run(mut args: impl Iterator<Item = std::ffi::OsString>) -> i32 {
    let memory = args
        .next()
        .and_then(|m| m.to_str()?.parse::<u64>().ok())
        .unwrap_or(super::protocol::MAX_MEMORY);
    let Some(path) = args.next() else {
        return 2;
    };
    let path = Path::new(&path);
    let free = args
        .next()
        .is_some_and(|a| a == crate::viewer::worker::FREE);
    limits::apply(memory);
    // A panic ends the reading with an error. Its message alone goes to
    // stderr, which the viewer keeps the end of: a backtrace would open
    // files, which the process may no longer do.
    std::panic::set_hook(Box::new(|info| {
        let _ = writeln!(io::stderr(), "{info}");
    }));
    #[cfg(debug_assertions)]
    if let Some(what) = args.next() {
        let file = File::open(path).ok();
        if !free {
            sandbox::shut_in(file.as_ref(), Calls::Seeks);
        }
        return sandbox::probe(&what.to_string_lossy(), path);
    }
    // The first request says what the file is, and so how it is opened. It
    // comes from the viewer, and is read before the process is shut in;
    // nothing of the file is.
    let mut input = io::stdin().lock();
    let Ok(Some(first)) = read_frame(&mut input, MAX_REQUEST) else {
        return 0;
    };
    let asked = Request::decode(&first);
    let mut opened = match asked.as_ref().ok().and_then(Request::format) {
        // SQLite opens by the name, not by a descriptor already open, and
        // reads nothing until the first statement (`records::open_sqlite`).
        Some(Format::Sqlite) => Opened::Sqlite(records::open_sqlite(path)),
        _ => Opened::File(File::open(path).ok()),
    };
    if !free {
        let file = match &opened {
            Opened::File(file) => file.as_ref(),
            Opened::Sqlite(_) => None,
        };
        sandbox::shut_in(file, Calls::Seeks);
    }
    // The first request again, before the rest of the input.
    let mut again = Vec::new();
    if write_frame(&mut again, &first).is_err() {
        return 2;
    }
    let mut output = BufWriter::new(io::stdout().lock());
    // Started and shut in: the time of the reading is counted from here.
    if write_frame(&mut output, &READY).is_err() || output.flush().is_err() {
        return 0;
    }
    serve(
        &mut opened,
        path,
        &mut io::Cursor::new(again).chain(input),
        &mut output,
    );
    0
}

/// Answers requests until the input ends or the output breaks.
/// `path` is only shown, in the errors of a reader.
fn serve(opened: &mut Opened, path: &Path, input: &mut impl Read, output: &mut impl Write) {
    while let Ok(Some(frame)) = read_frame(input, MAX_REQUEST) {
        let alive = match Request::decode(&frame) {
            // A `Next` with no reading going on.
            Ok(Request::Next) | Err(_) => {
                write_frame(output, &Refusal::BadRequest.encode()).is_ok()
            }
            Ok(request) => answer(opened, path, request, input, output),
        };
        if !alive {
            return;
        }
    }
}

/// Answers one request that reads; `false` once the viewer is gone.
fn answer(
    opened: &mut Opened,
    path: &Path,
    request: Request,
    input: &mut impl Read,
    output: &mut impl Write,
) -> bool {
    // No deadline and nobody to stop it: the viewer ends the process.
    let budget = Budget::cancellable(u64::MAX, Arc::new(AtomicBool::new(false)));
    match (opened, request) {
        (
            Opened::File(file),
            Request::Read {
                format: Format::Parquet,
                part: Part::First,
            },
        ) => match file.as_ref().map(File::try_clone) {
            Some(Ok(file)) => reading(input, output, |pipe| {
                records::read_parquet_file(file, budget, pipe)
            }),
            _ => write_frame(output, &Refusal::Unreadable.encode()).is_ok(),
        },
        (
            Opened::File(file),
            Request::Read {
                format,
                part: Part::Sheet { index, unpacked },
            },
        ) => match (format.book(), file.as_ref().map(File::try_clone)) {
            (Some(book), Some(Ok(file))) => reading(input, output, |pipe| {
                let sheet = usize::try_from(index).unwrap_or(usize::MAX);
                // The limit of what it unpacks to is the viewer's.
                let budget = Budget::cancellable(unpacked, Arc::new(AtomicBool::new(false)));
                records::read_spreadsheet_file(file, path, book, sheet, budget, pipe)
            }),
            (Some(_), _) => write_frame(output, &Refusal::Unreadable.encode()).is_ok(),
            (None, _) => write_frame(output, &Refusal::BadRequest.encode()).is_ok(),
        },
        (
            Opened::Sqlite(conn),
            Request::Read {
                format: Format::Sqlite,
                part,
            },
        ) => reading(input, output, |pipe| {
            records::read_sqlite_on(
                conn.as_mut().map_err(|e| e.clone())?,
                part.as_sqlite(),
                budget,
                pipe,
            )
        }),
        (
            Opened::Sqlite(conn),
            Request::Window {
                format: Format::Sqlite,
                part,
                from,
            },
        ) => reading(input, output, |pipe| {
            let conn = conn.as_mut().map_err(|e| e.clone())?;
            let query = records::SqliteQuery::new(conn, part.as_sqlite())?;
            let from = usize::try_from(from).map_err(|_| "row out of range".to_string())?;
            pipe.columns(&query.names(conn)?);
            query.read_from(conn, from, budget, pipe)
        }),
        (
            Opened::Sqlite(conn),
            Request::Count {
                format: Format::Sqlite,
                part,
            },
        ) => {
            let counted = catch_unwind(AssertUnwindSafe(|| {
                let conn = conn.as_mut().map_err(|e| e.clone())?;
                records::SqliteQuery::new(conn, part.as_sqlite())?.count(conn, budget)
            }));
            let frame = match counted {
                Ok(Ok(Some(rows))) => Batch::default().counted(rows as u64),
                Ok(Ok(None)) => Batch::default().end(&Ok(records::End::OutOfTime)),
                Ok(Err(error)) => Batch::default().end(&Err(error)),
                Err(_) => Batch::default().end(&Err(PANICKED.to_string())),
            };
            write_frame(output, &frame).is_ok()
        }
        // Not what the file was opened as, or what its format has not.
        _ => write_frame(output, &Refusal::BadRequest.encode()).is_ok(),
    }
}

/// Runs `read` to its end, a batch of what it gives to a frame; `false`
/// once the viewer is gone.
fn reading<R: Read, W: Write>(
    input: &mut R,
    output: &mut W,
    read: impl FnOnce(&mut Pipe<'_, R, W>) -> Ended,
) -> bool {
    let mut pipe = Pipe {
        batch: Batch::default(),
        most: FIRST_BATCH_BYTES,
        input,
        output,
        gone: false,
        too_large: false,
    };
    let read = catch_unwind(AssertUnwindSafe(|| read(&mut pipe)));
    if pipe.gone {
        return false;
    }
    let ended: Ended = match read {
        Err(_) => Err(PANICKED.to_string()),
        Ok(_) if pipe.too_large => Err(TOO_LARGE.to_string()),
        Ok(ended) => ended,
    };
    write_frame(pipe.output, &pipe.batch.end(&ended)).is_ok()
}

/// The reader's sink in the process: gathers what it is given into a batch,
/// and sends the batch once it is large enough.
struct Pipe<'a, R, W> {
    batch: Batch,
    /// The bytes the batch is sent at: fewer for the first.
    most: usize,
    input: &'a mut R,
    output: &'a mut W,
    /// The viewer stopped asking, or asked something else.
    gone: bool,
    too_large: bool,
}

impl<R: Read, W: Write> Pipe<'_, R, W> {
    /// Sends the batch and waits for the viewer to ask for more.
    fn send(&mut self) -> ControlFlow<()> {
        let frame = std::mem::take(&mut self.batch).more();
        self.most = BATCH_BYTES;
        let asked = write_frame(self.output, &frame)
            .and_then(|()| read_frame(self.input, MAX_REQUEST))
            .ok()
            .flatten()
            .and_then(|frame| Request::decode(&frame).ok());
        if asked == Some(Request::Next) {
            ControlFlow::Continue(())
        } else {
            self.gone = true;
            ControlFlow::Break(())
        }
    }
}

impl<R: Read, W: Write> RecordSink for Pipe<'_, R, W> {
    fn sheets(&mut self, names: &[String], current: usize) {
        self.batch.sheets(names, current);
    }

    fn first_view(&mut self, index: usize) {
        self.batch.first_view(index);
    }

    fn columns(&mut self, names: &[String]) {
        self.batch.columns(names);
    }

    fn columns_cut(&mut self) {
        self.batch.columns_cut();
    }

    fn structure(&mut self, structure: Structure) {
        self.batch.structure(&structure);
    }

    fn record(&mut self, cells: &[Cell<'_>]) -> ControlFlow<()> {
        if !self.batch.record(cells) {
            self.too_large = true;
            return ControlFlow::Break(());
        }
        if self.batch.len() >= self.most {
            return self.send();
        }
        ControlFlow::Continue(())
    }
}

#[cfg(test)]
pub mod tests {
    use super::super::protocol::testing::{Event, Kept};
    use super::super::protocol::{Answer, MAX_EVENTS, Replay};
    use super::*;
    use crate::viewer::records::End;
    use std::io::Cursor;

    /// A Parquet file of `rows` rows: a number, a text of `width` bytes and
    /// a flag that is sometimes missing.
    pub fn parquet(path: &std::path::Path, rows: usize, width: usize) {
        use arrow_array::{BooleanArray, Int64Array, RecordBatch, StringArray};
        use arrow_schema::{DataType, Field, Schema};
        use parquet::arrow::arrow_writer::ArrowWriter;

        let schema = Arc::new(Schema::new(vec![
            Field::new("n", DataType::Int64, false),
            Field::new("text", DataType::Utf8, false),
            Field::new("odd", DataType::Boolean, true),
        ]));
        let mut writer =
            ArrowWriter::try_new(File::create(path).unwrap(), schema.clone(), None).unwrap();
        for start in (0..rows).step_by(1000) {
            let some = start..rows.min(start + 1000);
            let batch = RecordBatch::try_new(
                schema.clone(),
                vec![
                    Arc::new(Int64Array::from_iter_values(some.clone().map(|i| i as i64))),
                    Arc::new(StringArray::from_iter_values(
                        some.clone().map(|i| format!("{i:0width$}")),
                    )),
                    Arc::new(BooleanArray::from_iter(
                        some.map(|i| (i % 5 != 0).then_some(i % 2 == 1)),
                    )),
                ],
            )
            .unwrap();
            writer.write(&batch).unwrap();
        }
        writer.close().unwrap();
    }

    /// What the reader gives with no process between.
    pub fn straight(path: &std::path::Path) -> (Ended, Vec<Event>) {
        let mut kept = Kept::default();
        let budget = Budget::cancellable(u64::MAX, Arc::new(AtomicBool::new(false)));
        let ended = records::read_parquet(path, budget, &mut kept);
        (ended, kept.events)
    }

    /// Runs `serve` on the requests and replays the frames it answers.
    fn served(file: Option<File>, requests: &[Request]) -> (Vec<Answer>, Kept) {
        let mut input = Vec::new();
        for request in requests {
            write_frame(&mut input, &request.encode()).unwrap();
        }
        let mut output = Vec::new();
        serve(
            &mut Opened::File(file),
            Path::new("shown"),
            &mut Cursor::new(input),
            &mut output,
        );
        let mut frames = Cursor::new(output);
        let mut kept = Kept::default();
        let mut replay = Replay::default();
        let mut answers = Vec::new();
        while let Some(frame) = read_frame(&mut frames, MAX_EVENTS).unwrap() {
            answers.push(replay.frame(&frame, &mut kept).unwrap());
        }
        (answers, kept)
    }

    const READ: Request = Request::Read {
        format: Format::Parquet,
        part: Part::First,
    };

    #[test]
    fn a_small_table_is_one_frame_with_what_the_reader_gives() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("t.parquet");
        parquet(&path, 100, 4);
        let (answers, kept) = served(File::open(&path).ok(), &[READ]);
        assert_eq!(answers, [Answer::Ended(Ok(End::Complete))]);
        let (ended, events) = straight(&path);
        assert_eq!(ended, Ok(End::Complete));
        assert_eq!(kept.events, events);
        assert_eq!(kept.records(), 100);
    }

    #[test]
    fn a_large_table_comes_a_batch_at_a_time_as_it_is_asked_for() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("t.parquet");
        // About 3 MiB of text: more than one frame that says more, then the
        // last; a `Next` after it finds no reading going on.
        parquet(&path, 3000, 1000);
        let file = || File::open(&path).ok();
        let asked = [
            READ,
            Request::Next,
            Request::Next,
            Request::Next,
            Request::Next,
        ];
        let (answers, kept) = served(file(), &asked);
        let more = answers.iter().take_while(|a| **a == Answer::More).count();
        assert!((2..=3).contains(&more), "{answers:?}");
        assert_eq!(answers[more], Answer::Ended(Ok(End::Complete)));
        assert!(
            answers[more + 1..]
                .iter()
                .all(|a| *a == Answer::Failed(Refusal::BadRequest))
        );
        assert_eq!(answers.len(), asked.len());
        assert!(kept.events == straight(&path).1);

        // Not asked for more, the process sends no more and ends.
        let (answers, kept) = served(file(), &[READ]);
        assert_eq!(answers, [Answer::More]);
        assert!(kept.records() < 3000);
        // Asked something else in the middle, the same.
        let (answers, _) = served(file(), &[READ, READ, Request::Next]);
        assert_eq!(answers, [Answer::More]);
    }

    #[test]
    fn what_cannot_be_read_is_said() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("t.parquet");
        std::fs::write(&path, "not a table at all").unwrap();
        let (answers, kept) = served(File::open(&path).ok(), &[READ, READ]);
        // The reader's own error, as with no process between; the process
        // lives on and answers again.
        let (ended, _) = straight(&path);
        assert!(ended.is_err());
        assert_eq!(
            answers,
            [Answer::Ended(ended.clone()), Answer::Ended(ended)]
        );
        assert!(kept.events.is_empty());

        // No file, a `Next` with no reading, a frame that is no request.
        let (answers, _) = served(None, &[READ]);
        assert_eq!(answers, [Answer::Failed(Refusal::Unreadable)]);
        let (answers, _) = served(File::open(&path).ok(), &[Request::Next]);
        assert_eq!(answers, [Answer::Failed(Refusal::BadRequest)]);
        let mut input = Vec::new();
        write_frame(&mut input, &[0xee]).unwrap();
        let mut output = Vec::new();
        serve(
            &mut Opened::File(None),
            Path::new("shown"),
            &mut Cursor::new(input),
            &mut output,
        );
        let frame = read_frame(&mut &output[..], 64).unwrap().unwrap();
        assert_eq!(frame, Refusal::BadRequest.encode());
    }
}
