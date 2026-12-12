//! The pages of a comic in a solid 7z (docs/plans/viewer-comics.md, stage
//! 3). In a solid block the entries share one stream: one in the middle is
//! only read by decompressing all those before it. Asking for each page so
//! would read the comic again from its start at every page.
//!
//! So one thread goes through the archive once, forward, block after block,
//! and keeps the pages it passes as they are in the archive (the bytes of the
//! JPEG or the PNG, not the pixels), up to [`KEPT`] bytes. A page asked for
//! is taken from what it kept, or waited for if the thread has not got to it
//! yet. Over [`KEPT`], the pages farthest from the one asked go first; if all
//! those kept are nearer it, the thread waits for the reader to go on. A page
//! behind the thread and no longer kept starts it again at the block of that
//! page.
//!
//! The archive is hostile: each page is read up to [`super::MAX_PAGE`] + 1
//! bytes, what is not a page is read through and let go, and a stop is
//! looked at between each 64 KiB.

use std::collections::{BTreeMap, HashMap};
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

use sevenz_rust2::{Archive, BlockDecoder, Password};

use super::MAX_PAGE;

/// The most bytes of pages kept, as they are in the archive.
pub const KEPT: u64 = if cfg!(test) { 3 * 1024 } else { 256 << 20 };

/// What the reader of pages and the thread that goes through the archive
/// share.
#[derive(Default)]
struct State {
    /// Pages passed, by their number among the entries of the archive.
    kept: BTreeMap<usize, Arc<Vec<u8>>>,
    bytes: u64,
    /// Pages passed that are over [`MAX_PAGE`]: never kept, so never waited
    /// for again.
    refused: std::collections::BTreeSet<usize>,
    /// The entry asked for last.
    wanted: usize,
    /// The entries before this one were passed.
    position: usize,
    /// The block to start (again) from, asked by the reader.
    start: Option<usize>,
    /// Gone through to the end, or stopped by `error`.
    done: bool,
    /// How many times it started from a block, for the tests.
    #[cfg(test)]
    starts: usize,
    error: Option<String>,
    stop: bool,
}

struct Shared {
    state: Mutex<State>,
    changed: Condvar,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// The entries of the archive that may be pages: their number, and the
/// block that holds them.
struct Index {
    by_path: HashMap<PathBuf, (usize, Option<usize>)>,
    by_name: HashMap<String, (usize, PathBuf)>,
    first_of_block: Vec<usize>,
}

/// A solid 7z, gone through by a thread of its own; it stops when this is
/// dropped.
pub struct Solid {
    shared: Arc<Shared>,
    index: Arc<Index>,
}

/// What the thread that goes through the archive is given.
struct Through {
    shared: Arc<Shared>,
    index: Arc<Index>,
    /// Where the size of each page passed goes.
    sizes: super::Sizes,
}

impl Drop for Solid {
    fn drop(&mut self) {
        self.shared.lock().stop = true;
        self.shared.changed.notify_all();
    }
}

impl Solid {
    /// Opens the 7z at `path`; `is_page` says which entries are kept, and
    /// the size of each one passed goes to `sizes`.
    pub fn open(
        path: &Path,
        is_page: fn(&Path) -> bool,
        sizes: super::Sizes,
    ) -> Result<Self, String> {
        let mut file = File::open(path).map_err(|e| e.to_string())?;
        let password = Password::empty();
        let archive = Archive::read(&mut file, &password).map_err(|e| e.to_string())?;
        let mut by_path = HashMap::new();
        let mut by_name = HashMap::new();
        for (i, entry) in archive.files.iter().enumerate() {
            let Some(path) = crate::archive::sevenz_path(entry.name()) else {
                continue;
            };
            if !is_page(&path) || entry.is_directory() {
                continue;
            }
            let block = archive
                .stream_map
                .file_block_index
                .get(i)
                .copied()
                .flatten();
            by_name.insert(entry.name().to_string(), (i, path.clone()));
            by_path.insert(path, (i, block));
        }
        let index = Arc::new(Index {
            by_path,
            by_name,
            first_of_block: archive.stream_map.block_first_file_index.clone(),
        });
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                done: true,
                ..State::default()
            }),
            changed: Condvar::new(),
        });
        let through = Through {
            shared: shared.clone(),
            index: index.clone(),
            sizes,
        };
        std::thread::spawn(move || go_through(file, archive, password, &through));
        Ok(Solid { shared, index })
    }

    /// The bytes of the page at `path`; `None` when `stop` was set first.
    pub fn read(&self, path: &Path, stop: &AtomicBool) -> Option<Result<Vec<u8>, String>> {
        let Some(&(at, block)) = self.index.by_path.get(path) else {
            return Some(Err("No such page in the comic".into()));
        };
        let Some(block) = block else {
            return Some(Ok(Vec::new()));
        };
        let mut state = self.shared.lock();
        state.wanted = at;
        self.shared.changed.notify_all();
        loop {
            if let Some(bytes) = state.kept.get(&at) {
                return Some(Ok(bytes.to_vec()));
            }
            if state.refused.contains(&at) {
                return Some(Err(super::over_the_limit()));
            }
            if stop.load(Ordering::Relaxed) {
                return None;
            }
            if let Some(why) = &state.error {
                return Some(Err(why.clone()));
            }
            // Behind the thread, or past its end: from the page's block.
            let coming = !state.done && state.start.is_none() && state.position <= at;
            if !coming && state.start.is_none() {
                state.start = Some(block);
                state.position = self.index.first_of_block.get(block).copied().unwrap_or(0);
                state.done = false;
                self.shared.changed.notify_all();
            }
            state = self
                .shared
                .changed
                .wait_timeout(state, Duration::from_millis(50))
                .map_or_else(|e| e.into_inner().0, |(s, _)| s);
        }
    }

    /// How many bytes of pages are kept.
    #[cfg(test)]
    pub fn kept(&self) -> u64 {
        self.shared.lock().bytes
    }
}

/// Why the thread left a block before its end.
enum Left {
    Stop,
    Again,
    /// The archive could not be read on: why.
    Broken(String),
}

/// The thread: waits to be started, then goes through the blocks from the
/// one asked, keeping the pages, until it is stopped or asked to start again.
fn go_through(mut file: File, archive: Archive, password: Password, through: &Through) {
    let shared = &*through.shared;
    loop {
        let first = {
            let mut state = shared.lock();
            loop {
                if state.stop {
                    return;
                }
                if let Some(block) = state.start.take() {
                    #[cfg(test)]
                    {
                        state.starts += 1;
                    }
                    break block;
                }
                state = shared
                    .changed
                    .wait(state)
                    .unwrap_or_else(|e| e.into_inner());
            }
        };
        let mut left = None;
        for block in first..archive.blocks.len() {
            let decoder = BlockDecoder::new(1, block, &archive, &password, &mut file);
            let mut each = |entry: &sevenz_rust2::ArchiveEntry, data: &mut dyn Read| match pass(
                entry, data, through,
            ) {
                Ok(()) => Ok(true),
                Err(why) => {
                    left = Some(why);
                    Ok(false)
                }
            };
            let went = crate::panic_guard::catch(|| {
                decoder
                    .for_each_entries(&mut each)
                    .map_err(|e| e.to_string())
            })
            .unwrap_or_else(|| Err("the comic is damaged".into()));
            match (went, &left) {
                (_, Some(_)) => break,
                (Ok(_), None) => {}
                (Err(why), None) => {
                    left = Some(Left::Broken(why));
                    break;
                }
            }
        }
        let mut state = shared.lock();
        match left {
            Some(Left::Stop) => return,
            // Asked to start again: `start` is set.
            Some(Left::Again) => {}
            Some(Left::Broken(why)) => {
                state.error = Some(format!("Cannot read it: {}", super::clean(&why)));
                state.done = true;
            }
            // To the end, unless a page behind asked to start again while the
            // last entries were passed: the reader has set `position` and
            // `done` for that start, and writing the end over them would make
            // it ask for another start.
            None if state.start.is_none() => {
                state.done = true;
                state.position = usize::MAX;
            }
            None => {}
        }
        shared.changed.notify_all();
    }
}

/// One entry passed: kept if it is a page, else read through.
fn pass(
    entry: &sevenz_rust2::ArchiveEntry,
    data: &mut dyn Read,
    through: &Through,
) -> Result<(), Left> {
    let shared = &*through.shared;
    let named = through.index.by_name.get(entry.name());
    let page = named.map(|(at, _)| *at);
    let mut keep = page.filter(|_| entry.size() <= MAX_PAGE);
    let mut bytes = Vec::new();
    let mut buf = vec![0; 64 * 1024];
    loop {
        {
            let state = shared.lock();
            if state.stop {
                return Err(Left::Stop);
            }
            if state.start.is_some() {
                return Err(Left::Again);
            }
        }
        let n = data
            .read(&mut buf)
            .map_err(|e| Left::Broken(e.to_string()))?;
        if n == 0 {
            break;
        }
        if keep.is_some() {
            bytes.extend_from_slice(&buf[..n]);
            if bytes.len() as u64 > MAX_PAGE {
                bytes = Vec::new();
                keep = None;
            }
        }
    }
    if let (Some((_, path)), Some(_)) = (named, keep)
        && let Some(size) = super::image::size_of(&bytes)
    {
        through.sizes.header_says(path, size);
    }
    let mut state = shared.lock();
    if let (Some(at), None) = (page, keep) {
        state.refused.insert(at);
    }
    // An empty page is kept too: it is not an image, and says so.
    if let Some(at) = keep {
        let len = bytes.len() as u64;
        loop {
            // Room is made from the pages farthest from the one asked, either
            // way, while they are farther from it than this one.
            while state.bytes + len > KEPT {
                let wanted = state.wanted;
                let far = state
                    .kept
                    .keys()
                    .copied()
                    .max_by_key(|k| k.abs_diff(wanted));
                let Some(old) = far.filter(|k| k.abs_diff(wanted) > at.abs_diff(wanted)) else {
                    break;
                };
                if let Some(gone) = state.kept.remove(&old) {
                    state.bytes -= gone.len() as u64;
                }
            }
            if state.bytes + len <= KEPT || state.kept.is_empty() {
                state.bytes += len;
                state.kept.insert(at, Arc::new(bytes));
                break;
            }
            // A page behind the one asked: not needed now.
            if at < state.wanted {
                break;
            }
            // All kept are ahead of the reader: wait for it to go on.
            shared.changed.notify_all();
            state = shared
                .changed
                .wait_timeout(state, Duration::from_millis(50))
                .map_or_else(|e| e.into_inner().0, |(s, _)| s);
            if state.stop {
                return Err(Left::Stop);
            }
            if state.start.is_some() {
                return Err(Left::Again);
            }
        }
    }
    if let Some(at) = page {
        state.position = state.position.max(at + 1);
    }
    shared.changed.notify_all();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How many times the thread started from a block.
    fn starts(solid: &Solid) -> usize {
        solid.shared.lock().starts
    }

    #[test]
    fn going_forward_reads_each_page_once_and_going_far_back_starts_again() {
        let dir = tempfile::tempdir().unwrap();
        // Ten pages of 1000 bytes each: three fit in what is kept in tests.
        let data: Vec<(String, Vec<u8>)> = (0..10u8)
            .map(|i| (format!("{i:02}.jpg"), vec![i; 1000]))
            .collect();
        let files: Vec<(&str, &[u8])> = data
            .iter()
            .map(|(n, d)| (n.as_str(), d.as_slice()))
            .collect();
        let path = dir.path().join("c.cb7");
        crate::viewer::comic::tests::sevenz_of(&path, &files, true);
        let solid = Solid::open(&path, super::super::is_page_path, Default::default()).unwrap();
        let stop = AtomicBool::new(false);
        let read = |i: u8| {
            solid
                .read(Path::new(&format!("{i:02}.jpg")), &stop)
                .unwrap()
                .unwrap()
        };
        for i in 0..10 {
            assert_eq!(read(i), vec![i; 1000]);
            assert!(solid.kept() <= KEPT);
        }
        assert_eq!(starts(&solid), 1, "one pass, forward");
        // A page just behind is still kept.
        assert_eq!(read(8), vec![8; 1000]);
        assert_eq!(starts(&solid), 1);
        // The first is long gone: from the start again.
        assert_eq!(read(0), vec![0; 1000]);
        assert_eq!(starts(&solid), 2);
        // A page that is not there, and a stop.
        assert!(solid.read(Path::new("nope.jpg"), &stop).unwrap().is_err());
        stop.store(true, Ordering::Relaxed);
        assert!(solid.read(Path::new("05.jpg"), &stop).is_none());
    }

    #[test]
    fn a_damaged_solid_comic_says_so_and_never_hangs() {
        let dir = tempfile::tempdir().unwrap();
        let data: Vec<(String, Vec<u8>)> = (0..4u8)
            .map(|i| {
                (
                    format!("{i:02}.jpg"),
                    (0..900u32).map(|j| (j * 7 + u32::from(i)) as u8).collect(),
                )
            })
            .collect();
        let files: Vec<(&str, &[u8])> = data
            .iter()
            .map(|(n, d)| (n.as_str(), d.as_slice()))
            .collect();
        let path = dir.path().join("c.cb7");
        crate::viewer::comic::tests::sevenz_of(&path, &files, true);
        // The packed stream, right after the 32 bytes of the signature
        // header, garbled.
        let mut bytes = std::fs::read(&path).unwrap();
        for b in &mut bytes[40..200] {
            *b ^= 0x5A;
        }
        std::fs::write(&path, bytes).unwrap();
        let solid = Solid::open(&path, super::super::is_page_path, Default::default()).unwrap();
        let stop = AtomicBool::new(false);
        let started = std::time::Instant::now();
        for i in 0..4u8 {
            let got = solid
                .read(Path::new(&format!("{i:02}.jpg")), &stop)
                .unwrap();
            if let Ok(bytes) = got {
                assert_ne!(
                    bytes,
                    data[usize::from(i)].1,
                    "a garbled page read as whole"
                );
            }
        }
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn a_page_over_the_limit_or_empty_is_said_at_once() {
        let dir = tempfile::tempdir().unwrap();
        let big = vec![7u8; MAX_PAGE as usize + 10];
        let files: [(&str, &[u8]); 3] = [("00.jpg", &big), ("01.jpg", b""), ("02.jpg", b"x")];
        let path = dir.path().join("c.cb7");
        crate::viewer::comic::tests::sevenz_of(&path, &files, true);
        let solid = Solid::open(&path, super::super::is_page_path, Default::default()).unwrap();
        let stop = AtomicBool::new(false);
        let why = solid.read(Path::new("00.jpg"), &stop).unwrap().unwrap_err();
        assert!(why.contains("limit"), "{why}");
        assert!(
            solid
                .read(Path::new("01.jpg"), &stop)
                .unwrap()
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            solid.read(Path::new("02.jpg"), &stop).unwrap().unwrap(),
            b"x"
        );
        // Asked again, the big one is not waited for.
        assert!(solid.read(Path::new("00.jpg"), &stop).unwrap().is_err());
    }
}
