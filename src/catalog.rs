//! The catalog of a disk for seeK: every folder and file from the top of a
//! disk, as [`crate::disk_walk`] reads them (hidden folders included), with
//! the size, dates, mode and owner of each file, kept in the user's cache.
//! It is made only when the user asks for it (Alt+N in seeK, F),
//! never in the background.
//!
//! seeK on the whole disk decides the files of the catalog first, so that
//! results come before the walk of the disk ends; the walk then looks at the
//! disk as it is now, adds the files made or changed since, and takes out
//! those that no longer meet the condition. The answer comes sooner with the
//! catalog; once the walk ends it is the same as without it.
//!
//! The file is read as hostile, like any other: every length and count is
//! bounded, and a catalog that cannot be read is said and left aside.

use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use crate::disk_walk::{DiskWalk, Folder};
use crate::model::query::Stat;
use crate::model::tree::{FileEntry, FileKind};

const MAGIC: &[u8; 8] = b"XYLEMCAT";
/// Another version is not read: Alt+N makes it again.
const VERSION: u32 = 2;
const CATALOG_FILE: &str = "catalog";
/// Says which disk the catalog is of; written last.
const TOP_FILE: &str = "top";

/// The bytes of the header: magic, version, date, folders, files.
const HEADER: u64 = 8 + 4 + 8 + 8 + 8;

// What a catalog cannot pass; past it, it is damaged.
const MAX_PATH: usize = 1 << 20;
const MAX_NAME: usize = 1 << 16;
const MAX_FILES: usize = 1 << 24;
const MAX_OWNERS: usize = 1 << 20;
const MAX_DEPTH: u32 = 1 << 16;

// Records.
const END: u8 = 0;
const FOLDER: u8 = 1;
const OWNER: u8 = 2;

const NO_TIME: i64 = i64::MIN;

/// Folders read ahead of what seeK has taken.
const AHEAD: usize = 256;

#[cfg(test)]
thread_local! {
    /// A test's own folder of catalogs, so that no test writes in the real one.
    pub static TEST_BASE: std::cell::RefCell<Option<PathBuf>> =
        const { std::cell::RefCell::new(None) };
}

/// Where the catalogs are: `~/.cache/xylem/catalog`.
pub fn base() -> Option<PathBuf> {
    #[cfg(test)]
    if let Some(base) = TEST_BASE.with_borrow(Clone::clone) {
        return Some(base);
    }
    Some(crate::platform::cache_dir()?.join("catalog"))
}

/// The folder of the catalog of the disk `top`: a hash of its path, the
/// same in every run (FNV-1a; the standard hasher may change).
fn folder(top: &Path) -> Option<PathBuf> {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in top.as_os_str().as_encoded_bytes() {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    Some(base()?.join(format!("{hash:016x}")))
}

/// What a catalog says of itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct About {
    /// When its walk began: what changed after may be missing from it.
    pub made: SystemTime,
    pub folders: u64,
    pub files: u64,
}

/// The catalog of `top`: `None` when there is none, an error when it cannot
/// be read.
pub fn about(top: &Path) -> Option<Result<About, String>> {
    let dir = folder(top)?;
    if !dir.join(TOP_FILE).exists() {
        return None;
    }
    Some(
        std::fs::File::open(dir.join(CATALOG_FILE))
            .map_err(|e| e.to_string())
            .and_then(|f| header(&mut BufReader::new(f))),
    )
}

/// The disks with a catalog (their tops), and what each says of itself.
pub fn kept() -> Vec<(PathBuf, Result<About, String>)> {
    let Some(base) = base() else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(base) else {
        return Vec::new();
    };
    let mut out: Vec<_> = entries
        .flatten()
        .filter_map(|e| std::fs::read_to_string(e.path().join(TOP_FILE)).ok())
        .map(PathBuf::from)
        .filter_map(|top| Some((top.clone(), about(&top)?)))
        .collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

/// Deletes the catalog of `top`. False if there was none.
pub fn delete(top: &Path) -> std::io::Result<bool> {
    let Some(dir) = folder(top) else {
        return Ok(false);
    };
    if !dir.join(TOP_FILE).exists() {
        return Ok(false);
    }
    std::fs::remove_dir_all(dir)?;
    Ok(true)
}

/// The date of a catalog, as the rest of Xylem writes dates and times.
pub fn date(t: SystemTime) -> String {
    chrono::DateTime::<chrono::Local>::from(t)
        .format(crate::config::formats().date.pattern())
        .to_string()
}

/// A file as the catalog had it (its path, size, date and mode): seeK's
/// walk finds by this the files it already decided. A change of owner
/// leaves it the same.
pub fn mark(path: &Path, file: &FileEntry) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let bytes = path
        .as_os_str()
        .as_encoded_bytes()
        .iter()
        .copied()
        .chain(file.size.to_le_bytes())
        .chain(nanos(file.modified).to_le_bytes())
        .chain(file.mode.to_le_bytes());
    for b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn nanos(t: Option<SystemTime>) -> i64 {
    let Some(t) = t else {
        return NO_TIME;
    };
    let clamp = |d: Duration| i64::try_from(d.as_nanos()).unwrap_or(i64::MAX);
    match t.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(after) => clamp(after),
        Err(e) => clamp(e.duration()).saturating_neg().max(NO_TIME + 1),
    }
}

fn time(n: i64) -> Option<SystemTime> {
    if n == NO_TIME {
        None
    } else if n >= 0 {
        SystemTime::UNIX_EPOCH.checked_add(Duration::from_nanos(n as u64))
    } else {
        SystemTime::UNIX_EPOCH.checked_sub(Duration::from_nanos(n.unsigned_abs()))
    }
}

#[cfg(unix)]
fn os_bytes(s: &OsStr) -> Vec<u8> {
    std::os::unix::ffi::OsStrExt::as_bytes(s).to_vec()
}

#[cfg(unix)]
fn os_from(bytes: Vec<u8>) -> Result<OsString, String> {
    Ok(std::os::unix::ffi::OsStringExt::from_vec(bytes))
}

#[cfg(windows)]
fn os_bytes(s: &OsStr) -> Vec<u8> {
    std::os::windows::ffi::OsStrExt::encode_wide(s)
        .flat_map(u16::to_le_bytes)
        .collect()
}

#[cfg(windows)]
fn os_from(bytes: Vec<u8>) -> Result<OsString, String> {
    if bytes.len() % 2 != 0 {
        return Err("a name of an odd length".into());
    }
    let wide: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|c| u16::from_le_bytes(*c))
        .collect();
    Ok(std::os::windows::ffi::OsStringExt::from_wide(&wide))
}

// ---- Writing ----

struct Writer<W: Write> {
    out: W,
    owners: HashMap<String, u32>,
}

impl<W: Write> Writer<W> {
    /// A number in LEB128: 7 bits a byte, most numbers in a few bytes.
    fn var(&mut self, mut n: u64) -> std::io::Result<()> {
        let mut buf = [0u8; 10];
        let mut len = 0;
        loop {
            let low = (n & 0x7f) as u8;
            n >>= 7;
            if n == 0 {
                buf[len] = low;
                len += 1;
                break;
            }
            buf[len] = low | 0x80;
            len += 1;
        }
        self.out.write_all(&buf[..len])
    }

    fn bytes(&mut self, b: &[u8]) -> std::io::Result<()> {
        self.var(b.len() as u64)?;
        self.out.write_all(b)
    }

    fn folder(&mut self, f: &Folder, stats: &[Stat]) -> std::io::Result<()> {
        for owner in stats.iter().filter_map(|s| s.owner.as_ref()) {
            if !self.owners.contains_key(owner) && owner.len() < MAX_NAME {
                let n = self.owners.len() as u32;
                self.owners.insert(owner.clone(), n);
                self.out.write_all(&[OWNER])?;
                self.bytes(owner.as_bytes())?;
            }
        }
        let dir = os_bytes(f.dir.as_os_str());
        if dir.len() >= MAX_PATH {
            return Ok(());
        }
        let files: Vec<(&FileEntry, &Stat)> = f
            .files
            .iter()
            .zip(stats)
            .filter(|(e, _)| os_bytes(&e.name).len() < MAX_NAME)
            .collect();
        self.out.write_all(&[FOLDER])?;
        self.bytes(&dir)?;
        self.var(f.depth.min(MAX_DEPTH as usize) as u64)?;
        self.out.write_all(&[u8::from(f.hidden)])?;
        self.var(files.len() as u64)?;
        for (e, s) in files {
            self.bytes(&os_bytes(&e.name))?;
            let kind = match e.kind {
                FileKind::File => 0u8,
                FileKind::Symlink => 1,
                FileKind::Other => 2,
            };
            self.out.write_all(&[kind])?;
            self.var(e.size)?;
            self.var(e.disk)?;
            match e.link {
                Some(inode) => {
                    self.out.write_all(&[1])?;
                    self.var(inode)?;
                }
                None => self.out.write_all(&[0])?,
            }
            self.out.write_all(&nanos(e.modified).to_le_bytes())?;
            self.var(u64::from(e.mode))?;
            self.out.write_all(&nanos(s.created).to_le_bytes())?;
            // 0: no owner; else its number plus one.
            let owner = s
                .owner
                .as_ref()
                .and_then(|o| self.owners.get(o))
                .map_or(0, |n| u64::from(*n) + 1);
            self.var(owner)?;
        }
        Ok(())
    }
}

/// How the making of a catalog went.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Made {
    pub folders: u64,
    pub files: u64,
    /// Folders that could not be read (no permission): not in the catalog.
    pub unreadable: u64,
    /// Esc stopped it: nothing was kept, the old catalog stays.
    pub stopped: bool,
}

/// The making of the catalog of a disk, in another thread.
pub struct CatalogJob {
    pub top: PathBuf,
    folders: Arc<AtomicUsize>,
    files: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
    rx: Receiver<Result<Made, String>>,
}

impl CatalogJob {
    pub fn start(top: PathBuf) -> CatalogJob {
        let folders = Arc::new(AtomicUsize::new(0));
        let files = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let (tx, rx) = std::sync::mpsc::channel();
        // Found here: the thread does not see a test's own folder.
        let dir = folder(&top);
        let counts = (folders.clone(), files.clone(), stop.clone());
        let walked = top.clone();
        std::thread::spawn(move || {
            let result = match dir {
                Some(dir) => crate::panic_guard::catch(|| make(&dir, &walked, &counts))
                    .unwrap_or_else(|| Err("the making of the catalog failed".into())),
                None => Err("no cache folder".into()),
            };
            let _ = tx.send(result);
        });
        CatalogJob {
            top,
            folders,
            files,
            stop,
            rx,
        }
    }

    pub fn folders(&self) -> usize {
        self.folders.load(Ordering::Relaxed)
    }

    pub fn files(&self) -> usize {
        self.files.load(Ordering::Relaxed)
    }

    /// Esc: stops, keeping the old catalog.
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    pub fn poll(&self) -> Option<Result<Made, String>> {
        self.rx.try_recv().ok()
    }

    pub fn wait(&self) -> Result<Made, String> {
        self.rx
            .recv()
            .unwrap_or_else(|_| Err("the making of the catalog failed".into()))
    }
}

/// Opens a file only the user reads.
fn private_file(path: &Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path)
}

fn make(
    dir: &Path,
    top: &Path,
    (folders, files, stop): &(Arc<AtomicUsize>, Arc<AtomicUsize>, Arc<AtomicBool>),
) -> Result<Made, String> {
    let io = |e: std::io::Error| e.to_string();
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir).map_err(io)?;
    let new = dir.join("catalog.new");
    let made = SystemTime::now();
    let mut w = Writer {
        out: BufWriter::new(private_file(&new).map_err(io)?),
        owners: HashMap::new(),
    };
    w.out.write_all(&[0; HEADER as usize]).map_err(io)?;
    let mut walk = DiskWalk::start(top.to_path_buf(), true);
    let mut report = Made::default();
    while let Some(folder) = walk.next() {
        if stop.load(Ordering::Relaxed) {
            walk.halt();
            drop(w);
            let _ = std::fs::remove_file(&new);
            report.stopped = true;
            return Ok(report);
        }
        let stats: Vec<Stat> = folder
            .files
            .iter()
            .map(|f| Stat::of_disk(&folder.dir.join(&f.name)))
            .collect();
        w.folder(&folder, &stats).map_err(io)?;
        report.folders += 1;
        report.files += folder.files.len() as u64;
        folders.store(report.folders as usize, Ordering::Relaxed);
        files.store(report.files as usize, Ordering::Relaxed);
    }
    report.unreadable = walk.unreadable() as u64;
    w.out.write_all(&[END]).map_err(io)?;
    let mut file = w.out.into_inner().map_err(|e| e.error().to_string())?;
    file.seek(SeekFrom::Start(0)).map_err(io)?;
    let mut head = Vec::with_capacity(HEADER as usize);
    head.extend_from_slice(MAGIC);
    head.extend_from_slice(&VERSION.to_le_bytes());
    head.extend_from_slice(&nanos(Some(made)).to_le_bytes());
    head.extend_from_slice(&report.folders.to_le_bytes());
    head.extend_from_slice(&report.files.to_le_bytes());
    file.write_all(&head).map_err(io)?;
    file.sync_all().map_err(io)?;
    drop(file);
    std::fs::rename(&new, dir.join(CATALOG_FILE)).map_err(io)?;
    private_file(&dir.join(TOP_FILE))
        .and_then(|mut f| f.write_all(top.as_os_str().as_encoded_bytes()))
        .map_err(io)?;
    Ok(report)
}

// ---- Reading ----

const DAMAGED: &str = "the catalog is damaged: Alt+N makes it again";

fn read_exact<R: Read>(r: &mut R, buf: &mut [u8]) -> Result<(), String> {
    r.read_exact(buf).map_err(|e| {
        if e.kind() == std::io::ErrorKind::UnexpectedEof {
            DAMAGED.to_string()
        } else {
            e.to_string()
        }
    })
}

fn u8_of<R: Read>(r: &mut R) -> Result<u8, String> {
    let mut b = [0; 1];
    read_exact(r, &mut b)?;
    Ok(b[0])
}

fn u32_of<R: Read>(r: &mut R) -> Result<u32, String> {
    let mut b = [0; 4];
    read_exact(r, &mut b)?;
    Ok(u32::from_le_bytes(b))
}

fn u64_of<R: Read>(r: &mut R) -> Result<u64, String> {
    let mut b = [0; 8];
    read_exact(r, &mut b)?;
    Ok(u64::from_le_bytes(b))
}

fn i64_of<R: Read>(r: &mut R) -> Result<i64, String> {
    Ok(u64_of(r)? as i64)
}

/// A number in LEB128; one longer than a u64 is damage.
fn var_of<R: Read>(r: &mut R) -> Result<u64, String> {
    let mut n: u64 = 0;
    for shift in (0..64).step_by(7) {
        let b = u8_of(r)?;
        let low = u64::from(b & 0x7f);
        if shift == 63 && low > 1 {
            return Err(DAMAGED.into());
        }
        n |= low << shift;
        if b & 0x80 == 0 {
            return Ok(n);
        }
    }
    Err(DAMAGED.into())
}

fn bytes_of<R: Read>(r: &mut R, max: usize) -> Result<Vec<u8>, String> {
    let n = usize::try_from(var_of(r)?).unwrap_or(usize::MAX);
    if n >= max {
        return Err(DAMAGED.into());
    }
    let mut b = vec![0; n];
    read_exact(r, &mut b)?;
    Ok(b)
}

fn header<R: Read>(r: &mut R) -> Result<About, String> {
    let mut magic = [0; 8];
    read_exact(r, &mut magic)?;
    if &magic != MAGIC {
        return Err(DAMAGED.into());
    }
    if u32_of(r)? != VERSION {
        return Err("the catalog is of another version of Xylem: Alt+N makes it again".into());
    }
    let made = time(i64_of(r)?).ok_or(DAMAGED)?;
    Ok(About {
        made,
        folders: u64_of(r)?,
        files: u64_of(r)?,
    })
}

/// The records after the header, folder by folder.
struct Reader<R: Read> {
    r: R,
    owners: Vec<String>,
}

impl<R: Read> Reader<R> {
    /// The next folder; `None` at the end.
    fn next(&mut self) -> Result<Option<Folder>, String> {
        loop {
            match u8_of(&mut self.r)? {
                END => return Ok(None),
                OWNER => {
                    if self.owners.len() >= MAX_OWNERS {
                        return Err(DAMAGED.into());
                    }
                    let name = bytes_of(&mut self.r, MAX_NAME)?;
                    self.owners
                        .push(String::from_utf8(name).map_err(|_| DAMAGED.to_string())?);
                }
                FOLDER => return self.folder().map(Some),
                _ => return Err(DAMAGED.into()),
            }
        }
    }

    fn folder(&mut self) -> Result<Folder, String> {
        let r = &mut self.r;
        let dir = PathBuf::from(os_from(bytes_of(r, MAX_PATH)?)?);
        let depth = var_of(r)?;
        if depth > u64::from(MAX_DEPTH) {
            return Err(DAMAGED.into());
        }
        let hidden = match u8_of(r)? {
            0 => false,
            1 => true,
            _ => return Err(DAMAGED.into()),
        };
        let n = usize::try_from(var_of(r)?).unwrap_or(usize::MAX);
        if n >= MAX_FILES {
            return Err(DAMAGED.into());
        }
        // Grown as the files come, not by what the file says.
        let mut files = Vec::with_capacity(n.min(4096));
        let mut stats = Vec::with_capacity(n.min(4096));
        for _ in 0..n {
            let name = os_from(bytes_of(r, MAX_NAME)?)?;
            let mut parts = Path::new(&name).components();
            if !matches!(
                (parts.next(), parts.next()),
                (Some(std::path::Component::Normal(_)), None)
            ) {
                return Err(DAMAGED.into());
            }
            let kind = match u8_of(r)? {
                0 => FileKind::File,
                1 => FileKind::Symlink,
                2 => FileKind::Other,
                _ => return Err(DAMAGED.into()),
            };
            let size = var_of(r)?;
            let disk = var_of(r)?;
            let link = match u8_of(r)? {
                0 => None,
                1 => Some(var_of(r)?),
                _ => return Err(DAMAGED.into()),
            };
            let modified = time(i64_of(r)?);
            let mode = u32::try_from(var_of(r)?).map_err(|_| DAMAGED.to_string())?;
            let created = time(i64_of(r)?);
            let owner = match var_of(r)? {
                0 => None,
                i => Some(
                    self.owners
                        .get(usize::try_from(i - 1).unwrap_or(usize::MAX))
                        .ok_or(DAMAGED)?
                        .clone(),
                ),
            };
            files.push(FileEntry {
                name,
                size,
                disk,
                link,
                modified,
                mode,
                kind,
                tagged: false,
            });
            stats.push(Stat { created, owner });
        }
        Ok(Folder {
            dir,
            depth: depth as usize,
            hidden,
            files,
            stats,
        })
    }
}

/// The reading of a catalog for seeK, folder by folder, in another thread;
/// dropping it stops the thread.
pub struct CatalogRead {
    rx: Receiver<Folder>,
    stop: Arc<AtomicBool>,
    broken: Arc<Mutex<Option<String>>>,
    done: bool,
}

impl CatalogRead {
    /// Starts reading the catalog of `top`, leaving out the hidden folders
    /// when hidden files are not shown. `None` when there is none.
    pub fn open(top: &Path, show_hidden: bool) -> Option<Result<CatalogRead, String>> {
        let dir = folder(top)?;
        if !dir.join(TOP_FILE).exists() {
            return None;
        }
        let file = match std::fs::File::open(dir.join(CATALOG_FILE)) {
            Ok(f) => f,
            Err(e) => return Some(Err(e.to_string())),
        };
        let mut r = BufReader::with_capacity(1 << 20, file);
        if let Err(e) = header(&mut r) {
            return Some(Err(e));
        }
        let (tx, rx) = sync_channel(AHEAD);
        let stop = Arc::new(AtomicBool::new(false));
        let broken = Arc::new(Mutex::new(None));
        let (halt, said) = (stop.clone(), broken.clone());
        let top = top.to_path_buf();
        std::thread::spawn(move || {
            let mut reader = Reader {
                r,
                owners: Vec::new(),
            };
            let result =
                crate::panic_guard::catch(|| read_all(&mut reader, &top, show_hidden, &tx, &halt))
                    .unwrap_or_else(|| Err(DAMAGED.into()));
            if let Err(e) = result {
                *said.lock().unwrap_or_else(|e| e.into_inner()) = Some(e);
            }
        });
        Some(Ok(CatalogRead {
            rx,
            stop,
            broken,
            done: false,
        }))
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

    pub fn is_done(&self) -> bool {
        self.done
    }

    pub fn halt(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }

    /// Why the catalog stopped being read before its end.
    pub fn broken(&self) -> Option<String> {
        self.broken
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

impl Drop for CatalogRead {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn read_all<R: Read>(
    reader: &mut Reader<R>,
    top: &Path,
    show_hidden: bool,
    tx: &SyncSender<Folder>,
    stop: &AtomicBool,
) -> Result<(), String> {
    while let Some(folder) = reader.next()? {
        if stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        // A folder outside the disk is not of this catalog.
        if !folder.dir.starts_with(top) {
            return Err(DAMAGED.into());
        }
        if folder.hidden && !show_hidden {
            continue;
        }
        if tx.send(folder).is_err() {
            return Ok(());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(top: &Path, show_hidden: bool) -> Result<Vec<Folder>, String> {
        let mut r = CatalogRead::open(top, show_hidden).expect("a catalog")?;
        let mut out = Vec::new();
        while !r.is_done() {
            out.extend(r.take(100));
            std::thread::sleep(Duration::from_millis(2));
        }
        match r.broken() {
            Some(e) => Err(e),
            None => Ok(out),
        }
    }

    fn disk() -> (tempfile::TempDir, PathBuf) {
        let tmp = crate::testing::tempdir();
        TEST_BASE.with_borrow_mut(|b| *b = Some(tmp.path().join("catalogs")));
        let top = tmp.path().join("disk");
        std::fs::create_dir_all(top.join("a/b")).unwrap();
        std::fs::create_dir_all(top.join(".hidden")).unwrap();
        std::fs::write(top.join("a/b/x.txt"), "xyz").unwrap();
        std::fs::write(top.join("a/y.md"), "y").unwrap();
        std::fs::write(top.join(".hidden/z.txt"), "z").unwrap();
        (tmp, top)
    }

    #[test]
    fn a_catalog_keeps_what_the_walk_read() {
        let (_tmp, top) = disk();
        assert!(about(&top).is_none());
        assert!(CatalogRead::open(&top, true).is_none());
        let made = CatalogJob::start(top.clone()).wait().unwrap();
        assert_eq!(made.files, 3);
        assert!(!made.stopped);
        let a = about(&top).unwrap().unwrap();
        assert_eq!((a.folders, a.files), (made.folders, 3));
        let folders = read(&top, true).unwrap();
        let mut seen = Vec::new();
        for f in &folders {
            assert_eq!(f.files.len(), f.stats.len());
            for (e, s) in f.files.iter().zip(&f.stats) {
                let path = f.dir.join(&e.name);
                let meta = std::fs::symlink_metadata(&path).unwrap();
                assert_eq!(e.size, meta.len());
                assert_eq!(e.modified, meta.modified().ok());
                assert_eq!(*s, Stat::of_disk(&path));
                let (_, files) = crate::model::tree::read_dir_entries(&f.dir).unwrap();
                let now = files.iter().find(|n| n.name == e.name).unwrap();
                assert_eq!(mark(&path, e), mark(&path, now));
                seen.push(path.strip_prefix(&top).unwrap().to_path_buf());
            }
        }
        seen.sort();
        assert_eq!(
            seen,
            [
                PathBuf::from(".hidden/z.txt"),
                PathBuf::from("a/b/x.txt"),
                PathBuf::from("a/y.md")
            ]
        );
        if cfg!(unix) {
            let shown = read(&top, false).unwrap();
            assert!(
                shown
                    .iter()
                    .all(|f| f.files.iter().all(|e| e.name != "z.txt"))
            );
        }
        assert!(delete(&top).unwrap());
        assert!(about(&top).is_none());
        assert!(!delete(&top).unwrap());
    }

    #[test]
    fn a_damaged_catalog_is_said_not_believed() {
        let (_tmp, top) = disk();
        CatalogJob::start(top.clone()).wait().unwrap();
        let file = folder(&top).unwrap().join(CATALOG_FILE);
        let good = std::fs::read(&file).unwrap();
        // Cut anywhere after the header: said, never a crash.
        for cut in (HEADER as usize..good.len()).step_by(7) {
            std::fs::write(&file, &good[..cut]).unwrap();
            assert!(read(&top, true).is_err(), "cut at {cut}");
        }
        // Any byte changed: read or said, never a crash nor a hang.
        for at in HEADER as usize..good.len() {
            let mut bad = good.clone();
            bad[at] ^= 0xa5;
            std::fs::write(&file, &bad).unwrap();
            let _ = read(&top, true);
        }
        // A length too big for any name is refused before it is allocated.
        let mut huge = good[..HEADER as usize].to_vec();
        huge.push(FOLDER);
        huge.extend_from_slice(&[0xff, 0xff, 0xff, 0xff, 0x0f]);
        std::fs::write(&file, &huge).unwrap();
        assert!(read(&top, true).is_err());
        std::fs::write(&file, b"not a catalog").unwrap();
        assert!(matches!(about(&top), Some(Err(_))));
        assert!(matches!(CatalogRead::open(&top, true), Some(Err(_))));
    }

    #[test]
    fn numbers_go_and_come_back() {
        for n in [0, 1, 127, 128, 300, u64::from(u32::MAX), u64::MAX] {
            let mut w = Writer {
                out: Vec::new(),
                owners: HashMap::new(),
            };
            w.var(n).unwrap();
            assert_eq!(var_of(&mut w.out.as_slice()), Ok(n));
        }
        // Longer than a u64, or past its top bit: damage, not a wrap.
        assert!(var_of(&mut [0x80u8; 11].as_slice()).is_err());
        let mut over = [0xffu8; 10];
        over[9] = 0x02;
        assert!(var_of(&mut over.as_slice()).is_err());
    }

    #[test]
    fn times_go_and_come_back() {
        let now = SystemTime::now();
        for t in [
            None,
            Some(now),
            Some(SystemTime::UNIX_EPOCH),
            Some(SystemTime::UNIX_EPOCH - Duration::from_secs(86_400)),
        ] {
            assert_eq!(time(nanos(t)), t);
        }
    }

    #[test]
    fn stopping_keeps_the_old_catalog() {
        let (_tmp, top) = disk();
        CatalogJob::start(top.clone()).wait().unwrap();
        let before = about(&top).unwrap().unwrap();
        let job = CatalogJob::start(top.clone());
        job.stop();
        // Unless it ended before the stop came, which a fast disk allows.
        if job.wait().unwrap().stopped {
            assert_eq!(about(&top).unwrap().unwrap(), before);
            assert!(!folder(&top).unwrap().join("catalog.new").exists());
        }
    }
}
