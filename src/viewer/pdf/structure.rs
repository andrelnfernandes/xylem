//! What a PDF says of its own structure (docs/plans/viewer-pdf.md, "Sumário,
//! rótulos e links"): the contents (`/Outlines`), the labels of its pages
//! (`/PageLabels`) and the links on a page (`/Annots` of `/Subtype /Link`).
//! Read in the PDF process, on the objects of hayro-syntax.
//!
//! All of it is hostile: every tree walked has a ceiling on its depth and on
//! its entries, and remembers the objects it went through, so a `/Next` or a
//! `/Kids` that leads back does not go round for ever. Texts are cut short;
//! what the screen gets of them is cleaned there.

use std::collections::{HashMap, HashSet};

use hayro::hayro_interpret::util::TransformExt;
use hayro::hayro_syntax::Pdf;
use hayro::hayro_syntax::object::{Array, Dict, MaybeRef, Name, Object, ObjectIdentifier};
use hayro::hayro_syntax::page::Page;
use hayro::kurbo::Point;

use super::protocol::{Entry, Link, Target};

/// The deepest the contents and the trees of names and numbers are walked.
pub const MAX_DEPTH: usize = 32;
/// The most entries of the contents, and of names looked through.
pub const MAX_ENTRIES: usize = 10_000;
/// The most characters of a title, a label prefix or an address.
pub const MAX_TITLE: usize = 256;
pub const MAX_PREFIX: usize = 32;
pub const MAX_URI: usize = 2048;
/// The most links taken from a page.
pub const MAX_LINKS: usize = 1000;

/// What the trees of a PDF say, read once when it opens.
pub struct Structure {
    pub contents: Vec<Entry>,
    /// The label of each page, or none at all when it has no `/PageLabels`.
    pub labels: Vec<String>,
}

/// The pages by their object, for the destinations.
fn page_numbers(pdf: &Pdf) -> HashMap<ObjectIdentifier, usize> {
    pdf.pages()
        .iter()
        .enumerate()
        .filter_map(|(i, p)| Some((p.raw().obj_id()?, i)))
        .collect()
}

pub(super) fn catalog(pdf: &Pdf) -> Option<Dict<'_>> {
    pdf.xref().get::<Dict<'_>>(pdf.xref().root_id())
}

pub fn read(pdf: &Pdf) -> Structure {
    let pages = page_numbers(pdf);
    let names = Names::new(pdf);
    Structure {
        contents: contents(pdf, &pages, &names),
        labels: labels(pdf),
    }
}

/// The text of a PDF string: UTF-16 with its mark, UTF-8 with its mark (PDF
/// 2.0), else PDFDocEncoding. Cut at `max` characters.
pub fn text(bytes: &[u8], max: usize) -> String {
    let all: String = if let Some(utf16) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        let units = utf16
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| u16::from_be_bytes(*p));
        char::decode_utf16(units)
            .take(max)
            .map(|c| c.unwrap_or('\u{FFFD}'))
            .collect()
    } else if let Some(utf8) = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        String::from_utf8_lossy(utf8).chars().take(max).collect()
    } else {
        bytes.iter().take(max).map(|&b| pdf_doc(b)).collect()
    };
    all.chars().take(max).collect()
}

/// A byte of PDFDocEncoding: Latin-1 but for 0x18–0x1F and 0x80–0x9F.
fn pdf_doc(b: u8) -> char {
    const HIGH: [char; 32] = [
        '\u{2022}', '\u{2020}', '\u{2021}', '\u{2026}', '\u{2014}', '\u{2013}', '\u{0192}',
        '\u{2044}', '\u{2039}', '\u{203A}', '\u{2212}', '\u{2030}', '\u{201E}', '\u{201C}',
        '\u{201D}', '\u{2018}', '\u{2019}', '\u{201A}', '\u{2122}', '\u{FB01}', '\u{FB02}',
        '\u{0141}', '\u{0152}', '\u{0160}', '\u{0178}', '\u{017D}', '\u{0131}', '\u{0142}',
        '\u{0153}', '\u{0161}', '\u{017E}', '\u{FFFD}',
    ];
    const LOW: [char; 8] = [
        '\u{02D8}', '\u{02C7}', '\u{02C6}', '\u{02D9}', '\u{02DD}', '\u{02DB}', '\u{02DA}',
        '\u{02DC}',
    ];
    match b {
        0x18..=0x1F => LOW[usize::from(b - 0x18)],
        0x80..=0x9F => HIGH[usize::from(b - 0x80)],
        0xA0 => '\u{20AC}',
        _ => char::from(b),
    }
}

/// A string or a name, as text.
fn string_of(object: &Object<'_>, max: usize) -> Option<String> {
    match object {
        Object::String(s) => Some(text(s.as_bytes(), max)),
        Object::Name(n) => Some(text(n.as_ref(), max)),
        _ => None,
    }
}

/// The named destinations, looked up as needed: `/Dests` of the catalog
/// (PDF 1.1) and the tree `/Names /Dests`.
struct Names<'a> {
    old: Option<Dict<'a>>,
    tree: Option<Dict<'a>>,
}

impl<'a> Names<'a> {
    fn new(pdf: &'a Pdf) -> Self {
        let catalog = catalog(pdf);
        Names {
            old: catalog.as_ref().and_then(|c| c.get::<Dict<'_>>(b"Dests")),
            tree: catalog
                .as_ref()
                .and_then(|c| c.get::<Dict<'_>>(b"Names"))
                .and_then(|n| n.get::<Dict<'_>>(b"Dests")),
        }
    }

    /// The destination named `name`.
    fn find(&self, name: &[u8]) -> Option<Object<'a>> {
        if let Some(old) = &self.old
            && let Some(found) = old.get::<Object<'_>>(name)
        {
            return Some(found);
        }
        let tree = self.tree.clone()?;
        let mut seen = HashSet::new();
        let mut looked = 0;
        find_in_tree(&tree, name, 0, &mut seen, &mut looked)
    }
}

/// `name` in a tree of names: `/Names` pairs in the leaves, `/Kids` above,
/// each kid's `/Limits` saying which names it holds.
fn find_in_tree<'a>(
    node: &Dict<'a>,
    name: &[u8],
    depth: usize,
    seen: &mut HashSet<ObjectIdentifier>,
    looked: &mut usize,
) -> Option<Object<'a>> {
    if depth > MAX_DEPTH {
        return None;
    }
    if let Some(id) = node.obj_id()
        && !seen.insert(id)
    {
        return None;
    }
    if let Some(pairs) = node.get::<Array<'_>>(b"Names") {
        let mut items = pairs.iter::<Object<'_>>();
        while let (Some(key), Some(value)) = (items.next(), items.next()) {
            *looked += 1;
            if *looked > MAX_ENTRIES {
                return None;
            }
            if let Object::String(k) = &key
                && k.as_bytes() == name
            {
                return Some(value);
            }
        }
    }
    let kids = node.get::<Array<'_>>(b"Kids")?;
    for kid in kids.iter::<Dict<'_>>() {
        *looked += 1;
        if *looked > MAX_ENTRIES {
            return None;
        }
        let within = kid.get::<Array<'_>>(b"Limits").is_none_or(|limits| {
            let mut l = limits.iter::<Object<'_>>();
            match (l.next(), l.next()) {
                (Some(Object::String(lo)), Some(Object::String(hi))) => {
                    lo.as_bytes() <= name && name <= hi.as_bytes()
                }
                _ => true,
            }
        });
        if within && let Some(found) = find_in_tree(&kid, name, depth + 1, seen, looked) {
            return Some(found);
        }
    }
    None
}

/// Where a destination leads: the page, and how far down it the place is
/// (from 0 to 1, the page as drawn), when it says.
fn destination(
    pdf: &Pdf,
    pages: &HashMap<ObjectIdentifier, usize>,
    names: &Names<'_>,
    dest: Object<'_>,
) -> Option<(usize, Option<f32>)> {
    let dest = match dest {
        Object::Name(n) => names.find(n.as_ref())?,
        Object::String(s) => names.find(s.as_bytes())?,
        other => other,
    };
    // A named destination may be a dictionary with the array in `/D`.
    let array = match dest {
        Object::Array(a) => a,
        Object::Dict(d) => d.get::<Array<'_>>(b"D")?,
        _ => return None,
    };
    let mut items = array.raw_iter();
    let index = match items.next()? {
        MaybeRef::Ref(r) => *pages.get(&ObjectIdentifier::from(r))?,
        MaybeRef::NotRef(Object::Number(n)) => usize::try_from(n.as_i64()).ok()?,
        _ => return None,
    };
    let page = pdf.pages().get(index)?;
    let kind = match items.next() {
        Some(MaybeRef::NotRef(Object::Name(n))) => n.as_ref().to_vec(),
        _ => Vec::new(),
    };
    let number = |o: Option<MaybeRef<Object<'_>>>| match o {
        Some(MaybeRef::NotRef(Object::Number(n))) => Some(n.as_f64()),
        _ => None,
    };
    let top = match kind.as_slice() {
        b"XYZ" => {
            let _left = items.next();
            number(items.next())
        }
        b"FitH" | b"FitBH" => number(items.next()),
        b"FitR" => {
            let _ = (items.next(), items.next(), items.next());
            number(items.next())
        }
        _ => None,
    };
    let down = top.and_then(|y| down_the_page(page, y));
    Some((index, down))
}

/// How far down the page as drawn (with its `/Rotate`) a point at height
/// `y` of its user space is, from 0 to 1.
fn down_the_page(page: &Page<'_>, y: f64) -> Option<f32> {
    let (_, high) = page.render_dimensions();
    let left = page.intersected_crop_box().x0;
    let p = page.initial_transform(true).to_kurbo() * Point::new(left, y);
    let down = p.y / f64::from(high);
    down.is_finite().then(|| down.clamp(0.0, 1.0) as f32)
}

/// The destination of an outline item or a link: `/Dest`, or `/A` with
/// `/S /GoTo`.
fn goes_to<'a>(item: &Dict<'a>) -> Option<Object<'a>> {
    if let Some(dest) = item.get::<Object<'_>>(b"Dest") {
        return Some(dest);
    }
    let action = item.get::<Dict<'_>>(b"A")?;
    let kind = action.get::<Name<'_>>(b"S")?;
    (kind.as_ref() == b"GoTo")
        .then(|| action.get::<Object<'_>>(b"D"))
        .flatten()
}

/// The contents: the items in order, each with its depth.
fn contents(pdf: &Pdf, pages: &HashMap<ObjectIdentifier, usize>, names: &Names<'_>) -> Vec<Entry> {
    let Some(first) = catalog(pdf)
        .and_then(|c| c.get::<Dict<'_>>(b"Outlines"))
        .and_then(|o| o.get::<Dict<'_>>(b"First"))
    else {
        return Vec::new();
    };
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    // The items still to go through: a stack of the next sibling at each
    // depth, so a deep tree takes no stack of the program.
    let mut stack: Vec<(Dict<'_>, usize)> = vec![(first, 0)];
    while let Some((item, depth)) = stack.pop() {
        if out.len() >= MAX_ENTRIES {
            break;
        }
        if let Some(id) = item.obj_id()
            && !seen.insert(id)
        {
            continue;
        }
        let title = item
            .get::<Object<'_>>(b"Title")
            .and_then(|t| string_of(&t, MAX_TITLE))
            .unwrap_or_default();
        let place = goes_to(&item).and_then(|d| destination(pdf, pages, names, d));
        out.push(Entry {
            depth: depth.min(255) as u8,
            title,
            page: place.map(|(p, _)| p as u32),
            down: place.and_then(|(_, d)| d),
        });
        // The next sibling after the children: pushed first.
        if let Some(next) = item.get::<Dict<'_>>(b"Next") {
            stack.push((next, depth));
        }
        if depth + 1 < MAX_DEPTH
            && let Some(child) = item.get::<Dict<'_>>(b"First")
        {
            stack.push((child, depth + 1));
        }
    }
    out
}

/// The label of each page (`/PageLabels`, a tree of numbers): empty when it
/// has none.
fn labels(pdf: &Pdf) -> Vec<String> {
    let count = pdf.pages().len();
    let Some(tree) = catalog(pdf).and_then(|c| c.get::<Dict<'_>>(b"PageLabels")) else {
        return Vec::new();
    };
    let mut ranges: Vec<(usize, Option<Dict<'_>>)> = Vec::new();
    let mut seen = HashSet::new();
    let mut looked = 0;
    collect_numbers(&tree, 0, &mut seen, &mut looked, &mut ranges);
    if ranges.is_empty() {
        return Vec::new();
    }
    ranges.sort_by_key(|(start, _)| *start);
    let mut out = Vec::with_capacity(count);
    for page in 0..count {
        let Some((start, style)) = ranges.iter().rev().find(|(s, _)| *s <= page) else {
            out.push((page + 1).to_string());
            continue;
        };
        out.push(label(page - start, style.as_ref()));
    }
    out
}

/// The pairs of a tree of numbers: the first page of each range, and how it
/// is labelled.
fn collect_numbers<'a>(
    node: &Dict<'a>,
    depth: usize,
    seen: &mut HashSet<ObjectIdentifier>,
    looked: &mut usize,
    out: &mut Vec<(usize, Option<Dict<'a>>)>,
) {
    if depth > MAX_DEPTH {
        return;
    }
    if let Some(id) = node.obj_id()
        && !seen.insert(id)
    {
        return;
    }
    if let Some(pairs) = node.get::<Array<'_>>(b"Nums") {
        let mut items = pairs.iter::<Object<'_>>();
        while let (Some(key), Some(value)) = (items.next(), items.next()) {
            *looked += 1;
            if *looked > MAX_ENTRIES {
                return;
            }
            if let Object::Number(n) = key
                && let Ok(start) = usize::try_from(n.as_i64())
            {
                out.push((start, value.into_dict()));
            }
        }
    }
    if let Some(kids) = node.get::<Array<'_>>(b"Kids") {
        for kid in kids.iter::<Dict<'_>>() {
            *looked += 1;
            if *looked > MAX_ENTRIES {
                return;
            }
            collect_numbers(&kid, depth + 1, seen, looked, out);
        }
    }
}

/// The label of the page `nth` (from 0) of a range labelled by `style`:
/// its prefix and its number in the range's style, from its `/St`.
fn label(nth: usize, style: Option<&Dict<'_>>) -> String {
    let prefix = style
        .and_then(|s| s.get::<Object<'_>>(b"P"))
        .and_then(|p| string_of(&p, MAX_PREFIX))
        .unwrap_or_default();
    let start = style
        .and_then(|s| s.get::<i32>(b"St"))
        .filter(|s| *s >= 1)
        .unwrap_or(1);
    let number = u64::try_from(start).unwrap_or(1).saturating_add(nth as u64);
    let kind = style.and_then(|s| s.get::<Name<'_>>(b"S"));
    let numeral = match kind.as_ref().map(|n| n.as_ref()) {
        Some(b"D") => number.to_string(),
        Some(b"R") => roman(number),
        Some(b"r") => roman(number).to_lowercase(),
        Some(b"A") => letters(number),
        Some(b"a") => letters(number).to_lowercase(),
        _ => String::new(),
    };
    format!("{prefix}{numeral}")
}

/// A number in Roman numerals; past 3999, its digits.
pub fn roman(n: u64) -> String {
    if n == 0 || n > 3999 {
        return n.to_string();
    }
    let table = [
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut left = n;
    let mut out = String::new();
    for (value, digits) in table {
        while left >= value {
            out.push_str(digits);
            left -= value;
        }
    }
    out
}

/// A number in letters, as PDF labels count them: A to Z, then AA to ZZ,
/// AAA... (the letter repeated). Past 26 × 10, its digits.
pub fn letters(n: u64) -> String {
    if n == 0 || n > 26 * 10 {
        return n.to_string();
    }
    let letter = char::from(b'A' + ((n - 1) % 26) as u8);
    std::iter::repeat_n(letter, ((n - 1) / 26 + 1) as usize).collect()
}

/// The links on page `index`: where each is, from 0 to 1 on the page as
/// drawn (with its `/Rotate`, y down), and where it leads.
pub fn links(pdf: &Pdf, index: usize) -> Vec<Link> {
    let Some(page) = pdf.pages().get(index) else {
        return Vec::new();
    };
    let Some(annots) = page.raw().get::<Array<'_>>(b"Annots") else {
        return Vec::new();
    };
    let pages = page_numbers(pdf);
    let names = Names::new(pdf);
    let (w, h) = page.render_dimensions();
    let (w, h) = (f64::from(w), f64::from(h));
    let to_page = page.initial_transform(true).to_kurbo();
    let mut out = Vec::new();
    for annot in annots.iter::<Dict<'_>>().take(MAX_ENTRIES) {
        if out.len() >= MAX_LINKS {
            break;
        }
        if annot
            .get::<Name<'_>>(b"Subtype")
            .is_none_or(|s| s.as_ref() != b"Link")
        {
            continue;
        }
        let Some(rect) = annot.get::<hayro::hayro_syntax::object::Rect>(b"Rect") else {
            continue;
        };
        let a = to_page * Point::new(rect.x0, rect.y0);
        let b = to_page * Point::new(rect.x1, rect.y1);
        let area = (
            (a.x.min(b.x) / w) as f32,
            (a.y.min(b.y) / h) as f32,
            (a.x.max(b.x) / w) as f32,
            (a.y.max(b.y) / h) as f32,
        );
        if ![area.0, area.1, area.2, area.3]
            .iter()
            .all(|v| v.is_finite())
        {
            continue;
        }
        let target = if let Some(dest) = goes_to(&annot) {
            match destination(pdf, &pages, &names, dest) {
                Some((page, down)) => Target::Page {
                    page: page as u32,
                    down,
                },
                None => continue,
            }
        } else if let Some(action) = annot.get::<Dict<'_>>(b"A") {
            let kind = action
                .get::<Name<'_>>(b"S")
                .map(|n| text(n.as_ref(), 32))
                .unwrap_or_default();
            if kind == "URI" {
                match action
                    .get::<Object<'_>>(b"URI")
                    .and_then(|u| string_of(&u, MAX_URI))
                {
                    Some(uri) => Target::Uri(uri),
                    None => continue,
                }
            } else {
                Target::Other(kind)
            }
        } else {
            continue;
        };
        out.push(Link { area, target });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roman_numerals_and_letters_as_pdf_counts_them() {
        assert_eq!(roman(1), "I");
        assert_eq!(roman(4), "IV");
        assert_eq!(roman(1994), "MCMXCIV");
        assert_eq!(roman(3999), "MMMCMXCIX");
        assert_eq!(roman(4000), "4000");
        assert_eq!(roman(u64::MAX), u64::MAX.to_string());
        assert_eq!(letters(1), "A");
        assert_eq!(letters(26), "Z");
        assert_eq!(letters(27), "AA");
        assert_eq!(letters(53), "AAA");
        assert_eq!(letters(261), "261");
    }

    #[test]
    fn pdf_strings_become_text_in_their_encoding() {
        assert_eq!(text(b"Cap\xedtulo", 100), "Capítulo");
        assert_eq!(
            text(b"\x8dquoted\x8e \x80", 100),
            "\u{201C}quoted\u{201D} \u{2022}"
        );
        assert_eq!(text(&[0xFE, 0xFF, 0x00, 0x41, 0x00, 0xE7], 100), "Aç");
        assert_eq!(text(&[0xFE, 0xFF, 0xD8, 0x00], 100), "\u{FFFD}");
        assert_eq!(text(b"\xEF\xBB\xBFa\xC3\xA7", 100), "aç");
        assert_eq!(text(b"abcdef", 3), "abc");
        let long: Vec<u8> = std::iter::once(0xFE)
            .chain(std::iter::once(0xFF))
            .chain(std::iter::repeat_n([0, b'x'], 10_000).flatten())
            .collect();
        assert_eq!(text(&long, MAX_TITLE).chars().count(), MAX_TITLE);
    }
}

#[cfg(test)]
mod pdfs {
    use super::*;
    use crate::viewer::pdf::testing::{raw, stream};

    fn open(objects: &[(u32, String)]) -> Pdf {
        Pdf::new(raw(objects)).unwrap()
    }

    /// Three pages of 600 x 800 points; the first has three links.
    fn book(catalog_extra: &str, more: &[(u32, String)]) -> Pdf {
        let page = |annots: &str| {
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800] /Contents 6 0 R {annots} >>"
            )
        };
        let mut objects = vec![
            (
                1,
                format!("<< /Type /Catalog /Pages 2 0 R {catalog_extra} >>"),
            ),
            (
                2,
                "<< /Type /Pages /Kids [3 0 R 4 0 R 5 0 R] /Count 3 >>".into(),
            ),
            (3, page("/Annots [7 0 R 8 0 R 9 0 R]")),
            (4, page("")),
            (5, page("")),
            (6, stream("0 0 0 rg 0 0 100 100 re f")),
            (
                7,
                "<< /Type /Annot /Subtype /Link /Rect [0 0 100 100] /Dest [5 0 R /XYZ 0 400 0] >>"
                    .into(),
            ),
            (
                8,
                "<< /Type /Annot /Subtype /Link /Rect [100 700 200 800] \
                 /A << /S /URI /URI (https://example.com) >> >>"
                    .into(),
            ),
            (
                9,
                "<< /Type /Annot /Subtype /Link /Rect [0 0 600 800] \
                 /A << /S /Launch /F (calc.exe) >> >>"
                    .into(),
            ),
        ];
        objects.extend_from_slice(more);
        open(&objects)
    }

    #[test]
    fn the_contents_labels_and_links_of_a_pdf() {
        let pdf = book(
            "/Outlines 10 0 R /Names << /Dests 20 0 R >> \
             /PageLabels << /Nums [0 << /S /r >> 2 << /S /D /P (A-) >>] >>",
            &[
                (10, "<< /First 11 0 R /Last 12 0 R >>".into()),
                (
                    11,
                    "<< /Title (One) /Parent 10 0 R /Next 12 0 R \
                     /Dest [4 0 R /XYZ 0 800 0] /First 13 0 R >>"
                        .into(),
                ),
                (
                    12,
                    "<< /Title <FEFF0044006F00690073> /Parent 10 0 R \
                     /A << /S /GoTo /D (named) >> >>"
                        .into(),
                ),
                (
                    13,
                    "<< /Title (Sub) /Parent 11 0 R /Dest [5 0 R /Fit] >>".into(),
                ),
                (20, "<< /Names [(named) [5 0 R /XYZ 0 200 0]] >>".into()),
            ],
        );
        let s = read(&pdf);
        let got: Vec<(u8, &str, Option<u32>, Option<f32>)> = s
            .contents
            .iter()
            .map(|e| (e.depth, e.title.as_str(), e.page, e.down))
            .collect();
        assert_eq!(
            got,
            [
                (0, "One", Some(1), Some(0.0)),
                (1, "Sub", Some(2), None),
                (0, "Dois", Some(2), Some(0.75)),
            ]
        );
        assert_eq!(s.labels, ["i", "ii", "A-1"]);
        let links = links(&pdf, 0);
        assert_eq!(links.len(), 3);
        let near = |a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)| {
            [(a.0, b.0), (a.1, b.1), (a.2, b.2), (a.3, b.3)]
                .iter()
                .all(|(x, y)| (x - y).abs() < 1e-4)
        };
        assert!(
            near(links[0].area, (0.0, 0.875, 1.0 / 6.0, 1.0)),
            "{links:?}"
        );
        assert_eq!(
            links[0].target,
            Target::Page {
                page: 2,
                down: Some(0.5)
            }
        );
        assert!(near(links[1].area, (1.0 / 6.0, 0.0, 1.0 / 3.0, 0.125)));
        assert_eq!(links[1].target, Target::Uri("https://example.com".into()));
        assert_eq!(links[2].target, Target::Other("Launch".into()));
        assert!(super::links(&pdf, 1).is_empty());
        assert!(super::links(&pdf, 9).is_empty());
    }

    #[test]
    fn trees_that_go_round_or_too_deep_end() {
        // Each item's /Next is the other: two items, once each.
        let pdf = book(
            "/Outlines 10 0 R",
            &[
                (10, "<< /First 11 0 R >>".into()),
                (11, "<< /Title (A) /Next 12 0 R >>".into()),
                (12, "<< /Title (B) /Next 11 0 R /First 11 0 R >>".into()),
            ],
        );
        let titles: Vec<String> = read(&pdf).contents.into_iter().map(|e| e.title).collect();
        assert_eq!(titles, ["A", "B"]);
        // A hundred levels: cut at MAX_DEPTH.
        let mut more = vec![(10, "<< /First 100 0 R >>".to_string())];
        for n in 100..200 {
            more.push((n, format!("<< /Title (L{n}) /First {} 0 R >>", n + 1)));
        }
        let pdf = book("/Outlines 10 0 R", &more);
        let contents = read(&pdf).contents;
        assert_eq!(contents.len(), MAX_DEPTH);
        assert!(contents.iter().all(|e| usize::from(e.depth) < MAX_DEPTH));
        // A tree of names whose kid is itself, and labels whose kid is too.
        let pdf = book(
            "/Outlines 10 0 R /Names << /Dests 20 0 R >> /PageLabels 30 0 R",
            &[
                (10, "<< /First 11 0 R >>".into()),
                (11, "<< /Title (X) /Dest (nowhere) >>".into()),
                (20, "<< /Kids [20 0 R] >>".into()),
                (
                    30,
                    "<< /Kids [30 0 R] /Nums [0 << /S /A /St 2147483647 >>] >>".into(),
                ),
            ],
        );
        let s = read(&pdf);
        assert_eq!(s.contents[0].page, None);
        // A start past the letters: its digits.
        assert_eq!(s.labels[0], "2147483647");
    }
}
