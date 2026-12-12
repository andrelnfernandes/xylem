//! `R` in a comic (docs/plans/viewer-comics.md, stage 5): where the reading
//! stopped and, with `reading_stats`, the time read, kept in `reading.toml`
//! as for the books (`crate::reading`).
//!
//! A comic does not say who it is in a way that can be trusted: it is known
//! by the hash of its first bytes and its size. The place is the page (from
//! 0, never the pair), in `Record.line`, with `Record.chapter` 0. A comic has
//! no words: only the seconds and the sessions are kept, and no speed.

use std::time::{Duration, Instant};

use crate::reading::{self, Clock, MAX_SESSIONS, Move, Record, Session};

/// What is kept of the comic open, while it is read.
#[derive(Debug, Default)]
pub struct Memory {
    /// What the comic is known by, once its bytes were read (in another
    /// thread).
    pub id: Option<String>,
    /// `R` asked to keep it.
    pub remembered: bool,
    /// The page on the screen (the left one of two), and how many there are.
    pub page: usize,
    pub pages: usize,
    /// The farthest the reading went, from 0 to 1.
    pub farthest: f64,
    /// The reading moved since the comic opened: there is something to keep.
    pub moved: bool,
    pub clock: Option<Clock>,
    pub ended: Vec<Session>,
    /// Its name, from `ComicInfo.xml`: kept only with `titles`.
    pub name: Option<String>,
    pub titles: bool,
    /// Read from right to left (`true`) or from left to right, as the reader
    /// chose with `M`, against what `ComicInfo.xml` says; `None`, as it says.
    pub rtl: Option<bool>,
    /// A PDF, read as a comic: the notes say so.
    pub pdf: bool,
    /// A PDF turned by quarters clockwise (`>` and `<`): kept with `R`.
    pub turns: u8,
}

impl Drop for Memory {
    /// The viewer closed: what is kept of a remembered comic is written.
    fn drop(&mut self) {
        if self.remembered && (self.moved || self.clock.is_some()) {
            let _ = self.keep();
        }
    }
}

impl Memory {
    fn word(&self) -> &'static str {
        if self.pdf { "PDF" } else { "comic" }
    }

    /// `R`: keeps the comic, at the page on the screen, and starts the clock
    /// with `stats`; again, forgets it. What the note says.
    pub fn toggle(&mut self, stats: bool, idle: Duration, now: Instant) -> Result<String, String> {
        let Some(id) = self.id.clone() else {
            return Err(format!("Still reading the {}: R in a moment", self.word()));
        };
        let mut store = reading::load();
        let note = if self.remembered {
            store.forget(&id);
            self.remembered = false;
            self.clock = None;
            self.ended.clear();
            format!("Forgotten: nothing is kept of this {}", self.word())
        } else {
            self.remembered = true;
            store.put(Record {
                id,
                line: self.page,
                at: reading::now_secs(),
                rtl: self.rtl,
                turns: self.turns,
                ..Default::default()
            });
            if stats {
                self.start_clock(idle, now);
                "Remembering where you stop and the time read (R forgets)".into()
            } else {
                "Remembering where you stop (R forgets)".into()
            }
        };
        reading::save(&store).map_err(|e| format!("Cannot keep it: {e}"))?;
        Ok(note)
    }

    /// The clock of the time read, from `now`.
    pub fn start_clock(&mut self, idle: Duration, now: Instant) {
        let mut clock = Clock::new(idle);
        clock.start(now, 0.0, reading::now_secs());
        self.clock = Some(clock);
    }

    /// After a key: the page on the screen (`page`, the left one) and the last
    /// one shown (`last`), and the time.
    pub fn after_key(&mut self, page: usize, last: usize, now: Instant) {
        if !self.remembered {
            return;
        }
        if page != self.page {
            self.page = page;
            self.moved = true;
        }
        if self.pages > 0 {
            let done = (last + 1) as f64 / self.pages as f64;
            self.farthest = self.farthest.max(done.min(1.0));
        }
        if let Some(clock) = &mut self.clock
            && let Some(ended) = clock.key(now, 0.0, Move::Other, reading::now_secs())
        {
            self.ended.push(ended);
        }
    }

    /// Writes what is kept of this comic: the page and, with the clock, the
    /// time read since it opened.
    pub fn keep(&mut self) -> std::io::Result<()> {
        let Some(id) = self.id.clone() else {
            return Ok(());
        };
        let now = reading::now_secs();
        let mut store = reading::load();
        let mut r = store.get(&id).cloned().unwrap_or(Record {
            id,
            ..Default::default()
        });
        (r.chapter, r.line) = (0, self.page);
        r.at = now;
        r.rtl = self.rtl;
        r.turns = self.turns;
        if let Some(mut clock) = self.clock.take() {
            let mut sessions = std::mem::take(&mut self.ended);
            sessions.extend(clock.end());
            if clock.seconds > 0.0 || !sessions.is_empty() {
                r.seconds += clock.seconds.round() as u64;
                r.farthest = r.farthest.max(self.farthest);
                if r.first == 0 {
                    r.first = sessions.first().map_or(now, |s| s.start);
                }
                r.last = now;
                if r.finished == 0 && r.farthest >= 0.999 {
                    r.finished = now;
                }
                r.sessions.extend(sessions);
                let over = r.sessions.len().saturating_sub(MAX_SESSIONS);
                r.sessions.drain(..over);
            }
            r.title = if self.titles { self.name.clone() } else { None };
            r.author = None;
        }
        store.put(r);
        reading::save(&store)
    }
}
