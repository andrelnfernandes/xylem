//! A book drawn as pages: its chapters, its style sheets and its fonts
//! ([`crate::viewer::epub::PagesSource`]). Every `@font-face` of its sheets is
//! registered under the family the sheet names, its files found in the book
//! by their addresses (never outside it); each chapter is laid out with the
//! sheets it links and its own `<style>` elements, in the order it has them.

use std::collections::{HashMap, HashSet};
use std::time::Instant;

use super::fonts::Fonts;
use super::layout::{Settings, Typeset};
use super::tree::{self, Sheet};
use super::{blocks, css, layout};
use crate::viewer::epub::PagesSource;
use crate::viewer::package::resolve;

/// A book, its fonts registered.
pub struct Book {
    pub chapters: Vec<(String, String)>,
    pub sheets: HashMap<String, String>,
    /// How many faces of the book's own fonts were registered.
    pub faces: usize,
    /// The contents: level, title, chapter and the fragment in it.
    pub toc: Vec<(usize, String, Option<usize>, Option<String>)>,
    /// The images of the book, by their part's name, and the size each
    /// header says (only those that say one, in a format read).
    pub images: HashMap<String, Vec<u8>>,
    pub sizes: HashMap<String, (u32, u32)>,
}

impl Book {
    /// The book of `source`, its fonts registered in `fonts`.
    pub fn new(source: PagesSource, fonts: &mut Fonts) -> Book {
        let mut faces = 0;
        let mut done = HashSet::new();
        let mut paths: Vec<&String> = source.sheets.keys().collect();
        paths.sort();
        for path in paths {
            for face in css::font_faces(&source.sheets[path]) {
                for src in &face.sources {
                    let Some(file) = locate(path, src) else {
                        continue;
                    };
                    let Some(data) = source.fonts.get(&file) else {
                        continue;
                    };
                    if !done.insert((face.family.clone(), face.weight, face.italic, file.clone())) {
                        break;
                    }
                    if fonts.register_face(data, &face.family, face.weight, face.italic) {
                        faces += 1;
                        break;
                    }
                }
            }
        }
        Book {
            chapters: source.chapters,
            sheets: source.sheets,
            faces,
            toc: source.toc,
            sizes: source
                .images
                .iter()
                .filter_map(|(path, bytes)| {
                    crate::viewer::image::size_of(bytes).map(|size| (path.clone(), size))
                })
                .collect(),
            images: source.images,
        }
    }

    /// Chapter `index` laid out in pages.
    pub fn chapter(
        &self,
        index: usize,
        fonts: &mut Fonts,
        settings: Settings,
        deadline: Instant,
    ) -> Result<Typeset, String> {
        let (path, xhtml) = self.chapters.get(index).ok_or("No such chapter")?;
        let tree = tree::read(xhtml, deadline)?;
        let sheets: Vec<&str> = tree
            .sheets
            .iter()
            .filter_map(|sheet| match sheet {
                Sheet::Link(href) => locate(path, href)
                    .and_then(|p| self.sheets.get(&p))
                    .map(String::as_str),
                Sheet::Inline(css) => Some(css.as_str()),
            })
            .collect();
        let styles = css::styles(&tree, &sheets, settings.base(), deadline);
        let mut blocks = blocks::blocks(&tree, &styles);
        if settings.join {
            blocks::join_cut(&mut blocks);
        }
        // Each image found in the book by its address, with its size. An
        // image alone that is not there, or not read, is left out; one in a
        // line takes no room.
        for b in &mut blocks {
            for image in &mut b.images {
                let found = locate(path, &image.address)
                    .and_then(|part| self.sizes.get(&part).map(|&size| (part, size)));
                if let Some((part, size)) = found {
                    image.address = part;
                    image.picture = Some(size);
                }
            }
        }
        blocks.retain(|b| {
            b.kind != blocks::Kind::Image || b.images.iter().all(|i| i.picture.is_some())
        });
        Ok(layout::typeset(&blocks, fonts, settings))
    }
}

/// The part of the book an address in part `from` leads to: relative to its
/// folder, without a fragment or a query; never an address outside the book.
pub fn locate(from: &str, href: &str) -> Option<String> {
    let href = href.trim();
    if href.contains("://") || href.starts_with("data:") || href.starts_with("//") {
        return None;
    }
    let href = href.split(['#', '?']).next()?;
    if href.is_empty() {
        return None;
    }
    let folder = from.rsplit_once('/').map_or("", |(d, _)| d);
    resolve(folder, &percent_decode(href))
}

/// `%20` and the like, in an address.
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

#[cfg(test)]
mod tests {
    use super::super::fonts::tests::{BOLD, woff_of};
    use super::super::layout::tests::settings;
    use super::*;
    use std::time::Duration;

    #[test]
    fn addresses_stay_inside_the_book() {
        assert_eq!(
            locate("OEBPS/text/c1.xhtml", "../css/a.css"),
            Some("OEBPS/css/a.css".into())
        );
        assert_eq!(
            locate("OEBPS/css/a.css", "../fonts/My%20Font.otf#x"),
            Some("OEBPS/fonts/My Font.otf".into())
        );
        assert_eq!(locate("c.xhtml", "https://example.com/a.css"), None);
        assert_eq!(locate("c.xhtml", "data:font/woff;base64,AAAA"), None);
        assert_eq!(locate("a/c.xhtml", "../../../etc/passwd"), None);
    }

    #[test]
    fn a_chapter_is_set_in_the_books_own_font() {
        let mut source = PagesSource::default();
        source.chapters.push((
            "OEBPS/text/c1.xhtml".into(),
            "<html><head><link rel=\"stylesheet\" href=\"../css/book.css\"/></head>\
             <body><p class=\"own\">In the book's font.</p><p>In Xylem's.</p></body></html>"
                .into(),
        ));
        source.sheets.insert(
            "OEBPS/css/book.css".into(),
            "@font-face { font-family: \"Book Face\"; src: url(../fonts/face.woff) }
             .own { font-family: \"Book Face\", serif }"
                .into(),
        );
        source
            .fonts
            .insert("OEBPS/fonts/face.woff".into(), woff_of(BOLD));
        let mut fonts = Fonts::new();
        let book = Book::new(source, &mut fonts);
        assert_eq!(book.faces, 1);
        let t = book
            .chapter(
                0,
                &mut fonts,
                settings(),
                Instant::now() + Duration::from_secs(5),
            )
            .unwrap();
        // The paragraph in the book's face is set in that font (the bold
        // file, given as a regular face), the other in Noto Serif regular.
        let font_of = |b: usize| {
            let line = t.laid[b].layout.lines().next().unwrap();
            line.items()
                .find_map(|i| match i {
                    parley::PositionedLayoutItem::GlyphRun(r) => Some(r.run().font().data.len()),
                    _ => None,
                })
                .unwrap()
        };
        assert_eq!(
            font_of(0),
            crate::viewer::typeset::fonts::sfnt(&woff_of(BOLD))
                .unwrap()
                .len()
        );
        assert_ne!(font_of(0), font_of(1));
    }
}
