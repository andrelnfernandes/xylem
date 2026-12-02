//! The two-file comparison (`J`, docs/plans/jfc.md): its state, its keys,
//! and the diff computed in a thread.

use super::*;
use crate::compare::{self as diff, Bytes, Diff, SideText};
use crate::viewer::lines::Lines;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::mpsc::{self, Receiver, Sender};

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
    job: Option<CompareJob>,
    /// Where each side's raw bytes are read for a byte comparison, as its
    /// window was when the comparison opened.
    sources: [ByteSource; 2],
}

// The screen (Task 6) reads this; nothing else does yet.
#[allow(dead_code)]
pub enum CompareState {
    Working,
    Lines(Diff),
    Bytes(Bytes),
    /// Esc stopped the work, or it failed (the note says which).
    Stopped,
}

/// What a comparison thread sends back: its generation, and what it found.
type Found = (u64, std::io::Result<CompareState>);

/// The comparison being worked out in a thread.
struct CompareJob {
    /// Only a result of this generation is taken: a swap or a new codepage
    /// starts a new one, and what an older thread finds is dropped.
    generation: u64,
    tx: Sender<Found>,
    rx: Receiver<Found>,
    /// Stops a byte comparison between two blocks. The line diff cannot be
    /// stopped; its deadline ends it.
    stop: Arc<AtomicBool>,
}

/// Generations are unique in the whole program.
static GENERATION: AtomicU64 = AtomicU64::new(0);

/// Where a side's raw bytes come from: its window's disk, machine or archive.
#[derive(Clone)]
enum ByteSource {
    Disk,
    Remote(Arc<crate::remote::Remote>),
    Archive(PathBuf),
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
        })
    }
}

/// The work a thread is given: owned copies, nothing shared with the screen.
enum Work {
    Lines([(Vec<String>, bool); 2]),
    Bytes([(ByteSource, PathBuf); 2]),
}

impl Work {
    fn run(self, stop: &AtomicBool) -> std::io::Result<CompareState> {
        match self {
            Work::Lines([(left, left_cut), (right, right_cut)]) => {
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
                Ok(CompareState::Lines(d))
            }
            Work::Bytes([(lf, lp), (rf, rp)]) => {
                let (mut a, mut b) = (lf.open(&lp)?, rf.open(&rp)?);
                diff::compare_bytes(&mut a, &mut b, stop).map(CompareState::Bytes)
            }
        }
    }
}

/// A side's lines, copied for the thread: one more than the diff compares,
/// so it can tell the side was longer.
fn copy_lines(lines: &Lines) -> Vec<String> {
    let n = lines.len().min(diff::MAX_LINES + 1);
    (0..n)
        .filter_map(|i| lines.get(i))
        .map(str::to_owned)
        .collect()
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

    /// Starts the comparison again, as the sides are now: a thread with a
    /// new generation. A thread still working is told to stop, and whatever
    /// it sends is dropped.
    fn start(&mut self) {
        let work = match (self.sides[0].text_lines(), self.sides[1].text_lines()) {
            (Some(l), Some(r)) => Work::Lines([
                (copy_lines(l), self.sides[0].was_cut()),
                (copy_lines(r), self.sides[1].was_cut()),
            ]),
            _ => Work::Bytes([
                (self.sources[0].clone(), self.sides[0].path.clone()),
                (self.sources[1].clone(), self.sides[1].path.clone()),
            ]),
        };
        let (tx, rx) = match self.job.take() {
            Some(old) => {
                old.stop.store(true, Ordering::Relaxed);
                (old.tx, old.rx)
            }
            None => mpsc::channel(),
        };
        let generation = GENERATION.fetch_add(1, Ordering::Relaxed) + 1;
        let stop = Arc::new(AtomicBool::new(false));
        let (thread_tx, thread_stop) = (tx.clone(), stop.clone());
        std::thread::spawn(move || {
            let found = work.run(&thread_stop);
            let _ = thread_tx.send((generation, found));
        });
        self.job = Some(CompareJob {
            generation,
            tx,
            rx,
            stop,
        });
        self.result = CompareState::Working;
        self.note = None;
    }
}

impl App {
    /// J: compares two files, each `(window, path, size)` read as V reads
    /// it from that window. The diff is worked out in a thread.
    // Nothing outside the tests calls this yet; J (Task 7) will.
    #[allow(dead_code)]
    pub fn open_compare(&mut self, left: (usize, PathBuf, u64), right: (usize, PathBuf, u64)) {
        let read = |side: &(usize, PathBuf, u64)| {
            let (pane, path, size) = side;
            let viewer = self.load_side(*pane, path.clone(), *size)?;
            // `load_side` has checked that the window exists.
            let source = self
                .panes
                .get(*pane)
                .map_or(ByteSource::Disk, ByteSource::of);
            Ok::<_, std::io::Error>((viewer, source))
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
            job: None,
            sources: [l.1, r.1],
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
        match result {
            Ok(state) => view.result = state,
            Err(e) => {
                view.result = CompareState::Stopped;
                view.note = Some(format!("Cannot compare: {e}"));
            }
        }
        true
    }

    /// A comparison being worked out: the screen is redrawn often.
    pub fn comparing(&self) -> bool {
        self.compare.as_ref().is_some_and(|v| v.job.is_some())
    }

    pub fn compare_key(&mut self, key: KeyEvent) {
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
                if let Some(job) = view.job.take() {
                    job.stop.store(true, Ordering::Relaxed);
                    view.result = CompareState::Stopped;
                    view.note = Some("Comparison stopped".into());
                } else {
                    self.compare = None;
                }
                return;
            }
            KeyCode::Char('}') => hunks.iter().copied().find(|&h| h > view.top),
            KeyCode::Char('{') => hunks.iter().copied().rev().find(|&h| h < view.top),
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
                None
            }
            KeyCode::Char('s' | 'S') => {
                view.sides.swap(0, 1);
                view.sources.swap(0, 1);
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

    #[test]
    fn esc_stops_a_byte_comparison() {
        let (a, b) = binary_pair();
        let (tmp, mut app) = setup(&[("a.bin", &a), ("b.bin", &b)]);
        app.open_compare(side(&tmp, "a.bin"), side(&tmp, "b.bin"));
        press(&mut app, KeyCode::Esc);
        assert!(matches!(
            app.compare.as_ref().unwrap().result,
            CompareState::Stopped
        ));
        press(&mut app, KeyCode::Esc);
        assert!(app.compare.is_none());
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
}
