//! Ebooks drawn as pages, with real fonts (docs/plans/viewer-ebook-graphic.md):
//! the XHTML of a chapter read into a tree ([`tree`]), styled by its CSS
//! ([`css`]) into blocks of styled text ([`blocks`]), laid out by Parley into
//! lines and pages ([`layout`]), and each page drawn by vello_cpu into a
//! picture ([`draw`]), with the book's own fonts ([`fonts`], [`book`]).
//!
//! All of it runs in a process apart, shut in by the kernel ([`worker`]),
//! which the viewer asks for pages ([`client`], [`protocol`]): the book is
//! hostile, its XHTML, its CSS and above all its fonts. The XHTML goes
//! through the reader of the other ebooks (no DTD, a limit on its nesting
//! and on its time), and every text, rule and font is cut to a ceiling.

pub mod blocks;
pub mod book;
pub mod choice;
pub mod client;
pub mod css;
pub mod draw;
pub mod fonts;
pub mod layout;
pub mod protocol;
pub mod tree;
pub mod woff2;
pub mod worker;

#[cfg(test)]
mod measure {
    use std::time::{Duration, Instant};

    use super::{draw, fonts::Fonts, layout};
    use crate::viewer::epub::Limits;

    /// The limits of a book read with V.
    const LIMITS: Limits = Limits {
        part: 64 << 20,
        total: 256 << 20,
        time: Duration::from_secs(30),
        budget: 256 << 20,
    };

    /// The prototype measured on a real book: `XY_BOOK=book.epub cargo test
    /// --release typeset_measure -- --ignored --nocapture`. Lays out every
    /// chapter at a page of 1000 x 1400 pixels and writes the first pages of
    /// the longest chapter as PNG to `~/.cache/xt-dev/book-pages/`.
    #[test]
    #[ignore]
    fn typeset_measure() {
        let Some(path) = std::env::var_os("XY_BOOK") else {
            eprintln!("XY_BOOK not set");
            return;
        };
        let started = Instant::now();
        let file = std::fs::File::open(&path).unwrap();
        let source = crate::viewer::epub::pages_source(file, LIMITS).unwrap();
        let (sheets, font_files) = (source.sheets.len(), source.fonts.len());
        let read = started.elapsed();
        let mut fonts = Fonts::new();
        let book = super::book::Book::new(source, &mut fonts);
        eprintln!(
            "{sheets} sheets, {font_files} font files, {} faces registered",
            book.faces
        );
        let s = layout::Settings {
            width: 1000.0,
            height: 1400.0,
            margin: 70.0,
            size: 28.0,
            justify: true,
            join: true,
            font: Default::default(),
        };
        let deadline = Instant::now() + Duration::from_secs(60);
        let (mut pages, mut lines, mut blocks_n) = (0, 0, 0);
        let mut longest: Option<layout::Typeset> = None;
        let laying = Instant::now();
        for i in 0..book.chapters.len() {
            let Ok(t) = book.chapter(i, &mut fonts, s, deadline) else {
                continue;
            };
            blocks_n += t.laid.len();
            pages += t.pages.len();
            lines += t.laid.iter().map(|l| l.layout.len()).sum::<usize>();
            if longest
                .as_ref()
                .is_none_or(|l| l.pages.len() < t.pages.len())
            {
                longest = Some(t);
            }
        }
        let laid = laying.elapsed();
        eprintln!(
            "{} chapters read in {read:?}; {blocks_n} blocks, {lines} lines, {pages} pages laid out in {laid:?}",
            book.chapters.len()
        );
        let Some(t) = longest else { return };
        let dir =
            std::path::Path::new(&std::env::var("HOME").unwrap()).join(".cache/xt-dev/book-pages");
        std::fs::create_dir_all(&dir).unwrap();
        for i in 0..t.pages.len().min(4) {
            let drawing = Instant::now();
            let p = draw::page(&t, i).unwrap();
            let took = drawing.elapsed();
            let out = dir.join(format!("page-{}.png", i + 1));
            image::RgbaImage::from_raw(p.width, p.height, p.rgba)
                .unwrap()
                .save(&out)
                .unwrap();
            eprintln!("page {} drawn in {took:?}: {}", i + 1, out.display());
        }
    }
}
