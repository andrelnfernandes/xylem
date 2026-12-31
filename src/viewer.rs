//! File viewer (`V` key; Ctrl+V for the tagged files), in text or
//! hexadecimal mode, with search.

pub mod batch;
pub mod binaries;
pub mod certs;
pub mod comic;
pub mod doc_events;
pub mod epub;
pub mod image;
pub mod image_worker;
pub mod inspect;
pub mod joins;
pub mod jupyter;
pub mod line_filter;
pub mod lines;
pub mod linux_pkg;
pub mod list_query;
pub mod list_rows;
pub mod log;
pub mod markdown;
pub mod ng;
pub mod office;
mod package;
mod parquet_pages;
pub mod patch;
pub mod pdf;
pub mod reader;
pub mod records;
pub mod report_worker;
pub mod sql_filter;
pub mod strings;
pub mod table;
pub mod table_window;
pub mod table_worker;
pub mod tabular_loader;
pub mod text_window;
pub mod torrent;
pub mod tree;
pub mod typeset;
pub mod worker;

use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use ratatui::style::{Color, Modifier};

use crate::charset::{self, Charset};
use crate::decompress::{
    self, AUTOVIEW_DICT, AUTOVIEW_TIME, Compression, Limits, VIEW_DICT, VIEW_TIME,
};
use crate::highlight::Highlighter;
use crate::search::Pattern;
use line_filter::{LineFilterSpec, LineMatcher};
use lines::{LINE_COST, Lines};
use records::Budget;
use table::TableGrid;
use text_window::{FilterState, Text, TextSearch, TextWindow};

/// The default viewer limit, the floor of `auto` and the cap for remote
/// files (16 MiB).
pub const MAX_BYTES: u64 = 16 * 1024 * 1024;
pub const HEX_WIDTH: usize = 16;
pub const DUMP_WIDTH: usize = 64;

/// The bytes on a row of hex or dump.
fn row_bytes(mode: ViewMode) -> usize {
    if mode == ViewMode::Dump {
        DUMP_WIDTH
    } else {
        HEX_WIDTH
    }
}
const TAB_WIDTH: usize = 8;

/// The columns of a tab stop in a text, for the whole process: `TAB_WIDTH`,
/// what `xy -tN --view` asked for, or what `2`, `4` and `8` chose in a text.
/// The lines of a big text are laid out by another thread, so it is one for
/// all of them.
#[cfg(not(test))]
static TAB: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(TAB_WIDTH);
// In the tests each thread has its own: one test choosing a tab stop would
// change the lines another is laying out at the same time.
#[cfg(test)]
thread_local! {
    static TAB: std::sync::atomic::AtomicUsize =
        const { std::sync::atomic::AtomicUsize::new(TAB_WIDTH) };
}
/// The tab stop the program started with, which `0` in a text goes back to.
static TAB_START: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(TAB_WIDTH);
/// `xy -s --view`: a run of blank lines of a text is one blank line.
static SQUEEZE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The widest tab stop `-tN` takes.
pub const TAB_MAX: usize = 16;

/// `-tN` and `-s` of `xy --view`, set once before any file is read.
pub fn set_pager_text(tab: Option<usize>, squeeze: bool) {
    use std::sync::atomic::Ordering::Relaxed;
    if let Some(tab) = tab {
        let tab = tab.clamp(1, TAB_MAX);
        set_tab_width(tab);
        TAB_START.store(tab, Relaxed);
    }
    SQUEEZE.store(squeeze, Relaxed);
}

/// The columns of a tab stop in a text.
pub(crate) fn tab_width() -> usize {
    use std::sync::atomic::Ordering::Relaxed;
    #[cfg(not(test))]
    return TAB.load(Relaxed);
    #[cfg(test)]
    TAB.with(|tab| tab.load(Relaxed))
}

fn set_tab_width(tab: usize) {
    use std::sync::atomic::Ordering::Relaxed;
    #[cfg(not(test))]
    TAB.store(tab, Relaxed);
    #[cfg(test)]
    TAB.with(|t| t.store(tab, Relaxed));
}
pub(crate) const PAN_STEP: usize = 8;
/// The start of the note while a line not counted yet is waited for.
const GOING_TO_LINE: &str = "Counting the lines: to line";
/// Links followed in a guide that Backspace can go back through.
const MAX_JUMPS_BACK: usize = 1000;
/// The most of a book read to know it by its bytes, when it does not say
/// what it is.
const MAX_BOOK_HASH: u64 = 256 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewMode {
    Text,
    Hex,
    Dump,
    /// Only the runs of text of the file, each with its offset (see
    /// `strings`).
    Strings,
    Table,
    /// A Markdown file as a document (see `markdown`).
    Rendered,
    /// JSON, YAML or TOML as a tree that folds (see `tree`).
    Tree,
    /// A picture, in half blocks (see `image`).
    Image,
}

/// Where a new search starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchFrom {
    /// Start of the file (F) or end, in a backward search (B).
    Edge,
    /// Top of the page, or its end in a backward search (`/` and `\`).
    Page,
}

/// What a key asks of whoever opened the viewer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    None,
    Close,
    /// Ctrl+V: next/previous/first/last tagged file.
    Next,
    Prev,
    First,
    Last,
    /// Ctrl+V: untags the current file.
    Untag,
    /// Opens the file in the editor.
    Edit,
    /// Alt+P on a video: plays it with the whole terminal.
    PlayWhole,
    /// Git diff of the file, or back to the file.
    Diff,
    /// Asks for the term and searches.
    Search {
        forward: bool,
        from: SearchFrom,
    },
    /// Continues the last search (`None`: same direction, with Space).
    Continue {
        forward: Option<bool>,
    },
    /// Space past the last page of a comic: the next tagged file, if any.
    NextFile,
    /// Copies the file's path to the clipboard.
    CopyPath,
    /// Prompts for line number to go to.
    GotoLine,
    /// Prompts for a SQL WHERE filter in table mode.
    FilterSql,
    /// Prompts for the line filter in text mode.
    FilterLines,
    /// Ctrl+B: a line of output per record of what is shown.
    Batch,
    /// W in the table of the list: its filter becomes the list's `W`.
    ToList,
    /// Ctrl+T in the result of a query: tags in the tree the files of its
    /// rows.
    TagResult,
    /// Ctrl+S in the result of a query: keeps the query under a title.
    SaveQuery,
}

/// What `xy --view` does with an `Action`: the viewer is all there is of the
/// program then (docs/plans/cli-view.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InViewOnly {
    /// It stays in the viewer, or opens the editor and comes back.
    Stays,
    /// It leads to another screen of the program, or writes a file.
    Refused,
}

impl Action {
    /// Every action is in one of the two classes, with no `_` arm: a new
    /// one does not compile until someone decides where it goes.
    pub fn in_view_only(self) -> InViewOnly {
        match self {
            Action::None
            | Action::Close
            | Action::Edit
            | Action::PlayWhole
            | Action::Diff
            | Action::Search { .. }
            | Action::Continue { .. }
            | Action::CopyPath
            | Action::GotoLine
            | Action::FilterSql
            | Action::FilterLines => InViewOnly::Stays,
            // The keys of Ctrl+V: with no tagged files they do nothing, but
            // for `Next`, whose key is also the line numbers.
            Action::Next
            | Action::Prev
            | Action::First
            | Action::Last
            | Action::Untag
            | Action::NextFile => InViewOnly::Stays,
            // Batch writes a file and has a screen of its own; the other
            // goes to the list of files.
            Action::Batch | Action::ToList => InViewOnly::Refused,
            // The keys of the result of a query, which only the list of
            // files gives: one tags files there, the other keeps the query.
            Action::TagResult | Action::SaveQuery => InViewOnly::Refused,
        }
    }
}

/// How a file is read: how much of it, and whether a compressed file is
/// shown decompressed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoadOptions {
    pub decompress: bool,
    pub limits: Limits,
    /// Fixed charset for files that are not UTF-8 or UTF-16 (`None`: guess).
    pub fallback: Option<Charset>,
    /// The user asked to see this file (V), and it is not Autoview showing
    /// whatever the cursor is on: what reads the file whole, page by page or
    /// in a process that is not shut in waits for this.
    pub asked: bool,
    /// A table is read in another thread, with the screen free and Esc stopping it.
    pub in_background: bool,
    /// A tabular file opens as a table. Off for a side of a comparison,
    /// which only wants the text or the bytes.
    pub tables: bool,
    /// A log read whole loses its ANSI sequences (see `log_colors`). Off for
    /// a side of a comparison: taking them out can take lines with them, and
    /// the diff compares the lines as the file has them.
    pub strip_ansi: bool,
    /// The reader of books: its layout, and what it keeps (see `reading`).
    pub reader: reader::ReaderOptions,
}

impl LoadOptions {
    /// The V key: up to `limit` bytes read, and as many decompressed.
    pub fn view(limit: u64) -> Self {
        LoadOptions {
            decompress: true,
            limits: Limits {
                output: limit as usize,
                dict: VIEW_DICT,
                time: VIEW_TIME,
            },
            fallback: None,
            asked: true,
            in_background: false,
            tables: true,
            strip_ansi: true,
            reader: reader::ReaderOptions::default(),
        }
    }

    /// Autoview: 1 MiB and tighter memory and time limits.
    pub fn autoview() -> Self {
        LoadOptions {
            decompress: true,
            limits: Limits {
                output: 1 << 20,
                dict: AUTOVIEW_DICT,
                time: AUTOVIEW_TIME,
            },
            fallback: None,
            asked: false,
            in_background: false,
            tables: true,
            strip_ansi: true,
            reader: reader::ReaderOptions::default(),
        }
    }
}

/// What [`Viewer::open`] reads from a file before it shows anything: its
/// start, or all of it up to the limit.
pub struct Start {
    size: u64,
    raw: Vec<u8>,
    /// `raw` is the head of a window over the file (see `text_window`).
    window: bool,
    /// `raw` is the start of a file that may open as a table.
    peek: bool,
    compressed: bool,
}

impl Start {
    /// Reads from `path` what `load` asks for. Every wait for the disk that
    /// opening a file has before its first screen is here, so a thread can
    /// do it. With `stop` set, the next read fails: a thread nobody waits
    /// for reads no further.
    pub fn read(path: &Path, load: &LoadOptions, stop: &AtomicBool) -> io::Result<Start> {
        let mut file = Stoppable {
            file: File::open(path)?,
            stop,
        };
        let size = file.file.metadata()?.len();
        let limit = load.limits.output as u64;
        let peek = load.in_background && tabular_loader::is_tabular_candidate(path);
        // With V, a big file is not read: only its start, for the window.
        // Not an EPUB: a book is read from its file, part by part, and a
        // window over the bytes of a ZIP shows nothing of it.
        let windowed = load.in_background
            && size > text_window::window_over()
            && !epub::is_epub(path)
            && !epub::mobi::named_mobi(path);
        let first = if windowed {
            text_window::head()
        } else if peek {
            TABLE_PEEK.min(limit)
        } else {
            limit
        };
        let mut raw = Vec::new();
        (&mut file).take(first).read_to_end(&mut raw)?;
        // A compressed file has no window and does not open as a table: all
        // of it now.
        let compressed = load.decompress && decompress::sniff(&raw).is_some();
        // A package is a report, not text. Its first phase is in its start
        // (the control part, the RPM header): up to the size of a window, and
        // its second phase reads the file itself.
        let package = windowed && linux_pkg::detect(&raw).is_some();
        // An image is a picture, not text: decoded from the file itself.
        let picture = windowed && image::detect(&raw).is_some();
        // A PDF is drawn page by page from its file (see `start_comic`).
        let pdf = windowed && load.asked && pdf::pages::is_pdf(&raw);
        let window = windowed && !compressed && !package && !picture && !pdf;
        let rest = if package {
            limit.min(text_window::window_over())
        } else {
            limit
        };
        if !window && (peek || windowed) && (compressed || package) {
            (&mut file)
                .take(rest.saturating_sub(raw.len() as u64))
                .read_to_end(&mut raw)?;
        }
        Ok(Start {
            size,
            raw,
            window,
            peek,
            compressed,
        })
    }
}

/// A file whose reads fail once `stop` is set.
/// Where a Markdown file was shown before a link was followed: its row and
/// the link chosen, and the file itself when the link led to another.
#[derive(Debug, Clone, PartialEq, Eq)]
struct MdPlace {
    file: Option<PathBuf>,
    top: usize,
    jump: Option<usize>,
}

struct Stoppable<'a> {
    file: File,
    stop: &'a AtomicBool,
}

impl Read for Stoppable<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.stop.load(Ordering::Relaxed) {
            return Err(io::Error::other("the read was given up"));
        }
        self.file.read(buf)
    }
}

/// Match found: in text mode, line and columns (in characters); in
/// hex, `line` is the 16-byte row and `start..end` the bytes in the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    pub mode: ViewMode,
    pub line: usize,
    pub start: usize,
    pub end: usize,
}

/// What to do with a table once it has been read.
#[derive(Debug)]
enum TableRead {
    /// `show`: to be seen when it arrives, if the mode is still `from`, the one the
    /// file opened in. Whoever went to another mode stays there.
    Open {
        show: bool,
        from: ViewMode,
    },
    Sheet,
    Query {
        text: String,
        current: usize,
    },
}

/// A table being read in another thread. Dropping it stops the reading.
struct TableTask {
    rx: Receiver<Option<Result<TableGrid, String>>>,
    stop: StopOnDrop,
    purpose: TableRead,
}

/// An image being decoded in another thread. Dropping it (the viewer closes,
/// or reads the file again) leaves the decoding behind: it has no point where
/// it can stop, and ends on its own.
struct ImageTask {
    rx: Receiver<Option<Result<(image::Info, image::Picture), String>>>,
    /// The cover of a comic, in Autoview: what goes wrong shows the bytes.
    cover: bool,
    /// Tells a decoding that has not begun yet not to begin.
    _stop: StopOnDrop,
}

/// An image of a book on the screen, in place of the book: which one, the
/// part of the book it is, and the view and the place Esc goes back to.
struct BookPicture {
    index: usize,
    name: String,
    back: (ViewMode, usize, usize),
}

/// What the image task reads, when it is an image of a book: which one, and
/// the part it is; the way `]` or `[` was going, to go on past one that
/// cannot be shown; and whether it is the whole image, read to enlarge the
/// one on the screen.
struct BookPictureRead {
    index: usize,
    name: String,
    walk: Option<bool>,
    whole: bool,
}

/// Where the bytes of a book are, to read one image of it again: its file,
/// or the bytes the viewer read (kept once, for every image).
#[derive(Clone)]
enum BookSource {
    File(PathBuf),
    Bytes(Arc<Vec<u8>>),
}

/// The bytes of an image a book carries in itself: the record of a
/// Mobipocket book, or the file embedded in a FictionBook.
fn embedded_picture(data: &[u8], limits: epub::Limits, part: &str) -> Result<Vec<u8>, String> {
    if epub::mobi::starts_as_mobi(data) {
        epub::mobi::picture_bytes(data, limits, part)
    } else {
        epub::fb2::picture_bytes(data, limits, part)
    }
}

/// The bytes of one image of a book: the part of an EPUB, or the file
/// embedded in a FictionBook or the record of a Mobipocket book
/// (`embedded`), and nothing else of the book.
fn book_picture_bytes(
    book: &BookSource,
    limits: epub::Limits,
    part: &str,
    embedded: bool,
) -> Result<Vec<u8>, String> {
    let read = || match book {
        // A FictionBook is one XML, read again whole.
        BookSource::File(path) if embedded => {
            read_bounded(path, limits.total).and_then(|data| embedded_picture(&data, limits, part))
        }
        BookSource::Bytes(data) if embedded => embedded_picture(data, limits, part),
        BookSource::File(path) => open_regular(path)
            .map_err(|e| format!("Cannot read the book: {e}"))
            .and_then(|file| epub::picture_bytes(std::io::BufReader::new(file), limits, part)),
        BookSource::Bytes(data) => {
            epub::picture_bytes(std::io::Cursor::new(data.as_slice()), limits, part)
        }
    };
    crate::panic_guard::catch(read)
        .unwrap_or_else(|| Err("This picture of the book cannot be read".into()))
}

/// How many bytes of the images inside the lines of a book are kept
/// decoded, and how many are asked for at a time.
const INLINE_BYTES: usize = 64 << 20;
const INLINE_WANTED: usize = 256;
/// The most pixels of an image shown inside a line: its header said it was
/// small, and one that is not is not shown.
const INLINE_PIXELS: u64 = 1_000_000;
/// The longest side kept of an image shown inside a line.
const INLINE_KEEP: u32 = 2048;

/// An image of a book where it is on the screen, inside a line or as a
/// figure: its number among the images of the book, the row of the screen
/// and the column where what shows of it starts (from the left edge of the
/// text, the margin of the book counted), the columns and the rows it takes
/// in all, the first of its rows that shows, and how many show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PagePicture {
    pub index: usize,
    pub row: usize,
    pub col: usize,
    pub cols: u16,
    pub rows: u16,
    pub first: u16,
    pub shown: u16,
}

/// An image of a book as it shows in the page: its pixels on a canvas of
/// whole cells, and a number of its own for the terminal.
pub struct InlinePicture {
    pub key: u64,
    pub rgba: Vec<u8>,
    pub size: (u32, u32),
    /// When it was last drawn, by the count of the frames.
    used: u64,
    /// It is inside a line, not a figure.
    line: bool,
}

/// The images that show inside the lines of a book (see
/// docs/plans/viewer-ebook-pictures-inline.md): those decoded, those that
/// cannot be, those the screen asked for and the one being read.
#[derive(Default)]
struct InlinePictures {
    /// The size of a cell the book was laid out for.
    cell: Option<(u16, u16)>,
    ready: std::collections::HashMap<usize, InlinePicture>,
    failed: std::collections::HashSet<usize>,
    bytes: usize,
    frame: u64,
    /// Each with the cells it is wanted for.
    wanted: Vec<(usize, u16, u16)>,
    task: Option<(usize, Receiver<Option<InlinePicture>>, StopOnDrop)>,
    /// The bytes of a book that is not a file on disk.
    book: Option<Arc<Vec<u8>>>,
    /// The color of the text, for the images inside the lines that are ink
    /// on paper (a formula): they are drawn in it. `None`: as they are.
    ink: Option<[u8; 3]>,
}

/// The second phase of a Linux package (its data tar) being read in another
/// thread. Dropping it stops the reading.
struct PkgTask {
    rx: Receiver<Option<linux_pkg::Tail>>,
    stop: StopOnDrop,
    /// The note the reading note took the place of, back when it ends.
    kept_note: Option<String>,
}

#[cfg(test)]
thread_local! {
    /// A test holds the second phase until it is told to stop, then this
    /// long more.
    static PKG_TAIL_HOLD: std::cell::Cell<Option<Duration>> = const { std::cell::Cell::new(None) };
}

thread_local! {
    /// Table readers still running, of those this thread started. One that does not
    /// answer Esc holds its memory until it ends, so there is never a second.
    static READERS: Arc<AtomicUsize> = Arc::default();
}

/// Counts as a reader for as long as it lives.
pub(crate) struct RunningReader(Arc<AtomicUsize>);

impl RunningReader {
    fn new() -> Self {
        let readers = READERS.with(Arc::clone);
        readers.fetch_add(1, Ordering::Relaxed);
        RunningReader(readers)
    }
}

impl Drop for RunningReader {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

/// Whether a new reader can start. One told to stop usually ends right away.
fn reader_is_free() -> bool {
    let readers = READERS.with(Arc::clone);
    let deadline = std::time::Instant::now() + TABLE_STOP_WAIT;
    while readers.load(Ordering::Relaxed) > 0 {
        if std::time::Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    true
}

pub(crate) struct StopOnDrop(Arc<AtomicBool>);

/// Where a picture was drawn: the frame of cells it was placed in (column,
/// row, width, height) and the pixels of each cell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PicturePlace {
    pub area: (u16, u16, u16, u16),
    pub cell: (u16, u16),
}

/// Two pages of a comic side by side: the number of the one on the right
/// (the one on the left is the current one), and both as they were read, to
/// be joined and, once the page turns, kept.
struct Pair {
    right: usize,
    pages: [Option<comic::Decoded>; 2],
    /// The frame the joined picture was made the size of; `None` when it is
    /// as large as the pages, to be enlarged.
    for_place: Option<PicturePlace>,
}

/// The most pixels of two pages joined, as large as they are: two pages of
/// [`comic::WHOLE_PIXELS`].
const JOINED_PIXELS: u64 = 2 * comic::WHOLE_PIXELS;

impl StopOnDrop {
    /// Whether it was stopped, or what it stops said it ended.
    pub(crate) fn stopped(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// How long opening a table holds the screen before going on in the background. A
/// test wants the table when the call returns.
const TABLE_FIRST_WAIT: Duration = if cfg!(test) {
    Duration::from_secs(60)
} else {
    Duration::from_millis(150)
};
/// How long Esc waits for what was read so far.
const TABLE_STOP_WAIT: Duration = Duration::from_millis(200);
const READING_TABLE: &str = "Reading the table... Esc stops";
const TABLE_STOPPED: &str = "Table reading stopped";
const TABLE_BUSY: &str = "A table left behind is still being read: try again soon";
const FILTERING: &str = "Filtering the whole table... Esc stops";
const READING_IMAGE: &str = "Reading the image…";
const READING_COMIC: &str = "Reading the comic…";
const READING_PDF: &str = "Reading the PDF…";
const READING_BOOK: &str = "Laying out the book in pages…";
/// The note of a book in pages with letters that neither its fonts, nor
/// Xylem's, nor any found on this machine have.
const LETTERS_WITHOUT_FONT: &str =
    "Some letters of this book have no font on this system: T shows the text";
/// The passwords asked of a PDF before its bytes are shown.
const PDF_TRIES: u8 = 3;

/// A search through the pages of a PDF: the page being looked at, from
/// which character of it (`None`: from its start, or its end going back),
/// and how many were looked at.
struct PdfFind {
    pattern: Pattern,
    forward: bool,
    page: usize,
    from: Option<usize>,
    looked: usize,
    any_text: bool,
}

/// `T` in a PDF: the text of the pages read so far, and the page to come
/// back to.
struct PdfTextRead {
    pages: Vec<String>,
    back: usize,
}

#[cfg(test)]
thread_local! {
    /// The tests draw the pages of a PDF without the terminal's graphics;
    /// one asks for the text first, as a terminal without them gets.
    static PDF_TEXT_FIRST: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
thread_local! {
    /// The tests open an EPUB as its text, as a terminal without graphics
    /// does; one asks for its pages.
    static BOOK_PAGES: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// An EPUB opens on its pages: the terminal draws graphics (decision 4 of
/// docs/plans/viewer-ebook-graphic.md). Without them, its text, as before.
fn book_pages_first() -> bool {
    #[cfg(test)]
    {
        BOOK_PAGES.get()
    }
    #[cfg(not(test))]
    {
        crate::graphics::on()
    }
}

/// The steps of `+` and `-` on the type of a book in pages, and how far.
const BOOK_STEP: f32 = 1.15;
const BOOK_SCALES: (f32, f32) = (0.5, 3.0);

/// A PDF opens on its text, not its pages: the terminal draws no graphics
/// (decision 4 of docs/plans/viewer-pdf.md), and pages in half blocks are
/// past reading.
fn pdf_text_first() -> bool {
    #[cfg(test)]
    {
        PDF_TEXT_FIRST.get()
    }
    #[cfg(not(test))]
    {
        !crate::graphics::on()
    }
}

/// Text of a PDF fit for the screen: control and direction characters as
/// spaces, the rest as it is (however long).
fn pdf_plain(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_control()
                || matches!(c, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
            {
                ' '
            } else {
                c
            }
        })
        .collect()
}

/// The note of `>` and `<` on a PDF turned `turns` quarters clockwise.
fn turned_note(turns: u8) -> String {
    match turns % 4 {
        0 => "The pages the right way up (> and < turn them)".into(),
        t => format!(
            "The pages turned {}\u{b0} (> and < turn them)",
            u16::from(t) * 90
        ),
    }
}
/// A PDF whose file is not on this disk: inside an archive, or remote.
/// How the process that reads the PDF is shut in, for its report
/// (docs/plans/sandbox-pdf.md).
fn pdf_shut_in(shut: worker::sandbox::Shut) -> String {
    match (shut.landlock, shut.seccomp) {
        (Some(abi), true) => {
            format!("Shut in by the kernel: Landlock (ABI {abi}) and seccomp")
        }
        (None, true) => "Shut in by the kernel: seccomp (no Landlock here)".into(),
        (Some(abi), false) => format!("Shut in by the kernel: Landlock (ABI {abi})"),
        (None, false) if !cfg!(target_os = "linux") => {
            "Not shut in: Xylem does that only on Linux".into()
        }
        (None, false) if !pdf::client::sandbox_on() => {
            "Not shut in: sandbox is off in the configuration".into()
        }
        (None, false) => "Not shut in: this kernel has neither Landlock nor seccomp".into(),
    }
}

const PDF_ELSEWHERE: &str = "A PDF inside an archive or on a remote machine: copy it here first";
/// A comic in RAR, with no program named to read it.
const RAR_NEEDS_A_PROGRAM: &str =
    "A comic in RAR: name the program that reads it (7z) in F12, Reading";
/// A comic whose file is not on this disk: inside an archive, or remote.
const COMIC_ELSEWHERE: &str =
    "A comic inside an archive or on a remote machine: copy it here first";
const READING_PACKAGE: &str = "Reading the package's files… (Esc stops)";
const PACKAGE_STOPPED: &str = "Reading the package's files stopped";
const PACKAGE_UNSHOWN: &str = "Could not show the package's files";
const TAR_NOTE: &str = "TAR archive: Alt+F5 opens it as a folder";
/// The start of the notes of a search and of a filter over a window's file.
const SEARCHING: &str = "Searching...";
const FILTERING_TEXT: &str = "Filtering...";
/// How much of a file that opens as a table is read for its text at first.
const TABLE_PEEK: u64 = 64 << 10;

/// A view of the file that is not the one on screen, as the menus offer it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OtherView {
    /// Its word in the menu line, the key in upper case (`formaTted`).
    pub word: &'static str,
    pub name: &'static str,
    /// The key that goes straight to it, when there is one.
    pub key: Option<char>,
}

impl OtherView {
    fn new(word: &'static str, name: &'static str, key: Option<char>) -> Self {
        OtherView { word, name, key }
    }
}

/// Copies text that is already safe for a terminal, and says how it went.
fn copied(text: &str, what: &str) -> String {
    match crate::clipboard::set_clipboard(text) {
        Ok(()) => format!("Copied {what}"),
        Err(e) => format!("Could not copy {what}: {e}"),
    }
}

/// The lines of the table's frame that are not rows: the column names on top,
/// the cell's contents at the bottom.
pub const TABLE_CHROME: usize = 2;

pub struct Viewer {
    /// The table being read in another thread.
    table_task: Option<TableTask>,
    pub path: PathBuf,
    pub size: u64,
    pub mode: ViewMode,
    data: Vec<u8>,
    /// The text: all of it, or a window over a big file (see `text_window`).
    lines: Text,
    /// Where a bidi control was swapped for `·`: (line, character column).
    bidi: Vec<(usize, usize)>,
    /// First visible line.
    pub top: usize,
    /// Horizontal offset (text mode).
    pub left: usize,
    /// Usable height and width as of the last draw.
    pub page: usize,
    pub width: usize,
    /// Last match found, highlighted on screen.
    pub hit: Option<Hit>,
    /// Direction of the last search.
    pub forward: bool,
    /// Footer notice (e.g. "Not found").
    pub note: Option<String>,
    /// Syntax highlighting, when the language is known.
    colors: Option<Highlighter>,
    /// Colors shown (C toggles).
    pub colors_on: bool,
    /// Read from a file on disk (not help, an info screen or an archive
    /// entry): it can be edited and reloaded.
    pub on_disk: bool,
    /// In a diff (D): the file it belongs to, shown again by D.
    pub behind: Option<Box<Viewer>>,
    /// Soft wrap long lines to fit `width` (W toggles).
    pub wrap: bool,
    /// Show line numbers in text mode (# / L toggles).
    pub line_numbers: bool,
    /// First visible wrapped sub-row within `lines[top]` when `wrap` is active.
    pub sub_top: usize,
    /// `m`: the place kept, for `'` to come back to.
    mark: Option<usize>,
    /// How the file was read (kept by `reload`).
    pub load: LoadOptions,
    /// How `data` is decoded into `lines`.
    charset: Charset,
    /// The charset was picked with O: kept by `reload`.
    charset_manual: bool,
    /// Codepage used in Dump mode (defaults to CP437).
    dump_charset: Charset,
    /// The name the colors follow, when it is not `path` (see `colored_as`).
    color_name: Option<PathBuf>,
    /// The compression the file was shown through, and the file's size.
    pub compression: Option<(Compression, u64)>,
    /// Not all of the file (or of its decompressed contents) is shown.
    cut: bool,
    /// The bytes read looked binary, so they opened in hex. Only a UTF-16
    /// pick with O that makes them readable text turns it off.
    binary: bool,
    /// The line budget stopped `lines` before the end of the text.
    lines_cut: bool,
    /// What went wrong decompressing, for the header: the note says it
    /// too, but any key clears the note.
    problem: Option<String>,
    /// Tabular grid for CSV, spreadsheet, SQLite, or DBF files.
    pub table: Option<table::TableGrid>,
    /// The table is the file list (Alt+V, Table), read through this source
    /// and not from a file.
    pub list: Option<list_rows::ListTable>,
    /// The result of a query over the list (W with a SELECT), which the
    /// table shows: its rows, kept in memory.
    pub result: Option<Arc<list_query::QueryResult>>,
    /// The list of the table's sheets, while it is open (Tab).
    pub sheet_list: Option<table::SheetList>,
    /// The index of a patch read whole (see `patch`).
    patch: Option<Arc<patch::PatchIndex>>,
    /// The text is a patch (by its name or contents), read whole or not.
    patch_file: bool,
    /// The list of a patch's files, while it is open (Tab).
    pub patch_list: Option<table::SheetList>,
    /// The text is a log (see `log`).
    log_file: bool,
    /// The ANSI sequences taken out of a log that were not a text color.
    ansi_removed: usize,
    /// Following a log as it grows (see `follow_tick`).
    follow: Follow,
    /// The structure of the table, while it is open (`i`).
    pub structure_view: Option<table::StructureView>,
    /// The record under the cursor as a form, while it is open (Enter).
    pub record_view: Option<table::RecordView>,
    /// Text mode shows only the lines this filter kept. `lines` stays whole:
    /// the margin keeps each line's number, and the colors their context.
    filter: Option<LineFilter>,
    /// The document of a Markdown file, unless it is too big for that.
    md: Option<markdown::Doc>,
    /// The file's name says Markdown: the document follows a new encoding.
    md_file: bool,
    /// The document is a Jupyter notebook, not Markdown.
    notebook: bool,
    /// The file is an Office document, shown as a document (see `office`).
    office: Option<office::Kind>,
    /// The file is a Norton Guide (see `ng`), shown as a document.
    guide: bool,
    /// The file is an ebook, EPUB or FictionBook (see `epub`), shown as a
    /// book; once read, the reader of it (see `reader`).
    epub: bool,
    /// The ebook is a FictionBook (`.fb2`, `.fb2.zip`).
    fb2: bool,
    /// The ebook is a Mobipocket book (`.mobi`, `.azw`, `.prc`).
    mobi: bool,
    pub reader: Option<reader::Reader>,
    /// The reader's settings (F12), set by the App.
    pub reader_options: reader::ReaderOptions,
    /// In a guide: the link chosen (an index into the document's jumps), and
    /// where the view was before each link followed, to go back to.
    jump: Option<usize>,
    jumps_back: Vec<(usize, Option<usize>)>,
    /// In hex, with the data inspector on (`I`): the byte the cursor is at.
    inspect: Option<usize>,
    /// A guide, once read, and the screen of it that is shown (see
    /// [`ng::Guide::screens`]); and the screen, the row and the link chosen
    /// before each link followed.
    guide_read: Option<Box<ng::Guide>>,
    guide_screen: usize,
    guide_back: Vec<(usize, usize, Option<usize>)>,
    /// In a Markdown file: where the view was before each link followed,
    /// with the file it left when the link led to another; and the folder
    /// of the first file, which a link never leaves (see `follow_md`).
    md_back: Vec<MdPlace>,
    md_root: Option<PathBuf>,
    /// The file is an executable, a library or an object (see `binaries`).
    exe: bool,
    /// The file is a certificate or a key (see `certs`); in DER, it has no
    /// text of its own.
    cert: bool,
    cert_der: bool,
    /// The runs of text of the file, found the first time the mode is asked.
    strings: Option<strings::Found>,
    /// The file is a torrent (see `torrent`): it has no text of its own.
    torrent: bool,
    /// The file is a song or a video (by its extension): a page of what it
    /// says of itself, and P plays it (docs/plans/players.md).
    media: Option<crate::players::Kind>,
    /// The file is an image (see `image`): its format, what its header says
    /// and its picture once decoded, and the decoding in another thread.
    image: Option<image::Format>,
    image_info: Option<image::Info>,
    picture: Option<image::Picture>,
    image_task: Option<ImageTask>,
    /// What of the picture shows (`+`, `-`, the arrows), and what the last
    /// frame drawn showed of it, which the keys start from.
    picture_view: image::View,
    picture_shown: Option<image::Shown>,
    /// Where the last frame drew the picture: its frame of cells, and the
    /// pixels of a cell (two to a cell, one over the other, in half blocks).
    picture_place: Option<PicturePlace>,
    /// A part of the picture being picked with the mouse: the cells where the
    /// drag began and where it is.
    picking: Option<((u16, u16), (u16, u16))>,
    /// The view shows a part picked with the mouse: a comic goes back to the
    /// whole page when the page turns.
    picked: bool,
    /// The panel of the comic page on the screen that shows (`]` and `[`),
    /// and the one to show once the page turned to arrives: its first
    /// (`true`) or its last.
    panel: Option<usize>,
    /// The panel read before a click showed the page whole: `]` and `[`
    /// go on from it.
    panel_left: Option<usize>,
    panel_wanted: Option<bool>,
    /// The whole image was asked for, to enlarge it: asked once.
    whole_image_asked: bool,
    /// An image of a book (see docs/plans/viewer-ebook-pictures.md): the one
    /// on the screen, and the one being read.
    book_picture: Option<BookPicture>,
    book_picture_read: Option<BookPictureRead>,
    inline: InlinePictures,
    /// A comic (see `comic`): its pages, and the one on the screen, whose
    /// picture is `picture`.
    comic: Option<comic::Comic>,
    /// `I` in a comic: its report is on the screen, in place of the pages.
    comic_report: bool,
    /// A PDF that needs a password: the app asks for it (see
    /// [`Viewer::take_password_request`]), and how many were tried.
    pdf_password: bool,
    pdf_tries: u8,
    /// Tab in a PDF: its contents, over the pages.
    pub pdf_contents: Option<table::SheetList>,
    /// The last jump in a PDF (contents, link, `g`): from which page to
    /// which; Backspace on that page goes back.
    pdf_back: Option<(usize, usize)>,
    /// The text of the pages of a PDF, read in the background (stage 5).
    pdf_texts: Option<pdf::texts::Texts>,
    /// The paragraphs a conversion cut are joined in a book (`J` turns it
    /// off), and how many were.
    join_paragraphs: bool,
    joined: usize,
    /// The font a book in pages is set in (`Y`).
    book_font: typeset::protocol::Font,
    /// A search in a PDF going through its pages, and the term searched.
    pdf_find: Option<PdfFind>,
    pdf_pattern: Option<Pattern>,
    /// The match on the screen: its page, and its characters in the page's
    /// text.
    pdf_hit: Option<(usize, usize, usize)>,
    /// `T`: the text of every page being read, then shown; the page to come
    /// back to.
    pdf_reading_text: Option<PdfTextRead>,
    pdf_text_back: Option<usize>,
    /// An EPUB in pages: the size of its type against the cells (`+` `-`).
    book_scale: f32,
    /// The comic is being read panel by panel (`]`, `[`, the grid): Space
    /// and PgUp follow the panels, even on a page shown whole before them.
    by_panels: bool,
    /// A grid the reader cut the pages into (`2`, `4`, `6` or `8`), in
    /// place of the panels found: it stays from page to page until `0`.
    grid: Option<u8>,
    /// Two pages of the comic side by side (stage 6), when they show so:
    /// `picture` is them joined.
    pair: Option<Pair>,
    /// The last frame a picture was drawn in, for whether two pages show.
    comic_area: Option<PicturePlace>,
    /// The frame or the sizes of the pages changed: whether two pages show,
    /// and which, is looked at again.
    comic_check: bool,
    /// A Linux package (see `linux_pkg`): its format, the report of its
    /// first phase (kept to render it again), and its second phase being read
    /// in another thread.
    linux_pkg: Option<linux_pkg::Format>,
    pkg: Option<linux_pkg::Package>,
    pkg_task: Option<PkgTask>,
    /// JSON, YAML or TOML: its format, and its tree when it could be read.
    tree_format: Option<tree::Format>,
    pub tree: Option<tree::Tree>,
    /// The row of the tree under the cursor.
    pub tree_cursor: usize,
    /// Only the start of the file is in `data`, since it opens as a table:
    /// the rest is read when the text or the hex is wanted (see `settle_text`).
    partial: bool,
    /// A search going over a window's file: the mode it was started in.
    seeking: Option<ViewMode>,
    /// What a search found past the lines counted so far: shown when the
    /// count gets there.
    awaited: Option<Hit>,
    /// The line a reload wants at the top, once the count gets there.
    wish: Option<usize>,
}

/// How often a log being followed is looked at.
#[cfg(not(test))]
const FOLLOW_EVERY: Duration = Duration::from_millis(500);
#[cfg(test)]
const FOLLOW_EVERY: Duration = Duration::ZERO;
/// The bytes at the end of a followed log compared to tell it only grew.
const FOLLOW_TAIL: u64 = 4096;

/// A log followed as it grows: with the screen at its last line, new lines
/// come in and the screen stays at the end (docs/plans/viewer-logs.md).
#[derive(Debug, Default, Clone)]
struct Follow {
    on: bool,
    last: Option<std::time::Instant>,
    /// The size of the file when it was last read, and its last bytes then.
    tail: Option<(u64, Vec<u8>)>,
    /// The top the follow put the screen at: a key that moved it stops it.
    top: usize,
    /// The file was rotated or rewritten: only R reads it again.
    rotated: bool,
}

/// Opens `path` again to read it, refusing what is no longer a regular file:
/// a FIFO put in its place would block the open, and so the screen, until
/// someone wrote to it. On Unix the open does not wait (`O_NONBLOCK`, which
/// changes nothing for a regular file), and the check is on what was opened.
/// A whole regular file, refused when it is over `max` bytes.
fn read_bounded(path: &Path, max: u64) -> Result<Vec<u8>, String> {
    let file = open_regular(path).map_err(|e| format!("Cannot read the file: {e}"))?;
    let mut data = Vec::new();
    file.take(max + 1)
        .read_to_end(&mut data)
        .map_err(|e| format!("Cannot read the file: {e}"))?;
    if data.len() as u64 > max {
        return Err(format!("Over {} MiB: too big to read", max >> 20));
    }
    Ok(data)
}

pub(crate) fn open_regular(path: &Path) -> io::Result<File> {
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(nix::libc::O_NONBLOCK);
    }
    let file = options.open(path)?;
    if !file.metadata()?.is_file() {
        return Err(io::Error::other("not a regular file"));
    }
    Ok(file)
}

/// The last [`FOLLOW_TAIL`] bytes of the first `size` of the file at `path`.
fn read_tail(path: &Path, size: u64) -> Option<Vec<u8>> {
    use std::io::{Seek, SeekFrom};
    let mut file = open_regular(path).ok()?;
    let from = size.saturating_sub(FOLLOW_TAIL);
    file.seek(SeekFrom::Start(from)).ok()?;
    let mut buf = Vec::new();
    file.take(size - from).read_to_end(&mut buf).ok()?;
    (buf.len() as u64 == size - from).then_some(buf)
}

/// The line filter in effect and the lines it kept, in order.
struct LineFilter {
    matcher: LineMatcher,
    rows: Vec<usize>,
}

/// A piece of a displayed line: text, its color and whether it is part of
/// the search match, and its modifiers (bold, italic...).
pub type Segment = (String, Option<Color>, bool, Modifier);

/// A displayed visual row: its line number (if first visual row and line numbers
/// are enabled) and its styled text segments.
#[derive(Debug, Clone, PartialEq)]
pub struct StyledRow {
    pub line_num: Option<usize>,
    pub segments: Vec<Segment>,
}

impl std::ops::Deref for StyledRow {
    type Target = [Segment];
    fn deref(&self) -> &Self::Target {
        &self.segments
    }
}

/// How a database's table is read: V keeps a window over a big one; Autoview,
/// which runs on whatever the cursor passes, reads only its start.
fn sqlite_loader(
    windowed: bool,
) -> fn(&Path, records::SqlitePart<'_>, Budget) -> Result<TableGrid, String> {
    if windowed {
        tabular_loader::load_sqlite_windowed
    } else {
        tabular_loader::load_sqlite
    }
}

/// The line of the text an entry of the contents leads to: that of its
/// place, or, when the place is an image's (the contents of a book of scans,
/// see [`epub::scanned_page`]), the line the image is on.
fn contents_line(md: &markdown::Doc, place: &str) -> Option<usize> {
    md.place(place).or_else(|| {
        epub::picture_index(place)?;
        md.jumps().iter().find(|j| &*j.to == place).map(|j| j.line)
    })
}

impl Viewer {
    /// Reads up to `load.limits.output` bytes of the file on disk. With V, a
    /// file that opens as a table is read only to [`TABLE_PEEK`] for now: the
    /// rest of its text is read if the text or the hex is wanted.
    pub fn open(path: PathBuf, load: LoadOptions) -> io::Result<Self> {
        let start = Start::read(&path, &load, &AtomicBool::new(false))?;
        Ok(Self::open_read(path, start, load))
    }

    /// The same from a start read elsewhere ([`Start::read`], in a thread
    /// when the folder is on a slow mount): nothing here waits for the
    /// first bytes of the file.
    pub fn open_read(path: PathBuf, start: Start, load: LoadOptions) -> Self {
        let mut v = Self::from_start(path, start, load);
        if matches!(v.note.as_deref(), Some(COMIC_ELSEWHERE | PDF_ELSEWHERE)) {
            v.note = None;
        }
        v.start_comic();
        v.start_book();
        v
    }

    fn from_start(path: PathBuf, start: Start, load: LoadOptions) -> Self {
        let Start {
            size,
            raw,
            window,
            peek,
            compressed,
        } = start;
        let limit = load.limits.output as u64;
        if window {
            return Self::open_window(path, size, raw, load);
        }
        let partial = peek && !compressed && (raw.len() as u64) < size.min(limit);
        let mut v = Viewer {
            on_disk: true,
            partial,
            ..Self::from_file(path, size, raw, load)
        };
        // An Office document or a binary bigger than the bytes read: from the
        // file.
        if v.no_source() && v.md.is_none() && v.cut && load.asked {
            v.note = None;
            if v.render_markdown() {
                v.mode = ViewMode::Rendered;
            }
        }
        // A song or a video: its page is read from the disk.
        if v.media.is_some() && v.md.is_none() && v.render_markdown() {
            v.mode = ViewMode::Rendered;
        }
        // Known now to be on disk: the report may promise the second phase.
        if v.pkg.is_some()
            && let Some(doc) = v.render_pkg()
        {
            v.md = Some(doc);
        }
        v.start_pkg_tail();
        v.start_image();
        v.load_table();
        v.settle_text();
        v
    }

    /// A file on disk seen through a window (see `text_window`): `head` is its
    /// start, and the rest is read as the screen gets there.
    fn open_window(path: PathBuf, size: u64, mut head: Vec<u8>, load: LoadOptions) -> Self {
        let stamp = records::file_stamp(&path);
        // The encoding, by a start that does not end in the middle of a
        // character.
        let found = charset::detect(whole_utf8(&head), load.fallback);
        // Only the whole lines are shown from the start; with none (one long
        // line), the window reads the first one.
        let whole = text_window::whole_lines(&head, found.charset);
        if whole > 0 {
            head.truncate(whole);
        } else {
            head.truncate(whole_utf8(&head).len());
        }
        let mut v = Self::from_file(
            path.clone(),
            size,
            head,
            LoadOptions {
                decompress: false,
                ..load
            },
        );
        v.load = load;
        v.reader_options = load.reader;
        let (lines, bidi) = match std::mem::take(&mut v.lines) {
            Text::Whole(lines) if whole > 0 => (lines, v.bidi.clone()),
            _ => (Lines::default(), Vec::new()),
        };
        v.bidi.clone_from(&bidi);
        let window = TextWindow::new(&path, size, stamp, v.charset, lines, bidi);
        v.lines = Text::Window(Box::new(window));
        // The colors and the rendered mode read the text from its start, but
        // those made line by line (patches, logs) hold anywhere.
        if !v.colors.as_ref().is_some_and(Highlighter::is_per_line) {
            v.colors = None;
            v.colors_on = false;
        }
        v.patch = None;
        v.md = None;
        v.md_file = false;
        if v.mode == ViewMode::Rendered {
            v.mode = ViewMode::Text;
        }
        v.cut = false;
        v.lines_cut = false;
        v.on_disk = true;
        v.load_table();
        v.fill_window();
        v
    }

    /// The colors of the text, by its name (`color_name`, or else `path`) or
    /// its contents. A patch gets its own, and its index when it is read whole.
    fn choose_colors(&mut self) {
        let target = self.color_name.clone().unwrap_or_else(|| self.path.clone());
        self.patch = None;
        self.patch_list = None;
        let special = target == Path::new(crate::highlight::GIT_STATUS)
            || target == Path::new(crate::highlight::ANSI);
        self.patch_file =
            !special && (patch::is_patch_name(&target) || patch::looks_like_patch(&self.lines));
        self.log_file = !special
            && !self.patch_file
            && (log::is_log_name(&target) || log::looks_like_log(&self.lines));
        self.ansi_removed = 0;
        // What a program wrote for a terminal (`ls --color`, a manual page):
        // its sequences never reach the screen as they came.
        let terminal = !special
            && !self.patch_file
            && !self.log_file
            && !self.windowed()
            && self.load.strip_ansi
            && (self.data.contains(&8) || self.data.windows(2).any(|w| w == b"\x1b["));
        if terminal {
            self.colors = self.log_colors(false);
        } else if self.patch_file {
            let index = (!self.windowed()).then(|| Arc::new(patch::index(&self.lines)));
            self.colors = patch::colors(index.clone());
            self.patch = index;
        } else if self.log_file {
            self.colors = self.log_colors(true);
        } else {
            self.colors = Highlighter::for_name(&target, &self.lines);
        }
    }

    /// A log read whole loses its ANSI sequences (their text colors are kept)
    /// and gets the level of each line; in a window, each line is colored by
    /// its own level.
    ///
    /// `levels` off: a text that is not a log, with ANSI sequences all the
    /// same, which gets their colors and nothing else.
    fn log_colors(&mut self, levels: bool) -> Option<Highlighter> {
        if self.windowed() {
            return log::colors(None, None);
        }
        let mut ansi = None;
        let decoded = charset::decode(&self.data, self.charset);
        if self.load.strip_ansi && log::has_terminal_codes(&decoded) {
            let stripped = log::strip_ansi(&decoded);
            let text = text_lines(&stripped.text, line_budget(self.load.limits.output));
            self.lines = text.lines.into();
            self.bidi = text.bidi;
            self.lines_cut = text.cut;
            self.ansi_removed = stripped.removed;
            self.refilter();
            ansi = stripped.colors.map(Arc::new);
        }
        if !levels {
            return log::terminal_colors(ansi);
        }
        let levels = Arc::new(log::levels(&self.lines));
        log::colors(Some(levels), ansi)
    }

    /// The ANSI sequences taken out of a log that were not a text color.
    pub fn ansi_removed(&self) -> usize {
        self.ansi_removed
    }

    /// A log is being followed: new lines come in at the end.
    pub fn following(&self) -> bool {
        self.follow.on
    }

    /// The screen at the last lines, as End leaves it.
    fn show_end(&mut self) {
        let page = self.page.max(1);
        if self.mode == ViewMode::Text && self.wrap {
            self.top = self.text_rows().saturating_sub(1);
            self.sub_top = 0;
        } else {
            self.top = self.line_count().saturating_sub(page);
        }
    }

    /// The last line is on the screen, and all of them are known.
    fn at_end(&self) -> bool {
        if self.follow.on {
            return self.top == self.follow.top;
        }
        self.mode == ViewMode::Text
            && !self.counting_lines()
            && self.top + self.page.max(1) >= self.text_rows()
    }

    /// Follows a log on disk while the screen is at its end: looks at the file
    /// every [`FOLLOW_EVERY`]; if it only grew (its old last bytes are the
    /// same), the new lines come in and the screen stays at the end. If it
    /// shrank or changed, it was rotated or rewritten: the header says so, and
    /// R reads it again. True if there is something new to show.
    fn follow_tick(&mut self) -> bool {
        let can = self.log_file
            && self.on_disk
            && self.mode == ViewMode::Text
            && self.compression.is_none()
            && self.behind.is_none()
            && !self.follow.rotated
            && (self.windowed() || !self.cut);
        if !can || !self.at_end() {
            let was = self.follow.on;
            let rotated = self.follow.rotated;
            self.follow = Follow {
                rotated,
                ..Follow::default()
            };
            return was;
        }
        // The lines a window is still counting: the screen goes with them.
        if self.follow.on {
            let before = self.top;
            self.show_end();
            self.follow.top = self.top;
            if self.top != before || self.counting_lines() {
                return true;
            }
        }
        if self.follow.last.is_some_and(|t| t.elapsed() < FOLLOW_EVERY) {
            return false;
        }
        self.follow.last = Some(std::time::Instant::now());
        let known = self.lines.window().map_or(self.size, TextWindow::size);
        let Some((size, tail)) = self.follow.tail.clone() else {
            self.follow.tail = read_tail(&self.path, known).map(|t| (known, t));
            self.follow.on = self.follow.tail.is_some();
            self.follow.top = self.top;
            return self.follow.on;
        };
        let Ok(now) = std::fs::metadata(&self.path).map(|m| m.len()) else {
            return false;
        };
        if now == size {
            return false;
        }
        let grew = now > size && read_tail(&self.path, size).as_deref() == Some(&tail[..]);
        if !grew {
            self.follow = Follow {
                rotated: true,
                ..Follow::default()
            };
            return true;
        }
        if let Some(w) = self.lines.window_mut() {
            w.grow(now, records::file_stamp(&self.path));
            self.size = now;
            if self.filter.is_some() {
                self.refilter();
            }
        } else {
            let keep = self.follow.clone();
            if self.reload().is_err() {
                return false;
            }
            self.follow = keep;
        }
        self.follow.tail = read_tail(&self.path, now).map(|t| (now, t));
        self.follow.on = true;
        self.show_end();
        self.follow.top = self.top;
        true
    }

    /// The summary of a patch for the header: `12 files, +340 −98`.
    pub fn patch_summary(&self) -> Option<String> {
        self.patch.as_ref().map(|ix| ix.summary())
    }

    /// Where the top of the screen is in a patch: `3/12 src/a.rs @@ 2/5`.
    pub fn patch_position(&self) -> Option<String> {
        let ix = self.patch.as_ref()?;
        let line = self.top_line();
        let file = ix.file_at(line)?;
        let name = patch::shown(&ix.files[file].name);
        let mut s = format!("{}/{} {name}", file + 1, ix.files.len());
        if let Some((hunk, hunks)) = ix.hunk_at(line) {
            s.push_str(&format!(" @@ {hunk}/{hunks}"));
        }
        Some(s)
    }

    /// `]` `[` (file) and `}` `{` (hunk) in a patch.
    fn patch_jump(&mut self, key: char) {
        let Some(ix) = self.patch.clone() else {
            self.note = Some("No file list in a patch this big".into());
            return;
        };
        let forward = matches!(key, ']' | '}');
        let line = self.top_line();
        let target = if matches!(key, ']' | '[') {
            patch::PatchIndex::next(ix.files.iter().map(|f| f.line), line, forward)
        } else {
            patch::PatchIndex::next(ix.hunks.iter().copied(), line, forward)
        };
        match target {
            Some(t) => {
                self.goto_line(t + 1);
                self.note = self.patch_position();
            }
            None => {
                let what = if matches!(key, ']' | '[') {
                    "file"
                } else {
                    "hunk"
                };
                let way = if forward { "next" } else { "previous" };
                self.note = Some(format!("No {way} {what}"));
            }
        }
    }

    /// Tab in a patch: the list of its files.
    fn open_patch_list(&mut self) {
        let Some(ix) = &self.patch else {
            self.note = Some("No file list in a patch this big".into());
            return;
        };
        if ix.files.is_empty() {
            self.note = Some("This patch has no files".into());
            return;
        }
        let current = ix.file_at(self.top_line()).unwrap_or(0);
        self.patch_list = Some(table::SheetList::new(&ix.names(), current));
    }

    /// The names in the patch's list and the file at the top of the screen.
    pub fn patch_list_names(&self) -> (Vec<String>, usize) {
        match self.patch.as_ref().filter(|_| self.patch_list.is_some()) {
            Some(ix) => (ix.names(), ix.file_at(self.top_line()).unwrap_or(0)),
            None => (Vec::new(), 0),
        }
    }

    /// A key in the patch's list of files, like one in the list of sheets.
    fn patch_list_key(&mut self, key: KeyEvent) {
        let (Some(list), Some(ix)) = (&mut self.patch_list, self.patch.clone()) else {
            self.patch_list = None;
            return;
        };
        let names = ix.names();
        let last = list.shown.len().saturating_sub(1);
        let page = self.page.max(1);
        let plain = !key
            .modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
        match key.code {
            KeyCode::Up => list.cursor = list.cursor.saturating_sub(1),
            KeyCode::Down => list.cursor = (list.cursor + 1).min(last),
            KeyCode::PageUp => list.cursor = list.cursor.saturating_sub(page),
            KeyCode::PageDown => list.cursor = (list.cursor + page).min(last),
            KeyCode::Home => list.cursor = 0,
            KeyCode::End => list.cursor = last,
            KeyCode::Backspace => list.pop(&names),
            KeyCode::Char(c) if plain => list.push(c, &names),
            KeyCode::Esc | KeyCode::Tab => self.patch_list = None,
            KeyCode::Enter => {
                let target = list.shown.get(list.cursor).map(|&f| ix.files[f].line);
                self.patch_list = None;
                if let Some(line) = target {
                    self.goto_line(line + 1);
                    self.note = self.patch_position();
                }
            }
            _ => {}
        }
    }

    /// The text is a window over a big file.
    pub fn windowed(&self) -> bool {
        self.lines.window().is_some()
    }

    /// The lines of a window are still being counted.
    pub fn counting_lines(&self) -> bool {
        self.lines.window().is_some_and(TextWindow::counting)
    }

    /// The file under the window is no longer the one that was opened, or a
    /// followed log was rotated.
    pub fn text_changed(&self) -> bool {
        self.lines.window().is_some_and(TextWindow::changed) || self.follow.rotated
    }

    /// Asks the window for what the screen shows and the lines around it.
    fn fill_window(&mut self) {
        if !self.windowed() {
            return;
        }
        let page = self.page.max(1);
        let changed = match self.mode {
            ViewMode::Text => {
                let rows = self.text_rows();
                let top = self.top.min(rows.saturating_sub(1));
                let from = top.saturating_sub(text_window::AROUND);
                let to = (top + text_window::AROUND).min(rows);
                let wanted: Vec<usize> = (from..to).map(|row| self.line_index(row)).collect();
                let screen = top - from..(top + page + 1).min(to) - from;
                let Some(w) = self.lines.window_mut() else {
                    return;
                };
                w.count_once();
                w.want(wanted, screen, top)
            }
            ViewMode::Hex => {
                let start = (self.top * HEX_WIDTH) as u64;
                let end = start + ((page + 1) * HEX_WIDTH) as u64;
                self.lines
                    .window_mut()
                    .is_some_and(|w| w.want_hex(start..end))
            }
            ViewMode::Dump => {
                let start = (self.top * DUMP_WIDTH) as u64;
                let end = start + ((page + 1) * DUMP_WIDTH) as u64;
                self.lines
                    .window_mut()
                    .is_some_and(|w| w.want_hex(start..end))
            }
            ViewMode::Strings
            | ViewMode::Table
            | ViewMode::Rendered
            | ViewMode::Tree
            | ViewMode::Image => false,
        };
        if changed {
            self.take_bidi();
        }
    }

    /// The bidi marks of the lines the window keeps now.
    fn take_bidi(&mut self) {
        if let Some(w) = self.lines.window() {
            self.bidi.clear();
            self.bidi.extend_from_slice(w.bidi());
        }
    }

    /// Looks at what the window's threads did: lines counted and read, the end
    /// of a search, what a filter found. True if there is something new to show.
    fn poll_text(&mut self) -> bool {
        let Some(w) = self.lines.window_mut() else {
            return false;
        };
        let mut new = w.poll();
        if new {
            self.take_bidi();
        }
        let Some(w) = self.lines.window_mut() else {
            return false;
        };
        // The search.
        let progress = w.searching();
        if let Some(found) = w.take_found() {
            new = true;
            let mode = self.seeking.take().unwrap_or(self.mode);
            self.note = None;
            match found {
                Some((line, start, end)) if mode == ViewMode::Text => {
                    self.awaited = Some(Hit {
                        mode,
                        line,
                        start,
                        end,
                    });
                }
                Some((_, start, end)) => {
                    let width = row_bytes(mode);
                    self.show(Hit {
                        mode,
                        line: start / width,
                        start,
                        end,
                    });
                }
                None => self.note = Some("Not found".into()),
            }
        } else if let Some(at) = progress
            && self
                .note
                .as_deref()
                .is_none_or(|n| n.starts_with(SEARCHING))
        {
            let what = if matches!(self.seeking, Some(ViewMode::Hex | ViewMode::Dump)) {
                format!("offset {at:X}")
            } else {
                format!("line {}", tabular_loader::thousands(at + 1))
            };
            self.note = Some(format!("{SEARCHING} {what} (Esc stops)"));
        }
        // A match past what was counted waits for the count, which goes on if
        // Esc had stopped it.
        if let Some(hit) = self.awaited {
            let known = self.lines.len();
            if hit.line < known {
                self.awaited = None;
                if self.line_kept(hit.line) {
                    self.show(hit);
                }
                new = true;
            } else if let Some(w) = self.lines.window_mut() {
                if w.counting() {
                    w.count();
                } else {
                    self.awaited = None;
                }
            }
        }
        // The filter.
        let state = match (&mut self.filter, self.lines.window_mut()) {
            (Some(f), Some(w)) => {
                let before = f.rows.len();
                let state = w.take_matches(&mut f.rows);
                new |= f.rows.len() != before;
                state.map(|state| (state, f.rows.len(), f.matcher.spec().text.clone()))
            }
            _ => None,
        };
        match state {
            Some((FilterState::Running(at), kept, _))
                if self
                    .note
                    .as_deref()
                    .is_none_or(|n| n.starts_with(FILTERING_TEXT)) =>
            {
                self.note = Some(format!(
                    "{FILTERING_TEXT} {} kept, at line {} (Esc stops)",
                    tabular_loader::thousands(kept),
                    tabular_loader::thousands(at + 1)
                ));
            }
            Some((FilterState::Done { .. }, 0, text)) => {
                new = true;
                self.filter = None;
                if let Some(w) = self.lines.window_mut() {
                    w.filter(None);
                }
                self.top = 0;
                self.note = Some(format!("No lines match \"{text}\": filter off"));
            }
            Some((FilterState::Done { capped }, kept, _)) => {
                new = true;
                let total = tabular_loader::thousands(self.lines.len());
                let kept = tabular_loader::thousands(kept);
                self.note = Some(if capped {
                    format!("Filter: the first {kept} lines that match")
                } else {
                    format!("Filter: {kept} of {total} lines")
                });
            }
            _ => {}
        }
        // A reload goes back to where it was.
        if let Some(line) = self.wish
            && self.mode == ViewMode::Text
            && self.filter.is_none()
        {
            let known = self.lines.len();
            if line < known || !self.counting_lines() {
                self.wish = None;
                self.top = line.min(known.saturating_sub(1));
                // A line asked for before it was counted (`goto_line`).
                if self
                    .note
                    .as_deref()
                    .is_some_and(|n| n.starts_with(GOING_TO_LINE))
                {
                    self.note = Some(format!("Line {} of {}", self.top + 1, known.max(1)));
                }
                new = true;
            }
        }
        self.fill_window();
        new
    }

    /// Reads the rest of the text, if only its start was read for a table
    /// and the text is what is shown now: the table did not open, or T or H
    /// left it. Not while the table is still being read.
    fn settle_text(&mut self) {
        if self.partial && self.mode != ViewMode::Table && self.table_task.is_none() {
            self.fill_text();
        }
    }

    /// Reads the file again up to the limit, for its text and hex, keeping the
    /// table and where the screen is.
    fn fill_text(&mut self) {
        self.partial = false;
        let read = File::open(&self.path).and_then(|file| {
            let size = file.metadata()?.len();
            let mut raw = Vec::new();
            file.take(self.load.limits.output as u64)
                .read_to_end(&mut raw)?;
            Ok((size, raw))
        });
        let (size, raw) = match read {
            Ok(read) => read,
            Err(e) => {
                self.note = Some(format!("Cannot read the text of the file: {e}"));
                return;
            }
        };
        let new = Self::from_file(self.path.clone(), size, raw, self.load);
        let charset = self.charset;
        self.size = size;
        self.data = new.data;
        self.lines = new.lines;
        self.bidi = new.bidi;
        self.charset = new.charset;
        self.colors = new.colors;
        self.colors_on = new.colors_on;
        self.compression = new.compression;
        self.cut = new.cut;
        self.binary = new.binary;
        self.lines_cut = new.lines_cut;
        self.problem = new.problem;
        self.md = new.md;
        self.md_file = new.md_file;
        self.notebook = new.notebook;
        self.office = new.office;
        self.guide = new.guide;
        self.epub = new.epub;
        self.fb2 = new.fb2;
        self.mobi = new.mobi;
        self.reader = new.reader;
        self.jump = None;
        self.jumps_back.clear();
        self.guide_read = new.guide_read;
        self.guide_screen = new.guide_screen;
        self.guide_back.clear();
        self.exe = new.exe;
        self.cert = new.cert;
        self.cert_der = new.cert_der;
        self.strings = None;
        self.torrent = new.torrent;
        self.media = new.media;
        self.linux_pkg = new.linux_pkg;
        self.pkg = new.pkg;
        self.patch = new.patch;
        self.patch_file = new.patch_file;
        self.log_file = new.log_file;
        self.ansi_removed = new.ansi_removed;
        if self.charset_manual {
            self.set_charset(charset);
        }
        self.refilter();
    }

    /// Only the start of the file was read, for the table: the header does
    /// not say the text is cut by the limit.
    pub fn partial(&self) -> bool {
        self.partial
    }

    /// Shows a tabular file as a table. Only for a file on disk: the loaders
    /// open it by its path, and a remote file or an archive entry has none
    /// here (the same path could even be another file on this machine).
    fn load_table(&mut self) {
        let path = self.path.clone();
        if !self.load.tables
            || !tabular_loader::is_tabular_candidate(&path)
            || self.compression.is_some()
            || self.problem.is_some()
        {
            return;
        }
        // Autoview runs on whatever the cursor passes over: a parser in C,
        // or one that builds the sheet whole, it reaches only where the
        // process that runs it is shut in.
        if !self.load.asked
            && !table_worker::client::shut_in()
            && let Some(left) = tabular_loader::left_to_v(&path)
        {
            if self.note.is_none() {
                self.note = Some(left.into());
            }
            return;
        }
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .map(|s| s.to_ascii_lowercase())
            .unwrap_or_default();
        let purpose = TableRead::Open {
            show: true,
            from: self.mode,
        };
        let windowed = self.load.in_background;
        let load_sqlite = sqlite_loader(windowed);
        self.read_table(purpose, move |budget| match ext.as_str() {
            "csv" | "tsv" | "tab" if windowed => {
                tabular_loader::load_csv_windowed(&path, None, budget)
            }
            "csv" | "tsv" | "tab" => tabular_loader::load_csv(&path, None, budget),
            "jsonl" | "ndjson" if windowed => tabular_loader::load_jsonl_windowed(&path, budget),
            "jsonl" | "ndjson" => tabular_loader::load_jsonl(&path, budget),
            "xlsx" | "ods" | "xls" | "xlsb" => tabular_loader::load_spreadsheet(&path, 0, budget),
            "dbf" if windowed => tabular_loader::load_dbf_windowed(&path, budget),
            "dbf" => tabular_loader::load_dbf(&path, budget),
            "sqlite" | "sqlite3" | "db" => load_sqlite(&path, records::SqlitePart::First, budget),
            "parquet" => tabular_loader::load_parquet(&path, budget),
            _ => Err("Not supported".to_string()),
        });
    }

    /// Reads a table, here or in another thread as the options say. Whatever was
    /// being read before is given up.
    fn read_table(
        &mut self,
        purpose: TableRead,
        work: impl FnOnce(Budget) -> Result<TableGrid, String> + Send + 'static,
    ) {
        self.table_task = None;
        // The window of the table on screen reads too: it waits, and goes on
        // if the new one cannot be read.
        if let Some(t) = &mut self.table {
            t.pause_window();
        }
        if self.load.in_background {
            if !reader_is_free() {
                self.note = Some(TABLE_BUSY.into());
                self.resume_window();
                return;
            }
            self.read_table_in_background(purpose, TABLE_FIRST_WAIT, work);
        } else {
            let result = crate::panic_guard::catch(|| work(self.table_budget()));
            self.finish_table(purpose, result, false);
        }
    }

    fn read_table_in_background(
        &mut self,
        purpose: TableRead,
        first_wait: Duration,
        work: impl FnOnce(Budget) -> Result<TableGrid, String> + Send + 'static,
    ) {
        let cancel = Arc::new(AtomicBool::new(false));
        let budget = self.table_budget().stopped_by(cancel.clone());
        let (tx, rx) = mpsc::channel();
        let running = RunningReader::new();
        std::thread::spawn(move || {
            let _running = running;
            let _ = tx.send(crate::panic_guard::catch(|| work(budget)));
        });
        // A table of ordinary size appears at once, with no text flashing first.
        match rx.recv_timeout(first_wait) {
            Ok(result) => self.finish_table(purpose, result, false),
            Err(_) => {
                self.note = Some(READING_TABLE.into());
                self.table_task = Some(TableTask {
                    rx,
                    stop: StopOnDrop(cancel),
                    purpose,
                });
            }
        }
    }

    /// Looks at what is being read in other threads: a table, or the window of
    /// a big text. True if there is something new to show.
    pub fn poll_table(&mut self) -> bool {
        let text = self.poll_text();
        let follow = self.follow_tick();
        let pkg = self.poll_pkg();
        let image = self.poll_image();
        let inline = self.poll_inline();
        let comic = self.poll_comic();
        let pdf = self.poll_pdf_text();
        self.poll_grid() || text || follow || pkg || image || inline || comic || pdf
    }

    fn poll_grid(&mut self) -> bool {
        let page = self.grid_rows();
        let window = self.table.as_mut().is_some_and(|t| t.poll_window(page));
        // The filter over the whole table ended: the note says what it found.
        if self.note.as_deref() == Some(FILTERING)
            && let Some(t) = &self.table
            && !t.filtering()
        {
            self.note = Some(format!(
                "Filter matched {} rows",
                tabular_loader::thousands(t.visible_row_count())
            ));
        }
        let Some(task) = &self.table_task else {
            return window;
        };
        match task.rx.try_recv() {
            Ok(result) => {
                let task = self.table_task.take().expect("just looked at it");
                self.finish_table(task.purpose, result, false);
                self.settle_text();
                true
            }
            Err(TryRecvError::Empty) => {
                // A key may have cleared the note.
                let again = self.note.is_none();
                if again {
                    self.note = Some(READING_TABLE.into());
                }
                again
            }
            Err(TryRecvError::Disconnected) => {
                self.table_task = None;
                self.note = Some("Table mode: the file could not be read".into());
                self.settle_text();
                true
            }
        }
    }

    /// A table, or the files of a package, being read in another thread.
    pub fn reading_table(&self) -> bool {
        self.table_task.is_some() || self.pkg_task.is_some() || self.image_task.is_some()
    }

    /// A table is being read, or its window is reading rows: the screen should
    /// look again soon.
    pub fn table_busy(&self) -> bool {
        self.comic_check
            || self.reading_table()
            || self.comic.as_ref().is_some_and(comic::Comic::busy)
            || self.pdf_find.is_some()
            || self.pdf_reading_text.is_some()
            || self.inline.task.is_some()
            || !self.inline.wanted.is_empty()
            || self.table.as_ref().is_some_and(TableGrid::window_working)
            || self.lines.window().is_some_and(TextWindow::working)
    }

    fn resume_window(&mut self) {
        if let Some(t) = &mut self.table {
            t.resume_window();
        }
    }

    /// Esc while a table is read: stops it, and shows what it has if it answers in
    /// time. If it does not, it is left behind to end on its own.
    fn stop_reading_table(&mut self) {
        self.stop_reading_pkg();
        let Some(task) = self.table_task.take() else {
            return;
        };
        task.stop.0.store(true, Ordering::Relaxed);
        match task.rx.recv_timeout(TABLE_STOP_WAIT) {
            Ok(result) => self.finish_table(task.purpose, result, true),
            Err(_) => self.note = Some(TABLE_STOPPED.into()),
        }
        self.settle_text();
    }

    /// Takes the result of a reading, from the user's stopping it or not.
    fn finish_table(
        &mut self,
        purpose: TableRead,
        result: Option<Result<TableGrid, String>>,
        stopped: bool,
    ) {
        let result = result.unwrap_or_else(|| Err("the file could not be read".into()));
        // A new table's window starts reading; the old one's goes on if there
        // is none.
        let result = result.map(|mut grid| {
            grid.resume_window();
            grid
        });
        if result.is_err() {
            self.resume_window();
        }
        // It was of the table being replaced.
        self.structure_view = None;
        self.record_view = None;
        if self.note.as_deref() == Some(READING_TABLE) {
            self.note = None;
        }
        // Nothing was read: what was on screen is better than an empty table.
        if let Ok(grid) = &result
            && grid.rows.is_empty()
            && grid.window.is_none()
            && (stopped || grid.headers.is_empty())
            && let Some(cut) = &grid.cut
        {
            self.note = Some(if stopped {
                TABLE_STOPPED.into()
            } else {
                format!("Table mode: {cut}")
            });
            self.resume_window();
            return;
        }
        match purpose {
            TableRead::Open { show, from } => match result {
                Ok(grid) => {
                    // Autoview's title has only the note to say it.
                    if self.note.is_none() {
                        self.note = grid.cut.clone();
                    }
                    self.table = Some(grid);
                    if show && self.mode == from {
                        self.mode = ViewMode::Table;
                    }
                }
                Err(e) if self.note.is_none() => self.note = Some(format!("Table mode: {e}")),
                Err(_) => {}
            },
            TableRead::Sheet => match result {
                Ok(grid) => self.table = Some(grid),
                Err(e) => self.note = Some(format!("Table mode: {e}")),
            },
            TableRead::Query { text, current } => match result {
                Ok(mut grid) => {
                    grid.query = Some(text);
                    grid.current_sheet = current;
                    let word = if grid.known_rows() == 1 {
                        "row"
                    } else {
                        "rows"
                    };
                    self.note = Some(format!("Query gave {} {word}", grid.total_text()));
                    self.table = Some(grid);
                }
                Err(e) if e == records::READS_ONLY => self.note = Some(e),
                Err(e) => self.note = Some(format!("SQL error: {e}")),
            },
        }
    }

    /// A table follows the same limits as the rest of the viewer.
    fn table_budget(&self) -> Budget {
        let budget = Budget::new(self.load.limits.time, self.load.limits.output as u64);
        if self.load.asked {
            budget
        } else {
            // Autoview: less memory for the process that reads apart, too.
            budget.with_memory(table_worker::client::AUTOVIEW_MEMORY)
        }
    }

    /// What a Batch reads to give what is on screen, whatever the screen's limits.
    pub fn batch_source(&self) -> Result<batch::Source, String> {
        match self.mode {
            ViewMode::Table => {
                let Some(t) = &self.table else {
                    return Err("No table to read".into());
                };
                // A mark is a place in the file, and the table is read again.
                if !t.marked.is_empty() && t.marked_stamp != self.table_stamp() {
                    return Err(
                        "The file changed after its records were marked: mark them again (M clears)"
                            .into(),
                    );
                }
                Ok(batch::Source::Table {
                    rows: self
                        .list
                        .as_ref()
                        .map(|l| l.opener.clone())
                        .or_else(|| self.result.as_ref().map(|r| r.opener())),
                    path: self.path.clone(),
                    sheet: t.current_sheet,
                    table: t.sheets.get(t.current_sheet).cloned(),
                    query: t.query.clone(),
                    filter: t.filter_expr.clone(),
                    unpacked: self.load.limits.output as u64,
                    marked: t.marked.clone(),
                })
            }
            ViewMode::Text => {
                let (text, total, cut) = self.batch_text()?;
                Ok(batch::Source::Text {
                    text,
                    total,
                    kept: self.filter.as_ref().map(|f| f.rows.clone()),
                    regex: self
                        .filter
                        .as_ref()
                        .and_then(|f| f.matcher.regex().cloned()),
                    cut,
                })
            }
            ViewMode::Image => Err("A picture has no lines or records for a Batch".into()),
            // The source's lines; the line filter is for the text mode.
            ViewMode::Rendered | ViewMode::Tree => Ok(batch::Source::Text {
                text: charset::decode(&self.data, self.charset).into_owned(),
                total: self.lines.len(),
                kept: None,
                regex: None,
                cut: self.truncated(),
            }),
            ViewMode::Hex | ViewMode::Dump | ViewMode::Strings => {
                Err("Batch works on text and tables (H)".into())
            }
        }
    }

    /// The text a Batch reads, how many of its lines, and whether it is not
    /// all of the file. Under a window the file is read here, up to the limit
    /// of the viewer: the Batch works on text in memory.
    fn batch_text(&self) -> Result<(String, usize, bool), String> {
        let Some(w) = self.lines.window() else {
            let text = charset::decode(&self.data, self.charset).into_owned();
            return Ok((text, self.lines.len(), self.truncated()));
        };
        let limit = self.load.limits.output as u64;
        let mut raw = Vec::new();
        File::open(&self.path)
            .and_then(|file| file.take(limit).read_to_end(&mut raw))
            .map_err(|e| format!("Cannot read the file: {e}"))?;
        let text = charset::decode(&raw, self.charset).into_owned();
        Ok((text, usize::MAX, w.size() > limit))
    }

    /// What says the table's file is the one read: the list of Alt+V
    /// does not change under its table.
    fn table_stamp(&self) -> records::Stamp {
        if self.list.is_some() || self.result.is_some() {
            return None;
        }
        records::file_stamp(&self.path)
    }

    /// `m` and Insert: marks or unmarks the record under the cursor, and goes
    /// to the next one.
    fn toggle_mark(&mut self) {
        let stamp = self.table_stamp();
        let rows = self.grid_rows();
        let Some(t) = &mut self.table else { return };
        let Some(row) = t.file_row(t.cursor_row) else {
            return;
        };
        if t.marked.is_empty() {
            t.marked_stamp = stamp;
        }
        if !t.marked.remove(&row) {
            t.marked.insert(row);
        }
        t.handle_key(KeyCode::Down, rows);
    }

    /// `[` and `]`: another sheet of a spreadsheet or table of a database.
    fn switch_sheet(&mut self, forward: bool) {
        let Some(t) = &self.table else { return };
        let count = t.sheets.len();
        if count < 2 {
            return;
        }
        let target = if forward {
            (t.current_sheet + 1) % count
        } else {
            (t.current_sheet + count - 1) % count
        };
        self.open_sheet(target);
    }

    /// Replaces the table with another sheet or table of the file. Stays where it
    /// is, saying why, if that one cannot be read.
    fn open_sheet(&mut self, target: usize) {
        let Some(t) = &self.table else { return };
        let path = self.path.clone();
        let table = t.sheets[target].clone();
        let load_sqlite = sqlite_loader(self.load.in_background);
        self.read_table(TableRead::Sheet, move |budget| {
            if tabular_loader::is_sqlite(&path) {
                load_sqlite(&path, records::SqlitePart::Table(&table), budget)
            } else {
                tabular_loader::load_spreadsheet(&path, target, budget)
            }
        });
    }

    /// Views the start of a file (`raw`, of `size` bytes in all), decompressed
    /// when it is a .gz/.xz/.zst/.bz2 and `load` says so.
    pub fn from_file(path: PathBuf, size: u64, raw: Vec<u8>, load: LoadOptions) -> Self {
        let mut cut = size > raw.len() as u64;
        let mut compression = None;
        let mut note = None;
        let mut problem = None;
        let mut failed = false;
        let mut data = raw;
        if let Some(kind) = load.decompress.then(|| decompress::sniff(&data)).flatten() {
            let d = decompress::decompress(&data, kind, load.limits);
            if d.data.is_empty() && d.note.is_some() {
                failed = true;
            } else {
                data = d.data;
                cut |= d.cut;
                compression = Some((kind, size));
            }
            note = d.note;
            // The decoder running out of input is expected when the read
            // limit cut the compressed file.
            if cut && !failed && note.as_deref() == Some(decompress::TRUNCATED) {
                note = None;
            }
            problem = note.as_deref().and_then(|n| problem_text(n, failed, d.cut));
            // V helps only if its own limit is enough. xz does not say what
            // it needs, so V is suggested and may refuse too.
            let v_can = d.needed.is_none_or(|n| n <= u64::from(VIEW_DICT));
            if load.limits.dict == AUTOVIEW_DICT
                && v_can
                && note.as_deref() == Some(decompress::memory_note(AUTOVIEW_DICT).as_str())
            {
                note = note.map(|n| format!("{n} (V to view)"));
            }
        }
        if note.is_none() && data.get(257..262) == Some(b"ustar") {
            note = Some(TAR_NOTE.into());
        }
        // The colors follow the name inside the compressed file.
        let name = compression.and_then(|(kind, _)| {
            let s = path.to_str()?.strip_suffix(kind.extension())?;
            Some(PathBuf::from(s.strip_suffix('.')?))
        });
        let found = charset::detect(&data, load.fallback);
        // A FictionBook says its encoding (`windows-1251`), and its text is
        // shown in it.
        let declared = (!found.binary && epub::fb2::is_fb2(name.as_deref().unwrap_or(&path)))
            .then(|| epub::fb2::declared_charset(&data))
            .flatten();
        let limit = load.limits.output;
        let charset = declared.unwrap_or(found.charset);
        let mut v = Self::build(
            path.clone(),
            size,
            data,
            charset,
            found.binary,
            limit,
            load.strip_ansi,
        );
        let shown_name = name.as_deref().unwrap_or(&path);
        v.notebook = jupyter::is_notebook(shown_name);
        v.office = (!failed).then(|| office::kind(shown_name)).flatten();
        v.guide = !failed && ng::is_guide(shown_name, &v.data);
        v.fb2 = !failed && epub::fb2::is_fb2(shown_name);
        v.mobi = !failed && epub::mobi::is_mobi(shown_name, &v.data);
        v.epub = !failed && (epub::is_epub(shown_name) || v.fb2 || v.mobi);
        v.exe = !failed && !v.guide && !v.epub && found.binary && binaries::is_binary(&v.data);
        v.linux_pkg = (!failed && !v.exe)
            .then(|| linux_pkg::detect(&v.data))
            .flatten();
        v.cert = !failed && !v.exe && v.linux_pkg.is_none() && certs::detect(shown_name, &v.data);
        // An Arch package is a tar, but its report is what helps.
        if v.linux_pkg.is_some() && note.as_deref() == Some(TAR_NOTE) {
            note = None;
        }
        v.cert_der = v.cert && found.binary;
        v.torrent = !failed
            && !v.exe
            && v.linux_pkg.is_none()
            && !v.cert
            && torrent::detect(shown_name, &v.data);
        v.media = (!failed)
            .then(|| crate::players::kind_of(shown_name.as_os_str()))
            .flatten();
        v.image =
            (!failed && found.binary && !v.exe && v.linux_pkg.is_none() && !v.cert && !v.torrent)
                .then(|| image::detect(&v.data))
                .flatten();
        v.md_file = !failed && !found.binary && (markdown::is_markdown(shown_name) || v.notebook);
        if let Some(name) = &name {
            v = v.colored_as(name);
        }

        if failed {
            // The raw bytes of a compressed file that gave nothing.
            v.mode = ViewMode::Hex;
            v.colors = None;
            v.colors_on = false;
        }
        v.load = load;
        v.reader_options = load.reader;
        v.compression = compression;
        v.cut = cut;
        v.note = note;
        // A PNG that a conversion of line ends broke opens as its bytes: the
        // note says what happened to it, which the bytes alone do not.
        if v.image.is_none()
            && !failed
            && let Some(why) = image::converted_as_text(&v.data)
        {
            v.note
                .get_or_insert_with(|| format!("{why}: showing its bytes"));
        }
        // A comic is read from its file, page by page (see `start_comic`).
        if load.asked && load.tables && comic::is_comic(&path) && v.note.is_none() {
            v.note = Some(COMIC_ELSEWHERE.into());
        }
        // So is a PDF, told by its first bytes (docs/plans/viewer-pdf.md).
        if load.asked && load.tables && pdf::pages::is_pdf(&v.data) && v.note.is_none() {
            v.note = Some(PDF_ELSEWHERE.into());
        }
        v.problem = problem;
        if v.render_markdown() {
            v.mode = ViewMode::Rendered;
        } else if v.linux_pkg.is_some() {
            // A package that could not be read: its bytes.
            v.mode = ViewMode::Hex;
        }
        v.tree_format = (!failed && !found.binary)
            .then(|| tree::format_of(shown_name))
            .flatten();
        if v.build_tree() {
            v.mode = ViewMode::Tree;
        }
        // An image all here is decoded from these bytes; one on disk with
        // only its start read, from the file (`open`).
        if !v.cut {
            v.start_image();
        }
        v
    }

    /// Starts decoding the image in another thread: from the bytes read when
    /// they are all of it, else from the file on disk. The picture arrives by
    /// itself (`poll_image`). Until then V shows the bytes, and Autoview an
    /// empty frame, so that the bytes do not flash by as the cursor passes
    /// over one image after another; if the picture never comes, the bytes
    /// are what is shown. Autoview decodes within smaller limits.
    fn start_image(&mut self) {
        if self.image.is_none() || self.picture.is_some() || self.image_task.is_some() {
            return;
        }
        // The terminal's graphics show every pixel of the screen: a larger
        // picture is kept for them than for half blocks.
        let keep = crate::graphics::on().then_some(image::KEEP_GRAPHICS);
        self.read_image(keep);
    }

    /// Reads the image in another thread, keeping a picture of at most
    /// `keep` pixels a side (`None`: what the limits of V or Autoview say).
    fn read_image(&mut self, keep: Option<u32>) {
        let autoview = !self.load.asked;
        let source = if !self.cut {
            image::Source::Bytes(self.data.clone())
        } else if self.on_disk && self.compression.is_none() {
            image::Source::File(self.path.clone())
        } else {
            self.note.get_or_insert_with(|| {
                "Too big to read as an image here: showing its bytes".into()
            });
            return;
        };
        let within = if autoview {
            image::AUTOVIEW
        } else {
            image::VIEW
        };
        let limits = image::Limits {
            keep: keep.unwrap_or(within.keep),
            ..within
        };
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        std::thread::spawn(move || {
            let _ = tx.send(image::read(source, limits, &flag));
        });
        self.note = Some(READING_IMAGE.into());
        if autoview {
            self.mode = ViewMode::Image;
        }
        self.image_task = Some(ImageTask {
            rx,
            cover: false,
            _stop: StopOnDrop(stop),
        });
    }

    /// Looks at the image being decoded. True if there is something new to
    /// show.
    fn poll_image(&mut self) -> bool {
        let Some(task) = &self.image_task else {
            return false;
        };
        let result = match task.rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => {
                // A key may have cleared the note.
                let again = self.note.is_none();
                if again {
                    self.note = Some(READING_IMAGE.into());
                }
                return again;
            }
            Err(TryRecvError::Disconnected) => None,
        };
        let cover = self.image_task.take().is_some_and(|t| t.cover);
        if self.note.as_deref() == Some(READING_IMAGE) {
            self.note = None;
        }
        // The cover of a comic that cannot show: its bytes, and why.
        if cover && !matches!(result, Some(Ok(_))) {
            self.note = Some(match result {
                Some(Err(why))
                    if why.ends_with(comic::COVER_IN_V) || why.ends_with(pdf::pages::PDF_IN_V) =>
                {
                    why
                }
                Some(Err(why)) => format!("{why}: showing its bytes"),
                _ => "Could not read the cover: showing its bytes".into(),
            });
            self.mode = ViewMode::Hex;
            return true;
        }
        if let Some(read) = self.book_picture_read.take() {
            self.book_picture_arrived(read, result);
            return true;
        }
        match result {
            Some(Ok((info, picture))) => {
                self.image_info = Some(info);
                self.picture = Some(picture);
                // The picture takes the screen only from the bytes it opened
                // in: a mode chosen meanwhile stays.
                if self.mode == ViewMode::Hex {
                    self.mode = ViewMode::Image;
                    self.top = 0;
                    self.left = 0;
                }
            }
            Some(Err(why)) => self.note = Some(format!("{why}: showing its bytes")),
            None => self.note = Some("Could not read this image: showing its bytes".into()),
        }
        // Autoview was waiting on an empty frame: back to the bytes.
        if self.picture.is_none() && self.mode == ViewMode::Image {
            self.mode = ViewMode::Hex;
        }
        true
    }

    /// Autoview's part of `poll_table`: only the image being decoded. True if
    /// there is something new to show.
    pub fn poll_picture(&mut self) -> bool {
        self.poll_image()
    }

    /// An image is being decoded: the screen should look again soon.
    pub fn reading_picture(&self) -> bool {
        self.image_task.is_some()
    }

    /// What of the picture shows, for the screen to draw.
    pub fn picture_view(&self) -> image::View {
        self.picture_view
    }

    /// What the frame just drawn shows of the picture. The point in the
    /// middle comes back kept inside the picture, so the arrows never leave
    /// it and never need more presses to come back.
    pub fn set_picture_shown(&mut self, shown: Option<image::Shown>) {
        if let Some(s) = shown {
            self.picture_view.center = s.center;
        }
        self.picture_shown = shown;
    }

    /// How large the picture is on the screen when it is not fitted whole:
    /// pixels of the screen (half a cell, in half blocks) for each of the
    /// image, in percent.
    /// What the frame just drawn showed of the picture.
    #[cfg(test)]
    pub fn picture_shown(&self) -> Option<image::Shown> {
        self.picture_shown
    }

    #[cfg(test)]
    pub fn picture_place(&self) -> Option<PicturePlace> {
        self.picture_place
    }

    /// Where the frame just drawn placed the picture.
    pub fn set_picture_place(&mut self, place: Option<PicturePlace>) {
        self.picture_place = place;
        if self.comic.is_some()
            && let Some(p) = place
            && self.comic_area != Some(p)
        {
            self.comic_area = Some(p);
            self.comic_check = true;
            self.ask_book_page();
        }
        // The pages of a comic are made the size they show at as they are
        // read, with the terminal's graphics (half blocks keep them small).
        if let (Some(c), Some(p)) = (&mut self.comic, place)
            && crate::graphics::on()
        {
            c.set_screen(Some(((p.area.2, p.area.3), p.cell)));
        }
    }

    /// A picture is on the screen, and a part of it may be picked with the
    /// mouse.
    pub fn can_pick(&self) -> bool {
        self.mode == ViewMode::Image
            && self.picture.is_some()
            && self.picture_shown.is_some()
            && self.picture_place.is_some()
    }

    /// The left button went down over the picture, at the cell `at`.
    pub fn pick_start(&mut self, at: (u16, u16)) {
        if self.can_pick() {
            self.picking = Some((at, at));
        }
    }

    /// The drag went on to the cell `at`.
    pub fn pick_move(&mut self, at: (u16, u16)) {
        if let Some((_, to)) = &mut self.picking {
            *to = at;
        }
    }

    /// The part being picked, in cells of the screen (column, row, width,
    /// height), for the screen to draw its border; none for a click.
    pub fn picking(&self) -> Option<(u16, u16, u16, u16)> {
        let (a, b) = self.picking?;
        (a != b).then(|| {
            let (x, y) = (a.0.min(b.0), a.1.min(b.1));
            (x, y, a.0.max(b.0) - x + 1, a.1.max(b.1) - y + 1)
        })
    }

    /// The button came up: a drag over a cell or more shows the part picked
    /// as large as it fits; a click, the whole picture.
    pub fn pick_end(&mut self) {
        let Some((a, b)) = self.picking.take() else {
            return;
        };
        let (Some(shown), Some(place), Some(picture)) = (
            self.picture_shown,
            self.picture_place,
            self.picture.as_ref(),
        ) else {
            return;
        };
        if a == b {
            // A link of a PDF or a book under the click: where it leads.
            if self.is_pdf() || self.is_book_pages() {
                let (ax, ay, aw, ah) = place.area;
                let (cw, ch) = (f64::from(place.cell.0), f64::from(place.cell.1));
                let frame = (
                    u32::from(aw) * u32::from(place.cell.0),
                    u32::from(ah) * u32::from(place.cell.1),
                );
                let at = (
                    (f64::from(a.0) - f64::from(ax) + 0.5) * cw,
                    (f64::from(a.1) - f64::from(ay) + 0.5) * ch,
                );
                let point = image::picture_point(&shown, frame, at);
                if let Some(to) = picture.link_at(point).cloned() {
                    self.follow_link(to);
                    return;
                }
            }
            if self.picture_view.enlarged() {
                self.picture_view = image::View::default();
                self.picked = false;
                // The page whole for a look: `]`, and Space while reading by
                // panels, go on from this panel.
                self.panel_left = self.panel.take().or(self.panel_left);
            }
            return;
        }
        let (ax, ay, aw, ah) = place.area;
        let (cw, ch) = (f64::from(place.cell.0), f64::from(place.cell.1));
        let frame = (
            u32::from(aw) * u32::from(place.cell.0),
            u32::from(ah) * u32::from(place.cell.1),
        );
        // The cells picked whole: from the corner of the first to the far
        // corner of the last.
        let corner = |col: u16, row: u16, far: bool| {
            let add = if far { 1.0 } else { 0.0 };
            (
                (f64::from(col) - f64::from(ax) + add) * cw,
                (f64::from(row) - f64::from(ay) + add) * ch,
            )
        };
        let from = corner(a.0.min(b.0), a.1.min(b.1), false);
        let to = corner(a.0.max(b.0), a.1.max(b.1), true);
        let from = image::picture_point(&shown, frame, from);
        let to = image::picture_point(&shown, frame, to);
        self.picture_view = image::framing(from, to, picture.original(), frame, shown.fit);
        self.picked = self.picture_view.enlarged();
        self.panel = None;
        self.panel_left = None;
        self.by_panels = false;
        if self.picked {
            self.want_whole_image();
        }
    }

    pub fn picture_zoom(&self) -> Option<u32> {
        if !self.picture_view.enlarged() {
            return None;
        }
        self.picture_shown.map(|s| (s.scale * 100.0).round() as u32)
    }

    /// To enlarge a picture that is a smaller copy of the image, the whole
    /// image is read, once: it arrives by itself and takes its place.
    fn want_whole_image(&mut self) {
        // Two pages: joined again, as large as they were read.
        if self.pair.is_some() {
            if !self.whole_image_asked {
                self.whole_image_asked = true;
                self.join_pair();
            }
            return;
        }
        let reduced = self.picture.as_ref().is_some_and(image::Picture::reduced);
        if reduced && !self.whole_image_asked && self.image_task.is_none() {
            self.whole_image_asked = true;
            if let Some(c) = &mut self.comic {
                let current = c.current;
                c.read(current, image::MAX_SIDE, true);
                return;
            }
            match self.book_picture.as_ref().map(|b| b.index) {
                Some(index) => self.read_book_picture(index, None, true),
                None => self.read_image(Some(image::MAX_SIDE)),
            }
        }
    }

    /// The image of a book on the screen: its number among the images of
    /// the book (from 1), how many there are, and the part of the book it is.
    pub fn book_picture(&self) -> Option<(usize, usize, &str)> {
        let b = self.book_picture.as_ref()?;
        let total = self.reader.as_ref().map_or(0, |r| r.pictures.len());
        Some((b.index + 1, total, &b.name))
    }

    /// A in a book: the first image whose line is on the screen.
    fn open_page_picture(&mut self) {
        let Some(md) = &self.md else { return };
        let (top, end) = (self.top, self.top + self.page.max(1));
        let first = md
            .jumps()
            .iter()
            .filter(|j| (top..end).contains(&md.row_of(j.line, j.start)))
            .find_map(|j| epub::picture_index(&j.to));
        match first {
            Some(index) => self.read_book_picture(index, None, false),
            None => self.note = Some("No pictures on this page".into()),
        }
    }

    /// Reads image `index` of the book in another thread: the part of the
    /// package its address names, and nothing else, within the limits of a
    /// part of a book and of an image. It arrives by itself (`poll_image`).
    /// `walk` is the way `]` or `[` was going; `whole` asks for every pixel,
    /// to enlarge the image already on the screen.
    fn read_book_picture(&mut self, index: usize, walk: Option<bool>, whole: bool) {
        let at = self
            .reader
            .as_ref()
            .and_then(|r| r.pictures.get(index).cloned());
        // The part of an EPUB, or the file embedded in a FictionBook.
        let (part, embedded) = match at {
            Some(epub::PictureAt::Part(part)) => (part, false),
            Some(epub::PictureAt::Binary(id)) => (id, true),
            Some(epub::PictureAt::Outside) => {
                let why = "This picture is on the internet: not fetched".into();
                return self.book_picture_refused(index, walk, why);
            }
            Some(epub::PictureAt::Inline) => {
                let why = "This picture is inside the page: not shown".into();
                return self.book_picture_refused(index, walk, why);
            }
            Some(epub::PictureAt::Nowhere) | None => {
                let why = "The book has no such picture".into();
                return self.book_picture_refused(index, walk, why);
            }
        };
        let Some(book) = self.book_source() else {
            self.note = Some("Too big to read its pictures here".into());
            return;
        };
        let limits = self.book_limits();
        let keep = if whole {
            image::MAX_SIDE
        } else if crate::graphics::on() {
            image::KEEP_GRAPHICS
        } else {
            image::VIEW.keep
        };
        let image_limits = image::Limits {
            keep,
            ..image::VIEW
        };
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let name = part.clone();
        std::thread::spawn(move || {
            let result = match book_picture_bytes(&book, limits, &part, embedded) {
                Ok(bytes) if image::detect(&bytes).is_none() => Some(Err(not_a_picture(&bytes))),
                Ok(bytes) => image::read(image::Source::Bytes(bytes), image_limits, &flag),
                Err(why) => Some(Err(why)),
            };
            let _ = tx.send(result);
        });
        self.note = Some(READING_IMAGE.into());
        self.image_task = Some(ImageTask {
            rx,
            cover: false,
            _stop: StopOnDrop(stop),
        });
        self.book_picture_read = Some(BookPictureRead {
            index,
            name,
            walk,
            whole,
        });
    }

    /// Where the bytes of the book are, to read an image of it: the file
    /// when it is at hand, with no copy of the book; else the bytes read,
    /// when they are all of it, kept once. `None` for a book only partly here.
    fn book_source(&mut self) -> Option<BookSource> {
        if self.on_disk && self.compression.is_none() {
            return Some(BookSource::File(self.path.clone()));
        }
        if self.cut {
            return None;
        }
        let data = &self.data;
        let bytes = self
            .inline
            .book
            .get_or_insert_with(|| Arc::new(data.clone()));
        Some(BookSource::Bytes(bytes.clone()))
    }

    /// The images of the book that are on the screen, inside the lines and
    /// as figures, those of the lines first. Only in the book to read, laid
    /// out for a terminal that draws pictures.
    pub fn pictures_on_screen(&self) -> Vec<PagePicture> {
        let (Some(md), Some(r)) = (&self.md, &self.reader) else {
            return Vec::new();
        };
        if !self.reading() || self.inline.cell.is_none() {
            return Vec::new();
        }
        let (top, end) = (self.top, self.top + self.page.max(1));
        let margin = self.doc_margin();
        let jumps = md.jumps();
        let first = jumps.partition_point(|j| md.row_of(j.line, j.start) < top);
        let mut out: Vec<PagePicture> = jumps[first..]
            .iter()
            .map(|j| (j, md.row_of(j.line, j.start)))
            .take_while(|&(_, row)| row < end)
            .filter_map(|(j, row)| {
                let index = epub::picture_index(&j.to)?;
                let cells = r.picture_cells.get(index).copied().flatten()?;
                // Not one scrolled sideways out of its place.
                let col = (margin + md.column_of(row, j.line, j.start)).checked_sub(self.left)?;
                (j.end - j.start == usize::from(cells)).then_some(PagePicture {
                    index,
                    row: row - top,
                    col,
                    cols: cells,
                    rows: 1,
                    first: 0,
                    shown: 1,
                })
            })
            .collect();
        // The figures: the rows of each that are on the screen.
        let placed = md.figures_placed();
        let from = placed.partition_point(|p| p.row + p.rows <= top);
        for p in placed[from..].iter().take_while(|p| p.row < end) {
            let Some(index) = epub::picture_index(&p.to) else {
                continue;
            };
            let Some(col) = (margin + p.col).checked_sub(self.left) else {
                continue;
            };
            out.push(PagePicture {
                index,
                row: p.row.max(top) - top,
                col,
                cols: p.cols as u16,
                rows: p.rows as u16,
                first: top.saturating_sub(p.row) as u16,
                shown: ((p.row + p.rows).min(end) - p.row.max(top)) as u16,
            });
        }
        out
    }

    /// The color of the text of the book on the screen, when it is known:
    /// the images inside the lines that are ink on paper are drawn in it.
    /// Another color (another theme) has them read again.
    pub fn set_picture_ink(&mut self, ink: Option<[u8; 3]>) {
        if self.inline.ink != ink {
            self.inline.ink = ink;
            // Only those inside a line are ever inked.
            let before = self.inline.ready.len();
            self.inline.ready.retain(|_, p| !p.line);
            if self.inline.ready.len() != before {
                self.inline.bytes = self.inline.ready.values().map(|p| p.rgba.len()).sum();
            }
        }
    }

    /// Image `index` of the book as it shows in the page, in `cells`
    /// columns and rows, if it is decoded. One that is not, or is decoded
    /// for other cells (the page was laid out again), is asked for, and
    /// arrives by itself (`poll_inline`); one that cannot be shown is never
    /// there.
    pub fn page_picture(&mut self, index: usize, cells: (u16, u16)) -> Option<&InlinePicture> {
        let inline = &mut self.inline;
        let size = inline.cell.map(|cell| {
            (
                u32::from(cells.0) * u32::from(cell.0),
                u32::from(cells.1) * u32::from(cell.1),
            )
        });
        let fits = inline
            .ready
            .get(&index)
            .is_some_and(|p| Some(p.size) == size);
        if !fits {
            let reading = inline.task.as_ref().is_some_and(|t| t.0 == index);
            if !reading
                && !inline.failed.contains(&index)
                && !inline.wanted.iter().any(|w| w.0 == index)
                && inline.wanted.len() < INLINE_WANTED
            {
                inline.wanted.push((index, cells.0, cells.1));
            }
            return None;
        }
        inline.frame += 1;
        let frame = inline.frame;
        let picture = inline.ready.get_mut(&index)?;
        picture.used = frame;
        Some(picture)
    }

    /// Looks at the image of a line being read, keeps it, and starts on the
    /// next one the screen asked for. True if there is something new to show.
    fn poll_inline(&mut self) -> bool {
        let mut new = false;
        if let Some((index, rx, _)) = &self.inline.task {
            let index = *index;
            match rx.try_recv() {
                Err(TryRecvError::Empty) => return false,
                Ok(Some(picture)) => {
                    self.keep_inline(index, picture);
                    new = true;
                }
                Ok(None) | Err(TryRecvError::Disconnected) => {
                    self.inline.failed.insert(index);
                    new = true;
                }
            }
            self.inline.task = None;
        }
        while self.inline.task.is_none() && !self.inline.wanted.is_empty() {
            let (index, cols, rows) = self.inline.wanted.remove(0);
            self.read_inline(index, (cols, rows));
        }
        new
    }

    /// Keeps a decoded image of a line, letting go of those not drawn for
    /// the longest when they are too many bytes.
    fn keep_inline(&mut self, index: usize, mut picture: InlinePicture) {
        let inline = &mut self.inline;
        inline.frame += 1;
        picture.used = inline.frame;
        inline.bytes += picture.rgba.len();
        if let Some(old) = inline.ready.insert(index, picture) {
            inline.bytes -= old.rgba.len();
        }
        while inline.bytes > INLINE_BYTES && inline.ready.len() > 1 {
            let Some(oldest) = inline
                .ready
                .iter()
                .filter(|(i, _)| **i != index)
                .min_by_key(|(_, p)| p.used)
                .map(|(i, _)| *i)
            else {
                break;
            };
            if let Some(old) = inline.ready.remove(&oldest) {
                inline.bytes -= old.rgba.len();
            }
        }
    }

    /// Reads image `index` of the book in another thread, for its place in
    /// the page: the `cells` the page reserved for it, in pixels. One inside
    /// a line was said to be small by its header, and is not read if it is
    /// not; a figure is read within the limits of Autoview for an image.
    fn read_inline(&mut self, index: usize, cells: (u16, u16)) {
        let at = self
            .reader
            .as_ref()
            .and_then(|r| r.pictures.get(index).cloned());
        let (part, embedded) = match at {
            Some(epub::PictureAt::Part(part)) => (part, false),
            Some(epub::PictureAt::Binary(id)) => (id, true),
            _ => {
                self.inline.failed.insert(index);
                return;
            }
        };
        let (Some(cell), Some(book)) = (self.inline.cell, self.book_source()) else {
            self.inline.failed.insert(index);
            return;
        };
        let limits = self.book_limits();
        let frame = (
            u32::from(cells.0) * u32::from(cell.0),
            u32::from(cells.1) * u32::from(cell.1),
        );
        let (within, grow) = if cells.1 == 1 {
            let small = image::Limits {
                pixels: INLINE_PIXELS,
                ..image::AUTOVIEW
            };
            (small, 2.0)
        } else {
            (image::AUTOVIEW, markdown::FIGURE_GROW)
        };
        // An image inside a line is kept as it is in the book, small as it
        // is: what it is (ink on paper or not) is told from its own pixels,
        // not from those of a smaller copy, where thin strokes fade to gray.
        let keep = if cells.1 == 1 {
            INLINE_KEEP
        } else {
            frame.0.max(frame.1).max(1)
        };
        let image_limits = image::Limits { keep, ..within };
        let line = cells.1 == 1;
        let ink = self.inline.ink.filter(|_| line);
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        std::thread::spawn(move || {
            let picture = book_picture_bytes(&book, limits, &part, embedded)
                .ok()
                .and_then(|bytes| image::read(image::Source::Bytes(bytes), image_limits, &flag))
                .and_then(Result::ok)
                .map(|(_, picture)| InlinePicture {
                    key: picture.serial().max(1),
                    // Ink on paper, inside a line: in the color of the text.
                    rgba: match ink.filter(|_| picture.is_ink()) {
                        Some(ink) => picture.boxed_ink(frame, grow, ink),
                        None => picture.boxed(frame, grow),
                    },
                    size: frame,
                    used: 0,
                    line,
                });
            let _ = tx.send(picture);
        });
        self.inline.task = Some((index, rx, StopOnDrop(stop)));
    }

    /// The image of a book that was being read: it takes the screen, or the
    /// note says why not. The whole image, read to enlarge one, takes its
    /// place; if it does not come, the smaller one stays.
    fn book_picture_arrived(
        &mut self,
        read: BookPictureRead,
        result: Option<Result<(image::Info, image::Picture), String>>,
    ) {
        match result {
            Some(Ok((info, picture))) => {
                if !read.whole {
                    self.picture_view = image::View::default();
                    self.picture_shown = None;
                    self.whole_image_asked = false;
                    // A small one, with the terminal's graphics, which never
                    // enlarge a picture by themselves: as many whole times
                    // larger as fits, so it is not a speck on the screen.
                    if let Some(times) = self.small_picture_times(picture.original()) {
                        self.picture_view.scale = Some(times);
                    }
                }
                let back = match self.book_picture.take() {
                    Some(b) => b.back,
                    None => (self.mode, self.top, self.left),
                };
                self.book_picture = Some(BookPicture {
                    index: read.index,
                    name: read.name,
                    back,
                });
                self.image_info = Some(info);
                self.picture = Some(picture);
                self.mode = ViewMode::Image;
            }
            _ if read.whole => {}
            Some(Err(why)) => self.book_picture_refused(read.index, read.walk, why),
            None => {
                let why = "This picture of the book cannot be read".into();
                self.book_picture_refused(read.index, read.walk, why);
            }
        }
    }

    /// How many times larger an image of a book of `size` pixels opens: for
    /// one that fits at least four times in the screen each way, the most
    /// whole times that fit, up to eight. `None` for any other, and where the
    /// size of the screen in pixels is not known (in half blocks a small
    /// picture grows by itself).
    fn small_picture_times(&self, size: (u32, u32)) -> Option<f64> {
        let cell = crate::graphics::cell()?;
        let frame = (
            self.width as u32 * u32::from(cell.0),
            self.page as u32 * u32::from(cell.1),
        );
        if size.0 == 0 || size.1 == 0 {
            return None;
        }
        let times = (frame.0 / size.0).min(frame.1 / size.1);
        (times >= 4).then(|| f64::from(times.min(8)))
    }

    /// Image `index` of the book cannot be shown: `]` and `[` go on to the
    /// next one their way; otherwise the note says why.
    fn book_picture_refused(&mut self, index: usize, walk: Option<bool>, why: String) {
        match walk {
            Some(forward) => self.walk_book_pictures(index, forward, Some(why)),
            None => self.note = Some(why),
        }
    }

    /// `]` and `[` on an image of a book: the next or the previous image
    /// that is a part of the book, from `index`. With none that way, the note
    /// says why the last one tried did not show (`why`), or that this is the
    /// last one.
    fn walk_book_pictures(&mut self, index: usize, forward: bool, why: Option<String>) {
        let pictures = self.reader.as_ref().map_or(&[][..], |r| &r.pictures);
        let is_part = |i: &usize| {
            matches!(
                pictures.get(*i),
                Some(epub::PictureAt::Part(_) | epub::PictureAt::Binary(_))
            )
        };
        let next = if forward {
            (index + 1..pictures.len()).find(is_part)
        } else {
            (0..index.min(pictures.len())).rev().find(is_part)
        };
        match next {
            Some(next) => self.read_book_picture(next, Some(forward), false),
            None => {
                let edge = if forward {
                    "The last picture of the book"
                } else {
                    "The first picture of the book"
                };
                self.note = Some(why.unwrap_or_else(|| edge.into()));
            }
        }
    }

    /// Esc on an image of a book: back to the book, where it was. The image
    /// is let go, and one being read is left behind.
    fn close_book_picture(&mut self) {
        let Some(b) = self.book_picture.take() else {
            return;
        };
        self.image_task = None;
        self.book_picture_read = None;
        self.picture = None;
        self.image_info = None;
        self.picture_shown = None;
        self.picture_view = image::View::default();
        self.whole_image_asked = false;
        (self.mode, self.top, self.left) = b.back;
        self.note = None;
    }

    /// A key on an image of a book: Esc goes back to the book, `]`, `[` and
    /// Space go to the next and the previous image of the book, and the keys
    /// of a picture do what they do. No other key does anything: the views
    /// of the file would show the book, not the image.
    fn book_picture_key(&mut self, key: KeyEvent) {
        let plain = !key
            .modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
        let index = self.book_picture.as_ref().map_or(0, |b| b.index);
        match key.code {
            KeyCode::Esc => self.close_book_picture(),
            KeyCode::Char(']' | ' ') if plain => self.walk_book_pictures(index, true, None),
            KeyCode::Char('[') if plain => self.walk_book_pictures(index, false, None),
            _ => {
                if self.picture_key(key).is_none() && matches!(key.code, KeyCode::Char(_)) {
                    self.note = Some("Esc goes back to the book".into());
                }
            }
        }
    }

    /// With V, a comic on this disk is read page by page: what it is inside
    /// comes from its first bytes (docs/plans/viewer-comics.md).
    fn start_comic(&mut self) {
        // Autoview: the cover, as a picture.
        if !self.load.asked {
            self.start_cover();
            return;
        }
        if !(self.load.asked && self.load.tables && self.on_disk) || self.compression.is_some() {
            return;
        }
        // A PDF, by its first bytes, whatever its name: drawn page by page
        // in a process apart (docs/plans/viewer-pdf.md).
        if pdf::pages::is_pdf(&self.data) {
            self.start_pdf(String::new());
            return;
        }
        if !comic::is_comic(&self.path) {
            return;
        }
        let Ok(head) = comic::head(&self.path) else {
            return;
        };
        let why = match comic::container(&head) {
            Some(
                container @ (comic::Container::Zip
                | comic::Container::SevenZ
                | comic::Container::Tar),
            ) => {
                let kind = match container {
                    comic::Container::SevenZ => crate::archive::Kind::SevenZ,
                    comic::Container::Tar => crate::archive::Kind::Tar,
                    _ => crate::archive::Kind::Zip,
                };
                let source = comic::Source::Archive(kind);
                self.comic = Some(comic::Comic::start(&self.path, source));
                self.mode = ViewMode::Image;
                self.top = 0;
                self.left = 0;
                self.note = Some(READING_COMIC.into());
                return;
            }
            Some(comic::Container::Compressed) => {
                "A compressed TAR is not read as a comic: showing its bytes"
            }
            Some(comic::Container::Rar) => match comic::rar_reader() {
                Some(program) => {
                    let source = comic::Source::Program(program);
                    self.comic = Some(comic::Comic::start(&self.path, source));
                    self.mode = ViewMode::Image;
                    self.top = 0;
                    self.left = 0;
                    self.note = Some(READING_COMIC.into());
                    return;
                }
                None => RAR_NEEDS_A_PROGRAM,
            },
            None => return,
        };
        self.note = Some(why.into());
        self.mode = ViewMode::Hex;
        self.top = 0;
        self.left = 0;
    }

    /// Reads the PDF with `password` (empty: none), as a comic is read.
    fn start_pdf(&mut self, password: String) {
        let source = comic::Source::Pdf { password };
        self.comic = Some(comic::Comic::start(&self.path, source));
        self.mode = ViewMode::Image;
        self.top = 0;
        self.left = 0;
        self.note = Some(READING_PDF.into());
    }

    /// With V, in a terminal with graphics, an EPUB read here (its text
    /// already laid out for `T`) is also laid out in pages, in a process
    /// apart, and opens on them (docs/plans/viewer-ebook-graphic.md).
    fn start_book(&mut self) {
        if !(self.epub && !self.fb2 && self.load.asked && self.on_disk)
            || self.compression.is_some()
            || self.comic.is_some()
            || self.md.is_none()
            || !book_pages_first()
        {
            return;
        }
        let mut comic = comic::Comic::start(
            &self.path,
            comic::Source::Book {
                fonts: typeset::choice::wanted(),
            },
        );
        if let Some(page) = self.book_page() {
            comic.set_book_page(page);
        }
        self.comic = Some(comic);
        self.mode = ViewMode::Image;
        self.left = 0;
        self.note = Some(READING_BOOK.into());
    }

    /// An EPUB in pages, whether they or its text are on the screen.
    fn is_book_pages(&self) -> bool {
        self.comic.as_ref().is_some_and(comic::Comic::is_book)
    }

    /// The page a book is laid out in: the frame of the pages (half of it
    /// when two show side by side), and the type the size of a cell's
    /// height times `+` and `-`. Before the first frame, the terminal's.
    fn book_page(&self) -> Option<comic::BookPage> {
        let (cols, rows, cell) = match self.comic_area {
            Some(p) => (p.area.2, p.area.3, p.cell),
            None => {
                let (cols, rows) = ratatui::crossterm::terminal::size().unwrap_or((80, 24));
                let cell = crate::graphics::cell().unwrap_or((10, 20));
                (cols, rows.saturating_sub(3), cell)
            }
        };
        let (width, height) = (
            u32::from(cols) * u32::from(cell.0),
            u32::from(rows) * u32::from(cell.1),
        );
        if width < 64 || height < 64 {
            return None;
        }
        let two = self.reader_options.spread && width > height;
        // One page alone is never wider than a page of a book.
        let width = if two {
            width / 2
        } else {
            width.min(height * 4 / 5).max(1)
        };
        let size = f32::from(cell.1) * self.book_scale;
        let margin = (size * 2.0).min(width as f32 / 8.0);
        let page = comic::BookPage {
            width,
            height,
            margin,
            size,
            justify: self.reader_options.justify,
            join: self.join_paragraphs,
            font: self.book_font,
        };
        page.fits().then_some(page)
    }

    /// The frame or the type changed: the book is laid out again for it.
    fn ask_book_page(&mut self) {
        if !self.is_book_pages() {
            return;
        }
        if let Some(page) = self.book_page()
            && let Some(c) = &mut self.comic
        {
            c.set_book_page(page);
        }
    }

    /// The chapter and the line of the text (as [`reading_place`] says
    /// them) where page `index` of the book starts.
    ///
    /// [`reading_place`]: Self::reading_place
    fn book_place_of_page(&self, index: usize) -> Option<(usize, usize)> {
        let start = self.comic.as_ref()?.book_start(index)?;
        let chapter = start.chapter as usize;
        let lines = self.chapter_lines(chapter)?;
        let line = (f64::from(start.at) * lines as f64).round() as usize;
        Some((chapter, line.min(lines.saturating_sub(1))))
    }

    /// The page of the book that holds line `line` of chapter `chapter`.
    fn book_page_of_place(&self, (chapter, line): (usize, usize)) -> Option<usize> {
        let lines = self.chapter_lines(chapter)?.max(1);
        let at = (line as f64 / lines as f64).clamp(0.0, 1.0) as f32;
        let c = self.comic.as_ref()?;
        Some(c.book_page_of(u32::try_from(chapter).ok()?, at))
    }

    /// The lines of the text of chapter `chapter`.
    fn chapter_lines(&self, chapter: usize) -> Option<usize> {
        let (md, r) = (self.md.as_ref()?, self.reader.as_ref()?);
        let start = md.place(&r.chapters.get(chapter)?.place)?;
        let end = r
            .chapters
            .get(chapter + 1)
            .and_then(|c| md.place(&c.place))
            .unwrap_or_else(|| md.line_count());
        Some(end.saturating_sub(start))
    }

    /// `f` done on the text of a book in pages, at the place of the page on
    /// the screen: what is kept of the reading (`R`, the clock) is the
    /// text's, the same in both.
    fn with_book_text<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let (mode, top) = (self.mode, self.top);
        let current = self.comic.as_ref().map_or(0, |c| c.current);
        if mode == ViewMode::Image
            && let Some((chapter, line)) = self.book_place_of_page(current)
        {
            self.mode = ViewMode::Rendered;
            self.go_to_place(chapter, line);
        }
        let out = f(self);
        self.mode = mode;
        if mode == ViewMode::Image {
            self.top = top;
        }
        out
    }

    /// `T` in an EPUB in pages: its text, at the place of the page; again,
    /// the pages, at the place of the text.
    fn toggle_book_pages(&mut self) {
        if self.mode == ViewMode::Image {
            let current = self.comic.as_ref().map_or(0, |c| c.current);
            let place = self.book_place_of_page(current);
            self.mode = ViewMode::Rendered;
            if let Some((chapter, line)) = place {
                self.go_to_place(chapter, line);
            }
            self.note = Some("The text (T: the pages)".into());
            return;
        }
        let place = self.reading_place();
        self.mode = ViewMode::Image;
        self.left = 0;
        let listed = self
            .comic
            .as_ref()
            .is_some_and(|c| c.listed() && !c.is_empty());
        if listed && let Some(index) = place.and_then(|p| self.book_page_of_place(p)) {
            self.go_to_page(index, false);
        }
        self.note = Some("The pages (T: the text)".into());
    }

    /// `J` in a book: the paragraphs a conversion cut joined, or as the book
    /// has them. The text is read again, and the pages laid out again, at
    /// the same place; what is kept of the reading (the clock) goes on.
    fn toggle_join(&mut self) {
        self.join_paragraphs = !self.join_paragraphs;
        let pages = self.mode == ViewMode::Image;
        let place = if pages { None } else { self.reading_place() };
        let mode = self.mode;
        let note = self.note.take();
        let mut old = self.reader.take();
        if !self.render_epub() {
            self.reader = old;
            self.note = note;
            return;
        }
        self.mode = mode;
        if let (Some(old), Some(new)) = (old.as_mut(), self.reader.as_mut()) {
            new.clock = old.clock.take();
            new.ended = std::mem::take(&mut old.ended);
            new.moved |= old.moved;
            new.farthest = new.farthest.max(old.farthest);
            // The new one keeps the reading when the viewer closes.
            old.remembered = false;
        }
        drop(old);
        if let Some((chapter, line)) = place {
            self.go_to_place(chapter, line);
        }
        self.ask_book_page();
        self.note = Some(match (self.join_paragraphs, self.joined) {
            (true, 0) => {
                "No paragraph cut by a conversion was found (J: as the book has them)".into()
            }
            (true, 1) => "1 paragraph a conversion cut was joined (J: as the book has them)".into(),
            (true, n) => {
                format!("{n} paragraphs a conversion cut were joined (J: as the book has them)")
            }
            (false, _) => {
                "The paragraphs as the book has them (J: join those a conversion cut)".into()
            }
        });
    }

    /// `Y` in a book in pages: the next font of the text, among the book's
    /// own, Noto Serif and the families of `book_fonts`; the book laid out
    /// again, at the same place.
    fn next_book_font(&mut self) {
        use typeset::protocol::Font;
        let Some(fonts) = self.comic.as_ref().and_then(|c| c.book_fonts()).cloned() else {
            self.note = Some("The book is still being opened".into());
            return;
        };
        let mut cycle = vec![
            (Font::BOOK, "the book's own".to_string()),
            (Font::SERIF, "Noto Serif".to_string()),
        ];
        cycle.extend(
            fonts
                .chosen
                .iter()
                .map(|(n, name)| (Font::chosen(*n), name.clone())),
        );
        let at = cycle
            .iter()
            .position(|(f, _)| *f == self.book_font)
            .unwrap_or(0);
        let (font, name) = cycle[(at + 1) % cycle.len()].clone();
        self.book_font = font;
        self.ask_book_page();
        let mut note = format!("The font: {name} (Y: the next)");
        if fonts.chosen.is_empty() && fonts.missing.is_empty() {
            note.push_str("; book_fonts in the configuration adds others");
        }
        if !fonts.missing.is_empty() {
            note.push_str(&format!("; not found: {}", fonts.missing.join(", ")));
        }
        if fonts.system > 0 {
            note.push_str(&format!(
                "; {} of this system for other scripts",
                fonts.system
            ));
        }
        self.note = Some(note);
    }

    /// `+` and `-` in a book in pages: the type larger or smaller, the book
    /// laid out again; `0`, as it was.
    fn book_scale_key(&mut self, code: KeyCode) {
        let (low, high) = BOOK_SCALES;
        let scale = match code {
            KeyCode::Char('+' | '=') => (self.book_scale * BOOK_STEP).min(high),
            KeyCode::Char('-') => (self.book_scale / BOOK_STEP).max(low),
            _ => 1.0,
        };
        if (scale - self.book_scale).abs() < 1e-4 {
            self.note = Some(if code == KeyCode::Char('-') {
                "As small as the type goes".into()
            } else if code == KeyCode::Char('0') {
                "The type is at its size already".into()
            } else {
                "As large as the type goes".into()
            });
            return;
        }
        self.book_scale = scale;
        self.ask_book_page();
        self.note = Some(format!(
            "The type at {}% (+ - 0)",
            (scale * 100.0).round() as u32
        ));
    }

    /// The PDF needs a password, or the one given was wrong: the app asks
    /// for it, up to [`PDF_TRIES`] times; then its bytes.
    fn pdf_password_wanted(&mut self) {
        if self.pdf_tries >= PDF_TRIES {
            self.comic_refused("No password given opened this PDF".into());
            return;
        }
        self.pdf_password = true;
        self.note = Some(if self.pdf_tries == 0 {
            "This PDF needs a password".into()
        } else {
            "Not the password of this PDF".into()
        });
    }

    /// The question the app asks, once, when the PDF needs a password.
    pub fn take_password_request(&mut self) -> Option<String> {
        if !std::mem::take(&mut self.pdf_password) {
            return None;
        }
        Some(if self.pdf_tries == 0 {
            "PASSWORD of this PDF: ".into()
        } else {
            format!(
                "Not that one. PASSWORD of this PDF ({} of {PDF_TRIES}): ",
                self.pdf_tries + 1
            )
        })
    }

    /// The password given for the PDF: it is opened again with it. It is
    /// kept nowhere but in the reader of this PDF, while it is open.
    pub fn give_pdf_password(&mut self, password: String) {
        self.pdf_tries = self.pdf_tries.saturating_add(1);
        self.start_pdf(password);
    }

    /// Esc at the question: its bytes.
    pub fn refuse_pdf_password(&mut self) {
        if self.is_pdf() {
            self.comic_refused("This PDF needs a password".into());
        }
    }

    /// Shows the pages of the PDF as `view` says: the pages on the screen are
    /// read again. A turn or a crop puts the page whole again, as it changes
    /// its shape; the night keeps the zoom.
    fn set_pdf_view(&mut self, view: pdf::pages::View) {
        let Some(c) = &mut self.comic else { return };
        let was = c.pdf_view();
        if view == was {
            return;
        }
        c.set_pdf_view(view);
        if view.turns != was.turns {
            c.memory.turns = view.turns;
            c.memory.moved = true;
        }
        let current = c.current;
        if (view.turns, view.crop) != (was.turns, was.crop) {
            self.picture_view = image::View::default();
            self.picked = false;
            self.panel = None;
            self.panel_left = None;
            self.by_panels = false;
        }
        self.pair = None;
        self.picture = None;
        self.image_info = None;
        self.comic_check = true;
        self.go_to_page(current, false);
    }

    /// How the PDF on the screen is shown, for the footer: `turned 90°`,
    /// `margins cut`, `night`.
    pub fn pdf_view_words(&self) -> Vec<String> {
        let Some(c) = self.comic.as_ref().filter(|c| c.is_pdf()) else {
            return Vec::new();
        };
        let view = c.pdf_view();
        let mut words = Vec::new();
        if view.turns > 0 {
            words.push(format!("turned {}\u{b0}", u16::from(view.turns) * 90));
        }
        if view.crop {
            words.push("margins cut".into());
        }
        if view.night {
            words.push("night".into());
        }
        words
    }

    /// A PDF read as a comic is.
    pub fn is_pdf(&self) -> bool {
        self.comic.as_ref().is_some_and(comic::Comic::is_pdf)
    }

    /// A search goes through the pages: those of a PDF, or of a book laid
    /// out in pages.
    fn searches_pages(&self) -> bool {
        self.mode == ViewMode::Image
            && self
                .comic
                .as_ref()
                .is_some_and(|c| c.is_pdf() || c.is_book())
    }

    /// Goes to page `index` of the PDF by a jump (contents, link, `g`):
    /// Backspace there comes back.
    fn pdf_jump(&mut self, index: usize, why: &str) {
        let Some(c) = &self.comic else { return };
        let from = c.current;
        self.go_to_page(index, false);
        let Some(c) = &self.comic else { return };
        if c.current != from {
            self.pdf_back = Some((from, c.current));
        }
        let name = self.pdf_page_name(index.min(c.len().saturating_sub(1)));
        self.note = Some(format!("{why}: page {name} (Backspace: back)"));
    }

    /// What a link on the page leads to: a page of the PDF is gone to; an
    /// address or any other action is only said.
    fn follow_link(&mut self, to: image::LinkTo) {
        match to {
            image::LinkTo::Page { index, .. } => self.pdf_jump(index, "Link"),
            image::LinkTo::Uri(uri) => {
                self.note = Some(format!(
                    "A link to {} (Xylem opens no address)",
                    comic::clean(&uri)
                ));
            }
            image::LinkTo::Other(kind) => {
                self.note = Some(match comic::clean(&kind).as_str() {
                    "" => "A link to an action: Xylem does not do it".to_string(),
                    kind => format!("A link to the action {kind}: Xylem does not do it"),
                });
            }
            image::LinkTo::Note {
                call,
                part,
                fragment,
                page,
            } => {
                let text = self.note_text(&part, &fragment);
                match (text, page) {
                    (Some(text), _) => {
                        if let Some(r) = &mut self.reader {
                            r.notes_view = Some((vec![(call, text)], 0));
                        }
                    }
                    (None, Some(index)) => self.pdf_jump(index, "Note"),
                    (None, None) => self.note = Some("This note is not in the book".into()),
                }
            }
            image::LinkTo::Nowhere => {
                self.note = Some("This link leads nowhere in the book".into());
            }
        }
    }

    /// The text of the note of a book at `part`, `fragment`, as the book to
    /// read has it.
    fn note_text(&self, part: &str, fragment: &str) -> Option<String> {
        let r = self.reader.as_ref()?;
        let place = r
            .note_places
            .get(&(part.to_string(), fragment.to_string()))?;
        r.notes.get(place).cloned()
    }

    /// Enter in a book in pages: the notes called on the pages on the
    /// screen, in a box over them.
    fn open_page_notes(&mut self) {
        let links: Vec<image::LinkTo> = self
            .picture()
            .map(|p| p.links().iter().map(|l| l.to.clone()).collect())
            .unwrap_or_default();
        let mut seen = std::collections::HashSet::new();
        let notes: Vec<(String, String)> = links
            .iter()
            .filter_map(|to| match to {
                image::LinkTo::Note {
                    call,
                    part,
                    fragment,
                    ..
                } => {
                    if !seen.insert((part.clone(), fragment.clone())) {
                        return None;
                    }
                    Some((call.clone(), self.note_text(part, fragment)?))
                }
                _ => None,
            })
            .collect();
        match &mut self.reader {
            Some(r) if !notes.is_empty() => r.notes_view = Some((notes, 0)),
            _ => self.note = Some("No notes are called on this page".into()),
        }
    }

    /// Page `index` as the PDF names it: its label (`iv (4)`), or its
    /// number.
    pub fn pdf_page_name(&self, index: usize) -> String {
        let number = (index + 1).to_string();
        let label = self
            .comic
            .as_ref()
            .and_then(|c| c.pdf_structure().labels.get(index))
            .map(|l| comic::clean(l))
            .filter(|l| !l.is_empty() && *l != number);
        match label {
            Some(label) => format!("{label} ({number})"),
            None => number,
        }
    }

    /// The label of the page on the screen, when it is not its number: for
    /// the footer.
    pub fn pdf_page_label(&self) -> Option<String> {
        let c = self.comic.as_ref().filter(|c| c.is_pdf() && c.listed())?;
        let number = (c.current + 1).to_string();
        c.pdf_structure()
            .labels
            .get(c.current)
            .map(|l| comic::clean(l))
            .filter(|l| !l.is_empty() && *l != number)
    }

    /// `g` in a PDF: a label (`iv`, `A-3`, any case), a page number, or a
    /// part of it (`40%`).
    pub fn goto_pdf(&mut self, text: &str) {
        let wanted = text.trim();
        let Some(c) = &self.comic else { return };
        let total = c.len();
        let by_label = c
            .pdf_structure()
            .labels
            .iter()
            .position(|l| l.trim().eq_ignore_ascii_case(wanted));
        let index = by_label
            .or_else(|| {
                wanted
                    .parse::<usize>()
                    .ok()
                    .filter(|n| (1..=total).contains(n))
                    .map(|n| n - 1)
            })
            .or_else(|| {
                let percent = wanted.strip_suffix('%')?.trim().parse::<f64>().ok()?;
                (0.0..=100.0).contains(&percent).then(|| {
                    ((percent / 100.0 * total as f64) as usize).min(total.saturating_sub(1))
                })
            });
        match index {
            Some(index) => self.pdf_jump(index, "Gone"),
            None => {
                self.note = Some(format!(
                    "No page {}: the PDF has {total}",
                    comic::clean(wanted)
                ))
            }
        }
    }

    /// The names of the contents, indented by depth, and the entry of the
    /// page on the screen.
    pub fn pdf_contents_names(&self) -> (Vec<String>, usize) {
        let Some(c) = &self.comic else {
            return (Vec::new(), 0);
        };
        let entries = &c.pdf_structure().contents;
        let names = entries
            .iter()
            .map(|e| {
                let title = comic::clean(&e.title);
                let title = if title.trim().is_empty() {
                    "(no title)".to_string()
                } else {
                    title
                };
                format!("{}{title}", "  ".repeat(usize::from(e.depth.min(8))))
            })
            .collect();
        // The entry of the page nearest before the one on the screen: the
        // contents of a book need not be in the order of its pages.
        let current = entries
            .iter()
            .enumerate()
            .filter_map(|(i, e)| Some((e.page.filter(|p| *p as usize <= c.current)?, i)))
            .max()
            .map_or(0, |(_, i)| i);
        (names, current)
    }

    /// Tab in a PDF: its contents, at the entry of the page on the screen.
    fn open_pdf_contents(&mut self) {
        let (names, current) = self.pdf_contents_names();
        if names.is_empty() {
            self.note = Some(format!("This {} has no contents", self.comic_word()));
            return;
        }
        self.pdf_contents = Some(table::SheetList::new(&names, current));
    }

    /// A key in the contents of a PDF: as in a book's; Enter goes there.
    fn pdf_contents_key(&mut self, key: KeyEvent) {
        let (names, _) = self.pdf_contents_names();
        let page = self.page.max(1);
        let Some(list) = &mut self.pdf_contents else {
            return;
        };
        let last = list.shown.len().saturating_sub(1);
        let plain = !key
            .modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
        match key.code {
            KeyCode::Up => list.cursor = list.cursor.saturating_sub(1),
            KeyCode::Down => list.cursor = (list.cursor + 1).min(last),
            KeyCode::PageUp => list.cursor = list.cursor.saturating_sub(page),
            KeyCode::PageDown => list.cursor = (list.cursor + page).min(last),
            KeyCode::Home => list.cursor = 0,
            KeyCode::End => list.cursor = last,
            KeyCode::Backspace => list.pop(&names),
            KeyCode::Char(c) if plain => list.push(c, &names),
            KeyCode::Esc | KeyCode::Tab => self.pdf_contents = None,
            KeyCode::Enter => {
                let chosen = list.shown.get(list.cursor).copied();
                self.pdf_contents = None;
                let page =
                    chosen.and_then(|i| self.comic.as_ref()?.pdf_structure().contents.get(i)?.page);
                match page {
                    Some(page) => self.pdf_jump(page as usize, "Contents"),
                    None => {
                        self.note = Some(format!(
                            "This entry leads nowhere in the {}",
                            self.comic_word()
                        ));
                    }
                }
            }
            _ => {}
        }
    }

    /// `]` and `[` in a PDF: the next entry of the contents after the page
    /// on the screen, or the one before it, at any depth.
    fn pdf_chapter(&mut self, forward: bool) {
        let Some(c) = &self.comic else { return };
        let current = c.current;
        let pages = c
            .pdf_structure()
            .contents
            .iter()
            .filter_map(|e| e.page.map(|p| p as usize));
        let target = if forward {
            pages.filter(|p| *p > current).min()
        } else {
            pages.filter(|p| *p < current).max()
        };
        match target {
            Some(page) => self.go_to_page(page, false),
            None if c.pdf_structure().contents.is_empty() => {
                self.note = Some(format!("This {} has no contents", c.word()));
            }
            None if forward => self.note = Some("No chapter after this page".into()),
            None => self.note = Some("No chapter before this page".into()),
        }
    }

    /// The thread that reads the text of the pages, started once.
    fn pdf_texts(&mut self) -> Option<&mut pdf::texts::Texts> {
        if self.pdf_texts.is_none() {
            let c = self.comic.as_ref()?;
            let texts = if c.is_book() {
                pdf::texts::Texts::start_book(c.path(), c.book_laid()?)
            } else {
                pdf::texts::Texts::start(c.path(), c.pdf_password()?)
            };
            self.pdf_texts = Some(texts);
        }
        self.pdf_texts.as_mut()
    }

    /// `/` or `\` in a PDF (or F and B): through its pages from the one on
    /// the screen (or from the first or the last), in the background.
    fn pdf_search(&mut self, pattern: Pattern, forward: bool, from: SearchFrom) {
        let Some(c) = &self.comic else { return };
        let last = c.len().saturating_sub(1);
        let page = match (from, forward) {
            (SearchFrom::Edge, true) => 0,
            (SearchFrom::Edge, false) => last,
            (SearchFrom::Page, _) => c.current,
        };
        self.start_pdf_find(pattern, forward, page, None);
    }

    /// `}` and `{` (and the search going on): the match after the one on
    /// the screen, or before it.
    fn pdf_search_next(&mut self, pattern: Pattern, forward: bool) {
        let Some(c) = &self.comic else { return };
        let current = c.current;
        let (page, from) = match self.pdf_hit {
            Some((page, start, _)) => (page, Some(if forward { start + 1 } else { start })),
            None => (current, None),
        };
        self.start_pdf_find(pattern, forward, page, from);
    }

    fn start_pdf_find(
        &mut self,
        pattern: Pattern,
        forward: bool,
        page: usize,
        from: Option<usize>,
    ) {
        self.pdf_pattern = Some(pattern.clone());
        self.pdf_find = Some(PdfFind {
            pattern,
            forward,
            page,
            from,
            looked: 0,
            any_text: false,
        });
        self.step_pdf_find();
    }

    /// The search goes through the pages whose text is here, and asks for
    /// the next one that is not.
    fn step_pdf_find(&mut self) {
        let Some(mut find) = self.pdf_find.take() else {
            return;
        };
        let Some(len) = self.comic.as_ref().map(comic::Comic::len) else {
            return;
        };
        let total = len;
        loop {
            if find.looked >= len || find.page >= len {
                let book = self.comic.as_ref().is_some_and(comic::Comic::is_book);
                self.note = Some(if find.any_text {
                    "Not found".into()
                } else if book {
                    "This book has no text in its pages".into()
                } else {
                    "This PDF has no text (scanned pages?)".into()
                });
                return;
            }
            let Some(texts) = self.pdf_texts() else {
                return;
            };
            let Some(text) = texts.get(find.page) else {
                texts.ask(find.page);
                self.note = Some(format!(
                    "Searching page {} of {total} (Esc stops)",
                    find.page + 1
                ));
                self.pdf_find = Some(find);
                return;
            };
            find.any_text |= !text.text.trim().is_empty();
            if let Some((start, end)) =
                pdf::texts::find(text, &find.pattern, find.forward, find.from)
            {
                let areas = pdf::texts::areas(text, (start, end));
                self.show_pdf_hit(find.page, start, end, areas);
                return;
            }
            find.looked += 1;
            find.from = None;
            if find.forward {
                find.page += 1;
            } else if find.page == 0 {
                find.looked = len;
            } else {
                find.page -= 1;
            }
        }
    }

    /// A match found: its page, with the match marked.
    fn show_pdf_hit(&mut self, page: usize, start: usize, end: usize, areas: Vec<pdf::text::Area>) {
        self.pdf_hit = Some((page, start, end));
        let Some(c) = &mut self.comic else { return };
        c.set_pdf_marks(Some((page, areas)));
        // The page is read again, marked, even if it is on the screen.
        self.pair = None;
        self.picture = None;
        self.image_info = None;
        self.go_to_page(page, false);
        self.note = Some(format!(
            "Found on page {} (}} {{: the next and the one before)",
            self.pdf_page_name(page)
        ));
    }

    /// The text of the pages that came, for the search or for `T`.
    fn poll_pdf_text(&mut self) -> bool {
        let came = self.pdf_texts.as_mut().is_some_and(pdf::texts::Texts::poll);
        if came {
            self.step_pdf_find();
            self.step_pdf_text();
        }
        came
    }

    /// What opens in steps has not settled: the pages of a PDF, a comic or a
    /// book are being listed, or the text of a PDF is being read to be shown.
    /// A line or a text to start at (`xy --view F +120`) waits for it.
    pub fn settling(&self) -> bool {
        self.pdf_reading_text.is_some() || self.comic.as_ref().is_some_and(|c| !c.listed())
    }

    /// `T` in a PDF: the text of all its pages, read and then shown; again,
    /// the pages, at the one where `T` was.
    fn toggle_pdf_text(&mut self) {
        if let Some(back) = self.pdf_text_back.take() {
            self.md = None;
            self.mode = ViewMode::Image;
            self.top = 0;
            self.go_to_page(back, false);
            self.note = Some("The pages (T: the text)".into());
            return;
        }
        if self.pdf_reading_text.take().is_some() {
            self.note = Some("Stopped reading the text".into());
            return;
        }
        let Some(back) = self.comic.as_ref().map(|c| c.current) else {
            return;
        };
        self.pdf_reading_text = Some(PdfTextRead {
            pages: Vec::new(),
            back,
        });
        self.step_pdf_text();
    }

    /// The text goes on being read, page after page; once all came, shown.
    fn step_pdf_text(&mut self) {
        let Some(mut read) = self.pdf_reading_text.take() else {
            return;
        };
        let Some(len) = self.comic.as_ref().map(comic::Comic::len) else {
            return;
        };
        while read.pages.len() < len {
            let next = read.pages.len();
            let Some(texts) = self.pdf_texts() else {
                return;
            };
            match texts.get(next) {
                Some(text) => read.pages.push(text.text.clone()),
                None => {
                    texts.ask(next);
                    self.note = Some(format!(
                        "Reading the text: page {} of {len} (Esc stops)",
                        next + 1
                    ));
                    self.pdf_reading_text = Some(read);
                    return;
                }
            }
        }
        use doc_events::DocEvents;
        let limits = self.load.limits;
        let budget = limits.output.min(markdown::MAX_INPUT).saturating_mul(16);
        let mut d = DocEvents::new(budget);
        for (i, text) in read.pages.iter().enumerate() {
            d.paragraph(&format!("\u{2014} page {} \u{2014}", self.pdf_page_name(i)));
            for line in text.lines().filter(|l| !l.trim().is_empty()) {
                d.paragraph(&pdf_plain(line));
            }
        }
        let mut doc = markdown::from_events("", d.events, limits.time, budget);
        doc.layout(self.content_width());
        self.md = Some(doc);
        self.mode = ViewMode::Rendered;
        self.top = 0;
        self.left = 0;
        self.pdf_text_back = Some(read.back);
        let words = read
            .pages
            .iter()
            .map(|p| p.split_whitespace().count())
            .sum::<usize>();
        self.note = Some(if words == 0 {
            "This PDF has no text (scanned pages?): T shows the pages".into()
        } else {
            "The text of the PDF (T: the pages)".into()
        });
    }

    /// Autoview on a PDF on this disk: its first page, small, drawn by a
    /// process of its own within a short time (see `pdf::pages::cover`).
    fn start_pdf_cover(&mut self) {
        let keep = if crate::graphics::on() {
            image::KEEP_GRAPHICS
        } else {
            image::AUTOVIEW.keep
        };
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let (flag, path) = (stop.clone(), self.path.clone());
        std::thread::spawn(move || {
            let _ = tx.send(pdf::pages::cover(
                &path,
                keep,
                image::AUTOVIEW.pixels,
                &flag,
            ));
        });
        self.note = Some(READING_IMAGE.into());
        self.mode = ViewMode::Image;
        self.top = 0;
        self.left = 0;
        self.image_task = Some(ImageTask {
            rx,
            cover: true,
            _stop: StopOnDrop(stop),
        });
    }

    /// What the notes call what is read: `comic` or `PDF`.
    fn comic_word(&self) -> &'static str {
        self.comic.as_ref().map_or("comic", comic::Comic::word)
    }

    /// Autoview on a comic on this disk: its cover, read in another thread
    /// within the limits of Autoview, shown as a picture. A RAR runs no
    /// program here.
    fn start_cover(&mut self) {
        if !self.on_disk || self.compression.is_some() {
            return;
        }
        if pdf::pages::is_pdf(&self.data) {
            self.start_pdf_cover();
            return;
        }
        if !comic::is_comic(&self.path) {
            return;
        }
        let Ok(head) = comic::head(&self.path) else {
            return;
        };
        let kind = match comic::container(&head) {
            Some(comic::Container::Zip) => crate::archive::Kind::Zip,
            Some(comic::Container::SevenZ) => crate::archive::Kind::SevenZ,
            Some(comic::Container::Tar) => crate::archive::Kind::Tar,
            Some(comic::Container::Compressed) => {
                self.note =
                    Some("A compressed TAR is not read as a comic: showing its bytes".into());
                return;
            }
            Some(comic::Container::Rar) => {
                self.note = Some(match comic::rar_reader() {
                    Some(_) => format!("A comic in RAR: {}", comic::COVER_IN_V),
                    None => RAR_NEEDS_A_PROGRAM.into(),
                });
                return;
            }
            None => return,
        };
        let limits = image::Limits {
            keep: if crate::graphics::on() {
                image::KEEP_GRAPHICS
            } else {
                image::AUTOVIEW.keep
            },
            ..image::AUTOVIEW
        };
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let (flag, path) = (stop.clone(), self.path.clone());
        std::thread::spawn(move || {
            let _ = tx.send(comic::cover(&path, kind, limits, &flag));
        });
        self.note = Some(READING_IMAGE.into());
        self.mode = ViewMode::Image;
        self.top = 0;
        self.left = 0;
        self.image_task = Some(ImageTask {
            rx,
            cover: true,
            _stop: StopOnDrop(stop),
        });
    }

    /// What the comic is known by was learned: if it was remembered, back
    /// to where the reading stopped (unless the reader went on already), and
    /// the clock, with the option.
    fn comic_identified(&mut self) {
        let stats = self.reader_options.stats;
        let titles = self.reader_options.titles && stats;
        let idle = Duration::from_secs(u64::from(self.reader_options.idle.max(1)) * 60);
        let Some(c) = &mut self.comic else { return };
        c.memory.titles = titles;
        let Some(id) = c.memory.id.clone() else {
            return;
        };
        let store = crate::reading::load();
        let Some(record) = store.get(&id) else { return };
        let page = record.line.min(c.len().saturating_sub(1));
        let turned = record.rtl.is_some() && c.memory.rtl.is_none();
        c.memory.rtl = c.memory.rtl.or(record.rtl);
        // A PDF turned, as it was kept, unless the reader turned it already.
        let turns =
            (c.is_pdf() && record.turns > 0 && c.pdf_view().turns == 0).then_some(record.turns % 4);
        c.memory.remembered = true;
        c.memory.page = c.current;
        c.memory.farthest = record.farthest;
        if stats {
            c.memory.start_clock(idle, std::time::Instant::now());
        }
        let current = c.current;
        let view = c.pdf_view();
        if let Some(turns) = turns {
            self.set_pdf_view(pdf::pages::View { turns, ..view });
        }
        if current == 0 && page > 0 {
            self.go_to_page(page, false);
            // The text on the screen, or being read: T comes back there.
            if let Some(back) = &mut self.pdf_text_back {
                *back = page;
            }
            if let Some(read) = &mut self.pdf_reading_text {
                read.back = page;
            }
            self.note = Some(format!(
                "Back at page {} (R forgets this {})",
                page + 1,
                self.comic_word()
            ));
        } else {
            // Read the other way, as kept: the pair on the screen turns.
            if turned {
                self.go_to_page(current, false);
            }
            self.note = Some(format!(
                "This {} is remembered (R forgets it)",
                self.comic_word()
            ));
        }
        self.refresh_comic_report();
    }

    /// R in a comic: remember where the reading stops (and, with the
    /// option, the time read); again, forget it.
    fn toggle_comic_memory(&mut self, now: std::time::Instant) {
        let stats = self.reader_options.stats;
        let titles = self.reader_options.titles && stats;
        let idle = Duration::from_secs(u64::from(self.reader_options.idle.max(1)) * 60);
        let last = self.last_shown();
        let Some(c) = &mut self.comic else { return };
        c.memory.titles = titles;
        c.memory.page = c.current;
        let note = c.memory.toggle(stats, idle, now);
        if c.memory.remembered {
            c.memory.after_key(c.current, last, now);
        }
        self.note = Some(note.unwrap_or_else(|why| why));
        self.refresh_comic_report();
    }

    /// After a key in a remembered comic: the page, and the clock.
    fn after_comic_key(&mut self, now: std::time::Instant) {
        let last = self.last_shown();
        if let Some(c) = &mut self.comic
            && c.listed()
        {
            c.memory.after_key(c.current, last, now);
        }
    }

    /// I in a comic: its report, in place of the pages; again, the pages.
    fn toggle_comic_report(&mut self) {
        if self.comic_report {
            self.comic_report = false;
            self.md = None;
            self.mode = ViewMode::Image;
            self.top = 0;
            self.note = Some(format!(
                "The pages (I: the report on the {})",
                self.comic_word()
            ));
            return;
        }
        let Some(doc) = self.comic_report_doc() else {
            return;
        };
        self.comic_report = true;
        self.md = Some(doc);
        self.mode = ViewMode::Rendered;
        self.top = 0;
        self.left = 0;
        self.note = Some(format!(
            "The report on the {} (I: back to the pages)",
            self.comic_word()
        ));
    }

    /// The report made again, if it is on the screen: something in it
    /// changed.
    fn refresh_comic_report(&mut self) {
        if self.comic_report
            && self.mode == ViewMode::Rendered
            && let Some(doc) = self.comic_report_doc()
        {
            self.md = Some(doc);
        }
    }

    /// The report on the comic: what it is in, its pages, the one on the
    /// screen, what is kept of the reading, and what `ComicInfo.xml` says.
    /// The text of the file goes in as text, never as Markdown.
    fn comic_report_doc(&self) -> Option<markdown::Doc> {
        use doc_events::DocEvents;
        let c = self.comic.as_ref()?;
        let mut d = DocEvents::new(20_000);
        d.heading(1, if c.is_pdf() { "PDF" } else { "Comic" });
        d.field("Container", &c.container());
        d.field("Pages", &c.len().to_string());
        if c.skipped() > 0 {
            d.field(
                "Left out",
                &format!(
                    "{} images in a format not read (AVIF, JPEG XL, TIFF, HEIC)",
                    c.skipped()
                ),
            );
        }
        let pages = match self.comic_right() {
            Some(right) => format!("pages {}\u{2013}{right}", c.current + 1),
            None => format!("page {}", c.current + 1),
        };
        d.field("On the screen", &pages);
        let way = match (c.rtl(), c.memory.rtl.is_some()) {
            (true, false) if c.is_pdf() => {
                "Right to left, as the PDF says (/Direction /R2L; M: left to right)"
            }
            (true, false) => "Right to left, as its ComicInfo.xml says (M: left to right)",
            (true, true) => "Right to left, chosen with M",
            (false, true) => "Left to right, chosen with M",
            (false, false) => "Left to right (M: right to left, for a manga)",
        };
        d.field("Read", way);
        let names: Vec<&str> = std::iter::once(c.current)
            .chain(self.pair.as_ref().map(|p| p.right))
            .filter_map(|i| c.page(i).map(|p| p.name.as_str()))
            .collect();
        if !names.is_empty() {
            d.field("Name", &comic::clean(&names.join(", ")));
        }
        if let Some(info) = &self.image_info {
            d.field("Image", &info.describe());
        }
        d.heading(2, "Reading");
        let record = c
            .memory
            .id
            .as_ref()
            .and_then(|id| crate::reading::load().get(id).cloned());
        let kept = match (&c.memory.id, c.memory.remembered) {
            (None, _) => format!("Not known yet (the {} is being read)", c.word()),
            (Some(_), true) => "Remembered where the reading stops (R forgets it)".into(),
            (Some(_), false) => "Not remembered (R remembers where the reading stops)".into(),
        };
        d.field("Kept", &kept);
        if let Some(r) = record.filter(|r| r.has_stats()) {
            d.field("Time read", &crate::reading::duration(r.seconds));
            d.field("Sessions", &r.sessions.len().to_string());
            if r.finished > 0 {
                d.field("Finished", &crate::reading::day(r.finished));
            }
        }
        if c.is_pdf() {
            self.pdf_report(&mut d, c);
        } else {
            d.heading(2, "ComicInfo.xml");
            match &c.info {
                None if !c.has_info() => d.paragraph("None in this comic."),
                None => d.paragraph("Being read\u{2026}"),
                Some(Err(why)) => d.paragraph(&format!("Could not be read: {why}")),
                Some(Ok(info)) => {
                    let fields = info.fields();
                    if fields.is_empty() {
                        d.paragraph("It says nothing known.");
                    }
                    for (name, value) in fields {
                        d.field(name, value);
                    }
                    if let Some(count) = info.page_count.as_deref()
                        && count.trim().parse::<usize>().ok() != Some(c.len())
                    {
                        d.paragraph(&format!("It says {count} pages; {} were found.", c.len()));
                    }
                    if !info.double.is_empty() {
                        match info.double_pages(c.len()) {
                            Some(double) => {
                                let list: Vec<String> = double
                                    .iter()
                                    .take(50)
                                    .map(|i| (i + 1).to_string())
                                    .collect();
                                d.field("Double pages", &list.join(", "));
                            }
                            None => d.paragraph(&format!(
                                "Its double pages are not used: it lists {} pages, and {} were found.",
                                info.pages,
                                c.len()
                            )),
                        }
                    }
                    if info.right_to_left() {
                        d.paragraph("It says it is read from right to left (a manga).");
                    }
                }
            }
        }
        let limits = self.load.limits;
        let budget = limits.output.min(markdown::MAX_INPUT).saturating_mul(16);
        let mut doc = markdown::from_events("", d.events, limits.time, budget);
        doc.layout(self.content_width());
        Some(doc)
    }

    /// What a PDF says of itself, in its report (docs/plans/viewer-pdf.md,
    /// "`R`, o relatório e o Autoview"). Every text from the PDF goes in as
    /// text, cleaned.
    fn pdf_report(&self, d: &mut doc_events::DocEvents, c: &comic::Comic) {
        use pdf::protocol::{Fact, Layout};
        let s = c.pdf_structure();
        d.heading(2, "The PDF");
        if !s.version.is_empty() {
            d.field("Version", &s.version);
        }
        if let Some(&(w, h)) = c.pdf_sizes().first() {
            let mm = |p: f32| (p / 72.0 * 25.4).round();
            let inches = |p: f32| (p / 72.0 * 100.0).round() / 100.0;
            d.field(
                "First page",
                &format!(
                    "{} \u{d7} {} mm ({} \u{d7} {} in)",
                    mm(w),
                    mm(h),
                    inches(w),
                    inches(h)
                ),
            );
        }
        let contents = match s.contents.len() {
            0 => "None".to_string(),
            n => format!("{n} items (Tab)"),
        };
        d.field("Contents", &contents);
        let labels = if s.labels.is_empty() {
            "None: the pages go by their numbers".to_string()
        } else {
            let first: Vec<String> = s.labels.iter().take(3).map(|l| comic::clean(l)).collect();
            format!("{}\u{2026} (g goes to one)", first.join(", "))
        };
        d.field("Page labels", &labels);
        let pairs = if s.layout.cover_alone() {
            "the first page alone, as in a printed book"
        } else {
            "paired from the first page"
        };
        let layout = match s.layout {
            Layout::Unsaid => format!("Not said; two pages show {pairs}"),
            l => format!("{}; two pages show {pairs}", l.name()),
        };
        d.field("Page layout", &layout);
        if s.rtl {
            d.field("Direction", "Right to left (/R2L)");
        }
        d.field("Reader", &pdf_shut_in(s.shut));
        let without = self.pdf_texts.as_ref().map(pdf::texts::Texts::without_text);
        match without {
            Some((read, empty)) if read == c.len() => {
                d.field("Pages without text", &empty.to_string());
            }
            Some((read, empty)) if read > 0 => d.field(
                "Pages without text",
                &format!("{empty} of the {read} read (T reads them all)"),
            ),
            _ => d.field("Pages without text", "Not counted yet (T reads the text)"),
        }
        let facts = match c.pdf_facts() {
            None => {
                d.heading(2, "Info");
                d.paragraph("Being read\u{2026}");
                return;
            }
            Some(Err(why)) => {
                d.heading(2, "Info");
                d.paragraph(&format!("Could not be read: {}", comic::clean(why)));
                return;
            }
            Some(Ok(facts)) => facts,
        };
        let all = |which: Fact| {
            facts
                .iter()
                .filter(move |(f, _)| *f == which)
                .map(|(_, t)| comic::clean(t))
        };
        let one = |which: Fact| all(which).next();
        d.heading(2, "Info");
        let mut said = false;
        for (fact, label) in [
            (Fact::Title, "Title"),
            (Fact::Author, "Author"),
            (Fact::Subject, "Subject"),
            (Fact::Keywords, "Keywords"),
            (Fact::Creator, "Creator"),
            (Fact::Producer, "Producer"),
            (Fact::Created, "Created"),
            (Fact::Modified, "Modified"),
        ] {
            if let Some(value) = one(fact) {
                d.field(label, &value);
                said = true;
            }
        }
        if !said {
            d.paragraph("It says nothing of itself.");
        }
        d.heading(2, "Encryption");
        match one(Fact::Encryption) {
            Some(how) => {
                d.field("Encrypted", &how);
                if c.pdf_password().is_some_and(|p| !p.is_empty()) {
                    d.field("Password", "Asked, and given");
                }
                if let Some(not) = one(Fact::Restricted) {
                    d.field("Its owner does not allow", &not);
                }
            }
            None => d.paragraph("Not encrypted."),
        }
        d.heading(2, "What it could do, and Xylem does not");
        let mut any = false;
        let javascript: Vec<String> = all(Fact::JavaScript).collect();
        if !javascript.is_empty() {
            d.field("JavaScript", &javascript.join("; "));
            any = true;
        }
        let launch: Vec<String> = all(Fact::Launch).collect();
        if !launch.is_empty() {
            d.field("Programs started", &launch.join("; "));
            any = true;
        }
        let files: Vec<String> = all(Fact::Attached).collect();
        if !files.is_empty() {
            d.field("Files inside", &files.len().to_string());
            d.start_list(false);
            for f in &files {
                d.item(f);
            }
            d.end_list(false);
            any = true;
        }
        if let Some(form) = one(Fact::Form) {
            d.field("Form", &form);
            any = true;
        }
        if let Some(count) = one(Fact::Addresses) {
            d.field("Links outside", &format!("{count} (shown, never opened)"));
            d.start_list(false);
            for a in all(Fact::Address) {
                d.item(&a);
            }
            d.end_list(false);
            any = true;
        }
        if !any {
            d.paragraph("No JavaScript, programs, files inside, forms or links outside.");
        }
        if let Some(n) = one(Fact::Updates) {
            d.field("Changed after written", &format!("{n} times"));
            d.paragraph(
                "Each change is added to the end of the file: a PDF signed and then changed shows pages other than the ones signed.",
            );
        }
        if one(Fact::Unfinished).is_some() {
            d.paragraph("Only the first pages were looked through, for the time it took.");
        }
    }

    /// The pages listed and read: true if there is something new to show.
    fn poll_comic(&mut self) -> bool {
        let mut changed = false;
        while let Some(update) = self.comic.as_mut().and_then(comic::Comic::poll) {
            changed = true;
            match update {
                comic::Update::Listed(Ok(())) => {
                    if matches!(
                        self.note.as_deref(),
                        Some(READING_COMIC | READING_PDF | READING_BOOK)
                    ) {
                        self.note = None;
                    }
                    let skipped = self.comic.as_ref().map_or(0, comic::Comic::skipped);
                    let text_first = self.is_pdf() && pdf_text_first();
                    if self.comic.as_ref().is_some_and(comic::Comic::is_empty) {
                        self.comic_refused(format!("No pages in this {}", self.comic_word()));
                    } else if self.is_book_pages() {
                        // At the place of the text: where the reading stopped,
                        // or where `T` left it.
                        let index = self
                            .reading_place()
                            .and_then(|p| self.book_page_of_place(p))
                            .unwrap_or(0);
                        if self.mode == ViewMode::Image {
                            self.go_to_page(index, false);
                        } else if let Some(c) = &mut self.comic {
                            c.current = index;
                        }
                        let lacking = self
                            .comic
                            .as_ref()
                            .and_then(|c| c.book_fonts())
                            .is_some_and(|f| f.lacking);
                        if lacking && self.mode == ViewMode::Image {
                            self.note = Some(LETTERS_WITHOUT_FONT.into());
                        }
                    } else {
                        self.go_to_page(0, false);
                        if skipped > 0 {
                            self.note = Some(format!(
                                "{skipped} images in a format not read (AVIF, JPEG XL, TIFF, HEIC) left out"
                            ));
                        }
                        // No graphics in the terminal: the text first.
                        if text_first {
                            self.toggle_pdf_text();
                        }
                    }
                }
                comic::Update::Listed(Err(why)) => {
                    // A PDF says it all already (see `pdf::pages::open_failure`).
                    let why = if self.is_pdf() {
                        why
                    } else {
                        format!("Cannot read this comic: {why}")
                    };
                    self.comic_refused(why);
                }
                comic::Update::Relaid => {
                    // What was on the screen is of the book as it was laid
                    // out before: gone, never kept as a page of this one.
                    self.pair = None;
                    self.picture = None;
                    self.image_info = None;
                    // The text read for the search, and its match, were of
                    // the pages before.
                    self.pdf_texts = None;
                    self.pdf_find = None;
                    self.pdf_hit = None;
                    if let Some(c) = &mut self.comic {
                        c.set_pdf_marks(None);
                    }
                    if self.mode == ViewMode::Image {
                        let current = self.comic.as_ref().map_or(0, |c| c.current);
                        self.go_to_page(current, false);
                    }
                }
                comic::Update::Password => self.pdf_password_wanted(),
                comic::Update::Described => {
                    self.comic_check = true;
                    self.refresh_comic_report();
                }
                comic::Update::Identified => self.comic_identified(),
                comic::Update::Page {
                    index,
                    whole,
                    result,
                } => self.comic_page_arrived(index, whole, *result),
            }
        }
        if self.comic.as_mut().is_some_and(comic::Comic::sizes_changed) {
            self.comic_check = true;
        }
        if std::mem::take(&mut self.comic_check) {
            changed |= self.check_spread();
        }
        // A key may have cleared the note while the page is read.
        if self.note.is_none()
            && let Some(c) = self.comic.as_ref().filter(|c| c.reading())
        {
            let reading = match (c.listed(), c.is_pdf()) {
                (true, _) => READING_IMAGE,
                (false, true) => READING_PDF,
                (false, false) => READING_COMIC,
            };
            self.note = Some(reading.into());
            changed = true;
        }
        changed
    }

    /// The comic cannot be read: its bytes, and why.
    fn comic_refused(&mut self, why: String) {
        // A book has its text to fall back on.
        if self.is_book_pages() {
            self.comic = None;
            self.pair = None;
            self.picture = None;
            self.image_info = None;
            self.mode = ViewMode::Rendered;
            self.note = Some(format!("{why}: showing its text"));
            return;
        }
        self.comic = None;
        self.pair = None;
        self.picture = None;
        self.image_info = None;
        self.note = Some(format!("{why}: showing its bytes"));
        if self.mode == ViewMode::Image {
            self.mode = ViewMode::Hex;
            self.top = 0;
            self.left = 0;
        }
    }

    /// The longest side of the picture kept of a page: in the terminal's
    /// graphics, the whole page (see [`comic::WHOLE_PIXELS`]).
    fn comic_keep() -> u32 {
        if crate::graphics::on() {
            image::MAX_SIDE
        } else {
            image::VIEW.keep
        }
    }

    /// Whether two pages of the comic show side by side: the option, and a
    /// frame wider than it is high, in pixels.
    fn spreading(&self) -> bool {
        self.reader_options.spread
            && self.comic.is_some()
            && self.comic_area.is_some_and(|p| {
                u32::from(p.area.2) * u32::from(p.cell.0)
                    > u32::from(p.area.3) * u32::from(p.cell.1)
            })
    }

    /// The frame, or the sizes of the pages, changed: the pages that show
    /// together with the current one, and the joined picture made again for
    /// a frame of another size. True if the screen changed.
    fn check_spread(&mut self) -> bool {
        let spreading = self.spreading();
        let Some(c) = self.comic.as_ref().filter(|c| c.listed() && !c.is_empty()) else {
            return false;
        };
        let wanted = if spreading {
            c.spread_of(c.current)
        } else {
            (c.current, None)
        };
        let now = (c.current, self.pair.as_ref().map(|p| p.right));
        if wanted != now {
            self.go_to_page(c.current, false);
            return true;
        }
        let place = self.comic_area.filter(|_| crate::graphics::on());
        let stale = self
            .pair
            .as_ref()
            .is_some_and(|p| p.for_place.is_some() && p.for_place != place);
        stale && self.join_pair()
    }

    /// Shows page `index` of the comic: at once if it was kept, else once it
    /// is read; with two pages side by side, the two that go together with
    /// it. The zoom stays; the page opens at its top, or at its bottom when
    /// going back over an enlarged one (`from_end`).
    fn go_to_page(&mut self, index: usize, from_end: bool) {
        let spreading = self.spreading();
        let keep = Self::comic_keep();
        let Some(c) = &mut self.comic else { return };
        if c.is_empty() {
            return;
        }
        let index = index.min(c.len() - 1);
        // The pages on the screen: shown again, or kept.
        let was = c.current;
        let mut held: Vec<(usize, comic::Decoded)> = Vec::new();
        match self.pair.take() {
            Some(pair) => {
                let [left, right] = pair.pages;
                held.extend(left.map(|d| (was, d)));
                held.extend(right.map(|d| (pair.right, d)));
                self.picture = None;
                self.image_info = None;
            }
            None => {
                if let (Some(info), Some(picture)) = (self.image_info.take(), self.picture.take()) {
                    held.push((was, (info, picture)));
                }
            }
        }
        let (left, right) = if spreading {
            c.spread_of(index)
        } else {
            (index, None)
        };
        c.current = left;
        c.set_partner(right);
        let mut take = |i: usize, c: &mut comic::Comic| match held.iter().position(|(h, _)| *h == i)
        {
            Some(at) => Some(held.swap_remove(at).1),
            None => c.take_kept(i),
        };
        let left_page = take(left, c);
        let right_page = right.and_then(|r| take(r, c));
        if left_page.is_none() {
            c.read(left, keep, false);
        }
        if right.is_some() && right_page.is_none() {
            c.read_partner(keep);
        }
        for (i, decoded) in held {
            c.keep(i, decoded);
        }
        self.picture_shown = None;
        self.whole_image_asked = false;
        self.panel = None;
        self.panel_left = None;
        self.panel_wanted = None;
        // A part picked with the mouse is of that page only.
        if self.picked {
            self.picked = false;
            self.picture_view = image::View::default();
        }
        self.picking = None;
        self.picture_view.center = (0.5, if from_end { 1.0 } else { 0.0 });
        let ready = match right {
            Some(right) => {
                self.pair = Some(Pair {
                    right,
                    pages: [left_page, right_page],
                    for_place: None,
                });
                self.join_pair()
            }
            None => match left_page {
                Some((info, picture)) => {
                    self.image_info = Some(info);
                    self.picture = Some(picture);
                    if let Some(c) = &mut self.comic {
                        c.read_ahead(keep);
                    }
                    true
                }
                None => false,
            },
        };
        if ready {
            if self.note.as_deref() == Some(READING_IMAGE) {
                self.note = None;
            }
        } else {
            self.note = Some(READING_IMAGE.into());
        }
    }

    /// Joins the two pages of the pair into the picture on the screen, once
    /// both are read: made the size it shows at, with the terminal's
    /// graphics, or as large as the pages when it is to be enlarged. True if
    /// they were joined.
    fn join_pair(&mut self) -> bool {
        let rtl = self.comic_rtl();
        let Some(pair) = &mut self.pair else {
            return false;
        };
        let [Some(left), Some(right)] = &pair.pages else {
            return false;
        };
        let info = left.0.clone();
        // From right to left, the page read first goes on the right.
        let (left, right) = if rtl { (right, left) } else { (left, right) };
        let place = self.comic_area.filter(|_| crate::graphics::on());
        let whole = self.whole_image_asked || self.picture_view.enlarged();
        let original = image::joined_original(left.1.original(), right.1.original());
        let size = place.filter(|_| !whole).and_then(|p| {
            crate::graphics::whole_size(original, original, (p.area.2, p.area.3), p.cell)
        });
        let joined = image::Picture::join(&left.1, &right.1, size, JOINED_PIXELS);
        pair.for_place = size.and(place);
        self.image_info = Some(info);
        self.picture = Some(joined);
        if whole {
            self.whole_image_asked = true;
        }
        if self.note.as_deref() == Some(READING_IMAGE) {
            self.note = None;
        }
        if let Some(c) = &mut self.comic {
            c.read_ahead(Self::comic_keep());
        }
        self.show_wanted_panel();
        true
    }

    /// The last page on the screen: the one on the right of two, or the
    /// current one.
    fn last_shown(&self) -> usize {
        match (&self.pair, &self.comic) {
            (Some(pair), _) => pair.right,
            (None, Some(c)) => c.current,
            (None, None) => 0,
        }
    }

    /// `]` and `[`: the next panel of the page and the one before, found by
    /// its gutters (`comic::panels`); past the last, the first of the next
    /// page, and before the first, the last of the page before. When the
    /// reader asked for it (`page_first`), each page shows whole before its
    /// panels, going forward and back alike. A page with no panels found
    /// shows whole, and the next `]` goes on.
    fn panel_step(&mut self, forward: bool) {
        let Some(c) = &self.comic else { return };
        self.by_panels = true;
        let (current, last) = (c.current, c.len().saturating_sub(1));
        let shown = self.last_shown();
        if self.picture.is_none() {
            self.note = Some(READING_IMAGE.into());
            return;
        }
        let count = self.panel_parts().len();
        let page_first = self.reader_options.page_first;
        // After a click showed the page whole, from the panel read before it.
        if self.panel.is_none() {
            self.panel = self.panel_left.take().filter(|i| *i < count);
        }
        // The page whole comes before its panels: back from the first panel,
        // the page whole; back from the page whole, the page before.
        if page_first && !forward && self.panel == Some(0) {
            self.panel = None;
            self.panel_left = None;
            self.picked = false;
            self.picture_view = image::View::default();
            return;
        }
        let next = match (self.panel, forward) {
            (None, true) => (count > 0).then_some(0),
            (None, false) if page_first => None,
            (None, false) => count.checked_sub(1),
            (Some(i), true) => Some(i + 1),
            (Some(i), false) => i.checked_sub(1),
        };
        if let Some(i) = next.filter(|i| *i < count) {
            self.show_panel(i);
            return;
        }
        match forward {
            true if shown < last => self.go_to_page(shown + 1, false),
            false if current > 0 => self.go_to_page(current - 1, false),
            true => {
                self.note = Some(format!("The last page of the {}", self.comic_word()));
                return;
            }
            false => {
                self.note = Some(format!("The first page of the {}", self.comic_word()));
                return;
            }
        }
        // Forward, the page whole first: the next `]` goes to its first
        // panel. Back, its last panel, which comes after it.
        if !(page_first && forward) {
            self.panel_wanted = Some(forward);
            self.show_wanted_panel();
        }
    }

    /// The panel wanted of the page that just came: its first or its last;
    /// a page with no panels found says so and shows whole.
    fn show_wanted_panel(&mut self) {
        let (Some(first), Some(_)) = (self.panel_wanted, &self.picture) else {
            return;
        };
        self.panel_wanted = None;
        match self.panel_parts().len() {
            0 => {
                self.note =
                    Some("No panels found on this page: ] goes on, a drag picks one".into());
            }
            n => self.show_panel(if first { 0 } else { n - 1 }),
        }
    }

    /// Shows panel `i` of the page alone, as large as it fits, as a part
    /// picked with the mouse is.
    fn show_panel(&mut self, i: usize) {
        let (Some(picture), Some(place)) = (&self.picture, self.picture_place) else {
            return;
        };
        let Some(&(x0, y0, x1, y1)) = self.panel_parts().get(i) else {
            return;
        };
        let original = picture.original();
        let frame = (
            u32::from(place.area.2) * u32::from(place.cell.0),
            u32::from(place.area.3) * u32::from(place.cell.1),
        );
        // The scale that fits the page whole, as the screen reckons it.
        let fit = if crate::graphics::on() {
            (f64::from(frame.0) / f64::from(original.0.max(1)))
                .min(f64::from(frame.1) / f64::from(original.1.max(1)))
                .min(1.0)
        } else {
            image::blocks_fit(original, frame)
        };
        self.picture_view = image::framing((x0, y0), (x1, y1), original, frame, fit);
        self.picked = true;
        self.panel = Some(i);
        if self
            .note
            .as_deref()
            .is_some_and(|n| n.starts_with("No panels"))
        {
            self.note = None;
        }
        self.want_whole_image();
    }

    /// The panel that shows (from 1) and how many the page has.
    pub fn comic_panel(&self) -> Option<(usize, usize)> {
        let i = self.panel?;
        self.picture.as_ref()?;
        Some((i + 1, self.panel_parts().len()))
    }

    /// The pages are cut into a grid (see [`Viewer::comic_panel`]: parts,
    /// not panels).
    pub fn comic_grid(&self) -> bool {
        self.grid.is_some()
    }

    /// What `]` and `[` go through: the panels found on the page, or the
    /// parts of the grid the reader chose, on each of two pages side by
    /// side.
    fn panel_parts(&self) -> Vec<(f64, f64, f64, f64)> {
        let Some(picture) = &self.picture else {
            return Vec::new();
        };
        let rtl = self.comic_rtl();
        let Some((rows, cols)) = self.grid.and_then(comic::panels::grid_shape) else {
            return if rtl {
                picture.parts_rtl().to_vec()
            } else {
                picture.parts().to_vec()
            };
        };
        let grid = |x0, x1| comic::panels::grid(rows, cols, x0, x1, rtl);
        match picture.spine() {
            // Each page cut, the one read first first.
            Some(spine) if rtl => [grid(spine, 1.0), grid(0.0, spine)].concat(),
            Some(spine) => [grid(0.0, spine), grid(spine, 1.0)].concat(),
            None => grid(0.0, 1.0),
        }
    }

    /// `2`, `4`, `6` or `8`: the pages cut into a grid of that many parts,
    /// and its first part shown; `0`, the panels found again and the page
    /// whole.
    fn set_grid(&mut self, grid: Option<u8>) {
        self.grid = grid;
        self.by_panels = grid.is_some();
        self.panel = None;
        self.panel_left = None;
        self.picked = false;
        self.picture_view = image::View::default();
        if grid.is_some() {
            if self.picture.is_some() {
                self.show_panel(0);
            } else {
                self.panel_wanted = Some(true);
            }
        }
    }

    /// A page read: it takes the screen if it is still the one wanted, or
    /// the note says why it cannot. The whole image, read to enlarge one,
    /// takes the place of the smaller; if it does not come, that one stays.
    fn comic_page_arrived(&mut self, index: usize, whole: bool, result: comic::PageRead) {
        let Some(c) = &mut self.comic else { return };
        if let Some(pair) = &mut self.pair
            && !whole
            && (index == c.current || index == pair.right)
        {
            let slot = usize::from(index != c.current);
            let why = match result {
                Some(Ok(decoded)) => {
                    pair.pages[slot] = Some(decoded);
                    self.join_pair();
                    return;
                }
                Some(Err(why)) => format!("Page {}: {why}", index + 1),
                None => format!("Page {} cannot be read", index + 1),
            };
            // The two cannot show: the one on the left alone, if it can.
            let [left, _] = std::mem::take(&mut pair.pages);
            self.pair = None;
            c.set_partner(None);
            if let (1, Some((info, picture))) = (slot, left) {
                self.image_info = Some(info);
                self.picture = Some(picture);
                c.read_ahead(Self::comic_keep());
            }
            self.note = Some(why);
            return;
        }
        if index != c.current {
            if let (false, Some(Ok(decoded))) = (whole, result) {
                c.keep(index, decoded);
            }
            return;
        }
        if self.note.as_deref() == Some(READING_IMAGE) {
            self.note = None;
        }
        match result {
            Some(Ok((info, picture))) => {
                self.image_info = Some(info);
                self.picture = Some(picture);
                c.read_ahead(Self::comic_keep());
                self.show_wanted_panel();
            }
            _ if whole => {}
            Some(Err(why)) => {
                self.image_info = None;
                self.picture = None;
                self.note = Some(format!("Page {}: {why}", index + 1));
            }
            None => {
                self.image_info = None;
                self.picture = None;
                self.note = Some(format!("Page {} cannot be read", index + 1));
            }
        }
    }

    /// A key of a comic: Space and PgDn go down an enlarged page and then to
    /// the next (from panel to panel, while a panel shows), PgUp and
    /// Backspace up and then to the one before, Home and
    /// End to the first and the last, the arrows from page to page when the
    /// page shows whole. `None` for the keys left to the picture and the
    /// viewer.
    fn comic_key(&mut self, key: KeyEvent) -> Option<Action> {
        if self.pdf_contents.is_some() {
            self.pdf_contents_key(key);
            return Some(Action::None);
        }
        let c = self.comic.as_ref()?;
        if !c.listed()
            || key
                .modifiers
                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
        {
            return None;
        }
        let (current, last) = (c.current, c.len().saturating_sub(1));
        // A book in pages: its contents and chapters as a PDF's, its type
        // larger and smaller, night; no panels, grid nor turns.
        if c.is_book() {
            let mut view = c.pdf_view();
            if self.reader.as_ref().is_some_and(|r| r.notes_view.is_some()) {
                self.notes_key(key);
                return Some(Action::None);
            }
            if let Some((from, to)) = self.pdf_back
                && key.code == KeyCode::Backspace
                && c.current == to
            {
                self.pdf_back = None;
                self.go_to_page(from, false);
                self.note = Some(format!("Back at page {}", from + 1));
                return Some(Action::None);
            }
            if key.code == KeyCode::Esc && self.pdf_find.is_some() {
                self.pdf_find = None;
                self.note = Some("Search stopped".into());
                return Some(Action::None);
            }
            match key.code {
                KeyCode::Char(c @ ('}' | '{')) => {
                    match self.pdf_pattern.clone() {
                        Some(pattern) => self.pdf_search_next(pattern, c == '}'),
                        None => self.note = Some("Nothing searched yet: / searches".into()),
                    }
                    return Some(Action::None);
                }
                KeyCode::Enter => {
                    self.open_page_notes();
                    return Some(Action::None);
                }
                KeyCode::Char('j' | 'J') => {
                    self.toggle_join();
                    return Some(Action::None);
                }
                KeyCode::Char('Y') => {
                    self.next_book_font();
                    return Some(Action::None);
                }
                KeyCode::Tab => {
                    self.open_pdf_contents();
                    return Some(Action::None);
                }
                KeyCode::Char(']') => {
                    self.pdf_chapter(true);
                    return Some(Action::None);
                }
                KeyCode::Char('[') => {
                    self.pdf_chapter(false);
                    return Some(Action::None);
                }
                KeyCode::Char('+' | '=' | '-' | '0') => {
                    self.book_scale_key(key.code);
                    return Some(Action::None);
                }
                KeyCode::Char('2' | '4' | '6' | '8' | '>' | '<' | 'x' | 'X' | '1') => {
                    return Some(Action::None);
                }
                KeyCode::Char('n' | 'N') => {
                    view.night = !view.night;
                    self.set_pdf_view(view);
                    self.note = Some(if view.night {
                        "Night: the colors turned over (N: as printed)".into()
                    } else {
                        "As printed (N: night)".into()
                    });
                    return Some(Action::None);
                }
                _ => {}
            }
        }
        // A PDF has no panels nor grid: its `]` and `[` will be its chapters
        // (docs/plans/viewer-pdf.md, stage 4). It turns, loses its margins
        // and goes dark.
        if c.is_pdf() {
            let mut view = c.pdf_view();
            if let Some((from, to)) = self.pdf_back
                && key.code == KeyCode::Backspace
                && c.current == to
            {
                self.pdf_back = None;
                self.go_to_page(from, false);
                self.note = Some(format!("Back at page {}", self.pdf_page_name(from)));
                return Some(Action::None);
            }
            // A note of before (a match, the text, a turn) gives way to the
            // number of the page once it turns.
            if matches!(
                key.code,
                KeyCode::Char(' ')
                    | KeyCode::PageDown
                    | KeyCode::PageUp
                    | KeyCode::Backspace
                    | KeyCode::Left
                    | KeyCode::Right
                    | KeyCode::Home
                    | KeyCode::End
            ) && self.pdf_find.is_none()
                && self.pdf_reading_text.is_none()
            {
                self.note = None;
            }
            if key.code == KeyCode::Esc && self.pdf_find.is_some() {
                self.pdf_find = None;
                self.note = Some("Search stopped".into());
                return Some(Action::None);
            }
            if key.code == KeyCode::Esc && self.pdf_reading_text.is_some() {
                self.pdf_reading_text = None;
                self.note = Some("Stopped reading the text".into());
                return Some(Action::None);
            }
            let note = match key.code {
                KeyCode::Char(c @ ('}' | '{')) => {
                    match self.pdf_pattern.clone() {
                        Some(pattern) => self.pdf_search_next(pattern, c == '}'),
                        None => self.note = Some("Nothing searched yet: / searches".into()),
                    }
                    return Some(Action::None);
                }
                KeyCode::Tab => {
                    self.open_pdf_contents();
                    return Some(Action::None);
                }
                KeyCode::Char(']') => {
                    self.pdf_chapter(true);
                    return Some(Action::None);
                }
                KeyCode::Char('[') => {
                    self.pdf_chapter(false);
                    return Some(Action::None);
                }
                KeyCode::Char('2' | '4' | '6' | '8') => return Some(Action::None),
                KeyCode::Char('>') => {
                    view.turns = (view.turns + 1) % 4;
                    turned_note(view.turns)
                }
                KeyCode::Char('<') => {
                    view.turns = (view.turns + 3) % 4;
                    turned_note(view.turns)
                }
                KeyCode::Char('x' | 'X') => {
                    view.crop = !view.crop;
                    if view.crop {
                        "The white margins cut (X: the whole page)".into()
                    } else {
                        "The whole page (X: the white margins cut)".into()
                    }
                }
                KeyCode::Char('n' | 'N') => {
                    view.night = !view.night;
                    if view.night {
                        "Night: the colors turned over (N: as printed)".into()
                    } else {
                        "As printed (N: night)".into()
                    }
                }
                _ => String::new(),
            };
            if !note.is_empty() {
                self.set_pdf_view(view);
                self.note = Some(note);
                return Some(Action::None);
            }
        }
        // The page after those on the screen.
        let next = self.last_shown() + 1;
        // From right to left the pages turn to the left: ← goes on.
        let code = match (key.code, self.comic_rtl()) {
            (KeyCode::Left, true) => KeyCode::Right,
            (KeyCode::Right, true) => KeyCode::Left,
            (code, _) => code,
        };
        let enlarged = self.picture.is_some() && self.picture_view.enlarged();
        // How far down the page shows, when it is enlarged.
        let shown = self.picture_shown.filter(|_| enlarged);
        // The top and the bottom of what may show: the page, or the part
        // picked with the mouse.
        let (top, bottom) = self.picture_view.bounds.map_or((0.0, 1.0), |b| (b.1, b.3));
        let at_top = shown.is_none_or(|s| s.center.1 - s.span.1 / 2.0 <= top + 1e-6);
        let at_bottom = shown.is_none_or(|s| s.center.1 + s.span.1 / 2.0 >= bottom - 1e-6);
        let step = shown.map_or(0.0, |s| s.span.1 * 0.9);
        // Reading panel by panel (`]`, or the grid): Space and PgDn go to the
        // next panel and PgUp and Backspace to the one before, as `]` and
        // `[` do; past the last panel of the last page, Space goes on as
        // ever (to the next tagged file).
        if self.panel.is_some() || self.by_panels {
            let count = self.panel_parts().len();
            let at_end = self.panel == Some(count.saturating_sub(1)) && next > last;
            match key.code {
                KeyCode::Char(' ') | KeyCode::PageDown if !at_end => {
                    self.panel_step(true);
                    return Some(Action::None);
                }
                KeyCode::PageUp | KeyCode::Backspace => {
                    self.panel_step(false);
                    return Some(Action::None);
                }
                _ => {}
            }
        }
        match code {
            KeyCode::Char(' ') | KeyCode::PageDown => {
                if !at_bottom {
                    self.picture_view.center.1 += step;
                } else if next <= last {
                    self.go_to_page(next, false);
                } else if key.code == KeyCode::Char(' ') {
                    // Among tagged files, Space goes on to the next one.
                    self.note = Some(format!("The last page of the {}", self.comic_word()));
                    return Some(Action::NextFile);
                } else {
                    self.note = Some(format!("The last page of the {}", self.comic_word()));
                }
            }
            KeyCode::PageUp | KeyCode::Backspace => {
                if !at_top {
                    self.picture_view.center.1 -= step;
                } else if current > 0 {
                    self.go_to_page(current - 1, enlarged);
                } else {
                    self.note = Some(format!("The first page of the {}", self.comic_word()));
                }
            }
            KeyCode::Right if !enlarged => {
                if next <= last {
                    self.go_to_page(next, false);
                } else {
                    self.note = Some(format!("The last page of the {}", self.comic_word()));
                }
            }
            KeyCode::Left if !enlarged => {
                if current > 0 {
                    self.go_to_page(current - 1, false);
                } else {
                    self.note = Some(format!("The first page of the {}", self.comic_word()));
                }
            }
            KeyCode::Home => self.go_to_page(0, false),
            KeyCode::End => self.go_to_page(last, false),
            KeyCode::Char(n @ ('2' | '4' | '6' | '8')) => {
                self.set_grid(Some(n as u8 - b'0'));
            }
            KeyCode::Char('0') => self.set_grid(None),
            KeyCode::Char('m' | 'M') => self.toggle_rtl(),
            KeyCode::Char(']') => self.panel_step(true),
            KeyCode::Char('[') => self.panel_step(false),
            // As wide as the screen, to read; again, the page whole.
            KeyCode::Char('w' | 'W') => {
                self.picked = false;
                self.panel = None;
                self.panel_left = None;
                self.by_panels = false;
                let view = &mut self.picture_view;
                if view.width && view.scale.is_none() {
                    *view = image::View::default();
                } else {
                    *view = image::View {
                        width: true,
                        center: (0.5, 0.0),
                        ..image::View::default()
                    };
                    self.want_whole_image();
                }
            }
            _ => return None,
        }
        Some(Action::None)
    }

    /// The page of the comic on the screen (from 1) and how many there are.
    pub fn comic_page(&self) -> Option<(usize, usize)> {
        let c = self
            .comic
            .as_ref()
            .filter(|c| c.listed() && !c.is_empty())?;
        Some((c.current + 1, c.len()))
    }

    /// The comic is read from right to left (a manga): as `M` chose, else as
    /// its `ComicInfo.xml` says.
    pub fn comic_rtl(&self) -> bool {
        self.comic.as_ref().is_some_and(comic::Comic::rtl)
    }

    /// `M`: the comic read the other way, kept with it when it is
    /// remembered (`R`). The pages on the screen are laid out again.
    fn toggle_rtl(&mut self) {
        let Some(c) = &mut self.comic else { return };
        let rtl = !c.rtl();
        // Only a choice against what the comic says is kept.
        c.memory.rtl = (rtl != c.info_rtl()).then_some(rtl);
        c.memory.moved = true;
        let current = c.current;
        self.go_to_page(current, false);
        self.note = Some(if rtl {
            "Right to left (M: left to right)".into()
        } else {
            "Left to right (M: right to left)".into()
        });
    }

    /// The page on the right (from 1), when two show side by side.
    pub fn comic_right(&self) -> Option<usize> {
        self.pair.as_ref().map(|p| p.right + 1)
    }

    /// The name of the page on the screen, as the archive has it.
    pub fn comic_page_name(&self) -> Option<&str> {
        let c = self.comic.as_ref()?;
        // The pages of a PDF have no names (the footer says their number).
        c.page(c.current)
            .map(|p| p.name.as_str())
            .filter(|n| !n.is_empty())
    }

    /// G in a comic: page `number` (from 1).
    pub fn goto_page(&mut self, number: usize) {
        let Some((_, total)) = self.comic_page() else {
            return;
        };
        if number == 0 || number > total {
            self.note = Some(format!(
                "No page {number}: the {} has {total}",
                self.comic_word()
            ));
            return;
        }
        self.go_to_page(number - 1, false);
    }

    /// A key of the picture's own: `+` and `-` enlarge and reduce, `0` fits
    /// it whole, `1` shows a pixel of the image in each of the screen, the
    /// arrows move over an enlarged one. `None` for the keys left to the
    /// viewer.
    fn picture_key(&mut self, key: KeyEvent) -> Option<Action> {
        const STEP: f64 = 1.5;
        if key
            .modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
        {
            return None;
        }
        self.picture.as_ref()?;
        let shown = self.picture_shown?;
        // The zoom of the keys starts from what shows, over the whole page.
        if matches!(key.code, KeyCode::Char('+' | '=' | '-' | '0' | '1')) {
            self.picked = false;
            self.panel = None;
            self.panel_left = None;
            self.picture_view.bounds = None;
        }
        let view = &mut self.picture_view;
        match key.code {
            KeyCode::Char('+' | '=') => {
                if shown.scale >= image::MAX_SCALE {
                    self.note = Some("As large as a picture is shown".into());
                } else {
                    view.scale = Some((shown.scale * STEP).min(image::MAX_SCALE));
                    view.width = false;
                    self.want_whole_image();
                }
            }
            // As wide as the frame, it goes down from the scale that shows.
            KeyCode::Char('-') => match view.scale.or(view.width.then_some(shown.scale)) {
                None => self.note = Some("The whole picture shows already".into()),
                // Down to the size that fits it whole, never smaller.
                Some(scale) if scale / STEP <= shown.fit * 1.0001 => *view = image::View::default(),
                Some(scale) => {
                    view.scale = Some(scale / STEP);
                    view.width = false;
                }
            },
            KeyCode::Char('0') => *view = image::View::default(),
            KeyCode::Char('1') => {
                view.scale = Some(1.0);
                view.width = false;
                self.want_whole_image();
            }
            KeyCode::Left | KeyCode::Right | KeyCode::Up | KeyCode::Down if view.enlarged() => {
                // A quarter of what shows, each way.
                let (dx, dy) = (shown.span.0 / 4.0, shown.span.1 / 4.0);
                match key.code {
                    KeyCode::Left => view.center.0 -= dx,
                    KeyCode::Right => view.center.0 += dx,
                    KeyCode::Up => view.center.1 -= dy,
                    _ => view.center.1 += dy,
                }
            }
            KeyCode::PageUp | KeyCode::PageDown if view.enlarged() => {
                let dy = shown.span.1 * 0.9;
                view.center.1 += if key.code == KeyCode::PageUp { -dy } else { dy };
            }
            _ => return None,
        }
        Some(Action::None)
    }

    /// The picture of an image file, once decoded.
    pub fn picture(&self) -> Option<&image::Picture> {
        self.picture.as_ref()
    }

    /// What the header of the image says, once decoded.
    pub fn image_info(&self) -> Option<&image::Info> {
        self.image_info.as_ref()
    }

    /// Reads the text as a tree, if it is JSON, YAML or TOML and all of it is
    /// here. Anything else leaves the text, and the note says why.
    fn build_tree(&mut self) -> bool {
        self.tree = None;
        self.tree_cursor = 0;
        let Some(format) = self.tree_format else {
            return false;
        };
        if self.cut || self.windowed() {
            self.note
                .get_or_insert_with(|| "Too large for the tree: showing the text".to_string());
            return false;
        }
        let text = charset::decode(&self.data, self.charset);
        let time = self.load.limits.time;
        match crate::panic_guard::catch(|| tree::parse(format, &text, time)) {
            Some(Ok(t)) => self.tree = Some(t),
            Some(Err(why)) => {
                self.note
                    .get_or_insert_with(|| format!("{why}: showing the text"));
            }
            None => {
                self.note.get_or_insert_with(|| {
                    "Could not read this as a tree: showing the text".into()
                });
            }
        }
        self.tree.is_some()
    }

    /// The path of the node under the cursor, for the footer.
    pub fn tree_path(&self) -> Option<String> {
        let t = self.tree.as_ref().filter(|_| self.mode == ViewMode::Tree)?;
        let id = *t.rows().get(self.tree_cursor)?;
        Some(tree::shown(&t.path(id)))
    }

    /// Keeps the cursor of the tree on a row, and that row on the screen.
    fn tree_settle(&mut self) {
        let Some(t) = &self.tree else { return };
        let n = t.rows().len();
        self.tree_cursor = self.tree_cursor.min(n.saturating_sub(1));
        let page = self.page.max(1);
        if self.tree_cursor < self.top {
            self.top = self.tree_cursor;
        } else if self.tree_cursor >= self.top + page {
            self.top = self.tree_cursor + 1 - page;
        }
        self.top = self.top.min(n.saturating_sub(1));
    }

    /// Puts the cursor on node `id`, opening what is above it.
    fn tree_show(&mut self, id: u32) {
        let Some(t) = &mut self.tree else { return };
        t.reveal(id);
        if let Some(row) = t.row_of(id) {
            self.tree_cursor = row;
            // Centered, like a search match in the text.
            let page = self.page.max(1);
            if row < self.top || row >= self.top + page {
                self.top = row.saturating_sub(page / 2);
            }
        }
        self.tree_settle();
    }

    /// A key of the tree's own; `None` for the keys it leaves to the viewer.
    fn tree_key(&mut self, key: KeyEvent) -> Option<Action> {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        if ctrl || alt {
            return None;
        }
        let page = self.page.max(1);
        let t = self.tree.as_mut()?;
        let n = t.rows().len();
        let id = t.rows().get(self.tree_cursor).copied();
        match key.code {
            KeyCode::Up => self.tree_cursor = self.tree_cursor.saturating_sub(1),
            KeyCode::Down => self.tree_cursor = (self.tree_cursor + 1).min(n.saturating_sub(1)),
            KeyCode::PageUp => {
                self.tree_cursor = self.tree_cursor.saturating_sub(page);
                self.top = self.top.saturating_sub(page);
            }
            KeyCode::PageDown => {
                self.tree_cursor = (self.tree_cursor + page).min(n.saturating_sub(1));
                self.top = (self.top + page).min(n.saturating_sub(1));
            }
            KeyCode::Home => {
                self.tree_cursor = 0;
                self.top = 0;
            }
            KeyCode::End => {
                self.tree_cursor = n.saturating_sub(1);
                self.top = n.saturating_sub(page);
            }
            KeyCode::Right => {
                let id = id?;
                if !t.set_open(id, true) && t.has_children(id) {
                    self.tree_cursor += 1;
                }
            }
            KeyCode::Left => {
                let id = id?;
                if !t.set_open(id, false)
                    && let Some(p) = t.parent(id)
                    && let Some(row) = t.row_of(p)
                {
                    self.tree_cursor = row;
                }
            }
            KeyCode::Enter => {
                let id = id?;
                let open = t.is_open(id);
                t.set_open(id, !open);
            }
            KeyCode::Char('*') => t.open_all(id?),
            KeyCode::Char('k' | 'K') => {
                let path = t.path(id?);
                self.note = Some(copied(&path, "the path of the node"));
            }
            KeyCode::Char('c' | 'C') => {
                let id = id?;
                let too_big = |what: &str| {
                    format!(
                        "The {what} is too big to copy: over {} MiB",
                        tree::MAX_COPY >> 20
                    )
                };
                self.note = Some(match t.copy_text(id) {
                    None => too_big("node as JSON"),
                    Some(c) if c.cut && !c.json => {
                        // The tree has only the start of a long text: the
                        // file is read again for all of it.
                        let (format, time) = (t.format, self.load.limits.time);
                        let text = charset::decode(&self.data, self.charset);
                        let whole =
                            crate::panic_guard::catch(|| tree::whole_text(format, &text, id, time));
                        match whole {
                            Some(tree::Whole::Text(s)) => {
                                copied(&tree::for_clipboard(&s), "the value of the node")
                            }
                            Some(tree::Whole::TooBig) => too_big("value"),
                            _ => copied(
                                &c.text,
                                &format!("the first {} characters of the value", tree::MAX_VALUE),
                            ),
                        }
                    }
                    Some(c) if c.cut => copied(
                        &c.text,
                        &format!(
                            "the node as JSON, its texts cut at {} characters",
                            tree::MAX_VALUE
                        ),
                    ),
                    Some(c) if c.json => copied(&c.text, "the node as JSON"),
                    Some(c) => copied(&c.text, "the value of the node"),
                });
            }
            _ => return None,
        }
        self.tree_settle();
        Some(Action::None)
    }

    /// From the tree to the text, at the line of the node under the cursor.
    fn tree_to_text(&mut self) {
        let line = self
            .tree
            .as_ref()
            .and_then(|t| {
                t.rows()
                    .get(self.tree_cursor)
                    .map(|&id| t.node(id).line as usize)
            })
            .unwrap_or(0);
        self.mode = ViewMode::Text;
        self.top = self.row_of_line(line);
        self.sub_top = 0;
        self.left = 0;
    }

    /// From the text to the tree, at the node of the line on top.
    fn text_to_tree(&mut self) {
        let line = self.top_line();
        self.mode = ViewMode::Tree;
        self.left = 0;
        let id = self.tree.as_ref().and_then(|t| t.node_at_line(line));
        if let Some(id) = id {
            self.tree_show(id);
        }
    }

    /// The tree's rows on screen: indentation, fold mark, key and value, in
    /// the colors of their kinds, with the cursor's row reversed.
    fn tree_rows(&mut self, height: usize) -> Vec<StyledRow> {
        self.tree_settle();
        let Some(t) = &self.tree else {
            return Vec::new();
        };
        let colors = self.colors_on || crate::highlight::enabled();
        let tone = |rgb| colors.then(|| crate::highlight::tone(rgb));
        let key_color = tone((114, 159, 207));
        let string_color = tone((78, 154, 6));
        let number_color = tone((6, 152, 154));
        let word_color = tone((173, 127, 168));
        let mark_color = tone((196, 160, 0));
        let dup_color = Some(crate::config::theme().error);
        let width = self.content_width();
        let left = self.left;
        let numbers = self.line_numbers;
        t.rows()
            .iter()
            .enumerate()
            .skip(self.top)
            .take(height)
            .map(|(row, &id)| {
                let node = t.node(id);
                let mut pieces: Vec<(String, Option<Color>)> = Vec::new();
                pieces.push(("  ".repeat(t.depth(id)), None));
                let fold = if !t.has_children(id) {
                    "  "
                } else if t.is_open(id) {
                    "▾ "
                } else {
                    "▸ "
                };
                pieces.push((fold.to_string(), None));
                if let Some(k) = &node.key {
                    pieces.push((tree::shown(k), key_color));
                    pieces.push((": ".to_string(), None));
                }
                if let Some(m) = &node.mark {
                    pieces.push((format!("{} ", tree::shown(m)), mark_color));
                }
                let value_color = match node.value {
                    tree::Value::Str(_) => string_color,
                    tree::Value::Raw(_) => number_color,
                    tree::Value::Bool(_) | tree::Value::Null | tree::Value::Alias(_) => word_color,
                    _ => None,
                };
                pieces.push((t.value_text(id), value_color));
                if node.dup {
                    pieces.push(("  (dup key)".to_string(), dup_color));
                }
                // Only what fits, from the column panned to.
                let mut segments: Vec<Segment> = Vec::new();
                let mut skip = left;
                let mut room = width;
                let cursor = row == self.tree_cursor;
                let look = if cursor {
                    Modifier::REVERSED
                } else {
                    Modifier::empty()
                };
                for (text, color) in pieces {
                    if room == 0 {
                        break;
                    }
                    let chars: String = text.chars().skip(skip).take(room).collect();
                    skip = skip.saturating_sub(text.chars().count());
                    room -= chars.chars().count();
                    if !chars.is_empty() {
                        segments.push((chars, color, false, look));
                    }
                }
                StyledRow {
                    line_num: numbers.then_some(node.line as usize + 1),
                    segments,
                }
            })
            .collect()
    }

    /// Searches the tree's keys and values, open or not, from the cursor (or
    /// from an edge), and opens the way to what it finds.
    fn find_tree(&mut self, pattern: &Pattern, forward: bool, from: Option<u32>) -> bool {
        let Some(t) = &self.tree else { return false };
        let found = t.find(from, forward, |s| pattern.find_in_line(s, 0).is_some());
        match found {
            Some(id) => {
                self.tree_show(id);
                self.hit = Some(Hit {
                    mode: ViewMode::Tree,
                    line: id as usize,
                    start: 0,
                    end: 0,
                });
                true
            }
            None => false,
        }
    }

    /// Reads the text as a document, if it is Markdown and within the limits.
    /// Anything else leaves the source, and the note says why.
    fn render_markdown(&mut self) -> bool {
        self.md = None;
        if let Some(kind) = self.office {
            return self.render_office(kind);
        }
        if self.guide {
            return self.render_guide();
        }
        if self.epub {
            return self.render_epub();
        }
        if self.exe {
            return self.render_binary();
        }
        if self.linux_pkg.is_some() {
            return self.render_linux_pkg();
        }
        if self.cert {
            let (time, budget, width) = (
                self.load.limits.time,
                self.load.limits.output.saturating_mul(16).max(16 << 20),
                self.content_width(),
            );
            let (path, data) = (&self.path, &self.data);
            // Read in a process apart; a fuzz target is not `xy` and cannot
            // be started as one, so there it is read here.
            let read = || {
                if cfg!(fuzzing) {
                    return certs::render(path, data, time, budget, width);
                }
                let report = report_worker::client::certs(&certs::file_name(path), data, time)?;
                Ok(report.doc(time, budget, width))
            };
            match crate::panic_guard::catch(read) {
                Some(Ok(doc)) => self.md = Some(doc),
                Some(Err(why)) => {
                    self.note.get_or_insert(why);
                }
                None => {
                    self.note
                        .get_or_insert_with(|| "Could not read this certificate or key".into());
                }
            }
            return self.md.is_some();
        }
        if let Some(kind) = self.media {
            return self.render_media(kind);
        }
        if self.torrent {
            let (time, budget, width) = (
                self.load.limits.time,
                self.load.limits.output.saturating_mul(16).max(16 << 20),
                self.content_width(),
            );
            let data = &self.data;
            // In the process apart, as a certificate is.
            let read = || {
                let report = if cfg!(fuzzing) {
                    torrent::report(data)?
                } else {
                    report_worker::client::torrent(data, time)?
                };
                Ok::<_, String>(report.doc(time, budget, width))
            };
            match crate::panic_guard::catch(read) {
                Some(Ok(doc)) => self.md = Some(doc),
                Some(Err(why)) => {
                    self.note.get_or_insert(why);
                }
                None => {
                    self.note
                        .get_or_insert_with(|| "Could not read this torrent".into());
                }
            }
            return self.md.is_some();
        }
        if !self.md_file {
            return false;
        }
        if self.data.len() > markdown::MAX_INPUT || self.windowed() {
            if self.note.is_none() {
                self.note = Some(format!(
                    "Too large to render (over {} MiB): showing the source",
                    markdown::MAX_INPUT >> 20
                ));
            }
            return false;
        }
        let text = charset::decode(&self.data, self.charset);
        let limits = self.load.limits;
        let budget = limits.output.min(markdown::MAX_INPUT).saturating_mul(16);
        let width = self.content_width();
        let doc = if self.notebook {
            match crate::panic_guard::catch(|| jupyter::render(&text, limits.time, budget, width)) {
                Some(Ok(doc)) => Some(doc),
                Some(Err(why)) => {
                    self.note.get_or_insert(why);
                    None
                }
                None => None,
            }
        } else {
            crate::panic_guard::catch(|| {
                let mut doc = markdown::parse_file(&text, limits.time, budget);
                doc.layout(width);
                doc
            })
        };
        self.md = doc.filter(|d| !d.is_empty_cut());
        if self.md.is_none() && self.note.is_none() {
            self.note = Some("Could not render this file: showing the source".into());
        }
        self.md.is_some()
    }

    /// An Office document as a document: from the bytes read when they are
    /// all of it, else (with V) from the file. Anything else leaves the
    /// bytes, and the note says why.
    fn render_office(&mut self, kind: office::Kind) -> bool {
        // Autoview reads little and must be quick: a small part and a small
        // whole, from what it read.
        let autoview = !self.load.asked;
        let (part, total) = if autoview {
            (4 << 20, 4 << 20)
        } else {
            (64 << 20, 256 << 20)
        };
        let limits = office::Limits {
            part,
            total,
            time: self.load.limits.time,
            budget: self.load.limits.output.saturating_mul(16).max(16 << 20),
        };
        let width = self.content_width();
        let result = if !self.cut {
            let data = &self.data;
            crate::panic_guard::catch(|| {
                office::render(std::io::Cursor::new(data.as_slice()), kind, limits, width)
            })
        } else if self.on_disk && !autoview && self.compression.is_none() {
            let path = self.path.clone();
            crate::panic_guard::catch(|| {
                let file = File::open(&path).map_err(|e| format!("Cannot read the file: {e}"))?;
                office::render(std::io::BufReader::new(file), kind, limits, width)
            })
        } else {
            if self.note.is_none() {
                self.note = Some("Too big to read here: V shows it as a document".into());
            }
            return false;
        };
        match result {
            Some(Ok(doc)) => self.md = Some(doc),
            Some(Err(why)) => {
                self.note.get_or_insert(why);
            }
            None => {
                self.note.get_or_insert_with(|| {
                    "Could not read this document: showing the bytes".into()
                });
            }
        }
        self.md.is_some()
    }

    /// The file is a song or a video: P plays it.
    pub fn media(&self) -> Option<crate::players::Kind> {
        self.media
    }

    /// A song or a video as a page: what it says of itself (`crate::meta`,
    /// which reads only its tags and headers, with limits), its size, and
    /// how P plays it. Only from the disk: elsewhere its bytes are shown.
    fn render_media(&mut self, kind: crate::players::Kind) -> bool {
        use crate::players::Kind;
        if !self.on_disk {
            return false;
        }
        let m = crate::meta::read(&self.path);
        let mut d = doc_events::DocEvents::new(1000);
        d.heading(
            1,
            match kind {
                Kind::Audio => "Audio",
                Kind::Video => "Video",
            },
        );
        let mut said = false;
        for (label, value) in [
            ("Title", &m.title),
            ("Artist", &m.artist),
            ("Album", &m.album),
        ] {
            if let Some(value) = value {
                d.field(label, value);
                said = true;
            }
        }
        if let Some(year) = m.year {
            d.field("Year", &year.to_string());
            said = true;
        }
        if let Some(seconds) = m.duration {
            d.field("Duration", &duration(seconds));
            said = true;
        }
        if let (Some(w), Some(h)) = (m.width, m.height) {
            d.field("Picture", &format!("{w} × {h}"));
            said = true;
        }
        d.field(
            "Size",
            &format!(
                "{} ({} bytes)",
                crate::usage::size(self.size),
                crate::info::group(self.size)
            ),
        );
        if !said {
            d.paragraph(match kind {
                Kind::Audio => {
                    "No tags that Xylem reads (it reads those of MP3, FLAC, Ogg, Opus and M4A)."
                }
                Kind::Video => "Nothing that Xylem reads (it reads MP4, M4V and MOV).",
            });
        }
        d.paragraph(match kind {
            Kind::Audio => {
                "P plays it inside Xylem's frame, with mpv or the player of [players]. H shows its bytes."
            }
            Kind::Video => {
                "P plays it inside Xylem's frame, in colored blocks; Alt+P with the whole terminal, in pictures where the terminal draws them. H shows its bytes."
            }
        });
        let report = doc_events::Report {
            events: d.events,
            cut: false,
        };
        let budget = self.load.limits.output.saturating_mul(16).max(16 << 20);
        self.md = Some(report.doc(self.load.limits.time, budget, self.content_width()));
        true
    }

    /// An executable as a report: from the bytes read when they are all of
    /// it; else, with V, from the file, read only where the report needs it
    /// (256 MiB at most in all); in Autoview, from its start, and the report
    /// says it may miss things.
    fn render_binary(&mut self) -> bool {
        /// What a report may read of a file, in all.
        const MAX_BINARY: u64 = 256 << 20;
        let autoview = !self.load.asked;
        if self.cut && !autoview && !self.on_disk {
            // Read from the file once it is known to be on disk (`open`).
            return false;
        }
        let (time, budget, width) = (
            self.load.limits.time,
            self.load.limits.output.saturating_mul(16).max(16 << 20),
            self.content_width(),
        );
        let from_file = self.cut && !autoview && self.compression.is_none();
        let (data, cut, path) = (&self.data, self.cut, &self.path);
        // Read in a process apart; a fuzz target is not `xy` and cannot be
        // started as one, so there it is read here.
        let result = crate::panic_guard::catch(|| {
            if cfg!(fuzzing) {
                return if from_file {
                    binaries::render_file(path, MAX_BINARY, time, budget, width)
                } else {
                    binaries::render(data, cut, time, budget, width)
                };
            }
            let report = if from_file {
                report_worker::client::binary_file(path, MAX_BINARY, time)
            } else {
                report_worker::client::binary(data, cut, time)
            }?;
            Ok(report.doc(time, budget, width))
        });
        match result {
            Some(Ok(doc)) => self.md = Some(doc),
            Some(Err(why)) => {
                self.note
                    .get_or_insert_with(|| format!("{why}: showing the bytes"));
            }
            None => {
                self.note
                    .get_or_insert_with(|| "Could not read this binary: showing the bytes".into());
            }
        }
        self.md.is_some()
    }

    /// A Linux package as a report. Its first phase comes from the bytes read
    /// (the control part, the RPM header, the Arch metadata), and is kept to
    /// render it again; with V, on a file on disk, the data tar is then read
    /// in another thread (see `start_pkg_tail`). A package that cannot be
    /// read shows its bytes, and the note says why.
    fn render_linux_pkg(&mut self) -> bool {
        let Some(format) = self.linux_pkg else {
            return false;
        };
        if self.pkg.is_none() {
            let (data, cut) = (&self.data, self.cut);
            match crate::panic_guard::catch(|| linux_pkg::read_head(format, data, cut)) {
                Some(Ok(pkg)) => self.pkg = Some(pkg),
                Some(Err(why)) => {
                    self.note
                        .get_or_insert_with(|| format!("{why}: showing the bytes"));
                    return false;
                }
                None => {
                    self.note.get_or_insert_with(|| {
                        "Could not read this package: showing the bytes".into()
                    });
                    return false;
                }
            }
        }
        self.md = self.render_pkg();
        if self.md.is_none() {
            self.note
                .get_or_insert_with(|| "Could not read this package: showing the bytes".into());
        }
        self.md.is_some()
    }

    /// The report of the package as it is now.
    /// Where V cannot read the data tar, the report does not promise it; nor
    /// that V reads more of a cut start, unless this is Autoview on a file
    /// on disk (V reads more of it).
    fn render_pkg(&mut self) -> Option<markdown::Doc> {
        let (time, budget, width) = (
            self.load.limits.time,
            self.load.limits.output.saturating_mul(16).max(16 << 20),
            self.content_width(),
        );
        let here = self.tail_here();
        let more = self.on_disk && !self.load.asked;
        let pkg = self.pkg.as_mut()?;
        let kept = (!here || !more).then(|| {
            let mut shown = pkg.reading.clone();
            if !here {
                shown = linux_pkg::tail::without_tail(&shown);
            }
            if !more {
                shown = linux_pkg::tail::without_more(&shown);
            }
            std::mem::replace(&mut pkg.reading, shown)
        });
        let doc = crate::panic_guard::catch(|| linux_pkg::render(pkg, time, budget, width));
        if let Some(reading) = kept {
            pkg.reading = reading;
        }
        doc
    }

    /// Whether V reads the data tar of this package (see `start_pkg_tail`).
    fn tail_here(&self) -> bool {
        self.on_disk
            && match self.linux_pkg {
                Some(linux_pkg::Format::Deb) => self.compression.is_none(),
                Some(linux_pkg::Format::Arch) => true,
                Some(linux_pkg::Format::Rpm) | None => false,
            }
    }

    /// The second phase of a package, once the file is known to be on disk
    /// (`open`): with V, the headers of its data tar are read in another
    /// thread, and the report is made again when they arrive (`poll_pkg`). A
    /// `.deb` is read from the file only when it is not inside an outer
    /// compression; an Arch package is read from the original file, which the
    /// reader decompresses itself. An RPM has no second phase, and Autoview
    /// never has one.
    fn start_pkg_tail(&mut self) {
        let Some(format) = self.linux_pkg else {
            return;
        };
        if !self.tail_here() || self.pkg.is_none() || !self.load.asked {
            return;
        }
        if !reader_is_free() {
            self.note = Some(
                "An earlier reading is still running: the package's files were not read".into(),
            );
            return;
        }
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = mpsc::channel();
        let running = RunningReader::new();
        let (path, flag) = (self.path.clone(), stop.clone());
        #[cfg(test)]
        let hold = PKG_TAIL_HOLD.get();
        std::thread::spawn(move || {
            let _running = running;
            #[cfg(test)]
            if let Some(more) = hold {
                while !flag.load(Ordering::Relaxed) {
                    std::thread::sleep(Duration::from_millis(1));
                }
                std::thread::sleep(more);
            }
            let tail = crate::panic_guard::catch(|| {
                linux_pkg::read_tail(&path, format, linux_pkg::limits::TAIL_TIME, &flag)
            });
            let _ = tx.send(tail);
        });
        let kept_note = self.note.replace(READING_PACKAGE.into());
        self.pkg_task = Some(PkgTask {
            rx,
            stop: StopOnDrop(stop),
            kept_note,
        });
    }

    /// Looks at the second phase of a package. True if there is something new
    /// to show.
    fn poll_pkg(&mut self) -> bool {
        let Some(task) = &self.pkg_task else {
            return false;
        };
        match task.rx.try_recv() {
            Ok(tail) => {
                let kept = self.pkg_task.take().and_then(|t| t.kept_note);
                self.finish_pkg(tail);
                if self.note.as_deref() == Some(READING_PACKAGE) {
                    self.note = kept;
                }
                true
            }
            Err(TryRecvError::Empty) => {
                // A key may have cleared the note.
                let again = self.note.is_none();
                if again {
                    self.note = Some(READING_PACKAGE.into());
                }
                again
            }
            Err(TryRecvError::Disconnected) => {
                self.pkg_task = None;
                self.finish_pkg(None);
                true
            }
        }
    }

    /// Joins the second phase to the report and shows it again, at the same
    /// place. A reading that failed leaves the first phase, and says so.
    fn finish_pkg(&mut self, tail: Option<linux_pkg::Tail>) {
        let Some(tail) = tail else {
            self.note = Some("Could not read the package's files".into());
            return;
        };
        let Some(pkg) = &mut self.pkg else {
            return;
        };
        linux_pkg::apply_tail(pkg, tail);
        match self.render_pkg() {
            Some(doc) => {
                self.md = Some(doc);
                // The place on screen, in whatever mode it is.
                self.top = self.top.min(self.line_count().saturating_sub(1));
            }
            None => self.note = Some(PACKAGE_UNSHOWN.into()),
        }
    }

    /// Esc during the second phase of a package: stops it, and joins what it
    /// read if it answers in time. If it does not, the first phase stays and
    /// the reading is left behind to end on its own.
    fn stop_reading_pkg(&mut self) {
        let Some(task) = self.pkg_task.take() else {
            return;
        };
        task.stop.0.store(true, Ordering::Relaxed);
        match task.rx.recv_timeout(TABLE_STOP_WAIT) {
            Ok(None) => self.finish_pkg(None),
            Ok(tail) => {
                self.note = Some(PACKAGE_STOPPED.into());
                self.finish_pkg(tail);
            }
            Err(_) => self.note = Some(PACKAGE_STOPPED.into()),
        }
    }

    /// A document with no text of its own (Office, an executable): `T` has no
    /// source to show, and `H` goes to the bytes.
    fn no_source(&self) -> bool {
        self.office.is_some()
            || self.guide
            || (self.epub && !self.fb2_text())
            || self.exe
            || self.cert_der
            || self.torrent
            || self.media.is_some()
            || self.linux_pkg.is_some()
            || self.picture.is_some()
    }

    /// A FictionBook that is XML, not in a ZIP: its source is text.
    fn fb2_text(&self) -> bool {
        self.fb2 && !self.data.starts_with(b"PK\x03\x04")
    }

    /// A Norton Guide as a document: from the bytes read when they are all
    /// of it, else (with V) from the file, up to `ng::MAX_SIZE`.
    fn render_guide(&mut self) -> bool {
        if self.guide_read.is_some() {
            self.md = self.guide_doc(self.guide_screen);
            return self.md.is_some();
        }
        let autoview = !self.load.asked;
        let time = self.load.limits.time;
        let read = if !self.cut {
            Ok(None)
        } else if self.on_disk && !autoview && self.compression.is_none() {
            read_bounded(&self.path, ng::MAX_SIZE).map(Some)
        } else {
            if self.note.is_none() {
                self.note = Some("Too big to read here: V shows it as a guide".into());
            }
            return false;
        };
        let data = match read {
            Ok(Some(d)) => d,
            Ok(None) => std::mem::take(&mut self.data),
            Err(why) => {
                self.note.get_or_insert(why);
                return false;
            }
        };
        let result = crate::panic_guard::catch(|| ng::parse(&data, time));
        if !self.cut {
            self.data = data;
        }
        match result {
            Some(Ok(guide)) => {
                self.guide_read = Some(Box::new(guide));
                self.guide_screen = 0;
                self.guide_back.clear();
                self.md = self.guide_doc(0);
                self.jump = self
                    .md
                    .as_ref()
                    .and_then(|d| (!d.jumps().is_empty()).then_some(0));
            }
            Some(Err(why)) => {
                self.note.get_or_insert(why);
            }
            None => {
                self.note
                    .get_or_insert_with(|| "Could not read this guide: showing the bytes".into());
            }
        }
        self.md.is_some()
    }

    /// Screen `screen` of the guide read, as a document.
    fn guide_doc(&self, screen: usize) -> Option<markdown::Doc> {
        let guide = self.guide_read.as_deref()?;
        let (time, budget, width) = (
            self.load.limits.time,
            self.load.limits.output.saturating_mul(16).max(16 << 20),
            self.content_width(),
        );
        let name = self
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        crate::panic_guard::catch(|| ng::render(guide, &name, screen, time, budget, width))
    }

    /// Shows screen `screen` of the guide, from its top, its first link
    /// chosen.
    fn guide_show(&mut self, screen: usize) -> bool {
        let Some(doc) = self.guide_doc(screen) else {
            return false;
        };
        self.jump = (!doc.jumps().is_empty()).then_some(0);
        self.md = Some(doc);
        self.guide_screen = screen;
        self.top = 0;
        self.left = 0;
        self.hit = None;
        true
    }

    /// Goes to screen `screen` of the guide; Backspace comes back.
    fn guide_go(&mut self, screen: usize) {
        let from = (self.guide_screen, self.top, self.jump);
        if self.guide_show(screen) {
            if self.guide_back.len() >= MAX_JUMPS_BACK {
                self.guide_back.remove(0);
            }
            self.guide_back.push(from);
        }
    }

    /// `]` and `[` in a guide: the entry after or before this one.
    fn guide_step(&mut self, forward: bool) {
        let to = self
            .guide_read
            .as_deref()
            .and_then(|g| g.beside(self.guide_screen, forward));
        match to {
            Some(to) => self.guide_go(to),
            None if forward => self.note = Some("This is the last entry".into()),
            None => self.note = Some("This is the first screen".into()),
        }
    }

    /// Backspace in a guide: where the view was before the last link
    /// followed; with nothing to go back to, the list the entry is under.
    fn guide_back(&mut self) {
        if let Some((screen, top, jump)) = self.guide_back.pop() {
            if self.guide_show(screen) {
                self.top = top;
                self.jump = jump;
            }
            return;
        }
        let up = self
            .guide_read
            .as_deref()
            .and_then(|g| g.above(self.guide_screen));
        match up {
            Some(up) => {
                self.guide_show(up);
            }
            None => self.note = Some("Nothing to go back to".into()),
        }
    }

    /// Where the guide is, for the footer: which entry of how many.
    pub fn guide_position(&self) -> Option<String> {
        let g = self.guide_read.as_deref().filter(|_| self.md.is_some())?;
        let entries = g.screens() - 1;
        Some(match self.guide_screen {
            0 => format!("Menus  ({entries} entries)"),
            n => format!("Entry {n} of {entries}"),
        })
    }

    /// A search that found nothing more on this screen of a guide goes on
    /// through the others, in order, and shows the first that has it.
    fn find_in_guide(&mut self, pattern: &Pattern, forward: bool) -> Option<Hit> {
        let deadline = std::time::Instant::now() + self.load.limits.time;
        let screens = self.guide_read.as_deref()?.screens();
        let mut at = self.guide_screen;
        loop {
            at = if forward {
                at.checked_add(1).filter(|n| *n < screens)?
            } else {
                at.checked_sub(1)?
            };
            if std::time::Instant::now() > deadline {
                self.note = Some("The search stopped at the time limit".into());
                return None;
            }
            let has = self
                .guide_read
                .as_deref()?
                .has(at, &|line| pattern.find_in_line(line, 0).is_some());
            if !has {
                continue;
            }
            let Some(doc) = self.guide_doc(at) else {
                continue;
            };
            let from = if forward {
                (0, 0)
            } else {
                (usize::MAX, usize::MAX)
            };
            if let Some(hit) = Self::find_in_doc(&doc, pattern, forward, from.0, from.1) {
                let before = (self.guide_screen, self.top, self.jump);
                self.md = Some(doc);
                self.guide_screen = at;
                self.top = 0;
                self.left = 0;
                self.jump = None;
                if self.guide_back.len() >= MAX_JUMPS_BACK {
                    self.guide_back.remove(0);
                }
                self.guide_back.push(before);
                return Some(hit);
            }
        }
    }

    /// How much of a book is read: less in Autoview.
    fn book_limits(&self) -> epub::Limits {
        let (part, total) = if self.load.asked {
            (64 << 20, 256 << 20)
        } else {
            (4 << 20, 4 << 20)
        };
        epub::Limits {
            part,
            total,
            time: self.load.limits.time,
            budget: self.load.limits.output.saturating_mul(16).max(16 << 20),
        }
    }

    /// An EPUB as a document: as an Office document, from the bytes read
    /// when they are all of it, else (with V) from the file.
    fn render_epub(&mut self) -> bool {
        let autoview = !self.load.asked;
        let limits = self.book_limits();
        let width = self.reader_options.column(self.content_width());
        // With the terminal's graphics, not in Autoview, and with the option
        // on: the small images of the book go inside its lines, in cells of
        // this size.
        let cell = crate::graphics::cell().filter(|_| !autoview && self.reader_options.pictures);
        // The rows of the screen, for the tallest a figure may be: those of
        // the last frame drawn, or of the terminal before the first one.
        let rows = match self.page {
            0 | 1 => ratatui::crossterm::terminal::size()
                .map_or(30, |(_, rows)| usize::from(rows).saturating_sub(5)),
            page => page,
        };
        let screen = cell.map(|cell| epub::PictureScreen { cell, rows });
        self.inline = InlinePictures {
            cell,
            ..InlinePictures::default()
        };
        // What is kept of the books read, and who this one is: asked while
        // the book is read, for its title page and report.
        let store = crate::reading::load();
        let (stats, titles) = (self.reader_options.stats, self.reader_options.titles);
        let id = std::cell::RefCell::new(None::<String>);
        let (size, data, path, cut) = (self.size, &self.data, self.path.clone(), self.cut);
        let join = self.join_paragraphs;
        let lookup = |identifier: Option<&str>| {
            let bytes;
            let bytes: &[u8] = if identifier.is_some_and(|i| !i.trim().is_empty()) || !cut {
                data
            } else {
                bytes = read_bounded(&path, MAX_BOOK_HASH).unwrap_or_default();
                &bytes
            };
            let book = crate::reading::identity(identifier, size, bytes);
            let summary = crate::reading::summary(&store, &book, stats, titles);
            *id.borrow_mut() = Some(book);
            summary
        };
        let result = if self.mobi {
            let whole = !self.cut;
            let from_disk = self.on_disk && !autoview && self.compression.is_none();
            if !whole && !from_disk {
                if self.note.is_none() {
                    self.note = Some("Too big to read here: V shows it as a book".into());
                }
                return false;
            }
            crate::panic_guard::catch(|| {
                let read;
                let bytes: &[u8] = if whole {
                    data
                } else {
                    read = read_bounded(&path, limits.total)?;
                    &read
                };
                epub::mobi::render_with(bytes, limits, width, screen, &lookup)
            })
        } else if self.fb2 {
            let whole = !self.cut;
            let from_disk = self.on_disk && !autoview && self.compression.is_none();
            if !whole && !from_disk {
                if self.note.is_none() {
                    self.note = Some("Too big to read here: V shows it as a book".into());
                }
                return false;
            }
            let zipped = self
                .path
                .to_string_lossy()
                .to_ascii_lowercase()
                .ends_with(".zip");
            crate::panic_guard::catch(|| {
                let read;
                let bytes: &[u8] = if whole {
                    data
                } else if zipped {
                    read = read_bounded(&path, limits.total)?;
                    &read
                } else {
                    // One byte over the limit of a part says it was cut.
                    let file =
                        open_regular(&path).map_err(|e| format!("Cannot read the file: {e}"))?;
                    let mut buf = Vec::new();
                    file.take(limits.part + 1)
                        .read_to_end(&mut buf)
                        .map_err(|e| format!("Cannot read the file: {e}"))?;
                    read = buf;
                    &read
                };
                epub::fb2::render_with(bytes, limits, width, screen, &lookup)
            })
        } else if !self.cut {
            crate::panic_guard::catch(|| {
                epub::render_pictured(
                    std::io::Cursor::new(data.as_slice()),
                    limits,
                    width,
                    screen,
                    join,
                    &lookup,
                )
            })
        } else if self.on_disk && !autoview && self.compression.is_none() {
            let path = self.path.clone();
            crate::panic_guard::catch(|| {
                let file = File::open(&path).map_err(|e| format!("Cannot read the file: {e}"))?;
                epub::render_pictured(
                    std::io::BufReader::new(file),
                    limits,
                    width,
                    screen,
                    join,
                    &lookup,
                )
            })
        } else {
            if self.note.is_none() {
                self.note = Some("Too big to read here: V shows it as a book".into());
            }
            return false;
        };
        match result {
            Some(Ok(book)) => {
                if let Some(w) = &book.warning {
                    self.note
                        .get_or_insert_with(|| format!("{w}: I shows the report"));
                }
                let at = book.at;
                self.joined = book.joined;
                let (mut reader, doc) = reader::Reader::new(book);
                reader.id = id.into_inner();
                reader.remembered = at.is_some();
                reader.titles = titles && stats;
                reader.speed = reader
                    .id
                    .as_ref()
                    .and_then(|i| store.get(i))
                    .and_then(crate::reading::Record::speed)
                    .filter(|_| stats);
                self.md = Some(doc);
                self.reader = Some(reader);
                if let Some((chapter, line)) = at {
                    self.go_to_place(chapter, line);
                    let n = chapter + 1;
                    self.note = Some(format!("Back at chapter {n} (R forgets this book)"));
                }
                if self.remembers_time() && !autoview {
                    let at = self.words_read();
                    if let Some(r) = &mut self.reader {
                        let mut clock = crate::reading::Clock::new(Duration::from_secs(
                            u64::from(self.reader_options.idle.max(1)) * 60,
                        ));
                        clock.start(std::time::Instant::now(), at, crate::reading::now_secs());
                        r.clock = Some(clock);
                    }
                }
            }
            Some(Err(why)) => {
                self.note.get_or_insert(why);
            }
            None => {
                self.note
                    .get_or_insert_with(|| "Could not read this book: showing the bytes".into());
            }
        }
        self.md.is_some()
    }

    /// Whether the time read of this book is kept: remembered, with the
    /// option on.
    fn remembers_time(&self) -> bool {
        self.reader_options.stats && self.reader.as_ref().is_some_and(|r| r.remembered)
    }

    /// Where the reading is: the chapter, and the line of the text within it.
    fn reading_place(&self) -> Option<(usize, usize)> {
        let md = self.md.as_ref()?;
        let r = self.reader.as_ref()?;
        let rows = self.chapter_rows();
        let chapter = rows.iter().rposition(|&row| row <= self.reading_top())?;
        let start = md.place(&r.chapters.get(chapter)?.place)?;
        let (line, _) = md.anchor(self.top).unwrap_or((start, 0));
        Some((chapter, line.saturating_sub(start)))
    }

    /// To the line `line` of chapter `chapter` (as [`reading_place`] says
    /// them), or as near as the book has.
    ///
    /// [`reading_place`]: Self::reading_place
    fn go_to_place(&mut self, chapter: usize, line: usize) {
        let (Some(md), Some(r)) = (&self.md, &self.reader) else {
            return;
        };
        let Some(c) = r
            .chapters
            .get(chapter.min(r.chapters.len().saturating_sub(1)))
        else {
            return;
        };
        let Some(start) = md.place(&c.place) else {
            return;
        };
        let line = (start + line).min(md.line_count().saturating_sub(1));
        self.top = md.row_of(line, 0);
    }

    /// The words of the book before the top of the screen.
    fn words_read(&self) -> f64 {
        let total = self.reader.as_ref().map_or(0, |r| r.total_words());
        self.book_progress().map_or(0.0, |p| p.done * total as f64)
    }

    /// R in a book: remember where the reading stops, and (with the option)
    /// the time read; again, forget the book and what was kept of it.
    fn toggle_remember(&mut self, now: std::time::Instant) {
        let place = self.reading_place().unwrap_or((0, 0));
        let at = self.words_read();
        let stats = self.reader_options.stats;
        let idle = Duration::from_secs(u64::from(self.reader_options.idle.max(1)) * 60);
        let Some(r) = &mut self.reader else { return };
        let Some(id) = r.id.clone() else { return };
        let mut store = crate::reading::load();
        if r.remembered {
            store.forget(&id);
            r.remembered = false;
            r.clock = None;
            self.note = Some("Forgotten: nothing is kept of this book".into());
        } else {
            r.remembered = true;
            store.put(crate::reading::Record {
                id,
                chapter: place.0,
                line: place.1,
                at: crate::reading::now_secs(),
                ..Default::default()
            });
            if stats {
                let mut clock = crate::reading::Clock::new(idle);
                clock.start(now, at, crate::reading::now_secs());
                r.clock = Some(clock);
            }
            self.note = Some(if stats {
                "Remembering where you stop and the time read (R forgets)".into()
            } else {
                "Remembering where you stop (R forgets)".into()
            });
        }
        if let Err(e) = crate::reading::save(&store) {
            self.note = Some(format!("Cannot keep it: {e}"));
        }
    }

    /// After each key in a remembered book: where the reading is, and the
    /// clock.
    fn after_reading_key(&mut self, key: KeyEvent, now: std::time::Instant) {
        if !self.reading() || !self.reader.as_ref().is_some_and(|r| r.remembered) {
            return;
        }
        let place = self.reading_place();
        let at = self.words_read();
        let done = self.book_progress().map_or(0.0, |p| p.done);
        let end = self.top >= self.last_top();
        let overlay = self
            .reader
            .as_ref()
            .is_some_and(|r| r.contents.is_some() || r.notes_view.is_some());
        let forward = !overlay
            && matches!(
                key.code,
                KeyCode::Char(' ') | KeyCode::PageDown | KeyCode::Down
            );
        let Some(r) = &mut self.reader else { return };
        if place.is_some() && place != r.place {
            r.place = place;
            r.moved = true;
        }
        r.farthest = r.farthest.max(if end { 1.0 } else { done });
        if let Some(clock) = &mut r.clock {
            let how = if forward {
                crate::reading::Move::Forward
            } else {
                crate::reading::Move::Other
            };
            if let Some(ended) = clock.key(now, at, how, crate::reading::now_secs()) {
                r.ended.push(ended);
            }
        }
    }

    /// The rows where the chapters of a book start, in order.
    fn chapter_rows(&self) -> Vec<usize> {
        let (Some(md), Some(r)) = (&self.md, &self.reader) else {
            return Vec::new();
        };
        r.chapters
            .iter()
            .filter_map(|c| md.place(&c.place))
            .map(|line| md.row_of(line, 0))
            .collect()
    }

    /// `]` and `[`: to the start of the next or the previous chapter.
    fn chapter_step(&mut self, forward: bool) {
        let rows = self.chapter_rows();
        let top = self.top;
        let to = if forward {
            rows.iter().copied().find(|&r| r > top)
        } else {
            rows.iter().copied().rev().find(|&r| r < top)
        };
        match to {
            Some(r) => {
                self.top = r.min(self.last_top());
                self.jump = None;
            }
            None if forward => self.note = Some("This is the last chapter".into()),
            None => self.note = Some("This is the first chapter".into()),
        }
    }

    /// The highest row the top of the screen goes to.
    fn last_top(&self) -> usize {
        self.md
            .as_ref()
            .map_or(0, |m| m.row_count().saturating_sub(self.page.max(1)))
    }

    /// A book shown as a document, with chapters to go through.
    pub fn is_book(&self) -> bool {
        self.epub
            && self.mode == ViewMode::Rendered
            && self.md.is_some()
            && self.reader.as_ref().is_some_and(|r| !r.chapters.is_empty())
    }

    /// The book to read is on the screen (not the report on the file).
    pub fn reading(&self) -> bool {
        self.is_book() && self.reader.as_ref().is_some_and(|r| r.reading)
    }

    /// Z: the text alone, and a line of progress.
    pub fn focused(&self) -> bool {
        self.reading() && self.reader.as_ref().is_some_and(|r| r.focus)
    }

    /// In a book, the chapter at the top of the screen: `chapter 7 of 31:
    /// The Storm`; before the first, `None`.
    pub fn chapter_position(&self) -> Option<String> {
        if !self.is_book() {
            return None;
        }
        let rows = self.chapter_rows();
        let i = rows.iter().rposition(|&r| r <= self.reading_top())?;
        let r = self.reader.as_ref()?;
        let title = r.chapters.get(i).map_or("", |c| c.title.as_str());
        let title = TableGrid::sanitize_cell(title);
        let title: String = title.chars().take(60).collect();
        Some(format!(
            "chapter {} of {}: {title}",
            i + 1,
            r.chapters.len()
        ))
    }

    /// How far the reading of a book went, at the top of the screen.
    pub fn book_progress(&self) -> Option<reader::Progress> {
        if !self.is_book() {
            return None;
        }
        let r = self.reader.as_ref()?;
        let rows = self.md.as_ref().map_or(0, |m| m.row_count());
        reader::Progress::at(&r.chapters, &self.chapter_rows(), self.reading_top(), rows)
    }

    /// The row the reading is at: in the book to read, a chapter whose
    /// heading is just under the top (below its blank row and above its
    /// ornament) is the one being read.
    fn reading_top(&self) -> usize {
        if self.reading() {
            (self.top + 2).min(self.md.as_ref().map_or(0, |m| m.row_count()))
        } else {
            self.top
        }
    }

    /// The width of the document: in the book to read, the text column.
    fn doc_width(&self) -> usize {
        if self.reading() {
            self.reader_options.column(self.content_width())
        } else {
            self.content_width()
        }
    }

    /// The cells left of the text column of a book, to center it.
    pub fn doc_margin(&self) -> usize {
        if self.reading() {
            self.content_width().saturating_sub(self.doc_width()) / 2
        } else {
            0
        }
    }

    /// I: the book to read, or the report on the file; at the same chapter.
    fn switch_book_view(&mut self) {
        let rows = self.chapter_rows();
        let chapter = rows.iter().rposition(|&r| r <= self.top);
        let Some(r) = &mut self.reader else { return };
        let Some(other) = r.other.take() else { return };
        r.other = self.md.replace(other);
        r.reading = !r.reading;
        r.contents = None;
        r.notes_view = None;
        self.jump = None;
        self.jumps_back.clear();
        self.lay_out_book();
        self.top = match chapter {
            Some(i) => self.chapter_rows().get(i).copied().unwrap_or(0),
            None => 0,
        }
        .min(self.last_top());
        self.note = Some(if self.reading() {
            "The book (I: the report on the file)".into()
        } else {
            "The report on the file (I: back to the book)".into()
        });
    }

    /// Lays a book's document out for the screen, as a book or not.
    fn lay_out_book(&mut self) {
        let style = self.reading().then(|| self.reader_options.style());
        let width = self.doc_width();
        if let Some(md) = &mut self.md
            && self.epub
        {
            md.set_book(style);
            if md.width() != width {
                md.layout(width);
            }
        }
    }

    /// `g` with a percentage: that far into the file (by words in a book,
    /// by lines in text/rendered/tree, or by byte offset in hex/dump/strings).
    pub fn goto_percent(&mut self, percent: f64) {
        let p = percent.clamp(0.0, 100.0) / 100.0;
        if let (Some(r), Some(md)) = (&self.reader, &self.md) {
            let total = r.total_words();
            let want = (p * total as f64) as usize;
            let starts = self.chapter_rows();
            let rows = md.row_count();
            let mut before = 0;
            for (i, c) in r.chapters.iter().enumerate() {
                let Some(&start) = starts.get(i) else { break };
                if before + c.words >= want || i + 1 == r.chapters.len() {
                    let end = starts.get(i + 1).copied().unwrap_or(rows);
                    let within = if c.words == 0 {
                        0.0
                    } else {
                        (want - before.min(want)) as f64 / c.words as f64
                    };
                    self.push_back();
                    self.top = (start + (within.min(1.0) * (end - start) as f64) as usize)
                        .min(self.last_top());
                    self.note = Some(format!("{percent}% of the book"));
                    return;
                }
                before += c.words;
            }
            return;
        }
        if self.mode == ViewMode::Rendered && self.pdf_text_back.is_some() {
            let max_line = self.line_count().max(1);
            let line = ((p * max_line as f64) as usize).clamp(1, max_line);
            self.goto_line(line);
        } else if matches!(
            self.mode,
            ViewMode::Text | ViewMode::Tree | ViewMode::Rendered
        ) {
            let max_line = self.lines.len().max(1);
            let line = ((p * max_line as f64) as usize).clamp(1, max_line);
            self.goto_line(line);
        } else if matches!(
            self.mode,
            ViewMode::Hex | ViewMode::Dump | ViewMode::Strings
        ) {
            let len = self.hex_len();
            let offset = ((p * len as f64) as usize).min(len.saturating_sub(1));
            self.goto_line(offset);
        }
    }

    /// Where the view is now, for Backspace to come back to.
    fn push_back(&mut self) {
        if self.jumps_back.len() >= MAX_JUMPS_BACK {
            self.jumps_back.remove(0);
        }
        self.jumps_back.push((self.top, None));
    }

    /// Tab in the book: the contents, the chapter being read chosen.
    fn open_contents(&mut self) {
        let top = self.reading_top();
        let Some(md) = &self.md else { return };
        let Some(r) = &mut self.reader else { return };
        let names = r.toc_names();
        if names.is_empty() {
            self.note = Some("This book has no contents".into());
            return;
        }
        let at = r
            .toc_places()
            .iter()
            .enumerate()
            .filter_map(|(i, p)| {
                let row = md.row_of(contents_line(md, p.as_ref()?)?, 0);
                (row <= top).then_some((row, i))
            })
            .max()
            .map_or(0, |(_, i)| i);
        r.contents = Some(table::SheetList::new(&names, at));
    }

    /// The contents' entry the screen is at, and the marks of the entries
    /// before it (read) and of it.
    pub fn contents_names(&self) -> (Vec<String>, usize, Vec<&'static str>) {
        let (Some(r), Some(md)) = (&self.reader, &self.md) else {
            return (Vec::new(), 0, Vec::new());
        };
        let g = reader::glyphs(self.reader_options.nerd);
        let rows: Vec<Option<usize>> = r
            .toc_places()
            .iter()
            .map(|p| {
                p.as_ref()
                    .and_then(|p| contents_line(md, p))
                    .map(|l| md.row_of(l, 0))
            })
            .collect();
        // The entry nearest before the top of the screen, and as read those
        // before it in the text: the contents of a book need not be in the
        // order of its text.
        let top = self.reading_top();
        let current = rows
            .iter()
            .enumerate()
            .filter_map(|(i, row)| Some((row.filter(|row| *row <= top)?, i)))
            .max()
            .map_or(0, |(_, i)| i);
        let at = rows.get(current).copied().flatten();
        let marks = (0..rows.len())
            .map(|i| match rows[i] {
                _ if i == current => g.current,
                Some(row) if at.is_some_and(|at| row <= at) => g.read,
                _ => " ",
            })
            .collect();
        (r.toc_names(), current, marks)
    }

    /// A key in the contents: as in the list of sheets; Enter goes there.
    fn contents_key(&mut self, key: KeyEvent) {
        let Some(r) = &mut self.reader else { return };
        let names = r.toc_names();
        let places = r.toc_places();
        let Some(list) = &mut r.contents else { return };
        let last = list.shown.len().saturating_sub(1);
        let page = self.page.max(1);
        let plain = !key
            .modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
        match key.code {
            KeyCode::Up => list.cursor = list.cursor.saturating_sub(1),
            KeyCode::Down => list.cursor = (list.cursor + 1).min(last),
            KeyCode::PageUp => list.cursor = list.cursor.saturating_sub(page),
            KeyCode::PageDown => list.cursor = (list.cursor + page).min(last),
            KeyCode::Home => list.cursor = 0,
            KeyCode::End => list.cursor = last,
            KeyCode::Backspace => list.pop(&names),
            KeyCode::Char(c) if plain => list.push(c, &names),
            KeyCode::Esc | KeyCode::Tab => r.contents = None,
            KeyCode::Enter => {
                let place = list
                    .shown
                    .get(list.cursor)
                    .and_then(|&i| places.get(i).cloned().flatten());
                r.contents = None;
                let line = place.and_then(|p| contents_line(self.md.as_ref()?, &p));
                match line {
                    Some(line) => {
                        self.push_back();
                        let row = self.md.as_ref().map_or(0, |m| m.row_of(line, 0));
                        self.top = row.min(self.last_top());
                    }
                    None => self.note = Some("This entry leads nowhere in the book".into()),
                }
            }
            _ => {}
        }
    }

    /// Enter in the book: the notes whose calls are on the screen.
    fn open_notes(&mut self) {
        let (Some(md), Some(r)) = (&self.md, &mut self.reader) else {
            return;
        };
        let (top, end) = (self.top, self.top + self.page.max(1));
        let notes: Vec<(String, String)> = md
            .jumps()
            .iter()
            .filter(|j| {
                let row = md.row_of(j.line, j.start);
                row >= top && row < end
            })
            .filter_map(|j| {
                let text = r.notes.get(&j.to)?;
                let call: String = md
                    .line(j.line)
                    .chars()
                    .skip(j.start)
                    .take(j.end - j.start)
                    .collect();
                Some((call, text.clone()))
            })
            .collect();
        if notes.is_empty() {
            self.note = Some("No notes are called on this page".into());
        } else {
            r.notes_view = Some((notes, 0));
        }
    }

    /// A key while the notes are open: ↑ ↓ scroll them; anything else closes.
    fn notes_key(&mut self, key: KeyEvent) {
        let Some(r) = &mut self.reader else { return };
        let Some((_, scroll)) = &mut r.notes_view else {
            return;
        };
        match key.code {
            KeyCode::Up => *scroll = scroll.saturating_sub(1),
            KeyCode::Down => *scroll += 1,
            KeyCode::PageUp => *scroll = scroll.saturating_sub(self.page.max(1)),
            KeyCode::PageDown => *scroll += self.page.max(1),
            _ => r.notes_view = None,
        }
    }

    /// The keys of the book to read, before the viewer's own; `None` for a
    /// key that is the viewer's.
    fn reading_key(&mut self, key: KeyEvent) -> Option<Action> {
        let plain = !key
            .modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
        let r = self.reader.as_ref()?;
        if r.notes_view.is_some() {
            self.notes_key(key);
            return Some(Action::None);
        }
        if r.contents.is_some() {
            self.contents_key(key);
            return Some(Action::None);
        }
        match key.code {
            KeyCode::Char(' ') if plain => self.scroll_down(self.page.max(1)),
            KeyCode::Tab => self.open_contents(),
            KeyCode::Enter => self.open_notes(),
            KeyCode::Char('j' | 'J') if plain && !self.fb2 && !self.mobi => self.toggle_join(),
            KeyCode::Backspace => self.jump_back(),
            KeyCode::Char('z' | 'Z') if plain => {
                if let Some(r) = &mut self.reader {
                    r.focus = !r.focus;
                }
            }
            KeyCode::Esc if self.focused() => {
                if let Some(r) = &mut self.reader {
                    r.focus = false;
                }
            }
            _ => return None,
        }
        Some(Action::None)
    }

    pub fn limit(&self) -> u64 {
        self.load.limits.output as u64
    }

    /// Bytes of contents shown (decompressed ones, when it is compressed).
    pub fn data_len(&self) -> u64 {
        self.data.len() as u64
    }

    /// Reads the file again (after editing), keeping the position, the mode
    /// and whether colors are on.
    pub fn reload(&mut self) -> io::Result<()> {
        // The files of the package being read are read again: this reading
        // stops first, or the new one would find it still running.
        if self.pkg_task.take().is_some() {
            self.note = Some(PACKAGE_STOPPED.into());
        }
        let new = Self::open(self.path.clone(), self.load)?;
        let old = std::mem::replace(self, new);
        self.restore_view(old);
        Ok(())
    }

    /// A viewer just read again goes back to how the old one was being looked at.
    fn restore_view(&mut self, old: Viewer) {
        let old_line = old.top_line();
        self.reader_options = old.reader_options;
        self.dump_charset = old.dump_charset;
        if old.charset_manual {
            self.set_charset(old.charset);
            self.charset_manual = true;
        }
        self.mode = match old.mode {
            ViewMode::Rendered if self.md.is_none() => ViewMode::Text,
            ViewMode::Tree if self.tree.is_none() => ViewMode::Text,
            // Not read yet, or not a table any more: the mode the file opened in.
            ViewMode::Table if self.table.is_none() => self.mode,
            mode => mode,
        };
        // A table still being read arrives by itself, if it was what was on screen.
        if let Some(task) = &mut self.table_task {
            task.purpose = TableRead::Open {
                show: old.mode == ViewMode::Table,
                from: self.mode,
            };
        }
        // Back to the text: all of it, before the place in it is kept.
        self.settle_text();
        self.page = old.page;
        self.width = old.width;
        self.line_numbers = old.line_numbers;
        let width = self.content_width();
        if let Some(md) = &mut self.md {
            md.layout(width);
        }
        self.filter = old.filter.map(|f| LineFilter {
            matcher: f.matcher,
            rows: Vec::new(),
        });
        self.refilter();
        self.top = old.top.min(self.line_count().saturating_sub(1));
        self.tree_cursor = old.tree_cursor;
        // A window knows only its first lines yet: there when it is counted.
        if self.windowed() && self.mode == ViewMode::Text && old.mode == ViewMode::Text {
            self.wish = Some(old_line);
        }
        self.left = old.left;
        self.colors_on = old.colors_on && self.colors.is_some();
        self.wrap = old.wrap;
        self.sub_top = old.sub_top;
    }

    /// Whether the data inspector is on the screen.
    pub fn inspecting(&self) -> bool {
        self.inspect.is_some() && self.mode == ViewMode::Hex
    }

    /// `I` in hex: the data inspector, on and off. With it on, the arrows
    /// move a cursor byte by byte and row by row, Page Up and Page Down by
    /// the screen, Home and End to the ends of the file, and Esc turns it
    /// off; any other key does what it does in hex.
    fn inspect_key(&mut self, key: KeyEvent) -> Option<Action> {
        let len = self.hex_len();
        if matches!(key.code, KeyCode::Char('i' | 'I')) {
            self.inspect = match self.inspect {
                Some(_) => None,
                None if len == 0 => {
                    self.note = Some("Nothing to inspect: the file is empty".into());
                    None
                }
                None => Some((self.top * HEX_WIDTH).min(len - 1)),
            };
            return Some(Action::None);
        }
        let at = self.inspect?;
        let page = self.page.max(1) * HEX_WIDTH;
        let to = match key.code {
            KeyCode::Esc => {
                self.inspect = None;
                return Some(Action::None);
            }
            KeyCode::Left => at.saturating_sub(1),
            KeyCode::Right => at + 1,
            KeyCode::Up if at >= HEX_WIDTH => at - HEX_WIDTH,
            KeyCode::Up => at,
            KeyCode::Down if at + HEX_WIDTH < len => at + HEX_WIDTH,
            KeyCode::Down => at,
            KeyCode::PageUp => at.saturating_sub(page),
            KeyCode::PageDown => at.saturating_add(page),
            KeyCode::Home => 0,
            KeyCode::End => usize::MAX,
            _ => return None,
        };
        let to = to.min(len.saturating_sub(1));
        self.inspect = Some(to);
        // The row of the cursor stays on the screen.
        let (row, rows) = (to / HEX_WIDTH, self.page.max(1));
        if row < self.top {
            self.top = row;
        } else if row >= self.top + rows {
            self.top = row + 1 - rows;
        }
        Some(Action::None)
    }

    /// The cursor of the inspector, kept on the screen when the view moved
    /// without it (the wheel, a search, a jump to an offset): the same
    /// column of the nearest row shown.
    fn inspect_follows(&mut self, height: usize) {
        let (Some(at), true) = (self.inspect, self.mode == ViewMode::Hex) else {
            return;
        };
        let len = self.hex_len();
        if len == 0 {
            self.inspect = None;
            return;
        }
        let (row, col) = (at / HEX_WIDTH, at % HEX_WIDTH);
        let last = (self.top + height.max(1)).saturating_sub(1);
        let row = row.clamp(self.top, last.max(self.top));
        self.inspect = Some((row * HEX_WIDTH + col).min(len - 1));
    }

    /// What the inspector shows: the offset of the cursor, its row on the
    /// screen, and the bytes there (up to [`inspect::BYTES`]).
    pub fn inspected(&self) -> Option<(usize, usize, Vec<u8>)> {
        let at = self.inspect.filter(|_| self.mode == ViewMode::Hex)?;
        let bytes = match self.lines.window() {
            Some(w) => w.hex(at as u64),
            None => self.data.get(at..).unwrap_or_default(),
        };
        let bytes = bytes[..bytes.len().min(inspect::BYTES)].to_vec();
        Some((at, (at / HEX_WIDTH).saturating_sub(self.top), bytes))
    }

    /// Autoview scrolling (Shift+arrows): only moves the content.
    pub fn scroll(&mut self, code: KeyCode) {
        self.wish = None;
        let page = self.page.max(1);
        match code {
            KeyCode::Up => self.scroll_up(1),
            KeyCode::Down => self.scroll_down(1),
            KeyCode::PageUp => self.scroll_up(page),
            KeyCode::PageDown => self.scroll_down(page),
            KeyCode::Home => {
                self.top = 0;
                self.sub_top = 0;
            }
            KeyCode::End => {
                if self.mode == ViewMode::Text && self.wrap {
                    self.top = self.text_rows().saturating_sub(1);
                    self.sub_top = 0;
                } else {
                    self.top = self.line_count().saturating_sub(page);
                }
            }
            _ => {}
        }
    }

    pub fn scroll_down(&mut self, count: usize) {
        self.wish = None;
        self.fill_window();
        if self.mode == ViewMode::Text && self.wrap {
            let cw = self.content_width();
            for _ in 0..count {
                if self.top >= self.text_rows() {
                    break;
                }
                // Only as far as the next row: the line can be huge.
                let line = &self.lines[self.line_index(self.top)];
                let next_row = WrapRows::new(line, cw).nth(self.sub_top + 1);
                if next_row.is_some() {
                    self.sub_top += 1;
                } else if self.top + 1 < self.text_rows() {
                    self.top += 1;
                    self.sub_top = 0;
                } else {
                    break;
                }
            }
        } else {
            let max_top = self.line_count().saturating_sub(self.page.max(1));
            self.top = (self.top + count).min(max_top);
        }
    }

    pub fn scroll_up(&mut self, count: usize) {
        self.wish = None;
        if self.mode == ViewMode::Text && self.wrap {
            let cw = self.content_width();
            for _ in 0..count {
                if self.sub_top > 0 {
                    self.sub_top -= 1;
                } else if self.top > 0 {
                    self.top -= 1;
                    self.fill_window();
                    let rows = WrapRows::new(&self.lines[self.line_index(self.top)], cw).count();
                    self.sub_top = rows.saturating_sub(1);
                } else {
                    break;
                }
            }
        } else {
            self.top = self.top.saturating_sub(count);
        }
    }

    pub fn toggle_wrap(&mut self) {
        if self.mode == ViewMode::Rendered {
            self.note = Some("Rendered text always fits the window".into());
            return;
        }
        self.wrap = !self.wrap;
        self.sub_top = 0;
        self.left = 0;
        let state = if self.wrap { "on" } else { "off" };
        self.note = Some(format!("Wrap {state}"));
    }

    pub fn toggle_line_numbers(&mut self) {
        self.line_numbers = !self.line_numbers;
        let state = if self.line_numbers { "on" } else { "off" };
        self.note = Some(format!("Line numbers {state}"));
    }

    pub fn goto_line(&mut self, target_1_indexed: usize) {
        if self.mode == ViewMode::Text {
            let max_line = self.lines.len().max(1);
            let line = target_1_indexed.clamp(1, max_line);
            self.top = self
                .row_of_line(line - 1)
                .min(self.text_rows().saturating_sub(1));
            self.sub_top = 0;
            self.left = 0;
            let shown = self.top_line() + 1;
            // A line of a big text not counted yet: the screen waits at the
            // last one known and goes there when the count reaches it
            // (`poll_text`), unless a key moves the text first. Without
            // this, `xy --view FILE +500000` stayed where the count was
            // when the file opened.
            let ahead = target_1_indexed > max_line && self.counting_lines();
            self.wish = (ahead && self.filter.is_none()).then_some(target_1_indexed - 1);
            self.note = Some(if self.wish.is_some() {
                format!("{GOING_TO_LINE} {target_1_indexed} when the count reaches it")
            } else if ahead {
                format!("Still counting the lines: {max_line} so far")
            } else if shown == line {
                format!("Line {line} of {max_line}")
            } else {
                format!("Line {line} is filtered out: showing line {shown}")
            });
        } else if self.mode == ViewMode::Tree {
            let max_line = self.lines.len().max(1);
            let line = target_1_indexed.clamp(1, max_line);
            if let Some(id) = self.tree.as_ref().and_then(|t| t.node_at_line(line - 1)) {
                self.tree_show(id);
            }
            self.note = Some(format!("Line {line} of {max_line}"));
        } else if self.mode == ViewMode::Rendered && self.pdf_text_back.is_some() {
            // The text of a PDF has no source of lines: its own rows count.
            let max_line = self.line_count().max(1);
            let line = target_1_indexed.clamp(1, max_line);
            self.top = line - 1;
            self.left = 0;
            self.note = Some(format!("Line {line} of {max_line}"));
        } else if self.mode == ViewMode::Rendered {
            let max_line = self.lines.len().max(1);
            let line = target_1_indexed.clamp(1, max_line);
            self.top = self.md.as_ref().map_or(0, |d| d.row_of_source(line - 1));
            self.left = 0;
            self.note = Some(format!("Line {line} of {max_line}"));
        } else if self.mode == ViewMode::Strings {
            // The run that holds the offset, or the first after it.
            let offset = target_1_indexed.min(self.hex_len());
            self.top = self.strings.as_ref().map_or(0, |s| s.row_at(offset as u64));
            self.note = Some(format!("Offset {offset:X}"));
        } else {
            let width = row_bytes(self.mode);
            let max_offset = self.hex_len();
            let offset = target_1_indexed.min(max_offset);
            self.top = (offset / width).min(self.line_count().saturating_sub(1));
            self.note = Some(format!("Offset {offset:X}"));
        }
    }

    pub fn gutter_width(&self) -> usize {
        if self.line_numbers
            && matches!(
                self.mode,
                ViewMode::Text | ViewMode::Rendered | ViewMode::Tree
            )
        {
            self.lines.len().to_string().len().max(1) + 3 // e.g. " 42 │ "
        } else {
            0
        }
    }

    pub fn content_width(&self) -> usize {
        self.width.saturating_sub(self.gutter_width()).max(1)
    }

    /// Views bytes already read (e.g. an entry of an archive).
    /// The file list as a table (Alt+V, Table): `title` names it in the
    /// header, and the rows after the first ones come from `list`.
    pub fn from_list(title: PathBuf, list: Arc<list_rows::ListSnapshot>) -> Result<Self, String> {
        let opener = list.opener();
        let grid = tabular_loader::load_list(&title, opener.clone())?;
        let mut v = Self::from_bytes(title, 0, Vec::new());
        v.on_disk = false;
        v.table = Some(grid);
        v.list = Some(list_rows::ListTable {
            snapshot: list,
            opener,
            sort: None,
        });
        v.mode = ViewMode::Table;
        Ok(v)
    }

    /// The result of a query over the list (W with a SELECT) as a table:
    /// `title` names it in the header.
    pub fn from_query(
        title: PathBuf,
        result: Arc<list_query::QueryResult>,
    ) -> Result<Self, String> {
        let opener = result.opener();
        let grid = tabular_loader::load_list(&title, opener.clone())?;
        let mut v = Self::from_bytes(title, 0, Vec::new());
        v.on_disk = false;
        v.table = Some(grid);
        v.result = Some(result);
        v.mode = ViewMode::Table;
        Ok(v)
    }

    /// The files of the rows of a query's result (see
    /// [`list_query::QueryResult::paths`]): of the marked rows when some
    /// are, and of those the filter of the table keeps.
    pub fn result_paths(&self) -> Option<Result<Vec<PathBuf>, String>> {
        let result = self.result.as_ref()?;
        let t = self.table.as_ref()?;
        Some(result.paths(&t.marked, t.filter_expr.as_ref()))
    }

    /// `s` in the result of a query: sorts its rows by the column under
    /// the cursor, and the other way round on the same column. The query
    /// does not run again, and the filter that was on stays on; the marks
    /// are of rows that changed place, and go.
    fn sort_result(&mut self) {
        let (Some(result), Some(t)) = (&self.result, &self.table) else {
            return;
        };
        let col = t.cursor_col;
        let Some(column) = t.headers.get(col).cloned() else {
            return;
        };
        let descending = matches!(result.sort, Some((c, false)) if c == col);
        let sorted = Arc::new(result.sorted_by(col, descending));
        let filter = t.active_filter.clone();
        match tabular_loader::load_list(&self.path, sorted.opener()) {
            Ok(mut grid) => {
                grid.cursor_col = col;
                self.table = Some(grid);
                self.result = Some(sorted);
                if let Some(filter) = filter {
                    self.sql_prompt(&filter);
                }
                let way = if descending {
                    "descending"
                } else {
                    "ascending"
                };
                self.note = Some(format!(
                    "Sorted by {column}, {way} (s again: the other way)"
                ));
            }
            Err(e) => self.note = Some(format!("Cannot sort: {e}")),
        }
    }

    /// `s` in the table of the list: sorts it by the column under the
    /// cursor, and the other way round on the same column. The filter that
    /// was on stays on.
    fn sort_list(&mut self) {
        let (Some(list), Some(t)) = (&self.list, &self.table) else {
            return;
        };
        let Some(column) = t.headers.get(t.cursor_col).cloned() else {
            return;
        };
        let descending = matches!(&list.sort, Some((c, d)) if *c == column && !*d);
        let order = Arc::new(list.snapshot.order_by(&column, descending));
        let opener = list.snapshot.opener_in(Some(order));
        let (col, filter) = (t.cursor_col, t.active_filter.clone());
        match tabular_loader::load_list(&self.path, opener.clone()) {
            Ok(mut grid) => {
                grid.cursor_col = col;
                self.table = Some(grid);
                if let Some(list) = &mut self.list {
                    list.opener = opener;
                    list.sort = Some((column.clone(), descending));
                }
                if let Some(filter) = filter {
                    self.sql_prompt(&filter);
                }
                let way = if descending {
                    "descending"
                } else {
                    "ascending"
                };
                self.note = Some(format!(
                    "Sorted by {column}, {way} (s again: the other way)"
                ));
            }
            Err(e) => self.note = Some(format!("Cannot sort: {e}")),
        }
    }

    pub fn from_bytes(path: PathBuf, size: u64, data: Vec<u8>) -> Self {
        let binary = looks_binary(&data);
        Self::build(
            path,
            size,
            data,
            Charset::Utf8,
            binary,
            MAX_BYTES as usize,
            true,
        )
    }

    /// Text with ANSI colors (git's graph), shown in those colors and
    /// without the escape sequences.
    pub fn from_ansi(path: PathBuf, data: &[u8]) -> Self {
        let (plain, colors) = crate::highlight::from_ansi(data);
        let mut v = Self::from_bytes(path, plain.len() as u64, plain);
        if v.mode == ViewMode::Text {
            v.colors_on = colors.is_some();
            v.colors = colors;
        }
        v
    }

    /// `data` shown as `charset` text, or as hex when it is `binary`.
    /// `limit` is the read limit, which sets the lines' memory budget;
    /// `strip_ansi` is `LoadOptions::strip_ansi`, needed before the colors
    /// are chosen.
    fn build(
        path: PathBuf,
        size: u64,
        data: Vec<u8>,
        charset: Charset,
        binary: bool,
        limit: usize,
        strip_ansi: bool,
    ) -> Self {
        let mode = if binary {
            ViewMode::Hex
        } else {
            ViewMode::Text
        };
        let data_len = data.len() as u64;
        let text = text_lines(&charset::decode(&data, charset), line_budget(limit));
        let (lines, bidi) = (Text::from(text.lines), text.bidi);
        let mut v = Viewer {
            color_name: None,
            colors_on: false,
            colors: None,
            patch: None,
            patch_file: false,
            patch_list: None,
            log_file: false,
            ansi_removed: 0,
            follow: Follow::default(),
            path,
            size,
            mode,
            lines,
            bidi,
            data,
            top: 0,
            left: 0,
            page: 1,
            width: 80,
            hit: None,
            inspect: None,
            forward: true,
            note: None,
            table_task: None,
            on_disk: false,
            behind: None,
            wrap: false,
            line_numbers: false,
            sub_top: 0,
            mark: None,
            load: LoadOptions {
                strip_ansi,
                ..LoadOptions::view(limit as u64)
            },
            charset,
            charset_manual: false,
            dump_charset: Charset::Cp437,
            compression: None,
            cut: size > data_len,
            binary,
            lines_cut: text.cut,
            problem: None,
            table: None,
            list: None,
            result: None,
            sheet_list: None,
            structure_view: None,
            record_view: None,
            filter: None,
            md: None,
            md_file: false,
            notebook: false,
            office: None,
            guide: false,
            epub: false,
            fb2: false,
            mobi: false,
            reader: None,
            reader_options: reader::ReaderOptions::default(),
            jump: None,
            jumps_back: Vec::new(),
            guide_read: None,
            guide_screen: 0,
            guide_back: Vec::new(),
            md_back: Vec::new(),
            md_root: None,
            exe: false,
            cert: false,
            strings: None,
            torrent: false,
            media: None,
            image: None,
            image_info: None,
            picture: None,
            image_task: None,
            picture_view: image::View::default(),
            picture_shown: None,
            picture_place: None,
            picking: None,
            picked: false,
            panel: None,
            panel_left: None,
            panel_wanted: None,
            whole_image_asked: false,
            book_picture: None,
            book_picture_read: None,
            inline: InlinePictures::default(),
            comic: None,
            comic_report: false,
            pdf_password: false,
            pdf_tries: 0,
            pdf_contents: None,
            pdf_back: None,
            pdf_texts: None,
            join_paragraphs: true,
            joined: 0,
            book_font: typeset::protocol::Font::BOOK,
            pdf_find: None,
            pdf_pattern: None,
            pdf_hit: None,
            pdf_reading_text: None,
            pdf_text_back: None,
            book_scale: 1.0,
            by_panels: false,
            grid: None,
            pair: None,
            comic_area: None,
            comic_check: false,
            cert_der: false,
            linux_pkg: None,
            pkg: None,
            pkg_task: None,
            tree_format: None,
            tree: None,
            tree_cursor: 0,
            partial: false,
            seeking: None,
            awaited: None,
            wish: None,
        };
        if !binary {
            v.choose_colors();
            v.colors_on = v.colors.is_some();
        }
        v
    }

    pub fn charset(&self) -> Charset {
        if self.mode == ViewMode::Dump {
            self.dump_charset
        } else {
            self.charset
        }
    }

    /// Whether what is on the screen is the text of the file with its tabs
    /// as spaces: not hex, a table, a document shown as text of its own
    /// making, or the pages of Markdown, whose tab stop is fixed.
    fn has_tab_stops(&self) -> bool {
        self.mode == ViewMode::Text && !self.binary && !self.no_source()
    }

    /// `2`, `4` and `8` in a text: a tab stop every that many columns, and
    /// `0` (`None`) the one the program started with. The lines are laid out
    /// again from the bytes, at the line that was at the top. It stays for
    /// the texts opened after this one, until the program ends.
    fn set_tab_stop(&mut self, tab: Option<usize>) {
        use std::sync::atomic::Ordering::Relaxed;
        let tab = tab.unwrap_or_else(|| TAB_START.load(Relaxed));
        if tab != tab_width() {
            let line = self.top_line();
            let (manual, on) = (self.charset_manual, self.colors_on);
            set_tab_width(tab);
            self.set_charset(self.charset);
            self.charset_manual = manual;
            self.colors_on = on && self.colors.is_some();
            // A window knows only its first lines again: there when it is counted.
            if self.windowed() {
                self.wish = Some(line);
            }
        }
        self.note = Some(format!("Tab stop: {tab}"));
    }

    /// O: the next codepage, decoded again from the bytes.
    pub fn cycle_charset(&mut self) {
        if self.mode == ViewMode::Dump {
            let next = self.dump_charset.next_dump();
            self.dump_charset = next;
            self.note = Some(format!(
                "Codepage: {} ({})",
                next.name(),
                next.description()
            ));
            return;
        }
        let next = self.charset.next();
        self.set_charset(next);
        self.charset_manual = true;
        self.note = Some(format!(
            "Codepage: {} ({})",
            next.name(),
            next.description()
        ));
    }

    /// Decodes `data` as `charset` again, keeping the colors' name and
    /// whether they are on. A UTF-16 pick on a file in hex whose text then
    /// looks right switches to text mode (at the top), since that is what
    /// the user asked to see; other picks keep the mode.
    fn set_charset(&mut self, charset: Charset) {
        self.charset = charset;
        let text = charset::decode(&self.data, charset);
        let readable = !looks_binary(text.as_bytes());
        if self.windowed() {
            // `data` is only the start of the file: the window reads the
            // lines again as `charset`, and a filter goes over them again.
            if self.mode == ViewMode::Hex
                && readable
                && matches!(charset, Charset::Utf16Le | Charset::Utf16Be)
            {
                self.mode = ViewMode::Text;
                self.binary = false;
                self.top = 0;
                self.left = 0;
            }
            if let Some(w) = self.lines.window_mut() {
                w.set_charset(charset);
            }
            self.bidi.clear();
            self.hit = None;
            self.seeking = None;
            self.awaited = None;
            self.refilter();
            if self.mode == ViewMode::Text {
                self.top = self.top.min(self.text_rows().saturating_sub(1));
            }
            self.sub_top = 0;
            self.fill_window();
            return;
        }
        if self.mode == ViewMode::Hex
            && readable
            && matches!(charset, Charset::Utf16Le | Charset::Utf16Be)
        {
            self.mode = ViewMode::Text;
            self.binary = false;
            self.top = 0;
            self.left = 0;
        }
        let text = text_lines(&text, line_budget(self.load.limits.output));
        self.lines = text.lines.into();
        self.bidi = text.bidi;
        self.lines_cut = text.cut;
        self.refilter();
        let had_colors = self.colors.is_some();
        if readable {
            self.choose_colors();
        } else {
            self.colors = None;
            self.patch = None;
            self.patch_file = false;
        }
        self.colors_on = self.colors.is_some() && (self.colors_on || !had_colors);
        self.hit = None;
        if !self.render_markdown() && self.mode == ViewMode::Rendered {
            self.mode = ViewMode::Text;
        }
        if self.mode == ViewMode::Text {
            self.top = self.top.min(self.text_rows().saturating_sub(1));
        } else if let Some(md) = self.md.as_ref().filter(|_| self.mode == ViewMode::Rendered) {
            self.top = self.top.min(md.row_count().saturating_sub(1));
        }
        self.sub_top = 0;
    }

    /// Colors as if it were the file `name` (`x.diff` for git's output, or
    /// `highlight::GIT_STATUS`).
    pub fn colored_as(mut self, name: &Path) -> Self {
        if self.mode == ViewMode::Text {
            self.color_name = Some(name.to_path_buf());
            self.choose_colors();
            self.colors_on = self.colors.is_some();
        }
        self
    }

    /// How many bidi controls were hidden behind a `·`.
    pub fn bidi_count(&self) -> usize {
        match &self.md {
            Some(md) if self.mode == ViewMode::Rendered => md.bidi(),
            _ => self
                .lines
                .window()
                .map_or(self.bidi.len(), TextWindow::bidi_total),
        }
    }

    /// Where the bidi controls of `text_lines` were swapped for `·`:
    /// (line, character column), in order.
    pub fn bidi_marks(&self) -> &[(usize, usize)] {
        &self.bidi
    }

    /// The file has a rendered mode.
    #[cfg(test)]
    pub fn can_render(&self) -> bool {
        self.md.is_some() || self.tree.is_some()
    }

    /// Not all of the document is rendered.
    pub fn rendered_cut(&self) -> bool {
        self.mode == ViewMode::Rendered && self.md.as_ref().is_some_and(markdown::Doc::cut)
    }

    /// The source line at the top of the rendered mode's window.
    pub fn rendered_line(&self) -> usize {
        self.md.as_ref().map_or(0, |d| d.source_of(self.top))
    }

    /// Not all of the file is shown: its bytes, or its text's lines.
    pub fn truncated(&self) -> bool {
        self.cut || self.lines_cut
    }

    /// The text's lines, when they are all in memory: none for a file in
    /// hex, for a document with no text of its own (Office, a book, a
    /// program), or for a window over a big file. Bytes that looked binary
    /// have none either, whatever mode shows them (a SQLite file opens as a
    /// table in V), until a UTF-16 pick with O makes them readable text.
    pub fn text_lines(&self) -> Option<&Lines> {
        if self.binary || self.mode == ViewMode::Hex || self.no_source() {
            return None;
        }
        match &self.lines {
            Text::Whole(lines) => Some(lines),
            Text::Window(_) => None,
        }
    }

    /// The bytes and codepage `text_lines` were decoded from, when there
    /// are text lines: for what must see every difference in the text
    /// (the comparison), since `text_lines` shows tabs as spaces, control
    /// and bidi characters as `·`, and drops the `\r` of a line end.
    pub fn text_source(&self) -> Option<(&[u8], Charset)> {
        self.text_lines().map(|_| (&self.data[..], self.charset))
    }

    /// Less than the whole file was read: the read limit, a decompression
    /// that stopped, the line budget, or only the start read for a table.
    pub fn was_cut(&self) -> bool {
        self.cut || self.lines_cut || self.partial
    }

    /// The bytes were cut: by the read limit, or decompression stopped.
    pub fn bytes_cut(&self) -> bool {
        self.cut
    }

    /// The text has more lines than the line budget let in.
    pub fn lines_cut(&self) -> bool {
        self.lines_cut
    }

    /// The decompression failed or stopped on damaged data (the header
    /// keeps saying so).
    pub fn problem(&self) -> Option<&str> {
        self.problem.as_deref()
    }

    /// The bytes the hex mode shows: those read, or all of a window's file.
    fn hex_len(&self) -> usize {
        self.lines
            .window()
            .map_or(self.data.len(), |w| w.size() as usize)
    }

    /// A row of the hex mode.
    fn hex_line(&self, row: usize) -> String {
        let offset = row * HEX_WIDTH;
        match self.lines.window() {
            Some(w) => {
                let bytes = w.hex(offset as u64);
                hex_bytes(&bytes[..bytes.len().min(HEX_WIDTH)], offset)
            }
            None => hex_row(&self.data, offset),
        }
    }

    /// A row of the dump mode: eight-digit hex offset on the left (as in hex),
    /// 64 raw bytes
    /// decoded with `self.dump_charset` on the right.
    fn dump_line(&self, row: usize) -> String {
        let offset = row * DUMP_WIDTH;
        match self.lines.window() {
            Some(w) => {
                let bytes = w.hex(offset as u64);
                dump_bytes(
                    &bytes[..bytes.len().min(DUMP_WIDTH)],
                    offset,
                    self.dump_charset,
                )
            }
            None => dump_row(&self.data, offset, self.dump_charset),
        }
    }

    fn byte_row(&self, row: usize) -> String {
        match self.mode {
            ViewMode::Dump => self.dump_line(row),
            ViewMode::Strings => self.strings.as_ref().map_or(String::new(), |s| s.line(row)),
            _ => self.hex_line(row),
        }
    }

    /// Finds the runs of text of the file, once: in what was read, or, for a
    /// file read in a window, in its first [`strings::MAX_SCAN`] bytes on
    /// the disk. Within the time the viewer has for a file.
    fn ensure_strings(&mut self) {
        if self.strings.is_some() {
            return;
        }
        let until = Instant::now() + self.load.limits.time;
        let from_disk = (self.lines.window().is_some() && self.on_disk)
            .then(|| open_regular(&self.path).ok())
            .flatten()
            .and_then(|file| {
                use std::io::Read;
                let size = file.metadata().ok()?.len();
                let mut head = Vec::new();
                file.take(strings::MAX_SCAN as u64)
                    .read_to_end(&mut head)
                    .ok()?;
                let more = size > head.len() as u64;
                Some(strings::extract(&head, 0, more, until))
            });
        let found = from_disk.unwrap_or_else(|| {
            let head = &self.data[..self.data.len().min(strings::MAX_SCAN)];
            let more = self.cut || self.data.len() > head.len();
            strings::extract(head, 0, more, until)
        });
        self.note = Some(match (found.rows.len(), found.cut) {
            (0, false) => "No run of 4 characters or more in this file".into(),
            (n, false) => format!("{} runs of text", crate::info::group(n as u64)),
            (n, true) => format!(
                "{} runs of text in the first {} of the file: the rest was not looked at",
                crate::info::group(n as u64),
                crate::usage::size(found.scanned)
            ),
        });
        self.strings = Some(found);
    }

    pub fn line_count(&self) -> usize {
        match self.mode {
            ViewMode::Text => self.text_rows(),
            ViewMode::Hex => self.hex_len().div_ceil(HEX_WIDTH),
            ViewMode::Dump => self.hex_len().div_ceil(DUMP_WIDTH),
            ViewMode::Strings => self.strings.as_ref().map_or(0, |s| s.rows.len()),
            ViewMode::Table => self
                .table
                .as_ref()
                .map(|t| t.visible_row_count())
                .unwrap_or(0),
            ViewMode::Rendered => self.md.as_ref().map_or(0, markdown::Doc::row_count),
            ViewMode::Tree => self.tree.as_ref().map_or(0, |t| t.rows().len()),
            ViewMode::Image => 0,
        }
    }

    /// Lines of text read, filtered or not.
    pub fn total_lines(&self) -> usize {
        self.lines.len()
    }

    /// Rows of text mode: the lines the filter kept, or all of them. `top`
    /// and the scrolling count these.
    fn text_rows(&self) -> usize {
        self.filter
            .as_ref()
            .map_or(self.lines.len(), |f| f.rows.len())
    }

    /// The line (index in `lines`) shown at a row of text mode.
    fn line_index(&self, row: usize) -> usize {
        self.filter.as_ref().map_or(row, |f| f.rows[row])
    }

    /// The row showing `line`, or else the first one after it.
    fn row_of_line(&self, line: usize) -> usize {
        self.filter
            .as_ref()
            .map_or(line, |f| f.rows.partition_point(|&l| l < line))
    }

    /// The line at the top of the text mode's window.
    pub fn top_line(&self) -> usize {
        if self.top < self.text_rows() {
            self.line_index(self.top)
        } else {
            0
        }
    }

    /// The filter in effect, if any.
    pub fn line_filter(&self) -> Option<&LineFilterSpec> {
        self.filter.as_ref().map(|f| f.matcher.spec())
    }

    /// Runs the filter again, after `lines` changed.
    fn refilter(&mut self) {
        if let (Some(f), Some(w)) = (&mut self.filter, self.lines.window_mut()) {
            f.rows.clear();
            w.filter(Some(f.matcher.clone()));
            self.top = 0;
            return;
        }
        if let Some(f) = &mut self.filter {
            let matcher = &f.matcher;
            f.rows = (0..self.lines.len())
                .filter(|&i| matcher.matches(&self.lines[i]))
                .collect();
        }
    }

    /// Applies the prompt's filter (empty text turns it off) and says what
    /// happened. A filter that keeps nothing or is invalid changes nothing.
    /// The line at the top stays there, or the next one that is left.
    pub fn apply_line_filter(&mut self, spec: &LineFilterSpec) -> String {
        let total = self.lines.len();
        let anchor = self.top_line();
        if self.windowed() {
            // The file is gone over in another thread: the lines come as they
            // are found (see `poll_text`).
            let matcher = match (spec.text.is_empty(), LineMatcher::new(spec)) {
                (true, _) => None,
                (false, Ok(m)) => Some(m),
                (false, Err(e)) => return e,
            };
            self.filter = matcher.clone().map(|matcher| LineFilter {
                matcher,
                rows: Vec::new(),
            });
            let on = matcher.is_some();
            if let Some(w) = self.lines.window_mut() {
                w.filter(matcher);
            }
            self.hit = self.hit.filter(|h| h.mode != ViewMode::Text);
            self.awaited = None;
            self.sub_top = 0;
            self.top = if on { 0 } else { anchor };
            return if on {
                format!("{FILTERING_TEXT} (Esc stops)")
            } else {
                format!("Filter off: {total} lines")
            };
        }
        let (filter, note) = if spec.text.is_empty() {
            (None, format!("Filter off: {total} lines"))
        } else {
            let matcher = match LineMatcher::new(spec) {
                Ok(m) => m,
                Err(e) => return e,
            };
            let rows: Vec<usize> = (0..total)
                .filter(|&i| matcher.matches(&self.lines[i]))
                .collect();
            if rows.is_empty() {
                return format!("No lines match \"{}\": filter not changed", spec.text);
            }
            let note = format!("Filter: {} of {total} lines", rows.len());
            (Some(LineFilter { matcher, rows }), note)
        };
        self.filter = filter;
        self.hit = self
            .hit
            .filter(|h| h.mode != ViewMode::Text || self.line_kept(h.line));
        self.top = self.row_of_line(anchor);
        if self.wrap {
            self.top = self.top.min(self.text_rows().saturating_sub(1));
        } else {
            self.top = self
                .top
                .min(self.text_rows().saturating_sub(self.page.max(1)));
        }
        self.sub_top = 0;
        note
    }

    /// `line` is on screen under the current filter.
    fn line_kept(&self, line: usize) -> bool {
        self.filter
            .as_ref()
            .is_none_or(|f| f.rows.binary_search(&line).is_ok())
    }

    /// The lines that fit in `height`, with the offset already applied, and
    /// the match to highlight in each one (columns in the displayed line).
    #[cfg(test)]
    pub fn visible_lines(&self, height: usize) -> Vec<String> {
        self.visible(height).into_iter().map(|(l, _)| l).collect()
    }

    #[cfg(test)]
    pub fn visible(&self, height: usize) -> Vec<(String, Option<(usize, usize)>)> {
        let hit = self.hit.filter(|h| h.mode == self.mode);
        match self.mode {
            ViewMode::Text if !self.wrap => {
                let range = self.top..(self.top + height).min(self.text_rows());
                range
                    .map(|row| {
                        let i = self.line_index(row);
                        let line: String = self.lines[i].chars().skip(self.left).collect();
                        let mark = hit.filter(|h| h.line == i).and_then(|h| {
                            let s = h.start.saturating_sub(self.left);
                            let e = h.end.saturating_sub(self.left);
                            (e > s).then_some((s, e))
                        });
                        (line, mark)
                    })
                    .collect()
            }
            ViewMode::Text => {
                let cw = self.content_width();
                let mut out = Vec::new();
                let mut row = self.top;
                let mut sub_idx = self.sub_top;
                while out.len() < height && row < self.text_rows() {
                    let line_idx = self.line_index(row);
                    let ranges = wrap_line_ranges(&self.lines[line_idx], cw);
                    while sub_idx < ranges.len() && out.len() < height {
                        let r = &ranges[sub_idx];
                        let chars: String = self.lines[line_idx]
                            .chars()
                            .skip(r.start)
                            .take(r.end - r.start)
                            .collect();
                        let mark = hit.filter(|h| h.line == line_idx).and_then(|h| {
                            let s = h.start.max(r.start);
                            let e = h.end.min(r.end);
                            if e > s {
                                Some((s - r.start, e - r.start))
                            } else {
                                None
                            }
                        });
                        out.push((chars, mark));
                        sub_idx += 1;
                    }
                    row += 1;
                    sub_idx = 0;
                }
                out
            }
            ViewMode::Hex | ViewMode::Dump | ViewMode::Strings => {
                let range = self.top..(self.top + height).min(self.line_count());
                range
                    .map(|row| {
                        let line = self.byte_row(row);
                        let mark = hit
                            .filter(|h| h.line == row)
                            .map(|_| (0, line.chars().count()));
                        (line, mark)
                    })
                    .collect()
            }
            ViewMode::Table | ViewMode::Rendered | ViewMode::Tree | ViewMode::Image => Vec::new(),
        }
    }

    /// Language being highlighted, if colors are on.
    pub fn language(&self) -> Option<&str> {
        self.colors
            .as_ref()
            .filter(|_| self.colors_on && self.mode == ViewMode::Text)
            .map(|h| h.language.as_str())
    }

    /// Like `visible`, split into colored pieces (syntax colors and the
    /// search match).
    pub fn styled(&mut self, height: usize) -> Vec<StyledRow> {
        self.fill_window();
        let use_colors = self.colors_on && self.mode == ViewMode::Text;
        let hit = self.hit.filter(|h| h.mode == self.mode);
        match self.mode {
            ViewMode::Text if !self.wrap => {
                let range = self.top..(self.top + height).min(self.text_rows());
                let width = self.content_width();
                let kept = self.filter.as_ref().map(|f| f.rows.as_slice());
                let (left, colors, lines, bidi) =
                    (self.left, &mut self.colors, &self.lines, &self.bidi);
                range
                    .map(|row| {
                        let i = kept.map_or(row, |rows| rows[row]);
                        // Only what fits: a line can be megabytes long.
                        let shown = visible_chars(&lines[i], left, width);
                        let mark = hit.filter(|h| h.line == i).and_then(|h| {
                            let s = h.start.saturating_sub(left);
                            let e = h.end.saturating_sub(left);
                            (e > s).then_some((s, e))
                        });
                        let per_char = colors
                            .as_mut()
                            .filter(|_| use_colors)
                            .and_then(|h| h.line(i, lines))
                            .map(|segs| colors_in(segs, left..left + shown.len()))
                            .unwrap_or_default();
                        StyledRow {
                            line_num: if self.line_numbers { Some(i + 1) } else { None },
                            segments: segments_of(shown, i, left, &per_char, bidi, mark),
                        }
                    })
                    .collect()
            }
            ViewMode::Text => {
                let cw = self.content_width();
                let mut out = Vec::new();
                let mut row = self.top;
                let mut sub_idx = self.sub_top;
                let total = self.text_rows();
                while out.len() < height && row < total {
                    let line_idx = self.line_index(row);
                    let line = &self.lines[line_idx];
                    // Only the rows on screen: a line can be megabytes long.
                    let rows: Vec<WrapRow> = WrapRows::new(line, cw)
                        .skip(sub_idx)
                        .take(height - out.len())
                        .collect();
                    if let (Some(first), Some(last)) = (rows.first(), rows.last()) {
                        let shown = first.chars.start..last.chars.end;
                        let per_char = self
                            .colors
                            .as_mut()
                            .filter(|_| use_colors)
                            .and_then(|h| h.line(line_idx, &self.lines))
                            .map(|segs| colors_in(segs, shown.clone()))
                            .unwrap_or_default();
                        for (k, r) in rows.iter().enumerate() {
                            let mark = hit.filter(|h| h.line == line_idx).and_then(|h| {
                                let s = h.start.max(r.chars.start);
                                let e = h.end.min(r.chars.end);
                                (e > s).then(|| (s - r.chars.start, e - r.chars.start))
                            });
                            let colors = per_char
                                .get(r.chars.start - shown.start..)
                                .unwrap_or_default();
                            let chars = line[r.bytes.clone()].chars();
                            out.push(StyledRow {
                                line_num: (self.line_numbers && sub_idx + k == 0)
                                    .then_some(line_idx + 1),
                                segments: segments_of(
                                    chars,
                                    line_idx,
                                    r.chars.start,
                                    colors,
                                    &self.bidi,
                                    mark,
                                ),
                            });
                        }
                    }
                    row += 1;
                    sub_idx = 0;
                }
                out
            }
            ViewMode::Hex | ViewMode::Dump | ViewMode::Strings => {
                self.inspect_follows(height);
                let cursor = self.inspect.filter(|_| self.mode == ViewMode::Hex);
                let range = self.top..(self.top + height).min(self.line_count());
                range
                    .map(|row| {
                        let line = self.byte_row(row);
                        let marked = hit.is_some_and(|h| h.line == row);
                        let segments = match cursor.filter(|at| at / HEX_WIDTH == row) {
                            Some(at) => hex_cursor_segments(&line, at % HEX_WIDTH),
                            None => vec![(line, None, marked, Modifier::empty())],
                        };
                        StyledRow {
                            line_num: None,
                            segments,
                        }
                    })
                    .collect()
            }
            ViewMode::Table | ViewMode::Image => Vec::new(),
            ViewMode::Rendered => self.rendered_rows(height),
            ViewMode::Tree => self.tree_rows(height),
        }
    }

    /// The rendered mode's rows on screen, laid out for the current width.
    /// The text at the top stays there when the width changes.
    fn rendered_rows(&mut self, height: usize) -> Vec<StyledRow> {
        let width = self.doc_width();
        let margin = self.doc_margin();
        if self.epub {
            let style = self.reading().then(|| self.reader_options.style());
            if let Some(md) = &mut self.md {
                md.set_book(style);
            }
        }
        let (top, left, colors) = (self.top, self.left, self.colors_on);
        let numbers = self.line_numbers;
        let hit = self
            .hit
            .filter(|h| h.mode == ViewMode::Rendered)
            .map(|h| (h.line, h.start, h.end));
        let jump = self
            .jump
            .filter(|_| self.follows_links())
            .and_then(|i| self.md.as_ref()?.jumps().get(i))
            .map(|j| (j.line, j.start, j.end));
        let Some(md) = &mut self.md else {
            return Vec::new();
        };
        let mut top = top;
        if md.width() != width {
            // At the very top it stays there: above the first text there can
            // be a label or a rule.
            let anchor = md.anchor(top).filter(|_| top > 0);
            md.layout(width);
            if let Some((line, at)) = anchor {
                top = md.row_of(line, at);
            }
        }
        let end = (top + height).min(md.row_count());
        let rows = (top..end)
            .map(|row| {
                let mut segments = md.row_segments(row, left, colors, hit, jump);
                if margin > 0 {
                    segments.insert(0, (" ".repeat(margin), None, false, Modifier::empty()));
                }
                StyledRow {
                    line_num: md.number_of(row).filter(|_| numbers),
                    segments,
                }
            })
            .collect();
        self.top = top;
        rows
    }

    /// What was typed in the SQL prompt: a condition over the rows on screen or, in
    /// a database, a whole query. What goes wrong leaves the table as it was.
    pub fn sql_prompt(&mut self, text: &str) {
        let text = text.trim();
        let Some(t) = &mut self.table else { return };
        if tabular_loader::is_write_statement(text) {
            self.note = Some(records::READS_ONLY.into());
            return;
        }
        if tabular_loader::is_whole_query(text) {
            if !tabular_loader::is_sqlite(&self.path) {
                self.note =
                    Some("A whole query works on SQLite databases: write a condition".into());
                return;
            }
            let purpose = TableRead::Query {
                text: text.to_string(),
                current: t.current_sheet,
            };
            let (path, query) = (self.path.clone(), text.to_string());
            let load_sqlite = sqlite_loader(self.load.in_background);
            self.read_table(purpose, move |budget| {
                let part = records::SqlitePart::Query(&query);
                load_sqlite(&path, part, budget)
            });
            return;
        }
        // Empty clears the filter first, and then leaves the query.
        if text.is_empty() && t.active_filter.is_none() && t.query.is_some() {
            let current = t.current_sheet;
            self.open_sheet(current);
            return;
        }
        let filter = (!text.is_empty()).then_some(text);
        self.note = Some(match t.apply_filter(filter) {
            Ok(_) if t.window_working() && filter.is_some() => FILTERING.to_string(),
            Ok(count) => format!("Filter matched {count} rows"),
            Err(e) => format!("SQL error: {e}"),
        });
    }

    /// Tab in a table: the list of the file's sheets or tables.
    fn open_sheet_list(&mut self) {
        let Some(t) = &self.table else { return };
        if t.sheets.len() < 2 {
            self.note = Some("This file has only one sheet or table".into());
            return;
        }
        self.sheet_list = Some(table::SheetList::new(&t.sheets, t.current_sheet));
    }

    /// A key in the list of sheets: it takes them all, since typing narrows it.
    fn sheet_list_key(&mut self, key: KeyEvent) {
        let (Some(list), Some(t)) = (&mut self.sheet_list, &self.table) else {
            self.sheet_list = None;
            return;
        };
        let last = list.shown.len().saturating_sub(1);
        let page = self.page.max(1);
        let plain = !key
            .modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
        match key.code {
            KeyCode::Up => list.cursor = list.cursor.saturating_sub(1),
            KeyCode::Down => list.cursor = (list.cursor + 1).min(last),
            KeyCode::PageUp => list.cursor = list.cursor.saturating_sub(page),
            KeyCode::PageDown => list.cursor = (list.cursor + page).min(last),
            KeyCode::Home => list.cursor = 0,
            KeyCode::End => list.cursor = last,
            KeyCode::Backspace => list.pop(&t.sheets),
            KeyCode::Char(c) if plain => list.push(c, &t.sheets),
            KeyCode::Esc | KeyCode::Tab => self.sheet_list = None,
            KeyCode::Enter => {
                let Some(&target) = list.shown.get(list.cursor) else {
                    return;
                };
                // The one already open stays as it is, with its filter and marks.
                let other = target != t.current_sheet || t.query.is_some();
                self.sheet_list = None;
                if other {
                    self.open_sheet(target);
                }
            }
            _ => {}
        }
    }

    /// The rows of the grid on screen: the frame's lines but the column names
    /// and the cell's contents.
    pub fn grid_rows(&self) -> usize {
        self.page.saturating_sub(TABLE_CHROME)
    }

    /// `i` in a table: what the file says of its columns.
    fn open_structure(&mut self) {
        if let Some(t) = &self.table {
            self.structure_view = Some(table::StructureView {
                structure: t.structure(),
                scroll: 0,
            });
        }
    }

    /// A key in the structure: it scrolls, and closes it.
    fn structure_key(&mut self, key: KeyEvent) {
        let Some(view) = &mut self.structure_view else {
            return;
        };
        let last = view.structure.columns.len().saturating_sub(1);
        let page = self.page.max(1);
        match key.code {
            KeyCode::Up => view.scroll = view.scroll.saturating_sub(1),
            KeyCode::Down => view.scroll = (view.scroll + 1).min(last),
            KeyCode::PageUp => view.scroll = view.scroll.saturating_sub(page),
            KeyCode::PageDown => view.scroll = (view.scroll + page).min(last),
            KeyCode::Home => view.scroll = 0,
            KeyCode::End => view.scroll = last,
            KeyCode::Char('c' | 'C') => {
                let text = table::TableGrid::structure_text(&view.structure);
                self.note = Some(copied(&text, "the structure"));
            }
            KeyCode::Esc | KeyCode::Enter | KeyCode::Char('i' | 'I' | 'q' | 'Q') => {
                self.structure_view = None;
            }
            _ => {}
        }
    }

    /// Enter in a table: the record under the cursor, a field per line.
    fn open_record(&mut self) {
        let Some(t) = &self.table else { return };
        if t.visible_row_count() == 0 || t.headers.is_empty() {
            self.note = Some("No record here".into());
            return;
        }
        self.record_view = Some(table::RecordView::default());
    }

    /// A key in the record: it moves among the fields and the records, copies,
    /// and closes it.
    fn record_key(&mut self, key: KeyEvent) {
        let rows = self.grid_rows();
        let page = self.page.saturating_sub(2).max(1);
        let (Some(view), Some(t)) = (&mut self.record_view, &mut self.table) else {
            self.record_view = None;
            return;
        };
        let last = t.headers.len().saturating_sub(1);
        self.note = None;
        match key.code {
            KeyCode::Up => view.field = view.field.saturating_sub(1),
            KeyCode::Down => view.field = (view.field + 1).min(last),
            KeyCode::PageUp => view.field = view.field.saturating_sub(page),
            KeyCode::PageDown => view.field = (view.field + page).min(last),
            KeyCode::Home => view.field = 0,
            KeyCode::End => view.field = last,
            KeyCode::Left => t.handle_key(KeyCode::Up, rows),
            KeyCode::Right => t.handle_key(KeyCode::Down, rows),
            KeyCode::Char(c @ ('c' | 'C')) => {
                let row = t.cursor_file_row();
                let numbered = c == 'C';
                self.note = Some(match t.record_text(numbered) {
                    None => "The record is still being read".into(),
                    Some(text) if numbered => copied(&text, &format!("record {row}, numbered")),
                    Some(text) => copied(&text, &format!("record {row}")),
                });
            }
            KeyCode::Char('y' | 'Y') => {
                let row = t.cursor_file_row();
                self.note = Some(match t.cursor_record() {
                    None => "The record is still being read".into(),
                    Some(record) => {
                        let (name, value) = record.get(view.field).copied().unwrap_or_default();
                        copied(value, &format!("{name} of record {row}"))
                    }
                });
            }
            KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q' | 'Q') => {
                self.record_view = None;
            }
            _ => {}
        }
    }

    /// Handles a key; what does not belong to the viewer itself (close, switch
    /// file, search) comes back as an `Action`.
    pub fn handle_key(&mut self, key: KeyEvent) -> Action {
        self.handle_key_at(key, std::time::Instant::now())
    }

    /// [`handle_key`](Self::handle_key) at `now`: the clock of a book read
    /// takes the time of each key.
    pub fn handle_key_at(&mut self, key: KeyEvent, now: std::time::Instant) -> Action {
        let plain = !key
            .modifiers
            .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
        let overlay = self
            .reader
            .as_ref()
            .is_some_and(|r| r.contents.is_some() || r.notes_view.is_some());
        if self.reading() && plain && !overlay && matches!(key.code, KeyCode::Char('r' | 'R')) {
            self.toggle_remember(now);
            return Action::None;
        }
        // An EPUB in pages: `T` goes between them and its text; `R` and the
        // clock are the text's, at the place of the page (`with_book_text`).
        let book = self.is_book_pages();
        let book_pages = book && self.mode == ViewMode::Image;
        if book
            && plain
            && !overlay
            && self.pdf_contents.is_none()
            && matches!(key.code, KeyCode::Char('t' | 'T'))
            && matches!(self.mode, ViewMode::Image | ViewMode::Rendered)
        {
            self.toggle_book_pages();
            return Action::None;
        }
        if book_pages && plain && matches!(key.code, KeyCode::Char('r' | 'R')) {
            self.with_book_text(|v| v.toggle_remember(now));
            return Action::None;
        }
        // `I`: the report on the book is its text's, in the text.
        if book_pages && plain && matches!(key.code, KeyCode::Char('i' | 'I')) {
            self.toggle_book_pages();
            return self.key(key);
        }
        if book_pages {
            let action = self.key(key);
            self.with_book_text(|v| v.after_reading_key(key, now));
            return action;
        }
        let comic = !book
            && self
                .comic
                .as_ref()
                .is_some_and(|c| c.listed() && !c.is_empty());
        if comic && plain && matches!(key.code, KeyCode::Char('r' | 'R')) {
            self.toggle_comic_memory(now);
            return Action::None;
        }
        if comic && plain && matches!(key.code, KeyCode::Char('i' | 'I')) {
            self.toggle_comic_report();
            return Action::None;
        }
        // T in a PDF: its text, and back to its pages. From the bytes (hex,
        // dump), T goes back to what was there, as in any file.
        if comic
            && self.is_pdf()
            && plain
            && !self.comic_report
            && matches!(self.mode, ViewMode::Image | ViewMode::Rendered)
            && matches!(key.code, KeyCode::Char('t' | 'T'))
        {
            self.toggle_pdf_text();
            return Action::None;
        }
        let action = self.key(key);
        self.after_reading_key(key, now);
        self.after_comic_key(now);
        action
    }

    fn key(&mut self, key: KeyEvent) -> Action {
        // An image being decoded holds no key: Esc closes the viewer, and the
        // decoding is left behind.
        if self.book_picture.is_some() {
            self.book_picture_key(key);
            return Action::None;
        }
        if self.mode == ViewMode::Image
            && let Some(action) = self.comic_key(key)
        {
            return action;
        }
        // Esc while the first image of a book is read: the book stays.
        if key.code == KeyCode::Esc && self.book_picture_read.is_some() {
            self.image_task = None;
            self.book_picture_read = None;
            if self.note.as_deref() == Some(READING_IMAGE) {
                self.note = None;
            }
            return Action::None;
        }
        let stoppable = self.table_task.is_some() || self.pkg_task.is_some();
        if key.code == KeyCode::Esc && stoppable {
            self.stop_reading_table();
            return Action::None;
        }
        // Esc stops a count or a filter going over a whole table first.
        if key.code == KeyCode::Esc
            && self.structure_view.is_none()
            && self.record_view.is_none()
            && self.sheet_list.is_none()
            && self.table.as_mut().is_some_and(TableGrid::stop_window_work)
        {
            self.note = Some("Stopped: what was read so far stays".into());
            return Action::None;
        }
        // Esc stops a search, a filter or the count of a big text first.
        if key.code == KeyCode::Esc
            && self.structure_view.is_none()
            && self.sheet_list.is_none()
            && self.mode != ViewMode::Table
            && self.lines.window_mut().is_some_and(TextWindow::stop_work)
        {
            self.seeking = None;
            self.awaited = None;
            self.note = Some("Stopped: what was read so far stays".into());
            return Action::None;
        }
        if self.structure_view.is_some() {
            self.structure_key(key);
            return Action::None;
        }
        if self.record_view.is_some() {
            self.record_key(key);
            return Action::None;
        }
        if self.sheet_list.is_some() {
            self.sheet_list_key(key);
            return Action::None;
        }
        if self.patch_list.is_some() {
            self.patch_list_key(key);
            return Action::None;
        }
        if self.reading()
            && let Some(action) = self.reading_key(key)
        {
            return action;
        }
        if self.is_book()
            && matches!(key.code, KeyCode::Char('i' | 'I'))
            && !key
                .modifiers
                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
        {
            self.switch_book_view();
            return Action::None;
        }
        // A in a book, read or as its report: the image on the page. Not in
        // Autoview, which opens nothing.
        if self.is_book()
            && self.load.asked
            && matches!(key.code, KeyCode::Char('a' | 'A'))
            && !key
                .modifiers
                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
        {
            self.open_page_picture();
            return Action::None;
        }
        if self.mode == ViewMode::Tree
            && let Some(action) = self.tree_key(key)
        {
            return action;
        }
        if self.mode == ViewMode::Hex
            && !key
                .modifiers
                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT | KeyModifiers::SHIFT)
            && let Some(action) = self.inspect_key(key)
        {
            return action;
        }
        if self.mode == ViewMode::Image
            && let Some(action) = self.picture_key(key)
        {
            return action;
        }
        // Route movement keys to table when in Table mode; with Alt, Home and
        // End are the first and last tagged file.
        let edge = matches!(key.code, KeyCode::Home | KeyCode::End);
        let rows = self.grid_rows();
        if self.mode == ViewMode::Table
            && !(edge && key.modifiers.contains(KeyModifiers::ALT))
            && let Some(t) = &mut self.table
        {
            if edge && key.modifiers.contains(KeyModifiers::CONTROL) {
                t.go_to_end(key.code == KeyCode::End, rows);
                return Action::None;
            }
            match key.code {
                KeyCode::Up
                | KeyCode::Down
                | KeyCode::Left
                | KeyCode::Right
                | KeyCode::PageUp
                | KeyCode::PageDown
                | KeyCode::Home
                | KeyCode::End => {
                    t.handle_key(key.code, rows);
                    return Action::None;
                }
                _ => {}
            }
        }

        let page = self.page.max(1);
        let max_top = self.line_count().saturating_sub(page);
        self.note = None;
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let action = match key.code {
            KeyCode::Char('b' | 'B') if ctrl => Action::Batch,
            KeyCode::Char('d' | 'D') if ctrl => Action::Diff,
            KeyCode::Char('m') | KeyCode::Insert
                if self.mode == ViewMode::Table && !ctrl && !alt =>
            {
                self.toggle_mark();
                Action::None
            }
            KeyCode::Char('M') if self.mode == ViewMode::Table && !ctrl && !alt => {
                if let Some(t) = &mut self.table {
                    t.marked.clear();
                }
                Action::None
            }
            // The file changed under its window: read it again.
            KeyCode::Char('r' | 'R')
                if self.mode == ViewMode::Table
                    && !ctrl
                    && !alt
                    && self.table.as_ref().is_some_and(TableGrid::file_changed) =>
            {
                if let Err(e) = self.reload() {
                    self.note = Some(format!("Cannot read the file again: {e}"));
                }
                Action::None
            }
            // The same under the window of a big text.
            KeyCode::Char('r' | 'R') if !ctrl && !alt && self.text_changed() => {
                if let Err(e) = self.reload() {
                    self.note = Some(format!("Cannot read the file again: {e}"));
                }
                Action::None
            }
            KeyCode::Enter if self.mode == ViewMode::Table && self.table.is_some() => {
                self.open_record();
                Action::None
            }
            // In a guide Enter follows a link: it never closes the viewer.
            KeyCode::Tab | KeyCode::BackTab if self.follows_links() => {
                self.choose_jump(key.code == KeyCode::Tab);
                Action::None
            }
            // In a Markdown file Enter follows the link chosen on the screen;
            // with none, it closes the viewer, as before there were links.
            KeyCode::Enter
                if self.follows_links() && (!self.md_links() || self.md_link_chosen()) =>
            {
                self.follow_jump();
                Action::None
            }
            KeyCode::Backspace if self.follows_links() => {
                self.jump_back();
                Action::None
            }
            KeyCode::Char(c @ (']' | '['))
                if self.guide_read.is_some()
                    && self.follows_links()
                    && key.modifiers.is_empty() =>
            {
                self.guide_step(c == ']');
                Action::None
            }
            KeyCode::Esc | KeyCode::Enter | KeyCode::Char('q' | 'Q' | 'v' | 'V') => Action::Close,
            KeyCode::Home if alt => Action::First,
            KeyCode::End if alt => Action::Last,
            KeyCode::Up => {
                self.scroll_up(1);
                Action::None
            }
            KeyCode::Down => {
                self.scroll_down(1);
                Action::None
            }
            KeyCode::PageUp => {
                self.scroll_up(page);
                Action::None
            }
            KeyCode::PageDown => {
                self.scroll_down(page);
                Action::None
            }
            KeyCode::Home => {
                self.top = 0;
                self.sub_top = 0;
                Action::None
            }
            KeyCode::End => {
                if self.mode == ViewMode::Text && self.wrap {
                    self.top = self.text_rows().saturating_sub(1);
                    self.sub_top = 0;
                } else {
                    self.top = max_top;
                }
                Action::None
            }
            KeyCode::Left if self.mode == ViewMode::Rendered || self.pans() => {
                self.left = self.left.saturating_sub(PAN_STEP);
                Action::None
            }
            KeyCode::Right if self.mode == ViewMode::Rendered || self.pans() => {
                self.left += PAN_STEP;
                Action::None
            }
            KeyCode::Char('t' | 'T')
                if self.result.is_some() && self.mode == ViewMode::Table && ctrl && !alt =>
            {
                Action::TagResult
            }
            KeyCode::Char('s' | 'S')
                if self.result.is_some() && self.mode == ViewMode::Table && ctrl && !alt =>
            {
                Action::SaveQuery
            }
            KeyCode::Char('s' | 'S')
                if self.result.is_some() && self.mode == ViewMode::Table && !ctrl && !alt =>
            {
                self.sort_result();
                Action::None
            }
            KeyCode::Char('s' | 'S')
                if self.list.is_some() && self.mode == ViewMode::Table && !ctrl && !alt =>
            {
                self.sort_list();
                Action::None
            }
            // In the table of the list, W takes its filter back to the list.
            KeyCode::Char('w' | 'W')
                if self.list.is_some() && self.mode == ViewMode::Table && !ctrl && !alt =>
            {
                Action::ToList
            }
            KeyCode::Char('w' | 'W') => {
                self.toggle_wrap();
                Action::None
            }
            // The digits that cut the page of a comic set the tab stop of a
            // text, and 0 is "as it was" in both.
            KeyCode::Char(n @ ('2' | '4' | '8' | '0')) if !ctrl && !alt && self.has_tab_stops() => {
                self.set_tab_stop((n != '0').then_some(n as usize - '0' as usize));
                Action::None
            }
            KeyCode::Char('p' | 'P') if alt && self.media.is_some() => Action::PlayWhole,
            KeyCode::Char('#' | 'l' | 'L') => {
                self.toggle_line_numbers();
                Action::None
            }
            KeyCode::Char('g' | 'G' | ':') => Action::GotoLine,
            KeyCode::Char('t' | 'T') => {
                if self.table.is_some() {
                    self.mode = match self.mode {
                        ViewMode::Table => ViewMode::Text,
                        _ => ViewMode::Table,
                    };
                } else if self.tree.is_some() {
                    match self.mode {
                        ViewMode::Tree => self.tree_to_text(),
                        ViewMode::Text => self.text_to_tree(),
                        _ => self.mode = ViewMode::Tree,
                    }
                } else if self.md.is_some() && self.no_source() {
                    if self.mode == ViewMode::Rendered {
                        self.note =
                            Some("This document has no text source: H shows its bytes".into());
                    } else {
                        self.mode = ViewMode::Rendered;
                        self.top = 0;
                        self.left = 0;
                    }
                } else if self.md.is_some() {
                    match self.mode {
                        ViewMode::Rendered => self.rendered_to_text(),
                        ViewMode::Text => self.text_to_rendered(),
                        _ => {
                            self.mode = ViewMode::Rendered;
                            self.top = 0;
                            self.left = 0;
                        }
                    }
                } else if self.picture.is_some() || self.comic.is_some() {
                    if self.mode == ViewMode::Image {
                        self.note = Some("A picture has no text: H shows its bytes".into());
                    } else {
                        self.mode = ViewMode::Image;
                        self.top = 0;
                        self.left = 0;
                    }
                } else if matches!(
                    self.mode,
                    ViewMode::Hex | ViewMode::Dump | ViewMode::Strings
                ) {
                    // A file with no formatted view: from its bytes to its text.
                    self.mode = ViewMode::Text;
                    self.top = 0;
                    self.sub_top = 0;
                    self.left = 0;
                }
                Action::None
            }
            KeyCode::Char('&') => match self.mode {
                ViewMode::Text => Action::FilterLines,
                // Lines exist in the source: the filter opens over it.
                ViewMode::Rendered => {
                    self.rendered_to_text();
                    Action::FilterLines
                }
                ViewMode::Tree => {
                    self.tree_to_text();
                    Action::FilterLines
                }
                ViewMode::Table => Action::FilterSql,
                ViewMode::Hex | ViewMode::Dump | ViewMode::Strings => {
                    self.note = Some("The line filter works in text mode (H)".into());
                    Action::None
                }
                ViewMode::Image => {
                    self.note = Some("A picture has no lines to filter".into());
                    Action::None
                }
            },
            KeyCode::Char('\\') => {
                if self.mode == ViewMode::Table {
                    Action::FilterSql
                } else {
                    Action::Search {
                        forward: false,
                        from: SearchFrom::Page,
                    }
                }
            }
            KeyCode::Tab if self.mode == ViewMode::Table => {
                self.open_sheet_list();
                Action::None
            }
            KeyCode::Char(c @ (']' | '[' | '}' | '{'))
                if self.mode == ViewMode::Text && self.patch_file =>
            {
                self.patch_jump(c);
                Action::None
            }
            KeyCode::Tab if self.mode == ViewMode::Text && self.patch_file => {
                self.open_patch_list();
                Action::None
            }
            KeyCode::Char(c @ (']' | '[')) if self.is_book() => {
                self.chapter_step(c == ']');
                Action::None
            }
            KeyCode::Char(']') => {
                self.switch_sheet(true);
                Action::None
            }
            KeyCode::Char('[') => {
                self.switch_sheet(false);
                Action::None
            }
            KeyCode::Char('i' | 'I') if self.mode == ViewMode::Table => {
                self.open_structure();
                Action::None
            }
            KeyCode::Char(c) => match c.to_ascii_lowercase() {
                'h' => {
                    self.toggle_mode();
                    Action::None
                }
                'd' => {
                    self.toggle_dump();
                    Action::None
                }
                'o' => {
                    self.cycle_charset();
                    Action::None
                }
                'c' => {
                    self.note = Some(match &self.colors {
                        None if self.windowed() => "No syntax colors in a file this big".into(),
                        None => "No syntax colors for this file".into(),
                        Some(h) => {
                            self.colors_on = !self.colors_on;
                            let state = if self.colors_on { "on" } else { "off" };
                            let what = if self.mode == ViewMode::Rendered {
                                "Code"
                            } else {
                                h.language.as_str()
                            };
                            format!("{what} colors {state}")
                        }
                    });
                    Action::None
                }
                'f' => Action::Search {
                    forward: true,
                    from: SearchFrom::Edge,
                },
                'b' => Action::Search {
                    forward: false,
                    from: SearchFrom::Edge,
                },
                '/' | 's' => Action::Search {
                    forward: true,
                    from: SearchFrom::Page,
                },
                '\\' => Action::Search {
                    forward: false,
                    from: SearchFrom::Page,
                },
                '+' => Action::Continue {
                    forward: Some(true),
                },
                '-' => Action::Continue {
                    forward: Some(false),
                },
                ' ' => Action::Continue { forward: None },
                'm' if !matches!(self.mode, ViewMode::Table | ViewMode::Image) => {
                    self.mark = Some(self.top);
                    self.note = Some("Mark set: ' comes back here".into());
                    Action::None
                }
                // To the mark, which becomes where you were: `'` again goes
                // back, between the two places.
                '\'' if !matches!(self.mode, ViewMode::Table | ViewMode::Image) => {
                    match self.mark.replace(self.top) {
                        Some(mark) => {
                            self.top = mark;
                            self.sub_top = 0;
                            self.note = Some("At the mark: ' goes back".into());
                        }
                        None => {
                            self.mark = None;
                            self.note = Some("No mark: m sets one".into());
                        }
                    }
                    Action::None
                }
                'n' => Action::Next,
                'p' => Action::Prev,
                'u' => Action::Untag,
                'e' => Action::Edit,
                'y' => Action::CopyPath,
                _ => Action::None,
            },
            KeyCode::Insert if key.modifiers.contains(KeyModifiers::CONTROL) => Action::CopyPath,
            KeyCode::F(9) => Action::Search {
                forward: true,
                from: SearchFrom::Page,
            },
            _ => Action::None,
        };
        // T or H may have left the table for a text read only in part.
        self.settle_text();
        if self.mode == ViewMode::Text && self.wrap {
            self.top = self.top.min(self.text_rows().saturating_sub(1));
        } else {
            // The mode may have just changed.
            self.top = self.top.min(self.line_count().saturating_sub(page));
        }
        action
    }

    /// A guide on screen as a document: Tab, Enter and Backspace go through
    /// its links.
    pub fn follows_links(&self) -> bool {
        (self.guide || (self.epub && !self.reading()) || self.md_links())
            && self.mode == ViewMode::Rendered
            && self.md.is_some()
    }

    /// A Markdown file opened with V that has links to follow, or a place
    /// to go back to.
    fn md_links(&self) -> bool {
        self.md_file
            && !self.notebook
            && self.load.asked
            && (!self.md_back.is_empty() || self.md.as_ref().is_some_and(|d| !d.jumps().is_empty()))
    }

    /// For the footer: a Markdown file whose chosen link is on the screen,
    /// which Enter follows; with none, Enter closes the viewer as before.
    pub fn md_link_chosen(&self) -> bool {
        self.md_links() && self.follows_links() && self.jump.is_some_and(|i| self.jump_on_screen(i))
    }

    /// For the footer: Backspace has a place to go back to.
    pub fn can_go_back(&self) -> bool {
        if self.md_links() {
            !self.md_back.is_empty()
        } else {
            true
        }
    }

    /// For the footer: the Markdown file shown has links that Tab chooses.
    pub fn md_has_links(&self) -> bool {
        self.md.as_ref().is_some_and(|d| !d.jumps().is_empty())
    }

    /// For the footer: a Markdown file is shown whose links Tab chooses.
    pub fn md_follows(&self) -> bool {
        self.md_links() && self.follows_links()
    }

    /// The row of jump `i` of the document, if there is one.
    fn jump_row(&self, i: usize) -> Option<usize> {
        let md = self.md.as_ref()?;
        let j = md.jumps().get(i)?;
        Some(md.row_of(j.line, j.start))
    }

    fn jump_on_screen(&self, i: usize) -> bool {
        self.jump_row(i)
            .is_some_and(|r| r >= self.top && r < self.top + self.page.max(1))
    }

    /// Tab and Shift+Tab: the next or the previous link, from the chosen one
    /// when it is on the screen, else from the screen.
    fn choose_jump(&mut self, forward: bool) {
        let Some(md) = &self.md else { return };
        let n = md.jumps().len();
        if n == 0 {
            self.note = Some("No links here".into());
            return;
        }
        let (top, page) = (self.top, self.page.max(1));
        let row = |j: &markdown::Jump| md.row_of(j.line, j.start);
        let next = match self.jump.filter(|&i| self.jump_on_screen(i)) {
            Some(i) if forward => (i + 1) % n,
            Some(i) => (i + n - 1) % n,
            None if forward => md.jumps().iter().position(|j| row(j) >= top).unwrap_or(0),
            None => md
                .jumps()
                .iter()
                .rposition(|j| row(j) < top + page)
                .unwrap_or(n - 1),
        };
        self.jump = Some(next);
        if !self.jump_on_screen(next) {
            let r = self.jump_row(next).unwrap_or(0);
            let last = md.row_count().saturating_sub(page);
            self.top = r.saturating_sub(page / 3).min(last);
        }
    }

    /// Enter: to the entry the chosen link leads to, with its first link
    /// chosen. With none chosen on the screen, it chooses one first.
    fn follow_jump(&mut self) {
        let Some(i) = self.jump.filter(|&i| self.jump_on_screen(i)) else {
            self.choose_jump(true);
            return;
        };
        let Some(md) = &self.md else { return };
        // In a guide the link leads to another screen.
        if self.guide_read.is_some() {
            if let Some(n) = md.jumps().get(i).and_then(|j| ng::entry_of(&j.to)) {
                self.guide_go(n);
            }
            return;
        }
        // The line of an image of a book: Enter opens the image.
        if self.epub
            && self.load.asked
            && let Some(index) = md.jumps().get(i).and_then(|j| epub::picture_index(&j.to))
        {
            self.read_book_picture(index, None, false);
            return;
        }
        if self.md_links() {
            let to = md.jumps().get(i).map(|j| j.to.to_string());
            if let Some(to) = to {
                self.follow_md(i, &to);
            }
            return;
        }
        let Some(line) = md.jumps().get(i).and_then(|j| md.place(&j.to)) else {
            return;
        };
        let page = self.page.max(1);
        if self.jumps_back.len() >= MAX_JUMPS_BACK {
            self.jumps_back.remove(0);
        }
        self.jumps_back.push((self.top, Some(i)));
        self.top = md.row_of(line, 0).min(md.row_count().saturating_sub(page));
        let first = md.jumps().partition_point(|j| j.line < line);
        self.jump = Some(first).filter(|&k| self.jump_on_screen(k));
    }

    /// The links of a guide on the screen: their number, their row of the
    /// screen, and the columns where their text starts and ends on it (from
    /// the left edge of what is shown). A link broken over two rows takes
    /// only its first.
    pub fn jumps_on_screen(&self) -> Vec<(usize, usize, usize, usize)> {
        let Some(md) = self.md.as_ref().filter(|_| self.follows_links()) else {
            return Vec::new();
        };
        let (top, end) = (self.top, self.top + self.page.max(1));
        let jumps = md.jumps();
        let first = jumps.partition_point(|j| md.row_of(j.line, j.start) < top);
        jumps[first..]
            .iter()
            .enumerate()
            .map(|(k, j)| (first + k, j, md.row_of(j.line, j.start)))
            .take_while(|&(_, _, row)| row < end)
            .filter_map(|(i, j, row)| {
                let from = md.column_of(row, j.line, j.start);
                let to = md.column_of(row, j.line, j.end);
                let (from, to) = (from.max(self.left), to.max(self.left));
                (to > from).then(|| (i, row - top, from - self.left, to - self.left))
            })
            .collect()
    }

    /// A click on link `i` of a guide: follows it, as Enter does.
    pub fn click_jump(&mut self, i: usize) {
        if self.follows_links() && self.jump_on_screen(i) {
            self.jump = Some(i);
            self.follow_jump();
        }
    }

    /// Backspace: to where the view was before the last link followed.
    fn jump_back(&mut self) {
        if self.guide_read.is_some() {
            return self.guide_back();
        }
        if self.md_links() {
            return self.md_go_back();
        }
        match self.jumps_back.pop() {
            Some((top, jump)) => {
                self.top = top;
                self.jump = jump;
            }
            None => self.note = Some("Nothing to go back to".into()),
        }
    }

    /// Follows link `i` of a Markdown file, which leads to `to`: a heading
    /// of this file, or another Markdown file beside it, at a heading or at
    /// its start. Where the link really leads is checked here (see
    /// `md_target`); one that may not be followed stays, and the note says
    /// why. Backspace comes back.
    fn follow_md(&mut self, i: usize, to: &str) {
        let Some(link) = markdown::local_link(to) else {
            self.note = Some("This link is not followed".into());
            return;
        };
        let here = MdPlace {
            file: None,
            top: self.top,
            jump: Some(i),
        };
        let Some(file) = link.file else {
            if let Some(place) = &link.place
                && self.md_scroll_to(place)
            {
                self.md_push(here);
            }
            return;
        };
        let target = match self.md_target(&file) {
            Ok(t) => t,
            Err(why) => {
                self.note = Some(why);
                return;
            }
        };
        let left = MdPlace {
            file: Some(self.path.clone()),
            ..here
        };
        match self.md_open(target) {
            Ok(()) => {
                self.md_push(left);
                if let Some(place) = &link.place {
                    self.md_scroll_to(place);
                }
            }
            Err(why) => self.note = Some(why),
        }
    }

    fn md_push(&mut self, place: MdPlace) {
        if self.md_back.len() >= MAX_JUMPS_BACK {
            self.md_back.remove(0);
        }
        self.md_back.push(place);
    }

    /// Scrolls to the heading whose anchor is `place`, with the first link
    /// under it chosen if it shows. Without such a heading the view stays,
    /// and the note says so.
    fn md_scroll_to(&mut self, place: &str) -> bool {
        let Some(md) = &self.md else { return false };
        let Some(line) = md.place(&place.to_lowercase()) else {
            self.note = Some("No heading by that name in this file".into());
            return false;
        };
        let page = self.page.max(1);
        self.top = md.row_of(line, 0).min(md.row_count().saturating_sub(page));
        self.left = 0;
        self.hit = None;
        let first = md.jumps().partition_point(|j| j.line < line);
        self.jump = Some(first).filter(|&k| self.jump_on_screen(k));
        true
    }

    /// The file a link of this Markdown file leads to, `file` being what the
    /// link writes: only on this disk, only inside the folder of the first
    /// file opened once every `..` and symbolic link is resolved, and only a
    /// file whose real name says Markdown.
    fn md_target(&mut self, file: &str) -> Result<PathBuf, String> {
        if !self.on_disk {
            return Err(
                "Links to other files are not followed inside an archive or on a remote machine"
                    .into(),
            );
        }
        let folder = |p: &Path| match p.parent() {
            Some(d) if !d.as_os_str().is_empty() => d.to_path_buf(),
            _ => PathBuf::from("."),
        };
        let root = match &self.md_root {
            Some(r) => r.clone(),
            None => {
                let r = folder(&self.path)
                    .canonicalize()
                    .map_err(|e| format!("Cannot follow the link: {e}"))?;
                self.md_root = Some(r.clone());
                r
            }
        };
        let real = folder(&self.path)
            .join(file)
            .canonicalize()
            .map_err(|_| "The file this link leads to is not there".to_string())?;
        if !real.starts_with(&root) {
            return Err("This link leads out of the folder of the first file: not followed".into());
        }
        if !markdown::is_markdown(&real) {
            return Err("This link leads to a file that is not Markdown: not followed".into());
        }
        Ok(real)
    }

    /// Shows the Markdown file at `path` in place of this one, rendered and
    /// from its top, with the settings of the view and its way back. A file
    /// over the limit of Markdown, or that does not render, is not shown.
    fn md_open(&mut self, path: PathBuf) -> Result<(), String> {
        let max = markdown::MAX_INPUT.min(self.load.limits.output) as u64;
        let data = read_bounded(&path, max).map_err(|why| format!("Not followed: {why}"))?;
        let size = data.len() as u64;
        let mut new = Self::from_file(path, size, data, self.load);
        if !new.md_file || new.notebook || new.md.is_none() || new.mode != ViewMode::Rendered {
            return Err("Not followed: the file does not render as Markdown".into());
        }
        new.on_disk = true;
        (new.page, new.width) = (self.page, self.width);
        new.wrap = self.wrap;
        new.line_numbers = self.line_numbers;
        new.reader_options = self.reader_options;
        new.md_root = self.md_root.take();
        new.md_back = std::mem::take(&mut self.md_back);
        let width = new.doc_width();
        if let Some(md) = &mut new.md {
            md.layout(width);
        }
        *self = new;
        Ok(())
    }

    /// Backspace in a Markdown file: to where the view was before the last
    /// link followed, in the file it was in.
    fn md_go_back(&mut self) {
        let Some(back) = self.md_back.pop() else {
            self.note = Some("Nothing to go back to".into());
            return;
        };
        if let Some(file) = back.file
            && let Err(why) = self.md_open(file)
        {
            self.note = Some(why);
            return;
        }
        let page = self.page.max(1);
        if let Some(md) = &self.md {
            self.top = back.top.min(md.row_count().saturating_sub(page));
        }
        self.jump = back.jump;
        self.left = 0;
        self.hit = None;
    }

    /// The arrows scroll sideways in text mode without wrap.
    fn pans(&self) -> bool {
        self.mode == ViewMode::Text && !self.wrap
    }

    /// To the source, at the line the document was showing.
    fn rendered_to_text(&mut self) {
        // An Office document or a binary has no text of its own: its bytes.
        if self.no_source() {
            self.mode = ViewMode::Hex;
            self.top = 0;
            self.left = 0;
            return;
        }
        let line = self.rendered_line();
        self.mode = ViewMode::Text;
        self.top = self.row_of_line(line);
        self.sub_top = 0;
        self.left = 0;
    }

    /// To the document, at the line the source was showing.
    fn text_to_rendered(&mut self) {
        let line = self.top_line();
        self.mode = ViewMode::Rendered;
        self.top = self.md.as_ref().map_or(0, |d| d.row_of_source(line));
        self.sub_top = 0;
        self.left = 0;
    }

    /// A file that is not text has runs of text to look for; in one that is
    /// text they would be the text itself.
    fn has_strings(&self) -> bool {
        self.no_source() || looks_binary(&self.data)
    }

    /// H: straight to hex from any other view; from hex on to the dump; from
    /// the dump, in a file that is not text, to its runs of text; and then
    /// back to the view the file opened in.
    fn toggle_mode(&mut self) {
        let from = self.mode;
        self.mode = match self.mode {
            ViewMode::Hex => ViewMode::Dump,
            ViewMode::Dump if self.has_strings() => ViewMode::Strings,
            ViewMode::Dump => self.home_mode(),
            ViewMode::Strings => self.home_mode(),
            _ => ViewMode::Hex,
        };
        if self.mode == ViewMode::Strings {
            self.ensure_strings();
        }
        self.keep_offset(from);
        self.sub_top = 0;
        self.left = 0;
    }

    /// The views of this file other than the one on screen, in the order of
    /// the menu: the formatted one (table, tree or document), hex, dump and
    /// text.
    pub fn other_views(&self) -> Vec<OtherView> {
        let formatted = if self.table.is_some() {
            Some((ViewMode::Table, "Table", "Table"))
        } else if self.tree.is_some() {
            Some((ViewMode::Tree, "Tree", "Tree"))
        } else if self.md.is_some() {
            Some((ViewMode::Rendered, "formaTted", "Formatted"))
        } else if self.picture.is_some() || self.comic.is_some() {
            Some((ViewMode::Image, "picTure", "Picture"))
        } else {
            None
        };
        let bytes = matches!(
            self.mode,
            ViewMode::Hex | ViewMode::Dump | ViewMode::Strings
        );
        let mut views = Vec::new();
        if let Some((mode, word, name)) = formatted
            && mode != self.mode
        {
            // T goes to it from the text and from the bytes.
            views.push(OtherView::new(word, name, Some('t')));
        }
        if self.mode != ViewMode::Hex {
            // From the dump, H goes on to the view the file opened in.
            let direct = self.mode != ViewMode::Dump || self.home_mode() == ViewMode::Hex;
            views.push(OtherView::new("Hex", "Hex", direct.then_some('h')));
        }
        if self.mode != ViewMode::Dump {
            views.push(OtherView::new("Dump", "Dump", Some('d')));
        }
        if bytes && self.mode != ViewMode::Strings && self.has_strings() {
            // After the dump, on the way of H. Named only among the views
            // of the bytes: the line of a picture or of a comic has no room.
            let direct = self.mode == ViewMode::Dump;
            views.push(OtherView::new("Strings", "Strings", direct.then_some('h')));
        }
        if self.mode != ViewMode::Text
            && !((self.md.is_some() || self.picture.is_some()) && self.no_source())
        {
            // From the bytes of a file with a formatted view, T goes to that
            // view first: the text is one more T away.
            let direct = !(bytes && formatted.is_some());
            views.push(OtherView::new("Text", "Text", direct.then_some('t')));
        }
        views
    }

    /// The mode a file opens in, where the dump goes back to: its table, tree
    /// or rendered page, its text, or its bytes when it has no text.
    fn home_mode(&self) -> ViewMode {
        if self.table.is_some() {
            ViewMode::Table
        } else if self.tree.is_some() {
            ViewMode::Tree
        } else if self.md.is_some() {
            ViewMode::Rendered
        } else if self.picture.is_some() || self.comic.is_some() {
            ViewMode::Image
        } else if self.no_source() || looks_binary(&self.data) {
            ViewMode::Hex
        } else {
            ViewMode::Text
        }
    }

    fn toggle_dump(&mut self) {
        let from = self.mode;
        self.mode = if self.mode == ViewMode::Dump {
            self.home_mode()
        } else {
            ViewMode::Dump
        };
        self.keep_offset(from);
        self.sub_top = 0;
        self.left = 0;
    }

    /// From hex to dump and back, the byte at the top of the screen stays
    /// there; any other change of mode starts at the top of the file.
    fn keep_offset(&mut self, from: ViewMode) {
        let bytes = |m| matches!(m, ViewMode::Hex | ViewMode::Dump | ViewMode::Strings);
        if !(bytes(from) && bytes(self.mode)) {
            self.top = 0;
            return;
        }
        // Among the runs of text, the row at the top says the offset.
        let offset = match (from, &self.strings) {
            (ViewMode::Strings, Some(s)) => s.rows.get(self.top).map_or(0, |r| r.offset as usize),
            (ViewMode::Strings, None) => 0,
            _ => self.top * row_bytes(from),
        };
        self.top = match (self.mode, &self.strings) {
            (ViewMode::Strings, Some(s)) => s.row_at(offset as u64),
            (ViewMode::Strings, None) => 0,
            _ => offset / row_bytes(self.mode),
        };
    }

    /// New search, from the start/end of the file or the current page.
    pub fn search(&mut self, pattern: &Pattern, forward: bool, from: SearchFrom) -> bool {
        self.forward = forward;
        if self.searches_pages() {
            self.pdf_search(pattern.clone(), forward, from);
            return true;
        }
        if self.mode == ViewMode::Tree {
            let at = match from {
                SearchFrom::Edge => None,
                SearchFrom::Page => self
                    .tree
                    .as_ref()
                    .and_then(|t| t.rows().get(self.tree_cursor).copied()),
            };
            return self.find_tree(pattern, forward, at);
        }
        // From the edge of a guide: from its first or its last screen.
        if self.guide_read.is_some()
            && self.mode == ViewMode::Rendered
            && matches!(from, SearchFrom::Edge)
        {
            let edge = match forward {
                true => 0,
                false => self.guide_read.as_ref().map_or(0, |g| g.screens() - 1),
            };
            let before = (
                self.guide_screen,
                self.top,
                self.jump,
                self.guide_back.len(),
            );
            if edge != self.guide_screen {
                self.guide_show(edge);
            }
            let pos = if forward {
                (0, 0)
            } else {
                (usize::MAX, usize::MAX)
            };
            let found = self.find_from(pattern, forward, pos);
            // Backspace comes back to where the search started, not to the
            // edge it went through.
            self.guide_back.truncate(before.3);
            if found && self.guide_screen != before.0 {
                self.guide_back.push((before.0, before.1, before.2));
            } else if !found && self.guide_show(before.0) {
                self.top = before.1;
                self.jump = before.2;
            }
            return found;
        }
        let pos = match (from, forward) {
            (SearchFrom::Edge, true) => (0, 0),
            (SearchFrom::Edge, false) => (usize::MAX, usize::MAX),
            (SearchFrom::Page, true) => (self.top, 0),
            (SearchFrom::Page, false) => ((self.top + self.page).saturating_sub(1), usize::MAX),
        };
        // The rendered mode searches its logical lines, not the rows.
        let pos = match (&self.md, self.mode, from) {
            (Some(md), ViewMode::Rendered, SearchFrom::Page) => {
                let at = if forward {
                    md.anchor(pos.0)
                } else {
                    md.anchor_back(pos.0)
                };
                at.unwrap_or(pos)
            }
            _ => pos,
        };
        self.find_from(pattern, forward, pos)
    }

    /// Next match after the last one found (or the page).
    pub fn search_next(&mut self, pattern: &Pattern, forward: bool) -> bool {
        self.forward = forward;
        if self.searches_pages() {
            self.pdf_search_next(pattern.clone(), forward);
            return true;
        }
        if self.mode == ViewMode::Tree {
            let at = match self.hit.filter(|h| h.mode == ViewMode::Tree) {
                Some(h) => Some(h.line as u32),
                None => self
                    .tree
                    .as_ref()
                    .and_then(|t| t.rows().get(self.tree_cursor).copied()),
            };
            return self.find_tree(pattern, forward, at);
        }
        let row = |h: Hit| match h.mode {
            ViewMode::Text => self.row_of_line(h.line),
            _ => h.line,
        };
        let pos = match self.hit.filter(|h| h.mode == self.mode) {
            Some(h) if forward => (row(h), h.start + 1),
            Some(h) => (row(h), h.start),
            None => return self.search(pattern, forward, SearchFrom::Page),
        };
        self.find_from(pattern, forward, pos)
    }

    /// Searches from (line, column) — in hex and dump, the column is ignored
    /// and the position is in bytes.
    fn find_from(&mut self, pattern: &Pattern, forward: bool, (line, col): (usize, usize)) -> bool {
        if self.windowed() && matches!(self.mode, ViewMode::Text | ViewMode::Hex | ViewMode::Dump) {
            return self.find_in_window(pattern, forward, line, col);
        }
        let hit = match self.mode {
            ViewMode::Text => self.find_text(pattern, forward, line, col),
            ViewMode::Hex | ViewMode::Dump => {
                let width = row_bytes(self.mode);
                let byte = match self.hit.filter(|h| h.mode == self.mode) {
                    Some(h) if line == h.line && col == h.start + 1 => h.start + 1,
                    Some(h) if line == h.line && col == h.start => h.start,
                    _ if line == usize::MAX => self.hex_len(),
                    _ => line.saturating_mul(width),
                };
                let found = if forward {
                    pattern.find_in_bytes(&self.data, byte)
                } else {
                    pattern.rfind_in_bytes(&self.data, byte)
                };
                found.map(|(s, e)| Hit {
                    mode: self.mode,
                    line: s / width,
                    start: s,
                    end: e,
                })
            }
            ViewMode::Strings => self.find_strings(pattern, forward, line),
            ViewMode::Table | ViewMode::Tree | ViewMode::Image => None,
            ViewMode::Rendered => self
                .find_rendered(pattern, forward, line, col)
                .or_else(|| self.find_in_guide(pattern, forward)),
        };
        match hit {
            Some(h) => {
                self.show(h);
                true
            }
            None => false,
        }
    }

    /// Searches the runs of text, row by row, from `line`: past the row of
    /// the match on screen, so that a search again goes on.
    fn find_strings(&self, pattern: &Pattern, forward: bool, line: usize) -> Option<Hit> {
        let rows = &self.strings.as_ref()?.rows;
        let on_hit = self
            .hit
            .filter(|h| h.mode == ViewMode::Strings && h.line == line)
            .is_some();
        let hit = |i: usize| {
            pattern
                .find_in_line(&rows[i].text, 0)
                .map(|(start, end)| Hit {
                    mode: ViewMode::Strings,
                    line: i,
                    start,
                    end,
                })
        };
        if forward {
            let from = if on_hit { line + 1 } else { line };
            (from.min(rows.len())..rows.len()).find_map(hit)
        } else {
            let before = if on_hit { line } else { line.saturating_add(1) };
            (0..before.min(rows.len())).rev().find_map(hit)
        }
    }

    /// Starts a search over a window's file, from a row of the text (or, in
    /// hex/dump, from a row of bytes). The match is shown when it is found (see
    /// `poll_text`); false only when there is nothing to search.
    fn find_in_window(&mut self, pattern: &Pattern, forward: bool, row: usize, col: usize) -> bool {
        let mode = self.mode;
        if mode == ViewMode::Text {
            let n = self.text_rows();
            if n == 0 || (forward && row >= n) {
                return false;
            }
            let search = TextSearch {
                pattern: pattern.clone(),
                forward,
                line: self.line_index(row.min(n - 1)),
                col,
                kept: self.filter.as_ref().map(|f| f.rows.clone()),
            };
            if let Some(w) = self.lines.window_mut() {
                w.search_text(search);
            }
        } else {
            let width = row_bytes(mode);
            let byte = match self.hit.filter(|h| h.mode == mode) {
                Some(h) if row == h.line && col == h.start + 1 => h.start + 1,
                Some(h) if row == h.line && col == h.start => h.start,
                _ if row == usize::MAX => self.hex_len(),
                _ => row.saturating_mul(width),
            };
            if let Some(w) = self.lines.window_mut() {
                w.search_bytes(pattern.clone(), forward, byte as u64);
            }
        }
        self.seeking = Some(mode);
        self.awaited = None;
        self.note = Some(format!("{SEARCHING} (Esc stops)"));
        true
    }

    /// Searches the document's logical lines; `line` and `col` are in them.
    fn find_rendered(
        &self,
        pattern: &Pattern,
        forward: bool,
        line: usize,
        col: usize,
    ) -> Option<Hit> {
        Self::find_in_doc(self.md.as_ref()?, pattern, forward, line, col)
    }

    /// Searches the logical lines of `md`; `line` and `col` are in them.
    fn find_in_doc(
        md: &markdown::Doc,
        pattern: &Pattern,
        forward: bool,
        line: usize,
        col: usize,
    ) -> Option<Hit> {
        let n = md.line_count();
        if n == 0 {
            return None;
        }
        let at = |i: usize, (s, e): (usize, usize)| Hit {
            mode: ViewMode::Rendered,
            line: i,
            start: s,
            end: e,
        };
        if forward {
            if line >= n {
                return None;
            }
            if let Some(r) = pattern.find_in_line(md.line(line), col) {
                return Some(at(line, r));
            }
            (line + 1..n).find_map(|i| pattern.find_in_line(md.line(i), 0).map(|r| at(i, r)))
        } else {
            let line = line.min(n - 1);
            if let Some(r) = pattern.rfind_in_line(md.line(line), col) {
                return Some(at(line, r));
            }
            (0..line).rev().find_map(|i| {
                pattern
                    .rfind_in_line(md.line(i), usize::MAX)
                    .map(|r| at(i, r))
            })
        }
    }

    /// `row` counts the rows of text mode: a search sees only what the
    /// filter kept.
    fn find_text(&self, pattern: &Pattern, forward: bool, row: usize, col: usize) -> Option<Hit> {
        let n = self.text_rows();
        if n == 0 {
            return None;
        }
        let at = |i: usize, (s, e): (usize, usize)| Hit {
            mode: ViewMode::Text,
            line: i,
            start: s,
            end: e,
        };
        if forward {
            if row >= n {
                return None;
            }
            let line = self.line_index(row);
            if let Some(r) = pattern.find_in_line(&self.lines[line], col) {
                return Some(at(line, r));
            }
            (row + 1..n).find_map(|i| {
                let line = self.line_index(i);
                pattern
                    .find_in_line(&self.lines[line], 0)
                    .map(|r| at(line, r))
            })
        } else {
            let row = row.min(n - 1);
            let line = self.line_index(row);
            if let Some(r) = pattern.rfind_in_line(&self.lines[line], col) {
                return Some(at(line, r));
            }
            (0..row).rev().find_map(|i| {
                let line = self.line_index(i);
                pattern
                    .rfind_in_line(&self.lines[line], usize::MAX)
                    .map(|r| at(line, r))
            })
        }
    }

    /// Scrolls to the match, leaving a little context above.
    fn show(&mut self, hit: Hit) {
        self.hit = Some(hit);
        let page = self.page.max(1);
        if hit.mode == ViewMode::Rendered {
            let Some(md) = &self.md else { return };
            let row = md.row_of(hit.line, hit.start);
            if row < self.top || row >= self.top + page {
                self.top = row.saturating_sub(page / 3);
            }
            self.top = self.top.min(md.row_count().saturating_sub(page));
            // A column of a table too wide for the window.
            let col = md.column_of(row, hit.line, hit.start);
            let width = self.content_width().max(10);
            if col < self.left || col >= self.left + width {
                self.left = col.saturating_sub(width / 4);
            }
            return;
        }
        let row = match hit.mode {
            ViewMode::Text => self.row_of_line(hit.line),
            _ => hit.line,
        };
        if self.mode == ViewMode::Text && self.wrap {
            if row < self.top || row >= self.top + page {
                self.top = row.saturating_sub(page / 3);
            }
            let cw = self.content_width();
            self.fill_window();
            self.sub_top = WrapRows::new(&self.lines[hit.line], cw)
                .position(|r| hit.start >= r.chars.start && hit.start < r.chars.end)
                .unwrap_or(0);
            self.left = 0;
        } else {
            if row < self.top || row >= self.top + page {
                self.top = row.saturating_sub(page / 3);
            }
            self.top = self.top.min(self.line_count().saturating_sub(page));
            if hit.mode == ViewMode::Text {
                let width = self.width.max(10);
                if hit.start < self.left || hit.end > self.left + width {
                    self.left = hit.start.saturating_sub(width / 4);
                }
            }
        }
    }
}

/// One wrapped row of a line: its characters, and the same as bytes.
#[derive(Debug, Clone, PartialEq)]
pub struct WrapRow {
    pub chars: std::ops::Range<usize>,
    pub bytes: std::ops::Range<usize>,
}

/// The rows a line wraps into at `width` columns: at the last whitespace
/// that fits, or inside a word too long for a row, skipping the spaces
/// after a break. One row at a time, so that a huge line costs only the
/// rows looked at.
pub struct WrapRows<'a> {
    text: &'a str,
    width: usize,
    rest: std::str::CharIndices<'a>,
    /// Read but not in a row yet (byte offset, character): the next row
    /// starts at the first one.
    ahead: std::collections::VecDeque<(usize, char)>,
    /// Character index of the first one in `ahead`.
    start: usize,
    done: bool,
    /// A row came out already (an empty line has one, empty, row).
    any: bool,
}

impl<'a> WrapRows<'a> {
    pub fn new(text: &'a str, width: usize) -> Self {
        WrapRows {
            text,
            width: width.max(1),
            rest: text.char_indices(),
            ahead: std::collections::VecDeque::new(),
            start: 0,
            done: false,
            any: false,
        }
    }

    /// Byte offset of `ahead[k]`, or the end of the text.
    fn byte_at(&self, k: usize) -> usize {
        self.ahead.get(k).map_or(self.text.len(), |&(b, _)| b)
    }

    fn read_one(&mut self) -> bool {
        self.rest.next().map(|c| self.ahead.push_back(c)).is_some()
    }
}

impl Iterator for WrapRows<'_> {
    type Item = WrapRow;

    fn next(&mut self) -> Option<WrapRow> {
        if self.done {
            return None;
        }
        // A row looks at up to `width + 1` characters.
        while self.ahead.len() <= self.width && self.read_one() {}
        let (start, from) = (self.start, self.byte_at(0));
        if self.ahead.len() <= self.width {
            // The rest fits on this row.
            self.done = true;
            if self.ahead.is_empty() && self.any {
                return None;
            }
            let n = self.ahead.len();
            self.ahead.clear();
            self.any = true;
            return Some(WrapRow {
                chars: start..start + n,
                bytes: from..self.text.len(),
            });
        }
        self.any = true;
        let space = self
            .ahead
            .iter()
            .enumerate()
            .rposition(|(k, &(_, c))| k > 0 && c.is_whitespace());
        let row = match space {
            Some(k) => {
                // Breaks at the space, which goes, and so do the spaces after it.
                let row = WrapRow {
                    chars: start..start + k,
                    bytes: from..self.byte_at(k),
                };
                self.ahead.drain(..=k);
                self.start += k + 1;
                while (!self.ahead.is_empty() || self.read_one()) && self.ahead[0].1 == ' ' {
                    self.ahead.pop_front();
                    self.start += 1;
                }
                row
            }
            None => {
                let w = self.width;
                let row = WrapRow {
                    chars: start..start + w,
                    bytes: from..self.byte_at(w),
                };
                self.ahead.drain(..w);
                self.start += w;
                row
            }
        };
        Some(row)
    }
}

/// The rows a line that differs wraps into at `width` cells: cut where the
/// next character would not fit, never at a space (a break there would
/// drop the spaces, and those that differ must show). A character wider
/// than the row takes one of its own; marks of no width ride along, but
/// not without end. An empty line has one, empty, row.
pub struct CellRows<'a> {
    text: &'a str,
    width: usize,
    rest: std::iter::Peekable<std::str::CharIndices<'a>>,
    /// Character index of the next one.
    at: usize,
    any: bool,
}

impl<'a> CellRows<'a> {
    pub fn new(text: &'a str, width: usize) -> Self {
        CellRows {
            text,
            width: width.max(1),
            rest: text.char_indices().peekable(),
            at: 0,
            any: false,
        }
    }
}

impl Iterator for CellRows<'_> {
    type Item = WrapRow;

    fn next(&mut self) -> Option<WrapRow> {
        let Some(&(from, _)) = self.rest.peek() else {
            // An empty line still has its row.
            let first = !std::mem::replace(&mut self.any, true);
            return first.then_some(WrapRow {
                chars: 0..0,
                bytes: 0..0,
            });
        };
        self.any = true;
        let most = self.width.saturating_mul(4).saturating_add(16);
        let (start, mut cells, mut n) = (self.at, 0, 0);
        while let Some(&(_, c)) = self.rest.peek() {
            let w = char_cells(c);
            if n > 0 && (cells + w > self.width || n >= most) {
                break;
            }
            cells += w;
            n += 1;
            self.rest.next();
        }
        self.at += n;
        let to = self.rest.peek().map_or(self.text.len(), |&(b, _)| b);
        Some(WrapRow {
            chars: start..start + n,
            bytes: from..to,
        })
    }
}

/// The character ranges of all the rows `text` wraps into (see `WrapRows`).
#[cfg(test)]
pub fn wrap_line_ranges(text: &str, width: usize) -> Vec<std::ops::Range<usize>> {
    WrapRows::new(text, width).map(|r| r.chars).collect()
}

/// Terminal cells a character takes: 2 for wide ones, 0 for combining marks.
fn char_cells(c: char) -> usize {
    let mut buf = [0; 4];
    ratatui::text::Span::raw(&*c.encode_utf8(&mut buf)).width()
}

/// The characters of `line` from column `left` on that fill `width` cells.
/// A line can be megabytes long, and only this much of it is drawn.
pub fn visible_chars(line: &str, left: usize, width: usize) -> Vec<char> {
    // Marks of no width ride along, but not without end.
    let most = width.saturating_mul(4).saturating_add(16);
    let mut cells = 0;
    let mut out = Vec::new();
    for c in line.chars().skip(left) {
        let w = char_cells(c);
        if (cells >= width && w > 0) || out.len() >= most {
            break;
        }
        cells += w;
        out.push(c);
    }
    out
}

/// The syntax color of each character in `chars` (character indexes in
/// the line), from the line's colored segments.
fn colors_in(segs: &[(Color, String)], chars: std::ops::Range<usize>) -> Vec<Color> {
    let mut out = Vec::with_capacity(chars.len());
    let mut at = 0;
    for (color, s) in segs {
        if at >= chars.end {
            break;
        }
        let n = s.chars().count();
        let (from, to) = (at.max(chars.start), (at + n).min(chars.end));
        if to > from {
            out.extend(std::iter::repeat_n(*color, to - from));
        }
        at += n;
    }
    out
}

/// The colored pieces of `chars`, the characters of line `line` from
/// column `first` on: `colors[k]` is the syntax color of the k-th one,
/// bidi marks take the error color, and `mark` (columns from `first`) is
/// the search match.
fn segments_of(
    chars: impl IntoIterator<Item = char>,
    line: usize,
    first: usize,
    colors: &[Color],
    bidi: &[(usize, usize)],
    mark: Option<(usize, usize)>,
) -> Vec<Segment> {
    let mut segments: Vec<Segment> = Vec::new();
    for (j, ch) in chars.into_iter().enumerate() {
        let color = if bidi.binary_search(&(line, first + j)).is_ok() {
            Some(crate::config::theme().error)
        } else {
            colors.get(j).copied()
        };
        let marked = mark.is_some_and(|(s, e)| j >= s && j < e);
        match segments.last_mut() {
            Some((text, c, m, _)) if *c == color && *m == marked => text.push(ch),
            _ => segments.push((ch.to_string(), color, marked, Modifier::empty())),
        }
    }
    segments
}

/// The header's lasting word on a decompression `note`: `failed` when
/// nothing came out (the raw bytes are shown), `cut` when the decoder
/// stopped on the time limit, which the cut notice already tells.
/// Why the bytes of a part of a book are not shown as a picture: what they
/// are, when their start tells.
fn not_a_picture(bytes: &[u8]) -> String {
    let start = String::from_utf8_lossy(&bytes[..bytes.len().min(512)]).to_ascii_lowercase();
    if start.contains("<svg") {
        "Not a picture Xylem reads: SVG".into()
    } else {
        "Not a picture Xylem reads".into()
    }
}

fn problem_text(note: &str, failed: bool, cut: bool) -> Option<String> {
    let truncated = note == decompress::TRUNCATED;
    let reason = if truncated {
        "truncated or corrupt"
    } else {
        note
    };
    if failed {
        Some(format!("not decompressed: {reason}"))
    } else if truncated {
        Some(reason.to_string())
    } else if cut {
        None
    } else {
        Some(format!("incomplete: {reason}"))
    }
}

/// How far `looks_binary` looks.
pub const BINARY_PROBE: usize = 8192;

/// Simple heuristic: there is a null byte near the start of the file.
pub fn looks_binary(data: &[u8]) -> bool {
    data.iter().take(BINARY_PROBE).any(|&b| b == 0)
}

/// `data` without a UTF-8 character cut at its end.
fn whole_utf8(data: &[u8]) -> &[u8] {
    let tail = data.len().saturating_sub(3);
    for i in (tail..data.len()).rev() {
        let need = match data[i] {
            0xC0..=0xDF => 2,
            0xE0..=0xEF => 3,
            0xF0..=0xF7 => 4,
            0x80..=0xBF => continue,
            _ => break,
        };
        if i + need > data.len() {
            return &data[..i];
        }
        break;
    }
    data
}

/// The memory the lines of a text may take: twice the read limit. Ordinary
/// text costs little over its size; tiny lines (`LINE_COST` each), tabs and
/// bidi marks cost many times the bytes they come from.
fn line_budget(limit: usize) -> usize {
    limit.saturating_mul(2)
}

/// What each bidi position costs in `Viewer::bidi`.
const MARK_COST: usize = size_of::<(usize, usize)>();

/// A text split by `text_lines`.
struct TextLines {
    lines: Lines,
    /// Where each bidi control was replaced: (line, character column after
    /// expanding tabs), in order.
    bidi: Vec<(usize, usize)>,
    /// The budget ran out before the end of the text.
    cut: bool,
}

/// Writes `line` at the end of the line of `lines` being written (number `i`):
/// tabs expanded, control characters as `·`, and where the bidi controls were
/// noted in `bidi`. Stops once the line and its marks cost more than `room`
/// bytes, and gives back what it did not write.
fn put_line<'a>(
    lines: &mut Lines,
    bidi: &mut Vec<(usize, usize)>,
    i: usize,
    line: &'a str,
    room: usize,
    tab: usize,
) -> &'a str {
    let marks = bidi.len();
    let mut col = 0;
    let mut chars = line.chars();
    for c in chars.by_ref() {
        if c == '\t' {
            let n = tab - col % tab;
            lines.push_spaces(n);
            col += n;
        } else {
            let hidden = crate::bidi::is_bidi(c);
            if hidden {
                bidi.push((i, col));
            }
            lines.push(if c.is_control() || hidden { '·' } else { c });
            col += 1;
        }
        if (bidi.len() - marks) * MARK_COST + lines.open_len() > room {
            break;
        }
    }
    chars.as_str()
}

/// The first `most` lines of `data` as `charset`, as the file has them:
/// split where `text_lines` splits (line i is the same line), with tabs,
/// controls, bidi controls and the `\r` of a line end kept.
pub fn raw_lines(data: &[u8], charset: Charset, most: usize) -> Vec<String> {
    let text = charset::decode(data, charset);
    let body = text.strip_suffix('\n').unwrap_or(&text);
    body.split('\n').take(most).map(str::to_owned).collect()
}

/// Splits into lines, expands tabs and replaces control characters with `·`,
/// noting where the bidi controls were. Stops once the lines would cost
/// more than `budget` bytes: a file of newlines takes `LINE_COST` times its
/// size, a line of tabs 8 times, and a few hundred bytes of a .bz2 can
/// decompress to 16 MiB of either.
fn text_lines(text: &str, budget: usize) -> TextLines {
    let squeeze = SQUEEZE.load(std::sync::atomic::Ordering::Relaxed);
    text_lines_as(text, budget, tab_width(), squeeze)
}

/// `text_lines` with the tab stop and the squeezing given. With `squeeze`,
/// a blank line after a blank line is left out, and the lines are counted
/// without it.
fn text_lines_as(text: &str, budget: usize, tab: usize, squeeze: bool) -> TextLines {
    // The final '\n' does not open a new line.
    let body = text.strip_suffix('\n').unwrap_or(text);
    // Room for all the budget allows, so that neither block grows (growing
    // would hold the old and the new one for a moment).
    let count = body.bytes().filter(|&b| b == b'\n').count() + 1;
    let mut lines = Lines::with_capacity(body.len().min(budget), count.min(budget / LINE_COST + 1));
    let mut bidi = Vec::new();
    // What the closed lines and the bidi marks cost.
    let mut used = 0;
    let mut cut = false;
    let mut parts = body.split('\n').peekable();
    let mut blank_before = false;
    while let Some(line) = parts.next() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if squeeze {
            let blank = line.trim().is_empty();
            if blank && blank_before {
                continue;
            }
            blank_before = blank;
        }
        let (i, marks) = (lines.len(), bidi.len());
        // One long line (of tabs or bidi marks) can be over the budget.
        let rest = put_line(
            &mut lines,
            &mut bidi,
            i,
            line,
            budget.saturating_sub(used),
            tab,
        );
        used += (bidi.len() - marks) * MARK_COST + LINE_COST + lines.open_len();
        lines.end_line();
        if used > budget {
            cut = !rest.is_empty() || parts.peek().is_some();
            break;
        }
    }
    lines.shrink_to_fit();
    TextLines { lines, bidi, cut }
}

/// `00000010  48 65 6C 6C 6F 0A 00 00  00 00 00 00 00 00 00 00  |Hello...........|`
fn hex_row(data: &[u8], offset: usize) -> String {
    hex_bytes(&data[offset..(offset + HEX_WIDTH).min(data.len())], offset)
}

/// A row of hex with byte `col` of it marked, in its two digits and in its
/// character at the right: the cursor of the inspector. The row is ASCII
/// (see [`hex_bytes`]): the offset in ten columns, three for each byte and
/// one more after the eighth, then ` |` and the characters.
fn hex_cursor_segments(line: &str, col: usize) -> Vec<Segment> {
    let digits = 10 + col * 3 + usize::from(col >= HEX_WIDTH / 2);
    let character = 10 + HEX_WIDTH * 3 + 3 + col;
    let plain = Modifier::empty();
    let piece = |from: usize, to: usize| line.get(from..to.min(line.len())).unwrap_or("");
    if !line.is_ascii() || line.len() <= character {
        return vec![(line.to_string(), None, false, plain)];
    }
    vec![
        (piece(0, digits).to_string(), None, false, plain),
        (piece(digits, digits + 2).to_string(), None, true, plain),
        (piece(digits + 2, character).to_string(), None, false, plain),
        (
            piece(character, character + 1).to_string(),
            None,
            true,
            plain,
        ),
        (
            piece(character + 1, line.len()).to_string(),
            None,
            false,
            plain,
        ),
    ]
}

/// The row of hex for `chunk`, the bytes at `offset` of the file.
fn hex_bytes(chunk: &[u8], offset: usize) -> String {
    let mut hex = String::with_capacity(HEX_WIDTH * 3 + 1);
    for i in 0..HEX_WIDTH {
        if i == HEX_WIDTH / 2 {
            hex.push(' ');
        }
        match chunk.get(i) {
            Some(b) => hex.push_str(&format!("{b:02X} ")),
            None => hex.push_str("   "),
        }
    }
    let ascii: String = chunk
        .iter()
        .map(|&b| {
            if b.is_ascii_graphic() || b == b' ' {
                b as char
            } else {
                '.'
            }
        })
        .collect();
    format!("{offset:08X}  {hex} |{ascii}|")
}

/// `00000000  Hello···········...` (64 bytes per row, decoded with `charset`).
fn dump_row(data: &[u8], offset: usize, charset: Charset) -> String {
    dump_bytes(
        &data[offset..(offset + DUMP_WIDTH).min(data.len())],
        offset,
        charset,
    )
}

/// The row of dump for `chunk`, the bytes at `offset` of the file.
fn dump_bytes(chunk: &[u8], offset: usize, charset: Charset) -> String {
    let decoded = charset::decode_dump(chunk, charset);
    format!("{offset:08X}  {decoded}")
}

/// A length in seconds as `m:ss`, or `h:mm:ss` from an hour on.
fn duration(seconds: f64) -> String {
    let s = if seconds.is_finite() && seconds > 0.0 {
        seconds.round() as u64
    } else {
        0
    };
    let (h, m, s) = (s / 3600, s / 60 % 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decompress::test_util::gz;
    use crate::search::SearchSpec;

    const LOAD: LoadOptions = LoadOptions {
        decompress: true,
        limits: Limits {
            output: MAX_BYTES as usize,
            dict: VIEW_DICT,
            time: VIEW_TIME,
        },
        fallback: None,
        asked: true,
        in_background: false,
        tables: true,
        strip_ansi: true,
        reader: reader::ReaderOptions::DEFAULT,
    };

    fn from_gz(name: &str, raw: Vec<u8>, load: LoadOptions) -> Viewer {
        let n = raw.len() as u64;
        Viewer::from_file(PathBuf::from(name), n, raw, load)
    }

    fn sqlite_file(dir: &Path) -> PathBuf {
        let path = dir.join("data.db");
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch("CREATE TABLE t (a); INSERT INTO t VALUES (1);")
            .unwrap();
        path
    }

    /// Autoview with the time of V: a machine busy with the other tests
    /// must not cut a small file at 100 ms.
    fn patient_autoview() -> LoadOptions {
        let autoview = LoadOptions::autoview();
        LoadOptions {
            limits: Limits {
                time: VIEW_TIME,
                ..autoview.limits
            },
            ..autoview
        }
    }

    /// Not a test: what Autoview takes on a table read by the process, with
    /// its 100 ms. `cargo test --release autoview_table_measure -- --ignored
    /// --nocapture`.
    #[test]
    #[ignore]
    fn autoview_table_measure() {
        let tmp = crate::testing::tempdir();
        let db = tmp.path().join("large.db");
        {
            let mut conn = rusqlite::Connection::open(&db).unwrap();
            conn.execute_batch("CREATE TABLE t (n INTEGER PRIMARY KEY, s TEXT);")
                .unwrap();
            let tx = conn.transaction().unwrap();
            for n in 0..1_000_000i64 {
                tx.execute(
                    "INSERT INTO t VALUES (?1, ?2)",
                    rusqlite::params![n, format!("row {n:0100}")],
                )
                .unwrap();
            }
            tx.commit().unwrap();
        }
        let parquet = tmp.path().join("large.parquet");
        table_worker::worker::tests::parquet(&parquet, 1_000_000, 100);
        let sheet = tmp.path().join("large.xlsx");
        let body: String = (1..100_000)
            .map(|i| format!(r#"<row r="{i}"><c r="A{i}"><v>{i}</v></c></row>"#))
            .collect();
        records::test_book::write(&sheet, &body);
        for round in 0..3 {
            for path in [&db, &parquet, &sheet] {
                let started = std::time::Instant::now();
                let v = Viewer::open(path.clone(), LoadOptions::autoview()).unwrap();
                let took = started.elapsed();
                eprintln!(
                    "round {round} {}: {took:.1?}, {} rows, {:?}",
                    path.extension().unwrap().to_string_lossy(),
                    v.table.as_ref().map_or(0, |t| t.rows.len()),
                    v.note
                );
            }
        }
    }

    #[test]
    fn autoview_reaches_the_parsers_in_c_only_where_their_process_is_shut_in() {
        let tmp = crate::testing::tempdir();
        let path = sqlite_file(tmp.path());
        let v = Viewer::open(path.clone(), patient_autoview()).unwrap();
        // The process of Autoview has less memory than the one of V.
        assert_eq!(
            v.table_budget().memory(),
            Some(table_worker::client::AUTOVIEW_MEMORY)
        );
        if table_worker::client::shut_in() {
            assert_eq!(v.mode, ViewMode::Table);
            assert_eq!(v.table.as_ref().unwrap().rows[0].cells[0], "1");
        } else {
            assert!(v.table.is_none());
            assert_eq!(v.mode, ViewMode::Hex);
            assert_eq!(
                v.note.as_deref(),
                Some("Parquet or SQLite: V opens the table")
            );
        }
        let v = Viewer::open(path, LoadOptions::view(1 << 20)).unwrap();
        assert_eq!(v.table_budget().memory(), None);
        assert!(v.table.is_some(), "V opens it");
        assert_eq!(v.mode, ViewMode::Table);
    }

    #[test]
    fn a_table_never_comes_from_a_local_file_with_the_path_of_a_remote_one() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("data.csv");
        std::fs::write(&path, "local,secret\n1,2\n").unwrap();
        // What the remote or the archive gave for that path.
        let data = b"remote,text\n".to_vec();
        let v = Viewer::from_file(path, data.len() as u64, data, LOAD);
        assert!(v.table.is_none());
        assert_eq!(v.mode, ViewMode::Text);
        assert_eq!(v.visible_lines(5), ["remote,text"]);
    }

    #[test]
    fn a_compressed_file_is_not_a_table() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("data.csv");
        std::fs::write(&path, gz(b"a,b\n1,2\n")).unwrap();
        let v = Viewer::open(path, LOAD).unwrap();
        assert!(v.table.is_none());
        assert_eq!(v.visible_lines(5), ["a,b", "1,2"]);
    }

    #[test]
    fn a_table_that_cannot_be_read_says_why() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("bad.xlsx");
        std::fs::write(&path, "not a spreadsheet").unwrap();
        let v = Viewer::open(path, LOAD).unwrap();
        assert!(v.table.is_none());
        assert!(v.note.as_deref().unwrap().starts_with("Table mode: "));
    }

    /// A spreadsheet with a sheet named after each string, with that string
    /// in its first cell.
    fn xlsx_file(path: &Path, sheets: &[&str]) {
        use std::io::Write;
        let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        let mut add = |name: &str, body: String| {
            zip.start_file(name, options).unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        };
        let ns = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
        let rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
        let pkg = "http://schemas.openxmlformats.org/package/2006";
        let main = "application/vnd.openxmlformats-officedocument.spreadsheetml";
        let mut types = format!(
            r#"<Types xmlns="{pkg}/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/xl/workbook.xml" ContentType="{main}.sheet.main+xml"/>"#
        );
        let (mut list, mut rels) = (String::new(), String::new());
        for (i, name) in sheets.iter().enumerate() {
            let n = i + 1;
            types += &format!(
                r#"<Override PartName="/xl/worksheets/sheet{n}.xml" ContentType="{main}.worksheet+xml"/>"#
            );
            list += &format!(r#"<sheet name="{name}" sheetId="{n}" r:id="rId{n}"/>"#);
            rels += &format!(
                r#"<Relationship Id="rId{n}" Type="{rel}/worksheet" Target="worksheets/sheet{n}.xml"/>"#
            );
        }
        add("[Content_Types].xml", types + "</Types>");
        add(
            "_rels/.rels",
            format!(
                r#"<Relationships xmlns="{pkg}/relationships"><Relationship Id="rId1" Type="{rel}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#
            ),
        );
        add(
            "xl/workbook.xml",
            format!(r#"<workbook xmlns="{ns}" xmlns:r="{rel}"><sheets>{list}</sheets></workbook>"#),
        );
        add(
            "xl/_rels/workbook.xml.rels",
            format!(r#"<Relationships xmlns="{pkg}/relationships">{rels}</Relationships>"#),
        );
        for (i, name) in sheets.iter().enumerate() {
            add(
                &format!("xl/worksheets/sheet{}.xml", i + 1),
                format!(
                    r#"<worksheet xmlns="{ns}"><sheetData><row r="1"><c r="A1" t="inlineStr"><is><t>{name}</t></is></c></row></sheetData></worksheet>"#
                ),
            );
        }
        zip.finish().unwrap();
    }

    #[test]
    fn brackets_switch_the_sheets_of_a_spreadsheet() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("book.xlsx");
        xlsx_file(&path, &["one", "two", "three"]);
        let mut v = Viewer::open(path, LOAD).unwrap();
        let state = |v: &Viewer| {
            let t = v.table.as_ref().unwrap();
            (t.current_sheet, t.active_cell().unwrap().to_string())
        };
        assert_eq!(state(&v), (0, "one".to_string()));
        press(&mut v, KeyCode::Char(']'));
        assert_eq!(state(&v), (1, "two".to_string()));
        press(&mut v, KeyCode::Char('['));
        press(&mut v, KeyCode::Char('['));
        assert_eq!(state(&v), (2, "three".to_string()), "wraps around");
        press(&mut v, KeyCode::Char(']'));
        assert_eq!(state(&v), (0, "one".to_string()));
    }

    #[test]
    fn tab_lists_the_sheets_and_typing_narrows_them() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("book.xlsx");
        xlsx_file(&path, &["one", "two", "three"]);
        let mut v = Viewer::open(path, LOAD).unwrap();
        let current = |v: &Viewer| v.table.as_ref().unwrap().current_sheet;

        assert_eq!(v.table.as_ref().unwrap().view_mark(0), "", "only databases");
        press(&mut v, KeyCode::Tab);
        assert_eq!(v.sheet_list.as_ref().unwrap().shown, [0, 1, 2]);
        press(&mut v, KeyCode::Char('T'));
        assert_eq!(v.sheet_list.as_ref().unwrap().shown, [1, 2], "any case");
        press(&mut v, KeyCode::Down);
        press(&mut v, KeyCode::Enter);
        assert!(v.sheet_list.is_none());
        assert_eq!(current(&v), 2);
        assert_eq!(v.table.as_ref().unwrap().active_cell(), Some("three"));

        // It opens on the sheet in use, and Esc leaves it there.
        press(&mut v, KeyCode::Tab);
        assert_eq!(v.sheet_list.as_ref().unwrap().cursor, 2);
        press(&mut v, KeyCode::Up);
        press(&mut v, KeyCode::Esc);
        assert!(v.sheet_list.is_none());
        assert_eq!(current(&v), 2);

        // With nothing left, Enter has nothing to open, and Backspace brings them back.
        press(&mut v, KeyCode::Tab);
        press(&mut v, KeyCode::Char('z'));
        assert!(v.sheet_list.as_ref().unwrap().shown.is_empty());
        press(&mut v, KeyCode::Enter);
        assert!(v.sheet_list.is_some());
        assert_eq!(current(&v), 2);
        press(&mut v, KeyCode::Backspace);
        assert_eq!(v.sheet_list.as_ref().unwrap().shown.len(), 3);
        press(&mut v, KeyCode::Esc);

        // The sheet already open keeps its filter.
        let t = v.table.as_mut().unwrap();
        t.apply_filter(Some("A = 'three'")).unwrap();
        press(&mut v, KeyCode::Tab);
        press(&mut v, KeyCode::Enter);
        assert!(v.table.as_ref().unwrap().active_filter.is_some());
    }

    fn shop_db(dir: &Path) -> PathBuf {
        let path = dir.join("shop.db");
        rusqlite::Connection::open(&path)
            .unwrap()
            .execute_batch(
                "CREATE TABLE people (id, name);
                 INSERT INTO people VALUES (1, 'ana'), (2, 'bob');
                 CREATE TABLE orders (who, item);
                 INSERT INTO orders VALUES (1, 'pen'), (1, 'ink'), (2, 'cup');",
            )
            .unwrap();
        path
    }

    #[test]
    fn a_whole_query_joins_tables_and_empty_goes_back() {
        let tmp = crate::testing::tempdir();
        let mut v = Viewer::open(shop_db(tmp.path()), LOAD).unwrap();
        let shown = |v: &Viewer| {
            let t = v.table.as_ref().unwrap();
            (t.query.clone(), t.headers.clone(), t.visible_row_count())
        };
        // orders comes before people, and stays the sheet in use.
        assert_eq!(v.table.as_ref().unwrap().current_sheet, 0);

        let join = "select name, item from people join orders on who = id order by item";
        v.sql_prompt(join);
        assert_eq!(
            shown(&v),
            (
                Some(join.to_string()),
                vec!["name".into(), "item".into()],
                3
            )
        );
        assert_eq!(v.note.as_deref(), Some("Query gave 3 rows"));
        assert_eq!(v.table.as_ref().unwrap().current_sheet, 0);

        // A mistake leaves what was on screen.
        v.sql_prompt("SELECT nothing FROM nowhere");
        assert!(
            v.note.as_deref().unwrap().starts_with("SQL error"),
            "{:?}",
            v.note
        );
        assert_eq!(shown(&v).2, 3);
        for write in [
            "DELETE FROM people",
            "update people set name = 'x'",
            "WITH c AS (SELECT 1) DELETE FROM people",
        ] {
            v.sql_prompt(write);
            assert_eq!(v.note.as_deref(), Some(records::READS_ONLY), "{write}");
            assert_eq!(shown(&v).2, 3, "{write}");
        }

        // A condition filters the query's rows; empty clears it, and then the query.
        v.sql_prompt("name = 'ana'");
        assert_eq!(shown(&v).2, 2);
        assert!(shown(&v).0.is_some());
        v.sql_prompt("");
        assert_eq!(shown(&v).2, 3);
        assert!(shown(&v).0.is_some());
        v.sql_prompt("");
        assert_eq!(shown(&v).0, None);
        assert_eq!(shown(&v).1, ["who", "item"]);

        // The list and [ ] leave a query too, even for the table in use.
        v.sql_prompt(join);
        press(&mut v, KeyCode::Tab);
        press(&mut v, KeyCode::Enter);
        assert_eq!(shown(&v).0, None);
        assert_eq!(shown(&v).1, ["who", "item"]);
    }

    #[test]
    fn views_come_after_the_tables_and_say_so() {
        let tmp = crate::testing::tempdir();
        let path = shop_db(tmp.path());
        rusqlite::Connection::open(&path)
            .unwrap()
            .execute_batch(
                "CREATE VIEW a_view AS SELECT name, item FROM people JOIN orders ON who = id;",
            )
            .unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        let t = v.table.as_ref().unwrap();
        assert_eq!(t.sheets, ["orders", "people", "a_view"]);
        assert_eq!(t.headers, ["who", "item"], "a table opens first");
        assert_eq!(t.view_mark(1), "");
        assert_eq!(t.view_mark(2), " (view)");

        press(&mut v, KeyCode::Tab);
        for c in "view".chars() {
            press(&mut v, KeyCode::Char(c));
        }
        press(&mut v, KeyCode::Enter);
        let t = v.table.as_ref().unwrap();
        assert_eq!(t.current_sheet, 2);
        assert_eq!(t.headers, ["name", "item"]);
        assert_eq!(t.visible_row_count(), 3);
        assert_eq!(t.view_mark(t.current_sheet), " (view)");
    }

    #[test]
    fn a_whole_query_is_only_for_databases_and_a_column_can_be_called_select() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("a.csv");
        std::fs::write(&path, "select,with\n1,2\n3,4\n").unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.sql_prompt("SELECT * FROM a");
        assert!(v.note.as_deref().unwrap().contains("SQLite"));
        assert_eq!(v.table.as_ref().unwrap().visible_row_count(), 2);
        v.sql_prompt("select = 3");
        assert_eq!(v.note.as_deref(), Some("Filter matched 1 rows"));
        v.sql_prompt("update != 3");
        assert!(
            v.note.as_deref().unwrap().starts_with("Filter matched"),
            "a column"
        );
    }

    #[test]
    fn tab_says_when_there_is_nothing_to_list() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("one.csv");
        std::fs::write(&path, "id\n1\n").unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        press(&mut v, KeyCode::Tab);
        assert!(v.sheet_list.is_none());
        assert_eq!(
            v.note.as_deref(),
            Some("This file has only one sheet or table")
        );
    }

    #[test]
    fn brackets_switch_the_tables_of_a_database() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("data.db");
        let conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch(
            "CREATE TABLE a (x); INSERT INTO a VALUES ('in a');
             CREATE TABLE b (x); INSERT INTO b VALUES ('in b');",
        )
        .unwrap();
        drop(conn);
        let mut v = Viewer::open(path, LOAD).unwrap();
        let cell = |v: &Viewer| v.table.as_ref().unwrap().active_cell().unwrap().to_string();
        assert_eq!(cell(&v), "in a");
        press(&mut v, KeyCode::Char(']'));
        assert_eq!(cell(&v), "in b");
        assert_eq!(v.table.as_ref().unwrap().current_sheet, 1);
    }

    #[test]
    fn a_sheet_that_cannot_be_read_keeps_the_one_on_screen() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("book.xlsx");
        xlsx_file(&path, &["one", "two"]);
        let mut v = Viewer::open(path.clone(), LOAD).unwrap();
        std::fs::write(&path, "gone").unwrap();
        press(&mut v, KeyCode::Char(']'));
        let t = v.table.as_ref().unwrap();
        assert_eq!(t.current_sheet, 0);
        assert_eq!(t.active_cell(), Some("one"));
        assert!(v.note.as_deref().unwrap().starts_with("Table mode: "));
    }

    fn numbers_table(rows: usize) -> Viewer {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("n.csv");
        let body: String = (1..=rows).map(|i| format!("{i},{}\n", i % 2)).collect();
        std::fs::write(&path, format!("n,odd\n{body}")).unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        assert_eq!(v.mode, ViewMode::Table);
        v.page = 10;
        v
    }

    #[test]
    fn ctrl_end_and_ctrl_home_go_to_the_last_and_first_rows() {
        let mut v = numbers_table(100);
        let ctrl = |v: &mut Viewer, code| v.handle_key(KeyEvent::new(code, KeyModifiers::CONTROL));
        press(&mut v, KeyCode::Right);
        ctrl(&mut v, KeyCode::End);
        let t = v.table.as_ref().unwrap();
        assert_eq!(t.cursor_file_row(), 100);
        assert_eq!(t.cursor_col, 1, "in the same column");
        assert_eq!(
            t.scroll_row, 92,
            "the last rows show, under the column names"
        );
        ctrl(&mut v, KeyCode::Home);
        let t = v.table.as_ref().unwrap();
        assert_eq!((t.cursor_file_row(), t.cursor_col, t.scroll_row), (1, 1, 0));
        // Plain Home and End stay the columns'.
        press(&mut v, KeyCode::Home);
        assert_eq!(v.table.as_ref().unwrap().cursor_col, 0);
        assert_eq!(v.table.as_ref().unwrap().cursor_file_row(), 1);

        // Under a filter, the ends of the rows it kept.
        v.table
            .as_mut()
            .unwrap()
            .apply_filter(Some("odd = 0"))
            .unwrap();
        ctrl(&mut v, KeyCode::End);
        assert_eq!(v.table.as_ref().unwrap().cursor_file_row(), 100);
        ctrl(&mut v, KeyCode::Home);
        assert_eq!(v.table.as_ref().unwrap().cursor_file_row(), 2);
        v.table
            .as_mut()
            .unwrap()
            .apply_filter(Some("odd = 7"))
            .unwrap();
        ctrl(&mut v, KeyCode::End);
        assert_eq!(v.table.as_ref().unwrap().cursor_row, 0, "nothing kept");
    }

    #[test]
    fn ctrl_end_reaches_the_last_record_of_a_database_table_and_query() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("data.db");
        let rows: String = (1..=50)
            .map(|i| format!("INSERT INTO t VALUES ({i}, 'n{i}');"))
            .collect();
        rusqlite::Connection::open(&path)
            .unwrap()
            .execute_batch(&format!("CREATE TABLE t (id INTEGER, name TEXT); {rows}"))
            .unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.page = 10;
        let ctrl = |v: &mut Viewer, code| v.handle_key(KeyEvent::new(code, KeyModifiers::CONTROL));
        let cell = |v: &Viewer| v.table.as_ref().unwrap().active_cell().unwrap().to_string();
        ctrl(&mut v, KeyCode::End);
        assert_eq!(cell(&v), "50");
        ctrl(&mut v, KeyCode::Home);
        assert_eq!(cell(&v), "1");

        v.sql_prompt("SELECT name FROM t WHERE id % 7 = 0 ORDER BY id DESC");
        assert!(v.table.as_ref().unwrap().query.is_some());
        ctrl(&mut v, KeyCode::End);
        assert_eq!(cell(&v), "n7", "the last row of the query");
        press(&mut v, KeyCode::Char('i'));
        let view = v.structure_view.as_ref().unwrap();
        assert_eq!(view.structure.columns, [["name", "TEXT"]]);
    }

    #[test]
    fn h_goes_through_text_hex_and_dump() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("a.txt");
        std::fs::write(&path, "one\ntwo\n").unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.page = 10;
        let mut modes = vec![v.mode];
        for _ in 0..4 {
            press(&mut v, KeyCode::Char('h'));
            modes.push(v.mode);
        }
        use ViewMode::{Dump, Hex, Text};
        assert_eq!(modes, [Text, Hex, Dump, Text, Hex]);
        // D is still the short way to the dump, and out of it.
        press(&mut v, KeyCode::Char('d'));
        assert_eq!(v.mode, Dump);
        press(&mut v, KeyCode::Char('d'));
        assert_eq!(v.mode, Text);
        // From the bytes, T goes to the text of a file with no other view.
        press(&mut v, KeyCode::Char('h'));
        press(&mut v, KeyCode::Char('t'));
        assert_eq!(v.mode, Text);
        // A file with no text goes round its three views of the bytes.
        let path = tmp.path().join("a.bin");
        std::fs::write(&path, [0u8, 159, 146, 150, 0, 1, 2, 255].repeat(64)).unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.page = 10;
        assert_eq!(v.mode, Hex);
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(v.mode, Dump);
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(v.mode, ViewMode::Strings);
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(v.mode, Hex);
    }

    #[test]
    fn the_menu_offers_the_other_views_of_the_file() {
        // Each view as the menu line writes it: in lower case when no key
        // goes straight to it from here.
        fn offered(v: &Viewer) -> String {
            let words: Vec<String> = v
                .other_views()
                .iter()
                .map(|o| match o.key {
                    Some(_) => o.word.to_string(),
                    None => o.word.to_lowercase(),
                })
                .collect();
            words.join(" ")
        }
        let tmp = crate::testing::tempdir();
        let open = |name: &str, data: &[u8]| {
            let path = tmp.path().join(name);
            std::fs::write(&path, data).unwrap();
            let mut v = Viewer::open(path, LOAD).unwrap();
            v.page = 10;
            v
        };
        // A tree: T is tree and text, H the hex, then the dump, then the tree.
        let mut v = open("a.json", br#"{"a": 1}"#);
        assert_eq!(
            (v.mode, offered(&v).as_str()),
            (ViewMode::Tree, "Hex Dump Text")
        );
        press(&mut v, KeyCode::Char('t'));
        assert_eq!(
            (v.mode, offered(&v).as_str()),
            (ViewMode::Text, "Tree Hex Dump")
        );
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(
            (v.mode, offered(&v).as_str()),
            (ViewMode::Hex, "Tree Dump text")
        );
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(
            (v.mode, offered(&v).as_str()),
            (ViewMode::Dump, "Tree hex text")
        );
        // Every word with a key goes where it says.
        for (mode, key) in [
            (ViewMode::Tree, 't'),
            (ViewMode::Hex, 'h'),
            (ViewMode::Dump, 'd'),
            (ViewMode::Tree, 't'),
            (ViewMode::Text, 't'),
            (ViewMode::Dump, 'd'),
        ] {
            press(&mut v, KeyCode::Char(key));
            assert_eq!(v.mode, mode, "after {key}");
        }
        // A text with no other view, and a file with no text to read.
        let mut v = open("a.txt", b"one\ntwo\n");
        assert_eq!(offered(&v), "Hex Dump");
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(offered(&v), "Dump Text");
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(offered(&v), "hex Text");
        let mut v = open("a.md", b"# Title\n\ntext\n");
        assert_eq!(
            (v.mode, offered(&v).as_str()),
            (ViewMode::Rendered, "Hex Dump Text")
        );
        press(&mut v, KeyCode::Char('d'));
        assert_eq!(offered(&v), "formaTted hex text");
        press(&mut v, KeyCode::Char('t'));
        assert_eq!(v.mode, ViewMode::Rendered);
    }

    #[test]
    fn c_copies_the_value_of_a_tree_node() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("a.json");
        std::fs::write(
            &path,
            r#"{"name": "Ana", "list": [1, 2], "bad": "rm -rf\n\u202e"}"#,
        )
        .unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.page = 10;
        assert_eq!(v.mode, ViewMode::Tree);
        press(&mut v, KeyCode::Down);
        assert_eq!(press(&mut v, KeyCode::Char('c')), Action::None);
        assert_eq!(v.note.as_deref(), Some("Copied the value of the node"));
        assert_eq!(crate::clipboard::copied().as_deref(), Some("Ana"));
        press(&mut v, KeyCode::Down);
        press(&mut v, KeyCode::Char('C'));
        assert_eq!(v.note.as_deref(), Some("Copied the node as JSON"));
        assert_eq!(
            crate::clipboard::copied().as_deref(),
            Some("[\n  1,\n  2\n]")
        );
        press(&mut v, KeyCode::End);
        press(&mut v, KeyCode::Char('c'));
        assert_eq!(
            crate::clipboard::copied().as_deref(),
            Some("\"rm -rf\\n\\u202e\""),
            "no line end, no direction mark: nothing runs when pasted in a terminal"
        );
        // `k` still copies the path, and `y` the path of the file.
        press(&mut v, KeyCode::Char('k'));
        assert_eq!(crate::clipboard::copied().as_deref(), Some(".bad"));
        assert_eq!(press(&mut v, KeyCode::Char('y')), Action::CopyPath);
    }

    #[test]
    fn c_copies_a_long_text_whole() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("a.json");
        let long = "ab".repeat(tree::MAX_VALUE);
        std::fs::write(
            &path,
            format!(r#"{{"token": "{long}", "in": {{"bad": "{long}\n\u202e"}}}}"#),
        )
        .unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.page = 10;
        // The tree has the start of it, the clipboard gets all of it.
        press(&mut v, KeyCode::Down);
        press(&mut v, KeyCode::Char('c'));
        assert_eq!(v.note.as_deref(), Some("Copied the value of the node"));
        assert_eq!(crate::clipboard::copied().as_deref(), Some(long.as_str()));
        // A long text is escaped as a short one is.
        press(&mut v, KeyCode::End);
        press(&mut v, KeyCode::Char('c'));
        assert_eq!(v.note.as_deref(), Some("Copied the value of the node"));
        assert_eq!(
            crate::clipboard::copied(),
            Some(format!("\"{long}\\n\\u202e\""))
        );
        // Inside an object the texts stay cut, and the note says so.
        press(&mut v, KeyCode::Up);
        press(&mut v, KeyCode::Char('c'));
        assert_eq!(
            v.note.as_deref(),
            Some("Copied the node as JSON, its texts cut at 4096 characters")
        );
    }

    #[test]
    fn enter_shows_the_record_and_c_and_y_copy_it_clean() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("people.csv");
        std::fs::write(
            &path,
            "code,name,note\n7,Ana,\"two\nlines\x1b[2J\u{202E}\"\n8,Rui,ok\n9,Eva,\n",
        )
        .unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.page = 10;
        assert_eq!(press(&mut v, KeyCode::Enter), Action::None, "not closed");
        assert!(v.record_view.is_some());

        press(&mut v, KeyCode::Char('c'));
        assert_eq!(v.note.as_deref(), Some("Copied record 1"));
        assert_eq!(
            crate::clipboard::copied().as_deref(),
            Some("code : 7\nname : Ana\nnote : two·lines·[2J·\n"),
            "no escape, no line break: nothing runs when pasted in a terminal"
        );

        // The arrows go through the fields, ← → through the records.
        press(&mut v, KeyCode::Down);
        press(&mut v, KeyCode::Right);
        assert_eq!(
            v.table.as_ref().unwrap().cursor_file_row(),
            2,
            "the grid follows"
        );
        press(&mut v, KeyCode::Char('y'));
        assert_eq!(v.note.as_deref(), Some("Copied name of record 2"));
        assert_eq!(crate::clipboard::copied().as_deref(), Some("Rui"));
        press(&mut v, KeyCode::Char('C'));
        assert_eq!(v.note.as_deref(), Some("Copied record 2, numbered"));
        assert_eq!(
            crate::clipboard::copied().as_deref(),
            Some("1  code : 8\n2  name : Rui\n3  note : ok\n"),
            "the numbers of the structure (i)"
        );
        press(&mut v, KeyCode::End);
        press(&mut v, KeyCode::Right);
        press(&mut v, KeyCode::Char('c'));
        assert_eq!(
            crate::clipboard::copied().as_deref(),
            Some("code : 9\nname : Eva\nnote :\n"),
            "an empty value leaves no space at the end"
        );
        press(&mut v, KeyCode::Right);
        assert_eq!(
            v.table.as_ref().unwrap().cursor_file_row(),
            3,
            "the last one"
        );

        assert_eq!(
            press(&mut v, KeyCode::Esc),
            Action::None,
            "Esc closes it only"
        );
        assert!(v.record_view.is_none());
        assert_eq!(v.table.as_ref().unwrap().cursor_file_row(), 3);
        // Outside the table, Enter still closes the viewer.
        press(&mut v, KeyCode::Char('t'));
        assert_eq!(press(&mut v, KeyCode::Enter), Action::Close);
    }

    #[test]
    fn a_table_filtered_to_nothing_has_no_record_to_show() {
        let mut v = numbers_table(5);
        v.table
            .as_mut()
            .unwrap()
            .apply_filter(Some("n > 99"))
            .unwrap();
        press(&mut v, KeyCode::Enter);
        assert!(v.record_view.is_none());
        assert_eq!(v.note.as_deref(), Some("No record here"));
    }

    #[test]
    fn alt_home_and_end_in_a_table_still_go_to_the_tagged_files() {
        let mut v = numbers_table(5);
        let alt = |v: &mut Viewer, code| v.handle_key(KeyEvent::new(code, KeyModifiers::ALT));
        assert_eq!(alt(&mut v, KeyCode::Home), Action::First);
        assert_eq!(alt(&mut v, KeyCode::End), Action::Last);
    }

    #[test]
    fn i_shows_the_structure_and_takes_the_keys_until_closed() {
        let mut v = numbers_table(30);
        press(&mut v, KeyCode::Char('i'));
        let view = v.structure_view.as_ref().expect("open");
        assert_eq!(view.structure.columns[0], ["n", "integer", "2"]);
        // The keys scroll it, not the grid.
        press(&mut v, KeyCode::Down);
        press(&mut v, KeyCode::End);
        assert_eq!(v.structure_view.as_ref().unwrap().scroll, 1);
        assert_eq!(v.table.as_ref().unwrap().cursor_file_row(), 1);
        assert_eq!(
            press(&mut v, KeyCode::Esc),
            Action::None,
            "Esc closes it only"
        );
        assert!(v.structure_view.is_none());
        press(&mut v, KeyCode::Char('I'));
        press(&mut v, KeyCode::Char('i'));
        assert!(v.structure_view.is_none(), "i closes it too");
        // c copies it as the screen shows it.
        press(&mut v, KeyCode::Char('i'));
        press(&mut v, KeyCode::Char('c'));
        assert_eq!(v.note.as_deref(), Some("Copied the structure"));
        assert_eq!(
            crate::clipboard::copied().as_deref(),
            Some(
                "No types declared here: what the 30 rows read have\n\n\
                 #  Column  Values seen  Widest\n\
                 1  n       integer           2\n\
                 2  odd     integer           1\n"
            )
        );
        assert!(v.structure_view.is_some(), "c leaves it open");
        press(&mut v, KeyCode::Esc);
        // Only in the table.
        press(&mut v, KeyCode::Char('t'));
        press(&mut v, KeyCode::Char('i'));
        assert!(v.structure_view.is_none());
    }

    #[test]
    fn the_structure_is_copied_clean_and_whole() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("hostile.csv");
        let long = "x".repeat(60);
        std::fs::write(&path, format!("a\x1b[2J{}b,{long}\n1,2\n", "\u{202E}")).unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.page = 10;
        press(&mut v, KeyCode::Char('i'));
        press(&mut v, KeyCode::Char('c'));
        let copied = crate::clipboard::copied().expect("copied");
        assert!(
            !copied.chars().any(|c| c == '\x1b' || c == '\u{202E}'),
            "nothing runs when pasted in a terminal: {copied:?}"
        );
        assert!(copied.contains("a·[2J·b"), "{copied:?}");
        assert!(
            copied.contains(&long),
            "not cut as on the screen: {copied:?}"
        );
    }

    #[test]
    fn a_cut_table_is_told_in_the_note() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("big.csv");
        let mut body = String::from("n,w\n");
        for i in 0..tabular_loader::MAX_TABLE_ROWS + 1 {
            body.push_str(&format!("{i},x\n"));
        }
        std::fs::write(&path, body).unwrap();
        let v = Viewer::open(path, LOAD).unwrap();
        assert_eq!(v.note.as_deref(), Some("showing first 50,000 rows"));
    }

    #[test]
    fn a_cut_sheet_says_to_open_it_in_a_spreadsheet_program() {
        use std::io::Write;
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("big.xlsx");
        // A real .xlsx of one more row than the grid keeps.
        let ns = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
        let rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
        let pkg = "http://schemas.openxmlformats.org/package/2006";
        let main = "application/vnd.openxmlformats-officedocument.spreadsheetml";
        let mut rows = String::new();
        for r in 1..=tabular_loader::MAX_TABLE_ROWS + 2 {
            rows += &format!(r#"<row r="{r}"><c r="A{r}"><v>{r}</v></c></row>"#);
        }
        let parts = [
            (
                "[Content_Types].xml",
                format!(
                    r#"<Types xmlns="{pkg}/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Override PartName="/xl/workbook.xml" ContentType="{main}.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="{main}.worksheet+xml"/></Types>"#
                ),
            ),
            (
                "_rels/.rels",
                format!(
                    r#"<Relationships xmlns="{pkg}/relationships"><Relationship Id="rId1" Type="{rel}/officeDocument" Target="xl/workbook.xml"/></Relationships>"#
                ),
            ),
            (
                "xl/workbook.xml",
                format!(
                    r#"<workbook xmlns="{ns}" xmlns:r="{rel}"><sheets><sheet name="Data" sheetId="1" r:id="rId1"/></sheets></workbook>"#
                ),
            ),
            (
                "xl/_rels/workbook.xml.rels",
                format!(
                    r#"<Relationships xmlns="{pkg}/relationships"><Relationship Id="rId1" Type="{rel}/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#
                ),
            ),
            (
                "xl/worksheets/sheet1.xml",
                format!(r#"<worksheet xmlns="{ns}"><sheetData>{rows}</sheetData></worksheet>"#),
            ),
        ];
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        for (name, body) in parts {
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(body.as_bytes()).unwrap();
        }
        zip.finish().unwrap();

        let v = Viewer::open(path, LOAD).unwrap();
        let grid = v.table.as_ref().expect("opens as a table");
        assert_eq!(grid.rows.len(), tabular_loader::MAX_TABLE_ROWS);
        let note = v.note.as_deref().unwrap();
        assert!(note.contains("more than 50,000 rows"), "{note}");
        assert!(
            note.contains("Excel or another spreadsheet program"),
            "{note}"
        );
    }

    #[test]
    fn autoview_does_not_read_a_spreadsheet_over_its_limit() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("big.xlsx");
        {
            use std::io::Write;
            let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
            zip.start_file("xl/big.xml", zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(&vec![b' '; 2 << 20]).unwrap();
            zip.finish().unwrap();
        }
        let v = Viewer::open(path, LoadOptions::autoview()).unwrap();
        assert!(v.table.is_none());
        assert!(
            v.note
                .as_deref()
                .unwrap()
                .contains("over the limit of 1 MiB")
        );
    }

    #[test]
    fn autoview_still_shows_tables_read_in_rust() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("data.csv");
        std::fs::write(&path, "a,b\n1,2\n").unwrap();
        let v = Viewer::open(path, LoadOptions::autoview()).unwrap();
        assert!(v.table.is_some());
    }

    #[test]
    fn gz_shows_text() {
        let raw = gz(b"one\ntwo\n");
        let n = raw.len() as u64;
        let v = Viewer::from_file(PathBuf::from("app.log.gz"), n, raw, LOAD);
        assert_eq!(v.visible_lines(2), ["one", "two"]);
        assert_eq!(v.compression, Some((Compression::Gzip, n)));
        assert!(!v.truncated());
    }

    #[test]
    fn cut_counts_the_decompressed_side() {
        let text = "0123456789abcdef\n".repeat(4 << 16);
        let raw = gz(text.as_bytes());
        let n = raw.len() as u64;
        assert!(n < 1 << 20);
        let v = Viewer::from_file(
            PathBuf::from("big.txt.gz"),
            n,
            raw,
            LoadOptions::view(1 << 20),
        );
        assert!(v.truncated());
        assert!(n < v.data.len() as u64);
    }

    #[test]
    fn truncated_tar_gz_keeps_the_truncated_note() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("a.tar.gz");
        crate::archive::tests::make_tar(&path, true);
        let mut raw = std::fs::read(&path).unwrap();
        raw.truncate(raw.len() / 2);
        let v = Viewer::from_file(path, raw.len() as u64, raw, LOAD);
        assert_eq!(v.note.as_deref(), Some(crate::decompress::TRUNCATED));
    }

    #[test]
    fn input_cut_by_the_read_limit_is_not_corrupt() {
        let mut x: u32 = 12345;
        let noise: Vec<u8> = (0..2 << 20)
            .map(|_| {
                x = x.wrapping_mul(1664525).wrapping_add(1013904223);
                (x >> 24) as u8
            })
            .collect();
        let mut raw = gz(&noise);
        let size = raw.len() as u64;
        raw.truncate(1 << 20);
        let v = Viewer::from_file(
            PathBuf::from("n.bin.gz"),
            size,
            raw,
            LoadOptions::view(1 << 20),
        );
        assert!(v.truncated());
        assert_eq!(v.note, None);
    }

    #[test]
    fn empty_gz_is_an_empty_text() {
        let v = from_gz("e.txt.gz", gz(b""), LOAD);
        assert_eq!(v.mode, ViewMode::Text);
        assert!(v.compression.is_some());
        assert_eq!(v.note, None);
    }

    #[test]
    fn plain_text_named_gz_stays_text() {
        let v = from_gz("notes.txt.gz", b"just text".to_vec(), LOAD);
        assert_eq!(v.compression, None);
        assert_eq!(v.visible_lines(1), ["just text"]);
    }

    #[test]
    fn signature_only_shows_raw_hex() {
        let v = from_gz("a.gz", b"\x1F\x8B".to_vec(), LOAD);
        assert_eq!(v.mode, ViewMode::Hex);
        assert_eq!(v.note.as_deref(), Some(crate::decompress::TRUNCATED));
    }

    #[test]
    fn header_problem_by_case() {
        let mem = decompress::memory_note(VIEW_DICT);
        let truncated = decompress::TRUNCATED;
        assert_eq!(
            problem_text(truncated, false, false).as_deref(),
            Some("truncated or corrupt")
        );
        assert_eq!(
            problem_text(truncated, true, false).as_deref(),
            Some("not decompressed: truncated or corrupt")
        );
        assert_eq!(
            problem_text(&mem, false, false),
            Some(format!("incomplete: {mem}"))
        );
        // A time cut is already in the cut notice.
        assert_eq!(
            problem_text("decompression stopped after 3 s", false, true),
            None
        );
    }

    /// "(V to view)" only when V's own 64 MiB limit is enough.
    #[test]
    fn autoview_suggests_v_only_when_v_can_do_it() {
        let note = |raw: &[u8]| from_gz("a.zst", raw.to_vec(), LoadOptions::autoview()).note;
        let refused = decompress::memory_note(AUTOVIEW_DICT);
        // zstd frame headers asking for a 32 MiB and a 128 MiB window.
        let v_can = [0x28, 0xB5, 0x2F, 0xFD, 0x00, 0x78];
        let v_cannot = [0x28, 0xB5, 0x2F, 0xFD, 0x00, 0x88];
        assert_eq!(note(&v_can), Some(format!("{refused} (V to view)")));
        assert_eq!(note(&v_cannot), Some(refused.clone()));
        // xz does not say how much it needs: V may work, so it is suggested.
        let xz = crate::decompress::test_util::xz_header_with_dict_props(40);
        assert_eq!(note(&xz), Some(format!("{refused} (V to view)")));
    }

    #[test]
    fn decompressed_source_gets_its_colors() {
        let v = from_gz("x.rs.gz", gz(b"fn main() {}\n"), LOAD);
        assert_eq!(v.language(), Some("Rust"));
    }

    #[test]
    fn tar_gz_says_alt_f5() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("a.tar.gz");
        crate::archive::tests::make_tar(&path, true);
        let raw = std::fs::read(&path).unwrap();
        let v = Viewer::from_file(path, raw.len() as u64, raw, LOAD);
        assert_eq!(
            v.note.as_deref(),
            Some("TAR archive: Alt+F5 opens it as a folder")
        );
    }

    #[test]
    fn decompress_off_shows_hex() {
        let load = LoadOptions {
            decompress: false,
            ..LOAD
        };
        let v = from_gz("a.txt.gz", gz(b"one\n"), load);
        assert_eq!(v.mode, ViewMode::Hex);
        assert_eq!(v.compression, None);
    }

    #[cfg(unix)]
    #[test]
    fn a_fifo_in_place_of_the_file_is_refused_without_waiting() {
        let tmp = crate::testing::tempdir();
        let fifo = tmp.path().join("app.log");
        nix::unistd::mkfifo(&fifo, nix::sys::stat::Mode::S_IRWXU).unwrap();
        assert!(open_regular(&fifo).is_err());
        assert_eq!(read_tail(&fifo, 10), None);
        let file = tmp.path().join("a.txt");
        std::fs::write(&file, "0123456789").unwrap();
        assert_eq!(read_tail(&file, 10).as_deref(), Some(&b"0123456789"[..]));
    }

    #[test]
    fn reload_keeps_the_load_options() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("a.txt.gz");
        std::fs::write(&path, gz(b"one\n")).unwrap();
        let load = LoadOptions::view(1 << 20);
        let mut v = Viewer::open(path, load).unwrap();
        v.reload().unwrap();
        assert_eq!(v.load, load);
        assert_eq!(v.visible_lines(1), ["one"]);
    }

    fn viewer(data: &[u8]) -> Viewer {
        Viewer::from_bytes(PathBuf::from("t"), data.len() as u64, data.to_vec())
    }

    fn press(v: &mut Viewer, code: KeyCode) -> Action {
        v.handle_key(KeyEvent::new(code, KeyModifiers::NONE))
    }

    #[test]
    fn detects_mode() {
        assert_eq!(viewer(b"hello\n").mode, ViewMode::Text);
        assert_eq!(viewer(b"\x7fELF\0\0").mode, ViewMode::Hex);
    }

    #[test]
    fn bidi_controls_show_as_marked_dots() {
        let mut v = Viewer::from_bytes(
            PathBuf::from("x.txt"),
            0,
            b"a\xE2\x80\xAEb\xE2\x80\xACc\n\t\xE2\x81\xA6x".to_vec(),
        );
        assert_eq!(v.visible_lines(2), ["a·b·c", "        ·x"]);
        assert_eq!(v.bidi_count(), 3);
        let error = crate::config::theme().error;
        let marked = |row: &StyledRow| {
            row.iter()
                .filter(|s| s.1 == Some(error))
                .map(|s| s.0.clone())
                .collect::<Vec<_>>()
        };
        let rows = v.styled(2);
        assert_eq!(marked(&rows[0]), ["·", "·"]);
        assert_eq!(marked(&rows[1]), ["·"]);
        v.toggle_wrap();
        assert_eq!(marked(&v.styled(2)[0]), ["·", "·"]);
    }

    #[test]
    fn a_tab_stop_of_another_width_and_blank_lines_squeezed() {
        let all = |t: &str, tab, squeeze| {
            let text = text_lines_as(t, usize::MAX, tab, squeeze).lines;
            (0..text.len())
                .map(|i| text[i].to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(all("a\tb\n\tc", 8, false), ["a       b", "        c"]);
        assert_eq!(all("a\tb\n\tc", 4, false), ["a   b", "    c"]);
        assert_eq!(all("abc\td", 3, false), ["abc   d"]);
        assert_eq!(all("a\tb", 1, false), ["a b"]);
        // A run of blank lines is one, also when they have spaces or a CR;
        // one blank line alone stays, as do those at the two ends.
        let text = "\n\na\n\n \n\t\r\nb\n\nc\n\n\n";
        assert_eq!(all(text, 8, true), ["", "a", "", "b", "", "c", ""]);
        assert_eq!(all(text, 8, false).len(), 11);
    }

    #[test]
    fn digits_set_the_tab_stop_of_a_text_and_zero_takes_it_back() {
        let mut v = viewer(b"a\tb\n\tc\n");
        let shown = |v: &Viewer| v.visible_lines(2);
        assert_eq!(shown(&v), ["a       b", "        c"]);
        for (key, lines) in [
            ('4', ["a   b", "    c"]),
            ('2', ["a b", "  c"]),
            ('8', ["a       b", "        c"]),
        ] {
            press(&mut v, KeyCode::Char(key));
            assert_eq!(shown(&v), lines);
            assert_eq!(v.note.as_deref(), Some(format!("Tab stop: {key}").as_str()));
        }
        // 0 is the tab stop the program started with.
        press(&mut v, KeyCode::Char('4'));
        press(&mut v, KeyCode::Char('0'));
        assert_eq!(shown(&v), ["a       b", "        c"]);
        assert_eq!(v.note.as_deref(), Some("Tab stop: 8"));
        // The other digits are no tab stop, and neither is one with Ctrl or Alt.
        for key in ['1', '3', '5', '6', '7', '9'] {
            v.note = None;
            press(&mut v, KeyCode::Char(key));
            assert_eq!((shown(&v)[0].as_str(), &v.note), ("a       b", &None));
        }
        v.handle_key(KeyEvent::new(KeyCode::Char('4'), KeyModifiers::ALT));
        assert_eq!(shown(&v)[0], "a       b");
        // The line at the top stays.
        let mut v = viewer(b"\tone\n\ttwo\n\tthree\n");
        press(&mut v, KeyCode::Down);
        press(&mut v, KeyCode::Char('4'));
        assert_eq!(v.visible_lines(1), ["    two"]);
        // In hex the bytes have no tab stop to set.
        v.toggle_mode();
        assert_eq!(v.mode, ViewMode::Hex);
        v.note = None;
        press(&mut v, KeyCode::Char('2'));
        assert_eq!(v.note, None);
        // (Hex starts at the first byte, so the text is at its top again.)
        v.mode = ViewMode::Text;
        assert_eq!(v.visible_lines(1), ["    one"]);
        set_tab_width(TAB_WIDTH);
    }

    #[test]
    fn splits_text_lines() {
        let lines = |t: &str| -> Vec<String> {
            let text = text_lines(t, usize::MAX).lines;
            text.iter().map(String::from).collect()
        };
        assert_eq!(lines("a\r\nb\n"), ["a", "b"]);
        assert_eq!(lines("a\tb"), ["a       b"]);
        assert_eq!(lines("x\x07y"), ["x·y"]);
        assert_eq!(lines(""), [""]);
        assert_eq!(lines("\n"), [""]);
        assert_eq!(lines("a\n\n"), ["a", ""]);
    }

    /// Each empty line costs a `String` (24 bytes on 64 bits) and no heap
    /// block: 16 MiB of newlines, from a .gz of a few KiB, would be 16 M of
    /// them (400 MiB). The line budget, 2 × the read limit, stops it.
    #[test]
    fn many_tiny_lines_stop_at_the_line_budget() {
        let limit = 1 << 20;
        let budget = 2 * limit;
        let most = budget / LINE_COST + 1;
        let mut v = from_gz(
            "nl.txt.gz",
            gz(&vec![b'\n'; 16 << 20]),
            LoadOptions::view(limit as u64),
        );
        assert!(v.truncated());
        assert!(v.line_count() <= most, "{} lines", v.line_count());
        assert!(v.line_count() > most / 2, "{} lines", v.line_count());
        // O decodes again under the same budget.
        v.cycle_charset();
        assert!(v.truncated());
        assert!(v.line_count() <= most, "{} lines", v.line_count());
    }

    #[test]
    fn bidi_marks_and_tabs_count_against_the_line_budget() {
        let limit = 1 << 20;
        let budget = 2 * limit;
        let view = |text: String| {
            let n = text.len() as u64;
            Viewer::from_file("t.txt".into(), n, text.into_bytes(), LoadOptions::view(n))
        };
        // 16 bytes per mark: 349,525 of them would be 5.3 MiB.
        let v = view("\u{202E}".repeat(limit / 3));
        assert!(v.truncated());
        assert!(v.bidi_count() <= budget / 16 + 1, "{}", v.bidi_count());
        // A tab grows to 8 spaces: one line of 1 MiB of tabs would be 8 MiB.
        let v = view("\t".repeat(limit));
        assert!(v.truncated());
        assert!(
            v.lines[0].len() <= budget + TAB_WIDTH,
            "{}",
            v.lines[0].len()
        );
    }

    /// A log of ~100-byte lines costs ~1.4 × its size: it is not cut.
    #[test]
    fn ordinary_lines_fit_the_line_budget() {
        let limit = 1 << 20;
        let line =
            "2026-10-27 12:00:00 INFO an ordinary line of a log file, about a hundred bytes long\n";
        let text = line.repeat(limit / line.len());
        let n = text.len() as u64;
        let v = Viewer::from_file(
            "app.log".into(),
            n,
            text.into_bytes(),
            LoadOptions::view(limit as u64),
        );
        assert!(!v.truncated());
        assert_eq!(v.line_count(), limit / line.len());
    }

    #[test]
    fn formats_hex_rows() {
        let row = hex_row(b"Hello\n", 0);
        assert!(row.starts_with("00000000  48 65 6C 6C 6F 0A "));
        assert!(row.ends_with("|Hello.|"));
        let data = vec![b'a'; 20];
        assert!(hex_row(&data, 16).starts_with("00000010  61 61 61 61    "));
    }

    #[test]
    fn reload_keeps_position_and_mode() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("a.txt");
        let lines = |n: usize| (0..n).map(|i| format!("line {i}\n")).collect::<String>();
        std::fs::write(&path, lines(100)).unwrap();
        let mut v = Viewer::open(path.clone(), LoadOptions::view(MAX_BYTES)).unwrap();
        assert!(v.on_disk);
        v.top = 50;
        std::fs::write(&path, lines(120)).unwrap();
        v.reload().unwrap();
        assert_eq!((v.top, v.line_count()), (50, 120));
        assert_eq!(v.visible_lines(1)[0], "line 50");

        // Shorter file: the position stays inside it; hex stays hex.
        press(&mut v, KeyCode::Char('h'));
        v.top = 0;
        std::fs::write(&path, "x").unwrap();
        v.reload().unwrap();
        assert_eq!((v.mode, v.top), (ViewMode::Hex, 0));
        assert!(!viewer(b"text").on_disk, "bytes are not a file on disk");
    }

    #[test]
    fn a_start_given_up_reads_nothing_more() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("a.txt");
        std::fs::write(&path, "text\n").unwrap();
        let load = LoadOptions::view(1 << 20);
        let stop = AtomicBool::new(true);
        assert!(Start::read(&path, &load, &stop).is_err());
        let start = Start::read(&path, &load, &AtomicBool::new(false)).unwrap();
        let v = Viewer::open_read(path, start, load);
        assert!(v.on_disk);
        assert_eq!(v.visible_lines(1)[0], "text");
    }

    #[test]
    fn scrolls_within_bounds() {
        let text = (0..100).map(|i| format!("line {i}\n")).collect::<String>();
        let mut v = viewer(text.as_bytes());
        v.page = 10;
        press(&mut v, KeyCode::Up);
        assert_eq!(v.top, 0);
        press(&mut v, KeyCode::PageDown);
        assert_eq!(v.top, 10);
        press(&mut v, KeyCode::End);
        assert_eq!(v.top, 90);
        press(&mut v, KeyCode::Down);
        assert_eq!(v.top, 90);
        assert_eq!(v.visible_lines(10)[0], "line 90");
        assert_eq!(press(&mut v, KeyCode::Esc), Action::Close);
    }

    #[test]
    fn toggles_hex_and_pans() {
        let mut v = viewer(b"0123456789abcdef0123");
        press(&mut v, KeyCode::Right);
        assert_eq!(v.visible_lines(1)[0], "89abcdef0123");
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(v.mode, ViewMode::Hex);
        assert_eq!(v.line_count(), 2);
        assert_eq!(v.left, 0);
    }

    #[test]
    fn opens_real_file_and_reports_truncation() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("f.txt");
        std::fs::write(&path, "abc").unwrap();
        let v = Viewer::open(path, LoadOptions::view(MAX_BYTES)).unwrap();
        assert_eq!(v.size, 3);
        assert!(!v.truncated());
        assert!(Viewer::open(tmp.path().join("missing"), LoadOptions::view(MAX_BYTES)).is_err());
    }

    fn pat(t: &str) -> Pattern {
        Pattern::new(&SearchSpec::new(t)).unwrap()
    }

    #[test]
    fn search_keys_map_to_actions() {
        let mut v = viewer(b"x");
        let act = |v: &mut Viewer, c| press(v, KeyCode::Char(c));
        assert!(matches!(
            act(&mut v, 'f'),
            Action::Search {
                forward: true,
                from: SearchFrom::Edge
            }
        ));
        assert!(matches!(
            act(&mut v, 'b'),
            Action::Search {
                forward: false,
                from: SearchFrom::Edge
            }
        ));
        assert!(matches!(
            act(&mut v, '/'),
            Action::Search {
                forward: true,
                from: SearchFrom::Page
            }
        ));
        assert!(matches!(
            act(&mut v, '\\'),
            Action::Search {
                forward: false,
                from: SearchFrom::Page
            }
        ));
        assert_eq!(act(&mut v, ' '), Action::Continue { forward: None });
        assert_eq!(
            act(&mut v, '-'),
            Action::Continue {
                forward: Some(false)
            }
        );
        assert_eq!(act(&mut v, 'n'), Action::Next);
        assert_eq!(act(&mut v, 'u'), Action::Untag);
    }

    #[test]
    fn finds_and_highlights_text_hits() {
        let text = (0..50)
            .map(|i| {
                if i % 10 == 5 {
                    format!("linha {i} com ALVO aqui\n")
                } else {
                    format!("linha {i}\n")
                }
            })
            .collect::<String>();
        let mut v = viewer(text.as_bytes());
        v.page = 10;
        let p = pat("alvo");
        assert!(v.search(&p, true, SearchFrom::Edge));
        assert_eq!(v.hit.map(|h| (h.line, h.start, h.end)), Some((5, 12, 16)));
        assert!(v.search_next(&p, true));
        assert_eq!(v.hit.unwrap().line, 15);
        assert!(v.top <= 15 && 15 < v.top + 10, "hit is visible");
        // Highlight in the right columns.
        let shown = v.visible(10);
        let (line, mark) = &shown[15 - v.top];
        assert!(line.contains("ALVO"));
        assert_eq!(*mark, Some((13, 17)));

        assert!(v.search_next(&p, false));
        assert_eq!(v.hit.unwrap().line, 5);
        assert!(!v.search_next(&p, false), "nothing before the first hit");
        assert!(v.search(&p, false, SearchFrom::Edge));
        assert_eq!(v.hit.unwrap().line, 45);
        assert!(!v.search_next(&p, true));
    }

    #[test]
    fn several_hits_on_one_line_and_hex_mode() {
        let mut v = viewer(b"ab ab ab\n");
        let p = pat("ab");
        assert!(v.search(&p, true, SearchFrom::Edge));
        assert!(v.search_next(&p, true));
        assert_eq!(v.hit.unwrap().start, 3);

        let mut data = vec![0u8; 64];
        data[40..43].copy_from_slice(b"MZP");
        let mut v = viewer(&data);
        assert_eq!(v.mode, ViewMode::Hex);
        assert!(v.search(&pat("mzp"), true, SearchFrom::Edge));
        assert_eq!(v.hit.map(|h| (h.line, h.start)), Some((2, 40)));
        assert!(!v.search_next(&pat("mzp"), true));
    }

    #[test]
    fn colors_code_and_keeps_the_search_mark() {
        let src = b"fn main() {\n    let senha = 1;\n}\n";
        let mut v = Viewer::from_bytes(PathBuf::from("a.rs"), src.len() as u64, src.to_vec());
        assert_eq!(v.language(), Some("Rust"));
        v.page = 5;
        assert!(v.search(&pat("senha"), true, SearchFrom::Edge));
        let rows = v.styled(5);
        let line1: String = rows[1].iter().map(|(t, ..)| t.as_str()).collect();
        assert_eq!(line1, "    let senha = 1;");
        assert!(
            rows[1]
                .iter()
                .any(|(t, _, marked, _)| *marked && t == "senha")
        );
        assert!(
            rows[1]
                .iter()
                .any(|(t, c, ..)| t.contains("let") && c.is_some())
        );

        // C turns colors off; the text stays the same.
        press(&mut v, KeyCode::Char('c'));
        assert_eq!(v.language(), None);
        assert!(v.styled(5)[1].iter().all(|(_, c, ..)| c.is_none()));
        assert_eq!(v.note.as_deref(), Some("Rust colors off"));

        let mut plain = viewer(b"just text\n");
        press(&mut plain, KeyCode::Char('c'));
        assert_eq!(
            plain.note.as_deref(),
            Some("No syntax colors for this file")
        );
    }

    #[test]
    fn test_wrap_line_ranges() {
        // Simple word wrap
        let ranges = wrap_line_ranges("hello world this is a test", 12);
        assert_eq!(ranges, vec![0..11, 12..21, 22..26]);

        // Long unbroken word
        let ranges = wrap_line_ranges("abcdefghij", 4);
        assert_eq!(ranges, vec![0..4, 4..8, 8..10]);

        // Empty line
        let ranges = wrap_line_ranges("", 10);
        assert_eq!(ranges, vec![0..0]);
    }

    /// A frame costs what fits on screen, not the length of the line: an
    /// 8 MiB single line (a minified file) used to cost a pass over all of
    /// it, and a `Vec<char>` of it, on every key. The bound is loose, for
    /// slow CI machines; the old code took seconds here.
    #[test]
    fn a_huge_line_draws_only_what_fits() {
        let line = "{\"k\":1},".repeat(1 << 20);
        let mut v = viewer(line.as_bytes());
        v.width = 120;
        v.page = 40;
        let start = std::time::Instant::now();
        for _ in 0..10 {
            v.styled(40);
        }
        v.wrap = true;
        for _ in 0..10 {
            v.styled(40);
            v.scroll_down(1);
        }
        let took = start.elapsed();
        assert!(took < std::time::Duration::from_millis(500), "{took:?}");
        // And what is drawn is right: a row of the wrapped line, and the
        // piece of it at `left` without wrap.
        let text = |row: &StyledRow| row.iter().map(|(t, ..)| t.as_str()).collect::<String>();
        let rows = v.styled(2);
        assert_eq!(text(&rows[0]), &line[1200..1320]);
        v.wrap = false;
        v.left = 8;
        assert_eq!(text(&v.styled(1)[0]), &line[8..128]);
    }

    /// The lazy rows match the whole-line split, on lines that wrap at
    /// spaces, at other whitespace and inside words.
    #[test]
    fn cell_rows_fill_cells_and_keep_spaces() {
        let rows = |text: &str, width: usize| -> Vec<String> {
            CellRows::new(text, width)
                .map(|r| {
                    assert_eq!(text[r.bytes.clone()].chars().count(), r.chars.len());
                    text[r.bytes].to_string()
                })
                .collect()
        };
        assert_eq!(rows("ab  cd", 3), ["ab ", " cd"]);
        assert_eq!(rows("日本語x", 4), ["日本", "語x"]);
        // Wider than the row: on a row of its own.
        assert_eq!(rows("a日b", 1), ["a", "日", "b"]);
        // Marks of no width ride along with the character before them.
        assert_eq!(rows("ae\u{301}b", 2), ["ae\u{301}", "b"]);
        assert_eq!(rows("", 4), [""]);
        // But not without end.
        let marks = "\u{301}".repeat(1000);
        assert!(CellRows::new(&marks, 2).count() > 1);
    }

    #[test]
    fn lazy_wrap_rows_match_the_whole_line() {
        let samples = [
            "hello world this is a test",
            "abcdefghij",
            "",
            "a  b   c    d",
            "word\u{3000}wide space and   runs of     spaces at the end     ",
            "     leading spaces",
            "ação é só um teste com acentos e   espaços",
        ];
        for text in samples {
            for width in 1..=13 {
                let lazy: Vec<_> = WrapRows::new(text, width).collect();
                let chars: Vec<_> = lazy.iter().map(|r| r.chars.clone()).collect();
                assert_eq!(chars, reference_wrap(text, width), "{text:?} at {width}");
                for r in &lazy {
                    let by_bytes: String = text[r.bytes.clone()].to_string();
                    let by_chars: String = text
                        .chars()
                        .skip(r.chars.start)
                        .take(r.chars.len())
                        .collect();
                    assert_eq!(by_bytes, by_chars, "{text:?} at {width}");
                }
            }
        }
    }

    /// The split as it was (one `Vec<char>` of the whole line), to compare.
    #[allow(clippy::single_range_in_vec_init)]
    fn reference_wrap(text: &str, width: usize) -> Vec<std::ops::Range<usize>> {
        let chars: Vec<char> = text.chars().collect();
        let n = chars.len();
        if n == 0 {
            return vec![0..0];
        }
        let mut ranges = Vec::new();
        let mut start = 0;
        while start < n {
            if n - start <= width {
                ranges.push(start..n);
                break;
            }
            let limit = start + width;
            let break_at = chars[start..=limit]
                .iter()
                .enumerate()
                .rposition(|(idx, &c)| idx > 0 && c.is_whitespace());
            if let Some(pos) = break_at {
                ranges.push(start..start + pos);
                let mut next = start + pos + 1;
                while next < n && chars[next] == ' ' {
                    next += 1;
                }
                start = next;
            } else {
                ranges.push(start..limit);
                start = limit;
            }
        }
        ranges
    }

    #[test]
    fn test_wrap_toggle_and_scrolling() {
        let text = b"line 1\nthis is a very long line that should wrap into multiple visual lines when wrap is enabled\nline 3\n";
        let mut v = viewer(text);
        v.width = 30;
        v.page = 10;
        assert!(!v.wrap);

        // Toggle wrap with 'w'
        press(&mut v, KeyCode::Char('w'));
        assert!(v.wrap);
        assert_eq!(v.note.as_deref(), Some("Wrap on"));

        let lines = v.visible_lines(10);
        assert!(lines.len() >= 4);
        assert_eq!(lines[0], "line 1");

        // Scroll down advances sub-rows
        press(&mut v, KeyCode::Down);
        assert_eq!(v.top, 1);
        assert_eq!(v.sub_top, 0);

        press(&mut v, KeyCode::Down);
        assert_eq!(v.top, 1);
        assert_eq!(v.sub_top, 1);

        // Scroll up rewinds sub-rows
        press(&mut v, KeyCode::Up);
        assert_eq!(v.top, 1);
        assert_eq!(v.sub_top, 0);
    }

    fn filter_spec(text: &str, regex: bool) -> LineFilterSpec {
        LineFilterSpec {
            text: text.into(),
            regex,
            ..Default::default()
        }
    }

    fn numbers(v: &mut Viewer, height: usize) -> Vec<usize> {
        v.styled(height).iter().filter_map(|r| r.line_num).collect()
    }

    /// `n` lines: "line 1", "line 2"..., every third one with "error".
    fn logged(n: usize) -> Viewer {
        let text: String = (1..=n)
            .map(|i| {
                let word = if i % 3 == 0 { " error" } else { "" };
                format!("line {i}{word}\n")
            })
            .collect();
        let mut v = viewer(text.as_bytes());
        v.page = 4;
        v.line_numbers = true;
        v
    }

    #[test]
    fn line_filter_keeps_the_numbers_of_the_file() {
        let mut v = logged(10);
        assert_eq!(
            v.apply_line_filter(&filter_spec("error", false)),
            "Filter: 3 of 10 lines"
        );
        assert_eq!(numbers(&mut v, 10), [3, 6, 9]);
        assert_eq!(v.line_count(), 3);
        assert_eq!(v.total_lines(), 10);
        assert_eq!(v.visible_lines(10)[1], "line 6 error");
    }

    #[test]
    fn line_filter_with_regex_and_inverted() {
        let mut v = logged(10);
        v.apply_line_filter(&filter_spec(r"^line \d$", true));
        assert_eq!(numbers(&mut v, 20), [1, 2, 4, 5, 7, 8]);
        let spec = LineFilterSpec {
            invert: true,
            ..filter_spec("error", false)
        };
        v.apply_line_filter(&spec);
        assert_eq!(numbers(&mut v, 20), [1, 2, 4, 5, 7, 8, 10]);
    }

    #[test]
    fn line_filter_that_fails_changes_nothing() {
        let mut v = logged(10);
        v.apply_line_filter(&filter_spec("error", false));
        let note = v.apply_line_filter(&filter_spec("nothing", false));
        assert!(note.starts_with("No lines match"), "{note}");
        assert_eq!(numbers(&mut v, 20), [3, 6, 9]);
        let note = v.apply_line_filter(&filter_spec("(", true));
        assert!(note.starts_with("Invalid regex"), "{note}");
        assert_eq!(numbers(&mut v, 20), [3, 6, 9]);
    }

    #[test]
    fn empty_filter_turns_it_off_keeping_the_line_at_the_top() {
        let mut v = logged(30);
        v.apply_line_filter(&filter_spec("error", false));
        press(&mut v, KeyCode::Down);
        press(&mut v, KeyCode::Down);
        assert_eq!(v.top_line(), 8, "line 9");
        assert_eq!(
            v.apply_line_filter(&filter_spec("", false)),
            "Filter off: 30 lines"
        );
        assert!(v.line_filter().is_none());
        assert_eq!(v.top, 8);
        // Turning it on looks for the same line, or the next one kept.
        press(&mut v, KeyCode::Down);
        v.apply_line_filter(&filter_spec("error", false));
        assert_eq!(v.top_line(), 11, "line 12");
    }

    #[test]
    fn scrolling_stops_at_the_lines_kept() {
        let mut v = logged(30);
        v.apply_line_filter(&filter_spec("error", false));
        press(&mut v, KeyCode::End);
        assert_eq!(numbers(&mut v, 4), [18, 21, 24, 27, 30][1..]);
        press(&mut v, KeyCode::Home);
        assert_eq!(v.top_line(), 2);
        v.wrap = true;
        press(&mut v, KeyCode::End);
        assert_eq!(v.top_line(), 29);
        press(&mut v, KeyCode::Down);
        assert_eq!(v.top_line(), 29);
        press(&mut v, KeyCode::Up);
        assert_eq!(v.top_line(), 26);
        assert_eq!(numbers(&mut v, 2), [27, 30]);
    }

    #[test]
    fn search_sees_only_the_lines_kept() {
        let mut v = logged(30);
        v.apply_line_filter(&filter_spec("error", false));
        // "line 1" also starts lines 1, 10, 11... but only 12, 15, 18 are kept.
        assert!(v.search(&pat("line 1"), true, SearchFrom::Edge));
        assert_eq!(v.hit.unwrap().line, 11);
        assert!(v.search_next(&pat("line 1"), true));
        assert_eq!(v.hit.unwrap().line, 14);
        assert!(v.search_next(&pat("line 1"), false));
        assert_eq!(v.hit.unwrap().line, 11);
        assert!(!v.search_next(&pat("line 1"), false));
        assert!(v.search(&pat("line 1"), false, SearchFrom::Edge));
        assert_eq!(v.hit.unwrap().line, 17);
        // The match is on screen: its row, not its line, moves the window.
        assert_eq!(numbers(&mut v, 4)[0], v.top_line() + 1);
        assert!(numbers(&mut v, 4).contains(&18));
        assert!(!v.search(&pat("line 2\u{0}"), true, SearchFrom::Edge));
    }

    #[test]
    fn a_match_the_filter_hides_is_forgotten() {
        let mut v = logged(10);
        assert!(v.search(&pat("line 3"), true, SearchFrom::Edge));
        v.apply_line_filter(&filter_spec("error", false));
        assert!(v.hit.is_some(), "line 3 stays");
        assert!(v.search(&pat("line 6"), true, SearchFrom::Edge));
        v.apply_line_filter(&filter_spec("line 3", false));
        assert!(v.hit.is_none());
    }

    #[test]
    fn goto_takes_lines_of_the_file_under_a_filter() {
        let mut v = logged(30);
        v.apply_line_filter(&filter_spec("error", false));
        v.goto_line(9);
        assert_eq!(v.top_line(), 8);
        assert_eq!(v.note.as_deref(), Some("Line 9 of 30"));
        v.goto_line(10);
        assert_eq!(v.top_line(), 11);
        assert_eq!(
            v.note.as_deref(),
            Some("Line 10 is filtered out: showing line 12")
        );
        v.goto_line(999);
        assert_eq!(v.top_line(), 29);
    }

    #[test]
    fn colors_stay_those_of_the_whole_text() {
        let text = b"/* first\nkeep inside\n*/\nkeep outside\n";
        let mut whole = Viewer::from_bytes("x.c".into(), 40, text.to_vec());
        let mut v = Viewer::from_bytes("x.c".into(), 40, text.to_vec());
        v.apply_line_filter(&filter_spec("keep", false));
        let colors = |rows: &[StyledRow]| rows[0].segments[0].1;
        let all = whole.styled(4);
        let kept = v.styled(4);
        assert_eq!(colors(&kept), colors(&all[1..]), "inside the comment");
        assert_eq!(colors(&kept[1..]), colors(&all[3..]), "outside");
        assert_ne!(colors(&kept), colors(&kept[1..]));
    }

    #[test]
    fn line_filter_survives_a_change_of_encoding() {
        let mut v = logged(10);
        v.apply_line_filter(&filter_spec("error", false));
        v.cycle_charset();
        assert_eq!(numbers(&mut v, 20), [3, 6, 9]);
    }

    #[test]
    fn filter_key_depends_on_the_mode() {
        let mut v = logged(3);
        assert_eq!(press(&mut v, KeyCode::Char('&')), Action::FilterLines);
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(press(&mut v, KeyCode::Char('&')), Action::None);
        assert!(v.note.as_deref().unwrap().contains("text mode"));
        // Hex keeps its bytes whatever the filter did to the text.
        v.mode = ViewMode::Text;
        v.apply_line_filter(&filter_spec("error", false));
        v.mode = ViewMode::Hex;
        assert_eq!(v.line_count(), v.data.len().div_ceil(HEX_WIDTH));
    }

    #[test]
    fn line_filter_in_wrap_mode_numbers_only_first_rows() {
        let mut v = viewer(b"short\nkeep aaaa bbbb cccc dddd\nskip\nkeep\n");
        v.page = 10;
        v.width = 12;
        v.line_numbers = true;
        v.wrap = true;
        v.apply_line_filter(&filter_spec("keep", false));
        let rows = v.styled(10);
        assert_eq!(rows[0].line_num, Some(2));
        assert_eq!(rows[1].line_num, None);
        assert_eq!(rows.last().unwrap().line_num, Some(4));
        assert_eq!(v.visible_lines(10).last().unwrap(), "keep");
    }

    #[test]
    fn test_line_numbers_toggle() {
        let text = b"first\nsecond\nthird\n";
        let mut v = viewer(text);
        assert!(!v.line_numbers);

        // Toggle with '#'
        press(&mut v, KeyCode::Char('#'));
        assert!(v.line_numbers);
        assert_eq!(v.note.as_deref(), Some("Line numbers on"));

        let rows = v.styled(3);
        assert_eq!(rows[0].line_num, Some(1));
        assert_eq!(rows[1].line_num, Some(2));
        assert_eq!(rows[2].line_num, Some(3));

        // Toggle with 'l'
        press(&mut v, KeyCode::Char('l'));
        assert!(!v.line_numbers);
        assert_eq!(v.note.as_deref(), Some("Line numbers off"));
    }

    #[test]
    fn test_goto_line() {
        let text = (1..=100).map(|i| format!("line {i}\n")).collect::<String>();
        let mut v = viewer(text.as_bytes());
        v.page = 10;

        // Key 'g' or ':' triggers Action::GotoLine
        assert_eq!(
            v.handle_key(KeyEvent::new(KeyCode::Char('g'), KeyModifiers::NONE)),
            Action::GotoLine
        );
        assert_eq!(
            v.handle_key(KeyEvent::new(KeyCode::Char(':'), KeyModifiers::NONE)),
            Action::GotoLine
        );

        // goto_line directly
        v.goto_line(50);
        assert_eq!(v.top, 49);
        assert_eq!(v.note.as_deref(), Some("Line 50 of 100"));

        // Out of bounds clamp
        v.goto_line(999);
        assert_eq!(v.top, 99);
    }

    #[test]
    fn test_goto_percent_text_and_bytes() {
        let text = (1..=100).map(|i| format!("line {i}\n")).collect::<String>();
        let mut v = viewer(text.as_bytes());
        v.page = 10;

        v.goto_percent(50.0);
        assert_eq!(v.top, 49);
        assert_eq!(v.note.as_deref(), Some("Line 50 of 100"));

        v.goto_percent(0.0);
        assert_eq!(v.top, 0);
        assert_eq!(v.note.as_deref(), Some("Line 1 of 100"));

        v.goto_percent(100.0);
        assert_eq!(v.top, 99);
        assert_eq!(v.note.as_deref(), Some("Line 100 of 100"));

        // Hex mode: 256 bytes = 16 rows of 16 bytes
        let data: Vec<u8> = (0..=255).collect();
        let mut hv = viewer(&data);
        hv.page = 4;
        assert_eq!(hv.mode, ViewMode::Hex);

        hv.goto_percent(50.0);
        assert_eq!(hv.top, 0x80 / HEX_WIDTH);
        assert_eq!(hv.note.as_deref(), Some("Offset 80"));

        hv.goto_percent(0.0);
        assert_eq!(hv.top, 0);
        assert_eq!(hv.note.as_deref(), Some("Offset 0"));

        hv.goto_percent(100.0);
        assert_eq!(hv.top, 0xFF / HEX_WIDTH);
        assert_eq!(hv.note.as_deref(), Some("Offset FF"));

        // Dump mode: 256 bytes = 4 rows of 64 bytes
        press(&mut hv, KeyCode::Char('d'));
        assert_eq!(hv.mode, ViewMode::Dump);
        hv.goto_percent(50.0);
        assert_eq!(hv.top, 0x80 / DUMP_WIDTH);
        assert_eq!(hv.note.as_deref(), Some("Offset 80"));

        // Empty file in Text and Hex mode
        let mut empty = viewer(&[]);
        assert_eq!(empty.mode, ViewMode::Text);
        empty.goto_percent(50.0);
        assert_eq!(empty.top, 0);
        assert_eq!(empty.note.as_deref(), Some("Line 1 of 1"));

        press(&mut empty, KeyCode::Char('h'));
        assert_eq!(empty.mode, ViewMode::Hex);
        empty.goto_percent(50.0);
        assert_eq!(empty.top, 0);
        assert_eq!(empty.note.as_deref(), Some("Offset 0"));
    }

    const PT: &str = "ação, coração e informação";

    fn from_raw(raw: Vec<u8>) -> Viewer {
        let n = raw.len() as u64;
        Viewer::from_file(PathBuf::from("a.txt"), n, raw, LOAD)
    }

    #[test]
    fn cp850_file_reads_as_portuguese() {
        use crate::charset::{CP850, Charset, test_util::encode};
        let v = from_raw(encode(PT, &CP850));
        assert_eq!(v.visible_lines(1), [PT]);
        assert_eq!(v.charset(), Charset::Cp850);
    }

    #[test]
    fn o_cycles_and_says_so() {
        use crate::charset::Charset;
        let mut v = from_raw(b"plain".to_vec());
        assert_eq!(v.charset(), Charset::Utf8);
        v.handle_key(KeyEvent::from(KeyCode::Char('o')));
        assert_eq!(v.charset(), Charset::Cp850);
        assert_eq!(
            v.note.as_deref(),
            Some("Codepage: CP850 (DOS, Western Europe)")
        );
        for _ in 0..7 {
            v.handle_key(KeyEvent::from(KeyCode::Char('o')));
        }
        assert_eq!(v.charset(), Charset::Utf8);
    }

    #[test]
    fn manual_choice_survives_reload() {
        use crate::charset::Charset;
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("f.txt");
        std::fs::write(&path, "hello").unwrap();
        let mut v = Viewer::open(path, LoadOptions::view(MAX_BYTES)).unwrap();
        v.cycle_charset(); // CP850
        v.cycle_charset(); // 1252
        v.cycle_charset(); // CP437
        assert_eq!(v.charset(), Charset::Cp437);
        v.reload().unwrap();
        assert_eq!(v.charset(), Charset::Cp437);
    }

    #[test]
    fn search_finds_accented_text_in_cp850() {
        use crate::charset::{CP850, test_util::encode};
        let mut v = from_raw(encode(&format!("one\n{PT}\n"), &CP850));
        assert!(v.search(&pat("ação"), true, SearchFrom::Edge));
        assert_eq!(v.hit.map(|h| h.line), Some(1));
    }

    #[test]
    fn reg_export_first_line_is_clean() {
        use crate::charset::Charset;
        let reg = "\u{FEFF}Windows Registry Editor Version 5.00\r\n\r\n[HKEY_CURRENT_USER]\r\n";
        let bytes: Vec<u8> = reg.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let v = from_raw(bytes);
        assert_eq!(v.charset(), Charset::Utf16Le);
        assert_eq!(v.mode, ViewMode::Text);
        assert_eq!(v.visible_lines(1), ["Windows Registry Editor Version 5.00"]);
    }

    #[test]
    fn cycling_to_utf16_on_binary_looking_data_shows_text() {
        let bytes: Vec<u8> = "hello there"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        // Xylem's own bytes are taken as UTF-8, so this one looks binary.
        let mut v = Viewer::from_bytes(PathBuf::from("a"), bytes.len() as u64, bytes);
        assert_eq!(v.mode, ViewMode::Hex);
        assert!(v.text_lines().is_none());
        for _ in 0..5 {
            v.cycle_charset(); // CP850, 1252, CP437, 1251, KOI8-R
            assert_eq!(v.mode, ViewMode::Hex);
            assert!(v.text_lines().is_none());
        }
        v.cycle_charset(); // UTF-16LE
        assert_eq!(v.mode, ViewMode::Text);
        assert_eq!(v.visible_lines(1), ["hello there"]);
        // Readable text now: a comparison takes its lines.
        assert_eq!(v.text_lines().and_then(|l| l.get(0)), Some("hello there"));
    }

    #[test]
    fn o_keeps_the_color_overrides() {
        let mut v = Viewer::from_bytes(PathBuf::from("git diff foo.rs"), 8, b"+a\n-b\n".to_vec())
            .colored_as(Path::new("x.diff"));
        let before = v.language().map(String::from);
        assert!(before.is_some());
        v.cycle_charset();
        assert_eq!(v.language().map(String::from), before);

        let raw = gz(b"fn main() {}\n");
        let mut v = from_gz("x.rs.gz", raw, LOAD);
        assert_eq!(v.language(), Some("Rust"));
        v.cycle_charset();
        assert_eq!(v.language(), Some("Rust"));
        v.handle_key(KeyEvent::from(KeyCode::Char('c')));
        assert_eq!(v.language(), None);
        v.cycle_charset();
        assert_eq!(v.language(), None);
    }

    #[test]
    fn bidi_survives_a_redecode() {
        let bytes: Vec<u8> = "\u{FEFF}a\u{202E}b\n"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        let mut v = from_raw(bytes);
        assert_eq!(v.bidi_count(), 1);
        for _ in 0..8 {
            v.cycle_charset();
        }
        assert_eq!(v.charset(), crate::charset::Charset::Utf16Le);
        assert_eq!(v.bidi_count(), 1);
    }

    fn md(text: &str) -> Viewer {
        let n = text.len() as u64;
        let mut v = Viewer::from_file("doc.md".into(), n, text.as_bytes().to_vec(), LOAD);
        v.page = 10;
        v.width = 40;
        v
    }

    fn shown(v: &mut Viewer, height: usize) -> Vec<String> {
        v.styled(height)
            .iter()
            .map(|r| r.iter().map(|(t, ..)| t.as_str()).collect())
            .collect()
    }

    const DOC: &str = "# Title\n\nOne two three four five six seven eight nine ten eleven twelve\n\n- item\n\nlast\n";

    #[test]
    fn markdown_opens_rendered_by_name_only() {
        let mut v = md(DOC);
        assert_eq!(v.mode, ViewMode::Rendered);
        assert_eq!(shown(&mut v, 2), ["Title", "═════"]);
        let n = DOC.len() as u64;
        let raw = DOC.as_bytes().to_vec();
        for name in ["a.markdown", "A.MD"] {
            let v = Viewer::from_file(name.into(), n, raw.clone(), LOAD);
            assert_eq!(v.mode, ViewMode::Rendered, "{name}");
        }
        let v = Viewer::from_file("a.txt".into(), n, raw.clone(), LOAD);
        assert_eq!(v.mode, ViewMode::Text);
        // git's output and the program's own screens stay text.
        let v = Viewer::from_bytes("a.md".into(), n, raw.clone());
        assert_eq!(v.mode, ViewMode::Text);
        // The name inside the compressed file counts.
        let packed = gz(DOC.as_bytes());
        assert_eq!(from_gz("a.md.gz", packed, LOAD).mode, ViewMode::Rendered);
        // Autoview too.
        let v = Viewer::from_file("a.md".into(), n, raw, LoadOptions::autoview());
        assert_eq!(v.mode, ViewMode::Rendered);
        // A binary file does not.
        let v = Viewer::from_file("a.md".into(), 2, vec![0, 1], LOAD);
        assert_eq!(v.mode, ViewMode::Hex);
    }

    #[test]
    fn markdown_keys_cycle_the_modes_and_keep_the_place() {
        let mut v = md(DOC);
        v.page = 3;
        shown(&mut v, 3);
        // H: straight to hex, on to the dump, and back to the document.
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(v.mode, ViewMode::Hex);
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(v.mode, ViewMode::Dump);
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(v.mode, ViewMode::Rendered);

        // T goes to the same line of the source, and comes back to it.
        press(&mut v, KeyCode::End);
        let line = v.rendered_line();
        assert!(line >= 4);
        press(&mut v, KeyCode::Char('t'));
        assert_eq!(v.mode, ViewMode::Text);
        assert_eq!(v.top_line(), line);
        press(&mut v, KeyCode::Char('t'));
        assert_eq!(v.mode, ViewMode::Rendered);
        assert_eq!(v.rendered_line(), line);
    }

    #[test]
    fn markdown_goto_and_line_numbers_follow_the_source() {
        let mut v = md(DOC);
        v.goto_line(5);
        assert_eq!(v.rendered_line(), 4);
        assert_eq!(v.note.as_deref(), Some("Line 5 of 7"));
        v.toggle_line_numbers();
        v.top = 0;
        let rows = v.styled(10);
        assert_eq!(rows[0].line_num, Some(1));
        assert_eq!(rows[1].line_num, None, "the heading's underline");
        assert!(rows.iter().any(|r| r.line_num == Some(7)));
        assert!(v.gutter_width() > 0);
    }

    #[test]
    fn markdown_search_finds_text_across_a_wrapped_line() {
        let mut v = md(DOC);
        shown(&mut v, 10);
        // On the screen these words are on different rows.
        let rows = shown(&mut v, 10);
        assert!(
            !rows
                .iter()
                .any(|r| r.contains("seven eight nine ten eleven"))
        );
        assert!(v.search(&pat("seven eight nine ten eleven"), true, SearchFrom::Edge));
        let hit = v.hit.unwrap();
        assert_eq!(hit.mode, ViewMode::Rendered);
        let marked: String = v
            .styled(10)
            .iter()
            .flat_map(|r| r.segments.clone())
            .filter(|s| s.2)
            .map(|s| s.0)
            .collect::<Vec<_>>()
            .join(" ");
        assert_eq!(marked, "seven eight nine ten eleven");

        // Markup is not part of what is searched, and the address is.
        let mut v = md("**bold** text and [a](http://x.example)\n");
        assert!(v.search(&pat("bold text"), true, SearchFrom::Edge));
        assert!(v.search(&pat("x.example"), true, SearchFrom::Edge));
        assert!(!v.search(&pat("**"), true, SearchFrom::Edge));
    }

    #[test]
    fn markdown_search_goes_both_ways_from_the_page() {
        let mut v = md("alpha\n\nbeta\n\nalpha\n\nbeta\n\nalpha\n");
        v.page = 3;
        shown(&mut v, 3);
        assert!(v.search(&pat("alpha"), true, SearchFrom::Page));
        let first = v.hit.unwrap().line;
        assert!(v.search_next(&pat("alpha"), true));
        let second = v.hit.unwrap().line;
        assert!(second > first);
        assert!(v.search_next(&pat("alpha"), false));
        assert_eq!(v.hit.unwrap().line, first);
        assert!(!v.search_next(&pat("alpha"), false));
        assert!(v.search(&pat("beta"), false, SearchFrom::Edge));
        assert!(v.search(&pat("alpha"), false, SearchFrom::Page));
    }

    #[test]
    fn markdown_search_shows_a_column_past_the_window() {
        let header = (0..30).map(|i| format!("col{i}")).collect::<Vec<_>>();
        let text = format!("|{}|\n|{}|\n", header.join("|"), vec!["-"; 30].join("|"));
        let mut v = md(&text);
        shown(&mut v, 10);
        assert!(v.search(&pat("col29"), true, SearchFrom::Edge));
        assert!(v.left > 0);
        let row = &shown(&mut v, 1)[0];
        assert!(row.contains("col29"), "{row}");
    }

    #[test]
    fn batch_of_a_rendered_file_reads_the_source_lines() {
        let mut v = md(DOC);
        let batch::Source::Text {
            text, total, kept, ..
        } = v.batch_source().unwrap()
        else {
            panic!("not the text");
        };
        assert_eq!(text, DOC);
        assert_eq!(total, 7);
        assert_eq!(kept, None);
        assert_eq!(
            v.handle_key(KeyEvent::new(KeyCode::Char('b'), KeyModifiers::CONTROL)),
            Action::Batch
        );

        // A filter belongs to the text mode: the document shows all the lines.
        press(&mut v, KeyCode::Char('t'));
        v.apply_line_filter(&filter_spec("item", false));
        press(&mut v, KeyCode::Char('t'));
        let batch::Source::Text { kept, .. } = v.batch_source().unwrap() else {
            panic!("not the text");
        };
        assert_eq!(kept, None);
    }

    #[test]
    fn markdown_filter_opens_over_the_source_and_wrap_stays_on() {
        let mut v = md(DOC);
        assert_eq!(press(&mut v, KeyCode::Char('&')), Action::FilterLines);
        assert_eq!(v.mode, ViewMode::Text);
        let mut v = md(DOC);
        press(&mut v, KeyCode::Char('w'));
        assert!(!v.wrap);
        assert_eq!(
            v.note.as_deref(),
            Some("Rendered text always fits the window")
        );
    }

    #[test]
    fn markdown_follows_the_width_and_keeps_the_text_at_the_top() {
        let long = "word ".repeat(200);
        let mut v = md(&long);
        v.width = 20;
        shown(&mut v, 5);
        v.top = 10;
        let before = shown(&mut v, 1)[0].clone();
        v.width = 60;
        let after = shown(&mut v, 1)[0].clone();
        assert!(v.top < 10);
        assert!(after.starts_with("word"), "{before} {after}");
        assert!(after.len() > before.len());
    }

    #[test]
    fn markdown_at_the_top_stays_at_the_top_in_another_width() {
        let mut v = md("```rust\nfn a() {}\n```\n");
        v.width = 100;
        assert!(shown(&mut v, 2)[0].starts_with("─ rust ─"));
        assert_eq!(v.top, 0);
    }

    #[test]
    fn a_huge_markdown_file_opens_as_its_source() {
        let text = "x\n".repeat(markdown::MAX_INPUT / 2 + 1);
        let v = md(&text);
        assert_eq!(v.mode, ViewMode::Text);
        assert!(!v.can_render());
        assert!(
            v.note
                .as_deref()
                .unwrap()
                .starts_with("Too large to render")
        );
        // T and H then have nothing more to offer.
        let mut v = v;
        press(&mut v, KeyCode::Char('t'));
        assert_eq!(v.mode, ViewMode::Text);
    }

    #[test]
    fn markdown_past_the_read_limit_renders_what_was_read() {
        let v = Viewer::from_file("a.md".into(), 1 << 40, b"# start\n".to_vec(), LOAD);
        assert_eq!(v.mode, ViewMode::Rendered);
        assert!(v.truncated());
    }

    #[test]
    fn markdown_header_counts_the_controls_entities_become() {
        let mut v = md("a &#x202E;b\n");
        assert_eq!(v.bidi_count(), 1);
        press(&mut v, KeyCode::Char('t'));
        assert_eq!(v.bidi_count(), 0, "in the source it is plain text");
    }

    #[test]
    fn markdown_follows_a_new_encoding() {
        let mut v = md("# caf\u{e9}\n");
        assert_eq!(shown(&mut v, 1)[0], "café");
        v.cycle_charset();
        assert_eq!(v.mode, ViewMode::Rendered);
        assert_ne!(shown(&mut v, 1)[0], "café");
    }

    #[test]
    fn markdown_reload_keeps_the_mode_and_the_place() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("r.md");
        let long: String = (0..60).map(|i| format!("para {i}\n\n")).collect();
        std::fs::write(&path, &long).unwrap();
        let mut v = Viewer::open(path.clone(), LOAD).unwrap();
        assert!(v.on_disk);
        v.page = 5;
        v.width = 30;
        shown(&mut v, 5);
        v.top = 20;
        v.reload().unwrap();
        assert_eq!(v.mode, ViewMode::Rendered);
        assert_eq!(v.top, 20);
        // Too big now: the source, not an empty screen.
        std::fs::write(&path, "x\n".repeat(markdown::MAX_INPUT)).unwrap();
        v.reload().unwrap();
        assert_eq!(v.mode, ViewMode::Text);
    }

    fn rows_grid(rows: usize, cut: Option<&str>) -> TableGrid {
        let rows = (0..rows)
            .map(|i| table::TableRow {
                cells: vec![i.to_string()],
            })
            .collect();
        let mut grid = TableGrid::new("t".into(), vec!["n".into()], rows);
        grid.cut = cut.map(str::to_string);
        grid
    }

    fn reading(work: impl FnOnce(Budget) -> Result<TableGrid, String> + Send + 'static) -> Viewer {
        let mut v = Viewer::from_bytes("t.csv".into(), 3, b"n\n1".to_vec());
        let purpose = TableRead::Open {
            show: true,
            from: v.mode,
        };
        v.read_table_in_background(purpose, Duration::ZERO, work);
        v
    }

    fn until_stopped(budget: &Budget) {
        while !budget.over() {
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn a_table_read_in_the_background_arrives_later() {
        let (go, wait) = mpsc::channel::<()>();
        let mut v = reading(move |_| {
            let _ = wait.recv();
            Ok(rows_grid(2, None))
        });
        assert!(v.reading_table());
        assert_eq!(v.mode, ViewMode::Text);
        assert_eq!(v.note.as_deref(), Some(READING_TABLE));
        assert!(!v.poll_table());

        // A key clears the note, and the next look puts it back.
        press(&mut v, KeyCode::Down);
        assert_eq!(v.note, None);
        assert!(v.poll_table());
        assert_eq!(v.note.as_deref(), Some(READING_TABLE));

        go.send(()).unwrap();
        while !v.poll_table() {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(!v.reading_table());
        assert_eq!(v.mode, ViewMode::Table);
        assert_eq!(v.table.as_ref().unwrap().rows.len(), 2);
        assert_eq!(v.note, None);
    }

    #[test]
    fn esc_stops_a_table_shows_what_it_has_and_the_next_closes() {
        let mut v = reading(|budget| {
            until_stopped(&budget);
            assert!(budget.cancelled());
            Ok(rows_grid(3, Some("stopped by Esc: showing 3 rows")))
        });
        assert_eq!(press(&mut v, KeyCode::Esc), Action::None);
        assert!(!v.reading_table());
        assert_eq!(v.mode, ViewMode::Table);
        assert_eq!(v.table.as_ref().unwrap().rows.len(), 3);
        assert_eq!(v.note.as_deref(), Some("stopped by Esc: showing 3 rows"));
        assert_eq!(press(&mut v, KeyCode::Esc), Action::Close);
    }

    #[test]
    fn esc_with_nothing_read_stays_as_it_was() {
        let mut v = reading(|budget| {
            until_stopped(&budget);
            Ok(rows_grid(0, Some("stopped by Esc: showing 0 rows")))
        });
        assert_eq!(press(&mut v, KeyCode::Esc), Action::None);
        assert_eq!(v.mode, ViewMode::Text);
        assert!(v.table.is_none());
        assert_eq!(v.note.as_deref(), Some(TABLE_STOPPED));
    }

    #[test]
    fn esc_does_not_wait_for_a_reader_that_cannot_stop() {
        let (release, stuck) = mpsc::channel::<()>();
        let mut v = reading(move |_| {
            let _ = stuck.recv();
            Ok(rows_grid(1, None))
        });
        let start = std::time::Instant::now();
        assert_eq!(press(&mut v, KeyCode::Esc), Action::None);
        assert!(start.elapsed() < Duration::from_secs(5));
        assert!(!v.reading_table());
        assert_eq!(v.note.as_deref(), Some(TABLE_STOPPED));
        assert_eq!(v.mode, ViewMode::Text);
        drop(release);
    }

    #[test]
    fn leaving_the_viewer_stops_the_reading() {
        let (tx, stopped) = mpsc::channel();
        let v = reading(move |budget| {
            until_stopped(&budget);
            tx.send(budget.cancelled()).unwrap();
            Ok(rows_grid(0, None))
        });
        drop(v);
        assert_eq!(stopped.recv_timeout(Duration::from_secs(30)), Ok(true));
    }

    #[test]
    fn a_reading_that_panics_says_so() {
        // The panic may come before `reading` returns: then there is nothing
        // left to poll.
        let mut v = reading(|_| panic!("boom"));
        while v.reading_table() {
            v.poll_table();
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(
            v.note.as_deref(),
            Some("Table mode: the file could not be read")
        );
    }

    #[test]
    fn the_key_opens_a_table_through_the_thread() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("t.csv");
        std::fs::write(&path, "a,b\n1,2\n").unwrap();
        let load = LoadOptions {
            in_background: true,
            ..LOAD
        };
        let v = Viewer::open(path, load).unwrap();
        assert_eq!(v.mode, ViewMode::Table);
        assert_eq!(v.table.as_ref().unwrap().rows.len(), 1);
        assert_eq!(v.note, None);
    }

    #[test]
    fn autoview_survives_a_sheet_that_asks_for_a_huge_grid() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("far.xlsx");
        records::test_book::write(
            &path,
            r#"<row r="1"><c r="A1"><v>1</v></c></row><row r="1048576"><c r="XFD1048576"><v>2</v></c></row>"#,
        );
        assert!(std::fs::metadata(&path).unwrap().len() < 4096);
        let v = Viewer::open(path, LoadOptions::autoview()).unwrap();
        // However far it got in its 100 ms, it is here to tell.
        assert_eq!(v.mode, ViewMode::Table);
        assert_eq!(v.table.as_ref().unwrap().rows[0].cells[0], "1");
    }

    #[test]
    fn autoview_reads_the_sheets_built_whole_only_where_their_process_is_shut_in() {
        use std::io::Write;
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("book.ods");
        let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        zip.start_file("mimetype", options).unwrap();
        zip.write_all(b"application/vnd.oasis.opendocument.spreadsheet")
            .unwrap();
        zip.start_file("META-INF/manifest.xml", options).unwrap();
        zip.write_all(b"<manifest/>").unwrap();
        zip.start_file("content.xml", options).unwrap();
        zip.write_all(
            br#"<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:table="urn:oasis:names:tc:opendocument:xmlns:table:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0"><office:body><office:spreadsheet><table:table table:name="s"><table:table-row><table:table-cell office:value-type="string"><text:p>x</text:p></table:table-cell></table:table-row></table:table></office:spreadsheet></office:body></office:document-content>"#,
        )
        .unwrap();
        zip.finish().unwrap();

        let v = Viewer::open(path.clone(), patient_autoview()).unwrap();
        if table_worker::client::shut_in() {
            assert_eq!(v.table.as_ref().unwrap().rows[0].cells[0], "x");
        } else {
            assert!(v.table.is_none());
            assert_eq!(v.note.as_deref(), Some("ODS or XLS: V opens the table"));
        }
        let v = Viewer::open(path, LOAD).unwrap();
        assert_eq!(v.table.as_ref().unwrap().rows[0].cells[0], "x");
    }

    fn old_viewer(mode: ViewMode) -> Viewer {
        let mut v = Viewer::from_bytes("t.csv".into(), 3, b"n\n1".to_vec());
        v.mode = mode;
        v
    }

    #[test]
    fn reloading_a_table_shows_the_text_until_it_is_read_again() {
        let (go, wait) = mpsc::channel::<()>();
        let mut v = reading(move |_| {
            let _ = wait.recv();
            Ok(rows_grid(1, None))
        });
        v.restore_view(old_viewer(ViewMode::Table));
        assert_eq!(v.mode, ViewMode::Text, "not a blank table");
        go.send(()).unwrap();
        while !v.poll_table() || v.reading_table() {
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(v.mode, ViewMode::Table);
    }

    #[test]
    fn a_table_that_arrives_does_not_change_the_mode_in_use() {
        let mut v = reading(|_| Ok(rows_grid(1, None)));
        v.restore_view(old_viewer(ViewMode::Hex));
        assert_eq!(v.mode, ViewMode::Hex);
        while v.reading_table() {
            v.poll_table();
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(v.mode, ViewMode::Hex);
        assert!(v.table.is_some(), "T goes to it");

        // And the same for what was chosen while it was being read.
        let (go, wait) = mpsc::channel::<()>();
        let mut v = reading(move |_| {
            let _ = wait.recv();
            Ok(rows_grid(1, None))
        });
        v.mode = ViewMode::Hex;
        go.send(()).unwrap();
        while v.reading_table() {
            v.poll_table();
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(v.mode, ViewMode::Hex);
    }

    #[test]
    fn a_reader_left_behind_is_the_only_one() {
        let (release, stuck) = mpsc::channel::<()>();
        let mut v = reading(move |_| {
            let _ = stuck.recv();
            Ok(rows_grid(1, None))
        });
        press(&mut v, KeyCode::Esc);
        assert!(!v.reading_table());

        // Neither this viewer nor another starts one more.
        let started = Arc::new(AtomicBool::new(false));
        v.load.in_background = true;
        let flag = started.clone();
        v.read_table(TableRead::Sheet, move |_| {
            flag.store(true, Ordering::Relaxed);
            Ok(rows_grid(1, None))
        });
        assert!(!started.load(Ordering::Relaxed));
        assert_eq!(v.note.as_deref(), Some(TABLE_BUSY));

        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("t.csv");
        std::fs::write(&path, "a,b\n1,2\n").unwrap();
        let load = LoadOptions {
            in_background: true,
            ..LOAD
        };
        let other = Viewer::open(path.clone(), load).unwrap();
        assert!(other.table.is_none());
        assert_eq!(other.note.as_deref(), Some(TABLE_BUSY));

        // Once it ends, all is as usual.
        drop(release);
        let deadline = std::time::Instant::now() + Duration::from_secs(30);
        loop {
            let again = Viewer::open(path.clone(), load).unwrap();
            if again.table.is_some() {
                break;
            }
            assert!(std::time::Instant::now() < deadline);
        }
    }

    /// A database whose table `t` has `rows` rows: `n` from 0, `odd` 0 or 1.
    fn big_db(dir: &Path, rows: usize) -> PathBuf {
        let path = dir.join("big.db");
        let mut conn = rusqlite::Connection::open(&path).unwrap();
        conn.execute_batch("CREATE TABLE t (n INTEGER, odd INTEGER, name TEXT)")
            .unwrap();
        let tx = conn.transaction().unwrap();
        {
            let mut insert = tx.prepare("INSERT INTO t VALUES (?1, ?2, ?3)").unwrap();
            for n in 0..rows {
                insert
                    .execute(rusqlite::params![n as i64, (n % 2) as i64, format!("r{n}")])
                    .unwrap();
            }
        }
        tx.commit().unwrap();
        path
    }

    /// V on `path`, with the table read in the background, 20 rows tall.
    fn view_big(path: &Path) -> Viewer {
        let mut load = LoadOptions::view(MAX_BYTES);
        load.in_background = true;
        let mut v = Viewer::open(path.to_path_buf(), load).unwrap();
        v.page = 20 + TABLE_CHROME;
        assert_eq!(v.mode, ViewMode::Table);
        v
    }

    /// Polls until the window has read what it was asked for.
    fn settle(v: &mut Viewer) {
        let deadline = std::time::Instant::now() + Duration::from_secs(60);
        v.poll_table();
        while v.table_busy() {
            assert!(
                std::time::Instant::now() < deadline,
                "the window never settled"
            );
            std::thread::sleep(Duration::from_millis(2));
            v.poll_table();
        }
    }

    fn kept(v: &Viewer) -> usize {
        let w = v.table.as_ref().unwrap().window.as_ref().expect("a window");
        w.kept().count()
    }

    fn cell(v: &Viewer) -> String {
        v.table
            .as_ref()
            .unwrap()
            .active_cell()
            .unwrap_or("?")
            .to_string()
    }

    #[test]
    fn a_big_database_table_is_seen_to_its_last_row() {
        let tmp = crate::testing::tempdir();
        let path = big_db(tmp.path(), 200_000);
        let mut v = view_big(&path);
        settle(&mut v);
        let t = v.table.as_ref().unwrap();
        assert_eq!(t.total_text(), "200,000");
        assert_eq!(t.cut, None, "nothing of it is left out");

        let ctrl = |v: &mut Viewer, code| v.handle_key(KeyEvent::new(code, KeyModifiers::CONTROL));
        ctrl(&mut v, KeyCode::End);
        settle(&mut v);
        assert_eq!(cell(&v), "199999");
        assert_eq!(v.table.as_ref().unwrap().cursor_file_row(), 200_000);
        assert!(kept(&v) <= table_window::WINDOW_ROWS);

        // Up from the end, a page at a time, every row is the right one.
        for _ in 0..30 {
            press(&mut v, KeyCode::PageUp);
            settle(&mut v);
            let t = v.table.as_ref().unwrap();
            assert_eq!(cell(&v), (t.cursor_file_row() - 1).to_string());
            assert!(kept(&v) <= table_window::WINDOW_ROWS);
        }

        let rows = v.grid_rows();
        let t = v.table.as_mut().unwrap();
        assert_eq!(t.goto_row(150_000, rows), "Row 150,000 of 200,000");
        settle(&mut v);
        assert_eq!(cell(&v), "149999");
        ctrl(&mut v, KeyCode::Home);
        settle(&mut v);
        assert_eq!(cell(&v), "0");
    }

    #[test]
    fn the_filter_goes_over_the_whole_big_table() {
        let tmp = crate::testing::tempdir();
        let path = big_db(tmp.path(), 200_000);
        let mut v = view_big(&path);
        settle(&mut v);
        v.sql_prompt("n >= 199990 OR n = 60000");
        settle(&mut v);
        let t = v.table.as_ref().unwrap();
        assert_eq!(t.visible_row_count(), 11);
        assert_eq!(t.file_row(0), Some(60_000));
        assert_eq!(cell(&v), "60000");
        assert_eq!(
            t.filter_text().as_deref(),
            Some("Filter: n >= 199990 OR n = 60000 (11 matches)")
        );
        v.handle_key(KeyEvent::new(KeyCode::End, KeyModifiers::CONTROL));
        settle(&mut v);
        assert_eq!(cell(&v), "199999");
        // A row the filter hides goes to the next one it kept.
        let rows = v.grid_rows();
        let t = v.table.as_mut().unwrap();
        assert_eq!(
            t.goto_row(100_000, rows),
            "Row 100,000 is filtered out: showing row 199,991"
        );
        // Clearing it shows every row again.
        v.sql_prompt("");
        settle(&mut v);
        assert_eq!(v.table.as_ref().unwrap().visible_row_count(), 200_000);
    }

    #[test]
    fn a_query_on_a_big_table_is_read_in_windows_too() {
        let tmp = crate::testing::tempdir();
        let path = big_db(tmp.path(), 200_000);
        let mut v = view_big(&path);
        settle(&mut v);
        // A `;` and a comment at the end do not break the wrapping.
        v.sql_prompt("SELECT name, n FROM t WHERE odd = 1 ORDER BY n DESC; -- last first");
        settle(&mut v);
        let t = v.table.as_ref().unwrap();
        assert!(t.query.is_some());
        assert_eq!(t.total_text(), "100,000");
        assert_eq!(cell(&v), "r199999");
        v.handle_key(KeyEvent::new(KeyCode::End, KeyModifiers::CONTROL));
        settle(&mut v);
        assert_eq!(cell(&v), "r1");
        // And the table again.
        let current = v.table.as_ref().unwrap().current_sheet;
        v.open_sheet(current);
        settle(&mut v);
        assert_eq!(v.table.as_ref().unwrap().total_text(), "200,000");
    }

    #[test]
    fn esc_stops_a_count_that_never_ends() {
        let tmp = crate::testing::tempdir();
        let path = big_db(tmp.path(), 10);
        let mut v = view_big(&path);
        v.sql_prompt(
            "WITH RECURSIVE c(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM c) SELECT x FROM c",
        );
        v.poll_table();
        let t = v.table.as_ref().unwrap();
        assert_eq!(t.total_text(), "2,000+ (counting…)");
        // The screen does not wait for it: the rows further on come.
        let rows = v.grid_rows();
        let t = v.table.as_mut().unwrap();
        assert_eq!(
            t.goto_row(5_000, rows),
            "The count has not reached row 5,000 yet: 2,000+ (counting…) so far"
        );
        assert_eq!(press(&mut v, KeyCode::Esc), Action::None);
        settle(&mut v);
        assert_eq!(v.table.as_ref().unwrap().total_text(), "2,000+");
        assert_eq!(press(&mut v, KeyCode::Esc), Action::Close);
        drop(v);
        assert!(reader_is_free(), "closing the viewer let every reader go");
    }

    #[test]
    fn a_small_database_table_keeps_all_its_rows() {
        let tmp = crate::testing::tempdir();
        let path = big_db(tmp.path(), table_window::WINDOW_ROWS);
        let v = view_big(&path);
        let t = v.table.as_ref().unwrap();
        assert!(t.window.is_none());
        assert_eq!(t.rows.len(), table_window::WINDOW_ROWS);
    }

    #[test]
    fn without_the_background_a_big_table_is_still_cut() {
        let tmp = crate::testing::tempdir();
        let path = big_db(tmp.path(), tabular_loader::MAX_TABLE_ROWS + 1);
        let v = Viewer::open(path, LOAD).unwrap();
        let t = v.table.as_ref().unwrap();
        assert!(t.window.is_none());
        assert_eq!(t.cut.as_deref(), Some("showing first 50,000 rows"));
    }

    /// A CSV of `rows` rows, `n` from 0; every third has a line break inside
    /// quotes, so its records and its lines do not agree.
    fn big_csv(dir: &Path, rows: usize) -> PathBuf {
        let path = dir.join("big.csv");
        let mut text = String::from("n,note\n");
        for n in 0..rows {
            if n % 3 == 0 {
                text.push_str(&format!("{n},\"two\nlines {n}\"\n"));
            } else {
                text.push_str(&format!("{n},r{n}\n"));
            }
        }
        std::fs::write(&path, text).unwrap();
        path
    }

    fn ctrl(v: &mut Viewer, code: KeyCode) {
        v.handle_key(KeyEvent::new(code, KeyModifiers::CONTROL));
    }

    #[test]
    fn a_big_csv_is_seen_to_its_last_row() {
        let tmp = crate::testing::tempdir();
        let path = big_csv(tmp.path(), 200_000);
        let mut v = view_big(&path);
        settle(&mut v);
        let t = v.table.as_ref().unwrap();
        assert_eq!(t.total_text(), "200,000");
        assert_eq!(t.cut, None);

        ctrl(&mut v, KeyCode::End);
        settle(&mut v);
        assert_eq!(cell(&v), "199999");
        assert!(kept(&v) <= table_window::WINDOW_ROWS);
        // Up a page at a time, across the marks of the index: each row is its own.
        for _ in 0..40 {
            press(&mut v, KeyCode::PageUp);
            settle(&mut v);
            let row = v.table.as_ref().unwrap().cursor_file_row() - 1;
            assert_eq!(cell(&v), row.to_string());
        }
        let rows = v.grid_rows();
        let t = v.table.as_mut().unwrap();
        assert_eq!(t.goto_row(150_001, rows), "Row 150,001 of 200,000");
        settle(&mut v);
        assert_eq!(cell(&v), "150000");
        press(&mut v, KeyCode::Right);
        assert_eq!(cell(&v), "two·lines 150000");
    }

    #[test]
    fn the_filter_finds_rows_past_the_old_limit_in_a_csv() {
        let tmp = crate::testing::tempdir();
        let path = big_csv(tmp.path(), 120_000);
        let mut v = view_big(&path);
        settle(&mut v);
        v.sql_prompt("n > 119997 OR note = 'r60001'");
        assert_eq!(v.note.as_deref(), Some(FILTERING));
        settle(&mut v);
        assert_eq!(
            v.note.as_deref(),
            Some("Filter matched 3 rows"),
            "said when done"
        );
        let t = v.table.as_ref().unwrap();
        assert_eq!(t.visible_row_count(), 3);
        assert_eq!(t.file_row(0), Some(60_001));
        assert_eq!(cell(&v), "60001");
    }

    #[test]
    fn a_tsv_with_a_bom_names_its_first_column_clean() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("big.tsv");
        let mut text = String::from("\u{feff}n\tname\n");
        for n in 0..5_000 {
            text.push_str(&format!("{n}\tr{n}\n"));
        }
        std::fs::write(&path, text).unwrap();
        let mut v = view_big(&path);
        settle(&mut v);
        let t = v.table.as_ref().unwrap();
        assert_eq!(t.headers, ["n", "name"]);
        assert_eq!(t.total_text(), "5,000");
        ctrl(&mut v, KeyCode::End);
        settle(&mut v);
        assert_eq!(cell(&v), "4999");
    }

    #[test]
    fn json_lines_count_only_objects_and_find_columns_further_on() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("big.jsonl");
        let mut text = String::new();
        for n in 0..10_000 {
            match n {
                // Not records: they do not move the numbers of the rows.
                _ if n % 1_000 == 500 => text.push_str("not json\n\n[1, 2]\n{}\n"),
                _ if n >= 9_000 => text.push_str(&format!("{{\"n\": {n}, \"late\": \"l{n}\"}}\n")),
                _ => text.push_str(&format!("{{\"n\": {n}}}\n")),
            }
        }
        std::fs::write(&path, text).unwrap();
        let mut v = view_big(&path);
        settle(&mut v);
        let t = v.table.as_ref().unwrap();
        assert_eq!(t.total_text(), "9,990");
        assert_eq!(t.headers, ["n", "late"], "a column first seen at row 9,000");
        ctrl(&mut v, KeyCode::End);
        settle(&mut v);
        assert_eq!(cell(&v), "9999");
        press(&mut v, KeyCode::Right);
        assert_eq!(cell(&v), "l9999");
        let rows = v.grid_rows();
        v.table.as_mut().unwrap().goto_row(2_000, rows);
        settle(&mut v);
        press(&mut v, KeyCode::Left);
        // Rows 500, 1,500 were not records: row 2,000 is n = 2,001.
        assert_eq!(cell(&v), "2001");
    }

    /// Changes the file under the open window, moves far, and checks that no
    /// row of it is shown as if it were the old one's.
    fn changed_under(change: impl FnOnce(&Path)) {
        let tmp = crate::testing::tempdir();
        let path = big_csv(tmp.path(), 50_000);
        let mut v = view_big(&path);
        settle(&mut v);
        change(&path);
        ctrl(&mut v, KeyCode::End);
        settle(&mut v);
        let t = v.table.as_ref().unwrap();
        assert!(t.file_changed());
        assert_eq!(
            t.window.as_ref().unwrap().problem.as_deref(),
            Some(records::FILE_CHANGED)
        );
        assert_eq!(cell(&v), "?", "nothing read from the changed file");
        // R reads it again, as it is now.
        press(&mut v, KeyCode::Char('R'));
        settle(&mut v);
        let t = v.table.as_ref().unwrap();
        assert!(!t.file_changed());
        assert_eq!(v.mode, ViewMode::Table);
    }

    #[test]
    fn a_csv_cut_short_says_it_changed() {
        changed_under(|path| {
            let len = std::fs::metadata(path).unwrap().len();
            let file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
            file.set_len(len / 2).unwrap();
        });
    }

    #[test]
    fn a_csv_that_grew_says_it_changed() {
        changed_under(|path| {
            let mut file = std::fs::OpenOptions::new().append(true).open(path).unwrap();
            std::io::Write::write_all(&mut file, b"1,more\n").unwrap();
        });
    }

    #[test]
    fn a_csv_swapped_for_another_of_its_size_says_it_changed() {
        changed_under(|path| {
            let old = std::fs::metadata(path).unwrap();
            let other = vec![b'x'; old.len() as usize];
            std::fs::write(path, other).unwrap();
            // A clock that did not move would leave the same stamp.
            let file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
            let later = old.modified().unwrap() + Duration::from_secs(5);
            file.set_modified(later).unwrap();
        });
    }

    #[test]
    fn a_table_is_open_with_only_the_start_of_its_text_read() {
        let tmp = crate::testing::tempdir();
        let path = big_csv(tmp.path(), 50_000);
        let size = std::fs::metadata(&path).unwrap().len();
        let mut v = view_big(&path);
        assert_eq!(v.data_len(), TABLE_PEEK);
        assert!(v.partial());
        // The text is read when it is wanted.
        press(&mut v, KeyCode::Char('t'));
        assert_eq!(v.mode, ViewMode::Text);
        assert!(!v.partial());
        assert_eq!(v.data_len(), size);
        assert_eq!(&v.lines[1], "0,\"two");
        press(&mut v, KeyCode::Char('t'));
        assert_eq!(v.mode, ViewMode::Table);
        // And so is the hex.
        drop(v);
        let mut v = view_big(&path);
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(v.mode, ViewMode::Hex);
        assert_eq!(v.data_len(), size);
    }

    #[test]
    fn a_file_that_is_not_a_table_is_read_whole() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("odd.csv");
        // One record past the limit of its size: not a table.
        let mut text = b"a,b\n\"".to_vec();
        text.resize(17 << 20, b'x');
        std::fs::write(&path, &text).unwrap();
        let mut load = LoadOptions::view(MAX_BYTES * 2);
        load.in_background = true;
        let v = Viewer::open(path, load).unwrap();
        assert_ne!(v.mode, ViewMode::Table);
        assert!(!v.partial());
        // Over 16 MiB: its text is seen through a window, not read.
        assert!(v.windowed());
        assert_eq!(v.hex_len(), text.len());
        assert_eq!(
            v.note.as_deref(),
            Some("Table mode: a record longer than 16 MiB")
        );
    }

    /// A dBase file of `rows` records, `N` from 0; every seventh is deleted.
    fn big_dbf(dir: &Path, rows: usize) -> PathBuf {
        use dbase::{FieldName, FieldValue, Record, TableWriterBuilder};
        let path = dir.join("big.dbf");
        let mut writer = TableWriterBuilder::new()
            .add_numeric_field(FieldName::try_from("N").unwrap(), 9, 0)
            .build_with_file_dest(&path)
            .unwrap();
        for n in 0..rows {
            let mut record = Record::default();
            record.insert("N".into(), FieldValue::Numeric(Some(n as f64)));
            writer.write_record(&record).unwrap();
        }
        drop(writer);
        // The writer has no deleted records: flag them by hand.
        let mut bytes = std::fs::read(&path).unwrap();
        let first = u16::from_le_bytes([bytes[8], bytes[9]]) as usize;
        let size = u16::from_le_bytes([bytes[10], bytes[11]]) as usize;
        for n in (0..rows).filter(|n| n % 7 == 3) {
            bytes[first + n * size] = 0x2A;
        }
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn a_big_dbf_is_seen_to_its_last_row() {
        let tmp = crate::testing::tempdir();
        let path = big_dbf(tmp.path(), 70_000);
        let mut v = view_big(&path);
        settle(&mut v);
        let t = v.table.as_ref().unwrap();
        assert_eq!(t.total_text(), "60,000", "the deleted ones are not rows");
        assert_eq!(t.cut, None);
        // Row r is the r-th of those not deleted.
        let live = |row: usize| (0..70_000).filter(|n| n % 7 != 3).nth(row).unwrap();
        ctrl(&mut v, KeyCode::End);
        settle(&mut v);
        assert_eq!(cell(&v), "69999");
        for _ in 0..20 {
            press(&mut v, KeyCode::PageUp);
            settle(&mut v);
            let row = v.table.as_ref().unwrap().cursor_file_row() - 1;
            assert_eq!(cell(&v), live(row).to_string());
        }
        let rows = v.grid_rows();
        v.table.as_mut().unwrap().goto_row(30_001, rows);
        settle(&mut v);
        assert_eq!(cell(&v), live(30_000).to_string());
        // The filter goes over all of it too.
        v.sql_prompt("N >= 69990");
        settle(&mut v);
        let t = v.table.as_ref().unwrap();
        assert_eq!(t.visible_row_count(), 9);
        assert!(kept(&v) <= table_window::WINDOW_ROWS);
    }

    #[test]
    fn autoview_reads_only_the_start_of_a_big_csv() {
        let tmp = crate::testing::tempdir();
        let path = big_csv(tmp.path(), table_window::WINDOW_ROWS * 2);
        let v = Viewer::open(path, LoadOptions::autoview()).unwrap();
        let t = v.table.as_ref().unwrap();
        assert!(t.window.is_none());
        assert!(!v.partial());
    }

    const PATCH: &str = "\
diff --git a/a.rs b/a.rs
--- a/a.rs
+++ b/a.rs
@@ -1,2 +1,2 @@
-old
+new
 same
@@ -9 +9 @@
-x
+y
diff --git a/run.sh b/run.sh
old mode 100644
new mode 100755
";

    #[test]
    fn a_patch_has_its_colors_summary_and_keys() {
        let mut v = Viewer::from_bytes("f.patch".into(), PATCH.len() as u64, PATCH.into());
        v.page = 3;
        assert_eq!(v.language(), Some("Patch"));
        assert_eq!(
            v.patch_summary().as_deref(),
            Some("2 files, +2 −2, 1 to check")
        );
        assert_eq!(v.patch_position().as_deref(), Some("1/2 a.rs"));
        press(&mut v, KeyCode::Char('}'));
        assert_eq!(v.top_line(), 3);
        assert_eq!(v.note.as_deref(), Some("1/2 a.rs @@ 1/2"));
        press(&mut v, KeyCode::Char('}'));
        assert_eq!(v.top_line(), 7);
        press(&mut v, KeyCode::Char('{'));
        assert_eq!(v.top_line(), 3);
        press(&mut v, KeyCode::Char(']'));
        assert_eq!(v.top_line(), 10);
        assert_eq!(v.note.as_deref(), Some("2/2 run.sh"));
        press(&mut v, KeyCode::Char(']'));
        assert_eq!(v.note.as_deref(), Some("No next file"));
        press(&mut v, KeyCode::Char('['));
        assert_eq!(v.top_line(), 0);
        // The colors: added, removed, hunk, and the mode that makes it executable.
        let colors = |v: &mut Viewer, line: usize| {
            v.top = line;
            v.styled(1)[0].segments[0].1
        };
        let (added, removed) = (colors(&mut v, 4), colors(&mut v, 5));
        assert!(added.is_some() && removed.is_some() && added != removed);
        assert_ne!(colors(&mut v, 12), colors(&mut v, 11), "100755 is marked");
    }

    #[test]
    fn tab_lists_the_files_of_a_patch() {
        let mut v = Viewer::from_bytes("f.diff".into(), PATCH.len() as u64, PATCH.into());
        v.page = 3;
        press(&mut v, KeyCode::Tab);
        assert_eq!(
            v.patch_list_names().0,
            ["+2 −2  a.rs", "+0 −0  run.sh  ⚠ check"]
        );
        press(&mut v, KeyCode::Char('r'));
        press(&mut v, KeyCode::Char('u'));
        assert_eq!(v.patch_list.as_ref().unwrap().shown, [1]);
        press(&mut v, KeyCode::Enter);
        assert!(v.patch_list.is_none());
        assert_eq!(v.top_line(), 10);
        // A patch by its contents, with no name to say so.
        let v = viewer(PATCH.as_bytes());
        assert_eq!(v.language(), Some("Patch"));
        // Not a patch: the keys stay the table's, and do nothing here.
        let mut v = viewer(b"a\nb\n");
        press(&mut v, KeyCode::Tab);
        assert!(v.patch_list.is_none());
    }

    #[test]
    fn a_log_has_level_colors_and_loses_its_escapes() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("app.log");
        std::fs::write(
            &path,
            "INFO start\n\x1b[31mERROR\x1b[0m bad\x1b]52;c;eA==\x07\nWARN slow\n",
        )
        .unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        assert_eq!(v.language(), Some("Log"));
        assert_eq!(v.ansi_removed(), 1, "the OSC 52");
        assert_eq!(&v.lines[1], "ERROR bad");
        assert!(v.data.contains(&0x1b), "the hex still has the bytes");
        v.page = 5;
        let rows = v.styled(3);
        let color = |r: usize| rows[r].segments[0].1;
        assert!(color(1).is_some() && color(2).is_some() && color(1) != color(2));
        // Not a log: the colors are the language's.
        let plain = viewer(b"fn main() {}\n");
        assert_ne!(plain.language(), Some("Log"));
    }

    #[test]
    fn a_log_at_its_end_is_followed_as_it_grows() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("app.log");
        std::fs::write(&path, "a\nb\nc\n").unwrap();
        let load = LoadOptions {
            in_background: true,
            ..LOAD
        };
        let mut v = Viewer::open(path.clone(), load).unwrap();
        v.page = 2;
        assert!(!v.poll_table() || !v.following(), "not at the end yet");
        press(&mut v, KeyCode::End);
        v.poll_table();
        assert!(v.following());
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap();
        f.write_all(b"d\ne\n").unwrap();
        drop(f);
        assert!(v.poll_table());
        assert_eq!(v.line_count(), 5);
        assert_eq!(v.top, 3, "still at the end");
        assert!(v.following());
        // Moving up stops it.
        press(&mut v, KeyCode::Up);
        v.poll_table();
        assert!(!v.following());
        press(&mut v, KeyCode::End);
        v.poll_table();
        assert!(v.following());
        // Rotated: the header says so, and R reads it again.
        std::fs::write(&path, "new\n").unwrap();
        assert!(v.poll_table());
        assert!(!v.following());
        assert!(v.text_changed());
        press(&mut v, KeyCode::Char('r'));
        assert_eq!(v.line_count(), 1);
        assert!(!v.text_changed());
    }

    #[test]
    fn a_norton_guide_opens_as_a_document() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("small.ng");
        std::fs::write(&path, ng::test_guides::small()).unwrap();
        let mut v = Viewer::open(path.clone(), LOAD).unwrap();
        assert_eq!(v.mode, ViewMode::Rendered);
        let doc = v.md.as_ref().unwrap();
        let lines: Vec<String> = (0..doc.line_count())
            .map(|i| doc.line(i).to_string())
            .collect();
        assert!(lines.iter().any(|l| l == "Small guide"), "{lines:?}");
        assert_eq!(v.guide_position().as_deref(), Some("Menus  (3 entries)"));
        // One entry at a time: Enter follows the link of the menu.
        v.page = 20;
        press(&mut v, KeyCode::Enter);
        let doc = v.md.as_ref().unwrap();
        assert_eq!(doc.line(0), "Main › Functions");
        assert_eq!(v.guide_position().as_deref(), Some("Entry 1 of 3"));
        assert!(!v.rendered_cut());
        // No text source: H goes to the bytes, hex, dump and the runs of
        // text, and back.
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(v.mode, ViewMode::Hex);
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(v.mode, ViewMode::Dump);
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(v.mode, ViewMode::Strings);
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(v.mode, ViewMode::Rendered);
        // In Autoview too, being small.
        let v = Viewer::open(path, LoadOptions::autoview()).unwrap();
        assert_eq!(v.mode, ViewMode::Rendered);
        // The name alone is not enough: without the signature, the bytes.
        let bad = tmp.path().join("b.ng");
        std::fs::write(&bad, b"not a guide at all").unwrap();
        let v = Viewer::open(bad, LOAD).unwrap();
        assert_ne!(v.mode, ViewMode::Rendered);
        // The signature alone is not enough either.
        let other = tmp.path().join("small.bin");
        std::fs::write(&other, ng::test_guides::small()).unwrap();
        let v = Viewer::open(other, LOAD).unwrap();
        assert_ne!(v.mode, ViewMode::Rendered);
    }

    #[test]
    fn an_epub_opens_as_a_book_to_read() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("book.epub");
        std::fs::write(&path, epub::test_books::book3()).unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.page = 4;
        v.width = 100;
        assert_eq!(v.mode, ViewMode::Rendered);
        assert!(v.reading());
        assert!(!v.follows_links(), "Tab is the contents here");
        assert_eq!(v.reader.as_ref().unwrap().chapters.len(), 2);
        assert_eq!(v.chapter_position(), None, "the title page");
        // The text is a column of 70 cells in the middle of the window.
        let rows = v.styled(4);
        assert_eq!(v.doc_margin(), 15);
        assert!(
            rows.iter()
                .all(|r| r.segments.first().is_some_and(|s| s.0 == " ".repeat(15)))
        );
        // ] and [ go from chapter to chapter.
        press(&mut v, KeyCode::Char(']'));
        assert_eq!(v.chapter_position().as_deref(), Some("chapter 1 of 2: One"));
        press(&mut v, KeyCode::Char(']'));
        assert_eq!(v.chapter_position().as_deref(), Some("chapter 2 of 2: Two"));
        let p = v.book_progress().unwrap();
        assert_eq!((p.chapter, p.chapters), (1, 2));
        press(&mut v, KeyCode::Char(']'));
        assert_eq!(v.note.as_deref(), Some("This is the last chapter"));
        // Space turns a page.
        press(&mut v, KeyCode::Char('['));
        let top = v.top;
        press(&mut v, KeyCode::Char(' '));
        assert_eq!(v.top, top + 4);
        // Tab: the contents, at the chapter being read; Enter goes to one,
        // Backspace back.
        press(&mut v, KeyCode::Tab);
        let (names, current, marks) = v.contents_names();
        assert_eq!(names, ["One", "Two", "  Later on"]);
        assert_eq!((current, marks[0]), (0, "▸"));
        press(&mut v, KeyCode::Down);
        let before = v.top;
        assert_eq!(press(&mut v, KeyCode::Enter), Action::None);
        assert!(v.reader.as_ref().unwrap().contents.is_none());
        assert_eq!(v.chapter_position().as_deref(), Some("chapter 2 of 2: Two"));
        press(&mut v, KeyCode::Backspace);
        assert_eq!(v.top, before);
        // Enter with no note called on the page.
        press(&mut v, KeyCode::Enter);
        assert_eq!(v.note.as_deref(), Some("No notes are called on this page"));
        // A part of the book, by words.
        v.goto_percent(100.0);
        assert_eq!(v.chapter_position().as_deref(), Some("chapter 2 of 2: Two"));
        v.goto_percent(0.0);
        assert_eq!(v.chapter_position().as_deref(), Some("chapter 1 of 2: One"));
        // Z: the text alone; Esc leaves it, and a second Esc closes.
        press(&mut v, KeyCode::Char('z'));
        assert!(v.focused());
        assert_eq!(press(&mut v, KeyCode::Esc), Action::None);
        assert!(!v.focused());
        // I: the report, at the same chapter, where Tab follows links.
        press(&mut v, KeyCode::Char('i'));
        assert!(!v.reading() && v.follows_links());
        assert_eq!(v.chapter_position().as_deref(), Some("chapter 1 of 2: One"));
        assert_eq!(v.doc_margin(), 0);
        press(&mut v, KeyCode::Char('i'));
        assert!(v.reading());
        assert_eq!(v.chapter_position().as_deref(), Some("chapter 1 of 2: One"));
        // H goes to the bytes: a book has no text of its own.
        press(&mut v, KeyCode::Char('h'));
        assert!(!v.reading() && !v.follows_links());
        assert_eq!(v.chapter_position(), None);
        assert_eq!(press(&mut v, KeyCode::Esc), Action::Close);
        // A file named .epub that is not one shows its bytes, saying why.
        let bad = tmp.path().join("bad.epub");
        std::fs::write(&bad, b"not a zip at all").unwrap();
        let v = Viewer::open(bad, LOAD).unwrap();
        assert!(v.md.is_none());
        assert!(
            v.note.as_deref().unwrap_or("").contains("EPUB"),
            "{:?}",
            v.note
        );
    }

    /// Where the tests keep their books, for the length of one test.
    struct KeptBooks(tempfile::TempDir);

    impl KeptBooks {
        fn new() -> Self {
            let tmp = crate::testing::tempdir();
            let file = tmp.path().join("state/reading.toml");
            crate::reading::TEST_PATH.with(|p| *p.borrow_mut() = Some(file));
            KeptBooks(tmp)
        }
    }

    impl Drop for KeptBooks {
        fn drop(&mut self) {
            crate::reading::TEST_PATH.with(|p| *p.borrow_mut() = None);
        }
    }

    fn book_load(stats: bool) -> LoadOptions {
        LoadOptions {
            reader: reader::ReaderOptions {
                stats,
                titles: stats,
                ..reader::ReaderOptions::DEFAULT
            },
            ..LOAD
        }
    }

    #[test]
    fn r_remembers_where_a_book_stopped_and_r_again_forgets_it() {
        let kept = KeptBooks::new();
        let path = kept.0.path().join("book.epub");
        std::fs::write(&path, epub::test_books::book3()).unwrap();
        let open = |p: &Path| {
            let mut v = Viewer::open(p.to_path_buf(), book_load(false)).unwrap();
            v.page = 4;
            v.width = 100;
            v
        };
        // Nothing is kept until R.
        let mut v = open(&path);
        press(&mut v, KeyCode::Char(']'));
        drop(v);
        assert!(crate::reading::load().books.is_empty());
        // R, then on to chapter two: kept when the viewer closes.
        let mut v = open(&path);
        press(&mut v, KeyCode::Char('r'));
        assert_eq!(
            v.note.as_deref(),
            Some("Remembering where you stop (R forgets)")
        );
        press(&mut v, KeyCode::Char(']'));
        press(&mut v, KeyCode::Char(']'));
        press(&mut v, KeyCode::Down);
        let place = v.reading_place().unwrap();
        assert_eq!(place.0, 1);
        drop(v);
        let store = crate::reading::load();
        assert_eq!(store.books.len(), 1);
        let r = &store.books[0];
        assert_eq!((r.chapter, r.line), place);
        assert!(!r.has_stats(), "the time read is off");
        let text = std::fs::read_to_string(crate::reading::path().unwrap()).unwrap();
        assert!(
            !text.contains("Test Book") && !text.contains("book.epub"),
            "{text}"
        );
        // Opened again, moved and renamed: back where it stopped.
        let moved = kept.0.path().join("other name.epub");
        std::fs::rename(&path, &moved).unwrap();
        let v = open(&moved);
        assert_eq!(
            v.note.as_deref(),
            Some("Back at chapter 2 (R forgets this book)")
        );
        assert_eq!(v.reading_place(), Some(place));
        drop(v);
        // Another book with the old name is another book.
        let other = epub::test_books::book3_titled("Another Book");
        std::fs::write(&path, other).unwrap();
        let v = open(&path);
        assert_eq!(v.chapter_position(), None, "at its title page");
        drop(v);
        // R again forgets it.
        let mut v = open(&moved);
        press(&mut v, KeyCode::Char('r'));
        assert_eq!(
            v.note.as_deref(),
            Some("Forgotten: nothing is kept of this book")
        );
        drop(v);
        assert!(crate::reading::load().books.is_empty());
    }

    #[test]
    fn the_time_read_is_kept_with_the_option_and_shown_next_time() {
        let kept = KeptBooks::new();
        let path = kept.0.path().join("book.epub");
        std::fs::write(&path, epub::test_books::book3()).unwrap();
        let t0 = std::time::Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);
        let key = |v: &mut Viewer, code: KeyCode, s: u64| {
            v.handle_key_at(KeyEvent::new(code, KeyModifiers::NONE), at(s));
        };
        let mut v = Viewer::open(path.clone(), book_load(true)).unwrap();
        v.page = 2;
        v.width = 100;
        key(&mut v, KeyCode::Char('r'), 0);
        assert!(v.note.as_deref().unwrap().contains("the time read"));
        // Pages a minute apart, then a pause that does not count.
        key(&mut v, KeyCode::Char(']'), 30);
        key(&mut v, KeyCode::Char(' '), 90);
        key(&mut v, KeyCode::Char(' '), 150);
        key(&mut v, KeyCode::Char(' '), 1_000);
        let clock = v.reader.as_ref().unwrap().clock.as_ref().unwrap();
        assert_eq!(clock.seconds, 150.0);
        assert!(clock.words > 0.0);
        drop(v);
        let store = crate::reading::load();
        let r = &store.books[0];
        assert_eq!(r.seconds, 150);
        assert_eq!(r.sessions.len(), 1);
        assert!(r.farthest > 0.0);
        assert_eq!(r.title.as_deref(), Some("The Test Book"), "titles on");
        // Next time, the title page and the report say it.
        let mut v = Viewer::open(path.clone(), book_load(true)).unwrap();
        let md = v.md.as_ref().unwrap();
        let lines: Vec<&str> = (0..md.line_count()).map(|i| md.line(i)).collect();
        assert!(
            lines
                .iter()
                .any(|l| l.starts_with("Your reading: 2 min in 1 session")),
            "{lines:?}"
        );
        press(&mut v, KeyCode::Char('i'));
        let md = v.md.as_ref().unwrap();
        let report: Vec<&str> = (0..md.line_count()).map(|i| md.line(i)).collect();
        assert!(report.contains(&"Your reading"), "{report:?}");
        assert!(report.contains(&"Your books"), "{report:?}");
        drop(v);
        // With the option off, the time is neither measured nor shown.
        let mut v = Viewer::open(path, book_load(false)).unwrap();
        assert!(v.reader.as_ref().unwrap().clock.is_none());
        let md = v.md.as_ref().unwrap();
        assert!((0..md.line_count()).all(|i| !md.line(i).starts_with("Your reading")));
        key(&mut v, KeyCode::Char(' '), 2_000);
        drop(v);
        assert_eq!(crate::reading::load().books[0].seconds, 150);
    }

    #[test]
    fn a_fictionbook_opens_as_a_book_and_its_text_in_its_encoding() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("book.fb2");
        std::fs::write(&path, epub::fb2::test_books::book2()).unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.page = 6;
        v.width = 100;
        assert!(v.reading());
        assert_eq!(v.reader.as_ref().unwrap().chapters.len(), 3);
        press(&mut v, KeyCode::Char(']'));
        press(&mut v, KeyCode::Char(']'));
        assert_eq!(
            v.chapter_position().as_deref(),
            Some("chapter 2 of 3: Chapter 1. The Start")
        );
        // The note called on the page opens with Enter.
        press(&mut v, KeyCode::Enter);
        let r = v.reader.as_ref().unwrap();
        let (notes, _) = r.notes_view.as_ref().expect("the notes are open");
        assert!(notes[0].1.contains("The note itself."), "{notes:?}");
        press(&mut v, KeyCode::Esc);
        // Its source is text: T shows the XML.
        press(&mut v, KeyCode::Char('t'));
        assert_eq!(v.mode, ViewMode::Text);

        // In windows-1251, the text is shown in it, not as 1252.
        let ru = "Глава";
        let xml = epub::fb2::test_books::fb2("", &format!("<section><p>{ru}</p></section>"), "")
            .replace("utf-8", "windows-1251");
        let bytes: Vec<u8> = xml
            .chars()
            .flat_map(|c| {
                if c.is_ascii() {
                    vec![c as u8]
                } else {
                    crate::charset::test_util::encode(&c.to_string(), &crate::charset::CP1251)
                }
            })
            .collect();
        let path = tmp.path().join("ru.fb2");
        std::fs::write(&path, bytes).unwrap();
        let v = Viewer::open(path, LOAD).unwrap();
        assert_eq!(v.charset(), Charset::Cp1251);
        assert!(v.reading());
    }

    #[test]
    fn the_notes_called_on_a_page_open_with_enter() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("notes.epub");
        let manifest = r#"<item id="c1" href="one.xhtml" media-type="application/xhtml+xml"/>"#;
        let one = epub::test_books::page(
            r##"<h1>One</h1><p>Called<a epub:type="noteref" href="#n1">1</a>.</p>
<aside epub:type="footnote" id="n1"><p>The note.</p></aside>"##,
        );
        std::fs::write(
            &path,
            epub::test_books::zip(&[
                ("mimetype", "application/epub+zip"),
                ("META-INF/container.xml", epub::test_books::CONTAINER),
                (
                    "OEBPS/content.opf",
                    &epub::test_books::opf("3.0", manifest, r#"<itemref idref="c1"/>"#),
                ),
                ("OEBPS/one.xhtml", &one),
            ]),
        )
        .unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.page = 30;
        press(&mut v, KeyCode::Enter);
        let r = v.reader.as_ref().unwrap();
        let (notes, _) = r.notes_view.as_ref().expect("the notes are open");
        assert_eq!(notes, &[("¹".to_string(), "The note.".to_string())]);
        // Any key but the arrows closes them, and does nothing else.
        assert_eq!(press(&mut v, KeyCode::Esc), Action::None);
        assert!(v.reader.as_ref().unwrap().notes_view.is_none());
    }

    #[test]
    fn i_in_hex_inspects_the_bytes_at_a_cursor_the_arrows_move() {
        let data: Vec<u8> = (0..=255u8).cycle().take(1000).collect();
        let mut v = Viewer::from_bytes("b.bin".into(), 1000, data);
        v.page = 10;
        v.mode = ViewMode::Hex;
        v.top = 3;
        assert!(v.inspected().is_none());
        press(&mut v, KeyCode::Char('i'));
        // It starts at the first byte on the screen.
        assert_eq!(v.inspected(), Some((48, 0, (48..56).collect())));
        assert!(v.inspecting());
        press(&mut v, KeyCode::Right);
        press(&mut v, KeyCode::Down);
        assert_eq!(v.inspected().map(|i| (i.0, i.1)), Some((65, 1)));
        // The cursor is marked in the digits and in the character.
        let rows = v.styled(10);
        let marked: Vec<&str> = rows[1]
            .segments
            .iter()
            .filter(|s| s.2)
            .map(|s| s.0.as_str())
            .collect();
        assert_eq!(marked, ["41", "A"]);
        assert!(rows[0].segments.iter().all(|s| !s.2));
        // Up at the top scrolls; the ends of the file; the last bytes are
        // fewer than a value takes.
        press(&mut v, KeyCode::Home);
        assert_eq!((v.top, v.inspected().map(|i| i.0)), (0, Some(0)));
        press(&mut v, KeyCode::Left);
        press(&mut v, KeyCode::Up);
        assert_eq!(v.inspected().map(|i| i.0), Some(0));
        press(&mut v, KeyCode::End);
        let (at, row, bytes) = v.inspected().unwrap();
        assert_eq!((at, bytes.len()), (999, 1));
        assert_eq!(v.top + row, 999 / HEX_WIDTH);
        press(&mut v, KeyCode::Right);
        press(&mut v, KeyCode::Down);
        assert_eq!(v.inspected().map(|i| i.0), Some(999));
        press(&mut v, KeyCode::PageUp);
        assert_eq!(v.inspected().map(|i| i.0), Some(999 - 10 * HEX_WIDTH));
        // The view moved without it: the cursor comes along, in its column.
        v.top = 0;
        v.styled(10);
        let col = (999 - 10 * HEX_WIDTH) % HEX_WIDTH;
        assert_eq!(v.inspected().map(|i| i.0), Some(9 * HEX_WIDTH + col));
        // Esc turns it off and does not close; then it closes.
        assert_eq!(press(&mut v, KeyCode::Esc), Action::None);
        assert!(!v.inspecting());
        assert_eq!(press(&mut v, KeyCode::Esc), Action::Close);
        // Only in hex; an empty file has nothing to inspect.
        v.mode = ViewMode::Dump;
        press(&mut v, KeyCode::Char('i'));
        assert!(!v.inspecting());
        let mut empty = Viewer::from_bytes("e.bin".into(), 0, Vec::new());
        empty.mode = ViewMode::Hex;
        press(&mut empty, KeyCode::Char('i'));
        assert!(!empty.inspecting());
        assert!(
            empty
                .note
                .as_deref()
                .unwrap()
                .contains("Nothing to inspect")
        );
    }

    #[test]
    fn the_cursor_of_the_inspector_is_marked_in_any_column() {
        let row = hex_row(&(0u8..16).map(|b| b + 0x41).collect::<Vec<_>>(), 0);
        for col in 0..HEX_WIDTH {
            let s = hex_cursor_segments(&row, col);
            let whole: String = s.iter().map(|p| p.0.as_str()).collect();
            assert_eq!(whole, row);
            let marked: Vec<&str> = s.iter().filter(|p| p.2).map(|p| p.0.as_str()).collect();
            let byte = 0x41 + col as u8;
            assert_eq!(marked, [format!("{byte:02X}"), (byte as char).to_string()]);
        }
        // A row cut short keeps whole, with nothing marked out of it.
        let short = hex_row(b"AB", 0);
        let s = hex_cursor_segments(&short, 5);
        assert_eq!(s.iter().map(|p| p.0.as_str()).collect::<String>(), short);
    }

    #[test]
    fn links_of_a_guide_are_followed_and_back() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("small.ng");
        std::fs::write(&path, ng::test_guides::small()).unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.page = 20;
        assert!(v.follows_links());
        let title = |v: &Viewer| v.md.as_ref().unwrap().line(0).to_string();
        // The first link is chosen from the start; Enter follows it to the
        // screen of its entry, and never closes the viewer.
        assert_eq!((v.guide_screen, v.jump), (0, Some(0)));
        assert_eq!(press(&mut v, KeyCode::Enter), Action::None);
        assert_eq!((v.guide_screen, v.top, v.jump), (1, 0, Some(0)));
        assert_eq!(title(&v), "Main › Functions");
        // Tab and Shift+Tab stay on the screen; Enter follows the second.
        press(&mut v, KeyCode::Tab);
        press(&mut v, KeyCode::Tab);
        press(&mut v, KeyCode::BackTab);
        assert_eq!(v.jump, Some(1));
        press(&mut v, KeyCode::Enter);
        assert_eq!(title(&v), "Main › Functions › Two()");
        // [ and ]: the entry before and the one after, to the last.
        press(&mut v, KeyCode::Char('['));
        assert_eq!(title(&v), "Main › Functions › One()");
        press(&mut v, KeyCode::Char(']'));
        press(&mut v, KeyCode::Char(']'));
        assert_eq!(v.guide_screen, 3);
        assert_eq!(v.note.as_deref(), Some("This is the last entry"));
        // Backspace: each screen left, with the link that was chosen.
        let mut back = Vec::new();
        for _ in 0..4 {
            press(&mut v, KeyCode::Backspace);
            back.push((v.guide_screen, v.jump));
        }
        assert_eq!(back, [(2, Some(0)), (3, None), (1, Some(1)), (0, Some(0))]);
        press(&mut v, KeyCode::Backspace);
        assert_eq!(v.note.as_deref(), Some("Nothing to go back to"));
        // With nothing to go back to, Backspace goes up: the list an entry
        // is under, then the menus.
        v.guide_show(3);
        press(&mut v, KeyCode::Backspace);
        assert_eq!(v.guide_screen, 1);
        press(&mut v, KeyCode::Backspace);
        assert_eq!(v.guide_screen, 0);
        // A search goes on through the other screens, and back again.
        let pattern = |t: &str| Pattern::new(&crate::search::SearchSpec::new(t)).unwrap();
        assert!(v.search(&pattern("arrow"), true, SearchFrom::Page));
        assert_eq!(v.guide_screen, 3);
        assert!(v.hit.is_some());
        assert!(!v.search_next(&pattern("arrow"), true));
        assert_eq!(v.guide_screen, 3, "nothing after it: it stays");
        assert!(v.search_next(&pattern("one"), false));
        assert_eq!(v.guide_screen, 2);
        // From the edge: from the first screen, wherever the view is.
        assert!(v.search(&pattern("Two"), true, SearchFrom::Edge));
        assert_eq!(v.guide_screen, 1);
        v.guide_show(3);
        assert!(!v.search(&pattern("nowhere"), true, SearchFrom::Edge));
        assert_eq!(v.guide_screen, 3, "nothing found: where it was");
        press(&mut v, KeyCode::Backspace);
        assert_eq!(v.guide_screen, 2, "the screen the last search left");
        // Esc still closes; in hex, Enter does too.
        press(&mut v, KeyCode::Char('h'));
        assert!(!v.follows_links());
        assert_eq!(press(&mut v, KeyCode::Enter), Action::Close);
    }

    #[test]
    fn an_office_document_opens_as_a_document() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("a.docx");
        std::fs::write(
            &path,
            office::test_docs::docx("<w:p><w:r><w:t>Hello **world**</w:t></w:r></w:p>"),
        )
        .unwrap();
        let mut v = Viewer::open(path.clone(), LOAD).unwrap();
        assert_eq!(v.mode, ViewMode::Rendered);
        let doc = v.md.as_ref().unwrap();
        assert!((0..doc.line_count()).any(|i| doc.line(i) == "Hello **world**"));
        press(&mut v, KeyCode::Char('t'));
        assert_eq!(v.mode, ViewMode::Rendered);
        assert_eq!(
            v.note.as_deref(),
            Some("This document has no text source: H shows its bytes")
        );
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(v.mode, ViewMode::Hex);
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(v.mode, ViewMode::Dump);
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(v.mode, ViewMode::Strings);
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(v.mode, ViewMode::Rendered);
        // In Autoview too, being small.
        let v = Viewer::open(path, LoadOptions::autoview()).unwrap();
        assert_eq!(v.mode, ViewMode::Rendered);
        // Not a package: the bytes, and the note says why.
        let bad = tmp.path().join("b.docx");
        std::fs::write(&bad, b"PK\x03\x04 broken").unwrap();
        let v = Viewer::open(bad, LOAD).unwrap();
        assert_ne!(v.mode, ViewMode::Rendered);
        assert!(v.note.as_deref().unwrap().contains("showing the bytes"));
    }

    #[test]
    fn a_notebook_opens_rendered_or_as_its_source() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("n.ipynb");
        std::fs::write(
            &path,
            r#"{"nbformat": 4, "cells": [{"cell_type": "code", "source": "x = 1", "outputs": []}]}"#,
        )
        .unwrap();
        let v = Viewer::open(path.clone(), LOAD).unwrap();
        assert_eq!(v.mode, ViewMode::Rendered);
        std::fs::write(&path, "{ not json").unwrap();
        let v = Viewer::open(path, LOAD).unwrap();
        assert_eq!(v.mode, ViewMode::Text);
        assert!(v.note.as_deref().unwrap().contains("showing the source"));
    }

    #[test]
    fn json_opens_as_a_tree_that_folds() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("a.json");
        std::fs::write(&path, r#"{"a": {"b": [1, 2]}, "c": "x", "a": 3}"#).unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.page = 10;
        v.width = 60;
        assert_eq!(v.mode, ViewMode::Tree);
        assert_eq!(v.tree.as_ref().unwrap().dups, 1);
        let text = |v: &mut Viewer| -> Vec<String> {
            v.styled(10)
                .into_iter()
                .map(|r| r.segments.iter().map(|s| s.0.as_str()).collect())
                .collect()
        };
        assert_eq!(text(&mut v)[1], "  ▾ a: {");
        press(&mut v, KeyCode::Down);
        assert_eq!(v.tree_path().as_deref(), Some(".a"));
        press(&mut v, KeyCode::Left);
        assert_eq!(text(&mut v)[1], "  ▸ a: {1 key}");
        press(&mut v, KeyCode::Right);
        press(&mut v, KeyCode::Right);
        assert_eq!(v.tree_path().as_deref(), Some(".a.b"));
        press(&mut v, KeyCode::Enter);
        assert_eq!(text(&mut v)[2], "    ▸ b: [2 items]");
        // A search opens the way to what it finds.
        let p = Pattern::new(&crate::search::SearchSpec::new("2")).unwrap();
        assert!(v.search(&p, true, SearchFrom::Edge));
        assert_eq!(v.tree_path().as_deref(), Some(".a.b[1]"));
        // T: the text at the node's line, and back.
        press(&mut v, KeyCode::Char('t'));
        assert_eq!(v.mode, ViewMode::Text);
        press(&mut v, KeyCode::Char('t'));
        assert_eq!(v.mode, ViewMode::Tree);
        // H: tree, hex, dump, tree.
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(v.mode, ViewMode::Hex);
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(v.mode, ViewMode::Dump);
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(v.mode, ViewMode::Tree);
        // Esc still closes.
        assert_eq!(press(&mut v, KeyCode::Esc), Action::Close);
    }

    #[test]
    fn what_is_not_valid_stays_text() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("bad.json");
        std::fs::write(&path, "{\"a\": ").unwrap();
        let v = Viewer::open(path, LOAD).unwrap();
        assert_eq!(v.mode, ViewMode::Text);
        assert!(v.note.as_deref().unwrap().starts_with("Not valid JSON"));
        let path = tmp.path().join("c.yaml");
        std::fs::write(&path, "a: &x [1]\nb: *x\n").unwrap();
        let v = Viewer::open(path, LOAD).unwrap();
        assert_eq!(v.mode, ViewMode::Tree);
        let path = tmp.path().join("Cargo.toml");
        std::fs::write(&path, "[package]\nname = \"x\"\n").unwrap();
        assert_eq!(Viewer::open(path, LOAD).unwrap().mode, ViewMode::Tree);
    }

    #[test]
    fn an_executable_opens_as_a_report() {
        let me = std::env::current_exe().unwrap();
        let mut v = Viewer::open(me, LOAD).unwrap();
        assert_eq!(v.mode, ViewMode::Rendered, "{:?}", v.note);
        let doc = v.md.as_ref().unwrap();
        assert!((0..doc.line_count()).any(|i| doc.line(i).starts_with("Entry point")));
        press(&mut v, KeyCode::Char('t'));
        assert_eq!(
            v.note.as_deref(),
            Some("This document has no text source: H shows its bytes")
        );
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(v.mode, ViewMode::Hex);
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(v.mode, ViewMode::Dump);
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(v.mode, ViewMode::Strings);
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(v.mode, ViewMode::Rendered);
        // A few bytes that only start like one stay in hex.
        assert_eq!(viewer(b"\x7fELF\0\0").mode, ViewMode::Hex);
    }

    #[test]
    fn a_certificate_opens_as_a_report_and_a_key_hides_its_text() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("server.pem");
        std::fs::write(&path, include_str!("../tests/data/cert.pem")).unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        assert_eq!(v.mode, ViewMode::Rendered);
        press(&mut v, KeyCode::Char('t'));
        assert_eq!(v.mode, ViewMode::Text, "a PEM has its text");
        // A private key, in Autoview: the report, not the text.
        let key = tmp.path().join("id_rsa");
        std::fs::write(&key, include_str!("../tests/data/key.pem")).unwrap();
        let v = Viewer::open(key, LoadOptions::autoview()).unwrap();
        assert_eq!(v.mode, ViewMode::Rendered);
    }

    mod packages {
        use super::*;
        use crate::viewer::linux_pkg::decode::Codec;
        use crate::viewer::linux_pkg::testpkg::{self, Item};

        const CONTROL: &[u8] = b"Package: demo\nVersion: 1.0\nArchitecture: amd64\n";
        const POSTINST: &[u8] = b"#!/bin/sh\necho hi\n";

        fn items() -> Vec<Item> {
            vec![Item {
                path: "./usr/bin/demo",
                mode: 0o4755,
                user: "root",
                link: None,
                body: b"#!/bin/sh\n",
            }]
        }

        fn deb() -> Vec<u8> {
            testpkg::deb(
                &[("control", CONTROL), ("postinst", POSTINST)],
                &items(),
                Codec::Gzip,
                Codec::Xz,
            )
        }

        fn arch() -> Vec<u8> {
            let data = [Item {
                path: "usr/bin/demo",
                mode: 0o4755,
                user: "root",
                link: None,
                body: b"#!/bin/sh\n",
            }];
            testpkg::arch("pkgname = demo\npkgver = 1.0-1\n", None, None, &data)
        }

        fn write(dir: &Path, name: &str, bytes: &[u8]) -> PathBuf {
            let path = dir.join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        }

        fn text(v: &Viewer) -> String {
            let doc = v.md.as_ref().expect("a report");
            (0..doc.line_count())
                .map(|i| doc.line(i).to_string())
                .collect::<Vec<_>>()
                .join("\n")
        }

        fn wait(v: &mut Viewer) {
            let start = std::time::Instant::now();
            while v.reading_table() {
                assert!(start.elapsed() < Duration::from_secs(60), "never ended");
                v.poll_table();
                std::thread::sleep(Duration::from_millis(1));
            }
        }

        /// Holds the second phase of the viewers opened by `f` until it is
        /// told to stop, then `more`.
        fn held<T>(more: Duration, f: impl FnOnce() -> T) -> T {
            PKG_TAIL_HOLD.set(Some(more));
            let t = f();
            PKG_TAIL_HOLD.set(None);
            t
        }

        #[test]
        fn v_on_a_deb_shows_the_report_then_the_modes() {
            let tmp = crate::testing::tempdir();
            let path = write(tmp.path(), "demo.deb", &deb());
            let mut v = Viewer::open(path, LoadOptions::view(1 << 20)).unwrap();
            assert_eq!(v.mode, ViewMode::Rendered, "{:?}", v.note);
            assert!(text(&v).contains("postinst"), "{}", text(&v));
            assert!(v.reading_table(), "the second phase runs");
            wait(&mut v);
            let t = text(&v);
            assert!(t.contains("-rwsr-xr-x"), "{t}");
            assert!(t.contains("setuid"), "{t}");
            assert_ne!(v.note.as_deref(), Some(READING_PACKAGE));
        }

        #[test]
        fn autoview_on_a_deb_never_reads_the_data() {
            let tmp = crate::testing::tempdir();
            let path = write(tmp.path(), "demo.deb", &deb());
            let v = Viewer::open(path, LoadOptions::autoview()).unwrap();
            assert_eq!(v.mode, ViewMode::Rendered, "{:?}", v.note);
            assert!(!v.reading_table());
            assert!(v.pkg_task.is_none());
            // No md5sums: the list is for V.
            assert!(text(&v).contains("V reads it"), "{}", text(&v));
        }

        #[test]
        fn v_on_an_rpm_has_no_second_phase() {
            let tmp = crate::testing::tempdir();
            let rpm = testpkg::rpm(&[(1000, testpkg::Value::Str("demo"))], false);
            let path = write(tmp.path(), "demo.rpm", &rpm);
            let mut v = Viewer::open(path, LoadOptions::view(1 << 20)).unwrap();
            assert_eq!(v.mode, ViewMode::Rendered, "{:?}", v.note);
            assert!(text(&v).contains("demo"), "{}", text(&v));
            assert!(!v.reading_table());
            press(&mut v, KeyCode::Char('t'));
            assert_eq!(v.mode, ViewMode::Rendered, "no text source");
        }

        #[test]
        fn v_on_an_arch_package_is_a_report_not_a_tar() {
            let tmp = crate::testing::tempdir();
            let zst = testpkg::compress(&arch(), Codec::Zstd);
            let path = write(tmp.path(), "demo-1.0-1-x86_64.pkg.tar.zst", &zst);
            let mut v = Viewer::open(path, LoadOptions::view(1 << 20)).unwrap();
            assert_eq!(v.mode, ViewMode::Rendered, "{:?}", v.note);
            assert_ne!(v.note.as_deref(), Some(TAR_NOTE));
            assert!(v.reading_table(), "the tar is read from the file");
            wait(&mut v);
            let t = text(&v);
            assert!(t.contains("-rwsr-xr-x"), "{t}");
            assert_ne!(v.note.as_deref(), Some(TAR_NOTE));
            // A plain tar still says Alt+F5.
            let tar = write(tmp.path(), "x.tar", &testpkg::tar(&items()));
            let v = Viewer::open(tar, LoadOptions::view(1 << 20)).unwrap();
            assert_eq!(v.note.as_deref(), Some(TAR_NOTE));
        }

        #[test]
        fn esc_during_the_second_phase_keeps_the_first() {
            let tmp = crate::testing::tempdir();
            let path = write(tmp.path(), "demo.deb", &deb());
            let mut v = held(Duration::ZERO, || {
                Viewer::open(path.clone(), LoadOptions::view(1 << 20)).unwrap()
            });
            assert!(v.reading_table());
            assert_eq!(v.note.as_deref(), Some(READING_PACKAGE));
            press(&mut v, KeyCode::Esc);
            assert!(!v.reading_table());
            assert_eq!(v.mode, ViewMode::Rendered);
            let t = text(&v);
            assert!(t.contains("postinst"), "{t}");
            assert!(t.contains("stopped (Esc)"), "{t}");
            assert!(!t.contains("-rwsr-xr-x"), "{t}");
            assert_eq!(v.note.as_deref(), Some(PACKAGE_STOPPED));
            // One that does not answer in time is left behind.
            let mut v = held(Duration::from_secs(2), || {
                Viewer::open(path, LoadOptions::view(1 << 20)).unwrap()
            });
            press(&mut v, KeyCode::Esc);
            assert!(!v.reading_table());
            let t = text(&v);
            assert!(
                t.contains("postinst") && !t.contains("stopped (Esc)"),
                "{t}"
            );
            assert_eq!(v.note.as_deref(), Some(PACKAGE_STOPPED));
        }

        #[test]
        fn closing_the_viewer_stops_the_thread() {
            let tmp = crate::testing::tempdir();
            let path = write(tmp.path(), "demo.deb", &deb());
            let v = held(Duration::ZERO, || {
                Viewer::open(path, LoadOptions::view(1 << 20)).unwrap()
            });
            let stop = v.pkg_task.as_ref().unwrap().stop.0.clone();
            assert!(!stop.load(Ordering::Relaxed));
            drop(v);
            assert!(stop.load(Ordering::Relaxed));
        }

        #[test]
        fn a_broken_package_falls_back_to_hex() {
            let tmp = crate::testing::tempdir();
            let whole = deb();
            // Cut inside the header of the control member: after the magic
            // and the first member (60 + "2.0\n").
            let cut = 8 + 60 + 4 + 30;
            let path = write(tmp.path(), "broken.deb", &whole[..cut]);
            let v = Viewer::open(path, LoadOptions::view(1 << 20)).unwrap();
            assert_eq!(v.mode, ViewMode::Hex, "{:?}", v.note);
            assert!(v.md.is_none());
            assert_eq!(v.note.as_deref(), Some("ar header cut: showing the bytes"));
            assert!(!v.reading_table());
        }

        #[test]
        fn the_tail_keeps_the_place_in_the_bytes() {
            let tmp = crate::testing::tempdir();
            let big: &'static [u8] = Box::leak(vec![0u8; 64 << 10].into_boxed_slice());
            let data = [Item {
                path: "./usr/share/demo/big",
                mode: 0o644,
                user: "root",
                link: None,
                body: big,
            }];
            let bytes = testpkg::deb(&[("control", CONTROL)], &data, Codec::Gzip, Codec::None);
            let path = write(tmp.path(), "demo.deb", &bytes);
            let mut v = held(Duration::ZERO, || {
                Viewer::open(path, LoadOptions::view(1 << 20)).unwrap()
            });
            press(&mut v, KeyCode::Char('h'));
            assert_eq!(v.mode, ViewMode::Hex);
            let report_rows = v.md.as_ref().unwrap().row_count();
            let place = 3000;
            assert!(place > report_rows && place < v.line_count());
            v.top = place;
            // Let the thread go, and the tail arrive.
            v.pkg_task
                .as_ref()
                .unwrap()
                .stop
                .0
                .store(true, Ordering::Relaxed);
            wait(&mut v);
            assert!(text(&v).contains("stopped (Esc)"), "the tail arrived");
            assert_eq!(v.mode, ViewMode::Hex);
            assert_eq!(v.top, place);
        }

        #[test]
        fn where_v_reads_no_data_the_report_does_not_promise_it() {
            const NOT_HERE: &str = "the data part is not read here";
            // Bytes from elsewhere (an archive, a remote): not on this disk.
            let bytes = deb();
            let v = Viewer::from_file("demo.deb".into(), bytes.len() as u64, bytes.clone(), LOAD);
            assert!(!v.reading_table());
            let t = text(&v);
            assert!(t.contains(NOT_HERE) && !t.contains("V reads it"), "{t}");
            // A .deb inside another compression, on disk.
            let tmp = crate::testing::tempdir();
            let path = write(tmp.path(), "demo.deb.gz", &gz(&bytes));
            let v = Viewer::open(path, LoadOptions::view(1 << 20)).unwrap();
            assert_eq!(v.mode, ViewMode::Rendered, "{:?}", v.note);
            assert!(!v.reading_table());
            let t = text(&v);
            assert!(t.contains(NOT_HERE) && !t.contains("V reads it"), "{t}");
            // On disk, V reads it, and the line goes when the list comes.
            let path = write(tmp.path(), "demo.deb", &bytes);
            let mut v = Viewer::open(path, LoadOptions::view(1 << 20)).unwrap();
            assert!(text(&v).contains("V reads it"), "{}", text(&v));
            wait(&mut v);
            let t = text(&v);
            assert!(!t.contains("V reads it") && !t.contains(NOT_HERE), "{t}");
        }

        #[test]
        fn only_autoview_on_disk_promises_that_v_reads_more() {
            const PROMISE: &str = "V reads the whole package";
            const NOT_HERE: &str = "the rest of the package is not read here";
            // A control part bigger than what both read (1 MiB).
            let big: &'static [u8] = Box::leak(vec![b'z'; 2 << 20].into_boxed_slice());
            let bytes = testpkg::deb(
                &[("control", CONTROL), ("zz", big)],
                &items(),
                Codec::None,
                Codec::Gzip,
            );
            let tmp = crate::testing::tempdir();
            let path = write(tmp.path(), "demo.deb", &bytes);
            let v = Viewer::open(path.clone(), LoadOptions::autoview()).unwrap();
            let t = text(&v);
            assert!(t.contains(PROMISE) && !t.contains(NOT_HERE), "{t}");
            // V read as much: it does not promise itself more.
            let mut v = Viewer::open(path, LoadOptions::view(1 << 20)).unwrap();
            wait(&mut v);
            let t = text(&v);
            assert!(t.contains(NOT_HERE) && !t.contains(PROMISE), "{t}");
            // Nor Autoview on bytes from elsewhere.
            let mut cut = bytes.clone();
            cut.truncate(1 << 20);
            let mut load = LoadOptions::autoview();
            load.limits.output = 1 << 20;
            let v = Viewer::from_file("demo.deb".into(), bytes.len() as u64, cut, load);
            let t = text(&v);
            assert!(t.contains(NOT_HERE) && !t.contains(PROMISE), "{t}");
        }

        #[test]
        fn the_reading_note_gives_back_the_note_it_covered() {
            let tmp = crate::testing::tempdir();
            let path = write(tmp.path(), "demo.deb", &deb());
            let mut v = held(Duration::ZERO, || {
                Viewer::open(path, LoadOptions::view(1 << 20)).unwrap()
            });
            assert_eq!(v.note.as_deref(), Some(READING_PACKAGE));
            // As if the file had come with a note of its own.
            v.pkg_task.as_mut().unwrap().kept_note = Some("earlier note".into());
            v.pkg_task
                .as_ref()
                .unwrap()
                .stop
                .0
                .store(true, Ordering::Relaxed);
            wait(&mut v);
            assert_eq!(v.note.as_deref(), Some("earlier note"));
        }

        #[test]
        fn starting_the_reading_keeps_the_note_there_was() {
            let tmp = crate::testing::tempdir();
            let path = write(tmp.path(), "demo.deb", &deb());
            let mut v = held(Duration::ZERO, || {
                Viewer::open(path, LoadOptions::view(1 << 20)).unwrap()
            });
            v.pkg_task = None;
            v.note = Some("earlier note".into());
            held(Duration::ZERO, || v.start_pkg_tail());
            assert_eq!(v.note.as_deref(), Some(READING_PACKAGE));
            assert_eq!(
                v.pkg_task.as_ref().unwrap().kept_note.as_deref(),
                Some("earlier note")
            );
        }

        #[test]
        fn reloading_reads_the_files_again() {
            let tmp = crate::testing::tempdir();
            let path = write(tmp.path(), "demo.deb", &deb());
            let mut v = held(Duration::ZERO, || {
                Viewer::open(path, LoadOptions::view(1 << 20)).unwrap()
            });
            assert!(v.reading_table());
            v.reload().unwrap();
            assert_eq!(v.note.as_deref(), Some(READING_PACKAGE));
            wait(&mut v);
            assert!(text(&v).contains("-rwsr-xr-x"), "{}", text(&v));
        }

        #[test]
        fn a_big_deb_is_a_report_not_a_window() {
            // The head holds the first member, which tells a package.
            text_window::TEST_SIZES.set(Some((64, 100)));
            let tmp = crate::testing::tempdir();
            let path = write(tmp.path(), "demo.deb", &deb());
            let load = LoadOptions {
                in_background: true,
                ..LoadOptions::view(1 << 20)
            };
            let mut v = Viewer::open(path, load).unwrap();
            text_window::TEST_SIZES.set(None);
            assert!(!v.windowed());
            assert_eq!(v.mode, ViewMode::Rendered, "{:?}", v.note);
            wait(&mut v);
            assert!(text(&v).contains("-rwsr-xr-x"), "{}", text(&v));
        }
    }

    #[test]
    fn dump_mode_shows_eight_digit_offset_64_bytes_and_cycles_codepages() {
        let mut data = vec![b'A'; 64];
        data[0] = 0x00;
        data[1] = 0x80; // Ç in CP437/CP850, € in 1252, Ђ in 1251, ─ in KOI8-R
        data[63] = b'Z';
        data.push(0x00);
        data.push(b'B');
        data.push(0xE0); // α in CP437, Ó in CP850, à in 1252, а in 1251, Ю in KOI8-R

        let mut v = viewer(&data);
        assert_eq!(v.mode, ViewMode::Hex);
        press(&mut v, KeyCode::Char('d'));
        assert_eq!(v.mode, ViewMode::Dump);
        assert_eq!(v.charset(), Charset::Cp437);
        assert_eq!(v.line_count(), 2);

        let lines = v.visible_lines(5);
        assert_eq!(lines.len(), 2);
        assert!(lines[0].starts_with("00000000  ·Ç"));
        assert_eq!(lines[0].chars().count(), 8 + 2 + 64);
        assert!(lines[0].ends_with('Z'));
        assert_eq!(lines[1], "00000040  ·Bα");

        // Codepage cycling in Dump mode: CP437 -> CP850 -> Windows-1252 -> Windows-1251 -> KOI8-R -> CP437.
        let expected = [
            (Charset::Cp850, "00000040  ·BÓ"),
            (Charset::Cp1252, "00000040  ·Bà"),
            (Charset::Cp1251, "00000040  ·Bа"),
            (Charset::Koi8R, "00000040  ·BЮ"),
            (Charset::Cp437, "00000040  ·Bα"),
        ];
        for (cs, row1) in expected {
            press(&mut v, KeyCode::Char('o'));
            assert_eq!(v.charset(), cs);
            assert_eq!(v.visible_lines(5)[1], row1);
        }

        // H leaves Dump to the runs of text and then to Hex; D toggles back
        // to Hex for binary data.
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(v.mode, ViewMode::Strings);
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(v.mode, ViewMode::Hex);
        press(&mut v, KeyCode::Char('d'));
        assert_eq!(v.mode, ViewMode::Dump);
        press(&mut v, KeyCode::Char('d'));
        assert_eq!(v.mode, ViewMode::Hex);
    }

    #[test]
    fn dump_mode_search_and_goto_use_64_byte_rows() {
        let mut data = vec![b'.'; 200];
        data[130..134].copy_from_slice(b"FIND");
        let mut v = viewer(&data);
        v.page = 2;
        press(&mut v, KeyCode::Char('d'));
        assert_eq!(v.mode, ViewMode::Dump);
        assert_eq!(v.line_count(), 4);

        let pat = Pattern::new(&SearchSpec::new("FIND")).unwrap();
        assert!(v.search(&pat, true, SearchFrom::Edge));
        assert_eq!(v.hit.unwrap().line, 130 / DUMP_WIDTH);
        assert_eq!(v.hit.unwrap().start, 130);

        v.goto_line(0x80);
        assert_eq!(v.top, 2);
    }

    #[test]
    fn a_regex_searches_the_bytes_in_hex() {
        let mut data: Vec<u8> = vec![0; 200];
        data[40..47].copy_from_slice(b"INV-123");
        data[130..140].copy_from_slice(b"inv-456789");
        let mut v = viewer(&data);
        assert_eq!(v.mode, ViewMode::Hex);
        let pat = Pattern::new(&SearchSpec {
            regex: true,
            ..SearchSpec::new(r"inv-\d+")
        })
        .unwrap();
        assert!(v.search(&pat, true, SearchFrom::Edge));
        let hit = v.hit.unwrap();
        assert_eq!((hit.line, hit.start, hit.end), (2, 40, 47));
        assert!(v.search_next(&pat, true));
        let hit = v.hit.unwrap();
        assert_eq!((hit.start, hit.end), (130, 140), "as long as it matched");
        assert!(v.search_next(&pat, false));
        assert_eq!(v.hit.unwrap().start, 40);
    }

    #[test]
    fn dump_offsets_past_16_mib_keep_the_column() {
        // A windowed file has no size limit: past 0xFFFFFF the offset still
        // takes eight digits, so the bytes start in the same column.
        assert_eq!(dump_bytes(b"A", 0xFF_FFC0, Charset::Cp437), "00FFFFC0  A");
        assert_eq!(dump_bytes(b"A", 0x100_0000, Charset::Cp437), "01000000  A");
    }

    #[test]
    fn h_after_the_dump_shows_the_runs_of_text_of_a_binary_file() {
        let mut data = vec![0u8; 0x40];
        data.extend_from_slice(b"/lib64/ld-linux.so.2\0\0\x01version 1.2\0\xffab\0");
        data.resize(0x200, 0);
        data.extend_from_slice(b"Usage: tool [FILE]\0");
        // Bytes after it, so that hex can have that row at the top.
        data.resize(0x400, 0);
        let mut v = viewer(&data);
        v.page = 10;
        assert_eq!(v.mode, ViewMode::Hex);
        press(&mut v, KeyCode::Char('h'));
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(v.mode, ViewMode::Strings);
        assert_eq!(v.note.as_deref(), Some("3 runs of text"));
        assert_eq!(
            v.visible_lines(10),
            [
                "00000040   /lib64/ld-linux.so.2",
                "00000057   version 1.2",
                "00000200   Usage: tool [FILE]"
            ]
        );
        // A search looks at the runs, and again goes on to the next.
        assert!(v.search(&pat("usage"), true, SearchFrom::Edge));
        assert_eq!(
            v.hit.map(|h| (h.mode, h.line)),
            Some((ViewMode::Strings, 2))
        );
        assert!(v.search(&pat("l"), true, SearchFrom::Edge));
        assert_eq!(v.hit.map(|h| h.line), Some(0));
        assert!(v.search_next(&pat("l"), true));
        assert_eq!(v.hit.map(|h| h.line), Some(2));
        assert!(!v.search(&pat("absent"), true, SearchFrom::Edge));
        // An offset goes to the run that holds it, or the first after it.
        v.goto_line(0x5a);
        assert_eq!((v.top, v.note.as_deref()), (1, Some("Offset 5A")));
        v.goto_line(0x100);
        assert_eq!(v.top, 2);
        // H goes back to hex, at the byte the run on top starts at.
        press(&mut v, KeyCode::Char('h'));
        assert_eq!((v.mode, v.top), (ViewMode::Hex, 0x200 / HEX_WIDTH));
        // A file with no run says so, and a file of text has no such step.
        let mut none = viewer(&[0u8, 1, 2, 255, 0, 3].repeat(40));
        press(&mut none, KeyCode::Char('h'));
        press(&mut none, KeyCode::Char('h'));
        assert_eq!(none.mode, ViewMode::Strings);
        assert_eq!(
            none.note.as_deref(),
            Some("No run of 4 characters or more in this file")
        );
        let mut text = viewer(b"just text\n");
        let modes: Vec<ViewMode> = (0..3)
            .map(|_| {
                press(&mut text, KeyCode::Char('h'));
                text.mode
            })
            .collect();
        assert_eq!(modes, [ViewMode::Hex, ViewMode::Dump, ViewMode::Text]);
    }

    #[test]
    fn hex_and_dump_keep_the_offset_at_the_top() {
        let data: Vec<u8> = (0..=255u8).cycle().take(4096).collect();
        let mut v = viewer(&data);
        assert_eq!(v.mode, ViewMode::Hex);
        v.top = 0x830 / HEX_WIDTH;
        press(&mut v, KeyCode::Char('d'));
        assert_eq!((v.mode, v.top), (ViewMode::Dump, 0x800 / DUMP_WIDTH));
        // The runs of text: the bytes 0x20 to 0x7e of each 256, so the first
        // at or after 0x800 starts at 0x820, and hex comes back there.
        press(&mut v, KeyCode::Char('h'));
        assert_eq!((v.mode, v.top), (ViewMode::Strings, 8));
        let row = v.visible_lines(1);
        assert!(row[0].starts_with("00000820   "), "{row:?}");
        press(&mut v, KeyCode::Char('h'));
        assert_eq!((v.mode, v.top), (ViewMode::Hex, 0x820 / HEX_WIDTH));
        v.top = 0x800 / HEX_WIDTH;
        press(&mut v, KeyCode::Char('d'));
        press(&mut v, KeyCode::Char('d'));
        assert_eq!((v.mode, v.top), (ViewMode::Hex, 0x800 / HEX_WIDTH));
    }

    /// Waits for the image being decoded.
    fn wait_image(v: &mut Viewer) {
        let started = std::time::Instant::now();
        while v.reading_table() {
            v.poll_table();
            std::thread::sleep(Duration::from_millis(2));
            assert!(
                started.elapsed() < Duration::from_secs(60),
                "still decoding"
            );
        }
    }

    fn two_colors(x: u32, _: u32) -> [u8; 4] {
        if x < 4 {
            [255, 0, 0, 255]
        } else {
            [0, 0, 255, 255]
        }
    }

    #[test]
    fn v_shows_an_image_as_a_picture_once_it_is_decoded() {
        use super::image::Format;
        let tmp = crate::testing::tempdir();
        // The name says nothing: the first bytes do.
        let path = tmp.path().join("notes.txt");
        let data = image::tests::encoded(Format::Png, 8, 6, two_colors);
        std::fs::write(&path, &data).unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.page = 10;
        // Its bytes while it is decoded, and the note says so.
        assert_eq!(v.mode, ViewMode::Hex);
        assert!(v.reading_table());
        assert_eq!(v.note.as_deref(), Some(READING_IMAGE));
        wait_image(&mut v);
        assert_eq!(v.mode, ViewMode::Image);
        assert_eq!(v.note, None);
        assert_eq!(v.image_info().unwrap().describe(), "PNG 8 x 6, RGBA");
        assert!(v.picture().is_some());
        assert_eq!(v.line_count(), 0);

        let offered = |v: &Viewer| {
            v.other_views()
                .iter()
                .map(|o| o.word.to_string())
                .collect::<Vec<_>>()
                .join(" ")
        };
        assert_eq!(offered(&v), "Hex Dump");
        // H goes round: the bytes, the dump, the runs of text, the picture.
        let mut modes = Vec::new();
        for _ in 0..4 {
            press(&mut v, KeyCode::Char('h'));
            modes.push(v.mode);
        }
        assert_eq!(
            modes,
            [
                ViewMode::Hex,
                ViewMode::Dump,
                ViewMode::Strings,
                ViewMode::Image
            ]
        );
        // A picture has no text.
        press(&mut v, KeyCode::Char('t'));
        assert_eq!(v.mode, ViewMode::Image);
        assert_eq!(
            v.note.as_deref(),
            Some("A picture has no text: H shows its bytes")
        );
        // From the bytes, T goes back to it, and the menu says so.
        press(&mut v, KeyCode::Char('h'));
        // The runs of text are named among the views of the bytes.
        assert_eq!(offered(&v), "picTure Dump Strings");
        press(&mut v, KeyCode::Char('t'));
        assert_eq!(v.mode, ViewMode::Image);
        // D and back.
        press(&mut v, KeyCode::Char('d'));
        assert_eq!(v.mode, ViewMode::Dump);
        press(&mut v, KeyCode::Char('d'));
        assert_eq!(v.mode, ViewMode::Image);
        // Nothing in a picture for the line filter or a search.
        press(&mut v, KeyCode::Char('&'));
        assert_eq!(v.note.as_deref(), Some("A picture has no lines to filter"));
        assert!(v.batch_source().is_err());
    }

    #[test]
    fn an_image_from_bytes_and_one_that_is_compressed_are_decoded_too() {
        use super::image::Format;
        // An entry of an archive: bytes, with no file on disk.
        let data = image::tests::encoded(Format::Jpeg, 8, 6, two_colors);
        let n = data.len() as u64;
        let mut v = Viewer::from_file("in.zip/photo.jpg".into(), n, data.clone(), LOAD);
        wait_image(&mut v);
        assert_eq!(v.mode, ViewMode::Image);
        assert_eq!(v.image_info().unwrap().format, Format::Jpeg);
        // Through gzip: what is inside is the image.
        let gz = crate::decompress::test_util::gz(&data);
        let mut v = from_gz("photo.jpg.gz", gz, LOAD);
        wait_image(&mut v);
        assert_eq!(v.mode, ViewMode::Image);
    }

    /// A book with five images on its only chapter, far enough apart for
    /// each to have a page of its own: a PNG, a JPEG, one on the internet,
    /// a part that is text, and a GIF.
    fn book_with_pictures(dir: &Path) -> PathBuf {
        use super::image::Format;
        let png = image::tests::encoded(Format::Png, 8, 6, two_colors);
        let jpeg = image::tests::encoded(Format::Jpeg, 10, 4, two_colors);
        let gif = image::tests::encoded(Format::Gif, 5, 5, two_colors);
        let gap = "<p>Words of the book.</p>".repeat(40);
        let body = format!(
            r#"<p>First <img src="../Images/a.png"/></p>{gap}
<p><img src="../Images/b.jpg"/></p>
<p><img src="https://t.example/c.png"/></p>
<p><img src="../Images/notes.txt"/></p>
<p><img src="../Images/e.gif"/></p>"#
        );
        let book = epub::test_books::picture_book(
            &body,
            &[
                ("OEBPS/Images/a.png", &png),
                ("OEBPS/Images/b.jpg", &jpeg),
                ("OEBPS/Images/notes.txt", b"<svg>not for here</svg>"),
                ("OEBPS/Images/e.gif", &gif),
            ],
        );
        let path = dir.join("book.epub");
        std::fs::write(&path, book).unwrap();
        path
    }

    #[test]
    fn a_opens_the_image_of_the_page_of_a_book_and_esc_goes_back_to_it() {
        use super::image::Format;
        let tmp = crate::testing::tempdir();
        let mut v = Viewer::open(book_with_pictures(tmp.path()), LOAD).unwrap();
        v.page = 12;
        v.width = 100;
        assert!(v.reading());
        // The title page has no image.
        press(&mut v, KeyCode::Char('a'));
        assert_eq!(v.note.as_deref(), Some("No pictures on this page"));
        assert!(!v.reading_table());
        // The chapter starts with one.
        press(&mut v, KeyCode::Char(']'));
        let top = v.top;
        assert_eq!(press(&mut v, KeyCode::Char('A')), Action::None);
        assert!(v.reading(), "the book stays while the image is read");
        assert_eq!(v.note.as_deref(), Some(READING_IMAGE));
        wait_image(&mut v);
        assert_eq!(v.mode, ViewMode::Image);
        assert_eq!(v.book_picture(), Some((1, 5, "OEBPS/Images/a.png")));
        let info = v.image_info().unwrap();
        assert_eq!((info.format, info.width, info.height), (Format::Png, 8, 6));
        assert_eq!(v.note, None);
        // The views of the file are the book's, not the image's.
        for key in ['h', 'd', 'e', 't', 'i', 'q', 'r', 'a'] {
            assert_eq!(press(&mut v, KeyCode::Char(key)), Action::None, "{key}");
            assert_eq!(v.mode, ViewMode::Image, "{key}");
            assert_eq!(v.note.as_deref(), Some("Esc goes back to the book"));
        }
        // Esc goes back to the book, where it was, and closes nothing.
        assert_eq!(press(&mut v, KeyCode::Esc), Action::None);
        assert_eq!(v.mode, ViewMode::Rendered);
        assert!(v.reading());
        assert_eq!(v.top, top);
        assert!(v.picture().is_none() && v.book_picture().is_none());
        assert_eq!(v.note, None);
        // And then Esc closes the viewer, as before.
        assert_eq!(press(&mut v, KeyCode::Esc), Action::Close);
    }

    #[test]
    fn brackets_walk_the_images_of_a_book_past_those_that_cannot_be_shown() {
        use super::image::Format;
        let tmp = crate::testing::tempdir();
        let mut v = Viewer::open(book_with_pictures(tmp.path()), LOAD).unwrap();
        v.page = 12;
        v.width = 100;
        press(&mut v, KeyCode::Char(']'));
        let top = v.top;
        press(&mut v, KeyCode::Char('a'));
        wait_image(&mut v);
        let format = |v: &Viewer| v.image_info().map(|i| i.format);
        // ] to the JPEG; Space as ], past the one on the internet and the
        // part that is no image, to the GIF.
        press(&mut v, KeyCode::Char(']'));
        wait_image(&mut v);
        assert_eq!(v.book_picture(), Some((2, 5, "OEBPS/Images/b.jpg")));
        assert_eq!(format(&v), Some(Format::Jpeg));
        press(&mut v, KeyCode::Char(' '));
        wait_image(&mut v);
        assert_eq!(v.book_picture(), Some((5, 5, "OEBPS/Images/e.gif")));
        assert_eq!(format(&v), Some(Format::Gif));
        // The last one: it stays.
        press(&mut v, KeyCode::Char(']'));
        assert!(!v.reading_table());
        assert_eq!(v.note.as_deref(), Some("The last picture of the book"));
        assert_eq!(v.book_picture().map(|b| b.0), Some(5));
        // [ back, past the same two, and to the first.
        press(&mut v, KeyCode::Char('['));
        wait_image(&mut v);
        assert_eq!(v.book_picture().map(|b| b.0), Some(2));
        press(&mut v, KeyCode::Char('['));
        wait_image(&mut v);
        assert_eq!(v.book_picture().map(|b| b.0), Some(1));
        press(&mut v, KeyCode::Char('['));
        assert_eq!(v.note.as_deref(), Some("The first picture of the book"));
        // Esc: the book where A was pressed, however far the images went.
        press(&mut v, KeyCode::Esc);
        assert_eq!((v.mode, v.top), (ViewMode::Rendered, top));
    }

    #[test]
    fn an_image_of_a_book_that_cannot_be_shown_leaves_the_book_and_says_why() {
        let tmp = crate::testing::tempdir();
        let png = image::tests::encoded(super::image::Format::Png, 4, 4, two_colors);
        let cases = [
            (
                r#"<img src="https://t.example/p.png"/>"#,
                "This picture is on the internet: not fetched",
            ),
            (
                r#"<img src="data:image/png;base64,AAAA"/>"#,
                "This picture is inside the page: not shown",
            ),
            (
                r#"<img src="file:///etc/passwd"/>"#,
                "The book has no such picture",
            ),
            (
                r#"<img src="../../../../etc/passwd"/>"#,
                "The book has no such picture",
            ),
            (
                r#"<img src="../Images/gone.png"/>"#,
                "The book has no such picture",
            ),
            (
                r#"<img src="../Images/drawing.svg"/>"#,
                "Not a picture Xylem reads: SVG",
            ),
            (
                r#"<img src="../Images/text.png"/>"#,
                "Not a picture Xylem reads",
            ),
            (r#"<img src="../Images/cut.png"/>"#, ""),
        ];
        for (n, (img, why)) in cases.iter().enumerate() {
            let book = epub::test_books::picture_book(
                &format!("<p>{img}</p>"),
                &[
                    ("OEBPS/Images/drawing.svg", b"<?xml version='1.0'?><SVG/>"),
                    ("OEBPS/Images/text.png", b"only words"),
                    ("OEBPS/Images/cut.png", &png[..png.len() / 2]),
                ],
            );
            let path = tmp.path().join(format!("b{n}.epub"));
            std::fs::write(&path, book).unwrap();
            let mut v = Viewer::open(path, LOAD).unwrap();
            v.page = 12;
            v.width = 100;
            press(&mut v, KeyCode::Char(']'));
            press(&mut v, KeyCode::Char('a'));
            wait_image(&mut v);
            assert_eq!(v.mode, ViewMode::Rendered, "{img}");
            assert!(v.reading() && v.book_picture().is_none(), "{img}");
            let note = v.note.clone().unwrap_or_default();
            if why.is_empty() {
                // A damaged image: what its reader says.
                assert!(!note.is_empty() && note != READING_IMAGE, "{note}");
            } else {
                assert_eq!(note, *why, "{img}");
            }
        }
    }

    #[test]
    fn a_mobipocket_book_opens_as_a_book_with_its_chapters_and_its_image() {
        use super::image::Format;
        let tmp = crate::testing::tempdir();
        let book = epub::mobi::test_books::book2();
        let path = tmp.path().join("book.mobi");
        std::fs::write(&path, &book).unwrap();
        for from_file in [true, false] {
            let mut v = if from_file {
                Viewer::open(path.clone(), LOAD).unwrap()
            } else {
                Viewer::from_file(
                    "in.zip/book.mobi".into(),
                    book.len() as u64,
                    book.clone(),
                    LOAD,
                )
            };
            v.page = 12;
            v.width = 100;
            assert!(v.reading(), "{:?}", v.note);
            assert_eq!(v.reader.as_ref().unwrap().chapters.len(), 4);
            press(&mut v, KeyCode::Char(']'));
            press(&mut v, KeyCode::Char(']'));
            assert_eq!(
                v.chapter_position().as_deref(),
                Some("chapter 2 of 4: The First")
            );
            press(&mut v, KeyCode::Char('a'));
            wait_image(&mut v);
            assert_eq!(v.mode, ViewMode::Image, "{:?}", v.note);
            assert_eq!(v.book_picture().map(|b| (b.0, b.1)), Some((1, 1)));
            assert_eq!(v.image_info().unwrap().format, Format::Png);
            press(&mut v, KeyCode::Esc);
            assert!(v.reading());
            // It has no text of its own to show: H goes to the bytes.
            assert!(v.no_source());
        }
        // Where the terminal draws, it opens in pages, as an EPUB does.
        BOOK_PAGES.set(true);
        let mut v = Viewer::open(path.clone(), LOAD).unwrap();
        BOOK_PAGES.set(false);
        v.page = 20;
        v.width = 80;
        wait_comic(&mut v);
        assert!(
            v.is_book_pages() && v.mode == ViewMode::Image,
            "{:?}",
            v.note
        );
        assert_eq!(v.comic.as_ref().map(comic::Comic::len), Some(4));
        press(&mut v, KeyCode::Char('t'));
        assert_eq!(v.mode, ViewMode::Rendered);
        // A Palm database that is not a book is not read as one.
        let mut other = book.clone();
        other[60..68].copy_from_slice(b"applDATA");
        let v = Viewer::from_file("x.prc".into(), other.len() as u64, other, LOAD);
        assert!(!v.epub);
    }

    #[test]
    fn a_opens_the_image_embedded_in_a_fictionbook() {
        use super::image::Format;
        let tmp = crate::testing::tempdir();
        let png = image::tests::encoded(Format::Png, 8, 6, two_colors);
        let body = r##"<section><title><p>One</p></title>
<p>Text.</p><image l:href="#pic.png"/><image l:href="#cover.jpg"/>
</section>"##;
        let binary = format!(
            r#"<binary id="pic.png" content-type="image/png">{}</binary></FictionBook>"#,
            data_encoding::BASE64.encode(&png)
        );
        let book = epub::fb2::test_books::fb2(epub::fb2::test_books::DESCRIPTION, body, "")
            .replace("</FictionBook>", &binary);
        let path = tmp.path().join("book.fb2");
        std::fs::write(&path, &book).unwrap();
        for from_file in [true, false] {
            let mut v = if from_file {
                Viewer::open(path.clone(), LOAD).unwrap()
            } else {
                let data = book.clone().into_bytes();
                Viewer::from_file("in.zip/book.fb2".into(), data.len() as u64, data, LOAD)
            };
            v.page = 12;
            v.width = 100;
            assert!(v.reading());
            press(&mut v, KeyCode::Char(']'));
            press(&mut v, KeyCode::Char('a'));
            wait_image(&mut v);
            assert_eq!(v.mode, ViewMode::Image, "{:?}", v.note);
            assert_eq!(v.book_picture(), Some((1, 2, "pic.png")));
            assert_eq!(v.image_info().unwrap().format, Format::Png);
            // The cover of the fixture is the start of a JPEG and no more.
            press(&mut v, KeyCode::Char(']'));
            wait_image(&mut v);
            assert_eq!(v.book_picture().map(|b| b.0), Some(1), "it stays");
            assert!(v.note.is_some());
            press(&mut v, KeyCode::Esc);
            assert!(v.reading());
        }
    }

    /// A book with a small image inside a sentence, one whose header says
    /// it is small and whose pixels are missing, and one too tall for a line.
    fn book_with_small_pictures(dir: &Path) -> PathBuf {
        use super::image::Format;
        let eq = image::tests::encoded(Format::Png, 13, 30, two_colors);
        let tall = image::tests::encoded(Format::Png, 60, 90, two_colors);
        let body = r#"<p>The inverse <img src="../Images/eq.png"/> of a number
<img src="../Images/cut.png"/> shown <img src="../Images/tall.png"/> here.</p>"#;
        let book = epub::test_books::picture_book(
            body,
            &[
                ("OEBPS/Images/eq.png", &eq),
                ("OEBPS/Images/cut.png", &eq[..eq.len() - 30]),
                ("OEBPS/Images/tall.png", &tall),
            ],
        );
        let path = dir.join("small.epub");
        std::fs::write(&path, book).unwrap();
        path
    }

    fn wait_inline(v: &mut Viewer) {
        let started = std::time::Instant::now();
        while v.table_busy() {
            v.poll_table();
            std::thread::sleep(Duration::from_millis(2));
            assert!(
                started.elapsed() < Duration::from_secs(60),
                "still decoding"
            );
        }
    }

    #[test]
    fn the_small_images_of_a_book_are_read_for_their_place_in_the_line() {
        let tmp = crate::testing::tempdir();
        let path = book_with_small_pictures(tmp.path());
        crate::graphics::on_for_test((9, 22));
        let mut v = Viewer::open(path.clone(), LOAD).unwrap();
        v.page = 12;
        v.width = 100;
        press(&mut v, KeyCode::Char(']'));
        v.styled(12);
        // Two images have cells in the line.
        let on_screen: Vec<PagePicture> = v
            .pictures_on_screen()
            .into_iter()
            .filter(|p| p.rows == 1)
            .collect();
        let places: Vec<(u16, usize)> = on_screen.iter().map(|p| (p.cols, p.index)).collect();
        assert_eq!(places, [(2, 0), (2, 1)]);
        let (row, col) = (on_screen[0].row, on_screen[0].col);
        let text: String = v.styled(12)[row]
            .segments
            .iter()
            .map(|s| s.0.as_str())
            .collect();
        let before: String = text.chars().take(col).collect();
        assert!(before.ends_with("The inverse "), "{before:?}");
        // The tall one is a figure, with rows of its own under the words.
        assert!(!text.contains("tall.png"), "{text}");
        assert_eq!(v.md.as_ref().unwrap().figures_placed().len(), 1);
        // Not decoded yet: asked for, and they arrive by themselves.
        assert!(v.page_picture(0, (2, 1)).is_none() && v.page_picture(1, (2, 1)).is_none());
        assert!(v.table_busy());
        wait_inline(&mut v);
        let picture = v.page_picture(0, (2, 1)).expect("decoded");
        // Two cells of 9 by 22 pixels, whole.
        assert_eq!(picture.size, (18, 22));
        assert_eq!(picture.rgba.len(), 18 * 22 * 4);
        assert_ne!(picture.key, 0);
        // The one with no pixels never comes, and is not asked for again.
        assert!(v.page_picture(1, (2, 1)).is_none());
        assert!(!v.table_busy());
        // A still opens the image by itself.
        press(&mut v, KeyCode::Char('a'));
        wait_image(&mut v);
        assert_eq!(v.book_picture(), Some((1, 3, "OEBPS/Images/eq.png")));
        assert!(v.pictures_on_screen().is_empty(), "the image alone");
        press(&mut v, KeyCode::Esc);
        // Back in the book: the two of the line and the figure.
        assert_eq!(v.pictures_on_screen().len(), 3);
        // In the report every image is a line of text.
        press(&mut v, KeyCode::Char('i'));
        assert!(v.pictures_on_screen().is_empty());
    }

    #[test]
    fn the_small_images_of_a_fictionbook_are_read_for_their_place_in_the_line() {
        use super::image::Format;
        let tmp = crate::testing::tempdir();
        let small = image::tests::encoded(Format::Png, 13, 30, |_, _| [0, 0, 0, 255]);
        let figure = image::tests::encoded(Format::Png, 180, 220, two_colors);
        let body = r##"<section><title><p>One</p></title>
<p>The inverse <image l:href="#eq.png"/> of a number.</p>
<image l:href="#fig.png"/><p>After.</p></section>"##;
        let binaries = format!(
            r#"<binary id="eq.png" content-type="image/png">{}</binary><binary id="fig.png" content-type="image/png">{}</binary></FictionBook>"#,
            data_encoding::BASE64.encode(&small),
            data_encoding::BASE64.encode(&figure)
        );
        let book = epub::fb2::test_books::fb2(epub::fb2::test_books::DESCRIPTION, body, "")
            .replace("</FictionBook>", &binaries);
        let path = tmp.path().join("pictures.fb2");
        std::fs::write(&path, &book).unwrap();
        crate::graphics::on_for_test((9, 22));
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.page = 12;
        v.width = 100;
        press(&mut v, KeyCode::Char(']'));
        v.styled(12);
        let inline: Vec<PagePicture> = v
            .pictures_on_screen()
            .into_iter()
            .filter(|p| p.rows == 1)
            .collect();
        assert_eq!(inline.len(), 1, "{:?}", v.note);
        assert_eq!(v.md.as_ref().unwrap().figures_placed().len(), 1);
        let (index, cells) = (inline[0].index, (inline[0].cols, 1));
        // Asked for when drawn, and it arrives by itself.
        assert!(v.page_picture(index, cells).is_none());
        wait_inline(&mut v);
        assert!(
            v.page_picture(index, cells).is_some(),
            "decoded from the embedded file: {:?}",
            v.note
        );
    }

    #[test]
    fn with_reader_pictures_off_a_book_has_no_pictures_in_its_lines() {
        let tmp = crate::testing::tempdir();
        let path = book_with_small_pictures(tmp.path());
        crate::graphics::on_for_test((9, 22));
        let load = LoadOptions {
            reader: reader::ReaderOptions {
                pictures: false,
                ..reader::ReaderOptions::DEFAULT
            },
            ..LOAD
        };
        let mut v = Viewer::open(path, load).unwrap();
        v.page = 12;
        v.width = 100;
        press(&mut v, KeyCode::Char(']'));
        v.styled(12);
        // Every image is a line of text, as without the terminal's graphics.
        assert!(v.pictures_on_screen().is_empty());
        assert!(v.md.as_ref().unwrap().figures_placed().is_empty());
        // A still opens the image by itself.
        press(&mut v, KeyCode::Char('a'));
        wait_image(&mut v);
        assert!(v.book_picture().is_some());
    }

    #[test]
    fn a_figure_of_a_book_shows_the_rows_of_it_that_are_on_the_screen() {
        use super::image::Format;
        let tmp = crate::testing::tempdir();
        let figure = image::tests::encoded(Format::Png, 180, 220, two_colors);
        let book = epub::test_books::picture_book(
            r#"<p>Before.</p><p><img src="../Images/f.png"/></p><p>After.</p>"#,
            &[("OEBPS/Images/f.png", &figure)],
        );
        let path = tmp.path().join("figure.epub");
        std::fs::write(&path, book).unwrap();
        crate::graphics::on_for_test((9, 22));
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.page = 12;
        v.width = 100;
        v.styled(12);
        let placed = v.md.as_ref().unwrap().figures_placed()[0].clone();
        assert_eq!((placed.cols, placed.rows), (22, 11));
        // Whole on the screen: its first row at the top.
        v.top = placed.row;
        v.styled(12);
        let on = v.pictures_on_screen();
        assert_eq!(on.len(), 1);
        let margin = v.doc_margin();
        assert_eq!(
            on[0],
            PagePicture {
                index: 0,
                row: 0,
                col: margin + placed.col,
                cols: 22,
                rows: 11,
                first: 0,
                shown: 11,
            }
        );
        // Three rows down: its fourth row at the top, eight of them left.
        v.top = placed.row + 3;
        let on = v.pictures_on_screen();
        assert_eq!((on[0].row, on[0].first, on[0].shown), (0, 3, 8));
        // Coming in from below: its first two rows at the foot of the screen.
        v.top = placed.row - 10;
        let on = v.pictures_on_screen();
        assert_eq!((on[0].row, on[0].first, on[0].shown), (10, 0, 2));
        // Past it, and before it: not on the screen.
        v.top = placed.row + 11;
        assert!(v.pictures_on_screen().is_empty());
        v.top = placed.row.saturating_sub(12);
        assert!(v.pictures_on_screen().is_empty());
        // Decoded for its cells: 22 by 11 of 9 by 22 pixels.
        v.top = placed.row;
        assert!(v.page_picture(0, (22, 11)).is_none());
        wait_inline(&mut v);
        let picture = v.page_picture(0, (22, 11)).expect("decoded");
        assert_eq!(picture.size, (198, 242));
        assert_eq!(picture.rgba.len(), 198 * 242 * 4);
        // Laid out again for other cells: read again for those.
        assert!(v.page_picture(0, (11, 6)).is_none());
        wait_inline(&mut v);
        assert_eq!(v.page_picture(0, (11, 6)).unwrap().size, (99, 132));
        // A opens it alone, as before.
        press(&mut v, KeyCode::Char('a'));
        wait_image(&mut v);
        assert_eq!(v.book_picture(), Some((1, 1, "OEBPS/Images/f.png")));
    }

    #[test]
    fn a_large_epub_opens_as_a_book_with_v_and_not_as_a_window_over_its_bytes() {
        let tmp = crate::testing::tempdir();
        // Bytes that do not compress, to make the file larger than a window.
        let mut junk = vec![0u8; 300_000];
        let mut x = 12345u32;
        for b in &mut junk {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            *b = (x >> 24) as u8;
        }
        let book = epub::test_books::picture_book("<p>Words.</p>", &[("OEBPS/junk.bin", &junk)]);
        let path = tmp.path().join("large.epub");
        std::fs::write(&path, &book).unwrap();
        text_window::TEST_SIZES.set(Some((100_000, 20_000)));
        let mut load = LOAD;
        load.in_background = true;
        let v = Viewer::open(path.clone(), load).unwrap();
        // Another file of that size is a window over its text.
        let other = tmp.path().join("large.txt");
        std::fs::write(&other, &book).unwrap();
        let w = Viewer::open(other, load).unwrap();
        text_window::TEST_SIZES.set(None);
        assert!(w.windowed());
        assert!(!v.windowed());
        assert_eq!(v.mode, ViewMode::Rendered, "{:?}", v.note);
        assert!(v.reading());
    }

    #[test]
    fn a_formula_inside_a_line_is_drawn_in_the_color_of_the_text() {
        use super::image::Format;
        let tmp = crate::testing::tempdir();
        // Black on white, as the formulas of a book are; a photo; and a
        // formula too tall for a line, which is a figure.
        let ink = |x: u32, y: u32| {
            if (4..9).contains(&x) && (8..22).contains(&y) {
                [0, 0, 0, 255]
            } else {
                [255, 255, 255, 255]
            }
        };
        let eq = image::tests::encoded(Format::Png, 13, 30, ink);
        let photo = image::tests::encoded(Format::Png, 13, 30, |x, y| {
            [200, (x * 9) as u8, (y * 5) as u8, 255]
        });
        let tall = image::tests::encoded(Format::Png, 60, 90, ink);
        let book = epub::test_books::picture_book(
            r#"<p>The inverse <img src="../Images/eq.png"/> and <img src="../Images/photo.png"/>.</p>
<p><img src="../Images/tall.png"/></p>"#,
            &[
                ("OEBPS/Images/eq.png", &eq),
                ("OEBPS/Images/photo.png", &photo),
                ("OEBPS/Images/tall.png", &tall),
            ],
        );
        let path = tmp.path().join("ink.epub");
        std::fs::write(&path, book).unwrap();
        crate::graphics::on_for_test((9, 22));
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.page = 30;
        v.width = 100;
        press(&mut v, KeyCode::Char(']'));
        v.styled(30);
        let on = v.pictures_on_screen();
        assert_eq!(on.len(), 3);
        let figure = on.iter().find(|p| p.rows > 1).copied().unwrap();
        let read = |v: &mut Viewer, index: usize, cells: (u16, u16)| -> Vec<u8> {
            v.page_picture(index, cells);
            wait_inline(v);
            v.page_picture(index, cells).expect("decoded").rgba.clone()
        };
        let colors = |rgba: &[u8]| -> std::collections::BTreeSet<[u8; 3]> {
            rgba.as_chunks::<4>()
                .0
                .iter()
                .filter(|p| p[3] > 0)
                .map(|p| [p[0], p[1], p[2]])
                .collect()
        };
        // With no color of the text known, the formula is as it is: its
        // white ground and its black marks.
        let plain = read(&mut v, 0, (2, 1));
        assert!(colors(&plain).contains(&[255, 255, 255]));
        // With one, every pixel that shows is of that color, and the ground
        // shows none.
        v.set_picture_ink(Some([10, 200, 30]));
        let inked = read(&mut v, 0, (2, 1));
        assert_eq!(
            colors(&inked).into_iter().collect::<Vec<_>>(),
            [[10, 200, 30]]
        );
        assert!(
            inked.as_chunks::<4>().0.iter().any(|p| p[3] == 0)
                && inked.as_chunks::<4>().0.iter().any(|p| p[3] > 200)
        );
        // A photo keeps its colors, and so does a figure, ink or not.
        let photo = read(&mut v, 1, (2, 1));
        assert!(colors(&photo).len() > 3);
        let cells = (figure.cols, figure.rows);
        let figure = read(&mut v, figure.index, cells);
        assert!(colors(&figure).contains(&[255, 255, 255]));
        // Another color of the text: the formula is read again for it, and
        // the figure is kept.
        v.set_picture_ink(Some([1, 2, 3]));
        assert!(v.page_picture(0, (2, 1)).is_none());
        assert!(v.page_picture(2, cells).is_some());
        wait_inline(&mut v);
        let again = v.page_picture(0, (2, 1)).unwrap().rgba.clone();
        assert_eq!(colors(&again).into_iter().collect::<Vec<_>>(), [[1, 2, 3]]);
    }

    #[test]
    fn a_formula_of_thin_strokes_is_ink_whatever_the_size_of_the_cells() {
        use super::image::Format;
        let tmp = crate::testing::tempdir();
        // A stroke one pixel wide, gray on white: made as small as a cell,
        // no pixel of it stays dark.
        let thin = |x: u32, y: u32| {
            if x == 4 || y == 15 {
                [110, 110, 110, 255]
            } else {
                [255, 255, 255, 255]
            }
        };
        let eq = image::tests::encoded(Format::Png, 8, 30, thin);
        let book = epub::test_books::picture_book(
            r#"<p>A constant called <img src="../Images/eq.png"/>, which.</p>"#,
            &[("OEBPS/Images/eq.png", &eq)],
        );
        let path = tmp.path().join("thin.epub");
        std::fs::write(&path, book).unwrap();
        for cell in [(10, 21), (9, 22), (7, 14), (20, 44)] {
            crate::graphics::on_for_test(cell);
            let mut v = Viewer::open(path.clone(), LOAD).unwrap();
            v.page = 30;
            v.width = 100;
            press(&mut v, KeyCode::Char(']'));
            v.styled(30);
            v.set_picture_ink(Some([10, 200, 30]));
            let on = v.pictures_on_screen();
            assert_eq!(on.len(), 1, "{cell:?}");
            let cells = (on[0].cols, 1);
            v.page_picture(0, cells);
            wait_inline(&mut v);
            let rgba = v.page_picture(0, cells).expect("decoded").rgba.clone();
            let (pixels, _) = rgba.as_chunks::<4>();
            let shown: Vec<&[u8; 4]> = pixels.iter().filter(|p| p[3] > 0).collect();
            assert!(!shown.is_empty(), "{cell:?}");
            assert!(
                shown.iter().all(|p| p[..3] == [10, 200, 30]),
                "{cell:?}: a white box"
            );
        }
    }

    #[test]
    fn a_opens_a_small_image_of_a_book_enlarged_where_the_terminal_draws_it() {
        let tmp = crate::testing::tempdir();
        let path = book_with_small_pictures(tmp.path());
        // In half blocks a small picture grows by itself: nothing is asked.
        let mut v = Viewer::open(path.clone(), LOAD).unwrap();
        v.page = 12;
        v.width = 100;
        press(&mut v, KeyCode::Char(']'));
        press(&mut v, KeyCode::Char('a'));
        wait_image(&mut v);
        assert_eq!(v.picture_view().scale, None);
        // With the graphics: 13 by 30 pixels in a screen of 900 by 264, eight
        // times larger; the one of 60 by 90, which fits twice, as it is.
        crate::graphics::on_for_test((9, 22));
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.page = 12;
        v.width = 100;
        press(&mut v, KeyCode::Char(']'));
        press(&mut v, KeyCode::Char('a'));
        wait_image(&mut v);
        assert_eq!(v.book_picture().map(|b| b.0), Some(1));
        assert_eq!(v.picture_view().scale, Some(8.0));
        press(&mut v, KeyCode::Char(']'));
        wait_image(&mut v);
        assert_eq!(v.book_picture().map(|b| b.0), Some(3), "{:?}", v.note);
        assert_eq!(v.picture_view().scale, None);
    }

    #[test]
    fn with_no_graphics_or_in_autoview_the_images_of_a_book_stay_lines_of_text() {
        let tmp = crate::testing::tempdir();
        let path = book_with_small_pictures(tmp.path());
        let text_of = |v: &mut Viewer| -> String {
            v.page = 12;
            v.width = 100;
            press(v, KeyCode::Char(']'));
            let rows = v.styled(12);
            rows.iter()
                .flat_map(|r| r.segments.iter().map(|s| s.0.clone()))
                .collect()
        };
        // The terminal draws no pictures.
        let mut v = Viewer::open(path.clone(), LOAD).unwrap();
        let text = text_of(&mut v);
        assert!(text.contains("[image: ../Images/eq.png]"), "{text}");
        assert!(v.pictures_on_screen().is_empty());
        assert!(!v.table_busy());
        // It does, but Autoview opens nothing of a book.
        crate::graphics::on_for_test((9, 22));
        let auto = LoadOptions {
            asked: false,
            ..LOAD
        };
        let data = std::fs::read(&path).unwrap();
        let mut v = Viewer::from_file(path, data.len() as u64, data, auto);
        v.page = 12;
        v.width = 100;
        assert!(v.pictures_on_screen().is_empty());
        assert!(!v.table_busy());
    }

    #[test]
    fn esc_while_an_image_of_a_book_is_read_stays_in_the_book() {
        let tmp = crate::testing::tempdir();
        let mut v = Viewer::open(book_with_pictures(tmp.path()), LOAD).unwrap();
        v.page = 12;
        v.width = 100;
        press(&mut v, KeyCode::Char(']'));
        // Held, so that the image cannot arrive before Esc.
        let held = image::DECODING.lock().unwrap_or_else(|e| e.into_inner());
        press(&mut v, KeyCode::Char('a'));
        assert!(v.reading_table());
        assert_eq!(press(&mut v, KeyCode::Esc), Action::None, "not closed");
        drop(held);
        assert!(!v.reading_table());
        assert_eq!(v.note, None);
        v.poll_table();
        assert!(v.reading() && v.picture().is_none());
    }

    #[test]
    fn in_the_report_of_a_book_enter_opens_the_image_of_the_link() {
        let tmp = crate::testing::tempdir();
        let mut v = Viewer::open(book_with_pictures(tmp.path()), LOAD).unwrap();
        v.page = 12;
        v.width = 100;
        press(&mut v, KeyCode::Char('i'));
        assert!(v.follows_links());
        // Tab goes through the links; the first of an image is the PNG's.
        let jumps = v.md.as_ref().unwrap().jumps().len();
        for _ in 0..jumps {
            press(&mut v, KeyCode::Tab);
            let to = v
                .jump
                .and_then(|i| epub::picture_index(&v.md.as_ref()?.jumps().get(i)?.to));
            if to.is_some() {
                break;
            }
        }
        let top = v.top;
        assert_eq!(press(&mut v, KeyCode::Enter), Action::None);
        wait_image(&mut v);
        assert_eq!(v.book_picture(), Some((1, 5, "OEBPS/Images/a.png")));
        press(&mut v, KeyCode::Esc);
        assert_eq!((v.mode, v.top), (ViewMode::Rendered, top));
        assert!(v.follows_links(), "the report again");
    }

    #[test]
    fn a_book_that_is_not_a_file_shows_its_images_from_the_bytes_read() {
        let tmp = crate::testing::tempdir();
        let data = std::fs::read(book_with_pictures(tmp.path())).unwrap();
        let n = data.len() as u64;
        let mut v = Viewer::from_file("in.zip/book.epub".into(), n, data, LOAD);
        v.page = 12;
        v.width = 100;
        assert!(v.reading());
        press(&mut v, KeyCode::Char(']'));
        press(&mut v, KeyCode::Char('a'));
        wait_image(&mut v);
        assert_eq!(v.book_picture().map(|b| b.0), Some(1));
        // Autoview opens no image: A is not a key there.
        let data = std::fs::read(tmp.path().join("book.epub")).unwrap();
        let auto = LoadOptions {
            asked: false,
            ..LOAD
        };
        let mut v = Viewer::from_file("book.epub".into(), n, data, auto);
        v.page = 12;
        v.width = 100;
        press(&mut v, KeyCode::Char('a'));
        assert!(!v.reading_table());
    }

    #[test]
    fn an_image_that_cannot_be_read_stays_as_its_bytes() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("bad.png");
        let mut data = b"\x89PNG\r\n\x1a\n".to_vec();
        data.extend([0u8, 1, 2, 3, 255, 254].repeat(40));
        std::fs::write(&path, &data).unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        wait_image(&mut v);
        assert_eq!(v.mode, ViewMode::Hex);
        assert!(v.picture().is_none());
        let note = v.note.clone().unwrap();
        assert!(
            note.starts_with("Cannot read this PNG image: ")
                && note.ends_with(": showing its bytes"),
            "{note}"
        );
        // With no picture, the views are those of any binary file.
        assert_eq!(v.home_mode(), ViewMode::Hex);
    }

    /// Waits for the image Autoview decodes.
    fn wait_picture(v: &mut Viewer) {
        let started = std::time::Instant::now();
        while v.reading_picture() {
            v.poll_picture();
            std::thread::sleep(Duration::from_millis(2));
            assert!(
                started.elapsed() < Duration::from_secs(60),
                "still decoding"
            );
        }
    }

    #[test]
    fn autoview_shows_an_image_on_an_empty_frame_then_the_picture() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("a.png");
        let data = image::tests::encoded(image::Format::Png, 8, 6, two_colors);
        std::fs::write(&path, &data).unwrap();
        let mut v = Viewer::open(path, LoadOptions::autoview()).unwrap();
        // No bytes flash by while it is decoded: an empty picture.
        assert_eq!(v.mode, ViewMode::Image);
        assert!(v.picture().is_none() && v.reading_picture());
        assert_eq!(v.note.as_deref(), Some(READING_IMAGE));
        wait_picture(&mut v);
        assert_eq!(v.mode, ViewMode::Image);
        assert!(v.picture().is_some());
        assert_eq!(v.note, None);
        assert_eq!(v.image_info().unwrap().describe(), "PNG 8 x 6, RGBA");
    }

    #[test]
    fn autoview_reads_a_larger_image_from_the_file_within_its_own_limits() {
        // 700 by 700 in BMP is 1.4 MiB: over what Autoview reads of a file,
        // so the picture comes from the file itself.
        let data = image::tests::encoded(image::Format::Bmp, 700, 700, two_colors);
        assert!(data.len() > 1 << 20);
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("b.bmp");
        std::fs::write(&path, &data).unwrap();
        let mut v = Viewer::open(path, LoadOptions::autoview()).unwrap();
        assert!(v.cut);
        wait_picture(&mut v);
        assert_eq!(v.mode, ViewMode::Image);
        assert_eq!(v.image_info().unwrap().describe(), "BMP 700 x 700, RGB");

        // 3000 by 3000 is 9 million pixels: over Autoview's 8 million, and
        // V's 64 million hold it. Its bytes show, and the note says why.
        let data = image::tests::encoded(image::Format::Gif, 3000, 3000, |_, _| [9, 9, 9, 255]);
        let path = tmp.path().join("c.gif");
        std::fs::write(&path, &data).unwrap();
        let mut v = Viewer::open(path.clone(), LoadOptions::autoview()).unwrap();
        wait_picture(&mut v);
        assert_eq!(v.mode, ViewMode::Hex);
        assert!(v.picture().is_none());
        assert_eq!(
            v.note.as_deref(),
            Some("GIF image of 3000 x 3000 pixels, over the limit of 8 million: showing its bytes")
        );
        let mut v = Viewer::open(path, LOAD).unwrap();
        wait_image(&mut v);
        assert_eq!(v.mode, ViewMode::Image);
    }

    #[test]
    fn a_png_damaged_as_text_shows_its_bytes_and_the_note_says_why() {
        let good = image::tests::encoded(image::Format::Png, 8, 6, two_colors);
        let bad = [&b"\x89PNG\n\x1a\n"[..], &good[8..]].concat();
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("logo.png");
        std::fs::write(&path, &bad).unwrap();
        const WHY: &str =
            "A PNG image damaged as text: each CR LF in it became LF: showing its bytes";
        for load in [LOAD, LoadOptions::autoview()] {
            let v = Viewer::open(path.clone(), load).unwrap();
            assert_eq!(v.mode, ViewMode::Hex);
            assert!(!v.reading_table() && !v.reading_picture());
            assert_eq!(v.note.as_deref(), Some(WHY));
        }
        // A good one says nothing.
        std::fs::write(&path, &good).unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        wait_image(&mut v);
        assert_eq!(v.note, None);
    }

    /// What a frame of 100 by 50 cells in half blocks would show: the
    /// screen tells the viewer after each drawing.
    fn drawn(v: &mut Viewer) -> image::Shown {
        let p = v.picture().unwrap();
        let frame = (100, 100);
        let fit = image::blocks_fit(p.original(), frame);
        let shown = image::layout(p.original(), p.size(), frame, fit, v.picture_view()).unwrap();
        v.set_picture_shown(Some(shown));
        shown
    }

    #[test]
    fn plus_and_minus_zoom_a_picture_and_the_arrows_move_over_it() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("wide.png");
        let data = image::tests::encoded(image::Format::Png, 400, 200, two_colors);
        std::fs::write(&path, &data).unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.page = 10;
        wait_image(&mut v);
        // Before the screen has drawn it, the keys have nothing to start from.
        press(&mut v, KeyCode::Char('+'));
        assert_eq!(v.picture_view(), image::View::default());

        // Fitted: a quarter of its size, and no zoom to speak of.
        let s = drawn(&mut v);
        assert_eq!((s.scale, s.part), (0.25, (0, 0, 400, 200)));
        assert_eq!(v.picture_zoom(), None);
        // `-` has nowhere to go, and the arrows are not the picture's.
        assert_eq!(press(&mut v, KeyCode::Char('-')), Action::None);
        assert_eq!(v.note.as_deref(), Some("The whole picture shows already"));
        press(&mut v, KeyCode::Right);
        assert_eq!(v.picture_view(), image::View::default());

        // `+`: half as large again each time, and never a search.
        assert_eq!(press(&mut v, KeyCode::Char('+')), Action::None);
        assert_eq!(drawn(&mut v).scale, 0.375);
        assert_eq!(v.picture_zoom(), Some(38));
        press(&mut v, KeyCode::Char('='));
        assert_eq!(drawn(&mut v).scale, 0.5625);
        // `-` back, and at the size that fits it is fitted again.
        press(&mut v, KeyCode::Char('-'));
        assert_eq!(drawn(&mut v).scale, 0.375);
        press(&mut v, KeyCode::Char('-'));
        assert_eq!(v.picture_view(), image::View::default());

        // `1`: a pixel of the image for each of the screen; 100 by 100 of
        // its 400 by 200 show, from the middle.
        press(&mut v, KeyCode::Char('1'));
        let s = drawn(&mut v);
        assert_eq!((s.scale, s.part), (1.0, (150, 50, 100, 100)));
        assert_eq!(v.picture_zoom(), Some(100));
        // The arrows: a quarter of what shows.
        press(&mut v, KeyCode::Right);
        assert_eq!(drawn(&mut v).part, (175, 50, 100, 100));
        press(&mut v, KeyCode::Down);
        assert_eq!(drawn(&mut v).part, (175, 75, 100, 100));
        // At an edge it stops, and one press the other way leaves it.
        for _ in 0..40 {
            press(&mut v, KeyCode::Left);
            drawn(&mut v);
        }
        assert_eq!(drawn(&mut v).part.0, 0);
        press(&mut v, KeyCode::Right);
        assert_eq!(drawn(&mut v).part.0, 25);
        press(&mut v, KeyCode::PageUp);
        assert_eq!(drawn(&mut v).part.1, 0);
        press(&mut v, KeyCode::PageDown);
        assert_eq!(drawn(&mut v).part.1, 90);

        // As large as it goes, and no larger.
        for _ in 0..20 {
            press(&mut v, KeyCode::Char('+'));
            drawn(&mut v);
        }
        assert_eq!(drawn(&mut v).scale, image::MAX_SCALE);
        assert_eq!(v.note.as_deref(), Some("As large as a picture is shown"));
        // `0`: whole again, in the middle.
        press(&mut v, KeyCode::Char('0'));
        assert_eq!(v.picture_view(), image::View::default());
        // H still goes to the bytes, where `+` is the search again.
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(v.mode, ViewMode::Hex);
        assert_eq!(
            press(&mut v, KeyCode::Char('+')),
            Action::Continue {
                forward: Some(true)
            }
        );
    }

    #[test]
    fn enlarging_a_picture_kept_smaller_reads_the_whole_image_once() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("large.png");
        let data = image::tests::encoded(image::Format::Png, 3000, 1500, two_colors);
        std::fs::write(&path, &data).unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.page = 10;
        wait_image(&mut v);
        let first = v.picture().unwrap().serial();
        assert_eq!(v.picture().unwrap().size(), (1024, 512));
        drawn(&mut v);
        // Enlarged: the picture kept shows at once, and the whole image is
        // read meanwhile.
        press(&mut v, KeyCode::Char('+'));
        assert!(v.reading_table());
        assert_eq!(v.mode, ViewMode::Image);
        assert!(v.picture().is_some());
        wait_image(&mut v);
        let p = v.picture().unwrap();
        assert_eq!((p.size(), p.reduced()), ((3000, 1500), false));
        assert_ne!(p.serial(), first);
        assert_eq!(v.mode, ViewMode::Image);
        // The zoom asked for stands, and nothing is read again.
        assert!(v.picture_view().scale.is_some());
        drawn(&mut v);
        press(&mut v, KeyCode::Char('+'));
        press(&mut v, KeyCode::Char('1'));
        assert!(!v.reading_table());
    }

    #[test]
    fn esc_closes_the_viewer_while_an_image_is_decoded() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("a.png");
        let data = image::tests::encoded(image::Format::Png, 8, 6, two_colors);
        std::fs::write(&path, &data).unwrap();
        // While another image is being decoded, this one waits its turn.
        let turn = image::DECODING.lock().unwrap_or_else(|e| e.into_inner());
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.page = 10;
        assert!(!v.poll_table() && v.reading_table());
        // A key clears the note, and it comes back while the reading goes on.
        press(&mut v, KeyCode::Down);
        assert!(v.poll_table());
        assert_eq!(v.note.as_deref(), Some(READING_IMAGE));
        // Esc is not held by the reading: it closes at once.
        assert!(matches!(press(&mut v, KeyCode::Esc), Action::Close));
        // The viewer gone, the decoding is told not to begin.
        drop(v);
        drop(turn);
    }

    #[test]
    fn an_image_bigger_than_a_window_is_decoded_from_the_file() {
        // 2400 by 2400 in BMP is 17 MiB: over what V reads at once, so only
        // its start is here and the picture comes from the file.
        let data = image::tests::encoded(image::Format::Bmp, 2400, 2400, |x, _| {
            if x < 1200 {
                [255, 255, 255, 255]
            } else {
                [0, 0, 0, 255]
            }
        });
        assert!(data.len() as u64 > text_window::window_over());
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("big.bmp");
        std::fs::write(&path, &data).unwrap();
        let load = LoadOptions {
            in_background: true,
            ..LoadOptions::view(MAX_BYTES)
        };
        let mut v = Viewer::open(path, load).unwrap();
        assert!(v.cut && !v.windowed());
        wait_image(&mut v);
        assert_eq!(v.mode, ViewMode::Image);
        assert_eq!(v.image_info().unwrap().describe(), "BMP 2400 x 2400, RGB");
    }

    /// Polls until the comic has listed its pages and read the ones asked.
    fn wait_comic(v: &mut Viewer) {
        let started = std::time::Instant::now();
        while v.table_busy() {
            v.poll_table();
            std::thread::sleep(Duration::from_millis(2));
            assert!(started.elapsed() < Duration::from_secs(60), "still reading");
        }
    }

    /// A comic of PNG pages, each named and of its width (all 2 high).
    fn comic_file(dir: &Path, name: &str, pages: &[(&str, u32)]) -> PathBuf {
        let images: Vec<(String, Vec<u8>)> = pages
            .iter()
            .map(|(n, w)| (n.to_string(), comic::tests::png(*w, 2, [9, 9, 9])))
            .collect();
        let files: Vec<(&str, &[u8])> = images
            .iter()
            .map(|(n, d)| (n.as_str(), d.as_slice()))
            .collect();
        let path = dir.join(name);
        std::fs::write(&path, comic::tests::zip_of(&files)).unwrap();
        path
    }

    fn page_width(v: &Viewer) -> u32 {
        v.image_info().map_or(0, |i| i.width)
    }

    #[test]
    fn r_remembers_the_page_of_a_comic_and_i_shows_its_report() {
        let _kept = KeptBooks::new();
        let tmp = crate::testing::tempdir();
        let page = comic::tests::png(1, 2, [9, 9, 9]);
        let xml = br#"<ComicInfo><Series>Test</Series><Number>7</Number>
            <PageCount>9</PageCount><Manga>YesAndRightToLeft</Manga></ComicInfo>"#;
        let names: Vec<String> = (1..=5).map(|i| format!("p{i}.png")).collect();
        let mut files: Vec<(&str, &[u8])> = names
            .iter()
            .map(|n| (n.as_str(), page.as_slice()))
            .collect();
        files.push(("ComicInfo.xml", xml));
        let path = tmp.path().join("c.cbz");
        std::fs::write(&path, comic::tests::zip_of(&files)).unwrap();
        let mut v = Viewer::open(path.clone(), LOAD).unwrap();
        v.page = 10;
        v.width = 80;
        wait_comic(&mut v);
        v.goto_page(3);
        wait_comic(&mut v);
        press(&mut v, KeyCode::Char('R'));
        assert_eq!(
            v.note.as_deref(),
            Some("Remembering where you stop (R forgets)")
        );
        press(&mut v, KeyCode::Char(' '));
        wait_comic(&mut v);
        assert_eq!(v.comic_page(), Some((4, 5)));
        drop(v);
        let store = crate::reading::load();
        assert_eq!((store.books.len(), store.books[0].line), (1, 3));
        // Open again: back at that page.
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.page = 10;
        v.width = 80;
        wait_comic(&mut v);
        assert_eq!(v.comic_page(), Some((4, 5)));
        assert_eq!(
            v.note.as_deref(),
            Some("Back at page 4 (R forgets this comic)")
        );
        // Its ComicInfo.xml says it is a manga read from right to left.
        assert!(v.comic_rtl());
        // I: the report, and back to the pages.
        press(&mut v, KeyCode::Char('I'));
        assert_eq!(v.mode, ViewMode::Rendered);
        let doc = v.md.as_ref().unwrap();
        let text: Vec<String> = (0..doc.line_count())
            .map(|i| doc.line(i).to_string())
            .collect();
        let all = text.join("\n");
        for want in [
            "ZIP",
            "page 4",
            "p4.png",
            "Remembered",
            "Test",
            "It says 9 pages; 5 were found.",
            "right to left",
        ] {
            assert!(all.contains(want), "{want} in {all}");
        }
        press(&mut v, KeyCode::Char('i'));
        assert_eq!(v.mode, ViewMode::Image);
        // R again: forgotten.
        press(&mut v, KeyCode::Char('r'));
        assert_eq!(
            v.note.as_deref(),
            Some("Forgotten: nothing is kept of this comic")
        );
        assert!(crate::reading::load().books.is_empty());
    }

    #[test]
    fn the_way_a_remembered_comic_is_read_is_kept_with_it() {
        let _kept = KeptBooks::new();
        let tmp = crate::testing::tempdir();
        let path = comic_file(tmp.path(), "c.cbz", &[("p1.png", 1), ("p2.png", 1)]);
        let open = |path: &PathBuf| {
            let mut v = Viewer::open(path.clone(), LOAD).unwrap();
            v.page = 10;
            wait_comic(&mut v);
            v
        };
        // Not remembered: M lasts until the comic closes.
        let mut v = open(&path);
        press(&mut v, KeyCode::Char('M'));
        assert!(v.comic_rtl());
        drop(v);
        assert!(!open(&path).comic_rtl());
        assert!(crate::reading::load().books.is_empty());
        // Remembered: it is kept, and comes back.
        let mut v = open(&path);
        press(&mut v, KeyCode::Char('R'));
        press(&mut v, KeyCode::Char('M'));
        drop(v);
        assert_eq!(crate::reading::load().books[0].rtl, Some(true));
        let mut v = open(&path);
        assert!(v.comic_rtl());
        // Back as the comic says: nothing against it is kept.
        press(&mut v, KeyCode::Char('M'));
        drop(v);
        assert_eq!(crate::reading::load().books[0].rtl, None);
    }

    #[test]
    fn the_time_spent_on_a_comic_remembered_is_kept_with_the_option() {
        let _kept = KeptBooks::new();
        let tmp = crate::testing::tempdir();
        let path = comic_file(
            tmp.path(),
            "c.cbz",
            &[("p1.png", 1), ("p2.png", 1), ("p3.png", 1)],
        );
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.reader_options.stats = true;
        v.page = 10;
        wait_comic(&mut v);
        let start = std::time::Instant::now();
        let key = |code| KeyEvent::new(code, KeyModifiers::NONE);
        v.handle_key_at(key(KeyCode::Char('R')), start);
        v.handle_key_at(key(KeyCode::Char(' ')), start + Duration::from_secs(40));
        wait_comic(&mut v);
        v.handle_key_at(key(KeyCode::Char(' ')), start + Duration::from_secs(70));
        wait_comic(&mut v);
        drop(v);
        let book = &crate::reading::load().books[0];
        assert_eq!((book.line, book.seconds), (2, 70));
        assert!(book.finished > 0, "the last page was shown");
        assert_eq!(book.words, 0, "a comic has no words");
    }

    #[test]
    fn autoview_shows_the_cover_of_a_comic_as_a_picture() {
        let tmp = crate::testing::tempdir();
        let path = comic_file(tmp.path(), "issue.cbz", &[("p2.png", 2), ("p1.png", 1)]);
        let mut v = Viewer::open(path, LoadOptions::autoview()).unwrap();
        assert_eq!(v.mode, ViewMode::Image);
        assert!(v.reading_picture());
        wait_image(&mut v);
        assert_eq!(
            (v.mode, page_width(&v), v.note.as_deref()),
            (ViewMode::Image, 1, None)
        );
        // No pages to turn: Autoview has no comic, only the picture.
        assert!(v.comic.is_none());
        // A comic whose cover cannot be shown: its bytes, and why.
        let empty = tmp.path().join("empty.cbz");
        std::fs::write(&empty, comic::tests::zip_of(&[("a.txt", b"text")])).unwrap();
        let mut v = Viewer::open(empty, LoadOptions::autoview()).unwrap();
        wait_image(&mut v);
        assert_eq!(v.mode, ViewMode::Hex);
        assert_eq!(
            v.note.as_deref(),
            Some("No pages in this comic: showing its bytes")
        );
        // A RAR runs no program in Autoview.
        let rar = tmp.path().join("issue.cbr");
        std::fs::write(&rar, b"Rar!\x1a\x07\x01\x00rest of it").unwrap();
        let v = Viewer::open(rar, LoadOptions::autoview()).unwrap();
        assert!(!v.reading_picture());
        assert!(v.note.is_some_and(|n| n.contains("RAR")));
    }

    #[test]
    fn a_comic_on_a_wide_frame_shows_two_pages_side_by_side() {
        let tmp = crate::testing::tempdir();
        // All 2 high: the fourth page, 3 wide, is a double page.
        let path = comic_file(
            tmp.path(),
            "spread.cbz",
            &[
                ("p1.png", 1),
                ("p2.png", 1),
                ("p3.png", 2),
                ("p4.png", 3),
                ("p5.png", 1),
                ("p6.png", 1),
            ],
        );
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.page = 10;
        wait_comic(&mut v);
        let wide = PicturePlace {
            area: (0, 0, 40, 10),
            cell: (1, 2),
        };
        v.set_picture_place(Some(wide));
        wait_comic(&mut v);
        let at = |v: &Viewer| (v.comic_page().unwrap().0, v.comic_right());
        // The cover alone.
        assert_eq!(at(&v), (1, None));
        let go = |v: &mut Viewer, key: KeyCode| {
            let action = press(v, key);
            wait_comic(v);
            action
        };
        go(&mut v, KeyCode::Char(' '));
        assert_eq!(at(&v), (2, Some(3)));
        // The two joined, at the height of both.
        assert_eq!(v.picture.as_ref().unwrap().original(), (3, 2));
        assert_eq!(v.image_info().unwrap().width, 1);
        // The double page alone, and the pair after it.
        go(&mut v, KeyCode::Right);
        assert_eq!(at(&v), (4, None));
        go(&mut v, KeyCode::PageDown);
        assert_eq!(at(&v), (5, Some(6)));
        assert_eq!(go(&mut v, KeyCode::Char(' ')), Action::NextFile);
        assert_eq!(v.note.as_deref(), Some("The last page of the comic"));
        go(&mut v, KeyCode::PageUp);
        assert_eq!(at(&v), (4, None));
        go(&mut v, KeyCode::Left);
        assert_eq!(at(&v), (2, Some(3)));
        go(&mut v, KeyCode::Home);
        assert_eq!(at(&v), (1, None));
        go(&mut v, KeyCode::End);
        assert_eq!(at(&v), (5, Some(6)));
        v.goto_page(3);
        wait_comic(&mut v);
        assert_eq!(at(&v), (2, Some(3)));
        // A narrow frame: one page, the one that was on the left.
        v.set_picture_place(Some(PicturePlace {
            area: (0, 0, 10, 10),
            cell: (1, 2),
        }));
        wait_comic(&mut v);
        assert_eq!((at(&v), page_width(&v)), ((2, None), 1));
        go(&mut v, KeyCode::Char(' '));
        assert_eq!(at(&v), (3, None));
        // Wide again: the pair that holds it.
        v.set_picture_place(Some(wide));
        wait_comic(&mut v);
        assert_eq!(at(&v), (2, Some(3)));
        // The option off: one page at a time, wide or not.
        v.reader_options.spread = false;
        v.set_picture_place(Some(PicturePlace {
            area: (0, 0, 41, 10),
            cell: (1, 2),
        }));
        wait_comic(&mut v);
        assert_eq!(at(&v), (2, None));
    }

    #[test]
    fn v_reads_a_comic_page_by_page_in_its_natural_order() {
        let tmp = crate::testing::tempdir();
        let path = comic_file(
            tmp.path(),
            "issue.cbz",
            &[("p10.png", 3), ("p2.png", 2), ("p1.png", 1)],
        );
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.page = 10;
        assert_eq!(v.mode, ViewMode::Image);
        assert_eq!(v.note.as_deref(), Some(READING_COMIC));
        wait_comic(&mut v);
        assert_eq!(v.note, None);
        assert_eq!(v.comic_page(), Some((1, 3)));
        assert_eq!(v.comic_page_name(), Some("p1.png"));
        assert_eq!(page_width(&v), 1);
        // The next page was read ahead: it shows at once.
        press(&mut v, KeyCode::Char(' '));
        assert_eq!(v.comic_page(), Some((2, 3)));
        assert_eq!(page_width(&v), 2);
        wait_comic(&mut v);
        press(&mut v, KeyCode::PageDown);
        assert_eq!(page_width(&v), 3);
        // Space past the last page: the next tagged file, if any.
        assert_eq!(press(&mut v, KeyCode::Char(' ')), Action::NextFile);
        assert_eq!(v.note.as_deref(), Some("The last page of the comic"));
        assert_eq!(press(&mut v, KeyCode::PageDown), Action::None);
        press(&mut v, KeyCode::Backspace);
        wait_comic(&mut v);
        assert_eq!((v.comic_page(), page_width(&v)), (Some((2, 3)), 2));
        press(&mut v, KeyCode::Home);
        wait_comic(&mut v);
        assert_eq!((v.comic_page(), page_width(&v)), (Some((1, 3)), 1));
        press(&mut v, KeyCode::Left);
        assert_eq!(v.note.as_deref(), Some("The first page of the comic"));
        press(&mut v, KeyCode::End);
        wait_comic(&mut v);
        assert_eq!(page_width(&v), 3);
        v.goto_page(2);
        wait_comic(&mut v);
        assert_eq!(page_width(&v), 2);
        v.goto_page(9);
        assert_eq!(v.note.as_deref(), Some("No page 9: the comic has 3"));
        // Its bytes, and back to the pages.
        press(&mut v, KeyCode::Char('h'));
        assert_eq!(v.mode, ViewMode::Hex);
        press(&mut v, KeyCode::Char('t'));
        assert_eq!(v.mode, ViewMode::Image);
        assert_eq!(v.comic_page(), Some((2, 3)));
    }

    #[test]
    fn space_goes_down_an_enlarged_page_before_turning_it() {
        let tmp = crate::testing::tempdir();
        let path = comic_file(tmp.path(), "a.cbz", &[("1.png", 2), ("2.png", 4)]);
        let mut v = Viewer::open(path, LOAD).unwrap();
        wait_comic(&mut v);
        let original = v.picture().unwrap().original();
        let kept = v.picture().unwrap().size();
        let draw = |v: &mut Viewer| {
            let shown = image::layout(original, kept, (8, 1), 1.0, v.picture_view());
            v.set_picture_shown(shown);
        };
        v.picture_view.scale = Some(1.0);
        draw(&mut v);
        assert!(v.picture_view().center.1 < 0.5);
        press(&mut v, KeyCode::Char(' '));
        draw(&mut v);
        assert_eq!(v.comic_page(), Some((1, 2)));
        assert!(v.picture_view().center.1 > 0.5);
        // Down to the bottom; there, Space turns the page, which opens at
        // its top with the same zoom.
        let mut presses = 0;
        loop {
            press(&mut v, KeyCode::Char(' '));
            if v.comic_page() != Some((1, 2)) {
                break;
            }
            draw(&mut v);
            presses += 1;
            assert!(presses < 5, "never turned");
        }
        wait_comic(&mut v);
        assert_eq!(v.comic_page(), Some((2, 2)));
        assert_eq!(v.picture_view().scale, Some(1.0));
        assert_eq!(v.picture_view().center.1, 0.0);
        // Back up: the page before opens at its bottom.
        draw(&mut v);
        press(&mut v, KeyCode::PageUp);
        wait_comic(&mut v);
        assert_eq!(v.comic_page(), Some((1, 2)));
        assert_eq!(v.picture_view().center.1, 1.0);
    }

    #[test]
    fn w_shows_a_page_as_wide_as_the_screen_to_read_it_down() {
        let tmp = crate::testing::tempdir();
        // Tall pages: 2 wide, 8 high.
        let images: Vec<(String, Vec<u8>)> = (1..=2)
            .map(|n| (format!("{n}.png"), comic::tests::png(2, 8, [0, 0, 0])))
            .collect();
        let files: Vec<(&str, &[u8])> = images
            .iter()
            .map(|(n, d)| (n.as_str(), d.as_slice()))
            .collect();
        let path = tmp.path().join("tall.cbz");
        std::fs::write(&path, comic::tests::zip_of(&files)).unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        wait_comic(&mut v);
        // A frame of 8 by 4 pixels: the page shows 4 times larger, its top.
        let draw = |v: &mut Viewer| {
            let p = v.picture().unwrap();
            let fit = image::blocks_fit(p.original(), (8, 4));
            let shown = image::layout(p.original(), p.size(), (8, 4), fit, v.picture_view());
            v.set_picture_shown(shown);
        };
        draw(&mut v);
        assert_eq!(v.picture_zoom(), None);
        press(&mut v, KeyCode::Char('w'));
        draw(&mut v);
        assert!(v.picture_view().width);
        assert_eq!(v.picture_zoom(), Some(400));
        // Space goes down the page, and at its bottom turns it, still wide.
        let mut presses = 0;
        while v.comic_page() == Some((1, 2)) {
            press(&mut v, KeyCode::Char(' '));
            draw(&mut v);
            presses += 1;
            assert!(presses < 10, "never turned");
        }
        assert!(presses > 2, "{presses}");
        wait_comic(&mut v);
        draw(&mut v);
        assert_eq!(v.comic_page(), Some((2, 2)));
        assert_eq!(v.picture_zoom(), Some(400));
        assert_eq!(v.picture_view().center.1, 0.0625);
        // - goes down from the width; W again shows the page whole.
        press(&mut v, KeyCode::Char('-'));
        draw(&mut v);
        assert!(!v.picture_view().width);
        assert_eq!(v.picture_zoom(), Some(267));
        press(&mut v, KeyCode::Char('w'));
        press(&mut v, KeyCode::Char('w'));
        assert_eq!(v.picture_view(), image::View::default());
        // + from the width is a zoom of its own.
        press(&mut v, KeyCode::Char('w'));
        draw(&mut v);
        press(&mut v, KeyCode::Char('+'));
        assert!(!v.picture_view().width);
        assert_eq!(v.picture_view().scale, Some(6.0));
    }

    #[test]
    fn what_a_comic_is_inside_comes_from_its_bytes() {
        let tmp = crate::testing::tempdir();
        // A ZIP named CBR is read.
        let path = comic_file(tmp.path(), "a.cbr", &[("1.png", 2)]);
        let mut v = Viewer::open(path, LOAD).unwrap();
        wait_comic(&mut v);
        assert_eq!(v.comic_page(), Some((1, 1)));
        // Text named CBZ is shown as text.
        let text = tmp.path().join("c.cbz");
        std::fs::write(&text, b"hello\n").unwrap();
        let v = Viewer::open(text, LOAD).unwrap();
        assert_eq!((v.mode, v.note.as_deref()), (ViewMode::Text, None));
        // Autoview leaves the comic for V.
        let path = comic_file(tmp.path(), "d.cbz", &[("1.png", 2)]);
        let autoview = LoadOptions {
            asked: false,
            ..LOAD
        };
        let v = Viewer::open(path.clone(), autoview).unwrap();
        assert_eq!(v.comic_page(), None);
        assert!(v.comic.is_none());
        // Its bytes from an archive or a remote machine: it says what to do.
        let bytes = std::fs::read(&path).unwrap();
        let v = Viewer::from_file(path, bytes.len() as u64, bytes, LOAD);
        assert_eq!(v.note.as_deref(), Some(COMIC_ELSEWHERE));
    }

    #[cfg(unix)]
    #[test]
    fn a_comic_in_rar_is_read_only_by_the_program_named_for_it() {
        use comic::program::tests::{fake, listing};
        let tmp = crate::testing::tempdir();
        let rar = tmp.path().join("b.cbz");
        std::fs::write(&rar, b"Rar!\x1A\x07\x01\x00 the rest").unwrap();
        // No program named: none runs, and the note says where to name one.
        comic::set_rar_reader("");
        let v = Viewer::open(rar.clone(), LOAD).unwrap();
        assert_eq!(v.mode, ViewMode::Hex);
        assert_eq!(v.note.as_deref(), Some(RAR_NEEDS_A_PROGRAM));
        assert!(v.comic.is_none());
        // Named: its pages, in their natural order, through it.
        let program = fake(
            tmp.path(),
            &listing(&["p10.png", "p2.png", "notes.txt"]),
            "",
        );
        for (name, width) in [("p2.png", 2), ("p10.png", 3)] {
            let png = comic::tests::png(width, 2, [0, 0, 0]);
            std::fs::write(tmp.path().join("pages").join(name), png).unwrap();
        }
        comic::set_rar_reader(&format!("  {program} "));
        let mut v = Viewer::open(rar.clone(), LOAD).unwrap();
        comic::set_rar_reader("");
        assert_eq!(v.mode, ViewMode::Image);
        wait_comic(&mut v);
        assert_eq!(v.comic_page(), Some((1, 2)));
        assert_eq!(v.comic_page_name(), Some("p2.png"));
        assert_eq!(page_width(&v), 2);
        press(&mut v, KeyCode::Char(' '));
        wait_comic(&mut v);
        assert_eq!(page_width(&v), 3);
        // A program that cannot read the archive: its bytes, and why.
        let broken = fake(&tmp.path().join("other"), "no listing", "");
        comic::set_rar_reader(&broken);
        let mut v = Viewer::open(rar, LOAD).unwrap();
        comic::set_rar_reader("");
        wait_comic(&mut v);
        assert_eq!(v.mode, ViewMode::Hex);
        assert!(
            v.note
                .as_deref()
                .unwrap()
                .starts_with("Cannot read this comic"),
            "{:?}",
            v.note
        );
    }

    #[test]
    fn a_comic_that_cannot_be_read_shows_its_bytes_and_says_why() {
        let tmp = crate::testing::tempdir();
        let empty = tmp.path().join("empty.cbz");
        std::fs::write(&empty, comic::tests::zip_of(&[("notes.txt", b"hi")])).unwrap();
        let mut v = Viewer::open(empty, LOAD).unwrap();
        wait_comic(&mut v);
        assert_eq!(v.mode, ViewMode::Hex);
        assert_eq!(
            v.note.as_deref(),
            Some("No pages in this comic: showing its bytes")
        );
        let broken = tmp.path().join("broken.cbz");
        let mut bytes = comic::tests::zip_of(&[("1.png", &comic::tests::png(2, 2, [0; 3]))]);
        bytes.truncate(bytes.len() - 30);
        std::fs::write(&broken, bytes).unwrap();
        let mut v = Viewer::open(broken, LOAD).unwrap();
        wait_comic(&mut v);
        assert_eq!(v.mode, ViewMode::Hex);
        assert!(
            v.note
                .as_deref()
                .unwrap()
                .starts_with("Cannot read this comic"),
            "{:?}",
            v.note
        );
        // A page that is not an image: the note says which, and the others
        // are read.
        let path = tmp.path().join("odd.cbz");
        let red = comic::tests::png(2, 2, [255, 0, 0]);
        std::fs::write(
            &path,
            comic::tests::zip_of(&[("1.png", b"\x1b[31m not a png"), ("2.png", &red)]),
        )
        .unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        wait_comic(&mut v);
        assert_eq!(v.mode, ViewMode::Image);
        assert!(v.picture().is_none());
        assert_eq!(
            v.note.as_deref(),
            Some("Page 1: Not an image that can be shown")
        );
        press(&mut v, KeyCode::Char(' '));
        wait_comic(&mut v);
        assert_eq!(page_width(&v), 2);
    }

    /// A PDF of `pages` pages, each the black square of the tests.
    fn pdf_file(dir: &Path, name: &str, pages: usize) -> PathBuf {
        let path = dir.join(name);
        let streams = vec![(pdf::testing::SQUARE, false); pages];
        std::fs::write(&path, pdf::testing::pdf(&streams)).unwrap();
        path
    }

    /// The contents of a book whose anchors are gone (its entries name the
    /// first part, by fragments no part has) lead each to its chapter, in
    /// the text and in the pages; the entry the list opens at is the one
    /// being read, though the last entry leads back to the first page.
    #[test]
    fn contents_whose_anchors_are_gone_go_to_their_chapters() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("scanned.epub");
        std::fs::write(&path, epub::test_books::scanned_book()).unwrap();
        // The text.
        let mut v = Viewer::open(path.clone(), LOAD).unwrap();
        v.page = 4;
        v.width = 100;
        assert!(v.reading());
        let top_line = |v: &mut Viewer| {
            v.styled(8)
                .iter()
                .map(|r| r.segments.iter().map(|s| s.0.as_str()).collect::<String>())
                .collect::<Vec<_>>()
                .join("\n")
        };
        let mut tops = Vec::new();
        for (entry, words) in [
            (1, "Paragraph 0 of chapter one"),
            (2, "Paragraph 0 of chapter two"),
            (3, "Notes"),
        ] {
            press(&mut v, KeyCode::Tab);
            press(&mut v, KeyCode::Home);
            for _ in 0..entry {
                press(&mut v, KeyCode::Down);
            }
            press(&mut v, KeyCode::Enter);
            assert!(v.reader.as_ref().unwrap().contents.is_none());
            let shown = top_line(&mut v);
            assert!(shown.contains(words), "{entry}: {shown}");
            tops.push(v.top);
            // The entry gone to is the one the list opens at.
            press(&mut v, KeyCode::Tab);
            assert_eq!(v.contents_names().1, entry);
            press(&mut v, KeyCode::Esc);
        }
        assert!(tops[0] < tops[1] && tops[1] < tops[2], "{tops:?}");
        // The pages.
        BOOK_PAGES.set(true);
        let mut v = Viewer::open(path, LOAD).unwrap();
        BOOK_PAGES.set(false);
        v.page = 20;
        v.width = 80;
        wait_comic(&mut v);
        assert!(v.is_book_pages());
        let mut pages = Vec::new();
        for (entry, chapter) in [(1, 0), (2, 1), (3, 2)] {
            press(&mut v, KeyCode::Tab);
            assert!(v.pdf_contents.is_some());
            press(&mut v, KeyCode::Home);
            for _ in 0..entry {
                press(&mut v, KeyCode::Down);
            }
            press(&mut v, KeyCode::Enter);
            wait_comic(&mut v);
            let page = v.comic_page().unwrap().0 - 1;
            let start = v.comic.as_ref().unwrap().book_start(page).unwrap();
            assert_eq!(start.chapter, chapter, "entry {entry} at page {page}");
            assert_eq!(v.pdf_contents_names().1, entry);
            pages.push(page);
        }
        assert!(
            0 < pages[0] && pages[0] < pages[1] && pages[1] < pages[2],
            "{pages:?}"
        );
    }

    #[test]
    fn an_epub_opens_as_pages_with_graphics_and_t_goes_to_its_text_and_back() {
        BOOK_PAGES.set(true);
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("long.epub");
        std::fs::write(&path, epub::test_books::long_book()).unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        BOOK_PAGES.set(false);
        v.page = 20;
        v.width = 80;
        wait_comic(&mut v);
        assert!(v.is_book_pages());
        assert_eq!(v.mode, ViewMode::Image);
        let (first, pages) = v.comic_page().unwrap();
        assert_eq!(first, 1);
        assert!(pages > 3, "{pages} pages");
        assert_eq!(v.image_info().unwrap().format, image::Format::Book);
        // To the last page; T shows the text at its place, in the last
        // chapter, and T again the pages at the same page.
        press(&mut v, KeyCode::End);
        wait_comic(&mut v);
        let last = v.comic_page().unwrap().0;
        press(&mut v, KeyCode::Char('T'));
        assert_eq!(v.mode, ViewMode::Rendered);
        assert_eq!(v.note.as_deref(), Some("The text (T: the pages)"));
        assert_eq!(v.reading_place().map(|p| p.0), Some(2));
        press(&mut v, KeyCode::Char('T'));
        wait_comic(&mut v);
        assert_eq!(v.mode, ViewMode::Image);
        let back = v.comic_page().unwrap().0;
        assert!(back + 1 >= last, "{back} for {last}");
        // Tab: the contents of the book lead to its chapters.
        press(&mut v, KeyCode::Home);
        wait_comic(&mut v);
        press(&mut v, KeyCode::Tab);
        assert!(v.pdf_contents.is_some());
        press(&mut v, KeyCode::Down);
        press(&mut v, KeyCode::Enter);
        wait_comic(&mut v);
        let third = v.comic_page().unwrap().0;
        let start = v.comic.as_ref().unwrap().book_start(third - 1).unwrap();
        assert_eq!((start.chapter, start.at), (2, 0.0));
        // Larger type: more pages, at the same place.
        let before = v.comic_page().unwrap().1;
        press(&mut v, KeyCode::Char('+'));
        assert_eq!(v.note.as_deref(), Some("The type at 115% (+ - 0)"));
        wait_comic(&mut v);
        let (now, after) = v.comic_page().unwrap();
        assert!(after > before, "{after} after {before}");
        let start = v.comic.as_ref().unwrap().book_start(now - 1).unwrap();
        assert_eq!(start.chapter, 2);
        press(&mut v, KeyCode::Char('0'));
        assert_eq!(v.note.as_deref(), Some("The type at 100% (+ - 0)"));
        // I: the report on the book, in its text; T back to the pages.
        press(&mut v, KeyCode::Char('I'));
        assert_eq!(v.mode, ViewMode::Rendered);
        assert!(!v.reading());
        assert!(v.md.is_some());
        press(&mut v, KeyCode::Char('I'));
        assert!(v.reading());
        press(&mut v, KeyCode::Char('T'));
        assert_eq!(v.mode, ViewMode::Image);
    }

    #[test]
    fn r_in_the_pages_of_a_book_keeps_the_place_of_the_text() {
        let tmp = crate::testing::tempdir();
        let kept = tmp.path().join("reading.toml");
        crate::reading::TEST_PATH.with(|p| *p.borrow_mut() = Some(kept.clone()));
        let path = tmp.path().join("long.epub");
        std::fs::write(&path, epub::test_books::long_book()).unwrap();
        let open = || {
            BOOK_PAGES.set(true);
            let mut v = Viewer::open(path.clone(), LOAD).unwrap();
            BOOK_PAGES.set(false);
            v.page = 20;
            v.width = 80;
            wait_comic(&mut v);
            v
        };
        let mut v = open();
        press(&mut v, KeyCode::End);
        wait_comic(&mut v);
        press(&mut v, KeyCode::Left);
        wait_comic(&mut v);
        let at = v.comic_page().unwrap().0;
        press(&mut v, KeyCode::Char('R'));
        assert_eq!(
            v.note.as_deref(),
            Some("Remembering where you stop (R forgets)")
        );
        let store = crate::reading::load();
        let record = store.books.first().unwrap();
        assert_eq!(record.chapter, 2);
        drop(v);
        // Opened again: at the page it was left at.
        let v = open();
        let back = v.comic_page().unwrap().0;
        assert!(back.abs_diff(at) <= 1, "{back} for {at}");
        crate::reading::TEST_PATH.with(|p| *p.borrow_mut() = None);
    }

    #[test]
    fn after_plus_every_page_of_the_book_is_drawn_in_the_new_type() {
        BOOK_PAGES.set(true);
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("long.epub");
        std::fs::write(&path, epub::test_books::long_book()).unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        BOOK_PAGES.set(false);
        v.page = 20;
        v.width = 80;
        wait_comic(&mut v);
        // Pages read ahead, then back to the second one.
        press(&mut v, KeyCode::Char(' '));
        wait_comic(&mut v);
        press(&mut v, KeyCode::Char(' '));
        wait_comic(&mut v);
        press(&mut v, KeyCode::Backspace);
        wait_comic(&mut v);
        // Every picture made from now on has a larger serial than this one.
        let mark = image::Picture::from_rgba(1, 1, vec![0; 4], (1, 1))
            .unwrap()
            .serial();
        press(&mut v, KeyCode::Char('+'));
        wait_comic(&mut v);
        let serial = |v: &Viewer| v.picture().map_or(0, image::Picture::serial);
        // The page on the screen is drawn again in the new type, and so is
        // every page turned to, not one kept from before.
        assert!(serial(&v) > mark);
        for _ in 0..3 {
            press(&mut v, KeyCode::Backspace);
            wait_comic(&mut v);
            assert!(serial(&v) > mark, "{:?}", v.comic_page());
        }
        for _ in 0..6 {
            press(&mut v, KeyCode::Char(' '));
            wait_comic(&mut v);
            assert!(serial(&v) > mark, "{:?}", v.comic_page());
        }
    }

    #[test]
    fn a_search_goes_through_the_pages_of_a_book_and_marks_the_match() {
        BOOK_PAGES.set(true);
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("long.epub");
        std::fs::write(&path, epub::test_books::long_book()).unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        BOOK_PAGES.set(false);
        v.page = 20;
        v.width = 80;
        wait_comic(&mut v);
        let pattern = |text: &str| {
            Pattern::new(&SearchSpec {
                text: text.into(),
                case_sensitive: false,
                hex: false,
                regex: false,
                unicode: false,
            })
            .unwrap()
        };
        let chapter = |v: &Viewer| {
            let c = v.comic.as_ref().unwrap();
            c.book_start(c.current).unwrap().chapter
        };
        // Words that go across a line are found.
        let wanted = pattern("paragraph 30 of the chapter two, with words enough");
        assert!(v.search(&wanted, true, SearchFrom::Page));
        wait_comic(&mut v);
        assert_eq!(chapter(&v), 1);
        assert!(
            v.note
                .as_deref()
                .is_some_and(|n| n.starts_with("Found on page")),
            "{:?}",
            v.note
        );
        assert!(marked(&v));
        press(&mut v, KeyCode::Char('}'));
        wait_comic(&mut v);
        assert_eq!(v.note.as_deref(), Some("Not found"));
        // In a larger type the pages are others: the search reads them anew.
        press(&mut v, KeyCode::Char('+'));
        wait_comic(&mut v);
        press(&mut v, KeyCode::Home);
        wait_comic(&mut v);
        assert!(v.search(&wanted, true, SearchFrom::Page));
        wait_comic(&mut v);
        assert_eq!(chapter(&v), 1);
        assert!(marked(&v));
    }

    #[test]
    fn enter_shows_the_notes_of_a_page_of_a_book_and_its_links_are_followed() {
        BOOK_PAGES.set(true);
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("notes.epub");
        let filler =
            "<p>Words to fill the page and push what follows to another one.</p>".repeat(60);
        let book = epub::test_books::picture_book(
            &format!(
                "<p>A call<a epub:type=\"noteref\" href=\"#fn1\">1</a> and <a href=\"#far\">a link</a>.</p>\
                 {filler}<p id=\"far\">Far.</p>\
                 <aside epub:type=\"footnote\" id=\"fn1\"><p>The aside note.</p></aside>"
            ),
            &[],
        );
        std::fs::write(&path, book).unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        BOOK_PAGES.set(false);
        v.page = 20;
        v.width = 80;
        wait_comic(&mut v);
        // The first page of the chapter, after the title page.
        while v.picture().is_some_and(|p| {
            !p.links()
                .iter()
                .any(|l| matches!(l.to, image::LinkTo::Note { .. }))
        }) {
            press(&mut v, KeyCode::Char(' '));
            wait_comic(&mut v);
        }
        let from = v.comic.as_ref().unwrap().current;
        press(&mut v, KeyCode::Enter);
        let notes = v.reader.as_ref().unwrap().notes_view.clone();
        assert_eq!(
            notes.map(|(n, _)| n),
            Some(vec![("1".to_string(), "The aside note.".to_string())])
        );
        // Any other key closes them, and turns no page.
        press(&mut v, KeyCode::Char('x'));
        assert!(v.reader.as_ref().unwrap().notes_view.is_none());
        assert_eq!(v.comic.as_ref().unwrap().current, from);
        // The link leads to the page of its place; Backspace comes back.
        let to = v
            .picture()
            .unwrap()
            .links()
            .iter()
            .find(|l| matches!(l.to, image::LinkTo::Page { .. }))
            .map(|l| l.to.clone())
            .unwrap();
        v.follow_link(to);
        wait_comic(&mut v);
        let there = v.comic.as_ref().unwrap().current;
        assert!(there > from);
        assert!(
            v.note
                .as_deref()
                .is_some_and(|n| n.ends_with("(Backspace: back)")),
            "{:?}",
            v.note
        );
        press(&mut v, KeyCode::Backspace);
        wait_comic(&mut v);
        assert_eq!(v.comic.as_ref().unwrap().current, from);
        // A page with no call says so.
        v.go_to_page(there, false);
        wait_comic(&mut v);
        press(&mut v, KeyCode::Enter);
        assert_eq!(v.note.as_deref(), Some("No notes are called on this page"));
    }

    #[test]
    fn j_turns_the_joining_of_cut_paragraphs_off_and_on_in_both_modes() {
        let long = "Dante disse que Ulisses, depois de tantas viagens e de tantos anos longe de \
                    casa e da mulher, partira de novo com os poucos companheiros que lhe \
                    restavam e afirmara ter viajado até";
        let book = epub::test_books::picture_book(
            &format!("<p>{long}</p><p>o Purgatório (Inferno XXVI).</p>"),
            &[],
        );
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("cut.epub");
        std::fs::write(&path, &book).unwrap();
        let joined = |v: &Viewer| v.joined == 1;
        let mut v = Viewer::open(path.clone(), LOAD).unwrap();
        assert!(joined(&v));
        press(&mut v, KeyCode::Char('j'));
        assert!(!joined(&v));
        assert_eq!(
            v.note.as_deref(),
            Some("The paragraphs as the book has them (J: join those a conversion cut)")
        );
        press(&mut v, KeyCode::Char('J'));
        assert!(joined(&v));
        assert_eq!(
            v.note.as_deref(),
            Some("1 paragraph a conversion cut was joined (J: as the book has them)")
        );
        // In pages: laid out again, the text with them.
        BOOK_PAGES.set(true);
        let mut v = Viewer::open(path, LOAD).unwrap();
        BOOK_PAGES.set(false);
        v.page = 20;
        v.width = 80;
        wait_comic(&mut v);
        press(&mut v, KeyCode::Char('j'));
        wait_comic(&mut v);
        assert!(v.is_book_pages() && v.mode == ViewMode::Image);
        assert!(!joined(&v));
        assert!(v.picture().is_some());
    }

    #[test]
    fn y_goes_through_the_book_s_fonts_noto_serif_and_those_chosen() {
        use typeset::protocol::Font;
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("long.epub");
        std::fs::write(&path, epub::test_books::long_book()).unwrap();
        let font = tmp.path().join("Chosen Face.ttf");
        std::fs::write(&font, typeset::fonts::tests::BOLD).unwrap();
        let missing = "No Family Is Named Like This 0x5eed";
        typeset::choice::set_wanted(&[font.to_string_lossy().into_owned(), missing.into()]);
        BOOK_PAGES.set(true);
        let mut v = Viewer::open(path, LOAD).unwrap();
        BOOK_PAGES.set(false);
        typeset::choice::set_wanted(&[]);
        v.page = 20;
        v.width = 80;
        wait_comic(&mut v);
        let not_found = format!("; not found: {missing}");
        for (font, name) in [
            (Font::SERIF, "Noto Serif"),
            (Font::chosen(0), "Chosen Face"),
            (Font::BOOK, "the book's own"),
        ] {
            press(&mut v, KeyCode::Char('Y'));
            assert_eq!(v.book_font, font);
            assert_eq!(
                v.note.as_deref(),
                Some(format!("The font: {name} (Y: the next){not_found}").as_str())
            );
            wait_comic(&mut v);
            assert!(v.picture().is_some(), "{name}");
        }
        // y still copies the path.
        assert_eq!(press(&mut v, KeyCode::Char('y')), Action::CopyPath);
    }

    #[test]
    fn without_graphics_an_epub_opens_as_its_text() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("long.epub");
        std::fs::write(&path, epub::test_books::long_book()).unwrap();
        let v = Viewer::open(path, LOAD).unwrap();
        assert!(!v.is_book_pages());
        assert_eq!(v.mode, ViewMode::Rendered);
    }

    #[test]
    fn a_pdf_opens_with_v_as_pages_turned_as_a_comic_is() {
        let tmp = crate::testing::tempdir();
        // Told by its first bytes, not by its name.
        let path = pdf_file(tmp.path(), "report.bin", 3);
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.page = 10;
        v.width = 80;
        wait_comic(&mut v);
        assert!(v.is_pdf());
        assert_eq!(v.mode, ViewMode::Image);
        assert_eq!(v.comic_page(), Some((1, 3)));
        let info = v.image_info().unwrap();
        assert_eq!(info.format, image::Format::Pdf);
        // Without graphics, drawn at `KEEP` pixels on its longest side; the
        // header has no name for the page.
        assert_eq!(v.picture().map(image::Picture::size), Some((791, 1024)));
        assert_eq!(v.comic_page_name(), None);
        press(&mut v, KeyCode::Char(' '));
        wait_comic(&mut v);
        assert_eq!(v.comic_page(), Some((2, 3)));
        press(&mut v, KeyCode::End);
        wait_comic(&mut v);
        assert_eq!(v.comic_page(), Some((3, 3)));
        press(&mut v, KeyCode::Right);
        assert_eq!(v.note.as_deref(), Some("The last page of the PDF"));
        press(&mut v, KeyCode::Home);
        wait_comic(&mut v);
        press(&mut v, KeyCode::Left);
        assert_eq!(v.note.as_deref(), Some("The first page of the PDF"));
        v.goto_page(9);
        assert_eq!(v.note.as_deref(), Some("No page 9: the PDF has 3"));
        // No panels in a PDF: `]` and the grid do nothing.
        press(&mut v, KeyCode::Char(']'));
        press(&mut v, KeyCode::Char('4'));
        assert_eq!((v.comic_page(), v.comic_grid()), (Some((1, 3)), false));
        // I: its report.
        press(&mut v, KeyCode::Char('I'));
        assert_eq!(
            v.note.as_deref(),
            Some("The report on the PDF (I: back to the pages)")
        );
        let doc = v.md.as_ref().unwrap();
        let all: Vec<String> = (0..doc.line_count())
            .map(|i| doc.line(i).to_string())
            .collect();
        let all = all.join("\n");
        assert!(all.contains("PDF") && !all.contains("ComicInfo"), "{all}");
    }

    #[test]
    fn a_pdf_pairs_its_pages_and_reads_its_way_as_it_says_and_tells_of_itself() {
        let _kept = KeptBooks::new();
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("manga.pdf");
        let kids: Vec<String> = (0..4).map(|i| format!("{} 0 R", 10 + i)).collect();
        let mut objects = vec![
            (
                1,
                "<< /Type /Catalog /Pages 2 0 R /PageLayout /TwoPageLeft \
                 /ViewerPreferences << /Direction /R2L >> >>"
                    .to_string(),
            ),
            (
                2,
                format!("<< /Type /Pages /Kids [{}] /Count 4 >>", kids.join(" ")),
            ),
            (3, pdf::testing::stream("0 0 0 rg 0 0 100 100 re f")),
            (
                4,
                "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] \
                 /A << /S /URI /URI (https://example.com/\x1b[2J) >> >>"
                    .into(),
            ),
            (5, "<< /Title (Volume \\(1\\)) /Author (Ana) >>".into()),
        ];
        for i in 0..4 {
            let annots = if i == 0 { "/Annots [4 0 R]" } else { "" };
            objects.push((
                10 + i,
                format!(
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Contents 3 0 R {annots} >>"
                ),
            ));
        }
        std::fs::write(&path, pdf::testing::raw_with(&objects, "/Info 5 0 R")).unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.page = 10;
        wait_comic(&mut v);
        v.set_picture_place(Some(PicturePlace {
            area: (0, 0, 40, 10),
            cell: (1, 2),
        }));
        wait_comic(&mut v);
        let at = |v: &Viewer| (v.comic_page().unwrap().0, v.comic_right());
        // Paired from the first page, read from right to left.
        assert_eq!(at(&v), (1, Some(2)));
        assert!(v.comic_rtl());
        press(&mut v, KeyCode::Char(' '));
        wait_comic(&mut v);
        assert_eq!(at(&v), (3, Some(4)));
        // M against what it says is kept as a choice.
        press(&mut v, KeyCode::Char('M'));
        assert!(!v.comic_rtl());
        press(&mut v, KeyCode::Char('I'));
        let doc = v.md.as_ref().unwrap();
        let all: Vec<String> = (0..doc.line_count())
            .map(|i| doc.line(i).to_string())
            .collect();
        let all = all.join("\n");
        for said in [
            "Left to right, chosen with M",
            "Version",
            "1.7",
            "TwoPageLeft; two pages show paired from the first page",
            "Right to left (/R2L)",
            "Volume (1)",
            "Ana",
            "Not encrypted.",
            "Links outside",
            "https://example.com/",
        ] {
            assert!(all.contains(said), "{said}: {all}");
        }
        // The process that read it is shut in, on Linux.
        if cfg!(target_os = "linux") {
            assert!(all.contains("Shut in by the kernel"), "{all}");
        }
        assert!(!all.contains('\x1b'), "{all}");
    }

    #[test]
    fn the_report_says_how_the_pdf_reader_is_shut_in() {
        use worker::sandbox::Shut;
        let shut = |landlock, seccomp| pdf_shut_in(Shut { landlock, seccomp });
        assert_eq!(
            shut(Some(6), true),
            "Shut in by the kernel: Landlock (ABI 6) and seccomp"
        );
        assert_eq!(
            shut(None, true),
            "Shut in by the kernel: seccomp (no Landlock here)"
        );
        assert_eq!(
            shut(Some(3), false),
            "Shut in by the kernel: Landlock (ABI 3)"
        );
        assert!(shut(None, false).starts_with("Not shut in"));
    }

    #[test]
    fn a_pdf_asks_for_its_password_three_times_then_shows_its_bytes() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("secret.pdf");
        let streams = [(pdf::testing::SQUARE, false)];
        std::fs::write(&path, pdf::testing::encrypted(&streams, "sesame")).unwrap();
        let mut v = Viewer::open(path.clone(), LOAD).unwrap();
        wait_comic(&mut v);
        assert_eq!(v.note.as_deref(), Some("This PDF needs a password"));
        assert_eq!(
            v.take_password_request().as_deref(),
            Some("PASSWORD of this PDF: ")
        );
        // Asked once.
        assert_eq!(v.take_password_request(), None);
        for n in 2..=3 {
            v.give_pdf_password("wrong".into());
            wait_comic(&mut v);
            assert_eq!(v.note.as_deref(), Some("Not the password of this PDF"));
            let label = v.take_password_request().unwrap();
            assert!(label.contains(&format!("({n} of 3)")), "{label}");
        }
        v.give_pdf_password("wrong".into());
        wait_comic(&mut v);
        assert_eq!(
            v.note.as_deref(),
            Some("No password given opened this PDF: showing its bytes")
        );
        assert_eq!(v.mode, ViewMode::Hex);
        assert!(!v.is_pdf());
        // The right one opens it.
        let mut v = Viewer::open(path.clone(), LOAD).unwrap();
        wait_comic(&mut v);
        assert!(v.take_password_request().is_some());
        v.give_pdf_password("sesame".into());
        wait_comic(&mut v);
        assert_eq!(v.comic_page(), Some((1, 1)));
        assert!(v.picture().is_some());
        // Esc at the question: its bytes.
        let mut v = Viewer::open(path, LOAD).unwrap();
        wait_comic(&mut v);
        assert!(v.take_password_request().is_some());
        v.refuse_pdf_password();
        assert_eq!(
            v.note.as_deref(),
            Some("This PDF needs a password: showing its bytes")
        );
    }

    #[test]
    fn what_is_not_a_pdf_or_is_not_here_is_not_read_as_one() {
        let tmp = crate::testing::tempdir();
        // It starts as one, and is not.
        let path = tmp.path().join("broken.pdf");
        std::fs::write(&path, b"%PDF-1.7\nnothing more").unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        wait_comic(&mut v);
        assert_eq!(
            v.note.as_deref(),
            Some("Not a PDF that can be read: showing its bytes")
        );
        assert_eq!(v.mode, ViewMode::Hex);
        // Named so, and text.
        let path = tmp.path().join("notes.pdf");
        std::fs::write(&path, b"just words").unwrap();
        let v = Viewer::open(path, LOAD).unwrap();
        assert_eq!(
            (v.mode, v.note.as_deref(), v.is_pdf()),
            (ViewMode::Text, None, false)
        );
        // Autoview draws its first page, small, and leaves the rest for V.
        let path = pdf_file(tmp.path(), "a.pdf", 1);
        let autoview = LoadOptions {
            asked: false,
            ..LOAD
        };
        let mut v = Viewer::open(path.clone(), autoview).unwrap();
        assert!(!v.is_pdf());
        wait_picture(&mut v);
        assert_eq!(v.mode, ViewMode::Image);
        let (w, h) = v.picture().unwrap().size();
        assert!(
            w.max(h) <= image::KEEP_GRAPHICS
                && u64::from(w) * u64::from(h) <= image::AUTOVIEW.pixels
        );
        assert_eq!(v.image_info.as_ref().unwrap().format, image::Format::Pdf);
        // With a password: the bytes, and V.
        let locked = tmp.path().join("locked.pdf");
        let streams = [(pdf::testing::SQUARE, false)];
        std::fs::write(&locked, pdf::testing::encrypted(&streams, "secret")).unwrap();
        let mut v = Viewer::open(locked, autoview).unwrap();
        wait_picture(&mut v);
        assert_eq!(v.mode, ViewMode::Hex);
        assert_eq!(
            v.note.as_deref(),
            Some("A PDF with a password: V shows it as a PDF")
        );
        // From an archive or a remote machine: it says what to do.
        let bytes = std::fs::read(&path).unwrap();
        let v = Viewer::from_file(path, bytes.len() as u64, bytes, LOAD);
        assert_eq!(v.note.as_deref(), Some(PDF_ELSEWHERE));
    }

    /// The color of the top left corner of the picture on the screen.
    fn corner(v: &Viewer) -> [u8; 3] {
        let rgba = v.picture().unwrap().scaled(10, 10);
        [rgba[0], rgba[1], rgba[2]]
    }

    #[test]
    fn a_pdf_turns_loses_its_margins_and_goes_dark() {
        let _kept = KeptBooks::new();
        let tmp = crate::testing::tempdir();
        let path = pdf_file(tmp.path(), "a.pdf", 2);
        let mut v = Viewer::open(path.clone(), LOAD).unwrap();
        v.page = 10;
        v.width = 80;
        wait_comic(&mut v);
        let size = |v: &Viewer| v.picture().map(image::Picture::size);
        assert_eq!(size(&v), Some((791, 1024)));
        // A quarter turn: as wide as it was tall.
        press(&mut v, KeyCode::Char('>'));
        wait_comic(&mut v);
        assert_eq!(size(&v), Some((1024, 791)));
        assert_eq!(v.pdf_view_words(), ["turned 90\u{b0}"]);
        assert_eq!(
            v.note.as_deref(),
            Some("The pages turned 90\u{b0} (> and < turn them)")
        );
        press(&mut v, KeyCode::Char('<'));
        press(&mut v, KeyCode::Char('<'));
        wait_comic(&mut v);
        assert_eq!(v.pdf_view_words(), ["turned 270\u{b0}"]);
        press(&mut v, KeyCode::Char('>'));
        wait_comic(&mut v);
        assert_eq!(size(&v), Some((791, 1024)));
        assert!(v.pdf_view_words().is_empty());
        // X: only where the ink is (the square at the bottom left and the
        // line of text above it), as large as fits.
        press(&mut v, KeyCode::Char('x'));
        wait_comic(&mut v);
        // The ink is some 280 points wide (the square, then "Xylem" from
        // 200) and 430 high (from the text to the foot of the page).
        let (w, h) = size(&v).unwrap();
        let shape = f64::from(w) / f64::from(h);
        assert!(h == 1024 && (shape - 0.65).abs() < 0.05, "{w} x {h}");
        assert_eq!(v.pdf_view_words(), ["margins cut"]);
        press(&mut v, KeyCode::Char('X'));
        wait_comic(&mut v);
        assert_eq!(size(&v), Some((791, 1024)));
        // N: the white paper goes black.
        assert_eq!(corner(&v), [255, 255, 255]);
        press(&mut v, KeyCode::Char('n'));
        wait_comic(&mut v);
        assert_eq!(corner(&v), [0, 0, 0]);
        assert_eq!(v.pdf_view_words(), ["night"]);
        press(&mut v, KeyCode::Char('n'));
        wait_comic(&mut v);
        assert_eq!(corner(&v), [255, 255, 255]);
        // R keeps the turn: opened again, the pages are turned.
        press(&mut v, KeyCode::Char('>'));
        wait_comic(&mut v);
        press(&mut v, KeyCode::Char('R'));
        drop(v);
        assert_eq!(crate::reading::load().books[0].turns, 1);
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.page = 10;
        v.width = 80;
        wait_comic(&mut v);
        assert_eq!(v.pdf_view_words(), ["turned 90\u{b0}"]);
        assert_eq!(size(&v), Some((1024, 791)));
    }

    #[test]
    fn a_pdf_has_contents_chapters_labels_links_and_a_way_back() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("book.pdf");
        std::fs::write(&path, pdf::testing::book()).unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.page = 30;
        v.width = 20;
        wait_comic(&mut v);
        // The footer says the PDF's own name of the page.
        assert_eq!(v.pdf_page_label().as_deref(), Some("i"));
        // Tab: the contents, at the entry of the page on the screen.
        press(&mut v, KeyCode::Tab);
        let (names, current) = v.pdf_contents_names();
        assert_eq!(names, ["One", "  Sub", "Dois"]);
        assert_eq!(current, 0);
        assert!(v.pdf_contents.is_some());
        press(&mut v, KeyCode::Down);
        press(&mut v, KeyCode::Enter);
        wait_comic(&mut v);
        assert!(v.pdf_contents.is_none());
        assert_eq!(v.comic_page(), Some((3, 3)));
        assert_eq!(
            v.note.as_deref(),
            Some("Contents: page A-1 (3) (Backspace: back)")
        );
        assert_eq!(v.pdf_page_label().as_deref(), Some("A-1"));
        // Backspace: back where the jump began.
        press(&mut v, KeyCode::Backspace);
        wait_comic(&mut v);
        assert_eq!(v.comic_page(), Some((1, 3)));
        assert_eq!(v.note.as_deref(), Some("Back at page i (1)"));
        // ] and [: the entries of the contents, in the order of the pages.
        press(&mut v, KeyCode::Char(']'));
        wait_comic(&mut v);
        assert_eq!(v.comic_page(), Some((2, 3)));
        press(&mut v, KeyCode::Char(']'));
        wait_comic(&mut v);
        assert_eq!(v.comic_page(), Some((3, 3)));
        press(&mut v, KeyCode::Char(']'));
        assert_eq!(v.note.as_deref(), Some("No chapter after this page"));
        press(&mut v, KeyCode::Char('['));
        wait_comic(&mut v);
        assert_eq!(v.comic_page(), Some((2, 3)));
        // g: a label, a number, a part.
        v.goto_pdf("a-1");
        wait_comic(&mut v);
        assert_eq!(v.comic_page(), Some((3, 3)));
        v.goto_pdf("1");
        wait_comic(&mut v);
        assert_eq!(v.comic_page(), Some((1, 3)));
        v.goto_pdf("50%");
        wait_comic(&mut v);
        assert_eq!(v.comic_page(), Some((2, 3)));
        v.goto_pdf("\u{1b}[2Jxx");
        assert_eq!(v.note.as_deref(), Some("No page  [2Jxx: the PDF has 3"));
        // The links of the first page, on its picture.
        v.goto_pdf("1");
        wait_comic(&mut v);
        let picture = v.picture().unwrap();
        let to_page = picture.link_at((0.05, 0.95)).cloned();
        assert!(
            matches!(to_page, Some(image::LinkTo::Page { index: 2, .. })),
            "{to_page:?}"
        );
        let uri = picture.link_at((0.25, 0.05)).cloned().unwrap();
        let launch = picture.link_at((0.9, 0.05)).cloned().unwrap();
        assert_eq!(picture.link_at((0.5, 0.5)), None);
        v.follow_link(uri);
        assert_eq!(
            v.note.as_deref(),
            Some("A link to https://example.com (Xylem opens no address)")
        );
        v.follow_link(launch);
        assert_eq!(
            v.note.as_deref(),
            Some("A link to the action Launch: Xylem does not do it")
        );
        v.follow_link(to_page.unwrap());
        wait_comic(&mut v);
        assert_eq!(v.comic_page(), Some((3, 3)));
        press(&mut v, KeyCode::Backspace);
        wait_comic(&mut v);
        assert_eq!(v.comic_page(), Some((1, 3)));
        // Backspace with no jump to go back from: the page before, as ever.
        press(&mut v, KeyCode::Backspace);
        assert_eq!(v.note.as_deref(), Some("The first page of the PDF"));
    }

    #[test]
    fn a_pdf_without_contents_says_so() {
        let tmp = crate::testing::tempdir();
        let path = pdf_file(tmp.path(), "plain.pdf", 2);
        let mut v = Viewer::open(path, LOAD).unwrap();
        wait_comic(&mut v);
        press(&mut v, KeyCode::Tab);
        assert_eq!(v.note.as_deref(), Some("This PDF has no contents"));
        assert!(v.pdf_contents.is_none());
        press(&mut v, KeyCode::Char(']'));
        assert_eq!(v.note.as_deref(), Some("This PDF has no contents"));
        assert_eq!(v.pdf_page_label(), None);
    }

    /// Whether the picture on the screen has a pixel of the yellow a match
    /// is marked with.
    fn marked(v: &Viewer) -> bool {
        let p = v.picture().unwrap();
        let (w, h) = p.size();
        p.scaled(w, h)
            .chunks(4)
            .any(|px| px[0] > 200 && px[1] > 100 && px[2] < 100)
    }

    #[test]
    fn a_search_goes_through_the_pages_of_a_pdf_and_marks_the_match() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("t.pdf");
        std::fs::write(
            &path,
            pdf::testing::texts(&["alpha", "beta gamma", "gamma"]),
        )
        .unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.page = 30;
        v.width = 20;
        wait_comic(&mut v);
        let gamma = Pattern::new(&SearchSpec {
            text: "GAMMA".into(),
            case_sensitive: false,
            hex: false,
            regex: false,
            unicode: false,
        })
        .unwrap();
        assert!(v.search(&gamma, true, SearchFrom::Page));
        wait_comic(&mut v);
        assert_eq!(v.comic_page(), Some((2, 3)));
        assert_eq!(
            v.note.as_deref(),
            Some("Found on page 2 (} {: the next and the one before)")
        );
        assert!(marked(&v));
        // Space turns the page, as ever.
        press(&mut v, KeyCode::Char(' '));
        wait_comic(&mut v);
        assert_eq!(v.comic_page(), Some((3, 3)));
        press(&mut v, KeyCode::PageUp);
        wait_comic(&mut v);
        press(&mut v, KeyCode::Char('}'));
        wait_comic(&mut v);
        assert_eq!(v.comic_page(), Some((3, 3)));
        press(&mut v, KeyCode::Char('}'));
        wait_comic(&mut v);
        assert_eq!(v.note.as_deref(), Some("Not found"));
        press(&mut v, KeyCode::Char('{'));
        wait_comic(&mut v);
        assert_eq!(v.comic_page(), Some((2, 3)));
        // Esc stops a search still going.
        let none = Pattern::new(&SearchSpec {
            text: "zzz".into(),
            case_sensitive: false,
            hex: false,
            regex: false,
            unicode: false,
        })
        .unwrap();
        v.search(&none, true, SearchFrom::Edge);
        if v.table_busy() {
            press(&mut v, KeyCode::Esc);
            assert_eq!(v.note.as_deref(), Some("Search stopped"));
        }
        v.search(&none, true, SearchFrom::Edge);
        wait_comic(&mut v);
        assert_eq!(v.note.as_deref(), Some("Not found"));
    }

    #[test]
    fn t_shows_the_text_of_a_pdf_and_comes_back_to_its_page() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("t.pdf");
        std::fs::write(&path, pdf::testing::texts(&["alpha", "beta"])).unwrap();
        let mut v = Viewer::open(path.clone(), LOAD).unwrap();
        v.page = 30;
        v.width = 40;
        wait_comic(&mut v);
        press(&mut v, KeyCode::End);
        wait_comic(&mut v);
        press(&mut v, KeyCode::Char('T'));
        wait_comic(&mut v);
        assert_eq!(v.mode, ViewMode::Rendered);
        assert_eq!(
            v.note.as_deref(),
            Some("The text of the PDF (T: the pages)")
        );
        let doc = v.md.as_ref().unwrap();
        let all: Vec<String> = (0..doc.line_count())
            .map(|i| doc.line(i).to_string())
            .collect();
        let all = all.join("\n");
        for want in [
            "\u{2014} page 1 \u{2014}",
            "alpha",
            "\u{2014} page 2 \u{2014}",
            "beta",
        ] {
            assert!(all.contains(want), "{want} in {all}");
        }
        press(&mut v, KeyCode::Char('t'));
        wait_comic(&mut v);
        assert_eq!(v.mode, ViewMode::Image);
        assert_eq!(v.comic_page(), Some((2, 2)));
        // A terminal without graphics: the text first.
        PDF_TEXT_FIRST.set(true);
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.page = 30;
        v.width = 40;
        wait_comic(&mut v);
        PDF_TEXT_FIRST.set(false);
        assert_eq!(v.mode, ViewMode::Rendered);
        press(&mut v, KeyCode::Char('T'));
        wait_comic(&mut v);
        assert_eq!(v.mode, ViewMode::Image);
        assert_eq!(v.comic_page(), Some((1, 2)));
    }

    #[test]
    fn a_pdf_with_no_text_says_so() {
        let tmp = crate::testing::tempdir();
        let path = pdf_file(tmp.path(), "scan.pdf", 2);
        let square: &[u8] = b"0 0 0 rg 0 0 9 9 re f";
        std::fs::write(&path, pdf::testing::pdf(&[(square, false); 2])).unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        wait_comic(&mut v);
        let any = Pattern::new(&SearchSpec {
            text: "a".into(),
            case_sensitive: false,
            hex: false,
            regex: false,
            unicode: false,
        })
        .unwrap();
        v.search(&any, true, SearchFrom::Edge);
        wait_comic(&mut v);
        assert_eq!(
            v.note.as_deref(),
            Some("This PDF has no text (scanned pages?)")
        );
    }

    #[test]
    fn h_d_and_t_on_a_pdf_come_back_to_its_pages() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("t.pdf");
        std::fs::write(&path, pdf::testing::texts(&["alpha", "beta"])).unwrap();
        let mut v = Viewer::open(path, LOAD).unwrap();
        v.page = 30;
        v.width = 80;
        wait_comic(&mut v);
        let mut modes = Vec::new();
        for k in ['H', 'H', 'H', 'D', 'D', 'H', 'T', 'D', 'T'] {
            press(&mut v, KeyCode::Char(k));
            wait_comic(&mut v);
            modes.push(v.mode);
        }
        use ViewMode::{Dump, Hex, Image, Strings};
        assert_eq!(
            modes,
            [Hex, Dump, Strings, Dump, Image, Hex, Image, Dump, Image]
        );
        assert!(v.picture().is_some());
        // From the text of the PDF, the bytes and back to the text.
        press(&mut v, KeyCode::Char('T'));
        wait_comic(&mut v);
        assert_eq!(v.mode, ViewMode::Rendered);
        press(&mut v, KeyCode::Char('H'));
        assert_eq!(v.mode, Hex);
        press(&mut v, KeyCode::Char('T'));
        assert_eq!(v.mode, ViewMode::Rendered);
        press(&mut v, KeyCode::Char('T'));
        wait_comic(&mut v);
        assert_eq!(v.mode, Image);
    }

    // ---------------------------------------------------------------- links of a Markdown file

    /// A Markdown file at `dir/name`, opened with V on a screen of 10 rows.
    fn md_at(dir: &Path, name: &str, text: &str) -> Viewer {
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap();
        let mut v = Viewer::open(path, LoadOptions::view(1 << 20)).unwrap();
        (v.page, v.width) = (10, 80);
        assert_eq!(v.mode, ViewMode::Rendered);
        v
    }

    /// Many paragraphs, so that a heading after them is off the screen.
    fn filler() -> String {
        (0..40).map(|i| format!("Paragraph {i}.\n\n")).collect()
    }

    #[test]
    fn a_relative_link_opens_the_other_file_at_its_heading_and_backspace_returns() {
        let tmp = crate::testing::tempdir();
        let setup = format!("# Setup\n\n{f}## Install\n\nRun it.\n\n{f}", f = filler());
        std::fs::write(tmp.path().join("setup.md"), setup).unwrap();
        let mut v = md_at(
            tmp.path(),
            "a.md",
            "# A\n\nSee [the setup](setup.md#install) first.\n",
        );
        assert!(v.follows_links());
        assert!(
            shown(&mut v, 10)
                .iter()
                .any(|l| l.contains("<setup.md#install>")),
            "the address still shows: {:?}",
            shown(&mut v, 10)
        );
        assert!(!v.md_link_chosen() && !v.can_go_back());
        press(&mut v, KeyCode::Tab);
        assert!(v.md_link_chosen());
        assert_eq!(press(&mut v, KeyCode::Enter), Action::None);
        assert!(v.path.ends_with("setup.md"), "{:?}", v.path);
        assert_eq!(v.mode, ViewMode::Rendered);
        assert!(
            shown(&mut v, 1)[0].contains("Install"),
            "{:?}",
            shown(&mut v, 3)
        );
        assert!(v.can_go_back());
        press(&mut v, KeyCode::Backspace);
        assert!(v.path.ends_with("a.md"), "{:?}", v.path);
        assert_eq!(v.top, 0);
        assert_eq!(v.jump, Some(0), "the link followed is chosen again");
        assert!(!v.can_go_back());
        press(&mut v, KeyCode::Backspace);
        assert_eq!(v.note.as_deref(), Some("Nothing to go back to"));
        // A link to the file alone opens it at its start.
        let mut v = md_at(tmp.path(), "b.md", "[Setup](./setup.md)\n");
        press(&mut v, KeyCode::Tab);
        press(&mut v, KeyCode::Enter);
        assert!(v.path.ends_with("setup.md"));
        assert_eq!(v.top, 0);
    }

    #[test]
    fn an_anchor_scrolls_to_its_heading_and_backspace_returns() {
        let tmp = crate::testing::tempdir();
        let text = format!(
            "# Top\n\nGo [far](#far-away-1), or [nowhere](#nothing-here).\n\n{f}## Far away\n\nOne.\n\n## Far away\n\nTwo.\n\n{f}",
            f = filler()
        );
        let mut v = md_at(tmp.path(), "a.md", &text);
        press(&mut v, KeyCode::Tab);
        press(&mut v, KeyCode::Enter);
        // Two headings with one anchor: the second is `-1`, as on GitHub.
        let shown = shown(&mut v, 4);
        assert!(shown[0].contains("Far away"), "{shown:?}");
        assert!(shown.iter().any(|l| l.contains("Two.")), "{shown:?}");
        assert!(v.path.ends_with("a.md"));
        press(&mut v, KeyCode::Backspace);
        assert_eq!(v.top, 0);
        // To a heading that is not there: the view stays.
        press(&mut v, KeyCode::Tab);
        press(&mut v, KeyCode::Enter);
        assert_eq!(v.top, 0);
        assert_eq!(
            v.note.as_deref(),
            Some("No heading by that name in this file")
        );
        assert!(!v.can_go_back());
    }

    #[test]
    fn enter_closes_a_markdown_file_with_no_link_chosen() {
        let tmp = crate::testing::tempdir();
        let mut v = md_at(tmp.path(), "a.md", "[Setup](setup.md)\n");
        assert_eq!(press(&mut v, KeyCode::Enter), Action::Close);
        let mut v = md_at(tmp.path(), "b.md", "Nothing to follow.\n");
        assert!(!v.follows_links());
        assert_eq!(press(&mut v, KeyCode::Enter), Action::Close);
    }

    #[test]
    fn links_that_are_never_followed_are_no_links_to_choose() {
        let tmp = crate::testing::tempdir();
        std::fs::write(tmp.path().join("notes.txt"), "text").unwrap();
        let text = "[web](https://example.com/a.md) [file](file:///etc/a.md) \
            [mail](mailto:a@example.com) [abs](/etc/a.md) [net](//host/a.md) \
            [drive](C:/a.md) [back](a\\b.md) [query](a.md?x=1) [txt](notes.txt) \
            [dir](sub/) [empty](#)\n";
        let mut v = md_at(tmp.path(), "a.md", text);
        assert!(v.md.as_ref().unwrap().jumps().is_empty());
        assert!(!v.follows_links());
        let shown = shown(&mut v, 10).join(" ");
        for address in [
            "<https://example.com/a.md>",
            "<file:///etc/a.md>",
            "<notes.txt>",
        ] {
            assert!(shown.contains(address), "{address} in {shown}");
        }
        assert_eq!(press(&mut v, KeyCode::Tab), Action::None);
        assert!(v.path.ends_with("a.md"));
    }

    /// Follows the only link of `v`, which may not be: the view stays, and
    /// the note says why.
    fn refused(mut v: Viewer, why: &str) {
        press(&mut v, KeyCode::Tab);
        press(&mut v, KeyCode::Enter);
        assert!(v.path.ends_with("a.md"), "{:?}", v.path);
        assert_eq!(v.note.as_deref(), Some(why));
        assert!(!v.can_go_back());
    }

    #[test]
    fn a_link_out_of_the_first_folder_or_too_big_is_not_followed() {
        let tmp = crate::testing::tempdir();
        let root = tmp.path().join("root");
        std::fs::create_dir_all(root.join("sub")).unwrap();
        std::fs::write(tmp.path().join("out.md"), "# Out\n").unwrap();
        let out = "This link leads out of the folder of the first file: not followed";
        refused(md_at(&root, "a.md", "[out](../out.md)\n"), out);
        refused(md_at(&root, "a.md", "[out](sub/../../out.md)\n"), out);
        refused(
            md_at(&root, "a.md", "[none](missing.md)\n"),
            "The file this link leads to is not there",
        );
        // Over the limit of Markdown.
        let big = vec![b'a'; markdown::MAX_INPUT + 1];
        std::fs::write(root.join("big.md"), big).unwrap();
        let mut v = md_at(&root, "a.md", "[big](big.md)\n");
        press(&mut v, KeyCode::Tab);
        press(&mut v, KeyCode::Enter);
        assert!(v.path.ends_with("a.md"));
        assert!(
            v.note
                .as_deref()
                .is_some_and(|n| n.starts_with("Not followed: Over")),
            "{:?}",
            v.note
        );
        // A folder named as Markdown is not a file.
        std::fs::create_dir_all(root.join("dir.md")).unwrap();
        let v = md_at(&root, "a.md", "[dir](dir.md)\n");
        let mut w = v;
        press(&mut w, KeyCode::Tab);
        press(&mut w, KeyCode::Enter);
        assert!(w.path.ends_with("a.md"));
        assert!(
            w.note
                .as_deref()
                .is_some_and(|n| n.starts_with("Not followed")),
            "{:?}",
            w.note
        );
        // Inside the folder, deeper, it is followed; and from there, a link
        // back up to the first folder too, never above it.
        std::fs::write(
            root.join("sub/deep.md"),
            "[up](../a.md) [out](../../out.md)\n",
        )
        .unwrap();
        let mut v = md_at(&root, "a.md", "[deep](sub/deep.md)\n");
        press(&mut v, KeyCode::Tab);
        press(&mut v, KeyCode::Enter);
        assert!(v.path.ends_with("sub/deep.md"), "{:?}", v.path);
        press(&mut v, KeyCode::Tab);
        press(&mut v, KeyCode::Tab);
        press(&mut v, KeyCode::Enter);
        assert_eq!(v.note.as_deref(), Some(out));
        assert!(v.path.ends_with("sub/deep.md"));
        press(&mut v, KeyCode::Tab);
        press(&mut v, KeyCode::Enter);
        assert!(v.path.ends_with("a.md"), "{:?}", v.path);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_through_a_symbolic_link_out_of_the_folder_is_not_followed() {
        let tmp = crate::testing::tempdir();
        let root = tmp.path().join("root");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(tmp.path().join("elsewhere")).unwrap();
        std::fs::write(tmp.path().join("elsewhere/x.md"), "# X\n").unwrap();
        std::fs::write(tmp.path().join("secret.txt"), "secret").unwrap();
        std::os::unix::fs::symlink(tmp.path().join("elsewhere"), root.join("dir")).unwrap();
        std::os::unix::fs::symlink(tmp.path().join("elsewhere/x.md"), root.join("x.md")).unwrap();
        std::os::unix::fs::symlink(root.join("../secret.txt"), root.join("s.md")).unwrap();
        std::fs::write(root.join("t.txt"), "text").unwrap();
        std::os::unix::fs::symlink(root.join("t.txt"), root.join("t.md")).unwrap();
        let out = "This link leads out of the folder of the first file: not followed";
        refused(md_at(&root, "a.md", "[x](dir/x.md)\n"), out);
        refused(md_at(&root, "a.md", "[x](x.md)\n"), out);
        refused(md_at(&root, "a.md", "[s](s.md)\n"), out);
        refused(
            md_at(&root, "a.md", "[t](t.md)\n"),
            "This link leads to a file that is not Markdown: not followed",
        );
    }

    #[test]
    fn inside_an_archive_only_anchors_are_followed() {
        let text = format!(
            "[setup](setup.md) [down](#end)\n\n{f}## End\n\n{f}",
            f = filler()
        );
        let mut v = Viewer::from_file(
            PathBuf::from("x.zip/a.md"),
            text.len() as u64,
            text.into_bytes(),
            LoadOptions::view(1 << 20),
        );
        (v.page, v.width) = (10, 80);
        assert!(!v.on_disk && v.follows_links());
        press(&mut v, KeyCode::Tab);
        press(&mut v, KeyCode::Enter);
        assert_eq!(
            v.note.as_deref(),
            Some("Links to other files are not followed inside an archive or on a remote machine")
        );
        press(&mut v, KeyCode::Tab);
        press(&mut v, KeyCode::Enter);
        assert!(
            shown(&mut v, 1)[0].contains("End"),
            "{:?}",
            shown(&mut v, 2)
        );
    }

    #[test]
    fn autoview_follows_no_link() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("a.md");
        std::fs::write(&path, "[s](s.md)\n").unwrap();
        let v = Viewer::open(path, LoadOptions::autoview()).unwrap();
        assert!(!v.follows_links());
    }
}
