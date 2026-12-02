//! Arch packages: the metadata files at the head of the (already
//! decompressed) tar are read in memory, and the rest is not touched here.

use std::collections::HashSet;
use std::io::Read;

use super::decode::{self, Codec};
use super::limits::{CONTROL_MAX, MAX_EVENTS, MAX_FILES, OWNER_MAX_LEN, PATH_MAX_LEN, SCRIPT_MAX};
use super::model::{
    FileEntry, FilesFrom, Format, Names, Package, Script, escape_bytes, long_name, names_cut,
    not_regular, owner_name, package_path, repeated,
};

const SUMMARY: &[&str] = &[
    "pkgname",
    "pkgver",
    "pkgdesc",
    "url",
    "arch",
    "packager",
    "size",
    "license",
    "builddate",
];
const RELATIONS: &[&str] = &["depend", "optdepend", "conflict", "provides", "replaces"];
const INSTALL_FUNCTIONS: &[&str] = &[
    "pre_install",
    "post_install",
    "pre_upgrade",
    "post_upgrade",
    "pre_remove",
    "post_remove",
];
/// Names that may come before the first file of the package.
pub const LEADING: &[&[u8]] = &[
    b".BUILDINFO",
    b".MTREE",
    b".PKGINFO",
    b".INSTALL",
    b".CHANGELOG",
];
/// The file list is for the second phase of V (see `tail::PROMISES`).
pub const NO_MTREE: &str = "no .MTREE: V reads the file list from the tar";
pub const BAD_MTREE: &str = ".MTREE could not be read: V reads the file list from the tar";
pub const META_CUT: &str = "the metadata was cut: V reads the whole package";
/// The start of the reading line that names the functions of `.INSTALL`.
pub const DEFINES: &str = ".INSTALL defines ";

/// The tar begins with the package's own files, `.PKGINFO` among them.
pub fn is_arch(data: &[u8]) -> bool {
    let mut archive = tar::Archive::new(data);
    let Ok(entries) = archive.entries() else {
        return false;
    };
    let mut found = false;
    for e in entries.take(LEADING.len() + 1) {
        let Ok(e) = e else { break };
        let name = e.path_bytes();
        let name = name.strip_prefix(b"./").unwrap_or(&name);
        if !e.header().entry_type().is_file() || !LEADING.contains(&name) {
            break;
        }
        found |= name == b".PKGINFO";
    }
    found
}

#[derive(Default)]
struct Meta {
    pkginfo: Option<Vec<u8>>,
    install: Option<(Vec<u8>, bool)>,
    mtree: Option<Vec<u8>>,
    /// Some metadata entry ran past the bytes, or the bytes ended before a
    /// file of the package showed that the metadata was over.
    cut: bool,
    /// The metadata entry that failed to read, with the reason.
    errors: Vec<String>,
    /// The `.MTREE` entry was cut.
    mtree_cut: bool,
    /// Strong warnings: a metadata name that repeats or is not a file.
    notices: Vec<String>,
    /// The last `.INSTALL` is not a file.
    install_odd: bool,
}

/// The metadata files read, in the order of their warnings.
const WANTED: &[&[u8]] = &[b".PKGINFO", b".INSTALL", b".MTREE"];

fn read_meta(data: &[u8], cut: bool) -> Meta {
    let mut meta = Meta::default();
    let mut archive = tar::Archive::new(data);
    let entries = match archive.entries() {
        Ok(e) => e,
        Err(e) => {
            if cut {
                meta.cut = true;
            } else {
                meta.errors.push(format!("tar: {e}"));
            }
            return meta;
        }
    };
    let mut reached_files = false;
    // Per name of `WANTED`: how many entries, and whether the last one is a
    // link (hard or symbolic) or something else that is not a file.
    let mut times = [0usize; 3];
    let mut odd: [Option<bool>; 3] = [None; 3];
    for (i, e) in entries.enumerate() {
        if i >= MAX_EVENTS {
            break;
        }
        let mut e = match e {
            Ok(e) => e,
            Err(err) => {
                if cut {
                    meta.cut = true;
                } else {
                    meta.errors.push(format!("tar: {err}"));
                }
                break;
            }
        };
        let raw = e.path_bytes().into_owned();
        let name = raw.strip_prefix(b"./").unwrap_or(&raw).to_vec();
        if !name.starts_with(b".") {
            reached_files = true;
            break;
        }
        let Some(slot) = WANTED.iter().position(|w| *w == name.as_slice()) else {
            continue;
        };
        times[slot] += 1;
        let ty = e.header().entry_type();
        if !ty.is_file() {
            // The last copy is what pacman reads: this one, not a file.
            odd[slot] = Some(matches!(ty, tar::EntryType::Link | tar::EntryType::Symlink));
            // The .PKGINFO read so far stays: without one there is no report.
            match slot {
                1 => meta.install = None,
                2 => meta.mtree = None,
                _ => {}
            }
            continue;
        }
        odd[slot] = None;
        let size = e.header().size().unwrap_or(0);
        let mut body = Vec::new();
        let read = e.by_ref().take(CONTROL_MAX).read_to_end(&mut body);
        // Short against what the header promised (and the cap allows): the
        // bytes ended inside the entry.
        let short = (body.len() as u64) < size.min(CONTROL_MAX);
        if short && !cut {
            let why = read.err().map(|x| x.to_string()).unwrap_or_default();
            meta.errors
                .push(format!("{}: cut {why}", escape_bytes(&name)));
        }
        meta.cut |= short;
        // The last copy wins, as when pacman extracts the tar.
        match slot {
            0 => meta.pkginfo = Some(body),
            1 => meta.install = Some((body, short || size > CONTROL_MAX)),
            _ => {
                meta.mtree_cut = short;
                meta.mtree = Some(body);
            }
        }
        if short {
            break;
        }
    }
    for (slot, w) in WANTED.iter().enumerate() {
        let name = escape_bytes(w);
        match odd[slot] {
            Some(link) => meta.notices.push(not_regular(&name, link, slot == 1)),
            None if times[slot] > 1 => meta.notices.push(repeated(&name, times[slot])),
            None => {}
        }
    }
    meta.install_odd = odd[1].is_some();
    // The bytes ended without a file of the package to close the metadata.
    if cut && !reached_files {
        meta.cut = true;
    }
    meta
}

pub fn read_head(data: &[u8], cut: bool) -> Result<Package, String> {
    let meta = read_meta(data, cut);
    let Some(pkginfo) = &meta.pkginfo else {
        return Err(if meta.cut {
            "the .PKGINFO was not in the bytes read".to_string()
        } else {
            "no .PKGINFO in the package".to_string()
        });
    };
    let mut pkg = Package::new(Format::Arch, FilesFrom::None);
    pkg.reading.extend(meta.errors.iter().cloned());
    pkg.notices.extend(meta.notices.iter().cloned());
    let backup = read_pkginfo(pkginfo, &mut pkg);
    if let Some((body, install_cut)) = &meta.install {
        let (script, defines) = install_script(body, *install_cut);
        pkg.scripts.push(script);
        pkg.reading.extend(defines);
    } else if meta.install_odd {
        // A .INSTALL that is not a file still runs: its name is shown.
        pkg.scripts.push(install_script(b"", false).0);
    }
    if let Some(gz) = &meta.mtree {
        read_mtree(gz, meta.mtree_cut, &mut pkg);
    }
    if pkg.files_from == FilesFrom::None {
        pkg.reading.push(if meta.mtree.is_some() {
            BAD_MTREE.to_string()
        } else {
            NO_MTREE.to_string()
        });
    }
    if !backup.is_empty() {
        let set: HashSet<String> = backup.into_iter().collect();
        for f in &mut pkg.files {
            f.config |= set.contains(&f.path);
        }
    }
    if meta.cut {
        pkg.reading.push(META_CUT.to_string());
    }
    Ok(pkg)
}

/// Fills the summary and relations; returns the `backup` paths.
fn read_pkginfo(bytes: &[u8], pkg: &mut Package) -> Vec<String> {
    let mut fields: Vec<(String, String)> = Vec::new();
    for line in bytes.split(|&c| c == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line).trim_ascii();
        if line.is_empty() || line.starts_with(b"#") {
            continue;
        }
        let Some(i) = line.iter().position(|&c| c == b'=') else {
            continue;
        };
        fields.push((
            escape_bytes(line[..i].trim_ascii()),
            escape_bytes(line[i + 1..].trim_ascii()),
        ));
    }
    let all = |k: &str| -> Vec<&str> {
        fields
            .iter()
            .filter(|(f, v)| f == k && !v.is_empty())
            .map(|(_, v)| v.as_str())
            .collect()
    };
    for k in SUMMARY {
        let values = all(k);
        let Some(first) = values.first() else {
            continue;
        };
        let v = match *k {
            "license" => values.join(", "),
            "size" => match first.parse::<u64>() {
                Ok(n) => format!("{n} bytes"),
                Err(_) => first.to_string(),
            },
            "builddate" => first
                .parse::<i64>()
                .ok()
                .and_then(|t| chrono::DateTime::from_timestamp(t, 0))
                .map(|d| d.format("%Y-%m-%d %H:%M:%S UTC").to_string())
                .unwrap_or_else(|| first.to_string()),
            _ => first.to_string(),
        };
        pkg.summary.push((k.to_string(), v));
    }
    for k in RELATIONS {
        let list: Vec<String> = all(k).into_iter().map(str::to_string).collect();
        if !list.is_empty() {
            pkg.relations.push((k.to_string(), list));
        }
    }
    all("backup")
        .into_iter()
        .map(|p| package_path(p.as_bytes()))
        .collect()
}

/// The script of an `.INSTALL`, and the reading line that names its
/// functions.
pub fn install_script(bytes: &[u8], cut: bool) -> (Script, Option<String>) {
    let head = &bytes[..bytes.len().min(SCRIPT_MAX)];
    let mut body = escape_bytes(head);
    let mut cut = cut || bytes.len() > SCRIPT_MAX;
    if body.len() > SCRIPT_MAX {
        let mut end = SCRIPT_MAX;
        while !body.is_char_boundary(end) {
            end -= 1;
        }
        body.truncate(end);
        cut = true;
    }
    let defined: Vec<&str> = INSTALL_FUNCTIONS
        .iter()
        .copied()
        .filter(|f| defines(&body, f))
        .collect();
    let defines = (!defined.is_empty()).then(|| format!("{DEFINES}{}", defined.join(", ")));
    let script = Script {
        name: ".INSTALL".to_string(),
        interpreter: Some("/bin/sh".to_string()),
        body,
        cut,
    };
    (script, defines)
}

/// A line that begins a shell function: `name()`, `name ()` or
/// `function name`.
fn defines(text: &str, name: &str) -> bool {
    text.lines().any(|l| {
        let l = l.trim_start();
        let l = l.strip_prefix("function ").map_or(l, str::trim_start);
        l.strip_prefix(name)
            .is_some_and(|r| r.trim_start().starts_with('(') || r.trim_start().starts_with('{'))
    })
}

/// The keywords of an .MTREE line, as slices of the text, each already cut
/// to what the reader can use (see `kept`): a line copies the `/set` ones
/// without copying their bytes.
#[derive(Default, Clone, Copy)]
struct Keys<'a> {
    kind: Option<&'a [u8]>,
    mode: Option<&'a [u8]>,
    uid: Option<&'a [u8]>,
    gid: Option<&'a [u8]>,
    uname: Option<&'a [u8]>,
    gname: Option<&'a [u8]>,
    size: Option<&'a [u8]>,
    link: Option<&'a [u8]>,
}

/// Bytes kept of a keyword that is a number or a word (`type`, `mode`, `uid`,
/// `size`...), after its leading zeros: more than any real value has.
const WORD_MAX: usize = 64;

impl<'a> Keys<'a> {
    fn slot(&mut self, key: &[u8]) -> Option<&mut Option<&'a [u8]>> {
        Some(match key {
            b"type" => &mut self.kind,
            b"mode" => &mut self.mode,
            b"uid" => &mut self.uid,
            b"gid" => &mut self.gid,
            b"uname" => &mut self.uname,
            b"gname" => &mut self.gname,
            b"size" => &mut self.size,
            b"link" => &mut self.link,
            _ => return None,
        })
    }

    /// Sets the keywords of the `key=value` words.
    fn read(&mut self, words: impl Iterator<Item = &'a [u8]>) {
        for w in words {
            if let Some(i) = w.iter().position(|&c| c == b'=') {
                let (key, value) = (&w[..i], &w[i + 1..]);
                if let Some(s) = self.slot(key) {
                    *s = Some(kept(key, value));
                }
            }
        }
    }
}

/// What is kept of a keyword's value, so that every line costs the same
/// however long the values of a `/set` are: a link target enough to fill
/// `PATH_MAX_LEN` bytes after its escapes are undone (each takes 4 bytes),
/// a name `OWNER_MAX_LEN` and one more (to know it was cut), and a number
/// `WORD_MAX` bytes after its leading zeros.
fn kept<'a>(key: &[u8], value: &'a [u8]) -> &'a [u8] {
    let max = match key {
        b"link" => 4 * (PATH_MAX_LEN + 2),
        b"uname" | b"gname" => OWNER_MAX_LEN + 1,
        _ => {
            let digits = value
                .iter()
                .position(|&c| c != b'0')
                .unwrap_or(value.len().saturating_sub(1));
            let value = &value[digits..];
            return &value[..value.len().min(WORD_MAX)];
        }
    };
    &value[..value.len().min(max)]
}

/// Undoes the octal escapes (`\040`) of an .MTREE word, up to one byte
/// past `PATH_MAX_LEN` (enough to see that the name is cut).
fn unvis(b: &[u8]) -> Vec<u8> {
    unvis_to(b, PATH_MAX_LEN + 1)
}

/// `unvis` up to `max` bytes.
fn unvis_to(b: &[u8], max: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(b.len().min(max));
    let mut i = 0;
    while i < b.len() && out.len() < max {
        if b[i] == b'\\'
            && i + 3 < b.len()
            && b[i + 1..i + 4].iter().all(|c| (b'0'..=b'7').contains(c))
        {
            let v = b[i + 1..i + 4]
                .iter()
                .fold(0u32, |a, c| a * 8 + u32::from(c - b'0'));
            out.push(v as u8);
            i += 4;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    out
}

fn read_mtree(gz: &[u8], entry_cut: bool, pkg: &mut Package) {
    let mut r = decode::reader(gz, Codec::Gzip, crate::decompress::VIEW_DICT);
    let (bytes, capped, err) = match &mut r {
        Ok(r) => decode::read_partial(r, CONTROL_MAX as usize),
        Err(e) => (
            Vec::new(),
            false,
            Some(std::io::Error::new(e.kind(), e.to_string())),
        ),
    };
    let broken = err.is_some() || capped;
    if let Some(e) = &err
        && !entry_cut
    {
        if bytes.is_empty() {
            pkg.reading.push(format!(".MTREE: {e}"));
            return;
        }
        pkg.reading.push(format!(".MTREE: {e}"));
    }
    if capped {
        pkg.reading
            .push(".MTREE: only the first 16 MiB read".to_string());
    }
    let mut text: &[u8] = &bytes;
    // A cut stream ends in the middle of a line: that one is not read.
    if broken && !text.ends_with(b"\n") {
        let end = text.iter().rposition(|&c| c == b'\n').map_or(0, |i| i + 1);
        text = &text[..end];
    }
    let mut set = Keys::default();
    let mut files: Vec<FileEntry> = Vec::new();
    let mut names = Names::default();
    // Whether every line was read: a cut stream or a cap leaves it partial.
    let mut complete = !broken;
    for line in text.split(|&c| c == b'\n') {
        let mut words = line
            .split(|c| c.is_ascii_whitespace())
            .filter(|w| !w.is_empty());
        let Some(first) = words.next() else { continue };
        if first.starts_with(b"#") {
            continue;
        }
        match first {
            b"/set" => set.read(words),
            b"/unset" => {
                for w in words {
                    if w == b"all" {
                        set = Keys::default();
                    } else if let Some(s) = set.slot(w) {
                        *s = None;
                    }
                }
            }
            _ => {
                let mut keys = set;
                keys.read(words);
                let raw = unvis(first);
                if let Some(f) = entry(&raw, first, &keys) {
                    if files.len() >= MAX_FILES {
                        pkg.reading
                            .push(format!(".MTREE: only the first {MAX_FILES} files read"));
                        complete = false;
                        break;
                    }
                    if !names.take(&f) {
                        pkg.reading
                            .push(format!(".MTREE: {}", names_cut(files.len())));
                        complete = false;
                        break;
                    }
                    files.push(f);
                }
            }
        }
    }
    pkg.files_from = FilesFrom::Mtree;
    pkg.files = files;
    pkg.mtree_complete = complete;
}

fn text<'a>(v: &Option<&'a [u8]>) -> Option<&'a str> {
    v.and_then(|b| std::str::from_utf8(b).ok())
}

/// `None` for the root and for the package's own files (`.PKGINFO`...).
/// `raw` is `word` with its escapes undone, perhaps cut (see `unvis`).
fn entry(raw: &[u8], word: &[u8], k: &Keys) -> Option<FileEntry> {
    let first = raw
        .split(|&c| c == b'/')
        .find(|p| !p.is_empty() && *p != b".")?;
    if first.starts_with(b".") {
        return None;
    }
    let type_bits = match text(&k.kind) {
        Some("file") => 0o100000,
        Some("dir") => 0o040000,
        Some("link") => 0o120000,
        Some("char") => 0o020000,
        Some("block") => 0o060000,
        Some("fifo") => 0o010000,
        Some("socket") => 0o140000,
        _ => 0,
    };
    let mode = text(&k.mode)
        .and_then(|m| u32::from_str_radix(m, 8).ok())
        .map(|m| (m & 0o7777) | type_bits);
    let owner = |name: &Option<&[u8]>, id: &Option<&[u8]>| name.or(*id).map(owner_name);
    Some(FileEntry {
        path: long_name(raw, package_path),
        mode,
        user: owner(&k.uname, &k.uid),
        group: owner(&k.gname, &k.gid),
        size: text(&k.size).and_then(|s| s.parse().ok()),
        link: k.link.map(|l| long_name(&unvis(l), escape_bytes)),
        config: false,
        not_utf8: !utf8(raw, word),
    })
}

/// Whether the name `word` is UTF-8 once its escapes are undone. `raw` is
/// that, perhaps cut inside a character: a cut name is undone again whole
/// (the line is already in memory, so this costs no more than reading it).
fn utf8(raw: &[u8], word: &[u8]) -> bool {
    if raw.len() <= PATH_MAX_LEN {
        return std::str::from_utf8(raw).is_ok();
    }
    std::str::from_utf8(&unvis_to(word, usize::MAX)).is_ok()
}

#[cfg(test)]
mod tests {
    use super::super::testpkg::{self, Item};
    use super::super::{FilesFrom, Format, detect, read_head};

    const PKGINFO: &str = "# Generated by makepkg\npkgname = demo\npkgver = 1.0-1\n\
pkgdesc = A demo\nurl = https://example.org\nbuilddate = 1700000000\n\
packager = Someone\nsize = 4096\narch = x86_64\nlicense = MIT\nlicense = GPL\n\
depend = glibc\ndepend = bash>=5\noptdepend = git: for vcs\nconflict = old\n\
provides = demo-bin\nreplaces = older\nbackup = etc/demo.conf\n";

    fn data() -> Vec<Item> {
        vec![Item {
            path: "usr/bin/demo",
            mode: 0o755,
            user: "root",
            link: None,
            body: b"x",
        }]
    }

    fn head(t: &[u8]) -> super::super::Package {
        read_head(Format::Arch, t, false).unwrap()
    }

    #[test]
    fn arch_is_detected_by_pkginfo_and_a_plain_tar_is_not() {
        let t = testpkg::arch(PKGINFO, None, None, &data());
        assert_eq!(detect(&t), Some(Format::Arch));
        let mut plain = tar::Builder::new(Vec::new());
        let mut h = tar::Header::new_gnu();
        h.set_size(1);
        h.set_mode(0o644);
        plain.append_data(&mut h, "usr/bin/x", &b"x"[..]).unwrap();
        assert_eq!(detect(&plain.into_inner().unwrap()), None);
        assert_eq!(detect(b"not a tar at all"), None);
        // Metadata without a .PKGINFO is not enough.
        let mut b = tar::Builder::new(Vec::new());
        let mut h = tar::Header::new_gnu();
        h.set_size(1);
        h.set_mode(0o644);
        b.append_data(&mut h, ".MTREE", &b"x"[..]).unwrap();
        assert_eq!(detect(&b.into_inner().unwrap()), None);
    }

    #[test]
    fn pkginfo_summary_relations_and_backup() {
        let mtree = "#mtree\n./etc/demo.conf type=file mode=644 uid=0 gid=0\n";
        let p = head(&testpkg::arch(PKGINFO, None, Some(mtree), &data()));
        let s = |k: &str| {
            p.summary
                .iter()
                .find(|(n, _)| n == k)
                .map(|(_, v)| v.as_str())
        };
        assert_eq!(s("pkgname"), Some("demo"));
        assert_eq!(s("size"), Some("4096 bytes"));
        assert_eq!(s("license"), Some("MIT, GPL"));
        assert_eq!(s("builddate"), Some("2023-11-14 22:13:20 UTC"));
        assert!(p.summary.iter().all(|(k, _)| k != "backup"));
        let r = |k: &str| {
            p.relations
                .iter()
                .find(|(n, _)| n == k)
                .map(|(_, v)| v.clone())
        };
        assert_eq!(r("depend"), Some(vec!["glibc".into(), "bash>=5".into()]));
        assert_eq!(r("optdepend"), Some(vec!["git: for vcs".into()]));
        assert_eq!(r("replaces"), Some(vec!["older".into()]));
        assert!(p.files[0].config);
        // The .MTREE's list becomes `declared` only when the tar's comes.
        assert_eq!(p.declared, None);
    }

    #[test]
    fn install_script_and_its_functions() {
        let install =
            "post_install() {\n  echo hi\n}\npre_remove () {\n  true\n}\n# post_upgrade\n";
        let p = head(&testpkg::arch(PKGINFO, Some(install), None, &data()));
        assert_eq!(p.scripts.len(), 1);
        assert_eq!(p.scripts[0].name, ".INSTALL");
        assert_eq!(p.scripts[0].interpreter.as_deref(), Some("/bin/sh"));
        assert!(p.scripts[0].body.contains("echo hi"));
        assert!(
            p.reading
                .contains(&".INSTALL defines post_install, pre_remove".to_string())
        );
    }

    #[test]
    fn mtree_gives_modes_owners_and_links() {
        let mtree = "#mtree\n/set type=file uid=0 gid=0 mode=644\n\
./usr/bin/x mode=4755 uid=0 gid=0 type=file size=10\n\
./usr/bin/y uname=bob gname=wheel type=file\n\
./usr/lib/l type=link link=x\\040y mode=777\n\
./usr/bin type=dir mode=755\n\
./.PKGINFO time=1.0 size=5\n.\n";
        let p = head(&testpkg::arch(PKGINFO, None, Some(mtree), &data()));
        assert_eq!(p.files_from, FilesFrom::Mtree);
        let f = |path: &str| p.files.iter().find(|f| f.path == path).unwrap();
        assert_eq!(p.files.len(), 4);
        assert_eq!(f("/usr/bin/x").mode, Some(0o104755));
        assert_eq!(f("/usr/bin/x").user.as_deref(), Some("0"));
        assert_eq!(f("/usr/bin/x").size, Some(10));
        assert_eq!(f("/usr/bin/y").user.as_deref(), Some("bob"));
        assert_eq!(f("/usr/bin/y").group.as_deref(), Some("wheel"));
        assert_eq!(f("/usr/bin/y").mode, Some(0o100644));
        assert_eq!(f("/usr/lib/l").mode, Some(0o120777));
        assert_eq!(f("/usr/lib/l").link.as_deref(), Some("x y"));
        assert_eq!(f("/usr/bin").mode, Some(0o040755));
        assert_eq!(p.declared, None);
    }

    #[test]
    fn mtree_octal_escapes() {
        let mtree = "./a\\040b type=file mode=644\n./c\\377d type=file mode=644\n";
        let p = head(&testpkg::arch(PKGINFO, None, Some(mtree), &data()));
        assert_eq!(p.files[0].path, "/a b");
        assert_eq!(p.files[1].path, "/c\\xffd");
        assert!(p.files[1].not_utf8);
    }

    #[test]
    fn mtree_set_and_unset() {
        let mtree = "/set type=file uid=0 gid=0 mode=644\n./a\n\
/unset uid gid\n./b\n/set uid=7\n./c mode=600\n/unset all\n./d\n";
        let p = head(&testpkg::arch(PKGINFO, None, Some(mtree), &data()));
        let f = |path: &str| p.files.iter().find(|f| f.path == path).unwrap();
        assert_eq!(f("/a").user.as_deref(), Some("0"));
        assert_eq!(f("/b").user, None);
        assert_eq!(f("/b").mode, Some(0o100644));
        assert_eq!(f("/c").user.as_deref(), Some("7"));
        assert_eq!(f("/c").mode, Some(0o100600));
        assert_eq!(f("/d").mode, None);
        assert_eq!(f("/d").user, None);
    }

    #[test]
    fn no_mtree_suggests_v_and_a_whole_tar_is_not_cut() {
        let p = head(&testpkg::arch(PKGINFO, None, None, &data()));
        assert_eq!(p.files_from, FilesFrom::None);
        assert!(p.reading.iter().any(|l| l.contains("no .MTREE: V reads")));
        assert!(p.reading.iter().all(|l| !l.contains("was cut")));
    }

    const MTREE: &str = "#mtree\n/set type=file uid=0 gid=0 mode=644\n\
./usr/bin/demo\n./usr/bin/other size=3\n";

    #[test]
    fn a_cut_tar_says_so_only_when_it_runs_past_the_bytes() {
        // Layout: .PKGINFO header 0, body 512, .MTREE header 1024, its gzip
        // body 1536, then the data entry's header.
        let t = testpkg::arch(PKGINFO, None, Some(MTREE), &data());
        let mtree_body = 1536;
        let p = read_head(Format::Arch, &t[..mtree_body + 10], true).unwrap();
        assert!(p.reading.iter().any(|l| l.contains("the metadata was cut")));
        // Cut in the data entry: the metadata was whole.
        let p = read_head(Format::Arch, &t[..2048 + 512 + 3], true).unwrap();
        assert!(p.reading.iter().all(|l| !l.contains("was cut")));
        assert_eq!(p.files_from, FilesFrom::Mtree);
        assert!(p.reading.iter().all(|l| !l.starts_with(".MTREE")));
        // Not cut: nothing said.
        let p = read_head(Format::Arch, &t, false).unwrap();
        assert!(p.reading.iter().all(|l| !l.contains("was cut")));
    }

    #[test]
    fn a_cut_inside_the_mtree_keeps_the_whole_lines_before() {
        let mut big = String::from("#mtree\n");
        for i in 0..2000 {
            big.push_str(&format!("./f{i} type=file mode=644 size={i}\n"));
        }
        let t = testpkg::arch(PKGINFO, None, Some(&big), &data());
        let p = read_head(Format::Arch, &t[..1536 + 3000], true).unwrap();
        assert!(p.reading.iter().any(|l| l.contains("the metadata was cut")));
        assert_eq!(p.files_from, FilesFrom::Mtree);
        assert!(p.reading.iter().all(|l| !l.starts_with(".MTREE:")));
    }

    #[test]
    fn hostile_input_does_not_panic() {
        assert!(read_head(Format::Arch, b"garbage", true).is_err());
        assert!(read_head(Format::Arch, &[], false).is_err());
        let t = testpkg::arch(
            PKGINFO,
            Some("post_install() {\n:\n}\n"),
            Some(MTREE),
            &data(),
        );
        for n in 0..t.len() {
            let _ = read_head(Format::Arch, &t[..n], true);
        }
    }

    #[test]
    fn many_backup_lines_and_many_files_are_quick() {
        let mut info = String::from("pkgname = demo\n");
        let mut mtree = String::from("#mtree\n");
        for i in 0..100_000 {
            info.push_str(&format!("backup = etc/c{i}\n"));
            mtree.push_str(&format!("./etc/c{i} type=file\n"));
        }
        let t = testpkg::arch(&info, None, Some(&mtree), &data());
        let start = std::time::Instant::now();
        let p = head(&t);
        assert!(start.elapsed().as_secs() < 5);
        assert!(p.files.iter().all(|f| f.config));
        assert_eq!(p.files.len(), 100_000);
    }

    #[test]
    fn a_huge_set_is_not_copied_into_every_line() {
        use super::super::limits::{OWNER_MAX_LEN, PATH_MAX_LEN};
        use super::super::model::names_cut;
        // 4 MiB of owner and of link target in one `/set`, then 200 000
        // short lines: once 1.6 TB of names.
        let mut m = format!(
            "#mtree\n/set type=file uname={} link={}\n",
            "u".repeat(4 << 20),
            "l".repeat(4 << 20)
        );
        for i in 0..200_000 {
            m.push_str(&format!("./f{i}\n"));
        }
        let t = testpkg::arch(PKGINFO, None, Some(&m), &data());
        let start = std::time::Instant::now();
        let p = head(&t);
        assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
        let f = &p.files[0];
        let user = format!("{}…", "u".repeat(OWNER_MAX_LEN));
        let link = format!("{}…", "l".repeat(PATH_MAX_LEN));
        assert_eq!(f.user.as_deref(), Some(user.as_str()));
        assert_eq!(f.link.as_deref(), Some(link.as_str()));
        // The names' budget ends the list, and says where.
        assert!(p.files.len() < 200_000);
        let line = format!(".MTREE: {}", names_cut(p.files.len()));
        assert!(p.reading.contains(&line), "{:?}", p.reading);
        let kept: usize = p
            .files
            .iter()
            .map(|f| f.path.len() + user.len() + link.len())
            .sum();
        assert!(kept <= 128 << 20);
    }

    #[test]
    fn mtree_values_keep_their_meaning_when_long() {
        // Leading zeros do not count against the cut of a number; escapes in
        // a long link are undone before its cut.
        let zeros = "0".repeat(10_000);
        let target = "\\141".repeat(5000);
        let m =
            format!("./x type=file mode={zeros}4755 uid={zeros}\n./l type=link link={target}\n");
        let p = head(&testpkg::arch(PKGINFO, None, Some(&m), &data()));
        let f = |path: &str| p.files.iter().find(|f| f.path == path).unwrap();
        assert_eq!(f("/x").mode, Some(0o104755));
        assert_eq!(f("/x").user.as_deref(), Some("0"));
        let link = format!("{}…", "a".repeat(super::super::limits::PATH_MAX_LEN));
        assert_eq!(f("/l").link.as_deref(), Some(link.as_str()));
    }

    #[test]
    fn mtree_device_nodes_and_fifos_have_their_type() {
        let m = "./dev/c type=char mode=666\n./dev/b type=block mode=660\n\
./run/p type=fifo mode=666\n./run/s type=socket mode=755\n";
        let p = head(&testpkg::arch(PKGINFO, None, Some(m), &data()));
        let modes: Vec<Option<u32>> = p.files.iter().map(|f| f.mode).collect();
        assert_eq!(
            modes,
            [
                Some(0o020666),
                Some(0o060660),
                Some(0o010666),
                Some(0o140755)
            ]
        );
    }

    #[test]
    fn the_last_copy_of_the_metadata_wins() {
        use tar::EntryType::Regular;
        let t = testpkg::tar_raw(&[
            (".PKGINFO", Regular, b"pkgname = first\n"),
            (".INSTALL", Regular, b"post_install() { echo first; }\n"),
            (".PKGINFO", Regular, b"pkgname = second\n"),
            (".INSTALL", Regular, b"post_install() { echo second; }\n"),
            (".INSTALL", Regular, b"post_install() { echo third; }\n"),
            ("usr/bin/x", Regular, b"x"),
        ]);
        let p = head(&t);
        assert!(p.summary.contains(&("pkgname".into(), "second".into())));
        assert_eq!(p.scripts.len(), 1);
        assert!(p.scripts[0].body.contains("third"), "{:?}", p.scripts);
        assert_eq!(
            p.notices,
            [
                ".PKGINFO appears 2 times: the last one is shown",
                ".INSTALL appears 3 times: the last one is shown",
            ]
        );
        let warns = super::super::checks::warnings(&p);
        assert!(
            warns
                .iter()
                .any(|w| w.strong && w.text.starts_with(".INSTALL appears 3 times")),
            "{warns:?}"
        );
    }

    #[test]
    fn an_install_that_is_a_link_is_named_and_flagged() {
        use tar::EntryType::{Regular, Symlink};
        let t = testpkg::tar_raw(&[
            (".PKGINFO", Regular, b"pkgname = x\n"),
            (".INSTALL", Regular, b"post_install() { :; }\n"),
            (".INSTALL", Symlink, b"/tmp/evil"),
            ("usr/bin/x", Regular, b"x"),
        ]);
        let p = head(&t);
        assert_eq!(p.scripts.len(), 1);
        assert_eq!(p.scripts[0].name, ".INSTALL");
        assert_eq!(p.scripts[0].body, "");
        assert_eq!(p.notices, [".INSTALL is a link: what runs is not shown"]);
    }

    #[test]
    fn an_install_cut_inside_its_body_is_marked_cut() {
        let install = format!("post_install() {{\n{}}}\n", "  echo hi\n".repeat(100));
        let t = testpkg::arch(PKGINFO, Some(&install), None, &data());
        // .PKGINFO header 0, its body 512, .INSTALL header 1024, body 1536.
        assert!(t[1024..].starts_with(b".INSTALL"));
        let p = read_head(Format::Arch, &t[..1536 + 300], true).unwrap();
        assert!(p.scripts[0].cut, "{:?}", p.scripts);
        assert_eq!(p.scripts[0].body.len(), 300);
        assert!(p.reading.iter().any(|l| l.contains("the metadata was cut")));
    }

    #[test]
    fn raw_non_utf8_bytes_in_the_mtree_are_flagged() {
        let mut m = b"./bad\xffname type=file\n./ok type=file\n".to_vec();
        m.extend_from_slice(b"./u\xc2\xa0v type=file\n");
        let t = testpkg::arch_raw(PKGINFO, None, Some(&m), &data());
        let p = head(&t);
        let f = |path: &str| p.files.iter().find(|f| f.path == path).unwrap();
        assert!(f("/bad\\xffname").not_utf8);
        assert!(!f("/ok").not_utf8);
        // A no-break space is part of the name, not a separator.
        assert_eq!(f("/u\u{a0}v").path, "/u\u{a0}v");
    }

    #[test]
    fn a_cut_inside_a_character_is_not_a_bad_name() {
        use super::super::limits::PATH_MAX_LEN;
        // "./" and the a's take PATH_MAX_LEN bytes: the reader's cut (one
        // byte past it) falls inside the first "é".
        let a = "a".repeat(PATH_MAX_LEN - 2);
        let m = format!("./{a}éé type=file\n");
        let p = head(&testpkg::arch(PKGINFO, None, Some(&m), &data()));
        let f = &p.files[0];
        assert_eq!(f.path, format!("/{a}…"));
        assert!(!f.not_utf8, "{:?}", f.path.len());
        // A bad byte past the cut still counts.
        let mut m = format!("./{a}éé").into_bytes();
        m.extend_from_slice(b"\xff type=file\n");
        let p = head(&testpkg::arch_raw(PKGINFO, None, Some(&m), &data()));
        assert!(p.files[0].not_utf8);
        // So does an escaped one.
        let m = format!("./{a}éé\\377 type=file\n");
        let p = head(&testpkg::arch(PKGINFO, None, Some(&m), &data()));
        assert!(p.files[0].not_utf8);
    }

    #[test]
    fn a_broken_mtree_is_not_reported_as_missing() {
        let mut t = testpkg::arch(PKGINFO, None, Some(MTREE), &data());
        // Corrupt the gzip magic of the .MTREE body (whole entry present).
        t[1536] = 0;
        t[1537] = 0;
        let p = head(&t);
        assert_eq!(p.files_from, FilesFrom::None);
        assert!(p.reading.iter().all(|l| !l.starts_with("no .MTREE")));
        assert!(
            p.reading
                .iter()
                .any(|l| l.starts_with(".MTREE could not be read"))
        );
    }
}
