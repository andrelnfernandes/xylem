//! The viewer's side of the book's process: starts it (through
//! [`Process`]), asks with a deadline, and starts another when it dies,
//! opening the book again and laying it out as it last was.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use super::choice::Family;
use super::protocol::{
    LaidOut, Link, MAX_FALLBACK, MAX_FAMILIES, MAX_LINKS_REPLY, MAX_MEMORY, MAX_MISSING_REPLY,
    MAX_OPENED, MAX_TYPESET, Opened, Page, Reply, Request, picture_limit,
};
use super::worker::ARG;
use crate::viewer::pdf::client::{Failure, MAX_DEATHS};
use crate::viewer::pdf::protocol::{MAX_TEXT, Picture};
use crate::viewer::pdf::text::PageText;
use crate::viewer::worker::process::Process;

/// The time to open the book, to lay it all out, and to draw a page.
pub const OPEN_TIME: Duration = Duration::from_secs(30);
pub const TYPESET_TIME: Duration = Duration::from_secs(30);
pub const DRAW_TIME: Duration = Duration::from_secs(10);

/// A book being read in its process.
pub struct Pages {
    path: PathBuf,
    memory: u64,
    opened: Opened,
    /// The page it was last laid out in.
    page: Option<Page>,
    process: Option<Process>,
    deaths: u32,
    /// The families the person chose (`book_fonts`), as found; their files
    /// are sent again to a process started again.
    families: Vec<Family>,
    /// Those of them the process could read: the number of each among
    /// `families`, and its name.
    chosen: Vec<(usize, String)>,
    /// The font files of this machine sent for the letters no other font
    /// had, in the order sent; sent again to a process started again.
    fallbacks: Vec<PathBuf>,
    /// Whether the book still has letters with no font.
    lacking: bool,
}

/// How many letters are tried for a font of the system: each try starts
/// `fc-match` once.
const MAX_TRIES: usize = 2 * super::fonts::MAX_FALLBACKS;

/// How many letters with no font make a book one that lacks letters: a
/// script, not a stray sign that no font of the machine happens to have.
const LACKING: usize = 16;

impl Pages {
    /// Starts the process and opens the book at `path`.
    pub fn open(path: &Path, stop: &AtomicBool) -> Result<Pages, Failure> {
        Self::open_with(path, MAX_MEMORY, Vec::new(), stop)
    }

    /// Starts the process, opens the book, and gives the process the files
    /// of `families`.
    pub fn open_with(
        path: &Path,
        memory: u64,
        families: Vec<Family>,
        stop: &AtomicBool,
    ) -> Result<Pages, Failure> {
        let (process, opened) = start(path, memory, stop)?;
        let mut pages = Pages {
            path: path.to_path_buf(),
            memory,
            opened,
            page: None,
            process: Some(process),
            deaths: 0,
            families,
            chosen: Vec::new(),
            fallbacks: Vec::new(),
            lacking: false,
        };
        pages.chosen = pages.send_faces(stop)?;
        pages.find_fallbacks(stop)?;
        Ok(pages)
    }

    /// The font files of this machine taken for the letters the book's
    /// fonts and Xylem's lack.
    pub fn fallbacks(&self) -> &[PathBuf] {
        &self.fallbacks
    }

    /// Whether the book has [`LACKING`] letters or more that no font found
    /// has a glyph for.
    pub fn lacking(&self) -> bool {
        self.lacking
    }

    /// Asks the process which letters of the book no font has and, for the
    /// most used of them, asks fontconfig for a font of this machine and
    /// sends it; then asks again, since one font often brings a whole
    /// script. A letter is tried once, and at most [`MAX_TRIES`] of them.
    fn find_fallbacks(&mut self, stop: &AtomicBool) -> Result<(), Failure> {
        let mut tried = std::collections::HashSet::new();
        self.lacking = false;
        for _ in 0..MAX_TRIES {
            let missing =
                match self.ask(&Request::Missing, MAX_MISSING_REPLY, None, OPEN_TIME, stop)? {
                    Reply::Missing(letters) => letters,
                    Reply::Failed(_) => return Ok(()),
                    _ => return self.crashed(),
                };
            self.lacking = missing.len() >= LACKING;
            let Some(letter) = missing.into_iter().find(|c| tried.insert(*c)) else {
                return Ok(());
            };
            let Some(file) = super::choice::covering(letter) else {
                continue;
            };
            if self.fallbacks.contains(&file) {
                continue;
            }
            if self.send_fallback(&file, stop)? {
                self.fallbacks.push(file);
            }
        }
        Ok(())
    }

    /// Sends one font file as a fallback: whether the process took it.
    fn send_fallback(&mut self, file: &Path, stop: &AtomicBool) -> Result<bool, Failure> {
        let Some(data) = super::choice::read_within(file, MAX_FALLBACK) else {
            return Ok(false);
        };
        match self.ask(&Request::Fallback { data }, 16, None, OPEN_TIME, stop)? {
            Reply::Faced(ok) => Ok(ok),
            Reply::Failed(_) => Ok(false),
            _ => self.crashed(),
        }
    }

    /// The families the person chose that the process could read: the
    /// number of each among those found, and its name.
    pub fn chosen(&self) -> &[(usize, String)] {
        &self.chosen
    }

    /// Sends the files of each family chosen to the process: those of
    /// which at least one file is a font it can read.
    fn send_faces(&mut self, stop: &AtomicBool) -> Result<Vec<(usize, String)>, Failure> {
        let mut read = Vec::new();
        for (n, family) in self
            .families
            .clone()
            .into_iter()
            .enumerate()
            .take(MAX_FAMILIES)
        {
            let mut any = false;
            for file in &family.files {
                let Some(data) = super::choice::read(file) else {
                    continue;
                };
                let request = Request::Face {
                    family: n as u8,
                    data,
                };
                match self.ask(&request, 16, None, OPEN_TIME, stop)? {
                    Reply::Faced(ok) => any |= ok,
                    Reply::Failed(_) => {}
                    _ => return self.crashed(),
                }
            }
            if any {
                read.push((n, family.name));
            }
        }
        Ok(read)
    }

    pub fn opened(&self) -> &Opened {
        &self.opened
    }

    /// Lays the book out in pages of `page`: where each page starts, and
    /// the page of each entry of the contents.
    pub fn typeset(&mut self, page: Page, stop: &AtomicBool) -> Result<LaidOut, Failure> {
        self.page = Some(page);
        self.alive(stop)?;
        match self.ask(
            &Request::Typeset(page),
            MAX_TYPESET,
            None,
            TYPESET_TIME,
            stop,
        )? {
            Reply::Typeset(laid) => Ok(laid),
            Reply::Failed(refusal) => Err(Failure::Refused(refusal)),
            _ => self.crashed(),
        }
    }

    /// Draws page `index` of the book as last laid out.
    pub fn render(&mut self, index: u32, stop: &AtomicBool) -> Result<Picture, Failure> {
        let Some(page) = self.page else {
            return Err(Failure::Refused(
                crate::viewer::pdf::protocol::Refusal::BadRequest,
            ));
        };
        self.alive(stop)?;
        let size = (page.width, page.height);
        match self.ask(
            &Request::Render { page: index },
            picture_limit(size),
            Some(size),
            DRAW_TIME,
            stop,
        )? {
            Reply::Picture(p) => {
                self.deaths = 0;
                Ok(p)
            }
            Reply::Failed(refusal) => Err(Failure::Refused(refusal)),
            _ => self.crashed(),
        }
    }

    /// The text of page `index` of the book as last laid out, for the
    /// search.
    pub fn text(&mut self, index: u32, stop: &AtomicBool) -> Result<PageText, Failure> {
        if self.page.is_none() {
            return Err(Failure::Refused(
                crate::viewer::pdf::protocol::Refusal::BadRequest,
            ));
        }
        self.alive(stop)?;
        match self.ask(
            &Request::Text { page: index },
            MAX_TEXT,
            None,
            DRAW_TIME,
            stop,
        )? {
            Reply::Text(t) => Ok(t),
            Reply::Failed(refusal) => Err(Failure::Refused(refusal)),
            _ => self.crashed(),
        }
    }

    /// The links on page `index` of the book as last laid out.
    pub fn links(&mut self, index: u32, stop: &AtomicBool) -> Result<Vec<Link>, Failure> {
        if self.page.is_none() {
            return Err(Failure::Refused(
                crate::viewer::pdf::protocol::Refusal::BadRequest,
            ));
        }
        self.alive(stop)?;
        match self.ask(
            &Request::Links { page: index },
            MAX_LINKS_REPLY,
            None,
            DRAW_TIME,
            stop,
        )? {
            Reply::Links(links) => Ok(links),
            Reply::Failed(refusal) => Err(Failure::Refused(refusal)),
            _ => self.crashed(),
        }
    }

    /// An answer of the wrong kind: the process is not trusted any more.
    fn crashed<T>(&mut self) -> Result<T, Failure> {
        if let Some(mut p) = self.process.take() {
            p.kill();
        }
        self.deaths += 1;
        Err(Failure::Crashed)
    }

    /// The process, started again if it died: the book opened again and laid
    /// out as it was.
    fn alive(&mut self, stop: &AtomicBool) -> Result<(), Failure> {
        if self.deaths >= MAX_DEATHS {
            return Err(Failure::GaveUp);
        }
        if self.process.is_some() {
            return Ok(());
        }
        let (process, opened) = match start(&self.path, self.memory, stop) {
            Ok(started) => started,
            Err(failure) => {
                self.died(&failure);
                return Err(failure);
            }
        };
        // Another file in its place since it was first opened.
        if opened.chapters != self.opened.chapters || opened.toc != self.opened.toc {
            self.deaths = MAX_DEATHS;
            return Err(Failure::GaveUp);
        }
        self.process = Some(process);
        self.send_faces(stop)?;
        for file in self.fallbacks.clone() {
            self.send_fallback(&file, stop)?;
        }
        if let Some(page) = self.page {
            match self.ask(
                &Request::Typeset(page),
                MAX_TYPESET,
                None,
                TYPESET_TIME,
                stop,
            )? {
                Reply::Typeset(_) => {}
                Reply::Failed(refusal) => return Err(Failure::Refused(refusal)),
                _ => return self.crashed(),
            }
        }
        Ok(())
    }

    fn ask(
        &mut self,
        request: &Request,
        ceiling: u32,
        size: Option<(u32, u32)>,
        time: Duration,
        stop: &AtomicBool,
    ) -> Result<Reply, Failure> {
        let Some(process) = self.process.as_mut() else {
            return Err(Failure::Start);
        };
        let answer = process
            .ask_frame(&request.encode(), ceiling, time, stop)
            .map_err(Failure::from)
            .and_then(|frame| {
                Reply::decode(&frame, size).map_err(|_| {
                    process.kill();
                    Failure::Crashed
                })
            });
        answer.inspect_err(|failure| {
            self.process = None;
            self.died(failure);
        })
    }

    fn died(&mut self, failure: &Failure) {
        if !matches!(failure, Failure::Cancelled | Failure::Refused(_)) {
            self.deaths += 1;
        }
    }
}

/// Starts a process on `path` and opens the book.
fn start(path: &Path, memory: u64, stop: &AtomicBool) -> Result<(Process, Opened), Failure> {
    let mut process = Process::start(ARG, path, memory)?;
    let frame = process.ask_frame(&Request::Open.encode(), MAX_OPENED, OPEN_TIME, stop)?;
    match Reply::decode(&frame, None) {
        Ok(Reply::Opened(opened)) => Ok((process, opened)),
        Ok(Reply::Failed(refusal)) => Err(Failure::Refused(refusal)),
        _ => {
            process.kill();
            Err(Failure::Crashed)
        }
    }
}

/// What the screen says of a failure of the book's process.
pub fn failure_text(failure: &Failure) -> String {
    use crate::viewer::pdf::protocol::Refusal;
    match failure {
        Failure::Refused(Refusal::Invalid) => "Not a book that can be drawn as pages".into(),
        Failure::Refused(Refusal::TooBig) => "The book is too big to be drawn as pages".into(),
        Failure::Refused(Refusal::Unreadable) => "The book could not be read".into(),
        Failure::Refused(_) => "The book could not be drawn as pages".into(),
        Failure::GaveUp => "The book's reader stopped too many times on this book".into(),
        other => format!("The book's reader: {other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static NO: AtomicBool = AtomicBool::new(false);

    fn page() -> Page {
        Page {
            width: 300,
            height: 400,
            margin: 20.0,
            size: 16.0,
            justify: false,
            join: true,
            font: Default::default(),
        }
    }

    #[test]
    fn contents_whose_anchors_are_gone_lead_to_the_pages_of_their_chapters() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("b.epub");
        std::fs::write(&path, crate::viewer::epub::test_books::scanned_book()).unwrap();
        let mut pages = Pages::open(&path, &NO).unwrap();
        // The five entries all name the first part, by anchors it has not.
        let chapters: Vec<_> = pages.opened().toc.iter().map(|e| e.chapter).collect();
        assert_eq!(chapters, [Some(0); 5]);
        let laid = pages.typeset(page(), &NO).unwrap();
        let toc: Vec<usize> = laid.toc.iter().map(|p| p.unwrap() as usize).collect();
        assert!(
            toc[0] == 0 && toc[0] < toc[1] && toc[1] < toc[2] && toc[2] < toc[3],
            "{toc:?}"
        );
        // Each at the scan of its page: the second within the first part,
        // the third in the part the book was split into after it; the last
        // at the id, which is in the third part.
        let starts = &laid.starts;
        assert_eq!(starts[toc[1]].chapter, 0);
        assert_eq!(starts[toc[2]].chapter, 1);
        assert!(starts[toc[2]].at > 0.0);
        assert_eq!(starts[toc[3]].chapter, 2);
        let text = |pages: &mut Pages, p: usize| pages.text(p as u32, &NO).unwrap().text;
        assert!(text(&mut pages, toc[1]).contains("Paragraph 0 of chapter one"));
        assert!(text(&mut pages, toc[2]).contains("Paragraph 0 of chapter two"));
        assert!(text(&mut pages, toc[3]).contains("Notes"));
        // The last entry, out of the order of the pages.
        assert_eq!(toc[4], 0);
    }

    /// A book whose letters Noto Serif has asks fontconfig for nothing: no
    /// font of the system is read for it.
    #[test]
    fn a_book_with_a_font_for_every_letter_takes_none_of_the_system() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("b.epub");
        std::fs::write(&path, crate::viewer::epub::test_books::long_book()).unwrap();
        let pages = Pages::open(&path, &NO).unwrap();
        assert!(pages.fallbacks().is_empty(), "{:?}", pages.fallbacks());
        assert!(!pages.lacking());
    }

    #[test]
    fn a_book_is_read_in_its_process_and_drawn_page_by_page() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("b.epub");
        std::fs::write(&path, crate::viewer::epub::test_books::long_book()).unwrap();
        let mut pages = Pages::open(&path, &NO).unwrap();
        assert_eq!(pages.opened().chapters, 3);
        assert_eq!(pages.opened().toc.len(), 2);
        assert_eq!(pages.opened().toc[0].chapter, Some(1));
        let laid = pages.typeset(page(), &NO).unwrap();
        let starts = laid.starts;
        assert!(starts.len() > 3);
        // Each entry of the contents at the first page of its chapter.
        let first = |c| starts.iter().position(|s| s.chapter == c).map(|p| p as u32);
        assert_eq!(laid.toc, [first(1), first(2)]);
        let last = starts.len() as u32 - 1;
        let p = pages.render(last, &NO).unwrap();
        assert_eq!((p.width, p.height), (300, 400));
        // Larger type: more pages.
        let more = pages
            .typeset(
                Page {
                    size: 28.0,
                    ..page()
                },
                &NO,
            )
            .unwrap();
        assert!(more.starts.len() > starts.len());
    }

    #[test]
    fn the_fonts_chosen_go_to_the_process_and_those_it_cannot_read_stay_out() {
        use super::super::choice::Family;
        use super::super::protocol::Font;
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("b.epub");
        std::fs::write(&path, crate::viewer::epub::test_books::long_book()).unwrap();
        let good = dir.path().join("good.ttf");
        std::fs::write(&good, super::super::fonts::tests::BOLD).unwrap();
        let bad = dir.path().join("bad.ttf");
        std::fs::write(&bad, b"OTTO, but nothing of a font").unwrap();
        let families = vec![
            Family {
                name: "Bad".into(),
                files: vec![bad.clone()],
            },
            Family {
                name: "Good".into(),
                files: vec![bad, good, dir.path().join("gone.ttf")],
            },
        ];
        let mut pages = Pages::open_with(&path, MAX_MEMORY, families, &NO).unwrap();
        assert_eq!(pages.chosen(), [(1, "Good".to_string())]);
        let mut drawn = |font: Font| {
            pages.typeset(Page { font, ..page() }, &NO).unwrap();
            pages.render(1, &NO).unwrap().rgba
        };
        let serif = drawn(Font::SERIF);
        assert_ne!(drawn(Font::chosen(1)), serif);
        // A family the process could not read: Noto Serif.
        assert_eq!(drawn(Font::chosen(0)), serif);
    }

    #[test]
    fn what_is_not_a_book_is_refused_in_words() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("b.epub");
        std::fs::write(&path, b"PK\x03\x04 but nothing else").unwrap();
        let Err(failure) = Pages::open(&path, &NO) else {
            panic!()
        };
        assert_eq!(
            failure_text(&failure),
            "Not a book that can be drawn as pages"
        );
    }

    /// A real book through the process, shut in: `XY_BOOK=book.epub cargo
    /// test book_process_measure -- --ignored --nocapture`; `XY_PAGES` the
    /// pages drawn, `XY_FIND` a text whose pages are drawn, `XY_FONT` a
    /// family or a file the text is set in (as `book_fonts` has them).
    #[test]
    #[ignore]
    fn book_process_measure() {
        let Some(path) = std::env::var_os("XY_BOOK") else {
            eprintln!("XY_BOOK not set");
            return;
        };
        let started = std::time::Instant::now();
        let wanted: Vec<String> = std::env::var("XY_FONT").into_iter().collect();
        let (families, missing) = super::super::choice::find(&wanted);
        eprintln!("fonts found: {families:?}, not found: {missing:?}");
        let mut pages = Pages::open_with(Path::new(&path), MAX_MEMORY, families, &NO).unwrap();
        eprintln!("fonts read: {:?}", pages.chosen());
        let font = match pages.chosen().first() {
            Some((n, _)) => super::super::protocol::Font::chosen(*n),
            None => Default::default(),
        };
        let o = pages.opened();
        eprintln!(
            "opened in {:?}: {} chapters, {} contents, {} faces, {:?}",
            started.elapsed(),
            o.chapters,
            o.toc.len(),
            o.faces,
            o.shut
        );
        let laying = std::time::Instant::now();
        let page = Page {
            width: 1000,
            height: 1400,
            margin: 70.0,
            size: 28.0,
            justify: true,
            join: true,
            font,
        };
        let laid = pages.typeset(page, &NO).unwrap();
        let starts = laid.starts;
        eprintln!("{} pages laid out in {:?}", starts.len(), laying.elapsed());
        for (e, page) in pages.opened().toc.iter().zip(&laid.toc) {
            eprintln!("contents: {:?} at page {:?}", e.title, page.map(|p| p + 1));
        }
        // The pages asked for (`XY_PAGES=1,2,30`), else the first, the middle
        // and the last, written as PNG to `~/.cache/xt-dev/book-pages/`.
        let asked: Vec<u32> = std::env::var("XY_PAGES")
            .ok()
            .map(|v| {
                v.split(',')
                    .filter_map(|n| n.trim().parse::<u32>().ok())
                    .collect()
            })
            .unwrap_or_default();
        // The pages with a text (`XY_FIND=words`), from their text.
        let found: Vec<u32> = std::env::var("XY_FIND")
            .ok()
            .map(|find| {
                (0..starts.len() as u32)
                    .filter(|n| {
                        pages
                            .text(*n, &NO)
                            .is_ok_and(|t| t.text.replace('\n', " ").contains(&find))
                    })
                    .map(|n| n + 1)
                    .collect()
            })
            .unwrap_or_default();
        if std::env::var_os("XY_FIND").is_some() {
            eprintln!("found on pages {found:?}");
        }
        let wanted = match (asked.is_empty(), found.is_empty()) {
            (false, _) => asked,
            (true, false) => found,
            (true, true) => vec![1, starts.len() as u32 / 2 + 1, starts.len() as u32],
        };
        let dir =
            std::path::Path::new(&std::env::var("HOME").unwrap()).join(".cache/xt-dev/book-pages");
        std::fs::create_dir_all(&dir).unwrap();
        for n in wanted {
            let drawing = std::time::Instant::now();
            let Ok(p) = pages.render(n.saturating_sub(1), &NO) else {
                eprintln!("page {n}: not drawn");
                continue;
            };
            let out = dir.join(format!("page-{n}.png"));
            image::RgbaImage::from_raw(p.width, p.height, p.rgba)
                .unwrap()
                .save(&out)
                .unwrap();
            eprintln!(
                "page {n} drawn in {:?}: {}",
                drawing.elapsed(),
                out.display()
            );
        }
    }
}
