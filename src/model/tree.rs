//! Directory tree kept in memory, XTree style.
//!
//! Nodes live in an arena (`Vec<DirNode>`) and refer to each other by index,
//! which avoids pointers and keeps the structure compact even with millions
//! of logged directories.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::time::{Duration, Instant, SystemTime};

use crate::platform;

pub type NodeId = usize;

pub const ROOT: NodeId = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    File,
    Symlink,
    Other,
}

#[derive(Debug, Clone)]
pub struct FileEntry {
    pub name: OsString,
    pub size: u64,
    /// Space it takes on the disk (allocated blocks); the size where that
    /// is not known (archives, remote machines).
    pub disk: u64,
    /// Inode, when the file has other hard links: they share the space.
    pub link: Option<u64>,
    pub modified: Option<SystemTime>,
    pub mode: u32,
    pub kind: FileKind,
    /// Tagged with `T` for group operations.
    pub tagged: bool,
}

impl FileEntry {
    /// Hidden file (dot name on Linux, H attribute on Windows).
    pub fn is_hidden(&self) -> bool {
        platform::is_hidden(&self.name, self.mode)
    }
}

#[derive(Debug)]
pub struct DirNode {
    /// Directory name; for the root it is the full path.
    pub name: OsString,
    pub parent: Option<NodeId>,
    pub children: Vec<NodeId>,
    pub files: Vec<FileEntry>,
    pub expanded: bool,
    /// Already read from disk ("logged").
    pub scanned: bool,
    /// Error reading the directory (e.g. permission denied).
    pub error: Option<String>,
    /// Hidden directory (dot name on Linux, H attribute on Windows).
    pub hidden: bool,
}

/// A visible row in the tree pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VisibleRow {
    pub id: NodeId,
    /// Connectors drawn before the name (`│  ├──`).
    pub prefix: String,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Totals {
    pub dirs: u64,
    pub files: u64,
    pub bytes: u64,
}

/// Where a tree that is not on the local disk reads its directories (a
/// remote machine), with the same result as [`read_dir_entries`]: the
/// subdirectories (name, hidden) and the files.
pub trait Lister: Send + Sync {
    fn list(&self, path: &Path) -> std::io::Result<(Vec<DirName>, Vec<FileEntry>)>;
}

/// What a branch takes on the disk ([`Tree::usage`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Usage {
    /// Allocated on the disk, as `du` counts.
    pub disk: u64,
    /// The files' sizes.
    pub apparent: u64,
    pub files: u64,
    /// Files tagged, and what they take, measured as the totals above.
    pub tagged: u64,
    pub tagged_disk: u64,
    pub tagged_apparent: u64,
    /// Some directory below could not be read: the totals may be short.
    pub incomplete: bool,
    /// Mounted from another file system: not in the totals above it.
    pub other_disk: bool,
}

/// [`Usage`] of each directory of a branch, and the hard links that did not
/// count (another link to the same file was found first).
#[derive(Debug, Default)]
pub struct UsageMap {
    pub dirs: HashMap<NodeId, Usage>,
    pub repeats: HashSet<(NodeId, usize)>,
}

pub struct Tree {
    nodes: Vec<DirNode>,
    /// Tree of an archive: everything is already read and nothing is reread
    /// from disk.
    is_virtual: bool,
    /// Shows hidden directories (name starting with a dot). Only affects what
    /// is displayed; everything logged is still kept here.
    pub show_hidden: bool,
    /// Reads directories from elsewhere than the local disk.
    lister: Option<std::sync::Arc<dyn Lister>>,
    /// Goes up whenever what was read changes (to recompute only then).
    version: u64,
    /// Goes up when folders come or go (a read, a release), not when a file
    /// is tagged: what a search over the folders depends on.
    shape: u64,
    /// Directories read in the background, on a cloud mount.
    reads: Option<Reads>,
    /// In tests, a folder of the disk behaves as a cloud mount.
    always_slow: bool,
    /// The mounts of the system, read at most once every [`MOUNTS_FRESH`].
    mounts: RefCell<Mounts>,
}

/// How long a reading of the system's mounts is trusted. A log limited to
/// one disk asks for the mount of every folder it reads; reading the list
/// each time (`/proc/self/mounts`) made that log three times slower. A
/// disk mounted meanwhile counts from the next reading.
const MOUNTS_FRESH: Duration = Duration::from_secs(2);

#[derive(Default)]
struct Mounts {
    read: Option<(Instant, Vec<platform::Mount>)>,
    /// How many times the list was read, for the tests.
    #[cfg(test)]
    reads: usize,
}

/// What one read brought.
type Read = (NodeId, std::io::Result<(Vec<DirName>, Vec<FileEntry>)>);

/// How many directories are read at once. rclone paces the requests itself.
const READERS: usize = 4;

/// Directories waiting to be read: the last one goes first.
#[derive(Default)]
struct ReadQueue {
    waiting: Vec<(NodeId, PathBuf)>,
    closed: bool,
}

/// Threads reading directories through the mount, so that a slow service
/// never holds the screen up. One stuck on a hung mount is left behind.
struct Reads {
    queue: Arc<(Mutex<ReadQueue>, Condvar)>,
    results: mpsc::Receiver<Read>,
    /// Asked for and not arrived yet.
    pending: HashSet<NodeId>,
}

impl Reads {
    fn start() -> Self {
        let queue: Arc<(Mutex<ReadQueue>, Condvar)> = Arc::default();
        let (tx, results) = mpsc::channel();
        for _ in 0..READERS {
            let (queue, tx) = (queue.clone(), tx.clone());
            std::thread::spawn(move || {
                while let Some((id, path)) = next_read(&queue) {
                    if tx.send((id, read_dir_entries(&path))).is_err() {
                        return;
                    }
                }
            });
        }
        Reads {
            queue,
            results,
            pending: HashSet::new(),
        }
    }

    /// Puts `id` at the front, asking for it if nobody has.
    fn ask(&mut self, id: NodeId, path: PathBuf) {
        self.pending.insert(id);
        let (queue, ready) = &*self.queue;
        let mut queue = queue.lock().unwrap_or_else(|e| e.into_inner());
        queue.waiting.retain(|(n, _)| *n != id);
        queue.waiting.push((id, path));
        ready.notify_one();
    }
}

impl Drop for Reads {
    fn drop(&mut self) {
        let (queue, ready) = &*self.queue;
        queue.lock().unwrap_or_else(|e| e.into_inner()).closed = true;
        ready.notify_all();
    }
}

/// The next directory to read; `None` once the tree is gone.
fn next_read(queue: &(Mutex<ReadQueue>, Condvar)) -> Option<(NodeId, PathBuf)> {
    let (queue, ready) = queue;
    let mut queue = queue.lock().unwrap_or_else(|e| e.into_inner());
    loop {
        if queue.closed {
            return None;
        }
        if let Some(next) = queue.waiting.pop() {
            return Some(next);
        }
        queue = ready.wait(queue).unwrap_or_else(|e| e.into_inner());
    }
}

/// At most this many threads read a branch of the local disk. Measured on
/// 8 cores and an SSD (docs/plans/tree-reads.md): 8 read `/` 3.3 times
/// faster than one directory at a time, and 16 were slower than 8.
const LOCAL_READERS_MAX: usize = 8;

/// One directory read by [`LocalReads`]: `None` when it is on another disk
/// than the one the job keeps to, and was left unread.
type LocalRead = (
    NodeId,
    Option<std::io::Result<(Vec<DirName>, Vec<FileEntry>)>>,
);

/// Threads reading the directories of one [`LogJob`] on the local disk.
/// They only read: what they bring is put in the tree by the thread that
/// runs the job, so the tree is never changed from two places. Dropping the
/// job stops them; one stuck on a hung disk is left behind, as in [`Reads`].
struct LocalReads {
    queue: Arc<(Mutex<ReadQueue>, Condvar)>,
    results: mpsc::Receiver<LocalRead>,
    /// Asked for and not back yet.
    out: usize,
}

impl LocalReads {
    /// `device`: the disk the job keeps to, if any.
    fn start(device: Option<u64>) -> Self {
        let queue: Arc<(Mutex<ReadQueue>, Condvar)> = Arc::default();
        let (tx, results) = mpsc::channel();
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        for _ in 0..threads.min(LOCAL_READERS_MAX) {
            let (queue, tx) = (queue.clone(), tx.clone());
            std::thread::spawn(move || {
                while let Some((id, path)) = next_read(&queue) {
                    let read = (!on_other_disk(&path, device)).then(|| read_dir_entries(&path));
                    if tx.send((id, read)).is_err() {
                        return;
                    }
                }
            });
        }
        LocalReads {
            queue,
            results,
            out: 0,
        }
    }

    fn ask(&mut self, id: NodeId, path: PathBuf) {
        self.out += 1;
        let (queue, ready) = &*self.queue;
        queue
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .waiting
            .push((id, path));
        ready.notify_one();
    }
}

impl Drop for LocalReads {
    fn drop(&mut self) {
        let (queue, ready) = &*self.queue;
        queue.lock().unwrap_or_else(|e| e.into_inner()).closed = true;
        ready.notify_all();
    }
}

/// Whether the directory `path` is on another disk than `device`. One that
/// cannot be asked counts as the same, as [`Tree::device`] has it.
fn on_other_disk(path: &Path, device: Option<u64>) -> bool {
    let Some(device) = device else { return false };
    fs::symlink_metadata(path).is_ok_and(|m| platform::device(path, &m) != device)
}

/// Reading of a whole branch done in small steps, so the interface can
/// show progress and the user can cancel.
pub struct LogJob {
    stack: Vec<NodeId>,
    /// Besides reading, expands the nodes in the tree (`*` key).
    expand: bool,
    /// Directories processed so far.
    pub dirs: u64,
    /// Only directories on this device (the Usage view: one disk).
    device: Option<u64>,
    /// Also reads again the directories already read (see [`LogJob::again`]).
    again: bool,
    /// The threads reading on the local disk, started by the first step.
    readers: Option<LocalReads>,
    /// The directory asked for last, for the progress.
    last: Option<NodeId>,
}

impl LogJob {
    pub fn new(root: NodeId, expand: bool) -> Self {
        LogJob {
            stack: vec![root],
            expand,
            dirs: 0,
            device: None,
            again: false,
            readers: None,
            last: None,
        }
    }

    /// Logs the branch without going into other file systems mounted
    /// inside it (`device`: the one of `root`).
    pub fn one_disk(root: NodeId, device: Option<u64>) -> Self {
        LogJob {
            device,
            ..LogJob::new(root, false)
        }
    }

    /// Reads again the directories of the branch that were read before,
    /// so that what another program changed since shows: a branch logged
    /// an hour ago still has the folders it had then. What is tagged stays.
    pub fn again(self) -> Self {
        LogJob {
            again: true,
            ..self
        }
    }

    pub fn is_done(&self) -> bool {
        self.stack.is_empty() && self.out() == 0
    }

    /// Directories being read by the threads.
    fn out(&self) -> usize {
        self.readers.as_ref().map_or(0, |r| r.out)
    }

    /// Also expands what it reads (`*`).
    pub fn expands(&self) -> bool {
        self.expand
    }

    /// The directory that will be read next, or the one asked for last.
    pub fn next(&self) -> Option<NodeId> {
        self.stack.last().copied().or(self.last)
    }

    /// Directories known so far that are still to be read, counting those
    /// being read.
    pub fn waiting(&self) -> usize {
        self.stack.len() + self.out()
    }
}

impl Tree {
    /// Creates the tree with `root` already logged and expanded.
    pub fn new(root: PathBuf) -> Self {
        let mut tree = Tree::empty(root);
        tree.expand(ROOT);
        tree
    }

    /// A tree whose directories `lister` reads (a remote machine), with
    /// `root` already logged and expanded.
    pub fn with_lister(root: PathBuf, lister: std::sync::Arc<dyn Lister>) -> Self {
        let mut tree = Tree::empty(root);
        tree.lister = Some(lister);
        tree.expand(ROOT);
        tree
    }

    fn empty(root: PathBuf) -> Self {
        Tree {
            nodes: vec![DirNode {
                name: root.into_os_string(),
                parent: None,
                children: Vec::new(),
                files: Vec::new(),
                expanded: false,
                scanned: false,
                error: None,
                hidden: false,
            }],
            is_virtual: false,
            show_hidden: true,
            lister: None,
            version: 0,
            shape: 0,
            reads: None,
            always_slow: false,
            mounts: RefCell::default(),
        }
    }

    /// A tree of `root` that reads in the background, as on a cloud mount.
    #[cfg(test)]
    pub fn slow(root: PathBuf) -> Self {
        let mut tree = Tree::empty(root);
        tree.always_slow = true;
        tree.expand(ROOT);
        tree
    }

    /// Each read here goes through a network: a folder mounted by rclone, an
    /// SMB share (see [`platform::Mount::reads_slowly`]).
    pub fn reads_slowly(&self, path: &Path) -> bool {
        self.always_slow || (self.lister.is_none() && !self.is_virtual && self.on_slow_mount(path))
    }

    /// Whether the mount that holds `path` reads slowly, from the list of
    /// mounts read in the last [`MOUNTS_FRESH`].
    fn on_slow_mount(&self, path: &Path) -> bool {
        let mut mounts = self.mounts.borrow_mut();
        let fresh = matches!(&mounts.read, Some((at, _)) if at.elapsed() < MOUNTS_FRESH);
        if !fresh {
            mounts.read = Some((Instant::now(), platform::mounts()));
            #[cfg(test)]
            {
                mounts.reads += 1;
            }
        }
        let list = mounts.read.as_ref().map_or(&[][..], |(_, list)| list);
        crate::info::mount_in(list, path).is_some_and(|m| m.reads_slowly())
    }

    /// Asks for `id` to be read in the background, first of all.
    fn ask_read(&mut self, id: NodeId) {
        let path = self.path(id);
        self.reads.get_or_insert_with(Reads::start).ask(id, path);
    }

    /// Logs `id` because the user went to it (a typed path, a bookmark): at
    /// once on a local disk, in the background where reading is slow.
    pub fn touch(&mut self, id: NodeId) {
        if self.nodes[id].scanned {
            return;
        }
        if self.reads_slowly(&self.path(id)) {
            self.ask_read(id);
        } else {
            self.scan(id);
        }
    }

    /// Rereads `id`, already logged, as [`Tree::rescan`] does: at once on a
    /// local disk; where reading is slow, in the background, and what is in
    /// the tree stays until the answer arrives ([`Tree::apply_reads`]).
    /// Says whether it was left for the background.
    pub fn reread(&mut self, id: NodeId) -> bool {
        if !self.nodes[id].scanned || self.is_virtual {
            return false;
        }
        if self.reads_slowly(&self.path(id)) {
            self.ask_read(id);
            true
        } else {
            self.rescan(id);
            false
        }
    }

    /// `id` was asked for and has not arrived yet.
    pub fn is_reading(&self, id: NodeId) -> bool {
        self.reads.as_ref().is_some_and(|r| r.pending.contains(&id))
    }

    /// Something is still being read in the background.
    pub fn reading(&self) -> bool {
        self.reads.as_ref().is_some_and(|r| !r.pending.is_empty())
    }

    /// Puts in the tree what was read in the background, saying whether
    /// anything arrived.
    pub fn apply_reads(&mut self) -> bool {
        let Some(reads) = &mut self.reads else {
            return false;
        };
        let arrived: Vec<Read> = reads.results.try_iter().collect();
        for (id, _) in &arrived {
            reads.pending.remove(id);
        }
        let any = !arrived.is_empty();
        for (id, result) in arrived {
            self.version += 1;
            self.shape += 1;
            match result {
                Ok((dirs, files)) => self.apply(id, dirs, files),
                // A folder read before and gone now shows nothing of what
                // it had, as after a `rescan`.
                Err(e) => {
                    let node = &mut self.nodes[id];
                    node.error = Some(e.to_string());
                    node.files.clear();
                    node.children.clear();
                }
            }
            self.nodes[id].scanned = true;
        }
        any
    }

    /// Everything in the branch of `id` has been read.
    pub fn branch_read(&self, id: NodeId) -> bool {
        self.subtree(id).iter().all(|&n| self.nodes[n].scanned)
    }

    /// Reads `path` from the disk, or through the lister.
    fn read(&self, path: &Path) -> std::io::Result<(Vec<DirName>, Vec<FileEntry>)> {
        match &self.lister {
            Some(lister) => {
                let (mut dirs, mut files) = lister.list(path)?;
                dirs.sort_by_key(|(name, _)| sort_key(name));
                files.sort_by_key(|f| sort_key(&f.name));
                Ok((dirs, files))
            }
            None => read_dir_entries(path),
        }
    }

    /// Virtual tree from a listing: paths relative to `root`
    /// and, for each one, the file (`Some`) or a directory (`None`).
    /// Directories that only appear on a file's path are created.
    pub fn from_listing(root: PathBuf, listing: Vec<(PathBuf, Option<FileEntry>)>) -> Self {
        let mut tree = Tree::empty(root);
        tree.is_virtual = true;
        tree.nodes[ROOT].expanded = true;
        tree.nodes[ROOT].scanned = true;
        // A map, so that a hostile folder with a million subfolders is not
        // searched from the start for each one.
        let mut known: HashMap<NodeId, HashMap<OsString, NodeId>> = HashMap::new();
        for (path, file) in listing {
            let dirs = match file {
                Some(_) => path.parent().unwrap_or(Path::new("")),
                None => path.as_path(),
            };
            let mut cur = ROOT;
            for name in dirs.iter() {
                let children = known.entry(cur).or_default();
                cur = match children.get(name) {
                    Some(&c) => c,
                    None => {
                        let hidden = platform::is_hidden(name, 0);
                        let c = tree.add_node(name.to_os_string(), cur, hidden);
                        tree.nodes[c].scanned = true;
                        tree.nodes[cur].children.push(c);
                        children.insert(name.to_os_string(), c);
                        c
                    }
                };
            }
            if let Some(file) = file {
                tree.nodes[cur].files.push(file);
            }
        }
        for node in &mut tree.nodes {
            node.files.sort_by_key(|f| sort_key(&f.name));
        }
        for i in 0..tree.nodes.len() {
            let mut children = std::mem::take(&mut tree.nodes[i].children);
            children.sort_by_key(|&c| sort_key(&tree.nodes[c].name));
            tree.nodes[i].children = children;
        }
        tree
    }

    pub fn node(&self, id: NodeId) -> &DirNode {
        &self.nodes[id]
    }

    /// Whether the directory holds a `.git` (a directory, or the file of a
    /// worktree or submodule), from what was already read: never the disk.
    pub fn has_git(&self, id: NodeId) -> bool {
        let node = &self.nodes[id];
        node.children.iter().any(|&c| self.nodes[c].name == ".git")
            || node.files.iter().any(|f| f.name == ".git")
    }

    /// Full path of the directory.
    pub fn path(&self, id: NodeId) -> PathBuf {
        let mut parts = Vec::new();
        let mut cur = Some(id);
        while let Some(n) = cur {
            parts.push(&self.nodes[n].name);
            cur = self.nodes[n].parent;
        }
        parts.iter().rev().collect()
    }

    /// Reads the directory from disk, if it has not been read yet.
    pub fn scan(&mut self, id: NodeId) {
        if self.nodes[id].scanned || self.is_virtual {
            return;
        }
        let read = self.read(&self.path(id));
        self.put_read(id, read);
    }

    /// Puts in the tree what was read of `id`, not read before.
    fn put_read(&mut self, id: NodeId, read: std::io::Result<(Vec<DirName>, Vec<FileEntry>)>) {
        self.nodes[id].scanned = true;
        self.version += 1;
        self.shape += 1;
        let (dirs, files) = match read {
            Ok(r) => r,
            Err(e) => {
                self.nodes[id].error = Some(e.to_string());
                return;
            }
        };
        for (name, hidden) in dirs {
            let child = self.add_node(name, id, hidden);
            self.nodes[id].children.push(child);
        }
        self.nodes[id].files = files;
    }

    fn add_node(&mut self, name: OsString, parent: NodeId, hidden: bool) -> NodeId {
        self.nodes.push(DirNode {
            name,
            parent: Some(parent),
            children: Vec::new(),
            files: Vec::new(),
            expanded: false,
            scanned: false,
            error: None,
            hidden,
        });
        self.nodes.len() - 1
    }

    /// Rereads an already logged directory (re-log). Subdirectories that still
    /// exist keep what was already read below them; files keep their tag.
    pub fn rescan(&mut self, id: NodeId) {
        if !self.nodes[id].scanned || self.is_virtual {
            return;
        }
        let read = self.read(&self.path(id));
        self.put_reread(id, read);
    }

    /// Puts in the tree what was read again of `id`, read before.
    fn put_reread(&mut self, id: NodeId, read: std::io::Result<(Vec<DirName>, Vec<FileEntry>)>) {
        self.version += 1;
        self.shape += 1;
        let (dirs, files) = match read {
            Ok(r) => r,
            Err(e) => {
                let node = &mut self.nodes[id];
                node.error = Some(e.to_string());
                node.files.clear();
                node.children.clear();
                return;
            }
        };
        self.apply(id, dirs, files);
    }

    /// Puts what was read in a directory that has been read before.
    fn apply(&mut self, id: NodeId, dirs: Vec<DirName>, mut files: Vec<FileEntry>) {
        let tagged: HashSet<&OsString> = self.nodes[id]
            .files
            .iter()
            .filter(|f| f.tagged)
            .map(|f| &f.name)
            .collect();
        for f in &mut files {
            f.tagged = tagged.contains(&f.name);
        }

        let mut old: HashMap<OsString, NodeId> = self.nodes[id]
            .children
            .iter()
            .map(|&c| (self.nodes[c].name.clone(), c))
            .collect();
        // Those that vanished are left loose in the arena, outside the tree.
        let children = dirs
            .into_iter()
            .map(|(name, hidden)| match old.remove(&name) {
                Some(c) => {
                    self.nodes[c].hidden = hidden;
                    c
                }
                None => self.add_node(name, id, hidden),
            })
            .collect();

        let node = &mut self.nodes[id];
        node.children = children;
        node.files = files;
        node.error = None;
    }

    /// Fills the branch of `id` from a listing of all that is below it, as
    /// if each directory had been read and expanded: paths relative to `id`,
    /// with the file (`Some`) or a directory (`None`). Directories already
    /// read keep what is tagged. A name repeated in a directory counts once,
    /// a directory first, as a mount shows it.
    pub fn fill(&mut self, id: NodeId, listing: Vec<(PathBuf, Option<FileEntry>)>, expand: bool) {
        let mut found: HashMap<PathBuf, (Vec<DirName>, Vec<FileEntry>)> = HashMap::new();
        found.insert(PathBuf::new(), Default::default());
        for (path, file) in &listing {
            let mut cur = if file.is_some() {
                path.parent().unwrap_or(Path::new(""))
            } else {
                path.as_path()
            };
            let mut missing = Vec::new();
            while !found.contains_key(cur) {
                missing.push(cur);
                cur = cur.parent().unwrap_or(Path::new(""));
            }
            // From the top: each one goes in the folder above it.
            for dir in missing.into_iter().rev() {
                found.insert(dir.to_path_buf(), Default::default());
                let (Some(parent), Some(name)) = (dir.parent(), dir.file_name()) else {
                    continue;
                };
                let entry = (name.to_os_string(), platform::is_hidden(name, 0));
                found.entry(parent.to_path_buf()).or_default().0.push(entry);
            }
        }
        let mut seen = HashSet::new();
        for (path, file) in listing {
            let Some(file) = file else { continue };
            if found.contains_key(&path) || !seen.insert(path.clone()) {
                continue;
            }
            let parent = path.parent().unwrap_or(Path::new(""));
            found.entry(parent.to_path_buf()).or_default().1.push(file);
        }
        let mut stack = vec![(id, PathBuf::new())];
        while let Some((n, rel)) = stack.pop() {
            let (mut dirs, mut files) = found.remove(&rel).unwrap_or_default();
            dirs.sort_by_key(|(name, _)| sort_key(name));
            files.sort_by_key(|f| sort_key(&f.name));
            self.version += 1;
            self.shape += 1;
            self.apply(n, dirs, files);
            let node = &mut self.nodes[n];
            node.scanned = true;
            node.expanded |= expand;
            for i in 0..self.nodes[n].children.len() {
                let child = self.nodes[n].children[i];
                stack.push((child, rel.join(&self.nodes[child].name)));
            }
        }
    }

    /// Node of directory `path`, if it is in the tree.
    pub fn find(&self, path: &Path) -> Option<NodeId> {
        let rel = path.strip_prefix(&self.nodes[ROOT].name).ok()?;
        let mut cur = ROOT;
        for comp in rel.components() {
            let name = comp.as_os_str();
            cur = *self.nodes[cur]
                .children
                .iter()
                .find(|&&c| self.nodes[c].name == name)?;
        }
        Some(cur)
    }

    pub fn file_mut(&mut self, dir: NodeId, idx: usize) -> &mut FileEntry {
        self.version += 1;
        &mut self.nodes[dir].files[idx]
    }

    /// Logs a node, if it was not yet, and expands it. Its subdirectories
    /// are not logged: what is below them is read when they are expanded.
    pub fn expand(&mut self, id: NodeId) {
        self.nodes[id].expanded = true;
        if self.reads_slowly(&self.path(id)) {
            if !self.nodes[id].scanned && !self.is_reading(id) {
                self.ask_read(id);
            }
        } else {
            self.scan(id);
        }
    }

    pub fn collapse(&mut self, id: NodeId) {
        self.nodes[id].expanded = false;
    }

    /// Releases (unlogs) the branch of `id`, as `-` in ZTreeWin: what was
    /// read in it, `id` included, is dropped, and `id` is left not logged.
    /// Returns how many tags were lost. A virtual tree cannot be read
    /// again: there it only collapses.
    pub fn release(&mut self, id: NodeId) -> usize {
        self.nodes[id].expanded = false;
        if self.is_virtual {
            return 0;
        }
        self.version += 1;
        self.shape += 1;
        let mut lost = 0;
        // The nodes below are left loose in the arena, emptied.
        for n in self.subtree(id) {
            let node = &mut self.nodes[n];
            lost += node.files.iter().filter(|f| f.tagged).count();
            node.files = Vec::new();
            node.children = Vec::new();
            node.scanned = false;
            node.expanded = false;
            node.error = None;
        }
        lost
    }

    /// Expands the whole branch below `id` at once.
    #[cfg(test)]
    pub fn expand_all(&mut self, id: NodeId) {
        let mut job = LogJob::new(id, true);
        self.run_job(&mut job, Duration::MAX);
    }

    /// Advances a [`LogJob`] until it finishes or exceeds `budget`. One read
    /// per step, so that a slow disk (a cloud mount) still gets its progress
    /// drawn and Esc seen: `expand` would read all the children at once, and
    /// here they come next anyway.
    ///
    /// On the local disk, threads read ([`LocalReads`]) and this thread only
    /// puts what they bring in the tree: at least one directory a call, then
    /// as many as arrive within `budget`. A remote machine, an archive and a
    /// slow mount are read here, one directory at a time.
    pub fn run_job(&mut self, job: &mut LogJob, budget: Duration) {
        if self.lister.is_some() || self.is_virtual {
            return self.run_job_here(job, budget);
        }
        let start = Instant::now();
        let mut done = false;
        loop {
            while let Some(n) = job.stack.pop() {
                let scanned = self.nodes[n].scanned;
                if scanned && !job.again {
                    // Nothing to read; its children may still be unread.
                    if job.device.is_none() || self.device(n).is_none_or(|d| Some(d) == job.device)
                    {
                        self.log_children(job, n, false);
                        done = true;
                    }
                    continue;
                }
                let path = self.path(n);
                if self.reads_slowly(&path) {
                    if scanned {
                        self.rescan(n);
                    } else {
                        self.scan(n);
                    }
                    self.log_children(job, n, false);
                    if start.elapsed() >= budget {
                        return;
                    }
                    done = true;
                    continue;
                }
                job.last = Some(n);
                let device = job.device;
                job.readers
                    .get_or_insert_with(|| LocalReads::start(device))
                    .ask(n, path);
            }
            let Some(readers) = &mut job.readers else {
                return;
            };
            if readers.out == 0 {
                return;
            }
            let got = if done {
                let left = budget.saturating_sub(start.elapsed());
                if left.is_zero() {
                    return;
                }
                readers
                    .results
                    .recv_timeout(left)
                    .map_err(|e| e == mpsc::RecvTimeoutError::Disconnected)
            } else {
                readers.results.recv().map_err(|_| true)
            };
            let (n, read) = match got {
                Ok(got) => got,
                // The threads are gone: nothing more will come.
                Err(true) => {
                    readers.out = 0;
                    return;
                }
                Err(false) => return,
            };
            readers.out -= 1;
            // On another disk: left unread, and not counted.
            let Some(read) = read else { continue };
            if self.nodes[n].scanned {
                self.put_reread(n, read);
            } else {
                self.put_read(n, read);
            }
            self.log_children(job, n, false);
            done = true;
            if start.elapsed() >= budget {
                return;
            }
        }
    }

    /// [`Tree::run_job`] one directory at a time, on this thread.
    fn run_job_here(&mut self, job: &mut LogJob, budget: Duration) {
        let start = Instant::now();
        while let Some(n) = job.stack.pop() {
            if job.again && self.nodes[n].scanned {
                self.rescan(n);
            } else {
                self.scan(n);
            }
            self.log_children(job, n, true);
            if start.elapsed() >= budget {
                break;
            }
        }
    }

    /// `n` is read: counts it, expands it if the job does, and puts its
    /// children on the job's stack; `filter` leaves out those on another
    /// disk (the threads find that out themselves).
    fn log_children(&mut self, job: &mut LogJob, n: NodeId, filter: bool) {
        if job.expand {
            self.nodes[n].expanded = true;
        }
        job.dirs += 1;
        // Reverse order so children are visited alphabetically.
        let children = self.nodes[n].children.iter().rev().copied();
        match job.device {
            Some(dev) if filter => {
                let same: Vec<NodeId> = children
                    .filter(|&c| self.device(c).is_none_or(|d| d == dev))
                    .collect();
                job.stack.extend(same);
            }
            _ => job.stack.extend(children),
        }
    }

    /// How many nodes there are, counting the ones a release left loose.
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// Changes whenever something read changes: a directory read again, a
    /// file tagged.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Changes when folders come or go (a directory read or read again, a
    /// branch released), and not when a file is tagged.
    pub fn shape(&self) -> u64 {
        self.shape
    }

    /// Device (file system) of a directory on the local disk; `None` for
    /// archives, remote machines and cloud mounts (there, asking is one more
    /// request), or when it cannot be read.
    pub fn device(&self, id: NodeId) -> Option<u64> {
        if self.reads_slowly(&self.path(id)) {
            return None;
        }
        self.device_here(id)
    }

    fn device_here(&self, id: NodeId) -> Option<u64> {
        if self.lister.is_some() || self.is_virtual {
            return None;
        }
        let path = self.path(id);
        let meta = fs::symlink_metadata(&path).ok()?;
        Some(platform::device(&path, &meta))
    }

    /// What the branch of `root` takes, for the Usage view: every file
    /// counts, hidden or not; a hard link only once (the first found takes
    /// the space, the others are in `repeats`); and directories on another
    /// file system are marked and left out of the totals above them.
    /// `devices` keeps the device of each directory between calls.
    pub fn usage(&self, root: NodeId, devices: &mut HashMap<NodeId, Option<u64>>) -> UsageMap {
        let slow = self.reads_slowly(&self.path(root));
        let mut device = |id| {
            if slow {
                return None;
            }
            *devices.entry(id).or_insert_with(|| self.device_here(id))
        };
        let root_dev = device(root);
        let mut map = UsageMap::default();
        // Pre-order, stopping at other file systems.
        let mut order = Vec::new();
        let mut stack = vec![root];
        while let Some(n) = stack.pop() {
            order.push(n);
            for &c in self.nodes[n].children.iter().rev() {
                let other = root_dev.is_some() && device(c).is_some_and(|d| Some(d) != root_dev);
                if other {
                    let u = map.dirs.entry(c).or_default();
                    u.other_disk = true;
                } else {
                    stack.push(c);
                }
            }
        }
        let mut seen = HashSet::new();
        for &id in &order {
            for (i, f) in self.nodes[id].files.iter().enumerate() {
                if let Some(ino) = f.link
                    && !seen.insert(ino)
                {
                    map.repeats.insert((id, i));
                }
            }
        }
        for &id in order.iter().rev() {
            let node = &self.nodes[id];
            let mut u = Usage {
                incomplete: !node.scanned,
                ..Usage::default()
            };
            for (i, f) in node.files.iter().enumerate() {
                u.files += 1;
                u.tagged += u64::from(f.tagged);
                if !map.repeats.contains(&(id, i)) {
                    u.disk += f.disk;
                    u.apparent += f.size;
                    if f.tagged {
                        u.tagged_disk += f.disk;
                        u.tagged_apparent += f.size;
                    }
                }
            }
            for c in &node.children {
                let Some(cu) = map.dirs.get(c) else { continue };
                if cu.other_disk {
                    continue;
                }
                u.disk += cu.disk;
                u.apparent += cu.apparent;
                u.files += cu.files;
                u.tagged += cu.tagged;
                u.tagged_disk += cu.tagged_disk;
                u.tagged_apparent += cu.tagged_apparent;
                u.incomplete |= cu.incomplete || self.nodes[*c].error.is_some();
            }
            map.dirs.insert(id, u);
        }
        map
    }

    /// `id` and all its descendants already created, in pre-order.
    pub fn subtree(&self, id: NodeId) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut stack = vec![id];
        while let Some(n) = stack.pop() {
            out.push(n);
            stack.extend(self.nodes[n].children.iter().rev().copied());
        }
        out
    }

    /// Expands the ancestors of `id` so it shows up in the tree.
    pub fn reveal(&mut self, id: NodeId) {
        let mut cur = self.nodes[id].parent;
        while let Some(n) = cur {
            self.nodes[n].expanded = true;
            cur = self.nodes[n].parent;
        }
    }

    pub fn has_children(&self, id: NodeId) -> bool {
        !self.nodes[id].children.is_empty()
    }

    /// Visible rows, in order, honoring collapsed nodes.
    pub fn visible_rows(&self) -> Vec<VisibleRow> {
        let mut rows = vec![VisibleRow {
            id: ROOT,
            prefix: String::new(),
        }];
        if self.nodes[ROOT].expanded {
            self.push_children(ROOT, "", &mut rows);
        }
        rows
    }

    /// Displayed subdirectories (without the hidden ones, if applicable).
    fn visible_children(&self, id: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        self.nodes[id]
            .children
            .iter()
            .copied()
            .filter(|&c| self.show_hidden || !self.nodes[c].hidden)
    }

    /// Like `subtree`, but without entering hidden directories (unless
    /// they are displayed). `id` itself is always included.
    pub fn visible_subtree(&self, id: NodeId) -> Vec<NodeId> {
        let mut out = Vec::new();
        let mut stack = vec![id];
        while let Some(n) = stack.pop() {
            out.push(n);
            let children: Vec<NodeId> = self.visible_children(n).collect();
            stack.extend(children.into_iter().rev());
        }
        out
    }

    fn push_children(&self, id: NodeId, indent: &str, rows: &mut Vec<VisibleRow>) {
        let children: Vec<NodeId> = self.visible_children(id).collect();
        for (i, &child) in children.iter().enumerate() {
            let last = i + 1 == children.len();
            // Not logged: whether it has subdirectories is not known.
            let mark = if !self.nodes[child].scanned {
                '?'
            } else if !self.nodes[child].expanded && self.visible_children(child).next().is_some() {
                '+'
            } else {
                '─'
            };
            let connector = format!("{}─{mark}", if last { '└' } else { '├' });
            rows.push(VisibleRow {
                id: child,
                prefix: format!("{indent}{connector}"),
            });
            if self.nodes[child].expanded {
                let next = format!("{indent}{}", if last { "   " } else { "│  " });
                self.push_children(child, &next, rows);
            }
        }
    }

    /// For each directory (by `NodeId`), how many files and how many bytes
    /// it has: only in it, or in the whole branch (`branch`). Counts only the
    /// tagged ones with `tagged_only`, and honors `show_hidden`. Done in a
    /// single bottom-up pass, so it works even on huge trees.
    pub fn dir_totals(&self, branch: bool, tagged_only: bool) -> Vec<(u64, u64)> {
        let mut totals = vec![(0u64, 0u64); self.nodes.len()];
        let order = self.visible_subtree(ROOT);
        for &id in order.iter().rev() {
            let node = &self.nodes[id];
            for f in &node.files {
                if (tagged_only && !f.tagged) || (!self.show_hidden && f.is_hidden()) {
                    continue;
                }
                totals[id].0 += 1;
                totals[id].1 += f.size;
            }
            if branch {
                let children: Vec<NodeId> = self.visible_children(id).collect();
                for c in children {
                    totals[id].0 += totals[c].0;
                    totals[id].1 += totals[c].1;
                }
            }
        }
        totals
    }

    /// Totals of everything logged so far.
    pub fn logged_totals(&self) -> Totals {
        let mut t = Totals::default();
        for n in self.subtree(ROOT).into_iter().map(|id| &self.nodes[id]) {
            if !n.scanned {
                continue;
            }
            t.dirs += 1;
            t.files += n.files.len() as u64;
            t.bytes += n.files.iter().map(|f| f.size).sum::<u64>();
        }
        t
    }
}

/// Subdirectory found on disk: name and whether it is hidden.
pub(crate) type DirName = (OsString, bool);

/// Reads a directory and returns (subdirectories, files), both sorted.
/// Symlinks are never followed: they appear as files.
pub(crate) fn read_dir_entries(path: &Path) -> std::io::Result<(Vec<DirName>, Vec<FileEntry>)> {
    let mut dirs = Vec::new();
    let mut files = Vec::new();

    for entry in fs::read_dir(path)? {
        let Ok(entry) = entry else { continue };
        let name = entry.file_name();
        let Ok(meta) = entry.metadata() else {
            // Entry that vanished or without stat permission: shown anyway.
            files.push(FileEntry {
                name,
                size: 0,
                disk: 0,
                link: None,
                modified: None,
                mode: 0,
                kind: FileKind::Other,
                tagged: false,
            });
            continue;
        };
        let ft = meta.file_type();
        if ft.is_dir() {
            let hidden = platform::is_hidden(&name, platform::mode(&meta));
            dirs.push((name, hidden));
            continue;
        }
        let kind = if ft.is_symlink() {
            FileKind::Symlink
        } else if ft.is_file() {
            FileKind::File
        } else {
            FileKind::Other
        };
        files.push(FileEntry {
            name,
            size: meta.len(),
            disk: platform::disk_usage(&meta),
            link: platform::hard_link(&meta),
            modified: meta.modified().ok(),
            mode: platform::mode(&meta),
            kind,
            tagged: false,
        });
    }

    dirs.sort_by_key(|(name, _)| sort_key(name));
    files.sort_by_key(|f| sort_key(&f.name));
    Ok((dirs, files))
}

fn sort_key(name: &OsString) -> String {
    name.to_string_lossy().to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{create_dir_all, write};

    fn sample() -> (tempfile::TempDir, Tree) {
        let tmp = crate::testing::tempdir();
        let p = tmp.path();
        create_dir_all(p.join("b/deep/deeper")).unwrap();
        create_dir_all(p.join("a")).unwrap();
        write(p.join("z.txt"), "12345").unwrap();
        write(p.join("A.txt"), "1").unwrap();
        write(p.join("b/inside"), "xyz").unwrap();
        let tree = Tree::new(p.to_path_buf());
        (tmp, tree)
    }

    fn names(tree: &Tree, ids: &[NodeId]) -> Vec<String> {
        ids.iter()
            .map(|&i| tree.node(i).name.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn logs_root_sorted() {
        let (_tmp, tree) = sample();
        let root = tree.node(ROOT);
        assert_eq!(names(&tree, &root.children), ["a", "b"]);
        let files: Vec<_> = root
            .files
            .iter()
            .map(|f| f.name.to_str().unwrap())
            .collect();
        assert_eq!(files, ["A.txt", "z.txt"]);
    }

    fn prefixes(tree: &Tree) -> Vec<String> {
        tree.visible_rows().into_iter().map(|r| r.prefix).collect()
    }

    #[test]
    fn expanding_reads_the_folder_and_not_the_ones_below() {
        let (_tmp, tree) = sample();
        assert!(tree.node(ROOT).scanned && tree.node(ROOT).expanded);
        for &child in &tree.node(ROOT).children {
            let node = tree.node(child);
            assert!(!node.scanned, "{:?} not logged", node.name);
            assert!(node.files.is_empty() && node.children.is_empty());
        }
    }

    #[test]
    fn release_unlogs_the_folder_too() {
        let (_tmp, mut tree) = sample();
        tree.expand_all(ROOT);
        let b = tree.node(ROOT).children[1];
        let deep = tree.node(b).children[0];
        tree.file_mut(b, 0).tagged = true;
        tree.file_mut(ROOT, 0).tagged = true;

        assert_eq!(tree.release(b), 1);
        let node = tree.node(b);
        assert!(!node.scanned && !node.expanded, "not read again");
        assert!(node.files.is_empty() && node.children.is_empty());
        assert!(
            tree.node(deep).files.is_empty(),
            "the old nodes are emptied"
        );
        assert!(tree.node(ROOT).files[0].tagged, "outside the branch");
        assert_eq!(prefixes(&tree), ["", "├──", "└─?"]);

        // + logs it again.
        tree.expand(b);
        assert_eq!(tree.node(b).files[0].name, "inside");
        assert_eq!(prefixes(&tree), ["", "├──", "└──", "   └─?"]);
    }

    #[test]
    fn path_is_rebuilt_from_parents() {
        let (tmp, mut tree) = sample();
        let b = tree.node(ROOT).children[1];
        tree.expand(b);
        let deep = tree.node(b).children[0];
        assert_eq!(tree.path(deep), tmp.path().join("b/deep"));
    }

    #[test]
    fn a_listing_with_a_huge_folder_does_not_search_it_for_each_child() {
        // Searching the children one by one would take minutes here.
        let count = 200_000;
        let listing = (0..count)
            .map(|i| (PathBuf::from(format!("top/d{i}")), None))
            .collect();
        let tree = Tree::from_listing(PathBuf::from("/x.tar"), listing);
        let top = tree.node(ROOT).children[0];
        assert_eq!(tree.node(top).children.len(), count);
    }

    #[test]
    fn visible_rows_follow_expansion() {
        let (_tmp, mut tree) = sample();
        // "a" and "b" not logged: nothing is known of what is below them.
        assert_eq!(prefixes(&tree), ["", "├─?", "└─?"]);

        let b = tree.node(ROOT).children[1];
        tree.expand(b);
        assert_eq!(prefixes(&tree), ["", "├─?", "└──", "   └─?"]);

        tree.expand_all(ROOT);
        assert_eq!(prefixes(&tree), ["", "├──", "└──", "   └──", "      └──"]);

        // Logged and collapsed, with subdirectories: "+".
        tree.collapse(b);
        assert_eq!(prefixes(&tree), ["", "├──", "└─+"]);

        tree.collapse(ROOT);
        assert_eq!(tree.visible_rows().len(), 1);
    }

    #[test]
    fn totals_count_only_logged_dirs() {
        let (_tmp, mut tree) = sample();
        // The root only: its subdirectories are not logged.
        assert_eq!(
            tree.logged_totals(),
            Totals {
                dirs: 1,
                files: 2,
                bytes: 6
            }
        );
        tree.expand_all(ROOT);
        assert_eq!(tree.logged_totals().dirs, 5);
    }

    #[test]
    fn a_listing_fills_a_branch_as_reading_it_would() {
        let (_tmp, mut tree) = sample();
        let sub = tree.find(&tree.path(ROOT).join("b")).unwrap();
        tree.scan(sub);
        tree.nodes[sub].files[0].tagged = true;
        let tagged = tree.nodes[sub].files[0].name.clone();
        let file = |name: &str| FileEntry {
            name: name.into(),
            size: 7,
            disk: 7,
            link: None,
            modified: None,
            mode: 0o100664,
            kind: FileKind::File,
            tagged: false,
        };
        let listing = vec![
            (PathBuf::from(&tagged), Some(file(tagged.to_str().unwrap()))),
            (PathBuf::from("zeta/deep/z.txt"), Some(file("z.txt"))),
            (PathBuf::from("zeta/deep/z.txt"), Some(file("z.txt"))),
            (PathBuf::from("Alpha"), None),
            (PathBuf::from("Alpha"), Some(file("Alpha"))),
        ];
        tree.fill(sub, listing, true);
        let names = |tree: &Tree, id: NodeId| -> Vec<String> {
            tree.nodes[id]
                .children
                .iter()
                .map(|&c| tree.nodes[c].name.to_string_lossy().into_owned())
                .collect()
        };
        assert_eq!(names(&tree, sub), ["Alpha", "zeta"]);
        let node = &tree.nodes[sub];
        assert!(node.scanned && node.expanded);
        assert_eq!(node.files.len(), 1, "a folder's name is not a file too");
        assert!(node.files[0].tagged, "what was tagged stays tagged");
        let deep = tree.find(&tree.path(sub).join("zeta/deep")).unwrap();
        assert!(tree.nodes[deep].expanded);
        assert_eq!(
            tree.nodes[deep].files.len(),
            1,
            "a repeated name counts once"
        );
    }

    #[test]
    fn expanding_a_branch_reads_one_directory_per_step() {
        let tmp = crate::testing::tempdir();
        for top in ["a", "b", "c"] {
            for sub in ["x", "y", "z"] {
                fs::create_dir_all(tmp.path().join(top).join(sub)).unwrap();
            }
        }
        let mut tree = Tree::new(tmp.path().to_path_buf());
        let mut job = LogJob::new(ROOT, true);
        let mut read = tree.logged_totals().dirs;
        while !job.is_done() {
            tree.run_job(&mut job, Duration::ZERO);
            let now = tree.logged_totals().dirs;
            assert!(now - read <= 1, "{} directories in one step", now - read);
            read = now;
        }
        assert_eq!(read, 13);
        assert_eq!(tree.visible_rows().len(), 13, "all of it expanded");
    }

    #[test]
    fn log_job_can_run_in_slices() {
        let (_tmp, mut tree) = sample();
        let mut job = LogJob::new(ROOT, false);
        // Zero budget: processes one directory per call.
        let mut calls = 0;
        while !job.is_done() {
            tree.run_job(&mut job, Duration::ZERO);
            calls += 1;
        }
        assert_eq!(calls, 5);
        assert_eq!(job.dirs, 5);
        assert_eq!(tree.logged_totals().dirs, 5);
        // Only read, did not expand.
        assert_eq!(tree.visible_rows().len(), 3);
    }

    #[test]
    fn a_log_on_one_disk_reads_the_mounts_once() {
        let tmp = crate::testing::tempdir();
        for i in 0..40 {
            create_dir_all(tmp.path().join(format!("d{i}/inner"))).unwrap();
        }
        let mut tree = Tree::new(tmp.path().to_path_buf());
        let mut job = LogJob::one_disk(ROOT, tree.device_here(ROOT));
        tree.run_job(&mut job, Duration::MAX);
        assert_eq!(job.dirs, 81);
        assert_eq!(tree.mounts.borrow().reads, 1);
    }

    #[test]
    fn the_mounts_are_read_again_once_stale() {
        let (tmp, tree) = sample();
        assert!(!tree.reads_slowly(tmp.path()));
        let reads = tree.mounts.borrow().reads;
        assert!(!tree.reads_slowly(tmp.path()));
        assert_eq!(tree.mounts.borrow().reads, reads);
        if let Some((at, _)) = &mut tree.mounts.borrow_mut().read {
            *at = Instant::now().checked_sub(MOUNTS_FRESH * 2).unwrap_or(*at);
        }
        assert!(!tree.reads_slowly(tmp.path()));
        assert_eq!(tree.mounts.borrow().reads, reads + 1);
    }

    #[test]
    fn subtree_and_reveal() {
        let (_tmp, mut tree) = sample();
        tree.expand_all(ROOT);
        let b = tree.node(ROOT).children[1];
        assert_eq!(names(&tree, &tree.subtree(b)), ["b", "deep", "deeper"]);

        let deeper = tree.subtree(b)[2];
        tree.collapse(ROOT);
        tree.collapse(b);
        tree.reveal(deeper);
        assert!(tree.visible_rows().iter().any(|r| r.id == deeper));
    }

    #[test]
    fn a_job_again_reads_what_was_read_before_deep_inside() {
        let (tmp, mut tree) = sample();
        tree.expand_all(ROOT);
        let deep = tree.find(&tmp.path().join("b/deep")).expect("logged");
        let b = tree.node(ROOT).children[1];
        tree.file_mut(b, 0).tagged = true; // b/inside
        std::fs::remove_dir(tmp.path().join("b/deep/deeper")).unwrap();
        write(tmp.path().join("b/deep/new.txt"), "new").unwrap();

        // An ordinary job keeps what it had read.
        let mut job = LogJob::new(ROOT, false);
        tree.run_job(&mut job, Duration::MAX);
        assert_eq!(names(&tree, &tree.node(deep).children), ["deeper"]);

        let mut job = LogJob::new(ROOT, false).again();
        tree.run_job(&mut job, Duration::MAX);
        assert!(tree.node(deep).children.is_empty());
        let files: Vec<_> = tree
            .node(deep)
            .files
            .iter()
            .map(|f| f.name.clone())
            .collect();
        assert_eq!(files, ["new.txt"]);
        assert!(tree.node(b).files[0].tagged, "the tag stays");
        assert_eq!(
            tree.find(&tmp.path().join("b/deep")),
            Some(deep),
            "same node"
        );
    }

    #[test]
    fn rescan_keeps_subtrees_and_tags() {
        let (tmp, mut tree) = sample();
        tree.expand_all(ROOT);
        tree.file_mut(ROOT, 1).tagged = true; // z.txt
        let b = tree.node(ROOT).children[1];

        std::fs::remove_dir(tmp.path().join("a")).unwrap();
        create_dir_all(tmp.path().join("c")).unwrap();
        write(tmp.path().join("new.txt"), "").unwrap();
        tree.rescan(ROOT);

        let root = tree.node(ROOT);
        assert_eq!(names(&tree, &root.children), ["b", "c"]);
        assert_eq!(root.children[0], b, "b keeps its node");
        assert_eq!(names(&tree, &tree.subtree(b)), ["b", "deep", "deeper"]);
        let tags: Vec<_> = root
            .files
            .iter()
            .map(|f| (f.name.to_str().unwrap(), f.tagged))
            .collect();
        assert_eq!(
            tags,
            [("A.txt", false), ("new.txt", false), ("z.txt", true)]
        );
        // "a" is gone from the tree and from the totals.
        assert_eq!(tree.logged_totals().dirs, 4);
    }

    #[test]
    fn finds_nodes_by_path() {
        let (tmp, mut tree) = sample();
        tree.expand_all(ROOT);
        assert_eq!(tree.find(tmp.path()), Some(ROOT));
        let deep = tree.find(&tmp.path().join("b/deep")).unwrap();
        assert_eq!(tree.path(deep), tmp.path().join("b/deep"));
        assert_eq!(tree.find(&tmp.path().join("nope")), None);
        assert_eq!(tree.find(Path::new("/elsewhere")), None);
    }

    #[test]
    fn builds_virtual_tree_from_listing() {
        let file = |name: &str, size| FileEntry {
            name: name.into(),
            size,
            disk: size,
            link: None,
            modified: None,
            mode: 0o644,
            kind: FileKind::File,
            tagged: false,
        };
        let listing = vec![
            (PathBuf::from("z.txt"), Some(file("z.txt", 1))),
            (PathBuf::from("src/deep/b.rs"), Some(file("b.rs", 2))),
            (PathBuf::from("src/a.rs"), Some(file("a.rs", 3))),
            (PathBuf::from("empty"), None),
        ];
        let mut tree = Tree::from_listing(PathBuf::from("/x/p.zip"), listing);
        assert_eq!(names(&tree, &tree.node(ROOT).children), ["empty", "src"]);
        let src = tree.find(Path::new("/x/p.zip/src")).unwrap();
        assert_eq!(tree.node(src).files[0].name, "a.rs");
        let deep = tree.find(Path::new("/x/p.zip/src/deep")).unwrap();
        assert_eq!(tree.path(deep), Path::new("/x/p.zip/src/deep"));
        assert_eq!(
            tree.logged_totals(),
            Totals {
                dirs: 4,
                files: 3,
                bytes: 6
            }
        );

        // Nothing is read from disk: neither scan nor re-log.
        tree.rescan(ROOT);
        tree.expand(src);
        assert!(tree.node(ROOT).error.is_none());
        assert_eq!(tree.node(ROOT).files.len(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn hides_dot_directories_when_asked() {
        let (tmp, mut tree) = sample();
        create_dir_all(tmp.path().join(".git/objects")).unwrap();
        create_dir_all(tmp.path().join("b/.cache")).unwrap();
        tree.rescan(ROOT);
        let b = tree.find(&tmp.path().join("b")).unwrap();
        tree.rescan(b);
        tree.expand_all(ROOT);
        let names_of = |t: &Tree| -> Vec<String> {
            t.visible_rows()
                .iter()
                .skip(1)
                .map(|r| t.node(r.id).name.to_string_lossy().into_owned())
                .collect()
        };
        assert!(names_of(&tree).contains(&".git".to_string()));

        tree.show_hidden = false;
        assert_eq!(names_of(&tree), ["a", "b", "deep", "deeper"]);
        assert_eq!(
            names(&tree, &tree.visible_subtree(b)),
            ["b", "deep", "deeper"]
        );
        // What is logged does not change.
        assert_eq!(
            names(&tree, &tree.subtree(b)),
            ["b", ".cache", "deep", "deeper"]
        );
    }

    #[test]
    fn directory_and_branch_totals() {
        let (_tmp, mut tree) = sample();
        tree.expand_all(ROOT);
        let b = tree.node(ROOT).children[1];
        tree.file_mut(ROOT, 1).tagged = true; // z.txt, 5 bytes
        let dir = tree.dir_totals(false, false);
        assert_eq!(dir[ROOT], (2, 6));
        assert_eq!(dir[b], (1, 3));
        let branch = tree.dir_totals(true, false);
        assert_eq!(branch[ROOT], (3, 9));
        assert_eq!(branch[b], (1, 3));
        let tagged = tree.dir_totals(true, true);
        assert_eq!(tagged[ROOT], (1, 5));
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_are_not_followed() {
        let tmp = crate::testing::tempdir();
        create_dir_all(tmp.path().join("real")).unwrap();
        std::os::unix::fs::symlink(tmp.path(), tmp.path().join("loop")).unwrap();
        let mut tree = Tree::new(tmp.path().to_path_buf());
        tree.expand_all(ROOT);
        assert_eq!(names(&tree, &tree.node(ROOT).children), ["real"]);
        assert_eq!(tree.node(ROOT).files[0].kind, FileKind::Symlink);
    }

    #[test]
    fn unreadable_dir_records_error() {
        let mut tree = Tree::new(PathBuf::from("/caminho/que/nao/existe"));
        tree.scan(ROOT);
        assert!(tree.node(ROOT).error.is_some());
    }

    fn apply_until_read(tree: &mut Tree) {
        for _ in 0..1000 {
            tree.apply_reads();
            if !tree.reading() {
                return;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        panic!("the reads did not arrive");
    }

    #[test]
    fn a_slow_tree_opens_before_reading_and_fills_in_the_background() {
        let tmp = crate::testing::tempdir();
        fs::create_dir_all(tmp.path().join("a/b/c")).unwrap();
        fs::write(tmp.path().join("top.txt"), "x").unwrap();
        fs::write(tmp.path().join("a/b/f.txt"), "x").unwrap();
        let mut tree = Tree::slow(tmp.path().to_path_buf());
        assert!(!tree.node(ROOT).scanned, "nothing read yet");
        assert!(tree.node(ROOT).expanded);
        assert!(tree.is_reading(ROOT));
        apply_until_read(&mut tree);
        assert_eq!(tree.node(ROOT).files[0].name, "top.txt");
        // Not the folder below: it is not logged.
        let a = tree.node(ROOT).children[0];
        assert!(!tree.node(a).scanned && !tree.is_reading(a));
        assert!(tree.visible_rows()[1].prefix.ends_with('?'));

        tree.expand(a);
        assert!(tree.is_reading(a));
        apply_until_read(&mut tree);
        let b = tree.node(a).children[0];
        assert!(tree.node(a).scanned);
        assert!(!tree.node(b).scanned && !tree.is_reading(b));
        assert!(!tree.branch_read(a));

        tree.expand(b);
        apply_until_read(&mut tree);
        assert_eq!(tree.node(b).files[0].name, "f.txt");
        assert!(!tree.node(tree.node(b).children[0]).scanned);
    }

    #[test]
    fn a_read_arriving_late_keeps_the_tags() {
        let tmp = crate::testing::tempdir();
        fs::write(tmp.path().join("f"), "x").unwrap();
        let mut tree = Tree::slow(tmp.path().to_path_buf());
        tree.scan(ROOT);
        tree.file_mut(ROOT, 0).tagged = true;
        apply_until_read(&mut tree);
        assert!(tree.node(ROOT).files[0].tagged);
    }

    #[test]
    fn a_slow_folder_is_reread_in_the_background() {
        let tmp = crate::testing::tempdir();
        fs::create_dir(tmp.path().join("kept")).unwrap();
        fs::write(tmp.path().join("kept/below"), "x").unwrap();
        fs::write(tmp.path().join("f"), "x").unwrap();
        let mut tree = Tree::slow(tmp.path().to_path_buf());
        apply_until_read(&mut tree);
        tree.file_mut(ROOT, 0).tagged = true;
        let kept = tree.node(ROOT).children[0];
        tree.expand(kept);
        apply_until_read(&mut tree);

        fs::write(tmp.path().join("new"), "x").unwrap();
        assert!(tree.reread(ROOT), "left for the background");
        assert!(tree.is_reading(ROOT));
        assert_eq!(tree.node(ROOT).files.len(), 1, "the old list stays");
        apply_until_read(&mut tree);
        let names: Vec<_> = tree.node(ROOT).files.iter().map(|f| &f.name).collect();
        assert_eq!(names, ["f", "new"]);
        assert!(tree.node(ROOT).files[0].tagged, "the tag is kept");
        assert_eq!(tree.node(ROOT).children, [kept]);
        assert_eq!(tree.node(kept).files[0].name, "below", "and what is below");
    }

    #[test]
    fn a_slow_folder_gone_when_reread_shows_the_error_and_nothing_else() {
        let tmp = crate::testing::tempdir();
        let dir = tmp.path().join("d");
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("f"), "x").unwrap();
        let mut tree = Tree::slow(dir.clone());
        apply_until_read(&mut tree);
        fs::remove_dir_all(&dir).unwrap();
        assert!(tree.reread(ROOT));
        apply_until_read(&mut tree);
        assert!(tree.node(ROOT).error.is_some());
        assert!(tree.node(ROOT).files.is_empty());
    }

    #[test]
    fn a_local_folder_is_reread_at_once() {
        let tmp = crate::testing::tempdir();
        let mut tree = Tree::new(tmp.path().to_path_buf());
        fs::write(tmp.path().join("new"), "x").unwrap();
        assert!(!tree.reread(ROOT));
        assert_eq!(tree.node(ROOT).files[0].name, "new");
    }

    #[test]
    fn a_folder_that_cannot_be_read_shows_the_error() {
        let tmp = crate::testing::tempdir();
        let gone = tmp.path().join("gone");
        let mut tree = Tree::slow(gone);
        apply_until_read(&mut tree);
        assert!(tree.node(ROOT).scanned);
        assert!(tree.node(ROOT).error.is_some());
    }

    fn child(tree: &Tree, id: NodeId, name: &str) -> Option<NodeId> {
        tree.node(id)
            .children
            .iter()
            .copied()
            .find(|&c| tree.node(c).name == name)
    }

    /// Everything the tree holds below `id`, in the order of its children:
    /// what two ways of reading must agree on.
    fn snapshot(tree: &Tree, id: NodeId, out: &mut Vec<String>) {
        let node = tree.node(id);
        let files: Vec<String> = node
            .files
            .iter()
            .map(|f| {
                format!(
                    "{}:{}:{:?}:{}",
                    f.name.to_string_lossy(),
                    f.size,
                    f.kind,
                    f.tagged
                )
            })
            .collect();
        out.push(format!(
            "{} scanned={} expanded={} error={} files=[{}]",
            tree.path(id).display(),
            node.scanned,
            node.expanded,
            node.error.is_some(),
            files.join(" ")
        ));
        for &c in &node.children {
            snapshot(tree, c, out);
        }
    }

    /// A branch with what a log meets: nested and empty folders, names
    /// that sort by case, a link to a folder, and files of every size.
    fn varied() -> tempfile::TempDir {
        let tmp = crate::testing::tempdir();
        let p = tmp.path();
        for i in 0..12 {
            for j in 0..4 {
                let d = p.join(format!("dir{i:02}/Sub{j}/leaf"));
                create_dir_all(&d).unwrap();
                write(d.join(format!("f{i}{j}.txt")), "x".repeat(i * 10 + j)).unwrap();
            }
            write(p.join(format!("dir{i:02}/Readme")), "r").unwrap();
        }
        create_dir_all(p.join("empty")).unwrap();
        create_dir_all(p.join("B")).unwrap();
        create_dir_all(p.join("a")).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(p.join("dir00"), p.join("link-to-dir")).unwrap();
        tmp
    }

    #[test]
    fn the_threads_read_the_same_tree_as_one_directory_at_a_time() {
        let tmp = varied();
        for expand in [false, true] {
            let mut threads = Tree::new(tmp.path().to_path_buf());
            threads.run_job(&mut LogJob::new(ROOT, expand), Duration::MAX);
            let mut here = Tree::new(tmp.path().to_path_buf());
            here.run_job_here(&mut LogJob::new(ROOT, expand), Duration::MAX);
            let (mut a, mut b) = (Vec::new(), Vec::new());
            snapshot(&threads, ROOT, &mut a);
            snapshot(&here, ROOT, &mut b);
            assert_eq!(a, b);
            assert_eq!(a.len(), 1 + 12 * (1 + 4 * 2) + 3);
        }
    }

    #[test]
    fn the_threads_go_in_slices_and_count_what_waits() {
        let tmp = varied();
        let mut tree = Tree::new(tmp.path().to_path_buf());
        let mut job = LogJob::new(ROOT, false);
        let mut calls = 0;
        while !job.is_done() {
            tree.run_job(&mut job, Duration::ZERO);
            calls += 1;
            assert!(job.next().is_some() || job.is_done());
        }
        // One directory a call with no time to spare.
        assert_eq!(calls as u64, job.dirs);
        assert_eq!(job.dirs, 1 + 12 * 9 + 3);
        assert_eq!(job.waiting(), 0);
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_the_threads_cannot_read_keeps_its_error() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = varied();
        let locked = tmp.path().join("dir03");
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        if fs::read_dir(&locked).is_ok() {
            // Root reads everything: nothing to check.
            fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
            return;
        }
        let mut tree = Tree::new(tmp.path().to_path_buf());
        tree.run_job(&mut LogJob::new(ROOT, false), Duration::MAX);
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
        let id = child(&tree, ROOT, "dir03").unwrap();
        assert!(tree.node(id).scanned);
        assert!(tree.node(id).error.is_some());
        assert!(tree.node(id).children.is_empty());
        let other = child(&tree, ROOT, "dir04").unwrap();
        assert_eq!(tree.node(other).children.len(), 4);
    }

    #[test]
    fn reading_again_with_the_threads_keeps_the_tags_and_sees_what_changed() {
        let tmp = varied();
        let mut tree = Tree::new(tmp.path().to_path_buf());
        tree.run_job(&mut LogJob::new(ROOT, false), Duration::MAX);
        let d = child(&tree, ROOT, "dir05").unwrap();
        tree.file_mut(d, 0).tagged = true; // Readme
        write(tmp.path().join("dir05/New.txt"), "new").unwrap();
        fs::remove_dir_all(tmp.path().join("dir05/Sub3")).unwrap();
        let mut job = LogJob::new(ROOT, false).again();
        tree.run_job(&mut job, Duration::MAX);
        let names: Vec<_> = tree
            .node(d)
            .files
            .iter()
            .map(|f| (f.name.to_string_lossy().into_owned(), f.tagged))
            .collect();
        assert_eq!(
            names,
            [("New.txt".to_string(), false), ("Readme".to_string(), true)]
        );
        assert_eq!(tree.node(d).children.len(), 3);
        assert_eq!(job.dirs, 1 + 12 * 9 + 3 - 2);
    }

    #[test]
    fn a_log_stopped_halfway_leaves_the_tree_whole() {
        let tmp = varied();
        let mut tree = Tree::new(tmp.path().to_path_buf());
        let mut job = LogJob::new(ROOT, true);
        for _ in 0..5 {
            tree.run_job(&mut job, Duration::ZERO);
        }
        assert!(!job.is_done());
        assert!(job.waiting() > 0);
        drop(job); // Esc
        let mut seen = Vec::new();
        snapshot(&tree, ROOT, &mut seen);
        let read = tree.nodes.iter().filter(|n| n.scanned).count();
        // The root was read by Tree::new, and the first call only asked for
        // its children; four more directories were read since.
        assert_eq!(read, 5);
        // A new log finishes what was left.
        tree.run_job(&mut LogJob::new(ROOT, true), Duration::MAX);
        assert!(tree.nodes.iter().all(|n| n.scanned));
    }

    #[test]
    fn a_folder_on_another_disk_is_told_apart() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path();
        let here = platform::device(path, &fs::symlink_metadata(path).unwrap());
        assert!(!on_other_disk(path, Some(here)));
        assert!(on_other_disk(path, Some(here.wrapping_add(1))));
        assert!(!on_other_disk(path, None));
        // One that cannot be asked counts as the same disk.
        assert!(!on_other_disk(
            &path.join("gone"),
            Some(here.wrapping_add(1))
        ));
    }

    #[test]
    fn a_job_on_another_disk_reads_nothing_below_the_root() {
        let tmp = varied();
        let mut tree = Tree::new(tmp.path().to_path_buf());
        let here = tree.device_here(ROOT).unwrap();
        let mut job = LogJob::one_disk(ROOT, Some(here.wrapping_add(1))).again();
        tree.run_job(&mut job, Duration::MAX);
        assert!(job.is_done());
        assert_eq!(job.dirs, 0);
        assert_eq!(tree.nodes.iter().filter(|n| n.scanned).count(), 1);
    }

    #[test]
    fn a_slow_tree_does_not_ask_for_the_device() {
        let tmp = crate::testing::tempdir();
        let tree = Tree::slow(tmp.path().to_path_buf());
        assert_eq!(tree.device(ROOT), None);
    }
}
