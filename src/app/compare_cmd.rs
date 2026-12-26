//! The two-file comparison (`J`, docs/plans/jfc.md): its state, its keys,
//! and the diff computed in a thread.

use super::*;
use crate::charset::Charset;
use crate::compare::{self as diff, Bytes, Diff, Kind, SideText};
use crate::model::tree::FileKind;
use crate::viewer::lines::Lines;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Instant, SystemTime};

/// J: two files side by side, each read as V reads it.
pub struct CompareView {
    pub sides: [Viewer; 2],
    /// The side `O` and the search act on.
    pub focus: usize,
    pub result: CompareState,
    /// First row on screen, and the first screen line of it when wrapped.
    pub top: usize,
    pub sub_top: usize,
    /// Horizontal offset of both sides.
    pub left: usize,
    pub wrap: bool,
    pub note: Option<String>,
    /// The match the search found, highlighted on its side.
    pub hit: Option<CompareHit>,
    /// Direction of the last search.
    pub forward: bool,
    /// The row and side a search that ran out of time stopped at.
    resume: Option<(usize, usize)>,
    /// When each side was last modified, as its window lists it.
    pub modified: [Option<SystemTime>; 2],
    job: Option<CompareJob>,
    /// Where each side's raw bytes are read for a byte comparison, as its
    /// window was when the comparison opened.
    sources: [ByteSource; 2],
    /// The screen lines of the last row counted whole, wrapped: stepping
    /// through a huge line counts it once, not at each step.
    tall: std::cell::Cell<Option<(TallKey, usize)>>,
    /// Line-diff threads this view has started.
    #[cfg(test)]
    line_threads: usize,
    /// The next comparison thread panics, as a bug would make it.
    #[cfg(test)]
    panic_in_thread: bool,
}

/// What the screen lines of a wrapped row depend on: the row, the lines of
/// each side in it, whether it differs (cut by cells), and the widths. The
/// texts too, which only `start` changes, and it forgets the count.
type TallKey = (usize, [Option<usize>; 2], bool, [usize; 2]);

/// The rows `text` takes on screen at `width`: cut by cells where the row
/// differs, as the screen draws it, else wrapped at words.
fn screen_rows(
    text: &str,
    width: usize,
    differs: bool,
) -> Box<dyn Iterator<Item = viewer::WrapRow> + '_> {
    if differs {
        Box::new(viewer::CellRows::new(text, width))
    } else {
        Box::new(viewer::WrapRows::new(text, width))
    }
}

/// How long a search may walk the rows before it stops and says so.
const SEARCH_TIME: std::time::Duration = std::time::Duration::from_millis(300);

/// How a search through the rows ended.
#[derive(Debug, PartialEq, Eq)]
enum Searched {
    Found,
    Nothing,
    /// Out of time: Space, + and - go on from where it stopped.
    TimedOut,
}

/// A match of the search: its row on screen, the side it is on, and its
/// columns (in characters) in that side's line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompareHit {
    pub row: usize,
    pub side: usize,
    pub start: usize,
    pub end: usize,
}

pub enum CompareState {
    Working,
    Lines(Diff),
    Bytes(Bytes),
    /// Esc stopped the work, or it failed (the note says which).
    Stopped,
}

/// What a comparison thread sends back: its generation, and what it found.
type Found = (u64, std::io::Result<CompareState>);

/// The comparison being worked out in a thread, or due to start in one.
struct CompareJob {
    /// Only a result of this generation is taken: a swap or a new codepage
    /// starts a new one, and what an older thread finds is dropped.
    generation: u64,
    tx: Sender<Found>,
    rx: Receiver<Found>,
    stop: Stop,
    /// The thread is running. A line diff waits for the one before it.
    started: bool,
}

/// Stops a byte comparison between two blocks, when set or dropped: a job
/// replaced, stopped by Esc or closed with the view lets its thread go. The
/// line diff cannot be stopped; its deadline ends it.
struct Stop(Arc<AtomicBool>);

impl Drop for Stop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

/// Generations are unique in the whole program.
static GENERATION: AtomicU64 = AtomicU64::new(0);

/// A line diff is running. It cannot be stopped and holds both sides'
/// lines until its deadline, so there is only one at a time in the whole
/// program: a new one waits for it (cycling codepages with O, or closing
/// and opening J again, would otherwise pile copies up).
static LINE_THREAD: AtomicBool = AtomicBool::new(false);

/// The line-diff thread's hold on `LINE_THREAD`, let go when it ends.
struct LineSlot;

impl LineSlot {
    fn take() -> Option<LineSlot> {
        LINE_THREAD
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_ok()
            // Lazily: a slot made and dropped on failure would free the
            // flag someone else holds.
            .then(|| LineSlot)
    }
}

impl Drop for LineSlot {
    fn drop(&mut self) {
        LINE_THREAD.store(false, Ordering::Release);
    }
}

/// Where a side's raw bytes come from: its window's disk, machine or archive.
#[derive(Clone)]
enum ByteSource {
    Disk,
    Remote(Arc<crate::remote::Remote>),
    Archive(PathBuf),
    /// Zeros with no end; the flag is set once the reader is dropped.
    #[cfg(test)]
    Endless(Arc<AtomicBool>),
}

impl ByteSource {
    fn of(pane: &Pane) -> Self {
        if let Some(remote) = &pane.remote {
            ByteSource::Remote(remote.clone())
        } else if let Some(root) = &pane.archive {
            ByteSource::Archive(root.clone())
        } else {
            ByteSource::Disk
        }
    }

    /// The whole file, streamed: no size limit, read in the thread.
    fn open(&self, path: &Path) -> std::io::Result<Box<dyn std::io::Read>> {
        Ok(match self {
            ByteSource::Disk => Box::new(fs::File::open(path)?),
            ByteSource::Remote(remote) => Box::new(remote.open(path)?),
            ByteSource::Archive(root) => {
                let entry = path.strip_prefix(root).unwrap_or(path);
                Box::new(archive::Extractor::open(root).extract(entry))
            }
            #[cfg(test)]
            ByteSource::Endless(dropped) => Box::new(tests::Endless(dropped.clone())),
        })
    }
}

/// The work a thread is given: owned copies, nothing shared with the screen.
/// The text goes as the bytes it was decoded from, and is only decoded and
/// split into lines in the thread.
enum Work {
    Lines([RawSide; 2]),
    Bytes([(ByteSource, PathBuf); 2]),
}

impl Work {
    fn run(self, stop: &AtomicBool) -> std::io::Result<CompareState> {
        match self {
            Work::Lines([left, right]) => {
                // The text hides a BOM, the last line end, the encoding:
                // files whose bytes differ are never "identical".
                let bytes_differ = left.data != right.data;
                let ((left, left_cut), (right, right_cut)) = (left.lines(), right.lines());
                let deadline = std::time::Instant::now() + diff::DIFF_TIME;
                let d = diff::diff_lines(
                    SideText {
                        lines: &left,
                        cut: left_cut,
                    },
                    SideText {
                        lines: &right,
                        cut: right_cut,
                    },
                    deadline,
                );
                Ok(CompareState::Lines(diff::Diff { bytes_differ, ..d }))
            }
            Work::Bytes([(lf, lp), (rf, rp)]) => {
                let (mut a, mut b) = (lf.open(&lp)?, rf.open(&rp)?);
                diff::compare_bytes(&mut a, &mut b, stop).map(CompareState::Bytes)
            }
        }
    }
}

/// A side's text as the diff is given it: the bytes and codepage the
/// viewer decoded, not the lines it shows, which hide tabs, controls, bidi
/// controls and line ends (two files differing only there would compare
/// equal).
struct RawSide {
    data: Vec<u8>,
    charset: Charset,
    /// The lines the viewer has: line i of the diff is line i on screen.
    count: usize,
    cut: bool,
}

impl RawSide {
    fn of(v: &Viewer) -> Option<Self> {
        let count = v.text_lines()?.len();
        let (data, charset) = v.text_source()?;
        Some(RawSide {
            data: data.to_vec(),
            charset,
            count,
            // Read up to the limit: the file may go on, whatever size its
            // listing gave (a remote one's can be stale).
            cut: v.was_cut() || data.len() >= v.load.limits.output,
        })
    }

    /// The lines as the diff takes them: one more than it compares, so it
    /// can tell the side was longer. The bytes go once they are split.
    /// Also whether the side counts as cut: it was, or its text splits into
    /// another number of lines than the screen shows (something took lines
    /// out or put them in), and then line i may not be line i: what the
    /// comparison finds is never "identical".
    fn lines(self) -> (Vec<String>, bool) {
        let most = self.count.min(diff::MAX_LINES + 1);
        // One more, to tell a text with more lines than the screen.
        let mut lines = crate::viewer::raw_lines(&self.data, self.charset, most + 1);
        let differs = if self.count <= diff::MAX_LINES {
            lines.len() != self.count
        } else {
            lines.len() < most
        };
        lines.truncate(most);
        (lines, self.cut || differs)
    }
}

/// Where a side of a comparison is read from.
#[derive(Clone, Copy)]
enum Origin {
    /// As window `i` shows it: from its disk, its machine or its archive.
    Window(usize),
    /// This disk, whatever the windows show: a path typed in J's prompt
    /// while the window is on a remote machine or in an archive.
    Disk,
}

/// A side of a comparison: where it is read from, its path and size.
type Side = (Origin, PathBuf, u64);

/// When `path` was last modified, as `pane`'s tree lists it.
fn modified_in(pane: &Pane, path: &Path) -> Option<SystemTime> {
    let dir = pane.tree.find(path.parent()?)?;
    let name = path.file_name()?;
    pane.tree
        .node(dir)
        .files
        .iter()
        .find(|f| f.name == name)?
        .modified
}

impl CompareView {
    /// Rows to scroll over: the diff's, or while there is none, the longer
    /// side's lines.
    pub fn rows(&self) -> usize {
        match &self.result {
            CompareState::Lines(d) => d.rows.len(),
            _ => self
                .sides
                .iter()
                .map(|s| s.text_lines().map_or(0, Lines::len))
                .max()
                .unwrap_or(0),
        }
    }

    /// The lines of row `r`, on the left and on the right: the diff's, or
    /// while there is none, line `r` of each side.
    fn row_lines(&self, r: usize) -> Option<[Option<usize>; 2]> {
        match &self.result {
            CompareState::Lines(d) => d.rows.get(r).map(|row| [row.left, row.right]),
            _ => {
                let lens = self
                    .sides
                    .each_ref()
                    .map(|s| s.text_lines().map_or(0, Lines::len));
                (r < lens[0].max(lens[1])).then(|| lens.map(|n| (r < n).then_some(r)))
            }
        }
    }

    /// Whether row `r` differs: then the screen cuts it by cells.
    fn row_differs(&self, r: usize) -> bool {
        match &self.result {
            CompareState::Lines(d) => d.rows.get(r).is_some_and(|row| row.kind != Kind::Same),
            _ => false,
        }
    }

    /// How many screen lines row `r` takes when wrapped, from its `skip`th
    /// on, at most `most`: those of its taller side, cut as the screen
    /// cuts them. A row is counted whole once, and the count kept while
    /// it stays the top row's: a line can be huge, and stepping through
    /// it must not count it again at each step.
    fn wrapped_lines(&self, r: usize, skip: usize, most: usize) -> usize {
        let Some(index) = self.row_lines(r) else {
            return 0;
        };
        let differs = self.row_differs(r);
        let key = (
            r,
            index,
            differs,
            self.sides.each_ref().map(|s| s.width.max(1)),
        );
        let total = match self.tall.get() {
            Some((k, n)) if k == key => n,
            _ => {
                let n = (0..2)
                    .map(|s| {
                        let side = &self.sides[s];
                        index[s]
                            .and_then(|i| side.text_lines()?.get(i))
                            .map_or(0, |text| screen_rows(text, key.3[s], differs).count())
                    })
                    .max()
                    .unwrap_or(0);
                self.tall.set(Some((key, n)));
                n
            }
        };
        total.saturating_sub(skip).min(most)
    }

    /// Down `count` screen lines, wrapped: through the top row's own lines
    /// before the next row, as V does.
    fn wrapped_down(&mut self, count: usize) {
        let rows = self.rows();
        let mut left = count;
        while left > 0 && self.top < rows {
            let more = self.wrapped_lines(self.top, self.sub_top + 1, left);
            if more >= left {
                self.sub_top += left;
                return;
            }
            if self.top + 1 >= rows {
                self.sub_top += more;
                return;
            }
            left -= more + 1;
            self.top += 1;
            self.sub_top = 0;
        }
    }

    /// Up `count` screen lines, wrapped.
    fn wrapped_up(&mut self, count: usize) {
        let mut left = count;
        while left > 0 {
            if self.sub_top >= left {
                self.sub_top -= left;
                return;
            }
            if self.top == 0 {
                self.sub_top = 0;
                return;
            }
            left -= self.sub_top + 1;
            self.top -= 1;
            self.sub_top = self
                .wrapped_lines(self.top, 0, usize::MAX)
                .saturating_sub(1);
        }
    }

    /// Keeps the top row, and its first screen line, within the rows: they
    /// change when a result arrives.
    fn clamp_top(&mut self) {
        let last = self.rows().saturating_sub(1);
        if self.top > last {
            self.top = last;
            self.sub_top = 0;
        }
        if self.sub_top > 0 && (!self.wrap || self.wrapped_lines(self.top, self.sub_top, 1) == 0) {
            self.sub_top = 0;
        }
    }

    /// Looks for the next match in the rows as they are on screen, the
    /// side in focus first in each row, and shows it. A new search starts
    /// at the top (or the end, going back); else it goes on from the last
    /// match, or from where a search that ran out of time stopped. At
    /// least one position is looked at; after `deadline`, no more.
    fn search(
        &mut self,
        pattern: &Pattern,
        forward: bool,
        new: bool,
        deadline: Instant,
    ) -> Searched {
        let order = [self.focus, 1 - self.focus];
        // A position is a row and which of the two sides, in `order`.
        let position = |row: usize, side: usize| row * 2 + usize::from(side != order[0]);
        let resume = self
            .resume
            .filter(|_| !new && self.forward == forward)
            .map(|(row, side)| position(row, side));
        // Where the last match is, in those positions.
        let at = self
            .hit
            .filter(|_| !new && resume.is_none())
            .map(|h| (position(h.row, h.side), h));
        self.forward = forward;
        self.resume = None;
        let Some(last) = (self.rows() * 2).checked_sub(1) else {
            return Searched::Nothing;
        };
        let from = resume.or(at.map(|(p, _)| p));
        let range: Box<dyn Iterator<Item = usize>> = match (from, forward) {
            (Some(p), true) => Box::new(p.min(last + 1)..=last),
            (Some(p), false) => Box::new((0..=p.min(last)).rev()),
            (None, true) => Box::new(0..=last),
            (None, false) => Box::new((0..=last).rev()),
        };
        let mut looked = false;
        for p in range {
            if looked && Instant::now() >= deadline {
                self.resume = Some((p / 2, order[p % 2]));
                return Searched::TimedOut;
            }
            looked = true;
            let (row, side) = (p / 2, order[p % 2]);
            let Some(text) = self
                .row_lines(row)
                .and_then(|l| l[side])
                .and_then(|i| self.sides[side].text_lines()?.get(i))
            else {
                continue;
            };
            // Only the position of the last match restricts its own line.
            let found = match at.filter(|&(q, _)| q == p) {
                Some((_, h)) if forward => pattern.find_in_line(text, h.start + 1),
                Some((_, h)) => pattern.rfind_in_line(text, h.start),
                None if forward => pattern.find_in_line(text, 0),
                None => pattern.rfind_in_line(text, usize::MAX),
            };
            if let Some((start, end)) = found {
                self.show(CompareHit {
                    row,
                    side,
                    start,
                    end,
                });
                return Searched::Found;
            }
        }
        Searched::Nothing
    }

    /// Scrolls to the match: its row, and its columns.
    fn show(&mut self, hit: CompareHit) {
        self.hit = Some(hit);
        let page = self.sides[hit.side].page.max(1);
        let width = self.sides[hit.side].width.max(1);
        if self.wrap {
            // Rows are of different heights: the hit's row goes to the top,
            // at the screen line of the match.
            self.top = hit.row;
            let differs = self.row_differs(hit.row);
            // The screen line the match starts on, as the screen cuts the
            // line: by cells, not characters, so wide letters count twice.
            self.sub_top = self
                .row_lines(hit.row)
                .and_then(|l| l[hit.side])
                .and_then(|i| self.sides[hit.side].text_lines()?.get(i))
                .and_then(|t| {
                    screen_rows(t, width, differs)
                        .position(|r| hit.start >= r.chars.start && hit.start < r.chars.end)
                })
                .unwrap_or(0);
        } else {
            if hit.row < self.top || hit.row >= self.top + page {
                self.top = hit.row.saturating_sub(page / 4);
            }
            self.sub_top = 0;
            if hit.start < self.left || hit.end > self.left + width {
                self.left = hit.start.saturating_sub(width / 4);
            }
        }
    }

    /// Starts the comparison again, as the sides are now, with a new
    /// generation. A thread still working is told to stop, and whatever it
    /// sends is dropped.
    fn start(&mut self) {
        let (tx, rx) = match self.job.take() {
            // Dropping the old job's `Stop` stops its byte comparison.
            Some(CompareJob { tx, rx, .. }) => (tx, rx),
            None => mpsc::channel(),
        };
        self.job = Some(CompareJob {
            generation: GENERATION.fetch_add(1, Ordering::Relaxed) + 1,
            tx,
            rx,
            stop: Stop(Arc::new(AtomicBool::new(false))),
            started: false,
        });
        self.result = CompareState::Working;
        self.tall.set(None);
        self.note = None;
        self.hit = None;
        self.resume = None;
        self.launch();
    }

    /// Starts the job's thread, unless it is a line diff and another line
    /// diff is still running: then it stays due, and `poll_compare` tries
    /// again.
    fn launch(&mut self) {
        let Some(job) = self.job.as_mut().filter(|j| !j.started) else {
            return;
        };
        let text = self.sides.iter().all(|s| s.text_lines().is_some());
        let slot = if text {
            match LineSlot::take() {
                Some(slot) => Some(slot),
                None => return,
            }
        } else {
            None
        };
        let work = match (RawSide::of(&self.sides[0]), RawSide::of(&self.sides[1])) {
            (Some(l), Some(r)) => Work::Lines([l, r]),
            _ => Work::Bytes([
                (self.sources[0].clone(), self.sides[0].path.clone()),
                (self.sources[1].clone(), self.sides[1].path.clone()),
            ]),
        };
        #[cfg(test)]
        if slot.is_some() {
            self.line_threads += 1;
        }
        job.started = true;
        let (tx, stop, generation) = (job.tx.clone(), job.stop.0.clone(), job.generation);
        #[cfg(test)]
        let panics = std::mem::take(&mut self.panic_in_thread);
        std::thread::spawn(move || {
            // A bug on hostile input must not leave the view working for
            // ever (the job keeps a sender, so nothing would ever arrive):
            // it is sent as a failure, never as a result.
            let found = crate::panic_guard::catch(|| {
                #[cfg(test)]
                assert!(!panics, "injected panic");
                work.run(&stop)
            })
            .unwrap_or_else(|| Err(std::io::Error::other("the comparison failed")));
            // Free before the result is seen, so the next diff can start.
            drop(slot);
            let _ = tx.send((generation, found));
        });
    }
}

impl App {
    /// J: the two files to compare. Two tagged in the list: the older one
    /// on the left. Else the file under the cursor on the left, and on the
    /// right, with the screen split, the file of the same name in the other
    /// window's directory; without it, the one a prompt asks for.
    pub(crate) fn jfc(&mut self) {
        let tagged = self.tagged_items();
        if let [(a, a_path), (b, b_path)] = tagged.as_slice() {
            // A FIFO or a device would block the screen when opened.
            if let Some(path) = [a_path, b_path].into_iter().find(|p| !self.is_regular(p)) {
                self.not_a_file(path);
                return;
            }
            let (a_side, b_side) = (
                (self.active, a_path.clone(), self.file(*a).size),
                (self.active, b_path.clone(), self.file(*b).size),
            );
            // Unknown or equal times keep the list's order.
            let swap = match (self.file(*a).modified, self.file(*b).modified) {
                (Some(a), Some(b)) => b < a,
                _ => false,
            };
            if swap {
                self.open_compare(b_side, a_side);
            } else {
                self.open_compare(a_side, b_side);
            }
            return;
        }
        if !tagged.is_empty() {
            self.message = Some("Tag two files to compare them, or use J on one".into());
        }
        let Some(f) = self.selected_file() else {
            return;
        };
        let left = (self.active, self.file_path(f), self.file(f).size);
        if !self.is_regular(&left.1) {
            self.not_a_file(&left.1);
            return;
        }
        match self.same_name_in_other(&left.1) {
            Some(right) => self.open_compare(left, right),
            None => self.ask_compare_with(left, ""),
        }
    }

    /// The file named as `path` in the other window's directory, if the
    /// screen is split and it is a file there (or a link to one), as
    /// `(window, path, size)`. Not when both windows are on this disk and
    /// on the same directory: that would be the file itself.
    fn same_name_in_other(&self, path: &Path) -> Option<(usize, PathBuf, u64)> {
        let other = self.other()?;
        let name = path.file_name()?;
        let dir = other.current();
        let other_dir = other.tree.path(dir);
        let both_on_disk = self.on_disk() && other.remote.is_none() && other.archive.is_none();
        if both_on_disk
            && let (Ok(a), Ok(b)) = (
                crate::platform::canonicalize(&other_dir),
                crate::platform::canonicalize(path.parent()?),
            )
            && a == b
        {
            return None;
        }
        let entry = other.tree.node(dir).files.iter().find(|f| f.name == name)?;
        let found = other_dir.join(name);
        let size = match entry.kind {
            FileKind::File => entry.size,
            // A link is as good as the file it points to, as in J's prompt.
            FileKind::Symlink if both_on_disk => {
                let meta = fs::metadata(&found).ok().filter(fs::Metadata::is_file)?;
                meta.len()
            }
            _ => return None,
        };
        Some((1 - self.active, found, size))
    }

    fn not_a_file(&mut self, path: &Path) {
        let name = path.file_name().unwrap_or(path.as_os_str());
        self.message = Some(format!("{} is not a file", name.to_string_lossy()));
    }

    /// `path`, of this window, is a regular file (or, on this disk, a link
    /// to one): what its listing says on a remote machine or in an archive.
    fn is_regular(&self, path: &Path) -> bool {
        if self.on_disk() {
            return fs::metadata(path).is_ok_and(|m| m.is_file());
        }
        let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
            return false;
        };
        self.tree.find(dir).is_some_and(|d| {
            self.tree
                .node(d)
                .files
                .iter()
                .any(|f| f.name == name && f.kind == FileKind::File)
        })
    }

    /// The window shows this disk: not a remote machine, not an archive.
    fn on_disk(&self) -> bool {
        self.remote.is_none() && self.archive.is_none()
    }

    /// The folder of this disk a path typed in J's prompt starts from: the
    /// window's, or the one its archive is in; on a remote machine, the
    /// one Xylem runs in.
    pub(crate) fn disk_dir(&self) -> PathBuf {
        let pane = self.outer.as_deref().unwrap_or(self);
        if pane.remote.is_none() {
            pane.current_path()
        } else {
            std::env::current_dir().unwrap_or_else(|_| PathBuf::from(std::path::MAIN_SEPARATOR_STR))
        }
    }

    /// Asks for the file to compare `left` with: `text`, or the folder of
    /// this disk the window is on.
    fn ask_compare_with(&mut self, left: (usize, PathBuf, u64), text: &str) {
        let disk = if self.on_disk() {
            ""
        } else {
            " (a file on this disk)"
        };
        let label = format!("COMPARE {} with{disk}: ", fit_name(&left.1));
        let text = if text.is_empty() {
            let mut dir = self.disk_dir().to_string_lossy().into_owned();
            if !dir.ends_with(std::path::MAIN_SEPARATOR) {
                dir.push(std::path::MAIN_SEPARATOR);
            }
            dir
        } else {
            text.to_string()
        };
        self.open_prompt(PromptKind::CompareWith { left }, label, &text);
    }

    /// J's prompt: compares `left` with the file typed, a path of this disk
    /// taken as Log takes it. One that is not there, or is not a file, is
    /// said, and the prompt stays.
    pub(crate) fn compare_with(&mut self, left: (usize, PathBuf, u64), text: &str) {
        let path = ops::resolve_path(text, &self.disk_dir());
        let found = crate::platform::canonicalize(&path).and_then(|p| Ok((fs::metadata(&p)?, p)));
        let right = match found {
            Ok((meta, path)) if meta.is_file() => (path, meta.len()),
            Ok((_, path)) => {
                self.ask_compare_with(left, text);
                self.message = Some(format!("{} is not a file", path.display()));
                return;
            }
            Err(e) => {
                self.ask_compare_with(left, text);
                self.message = Some(format!("Cannot compare with {text}: {e}"));
                return;
            }
        };
        // The window's own reading, when it is on this disk.
        let origin = if self.on_disk() {
            Origin::Window(self.active)
        } else {
            Origin::Disk
        };
        let (pane, path, size) = left;
        self.open_sides(
            (Origin::Window(pane), path, size),
            (origin, right.0, right.1),
        );
    }

    /// J: compares two files, each `(window, path, size)` read as V reads
    /// it from that window. The diff is worked out in a thread.
    pub fn open_compare(&mut self, left: (usize, PathBuf, u64), right: (usize, PathBuf, u64)) {
        let side = |(pane, path, size): (usize, PathBuf, u64)| (Origin::Window(pane), path, size);
        self.open_sides(side(left), side(right));
    }

    fn open_sides(&mut self, left: Side, right: Side) {
        let read = |(origin, path, size): &Side| {
            let (viewer, source, modified) = match *origin {
                Origin::Window(pane) => {
                    let viewer = self.load_side(pane, path.clone(), *size)?;
                    // `load_side` has checked that the window exists.
                    let pane = self.panes.get(pane);
                    let source = pane.map_or(ByteSource::Disk, ByteSource::of);
                    (viewer, source, pane.and_then(|p| modified_in(p, path)))
                }
                Origin::Disk => {
                    let viewer = self.load_disk_side(path.clone(), *size)?;
                    (viewer, ByteSource::Disk, None)
                }
            };
            // A file of this disk the tree has not read: its own date.
            let modified = match (&source, modified) {
                (ByteSource::Disk, None) => fs::metadata(path).and_then(|m| m.modified()).ok(),
                (_, modified) => modified,
            };
            Ok::<_, std::io::Error>((viewer, source, modified))
        };
        let (l, r) = match (read(&left), read(&right)) {
            (Ok(l), Ok(r)) => (l, r),
            (Err(e), _) | (_, Err(e)) => {
                self.message = Some(format!("Cannot compare: {e}"));
                return;
            }
        };
        let wrap = l.0.wrap;
        let mut view = CompareView {
            sides: [l.0, r.0],
            focus: 0,
            result: CompareState::Working,
            top: 0,
            sub_top: 0,
            left: 0,
            wrap,
            note: None,
            hit: None,
            forward: true,
            resume: None,
            modified: [l.2, r.2],
            job: None,
            sources: [l.1, r.1],
            tall: std::cell::Cell::new(None),
            #[cfg(test)]
            line_threads: 0,
            #[cfg(test)]
            panic_in_thread: false,
        };
        view.start();
        self.compare = Some(view);
    }

    /// Takes the comparison's result when it arrives: true if there is
    /// something new to show.
    pub fn poll_compare(&mut self) -> bool {
        let Some(view) = &mut self.compare else {
            return false;
        };
        // A line diff waiting for the one before it to end.
        view.launch();
        let Some(job) = &view.job else {
            return false;
        };
        let mut found = None;
        while let Ok((generation, result)) = job.rx.try_recv() {
            if generation == job.generation {
                found = Some(result);
            }
        }
        let Some(result) = found else {
            return false;
        };
        view.job = None;
        // The rows change with the result.
        view.hit = None;
        view.resume = None;
        match result {
            Ok(state) => view.result = state,
            Err(e) => {
                view.result = CompareState::Stopped;
                view.note = Some(format!("Cannot compare: {e}"));
            }
        }
        view.clamp_top();
        true
    }

    /// A comparison being worked out: the screen is redrawn often.
    pub fn comparing(&self) -> bool {
        self.compare.as_ref().is_some_and(|v| v.job.is_some())
    }

    /// F and B ask for the term and search from the top or the end; Space,
    /// + and - go on from the last match.
    fn compare_search_key(&mut self, c: char) {
        if let Some(view) = &mut self.compare
            && matches!(view.result, CompareState::Bytes(_))
        {
            view.note = Some("Nothing to search in a byte comparison".into());
            return;
        }
        let forward = match c {
            'f' | 'F' | '+' => true,
            'b' | 'B' | '-' => false,
            _ => self.compare.as_ref().is_none_or(|v| v.forward),
        };
        if matches!(c, 'f' | 'F' | 'b' | 'B') {
            let spec = self.search.clone().unwrap_or_else(|| SearchSpec::new(""));
            let text = spec.text.clone();
            let kind = PromptKind::ViewerSearch {
                spec,
                forward,
                from: SearchFrom::Edge,
            };
            let label = kind.search_label().unwrap_or_default();
            self.open_prompt(kind, label, &text);
        } else if let Some(spec) = self.search.clone() {
            self.compare_search(spec, forward, false);
        } else {
            self.compare_search_key(if forward { 'f' } else { 'b' });
        }
    }

    /// Searches the comparison for `spec`: from the start or the end (a new
    /// search), or from the last match.
    pub(crate) fn compare_search(&mut self, spec: SearchSpec, forward: bool, new: bool) {
        self.compare_search_until(spec, forward, new, Instant::now() + SEARCH_TIME);
    }

    fn compare_search_until(
        &mut self,
        spec: SearchSpec,
        forward: bool,
        new: bool,
        deadline: Instant,
    ) {
        if let Some(view) = &mut self.compare
            && matches!(view.result, CompareState::Bytes(_))
        {
            view.note = Some("Nothing to search in a byte comparison".into());
            return;
        }
        let pattern = match Pattern::new(&spec) {
            Ok(p) => p,
            Err(e) => {
                if let Some(v) = &mut self.compare {
                    v.note = Some(e);
                }
                return;
            }
        };
        self.search = Some(spec);
        let Some(view) = &mut self.compare else {
            return;
        };
        view.note = None;
        match view.search(&pattern, forward, new, deadline) {
            Searched::Found => {}
            Searched::Nothing => view.note = Some("Not found".into()),
            Searched::TimedOut => {
                view.note = Some("Search stopped (took too long): Space continues".into());
            }
        }
    }

    pub fn compare_key(&mut self, key: KeyEvent) {
        // Letters are the keys as typed: with Ctrl or Alt, they are not
        // these (Ctrl+S is no swap), as in V. Ctrl and Alt together on a
        // sign is AltGr typing it, as Windows consoles report `{` and `}`
        // on many keyboards.
        if let KeyCode::Char(c) = key.code {
            let mods = key.modifiers.difference(KeyModifiers::SHIFT);
            let altgr = mods == KeyModifiers::CONTROL | KeyModifiers::ALT && !c.is_alphanumeric();
            if !mods.is_empty() && !altgr {
                return;
            }
        }
        if let KeyCode::Char(c @ ('f' | 'F' | 'b' | 'B' | ' ' | '+' | '-')) = key.code {
            self.compare_search_key(c);
            return;
        }
        let Some(view) = &mut self.compare else {
            return;
        };
        let last = view.rows().saturating_sub(1);
        let page = view.sides[view.focus].page.max(1);
        let hunks: &[usize] = match &view.result {
            CompareState::Lines(d) => &d.hunks,
            _ => &[],
        };
        let top = match key.code {
            KeyCode::Esc => {
                // Dropping the job stops a byte comparison.
                if view.job.take().is_some() {
                    view.result = CompareState::Stopped;
                    view.note = Some("Comparison stopped".into());
                } else {
                    self.compare = None;
                }
                return;
            }
            KeyCode::Char('}') => hunks.iter().copied().find(|&h| h > view.top),
            KeyCode::Char('{') => hunks.iter().copied().rev().find(|&h| h < view.top),
            // Wrapped, a row can be taller than the screen: these go by
            // screen line.
            KeyCode::Up | KeyCode::Down | KeyCode::PageUp | KeyCode::PageDown if view.wrap => {
                match key.code {
                    KeyCode::Up => view.wrapped_up(1),
                    KeyCode::Down => view.wrapped_down(1),
                    KeyCode::PageUp => view.wrapped_up(page),
                    _ => view.wrapped_down(page),
                }
                None
            }
            KeyCode::Up => Some(view.top.saturating_sub(1)),
            KeyCode::Down => Some((view.top + 1).min(last)),
            KeyCode::PageUp => Some(view.top.saturating_sub(page)),
            KeyCode::PageDown => Some(view.top.saturating_add(page).min(last)),
            KeyCode::Home => Some(0),
            KeyCode::End => Some(last),
            KeyCode::Left if !view.wrap => {
                view.left = view.left.saturating_sub(viewer::PAN_STEP);
                None
            }
            KeyCode::Right if !view.wrap => {
                view.left = view.left.saturating_add(viewer::PAN_STEP);
                None
            }
            KeyCode::Tab => {
                view.focus = 1 - view.focus;
                // Where a search stopped is a row and side in the old order
                // of the sides: under the new one it would skip a side.
                view.resume = None;
                None
            }
            KeyCode::Char('s' | 'S') => {
                view.sides.swap(0, 1);
                view.sources.swap(0, 1);
                view.modified.swap(0, 1);
                // The focus stays on the same file.
                view.focus = 1 - view.focus;
                view.start();
                Some(0)
            }
            KeyCode::Char('o' | 'O') => {
                view.sides[view.focus].cycle_charset();
                view.start();
                Some(0)
            }
            KeyCode::Char('w' | 'W') => {
                view.wrap = !view.wrap;
                view.left = 0;
                view.sub_top = 0;
                None
            }
            _ => None,
        };
        if let Some(top) = top {
            view.top = top;
            view.sub_top = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::write;

    /// Zeros with no end; sets its flag when dropped.
    pub(super) struct Endless(pub(super) Arc<AtomicBool>);

    impl std::io::Read for Endless {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            buf.fill(0);
            Ok(buf.len())
        }
    }

    impl Drop for Endless {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Relaxed);
        }
    }

    fn setup(files: &[(&str, &[u8])]) -> (tempfile::TempDir, App) {
        let tmp = crate::testing::tempdir();
        for (name, data) in files {
            write(tmp.path().join(name), data).unwrap();
        }
        let app = App::new(tmp.path().to_path_buf());
        (tmp, app)
    }

    /// Window 0's file `name`, as `open_compare` takes it.
    fn side(tmp: &tempfile::TempDir, name: &str) -> (usize, PathBuf, u64) {
        let path = tmp.path().join(name);
        let size = fs::metadata(&path).unwrap().len();
        (0, path, size)
    }

    fn press(app: &mut App, code: KeyCode) {
        app.handle_key(KeyEvent::new(code, KeyModifiers::NONE));
    }

    /// Polls until the comparison is no longer working.
    fn finish(app: &mut App) -> &CompareState {
        for _ in 0..1000 {
            app.poll_compare();
            let view = app.compare.as_ref().expect("the comparison is open");
            if !matches!(view.result, CompareState::Working) {
                return &app.compare.as_ref().unwrap().result;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the comparison did not finish");
    }

    fn counts(state: &CompareState) -> (usize, usize, usize) {
        match state {
            CompareState::Lines(d) => (d.removed, d.added, d.changed),
            _ => panic!("not a line diff"),
        }
    }

    #[test]
    fn opens_and_finishes() {
        let (tmp, mut app) = setup(&[("a.txt", b"a\nb\nc\n"), ("b.txt", b"a\nB\nc\n")]);
        app.open_compare(side(&tmp, "a.txt"), side(&tmp, "b.txt"));
        assert!(matches!(
            app.compare.as_ref().unwrap().result,
            CompareState::Working
        ));
        assert_eq!(counts(finish(&mut app)), (0, 0, 1));
        // Nothing more to come.
        assert!(!app.poll_compare());
    }

    #[test]
    fn esc_while_working_stops_and_a_new_compare_ignores_the_old_thread() {
        let (tmp, mut app) = setup(&[
            ("a.txt", b"a\nb\nc\n"),
            ("b.txt", b"a\nB\nc\n"),
            ("c.txt", b"x\ny\n"),
            ("d.txt", b"x\ny\n"),
        ]);
        app.open_compare(side(&tmp, "a.txt"), side(&tmp, "b.txt"));
        // No poll yet: still working, whatever the thread has done.
        press(&mut app, KeyCode::Esc);
        let view = app.compare.as_ref().unwrap();
        assert!(matches!(view.result, CompareState::Stopped));
        assert_eq!(view.note.as_deref(), Some("Comparison stopped"));
        // The first thread's late result is not taken for the stopped view.
        std::thread::sleep(Duration::from_millis(100));
        assert!(!app.poll_compare());
        assert!(matches!(
            app.compare.as_ref().unwrap().result,
            CompareState::Stopped
        ));

        app.open_compare(side(&tmp, "c.txt"), side(&tmp, "d.txt"));
        match finish(&mut app) {
            CompareState::Lines(d) => assert!(d.identical()),
            _ => panic!("not a line diff"),
        }
        std::thread::sleep(Duration::from_millis(100));
        assert!(!app.poll_compare());
        assert_eq!(counts(&app.compare.as_ref().unwrap().result), (0, 0, 0));

        // Esc once it is done closes.
        press(&mut app, KeyCode::Esc);
        assert!(app.compare.is_none());
    }

    #[test]
    fn swap_sides_recomputes() {
        let (tmp, mut app) = setup(&[("a.txt", b"x\ny\nz\n"), ("b.txt", b"x\nz\n")]);
        let (a, b) = (tmp.path().join("a.txt"), tmp.path().join("b.txt"));
        app.open_compare(side(&tmp, "a.txt"), side(&tmp, "b.txt"));
        // Swapped before the first result is taken: that result, of the
        // older generation, must not be shown for the swapped pair.
        press(&mut app, KeyCode::Char('S'));
        // However the two threads race, an older generation's result is
        // also in the channel, sent after the swap: it must be dropped.
        let job = app.compare.as_ref().unwrap().job.as_ref().unwrap();
        let stale = Diff {
            removed: 99,
            ..Diff::default()
        };
        job.tx
            .send((job.generation - 1, Ok(CompareState::Lines(stale))))
            .unwrap();
        assert_eq!(counts(finish(&mut app)), (0, 1, 0));
        let view = app.compare.as_ref().unwrap();
        assert_eq!((&view.sides[0].path, &view.sides[1].path), (&b, &a));
        std::thread::sleep(Duration::from_millis(100));
        app.poll_compare();
        assert_eq!(counts(&app.compare.as_ref().unwrap().result), (0, 1, 0));

        press(&mut app, KeyCode::Char('s'));
        assert_eq!(counts(finish(&mut app)), (1, 0, 0));
        let view = app.compare.as_ref().unwrap();
        assert_eq!((&view.sides[0].path, &view.sides[1].path), (&a, &b));
    }

    #[test]
    fn braces_go_to_the_next_hunk() {
        let left: String = (0..20).map(|i| format!("line {i}\n")).collect();
        let right = left
            .replace("line 3\n", "LINE 3\n")
            .replace("line 12\n", "LINE 12\n");
        let (tmp, mut app) = setup(&[("a.txt", left.as_bytes()), ("b.txt", right.as_bytes())]);
        app.open_compare(side(&tmp, "a.txt"), side(&tmp, "b.txt"));
        finish(&mut app);
        let top = |app: &App| app.compare.as_ref().unwrap().top;
        press(&mut app, KeyCode::Char('}'));
        assert_eq!(top(&app), 3);
        press(&mut app, KeyCode::Char('}'));
        assert_eq!(top(&app), 12);
        // No hunk after the last one: it stays.
        press(&mut app, KeyCode::Char('}'));
        assert_eq!(top(&app), 12);
        press(&mut app, KeyCode::Char('{'));
        assert_eq!(top(&app), 3);
        press(&mut app, KeyCode::Char('{'));
        assert_eq!(top(&app), 3);
        // The arrows and Home/End move both sides together.
        press(&mut app, KeyCode::Down);
        assert_eq!(top(&app), 4);
        press(&mut app, KeyCode::End);
        assert_eq!(top(&app), 19);
        press(&mut app, KeyCode::Down);
        assert_eq!(top(&app), 19);
        press(&mut app, KeyCode::Home);
        assert_eq!(top(&app), 0);
    }

    #[test]
    fn tab_changes_focus_and_o_recomputes_the_focused_side() {
        let (tmp, mut app) = setup(&[("a.txt", b"a\nb\n"), ("b.txt", b"a\nc\n")]);
        app.open_compare(side(&tmp, "a.txt"), side(&tmp, "b.txt"));
        finish(&mut app);
        press(&mut app, KeyCode::Tab);
        assert_eq!(app.compare.as_ref().unwrap().focus, 1);
        let before = app.compare.as_ref().unwrap().sides[1].charset();
        press(&mut app, KeyCode::Char('O'));
        let view = app.compare.as_ref().unwrap();
        assert!(matches!(view.result, CompareState::Working));
        assert_ne!(view.sides[1].charset(), before);
        assert_eq!(view.sides[0].charset(), before);
        finish(&mut app);
        press(&mut app, KeyCode::Char('W'));
        assert!(app.compare.as_ref().unwrap().wrap);
    }

    /// Two binary files of more than one 64 KiB block, differing far in.
    fn binary_pair() -> (Vec<u8>, Vec<u8>) {
        let a: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        let mut b = a.clone();
        b[100_000] ^= 0xff;
        b.extend_from_slice(&[0, 1, 2]);
        (a, b)
    }

    #[test]
    fn a_binary_pair_compares_bytes() {
        let (a, b) = binary_pair();
        let (tmp, mut app) = setup(&[("a.bin", &a), ("b.bin", &b)]);
        app.open_compare(side(&tmp, "a.bin"), side(&tmp, "b.bin"));
        match finish(&mut app) {
            CompareState::Bytes(b) => assert_eq!(
                *b,
                Bytes::Differ {
                    at: 100_000,
                    left: 200_000,
                    right: 200_003,
                }
            ),
            _ => panic!("not a byte comparison"),
        }
    }

    #[test]
    fn a_binary_side_streams_from_its_own_window_archive() {
        let (a, b) = binary_pair();
        let (tmp, mut app) = setup(&[("b.bin", &b)]);
        // The archive holds a.bin; no such file is on the disk.
        let zip_path = tmp.path().join("p.zip");
        let mut zip = zip::ZipWriter::new(fs::File::create(&zip_path).unwrap());
        zip.start_file("a.bin", zip::write::SimpleFileOptions::default())
            .unwrap();
        std::io::Write::write_all(&mut zip, &a).unwrap();
        zip.finish().unwrap();
        let mut inside = Pane::new(tmp.path().to_path_buf());
        inside.archive = Some(zip_path.clone());
        app.panes.push(inside);

        let entry = zip_path.join("a.bin");
        assert!(!entry.exists());
        app.open_compare((1, entry, a.len() as u64), side(&tmp, "b.bin"));
        match finish(&mut app) {
            CompareState::Bytes(b) => assert_eq!(
                *b,
                Bytes::Differ {
                    at: 100_000,
                    left: 200_000,
                    right: 200_003,
                }
            ),
            _ => panic!("not a byte comparison"),
        }
    }

    /// Opens a binary pair, then has both sides read from `Endless`
    /// sources: a byte comparison that only a stop ends. The flags tell
    /// when the thread has let go of its readers.
    fn endless_compare() -> (tempfile::TempDir, App, [Arc<AtomicBool>; 2]) {
        let (a, b) = binary_pair();
        let (tmp, mut app) = setup(&[("a.bin", &a), ("b.bin", &b)]);
        app.open_compare(side(&tmp, "a.bin"), side(&tmp, "b.bin"));
        let dropped = [
            Arc::new(AtomicBool::new(false)),
            Arc::new(AtomicBool::new(false)),
        ];
        let view = app.compare.as_mut().unwrap();
        view.sources = [
            ByteSource::Endless(dropped[0].clone()),
            ByteSource::Endless(dropped[1].clone()),
        ];
        // S starts the comparison again, now on the endless sources.
        press(&mut app, KeyCode::Char('S'));
        std::thread::sleep(Duration::from_millis(50));
        assert!(!dropped[0].load(Ordering::Relaxed), "still comparing");
        (tmp, app, dropped)
    }

    fn wait_dropped(dropped: &[Arc<AtomicBool>; 2]) {
        for _ in 0..500 {
            if dropped.iter().all(|d| d.load(Ordering::Relaxed)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the byte comparison did not stop");
    }

    #[test]
    fn esc_stops_a_byte_comparison() {
        let (_tmp, mut app, dropped) = endless_compare();
        press(&mut app, KeyCode::Esc);
        assert!(matches!(
            app.compare.as_ref().unwrap().result,
            CompareState::Stopped
        ));
        wait_dropped(&dropped);
        press(&mut app, KeyCode::Esc);
        assert!(app.compare.is_none());
    }

    #[test]
    fn closing_the_view_stops_a_byte_comparison() {
        let (_tmp, mut app, dropped) = endless_compare();
        app.compare = None;
        wait_dropped(&dropped);
    }

    #[test]
    fn cycling_codepages_keeps_one_line_thread() {
        let (tmp, mut app) = setup(&[("a.txt", b"a\nb\n"), ("b.txt", b"a\nc\n")]);
        app.open_compare(side(&tmp, "a.txt"), side(&tmp, "b.txt"));
        finish(&mut app);
        // A line diff still running: here, the slot held by the test (other
        // tests' diffs may hold it a moment first).
        let mut held = None;
        for _ in 0..500 {
            held = LineSlot::take();
            if held.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(held.is_some(), "the line slot never came free");
        let before = app.compare.as_ref().unwrap().line_threads;
        for _ in 0..6 {
            press(&mut app, KeyCode::Char('O'));
        }
        std::thread::sleep(Duration::from_millis(50));
        assert!(!app.poll_compare());
        let view = app.compare.as_ref().unwrap();
        assert!(matches!(view.result, CompareState::Working));
        assert_eq!(view.line_threads, before, "none starts while one runs");

        // Once it ends, one diff runs: of the sides as they are now.
        drop(held);
        finish(&mut app);
        assert_eq!(app.compare.as_ref().unwrap().line_threads, before + 1);
    }

    #[test]
    fn a_panic_in_the_thread_is_a_failure_and_frees_the_line_slot() {
        let (tmp, mut app) = setup(&[("a.txt", b"a\nb\n"), ("b.txt", b"a\nb\n")]);
        app.open_compare(side(&tmp, "a.txt"), side(&tmp, "b.txt"));
        finish(&mut app);
        let view = app.compare.as_mut().unwrap();
        view.panic_in_thread = true;
        press(&mut app, KeyCode::Char('S'));
        assert!(matches!(finish(&mut app), CompareState::Stopped));
        let view = app.compare.as_ref().unwrap();
        assert_eq!(
            view.note.as_deref(),
            Some("Cannot compare: the comparison failed")
        );
        // The slot came free: the next line diff runs, and finds them equal.
        press(&mut app, KeyCode::Char('S'));
        match finish(&mut app) {
            CompareState::Lines(d) => assert!(d.identical()),
            _ => panic!("not a line diff"),
        }
    }

    #[test]
    fn a_side_whose_lines_do_not_match_the_screen_counts_as_cut() {
        let raw = |count: usize| RawSide {
            data: b"a\nb\nc\n".to_vec(),
            charset: Charset::Utf8,
            count,
            cut: false,
        };
        let (lines, cut) = raw(3).lines();
        assert_eq!((lines.len(), cut), (3, false));
        // The screen has fewer lines than the text: line i may not be line i.
        let (lines, cut) = raw(2).lines();
        assert_eq!((lines.len(), cut), (2, true));
        let (lines, cut) = raw(4).lines();
        assert_eq!((lines.len(), cut), (3, true));
    }

    #[test]
    fn a_log_side_keeps_its_escapes() {
        // vte would swallow the newline inside the unterminated OSC string.
        let (tmp, mut app) = setup(&[
            ("a.log", b"start\x1b]0;t\nA\n"),
            ("b.log", b"start\x1b]0;t\nB\n"),
        ]);
        app.open_compare(side(&tmp, "a.log"), side(&tmp, "b.log"));
        match finish(&mut app) {
            CompareState::Lines(d) => {
                assert!(!d.identical());
                assert_eq!(d.rows.len(), 2);
                assert_eq!(d.rows[1].kind, diff::Kind::Changed);
            }
            _ => panic!("not a line diff"),
        }
        let view = app.compare.as_ref().unwrap();
        let shown = view.sides[0].text_lines().unwrap();
        assert_eq!(shown.get(0), Some("start·]0;t"));
        assert_eq!(shown.get(1), Some("A"));
    }

    #[test]
    fn a_log_with_colors_compares_its_raw_text() {
        let (tmp, mut app) = setup(&[
            ("a.log", b"\x1b[31mred\x1b[0m\nz\n"),
            ("b.log", b"red\nz\n"),
        ]);
        app.open_compare(side(&tmp, "a.log"), side(&tmp, "b.log"));
        assert_eq!(counts(finish(&mut app)), (0, 0, 1));
        let view = app.compare.as_ref().unwrap();
        let shown = view.sides[0].text_lines().unwrap();
        assert_eq!(shown.get(0), Some("·[31mred·[0m"));
    }

    #[test]
    fn a_side_that_cannot_be_read_says_so() {
        let (tmp, mut app) = setup(&[("a.txt", b"a\n")]);
        app.open_compare(side(&tmp, "a.txt"), (0, tmp.path().join("none.txt"), 0));
        assert!(app.compare.is_none());
        assert!(
            app.message
                .as_deref()
                .unwrap()
                .starts_with("Cannot compare")
        );
    }

    /// F or B, the term, Enter.
    fn find(app: &mut App, key: char, text: &str) {
        press(app, KeyCode::Char(key));
        assert!(app.prompt.is_some(), "the search asks for a term");
        // The last term is in the line.
        app.handle_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
        for c in text.chars() {
            press(app, KeyCode::Char(c));
        }
        press(app, KeyCode::Enter);
    }

    fn hit(app: &App) -> Option<(usize, usize, usize, usize)> {
        let h = app.compare.as_ref().unwrap().hit?;
        Some((h.row, h.side, h.start, h.end))
    }

    #[test]
    fn search_finds_in_the_other_side() {
        let (tmp, mut app) = setup(&[
            ("a.txt", b"alpha\nbeta\ngamma\n"),
            ("b.txt", b"alpha\nbeta needle\nX\ngamma needle\n"),
        ]);
        app.open_compare(side(&tmp, "a.txt"), side(&tmp, "b.txt"));
        finish(&mut app);
        // Only the right side has it: its row is the diff's, not the line.
        find(&mut app, 'f', "needle");
        assert_eq!(hit(&app), Some((1, 1, 5, 11)));
        press(&mut app, KeyCode::Char(' '));
        assert_eq!(hit(&app), Some((3, 1, 6, 12)));
        let view = app.compare.as_ref().unwrap();
        assert_eq!(view.note, None);
        // No more: the hit stays where it was.
        press(&mut app, KeyCode::Char(' '));
        let view = app.compare.as_ref().unwrap();
        assert_eq!(view.note.as_deref(), Some("Not found"));
        assert_eq!(hit(&app), Some((3, 1, 6, 12)));

        // Both sides have it: the one in focus first, then the other.
        find(&mut app, 'f', "alpha");
        assert_eq!(hit(&app), Some((0, 0, 0, 5)));
        press(&mut app, KeyCode::Char(' '));
        assert_eq!(hit(&app), Some((0, 1, 0, 5)));
        press(&mut app, KeyCode::Tab);
        find(&mut app, 'f', "alpha");
        assert_eq!(hit(&app), Some((0, 1, 0, 5)));
        press(&mut app, KeyCode::Char(' '));
        assert_eq!(hit(&app), Some((0, 0, 0, 5)));
    }

    #[test]
    fn search_backwards() {
        let (tmp, mut app) = setup(&[
            ("a.txt", b"one\nneedle\n"),
            ("b.txt", b"one\nneedle\nneedle needle\n"),
        ]);
        app.open_compare(side(&tmp, "a.txt"), side(&tmp, "b.txt"));
        finish(&mut app);
        // From the end; at a row the other side comes before the first.
        find(&mut app, 'b', "needle");
        assert_eq!(hit(&app), Some((2, 1, 7, 13)));
        // Backwards goes on backwards, and takes the last match of a line.
        press(&mut app, KeyCode::Char(' '));
        assert_eq!(hit(&app), Some((2, 1, 0, 6)));
        press(&mut app, KeyCode::Char(' '));
        assert_eq!(hit(&app), Some((1, 1, 0, 6)));
        press(&mut app, KeyCode::Char(' '));
        assert_eq!(hit(&app), Some((1, 0, 0, 6)));
        // + turns around.
        press(&mut app, KeyCode::Char('+'));
        assert_eq!(hit(&app), Some((1, 1, 0, 6)));
        // F3 in the prompt flips the direction of the first search.
        press(&mut app, KeyCode::Char('f'));
        app.handle_key(KeyEvent::new(KeyCode::Char('u'), KeyModifiers::CONTROL));
        press(&mut app, KeyCode::F(3));
        for c in "one".chars() {
            press(&mut app, KeyCode::Char(c));
        }
        press(&mut app, KeyCode::Enter);
        assert_eq!(hit(&app), Some((0, 1, 0, 3)));
    }

    #[test]
    fn not_found_note() {
        let (tmp, mut app) = setup(&[("a.txt", b"a\nb\n"), ("b.txt", b"a\nc\n")]);
        app.open_compare(side(&tmp, "a.txt"), side(&tmp, "b.txt"));
        finish(&mut app);
        find(&mut app, 'f', "zzz");
        let view = app.compare.as_ref().unwrap();
        assert_eq!(view.note.as_deref(), Some("Not found"));
        assert!(view.hit.is_none());
        // A new comparison drops the hit.
        find(&mut app, 'b', "a");
        assert!(app.compare.as_ref().unwrap().hit.is_some());
        press(&mut app, KeyCode::Char('s'));
        assert!(app.compare.as_ref().unwrap().hit.is_none());
    }

    #[test]
    fn search_scrolls_to_the_hit() {
        let lines: String = (0..60).map(|i| format!("line {i}\n")).collect();
        let (tmp, mut app) = setup(&[("a.txt", lines.as_bytes()), ("b.txt", lines.as_bytes())]);
        app.open_compare(side(&tmp, "a.txt"), side(&tmp, "b.txt"));
        finish(&mut app);
        for s in &mut app.compare.as_mut().unwrap().sides {
            s.page = 10;
            s.width = 40;
        }
        find(&mut app, 'f', "line 50");
        let view = app.compare.as_ref().unwrap();
        assert_eq!(hit(&app), Some((50, 0, 0, 7)));
        assert!(view.top <= 50 && 50 < view.top + 10, "top {}", view.top);
        // Backwards to an earlier row scrolls back up.
        find(&mut app, 'b', "line 3");
        let view = app.compare.as_ref().unwrap();
        assert_eq!(view.hit.unwrap().row, 39);
        assert!(view.top <= 39 && 39 < view.top + 10, "top {}", view.top);
    }

    #[test]
    fn search_pans_to_a_hit_off_to_the_right() {
        let long = format!("{}needle\n", "x".repeat(200));
        let (tmp, mut app) = setup(&[("a.txt", long.as_bytes()), ("b.txt", b"y\n")]);
        app.open_compare(side(&tmp, "a.txt"), side(&tmp, "b.txt"));
        finish(&mut app);
        for s in &mut app.compare.as_mut().unwrap().sides {
            s.page = 10;
            s.width = 40;
        }
        find(&mut app, 'f', "needle");
        let view = app.compare.as_ref().unwrap();
        assert!(view.left <= 200 && 207 <= view.left + 40, "{}", view.left);
    }

    #[test]
    fn a_search_out_of_time_stops_and_space_goes_on_from_there() {
        // Needles at the ends of 40 rows: a match only in row 30.
        let lines: String = (0..40)
            .map(|i| format!("{}\n", if i == 30 { "needle" } else { "hay" }))
            .collect();
        let (tmp, mut app) = setup(&[("a.txt", lines.as_bytes()), ("b.txt", lines.as_bytes())]);
        app.open_compare(side(&tmp, "a.txt"), side(&tmp, "b.txt"));
        finish(&mut app);
        let pattern = Pattern::new(&SearchSpec::new("needle")).unwrap();
        let view = app.compare.as_mut().unwrap();
        // A deadline that is over: one position is looked at, and no more.
        let late = Instant::now();
        assert_eq!(view.search(&pattern, true, true, late), Searched::TimedOut);
        assert_eq!(view.resume, Some((0, 1)));
        assert!(view.hit.is_none());
        // Each call goes a position on, with no match skipped.
        assert_eq!(view.search(&pattern, true, false, late), Searched::TimedOut);
        assert_eq!(view.resume, Some((1, 0)));
        // Given time, it goes on from there to the match.
        let ample = Instant::now() + std::time::Duration::from_secs(60);
        assert_eq!(view.search(&pattern, true, false, ample), Searched::Found);
        assert_eq!(view.hit.map(|h| (h.row, h.side)), Some((30, 0)));
        assert_eq!(view.resume, None);

        // Backwards the same way, from the end.
        assert_eq!(view.search(&pattern, false, true, late), Searched::TimedOut);
        assert_eq!(view.resume, Some((39, 0)));
        // F starts afresh.
        press(&mut app, KeyCode::Char('f'));
        press(&mut app, KeyCode::Enter);
        assert_eq!(hit(&app), Some((30, 0, 0, 6)));
    }

    #[test]
    fn tab_after_a_search_out_of_time_skips_no_side() {
        // The needle is only in row 1, on the right.
        let (tmp, mut app) = setup(&[
            ("a.txt", b"hay\nhay\nhay\n"),
            ("b.txt", b"hay\nneedle\nhay\n"),
        ]);
        app.open_compare(side(&tmp, "a.txt"), side(&tmp, "b.txt"));
        finish(&mut app);
        let spec = SearchSpec::new("needle");
        app.compare_search_until(spec.clone(), true, true, Instant::now());
        app.compare_search_until(spec, true, false, Instant::now());
        // Stopped before row 1's left side, the right one still to look at.
        assert_eq!(app.compare.as_ref().unwrap().resume, Some((1, 0)));
        // Under the new focus the right side comes first in a row: going on
        // from row 1's left side would pass its right one by.
        press(&mut app, KeyCode::Tab);
        press(&mut app, KeyCode::Char(' '));
        assert_eq!(hit(&app), Some((1, 1, 0, 6)));
    }

    #[test]
    fn the_note_of_a_search_out_of_time() {
        let (tmp, mut app) = setup(&[("a.txt", b"a\nb\n"), ("b.txt", b"a\nb\n")]);
        app.open_compare(side(&tmp, "a.txt"), side(&tmp, "b.txt"));
        finish(&mut app);
        app.compare_search_until(SearchSpec::new("zzz"), true, true, Instant::now());
        assert_eq!(
            app.compare.as_ref().unwrap().note.as_deref(),
            Some("Search stopped (took too long): Space continues")
        );
        // Space goes on, and has the time to see there is nothing.
        press(&mut app, KeyCode::Char(' '));
        assert_eq!(
            app.compare.as_ref().unwrap().note.as_deref(),
            Some("Not found")
        );
    }

    #[test]
    fn a_byte_comparison_has_nothing_to_search() {
        let (a, b) = binary_pair();
        let (tmp, mut app) = setup(&[("a.bin", &a), ("b.bin", &b)]);
        app.open_compare(side(&tmp, "a.bin"), side(&tmp, "b.bin"));
        finish(&mut app);
        press(&mut app, KeyCode::Char('f'));
        assert!(app.prompt.is_none());
        assert_eq!(
            app.compare.as_ref().unwrap().note.as_deref(),
            Some("Nothing to search in a byte comparison")
        );
    }

    /// The status of a finished line comparison of `a` and `b`.
    fn same_text(a: &[u8], b: &[u8]) -> (bool, bool) {
        let (tmp, mut app) = setup(&[("a.txt", a), ("b.txt", b)]);
        app.open_compare(side(&tmp, "a.txt"), side(&tmp, "b.txt"));
        match finish(&mut app) {
            CompareState::Lines(d) => (d.same_text(), d.identical()),
            _ => panic!("not a line diff"),
        }
    }

    #[test]
    fn identical_means_the_same_bytes() {
        // The text the screen shows is the same; the bytes are not.
        let pairs: [(&[u8], &[u8]); 5] = [
            (b"abc", b"abc\n"),
            (b"", b"\n"),
            (b"\xEF\xBB\xBFa\nb\n", b"a\nb\n"),
            (b"\xFF\xFEa\x00\n\x00", b"\xFF\xFEa\x00\n\x00\x00"),
            ("café\n".as_bytes(), b"caf\xE9\n"),
        ];
        for (a, b) in pairs {
            assert_eq!(same_text(a, b), (true, false), "{a:?} {b:?}");
        }
        assert_eq!(same_text(b"a\nb\n", b"a\nb\n"), (true, true));
        assert_eq!(same_text(b"", b""), (true, true));
    }

    #[test]
    fn a_side_read_up_to_the_limit_counts_as_cut() {
        // Read through a remote machine, the size the listing gave may be
        // stale: the bytes read reaching the limit is what tells.
        let raw = format!("{}\n", "x".repeat(99)).repeat(10).into_bytes();
        let load = crate::viewer::LoadOptions::view(raw.len() as u64);
        let v = Viewer::from_file(PathBuf::from("a.txt"), raw.len() as u64, raw.clone(), load);
        assert!(!v.was_cut());
        assert!(RawSide::of(&v).unwrap().cut);
        let load = crate::viewer::LoadOptions::view(raw.len() as u64 + 1);
        let v = Viewer::from_file(PathBuf::from("a.txt"), raw.len() as u64, raw, load);
        assert!(!RawSide::of(&v).unwrap().cut);
    }

    #[test]
    fn wrapped_rows_taller_than_the_screen_scroll_by_screen_line() {
        // Row 0 differs: 40 letters on the left, 25 on the right, 4 screen
        // lines at 10 cells. Row 1 is the same on both sides: 1 line.
        let (a, b) = (
            format!("{}\nz\n", "x".repeat(40)),
            format!("{}\nz\n", "y".repeat(25)),
        );
        let (tmp, mut app) = setup(&[("a.txt", a.as_bytes()), ("b.txt", b.as_bytes())]);
        app.open_compare(side(&tmp, "a.txt"), side(&tmp, "b.txt"));
        finish(&mut app);
        let view = app.compare.as_mut().unwrap();
        view.wrap = true;
        for s in &mut view.sides {
            s.width = 10;
            s.page = 2;
        }
        let at = |app: &App| {
            let v = app.compare.as_ref().unwrap();
            (v.top, v.sub_top)
        };
        let moves = [
            (KeyCode::Down, (0, 1)),
            (KeyCode::Down, (0, 2)),
            (KeyCode::Down, (0, 3)),
            (KeyCode::Down, (1, 0)),
            // The last row's last line: no further.
            (KeyCode::Down, (1, 0)),
            (KeyCode::Up, (0, 3)),
            (KeyCode::PageUp, (0, 1)),
            (KeyCode::PageDown, (0, 3)),
            (KeyCode::PageDown, (1, 0)),
            (KeyCode::PageUp, (0, 2)),
            (KeyCode::Home, (0, 0)),
        ];
        for (key, want) in moves {
            press(&mut app, key);
            assert_eq!(at(&app), want, "{key:?}");
        }
        // Unwrapped, a row is a line.
        press(&mut app, KeyCode::Char('w'));
        press(&mut app, KeyCode::Down);
        assert_eq!(at(&app), (1, 0));
    }

    #[test]
    fn letters_with_ctrl_or_alt_do_nothing() {
        let (tmp, mut app) = setup(&[("a.txt", b"a\n"), ("b.txt", b"b\n")]);
        app.open_compare(side(&tmp, "a.txt"), side(&tmp, "b.txt"));
        finish(&mut app);
        let path = app.compare.as_ref().unwrap().sides[0].path.clone();
        for m in [KeyModifiers::CONTROL, KeyModifiers::ALT] {
            app.handle_key(KeyEvent::new(KeyCode::Char('s'), m));
            app.handle_key(KeyEvent::new(KeyCode::Char('f'), m));
            app.handle_key(KeyEvent::new(KeyCode::Char('w'), m));
        }
        let view = app.compare.as_ref().unwrap();
        assert_eq!(view.sides[0].path, path);
        assert!(!view.wrap);
        assert!(app.prompt.is_none());
        // Shift is how a capital letter comes.
        app.handle_key(KeyEvent::new(KeyCode::Char('S'), KeyModifiers::SHIFT));
        assert_ne!(app.compare.as_ref().unwrap().sides[0].path, path);
    }

    #[test]
    fn altgr_signs_are_typed_but_ctrl_alt_letters_are_not() {
        let a: String = (0..30).map(|i| format!("{i}\n")).collect();
        let b = a.replace("20\n", "x\n");
        let (tmp, mut app) = setup(&[("a.txt", a.as_bytes()), ("b.txt", b.as_bytes())]);
        app.open_compare(side(&tmp, "a.txt"), side(&tmp, "b.txt"));
        finish(&mut app);
        let path = app.compare.as_ref().unwrap().sides[0].path.clone();
        let altgr = KeyModifiers::CONTROL | KeyModifiers::ALT;
        // A Windows console reports `}` typed with AltGr as Ctrl+Alt+}.
        app.handle_key(KeyEvent::new(KeyCode::Char('}'), altgr));
        assert_eq!(app.compare.as_ref().unwrap().top, 20);
        app.handle_key(KeyEvent::new(KeyCode::Char('s'), altgr));
        assert_eq!(app.compare.as_ref().unwrap().sides[0].path, path);
    }

    #[test]
    fn a_wrapped_search_lands_on_the_screen_line_of_wide_letters() {
        // Row 0 differs. 20 wide letters before the match: at 10 cells,
        // 5 to a screen line, so the match starts the 5th (index 4), not
        // the 3rd that counting characters would say.
        let a = format!("{}needle\n", "日".repeat(20));
        let (tmp, mut app) = setup(&[("a.txt", a.as_bytes()), ("b.txt", b"other\n")]);
        app.open_compare(side(&tmp, "a.txt"), side(&tmp, "b.txt"));
        finish(&mut app);
        let view = app.compare.as_mut().unwrap();
        view.wrap = true;
        for s in &mut view.sides {
            s.width = 10;
            s.page = 3;
        }
        find(&mut app, 'f', "needle");
        let view = app.compare.as_ref().unwrap();
        assert_eq!((view.top, view.sub_top), (0, 4));
    }

    #[test]
    fn a_wrapped_row_is_counted_again_when_its_width_or_text_changes() {
        let a = format!("{}\n", "x".repeat(40));
        let (tmp, mut app) = setup(&[("a.txt", a.as_bytes()), ("b.txt", b"y\n")]);
        app.open_compare(side(&tmp, "a.txt"), side(&tmp, "b.txt"));
        finish(&mut app);
        let view = app.compare.as_mut().unwrap();
        view.wrap = true;
        for s in &mut view.sides {
            s.width = 10;
        }
        assert_eq!(view.wrapped_lines(0, 0, usize::MAX), 4);
        assert_eq!(view.wrapped_lines(0, 1, 2), 2);
        for s in &mut view.sides {
            s.width = 20;
        }
        assert_eq!(view.wrapped_lines(0, 0, usize::MAX), 2);
        // Swapped: the same row, now the other texts on each side.
        press(&mut app, KeyCode::Char('s'));
        finish(&mut app);
        let view = app.compare.as_ref().unwrap();
        assert_eq!(view.wrapped_lines(0, 0, usize::MAX), 2);
        assert!(view.tall.get().is_some());
    }

    #[test]
    fn stepping_down_a_huge_wrapped_line_counts_it_once() {
        // 4 MiB on one line, 400,000 screen lines at 10 cells. Deep in it,
        // each step counted the line up to there before: seconds in all.
        let a = format!("{}\n", "x".repeat(4 << 20));
        let (tmp, mut app) = setup(&[("a.txt", a.as_bytes()), ("b.txt", b"y\n")]);
        app.open_compare(side(&tmp, "a.txt"), side(&tmp, "b.txt"));
        finish(&mut app);
        let view = app.compare.as_mut().unwrap();
        view.wrap = true;
        for s in &mut view.sides {
            s.width = 10;
            s.page = 2;
        }
        view.sub_top = 399_000;
        let started = Instant::now();
        for _ in 0..500 {
            press(&mut app, KeyCode::Down);
        }
        let view = app.compare.as_ref().unwrap();
        assert_eq!((view.top, view.sub_top), (0, 399_500));
        assert!(started.elapsed() < std::time::Duration::from_secs(5));
    }

    #[test]
    fn a_result_with_fewer_rows_brings_the_top_back() {
        let (tmp, mut app) = setup(&[("a.txt", b"a\nb\nc\nd\n"), ("b.txt", b"a\n")]);
        app.open_compare(side(&tmp, "a.txt"), side(&tmp, "b.txt"));
        finish(&mut app);
        let view = app.compare.as_mut().unwrap();
        view.start();
        // Scrolled past what the next result has.
        view.top = 50;
        view.sub_top = 7;
        finish(&mut app);
        let view = app.compare.as_ref().unwrap();
        assert_eq!((view.top, view.sub_top), (3, 0));
    }

    #[test]
    fn help_in_the_comparison_is_its_page() {
        let (tmp, mut app) = setup(&[("a.txt", b"a\n"), ("b.txt", b"b\n")]);
        app.ask_compare_with(side(&tmp, "a.txt"), "");
        assert_eq!(app.help_topic(), "jfc");
        app.prompt = None;
        app.open_compare(side(&tmp, "a.txt"), side(&tmp, "b.txt"));
        finish(&mut app);
        assert_eq!(app.help_topic(), "jfc");
        // Its search prompt too.
        press(&mut app, KeyCode::Char('f'));
        assert!(app.prompt.is_some());
        assert_eq!(app.help_topic(), "jfc");
    }
}
