//! Debian packages: the control part (`control.tar*`) is read in memory, and
//! the data part is not touched here.

use std::collections::HashSet;
use std::io::Read;

use super::ar;
use super::decode;
use super::limits::{CONTROL_MAX, MAX_EVENTS, MAX_FILES, SCRIPT_MAX};
use super::model::{FileEntry, FilesFrom, Format, Package, Script, escape_bytes, package_path};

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
    let mut pkg = Package {
        format: Format::Deb,
        summary: Vec::new(),
        relations: Vec::new(),
        scripts: Vec::new(),
        triggers: Vec::new(),
        files: Vec::new(),
        files_from: FilesFrom::None,
        tail_complete: false,
        declared: None,
        signature: None,
        changelog: Vec::new(),
        reading: Vec::new(),
    };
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

fn read_control_tar(bytes: &[u8], cut: bool, pkg: &mut Package) {
    let mut found: Vec<(String, Vec<u8>)> = Vec::new();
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
                if !e.header().entry_type().is_file() {
                    continue;
                }
                let raw = e.path_bytes().into_owned();
                let name = package_path(&raw).trim_start_matches('/').to_string();
                let mut body = Vec::new();
                let cap = (SCRIPT_MAX as u64).max(CONTROL_MAX);
                if e.by_ref().take(cap).read_to_end(&mut body).is_err() && !cut {
                    pkg.reading.push(format!("control.tar: {name} cut"));
                }
                found.push((name, body));
            }
        }
        Err(err) => {
            if !cut {
                pkg.reading.push(format!("control.tar: {err}"));
            }
        }
    }
    let get = |n: &str| {
        found
            .iter()
            .find(|(f, _)| f == n)
            .map(|(_, b)| b.as_slice())
    };

    if let Some(c) = get("control") {
        read_control(c, pkg);
    }
    for n in SCRIPTS {
        if let Some(b) = get(n) {
            pkg.scripts.push(script(n, b));
        }
    }
    if let Some(t) = get("triggers") {
        for line in t.split(|&c| c == b'\n') {
            let line = line.trim_ascii();
            if !line.is_empty() {
                pkg.triggers.push(escape_bytes(line));
            }
        }
    }
    if let Some(m) = get("md5sums") {
        pkg.files_from = FilesFrom::Md5sums;
        read_md5sums(m, pkg);
    }
    if let Some(c) = get("conffiles") {
        mark_conffiles(c, pkg);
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

fn script(name: &str, bytes: &[u8]) -> Script {
    let mut cut = bytes.len() > SCRIPT_MAX;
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

fn read_md5sums(bytes: &[u8], pkg: &mut Package) {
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
        pkg.files.push(FileEntry {
            path: package_path(raw),
            not_utf8: std::str::from_utf8(raw).is_err(),
            ..FileEntry::default()
        });
    }
}

/// `md5sums` leaves the conffiles out, so the ones it lacks are added (also
/// when there is no `md5sums` at all).
fn mark_conffiles(bytes: &[u8], pkg: &mut Package) {
    let mut names: Vec<(String, bool)> = Vec::new();
    for line in bytes.split(|&c| c == b'\n') {
        let line = line.trim_ascii();
        // "remove-on-upgrade /etc/x" is a conffile flag, not a path.
        let line = line.strip_prefix(b"remove-on-upgrade ").unwrap_or(line);
        if line.is_empty() {
            continue;
        }
        names.push((package_path(line), std::str::from_utf8(line).is_err()));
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
            pkg.files.push(FileEntry {
                path,
                config: true,
                not_utf8,
                ..FileEntry::default()
            });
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
