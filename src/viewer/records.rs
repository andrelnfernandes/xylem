//! Where tables come from: each format as a stream of records.
//!
//! A record has the file's values as they are, typed when the format has
//! types, and neither cut nor cleaned: what they may do on a screen is the
//! grid's concern (`tabular_loader`), and it is the only one that keeps rows.
//! The stream has no row limit: it ends when the file does, when the sink
//! says so, or when the time is up.

use std::borrow::Cow;
use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek};
use std::ops::ControlFlow;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use arrow_array::Array;
use arrow_array::cast::AsArray;
use arrow_array::types::{
    Float32Type, Float64Type, Int8Type, Int16Type, Int32Type, Int64Type, UInt8Type, UInt16Type,
    UInt32Type, UInt64Type,
};
use arrow_schema::DataType;
use calamine::{
    Cell as SheetCell, Data, DataRef, Dimensions, Ods, Reader, Xls, Xlsb, Xlsx, XlsxError,
};
use parquet::arrow::ProjectionMask;
use parquet::arrow::arrow_reader::{
    ArrowReaderMetadata, ArrowReaderOptions, ParquetRecordBatchReaderBuilder,
};
use serde_json::Value as JsonValue;

use super::parquet_pages;
use super::table::TableGrid;
use super::tabular_loader::thousands;

/// Columns read per record, in any format: a hostile file could have millions.
pub const MAX_COLS: usize = 256;
/// Rows of a spreadsheet, by its format: a cell past them is not real.
const MAX_SHEET_ROWS: u32 = 1 << 20;
/// What the pages of a Parquet row group may hold in memory at once. Not the viewer's
/// limit: 256 columns with the usual 1 MiB pages are a normal file.
const MAX_PARQUET_PAGES: u64 = 1 << 30;
/// A line of JSON Lines longer than this is not read as a record.
const MAX_LINE_BYTES: u64 = 512 * 1024;
/// A CSV record longer than this stops the reading: the reader keeps it whole.
const MAX_RECORD_BYTES: u64 = 16 << 20;
/// How many steps of SQLite's virtual machine between looks at the clock.
const SQLITE_STEPS: i32 = 10_000;

/// A value of a record. Text and bytes are borrowed whenever the reader allows
/// it, so that a huge cell costs nothing to whoever only wants its start.
#[derive(Debug, Clone, PartialEq)]
pub enum Cell<'a> {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(Cow<'a, str>),
    Bytes(&'a [u8]),
}

impl Cell<'_> {
    /// The cell as the grid shows it: safe for a terminal, and short.
    pub fn display(&self) -> String {
        match self {
            Cell::Null => String::new(),
            Cell::Bool(b) => b.to_string(),
            Cell::Int(i) => i.to_string(),
            Cell::Float(f) => f.to_string(),
            Cell::Text(s) => TableGrid::sanitize_cell(s),
            Cell::Bytes(b) => format!("<Blob {} bytes>", b.len()),
        }
    }
}

/// How far a reading may go.
#[derive(Debug, Clone)]
pub struct Budget {
    /// When to stop. A reader looks at it now and then, between records.
    deadline: Option<Instant>,
    /// Set by someone else to stop it, looked at along with the deadline.
    cancel: Option<Arc<AtomicBool>>,
    /// The most a spreadsheet may unpack to, checked before it starts.
    unpacked: u64,
    /// The memory of a process that reads apart, when it is less than the
    /// most there is (`table_worker::protocol::MAX_MEMORY`).
    memory: Option<u64>,
}

/// A file that stops being read when the budget runs out. It sits before any
/// decompressor, so it also stops one spinning with no output.
pub struct Stoppable<R> {
    inner: R,
    budget: Budget,
}

impl<R> Stoppable<R> {
    pub fn new(inner: R, budget: Budget) -> Self {
        Stoppable { inner, budget }
    }
}

impl<R: Read> Read for Stoppable<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.budget.over() {
            return Err(std::io::Error::other("the reading was stopped"));
        }
        self.inner.read(buf)
    }
}

impl<R: Seek> Seek for Stoppable<R> {
    fn seek(&mut self, to: std::io::SeekFrom) -> std::io::Result<u64> {
        self.inner.seek(to)
    }
}

impl Budget {
    pub fn new(time: Duration, unpacked: u64) -> Self {
        Budget {
            deadline: Some(Instant::now() + time),
            cancel: None,
            unpacked,
            memory: None,
        }
    }

    /// No deadline: it goes on until `cancel` is set.
    pub fn cancellable(unpacked: u64, cancel: Arc<AtomicBool>) -> Self {
        Budget {
            deadline: None,
            cancel: Some(cancel),
            unpacked,
            memory: None,
        }
    }

    /// The same budget with its deadline `time` later: for what took time
    /// before the reading began and is not the reading's to pay.
    pub fn later(&self, time: Duration) -> Self {
        Budget {
            deadline: self.deadline.map(|deadline| deadline + time),
            ..self.clone()
        }
    }

    /// Someone else can stop it too, before the deadline.
    pub fn stopped_by(mut self, cancel: Arc<AtomicBool>) -> Self {
        self.cancel = Some(cancel);
        self
    }

    /// The most a spreadsheet may unpack to.
    pub fn unpacked(&self) -> u64 {
        self.unpacked
    }

    /// A process that reads apart gets `memory` bytes at most.
    pub fn with_memory(mut self, memory: u64) -> Self {
        self.memory = Some(memory);
        self
    }

    /// The memory of a process that reads apart, if it was given less.
    pub fn memory(&self) -> Option<u64> {
        self.memory
    }

    /// Whether someone stopped it, rather than the time running out.
    pub fn cancelled(&self) -> bool {
        self.cancel
            .as_ref()
            .is_some_and(|c| c.load(Ordering::Relaxed))
    }

    #[cfg(test)]
    pub fn unlimited() -> Self {
        Budget {
            deadline: None,
            cancel: None,
            unpacked: u64::MAX,
            memory: None,
        }
    }

    /// The time left until the deadline, if there is one.
    pub fn time_left(&self) -> Option<Duration> {
        self.deadline
            .map(|d| d.saturating_duration_since(Instant::now()))
    }

    /// What someone else sets to stop it, if anyone can.
    pub fn stop(&self) -> Option<&AtomicBool> {
        self.cancel.as_deref()
    }

    pub fn over(&self) -> bool {
        self.deadline.is_some_and(|d| Instant::now() >= d)
            || self
                .cancel
                .as_ref()
                .is_some_and(|c| c.load(Ordering::Relaxed))
    }
}

/// What a file says of its columns, for the viewer's structure (`i`): the
/// titles of what it knows, one row per column with its name first, and lines
/// about the whole. Straight from the file: the grid makes it safe to show.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Structure {
    pub titles: Vec<String>,
    pub columns: Vec<Vec<String>>,
    pub about: Vec<String>,
}

/// Why a stream ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// All of the file was read.
    Complete,
    /// The sink had enough.
    Refused,
    /// The time ran out.
    OutOfTime,
}

/// Who receives a stream. Columns come before the records they apply to and
/// may grow at the end (JSON Lines finds its keys as it goes), so a record may
/// be shorter or longer than the current columns.
pub trait RecordSink {
    /// The file's sheets or tables, and which one is being read.
    fn sheets(&mut self, names: &[String], current: usize);
    /// In a database, from which of the names on they are views.
    fn first_view(&mut self, _index: usize) {}
    fn columns(&mut self, names: &[String]);
    /// The file has more than [`MAX_COLS`] columns.
    fn columns_cut(&mut self);
    /// What the file declares of the columns, when it declares something.
    fn structure(&mut self, _structure: Structure) {}
    fn record(&mut self, cells: &[Cell<'_>]) -> ControlFlow<()>;
}

/// Looks at the clock every so many records.
struct Pace {
    budget: Budget,
    count: u32,
}

impl Pace {
    fn new(budget: Budget) -> Self {
        Pace { budget, count: 0 }
    }

    fn over(&mut self) -> bool {
        self.count = self.count.wrapping_add(1);
        self.count & 0xFF == 0 && self.budget.over()
    }
}

/// Gives the sink a record, unless the time is up or it refuses; `None` to go on.
fn deliver(pace: &mut Pace, sink: &mut dyn RecordSink, cells: &[Cell<'_>]) -> Option<End> {
    if pace.over() {
        return Some(End::OutOfTime);
    }
    match sink.record(cells) {
        ControlFlow::Continue(()) => None,
        ControlFlow::Break(()) => Some(End::Refused),
    }
}

/// Spreadsheet column names: 0 -> "A", 25 -> "Z", 26 -> "AA"...
pub fn column_letter(mut col_idx: usize) -> String {
    let mut s = String::new();
    loop {
        let rem = (col_idx % 26) as u8;
        s.push((b'A' + rem) as char);
        if col_idx < 26 {
            break;
        }
        col_idx = (col_idx / 26) - 1;
    }
    s.chars().rev().collect()
}

/// Helper to pick best CSV delimiter by frequency outside quotes.
fn guess_csv_delimiter(sample: &str) -> u8 {
    let mut comma = 0usize;
    let mut semi = 0usize;
    let mut tab = 0usize;
    let mut pipe = 0usize;
    let mut in_quotes = false;

    for c in sample.chars() {
        if c == '"' {
            in_quotes = !in_quotes;
        } else if !in_quotes {
            match c {
                ',' => comma += 1,
                ';' => semi += 1,
                '\t' => tab += 1,
                '|' => pipe += 1,
                _ => {}
            }
        }
    }

    if tab > 0 && tab >= comma && tab >= semi {
        b'\t'
    } else if semi > comma && semi >= pipe {
        b';'
    } else if pipe > comma && pipe > semi {
        b'|'
    } else {
        b','
    }
}

/// The values of a CSV record: text, with bytes that are not UTF-8 shown as
/// `�` rather than stopping the reading.
fn text_cells(record: &csv::ByteRecord) -> Vec<Cell<'_>> {
    record
        .iter()
        .take(MAX_COLS)
        .map(|field| Cell::Text(String::from_utf8_lossy(field)))
        .collect()
}

/// Where the record being read starts, so that the file under the CSV reader
/// can refuse one too long: the reader keeps a whole record in memory, and a
/// file with no line breaks is one record.
#[derive(Default)]
struct Fence {
    start: std::cell::Cell<u64>,
    too_long: std::cell::Cell<bool>,
}

/// A file read from byte `at`, stopping with the budget or when the record
/// started at the fence grows past [`MAX_RECORD_BYTES`].
struct Fenced {
    file: File,
    budget: Budget,
    at: u64,
    fence: std::rc::Rc<Fence>,
}

impl Read for Fenced {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.budget.over() {
            return Err(std::io::Error::other("the reading was stopped"));
        }
        if self.at.saturating_sub(self.fence.start.get()) > MAX_RECORD_BYTES {
            self.fence.too_long.set(true);
            return Err(std::io::Error::other("a record too long"));
        }
        let n = self.file.read(buf)?;
        self.at += n as u64;
        Ok(n)
    }
}

/// Gives `each` the CSV records of `file` from byte `from` on, each with the
/// byte where it starts, until the end, `each` breaking, or the budget
/// running out.
fn each_csv_record(
    mut file: File,
    delimiter: u8,
    from: u64,
    budget: &Budget,
    mut each: impl FnMut(u64, &csv::ByteRecord) -> ControlFlow<End>,
) -> Result<End, String> {
    file.seek(std::io::SeekFrom::Start(from))
        .map_err(|e| format!("CSV read error: {e}"))?;
    let fence = std::rc::Rc::new(Fence::default());
    fence.start.set(from);
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(delimiter)
        .has_headers(false)
        .flexible(true)
        .from_reader(Fenced {
            file,
            budget: budget.clone(),
            at: from,
            fence: fence.clone(),
        });
    let mut record = csv::ByteRecord::new();
    loop {
        let start = from + reader.position().byte();
        fence.start.set(start);
        match reader.read_byte_record(&mut record) {
            Ok(true) => {}
            Ok(false) => return Ok(End::Complete),
            Err(_) if fence.too_long.get() => {
                return Err(format!(
                    "a record longer than {} MiB",
                    MAX_RECORD_BYTES >> 20
                ));
            }
            Err(_) if budget.over() => return Ok(End::OutOfTime),
            Err(e) => return Err(format!("CSV record error: {e}")),
        }
        if let ControlFlow::Break(end) = each(start, &record) {
            return Ok(end);
        }
    }
}

/// How a CSV file is laid out, from its start.
struct CsvLayout {
    delimiter: u8,
    /// The column names: the first record's, or letters.
    names: Vec<String>,
    /// The first record has more than [`MAX_COLS`] fields.
    cut: bool,
    /// The byte where the first record of data starts, if there is one.
    data: Option<u64>,
}

/// Guesses the delimiter, when not given, and whether the first record names
/// the columns. `Err(end)`: there is nothing to show, or no time to see.
fn csv_layout(
    path: &Path,
    delimiter: Option<u8>,
    budget: &Budget,
) -> Result<Result<CsvLayout, End>, String> {
    let open = || File::open(path).map_err(|e| format!("Failed to open CSV: {e}"));
    let delimiter = match delimiter {
        Some(d) => d,
        None => {
            let mut sample = Vec::new();
            let _ = open()?.take(8192).read_to_end(&mut sample);
            guess_csv_delimiter(&String::from_utf8_lossy(&sample))
        }
    };
    // The first record, and where the one after it starts.
    let mut first = None;
    let mut second = None;
    let end = each_csv_record(open()?, delimiter, 0, budget, |start, record| {
        if first.is_some() {
            second = Some(start);
            return ControlFlow::Break(End::Refused);
        }
        first = Some(record.clone());
        ControlFlow::Continue(())
    })?;
    if end == End::OutOfTime {
        return Ok(Err(end));
    }
    let first = match first {
        Some(first) if !first.is_empty() => first,
        Some(_) => return Ok(Err(End::Complete)),
        None => return Ok(Err(end)),
    };
    let fields: Vec<Cow<'_, str>> = first.iter().map(String::from_utf8_lossy).collect();
    // A header when at least half the fields are text, not numbers.
    let words = fields
        .iter()
        .filter(|field| {
            let t = field.trim();
            !t.is_empty() && t.parse::<f64>().is_err()
        })
        .count();
    let header = words * 2 >= fields.len();
    let names = if header {
        fields
            .iter()
            .take(MAX_COLS)
            .map(|s| s.trim().to_string())
            .collect()
    } else {
        (0..fields.len().min(MAX_COLS)).map(column_letter).collect()
    };
    // With a header and no second record, there is no data.
    let data = if header { second } else { Some(0) };
    Ok(Ok(CsvLayout {
        delimiter,
        names,
        cut: fields.len() > MAX_COLS,
        data,
    }))
}

/// A CSV or TSV file: every value is text, since the format has no types.
pub fn read_csv(
    path: &Path,
    delimiter: Option<u8>,
    budget: Budget,
    sink: &mut dyn RecordSink,
) -> Result<End, String> {
    let layout = match csv_layout(path, delimiter, &budget)? {
        Ok(layout) => layout,
        Err(end) => return Ok(end),
    };
    sink.sheets(&["Data".to_string()], 0);
    if layout.cut {
        sink.columns_cut();
    }
    sink.columns(&layout.names);
    let Some(data) = layout.data else {
        return Ok(End::Complete);
    };
    let file = File::open(path).map_err(|e| format!("Failed to open CSV: {e}"))?;
    let mut pace = Pace::new(budget.clone());
    each_csv_record(
        file,
        layout.delimiter,
        data,
        &budget,
        |_, record| match deliver(&mut pace, sink, &text_cells(record)) {
            Some(end) => ControlFlow::Break(end),
            None => ControlFlow::Continue(()),
        },
    )
}

fn json_cell(value: Option<&JsonValue>) -> Cell<'_> {
    match value {
        None | Some(JsonValue::Null) => Cell::Null,
        Some(JsonValue::Bool(b)) => Cell::Bool(*b),
        Some(JsonValue::String(s)) => Cell::Text(Cow::Borrowed(s)),
        Some(JsonValue::Number(n)) => match (n.as_i64(), n.as_u64(), n.as_f64()) {
            (Some(i), _, _) => Cell::Int(i),
            // Above i64: as text, since a float would lose digits.
            (None, Some(_), _) => Cell::Text(Cow::Owned(n.to_string())),
            (None, None, Some(f)) => Cell::Float(f),
            _ => Cell::Text(Cow::Owned(n.to_string())),
        },
        Some(other) => Cell::Text(Cow::Owned(other.to_string())),
    }
}

/// Reads a line into `out`, up to `cap` bytes, and says how many bytes it
/// took and whether it was all there: a longer line is passed over, not kept.
fn capped_line(
    reader: &mut impl BufRead,
    out: &mut Vec<u8>,
    cap: u64,
) -> std::io::Result<(u64, bool)> {
    out.clear();
    let mut taken = 0u64;
    let mut whole = true;
    loop {
        let buf = reader.fill_buf()?;
        if buf.is_empty() {
            break;
        }
        let (n, ends) = match buf.iter().position(|&b| b == b'\n') {
            Some(i) => (i + 1, true),
            None => (buf.len(), false),
        };
        if whole {
            if (out.len() + n) as u64 > cap {
                whole = false;
                out.clear();
            } else {
                out.extend_from_slice(&buf[..n]);
            }
        }
        reader.consume(n);
        taken += n as u64;
        if ends {
            break;
        }
    }
    Ok((taken, whole))
}

/// A JSON object with at least one key: a record. Whatever else a line holds
/// (nothing, other JSON, not JSON, a line too long) is passed over, whatever
/// was read before it, so a record is the same counted from anywhere.
type JsonObject = serde_json::Map<String, JsonValue>;

/// Gives `each` the records of a JSON Lines file from byte `from` on, each
/// with the byte where its line starts, until the end, `each` breaking, or
/// the budget running out.
fn each_json_object(
    mut file: File,
    from: u64,
    budget: &Budget,
    mut each: impl FnMut(u64, &JsonObject) -> ControlFlow<End>,
) -> Result<End, String> {
    file.seek(std::io::SeekFrom::Start(from))
        .map_err(|e| format!("Read error: {e}"))?;
    let mut reader = BufReader::new(Stoppable::new(file, budget.clone()));
    let mut line = Vec::new();
    let mut at = from;
    loop {
        let (taken, whole) = match capped_line(&mut reader, &mut line, MAX_LINE_BYTES) {
            Ok(read) => read,
            Err(_) if budget.over() => return Ok(End::OutOfTime),
            Err(e) => return Err(format!("Read error: {e}")),
        };
        if taken == 0 {
            return Ok(End::Complete);
        }
        let start = at;
        at += taken;
        if !whole {
            continue;
        }
        let Ok(JsonValue::Object(map)) = serde_json::from_slice(&line) else {
            continue;
        };
        if map.is_empty() {
            continue;
        }
        if let ControlFlow::Break(end) = each(start, &map) {
            return Ok(end);
        }
    }
}

/// The columns of JSON Lines, found as the keys come: the first
/// [`MAX_COLS`] of them, in the order they first appear.
#[derive(Clone, Default)]
struct JsonColumns {
    names: Vec<String>,
    known: std::collections::HashSet<String>,
    cut: bool,
}

impl JsonColumns {
    fn of(names: &[String]) -> Self {
        JsonColumns {
            names: names.to_vec(),
            known: names.iter().cloned().collect(),
            cut: false,
        }
    }

    /// Takes the new keys of `map`. True if the columns grew.
    fn learn(&mut self, map: &JsonObject) -> bool {
        let before = self.names.len();
        for key in map.keys() {
            if self.known.contains(key) {
                continue;
            }
            if self.names.len() < MAX_COLS {
                self.known.insert(key.clone());
                self.names.push(key.clone());
            } else {
                self.cut = true;
            }
        }
        self.names.len() > before
    }

    fn cells<'a>(&self, map: &'a JsonObject) -> Vec<Cell<'a>> {
        self.names
            .iter()
            .map(|name| json_cell(map.get(name)))
            .collect()
    }
}

/// A JSON Lines (.jsonl / .ndjson) file. Lines that are not objects are skipped.
pub fn read_jsonl(path: &Path, budget: Budget, sink: &mut dyn RecordSink) -> Result<End, String> {
    let file = File::open(path).map_err(|e| format!("Failed to open JSONL: {e}"))?;
    let mut columns = JsonColumns::default();
    let mut pace = Pace::new(budget.clone());
    each_json_object(file, 0, &budget, |_, map| {
        let first = columns.names.is_empty();
        let was_cut = columns.cut;
        if columns.learn(map) {
            if first {
                sink.sheets(&["JSONL".to_string()], 0);
            }
            sink.columns(&columns.names);
        }
        if columns.cut && !was_cut {
            sink.columns_cut();
        }
        match deliver(&mut pace, sink, &columns.cells(map)) {
            Some(end) => ControlFlow::Break(end),
            None => ControlFlow::Continue(()),
        }
    })
}

/// A dBase value. Padding is how the format stores short text, not data.
fn dbase_cell(val: &dbase::FieldValue) -> Cell<'_> {
    use dbase::FieldValue as F;
    match val {
        F::Character(Some(s)) => Cell::Text(Cow::Borrowed(s.trim_end())),
        F::Numeric(Some(n)) => Cell::Float(*n),
        F::Logical(Some(b)) => Cell::Bool(*b),
        F::Date(Some(d)) => Cell::Text(Cow::Owned(format!(
            "{:04}-{:02}-{:02}",
            d.year(),
            d.month(),
            d.day()
        ))),
        // Through text, so that 1.1 stays 1.1 and not 1.100000023841858.
        F::Float(Some(f)) => Cell::Float(f.to_string().parse().unwrap_or(f64::from(*f))),
        F::Integer(i) => Cell::Int(i64::from(*i)),
        // As text: money keeps its two decimals.
        F::Currency(c) => Cell::Text(Cow::Owned(format!("{c:.2}"))),
        F::Double(d) => Cell::Float(*d),
        F::DateTime(dt) => {
            let (d, t) = (dt.date(), dt.time());
            Cell::Text(Cow::Owned(format!(
                "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
                d.year(),
                d.month(),
                d.day(),
                t.hours(),
                t.minutes(),
                t.seconds()
            )))
        }
        F::Memo(m) => Cell::Text(Cow::Borrowed(m)),
        _ => Cell::Null,
    }
}

/// A dBase field type, as `DISPLAY STRUCTURE` has it.
fn dbase_type(t: dbase::FieldType) -> &'static str {
    use dbase::FieldType as T;
    match t {
        T::Character => "C Character",
        T::Date => "D Date",
        T::Float => "F Float",
        T::Numeric => "N Numeric",
        T::Logical => "L Logical",
        T::Currency => "Y Currency",
        T::DateTime => "T DateTime",
        T::Integer => "I Integer",
        T::Double => "B Double",
        T::Memo => "M Memo",
    }
}

/// The decimals of each field. The `dbase` crate reads them but keeps them to
/// itself, so they come from the file's own descriptors (32 bytes each, after
/// the 32 of the header), and only where type and size agree with the crate's.
pub(super) fn dbase_decimals(path: &Path, fields: &[dbase::FieldInfo]) -> Vec<Option<u8>> {
    const DESCRIPTOR: usize = 32;
    let fields = &fields[..fields.len().min(MAX_COLS)];
    let mut bytes = Vec::new();
    let wanted = (DESCRIPTOR * (fields.len() + 1)) as u64;
    if File::open(path)
        .and_then(|f| f.take(wanted).read_to_end(&mut bytes))
        .is_err()
    {
        bytes.clear();
    }
    fields
        .iter()
        .enumerate()
        .map(|(i, field)| {
            let at = DESCRIPTOR * (i + 1);
            let d = bytes.get(at..at + DESCRIPTOR)?;
            (d[11] == u8::from(field.field_type()) && d[16] == field.length()).then_some(d[17])
        })
        .collect()
}

/// The fields of a .dbf, and `about` what its header says of the records.
fn dbase_structure(path: &Path, fields: &[dbase::FieldInfo], about: Vec<String>) -> Structure {
    let decimals = dbase_decimals(path, fields);
    let columns = fields
        .iter()
        .zip(&decimals)
        .map(|(f, dec)| {
            vec![
                f.name().to_string(),
                dbase_type(f.field_type()).to_string(),
                f.length().to_string(),
                dec.map_or_else(|| "?".to_string(), |d| d.to_string()),
            ]
        })
        .collect();
    Structure {
        titles: ["Field", "Type", "Width", "Dec"].map(String::from).to_vec(),
        columns,
        about,
    }
}

/// A dBase / Clipper / FoxPro .dbf file (with companion .dbt memo file if present).
pub fn read_dbf(path: &Path, budget: Budget, sink: &mut dyn RecordSink) -> Result<End, String> {
    let (mut reader, edge) = open_dbf(path, &budget)?;

    let total = reader.fields().len();
    let names: Vec<String> = reader
        .fields()
        .iter()
        .take(MAX_COLS)
        .map(|f| f.name().to_string())
        .collect();
    if names.is_empty() {
        return Ok(End::Complete);
    }
    sink.sheets(&["DBF".to_string()], 0);
    if total > MAX_COLS {
        sink.columns_cut();
    }
    sink.columns(&names);
    let header = reader.header();
    let date = &header.last_update;
    let about = vec![
        format!(
            "Number of data records: {}",
            thousands(header.num_records as usize)
        ),
        format!(
            "Date of last update: {:04}-{:02}-{:02}",
            date.year(),
            date.month(),
            date.day()
        ),
        format!(
            "Record length: {} bytes",
            thousands(usize::from(header.size_of_record))
        ),
    ];
    sink.structure(dbase_structure(path, reader.fields(), about));

    each_dbf_record(&mut reader, &edge, &budget, &names, sink)
}

/// The file under a dBase reader: it ends where the header says the records
/// end, so that the reader stops there even when it started past the first,
/// and it stops with the budget.
struct DbfFile {
    file: File,
    /// Where it is, and where it ends (`u64::MAX` for a memo file).
    at: u64,
    end: u64,
    budget: Budget,
    edge: std::rc::Rc<std::cell::Cell<bool>>,
}

impl Read for DbfFile {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.budget.over() {
            return Err(std::io::Error::other("the reading was stopped"));
        }
        let room = self.end.saturating_sub(self.at);
        if room == 0 && !buf.is_empty() {
            self.edge.set(true);
            return Ok(0);
        }
        let len = buf.len().min(usize::try_from(room).unwrap_or(usize::MAX));
        let n = self.file.read(&mut buf[..len])?;
        self.at += n as u64;
        Ok(n)
    }
}

impl Seek for DbfFile {
    fn seek(&mut self, to: std::io::SeekFrom) -> std::io::Result<u64> {
        self.at = self.file.seek(to)?;
        Ok(self.at)
    }
}

type DbfReader = dbase::Reader<BufReader<DbfFile>>;

/// Opens a dBase file and, when it has memo fields, its memo file, as
/// `dbase::Reader::from_path` does: `.fpt` for the FoxPro versions, `.dbt`
/// for the others. The flag tells that the reader got to the end of the
/// records.
fn open_dbf(
    path: &Path,
    budget: &Budget,
) -> Result<(DbfReader, std::rc::Rc<std::cell::Cell<bool>>), String> {
    let failed = |e: &dyn std::fmt::Display| format!("Failed to open DBF {}: {e}", path.display());
    let edge = std::rc::Rc::new(std::cell::Cell::new(false));
    let open = |p: &Path, end: u64| -> Result<BufReader<DbfFile>, String> {
        let file = File::open(p).map_err(|e| failed(&e))?;
        Ok(BufReader::new(DbfFile {
            file,
            at: 0,
            end,
            budget: budget.clone(),
            edge: edge.clone(),
        }))
    };
    // The header first, for where the records end.
    let probe = dbase::ReaderBuilder::new()
        .build(open(path, u64::MAX)?)
        .map_err(|e| failed(&e))?;
    let header = probe.header();
    let end = u64::from(header.offset_to_first_record)
        + u64::from(header.num_records) * u64::from(header.size_of_record);
    let memo = probe
        .fields()
        .iter()
        .any(|f| f.field_type() == dbase::FieldType::Memo);
    let fox = format!("{:?}", header.file_type).contains("Fox");
    let builder = dbase::ReaderBuilder::new();
    let reader = if memo {
        let memo_path = path.with_extension(if fox { "fpt" } else { "dbt" });
        let memo_file =
            open(&memo_path, u64::MAX).map_err(|_| failed(&"the memo file could not be opened"))?;
        builder.build_with_memo(open(path, end)?, memo_file)
    } else {
        builder.build(open(path, end)?)
    }
    .map_err(|e| failed(&e))?;
    Ok((reader, edge))
}

/// Gives the sink the records from where the reader is, until the end of
/// them, the sink refusing, or the budget running out.
fn each_dbf_record(
    reader: &mut DbfReader,
    edge: &std::cell::Cell<bool>,
    budget: &Budget,
    names: &[String],
    sink: &mut dyn RecordSink,
) -> Result<End, String> {
    let mut pace = Pace::new(budget.clone());
    for record in reader.iter_records() {
        let record = match record {
            Ok(record) => record,
            // Past the last record the header declares, when the reading
            // started further on: the records ended.
            Err(e)
                if edge.get()
                    && matches!(e.kind(), dbase::ErrorKind::IoError(io)
                        if io.kind() == std::io::ErrorKind::UnexpectedEof) =>
            {
                return Ok(End::Complete);
            }
            Err(_) if budget.over() => return Ok(End::OutOfTime),
            Err(e) => return Err(format!("Error reading DBF record: {e}")),
        };
        let cells: Vec<Cell<'_>> = names
            .iter()
            .map(|name| record.get(name).map_or(Cell::Null, dbase_cell))
            .collect();
        if let Some(end) = deliver(&mut pace, sink, &cells) {
            return Ok(end);
        }
    }
    Ok(End::Complete)
}

/// Refuses a spreadsheet that would unpack to more than the budget allows. A
/// spreadsheet is usually a ZIP of XML, so a small file can be enormous inside.
/// The sizes are the ones the ZIP declares.
fn check_unpacked(file: &File, limit: u64) -> Result<(), String> {
    let on_disk = file.metadata().map_err(|e| e.to_string())?.len();
    let size = match zip::ZipArchive::new(file) {
        Ok(mut archive) => {
            let mut sum = 0u64;
            for i in 0..archive.len() {
                let entry = archive
                    .by_index_raw(i)
                    .map_err(|e| format!("Failed to read spreadsheet: {e}"))?;
                sum = sum.saturating_add(entry.size());
            }
            sum
        }
        // An old .xls is not a ZIP; if a damaged one is, calamine will say.
        Err(_) => on_disk,
    };
    if size > limit {
        let mib = |n: u64| n.div_ceil(1 << 20);
        return Err(format!(
            "spreadsheet needs {} MiB to read, over the limit of {} MiB",
            mib(size),
            mib(limit)
        ));
    }
    Ok(())
}

fn sheet_cell(value: &Data) -> Cell<'_> {
    match value {
        Data::Empty => Cell::Null,
        Data::Int(i) => Cell::Int(*i),
        Data::Float(f) => Cell::Float(*f),
        Data::Bool(b) => Cell::Bool(*b),
        Data::String(s) => Cell::Text(Cow::Borrowed(s)),
        other => Cell::Text(Cow::Owned(other.to_string())),
    }
}

/// A value read in a stream: a shared string stays borrowed, so that one long
/// string in many cells costs nothing.
fn streamed_cell<'a>(value: &'a DataRef<'a>) -> Cell<'a> {
    match value {
        DataRef::Empty => Cell::Null,
        DataRef::Int(i) => Cell::Int(*i),
        DataRef::Float(f) => Cell::Float(*f),
        DataRef::Bool(b) => Cell::Bool(*b),
        DataRef::SharedString(s) => Cell::Text(Cow::Borrowed(s)),
        DataRef::String(s) => Cell::Text(Cow::Borrowed(s)),
        other => Cell::Text(Cow::Owned(Data::from(other.clone()).to_string())),
    }
}

/// A sheet read cell by cell, keeping one row at a time. The cells come in the
/// file's order, and whoever wrote the file chose their positions: a cell at the
/// far end of the sheet costs no more than any other.
fn stream_sheet<'a, E: std::fmt::Display>(
    declared: Dimensions,
    mut next: impl FnMut() -> Result<Option<SheetCell<DataRef<'a>>>, E>,
    name: &str,
    budget: Budget,
    sink: &mut dyn RecordSink,
) -> Result<End, String> {
    // A letter is the sheet's own, from A: where a sheet says it starts may be wrong,
    // and a cell left of that would be lost. The width it declares is only a start,
    // and a cell past it widens the table, as in JSON Lines.
    let declared_cols = declared.end.1 as usize + 1;
    let mut letters: Vec<String> = Vec::new();
    let mut row: Vec<DataRef<'a>> = Vec::new();
    let mut at: Option<u32> = None;
    let mut cut = false;
    let mut pace = Pace::new(budget);
    let mut flush =
        |row: &mut Vec<DataRef<'a>>, pace: &mut Pace, sink: &mut dyn RecordSink| -> Option<End> {
            let width = row.len().max(declared_cols.min(MAX_COLS));
            if width > letters.len() {
                letters = (0..width).map(column_letter).collect();
                sink.columns(&letters);
            }
            let cells: Vec<Cell<'_>> = row.iter().map(streamed_cell).collect();
            let end = deliver(pace, sink, &cells);
            drop(cells);
            row.clear();
            end
        };
    loop {
        let cell = next().map_err(|e| {
            let shown = TableGrid::sanitize_cell(name);
            format!("Failed to read sheet '{shown}': {e}")
        })?;
        let Some(cell) = cell else { break };
        // Empty cells give no record, so the clock has to be looked at here too.
        if pace.over() {
            return Ok(End::OutOfTime);
        }
        if cell.get_value() == &DataRef::Empty {
            continue;
        }
        let (r, c) = cell.get_position();
        // Past the format's rows, or going back: each row is written once, so what
        // a file can ask for stays within the format's rows.
        if r >= MAX_SHEET_ROWS || at.is_some_and(|at| r < at) {
            continue;
        }
        if at != Some(r) {
            if let Some(previous) = at {
                if let Some(end) = flush(&mut row, &mut pace, sink) {
                    return Ok(end);
                }
                // Empty rows in the middle stay, and the time limit counts them.
                for _ in previous.saturating_add(1)..r {
                    if let Some(end) = flush(&mut row, &mut pace, sink) {
                        return Ok(end);
                    }
                }
            }
            at = Some(r);
        }
        let col = c as usize;
        if col >= MAX_COLS {
            if !cut {
                cut = true;
                sink.columns_cut();
            }
            continue;
        }
        if col >= row.len() {
            row.resize(col + 1, DataRef::Empty);
        }
        let value = cell.get_value().clone();
        row[col] = value;
    }
    if at.is_some()
        && let Some(end) = flush(&mut row, &mut pace, sink)
    {
        return Ok(end);
    }
    Ok(End::Complete)
}

/// A sheet its reader loads whole, there being no other way (`.ods`, `.xls`).
fn range_sheet<RS: Read + Seek>(
    workbook: &mut impl Reader<RS, Error: std::fmt::Display>,
    name: &str,
    budget: Budget,
    sink: &mut dyn RecordSink,
) -> Result<End, String> {
    let range = workbook.worksheet_range(name).map_err(|e| {
        let shown = TableGrid::sanitize_cell(name);
        format!("Failed to read sheet '{shown}': {e}")
    })?;
    let (height, width) = range.get_size();
    let cols = width.min(MAX_COLS);
    if width > MAX_COLS {
        sink.columns_cut();
    }
    let letters: Vec<String> = (0..cols).map(column_letter).collect();
    sink.columns(&letters);

    let mut pace = Pace::new(budget);
    for r in 0..height {
        let cells: Vec<Cell<'_>> = (0..cols)
            .map(|c| range.get((r, c)).map_or(Cell::Null, sheet_cell))
            .collect();
        if let Some(end) = deliver(&mut pace, sink, &cells) {
            return Ok(end);
        }
    }
    Ok(End::Complete)
}

fn open_book<T, RS>(path: &Path, reader: RS) -> Result<T, String>
where
    RS: Read + Seek,
    T: Reader<RS, Error: std::fmt::Display>,
{
    T::new(reader).map_err(|e| format!("Failed to open spreadsheet {}: {e}", path.display()))
}

/// The sheet's name, once the sink knows the file's sheets.
fn pick_sheet(names: &[String], sheet: usize, sink: &mut dyn RecordSink) -> Result<String, String> {
    let Some(name) = names.get(sheet) else {
        return Err("Spreadsheet has no such sheet".to_string());
    };
    sink.sheets(names, sheet);
    Ok(name.clone())
}

/// The kinds of spreadsheet `calamine` reads, by the file's extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Book {
    Xlsx,
    Xlsb,
    Ods,
    Xls,
}

impl Book {
    pub fn of(path: &Path) -> Option<Book> {
        let ext = path.extension()?.to_str()?.to_ascii_lowercase();
        match ext.as_str() {
            "xlsx" => Some(Book::Xlsx),
            "xlsb" => Some(Book::Xlsb),
            "ods" => Some(Book::Ods),
            "xls" => Some(Book::Xls),
            _ => None,
        }
    }
}

/// What a spreadsheet that cannot be opened is told with.
pub const SHEET_NOT_OPENED: &str = "Failed to open spreadsheet";

/// A sheet (by position) of an Excel / ODS spreadsheet using `calamine`, in
/// a process apart.
pub fn read_spreadsheet(
    path: &Path,
    sheet: usize,
    budget: Budget,
    sink: &mut dyn RecordSink,
) -> Result<End, String> {
    match Book::of(path) {
        Some(book) => {
            crate::viewer::table_worker::client::read_sheet(path, book, sheet, &budget, sink)
        }
        None => Err(format!(
            "{SHEET_NOT_OPENED} {}: not a known format",
            path.display()
        )),
    }
}

/// [`read_spreadsheet`] with no process between.
#[cfg(test)]
pub fn read_spreadsheet_here(
    path: &Path,
    book: Book,
    sheet: usize,
    budget: Budget,
    sink: &mut dyn RecordSink,
) -> Result<End, String> {
    let file = File::open(path).map_err(|e| format!("{SHEET_NOT_OPENED}: {e}"))?;
    read_spreadsheet_file(file, path, book, sheet, budget, sink)
}

/// A sheet of the spreadsheet open as `file`; `path` is only shown. Its size
/// is checked first, by what the ZIP declares, and that holds: the `zip` crate
/// refuses an entry that gives more than it declared.
pub fn read_spreadsheet_file(
    mut file: File,
    path: &Path,
    book: Book,
    sheet: usize,
    budget: Budget,
    sink: &mut dyn RecordSink,
) -> Result<End, String> {
    check_unpacked(&file, budget.unpacked)?;
    // The check left the file wherever it read last, and an `.xls` is read
    // from where the file is.
    file.rewind()
        .map_err(|e| format!("{SHEET_NOT_OPENED} {}: {e}", path.display()))?;
    match read_book(file, path, book, sheet, budget.clone(), sink) {
        // Whatever calamine made of it, the file stopped being read.
        Err(_) if budget.over() => Ok(End::OutOfTime),
        result => result,
    }
}

fn read_book(
    file: File,
    path: &Path,
    book: Book,
    sheet: usize,
    budget: Budget,
    sink: &mut dyn RecordSink,
) -> Result<End, String> {
    let reader = BufReader::new(Stoppable::new(file, budget.clone()));
    match book {
        Book::Xlsx => {
            let mut book: Xlsx<_> = open_book(path, reader)?;
            let name = pick_sheet(&book.sheet_names(), sheet, sink)?;
            let mut cells = match book.worksheet_cells_reader(&name) {
                Ok(cells) => cells,
                // A chart takes a tab of its own, and has no cells.
                Err(XlsxError::NotAWorksheet(_)) => return Ok(End::Complete),
                Err(e) => {
                    let shown = TableGrid::sanitize_cell(&name);
                    return Err(format!("Failed to read sheet '{shown}': {e}"));
                }
            };
            let declared = cells.dimensions();
            stream_sheet(declared, || cells.next_cell(), &name, budget, sink)
        }
        Book::Xlsb => {
            let mut book: Xlsb<_> = open_book(path, reader)?;
            let name = pick_sheet(&book.sheet_names(), sheet, sink)?;
            let mut cells = book.worksheet_cells_reader(&name).map_err(|e| {
                let shown = TableGrid::sanitize_cell(&name);
                format!("Failed to read sheet '{shown}': {e}")
            })?;
            let declared = cells.dimensions();
            stream_sheet(declared, || cells.next_cell(), &name, budget, sink)
        }
        Book::Ods => {
            let mut book: Ods<_> = open_book(path, reader)?;
            let name = pick_sheet(&book.sheet_names(), sheet, sink)?;
            range_sheet(&mut book, &name, budget, sink)
        }
        Book::Xls => {
            let mut book: Xls<_> = open_book(path, reader)?;
            let name = pick_sheet(&book.sheet_names(), sheet, sink)?;
            range_sheet(&mut book, &name, budget, sink)
        }
    }
}

pub(super) fn is_interrupted(error: &rusqlite::Error) -> bool {
    matches!(
        error,
        rusqlite::Error::SqliteFailure(e, _) if e.code == rusqlite::ErrorCode::OperationInterrupted
    )
}

/// Why a statement that changes something does not run.
pub const READS_ONLY: &str =
    "Xylem only reads here: to change data use another program (Esc, then O opens one)";

/// What to read from a database. Only what the user typed is ever a query.
#[derive(Debug, Clone, Copy)]
pub enum SqlitePart<'a> {
    First,
    Table(&'a str),
    Query(&'a str),
}

/// A value SQLite gives back, as text for the structure.
fn sqlite_text(value: rusqlite::types::ValueRef<'_>) -> String {
    use rusqlite::types::ValueRef as V;
    match value {
        V::Null => String::new(),
        V::Integer(i) => i.to_string(),
        V::Real(r) => r.to_string(),
        V::Text(t) => String::from_utf8_lossy(t).into_owned(),
        V::Blob(b) => format!("<Blob {} bytes>", b.len()),
    }
}

/// What the database declares of a table's or view's columns. The name is a
/// parameter, never part of the SQL. `None` when SQLite does not say.
fn sqlite_structure(conn: &rusqlite::Connection, table: &str, view: bool) -> Option<Structure> {
    let sql = format!(
        "SELECT name, type, \"notnull\", dflt_value, pk FROM pragma_table_info(?1) LIMIT {MAX_COLS}"
    );
    let mut stmt = conn.prepare(&sql).ok()?;
    let mut rows = stmt.query([table]).ok()?;
    let mut columns = Vec::new();
    while let Ok(Some(row)) = rows.next() {
        let text = |i| row.get_ref(i).map_or_else(|_| String::new(), sqlite_text);
        let flag = |i| match row.get_ref(i) {
            Ok(rusqlite::types::ValueRef::Integer(n)) if n > 0 => n,
            _ => 0,
        };
        columns.push(vec![
            text(0),
            text(1),
            if flag(2) > 0 { "yes" } else { "" }.to_string(),
            text(3),
            match flag(4) {
                0 => String::new(),
                n => n.to_string(),
            },
        ]);
    }
    if columns.is_empty() {
        return None;
    }
    let what = if view { "View" } else { "Table" };
    let mut about = vec![format!("{what}: {table}")];
    about.extend(sqlite_indexes(conn, table));
    Some(Structure {
        titles: ["Column", "Declared type", "Not null", "Default", "Key"]
            .map(String::from)
            .to_vec(),
        columns,
        about,
    })
}

/// The indexes shown in the structure, at most: a hostile file can have thousands.
pub(super) const MAX_INDEXES: usize = 32;

/// A line per index of a table: its name, `unique`, and its columns in order.
/// Names are parameters, never part of the SQL.
fn sqlite_indexes(conn: &rusqlite::Connection, table: &str) -> Vec<String> {
    let list = format!(
        "SELECT name, \"unique\" FROM pragma_index_list(?1) ORDER BY name LIMIT {}",
        MAX_INDEXES + 1
    );
    let cols = format!("SELECT name FROM pragma_index_info(?1) ORDER BY seqno LIMIT {MAX_COLS}");
    let (Ok(mut list), Ok(mut cols)) = (conn.prepare(&list), conn.prepare(&cols)) else {
        return Vec::new();
    };
    let Ok(indexes) = list.query_map([table], |row| {
        Ok((
            sqlite_text(row.get_ref(0)?),
            matches!(row.get_ref(1)?, rusqlite::types::ValueRef::Integer(n) if n > 0),
        ))
    }) else {
        return Vec::new();
    };
    let indexes: Vec<(String, bool)> = indexes.flatten().collect();
    let mut lines: Vec<String> = indexes
        .iter()
        .take(MAX_INDEXES)
        .map(|(name, unique)| {
            let names: Vec<String> = cols
                .query_map([name], |row| Ok(sqlite_text(row.get_ref(0)?)))
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default();
            // An expression has no name.
            let names: Vec<&str> = names
                .iter()
                .map(|n| if n.is_empty() { "(expression)" } else { n })
                .collect();
            let unique = if *unique { " unique" } else { "" };
            format!("Index {name}{unique}: {}", names.join(", "))
        })
        .collect();
    if indexes.len() > MAX_INDEXES {
        lines.push(format!("(only the first {MAX_INDEXES} indexes)"));
    }
    lines
}

/// The columns a query gives, with the type each one has where it comes
/// straight from a table's column; an expression has none.
fn query_structure(stmt: &rusqlite::Statement<'_>, cols: usize) -> Structure {
    let columns = stmt
        .columns()
        .take(cols)
        .map(|c| {
            vec![
                c.name().to_string(),
                c.decl_type().unwrap_or("(expression)").to_string(),
            ]
        })
        .collect();
    Structure {
        titles: ["Column", "Declared type"].map(String::from).to_vec(),
        columns,
        about: vec!["Columns of the query's result".to_string()],
    }
}

/// The name SQLite opens `path` by: a `file:` URI that says the file does
/// not change (`immutable=1`), with every byte that could mean something
/// in a URI written as `%XX`.
///
/// Immutable, SQLite opens the database file and no other: it takes no
/// lock, and neither reads nor creates the `-wal`, the `-shm` and the
/// `-journal` beside it. So looking at a database writes nothing to its
/// folder, and the process that reads it needs to open nothing once shut in
/// (`table_worker`). What it costs: changes that are still in the WAL are
/// not seen ([`sqlite_pending`]), and a database being written at that
/// moment can be read half changed, or end in an error.
fn sqlite_uri(path: &str) -> String {
    // On Windows SQLite takes `/C:/dir/file` for `C:\dir\file`.
    let path = if cfg!(windows) {
        let path = path.replace('\\', "/");
        match path.as_bytes() {
            [drive, b':', ..] if drive.is_ascii_alphabetic() => format!("/{path}"),
            _ => path,
        }
    } else {
        path.to_string()
    };
    // An empty authority before a path that starts at the root: `//host/…`
    // would otherwise be read as naming a host.
    let mut uri = String::from(if path.starts_with('/') {
        "file://"
    } else {
        "file:"
    });
    for byte in path.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                uri.push(byte as char);
            }
            // The `:` of a drive, which SQLite looks for as it is.
            b':' if cfg!(windows) => uri.push(':'),
            _ => uri.push_str(&format!("%{byte:02X}")),
        }
    }
    uri.push_str("?immutable=1");
    uri
}

/// What a database opened as one that does not change ([`sqlite_uri`])
/// leaves out, to be said beside the table: a WAL or a rollback journal
/// with something in it. Only the sizes of the two files are asked.
pub fn sqlite_pending(path: &Path) -> Option<&'static str> {
    let beside = |suffix: &str| {
        let mut name = path.as_os_str().to_os_string();
        name.push(suffix);
        std::fs::metadata(name).is_ok_and(|m| m.len() > 0)
    };
    if beside("-wal") {
        Some("changes still in the WAL file are not shown")
    } else if beside("-journal") {
        Some("a change was under way: the journal file is not applied")
    } else {
        None
    }
}

/// A database opened in strictly defensive read-only mode, as a file that
/// does not change ([`sqlite_uri`]), with SQLite's ceilings lowered and
/// nothing but reading allowed, and with no time limit yet (see
/// [`limit_sqlite_time`]). Nothing of the file is read here: SQLite reads
/// its header with the first statement.
pub fn open_sqlite(path: &Path) -> Result<rusqlite::Connection, String> {
    use rusqlite::hooks::AuthContext;
    use rusqlite::{Connection, OpenFlags, ffi};

    // Read only, and the name is a URI only because this flag says so.
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_NO_MUTEX
        | OpenFlags::SQLITE_OPEN_URI;
    let path_str = path
        .to_str()
        .ok_or_else(|| "Invalid UTF-8 in SQLite path".to_string())?;

    let mut conn = Connection::open_with_flags(sqlite_uri(path_str), flags)
        .map_err(|e| format!("Failed to open SQLite database: {e}"))?;

    // Hardening: Defensive mode + Disable extensions
    // SAFETY: conn.handle() returns a valid sqlite3 connection handle managed by rusqlite.
    unsafe {
        let rc = ffi::sqlite3_db_config(
            conn.handle(),
            ffi::SQLITE_DBCONFIG_DEFENSIVE,
            1,
            std::ptr::null_mut::<i32>(),
        );
        if rc != ffi::SQLITE_OK {
            return Err("Failed to enable SQLITE_DBCONFIG_DEFENSIVE".to_string());
        }

        ffi::sqlite3_db_config(
            conn.handle(),
            ffi::SQLITE_DBCONFIG_ENABLE_LOAD_EXTENSION,
            0,
            std::ptr::null_mut::<i32>(),
        );
    }

    // Opening a view runs what the file wrote in it: nothing it names may be unsafe.
    // What a large ORDER BY or GROUP BY would write to a temporary file stays
    // in memory: the process that reads may create no file.
    let _ = conn.execute_batch(
        "PRAGMA query_only = ON; PRAGMA trusted_schema = OFF; PRAGMA temp_store = MEMORY;",
    );
    limit_sqlite_sizes(&conn)?;
    // Last: the PRAGMAs above are not among those it lets through.
    conn.authorizer(Some(|context: AuthContext<'_>| sqlite_may(&context.action)))
        .map_err(|e| format!("Failed to restrict the SQLite database: {e}"))?;
    Ok(conn)
}

/// The longest SQL text SQLite compiles: a typed query, or what the file says
/// a view is.
const SQLITE_SQL_BYTES: i32 = 1 << 20;
/// The largest text, BLOB or row SQLite builds (its own default is 1 GB).
const SQLITE_VALUE_BYTES: i32 = 256 << 20;
/// How deep an expression may nest (the default is 1000): each level is a
/// level of recursion in SQLite, on the stack of the thread that reads.
const SQLITE_EXPR_DEPTH: i32 = 250;
/// The longest pattern of a LIKE or a GLOB (the default is 50,000). Matching
/// one is a single step, which the progress handler cannot stop, and with
/// many wildcards it takes time that grows fast with the pattern's length.
const SQLITE_PATTERN_BYTES: i32 = 1000;

/// SQLite's own ceilings, lowered: whatever the file or a typed query asks
/// beyond them is refused by SQLite with an error. No database can be
/// attached, whoever asks.
pub(super) fn limit_sqlite_sizes(conn: &rusqlite::Connection) -> Result<(), String> {
    use rusqlite::limits::Limit;
    for (limit, value) in [
        (Limit::SQLITE_LIMIT_SQL_LENGTH, SQLITE_SQL_BYTES),
        (Limit::SQLITE_LIMIT_LENGTH, SQLITE_VALUE_BYTES),
        (Limit::SQLITE_LIMIT_EXPR_DEPTH, SQLITE_EXPR_DEPTH),
        (
            Limit::SQLITE_LIMIT_LIKE_PATTERN_LENGTH,
            SQLITE_PATTERN_BYTES,
        ),
        (Limit::SQLITE_LIMIT_ATTACHED, 0),
        (Limit::SQLITE_LIMIT_TRIGGER_DEPTH, 0),
        (Limit::SQLITE_LIMIT_WORKER_THREADS, 0),
    ] {
        conn.set_limit(limit, value)
            .map_err(|e| format!("Failed to limit the SQLite database: {e}"))?;
    }
    Ok(())
}

/// The PRAGMAs a query may read as tables (`pragma_table_info('t')`), which
/// is how the structure of a table is read here: they describe the schema
/// and change nothing.
const SQLITE_PRAGMAS: [&str; 11] = [
    "collation_list",
    "database_list",
    "foreign_key_list",
    "function_list",
    "index_info",
    "index_list",
    "index_xinfo",
    "pragma_list",
    "table_info",
    "table_list",
    "table_xinfo",
];

/// What SQLite may compile on a database opened here, asked by SQLite for
/// each thing a statement would do, whether typed or written in the file (a
/// view): reading, and nothing else. `query_only` already refuses writes
/// when they run; this refuses them, and ATTACH, when they are compiled.
fn sqlite_may(action: &rusqlite::hooks::AuthAction<'_>) -> rusqlite::hooks::Authorization {
    use rusqlite::hooks::{AuthAction, Authorization};
    let allowed = match action {
        AuthAction::Select | AuthAction::Recursive | AuthAction::Read { .. } => true,
        AuthAction::Function { function_name } => {
            !function_name.eq_ignore_ascii_case("load_extension")
        }
        AuthAction::Pragma { pragma_name, .. } => SQLITE_PRAGMAS
            .iter()
            .any(|p| pragma_name.eq_ignore_ascii_case(p)),
        _ => false,
    };
    if allowed {
        Authorization::Allow
    } else {
        Authorization::Deny
    }
}

/// A query can take forever without giving a single row: SQLite looks at the
/// budget every so many steps. Without it the query has no limit, so it is
/// better not to read at all.
pub(super) fn limit_sqlite_time(
    conn: &mut rusqlite::Connection,
    budget: &Budget,
) -> Result<(), String> {
    if budget.deadline.is_some() || budget.cancel.is_some() {
        let budget = budget.clone();
        conn.progress_handler(SQLITE_STEPS, Some(move || budget.over()))
            .map_err(|e| format!("Failed to limit the time of the query: {e}"))?;
    }
    Ok(())
}

/// What of a database is read: its tables and views, from which of them on
/// they are views, the SQL that gives the rows, and which table that is.
struct SqliteChoice {
    tables: Vec<String>,
    first_view: usize,
    query: String,
    active: usize,
}

/// Why SQLite did not compile a statement. One the authorizer refused
/// ([`sqlite_may`]) is said as any other that does more than read.
fn statement_error(error: rusqlite::Error) -> String {
    match &error {
        rusqlite::Error::SqliteFailure(e, _)
            if e.code == rusqlite::ErrorCode::AuthorizationForStatementDenied =>
        {
            READS_ONLY.to_string()
        }
        _ => format!("SQL statement error: {error}"),
    }
}

/// Lists the tables and picks the part. `None`: the database has no tables.
fn choose_sqlite_part(
    conn: &rusqlite::Connection,
    part: SqlitePart<'_>,
) -> Result<Option<SqliteChoice>, String> {
    use rusqlite::fallible_iterator::FallibleIterator;

    // List user tables, then views (bounded to prevent DoS from DB with millions of tables)
    let mut table_stmt = conn
        .prepare(
            "SELECT name, type = 'view' FROM sqlite_master WHERE type IN ('table', 'view') \
             AND name NOT LIKE 'sqlite_%' ORDER BY type = 'view', name LIMIT 1000",
        )
        .map_err(|e| format!("Failed to query tables: {e}"))?;
    let listed: Vec<(String, bool)> = table_stmt
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))
        .map_err(|e| format!("Query error: {e}"))?
        .flatten()
        .collect();
    let first_view = listed.iter().filter(|(_, view)| !view).count();
    let tables: Vec<String> = listed.into_iter().map(|(name, _)| name).collect();

    if tables.is_empty() && !matches!(part, SqlitePart::Query(_)) {
        return Ok(None);
    }

    // A table's name comes from the file: it is only ever a name, never SQL.
    let select = |idx: usize| format!("SELECT * FROM \"{}\"", tables[idx].replace('"', "\"\""));
    let (query, active) = match part {
        SqlitePart::Query(q) => {
            // SQLite calls PRAGMA and ATTACH read-only too, so the word comes first.
            let reads = q.split_whitespace().next().is_some_and(|w| {
                w.eq_ignore_ascii_case("select") || w.eq_ignore_ascii_case("with")
            });
            if !reads {
                return Err(READS_ONLY.to_string());
            }
            let mut statements = rusqlite::Batch::new(conn, q);
            let first = statements.next().map_err(statement_error)?;
            if !first.is_some_and(|s| s.readonly()) {
                return Err(READS_ONLY.to_string());
            }
            if !matches!(statements.next(), Ok(None)) {
                return Err("Only one statement can run at a time".to_string());
            }
            (q.to_string(), 0)
        }
        SqlitePart::Table(tbl) => {
            let idx = tables
                .iter()
                .position(|t| t == tbl)
                .or_else(|| {
                    tables
                        .iter()
                        .position(|t| TableGrid::sanitize_cell(t) == tbl)
                })
                .unwrap_or(0);
            (select(idx), idx)
        }
        SqlitePart::First => (select(0), 0),
    };
    Ok(Some(SqliteChoice {
        tables,
        first_view,
        query,
        active,
    }))
}

/// Gives the sink each row SQLite gives, `cols` values of it, until the end,
/// the sink refusing, or the time running out.
fn stream_sqlite_rows(
    mut rows: rusqlite::Rows<'_>,
    cols: usize,
    budget: Budget,
    sink: &mut dyn RecordSink,
) -> Result<End, String> {
    let mut pace = Pace::new(budget);
    loop {
        let row = match rows.next() {
            Ok(Some(row)) => row,
            Ok(None) => return Ok(End::Complete),
            Err(e) if is_interrupted(&e) => return Ok(End::OutOfTime),
            Err(e) => return Err(format!("Row read error: {e}")),
        };
        let cells: Vec<Cell<'_>> = (0..cols)
            .map(|i| match row.get_ref(i) {
                Ok(rusqlite::types::ValueRef::Null) | Err(_) => Cell::Null,
                Ok(rusqlite::types::ValueRef::Integer(i)) => Cell::Int(i),
                Ok(rusqlite::types::ValueRef::Real(r)) => Cell::Float(r),
                Ok(rusqlite::types::ValueRef::Text(t)) => Cell::Text(String::from_utf8_lossy(t)),
                Ok(rusqlite::types::ValueRef::Blob(b)) => Cell::Bytes(b),
            })
            .collect();
        if let Some(end) = deliver(&mut pace, sink, &cells) {
            return Ok(end);
        }
    }
}

/// A table or query result from an SQLite database in strictly defensive
/// read-only mode, read here. The viewer reads it in a process apart
/// (`table_worker`), which calls [`read_sqlite_on`]; this is for the tests
/// that compare the two.
#[cfg(test)]
pub fn read_sqlite(
    path: &Path,
    part: SqlitePart<'_>,
    budget: Budget,
    sink: &mut dyn RecordSink,
) -> Result<End, String> {
    read_sqlite_on(&mut open_sqlite(path)?, part, budget, sink)
}

/// The same, on a database already open ([`open_sqlite`]): the process
/// apart opens it before it shuts itself in.
pub fn read_sqlite_on(
    conn: &mut rusqlite::Connection,
    part: SqlitePart<'_>,
    budget: Budget,
    sink: &mut dyn RecordSink,
) -> Result<End, String> {
    limit_sqlite_time(conn, &budget)?;
    let conn = &*conn;
    let Some(SqliteChoice {
        tables,
        first_view,
        query,
        active,
    }) = choose_sqlite_part(conn, part)?
    else {
        sink.columns(&["Status".to_string()]);
        let _ = sink.record(&[Cell::Text(Cow::Borrowed("(Database has no tables)"))]);
        return Ok(End::Complete);
    };
    sink.sheets(&tables, active);
    sink.first_view(first_view);

    let mut stmt = conn.prepare(&query).map_err(statement_error)?;

    let total = stmt.column_count();
    let names: Vec<String> = stmt
        .column_names()
        .take(MAX_COLS)
        .map(str::to_string)
        .collect();
    let cols = names.len();
    if total > MAX_COLS {
        sink.columns_cut();
    }
    sink.columns(&names);
    if matches!(part, SqlitePart::Query(_)) {
        sink.structure(query_structure(&stmt, cols));
    } else if let Some(structure) = sqlite_structure(conn, &tables[active], active >= first_view) {
        sink.structure(structure);
    }

    let rows = stmt
        .query([])
        .map_err(|e| format!("SQL execution error: {e}"))?;
    stream_sqlite_rows(rows, cols, budget, sink)
}

/// A table that can be read from any of its rows, again and again, as the
/// viewer's window over it moves (see `table_window`). Each thread opens its own.
pub trait RowSource: Send {
    /// Gives the sink the records from row `from` (from 0) on, as `read_*` do:
    /// until the end, the sink refusing, or the budget running out.
    fn read_from(
        &mut self,
        from: usize,
        budget: Budget,
        sink: &mut dyn RecordSink,
    ) -> Result<End, String>;

    /// How many rows the table has; `None` if the budget ran out first. On
    /// the way it may tell `progress` the rows counted so far and, when they
    /// grow, the columns (the file's names, not yet safe to show).
    fn count(
        &mut self,
        budget: Budget,
        progress: &mut Progress<'_>,
    ) -> Result<Option<usize>, String>;
}

/// What a count says as it goes: the rows so far, and the columns when they grew.
pub type Progress<'a> = dyn FnMut(usize, Option<&[String]>) + 'a;

/// A table, view or query of a database, read by `LIMIT` and `OFFSET` on a
/// connection someone else keeps.
pub struct SqliteQuery {
    /// The SQL that gives the rows, to be wrapped as `SELECT * FROM (…)`.
    query: String,
    cols: usize,
}

impl SqliteQuery {
    /// Picks the part of the database as [`read_sqlite_on`] does, checking
    /// a typed query in the same way.
    pub fn new(conn: &rusqlite::Connection, part: SqlitePart<'_>) -> Result<Self, String> {
        let choice = choose_sqlite_part(conn, part)?
            .ok_or_else(|| "the database has no tables".to_string())?;
        // Wrapped, a `;` would end the statement early, and a `--` comment
        // would hide the parenthesis that closes it (hence the line breaks).
        let query = first_statement(conn, &choice.query)?
            .trim_end_matches(|c: char| c == ';' || c.is_whitespace())
            .to_string();
        let cols = conn
            .prepare(&query)
            .map_err(statement_error)?
            .column_count()
            .min(MAX_COLS);
        Ok(SqliteQuery { query, cols })
    }

    /// The names of its columns, [`MAX_COLS`] at most.
    pub fn names(&self, conn: &rusqlite::Connection) -> Result<Vec<String>, String> {
        let stmt = conn.prepare(&self.query).map_err(statement_error)?;
        Ok(stmt
            .column_names()
            .take(self.cols)
            .map(str::to_string)
            .collect())
    }

    /// The query, wrapped with `tail`: whatever was typed, it stays one
    /// statement that only reads.
    fn wrapped<'c>(
        &self,
        conn: &'c rusqlite::Connection,
        head: &str,
        tail: &str,
    ) -> Result<rusqlite::Statement<'c>, String> {
        let sql = format!("{head} (\n{}\n){tail}", self.query);
        let stmt = conn.prepare(&sql).map_err(statement_error)?;
        if !stmt.readonly() {
            return Err(READS_ONLY.to_string());
        }
        Ok(stmt)
    }

    /// The records from row `from` (from 0) on, as [`RowSource::read_from`].
    pub fn read_from(
        &self,
        conn: &mut rusqlite::Connection,
        from: usize,
        budget: Budget,
        sink: &mut dyn RecordSink,
    ) -> Result<End, String> {
        limit_sqlite_time(conn, &budget)?;
        let mut stmt = self.wrapped(conn, "SELECT * FROM", " LIMIT -1 OFFSET ?1")?;
        let from = i64::try_from(from).map_err(|_| "row out of range".to_string())?;
        let rows = stmt
            .query([from])
            .map_err(|e| format!("SQL execution error: {e}"))?;
        stream_sqlite_rows(rows, self.cols, budget, sink)
    }

    /// How many rows it has, as [`RowSource::count`].
    pub fn count(
        &self,
        conn: &mut rusqlite::Connection,
        budget: Budget,
    ) -> Result<Option<usize>, String> {
        limit_sqlite_time(conn, &budget)?;
        let mut stmt = self.wrapped(conn, "SELECT count(*) FROM", "")?;
        match stmt.query_row([], |row| row.get::<_, i64>(0)) {
            Ok(n) => Ok(Some(usize::try_from(n).unwrap_or(0))),
            Err(e) if is_interrupted(&e) => Ok(None),
            Err(e) => Err(format!("SQL execution error: {e}")),
        }
    }
}

/// The text of the first statement of `sql`, up to where SQLite says it ends:
/// whatever comes after it (a comment, more `;`) is left out.
fn first_statement<'a>(conn: &rusqlite::Connection, sql: &'a str) -> Result<&'a str, String> {
    use rusqlite::ffi;
    let text = std::ffi::CString::new(sql).map_err(|_| "a NUL in the query".to_string())?;
    let mut stmt = std::ptr::null_mut();
    let mut tail = std::ptr::null();
    // SAFETY: the handle is a valid connection, `text` lives through the call
    // and ends in NUL, and the statement prepared is finalized right away.
    let rc = unsafe {
        let rc = ffi::sqlite3_prepare_v2(conn.handle(), text.as_ptr(), -1, &mut stmt, &mut tail);
        ffi::sqlite3_finalize(stmt);
        rc
    };
    if rc != ffi::SQLITE_OK || tail.is_null() {
        return Err("SQL statement error: the query could not be read again".to_string());
    }
    let end = (tail as usize).saturating_sub(text.as_ptr() as usize);
    sql.get(..end)
        .ok_or_else(|| "SQL statement error: the query could not be read again".to_string())
}

/// A file's size and time of its last change: what tells that it is still the
/// one that was read.
pub type Stamp = Option<(u64, std::time::SystemTime)>;

pub fn file_stamp(path: &Path) -> Stamp {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.len(), meta.modified().ok()?))
}

/// Whether the file is still the one an index was made of.
fn still(path: &Path, stamp: Stamp) -> Result<(), String> {
    if file_stamp(path) == stamp {
        Ok(())
    } else {
        Err(FILE_CHANGED.to_string())
    }
}

/// What reading a table says when its file is no longer the one it was:
/// whatever its index knew of it no longer holds.
pub const FILE_CHANGED: &str = "the file changed: R reloads";

/// The rows from one mark of a [`RowIndex`] to the next.
pub const MARK_EVERY: usize = 256;
/// The most marks an index keeps: 32 MiB, and about a billion rows.
const MAX_MARKS: usize = 1 << 22;

/// Where the rows of a text table start, one row in every [`MARK_EVERY`],
/// found by its count and shared by every reader of it: reaching row N reads
/// from the last mark before it. Only in memory.
pub struct RowIndex(std::sync::Mutex<Marks>);

struct Marks {
    /// The byte where row `k * MARK_EVERY` starts, for each `k` so far; the
    /// first is put by the first reader.
    bytes: Vec<u64>,
    /// Set when the count reached the end: how many rows the file has.
    rows: Option<usize>,
    /// The columns of JSON Lines, in the order the count found them.
    names: Vec<String>,
}

impl RowIndex {
    /// An index with nothing in it yet; JSON Lines starts with the columns
    /// already found, in the order they were found.
    pub fn new(names: Vec<String>) -> Arc<Self> {
        Arc::new(RowIndex(std::sync::Mutex::new(Marks {
            bytes: Vec::new(),
            rows: None,
            names,
        })))
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Marks> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Notes that `row` starts at `at`, if it is the next mark to note.
    /// False when the index is full.
    fn note(&self, row: usize, at: u64) -> bool {
        if !row.is_multiple_of(MARK_EVERY) {
            return true;
        }
        let mut marks = self.lock();
        let k = row / MARK_EVERY;
        if k == marks.bytes.len() {
            if k >= MAX_MARKS {
                return false;
            }
            marks.bytes.push(at);
        }
        true
    }

    /// Where a count goes on from: the last mark, or the whole count if it
    /// is done.
    fn resume(&self) -> Result<(usize, u64), usize> {
        let marks = self.lock();
        if let Some(rows) = marks.rows {
            return Err(rows);
        }
        let k = marks.bytes.len().saturating_sub(1);
        Ok((k * MARK_EVERY, marks.bytes.get(k).copied().unwrap_or(0)))
    }

    /// How a count ended: with the rows, out of time, or the index full.
    fn counted(&self, end: End, rows: usize) -> Result<Option<usize>, String> {
        match end {
            End::Complete => {
                self.lock().rows = Some(rows);
                Ok(Some(rows))
            }
            End::OutOfTime => Ok(None),
            End::Refused => Err(format!(
                "over {} rows, the most Xylem counts",
                thousands(MAX_MARKS * MARK_EVERY)
            )),
        }
    }

    /// The first mark, at the start of the rows, if there is none yet.
    fn start_at(&self, at: u64) {
        let mut marks = self.lock();
        if marks.bytes.is_empty() {
            marks.bytes.push(at);
        }
    }

    /// The last mark at or before `row`: its row and its byte.
    fn before(&self, row: usize) -> (usize, u64) {
        let marks = self.lock();
        let k = (row / MARK_EVERY).min(marks.bytes.len().saturating_sub(1));
        (k * MARK_EVERY, marks.bytes.get(k).copied().unwrap_or(0))
    }
}

/// How a text table is cut into records.
#[derive(Clone, Copy)]
enum TextKind {
    Csv { delimiter: u8 },
    Jsonl,
}

/// A record of a text table, as its reader gives it.
enum TextRecord<'a> {
    Csv(&'a csv::ByteRecord),
    Json(&'a JsonObject),
}

/// A CSV, TSV or JSON Lines file read by its [`RowIndex`]: from the mark
/// before a row, never more than [`MARK_EVERY`] rows to pass over, once the
/// count has gone by it.
pub struct TextRows {
    path: std::path::PathBuf,
    /// How the file was when its first rows were read.
    stamp: Stamp,
    index: Arc<RowIndex>,
    kind: TextKind,
}

impl TextRows {
    /// A CSV or TSV file, laid out as [`read_csv`] reads it.
    pub fn csv(
        path: &Path,
        delimiter: Option<u8>,
        stamp: Stamp,
        index: Arc<RowIndex>,
    ) -> Result<Self, String> {
        let mut rows = TextRows {
            path: path.to_path_buf(),
            stamp,
            index,
            kind: TextKind::Jsonl,
        };
        rows.check()?;
        let budget = Budget::new(Duration::from_secs(10), u64::MAX);
        let layout = csv_layout(path, delimiter, &budget)?
            .ok()
            .filter(|layout| layout.data.is_some())
            .ok_or_else(|| FILE_CHANGED.to_string())?;
        rows.kind = TextKind::Csv {
            delimiter: layout.delimiter,
        };
        rows.index.start_at(layout.data.unwrap_or(0));
        Ok(rows)
    }

    /// A JSON Lines file.
    pub fn jsonl(path: &Path, stamp: Stamp, index: Arc<RowIndex>) -> Result<Self, String> {
        let rows = TextRows {
            path: path.to_path_buf(),
            stamp,
            index,
            kind: TextKind::Jsonl,
        };
        rows.check()?;
        rows.index.start_at(0);
        Ok(rows)
    }

    fn check(&self) -> Result<(), String> {
        still(&self.path, self.stamp)
    }

    fn each_record(
        &self,
        from: u64,
        budget: &Budget,
        mut each: impl FnMut(u64, TextRecord<'_>) -> ControlFlow<End>,
    ) -> Result<End, String> {
        let file = File::open(&self.path).map_err(|_| FILE_CHANGED.to_string())?;
        match self.kind {
            TextKind::Csv { delimiter } => {
                each_csv_record(file, delimiter, from, budget, |at, r| {
                    each(at, TextRecord::Csv(r))
                })
            }
            TextKind::Jsonl => {
                each_json_object(file, from, budget, |at, m| each(at, TextRecord::Json(m)))
            }
        }
    }
}

impl RowSource for TextRows {
    fn read_from(
        &mut self,
        from: usize,
        budget: Budget,
        sink: &mut dyn RecordSink,
    ) -> Result<End, String> {
        self.check()?;
        let (mut row, byte) = self.index.before(from);
        let mut columns = JsonColumns::of(&self.index.lock().names);
        let mut pace = Pace::new(budget.clone());
        let end = self.each_record(byte, &budget, |_, record| {
            // The keys of the rows passed over count too, as in the count.
            if let TextRecord::Json(map) = record {
                columns.learn(map);
            }
            let at = row;
            row += 1;
            if at < from {
                return ControlFlow::Continue(());
            }
            let cells = match record {
                TextRecord::Csv(r) => text_cells(r),
                TextRecord::Json(map) => columns.cells(map),
            };
            match deliver(&mut pace, sink, &cells) {
                Some(end) => ControlFlow::Break(end),
                None => ControlFlow::Continue(()),
            }
        })?;
        // Changed while it was read: what was read may not be its rows.
        self.check()?;
        Ok(end)
    }

    fn count(
        &mut self,
        budget: Budget,
        progress: &mut Progress<'_>,
    ) -> Result<Option<usize>, String> {
        self.check()?;
        // From the last mark: a count stopped before goes on from there.
        let (mut row, byte) = match self.index.resume() {
            Ok(from) => from,
            Err(rows) => return Ok(Some(rows)),
        };
        let mut columns = JsonColumns::of(&self.index.lock().names);
        let index = self.index.clone();
        let end = self.each_record(byte, &budget, |start, record| {
            if !index.note(row, start) {
                return ControlFlow::Break(End::Refused);
            }
            if let TextRecord::Json(map) = record
                && columns.learn(map)
            {
                index.lock().names = columns.names.clone();
                progress(row, Some(&columns.names));
            }
            row += 1;
            if row.is_multiple_of(4096) {
                progress(row, None);
            }
            ControlFlow::Continue(())
        })?;
        progress(row, None);
        self.check()?;
        self.index.counted(end, row)
    }
}

/// The names of a dBase file's first [`MAX_COLS`] fields.
fn dbf_names(reader: &DbfReader) -> Vec<String> {
    reader
        .fields()
        .iter()
        .take(MAX_COLS)
        .map(|f| f.name().to_string())
        .collect()
}

/// The flag of a record that was deleted: the reader passes over it.
const DBF_DELETED: u8 = 0x2A;

/// A dBase file read by its [`RowIndex`], whose marks are numbers of
/// records: the records have a fixed size, so the reader goes straight to
/// one, and the index is there for the deleted ones, which are not rows.
pub struct DbfRows {
    path: std::path::PathBuf,
    stamp: Stamp,
    index: Arc<RowIndex>,
}

impl DbfRows {
    pub fn open(path: &Path, stamp: Stamp, index: Arc<RowIndex>) -> Result<Self, String> {
        still(path, stamp)?;
        index.start_at(0);
        Ok(DbfRows {
            path: path.to_path_buf(),
            stamp,
            index,
        })
    }
}

/// Where record `record` starts, or `None` when a mark from the index points
/// past the records the header has (a hostile or changed file) or the sum
/// does not fit in a `u64`.
fn dbf_offset(first: u64, size: u64, records: u64, record: u64) -> Option<u64> {
    if record > records {
        return None;
    }
    record.checked_mul(size)?.checked_add(first)
}

/// Passes over the first `left` records it gets, then hands them on.
struct Skip<'a> {
    left: usize,
    sink: &'a mut dyn RecordSink,
}

impl RecordSink for Skip<'_> {
    fn sheets(&mut self, _: &[String], _: usize) {}
    fn columns(&mut self, _: &[String]) {}
    fn columns_cut(&mut self) {}

    fn record(&mut self, cells: &[Cell<'_>]) -> ControlFlow<()> {
        if self.left > 0 {
            self.left -= 1;
            return ControlFlow::Continue(());
        }
        self.sink.record(cells)
    }
}

impl RowSource for DbfRows {
    fn read_from(
        &mut self,
        from: usize,
        budget: Budget,
        sink: &mut dyn RecordSink,
    ) -> Result<End, String> {
        still(&self.path, self.stamp)?;
        let (row, record) = self.index.before(from);
        let (mut reader, edge) = open_dbf(&self.path, &budget)?;
        // `dbase` seeks to `first + record * size` unchecked: the mark must
        // fit the header, and the sum the platform's `usize`, before it goes.
        let header = reader.header();
        let record = dbf_offset(
            u64::from(header.offset_to_first_record),
            u64::from(header.size_of_record),
            u64::from(header.num_records),
            record,
        )
        .and_then(|at| usize::try_from(at).ok())
        .and_then(|_| usize::try_from(record).ok())
        .ok_or_else(|| FILE_CHANGED.to_string())?;
        reader
            .seek(record)
            .map_err(|e| format!("Error reading DBF record: {e}"))?;
        let names = dbf_names(&reader);
        let mut skip = Skip {
            left: from - row,
            sink,
        };
        let end = each_dbf_record(&mut reader, &edge, &budget, &names, &mut skip)?;
        still(&self.path, self.stamp)?;
        Ok(end)
    }

    fn count(
        &mut self,
        budget: Budget,
        progress: &mut Progress<'_>,
    ) -> Result<Option<usize>, String> {
        still(&self.path, self.stamp)?;
        let (mut row, mut record) = match self.index.resume() {
            Ok(from) => from,
            Err(rows) => return Ok(Some(rows)),
        };
        let (first, size, records) = {
            let (reader, _) = open_dbf(&self.path, &budget)?;
            let header = reader.header();
            (
                u64::from(header.offset_to_first_record),
                u64::from(header.size_of_record).max(1),
                u64::from(header.num_records),
            )
        };
        // Only the flag of each record is looked at, in one pass over them.
        let mut file = File::open(&self.path).map_err(|_| FILE_CHANGED.to_string())?;
        let at =
            dbf_offset(first, size, records, record).ok_or_else(|| FILE_CHANGED.to_string())?;
        file.seek(std::io::SeekFrom::Start(at))
            .map_err(|e| format!("Error reading DBF record: {e}"))?;
        let mut reader = BufReader::with_capacity(1 << 16, Stoppable::new(file, budget.clone()));
        let mut buf = vec![0; usize::try_from(size).unwrap_or(1)];
        let mut end = End::Complete;
        while record < records {
            match reader.read_exact(&mut buf) {
                Ok(()) => {}
                // A file shorter than its header says: its last whole record.
                Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => break,
                Err(_) if budget.over() => {
                    end = End::OutOfTime;
                    break;
                }
                Err(e) => return Err(format!("Error reading DBF record: {e}")),
            }
            if buf[0] != DBF_DELETED {
                if !self.index.note(row, record) {
                    end = End::Refused;
                    break;
                }
                row += 1;
                if row.is_multiple_of(4096) {
                    progress(row, None);
                }
            }
            record += 1;
        }
        progress(row, None);
        still(&self.path, self.stamp)?;
        self.index.counted(end, row)
    }
}

/// A value of a Parquet column. Types with no [`Cell`] of their own (dates,
/// decimals, lists...) come as Arrow writes them.
fn parquet_cell(col: &dyn Array, r: usize) -> Cell<'_> {
    if col.is_null(r) {
        return Cell::Null;
    }
    match col.data_type() {
        DataType::Boolean => Cell::Bool(col.as_boolean().value(r)),
        DataType::Int8 => Cell::Int(i64::from(col.as_primitive::<Int8Type>().value(r))),
        DataType::Int16 => Cell::Int(i64::from(col.as_primitive::<Int16Type>().value(r))),
        DataType::Int32 => Cell::Int(i64::from(col.as_primitive::<Int32Type>().value(r))),
        DataType::Int64 => Cell::Int(col.as_primitive::<Int64Type>().value(r)),
        DataType::UInt8 => Cell::Int(i64::from(col.as_primitive::<UInt8Type>().value(r))),
        DataType::UInt16 => Cell::Int(i64::from(col.as_primitive::<UInt16Type>().value(r))),
        DataType::UInt32 => Cell::Int(i64::from(col.as_primitive::<UInt32Type>().value(r))),
        DataType::UInt64 => {
            let value = col.as_primitive::<UInt64Type>().value(r);
            i64::try_from(value).map_or_else(|_| Cell::Text(value.to_string().into()), Cell::Int)
        }
        // Through text, so that 1.1 stays 1.1 and not 1.100000023841858.
        DataType::Float32 => {
            let value = col.as_primitive::<Float32Type>().value(r);
            Cell::Float(value.to_string().parse().unwrap_or(f64::from(value)))
        }
        DataType::Float64 => Cell::Float(col.as_primitive::<Float64Type>().value(r)),
        DataType::Utf8 => Cell::Text(col.as_string::<i32>().value(r).into()),
        DataType::LargeUtf8 => Cell::Text(col.as_string::<i64>().value(r).into()),
        DataType::Utf8View => Cell::Text(col.as_string_view().value(r).into()),
        DataType::Binary => Cell::Bytes(col.as_binary::<i32>().value(r)),
        DataType::LargeBinary => Cell::Bytes(col.as_binary::<i64>().value(r)),
        DataType::BinaryView => Cell::Bytes(col.as_binary_view().value(r)),
        _ => Cell::Text(
            arrow_cast::display::array_value_to_string(col, r)
                .unwrap_or_else(|_| "<err>".to_string())
                .into(),
        ),
    }
}

/// Whichever format the file's extension says; `sheet` is the position of a
/// spreadsheet's sheet, and `table` the name of a database's table.
pub fn read_table(
    path: &Path,
    sheet: usize,
    part: SqlitePart<'_>,
    budget: Budget,
    sink: &mut dyn RecordSink,
) -> Result<End, String> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "csv" | "tsv" | "tab" => read_csv(path, None, budget, sink),
        "jsonl" | "ndjson" => read_jsonl(path, budget, sink),
        "xlsx" | "ods" | "xls" | "xlsb" => read_spreadsheet(path, sheet, budget, sink),
        "dbf" => read_dbf(path, budget, sink),
        "sqlite" | "sqlite3" | "db" => {
            crate::viewer::table_worker::client::read_sqlite(path, part, &budget, sink)
        }
        "parquet" => crate::viewer::table_worker::client::read(
            path,
            crate::viewer::table_worker::protocol::Format::Parquet,
            &budget,
            sink,
        ),
        _ => Err("Not supported".to_string()),
    }
}

/// An Apache Parquet file (.parquet), read here. Columns past [`MAX_COLS`]
/// are never decoded from disk. The viewer reads it in a process apart
/// (`table_worker`), which calls [`read_parquet_file`]; this is for the tests
/// that compare the two.
#[cfg(test)]
pub fn read_parquet(path: &Path, budget: Budget, sink: &mut dyn RecordSink) -> Result<End, String> {
    read_parquet_within(path, MAX_PARQUET_PAGES, budget, sink)
}

/// The same, on a file already open: the process apart opens it before it
/// shuts itself in, and can open nothing after (`table_worker`).
pub fn read_parquet_file(
    file: File,
    budget: Budget,
    sink: &mut dyn RecordSink,
) -> Result<End, String> {
    read_parquet_file_within(file, MAX_PARQUET_PAGES, budget, sink)
}

#[cfg(test)]
fn read_parquet_within(
    path: &Path,
    pages: u64,
    budget: Budget,
    sink: &mut dyn RecordSink,
) -> Result<End, String> {
    let file = File::open(path).map_err(|e| format!("{PARQUET_NOT_OPENED}: {e}"))?;
    read_parquet_file_within(file, pages, budget, sink)
}

/// How the error of a Parquet file that could not be opened starts.
pub const PARQUET_NOT_OPENED: &str = "Failed to open Parquet file";

fn read_parquet_file_within(
    mut file: File,
    pages: u64,
    budget: Budget,
    sink: &mut dyn RecordSink,
) -> Result<End, String> {
    // Validate size and magic markers (PAR1 at start and end)
    let file_len = file.metadata().map_err(|e| e.to_string())?.len();
    if file_len < 12 {
        return Err("File too small to be a valid Parquet file (min 12 bytes)".to_string());
    }

    let mut magic = [0u8; 4];
    file.read_exact(&mut magic)
        .map_err(|e| format!("Failed to read Parquet magic header: {e}"))?;
    if &magic != b"PAR1" {
        return Err("Invalid Parquet file: missing PAR1 magic header".to_string());
    }

    // Validate footer PAR1 marker
    file.seek(std::io::SeekFrom::End(-4))
        .map_err(|e| format!("Seek to footer failed: {e}"))?;
    file.read_exact(&mut magic)
        .map_err(|e| format!("Failed to read Parquet magic footer: {e}"))?;
    if &magic != b"PAR1" {
        return Err("Invalid Parquet file: missing PAR1 magic footer".to_string());
    }

    // Rewind back to beginning for Parquet reader
    file.seek(std::io::SeekFrom::Start(0))
        .map_err(|e| format!("Seek failed: {e}"))?;

    let metadata = ArrowReaderMetadata::load(&file, ArrowReaderOptions::new())
        .map_err(|e| format!("Failed to parse Parquet metadata: {e}"))?;

    let schema = metadata.schema().clone();
    let total = schema.fields().len();
    if total == 0 {
        return Ok(End::Complete);
    }
    let cols = total.min(MAX_COLS);
    let names: Vec<String> = schema.fields()[..cols]
        .iter()
        .map(|f| f.name().to_string())
        .collect();
    sink.sheets(&["Parquet".to_string()], 0);
    if total > MAX_COLS {
        sink.columns_cut();
    }
    sink.columns(&names);
    sink.structure(parquet_structure(&metadata, cols));

    let mask = ProjectionMask::roots(metadata.parquet_schema(), 0..cols);
    let mut pace = Pace::new(budget.clone());
    // One row group at a time: the grid stops early, and pays only for what it reads.
    for group in 0..metadata.metadata().num_row_groups() {
        // An empty group has nothing else that looks at the clock.
        if budget.over() {
            return Ok(End::OutOfTime);
        }
        let handle = file
            .try_clone()
            .map_err(|e| format!("Failed to open Parquet file: {e}"))?;
        let guarded = match parquet_pages::GuardedFile::new(
            handle,
            metadata.metadata().row_group(group),
            |leaf| mask.leaf_included(leaf),
            pages,
            budget.clone(),
        ) {
            Ok(guarded) => guarded,
            Err(_) if budget.over() => return Ok(End::OutOfTime),
            Err(e) => return Err(format!("Refused Parquet file: {e}")),
        };
        let batch_size = parquet_batch(guarded.dictionaries(), pages);
        let reader = ParquetRecordBatchReaderBuilder::new_with_metadata(guarded, metadata.clone())
            .with_projection(mask.clone())
            .with_row_groups(vec![group])
            .with_batch_size(batch_size)
            .build()
            .map_err(|e| format!("Failed to create Parquet batch reader: {e}"))?;

        for batch in reader {
            let batch = match batch {
                Ok(batch) => batch,
                Err(_) if budget.over() => return Ok(End::OutOfTime),
                Err(e) => return Err(format!("Refused Parquet file: {e}")),
            };
            let columns = batch.columns();
            for r in 0..batch.num_rows() {
                let cells: Vec<Cell<'_>> = columns
                    .iter()
                    .take(cols)
                    .map(|col| parquet_cell(col.as_ref(), r))
                    .collect();
                if let Some(end) = deliver(&mut pace, sink, &cells) {
                    return Ok(end);
                }
            }
        }
    }
    Ok(End::Complete)
}

/// What a Parquet file declares: the Arrow type of each column, and the rows.
fn parquet_structure(metadata: &ArrowReaderMetadata, cols: usize) -> Structure {
    let columns = metadata.schema().fields()[..cols]
        .iter()
        .map(|f| {
            vec![
                f.name().to_string(),
                f.data_type().to_string(),
                if f.is_nullable() { "yes" } else { "no" }.to_string(),
            ]
        })
        .collect();
    let file = metadata.metadata().file_metadata();
    // A hostile footer can say anything, even a negative count.
    let rows =
        usize::try_from(file.num_rows()).map_or_else(|_| file.num_rows().to_string(), thousands);
    let mut about = vec![
        format!("Rows: {rows}"),
        format!(
            "Row groups: {}",
            thousands(metadata.metadata().num_row_groups())
        ),
    ];
    if let Some(by) = file.created_by() {
        about.push(format!("Written by: {by}"));
    }
    Structure {
        titles: ["Column", "Type", "Nulls"].map(String::from).to_vec(),
        columns,
        about,
    }
}

/// Rows per batch. A value of a dictionary is copied into each row that uses it, so
/// a huge dictionary means few rows at a time.
fn parquet_batch(dictionaries: u64, limit: u64) -> usize {
    let rows = limit.checked_div(dictionaries).unwrap_or(1024);
    rows.clamp(1, 1024) as usize
}

/// Hand-made spreadsheets, for what no writer of them would produce.
#[cfg(test)]
pub mod test_book {
    use std::io::Write;
    use std::path::Path;

    const SHEET: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    const PKG: &str = "http://schemas.openxmlformats.org/package/2006";
    const MAIN: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml";

    /// `.xlsx` with one sheet; `body` has its rows, and `<dimension>` if any.
    pub fn write(path: &Path, body: &str) {
        write_parts(path, body, None);
    }

    /// The same, with one shared string.
    pub fn write_with_strings(path: &Path, body: &str, string: &str) {
        write_parts(path, body, Some(string));
    }

    fn write_parts(path: &Path, body: &str, string: Option<&str>) {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        let mut add = |name: &str, content: String| {
            zip.start_file(name, options).unwrap();
            zip.write_all(content.as_bytes()).unwrap();
        };
        add(
            "[Content_Types].xml",
            format!(
                r#"<Types xmlns="{PKG}/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/xl/workbook.xml" ContentType="{MAIN}.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="{MAIN}.worksheet+xml"/></Types>"#
            ),
        );
        add(
            "_rels/.rels",
            format!(
                r#"<Relationships xmlns="{PKG}/relationships"><Relationship Id="rId1" Type="{REL}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#
            ),
        );
        add(
            "xl/workbook.xml",
            format!(
                r#"<workbook xmlns="{SHEET}" xmlns:r="{REL}"><sheets><sheet name="s" sheetId="1" r:id="rId1"/></sheets></workbook>"#
            ),
        );
        add(
            "xl/_rels/workbook.xml.rels",
            format!(
                r#"<Relationships xmlns="{PKG}/relationships"><Relationship Id="rId1" Type="{REL}/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#
            ),
        );
        if let Some(string) = string {
            add(
                "xl/sharedStrings.xml",
                format!(r#"<sst xmlns="{SHEET}"><si><t>{string}</t></si></sst>"#),
            );
        }
        let (dimension, rows) = match body.strip_prefix("<dimension") {
            Some(rest) => {
                let end = rest.find("/>").unwrap() + 2;
                (format!("<dimension{}", &rest[..end]), &rest[end..])
            }
            None => (String::new(), body),
        };
        add(
            "xl/worksheets/sheet1.xml",
            format!(
                r#"<worksheet xmlns="{SHEET}">{dimension}<sheetData>{rows}</sheetData></worksheet>"#
            ),
        );
        drop(add);
        zip.finish().unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use parquet::file::properties::WriterProperties;
    use std::io::Write;
    use tempfile::NamedTempFile;

    /// A value with nothing borrowed, to compare with.
    #[derive(Debug, Clone, PartialEq)]
    enum Owned {
        Null,
        Bool(bool),
        Int(i64),
        Float(f64),
        Text(String),
        Bytes(Vec<u8>),
    }

    fn text(s: &str) -> Owned {
        Owned::Text(s.to_string())
    }

    /// Keeps everything it receives, up to `stop` records.
    #[derive(Default)]
    struct Collect {
        columns: Vec<String>,
        rows: Vec<Vec<Owned>>,
        stop: Option<usize>,
        cut: bool,
    }

    impl RecordSink for Collect {
        fn sheets(&mut self, _: &[String], _: usize) {}
        fn columns(&mut self, names: &[String]) {
            self.columns = names.to_vec();
        }
        fn columns_cut(&mut self) {
            self.cut = true;
        }
        fn record(&mut self, cells: &[Cell<'_>]) -> ControlFlow<()> {
            if self.stop == Some(self.rows.len()) {
                return ControlFlow::Break(());
            }
            self.rows.push(
                cells
                    .iter()
                    .map(|c| match c {
                        Cell::Null => Owned::Null,
                        Cell::Bool(b) => Owned::Bool(*b),
                        Cell::Int(i) => Owned::Int(*i),
                        Cell::Float(f) => Owned::Float(*f),
                        Cell::Text(s) => Owned::Text(s.to_string()),
                        Cell::Bytes(b) => Owned::Bytes(b.to_vec()),
                    })
                    .collect(),
            );
            ControlFlow::Continue(())
        }
    }

    fn file_with(text: &str) -> NamedTempFile {
        let mut file = NamedTempFile::new().unwrap();
        file.write_all(text.as_bytes()).unwrap();
        file
    }

    fn expired() -> Budget {
        Budget {
            deadline: Some(Instant::now()),
            cancel: None,
            memory: None,
            unpacked: u64::MAX,
        }
    }

    #[test]
    fn values_come_as_they_are() {
        let long = "x".repeat(10_000);
        let file = file_with(&format!(
            "name,code\n\"a\u{1b}[31m\u{202E}b\",007\n{long},1\n"
        ));
        let mut sink = Collect::default();
        let end = read_csv(file.path(), None, Budget::unlimited(), &mut sink).unwrap();
        assert_eq!(end, End::Complete);
        assert_eq!(sink.columns, ["name", "code"]);
        assert_eq!(sink.rows[0], [text("a\u{1b}[31m\u{202E}b"), text("007")]);
        assert_eq!(sink.rows[1], [text(&long), text("1")]);
    }

    #[test]
    fn the_stream_has_no_row_limit() {
        let mut body = String::from("a,b\n");
        for i in 0..60_000 {
            body.push_str(&format!("{i},x\n"));
        }
        let file = file_with(&body);
        let mut sink = Collect::default();
        let end = read_csv(file.path(), None, Budget::unlimited(), &mut sink).unwrap();
        assert_eq!(end, End::Complete);
        assert_eq!(sink.rows.len(), 60_000);
        assert_eq!(sink.rows[59_999][0], text("59999"));
    }

    #[test]
    fn the_sink_can_stop_the_stream() {
        let file = file_with("a\nb\nc\nd\n");
        let mut sink = Collect {
            stop: Some(1),
            ..Default::default()
        };
        let end = read_csv(file.path(), Some(b','), Budget::unlimited(), &mut sink).unwrap();
        assert_eq!(end, End::Refused);
        assert_eq!(sink.rows.len(), 1);
    }

    #[test]
    fn a_stream_stops_when_the_time_is_up() {
        let mut body = String::from("a\n");
        for i in 0..2_000 {
            body.push_str(&format!("{i}x\n"));
        }
        let file = file_with(&body);
        let mut sink = Collect::default();
        let end = read_csv(file.path(), None, expired(), &mut sink).unwrap();
        assert_eq!(end, End::OutOfTime);
        assert!(sink.rows.len() < 2_000);
    }

    #[test]
    fn json_lines_keep_their_types_and_find_columns_as_they_go() {
        let file = file_with(concat!(
            r#"{"id": 1, "ok": true, "pi": 3.5, "s": "007"}"#,
            "\n\nnot json\n",
            r#"{"id": 18446744073709551615, "list": [1, 2], "s": null}"#,
            "\n"
        ));
        let mut sink = Collect::default();
        read_jsonl(file.path(), Budget::unlimited(), &mut sink).unwrap();
        assert_eq!(sink.columns, ["id", "ok", "pi", "s", "list"]);
        assert_eq!(
            sink.rows[0],
            [
                Owned::Int(1),
                Owned::Bool(true),
                Owned::Float(3.5),
                text("007")
            ]
        );
        assert_eq!(
            sink.rows[1],
            [
                text("18446744073709551615"),
                Owned::Null,
                Owned::Null,
                Owned::Null,
                text("[1,2]")
            ]
        );
    }

    #[test]
    fn dbase_values_have_types() {
        use dbase::{Date, FieldValue as F};
        assert_eq!(
            dbase_cell(&F::Character(Some("Test  ".to_string()))),
            Cell::Text("Test".into())
        );
        assert_eq!(dbase_cell(&F::Numeric(Some(123.45))), Cell::Float(123.45));
        assert_eq!(dbase_cell(&F::Logical(Some(true))), Cell::Bool(true));
        assert_eq!(dbase_cell(&F::Logical(None)), Cell::Null);
        assert_eq!(dbase_cell(&F::Float(Some(1.1))), Cell::Float(1.1));
        assert_eq!(
            dbase_cell(&F::Date(Date::new(30, 10, 2026).ok())),
            Cell::Text("2026-10-30".into())
        );
        assert_eq!(dbase_cell(&F::Currency(42.5)), Cell::Text("42.50".into()));
        let memo = "m".repeat(5_000);
        assert_eq!(
            dbase_cell(&F::Memo(memo.clone())),
            Cell::Text(memo.as_str().into()),
            "not cut"
        );
    }

    fn database(sql: &str) -> NamedTempFile {
        let file = NamedTempFile::new().unwrap();
        rusqlite::Connection::open(file.path())
            .unwrap()
            .execute_batch(sql)
            .unwrap();
        file
    }

    #[test]
    fn sqlite_gives_its_types_and_whole_values() {
        let long = "y".repeat(20_000);
        let file = database(&format!(
            "CREATE TABLE t (a, b, c, d, e);
             INSERT INTO t VALUES (1, 2.5, '{long}', x'00FF', NULL);"
        ));
        let mut sink = Collect::default();
        read_sqlite(
            file.path(),
            SqlitePart::First,
            Budget::unlimited(),
            &mut sink,
        )
        .unwrap();
        assert_eq!(sink.columns, ["a", "b", "c", "d", "e"]);
        assert_eq!(
            sink.rows[0],
            [
                Owned::Int(1),
                Owned::Float(2.5),
                text(&long),
                Owned::Bytes(vec![0, 255]),
                Owned::Null
            ]
        );
    }

    #[test]
    fn a_table_name_is_only_a_name_never_sql() {
        let file = database(
            r#"CREATE TABLE "SELECT 1 AS hacked" (real_column);
               INSERT INTO "SELECT 1 AS hacked" VALUES ('from the table');"#,
        );
        let mut sink = Collect::default();
        read_sqlite(
            file.path(),
            SqlitePart::Table("SELECT 1 AS hacked"),
            Budget::unlimited(),
            &mut sink,
        )
        .unwrap();
        assert_eq!(sink.columns, ["real_column"]);
    }

    #[test]
    fn only_one_query_that_reads_can_run() {
        let file = database("CREATE TABLE t (a); INSERT INTO t VALUES (1);");
        let run = |query: &str| {
            read_sqlite(
                file.path(),
                SqlitePart::Query(query),
                Budget::unlimited(),
                &mut Collect::default(),
            )
        };
        assert!(run("SELECT a FROM t;").is_ok());
        assert!(run("WITH c AS (SELECT a FROM t) SELECT * FROM c").is_ok());
        for query in [
            "DELETE FROM t",
            "WITH c AS (SELECT 1) DELETE FROM t",
            "SELECT 1; DELETE FROM t",
            "SELECT 1; SELECT 2",
            "DROP TABLE t",
            "PRAGMA writable_schema = ON",
            "ATTACH DATABASE 'other.db' AS other",
            "/* hidden */ ATTACH DATABASE 'other.db' AS other",
            "SELECT 1; ATTACH DATABASE 'other.db' AS other",
            "SELECT nothing FROM nowhere",
            "   ",
        ] {
            assert!(run(query).is_err(), "{query}");
        }
        let db = rusqlite::Connection::open(file.path()).unwrap();
        let rows: i64 = db
            .query_row("SELECT count(*) FROM t", [], |r| r.get(0))
            .unwrap();
        assert_eq!(rows, 1);
    }

    #[cfg(unix)]
    #[test]
    fn the_name_of_a_database_is_a_uri_that_means_only_its_path() {
        assert_eq!(sqlite_uri("/a/b.db"), "file:///a/b.db?immutable=1");
        assert_eq!(sqlite_uri("b.db"), "file:b.db?immutable=1");
        // What would end the path, start a parameter or be decoded.
        assert_eq!(
            sqlite_uri("/a b/c?mode=rwc#d%41&é.db"),
            "file:///a%20b/c%3Fmode%3Drwc%23d%2541%26%C3%A9.db?immutable=1"
        );
        // Two slashes at the start are not a host.
        assert_eq!(sqlite_uri("//host/b.db"), "file:////host/b.db?immutable=1");
    }

    #[test]
    fn sqlite_compiles_nothing_but_reading() {
        let file = database(
            "CREATE TABLE t (a, b); INSERT INTO t VALUES (1, 'x');
             CREATE VIEW loads AS SELECT load_extension('evil') AS a FROM t;
             CREATE VIEW plain AS SELECT upper(b) AS b FROM t WHERE a LIKE '1%';",
        );
        let conn = open_sqlite(file.path()).unwrap();
        // Reading, the functions of SQLite, and the schema as tables.
        for sql in [
            "SELECT a, b FROM t",
            "SELECT * FROM plain",
            "SELECT count(*), max(a) FROM t",
            "WITH RECURSIVE c(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM c LIMIT 3) SELECT * FROM c",
            "SELECT name FROM sqlite_master",
            "SELECT name FROM pragma_table_info('t')",
            "SELECT name FROM pragma_index_list('t')",
        ] {
            assert!(conn.prepare(sql).is_ok(), "{sql}");
        }
        // Everything else is refused, whether typed or written in the file
        // as a view.
        for sql in [
            "SELECT * FROM loads",
            "SELECT load_extension('evil')",
            "ATTACH DATABASE 'other.db' AS other",
            "ATTACH DATABASE ':memory:' AS other",
            "PRAGMA writable_schema = ON",
            "PRAGMA query_only = OFF",
            "PRAGMA trusted_schema = ON",
            "PRAGMA journal_mode = DELETE",
            "SELECT * FROM pragma_compile_options",
            "INSERT INTO t VALUES (2, 'y')",
            "UPDATE t SET a = 2",
            "DELETE FROM t",
            "DROP TABLE t",
            "CREATE TABLE u (a)",
            "CREATE TEMP TABLE u (a)",
            "CREATE VIRTUAL TABLE v USING fts5(a)",
            "BEGIN",
            "VACUUM",
            "ANALYZE",
        ] {
            // A PRAGMA read as a table is compiled by SQLite only when the
            // query runs: refused then.
            let refused = match conn.prepare(sql) {
                Err(_) => true,
                Ok(mut stmt) => stmt
                    .query([])
                    .and_then(|mut rows| rows.next().map(|_| ()))
                    .is_err(),
            };
            assert!(refused, "{sql}");
        }
        // The structure of a table is still read, through the PRAGMAs let through.
        let structure = sqlite_structure(&conn, "t", false).unwrap();
        assert_eq!(structure.columns.len(), 2);
    }

    #[test]
    fn sqlite_refuses_what_is_over_its_lowered_ceilings() {
        use rusqlite::limits::Limit;
        let file = database("CREATE TABLE t (a); INSERT INTO t VALUES ('x');");
        let conn = open_sqlite(file.path()).unwrap();
        assert_eq!(conn.limit(Limit::SQLITE_LIMIT_ATTACHED).unwrap(), 0);
        assert_eq!(
            conn.limit(Limit::SQLITE_LIMIT_SQL_LENGTH).unwrap(),
            SQLITE_SQL_BYTES
        );
        assert_eq!(
            conn.limit(Limit::SQLITE_LIMIT_LENGTH).unwrap(),
            SQLITE_VALUE_BYTES
        );
        let run = |sql: &str| conn.query_row(sql, [], |row| row.get::<_, i64>(0));

        // A pattern of LIKE: the longest allowed, and one byte more.
        let like = |n: usize| format!("SELECT a LIKE '{}' FROM t", "%".repeat(n));
        assert!(run(&like(SQLITE_PATTERN_BYTES as usize)).is_ok());
        assert!(run(&like(SQLITE_PATTERN_BYTES as usize + 1)).is_err());

        // An expression nested as deep as allowed, and far deeper.
        let sum = |n: usize| format!("SELECT {}1 FROM t", "1 + ".repeat(n));
        assert!(run(&sum(SQLITE_EXPR_DEPTH as usize / 2)).is_ok());
        assert!(run(&sum(SQLITE_EXPR_DEPTH as usize * 2)).is_err());

        // A query longer than the longest SQL.
        let long = format!("SELECT 1 /* {} */", "x".repeat(SQLITE_SQL_BYTES as usize));
        assert!(run(&long).is_err());

        // A value larger than the largest: built by the query itself.
        let big = format!("SELECT length(zeroblob({}))", SQLITE_VALUE_BYTES as i64 + 1);
        assert!(run(&big).is_err());
        assert_eq!(run("SELECT length(zeroblob(1000))").unwrap(), 1000);
    }

    #[test]
    fn a_query_that_never_gives_a_row_is_stopped() {
        let file = database("CREATE TABLE t (a);");
        let query = "SELECT x FROM (WITH RECURSIVE c(x) AS \
                     (SELECT 1 UNION ALL SELECT x + 1 FROM c) SELECT x FROM c) WHERE x < 0";
        let budget = Budget::new(Duration::from_millis(100), u64::MAX);
        let mut sink = Collect::default();
        let end = read_sqlite(file.path(), SqlitePart::Query(query), budget, &mut sink).unwrap();
        assert_eq!(end, End::OutOfTime);
        assert!(sink.rows.is_empty());
    }

    #[test]
    fn a_budget_made_later_keeps_who_stops_it() {
        let stop = Arc::new(AtomicBool::new(false));
        let budget = Budget::new(Duration::ZERO, 7).stopped_by(stop.clone());
        assert!(budget.over());
        let later = budget.later(Duration::from_secs(60));
        assert!(!later.over());
        assert!(later.time_left().unwrap() > Duration::from_secs(50));
        assert_eq!(later.unpacked(), 7);
        stop.store(true, Ordering::Relaxed);
        assert!(later.over() && later.cancelled());
        // With no deadline there is none to move.
        assert_eq!(
            Budget::unlimited()
                .later(Duration::from_secs(1))
                .time_left(),
            None
        );
    }

    #[test]
    fn a_spreadsheet_over_the_limit_is_not_read() {
        let file = NamedTempFile::new().unwrap();
        {
            let mut zip = zip::ZipWriter::new(file.reopen().unwrap());
            zip.start_file("xl/big.xml", zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(&vec![b' '; 3 << 20]).unwrap();
            zip.finish().unwrap();
        }
        let error = check_unpacked(&File::open(file.path()).unwrap(), 1 << 20).unwrap_err();
        assert_eq!(
            error,
            "spreadsheet needs 3 MiB to read, over the limit of 1 MiB"
        );
        assert!(check_unpacked(&File::open(file.path()).unwrap(), 4 << 20).is_ok());
    }

    #[test]
    fn parquet_gives_its_types() {
        use arrow_array::{BooleanArray, Float32Array, Int64Array, RecordBatch, StringArray};
        use arrow_schema::{Field, Schema};
        use parquet::arrow::arrow_writer::ArrowWriter;
        use std::sync::Arc;

        let schema = Arc::new(Schema::new(vec![
            Field::new("i", DataType::Int64, false),
            Field::new("f", DataType::Float32, false),
            Field::new("b", DataType::Boolean, false),
            Field::new("s", DataType::Utf8, true),
        ]));
        let batch = RecordBatch::try_new(
            schema.clone(),
            vec![
                Arc::new(Int64Array::from(vec![7])),
                Arc::new(Float32Array::from(vec![1.1])),
                Arc::new(BooleanArray::from(vec![true])),
                Arc::new(StringArray::from(vec![None::<&str>])),
            ],
        )
        .unwrap();
        let file = NamedTempFile::new().unwrap();
        {
            let mut writer = ArrowWriter::try_new(file.reopen().unwrap(), schema, None).unwrap();
            writer.write(&batch).unwrap();
            writer.close().unwrap();
        }
        let mut sink = Collect::default();
        read_parquet(file.path(), Budget::unlimited(), &mut sink).unwrap();
        assert_eq!(
            sink.rows[0],
            [
                Owned::Int(7),
                Owned::Float(1.1),
                Owned::Bool(true),
                Owned::Null
            ]
        );
        assert_eq!(parquet_by_the_process(file.path()).rows, sink.rows);
    }

    /// The same file read by the process apart, shut in where it can be: what
    /// the viewer does. It must give what the reader here gives.
    fn parquet_by_the_process(path: &Path) -> Collect {
        use crate::viewer::table_worker::{client, protocol::Format};
        let mut sink = Collect::default();
        let end = client::read(path, Format::Parquet, &Budget::unlimited(), &mut sink);
        assert_eq!(end, Ok(End::Complete));
        sink
    }

    fn collect_sheet(body: &str) -> (Collect, Result<End, String>) {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("book.xlsx");
        test_book::write(&path, body);
        let mut sink = Collect::default();
        let end = read_spreadsheet(&path, 0, Budget::unlimited(), &mut sink);
        (sink, end)
    }

    #[test]
    fn cells_far_apart_cost_no_grid() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("far.xlsx");
        // With a grid of the sheet's size, this asks for 550 GiB, and that aborts.
        test_book::write(
            &path,
            r#"<row r="1"><c r="A1"><v>1</v></c></row><row r="1048576"><c r="XFD1048576"><v>2</v></c></row>"#,
        );
        assert!(std::fs::metadata(&path).unwrap().len() < 4096);
        let mut sink = Collect {
            stop: Some(5),
            ..Default::default()
        };
        let end = read_spreadsheet(&path, 0, Budget::unlimited(), &mut sink).unwrap();
        assert_eq!(end, End::Refused);
        assert_eq!(sink.rows[0], [Owned::Float(1.0)]);
        assert_eq!(sink.rows[1], [] as [Owned; 0]);
    }

    #[test]
    fn a_sheet_has_its_real_letters_and_empty_rows() {
        let (sink, end) = collect_sheet(
            r#"<dimension ref="C2:D5"/><row r="2"><c r="C2"><v>1</v></c></row><row r="4"><c r="D4" t="inlineStr"><is><t>x</t></is></c></row>"#,
        );
        assert_eq!(end, Ok(End::Complete));
        assert_eq!(sink.columns, ["A", "B", "C", "D"]);
        assert_eq!(sink.rows.len(), 3);
        assert_eq!(sink.rows[0], [Owned::Null, Owned::Null, Owned::Float(1.0)]);
        assert_eq!(sink.rows[1], [] as [Owned; 0]);
        assert_eq!(
            sink.rows[2],
            [Owned::Null, Owned::Null, Owned::Null, text("x")]
        );
    }

    #[test]
    fn a_wrong_dimension_hides_no_data() {
        let (sink, _) = collect_sheet(
            r#"<dimension ref="B2:D5"/><row r="2"><c r="A2"><v>1</v></c><c r="B2"><v>2</v></c></row>"#,
        );
        assert_eq!(sink.rows[0], [Owned::Float(1.0), Owned::Float(2.0)]);
    }

    #[test]
    fn rows_that_go_back_give_no_more_empty_rows() {
        let far = r#"<row r="1"><c r="A1"><v>1</v></c></row><row r="1048576"><c r="A1048576"><v>2</v></c></row>"#;
        let (sink, end) = collect_sheet(&far.repeat(3));
        assert_eq!(end, Ok(End::Complete));
        assert_eq!(sink.rows.len(), 1 << 20, "the format's rows, at most");
    }

    #[test]
    fn a_sheet_with_no_dimension_finds_its_columns_as_it_goes() {
        let (sink, _) = collect_sheet(
            r#"<row r="1"><c r="A1"><v>1</v></c></row><row r="2"><c r="B2"><v>2</v></c></row>"#,
        );
        assert_eq!(sink.columns, ["A", "B"]);
        assert_eq!(sink.rows[1], [Owned::Null, Owned::Float(2.0)]);
    }

    #[test]
    fn a_sheet_that_lies_about_its_cells_gets_nowhere() {
        // Past the format's rows, past the columns kept.
        let (sink, end) = collect_sheet(
            r#"<dimension ref="B1:B1"/><row r="1"><c r="B1"><v>2</v></c><c r="ZZ1"><v>3</v></c></row><row r="2000000"><c r="B2000000"><v>4</v></c></row>"#,
        );
        // Since calamine 0.39 the row past the format is refused by the
        // library ("row number overflow"); before, the reader stopped there.
        // Either way, nothing past the columns kept or the format's rows.
        match end {
            Ok(End::Complete) => assert!(sink.cut),
            Err(e) => assert!(e.contains("row number overflow"), "{e}"),
            other => panic!("{other:?}"),
        }
        assert!(sink.rows.len() <= 1, "{:?}", sink.rows);
        assert!(sink.rows.iter().all(|r| r.len() <= 2), "{:?}", sink.rows);
    }

    #[test]
    fn a_shared_string_is_borrowed_not_copied() {
        let shared = DataRef::SharedString("long");
        assert!(matches!(
            streamed_cell(&shared),
            Cell::Text(Cow::Borrowed("long"))
        ));
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("s.xlsx");
        test_book::write_with_strings(
            &path,
            r#"<row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>0</v></c></row>"#,
            "same",
        );
        let mut sink = Collect::default();
        read_spreadsheet(&path, 0, Budget::unlimited(), &mut sink).unwrap();
        assert_eq!(sink.rows[0], [text("same"), text("same")]);
    }

    #[test]
    fn a_zip_that_lies_about_its_sizes_is_refused() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("liar.xlsx");
        let body: String = (1..5_000)
            .map(|i| format!(r#"<row r="{i}"><c r="A{i}"><v>{i}</v></c></row>"#))
            .collect();
        test_book::write(&path, &body);
        // The central directory says the sheet is only 10 bytes, which is what
        // the check of the size goes by.
        let mut bytes = std::fs::read(&path).unwrap();
        let name = b"xl/worksheets/sheet1.xml";
        let central = bytes
            .windows(46 + name.len())
            .position(|w| w.starts_with(&[0x50, 0x4b, 1, 2]) && w.ends_with(name))
            .unwrap();
        bytes[central + 24..central + 28].copy_from_slice(&10u32.to_le_bytes());
        std::fs::write(&path, bytes).unwrap();

        assert!(check_unpacked(&File::open(&path).unwrap(), 1 << 20).is_ok());
        let mut sink = Collect::default();
        let error = read_spreadsheet(&path, 0, Budget::unlimited(), &mut sink).unwrap_err();
        // Our check of the read size, or (zip 9.9 on) the zip reader itself.
        assert!(
            error.contains("declared") || error.contains("size mismatch"),
            "{error}"
        );
        assert!(sink.rows.is_empty());
    }

    #[test]
    fn a_spreadsheet_stops_when_the_time_is_up_even_while_opening() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("book.xlsx");
        test_book::write(&path, r#"<row r="1"><c r="A1"><v>1</v></c></row>"#);
        let mut sink = Collect::default();
        let end = read_spreadsheet(&path, 0, expired(), &mut sink).unwrap();
        assert_eq!(end, End::OutOfTime);
        assert!(sink.rows.is_empty());
    }

    #[test]
    fn a_stopped_spreadsheet_says_so_midway() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("book.xlsx");
        let body: String = (1..2_000)
            .map(|i| format!(r#"<row r="{i}"><c r="A{i}"><v>{i}</v></c></row>"#))
            .collect();
        test_book::write(&path, &body);

        /// Asks to stop at the first record.
        struct Stopper(Arc<AtomicBool>, usize);
        impl RecordSink for Stopper {
            fn sheets(&mut self, _: &[String], _: usize) {}
            fn columns(&mut self, _: &[String]) {}
            fn columns_cut(&mut self) {}
            fn record(&mut self, _: &[Cell<'_>]) -> ControlFlow<()> {
                self.0.store(true, Ordering::Relaxed);
                self.1 += 1;
                ControlFlow::Continue(())
            }
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let mut sink = Stopper(cancel.clone(), 0);
        let budget = Budget::cancellable(u64::MAX, cancel);
        // The reader itself: through the process a frame comes whole.
        let end = read_spreadsheet_here(&path, Book::Xlsx, 0, budget, &mut sink).unwrap();
        assert_eq!(end, End::OutOfTime);
        assert!((1..1_999).contains(&sink.1), "{}", sink.1);
    }

    #[test]
    fn an_empty_sheet_is_no_error() {
        let (sink, end) = collect_sheet("");
        assert_eq!(end, Ok(End::Complete));
        assert!(sink.rows.is_empty());
    }

    #[test]
    fn a_file_with_no_known_extension_is_not_a_spreadsheet() {
        let file = file_with("x");
        let error = read_spreadsheet(file.path(), 0, Budget::unlimited(), &mut Collect::default())
            .unwrap_err();
        assert!(error.contains("not a known format"), "{error}");
    }

    fn parquet_file(properties: WriterProperties, batches: usize) -> NamedTempFile {
        use arrow_array::{Int64Array, RecordBatch, StringArray};
        use arrow_schema::{Field, Schema};
        use parquet::arrow::arrow_writer::ArrowWriter;

        let schema = Arc::new(Schema::new(vec![
            Field::new("i", DataType::Int64, true),
            Field::new("s", DataType::Utf8, true),
        ]));
        let file = NamedTempFile::new().unwrap();
        let mut writer =
            ArrowWriter::try_new(file.reopen().unwrap(), schema.clone(), Some(properties)).unwrap();
        for _ in 0..batches {
            let ints: Vec<Option<i64>> = (0..5_000).map(|i| (i % 7 != 0).then_some(i)).collect();
            let strings: Vec<String> = (0..5_000).map(|i| format!("value {}", i % 50)).collect();
            let batch = RecordBatch::try_new(
                schema.clone(),
                vec![
                    Arc::new(Int64Array::from(ints)),
                    Arc::new(StringArray::from(strings)),
                ],
            )
            .unwrap();
            writer.write(&batch).unwrap();
            writer.flush().unwrap();
        }
        writer.close().unwrap();
        file
    }

    fn dictionaries_of(file: File) -> u64 {
        let metadata = ArrowReaderMetadata::load(&file, ArrowReaderOptions::new()).unwrap();
        let group = metadata.metadata().row_group(0);
        let budget = Budget::unlimited();
        parquet_pages::GuardedFile::new(file, group, |_| true, 1 << 30, budget)
            .unwrap()
            .dictionaries()
    }

    #[test]
    fn every_parquet_codec_and_page_kind_passes_the_check_and_reads() {
        use parquet::basic::{Compression, GzipLevel};
        use parquet::file::properties::WriterVersion;
        for compression in [
            Compression::UNCOMPRESSED,
            Compression::SNAPPY,
            Compression::GZIP(GzipLevel::default()),
            Compression::ZSTD(Default::default()),
        ] {
            for version in [WriterVersion::PARQUET_1_0, WriterVersion::PARQUET_2_0] {
                for dictionary in [true, false] {
                    let properties = WriterProperties::builder()
                        .set_compression(compression)
                        .set_writer_version(version)
                        .set_dictionary_enabled(dictionary)
                        .build();
                    let file = parquet_file(properties, 2);
                    let dictionaries = dictionaries_of(file.reopen().unwrap());
                    assert_eq!(dictionaries > 0, dictionary, "{compression:?} {version:?}");
                    let mut sink = Collect::default();
                    let end = read_parquet(file.path(), Budget::unlimited(), &mut sink).unwrap();
                    assert_eq!(end, End::Complete);
                    assert_eq!(sink.rows.len(), 10_000, "both row groups");
                    assert_eq!(sink.rows[8][0], Owned::Int(8));
                    let there = parquet_by_the_process(file.path());
                    assert!(there.rows == sink.rows, "{compression:?} {version:?}");
                }
            }
        }
    }

    #[test]
    fn parquet_pages_over_the_limit_are_refused() {
        let file = parquet_file(WriterProperties::builder().build(), 1);
        let mut sink = Collect::default();
        let error =
            read_parquet_within(file.path(), 100, Budget::unlimited(), &mut sink).unwrap_err();
        assert!(error.contains("over the limit"), "{error}");
    }

    #[test]
    fn a_gzip_page_that_gives_more_than_it_declares_is_refused() {
        use parquet::basic::{Compression, GzipLevel};
        let properties = WriterProperties::builder()
            .set_compression(Compression::GZIP(GzipLevel::default()))
            .set_dictionary_enabled(false)
            .build();
        let file = parquet_file(properties, 1);
        let handle = file.reopen().unwrap();

        // The first page: its type, then its size, which is cut down to almost
        // nothing while taking up the same bytes.
        let metadata = ArrowReaderMetadata::load(&handle, ArrowReaderOptions::new()).unwrap();
        let start = metadata
            .metadata()
            .row_group(0)
            .column(0)
            .data_page_offset() as usize;
        let mut bytes = std::fs::read(file.path()).unwrap();
        assert_eq!(bytes[start], 0x15, "field 1, an integer");
        assert_eq!(bytes[start + 1], 0, "a data page");
        assert_eq!(bytes[start + 2], 0x15, "field 2, an integer");
        let mut end = start + 3;
        while bytes[end] & 0x80 != 0 {
            bytes[end] = 0x80;
            end += 1;
        }
        bytes[end] = 0;
        bytes[start + 3] |= 2; // zigzag of 1
        std::fs::write(file.path(), bytes).unwrap();
        let mut sink = Collect::default();
        let error = read_parquet(file.path(), Budget::unlimited(), &mut sink).unwrap_err();
        assert!(error.contains("more than it declares"), "{error}");
    }

    #[test]
    fn a_damaged_parquet_page_header_is_refused() {
        let file = parquet_file(WriterProperties::builder().build(), 1);
        let handle = file.reopen().unwrap();
        let metadata = ArrowReaderMetadata::load(&handle, ArrowReaderOptions::new()).unwrap();
        let column = metadata.metadata().row_group(0).column(0);
        let start = column
            .dictionary_page_offset()
            .unwrap_or_else(|| column.data_page_offset()) as usize;
        let mut bytes = std::fs::read(file.path()).unwrap();
        bytes[start] = 0x1D; // a type that does not exist
        std::fs::write(file.path(), bytes).unwrap();
        let mut sink = Collect::default();
        let error = read_parquet(file.path(), Budget::unlimited(), &mut sink).unwrap_err();
        assert!(error.starts_with("Refused Parquet file"), "{error}");
    }

    #[test]
    fn a_page_never_reached_costs_nothing() {
        use parquet::basic::{Compression, GzipLevel};
        let properties = WriterProperties::builder()
            .set_compression(Compression::GZIP(GzipLevel::default()))
            .set_dictionary_enabled(false)
            .set_data_page_size_limit(512)
            .set_write_batch_size(64)
            .build();
        let file = parquet_file(properties, 1);
        let handle = file.reopen().unwrap();
        let metadata = ArrowReaderMetadata::load(&handle, ArrowReaderOptions::new()).unwrap();
        let column = metadata.metadata().row_group(0).column(0);

        // Damages the last page of the column, far past the first rows.
        let mut bytes = std::fs::read(file.path()).unwrap();
        let start = column.data_page_offset() as usize;
        let end = start + column.compressed_size() as usize;
        let (mut at, mut last, mut pages) = (start, (0, 0), 0);
        while at < end {
            let mut input = &bytes[at..end];
            let header = parquet_pages::read_header(&mut input).unwrap();
            let length = header.compressed.unwrap() as usize;
            let data = end - input.len();
            last = (data, length);
            at = data + length;
            pages += 1;
        }
        assert!(pages > 3, "{pages}");
        bytes[last.0..last.0 + last.1].fill(0xAA);
        std::fs::write(file.path(), bytes).unwrap();

        let mut sink = Collect {
            stop: Some(3),
            ..Default::default()
        };
        let end = read_parquet(file.path(), Budget::unlimited(), &mut sink).unwrap();
        assert_eq!(end, End::Refused);
        assert_eq!(sink.rows.len(), 3);
    }

    #[test]
    fn empty_row_groups_look_at_the_clock() {
        use parquet::file::metadata::{
            ColumnChunkMetaData, FileMetaData, ParquetMetaData, ParquetMetaDataWriter,
            RowGroupMetaData,
        };
        use parquet::schema::parser::parse_message_type;
        use parquet::schema::types::SchemaDescriptor;

        // A footer with groups that have nothing in them, which no writer makes:
        // nothing to read in the file means nothing else looks at the clock.
        let schema = Arc::new(parse_message_type("message m { required int32 a; }").unwrap());
        let descriptor = Arc::new(SchemaDescriptor::new(schema));
        let group = RowGroupMetaData::builder(descriptor.clone())
            .set_column_metadata(vec![
                ColumnChunkMetaData::builder(descriptor.column(0))
                    .build()
                    .unwrap(),
            ])
            .set_num_rows(0)
            .build()
            .unwrap();
        let info = FileMetaData::new(1, 0, None, None, descriptor, None);
        let metadata = ParquetMetaData::new(info, vec![group; 3]);
        let mut bytes = b"PAR1".to_vec();
        ParquetMetaDataWriter::new(&mut bytes, &metadata)
            .finish()
            .unwrap();
        let mut file = NamedTempFile::new().unwrap();
        file.write_all(&bytes).unwrap();

        assert_eq!(
            read_parquet(file.path(), Budget::unlimited(), &mut Collect::default()),
            Ok(End::Complete)
        );
        assert_eq!(
            read_parquet(file.path(), expired(), &mut Collect::default()),
            Ok(End::OutOfTime)
        );
    }

    #[test]
    fn big_dictionaries_mean_few_rows_at_a_time() {
        assert_eq!(parquet_batch(0, 1 << 30), 1024);
        assert_eq!(parquet_batch(1 << 20, 1 << 30), 1024);
        assert_eq!(parquet_batch(100 << 20, 1 << 30), 10);
        assert_eq!(parquet_batch(1 << 30, 1 << 30), 1);
        assert_eq!(parquet_batch(u64::MAX, 1 << 30), 1);
    }

    proptest::proptest! {
        /// Whatever the bytes, a reader gives a result: a hostile file must
        /// not take the program down.
        #[test]
        fn any_bytes_never_panic(bytes in proptest::collection::vec(proptest::num::u8::ANY, 0..2048)) {
            let mut file = NamedTempFile::new().unwrap();
            file.write_all(&bytes).unwrap();
            let path = file.path();
            let budget = Budget::unlimited;
            let _ = read_csv(path, None, budget(), &mut Collect::default());
            let _ = read_jsonl(path, budget(), &mut Collect::default());
            let _ = read_dbf(path, budget(), &mut Collect::default());
            let _ = read_spreadsheet(path, 0, budget(), &mut Collect::default());
            let copy = path.with_extension("xlsx");
            std::fs::copy(path, &copy).unwrap();
            let _ = read_spreadsheet(&copy, 0, budget(), &mut Collect::default());
            let _ = std::fs::remove_file(&copy);
            let _ = read_parquet(path, budget(), &mut Collect::default());
            let _ = read_sqlite(path, SqlitePart::First, budget(), &mut Collect::default());
        }
    }

    #[test]
    fn columns_past_the_limit_are_cut_and_said() {
        let header: Vec<String> = (0..MAX_COLS + 4).map(|i| format!("c{i}")).collect();
        let file = file_with(&format!("{}\n", header.join(",")));
        let mut sink = Collect::default();
        read_csv(file.path(), None, Budget::unlimited(), &mut sink).unwrap();
        assert_eq!(sink.columns.len(), MAX_COLS);
        assert!(sink.cut);
    }

    /// A text table read through its index, with `marks` as the index.
    fn indexed(path: &Path, json: bool, marks: Vec<u64>) -> TextRows {
        let index = RowIndex::new(Vec::new());
        index.lock().bytes = marks;
        TextRows {
            path: path.to_path_buf(),
            stamp: file_stamp(path),
            index,
            kind: if json {
                TextKind::Jsonl
            } else {
                TextKind::Csv { delimiter: b',' }
            },
        }
    }

    #[test]
    fn the_index_reaches_a_row_past_quoted_line_breaks() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("q.csv");
        let mut body = String::from("n,note\n");
        for n in 0..1_000 {
            body.push_str(&format!("{n},\"a\nb,\"\"{n}\"\"\"\n"));
        }
        std::fs::write(&path, &body).unwrap();
        let mut rows =
            TextRows::csv(&path, None, file_stamp(&path), RowIndex::new(Vec::new())).unwrap();
        let counted = rows.count(Budget::unlimited(), &mut |_, _| {}).unwrap();
        assert_eq!(counted, Some(1_000));
        assert_eq!(rows.index.lock().bytes.len(), 4, "a mark every 256 rows");
        for from in [0, 255, 256, 257, 700, 999] {
            let mut sink = Collect {
                stop: Some(1),
                ..Default::default()
            };
            rows.read_from(from, Budget::unlimited(), &mut sink)
                .unwrap();
            let want = [text(&from.to_string()), text(&format!("a\nb,\"{from}\""))];
            assert_eq!(sink.rows[0], want);
        }
        let mut sink = Collect::default();
        let end = rows
            .read_from(1_000, Budget::unlimited(), &mut sink)
            .unwrap();
        assert_eq!((end, sink.rows.len()), (End::Complete, 0));
    }

    #[test]
    fn a_csv_record_too_long_stops_the_reading() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("long.csv");
        let mut bytes = b"a,b\n1,".to_vec();
        bytes.resize(bytes.len() + (MAX_RECORD_BYTES as usize) + 1, b'x');
        std::fs::write(&path, &bytes).unwrap();
        let mut sink = Collect::default();
        let e = read_csv(&path, None, Budget::unlimited(), &mut sink).unwrap_err();
        assert_eq!(e, "a record longer than 16 MiB");
    }

    #[test]
    fn a_json_line_too_long_is_passed_over_whole() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("long.jsonl");
        let long = format!(
            "{{\"pad\": \"{}\"}} {{\"n\": 2}}\n",
            "x".repeat(MAX_LINE_BYTES as usize)
        );
        // A line too long, one not UTF-8, and records around them.
        let mut body = format!("{{\"n\": 1}}\n{long}").into_bytes();
        body.extend_from_slice(b"{\"n\": \xff}\n{\"n\": 3}\n");
        std::fs::write(&path, body).unwrap();
        let mut sink = Collect::default();
        read_jsonl(&path, Budget::unlimited(), &mut sink).unwrap();
        assert_eq!(sink.rows, [[Owned::Int(1)], [Owned::Int(3)]]);
    }

    #[test]
    fn a_changed_file_is_never_read_by_its_old_index() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("c.csv");
        std::fs::write(&path, "n\n1\n2\n").unwrap();
        let mut rows = indexed(&path, false, vec![2]);
        std::fs::write(&path, "n\n1\n2\n3\n").unwrap();
        let mut sink = Collect::default();
        let e = rows
            .read_from(0, Budget::unlimited(), &mut sink)
            .unwrap_err();
        assert_eq!((e.as_str(), sink.rows.len()), (FILE_CHANGED, 0));
        let e = rows.count(Budget::unlimited(), &mut |_, _| {}).unwrap_err();
        assert_eq!(e, FILE_CHANGED);
    }

    /// A dBase III file with a number `N` and a memo `M` per record, and its
    /// `.dbt`, made by hand: the crate writes no memo files. Records listed in
    /// `deleted` are flagged as deleted.
    fn memo_dbf(dir: &Path, memos: &[&str], deleted: &[usize]) -> std::path::PathBuf {
        let path = dir.join("m.dbf");
        let fields: [(&[u8], u8, u8); 2] = [(b"N", b'N', 6), (b"M", b'M', 10)];
        let size = 1 + fields.iter().map(|f| u16::from(f.2)).sum::<u16>();
        let header_len = 32 + 32 * fields.len() as u16 + 1;
        let mut dbf = vec![0x83, 126, 11, 13];
        dbf.extend((memos.len() as u32).to_le_bytes());
        dbf.extend(header_len.to_le_bytes());
        dbf.extend(size.to_le_bytes());
        dbf.resize(32, 0);
        for (name, kind, len) in fields {
            let mut field = name.to_vec();
            field.resize(11, 0);
            field.push(kind);
            field.extend([0; 4]);
            field.extend([len, 0]);
            field.resize(32, 0);
            dbf.extend(field);
        }
        dbf.push(0x0D);
        // Block 0 says where the free blocks start; memo `i` is block `i + 1`.
        let mut dbt = vec![0; 512];
        dbt[..4].copy_from_slice(&(memos.len() as u32 + 1).to_le_bytes());
        for (i, memo) in memos.iter().enumerate() {
            dbf.push(if deleted.contains(&i) {
                DBF_DELETED
            } else {
                b' '
            });
            dbf.extend(format!("{i:>6}{:>10}", i + 1).into_bytes());
            let mut block = memo.as_bytes().to_vec();
            block.extend([0x1A, 0x1A]);
            block.resize(512, 0);
            dbt.extend(block);
        }
        dbf.push(0x1A);
        std::fs::write(&path, dbf).unwrap();
        std::fs::write(path.with_extension("dbt"), dbt).unwrap();
        path
    }

    #[test]
    fn a_dbf_with_memos_reads_them_from_its_dbt() {
        let tmp = crate::testing::tempdir();
        let path = memo_dbf(tmp.path(), &["first note", "second"], &[]);
        let mut sink = Collect::default();
        read_dbf(&path, Budget::unlimited(), &mut sink).unwrap();
        assert_eq!(sink.columns, ["N", "M"]);
        assert_eq!(sink.rows[0][1], text("first note"));
        assert_eq!(sink.rows[1][1], text("second"));
        // Without its memo file it does not open, as the crate's own reader.
        std::fs::remove_file(path.with_extension("dbt")).unwrap();
        let e = read_dbf(&path, Budget::unlimited(), &mut Collect::default()).unwrap_err();
        assert!(e.contains("the memo file could not be opened"), "{e}");
    }

    #[test]
    fn a_dbf_is_read_by_its_rows_passing_over_the_deleted_records() {
        let tmp = crate::testing::tempdir();
        let memos: Vec<String> = (0..1_000).map(|i| format!("m{i}")).collect();
        let memos: Vec<&str> = memos.iter().map(String::as_str).collect();
        // The first record, a run across a mark, and the last are deleted.
        let mut deleted = vec![0, 999];
        deleted.extend(250..270);
        let path = memo_dbf(tmp.path(), &memos, &deleted);
        let stamp = file_stamp(&path);
        let mut rows = DbfRows::open(&path, stamp, RowIndex::new(Vec::new())).unwrap();
        let counted = rows.count(Budget::unlimited(), &mut |_, _| {}).unwrap();
        assert_eq!(counted, Some(1_000 - 22));
        // Row r is the r-th record not deleted.
        let live: Vec<usize> = (0..1_000).filter(|i| !deleted.contains(i)).collect();
        for from in [0, 1, 248, 249, 255, 256, 600, 977] {
            let mut sink = Collect {
                stop: Some(1),
                ..Default::default()
            };
            rows.read_from(from, Budget::unlimited(), &mut sink)
                .unwrap();
            let n = live[from];
            assert_eq!(sink.rows[0][1], text(&format!("m{n}")), "row {from}");
        }
        // Past the last one the records end, with nothing made up.
        let mut sink = Collect::default();
        let end = rows.read_from(970, Budget::unlimited(), &mut sink).unwrap();
        assert_eq!((end, sink.rows.len()), (End::Complete, 8));
        let end = rows.read_from(978, Budget::unlimited(), &mut sink).unwrap();
        assert_eq!((end, sink.rows.len()), (End::Complete, 8));
        // And the file that changed is not read.
        std::fs::write(&path, b"other").unwrap();
        let e = rows
            .read_from(0, Budget::unlimited(), &mut sink)
            .unwrap_err();
        assert_eq!(e, FILE_CHANGED);
    }

    #[test]
    fn a_dbf_shorter_than_its_header_counts_its_whole_records() {
        let tmp = crate::testing::tempdir();
        let path = memo_dbf(tmp.path(), &["a", "b", "c"], &[]);
        let bytes = std::fs::read(&path).unwrap();
        // Half of the last record gone.
        std::fs::write(&path, &bytes[..bytes.len() - 9]).unwrap();
        let mut rows = DbfRows::open(&path, file_stamp(&path), RowIndex::new(Vec::new())).unwrap();
        let counted = rows.count(Budget::unlimited(), &mut |_, _| {}).unwrap();
        assert_eq!(counted, Some(2));
    }

    /// Stops the reading (as Esc does) at its `at`-th record.
    struct StopAt(Arc<AtomicBool>, usize);

    impl RecordSink for StopAt {
        fn sheets(&mut self, _: &[String], _: usize) {}
        fn columns(&mut self, _: &[String]) {}
        fn columns_cut(&mut self) {}
        fn record(&mut self, _: &[Cell<'_>]) -> ControlFlow<()> {
            self.1 = self.1.saturating_sub(1);
            if self.1 == 0 {
                self.0.store(true, Ordering::Relaxed);
            }
            ControlFlow::Continue(())
        }
    }

    /// Esc in the middle of the count and of the filter's scan: both stop,
    /// and the count goes on from its last mark to the right total.
    fn esc_stops_and_the_count_goes_on(rows: &mut dyn RowSource, total: usize) {
        let cancel = Arc::new(AtomicBool::new(false));
        let budget = Budget::cancellable(u64::MAX, cancel.clone());
        let mut seen = 0;
        let stopped = rows
            .count(budget, &mut |n, _| {
                seen = n;
                if n >= 8_192 {
                    cancel.store(true, Ordering::Relaxed);
                }
            })
            .unwrap();
        assert_eq!(stopped, None, "Esc stopped the count");
        assert!((8_192..total).contains(&seen), "{seen}");
        let counted = rows.count(Budget::unlimited(), &mut |_, _| {}).unwrap();
        assert_eq!(counted, Some(total));

        let cancel = Arc::new(AtomicBool::new(false));
        let budget = Budget::cancellable(u64::MAX, cancel.clone());
        let mut sink = StopAt(cancel, 5_000);
        let end = rows.read_from(0, budget, &mut sink).unwrap();
        assert_eq!(end, End::OutOfTime, "Esc stopped the scan");
    }

    #[test]
    fn esc_stops_a_text_tables_count_and_scan() {
        let tmp = crate::testing::tempdir();
        let csv = tmp.path().join("e.csv");
        let jsonl = tmp.path().join("e.jsonl");
        let (mut a, mut b) = (String::from("n\n"), String::new());
        for n in 0..300_000 {
            a.push_str(&format!("{n}\n"));
            b.push_str(&format!("{{\"n\": {n}}}\n"));
        }
        std::fs::write(&csv, a).unwrap();
        std::fs::write(&jsonl, b).unwrap();
        let index = RowIndex::new(Vec::new());
        let mut rows = TextRows::csv(&csv, None, file_stamp(&csv), index).unwrap();
        esc_stops_and_the_count_goes_on(&mut rows, 300_000);
        let index = RowIndex::new(vec!["n".to_string()]);
        let mut rows = TextRows::jsonl(&jsonl, file_stamp(&jsonl), index).unwrap();
        esc_stops_and_the_count_goes_on(&mut rows, 300_000);
    }

    #[test]
    fn esc_stops_a_dbfs_count_and_scan() {
        let tmp = crate::testing::tempdir();
        let memos: Vec<String> = (0..100_000).map(|i| i.to_string()).collect();
        let memos: Vec<&str> = memos.iter().map(String::as_str).collect();
        let path = memo_dbf(tmp.path(), &memos, &[7]);
        let index = RowIndex::new(Vec::new());
        let mut rows = DbfRows::open(&path, file_stamp(&path), index).unwrap();
        esc_stops_and_the_count_goes_on(&mut rows, 99_999);
    }

    /// A mark far past the records once overflowed `dbase`'s seek
    /// (`index * size_of_record`) and our own count's offset: now it is
    /// refused as a changed file.
    #[test]
    fn a_dbf_mark_past_the_records_is_refused_not_an_overflow() {
        let tmp = crate::testing::tempdir();
        let path = memo_dbf(tmp.path(), &["a", "b"], &[]);
        for mark in [3, 1 << 60, u64::MAX] {
            let index = RowIndex::new(Vec::new());
            index.lock().bytes = vec![mark];
            let mut rows = DbfRows {
                path: path.clone(),
                stamp: file_stamp(&path),
                index,
            };
            let read = rows.read_from(0, Budget::unlimited(), &mut Collect::default());
            assert_eq!(read.unwrap_err(), FILE_CHANGED);
            let count = rows.count(Budget::unlimited(), &mut |_, _| {});
            assert_eq!(count.unwrap_err(), FILE_CHANGED);
        }
        assert_eq!(dbf_offset(10, 5, 4, 4), Some(30));
        assert_eq!(dbf_offset(u64::MAX, 1, 4, 1), None);
    }

    proptest::proptest! {
        /// Marks that point anywhere (the middle of a record, past the end)
        /// in any bytes give errors or odd rows, never a panic.
        #[test]
        fn hostile_marks_never_panic(
            bytes in proptest::collection::vec(proptest::num::u8::ANY, 0..2048),
            marks in proptest::collection::vec(proptest::num::u64::ANY, 1..6),
            near in proptest::collection::vec(0u64..2100, 1..6),
            from in 0usize..1_500,
            json in proptest::bool::ANY,
        ) {
            let tmp = crate::testing::tempdir();
            let path = tmp.path().join("t");
            std::fs::write(&path, &bytes).unwrap();
            for marks in [marks, near] {
                let mut rows = indexed(&path, json, marks.clone());
                let _ = rows.read_from(from, Budget::unlimited(), &mut Collect::default());
                let _ = rows.count(Budget::unlimited(), &mut |_, _| {});
                let _ = rows.read_from(from, Budget::unlimited(), &mut Collect::default());
                // A dBase header on the same bytes, with marks as records.
                let mut dbf = vec![0x03, 126, 1, 1];
                dbf.extend(bytes.iter().take(28));
                dbf.extend_from_slice(&bytes);
                std::fs::write(&path, &dbf).unwrap();
                let index = RowIndex::new(Vec::new());
                index.lock().bytes = marks;
                let mut rows = DbfRows { path: path.clone(), stamp: file_stamp(&path), index };
                let _ = rows.read_from(from, Budget::unlimited(), &mut Collect::default());
                let _ = rows.count(Budget::unlimited(), &mut |_, _| {});
                std::fs::write(&path, &bytes).unwrap();
            }
        }
    }
}
