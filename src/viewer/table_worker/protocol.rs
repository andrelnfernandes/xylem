//! The messages between the viewer and the process that reads a table
//! (`xy --table-worker`), each one a frame (`crate::viewer::worker::frames`).
//!
//! The process first says it is ready (`READY`): started, the file open,
//! shut in, nothing of the file read. The viewer counts the time of the
//! reading from there. Then the
//! viewer asks for a reading (`Read`, or `Window` for a table from one
//! of its rows on) and the process answers with what
//! the reader gives its sink (`RecordSink`), in the order it gives it: the
//! sheets, the columns, the structure, and the records, a batch to a frame.
//! A frame that does not end the reading is answered with `Next`: the
//! process sends no frame nobody asked for, so nothing piles up on the
//! viewer's side when it reads slower than the process. `Count` is answered
//! with the rows the table has.
//!
//! Nothing the process answers is trusted, since it comes from a hostile
//! file: every count has a ceiling, every text is UTF-8 of a bounded
//! length, and a record never has more cells than the columns named.

use std::borrow::Cow;
use std::io;
use std::ops::ControlFlow;

use crate::viewer::pdf::protocol::{Fields, bad, put_text};
use crate::viewer::records::{Book, Cell, End, MAX_COLS, RecordSink, SqlitePart, Structure};

/// The memory of the process.
pub const MAX_MEMORY: u64 = 2 << 30;
/// The longest query typed that is asked of the process: what SQLite
/// compiles at most (`records::SQLITE_SQL_BYTES`).
pub const MAX_QUERY: usize = 1 << 20;
/// The largest request: a query and what goes around it.
pub const MAX_REQUEST: u32 = (MAX_QUERY + 4096) as u32;
/// What the process gathers of a reading before it sends it.
pub const BATCH_BYTES: usize = 1 << 20;
/// What it gathers before the first frame of a reading: a screen of rows
/// comes before the megabyte after it is read, which matters to a reading
/// with 100 ms to show something (Autoview).
pub const FIRST_BATCH_BYTES: usize = 32 << 10;
/// The largest record passed whole: a larger one ends the reading with an
/// error.
pub const MAX_RECORD: usize = 256 << 20;
/// The largest frame of events: a batch, and the record that went past it.
pub const MAX_EVENTS: u32 = (BATCH_BYTES + MAX_RECORD + 4096) as u32;
/// The sheets or tables of a file that are named.
pub const MAX_SHEETS: usize = 10_000;
/// The bytes of a name (a sheet, a column) or of a text of the structure.
pub const MAX_NAME: usize = 64 << 10;
/// The titles of the structure, and so the texts of each of its rows.
pub const MAX_TITLES: usize = 16;
/// The lines the structure says about the whole.
pub const MAX_ABOUT: usize = 1024;
/// The bytes of the error a reading ends with.
pub const MAX_ERROR: usize = 4096;

const READ: u8 = 1;
const NEXT: u8 = 2;
const WINDOW: u8 = 3;
const COUNT: u8 = 4;

const FIRST: u8 = 0;
const TABLE: u8 = 1;
const QUERY: u8 = 2;
const SHEET: u8 = 3;

const EVENTS: u8 = 1;
const FAILED: u8 = 2;

/// The frame the process sends once it has read the first request, opened
/// the file and shut itself in, before it reads a byte of the file. The
/// time a reading may take is counted from it: starting a process takes
/// what the system takes (tens of milliseconds on Windows), and nothing in
/// the file changes that.
pub const READY: [u8; 1] = [3];

const SHEETS: u8 = 1;
const FIRST_VIEW: u8 = 2;
const COLUMNS: u8 = 3;
const COLUMNS_CUT: u8 = 4;
const STRUCTURE: u8 = 5;
const RECORD: u8 = 6;
/// What a frame of events ends with: more to come, or how the reading ended.
const MORE: u8 = 0x40;
const COMPLETE: u8 = 0x41;
const REFUSED: u8 = 0x42;
const OUT_OF_TIME: u8 = 0x43;
const ERROR: u8 = 0x44;
const COUNTED: u8 = 0x45;

const NULL: u8 = 0;
const FALSE: u8 = 1;
const TRUE: u8 = 2;
const INT: u8 = 3;
const FLOAT: u8 = 4;
const TEXT: u8 = 5;
const BYTES: u8 = 6;

/// The formats the process reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Parquet,
    Sqlite,
    /// A spreadsheet, as `calamine` reads each kind.
    Ods,
    Xls,
    Xlsx,
    Xlsb,
}

impl Format {
    fn code(self) -> u8 {
        match self {
            Format::Parquet => 1,
            Format::Sqlite => 2,
            Format::Ods => 3,
            Format::Xls => 4,
            Format::Xlsx => 5,
            Format::Xlsb => 6,
        }
    }

    fn from_code(code: u8) -> Option<Format> {
        match code {
            1 => Some(Format::Parquet),
            2 => Some(Format::Sqlite),
            3 => Some(Format::Ods),
            4 => Some(Format::Xls),
            5 => Some(Format::Xlsx),
            6 => Some(Format::Xlsb),
            _ => None,
        }
    }

    /// The format of a spreadsheet.
    pub fn of(book: Book) -> Format {
        match book {
            Book::Ods => Format::Ods,
            Book::Xls => Format::Xls,
            Book::Xlsx => Format::Xlsx,
            Book::Xlsb => Format::Xlsb,
        }
    }

    /// The spreadsheet the format is; none for what is not one.
    pub fn book(self) -> Option<Book> {
        match self {
            Format::Ods => Some(Book::Ods),
            Format::Xls => Some(Book::Xls),
            Format::Xlsx => Some(Book::Xlsx),
            Format::Xlsb => Some(Book::Xlsb),
            Format::Parquet | Format::Sqlite => None,
        }
    }
}

/// What of the file is read: `records::SqlitePart`, owning its text, or a
/// sheet. A format with one table only has `First`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Part {
    First,
    /// A table or a view, by its name.
    Table(String),
    /// What the user typed.
    Query(String),
    /// A sheet of a spreadsheet, by its position, and the most the file may
    /// unpack to (`Budget`), which the process checks before it reads.
    Sheet {
        index: u64,
        unpacked: u64,
    },
}

impl Part {
    pub fn of(part: SqlitePart<'_>) -> Part {
        match part {
            SqlitePart::First => Part::First,
            SqlitePart::Table(table) => Part::Table(table.to_string()),
            SqlitePart::Query(query) => Part::Query(query.to_string()),
        }
    }

    pub fn as_sqlite(&self) -> SqlitePart<'_> {
        match self {
            Part::First => SqlitePart::First,
            Part::Table(table) => SqlitePart::Table(table),
            Part::Query(query) => SqlitePart::Query(query),
            // Asked of a database, which has none: its first table.
            Part::Sheet { .. } => SqlitePart::First,
        }
    }

    fn put(&self, out: &mut Vec<u8>) {
        match self {
            Part::First => out.push(FIRST),
            Part::Table(text) => {
                out.push(TABLE);
                put_text(out, text);
            }
            Part::Query(text) => {
                out.push(QUERY);
                put_text(out, text);
            }
            Part::Sheet { index, unpacked } => {
                out.push(SHEET);
                out.extend_from_slice(&index.to_le_bytes());
                out.extend_from_slice(&unpacked.to_le_bytes());
            }
        }
    }

    fn take(f: &mut Fields<'_>) -> io::Result<Part> {
        Ok(match f.u8()? {
            FIRST => Part::First,
            TABLE => Part::Table(f.text(MAX_QUERY)?),
            QUERY => Part::Query(f.text(MAX_QUERY)?),
            SHEET => Part::Sheet {
                index: f.u64()?,
                unpacked: f.u64()?,
            },
            _ => return Err(bad("part")),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Request {
    /// Read `part` of the file, as `format`, from its start: the sheets,
    /// the columns, the structure and the records.
    Read { format: Format, part: Part },
    /// The records of `part` from row `from` (from 0) on, and the columns
    /// before them: what a window over the table asks as it moves.
    Window {
        format: Format,
        part: Part,
        from: u64,
    },
    /// How many rows `part` has.
    Count { format: Format, part: Part },
    /// Go on with the reading: the last frame was taken.
    Next,
}

impl Request {
    /// The format the request reads the file as; none for `Next`.
    pub fn format(&self) -> Option<Format> {
        match self {
            Request::Read { format, .. }
            | Request::Window { format, .. }
            | Request::Count { format, .. } => Some(*format),
            Request::Next => None,
        }
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match self {
            Request::Read { format, part } => {
                out.extend([READ, format.code()]);
                part.put(&mut out);
            }
            Request::Window { format, part, from } => {
                out.extend([WINDOW, format.code()]);
                part.put(&mut out);
                out.extend_from_slice(&from.to_le_bytes());
            }
            Request::Count { format, part } => {
                out.extend([COUNT, format.code()]);
                part.put(&mut out);
            }
            Request::Next => out.push(NEXT),
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> io::Result<Request> {
        let mut f = Fields::new(bytes);
        let kind = f.u8()?;
        if kind == NEXT {
            f.end()?;
            return Ok(Request::Next);
        }
        let format = Format::from_code(f.u8()?).ok_or_else(|| bad("format"))?;
        let part = Part::take(&mut f)?;
        let request = match kind {
            READ => Request::Read { format, part },
            WINDOW => Request::Window {
                format,
                part,
                from: f.u64()?,
            },
            COUNT => Request::Count { format, part },
            _ => return Err(bad("request")),
        };
        f.end()?;
        Ok(request)
    }
}

/// Why the process did not read at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The file could not be opened.
    Unreadable,
    /// A request that is not one, or out of order.
    BadRequest,
}

impl Refusal {
    fn code(self) -> u8 {
        match self {
            Refusal::Unreadable => 1,
            Refusal::BadRequest => 2,
        }
    }

    fn from_code(code: u8) -> Option<Refusal> {
        match code {
            1 => Some(Refusal::Unreadable),
            2 => Some(Refusal::BadRequest),
            _ => None,
        }
    }

    /// The frame that says it.
    pub fn encode(self) -> Vec<u8> {
        vec![FAILED, self.code()]
    }
}

/// How a reading ended, as the readers say it (`Result<End, String>`).
pub type Ended = Result<End, String>;

/// The largest prefix of `text` of at most `max` bytes.
fn cut(text: &str, max: usize) -> &str {
    let mut end = text.len().min(max);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

fn put_count(out: &mut Vec<u8>, n: usize) {
    out.extend_from_slice(&(n as u32).to_le_bytes());
}

fn put_names(out: &mut Vec<u8>, names: &[String], most: usize) {
    let names = &names[..names.len().min(most)];
    put_count(out, names.len());
    for name in names {
        put_text(out, cut(name, MAX_NAME));
    }
}

/// A frame of events being written by the process: what the reader gave
/// since the last frame. What is over a ceiling of the protocol is cut
/// here, so that the viewer never refuses a frame for a long name.
pub struct Batch {
    bytes: Vec<u8>,
}

impl Default for Batch {
    fn default() -> Self {
        Batch {
            bytes: vec![EVENTS],
        }
    }
}

impl Batch {
    /// The bytes gathered.
    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    pub fn sheets(&mut self, names: &[String], current: usize) {
        self.bytes.push(SHEETS);
        put_names(&mut self.bytes, names, MAX_SHEETS);
        put_count(&mut self.bytes, current);
    }

    pub fn first_view(&mut self, index: usize) {
        self.bytes.push(FIRST_VIEW);
        put_count(&mut self.bytes, index.min(MAX_SHEETS));
    }

    pub fn columns(&mut self, names: &[String]) {
        self.bytes.push(COLUMNS);
        put_names(&mut self.bytes, names, MAX_COLS);
    }

    pub fn columns_cut(&mut self) {
        self.bytes.push(COLUMNS_CUT);
    }

    pub fn structure(&mut self, structure: &Structure) {
        self.bytes.push(STRUCTURE);
        put_names(&mut self.bytes, &structure.titles, MAX_TITLES);
        let rows = &structure.columns[..structure.columns.len().min(MAX_COLS)];
        put_count(&mut self.bytes, rows.len());
        for row in rows {
            put_names(&mut self.bytes, row, MAX_TITLES);
        }
        put_names(&mut self.bytes, &structure.about, MAX_ABOUT);
    }

    /// Adds a record; `false`, and nothing added, if it is over
    /// [`MAX_RECORD`] or has more cells than [`MAX_COLS`].
    pub fn record(&mut self, cells: &[Cell<'_>]) -> bool {
        let size: usize = cells
            .iter()
            .map(|cell| match cell {
                Cell::Text(t) => t.len(),
                Cell::Bytes(b) => b.len(),
                _ => 0,
            })
            .fold(0, usize::saturating_add);
        if size > MAX_RECORD - 16 * MAX_COLS || cells.len() > MAX_COLS {
            return false;
        }
        self.bytes.push(RECORD);
        put_count(&mut self.bytes, cells.len());
        for cell in cells {
            match cell {
                Cell::Null => self.bytes.push(NULL),
                Cell::Bool(false) => self.bytes.push(FALSE),
                Cell::Bool(true) => self.bytes.push(TRUE),
                Cell::Int(i) => {
                    self.bytes.push(INT);
                    self.bytes.extend_from_slice(&i.to_le_bytes());
                }
                Cell::Float(v) => {
                    self.bytes.push(FLOAT);
                    self.bytes.extend_from_slice(&v.to_bits().to_le_bytes());
                }
                Cell::Text(t) => {
                    self.bytes.push(TEXT);
                    put_text(&mut self.bytes, t);
                }
                Cell::Bytes(b) => {
                    self.bytes.push(BYTES);
                    put_count(&mut self.bytes, b.len());
                    self.bytes.extend_from_slice(b);
                }
            }
        }
        true
    }

    /// The frame, saying that more comes after a `Next`.
    pub fn more(mut self) -> Vec<u8> {
        self.bytes.push(MORE);
        self.bytes
    }

    /// The answer to a `Count`: the rows.
    pub fn counted(mut self, rows: u64) -> Vec<u8> {
        self.bytes.push(COUNTED);
        self.bytes.extend_from_slice(&rows.to_le_bytes());
        self.bytes
    }

    /// The last frame of a reading: how it ended.
    pub fn end(mut self, ended: &Ended) -> Vec<u8> {
        match ended {
            Ok(End::Complete) => self.bytes.push(COMPLETE),
            Ok(End::Refused) => self.bytes.push(REFUSED),
            Ok(End::OutOfTime) => self.bytes.push(OUT_OF_TIME),
            Err(error) => {
                self.bytes.push(ERROR);
                put_text(&mut self.bytes, cut(error, MAX_ERROR));
            }
        }
        self.bytes
    }
}

/// What a frame of the process said, once given to the sink.
#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    /// The reading goes on: ask with `Next`.
    More,
    /// The reading ended.
    Ended(Ended),
    /// The rows counted.
    Counted(u64),
    /// The sink had enough in the middle of the frame: the rest of it was
    /// not read.
    Stopped,
    /// The process did not read.
    Failed(Refusal),
}

/// What the frames of one reading said so far, which the next frame is
/// held to.
#[derive(Debug, Default)]
pub struct Replay {
    /// The sheets named.
    sheets: Option<usize>,
    /// The columns named.
    columns: Option<usize>,
}

fn names(f: &mut Fields<'_>, most: usize) -> io::Result<Vec<String>> {
    let n = f.count(most, 4)?;
    (0..n).map(|_| f.text(MAX_NAME)).collect()
}

impl Replay {
    /// Gives `sink` what the frame holds, in its order, checking each thing
    /// as it is read. An error is a frame that no process of Xylem writes:
    /// whoever reads it must end the process.
    pub fn frame(&mut self, bytes: &[u8], sink: &mut dyn RecordSink) -> io::Result<Answer> {
        let mut f = Fields::new(bytes);
        match f.u8()? {
            EVENTS => {}
            FAILED => {
                let refusal = Refusal::from_code(f.u8()?).ok_or_else(|| bad("refusal"))?;
                f.end()?;
                return Ok(Answer::Failed(refusal));
            }
            _ => return Err(bad("answer")),
        }
        // The cells of a record, kept from one record to the next.
        let mut cells: Vec<Cell<'_>> = Vec::new();
        loop {
            let answer = match f.u8()? {
                SHEETS => {
                    let names = names(&mut f, MAX_SHEETS)?;
                    let current = f.u32()? as usize;
                    if current >= names.len() {
                        return Err(bad("sheet"));
                    }
                    self.sheets = Some(names.len());
                    sink.sheets(&names, current);
                    continue;
                }
                FIRST_VIEW => {
                    let index = f.u32()? as usize;
                    if self.sheets.is_none_or(|sheets| index > sheets) {
                        return Err(bad("first view"));
                    }
                    sink.first_view(index);
                    continue;
                }
                COLUMNS => {
                    let names = names(&mut f, MAX_COLS)?;
                    self.columns = Some(names.len());
                    sink.columns(&names);
                    continue;
                }
                COLUMNS_CUT => {
                    sink.columns_cut();
                    continue;
                }
                STRUCTURE => {
                    let titles = names(&mut f, MAX_TITLES)?;
                    let rows = f.count(MAX_COLS, 4)?;
                    let columns = (0..rows)
                        .map(|_| names(&mut f, MAX_TITLES))
                        .collect::<io::Result<_>>()?;
                    let about = names(&mut f, MAX_ABOUT)?;
                    sink.structure(Structure {
                        titles,
                        columns,
                        about,
                    });
                    continue;
                }
                RECORD => {
                    let n = f.count(MAX_COLS, 1)?;
                    if self.columns.is_none_or(|columns| n > columns) {
                        return Err(bad("record wider than the columns"));
                    }
                    cells.clear();
                    for _ in 0..n {
                        cells.push(cell(&mut f)?);
                    }
                    if sink.record(&cells) == ControlFlow::Break(()) {
                        return Ok(Answer::Stopped);
                    }
                    continue;
                }
                MORE => Answer::More,
                COMPLETE => Answer::Ended(Ok(End::Complete)),
                REFUSED => Answer::Ended(Ok(End::Refused)),
                OUT_OF_TIME => Answer::Ended(Ok(End::OutOfTime)),
                ERROR => Answer::Ended(Err(f.text(MAX_ERROR)?)),
                COUNTED => Answer::Counted(f.u64()?),
                _ => return Err(bad("event")),
            };
            f.end()?;
            return Ok(answer);
        }
    }
}

fn cell<'a>(f: &mut Fields<'a>) -> io::Result<Cell<'a>> {
    Ok(match f.u8()? {
        NULL => Cell::Null,
        FALSE => Cell::Bool(false),
        TRUE => Cell::Bool(true),
        INT => Cell::Int(f.u64()? as i64),
        FLOAT => Cell::Float(f64::from_bits(f.u64()?)),
        TEXT => {
            let len = f.u32()? as usize;
            let text = std::str::from_utf8(f.take(len)?).map_err(|_| bad("text not UTF-8"))?;
            Cell::Text(Cow::Borrowed(text))
        }
        BYTES => {
            let len = f.u32()? as usize;
            Cell::Bytes(f.take(len)?)
        }
        _ => return Err(bad("cell")),
    })
}

/// A sink that keeps everything it is given, for the tests.
#[cfg(test)]
pub mod testing {
    use super::*;

    #[derive(Debug, Clone, PartialEq)]
    pub enum Event {
        Sheets(Vec<String>, usize),
        FirstView(usize),
        Columns(Vec<String>),
        ColumnsCut,
        Structure(Structure),
        Record(Vec<Owned>),
    }

    #[derive(Debug, Clone, PartialEq)]
    pub enum Owned {
        Null,
        Bool(bool),
        Int(i64),
        /// By its bits: a NaN is equal to itself here.
        Float(u64),
        Text(String),
        Bytes(Vec<u8>),
    }

    impl Owned {
        pub fn cell(&self) -> Cell<'_> {
            match self {
                Owned::Null => Cell::Null,
                Owned::Bool(b) => Cell::Bool(*b),
                Owned::Int(i) => Cell::Int(*i),
                Owned::Float(bits) => Cell::Float(f64::from_bits(*bits)),
                Owned::Text(t) => Cell::Text(Cow::Borrowed(t)),
                Owned::Bytes(b) => Cell::Bytes(b),
            }
        }
    }

    /// Keeps the events; refuses the record after `stop` of them.
    #[derive(Debug, Default)]
    pub struct Kept {
        pub events: Vec<Event>,
        pub stop: Option<usize>,
        pub records: usize,
    }

    impl Kept {
        pub fn records(&self) -> usize {
            self.records
        }
    }

    impl RecordSink for Kept {
        fn sheets(&mut self, names: &[String], current: usize) {
            self.events.push(Event::Sheets(names.to_vec(), current));
        }
        fn first_view(&mut self, index: usize) {
            self.events.push(Event::FirstView(index));
        }
        fn columns(&mut self, names: &[String]) {
            self.events.push(Event::Columns(names.to_vec()));
        }
        fn columns_cut(&mut self) {
            self.events.push(Event::ColumnsCut);
        }
        fn structure(&mut self, structure: Structure) {
            self.events.push(Event::Structure(structure));
        }
        fn record(&mut self, cells: &[Cell<'_>]) -> ControlFlow<()> {
            if self.stop == Some(self.records) {
                return ControlFlow::Break(());
            }
            self.records += 1;
            let cells = cells
                .iter()
                .map(|cell| match cell {
                    Cell::Null => Owned::Null,
                    Cell::Bool(b) => Owned::Bool(*b),
                    Cell::Int(i) => Owned::Int(*i),
                    Cell::Float(v) => Owned::Float(v.to_bits()),
                    Cell::Text(t) => Owned::Text(t.to_string()),
                    Cell::Bytes(b) => Owned::Bytes(b.to_vec()),
                })
                .collect();
            self.events.push(Event::Record(cells));
            ControlFlow::Continue(())
        }
    }

    /// Writes the events into a batch, as the process does.
    pub fn batch(events: &[Event]) -> Batch {
        let mut batch = Batch::default();
        for event in events {
            match event {
                Event::Sheets(names, current) => batch.sheets(names, *current),
                Event::FirstView(index) => batch.first_view(*index),
                Event::Columns(names) => batch.columns(names),
                Event::ColumnsCut => batch.columns_cut(),
                Event::Structure(structure) => batch.structure(structure),
                Event::Record(cells) => {
                    let cells: Vec<Cell<'_>> = cells.iter().map(Owned::cell).collect();
                    assert!(batch.record(&cells));
                }
            }
        }
        batch
    }
}

#[cfg(test)]
mod tests {
    use super::testing::{Event, Kept, Owned, batch};
    use super::*;
    use proptest::prelude::*;

    fn strings(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    fn replay(frame: &[u8]) -> io::Result<(Answer, Vec<Event>)> {
        let mut kept = Kept::default();
        let answer = Replay::default().frame(frame, &mut kept)?;
        Ok((answer, kept.events))
    }

    #[test]
    fn requests_go_and_come_back() {
        let query = Part::Query("SELECT 1; -- é".to_string());
        for request in [
            Request::Read {
                format: Format::Parquet,
                part: Part::First,
            },
            Request::Read {
                format: Format::Sqlite,
                part: Part::Table("t".to_string()),
            },
            Request::Window {
                format: Format::Sqlite,
                part: query.clone(),
                from: u64::MAX,
            },
            Request::Count {
                format: Format::Sqlite,
                part: query,
            },
            Request::Read {
                format: Format::Ods,
                part: Part::Sheet {
                    index: 3,
                    unpacked: u64::MAX,
                },
            },
            Request::Read {
                format: Format::Xlsb,
                part: Part::Sheet {
                    index: 0,
                    unpacked: 1 << 20,
                },
            },
            Request::Next,
        ] {
            assert_eq!(Request::decode(&request.encode()).unwrap(), request);
        }
        for not in [
            &[][..],
            &[READ],
            &[READ, 99, FIRST],
            &[READ, 1],
            &[READ, 1, 9],
            &[READ, 1, FIRST, 0],
            &[WINDOW, 2, FIRST, 0],
            &[READ, 3, SHEET, 0, 0, 0, 0, 0, 0, 0, 0],
            &[READ, 7, FIRST],
            &[NEXT, 0],
            &[77, 1, FIRST],
        ] {
            assert!(Request::decode(not).is_err(), "{not:?}");
        }
    }

    #[test]
    fn a_count_is_an_answer() {
        let frame = Batch::default().counted(7);
        assert_eq!(replay(&frame).unwrap().0, Answer::Counted(7));
        assert!(replay(&frame[..frame.len() - 1]).is_err());
    }

    #[test]
    fn a_reading_goes_and_comes_back() {
        let events = vec![
            Event::Sheets(strings(&["orders", "people", "both"]), 1),
            Event::FirstView(2),
            Event::ColumnsCut,
            Event::Columns(strings(&["id", "name", "paid", "weight", "photo"])),
            Event::Structure(Structure {
                titles: strings(&["Column", "Type"]),
                columns: vec![strings(&["id", "INTEGER"]), strings(&["name", "TEXT"])],
                about: strings(&["Rows: 2"]),
            }),
            Event::Record(vec![
                Owned::Int(-7),
                Owned::Text("Zoë".into()),
                Owned::Bool(true),
                Owned::Float(f64::NAN.to_bits()),
                Owned::Bytes(vec![0, 255, 10]),
            ]),
            Event::Record(vec![Owned::Null, Owned::Text(String::new())]),
        ];
        for (ended, answer) in [
            (Ok(End::Complete), Answer::Ended(Ok(End::Complete))),
            (Ok(End::Refused), Answer::Ended(Ok(End::Refused))),
            (Ok(End::OutOfTime), Answer::Ended(Ok(End::OutOfTime))),
            (Err("no".to_string()), Answer::Ended(Err("no".to_string()))),
        ] {
            let frame = batch(&events).end(&ended);
            assert_eq!(replay(&frame).unwrap(), (answer, events.clone()));
        }
        assert_eq!(
            replay(&batch(&events).more()).unwrap(),
            (Answer::More, events)
        );
        assert_eq!(
            replay(&Refusal::Unreadable.encode()).unwrap(),
            (Answer::Failed(Refusal::Unreadable), Vec::new())
        );
    }

    #[test]
    fn what_is_over_a_ceiling_is_cut_by_the_process() {
        let long = "é".repeat(MAX_NAME);
        let many: Vec<String> = (0..MAX_COLS + 9).map(|i| i.to_string()).collect();
        let mut b = Batch::default();
        b.columns(&many);
        b.columns(std::slice::from_ref(&long));
        b.structure(&Structure {
            titles: many.clone(),
            columns: vec![many.clone(); MAX_COLS + 1],
            about: vec![long.clone(); 2],
        });
        let error = Err("x".repeat(MAX_ERROR + 1));
        let (answer, events) = replay(&b.end(&error)).unwrap();
        assert_eq!(answer, Answer::Ended(Err("x".repeat(MAX_ERROR))));
        let Event::Columns(names) = &events[0] else {
            panic!()
        };
        assert_eq!(names.len(), MAX_COLS);
        let Event::Columns(names) = &events[1] else {
            panic!()
        };
        // Cut between two characters, never inside one.
        assert_eq!(names[0].len(), MAX_NAME);
        assert_eq!(names[0], "é".repeat(MAX_NAME / 2));
        let Event::Structure(structure) = &events[2] else {
            panic!()
        };
        assert_eq!(structure.titles.len(), MAX_TITLES);
        assert_eq!(structure.columns.len(), MAX_COLS);
        assert_eq!(structure.columns[0].len(), MAX_TITLES);

        // A record too wide or too large is not added at all.
        let mut b = Batch::default();
        let before = b.len();
        assert!(!b.record(&vec![Cell::Null; MAX_COLS + 1]));
        let large = vec![0u8; MAX_RECORD];
        assert!(!b.record(&[Cell::Bytes(&large)]));
        assert_eq!(b.len(), before);
        // The largest frame holds a full batch and the largest record.
        assert!(BATCH_BYTES + MAX_RECORD < MAX_EVENTS as usize);
    }

    #[test]
    fn a_frame_no_process_writes_is_refused() {
        let columns = |n: usize| {
            let names: Vec<String> = (0..n).map(|i| i.to_string()).collect();
            let mut b = Batch::default();
            b.columns(&names);
            b
        };
        // A record with no columns named, and one wider than them.
        let mut b = Batch::default();
        b.record(&[Cell::Null]);
        assert!(replay(&b.more()).is_err());
        let mut b = columns(2);
        b.record(&[Cell::Null, Cell::Null, Cell::Null]);
        assert!(replay(&b.more()).is_err());
        let mut b = columns(2);
        b.record(&[Cell::Null, Cell::Null]);
        assert!(replay(&b.more()).is_ok());

        // The sheet in use is one of those named; so is where the views start.
        let mut b = Batch::default();
        b.sheets(&strings(&["a", "b"]), 2);
        assert!(replay(&b.more()).is_err());
        let mut b = Batch::default();
        b.sheets(&[], 0);
        assert!(replay(&b.more()).is_err());
        let mut b = Batch::default();
        b.first_view(0);
        assert!(replay(&b.more()).is_err());
        let mut b = Batch::default();
        b.sheets(&strings(&["a", "b"]), 1);
        b.first_view(3);
        assert!(replay(&b.more()).is_err());

        // Counts that lie, texts that are not UTF-8, bytes after the end,
        // no end at all, tags nobody knows.
        let mut names = vec![EVENTS, COLUMNS];
        names.extend_from_slice(&u32::MAX.to_le_bytes());
        assert!(replay(&names).is_err());
        let mut many = vec![EVENTS, COLUMNS];
        many.extend_from_slice(&(MAX_COLS as u32 + 1).to_le_bytes());
        many.resize(many.len() + 8 * MAX_COLS, 0);
        assert!(replay(&many).is_err());
        let mut text = columns(1).more();
        text.pop();
        text.extend_from_slice(&[RECORD, 1, 0, 0, 0, TEXT, 2, 0, 0, 0, 0xff, 0xfe, MORE]);
        assert!(replay(&text).is_err());
        let mut after = columns(1).more();
        after.push(0);
        assert!(replay(&after).is_err());
        let mut open = columns(1).more();
        open.pop();
        assert!(replay(&open).is_err());
        for not in [&[][..], &[9], &[EVENTS, 99], &[FAILED], &[FAILED, 9]] {
            assert!(replay(not).is_err(), "{not:?}");
        }
        assert!(replay(&[FAILED, 1, 0]).is_err());
    }

    #[test]
    fn the_columns_hold_from_one_frame_to_the_next() {
        let mut first = Batch::default();
        first.columns(&strings(&["a", "b"]));
        let mut second = Batch::default();
        second.record(&[Cell::Int(1), Cell::Int(2)]);
        let mut kept = Kept::default();
        let mut replay = Replay::default();
        assert_eq!(
            replay.frame(&first.more(), &mut kept).unwrap(),
            Answer::More
        );
        assert_eq!(
            replay
                .frame(&second.end(&Ok(End::Complete)), &mut kept)
                .unwrap(),
            Answer::Ended(Ok(End::Complete))
        );
        assert_eq!(kept.records(), 1);
    }

    #[test]
    fn a_sink_that_has_enough_stops_the_frame() {
        let mut b = Batch::default();
        b.columns(&strings(&["a"]));
        for i in 0..5 {
            b.record(&[Cell::Int(i)]);
        }
        let mut kept = Kept {
            stop: Some(2),
            ..Kept::default()
        };
        let answer = Replay::default()
            .frame(&b.end(&Ok(End::Complete)), &mut kept)
            .unwrap();
        assert_eq!(answer, Answer::Stopped);
        assert_eq!(kept.records(), 2);
    }

    fn owned() -> impl Strategy<Value = Owned> {
        prop_oneof![
            Just(Owned::Null),
            any::<bool>().prop_map(Owned::Bool),
            any::<i64>().prop_map(Owned::Int),
            any::<u64>().prop_map(Owned::Float),
            ".{0,12}".prop_map(Owned::Text),
            proptest::collection::vec(any::<u8>(), 0..12).prop_map(Owned::Bytes),
        ]
    }

    proptest! {
        #[test]
        fn any_records_come_back_as_they_went(
            names in proptest::collection::vec(".{0,8}", 1..6),
            rows in proptest::collection::vec(proptest::collection::vec(owned(), 0..6), 0..20),
        ) {
            let mut events = vec![Event::Columns(names.clone())];
            events.extend(
                rows.into_iter()
                    .map(|mut row| {
                        row.truncate(names.len());
                        Event::Record(row)
                    }),
            );
            let frame = batch(&events).end(&Ok(End::Complete));
            prop_assert_eq!(replay(&frame).unwrap(), (Answer::Ended(Ok(End::Complete)), events));
        }

        /// Whatever the bytes, reading them does not panic, and no record
        /// given to the sink is wider than the columns named before it.
        #[test]
        fn any_bytes_are_read_within_the_rules(
            head in proptest::collection::vec(any::<u8>(), 0..4),
            body in proptest::collection::vec(any::<u8>(), 0..200),
        ) {
            let mut frame = vec![EVENTS, COLUMNS, 2, 0, 0, 0, 1, 0, 0, 0, b'a', 1, 0, 0, 0, b'b'];
            frame.extend(&body);
            for bytes in [[head.clone(), body.clone()].concat(), frame] {
                let mut kept = Kept::default();
                let _ = Replay::default().frame(&bytes, &mut kept);
                let mut columns = None;
                for event in &kept.events {
                    match event {
                        Event::Columns(names) => {
                            prop_assert!(names.len() <= MAX_COLS);
                            columns = Some(names.len());
                        }
                        Event::Record(cells) => {
                            prop_assert!(columns.is_some_and(|c| cells.len() <= c));
                        }
                        Event::Sheets(names, current) => prop_assert!(current < &names.len()),
                        _ => {}
                    }
                }
            }
        }
    }
}
