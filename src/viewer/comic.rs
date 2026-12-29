//! Comics in the viewer (docs/plans/viewer-comics.md): a CBZ is a ZIP of
//! images in order, read a page at a time and shown as a picture.
//!
//! A comic is hostile like any archive. What it is inside comes from its
//! first bytes, never from its name; its pages are listed in another thread,
//! within the limits of `archive`; each page is read in another thread, up to
//! [`MAX_PAGE`], and decoded within the limits of `image`. Nothing is
//! extracted to the disk.

use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering as AtomicOrdering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};

use super::StopOnDrop;
use super::image;
use crate::archive::{self, Entry, EntryKind, Kind, Listing};

pub(crate) mod info;
pub(crate) mod memory;
pub(crate) mod panels;
pub(crate) mod program;
pub(crate) mod solid;
pub(crate) mod spread;

pub use spread::Sizes;

/// Sets the program that reads comics in RAR, from the options: empty, none.
pub fn set_rar_reader(program: &str) {
    program::set(program);
}

/// The program that reads comics in RAR, if the user named one.
pub fn rar_reader() -> Option<String> {
    program::chosen()
}

/// Where the pages of a comic come from.
#[derive(Clone, PartialEq, Eq)]
pub enum Source {
    /// An archive read here, in Rust.
    Archive(Kind),
    /// A program outside Xylem that takes the commands of 7-Zip (a RAR).
    Program(String),
    /// A PDF, drawn page by page by its process (`super::pdf`), opened with
    /// this password (empty: none).
    Pdf { password: String },
    /// An EPUB, laid out in pages the size of the frame and drawn by its
    /// process (`super::typeset`, docs/plans/viewer-ebook-graphic.md); with
    /// the fonts the person may set it in (`book_fonts`).
    Book { fonts: Vec<String> },
}

impl std::fmt::Debug for Source {
    /// Never the password.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Source::Archive(kind) => write!(f, "Archive({kind:?})"),
            Source::Program(name) => write!(f, "Program({name:?})"),
            Source::Pdf { .. } => f.write_str("Pdf"),
            Source::Book { .. } => f.write_str("Book"),
        }
    }
}

/// What opening a PDF gave: its pages and their sizes in points, its
/// contents and the labels of its pages, or why not.
type PdfOpened = Result<(Pages, Vec<(f32, f32)>, PdfStructure), super::pdf::client::Failure>;

/// The contents of a PDF and the labels of its pages (empty: none), how
/// its pages go together, and its version.
#[derive(Debug, Clone, Default)]
pub struct PdfStructure {
    pub contents: Vec<super::pdf::protocol::Entry>,
    pub labels: Vec<String>,
    pub layout: super::pdf::protocol::Layout,
    /// `/Direction /R2L`.
    pub rtl: bool,
    pub version: String,
    /// How its process is shut in.
    pub shut: super::worker::sandbox::Shut,
}

/// Where the thread that reads a book tells what it opened, and what stops
/// it.
type BookTold = (Sender<BookOpened>, Arc<AtomicBool>);

/// A book as its process opened it, with the fonts the person chose.
type BookOpened =
    Result<(super::typeset::protocol::Opened, BookFonts), super::pdf::client::Failure>;

/// The families of `book_fonts`: those the book's process could read (the
/// number of each among those found, and its name), and the entries not
/// found on this machine.
#[derive(Debug, Clone, Default)]
pub struct BookFonts {
    pub chosen: Vec<(usize, String)>,
    pub missing: Vec<String>,
    /// How many fonts of this machine were taken for letters neither the
    /// book's fonts nor Xylem's have, and whether some letters still have
    /// none.
    pub system: usize,
    pub lacking: bool,
}

/// What a PDF says of itself, for the report, or why it could not be read.
pub type PdfFacts = Result<Vec<(super::pdf::protocol::Fact, String)>, String>;

/// Where the thread that reads a PDF tells what it opened, and then what
/// the PDF says of itself.
struct PdfTold {
    opened: Sender<PdfOpened>,
    facts: Sender<PdfFacts>,
    stop: Arc<AtomicBool>,
}

/// The pages being listed.
enum Listed {
    Archive(Listing<Pages>),
    Program {
        rx: Receiver<Result<Pages, String>>,
        _stop: StopOnDrop,
    },
    /// Opened by the thread that then draws its pages.
    Pdf {
        rx: Receiver<PdfOpened>,
        _stop: StopOnDrop,
    },
    /// Opened by the thread that then lays it out and draws its pages: listed
    /// once it is first laid out.
    Book {
        rx: Receiver<BookOpened>,
        _stop: StopOnDrop,
    },
}

/// The most bytes of one page: over it, the page is not read.
pub const MAX_PAGE: u64 = if cfg!(test) { 1 << 20 } else { 64 << 20 };

/// The bytes read of the start of a comic to tell what it is.
pub const HEAD: u64 = 512;

/// A page asked whole ([`image::MAX_SIDE`]) is kept whole up to this many
/// pixels: making a large page smaller took four times as long as decoding
/// it (a page of 3840 x 5373, on 2026-12-11), and the whole one needs no
/// second reading to be enlarged. Over it, it is kept at
/// [`image::KEEP_GRAPHICS`] a side.
pub const WHOLE_PIXELS: u64 = 24_000_000;

/// The pages read ahead of the one on the screen; one behind it is kept too.
pub const AHEAD: usize = 3;

/// The most bytes of the pages kept decoded besides the one on the screen:
/// over it, no more are read ahead, and the farthest are let go.
pub const KEPT_BYTES: u64 = if cfg!(test) {
    3 * 16 * 16 * 4
} else {
    384 << 20
};

/// Whether `path` is named as a comic. What it is inside is another matter
/// (see [`container`]).
pub fn is_comic(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        ["cbz", "cb7", "cbt", "cbr"]
            .iter()
            .any(|c| e.eq_ignore_ascii_case(c))
    })
}

/// What a comic is inside.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Container {
    Zip,
    SevenZ,
    Tar,
    /// gzip, xz, bzip2 or zstd: a compressed TAR, not read as a comic.
    Compressed,
    Rar,
}

/// What a comic is inside, by its first bytes alone. `None`: none of them.
pub fn container(head: &[u8]) -> Option<Container> {
    if head.starts_with(b"PK\x03\x04") || head.starts_with(b"PK\x05\x06") {
        Some(Container::Zip)
    } else if head.starts_with(b"7z\xBC\xAF\x27\x1C") {
        Some(Container::SevenZ)
    } else if head.starts_with(b"Rar!\x1A\x07\x00") || head.starts_with(b"Rar!\x1A\x07\x01\x00") {
        Some(Container::Rar)
    } else if head.get(257..262) == Some(b"ustar") {
        Some(Container::Tar)
    } else if head.starts_with(b"\x1f\x8b")
        || head.starts_with(b"\xFD7zXZ\x00")
        || head.starts_with(b"BZh")
        || head.starts_with(b"\x28\xB5\x2F\xFD")
    {
        Some(Container::Compressed)
    } else {
        None
    }
}

/// A page: the entry of the archive and its name as the screen shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub path: PathBuf,
    pub name: String,
    /// The size the archive says it has, which may be a lie.
    pub size: u64,
}

/// The pages of a comic, in order, and how many images were left out for
/// being in a format not read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Pages {
    pub pages: Vec<Page>,
    pub skipped: usize,
    /// The entry of `ComicInfo.xml`, if there is one (see [`info`]).
    pub info: Option<PathBuf>,
}

/// The extensions of the images that are pages. The name only counts and
/// orders them: what a page is comes from its bytes when it is shown.
const PAGES: [&str; 6] = ["jpg", "jpeg", "png", "gif", "webp", "bmp"];

/// Images in a format that is not read: left out, and counted.
const NOT_READ: [&str; 6] = ["avif", "jxl", "tif", "tiff", "heic", "heif"];

/// Files a system leaves next to the pages.
const LEFT_BY_SYSTEMS: [&str; 2] = ["thumbs.db", "desktop.ini"];

/// The pages among the entries of a comic, in their natural order.
pub fn pages(entries: Vec<Entry>) -> Pages {
    let info = info::find(&entries);
    let mut skipped = 0;
    let mut pages: Vec<(Key, Page)> = Vec::new();
    for entry in entries {
        if entry.kind != EntryKind::File || hidden(&entry.path) {
            continue;
        }
        let name = archive::entry_name(&entry.path);
        let ext = entry
            .path
            .extension()
            .map(|e| e.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        if PAGES.contains(&ext.as_str()) {
            pages.push((
                key(&name),
                Page {
                    path: entry.path,
                    name,
                    size: entry.size,
                },
            ));
        } else if NOT_READ.contains(&ext.as_str()) {
            skipped += 1;
        }
    }
    pages.sort_by(|a, b| {
        a.0.cmp(&b.0)
            .then_with(|| a.1.name.as_bytes().cmp(b.1.name.as_bytes()))
    });
    Pages {
        pages: pages.into_iter().map(|(_, page)| page).collect(),
        skipped,
        info,
    }
}

/// Whether the entry at `path` is a page (see [`pages`]).
pub fn is_page_path(path: &Path) -> bool {
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    PAGES.contains(&ext.as_str()) && !hidden(path)
}

/// An entry no reader of the comic made: hidden, a folder of macOS, or a
/// file Windows leaves behind.
fn hidden(path: &Path) -> bool {
    let last = path
        .file_name()
        .map(|n| n.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    LEFT_BY_SYSTEMS.contains(&last.as_str())
        || path.components().any(|c| match c {
            Component::Normal(part) => {
                let part = part.to_string_lossy();
                part.starts_with('.') || part == "__MACOSX"
            }
            _ => true,
        })
}

/// A piece of a name, for the natural order.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Token {
    /// A run of digits, without its leading zeros: the longer is the larger,
    /// then the digits in order. Never turned into an integer, so ten
    /// thousand digits cost what comparing text does.
    Number(usize, String),
    /// A run of anything else, in lower case.
    Text(String),
}

/// The pieces of each folder and of the name, in order.
type Key = Vec<Vec<Token>>;

/// The key of the natural order of a name: `page2` before `page10`, without
/// regard to case, folder by folder. Two names with the same key are told
/// apart by their bytes, so the order is always the same.
fn key(name: &str) -> Key {
    name.split('/').map(tokens).collect()
}

fn tokens(part: &str) -> Vec<Token> {
    let mut out = Vec::new();
    let mut chars = part.chars().peekable();
    while let Some(&c) = chars.peek() {
        let digit = c.is_ascii_digit();
        let mut run = String::new();
        while let Some(&c) = chars.peek() {
            if c.is_ascii_digit() != digit {
                break;
            }
            run.push(c);
            chars.next();
        }
        out.push(if digit {
            let number = run.trim_start_matches('0').to_string();
            Token::Number(number.len(), number)
        } else {
            Token::Text(run.to_lowercase())
        });
    }
    out
}

/// The natural order of two names (see [`key`]).
#[cfg(test)]
pub fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    key(a)
        .cmp(&key(b))
        .then_with(|| a.as_bytes().cmp(b.as_bytes()))
}

/// A page decoded: what its header says and its picture.
pub type Decoded = (image::Info, image::Picture);

/// The cells of the frame a page is shown in, and the pixels of a cell.
pub type Screen = ((u16, u16), (u16, u16));

/// What reading a page gave: `None` when it was left behind before it began.
pub type PageRead = Option<Result<Decoded, String>>;

/// A page asked of the thread that reads the comic.
struct Request {
    page: Page,
    limits: image::Limits,
    /// Asked to enlarge it: never made smaller.
    whole: bool,
    /// The frame of the screen, in cells, and the pixels of a cell, with the
    /// terminal's graphics: the page is also made the size it shows at
    /// there, whole, so the screen need not make it smaller.
    screen: Option<Screen>,
    /// How a page of a PDF is shown: turned, cropped, at night.
    view: super::pdf::pages::View,
    /// A match of a search on this page of a PDF, to mark.
    marks: Vec<super::pdf::text::Area>,
    /// Where the size of the page decoded goes.
    sizes: Sizes,
    stop: Arc<AtomicBool>,
    reply: Sender<PageRead>,
}

/// What the thread that reads the comic is asked: a page, or (a book) to
/// lay the book out again in pages of another size.
enum Job {
    Page(Request),
    Typeset(
        BookPage,
        Sender<Result<super::typeset::protocol::LaidOut, super::pdf::client::Failure>>,
    ),
}

pub use super::typeset::protocol::{Page as BookPage, Start as BookStart};

/// The answer to laying a book out: where each page starts, and the page of
/// each entry of the contents.
type Laid = Receiver<Result<super::typeset::protocol::LaidOut, super::pdf::client::Failure>>;

/// A book: what it is, as opened, and how it was last laid out.
#[derive(Default)]
struct BookState {
    opened: Option<super::typeset::protocol::Opened>,
    fonts: BookFonts,
    /// The page asked to lay it out in, and the one it is laid out in.
    wanted: Option<BookPage>,
    laid: Option<BookPage>,
    /// Where each page starts.
    starts: Vec<BookStart>,
    /// The laying out going on: for which page, and its answer.
    typesetting: Option<(BookPage, Laid)>,
}

/// A page being read.
struct Pending {
    index: usize,
    whole: bool,
    rx: Receiver<PageRead>,
    _stop: StopOnDrop,
}

/// What the thread that reads what a comic says of itself found.
enum Extra {
    Info(Box<Result<info::ComicInfo, String>>),
    Id(String),
}

/// What arrived from the threads of a comic.
#[derive(Debug)]
pub enum Update {
    /// `ComicInfo.xml` was read (see [`Comic::info`]).
    Described,
    /// What the comic is known by was learned (see [`memory::Memory`]).
    Identified,
    /// The pages were listed, or why they could not be.
    Listed(Result<(), String>),
    /// The PDF needs a password, or the one given is wrong.
    Password,
    /// The book was laid out again (another frame, another size of type):
    /// its pages are others, and the current one holds the same place.
    Relaid,
    /// Page `index` was read (`whole`: the whole image, to enlarge it).
    Page {
        index: usize,
        whole: bool,
        /// Boxed: a picture is large, beside the other updates.
        result: Box<PageRead>,
    },
}

/// A comic open in the viewer.
pub struct Comic {
    listing: Option<Listed>,
    pages: Pages,
    /// The page on the screen, from 0.
    pub current: usize,
    requests: Sender<Job>,
    /// The page on the screen being read, and one read ahead.
    reading: Option<Pending>,
    ahead: Option<Pending>,
    /// The page on the right of the one on the screen, when two show side
    /// by side, and it being read.
    partner: Option<usize>,
    reading_partner: Option<Pending>,
    /// The sizes of the pages, as they are learned (see [`Sizes`]), and as
    /// they were last looked at.
    sizes: Sizes,
    sizes_seen: u64,
    page_sizes: Vec<Option<(u32, u32)>>,
    /// Reads the headers of the pages for their sizes; stops when dropped.
    _heads: Option<StopOnDrop>,
    /// What `ComicInfo.xml` says, or why it could not be read; `None` when
    /// there is none, or not yet.
    pub info: Option<Result<info::ComicInfo, String>>,
    /// Reads `ComicInfo.xml` and the bytes that tell who the comic is.
    extras: Option<(Receiver<Extra>, StopOnDrop)>,
    /// The 7z is solid (once the headers were looked at).
    solid: Arc<AtomicBool>,
    /// `R`: where the reading stopped, and the time read.
    pub memory: memory::Memory,
    path: PathBuf,
    source: Source,
    /// The side asked of the pages read ahead.
    ahead_keep: u32,
    /// Where the pages show, for them to be made that size beforehand.
    screen: Option<Screen>,
    /// A PDF: how its pages are shown, and their sizes in points.
    pdf_view: super::pdf::pages::View,
    pdf_sizes: Vec<(f32, f32)>,
    pdf_structure: PdfStructure,
    /// The match of a search in a PDF: its page and its boxes.
    pdf_marks: Option<(usize, Vec<super::pdf::text::Area>)>,
    /// What the PDF says of itself, once read, and where it comes from.
    pdf_facts: Option<PdfFacts>,
    pdf_facts_rx: Option<Receiver<PdfFacts>>,
    /// A book: how it is laid out.
    book: BookState,
    /// Pages read ahead that could not be, or not kept: not read ahead
    /// again.
    missed: Vec<usize>,
    /// Pages decoded that are not on the screen: only those near the
    /// current one (see [`near`]) are kept, within [`KEPT_BYTES`].
    kept: Vec<(usize, Decoded)>,
}

/// Whether page `index` is one kept while `current` is on the screen: the
/// two behind it (the pair before, when two show) and [`AHEAD`] after it.
fn near(index: usize, current: usize) -> bool {
    index != current && index + 2 >= current && index <= current + AHEAD
}

/// The bytes of a page decoded.
fn bytes_of(decoded: &Decoded) -> u64 {
    let (w, h) = decoded.1.size();
    u64::from(w) * u64::from(h) * 4
}

impl Comic {
    /// Lists the pages of the comic at `path` in another thread; another
    /// one reads its pages as they are asked for.
    pub fn start(path: &Path, source: Source) -> Self {
        let sizes = Sizes::default();
        let mut opened = None;
        let mut book_told = None;
        let mut pdf_facts_rx = None;
        let listing = match &source {
            Source::Pdf { .. } => {
                let (tx, rx) = mpsc::channel();
                let (facts, facts_rx) = mpsc::channel();
                pdf_facts_rx = Some(facts_rx);
                let stop = Arc::new(AtomicBool::new(false));
                opened = Some(PdfTold {
                    opened: tx,
                    facts,
                    stop: stop.clone(),
                });
                Listed::Pdf {
                    rx,
                    _stop: StopOnDrop(stop),
                }
            }
            Source::Book { .. } => {
                let (tx, rx) = mpsc::channel();
                let stop = Arc::new(AtomicBool::new(false));
                book_told = Some((tx, stop.clone()));
                Listed::Book {
                    rx,
                    _stop: StopOnDrop(stop),
                }
            }
            Source::Archive(kind) => Listed::Archive(Listing::start_as(path, *kind, pages)),
            Source::Program(name) => {
                let (tx, rx) = mpsc::channel();
                let stop = Arc::new(AtomicBool::new(false));
                let (flag, name, path) = (stop.clone(), name.clone(), path.to_path_buf());
                std::thread::spawn(move || {
                    let _ = tx.send(program::list(&name, &path, &flag).map(pages));
                });
                Listed::Program {
                    rx,
                    _stop: StopOnDrop(stop),
                }
            }
        };
        let mut memory = memory::Memory::default();
        memory.pdf = matches!(source, Source::Pdf { .. });
        Comic {
            listing: Some(listing),
            pages: Pages::default(),
            current: 0,
            requests: reader(
                path.to_path_buf(),
                source.clone(),
                sizes.clone(),
                opened,
                book_told,
            ),
            reading: None,
            ahead: None,
            partner: None,
            reading_partner: None,
            sizes,
            sizes_seen: 0,
            page_sizes: Vec::new(),
            _heads: None,
            info: None,
            extras: None,
            solid: Arc::new(AtomicBool::new(false)),
            memory,
            path: path.to_path_buf(),
            source,
            ahead_keep: 0,
            screen: None,
            pdf_view: Default::default(),
            pdf_sizes: Vec::new(),
            pdf_structure: PdfStructure::default(),
            pdf_marks: None,
            pdf_facts: None,
            pdf_facts_rx,
            book: BookState::default(),
            missed: Vec::new(),
            kept: Vec::new(),
        }
    }

    /// Whether the pages were listed.
    pub fn listed(&self) -> bool {
        self.listing.is_none()
    }

    pub fn len(&self) -> usize {
        self.pages.pages.len()
    }

    pub fn is_empty(&self) -> bool {
        self.pages.pages.is_empty()
    }

    /// How many images were left out, for being in a format not read.
    pub fn skipped(&self) -> usize {
        self.pages.skipped
    }

    pub fn page(&self, index: usize) -> Option<&Page> {
        self.pages.pages.get(index)
    }

    /// The listing, or a page, is being read: the screen should look again
    /// soon.
    pub fn busy(&self) -> bool {
        self.listing.is_some()
            || self.reading.is_some()
            || self.ahead.is_some()
            || self.reading_partner.is_some()
            || self._heads.is_some()
            || self.extras.is_some()
            || self.pdf_facts_rx.is_some()
            || self.book.typesetting.is_some()
    }

    /// The page on the screen is being read.
    pub fn reading(&self) -> bool {
        self.listing.is_some()
            || self.reading.is_some()
            || self.reading_partner.is_some()
            || self.book.typesetting.is_some()
    }

    /// Whether the sizes of the pages changed since this was last asked.
    pub fn sizes_changed(&mut self) -> bool {
        let version = self.sizes.version();
        if version == self.sizes_seen {
            return false;
        }
        self.sizes_seen = version;
        let paths = self.pages.pages.iter().map(|p| p.path.as_path());
        self.page_sizes = self.sizes.of(paths);
        true
    }

    /// The pages that show together with page `index`, when two show side
    /// by side (see [`spread`]).
    pub fn spread_of(&self, index: usize) -> spread::Spread {
        let sizes = &self.page_sizes;
        let double = self
            .info
            .as_ref()
            .and_then(|i| i.as_ref().ok())
            .and_then(|i| i.double_pages(self.len()))
            .unwrap_or(&[]);
        let cover_alone = self.pdf_structure.layout.cover_alone();
        spread::spread_of(index, self.len(), cover_alone, |i| {
            spread::is_wide(sizes.get(i).copied().flatten()) || double.contains(&i)
        })
    }

    /// The page on the right of the current one, when two show side by
    /// side: it is not kept or read ahead, being on the screen. What was
    /// being read for the one before is left.
    pub fn set_partner(&mut self, partner: Option<usize>) {
        if self.partner != partner {
            self.partner = partner;
            self.reading_partner = None;
        }
    }

    /// Reads the page on the right (see [`Comic::set_partner`]).
    pub fn read_partner(&mut self, keep: u32) {
        let Some(index) = self.partner else { return };
        if self.reading_partner.is_some() {
            return;
        }
        self.reading_partner = if self.ahead.as_ref().is_some_and(|p| p.index == index) {
            self.ahead.take()
        } else {
            self.ask(index, keep, false)
        };
    }

    /// Whether its `ComicInfo.xml` says it is read from right to left.
    pub fn info_rtl(&self) -> bool {
        self.pdf_structure.rtl
            || self
                .info
                .as_ref()
                .and_then(|i| i.as_ref().ok())
                .is_some_and(info::ComicInfo::right_to_left)
    }

    /// The size of each page of a PDF, in points, with its `/Rotate`.
    pub fn pdf_sizes(&self) -> &[(f32, f32)] {
        &self.pdf_sizes
    }

    /// What the PDF says of itself; `None`, not read yet.
    pub fn pdf_facts(&self) -> Option<&PdfFacts> {
        self.pdf_facts.as_ref()
    }

    /// Whether it is read from right to left: as the reader chose with `M`,
    /// else as its `ComicInfo.xml` says.
    pub fn rtl(&self) -> bool {
        self.memory.rtl.unwrap_or_else(|| self.info_rtl())
    }

    /// Whether the comic has a `ComicInfo.xml`.
    pub fn has_info(&self) -> bool {
        self.pages.info.is_some()
    }

    /// The contents of a PDF and the labels of its pages.
    pub fn pdf_structure(&self) -> &PdfStructure {
        &self.pdf_structure
    }

    /// How the pages of a PDF are shown (`>` `<`, `X`, `N`).
    pub fn pdf_view(&self) -> super::pdf::pages::View {
        self.pdf_view
    }

    /// Shows the pages of the PDF as `view` says from now on: nothing read
    /// before is kept, and the sizes are those of the pages turned (until
    /// each is drawn, which says its own, cropped or not).
    pub fn set_pdf_view(&mut self, view: super::pdf::pages::View) {
        if view == self.pdf_view {
            return;
        }
        self.pdf_view = view;
        self.reading = None;
        self.ahead = None;
        self.reading_partner = None;
        self.kept.clear();
        self.missed.clear();
        self.sizes = Sizes::default();
        for (page, (w, h)) in self.pages.pages.iter().zip(&self.pdf_sizes) {
            let (w, h) = (w.round().max(1.0) as u32, h.round().max(1.0) as u32);
            let size = if view.turns % 2 == 1 { (h, w) } else { (w, h) };
            self.sizes.header_says(&page.path, size);
        }
        self.sizes_seen = u64::MAX;
    }

    /// Marks a match on a page of the PDF (or none): the pages it was on
    /// and is on are read again.
    pub fn set_pdf_marks(&mut self, marks: Option<(usize, Vec<super::pdf::text::Area>)>) {
        let pages: Vec<usize> = self
            .pdf_marks
            .iter()
            .chain(&marks)
            .map(|(page, _)| *page)
            .collect();
        self.pdf_marks = marks;
        self.kept.retain(|(i, _)| !pages.contains(i));
        self.missed.retain(|i| !pages.contains(i));
        if self
            .ahead
            .as_ref()
            .is_some_and(|p| pages.contains(&p.index))
        {
            self.ahead = None;
        }
    }

    /// A PDF, read as a comic is.
    pub fn is_pdf(&self) -> bool {
        matches!(self.source, Source::Pdf { .. })
    }

    /// The password a PDF was opened with (empty: none).
    pub fn pdf_password(&self) -> Option<&str> {
        match &self.source {
            Source::Pdf { password } => Some(password),
            _ => None,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// What the screen calls it: `comic`, `PDF` or `book`.
    pub fn word(&self) -> &'static str {
        match self.source {
            Source::Pdf { .. } => "PDF",
            Source::Book { .. } => "book",
            _ => "comic",
        }
    }

    /// The fonts the person chose for a book, once it is open.
    pub fn book_fonts(&self) -> Option<&BookFonts> {
        self.book.opened.as_ref().map(|_| &self.book.fonts)
    }

    /// An EPUB laid out in pages.
    pub fn is_book(&self) -> bool {
        matches!(self.source, Source::Book { .. })
    }

    /// What the comic is in, in words, for its report.
    pub fn container(&self) -> String {
        match &self.source {
            Source::Pdf { .. } => "PDF".into(),
            Source::Book { .. } => "EPUB".into(),
            Source::Archive(Kind::Zip) => "ZIP".into(),
            Source::Archive(Kind::Tar) => "TAR".into(),
            Source::Archive(Kind::SevenZ) if self.solid.load(AtomicOrdering::Relaxed) => {
                "7z, solid".into()
            }
            Source::Archive(Kind::SevenZ) => "7z".into(),
            Source::Archive(kind) => format!("{kind:?}"),
            Source::Program(name) => format!("RAR, read by {}", clean(name)),
        }
    }

    /// Reads `ComicInfo.xml`, if there is one, and then the bytes that tell
    /// who the comic is (for `R`), in a thread of its own.
    fn read_extras(&mut self) {
        let (tx, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let (flag, path, source) = (stop.clone(), self.path.clone(), self.source.clone());
        let entry = self.pages.info.clone();
        std::thread::spawn(move || {
            if let Some(entry) = entry {
                let read = read_info(&path, &source, &entry, &flag);
                if tx.send(Extra::Info(Box::new(read))).is_err() {
                    return;
                }
            }
            if let Ok(id) = crate::reading::identity_of_file(&path, super::MAX_BOOK_HASH, &flag) {
                let _ = tx.send(Extra::Id(id));
            }
        });
        self.extras = Some((rx, StopOnDrop(stop)));
    }

    /// Reads the headers of the pages for their sizes, in a thread of its
    /// own, in an archive that goes straight to an entry: a solid 7z learns
    /// them as it is gone through, and a program would run once a page.
    fn read_heads(&mut self) {
        let Source::Archive(kind) = self.source else {
            return;
        };
        let stop = Arc::new(AtomicBool::new(false));
        let (flag, sizes, path) = (stop.clone(), self.sizes.clone(), self.path.clone());
        let solid = self.solid.clone();
        let pages: Vec<PathBuf> = self.pages.pages.iter().map(|p| p.path.clone()).collect();
        std::thread::spawn(move || {
            crate::panic_guard::catch(|| {
                let Ok(mut reader) = archive::Reader::open_as(&path, kind) else {
                    return;
                };
                if reader.is_solid() {
                    solid.store(true, AtomicOrdering::Relaxed);
                    return;
                }
                for page in pages {
                    if flag.load(AtomicOrdering::Relaxed) {
                        return;
                    }
                    let mut head = Vec::new();
                    if reader.extract(&page, &mut head, spread::HEAD).is_ok()
                        && let Some(size) = image::size_of(&head)
                    {
                        sizes.header_says(&page, size);
                    }
                }
            });
            flag.store(true, AtomicOrdering::Relaxed);
        });
        self._heads = Some(StopOnDrop(stop));
    }

    /// What arrived, one thing at a time.
    pub fn poll(&mut self) -> Option<Update> {
        if let Some(Listed::Book { rx, .. }) = &self.listing {
            match rx.try_recv() {
                Ok(Ok((opened, fonts))) => {
                    self.book.opened = Some(opened);
                    self.book.fonts = fonts;
                    self.ask_typeset();
                }
                Ok(Err(failure)) => {
                    self.listing = None;
                    return Some(Update::Listed(Err(super::typeset::client::failure_text(
                        &failure,
                    ))));
                }
                Err(TryRecvError::Disconnected) if self.book.opened.is_none() => {
                    self.listing = None;
                    return Some(Update::Listed(Err("The book could not be opened".into())));
                }
                Err(_) => {}
            }
            let laid = self.poll_typeset()?;
            self.listing = None;
            return Some(Update::Listed(laid.map(|()| {
                self.read_extras();
            })));
        }
        if self.listing.is_none()
            && let Some(laid) = self.poll_typeset()
        {
            return Some(match laid {
                Ok(()) => Update::Relaid,
                Err(why) => Update::Listed(Err(why)),
            });
        }
        if let Some(listing) = &mut self.listing {
            let result = match listing {
                Listed::Archive(listing) => listing.poll()?.map_err(|e| e.to_string()),
                Listed::Program { rx, .. } => match rx.try_recv() {
                    Ok(result) => result,
                    Err(TryRecvError::Empty) => return None,
                    Err(TryRecvError::Disconnected) => Err("the listing stopped".into()),
                },
                Listed::Pdf { rx, .. } => match rx.try_recv() {
                    Ok(Ok((pages, sizes, structure))) => {
                        self.pdf_sizes = sizes;
                        self.pdf_structure = structure;
                        Ok(pages)
                    }
                    Ok(Err(super::pdf::client::Failure::Refused(
                        super::pdf::protocol::Refusal::Password,
                    ))) => {
                        self.listing = None;
                        return Some(Update::Password);
                    }
                    Ok(Err(failure)) => Err(super::pdf::pages::open_failure(&failure)),
                    Err(TryRecvError::Empty) => return None,
                    Err(TryRecvError::Disconnected) => Err("the PDF could not be opened".into()),
                },
                Listed::Book { .. } => return None,
            };
            self.listing = None;
            return Some(Update::Listed(match result {
                Ok(pages) => {
                    self.pages = pages;
                    self.page_sizes = vec![None; self.len()];
                    self.memory.pages = self.len();
                    self.read_heads();
                    self.read_extras();
                    Ok(())
                }
                Err(e) => Err(clean(&e)),
            }));
        }
        if let Some(ahead) = &self.ahead {
            match ahead.rx.try_recv() {
                Ok(result) => {
                    let index = ahead.index;
                    self.ahead = None;
                    match result {
                        Some(Ok(decoded)) => self.keep(index, decoded),
                        _ => self.missed.push(index),
                    }
                    // The next page ahead, while the one on the screen is
                    // not being read.
                    if self.reading.is_none() {
                        self.read_ahead(self.ahead_keep);
                    }
                }
                Err(TryRecvError::Disconnected) => self.ahead = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        if self._heads.as_ref().is_some_and(StopOnDrop::stopped) {
            self._heads = None;
        }
        if let Some((rx, _)) = &self.extras {
            match rx.try_recv() {
                Ok(Extra::Info(info)) => {
                    self.memory.name = info.as_ref().as_ref().ok().and_then(info::ComicInfo::name);
                    self.info = Some(*info);
                    // Its double pages may make other pairs.
                    self.sizes_seen = u64::MAX;
                    return Some(Update::Described);
                }
                Ok(Extra::Id(id)) => {
                    self.memory.id = Some(id);
                    return Some(Update::Identified);
                }
                Err(TryRecvError::Disconnected) => self.extras = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        if let Some(rx) = &self.pdf_facts_rx {
            match rx.try_recv() {
                Ok(facts) => {
                    self.pdf_facts_rx = None;
                    // Its title is what the reading is known by, with
                    // `reading_titles`.
                    self.memory.name = facts.as_ref().ok().and_then(|f| {
                        f.iter()
                            .find(|(fact, _)| *fact == super::pdf::protocol::Fact::Title)
                            .map(|(_, t)| clean(t))
                    });
                    self.pdf_facts = Some(facts);
                    return Some(Update::Described);
                }
                Err(TryRecvError::Disconnected) => self.pdf_facts_rx = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        if let Some(pending) = &self.reading_partner {
            let result = match pending.rx.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(None),
            };
            if let Some(result) = result {
                let index = pending.index;
                self.reading_partner = None;
                return Some(Update::Page {
                    index,
                    whole: false,
                    result: Box::new(result),
                });
            }
        }
        let pending = self.reading.as_ref()?;
        let result = match pending.rx.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => None,
        };
        let pending = self.reading.take()?;
        Some(Update::Page {
            index: pending.index,
            whole: pending.whole,
            result: Box::new(result),
        })
    }

    /// Reads page `index`, keeping a picture of at most `keep` pixels a side;
    /// `whole`, the whole image, to enlarge it. A page asked for before and
    /// not begun yet is left behind: only the last one asked is decoded.
    pub fn read(&mut self, index: usize, keep: u32, whole: bool) {
        if self
            .reading
            .as_ref()
            .is_some_and(|p| p.index == index && p.whole == whole)
        {
            return;
        }
        // The page read ahead is the one wanted: it goes on.
        if !whole && self.ahead.as_ref().is_some_and(|p| p.index == index) {
            self.reading = self.ahead.take();
            return;
        }
        self.reading = self.ask(index, keep, whole);
    }

    /// Reads ahead the first of the [`AHEAD`] pages after the current one
    /// that is not kept, being read, or given up on, if there is room for
    /// it; once it comes, the next one (see [`Comic::poll`]).
    pub fn read_ahead(&mut self, keep: u32) {
        self.ahead_keep = keep;
        if self.ahead.is_some() {
            return;
        }
        let kept: u64 = self.kept.iter().map(|(_, d)| bytes_of(d)).sum();
        let largest = self.kept.iter().map(|(_, d)| bytes_of(d)).max();
        if kept + largest.unwrap_or(0) > KEPT_BYTES {
            return;
        }
        let current = self.current;
        let next = (current + 1..=current + AHEAD)
            .take_while(|i| *i < self.len())
            .find(|i| {
                self.partner != Some(*i)
                    && !self.reading.as_ref().is_some_and(|p| p.index == *i)
                    && !self.kept.iter().any(|(k, _)| k == i)
                    && !self.missed.contains(i)
            });
        if let Some(index) = next {
            self.ahead = self.ask(index, keep, false);
        }
    }

    fn ask(&self, index: usize, keep: u32, whole: bool) -> Option<Pending> {
        let page = self.page(index)?.clone();
        let (reply, rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let limits = image::Limits {
            keep,
            ..image::VIEW
        };
        let request = Request {
            page,
            limits,
            whole,
            screen: self.screen,
            view: self.pdf_view,
            marks: self
                .pdf_marks
                .as_ref()
                .filter(|(page, _)| *page == index)
                .map(|(_, marks)| marks.clone())
                .unwrap_or_default(),
            sizes: self.sizes.clone(),
            stop: stop.clone(),
            reply,
        };
        if let Err(mpsc::SendError(Job::Page(request))) = self.requests.send(Job::Page(request)) {
            let _ = request
                .reply
                .send(Some(Err("The comic is no longer open".into())));
        }
        Some(Pending {
            index,
            whole,
            rx,
            _stop: StopOnDrop(stop),
        })
    }

    /// A book: lays it out in pages of `page` (the size of the frame, or of
    /// half of it, and the type), unless it is so already; once done, the
    /// pages are those (see [`Update::Relaid`]).
    pub fn set_book_page(&mut self, page: BookPage) {
        if !self.is_book() || self.book.wanted == Some(page) {
            return;
        }
        self.book.wanted = Some(page);
        self.ask_typeset();
    }

    /// Asks the book laid out in the page wanted, once it is open and
    /// nothing else is being laid out.
    fn ask_typeset(&mut self) {
        let Some(page) = self.book.wanted else { return };
        if self.book.opened.is_none()
            || self.book.typesetting.is_some()
            || self.book.laid == Some(page)
        {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let _ = self.requests.send(Job::Typeset(page, tx));
        self.book.typesetting = Some((page, rx));
    }

    /// The book laid out: `None` while it is being, else whether it was.
    fn poll_typeset(&mut self) -> Option<Result<(), String>> {
        let (page, rx) = self.book.typesetting.as_ref()?;
        let page = *page;
        let laid = match rx.try_recv() {
            Ok(laid) => laid.map_err(|f| super::typeset::client::failure_text(&f)),
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err("The book's reader stopped".into()),
        };
        self.book.typesetting = None;
        let laid = match laid {
            Ok(laid) => laid,
            Err(why) => return Some(Err(why)),
        };
        if laid.starts.is_empty() {
            return Some(Err("No text in this book to lay out in pages".into()));
        }
        self.relay(page, laid);
        // The frame changed meanwhile: again, for it.
        self.ask_typeset();
        Some(Ok(()))
    }

    /// The pages are those of the book laid out in `page`: the current one
    /// holds the place the one before held, and each entry of the contents
    /// leads to the page the layout says (the first of its chapter, if it
    /// says none).
    fn relay(&mut self, page: BookPage, laid: super::typeset::protocol::LaidOut) {
        let super::typeset::protocol::LaidOut { starts, toc } = laid;
        let place = self.book.starts.get(self.current).copied();
        self.book.laid = Some(page);
        self.book.starts = starts;
        let len = self.book.starts.len();
        self.pages = Pages {
            pages: (1..=len)
                .map(|i| Page {
                    path: PathBuf::from(i.to_string()),
                    name: String::new(),
                    size: 0,
                })
                .collect(),
            skipped: 0,
            info: None,
        };
        self.sizes = Sizes::default();
        for p in &self.pages.pages {
            self.sizes.header_says(&p.path, (page.width, page.height));
        }
        self.sizes_seen = u64::MAX;
        self.page_sizes = vec![None; len];
        self.reading = None;
        self.ahead = None;
        self.reading_partner = None;
        self.partner = None;
        self.kept.clear();
        self.missed.clear();
        self.memory.pages = len;
        self.current = place.map_or(0, |p| self.book_page_of(p.chapter, p.at));
        let starts = &self.book.starts;
        let contents = self
            .book
            .opened
            .iter()
            .flat_map(|o| &o.toc)
            .enumerate()
            .map(|(i, e)| super::pdf::protocol::Entry {
                depth: e.level.saturating_sub(1),
                title: clean(&e.title),
                page: toc.get(i).copied().flatten().or_else(|| {
                    e.chapter
                        .and_then(|c| starts.iter().position(|s| s.chapter >= c))
                        .and_then(|p| u32::try_from(p).ok())
                }),
                down: None,
            })
            .collect();
        self.pdf_structure.contents = contents;
        self.pdf_structure.shut = self
            .book
            .opened
            .as_ref()
            .map(|o| o.shut)
            .unwrap_or_default();
    }

    /// The page of the book that holds the place `at` (from 0 to 1) of
    /// chapter `chapter`: the last one that starts at it or before.
    pub fn book_page_of(&self, chapter: u32, at: f32) -> usize {
        let starts = &self.book.starts;
        starts
            .iter()
            .rposition(|s| (s.chapter, s.at) <= (chapter, at))
            .or_else(|| starts.iter().position(|s| s.chapter >= chapter))
            .unwrap_or(0)
    }

    /// The page the book is laid out in, once it is.
    pub fn book_laid(&self) -> Option<BookPage> {
        self.book.laid
    }

    /// Where page `index` of the book starts.
    pub fn book_start(&self, index: usize) -> Option<BookStart> {
        self.book.starts.get(index).copied()
    }

    /// Where the pages show (see [`Screen`]): the pages read from now on
    /// are also made that size beforehand.
    pub fn set_screen(&mut self, screen: Option<Screen>) {
        self.screen = screen;
    }

    /// Keeps page `index`, decoded, if it is near the current one (see
    /// [`near`]). Over [`KEPT_BYTES`], the pages farthest from the current
    /// one are let go; a page read ahead and let go so is not read ahead
    /// again.
    pub fn keep(&mut self, index: usize, decoded: Decoded) {
        let current = self.current;
        if !near(index, current) || self.partner == Some(index) {
            return;
        }
        self.kept.retain(|(i, _)| *i != index);
        self.kept.push((index, decoded));
        // The farthest go first; of two as far, the one behind.
        self.kept
            .sort_by_key(|(i, _)| (i.abs_diff(current), *i < current));
        while self.kept.iter().map(|(_, d)| bytes_of(d)).sum::<u64>() > KEPT_BYTES {
            if let Some((gone, _)) = self.kept.pop()
                && gone > current
            {
                self.missed.push(gone);
            }
        }
    }

    /// Page `index`, if it was kept; the pages kept that are no longer near
    /// the current one are let go, and so is a page read ahead that is not.
    pub fn take_kept(&mut self, index: usize) -> Option<Decoded> {
        let at = self.kept.iter().position(|(i, _)| *i == index);
        let taken = at.map(|at| self.kept.swap_remove(at).1);
        let current = self.current;
        self.kept.retain(|(i, _)| near(*i, current));
        self.missed.retain(|i| near(*i, current));
        if self.ahead.as_ref().is_some_and(|p| !near(p.index, current)) {
            self.ahead = None;
        }
        taken
    }
}

/// The thread that reads the pages of the comic: from one open archive, or
/// through the program. A page asked for and left behind before it begins is
/// skipped; one left behind while the program reads it stops the program.
fn reader(
    path: PathBuf,
    source: Source,
    sizes: Sizes,
    opened: Option<PdfTold>,
    book_told: Option<BookTold>,
) -> Sender<Job> {
    let (tx, rx) = mpsc::channel::<Job>();
    std::thread::spawn(move || {
        let mut reader = None;
        // A book is opened first; then laid out and drawn as asked.
        let mut book = None;
        if let (Source::Book { fonts }, Some((told, stop))) = (&source, book_told) {
            let (families, missing) = super::typeset::choice::find(fonts);
            let memory = super::typeset::protocol::MAX_MEMORY;
            match super::typeset::client::Pages::open_with(&path, memory, families, &stop) {
                Ok(opened) => {
                    let fonts = BookFonts {
                        chosen: opened.chosen().to_vec(),
                        missing,
                        system: opened.fallbacks().len(),
                        lacking: opened.lacking(),
                    };
                    if told.send(Ok((opened.opened().clone(), fonts))).is_err() {
                        return;
                    }
                    book = Some(opened);
                }
                Err(failure) => {
                    let _ = told.send(Err(failure));
                    return;
                }
            }
        }
        // A PDF is opened first, and its pages told; then they are drawn.
        // Where the ink is on each page is found once, for `X`.
        let mut pdf = None;
        let mut cache = super::pdf::pages::Cache::default();
        // What the PDF says of itself is read once the first page was
        // drawn: it looks through all the pages, for a while.
        let mut facts_to = None;
        if let (
            Source::Pdf { password },
            Some(PdfTold {
                opened,
                facts,
                stop,
            }),
        ) = (&source, opened)
        {
            let told = opened;
            facts_to = Some(facts);
            match super::pdf::pages::open(&path, password, &stop) {
                Ok(mut opened) => {
                    let pages = pdf_pages(&opened, &sizes);
                    let points = opened.pages().to_vec();
                    // Without them the pages still show: only Tab, `]`
                    // and the labels are missing.
                    let (contents, labels) = opened.structure(&stop).unwrap_or_default();
                    let labels = if labels.len() == points.len() {
                        labels
                    } else {
                        Vec::new()
                    };
                    let (layout, rtl) = opened.layout();
                    let structure = PdfStructure {
                        contents,
                        labels,
                        layout,
                        rtl,
                        version: opened.version().to_string(),
                        shut: opened.shut(),
                    };
                    pdf = Some(opened);
                    if told.send(Ok((pages, points, structure))).is_err() {
                        return;
                    }
                }
                Err(failure) => {
                    let _ = told.send(Err(failure));
                    return;
                }
            }
        }
        for job in rx {
            let request = match job {
                Job::Page(request) => request,
                Job::Typeset(page, reply) => {
                    let laid = match &mut book {
                        Some(b) => b.typeset(page, &AtomicBool::new(false)),
                        None => Err(super::pdf::client::Failure::Start),
                    };
                    let _ = reply.send(laid);
                    continue;
                }
            };
            if request.stop.load(AtomicOrdering::Relaxed) {
                continue;
            }
            let result = match &source {
                Source::Archive(kind) => {
                    let opened = reader.get_or_insert_with(|| open_archive(&path, *kind, &sizes));
                    match opened {
                        Ok(Opened::Archive(archive)) => read_page(archive, &request),
                        Ok(Opened::Solid(solid)) => read_page_solid(solid, &request),
                        Err(why) => Some(Err(why.clone())),
                    }
                }
                Source::Program(name) => read_page_with(name, &path, &request),
                Source::Pdf { .. } => match &mut pdf {
                    Some(pdf) => read_page_pdf(pdf, &mut cache, &request),
                    None => Some(Err("The PDF is not open".into())),
                },
                Source::Book { .. } => match &mut book {
                    Some(b) => read_page_book(b, &request),
                    None => Some(Err("The book is not open".into())),
                },
            };
            let _ = request.reply.send(result);
            if let (Some(tx), Some(pdf)) = (facts_to.take(), &mut pdf) {
                let read = pdf
                    .facts(&AtomicBool::new(false))
                    .map_err(|f| f.to_string());
                let _ = tx.send(read);
            }
        }
    });
    tx
}

/// A comic in an archive read here: through [`archive::Reader`], which goes
/// straight to a page in a ZIP, a TAR and a 7z that is not solid, or through
/// [`solid::Solid`] for a solid 7z.
enum Opened {
    Archive(Box<archive::Reader>),
    Solid(solid::Solid),
}

fn open_archive(path: &Path, kind: Kind, sizes: &Sizes) -> Result<Opened, String> {
    let opened = crate::panic_guard::catch(|| {
        let reader = archive::Reader::open_as(path, kind).map_err(|e| e.to_string())?;
        if reader.is_solid() {
            return solid::Solid::open(path, is_page_path, sizes.clone()).map(Opened::Solid);
        }
        Ok(Opened::Archive(Box::new(reader)))
    })
    .unwrap_or_else(|| Err("the comic is damaged".into()));
    opened.map_err(|e| format!("Cannot open the comic: {}", clean(&e)))
}

/// Reads a page from a solid 7z and decodes it, within the limits.
fn read_page_solid(solid: &solid::Solid, request: &Request) -> PageRead {
    if request.page.size > MAX_PAGE {
        return Some(Err(over_the_limit()));
    }
    match solid.read(&request.page.path, &request.stop)? {
        Ok(bytes) => decode_page(bytes, request),
        Err(why) => Some(Err(why)),
    }
}

/// Title, author and pages of a comic, for seeK's columns: from its
/// `ComicInfo.xml` (the title, else the series and number; the writer; the
/// pages it counts). A ZIP, 7z or TAR comic; a RAR one would take the
/// outside program, and is left out.
pub(crate) fn doc_meta(path: &Path) -> Option<crate::meta::Doc> {
    let kind = match container(&head(path).ok()?)? {
        Container::Zip => archive::Kind::Zip,
        Container::SevenZ => archive::Kind::SevenZ,
        Container::Tar => archive::Kind::Tar,
        Container::Compressed | Container::Rar => return None,
    };
    let comic = crate::panic_guard::catch(|| {
        let mut reader = archive::Reader::open_as(path, kind).ok()?;
        let entry = info::find(&reader.list().ok()?)?;
        let mut out = Vec::new();
        reader.extract(&entry, &mut out, info::MAX_XML + 1).ok()?;
        info::parse(&out).ok()
    })
    .flatten()?;
    let title = comic.title.clone().or_else(|| {
        let series = comic.series.clone()?;
        Some(match &comic.number {
            Some(n) => format!("{series} #{n}"),
            None => series,
        })
    });
    let pages = comic
        .page_count
        .as_deref()
        .and_then(|p| p.trim().parse().ok())
        .or((comic.pages > 0).then_some(comic.pages as i64));
    Some(crate::meta::Doc {
        title,
        author: comic.writer,
        pages,
    })
}

/// Reads and makes sense of `ComicInfo.xml`, at `entry` of the comic.
fn read_info(
    path: &Path,
    source: &Source,
    entry: &Path,
    stop: &AtomicBool,
) -> Result<info::ComicInfo, String> {
    let bytes = match source {
        Source::Archive(kind) => crate::panic_guard::catch(|| {
            let mut reader = archive::Reader::open_as(path, *kind).map_err(|e| e.to_string())?;
            let mut out = Vec::new();
            reader
                .extract(entry, &mut out, info::MAX_XML + 1)
                .map_err(|e| e.to_string())?;
            Ok::<_, String>(out)
        })
        .unwrap_or_else(|| Err("the comic is damaged".into())),
        Source::Program(name) => program::extract(name, path, entry, info::MAX_XML + 1, stop),
        Source::Pdf { .. } => Err("a PDF has no ComicInfo.xml".into()),
        Source::Book { .. } => Err("a book has no ComicInfo.xml".into()),
    }
    .map_err(|e| clean(&e))?;
    info::parse(&bytes)
}

/// The end of what Autoview says of a cover it does not show: V does.
pub const COVER_IN_V: &str = "V shows it as a comic";

/// The cover of the comic at `path` (its first page in the natural order),
/// for Autoview, which reads whatever the cursor passes over: within
/// `limits`, and only as far into the archive as a preview goes
/// (`archive::MAX_SKIP` before it, in a solid 7z or a compressed TAR). Read
/// here, in the thread that calls it; nothing is kept and no program runs.
pub fn cover(path: &Path, kind: Kind, limits: image::Limits, stop: &AtomicBool) -> PageRead {
    let too_large = || format!("The cover is too large to show here: {COVER_IN_V}");
    let bytes = crate::panic_guard::catch(|| -> Result<Vec<u8>, String> {
        let mut reader = archive::Reader::open_as(path, kind).map_err(|e| e.to_string())?;
        let entries = reader.list().map_err(|e| e.to_string())?;
        let Some(first) = pages(entries).pages.into_iter().next() else {
            return Err("No pages in this comic".into());
        };
        if first.size > limits.file {
            return Err(too_large());
        }
        let mut out = Vec::new();
        reader
            .extract(&first.path, &mut out, limits.file + 1)
            .map_err(|e| {
                if e.to_string().contains("too deep") {
                    format!("The cover is too deep in the comic to show here: {COVER_IN_V}")
                } else {
                    page_error(&e.to_string())
                }
            })?;
        if out.len() as u64 > limits.file {
            return Err(too_large());
        }
        Ok(out)
    });
    let bytes = match bytes {
        None => return Some(Err("The comic is damaged".into())),
        Some(Err(why)) => return Some(Err(clean(&why))),
        Some(Ok(bytes)) => bytes,
    };
    if stop.load(AtomicOrdering::Relaxed) {
        return None;
    }
    if image::detect(&bytes).is_none() {
        return Some(Err("The cover is not an image that can be shown".into()));
    }
    image::read(image::Source::Bytes(bytes), limits, stop)
}

pub(crate) fn over_the_limit() -> String {
    format!("A page over the limit of {} MiB", MAX_PAGE >> 20)
}

/// Reads a page from the archive and decodes it, within the limits.
fn read_page(archive: &mut archive::Reader, request: &Request) -> PageRead {
    if request.page.size > MAX_PAGE {
        return Some(Err(over_the_limit()));
    }
    let bytes = crate::panic_guard::catch(|| {
        let mut out = Vec::new();
        archive
            .extract(&request.page.path, &mut out, MAX_PAGE + 1)
            .map(|_| out)
    });
    match bytes {
        None => Some(Err("The comic is damaged here".into())),
        Some(Err(e)) => Some(Err(page_error(&e.to_string()))),
        Some(Ok(bytes)) => decode_page(bytes, request),
    }
}

/// The pages of a PDF, as a comic lists them: named by their number, with
/// the sizes they say (in points: only their shape counts here).
fn pdf_pages(pdf: &super::pdf::client::Pdf, sizes: &Sizes) -> Pages {
    let pages = pdf
        .pages()
        .iter()
        .enumerate()
        .map(|(i, (w, h))| {
            let path = PathBuf::from((i + 1).to_string());
            sizes.header_says(
                &path,
                (w.round().max(1.0) as u32, h.round().max(1.0) as u32),
            );
            Page {
                path,
                name: String::new(),
                size: 0,
            }
        })
        .collect();
    Pages {
        pages,
        skipped: 0,
        info: None,
    }
}

/// Draws a page of a PDF the size it shows at, or whole to enlarge it.
fn read_page_pdf(
    pdf: &mut super::pdf::client::Pdf,
    cache: &mut super::pdf::pages::Cache,
    request: &Request,
) -> PageRead {
    let index = request
        .page
        .path
        .to_str()
        .and_then(|n| n.parse::<usize>().ok())
        .and_then(|n| n.checked_sub(1))?;
    let fit = request.screen.map(|((cols, rows), (cw, ch))| {
        (
            u32::from(cols) * u32::from(cw),
            u32::from(rows) * u32::from(ch),
        )
    });
    let read = super::pdf::pages::read(
        pdf,
        cache,
        index,
        request.view,
        &request.marks,
        fit,
        request.limits.keep,
        request.whole,
        &request.stop,
    );
    if let Some(Ok((_, picture))) = &read {
        request
            .sizes
            .page_decoded(&request.page.path, picture.original());
    }
    read
}

/// Draws a page of a book, as last laid out (the size of the frame).
fn read_page_book(book: &mut super::typeset::client::Pages, request: &Request) -> PageRead {
    let index = request
        .page
        .path
        .to_str()
        .and_then(|n| n.parse::<u32>().ok())
        .and_then(|n| n.checked_sub(1))?;
    match book.render(index, &request.stop) {
        Ok(mut p) => {
            super::pdf::pages::paint_marks(&mut p.rgba, p.width, p.height, &request.marks, 0, None);
            if request.view.night {
                super::pdf::pages::night(&mut p.rgba);
            }
            let info = image::Info {
                format: image::Format::Book,
                width: p.width,
                height: p.height,
                color: "RGB",
                animated: false,
                frames: None,
            };
            let original = (p.width, p.height);
            let mut picture = image::Picture::from_rgba(p.width, p.height, p.rgba, original)?;
            // Its links, if they can be read: else the page shows without.
            if let Ok(links) = book.links(index, &request.stop) {
                picture.set_links(links.into_iter().map(book_link).collect());
            }
            request.sizes.page_decoded(&request.page.path, original);
            Some(Ok((info, picture)))
        }
        Err(super::pdf::client::Failure::Cancelled) => None,
        Err(failure) => Some(Err(format!(
            "This page could not be drawn: {}",
            super::typeset::client::failure_text(&failure)
        ))),
    }
}

/// A link of a page of a book, as the viewer follows it: a call of a note,
/// a page of the book, an address outside, or nowhere.
fn book_link(l: super::typeset::protocol::Link) -> image::Link {
    use super::typeset::protocol::Target;
    let (x0, y0, x1, y1) = l.area;
    let to = match l.to {
        Target::Uri(uri) => image::LinkTo::Uri(uri),
        Target::Place {
            part,
            fragment: Some(fragment),
            page,
        } if l.call => image::LinkTo::Note {
            call: l.label,
            part,
            fragment,
            page: page.map(|p| p as usize),
        },
        Target::Place {
            page: Some(page), ..
        } => image::LinkTo::Page {
            index: page as usize,
            down: None,
        },
        Target::Place { page: None, .. } => image::LinkTo::Nowhere,
    };
    image::Link {
        area: (f64::from(x0), f64::from(y0), f64::from(x1), f64::from(y1)),
        to,
    }
}

/// Reads a page through the program and decodes it, within the limits.
fn read_page_with(name: &str, path: &Path, request: &Request) -> PageRead {
    if request.page.size > MAX_PAGE {
        return Some(Err(over_the_limit()));
    }
    match program::extract(name, path, &request.page.path, MAX_PAGE, &request.stop) {
        Ok(bytes) => decode_page(bytes, request),
        Err(_) if request.stop.load(AtomicOrdering::Relaxed) => None,
        Err(why) => Some(Err(why)),
    }
}

/// Decodes the bytes of a page, if they are of an image and within the limit.
fn decode_page(bytes: Vec<u8>, request: &Request) -> PageRead {
    if bytes.len() as u64 > MAX_PAGE {
        return Some(Err(over_the_limit()));
    }
    if image::detect(&bytes).is_none() {
        return Some(Err("Not an image that can be shown".into()));
    }
    let limits = image::Limits {
        keep: page_keep(request.limits.keep, request.whole, image::size_of(&bytes)),
        ..request.limits
    };
    let mut read = image::read(image::Source::Bytes(bytes), limits, &request.stop);
    if let Some(Ok((_, picture))) = &read {
        request
            .sizes
            .page_decoded(&request.page.path, picture.original());
    }
    // Its panels, looked for here, in the background (stage 8).
    if let Some(Ok((_, picture))) = &mut read
        && let Some((small, w, h)) = picture.small(panels::SIDE)
    {
        let (ltr, rtl) = panels::find_both(&small, w, h);
        picture.set_parts_both(ltr, rtl);
    }
    // Made the size it shows at, here, rather than when the page turns.
    if let (Some(Ok((_, picture))), Some((area, cell)), false) =
        (&read, request.screen, request.whole)
        && let Some(size) =
            crate::graphics::whole_size(picture.original(), picture.size(), area, cell)
    {
        picture.prepare(size);
    }
    read
}

/// The side kept of a page of `size` when `asked` was asked: a page asked
/// whole, to read it, is kept so only up to [`WHOLE_PIXELS`]; one asked to
/// enlarge it (`whole`), always.
fn page_keep(asked: u32, whole: bool, size: Option<(u32, u32)>) -> u32 {
    let small = size.is_some_and(|(w, h)| u64::from(w) * u64::from(h) <= WHOLE_PIXELS);
    if asked == image::MAX_SIDE && !whole && !small {
        image::KEEP_GRAPHICS
    } else {
        asked
    }
}

/// What went wrong reading a page, in words.
fn page_error(e: &str) -> String {
    if e.contains("assword") {
        "This comic is encrypted".into()
    } else {
        format!("Cannot read it: {}", clean(e))
    }
}

/// Text that came from the file, fit for the screen: no control characters,
/// and not too long.
pub fn clean(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(160)
        .collect()
}

/// The first bytes of the file, to tell what it is.
pub fn head(path: &Path) -> std::io::Result<Vec<u8>> {
    let mut head = Vec::new();
    std::fs::File::open(path)?
        .take(HEAD)
        .read_to_end(&mut head)?;
    Ok(head)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use proptest::prelude::*;
    use std::cmp::Ordering;
    use std::io::Write;

    /// A ZIP of `files`, each a name and its bytes, stored or deflated.
    pub(crate) fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut out = std::io::Cursor::new(Vec::new());
        let mut zip = zip::ZipWriter::new(&mut out);
        for (name, data) in files {
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            zip.start_file(*name, options).unwrap();
            zip.write_all(data).unwrap();
        }
        zip.finish().unwrap();
        out.into_inner()
    }

    pub(crate) fn png(width: u32, height: u32, rgb: [u8; 3]) -> Vec<u8> {
        image::tests::encoded(image::Format::Png, width, height, |_, _| {
            [rgb[0], rgb[1], rgb[2], 255]
        })
    }

    fn names(files: &[&str]) -> Vec<String> {
        let entries = files
            .iter()
            .map(|name| Entry {
                path: PathBuf::from(name),
                size: 1,
                modified: None,
                mode: 0o644,
                kind: EntryKind::File,
            })
            .collect();
        pages(entries).pages.into_iter().map(|p| p.name).collect()
    }

    #[test]
    fn the_pages_are_in_their_natural_order() {
        assert_eq!(
            names(&["page10.jpg", "page2.jpg", "Page1.PNG", "page02.jpg"]),
            ["Page1.PNG", "page02.jpg", "page2.jpg", "page10.jpg"]
        );
        assert_eq!(
            names(&["b/1.jpg", "a/10.jpg", "a/9.jpg", "c.jpg"]),
            ["a/9.jpg", "a/10.jpg", "b/1.jpg", "c.jpg"]
        );
        // Ten thousand digits are compared as text, not as a number.
        let long = format!("{}.jpg", "9".repeat(10_000));
        assert_eq!(names(&[&long, "1.jpg"]), ["1.jpg", long.as_str()]);
    }

    #[test]
    fn only_images_are_pages_and_what_systems_leave_is_not() {
        assert_eq!(
            names(&[
                "1.jpg",
                "ComicInfo.xml",
                "__MACOSX/._1.jpg",
                ".hidden.jpg",
                "x/.cache/2.jpg",
                "Thumbs.db",
                "3.webp",
                "inner.cbz",
            ]),
            ["1.jpg", "3.webp"]
        );
        let entries = ["1.jpg", "2.avif", "3.jxl"]
            .iter()
            .map(|name| Entry {
                path: PathBuf::from(name),
                size: 1,
                modified: None,
                mode: 0o644,
                kind: EntryKind::File,
            })
            .collect();
        assert_eq!(pages(entries).skipped, 2);
    }

    #[test]
    fn what_a_comic_is_comes_from_its_first_bytes() {
        assert_eq!(container(&zip_of(&[("1.png", b"x")])), Some(Container::Zip));
        assert_eq!(
            container(b"7z\xBC\xAF\x27\x1C\x00\x04"),
            Some(Container::SevenZ)
        );
        assert_eq!(container(b"Rar!\x1A\x07\x00..."), Some(Container::Rar));
        assert_eq!(container(b"Rar!\x1A\x07\x01\x00.."), Some(Container::Rar));
        let mut tar = vec![0; 512];
        tar[257..262].copy_from_slice(b"ustar");
        assert_eq!(container(&tar), Some(Container::Tar));
        assert_eq!(container(b"\x1f\x8b\x08\x00"), Some(Container::Compressed));
        assert_eq!(container(b"just some text"), None);
        assert!(is_comic(Path::new("a/B.CBZ")));
        assert!(is_comic(Path::new("x.cbr")));
        assert!(!is_comic(Path::new("x.zip")));
    }

    #[test]
    fn text_from_the_file_reaches_the_screen_without_control_characters() {
        assert_eq!(clean("a\x1b[31mb\nc"), "a [31mb c");
        assert_eq!(clean(&"x".repeat(500)).len(), 160);
    }

    fn wait(comic: &mut Comic) -> Update {
        let start = std::time::Instant::now();
        loop {
            // What the comic says of itself comes on the side.
            match comic.poll() {
                Some(Update::Described | Update::Identified) => continue,
                Some(update) => return update,
                None => {}
            }
            assert!(start.elapsed().as_secs() < 30, "nothing arrived");
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    fn comic_at(dir: &Path, files: &[(&str, &[u8])]) -> Comic {
        let path = dir.join("c.cbz");
        std::fs::write(&path, zip_of(files)).unwrap();
        let mut comic = Comic::start(&path, Source::Archive(Kind::Zip));
        assert!(matches!(wait(&mut comic), Update::Listed(Ok(()))));
        comic
    }

    fn page_result(comic: &mut Comic, index: usize) -> Result<Decoded, String> {
        comic.read(index, 64, false);
        match wait(comic) {
            Update::Page {
                index: i, result, ..
            } => {
                assert_eq!(i, index);
                result.expect("read")
            }
            other => panic!("{other:?}"),
        }
    }

    /// A TAR of `files`.
    pub(crate) fn tar_of(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut tar = tar::Builder::new(Vec::new());
        for (name, data) in files {
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            tar.append_data(&mut header, name, *data).unwrap();
        }
        tar.into_inner().unwrap()
    }

    /// A 7z of `files`: all in one block when `solid`, else one block each.
    pub(crate) fn sevenz_of(path: &Path, files: &[(&str, &[u8])], solid: bool) {
        use sevenz_rust2::{ArchiveEntry, ArchiveWriter, SourceReader};
        let mut writer = ArchiveWriter::create(path).unwrap();
        if solid {
            let entries = files
                .iter()
                .map(|(n, _)| ArchiveEntry::new_file(n))
                .collect();
            let readers = files.iter().map(|(_, d)| SourceReader::from(*d)).collect();
            writer.push_archive_entries(entries, readers).unwrap();
        } else {
            for (name, data) in files {
                writer
                    .push_archive_entry(ArchiveEntry::new_file(name), Some(*data))
                    .unwrap();
            }
        }
        writer.finish().unwrap();
    }

    /// The red of the first pixel of a page decoded: which page it is.
    fn red(decoded: &Decoded) -> u8 {
        let (w, h) = decoded.1.size();
        decoded.1.scaled(w, h)[0]
    }

    #[test]
    fn a_comic_in_tar_or_7z_solid_or_not_is_read_page_by_page() {
        let dir = tempfile::tempdir().unwrap();
        let pngs: Vec<(String, Vec<u8>)> = (1..=6)
            .map(|i| (format!("{i:02}.png"), png(2, 2, [i as u8 * 30, 0, 0])))
            .collect();
        let mut files: Vec<(&str, &[u8])> = pngs
            .iter()
            .map(|(n, d)| (n.as_str(), d.as_slice()))
            .collect();
        // Something that is not a page, between them.
        files.insert(3, ("notes.txt", b"not a page"));
        let tar = dir.path().join("c.cbt");
        std::fs::write(&tar, tar_of(&files)).unwrap();
        let loose = dir.path().join("loose.cb7");
        sevenz_of(&loose, &files, false);
        let solid = dir.path().join("solid.cb7");
        sevenz_of(&solid, &files, true);
        for (path, kind) in [
            (tar, Kind::Tar),
            (loose, Kind::SevenZ),
            (solid, Kind::SevenZ),
        ] {
            let head = head(&path).unwrap();
            let expected = if kind == Kind::Tar {
                Container::Tar
            } else {
                Container::SevenZ
            };
            assert_eq!(container(&head), Some(expected), "{path:?}");
            let mut comic = Comic::start(&path, Source::Archive(kind));
            assert!(
                matches!(wait(&mut comic), Update::Listed(Ok(()))),
                "{path:?}"
            );
            assert_eq!(comic.len(), 6, "{path:?}");
            // Forward, then back to the start, then a jump.
            for index in [0, 1, 2, 3, 4, 5, 0, 4] {
                let page = page_result(&mut comic, index).unwrap();
                assert_eq!(red(&page), (index as u8 + 1) * 30, "{path:?} page {index}");
            }
        }
    }

    #[test]
    fn the_sizes_of_the_pages_are_learned_for_two_side_by_side() {
        let dir = tempfile::tempdir().unwrap();
        // The third page is wider than high: a double page.
        let pngs: Vec<(String, Vec<u8>)> = [(2, 3), (2, 3), (5, 3), (2, 3), (2, 3)]
            .iter()
            .enumerate()
            .map(|(i, &(w, h))| (format!("{i:02}.png"), png(w, h, [9, 9, 9])))
            .collect();
        let files: Vec<(&str, &[u8])> = pngs
            .iter()
            .map(|(n, d)| (n.as_str(), d.as_slice()))
            .collect();
        let zip = dir.path().join("c.cbz");
        std::fs::write(&zip, zip_of(&files)).unwrap();
        let tar = dir.path().join("c.cbt");
        std::fs::write(&tar, tar_of(&files)).unwrap();
        let solid = dir.path().join("c.cb7");
        sevenz_of(&solid, &files, true);
        for (path, kind) in [(zip, Kind::Zip), (tar, Kind::Tar), (solid, Kind::SevenZ)] {
            let mut comic = Comic::start(&path, Source::Archive(kind));
            assert!(matches!(wait(&mut comic), Update::Listed(Ok(()))));
            // Before the sizes are known, every page counts as narrow.
            assert_eq!(comic.spread_of(3), (3, Some(4)), "{path:?}");
            // A solid 7z learns them as it goes through, from a page read.
            if kind == Kind::SevenZ {
                page_result(&mut comic, 0).unwrap();
            }
            let started = std::time::Instant::now();
            while comic.spread_of(1) != (1, None) {
                comic.poll();
                comic.sizes_changed();
                assert!(started.elapsed().as_secs() < 30, "{path:?}");
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            assert_eq!(comic.page_sizes[2], Some((5, 3)), "{path:?}");
            assert_eq!(comic.spread_of(2), (2, None), "{path:?}");
            assert_eq!(comic.spread_of(4), (3, Some(4)), "{path:?}");
        }
    }

    #[test]
    fn the_cover_is_read_alone_for_autoview_within_its_limits() {
        let dir = tempfile::tempdir().unwrap();
        let (first, second) = (png(3, 5, [200, 0, 0]), png(4, 5, [0, 200, 0]));
        // Named out of order: the cover is the first in the natural order.
        let files: Vec<(&str, &[u8])> = vec![("p10.png", &second), ("p2.png", &first)];
        let zip = dir.path().join("c.cbz");
        std::fs::write(&zip, zip_of(&files)).unwrap();
        let tar = dir.path().join("c.cbt");
        std::fs::write(&tar, tar_of(&files)).unwrap();
        let solid = dir.path().join("c.cb7");
        sevenz_of(&solid, &files, true);
        let stop = AtomicBool::new(false);
        let limits = image::AUTOVIEW;
        for (path, kind) in [(&zip, Kind::Zip), (&tar, Kind::Tar), (&solid, Kind::SevenZ)] {
            let (info, _) = cover(path, kind, limits, &stop).unwrap().unwrap();
            assert_eq!((info.width, info.height), (3, 5), "{path:?}");
        }
        // Over the bytes of Autoview: V shows it.
        let small = image::Limits { file: 16, ..limits };
        let why = cover(&zip, Kind::Zip, small, &stop).unwrap().unwrap_err();
        assert!(why.ends_with(COVER_IN_V), "{why}");
        // Deep in a solid 7z, behind what is not a page: V shows it.
        let filler = vec![7u8; (archive::MAX_SKIP + 1) as usize];
        let deep = dir.path().join("deep.cb7");
        sevenz_of(&deep, &[("a.txt", &filler), ("p1.png", &first)], true);
        let why = cover(&deep, Kind::SevenZ, limits, &stop)
            .unwrap()
            .unwrap_err();
        assert!(
            why.contains("too deep") && why.ends_with(COVER_IN_V),
            "{why}"
        );
        // No pages, and a cover that is not an image.
        let empty = dir.path().join("empty.cbz");
        std::fs::write(&empty, zip_of(&[("notes.txt", b"text")])).unwrap();
        let why = cover(&empty, Kind::Zip, limits, &stop)
            .unwrap()
            .unwrap_err();
        assert_eq!(why, "No pages in this comic");
        let fake = dir.path().join("fake.cbz");
        std::fs::write(&fake, zip_of(&[("1.jpg", b"not a picture")])).unwrap();
        let why = cover(&fake, Kind::Zip, limits, &stop).unwrap().unwrap_err();
        assert!(why.contains("not an image"), "{why}");
    }

    #[test]
    fn comicinfo_is_read_and_its_double_pages_make_the_pairs() {
        let dir = tempfile::tempdir().unwrap();
        let page = png(2, 3, [9, 9, 9]);
        let xml = br#"<ComicInfo><Series>S</Series><Number>2</Number><Pages>
            <Page Image="0"/><Page Image="1"/><Page Image="2" DoublePage="true"/>
            <Page Image="3"/><Page Image="4"/></Pages></ComicInfo>"#;
        let files: Vec<(&str, &[u8])> = vec![
            ("ComicInfo.xml", xml),
            ("1.png", &page),
            ("2.png", &page),
            ("3.png", &page),
            ("4.png", &page),
            ("5.png", &page),
        ];
        let mut comic = comic_at(dir.path(), &files);
        assert!(comic.has_info());
        // Before it is read, every page counts as narrow.
        assert_eq!(comic.spread_of(2), (1, Some(2)));
        let started = std::time::Instant::now();
        while comic.info.is_none() || comic.memory.id.is_none() {
            comic.poll();
            assert!(started.elapsed().as_secs() < 30);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let info = comic.info.clone().unwrap().unwrap();
        assert_eq!(info.name().as_deref(), Some("S #2"));
        assert_eq!(comic.memory.name.as_deref(), Some("S #2"));
        // Page 3 is a double page, as it says.
        assert_eq!(comic.spread_of(2), (2, None));
        assert_eq!(comic.spread_of(1), (1, None));
        assert_eq!(comic.spread_of(4), (3, Some(4)));
        assert_eq!(comic.container(), "ZIP");
        // Known by its bytes and size, as a book that says nothing.
        let bytes = std::fs::read(dir.path().join("c.cbz")).unwrap();
        let id = crate::reading::identity(None, bytes.len() as u64, &bytes);
        assert_eq!(comic.memory.id.as_deref(), Some(id.as_str()));
    }

    #[test]
    fn a_page_is_read_and_decoded_and_one_that_is_not_an_image_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let red = png(4, 6, [255, 0, 0]);
        let mut comic = comic_at(dir.path(), &[("2.png", b"not an image"), ("1.png", &red)]);
        assert_eq!(comic.len(), 2);
        let (info, _) = page_result(&mut comic, 0).unwrap();
        assert_eq!((info.width, info.height), (4, 6));
        assert_eq!(
            page_result(&mut comic, 1).err().unwrap(),
            "Not an image that can be shown"
        );
    }

    #[test]
    fn a_page_over_the_limit_is_not_read_whatever_the_archive_says() {
        let dir = tempfile::tempdir().unwrap();
        let big = vec![0u8; MAX_PAGE as usize + 10];
        let mut comic = comic_at(dir.path(), &[("1.png", &big)]);
        let why = page_result(&mut comic, 0).err().unwrap();
        assert!(why.contains("over the limit"), "{why}");
        // The archive lying about the size: the reading stops at the limit.
        comic.pages.pages[0].size = 1;
        let why = page_result(&mut comic, 0).err().unwrap();
        assert!(why.contains("over the limit"), "{why}");
    }

    #[test]
    fn a_damaged_comic_says_so() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("c.cbz");
        let mut bytes = zip_of(&[("1.png", &png(2, 2, [0, 0, 0]))]);
        bytes.truncate(bytes.len() / 2);
        std::fs::write(&path, bytes).unwrap();
        let mut comic = Comic::start(&path, Source::Archive(Kind::Zip));
        assert!(matches!(wait(&mut comic), Update::Listed(Err(_))));
    }

    /// Lets the pages read ahead come, one after another, until none is.
    fn settle(comic: &mut Comic) {
        while comic.busy() {
            assert!(matches!(
                comic.poll(),
                None | Some(Update::Described | Update::Identified)
            ));
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    }

    fn kept_pages(comic: &Comic) -> Vec<usize> {
        let mut pages: Vec<_> = comic.kept.iter().map(|(i, _)| *i).collect();
        pages.sort_unstable();
        pages
    }

    #[test]
    fn pages_are_read_ahead_and_only_those_near_stay() {
        let dir = tempfile::tempdir().unwrap();
        let files: Vec<(String, Vec<u8>)> = (1..=8)
            .map(|i| (format!("{i}.png"), png(2, 2, [i as u8, 0, 0])))
            .collect();
        let files: Vec<(&str, &[u8])> = files
            .iter()
            .map(|(n, d)| (n.as_str(), d.as_slice()))
            .collect();
        let mut comic = comic_at(dir.path(), &files);
        comic.read_ahead(64);
        settle(&mut comic);
        assert_eq!(kept_pages(&comic), [1, 2, 3]);
        // On to page 2: 1 is behind it, 3 is after it, and 4 and 5 come.
        comic.current = 2;
        assert!(comic.take_kept(2).is_some());
        comic.read_ahead(64);
        settle(&mut comic);
        assert_eq!(kept_pages(&comic), [1, 3, 4, 5]);
        // A jump far away lets them all go but the two behind it (the
        // pair before, when two pages show side by side).
        comic.current = 7;
        assert!(comic.take_kept(7).is_none());
        assert_eq!(kept_pages(&comic), [5]);
        let first = page_result(&mut comic, 0).unwrap();
        comic.keep(0, first);
        assert_eq!(kept_pages(&comic), [5]);
    }

    #[test]
    fn a_page_read_is_made_the_size_it_shows_at_beforehand() {
        let dir = tempfile::tempdir().unwrap();
        let page = png(64, 64, [9, 9, 9]);
        let mut comic = comic_at(dir.path(), &[("1.png", &page), ("2.png", &page)]);
        // Before the screen is known, nothing is made beforehand.
        let (_, first) = page_result(&mut comic, 0).unwrap();
        assert_eq!(first.prepared(), None);
        // A frame of 4 by 2 cells of 8 by 16 pixels: 32 by 32.
        comic.set_screen(Some(((4, 2), (8, 16))));
        let (_, second) = page_result(&mut comic, 1).unwrap();
        assert_eq!(second.prepared(), Some((32, 32)));
        assert_eq!(second.scaled(32, 32), first.scaled(32, 32));
    }

    #[test]
    fn a_page_is_kept_whole_unless_it_is_too_large_and_not_asked_to_enlarge() {
        let whole = image::MAX_SIDE;
        assert_eq!(page_keep(whole, false, Some((3840, 5373))), whole);
        assert_eq!(
            page_keep(whole, false, Some((8000, 6000))),
            image::KEEP_GRAPHICS
        );
        assert_eq!(page_keep(whole, false, None), image::KEEP_GRAPHICS);
        assert_eq!(page_keep(whole, true, Some((8000, 6000))), whole);
        // For half blocks, what was asked.
        assert_eq!(page_keep(1024, false, Some((3840, 5373))), 1024);
    }

    #[test]
    fn over_the_bytes_kept_the_farthest_go_and_are_not_read_again() {
        let dir = tempfile::tempdir().unwrap();
        // Each page decoded is 16 x 16 in RGBA: three fit in KEPT_BYTES.
        let files: Vec<(String, Vec<u8>)> = (1..=6)
            .map(|i| (format!("{i}.png"), png(16, 16, [i as u8, 0, 0])))
            .collect();
        let files: Vec<(&str, &[u8])> = files
            .iter()
            .map(|(n, d)| (n.as_str(), d.as_slice()))
            .collect();
        let mut comic = comic_at(dir.path(), &files);
        comic.current = 1;
        let behind = page_result(&mut comic, 0).unwrap();
        comic.keep(0, behind);
        comic.read_ahead(64);
        settle(&mut comic);
        // Page 0 and two ahead filled the room: the third ahead is not read.
        assert_eq!(kept_pages(&comic), [0, 2, 3]);
        let far = page_result(&mut comic, 4).unwrap();
        comic.keep(4, far);
        // Over the room, page 4, the farthest, goes, and is not read ahead
        // again.
        assert_eq!(kept_pages(&comic), [0, 2, 3]);
        comic.read_ahead(64);
        assert!(!comic.busy());
    }

    proptest! {
        #[test]
        fn the_natural_order_is_total(a in "[a-c0-2/.]{0,6}", b in "[a-c0-2/.]{0,6}", c in "[a-cA-C0-2/.]{0,6}") {
            prop_assert_eq!(natural_cmp(&a, &b), natural_cmp(&b, &a).reverse());
            prop_assert_eq!(natural_cmp(&a, &b) == Ordering::Equal, a == b);
            if natural_cmp(&a, &b) != Ordering::Greater && natural_cmp(&b, &c) != Ordering::Greater {
                prop_assert_ne!(natural_cmp(&a, &c), Ordering::Greater);
            }
        }
    }
}
