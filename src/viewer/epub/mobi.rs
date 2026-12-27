//! Mobipocket (`.mobi`, `.azw`, `.prc`) read as a book, by the same road as
//! an EPUB and a FictionBook: the HTML it carries is given to the
//! [`Writer`], so the title page, the report, the contents, the notes and
//! the reading kept all come from there.
//!
//! The file is a Palm database (records by offset) whose first record
//! describes the book (PalmDOC and MOBI headers, then the EXTH metadata) and
//! whose next ones are the text, cut in pieces of 4096 bytes, plain or
//! compressed with PalmDOC (LZ77). The text is HTML as browsers of 1999 took
//! it: attributes without quotes, paragraphs never closed, links by the byte
//! they lead to (`filepos=`), images by the number of their record
//! (`recindex=`), and `<mbp:pagebreak/>` between the chapters.
//!
//! The format is known only from reverse engineering, and the file is
//! hostile: every offset and length it gives is checked against what is
//! there, a record that points outside the file is not read, what is
//! decompressed is bounded by the limit of a part, and the time limit stops
//! the reading. A book with DRM, one compressed with HUFF/CDIC and one that
//! is only Kindle Format 8 are said to be, and their text is not read.
//! Nothing the book names is opened or fetched.

use std::collections::HashMap;
use std::time::Instant;

use super::{
    Book, Chapter, Entry, Findings, Front, Limits, MAX_CHAPTERS, MAX_TEXT, Opf, PagesSource,
    PictureAt, Writer, assemble, attr, collapse, external,
};
use crate::charset::{self, Charset};
use crate::viewer::package::html;

/// The name every link of the book is resolved in: a MOBI is one text.
const PART: &str = "book";
/// What a Palm database of a Mobipocket book has as its type and creator.
const MAGIC: &[u8] = b"BOOKMOBI";
/// Where [`MAGIC`] is in the file.
const MAGIC_AT: usize = 60;
/// The most of the description kept for the report.
const MAX_ANNOTATION: usize = 4000;
/// Characters kept of one field of the metadata.
const MAX_FIELD: usize = 500;
/// EXTH records read, at most.
const MAX_EXTH: usize = 2000;
/// Places the links lead to that are kept, at most.
const MAX_TARGETS: usize = 200_000;
/// Places waiting for the element they stand before.
const MAX_PENDING: usize = 64;
/// Elements kept open at once.
const MAX_OPEN: usize = 256;
/// Attributes kept of one element.
const MAX_ATTRS: usize = 32;
/// Links a page needs to be taken as the table of contents.
const MIN_TOC: usize = 3;
/// No record: what a header says in place of a number.
const NONE: u32 = 0xFFFF_FFFF;

/// Whether the file is named as a Mobipocket book and starts as one.
pub fn is_mobi(path: &std::path::Path, data: &[u8]) -> bool {
    named_mobi(path) && data.get(MAGIC_AT..MAGIC_AT + MAGIC.len()) == Some(MAGIC)
}

/// Whether the file is named as a Mobipocket book.
pub fn named_mobi(path: &std::path::Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
        ["mobi", "azw", "azw3", "prc"]
            .iter()
            .any(|k| e.eq_ignore_ascii_case(k))
    })
}

/// Whether `data` starts as the Palm database of a Mobipocket book.
pub fn starts_as_mobi(data: &[u8]) -> bool {
    data.get(MAGIC_AT..MAGIC_AT + MAGIC.len()) == Some(MAGIC)
}

fn be16(data: &[u8], at: usize) -> Option<u16> {
    let b = data.get(at..at.checked_add(2)?)?;
    Some(u16::from_be_bytes([b[0], b[1]]))
}

fn be32(data: &[u8], at: usize) -> Option<u32> {
    let b = data.get(at..at.checked_add(4)?)?;
    Some(u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
}

/// The Palm database: the file, and where each of its records starts.
struct Palm<'a> {
    data: &'a [u8],
    starts: Vec<u32>,
    /// Where the list of records ends: no record starts before it.
    after_list: usize,
}

impl<'a> Palm<'a> {
    fn open(data: &'a [u8]) -> Option<Palm<'a>> {
        if !starts_as_mobi(data) {
            return None;
        }
        let count = usize::from(be16(data, 76)?);
        let after_list = 78 + count * 8;
        let list = data.get(78..after_list)?;
        let starts = list
            .as_chunks::<8>()
            .0
            .iter()
            .map(|c| u32::from_be_bytes([c[0], c[1], c[2], c[3]]))
            .collect();
        Some(Palm {
            data,
            starts,
            after_list,
        })
    }

    /// The bytes of record `i`: from where it starts to where the next one
    /// does, when both are in the file and in order.
    fn record(&self, i: usize) -> Option<&'a [u8]> {
        let start = *self.starts.get(i)? as usize;
        let end = self
            .starts
            .get(i + 1)
            .map_or(self.data.len(), |e| *e as usize)
            .min(self.data.len());
        if start < self.after_list || start > end {
            return None;
        }
        self.data.get(start..end)
    }
}

/// How the text is kept.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Packing {
    Plain,
    PalmDoc,
    HuffCdic,
    Unknown(u16),
}

/// What the first record says of the book.
struct Header {
    packing: Packing,
    text_len: usize,
    text_records: usize,
    encryption: u16,
    version: u32,
    codepage: u32,
    first_image: Option<usize>,
    /// What each record of the text carries after it (see [`trailing`]).
    extra: u16,
    title: Option<Vec<u8>>,
    exth: Vec<(u32, Vec<u8>)>,
}

impl Header {
    fn read(r: &[u8]) -> Option<Header> {
        let packing = match be16(r, 0)? {
            1 => Packing::Plain,
            2 => Packing::PalmDoc,
            17480 => Packing::HuffCdic,
            other => Packing::Unknown(other),
        };
        let mut h = Header {
            packing,
            text_len: be32(r, 4)? as usize,
            text_records: usize::from(be16(r, 8)?),
            encryption: be16(r, 12)?,
            version: 1,
            codepage: 1252,
            first_image: None,
            extra: 0,
            title: None,
            exth: Vec::new(),
        };
        if r.get(16..20) != Some(b"MOBI") {
            // A PalmDOC with no MOBI header: text and nothing else.
            return Some(h);
        }
        let len = be32(r, 20).unwrap_or(0) as usize;
        // A field of the MOBI header, when the header is long enough to
        // have it.
        let field = |at: usize| (at + 4 <= 16usize.saturating_add(len)).then(|| be32(r, at))?;
        h.codepage = field(28).unwrap_or(1252);
        h.version = field(36).unwrap_or(1);
        h.first_image = field(108).filter(|i| *i != NONE).map(|i| i as usize);
        if let (Some(at), Some(n)) = (field(84), field(88)) {
            let (at, n) = (at as usize, (n as usize).min(1024));
            h.title = r.get(at..at.saturating_add(n)).map(<[u8]>::to_vec);
        }
        if len >= 0xE4 && h.version >= 5 {
            h.extra = be16(r, 0xF2).unwrap_or(0);
        }
        if field(128).is_some_and(|flags| flags & 0x40 != 0) {
            h.exth = exth(r, 16usize.saturating_add(len));
        }
        Some(h)
    }

    fn charset(&self) -> Option<Charset> {
        match self.codepage {
            65001 => Some(Charset::Utf8),
            1252 => Some(Charset::Cp1252),
            _ => None,
        }
    }

    /// The first value of the metadata of `kind`, as bytes.
    fn field(&self, kind: u32) -> Option<&[u8]> {
        self.exth
            .iter()
            .find(|(k, _)| *k == kind)
            .map(|(_, v)| v.as_slice())
    }
}

/// The EXTH metadata at `at` in the first record: each entry by its type.
fn exth(r: &[u8], at: usize) -> Vec<(u32, Vec<u8>)> {
    let mut out = Vec::new();
    if r.get(at..at.saturating_add(4)) != Some(b"EXTH") {
        return out;
    }
    let count = be32(r, at.saturating_add(8)).unwrap_or(0) as usize;
    let mut p = at + 12;
    for _ in 0..count.min(MAX_EXTH) {
        let (Some(kind), Some(size)) = (be32(r, p), be32(r, p + 4)) else {
            break;
        };
        let size = size as usize;
        if size < 8 {
            break;
        }
        let Some(value) = r.get(p + 8..p.saturating_add(size)) else {
            break;
        };
        out.push((kind, value[..value.len().min(MAX_TEXT)].to_vec()));
        p += size;
    }
    out
}

/// How many bytes at the end of a record of the text are not text: an entry
/// for each bit of `flags` above the first, its size written backwards at
/// its end, seven bits a byte; and, for the first bit, the bytes of a
/// character cut by the end of the record.
fn trailing(rec: &[u8], flags: u16) -> usize {
    fn entry(rec: &[u8], mut size: usize) -> usize {
        let (mut shift, mut result) = (0u32, 0usize);
        while size > 0 {
            let v = rec[size - 1];
            result |= usize::from(v & 0x7F) << shift;
            shift += 7;
            size -= 1;
            if v & 0x80 != 0 || shift >= 28 {
                break;
            }
        }
        result
    }
    let mut cut = 0usize;
    let mut bits = flags >> 1;
    while bits != 0 {
        if bits & 1 != 0 {
            cut = cut.saturating_add(entry(rec, rec.len().saturating_sub(cut)));
        }
        bits >>= 1;
    }
    if flags & 1 != 0
        && let Some(last) = cut
            .checked_add(1)
            .and_then(|c| rec.len().checked_sub(c))
            .and_then(|i| rec.get(i))
    {
        cut += usize::from(last & 3) + 1;
    }
    cut.min(rec.len())
}

/// One record of PalmDOC decompressed onto `out`, never past `most` bytes
/// in all. A copy from before the start of the record ends it: each record
/// is compressed alone.
fn unpack(rec: &[u8], out: &mut Vec<u8>, most: usize) {
    let base = out.len();
    let mut i = 0;
    while i < rec.len() && out.len() < most {
        let b = rec[i];
        i += 1;
        match b {
            1..=8 => {
                let end = (i + usize::from(b)).min(rec.len());
                out.extend_from_slice(&rec[i..end]);
                i = end;
            }
            0x80..=0xBF => {
                let Some(&next) = rec.get(i) else { break };
                i += 1;
                let pair = ((usize::from(b) << 8) | usize::from(next)) & 0x3FFF;
                let (back, len) = (pair >> 3, (pair & 7) + 3);
                if back == 0 || back > out.len() - base {
                    break;
                }
                for _ in 0..len {
                    out.push(out[out.len() - back]);
                }
            }
            0xC0..=0xFF => {
                out.push(b' ');
                out.push(b ^ 0x80);
            }
            _ => out.push(b),
        }
    }
    out.truncate(out.len().min(most));
}

/// The text of the book, from its records; and whether only its start is
/// here (a record missing, the limit of a part, the time).
fn text_of(palm: &Palm, h: &Header, limits: Limits, deadline: Instant) -> (Vec<u8>, bool) {
    let limit = usize::try_from(limits.part).unwrap_or(usize::MAX);
    let most = h.text_len.min(limit);
    let mut out = Vec::new();
    for i in 1..=h.text_records {
        if out.len() >= most {
            break;
        }
        if i % 64 == 0 && Instant::now() >= deadline {
            return (out, true);
        }
        let Some(rec) = palm.record(i) else {
            return (out, true);
        };
        let rec = &rec[..rec.len() - trailing(rec, h.extra)];
        match h.packing {
            Packing::PalmDoc => unpack(rec, &mut out, most),
            _ => {
                let room = most - out.len();
                out.extend_from_slice(&rec[..rec.len().min(room)]);
            }
        }
    }
    let cut = h.text_len > limit && out.len() >= limit;
    (out, cut)
}

/// A piece of the HTML of the book.
enum Tok {
    Open(String, Vec<(String, String)>),
    Void(String, Vec<(String, String)>),
    Close(String),
    Text(String),
}

/// The HTML of a MOBI read one piece at a time, each with the byte it
/// starts at (what `filepos=` counts). It is read as a browser would, not
/// as XML: a `<` that starts no tag is text, a value needs no quotes, and
/// nothing has to close.
struct Html<'a> {
    data: &'a [u8],
    pos: usize,
    charset: Charset,
    deadline: Instant,
    count: usize,
    late: bool,
}

impl<'a> Html<'a> {
    fn new(data: &'a [u8], charset: Charset, deadline: Instant) -> Self {
        Html {
            data,
            pos: 0,
            charset,
            deadline,
            count: 0,
            late: false,
        }
    }

    /// Where the next `byte` is, from `from`; the end when there is none.
    fn find(&self, from: usize, byte: u8) -> usize {
        self.data[from.min(self.data.len())..]
            .iter()
            .position(|&b| b == byte)
            .map_or(self.data.len(), |p| from + p)
    }

    fn decode(&self, raw: &[u8]) -> String {
        let text = charset::decode(raw, self.charset);
        if text.contains('&') {
            entities(&text)
        } else {
            text.into_owned()
        }
    }

    fn next(&mut self) -> Option<(usize, Tok)> {
        loop {
            self.count += 1;
            if self.count.is_multiple_of(4096) && Instant::now() >= self.deadline {
                self.late = true;
                return None;
            }
            let at = self.pos;
            let len = self.data.len();
            if at >= len {
                return None;
            }
            if self.data[at] == b'<' {
                let rest = &self.data[at..];
                if rest.starts_with(b"<!--") {
                    self.pos = rest
                        .windows(3)
                        .skip(4)
                        .position(|w| w == b"-->")
                        .map_or(len, |p| at + 4 + p + 3);
                    continue;
                }
                match rest.get(1) {
                    Some(b'!' | b'?') => {
                        self.pos = (self.find(at, b'>') + 1).min(len);
                        continue;
                    }
                    Some(b'/') => {
                        let end = self.find(at, b'>');
                        let name = name_of(&self.data[at + 2..end]);
                        self.pos = (end + 1).min(len);
                        if name.is_empty() {
                            continue;
                        }
                        return Some((at, Tok::Close(name)));
                    }
                    Some(c) if c.is_ascii_alphabetic() => return Some((at, self.tag())),
                    _ => {}
                }
            }
            let end = self.find(at + 1, b'<');
            self.pos = end;
            return Some((at, Tok::Text(self.decode(&self.data[at..end]))));
        }
    }

    /// The tag at `pos` (a `<` and a letter), with its attributes.
    fn tag(&mut self) -> Tok {
        let d = self.data;
        let len = d.len();
        let mut p = self.pos + 1;
        let start = p;
        while p < len && is_name(d[p]) {
            p += 1;
        }
        let name = name_of(&d[start..p]);
        let mut attrs = Vec::new();
        let mut closed = false;
        loop {
            while p < len && d[p].is_ascii_whitespace() {
                p += 1;
            }
            if p >= len {
                break;
            }
            if d[p] == b'>' {
                p += 1;
                break;
            }
            if d[p] == b'/' {
                closed = true;
                p += 1;
                continue;
            }
            closed = false;
            let key_at = p;
            while p < len && !d[p].is_ascii_whitespace() && !matches!(d[p], b'=' | b'>' | b'/') {
                p += 1;
            }
            if p == key_at {
                // A `=` with no name before it.
                p += 1;
                continue;
            }
            let key = String::from_utf8_lossy(&d[key_at..p]).to_ascii_lowercase();
            while p < len && d[p].is_ascii_whitespace() {
                p += 1;
            }
            let mut value = &d[p..p];
            if p < len && d[p] == b'=' {
                p += 1;
                while p < len && d[p].is_ascii_whitespace() {
                    p += 1;
                }
                if p < len && matches!(d[p], b'"' | b'\'') {
                    let quote = d[p];
                    let from = p + 1;
                    // A quote never closed ends with the tag.
                    let end = match d[from..].iter().position(|&b| b == quote) {
                        Some(n) => from + n,
                        None => self.find(from, b'>'),
                    };
                    value = &d[from..end];
                    p = if end < len && d[end] == quote {
                        end + 1
                    } else {
                        end
                    };
                } else {
                    let from = p;
                    while p < len && !d[p].is_ascii_whitespace() && d[p] != b'>' {
                        p += 1;
                    }
                    value = &d[from..p];
                    // `<br/>` with no space: the `/` is not of the value.
                    if value.ends_with(b"/") && p < len && d[p] == b'>' {
                        value = &value[..value.len() - 1];
                        closed = true;
                    }
                }
            }
            if attrs.len() < MAX_ATTRS {
                let value = &value[..value.len().min(MAX_TEXT)];
                attrs.push((key, self.decode(value)));
            }
        }
        self.pos = p;
        if closed || html::is_void(&name) {
            Tok::Void(name, attrs)
        } else {
            Tok::Open(name, attrs)
        }
    }
}

fn is_name(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b':' | b'-' | b'_')
}

/// The name of a tag from what follows its `<` or `</`, in lower case.
fn name_of(raw: &[u8]) -> String {
    let end = raw.iter().position(|b| !is_name(*b)).unwrap_or(raw.len());
    String::from_utf8_lossy(&raw[..end.min(64)]).to_ascii_lowercase()
}

/// `text` with its character references read: `&amp;`, `&nbsp;`, `&#233;`,
/// `&#xE9;`. One that names nothing stays as it is written.
fn entities(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let tail = &rest[i + 1..];
        let found = tail
            .bytes()
            .take(32)
            .position(|b| b == b';')
            .and_then(|j| Some((j, reference(&tail[..j])?)));
        match found {
            Some((j, c)) => {
                out.push(c);
                rest = &tail[j + 1..];
            }
            None => {
                out.push('&');
                rest = tail;
            }
        }
    }
    out.push_str(rest);
    out
}

/// The character of one reference, without its `&` and `;`.
fn reference(name: &str) -> Option<char> {
    let Some(number) = name.strip_prefix('#') else {
        return match name {
            "lt" => Some('<'),
            "gt" => Some('>'),
            "amp" => Some('&'),
            "apos" => Some('\''),
            "quot" => Some('"'),
            _ => html::entity(name),
        };
    };
    let n = match number.strip_prefix(['x', 'X']) {
        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
        None => number.parse().ok()?,
    };
    match n {
        0 => None,
        // What Windows-1252 has there, as browsers read it.
        128..=159 => charset::decode(&[n as u8], Charset::Cp1252).chars().next(),
        _ => char::from_u32(n),
    }
}

/// The byte a `filepos=` names.
fn filepos(a: &[(String, String)]) -> Option<u32> {
    let v = attr(a, "filepos")?.trim();
    (!v.is_empty() && v.len() <= 10 && v.bytes().all(|b| b.is_ascii_digit()))
        .then(|| v.parse().ok())?
}

/// A line of the table of contents of the book: a link, with the byte it
/// leads to.
struct TocLine {
    level: usize,
    title: String,
    to: u32,
}

/// What is known of the text before it is read: the places its links lead
/// to, in order, and its table of contents, which is a page of the text
/// itself (the one `<reference type="toc">` points at, to its page break).
struct Scan {
    targets: Vec<u32>,
    toc: Vec<TocLine>,
    late: bool,
}

impl Scan {
    fn read(text: &[u8], charset: Charset, deadline: Instant) -> Scan {
        let mut html = Html::new(text, charset, deadline);
        let mut targets = Vec::new();
        let mut toc: Vec<TocLine> = Vec::new();
        let mut toc_at: Option<usize> = None;
        // Inside the page of the contents, and past it; how deep in lists
        // it is there; the entry whose link is open.
        let (mut inside, mut done) = (false, false);
        let mut depth = 0usize;
        let mut link: Option<usize> = None;
        let nests = |n: &str| matches!(n, "ul" | "ol" | "blockquote");
        while let Some((at, tok)) = html.next() {
            if !inside && !done && toc_at.is_some_and(|t| at >= t) {
                inside = true;
                depth = 0;
            }
            match tok {
                Tok::Text(t) => {
                    if let Some(e) = link.and_then(|i| toc.get_mut(i))
                        && e.title.len() < MAX_TEXT
                    {
                        e.title.push_str(&t);
                    }
                }
                Tok::Close(name) => {
                    if inside && nests(&name) {
                        depth = depth.saturating_sub(1);
                    }
                    if name == "a"
                        && let Some(i) = link.take()
                        && let Some(e) = toc.get_mut(i)
                    {
                        e.title = collapse(&e.title).trim().chars().take(200).collect();
                        if e.title.is_empty() {
                            toc.truncate(i);
                        }
                    }
                }
                Tok::Open(name, a) | Tok::Void(name, a) => {
                    if name == "mbp:pagebreak" {
                        link = None;
                        if inside && !toc.is_empty() {
                            (inside, done) = (false, true);
                        }
                        continue;
                    }
                    if inside && nests(&name) {
                        depth += 1;
                    }
                    if name != "a" && name != "reference" {
                        continue;
                    }
                    let Some(to) = filepos(&a) else { continue };
                    if name == "reference" {
                        if toc_at.is_none()
                            && attr(&a, "type").is_some_and(|t| t.eq_ignore_ascii_case("toc"))
                        {
                            toc_at = Some(to as usize);
                        }
                        continue;
                    }
                    if targets.len() < MAX_TARGETS {
                        targets.push(to);
                    }
                    if inside && toc.len() < MAX_CHAPTERS {
                        toc.push(TocLine {
                            level: depth,
                            title: String::new(),
                            to,
                        });
                        link = Some(toc.len() - 1);
                    }
                }
            }
        }
        targets.sort_unstable();
        targets.dedup();
        // The page may be all inside a quote or a list: the least deep of
        // its lines is the first level.
        let least = toc.iter().map(|e| e.level).min().unwrap_or(0);
        for e in &mut toc {
            e.level = (e.level - least + 1).min(6);
        }
        // A page with a link or two is not a table of contents.
        if toc.len() < MIN_TOC {
            toc.clear();
        }
        Scan {
            targets,
            toc,
            late: html.late,
        }
    }
}

fn is_heading(name: &str) -> bool {
    matches!(name, "h1" | "h2" | "h3" | "h4" | "h5" | "h6")
}

/// The HTML of the book read into the writer, chapter by chapter.
struct Translator<'a> {
    w: Writer,
    palm: &'a Palm<'a>,
    header: &'a Header,
    book_title: String,
    /// The elements open, as the writer has them.
    open: Vec<String>,
    /// Inside the `head`, which is not text.
    head: bool,
    chapter_open: bool,
    chapters: Vec<Chapter>,
    targets: &'a [u32],
    next_target: usize,
    /// The places passed that still wait for a heading to stand at; and
    /// whether the first of them was already given to an element, for the
    /// text of a note.
    pending: Vec<u32>,
    named: bool,
    /// The title the contents give to each place they lead to.
    titles: HashMap<u32, &'a str>,
    /// The title the contents give to the chapter being read, when they
    /// lead to its start.
    hint: Option<String>,
    /// For each element open, whether it sets its text apart as a title
    /// is (bold, centered, large).
    apart: Vec<bool>,
    /// The first line of the chapter being read.
    first: FirstLine,
    /// The same chapters as XHTML, when the book is read to be drawn in
    /// pages.
    x: Option<Xhtml>,
}

/// The first line of a chapter, which names it when nothing else does and
/// the book sets it apart: books made from a word processor have no
/// headings, only paragraphs in bold or centered.
enum FirstLine {
    Waiting,
    /// Its text so far, and whether it is set apart.
    Reading(String, bool),
    Done(Option<String>),
}

/// The longest first line taken as the title of its chapter.
const MAX_TITLE: usize = 80;

/// Whether the element sets its text apart as a title is.
fn sets_apart(name: &str, a: &[(String, String)]) -> bool {
    is_heading(name)
        || matches!(name, "b" | "strong" | "center" | "big")
        || attr(a, "align").is_some_and(|v| v.eq_ignore_ascii_case("center"))
        || (name == "font"
            && attr(a, "size").is_some_and(|v| {
                let v = v.trim();
                v.starts_with('+') || v.parse::<u8>().is_ok_and(|n| n >= 4)
            }))
}

/// An element that starts or ends a line of its own.
fn is_block(name: &str) -> bool {
    is_heading(name)
        || matches!(
            name,
            "p" | "div"
                | "blockquote"
                | "br"
                | "li"
                | "td"
                | "tr"
                | "table"
                | "center"
                | "hr"
                | "img"
        )
}

impl<'a> Translator<'a> {
    fn new(palm: &'a Palm<'a>, header: &'a Header, scan: &'a Scan, book_title: String) -> Self {
        Translator {
            w: Writer::new(),
            palm,
            header,
            book_title,
            open: Vec::new(),
            head: false,
            chapter_open: false,
            chapters: Vec::new(),
            targets: &scan.targets,
            next_target: 0,
            pending: Vec::new(),
            named: false,
            titles: scan
                .toc
                .iter()
                .rev()
                .map(|e| (e.to, e.title.as_str()))
                .collect(),
            hint: None,
            apart: Vec::new(),
            first: FirstLine::Waiting,
            x: None,
        }
    }

    /// Reads the text; `true` if the time limit stopped it.
    fn run(&mut self, text: &[u8], charset: Charset, deadline: Instant) -> bool {
        let mut html = Html::new(text, charset, deadline);
        while let Some((at, tok)) = html.next() {
            if self.w.d.cut {
                break;
            }
            while self
                .targets
                .get(self.next_target)
                .is_some_and(|t| *t as usize <= at)
            {
                if self.pending.len() < MAX_PENDING {
                    self.pending.push(self.targets[self.next_target]);
                }
                self.next_target += 1;
            }
            match tok {
                Tok::Open(n, a) => self.start(n, a, false),
                Tok::Void(n, a) => self.start(n, a, true),
                Tok::Close(n) => self.end(&n),
                Tok::Text(t) => self.text(&t),
            }
        }
        self.settle(true);
        if self.chapter_open {
            self.end_chapter();
        }
        html.late
    }

    fn in_chapter(&mut self) {
        if !self.chapter_open {
            self.chapter_open = true;
            self.hint = None;
            self.first = FirstLine::Waiting;
            if self.chapters.len() >= MAX_CHAPTERS {
                if let Some(x) = &mut self.x {
                    x.begin(true);
                }
                return;
            }
            if let Some(x) = &mut self.x {
                x.begin(false);
            }
            let place: Box<str> = format!("c{}", self.chapters.len() + 1).into();
            self.w.begin_chapter(PART, place.clone());
            self.chapters.push(Chapter {
                place,
                title: String::new(),
                words: 0,
            });
        }
    }

    fn end_chapter(&mut self) {
        self.chapter_open = false;
        self.line_ends();
        let n = self.chapters.len();
        let Some(c) = self.chapters.last_mut() else {
            return;
        };
        if !c.title.is_empty() {
            // Over the limit of chapters: the text went into the last one.
            if let Some(x) = &mut self.x {
                x.finish(true);
            }
            return;
        }
        // Nothing between two page breaks is no chapter: the next one
        // takes its number.
        if !self.w.seen_text && !self.w.placed && n > 1 {
            let start = self.w.start.min(self.w.d.events.len());
            self.w.end_chapter("");
            self.w.d.events.truncate(start);
            self.w.notes_at.retain(|r| r.end <= start);
            self.chapters.pop();
            // A place that stood at an element of it waits for the next.
            self.named = false;
            if let Some(x) = &mut self.x {
                x.finish(false);
            }
            return;
        }
        if let Some(x) = &mut self.x {
            x.finish(true);
        }
        let first = match std::mem::replace(&mut self.first, FirstLine::Waiting) {
            FirstLine::Done(title) => title,
            _ => None,
        };
        let fallback = match self.hint.take().or(first) {
            Some(title) => title,
            None if n == 1 && !self.book_title.is_empty() => self.book_title.clone(),
            None => format!("Chapter {n}"),
        };
        c.words = self.w.end_chapter(&fallback);
        let own = self.w.title.trim();
        c.title = if own.is_empty() {
            fallback
        } else {
            own.to_string()
        };
    }

    /// The places that wait are here: there is text before any heading.
    /// At the end of the text, where no line follows, they are the start
    /// of the last chapter.
    fn settle(&mut self, at_end: bool) {
        if self.pending.is_empty() || self.chapters.is_empty() {
            return;
        }
        if !self.w.seen_text && !self.w.placed && self.hint.is_none() {
            self.hint = self
                .pending
                .iter()
                .find_map(|t| self.titles.get(t).map(|title| (*title).to_string()));
        }
        let place = if at_end {
            self.w.place.clone()
        } else {
            self.w.mark()
        };
        // The first one may stand at an element already.
        let named = usize::from(self.named);
        let chapter = self.chapters.len() - 1;
        for (n, t) in self.pending.drain(..).enumerate() {
            self.w
                .places
                .entry((PART.to_string(), format!("f{t}")))
                .or_insert_with(|| place.clone());
            if n >= named
                && let Some(x) = &mut self.x
            {
                x.anchor(t, chapter, self.titles.contains_key(&t));
            }
        }
        self.named = false;
    }

    /// The first line of the chapter, if it was being read, is whole.
    fn line_ends(&mut self) {
        if let FirstLine::Reading(text, apart) = &self.first {
            let text = collapse(text).trim().to_string();
            let title = (*apart && text.chars().count() <= MAX_TITLE).then_some(text);
            self.first = FirstLine::Done(title);
        }
    }

    /// `<mbp:pagebreak/>`: the chapter ends, with whatever it left open.
    fn page_break(&mut self) {
        self.open.clear();
        self.apart.clear();
        if self.chapter_open {
            self.end_chapter();
        }
    }

    /// Closes the nearest open element among `names`, unless one of `stops`
    /// is open inside it: what HTML closes by itself (`<p>` at the next
    /// `<p>`).
    fn close_within(&mut self, names: &[&str], stops: &[&str]) {
        for i in (0..self.open.len()).rev() {
            let n = self.open[i].as_str();
            if names.contains(&n) {
                let n = n.to_string();
                self.open.truncate(i);
                self.apart.truncate(i);
                self.w.close_element(&n);
                if let Some(x) = &mut self.x {
                    x.close(&n);
                }
                return;
            }
            if stops.contains(&n) {
                return;
            }
        }
    }

    fn start(&mut self, name: String, mut a: Vec<(String, String)>, void: bool) {
        match name.as_str() {
            "mbp:pagebreak" => {
                self.head = false;
                return self.page_break();
            }
            "head" => {
                self.head = !void;
                return;
            }
            "body" => {
                self.head = false;
                return;
            }
            "html" => return,
            _ if self.head => return,
            _ => {}
        }
        self.in_chapter();
        if is_block(&name) {
            self.line_ends();
        }
        match name.as_str() {
            "p" | "div" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "ul" | "ol" | "table"
            | "blockquote" | "hr" | "pre" | "center" => self.close_within(
                &["p"],
                &["td", "th", "li", "blockquote", "div", "table", "center"],
            ),
            "li" => self.close_within(&["li"], &["ul", "ol"]),
            "tr" => self.close_within(&["tr"], &["table"]),
            "td" | "th" => self.close_within(&["td", "th"], &["tr", "table"]),
            _ => {}
        }
        if name == "img" {
            return self.image(&a);
        }
        let heading = is_heading(&name);
        if let Some(first) = self.pending.first()
            && (heading || (!self.named && !void))
        {
            a.retain(|(k, _)| k != "id");
            a.push(("id".to_string(), format!("f{first}")));
            self.named = true;
            if let Some(x) = &mut self.x
                && self.titles.contains_key(first)
            {
                x.at.entry(*first).or_insert(self.chapters.len() - 1);
            }
        } else {
            // An id of the book's own could be taken for one of these.
            a.retain(|(k, _)| k != "id");
        }
        if name == "a"
            && let Some(to) = filepos(&a)
        {
            a.retain(|(k, _)| k != "href");
            a.push(("href".to_string(), format!("#f{to}")));
        }
        if void {
            if let Some(x) = &mut self.x {
                x.open(&name, &a, true);
            }
            self.w.void_element(&name, &a);
        } else if self.open.len() < MAX_OPEN {
            self.apart.push(sets_apart(&name, &a));
            self.open.push(name.clone());
            if let Some(x) = &mut self.x {
                x.open(&name, &a, false);
            }
            self.w.open_element(name, &a);
        }
        if heading && !self.pending.is_empty() {
            // The heading is where they all lead.
            let first = (PART.to_string(), format!("f{}", self.pending[0]));
            let place = self.w.places.get(&first).cloned();
            let chapter = self.chapters.len() - 1;
            for t in self.pending.drain(..).skip(1) {
                if let Some(x) = &mut self.x {
                    x.anchor(t, chapter, self.titles.contains_key(&t));
                }
                if let Some(place) = &place {
                    self.w
                        .places
                        .entry((PART.to_string(), format!("f{t}")))
                        .or_insert_with(|| place.clone());
                }
            }
            self.named = false;
        }
    }

    /// An image, as a line: its number and its size. It is the record
    /// `recindex` counts from the first image of the book.
    fn image(&mut self, a: &[(String, String)]) {
        self.settle(false);
        let number = attr(a, "recindex").and_then(|v| v.trim().parse::<usize>().ok());
        let (src, at) = match number {
            Some(n) => {
                let record = self
                    .header
                    .first_image
                    .zip(n.checked_sub(1))
                    .and_then(|(first, n)| first.checked_add(n))
                    .filter(|i| *i > self.header.text_records)
                    .and_then(|i| Some((i, self.palm.record(i)?)))
                    .filter(|(_, r)| !r.is_empty());
                match record {
                    Some((i, r)) => {
                        if let Some(x) = &mut self.x {
                            x.image(i, r);
                        }
                        (
                            format!("{n}, {}", crate::info::human(r.len() as u64)),
                            PictureAt::Binary(i.to_string()),
                        )
                    }
                    None => (format!("{n}, not in the file"), PictureAt::Nowhere),
                }
            }
            None => {
                let src = attr(a, "src").unwrap_or("").trim();
                let at = if external(src) {
                    PictureAt::Outside
                } else {
                    PictureAt::Nowhere
                };
                (src.to_string(), at)
            }
        };
        self.w.next_picture = Some(at);
        let src: String = src.chars().take(200).collect();
        self.w.void_element("img", &[("src".to_string(), src)]);
    }

    fn end(&mut self, name: &str) {
        if name == "head" {
            self.head = false;
            return;
        }
        if self.head {
            return;
        }
        let Some(i) = self.open.iter().rposition(|o| o == name) else {
            return;
        };
        self.open.truncate(i);
        self.apart.truncate(i);
        self.w.close_element(name);
        if let Some(x) = &mut self.x {
            x.close(name);
        }
        if is_block(name) {
            self.line_ends();
        }
    }

    fn text(&mut self, t: &str) {
        if self.head {
            return;
        }
        if t.trim().is_empty() {
            if self.chapter_open {
                self.w.text(t);
                if let Some(x) = &mut self.x {
                    x.text(t);
                }
            }
            return;
        }
        self.in_chapter();
        self.settle(false);
        if let Some(x) = &mut self.x {
            x.text(t);
        }
        match &mut self.first {
            FirstLine::Waiting => {
                self.first = FirstLine::Reading(t.to_string(), self.apart.contains(&true));
            }
            FirstLine::Reading(text, _) if text.len() < MAX_TEXT => text.push_str(t),
            _ => {}
        }
        self.w.text(t);
    }
}

/// The chapters of the book as XHTML, for the pages drawn
/// ([`crate::viewer::typeset`]): the same chapters the text has, in the
/// same order, so a page and a line of the text name the same place. What
/// the old HTML says by attributes (`align`, the `width` and `height` of a
/// paragraph, the `size` of a `font`) is said in a `style`; a link leads to
/// the id that stands where its `filepos` points; an image is its record.
#[derive(Default)]
struct Xhtml {
    done: Vec<String>,
    cur: String,
    /// The elements open: the name the book gave and the one written
    /// (none for one that is not written).
    open: Vec<(String, Option<&'static str>)>,
    /// The bytes that may still be written.
    left: usize,
    /// The chapter each place of the contents is in.
    at: HashMap<u32, usize>,
    images: HashMap<String, Vec<u8>>,
    image_bytes: usize,
}

/// The elements written as they are.
const KEPT: &[&str] = &[
    "p",
    "div",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "b",
    "i",
    "u",
    "em",
    "strong",
    "a",
    "blockquote",
    "ul",
    "ol",
    "li",
    "table",
    "tbody",
    "thead",
    "tr",
    "td",
    "th",
    "caption",
    "br",
    "hr",
    "span",
    "sup",
    "sub",
    "small",
    "big",
    "pre",
    "code",
    "tt",
    "s",
    "strike",
    "del",
    "cite",
    "dl",
    "dt",
    "dd",
];

/// `text` as XHTML takes it, in a text or in an attribute; no control
/// character but the line and the tab.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\n' | '\t' => out.push(c),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

/// A length of the old HTML (`2em`, `12pt`, `20`) as CSS has it.
fn length(v: &str) -> Option<String> {
    let v = v.trim();
    let digits = v
        .bytes()
        .take_while(|b| b.is_ascii_digit() || *b == b'.')
        .count();
    let (number, unit) = v.split_at(digits);
    if number.is_empty() || number.len() > 8 || number.parse::<f32>().is_err() {
        return None;
    }
    match unit.to_ascii_lowercase().as_str() {
        "" => Some(format!("{number}px")),
        unit @ ("em" | "pt" | "px" | "%") => Some(format!("{number}{unit}")),
        _ => None,
    }
}

/// The size `<font size=…>` asks for, in ems: 1 to 7, or steps from 3.
fn font_size(v: &str) -> Option<&'static str> {
    let v = v.trim();
    let n = match v.as_bytes().first()? {
        b'+' | b'-' => 3 + v.parse::<i32>().ok()?,
        _ => v.parse::<i32>().ok()?,
    };
    Some(match n.clamp(1, 7) {
        1 => "0.63em",
        2 => "0.82em",
        3 => "1em",
        4 => "1.13em",
        5 => "1.5em",
        6 => "2em",
        _ => "3em",
    })
}

impl Xhtml {
    fn new(most: usize) -> Xhtml {
        Xhtml {
            left: most,
            ..Xhtml::default()
        }
    }

    /// A chapter starts; `again`, the last one goes on.
    fn begin(&mut self, again: bool) {
        self.open.clear();
        self.cur = match again {
            true => self.done.pop().unwrap_or_default(),
            false => String::new(),
        };
    }

    /// The chapter ends, with whatever it left open; one that is no
    /// chapter is not kept.
    fn finish(&mut self, keep: bool) {
        while let Some((_, out)) = self.open.pop() {
            if let Some(out) = out {
                self.cur.push_str(&format!("</{out}>"));
            }
        }
        let cur = std::mem::take(&mut self.cur);
        if keep {
            self.done.push(cur);
        }
    }

    /// Writes `s` whole, or nothing once the book is over its size.
    fn push(&mut self, s: &str) -> bool {
        if s.len() > self.left {
            self.left = 0;
            return false;
        }
        self.left -= s.len();
        self.cur.push_str(s);
        true
    }

    fn open(&mut self, name: &str, a: &[(String, String)], void: bool) {
        let out: Option<&'static str> = match name {
            "center" => Some("div"),
            "font" => Some("span"),
            _ => KEPT.iter().find(|k| **k == name).copied(),
        };
        let Some(out) = out else {
            // The place it stands for is kept.
            if let Some(id) = attr(a, "id") {
                self.push(&format!("<a id=\"{}\"></a>", escape(id)));
            }
            if !void {
                self.open.push((name.to_string(), None));
            }
            return;
        };
        let mut style = String::new();
        let block = matches!(out, "p" | "div" | "blockquote");
        if name == "center" {
            style.push_str("text-align:center;");
        }
        if name == "font"
            && let Some(size) = attr(a, "size").and_then(font_size)
        {
            style.push_str(&format!("font-size:{size};"));
        }
        if block {
            if let Some(v) = attr(a, "width").and_then(length) {
                style.push_str(&format!("text-indent:{v};"));
            }
            if let Some(v) = attr(a, "height").and_then(length) {
                style.push_str(&format!("margin-top:{v};"));
            }
        }
        let mut tag = format!("<{out}");
        for (k, v) in a {
            let kept = match k.as_str() {
                "id" | "href" => true,
                "align" => matches!(
                    v.to_ascii_lowercase().as_str(),
                    "left" | "right" | "center" | "justify"
                ),
                "colspan" | "rowspan" => v.len() <= 3 && v.bytes().all(|b| b.is_ascii_digit()),
                _ => false,
            };
            if kept && v.len() <= 2000 {
                tag.push_str(&format!(" {k}=\"{}\"", escape(v)));
            }
        }
        if !style.is_empty() {
            tag.push_str(&format!(" style=\"{style}\""));
        }
        tag.push_str(if void { "/>" } else { ">" });
        let written = self.push(&tag);
        if !void {
            self.open.push((name.to_string(), written.then_some(out)));
        }
    }

    fn close(&mut self, name: &str) {
        let Some(i) = self.open.iter().rposition(|(n, _)| n == name) else {
            return;
        };
        for (_, out) in self.open.drain(i..).rev() {
            if let Some(out) = out {
                self.cur.push_str(&format!("</{out}>"));
            }
        }
    }

    fn text(&mut self, t: &str) {
        self.push(&escape(t));
    }

    /// Place `t` of the book is here, in chapter `chapter`; `listed`, the
    /// contents lead to it. After the last chapter ended, it is its end.
    fn anchor(&mut self, t: u32, chapter: usize, listed: bool) {
        let a = format!("<a id=\"f{t}\"></a>");
        if listed {
            self.at.entry(t).or_insert(chapter);
        }
        if self.done.len() > chapter {
            if a.len() <= self.left {
                self.left -= a.len();
                self.done[chapter].push_str(&a);
            }
        } else {
            self.push(&a);
        }
    }

    /// The image in record `i`, whose bytes are `r`.
    fn image(&mut self, i: usize, r: &[u8]) {
        let name = format!("i{i}");
        if !self.images.contains_key(&name) {
            if image_kind(r).is_none()
                || self.images.len() >= super::MAX_IMAGES
                || r.len() > super::MAX_IMAGE_BYTES
                || self.image_bytes + r.len() > super::MAX_IMAGES_BYTES
            {
                return;
            }
            self.image_bytes += r.len();
            self.images.insert(name.clone(), r.to_vec());
        }
        self.push(&format!("<img src=\"{name}\"/>"));
    }
}

/// What kind of image starts with `head`, by its first bytes.
fn image_kind(head: &[u8]) -> Option<&'static str> {
    if head.starts_with(&[0xFF, 0xD8]) {
        Some("JPEG")
    } else if head.starts_with(b"GIF8") {
        Some("GIF")
    } else if head.starts_with(b"\x89PNG") {
        Some("PNG")
    } else if head.starts_with(b"BM") {
        Some("BMP")
    } else {
        None
    }
}

/// One field of the metadata as text: in the encoding of the book, its
/// markup taken out, its spaces collapsed.
fn field_text(raw: &[u8], charset: Charset, most: usize) -> Option<String> {
    let deadline = Instant::now() + std::time::Duration::from_millis(200);
    let mut html = Html::new(raw, charset, deadline);
    let mut text = String::new();
    while let Some((_, tok)) = html.next() {
        match tok {
            Tok::Text(t) => text.push_str(&t),
            // What starts a line stands for a space; `<b>` for nothing.
            Tok::Open(n, _) | Tok::Void(n, _) | Tok::Close(n)
                if matches!(n.as_str(), "p" | "br" | "div" | "li" | "tr" | "td")
                    || is_heading(&n) =>
            {
                text.push(' ');
            }
            _ => {}
        }
    }
    let text: String = collapse(&text).trim().chars().take(most).collect();
    (!text.is_empty()).then_some(text)
}

/// What the book says of itself, for the report and the title page.
/// Title and author of a Mobipocket book (MOBI, AZW, AZW3), for seeK's
/// columns: from its header and EXTH records. The file is read up to 64 MiB,
/// the most a book of the viewer takes.
pub(crate) fn doc_meta(path: &std::path::Path) -> Option<crate::meta::Doc> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(64 << 20)
        .read_to_end(&mut bytes)
        .ok()?;
    let palm = Palm::open(&bytes)?;
    let header = palm.record(0).and_then(Header::read)?;
    let charset = header.charset().unwrap_or(Charset::Utf8);
    let meta = metadata(&palm, &header, charset);
    let get = |labels: &[&str]| {
        meta.iter()
            .find(|(l, _)| labels.contains(&l.as_str()))
            .map(|(_, v)| v.clone())
    };
    Some(crate::meta::Doc {
        title: get(&["Title"]),
        author: get(&["Author", "Authors"]),
        pages: None,
    })
}

fn metadata(palm: &Palm, h: &Header, charset: Charset) -> Vec<(String, String)> {
    let get = |kind: u32| {
        h.field(kind)
            .and_then(|v| field_text(v, charset, MAX_FIELD))
    };
    let all = |kind: u32| -> Vec<String> {
        h.exth
            .iter()
            .filter(|(k, _)| *k == kind)
            .filter_map(|(_, v)| field_text(v, charset, MAX_FIELD))
            .take(50)
            .collect()
    };
    let mut meta = Vec::new();
    let mut push = |label: &str, v: Option<String>| {
        if let Some(v) = v {
            meta.push((label.to_string(), v));
        }
    };
    // The title the book was last given, else the one of its header, else
    // the name of the Palm database (cut at 31 bytes).
    let title = get(503)
        .or_else(|| field_text(h.title.as_deref()?, charset, MAX_FIELD))
        .or_else(|| {
            let name = palm.data.get(..32)?;
            let end = name.iter().position(|b| *b == 0).unwrap_or(name.len());
            field_text(&name[..end], charset, MAX_FIELD).map(|n| n.replace('_', " "))
        });
    push("Title", title);
    let mut authors = all(100);
    match authors.len() {
        0 => {}
        1 => push("Author", authors.pop()),
        _ => push("Authors", Some(authors.join("; "))),
    }
    push("Publisher", get(101));
    push("Language", get(524));
    push("Date", get(106));
    let mut subjects = all(105);
    match subjects.len() {
        0 => {}
        1 => push("Subject", subjects.pop()),
        _ => push("Subjects", Some(subjects.join("; "))),
    }
    push("ISBN", get(104));
    push("Contributor", get(108));
    push("Rights", get(109));
    push("Identifier", get(113));
    let packing = match h.packing {
        Packing::Plain => "not compressed".to_string(),
        Packing::PalmDoc => "PalmDOC compression".to_string(),
        Packing::HuffCdic => "HUFF/CDIC compression".to_string(),
        Packing::Unknown(n) => format!("compression {n}, not known"),
    };
    let mut format = format!("Mobipocket, version {}, {packing}", h.version);
    if h.version != 8
        && h.field(121)
            .and_then(|v| be32(v, 0))
            .is_some_and(|b| b != NONE)
    {
        format.push_str("; also carries a Kindle Format 8 copy, not read");
    }
    push("Format", Some(format));
    push(
        "Annotation",
        h.field(103)
            .and_then(|v| field_text(v, charset, MAX_ANNOTATION)),
    );
    meta
}

/// Why the text of the book is not read, when it is not.
fn unread(h: &Header) -> Option<&'static str> {
    if h.encryption != 0 {
        Some("This book is protected by DRM: its text cannot be read")
    } else if h.version == 8 {
        Some("This book is only in Kindle Format 8 (AZW3), which this viewer does not read")
    } else if h.packing == Packing::HuffCdic {
        Some("The text is compressed with HUFF/CDIC, which this viewer does not read")
    } else if matches!(h.packing, Packing::Unknown(_)) {
        Some("The text is compressed in a way this viewer does not know")
    } else {
        None
    }
}

/// The bytes of the record `id` of the book `bytes`, to be read as an
/// image: one after the text, whole, within the limit of a part.
pub fn picture_bytes(bytes: &[u8], limits: Limits, id: &str) -> Result<Vec<u8>, String> {
    let palm = Palm::open(bytes).ok_or("The book cannot be read again")?;
    let header = palm
        .record(0)
        .and_then(Header::read)
        .ok_or("The book cannot be read again")?;
    let record = id
        .parse::<usize>()
        .ok()
        .filter(|i| *i > header.text_records)
        .and_then(|i| palm.record(i))
        .filter(|r| !r.is_empty())
        .ok_or("The book has no such picture")?;
    if record.len() as u64 > limits.part {
        return Err(format!(
            "This picture is over the limit of {} MiB for a part of a book",
            limits.part >> 20
        ));
    }
    Ok(record.to_vec())
}

/// The book in `bytes`, laid out for `width`, or why it is not one;
/// `reading` as in [`super::render_with`].
///
/// With a `screen` that draws pictures, the small images go inside their
/// lines and the others are figures, as in an EPUB.
pub fn render_with(
    bytes: &[u8],
    limits: Limits,
    width: usize,
    screen: Option<super::PictureScreen>,
    reading: &dyn Fn(Option<&str>) -> crate::reading::Summary,
) -> Result<Book, String> {
    let deadline = Instant::now() + limits.time;
    let not_one = "Not a Mobipocket book this viewer can read: showing the bytes";
    let palm = Palm::open(bytes).ok_or(not_one)?;
    let header = palm.record(0).and_then(Header::read).ok_or(not_one)?;

    let mut found = Findings {
        images_open: true,
        ..Findings::default()
    };
    let charset = header.charset().unwrap_or_else(|| {
        found.encoding = Some(format!("code page {}", header.codepage));
        Charset::Utf8
    });
    // The images the book carries: the records after the text that start
    // as one.
    if let Some(first) = header.first_image {
        for i in first.max(header.text_records + 1)..palm.starts.len() {
            let Some(kind) = palm.record(i).and_then(image_kind) else {
                continue;
            };
            found.binaries += 1;
            found.binary_bytes += palm.record(i).map_or(0, |r| r.len() as u64);
            if !found.binary_types.iter().any(|k| k == kind) {
                found.binary_types.push(kind.to_string());
            }
        }
    }
    let opf = Opf {
        version: String::new(),
        meta: metadata(&palm, &header, charset),
        manifest: Default::default(),
        order: Vec::new(),
        spine: Vec::new(),
        ncx: None,
    };
    let book_title = super::meta_of(&opf, &["Title"]).unwrap_or_default();

    let (text, mut cut) = match unread(&header) {
        Some(_) => (Vec::new(), false),
        None => text_of(&palm, &header, limits, deadline),
    };
    let scan = Scan::read(&text, charset, deadline);
    let mut t = Translator::new(&palm, &header, &scan, book_title);
    // An image inside a line stands where the book has it.
    t.w.pictures_tight = screen.is_some();
    let mut encrypted = 0;
    if let Some(why) = unread(&header) {
        if header.encryption != 0 {
            found.drm = Some("Mobipocket".to_string());
            encrypted = header.text_records;
        }
        t.in_chapter();
        t.w.note(&format!("[{why}]"));
        t.end_chapter();
    } else {
        cut |= t.run(&text, charset, deadline);
    }
    let Translator { w, chapters, .. } = t;
    let toc = scan
        .toc
        .iter()
        .map(|e| Entry {
            level: e.level,
            title: e.title.clone(),
            target: Some((PART.to_string(), Some(format!("f{}", e.to)))),
        })
        .collect();
    // The size of each image, from the start of its record: what its line
    // reserves, or a figure.
    let (picture_cells, picture_figures) = match screen {
        Some(screen) => {
            let sizes: Vec<Option<(u32, u32)>> = w
                .pictures
                .iter()
                .map(|at| match at {
                    PictureAt::Binary(id) => {
                        let record = palm.record(id.parse().ok()?)?;
                        let head = record.len().min(super::PICTURE_HEAD as usize);
                        crate::viewer::image::size_of(&record[..head])
                    }
                    _ => None,
                })
                .collect();
            super::cells_and_figures(&sizes, screen.cell, width)
        }
        None => (Vec::new(), Vec::new()),
    };
    found.merge(&w.found);
    let cut = cut || scan.late || w.d.cut;
    Ok(assemble(
        Front {
            opf,
            found,
            encrypted,
            toc,
            w,
            chapters,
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

/// The book in `bytes` as the pages drawn take it: the chapters
/// [`render_with`] gives, as XHTML, with the images their text shows and
/// the contents. A book whose text is not read is one chapter that says
/// why.
pub fn pages_source(bytes: &[u8], limits: Limits) -> Result<PagesSource, String> {
    let deadline = Instant::now() + limits.time;
    let not_one = "Not a Mobipocket book this viewer can read";
    let palm = Palm::open(bytes).ok_or(not_one)?;
    let header = palm.record(0).and_then(Header::read).ok_or(not_one)?;
    let charset = header.charset().unwrap_or(Charset::Utf8);
    let book_title = metadata(&palm, &header, charset)
        .into_iter()
        .find(|(label, _)| label == "Title")
        .map(|(_, title)| title)
        .unwrap_or_default();
    let (text, _) = match unread(&header) {
        Some(_) => (Vec::new(), false),
        None => text_of(&palm, &header, limits, deadline),
    };
    let scan = Scan::read(&text, charset, deadline);
    let mut t = Translator::new(&palm, &header, &scan, book_title);
    t.x = Some(Xhtml::new(
        usize::try_from(limits.total).unwrap_or(usize::MAX),
    ));
    if let Some(why) = unread(&header) {
        t.in_chapter();
        t.w.note(&format!("[{why}]"));
        if let Some(x) = &mut t.x {
            x.text(&format!("[{why}]"));
        }
        t.end_chapter();
    } else {
        t.run(&text, charset, deadline);
    }
    let x = t.x.take().unwrap_or_default();
    let mut out = PagesSource {
        images: x.images,
        ..PagesSource::default()
    };
    out.chapters = x
        .done
        .into_iter()
        .map(|body| {
            (
                PART.to_string(),
                format!("<html><body>{body}</body></html>"),
            )
        })
        .collect();
    out.toc = scan
        .toc
        .iter()
        .map(|e| {
            (
                e.level,
                e.title.clone(),
                x.at.get(&e.to).copied(),
                Some(format!("f{}", e.to)),
            )
        })
        .collect();
    Ok(out)
}

/// Mobipocket books made here, for the tests and the seeds of the fuzzer.
#[cfg(test)]
pub mod test_books {
    /// What a book is made of.
    pub struct Spec<'a> {
        pub html: &'a [u8],
        pub title: &'a str,
        pub exth: &'a [(u32, &'a [u8])],
        pub images: &'a [&'a [u8]],
        /// 1 as it is, 2 PalmDOC.
        pub packing: u16,
        pub encryption: u16,
        pub version: u32,
        pub codepage: u32,
        /// Each record of the text ends with what is not text: the bytes
        /// of a cut character (none) and one entry of three bytes.
        pub trailing: bool,
    }

    impl Default for Spec<'_> {
        fn default() -> Self {
            Spec {
                html: b"",
                title: "A Book",
                exth: &[],
                images: &[],
                packing: 2,
                encryption: 0,
                version: 6,
                codepage: 65001,
                trailing: false,
            }
        }
    }

    /// `text` as PalmDOC, with a copy wherever the last three bytes repeat
    /// the three before them, a space joined to the letter after it, and
    /// the rest byte by byte.
    pub fn pack(text: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut i = 0;
        while i < text.len() {
            let b = text[i];
            if i >= 3 && i + 3 <= text.len() && text[i - 3..i] == text[i..i + 3] {
                // Three bytes back, three bytes long.
                out.extend_from_slice(&[0x80, 3 << 3]);
                i += 3;
            } else if b == b' ' && text.get(i + 1).is_some_and(|c| (0x40..0x80).contains(c)) {
                out.push(text[i + 1] ^ 0x80);
                i += 2;
            } else if b == 0 || (9..0x80).contains(&b) {
                out.push(b);
                i += 1;
            } else {
                out.extend_from_slice(&[1, b]);
                i += 1;
            }
        }
        out
    }

    /// The file of the book `spec` describes.
    pub fn mobi(spec: &Spec) -> Vec<u8> {
        let mut records: Vec<Vec<u8>> = spec
            .html
            .chunks(4096)
            .map(|c| {
                let mut r = if spec.packing == 2 {
                    pack(c)
                } else {
                    c.to_vec()
                };
                if spec.trailing {
                    r.extend_from_slice(&[0, b'x', b'x', 0x83]);
                }
                r
            })
            .collect();
        let text_records = records.len();
        records.extend(spec.images.iter().map(|i| i.to_vec()));

        let mut exth = Vec::new();
        for (kind, value) in spec.exth {
            exth.extend_from_slice(&kind.to_be_bytes());
            exth.extend_from_slice(&(value.len() as u32 + 8).to_be_bytes());
            exth.extend_from_slice(value);
        }
        let mut first = Vec::new();
        first.extend_from_slice(&spec.packing.to_be_bytes());
        first.extend_from_slice(&[0, 0]);
        first.extend_from_slice(&(spec.html.len() as u32).to_be_bytes());
        first.extend_from_slice(&(text_records as u16).to_be_bytes());
        first.extend_from_slice(&4096u16.to_be_bytes());
        first.extend_from_slice(&spec.encryption.to_be_bytes());
        first.extend_from_slice(&[0, 0]);
        let mut header = vec![0u8; 232];
        let mut put =
            |at: usize, v: u32| header[at - 16..at - 12].copy_from_slice(&v.to_be_bytes());
        put(16, u32::from_be_bytes(*b"MOBI"));
        put(20, 232);
        put(24, 2);
        put(28, spec.codepage);
        put(36, spec.version);
        put(80, text_records as u32 + 1);
        put(84, 16 + 232 + 12 + exth.len() as u32);
        put(88, spec.title.len() as u32);
        put(108, text_records as u32 + 1);
        put(128, 0x40);
        if spec.trailing {
            header[0xF2 - 16..0xF4 - 16].copy_from_slice(&3u16.to_be_bytes());
        }
        first.extend_from_slice(&header);
        first.extend_from_slice(b"EXTH");
        first.extend_from_slice(&(exth.len() as u32 + 12).to_be_bytes());
        first.extend_from_slice(&(spec.exth.len() as u32).to_be_bytes());
        first.extend_from_slice(&exth);
        first.extend_from_slice(spec.title.as_bytes());
        records.insert(0, first);

        let mut out = vec![0u8; 78];
        out[..6].copy_from_slice(b"A_Book");
        out[60..68].copy_from_slice(b"BOOKMOBI");
        out[76..78].copy_from_slice(&(records.len() as u16).to_be_bytes());
        let mut at = 78 + records.len() * 8 + 2;
        for (i, r) in records.iter().enumerate() {
            out.extend_from_slice(&(at as u32).to_be_bytes());
            out.extend_from_slice(&(i as u32 * 2).to_be_bytes());
            at += r.len();
        }
        out.extend_from_slice(&[0, 0]);
        for r in &records {
            out.extend_from_slice(r);
        }
        out
    }

    /// The HTML of a book of two chapters, with a table of contents whose
    /// links lead to them: `filepos=` is filled in with the byte of each
    /// `@1`, `@2` and `@t` mark, which are taken out.
    pub fn html(marked: &str) -> Vec<u8> {
        // Every mark is given ten digits, so the places do not move.
        let mut places = std::collections::HashMap::new();
        let mut clean = String::new();
        let mut rest = marked;
        while let Some(i) = rest.find('@') {
            clean.push_str(&rest[..i]);
            let mark = &rest[i + 1..i + 2];
            places.insert(mark.to_string(), clean.len());
            rest = &rest[i + 2..];
        }
        clean.push_str(rest);
        let mut out = clean;
        for (mark, at) in places {
            out = out.replace(&format!("=#{mark}########"), &format!("={at:010}"));
        }
        out.into_bytes()
    }

    /// A small PNG, 20 by 10 pixels.
    pub fn png() -> Vec<u8> {
        crate::viewer::comic::tests::png(20, 10, [9, 9, 9])
    }

    /// A book of two chapters with contents, a link, a note and an image.
    pub fn book2() -> Vec<u8> {
        let text = html(
            "<html><head><guide><reference type=\"toc\" title=\"Contents\" filepos=#t######## /></guide></head><body>\
             @t<p><b>Contents</b></p><p><a filepos=#1########>The First</a><br><a filepos=#2########>The Second</a><br><a filepos=#n########>Notes</a></p>\
             <mbp:pagebreak/>@1<h2>The First</h2><p>Once upon a time &amp; long ago<a filepos=#n########><sup>1</sup></a>.\
             <p>A second paragraph, never closed.<p align=center><img recindex=\"00001\" align=baseline></p>\
             <mbp:pagebreak/>@2<h2>The Second</h2><p>The end of it.</p>\
             <mbp:pagebreak/>@n<p>A note at the end.</p></body></html>",
        );
        let image = png();
        mobi(&Spec {
            html: &text,
            title: "A Book of Two",
            exth: &[
                (100, b"Ann Author"),
                (101, b"A Publisher"),
                (103, b"<p>What it is <b>about</b>.</p>"),
                (113, b"B000TEST00"),
                (524, b"en"),
            ],
            images: &[&image],
            ..Spec::default()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::test_books::*;
    use super::*;
    use crate::viewer::markdown::Doc;
    use std::time::Duration;

    fn limits() -> Limits {
        Limits {
            part: 8 << 20,
            total: 8 << 20,
            time: Duration::from_secs(10),
            budget: 64 << 20,
        }
    }

    fn render(bytes: &[u8]) -> Result<Book, String> {
        render_with(bytes, limits(), 80, None, &|_| {
            crate::reading::Summary::default()
        })
    }

    fn read(bytes: &[u8]) -> Book {
        render(bytes).unwrap()
    }

    fn text(doc: &Doc) -> String {
        (0..doc.line_count())
            .map(|i| doc.line(i).to_string())
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn unpacked(rec: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        unpack(rec, &mut out, 1 << 20);
        out
    }

    #[test]
    fn palmdoc_copies_joins_spaces_and_takes_bytes_as_they_are() {
        // `abc`, then six bytes copied from three back, over themselves.
        assert_eq!(
            unpacked(&[b'a', b'b', b'c', 0x80, (3 << 3) | 3]),
            b"abcabcabc"
        );
        assert_eq!(
            unpacked(&[b'a', b'b' ^ 0x80, 2, 0xC3, 0xA9]),
            b"a b\xC3\xA9"
        );
        let all: Vec<u8> = (0..=255).collect();
        assert_eq!(unpacked(&pack(&all)), all);
        let text = b"the cat and the cat and the hat hat hat";
        assert_eq!(unpacked(&pack(text)), text);
    }

    #[test]
    fn palmdoc_that_lies_stops_and_stays_within_its_limit() {
        // A copy from before the start, one cut in the middle, bytes that
        // are not there.
        assert_eq!(unpacked(&[b'a', 0x80, 5 << 3]), b"a");
        assert_eq!(unpacked(&[b'a', 0x80]), b"a");
        assert_eq!(unpacked(&[8, b'a']), b"a");
        // Nothing is copied from the record before.
        let mut out = b"before".to_vec();
        unpack(&[0x80, 3 << 3], &mut out, 100);
        assert_eq!(out, b"before");
        // Ten bytes for each two, and never past the limit.
        let mut bomb = vec![b'a'];
        bomb.extend([0x80, (1 << 3) | 7].repeat(40_000));
        let mut out = Vec::new();
        unpack(&bomb, &mut out, 5000);
        assert_eq!(out.len(), 5000);
    }

    #[test]
    fn what_follows_the_text_of_a_record_is_measured_from_its_end() {
        assert_eq!(trailing(b"text", 0), 0);
        // Two bytes and their size (three, with the bit that ends it).
        assert_eq!(trailing(b"textxx\x83", 2), 3);
        // The bytes of a cut character first: the last one says how many
        // come before it.
        assert_eq!(trailing(b"text\xC3\xA9\x02xx\x83", 3), 6);
        // A size larger than the record takes all of it and no more.
        assert_eq!(trailing(b"te\x7F\xFF", 2), 4);
        assert_eq!(trailing(b"", 0xFFFF), 0);
        assert_eq!(trailing(b"\xFF", 0xFFFF), 1);
    }

    fn pieces(html: &str) -> Vec<String> {
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut h = Html::new(html.as_bytes(), Charset::Utf8, deadline);
        let mut out = Vec::new();
        while let Some((at, tok)) = h.next() {
            out.push(match tok {
                Tok::Open(n, a) => format!("{at} <{n} {a:?}>"),
                Tok::Void(n, a) => format!("{at} <{n}/ {a:?}>"),
                Tok::Close(n) => format!("{at} </{n}>"),
                Tok::Text(t) => format!("{at} {t:?}"),
            });
        }
        out
    }

    #[test]
    fn the_html_is_read_as_a_browser_would() {
        assert_eq!(
            pieces("<P Align=center>a &lt; b &amp; c<BR>1 < 2 &bogus; &#233;&#151;</p>"),
            [
                r#"0 <p [("align", "center")]>"#,
                r#"16 "a < b & c""#,
                r#"32 <br/ []>"#,
                r#"36 "1 ""#,
                r#"38 "< 2 &bogus; é—""#,
                r#"62 </p>"#,
            ]
        );
        assert_eq!(
            pieces("<!-- <p> --><a filepos=0000000012 ><img src='a b.png'/><hr/><mbp:pagebreak/>"),
            [
                r#"12 <a [("filepos", "0000000012")]>"#,
                r#"35 <img/ [("src", "a b.png")]>"#,
                r#"55 <hr/ []>"#,
                r#"60 <mbp:pagebreak/ []>"#,
            ]
        );
        // Nothing has to end.
        assert_eq!(pieces("<a href=\"x"), [r#"0 <a [("href", "x")]>"#]);
        assert_eq!(pieces("<!-- never"), [] as [&str; 0]);
        assert_eq!(pieces("</"), [] as [&str; 0]);
        assert_eq!(pieces("<"), [r#"0 "<""#]);
    }

    #[test]
    fn a_book_is_read_with_its_chapters_contents_and_metadata() {
        let book = read(&book2());
        let titles: Vec<&str> = book.chapters.iter().map(|c| c.title.as_str()).collect();
        assert_eq!(titles, ["Contents", "The First", "The Second", "Notes"]);
        let toc: Vec<(&str, Option<&str>)> = book
            .toc
            .iter()
            .map(|e| (e.title.as_str(), e.place.as_deref()))
            .collect();
        assert_eq!(
            toc,
            [
                ("The First", Some("c2")),
                ("The Second", Some("c3")),
                ("Notes", Some("m1"))
            ],
            "each entry leads to the chapter its byte is in"
        );
        assert_eq!(book.title.as_deref(), Some("A Book of Two"));
        assert_eq!(book.author.as_deref(), Some("Ann Author"));
        assert_eq!(book.identifier.as_deref(), Some("B000TEST00"));
        let report = text(&book.report);
        for said in [
            "Ann Author",
            "A Publisher",
            "What it is about.",
            "Mobipocket, version 6, PalmDOC compression",
            "1 (PNG)",
            "Images: 1",
        ] {
            assert!(report.contains(said), "{said:?} in {report}");
        }
        let reading = text(&book.reading);
        assert!(reading.contains("Once upon a time & long ago"), "{reading}");
        assert!(
            reading.contains("A second paragraph, never closed."),
            "{reading}"
        );
        assert!(reading.contains("The end of it."), "{reading}");
        assert!(!reading.contains("filepos"), "{reading}");
        assert!(book.warning.is_none(), "{:?}", book.warning);
    }

    #[test]
    fn the_pages_are_given_the_chapters_of_the_text_as_xhtml() {
        let book = book2();
        let p = pages_source(&book, limits()).unwrap();
        let bodies: Vec<&str> = p
            .chapters
            .iter()
            .map(|(part, c)| {
                assert_eq!(part, PART);
                c.strip_prefix("<html><body>")
                    .and_then(|c| c.strip_suffix("</body></html>"))
                    .unwrap()
            })
            .collect();
        assert_eq!(
            bodies,
            [
                "<p><b>Contents</b></p><p><a href=\"#f255\">The First</a><br/>\
                 <a href=\"#f455\">The Second</a><br/><a href=\"#f511\">Notes</a></p>",
                "<h2 id=\"f255\">The First</h2><p>Once upon a time &amp; long ago\
                 <a href=\"#f511\"><sup>1</sup></a>.</p><p>A second paragraph, never closed.</p>\
                 <p align=\"center\"><img src=\"i2\"/></p>",
                "<h2 id=\"f455\">The Second</h2><p>The end of it.</p>",
                "<p id=\"f511\">A note at the end.</p>",
            ]
        );
        // As many chapters as the text has, and each entry in its own.
        assert_eq!(read(&book).chapters.len(), p.chapters.len());
        let toc: Vec<(&str, Option<usize>, Option<&str>)> = p
            .toc
            .iter()
            .map(|(_, title, chapter, f)| (title.as_str(), *chapter, f.as_deref()))
            .collect();
        assert_eq!(
            toc,
            [
                ("The First", Some(1), Some("f255")),
                ("The Second", Some(2), Some("f455")),
                ("Notes", Some(3), Some("f511")),
            ]
        );
        assert_eq!(p.images.get("i2"), Some(&png()));
        assert_eq!(p.images.len(), 1);
    }

    #[test]
    fn the_old_attributes_become_a_style_and_what_is_unknown_keeps_its_place() {
        let text = html(
            "<body><p height=\"1em\" width=2em align=justify>One <font size=5 color=red>big</font> \
             <center>mid</center><mbp:section><a filepos=#x########>go</a></mbp:section>\
             <mbp:pagebreak/><blockquote width=0pt> </blockquote>\
             <mbp:pagebreak/>@x<weird onclick=\"x\" style=\"position:fixed\">Two \"&lt;\"</weird>\
             <p width=\"url(x)\" id=mine>Three",
        );
        let book = mobi(&Spec {
            html: &text,
            ..Spec::default()
        });
        let p = pages_source(&book, limits()).unwrap();
        let bodies: Vec<&str> = p.chapters.iter().map(|(_, c)| c.as_str()).collect();
        let to = bodies[0]
            .split("href=\"#")
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .unwrap();
        assert_eq!(
            bodies[0],
            format!(
                "<html><body><p align=\"justify\" style=\"text-indent:2em;margin-top:1em;\">One \
                 <span style=\"font-size:1.5em;\">big</span> </p>\
                 <div style=\"text-align:center;\">mid</div><a href=\"#{to}\">go</a></body></html>"
            )
        );
        // The chapter of one space is none; the place the link leads to is
        // in the one after it, though no element of it is written.
        assert_eq!(
            bodies[1],
            format!(
                "<html><body><a id=\"{to}\"></a>Two &quot;&lt;&quot;<p>Three</p></body></html>"
            )
        );
        assert_eq!(bodies.len(), 2);
        assert_eq!(read(&book).chapters.len(), 2);
    }

    #[test]
    fn a_book_that_cannot_be_read_is_one_page_that_says_why() {
        let book = mobi(&Spec {
            html: b"<p>secret</p>",
            encryption: 2,
            ..Spec::default()
        });
        let p = pages_source(&book, limits()).unwrap();
        assert_eq!(p.chapters.len(), 1);
        assert!(p.chapters[0].1.contains("DRM"), "{}", p.chapters[0].1);
        assert!(!p.chapters[0].1.contains("secret"));
        assert!(pages_source(b"not a book", limits()).is_err());
    }

    #[test]
    fn the_image_of_a_book_is_its_record_and_no_other() {
        let bytes = book2();
        let book = read(&bytes);
        // One record of the header, one of text, then the image.
        assert_eq!(book.pictures, [PictureAt::Binary("2".into())]);
        assert_eq!(picture_bytes(&bytes, limits(), "2").unwrap(), png());
        for id in ["0", "1", "3", "x", "-1", "99999999999999999999"] {
            assert!(picture_bytes(&bytes, limits(), id).is_err(), "{id}");
        }
        let small = Limits {
            part: 4,
            ..limits()
        };
        assert!(
            picture_bytes(&bytes, small, "2")
                .unwrap_err()
                .contains("limit")
        );
        // A number with no record behind it is said, and leads nowhere.
        let body = b"<p><img recindex=\"00007\"><img recindex=0><img src=\"http://x/a.png\"></p>";
        let book = read(&mobi(&Spec {
            html: body,
            ..Spec::default()
        }));
        assert_eq!(
            book.pictures,
            [PictureAt::Nowhere, PictureAt::Nowhere, PictureAt::Outside]
        );
        assert!(text(&book.reading).contains("7, not in the file"));
    }

    #[test]
    fn on_a_screen_that_draws_the_size_comes_from_the_record() {
        let screen = Some(super::super::PictureScreen {
            cell: (10, 20),
            rows: 40,
        });
        let book = render_with(&book2(), limits(), 70, screen, &|_| {
            crate::reading::Summary::default()
        })
        .unwrap();
        assert_eq!(book.picture_cells.len(), 1);
        assert!(
            book.picture_cells[0].is_some(),
            "20 by 10 pixels goes inside its line"
        );
    }

    #[test]
    fn a_link_leads_to_the_heading_it_stands_before_and_a_call_to_its_note() {
        let text = html(
            "<p><a filepos=#h########>go</a> and <a filepos=#h########>again</a></p>\
             <p>text before</p>@h<a name=x></a><h3>Deep</h3><p>under<a filepos=#n########><sup>1</sup></a></p>\
             <mbp:pagebreak/>@n<p>The note itself.</p>",
        );
        let book = read(&mobi(&Spec {
            html: &text,
            ..Spec::default()
        }));
        let reading = &book.reading;
        let line = reading.place("h1").expect("the heading is a place");
        assert!(
            reading.line(line).contains("Deep"),
            "{}",
            reading.line(line)
        );
        assert_eq!(
            book.notes.values().collect::<Vec<_>>(),
            ["The note itself."],
            "the text the call leads to is kept as its note"
        );
    }

    #[test]
    fn a_link_into_the_text_leads_to_its_line_and_a_chapter_is_named_by_what_it_has() {
        let text = html(
            "<p><a filepos=#x########>go</a></p><mbp:pagebreak/><mbp:pagebreak/><p> </p>\
             <mbp:pagebreak/><p align=center><font size=5>Set Apart</font></p><p>one</p>\
             @x<p>two here</p><p>three</p><mbp:pagebreak/><p>A plain first line.</p>\
             <mbp:pagebreak/><p><b>A first line in bold that goes on and on for much longer \
             than any title of a chapter would ever go on.</b></p>",
        );
        let book = read(&mobi(&Spec {
            html: &text,
            ..Spec::default()
        }));
        // Nothing between two page breaks is no chapter; the first has the
        // title of the book, the next its line set apart, the others a
        // number.
        let titles: Vec<&str> = book.chapters.iter().map(|c| c.title.as_str()).collect();
        assert_eq!(titles, ["A Book", "Set Apart", "Chapter 3", "Chapter 4"]);
        let places: Vec<&str> = book.chapters.iter().map(|c| &*c.place).collect();
        assert_eq!(places, ["c1", "c2", "c3", "c4"]);
        for doc in [&book.reading, &book.report] {
            let line = doc.place("m1").expect("the byte the link names is a place");
            assert_eq!(doc.line(line).trim(), "two here");
        }
    }

    #[test]
    fn a_page_with_a_link_or_two_is_not_the_contents() {
        let page = |links: &str| {
            let text = html(&format!(
                "<head><guide><reference type=toc filepos=#t########></guide></head>\
                 @t<blockquote><p>{links}</p></blockquote><mbp:pagebreak/>@1<p>One</p>\
                 <mbp:pagebreak/>@2<p>Two</p><mbp:pagebreak/>@3<p>Three</p>"
            ));
            read(&mobi(&Spec {
                html: &text,
                ..Spec::default()
            }))
        };
        let two = page("<a filepos=#1########>a</a> <a filepos=#2########>b</a>");
        assert!(two.toc.is_empty());
        let three = page(
            "<a filepos=#1########>a</a><ul><li><a filepos=#2########>b</a></ul>\
             <a filepos=#3########>c</a> <a filepos=#3########> </a>",
        );
        let toc: Vec<(usize, &str)> = three
            .toc
            .iter()
            .map(|e| (e.level, e.title.as_str()))
            .collect();
        assert_eq!(
            toc,
            [(1, "a"), (2, "b"), (1, "c")],
            "a quote around it all is no level"
        );
        // The chapters the contents lead to take their titles from them.
        let titles: Vec<&str> = three.chapters.iter().map(|c| c.title.as_str()).collect();
        assert_eq!(titles, ["A Book", "a", "b", "c"]);
    }

    #[test]
    fn the_text_is_read_in_the_encoding_the_header_gives() {
        let latin = mobi(&Spec {
            html: b"<p>caf\xE9 \x93quoted\x94</p>",
            codepage: 1252,
            ..Spec::default()
        });
        assert!(text(&read(&latin).reading).contains("café “quoted”"));
        let odd = mobi(&Spec {
            html: "<p>café</p>".as_bytes(),
            codepage: 932,
            ..Spec::default()
        });
        let book = read(&odd);
        assert!(text(&book.reading).contains("café"));
        assert!(text(&book.report).contains("code page 932"));
    }

    #[test]
    fn what_each_record_carries_after_its_text_is_not_text() {
        let long = format!("<p>{}</p>", "word é ".repeat(2000));
        for packing in [1, 2] {
            let book = read(&mobi(&Spec {
                html: long.as_bytes(),
                packing,
                trailing: true,
                ..Spec::default()
            }));
            let reading = text(&book.reading);
            assert!(!reading.contains('x'), "packing {packing}");
            assert_eq!(reading.matches("word é").count(), 2000, "packing {packing}");
        }
    }

    #[test]
    fn paragraphs_never_closed_do_not_pile_up() {
        let body: String = (0..5000).map(|i| format!("<p>para {i} ")).collect();
        let book = read(&mobi(&Spec {
            html: body.as_bytes(),
            ..Spec::default()
        }));
        let reading = text(&book.reading);
        assert!(reading.contains("para 4999"), "the last one is there");
        // Each in a paragraph of its own.
        assert!(reading.lines().any(|l| l.trim() == "para 4000"));
    }

    #[test]
    fn a_book_that_cannot_be_read_says_why_and_shows_what_it_says_of_itself() {
        let cases: [(Spec, &str); 3] = [
            (
                Spec {
                    encryption: 2,
                    ..Spec::default()
                },
                "protected by DRM",
            ),
            (
                Spec {
                    packing: 17480,
                    ..Spec::default()
                },
                "HUFF/CDIC",
            ),
            (
                Spec {
                    version: 8,
                    ..Spec::default()
                },
                "Kindle Format 8",
            ),
        ];
        for (spec, why) in cases {
            let book = read(&mobi(&Spec {
                html: b"<p>secret words</p>",
                exth: &[(100, b"Ann Author")],
                ..spec
            }));
            let reading = text(&book.reading);
            assert!(reading.contains(why), "{why}: {reading}");
            assert!(!reading.contains("secret"), "{why}");
            assert_eq!(book.author.as_deref(), Some("Ann Author"), "{why}");
        }
        let locked = read(&mobi(&Spec {
            html: b"<p>x</p>",
            encryption: 1,
            ..Spec::default()
        }));
        assert!(text(&locked.report).contains("Protected by DRM (Mobipocket)"));
    }

    #[test]
    fn what_is_not_a_mobipocket_book_is_refused() {
        assert!(render(b"").is_err());
        assert!(render(&[0; 200]).is_err());
        let mut other = book2();
        other[60..68].copy_from_slice(b"TEXtREAd");
        assert!(render(&other).is_err());
        assert!(is_mobi(std::path::Path::new("a/Book.MOBI"), &book2()));
        assert!(is_mobi(std::path::Path::new("b.azw"), &book2()));
        assert!(!is_mobi(std::path::Path::new("b.prc"), &other));
        assert!(!is_mobi(std::path::Path::new("b.txt"), &book2()));
    }

    #[test]
    fn a_file_cut_anywhere_or_with_any_byte_wrong_is_read_or_refused() {
        let whole = book2();
        for n in 0..whole.len() {
            let _ = render(&whole[..n]);
            let _ = picture_bytes(&whole[..n], limits(), "2");
        }
        // Every byte of the headers and of the list of records, each way.
        let text_at = u32::from_be_bytes(whole[86..90].try_into().unwrap()) as usize;
        for at in 60..text_at {
            for value in [0x00, 0x7F, 0x80, 0xFF] {
                let mut bad = whole.clone();
                bad[at] = value;
                let _ = render(&bad);
                let _ = picture_bytes(&bad, limits(), "2");
            }
        }
    }

    #[test]
    fn a_text_larger_than_the_limit_is_cut_and_said_to_be() {
        let body = format!("<p>{}</p>", "word ".repeat(50_000));
        let bytes = mobi(&Spec {
            html: body.as_bytes(),
            ..Spec::default()
        });
        let small = Limits {
            part: 20_000,
            ..limits()
        };
        let book = render_with(&bytes, small, 80, None, &|_| {
            crate::reading::Summary::default()
        })
        .unwrap();
        let words = text(&book.reading).matches("word").count();
        assert!((3000..=4000).contains(&words), "{words}");
        assert!(text(&book.report).contains("Only the start of the book was read"));
    }
}
