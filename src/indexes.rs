//! The indexes screen (Alt+N in seeK, docs/plans/seek-indexes.md): the
//! indexes of words and the catalogs of disks there are, one line each,
//! with the keys that make, update and delete them.
//!
//! It reads only Xylem's own cache. What each key will act on is written in
//! the footer before the key is pressed.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// What a line is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum What {
    /// The index of the words of a branch.
    Words,
    /// The catalog of a disk.
    Disk,
}

/// One line of the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub what: What,
    /// The branch, or the top of the disk.
    pub path: PathBuf,
    /// Its size in the cache (words), or its count of files (disk).
    pub detail: Detail,
    pub made: Option<SystemTime>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Detail {
    Bytes(u64),
    Files(u64),
    /// It cannot be read: why.
    Damaged(String),
}

/// The screen, over the seeK box it came from.
pub struct Indexes {
    pub entries: Vec<Entry>,
    pub selected: usize,
    /// The folder seeK started at: W indexes its words, F catalogs its disk.
    pub origin: PathBuf,
    /// The box, as it was: Esc gives it back.
    pub seek: Option<Box<crate::seek::Seek>>,
}

impl Indexes {
    pub fn new(origin: PathBuf, seek: Option<Box<crate::seek::Seek>>) -> Self {
        let mut indexes = Indexes {
            entries: Vec::new(),
            selected: 0,
            origin,
            seek,
        };
        indexes.reload();
        indexes
    }

    /// Reads the cache again, keeping the line selected when it is still
    /// there.
    pub fn reload(&mut self) {
        let was = self.selected().map(|e| (e.what, e.path.clone()));
        self.entries = entries();
        self.selected = was
            .and_then(|(what, path)| self.position(what, &path))
            .unwrap_or(0)
            .min(self.entries.len().saturating_sub(1));
    }

    pub fn selected(&self) -> Option<&Entry> {
        self.entries.get(self.selected)
    }

    pub fn position(&self, what: What, path: &Path) -> Option<usize> {
        self.entries
            .iter()
            .position(|e| e.what == what && e.path == path)
    }

    /// Puts the cursor on the line of `path`, when there is one.
    pub fn select(&mut self, what: What, path: &Path) {
        if let Some(i) = self.position(what, path) {
            self.selected = i;
        }
    }

    pub fn move_cursor(&mut self, by: isize) {
        let last = self.entries.len().saturating_sub(1);
        self.selected = self.selected.saturating_add_signed(by).min(last);
    }
}

/// The indexes of words, then the catalogs, each in the order of its path.
pub fn entries() -> Vec<Entry> {
    let words = crate::index::kept().into_iter().map(|k| Entry {
        what: What::Words,
        path: k.root,
        detail: Detail::Bytes(k.bytes),
        made: k.modified,
    });
    let disks = crate::catalog::kept().into_iter().map(|(top, about)| {
        let (detail, made) = match about {
            Ok(a) => (Detail::Files(a.files), Some(a.made)),
            Err(e) => (Detail::Damaged(e), None),
        };
        Entry {
            what: What::Disk,
            path: top,
            detail,
            made,
        }
    });
    words.chain(disks).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cursor_stays_on_the_lines() {
        let entry = |p: &str| Entry {
            what: What::Words,
            path: PathBuf::from(p),
            detail: Detail::Bytes(1),
            made: None,
        };
        let mut ix = Indexes {
            entries: vec![entry("/a"), entry("/b")],
            selected: 0,
            origin: PathBuf::from("/a"),
            seek: None,
        };
        ix.move_cursor(-3);
        assert_eq!(ix.selected, 0);
        ix.move_cursor(5);
        assert_eq!(ix.selected, 1);
        assert_eq!(ix.position(What::Words, Path::new("/b")), Some(1));
        assert_eq!(ix.position(What::Disk, Path::new("/b")), None);
    }
}
