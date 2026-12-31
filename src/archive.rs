//! Reading of archives (ZIP, 7z and TAR, plain or compressed with gzip, xz,
//! bzip2 or zstd), read-only; creating ZIP and TAR.
//!
//! The entries become a virtual tree whose root is the archive itself:
//! `/x/package.zip/src/a.rs` is the entry `src/a.rs` of `/x/package.zip`.
//!
//! Security: entries with `..` or an absolute path are ignored (otherwise they
//! could be extracted outside the destination), and symlinks are never
//! extracted (a link to `/etc` followed by `link/passwd` would write
//! outside the destination).

use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TryRecvError};
use std::time::{Duration, SystemTime};

use chrono::{Local, NaiveDate, TimeZone};

pub(crate) mod tar_records;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Zip,
    SevenZ,
    Tar,
    TarGz,
    TarXz,
    TarBz2,
    TarZst,
}

impl Kind {
    /// Recognizes it by the file name.
    pub fn detect(path: &Path) -> Option<Kind> {
        let name = path.file_name()?.to_string_lossy().to_lowercase();
        let ends = |exts: &[&str]| exts.iter().any(|ext| name.ends_with(ext));
        if ends(&[".tar.gz", ".tgz"]) {
            Some(Kind::TarGz)
        } else if ends(&[".tar.xz", ".txz"]) {
            Some(Kind::TarXz)
        } else if ends(&[".tar.bz2", ".tbz2", ".tbz"]) {
            Some(Kind::TarBz2)
        } else if ends(&[".tar.zst", ".tzst"]) {
            Some(Kind::TarZst)
        } else if name.ends_with(".7z") {
            Some(Kind::SevenZ)
        } else if name.ends_with(".tar") {
            Some(Kind::Tar)
        } else if [".zip", ".jar", ".war", ".apk"]
            .iter()
            .any(|ext| name.ends_with(ext))
        {
            Some(Kind::Zip)
        } else {
            None
        }
    }

    /// Recognizes it by the name, or failing that by the first bytes: an
    /// `.xlsx`, a `.docx`, an `.epub` or a `.whl` is a ZIP.
    pub fn of(path: &Path) -> Option<Kind> {
        Self::detect(path).or_else(|| Self::sniff(path))
    }

    /// Recognizes it by its first 512 bytes: a ZIP that starts with a local
    /// header (or is empty), a 7z, or a plain TAR (`ustar` at 257). A
    /// compressed TAR is not guessed (a `.gz` alone is no TAR), and neither is
    /// a self-extracting `.exe`, whose ZIP is not at the start. Only a regular
    /// file is read: a FIFO would block the open.
    pub fn sniff(path: &Path) -> Option<Kind> {
        let file = crate::viewer::open_regular(path).ok()?;
        let mut head = Vec::with_capacity(512);
        file.take(512).read_to_end(&mut head).ok()?;
        Self::by_head(&head)
    }

    /// The kind that `head`, the first bytes of a file, says.
    pub fn by_head(head: &[u8]) -> Option<Kind> {
        if head.starts_with(b"PK\x03\x04") || head.starts_with(b"PK\x05\x06") {
            Some(Kind::Zip)
        } else if head.starts_with(b"7z\xBC\xAF\x27\x1C") {
            Some(Kind::SevenZ)
        } else if head.get(257..262) == Some(b"ustar") {
            Some(Kind::Tar)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    File,
    Dir,
    Symlink,
    Other,
}

#[derive(Debug, Clone)]
pub struct Entry {
    /// Relative path, already validated (normal components only).
    pub path: PathBuf,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub mode: u32,
    pub kind: EntryKind,
}

/// An open archive, to list and extract entries.
pub struct Reader {
    path: PathBuf,
    kind: Kind,
    zip: Option<zip::ZipArchive<BufReader<File>>>,
    /// Path → index in the ZIP.
    zip_index: HashMap<PathBuf, usize>,
    sevenz: Option<sevenz_rust2::ArchiveReader<File>>,
    /// Path → name of the entry in the 7z, and its kind.
    sevenz_index: HashMap<PathBuf, (String, EntryKind)>,
    /// In a plain TAR: path → where its data starts, its size, and its kind,
    /// to read an entry without the ones before it.
    tar_index: Option<HashMap<PathBuf, (u64, u64, EntryKind)>>,
    /// Whether a [`Listing`] was cancelled, and how far it got.
    watch: Arc<Watch>,
}

impl Reader {
    /// Opens `path` as the archive its name says, or failing that its first
    /// bytes ([`Kind::of`]): every reopening of an `.xlsx` opened with Alt+F5
    /// (to copy, view or search an entry) finds it a ZIP again.
    pub fn open(path: &Path) -> io::Result<Self> {
        let kind = Kind::of(path).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "not a supported archive")
        })?;
        Self::open_as(path, kind)
    }

    /// Opens `path` as an archive of `kind`, whatever its name says: a comic
    /// (`.cbz`) is a ZIP known by its first bytes.
    pub fn open_as(path: &Path, kind: Kind) -> io::Result<Self> {
        let mut reader = Reader {
            path: path.to_path_buf(),
            kind,
            zip: None,
            zip_index: HashMap::new(),
            sevenz: None,
            sevenz_index: HashMap::new(),
            tar_index: None,
            watch: Arc::default(),
        };
        match kind {
            Kind::Zip => {
                let file = BufReader::new(File::open(path)?);
                reader.zip = Some(zip::ZipArchive::new(file).map_err(io::Error::other)?);
            }
            Kind::SevenZ => {
                let file = File::open(path)?;
                let password = sevenz_rust2::Password::empty();
                let sevenz =
                    sevenz_rust2::ArchiveReader::new(file, password).map_err(sevenz_error)?;
                reader.sevenz = Some(sevenz);
            }
            _ => {}
        }
        Ok(reader)
    }

    /// A 7z whose blocks hold more than one entry each: an entry is read by
    /// decompressing its block from the start.
    pub fn is_solid(&self) -> bool {
        self.sevenz.as_ref().is_some_and(|s| s.archive().is_solid)
    }

    /// All valid entries of the archive.
    pub fn list(&mut self) -> io::Result<Vec<Entry>> {
        match self.kind {
            Kind::Zip => self.list_zip(),
            Kind::SevenZ => self.list_7z(),
            _ => {
                let mut entries = Vec::new();
                let mut limit = ListLimit::new(self.watch.clone());
                self.each_tar_entry(|entry, _| {
                    limit.count(&entry.path)?;
                    entries.push(entry);
                    Ok(true)
                })?;
                Ok(entries)
            }
        }
    }

    /// Writes the contents of `entry` to `out`, up to `limit` bytes.
    /// Returns how many bytes were written.
    ///
    /// A plain TAR, and a 7z that is not solid, go straight to the entry
    /// (one of at most [`DIRECT_MAX`] bytes, in the 7z). In a compressed
    /// TAR or a solid 7z the entries before this one are decompressed too.
    /// With a `limit` (a preview), that stops at [`MAX_SKIP`] bytes:
    /// a huge entry at the start would hold the screen up. Between blocks,
    /// `out.flush()` failing stops it as well (see [`Streamed`]).
    pub fn extract(&mut self, entry: &Path, out: &mut dyn Write, limit: u64) -> io::Result<u64> {
        let mut skipped = 0u64;
        let mut skip_past = |size: u64| {
            skipped = skipped.saturating_add(size);
            if limit != u64::MAX && skipped > MAX_SKIP {
                return Err(io::Error::other(
                    "too deep inside the archive to preview; copy it out to see it",
                ));
            }
            Ok(())
        };
        match self.kind {
            Kind::Zip => {
                if self.zip_index.is_empty() {
                    self.list_zip()?;
                }
                let index = *self.zip_index.get(entry).ok_or_else(not_found)?;
                let zip = self.zip.as_mut().expect("zip archive is open");
                let mut file = zip.by_index(index).map_err(io::Error::other)?;
                if file.is_symlink() {
                    return Err(symlink_error());
                }
                io::copy(&mut (&mut file).take(limit), out)
            }
            Kind::SevenZ => {
                if self.sevenz_index.is_empty() {
                    self.list_7z()?;
                }
                let (name, kind) = self.sevenz_index.get(entry).ok_or_else(not_found)?.clone();
                if kind == EntryKind::Symlink {
                    return Err(symlink_error());
                }
                let sevenz = self.sevenz.as_mut().expect("7z archive is open");
                // One entry to a block: its block alone is decompressed.
                let size = sevenz
                    .archive()
                    .files
                    .iter()
                    .find(|f| f.name() == name)
                    .map_or(u64::MAX, |f| f.size());
                if !sevenz.archive().is_solid && size <= DIRECT_MAX {
                    // Nobody wants it any more: nothing is read.
                    out.flush()?;
                    let data = sevenz.read_file(&name).map_err(sevenz_error)?;
                    let take = data.len().min(usize::try_from(limit).unwrap_or(usize::MAX));
                    out.write_all(&data[..take])?;
                    return Ok(take as u64);
                }
                let mut written = None;
                // Solid archives only decode in order: walks up to the entry,
                // reading through the ones before it (in a solid block they
                // share one stream, so an unread entry would shift the next).
                // Once found, every entry after it says stop at once: the
                // reader of sevenz-rust2 0.24 goes on to the blocks that
                // follow whatever the callback says, and would decompress
                // the rest of the archive.
                //
                // A preview decodes in one thread: in several (the default,
                // one per core) the decoder of LZMA2 goes on through the
                // whole block ahead of the entry wanted, and the cover of a
                // solid comic of 49 MB took 1.4 s instead of 10 ms.
                if limit != u64::MAX {
                    sevenz.set_thread_count(1);
                }
                sevenz
                    .for_each_entries(|info, data| {
                        if written.is_some() {
                            return Ok(false);
                        }
                        if info.name() != name {
                            skip_past(info.size())?;
                            read_through(data, out)?;
                            return Ok(true);
                        }
                        written = Some(io::copy(&mut data.take(limit), out)?);
                        Ok(false)
                    })
                    .map_err(sevenz_error)?;
                written.ok_or_else(not_found)
            }
            Kind::Tar => {
                out.flush()?;
                if self.tar_index.is_none() {
                    self.tar_index = Some(self.index_tar()?);
                }
                let index = self.tar_index.as_ref().expect("indexed above");
                let &(at, size, kind) = index.get(entry).ok_or_else(not_found)?;
                if kind == EntryKind::Symlink {
                    return Err(symlink_error());
                }
                let mut file = File::open(&self.path)?;
                file.seek(SeekFrom::Start(at))?;
                // The size the header says is the most read: past the end of
                // the file, less comes.
                io::copy(&mut file.take(size.min(limit)), out)
            }
            _ => {
                let mut written = None;
                self.each_tar_entry(|info, data| {
                    if info.path != entry {
                        skip_past(info.size)?;
                        read_through(data, out)?;
                        return Ok(true);
                    }
                    if info.kind == EntryKind::Symlink {
                        return Err(symlink_error());
                    }
                    written = Some(io::copy(&mut data.take(limit), out)?);
                    Ok(false)
                })?;
                written.ok_or_else(not_found)
            }
        }
    }

    fn list_zip(&mut self) -> io::Result<Vec<Entry>> {
        let zip = self.zip.as_mut().expect("zip archive is open");
        let mut entries = Vec::new();
        let mut limit = ListLimit::new(self.watch.clone());
        self.zip_index.clear();
        for i in 0..zip.len() {
            let file = zip.by_index_raw(i).map_err(io::Error::other)?;
            // `enclosed_name` already rejects ".." and absolute paths.
            let Some(path) = file.enclosed_name().filter(|p| is_safe(p)) else {
                continue;
            };
            limit.count(&path)?;
            let kind = if file.is_dir() {
                EntryKind::Dir
            } else if file.is_symlink() {
                EntryKind::Symlink
            } else {
                EntryKind::File
            };
            let modified = file.last_modified().and_then(|t| {
                let date =
                    NaiveDate::from_ymd_opt(t.year().into(), t.month().into(), t.day().into())?;
                let time =
                    date.and_hms_opt(t.hour().into(), t.minute().into(), t.second().into())?;
                Local
                    .from_local_datetime(&time)
                    .single()
                    .map(SystemTime::from)
            });
            self.zip_index.insert(path.clone(), i);
            entries.push(Entry {
                path,
                size: file.size(),
                modified,
                mode: file.unix_mode().unwrap_or(0o644) & 0o7777,
                kind,
            });
        }
        Ok(entries)
    }

    fn list_7z(&mut self) -> io::Result<Vec<Entry>> {
        let sevenz = self.sevenz.as_ref().expect("7z archive is open");
        let mut entries = Vec::new();
        let mut limit = ListLimit::new(self.watch.clone());
        self.sevenz_index.clear();
        for file in &sevenz.archive().files {
            if file.is_anti_item() {
                continue;
            }
            let Some(path) = sevenz_path(file.name()) else {
                continue;
            };
            limit.count(&path)?;
            // Unix permissions, when the archive keeps them, are in the high
            // 16 bits of the attributes (7-Zip's convention, flag 0x8000).
            let unix = (file.has_windows_attributes && file.windows_attributes & 0x8000 != 0)
                .then_some(file.windows_attributes >> 16);
            let kind = if file.is_directory() {
                EntryKind::Dir
            } else if unix.is_some_and(|m| m & 0o170000 == 0o120000) {
                EntryKind::Symlink
            } else {
                EntryKind::File
            };
            self.sevenz_index
                .insert(path.clone(), (file.name().to_string(), kind));
            entries.push(Entry {
                path,
                size: file.size(),
                modified: file
                    .has_last_modified_date
                    .then(|| file.last_modified_date().into()),
                mode: unix.map_or(0o644, |m| m & 0o7777),
                kind,
            });
        }
        Ok(entries)
    }

    /// Where the data of each valid entry of a plain TAR starts, its size and
    /// its kind, read by seeking from header to header: the data is never
    /// read.
    fn index_tar(&self) -> io::Result<HashMap<PathBuf, (u64, u64, EntryKind)>> {
        let mut archive = tar::Archive::new(File::open(&self.path)?);
        let mut limit = ListLimit::new(self.watch.clone());
        let mut index = HashMap::new();
        for item in archive.entries_with_seek()? {
            let item = item?;
            let header = item.header();
            let Ok(path) = item.path().map(|p| p.into_owned()) else {
                continue;
            };
            let path: PathBuf = path
                .components()
                .filter(|c| *c != Component::CurDir)
                .collect();
            if path.as_os_str().is_empty() || !is_safe(&path) {
                continue;
            }
            limit.count(&path)?;
            let kind = match header.entry_type() {
                tar::EntryType::Regular | tar::EntryType::Continuous => EntryKind::File,
                tar::EntryType::Directory => EntryKind::Dir,
                tar::EntryType::Symlink => EntryKind::Symlink,
                _ => EntryKind::Other,
            };
            index.insert(path, (item.raw_file_position(), item.size(), kind));
        }
        Ok(index)
    }

    /// Walks the TAR from the start, calling `f` with each valid entry and its
    /// contents; `f` returns `false` to stop.
    fn each_tar_entry(
        &self,
        f: impl FnMut(Entry, &mut dyn Read) -> io::Result<bool>,
    ) -> io::Result<()> {
        // An xz dictionary or zstd window over the limit gets a clear message.
        self.walk_tar(f)
            .map_err(|e| crate::decompress::clear_memory_error(e, crate::decompress::VIEW_DICT))
    }

    fn walk_tar(
        &self,
        mut f: impl FnMut(Entry, &mut dyn Read) -> io::Result<bool>,
    ) -> io::Result<()> {
        // Checked on both sides of the decompressor: one that spins on empty
        // blocks produces nothing, and a bomb reads next to nothing.
        let file = BufReader::new(Watched {
            inner: File::open(&self.path)?,
            watch: self.watch.clone(),
            output: false,
        });
        let reader: Box<dyn Read> = match self.kind {
            Kind::TarGz => Box::new(flate2::read::GzDecoder::new(file)),
            Kind::TarXz => Box::new(crate::decompress::xz_reader(
                file,
                crate::decompress::VIEW_DICT,
            )),
            Kind::TarBz2 => Box::new(bzip2::read::MultiBzDecoder::new(file)),
            Kind::TarZst => Box::new(crate::decompress::zstd_reader(
                file,
                crate::decompress::VIEW_DICT,
            )?),
            _ => Box::new(file),
        };
        let mut archive = tar::Archive::new(Watched {
            inner: reader,
            watch: self.watch.clone(),
            output: true,
        });
        for item in archive.entries()? {
            let mut item = item?;
            let header = item.header();
            let Ok(path) = item.path().map(|p| p.into_owned()) else {
                continue;
            };
            let path: PathBuf = path
                .components()
                .filter(|c| *c != Component::CurDir)
                .collect();
            if path.as_os_str().is_empty() || !is_safe(&path) {
                continue;
            }
            let kind = match header.entry_type() {
                tar::EntryType::Regular | tar::EntryType::Continuous => EntryKind::File,
                tar::EntryType::Directory => EntryKind::Dir,
                tar::EntryType::Symlink => EntryKind::Symlink,
                _ => EntryKind::Other,
            };
            let entry = Entry {
                path,
                size: header.size().unwrap_or(0),
                modified: header
                    .mtime()
                    .ok()
                    .map(|s| SystemTime::UNIX_EPOCH + Duration::from_secs(s)),
                mode: header.mode().unwrap_or(0o644) & 0o7777,
                kind,
            };
            if !f(entry, &mut item)? {
                break;
            }
        }
        Ok(())
    }
}

/// The most entries an archive may list, and the most their paths may add up
/// to: a few KiB of compressed headers could otherwise fill the memory.
pub const MAX_ENTRIES: usize = if cfg!(test) { 1000 } else { 1_000_000 };
const MAX_PATH_BYTES: usize = if cfg!(test) {
    64 * 1024
} else {
    256 * 1024 * 1024
};

/// Counts the entries of one listing against the limits above.
struct ListLimit {
    entries: usize,
    path_bytes: usize,
    watch: Arc<Watch>,
}

impl ListLimit {
    fn new(watch: Arc<Watch>) -> Self {
        Self {
            entries: 0,
            path_bytes: 0,
            watch,
        }
    }

    fn count(&mut self, path: &Path) -> io::Result<()> {
        self.entries += 1;
        self.path_bytes = self.path_bytes.saturating_add(path.as_os_str().len());
        self.watch.entries.store(self.entries, Ordering::Relaxed);
        if self.entries > MAX_ENTRIES || self.path_bytes > MAX_PATH_BYTES {
            return Err(io::Error::other(format!(
                "too many entries to list (the limit is {MAX_ENTRIES})"
            )));
        }
        Ok(())
    }
}

/// What a [`Listing`] shares with its thread.
#[derive(Default)]
struct Watch {
    cancelled: AtomicBool,
    bytes: AtomicU64,
    entries: AtomicUsize,
}

/// A reader that stops once the listing is cancelled.
struct Watched<R> {
    inner: R,
    watch: Arc<Watch>,
    /// The decompressed side, the one that counts as progress.
    output: bool,
}

impl<R: Read> Read for Watched<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.watch.cancelled.load(Ordering::Relaxed) {
            return Err(io::Error::other("cancelled"));
        }
        let n = self.inner.read(buf)?;
        if self.output {
            self.watch.bytes.fetch_add(n as u64, Ordering::Relaxed);
        }
        Ok(n)
    }
}

/// An archive being listed in another thread: entering a compressed TAR means
/// decompressing all of it, and that must not hold the screen up. Dropping
/// this cancels it.
pub struct Listing<T> {
    rx: Receiver<io::Result<T>>,
    watch: Arc<Watch>,
}

impl<T: Send + 'static> Listing<T> {
    /// Opens and lists `path`, then runs `build` on the entries, all in the
    /// thread, so a huge listing does not hold the screen up either.
    pub fn start(path: &Path, build: impl FnOnce(Vec<Entry>) -> T + Send + 'static) -> Self {
        Self::start_with(path, None, build)
    }

    /// As [`start`](Self::start), opening `path` as an archive of `kind`.
    pub fn start_as(
        path: &Path,
        kind: Kind,
        build: impl FnOnce(Vec<Entry>) -> T + Send + 'static,
    ) -> Self {
        Self::start_with(path, Some(kind), build)
    }

    fn start_with(
        path: &Path,
        kind: Option<Kind>,
        build: impl FnOnce(Vec<Entry>) -> T + Send + 'static,
    ) -> Self {
        let (tx, rx) = mpsc::channel();
        let watch = Arc::new(Watch::default());
        let shared = watch.clone();
        let path = path.to_path_buf();
        std::thread::spawn(move || {
            let result = crate::panic_guard::catch(|| {
                let mut reader = match kind {
                    Some(kind) => Reader::open_as(&path, kind)?,
                    None => Reader::open(&path)?,
                };
                reader.watch = shared;
                Ok(build(reader.list()?))
            })
            .unwrap_or_else(|| Err(io::Error::other("the archive is corrupt")));
            let _ = tx.send(result);
        });
        Self { rx, watch }
    }
}

impl<T> Listing<T> {
    /// The result, once there is one.
    pub fn poll(&mut self) -> Option<io::Result<T>> {
        match self.rx.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Err(io::Error::other("reading stopped"))),
        }
    }

    /// Entries found and bytes decompressed so far.
    pub fn progress(&self) -> (usize, u64) {
        (
            self.watch.entries.load(Ordering::Relaxed),
            self.watch.bytes.load(Ordering::Relaxed),
        )
    }
}

impl<T> Drop for Listing<T> {
    fn drop(&mut self) {
        self.watch.cancelled.store(true, Ordering::Relaxed);
    }
}

/// Writer of the archive being created.
enum Writer {
    Zip(Box<zip::ZipWriter<File>>),
    Tar(tar::Builder<File>),
    TarGz(Box<tar::Builder<flate2::write::GzEncoder<File>>>),
}

/// Name inside an archive for a relative path: always with `/`, as ZIP and
/// TAR require (on Windows, `Path` uses `\`).
pub fn entry_name(relative: &Path) -> String {
    let parts: Vec<_> = relative.iter().map(|c| c.to_string_lossy()).collect();
    parts.join("/")
}

/// How much of the entries before the wanted one a preview decompresses
/// before giving up.
pub const MAX_SKIP: u64 = if cfg!(test) {
    1024 * 1024
} else {
    64 * 1024 * 1024
};

/// The path of the entry of a 7z named `name`, if it is one that may be
/// listed (never `..` or absolute).
pub fn sevenz_path(name: &str) -> Option<PathBuf> {
    // Archives made on Windows may use `\`.
    let path: PathBuf = Path::new(&name.replace('\\', "/"))
        .components()
        .filter(|c| *c != Component::CurDir)
        .collect();
    (!path.as_os_str().is_empty() && is_safe(&path)).then_some(path)
}

/// The largest entry of a 7z that is not solid read straight from its block:
/// it is read whole into the memory first.
pub const DIRECT_MAX: u64 = 64 * 1024 * 1024;

/// Reads an entry that comes before the wanted one, checking first and
/// between blocks that someone still wants the result: an archive of many
/// empty entries has no block to check between.
fn read_through(data: &mut dyn Read, out: &mut dyn Write) -> io::Result<()> {
    out.flush()?;
    let mut buf = vec![0; 64 * 1024];
    while data.read(&mut buf)? > 0 {
        out.flush()?;
    }
    Ok(())
}

/// Size of the blocks sent from the extracting thread.
const BLOCK: usize = 256 * 1024;

/// An archive being extracted in another thread.
pub struct Extractor {
    requests: mpsc::Sender<(PathBuf, Pipe)>,
}

impl Extractor {
    /// Opens `archive` in the thread too: a 7z or a ZIP reads its index on
    /// opening. If that fails, each entry asked for gets the error.
    pub fn open(archive: &Path) -> Self {
        let archive = archive.to_path_buf();
        let (requests, queue) = mpsc::channel::<(PathBuf, Pipe)>();
        std::thread::spawn(move || {
            let mut reader = Reader::open(&archive);
            for (entry, mut pipe) in queue {
                let result = match &mut reader {
                    Ok(reader) => reader.extract(&entry, &mut pipe, u64::MAX),
                    Err(e) => Err(io::Error::new(e.kind(), e.to_string())),
                };
                pipe.finish(result);
            }
        });
        Extractor { requests }
    }

    /// The contents of `entry`, as the thread extracts them (after the
    /// entries asked for before).
    pub fn extract(&self, entry: &Path) -> Streamed {
        let (tx, rx) = mpsc::sync_channel(4);
        let gone = Arc::new(AtomicBool::new(false));
        let pipe = Pipe {
            tx,
            block: Vec::new(),
            gone: gone.clone(),
        };
        if let Err(mpsc::SendError((_, pipe))) = self.requests.send((entry.to_path_buf(), pipe)) {
            pipe.finish(Err(io::Error::other("extraction stopped")));
        }
        Streamed {
            rx,
            block: Vec::new(),
            pos: 0,
            gone,
            wait: None,
        }
    }
}

/// How long a search waits for a block before giving the screen back.
const SEARCH_WAIT: Duration = Duration::from_millis(20);

/// Reads entries of `archive` for a search: streamed, never whole in memory, and
/// from one thread that opens the archive once. An entry slow to decompress
/// answers `WouldBlock` instead of holding the screen up.
pub fn search_opener(archive: &Path) -> crate::search::Opener {
    search_opener_for_a_thread(archive)
}

/// An opener that can go to another thread.
pub type ThreadOpener = Box<dyn Fn(&Path) -> io::Result<Box<dyn BufRead>> + Send>;

/// [`search_opener`] for who reads in a thread of its own (a whole query).
pub fn search_opener_for_a_thread(archive: &Path) -> ThreadOpener {
    let root = archive.to_path_buf();
    let extractor = Extractor::open(archive);
    Box::new(move |path: &Path| {
        let entry = path.strip_prefix(&root).unwrap_or(path);
        let data = extractor.extract(entry).waiting_at_most(SEARCH_WAIT);
        Ok(Box::new(BufReader::new(data)) as Box<dyn BufRead>)
    })
}

/// The extracting thread's end: sends what is written in blocks, and fails
/// once nobody reads (the copy was cancelled), which stops the extraction.
struct Pipe {
    tx: SyncSender<io::Result<Vec<u8>>>,
    block: Vec<u8>,
    gone: Arc<AtomicBool>,
}

impl Pipe {
    fn finish(mut self, result: io::Result<u64>) {
        let last = match result {
            Ok(_) => Ok(std::mem::take(&mut self.block)),
            Err(e) => Err(e),
        };
        let _ = self.tx.send(last);
    }
}

impl Write for Pipe {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.flush()?;
        self.block.extend_from_slice(buf);
        if self.block.len() >= BLOCK {
            let block = std::mem::take(&mut self.block);
            self.tx
                .send(Ok(block))
                .map_err(|_| io::Error::from(io::ErrorKind::BrokenPipe))?;
        }
        Ok(buf.len())
    }

    /// Only tells whether anyone is still reading.
    fn flush(&mut self) -> io::Result<()> {
        if self.gone.load(Ordering::Relaxed) {
            return Err(io::Error::from(io::ErrorKind::BrokenPipe));
        }
        Ok(())
    }
}

/// An entry's contents as another thread extracts them. Dropping it stops
/// the extraction.
pub struct Streamed {
    rx: Receiver<io::Result<Vec<u8>>>,
    block: Vec<u8>,
    pos: usize,
    gone: Arc<AtomicBool>,
    wait: Option<Duration>,
}

impl Streamed {
    /// Instead of waiting for the next block, gives up after `wait` with
    /// `WouldBlock`: a copy in steps keeps the screen responsive.
    pub fn waiting_at_most(mut self, wait: Duration) -> Self {
        self.wait = Some(wait);
        self
    }
}

impl Read for Streamed {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        while self.pos == self.block.len() {
            let next = match self.wait {
                None => self.rx.recv().ok(),
                Some(wait) => match self.rx.recv_timeout(wait) {
                    Ok(next) => Some(next),
                    Err(RecvTimeoutError::Timeout) => {
                        return Err(io::Error::from(io::ErrorKind::WouldBlock));
                    }
                    Err(RecvTimeoutError::Disconnected) => None,
                },
            };
            match next {
                Some(Ok(block)) if block.is_empty() => return Ok(0),
                Some(Ok(block)) => (self.block, self.pos) = (block, 0),
                Some(Err(e)) => return Err(e),
                None => return Ok(0),
            }
        }
        let n = buf.len().min(self.block.len() - self.pos);
        buf[..n].copy_from_slice(&self.block[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

impl Drop for Streamed {
    fn drop(&mut self) {
        self.gone.store(true, Ordering::Relaxed);
    }
}

/// A file to put in the archive: the path on disk and the name inside it.
pub struct ArchiveItem {
    pub path: PathBuf,
    pub name: String,
    pub size: u64,
}

/// What an entry written to the archive must read back as.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Wrote {
    File {
        size: u64,
        sha: [u8; 32],
    },
    /// A symbolic link, with its target as stored.
    Link(Vec<u8>),
    /// Anything else (a FIFO in a TAR): only its name is checked.
    Other,
    /// Add: an entry of the old ZIP, copied without decompressing it. Its
    /// size, CRC-32 and compressed size are checked, and its compressed
    /// bytes read back to the end.
    ZipCopied {
        name: Vec<u8>,
        size: u64,
        crc: u32,
        packed: u64,
    },
    /// Add: a record of the old TAR, copied as bytes: the SHA-256 of all of
    /// them (headers, data and padding) is checked.
    TarCopied {
        name: Vec<u8>,
        sha: [u8; 32],
    },
}

/// Add: the archive already at the destination, whose entries go into the
/// new one after the new files.
enum Old {
    Zip {
        zip: Box<zip::ZipArchive<BufReader<File>>>,
        next: usize,
    },
    Tar {
        records: tar_records::Records<Box<dyn Read>>,
        /// The record being copied, whose data is not all in yet: its
        /// name, the hash of its bytes so far, and whether it is an entry.
        open: Option<(Vec<u8>, sha2::Sha256, bool)>,
        /// The data of a record left out is being passed over.
        skipping: bool,
    },
}

/// How much of one TAR record's data is copied before looking at the
/// time: a hostile `.tar.gz` may decompress to terabytes in one entry.
const COPY_SLICE: u64 = if cfg!(test) {
    64 * 1024
} else {
    4 * 1024 * 1024
};

/// Where an [`ArchiveJob`] is.
enum Phase {
    Writing,
    /// The archive is closed and being read back in another thread.
    Checking {
        rx: Receiver<Result<(), String>>,
        thread: Option<std::thread::JoinHandle<()>>,
    },
    /// Done: the archive may get its name, or must go, and why.
    Checked(Result<(), String>),
}

/// Creation of a ZIP/TAR (F5), one file at a time, in a temporary file that only
/// gets its final name at the end: cancelling or failing does not leave a
/// half-written archive.
///
/// Each file is hashed as it goes in. Once all are in, the temporary file is
/// read back from the disk, in another thread, and must hold exactly the
/// entries written, with the same names, sizes and SHA-256, before it gets its
/// name: what is created always opens, and holds what was read.
pub struct ArchiveJob {
    writer: Option<Writer>,
    kind: Kind,
    items: Vec<ArchiveItem>,
    next: usize,
    pub dest: PathBuf,
    tmp: PathBuf,
    pub done_bytes: u64,
    pub total_bytes: u64,
    /// Files left out, with the reason.
    pub errors: Vec<String>,
    /// Files that changed while they were read: the archive holds what was read.
    pub changed: Vec<String>,
    wrote: Vec<(String, Wrote)>,
    /// The items that went in (by index), what each was before it was read,
    /// and whether it changed while read: what a move may delete.
    went_in: Vec<(usize, Snap, bool)>,
    /// Replace: the archive already at `dest`, as it was when this began.
    /// It gives way only to a checked archive, and only if still so.
    replaces: Option<Snap>,
    /// Add: the entries of the old archive still to copy.
    old: Option<Old>,
    /// Add: whether this adds to the archive at `dest`.
    adds: bool,
    /// The ZIP comment, kept from the old archive.
    comment: Vec<u8>,
    /// Add: old entries copied, left out for a new entry of the same name,
    /// and copied with a name Xylem does not list (`..`, absolute).
    pub copied: usize,
    pub replaced: usize,
    pub unlisted: usize,
    phase: Phase,
    /// The check's progress, and its stop.
    watch: Arc<Watch>,
    check_total: u64,
    /// Tests: changes the closed archive before it is read back.
    #[cfg(test)]
    pub(crate) tamper: Option<fn(&Path)>,
}

impl ArchiveJob {
    /// The format of an archive named `dest`, or why it cannot be created.
    fn kind_of(dest: &Path) -> io::Result<Kind> {
        // Reads more formats than it creates.
        let creatable = |k: &Kind| matches!(k, Kind::Zip | Kind::Tar | Kind::TarGz);
        Kind::detect(dest).filter(creatable).ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "use a name ending in .zip, .tar, .tar.gz or .tgz",
            )
        })
    }

    /// Whether an archive can be named `dest`, before anything is written.
    pub fn check_name(dest: &Path) -> io::Result<()> {
        Self::kind_of(dest).map(drop)
    }

    /// Whether the file at `dest` may be replaced by a new archive: a
    /// regular file with one name. A link would become a file, and a file
    /// with other hard links would leave them with the old contents.
    pub fn check_replace(dest: &Path) -> io::Result<()> {
        Self::replaceable(dest).map(drop)
    }

    fn replaceable(dest: &Path) -> io::Result<std::fs::Metadata> {
        let meta = std::fs::symlink_metadata(dest)?;
        let refuse = |why: &str| Err(io::Error::other(why.to_string()));
        if meta.is_symlink() {
            return refuse("it is a symbolic link");
        }
        if !meta.is_file() {
            return refuse("it is not a file");
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            if meta.nlink() > 1 {
                return refuse("it has other hard links");
            }
        }
        Ok(meta)
    }

    /// A new archive that takes the place of the file at `dest` once it is
    /// checked, with that file's permissions. If the file changes meanwhile,
    /// it stays and the new archive is dropped.
    pub fn replacing(dest: &Path, items: Vec<ArchiveItem>) -> io::Result<Self> {
        let old = Self::replaceable(dest)?;
        let mut job = Self::new(dest, items)?;
        if let Err(e) = std::fs::set_permissions(&job.tmp, old.permissions()) {
            let _ = std::fs::remove_file(&job.tmp);
            return Err(e);
        }
        job.replaces = Some(Snap::of(&old));
        Ok(job)
    }

    /// Whether the archive takes the place of a file already there.
    pub fn replaces(&self) -> bool {
        self.replaces.is_some()
    }

    /// Whether this adds to the archive at `dest`.
    pub fn adds(&self) -> bool {
        self.adds
    }

    /// Add: a new archive with the new files and then the entries of the
    /// archive at `dest`, copied as they are (an entry with the name of a
    /// new file is left out), that takes its place once checked. The old
    /// archive must be what its name says, by its contents, and is never
    /// written to.
    pub fn adding(dest: &Path, items: Vec<ArchiveItem>) -> io::Result<Self> {
        let old_meta = Self::replaceable(dest)?;
        let kind = Self::kind_of(dest)?;
        let new_bytes: u64 = items.iter().map(|i| i.size).sum();
        let needs = old_meta.len().saturating_add(new_bytes);
        if let Some(space) = dest.parent().and_then(|d| {
            crate::platform::disk_space(if d.as_os_str().is_empty() {
                Path::new(".")
            } else {
                d
            })
        }) && space.available < needs
        {
            return Err(io::Error::other(format!(
                "it needs {} free for the new archive, and there are {}",
                crate::info::human(needs),
                crate::info::human(space.available)
            )));
        }
        let not = |what: &str, e: &dyn std::fmt::Display| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("it is not a {what} archive ({e})"),
            )
        };
        let open = || crate::platform::open_no_follow(dest);
        let (old, comment) = match kind {
            Kind::Zip => {
                let zip =
                    zip::ZipArchive::new(BufReader::new(open()?)).map_err(|e| not("ZIP", &e))?;
                if zip.len() > MAX_ENTRIES {
                    return Err(io::Error::other(format!(
                        "it holds more than {MAX_ENTRIES} entries"
                    )));
                }
                // The crate keeps only one of two entries of the same name:
                // copying would lose the other without a word.
                if zip.has_duplicate_names() {
                    return Err(io::Error::other(
                        "it holds two entries of the same name, and one would be lost",
                    ));
                }
                let comment = zip.comment().to_vec();
                let zip = Box::new(zip);
                (Old::Zip { zip, next: 0 }, comment)
            }
            _ => {
                let input = |file: File| -> Box<dyn Read> {
                    let file = BufReader::new(file);
                    match kind {
                        Kind::Tar => Box::new(file),
                        _ => Box::new(flate2::read::MultiGzDecoder::new(file)),
                    }
                };
                // The first record must read: a ZIP named .tar is not one.
                tar_records::Records::new(input(open()?))
                    .next()
                    .map_err(|e| not("TAR", &e))?;
                let records = tar_records::Records::new(input(open()?));
                (
                    Old::Tar {
                        records,
                        open: None,
                        skipping: false,
                    },
                    Vec::new(),
                )
            }
        };
        let mut job = Self::new(dest, items)?;
        if let Err(e) = std::fs::set_permissions(&job.tmp, old_meta.permissions()) {
            let _ = std::fs::remove_file(&job.tmp);
            return Err(e);
        }
        if let Some(Writer::Zip(z)) = &mut job.writer
            && !comment.is_empty()
            && let Err(e) = z.set_raw_comment(comment.clone().into_boxed_slice())
        {
            job.cancel();
            return Err(io::Error::other(e));
        }
        job.replaces = Some(Snap::of(&old_meta));
        job.old = Some(old);
        job.adds = true;
        job.comment = comment;
        Ok(job)
    }

    /// Add: copies old entries until `budget` is exceeded; true once all
    /// are in. An error loses the new archive (never the old one).
    fn copy_old(&mut self, start: std::time::Instant, budget: Duration) -> Result<bool, String> {
        let new: std::collections::HashSet<Vec<u8>> = self
            .wrote
            .iter()
            .filter(|(_, w)| !matches!(w, Wrote::ZipCopied { .. } | Wrote::TarCopied { .. }))
            .map(|(name, _)| name.as_bytes().to_vec())
            .collect();
        let writer = self.writer.as_mut().expect("writer open until checked");
        let failed = |e: &dyn std::fmt::Display| format!("{}: {e}", self.dest.display());
        let Some(old) = &mut self.old else {
            return Ok(true);
        };
        loop {
            if self.copied + self.replaced > MAX_ENTRIES {
                return Err(failed(&format!("more than {MAX_ENTRIES} entries")));
            }
            match (&mut *old, &mut *writer) {
                (Old::Zip { zip, next }, Writer::Zip(z)) => {
                    if *next >= zip.len() {
                        return Ok(true);
                    }
                    let entry = zip.by_index_raw(*next).map_err(|e| failed(&e))?;
                    *next += 1;
                    let name = entry.name_raw().to_vec();
                    if new.contains(&name) {
                        self.replaced += 1;
                    } else {
                        if unlisted(&String::from_utf8_lossy(&name)) {
                            self.unlisted += 1;
                        }
                        let wrote = Wrote::ZipCopied {
                            name: name.clone(),
                            size: entry.size(),
                            crc: entry.crc32(),
                            packed: entry.compressed_size(),
                        };
                        z.raw_copy_file(entry).map_err(|e| failed(&e))?;
                        let lossy = String::from_utf8_lossy(&name).into_owned();
                        self.wrote.push((lossy, wrote));
                        self.copied += 1;
                    }
                }
                (
                    Old::Tar {
                        records,
                        open,
                        skipping,
                    },
                    w @ (Writer::Tar(_) | Writer::TarGz(_)),
                ) => {
                    use sha2::Digest;
                    if *skipping {
                        *skipping = !records
                            .copy_some(&mut io::sink(), &mut |_| {}, COPY_SLICE)
                            .map_err(|e| failed(&e))?;
                        if start.elapsed() >= budget {
                            return Ok(false);
                        }
                        continue;
                    }
                    let out: &mut dyn Write = match w {
                        Writer::Tar(t) => t.get_mut(),
                        Writer::TarGz(t) => t.get_mut(),
                        Writer::Zip(_) => unreachable!(),
                    };
                    if open.is_none() {
                        let Some(head) = records.next().map_err(|e| failed(&e))? else {
                            return Ok(true);
                        };
                        let name = String::from_utf8_lossy(&head.name).into_owned();
                        let link = String::from_utf8_lossy(&head.link).into_owned();
                        if head.flag == b'1' && new.contains(&head.link) {
                            return Err(format!(
                                "{name} in {} is a hard link to {link}, which the new {link} would change; nothing was added",
                                self.dest.display(),
                            ));
                        }
                        let entry = head.flag != b'g';
                        if entry && new.contains(&head.name) {
                            self.replaced += 1;
                            *skipping = true;
                            continue;
                        }
                        if entry && unlisted(&name) {
                            self.unlisted += 1;
                        }
                        let mut sha = sha2::Sha256::new();
                        sha.update(&head.bytes);
                        out.write_all(&head.bytes).map_err(|e| failed(&e))?;
                        *open = Some((head.name, sha, entry));
                    }
                    let (_, sha, _) = open.as_mut().expect("opened above");
                    let all = records
                        .copy_some(out, &mut |b| sha.update(b), COPY_SLICE)
                        .map_err(|e| failed(&e))?;
                    if all {
                        let (name, sha, entry) = open.take().expect("opened above");
                        if entry {
                            self.copied += 1;
                        }
                        let lossy = String::from_utf8_lossy(&name).into_owned();
                        let sha = sha.finalize().into();
                        self.wrote.push((lossy, Wrote::TarCopied { name, sha }));
                    }
                }
                _ => unreachable!("the old archive is of the new one's kind"),
            }
            if start.elapsed() >= budget {
                return Ok(false);
            }
        }
    }

    pub fn new(dest: &Path, items: Vec<ArchiveItem>) -> io::Result<Self> {
        let kind = Self::kind_of(dest)?;
        let (file, tmp) = crate::platform::create_tmp(dest)?;
        let writer = match kind {
            Kind::Zip => Writer::Zip(Box::new(zip::ZipWriter::new(file))),
            Kind::Tar => Writer::Tar(no_follow(tar::Builder::new(file))),
            Kind::TarGz => Writer::TarGz(Box::new(no_follow(tar::Builder::new(
                flate2::write::GzEncoder::new(file, flate2::Compression::default()),
            )))),
            _ => unreachable!("filtered by `creatable`"),
        };
        Ok(ArchiveJob {
            writer: Some(writer),
            kind,
            total_bytes: items.iter().map(|i| i.size).sum(),
            items,
            next: 0,
            dest: dest.to_path_buf(),
            tmp,
            done_bytes: 0,
            errors: Vec::new(),
            changed: Vec::new(),
            wrote: Vec::new(),
            went_in: Vec::new(),
            replaces: None,
            old: None,
            adds: false,
            comment: Vec::new(),
            copied: 0,
            replaced: 0,
            unlisted: 0,
            phase: Phase::Writing,
            watch: Arc::default(),
            check_total: 0,
            #[cfg(test)]
            tamper: None,
        })
    }

    pub fn total(&self) -> usize {
        self.items.len()
    }

    pub fn done(&self) -> usize {
        self.next
    }

    pub fn current(&self) -> Option<&str> {
        self.items.get(self.next).map(|i| i.name.as_str())
    }

    /// Whether the files are in and the archive is being read back.
    pub fn checking(&self) -> bool {
        matches!(self.phase, Phase::Checking { .. })
    }

    /// Bytes read back so far, and how many there are to read.
    pub fn check_progress(&self) -> (u64, u64) {
        (self.watch.bytes.load(Ordering::Relaxed), self.check_total)
    }

    /// Whether [`finish`](Self::finish) can be called.
    pub fn is_done(&self) -> bool {
        matches!(self.phase, Phase::Checked(_))
    }

    /// Adds files until `budget` is exceeded; once all are in, closes the
    /// archive and starts reading it back; then waits for that.
    pub fn step(&mut self, budget: std::time::Duration) {
        let start = std::time::Instant::now();
        if matches!(self.phase, Phase::Writing) {
            while self.next < self.items.len() {
                let item = &self.items[self.next];
                let writer = self.writer.as_mut().expect("writer open until checked");
                match add(writer, item) {
                    Ok((wrote, changed, snap)) => {
                        if changed {
                            self.changed.push(item.name.clone());
                        }
                        self.wrote.push((item.name.clone(), wrote));
                        self.went_in.push((self.next, snap, changed));
                    }
                    Err(Failed::Skipped(e)) => {
                        self.errors.push(format!("{}: {e}", item.path.display()));
                    }
                    Err(Failed::Broken(e)) => {
                        let why = format!("{}: {e}", item.path.display());
                        self.phase = Phase::Checked(Err(why));
                        return;
                    }
                }
                self.done_bytes += item.size;
                self.next += 1;
                if start.elapsed() >= budget {
                    return;
                }
            }
            match self.copy_old(start, budget) {
                Ok(true) => self.old = None,
                Ok(false) => return,
                Err(why) => {
                    self.phase = Phase::Checked(Err(why));
                    return;
                }
            }
            self.start_check();
        }
        if let Phase::Checking { rx, .. } = &self.phase {
            let result = match rx.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => Err("the check stopped".into()),
            };
            self.phase = Phase::Checked(result);
        }
    }

    /// Closes the archive and reads it back in another thread.
    fn start_check(&mut self) {
        let closed = match self.writer.take().expect("writer open until checked") {
            Writer::Zip(z) => z.finish().map(drop).map_err(io::Error::other),
            Writer::Tar(t) => t.into_inner().map(drop),
            Writer::TarGz(t) => t.into_inner().and_then(|gz| gz.finish()).map(drop),
        };
        if let Err(e) = closed {
            self.phase = Phase::Checked(Err(e.to_string()));
            return;
        }
        #[cfg(test)]
        if let Some(tamper) = self.tamper {
            tamper(&self.tmp);
        }
        let wrote = std::mem::take(&mut self.wrote);
        self.check_total = wrote
            .iter()
            .map(|(_, w)| match w {
                Wrote::File { size, .. } => *size,
                _ => 0,
            })
            .sum();
        let (tx, rx) = mpsc::channel();
        let (path, kind, watch) = (self.tmp.clone(), self.kind, self.watch.clone());
        let (adds, comment) = (self.adds, self.comment.clone());
        let thread = std::thread::spawn(move || {
            let check = || {
                if adds && matches!(kind, Kind::Tar | Kind::TarGz) {
                    check_tar_records(&path, kind, &wrote, &watch)
                } else {
                    check_archive(&path, kind, &wrote, &comment, &watch)
                }
            };
            let result = crate::panic_guard::catch(check)
                .unwrap_or_else(|| Err("the archive cannot be read back".into()));
            let _ = tx.send(result);
        });
        self.phase = Phase::Checking {
            rx,
            thread: Some(thread),
        };
    }

    /// Once checked, for a move: the files that went in and are still as
    /// they were before being read (path and size), and the names of those
    /// that changed, meanwhile or since. The archive holds what was read, so
    /// only the first may be deleted.
    pub fn unchanged(&self) -> (Vec<(PathBuf, u64)>, Vec<String>) {
        let (mut same, mut kept) = (Vec::new(), Vec::new());
        for (i, snap, changed) in &self.went_in {
            let item = &self.items[*i];
            let now = std::fs::symlink_metadata(&item.path).ok();
            if !changed && now.is_some_and(|m| Snap::of(&m) == *snap) {
                same.push((item.path.clone(), item.size));
            } else {
                kept.push(item.name.clone());
            }
        }
        (same, kept)
    }

    /// Puts the archive in place if the check found it right; otherwise
    /// deletes it and says why.
    pub fn finish(mut self) -> io::Result<PathBuf> {
        let result = match std::mem::replace(&mut self.phase, Phase::Writing) {
            Phase::Checked(result) => result,
            _ => Err("not finished yet".into()),
        };
        // Still open only when a file broke the writing.
        self.writer = None;
        // The name must still be free, or still hold the file to replace.
        let place = |dest: &Path, replaces: &Option<Snap>| {
            let now = std::fs::symlink_metadata(dest).ok().map(|m| Snap::of(&m));
            match (replaces, now) {
                (None, None) => Ok(()),
                (Some(old), Some(now)) if *old == now => Ok(()),
                (None, Some(_)) => Err(format!("{} appeared meanwhile", dest.display())),
                (Some(_), _) => Err(format!(
                    "{} changed meanwhile, and was kept",
                    dest.display()
                )),
            }
        };
        match result
            .and_then(|()| place(&self.dest, &self.replaces))
            .map_err(io::Error::other)
            .and_then(|()| std::fs::rename(&self.tmp, &self.dest))
        {
            Ok(()) => Ok(self.dest.clone()),
            Err(e) => {
                let _ = std::fs::remove_file(&self.tmp);
                Err(e)
            }
        }
    }

    /// Gives up: stops the check, if it is running, and deletes the temporary
    /// file.
    pub fn cancel(mut self) {
        self.watch.cancelled.store(true, Ordering::Relaxed);
        if let Phase::Checking { thread, .. } = &mut self.phase
            && let Some(thread) = thread.take()
        {
            // It stops at its next read; on Windows an open file cannot be deleted.
            let _ = thread.join();
        }
        self.writer = None;
        let _ = std::fs::remove_file(&self.tmp);
    }
}

fn no_follow<W: Write>(mut b: tar::Builder<W>) -> tar::Builder<W> {
    // Symlinks go in as links, not as the file they point to.
    b.follow_symlinks(false);
    b
}

/// Why a file did not go into the archive.
enum Failed {
    /// Left out, and the archive is still sound.
    Skipped(io::Error),
    /// Half written into a TAR, which cannot take an entry back: the archive
    /// is lost.
    Broken(io::Error),
}

/// The target of a link as an archive stores it.
fn link_bytes(target: &Path) -> Vec<u8> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        target.as_os_str().as_bytes().to_vec()
    }
    #[cfg(not(unix))]
    {
        target.to_string_lossy().into_owned().into_bytes()
    }
}

/// Whether the file is no longer as `before` said: another size or another
/// modification time.
fn changed_since(path: &Path, before: &std::fs::Metadata, read: u64) -> bool {
    read != before.len()
        || std::fs::symlink_metadata(path).is_ok_and(|now| {
            now.len() != before.len() || now.modified().ok() != before.modified().ok()
        })
}

/// What a file was before it was read: one that is no longer so (another
/// size, date, type or, on Unix, inode) is not deleted by a move.
#[derive(Debug, Clone, PartialEq)]
struct Snap {
    len: u64,
    modified: Option<std::time::SystemTime>,
    file_type: std::fs::FileType,
    #[cfg(unix)]
    inode: (u64, u64),
}

impl Snap {
    fn of(meta: &std::fs::Metadata) -> Self {
        Snap {
            len: meta.len(),
            modified: meta.modified().ok(),
            file_type: meta.file_type(),
            #[cfg(unix)]
            inode: {
                use std::os::unix::fs::MetadataExt;
                (meta.dev(), meta.ino())
            },
        }
    }
}

/// Adds one file: what it must read back as, whether it changed while it
/// was read, and what it was before.
fn add(writer: &mut Writer, item: &ArchiveItem) -> Result<(Wrote, bool, Snap), Failed> {
    let meta = std::fs::symlink_metadata(&item.path).map_err(Failed::Skipped)?;
    let snap = Snap::of(&meta);
    add_with(writer, item, &meta).map(|(wrote, changed)| (wrote, changed, snap))
}

fn add_with(
    writer: &mut Writer,
    item: &ArchiveItem,
    meta: &std::fs::Metadata,
) -> Result<(Wrote, bool), Failed> {
    match writer {
        Writer::Tar(t) => add_tar(t, item, meta),
        Writer::TarGz(t) => add_tar(t, item, meta),
        Writer::Zip(z) => {
            let mut opts = zip::write::SimpleFileOptions::default()
                .unix_permissions(crate::platform::unix_mode(meta) & 0o7777);
            if let Ok(t) = meta.modified() {
                use chrono::{Datelike, Timelike};
                let t = chrono::DateTime::<Local>::from(t);
                if let Ok(dt) = zip::DateTime::from_date_and_time(
                    t.year().clamp(1980, 2107) as u16,
                    t.month() as u8,
                    t.day() as u8,
                    t.hour() as u8,
                    t.minute() as u8,
                    t.second() as u8,
                ) {
                    opts = opts.last_modified_time(dt);
                }
            }
            if meta.is_symlink() {
                let target = std::fs::read_link(&item.path).map_err(Failed::Skipped)?;
                let target = target.to_string_lossy();
                z.add_symlink(&item.name, &*target, opts)
                    .map_err(|e| Failed::Skipped(io::Error::other(e)))?;
                return Ok((Wrote::Link(target.as_bytes().to_vec()), false));
            }
            if !meta.is_file() {
                // Opening a FIFO would wait for a writer that may never come.
                return Err(Failed::Skipped(io::Error::other("not a regular file")));
            }
            let mut file = File::open(&item.path).map_err(Failed::Skipped)?;
            z.start_file(&item.name, opts)
                .map_err(|e| Failed::Skipped(io::Error::other(e)))?;
            let mut hashed = Hashed::new(&mut file);
            match io::copy(&mut hashed, z.as_mut()) {
                Ok(size) => {
                    let sha = hashed.sha();
                    let changed = changed_since(&item.path, meta, size);
                    Ok((Wrote::File { size, sha }, changed))
                }
                Err(e) => match z.abort_file() {
                    Ok(()) => Err(Failed::Skipped(e)),
                    Err(_) => Err(Failed::Broken(e)),
                },
            }
        }
    }
}

fn add_tar<W: Write>(
    t: &mut tar::Builder<W>,
    item: &ArchiveItem,
    meta: &std::fs::Metadata,
) -> Result<(Wrote, bool), Failed> {
    if !meta.is_file() {
        let wrote = if meta.is_symlink() {
            Wrote::Link(link_bytes(
                &std::fs::read_link(&item.path).map_err(Failed::Skipped)?,
            ))
        } else {
            Wrote::Other
        };
        // Only a header: an error comes before anything is written.
        t.append_path_with_name(&item.path, &item.name)
            .map_err(Failed::Skipped)?;
        return Ok((wrote, false));
    }
    let file = File::open(&item.path).map_err(Failed::Skipped)?;
    let mut header = tar::Header::new_gnu();
    header.set_metadata_in_mode(meta, tar::HeaderMode::Complete);
    // The header says the size before the data: exactly that much goes in,
    // whatever the file does meanwhile (the crate copies all there is).
    let mut data = Exact {
        hashed: Hashed::new(file),
        left: meta.len(),
        short: false,
        touched: false,
    };
    if let Err(e) = t.append_data(&mut header, &item.name, &mut data) {
        return Err(if data.touched {
            Failed::Broken(e)
        } else {
            Failed::Skipped(e)
        });
    }
    let longer = data.hashed.inner.read(&mut [0]).is_ok_and(|n| n > 0);
    let changed = data.short || longer || changed_since(&item.path, meta, meta.len());
    let sha = data.hashed.sha();
    Ok((
        Wrote::File {
            size: meta.len(),
            sha,
        },
        changed,
    ))
}

/// A reader that hashes what goes through it.
struct Hashed<R> {
    inner: R,
    hash: sha2::Sha256,
}

impl<R> Hashed<R> {
    fn new(inner: R) -> Self {
        use sha2::Digest;
        Hashed {
            inner,
            hash: sha2::Sha256::new(),
        }
    }

    fn sha(&mut self) -> [u8; 32] {
        use sha2::Digest;
        std::mem::take(&mut self.hash).finalize().into()
    }
}

impl<R: Read> Read for Hashed<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        use sha2::Digest;
        let n = self.inner.read(buf)?;
        self.hash.update(&buf[..n]);
        Ok(n)
    }
}

/// Exactly `left` bytes of a file for a TAR entry: zeros after an early end
/// (the file shrank), and nothing past it (it grew).
struct Exact {
    hashed: Hashed<File>,
    left: u64,
    short: bool,
    touched: bool,
}

impl Read for Exact {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        use sha2::Digest;
        if self.left == 0 || buf.is_empty() {
            return Ok(0);
        }
        self.touched = true;
        let want = buf
            .len()
            .min(usize::try_from(self.left).unwrap_or(usize::MAX));
        let mut n = if self.short {
            0
        } else {
            self.hashed.read(&mut buf[..want])?
        };
        if n == 0 {
            self.short = true;
            buf[..want].fill(0);
            self.hashed.hash.update(&buf[..want]);
            n = want;
        }
        self.left -= n as u64;
        Ok(n)
    }
}

/// Reads the archive at `path` back and compares it with what was written,
/// entry by entry and in order.
fn check_archive(
    path: &Path,
    kind: Kind,
    wrote: &[(String, Wrote)],
    comment: &[u8],
    watch: &Watch,
) -> Result<(), String> {
    let cannot = |e: &dyn std::fmt::Display| format!("cannot read it back: {e}");
    let differs = |name: &str, what: &str| format!("the check found {name} {what}");
    let file = File::open(path).map_err(|e| cannot(&e))?;
    match kind {
        Kind::Zip => {
            let mut zip = zip::ZipArchive::new(BufReader::new(file)).map_err(|e| cannot(&e))?;
            if zip.len() != wrote.len() {
                return Err(format!(
                    "the check found {} entries, {} were written",
                    zip.len(),
                    wrote.len()
                ));
            }
            if zip.comment() != comment {
                return Err("the check found another archive comment".into());
            }
            for (i, (name, w)) in wrote.iter().enumerate() {
                if let Wrote::ZipCopied {
                    name: raw,
                    size,
                    crc,
                    packed,
                } = w
                {
                    let mut entry = zip.by_index_raw(i).map_err(|e| cannot(&e))?;
                    let same = entry.name_raw() == raw.as_slice()
                        && entry.size() == *size
                        && entry.crc32() == *crc
                        && entry.compressed_size() == *packed;
                    if !same {
                        return Err(differs(name, "not as copied"));
                    }
                    let mut counted = Counted(0);
                    io::copy(
                        &mut entry.by_ref().take(packed.saturating_add(1)),
                        &mut counted,
                    )
                    .map_err(|e| cannot(&e))?;
                    watch.bytes.fetch_add(counted.0, Ordering::Relaxed);
                    if counted.0 != *packed {
                        return Err(differs(name, "not as copied"));
                    }
                    continue;
                }
                let mut entry = zip.by_index(i).map_err(|e| cannot(&e))?;
                if entry.name_raw() != name.as_bytes() {
                    return Err(differs(name, "missing"));
                }
                let link = entry.is_symlink();
                match w {
                    Wrote::File { size, sha } => {
                        if link || entry.size() != *size {
                            return Err(differs(name, "with another size"));
                        }
                        let read = hash_back(&mut entry, *size, watch).map_err(|e| cannot(&e))?;
                        if read != Some(*sha) {
                            return Err(differs(name, "with other contents"));
                        }
                    }
                    Wrote::Link(target) => {
                        let mut stored = Vec::new();
                        let limit = target.len() as u64 + 1;
                        entry
                            .by_ref()
                            .take(limit)
                            .read_to_end(&mut stored)
                            .map_err(|e| cannot(&e))?;
                        if !link || stored != *target {
                            return Err(differs(name, "not the link written"));
                        }
                    }
                    Wrote::Other => {}
                    Wrote::ZipCopied { .. } => unreachable!("checked above"),
                    Wrote::TarCopied { .. } => return Err(differs(name, "in a ZIP")),
                }
            }
            Ok(())
        }
        Kind::Tar | Kind::TarGz => {
            let input: Box<dyn Read> = match kind {
                Kind::Tar => Box::new(BufReader::new(file)),
                _ => Box::new(flate2::read::GzDecoder::new(BufReader::new(file))),
            };
            let mut archive = tar::Archive::new(input);
            let mut entries = archive.entries().map_err(|e| cannot(&e))?;
            for (name, w) in wrote {
                let mut entry = match entries.next() {
                    Some(entry) => entry.map_err(|e| cannot(&e))?,
                    None => return Err(differs(name, "missing")),
                };
                if *entry.path_bytes() != *name.as_bytes() {
                    return Err(differs(name, "missing"));
                }
                let kind = entry.header().entry_type();
                match w {
                    Wrote::File { size, sha } => {
                        if !kind.is_file() || entry.size() != *size {
                            return Err(differs(name, "with another size"));
                        }
                        let read = hash_back(&mut entry, *size, watch).map_err(|e| cannot(&e))?;
                        if read != Some(*sha) {
                            return Err(differs(name, "with other contents"));
                        }
                    }
                    Wrote::Link(target) => {
                        let stored = entry.link_name_bytes();
                        if !kind.is_symlink() || stored.as_deref() != Some(target.as_slice()) {
                            return Err(differs(name, "not the link written"));
                        }
                    }
                    Wrote::Other => {}
                    Wrote::ZipCopied { .. } | Wrote::TarCopied { .. } => {
                        return Err(differs(name, "copied, in a new archive"));
                    }
                }
            }
            match entries.next() {
                None => Ok(()),
                Some(_) => Err(format!(
                    "the check found more than the {} entries written",
                    wrote.len()
                )),
            }
        }
        _ => Err(format!("cannot check a {kind:?} archive")),
    }
}

/// A writer that only counts.
struct Counted(u64);

impl Write for Counted {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0 += buf.len() as u64;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Add to a TAR: reads the new archive back record by record, with the
/// same reader that copied the old records, and compares each with what was
/// written: new files by name, size and contents, links by target, and the
/// old records by the SHA-256 of all their bytes.
fn check_tar_records(
    path: &Path,
    kind: Kind,
    wrote: &[(String, Wrote)],
    watch: &Watch,
) -> Result<(), String> {
    use sha2::Digest;
    let cannot = |e: &dyn std::fmt::Display| format!("cannot read it back: {e}");
    let differs = |name: &str, what: &str| format!("the check found {name} {what}");
    let file = BufReader::new(File::open(path).map_err(|e| cannot(&e))?);
    let input: Box<dyn Read> = match kind {
        Kind::Tar => Box::new(file),
        _ => Box::new(flate2::read::MultiGzDecoder::new(file)),
    };
    let mut records = tar_records::Records::new(input);
    for (name, w) in wrote {
        if watch.cancelled.load(Ordering::Relaxed) {
            return Err(cannot(&"cancelled"));
        }
        let Some(head) = records.next().map_err(|e| cannot(&e))? else {
            return Err(differs(name, "missing"));
        };
        let mut sha = sha2::Sha256::new();
        let mut data = sha2::Sha256::new();
        let mut at = 0u64;
        let size = head.size;
        sha.update(&head.bytes);
        let mut seen = |b: &[u8]| {
            sha.update(b);
            let real = usize::try_from(size.saturating_sub(at)).unwrap_or(usize::MAX);
            data.update(&b[..b.len().min(real)]);
            at += b.len() as u64;
            watch.bytes.fetch_add(b.len() as u64, Ordering::Relaxed);
        };
        records
            .copy_data(&mut io::sink(), &mut seen)
            .map_err(|e| cannot(&e))?;
        let sha: [u8; 32] = sha.finalize().into();
        let data: [u8; 32] = data.finalize().into();
        match w {
            Wrote::TarCopied {
                name: raw,
                sha: want,
            } => {
                if head.name != *raw || sha != *want {
                    return Err(differs(name, "not as copied"));
                }
            }
            _ if head.name != name.as_bytes() => return Err(differs(name, "missing")),
            Wrote::File { size, sha } => {
                if !head.is_file() || head.size != *size {
                    return Err(differs(name, "with another size"));
                }
                if data != *sha {
                    return Err(differs(name, "with other contents"));
                }
            }
            Wrote::Link(target) => {
                if head.flag != b'2' || head.link != *target {
                    return Err(differs(name, "not the link written"));
                }
            }
            Wrote::Other => {}
            Wrote::ZipCopied { .. } => return Err(differs(name, "in a TAR")),
        }
    }
    match records.next().map_err(|e| cannot(&e))? {
        None => Ok(()),
        Some(_) => Err(format!(
            "the check found more than the {} entries written",
            wrote.len()
        )),
    }
}

/// The SHA-256 of an entry read back, if it has `size` bytes; stops once
/// `watch` is cancelled.
fn hash_back(entry: &mut dyn Read, size: u64, watch: &Watch) -> io::Result<Option<[u8; 32]>> {
    let mut hashed = Hashed::new(entry.take(size.saturating_add(1)));
    let mut buf = vec![0; BLOCK];
    let mut read = 0;
    loop {
        if watch.cancelled.load(Ordering::Relaxed) {
            return Err(io::Error::other("cancelled"));
        }
        let n = hashed.read(&mut buf)?;
        if n == 0 {
            break;
        }
        read += n as u64;
        watch.bytes.fetch_add(n as u64, Ordering::Relaxed);
    }
    Ok((read == size).then(|| hashed.sha()))
}

/// Add: whether an old entry's name is one Xylem does not list: with `..`,
/// or absolute. `./a.txt`, as GNU tar writes it, is listed.
fn unlisted(name: &str) -> bool {
    Path::new(name).components().any(|c| {
        matches!(
            c,
            Component::ParentDir | Component::RootDir | Component::Prefix(_)
        )
    })
}

/// Normal components only: no `..`, leading `/` or `C:`.
fn is_safe(path: &Path) -> bool {
    path.components().all(|c| matches!(c, Component::Normal(_)))
}

/// A 7z error as an I/O error, with a clear message for encrypted archives.
fn sevenz_error(e: sevenz_rust2::Error) -> io::Error {
    match e {
        sevenz_rust2::Error::PasswordRequired | sevenz_rust2::Error::MaybeBadPassword(_) => {
            io::Error::other("encrypted 7z archives are not supported")
        }
        sevenz_rust2::Error::Io(e, _) => e,
        e => io::Error::other(e.to_string()),
    }
}

fn not_found() -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, "entry not found in archive")
}

fn symlink_error() -> io::Error {
    io::Error::new(
        io::ErrorKind::Unsupported,
        "symbolic links inside archives are not extracted",
    )
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::io::Cursor;

    /// ZIP with src/a.rs, README and a malicious entry "../evil".
    pub fn make_zip(path: &Path) {
        let file = File::create(path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default().unix_permissions(0o755);
        zip.add_directory("src/", opts).unwrap();
        zip.start_file("src/a.rs", opts).unwrap();
        zip.write_all(b"fn a() {}").unwrap();
        zip.start_file("README", opts).unwrap();
        zip.write_all(b"leia-me").unwrap();
        zip.start_file("../evil", opts).unwrap();
        zip.write_all(b"x").unwrap();
        zip.finish().unwrap();
    }

    /// TAR(.gz) with docs/guide.txt, a link to /etc and "../evil".
    pub fn make_tar(path: &Path, gz: bool) {
        let kind = if gz { Kind::TarGz } else { Kind::Tar };
        make_tar_as(path, kind);
    }

    /// The test TAR (a file, a symlink and an entry with ".."),
    /// compressed as `kind` says.
    pub fn make_tar_as(path: &Path, kind: Kind) {
        let mut data = Vec::new();
        {
            let mut tar = tar::Builder::new(&mut data);
            let mut header = tar::Header::new_gnu();
            header.set_size(5);
            header.set_mode(0o640);
            header.set_mtime(1_000_000);
            header.set_cksum();
            tar.append_data(&mut header.clone(), "docs/guide.txt", Cursor::new(b"guide"))
                .unwrap();

            let mut link = tar::Header::new_gnu();
            link.set_entry_type(tar::EntryType::Symlink);
            link.set_size(0);
            tar.append_link(&mut link, "etc-link", "/etc").unwrap();

            // `append_data` rejects "..": builds the header by hand.
            let mut evil = tar::Header::new_old();
            evil.as_old_mut().name[..7].copy_from_slice(b"../evil");
            evil.set_size(1);
            evil.set_cksum();
            tar.append(&evil, Cursor::new(b"x")).unwrap();
            tar.finish().unwrap();
        }
        let mut file = File::create(path).unwrap();
        match kind {
            Kind::Tar => file.write_all(&data).unwrap(),
            Kind::TarGz => {
                let mut enc = flate2::write::GzEncoder::new(file, flate2::Compression::default());
                enc.write_all(&data).unwrap();
                enc.finish().unwrap();
            }
            Kind::TarXz => {
                let options = lzma_rust2::XzOptions::default();
                let mut enc = lzma_rust2::XzWriter::new(file, options).unwrap();
                enc.write_all(&data).unwrap();
                enc.finish().unwrap();
            }
            Kind::TarBz2 => {
                let mut enc = bzip2::write::BzEncoder::new(file, bzip2::Compression::default());
                enc.write_all(&data).unwrap();
                enc.finish().unwrap();
            }
            Kind::TarZst => ruzstd::encoding::compress(
                &data[..],
                file,
                ruzstd::encoding::CompressionLevel::Fastest,
            ),
            _ => panic!("not a TAR kind: {kind:?}"),
        }
    }

    /// A 7z with the same contents as the test TAR: `docs/guide.txt` (mode
    /// 640), a symlink `etc-link` and an entry with "..", all in one solid
    /// block, with the file last (reading it goes through the others).
    pub fn make_7z(path: &Path) {
        use sevenz_rust2::{ArchiveEntry, ArchiveWriter, SourceReader};
        // Unix mode in the high bits of the attributes, with 7-Zip's flag.
        let unix = |mode: u32| (mode << 16) | 0x8000;
        let mut writer = ArchiveWriter::create(path).unwrap();
        let mut guide = ArchiveEntry::new_file("docs/guide.txt");
        guide.has_windows_attributes = true;
        guide.windows_attributes = unix(0o100640);
        guide.has_last_modified_date = true;
        guide.last_modified_date = (SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000))
            .try_into()
            .unwrap();
        let mut link = ArchiveEntry::new_file("etc-link");
        link.has_windows_attributes = true;
        link.windows_attributes = unix(0o120777);
        let evil = ArchiveEntry::new_file("../evil");
        let data: [&[u8]; 3] = [b"/etc", b"x", b"guide"];
        let readers = data.into_iter().map(SourceReader::from).collect();
        writer
            .push_archive_entries(vec![link, evil, guide], readers)
            .unwrap();
        writer.finish().unwrap();
    }

    fn paths(entries: &[Entry]) -> Vec<String> {
        let mut p: Vec<String> = entries.iter().map(|e| entry_name(&e.path)).collect();
        p.sort();
        p
    }

    fn tar_header(size: usize) -> tar::Header {
        let mut header = tar::Header::new_gnu();
        header.set_size(size as u64);
        header.set_mode(0o644);
        header.set_cksum();
        header
    }

    fn wait_result<T>(listing: &mut Listing<T>) -> io::Result<T> {
        for _ in 0..3000 {
            if let Some(result) = listing.poll() {
                return result;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the listing did not finish");
    }

    #[test]
    fn listing_gets_the_entries_in_the_background() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("p.zip");
        make_zip(&path);
        let mut listing = Listing::start(&path, |entries| entries.len());
        assert_eq!(wait_result(&mut listing).unwrap(), 3);
        assert_eq!(listing.progress().0, 3);

        let mut gone = Listing::start(&tmp.path().join("none.zip"), |entries| entries.len());
        assert!(wait_result(&mut gone).is_err());
    }

    #[test]
    fn a_cancelled_reader_stops_at_once() {
        let watch = Arc::new(Watch::default());
        let mut reader = Watched {
            inner: Cursor::new(vec![0u8; 8]),
            watch: watch.clone(),
            output: true,
        };
        let mut buf = [0u8; 4];
        assert_eq!(reader.read(&mut buf).unwrap(), 4);
        assert_eq!(watch.bytes.load(Ordering::Relaxed), 4);
        watch.cancelled.store(true, Ordering::Relaxed);
        assert!(reader.read(&mut buf).is_err());
    }

    /// A bomb: a few hundred KiB that decompress into 128 MiB of zeros.
    #[test]
    fn dropping_a_listing_stops_a_decompression_bomb() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("bomb.tar.gz");
        let gz = flate2::write::GzEncoder::new(
            File::create(&path).unwrap(),
            flate2::Compression::fast(),
        );
        let mut tar = tar::Builder::new(gz);
        let size = 128 * 1024 * 1024;
        let mut header = tar_header(size);
        tar.append_data(&mut header, "zeros", io::repeat(0).take(size as u64))
            .unwrap();
        tar.into_inner().unwrap().finish().unwrap();

        // The drop races the thread: on a busy machine this thread may be
        // left waiting between seeing the first bytes and dropping, long
        // enough for the other to read all 128 MiB. Such a round proves
        // nothing, and is run again; a drop that stopped nothing would
        // build the listing every time.
        let stopped = (0..5).any(|_| {
            let built = Arc::new(AtomicBool::new(false));
            let flag = built.clone();
            let listing = Listing::start(&path, move |_| flag.store(true, Ordering::Relaxed));
            let watch = listing.watch.clone();
            while watch.bytes.load(Ordering::Relaxed) == 0 {
                std::thread::yield_now();
            }
            drop(listing);
            for _ in 0..3000 {
                if Arc::strong_count(&watch) == 1 {
                    break;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            assert_eq!(Arc::strong_count(&watch), 1, "the thread is still running");
            !built.load(Ordering::Relaxed)
        });
        assert!(stopped, "the listing was built in every round");
    }

    #[test]
    fn refuses_more_entries_than_the_limit() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("many.tar.gz");
        let gz = flate2::write::GzEncoder::new(
            File::create(&path).unwrap(),
            flate2::Compression::fast(),
        );
        let mut tar = tar::Builder::new(gz);
        for i in 0..=MAX_ENTRIES {
            let mut header = tar_header(0);
            tar.append_data(&mut header, format!("f{i}"), &[][..])
                .unwrap();
        }
        tar.into_inner().unwrap().finish().unwrap();
        let err = Reader::open(&path).unwrap().list().unwrap_err();
        assert!(err.to_string().contains("too many entries"), "{err}");
    }

    #[test]
    fn refuses_paths_that_add_up_to_too_much() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("long.tar");
        let mut tar = tar::Builder::new(File::create(&path).unwrap());
        for i in 0..200 {
            let mut header = tar_header(0);
            let name = format!("{}/{i}", "d".repeat(400));
            tar.append_data(&mut header, name, &[][..]).unwrap();
        }
        tar.finish().unwrap();
        let err = Reader::open(&path).unwrap().list().unwrap_err();
        assert!(err.to_string().contains("too many entries"), "{err}");
    }

    #[test]
    fn an_extractor_reports_an_archive_it_cannot_open() {
        let tmp = crate::testing::tempdir();
        let mut out = Vec::new();
        let result = Extractor::open(&tmp.path().join("none.zip"))
            .extract(Path::new("a"))
            .read_to_end(&mut out);
        assert!(result.is_err());
    }

    /// TAR with a 2 MiB `big` (past `MAX_SKIP` in tests), then `small`.
    fn deep_tar(path: &Path) {
        let mut tar = tar::Builder::new(File::create(path).unwrap());
        for (name, data) in [
            ("big", vec![0u8; 2 * 1024 * 1024]),
            ("small", b"s".to_vec()),
        ] {
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            tar.append_data(&mut header, name, &data[..]).unwrap();
        }
        tar.finish().unwrap();
    }

    /// A writer whose reader is gone: every flush fails, as `Pipe`'s does.
    struct Gone(Vec<u8>);

    impl Write for Gone {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0.extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Err(io::Error::from(io::ErrorKind::BrokenPipe))
        }
    }

    #[test]
    fn a_reader_gone_stops_the_walk_over_empty_entries() {
        let tmp = crate::testing::tempdir();
        // Many empty entries before the wanted one: none has a block to read,
        // so only a look per entry sees that nobody wants the result.
        let tar_path = tmp.path().join("empty.tar");
        let mut tar = tar::Builder::new(File::create(&tar_path).unwrap());
        for i in 0..500 {
            tar.append_data(&mut tar_header(0), format!("e{i}"), &[][..])
                .unwrap();
        }
        tar.append_data(&mut tar_header(1), "small", &b"s"[..])
            .unwrap();
        tar.finish().unwrap();

        let sevenz_path = tmp.path().join("empty.7z");
        let mut writer = sevenz_rust2::ArchiveWriter::create(&sevenz_path).unwrap();
        let mut entries: Vec<_> = (0..500)
            .map(|i| sevenz_rust2::ArchiveEntry::new_file(&format!("e{i}")))
            .collect();
        entries.push(sevenz_rust2::ArchiveEntry::new_file("small"));
        let mut data: Vec<&[u8]> = vec![b""; 500];
        data.push(b"s");
        let readers = data
            .into_iter()
            .map(sevenz_rust2::SourceReader::from)
            .collect();
        writer.push_archive_entries(entries, readers).unwrap();
        writer.finish().unwrap();

        for path in [tar_path, sevenz_path] {
            // The entry is there, for a reader still waiting.
            let mut whole = Vec::new();
            Reader::open(&path)
                .unwrap()
                .extract(Path::new("small"), &mut whole, u64::MAX)
                .unwrap();
            assert_eq!(whole, b"s");
            let mut r = Reader::open(&path).unwrap();
            let mut out = Gone(Vec::new());
            let result = r.extract(Path::new("small"), &mut out, u64::MAX);
            assert!(result.is_err(), "{path:?}: {result:?}");
            assert!(out.0.is_empty(), "{path:?}");
        }
    }

    #[test]
    fn previews_give_up_deep_inside_an_archive() {
        let tmp = crate::testing::tempdir();
        let plain = tmp.path().join("deep.tar");
        deep_tar(&plain);
        // Compressed, the TAR is walked from its start.
        let path = tmp.path().join("deep.tar.gz");
        let mut gz = flate2::write::GzEncoder::new(
            File::create(&path).unwrap(),
            flate2::Compression::fast(),
        );
        io::copy(&mut File::open(&plain).unwrap(), &mut gz).unwrap();
        gz.finish().unwrap();
        let mut r = Reader::open(&path).unwrap();
        let mut out = Vec::new();
        let err = r.extract(Path::new("small"), &mut out, 1000).unwrap_err();
        assert!(err.to_string().contains("too deep"), "{err}");
        // A copy (no limit) goes all the way.
        r.extract(Path::new("small"), &mut out, u64::MAX).unwrap();
        assert_eq!(out, b"s");
        // A plain TAR goes straight to it, whatever comes before.
        let mut out = Vec::new();
        Reader::open(&plain)
            .unwrap()
            .extract(Path::new("small"), &mut out, 1000)
            .unwrap();
        assert_eq!(out, b"s");
    }

    #[test]
    fn extracts_in_the_background_and_stops_when_dropped() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("deep.tar");
        deep_tar(&path);
        let extractor = Extractor::open(&path);
        let mut big = Vec::new();
        extractor
            .extract(Path::new("big"))
            .read_to_end(&mut big)
            .unwrap();
        assert_eq!(big.len(), 2 * 1024 * 1024);

        // Abandoned halfway: the thread goes on to the next request.
        let mut first = [0u8; 10];
        let mut abandoned = extractor.extract(Path::new("big"));
        abandoned.read_exact(&mut first).unwrap();
        drop(abandoned);
        let mut small = String::new();
        extractor
            .extract(Path::new("small"))
            .read_to_string(&mut small)
            .unwrap();
        assert_eq!(small, "s");

        let err = extractor
            .extract(Path::new("nope"))
            .read_to_end(&mut Vec::new())
            .unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn detects_kinds() {
        assert_eq!(Kind::detect(Path::new("a.ZIP")), Some(Kind::Zip));
        assert_eq!(Kind::detect(Path::new("a.tar.gz")), Some(Kind::TarGz));
        assert_eq!(Kind::detect(Path::new("a.tgz")), Some(Kind::TarGz));
        assert_eq!(Kind::detect(Path::new("a.tar")), Some(Kind::Tar));
        assert_eq!(Kind::detect(Path::new("a.tar.xz")), Some(Kind::TarXz));
        assert_eq!(Kind::detect(Path::new("a.txz")), Some(Kind::TarXz));
        assert_eq!(Kind::detect(Path::new("a.tar.bz2")), Some(Kind::TarBz2));
        assert_eq!(Kind::detect(Path::new("a.tbz2")), Some(Kind::TarBz2));
        assert_eq!(Kind::detect(Path::new("a.tar.zst")), Some(Kind::TarZst));
        assert_eq!(Kind::detect(Path::new("A.7Z")), Some(Kind::SevenZ));
        assert_eq!(Kind::detect(Path::new("a.txt")), None);
        // A lone .xz/.bz2 (not a TAR) is not an archive.
        assert_eq!(Kind::detect(Path::new("a.log.xz")), None);
    }

    #[test]
    fn lists_and_extracts_zip_ignoring_unsafe_entries() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("t.zip");
        make_zip(&path);
        let mut r = Reader::open(&path).unwrap();
        let entries = r.list().unwrap();
        assert_eq!(paths(&entries), ["README", "src", "src/a.rs"]);
        let a = entries
            .iter()
            .find(|e| e.path == Path::new("src/a.rs"))
            .unwrap();
        assert_eq!((a.size, a.kind), (9, EntryKind::File));
        // On Windows, the zip crate records entries as made on DOS, without the
        // Unix permissions.
        #[cfg(unix)]
        assert_eq!(a.mode, 0o755);
        assert!(a.modified.is_some());

        let mut out = Vec::new();
        assert_eq!(
            r.extract(Path::new("src/a.rs"), &mut out, u64::MAX)
                .unwrap(),
            9
        );
        assert_eq!(out, b"fn a() {}");
        let mut out = Vec::new();
        r.extract(Path::new("README"), &mut out, 4).unwrap();
        assert_eq!(out, b"leia", "limit");
        assert!(
            r.extract(Path::new("../evil"), &mut Vec::new(), 10)
                .is_err()
        );
    }

    #[test]
    fn tar_xz_with_huge_dictionary_is_refused_not_allocated() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("big.tar.xz");
        std::fs::write(
            &path,
            crate::decompress::test_util::xz_header_with_dict_props(40),
        )
        .unwrap();
        let mut r = Reader::open(&path).unwrap();
        let err = r.list().unwrap_err();
        // A clear error, not the crate's "needed memory too big for mem_limit_kb".
        assert_eq!(
            err.to_string(),
            crate::decompress::memory_note(crate::decompress::VIEW_DICT)
        );
    }

    #[test]
    fn lists_and_extracts_tar_compressed_or_not_and_7z() {
        let tmp = crate::testing::tempdir();
        let names = [
            "t.tar",
            "t.tgz",
            "t.tar.xz",
            "t.tar.bz2",
            "t.tar.zst",
            "t.7z",
        ];
        for name in names {
            let path = tmp.path().join(name);
            match Kind::detect(&path).unwrap() {
                Kind::SevenZ => make_7z(&path),
                kind => make_tar_as(&path, kind),
            }
            let mut r = Reader::open(&path).unwrap();
            let entries = r.list().unwrap();
            assert_eq!(paths(&entries), ["docs/guide.txt", "etc-link"], "{name}");
            let guide = &entries
                .iter()
                .find(|e| e.path.ends_with("guide.txt"))
                .unwrap();
            assert_eq!((guide.size, guide.mode), (5, 0o640), "{name}");
            let mtime = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
            assert_eq!(guide.modified, Some(mtime), "{name}");

            let mut out = Vec::new();
            r.extract(Path::new("docs/guide.txt"), &mut out, u64::MAX)
                .unwrap();
            assert_eq!(out, b"guide");
            let err = r
                .extract(Path::new("etc-link"), &mut Vec::new(), 10)
                .unwrap_err();
            assert_eq!(err.kind(), io::ErrorKind::Unsupported);
            assert!(r.extract(Path::new("nope"), &mut Vec::new(), 10).is_err());
        }
    }

    #[cfg(unix)]
    #[test]
    fn creates_archives_that_read_back() {
        let tmp = crate::testing::tempdir();
        let src = tmp.path().join("src");
        std::fs::create_dir_all(src.join("sub")).unwrap();
        std::fs::write(src.join("a.txt"), "alpha").unwrap();
        std::fs::write(src.join("sub/b.txt"), "beta").unwrap();
        std::os::unix::fs::symlink("a.txt", src.join("link")).unwrap();
        let items = || {
            ["a.txt", "sub/b.txt", "link"]
                .map(|n| ArchiveItem {
                    path: src.join(n),
                    name: n.into(),
                    size: 4,
                })
                .into_iter()
                .collect::<Vec<_>>()
        };
        for name in ["out.zip", "out.tar", "out.tar.gz"] {
            let dest = tmp.path().join(name);
            let mut job = ArchiveJob::new(&dest, items()).unwrap();
            while !job.is_done() {
                job.step(std::time::Duration::ZERO);
            }
            assert!(job.errors.is_empty(), "{name}: {:?}", job.errors);
            job.finish().unwrap();

            let mut r = Reader::open(&dest).unwrap();
            let entries = r.list().unwrap();
            assert_eq!(paths(&entries), ["a.txt", "link", "sub/b.txt"], "{name}");
            let link = entries.iter().find(|e| e.path.ends_with("link")).unwrap();
            assert_eq!(link.kind, EntryKind::Symlink, "{name}: stored as a link");
            let mut out = Vec::new();
            r.extract(Path::new("sub/b.txt"), &mut out, u64::MAX)
                .unwrap();
            assert_eq!(out, b"beta");
        }
        // Cancelling leaves nothing; unknown extension is rejected.
        let job = ArchiveJob::new(&tmp.path().join("x.zip"), items()).unwrap();
        job.cancel();
        let left: Vec<_> = std::fs::read_dir(tmp.path())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert!(
            !left.iter().any(|n| n.to_string_lossy().contains("x.zip")),
            "{left:?}"
        );
        assert!(ArchiveJob::new(&tmp.path().join("x.rar"), items()).is_err());
    }

    fn run(mut job: ArchiveJob) -> io::Result<PathBuf> {
        while !job.is_done() {
            job.step(std::time::Duration::ZERO);
        }
        job.finish()
    }

    fn item(path: PathBuf, name: &str) -> ArchiveItem {
        let size = std::fs::symlink_metadata(&path).map_or(0, |m| m.len());
        ArchiveItem {
            path,
            name: name.into(),
            size,
        }
    }

    fn leftovers(dir: &Path, name: &str) -> Vec<String> {
        std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.contains(name))
            .collect()
    }

    #[test]
    fn a_replacing_archive_takes_the_place_only_once_checked() {
        let tmp = crate::testing::tempdir();
        let p = tmp.path();
        std::fs::write(p.join("a.txt"), "new contents").unwrap();
        let dest = p.join("old.tar");
        std::fs::write(&dest, "the old archive").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::Permissions::from_mode(0o640);
            std::fs::set_permissions(&dest, mode).unwrap();
        }
        // A check that fails leaves the old one as it was.
        let mut job = ArchiveJob::replacing(&dest, vec![item(p.join("a.txt"), "a.txt")]).unwrap();
        assert!(job.replaces());
        job.tamper = Some(|path| {
            let f = File::options().write(true).open(path).unwrap();
            f.set_len(600).unwrap();
        });
        assert!(run(job).is_err());
        assert_eq!(std::fs::read_to_string(&dest).unwrap(), "the old archive");
        assert_eq!(leftovers(p, "old.tar"), vec!["old.tar"]);
        // Checked, it takes the place, with the old permissions.
        let job = ArchiveJob::replacing(&dest, vec![item(p.join("a.txt"), "a.txt")]).unwrap();
        assert_eq!(run(job).unwrap(), dest);
        let entries = Reader::open(&dest).unwrap().list().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].path, Path::new("a.txt"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&dest).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o640);
        }
        assert_eq!(leftovers(p, "old.tar"), vec!["old.tar"]);
    }

    /// Names and contents of an archive, as Alt+F5 reads it, plus the
    /// entries it does not list.
    fn zip_entries(path: &Path) -> Vec<(String, Vec<u8>)> {
        let mut zip = zip::ZipArchive::new(File::open(path).unwrap()).unwrap();
        (0..zip.len())
            .map(|i| {
                let mut e = zip.by_index(i).unwrap();
                let mut data = Vec::new();
                e.read_to_end(&mut data).unwrap();
                (e.name().unwrap().into_owned(), data)
            })
            .collect()
    }

    fn tar_entries(path: &Path, gz: bool) -> Vec<(String, Vec<u8>)> {
        let file = File::open(path).unwrap();
        let input: Box<dyn Read> = if gz {
            Box::new(flate2::read::GzDecoder::new(file))
        } else {
            Box::new(file)
        };
        let mut archive = tar::Archive::new(input);
        archive
            .entries()
            .unwrap()
            .map(|e| {
                let mut e = e.unwrap();
                let name = String::from_utf8_lossy(&e.path_bytes()).into_owned();
                let mut data = Vec::new();
                e.read_to_end(&mut data).unwrap();
                (name, data)
            })
            .collect()
    }

    fn pairs(list: &[(&str, &str)]) -> Vec<(String, Vec<u8>)> {
        list.iter()
            .map(|(n, d)| (n.to_string(), d.as_bytes().to_vec()))
            .collect()
    }

    #[test]
    fn add_to_a_zip_copies_the_old_entries_as_they_are() {
        let tmp = crate::testing::tempdir();
        let p = tmp.path();
        let dest = p.join("old.zip");
        {
            let mut zip = zip::ZipWriter::new(File::create(&dest).unwrap());
            let opts = zip::write::SimpleFileOptions::default();
            for (name, data) in [("a.txt", "old a"), ("b.txt", "old b"), ("../evil", "x")] {
                zip.start_file(name, opts).unwrap();
                zip.write_all(data.as_bytes()).unwrap();
            }
            let stored = opts.compression_method(zip::CompressionMethod::Stored);
            zip.start_file("c.bin", stored).unwrap();
            zip.write_all(b"stored").unwrap();
            zip.set_comment("the comment").unwrap();
            zip.finish().unwrap();
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(0o640)).unwrap();
        }
        let before = std::fs::read(&dest).unwrap();
        std::fs::write(p.join("a.txt"), "new a").unwrap();
        std::fs::write(p.join("n.txt"), "new n").unwrap();
        let items = || {
            vec![
                item(p.join("a.txt"), "a.txt"),
                item(p.join("n.txt"), "n.txt"),
            ]
        };

        // Esc, and a check that fails, leave the old one byte for byte.
        let mut job = ArchiveJob::adding(&dest, items()).unwrap();
        job.step(Duration::ZERO);
        job.cancel();
        assert_eq!(std::fs::read(&dest).unwrap(), before);
        let mut job = ArchiveJob::adding(&dest, items()).unwrap();
        job.tamper = Some(|path| {
            let f = File::options().write(true).open(path).unwrap();
            f.set_len(f.metadata().unwrap().len() - 30).unwrap();
        });
        assert!(run(job).is_err());
        assert_eq!(std::fs::read(&dest).unwrap(), before);
        assert_eq!(leftovers(p, "old.zip"), vec!["old.zip"]);

        let job = ArchiveJob::adding(&dest, items()).unwrap();
        assert!(job.adds() && job.replaces());
        let mut job = job;
        while !job.is_done() {
            job.step(Duration::ZERO);
        }
        assert_eq!((job.copied, job.replaced, job.unlisted), (3, 1, 1));
        assert_eq!(job.finish().unwrap(), dest);
        assert_eq!(
            zip_entries(&dest),
            pairs(&[
                ("a.txt", "new a"),
                ("n.txt", "new n"),
                ("b.txt", "old b"),
                ("../evil", "x"),
                ("c.bin", "stored")
            ])
        );
        let zip = zip::ZipArchive::new(File::open(&dest).unwrap()).unwrap();
        assert_eq!(zip.comment(), b"the comment");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&dest).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o640);
        }
        assert_eq!(leftovers(p, "old.zip"), vec!["old.zip"]);
    }

    #[test]
    fn add_refuses_what_is_not_what_its_name_says_and_a_name_twice() {
        let tmp = crate::testing::tempdir();
        let p = tmp.path();
        std::fs::write(p.join("n.txt"), "new").unwrap();
        let items = || vec![item(p.join("n.txt"), "n.txt")];
        let tar = p.join("really-a-tar.zip");
        make_tar(&tar, false);
        let e = ArchiveJob::adding(&tar, items()).err().unwrap();
        assert!(e.to_string().starts_with("it is not a ZIP archive"), "{e}");
        let zip = p.join("really-a-zip.tar");
        make_zip(&zip);
        let e = ArchiveJob::adding(&zip, items()).err().unwrap();
        assert!(e.to_string().starts_with("it is not a TAR archive"), "{e}");
        let e = ArchiveJob::adding(&p.join("old.tar.gz"), items())
            .err()
            .unwrap();
        assert_eq!(e.kind(), io::ErrorKind::NotFound);

        // Two entries of the same name: the writer would stop half way.
        let twice = p.join("twice.zip");
        {
            let mut zip = zip::ZipWriter::new(File::create(&twice).unwrap());
            for name in ["a.txt", "b.txt"] {
                zip.start_file(name, zip::write::SimpleFileOptions::default())
                    .unwrap();
                zip.write_all(b"x").unwrap();
            }
            zip.finish().unwrap();
        }
        let mut bytes = std::fs::read(&twice).unwrap();
        for i in 0..bytes.len() - 5 {
            if &bytes[i..i + 5] == b"b.txt" {
                bytes[i] = b'a';
            }
        }
        std::fs::write(&twice, &bytes).unwrap();
        let e = ArchiveJob::adding(&twice, items()).err().unwrap();
        assert_eq!(
            e.to_string(),
            "it holds two entries of the same name, and one would be lost"
        );
        assert_eq!(leftovers(p, ".zip").len(), 2);
    }

    #[test]
    fn add_to_a_tar_copies_the_old_records_as_bytes() {
        for gz in [false, true] {
            let tmp = crate::testing::tempdir();
            let p = tmp.path();
            let dest = p.join(if gz { "old.tgz" } else { "old.tar" });
            let long = format!("{}/long.txt", "d".repeat(120));
            {
                let file = File::create(&dest).unwrap();
                let out: Box<dyn Write> = if gz {
                    Box::new(flate2::write::GzEncoder::new(
                        file,
                        flate2::Compression::default(),
                    ))
                } else {
                    Box::new(file)
                };
                let mut b = tar::Builder::new(out);
                let big = "0123456789".repeat(30_000);
                for (name, data) in [
                    ("a.txt", "old a"),
                    ("b.txt", "old b"),
                    (&*long, "long"),
                    ("big.bin", &*big),
                ] {
                    let mut h = tar::Header::new_gnu();
                    h.set_size(data.len() as u64);
                    h.set_mode(0o644);
                    b.append_data(&mut h, name, data.as_bytes()).unwrap();
                }
                let mut h = tar::Header::new_gnu();
                h.set_entry_type(tar::EntryType::Symlink);
                h.set_size(0);
                b.append_link(&mut h, "link", "b.txt").unwrap();
                b.into_inner().unwrap().flush().unwrap();
            }
            let before = std::fs::read(&dest).unwrap();
            std::fs::write(p.join("a.txt"), "new a").unwrap();
            std::fs::write(p.join("n.txt"), "new n").unwrap();
            let items = || {
                vec![
                    item(p.join("a.txt"), "a.txt"),
                    item(p.join("n.txt"), "n.txt"),
                ]
            };
            let mut job = ArchiveJob::adding(&dest, items()).unwrap();
            job.tamper = Some(|path| {
                let f = File::options().write(true).open(path).unwrap();
                f.set_len(f.metadata().unwrap().len() / 2).unwrap();
            });
            assert!(run(job).is_err());
            assert_eq!(std::fs::read(&dest).unwrap(), before);

            let mut job = ArchiveJob::adding(&dest, items()).unwrap();
            while !job.is_done() {
                job.step(Duration::ZERO);
            }
            assert_eq!((job.copied, job.replaced, job.unlisted), (4, 1, 0));
            assert_eq!(job.finish().unwrap(), dest);
            assert_eq!(
                tar_entries(&dest, gz),
                pairs(&[
                    ("a.txt", "new a"),
                    ("n.txt", "new n"),
                    ("b.txt", "old b"),
                    (&long, "long"),
                    ("big.bin", &"0123456789".repeat(30_000)),
                    ("link", "")
                ])
            );
            assert_eq!(
                leftovers(p, "old."),
                vec![dest.file_name().unwrap().to_str().unwrap()]
            );
        }
    }

    #[test]
    fn add_to_a_tar_does_not_change_what_a_hard_link_points_to() {
        let tmp = crate::testing::tempdir();
        let p = tmp.path();
        let dest = p.join("old.tar");
        {
            let mut b = tar::Builder::new(File::create(&dest).unwrap());
            let mut h = tar::Header::new_gnu();
            h.set_size(3);
            b.append_data(&mut h, "a.txt", &b"old"[..]).unwrap();
            let mut h = tar::Header::new_gnu();
            h.set_entry_type(tar::EntryType::Link);
            h.set_size(0);
            b.append_link(&mut h, "same", "a.txt").unwrap();
            b.finish().unwrap();
        }
        let before = std::fs::read(&dest).unwrap();
        std::fs::write(p.join("a.txt"), "new").unwrap();
        let job = ArchiveJob::adding(&dest, vec![item(p.join("a.txt"), "a.txt")]).unwrap();
        let e = run(job).unwrap_err().to_string();
        assert!(
            e.starts_with("same in ")
                && e.ends_with(
                    "is a hard link to a.txt, which the new a.txt would change; nothing was added"
                ),
            "{e}"
        );
        assert_eq!(std::fs::read(&dest).unwrap(), before);
        assert_eq!(leftovers(p, "old.tar"), vec!["old.tar"]);
        // Another name is added, and the link goes along.
        std::fs::write(p.join("n.txt"), "n").unwrap();
        let job = ArchiveJob::adding(&dest, vec![item(p.join("n.txt"), "n.txt")]).unwrap();
        run(job).unwrap();
        let names: Vec<_> = tar_entries(&dest, false)
            .into_iter()
            .map(|(n, _)| n)
            .collect();
        assert_eq!(names, ["n.txt", "a.txt", "same"]);
    }

    #[test]
    fn only_dot_dot_and_absolute_names_are_counted_as_not_listed() {
        for name in ["a.txt", "./a.txt", "./", "d/./e"] {
            assert!(!unlisted(name), "{name}");
        }
        for name in ["../evil", "d/../../e", "/etc/passwd"] {
            assert!(unlisted(name), "{name}");
        }
    }

    #[test]
    fn add_stops_at_an_archive_of_too_many_entries() {
        let tmp = crate::testing::tempdir();
        let p = tmp.path();
        let dest = p.join("many.tar");
        {
            let mut b = tar::Builder::new(File::create(&dest).unwrap());
            for i in 0..=MAX_ENTRIES + 1 {
                let mut h = tar::Header::new_gnu();
                h.set_size(0);
                b.append_data(&mut h, format!("{i}"), io::empty()).unwrap();
            }
            b.finish().unwrap();
        }
        std::fs::write(p.join("n.txt"), "n").unwrap();
        let job = ArchiveJob::adding(&dest, vec![item(p.join("n.txt"), "n.txt")]).unwrap();
        let e = run(job).unwrap_err().to_string();
        assert!(
            e.ends_with(&format!("more than {MAX_ENTRIES} entries")),
            "{e}"
        );
        assert_eq!(leftovers(p, "many.tar"), vec!["many.tar"]);
    }

    #[test]
    fn the_name_must_still_be_as_it_was_when_the_archive_is_done() {
        let tmp = crate::testing::tempdir();
        let p = tmp.path();
        std::fs::write(p.join("a.txt"), "a").unwrap();
        let done = |job: &mut ArchiveJob| {
            while !job.is_done() {
                job.step(std::time::Duration::ZERO);
            }
        };
        // The file to replace changes meanwhile: it stays.
        let dest = p.join("old.zip");
        std::fs::write(&dest, "old").unwrap();
        let mut job = ArchiveJob::replacing(&dest, vec![item(p.join("a.txt"), "a.txt")]).unwrap();
        done(&mut job);
        std::fs::write(&dest, "written meanwhile").unwrap();
        let e = job.finish().unwrap_err().to_string();
        assert!(
            e.ends_with("old.zip changed meanwhile, and was kept"),
            "{e}"
        );
        assert_eq!(std::fs::read_to_string(&dest).unwrap(), "written meanwhile");
        assert_eq!(leftovers(p, "old.zip"), vec!["old.zip"]);
        // A free name taken meanwhile: not overwritten.
        let dest = p.join("new.zip");
        let mut job = ArchiveJob::new(&dest, vec![item(p.join("a.txt"), "a.txt")]).unwrap();
        done(&mut job);
        std::fs::write(&dest, "came first").unwrap();
        let e = job.finish().unwrap_err().to_string();
        assert!(e.ends_with("new.zip appeared meanwhile"), "{e}");
        assert_eq!(std::fs::read_to_string(&dest).unwrap(), "came first");
        assert_eq!(leftovers(p, "new.zip"), vec!["new.zip"]);
    }

    #[test]
    fn only_a_file_with_one_name_is_replaced() {
        let tmp = crate::testing::tempdir();
        let p = tmp.path();
        std::fs::write(p.join("a.zip"), "a").unwrap();
        std::fs::create_dir(p.join("dir.zip")).unwrap();
        assert!(ArchiveJob::check_replace(&p.join("a.zip")).is_ok());
        let why = |name: &str| {
            ArchiveJob::check_replace(&p.join(name))
                .unwrap_err()
                .to_string()
        };
        assert_eq!(why("dir.zip"), "it is not a file");
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(p.join("a.zip"), p.join("link.zip")).unwrap();
            assert_eq!(why("link.zip"), "it is a symbolic link");
            std::fs::hard_link(p.join("a.zip"), p.join("twin.zip")).unwrap();
            assert_eq!(why("a.zip"), "it has other hard links");
        }
        // Refused before anything is written.
        assert!(ArchiveJob::replacing(&p.join("dir.zip"), vec![]).is_err());
        assert_eq!(leftovers(p, "dir.zip"), vec!["dir.zip"]);
    }

    #[test]
    fn only_files_as_they_were_read_may_be_deleted_by_a_move() {
        let tmp = crate::testing::tempdir();
        let p = tmp.path();
        for name in ["same", "grown", "touched", "gone", "swapped"] {
            std::fs::write(p.join(name), "12345").unwrap();
        }
        let items = ["same", "grown", "touched", "gone", "swapped", "missing"]
            .iter()
            .map(|n| item(p.join(n), n))
            .collect();
        let mut job = ArchiveJob::new(&p.join("out.tar"), items).unwrap();
        while !job.is_done() {
            job.step(std::time::Duration::ZERO);
        }
        // After they were read: one grows, one gets another date, one is
        // deleted, one is replaced by another file of the same size.
        std::fs::write(p.join("grown"), "123456").unwrap();
        let old = std::time::SystemTime::UNIX_EPOCH + Duration::from_secs(86_400);
        File::options()
            .write(true)
            .open(p.join("touched"))
            .unwrap()
            .set_modified(old)
            .unwrap();
        std::fs::remove_file(p.join("gone")).unwrap();
        let date = std::fs::metadata(p.join("swapped"))
            .unwrap()
            .modified()
            .unwrap();
        std::fs::write(p.join("other"), "12345").unwrap();
        File::options()
            .write(true)
            .open(p.join("other"))
            .unwrap()
            .set_modified(date)
            .unwrap();
        std::fs::rename(p.join("other"), p.join("swapped")).unwrap();

        let (same, kept) = job.unchanged();
        // `missing` never went in: an error, neither deleted nor kept here.
        let mut want = vec!["grown", "touched", "gone"];
        if cfg!(unix) {
            // Another inode: only Unix tells.
            want.push("swapped");
            assert_eq!(same, vec![(p.join("same"), 5)]);
        } else {
            // Same size, same date: on Windows it looks the same.
            assert_eq!(same, vec![(p.join("same"), 5), (p.join("swapped"), 5)]);
        }
        assert_eq!(kept, want);
        assert_eq!(job.errors.len(), 1, "{:?}", job.errors);
        job.finish().unwrap();
    }

    #[test]
    fn an_archive_changed_before_the_check_is_not_created() {
        let tmp = crate::testing::tempdir();
        let src = tmp.path().join("a.txt");
        // Bytes that do not compress, so the middle of any archive is data.
        let mut state = 1u32;
        let noise: Vec<u8> = (0..10_000)
            .map(|_| {
                state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                (state >> 16) as u8
            })
            .collect();
        std::fs::write(&src, noise).unwrap();
        // Flips one byte in the middle of the closed archive.
        fn flip(path: &Path) {
            let mut bytes = std::fs::read(path).unwrap();
            let middle = bytes.len() / 2;
            bytes[middle] ^= 0xff;
            std::fs::write(path, bytes).unwrap();
        }
        for name in ["bad.zip", "bad.tar", "bad.tar.gz"] {
            let dest = tmp.path().join(name);
            let mut job = ArchiveJob::new(&dest, vec![item(src.clone(), "a.txt")]).unwrap();
            job.tamper = Some(flip);
            let err = run(job).unwrap_err().to_string();
            assert!(
                err.contains("check") || err.contains("read it back"),
                "{name}: {err}"
            );
            assert!(!dest.exists(), "{name}");
            assert!(leftovers(tmp.path(), name).is_empty(), "{name}");
        }
    }

    // Symbolic links are made with the calls of Unix.
    #[test]
    #[cfg(unix)]
    fn the_check_compares_names_sizes_contents_and_links() {
        let tmp = crate::testing::tempdir();
        let src = tmp.path().join("src");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("a.txt"), "alpha").unwrap();
        std::os::unix::fs::symlink("a.txt", src.join("link")).unwrap();
        for name in ["c.zip", "c.tar", "c.tar.gz"] {
            let dest = tmp.path().join(name);
            let items = vec![
                item(src.join("a.txt"), "a.txt"),
                item(src.join("link"), "link"),
            ];
            let kind = Kind::detect(&dest).unwrap();
            run(ArchiveJob::new(&dest, items).unwrap()).unwrap();
            let sha = |data: &[u8]| {
                use sha2::Digest;
                <[u8; 32]>::from(sha2::Sha256::digest(data))
            };
            let file = |size, data: &[u8]| Wrote::File {
                size,
                sha: sha(data),
            };
            let good = vec![
                ("a.txt".to_string(), file(5, b"alpha")),
                ("link".to_string(), Wrote::Link(b"a.txt".to_vec())),
            ];
            let watch = Watch::default();
            assert_eq!(
                check_archive(&dest, kind, &good, &[], &watch),
                Ok(()),
                "{name}"
            );
            let mut cases: Vec<(Vec<(String, Wrote)>, &str)> = Vec::new();
            let mut other = good.clone();
            other[0].1 = file(5, b"alphA");
            cases.push((other, "other contents"));
            let mut other = good.clone();
            other[0].1 = file(4, b"alph");
            cases.push((other, "another size"));
            let mut other = good.clone();
            other[0].0 = "b.txt".into();
            cases.push((other, "missing"));
            let mut other = good.clone();
            other[1].1 = Wrote::Link(b"elsewhere".to_vec());
            cases.push((other, "not the link"));
            cases.push((good[..1].to_vec(), "entries"));
            let mut other = good.clone();
            other.push(("more".into(), file(0, b"")));
            cases.push((other, ""));
            for (wrote, says) in cases {
                let err = check_archive(&dest, kind, &wrote, &[], &watch).unwrap_err();
                assert!(err.contains(says), "{name}: {err}");
            }
        }
    }

    #[test]
    fn a_file_that_changes_while_read_keeps_a_sound_tar() {
        let tmp = crate::testing::tempdir();
        let grows = tmp.path().join("grows");
        let shrinks = tmp.path().join("shrinks");
        std::fs::write(&grows, "12345").unwrap();
        std::fs::write(&shrinks, "12345").unwrap();
        let dest = tmp.path().join("t.tar");
        let (file, tmp_path) = crate::platform::create_tmp(&dest).unwrap();
        let mut builder = no_follow(tar::Builder::new(file));
        // The size is taken before reading; then the files change.
        let (before_g, before_s) = (
            std::fs::metadata(&grows).unwrap(),
            std::fs::metadata(&shrinks).unwrap(),
        );
        std::fs::write(&grows, "1234567890").unwrap();
        std::fs::write(&shrinks, "12").unwrap();
        let (wg, changed_g) = add_tar(&mut builder, &item(grows, "grows"), &before_g)
            .unwrap_or_else(|_| panic!("grows"));
        let (ws, changed_s) = add_tar(&mut builder, &item(shrinks, "shrinks"), &before_s)
            .unwrap_or_else(|_| panic!("shrinks"));
        assert!(changed_g && changed_s);
        builder.into_inner().unwrap();
        let wrote = vec![("grows".to_string(), wg), ("shrinks".to_string(), ws)];
        // The header said 5 bytes, and 5 went in: the archive reads back.
        assert_eq!(
            check_archive(&tmp_path, Kind::Tar, &wrote, &[], &Watch::default()),
            Ok(())
        );
        let mut r = Reader::open_as(&tmp_path, Kind::Tar).unwrap();
        let mut out = Vec::new();
        r.extract(Path::new("grows"), &mut out, u64::MAX).unwrap();
        assert_eq!(out, b"12345");
        out.clear();
        r.extract(Path::new("shrinks"), &mut out, u64::MAX).unwrap();
        assert_eq!(out, b"12\0\0\0");
    }

    // A FIFO exists only on Unix.
    #[test]
    #[cfg(unix)]
    fn a_fifo_is_left_out_of_a_zip_without_waiting() {
        let tmp = crate::testing::tempdir();
        let fifo = tmp.path().join("pipe");
        nix::unistd::mkfifo(&fifo, nix::sys::stat::Mode::S_IRWXU).unwrap();
        let ok = tmp.path().join("ok.txt");
        std::fs::write(&ok, "ok").unwrap();
        let dest = tmp.path().join("f.zip");
        let items = vec![item(fifo, "pipe"), item(ok, "ok.txt")];
        let mut job = ArchiveJob::new(&dest, items).unwrap();
        while !job.is_done() {
            job.step(std::time::Duration::ZERO);
        }
        assert_eq!(job.errors.len(), 1, "{:?}", job.errors);
        assert!(job.errors[0].contains("not a regular file"));
        job.finish().unwrap();
        let entries = Reader::open(&dest).unwrap().list().unwrap();
        assert_eq!(paths(&entries), ["ok.txt"]);
    }

    #[test]
    fn cancelling_during_the_check_leaves_nothing() {
        let tmp = crate::testing::tempdir();
        let src = tmp.path().join("big");
        std::fs::write(&src, vec![7u8; 4 << 20]).unwrap();
        let dest = tmp.path().join("big.tar.gz");
        let mut job = ArchiveJob::new(&dest, vec![item(src, "big")]).unwrap();
        while !job.checking() && !job.is_done() {
            job.step(std::time::Duration::ZERO);
        }
        job.cancel();
        assert!(!dest.exists());
        assert!(leftovers(tmp.path(), "big.tar.gz").is_empty());
    }

    #[test]
    fn knows_an_archive_by_its_first_bytes_when_the_name_says_nothing() {
        let tmp = crate::testing::tempdir();
        let at = |name: &str| tmp.path().join(name);
        make_zip(&at("report.xlsx"));
        make_7z(&at("renamed.bin"));
        make_tar(&at("plain.dat"), false);
        make_tar(&at("packed.dat"), true);
        std::fs::write(at("notes.txt"), "PK is not at the start\n").unwrap();
        std::fs::write(at("noise.bin"), [0x9d, 0x13, 0xfe, 0x42, 0x00, 0x7a]).unwrap();
        std::fs::write(at("short.bin"), b"PK\x03").unwrap();
        // A self-extracting program: its ZIP comes after the code.
        let mut exe = b"MZ\x90\x00".to_vec();
        exe.extend(std::fs::read(at("report.xlsx")).unwrap());
        std::fs::write(at("setup.exe"), exe).unwrap();
        let empty = zip::ZipWriter::new(File::create(at("empty.docx")).unwrap());
        empty.finish().unwrap();

        assert_eq!(Kind::of(&at("report.xlsx")), Some(Kind::Zip));
        assert_eq!(Kind::of(&at("empty.docx")), Some(Kind::Zip));
        assert_eq!(Kind::of(&at("renamed.bin")), Some(Kind::SevenZ));
        assert_eq!(Kind::of(&at("plain.dat")), Some(Kind::Tar));
        // A compressed TAR is not guessed: a `.gz` alone is no TAR.
        assert_eq!(Kind::of(&at("packed.dat")), None);
        assert_eq!(Kind::of(&at("notes.txt")), None);
        assert_eq!(Kind::of(&at("noise.bin")), None);
        assert_eq!(Kind::of(&at("short.bin")), None);
        assert_eq!(Kind::of(&at("setup.exe")), None);
        assert_eq!(Kind::of(&at("missing.docx")), None);
        // The name wins: a `.zip` that is not one is a broken ZIP.
        std::fs::copy(at("renamed.bin"), at("liar.zip")).unwrap();
        assert_eq!(Kind::of(&at("liar.zip")), Some(Kind::Zip));
        assert!(Reader::open(&at("liar.zip")).is_err());

        // Opened by path again (as Copy, View and a search do), it is the
        // same archive.
        let mut zip = Reader::open(&at("report.xlsx")).unwrap();
        assert!(!zip.list().unwrap().is_empty());
        let mut sevenz = Reader::open(&at("renamed.bin")).unwrap();
        let mut out = Vec::new();
        sevenz
            .extract(Path::new("docs/guide.txt"), &mut out, u64::MAX)
            .unwrap();
        assert_eq!(out, b"guide");
        let mut out = Vec::new();
        Extractor::open(&at("renamed.bin"))
            .extract(Path::new("docs/guide.txt"))
            .read_to_end(&mut out)
            .unwrap();
        assert_eq!(out, b"guide");
    }

    #[cfg(unix)]
    #[test]
    fn a_fifo_is_not_read_to_know_what_it_is() {
        let tmp = crate::testing::tempdir();
        let fifo = tmp.path().join("pipe");
        nix::unistd::mkfifo(&fifo, nix::sys::stat::Mode::S_IRWXU).unwrap();
        // Would block here, with no writer, if it were opened to be read.
        assert_eq!(Kind::of(&fifo), None);
    }

    #[test]
    fn a_renamed_archive_keeps_the_limits() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("long.bin");
        let mut tar = tar::Builder::new(File::create(&path).unwrap());
        for i in 0..200 {
            let mut header = tar_header(0);
            let name = format!("{}/{i}", "d".repeat(400));
            tar.append_data(&mut header, name, &[][..]).unwrap();
        }
        tar.finish().unwrap();
        let err = Reader::open(&path).unwrap().list().unwrap_err();
        assert!(err.to_string().contains("too many entries"), "{err}");
    }

    #[test]
    fn rejects_unknown_or_broken_files() {
        let tmp = crate::testing::tempdir();
        assert!(Reader::open(&tmp.path().join("x.txt")).is_err());
        let broken = tmp.path().join("broken.zip");
        std::fs::write(&broken, "not a zip").unwrap();
        assert!(Reader::open(&broken).is_err());
    }

    #[test]
    fn a_search_inside_an_entry_goes_on_step_by_step() {
        use crate::search::{SearchJob, SearchSpec};
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("big.zip");
        {
            let mut zip = zip::ZipWriter::new(File::create(&path).unwrap());
            let opts = zip::write::SimpleFileOptions::default();
            zip.start_file("huge.txt", opts).unwrap();
            for _ in 0..200_000 {
                zip.write_all(b"nada aqui, siga em frente\n").unwrap();
            }
            zip.write_all(b"a CHAVE no fim\n").unwrap();
            zip.start_file("small.txt", opts).unwrap();
            zip.write_all(b"pouca coisa\n").unwrap();
            zip.finish().unwrap();
        }
        let items = vec![
            (1, path.join("huge.txt")),
            (2, path.join("small.txt")),
            (3, path.join("missing.txt")),
        ];
        let mut job =
            SearchJob::new(SearchSpec::new("chave"), items, search_opener(&path)).unwrap();
        let (mut steps, mut results) = (0, Vec::new());
        while !job.is_done() {
            results.extend(job.step(Duration::ZERO));
            steps += 1;
        }
        assert_eq!(results, [(1, true), (2, false)]);
        assert_eq!(job.errors.len(), 1, "{:?}", job.errors);
        assert!(steps > 100, "the screen was free in between: {steps}");
    }

    #[test]
    fn a_search_in_an_archive_that_cannot_be_opened_says_so_per_file() {
        use crate::search::{SearchJob, SearchSpec};
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("bad.zip");
        std::fs::write(&path, b"not a zip").unwrap();
        let items = vec![(1, path.join("a")), (2, path.join("b"))];
        let mut job = SearchJob::new(SearchSpec::new("x"), items, search_opener(&path)).unwrap();
        while !job.is_done() {
            assert!(job.step(Duration::ZERO).is_empty());
        }
        assert_eq!(job.errors.len(), 2);
    }
}
