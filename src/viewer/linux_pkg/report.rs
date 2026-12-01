//! The report of a package, as a viewer document.

use std::collections::HashSet;
use std::time::Duration;

use super::checks::warnings;
use super::limits::{FILES_SHOWN, MAX_EVENTS};
use super::model::{FileEntry, FilesFrom, Format, Package};
use crate::viewer::doc_events::{DocEvents, Look};
use crate::viewer::markdown::{self, Doc};

const S_IFMT: u32 = 0o170000;

/// The report of `pkg`, laid out for `width` columns.
pub fn render(pkg: &Package, time: Duration, budget: usize, width: usize) -> Doc {
    let mut d = DocEvents::new(MAX_EVENTS);
    report(&mut d, pkg);
    let was_cut = d.cut;
    let mut doc = markdown::from_events("", d.events, time, budget);
    if was_cut {
        doc.mark_cut();
    }
    doc.layout(width);
    doc
}

fn report(d: &mut DocEvents, pkg: &Package) {
    d.heading(
        1,
        match pkg.format {
            Format::Deb => "Debian package",
            Format::Rpm => "RPM package",
            Format::Arch => "Arch package",
        },
    );
    for (k, v) in &pkg.summary {
        d.field(k, v);
    }
    let warns = warnings(pkg);
    d.heading(2, "Warnings");
    if warns.is_empty() {
        d.paragraph(if incomplete(pkg) {
            "Nothing flagged in what was read (see Reading)."
        } else {
            "Nothing flagged."
        });
    } else {
        d.start_list(false);
        for w in warns.iter().filter(|w| w.strong) {
            d.start(pulldown_cmark::Tag::Item);
            d.styled(&w.text, Look::Strong);
            d.end(pulldown_cmark::TagEnd::Item);
        }
        for w in warns.iter().filter(|w| !w.strong) {
            d.item(&w.text);
        }
        d.end_list(false);
    }
    if !pkg.scripts.is_empty() {
        d.heading(2, "Scripts");
        for s in &pkg.scripts {
            let title = match &s.interpreter {
                Some(i) => format!("{} runs in {i}", s.name),
                None => s.name.clone(),
            };
            d.heading(3, &title);
            d.code_block("sh", &s.body);
            if s.cut {
                d.paragraph("Cut: only its start is shown (at most 1 MiB).");
            }
        }
    }
    if !pkg.triggers.is_empty() {
        d.heading(2, "Triggers");
        d.start_list(false);
        for t in &pkg.triggers {
            d.item(t);
        }
        d.end_list(false);
    }
    if !pkg.relations.is_empty() {
        d.heading(2, "Relations");
        for (k, v) in &pkg.relations {
            d.field(k, &v.join(", "));
        }
    }
    files(d, pkg, &warns);
    if pkg.format == Format::Rpm {
        d.heading(2, "Signature");
        d.paragraph(pkg.signature.as_deref().unwrap_or("not signed"));
        if !pkg.changelog.is_empty() {
            d.heading(2, "Changelog");
            d.start_list(false);
            for c in &pkg.changelog {
                d.item(c);
            }
            d.end_list(false);
        }
    }
    if !pkg.reading.is_empty() {
        d.heading(2, "Reading");
        d.start_list(false);
        for r in &pkg.reading {
            d.item(r);
        }
        d.end_list(false);
    }
}

/// The report saw less than the whole package: the list is only names, or
/// none, or stopped early, or a "Reading" line says something was left out.
fn incomplete(pkg: &Package) -> bool {
    matches!(pkg.files_from, FilesFrom::None | FilesFrom::Md5sums)
        || (pkg.files_from == FilesFrom::Tar && !pkg.tail_complete)
        || !pkg.reading.is_empty()
}

/// The paths a warning names: its text ends with ": {path}" (or has the path
/// before " -> " for a link). One pass over each text.
fn flagged(warns: &[super::checks::Warning]) -> HashSet<&str> {
    let mut set = HashSet::new();
    for w in warns {
        for (i, _) in w.text.match_indices(": ") {
            let rest = &w.text[i + 2..];
            if rest.starts_with('/') {
                set.insert(rest);
                if let Some((p, _)) = rest.split_once(" -> ") {
                    set.insert(p);
                }
            }
        }
    }
    set
}

fn files(d: &mut DocEvents, pkg: &Package, warns: &[super::checks::Warning]) {
    if pkg.files.is_empty() && pkg.files_from == FilesFrom::None {
        return;
    }
    d.heading(2, "Files");
    d.paragraph(match pkg.files_from {
        FilesFrom::Md5sums => "As declared by md5sums (names only).",
        FilesFrom::RpmHeader => "As declared in the header.",
        FilesFrom::Mtree => "As declared by .MTREE.",
        FilesFrom::Tar => "Read from the package's data.",
        FilesFrom::None => "Configuration files only.",
    });
    if pkg.files.is_empty() {
        return;
    }
    let flagged = flagged(warns);
    let header: Vec<String> = ["Mode", "Owner", "Size", "Path", "Link"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let rows: Vec<Vec<String>> = pkg
        .files
        .iter()
        .take(FILES_SHOWN)
        .map(|f| row(f, flagged.contains(f.path.as_str())))
        .collect();
    d.table(&header, &rows);
    if pkg.files.len() > FILES_SHOWN {
        d.paragraph(&format!("and {} more files", pkg.files.len() - FILES_SHOWN));
    }
}

fn row(f: &FileEntry, warned: bool) -> Vec<String> {
    let owner = match (&f.user, &f.group) {
        (None, None) => String::new(),
        (u, g) => format!(
            "{}:{}",
            u.as_deref().unwrap_or("?"),
            g.as_deref().unwrap_or("?")
        ),
    };
    let mut path = String::new();
    if warned {
        path.push('!');
    }
    path.push_str(&f.path);
    if f.config {
        path.push_str(" (config)");
    }
    vec![
        f.mode.map_or("?".to_string(), mode_string),
        owner,
        f.size.map_or(String::new(), |s| s.to_string()),
        path,
        f.link.clone().unwrap_or_default(),
    ]
}

/// The mode as `ls -l` shows it: `-rwsr-xr-x`.
fn mode_string(m: u32) -> String {
    let kind = match m & S_IFMT {
        0 | 0o100000 => '-',
        0o040000 => 'd',
        0o120000 => 'l',
        0o060000 => 'b',
        0o020000 => 'c',
        0o010000 => 'p',
        0o140000 => 's',
        _ => '?',
    };
    let mut out = String::with_capacity(10);
    out.push(kind);
    let bit = |mask: u32, ch: char| if m & mask != 0 { ch } else { '-' };
    // (read, write, execute, special bit, its letter when executable / not)
    for (shift, special, on, off) in [
        (6, 0o4000, 's', 'S'),
        (3, 0o2000, 's', 'S'),
        (0, 0o1000, 't', 'T'),
    ] {
        out.push(bit(0o4 << shift, 'r'));
        out.push(bit(0o2 << shift, 'w'));
        let x = m & (0o1 << shift) != 0;
        out.push(match (m & special != 0, x) {
            (true, true) => on,
            (true, false) => off,
            (false, true) => 'x',
            (false, false) => '-',
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::model::Script;
    use super::*;

    fn pkg(format: Format) -> Package {
        Package {
            format,
            summary: vec![("Package".into(), "demo".into())],
            relations: vec![],
            scripts: vec![],
            triggers: vec![],
            files: vec![],
            files_from: FilesFrom::None,
            tail_complete: false,
            declared: None,
            mtree_complete: false,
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
            ..Default::default()
        }
    }

    fn text(p: &Package) -> String {
        let doc = render(p, Duration::from_secs(5), 1 << 24, 120);
        (0..doc.line_count())
            .map(|i| doc.line(i).to_string())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn nothing_flagged_never_says_safe() {
        let t = text(&pkg(Format::Deb));
        assert!(t.contains("Nothing flagged"), "{t}");
        assert!(t.contains("Debian package"));
        assert!(!t.to_lowercase().contains("safe"), "{t}");
    }

    #[test]
    fn nothing_flagged_in_part_of_a_package_says_so() {
        const PART: &str = "Nothing flagged in what was read (see Reading).";
        let whole = |from: FilesFrom| {
            let mut p = pkg(Format::Deb);
            p.files_from = from;
            p.tail_complete = true;
            p.files = vec![file("/usr/bin/x", 0o100755)];
            p
        };
        // A whole list read: the plain words.
        for from in [FilesFrom::Tar, FilesFrom::RpmHeader, FilesFrom::Mtree] {
            let t = text(&whole(from));
            assert!(t.contains("Nothing flagged.") && !t.contains(PART), "{t}");
        }
        // Names only, no list, a tail that stopped, or a reading line.
        let mut stopped = whole(FilesFrom::Tar);
        stopped.tail_complete = false;
        let mut said = whole(FilesFrom::RpmHeader);
        said.reading
            .push("the header goes past what was read".into());
        for p in [
            whole(FilesFrom::Md5sums),
            whole(FilesFrom::None),
            stopped,
            said,
        ] {
            let t = text(&p);
            assert!(t.contains(PART), "{t}");
        }
    }

    #[test]
    fn strong_warnings_come_first() {
        let mut p = pkg(Format::Deb);
        p.scripts.push(Script {
            name: "postinst".into(),
            ..Default::default()
        });
        p.files.push(file("/usr/bin/su", 0o104755));
        let ws = warnings(&p);
        assert!(ws.iter().any(|w| w.strong) && ws.iter().any(|w| !w.strong));
        let t = text(&p);
        let strong = ws.iter().find(|w| w.strong).unwrap();
        let weak = ws.iter().find(|w| !w.strong).unwrap();
        let a = t.find(&strong.text).expect(&t);
        let b = t.find(&weak.text).expect(&t);
        assert!(a < b, "{t}");
        assert!(t.contains("!/usr/bin/su"), "{t}");
        assert!(t.contains("-rwsr-xr-x"), "{t}");
    }

    #[test]
    fn the_source_of_the_list_is_said() {
        for (from, want, files) in [
            (
                FilesFrom::Md5sums,
                "As declared by md5sums (names only).",
                1,
            ),
            (FilesFrom::RpmHeader, "As declared in the header.", 1),
            (FilesFrom::Mtree, "As declared by .MTREE.", 1),
            (FilesFrom::Tar, "Read from the package's data.", 1),
            (FilesFrom::None, "Configuration files only.", 1),
        ] {
            let mut p = pkg(Format::Deb);
            p.files_from = from;
            p.files = (0..files).map(|_| file("/etc/x.conf", 0o100644)).collect();
            let t = text(&p);
            assert!(t.contains(want), "{want} in\n{t}");
        }
        let t = text(&pkg(Format::Deb));
        assert!(!t.contains("Files"), "{t}");
    }

    #[test]
    fn a_long_list_is_cut_and_counted() {
        let mut p = pkg(Format::Arch);
        p.files_from = FilesFrom::Tar;
        p.files = (0..FILES_SHOWN + 5)
            .map(|i| file(&format!("/opt/f{i}"), 0o100644))
            .collect();
        let t = text(&p);
        assert!(
            t.contains("and 5 more files"),
            "end of\n{}",
            &t[t.len() - 300..]
        );
        assert!(t.contains(&format!("/opt/f{}", FILES_SHOWN - 1)));
        assert!(!t.contains(&format!("/opt/f{FILES_SHOWN} ")));
    }

    #[test]
    fn a_script_with_markdown_stays_text() {
        let mut p = pkg(Format::Deb);
        p.scripts.push(Script {
            name: "postinst".into(),
            interpreter: Some("/bin/sh".into()),
            body: "**x** [a](b)".into(),
            cut: true,
        });
        let t = text(&p);
        assert!(t.contains("**x** [a](b)"), "{t}");
        assert!(t.contains("postinst runs in /bin/sh"), "{t}");
        assert!(
            t.contains("Cut: only its start is shown (at most 1 MiB)."),
            "{t}"
        );
    }

    #[test]
    fn rpm_has_signature_and_changelog_only() {
        let mut p = pkg(Format::Rpm);
        p.changelog.push("* Mon fix".into());
        let t = text(&p);
        assert!(t.contains("not signed") && t.contains("* Mon fix"), "{t}");
        let t = text(&pkg(Format::Deb));
        assert!(!t.contains("Signature"), "{t}");
    }

    #[test]
    fn modes_read_like_ls() {
        assert_eq!(mode_string(0o040755), "drwxr-xr-x");
        assert_eq!(mode_string(0o101777), "-rwxrwxrwt");
        assert_eq!(mode_string(0o102644), "-rw-r-Sr--");
        assert_eq!(mode_string(0o120777), "lrwxrwxrwx");
    }
}
