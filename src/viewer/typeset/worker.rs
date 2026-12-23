//! The process that lays out and draws a book: `xy --book-worker MEMORY
//! PATH [free]`, as the PDF's (`crate::viewer::pdf::worker`). It puts the
//! ceiling on its own memory, opens the file, shuts itself in
//! (`crate::viewer::worker::sandbox`) before reading a byte of it, then
//! answers the requests on stdin, one at a time, on stdout. The whole book
//! is read into memory: the ZIP, its XHTML, its CSS and its fonts are only
//! ever read from there.

use std::fs::File;
use std::io::{self, BufWriter, Cursor, Read, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

use super::book::Book;
use super::fonts::Fonts;
use super::layout::{Settings, Typeset};
use super::protocol::{
    Entry, LaidOut, MAX_CHAPTERS, MAX_ENTRIES, MAX_FILE, MAX_PAGES, MAX_REQUEST, Opened, Page,
    Reply, Request, Start,
};
use crate::viewer::epub::Limits;
use crate::viewer::pdf::protocol::{Picture, Refusal};
use crate::viewer::worker::frames::{read_frame, write_frame};
use crate::viewer::worker::limits;
use crate::viewer::worker::sandbox::{self, Calls, Shut};

/// The argument that starts this process.
pub const ARG: &str = "--book-worker";

/// The limits of the book read: those of the measure of the prototype,
/// over what the viewer reads as text, since this process is shut in.
const LIMITS: Limits = Limits {
    part: 64 << 20,
    total: 256 << 20,
    time: Duration::from_secs(30),
    budget: 256 << 20,
};

/// The time the whole book has to be laid out: past it, the chapters left
/// are laid out with Xylem's own sheet alone (see `css::styles`).
const TYPESET_TIME: Duration = Duration::from_secs(20);

/// The book opened before the process is shut in, and its size then.
type Source = Result<(File, u64), Refusal>;

/// The book, read, and as last laid out.
struct Read_ {
    fonts: Fonts,
    book: Book,
    chapters: Vec<Typeset>,
    /// Each page of the book: its chapter and its page in it.
    pages: Vec<(usize, usize)>,
    /// The page each id of the book is on, by its part and id; and the first
    /// page of each chapter, by its part.
    ids: std::collections::HashMap<(String, String), u32>,
    firsts: std::collections::HashMap<String, u32>,
    /// Images decoded at the size they show at, by address and size.
    pictures: Pictures,
    /// The letters of the book outside ASCII, the most used first; counted
    /// when first asked for.
    letters: Option<Vec<char>>,
}

/// The most different letters of a book looked for in its fonts.
const MAX_LETTERS: usize = 100_000;

/// The letters of the chapters outside ASCII, the most used first: what a
/// font may be missing. Left out: white space, controls, and the characters
/// that only say how others join or which way they run, which no font needs
/// a glyph for.
fn letters(chapters: &[(String, String)]) -> Vec<char> {
    let mut counts: std::collections::HashMap<char, u32> = std::collections::HashMap::new();
    for (_, xhtml) in chapters {
        for c in xhtml.chars() {
            let unseen = matches!(c,
                '\u{AD}' | '\u{200B}'..='\u{200F}' | '\u{2028}'..='\u{202E}'
                | '\u{2060}'..='\u{206F}' | '\u{FE00}'..='\u{FE0F}' | '\u{FEFF}'
                | '\u{FFF9}'..='\u{FFFD}');
            if c.is_ascii() || c.is_whitespace() || c.is_control() || unseen {
                continue;
            }
            if counts.len() < MAX_LETTERS || counts.contains_key(&c) {
                *counts.entry(c).or_default() += 1;
            }
        }
    }
    let mut letters: Vec<(char, u32)> = counts.into_iter().collect();
    letters.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    letters.into_iter().map(|(c, _)| c).collect()
}

/// The images of the book decoded at the size of a page, kept within
/// [`KEPT_PICTURES`] bytes: a page turned back to is drawn without decoding
/// them again.
#[derive(Default)]
struct Pictures {
    kept: std::collections::HashMap<(String, (u32, u32)), Vec<u8>>,
    bytes: usize,
}

/// The most bytes of images kept decoded.
const KEPT_PICTURES: usize = 256 << 20;

/// What an image of the book may be: as with V, at most 64 million pixels and
/// 512 MiB for its decoder.
const PICTURE_LIMITS: crate::viewer::image::Limits = crate::viewer::image::VIEW;

impl Pictures {
    /// The image at `path` of `book` at `size`, RGBA.
    fn get(&mut self, book: &Book, path: &str, size: (u32, u32)) -> Option<Vec<u8>> {
        let key = (path.to_string(), size);
        if let Some(pixels) = self.kept.get(&key) {
            return Some(pixels.clone());
        }
        let bytes = book.images.get(path)?;
        let limits = crate::viewer::image::Limits {
            keep: size.0.max(size.1).max(1),
            ..PICTURE_LIMITS
        };
        let (_, picture) = crate::viewer::image::decode(bytes, limits).ok()?;
        let pixels = picture.scaled(size.0, size.1);
        if self.bytes + pixels.len() > KEPT_PICTURES {
            self.kept.clear();
            self.bytes = 0;
        }
        self.bytes += pixels.len();
        self.kept.insert(key, pixels.clone());
        Some(pixels)
    }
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
    let free = args
        .next()
        .is_some_and(|a| a == crate::viewer::worker::FREE);
    limits::apply(memory);
    std::panic::set_hook(Box::new(|info| {
        let _ = writeln!(io::stderr(), "{info}");
    }));
    let source = open_file(std::path::Path::new(&path));
    let shut = if free {
        Shut::default()
    } else {
        sandbox::shut_in(source.as_ref().ok().map(|(f, _)| f), Calls::Stream)
    };
    serve(
        Some((source, shut)),
        &mut io::stdin().lock(),
        &mut BufWriter::new(io::stdout().lock()),
    );
    0
}

/// Answers requests until the input ends or the output breaks.
fn serve(mut source: Option<(Source, Shut)>, input: &mut impl Read, output: &mut impl Write) {
    let mut read: Option<Read_> = None;
    while let Ok(Some(frame)) = read_frame(input, MAX_REQUEST) {
        let reply = match Request::decode(&frame) {
            Ok(request) => {
                catch_unwind(AssertUnwindSafe(|| answer(&mut source, &mut read, request)))
                    .unwrap_or(Reply::Failed(Refusal::Panic))
            }
            Err(_) => Reply::Failed(Refusal::BadRequest),
        };
        if write_frame(output, &reply.encode()).is_err() {
            return;
        }
    }
}

fn answer(
    source: &mut Option<(Source, Shut)>,
    read: &mut Option<Read_>,
    request: Request,
) -> Reply {
    match request {
        Request::Open => {
            let Some((file, shut)) = source.take() else {
                return Reply::Failed(Refusal::BadRequest);
            };
            match open(file, shut) {
                Ok((now, opened)) => {
                    *read = Some(now);
                    Reply::Opened(opened)
                }
                Err(refusal) => Reply::Failed(refusal),
            }
        }
        Request::Typeset(page) => match read {
            Some(r) => match typeset(r, page) {
                Ok(laid) => Reply::Typeset(laid),
                Err(refusal) => Reply::Failed(refusal),
            },
            None => Reply::Failed(Refusal::BadRequest),
        },
        Request::Text { page } => match read {
            Some(r) => match r.pages.get(page as usize) {
                Some(&(c, p)) => match super::draw::page_text(&r.chapters[c], p) {
                    Some(text) => Reply::Text(text),
                    None => Reply::Failed(Refusal::NoPage),
                },
                None => Reply::Failed(Refusal::NoPage),
            },
            None => Reply::Failed(Refusal::BadRequest),
        },
        Request::Links { page } => match read {
            Some(r) => match r.pages.get(page as usize) {
                Some(&(c, p)) => match links(r, c, p) {
                    Some(links) => Reply::Links(links),
                    None => Reply::Failed(Refusal::NoPage),
                },
                None => Reply::Failed(Refusal::NoPage),
            },
            None => Reply::Failed(Refusal::BadRequest),
        },
        Request::Face { family, data } => match read {
            Some(r) => Reply::Faced(r.fonts.register_chosen(&data, usize::from(family))),
            None => Reply::Failed(Refusal::BadRequest),
        },
        Request::Missing => match read {
            Some(r) => {
                let letters = r.letters.get_or_insert_with(|| letters(&r.book.chapters));
                Reply::Missing(r.fonts.missing(letters, super::protocol::MAX_MISSING))
            }
            None => Reply::Failed(Refusal::BadRequest),
        },
        Request::Fallback { data } => match read {
            Some(r) => Reply::Faced(r.fonts.register_fallback(&data)),
            None => Reply::Failed(Refusal::BadRequest),
        },
        Request::Render { page } => match read {
            Some(r) => match r.pages.get(page as usize) {
                Some(&(c, p)) => {
                    match super::draw::page_with(&r.chapters[c], p, &mut |path, size| {
                        r.pictures.get(&r.book, path, size)
                    }) {
                        Some(d) => Reply::Picture(Picture {
                            width: d.width,
                            height: d.height,
                            rgba: d.rgba,
                        }),
                        None => Reply::Failed(Refusal::TooLarge),
                    }
                }
                None => Reply::Failed(Refusal::NoPage),
            },
            None => Reply::Failed(Refusal::BadRequest),
        },
    }
}

/// Reads the book and registers its fonts.
fn open(source: Source, shut: Shut) -> Result<(Read_, Opened), Refusal> {
    let data = read_file(source)?;
    let pages = if crate::viewer::epub::mobi::starts_as_mobi(&data) {
        crate::viewer::epub::mobi::pages_source(&data, LIMITS)
    } else {
        crate::viewer::epub::pages_source(Cursor::new(data), LIMITS)
    }
    .map_err(|_| Refusal::Invalid)?;
    let mut fonts = Fonts::new();
    let book = Book::new(pages, &mut fonts);
    let chapters = book.chapters.len().min(MAX_CHAPTERS);
    let toc = book
        .toc
        .iter()
        .take(MAX_ENTRIES)
        .map(|(level, title, chapter, _)| Entry {
            level: (*level).clamp(1, 255) as u8,
            title: cut(title, 256),
            chapter: chapter
                .filter(|c| *c < chapters)
                .and_then(|c| u32::try_from(c).ok()),
        })
        .collect();
    let opened = Opened {
        chapters: chapters as u32,
        toc,
        faces: book.faces as u32,
        shut,
    };
    Ok((
        Read_ {
            fonts,
            book,
            chapters: Vec::new(),
            pages: Vec::new(),
            ids: std::collections::HashMap::new(),
            firsts: std::collections::HashMap::new(),
            pictures: Pictures::default(),
            letters: None,
        },
        opened,
    ))
}

/// Lays the whole book out in pages of `page`: where each page starts, and
/// the page each entry of the contents leads to.
///
/// An entry leads to the page of its fragment. The contents of a book often
/// outlive its anchors (a file split after they were written, a conversion
/// that dropped them), so an id that is not in the entry's part is looked
/// for in the other parts, and a page number of a book of scans (see
/// [`scanned_page`]) leads to the first image of that page; only then the
/// first page of the part, where every such entry would meet.
///
/// [`scanned_page`]: crate::viewer::epub::scanned_page
fn typeset(r: &mut Read_, page: Page) -> Result<LaidOut, Refusal> {
    use crate::viewer::epub::scanned_page;
    use std::collections::{HashMap, HashSet};
    // What the contents ask for: their fragments, and those that may be the
    // number of a scanned page.
    let wanted: HashSet<String> = r
        .book
        .toc
        .iter()
        .take(MAX_ENTRIES)
        .filter_map(|e| e.3.clone())
        .collect();
    let scans: HashSet<u32> = wanted.iter().filter_map(|f| f.parse().ok()).collect();
    let mut anywhere: HashMap<String, u32> = HashMap::new();
    let mut scanned: HashMap<u32, u32> = HashMap::new();
    let settings = Settings {
        width: page.width as f32,
        height: page.height as f32,
        margin: page.margin,
        size: page.size,
        justify: page.justify,
        join: page.join,
        font: page.font,
    };
    let deadline = Instant::now() + TYPESET_TIME;
    r.chapters.clear();
    r.pages.clear();
    r.ids.clear();
    r.firsts.clear();
    let mut starts = Vec::new();
    for c in 0..r.book.chapters.len().min(MAX_CHAPTERS) {
        let laid = r
            .book
            .chapter(c, &mut r.fonts, settings, deadline)
            .unwrap_or_else(|_| super::layout::typeset(&[], &mut r.fonts, settings));
        let first = r.pages.len() as u32;
        let part = r.book.chapters[c].0.clone();
        r.firsts.entry(part.clone()).or_insert(first);
        for (b, l) in laid.laid.iter().enumerate() {
            for (id, at) in &l.ids {
                if let Some(p) = laid.page_of(b, *at) {
                    let page = first.saturating_add(p as u32);
                    r.ids.entry((part.clone(), id.clone())).or_insert(page);
                    if wanted.contains(id) {
                        anywhere.entry(id.clone()).or_insert(page);
                    }
                }
            }
            if scans.is_empty() {
                continue;
            }
            let images = l.picture.iter().map(|p| &p.0).chain(&l.images);
            for n in images.filter_map(|address| scanned_page(address)) {
                if scans.contains(&n)
                    && !scanned.contains_key(&n)
                    && let Some(p) = laid.page_of(b, 0)
                {
                    scanned.insert(n, first.saturating_add(p as u32));
                }
            }
        }
        for (p, at) in laid.starts().into_iter().enumerate() {
            if r.pages.len() >= MAX_PAGES {
                break;
            }
            r.pages.push((c, p));
            starts.push(Start {
                chapter: c as u32,
                at: at.clamp(0.0, 1.0),
            });
        }
        r.chapters.push(laid);
    }
    let pages = starts.len() as u32;
    let toc = r
        .book
        .toc
        .iter()
        .take(MAX_ENTRIES)
        .map(|(_, _, chapter, fragment)| {
            let part = &r.book.chapters.get((*chapter)?)?.0;
            fragment
                .as_ref()
                .and_then(|f| {
                    r.ids
                        .get(&(part.clone(), f.clone()))
                        .or_else(|| anywhere.get(f))
                        .or_else(|| scanned.get(&f.parse::<u32>().ok()?))
                })
                .or_else(|| r.firsts.get(part))
                .copied()
                .filter(|p| *p < pages)
        })
        .collect();
    Ok(LaidOut { starts, toc })
}

/// The links on page `p` of chapter `c`, each led to its part, fragment and
/// page; an address outside the book is only said.
fn links(r: &Read_, c: usize, p: usize) -> Option<Vec<super::protocol::Link>> {
    use super::protocol::{Link, MAX_ADDRESS, MAX_LINKS, Target};
    let t = &r.chapters[c];
    let from = &r.book.chapters[c].0;
    let pages = r.pages.len() as u32;
    let found = super::draw::page_links(t, p)?;
    let out = found
        .into_iter()
        .take(MAX_LINKS)
        .filter_map(|(block, n, area)| {
            let link = t.laid.get(block)?.links.get(n)?;
            let href = link.href.trim();
            let outside =
                href.contains("://") || href.starts_with("mailto:") || href.starts_with("//");
            let to = if outside {
                Target::Uri(cut_bytes(href, MAX_ADDRESS))
            } else {
                let fragment = href
                    .split_once('#')
                    .map(|(_, f)| f.to_string())
                    .filter(|f| !f.is_empty());
                let part = if href.starts_with('#') {
                    from.clone()
                } else {
                    super::book::locate(from, href)?
                };
                let page = fragment
                    .as_ref()
                    .and_then(|f| r.ids.get(&(part.clone(), f.clone())))
                    .or_else(|| r.firsts.get(&part))
                    .copied()
                    .filter(|page| *page < pages);
                Target::Place {
                    part: cut_bytes(&part, MAX_ADDRESS),
                    fragment: fragment.map(|f| cut_bytes(&f, MAX_ADDRESS)),
                    page,
                }
            };
            let label = t.laid[block]
                .text
                .get(link.range.clone())
                .unwrap_or("")
                .chars()
                .filter(|c| *c != super::layout::SOFT_HYPHEN)
                .take(super::protocol::MAX_LABEL)
                .collect();
            Some(Link {
                area,
                label,
                call: link.call,
                to,
            })
        })
        .collect();
    Some(out)
}

/// `text` cut to at most `max` bytes, at a character boundary.
fn cut_bytes(text: &str, max: usize) -> String {
    let mut end = text.len().min(max);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_string()
}

/// `text` cut to `max` characters.
fn cut(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}

/// Opens the book and learns its size, before the process is shut in.
fn open_file(path: &std::path::Path) -> Source {
    let file = File::open(path).map_err(|_| Refusal::Unreadable)?;
    let declared = file.metadata().map_err(|_| Refusal::Unreadable)?.len();
    Ok((file, declared))
}

/// Reads the book opened, within `MAX_FILE`: only `read` on its descriptor.
fn read_file(source: Source) -> Result<Vec<u8>, Refusal> {
    let (file, declared) = source?;
    if declared > MAX_FILE {
        return Err(Refusal::TooBig);
    }
    let mut data = Vec::with_capacity(declared as usize);
    file.take(MAX_FILE + 1)
        .read_to_end(&mut data)
        .map_err(|_| Refusal::Unreadable)?;
    if data.len() as u64 > MAX_FILE {
        return Err(Refusal::TooBig);
    }
    Ok(data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_letters_of_a_book_are_counted_the_most_used_first() {
        let chapters = vec![
            (
                "a.xhtml".to_string(),
                "<p>कलम कल</p>\u{200F}\u{FEFF}".to_string(),
            ),
            ("b.xhtml".to_string(), "<p>ल é\u{A0}\u{AD}</p>".to_string()),
        ];
        // ASCII, white space and what only says how letters join are out;
        // ties go by the letter.
        assert_eq!(letters(&chapters), ['ल', 'क', 'é', 'म']);
        assert!(letters(&[]).is_empty());
    }

    #[test]
    fn a_book_with_every_letter_misses_none_and_a_fallback_that_is_no_font_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("b.epub");
        std::fs::write(&path, crate::viewer::epub::test_books::long_book()).unwrap();
        let fallback = Request::Fallback {
            data: b"not a font".to_vec(),
        };
        // Before the book is open there is nothing to ask of it.
        let replies = talk(&path, &[Request::Missing, fallback.clone()]);
        assert_eq!(
            replies,
            [
                Reply::Failed(Refusal::BadRequest),
                Reply::Failed(Refusal::BadRequest)
            ]
        );
        let replies = talk(&path, &[Request::Open, Request::Missing, fallback]);
        assert_eq!(
            replies[1..],
            [Reply::Missing(Vec::new()), Reply::Faced(false)]
        );
    }

    /// Talks to `serve` as the viewer would, through bytes.
    fn talk(book: &std::path::Path, requests: &[Request]) -> Vec<Reply> {
        let mut input = Vec::new();
        for r in requests {
            write_frame(&mut input, &r.encode()).unwrap();
        }
        let mut output = Vec::new();
        serve(
            Some((open_file(book), Shut::default())),
            &mut input.as_slice(),
            &mut output,
        );
        let mut replies = Vec::new();
        let mut out = output.as_slice();
        let mut size = None;
        for r in requests {
            let frame = read_frame(&mut out, u32::MAX).unwrap().unwrap();
            if let Request::Typeset(p) = r {
                size = Some((p.width, p.height));
            }
            replies.push(Reply::decode(&frame, size).unwrap());
        }
        replies
    }

    fn page() -> Page {
        Page {
            width: 400,
            height: 600,
            margin: 30.0,
            size: 18.0,
            justify: true,
            join: true,
            font: Default::default(),
        }
    }

    #[test]
    fn a_book_is_opened_laid_out_and_drawn() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("b.epub");
        std::fs::write(&path, crate::viewer::epub::test_books::long_book()).unwrap();
        let replies = talk(
            &path,
            &[
                Request::Open,
                Request::Typeset(page()),
                Request::Render { page: 0 },
                Request::Render { page: 1_000_000 },
                Request::Text { page: 1 },
                Request::Text { page: 1_000_000 },
            ],
        );
        let Reply::Opened(opened) = &replies[0] else {
            panic!("{:?}", replies[0])
        };
        assert!(opened.chapters >= 2);
        let Reply::Typeset(LaidOut { starts, .. }) = &replies[1] else {
            panic!("{:?}", replies[1])
        };
        assert!(starts.len() > 2, "{starts:?}");
        // In order: chapter by chapter, and forward within each.
        for w in starts.windows(2) {
            assert!(
                (w[0].chapter, w[0].at) < (w[1].chapter, w[1].at),
                "{starts:?}"
            );
        }
        assert_eq!(starts[0].at, 0.0);
        let Reply::Picture(p) = &replies[2] else {
            panic!("{:?}", replies[2])
        };
        assert_eq!((p.width, p.height), (400, 600));
        assert!(p.rgba.chunks(4).any(|px| px[0] < 128), "no ink");
        assert_eq!(replies[3], Reply::Failed(Refusal::NoPage));
        // The text of a page, a box for each character, as the viewer reads it.
        let Reply::Text(t) = &replies[4] else {
            panic!("{:?}", replies[4])
        };
        assert!(t.text.contains("of the chapter One"), "{}", t.text);
        assert_eq!(t.text.chars().count(), t.boxes.len());
        assert_eq!(replies[5], Reply::Failed(Refusal::NoPage));
    }

    #[test]
    fn a_mobipocket_book_is_laid_out_as_an_epub_is() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("b.mobi");
        std::fs::write(&path, crate::viewer::epub::mobi::test_books::book2()).unwrap();
        let replies = talk(
            &path,
            &[
                Request::Open,
                Request::Typeset(page()),
                Request::Render { page: 1 },
                Request::Text { page: 1 },
            ],
        );
        let Reply::Opened(opened) = &replies[0] else {
            panic!("{:?}", replies[0])
        };
        assert_eq!(opened.chapters, 4);
        let entries: Vec<(&str, Option<u32>)> = opened
            .toc
            .iter()
            .map(|e| (e.title.as_str(), e.chapter))
            .collect();
        assert_eq!(
            entries,
            [
                ("The First", Some(1)),
                ("The Second", Some(2)),
                ("Notes", Some(3))
            ]
        );
        let Reply::Typeset(LaidOut { starts, toc }) = &replies[1] else {
            panic!("{:?}", replies[1])
        };
        // A page for each chapter, and each entry on the page of its own.
        assert_eq!(starts.len(), 4, "{starts:?}");
        assert_eq!(toc, &[Some(1), Some(2), Some(3)]);
        let Reply::Picture(p) = &replies[2] else {
            panic!("{:?}", replies[2])
        };
        assert!(p.rgba.chunks(4).any(|px| px[0] < 128), "no ink");
        let Reply::Text(t) = &replies[3] else {
            panic!("{:?}", replies[3])
        };
        assert!(t.text.contains("Once upon a time & long ago"), "{}", t.text);
    }

    #[test]
    fn the_images_of_a_book_are_drawn_on_its_pages() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("b.epub");
        let red = crate::viewer::comic::tests::png(40, 30, [220, 0, 0]);
        let green = crate::viewer::comic::tests::png(8, 8, [0, 200, 0]);
        let blue = crate::viewer::comic::tests::png(16, 16, [0, 0, 220]);
        let book = crate::viewer::epub::test_books::picture_book(
            "<p>A red square:</p><img src=\"../Images/red.png\"/>\
             <img src=\"../Images/missing.png\"/><img src=\"https://example.com/x.png\"/>\
             <p>A green dot <img src=\"../Images/green.png\"/> in a line, \
             <img src=\"../Images/missing.png\"/> and none.</p>\
             <p><img style=\"float: left\" src=\"../Images/blue.png\"/>Words round a blue \
             square set to the left of them, words enough to go past it.</p>",
            &[
                ("OEBPS/Images/red.png", &red),
                ("OEBPS/Images/green.png", &green),
                ("OEBPS/Images/blue.png", &blue),
            ],
        );
        std::fs::write(&path, book).unwrap();
        let replies = talk(
            &path,
            &[
                Request::Open,
                Request::Typeset(page()),
                Request::Render { page: 0 },
            ],
        );
        let Reply::Picture(p) = &replies[2] else {
            panic!("{:?}", replies[2])
        };
        // 40 x 30 pixels at a type of 18: 45 x 34 pixels of red.
        let red = p
            .rgba
            .chunks(4)
            .filter(|px| px[0] > 180 && px[1] < 60 && px[2] < 60)
            .count();
        assert!((1300..1700).contains(&red), "{red} red pixels");
        // 8 x 8 in the line: 9 x 9 of green.
        let green = p
            .rgba
            .chunks(4)
            .filter(|px| px[0] < 60 && px[1] > 160 && px[2] < 60)
            .count();
        assert!((64..=100).contains(&green), "{green} green pixels");
        // 16 x 16 set to the left: 18 x 18 of blue.
        let blue = p
            .rgba
            .chunks(4)
            .filter(|px| px[0] < 60 && px[1] < 60 && px[2] > 180)
            .count();
        assert!((289..=361).contains(&blue), "{blue} blue pixels");
    }

    #[test]
    fn the_links_of_a_page_lead_to_their_notes_pages_and_addresses() {
        use super::super::protocol::{Link, Target};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("b.epub");
        let filler =
            "<p>Words to fill the page and push what follows to another one.</p>".repeat(60);
        let book = crate::viewer::epub::test_books::picture_book(
            &format!(
                "<p>A call<a epub:type=\"noteref\" href=\"#fn1\">1</a>, <a href=\"#far\">a link</a> \
                 and <a href=\"https://example.com/x\">out</a>.</p>{filler}<p id=\"far\">Far.</p>\
                 <aside epub:type=\"footnote\" id=\"fn1\"><p>The note.</p></aside>"
            ),
            &[],
        );
        std::fs::write(&path, book).unwrap();
        let replies = talk(
            &path,
            &[
                Request::Open,
                Request::Typeset(page()),
                Request::Links { page: 0 },
                Request::Links { page: 1_000_000 },
            ],
        );
        let Reply::Typeset(LaidOut { starts, .. }) = &replies[1] else {
            panic!("{:?}", replies[1])
        };
        let Reply::Links(links) = &replies[2] else {
            panic!("{:?}", replies[2])
        };
        let found: Vec<(&str, bool, &Target)> = links
            .iter()
            .map(
                |Link {
                     label, call, to, ..
                 }| (label.as_str(), *call, to),
            )
            .collect();
        let part = "OEBPS/Text/one.xhtml".to_string();
        assert_eq!(found.len(), 3, "{found:?}");
        assert_eq!(
            found[0],
            (
                "1",
                true,
                &Target::Place {
                    part: part.clone(),
                    fragment: Some("fn1".into()),
                    page: Some(0)
                }
            )
        );
        let Target::Place {
            page: Some(far), ..
        } = found[1].2
        else {
            panic!("{found:?}")
        };
        assert!(*far > 0 && (*far as usize) < starts.len(), "{far}");
        assert_eq!(found[2].2, &Target::Uri("https://example.com/x".into()));
        // Each box is on the page, one line high.
        for l in links {
            assert!(l.area.0 < l.area.2 && l.area.1 < l.area.3, "{l:?}");
            assert!(l.area.3 - l.area.1 < 0.1, "{l:?}");
        }
        assert_eq!(replies[3], Reply::Failed(Refusal::NoPage));
    }

    #[test]
    fn what_is_not_a_book_or_out_of_order_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("b.epub");
        std::fs::write(&path, b"not a zip at all").unwrap();
        let replies = talk(
            &path,
            &[Request::Typeset(page()), Request::Open, Request::Open],
        );
        assert_eq!(replies[0], Reply::Failed(Refusal::BadRequest));
        assert_eq!(replies[1], Reply::Failed(Refusal::Invalid));
        assert_eq!(replies[2], Reply::Failed(Refusal::BadRequest));
    }
}
