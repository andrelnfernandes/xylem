//! What a PDF says of itself (docs/plans/viewer-pdf.md, "`R`, o relatório e
//! o Autoview"): how its pages go together, its `/Info`, how it is
//! encrypted, and what it could do that the viewer never does (JavaScript,
//! programs started, files inside it, forms, links outside). Read in the PDF
//! process, on the objects of hayro-syntax.
//!
//! All of it is hostile: the trees walked keep to the ceilings of
//! [`super::structure`], the pages are looked through only for a while, and
//! every text is cut short; the screen cleans what it shows of them.

use std::collections::HashSet;
use std::time::Instant;

use hayro::hayro_syntax::Pdf;
use hayro::hayro_syntax::object::{Array, Dict, Name, Object, ObjectIdentifier, Stream};

use super::protocol::{Fact, Layout, MAX_FACTS};
use super::structure::{MAX_DEPTH, MAX_ENTRIES, catalog, text};

/// The most addresses and files inside told one by one.
pub const MAX_LISTED: usize = 50;
/// The most annotations looked at, in all the pages.
pub const MAX_ANNOTATIONS: usize = 100_000;
/// The most characters of a text of the report.
const MAX_TEXT: usize = 256;

/// `/PageLayout`, and whether it is read from right to left.
pub fn layout(pdf: &Pdf) -> (Layout, bool) {
    let Some(catalog) = catalog(pdf) else {
        return (Layout::Unsaid, false);
    };
    let layout = catalog
        .get::<Name<'_>>(b"PageLayout")
        .map(|n| Layout::from_name(n.as_ref()))
        .unwrap_or_default();
    let rtl = catalog
        .get::<Dict<'_>>(b"ViewerPreferences")
        .and_then(|v| v.get::<Name<'_>>(b"Direction"))
        .is_some_and(|d| d.as_ref() == b"R2L");
    (layout, rtl)
}

/// The facts of the report, the pages looked through until `deadline`.
pub fn read(pdf: &Pdf, deadline: Instant) -> Vec<(Fact, String)> {
    let mut out = Vec::new();
    let m = pdf.metadata();
    for (fact, value) in [
        (Fact::Title, &m.title),
        (Fact::Author, &m.author),
        (Fact::Subject, &m.subject),
        (Fact::Keywords, &m.keywords),
        (Fact::Creator, &m.creator),
        (Fact::Producer, &m.producer),
    ] {
        if let Some(bytes) = value {
            let said = text(bytes, MAX_TEXT).trim().to_string();
            if !said.is_empty() {
                out.push((fact, said));
            }
        }
    }
    for (fact, date) in [
        (Fact::Created, m.creation_date),
        (Fact::Modified, m.modification_date),
    ] {
        if let Some(d) = date {
            out.push((
                fact,
                format!(
                    "{:04}-{:02}-{:02} {:02}:{:02}",
                    d.year, d.month, d.day, d.hour, d.minute
                ),
            ));
        }
    }
    let data: &[u8] = pdf.data().as_ref();
    if let Some((how, restricted)) = encryption(pdf, data) {
        out.push((Fact::Encryption, how));
        if !restricted.is_empty() {
            out.push((Fact::Restricted, restricted));
        }
    }
    let mut actions = Actions::default();
    let catalog = catalog(pdf);
    if let Some(c) = &catalog {
        let names = c.get::<Dict<'_>>(b"Names");
        if names
            .as_ref()
            .is_some_and(|n| n.contains_key(b"JavaScript"))
        {
            out.push((Fact::JavaScript, "in its names, run on opening".into()));
        }
        if let Some(open) = c.get::<Dict<'_>>(b"OpenAction") {
            match kind(&open).as_deref() {
                Some(b"JavaScript") => out.push((Fact::JavaScript, "on opening".into())),
                Some(b"Launch") => out.push((Fact::Launch, "on opening".into())),
                _ => {}
            }
        }
        if let Some(aa) = c.get::<Dict<'_>>(b"AA") {
            actions.look_at_all(&aa);
        }
        if let Some(tree) = names.and_then(|n| n.get::<Dict<'_>>(b"EmbeddedFiles")) {
            let mut files = Vec::new();
            let mut seen = HashSet::new();
            let mut looked = 0;
            all_names(&tree, 0, &mut seen, &mut looked, &mut files);
            let count = files.len();
            for file in files.iter().take(MAX_LISTED) {
                out.push((Fact::Attached, attached(file)));
            }
            if count > MAX_LISTED {
                out.push((Fact::Attached, format!("and {} more", count - MAX_LISTED)));
            }
        }
        if let Some(form) = c.get::<Dict<'_>>(b"AcroForm") {
            let fields = form
                .get::<Array<'_>>(b"Fields")
                .map_or(0, |f| f.iter::<Object<'_>>().take(MAX_ENTRIES).count());
            let xfa = if form.contains_key(b"XFA") {
                ", with XFA (not shown)"
            } else {
                ""
            };
            out.push((Fact::Form, format!("{fields} fields{xfa}")));
        }
    }
    let mut annotations = 0;
    let mut unfinished = false;
    for page in pdf.pages().iter() {
        if Instant::now() > deadline || annotations >= MAX_ANNOTATIONS {
            unfinished = true;
            break;
        }
        let raw = page.raw();
        if let Some(aa) = raw.get::<Dict<'_>>(b"AA") {
            actions.look_at_all(&aa);
        }
        let Some(annots) = raw.get::<Array<'_>>(b"Annots") else {
            continue;
        };
        for annot in annots.iter::<Dict<'_>>() {
            annotations += 1;
            if annotations >= MAX_ANNOTATIONS {
                break;
            }
            if let Some(action) = annot.get::<Dict<'_>>(b"A") {
                actions.look_at(&action);
            }
            if let Some(aa) = annot.get::<Dict<'_>>(b"AA") {
                actions.look_at_all(&aa);
            }
        }
    }
    if actions.javascript > 0 {
        out.push((
            Fact::JavaScript,
            format!(
                "in {} actions of the pages and the document",
                actions.javascript
            ),
        ));
    }
    if actions.launch > 0 {
        out.push((Fact::Launch, format!("in {} actions", actions.launch)));
    }
    if !actions.addresses.is_empty() {
        out.push((Fact::Addresses, actions.addresses.len().to_string()));
        for address in actions.addresses.iter().take(MAX_LISTED) {
            out.push((Fact::Address, address.clone()));
        }
    }
    let updates = updates(data);
    if updates > 1 {
        out.push((Fact::Updates, (updates - 1).to_string()));
    }
    if unfinished {
        out.push((Fact::Unfinished, String::new()));
    }
    out.truncate(MAX_FACTS);
    out
}

/// The kind of an action, its `/S`.
fn kind(action: &Dict<'_>) -> Option<Vec<u8>> {
    action.get::<Name<'_>>(b"S").map(|n| n.as_ref().to_vec())
}

/// What the actions of the document, its pages and their annotations do.
#[derive(Default)]
struct Actions {
    javascript: usize,
    launch: usize,
    /// The addresses outside, once each, in the order found.
    addresses: Vec<String>,
    seen: HashSet<String>,
}

impl Actions {
    fn look_at(&mut self, action: &Dict<'_>) {
        match kind(action).as_deref() {
            Some(b"JavaScript") => self.javascript += 1,
            Some(b"Launch") => self.launch += 1,
            Some(b"URI") => {
                if self.seen.len() < MAX_ENTRIES
                    && let Some(Object::String(s)) = action.get::<Object<'_>>(b"URI")
                {
                    let uri = text(s.as_bytes(), super::structure::MAX_URI);
                    if self.seen.insert(uri.clone()) {
                        self.addresses.push(uri);
                    }
                }
            }
            _ => {}
        }
    }

    /// The actions of an `/AA`: one for each event.
    fn look_at_all(&mut self, aa: &Dict<'_>) {
        for key in aa.keys().take(32).collect::<Vec<_>>() {
            if let Some(action) = aa.get::<Dict<'_>>(key.as_ref()) {
                self.look_at(&action);
            }
        }
    }
}

/// The values of a tree of names, in order: `/Names` pairs in the leaves,
/// `/Kids` above.
fn all_names<'a>(
    node: &Dict<'a>,
    depth: usize,
    seen: &mut HashSet<ObjectIdentifier>,
    looked: &mut usize,
    out: &mut Vec<(Vec<u8>, Object<'a>)>,
) {
    if depth > MAX_DEPTH {
        return;
    }
    if let Some(id) = node.obj_id()
        && !seen.insert(id)
    {
        return;
    }
    if let Some(pairs) = node.get::<Array<'_>>(b"Names") {
        let mut items = pairs.iter::<Object<'_>>();
        while let (Some(key), Some(value)) = (items.next(), items.next()) {
            *looked += 1;
            if *looked > MAX_ENTRIES {
                return;
            }
            let key = match key {
                Object::String(k) => k.as_bytes().to_vec(),
                _ => Vec::new(),
            };
            out.push((key, value));
        }
    }
    if let Some(kids) = node.get::<Array<'_>>(b"Kids") {
        for kid in kids.iter::<Dict<'_>>() {
            *looked += 1;
            if *looked > MAX_ENTRIES {
                return;
            }
            all_names(&kid, depth + 1, seen, looked, out);
        }
    }
}

/// A file inside the PDF: its name, and the size it says it has.
fn attached((key, value): &(Vec<u8>, Object<'_>)) -> String {
    let spec = match value {
        Object::Dict(d) => Some(d.clone()),
        _ => None,
    };
    let named = |k: &[u8]| match spec.as_ref()?.get::<Object<'_>>(k)? {
        Object::String(s) => Some(text(s.as_bytes(), MAX_TEXT)),
        _ => None,
    };
    let name = named(b"UF")
        .or_else(|| named(b"F"))
        .filter(|n| !n.trim().is_empty())
        .unwrap_or_else(|| text(key, MAX_TEXT));
    let size = spec
        .as_ref()
        .and_then(|s| s.get::<Dict<'_>>(b"EF"))
        .and_then(|ef| ef.get::<Stream<'_>>(b"F"))
        .and_then(|f| f.dict().get::<Dict<'_>>(b"Params"))
        .and_then(|p| p.get::<i64>(b"Size"))
        .filter(|&n| n >= 0);
    match size {
        Some(n) => format!("{name} ({n} bytes, as it says)"),
        None => format!("{name} (size not said)"),
    }
}

/// How it is encrypted, and what its owner does not allow; `None`, not
/// encrypted. hayro does not tell: the last `/Encrypt` of the file (in its
/// trailer, or the dictionary of its cross-reference stream) leads to it.
fn encryption(pdf: &Pdf, data: &[u8]) -> Option<(String, String)> {
    let dict = memchr::memmem::rfind_iter(data, b"/Encrypt").find_map(|at| {
        let after = &data[at + b"/Encrypt".len()..];
        // `/EncryptMetadata` is another name.
        if after
            .first()
            .is_some_and(|b| !(b.is_ascii_whitespace() || *b == 0 || *b == b'<'))
        {
            return None;
        }
        let start = after
            .iter()
            .position(|b| !(b.is_ascii_whitespace() || *b == 0))?;
        if after[start] == b'<' {
            // A dictionary in place: encrypted, how not read.
            return Some(None);
        }
        let (number, generation) = reference(after)?;
        let dict = pdf
            .xref()
            .get::<Dict<'_>>(ObjectIdentifier::new(number, generation))?;
        dict.contains_key(b"Filter").then_some(Some(dict))
    })?;
    let Some(dict) = dict else {
        return Some(("yes (the method was not read)".into(), String::new()));
    };
    let filter = dict
        .get::<Name<'_>>(b"Filter")
        .map(|n| text(n.as_ref(), 32))
        .unwrap_or_default();
    let v = dict.get::<i64>(b"V").unwrap_or(0);
    let r = dict.get::<i64>(b"R").unwrap_or(0);
    let bits = dict.get::<i64>(b"Length").unwrap_or(40);
    let method = match v {
        1 => "RC4, 40 bits".to_string(),
        2 | 3 => format!("RC4, {bits} bits"),
        4 => {
            let cfm = dict
                .get::<Dict<'_>>(b"CF")
                .and_then(|cf| cf.get::<Dict<'_>>(b"StdCF"))
                .and_then(|std| std.get::<Name<'_>>(b"CFM"))
                .map(|n| n.as_ref().to_vec());
            match cfm.as_deref() {
                Some(b"AESV2") => "AES, 128 bits".into(),
                Some(b"V2") => "RC4, 128 bits".into(),
                _ => "a method of version 4".into(),
            }
        }
        5 => "AES, 256 bits".into(),
        _ => format!("an unknown method (version {v})"),
    };
    let handler = if filter == "Standard" {
        String::new()
    } else {
        format!(", by {filter}")
    };
    let how = format!("{method}, revision {r}{handler}");
    let p = dict.get::<i64>(b"P").unwrap_or(-1);
    let restricted: Vec<&str> = [
        (1 << 2, "printing"),
        (1 << 3, "changing"),
        (1 << 4, "copying"),
        (1 << 5, "notes and forms"),
    ]
    .into_iter()
    .filter(|(bit, _)| p & bit == 0)
    .map(|(_, what)| what)
    .collect();
    Some((how, restricted.join(", ")))
}

/// `12 0 R`, after white space: the object and its generation.
fn reference(bytes: &[u8]) -> Option<(u32, i32)> {
    let mut words = bytes
        .iter()
        .take(64)
        .copied()
        .collect::<Vec<_>>()
        .split(|b| b.is_ascii_whitespace() || *b == 0)
        .filter(|w| !w.is_empty())
        .map(<[u8]>::to_vec)
        .take(3)
        .collect::<Vec<_>>()
        .into_iter();
    let number = std::str::from_utf8(&words.next()?).ok()?.parse().ok()?;
    let generation = std::str::from_utf8(&words.next()?).ok()?.parse().ok()?;
    (words.next()?.first() == Some(&b'R')).then_some((number, generation))
}

/// How many times the file was written: each `startxref` that points
/// somewhere (a linearized PDF has one more, pointing at 0).
fn updates(data: &[u8]) -> usize {
    memchr::memmem::find_iter(data, b"startxref")
        .filter(|&at| {
            let after = &data[at + b"startxref".len()..];
            let digits: Vec<u8> = after
                .iter()
                .take(32)
                .copied()
                .skip_while(u8::is_ascii_whitespace)
                .take_while(u8::is_ascii_digit)
                .collect();
            !digits.is_empty() && digits.iter().any(|&d| d != b'0')
        })
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewer::pdf::testing::{self, raw, raw_with, stream};
    use std::time::Duration;

    fn later() -> Instant {
        Instant::now() + Duration::from_secs(60)
    }

    fn said(facts: &[(Fact, String)], which: Fact) -> Vec<&str> {
        facts
            .iter()
            .filter(|(f, _)| *f == which)
            .map(|(_, t)| t.as_str())
            .collect()
    }

    /// Two pages, the catalog with `catalog`, and more objects.
    fn two_pages(catalog: &str, more: &[(u32, String)], trailer: &str) -> Pdf {
        let mut objects = vec![
            (1, format!("<< /Type /Catalog /Pages 2 0 R {catalog} >>")),
            (2, "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>".into()),
            (
                3,
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Contents 5 0 R \
                 /Annots [6 0 R 7 0 R 8 0 R] /AA << /O << /S /JavaScript /JS (app.alert(1)) >> >> >>"
                    .into(),
            ),
            (
                4,
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Contents 5 0 R >>".into(),
            ),
            (5, stream("0 0 0 rg 0 0 100 100 re f")),
            (
                6,
                "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] \
                 /A << /S /URI /URI (https://example.com/a) >> >>"
                    .into(),
            ),
            (
                7,
                "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] \
                 /A << /S /URI /URI (https://example.com/a) >> >>"
                    .into(),
            ),
            (
                8,
                "<< /Type /Annot /Subtype /Link /Rect [0 0 10 10] /A << /S /Launch /F (calc.exe) >> >>"
                    .into(),
            ),
        ];
        objects.extend_from_slice(more);
        Pdf::new(raw_with(&objects, trailer)).unwrap()
    }

    #[test]
    fn the_layout_and_the_direction_come_from_the_catalog() {
        let pdf = two_pages(
            "/PageLayout /TwoPageLeft /ViewerPreferences << /Direction /R2L >>",
            &[],
            "",
        );
        assert_eq!(layout(&pdf), (Layout::TwoPageLeft, true));
        let pdf = two_pages("/PageLayout /Whatever", &[], "");
        assert_eq!(layout(&pdf), (Layout::Unsaid, false));
    }

    #[test]
    fn what_a_pdf_says_of_itself_and_what_it_could_do() {
        let pdf = two_pages(
            "/Names << /JavaScript << /Names [] >> /EmbeddedFiles 20 0 R >> \
             /OpenAction << /S /JavaScript /JS (x) >> \
             /AcroForm << /Fields [] /XFA 30 0 R >>",
            &[
                (
                    9,
                    "<< /Title (Um t\\355tulo) /Author <FEFF0041006E0061> \
                     /CreationDate (D:20240301102030+03'00') >>"
                        .into(),
                ),
                (
                    20,
                    "<< /Names [(a.exe) << /Type /Filespec /UF (a.exe) /EF << /F 21 0 R >> >> \
                     (b) << /Type /Filespec >>] >>"
                        .into(),
                ),
                (
                    21,
                    "<< /Length 2 /Params << /Size 2 >> >>\nstream\nMZ\nendstream".into(),
                ),
                (30, stream("<xdp/>")),
            ],
            "/Info 9 0 R",
        );
        let facts = read(&pdf, later());
        assert_eq!(said(&facts, Fact::Title), ["Um título"]);
        assert_eq!(said(&facts, Fact::Author), ["Ana"]);
        assert_eq!(said(&facts, Fact::Created), ["2024-03-01 10:20"]);
        assert_eq!(
            said(&facts, Fact::JavaScript),
            [
                "in its names, run on opening",
                "on opening",
                "in 1 actions of the pages and the document"
            ]
        );
        assert_eq!(said(&facts, Fact::Launch), ["in 1 actions"]);
        assert_eq!(
            said(&facts, Fact::Attached),
            ["a.exe (2 bytes, as it says)", "b (size not said)"]
        );
        assert_eq!(said(&facts, Fact::Form), ["0 fields, with XFA (not shown)"]);
        // The same address twice is told once.
        assert_eq!(said(&facts, Fact::Addresses), ["1"]);
        assert_eq!(said(&facts, Fact::Address), ["https://example.com/a"]);
        assert!(said(&facts, Fact::Encryption).is_empty());
        assert!(said(&facts, Fact::Unfinished).is_empty());
        // Past the time, the pages are left: it says so.
        let facts = read(&pdf, Instant::now() - Duration::from_secs(1));
        assert!(said(&facts, Fact::Address).is_empty());
        assert_eq!(said(&facts, Fact::Unfinished), [""]);
    }

    #[test]
    fn a_plain_pdf_says_little() {
        let pdf = Pdf::new(raw(&[
            (1, "<< /Type /Catalog /Pages 2 0 R >>".into()),
            (2, "<< /Type /Pages /Kids [] /Count 0 >>".into()),
        ]))
        .unwrap();
        assert_eq!(read(&pdf, later()), []);
    }

    #[test]
    fn how_a_pdf_is_encrypted_and_what_it_does_not_allow() {
        let bytes = testing::encrypted(&[(testing::SQUARE, false)], "sesame");
        let pdf = Pdf::new_with_password(bytes, "sesame").unwrap();
        let facts = read(&pdf, later());
        assert_eq!(said(&facts, Fact::Encryption), ["RC4, 40 bits, revision 2"]);
        // `/P -4`: everything allowed.
        assert!(said(&facts, Fact::Restricted).is_empty());
        let data = b"trailer << /Encrypt << /Filter /Standard >> >>";
        let pdf = two_pages("", &[], "");
        assert_eq!(
            encryption(&pdf, data),
            Some(("yes (the method was not read)".into(), String::new()))
        );
        // A name that only starts so, and a reference to no such object.
        assert_eq!(
            encryption(&pdf, b"/EncryptMetadata false /Encrypt 99 0 R"),
            None
        );
    }

    #[test]
    fn references_and_updates_are_read_from_the_bytes() {
        assert_eq!(reference(b" 12 0 R >>"), Some((12, 0)));
        assert_eq!(reference(b"\n7 2 R"), Some((7, 2)));
        assert_eq!(reference(b" 12 0 obj"), None);
        assert_eq!(reference(b" x 0 R"), None);
        assert_eq!(updates(b"startxref\n0\n%%EOF startxref\n123\n%%EOF"), 1);
        assert_eq!(updates(b"startxref 9 startxref 10 startxref"), 2);
    }
}
