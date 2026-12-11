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

pub(crate) mod program;

/// Sets the program that reads comics in RAR, from the options: empty, none.
pub fn set_rar_reader(program: &str) {
    program::set(program);
}

/// The program that reads comics in RAR, if the user named one.
pub fn rar_reader() -> Option<String> {
    program::chosen()
}

/// Where the pages of a comic come from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// An archive read here, in Rust.
    Archive(Kind),
    /// A program outside Xylem that takes the commands of 7-Zip (a RAR).
    Program(String),
}

/// The pages being listed.
enum Listed {
    Archive(Listing<Pages>),
    Program {
        rx: Receiver<Result<Pages, String>>,
        _stop: StopOnDrop,
    },
}

/// The most bytes of one page: over it, the page is not read.
pub const MAX_PAGE: u64 = if cfg!(test) { 1 << 20 } else { 64 << 20 };

/// The bytes read of the start of a comic to tell what it is.
pub const HEAD: u64 = 512;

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
    }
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

/// What reading a page gave: `None` when it was left behind before it began.
pub type PageRead = Option<Result<Decoded, String>>;

/// A page asked of the thread that reads the comic.
struct Request {
    page: Page,
    limits: image::Limits,
    stop: Arc<AtomicBool>,
    reply: Sender<PageRead>,
}

/// A page being read.
struct Pending {
    index: usize,
    whole: bool,
    rx: Receiver<PageRead>,
    _stop: StopOnDrop,
}

/// What arrived from the threads of a comic.
#[derive(Debug)]
pub enum Update {
    /// The pages were listed, or why they could not be.
    Listed(Result<(), String>),
    /// Page `index` was read (`whole`: the whole image, to enlarge it).
    Page {
        index: usize,
        whole: bool,
        result: PageRead,
    },
}

/// A comic open in the viewer.
pub struct Comic {
    listing: Option<Listed>,
    pages: Pages,
    /// The page on the screen, from 0.
    pub current: usize,
    requests: Sender<Request>,
    /// The page on the screen being read, and the next one read ahead.
    reading: Option<Pending>,
    ahead: Option<Pending>,
    /// Pages decoded that are not on the screen: only the neighbours of the
    /// current one are kept.
    kept: Vec<(usize, Decoded)>,
}

impl Comic {
    /// Lists the pages of the comic at `path` in another thread; another
    /// one reads its pages as they are asked for.
    pub fn start(path: &Path, source: Source) -> Self {
        let listing = match &source {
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
        Comic {
            listing: Some(listing),
            pages: Pages::default(),
            current: 0,
            requests: reader(path.to_path_buf(), source),
            reading: None,
            ahead: None,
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
        self.listing.is_some() || self.reading.is_some() || self.ahead.is_some()
    }

    /// The page on the screen is being read.
    pub fn reading(&self) -> bool {
        self.listing.is_some() || self.reading.is_some()
    }

    /// What arrived, one thing at a time.
    pub fn poll(&mut self) -> Option<Update> {
        if let Some(listing) = &mut self.listing {
            let result = match listing {
                Listed::Archive(listing) => listing.poll()?.map_err(|e| e.to_string()),
                Listed::Program { rx, .. } => match rx.try_recv() {
                    Ok(result) => result,
                    Err(TryRecvError::Empty) => return None,
                    Err(TryRecvError::Disconnected) => Err("the listing stopped".into()),
                },
            };
            self.listing = None;
            return Some(Update::Listed(match result {
                Ok(pages) => {
                    self.pages = pages;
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
                    if let Some(Ok(decoded)) = result {
                        self.keep(index, decoded);
                    }
                }
                Err(TryRecvError::Disconnected) => self.ahead = None,
                Err(TryRecvError::Empty) => {}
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
            result,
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

    /// Reads page `index` ahead, unless it is kept or being read already.
    pub fn read_ahead(&mut self, index: usize, keep: u32) {
        let busy = |p: &Option<Pending>| p.as_ref().is_some_and(|p| p.index == index);
        if index >= self.len()
            || busy(&self.reading)
            || busy(&self.ahead)
            || self.kept.iter().any(|(i, _)| *i == index)
        {
            return;
        }
        self.ahead = self.ask(index, keep, false);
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
            stop: stop.clone(),
            reply,
        };
        if let Err(mpsc::SendError(request)) = self.requests.send(request) {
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

    /// Keeps page `index`, decoded, if it is a neighbour of the current one.
    pub fn keep(&mut self, index: usize, decoded: Decoded) {
        if index.abs_diff(self.current) == 1 {
            self.kept.retain(|(i, _)| *i != index);
            self.kept.push((index, decoded));
        }
    }

    /// Page `index`, if it was kept; the pages kept that are no longer next
    /// to the current one are let go.
    pub fn take_kept(&mut self, index: usize) -> Option<Decoded> {
        let at = self.kept.iter().position(|(i, _)| *i == index);
        let taken = at.map(|at| self.kept.swap_remove(at).1);
        let current = self.current;
        self.kept.retain(|(i, _)| i.abs_diff(current) == 1);
        if self
            .ahead
            .as_ref()
            .is_some_and(|p| p.index.abs_diff(current) > 1)
        {
            self.ahead = None;
        }
        taken
    }

    /// How many pages are kept decoded, besides the one on the screen.
    #[cfg(test)]
    pub fn kept(&self) -> usize {
        self.kept.len()
    }
}

/// The thread that reads the pages of the comic: from one open archive, or
/// through the program. A page asked for and left behind before it begins is
/// skipped; one left behind while the program reads it stops the program.
fn reader(path: PathBuf, source: Source) -> Sender<Request> {
    let (tx, rx) = mpsc::channel::<Request>();
    std::thread::spawn(move || {
        let mut reader = None;
        for request in rx {
            if request.stop.load(AtomicOrdering::Relaxed) {
                continue;
            }
            let result = match &source {
                Source::Archive(kind) => {
                    let opened = reader.get_or_insert_with(|| {
                        crate::panic_guard::catch(|| archive::Reader::open_as(&path, *kind))
                            .unwrap_or_else(|| Err(std::io::Error::other("the comic is damaged")))
                            .map_err(|e| {
                                format!("Cannot open the comic: {}", clean(&e.to_string()))
                            })
                    });
                    match opened {
                        Ok(archive) => read_page(archive, &request),
                        Err(why) => Some(Err(why.clone())),
                    }
                }
                Source::Program(name) => read_page_with(name, &path, &request),
            };
            let _ = request.reply.send(result);
        }
    });
    tx
}

fn over_the_limit() -> String {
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
    image::read(image::Source::Bytes(bytes), request.limits, &request.stop)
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
            if let Some(update) = comic.poll() {
                return update;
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

    #[test]
    fn the_page_read_ahead_is_kept_and_only_the_neighbours_stay() {
        let dir = tempfile::tempdir().unwrap();
        let files: Vec<(String, Vec<u8>)> = (1..=4)
            .map(|i| (format!("{i}.png"), png(2, 2, [i as u8, 0, 0])))
            .collect();
        let files: Vec<(&str, &[u8])> = files
            .iter()
            .map(|(n, d)| (n.as_str(), d.as_slice()))
            .collect();
        let mut comic = comic_at(dir.path(), &files);
        comic.read_ahead(1, 64);
        while comic.busy() {
            assert!(comic.poll().is_none());
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert_eq!(comic.kept(), 1);
        comic.current = 1;
        assert!(comic.take_kept(1).is_some());
        comic.current = 3;
        let page = page_result(&mut comic, 3).unwrap();
        comic.keep(2, page);
        let first = page_result(&mut comic, 0).unwrap();
        comic.keep(0, first);
        // Page 0 is no neighbour of page 3.
        assert_eq!(comic.kept(), 1);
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
