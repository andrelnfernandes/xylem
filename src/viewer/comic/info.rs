//! `ComicInfo.xml` (docs/plans/viewer-comics.md, stage 5): what the comic
//! says of itself, in the format of ComicRack.
//!
//! It is hostile XML and read as the parts of a book are: up to [`MAX_XML`]
//! bytes, no DTD read or fetched, no entities of its own (see
//! `package::Xml`). Only the fields known are read, each cut to
//! [`MAX_FIELD`] characters, with no control characters, and the pages to
//! [`MAX_PAGES`].

use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::super::package::{Ev, Xml, attr};
use crate::archive::{Entry, EntryKind};

/// The most bytes of the file read.
pub const MAX_XML: u64 = 1 << 20;
/// The most characters kept of a field.
pub const MAX_FIELD: usize = 200;
/// The most pages of `Pages` read.
pub const MAX_PAGES: usize = 100_000;
/// The time to read it in.
const TIME: Duration = Duration::from_secs(2);

/// What `ComicInfo.xml` says, in the fields known.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ComicInfo {
    pub title: Option<String>,
    pub series: Option<String>,
    pub number: Option<String>,
    pub volume: Option<String>,
    pub year: Option<String>,
    pub writer: Option<String>,
    pub penciller: Option<String>,
    pub publisher: Option<String>,
    pub page_count: Option<String>,
    pub manga: Option<String>,
    /// How many `Page` it lists, and the `Image` of those marked
    /// `DoublePage="true"`, in the order of whoever wrote it.
    pub pages: usize,
    pub double: Vec<usize>,
}

impl ComicInfo {
    /// The fields known, in the order the report shows them, with their
    /// names.
    pub fn fields(&self) -> Vec<(&'static str, &str)> {
        [
            ("Title", &self.title),
            ("Series", &self.series),
            ("Number", &self.number),
            ("Volume", &self.volume),
            ("Year", &self.year),
            ("Writer", &self.writer),
            ("Penciller", &self.penciller),
            ("Publisher", &self.publisher),
            ("Page count", &self.page_count),
            ("Manga", &self.manga),
        ]
        .into_iter()
        .filter_map(|(k, v)| v.as_deref().map(|v| (k, v)))
        .collect()
    }

    /// What the comic is called, to keep with what was read of it: the series
    /// and its number, or the title.
    pub fn name(&self) -> Option<String> {
        match (&self.series, &self.number, &self.title) {
            (Some(s), Some(n), _) => Some(format!("{s} #{n}")),
            (Some(s), None, _) => Some(s.clone()),
            (None, _, Some(t)) => Some(t.clone()),
            _ => None,
        }
    }

    /// It is read from right to left (a manga).
    pub fn right_to_left(&self) -> bool {
        self.manga
            .as_deref()
            .is_some_and(|m| m.eq_ignore_ascii_case("YesAndRightToLeft"))
    }

    /// The double pages, as numbers of the `pages` pages found (from 0): only
    /// when it lists as many pages as were found, since its order is that of
    /// whoever wrote it and may not be the natural one here.
    pub fn double_pages(&self, pages: usize) -> Option<&[usize]> {
        (self.pages == pages).then_some(self.double.as_slice())
    }
}

/// The entry of `ComicInfo.xml` among `entries`, whatever its case: the one
/// nearest the root.
pub fn find(entries: &[Entry]) -> Option<PathBuf> {
    entries
        .iter()
        .filter(|e| e.kind == EntryKind::File)
        .filter(|e| {
            e.path
                .file_name()
                .is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case("comicinfo.xml"))
        })
        .min_by_key(|e| e.path.components().count())
        .map(|e| e.path.clone())
}

/// A field as it goes to the screen: no control characters, spaces
/// together, at most [`MAX_FIELD`] characters; `None` when empty.
fn field(text: &str) -> Option<String> {
    let clean: String = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_FIELD)
        .collect();
    (!clean.is_empty()).then_some(clean)
}

/// Reads `bytes`, the file: what it says, or why it is refused.
pub fn parse(bytes: &[u8]) -> Result<ComicInfo, String> {
    if bytes.len() as u64 > MAX_XML {
        return Err(format!("Over {} MiB: not read", MAX_XML >> 20));
    }
    let text = String::from_utf8_lossy(bytes);
    let mut xml = Xml::new(&text, Instant::now() + TIME);
    let mut info = ComicInfo::default();
    // The element whose text is being read, under the root.
    let mut path: Vec<String> = Vec::new();
    let mut text_of = String::new();
    let mut root = None;
    while let Some(ev) = xml.next()? {
        match ev {
            Ev::Start(name, attrs) => {
                if path.is_empty() && root.is_none() {
                    root = Some(name.clone());
                }
                if name == "Page" && path.last().is_some_and(|p| p == "Pages") {
                    page(&mut info, &attrs);
                }
                path.push(name);
                text_of.clear();
            }
            Ev::Empty(name, attrs) => {
                if name == "Page" && path.last().is_some_and(|p| p == "Pages") {
                    page(&mut info, &attrs);
                }
            }
            Ev::Text(t) => {
                if text_of.len() < MAX_FIELD * 4 {
                    text_of.push_str(&t);
                }
            }
            Ev::End(name) => {
                // A field is a child of the root.
                if path.len() == 2 {
                    let value = field(&text_of);
                    let slot = match name.as_str() {
                        "Title" => Some(&mut info.title),
                        "Series" => Some(&mut info.series),
                        "Number" => Some(&mut info.number),
                        "Volume" => Some(&mut info.volume),
                        "Year" => Some(&mut info.year),
                        "Writer" => Some(&mut info.writer),
                        "Penciller" => Some(&mut info.penciller),
                        "Publisher" => Some(&mut info.publisher),
                        "PageCount" => Some(&mut info.page_count),
                        "Manga" => Some(&mut info.manga),
                        _ => None,
                    };
                    if let Some(slot) = slot {
                        *slot = value;
                    }
                }
                path.pop();
                text_of.clear();
            }
        }
    }
    if root.as_deref() != Some("ComicInfo") {
        return Err("Not a ComicInfo document".into());
    }
    Ok(info)
}

/// A `Page` of `Pages`: counted, and kept if it is a double page.
fn page(info: &mut ComicInfo, attrs: &[(String, String)]) {
    if info.pages >= MAX_PAGES {
        return;
    }
    info.pages += 1;
    let double = attr(attrs, "DoublePage").is_some_and(|d| d.eq_ignore_ascii_case("true"));
    if double && let Some(image) = attr(attrs, "Image").and_then(|i| i.trim().parse().ok()) {
        info.double.push(image);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<ComicInfo xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">
  <Title>The Beast</Title>
  <Series>Marsupilami</Series>
  <Number>1</Number>
  <Year>2021</Year>
  <Writer>Zidrou</Writer>
  <Penciller>Frank Pé</Penciller>
  <Publisher>Dupuis</Publisher>
  <PageCount>3</PageCount>
  <Manga>No</Manga>
  <Summary>Not a field read here</Summary>
  <Pages>
    <Page Image="0" Type="FrontCover" />
    <Page Image="1" DoublePage="True" />
    <Page Image="2"></Page>
  </Pages>
</ComicInfo>"#;

    #[test]
    fn the_fields_known_and_the_double_pages_are_read() {
        let info = parse(SAMPLE.as_bytes()).unwrap();
        assert_eq!(info.title.as_deref(), Some("The Beast"));
        assert_eq!(info.penciller.as_deref(), Some("Frank Pé"));
        assert_eq!(info.name().as_deref(), Some("Marsupilami #1"));
        assert_eq!((info.pages, info.double.clone()), (3, vec![1]));
        assert_eq!(info.double_pages(3), Some(&[1][..]));
        // Not as many pages as were found: its order cannot be trusted.
        assert_eq!(info.double_pages(4), None);
        assert!(!info.right_to_left());
        assert_eq!(info.fields().len(), 9);
    }

    #[test]
    fn hostile_xml_is_refused_or_kept_short_and_clean() {
        let dtd = r#"<!DOCTYPE x [<!ENTITY a "aaaa">]><ComicInfo><Title>&a;</Title></ComicInfo>"#;
        assert!(parse(dtd.as_bytes()).is_err());
        let long = format!(
            "<ComicInfo><Title>{}\u{1b}[31m</Title><Manga>YesAndRightToLeft</Manga></ComicInfo>",
            "x".repeat(10_000)
        );
        let info = parse(long.as_bytes()).unwrap();
        let title = info.title.unwrap();
        assert!(title.chars().count() <= MAX_FIELD && !title.contains('\u{1b}'));
        assert!(info.manga.is_some());
        let huge = vec![b' '; (MAX_XML + 1) as usize];
        assert!(parse(&huge).is_err());
        assert!(parse(b"<Other><Title>x</Title></Other>").is_err());
    }

    #[test]
    fn right_to_left_and_the_title_without_a_series() {
        let info =
            parse(b"<ComicInfo><Title>T</Title><Manga>YesAndRightToLeft</Manga></ComicInfo>")
                .unwrap();
        assert!(info.right_to_left());
        assert_eq!(info.name().as_deref(), Some("T"));
    }

    #[test]
    fn it_is_found_nearest_the_root_whatever_its_case() {
        let entry = |p: &str| Entry {
            path: PathBuf::from(p),
            size: 1,
            modified: None,
            mode: 0,
            kind: EntryKind::File,
        };
        let entries = vec![
            entry("a/ComicInfo.xml"),
            entry("COMICINFO.XML"),
            entry("01.jpg"),
        ];
        assert_eq!(find(&entries), Some(PathBuf::from("COMICINFO.XML")));
    }
}
