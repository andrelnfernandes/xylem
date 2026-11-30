//! The second phase of the V: the headers of the package's data tar (the
//! `data.tar*` member of a `.deb`, the whole tar of an Arch package), read in
//! streaming from the file for the modes, owners and links of every file.
//! Only the headers are kept; the contents are skipped by the `tar` crate.

use std::cell::Cell;
use std::collections::HashSet;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::ar;
use super::arch::LEADING;
use super::decode::{self, Codec};
use super::limits::{MAX_EVENTS, MAX_FILES, TAIL_BYTES};
use super::model::{FileEntry, FilesFrom, Format, Package, escape_bytes, package_path};
use crate::decompress::{Compression, VIEW_DICT};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tail {
    pub files: Vec<FileEntry>,
    pub note: Option<String>,
}

/// Reads from the file, in streaming, only the headers of the data tar (.deb:
/// the data.tar* member; Arch: the whole file). Stops at TAIL_BYTES
/// decompressed, MAX_FILES entries, `time`, or when `stop` turns true; `note`
/// says which.
pub fn read_tail(path: &Path, format: Format, time: Duration, stop: &AtomicBool) -> Tail {
    read_tail_with(path, format, time, stop, TAIL_BYTES, MAX_FILES)
}

/// Joins the second phase to the package: replaces `files` (keeping the
/// `config` marks by path), `files_from = Tar`, and adds `note` to `reading`.
/// A data part that gave no file and a note (it could not be read) leaves the
/// list of the first phase in place.
pub fn apply_tail(pkg: &mut Package, tail: Tail) {
    if pkg.format == Format::Rpm {
        return;
    }
    let failed = tail.files.is_empty() && tail.note.is_some();
    if !failed {
        let config: HashSet<String> = pkg
            .files
            .iter()
            .filter(|f| f.config)
            .map(|f| f.path.clone())
            .collect();
        pkg.files = tail.files;
        for f in &mut pkg.files {
            f.config |= config.contains(&f.path);
        }
        pkg.files_from = FilesFrom::Tar;
    }
    pkg.reading.extend(tail.note);
}

/// Why the reading stopped early.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Why {
    Cap,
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

/// The tar ended, or `max_files` entries were read and there were more.
enum End {
    Done,
    MaxFiles,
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
    if format == Format::Rpm {
        return Tail::default();
    }
    let watch = Watch {
        start: Instant::now(),
        time,
        stop,
        why: Cell::new(None),
    };
    let mut files = Vec::new();
    let result = walk(path, format, &watch, byte_cap, max_files, &mut files);
    let note = match (watch.why.get(), result) {
        (Some(Why::Cap), _) => Some(format!(
            "data.tar read up to {} MiB: the rest of the list is missing",
            TAIL_BYTES >> 20
        )),
        (Some(Why::Time), _) => Some(format!(
            "took more than {}: the list may be incomplete",
            crate::decompress::duration_text(time)
        )),
        (Some(Why::Stop), _) => Some("stopped (Esc)".to_string()),
        (None, Ok(End::MaxFiles)) => Some(format!("stopped after {max_files} files")),
        (None, Ok(End::Done)) => None,
        (None, Err(e)) => Some(format!(
            "the data part could not be read: {}",
            crate::decompress::clear_memory_error(e, VIEW_DICT)
        )),
    };
    Tail { files, note }
}

fn walk(
    path: &Path,
    format: Format,
    watch: &Watch,
    byte_cap: u64,
    max_files: usize,
    files: &mut Vec<FileEntry>,
) -> io::Result<End> {
    let mut file = crate::viewer::open_regular(path)?;
    let (source, codec): (Box<dyn Read>, Codec) = match format {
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
    let mut archive = tar::Archive::new(Counted {
        inner: decoded,
        watch,
        left: Some(byte_cap),
    });
    // Arch: the package's own metadata files come first and are not files of
    // the package.
    let mut leading = format == Format::Arch;
    for e in archive.entries()? {
        let e = e?;
        let header = e.header();
        let ty = header.entry_type();
        let raw = e.path_bytes();
        if leading {
            let name = raw.strip_prefix(b"./").unwrap_or(&raw);
            if ty.is_file() && LEADING.contains(&name) {
                continue;
            }
            leading = false;
        }
        if matches!(
            ty,
            tar::EntryType::XGlobalHeader
                | tar::EntryType::XHeader
                | tar::EntryType::GNULongName
                | tar::EntryType::GNULongLink
        ) {
            continue;
        }
        let path = package_path(&raw);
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
            Some(n) if !n.is_empty() => Some(escape_bytes(n)),
            _ => id.ok().map(|i| i.to_string()),
        };
        files.push(FileEntry {
            mode: header.mode().ok().map(|m| (m & 0o7777) | type_bits),
            user: owner(header.username_bytes(), header.uid()),
            group: owner(header.groupname_bytes(), header.gid()),
            size: Some(e.size()),
            link: (ty == tar::EntryType::Symlink)
                .then(|| e.link_name_bytes().map(|l| escape_bytes(&l)))
                .flatten(),
            config: false,
            not_utf8: std::str::from_utf8(&raw).is_err(),
            path,
        });
    }
    Ok(End::Done)
}

/// Walks the `ar` headers of a `.deb` (seeking over the members) up to the
/// `data.tar*` member, and leaves `file` at its data; returns its size and
/// compression.
fn find_data(file: &mut File, watch: &Watch) -> io::Result<(u64, Codec)> {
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
fn outer_codec(file: &mut File) -> io::Result<Codec> {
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

    fn write(bytes: &[u8]) -> tempfile::NamedTempFile {
        let mut f = tempfile::NamedTempFile::new().unwrap();
        std::io::Write::write_all(&mut f, bytes).unwrap();
        f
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
            Some("data.tar read up to 256 MiB: the rest of the list is missing")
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
                files: vec![],
                note: Some("stopped (Esc)".to_string()),
            },
        );
        assert_eq!(pkg.files.len(), 1);
        assert_eq!(pkg.files_from, FilesFrom::Md5sums);
        assert_eq!(
            pkg.reading.last().map(String::as_str),
            Some("stopped (Esc)")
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
