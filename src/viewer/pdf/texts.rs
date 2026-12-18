//! The text of the pages of a PDF on the viewer's side (stage 5): read by a
//! thread with a PDF process of its own, so that searching never waits for
//! the pages being drawn, nor they for it. The pages read are kept up to
//! [`KEPT`] bytes; past it, those farthest from the last one asked go.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};

use super::text::{Area, PageText};
use crate::search::Pattern;

/// The most bytes of text and boxes kept (docs/plans/viewer-pdf.md).
pub const KEPT: u64 = 64 << 20;

/// What a page gave: its text, or why it could not be read (then it counts
/// as a page with no text).
type Read = (usize, Result<PageText, String>);

pub struct Texts {
    asks: Sender<usize>,
    read: Receiver<Read>,
    pages: HashMap<usize, PageText>,
    bytes: u64,
    /// The page asked and not come yet.
    asked: Option<usize>,
    last: usize,
    /// The pages read, kept or not, and those of them with no text.
    read_once: HashSet<usize>,
    empty: HashSet<usize>,
    stop: Arc<AtomicBool>,
}

impl Drop for Texts {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn bytes_of(t: &PageText) -> u64 {
    t.text.len() as u64 + t.boxes.len() as u64 * 16
}

impl Texts {
    /// Opens the PDF at `path` again, in a process of its own, in a thread.
    pub fn start(path: &Path, password: &str) -> Texts {
        let (asks, asked) = mpsc::channel::<usize>();
        let (sent, read) = mpsc::channel::<Read>();
        let stop = Arc::new(AtomicBool::new(false));
        let (path, password, flag) = (path.to_path_buf(), password.to_string(), stop.clone());
        std::thread::spawn(move || {
            let mut pdf = super::pages::open(&path, &password, &flag);
            for page in asked {
                if flag.load(Ordering::Relaxed) {
                    return;
                }
                let got = match &mut pdf {
                    Ok(pdf) => u32::try_from(page)
                        .map_err(|_| "no such page".to_string())
                        .and_then(|p| pdf.text(p, &flag).map_err(|f| f.to_string())),
                    Err(f) => Err(f.to_string()),
                };
                if sent.send((page, got)).is_err() {
                    return;
                }
            }
        });
        Self::with(asks, read, stop)
    }

    /// Opens the book at `path` again, in a process of its own laid out in
    /// pages of `page` (as the pages on the screen), in a thread.
    pub fn start_book(path: &Path, page: crate::viewer::typeset::protocol::Page) -> Texts {
        use crate::viewer::typeset::client::Pages;
        let (asks, asked) = mpsc::channel::<usize>();
        let (sent, read) = mpsc::channel::<Read>();
        let stop = Arc::new(AtomicBool::new(false));
        let (path, flag) = (path.to_path_buf(), stop.clone());
        std::thread::spawn(move || {
            let mut book = Pages::open(&path, &flag).and_then(|mut b| {
                b.typeset(page, &flag)?;
                Ok(b)
            });
            for index in asked {
                if flag.load(Ordering::Relaxed) {
                    return;
                }
                let got = match &mut book {
                    Ok(book) => u32::try_from(index)
                        .map_err(|_| "no such page".to_string())
                        .and_then(|p| book.text(p, &flag).map_err(|f| f.to_string())),
                    Err(f) => Err(f.to_string()),
                };
                if sent.send((index, got)).is_err() {
                    return;
                }
            }
        });
        Self::with(asks, read, stop)
    }

    fn with(asks: Sender<usize>, read: Receiver<Read>, stop: Arc<AtomicBool>) -> Texts {
        Texts {
            asks,
            read,
            pages: HashMap::new(),
            bytes: 0,
            asked: None,
            last: 0,
            read_once: HashSet::new(),
            empty: HashSet::new(),
            stop,
        }
    }

    /// The text of page `index`, if it was read.
    pub fn get(&self, index: usize) -> Option<&PageText> {
        self.pages.get(&index)
    }

    /// Asks for page `index`, unless it is kept or already asked.
    pub fn ask(&mut self, index: usize) {
        self.last = index;
        if self.pages.contains_key(&index) || self.asked == Some(index) {
            return;
        }
        if self.asked.is_none() && self.asks.send(index).is_ok() {
            self.asked = Some(index);
        }
    }

    /// Takes what came: true if a page did.
    pub fn poll(&mut self) -> bool {
        let mut came = false;
        loop {
            match self.read.try_recv() {
                Ok((index, got)) => {
                    if self.asked == Some(index) {
                        self.asked = None;
                    }
                    // A page that cannot be read is searched as empty.
                    let text = got.unwrap_or_default();
                    self.read_once.insert(index);
                    if text.text.trim().is_empty() {
                        self.empty.insert(index);
                    }
                    self.bytes += bytes_of(&text);
                    self.pages.insert(index, text);
                    self.keep_within();
                    came = true;
                }
                Err(TryRecvError::Empty) => return came,
                Err(TryRecvError::Disconnected) => {
                    // The thread ended (it could not open the PDF): every
                    // page asked counts as empty.
                    if let Some(index) = self.asked.take() {
                        self.pages.insert(index, PageText::default());
                        came = true;
                    }
                    return came;
                }
            }
        }
    }

    /// The pages read so far, and how many of them have no text.
    pub fn without_text(&self) -> (usize, usize) {
        (self.read_once.len(), self.empty.len())
    }

    /// Lets go of the pages farthest from the last one asked, over `KEPT`.
    fn keep_within(&mut self) {
        while self.bytes > KEPT && self.pages.len() > 1 {
            let last = self.last;
            let Some(&far) = self.pages.keys().max_by_key(|i| i.abs_diff(last)) else {
                return;
            };
            if let Some(gone) = self.pages.remove(&far) {
                self.bytes -= bytes_of(&gone);
            }
        }
    }
}

/// The first match of `pattern` in `text` that starts at character `from`
/// or after (forward), or the last that starts before it (backward; `None`,
/// from the end). Each line is searched alone, as in the viewer: `*` does
/// not go across lines. In characters of the page's text.
pub fn find(
    text: &PageText,
    pattern: &Pattern,
    forward: bool,
    from: Option<usize>,
) -> Option<(usize, usize)> {
    let mut lines = Vec::new();
    let mut start = 0;
    for line in text.text.split('\n') {
        let len = line.chars().count();
        lines.push((start, line));
        start += len + 1;
    }
    if forward {
        let from = from.unwrap_or(0);
        for (at, line) in lines {
            let len = line.chars().count();
            if at + len < from {
                continue;
            }
            let inside = from.saturating_sub(at);
            if let Some((s, e)) = pattern.find_in_line(line, inside) {
                return Some((at + s, at + e));
            }
        }
        None
    } else {
        let before = from.unwrap_or(usize::MAX);
        for (at, line) in lines.into_iter().rev() {
            if at >= before {
                continue;
            }
            let len = line.chars().count();
            let inside = (before - at).min(len + 1);
            if let Some((s, e)) = pattern.rfind_in_line(line, inside) {
                return Some((at + s, at + e));
            }
        }
        None
    }
}

/// The boxes of the characters `start..end` of the page, one for each line
/// they go across: a line end, or a character wholly below the box so far,
/// starts another. A box of no size (a space put between lines) is passed
/// over.
pub fn areas(text: &PageText, (start, end): (usize, usize)) -> Vec<Area> {
    let mut out: Vec<Area> = Vec::new();
    let mut line: Option<Area> = None;
    for (c, b) in text
        .text
        .chars()
        .zip(&text.boxes)
        .skip(start)
        .take(end.saturating_sub(start))
    {
        if c == '\n' {
            out.extend(line.take());
            continue;
        }
        if b.0 == b.2 && b.1 == b.3 {
            continue;
        }
        if line.is_some_and(|l| b.1 >= l.3) {
            out.extend(line.take());
        }
        line = Some(match line {
            None => *b,
            Some(l) => (l.0.min(b.0), l.1.min(b.1), l.2.max(b.2), l.3.max(b.3)),
        });
    }
    out.extend(line);
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::SearchSpec;

    fn page(text: &str) -> PageText {
        let boxes = text
            .chars()
            .enumerate()
            .map(|(i, _)| (i as f32 / 100.0, 0.0, (i + 1) as f32 / 100.0, 0.1))
            .collect();
        PageText {
            text: text.into(),
            boxes,
        }
    }

    fn pattern(text: &str) -> Pattern {
        Pattern::new(&SearchSpec {
            text: text.into(),
            case_sensitive: false,
            hex: false,
            regex: false,
            unicode: false,
        })
        .unwrap()
    }

    #[test]
    fn a_match_across_two_lines_is_marked_on_each() {
        // "ab" on a line, "cd" on the one under it, joined by a space of no
        // size.
        let text = PageText {
            text: "ab cd".into(),
            boxes: vec![
                (0.1, 0.0, 0.2, 0.1),
                (0.2, 0.0, 0.3, 0.1),
                (0.0, 0.1, 0.0, 0.1),
                (0.0, 0.1, 0.1, 0.2),
                (0.1, 0.1, 0.2, 0.2),
            ],
        };
        assert_eq!(
            areas(&text, (1, 4)),
            [(0.2, 0.0, 0.3, 0.1), (0.0, 0.1, 0.1, 0.2)]
        );
    }

    #[test]
    fn a_term_is_found_line_by_line_either_way() {
        let p = page("one ação\ntwo AÇÃO\nthree");
        let acao = pattern("ação");
        // No difference of case, accents and all (`AÇÃO` is `ação`).
        assert_eq!(find(&p, &acao, true, None), Some((4, 8)));
        assert_eq!(find(&p, &acao, true, Some(5)), Some((13, 17)));
        assert_eq!(find(&p, &acao, true, Some(14)), None);
        assert_eq!(find(&p, &acao, false, None), Some((13, 17)));
        assert_eq!(find(&p, &acao, false, Some(13)), Some((4, 8)));
        assert_eq!(find(&p, &acao, false, Some(4)), None);
        // `*` within a line only.
        assert_eq!(find(&p, &pattern("one*two"), true, None), None);
        assert_eq!(find(&p, &pattern("t*e"), true, None), Some((18, 22)));
    }

    #[test]
    fn a_match_has_a_box_for_each_line_it_goes_across() {
        let p = page("ab\ncd");
        assert_eq!(areas(&p, (0, 2)), [(0.0, 0.0, 0.02, 0.1)]);
        assert_eq!(areas(&p, (1, 5)).len(), 2);
        assert!(areas(&p, (9, 12)).is_empty());
    }
}
