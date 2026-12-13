//! The messages between the viewer and the process that reads the PDF
//! (`xy --pdf-worker`). Each one is a frame: its length in four bytes
//! (little endian) and then its bytes. Both sides read a frame only up to a
//! ceiling given before reading it, and every number is checked when it is
//! read: what the process answers comes from a hostile file.

use std::io::{self, Read, Write};

/// The largest PDF read (decision 2 of docs/plans/viewer-pdf.md).
pub const MAX_FILE: u64 = 512 << 20;
/// The memory of the process (decision 2).
pub const MAX_MEMORY: u64 = 2 << 30;
/// The most pixels a page is drawn with, whatever the request asks.
pub const MAX_PIXELS: u64 = 24_000_000;
/// hayro draws on a canvas of at most `u16::MAX` pixels a side.
pub const MAX_SIDE: u32 = u16::MAX as u32;
/// The most pages told about; a PDF with more is refused.
pub const MAX_PAGES: usize = 1_000_000;
/// The largest scale a page is drawn at (72 points an inch, so 64 is 4608
/// dots an inch).
pub const MAX_SCALE: f32 = 64.0;
/// The largest request: a password and a few numbers.
pub const MAX_REQUEST: u32 = 64 << 10;
/// The largest answer to `open`: the size of each page, and the version.
pub const MAX_DOCUMENT: u32 = 64 + 8 * MAX_PAGES as u32;
/// The longest password (they are 127 bytes at most in PDF 2.0).
pub const MAX_PASSWORD: usize = 1024;

/// What the viewer asks.
#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    /// Read the file given on the command line, with this password (empty:
    /// none). Answered by `Opened` or `Failed`.
    Open { password: String },
    /// Answered by `Picture` or `Failed`.
    Render(Render),
    /// The contents and the labels of the pages: `Structure` or `Failed`.
    Structure,
    /// The links on a page: `Links` or `Failed`.
    Links { page: u32 },
    /// The text of a page: `Text` or `Failed`.
    Text { page: u32 },
    /// What the PDF says of itself, for the report: `Facts` or `Failed`.
    Facts,
}

/// Draw a page.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Render {
    /// From 0.
    pub page: u32,
    /// Pixels a point (1 is 72 dots an inch).
    pub scale: f32,
    /// Quarter turns clockwise, on top of the page's own `/Rotate`.
    pub turns: u8,
    /// Only this part of the page, in the pixels of the whole page at this
    /// scale and turned; `None`, the whole page.
    pub region: Option<Region>,
    /// The ceiling on the pixels drawn (`MAX_PIXELS` above it).
    pub max_pixels: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// What the process answers.
#[derive(Debug, Clone, PartialEq)]
pub enum Reply {
    Opened(Document),
    Picture(Picture),
    Structure {
        contents: Vec<Entry>,
        labels: Vec<String>,
    },
    Links(Vec<Link>),
    Text(super::text::PageText),
    Facts(Vec<(Fact, String)>),
    Failed(Refusal),
}

/// An item of the contents.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// 0 for the top level.
    pub depth: u8,
    pub title: String,
    /// The page it leads to (from 0), if it leads to one.
    pub page: Option<u32>,
    /// How far down that page, from 0 to 1, when the PDF says.
    pub down: Option<f32>,
}

/// A link on a page: where it is, from 0 to 1 on the page as drawn (with its
/// `/Rotate`, y down: left, top, right, bottom), and where it leads.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    pub area: (f32, f32, f32, f32),
    pub target: Target,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    /// A page of this PDF (from 0), and how far down it.
    Page { page: u32, down: Option<f32> },
    /// An address outside: shown, never opened.
    Uri(String),
    /// Any other action (`Launch`, `JavaScript`, `GoToR`...): its kind,
    /// shown, never done.
    Other(String),
}

/// The ceilings of what `Structure` and `Links` carry, checked when read.
pub const MAX_ENTRIES: usize = 10_000;
pub const MAX_LINKS: usize = 1000;
const MAX_TITLE_BYTES: usize = 4 * 256;
const MAX_LABEL_BYTES: usize = 4 * 64;
const MAX_URI_BYTES: usize = 4 * 2048;
/// The largest answer to `Structure` and to `Links`.
pub const MAX_STRUCTURE: u32 = 16 << 20;
/// The largest answer to `Text`: four bytes a character and sixteen of
/// its box, with room.
pub const MAX_TEXT: u32 = (super::text::MAX_CHARS as u32) * 24 + 64;

/// The PDF, as opened.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Document {
    /// `1.7`, `2.0`.
    pub version: String,
    /// The size of each page in points, with its `/Rotate` applied.
    pub pages: Vec<(f32, f32)>,
    /// How the pages go together, as `/PageLayout` says.
    pub layout: Layout,
    /// Read from right to left: `/ViewerPreferences /Direction /R2L`.
    pub rtl: bool,
    /// How the process is shut in (`super::sandbox`).
    pub shut: super::sandbox::Shut,
}

/// `/PageLayout` of the catalog: how the PDF asks to be shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Layout {
    /// It says nothing (or something unknown).
    #[default]
    Unsaid,
    SinglePage,
    OneColumn,
    TwoColumnLeft,
    TwoColumnRight,
    TwoPageLeft,
    TwoPageRight,
}

impl Layout {
    const ALL: [Layout; 7] = [
        Layout::Unsaid,
        Layout::SinglePage,
        Layout::OneColumn,
        Layout::TwoColumnLeft,
        Layout::TwoColumnRight,
        Layout::TwoPageLeft,
        Layout::TwoPageRight,
    ];

    /// The name in the PDF (empty: none said).
    pub fn name(self) -> &'static str {
        match self {
            Layout::Unsaid => "",
            Layout::SinglePage => "SinglePage",
            Layout::OneColumn => "OneColumn",
            Layout::TwoColumnLeft => "TwoColumnLeft",
            Layout::TwoColumnRight => "TwoColumnRight",
            Layout::TwoPageLeft => "TwoPageLeft",
            Layout::TwoPageRight => "TwoPageRight",
        }
    }

    pub fn from_name(name: &[u8]) -> Layout {
        Layout::ALL
            .into_iter()
            .find(|l| l.name().as_bytes() == name && !name.is_empty())
            .unwrap_or_default()
    }

    /// Whether the first page is alone when two show side by side: as in a
    /// printed book, unless the PDF pairs them from the first (the `Left`
    /// layouts, the odd pages on the left).
    pub fn cover_alone(self) -> bool {
        !matches!(self, Layout::TwoColumnLeft | Layout::TwoPageLeft)
    }

    fn code(self) -> u8 {
        Layout::ALL.iter().position(|&l| l == self).unwrap_or(0) as u8
    }

    fn from_code(code: u8) -> Option<Layout> {
        Layout::ALL.get(usize::from(code)).copied()
    }
}

/// What a fact of the report is about; its text comes with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fact {
    Title,
    Author,
    Subject,
    Keywords,
    Creator,
    Producer,
    Created,
    Modified,
    /// How it is encrypted.
    Encryption,
    /// What its owner does not allow (printing, copying...).
    Restricted,
    /// Where it has JavaScript.
    JavaScript,
    /// An action that starts a program (`/Launch`).
    Launch,
    /// A file inside it: its name and the size it declares.
    Attached,
    /// Its form: `AcroForm`, with XFA or not.
    Form,
    /// How many links go outside.
    Addresses,
    /// One of them.
    Address,
    /// How many times it was saved on top of itself (`startxref`).
    Updates,
    /// The pages were looked through only in part, for the time.
    Unfinished,
}

impl Fact {
    const ALL: [Fact; 18] = [
        Fact::Title,
        Fact::Author,
        Fact::Subject,
        Fact::Keywords,
        Fact::Creator,
        Fact::Producer,
        Fact::Created,
        Fact::Modified,
        Fact::Encryption,
        Fact::Restricted,
        Fact::JavaScript,
        Fact::Launch,
        Fact::Attached,
        Fact::Form,
        Fact::Addresses,
        Fact::Address,
        Fact::Updates,
        Fact::Unfinished,
    ];

    fn code(self) -> u8 {
        Fact::ALL.iter().position(|&f| f == self).unwrap_or(0) as u8
    }

    fn from_code(code: u8) -> Option<Fact> {
        Fact::ALL.get(usize::from(code)).copied()
    }
}

/// The most facts told, and the longest text of one.
pub const MAX_FACTS: usize = 256;
pub const MAX_FACT_BYTES: usize = 4 * 2048;
/// The largest answer to `Facts`.
pub const MAX_FACTS_REPLY: u32 = (MAX_FACTS * (1 + 4 + MAX_FACT_BYTES) + 16) as u32;

/// A page drawn: RGBA, 4 bytes a pixel, row after row, opaque.
#[derive(Clone, PartialEq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl std::fmt::Debug for Picture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Picture({} x {})", self.width, self.height)
    }
}

/// Why the process did not do what was asked, while still alive.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// Not a PDF that can be read.
    Invalid,
    /// It needs a password, or the one given is wrong.
    Password,
    /// Encrypted with something hayro does not read, or broken.
    Encryption,
    /// Larger than `MAX_FILE`, or more pages than `MAX_PAGES`.
    TooBig,
    /// The file could not be read.
    Unreadable,
    /// No such page.
    NoPage,
    /// The drawing asked for is larger than the ceilings, or empty.
    TooLarge,
    /// A request out of order (drawing before opening) or malformed.
    BadRequest,
    /// The reader panicked on this request; the process is still alive.
    Panic,
}

impl Refusal {
    pub(crate) fn code(self) -> u8 {
        match self {
            Refusal::Invalid => 1,
            Refusal::Password => 2,
            Refusal::Encryption => 3,
            Refusal::TooBig => 4,
            Refusal::Unreadable => 5,
            Refusal::NoPage => 6,
            Refusal::TooLarge => 7,
            Refusal::BadRequest => 8,
            Refusal::Panic => 9,
        }
    }

    pub(crate) fn from_code(code: u8) -> Option<Refusal> {
        Some(match code {
            1 => Refusal::Invalid,
            2 => Refusal::Password,
            3 => Refusal::Encryption,
            4 => Refusal::TooBig,
            5 => Refusal::Unreadable,
            6 => Refusal::NoPage,
            7 => Refusal::TooLarge,
            8 => Refusal::BadRequest,
            9 => Refusal::Panic,
            _ => return None,
        })
    }
}

const OPEN: u8 = 1;
const RENDER: u8 = 2;
const STRUCTURE: u8 = 3;
const LINKS: u8 = 4;
const TEXT: u8 = 5;
const FACTS: u8 = 6;
const OPENED: u8 = 1;
const PICTURE: u8 = 2;
const FAILED: u8 = 3;
const STRUCTURED: u8 = 4;
const LINKED: u8 = 5;
const TEXTED: u8 = 6;
const TOLD: u8 = 7;

/// The ceiling on the answer to a drawing of at most `max_pixels`.
pub fn picture_limit(max_pixels: u64) -> u32 {
    let pixels = max_pixels.min(MAX_PIXELS);
    u32::try_from(16 + pixels * 4).unwrap_or(u32::MAX)
}

/// The pixels a drawing may have: what was asked, never above `MAX_PIXELS`.
pub fn pixel_ceiling(asked: u64) -> u64 {
    asked.min(MAX_PIXELS)
}

/// Writes one frame.
pub fn write_frame(out: &mut impl Write, body: &[u8]) -> io::Result<()> {
    let len = u32::try_from(body.len()).map_err(|_| bad("frame too long"))?;
    out.write_all(&len.to_le_bytes())?;
    out.write_all(body)?;
    out.flush()
}

/// Reads one frame of at most `max` bytes; `None` at the end of the input
/// before a frame starts.
pub fn read_frame(input: &mut impl Read, max: u32) -> io::Result<Option<Vec<u8>>> {
    read_frame_within(input, || max)
}

/// The same, with the ceiling asked for once the length has come: a thread
/// that waits for answers learns the ceiling of the request sent meanwhile.
pub fn read_frame_within(
    input: &mut impl Read,
    max: impl FnOnce() -> u32,
) -> io::Result<Option<Vec<u8>>> {
    let mut len = [0; 4];
    let mut got = 0;
    while got < 4 {
        match input.read(&mut len[got..]) {
            Ok(0) if got == 0 => return Ok(None),
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(n) => got += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    let len = u32::from_le_bytes(len);
    if len > max() {
        return Err(bad("frame over its ceiling"));
    }
    let mut body = vec![0; len as usize];
    input.read_exact(&mut body)?;
    Ok(Some(body))
}

pub(crate) fn bad(what: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, what.to_string())
}

/// Reads the fields of a message, never past its end.
pub(crate) struct Fields<'a> {
    pub(crate) bytes: &'a [u8],
}

impl<'a> Fields<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Fields { bytes }
    }

    pub(crate) fn take(&mut self, n: usize) -> io::Result<&'a [u8]> {
        if n > self.bytes.len() {
            return Err(bad("message cut short"));
        }
        let (head, rest) = self.bytes.split_at(n);
        self.bytes = rest;
        Ok(head)
    }

    pub(crate) fn u8(&mut self) -> io::Result<u8> {
        Ok(self.take(1)?[0])
    }

    pub(crate) fn u32(&mut self) -> io::Result<u32> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub(crate) fn u64(&mut self) -> io::Result<u64> {
        let b = self.take(8)?;
        let mut a = [0; 8];
        a.copy_from_slice(b);
        Ok(u64::from_le_bytes(a))
    }

    pub(crate) fn f32(&mut self) -> io::Result<f32> {
        Ok(f32::from_bits(self.u32()?))
    }

    /// A number from 0 to 1 (a little past, for a link at the edge).
    pub(crate) fn share(&mut self) -> io::Result<f32> {
        let v = self.f32()?;
        if v.is_finite() && (-1.0..=2.0).contains(&v) {
            Ok(v)
        } else {
            Err(bad("not a share of the page"))
        }
    }

    /// A count of at most `max` items, each at least `least` bytes long:
    /// what is left must hold them, so a lying count allocates nothing.
    pub(crate) fn count(&mut self, max: usize, least: usize) -> io::Result<usize> {
        let n = self.u32()? as usize;
        if n > max || n.saturating_mul(least) > self.bytes.len() {
            return Err(bad("count"));
        }
        Ok(n)
    }

    /// A text of at most `max` bytes, in UTF-8.
    pub(crate) fn text(&mut self, max: usize) -> io::Result<String> {
        let len = self.u32()? as usize;
        if len > max {
            return Err(bad("text too long"));
        }
        String::from_utf8(self.take(len)?.to_vec()).map_err(|_| bad("text not UTF-8"))
    }

    pub(crate) fn end(&self) -> io::Result<()> {
        if self.bytes.is_empty() {
            Ok(())
        } else {
            Err(bad("bytes after the message"))
        }
    }
}

pub(crate) fn put_f32(out: &mut Vec<u8>, v: f32) {
    out.extend_from_slice(&v.to_bits().to_le_bytes());
}

/// An optional number: a byte saying whether it is there.
fn put_some(out: &mut Vec<u8>, v: Option<f32>) {
    match v {
        Some(v) => {
            out.push(1);
            put_f32(out, v);
        }
        None => out.push(0),
    }
}

pub(crate) fn put_text(out: &mut Vec<u8>, text: &str) {
    out.extend_from_slice(&(text.len() as u32).to_le_bytes());
    out.extend_from_slice(text.as_bytes());
}

impl Request {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        match self {
            Request::Open { password } => {
                out.push(OPEN);
                put_text(&mut out, password);
            }
            Request::Render(r) => {
                out.push(RENDER);
                out.extend_from_slice(&r.page.to_le_bytes());
                out.extend_from_slice(&r.scale.to_bits().to_le_bytes());
                out.push(r.turns);
                match r.region {
                    None => out.push(0),
                    Some(p) => {
                        out.push(1);
                        for n in [p.x, p.y, p.width, p.height] {
                            out.extend_from_slice(&n.to_le_bytes());
                        }
                    }
                }
                out.extend_from_slice(&r.max_pixels.to_le_bytes());
            }
            Request::Structure => out.push(STRUCTURE),
            Request::Links { page } => {
                out.push(LINKS);
                out.extend_from_slice(&page.to_le_bytes());
            }
            Request::Text { page } => {
                out.push(TEXT);
                out.extend_from_slice(&page.to_le_bytes());
            }
            Request::Facts => out.push(FACTS),
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> io::Result<Request> {
        let mut f = Fields { bytes };
        let request = match f.u8()? {
            OPEN => Request::Open {
                password: f.text(MAX_PASSWORD)?,
            },
            RENDER => {
                let page = f.u32()?;
                let scale = f.f32()?;
                let turns = f.u8()?;
                let region = match f.u8()? {
                    0 => None,
                    1 => Some(Region {
                        x: f.u32()?,
                        y: f.u32()?,
                        width: f.u32()?,
                        height: f.u32()?,
                    }),
                    _ => return Err(bad("unknown region")),
                };
                let max_pixels = f.u64()?;
                Request::Render(Render {
                    page,
                    scale,
                    turns,
                    region,
                    max_pixels,
                })
            }
            STRUCTURE => Request::Structure,
            LINKS => Request::Links { page: f.u32()? },
            TEXT => Request::Text { page: f.u32()? },
            FACTS => Request::Facts,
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
            Reply::Opened(d) => {
                out.push(OPENED);
                put_text(&mut out, &d.version);
                out.push(d.layout.code());
                out.push(u8::from(d.rtl));
                // The Landlock ABI, 0 for none, and the seccomp filter.
                out.push(d.shut.landlock.map_or(0, |abi| abi.max(1)));
                out.push(u8::from(d.shut.seccomp));
                out.extend_from_slice(&(d.pages.len() as u32).to_le_bytes());
                for (w, h) in &d.pages {
                    out.extend_from_slice(&w.to_bits().to_le_bytes());
                    out.extend_from_slice(&h.to_bits().to_le_bytes());
                }
            }
            Reply::Picture(p) => {
                out.reserve(9 + p.rgba.len());
                out.push(PICTURE);
                out.extend_from_slice(&p.width.to_le_bytes());
                out.extend_from_slice(&p.height.to_le_bytes());
                out.extend_from_slice(&p.rgba);
            }
            Reply::Structure { contents, labels } => {
                out.push(STRUCTURED);
                out.extend_from_slice(&(contents.len() as u32).to_le_bytes());
                for e in contents {
                    out.push(e.depth);
                    put_text(&mut out, &e.title);
                    match e.page {
                        Some(p) => {
                            out.push(1);
                            out.extend_from_slice(&p.to_le_bytes());
                        }
                        None => out.push(0),
                    }
                    put_some(&mut out, e.down);
                }
                out.extend_from_slice(&(labels.len() as u32).to_le_bytes());
                for l in labels {
                    put_text(&mut out, l);
                }
            }
            Reply::Links(links) => {
                out.push(LINKED);
                out.extend_from_slice(&(links.len() as u32).to_le_bytes());
                for l in links {
                    for v in [l.area.0, l.area.1, l.area.2, l.area.3] {
                        put_f32(&mut out, v);
                    }
                    match &l.target {
                        Target::Page { page, down } => {
                            out.push(1);
                            out.extend_from_slice(&page.to_le_bytes());
                            put_some(&mut out, *down);
                        }
                        Target::Uri(uri) => {
                            out.push(2);
                            put_text(&mut out, uri);
                        }
                        Target::Other(kind) => {
                            out.push(3);
                            put_text(&mut out, kind);
                        }
                    }
                }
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
            Reply::Facts(facts) => {
                out.push(TOLD);
                out.extend_from_slice(&(facts.len() as u32).to_le_bytes());
                for (fact, text) in facts {
                    out.push(fact.code());
                    put_text(&mut out, text);
                }
            }
            Reply::Failed(r) => {
                out.push(FAILED);
                out.push(r.code());
            }
        }
        out
    }

    /// Reads an answer, checking it against what may come back: a picture
    /// of at most `max_pixels`, a page count of at most `MAX_PAGES`, sizes
    /// that are numbers.
    pub fn decode(bytes: &[u8], max_pixels: u64) -> io::Result<Reply> {
        let mut f = Fields { bytes };
        let reply = match f.u8()? {
            OPENED => {
                let version = f.text(16)?;
                if !version.bytes().all(|b| b.is_ascii_digit() || b == b'.') {
                    return Err(bad("version not a number"));
                }
                let layout = Layout::from_code(f.u8()?).ok_or_else(|| bad("layout"))?;
                let rtl = match f.u8()? {
                    0 => false,
                    1 => true,
                    _ => return Err(bad("direction")),
                };
                let landlock = match f.u8()? {
                    0 => None,
                    abi => Some(abi),
                };
                let seccomp = match f.u8()? {
                    0 => false,
                    1 => true,
                    _ => return Err(bad("seccomp")),
                };
                let shut = super::sandbox::Shut { landlock, seccomp };
                let count = f.u32()? as usize;
                if count > MAX_PAGES || count.saturating_mul(8) != f.bytes.len() {
                    return Err(bad("page count"));
                }
                let mut pages = Vec::with_capacity(count);
                for _ in 0..count {
                    let (w, h) = (f.f32()?, f.f32()?);
                    if !(w.is_finite() && h.is_finite() && w > 0.0 && h > 0.0) {
                        return Err(bad("page size"));
                    }
                    pages.push((w, h));
                }
                Reply::Opened(Document {
                    version,
                    pages,
                    layout,
                    rtl,
                    shut,
                })
            }
            PICTURE => {
                let width = f.u32()?;
                let height = f.u32()?;
                let pixels = u64::from(width) * u64::from(height);
                if width == 0
                    || height == 0
                    || width > MAX_SIDE
                    || height > MAX_SIDE
                    || pixels > pixel_ceiling(max_pixels)
                    || f.bytes.len() as u64 != pixels * 4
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
            FAILED => {
                Reply::Failed(Refusal::from_code(f.u8()?).ok_or_else(|| bad("unknown refusal"))?)
            }
            STRUCTURED => {
                let n = f.count(MAX_ENTRIES, 1 + 4 + 1 + 1)?;
                let mut contents = Vec::with_capacity(n);
                for _ in 0..n {
                    let depth = f.u8()?;
                    let title = f.text(MAX_TITLE_BYTES)?;
                    let page = match f.u8()? {
                        0 => None,
                        1 => Some(f.u32()?),
                        _ => return Err(bad("page")),
                    };
                    let down = some_share(&mut f)?;
                    contents.push(Entry {
                        depth,
                        title,
                        page,
                        down,
                    });
                }
                let n = f.count(MAX_PAGES, 4)?;
                let mut labels = Vec::with_capacity(n);
                for _ in 0..n {
                    labels.push(f.text(MAX_LABEL_BYTES)?);
                }
                Reply::Structure { contents, labels }
            }
            LINKED => {
                let n = f.count(MAX_LINKS, 16 + 1 + 4)?;
                let mut links = Vec::with_capacity(n);
                for _ in 0..n {
                    let area = (f.share()?, f.share()?, f.share()?, f.share()?);
                    let target = match f.u8()? {
                        1 => Target::Page {
                            page: f.u32()?,
                            down: some_share(&mut f)?,
                        },
                        2 => Target::Uri(f.text(MAX_URI_BYTES)?),
                        3 => Target::Other(f.text(64)?),
                        _ => return Err(bad("link")),
                    };
                    links.push(Link { area, target });
                }
                Reply::Links(links)
            }
            TEXTED => {
                let max = super::text::MAX_CHARS;
                let text = f.text(max * 4)?;
                let n = f.count(max, 16)?;
                if n != text.chars().count() {
                    return Err(bad("a box for each character"));
                }
                let mut boxes = Vec::with_capacity(n);
                for _ in 0..n {
                    boxes.push((f.share()?, f.share()?, f.share()?, f.share()?));
                }
                Reply::Text(super::text::PageText { text, boxes })
            }
            TOLD => {
                let n = f.count(MAX_FACTS, 1 + 4)?;
                let mut facts = Vec::with_capacity(n);
                for _ in 0..n {
                    let fact = Fact::from_code(f.u8()?).ok_or_else(|| bad("fact"))?;
                    facts.push((fact, f.text(MAX_FACT_BYTES)?));
                }
                Reply::Facts(facts)
            }
            _ => return Err(bad("unknown reply")),
        };
        f.end()?;
        Ok(reply)
    }
}

/// An optional share of the page (see [`put_some`]).
fn some_share(f: &mut Fields<'_>) -> io::Result<Option<f32>> {
    match f.u8()? {
        0 => Ok(None),
        1 => Ok(Some(f.share()?)),
        _ => Err(bad("optional number")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_go_and_come_back() {
        for r in [
            Request::Open {
                password: "sésamo".into(),
            },
            Request::Render(Render {
                page: 3,
                scale: 1.5,
                turns: 1,
                region: Some(Region {
                    x: 1,
                    y: 2,
                    width: 30,
                    height: 40,
                }),
                max_pixels: 1000,
            }),
            Request::Render(Render {
                page: 0,
                scale: 2.0,
                turns: 0,
                region: None,
                max_pixels: MAX_PIXELS,
            }),
        ] {
            assert_eq!(Request::decode(&r.encode()).unwrap(), r);
        }
    }

    #[test]
    fn replies_go_and_come_back() {
        for r in [
            Reply::Opened(Document {
                version: "1.7".into(),
                pages: vec![(595.0, 842.0), (842.0, 595.0)],
                layout: Layout::TwoPageLeft,
                rtl: true,
                shut: super::super::sandbox::Shut {
                    landlock: Some(6),
                    seccomp: true,
                },
            }),
            Reply::Facts(vec![
                (Fact::Title, "Título".into()),
                (Fact::Unfinished, String::new()),
            ]),
            Reply::Picture(Picture {
                width: 2,
                height: 3,
                rgba: (0..24).collect(),
            }),
            Reply::Failed(Refusal::Password),
            Reply::Structure {
                contents: vec![
                    Entry {
                        depth: 0,
                        title: "Capítulo".into(),
                        page: Some(3),
                        down: Some(0.25),
                    },
                    Entry {
                        depth: 1,
                        title: String::new(),
                        page: None,
                        down: None,
                    },
                ],
                labels: vec!["i".into(), "A-1".into()],
            },
            Reply::Links(vec![
                Link {
                    area: (0.1, 0.2, 0.3, 0.4),
                    target: Target::Page {
                        page: 2,
                        down: None,
                    },
                },
                Link {
                    area: (0.0, 0.0, 1.0, 1.0),
                    target: Target::Uri("https://example.com".into()),
                },
                Link {
                    area: (0.5, 0.5, 0.6, 0.6),
                    target: Target::Other("Launch".into()),
                },
            ]),
        ] {
            assert_eq!(Reply::decode(&r.encode(), 6).unwrap(), r);
        }
        let text = Reply::Text(super::super::text::PageText {
            text: "aç\n".into(),
            boxes: vec![(0.0, 0.0, 0.1, 0.1); 3],
        });
        assert_eq!(Reply::decode(&text.encode(), 0).unwrap(), text);
        let short = Reply::Text(super::super::text::PageText {
            text: "abc".into(),
            boxes: vec![(0.0, 0.0, 0.1, 0.1); 2],
        });
        assert!(Reply::decode(&short.encode(), 0).is_err());
        for r in [
            Request::Structure,
            Request::Links { page: 7 },
            Request::Text { page: 3 },
            Request::Facts,
        ] {
            assert_eq!(Request::decode(&r.encode()).unwrap(), r);
        }
    }

    #[test]
    fn a_picture_that_lies_about_its_size_is_refused() {
        let good = Picture {
            width: 2,
            height: 3,
            rgba: vec![0; 24],
        };
        // Above the pixels asked for.
        assert!(Reply::decode(&Reply::Picture(good.clone()).encode(), 5).is_err());
        // Fewer bytes, more bytes, and an empty side.
        for (width, height, len) in [(2, 3, 23), (2, 3, 25), (0, 3, 0), (MAX_SIDE + 1, 1, 0)] {
            let p = Picture {
                width,
                height,
                rgba: vec![0; len],
            };
            assert!(
                Reply::decode(&Reply::Picture(p).encode(), u64::MAX).is_err(),
                "{width} x {height}, {len} bytes"
            );
        }
    }

    #[test]
    fn a_document_that_lies_is_refused() {
        let good = Reply::Opened(Document {
            version: "1.7".into(),
            pages: vec![(595.0, 842.0)],
            ..Default::default()
        })
        .encode();
        // One page more than it carries; a layout, a direction and a filter
        // unknown.
        for (at, value) in [
            (1 + 4 + 3 + 4, 2),
            (1 + 4 + 3, 7),
            (1 + 4 + 3 + 1, 2),
            (1 + 4 + 3 + 3, 2),
        ] {
            let mut lying = good.clone();
            lying[at] = value;
            assert!(Reply::decode(&lying, 0).is_err(), "{at}");
        }
        for size in [f32::NAN, f32::INFINITY, 0.0, -1.0] {
            let r = Reply::Opened(Document {
                version: "1.7".into(),
                pages: vec![(size, 842.0)],
                ..Default::default()
            });
            assert!(Reply::decode(&r.encode(), 0).is_err(), "{size}");
        }
        let escape = Reply::Opened(Document {
            version: "\x1b[2J".into(),
            pages: vec![],
            ..Default::default()
        });
        assert!(Reply::decode(&escape.encode(), 0).is_err());
    }

    #[test]
    fn links_and_contents_that_lie_are_refused() {
        // A link outside of any page.
        let far = Reply::Links(vec![Link {
            area: (f32::NAN, 0.0, 1.0, 1.0),
            target: Target::Other(String::new()),
        }]);
        assert!(Reply::decode(&far.encode(), 0).is_err());
        // More entries than the bytes could hold: refused before allocating.
        let mut lying = vec![STRUCTURED];
        lying.extend_from_slice(&(MAX_ENTRIES as u32).to_le_bytes());
        assert!(Reply::decode(&lying, 0).is_err());
        let mut lying = vec![LINKED];
        lying.extend_from_slice(&u32::MAX.to_le_bytes());
        assert!(Reply::decode(&lying, 0).is_err());
    }

    #[test]
    fn layouts_are_known_by_their_names() {
        assert_eq!(Layout::from_name(b"TwoPageLeft"), Layout::TwoPageLeft);
        assert_eq!(Layout::from_name(b"Nonsense"), Layout::Unsaid);
        assert_eq!(Layout::from_name(b""), Layout::Unsaid);
        assert!(Layout::Unsaid.cover_alone());
        assert!(Layout::TwoPageRight.cover_alone());
        assert!(!Layout::TwoColumnLeft.cover_alone());
        // An unknown fact, and more facts than the bytes hold.
        assert!(Reply::decode(&[TOLD, 1, 0, 0, 0, 99, 0, 0, 0, 0], 0).is_err());
        assert!(Reply::decode(&[TOLD, 9, 0, 0, 0], 0).is_err());
    }

    #[test]
    fn frames_keep_to_their_ceiling() {
        let mut out = Vec::new();
        write_frame(&mut out, b"hello").unwrap();
        write_frame(&mut out, b"").unwrap();
        let mut input = &out[..];
        assert_eq!(read_frame(&mut input, 5).unwrap().unwrap(), b"hello");
        assert_eq!(read_frame(&mut input, 5).unwrap().unwrap(), b"");
        assert_eq!(read_frame(&mut input, 5).unwrap(), None);
        // Over the ceiling: refused before anything is allocated.
        let mut input = &[0xff, 0xff, 0xff, 0x7f][..];
        assert!(read_frame(&mut input, 1 << 20).is_err());
        // Cut in the length and in the body.
        assert!(read_frame(&mut &[1, 0][..], 9).is_err());
        assert!(read_frame(&mut &[3, 0, 0, 0, 1][..], 9).is_err());
    }

    proptest::proptest! {
        #[test]
        fn any_bytes_decode_or_fail_without_panic(bytes in proptest::collection::vec(proptest::prelude::any::<u8>(), 0..64)) {
            let _ = Request::decode(&bytes);
            let _ = Reply::decode(&bytes, 100);
        }
    }
}
