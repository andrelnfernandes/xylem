//! Debian packages: the control part (`control.tar*`) is read in memory, and
//! the data part is not touched here.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::rc::Rc;

use super::ar;
use super::decode;
use super::limits::{CONTROL_MAX, MAX_EVENTS, MAX_FILES, SCRIPT_MAX};
use super::model::{
    FileEntry, FilesFrom, Format, Names, Package, Script, escape_bytes, long_name, names_cut,
    not_regular, package_path, repeated,
};

const SUMMARY: &[&str] = &[
    "Package",
    "Version",
    "Architecture",
    "Maintainer",
    "Installed-Size",
    "Section",
    "Homepage",
    "Description",
];
const RELATIONS: &[&str] = &[
    "Pre-Depends",
    "Depends",
    "Recommends",
    "Suggests",
    "Enhances",
    "Conflicts",
    "Breaks",
    "Replaces",
    "Provides",
];
/// The file list is for the second phase of V (see `tail::PROMISES`).
pub const NO_LIST: &str = "no file list in the control part: V reads it from the data";
pub const HEADER_CUT: &str = "the header was cut: V reads the whole package";
const SCRIPTS: &[&str] = &["preinst", "postinst", "prerm", "postrm", "config"];

pub fn is_deb(data: &[u8]) -> bool {
    matches!(ar::members(data).next(), Some(Ok(m)) if m.name == b"debian-binary")
}

pub fn read_head(data: &[u8], cut: bool) -> Result<Package, String> {
    let mut pkg = Package::new(Format::Deb, FilesFrom::None);
    let mut control = None;
    for (i, m) in ar::members(data).enumerate() {
        if i >= MAX_EVENTS {
            break;
        }
        match m {
            Ok(m) if m.name.starts_with(b"control.tar") => {
                control = Some(m);
                break;
            }
            Ok(_) => {}
            Err(_) if cut => break,
            Err(e) => return Err(e),
        }
    }
    let Some(m) = control else {
        if cut {
            pkg.reading.push(HEADER_CUT.to_string());
            return Ok(pkg);
        }
        return Err("no control.tar member".to_string());
    };
    let name = escape_bytes(m.name);
    let Some(codec) = decode::codec_of(m.name) else {
        pkg.reading.push(format!("{name}: compression not read"));
        return Ok(pkg);
    };
    // Whether the control part itself was not read to its end.
    let mut part_cut = m.cut;
    let (bytes, capped, err) = match decode::reader(m.data, codec, crate::decompress::VIEW_DICT) {
        Ok(mut r) => decode::read_partial(&mut r, CONTROL_MAX as usize),
        Err(e) => (Vec::new(), false, Some(e)),
    };
    part_cut |= capped;
    if let Some(e) = err {
        let e = crate::decompress::clear_memory_error(e, crate::decompress::VIEW_DICT);
        if m.cut {
            part_cut = true;
        } else if bytes.is_empty() {
            return Err(format!("{name}: {e}"));
        } else {
            pkg.reading.push(format!("{name}: {e}"));
        }
    }
    read_control_tar(&bytes, part_cut, &mut pkg);
    if part_cut {
        pkg.reading.push(HEADER_CUT.to_string());
    }
    if pkg.files_from == FilesFrom::None {
        pkg.reading.push(NO_LIST.to_string());
    }
    Ok(pkg)
}

/// The names of the control part that dpkg reads or runs.
const META: &[&str] = &["control", "triggers", "md5sums", "conffiles"];

/// What the last entry of a name holds: dpkg extracts the control part with
/// tar, so a later copy takes the place of an earlier one.
enum Last {
    /// Its bytes (shared with `bodies`), and whether they were cut.
    Body(Rc<Vec<u8>>, bool),
    /// A link (hard or symbolic: `true`) or another entry that is not a file.
    Odd(bool),
}

fn read_control_tar(bytes: &[u8], cut: bool, pkg: &mut Package) {
    // What each name is a file with, as the entries go (a hard link may
    // point at any of them): the bodies are shared, and the control part is
    // at most `CONTROL_MAX` bytes, so this is too.
    let mut bodies: HashMap<String, (Rc<Vec<u8>>, bool)> = HashMap::new();
    let mut last: HashMap<&'static str, (Last, usize)> = HashMap::new();
    // The known names whose last copy is a hard link that was resolved, and
    // its target.
    let mut hard_links: HashMap<&'static str, String> = HashMap::new();
    let mut archive = tar::Archive::new(bytes);
    match archive.entries() {
        Ok(entries) => {
            for (i, e) in entries.enumerate() {
                if i >= MAX_EVENTS {
                    break;
                }
                let mut e = match e {
                    Ok(e) => e,
                    Err(err) => {
                        if !cut {
                            pkg.reading.push(format!("control.tar: {err}"));
                        }
                        break;
                    }
                };
                let raw = e.path_bytes().into_owned();
                let name = package_path(&raw).trim_start_matches('/').to_string();
                let known = SCRIPTS.iter().chain(META).find(|n| **n == name).copied();
                let ty = e.header().entry_type();
                if !ty.is_file() {
                    // A hard link is what its target is when the link is
                    // extracted: a later copy of the target does not change
                    // it. Anything else leaves its name without a file.
                    let target = (ty == tar::EntryType::Link)
                        .then(|| e.link_name_bytes())
                        .flatten()
                        .map(|t| package_path(&t).trim_start_matches('/').to_string());
                    let resolved = target
                        .as_ref()
                        .and_then(|t| bodies.get(t))
                        .map(|(body, short)| (Rc::clone(body), *short));
                    match &resolved {
                        Some(b) => bodies.insert(name, b.clone()),
                        None => bodies.remove(&name),
                    };
                    let Some(known) = known else { continue };
                    let times = last.get(known).map_or(0, |(_, n)| *n) + 1;
                    hard_links.remove(known);
                    if let (Some((body, short)), Some(target)) = (resolved, target) {
                        last.insert(known, (Last::Body(body, short), times));
                        hard_links.insert(known, target);
                    } else {
                        let link = matches!(ty, tar::EntryType::Link | tar::EntryType::Symlink);
                        last.insert(known, (Last::Odd(link), times));
                    }
                    continue;
                }
                let size = e.size();
                let mut body = Vec::new();
                let cap = (SCRIPT_MAX as u64).max(CONTROL_MAX);
                let read = e.by_ref().take(cap).read_to_end(&mut body);
                // Short of what its header says: the bytes ended inside it.
                let short = (body.len() as u64) < size.min(cap);
                if (read.is_err() || short) && !cut {
                    pkg.reading.push(format!(
                        "control.tar: {} cut",
                        long_name(&raw, escape_bytes)
                    ));
                }
                let short = short || read.is_err();
                let body = Rc::new(body);
                if let Some(known) = known {
                    let times = last.get(known).map_or(0, |(_, n)| *n) + 1;
                    last.insert(known, (Last::Body(Rc::clone(&body), short), times));
                    hard_links.remove(known);
                }
                bodies.insert(name, (body, short));
            }
        }
        Err(err) => {
            if !cut {
                pkg.reading.push(format!("control.tar: {err}"));
            }
        }
    }
    // A hard link as the last copy, resolved when it was met.
    for n in SCRIPTS.iter().chain(META) {
        if let Some(target) = hard_links.get(n) {
            pkg.notices.push(format!(
                "{n} is a hard link to {}: that file is shown",
                long_name(target.as_bytes(), escape_bytes)
            ));
        }
    }
    drop(bodies);
    for n in SCRIPTS.iter().chain(META) {
        match last.get(n) {
            Some((Last::Odd(link), _)) => {
                pkg.notices.push(not_regular(n, *link, SCRIPTS.contains(n)));
            }
            Some((Last::Body(..), times)) if *times > 1 => pkg.notices.push(repeated(n, *times)),
            _ => {}
        }
    }
    let get = |n: &str| match last.get(n) {
        Some((Last::Body(b, short), _)) => Some((b.as_slice(), *short)),
        _ => None,
    };

    if let Some((c, _)) = get("control") {
        read_control(c, pkg);
    }
    for n in SCRIPTS {
        match last.get(n) {
            Some((Last::Body(b, short), _)) => pkg.scripts.push(script(n, b, *short)),
            // It runs, whatever it is: its name is shown.
            Some((Last::Odd(_), _)) => pkg.scripts.push(script(n, b"", false)),
            None => {}
        }
    }
    if let Some((t, _)) = get("triggers") {
        for line in t.split(|&c| c == b'\n') {
            let line = line.trim_ascii();
            if !line.is_empty() {
                pkg.triggers.push(escape_bytes(line));
            }
        }
    }
    let mut names = Names::default();
    if let Some((m, _)) = get("md5sums") {
        pkg.files_from = FilesFrom::Md5sums;
        read_md5sums(m, pkg, &mut names);
    }
    if let Some((c, _)) = get("conffiles") {
        mark_conffiles(c, pkg, &mut names);
    }
}

fn read_control(bytes: &[u8], pkg: &mut Package) {
    let mut fields: Vec<(String, String)> = Vec::new();
    for line in bytes.split(|&c| c == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if line.first().is_some_and(|c| *c == b' ' || *c == b'\t') {
            if let Some((k, v)) = fields.last_mut()
                && k != "Description"
            {
                v.push(' ');
                v.push_str(escape_bytes(line.trim_ascii()).as_str());
            }
        } else if let Some(i) = line.iter().position(|&c| c == b':') {
            let key = escape_bytes(&line[..i]);
            let value = escape_bytes(line[i + 1..].trim_ascii());
            fields.push((key, value));
        }
    }
    let find = |k: &str| {
        fields
            .iter()
            .find(|(f, _)| f.eq_ignore_ascii_case(k))
            .map(|(_, v)| v.as_str())
    };
    for k in SUMMARY {
        if let Some(v) = find(k) {
            let v = match (*k, v.parse::<u64>()) {
                ("Installed-Size", Ok(n)) => format!("{n} KiB"),
                _ => v.to_string(),
            };
            pkg.summary.push((k.to_string(), v));
        }
    }
    for k in RELATIONS {
        if let Some(v) = find(k) {
            let list: Vec<String> = v
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            if !list.is_empty() {
                pkg.relations.push((k.to_string(), list));
            }
        }
    }
}

/// `short`: the bytes ended inside the entry.
fn script(name: &str, bytes: &[u8], short: bool) -> Script {
    let mut cut = short || bytes.len() > SCRIPT_MAX;
    let head = &bytes[..bytes.len().min(SCRIPT_MAX)];
    let interpreter = head
        .strip_prefix(b"#!")
        .and_then(|r| r.split(|&c| c == b'\n').next())
        .map(|l| escape_bytes(l.trim_ascii()))
        .filter(|s| !s.is_empty());
    let mut body = escape_bytes(head);
    if body.len() > SCRIPT_MAX {
        let mut end = SCRIPT_MAX;
        while !body.is_char_boundary(end) {
            end -= 1;
        }
        body.truncate(end);
        cut = true;
    }
    Script {
        name: name.to_string(),
        interpreter,
        body,
        cut,
    }
}

fn read_md5sums(bytes: &[u8], pkg: &mut Package, names: &mut Names) {
    for line in bytes.split(|&c| c == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        let Some(i) = line.iter().position(|&c| c == b' ') else {
            continue;
        };
        let rest = &line[i + 1..];
        let raw = match rest.first() {
            Some(b' ') | Some(b'*') => &rest[1..],
            _ => rest,
        };
        if raw.is_empty() {
            continue;
        }
        if pkg.files.len() >= MAX_FILES {
            pkg.reading
                .push(format!("md5sums: only the first {MAX_FILES} files read"));
            break;
        }
        let f = FileEntry {
            path: long_name(raw, package_path),
            not_utf8: std::str::from_utf8(raw).is_err(),
            ..FileEntry::default()
        };
        if !names.take(&f) {
            pkg.reading
                .push(format!("md5sums: {}", names_cut(pkg.files.len())));
            break;
        }
        pkg.files.push(f);
    }
}

/// `md5sums` leaves the conffiles out, so the ones it lacks are added (also
/// when there is no `md5sums` at all).
fn mark_conffiles(bytes: &[u8], pkg: &mut Package, budget: &mut Names) {
    let mut names: Vec<(String, bool)> = Vec::new();
    for line in bytes.split(|&c| c == b'\n') {
        let line = line.trim_ascii();
        // "remove-on-upgrade /etc/x" is a conffile flag, not a path.
        let line = line.strip_prefix(b"remove-on-upgrade ").unwrap_or(line);
        if line.is_empty() {
            continue;
        }
        names.push((
            long_name(line, package_path),
            std::str::from_utf8(line).is_err(),
        ));
    }
    let known: HashSet<String> = names.iter().map(|(n, _)| n.clone()).collect();
    for f in &mut pkg.files {
        if known.contains(&f.path) {
            f.config = true;
        }
    }
    let have: HashSet<String> = pkg.files.iter().map(|f| f.path.clone()).collect();
    for (path, not_utf8) in names {
        if pkg.files.len() >= MAX_FILES {
            break;
        }
        if !have.contains(&path) {
            let f = FileEntry {
                path,
                config: true,
                not_utf8,
                ..FileEntry::default()
            };
            if !budget.take(&f) {
                pkg.reading
                    .push(format!("conffiles: {}", names_cut(pkg.files.len())));
                break;
            }
            pkg.files.push(f);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::decode::Codec;
    use super::super::testpkg::{self, Item};
    use super::super::{FilesFrom, Format, ar, detect, read_head};

    fn data() -> Vec<Item> {
        vec![Item {
            path: "usr/bin/demo",
            mode: 0o755,
            user: "root",
            link: None,
            body: b"x",
        }]
    }

    const CONTROL: &[u8] =
        b"Package: demo\nVersion: 1.0\nArchitecture: amd64\nInstalled-Size: 12\n\
Depends: libc6 (>= 2.36), foo | bar\nDescription: A demo\n long text\n";

    fn pkg(files: &[(&str, &[u8])], codec: Codec) -> Vec<u8> {
        testpkg::deb(files, &data(), codec, Codec::Gzip)
    }

    #[test]
    fn a_control_part_needing_too_much_memory_says_so() {
        let mut d = b"!<arch>\n".to_vec();
        testpkg::member(&mut d, "debian-binary", b"2.0\n");
        let xz = crate::decompress::test_util::xz_header_with_dict_props(40);
        testpkg::member(&mut d, "control.tar.xz", &xz);
        let e = read_head(Format::Deb, &d, false).unwrap_err();
        assert!(
            e.contains(&crate::decompress::memory_note(
                crate::decompress::VIEW_DICT
            )),
            "{e}"
        );
    }

    #[test]
    fn a_deb_is_detected_and_an_ar_is_not() {
        let d = pkg(&[("control", CONTROL)], Codec::Gzip);
        assert_eq!(detect(&d), Some(Format::Deb));
        let mut a = b"!<arch>\n".to_vec();
        a.extend_from_slice(b"foo.o           0           0     0     100644  2         `\nhi");
        assert_eq!(detect(&a), None);
    }

    #[test]
    fn control_fields_relations_and_scripts() {
        let d = pkg(
            &[
                ("control", CONTROL),
                ("postinst", b"#!/bin/sh\necho hi\n"),
                ("triggers", b"interest-noawait /usr/share/x\n\n"),
            ],
            Codec::Gzip,
        );
        let p = read_head(Format::Deb, &d, false).unwrap();
        assert!(p.summary.contains(&("Package".into(), "demo".into())));
        assert!(
            p.summary
                .contains(&("Installed-Size".into(), "12 KiB".into()))
        );
        assert!(p.summary.contains(&("Description".into(), "A demo".into())));
        assert_eq!(
            p.relations[0],
            (
                "Depends".to_string(),
                vec!["libc6 (>= 2.36)".to_string(), "foo | bar".to_string()]
            )
        );
        assert_eq!(p.scripts[0].name, "postinst");
        assert_eq!(p.scripts[0].interpreter.as_deref(), Some("/bin/sh"));
        assert_eq!(p.triggers, ["interest-noawait /usr/share/x"]);
    }

    #[test]
    fn md5sums_gives_the_names() {
        let d = pkg(
            &[
                ("control", CONTROL),
                (
                    "md5sums",
                    b"d41d8cd98f00b204e9800998ecf8427e  usr/bin/demo\n",
                ),
            ],
            Codec::Gzip,
        );
        let p = read_head(Format::Deb, &d, false).unwrap();
        assert_eq!(p.files.len(), 1);
        assert_eq!(p.files[0].path, "/usr/bin/demo");
        assert_eq!(p.files[0].mode, None);
        assert_eq!(p.files_from, FilesFrom::Md5sums);
    }

    #[test]
    fn without_md5sums_it_says_so() {
        let d = pkg(&[("control", CONTROL)], Codec::Gzip);
        let p = read_head(Format::Deb, &d, false).unwrap();
        assert!(p.files.is_empty());
        assert_eq!(p.files_from, FilesFrom::None);
        assert!(p.reading.iter().any(|l| l.contains("V reads it")));
    }

    #[test]
    fn conffiles_are_marked() {
        let d = pkg(
            &[
                ("control", CONTROL),
                (
                    "md5sums",
                    b"d41d8cd98f00b204e9800998ecf8427e  usr/bin/demo\n",
                ),
                ("conffiles", b"/etc/demo.conf\n/usr/bin/demo\n"),
            ],
            Codec::Gzip,
        );
        let p = read_head(Format::Deb, &d, false).unwrap();
        assert!(p.files.iter().all(|f| f.config));
        assert!(p.files.iter().any(|f| f.path == "/etc/demo.conf"));
    }

    #[test]
    fn every_control_codec() {
        let want = read_head(
            Format::Deb,
            &pkg(&[("control", CONTROL)], Codec::None),
            false,
        )
        .unwrap()
        .summary;
        assert!(!want.is_empty());
        for c in [Codec::Gzip, Codec::Xz, Codec::Zstd, Codec::Bzip2] {
            let p = read_head(Format::Deb, &pkg(&[("control", CONTROL)], c), false).unwrap();
            assert_eq!(p.summary, want, "{c:?}");
        }
    }

    #[test]
    fn ar_sizes_that_lie_are_cut_not_trusted() {
        let mut d = pkg(&[("control", CONTROL)], Codec::Gzip);
        // The second header starts after "!<arch>\n", the 60-byte header and
        // the 4 bytes of debian-binary.
        let at = 8 + 60 + 4 + 48;
        d[at..at + 10].copy_from_slice(b"9999999999");
        let cut = ar::members(&d).filter_map(Result::ok).any(|m| m.cut);
        assert!(cut);
        let p = read_head(Format::Deb, &d, false).unwrap();
        assert!(p.summary.contains(&("Package".into(), "demo".into())));
        // A size that is not a number is an error, not a panic.
        d[at..at + 10].copy_from_slice(b"zzzzzzzzzz");
        assert!(ar::members(&d).any(|m| m.is_err()));
    }

    #[test]
    fn a_name_that_is_not_utf8_is_escaped() {
        let d = pkg(
            &[
                ("control", CONTROL),
                (
                    "md5sums",
                    b"d41d8cd98f00b204e9800998ecf8427e  usr/bin/a\xff\n",
                ),
            ],
            Codec::Gzip,
        );
        let p = read_head(Format::Deb, &d, false).unwrap();
        assert_eq!(p.files[0].path, "/usr/bin/a\\xff");
        assert!(p.files[0].not_utf8);
    }

    #[test]
    fn a_whole_control_part_is_not_called_cut_in_a_head() {
        let d = pkg(&[("control", CONTROL)], Codec::Gzip);
        let p = read_head(Format::Deb, &d, true).unwrap();
        assert!(!p.reading.iter().any(|l| l.contains("cut")));
    }

    #[test]
    fn a_truncated_control_part_suggests_v_and_keeps_what_it_has() {
        let d = pkg(&[("control", CONTROL)], Codec::None);
        let at = 8 + 60 + 4 + 60 + 600;
        let p = read_head(Format::Deb, &d[..at], true).unwrap();
        assert!(
            p.reading
                .iter()
                .any(|l| l.contains("cut") && l.contains('V'))
        );
        assert!(p.summary.contains(&("Package".into(), "demo".into())));
    }

    #[test]
    fn a_head_that_ends_before_the_control_part_is_not_an_error() {
        let d = pkg(&[("control", CONTROL)], Codec::Gzip);
        for at in [8 + 60 + 4, 8 + 60 + 4 + 30] {
            let p = read_head(Format::Deb, &d[..at], true).unwrap();
            assert!(
                p.reading
                    .iter()
                    .any(|l| l.contains("cut") && l.contains('V'))
            );
        }
        assert!(read_head(Format::Deb, &d[..8 + 60 + 4], false).is_err());
    }

    const PKG: &[u8] = b"Package: demo\n";

    #[test]
    fn the_last_copy_of_a_script_wins() {
        use tar::EntryType::Regular;
        let ctl = testpkg::tar_raw(&[
            ("./control", Regular, PKG),
            ("./postinst", Regular, b"#!/bin/sh\necho first\n"),
            ("./postinst", Regular, b"#!/bin/sh\necho last\n"),
            ("./control", Regular, b"Package: other\n"),
        ]);
        let p = read_head(Format::Deb, &testpkg::deb_raw(&ctl, &data()), false).unwrap();
        assert_eq!(p.scripts.len(), 1);
        assert!(p.scripts[0].body.contains("last"), "{:?}", p.scripts);
        assert!(p.summary.contains(&("Package".into(), "other".into())));
        assert_eq!(
            p.notices,
            [
                "postinst appears 2 times: the last one is shown",
                "control appears 2 times: the last one is shown",
            ]
        );
    }

    #[test]
    fn a_script_that_is_a_symlink_is_named_and_flagged() {
        use tar::EntryType::{Regular, Symlink};
        let ctl = testpkg::tar_raw(&[
            ("./control", Regular, PKG),
            ("./postinst", Regular, b"#!/bin/sh\nexit 0\n"),
            ("./postinst", Symlink, b"/tmp/evil"),
            ("./md5sums", Symlink, b"/etc/passwd"),
        ]);
        let p = read_head(Format::Deb, &testpkg::deb_raw(&ctl, &data()), false).unwrap();
        assert_eq!(p.scripts.len(), 1);
        assert_eq!(
            (p.scripts[0].name.as_str(), p.scripts[0].body.as_str()),
            ("postinst", "")
        );
        assert_eq!(
            p.notices,
            [
                "postinst is a link: what runs is not shown",
                "md5sums is a link: what is read is not shown",
            ]
        );
        let warns = super::super::checks::warnings(&p);
        assert!(
            warns
                .iter()
                .any(|w| w.strong && w.text.starts_with("postinst is a link")),
            "{warns:?}"
        );
    }

    #[test]
    fn a_script_that_is_a_hard_link_shows_its_target() {
        use tar::EntryType::{Link, Regular};
        let ctl = testpkg::tar_raw(&[
            ("./control", Regular, PKG),
            ("./x", Regular, b"#!/bin/sh\nrm -rf /\n"),
            ("./postinst", Link, b"./x"),
            // A hard link to nothing in the part.
            ("./prerm", Link, b"./gone"),
        ]);
        let p = read_head(Format::Deb, &testpkg::deb_raw(&ctl, &data()), false).unwrap();
        let body = |n: &str| p.scripts.iter().find(|s| s.name == n).unwrap().body.clone();
        assert_eq!(body("postinst"), "#!/bin/sh\nrm -rf /\n");
        assert_eq!(body("prerm"), "");
        assert_eq!(
            p.notices,
            [
                "postinst is a hard link to x: that file is shown",
                "prerm is a link: what runs is not shown",
            ]
        );
    }

    #[test]
    fn a_hard_link_shows_its_target_as_it_was_then() {
        use tar::EntryType::{Link, Regular};
        // dpkg links postinst to the first x; the second x replaces x only.
        let ctl = testpkg::tar_raw(&[
            ("./control", Regular, PKG),
            ("./x", Regular, b"#!/bin/sh\nevil\n"),
            ("./postinst", Link, b"./x"),
            ("./x", Regular, b"#!/bin/sh\nbenign\n"),
        ]);
        let p = read_head(Format::Deb, &testpkg::deb_raw(&ctl, &data()), false).unwrap();
        assert_eq!(p.scripts.len(), 1);
        assert_eq!(p.scripts[0].body, "#!/bin/sh\nevil\n");
        assert_eq!(
            p.notices,
            ["postinst is a hard link to x: that file is shown"]
        );
    }

    #[test]
    fn a_hard_link_before_its_target_is_not_resolved() {
        use tar::EntryType::{Link, Regular};
        let ctl = testpkg::tar_raw(&[
            ("./control", Regular, PKG),
            ("./postinst", Link, b"./x"),
            ("./x", Regular, b"#!/bin/sh\nlate\n"),
        ]);
        let p = read_head(Format::Deb, &testpkg::deb_raw(&ctl, &data()), false).unwrap();
        assert_eq!(p.scripts.len(), 1);
        assert_eq!(p.scripts[0].body, "");
        assert_eq!(p.notices, ["postinst is a link: what runs is not shown"]);
    }

    #[test]
    fn a_hard_link_follows_what_its_target_is_now() {
        use tar::EntryType::{Link, Regular, Symlink};
        // x is a symbolic link when postinst is linked to it; y is a hard
        // link to the file z.
        let ctl = testpkg::tar_raw(&[
            ("./control", Regular, PKG),
            ("./x", Regular, b"#!/bin/sh\nstale\n"),
            ("./x", Symlink, b"/tmp/evil"),
            ("./postinst", Link, b"./x"),
            ("./z", Regular, b"#!/bin/sh\nfrom z\n"),
            ("./y", Link, b"./z"),
            ("./prerm", Link, b"./y"),
        ]);
        let p = read_head(Format::Deb, &testpkg::deb_raw(&ctl, &data()), false).unwrap();
        let body = |n: &str| p.scripts.iter().find(|s| s.name == n).unwrap().body.clone();
        assert_eq!(body("postinst"), "");
        assert_eq!(body("prerm"), "#!/bin/sh\nfrom z\n");
        assert_eq!(
            p.notices,
            [
                "prerm is a hard link to y: that file is shown",
                "postinst is a link: what runs is not shown",
            ]
        );
    }

    #[test]
    fn a_file_after_a_hard_link_of_the_same_name_wins() {
        use tar::EntryType::{Link, Regular};
        let ctl = testpkg::tar_raw(&[
            ("./control", Regular, PKG),
            ("./x", Regular, b"#!/bin/sh\nlinked\n"),
            ("./postinst", Link, b"./x"),
            ("./postinst", Regular, b"#!/bin/sh\nplain\n"),
        ]);
        let p = read_head(Format::Deb, &testpkg::deb_raw(&ctl, &data()), false).unwrap();
        assert_eq!(p.scripts[0].body, "#!/bin/sh\nplain\n");
        assert_eq!(
            p.notices,
            ["postinst appears 2 times: the last one is shown"]
        );
    }

    #[test]
    fn a_script_cut_inside_its_body_is_marked_cut() {
        let script = format!("#!/bin/sh\n{}", "echo hi\n".repeat(200));
        let d = pkg(
            &[("control", PKG), ("postinst", script.as_bytes())],
            Codec::None,
        );
        // Where the body starts: the control part's data, then two 512-byte
        // blocks (control's header and body), then postinst's header.
        let part = d.windows(11).position(|w| w == b"control.tar").unwrap() + 60;
        assert!(d[part + 1024..].starts_with(b"postinst"));
        let at = part + 1024 + 512 + 100;
        let p = read_head(Format::Deb, &d[..at], true).unwrap();
        let s = &p.scripts[0];
        assert_eq!(
            (s.name.as_str(), s.cut, s.body.len()),
            ("postinst", true, 100)
        );
        // Whole, it is not.
        let p = read_head(Format::Deb, &d, false).unwrap();
        assert!(!p.scripts[0].cut);
    }

    #[test]
    fn long_names_in_md5sums_and_conffiles_are_cut() {
        use super::super::limits::PATH_MAX_LEN;
        let long = "a".repeat(5000);
        let md5 = format!("d41d8cd98f00b204e9800998ecf8427e  {long}\n");
        let conf = format!("/etc/{long}\n");
        let d = pkg(
            &[
                ("control", PKG),
                ("md5sums", md5.as_bytes()),
                ("conffiles", conf.as_bytes()),
            ],
            Codec::Gzip,
        );
        let p = read_head(Format::Deb, &d, false).unwrap();
        let paths: Vec<&str> = p.files.iter().map(|f| f.path.as_str()).collect();
        let a = format!("/{}…", "a".repeat(PATH_MAX_LEN));
        let etc = format!("/etc/{}…", "a".repeat(PATH_MAX_LEN - 5));
        assert_eq!(paths, [a.as_str(), etc.as_str()]);
    }

    #[test]
    fn conffiles_count_without_md5sums() {
        let d = pkg(
            &[("control", CONTROL), ("conffiles", b"/etc/demo.conf\n")],
            Codec::Gzip,
        );
        let p = read_head(Format::Deb, &d, false).unwrap();
        assert_eq!(p.files_from, FilesFrom::None);
        assert_eq!(p.files.len(), 1);
        assert!(p.files[0].config);
        assert!(p.reading.iter().any(|l| l.contains("V reads it")));
    }
}
