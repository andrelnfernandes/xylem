//! The viewer's side of the book's process: starts it (through the PDF's
//! [`Process`]), asks with a deadline, and starts another when it dies,
//! opening the book again and laying it out as it last was.

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use super::protocol::{
    Link, MAX_LINKS_REPLY, MAX_MEMORY, MAX_OPENED, MAX_TYPESET, Opened, Page, Reply, Request,
    Start, picture_limit,
};
use super::worker::ARG;
use crate::viewer::pdf::client::{Failure, MAX_DEATHS, Process};
use crate::viewer::pdf::protocol::{MAX_TEXT, Picture};
use crate::viewer::pdf::text::PageText;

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
}

impl Pages {
    /// Starts the process and opens the book at `path`.
    pub fn open(path: &Path, stop: &AtomicBool) -> Result<Pages, Failure> {
        Self::open_with(path, MAX_MEMORY, stop)
    }

    pub fn open_with(path: &Path, memory: u64, stop: &AtomicBool) -> Result<Pages, Failure> {
        let (process, opened) = start(path, memory, stop)?;
        Ok(Pages {
            path: path.to_path_buf(),
            memory,
            opened,
            page: None,
            process: Some(process),
            deaths: 0,
        })
    }

    pub fn opened(&self) -> &Opened {
        &self.opened
    }

    /// Lays the book out in pages of `page`: where each page starts.
    pub fn typeset(&mut self, page: Page, stop: &AtomicBool) -> Result<Vec<Start>, Failure> {
        self.page = Some(page);
        self.alive(stop)?;
        match self.ask(
            &Request::Typeset(page),
            MAX_TYPESET,
            None,
            TYPESET_TIME,
            stop,
        )? {
            Reply::Typeset(starts) => Ok(starts),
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
        Failure::Refused(Refusal::Invalid) => "Not an EPUB that can be drawn as pages".into(),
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
        }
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
        let starts = pages.typeset(page(), &NO).unwrap();
        assert!(starts.len() > 3);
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
        assert!(more.len() > starts.len());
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
            "Not an EPUB that can be drawn as pages"
        );
    }

    /// A real book through the process, shut in: `XY_BOOK=book.epub cargo
    /// test book_process_measure -- --ignored --nocapture`; `XY_PAGES` the
    /// pages drawn, `XY_FIND` a text whose pages are drawn.
    #[test]
    #[ignore]
    fn book_process_measure() {
        let Some(path) = std::env::var_os("XY_BOOK") else {
            eprintln!("XY_BOOK not set");
            return;
        };
        let started = std::time::Instant::now();
        let mut pages = Pages::open(Path::new(&path), &NO).unwrap();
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
        };
        let starts = pages.typeset(page, &NO).unwrap();
        eprintln!("{} pages laid out in {:?}", starts.len(), laying.elapsed());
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
