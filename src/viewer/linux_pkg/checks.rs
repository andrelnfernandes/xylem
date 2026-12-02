//! What deserves a warning in a package, decided from the model alone.

use std::collections::HashMap;
use std::ffi::OsStr;

use super::model::{FileEntry, FilesFrom, Package};

/// Most warnings kept; the last one of a longer list says how many were cut.
const MAX_WARNINGS: usize = 1_000;
/// Characters of the Scan line.
const SCAN_LINE_MAX: usize = 200;

const S_IFMT: u32 = 0o170000;
const S_IFDIR: u32 = 0o040000;
const S_IFREG: u32 = 0o100000;
const S_IFLNK: u32 = 0o120000;
const S_IFCHR: u32 = 0o020000;
const S_IFBLK: u32 = 0o060000;
const S_IFIFO: u32 = 0o010000;

const PLAIN_SHELLS: &[&str] = &["/bin/sh", "/bin/bash", "/usr/bin/sh", "/usr/bin/bash"];

/// Places where a file changes how the system behaves, and that count for the
/// Scan.
const STRONG_PLACES: &[&str] = &[
    "/etc/sudoers.d",
    "/etc/ld.so.preload",
    "/etc/pam.d",
    "/etc/apt/sources.list.d",
    "/etc/yum.repos.d",
    "/etc/pacman.d",
];

/// The other sensitive places: shown, but not worth the Scan on their own.
const WEAK_PLACES: &[&str] = &[
    "/var/spool/cron",
    "/etc/systemd",
    "/usr/lib/systemd",
    "/lib/systemd",
    "/etc/profile.d",
    "/etc/ld.so.conf.d",
    "/etc/security",
    "/etc/udev/rules.d",
    "/usr/lib/udev/rules.d",
    "/etc/apt/trusted.gpg.d",
    "/usr/share/libalpm/hooks",
    "/etc/modprobe.d",
    "/etc/xdg/autostart",
    "/root",
    "/home",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    pub text: String,
    pub strong: bool,
}

/// Collects warnings, keeping at most `MAX_WARNINGS` of each kind but
/// counting them all.
#[derive(Default)]
struct Bag {
    kept: Vec<String>,
    total: usize,
}

impl Bag {
    /// Counts a warning; its text is made only while there is room for it.
    fn push(&mut self, text: impl FnOnce() -> String) {
        self.total += 1;
        if self.kept.len() < MAX_WARNINGS {
            self.kept.push(text());
        }
    }
}

impl Bag {
    /// Appends what `other` kept and adds what it counted but dropped.
    fn absorb(&mut self, other: Bag) {
        let dropped = other.total - other.kept.len();
        for t in other.kept {
            self.push(|| t);
        }
        self.total += dropped;
    }
}

#[derive(PartialEq)]
enum Kind {
    Dir,
    Regular,
    Link,
    /// A character or block device.
    Device,
    Fifo,
    Other,
}

fn kind(f: &FileEntry) -> Kind {
    match f.mode.map(|m| m & S_IFMT) {
        Some(S_IFDIR) => Kind::Dir,
        Some(S_IFREG) => Kind::Regular,
        Some(S_IFLNK) => Kind::Link,
        Some(S_IFCHR | S_IFBLK) => Kind::Device,
        Some(S_IFIFO) => Kind::Fifo,
        Some(0) | None if f.link.is_some() => Kind::Link,
        Some(0) | None => Kind::Regular,
        Some(_) => Kind::Other,
    }
}

fn under(path: &str, dir: &str) -> bool {
    path == dir || path.strip_prefix(dir).is_some_and(|r| r.starts_with('/'))
}

/// A relative link that climbs above "/" from the folder that holds it.
fn link_leaves(path: &str, link: &str) -> bool {
    if link.starts_with('/') {
        return false;
    }
    // Folders between "/" and the link's own folder.
    let mut depth = path.split('/').filter(|c| !c.is_empty()).count() as i64 - 1;
    for part in link.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                depth -= 1;
                if depth < 0 {
                    return true;
                }
            }
            _ => depth += 1,
        }
    }
    false
}

fn unknown_owner(v: &Option<String>) -> bool {
    v.as_deref().is_some_and(|s| s != "root" && s != "0")
}

fn is_id(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit())
}

fn mtree_mode(m: Option<u32>) -> Option<u32> {
    m.map(|m| m & 0o7777)
}

pub fn warnings(pkg: &Package) -> Vec<Warning> {
    let mut strong = Bag::default();
    let mut weak = Bag::default();

    for n in &pkg.notices {
        strong.push(|| n.clone());
    }
    for s in &pkg.scripts {
        weak.push(|| format!("install script: {}", s.name));
    }
    for s in &pkg.scripts {
        if let Some(i) = s.interpreter.as_ref().filter(|i| !i.trim().is_empty()) {
            let first = i.split_whitespace().next().unwrap_or("");
            if !PLAIN_SHELLS.contains(&first) {
                weak.push(|| format!("script {} runs in {}", s.name, i));
            }
        }
    }

    // Weak ones are kept apart by rule, so the order of the table holds.
    let mut weak_places = Bag::default();
    let mut owners = Bag::default();
    for f in &pkg.files {
        let p = &f.path;
        let k = kind(f);
        if let Some(mode) = f.mode
            && matches!(k, Kind::Regular | Kind::Dir | Kind::Device | Kind::Fifo)
            && let Some(why) = crate::scan::mode_problem(mode, k == Kind::Dir)
        {
            strong.push(|| format!("{why}: {p}"));
        }
        if k == Kind::Device {
            strong.push(|| format!("device node: {p}"));
        }
        if f.not_utf8 {
            strong.push(|| format!("not valid UTF-8: {p}"));
        }
        if p.split('/').any(|c| c == "..") {
            strong.push(|| format!("name with \"..\": {p}"));
        }
        if let Some(why) = crate::scan::hidden_chars(OsStr::new(p)) {
            strong.push(|| format!("{why}: {p}"));
        }
        if let Some(link) = &f.link
            && link_leaves(p, link)
        {
            strong.push(|| format!("link leaves the package: {p} -> {link}"));
        }
        if STRONG_PLACES.iter().any(|d| under(p, d)) {
            strong.push(|| format!("in a sensitive place: {p}"));
        } else if p.starts_with("/etc/cron") || WEAK_PLACES.iter().any(|d| under(p, d)) {
            weak_places.push(|| format!("in a sensitive place: {p}"));
        }
        if unknown_owner(&f.user) || unknown_owner(&f.group) {
            let u = f.user.as_deref().unwrap_or("?");
            let g = f.group.as_deref().unwrap_or("?");
            owners.push(|| format!("owned by {u}:{g}: {p}"));
        }
    }
    weak.absorb(weak_places);
    weak.absorb(owners);

    if !pkg.triggers.is_empty() {
        strong.push(|| format!("triggers: {}", pkg.triggers.join(", ")));
    }

    if let (Some(declared), FilesFrom::Tar) = (&pkg.declared, pkg.files_from) {
        let complete = (pkg.tail_complete, pkg.mtree_complete);
        mtree_differences(declared, &pkg.files, complete, &mut strong);
    }

    let total = strong.total + weak.total;
    let mut out: Vec<Warning> = strong
        .kept
        .into_iter()
        .map(|text| Warning { text, strong: true })
        .chain(weak.kept.into_iter().map(|text| Warning {
            text,
            strong: false,
        }))
        .collect();
    if total > MAX_WARNINGS {
        out.truncate(MAX_WARNINGS - 1);
        out.push(Warning {
            text: format!("and {} more", total - (MAX_WARNINGS - 1)),
            strong: false,
        });
    }
    out
}

/// Differences between the .MTREE and the tar, in mode, owner or existence.
/// The package's own dot files (.PKGINFO, .MTREE, .INSTALL) are not in the
/// .MTREE and are left out. A tar read only in part (`complete.0` false)
/// cannot tell that a file is missing, nor an .MTREE read only in part
/// (`complete.1` false) that a file is not there: that direction is then
/// skipped.
fn mtree_differences(
    declared: &[FileEntry],
    files: &[FileEntry],
    complete: (bool, bool),
    out: &mut Bag,
) {
    let (tar_complete, mtree_complete) = complete;
    let own = |p: &str| p.strip_prefix('/').is_some_and(|r| r.starts_with('.'));
    let actual: HashMap<&str, &FileEntry> = files.iter().map(|f| (f.path.as_str(), f)).collect();
    let said: HashMap<&str, &FileEntry> = declared.iter().map(|f| (f.path.as_str(), f)).collect();
    for d in declared {
        let p = &d.path;
        let Some(a) = actual.get(p.as_str()) else {
            if tar_complete {
                out.push(|| format!(".MTREE says it exists, the package has none: {p}"));
            }
            continue;
        };
        if let (Some(x), Some(y)) = (mtree_mode(d.mode), mtree_mode(a.mode))
            && x != y
        {
            out.push(|| format!(".MTREE says mode {x:04o}, the package has {y:04o}: {p}"));
        }
        for (x, y) in [(&d.user, &a.user), (&d.group, &a.group)] {
            // "0" against "root" is not a difference: only the same kind of
            // owner (both ids or both names) is compared.
            if let (Some(x), Some(y)) = (x, y)
                && x != y
                && is_id(x) == is_id(y)
            {
                out.push(|| format!(".MTREE says owner {x}, the package has {y}: {p}"));
            }
        }
    }
    if !mtree_complete {
        return;
    }
    for f in files {
        if !own(&f.path) && !said.contains_key(f.path.as_str()) {
            out.push(|| {
                format!(
                    ".MTREE says it is not there, the package has it: {}",
                    f.path
                )
            });
        }
    }
}

/// The Scan line: script names, then the strong warnings; `None` when there
/// is neither.
pub fn scan_summary(pkg: &Package, warns: &[Warning]) -> Option<String> {
    let mut parts: Vec<&str> = pkg.scripts.iter().map(|s| s.name.as_str()).collect();
    parts.extend(warns.iter().filter(|w| w.strong).map(|w| w.text.as_str()));
    if parts.is_empty() {
        return None;
    }
    Some(parts.join(", ").chars().take(SCAN_LINE_MAX).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewer::linux_pkg::{Format, Script};

    fn pkg(files: Vec<FileEntry>) -> Package {
        Package {
            format: Format::Deb,
            summary: vec![],
            relations: vec![],
            scripts: vec![],
            triggers: vec![],
            files,
            files_from: FilesFrom::Tar,
            tail_complete: true,
            declared: None,
            mtree_complete: true,
            signature: None,
            changelog: vec![],
            reading: vec![],
            notices: vec![],
        }
    }

    fn file(path: &str, mode: u32) -> FileEntry {
        FileEntry {
            path: path.into(),
            mode: Some(mode),
            user: Some("root".into()),
            group: Some("root".into()),
            ..Default::default()
        }
    }

    fn link(path: &str, target: &str) -> FileEntry {
        FileEntry {
            link: Some(target.into()),
            ..file(path, 0o120777)
        }
    }

    fn texts(p: &Package) -> Vec<(String, bool)> {
        warnings(p)
            .into_iter()
            .map(|w| (w.text, w.strong))
            .collect()
    }

    fn one(p: &Package) -> (String, bool) {
        let t = texts(p);
        assert_eq!(t.len(), 1, "{t:?}");
        t.into_iter().next().unwrap()
    }

    fn script(name: &str, interp: Option<&str>) -> Script {
        Script {
            name: name.into(),
            interpreter: interp.map(Into::into),
            ..Default::default()
        }
    }

    #[test]
    fn one_warning_per_script() {
        let mut p = pkg(vec![]);
        p.scripts = vec![script("postinst", Some("/bin/sh")), script("%post", None)];
        assert_eq!(
            texts(&p),
            vec![
                ("install script: postinst".into(), false),
                ("install script: %post".into(), false)
            ]
        );
    }

    #[test]
    fn an_empty_interpreter_is_not_named() {
        let mut p = pkg(vec![]);
        p.scripts = vec![script("%post", Some("")), script("%pre", Some("  "))];
        assert!(texts(&p).iter().all(|(t, _)| !t.contains("runs in")));
    }

    #[test]
    fn an_odd_interpreter_is_named() {
        let mut p = pkg(vec![]);
        p.scripts = vec![script("%post", Some("/usr/bin/lua"))];
        assert!(texts(&p).contains(&("script %post runs in /usr/bin/lua".into(), false)));
        p.scripts = vec![script("%post", Some("/bin/sh -e"))];
        assert_eq!(warnings(&p).len(), 1);
    }

    #[test]
    fn setuid_and_world_writable_are_strong() {
        let p = pkg(vec![file("/usr/bin/su", 0o104755)]);
        assert_eq!(one(&p), ("setuid: /usr/bin/su".into(), true));
        let p = pkg(vec![file("/usr/share/x", 0o100666)]);
        assert_eq!(one(&p), ("anyone can write it: /usr/share/x".into(), true));
        let p = pkg(vec![file("/srv/d", 0o40777)]);
        assert_eq!(
            one(&p),
            (
                "anyone can write in it (no sticky bit): /srv/d".into(),
                true
            )
        );
    }

    #[test]
    fn a_link_is_never_a_mode_problem() {
        assert!(warnings(&pkg(vec![link("/usr/bin/x", "y")])).is_empty());
    }

    #[test]
    fn not_utf8_is_strong() {
        let mut f = file("/usr/bin/a\\xff", 0o100755);
        f.not_utf8 = true;
        assert_eq!(
            one(&pkg(vec![f])),
            ("not valid UTF-8: /usr/bin/a\\xff".into(), true)
        );
    }

    #[test]
    fn dot_dot_in_a_name_is_strong() {
        let p = pkg(vec![file("/usr/../etc/x", 0o100644)]);
        assert_eq!(one(&p), ("name with \"..\": /usr/../etc/x".into(), true));
    }

    #[test]
    fn hidden_characters_are_strong() {
        let p = pkg(vec![file("/usr/bin/a\u{202e}b", 0o100755)]);
        let (t, s) = one(&p);
        assert!(s && t.starts_with("text direction: U+202E"), "{t}");
        let p = pkg(vec![file("/usr/bin/a\nb", 0o100755)]);
        let (t, s) = one(&p);
        assert!(s && t.starts_with("control: U+000A"), "{t}");
    }

    #[test]
    fn a_link_climbing_above_root_is_strong() {
        let p = pkg(vec![link("/usr/bin/x", "../../../etc/passwd")]);
        assert_eq!(
            one(&p),
            (
                "link leaves the package: /usr/bin/x -> ../../../etc/passwd".into(),
                true
            )
        );
    }

    #[test]
    fn absolute_links_are_not_flagged() {
        let p = pkg(vec![link("/usr/bin/x", "/etc/alternatives/x")]);
        assert!(warnings(&p).is_empty());
    }

    #[test]
    fn a_relative_link_inside_is_fine() {
        let p = pkg(vec![link("/usr/lib/a/b", "../c")]);
        assert!(warnings(&p).is_empty());
        let p = pkg(vec![link("/usr/lib/a/b", "../../../usr/c")]);
        assert!(warnings(&p).is_empty(), "three levels up lands on /");
    }

    #[test]
    fn strong_sensitive_places() {
        for d in STRONG_PLACES {
            let p = pkg(vec![file(&format!("{d}/x"), 0o100644)]);
            assert_eq!(one(&p), (format!("in a sensitive place: {d}/x"), true));
        }
        let p = pkg(vec![file("/etc/ld.so.preload", 0o100644)]);
        assert!(one(&p).1);
    }

    #[test]
    fn weak_sensitive_places() {
        for d in WEAK_PLACES {
            let p = pkg(vec![file(&format!("{d}/x"), 0o100644)]);
            assert_eq!(one(&p), (format!("in a sensitive place: {d}/x"), false));
        }
        for path in ["/etc/cron.d/x", "/etc/crontab", "/etc/systemd"] {
            assert!(!one(&pkg(vec![file(path, 0o100644)])).1, "{path}");
        }
        assert!(warnings(&pkg(vec![file("/etc/pam.dx/x", 0o100644)])).is_empty());
        assert!(warnings(&pkg(vec![file("/homework", 0o100644)])).is_empty());
    }

    #[test]
    fn a_foreign_owner_is_weak() {
        let mut f = file("/usr/bin/x", 0o100755);
        f.user = Some("alice".into());
        assert_eq!(
            one(&pkg(vec![f])),
            ("owned by alice:root: /usr/bin/x".into(), false)
        );
        let mut f = file("/usr/bin/x", 0o100755);
        f.group = Some("1000".into());
        assert_eq!(one(&pkg(vec![f])).0, "owned by root:1000: /usr/bin/x");
        let mut f = file("/usr/bin/x", 0o100755);
        f.user = Some("0".into());
        f.group = None;
        assert!(warnings(&pkg(vec![f])).is_empty());
    }

    #[test]
    fn triggers_are_strong() {
        let mut p = pkg(vec![]);
        p.triggers = vec!["ldconfig".into(), "/usr/lib".into()];
        assert_eq!(one(&p), ("triggers: ldconfig, /usr/lib".into(), true));
    }

    #[test]
    fn mtree_and_tar_must_agree() {
        let mut p = pkg(vec![
            file("/usr/bin/x", 0o100755),
            file("/usr/bin/y", 0o100644),
        ]);
        let mut d = file("/usr/bin/x", 0o100644);
        d.user = Some("bob".into());
        p.declared = Some(vec![d, file("/usr/bin/gone", 0o100644)]);
        let t = texts(&p);
        assert!(t.iter().all(|(_, s)| *s));
        let all: Vec<&str> = t.iter().map(|(x, _)| x.as_str()).collect();
        assert!(all.contains(&".MTREE says mode 0644, the package has 0755: /usr/bin/x"));
        assert!(all.contains(&".MTREE says owner bob, the package has root: /usr/bin/x"));
        assert!(all.contains(&".MTREE says it exists, the package has none: /usr/bin/gone"));
        assert!(all.contains(&".MTREE says it is not there, the package has it: /usr/bin/y"));
    }

    #[test]
    fn a_partial_tar_does_not_say_files_are_missing() {
        let mut p = pkg(vec![file("/usr/bin/x", 0o100755)]);
        p.tail_complete = false;
        p.declared = Some(vec![
            file("/usr/bin/x", 0o100644),
            file("/usr/bin/later", 0o100644),
        ]);
        let all: Vec<String> = texts(&p).into_iter().map(|(x, _)| x).collect();
        // What both sides have is still compared.
        assert_eq!(
            all,
            [".MTREE says mode 0644, the package has 0755: /usr/bin/x"]
        );
    }

    #[test]
    fn a_partial_mtree_does_not_say_files_are_not_there() {
        let mut p = pkg(vec![
            file("/usr/bin/x", 0o100755),
            file("/usr/bin/unlisted", 0o100644),
        ]);
        p.mtree_complete = false;
        p.declared = Some(vec![
            file("/usr/bin/x", 0o100644),
            file("/usr/bin/gone", 0o100644),
        ]);
        let all: Vec<String> = texts(&p).into_iter().map(|(x, _)| x).collect();
        // The tar is whole: what it lacks still counts.
        assert_eq!(
            all,
            [
                ".MTREE says mode 0644, the package has 0755: /usr/bin/x",
                ".MTREE says it exists, the package has none: /usr/bin/gone",
            ]
        );
    }

    #[test]
    fn owners_of_different_kinds_are_not_compared() {
        let mut p = pkg(vec![file("/usr/bin/x", 0o100755)]);
        let mut d = file("/usr/bin/x", 0o755);
        d.user = Some("0".into());
        d.group = Some("1000".into());
        p.declared = Some(vec![d.clone()]);
        assert!(warnings(&p).is_empty());
        // Two ids that differ still count.
        p.files[0].user = Some("5".into());
        let t = texts(&p);
        assert!(
            t.iter()
                .any(|(x, _)| x.contains("owner 0, the package has 5"))
        );
        // And so do two names.
        p.files[0].user = Some("bob".into());
        d.user = Some("alice".into());
        p.declared = Some(vec![d]);
        let t = texts(&p);
        assert!(
            t.iter()
                .any(|(x, _)| x.contains("owner alice, the package has bob"))
        );
    }

    #[test]
    fn mtree_agreeing_is_silent() {
        let mut p = pkg(vec![
            file("/usr/bin/x", 0o100755),
            file("/.PKGINFO", 0o100644),
        ]);
        p.declared = Some(vec![file("/usr/bin/x", 0o755)]);
        assert!(warnings(&p).is_empty());
    }

    #[test]
    fn a_sticky_dir_anyone_can_write_is_fine() {
        assert!(warnings(&pkg(vec![file("/srv/tmp", 0o41777)])).is_empty());
    }

    #[test]
    fn systemd_alone_does_not_reach_the_scan() {
        let p = pkg(vec![file("/usr/lib/systemd/system/x.service", 0o100644)]);
        let w = warnings(&p);
        assert!(!w.is_empty());
        assert_eq!(scan_summary(&p, &w), None);
    }

    #[test]
    fn a_script_alone_reaches_the_scan() {
        let mut p = pkg(vec![]);
        p.scripts = vec![script("postinst", None)];
        let w = warnings(&p);
        assert_eq!(scan_summary(&p, &w), Some("postinst".into()));
    }

    #[test]
    fn the_scan_line_lists_scripts_then_strong_and_is_cut() {
        let mut p = pkg(vec![file("/usr/bin/su", 0o104755)]);
        p.scripts = vec![script("postinst", None)];
        let w = warnings(&p);
        assert_eq!(
            scan_summary(&p, &w),
            Some("postinst, setuid: /usr/bin/su".into())
        );
        let p = pkg(vec![file(&format!("/{}", "a".repeat(500)), 0o104755)]);
        let w = warnings(&p);
        assert_eq!(scan_summary(&p, &w).unwrap().chars().count(), 200);
    }

    #[test]
    fn nothing_flagged_is_empty() {
        let p = pkg(vec![file("/usr/bin/x", 0o100755)]);
        assert!(warnings(&p).is_empty());
        assert_eq!(scan_summary(&p, &[]), None);
    }

    #[test]
    fn strong_come_first() {
        let mut f = file("/etc/pam.d/x", 0o100644);
        f.user = Some("bob".into());
        let mut p = pkg(vec![file("/home/a", 0o100644), f]);
        p.scripts = vec![script("postinst", None)];
        let t = texts(&p);
        assert!(t[0].1 && !t[1..].iter().any(|x| x.1));
    }

    #[test]
    fn too_many_warnings_are_cut() {
        let files = (0..1500)
            .map(|i| file(&format!("/srv/f{i}"), 0o100666))
            .collect();
        let w = warnings(&pkg(files));
        assert_eq!(w.len(), 1000);
        assert_eq!(w[998].text, "anyone can write it: /srv/f998");
        assert_eq!(w[999].text, "and 501 more");
        assert!(!w[999].strong);
    }
}
