//! EPUB ebooks (docs/plans/viewer-ebooks.md) shown as a document: what the
//! book says of itself and what it carries besides text (scripts, things
//! fetched from outside, DRM) at the top, then its contents as links, then
//! its chapters in reading order, each starting at a heading the contents
//! and `]`/`[` lead to.
//!
//! The book is hostile, as an Office package is (the same [`Package`] and
//! [`Xml`]): each part decompressed up to a limit, no DTD ever read, paths
//! taken only as names of parts of the package, and the text going into the
//! document as text, never as Markdown. Nothing in it is run or fetched.

use std::collections::{HashMap, HashSet};
use std::io::{Read, Seek};
use std::time::Instant;

use pulldown_cmark::{CowStr, Event, LinkType, Tag, TagEnd};

use super::doc_events::{DocEvents, Look};
use super::markdown::{self, Doc};
pub use super::package::Limits;
use super::package::{Ev, MAX_DEPTH, Package, Xml, attr, resolve};

pub mod fb2;
pub mod mobi;

/// Most events of the document.
const MAX_EVENTS: usize = 4_000_000;
/// Chapters read, at most, and entries of the contents.
const MAX_CHAPTERS: usize = 10_000;
/// Addresses and names listed in the panel, at most, of each kind.
const MAX_LISTED: usize = 1_000;
/// Elements kept open at once while a chapter is read: past them an element
/// is read as if it had no tag (a chapter that never closes anything).
const MAX_FRAMES: usize = 2 * MAX_DEPTH;
/// Most bytes of one piece of text kept (a title, a cell, a code block).
const MAX_TEXT: usize = 64 * 1024;
/// Most bytes kept of the text of a note, of the notes in all, and how many
/// elements with an id are kept.
const MAX_NOTE: usize = 4096;
const MAX_CAPTURED: usize = 8 << 20;
const MAX_TEXTS: usize = 50_000;
/// Most images of a book that can be opened; the others stay a line of text.
const MAX_PICTURES: usize = 10_000;
/// How much of the start of an image is read for its size.
const PICTURE_HEAD: u64 = 64 * 1024;
/// The tallest image, in its own pixels, shown inside a line of text.
const INLINE_HEIGHT: u32 = 48;
/// How many times larger than it is an image inside a line may be shown.
const INLINE_GROW: f64 = 2.0;
use super::markdown::FIGURE_CELLS;
pub use super::markdown::PICTURE_CELL;

/// Events of a document, with where each stands in the source.
type Events = Vec<(Event<'static>, std::ops::Range<usize>)>;

/// Where a link leads: a part of the package and a fragment in it.
type Target = (String, Option<String>);

/// Where an image of the book is, by what its address says: a part of the
/// package, or why there is nothing to open. Nothing is ever fetched.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PictureAt {
    /// A part of the package, by its name: it may not be there, or not be an
    /// image, which only reading it tells.
    Part(String),
    /// A file embedded in a FictionBook (`binary`), by its id.
    Binary(String),
    /// An address on the internet.
    Outside,
    /// The image itself in the address (`data:`).
    Inline,
    /// No address, one of a kind not known, or one that climbs out of the
    /// package.
    Nowhere,
}

/// What the book drawn as pages needs of an EPUB
/// (docs/plans/viewer-ebook-graphic.md): the XHTML of its chapters in the
/// order of its spine, its style sheets and its fonts, each by its part's
/// name. The fonts the book obfuscates come out as they were before.
///
/// The chapters are numbered as the book read as text numbers them (every
/// part of the spine once), so that a place kept in one is the same place
/// in the other: a chapter that cannot be read has an empty text.
#[derive(Debug, Default)]
pub struct PagesSource {
    pub chapters: Vec<(String, String)>,
    pub sheets: HashMap<String, String>,
    pub fonts: HashMap<String, Vec<u8>>,
    /// The contents: the level (1 at the top), the title, and the chapter
    /// and the fragment in it each entry leads to.
    pub toc: Vec<(usize, String, Option<usize>, Option<String>)>,
    /// The images the book lists, by their part's name.
    pub images: HashMap<String, Vec<u8>>,
}

/// The most style sheets and fonts taken from a book, and the most bytes of
/// each and of all.
pub const MAX_SHEETS: usize = 200;
pub const MAX_SHEET_BYTES: usize = 1 << 20;
pub const MAX_SHEETS_BYTES: usize = 4 << 20;
pub const MAX_FONTS: usize = 64;
pub const MAX_FONT_BYTES: usize = 16 << 20;
pub const MAX_FONTS_BYTES: usize = 64 << 20;
pub const MAX_IMAGES: usize = 4000;
pub const MAX_IMAGE_BYTES: usize = 32 << 20;
pub const MAX_IMAGES_BYTES: usize = 256 << 20;

/// The chapters, sheets, fonts and contents of an EPUB, with the limits of
/// the book read as text; encrypted chapters and those that are not XHTML
/// are empty, and fonts too large or of a kind not read are left out.
pub fn pages_source<R: Read + Seek>(reader: R, limits: Limits) -> Result<PagesSource, String> {
    let mut pkg = Package::open(reader, limits)
        .map_err(|why| why.says("Not an EPUB this viewer can read", "book"))?;
    let container = pkg
        .text("META-INF/container.xml")
        .ok_or("No META-INF/container.xml: not an EPUB")?;
    let opf_path = rootfile(&container, pkg.deadline).ok_or("The EPUB names no package file")?;
    let opf_text = pkg
        .text(&opf_path)
        .ok_or_else(|| format!("No {opf_path} in the EPUB"))?;
    let opf = Opf::read(&opf_text, &opf_path, pkg.deadline);
    let mut found = Findings::default();
    let encrypted = encryption(&mut pkg, &mut found);
    let obfuscated = obfuscated_fonts(&mut pkg);
    let identifier = opf
        .meta
        .iter()
        .find(|(l, _)| l == "Identifier")
        .map(|(_, v)| v.clone())
        .unwrap_or_default();
    let mut out = PagesSource::default();
    let mut seen = HashSet::new();
    for idref in &opf.spine {
        if out.chapters.len() >= MAX_CHAPTERS || pkg.late() {
            break;
        }
        let Some(item) = opf.manifest.get(idref) else {
            continue;
        };
        let Some(path) = &item.path else { continue };
        if !seen.insert(path.clone()) {
            continue;
        }
        let readable = !encrypted.contains(path)
            && (item.media.contains("html") || item.media.contains("xml"));
        let text = readable.then(|| pkg.text(path)).flatten();
        out.chapters.push((path.clone(), text.unwrap_or_default()));
    }
    out.toc = contents(&mut pkg, &opf)
        .into_iter()
        .map(|e| {
            let (part, fragment) = e.target.unzip();
            let chapter = part.and_then(|p| out.chapters.iter().position(|(c, _)| *c == p));
            (e.level, e.title, chapter, fragment.flatten())
        })
        .collect();
    let (mut sheet_bytes, mut font_bytes, mut image_bytes) = (0usize, 0usize, 0usize);
    for id in &opf.order {
        if pkg.late() {
            break;
        }
        let Some(item) = opf.manifest.get(id) else {
            continue;
        };
        let Some(path) = &item.path else { continue };
        let lower = path.to_ascii_lowercase();
        let media = item.media.to_ascii_lowercase();
        if media.starts_with("image/") && !media.contains("svg") {
            if out.images.len() >= MAX_IMAGES
                || image_bytes >= MAX_IMAGES_BYTES
                || encrypted.contains(path)
            {
                continue;
            }
            if let Some(bytes) = pkg.bytes(path).filter(|b| b.len() <= MAX_IMAGE_BYTES) {
                image_bytes += bytes.len();
                out.images.insert(path.clone(), bytes);
            }
        } else if media == "text/css" || lower.ends_with(".css") {
            if out.sheets.len() >= MAX_SHEETS || sheet_bytes >= MAX_SHEETS_BYTES {
                continue;
            }
            if let Some(css) = pkg.text(path).filter(|c| c.len() <= MAX_SHEET_BYTES) {
                sheet_bytes += css.len();
                out.sheets.insert(path.clone(), css);
            }
        } else if media.starts_with("font/")
            || media.contains("opentype")
            || media.contains("truetype")
            || media.contains("woff")
            || media.contains("font")
            || [".ttf", ".otf", ".woff", ".woff2"]
                .iter()
                .any(|e| lower.ends_with(e))
        {
            if out.fonts.len() >= MAX_FONTS
                || font_bytes >= MAX_FONTS_BYTES
                || encrypted.contains(path)
            {
                continue;
            }
            let Some(mut bytes) = pkg.bytes(path).filter(|b| b.len() <= MAX_FONT_BYTES) else {
                continue;
            };
            if let Some(algorithm) = obfuscated.get(path) {
                super::typeset::fonts::deobfuscate(&mut bytes, algorithm, &identifier);
            }
            font_bytes += bytes.len();
            out.fonts.insert(path.clone(), bytes);
        }
    }
    Ok(out)
}

/// The fonts `META-INF/encryption.xml` says are obfuscated, with the
/// algorithm of each (IDPF or Adobe): obfuscation is not DRM, and is undone.
fn obfuscated_fonts<R: Read + Seek>(pkg: &mut Package<R>) -> HashMap<String, String> {
    let mut out = HashMap::new();
    let Some(text) = pkg.text("META-INF/encryption.xml") else {
        return out;
    };
    let mut xml = Xml::html(&text, pkg.deadline);
    let mut algorithm = String::new();
    while let Ok(Some(ev)) = xml.next() {
        match ev {
            Ev::Start(n, _) if n == "EncryptedData" => algorithm.clear(),
            Ev::Start(n, a) | Ev::Empty(n, a) if n == "EncryptionMethod" => {
                algorithm = attr(&a, "Algorithm").unwrap_or("").to_string();
            }
            Ev::Start(n, a) | Ev::Empty(n, a) if n == "CipherReference" => {
                let Some(uri) = attr(&a, "URI") else { continue };
                if super::typeset::fonts::OBFUSCATIONS.contains(&algorithm.as_str())
                    && let Some(p) = resolve("", &percent_decode(uri))
                    && out.len() < MAX_FONTS
                {
                    out.insert(p, algorithm.clone());
                }
            }
            _ => {}
        }
    }
    out
}

/// The place the link of image `index` of a book leads to: no heading, note
/// or chapter has a place of this form.
pub fn picture_place(index: usize) -> String {
    format!("i{index}")
}

/// The page of the printed book an image is the scan of, by its name:
/// `index-161_1.jpg` is of page 161. A book converted from a PDF names its
/// images so, and its contents lead to the pages by their numbers
/// (`#161`), anchors the conversion may have left out of the text.
pub fn scanned_page(address: &str) -> Option<u32> {
    let name = address.rsplit('/').next()?;
    let (page, rest) = name.strip_prefix("index-")?.split_once('_')?;
    (!rest.is_empty() && page.len() <= 9 && page.bytes().all(|b| b.is_ascii_digit()))
        .then(|| page.parse().ok())
        .flatten()
}

/// The image a place is of (see [`picture_place`]), if it is of one.
pub fn picture_index(place: &str) -> Option<usize> {
    place.strip_prefix('i')?.parse().ok()
}

/// The bytes of the part `part` of the book in `reader`, to be read as an
/// image: only a part of the package, whole, within the limits of one.
pub fn picture_bytes<R: Read + Seek>(
    reader: R,
    limits: Limits,
    part: &str,
) -> Result<Vec<u8>, String> {
    let mut pkg =
        Package::open(reader, limits).map_err(|_| "The book cannot be read again".to_string())?;
    if !pkg.has(part) {
        return Err("The book has no such picture".into());
    }
    let bytes = pkg
        .bytes(part)
        .ok_or("This picture of the book cannot be read")?;
    if pkg.cut {
        return Err(format!(
            "This picture is over the limit of {} MiB for a part of a book",
            limits.part >> 20
        ));
    }
    Ok(bytes)
}

/// Whether the file is named as an EPUB.
pub fn is_epub(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("epub"))
}

/// A book read, in its two views: the report on the file and the book to
/// read; and what the reader needs besides them.
pub struct Book {
    /// What the file is and carries, the contents as links, then the text.
    pub report: Doc,
    /// The title page, then the text, with the footnotes apart and their
    /// calls as superscripts.
    pub reading: Doc,
    pub chapters: Vec<Chapter>,
    /// The contents, each entry with the place it leads to.
    pub toc: Vec<TocEntry>,
    /// The text of each note, by the place its call leads to (`n12`).
    pub notes: HashMap<Box<str>, String>,
    /// The place of each note of `notes`, by its part and fragment: for a
    /// call in the pages of the book.
    pub note_places: HashMap<(String, String), Box<str>>,
    /// How many paragraphs a conversion cut were joined (see
    /// [`super::joins`]).
    pub joined: usize,
    /// The images, in the order of the text: the link of each one leads to
    /// [`picture_place`] of its number here.
    pub pictures: Vec<PictureAt>,
    /// For each image, the cells it takes inside its line of the book to
    /// read; `None` for one that stays a line of text (`[image: ...]`).
    pub picture_cells: Vec<Option<u16>>,
    /// For each image, its size in pixels when it is a figure of the book
    /// to read, with rows of its own between the paragraphs; `None` for
    /// the others. The layout of the book holds them (see
    /// [`Doc::figures_placed`]).
    #[cfg_attr(not(test), allow(dead_code))]
    pub picture_figures: Vec<Option<(u32, u32)>>,
    /// What the report warns about, in a line, when there is anything.
    pub warning: Option<String>,
    /// Where the reading stopped, when the book is remembered: the chapter
    /// and the line within it.
    pub at: Option<(usize, usize)>,
    /// What the book says it is, and its title and author, for what is kept
    /// of its reading.
    pub identifier: Option<String>,
    pub title: Option<String>,
    pub author: Option<String>,
}

/// A chapter: the place it starts at (see [`Doc::place`]), in both views;
/// its title; and how many words it has.
#[derive(Debug, Clone, PartialEq)]
pub struct Chapter {
    pub place: Box<str>,
    pub title: String,
    pub words: usize,
}

/// An entry of the contents: its level (1 at the top), title, and the place
/// it leads to.
#[derive(Debug, Clone, PartialEq)]
pub struct TocEntry {
    pub level: usize,
    pub title: String,
    pub place: Option<Box<str>>,
}

/// The book in the package `reader`, laid out for `width`, or why it is not
/// one (the bytes are then shown).
#[cfg(test)]
pub fn render<R: Read + Seek>(reader: R, limits: Limits, width: usize) -> Result<Book, String> {
    render_with(reader, limits, width, &|_| {
        crate::reading::Summary::default()
    })
}

/// As [`render`], with what is kept of the reading of the book: `reading`
/// is asked with the identifier the book gives (`dc:identifier`), and what
/// it answers goes on the title page and in the report.
#[cfg(test)]
pub fn render_with<R: Read + Seek>(
    reader: R,
    limits: Limits,
    width: usize,
    reading: &dyn Fn(Option<&str>) -> crate::reading::Summary,
) -> Result<Book, String> {
    render_pictured(reader, limits, width, None, true, reading)
}

/// A screen that draws pictures: the size of a cell in pixels, and how
/// many rows of text it shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PictureScreen {
    pub cell: (u16, u16),
    pub rows: usize,
}

/// As [`render_with`], for a screen that draws pictures: the small images
/// of the book take their place inside the lines, and the others are
/// figures between the paragraphs (see
/// docs/plans/viewer-ebook-pictures-inline.md). With `None`, each image is a
/// line of text.
pub fn render_pictured<R: Read + Seek>(
    reader: R,
    limits: Limits,
    width: usize,
    screen: Option<PictureScreen>,
    join: bool,
    reading: &dyn Fn(Option<&str>) -> crate::reading::Summary,
) -> Result<Book, String> {
    let cell = screen.map(|s| s.cell);
    let mut pkg = Package::open(reader, limits).map_err(|why| {
        why.says(
            "Not an EPUB this viewer can read: showing the bytes",
            "book",
        )
    })?;
    let container = pkg
        .text("META-INF/container.xml")
        .ok_or("No META-INF/container.xml: not an EPUB, showing the bytes")?;
    let opf_path = rootfile(&container, pkg.deadline)
        .ok_or("The EPUB names no package file (OPF): showing the bytes")?;
    let opf_text = pkg
        .text(&opf_path)
        .ok_or_else(|| format!("No {opf_path} in the EPUB: showing the bytes"))?;
    let opf = Opf::read(&opf_text, &opf_path, pkg.deadline);

    let mut found = Findings::default();
    manifest_findings(&mut pkg, &opf, &opf_path, &mut found);
    let encrypted = encryption(&mut pkg, &mut found);

    let toc = contents(&mut pkg, &opf);

    // The chapters, each once, in the order of the spine.
    let mut seen = HashSet::new();
    let mut chapters: Vec<(String, String)> = Vec::new();
    for idref in &opf.spine {
        if chapters.len() >= MAX_CHAPTERS {
            break;
        }
        let Some(item) = opf.manifest.get(idref) else {
            push_listed(&mut found.missing, format!("spine item {idref}"));
            continue;
        };
        let Some(path) = &item.path else { continue };
        if seen.insert(path.clone()) {
            chapters.push((path.clone(), item.media.clone()));
        }
    }

    let mut w = Writer::new();
    w.pictures_open = true;
    w.join = join;
    // For a screen that draws pictures, the size of each image the book
    // lists, from its first bytes: what tells a figure from an image that
    // goes inside a line, before the chapters are read.
    if cell.is_some() {
        for id in opf.order.iter().take(MAX_PICTURES) {
            if pkg.late() {
                break;
            }
            let Some(item) = opf
                .manifest
                .get(id)
                .filter(|i| i.media.starts_with("image/"))
            else {
                continue;
            };
            let Some(path) = &item.path else { continue };
            if let Some(size) = pkg
                .head(path, PICTURE_HEAD)
                .and_then(|head| super::image::size_of(&head))
            {
                w.sizes.insert(path.clone(), size);
            }
        }
    }
    // An image inside a line stands where the book has it, with the spaces
    // the book has around it and no others.
    w.pictures_tight = cell.is_some();
    let mut late = false;
    let mut book_chapters = Vec::new();
    for (i, (path, media)) in chapters.iter().enumerate() {
        if w.d.cut || pkg.late() {
            late = true;
            break;
        }
        let n = i + 1;
        let place: Box<str> = format!("c{n}").into();
        let named = toc
            .iter()
            .find(|e| e.target.as_ref().is_some_and(|(p, _)| p == path))
            .map(|e| e.title.clone())
            .filter(|t| !t.is_empty());
        let title = named.clone().unwrap_or_else(|| file_stem(path));
        w.begin_chapter(path, place.clone());
        if encrypted.contains(path) {
            w.note(&format!("[chapter {n}: encrypted, cannot be read]"));
        } else if !media.contains("html") && !media.contains("xml") {
            w.note(&format!("[chapter {n}: {media}, not shown]"));
        } else {
            match pkg.text(path) {
                Some(text) => match w.chapter(&text, pkg.deadline) {
                    Ok(l) => late |= l,
                    Err(why) => w.note(&format!("[chapter {n}: cannot be read: {why}]")),
                },
                None if pkg.has(path) => {
                    w.note(&format!("[chapter {n}: over the limits, not read]"));
                }
                None => {
                    push_listed(&mut found.missing, path.clone());
                    w.note(&format!("[chapter {n}: {path} is not in the file]"));
                }
            }
        }
        let words = w.end_chapter(&title);
        // No name in the contents: the chapter's own heading, if it has one.
        let own = w.title.trim();
        let title = match named {
            None if !own.is_empty() => own.to_string(),
            _ => title,
        };
        book_chapters.push(Chapter {
            place,
            title,
            words,
        });
    }
    // The size of each image, from its first bytes: what its line reserves.
    let (picture_cells, picture_figures) = match cell {
        Some(cell) => {
            // Those the book does not list are measured now.
            let mut sizes: HashMap<&str, Option<(u32, u32)>> = w
                .sizes
                .iter()
                .map(|(part, size)| (part.as_str(), Some(*size)))
                .collect();
            let sizes: Vec<Option<(u32, u32)>> = w
                .pictures
                .iter()
                .map(|at| {
                    let PictureAt::Part(part) = at else {
                        return None;
                    };
                    *sizes.entry(part.as_str()).or_insert_with(|| {
                        if pkg.late() {
                            return None;
                        }
                        let head = pkg.head(part, PICTURE_HEAD)?;
                        super::image::size_of(&head)
                    })
                })
                .collect();
            cells_and_figures(&sizes, cell, width)
        }
        None => (Vec::new(), Vec::new()),
    };
    late |= pkg.late();
    found.merge(&w.found);
    found.images_open = true;
    css_findings(&mut pkg, &opf, &mut found);
    let cut = pkg.cut || late || w.d.cut;
    Ok(assemble(
        Front {
            opf,
            found,
            encrypted: encrypted.len(),
            toc,
            w,
            chapters: book_chapters,
            cut,
            picture_cells,
            picture_figures,
            screen,
        },
        limits,
        width,
        reading,
    ))
}

/// What a book's own format gave, for [`assemble`]: what the book says of
/// itself and carries, its contents, and its chapters written.
struct Front {
    opf: Opf,
    found: Findings,
    /// Parts encrypted (DRM).
    encrypted: usize,
    toc: Vec<Entry>,
    w: Writer,
    chapters: Vec<Chapter>,
    /// Only the start was read.
    cut: bool,
    /// The cells each image takes inside its line (see [`Book`]); empty
    /// when every image is a line of text.
    picture_cells: Vec<Option<u16>>,
    /// The size of each image that is a figure (see [`Book`]).
    picture_figures: Vec<Option<(u32, u32)>>,
    /// The screen the figures are laid out for.
    screen: Option<PictureScreen>,
}

/// The cells an image of `size` pixels takes inside a line of text, in a
/// column `width` cells wide of cells of `cell` pixels: as tall as the line,
/// never more than [`INLINE_GROW`] times its size, never wider than the
/// column. `None` for one too tall for a line.
fn inline_cells(size: (u32, u32), cell: (u16, u16), width: usize) -> Option<u16> {
    let (w, h) = size;
    if w == 0 || h == 0 || h > INLINE_HEIGHT || cell.0 == 0 || cell.1 == 0 || width == 0 {
        return None;
    }
    let scale = (f64::from(cell.1) / f64::from(h)).min(INLINE_GROW);
    let cells = (f64::from(w) * scale / f64::from(cell.0)).ceil();
    let most = width.min(crate::graphics::MOST_CELLS) as f64;
    Some(cells.clamp(1.0, most) as u16)
}

/// The cells of each image of a book inside its line, and the size of each
/// that is a figure.
type CellsAndFigures = (Vec<Option<u16>>, Vec<Option<(u32, u32)>>);

/// For the size of each image of a book (`None`: unknown), its cells inside
/// its line when it is small enough, else its size as a figure.
fn cells_and_figures(
    sizes: &[Option<(u32, u32)>],
    cell: (u16, u16),
    width: usize,
) -> CellsAndFigures {
    let cells: Vec<Option<u16>> = sizes
        .iter()
        .map(|size| inline_cells((*size)?, cell, width))
        .collect();
    let figures = sizes
        .iter()
        .zip(&cells)
        .map(|(size, cells)| size.filter(|_| cells.is_none()))
        .collect();
    (cells, figures)
}

/// In the events of the book to read, the text of each image that shows as
/// a picture (`[image: ...]`) becomes its cells: as many [`PICTURE_CELL`] as
/// `cells` says, inside its line; or, for a figure, a paragraph of its own
/// of [`FIGURE_CELLS`] of them, which the layout gives its rows.
///
/// A figure right in a paragraph parts it where it stands. One deeper in a
/// paragraph (in a link, in bold) or in a heading (a chapter whose title is
/// an image) comes out of it, to a paragraph of its own after it. Anywhere
/// else (the text of an item, a cell) it stays a line of text, and is taken
/// out of `figures`.
fn reserve_pictures(
    events: Events,
    cells: &[Option<u16>],
    figures: &mut [Option<(u32, u32)>],
) -> Events {
    /// What an open element is, for where a figure may go.
    #[derive(Clone, Copy, PartialEq)]
    enum Open {
        Paragraph,
        Heading,
        /// Emphasis, a link: text inside a block.
        Inline,
        Other,
    }
    if cells.iter().all(Option::is_none) && figures.iter().all(Option::is_none) {
        return events;
    }
    let fill = |n: usize| -> CowStr<'static> {
        std::iter::repeat_n(PICTURE_CELL, n)
            .collect::<String>()
            .into()
    };
    let mut out: Events = Vec::with_capacity(events.len());
    let mut stack: Vec<Open> = Vec::new();
    // The image whose link is open: the cells left to write for it, and
    // whether it is a figure parted from its paragraph here.
    let mut open: Option<(usize, bool)> = None;
    // Links inside it, which end before it does.
    let mut depth = 0usize;
    // Where the paragraph being written starts in `out`.
    let mut para_at = 0usize;
    // A figure being taken out of its block, and those waiting for the
    // block to end.
    let mut taken: Option<Events> = None;
    let mut waiting: Vec<Events> = Vec::new();
    let mut events = events.into_iter().peekable();
    while let Some((ev, range)) = events.next() {
        match &ev {
            Event::Start(Tag::Link { dest_url, .. }) if open.is_none() => {
                let n = picture_index(dest_url.trim_start_matches('#'));
                let inline = n.and_then(|n| cells.get(n).copied().flatten());
                let figure = n.filter(|&n| figures.get(n).is_some_and(Option::is_some));
                // The block the link is in, and whether it is right in it.
                let block = stack.iter().rev().find(|o| **o != Open::Inline).copied();
                let direct = stack.last() != Some(&Open::Inline);
                match (inline, figure, block) {
                    (Some(c), ..) => open = Some((usize::from(c), false)),
                    (None, Some(_), Some(Open::Paragraph)) if direct => {
                        // A paragraph of its own: what came before it in
                        // this one ends here, with no space left hanging.
                        if out.len() > para_at {
                            if let Some((Event::Text(t), _)) = out.last_mut() {
                                *t = t.trim_end().to_string().into();
                            }
                            out.push((Event::End(TagEnd::Paragraph), range.clone()));
                            out.push((Event::Start(Tag::Paragraph), range.clone()));
                            para_at = out.len();
                        }
                        open = Some((FIGURE_CELLS, true));
                    }
                    (None, Some(_), Some(Open::Paragraph | Open::Heading)) => {
                        // Taken out of where it stood, with the space
                        // that was before it.
                        if let Some((Event::Text(t), _)) = out.last_mut() {
                            *t = t.trim_end().to_string().into();
                        }
                        open = Some((FIGURE_CELLS, false));
                        taken = Some(Vec::new());
                    }
                    (None, Some(n), _) => figures[n] = None,
                    (None, None, _) => {}
                }
                // A link that is no picture ends as any other element does.
                if open.is_none() {
                    stack.push(Open::Inline);
                }
                taken.as_mut().unwrap_or(&mut out).push((ev, range));
            }
            Event::Start(Tag::Link { .. }) if open.is_some() => {
                depth += 1;
                taken.as_mut().unwrap_or(&mut out).push((ev, range));
            }
            Event::End(TagEnd::Link) if open.is_some() && depth > 0 => {
                depth -= 1;
                taken.as_mut().unwrap_or(&mut out).push((ev, range));
            }
            Event::End(TagEnd::Link) if open.is_some() => {
                let parted = open.take().is_some_and(|(_, parted)| parted);
                if let Some(mut figure) = taken.take() {
                    figure.push((ev, range));
                    waiting.push(figure);
                    continue;
                }
                out.push((ev, range.clone()));
                // What comes after a figure in its paragraph is another,
                // with no space before its first word.
                let ends = matches!(events.peek(), Some((Event::End(TagEnd::Paragraph), _)));
                if parted && !ends {
                    out.push((Event::End(TagEnd::Paragraph), range.clone()));
                    out.push((Event::Start(Tag::Paragraph), range));
                    para_at = out.len();
                    if let Some((Event::Text(t), _)) = events.peek_mut() {
                        *t = t.trim_start().to_string().into();
                    }
                }
            }
            Event::Text(_) if open.is_some() => {
                if let Some((n, _)) = &mut open {
                    let text = Event::Text(fill(std::mem::take(n)));
                    taken.as_mut().unwrap_or(&mut out).push((text, range));
                }
            }
            // What else the link of a picture holds: the look of its text.
            Event::Start(_) | Event::End(_) if open.is_some() => {
                taken.as_mut().unwrap_or(&mut out).push((ev, range));
            }
            Event::Start(tag) => {
                let what = match tag {
                    Tag::Paragraph => Open::Paragraph,
                    Tag::Heading { .. } => Open::Heading,
                    Tag::Emphasis | Tag::Strong | Tag::Strikethrough | Tag::Link { .. } => {
                        Open::Inline
                    }
                    _ => Open::Other,
                };
                stack.push(what);
                out.push((ev, range));
                if what == Open::Paragraph {
                    para_at = out.len();
                }
            }
            Event::End(end) => {
                stack.pop();
                let block = matches!(end, TagEnd::Paragraph | TagEnd::Heading(_));
                out.push((ev, range.clone()));
                // The figures taken out of the block that ends here, each a
                // paragraph of its own.
                if block {
                    for figure in waiting.drain(..) {
                        out.push((Event::Start(Tag::Paragraph), range.clone()));
                        out.extend(figure);
                        out.push((Event::End(TagEnd::Paragraph), range.clone()));
                    }
                }
            }
            _ => out.push((ev, range)),
        }
    }
    out
}

/// The two views of a book read: the report (the panel, the contents, the
/// text) and the book to read (the title page, the text without its notes).
fn assemble(
    front: Front,
    limits: Limits,
    width: usize,
    reading: &dyn Fn(Option<&str>) -> crate::reading::Summary,
) -> Book {
    let Front {
        opf,
        found,
        encrypted,
        toc,
        mut w,
        chapters: book_chapters,
        cut,
        picture_cells,
        mut picture_figures,
        screen,
    } = front;
    let identifier = opf
        .meta
        .iter()
        .find(|(l, _)| l == "Identifier")
        .map(|(_, v)| v.clone());
    let summary = reading(identifier.as_deref());

    // What it says of itself, then the contents, then the text.
    let mut head = DocEvents::new(200_000);
    panel(&mut head, &opf, &found, encrypted);
    your_reading(&mut head, &summary);
    if cut {
        head.paragraph("Only the start of the book was read: it is over the limits.");
    }
    head.rule();
    head.heading(2, "Contents");
    if toc.is_empty() {
        head.start_list(false);
        for c in &book_chapters {
            head.start(Tag::Item);
            start_link(&mut head, &c.place);
            head.text(&c.title);
            head.end(TagEnd::Link);
            head.end(TagEnd::Item);
        }
        head.end_list(false);
    } else {
        toc_list(&mut head, &toc, &mut w);
    }
    head.rule();

    let chapter_events = std::mem::take(&mut w.d.events);

    // The book to read: the title page, then the text without the
    // footnotes, which are shown on demand.
    let mut reading_events = title_page(&opf, &found, &book_chapters, cut, &summary).events;
    let mut skip = w.notes_at.iter().peekable();
    for (i, ev) in chapter_events.iter().enumerate() {
        while skip.peek().is_some_and(|r| r.end <= i) {
            skip.next();
        }
        if skip.peek().is_some_and(|r| r.contains(&i)) {
            continue;
        }
        reading_events.push(ev.clone());
    }
    let reading_events = reserve_pictures(reading_events, &picture_cells, &mut picture_figures);
    let (reading_events, notes) = w.resolve_links(reading_events, true);

    let mut events = head.events;
    events.extend(chapter_events);
    let (events, _) = w.resolve_links(events, false);

    let mut report = markdown::from_events_linked(events, limits.time, limits.budget);
    let mut reading = markdown::from_events_linked(reading_events, limits.time, limits.budget);
    if cut {
        report.mark_cut();
        reading.mark_cut();
    }
    // The figures of the book to read, each by the place its line leads to:
    // none may be taller than the screen, less a row above and one below.
    if let Some(screen) = screen
        && picture_figures.iter().any(Option::is_some)
    {
        let sizes = picture_figures
            .iter()
            .enumerate()
            .filter_map(|(n, size)| Some((picture_place(n).into(), (*size)?)))
            .collect();
        reading.set_figures(Some(markdown::Figures {
            cell: screen.cell,
            max_rows: screen.rows.saturating_sub(2).max(4),
            sizes,
        }));
    }
    report.layout(width);
    reading.layout(width);
    let toc = toc
        .iter()
        .map(|e| TocEntry {
            level: e.level,
            title: e.title.clone(),
            place: e
                .target
                .as_ref()
                .and_then(|(p, f)| w.contents_place(p, f.as_deref())),
        })
        .collect();
    let note_places = notes
        .keys()
        .filter_map(|place| {
            let n: usize = place.strip_prefix('n')?.parse().ok()?;
            let (part, frag) = w.keys.get(n)?;
            Some(((part.clone(), frag.clone()?), place.clone()))
        })
        .collect();
    Book {
        report,
        reading,
        chapters: book_chapters,
        toc,
        notes,
        note_places,
        joined: w.joined,
        pictures: std::mem::take(&mut w.pictures),
        picture_cells,
        picture_figures,
        warning: warning(&found),
        at: summary.at,
        title: meta_of(&opf, &["Title"]),
        author: meta_of(&opf, &["Author", "Authors"]),
        identifier,
    }
}

/// Title and author of an EPUB, for seeK's columns: from its package file
/// (OPF) only, with small limits.
pub(crate) fn doc_meta(path: &std::path::Path) -> Option<crate::meta::Doc> {
    let limits = Limits {
        part: 1 << 20,
        total: 4 << 20,
        time: std::time::Duration::from_secs(1),
        budget: 1 << 20,
    };
    let file = std::fs::File::open(path).ok()?;
    let mut pkg = Package::open(std::io::BufReader::new(file), limits).ok()?;
    let container = pkg.text("META-INF/container.xml")?;
    let opf_path = rootfile(&container, pkg.deadline)?;
    let opf_text = pkg.text(&opf_path)?;
    let opf = Opf::read(&opf_text, &opf_path, pkg.deadline);
    Some(crate::meta::Doc {
        title: meta_of(&opf, &["Title"]),
        author: meta_of(&opf, &["Author", "Authors"]),
        pages: None,
    })
}

/// The first of the metadata under one of `labels`.
fn meta_of(opf: &Opf, labels: &[&str]) -> Option<String> {
    labels.iter().find_map(|label| {
        opf.meta
            .iter()
            .find(|(l, _)| l == label)
            .map(|(_, v)| v.clone())
    })
}

/// The reading kept of the book, in the report: its numbers and sessions;
/// and, with the titles kept, every book read.
fn your_reading(d: &mut DocEvents, s: &crate::reading::Summary) {
    if !s.fields.is_empty() {
        d.rule();
        d.heading(2, "Your reading");
        for (label, value) in &s.fields {
            d.field(label, value);
        }
        if !s.sessions.is_empty() {
            let header = ["Day", "Time", "Words"].map(String::from);
            d.table(&header, &s.sessions);
        }
    }
    if !s.books.is_empty() {
        d.rule();
        d.heading(2, "Your books");
        let header = ["Title", "Author", "Time read", "Farthest", "Last read"].map(String::from);
        d.table(&header, &s.books);
    }
}

/// The first page of the book to read: its title, who wrote it, who
/// published it and when; what the report warns about, if anything; and
/// how long the book is.
fn title_page(
    opf: &Opf,
    found: &Findings,
    chapters: &[Chapter],
    cut: bool,
    summary: &crate::reading::Summary,
) -> DocEvents {
    let mut d = DocEvents::new(1_000);
    let meta = |label: &str| {
        opf.meta
            .iter()
            .find(|(l, _)| l == label)
            .map(|(_, v)| v.as_str())
    };
    d.heading(1, meta("Title").unwrap_or("(no title)"));
    if let Some(who) = meta("Author").or(meta("Authors")) {
        d.heading(3, who);
    }
    let year = meta("Date").map(|d| d.chars().take(4).collect::<String>());
    let imprint: Vec<&str> = [meta("Publisher"), year.as_deref()]
        .into_iter()
        .flatten()
        .collect();
    if !imprint.is_empty() {
        d.heading(4, &imprint.join(" · "));
    }
    if let Some(w) = warning(found) {
        d.start(Tag::Paragraph);
        d.styled(&format!("⚠ {w} (I shows the report)"), Look::Strong);
        d.end(TagEnd::Paragraph);
    }
    let words: usize = chapters.iter().map(|c| c.words).sum();
    let n = chapters.len();
    d.heading(
        6,
        &format!(
            "{n} {}, {} words.{}",
            if n == 1 { "chapter" } else { "chapters" },
            group(words),
            if cut {
                " Only the start was read: it is over the limits."
            } else {
                ""
            }
        ),
    );
    if let Some(line) = &summary.line {
        d.heading(6, line);
    }
    d.rule();
    d
}

/// What the report warns about, in a line: `3 scripts, 2 addresses outside`.
fn warning(found: &Findings) -> Option<String> {
    let mut parts = Vec::new();
    if let Some(system) = &found.drm {
        parts.push(format!("DRM ({system})"));
    }
    if found.scripts_found() {
        parts.push("scripts".to_string());
    }
    match found.fetches.len() {
        0 if !found.remote.is_empty() => parts.push("things fetched from outside".into()),
        0 => {}
        1 => parts.push("1 address fetched from outside".into()),
        n => parts.push(format!("{n} addresses fetched from outside")),
    }
    if found.forms + found.frames + found.objects > 0 {
        parts.push("forms or frames".into());
    }
    if !found.outside.is_empty() {
        parts.push("paths outside the book".into());
    }
    (!parts.is_empty()).then(|| format!("This book has {}", parts.join(", ")))
}

/// `1234567` as `1,234,567`.
fn group(n: usize) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// The name of a part without its folder and extension: a chapter's title
/// when nothing gives one.
fn file_stem(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    name.rsplit_once('.')
        .map_or(name, |(stem, _)| stem)
        .to_string()
}

/// Runs of white space as one space, as HTML shows them.
fn collapse(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut space = false;
    for c in s.chars() {
        if c.is_ascii_whitespace() {
            space = true;
        } else {
            if space {
                out.push(' ');
                space = false;
            }
            out.push(c);
        }
    }
    if space {
        out.push(' ');
    }
    out
}

/// `%20` and the like decoded, as an address in a package is written; a `%`
/// that is not followed by two hex digits stays as it is.
fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%'
            && let Some(hex) = b.get(i + 1..i + 3)
            && let Ok(hex) = std::str::from_utf8(hex)
            && let Ok(byte) = u8::from_str_radix(hex, 16)
        {
            out.push(byte);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// An address to something outside the book: a reader that loads it tells
/// whoever is there that the book was opened.
fn external(href: &str) -> bool {
    let h = href.trim_start().to_ascii_lowercase();
    h.starts_with("http:")
        || h.starts_with("https:")
        || h.starts_with("//")
        || h.starts_with("ftp:")
}

/// An address inside the book, from the folder `dir`: the part and the
/// fragment (`chap2.xhtml#s3`), or `None` if it climbs out of the package.
fn inside(dir: &str, href: &str) -> Option<Target> {
    let (path, frag) = match href.split_once('#') {
        Some((p, f)) => (p, Some(percent_decode(f))),
        None => (href, None),
    };
    let path = path.split('?').next().unwrap_or("");
    // `dir` may carry the part's own name after a `\u{1}` (see [`base`]),
    // so that `#id` alone means the part itself.
    let (dir, own) = dir.split_once('\u{1}').unwrap_or((dir, ""));
    let part = if path.is_empty() {
        own.to_string()
    } else {
        resolve(dir, &percent_decode(path))?
    };
    Some((part, frag.filter(|f| !f.is_empty())))
}

fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(d, _)| d)
}

/// The folder of `part` with the part itself, for [`inside`].
fn base(part: &str) -> String {
    format!("{}\u{1}{part}", folder(part))
}

fn push_listed(list: &mut Vec<String>, s: String) {
    if list.len() < MAX_LISTED && !list.contains(&s) {
        list.push(s);
    }
}

/// The package file (OPF) `container.xml` names.
fn rootfile(container: &str, deadline: Instant) -> Option<String> {
    let mut xml = Xml::html(container, deadline);
    let mut first = None;
    while let Ok(Some(ev)) = xml.next() {
        if let Ev::Start(n, a) | Ev::Empty(n, a) = ev
            && n == "rootfile"
            && let Some(path) = attr(&a, "full-path")
        {
            let path = resolve("", &percent_decode(path))?;
            if attr(&a, "media-type") == Some("application/oebps-package+xml") {
                return Some(path);
            }
            first.get_or_insert(path);
        }
    }
    first
}

/// An item of the manifest: its part (`None` if its address leaves the
/// package), its type and its properties.
struct Item {
    href: String,
    path: Option<String>,
    media: String,
    properties: String,
}

/// What the package file says: the metadata, the manifest and the spine.
struct Opf {
    version: String,
    meta: Vec<(String, String)>,
    manifest: HashMap<String, Item>,
    /// The order of the manifest, for listing it.
    order: Vec<String>,
    spine: Vec<String>,
    /// The id of the EPUB 2 contents (`toc.ncx`).
    ncx: Option<String>,
}

impl Opf {
    fn read(text: &str, path: &str, deadline: Instant) -> Opf {
        let dir = folder(path);
        let mut opf = Opf {
            version: String::new(),
            meta: Vec::new(),
            manifest: HashMap::new(),
            order: Vec::new(),
            spine: Vec::new(),
            ncx: None,
        };
        let labels: &[(&str, &str)] = &[
            ("title", "Title"),
            ("creator", "Author"),
            ("publisher", "Publisher"),
            ("language", "Language"),
            ("date", "Date"),
            ("identifier", "Identifier"),
            ("subject", "Subject"),
        ];
        let mut unique = None;
        let mut current: Option<(&str, Option<String>)> = None;
        let mut value = String::new();
        let mut in_metadata = false;
        let mut values: Vec<(&str, String)> = Vec::new();
        let mut modified = None;
        let mut identifiers: Vec<(Option<String>, String)> = Vec::new();
        let mut xml = Xml::html(text, deadline);
        while let Ok(Some(ev)) = xml.next() {
            match ev {
                Ev::Start(n, a) | Ev::Empty(n, a) if n == "package" => {
                    opf.version = attr(&a, "version").unwrap_or("").to_string();
                    unique = attr(&a, "unique-identifier").map(str::to_string);
                }
                Ev::Start(n, _) if n == "metadata" => in_metadata = true,
                Ev::End(n) if n == "metadata" => in_metadata = false,
                Ev::Empty(n, a) | Ev::Start(n, a)
                    if in_metadata && n == "meta" && attr(&a, "name") == Some("generator") =>
                {
                    if let Some(c) = attr(&a, "content") {
                        values.push(("Made with", collapse(c).trim().to_string()));
                    }
                }
                Ev::Start(n, a) if in_metadata && n == "meta" => {
                    current = (attr(&a, "property") == Some("dcterms:modified"))
                        .then_some(("Modified", None));
                    value.clear();
                }
                Ev::Start(n, a) if in_metadata => {
                    current = labels
                        .iter()
                        .find(|(k, _)| *k == n)
                        .map(|(_, l)| (*l, attr(&a, "id").map(str::to_string)));
                    value.clear();
                }
                Ev::Text(t) if current.is_some() && value.len() < MAX_TEXT => value.push_str(&t),
                Ev::End(_) if current.is_some() => {
                    let (label, id) = current.take().unwrap_or(("", None));
                    let v = collapse(&value).trim().to_string();
                    if v.is_empty() {
                        continue;
                    }
                    match label {
                        "Modified" => modified = Some(v),
                        "Identifier" => identifiers.push((id, v)),
                        _ => values.push((label, v)),
                    }
                }
                Ev::Start(n, a) | Ev::Empty(n, a) if n == "item" => {
                    let (Some(id), Some(href)) = (attr(&a, "id"), attr(&a, "href")) else {
                        continue;
                    };
                    if opf.manifest.len() >= MAX_CHAPTERS * 4 || opf.manifest.contains_key(id) {
                        continue;
                    }
                    let path = if external(href) {
                        None
                    } else {
                        let p = href.split('#').next().unwrap_or("");
                        resolve(dir, &percent_decode(p))
                    };
                    opf.order.push(id.to_string());
                    opf.manifest.insert(
                        id.to_string(),
                        Item {
                            href: href.to_string(),
                            path,
                            media: attr(&a, "media-type").unwrap_or("").to_string(),
                            properties: attr(&a, "properties").unwrap_or("").to_string(),
                        },
                    );
                }
                Ev::Start(n, a) | Ev::Empty(n, a) if n == "spine" => {
                    opf.ncx = attr(&a, "toc").map(str::to_string);
                }
                Ev::Start(n, a) | Ev::Empty(n, a) if n == "itemref" => {
                    if let Some(id) = attr(&a, "idref")
                        && opf.spine.len() < MAX_CHAPTERS * 4
                    {
                        opf.spine.push(id.to_string());
                    }
                }
                _ => {}
            }
        }
        // Several authors or subjects on one line each.
        for (label, plural) in [("Author", "Authors"), ("Subject", "Subjects")] {
            let all: Vec<String> = values
                .iter()
                .filter(|(l, _)| *l == label)
                .map(|(_, v)| v.clone())
                .collect();
            if all.len() > 1 {
                values.retain(|(l, _)| *l != label);
                values.push((plural, all.join("; ")));
            }
        }
        let order = [
            "Title",
            "Author",
            "Authors",
            "Publisher",
            "Language",
            "Date",
            "Subject",
            "Subjects",
            "Made with",
        ];
        for label in order {
            if let Some((_, v)) = values.iter().find(|(l, _)| *l == label) {
                opf.meta.push((label.to_string(), v.clone()));
            }
        }
        let id = identifiers
            .iter()
            .find(|(i, _)| i.is_some() && *i == unique)
            .or(identifiers.first())
            .map(|(_, v)| v.clone());
        if let Some(id) = id {
            opf.meta.push(("Identifier".into(), id));
        }
        if let Some(m) = modified {
            opf.meta.push(("Modified".into(), m));
        }
        if !opf.version.is_empty() {
            opf.meta
                .push(("Format".into(), format!("EPUB {}", opf.version)));
        }
        opf
    }

    fn has_property(&self, property: &str) -> impl Iterator<Item = &Item> {
        self.order
            .iter()
            .filter_map(|id| self.manifest.get(id))
            .filter(move |i| i.properties.split_whitespace().any(|p| p == property))
    }
}

/// What a book carries besides its text, and what is wrong with its package.
#[derive(Default)]
struct Findings {
    /// `<script>` elements, by chapter.
    scripts: Vec<(String, usize)>,
    /// `onload=` and the like.
    handlers: usize,
    /// `javascript:` links.
    js_links: usize,
    /// Parts the manifest says are scripted.
    scripted: Vec<String>,
    /// Parts the manifest says load things from outside.
    remote: Vec<String>,
    /// Addresses outside that a reader would fetch: images, styles, fonts,
    /// frames.
    fetches: Vec<String>,
    /// Links to outside, which a reader opens only when clicked.
    links_out: usize,
    forms: usize,
    frames: usize,
    objects: usize,
    images: usize,
    /// The images can be opened (an EPUB); how many of them are on the
    /// internet; and whether there were more than can be opened.
    images_open: bool,
    images_outside: usize,
    images_cut: bool,
    /// Addresses that climb out of the package.
    outside: Vec<String>,
    /// In the manifest but not in the file.
    missing: Vec<String>,
    /// In the file but not in the manifest.
    unlisted: Vec<String>,
    unlisted_count: usize,
    /// Fonts obfuscated, as books may do (not DRM).
    fonts: usize,
    /// The DRM system when chapters are encrypted.
    drm: Option<String>,
    /// Files embedded in a FictionBook (`binary`), only measured: how many,
    /// their bytes, and their types.
    binaries: usize,
    binary_bytes: u64,
    binary_types: Vec<String>,
    /// An encoding the book declares and this viewer does not know.
    encoding: Option<String>,
}

impl Findings {
    fn merge(&mut self, other: &Findings) {
        self.scripts.extend(other.scripts.iter().cloned());
        self.handlers += other.handlers;
        self.js_links += other.js_links;
        for f in &other.fetches {
            push_listed(&mut self.fetches, f.clone());
        }
        for f in &other.outside {
            push_listed(&mut self.outside, f.clone());
        }
        self.links_out += other.links_out;
        self.forms += other.forms;
        self.frames += other.frames;
        self.objects += other.objects;
        self.images += other.images;
        self.images_outside += other.images_outside;
        self.images_cut |= other.images_cut;
    }

    fn scripts_found(&self) -> bool {
        !self.scripts.is_empty()
            || self.handlers > 0
            || self.js_links > 0
            || !self.scripted.is_empty()
    }
}

fn manifest_findings<R: Read + Seek>(
    pkg: &mut Package<R>,
    opf: &Opf,
    opf_path: &str,
    found: &mut Findings,
) {
    let mut listed = HashSet::new();
    for id in &opf.order {
        let item = &opf.manifest[id];
        match &item.path {
            Some(p) => {
                listed.insert(p.clone());
                if !pkg.has(p) {
                    push_listed(&mut found.missing, p.clone());
                }
            }
            None if external(&item.href) => push_listed(&mut found.fetches, item.href.clone()),
            None => push_listed(&mut found.outside, item.href.clone()),
        }
    }
    found.scripted = opf
        .has_property("scripted")
        .map(|i| i.href.clone())
        .take(MAX_LISTED)
        .collect();
    found.remote = opf
        .has_property("remote-resources")
        .map(|i| i.href.clone())
        .take(MAX_LISTED)
        .collect();
    for name in &pkg.names {
        if name.ends_with('/')
            || name == "mimetype"
            || name.starts_with("META-INF/")
            || name == opf_path
            || listed.contains(name)
        {
            continue;
        }
        found.unlisted_count += 1;
        if found.unlisted.len() < 20 {
            found.unlisted.push(name.clone());
        }
    }
}

/// The parts `META-INF/encryption.xml` says are encrypted, other than fonts
/// obfuscated (which books do, and which is not DRM).
fn encryption<R: Read + Seek>(pkg: &mut Package<R>, found: &mut Findings) -> HashSet<String> {
    const FONTS: &[&str] = &[
        "http://www.idpf.org/2008/embedding",
        "http://ns.adobe.com/pdf/enc#RC",
    ];
    let mut out = HashSet::new();
    let Some(text) = pkg.text("META-INF/encryption.xml") else {
        return out;
    };
    let mut xml = Xml::html(&text, pkg.deadline);
    let mut algorithm = String::new();
    while let Ok(Some(ev)) = xml.next() {
        match ev {
            Ev::Start(n, _) if n == "EncryptedData" => algorithm.clear(),
            Ev::Start(n, a) | Ev::Empty(n, a) if n == "EncryptionMethod" => {
                algorithm = attr(&a, "Algorithm").unwrap_or("").to_string();
            }
            Ev::Start(n, a) | Ev::Empty(n, a) if n == "CipherReference" => {
                let Some(uri) = attr(&a, "URI") else { continue };
                if FONTS.contains(&algorithm.as_str()) {
                    found.fonts += 1;
                } else if let Some(p) = resolve("", &percent_decode(uri))
                    && out.len() < MAX_CHAPTERS * 4
                {
                    out.insert(p);
                }
            }
            _ => {}
        }
    }
    if !out.is_empty() {
        let system = if pkg.has("META-INF/rights.xml") {
            "Adobe ADEPT"
        } else if pkg.has("META-INF/license.lcpl") {
            "Readium LCP"
        } else if pkg.has("META-INF/sinf.xml") {
            "Apple FairPlay"
        } else {
            "unknown"
        };
        found.drm = Some(system.to_string());
    }
    out
}

/// Style sheets that load from outside (`url(https://...)`, `@import`).
fn css_findings<R: Read + Seek>(pkg: &mut Package<R>, opf: &Opf, found: &mut Findings) {
    let sheets: Vec<String> = opf
        .order
        .iter()
        .filter_map(|id| opf.manifest.get(id))
        .filter(|i| i.media == "text/css")
        .filter_map(|i| i.path.clone())
        .take(200)
        .collect();
    for path in sheets {
        if pkg.late() {
            break;
        }
        if let Some(text) = pkg.text(&path) {
            for url in css_urls(&text) {
                push_listed(&mut found.fetches, url);
            }
        }
    }
}

/// The addresses outside a style sheet loads.
fn css_urls(css: &str) -> Vec<String> {
    let mut out = Vec::new();
    let lower = css.to_ascii_lowercase();
    for key in ["url(", "@import"] {
        let mut from = 0;
        while let Some(at) = lower[from..].find(key) {
            let start = from + at + key.len();
            let rest = css[start..].trim_start_matches([' ', '\t', '\n', '\r', '"', '\'', '(']);
            let end = rest
                .find(['"', '\'', ')', ';', ' ', '\n'])
                .unwrap_or(rest.len());
            let url = &rest[..end.min(2048)];
            if external(url) && out.len() < MAX_LISTED {
                out.push(url.to_string());
            }
            from = start;
        }
    }
    out
}

/// An entry of the contents: its level (1 at the top), title and where it
/// leads.
struct Entry {
    level: usize,
    title: String,
    target: Option<Target>,
}

/// The contents: the EPUB 3 `nav` if the book has one with entries, else the
/// EPUB 2 `toc.ncx`.
fn contents<R: Read + Seek>(pkg: &mut Package<R>, opf: &Opf) -> Vec<Entry> {
    if let Some(path) = opf.has_property("nav").find_map(|i| i.path.clone())
        && let Some(text) = pkg.text(&path)
    {
        let toc = nav(&text, &path, pkg.deadline);
        if !toc.is_empty() {
            return toc;
        }
    }
    let ncx = opf
        .ncx
        .as_ref()
        .and_then(|id| opf.manifest.get(id))
        .or_else(|| {
            opf.order
                .iter()
                .filter_map(|id| opf.manifest.get(id))
                .find(|i| i.media == "application/x-dtbncx+xml")
        })
        .and_then(|i| i.path.clone());
    match ncx.and_then(|p| pkg.text(&p).map(|t| (p, t))) {
        Some((path, text)) => ncx_entries(&text, &path, pkg.deadline),
        None => Vec::new(),
    }
}

/// The entries of the `nav` of type `toc` of an EPUB 3 book.
fn nav(text: &str, path: &str, deadline: Instant) -> Vec<Entry> {
    let dir = base(path);
    let mut out = Vec::new();
    let mut xml = Xml::html(text, deadline);
    // Inside the toc nav: how deep the nav is open, and the lists in it.
    let mut in_toc = 0usize;
    let mut lists = 0usize;
    // The link being read: the element that opened it, where it leads, its
    // title so far.
    let mut link: Option<(String, Option<Target>, String)> = None;
    while let Ok(Some(ev)) = xml.next() {
        match ev {
            Ev::Start(n, a) if n == "nav" => {
                if in_toc > 0 {
                    in_toc += 1;
                } else if attr(&a, "type").is_some_and(|t| t.split_whitespace().any(|t| t == "toc"))
                {
                    in_toc = 1;
                }
            }
            Ev::End(n) if n == "nav" && in_toc > 0 => {
                in_toc -= 1;
                if in_toc == 0 && !out.is_empty() {
                    break;
                }
            }
            Ev::Start(n, _) if in_toc > 0 && n == "ol" => lists += 1,
            Ev::End(n) if in_toc > 0 && n == "ol" => lists = lists.saturating_sub(1),
            Ev::Start(n, a) if in_toc > 0 && link.is_none() && (n == "a" || n == "span") => {
                let target = attr(&a, "href").and_then(|h| inside(&dir, h));
                link = Some((n, target, String::new()));
            }
            Ev::Text(t) => {
                if let Some((_, _, title)) = &mut link
                    && title.len() < MAX_TEXT
                {
                    title.push_str(&t);
                }
            }
            Ev::End(n) if link.as_ref().is_some_and(|(open, ..)| *open == n) => {
                if let Some((_, target, title)) = link.take()
                    && out.len() < MAX_CHAPTERS
                {
                    out.push(Entry {
                        level: lists.max(1),
                        title: collapse(&title).trim().to_string(),
                        target,
                    });
                }
            }
            _ => {}
        }
    }
    out
}

/// The entries of an EPUB 2 `toc.ncx`.
fn ncx_entries(text: &str, path: &str, deadline: Instant) -> Vec<Entry> {
    let dir = base(path);
    let mut out = Vec::new();
    let mut xml = Xml::html(text, deadline);
    let mut depth = 0usize;
    let mut in_label = false;
    let mut title = String::new();
    // The entry of each open navPoint, until its `content` is read.
    let mut open: Vec<usize> = Vec::new();
    while let Ok(Some(ev)) = xml.next() {
        match ev {
            Ev::Start(n, _) if n == "navPoint" => {
                depth += 1;
                if out.len() < MAX_CHAPTERS {
                    out.push(Entry {
                        level: depth,
                        title: String::new(),
                        target: None,
                    });
                    open.push(out.len() - 1);
                } else {
                    open.push(usize::MAX);
                }
            }
            Ev::End(n) if n == "navPoint" => {
                depth = depth.saturating_sub(1);
                open.pop();
            }
            Ev::Start(n, _) if n == "navLabel" => {
                in_label = true;
                title.clear();
            }
            Ev::End(n) if n == "navLabel" => {
                in_label = false;
                if let Some(e) = open.last().and_then(|&i| out.get_mut(i))
                    && e.title.is_empty()
                {
                    e.title = collapse(&title).trim().to_string();
                }
            }
            Ev::Text(t) if in_label && title.len() < MAX_TEXT => title.push_str(&t),
            Ev::Start(n, a) | Ev::Empty(n, a) if n == "content" => {
                if let Some(e) = open.last().and_then(|&i| out.get_mut(i))
                    && e.target.is_none()
                {
                    e.target = attr(&a, "src").and_then(|s| inside(&dir, s));
                }
            }
            _ => {}
        }
    }
    out
}

/// A link to the place `place` of the document (see
/// [`markdown::from_events_linked`]).
fn start_link(d: &mut DocEvents, place: &str) {
    d.start(Tag::Link {
        link_type: LinkType::Inline,
        dest_url: format!("#{place}").into(),
        title: "".into(),
        id: "".into(),
    });
}

/// The contents as nested lists of links.
fn toc_list(d: &mut DocEvents, toc: &[Entry], w: &mut Writer) {
    let mut depth = 0usize;
    for e in toc {
        let level = e.level.clamp(1, depth + 1).min(8);
        while depth > level {
            d.end(TagEnd::Item);
            d.end_list(false);
            depth -= 1;
        }
        if depth == level {
            d.end(TagEnd::Item);
        }
        while depth < level {
            d.start_list(false);
            depth += 1;
        }
        d.start(Tag::Item);
        let title = if e.title.is_empty() {
            "(no title)"
        } else {
            &e.title
        };
        match &e.target {
            Some((part, frag)) => {
                let key = w.key(part, frag.as_deref());
                start_link(d, &key);
                d.text(title);
                d.end(TagEnd::Link);
            }
            None => d.text(title),
        }
    }
    while depth > 0 {
        d.end(TagEnd::Item);
        d.end_list(false);
        depth -= 1;
    }
}

/// The panel at the top: what the book says of itself and what it carries.
fn panel(d: &mut DocEvents, opf: &Opf, found: &Findings, encrypted: usize) {
    d.heading(1, "Ebook");
    for (label, value) in &opf.meta {
        d.field(label, value);
    }
    let strong = |d: &mut DocEvents, s: &str| {
        d.start(Tag::Paragraph);
        d.styled(s, Look::Strong);
        d.end(TagEnd::Paragraph);
    };
    let list = |d: &mut DocEvents, items: &[String], total: usize| {
        d.start_list(false);
        for s in items.iter().take(100) {
            d.start(Tag::Item);
            d.code(s);
            d.end(TagEnd::Item);
        }
        let shown = items.len().min(100);
        if total > shown {
            d.item(&format!("and {} more", total - shown));
        }
        d.end_list(false);
    };
    let mut quiet = true;
    if let Some(system) = &found.drm {
        quiet = false;
        strong(
            d,
            &format!(
                "Protected by DRM ({system}): {encrypted} parts are encrypted and cannot be read"
            ),
        );
    }
    if found.scripts_found() {
        quiet = false;
        strong(
            d,
            "Contains scripts (not run, but a reader that runs scripts would):",
        );
        d.start_list(false);
        if !found.scripts.is_empty() {
            let total: usize = found.scripts.iter().map(|(_, n)| n).sum();
            let names: Vec<&str> = found
                .scripts
                .iter()
                .take(10)
                .map(|(p, _)| p.as_str())
                .collect();
            let more = if found.scripts.len() > 10 {
                ", ..."
            } else {
                ""
            };
            d.item(&format!(
                "{total} script elements in {} chapters: {}{more}",
                found.scripts.len(),
                names.join(", ")
            ));
        }
        if found.handlers > 0 {
            d.item(&format!(
                "{} event attributes (onload, onclick...)",
                found.handlers
            ));
        }
        if found.js_links > 0 {
            d.item(&format!("{} javascript: links", found.js_links));
        }
        if !found.scripted.is_empty() {
            d.item(&format!(
                "the manifest says {} parts are scripted",
                found.scripted.len()
            ));
        }
        d.end_list(false);
    }
    if !found.fetches.is_empty() || !found.remote.is_empty() {
        quiet = false;
        strong(d, "Fetches from outside when a reader opens it:");
        if found.fetches.is_empty() {
            d.paragraph(&format!(
                "the manifest says {} parts load things from outside",
                found.remote.len()
            ));
        } else {
            list(d, &found.fetches, found.fetches.len());
        }
    }
    if found.links_out > 0 {
        d.field("Links to outside", &found.links_out.to_string());
    }
    let embedded: Vec<String> = [
        (found.forms, "form", "forms"),
        (found.frames, "frame", "frames"),
        (found.objects, "embedded object", "embedded objects"),
    ]
    .iter()
    .filter(|(n, ..)| *n > 0)
    .map(|(n, one, many)| format!("{n} {}", if *n == 1 { one } else { many }))
    .collect();
    if !embedded.is_empty() {
        quiet = false;
        d.field("Forms and frames", &embedded.join(", "));
    }
    if !found.outside.is_empty() {
        quiet = false;
        strong(d, "Points outside the package (not read):");
        list(d, &found.outside, found.outside.len());
    }
    if !found.missing.is_empty() {
        d.field("In the manifest but not in the file", "");
        list(d, &found.missing, found.missing.len());
    }
    if found.unlisted_count > 0 {
        d.field(
            "Parts not in the manifest",
            &found.unlisted_count.to_string(),
        );
        list(d, &found.unlisted, found.unlisted_count);
    }
    if found.fonts > 0 {
        d.field("Obfuscated fonts", &format!("{} (not DRM)", found.fonts));
    }
    if found.images > 0 && found.images_open {
        let mut said = found.images.to_string();
        if found.images_outside > 0 {
            said.push_str(&format!(
                " ({} from outside, not fetched)",
                found.images_outside
            ));
        }
        if found.images_cut {
            said.push_str(&format!("; only the first {MAX_PICTURES} open"));
        }
        d.field("Images", &said);
    } else if found.images > 0 {
        d.field("Images", &format!("{} (not shown)", found.images));
    }
    if found.binaries > 0 {
        d.field(
            "Embedded files",
            &format!(
                "{} ({}), {}",
                found.binaries,
                found.binary_types.join(", "),
                crate::info::human(found.binary_bytes)
            ),
        );
    }
    if let Some(e) = &found.encoding {
        quiet = false;
        strong(
            d,
            &format!("Declares the encoding {e}, which this viewer does not know: read as UTF-8"),
        );
    }
    if quiet {
        d.paragraph("No scripts, nothing fetched from outside.");
    }
}

/// What an open element of a chapter stands for.
#[derive(Debug, Clone, PartialEq)]
enum Frame {
    /// A block with no events of its own (`p`, `div`, `section`): it ends
    /// the paragraph before it and the one in it.
    Block,
    Heading(u8, Option<Box<str>>),
    /// `ul`/`ol`; `true` if numbered.
    List(bool),
    /// `li`; `true` if a list had to be opened for it.
    Item(bool),
    /// `blockquote`; `true` for a footnote (`aside`), which a reader shows
    /// apart.
    Quote(bool),
    /// A look that starts and ends with the text: emphasis, bold, a link.
    Inline(Tag<'static>),
    /// A link outside: its address goes after its text.
    External(String),
    /// Read for nothing but its text (`span`).
    Plain,
    /// Not shown (`head`, `script`, `style`).
    Skip,
    Pre,
    Code,
    Table,
    Row,
    Cell,
    /// A cell as wide as its table, which holds a page and not a datum: what
    /// is in it is read as if there were no table.
    FlowCell,
}

/// An element open in a chapter, and whether its events were written (a
/// list inside a table is not).
struct Open {
    name: String,
    /// Its `class`, to tell paragraphs of the same style apart from others.
    class: Box<str>,
    frame: Frame,
    wrote: bool,
}

/// The paragraph last ended, for the next to go on in it if a conversion
/// cut them (see [`super::joins`]): its last event, its element and class,
/// the end of its text, and how many characters it has.
struct LastPara {
    end: usize,
    origin: String,
    tail: String,
    chars: usize,
}

/// The block being written: a paragraph, a heading, or the text of an item
/// with no paragraph of its own.
#[derive(Clone, Copy, PartialEq)]
enum Block {
    Paragraph,
    Heading(pulldown_cmark::HeadingLevel),
    Bare,
}

/// A table being read: its rows of cells.
#[derive(Default)]
struct TableAcc {
    rows: Vec<Vec<String>>,
}

/// The chapters as events, and what they carry.
struct Writer {
    d: DocEvents,
    open: Vec<Open>,
    /// Elements past [`MAX_FRAMES`], read as text only.
    deeper: usize,
    block: Option<Block>,
    /// The block has no text yet.
    fresh: bool,
    /// A space is owed before the next text of the block.
    space: bool,
    skip: usize,
    pre: Option<String>,
    code: Option<String>,
    tables: Vec<TableAcc>,
    found: Findings,
    // The chapter being read.
    part: String,
    place: Box<str>,
    placed: bool,
    seen_text: bool,
    start: usize,
    scripts: usize,
    /// Links by key, to the place they lead to.
    keys: Vec<Target>,
    key_of: HashMap<(String, Option<String>), usize>,
    /// The places of the headings with an id, by part and id, and of each
    /// chapter, by part.
    places: HashMap<(String, String), Box<str>>,
    chapter_places: HashMap<String, Box<str>>,
    /// The first place of each id, in whatever part it is.
    id_places: HashMap<String, Box<str>>,
    /// The first image of each page of a book of scans (see
    /// [`scanned_page`]), by its number among the images.
    scans: HashMap<u32, usize>,
    next_place: usize,
    /// Words of the chapter being read.
    words: usize,
    /// Where the paragraph being written starts, and the first of its text:
    /// enough to tell a break between scenes (`* * *`).
    para_at: usize,
    para_text: String,
    /// The events of the footnotes (`aside`), which a reader shows apart;
    /// and where those still open start.
    notes_at: Vec<std::ops::Range<usize>>,
    open_notes: Vec<usize>,
    /// The text of the elements with an id, by part and id, for the notes;
    /// those being read, with the open element they end with.
    texts: HashMap<(String, String), String>,
    capturing: Vec<((String, String), usize, String)>,
    captured: usize,
    /// The links that call a note, by key; the text of the links open.
    note_keys: HashSet<usize>,
    link_texts: Vec<String>,
    /// The text of the heading the chapter starts at, while it is read and
    /// after: its title when the contents do not give one.
    in_title: bool,
    title: String,
    /// The address of an image is that of a part of a package (an EPUB);
    /// where the next image is, when what reads the book knows it (a
    /// FictionBook); and where each one met so far is.
    pictures_open: bool,
    /// The line of an image gets no spaces of its own around it: for a book
    /// whose small images go inside the lines.
    pictures_tight: bool,
    /// The addresses of the images inside the `svg` being skipped.
    svg_images: Option<Vec<String>>,
    /// The size of the images of the book, by part, when the screen draws
    /// pictures; and the figures met in the cells of the table being read,
    /// which come out of it: the place of each and its line of text.
    sizes: HashMap<String, (u32, u32)>,
    table_figures: Vec<(String, String)>,
    next_picture: Option<PictureAt>,
    pictures: Vec<PictureAt>,
    /// Join the paragraphs a conversion cut, and how many were; the element
    /// and class of the paragraph being written, the end of its text and its
    /// characters; the one last ended; and whether the text coming goes on
    /// in it.
    join: bool,
    joined: usize,
    para_origin: String,
    para_tail: String,
    para_chars: usize,
    last_para: Option<LastPara>,
    joining: bool,
    /// The paragraph being written may go on in the one before: the last
    /// event of that one, the first of this one, and that one's characters.
    pending: Option<(usize, usize, usize)>,
}

impl Writer {
    fn new() -> Self {
        Writer {
            d: DocEvents::new(MAX_EVENTS),
            open: Vec::new(),
            deeper: 0,
            block: None,
            fresh: false,
            space: false,
            skip: 0,
            pre: None,
            code: None,
            tables: Vec::new(),
            found: Findings::default(),
            part: String::new(),
            place: "".into(),
            placed: false,
            seen_text: false,
            start: 0,
            scripts: 0,
            keys: Vec::new(),
            key_of: HashMap::new(),
            places: HashMap::new(),
            chapter_places: HashMap::new(),
            id_places: HashMap::new(),
            scans: HashMap::new(),
            next_place: 0,
            words: 0,
            para_at: 0,
            para_text: String::new(),
            notes_at: Vec::new(),
            open_notes: Vec::new(),
            texts: HashMap::new(),
            capturing: Vec::new(),
            captured: 0,
            note_keys: HashSet::new(),
            link_texts: Vec::new(),
            in_title: false,
            title: String::new(),
            pictures_open: false,
            pictures_tight: false,
            svg_images: None,
            sizes: HashMap::new(),
            table_figures: Vec::new(),
            next_picture: None,
            pictures: Vec::new(),
            join: false,
            joined: 0,
            para_origin: String::new(),
            para_tail: String::new(),
            para_chars: 0,
            last_para: None,
            joining: false,
            pending: None,
        }
    }

    /// Starts keeping the text of an element with an id (a note, maybe):
    /// until the element ends, or, for an anchor in a paragraph
    /// (`<p><a id="n1">1</a> The note</p>`), the paragraph.
    fn capture(&mut self, name: &str, id: &str) {
        if self.texts.len() + self.capturing.len() >= MAX_TEXTS || self.captured >= MAX_CAPTURED {
            return;
        }
        let block = matches!(
            name,
            "p" | "div" | "aside" | "li" | "dd" | "dt" | "section" | "blockquote" | "td" | "footer"
        );
        let until = if block {
            self.open.len()
        } else {
            self.open
                .iter()
                .rposition(|o| {
                    matches!(
                        o.frame,
                        Frame::Block | Frame::Item(_) | Frame::Quote(_) | Frame::Heading(..)
                    )
                })
                .unwrap_or(self.open.len())
        };
        let key = (self.part.clone(), id.to_string());
        self.capturing.push((key, until, String::new()));
    }

    /// The texts kept of the elements that end with the open one at `depth`.
    fn end_captures(&mut self, depth: usize) {
        let mut i = 0;
        while i < self.capturing.len() {
            if self.capturing[i].1 >= depth {
                let (key, _, text) = self.capturing.remove(i);
                let text = collapse(&text).trim().to_string();
                if !text.is_empty() {
                    self.captured += text.len();
                    self.texts.entry(key).or_insert(text);
                }
            } else {
                i += 1;
            }
        }
    }

    /// The key of a link to `part#frag`, resolved to a place at the end.
    fn key(&mut self, part: &str, frag: Option<&str>) -> String {
        let k = (part.to_string(), frag.map(str::to_string));
        let n = match self.key_of.get(&k) {
            Some(&n) => n,
            None => {
                self.keys.push(k.clone());
                self.key_of.insert(k, self.keys.len() - 1);
                self.keys.len() - 1
            }
        };
        format!("k{n}")
    }

    fn begin_chapter(&mut self, part: &str, place: Box<str>) {
        // A paragraph does not go on in another chapter.
        self.last_para = None;
        self.pending = None;
        self.part = part.to_string();
        self.chapter_places.insert(part.to_string(), place.clone());
        self.place = place;
        self.placed = false;
        self.seen_text = false;
        self.start = self.d.events.len();
        self.scripts = 0;
        self.words = 0;
        self.title.clear();
        self.in_title = false;
    }

    /// A line in place of what could not be shown.
    fn note(&mut self, s: &str) {
        self.close_block();
        self.d.start(Tag::Paragraph);
        self.d.styled(s, Look::Emphasis);
        self.d.end(TagEnd::Paragraph);
        self.seen_text = true;
    }

    /// Closes what the chapter left open, and gives it its heading if it
    /// did not start with one.
    fn end_chapter(&mut self, title: &str) -> usize {
        while !self.open.is_empty() {
            self.pop();
        }
        self.end_captures(0);
        self.link_texts.clear();
        while !self.tables.is_empty() {
            self.end_table();
        }
        self.close_block();
        self.deeper = 0;
        self.skip = 0;
        self.pre = None;
        self.code = None;
        if self.scripts > 0 {
            self.found.scripts.push((self.part.clone(), self.scripts));
        }
        if !self.placed {
            let mut head = DocEvents::new(8);
            head.start(Tag::Heading {
                level: pulldown_cmark::HeadingLevel::H1,
                id: Some(CowStr::from(self.place.to_string())),
                classes: Vec::new(),
                attrs: Vec::new(),
            });
            head.text(title);
            head.end_heading(1);
            let start = self.start.min(self.d.events.len());
            let added = head.events.len();
            let tail = self.d.events.split_off(start);
            self.d.events.extend(head.events);
            self.d.events.extend(tail);
            for r in self.notes_at.iter_mut().filter(|r| r.start >= start) {
                *r = r.start + added..r.end + added;
            }
        }
        self.open_notes.clear();
        self.words
    }

    /// Reads one chapter; `Ok(true)` if the time limit stopped it.
    fn chapter(&mut self, text: &str, deadline: Instant) -> Result<bool, String> {
        let mut xml = Xml::html(text, deadline);
        loop {
            let ev = match xml.next() {
                Ok(Some(ev)) => ev,
                Ok(None) => break,
                Err(why) => {
                    // What was read stays; the rest is said to be lost.
                    while !self.open.is_empty() {
                        self.pop();
                    }
                    return Err(why);
                }
            };
            if self.d.cut {
                break;
            }
            match ev {
                Ev::Start(n, a) => self.open_element(n.to_ascii_lowercase(), &a),
                Ev::Empty(n, a) => self.void_element(&n.to_ascii_lowercase(), &a),
                Ev::End(n) => self.close_element(&n.to_ascii_lowercase()),
                Ev::Text(t) => self.text(&t),
            }
        }
        Ok(xml.late)
    }

    /// An element of XHTML opens: `<p>`.
    fn open_element(&mut self, name: String, a: &[(String, String)]) {
        self.attributes(&name, a);
        if self.open.len() >= MAX_FRAMES {
            self.deeper += 1;
            return;
        }
        self.start_element(name, a);
    }

    /// An element with nothing in it: `<br/>`.
    fn void_element(&mut self, name: &str, a: &[(String, String)]) {
        self.attributes(name, a);
        self.empty_element(name, a);
    }

    /// An element closes, and what was left open in it.
    fn close_element(&mut self, name: &str) {
        if self.deeper > 0 {
            self.deeper -= 1;
            return;
        }
        if let Some(i) = self.open.iter().rposition(|o| o.name == name) {
            while self.open.len() > i {
                self.pop();
            }
        }
    }

    /// What the attributes of any element carry: scripts, things fetched
    /// from outside, links out.
    fn attributes(&mut self, name: &str, a: &[(String, String)]) {
        // The images inside an `svg`, which is skipped: a few are enough to
        // tell one from many.
        if name.eq_ignore_ascii_case("image")
            && let Some(images) = &mut self.svg_images
            && images.len() < 2
        {
            images.push(attr(a, "href").unwrap_or("").to_string());
        }
        for (k, v) in a {
            let key = k.trim_end_matches('\u{1}').to_ascii_lowercase();
            if key.starts_with("on") && key.len() > 2 {
                self.found.handlers += 1;
            }
            let address = matches!(key.as_str(), "src" | "href" | "data" | "poster" | "srcset");
            if !address {
                continue;
            }
            if v.trim_start()
                .to_ascii_lowercase()
                .starts_with("javascript:")
            {
                self.found.js_links += 1;
            } else if external(v) {
                if name == "a" && key == "href" {
                    self.found.links_out += 1;
                } else {
                    push_listed(&mut self.found.fetches, v.trim().to_string());
                }
            } else if key == "href"
                && name == "a"
                && !v.starts_with('#')
                && !v.contains(':')
                && inside(&base(&self.part), v).is_none()
            {
                push_listed(&mut self.found.outside, v.clone());
            }
        }
        match name {
            "form" => self.found.forms += 1,
            "iframe" | "frame" => self.found.frames += 1,
            "object" | "embed" | "applet" => self.found.objects += 1,
            "script" => self.scripts += 1,
            _ => {}
        }
    }

    fn in_table(&self) -> bool {
        !self.tables.is_empty()
    }

    fn start_element(&mut self, name: String, a: &[(String, String)]) {
        if self.skip > 0 {
            self.push_open(name, "".into(), Frame::Skip, false);
            self.skip += 1;
            return;
        }
        if let Some(id) = attr(a, "id") {
            self.capture(&name, id);
        }
        let frame = match name.as_str() {
            "head" | "script" | "style" | "title" | "template" | "svg" | "math" => {
                if name == "svg" {
                    // What it is is said when it ends: the one image it
                    // wraps (a cover, most often), or a drawing.
                    self.found.images += 1;
                    self.svg_images = Some(Vec::new());
                } else if name == "math" {
                    self.inline_text("[formula]");
                }
                self.skip += 1;
                Frame::Skip
            }
            "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => {
                let level = name.as_bytes()[1] - b'0';
                self.close_block();
                let id = attr(a, "id").map(|i| {
                    let place = self.heading_place(i);
                    self.places
                        .insert((self.part.clone(), i.to_string()), place.clone());
                    self.id_places
                        .entry(i.to_string())
                        .or_insert_with(|| place.clone());
                    place
                });
                Frame::Heading(level, id)
            }
            "ul" | "ol" | "dl" => {
                self.close_block();
                let numbered = name == "ol";
                if !self.in_table() {
                    self.d.start_list(numbered);
                }
                Frame::List(numbered)
            }
            "li" | "dt" | "dd" => {
                self.close_block();
                let listed = self.open.iter().rev().find_map(|o| match o.frame {
                    Frame::List(_) => Some(true),
                    Frame::Item(_) | Frame::Quote(_) | Frame::Table => Some(false),
                    _ => None,
                });
                let implicit = listed != Some(true);
                if !self.in_table() {
                    if implicit {
                        self.d.start_list(false);
                    }
                    self.d.start(Tag::Item);
                }
                Frame::Item(implicit)
            }
            "blockquote" => self.quote(false),
            "aside"
                if attr(a, "type").is_some_and(|t| {
                    t.split_whitespace()
                        .any(|t| matches!(t, "footnote" | "endnote" | "note" | "rearnote"))
                }) =>
            {
                self.quote(true)
            }
            "pre" => {
                self.close_block();
                if !self.in_table() && self.pre.is_none() {
                    self.pre = Some(String::new());
                    Frame::Pre
                } else {
                    Frame::Plain
                }
            }
            "code" | "kbd" | "samp" | "tt" if self.pre.is_none() && self.code.is_none() => {
                self.code = Some(String::new());
                Frame::Code
            }
            "table" => {
                if !self.in_table() {
                    self.close_block();
                }
                self.tables.push(TableAcc::default());
                Frame::Table
            }
            "tr" => {
                if let Some(t) = self.tables.last_mut()
                    && t.rows.len() < 10_000
                {
                    t.rows.push(Vec::new());
                }
                Frame::Row
            }
            "td" | "th" => {
                // A table that lays a page out: a cell alone in its row, as
                // wide as the whole table, holds the text itself (and the
                // other rows, what goes around it). The rows before it are a
                // table of their own; what is in it is read as text; those
                // after it, another table.
                let spans = attr(a, "colspan")
                    .and_then(|c| c.trim().parse::<usize>().ok())
                    .unwrap_or(1);
                let whole = spans >= 2
                    && matches!(self.tables.as_slice(), [table]
                        if table.rows.last().is_some_and(Vec::is_empty)
                            && spans >= table.rows.iter().map(Vec::len).max().unwrap_or(0));
                if whole {
                    self.end_table();
                    Frame::FlowCell
                } else {
                    if let Some(row) = self.tables.last_mut().and_then(|t| t.rows.last_mut())
                        && row.len() < 256
                    {
                        row.push(String::new());
                    }
                    Frame::Cell
                }
            }
            "em" | "i" | "cite" | "dfn" | "var" => Frame::Inline(Tag::Emphasis),
            "strong" | "b" => Frame::Inline(Tag::Strong),
            "s" | "strike" | "del" => Frame::Inline(Tag::Strikethrough),
            "a" => match attr(a, "href") {
                Some(h) if external(h) => Frame::External(h.trim().to_string()),
                Some(h) if !h.contains(':') || h.starts_with('#') => {
                    match inside(&base(&self.part), h) {
                        Some((part, frag)) => {
                            let key = self.key(&part, frag.as_deref());
                            let call = attr(a, "type")
                                .is_some_and(|t| t.split_whitespace().any(|t| t == "noteref"))
                                || self.open.iter().any(|o| o.name == "sup")
                                || attr(a, "class").is_some_and(|c| {
                                    let c = c.to_ascii_lowercase();
                                    c.contains("noteref") || c.contains("footnote")
                                });
                            if call && let Some(n) = key_number(&key) {
                                self.note_keys.insert(n);
                            }
                            self.link_texts.push(String::new());
                            Frame::Inline(Tag::Link {
                                link_type: LinkType::Inline,
                                dest_url: format!("#{key}").into(),
                                title: "".into(),
                                id: "".into(),
                            })
                        }
                        None => Frame::Plain,
                    }
                }
                _ => Frame::Plain,
            },
            "p" | "div" | "section" | "article" | "header" | "footer" | "main" | "aside"
            | "figure" | "figcaption" | "center" | "address" | "hgroup" | "details" | "summary"
            | "nav" | "body" | "html" | "caption" => {
                self.close_block();
                Frame::Block
            }
            "video" | "audio" => {
                self.inline_text(&format!("[{name}]"));
                self.skip += 1;
                Frame::Skip
            }
            _ => Frame::Plain,
        };
        // A look opened inside a block written now starts now.
        let wrote = match &frame {
            Frame::Inline(tag) if self.block.is_some() && !self.in_table() => {
                self.d.start(tag.clone());
                true
            }
            Frame::Inline(_) => false,
            Frame::List(_) | Frame::Item(_) | Frame::Quote(_) => !self.in_table(),
            _ => true,
        };
        let class = attr(a, "class").unwrap_or("").trim().into();
        self.push_open(name, class, frame, wrote);
    }

    fn quote(&mut self, note: bool) -> Frame {
        self.close_block();
        if !self.in_table() {
            if note {
                self.open_notes.push(self.d.events.len());
            }
            self.d.start(Tag::BlockQuote(None));
        }
        Frame::Quote(note && !self.in_table())
    }

    fn push_open(&mut self, name: String, class: Box<str>, frame: Frame, wrote: bool) {
        self.open.push(Open {
            name,
            class,
            frame,
            wrote,
        });
    }

    /// A place here, in the middle of the text, for a link that leads to no
    /// heading: the line being written, or the next one.
    fn mark(&mut self) -> Box<str> {
        self.next_place += 1;
        let place: Box<str> = format!("m{}", self.next_place).into();
        self.d.place(&place);
        place
    }

    /// The place of a heading with an id: the chapter's, if it comes first.
    fn heading_place(&mut self, _id: &str) -> Box<str> {
        if !self.placed && !self.seen_text {
            return self.place.clone();
        }
        self.next_place += 1;
        format!("h{}", self.next_place).into()
    }

    fn empty_element(&mut self, name: &str, a: &[(String, String)]) {
        if self.skip > 0 {
            return;
        }
        match name {
            "br" => {
                if let Some(pre) = &mut self.pre {
                    pre.push('\n');
                } else if self.in_table() {
                    self.cell_text(" ");
                } else if self.block.is_some() {
                    self.d.push(Event::HardBreak);
                    self.space = false;
                    self.fresh = true;
                }
            }
            "hr" => {
                self.close_block();
                if !self.in_table() {
                    self.d.rule();
                }
            }
            "img" | "image" => {
                self.found.images += 1;
                let address = attr(a, "src").or_else(|| attr(a, "href")).unwrap_or("");
                let src = address.chars().take(200).collect::<String>();
                let text = format!("[image: {src}]");
                // A figure in a cell of a table (a drawing beside its
                // caption) cannot be drawn there: it comes out, to stand
                // before the table.
                if self.pictures_open
                    && self.in_table()
                    && self.skip == 0
                    && self.pictures.len() < MAX_PICTURES
                    && let PictureAt::Part(part) = self.picture_at(address)
                    && self.sizes.get(&part).is_some_and(|s| s.1 > INLINE_HEIGHT)
                {
                    self.push_picture(PictureAt::Part(part));
                    let place = picture_place(self.pictures.len() - 1);
                    self.table_figures.push((place, text));
                    return;
                }
                let place = match self.next_picture.take() {
                    Some(at) => self.keep_picture(at),
                    None if self.pictures_open => {
                        let at = self.picture_at(address);
                        self.keep_picture(at)
                    }
                    None => None,
                };
                self.inline(&format!("[image: {src}]"), place.as_deref());
            }
            "p" | "div" => self.close_block(),
            _ => {}
        }
    }

    /// Closes the open element at the top.
    fn pop(&mut self) {
        let Some(o) = self.open.pop() else { return };
        self.end_captures(self.open.len());
        match o.frame {
            Frame::Skip => {
                self.skip = self.skip.saturating_sub(1);
                if o.name == "svg"
                    && self.skip == 0
                    && let Some(images) = self.svg_images.take()
                {
                    // An `svg` that only wraps one image of the book is
                    // that image; any other is a drawing, not shown.
                    match images.as_slice() {
                        [address] => {
                            let src = address.chars().take(200).collect::<String>();
                            let place = if self.pictures_open {
                                let at = self.picture_at(address);
                                self.keep_picture(at)
                            } else {
                                None
                            };
                            self.inline(&format!("[image: {src}]"), place.as_deref());
                        }
                        _ => self.inline_text("[image]"),
                    }
                }
            }
            Frame::Block => self.close_block(),
            Frame::Heading(..) => self.close_block(),
            Frame::List(numbered) => {
                self.close_block();
                if o.wrote {
                    self.d.end_list(numbered);
                }
            }
            Frame::Item(implicit) => {
                self.close_block();
                if o.wrote {
                    self.d.end(TagEnd::Item);
                    if implicit {
                        self.d.end_list(false);
                    }
                }
            }
            Frame::Quote(note) => {
                self.close_block();
                if o.wrote {
                    self.d.end(TagEnd::BlockQuote(None));
                }
                if note && let Some(at) = self.open_notes.pop() {
                    self.notes_at.push(at..self.d.events.len());
                }
            }
            Frame::Inline(tag) => {
                if o.wrote && self.block.is_some() && !self.in_table() {
                    self.d.end(tag.to_end());
                }
                if let Tag::Link { dest_url, .. } = &tag {
                    let text = self.link_texts.pop().unwrap_or_default();
                    if looks_like_a_call(&text)
                        && let Some(n) = key_number(dest_url)
                    {
                        self.note_keys.insert(n);
                    }
                }
            }
            Frame::External(url) => {
                if self.in_table() {
                    self.cell_text(&format!(" ({url})"));
                } else if self.block.is_some() {
                    self.flush_space();
                    self.d.text(" ");
                    self.d.code(&url);
                }
            }
            Frame::Plain | Frame::Row | Frame::Cell => {
                if matches!(o.frame, Frame::Cell) {
                    self.cell_text(" ");
                }
            }
            Frame::FlowCell => {
                // The rows after it are a table again, until theirs ends.
                self.close_block();
                self.tables.push(TableAcc::default());
            }
            Frame::Pre => {
                if let Some(text) = self.pre.take() {
                    let text = text.trim_matches('\n');
                    if !text.trim().is_empty() {
                        self.close_block();
                        self.d.code_block("", text);
                        self.seen_text = true;
                    }
                }
            }
            Frame::Code => {
                if let Some(text) = self.code.take() {
                    let text = collapse(&text);
                    let text = text.trim();
                    if !text.is_empty() {
                        if self.in_table() {
                            self.cell_text(text);
                        } else {
                            self.ensure_block();
                            self.flush_space();
                            self.d.code(text);
                            self.fresh = false;
                            self.seen_text = true;
                        }
                    }
                }
            }
            Frame::Table => self.end_table(),
        }
    }

    fn end_table(&mut self) {
        let Some(t) = self.tables.pop() else { return };
        if let Some(outer) = self.tables.last_mut() {
            // A table in a table: its text goes into the cell, flat.
            let text: Vec<String> = t.rows.iter().map(|r| r.join(" | ")).collect();
            if let Some(cell) = outer.rows.last_mut().and_then(|r| r.last_mut())
                && cell.len() < MAX_TEXT
            {
                cell.push_str(&text.join(" / "));
            }
            return;
        }
        let mut rows: Vec<Vec<String>> = t
            .rows
            .into_iter()
            .map(|r| {
                r.into_iter()
                    .map(|c| collapse(&c).trim().to_string())
                    .collect()
            })
            .filter(|r: &Vec<String>| !r.is_empty())
            .collect();
        // The figures that were in its cells, each a paragraph before it.
        let figures = std::mem::take(&mut self.table_figures);
        for (place, text) in &figures {
            self.d.start(Tag::Paragraph);
            self.d.start(Tag::Link {
                link_type: LinkType::Inline,
                dest_url: format!("#{place}").into(),
                title: "".into(),
                id: "".into(),
            });
            self.d.styled(text, Look::Emphasis);
            self.d.end(TagEnd::Link);
            self.d.end(TagEnd::Paragraph);
            self.seen_text = true;
        }
        if !figures.is_empty() {
            // The columns they left empty go, and a table left with no text
            // at all is none.
            let width = rows.iter().map(Vec::len).max().unwrap_or(0);
            let empty: Vec<bool> = (0..width)
                .map(|c| rows.iter().all(|r| r.get(c).is_none_or(String::is_empty)))
                .collect();
            for row in &mut rows {
                let mut c = 0;
                row.retain(|_| {
                    c += 1;
                    !empty[c - 1]
                });
            }
            rows.retain(|r| !r.is_empty());
        }
        if rows.is_empty() {
            return;
        }
        let header = rows.remove(0);
        self.d.table(&header, &rows);
        self.seen_text = true;
    }

    fn cell_text(&mut self, s: &str) {
        if let Some(cell) = self
            .tables
            .last_mut()
            .and_then(|t| t.rows.last_mut())
            .and_then(|r| r.last_mut())
            && cell.len() < MAX_TEXT
        {
            cell.push_str(s);
        }
    }

    /// Keeps where an image is, and gives the place its line leads to.
    /// `None` where a line is only text (a table, code, what is skipped), and
    /// past the most images kept.
    fn keep_picture(&mut self, at: PictureAt) -> Option<String> {
        if self.skip > 0 || self.in_table() || self.code.is_some() {
            return None;
        }
        if self.pictures.len() >= MAX_PICTURES {
            self.found.images_cut = true;
            return None;
        }
        if at == PictureAt::Outside {
            self.found.images_outside += 1;
        }
        self.push_picture(at);
        Some(picture_place(self.pictures.len() - 1))
    }

    /// One more image of the book; the first of a page of scans is kept as
    /// that page's.
    fn push_picture(&mut self, at: PictureAt) {
        if let PictureAt::Part(part) = &at
            && let Some(page) = scanned_page(part)
        {
            self.scans.entry(page).or_insert(self.pictures.len());
        }
        self.pictures.push(at);
    }

    /// Where the image at `address` of a chapter of an EPUB is.
    fn picture_at(&self, address: &str) -> PictureAt {
        let address = address.trim();
        if external(address) {
            PictureAt::Outside
        } else if address
            .get(..5)
            .is_some_and(|s| s.eq_ignore_ascii_case("data:"))
        {
            PictureAt::Inline
        } else if address.is_empty() || address.starts_with('#') || address.contains(':') {
            PictureAt::Nowhere
        } else {
            match inside(&base(&self.part), address) {
                Some((part, _)) if !part.is_empty() => PictureAt::Part(part),
                _ => PictureAt::Nowhere,
            }
        }
    }

    /// Text that is not from the book (`[image: ...]`), where the text is.
    fn inline_text(&mut self, s: &str) {
        self.inline(s, None);
    }

    /// As [`inline_text`](Self::inline_text); with a `place`, the text is a
    /// link to it.
    fn inline(&mut self, s: &str, place: Option<&str>) {
        if self.skip > 0 {
            return;
        }
        if self.in_table() {
            self.cell_text(s);
            return;
        }
        if let Some(code) = &mut self.code {
            code.push_str(s);
            return;
        }
        self.ensure_block();
        let tight = self.pictures_tight && place.is_some();
        if !self.fresh && !tight {
            self.space = true;
        }
        self.flush_space();
        if let Some(place) = place {
            self.d.start(Tag::Link {
                link_type: LinkType::Inline,
                dest_url: format!("#{place}").into(),
                title: "".into(),
                id: "".into(),
            });
        }
        self.d.styled(s, Look::Emphasis);
        if place.is_some() {
            self.d.end(TagEnd::Link);
        }
        self.space = !tight;
        self.fresh = false;
        self.seen_text = true;
    }

    fn text(&mut self, t: &str) {
        if self.skip > 0 {
            return;
        }
        if let Some(pre) = &mut self.pre {
            if pre.len() < MAX_TEXT * 16 {
                pre.push_str(t);
            }
            return;
        }
        if let Some(code) = &mut self.code {
            if code.len() < MAX_TEXT {
                code.push_str(t);
            }
            return;
        }
        self.words += t.split_whitespace().count();
        for (_, _, kept) in &mut self.capturing {
            if kept.len() < MAX_NOTE {
                kept.push_str(t);
            }
        }
        if let Some(link) = self.link_texts.last_mut()
            && link.len() < 16
        {
            link.push_str(t);
        }
        if self.in_table() {
            self.cell_text(t);
            return;
        }
        let text = collapse(t);
        if text.trim().is_empty() {
            if self.block.is_some() && !self.fresh {
                self.space = true;
            }
            return;
        }
        self.joining = self.join
            && self.block.is_none()
            && self
                .last_para
                .as_ref()
                .is_some_and(|lp| super::joins::goes_on(&lp.tail, &text));
        self.ensure_block();
        self.joining = false;
        let mut body = text.as_str();
        if let Some(rest) = body.strip_prefix(' ') {
            if !self.fresh {
                self.space = true;
            }
            body = rest;
        }
        let trailing = body.ends_with(' ');
        let body = body.trim_end_matches(' ');
        let spaced = self.space && !self.fresh;
        self.flush_space();
        self.d.text(body);
        if self.in_title && self.title.len() < 200 {
            if !self.title.is_empty() && spaced {
                self.title.push(' ');
            }
            self.title.push_str(body);
        }
        if self.para_text.len() < 16 {
            self.para_text.push_str(body);
        }
        if spaced {
            self.para_tail.push(' ');
            self.para_chars += 1;
        }
        self.para_tail.push_str(body);
        self.para_chars += body.chars().count();
        let over = self.para_tail.chars().count().saturating_sub(16);
        if over > 0 {
            let at = self
                .para_tail
                .char_indices()
                .nth(over)
                .map_or(0, |(i, _)| i);
            self.para_tail.drain(..at);
        }
        self.space = trailing;
        self.fresh = false;
        self.seen_text = true;
    }

    fn flush_space(&mut self) {
        if self.space && !self.fresh {
            self.d.text(" ");
        }
        self.space = false;
    }

    /// Opens the block the text goes in, if none is open: a heading inside
    /// a heading, the bare text of an item, else a paragraph; with the looks
    /// open around it.
    fn ensure_block(&mut self) {
        if self.block.is_some() {
            return;
        }
        let mut kind = Block::Paragraph;
        let mut id = None;
        for o in self.open.iter().rev() {
            match &o.frame {
                Frame::Heading(level, i) => {
                    kind = Block::Heading(heading_level(*level));
                    id = i.clone();
                    break;
                }
                Frame::Item(_) => {
                    kind = Block::Bare;
                    break;
                }
                Frame::Block | Frame::Quote(_) | Frame::List(_) => break,
                _ => {}
            }
        }
        if let Block::Heading(_) = kind
            && !self.placed
            && !self.seen_text
        {
            if id.is_none() {
                id = Some(self.place.clone());
            }
            if id.as_ref() == Some(&self.place) {
                self.placed = true;
                self.in_title = true;
            }
        }
        if kind == Block::Paragraph {
            let origin = self
                .open
                .iter()
                .rev()
                .find(|o| matches!(o.frame, Frame::Block))
                .map(|o| format!("{}.{}", o.name, o.class))
                .unwrap_or_default();
            // The text coming may go on in the paragraph just ended, of the
            // same element and class: whether it does is known when this one
            // ends, by how long the two are.
            let goes_on = std::mem::take(&mut self.joining)
                && self
                    .last_para
                    .as_ref()
                    .is_some_and(|lp| lp.origin == origin && lp.end + 1 == self.d.events.len())
                && matches!(
                    self.d.events.last(),
                    Some((Event::End(TagEnd::Paragraph), _))
                );
            self.pending = match (&self.last_para, goes_on) {
                (Some(lp), true) => Some((lp.end, self.d.events.len(), lp.chars)),
                _ => None,
            };
            self.para_origin = origin;
            self.para_tail.clear();
            self.para_chars = 0;
            self.para_at = self.d.events.len();
            self.para_text.clear();
        }
        match kind {
            Block::Paragraph => self.d.start(Tag::Paragraph),
            Block::Heading(level) => self.d.start(Tag::Heading {
                level,
                id: id.map(|i| CowStr::from(i.to_string())),
                classes: Vec::new(),
                attrs: Vec::new(),
            }),
            Block::Bare => {}
        }
        self.block = Some(kind);
        self.fresh = true;
        self.space = false;
        let looks: Vec<Tag<'static>> = self
            .open
            .iter_mut()
            .filter_map(|o| match &o.frame {
                Frame::Inline(tag) => {
                    o.wrote = true;
                    Some(tag.clone())
                }
                _ => None,
            })
            .collect();
        for tag in looks {
            self.d.start(tag);
        }
    }

    /// Ends the block being written, and the looks open in it.
    fn close_block(&mut self) {
        let Some(kind) = self.block.take() else {
            return;
        };
        let looks: Vec<TagEnd> = self
            .open
            .iter()
            .filter_map(|o| match &o.frame {
                Frame::Inline(tag) if o.wrote => Some(tag.to_end()),
                _ => None,
            })
            .collect();
        for end in looks.into_iter().rev() {
            self.d.end(end);
        }
        match kind {
            Block::Paragraph => {
                self.d.end(TagEnd::Paragraph);
                // A paragraph of `* * *` alone is a break between scenes.
                let pending = self.pending.take();
                if is_scene(&self.para_text) && self.para_at <= self.d.events.len() {
                    self.d.events.truncate(self.para_at);
                    self.d.rule();
                    self.last_para = None;
                } else if matches!(
                    self.d.events.last(),
                    Some((Event::End(TagEnd::Paragraph), _))
                ) {
                    let mut chars = self.para_chars;
                    // It went on in the one before, and the two are long
                    // enough to be one: the end of that one and the start of
                    // this one become the space between them.
                    if let Some((end, start, first)) = pending
                        && first + self.para_chars >= super::joins::MIN_CHARS
                        && matches!(
                            self.d.events.get(end),
                            Some((Event::End(TagEnd::Paragraph), _))
                        )
                        && matches!(
                            self.d.events.get(start),
                            Some((Event::Start(Tag::Paragraph), _))
                        )
                    {
                        self.d.events[end].0 = Event::Text(" ".into());
                        self.d.events[start].0 = Event::Text("".into());
                        self.joined += 1;
                        chars = first + 1 + self.para_chars;
                    }
                    self.last_para = Some(LastPara {
                        end: self.d.events.len() - 1,
                        origin: self.para_origin.clone(),
                        tail: self.para_tail.clone(),
                        chars,
                    });
                }
                self.para_text.clear();
            }
            Block::Heading(level) => {
                self.d.end(TagEnd::Heading(level));
                self.in_title = false;
            }
            Block::Bare => {}
        }
        self.space = false;
        self.fresh = false;
    }

    /// The place a link to `part#frag` leads to: the heading with that id,
    /// else the start of its chapter; `None` for a part that is not one.
    fn place_for(&self, part: &str, frag: Option<&str>) -> Option<Box<str>> {
        frag.and_then(|f| self.places.get(&(part.to_string(), f.to_string())))
            .or_else(|| self.chapter_places.get(part))
            .cloned()
    }

    /// The place an entry of the contents to `part#frag` leads to. The
    /// contents of a book often outlive its anchors (a file split after
    /// they were written, a conversion that dropped them), so an id that is
    /// not in `part` is looked for in the other parts, and a page number of
    /// a book of scans leads to the first image of that page; only then the
    /// start of `part`, where every such entry would meet.
    fn contents_place(&self, part: &str, frag: Option<&str>) -> Option<Box<str>> {
        let Some(f) = frag else {
            return self.chapter_places.get(part).cloned();
        };
        self.places
            .get(&(part.to_string(), f.to_string()))
            .or_else(|| self.id_places.get(f))
            .cloned()
            .or_else(|| {
                let image = self.scans.get(&f.parse::<u32>().ok()?)?;
                Some(picture_place(*image).into())
            })
            .or_else(|| self.chapter_places.get(part).cloned())
    }

    /// The links of `events` led to their places (see [`place_for`]); one to
    /// a part that is not a chapter becomes its text. For the book to read
    /// (`reading`), a link that calls a note whose text is known leads to
    /// the note instead (`#n12`), its text set as a superscript; the texts of
    /// those notes come back by that place.
    ///
    /// [`place_for`]: Self::place_for
    fn resolve_links(&self, events: Events, reading: bool) -> (Events, HashMap<Box<str>, String>) {
        let mut notes = HashMap::new();
        let mut out = Vec::with_capacity(events.len());
        // For each link open: whether it was kept, and whether it calls a note.
        let mut open: Vec<(bool, bool)> = Vec::new();
        for (ev, range) in events {
            match ev {
                Event::Start(Tag::Link {
                    link_type,
                    dest_url,
                    title,
                    id,
                }) => {
                    let to = dest_url.strip_prefix('#').unwrap_or("");
                    let (place, note) = match key_number(to) {
                        Some(n) => {
                            let (part, frag) = self.keys.get(n).cloned().unwrap_or_default();
                            let text = frag
                                .as_ref()
                                .filter(|_| reading && self.note_keys.contains(&n))
                                .and_then(|f| self.texts.get(&(part.clone(), f.clone())));
                            match text {
                                Some(text) => {
                                    let place: Box<str> = format!("n{n}").into();
                                    notes.insert(place.clone(), text.clone());
                                    (Some(place), true)
                                }
                                None => (self.place_for(&part, frag.as_deref()), false),
                            }
                        }
                        None => (Some(to.into()), false),
                    };
                    match place {
                        Some(p) => {
                            open.push((true, note));
                            out.push((
                                Event::Start(Tag::Link {
                                    link_type,
                                    dest_url: format!("#{p}").into(),
                                    title,
                                    id,
                                }),
                                range,
                            ));
                        }
                        None => open.push((false, false)),
                    }
                }
                Event::End(TagEnd::Link) => {
                    if open.pop().is_none_or(|(kept, _)| kept) {
                        out.push((Event::End(TagEnd::Link), range));
                    }
                }
                Event::Text(t) if open.last().is_some_and(|&(_, note)| note) => {
                    out.push((Event::Text(superscript(&t).into()), range));
                }
                ev => out.push((ev, range)),
            }
        }
        (out, notes)
    }
}

/// The number of a link key (`k12`, `#k12`).
fn key_number(key: &str) -> Option<usize> {
    key.trim_start_matches('#').strip_prefix('k')?.parse().ok()
}

/// The text of a link that calls a note: `1`, `[12]`, `*`, `†`, `a`.
fn looks_like_a_call(text: &str) -> bool {
    let t = text
        .trim()
        .trim_start_matches(['[', '('])
        .trim_end_matches([']', ')']);
    let n = t.chars().count();
    (1..=3).contains(&n)
        && (t.chars().all(|c| c.is_ascii_digit())
            || t.chars().all(|c| matches!(c, '*' | '†' | '‡' | '§'))
            || (n == 1 && t.chars().all(|c| c.is_ascii_lowercase())))
}

/// A paragraph that is only a break between scenes: `* * *`, `***`, `#`,
/// `⁂`, `~`.
fn is_scene(text: &str) -> bool {
    let t = text.trim();
    !t.is_empty()
        && t.chars().count() <= 15
        && t.chars().all(|c| {
            c.is_whitespace()
                || matches!(
                    c,
                    '*' | '#' | '~' | '⁂' | '•' | '·' | '◇' | '◆' | '❖' | '✻' | '✱' | '❦'
                )
        })
}

/// A note's call as it is set in a book: `1` as `¹`, `[12]` as `¹²`.
fn superscript(text: &str) -> String {
    const DIGITS: [char; 10] = ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'];
    let t = text
        .trim()
        .trim_start_matches(['[', '('])
        .trim_end_matches([']', ')']);
    if t.chars().all(|c| c.is_ascii_digit()) {
        t.chars()
            .map(|c| DIGITS[(c as u8 - b'0') as usize])
            .collect()
    } else {
        t.to_string()
    }
}

fn heading_level(level: u8) -> pulldown_cmark::HeadingLevel {
    use pulldown_cmark::HeadingLevel::*;
    match level {
        0 | 1 => H1,
        2 => H2,
        3 => H3,
        4 => H4,
        5 => H5,
        _ => H6,
    }
}

#[cfg(test)]
pub mod test_books {
    //! Small EPUBs for the tests, made here: nothing is downloaded.
    pub use crate::viewer::office::test_docs::zip;

    pub const CONTAINER: &str = r#"<?xml version="1.0"?>
<container version="1.0" xmlns="urn:oasis:names:tc:opendocument:xmlns:container">
  <rootfiles><rootfile full-path="OEBPS/content.opf" media-type="application/oebps-package+xml"/></rootfiles>
</container>"#;

    pub const XHTML11: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<!DOCTYPE html PUBLIC "-//W3C//DTD XHTML 1.1//EN" "http://www.w3.org/TR/xhtml11/DTD/xhtml11.dtd">"#;

    /// A package file with `manifest` and `spine` (the inside of each).
    pub fn opf(version: &str, manifest: &str, spine: &str) -> String {
        format!(
            r#"<?xml version="1.0"?>
<package xmlns="http://www.idpf.org/2007/opf" version="{version}" unique-identifier="uid">
  <metadata xmlns:dc="http://purl.org/dc/elements/1.1/">
    <dc:title>The Test Book</dc:title>
    <dc:creator>Ann Author</dc:creator>
    <dc:creator>Bo Writer</dc:creator>
    <dc:language>en</dc:language>
    <dc:identifier id="uid">urn:uuid:1234</dc:identifier>
    <meta name="generator" content="Tool 1.0"/>
  </metadata>
  <manifest>{manifest}</manifest>
  <spine toc="ncx">{spine}</spine>
</package>"#
        )
    }

    pub fn page(body: &str) -> String {
        format!(
            r#"<?xml version="1.0" encoding="utf-8"?>
<!DOCTYPE html>
<html xmlns="http://www.w3.org/1999/xhtml" xmlns:epub="http://www.idpf.org/2007/ops">
<head><title>t</title><style>p {{ margin: 0 }}</style></head>
<body>{body}</body></html>"#
        )
    }

    /// As [`zip`], with parts that are not text.
    pub fn zip_bytes(parts: &[(&str, &[u8])]) -> Vec<u8> {
        use std::io::Write;
        let mut out = std::io::Cursor::new(Vec::new());
        {
            let mut w = zip::ZipWriter::new(&mut out);
            let opts: zip::write::SimpleFileOptions = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            for (name, bytes) in parts {
                w.start_file(*name, opts).unwrap();
                w.write_all(bytes).unwrap();
            }
            w.finish().unwrap();
        }
        out.into_inner()
    }

    /// A book of one chapter, `OEBPS/Text/one.xhtml`, with `body` under its
    /// heading, and the parts `files` besides (their names from the root of
    /// the package).
    pub fn picture_book(body: &str, files: &[(&str, &[u8])]) -> Vec<u8> {
        // The chapter, and the images among the files, as a book lists them
        // (one with a name that would break the XML is left unlisted).
        let mut manifest =
            r#"<item id="c1" href="Text/one.xhtml" media-type="application/xhtml+xml"/>"#
                .to_string();
        for (n, (name, _)) in files.iter().enumerate() {
            let media = match name.rsplit('.').next() {
                Some("png") => "image/png",
                Some("jpg") => "image/jpeg",
                Some("gif") => "image/gif",
                _ => continue,
            };
            let plain = name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "/._-".contains(c));
            if let Some(href) = name.strip_prefix("OEBPS/").filter(|_| plain) {
                manifest.push_str(&format!(
                    r#"<item id="f{n}" href="{href}" media-type="{media}"/>"#
                ));
            }
        }
        let opf = opf("3.0", &manifest, r#"<itemref idref="c1"/>"#);
        let one = page(&format!("<h1>One</h1>{body}"));
        let mut parts: Vec<(&str, &[u8])> = vec![
            ("mimetype", b"application/epub+zip"),
            ("META-INF/container.xml", CONTAINER.as_bytes()),
            ("OEBPS/content.opf", opf.as_bytes()),
            ("OEBPS/Text/one.xhtml", one.as_bytes()),
        ];
        parts.extend_from_slice(files);
        zip_bytes(&parts)
    }

    /// A book of three chapters long enough for several pages each, with a
    /// nav that leads to the second and the third.
    pub fn long_book() -> Vec<u8> {
        let manifest = r#"
    <item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
    <item id="c1" href="one.xhtml" media-type="application/xhtml+xml"/>
    <item id="c2" href="two.xhtml" media-type="application/xhtml+xml"/>
    <item id="c3" href="three.xhtml" media-type="application/xhtml+xml"/>"#;
        let spine = r#"<itemref idref="c1"/><itemref idref="c2"/><itemref idref="c3"/>"#;
        let nav = page(
            r#"<nav epub:type="toc"><ol>
  <li><a href="two.xhtml">Second</a></li>
  <li><a href="three.xhtml">Third</a></li>
</ol></nav>"#,
        );
        let chapter = |name: &str| {
            let mut body = format!("<h1>{name}</h1>");
            for i in 0..40 {
                body.push_str(&format!(
                    "<p>Paragraph {i} of the chapter {name}, with words enough to fill a \
                     few lines of a narrow page and to go on to the next one.</p>"
                ));
            }
            page(&body)
        };
        let (one, two, three) = (chapter("One"), chapter("Two"), chapter("Three"));
        let opf = opf("3.0", manifest, spine);
        zip(&[
            ("mimetype", "application/epub+zip"),
            ("META-INF/container.xml", CONTAINER),
            ("OEBPS/content.opf", &opf),
            ("OEBPS/nav.xhtml", &nav),
            ("OEBPS/one.xhtml", &one),
            ("OEBPS/two.xhtml", &two),
            ("OEBPS/three.xhtml", &three),
        ])
    }

    /// A book as a conversion from a PDF leaves it: the scan of each page
    /// an image named by its number (`index-4_1.png`), three parts split
    /// after the contents were written, and contents that lead to anchors
    /// of the first part that no part has: three to pages by their numbers
    /// (`all.xhtml#1`, `#2` and `#4`, the last now in the second part), one
    /// to an id that is in the third (`all.xhtml#notes`), and a last one
    /// out of the order of the text, back to the first page.
    pub fn scanned_book() -> Vec<u8> {
        use crate::viewer::image::{Format, tests::encoded};
        let manifest = r#"
    <item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
    <item id="c1" href="all.xhtml" media-type="application/xhtml+xml"/>
    <item id="c2" href="two.xhtml" media-type="application/xhtml+xml"/>
    <item id="c3" href="three.xhtml" media-type="application/xhtml+xml"/>
    <item id="i1" href="index-1_1.png" media-type="image/png"/>
    <item id="i2" href="index-2_1.png" media-type="image/png"/>
    <item id="i4" href="index-4_1.png" media-type="image/png"/>"#;
        let spine = r#"<itemref idref="c1"/><itemref idref="c2"/><itemref idref="c3"/>"#;
        let nav = page(
            r#"<nav epub:type="toc"><ol>
  <li><a href="all.xhtml#1">Cover</a></li>
  <li><a href="all.xhtml#2">Chapter one</a></li>
  <li><a href="all.xhtml#4">Chapter two</a></li>
  <li><a href="all.xhtml#notes">The notes</a></li>
  <li><a href="all.xhtml#1">The flap</a></li>
</ol></nav>"#,
        );
        let text = |name: &str| {
            (0..40)
                .map(|i| {
                    format!(
                        "<p>Paragraph {i} of {name}, with words enough to fill a few lines \
                         of a narrow page and to go on to the next one.</p>"
                    )
                })
                .collect::<String>()
        };
        let scan = |n: u32| format!(r#"<p><img src="index-{n}_1.png"/></p>"#);
        let all = page(&format!(
            "{}{}{}{}",
            scan(1),
            text("the cover"),
            scan(2),
            text("chapter one")
        ));
        let two = page(&format!(
            "{}{}{}",
            text("the end of chapter one"),
            scan(4),
            text("chapter two")
        ));
        let three = page(&format!(
            "{}<h2 id=\"notes\">Notes</h2>{}",
            text("the end of chapter two"),
            text("the notes")
        ));
        let opf = opf("3.0", manifest, spine);
        let png = encoded(Format::Png, 13, 30, |_, _| [0, 0, 0, 255]);
        zip_bytes(&[
            ("mimetype", b"application/epub+zip"),
            ("META-INF/container.xml", CONTAINER.as_bytes()),
            ("OEBPS/content.opf", opf.as_bytes()),
            ("OEBPS/nav.xhtml", nav.as_bytes()),
            ("OEBPS/all.xhtml", all.as_bytes()),
            ("OEBPS/two.xhtml", two.as_bytes()),
            ("OEBPS/three.xhtml", three.as_bytes()),
            ("OEBPS/index-1_1.png", &png),
            ("OEBPS/index-2_1.png", &png),
            ("OEBPS/index-4_1.png", &png),
        ])
    }

    /// An EPUB 3 book: a nav, two chapters and a style sheet.
    pub fn book3() -> Vec<u8> {
        book3_titled("The Test Book")
    }

    /// The same book with another title and identifier: another book.
    pub fn book3_titled(title: &str) -> Vec<u8> {
        let manifest = r#"
    <item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>
    <item id="c1" href="Text/one.xhtml" media-type="application/xhtml+xml"/>
    <item id="c2" href="Text/two%20b.xhtml" media-type="application/xhtml+xml"/>
    <item id="css" href="style.css" media-type="text/css"/>"#;
        let spine = r#"<itemref idref="c1"/><itemref idref="c2"/><itemref idref="c1"/>"#;
        let nav = page(
            r#"<nav epub:type="toc"><ol>
  <li><a href="Text/one.xhtml">One</a></li>
  <li><a href="Text/two%20b.xhtml"><span>Two</span></a>
    <ol><li><a href="Text/two%20b.xhtml#later">Later on</a></li></ol></li>
</ol></nav>"#,
        );
        let one = page(
            r#"<h1 id="top">Chapter One</h1>
<p>It was <em>dark</em> and&nbsp;<strong>stormy</strong>&mdash;truly.</p>
<p>Plain   text
   over lines, then <a href="two%20b.xhtml#later">a jump</a> and
   <a href="https://example.com/x">a site</a>.</p>
<ul><li>first</li><li>second</li></ul>
<table><tr><th>Name</th><th>Age</th></tr><tr><td>Zed</td><td>30</td></tr></table>
<p><img src="../Images/pic.jpg" alt="pic"/>After the image<br/>a new line.</p>
<pre>  code
  kept</pre>"#,
        );
        let two = page(
            r#"<p>Opening words with no heading.</p>
<h2 id="later">Later</h2><p>The end.</p>"#,
        );
        let mut opf = opf("3.0", manifest, spine);
        if title != "The Test Book" {
            opf = opf
                .replace("The Test Book", title)
                .replace("urn:uuid:1234", &format!("urn:uuid:{}", title.len()));
        }
        zip(&[
            ("mimetype", "application/epub+zip"),
            ("META-INF/container.xml", CONTAINER),
            ("OEBPS/content.opf", &opf),
            ("OEBPS/nav.xhtml", &nav),
            ("OEBPS/Text/one.xhtml", &one),
            ("OEBPS/Text/two b.xhtml", &two),
            ("OEBPS/style.css", "p { color: black }"),
        ])
    }
}

#[cfg(test)]
mod tests {
    use super::test_books::*;
    use super::*;
    use std::io::Cursor;
    use std::time::Duration;

    const LIMITS: Limits = Limits {
        part: 1 << 20,
        total: 1 << 22,
        time: Duration::from_secs(5),
        budget: 1 << 24,
    };

    fn read(bytes: Vec<u8>) -> Book {
        render(Cursor::new(bytes), LIMITS, 100).unwrap()
    }

    #[test]
    fn each_image_is_kept_with_where_it_is_and_its_line_leads_to_it() {
        let body = r##"
<p><img src="../Images/a.png"/> then <img src="b%20c.png"/></p>
<p><img src="https://t.example/p.gif"/></p>
<p><img src="DATA:image/png;base64,AAAA"/></p>
<p><img src="file:///etc/passwd"/> <img src="../../../out.png"/> <img/> <img src="#top"/></p>
<p><img src="/cover.jpg"/></p>
<table><tr><td><img src="../Images/in-a-table.png"/></td></tr></table>"##;
        let book = read(picture_book(body, &[]));
        let part = |p: &str| PictureAt::Part(p.to_string());
        assert_eq!(
            book.pictures,
            [
                part("OEBPS/Images/a.png"),
                part("OEBPS/Text/b c.png"),
                PictureAt::Outside,
                PictureAt::Inline,
                PictureAt::Nowhere,
                PictureAt::Nowhere,
                PictureAt::Nowhere,
                PictureAt::Nowhere,
                // From the root of the package, never of the disk.
                part("cover.jpg"),
            ]
        );
        // In the book and in the report, the line of each one leads to it,
        // in the order of the text; the one in a table is only text.
        for doc in [&book.reading, &book.report] {
            let to: Vec<usize> = doc
                .jumps()
                .iter()
                .filter_map(|j| picture_index(&j.to))
                .collect();
            assert_eq!(to, (0..9).collect::<Vec<_>>());
            let first = doc
                .jumps()
                .iter()
                .find(|j| picture_index(&j.to) == Some(0))
                .unwrap();
            let text: String = doc
                .line(first.line)
                .chars()
                .skip(first.start)
                .take(first.end - first.start)
                .collect();
            assert_eq!(text, "[image: ../Images/a.png]");
        }
        let report = lines(&book.report).join("\n");
        assert!(
            report.contains("Images: 10 (1 from outside, not fetched)"),
            "{report}"
        );
        assert!(report.contains("in-a-table.png"), "{report}");
        // No place of the book is taken for an image, nor the other way.
        assert_eq!(picture_index("i12"), Some(12));
        for place in ["c1", "h3", "n12", "k4", "i", "ix", "i-1", ""] {
            assert_eq!(picture_index(place), None, "{place}");
        }
    }

    #[test]
    fn a_small_image_takes_cells_of_its_line_by_the_size_its_header_says() {
        // 13 by 30 pixels in cells of 9 by 22: 22 high, 9.5 wide, two cells.
        assert_eq!(inline_cells((13, 30), (9, 22), 70), Some(2));
        assert_eq!(inline_cells((75, 30), (9, 22), 70), Some(7));
        // Larger cells: the same cells, more or less, and sharper.
        assert_eq!(inline_cells((13, 30), (18, 44), 70), Some(2));
        assert_eq!(inline_cells((75, 30), (18, 44), 70), Some(7));
        // Never more than twice its size, never none, never past the column.
        assert_eq!(inline_cells((5, 5), (9, 22), 70), Some(2));
        assert_eq!(inline_cells((1, 48), (9, 22), 70), Some(1));
        assert_eq!(inline_cells((4000, 30), (9, 22), 70), Some(70));
        assert_eq!(inline_cells((60_000, 30), (1, 22), 5000), Some(297));
        // Too tall for a line, or nothing to measure with.
        assert_eq!(inline_cells((13, 49), (9, 22), 70), None);
        assert_eq!(inline_cells((0, 30), (9, 22), 70), None);
        assert_eq!(inline_cells((13, 30), (0, 22), 70), None);
        assert_eq!(inline_cells((13, 30), (9, 22), 0), None);
    }

    #[test]
    fn a_book_for_a_screen_of_pictures_reserves_the_cells_of_its_small_images() {
        use crate::viewer::image::{Format, tests::encoded};
        let small = encoded(Format::Png, 13, 30, |_, _| [0, 0, 0, 255]);
        let wide = encoded(Format::Jpeg, 75, 30, |_, _| [0, 0, 0, 255]);
        let tall = encoded(Format::Png, 100, 100, |_, _| [0, 0, 0, 255]);
        // The page lies about the sizes: only the header of each image counts.
        let body = r#"<p>The inverse <img src="../Images/eq.png" width="900" height="900"/> of
a number <img src="../Images/wide.jpg"/> and <img src="../Images/eq.png"/>.</p>
<p><img src="../Images/tall.png" width="5" height="5"/></p>
<p><img src="../Images/gone.png"/> <img src="https://t.example/p.png"/>
<img src="../Images/words.png"/> <img src="../Images/cut.png"/></p>"#;
        let book = picture_book(
            body,
            &[
                ("OEBPS/Images/eq.png", &small),
                ("OEBPS/Images/wide.jpg", &wide),
                ("OEBPS/Images/tall.png", &tall),
                ("OEBPS/Images/words.png", b"only words"),
                ("OEBPS/Images/cut.png", &small[..12]),
            ],
        );
        let none = |_: Option<&str>| crate::reading::Summary::default();
        let read = |cell: Option<(u16, u16)>| {
            let screen = cell.map(|cell| PictureScreen { cell, rows: 30 });
            render_pictured(Cursor::new(&book), LIMITS, 70, screen, true, &none).unwrap()
        };
        let pictured = read(Some((9, 22)));
        assert_eq!(
            pictured.picture_cells,
            [Some(2), Some(7), Some(2), None, None, None, None, None]
        );
        // In the book to read, the cells in place of the words; each link
        // still leads to its image, and is as long as its cells.
        let text = lines(&pictured.reading).join("\n");
        let cell = PICTURE_CELL.to_string();
        assert!(
            text.contains(&format!(
                "The inverse {} of a number {} and {}.",
                cell.repeat(2),
                cell.repeat(7),
                cell.repeat(2)
            )),
            "{text}"
        );
        assert!(
            !text.contains("eq.png") && !text.contains("wide.jpg"),
            "{text}"
        );
        for name in ["gone.png", "p.png", "words.png", "cut.png"] {
            assert!(text.contains(name), "{name}: {text}");
        }
        // The one too tall for a line is a figure, with rows of its own.
        assert!(!text.contains("tall.png"), "{text}");
        assert_eq!(pictured.picture_figures[3], Some((100, 100)));
        assert_eq!(&*pictured.reading.figures_placed()[0].to, "i3");
        let spans: Vec<(usize, usize)> = pictured
            .reading
            .jumps()
            .iter()
            .filter_map(|j| Some((picture_index(&j.to)?, j.end - j.start)))
            .take(3)
            .collect();
        assert_eq!(spans, [(0, 2), (1, 7), (2, 2)]);
        // The report lists what the book carries: every image a line.
        let report = lines(&pictured.report).join("\n");
        assert!(report.contains("[image: ../Images/eq.png]"), "{report}");
        assert!(!report.contains(PICTURE_CELL), "{report}");
        // With no pictures on the screen, the book as before.
        let plain = read(None);
        assert!(plain.picture_cells.is_empty());
        let text = lines(&plain.reading).join("\n");
        assert!(text.contains("[image: ../Images/eq.png]"), "{text}");
        assert!(!text.contains(PICTURE_CELL));
        assert_eq!(plain.pictures, pictured.pictures);
    }

    #[test]
    fn the_larger_images_of_a_book_are_figures_between_its_paragraphs() {
        use crate::viewer::image::{Format, tests::encoded};
        let figure = encoded(Format::Png, 180, 220, |_, _| [0, 0, 0, 255]);
        let wide = encoded(Format::Png, 1260, 440, |_, _| [0, 0, 0, 255]);
        let body = r#"<p>Before the first.</p>
<p><img src="../Images/figure.png"/></p>
<p>Words <img src="../Images/wide.png"/> and more words.</p>
<h2>A title <img src="../Images/figure.png"/></h2>
<p>In <a href="one.xhtml">a link <img src="../Images/figure.png"/></a> and <strong>bold
<img src="../Images/figure.png"/></strong> too.</p>
<ul><li>An item <img src="../Images/figure.png"/></li></ul>
<p><svg xmlns:xlink="http://www.w3.org/1999/xlink"><image xlink:href="../Images/figure.png"/></svg></p>
<p><svg><image href="a.png"/><image href="b.png"/></svg> and <svg><circle r="3"/></svg></p>"#;
        let book = picture_book(
            body,
            &[
                ("OEBPS/Images/figure.png", &figure),
                ("OEBPS/Images/wide.png", &wide),
            ],
        );
        let none = |_: Option<&str>| crate::reading::Summary::default();
        let screen = Some(PictureScreen {
            cell: (9, 22),
            rows: 32,
        });
        let book = render_pictured(Cursor::new(&book), LIMITS, 70, screen, true, &none).unwrap();
        // The image an `svg` wraps is an image of the book as any other.
        let part = |p: &str| PictureAt::Part(p.to_string());
        assert_eq!(
            book.pictures,
            [
                part("OEBPS/Images/figure.png"),
                part("OEBPS/Images/wide.png"),
                part("OEBPS/Images/figure.png"),
                part("OEBPS/Images/figure.png"),
                part("OEBPS/Images/figure.png"),
                part("OEBPS/Images/figure.png"),
                part("OEBPS/Images/figure.png"),
            ]
        );
        // All are figures but the one in the text of an item, which stays
        // a line of text.
        let size = Some((180, 220));
        assert_eq!(
            book.picture_figures,
            [size, Some((1260, 440)), size, size, size, None, size]
        );
        assert!(book.picture_cells.iter().all(Option::is_none));
        let doc = &book.reading;
        let placed = doc.figures_placed();
        let cells: Vec<(&str, usize, usize, usize)> = placed
            .iter()
            .map(|p| (&*p.to, p.cols, p.rows, p.col))
            .collect();
        // In the middle of a column of 70 cells.
        assert_eq!(
            cells,
            [
                ("i0", 22, 11, 24),
                ("i1", 70, 10, 0),
                ("i2", 22, 11, 24),
                ("i3", 22, 11, 24),
                ("i4", 22, 11, 24),
                ("i6", 22, 11, 24)
            ]
        );
        // Each has its rows, with a blank one before and after; the words
        // around the second one are paragraphs of their own.
        let text = lines(doc).join("\n");
        assert!(text.contains("\nWords\n"), "{text}");
        assert!(text.contains("\nand more words.\n"), "{text}");
        // The one in a heading (a chapter whose title is an image) and
        // those inside a link or in bold come after the block they were in.
        assert!(text.contains("\nA title\n"), "{text}");
        assert!(text.contains("In a link and bold too."), "{text}");
        let row_of = |words: &str| {
            let line = lines(doc).iter().position(|l| l.contains(words)).unwrap();
            doc.row_of(line, 0)
        };
        assert!(row_of("A title") < placed[2].row && placed[2].row < row_of("In a link"));
        assert!(row_of("In a link") < placed[3].row && placed[3].row < placed[4].row);
        assert!(placed[4].row < row_of("An item"));
        assert!(
            text.contains("An item [image: ../Images/figure.png]"),
            "{text}"
        );
        assert!(text.contains("[image] and [image]"), "{text}");
        assert!(placed.windows(2).all(|w| w[0].row + w[0].rows < w[1].row));
        // Its line leads to its first row.
        let jump = doc.jumps().iter().find(|j| &*j.to == "i1").unwrap();
        assert_eq!(doc.row_of(jump.line, jump.start), placed[1].row);
        // The report lists them as lines of text.
        let report = lines(&book.report).join("\n");
        assert!(report.contains("[image: ../Images/wide.png]"), "{report}");
        assert!(book.report.figures_placed().is_empty());
    }

    #[test]
    fn a_cell_as_wide_as_its_table_holds_text_and_not_a_datum() {
        // A page laid out with a table: a row to go to the other pages, the
        // page itself in one cell across the three columns, and the row
        // again. In the page, a table of its own.
        let body = r#"<table width="100%">
<tr><td>previous</td><td>page 7</td><td>next</td></tr>
<tr><td colspan="3"><p>The first paragraph.</p><h3>A heading</h3>
<p>The second <em>one</em>.</p>
<table><tr><th>Name</th><th>Age</th></tr><tr><td>Zed</td><td>30</td></tr></table>
<p>The last.</p></td></tr>
<tr><td>previous</td><td>page 7</td><td>next</td></tr>
</table>
<table><tr><th colspan="2">A title over two columns</th></tr>
<tr><td>qqx</td><td>qqy</td></tr></table>"#;
        let book = read(picture_book(body, &[]));
        let doc = &book.reading;
        let all = lines(doc);
        let at = |words: &str| {
            all.iter()
                .position(|l| l.contains(words))
                .unwrap_or_else(|| panic!("{words}: {all:#?}"))
        };
        // The page is text: a paragraph, a heading, a paragraph, each a line
        // of its own, and not the cells of a table joined in one.
        assert_eq!(all[at("The first paragraph.")], "The first paragraph.");
        assert_eq!(all[at("A heading")], "A heading");
        assert_eq!(all[at("The second")], "The second one.");
        assert_eq!(all[at("The last.")], "The last.");
        // In the order of the book, with the rows around the page and the
        // table inside it as tables.
        let order = [
            at("The first paragraph."),
            at("A heading"),
            at("The second"),
            at("Zed"),
            at("The last."),
        ];
        assert!(order.windows(2).all(|w| w[0] < w[1]), "{order:?}");
        let rows: Vec<usize> = all
            .iter()
            .enumerate()
            .filter(|(_, l)| l.contains("previous"))
            .map(|(i, _)| i)
            .collect();
        assert_eq!(rows.len(), 2, "{all:#?}");
        assert!(rows[0] < order[0] && order[4] < rows[1]);
        // A cell across a whole table of data parts it in two, with its
        // text between them: nothing is lost.
        assert!(at("A title over two columns") > rows[1]);
        assert!(at("A title over two columns") < at("qqx"));
    }

    #[test]
    fn a_figure_in_a_cell_of_a_table_comes_out_before_the_table() {
        use crate::viewer::image::{Format, tests::encoded};
        let figure = encoded(Format::Png, 180, 220, |_, _| [0, 0, 0, 255]);
        let small = encoded(Format::Png, 13, 30, |_, _| [0, 0, 0, 255]);
        // A drawing beside its caption; a table that is only a drawing; and
        // a table with a formula in a cell, which stays where it is.
        let body = r#"<p>Before.</p>
<table><tr><td><img src="../Images/figure.png"/></td><td>Its caption.</td></tr></table>
<table><tr><td><img src="../Images/figure.png"/></td></tr></table>
<table><tr><td>A</td><td>B <img src="../Images/small.png"/></td></tr><tr><td>1</td><td>2</td></tr></table>
<p>After.</p>"#;
        let book = picture_book(
            body,
            &[
                ("OEBPS/Images/figure.png", &figure),
                ("OEBPS/Images/small.png", &small),
            ],
        );
        let none = |_: Option<&str>| crate::reading::Summary::default();
        let screen = Some(PictureScreen {
            cell: (9, 22),
            rows: 32,
        });
        let pictured =
            render_pictured(Cursor::new(&book), LIMITS, 70, screen, true, &none).unwrap();
        // The two figures are images of the book; the formula in a cell is
        // only text, as every image in a table was.
        let part = PictureAt::Part("OEBPS/Images/figure.png".to_string());
        assert_eq!(pictured.pictures, [part.clone(), part]);
        assert_eq!(pictured.picture_figures, [Some((180, 220)); 2]);
        let doc = &pictured.reading;
        let text = lines(doc).join("\n");
        let placed = doc.figures_placed();
        assert_eq!(placed.len(), 2);
        // The caption is all that is left of the first table, and nothing of
        // the second; the third is as it was.
        assert!(text.contains("Its caption."), "{text}");
        assert!(!text.contains("figure.png"), "{text}");
        assert!(text.contains("B [image: ../Images/small.png]"), "{text}");
        // In the order of the book: the figure, its caption, the other figure.
        let row_of = |words: &str| {
            let line = lines(doc).iter().position(|l| l.contains(words)).unwrap();
            doc.row_of(line, 0)
        };
        assert!(row_of("Before.") < placed[0].row);
        assert!(placed[0].row < row_of("Its caption.") && row_of("Its caption.") < placed[1].row);
        assert!(placed[1].row < row_of("After."));
        // With no pictures on the screen, the tables are as they were.
        let plain = render_pictured(Cursor::new(&book), LIMITS, 70, None, true, &none).unwrap();
        assert!(plain.pictures.is_empty());
        let text = lines(&plain.reading).join("\n");
        assert!(text.contains("[image: ../Images/figure.png]"), "{text}");
        assert!(text.contains("Its caption."), "{text}");
    }

    #[test]
    fn a_figure_is_laid_out_again_for_another_width_and_takes_no_room_unplaced() {
        use crate::viewer::image::{Format, tests::encoded};
        let wide = encoded(Format::Png, 1260, 440, |_, _| [0, 0, 0, 255]);
        let book = picture_book(
            r#"<p>One.</p><p><img src="../Images/wide.png"/></p><p>Two.</p>"#,
            &[("OEBPS/Images/wide.png", &wide)],
        );
        let none = |_: Option<&str>| crate::reading::Summary::default();
        let screen = Some(PictureScreen {
            cell: (9, 22),
            rows: 32,
        });
        let mut book =
            render_pictured(Cursor::new(&book), LIMITS, 70, screen, true, &none).unwrap();
        let doc = &mut book.reading;
        let rows = doc.row_count();
        assert_eq!(
            (doc.figures_placed()[0].cols, doc.figures_placed()[0].rows),
            (70, 10)
        );
        // Half the column: half the columns, half the rows.
        doc.layout(35);
        let p = doc.figures_placed()[0].clone();
        assert_eq!((p.cols, p.rows, p.col), (35, 5, 0));
        assert_eq!(doc.row_count(), rows - 5);
        // With nothing to place it by, the figure takes no row.
        doc.set_figures(None);
        doc.layout(70);
        assert!(doc.figures_placed().is_empty());
        assert_eq!(doc.row_count(), rows - 12);
    }

    #[test]
    fn past_the_most_images_the_rest_are_only_text() {
        let body = r#"<p><img src="a.png"/></p>"#.repeat(MAX_PICTURES + 3);
        let book = read(picture_book(&body, &[]));
        assert_eq!(book.pictures.len(), MAX_PICTURES);
        let report = lines(&book.report).join("\n");
        assert!(
            report.contains(&format!(
                "Images: {}; only the first {MAX_PICTURES} open",
                MAX_PICTURES + 3
            )),
            "{}",
            report.lines().find(|l| l.contains("Images")).unwrap_or("")
        );
    }

    #[test]
    fn only_a_part_of_the_book_whole_is_read_as_a_picture() {
        let big = vec![7u8; 3000];
        let book = picture_book("", &[("OEBPS/Images/a.png", b"abc"), ("big.bin", &big)]);
        let get = |part: &str, limits: Limits| picture_bytes(Cursor::new(&book), limits, part);
        assert_eq!(get("OEBPS/Images/a.png", LIMITS).unwrap(), b"abc");
        for missing in ["OEBPS/Images/b.png", "../a.png", "/etc/passwd", ""] {
            assert_eq!(
                get(missing, LIMITS).unwrap_err(),
                "The book has no such picture",
                "{missing}"
            );
        }
        // A part over the limit is not read by halves.
        let small = Limits {
            part: 1000,
            ..LIMITS
        };
        let why = get("big.bin", small).unwrap_err();
        assert!(why.contains("over the limit"), "{why}");
        // What is not a package at all.
        assert!(picture_bytes(Cursor::new(b"not a zip"), LIMITS, "a.png").is_err());
    }

    fn lines(doc: &Doc) -> Vec<String> {
        (0..doc.line_count())
            .map(|i| doc.line(i).to_string())
            .collect()
    }

    fn text(bytes: Vec<u8>) -> String {
        lines(&read(bytes).report).join("\n")
    }

    #[test]
    fn an_epub_3_reads_as_a_document_with_its_contents() {
        let book = read(book3());
        let all = lines(&book.report);
        let text = all.join("\n");
        for want in [
            "Title: The Test Book",
            "Authors: Ann Author; Bo Writer",
            "Identifier: urn:uuid:1234",
            "Made with: Tool 1.0",
            "Format: EPUB 3.0",
            "No scripts, nothing fetched from outside.",
            "Chapter One",
            "stormy—truly.",
            "Plain text over lines, then a jump and a site https://example.com/x.",
            "first",
            "second",
            "Ann",
            "After the image",
            "a new line.",
            "  code",
            "Opening words with no heading.",
            "Later",
            "The end.",
            "Links to outside: 1",
            "Images: 1",
        ] {
            assert!(all.iter().any(|l| l.contains(want)), "{want:?} in\n{text}");
        }
        assert!(text.contains("[image: ../Images/pic.jpg]"), "{text}");
        assert!(!text.contains("margin"), "the style is not text");
        // Each chapter once, in the spine's order; the second starts at a
        // heading made from the contents, since it has none of its own first.
        let names: Vec<(&str, &str)> = book
            .chapters
            .iter()
            .map(|c| (&*c.place, c.title.as_str()))
            .collect();
        assert_eq!(names, [("c1", "One"), ("c2", "Two")]);
        assert!(book.chapters[0].words > book.chapters[1].words);
        let doc = &book.report;
        let c1 = doc.place("c1").unwrap();
        let c2 = doc.place("c2").unwrap();
        assert_eq!(doc.line(c1), "Chapter One");
        assert_eq!(doc.line(c2), "Two");
        assert!(c1 < c2);
        // The contents are links to the chapters and the heading inside.
        let to: Vec<&str> = doc.jumps().iter().map(|j| &*j.to).collect();
        let later = doc
            .jumps()
            .iter()
            .find(|j| doc.line(j.line).contains("Later on"))
            .unwrap();
        let later_line = doc.place(&later.to).unwrap();
        assert_eq!(doc.line(later_line), "Later");
        assert!(to.starts_with(&["c1", "c2"]), "{to:?}");
        // The jump in the text leads to the same heading.
        let jump = doc
            .jumps()
            .iter()
            .find(|j| doc.line(j.line).contains("a jump"))
            .unwrap();
        assert_eq!(jump.to, later.to);
    }

    #[test]
    fn paragraphs_a_conversion_cut_are_joined_and_verses_are_not() {
        let long = "Dante disse que Ulisses, depois de tantas viagens e de tantos anos longe \
                    de casa e da mulher, partira de novo com os poucos companheiros que lhe \
                    restavam e afirmara ter viajado até";
        let one = page(&format!(
            r#"<h1>Canto</h1><p class="t">{long}</p><p class="t">o Purgatório (Inferno XXVI).</p>
<p class="t">{long}</p><p class="c">o fim, numa legenda.</p>
<p class="v">Nel mezzo del cammin di nostra vita</p><p class="v">mi ritrovai per una selva oscura</p>
<p class="t">Dentro do Purgatório, a alma passa períodos de tempo em</p>
<p class="t">uma ou mais terraços de acordo com os pecados capitais que tenha cometido em vida. Nesses terraços elas sofrem cumprindo penas</p>
<p class="t">que tem como objetivo a sua purificação. As penas são às vezes tão terríveis quanto às do Inferno.</p>"#
        ));
        let bytes = zip(&[
            ("mimetype", "application/epub+zip"),
            ("META-INF/container.xml", CONTAINER),
            (
                "OEBPS/content.opf",
                &opf(
                    "3.0",
                    r#"<item id="c1" href="one.xhtml" media-type="application/xhtml+xml"/>"#,
                    r#"<itemref idref="c1"/>"#,
                ),
            ),
            ("OEBPS/one.xhtml", &one),
        ]);
        let none = |_: Option<&str>| crate::reading::Summary::default();
        let book =
            render_pictured(Cursor::new(bytes.clone()), LIMITS, 2000, None, true, &none).unwrap();
        let text = lines(&book.reading).join("\n");
        assert!(
            text.contains("viajado até o Purgatório (Inferno XXVI)."),
            "{text}"
        );
        // Another class (a caption) and the verses stay apart.
        assert!(text.contains("viajado até\n"), "{text}");
        assert!(text.contains("vita\n"), "{text}");
        // A short piece goes on in a longer one, and three pieces are one.
        assert!(
            text.contains("tempo em uma ou mais terraços") && text.contains("penas que tem como"),
            "{text}"
        );
        assert_eq!(book.joined, 3);
        // Turned off, the book is as it has it.
        let book = render_pictured(Cursor::new(bytes), LIMITS, 2000, None, false, &none).unwrap();
        let text = lines(&book.reading).join("\n");
        assert!(!text.contains("até o Purgatório"), "{text}");
        assert_eq!(book.joined, 0);
    }

    #[test]
    fn the_book_to_read_has_a_title_page_and_its_notes_apart() {
        let manifest = r#"<item id="c1" href="one.xhtml" media-type="application/xhtml+xml"/>
    <item id="c2" href="notes.xhtml" media-type="application/xhtml+xml"/>"#;
        let spine = r#"<itemref idref="c1"/><itemref idref="c2"/>"#;
        let one = page(
            r##"<h1>Start</h1><p>A call<a epub:type="noteref" href="#fn1">1</a> and one
to the end<sup><a href="notes.xhtml#e2">[2]</a></sup>, and <a href="notes.xhtml">a link</a>.</p>
<p>* * *</p><p>After the break.</p>
<aside epub:type="footnote" id="fn1"><p>The aside note.</p></aside>"##,
        );
        let notes =
            page(r#"<h1>Notes</h1><p id="e2"><a href="one.xhtml">2</a>. The end note.</p>"#);
        let book = read(zip(&[
            ("mimetype", "application/epub+zip"),
            ("META-INF/container.xml", CONTAINER),
            ("OEBPS/content.opf", &opf("3.0", manifest, spine)),
            ("OEBPS/one.xhtml", &one),
            ("OEBPS/notes.xhtml", &notes),
        ]));
        let reading = lines(&book.reading);
        let text = reading.join("\n");
        // The title page: title, authors, then how long the book is.
        assert_eq!(reading[0], "The Test Book");
        assert_eq!(reading[1], "Ann Author; Bo Writer");
        assert!(text.contains("2 chapters,"), "{text}");
        assert!(book.warning.is_none());
        // The calls as superscripts; the aside is not in the text.
        assert!(
            text.contains("A call¹ and one to the end², and a link."),
            "{text}"
        );
        assert!(!text.contains("The aside note."), "{text}");
        assert!(text.contains("After the break."));
        assert!(!text.contains("* * *"), "the break is a rule");
        // The notes by the place their calls lead to.
        let doc = &book.reading;
        let calls: Vec<String> = doc
            .jumps()
            .iter()
            .filter_map(|j| book.notes.get(&j.to).cloned())
            .collect();
        assert_eq!(calls, ["The aside note.", "2. The end note."]);
        // A link that is not a note still leads to its chapter, in both.
        let link = doc
            .jumps()
            .iter()
            .find(|j| !book.notes.contains_key(&j.to))
            .unwrap();
        assert_eq!(&*link.to, "c2");
        // The report keeps the aside and the calls as they were.
        let report = lines(&book.report).join("\n");
        assert!(report.contains("The aside note."));
        assert!(report.contains("A call1 and one to the end[2]"), "{report}");
        // The contents lead to the chapters, named by their headings.
        assert!(book.toc.is_empty(), "no nav, no ncx");
        let titles: Vec<&str> = book.chapters.iter().map(|c| c.title.as_str()).collect();
        assert_eq!(titles, ["Start", "Notes"]);
        assert_eq!(doc.line(doc.place("c2").unwrap()), "Notes");
    }

    #[test]
    fn a_book_with_scripts_says_so_on_its_title_page() {
        let manifest = r#"<item id="c1" href="one.xhtml" media-type="application/xhtml+xml"/>"#;
        let one = page(r#"<p onload="x()">Text <img src="https://t.example/p.gif"/></p>"#);
        let book = read(zip(&[
            ("mimetype", "application/epub+zip"),
            ("META-INF/container.xml", CONTAINER),
            (
                "OEBPS/content.opf",
                &opf("3.0", manifest, r#"<itemref idref="c1"/>"#),
            ),
            ("OEBPS/one.xhtml", &one),
        ]));
        assert_eq!(
            book.warning.as_deref(),
            Some("This book has scripts, 1 address fetched from outside")
        );
        let text = lines(&book.reading).join("\n");
        assert!(
            text.contains(
                "⚠ This book has scripts, 1 address fetched from outside (I shows the report)"
            ),
            "{text}"
        );
    }

    #[test]
    fn calls_breaks_and_superscripts() {
        for call in ["1", "12", "[3]", "(4)", "*", "†", "a"] {
            assert!(looks_like_a_call(call), "{call}");
        }
        for not in ["", "1234", "see", "Chapter 2", "ab"] {
            assert!(!looks_like_a_call(not), "{not}");
        }
        for scene in ["* * *", "***", "#", "⁂", " ~ ~ "] {
            assert!(is_scene(scene), "{scene}");
        }
        for not in ["", "a * b", "- - -", "1."] {
            assert!(!is_scene(not), "{not}");
        }
        assert_eq!(superscript("[12]"), "¹²");
        assert_eq!(superscript("*"), "*");
        assert_eq!(group(1_234_567), "1,234,567");
        assert_eq!(group(999), "999");
    }

    #[test]
    fn contents_whose_anchors_are_gone_still_lead_to_their_chapters() {
        assert_eq!(scanned_page("index-161_1.jpg"), Some(161));
        assert_eq!(scanned_page("OEBPS/img/index-7_12.png"), Some(7));
        for not in [
            "cover.jpeg",
            "index-_1.jpg",
            "index-1_",
            "index-1.jpg",
            "index-x_1.jpg",
        ] {
            assert_eq!(scanned_page(not), None, "{not}");
        }
        let book = read(test_books::scanned_book());
        let doc = &book.reading;
        let line = |entry: usize| {
            let place = book.toc[entry].place.as_deref().unwrap();
            doc.place(place).unwrap_or_else(|| {
                picture_index(place).unwrap();
                let jump = doc.jumps().iter().find(|j| &*j.to == place);
                jump.unwrap().line
            })
        };
        let found = |words: &str| {
            let all = lines(doc);
            all.iter().position(|l| l.contains(words)).unwrap()
        };
        // The pages by their numbers: each at the scan of its page, the
        // third one in the part the book was split into after.
        assert_eq!(book.toc[0].place.as_deref(), Some("i0"));
        assert_eq!(book.toc[1].place.as_deref(), Some("i1"));
        assert_eq!(book.toc[2].place.as_deref(), Some("i2"));
        assert!(line(0) < found("Paragraph 0 of the cover"));
        assert!(line(1) > found("Paragraph 39 of the cover"));
        assert!(line(1) < found("Paragraph 0 of chapter one"));
        assert!(line(2) > found("Paragraph 39 of the end of chapter one"));
        assert!(line(2) < found("Paragraph 0 of chapter two"));
        // The id that is in another part than the contents say.
        assert_eq!(doc.line(line(3)), "Notes");
    }

    #[test]
    fn an_epub_2_takes_its_contents_from_the_ncx() {
        let manifest = r#"
    <item id="ncx" href="toc.ncx" media-type="application/x-dtbncx+xml"/>
    <item id="c1" href="one.xhtml" media-type="application/xhtml+xml"/>"#;
        let ncx = r#"<?xml version="1.0"?>
<!DOCTYPE ncx PUBLIC "-//NISO//DTD ncx 2005-1//EN" "http://www.daisy.org/z3986/2005/ncx-2005-1.dtd">
<ncx xmlns="http://www.daisy.org/z3986/2005/ncx/" version="2005-1"><navMap>
  <navPoint id="p1"><navLabel><text>The First</text></navLabel><content src="one.xhtml"/>
    <navPoint id="p2"><navLabel><text>Inside</text></navLabel><content src="one.xhtml#in"/></navPoint>
  </navPoint>
</navMap></ncx>"#;
        let one = format!(
            "{XHTML11}<html xmlns=\"http://www.w3.org/1999/xhtml\"><body><p>Before.</p><h2 id=\"in\">In &eacute;t&eacute;</h2></body></html>"
        );
        let book = read(zip(&[
            ("mimetype", "application/epub+zip"),
            ("META-INF/container.xml", CONTAINER),
            (
                "OEBPS/content.opf",
                &opf("2.0", manifest, r#"<itemref idref="c1"/>"#),
            ),
            ("OEBPS/toc.ncx", ncx),
            ("OEBPS/one.xhtml", &one),
        ]));
        let doc = &book.report;
        let all = lines(doc);
        assert!(all.iter().any(|l| l == "In été"), "{all:?}");
        assert_eq!(doc.line(doc.place("c1").unwrap()), "The First");
        let inside = doc
            .jumps()
            .iter()
            .find(|j| doc.line(j.line).contains("Inside"))
            .unwrap();
        assert_eq!(doc.line(doc.place(&inside.to).unwrap()), "In été");
    }

    #[test]
    fn what_a_hostile_book_carries_is_said_and_nothing_is_read_outside() {
        let manifest = r#"
    <item id="c1" href="one.xhtml" media-type="application/xhtml+xml" properties="scripted"/>
    <item id="c2" href="bomb.xhtml" media-type="application/xhtml+xml"/>
    <item id="out" href="../../etc/passwd" media-type="application/xhtml+xml"/>
    <item id="css" href="s.css" media-type="text/css"/>
    <item id="gone" href="gone.xhtml" media-type="application/xhtml+xml"/>"#;
        let spine = r#"<itemref idref="c1"/><itemref idref="c2"/><itemref idref="out"/><itemref idref="nope"/>"#;
        let one = page(
            r#"<h1 onclick="x()">Hi</h1><script>steal()</script>
<p><img src="https://tracker.example/p.gif"/><a href="javascript:alert(1)">click</a></p>
<form><input/></form><iframe src="http://frame.example/"></iframe>"#,
        );
        let bomb = r#"<?xml version="1.0"?>
<!DOCTYPE html [<!ENTITY a "aaaaaaaaaa"><!ENTITY b "&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;">]>
<html><body><p>&b;</p></body></html>"#;
        let text = text(zip(&[
            ("mimetype", "application/epub+zip"),
            ("META-INF/container.xml", CONTAINER),
            ("OEBPS/content.opf", &opf("3.0", manifest, spine)),
            ("OEBPS/one.xhtml", &one),
            ("OEBPS/bomb.xhtml", bomb),
            (
                "OEBPS/s.css",
                "@import url('https://fonts.example/f.css'); p { background: url(//cdn.example/b.png) }",
            ),
            ("OEBPS/extra.bin", "x"),
        ]));
        for want in [
            "Contains scripts",
            "1 script elements in 1 chapters: OEBPS/one.xhtml",
            "1 event attributes",
            "1 javascript: links",
            "the manifest says 1 parts are scripted",
            "Fetches from outside",
            "https://tracker.example/p.gif",
            "http://frame.example/",
            "https://fonts.example/f.css",
            "//cdn.example/b.png",
            "Forms and frames: 1 form, 1 frame",
            "Points outside the package",
            "../../etc/passwd",
            "OEBPS/gone.xhtml",
            "spine item nope",
            "Parts not in the manifest: 1",
            "OEBPS/extra.bin",
            "[chapter 2: cannot be read: A document with a DTD is refused]",
            "Hi",
        ] {
            assert!(text.contains(want), "{want:?} in\n{text}");
        }
        assert!(!text.contains("steal"), "a script is not text");
        assert!(!text.contains("aaaa"), "no entity of the book is expanded");
        assert!(!text.contains("No scripts"));
    }

    #[test]
    fn the_fonts_of_a_book_are_known_by_their_type_or_their_name() {
        // A WOFF2 listed as bytes of no known type, a font by its type, and
        // what is neither.
        let manifest = r#"<item id="c1" href="one.xhtml" media-type="application/xhtml+xml"/>
            <item id="a" href="a.woff2" media-type="application/octet-stream"/>
            <item id="b" href="b.bin" media-type="font/woff2"/>
            <item id="c" href="c.bin" media-type="application/octet-stream"/>"#;
        let opf = opf("3.0", manifest, r#"<itemref idref="c1"/>"#);
        let one = page("<p>Hi</p>");
        let data = zip_bytes(&[
            ("mimetype", b"application/epub+zip"),
            ("META-INF/container.xml", CONTAINER.as_bytes()),
            ("OEBPS/content.opf", opf.as_bytes()),
            ("OEBPS/one.xhtml", one.as_bytes()),
            ("OEBPS/a.woff2", b"wOF2"),
            ("OEBPS/b.bin", b"wOF2"),
            ("OEBPS/c.bin", b"wOF2"),
        ]);
        let limits = Limits {
            part: 1 << 20,
            total: 8 << 20,
            time: Duration::from_secs(10),
            budget: 8 << 20,
        };
        let source = pages_source(Cursor::new(data), limits).unwrap();
        let mut fonts: Vec<&String> = source.fonts.keys().collect();
        fonts.sort();
        assert_eq!(fonts, ["OEBPS/a.woff2", "OEBPS/b.bin"]);
    }

    #[test]
    fn drm_is_named_and_obfuscated_fonts_are_not_drm() {
        let manifest = r#"
    <item id="c1" href="one.xhtml" media-type="application/xhtml+xml"/>
    <item id="c2" href="two.xhtml" media-type="application/xhtml+xml"/>"#;
        let spine = r#"<itemref idref="c1"/><itemref idref="c2"/>"#;
        let encryption = r#"<encryption xmlns="urn:oasis:names:tc:opendocument:xmlns:container" xmlns:enc="http://www.w3.org/2001/04/xmlenc#">
  <enc:EncryptedData><enc:EncryptionMethod Algorithm="http://www.idpf.org/2008/embedding"/>
    <enc:CipherData><enc:CipherReference URI="OEBPS/font.otf"/></enc:CipherData></enc:EncryptedData>
  <enc:EncryptedData><enc:EncryptionMethod Algorithm="http://www.w3.org/2001/04/xmlenc#aes128-cbc"/>
    <enc:CipherData><enc:CipherReference URI="OEBPS/two.xhtml"/></enc:CipherData></enc:EncryptedData>
</encryption>"#;
        let text = text(zip(&[
            ("mimetype", "application/epub+zip"),
            ("META-INF/container.xml", CONTAINER),
            ("META-INF/encryption.xml", encryption),
            ("META-INF/rights.xml", "<rights/>"),
            ("OEBPS/content.opf", &opf("3.0", manifest, spine)),
            ("OEBPS/one.xhtml", &page("<p>Free text.</p>")),
            ("OEBPS/two.xhtml", "\u{1}\u{2}garbage"),
        ]));
        assert!(
            text.contains("Protected by DRM (Adobe ADEPT): 1 parts are encrypted"),
            "{text}"
        );
        assert!(text.contains("Obfuscated fonts: 1 (not DRM)"), "{text}");
        assert!(text.contains("Free text."));
        assert!(
            text.contains("[chapter 2: encrypted, cannot be read]"),
            "{text}"
        );
        assert!(!text.contains("garbage"));
    }

    #[test]
    fn broken_xhtml_is_read_as_far_as_it_goes() {
        let manifest = r#"<item id="c1" href="one.xhtml" media-type="application/xhtml+xml"/>
    <item id="c2" href="two.xhtml" media-type="application/xhtml+xml"/>"#;
        let spine = r#"<itemref idref="c1"/><itemref idref="c2"/>"#;
        // Tags never closed, closed in the wrong order, a <br> with no slash,
        // a closing tag of nothing open, and deep nesting.
        let deep = "<div>".repeat(200);
        let one = format!(
            "<html><body><p>Open <b>bold <i>both</p></b><p>line<br>next</i></span>{deep}deep<p>last"
        );
        let two = "<html><body><p>Fine & dandy</p></body></html>";
        let text = text(zip(&[
            ("mimetype", "application/epub+zip"),
            ("META-INF/container.xml", CONTAINER),
            ("OEBPS/content.opf", &opf("3.0", manifest, spine)),
            ("OEBPS/one.xhtml", &one),
            ("OEBPS/two.xhtml", two),
        ]));
        for want in ["Open bold both", "line", "next", "deep", "last"] {
            assert!(text.contains(want), "{want:?} in\n{text}");
        }
        assert!(text.contains("[chapter 2: cannot be read:"), "{text}");
    }

    /// A book converted from a PDF may keep thousands of tiny pictures: one
    /// seen had 24,902 entries. It opens, and a package over the ceiling says
    /// that it has too many parts, not that it is no EPUB.
    #[test]
    fn a_book_of_many_parts_opens_and_one_of_too_many_says_so() {
        let manifest = r#"<item id="c1" href="one.xhtml" media-type="application/xhtml+xml"/>"#;
        let package = opf("3.0", manifest, r#"<itemref idref="c1"/>"#);
        let chapter = page("<p>the text of the book</p>");
        let with = |extra: usize| {
            let names: Vec<String> = (0..extra).map(|i| format!("OEBPS/p{i}.png")).collect();
            let mut parts = vec![
                ("mimetype", "application/epub+zip"),
                ("META-INF/container.xml", CONTAINER),
                ("OEBPS/content.opf", package.as_str()),
                ("OEBPS/one.xhtml", chapter.as_str()),
            ];
            parts.extend(names.iter().map(|n| (n.as_str(), "")));
            zip(&parts)
        };
        let book = render(Cursor::new(with(25_000)), LIMITS, 100).unwrap();
        let text = lines(&book.reading).join("\n");
        assert!(text.contains("the text of the book"), "{text}");

        let Err(why) = render(
            Cursor::new(with(crate::viewer::package::MAX_ENTRIES)),
            LIMITS,
            100,
        ) else {
            panic!("a package over the ceiling was read");
        };
        assert_eq!(why, "The book has over 100,000 parts: showing the bytes");
        let Err(why) = render(Cursor::new(b"not a zip".to_vec()), LIMITS, 100) else {
            panic!("a file that is no ZIP was read");
        };
        assert_eq!(why, "Not an EPUB this viewer can read: showing the bytes");
    }

    #[test]
    fn a_book_over_the_limits_says_it_was_cut() {
        let manifest = r#"<item id="c1" href="one.xhtml" media-type="application/xhtml+xml"/>"#;
        let big = page(&"<p>word word word word word word word word</p>\n".repeat(40_000));
        let bytes = zip(&[
            ("mimetype", "application/epub+zip"),
            ("META-INF/container.xml", CONTAINER),
            (
                "OEBPS/content.opf",
                &opf("3.0", manifest, r#"<itemref idref="c1"/>"#),
            ),
            ("OEBPS/one.xhtml", &big),
        ]);
        let limits = Limits {
            part: 64 << 10,
            ..LIMITS
        };
        let book = render(Cursor::new(bytes), limits, 100).unwrap();
        assert!(book.report.cut() && book.reading.cut());
        let text = lines(&book.report).join("\n");
        assert!(
            text.contains("Only the start of the book was read"),
            "{text}"
        );
        assert!(text.contains("word word"));
    }

    #[test]
    fn what_is_not_an_epub_is_refused() {
        assert!(render(Cursor::new(b"not a zip".to_vec()), LIMITS, 80).is_err());
        let no_container = zip(&[("mimetype", "application/epub+zip")]);
        let err = render(Cursor::new(no_container), LIMITS, 80).err().unwrap();
        assert!(err.contains("container.xml"), "{err}");
        assert!(is_epub(std::path::Path::new("a/Book.EPUB")));
        assert!(!is_epub(std::path::Path::new("book.zip")));
    }

    #[test]
    fn paths_and_addresses() {
        assert_eq!(percent_decode("two%20b.xhtml"), "two b.xhtml");
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("%zz"), "%zz");
        assert_eq!(
            inside(&base("OEBPS/Text/a.xhtml"), "#n1"),
            Some(("OEBPS/Text/a.xhtml".into(), Some("n1".into())))
        );
        assert_eq!(
            inside(&base("OEBPS/Text/a.xhtml"), "../b.xhtml#x"),
            Some(("OEBPS/b.xhtml".into(), Some("x".into())))
        );
        assert_eq!(inside(&base("OEBPS/a.xhtml"), "../../../x"), None);
        assert!(external("HTTPS://a") && external("//cdn") && !external("a.xhtml"));
        assert_eq!(collapse("  a \n\t b  "), " a b ");
        assert_eq!(
            css_urls("a{b:url( \"http://x/y.png\" )} @import 'https://z/f.css'; c{url(local.png)}"),
            ["http://x/y.png", "https://z/f.css"]
        );
    }
}
