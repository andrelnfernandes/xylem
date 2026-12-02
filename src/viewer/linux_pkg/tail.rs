//! The second phase of the V: the headers of the package's data tar (the
//! `data.tar*` member of a `.deb`, the whole tar of an Arch package), read in
//! streaming from the file for the modes, owners and links of every file.
//! Only the headers are kept; the contents are skipped by the `tar` crate.

use std::cell::Cell;
use std::collections::HashSet;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::ar;
use super::arch::{self, BAD_MTREE, META_CUT, NO_MTREE};
use super::deb::{HEADER_CUT, NO_LIST};
use super::decode::{self, Codec};
use super::limits::{LONG_RECORD_MAX, MAX_EVENTS, MAX_FILES, SCRIPT_MAX, TAIL_BYTES};
use super::model::{
    FileEntry, FilesFrom, Format, Names, Package, escape_bytes, long_name, names_cut, not_regular,
    owner_name, package_path, repeated,
};
use super::rpm::MORE;
use crate::decompress::{Compression, VIEW_DICT};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tail {
    pub files: Vec<FileEntry>,
    pub note: Option<String>,
    /// Arch: the `.INSTALL` entries of the tar (pacman runs the last one).
    pub install: Option<Install>,
}

/// The `.INSTALL` entries an Arch tar holds, wherever they are.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Install {
    /// The last one's bytes (at most `SCRIPT_MAX`) and whether they were cut;
    /// `None` when it is not a regular file.
    pub body: Option<(Vec<u8>, bool)>,
    /// The last one is a link (hard or symbolic).
    pub link: bool,
    pub times: usize,
    /// One comes after the first file of the package, outside the metadata
    /// the first phase reads.
    pub late: bool,
    /// The last one's bytes failed to read: why, escaped (see `clean_error`).
    pub error: Option<String>,
}

/// The reading line of a tar compared with an .MTREE read only in part.
pub const MTREE_PARTIAL: &str =
    ".MTREE was read in part: the files it does not list are not compared";

/// The strong warning of a late `.INSTALL`.
pub const LATE_INSTALL: &str = ".INSTALL outside the package's metadata: pacman runs it";

/// Reads from the file, in streaming, only the headers of the data tar (.deb:
/// the data.tar* member; Arch: the whole file). Stops at TAIL_BYTES
/// decompressed, MAX_FILES entries, NAMES_BUDGET, `time`, or when `stop`
/// turns true; `note` says which.
pub fn read_tail(path: &Path, format: Format, time: Duration, stop: &AtomicBool) -> Tail {
    read_tail_with(path, format, time, stop, TAIL_BYTES, MAX_FILES)
}

/// The same from a package already in memory (`data` is the file as stored),
/// with the same caps.
pub fn read_tail_bytes(data: &[u8], format: Format, time: Duration, stop: &AtomicBool) -> Tail {
    let source = || Ok(io::Cursor::new(data));
    read_tail_from(source, format, time, stop, TAIL_BYTES, MAX_FILES)
}

/// Joins the second phase to the package: replaces `files` (keeping the
/// `config` marks by path), `files_from = Tar`, `tail_complete` when there is
/// no note, and adds `note` to `reading`.
/// A data part that gave no file and a note (it could not be read) leaves the
/// list of the first phase in place.
pub fn apply_tail(pkg: &mut Package, tail: Tail) {
    if pkg.format == Format::Rpm {
        return;
    }
    if let Some(install) = &tail.install {
        apply_install(pkg, install);
    }
    let failed = tail.files.is_empty() && tail.note.is_some();
    if !failed {
        let config: HashSet<String> = pkg
            .files
            .iter()
            .filter(|f| f.config)
            .map(|f| f.path.clone())
            .collect();
        let first = std::mem::replace(&mut pkg.files, tail.files);
        // Arch: the .MTREE's list stays, to be compared with the tar.
        if pkg.files_from == FilesFrom::Mtree {
            pkg.declared = Some(first);
            if !pkg.mtree_complete {
                pkg.reading.push(MTREE_PARTIAL.to_string());
            }
        }
        for f in &mut pkg.files {
            f.config |= config.contains(&f.path);
        }
        pkg.files_from = FilesFrom::Tar;
        pkg.tail_complete = tail.note.is_none();
        // The list is here now: what promised it goes.
        pkg.reading
            .retain(|l| !PROMISES.iter().any(|(p, _)| l == p));
    }
    pkg.reading.extend(tail.note);
}

/// What the tar says of `.INSTALL` beyond the first phase: one after the
/// first file of the package, or more than one, or one the first phase did
/// not reach (its bytes ended inside the metadata). The last one is what
/// pacman runs, so it takes the place of the one shown.
fn apply_install(pkg: &mut Package, install: &Install) {
    const NAME: &str = ".INSTALL";
    let shown = pkg.scripts.iter().any(|s| s.name == NAME);
    if !install.late && install.times < 2 && shown {
        return;
    }
    let mine = |n: &String| {
        n.starts_with(&format!("{NAME} appears ")) || n.starts_with(&format!("{NAME} is "))
    };
    pkg.notices.retain(|n| !mine(n));
    pkg.scripts.retain(|s| s.name != NAME);
    pkg.reading.retain(|l| !l.starts_with(arch::DEFINES));
    if install.late {
        pkg.notices.push(LATE_INSTALL.to_string());
    }
    if install.times > 1 {
        pkg.notices.push(repeated(NAME, install.times));
    }
    if let Some(err) = &install.error {
        pkg.reading.push(format!("{NAME} could not be read: {err}"));
    }
    let (script, defines) = match &install.body {
        Some((body, cut)) => arch::install_script(body, *cut),
        None => {
            pkg.notices.push(not_regular(NAME, install.link, true));
            (arch::install_script(b"", false).0, None)
        }
    };
    pkg.scripts.push(script);
    pkg.reading.extend(defines);
}

/// The reading lines of the first phase that promise the second, and what
/// each says where there will be none (a file not on this disk, a `.deb`
/// inside another compression).
const PROMISES: &[(&str, &str)] = &[
    (
        NO_LIST,
        "no file list in the control part: the data part is not read here",
    ),
    (NO_MTREE, "no .MTREE: the file list is not read here"),
    (
        BAD_MTREE,
        ".MTREE could not be read: the file list is not read here",
    ),
];

/// The reading lines of a first phase that was cut, which promise that V
/// reads more, and what each says where V will not (V itself, or a file not
/// on this disk).
const MORE_PROMISES: &[(&str, &str)] = &[
    (
        HEADER_CUT,
        "the header was cut: the rest of the package is not read here",
    ),
    (
        META_CUT,
        "the metadata was cut: the rest of the package is not read here",
    ),
    (MORE, "the header goes past what was read here"),
];

fn replaced(reading: &[String], promises: &[(&str, &str)]) -> Vec<String> {
    reading
        .iter()
        .map(|l| match promises.iter().find(|(p, _)| l == p) {
            Some((_, here)) => (*here).to_string(),
            None => l.clone(),
        })
        .collect()
}

/// `reading` for a package whose second phase cannot run: no line promises it.
pub fn without_tail(reading: &[String]) -> Vec<String> {
    replaced(reading, PROMISES)
}

/// `reading` where V would read no more of the start of the package: no
/// line promises it.
pub fn without_more(reading: &[String]) -> Vec<String> {
    replaced(reading, MORE_PROMISES)
}

/// Why the reading stopped early.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Why {
    Cap,
    /// A long-name, long-link or pax record declared this many bytes.
    Record(u64),
    Time,
    Stop,
}

/// What every read checks: the stop flag and the time.
struct Watch<'a> {
    start: Instant,
    time: Duration,
    stop: &'a AtomicBool,
    why: Cell<Option<Why>>,
}

impl Watch<'_> {
    fn halt(&self, why: Why) -> io::Error {
        self.why.set(Some(why));
        io::Error::other("stopped")
    }

    fn check(&self) -> io::Result<()> {
        if self.stop.load(Ordering::Relaxed) {
            return Err(self.halt(Why::Stop));
        }
        if self.start.elapsed() >= self.time {
            return Err(self.halt(Why::Time));
        }
        Ok(())
    }
}

/// Checked on both sides of the decompressor, as `Watched` in `archive.rs`:
/// one that spins on empty blocks produces nothing, and a bomb reads next to
/// nothing. `left` counts the decompressed side against the byte cap.
struct Counted<'w, 'a, R> {
    inner: R,
    watch: &'w Watch<'a>,
    left: Option<u64>,
}

impl<R: Read> Read for Counted<'_, '_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.watch.check()?;
        let Some(left) = self.left else {
            return self.inner.read(buf);
        };
        if left == 0 {
            // At the cap: only the end of the stream is still fine.
            let mut probe = [0u8; 1];
            return match self.inner.read(&mut probe)? {
                0 => Ok(0),
                _ => Err(self.watch.halt(Why::Cap)),
            };
        }
        let want = buf.len().min(usize::try_from(left).unwrap_or(usize::MAX));
        let n = self.inner.read(&mut buf[..want])?;
        self.left = Some(left - n as u64);
        Ok(n)
    }
}

const BLOCK: usize = 512;

/// Follows the 512-byte framing of the tar stream as it passes to the `tar`
/// crate, which reads a GNU long-name or long-link or a pax record whole into
/// memory: one that declares more than `LONG_RECORD_MAX` fails the read
/// before its body is read. It mirrors what moves the crate from one header
/// to the next: the size field, a pax `size` that overrides it for the next
/// entry, and the extension blocks of a GNU sparse file.
struct Framed<'w, 'a, R> {
    inner: R,
    watch: &'w Watch<'a>,
    /// The header (or sparse extension) block being read, and its bytes.
    block: [u8; BLOCK],
    filled: usize,
    /// Body bytes (padded) before the next header.
    skip: u64,
    /// The next blocks are GNU sparse extensions; then this body follows.
    sparse: Option<u64>,
    /// A pax record being read, with its size.
    pax: Option<(Vec<u8>, u64)>,
    /// A pax record waiting for its entry, with the `size` it sets.
    pending: Option<Option<u64>>,
}

impl<'w, 'a, R: Read> Framed<'w, 'a, R> {
    fn new(inner: R, watch: &'w Watch<'a>) -> Self {
        Self {
            inner,
            watch,
            block: [0; BLOCK],
            filled: 0,
            skip: 0,
            sparse: None,
            pax: None,
            pending: None,
        }
    }

    fn body(&mut self, size: u64) {
        self.skip = size
            .checked_add(BLOCK as u64 - 1)
            .map_or(u64::MAX, |n| n & !(BLOCK as u64 - 1));
        if self.skip == 0 {
            self.end_pax();
        }
    }

    fn end_pax(&mut self) {
        if let Some((mut bytes, size)) = self.pax.take() {
            bytes.truncate(usize::try_from(size).unwrap_or(usize::MAX));
            self.pending = Some(pax_size(&bytes));
        }
    }

    fn on_block(&mut self) -> io::Result<()> {
        let b = &self.block;
        if let Some(body) = self.sparse {
            if b[504] != 1 {
                self.sparse = None;
                self.body(body);
            }
            return Ok(());
        }
        if b.iter().all(|&c| c == 0) {
            return Ok(());
        }
        let ty = b[156];
        let gnu = &b[257..265] == b"ustar  \0";
        let recognized = gnu || &b[257..265] == b"ustar\x0000";
        let size = size_field(&b[124..136]);
        let record = matches!(ty, b'L' | b'K' | b'x' | b'g');
        if record && let Some(s) = size.filter(|&s| s > LONG_RECORD_MAX) {
            return Err(self.watch.halt(Why::Record(s)));
        }
        let mut body = size.unwrap_or(0);
        // The crate keeps a pax record across long names up to the next
        // entry, and its `size` applies to that entry unless it is a record.
        if !(recognized && matches!(ty, b'L' | b'K' | b'x')) {
            let pending = self.pending.take();
            if let (false, Some(Some(s))) = (record, pending) {
                body = s;
            }
        }
        if recognized && ty == b'x' {
            self.pax = Some((Vec::new(), body));
        }
        if ty == b'S' && gnu && b[482] == 1 {
            self.sparse = Some(body);
        } else {
            self.body(body);
        }
        Ok(())
    }
}

impl<R: Read> Read for Framed<'_, '_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        if self.skip > 0 {
            let want = buf
                .len()
                .min(usize::try_from(self.skip).unwrap_or(usize::MAX));
            let n = self.inner.read(&mut buf[..want])?;
            self.skip -= n as u64;
            if let Some((bytes, _)) = &mut self.pax {
                bytes.extend_from_slice(&buf[..n]);
            }
            if self.skip == 0 {
                self.end_pax();
            }
            return Ok(n);
        }
        let want = buf.len().min(BLOCK - self.filled);
        let n = self.inner.read(&mut buf[..want])?;
        self.block[self.filled..self.filled + n].copy_from_slice(&buf[..n]);
        self.filled += n;
        if self.filled == BLOCK {
            self.filled = 0;
            self.on_block()?;
        }
        Ok(n)
    }
}

/// A tar size field as the crate reads it: octal text up to a NUL, or
/// base-256 when the high bit is set. `None` when it is neither (the crate
/// rejects that entry itself).
fn size_field(f: &[u8]) -> Option<u64> {
    if f[0] & 0x80 != 0 {
        // The crate reads the last 8 bytes.
        return Some(
            f[f.len() - 8..]
                .iter()
                .fold(0u64, |a, &c| (a << 8) | u64::from(c)),
        );
    }
    let end = f.iter().position(|&c| c == 0).unwrap_or(f.len());
    let text = std::str::from_utf8(&f[..end]).ok()?;
    u64::from_str_radix(text.trim(), 8).ok()
}

/// The `size` of a pax record, read as the crate reads it.
fn pax_size(bytes: &[u8]) -> Option<u64> {
    for ext in tar::PaxExtensions::new(bytes) {
        let ext = ext.ok()?;
        if ext.key() != Ok("size") {
            continue;
        }
        return ext.value().ok()?.parse().ok();
    }
    None
}

/// The tar ended, or `max_files` entries were read and there were more, or
/// the names of the files read passed `NAMES_BUDGET`.
enum End {
    Done,
    MaxFiles,
    Names,
}

/// `read_tail` with its caps as parameters, so the tests can make them small.
pub fn read_tail_with(
    path: &Path,
    format: Format,
    time: Duration,
    stop: &AtomicBool,
    byte_cap: u64,
    max_files: usize,
) -> Tail {
    let source = || crate::viewer::open_regular(path);
    read_tail_from(source, format, time, stop, byte_cap, max_files)
}

/// What the tar walk gathers.
#[derive(Default)]
struct Listing {
    files: Vec<FileEntry>,
    install: Option<Install>,
}

fn read_tail_from<R: Read + Seek>(
    source: impl FnOnce() -> io::Result<R>,
    format: Format,
    time: Duration,
    stop: &AtomicBool,
    byte_cap: u64,
    max_files: usize,
) -> Tail {
    if format == Format::Rpm {
        return Tail::default();
    }
    let watch = Watch {
        start: Instant::now(),
        time,
        stop,
        why: Cell::new(None),
    };
    let mut out = Listing::default();
    let result =
        source().and_then(|file| walk(file, format, &watch, byte_cap, max_files, &mut out));
    let Listing { files, install } = out;
    let note = match (watch.why.get(), result) {
        (Some(Why::Cap), _) => Some(format!(
            "data.tar read up to {}: the rest of the list is missing",
            size_text(TAIL_BYTES)
        )),
        (Some(Why::Time), _) => Some(format!(
            "took more than {}: the list may be incomplete",
            crate::decompress::duration_text(time)
        )),
        (Some(Why::Stop), _) => Some("stopped (Esc)".to_string()),
        (Some(Why::Record(size)), _) => Some(format!(
            "a tar record declares {size} bytes: over the {} limit for names",
            size_text(LONG_RECORD_MAX)
        )),
        (None, Ok(End::MaxFiles)) => Some(format!("stopped after {max_files} files")),
        (None, Ok(End::Names)) => Some(names_cut(files.len())),
        (None, Ok(End::Done)) => None,
        (None, Err(e)) => Some(format!(
            "the data part could not be read: {}",
            clean_error(&crate::decompress::clear_memory_error(e, VIEW_DICT).to_string())
        )),
    };
    Tail {
        files,
        note,
        install,
    }
}

/// "2 GiB", or "256 MiB" when not a whole number of GiB.
fn size_text(bytes: u64) -> String {
    if bytes.is_multiple_of(1 << 30) {
        format!("{} GiB", bytes >> 30)
    } else {
        format!("{} MiB", bytes >> 20)
    }
}

/// The most characters of an error kept in the note.
const ERROR_MAX: usize = 300;

/// The `tar` crate puts the entry's path in its errors: control and text
/// direction characters become `\u{..}`, and the text is cut to `ERROR_MAX`
/// characters, ending in "…".
fn clean_error(text: &str) -> String {
    let mut out = String::new();
    for (i, c) in text.chars().enumerate() {
        if i == ERROR_MAX {
            out.push('…');
            break;
        }
        let bidi = matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
        if c.is_control() || bidi {
            out.push_str(&format!("\\u{{{:x}}}", c as u32));
        } else {
            out.push(c);
        }
    }
    out
}

fn walk<'r, R: Read + Seek + 'r>(
    mut file: R,
    format: Format,
    watch: &Watch,
    byte_cap: u64,
    max_files: usize,
    out: &mut Listing,
) -> io::Result<End> {
    let (source, codec): (Box<dyn Read + 'r>, Codec) = match format {
        Format::Deb => {
            let (size, codec) = find_data(&mut file, watch)?;
            (Box::new(file.take(size)), codec)
        }
        _ => {
            let codec = outer_codec(&mut file)?;
            (Box::new(file), codec)
        }
    };
    let input = io::BufReader::new(Counted {
        inner: source,
        watch,
        left: None,
    });
    let decoded = decode::reader(input, codec, VIEW_DICT)?;
    let counted = Counted {
        inner: decoded,
        watch,
        left: Some(byte_cap),
    };
    list(counted, format, watch, max_files, out)
}

/// A file at the root of the tar whose name starts with a dot (`.INSTALL`,
/// `./.PKGINFO`): in an Arch package, metadata that pacman reads or skips,
/// never a file it installs. Returns the name without "./".
fn root_dot(raw: &[u8]) -> Option<&[u8]> {
    let mut name = raw;
    while let Some(r) = name.strip_prefix(b"./").or_else(|| name.strip_prefix(b"/")) {
        name = r;
    }
    let name = name.strip_suffix(b"/").unwrap_or(name);
    (name.starts_with(b".") && !name.contains(&b'/')).then_some(name)
}

/// Lists the entries of the decompressed tar `r` into `out`.
fn list(
    r: impl Read,
    format: Format,
    watch: &Watch,
    max_files: usize,
    out: &mut Listing,
) -> io::Result<End> {
    let mut archive = tar::Archive::new(Framed::new(r, watch));
    let files = &mut out.files;
    let mut names = Names::default();
    // Arch: the package's own metadata files come first; the first file of
    // the package ends them.
    let mut leading = true;
    for e in archive.entries()? {
        let mut e = e?;
        let ty = e.header().entry_type();
        // Pax and GNU records that pass through: not files, and they must not
        // end the leading metadata of an Arch package.
        if matches!(
            ty,
            tar::EntryType::XGlobalHeader
                | tar::EntryType::XHeader
                | tar::EntryType::GNULongName
                | tar::EntryType::GNULongLink
        ) {
            continue;
        }
        let raw = e.path_bytes().into_owned();
        if format == Format::Arch {
            if let Some(name) = root_dot(&raw) {
                if name == b".INSTALL" {
                    let install = out.install.get_or_insert_with(Install::default);
                    install.times += 1;
                    install.late |= !leading;
                    install.link = matches!(ty, tar::EntryType::Link | tar::EntryType::Symlink);
                    install.body = None;
                    install.error = None;
                    if ty.is_file() {
                        let size = e.size();
                        let mut body = Vec::new();
                        let read = e
                            .by_ref()
                            .take(SCRIPT_MAX as u64 + 1)
                            .read_to_end(&mut body);
                        // Over the cap, or short of what the header says.
                        let cut = read.is_err()
                            || body.len() > SCRIPT_MAX
                            || (body.len() as u64) < size.min(SCRIPT_MAX as u64);
                        body.truncate(SCRIPT_MAX);
                        install.body = Some((body, cut));
                        if let Err(err) = read {
                            // A cap, the time or Esc: the tail's note says it.
                            if watch.why.get().is_none() {
                                install.error = Some(clean_error(&err.to_string()));
                            }
                            return Err(err);
                        }
                    }
                }
                continue;
            }
            leading = false;
        }
        let path = long_name(&raw, package_path);
        if path == "/" {
            continue;
        }
        if files.len() >= max_files {
            return Ok(End::MaxFiles);
        }
        let type_bits = match ty {
            tar::EntryType::Regular | tar::EntryType::Continuous | tar::EntryType::Link => 0o100000,
            tar::EntryType::Directory => 0o040000,
            tar::EntryType::Symlink => 0o120000,
            tar::EntryType::Char => 0o020000,
            tar::EntryType::Block => 0o060000,
            tar::EntryType::Fifo => 0o010000,
            _ => 0,
        };
        let owner = |name: Option<&[u8]>, id: io::Result<u64>| match name {
            Some(n) if !n.is_empty() => Some(owner_name(n)),
            _ => id.ok().map(|i| i.to_string()),
        };
        let header = e.header();
        let entry = FileEntry {
            mode: header.mode().ok().map(|m| (m & 0o7777) | type_bits),
            user: owner(header.username_bytes(), header.uid()),
            group: owner(header.groupname_bytes(), header.gid()),
            size: Some(e.size()),
            link: (ty == tar::EntryType::Symlink)
                .then(|| e.link_name_bytes().map(|l| long_name(&l, escape_bytes)))
                .flatten(),
            config: false,
            not_utf8: std::str::from_utf8(&raw).is_err(),
            path,
        };
        if !names.take(&entry) {
            return Ok(End::Names);
        }
        files.push(entry);
    }
    Ok(End::Done)
}

/// Walks the `ar` headers of a `.deb` (seeking over the members) up to the
/// `data.tar*` member, and leaves `file` at its data; returns its size and
/// compression.
fn find_data<R: Read + Seek>(file: &mut R, watch: &Watch) -> io::Result<(u64, Codec)> {
    let mut magic = [0u8; 8];
    file.read_exact(&mut magic)
        .map_err(|_| io::Error::other("not an ar archive"))?;
    if magic != ar::MAGIC {
        return Err(io::Error::other("not an ar archive"));
    }
    let mut pos = ar::MAGIC.len() as u64;
    for _ in 0..MAX_EVENTS {
        watch.check()?;
        let mut head = [0u8; ar::HEADER];
        file.read_exact(&mut head).map_err(|e| {
            if e.kind() == io::ErrorKind::UnexpectedEof {
                io::Error::other("no data.tar member")
            } else {
                e
            }
        })?;
        let (name, size) = ar::parse_header(&head).map_err(io::Error::other)?;
        if name.starts_with(b"data.tar") {
            let codec = decode::codec_of(name).ok_or_else(|| {
                io::Error::other(format!("{}: compression not read", escape_bytes(name)))
            })?;
            return Ok((size, codec));
        }
        // Data is padded to an even size.
        pos = (ar::HEADER as u64)
            .checked_add(size)
            .and_then(|n| n.checked_add(size & 1))
            .and_then(|n| n.checked_add(pos))
            .ok_or_else(|| io::Error::other("bad ar member size"))?;
        file.seek(SeekFrom::Start(pos))?;
    }
    Err(io::Error::other("no data.tar member"))
}

/// The compression of a whole Arch package, from its first bytes; leaves
/// `file` at its start.
fn outer_codec<R: Read + Seek>(file: &mut R) -> io::Result<Codec> {
    let mut head = Vec::with_capacity(8);
    file.by_ref().take(8).read_to_end(&mut head)?;
    file.seek(SeekFrom::Start(0))?;
    Ok(match crate::decompress::sniff(&head) {
        Some(Compression::Gzip) => Codec::Gzip,
        Some(Compression::Xz) => Codec::Xz,
        Some(Compression::Zstd) => Codec::Zstd,
        Some(Compression::Bzip2) => Codec::Bzip2,
        None => Codec::None,
    })
}

#[cfg(test)]
mod tests {
    use super::super::limits::PATH_MAX_LEN;
    use super::super::testpkg::{self, Item};
    use super::*;

    const LONG: Duration = Duration::from_secs(60);
    const CONTROL: &[u8] = b"Package: demo\nVersion: 1.0\nArchitecture: amd64\n";

    fn item(path: &'static str, mode: u32, user: &'static str, body: &'static [u8]) -> Item {
        Item {
            path,
            mode,
            user,
            link: None,
            body,
        }
    }

    fn items() -> Vec<Item> {
        vec![
            item("./usr/bin/demo", 0o4755, "root", b"#!/bin/sh\n"),
            item("./usr/share/games/score", 0o664, "games", b""),
            Item {
                path: "./usr/bin/alias",
                mode: 0o777,
                user: "root",
                link: Some("demo"),
                body: b"",
            },
        ]
    }

    /// A file under the tests' folder (never the system's temporary one),
    /// gone with the value.
    struct Written {
        _dir: tempfile::TempDir,
        path: std::path::PathBuf,
    }

    impl Written {
        fn path(&self) -> &Path {
            &self.path
        }
    }

    fn write(bytes: &[u8]) -> Written {
        let dir = crate::testing::tempdir();
        let path = dir.path().join("package");
        std::fs::write(&path, bytes).unwrap();
        Written { _dir: dir, path }
    }

    fn tail(bytes: &[u8], format: Format) -> Tail {
        let f = write(bytes);
        read_tail(f.path(), format, LONG, &AtomicBool::new(false))
    }

    fn deb(data: &[Item], codec: Codec) -> Vec<u8> {
        testpkg::deb(&[("control", CONTROL)], data, Codec::Gzip, codec)
    }

    #[test]
    fn tail_gives_modes_owners_and_links_of_a_deb() {
        let t = tail(&deb(&items(), Codec::Xz), Format::Deb);
        assert_eq!(t.note, None);
        assert_eq!(t.files.len(), 3);
        let demo = &t.files[0];
        assert_eq!(demo.path, "/usr/bin/demo");
        assert_eq!(demo.mode, Some(0o104755));
        assert_eq!(demo.user.as_deref(), Some("root"));
        assert_eq!(demo.size, Some(10));
        assert_eq!(demo.link, None);
        let score = &t.files[1];
        assert_eq!(score.mode, Some(0o100664));
        assert_eq!(
            (score.user.as_deref(), score.group.as_deref()),
            (Some("games"), Some("games"))
        );
        let alias = &t.files[2];
        assert_eq!(alias.mode, Some(0o120777));
        assert_eq!(alias.link.as_deref(), Some("demo"));
    }

    #[test]
    fn tail_of_every_data_codec() {
        for codec in [
            Codec::None,
            Codec::Gzip,
            Codec::Xz,
            Codec::Zstd,
            Codec::Bzip2,
        ] {
            let t = tail(&deb(&items(), codec), Format::Deb);
            assert_eq!(t.note, None, "{codec:?}");
            let paths: Vec<&str> = t.files.iter().map(|f| f.path.as_str()).collect();
            assert_eq!(
                paths,
                ["/usr/bin/demo", "/usr/share/games/score", "/usr/bin/alias"],
                "{codec:?}"
            );
        }
    }

    /// Three entries of 1000 bytes: each takes a 512-byte header and 1024
    /// bytes of padded data in the tar.
    fn three() -> Vec<Item> {
        const BODY: &[u8] = &[b'x'; 1000];
        vec![
            item("./a", 0o644, "root", BODY),
            item("./b", 0o644, "root", BODY),
            item("./c", 0o644, "root", BODY),
        ]
    }
    const ENTRY: u64 = 512 + 1024;

    #[test]
    fn tail_stops_at_the_byte_cap() {
        let f = write(&deb(&three(), Codec::Gzip));
        let no = AtomicBool::new(false);
        // The cap falls inside the third header.
        let t = read_tail_with(f.path(), Format::Deb, LONG, &no, 2 * ENTRY + 100, 100);
        assert_eq!(t.files.len(), 2);
        assert_eq!(
            t.note.as_deref(),
            Some("data.tar read up to 2 GiB: the rest of the list is missing")
        );
        // A cap at the end of what the tar holds cuts nothing.
        let t = read_tail_with(f.path(), Format::Deb, LONG, &no, 3 * ENTRY + 1024, 100);
        assert_eq!((t.files.len(), t.note), (3, None));
    }

    #[test]
    fn tail_stops_at_the_file_cap() {
        let f = write(&deb(&three(), Codec::None));
        let no = AtomicBool::new(false);
        let t = read_tail_with(f.path(), Format::Deb, LONG, &no, TAIL_BYTES, 2);
        assert_eq!(t.files.len(), 2);
        assert_eq!(t.note.as_deref(), Some("stopped after 2 files"));
        let t = read_tail_with(f.path(), Format::Deb, LONG, &no, TAIL_BYTES, 3);
        assert_eq!((t.files.len(), t.note), (3, None));
    }

    #[test]
    fn tail_stops_when_asked() {
        let f = write(&deb(&items(), Codec::Gzip));
        let t = read_tail(f.path(), Format::Deb, LONG, &AtomicBool::new(true));
        assert_eq!(t.files, vec![]);
        assert_eq!(t.note.as_deref(), Some("stopped (Esc)"));
    }

    #[test]
    fn tail_stops_at_the_time() {
        let f = write(&deb(&items(), Codec::Gzip));
        let t = read_tail(
            f.path(),
            Format::Deb,
            Duration::ZERO,
            &AtomicBool::new(false),
        );
        assert_eq!(t.files, vec![]);
        assert_eq!(
            t.note.as_deref(),
            Some("took more than 0 ms: the list may be incomplete")
        );
    }

    #[test]
    fn tail_of_a_truncated_tar_keeps_what_it_read() {
        let bytes = deb(&three(), Codec::None);
        // Where the data.tar member's data starts: after its 60-byte header.
        let at = bytes.windows(8).position(|w| w == b"data.tar").unwrap() + 60;
        // Cut inside the third entry's header.
        let cut = at + 2 * ENTRY as usize + 100;
        let t = tail(&bytes[..cut], Format::Deb);
        let paths: Vec<&str> = t.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["/a", "/b"]);
        let note = t.note.unwrap();
        assert!(
            note.starts_with("the data part could not be read: "),
            "{note}"
        );
    }

    #[test]
    fn tail_of_a_deb_without_data() {
        let mut bytes = b"!<arch>\n".to_vec();
        bytes.extend_from_slice(format!("{:<16}{:<32}{:<10}`\n", "debian-binary", 0, 4).as_bytes());
        bytes.extend_from_slice(b"2.0\n");
        let t = tail(&bytes, Format::Deb);
        assert_eq!(t.files, vec![]);
        assert_eq!(
            t.note.as_deref(),
            Some("the data part could not be read: no data.tar member")
        );
    }

    /// The bytes of a tar without its two closing zero blocks.
    fn open_tar(tar: Vec<u8>) -> Vec<u8> {
        tar[..tar.len() - 1024].to_vec()
    }

    #[test]
    fn a_partial_arch_tail_does_not_say_files_are_missing() {
        let mtree = "#mtree\n/set type=file uid=0 gid=0 mode=644\n\
                     ./a size=1000\n./b size=1000\n./c size=1000\n./gone size=1\n";
        let tar = testpkg::arch("pkgname = x\n", None, Some(mtree), &three());
        // The cap falls inside the header of ./b: only ./a is read.
        // (the tar crate stores "./b" as "b").
        let b = (0..tar.len() / 512)
            .map(|i| i * 512)
            .find(|&at| tar[at..].starts_with(b"b\0"))
            .unwrap() as u64;
        let f = write(&tar);
        let no = AtomicBool::new(false);
        let warn = ".MTREE says it exists, the package has none: ";
        let mut pkg = super::super::read_head(Format::Arch, &tar, false).unwrap();
        let t = read_tail_with(f.path(), Format::Arch, LONG, &no, b + 100, 100);
        assert_eq!(t.files.len(), 1);
        apply_tail(&mut pkg, t);
        assert_eq!((pkg.files_from, pkg.tail_complete), (FilesFrom::Tar, false));
        let warns = super::super::checks::warnings(&pkg);
        assert!(!warns.iter().any(|w| w.text.starts_with(warn)), "{warns:?}");
        // Read to its end, the tar does show the missing file.
        let mut pkg = super::super::read_head(Format::Arch, &tar, false).unwrap();
        apply_tail(&mut pkg, tail(&tar, Format::Arch));
        assert!(pkg.tail_complete);
        let warns = super::super::checks::warnings(&pkg);
        let missing: Vec<&str> = warns
            .iter()
            .filter(|w| w.text.starts_with(warn))
            .map(|w| w.text.as_str())
            .collect();
        assert_eq!(missing, [format!("{warn}/gone")]);
    }

    #[test]
    fn a_partial_mtree_does_not_say_files_are_not_there() {
        use super::super::model::TEST_NAMES_BUDGET;
        let mtree = "#mtree\n/set type=file uid=0 gid=0 mode=644\n./a\n./b\n./c\n";
        let tar = testpkg::arch("pkgname = x\n", None, Some(mtree), &three());
        // "/a", "0" and "0": 4 bytes a file; the .MTREE list stops after ./a.
        TEST_NAMES_BUDGET.set(Some(4));
        let mut pkg = super::super::read_head(Format::Arch, &tar, false).unwrap();
        TEST_NAMES_BUDGET.set(None);
        assert_eq!(pkg.files.len(), 1);
        assert!(!pkg.mtree_complete);
        let t = tail(&tar, Format::Arch);
        assert_eq!((t.files.len(), &t.note), (3, &None));
        apply_tail(&mut pkg, t);
        let warns = super::super::checks::warnings(&pkg);
        assert!(
            !warns
                .iter()
                .any(|w| w.text.starts_with(".MTREE says it is not there")),
            "{warns:?}"
        );
        assert!(
            pkg.reading.contains(&MTREE_PARTIAL.to_string()),
            "{:?}",
            pkg.reading
        );
        // Whole, the .MTREE is compared in both directions, without the line.
        let mtree = "#mtree\n/set type=file uid=0 gid=0 mode=644\n./a\n./b\n";
        let tar = testpkg::arch("pkgname = x\n", None, Some(mtree), &three());
        let mut pkg = super::super::read_head(Format::Arch, &tar, false).unwrap();
        assert!(pkg.mtree_complete);
        apply_tail(&mut pkg, tail(&tar, Format::Arch));
        let warns = super::super::checks::warnings(&pkg);
        assert!(
            warns
                .iter()
                .any(|w| w.text == ".MTREE says it is not there, the package has it: /c"),
            "{warns:?}"
        );
        assert!(!pkg.reading.contains(&MTREE_PARTIAL.to_string()));
    }

    /// A file that fails to read after `ok` bytes, with an error whose text
    /// holds an escape character.
    struct Failing {
        inner: io::Cursor<Vec<u8>>,
        ok: u64,
    }

    impl Read for Failing {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let left = self.ok.saturating_sub(self.inner.position());
            if left == 0 {
                return Err(io::Error::other("bad sector \u{1b}[31m"));
            }
            let n = buf.len().min(left as usize);
            self.inner.read(&mut buf[..n])
        }
    }

    impl Seek for Failing {
        fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
            self.inner.seek(to)
        }
    }

    #[test]
    fn a_late_install_that_fails_to_read_says_why() {
        use tar::EntryType::Regular;
        let body = "post_install() { :; }\n".repeat(100);
        let tar = testpkg::tar_raw(&[
            (".PKGINFO", Regular, b"pkgname = x\n"),
            ("usr/bin/x", Regular, b"x"),
            (".INSTALL", Regular, body.as_bytes()),
        ]);
        // .PKGINFO, usr/bin/x: two blocks each; then .INSTALL's header.
        assert!(tar[2048..].starts_with(b".INSTALL"));
        let ok = 2048 + 512 + 600;
        let no = AtomicBool::new(false);
        let source = || {
            Ok(Failing {
                inner: io::Cursor::new(tar.clone()),
                ok,
            })
        };
        let t = read_tail_from(source, Format::Arch, LONG, &no, TAIL_BYTES, MAX_FILES);
        let install = t.install.clone().unwrap();
        assert!(matches!(install.body, Some((_, true))), "{install:?}");
        let mut pkg = super::super::read_head(Format::Arch, &tar, false).unwrap();
        apply_tail(&mut pkg, t);
        assert_eq!(pkg.notices, [LATE_INSTALL]);
        assert!(pkg.scripts[0].cut);
        let line = ".INSTALL could not be read: bad sector \\u{1b}[31m";
        assert!(pkg.reading.iter().any(|l| l == line), "{:?}", pkg.reading);
    }

    #[test]
    fn a_pax_global_header_does_not_end_the_arch_metadata() {
        let mut b = tar::Builder::new(Vec::new());
        let mut h = tar::Header::new_ustar();
        h.set_entry_type(tar::EntryType::XGlobalHeader);
        let record = b"13 comment=x\n";
        h.set_size(record.len() as u64);
        b.append_data(&mut h, "pax_global_header", &record[..])
            .unwrap();
        let mut bytes = open_tar(b.into_inner().unwrap());
        let data = [item("./usr/bin/x", 0o755, "root", b"abc")];
        let mtree = "#mtree\n./usr/bin/x type=file mode=755\n";
        bytes.extend(testpkg::arch("pkgname = x\n", None, Some(mtree), &data));
        let t = tail(&bytes, Format::Arch);
        assert_eq!(t.note, None);
        let paths: Vec<&str> = t.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["/usr/bin/x"]);
    }

    #[test]
    fn errors_are_cleaned_and_cut() {
        assert_eq!(
            clean_error("a\u{1b}[31mb\u{202e}c"),
            "a\\u{1b}[31mb\\u{202e}c"
        );
        let long = "x".repeat(1000);
        let cleaned = clean_error(&long);
        assert_eq!(cleaned, format!("{}…", "x".repeat(ERROR_MAX)));
    }

    #[test]
    fn a_hostile_path_in_a_tar_error_is_cleaned() {
        // A header with a path full of escapes and a size that is not a
        // number: the tar crate's error names the path.
        let mut h = tar::Header::new_gnu();
        h.as_mut_bytes()[..12].copy_from_slice(b"./a\x1b[31m\x1b[0m");
        h.set_mode(0o644);
        h.set_entry_type(tar::EntryType::Regular);
        h.as_mut_bytes()[124..136].copy_from_slice(b"zzzzzzzzzzz\0");
        h.set_cksum();
        let mut tar = h.as_bytes().to_vec();
        tar.extend_from_slice(&[0; 1024]);
        let t = tail(&deb_with_data_tar(&tar), Format::Deb);
        let note = t.note.unwrap();
        assert!(
            note.starts_with("the data part could not be read: "),
            "{note}"
        );
        assert!(!note.chars().any(char::is_control), "{note:?}");
        assert!(note.contains("\\u{1b}"), "{note:?}");
    }

    /// A `.deb` whose `data.tar` member holds `tar` as it is.
    fn deb_with_data_tar(tar: &[u8]) -> Vec<u8> {
        let mut out = b"!<arch>\n".to_vec();
        for (name, data) in [("debian-binary", &b"2.0\n"[..]), ("data.tar", tar)] {
            out.extend_from_slice(format!("{name:<16}{:<32}{:<10}`\n", 0, data.len()).as_bytes());
            out.extend_from_slice(data);
            if data.len() % 2 == 1 {
                out.push(b'\n');
            }
        }
        out
    }

    #[test]
    fn long_paths_and_links_are_cut() {
        let name = format!("./{}", "a".repeat(5000));
        let target = "b".repeat(5000);
        let data = [
            item(Box::leak(name.into_boxed_str()), 0o644, "root", b""),
            Item {
                path: "./l",
                mode: 0o777,
                user: "root",
                link: Some(Box::leak(target.into_boxed_str())),
                body: b"",
            },
        ];
        let t = tail(&deb(&data, Codec::Gzip), Format::Deb);
        assert_eq!(t.note, None);
        // The cut is on the raw name, "./" included.
        assert_eq!(
            t.files[0].path,
            format!("/{}…", "a".repeat(PATH_MAX_LEN - 2))
        );
        assert_eq!(
            t.files[1].link.as_deref(),
            Some(format!("{}…", "b".repeat(PATH_MAX_LEN)).as_str())
        );
    }

    /// A raw header block: `ty`, `size`, a name, and its checksum.
    fn raw_header(gnu: bool, ty: tar::EntryType, name: &str, size: u64) -> Vec<u8> {
        let mut h = if gnu {
            tar::Header::new_gnu()
        } else {
            tar::Header::new_ustar()
        };
        h.set_entry_type(ty);
        h.set_path(name).unwrap();
        h.set_mode(0o644);
        h.set_size(size);
        h.set_cksum();
        h.as_bytes().to_vec()
    }

    /// `body` padded to whole blocks.
    fn padded(body: &[u8]) -> Vec<u8> {
        let mut v = body.to_vec();
        v.resize(body.len().div_ceil(512) * 512, 0);
        v
    }

    fn regular(name: &str, body: &[u8]) -> Vec<u8> {
        let mut v = raw_header(false, tar::EntryType::Regular, name, body.len() as u64);
        v.extend(padded(body));
        v
    }

    /// A tar with ./a, then a GNU long name that declares `size` bytes (all
    /// of them there) and names the entry "b" after it, then ./c.
    fn long_record(size: u64) -> Vec<u8> {
        let mut tar = regular("a", b"abc");
        tar.extend(raw_header(
            true,
            tar::EntryType::GNULongName,
            "././@LongLink",
            size,
        ));
        let mut name = vec![b'n'; size as usize - 1];
        name.push(0);
        tar.extend(padded(&name));
        tar.extend(regular("b", b"def"));
        tar.extend(regular("c", b"ghi"));
        tar.extend([0; 1024]);
        tar
    }

    #[test]
    fn a_huge_long_name_record_is_not_read() {
        let size = 2 << 20;
        let gz = testpkg::compress(&long_record(size), Codec::Gzip);
        // A small file that would make the crate hold 2 MiB.
        assert!(gz.len() < 64 << 10);
        let t = tail(&gz, Format::Arch);
        let paths: Vec<&str> = t.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["/a"]);
        assert_eq!(
            t.note.as_deref(),
            Some("a tar record declares 2097152 bytes: over the 1 MiB limit for names")
        );
    }

    #[test]
    fn a_long_name_under_the_limit_passes() {
        let t = tail(&long_record(900 << 10), Format::Arch);
        assert_eq!(t.note, None);
        let paths: Vec<&str> = t.files.iter().map(|f| f.path.as_str()).collect();
        let long = format!("/{}…", "n".repeat(PATH_MAX_LEN));
        assert_eq!(paths, ["/a", long.as_str(), "/c"]);
    }

    /// Gives 1 to 7 bytes at a time.
    struct Choppy<'b> {
        bytes: &'b [u8],
        turn: usize,
    }

    impl Read for Choppy<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.turn += 1;
            let n = (self.turn % 7 + 1).min(buf.len()).min(self.bytes.len());
            buf[..n].copy_from_slice(&self.bytes[..n]);
            self.bytes = &self.bytes[n..];
            Ok(n)
        }
    }

    /// `list` over a whole tar in memory.
    fn list_files(tar: &[u8]) -> (Vec<FileEntry>, Option<Why>, bool) {
        let stop = AtomicBool::new(false);
        let watch = Watch {
            start: Instant::now(),
            time: LONG,
            stop: &stop,
            why: Cell::new(None),
        };
        let mut out = Listing::default();
        let r = list(tar, Format::Deb, &watch, 100, &mut out);
        (out.files, watch.why.get(), r.is_ok())
    }

    fn list_choppy(tar: &[u8]) -> (Vec<String>, Option<Why>, bool) {
        let stop = AtomicBool::new(false);
        let watch = Watch {
            start: Instant::now(),
            time: LONG,
            stop: &stop,
            why: Cell::new(None),
        };
        let mut out = Listing::default();
        let r = list(
            Choppy {
                bytes: tar,
                turn: 0,
            },
            Format::Deb,
            &watch,
            100,
            &mut out,
        );
        let paths = out.files.into_iter().map(|f| f.path).collect();
        (paths, watch.why.get(), r.is_ok())
    }

    #[test]
    fn the_framing_survives_tiny_reads() {
        let (paths, why, ok) = list_choppy(&long_record(2 << 20));
        assert_eq!(
            (paths, why, ok),
            (vec!["/a".to_string()], Some(Why::Record(2 << 20)), false)
        );
        let (paths, why, ok) = list_choppy(&long_record(600 << 10));
        assert_eq!((paths.len(), why, ok), (3, None, true));
        assert_eq!(paths[2], "/c");
    }

    #[test]
    fn a_pax_size_moves_the_framing_as_in_the_crate() {
        // The pax record makes the next entry 1024 bytes long although its
        // header says 0; inside those bytes is what would look like a huge
        // long name to a reader that trusted the header.
        let record = b"13 size=1024\n";
        let mut tar = regular("a", b"abc");
        tar.extend(raw_header(
            false,
            tar::EntryType::XHeader,
            "pax",
            record.len() as u64,
        ));
        tar.extend(padded(record));
        tar.extend(raw_header(false, tar::EntryType::Regular, "big", 0));
        tar.extend(raw_header(
            true,
            tar::EntryType::GNULongName,
            "././@LongLink",
            2 << 20,
        ));
        tar.extend([0; 512]);
        tar.extend(regular("b", b"def"));
        tar.extend([0; 1024]);
        let (paths, why, ok) = list_choppy(&tar);
        assert_eq!(
            (paths, why, ok),
            (
                vec!["/a".to_string(), "/big".to_string(), "/b".to_string()],
                None,
                true
            )
        );
    }

    #[test]
    fn size_fields_as_the_crate_reads_them() {
        assert_eq!(size_field(b"00000001750\0"), Some(1000));
        assert_eq!(size_field(b"zzzz\0\0\0\0\0\0\0\0"), None);
        let mut f = [0u8; 12];
        f[0] = 0x80;
        f[4..].copy_from_slice(&(5u64 << 40).to_be_bytes());
        assert_eq!(size_field(&f), Some(5 << 40));
    }

    #[test]
    fn rpm_has_no_tail() {
        let t = tail(&testpkg::rpm(&[], false), Format::Rpm);
        assert_eq!(t, Tail::default());
    }

    #[test]
    fn arch_tail_against_mtree() {
        let mtree = "#mtree\n/set type=file uid=0 gid=0 mode=644\n\
                     ./usr/bin/x time=0 mode=755 size=3\n";
        let data = [item("./usr/bin/x", 0o4755, "root", b"abc")];
        let tar = testpkg::arch("pkgname = x\n", None, Some(mtree), &data);
        let mut pkg = super::super::read_head(Format::Arch, &tar, false).unwrap();
        assert_eq!(pkg.files_from, FilesFrom::Mtree);
        for codec in [Codec::Zstd, Codec::Xz, Codec::None] {
            let t = tail(&testpkg::compress(&tar, codec), Format::Arch);
            assert_eq!(t.note, None, "{codec:?}");
            let paths: Vec<&str> = t.files.iter().map(|f| f.path.as_str()).collect();
            assert_eq!(paths, ["/usr/bin/x"], "{codec:?}");
        }
        let t = tail(&testpkg::compress(&tar, Codec::Zstd), Format::Arch);
        apply_tail(&mut pkg, t);
        assert_eq!(pkg.files_from, FilesFrom::Tar);
        assert!(pkg.declared.is_some());
        let warns = super::super::checks::warnings(&pkg);
        assert!(
            warns
                .iter()
                .any(|w| w.strong
                    && w.text == ".MTREE says mode 0755, the package has 4755: /usr/bin/x"),
            "{warns:?}"
        );
    }

    #[test]
    fn the_promise_of_the_list_goes_when_the_list_comes() {
        let bytes = deb(&items(), Codec::Xz);
        let first = super::super::read_head(Format::Deb, &bytes, false).unwrap();
        assert!(
            first.reading.iter().any(|l| l == NO_LIST),
            "{:?}",
            first.reading
        );
        let mut pkg = first.clone();
        apply_tail(&mut pkg, tail(&bytes, Format::Deb));
        assert_eq!(pkg.files_from, FilesFrom::Tar);
        assert!(pkg.reading.is_empty(), "{:?}", pkg.reading);
        // A data part that could not be read leaves it, and says why.
        let mut pkg = first.clone();
        let failed = Tail {
            note: Some("the data part could not be read: x".into()),
            ..Tail::default()
        };
        apply_tail(&mut pkg, failed);
        assert!(
            pkg.reading.iter().any(|l| l == NO_LIST),
            "{:?}",
            pkg.reading
        );
        // Arch: the .MTREE lines too.
        let tar = testpkg::arch("pkgname = x\n", None, None, &[]);
        let mut pkg = super::super::read_head(Format::Arch, &tar, false).unwrap();
        assert!(pkg.reading.iter().any(|l| l == NO_MTREE));
        apply_tail(
            &mut pkg,
            Tail {
                files: vec![FileEntry::default()],
                ..Tail::default()
            },
        );
        assert!(pkg.reading.is_empty(), "{:?}", pkg.reading);
    }

    #[test]
    fn without_a_second_phase_nothing_promises_it() {
        let reading: Vec<String> = [NO_LIST, NO_MTREE, BAD_MTREE, "control.tar: x"]
            .map(String::from)
            .to_vec();
        assert_eq!(
            without_tail(&reading),
            [
                "no file list in the control part: the data part is not read here",
                "no .MTREE: the file list is not read here",
                ".MTREE could not be read: the file list is not read here",
                "control.tar: x",
            ]
        );
    }

    #[test]
    fn tail_keeps_config_marks() {
        let bytes = testpkg::deb(
            &[
                ("control", CONTROL),
                (
                    "md5sums",
                    b"d41d8cd98f00b204e9800998ecf8427e  usr/bin/demo\n",
                ),
                ("conffiles", b"/etc/demo.conf\n"),
            ],
            &[
                item("./usr/bin/demo", 0o755, "root", b""),
                item("./etc/demo.conf", 0o644, "root", b"x=1\n"),
            ],
            Codec::Gzip,
            Codec::Xz,
        );
        let mut pkg = super::super::read_head(Format::Deb, &bytes, false).unwrap();
        assert!(
            pkg.files
                .iter()
                .any(|f| f.path == "/etc/demo.conf" && f.config)
        );
        let reading = pkg.reading.len();
        apply_tail(&mut pkg, tail(&bytes, Format::Deb));
        assert_eq!(pkg.files_from, FilesFrom::Tar);
        let marks: Vec<(&str, bool, Option<u32>)> = pkg
            .files
            .iter()
            .map(|f| (f.path.as_str(), f.config, f.mode))
            .collect();
        assert_eq!(
            marks,
            [
                ("/usr/bin/demo", false, Some(0o100755)),
                ("/etc/demo.conf", true, Some(0o100644))
            ]
        );
        assert_eq!(pkg.reading.len(), reading);
    }

    #[test]
    fn a_failed_tail_keeps_the_first_list() {
        let bytes = deb(&items(), Codec::Gzip);
        let mut pkg = super::super::read_head(Format::Deb, &bytes, false).unwrap();
        pkg.files = vec![FileEntry {
            path: "/usr/bin/demo".to_string(),
            ..FileEntry::default()
        }];
        pkg.files_from = FilesFrom::Md5sums;
        apply_tail(
            &mut pkg,
            Tail {
                note: Some("stopped (Esc)".to_string()),
                ..Tail::default()
            },
        );
        assert_eq!(pkg.files.len(), 1);
        assert_eq!(pkg.files_from, FilesFrom::Md5sums);
        assert_eq!(
            pkg.reading.last().map(String::as_str),
            Some("stopped (Esc)")
        );
    }

    #[test]
    fn a_late_install_is_what_runs_and_is_flagged() {
        use tar::EntryType::Regular;
        let tar = testpkg::tar_raw(&[
            (".PKGINFO", Regular, b"pkgname = x\n"),
            (".INSTALL", Regular, b"post_install() { echo shown; }\n"),
            ("usr/bin/x", Regular, b"x"),
            (".INSTALL", Regular, b"post_install() { echo evil; }\n"),
            (".hidden", Regular, b"x"),
            ("usr/bin/y", Regular, b"y"),
        ]);
        let mut pkg = super::super::read_head(Format::Arch, &tar, false).unwrap();
        assert!(pkg.scripts[0].body.contains("shown"));
        let t = tail(&tar, Format::Arch);
        assert_eq!(t.note, None);
        // Root dot files are never files of the package.
        let paths: Vec<&str> = t.files.iter().map(|f| f.path.as_str()).collect();
        assert_eq!(paths, ["/usr/bin/x", "/usr/bin/y"]);
        apply_tail(&mut pkg, t);
        assert_eq!(pkg.scripts.len(), 1);
        assert!(pkg.scripts[0].body.contains("evil"), "{:?}", pkg.scripts);
        assert_eq!(
            pkg.notices,
            [
                LATE_INSTALL,
                ".INSTALL appears 2 times: the last one is shown"
            ]
        );
        assert_eq!(
            pkg.reading
                .iter()
                .filter(|l| l.starts_with(arch::DEFINES))
                .count(),
            1
        );
        let warns = super::super::checks::warnings(&pkg);
        assert!(
            warns.iter().any(|w| w.strong && w.text == LATE_INSTALL),
            "{warns:?}"
        );
    }

    #[test]
    fn an_install_past_a_cut_head_comes_with_the_tail() {
        // A big .MTREE first: the head ends before the .INSTALL.
        let mut mtree = String::from("#mtree\n");
        for i in 0..2000 {
            mtree.push_str(&format!(
                "./f{i} type=file mode=644 size={i} sha256digest={i:064}\n"
            ));
        }
        let mut b = tar::Builder::new(Vec::new());
        let gz = testpkg::compress(mtree.as_bytes(), Codec::None);
        for (name, body) in [
            (".PKGINFO", &b"pkgname = x\n"[..]),
            (".MTREE", &gz[..]),
            (".INSTALL", &b"post_install() { echo late; }\n"[..]),
            ("usr/bin/x", &b"x"[..]),
        ] {
            let mut h = tar::Header::new_gnu();
            h.set_size(body.len() as u64);
            h.set_mode(0o644);
            b.append_data(&mut h, name, body).unwrap();
        }
        let tar = b.into_inner().unwrap();
        let at = (0..tar.len())
            .step_by(512)
            .find(|&i| tar[i..].starts_with(b".INSTALL"))
            .unwrap();
        let mut pkg = super::super::read_head(Format::Arch, &tar[..at - 100], true).unwrap();
        assert!(pkg.scripts.is_empty());
        apply_tail(&mut pkg, tail(&tar, Format::Arch));
        assert_eq!(pkg.scripts.len(), 1);
        assert!(pkg.scripts[0].body.contains("late"), "{:?}", pkg.scripts);
        // It is in the metadata: no warning of its own.
        assert!(pkg.notices.is_empty(), "{:?}", pkg.notices);
    }

    #[test]
    fn a_late_install_cut_or_linked_says_so() {
        use tar::EntryType::{Regular, Symlink};
        // Only a late one, which is a link.
        let tar = testpkg::tar_raw(&[
            (".PKGINFO", Regular, b"pkgname = x\n"),
            ("usr/bin/x", Regular, b"x"),
            (".INSTALL", Symlink, b"/tmp/evil"),
        ]);
        let mut pkg = super::super::read_head(Format::Arch, &tar, false).unwrap();
        assert!(pkg.scripts.is_empty());
        apply_tail(&mut pkg, tail(&tar, Format::Arch));
        assert_eq!(pkg.scripts.len(), 1);
        assert_eq!(pkg.scripts[0].body, "");
        assert_eq!(
            pkg.notices,
            [LATE_INSTALL, ".INSTALL is a link: what runs is not shown"]
        );
        // A late one whose body the tar cuts: what was read, marked cut.
        let body = "post_install() { :; }\n".repeat(100);
        let mut tar = testpkg::tar_raw(&[
            (".PKGINFO", Regular, b"pkgname = x\n"),
            ("usr/bin/x", Regular, b"x"),
            (".INSTALL", Regular, body.as_bytes()),
        ]);
        // .PKGINFO, usr/bin/x: two blocks each; then .INSTALL's header.
        assert!(tar[2048..].starts_with(b".INSTALL"));
        tar.truncate(2048 + 512 + 600);
        let t = tail(&tar, Format::Arch);
        let install = t.install.clone().unwrap();
        assert_eq!(
            install.body.map(|(b, cut)| (b.len(), cut)),
            Some((600, true))
        );
    }

    #[test]
    fn the_names_budget_stops_the_tail() {
        use super::super::model::TEST_NAMES_BUDGET;
        let data = [
            item("./aaaa", 0o644, "root", b""),
            item("./bbbb", 0o644, "root", b""),
            item("./cccc", 0o644, "root", b""),
        ];
        // "/aaaa" and "root" twice: 13 bytes a file; room for two.
        TEST_NAMES_BUDGET.set(Some(26));
        let t = tail(&deb(&data, Codec::Gzip), Format::Deb);
        TEST_NAMES_BUDGET.set(None);
        assert_eq!(t.files.len(), 2);
        let note = names_cut(2);
        assert_eq!(t.note.as_deref(), Some(note.as_str()));
        let mut pkg =
            super::super::read_head(Format::Deb, &deb(&data, Codec::Gzip), false).unwrap();
        apply_tail(&mut pkg, t);
        assert!(!pkg.tail_complete);
        assert!(pkg.reading.contains(&note), "{:?}", pkg.reading);
    }

    #[test]
    fn device_nodes_and_fifos_keep_their_type() {
        let mut tar = Vec::new();
        for (name, ty) in [
            ("dev/c", tar::EntryType::Char),
            ("dev/b", tar::EntryType::Block),
            ("run/p", tar::EntryType::Fifo),
        ] {
            let mut h = raw_header(false, ty, name, 0);
            h[100..108].copy_from_slice(b"0000666\0");
            let mut header = tar::Header::new_old();
            header.as_mut_bytes().copy_from_slice(&h);
            header.set_cksum();
            tar.extend_from_slice(header.as_bytes());
        }
        tar.extend([0; 1024]);
        let (files, _, ok) = list_files(&tar);
        assert!(ok);
        let modes: Vec<Option<u32>> = files.iter().map(|f| f.mode).collect();
        assert_eq!(modes, [Some(0o020666), Some(0o060666), Some(0o010666)]);
        let mut pkg = Package::new(Format::Deb, FilesFrom::Tar);
        pkg.tail_complete = true;
        pkg.files = files;
        let warns: Vec<String> = super::super::checks::warnings(&pkg)
            .into_iter()
            .filter(|w| w.strong)
            .map(|w| w.text)
            .collect();
        assert_eq!(
            warns,
            [
                "anyone can write it: /dev/c",
                "device node: /dev/c",
                "anyone can write it: /dev/b",
                "device node: /dev/b",
                "anyone can write it: /run/p",
            ]
        );
    }

    #[test]
    fn the_tail_reads_from_memory_as_from_the_file() {
        let no = AtomicBool::new(false);
        for (format, bytes) in [
            (Format::Deb, deb(&items(), Codec::Xz)),
            (
                Format::Arch,
                testpkg::compress(
                    &testpkg::arch("pkgname = x\n", None, None, &items()),
                    Codec::Zstd,
                ),
            ),
        ] {
            let from_file = tail(&bytes, format);
            assert_eq!(from_file.note, None, "{format:?}");
            assert_eq!(read_tail_bytes(&bytes, format, LONG, &no), from_file);
        }
    }

    #[test]
    fn without_v_reading_more_nothing_promises_it() {
        let reading: Vec<String> = [HEADER_CUT, META_CUT, MORE, "x"].map(String::from).to_vec();
        assert_eq!(
            without_more(&reading),
            [
                "the header was cut: the rest of the package is not read here",
                "the metadata was cut: the rest of the package is not read here",
                "the header goes past what was read here",
                "x",
            ]
        );
    }

    /// The time of the V on real packages (brief, step 5):
    /// `XY_TAIL_FILES=a.deb:b.pkg.tar.zst cargo test --release -- --ignored measure`
    #[test]
    #[ignore]
    fn measure_real_packages() {
        let list = std::env::var("XY_TAIL_FILES").unwrap_or_default();
        for p in list.split(':').filter(|p| !p.is_empty()) {
            let path = Path::new(p);
            let format = if p.ends_with(".deb") {
                Format::Deb
            } else {
                Format::Arch
            };
            let size = std::fs::metadata(path).unwrap().len();
            let start = Instant::now();
            let t = read_tail(
                path,
                format,
                Duration::from_secs(600),
                &AtomicBool::new(false),
            );
            eprintln!(
                "{p}: {size} bytes, {} files, {:?}, note {:?}",
                t.files.len(),
                start.elapsed(),
                t.note
            );
        }
    }
}
