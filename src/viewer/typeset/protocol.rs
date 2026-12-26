//! The messages between the viewer and the process that lays out and draws
//! a book (`xy --book-worker`), in the frames of the PDF's process
//! ([`crate::viewer::pdf::protocol`]). What the process answers comes from
//! a hostile book: every count, number and size is checked when read.

use std::io;

use crate::viewer::pdf::protocol::{
    Fields, MAX_PIXELS, MAX_SIDE, Picture, Refusal, bad, put_f32, put_text,
};
use crate::viewer::pdf::text::{MAX_CHARS, PageText};

/// The largest book read: as for a PDF.
pub const MAX_FILE: u64 = crate::viewer::pdf::protocol::MAX_FILE;
/// The memory of the process: as for a PDF.
pub const MAX_MEMORY: u64 = crate::viewer::pdf::protocol::MAX_MEMORY;
/// The most pages of a book told about.
pub const MAX_PAGES: usize = 200_000;
/// The most chapters, and entries of the contents.
pub const MAX_CHAPTERS: usize = 10_000;
pub const MAX_ENTRIES: usize = 10_000;
const MAX_TITLE_BYTES: usize = 4 * 256;
/// The largest font file the viewer sends of those the person chose
/// (`book_fonts`): as for a font of the book.
pub const MAX_FACE: usize = super::fonts::MAX_FONT;
/// The most families the person may choose among, besides the book's own
/// fonts and Noto Serif.
pub const MAX_FAMILIES: usize = 16;
/// The largest request: a font file the person chose.
pub const MAX_REQUEST: u32 = (MAX_FALLBACK + 64) as u32;
/// The largest font of the system sent for a script the others lack.
pub const MAX_FALLBACK: usize = super::fonts::MAX_FALLBACK;
/// The most letters with no font the process names in one answer.
pub const MAX_MISSING: usize = 64;
/// The most bytes of that answer.
pub const MAX_MISSING_REPLY: u32 = (16 + MAX_MISSING * 4) as u32;
/// The largest answer to `Open`.
pub const MAX_OPENED: u32 = (16 + MAX_ENTRIES * (1 + 4 + MAX_TITLE_BYTES + 5)) as u32;
/// The largest answer to `Typeset`: a chapter and a place for each page,
/// and a page for each entry of the contents.
pub const MAX_TYPESET: u32 = (16 + MAX_PAGES * 8 + MAX_ENTRIES * 5) as u32;

/// The page and the type a book is laid out in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Page {
    /// The page, in pixels.
    pub width: u32,
    pub height: u32,
    /// The margin on each side, and the size of the text, in pixels.
    pub margin: f32,
    pub size: f32,
    pub justify: bool,
    /// The paragraphs a conversion cut joined.
    pub join: bool,
    /// The font of the text: [`Font::BOOK`], [`Font::SERIF`], or a family
    /// the person chose.
    pub font: Font,
}

/// The font the text of a book is set in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Font(pub u8);

impl Font {
    /// The book's own fonts, and Noto Serif for what they leave out.
    pub const BOOK: Font = Font(0);
    /// Noto Serif for all of it.
    pub const SERIF: Font = Font(1);

    /// Family `n` of those the person chose.
    pub fn chosen(n: usize) -> Font {
        Font(2 + n.min(MAX_FAMILIES - 1) as u8)
    }

    /// The family of those the person chose, if it is one.
    pub fn family(self) -> Option<usize> {
        (self.0 >= 2).then(|| usize::from(self.0 - 2))
    }
}

impl Page {
    /// Whether a page of this size may be drawn.
    pub fn fits(&self) -> bool {
        self.width > 0
            && self.height > 0
            && self.width <= MAX_SIDE
            && self.height <= MAX_SIDE
            && u64::from(self.width) * u64::from(self.height) <= MAX_PIXELS
            && self.margin.is_finite()
            && self.size.is_finite()
            && self.margin >= 0.0
            && self.size > 0.0
    }
}

/// What the viewer asks.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    /// Read the book: `Opened` or `Failed`.
    Open,
    /// Lay the whole book out in pages of this size: `Typeset` or `Failed`.
    Typeset(Page),
    /// Draw a page of the book as last laid out: `Picture` or `Failed`.
    Render { page: u32 },
    /// The text of a page as last laid out, for the search: `Text` or
    /// `Failed`.
    Text { page: u32 },
    /// The links on a page as last laid out: `Links` or `Failed`.
    Links { page: u32 },
    /// A font file of family `family` of those the person chose, read by
    /// the viewer and never looked into there: `Faced` or `Failed`.
    Face { family: u8, data: Vec<u8> },
    /// The letters of the book no font registered has a glyph for, the most
    /// used first: `Missing` or `Failed`.
    Missing,
    /// A font file of the system for such letters, read by the viewer and
    /// never looked into there: `Faced` (whether it serves a script) or
    /// `Failed`.
    Fallback { data: Vec<u8> },
}

/// A link on a page: its box (from 0 to 1 of the page), its text (at most
/// [`MAX_LABEL`] characters), whether it calls a note, and where it leads.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub area: (f32, f32, f32, f32),
    pub label: String,
    pub call: bool,
    pub to: Target,
}

/// The most characters of the text of a link sent.
pub const MAX_LABEL: usize = 64;

#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    /// A place of the book: its part and its fragment, and the page (from
    /// 0) it is on, when the book was laid out with it.
    Place {
        part: String,
        fragment: Option<String>,
        page: Option<u32>,
    },
    /// An address outside the book: shown, never opened.
    Uri(String),
}

/// The most links of a page, and the longest address of one.
pub const MAX_LINKS: usize = 4096;
pub const MAX_ADDRESS: usize = 2048;
/// The ceiling on the answer of the links of a page.
pub const MAX_LINKS_REPLY: u32 =
    (16 + MAX_LINKS * (16 + 2 + 3 * (4 + MAX_ADDRESS) + 5 + 4 + MAX_LABEL * 4)) as u32;

/// An entry of the contents.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// 1 at the top.
    pub level: u8,
    pub title: String,
    /// The chapter it leads to (from 0), if one.
    pub chapter: Option<u32>,
}

/// The book, as opened.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Opened {
    pub chapters: u32,
    pub toc: Vec<Entry>,
    /// How many faces of the book's own fonts were registered.
    pub faces: u32,
    /// How the process is shut in.
    pub shut: crate::viewer::worker::sandbox::Shut,
}

/// Where a page starts: its chapter, and how far into the text of the
/// chapter, from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Start {
    pub chapter: u32,
    pub at: f32,
}

/// The book laid out: where each page starts, and the page each entry of
/// the contents leads to (in the order of [`Opened::toc`]), if to one.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LaidOut {
    pub starts: Vec<Start>,
    pub toc: Vec<Option<u32>>,
}

/// What the process answers.
#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    Opened(Opened),
    Typeset(LaidOut),
    Picture(Picture),
    Text(PageText),
    Links(Vec<Link>),
    /// Whether the font file was one that can be read.
    Faced(bool),
    /// Letters of the book with no font, the most used first.
    Missing(Vec<char>),
    Failed(Refusal),
}

const OPEN: u8 = 1;
const TYPESET: u8 = 2;
const RENDER: u8 = 3;
const TEXT: u8 = 4;
const LINKS: u8 = 5;
const FACE: u8 = 6;
const MISSING: u8 = 7;
const FALLBACK: u8 = 8;
const OPENED: u8 = 1;
const LAID: u8 = 2;
const PICTURE: u8 = 3;
const FAILED: u8 = 4;
const TEXTED: u8 = 5;
const LINKED: u8 = 6;
const FACED: u8 = 7;
const MISSED: u8 = 8;

impl Request {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match self {
            Request::Open => out.push(OPEN),
            Request::Typeset(p) => {
                out.push(TYPESET);
                out.extend_from_slice(&p.width.to_le_bytes());
                out.extend_from_slice(&p.height.to_le_bytes());
                put_f32(&mut out, p.margin);
                put_f32(&mut out, p.size);
                out.push(u8::from(p.justify) | (u8::from(p.join) << 1));
                out.push(p.font.0);
            }
            Request::Render { page } => {
                out.push(RENDER);
                out.extend_from_slice(&page.to_le_bytes());
            }
            Request::Text { page } => {
                out.push(TEXT);
                out.extend_from_slice(&page.to_le_bytes());
            }
            Request::Links { page } => {
                out.push(LINKS);
                out.extend_from_slice(&page.to_le_bytes());
            }
            Request::Face { family, data } => {
                out.reserve(6 + data.len());
                out.push(FACE);
                out.push(*family);
                out.extend_from_slice(&(data.len() as u32).to_le_bytes());
                out.extend_from_slice(data);
            }
            Request::Missing => out.push(MISSING),
            Request::Fallback { data } => {
                out.reserve(5 + data.len());
                out.push(FALLBACK);
                out.extend_from_slice(&(data.len() as u32).to_le_bytes());
                out.extend_from_slice(data);
            }
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> io::Result<Request> {
        let mut f = Fields::new(bytes);
        let request = match f.u8()? {
            OPEN => Request::Open,
            TYPESET => {
                let (width, height, margin, size) = (f.u32()?, f.u32()?, f.f32()?, f.f32()?);
                let flags = f.u8()?;
                if flags > 3 {
                    return Err(bad("page flags"));
                }
                let font = Font(f.u8()?);
                if font.family().is_some_and(|n| n >= MAX_FAMILIES) {
                    return Err(bad("font"));
                }
                let page = Page {
                    width,
                    height,
                    margin,
                    size,
                    justify: flags & 1 != 0,
                    join: flags & 2 != 0,
                    font,
                };
                if !page.fits() {
                    return Err(bad("page size"));
                }
                Request::Typeset(page)
            }
            RENDER => Request::Render { page: f.u32()? },
            TEXT => Request::Text { page: f.u32()? },
            LINKS => Request::Links { page: f.u32()? },
            FACE => {
                let family = f.u8()?;
                if usize::from(family) >= MAX_FAMILIES {
                    return Err(bad("family"));
                }
                let len = f.u32()? as usize;
                if len > MAX_FACE {
                    return Err(bad("face"));
                }
                Request::Face {
                    family,
                    data: f.take(len)?.to_vec(),
                }
            }
            MISSING => Request::Missing,
            FALLBACK => {
                let len = f.u32()? as usize;
                if len > MAX_FALLBACK {
                    return Err(bad("fallback"));
                }
                Request::Fallback {
                    data: f.take(len)?.to_vec(),
                }
            }
            _ => return Err(bad("unknown request")),
        };
        f.end()?;
        Ok(request)
    }
}

impl Reply {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match self {
            Reply::Opened(o) => {
                out.push(OPENED);
                out.extend_from_slice(&o.chapters.to_le_bytes());
                out.extend_from_slice(&o.faces.to_le_bytes());
                out.push(o.shut.landlock.unwrap_or(0));
                out.push(u8::from(o.shut.seccomp));
                out.extend_from_slice(&(o.toc.len() as u32).to_le_bytes());
                for e in &o.toc {
                    out.push(e.level);
                    put_text(&mut out, &e.title);
                    match e.chapter {
                        Some(c) => {
                            out.push(1);
                            out.extend_from_slice(&c.to_le_bytes());
                        }
                        None => out.push(0),
                    }
                }
            }
            Reply::Typeset(laid) => {
                out.push(LAID);
                out.extend_from_slice(&(laid.starts.len() as u32).to_le_bytes());
                for s in &laid.starts {
                    out.extend_from_slice(&s.chapter.to_le_bytes());
                    put_f32(&mut out, s.at);
                }
                out.extend_from_slice(&(laid.toc.len() as u32).to_le_bytes());
                for page in &laid.toc {
                    match page {
                        Some(p) => {
                            out.push(1);
                            out.extend_from_slice(&p.to_le_bytes());
                        }
                        None => out.push(0),
                    }
                }
            }
            Reply::Picture(p) => {
                out.reserve(9 + p.rgba.len());
                out.push(PICTURE);
                out.extend_from_slice(&p.width.to_le_bytes());
                out.extend_from_slice(&p.height.to_le_bytes());
                out.extend_from_slice(&p.rgba);
            }
            Reply::Text(t) => {
                out.push(TEXTED);
                put_text(&mut out, &t.text);
                out.extend_from_slice(&(t.boxes.len() as u32).to_le_bytes());
                for b in &t.boxes {
                    for v in [b.0, b.1, b.2, b.3] {
                        put_f32(&mut out, v);
                    }
                }
            }
            Reply::Links(links) => {
                out.push(LINKED);
                out.extend_from_slice(&(links.len() as u32).to_le_bytes());
                for l in links {
                    for v in [l.area.0, l.area.1, l.area.2, l.area.3] {
                        put_f32(&mut out, v);
                    }
                    put_text(&mut out, &l.label);
                    out.push(u8::from(l.call));
                    match &l.to {
                        Target::Place {
                            part,
                            fragment,
                            page,
                        } => {
                            out.push(1);
                            put_text(&mut out, part);
                            match fragment {
                                Some(f) => {
                                    out.push(1);
                                    put_text(&mut out, f);
                                }
                                None => out.push(0),
                            }
                            match page {
                                Some(p) => {
                                    out.push(1);
                                    out.extend_from_slice(&p.to_le_bytes());
                                }
                                None => out.push(0),
                            }
                        }
                        Target::Uri(uri) => {
                            out.push(2);
                            put_text(&mut out, uri);
                        }
                    }
                }
            }
            Reply::Faced(read) => {
                out.push(FACED);
                out.push(u8::from(*read));
            }
            Reply::Missing(letters) => {
                out.push(MISSED);
                out.extend_from_slice(&(letters.len() as u32).to_le_bytes());
                for c in letters {
                    out.extend_from_slice(&u32::from(*c).to_le_bytes());
                }
            }
            Reply::Failed(r) => {
                out.push(FAILED);
                out.push(r.code());
            }
        }
        out
    }

    /// Reads an answer. A picture must be of `size`, the page asked for.
    pub fn decode(bytes: &[u8], size: Option<(u32, u32)>) -> io::Result<Reply> {
        let mut f = Fields::new(bytes);
        let reply = match f.u8()? {
            OPENED => {
                let chapters = f.u32()?;
                if chapters as usize > MAX_CHAPTERS {
                    return Err(bad("chapters"));
                }
                let faces = f.u32()?;
                let landlock = f.u8()?;
                let seccomp = f.u8()? != 0;
                let n = f.count(MAX_ENTRIES, 1 + 4 + 1)?;
                let mut toc = Vec::with_capacity(n);
                for _ in 0..n {
                    let level = f.u8()?;
                    let title = f.text(MAX_TITLE_BYTES)?;
                    let chapter = match f.u8()? {
                        0 => None,
                        1 => Some(f.u32()?).filter(|c| *c < chapters),
                        _ => return Err(bad("chapter")),
                    };
                    toc.push(Entry {
                        level,
                        title,
                        chapter,
                    });
                }
                Reply::Opened(Opened {
                    chapters,
                    toc,
                    faces,
                    shut: crate::viewer::worker::sandbox::Shut {
                        landlock: (landlock != 0).then_some(landlock),
                        seccomp,
                    },
                })
            }
            LAID => {
                let n = f.count(MAX_PAGES, 8)?;
                let mut starts = Vec::with_capacity(n);
                for _ in 0..n {
                    let chapter = f.u32()?;
                    let at = f.f32()?;
                    if chapter as usize >= MAX_CHAPTERS || !(0.0..=1.0).contains(&at) {
                        return Err(bad("page start"));
                    }
                    starts.push(Start { chapter, at });
                }
                // An entry of the contents leading past the last page goes
                // nowhere.
                let entries = f.count(MAX_ENTRIES, 1)?;
                let mut toc = Vec::with_capacity(entries);
                for _ in 0..entries {
                    toc.push(match f.u8()? {
                        0 => None,
                        1 => Some(f.u32()?).filter(|p| (*p as usize) < n),
                        _ => return Err(bad("page of the contents")),
                    });
                }
                Reply::Typeset(LaidOut { starts, toc })
            }
            PICTURE => {
                let width = f.u32()?;
                let height = f.u32()?;
                if Some((width, height)) != size
                    || f.bytes.len() as u64 != u64::from(width) * u64::from(height) * 4
                {
                    return Err(bad("picture size"));
                }
                let rgba = f.take(f.bytes.len())?.to_vec();
                Reply::Picture(Picture {
                    width,
                    height,
                    rgba,
                })
            }
            TEXTED => {
                let text = f.text(MAX_CHARS * 4)?;
                let n = f.count(MAX_CHARS, 16)?;
                if n != text.chars().count() {
                    return Err(bad("a box for each character"));
                }
                let mut boxes = Vec::with_capacity(n);
                for _ in 0..n {
                    boxes.push((f.share()?, f.share()?, f.share()?, f.share()?));
                }
                Reply::Text(PageText { text, boxes })
            }
            LINKED => {
                let n = f.count(MAX_LINKS, 16 + 2 + 4)?;
                let mut links = Vec::with_capacity(n);
                for _ in 0..n {
                    let area = (f.share()?, f.share()?, f.share()?, f.share()?);
                    let label = f.text(MAX_LABEL * 4)?;
                    let call = match f.u8()? {
                        0 => false,
                        1 => true,
                        _ => return Err(bad("call")),
                    };
                    let to = match f.u8()? {
                        1 => {
                            let part = f.text(MAX_ADDRESS)?;
                            let fragment = match f.u8()? {
                                0 => None,
                                1 => Some(f.text(MAX_ADDRESS)?),
                                _ => return Err(bad("fragment")),
                            };
                            let page = match f.u8()? {
                                0 => None,
                                1 => Some(f.u32()?).filter(|p| (*p as usize) < MAX_PAGES),
                                _ => return Err(bad("page")),
                            };
                            Target::Place {
                                part,
                                fragment,
                                page,
                            }
                        }
                        2 => Target::Uri(f.text(MAX_ADDRESS)?),
                        _ => return Err(bad("link")),
                    };
                    links.push(Link {
                        area,
                        label,
                        call,
                        to,
                    });
                }
                Reply::Links(links)
            }
            FACED => Reply::Faced(match f.u8()? {
                0 => false,
                1 => true,
                _ => return Err(bad("faced")),
            }),
            MISSED => {
                let n = f.count(MAX_MISSING, 4)?;
                let mut letters = Vec::with_capacity(n);
                for _ in 0..n {
                    letters.push(char::from_u32(f.u32()?).ok_or_else(|| bad("letter"))?);
                }
                Reply::Missing(letters)
            }
            FAILED => {
                Reply::Failed(Refusal::from_code(f.u8()?).ok_or_else(|| bad("unknown refusal"))?)
            }
            _ => return Err(bad("unknown reply")),
        };
        f.end()?;
        Ok(reply)
    }
}

/// The ceiling on the answer to a drawing of `page`.
pub fn picture_limit(page: (u32, u32)) -> u32 {
    let pixels = (u64::from(page.0) * u64::from(page.1)).min(MAX_PIXELS);
    u32::try_from(16 + pixels * 4).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page() -> Page {
        Page {
            width: 600,
            height: 800,
            margin: 40.0,
            size: 20.0,
            justify: true,
            join: true,
            font: Font::chosen(3),
        }
    }

    #[test]
    fn requests_go_and_come_back_the_same() {
        for r in [
            Request::Open,
            Request::Typeset(page()),
            Request::Render { page: 7 },
            Request::Text { page: 3 },
            Request::Links { page: 4 },
            Request::Face {
                family: 2,
                data: b"OTTO and the rest".to_vec(),
            },
            Request::Missing,
            Request::Fallback {
                data: b"ttcf and the rest".to_vec(),
            },
        ] {
            assert_eq!(Request::decode(&r.encode()).unwrap(), r);
        }
    }

    #[test]
    fn a_fallback_too_large_and_a_letter_that_is_none_are_refused() {
        // The length a fallback says, over the ceiling, with no bytes sent.
        let mut large = vec![FALLBACK];
        large.extend_from_slice(&(MAX_FALLBACK as u32 + 1).to_le_bytes());
        assert!(Request::decode(&large).is_err());
        // A surrogate is no letter; more letters than the ceiling are too many.
        let mut surrogate = vec![MISSED];
        surrogate.extend_from_slice(&1u32.to_le_bytes());
        surrogate.extend_from_slice(&0xD800u32.to_le_bytes());
        assert!(Reply::decode(&surrogate, None).is_err());
        let many = Reply::Missing(vec!['x'; MAX_MISSING + 1]).encode();
        assert!(Reply::decode(&many, None).is_err());
        assert!(Reply::decode(&Reply::Missing(vec!['x'; MAX_MISSING]).encode(), None).is_ok());
    }

    #[test]
    fn a_page_too_large_or_absurd_is_refused() {
        for bad in [
            Page { width: 0, ..page() },
            Page {
                width: 70_000,
                ..page()
            },
            Page {
                width: 6000,
                height: 6000,
                ..page()
            },
            Page {
                size: f32::NAN,
                ..page()
            },
            Page {
                margin: -1.0,
                ..page()
            },
            Page {
                font: Font(2 + MAX_FAMILIES as u8),
                ..page()
            },
        ] {
            assert!(Request::decode(&Request::Typeset(bad).encode()).is_err());
        }
    }

    #[test]
    fn replies_go_and_come_back_the_same() {
        let opened = Reply::Opened(Opened {
            chapters: 3,
            toc: vec![
                Entry {
                    level: 1,
                    title: "Um".into(),
                    chapter: Some(0),
                },
                Entry {
                    level: 2,
                    title: "Dois".into(),
                    chapter: None,
                },
            ],
            faces: 2,
            shut: Default::default(),
        });
        let laid = Reply::Typeset(LaidOut {
            starts: vec![
                Start {
                    chapter: 0,
                    at: 0.0,
                },
                Start {
                    chapter: 0,
                    at: 0.5,
                },
            ],
            toc: vec![Some(1), None, Some(0)],
        });
        let picture = Reply::Picture(Picture {
            width: 2,
            height: 1,
            rgba: vec![255; 8],
        });
        let failed = Reply::Failed(Refusal::NoPage);
        for r in [
            opened,
            laid,
            failed,
            Reply::Faced(true),
            Reply::Faced(false),
            Reply::Missing(vec!['क', '中', '\u{10FFFF}']),
            Reply::Missing(Vec::new()),
        ] {
            assert_eq!(Reply::decode(&r.encode(), None).unwrap(), r);
        }
        assert_eq!(
            Reply::decode(&picture.encode(), Some((2, 1))).unwrap(),
            picture
        );
    }

    #[test]
    fn answers_that_lie_are_refused() {
        // A picture of another size than the page asked for.
        let picture = Reply::Picture(Picture {
            width: 2,
            height: 1,
            rgba: vec![255; 8],
        });
        assert!(Reply::decode(&picture.encode(), Some((1, 2))).is_err());
        assert!(Reply::decode(&picture.encode(), None).is_err());
        // A place outside the chapter.
        let far = Reply::Typeset(LaidOut {
            starts: vec![Start {
                chapter: 0,
                at: 2.0,
            }],
            toc: Vec::new(),
        });
        assert!(Reply::decode(&far.encode(), None).is_err());
        // A contents entry leading past the last page goes nowhere.
        let past = Reply::Typeset(LaidOut {
            starts: vec![Start {
                chapter: 0,
                at: 0.0,
            }],
            toc: vec![Some(0), Some(1)],
        });
        let Reply::Typeset(laid) = Reply::decode(&past.encode(), None).unwrap() else {
            panic!()
        };
        assert_eq!(laid.toc, [Some(0), None]);
        // A count of pages the bytes cannot hold.
        let mut lying = vec![LAID];
        lying.extend_from_slice(&1000u32.to_le_bytes());
        assert!(Reply::decode(&lying, None).is_err());
        // Bytes after the message.
        let mut long = Reply::Failed(Refusal::NoPage).encode();
        long.push(0);
        assert!(Reply::decode(&long, None).is_err());
        // A contents entry leading past the last chapter goes nowhere.
        let opened = Reply::Opened(Opened {
            chapters: 1,
            toc: vec![Entry {
                level: 1,
                title: "x".into(),
                chapter: Some(5),
            }],
            ..Default::default()
        });
        let Reply::Opened(o) = Reply::decode(&opened.encode(), None).unwrap() else {
            panic!()
        };
        assert_eq!(o.toc[0].chapter, None);
    }
}
