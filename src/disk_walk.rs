//! The walk of a whole disk for seeK: every folder from the top of the
//! file system, read in a thread and sent folder by folder, without being
//! logged in the tree. It does not go into another file system mounted
//! inside (as `find -xdev`), nor into hidden folders when hidden files are
//! not shown, and it follows no symbolic link.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};

use crate::model::query::Stat;
use crate::model::tree::FileEntry;

/// One folder read: its files, and how far below the top it is.
pub struct Folder {
    pub dir: PathBuf,
    pub depth: usize,
    /// The folder, or one above it below the top, is hidden (only when the
    /// walk takes hidden folders in).
    pub hidden: bool,
    pub files: Vec<FileEntry>,
    /// What [`crate::catalog`] keeps of each file, in the order of `files`;
    /// empty from a walk, which asks the disk when a condition needs it.
    pub stats: Vec<Stat>,
}

/// Folders read ahead of what the screen has taken: the thread waits when
/// this many are waiting, so a slow reading of the files holds it back.
const AHEAD: usize = 256;

/// A walk going on; dropping it stops the thread.
pub struct DiskWalk {
    rx: Receiver<Folder>,
    stop: Arc<AtomicBool>,
    /// Folders read, and those that could not be.
    read: Arc<AtomicUsize>,
    unreadable: Arc<AtomicUsize>,
    /// The thread has ended and every folder was taken.
    done: bool,
}

impl DiskWalk {
    /// Starts reading from `top`.
    pub fn start(top: PathBuf, show_hidden: bool) -> DiskWalk {
        let (tx, rx) = sync_channel(AHEAD);
        let stop = Arc::new(AtomicBool::new(false));
        let read = Arc::new(AtomicUsize::new(0));
        let unreadable = Arc::new(AtomicUsize::new(0));
        let counters = (stop.clone(), read.clone(), unreadable.clone());
        std::thread::spawn(move || walk(&top, show_hidden, &tx, &counters));
        DiskWalk {
            rx,
            stop,
            read,
            unreadable,
            done: false,
        }
    }

    /// Up to `max` folders read since the last call, without waiting.
    pub fn take(&mut self, max: usize) -> Vec<Folder> {
        let mut out = Vec::new();
        while out.len() < max {
            match self.rx.try_recv() {
                Ok(folder) => out.push(folder),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.done = true;
                    break;
                }
            }
        }
        out
    }

    /// The next folder, waiting for it; `None` once every folder was read.
    pub fn next(&mut self) -> Option<Folder> {
        let folder = self.rx.recv().ok();
        self.done = folder.is_none();
        folder
    }

    /// Stops the thread; the counts stay.
    pub fn halt(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    /// Every folder was read and taken.
    pub fn is_done(&self) -> bool {
        self.done
    }

    pub fn folders(&self) -> usize {
        self.read.load(Ordering::Relaxed)
    }

    pub fn unreadable(&self) -> usize {
        self.unreadable.load(Ordering::Relaxed)
    }
}

impl Drop for DiskWalk {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// The device of `path`, not following a link.
fn device(path: &Path) -> Option<u64> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    Some(crate::platform::device(path, &meta))
}

fn walk(
    top: &Path,
    show_hidden: bool,
    tx: &SyncSender<Folder>,
    (stop, read, unreadable): &(Arc<AtomicBool>, Arc<AtomicUsize>, Arc<AtomicUsize>),
) {
    let disk = device(top);
    let mut stack = vec![(top.to_path_buf(), 0, false)];
    while let Some((dir, depth, above_hidden)) = stack.pop() {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        let Ok((dirs, files)) = crate::model::tree::read_dir_entries(&dir) else {
            unreadable.fetch_add(1, Ordering::Relaxed);
            continue;
        };
        read.fetch_add(1, Ordering::Relaxed);
        // Pushed in reverse, so that the folders come out in order.
        for (name, hidden) in dirs.into_iter().rev() {
            if hidden && !show_hidden {
                continue;
            }
            let path = dir.join(name);
            if disk.is_some() && device(&path) != disk {
                continue;
            }
            stack.push((path, depth + 1, above_hidden || hidden));
        }
        let folder = Folder {
            dir,
            depth,
            hidden: above_hidden,
            files,
            stats: Vec::new(),
        };
        if tx.send(folder).is_err() {
            return;
        }
    }
}

/// The top of the file system `path` is on: `C:\` on Windows, its mount
/// point elsewhere (`/`, `/home`).
pub fn top_of(path: &Path) -> PathBuf {
    #[cfg(test)]
    if let Some(top) = TEST_TOP.with_borrow(Clone::clone) {
        return top;
    }
    crate::info::mount_of(path)
        .map(|m| m.point)
        .unwrap_or_else(|| {
            path.ancestors()
                .last()
                .map_or_else(|| path.to_path_buf(), Path::to_path_buf)
        })
}

#[cfg(test)]
thread_local! {
    /// The top the tests walk from, instead of a whole disk.
    pub static TEST_TOP: std::cell::RefCell<Option<PathBuf>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_walk_reads_every_folder_and_leaves_out_the_hidden_ones() {
        let tmp = crate::testing::tempdir();
        let p = tmp.path();
        std::fs::create_dir_all(p.join("a/b")).unwrap();
        std::fs::create_dir_all(p.join(".hidden")).unwrap();
        std::fs::write(p.join("a/b/x.txt"), "x").unwrap();
        std::fs::write(p.join(".hidden/y.txt"), "y").unwrap();
        let names = |show_hidden| {
            let mut walk = DiskWalk::start(p.to_path_buf(), show_hidden);
            let mut files = Vec::new();
            while !walk.is_done() {
                for f in walk.take(10) {
                    files.extend(f.files.iter().map(|e| {
                        let rel = f.dir.strip_prefix(p).unwrap().join(&e.name);
                        (rel, f.depth)
                    }));
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            files.sort();
            files
        };
        let x = (PathBuf::from("a/b/x.txt"), 2);
        let hidden = if cfg!(windows) {
            // A dot does not hide a folder on Windows.
            vec![(PathBuf::from(".hidden/y.txt"), 1), x.clone()]
        } else {
            vec![x.clone()]
        };
        assert_eq!(names(false), hidden);
        assert_eq!(names(true), [(PathBuf::from(".hidden/y.txt"), 1), x]);
    }
}
