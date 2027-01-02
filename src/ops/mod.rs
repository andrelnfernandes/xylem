//! File operations: copy, move and delete.
//!
//! An [`Operation`] runs in small steps (`step`), so the UI can show progress,
//! ask about conflicts and allow cancelling. Files are copied in blocks to a
//! temporary file, which replaces the destination only at the end:
//! a cancellation or error never leaves a half-written destination.

use std::collections::HashSet;
use std::fs::{self, File};
use std::io::{self, ErrorKind, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use crate::archive;
use crate::platform;
use crate::remote::{Remote, RemoteWriter};

pub mod pace;

const CHUNK: usize = 1024 * 1024;
/// The most of the time between two steps that counts as work: longer than
/// this, the program was stopped or the terminal held it.
const GAP: Duration = Duration::from_secs(1);
/// How long a step waits for the next block of an archive entry.
const WAIT: Duration = Duration::from_millis(10);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpKind {
    Copy,
    Move,
    Delete,
    /// Deletes a branch: files and then directories, deepest first.
    Prune,
    Rename,
}

impl OpKind {
    pub fn verb(self) -> &'static str {
        match self {
            OpKind::Copy => "Copying",
            OpKind::Move => "Moving",
            OpKind::Delete => "Deleting",
            OpKind::Prune => "Pruning",
            OpKind::Rename => "Renaming",
        }
    }

    pub fn past(self) -> &'static str {
        match self {
            OpKind::Copy => "Copied",
            OpKind::Move => "Moved",
            OpKind::Delete => "Deleted",
            OpKind::Prune => "Pruned",
            OpKind::Rename => "Renamed",
        }
    }
}

/// The machine a path is on: this one, or a remote one through SFTP.
#[derive(Clone, Default)]
pub enum Side {
    #[default]
    Local,
    Remote(Arc<Remote>),
}

impl Side {
    /// The side of a window, from its remote machine (if any).
    pub fn of(remote: Option<&Arc<Remote>>) -> Side {
        remote.map_or(Side::Local, |r| Side::Remote(r.clone()))
    }

    /// Whether anything is at `path`, even a broken symlink.
    pub fn exists(&self, path: &Path) -> bool {
        match self {
            Side::Local => fs::symlink_metadata(path).is_ok(),
            Side::Remote(remote) => remote.attrs(path).is_ok(),
        }
    }

    pub fn create_dir(&self, path: &Path) -> io::Result<()> {
        match self {
            Side::Local => fs::create_dir(path),
            Side::Remote(remote) => remote.create_dir(path),
        }
    }

    /// Whether `path` is a directory, following a symlink (as `Path::is_dir`).
    pub fn is_dir(&self, path: &Path) -> bool {
        match self {
            Side::Local => path.is_dir(),
            Side::Remote(remote) => remote.is_dir(path),
        }
    }

    /// Creates `path` and whatever is missing above it.
    pub fn create_dir_all(&self, path: &Path) -> io::Result<()> {
        match self {
            Side::Local => fs::create_dir_all(path),
            Side::Remote(remote) => remote.create_dir_all(path),
        }
    }

    fn remove_file(&self, path: &Path) -> io::Result<()> {
        match self {
            Side::Local => fs::remove_file(path),
            Side::Remote(remote) => remote.remove_file(path),
        }
    }

    /// The same machine (a remote one: the same connection).
    fn same(&self, other: &Side) -> bool {
        match (self, other) {
            (Side::Local, Side::Local) => true,
            (Side::Remote(a), Side::Remote(b)) => Arc::ptr_eq(a, b),
            _ => false,
        }
    }

    /// A temporary file next to `dst`, for writing a copy.
    fn create_tmp(&self, dst: &Path) -> io::Result<(Writer, PathBuf)> {
        match self {
            Side::Local => platform::create_tmp(dst).map(|(f, tmp)| (Writer::Local(f), tmp)),
            Side::Remote(remote) => remote
                .create_tmp(dst)
                .map(|(w, tmp)| (Writer::Remote(w), tmp)),
        }
    }

    /// Renames `from` to `to`. Here `fs::rename` replaces an existing `to`;
    /// on a remote machine, only with `replace` (callers check first, and
    /// the server refuses if something appeared in between).
    pub fn rename(&self, from: &Path, to: &Path, replace: bool) -> io::Result<()> {
        match self {
            Side::Local => fs::rename(from, to),
            Side::Remote(remote) => remote.rename(from, to, replace),
        }
    }
}

/// A source file, with its size already known (for progress).
#[derive(Debug, Clone)]
pub struct Source {
    pub path: PathBuf,
    pub size: u64,
}

#[derive(Debug, Clone)]
struct Item {
    src: PathBuf,
    /// Empty on Delete.
    dst: PathBuf,
    size: u64,
    /// Directory to remove (Prune only; it will already be empty).
    is_dir: bool,
}

/// Size and modification time of one side of a conflict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Facts {
    pub size: u64,
    /// `None` when unknown (e.g. an archive entry without a date).
    pub modified: Option<SystemTime>,
}

impl Facts {
    fn of(meta: &fs::Metadata) -> Self {
        Facts {
            size: meta.len(),
            modified: meta.modified().ok(),
        }
    }
}

/// A destination that already exists, waiting for [`Operation::answer`],
/// with what is known about both files to help decide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    pub dst: PathBuf,
    /// The file that would be copied or moved.
    pub new: Facts,
    /// The file already at `dst`.
    pub existing: Facts,
}

/// User's answer to a conflict ("the destination already exists").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Yes,
    No,
    All,
    SkipAll,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Overwrite {
    Ask,
    Always,
    Never,
}

/// Origin of the files when they come from inside a ZIP/TAR.
struct ArchiveSource {
    extractor: archive::Extractor,
    /// Path of the archive: root of the virtual paths.
    root: PathBuf,
    entries: crate::pane::ArchiveEntries,
}

/// Where a copy is written: a temporary file here or on a remote machine.
enum Writer {
    Local(File),
    Remote(RemoteWriter),
}

impl Write for Writer {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Writer::Local(f) => f.write(buf),
            Writer::Remote(w) => w.write(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Writer::Local(f) => f.flush(),
            Writer::Remote(w) => w.flush(),
        }
    }
}

/// A copy of a file in progress.
struct Transfer {
    reader: Box<dyn Read>,
    writer: Writer,
    tmp: PathBuf,
    /// The destination exists and the user said to replace it.
    replace: bool,
    /// Permissions and date to give the copy.
    mode: u32,
    modified: Option<SystemTime>,
}

pub struct Operation {
    pub kind: OpKind,
    /// What the progress line says it is doing, when not the kind's verb:
    /// a step of something larger (a Graft to another disk).
    pub verb: Option<&'static str>,
    items: Vec<Item>,
    next: usize,
    transfer: Option<Transfer>,
    overwrite: Overwrite,
    /// Item `next` already had its conflict resolved with "yes".
    approved: bool,
    /// Conflicting destination, waiting for [`Operation::answer`].
    pub conflict: Option<Conflict>,
    pub to_trash: bool,
    /// Successfully trashed paths, for Oops restoration.
    pub trashed: Vec<PathBuf>,
    pub done_files: usize,
    pub skipped: usize,
    pub done_bytes: u64,
    pub total_bytes: u64,
    /// Of `done_bytes`, the ones copied: not those of a file skipped, failed
    /// or moved by a rename.
    copied_bytes: u64,
    /// How fast it goes, for the time left.
    pace: pace::Pace,
    /// When the last step ended, unless it ended on a question.
    stepped: Option<Instant>,
    pub errors: Vec<String>,
    /// The source files are inside this archive...
    archive: Option<ArchiveSource>,
    /// ...or on this machine,
    src: Side,
    /// and go to this one.
    dst: Side,
    /// Symlinks this operation created. Nothing is written through them: a
    /// remote server could list `sub` as a link to `/etc` and also `sub/x`.
    links: HashSet<PathBuf>,
    /// Tests only: pretends source and destination are on different disks.
    #[cfg(test)]
    force_cross_device: bool,
}

impl Operation {
    /// The operation changes files of this machine: they go to it (not to a
    /// remote window's), or it is a Move from it, whose files here go once
    /// copied.
    pub fn changes_local_files(&self) -> bool {
        matches!(self.dst, Side::Local)
            || (matches!(self.kind, OpKind::Move) && matches!(self.src, Side::Local))
    }

    pub fn delete(sources: Vec<Source>, to_trash: bool) -> Self {
        let items = sources
            .into_iter()
            .map(|s| Item {
                src: s.path,
                dst: PathBuf::new(),
                size: s.size,
                is_dir: false,
            })
            .collect();
        let mut op = Self::new(OpKind::Delete, items);
        op.to_trash = to_trash;
        op
    }

    /// Prepares a Prune: deletes `files` and then `dirs`, deepest first
    /// (each one will already be empty by its turn).
    pub fn prune(files: Vec<Source>, mut dirs: Vec<PathBuf>) -> Self {
        dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
        let mut op = Self::delete(files, false);
        op.kind = OpKind::Prune;
        op.items.extend(dirs.into_iter().map(|d| Item {
            src: d,
            dst: PathBuf::new(),
            size: 0,
            is_dir: true,
        }));
        op
    }

    /// Prepares a copy or move to `dest`. If `dest` is an existing directory,
    /// the files go inside it; with a single file, `dest` can also be the new
    /// name.
    ///
    /// With `paths_from`, each file goes to the same path relative to that
    /// directory (`base/a/b/x` → `dest/a/b/x`), creating whatever is missing.
    pub fn transfer(
        kind: OpKind,
        sources: Vec<Source>,
        dest: &Path,
        paths_from: Option<&Path>,
    ) -> Result<Self, String> {
        Self::transfer_to(kind, sources, dest, paths_from, Side::Local)
    }

    /// The same, with `dest` on the machine `side`.
    pub fn transfer_to(
        kind: OpKind,
        sources: Vec<Source>,
        dest: &Path,
        paths_from: Option<&Path>,
        side: Side,
    ) -> Result<Self, String> {
        let items = if side.is_dir(dest) {
            sources
                .into_iter()
                .map(|s| {
                    let rel = match (paths_from, s.path.parent()) {
                        (Some(base), Some(dir)) => dir.strip_prefix(base).unwrap_or(Path::new("")),
                        _ => Path::new(""),
                    };
                    Item {
                        dst: dest.join(rel).join(s.path.file_name().unwrap_or_default()),
                        src: s.path,
                        size: s.size,
                        is_dir: false,
                    }
                })
                .collect()
        } else if paths_from.is_none()
            && sources.len() == 1
            && dest.parent().is_some_and(|p| side.is_dir(p))
        {
            let s = sources.into_iter().next().unwrap();
            vec![Item {
                src: s.path,
                dst: dest.to_path_buf(),
                size: s.size,
                is_dir: false,
            }]
        } else {
            return Err(format!(
                "Destination directory does not exist: {}",
                dest.display()
            ));
        };
        let mut op = Self::new(kind, items);
        op.dst = side;
        Ok(op)
    }

    /// Prepares a batch rename operation from pairs of (source, destination, size).
    pub fn rename_batch(items: Vec<(PathBuf, PathBuf, u64)>) -> Self {
        let items = items
            .into_iter()
            .map(|(src, dst, size)| Item {
                src,
                dst,
                size,
                is_dir: false,
            })
            .collect();
        Self::new(OpKind::Rename, items)
    }

    fn new(kind: OpKind, items: Vec<Item>) -> Self {
        Operation {
            kind,
            verb: None,
            total_bytes: items.iter().map(|i| i.size).sum(),
            items,
            next: 0,
            transfer: None,
            overwrite: Overwrite::Ask,
            approved: false,
            conflict: None,
            to_trash: false,
            trashed: Vec::new(),
            done_files: 0,
            skipped: 0,
            done_bytes: 0,
            copied_bytes: 0,
            pace: pace::Pace::default(),
            stepped: None,
            errors: Vec::new(),
            #[cfg(test)]
            force_cross_device: false,
            archive: None,
            src: Side::Local,
            dst: Side::Local,
            links: HashSet::new(),
        }
    }

    /// Marks the sources as virtual paths inside `archive`
    /// (e.g. `/x/p.zip/src/a.rs`), whose `entries` were read when it was
    /// opened. Copy only: archives are read-only.
    pub fn reading_archive(
        mut self,
        archive: &Path,
        entries: crate::pane::ArchiveEntries,
    ) -> Result<Self, String> {
        if self.kind != OpKind::Copy {
            return Err("Archives are read-only".into());
        }
        self.archive = Some(ArchiveSource {
            extractor: archive::Extractor::open(archive),
            root: archive.to_path_buf(),
            entries,
        });
        Ok(self)
    }

    /// The files come from a remote machine (Copy only, for now).
    pub fn reading_remote(mut self, remote: Arc<Remote>) -> Result<Self, String> {
        if !matches!(self.kind, OpKind::Copy | OpKind::Move) {
            return Err("Not yet on a remote machine: Copy brings files here".into());
        }
        let src = Side::Remote(remote);
        if matches!(self.dst, Side::Remote(_)) && !src.same(&self.dst) {
            return Err("Copying between two remote machines comes in a later version".into());
        }
        self.src = src;
        Ok(self)
    }

    /// A rename, delete or prune of files on a remote machine.
    pub fn on_remote(mut self, remote: Arc<Remote>) -> Result<Self, String> {
        if !matches!(self.kind, OpKind::Rename | OpKind::Delete | OpKind::Prune) {
            return Err("Not yet on a remote machine".into());
        }
        if self.to_trash {
            return Err("There is no trash on a remote machine".into());
        }
        self.src = Side::Remote(remote.clone());
        self.dst = Side::Remote(remote);
        Ok(self)
    }

    /// The remote machine the files come from, if any.
    fn remote_src(&self) -> Option<&Arc<Remote>> {
        match &self.src {
            Side::Remote(remote) => Some(remote),
            Side::Local => None,
        }
    }

    pub fn total_files(&self) -> usize {
        self.items.len()
    }

    pub fn is_done(&self) -> bool {
        self.next >= self.items.len() && self.transfer.is_none()
    }

    /// File being processed right now.
    pub fn current(&self) -> Option<&Path> {
        self.items.get(self.next).map(|i| i.src.as_path())
    }

    /// Directories whose contents may have changed.
    pub fn touched_dirs(&self) -> Vec<PathBuf> {
        let mut dirs: Vec<PathBuf> = self
            .items
            .iter()
            .flat_map(|i| [i.src.parent(), i.dst.parent()])
            .flatten()
            .filter(|p| !p.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .collect();
        dirs.sort();
        dirs.dedup();
        dirs
    }

    pub fn answer(&mut self, answer: Answer) {
        if self.conflict.take().is_none() {
            return;
        }
        match answer {
            Answer::Yes => self.approved = true,
            Answer::All => {
                self.overwrite = Overwrite::Always;
                self.approved = true;
            }
            Answer::No => self.skip(),
            Answer::SkipAll => {
                self.overwrite = Overwrite::Never;
                self.skip();
            }
        }
    }

    /// Stops the operation, deleting the temporary file of a copy in progress.
    pub fn cancel(&mut self) {
        if let Some(t) = self.transfer.take() {
            drop(t.writer);
            let _ = self.dst.remove_file(&t.tmp);
        }
        self.next = self.items.len();
        self.conflict = None;
    }

    /// Works until done, `budget` runs out or an answer is needed.
    pub fn step(&mut self, budget: Duration) {
        let start = Instant::now();
        // The time since the last step went to drawing the screen: part of
        // what the operation takes. Not so the wait for an answer.
        let gap = self
            .stepped
            .take()
            .map_or(Duration::ZERO, |end| start.duration_since(end).min(GAP));
        let (bytes, files) = (self.copied_bytes, self.next);
        let (mut byte_work, mut file_work) = (Duration::ZERO, Duration::ZERO);
        let mut at = start;
        while self.conflict.is_none() && !self.is_done() {
            let copying = self.transfer.is_some();
            if copying {
                self.copy_chunk();
            } else {
                self.start_item();
            }
            let now = Instant::now();
            // A block copied, or waited for; the end of a file is the file's.
            if copying && self.transfer.is_some() {
                byte_work += now - at;
            } else {
                file_work += now - at;
            }
            at = now;
            if at - start >= budget {
                break;
            }
        }
        if at == start {
            return;
        }
        self.pace.record(
            gap + (at - start),
            byte_work,
            file_work,
            self.copied_bytes - bytes,
            (self.next - files) as u64,
        );
        if self.conflict.is_none() {
            self.stepped = Some(at);
        }
        let (bytes_left, files_left) = self.left();
        self.pace.refresh(bytes_left, files_left);
    }

    /// The bytes still to copy and the files still to do. Of the bytes not
    /// done, only the share that was copied so far counts: a Move inside one
    /// disk renames, and copies nothing.
    fn left(&self) -> (u64, u64) {
        let left = self.total_bytes.saturating_sub(self.done_bytes);
        let copied = if self.done_bytes == 0 {
            1.0
        } else {
            self.copied_bytes as f64 / self.done_bytes as f64
        };
        (
            (left as f64 * copied) as u64,
            (self.items.len() - self.next.min(self.items.len())) as u64,
        )
    }

    /// Tests only: the estimate to show.
    #[cfg(test)]
    pub fn show_estimate(&mut self, left: Duration, rate: Option<u64>) {
        self.pace.show(pace::Estimate { left, rate });
    }

    /// How long the operation still takes and how fast it goes, once there
    /// is enough to go by. Copy and Move only.
    pub fn estimate(&self) -> Option<pace::Estimate> {
        matches!(self.kind, OpKind::Copy | OpKind::Move)
            .then(|| self.pace.shown())
            .flatten()
    }

    fn skip(&mut self) {
        self.skipped += 1;
        self.done_bytes += self.items[self.next].size;
        self.advance();
    }

    fn advance(&mut self) {
        self.next += 1;
        self.approved = false;
    }

    fn fail(&mut self, path: &Path, e: impl std::fmt::Display) {
        self.errors.push(format!("{}: {e}", path.display()));
        self.done_bytes += self.items[self.next].size;
        self.advance();
    }

    fn finish_item(&mut self) {
        self.done_files += 1;
        self.advance();
    }

    fn start_item(&mut self) {
        let item = self.items[self.next].clone();

        if matches!(self.kind, OpKind::Delete | OpKind::Prune) {
            // On a remote machine, each one is looked at first (lstat): a
            // symlink is removed as itself, and never as a directory.
            let removed = match &self.src {
                Side::Remote(remote) if item.is_dir => remote.remove_dir(&item.src),
                Side::Remote(remote) => remote.remove_file(&item.src),
                Side::Local if self.to_trash => platform::trash_file(&item.src),
                Side::Local if item.is_dir => fs::remove_dir(&item.src),
                Side::Local => platform::remove_file(&item.src),
            };
            match removed {
                Ok(()) => {
                    if self.to_trash {
                        self.trashed.push(item.src);
                    }
                    self.done_bytes += item.size;
                    self.finish_item();
                }
                Err(e) => self.fail(&item.src, e),
            }
            return;
        }

        if let (OpKind::Rename, Side::Remote(remote)) = (self.kind, &self.dst) {
            let remote = remote.clone();
            return self.rename_remote(&item, &remote);
        }

        // Inside an archive or on a remote machine there is no metadata on
        // this disk.
        let src_meta = match (&self.archive, self.remote_src()) {
            (Some(_), _) | (_, Some(_)) => None,
            (None, None) => match fs::symlink_metadata(&item.src) {
                Ok(m) => Some(m),
                Err(e) => return self.fail(&item.src, e),
            },
        };
        let mut replace = false;
        if let Some((existing, dst_meta)) = self.existing(&item.dst) {
            let same = match (&src_meta, &dst_meta) {
                (Some(src_meta), Some(dst_meta)) => platform::file_id(&item.dst, dst_meta)
                    .is_some_and(|id| platform::file_id(&item.src, src_meta) == Some(id)),
                _ => self.src.same(&self.dst) && item.src == item.dst,
            };
            if same {
                return self.fail(&item.src, "source and destination are the same file");
            }
            if existing.is_dir {
                return self.fail(&item.dst, "a directory with this name already exists");
            }
            replace = true;
            if !self.approved {
                match self.overwrite {
                    Overwrite::Ask => {
                        let new = match &src_meta {
                            Some(meta) => Facts::of(meta),
                            None if self.remote_src().is_some() => self.remote_facts(&item),
                            None => self.archive_facts(&item),
                        };
                        self.conflict = Some(Conflict {
                            dst: item.dst,
                            new,
                            existing: existing.facts,
                        });
                        return;
                    }
                    Overwrite::Never => return self.skip(),
                    Overwrite::Always => {}
                }
            }
        }

        if item.dst.ancestors().skip(1).any(|d| self.links.contains(d)) {
            return self.fail(&item.dst, "would write through a link this copy created");
        }
        if let Some(parent) = item.dst.parent()
            && !self.dst.is_dir(parent)
            && let Err(e) = self.dst.create_dir_all(parent)
        {
            return self.fail(parent, e);
        }

        // Within one remote machine, a Move is a rename there.
        if let (OpKind::Move, Side::Remote(remote)) = (self.kind, &self.src)
            && self.src.same(&self.dst)
        {
            return match remote.put_in_place(&item.src, &item.dst, replace) {
                Ok(()) => {
                    self.done_bytes += item.size;
                    self.finish_item();
                }
                Err(e) => self.fail(&item.src, e),
            };
        }

        let Some(src_meta) = src_meta else {
            return match self.remote_src() {
                Some(_) => self.download_item(&item, replace),
                None => self.extract_item(&item, replace),
            };
        };

        // A rename here only when both are here: to a remote machine, a Move
        // is a copy and then a delete.
        if (self.kind == OpKind::Move || self.kind == OpKind::Rename)
            && matches!(self.dst, Side::Local)
        {
            match self.rename(&item.src, &item.dst) {
                Ok(()) => {
                    self.done_bytes += item.size;
                    return self.finish_item();
                }
                Err(e) if e.kind() == ErrorKind::CrossesDevices && self.kind == OpKind::Move => {} // copy and delete
                Err(e) => return self.fail(&item.src, e),
            }
        }

        let ft = src_meta.file_type();
        if ft.is_symlink() && matches!(self.dst, Side::Remote(_)) {
            self.fail(&item.src, LINK_TO_REMOTE);
        } else if ft.is_symlink() {
            // Copies the link, not the file it points to.
            let result = fs::read_link(&item.src).and_then(|target| {
                let tmp = platform::tmp_path(&item.dst);
                let is_dir = fs::metadata(&item.src).is_ok_and(|m| m.is_dir());
                platform::symlink(&target, &tmp, is_dir)?;
                fs::rename(&tmp, &item.dst)
            });
            match result {
                Ok(()) => {
                    self.links.insert(item.dst);
                    self.done_bytes += item.size;
                    self.complete_copy(&item.src);
                }
                Err(e) => self.fail(&item.src, e),
            }
        } else if ft.is_file() {
            let opened = File::open(&item.src).and_then(|reader| {
                let (writer, tmp) = self.dst.create_tmp(&item.dst)?;
                Ok(Transfer {
                    reader: Box::new(reader),
                    writer,
                    tmp,
                    replace,
                    mode: platform::unix_mode(&src_meta) & 0o7777,
                    modified: src_meta.modified().ok(),
                })
            });
            match opened {
                Ok(t) => self.transfer = Some(t),
                Err(e) => self.fail(&item.src, e),
            }
        } else {
            self.fail(&item.src, "special files are not supported");
        }
    }

    /// Extracts an entry from the archive to the destination, via a
    /// temporary file, with the permissions and date stored in the archive.
    /// What is already at `dst`, if anything: its facts and, here, its
    /// metadata (to tell whether it is the source itself).
    fn existing(&self, dst: &Path) -> Option<(Existing, Option<fs::Metadata>)> {
        match &self.dst {
            Side::Local => fs::symlink_metadata(dst).ok().map(|m| {
                let facts = Facts::of(&m);
                (
                    Existing {
                        facts,
                        is_dir: m.is_dir(),
                    },
                    Some(m),
                )
            }),
            // An error other than "not there" is taken as "not there": the
            // rename at the end refuses to replace what it was not told to.
            Side::Remote(remote) => remote.attrs(dst).ok().map(|a| {
                let existing = Existing {
                    facts: remote_facts(Some(&a), 0),
                    is_dir: a.is_dir(),
                };
                (existing, None)
            }),
        }
    }

    /// Size and date of a remote file.
    fn remote_facts(&self, item: &Item) -> Facts {
        let attrs = self.remote_src().and_then(|r| r.attrs(&item.src).ok());
        remote_facts(attrs.as_ref(), item.size)
    }

    /// Renames a file on a remote machine, asking first when the new name is
    /// taken. The server is asked to replace only after a "yes".
    fn rename_remote(&mut self, item: &Item, remote: &Remote) {
        let replace = match remote.attrs(&item.dst) {
            Err(e) if e.kind() == ErrorKind::NotFound => false,
            Err(e) => return self.fail(&item.dst, e),
            Ok(a) if a.is_dir() => {
                return self.fail(&item.dst, "a directory with this name already exists");
            }
            Ok(existing) => {
                if !self.approved {
                    match self.overwrite {
                        Overwrite::Ask => {
                            self.conflict = Some(Conflict {
                                dst: item.dst.clone(),
                                new: self.remote_facts(item),
                                existing: remote_facts(Some(&existing), 0),
                            });
                            return;
                        }
                        Overwrite::Never => return self.skip(),
                        Overwrite::Always => {}
                    }
                }
                true
            }
        };
        match remote.rename(&item.src, &item.dst, replace) {
            Ok(()) => {
                self.done_bytes += item.size;
                self.finish_item();
            }
            Err(e) => self.fail(&item.src, e),
        }
    }

    /// Starts downloading a remote file (or copies a remote symlink as a
    /// link), keeping its permissions and date.
    fn download_item(&mut self, item: &Item, replace: bool) {
        let remote = self.remote_src().cloned().expect("remote source");
        let attrs = match remote.attrs(&item.src) {
            Ok(a) => a,
            Err(e) => return self.fail(&item.src, e),
        };
        if attrs.is_symlink() && matches!(self.dst, Side::Remote(_)) {
            return self.fail(&item.src, LINK_TO_REMOTE);
        }
        if attrs.is_symlink() {
            let result = remote.read_link(&item.src).and_then(|target| {
                let tmp = platform::tmp_path(&item.dst);
                platform::symlink(Path::new(&target), &tmp, false)?;
                fs::rename(&tmp, &item.dst)
            });
            return match result {
                Ok(()) => {
                    self.links.insert(item.dst.clone());
                    self.done_bytes += item.size;
                    self.complete_copy(&item.src);
                }
                Err(e) => self.fail(&item.src, e),
            };
        }
        if !attrs.is_file() {
            return self.fail(&item.src, "special files are not supported");
        }
        let there = attrs.permissions.unwrap_or(0o644);
        let mode = match self.dst {
            Side::Local => downloaded_mode(there, remote.is_windows()),
            // Within the machine: its users and groups are the same.
            Side::Remote(_) => foreign_mode(there),
        };
        let opened = remote.open(&item.src).and_then(|reader| {
            let (writer, tmp) = self.dst.create_tmp(&item.dst)?;
            Ok(Transfer {
                reader: Box::new(reader),
                writer,
                tmp,
                replace,
                mode,
                modified: attrs
                    .mtime
                    .map(|s| SystemTime::UNIX_EPOCH + Duration::from_secs(s.into())),
            })
        });
        match opened {
            Ok(t) => self.transfer = Some(t),
            Err(e) => self.fail(&item.src, e),
        }
    }

    /// Size and date of an archive entry, from the archive's index.
    fn archive_facts(&self, item: &Item) -> Facts {
        let entry = self.archive.as_ref().and_then(|source| {
            let rel = item.src.strip_prefix(&source.root).unwrap_or(&item.src);
            source.entries.get(rel)
        });
        Facts {
            size: entry.map_or(item.size, |e| e.size),
            modified: entry.and_then(|e| e.modified),
        }
    }

    /// Starts extracting an entry, in another thread: the copy goes on in
    /// steps like any other, so Esc stops even a decompression bomb.
    fn extract_item(&mut self, item: &Item, replace: bool) {
        let source = self.archive.as_ref().expect("archive source");
        let entry = item.src.strip_prefix(&source.root).unwrap_or(&item.src);
        let info = source.entries.get(entry);
        let mode = info.map_or(0o644, |i| foreign_mode(i.mode));
        let modified = info.and_then(|i| i.modified);
        let reader = source.extractor.extract(entry).waiting_at_most(WAIT);
        match self.dst.create_tmp(&item.dst) {
            Ok((writer, tmp)) => {
                self.transfer = Some(Transfer {
                    reader: Box::new(reader),
                    writer,
                    tmp,
                    replace,
                    mode,
                    modified,
                })
            }
            Err(e) => self.fail(&item.src, e),
        }
    }

    fn rename(&self, src: &Path, dst: &Path) -> io::Result<()> {
        #[cfg(test)]
        if self.force_cross_device {
            return Err(io::Error::from(ErrorKind::CrossesDevices));
        }
        fs::rename(src, dst)
    }

    fn copy_chunk(&mut self) {
        let t = self.transfer.as_mut().expect("transfer in progress");
        let mut buf = vec![0; CHUNK];
        let result = t.reader.read(&mut buf).and_then(|n| {
            t.writer.write_all(&buf[..n])?;
            Ok(n)
        });
        match result {
            Ok(0) => self.finish_transfer(),
            Ok(n) => {
                self.done_bytes += n as u64;
                self.copied_bytes += n as u64;
            }
            // Still extracting: next step.
            Err(e) if e.kind() == ErrorKind::WouldBlock => {}
            Err(e) => {
                let t = self.transfer.take().unwrap();
                drop(t.writer);
                let _ = self.dst.remove_file(&t.tmp);
                let src = self.items[self.next].src.clone();
                self.errors.push(format!("{}: {e}", src.display()));
                self.advance();
            }
        }
    }

    /// End of reading: copies permissions and date, and puts the file in place.
    fn finish_transfer(&mut self) {
        let t = self.transfer.take().unwrap();
        let item = self.items[self.next].clone();
        let result = match (t.writer, &self.dst) {
            (Writer::Local(file), _) => (|| {
                platform::set_file_mode(&file, t.mode)?;
                if let Some(mtime) = t.modified {
                    file.set_modified(mtime)?;
                }
                drop(file);
                fs::rename(&t.tmp, &item.dst)
            })(),
            (Writer::Remote(writer), Side::Remote(remote)) => writer
                .finish(foreign_mode(t.mode), t.modified)
                .and_then(|()| remote.put_in_place(&t.tmp, &item.dst, t.replace)),
            (Writer::Remote(_), Side::Local) => unreachable!("a remote writer has a remote side"),
        };
        match result {
            Ok(()) => self.complete_copy(&item.src),
            Err(e) => {
                let _ = self.dst.remove_file(&t.tmp);
                self.errors.push(format!("{}: {e}", item.src.display()));
                self.advance();
            }
        }
    }

    /// Copy done; on a cross-disk Move, the source still needs to be deleted.
    fn complete_copy(&mut self, src: &Path) {
        let removed = || match &self.src {
            Side::Local => platform::remove_file(src),
            Side::Remote(remote) => remote.remove_file(src),
        };
        if self.kind == OpKind::Move
            && let Err(e) = removed()
        {
            self.errors
                .push(format!("{}: copied but not removed: {e}", src.display()));
            self.advance();
            return;
        }
        self.finish_item();
    }

    /// Summary to show at the end.
    pub fn summary(&self) -> String {
        let one = self.items.len() == 1;
        let noun = match (self.kind, one) {
            (OpKind::Prune, false) => "files and directories",
            (OpKind::Prune, true) => "file or directory",
            (_, false) => "files",
            (_, true) => "file",
        };
        let action = if self.to_trash {
            "Trashed"
        } else {
            self.kind.past()
        };
        let mut s = format!(
            "{} {} of {} {noun}",
            action,
            self.done_files,
            self.items.len()
        );
        if self.skipped > 0 {
            s.push_str(&format!(", {} skipped", self.skipped));
        }
        match self.errors.as_slice() {
            [] => {}
            [e] => s.push_str(&format!(". Error: {e}")),
            [e, rest @ ..] => s.push_str(&format!(". {} errors, first: {e}", rest.len() + 1)),
        }
        s
    }
}

/// A file already at a destination.
struct Existing {
    facts: Facts,
    is_dir: bool,
}

/// SFTP's SYMLINK takes its two paths in opposite orders on OpenSSH and in
/// the standard, so a link is not recreated on the other side.
const LINK_TO_REMOTE: &str = "symbolic links are not copied to a remote machine";

/// Size and date from a remote file's attributes (`size` when unknown).
fn remote_facts(attrs: Option<&crate::remote::sftp::Attrs>, size: u64) -> Facts {
    Facts {
        size: attrs.and_then(|a| a.size).unwrap_or(size),
        modified: attrs
            .and_then(|a| a.mtime)
            .map(|s| SystemTime::UNIX_EPOCH + Duration::from_secs(s.into())),
    }
}

/// Permissions for a file that came from an archive or another machine:
/// without setuid, setgid and sticky, as `tar` does for a normal user.
fn foreign_mode(mode: u32) -> u32 {
    mode & 0o777
}

/// Permissions for a file brought here from another machine. Its group and
/// the others are of that machine, so no one here gets to write it. A
/// Windows server (OpenSSH for Windows) makes its modes up from the file's
/// ACLs, such as `-rw----rwx`, which here would let anyone write and run the
/// file: they are not taken at all.
fn downloaded_mode(mode: u32, from_windows: bool) -> u32 {
    if from_windows {
        return 0o644;
    }
    foreign_mode(mode) & !0o022
}

/// Interprets the typed destination: `~` becomes home, relative paths
/// start from `base`, and `.`/`..` are resolved in the text.
pub fn resolve_path(input: &str, base: &Path) -> PathBuf {
    let input = input.trim();
    let path = match (input.strip_prefix('~'), platform::home_dir()) {
        (Some(rest), Some(home))
            if rest.is_empty() || rest.starts_with(std::path::is_separator) =>
        {
            home.join(rest.trim_start_matches(std::path::is_separator))
        }
        _ => PathBuf::from(input),
    };
    let mut out = PathBuf::new();
    for comp in base.join(path).components() {
        match comp {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            c => out.push(c),
        }
    }
    out
}

/// Validates a typed file or directory name.
pub fn check_name(name: &str) -> Result<(), String> {
    if name.is_empty() || name == "." || name == ".." {
        Err("Invalid name".into())
    } else if let Some(c) = name.chars().find(|&c| std::path::is_separator(c)) {
        Err(format!("Name cannot contain '{c}'"))
    } else {
        platform::check_name(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    #[cfg(unix)]
    use std::os::unix::fs::symlink;

    fn src(path: &Path) -> Source {
        Source {
            path: path.to_path_buf(),
            size: fs::symlink_metadata(path).map(|m| m.len()).unwrap_or(0),
        }
    }

    fn run(op: &mut Operation) {
        op.step(Duration::MAX);
    }

    fn setup() -> (tempfile::TempDir, PathBuf, PathBuf) {
        let tmp = crate::testing::tempdir();
        let a = tmp.path().join("a");
        let b = tmp.path().join("b");
        fs::create_dir(&a).unwrap();
        fs::create_dir(&b).unwrap();
        fs::write(a.join("one.txt"), "one").unwrap();
        fs::write(a.join("two.txt"), "two!").unwrap();
        (tmp, a, b)
    }

    fn no_temp_files(dir: &Path) -> bool {
        fs::read_dir(dir)
            .unwrap()
            .all(|e| !e.unwrap().file_name().to_string_lossy().ends_with(".tmp"))
    }

    #[cfg(unix)]
    #[test]
    fn copies_into_directory_preserving_metadata() {
        let (_tmp, a, b) = setup();
        fs::set_permissions(a.join("one.txt"), fs::Permissions::from_mode(0o751)).unwrap();
        let mtime = fs::metadata(a.join("one.txt")).unwrap().modified().unwrap();

        let sources = vec![src(&a.join("one.txt")), src(&a.join("two.txt"))];
        let mut op = Operation::transfer(OpKind::Copy, sources, &b, None).unwrap();
        assert_eq!(op.total_bytes, 7);
        run(&mut op);

        assert!(op.is_done());
        assert_eq!(op.done_files, 2);
        assert_eq!(op.done_bytes, 7);
        assert_eq!(fs::read_to_string(b.join("two.txt")).unwrap(), "two!");
        let meta = fs::metadata(b.join("one.txt")).unwrap();
        assert_eq!(meta.permissions().mode() & 0o777, 0o751);
        assert_eq!(meta.modified().unwrap(), mtime);
        assert!(a.join("one.txt").exists());
        assert!(no_temp_files(&b));
        assert_eq!(op.touched_dirs(), [a, b]);
    }

    #[test]
    fn a_copy_counts_the_bytes_it_copied_and_a_rename_none() {
        let (_tmp, a, b) = setup();
        let sources = vec![src(&a.join("one.txt")), src(&a.join("two.txt"))];
        let mut op = Operation::transfer(OpKind::Copy, sources.clone(), &b, None).unwrap();
        assert_eq!(op.left(), (7, 2), "before anything, every byte is to copy");
        run(&mut op);
        assert_eq!((op.done_bytes, op.copied_bytes), (7, 7));
        assert_eq!(op.left(), (0, 0));

        // A Move inside one disk renames: the bytes are done, not copied.
        let c = a.parent().unwrap().join("c");
        fs::create_dir(&c).unwrap();
        fs::write(a.join("three.txt"), "three").unwrap();
        let mut sources = sources;
        sources.push(src(&a.join("three.txt")));
        let mut op = Operation::transfer(OpKind::Move, sources, &c, None).unwrap();
        op.step(Duration::ZERO);
        assert!(!op.is_done());
        assert_eq!(op.copied_bytes, 0);
        assert!(op.done_bytes > 0);
        let (bytes, files) = op.left();
        assert_eq!(bytes, 0, "what is left will be renamed too");
        assert!(files > 0);
    }

    #[test]
    fn the_wait_for_an_answer_is_not_time_of_the_operation() {
        let (_tmp, a, b) = setup();
        fs::write(b.join("one.txt"), "old").unwrap();
        let sources = vec![src(&a.join("one.txt")), src(&a.join("two.txt"))];
        let mut op = Operation::transfer(OpKind::Copy, sources, &b, None).unwrap();
        run(&mut op);
        assert!(op.conflict.is_some());
        assert_eq!(op.stepped, None, "the next step counts no time before it");
        // Asked again with the question still there: nothing runs.
        run(&mut op);
        assert_eq!(op.stepped, None);
        op.answer(Answer::Yes);
        op.step(Duration::ZERO);
        assert!(op.stepped.is_some() || op.is_done());
    }

    #[test]
    fn only_copy_and_move_say_how_long_is_left() {
        let (_tmp, a, b) = setup();
        let left = Duration::from_secs(5);
        for (kind, said) in [(OpKind::Copy, true), (OpKind::Move, true)] {
            let mut op =
                Operation::transfer(kind, vec![src(&a.join("one.txt"))], &b, None).unwrap();
            assert_eq!(op.estimate(), None, "nothing to go by yet");
            op.show_estimate(left, None);
            assert_eq!(op.estimate().is_some(), said, "{kind:?}");
        }
        let mut op = Operation::delete(vec![src(&a.join("one.txt"))], false);
        op.show_estimate(left, None);
        assert_eq!(op.estimate(), None);
    }

    /// A real copy, to see the estimate against the time it takes:
    /// `XY_ETA_DIR=~/.cache/xt-dev/eta XY_ETA_MIB=4096 cargo test --release
    /// eta_measure -- --ignored --nocapture`. The file is sparse.
    #[test]
    #[ignore = "a measurement, with a file of gigabytes"]
    fn eta_measure() {
        let dir = PathBuf::from(std::env::var_os("XY_ETA_DIR").expect("XY_ETA_DIR"));
        let mib: u64 = std::env::var("XY_ETA_MIB").map_or(2048, |v| v.parse().unwrap());
        let (from, to) = (dir.join("eta-from.bin"), dir.join("eta-to"));
        fs::create_dir_all(&to).unwrap();
        File::create(&from).unwrap().set_len(mib << 20).unwrap();
        let mut op = Operation::transfer(OpKind::Copy, vec![src(&from)], &to, None).unwrap();
        let start = Instant::now();
        let mut said = Vec::new();
        let mut last = None;
        while !op.is_done() {
            op.step(Duration::from_millis(15));
            if op.estimate() != last {
                last = op.estimate();
                said.push((start.elapsed(), last));
            }
        }
        let took = start.elapsed();
        for (at, e) in said {
            let Some(e) = e else { continue };
            println!(
                "at {:5.1} s: {} left, {} MiB/s; it took {:.1} s more",
                at.as_secs_f64(),
                pace::clock(e.left),
                e.rate.unwrap_or(0) >> 20,
                (took - at).as_secs_f64()
            );
        }
        println!("{mib} MiB in {:.1} s", took.as_secs_f64());
        fs::remove_file(&from).unwrap();
        fs::remove_file(to.join("eta-from.bin")).unwrap();
        fs::remove_dir(&to).unwrap();
    }

    #[test]
    fn copies_single_file_to_new_name() {
        let (_tmp, a, b) = setup();
        let mut op = Operation::transfer(
            OpKind::Copy,
            vec![src(&a.join("one.txt"))],
            &b.join("new.txt"),
            None,
        )
        .unwrap();
        run(&mut op);
        assert_eq!(fs::read_to_string(b.join("new.txt")).unwrap(), "one");
    }

    #[test]
    fn rejects_missing_destination_for_many_files() {
        let (_tmp, a, b) = setup();
        let sources = vec![src(&a.join("one.txt")), src(&a.join("two.txt"))];
        assert!(Operation::transfer(OpKind::Copy, sources, &b.join("nope"), None).is_err());
        let one = vec![src(&a.join("one.txt"))];
        assert!(Operation::transfer(OpKind::Copy, one, &b.join("x/y"), None).is_err());
    }

    #[test]
    fn copies_with_relative_paths() {
        let (tmp, a, b) = setup();
        fs::create_dir_all(a.join("x/y")).unwrap();
        fs::write(a.join("x/y/deep.txt"), "deep").unwrap();
        let sources = vec![src(&a.join("one.txt")), src(&a.join("x/y/deep.txt"))];

        let mut op = Operation::transfer(OpKind::Copy, sources.clone(), &b, Some(&a)).unwrap();
        run(&mut op);
        assert_eq!(op.done_files, 2);
        assert!(b.join("one.txt").exists());
        assert_eq!(fs::read_to_string(b.join("x/y/deep.txt")).unwrap(), "deep");
        assert!(op.touched_dirs().contains(&b.join("x/y")));

        // Without paths_from, everything goes straight to the destination.
        let flat = tmp.path().join("flat");
        fs::create_dir(&flat).unwrap();
        let mut op = Operation::transfer(OpKind::Copy, sources.clone(), &flat, None).unwrap();
        run(&mut op);
        assert!(flat.join("deep.txt").exists());

        // With paths, the destination must be an existing directory.
        assert!(Operation::transfer(OpKind::Copy, sources, &b.join("nope"), Some(&a)).is_err());
    }

    #[test]
    fn moves_with_relative_paths() {
        let (_tmp, a, b) = setup();
        fs::create_dir_all(a.join("x")).unwrap();
        fs::write(a.join("x/m.txt"), "m").unwrap();
        let mut op =
            Operation::transfer(OpKind::Move, vec![src(&a.join("x/m.txt"))], &b, Some(&a)).unwrap();
        run(&mut op);
        assert!(!a.join("x/m.txt").exists());
        assert!(b.join("x/m.txt").exists());
    }

    #[test]
    fn asks_before_overwriting() {
        let (_tmp, a, b) = setup();
        fs::write(b.join("one.txt"), "old").unwrap();
        fs::write(b.join("two.txt"), "old").unwrap();
        let sources = vec![src(&a.join("one.txt")), src(&a.join("two.txt"))];
        let mut op = Operation::transfer(OpKind::Copy, sources, &b, None).unwrap();

        run(&mut op);
        assert_eq!(
            op.conflict.as_ref().map(|c| c.dst.as_path()),
            Some(b.join("one.txt").as_path())
        );
        op.answer(Answer::No);
        run(&mut op);
        assert_eq!(
            op.conflict.as_ref().map(|c| c.dst.as_path()),
            Some(b.join("two.txt").as_path())
        );
        op.answer(Answer::Yes);
        run(&mut op);

        assert!(op.is_done());
        assert_eq!((op.done_files, op.skipped), (1, 1));
        assert_eq!(fs::read_to_string(b.join("one.txt")).unwrap(), "old");
        assert_eq!(fs::read_to_string(b.join("two.txt")).unwrap(), "two!");
    }

    #[test]
    fn conflict_tells_size_and_date_of_both_files() {
        let (_tmp, a, b) = setup();
        let day = |d: u64| SystemTime::UNIX_EPOCH + Duration::from_secs(d * 86_400);
        File::options()
            .write(true)
            .open(a.join("one.txt"))
            .unwrap()
            .set_modified(day(100))
            .unwrap();
        fs::write(b.join("one.txt"), "older but bigger").unwrap();
        File::options()
            .write(true)
            .open(b.join("one.txt"))
            .unwrap()
            .set_modified(day(50))
            .unwrap();
        let sources = vec![src(&a.join("one.txt"))];
        let mut op = Operation::transfer(OpKind::Copy, sources, &b, None).unwrap();

        run(&mut op);
        let c = op.conflict.clone().expect("conflict");
        assert_eq!(c.dst, b.join("one.txt"));
        assert_eq!(
            c.new,
            Facts {
                size: 3,
                modified: Some(day(100))
            }
        );
        assert_eq!(
            c.existing,
            Facts {
                size: 16,
                modified: Some(day(50))
            }
        );
    }

    #[test]
    fn overwrite_all_and_skip_all() {
        let (_tmp, a, b) = setup();
        for answer in [Answer::All, Answer::SkipAll] {
            fs::write(b.join("one.txt"), "old").unwrap();
            fs::write(b.join("two.txt"), "old").unwrap();
            let sources = vec![src(&a.join("one.txt")), src(&a.join("two.txt"))];
            let mut op = Operation::transfer(OpKind::Copy, sources, &b, None).unwrap();
            run(&mut op);
            op.answer(answer);
            run(&mut op);
            assert!(op.is_done(), "{answer:?}");
            let expected = if answer == Answer::All { "two!" } else { "old" };
            assert_eq!(fs::read_to_string(b.join("two.txt")).unwrap(), expected);
        }
    }

    #[test]
    fn refuses_to_copy_file_onto_itself() {
        let (_tmp, a, _b) = setup();
        let mut op =
            Operation::transfer(OpKind::Copy, vec![src(&a.join("one.txt"))], &a, None).unwrap();
        run(&mut op);
        assert_eq!(op.errors.len(), 1);
        assert!(op.conflict.is_none());
        assert_eq!(fs::read_to_string(a.join("one.txt")).unwrap(), "one");
    }

    #[cfg(unix)]
    #[test]
    fn overwriting_a_symlink_replaces_the_link_not_its_target() {
        let (tmp, a, b) = setup();
        let precious = tmp.path().join("precious");
        fs::write(&precious, "keep").unwrap();
        symlink(&precious, b.join("one.txt")).unwrap();

        let mut op =
            Operation::transfer(OpKind::Copy, vec![src(&a.join("one.txt"))], &b, None).unwrap();
        run(&mut op);
        op.answer(Answer::Yes);
        run(&mut op);

        assert_eq!(fs::read_to_string(&precious).unwrap(), "keep");
        assert!(
            !fs::symlink_metadata(b.join("one.txt"))
                .unwrap()
                .is_symlink()
        );
    }

    #[cfg(unix)]
    #[test]
    fn copies_symlinks_as_links() {
        let (_tmp, a, b) = setup();
        symlink("one.txt", a.join("link")).unwrap();
        let mut op =
            Operation::transfer(OpKind::Copy, vec![src(&a.join("link"))], &b, None).unwrap();
        run(&mut op);
        assert_eq!(fs::read_link(b.join("link")).unwrap(), Path::new("one.txt"));
    }

    #[cfg(unix)]
    #[test]
    fn never_writes_through_a_link_it_created() {
        let (tmp, a, b) = setup();
        let outside = tmp.path().join("outside");
        fs::create_dir_all(a.join("real")).unwrap();
        fs::write(a.join("real/x"), "x").unwrap();
        fs::create_dir(&outside).unwrap();
        symlink(&outside, a.join("sub")).unwrap();
        // As a hostile server would list them: `sub` a link, then `sub/x`.
        let sources = vec![src(&a.join("sub")), src(&a.join("real/x"))];
        let mut op = Operation::transfer(OpKind::Copy, sources, &b, Some(&a)).unwrap();
        op.items[1].dst = b.join("sub/x");
        run(&mut op);
        assert_eq!(fs::read_link(b.join("sub")).unwrap(), outside);
        assert!(!outside.join("x").exists());
        assert_eq!((op.done_files, op.errors.len()), (1, 1), "{:?}", op.errors);
    }

    #[test]
    fn moves_files() {
        let (_tmp, a, b) = setup();
        let mut op =
            Operation::transfer(OpKind::Move, vec![src(&a.join("one.txt"))], &b, None).unwrap();
        run(&mut op);
        assert!(!a.join("one.txt").exists());
        assert_eq!(fs::read_to_string(b.join("one.txt")).unwrap(), "one");
    }

    #[test]
    fn moves_across_devices_by_copying() {
        let (_tmp, a, b) = setup();
        let mut op =
            Operation::transfer(OpKind::Move, vec![src(&a.join("two.txt"))], &b, None).unwrap();
        op.force_cross_device = true;
        run(&mut op);
        assert_eq!(op.done_files, 1);
        assert!(!a.join("two.txt").exists());
        assert_eq!(fs::read_to_string(b.join("two.txt")).unwrap(), "two!");
    }

    #[test]
    fn deletes_and_reports_errors() {
        let (_tmp, a, _b) = setup();
        let sources = vec![src(&a.join("one.txt")), src(&a.join("missing"))];
        let mut op = Operation::delete(sources, false);
        run(&mut op);
        assert!(!a.join("one.txt").exists());
        assert_eq!(op.done_files, 1);
        assert_eq!(op.errors.len(), 1);
        assert!(op.summary().starts_with("Deleted 1 of 2 files. Error:"));
    }

    #[test]
    fn trashes_files() {
        let (_tmp, a, _b) = setup();
        let file = a.join("one.txt");
        let sources = vec![src(&file)];
        let mut op = Operation::delete(sources, true);
        run(&mut op);
        assert!(!file.exists());
        assert_eq!(op.done_files, 1);
        assert_eq!(op.trashed, vec![file.clone()]);
        assert_eq!(op.summary(), "Trashed 1 of 1 file");

        // Restore using platform::restore_trash_paths
        let restored = platform::restore_trash_paths(std::slice::from_ref(&file)).unwrap();
        assert_eq!(restored, 1);
        assert!(file.exists());
    }

    #[test]
    fn large_copy_runs_in_chunks_and_cancel_cleans_up() {
        let (_tmp, a, b) = setup();
        let big = a.join("big.bin");
        fs::write(&big, vec![7u8; CHUNK * 3 + 10]).unwrap();

        let mut op = Operation::transfer(OpKind::Copy, vec![src(&big)], &b, None).unwrap();
        op.step(Duration::ZERO); // opens the files
        op.step(Duration::ZERO); // first block
        assert_eq!(op.done_bytes, CHUNK as u64);
        assert!(!op.is_done());

        op.cancel();
        assert!(op.is_done());
        assert!(!b.join("big.bin").exists());
        assert!(no_temp_files(&b));

        let mut op = Operation::transfer(OpKind::Copy, vec![src(&big)], &b, None).unwrap();
        run(&mut op);
        assert_eq!(
            fs::metadata(b.join("big.bin")).unwrap().len(),
            CHUNK as u64 * 3 + 10
        );
    }

    fn listed(path: &Path) -> crate::pane::ArchiveEntries {
        let entries = archive::Reader::open(path).unwrap().list().unwrap();
        std::sync::Arc::new(entries.into_iter().map(|e| (e.path.clone(), e)).collect())
    }

    #[test]
    fn copying_out_of_an_archive_uses_the_list_it_was_given() {
        let (tmp, _a, b) = setup();
        let zip = tmp.path().join("p.zip");
        archive::tests::make_zip(&zip);
        let mut entries = (*listed(&zip)).clone();
        entries.get_mut(Path::new("README")).unwrap().size = 123_456;
        let source = Source {
            path: zip.join("README"),
            size: 0,
        };
        let op = Operation::transfer(OpKind::Copy, vec![source], &b, Some(&zip))
            .unwrap()
            .reading_archive(&zip, std::sync::Arc::new(entries))
            .unwrap();
        let item = op.items[0].clone();
        assert_eq!(op.archive_facts(&item).size, 123_456);
    }

    #[cfg(unix)]
    #[test]
    fn extracts_from_archives_with_or_without_paths() {
        let (tmp, _a, b) = setup();
        let zip = tmp.path().join("p.zip");
        archive::tests::make_zip(&zip);
        let virt = |p: &str| Source {
            path: zip.join(p),
            size: 0,
        };

        let sources = vec![virt("src/a.rs"), virt("README")];
        let mut op = Operation::transfer(OpKind::Copy, sources, &b, Some(&zip))
            .unwrap()
            .reading_archive(&zip, listed(&zip))
            .unwrap();
        run(&mut op);
        assert_eq!(op.done_files, 2, "{:?}", op.errors);
        assert_eq!(fs::read_to_string(b.join("src/a.rs")).unwrap(), "fn a() {}");
        let mode = fs::metadata(b.join("README")).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o755);
        assert!(no_temp_files(&b));

        // Archives are read-only.
        let moving = Operation::transfer(OpKind::Move, vec![virt("README")], &b, None).unwrap();
        assert!(moving.reading_archive(&zip, listed(&zip)).is_err());
    }

    #[test]
    fn extraction_runs_in_steps_and_cancel_cleans_up() {
        let (tmp, _a, b) = setup();
        let tar = tmp.path().join("p.tar");
        let mut builder = tar::Builder::new(File::create(&tar).unwrap());
        let mut header = tar::Header::new_gnu();
        header.set_size(CHUNK as u64 * 3);
        header.set_mode(0o644);
        header.set_cksum();
        builder
            .append_data(&mut header, "big", &vec![7u8; CHUNK * 3][..])
            .unwrap();
        builder.finish().unwrap();
        let copy = || {
            let source = Source {
                path: tar.join("big"),
                size: CHUNK as u64 * 3,
            };
            Operation::transfer(OpKind::Copy, vec![source], &b, None)
                .unwrap()
                .reading_archive(&tar, listed(&tar))
                .unwrap()
        };

        let mut op = copy();
        op.step(Duration::ZERO); // starts extracting
        while op.done_bytes == 0 {
            op.step(Duration::ZERO);
        }
        assert!(!op.is_done());
        op.cancel();
        assert!(!b.join("big").exists());
        assert!(no_temp_files(&b));

        let mut op = copy();
        run(&mut op);
        assert_eq!(op.done_files, 1, "{:?}", op.errors);
        assert_eq!(fs::metadata(b.join("big")).unwrap().len(), CHUNK as u64 * 3);
    }

    #[cfg(unix)]
    #[test]
    fn extracted_files_lose_setuid_and_setgid() {
        let (tmp, _a, b) = setup();
        let tar = tmp.path().join("p.tar");
        let mut builder = tar::Builder::new(File::create(&tar).unwrap());
        let mut header = tar::Header::new_gnu();
        header.set_size(3);
        header.set_mode(0o6755);
        header.set_cksum();
        builder
            .append_data(&mut header, "tool", &b"#!\n"[..])
            .unwrap();
        builder.finish().unwrap();
        let source = Source {
            path: tar.join("tool"),
            size: 0,
        };
        let mut op = Operation::transfer(OpKind::Copy, vec![source], &b, None)
            .unwrap()
            .reading_archive(&tar, listed(&tar))
            .unwrap();
        run(&mut op);
        assert_eq!(op.done_files, 1, "{:?}", op.errors);
        let mode = fs::metadata(b.join("tool")).unwrap().permissions().mode();
        assert_eq!(mode & 0o7777, 0o755);
    }

    #[test]
    fn never_extracts_symlinks_from_archives() {
        let (tmp, _a, b) = setup();
        let tar = tmp.path().join("p.tar");
        archive::tests::make_tar(&tar, false);
        let link = Source {
            path: tar.join("etc-link"),
            size: 0,
        };
        let mut op = Operation::transfer(OpKind::Copy, vec![link], &b, None)
            .unwrap()
            .reading_archive(&tar, listed(&tar))
            .unwrap();
        run(&mut op);
        assert_eq!(op.errors.len(), 1);
        assert!(fs::symlink_metadata(b.join("etc-link")).is_err());
        assert!(no_temp_files(&b));
    }

    #[cfg(unix)]
    #[test]
    fn prunes_files_then_dirs_deepest_first() {
        let (tmp, a, _b) = setup();
        fs::create_dir_all(a.join("x/y")).unwrap();
        fs::write(a.join("x/y/z.txt"), "z").unwrap();
        symlink(tmp.path(), a.join("x/link-up")).unwrap();
        let files = ["one.txt", "two.txt", "x/y/z.txt", "x/link-up"]
            .map(|f| src(&a.join(f)))
            .to_vec();
        let dirs = vec![a.clone(), a.join("x"), a.join("x/y")];
        let mut op = Operation::prune(files, dirs);
        run(&mut op);
        assert!(op.errors.is_empty(), "{:?}", op.errors);
        assert_eq!(op.done_files, 7);
        assert!(!a.exists());
        // The link was removed, not what it points to.
        assert!(tmp.path().join("b").exists());
        assert!(
            op.summary()
                .starts_with("Pruned 7 of 7 files and directories")
        );
    }

    #[test]
    fn resolves_paths() {
        let base = Path::new("/base");
        assert_eq!(resolve_path("sub", base), Path::new("/base/sub"));
        assert_eq!(resolve_path(" /abs ", base), Path::new("/abs"));
        let home = platform::home_dir().unwrap();
        assert_eq!(resolve_path("~", base), home);
        assert_eq!(resolve_path("~/x", base), home.join("x"));
        assert_eq!(resolve_path("~x", base), Path::new("/base/~x"));
        assert_eq!(resolve_path("../up/./x", base), Path::new("/up/x"));
    }

    #[test]
    fn validates_names() {
        assert!(check_name("ok.txt").is_ok());
        assert!(check_name("").is_err());
        assert!(check_name("..").is_err());
        assert!(check_name("a/b").is_err());
    }

    #[cfg(unix)]
    #[test]
    fn renames_on_a_remote_machine_asking_before_replacing() {
        let tmp = crate::testing::tempdir();
        let Some(remote) = crate::remote::for_tests(tmp.path()) else {
            return;
        };
        for (name, text) in [("a", "a"), ("b", "b"), ("c", "c"), ("taken", "t")] {
            fs::write(tmp.path().join(name), text).unwrap();
        }
        fs::create_dir(tmp.path().join("dir")).unwrap();
        let at = |name: &str| remote.root.join(name);
        let pairs = vec![
            (at("a"), at("a2"), 1),
            (at("b"), at("taken"), 1),
            (at("c"), at("dir"), 1),
        ];
        let mut op = Operation::rename_batch(pairs)
            .on_remote(remote.clone())
            .unwrap();
        run(&mut op);
        // "taken" exists: asked, with what is known of both.
        let conflict = op.conflict.clone().expect("asks before replacing");
        assert_eq!(conflict.dst, at("taken"));
        assert_eq!((conflict.new.size, conflict.existing.size), (1, 1));
        assert!(conflict.new.modified.is_some());
        op.answer(Answer::Yes);
        run(&mut op);
        assert!(op.is_done());
        let read = |name: &str| fs::read_to_string(tmp.path().join(name)).unwrap();
        assert_eq!((read("a2"), read("taken")), ("a".into(), "b".into()));
        // Never over a directory.
        assert_eq!(read("c"), "c");
        assert_eq!(op.errors.len(), 1, "{:?}", op.errors);
        assert!(op.errors[0].contains("a directory with this name"));

        // "No" keeps both.
        fs::write(tmp.path().join("d"), "d").unwrap();
        let pairs = vec![(at("d"), at("taken"), 1)];
        let mut op = Operation::rename_batch(pairs).on_remote(remote).unwrap();
        run(&mut op);
        op.answer(Answer::No);
        run(&mut op);
        assert_eq!((read("d"), read("taken")), ("d".into(), "b".into()));
        assert_eq!(op.skipped, 1);

        // A Copy there is said where it goes, not with on_remote.
        let copy = Operation::transfer(OpKind::Copy, vec![], tmp.path(), None).unwrap();
        assert!(
            copy.on_remote(crate::remote::for_tests(tmp.path()).unwrap())
                .is_err()
        );
    }

    #[cfg(unix)]
    #[test]
    fn copies_to_a_remote_machine_through_a_temporary_file() {
        let (tmp, a, b) = setup();
        let Some(remote) = crate::remote::for_tests(&b) else {
            return;
        };
        let side = Side::Remote(remote.clone());
        fs::set_permissions(a.join("one.txt"), fs::Permissions::from_mode(0o4751)).unwrap();
        let old = SystemTime::UNIX_EPOCH + Duration::from_secs(1_500_000_000);
        File::options()
            .write(true)
            .open(a.join("one.txt"))
            .unwrap()
            .set_modified(old)
            .unwrap();
        let big: Vec<u8> = (0..3_000_000u32).map(|i| (i % 249) as u8).collect();
        fs::write(a.join("big.bin"), &big).unwrap();
        symlink("one.txt", a.join("link")).unwrap();

        // Into a folder that does not exist yet, keeping the paths.
        let sources = ["one.txt", "big.bin", "link"]
            .map(|n| src(&a.join(n)))
            .to_vec();
        let op = Operation::transfer_to(
            OpKind::Copy,
            sources,
            &remote.root,
            Some(tmp.path()),
            side.clone(),
        );
        let mut op = op.unwrap();
        run(&mut op);
        assert!(op.is_done());
        let copied = b.join("a/one.txt");
        assert_eq!(fs::read_to_string(&copied).unwrap(), "one");
        assert_eq!(fs::read(b.join("a/big.bin")).unwrap(), big);
        let meta = fs::metadata(&copied).unwrap();
        assert_eq!(meta.permissions().mode() & 0o7777, 0o751, "no setuid");
        assert_eq!(meta.modified().unwrap(), old);
        // A symlink is not recreated over there.
        assert_eq!(op.errors.len(), 1, "{:?}", op.errors);
        assert!(op.errors[0].contains("symbolic links"), "{:?}", op.errors);
        assert!(!b.join("a/link").exists());
        assert!(no_temp_files(&b.join("a")));

        // An existing file: asked, with both sides' facts; "yes" replaces.
        fs::write(a.join("one.txt"), "new one").unwrap();
        let mut op = Operation::transfer_to(
            OpKind::Copy,
            vec![src(&a.join("one.txt"))],
            &remote.root.join("a"),
            None,
            side.clone(),
        )
        .unwrap();
        run(&mut op);
        let conflict = op.conflict.clone().expect("asks");
        assert_eq!((conflict.new.size, conflict.existing.size), (7, 3));
        op.answer(Answer::Yes);
        run(&mut op);
        assert_eq!(fs::read_to_string(&copied).unwrap(), "new one");
        assert!(op.errors.is_empty(), "{:?}", op.errors);

        // Never over a directory.
        fs::create_dir(b.join("two.txt")).unwrap();
        let mut op = Operation::transfer_to(
            OpKind::Copy,
            vec![src(&a.join("two.txt"))],
            &remote.root,
            None,
            side.clone(),
        )
        .unwrap();
        run(&mut op);
        assert!(op.errors[0].contains("a directory with this name"));
    }

    #[cfg(unix)]
    #[test]
    fn a_cancelled_upload_leaves_nothing_behind() {
        let (_tmp, a, b) = setup();
        let Some(remote) = crate::remote::for_tests(&b) else {
            return;
        };
        fs::write(a.join("big.bin"), vec![1u8; 5 * CHUNK]).unwrap();
        let mut op = Operation::transfer_to(
            OpKind::Copy,
            vec![src(&a.join("big.bin"))],
            &remote.root,
            None,
            Side::Remote(remote.clone()),
        )
        .unwrap();
        op.step(Duration::ZERO);
        op.step(Duration::ZERO);
        assert!(op.transfer.is_some(), "still copying");
        op.cancel();
        assert_eq!(fs::read_dir(&b).unwrap().count(), 0, "no temporary file");
    }

    #[cfg(unix)]
    #[test]
    fn copies_within_a_remote_machine_and_refuses_the_rest() {
        let (_tmp, _a, b) = setup();
        let Some(remote) = crate::remote::for_tests(&b) else {
            return;
        };
        fs::write(b.join("x.txt"), "x").unwrap();
        fs::create_dir(b.join("d")).unwrap();
        let side = Side::Remote(remote.clone());
        let source = || Source {
            path: remote.root.join("x.txt"),
            size: 1,
        };
        let mut op = Operation::transfer_to(
            OpKind::Copy,
            vec![source()],
            &remote.root.join("d"),
            None,
            side.clone(),
        )
        .unwrap()
        .reading_remote(remote.clone())
        .unwrap();
        run(&mut op);
        assert_eq!(fs::read_to_string(b.join("d/x.txt")).unwrap(), "x");
        // Onto itself.
        let mut op = Operation::transfer_to(
            OpKind::Copy,
            vec![source()],
            &remote.root,
            None,
            side.clone(),
        )
        .unwrap()
        .reading_remote(remote.clone())
        .unwrap();
        run(&mut op);
        assert!(op.errors[0].contains("same file"), "{:?}", op.errors);
        assert_eq!(fs::read_to_string(b.join("x.txt")).unwrap(), "x");

        // Not yet: between two machines.
        let other = crate::remote::for_tests(&b).unwrap();
        let between =
            Operation::transfer_to(OpKind::Copy, vec![source()], &remote.root, None, side)
                .unwrap()
                .reading_remote(other);
        assert!(between.is_err());
    }

    #[cfg(unix)]
    #[test]
    fn deletes_and_prunes_on_a_remote_machine_without_following_links() {
        let (_tmp, a, b) = setup();
        let Some(remote) = crate::remote::for_tests(&b) else {
            return;
        };
        let at = |p: &str| remote.root.join(p);
        let source = |p: &str| Source {
            path: at(p),
            size: 0,
        };
        fs::create_dir_all(b.join("tree/deep")).unwrap();
        fs::write(b.join("tree/x"), "x").unwrap();
        fs::write(b.join("tree/deep/y"), "yy").unwrap();
        // Links out of the branch, to a folder and a file of this machine.
        symlink(&a, b.join("tree/deep/to_a")).unwrap();
        symlink(a.join("one.txt"), b.join("tree/to_one")).unwrap();
        fs::write(b.join("lone"), "l").unwrap();

        // No trash there.
        let trash = Operation::delete(vec![], true).on_remote(remote.clone());
        assert!(trash.is_err());
        let mut op = Operation::delete(vec![source("lone")], false)
            .on_remote(remote.clone())
            .unwrap();
        run(&mut op);
        assert!(!b.join("lone").exists() && op.errors.is_empty());

        // Prune: the links are files to it, removed as links.
        let files = ["tree/x", "tree/deep/y", "tree/deep/to_a", "tree/to_one"]
            .map(source)
            .to_vec();
        let mut op = Operation::prune(files, vec![at("tree"), at("tree/deep")])
            .on_remote(remote.clone())
            .unwrap();
        run(&mut op);
        assert!(op.errors.is_empty(), "{:?}", op.errors);
        assert!(!b.join("tree").exists());
        assert_eq!(fs::read_to_string(a.join("one.txt")).unwrap(), "one");
        assert!(a.join("two.txt").exists());

        // A directory is never removed as a file, nor a link as a directory.
        fs::create_dir(b.join("d")).unwrap();
        symlink(&a, b.join("l")).unwrap();
        let mut op = Operation::prune(vec![source("d")], vec![at("l")])
            .on_remote(remote)
            .unwrap();
        run(&mut op);
        assert_eq!(op.errors.len(), 2, "{:?}", op.errors);
        assert!(b.join("d").is_dir() && a.join("one.txt").exists());
    }

    #[test]
    fn a_file_brought_here_is_written_by_no_one_else() {
        assert_eq!(downloaded_mode(0o100644, false), 0o644);
        assert_eq!(downloaded_mode(0o4775, false), 0o755);
        assert_eq!(downloaded_mode(0o666, false), 0o644);
        assert_eq!(downloaded_mode(0o600, false), 0o600);
        // What OpenSSH for Windows says of a file in C:\T.
        assert_eq!(downloaded_mode(0o607, true), 0o644);
        assert_eq!(downloaded_mode(0o777, true), 0o644);
    }

    #[cfg(unix)]
    #[test]
    fn a_copy_from_a_remote_machine_takes_away_the_write_of_the_others() {
        let (_tmp, a, b) = setup();
        let Some(remote) = crate::remote::for_tests(&b) else {
            return;
        };
        fs::write(b.join("open.txt"), "open").unwrap();
        fs::set_permissions(b.join("open.txt"), fs::Permissions::from_mode(0o667)).unwrap();
        let sources = vec![Source {
            path: remote.root.join("open.txt"),
            size: 4,
        }];
        let mut op = Operation::transfer(OpKind::Copy, sources, &a, None)
            .unwrap()
            .reading_remote(remote)
            .unwrap();
        run(&mut op);
        assert!(op.errors.is_empty(), "{:?}", op.errors);
        let mode = fs::metadata(a.join("open.txt"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o645);
    }

    #[cfg(unix)]
    #[test]
    fn moves_to_from_and_within_a_remote_machine() {
        let (_tmp, a, b) = setup();
        let Some(remote) = crate::remote::for_tests(&b) else {
            return;
        };
        let side = Side::Remote(remote.clone());
        let at = |p: &str| remote.root.join(p);
        let source = |p: &str, size| Source { path: at(p), size };

        // Here → there: the local file goes once the remote one is in place.
        symlink("one.txt", a.join("link")).unwrap();
        let sources = ["one.txt", "link"].map(|n| src(&a.join(n))).to_vec();
        let mut op =
            Operation::transfer_to(OpKind::Move, sources, &remote.root, None, side.clone())
                .unwrap();
        run(&mut op);
        assert_eq!(fs::read_to_string(b.join("one.txt")).unwrap(), "one");
        assert!(!a.join("one.txt").exists());
        // A link is not recreated there, so it stays here.
        assert_eq!(op.errors.len(), 1, "{:?}", op.errors);
        assert!(fs::symlink_metadata(a.join("link")).is_ok());

        // Within: a rename there.
        fs::create_dir(b.join("d")).unwrap();
        let mut op = Operation::transfer_to(
            OpKind::Move,
            vec![source("one.txt", 3)],
            &at("d"),
            None,
            side,
        )
        .unwrap()
        .reading_remote(remote.clone())
        .unwrap();
        run(&mut op);
        assert!(op.errors.is_empty(), "{:?}", op.errors);
        assert!(b.join("d/one.txt").is_file() && !b.join("one.txt").exists());

        // There → here: the remote file goes once the local one is in place.
        let mut op = Operation::transfer(OpKind::Move, vec![source("d/one.txt", 3)], &a, None)
            .unwrap()
            .reading_remote(remote)
            .unwrap();
        run(&mut op);
        assert!(op.errors.is_empty(), "{:?}", op.errors);
        assert_eq!(fs::read_to_string(a.join("one.txt")).unwrap(), "one");
        assert!(!b.join("d/one.txt").exists());
    }
}
