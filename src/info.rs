//! Information screens, shown in the viewer: Info (Alt+I), Avail
//! (`A` in the tree, the mounted file systems) and statistics (`?`, with
//! the machine and Xylem itself).

use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::time::SystemTime;

use chrono::{DateTime, Local};

use crate::platform;

/// Everything about a file or directory.
pub fn path_info(path: &Path) -> String {
    let mut out = format!("INFO  {}\n\n", path.display());
    let meta = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) => {
            let _ = writeln!(out, "Cannot read: {e}");
            return out;
        }
    };
    let ft = meta.file_type();
    let kind = if ft.is_dir() {
        "directory"
    } else if ft.is_symlink() {
        "symbolic link"
    } else if ft.is_file() {
        "regular file"
    } else {
        special_kind(&ft)
    };
    row(&mut out, "Type", kind.into());
    if ft.is_symlink() {
        let target = fs::read_link(path).map(|t| t.display().to_string());
        row(
            &mut out,
            "Points to",
            target.unwrap_or_else(|e| e.to_string()),
        );
        let broken = fs::metadata(path).is_err();
        if broken {
            row(&mut out, "", "(broken: the target does not exist)".into());
        }
    }
    row(&mut out, "Size", format!("{} bytes", group(meta.len())));
    let (label, mode) = platform::describe_mode(platform::mode(&meta));
    row(&mut out, label, mode);
    system_rows(&mut out, &meta);
    extended_rows(&mut out, path);
    if ft.is_file() {
        text_rows(&mut out, path, meta.len());
    }
    out
}

/// The biggest file whose text is counted: it is read whole, and decoded.
pub const MAX_COUNTED: u64 = 32 << 20;

/// What a text has: its lines, words and characters, and its longest line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TextCount {
    pub lines: u64,
    pub words: u64,
    pub chars: u64,
    /// The characters of the longest line, without its end, and its number
    /// (from 1; the first of them).
    pub longest: u64,
    pub longest_at: u64,
}

/// Counts `text`. A line ends at a line feed, and the last one counts when
/// it has anything; a word is what stands between white space; a character
/// is a code point, the ends of the lines included (as `wc -m` counts).
pub fn count_text(text: &str) -> TextCount {
    let mut c = TextCount::default();
    let (mut in_word, mut width, mut line, mut pending) = (false, 0u64, 1u64, false);
    let end = |c: &mut TextCount, width: u64, line: u64| {
        c.lines += 1;
        if width > c.longest {
            c.longest = width;
            c.longest_at = line;
        }
    };
    for ch in text.chars() {
        c.chars += 1;
        if ch == '\n' {
            end(&mut c, width, line);
            (width, line, pending) = (0, line + 1, false);
        } else {
            pending = true;
            // The carriage return of a CRLF is the end of the line, not
            // one of its characters.
            width += u64::from(ch != '\r');
        }
        if ch.is_whitespace() {
            in_word = false;
        } else if !in_word {
            in_word = true;
            c.words += 1;
        }
    }
    if pending {
        end(&mut c, width, line);
    }
    c
}

/// The count of the text of the file, when it is text: read whole, up to
/// [`MAX_COUNTED`], in the encoding the viewer would read it in. Not on a
/// mount where each read goes through a network, which would hold the
/// screen; and only for a regular file, so nothing waits on a pipe.
fn text_rows(out: &mut String, path: &Path, size: u64) {
    use std::io::Read;
    if size == 0 {
        return;
    }
    if mount_of(path).is_some_and(|m| m.reads_slowly()) {
        return;
    }
    if size > MAX_COUNTED {
        let _ = writeln!(out, "\nTEXT");
        row(
            out,
            "Count",
            format!("not counted: over {} MiB", MAX_COUNTED >> 20),
        );
        return;
    }
    let Ok(file) = fs::File::open(path) else {
        return;
    };
    if !file.metadata().is_ok_and(|m| m.is_file()) {
        return;
    }
    let mut data = Vec::new();
    if file.take(MAX_COUNTED + 1).read_to_end(&mut data).is_err() || data.len() as u64 > MAX_COUNTED
    {
        return;
    }
    let found = crate::charset::detect(&data, None);
    if found.binary {
        return;
    }
    let text = crate::charset::decode(&data, found.charset);
    // The mark of the byte order is not text.
    let c = count_text(text.strip_prefix('\u{FEFF}').unwrap_or(&text));
    let _ = writeln!(out, "\nTEXT");
    row(out, "Encoding", found.charset.name().into());
    row(out, "Lines", group(c.lines));
    row(out, "Words", group(c.words));
    row(out, "Characters", group(c.chars));
    if c.longest > 0 {
        row(
            out,
            "Longest line",
            format!(
                "{} characters (line {})",
                group(c.longest),
                group(c.longest_at)
            ),
        );
    }
}

/// The most extended attributes shown, and the most of a name and of a
/// value: they are text from outside, written by whoever made the file.
#[cfg(unix)]
const MAX_ATTRIBUTES: usize = 64;
#[cfg(unix)]
const MAX_ATTRIBUTE_NAME: usize = 100;
#[cfg(any(unix, test))]
const MAX_ATTRIBUTE_VALUE: usize = 200;

/// A name or a value of an extended attribute as text that is safe to
/// show and fits: control characters become a dot, and what is over `max`
/// characters is cut.
#[cfg(any(unix, test))]
fn attribute_text(text: &str, max: usize) -> String {
    let mut out: String = text
        .chars()
        .take(max)
        .map(|c| if c.is_control() { '·' } else { c })
        .collect();
    if text.chars().nth(max).is_some() {
        out.push('…');
    }
    out
}

/// The value of an extended attribute: text if it is text (some end with
/// a NUL), its first bytes in hexadecimal if not.
#[cfg(any(unix, test))]
fn attribute_value(value: &[u8]) -> String {
    let end = value.iter().rposition(|&b| b != 0).map_or(0, |i| i + 1);
    match std::str::from_utf8(&value[..end]) {
        Ok(text) if !text.chars().any(char::is_control) => {
            attribute_text(text, MAX_ATTRIBUTE_VALUE)
        }
        _ => {
            let hex: Vec<String> = value.iter().take(32).map(|b| format!("{b:02x}")).collect();
            let more = if value.len() > 32 { " …" } else { "" };
            format!(
                "{}{more} ({} bytes, not text)",
                hex.join(" "),
                group(value.len() as u64)
            )
        }
    }
}

/// The extended attributes of the file itself, never of what a symbolic
/// link points to: where a download came from (`user.xdg.origin.url`), the
/// quarantine of macOS, the label of SELinux, ACLs. Nothing is shown where
/// there are none or the file system has none.
#[cfg(unix)]
fn extended_rows(out: &mut String, path: &Path) {
    let Ok(names) = xattr::list(path) else {
        return;
    };
    let mut names: Vec<_> = names.take(MAX_ATTRIBUTES + 1).collect();
    if names.is_empty() {
        return;
    }
    let more = names.len() > MAX_ATTRIBUTES;
    names.truncate(MAX_ATTRIBUTES);
    names.sort();
    let _ = writeln!(out, "\n  Extended attributes");
    for name in names {
        let shown = attribute_text(&name.to_string_lossy(), MAX_ATTRIBUTE_NAME);
        // The resource fork of macOS is a whole file kept as an attribute.
        let value = if name == "com.apple.ResourceFork" {
            "(not read)".to_string()
        } else {
            match xattr::get(path, &name) {
                Ok(Some(value)) => attribute_value(&value),
                Ok(None) => "(gone)".into(),
                Err(e) => format!("(cannot read: {e})"),
            }
        };
        let _ = writeln!(out, "    {shown} = {value}");
    }
    if more {
        let _ = writeln!(out, "    … and more: only {MAX_ATTRIBUTES} are shown");
    }
}

#[cfg(not(unix))]
fn extended_rows(_out: &mut String, _path: &Path) {}

fn row(out: &mut String, k: &str, v: String) {
    let _ = writeln!(out, "  {k:<14}{v}");
}

#[cfg(unix)]
fn special_kind(ft: &fs::FileType) -> &'static str {
    use std::os::unix::fs::FileTypeExt;
    if ft.is_fifo() {
        "named pipe (FIFO)"
    } else if ft.is_socket() {
        "socket"
    } else if ft.is_block_device() {
        "block device"
    } else if ft.is_char_device() {
        "character device"
    } else {
        "other"
    }
}

#[cfg(windows)]
fn special_kind(_ft: &fs::FileType) -> &'static str {
    "other"
}

/// Owner, dates, inode and device.
#[cfg(unix)]
fn system_rows(out: &mut String, meta: &fs::Metadata) {
    use std::os::unix::fs::MetadataExt;
    row(out, "Owner", user_name(meta.uid()));
    row(out, "Group", group_name(meta.gid()));
    row(out, "Modified", time(meta.modified().ok()));
    row(out, "Accessed", time(meta.accessed().ok()));
    let changed =
        SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(meta.ctime().max(0) as u64);
    row(out, "Changed", time(Some(changed)));
    row(out, "Inode", meta.ino().to_string());
    row(out, "Links", meta.nlink().to_string());
    row(
        out,
        "Device",
        format!("{}:{}", major(meta.dev()), minor(meta.dev())),
    );
}

/// Dates.
#[cfg(windows)]
fn system_rows(out: &mut String, meta: &fs::Metadata) {
    row(out, "Created", time(meta.created().ok()));
    row(out, "Modified", time(meta.modified().ok()));
    row(out, "Accessed", time(meta.accessed().ok()));
}

/// The mounted file systems, like `df`.
pub fn avail() -> String {
    let mut out = String::from("AVAIL  mounted file systems\n\n");
    let _ = writeln!(
        out,
        "  {:>15} {:>15} {:>15} {:>5}  {:<10} Mounted on",
        "Total", "Used", "Free", "Use%", "Type"
    );
    let mut seen = std::collections::HashSet::new();
    for mount in platform::mounts() {
        let Some(disk) = platform::disk_space(&mount.point) else {
            continue;
        };
        // Virtual file systems (proc, sysfs, cgroup...) have no size.
        if disk.total == 0 || !seen.insert(mount.point.clone()) {
            continue;
        }
        let free = disk.available;
        let used = disk.total.saturating_sub(disk.free);
        let pct = (used * 100).checked_div(used + free).unwrap_or(0);
        let remote = crate::rclone::of(&mount)
            .map(|r| format!("  {}", r.describe()))
            .unwrap_or_default();
        let _ = writeln!(
            out,
            "  {:>15} {:>15} {:>15} {:>4}%  {:<10} {}{remote}",
            group(disk.total),
            group(used),
            group(free),
            pct,
            mount.fstype,
            mount.point.display()
        );
    }
    out
}

/// The SYSTEM and XYLEM sections of the statistics screen (`?`).
pub fn system(pictures: crate::config::Pictures) -> String {
    let s = platform::system();
    let mut out = String::from("SYSTEM\n");
    let mut opt = |k: &str, v: Option<String>| {
        if let Some(v) = v {
            row(&mut out, k, v);
        }
    };
    let env = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
    opt("OS", s.os);
    opt("Kernel", s.kernel);
    opt("Host", s.host);
    opt("User", env("USER").or_else(|| env("USERNAME")));
    let threads = std::thread::available_parallelism().map_or(0, |n| n.get());
    let cpu = match s.cpu {
        Some(model) => format!("{model}, {threads} threads"),
        None => format!("{threads} threads"),
    };
    opt("CPU", Some(format!("{cpu} ({})", std::env::consts::ARCH)));
    opt("Uptime", s.uptime.map(uptime));
    opt(
        "Load average",
        s.load
            .map(|l| format!("{:.2}  {:.2}  {:.2}", l[0], l[1], l[2])),
    );
    opt("Memory", s.memory.map(|m| memory(m, "available")));
    opt("Swap", s.swap.map(|m| memory(m, "free")));
    opt("Shell", env("SHELL").or_else(|| env("COMSPEC")));
    opt("Terminal", env("TERM_PROGRAM").or_else(|| env("TERM")));
    opt("Pictures", Some(crate::graphics::describe(pictures)));

    out.push_str("\nNETWORK\n");
    network(&mut out, &platform::network());

    out.push_str("\nXYLEM\n");
    let mut opt = |k: &str, v: Option<String>| {
        if let Some(v) = v {
            row(&mut out, k, v);
        }
    };
    opt("Version", Some(env!("CARGO_PKG_VERSION").into()));
    opt("Process", Some(format!("PID {}", std::process::id())));
    opt(
        "Memory",
        s.xt_memory.map(|b| format!("{} in use", human(b))),
    );
    opt(
        "Executable",
        std::env::current_exe()
            .ok()
            .map(|p| p.display().to_string()),
    );
    opt(
        "Config",
        crate::config::Config::path().map(|p| {
            let state = if p.exists() { "" } else { " (not created)" };
            format!("{}{state}", p.display())
        }),
    );
    out
}

/// Interfaces with their addresses (one per line), gateway and DNS.
fn network(out: &mut String, net: &platform::Network) {
    if net.interfaces.is_empty() {
        row(out, "Interfaces", "none connected".into());
    }
    for i in &net.interfaces {
        // A long name ("vEthernet (WSL)") gets its own line.
        let mut key = i.name.as_str();
        if key.chars().count() > 13 {
            row(out, key, String::new());
            key = "";
        }
        for (ip, prefix) in &i.addrs {
            row(out, key, format!("{ip}/{prefix}"));
            key = "";
        }
    }
    if let Some(gw) = net.gateway {
        row(out, "Gateway", gw.to_string());
    }
    if !net.dns.is_empty() {
        let dns: Vec<String> = net.dns.iter().map(|ip| ip.to_string()).collect();
        row(out, "DNS", dns.join("  "));
    }
}

/// The file system that contains `path`: the deepest mount point containing
/// it (the last one wins when a point is mounted over).
pub fn mount_of(path: &Path) -> Option<platform::Mount> {
    mount_in(&platform::mounts(), path).cloned()
}

/// [`mount_of`] over a list of mounts read before.
pub fn mount_in<'a>(mounts: &'a [platform::Mount], path: &Path) -> Option<&'a platform::Mount> {
    mounts
        .iter()
        .filter(|m| path.starts_with(&m.point))
        .max_by_key(|m| m.point.as_os_str().len())
}

/// The disk of `path`: where its file system is mounted, free and used.
pub fn disk(path: &Path) -> String {
    let Some(d) = platform::disk_space(path) else {
        return String::new();
    };
    let mut out = String::new();
    let mount = mount_of(path);
    let used = d.total.saturating_sub(d.free);
    let pct = (used * 100).checked_div(used + d.available).unwrap_or(0);
    let usage = format!(
        "{} free, {} used of {} ({pct}% used)",
        human(d.available),
        human(used),
        human(d.total)
    );
    match mount {
        Some(m) => {
            let fstype = if m.fstype.is_empty() {
                String::new()
            } else {
                format!(" ({})", m.fstype)
            };
            row(&mut out, "Disk", format!("{}{fstype}", m.point.display()));
            if let Some(remote) = crate::rclone::of(&m) {
                row(&mut out, "Remote", remote.describe());
            }
            row(&mut out, "", usage);
        }
        None => row(&mut out, "Disk", usage),
    }
    out
}

/// "8.0 GiB available of 15.5 GiB (48% used)".
fn memory(m: platform::Memory, free: &str) -> String {
    let used = m.total.saturating_sub(m.available);
    let pct = (used * 100).checked_div(m.total).unwrap_or(0);
    format!(
        "{} {free} of {} ({pct}% used)",
        human(m.available),
        human(m.total)
    )
}

/// "3 days, 4:05" (hours:minutes), like `uptime`.
fn uptime(d: std::time::Duration) -> String {
    let mins = d.as_secs() / 60;
    let (days, h, m) = (mins / 1440, mins / 60 % 24, mins % 60);
    match days {
        0 => format!("{h}:{m:02}"),
        1 => format!("1 day, {h}:{m:02}"),
        _ => format!("{days} days, {h}:{m:02}"),
    }
}

/// Sizes in binary units: "512 bytes", "45.2 MiB", "15.5 GiB".
pub(crate) fn human(n: u64) -> String {
    const UNITS: [&str; 5] = ["KiB", "MiB", "GiB", "TiB", "PiB"];
    if n < 1024 {
        return format!("{n} bytes");
    }
    let mut v = n as f64 / 1024.0;
    let mut unit = 0;
    while v >= 1024.0 && unit < UNITS.len() - 1 {
        v /= 1024.0;
        unit += 1;
    }
    format!("{} {}", crate::config::one_decimal(v), UNITS[unit])
}

/// "1234567" → "1,234,567", in the configured number format (as the rest of
/// Xylem: any separator takes the same room, so the columns still align).
pub fn group(n: u64) -> String {
    crate::config::group_digits(n, crate::config::formats().number.separator())
}

fn time(t: Option<SystemTime>) -> String {
    t.map(|t| {
        DateTime::<Local>::from(t)
            .format(&crate::config::full_time_pattern())
            .to_string()
    })
    .unwrap_or_else(|| "-".into())
}

#[cfg(unix)]
fn user_name(uid: u32) -> String {
    use nix::unistd::{Uid, User};
    match User::from_uid(Uid::from_raw(uid)) {
        Ok(Some(u)) => format!("{} ({uid})", u.name),
        _ => uid.to_string(),
    }
}

#[cfg(unix)]
fn group_name(gid: u32) -> String {
    use nix::unistd::{Gid, Group};
    match Group::from_gid(Gid::from_raw(gid)) {
        Ok(Some(g)) => format!("{} ({gid})", g.name),
        _ => gid.to_string(),
    }
}

#[cfg(unix)]
fn major(dev: u64) -> u64 {
    ((dev >> 32) & 0xffff_f000) | ((dev >> 8) & 0xfff)
}

#[cfg(unix)]
fn minor(dev: u64) -> u64 {
    ((dev >> 12) & 0xffff_ff00) | (dev & 0xff)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_value_of_an_attribute_is_shown_as_text_only_if_it_is_text() {
        assert_eq!(
            attribute_value(b"https://example.org/a.iso"),
            "https://example.org/a.iso"
        );
        // SELinux ends its label with a NUL.
        assert_eq!(
            attribute_value(b"system_u:object_r:etc_t:s0\0"),
            "system_u:object_r:etc_t:s0"
        );
        assert_eq!(attribute_value(b""), "");
        // What would move the cursor or change the direction is not sent.
        assert_eq!(
            attribute_value(b"a\x1b[2Jb"),
            "61 1b 5b 32 4a 62 (6 bytes, not text)"
        );
        assert_eq!(
            attribute_value(&[0xff, 0, 1]),
            "ff 00 01 (3 bytes, not text)"
        );
        let long = attribute_value(&[7; 40]);
        assert!(long.ends_with("07 … (40 bytes, not text)"), "{long}");
        assert_eq!(attribute_text("a\u{202e}b", 10), "a\u{202e}b");
        assert_eq!(attribute_text("abcdef", 3), "abc…");
        assert_eq!(attribute_text("a\nb", 3), "a·b");
    }

    #[cfg(unix)]
    #[test]
    fn file_info_lists_the_extended_attributes_of_the_file_itself() {
        let tmp = crate::testing::tempdir();
        let f = tmp.path().join("a.iso");
        fs::write(&f, "x").unwrap();
        assert!(!path_info(&f).contains("Extended attributes"));
        // Not every file system keeps them: then there is nothing to see.
        if xattr::set(&f, "user.xdg.origin.url", b"https://example.org/a.iso").is_err() {
            return;
        }
        xattr::set(&f, "user.odd", b"\x1b[31m\0\xff").unwrap();
        let text = path_info(&f);
        assert!(text.contains("  Extended attributes\n"), "{text}");
        assert!(
            text.contains("    user.xdg.origin.url = https://example.org/a.iso\n"),
            "{text}"
        );
        assert!(
            text.contains("    user.odd = 1b 5b 33 31 6d 00 ff (7 bytes, not text)\n"),
            "{text}"
        );
        assert!(!text.contains('\x1b'));
        // A link shows its own, which it has none of, not those of the file.
        let link = tmp.path().join("link");
        std::os::unix::fs::symlink(&f, &link).unwrap();
        assert!(!path_info(&link).contains("Extended attributes"));
    }

    #[cfg(unix)]
    #[test]
    fn file_info_has_the_basics() {
        let tmp = crate::testing::tempdir();
        let f = tmp.path().join("a.txt");
        fs::write(&f, "12345").unwrap();
        std::os::unix::fs::symlink("nope", tmp.path().join("broken")).unwrap();
        let text = path_info(&f);
        assert!(text.contains("regular file"));
        assert!(text.contains("5 bytes"));
        assert!(text.contains("Permissions"));
        let link = path_info(&tmp.path().join("broken"));
        assert!(
            link.contains("symbolic link") && link.contains("Points to") && link.contains("broken")
        );
        assert!(path_info(&tmp.path().join("missing")).contains("Cannot read"));
    }

    #[test]
    fn a_text_is_counted_as_wc_counts_it() {
        let of = |t: &str| {
            let c = count_text(t);
            (c.lines, c.words, c.chars, c.longest, c.longest_at)
        };
        assert_eq!(of(""), (0, 0, 0, 0, 0));
        assert_eq!(of("one two\nthree\n"), (2, 3, 14, 7, 1));
        // A last line with no end counts; an empty one does not.
        assert_eq!(of("a\nbb"), (2, 2, 4, 2, 2));
        assert_eq!(of("a\n\n"), (2, 1, 3, 1, 1));
        // CRLF: the return is a character of the file, not of the line.
        assert_eq!(of("ab\r\ncde\r\n"), (2, 2, 9, 3, 2));
        // Characters, not bytes; any white space parts the words; of two
        // lines as long, the first is said.
        assert_eq!(of("ação\u{a0}é\tfim\nação é\n"), (2, 5, 18, 10, 1));
    }

    #[test]
    fn info_counts_the_text_of_a_file_and_no_other() {
        let tmp = crate::testing::tempdir();
        let f = tmp.path().join("a.txt");
        fs::write(&f, "one two\nthree four five\n").unwrap();
        let text = path_info(&f);
        for said in [
            "TEXT",
            "Encoding      UTF-8",
            "Lines         2",
            "Words         5",
            "Characters    24",
            "Longest line  15 characters (line 2)",
        ] {
            assert!(text.contains(said), "{said:?} in {text}");
        }
        // UTF-16 with its mark, which is no character of the text.
        let wide: Vec<u8> = [0xFF, 0xFE]
            .into_iter()
            .chain("olá\n".encode_utf16().flat_map(u16::to_le_bytes))
            .collect();
        fs::write(&f, wide).unwrap();
        let text = path_info(&f);
        assert!(text.contains("Encoding      UTF-16LE"), "{text}");
        assert!(text.contains("Characters    4"), "{text}");
        // Not a binary file, an empty one or a directory.
        fs::write(&f, b"\x7fELF\0\0\0\x01\x02 text\n").unwrap();
        assert!(!path_info(&f).contains("TEXT"));
        fs::write(&f, b"").unwrap();
        assert!(!path_info(&f).contains("TEXT"));
        assert!(!path_info(tmp.path()).contains("TEXT"));
        // One over the limit is said not to be counted, and is not read.
        let big = fs::File::create(&f).unwrap();
        big.set_len(MAX_COUNTED + 1).unwrap();
        let text = path_info(&f);
        assert!(text.contains("not counted: over 32 MiB"), "{text}");
        assert!(!text.contains("Lines"), "{text}");
    }

    #[cfg(unix)]
    #[test]
    fn avail_lists_the_root_file_system() {
        let text = avail();
        assert!(text.lines().any(|l| l.ends_with(" /")), "{text}");
    }

    #[test]
    fn network_rows() {
        let ip = |s: &str| s.parse::<std::net::IpAddr>().unwrap();
        let net = platform::Network {
            interfaces: vec![
                platform::Interface {
                    name: "eth0".into(),
                    addrs: vec![(ip("192.168.0.10"), 24), (ip("2001:db8::10"), 64)],
                },
                platform::Interface {
                    name: "vEthernet (WSL)".into(),
                    addrs: vec![(ip("172.20.0.1"), 20)],
                },
            ],
            gateway: Some(ip("192.168.0.1")),
            dns: vec![ip("192.168.0.1"), ip("8.8.8.8")],
        };
        let mut out = String::new();
        network(&mut out, &net);
        assert_eq!(
            out,
            "  eth0          192.168.0.10/24\n\
             \x20               2001:db8::10/64\n\
             \x20 vEthernet (WSL)\n\
             \x20               172.20.0.1/20\n\
             \x20 Gateway       192.168.0.1\n\
             \x20 DNS           192.168.0.1  8.8.8.8\n"
        );
        let mut out = String::new();
        network(&mut out, &platform::Network::default());
        assert!(out.contains("none connected"));
    }

    #[test]
    fn disk_of_a_directory() {
        let tmp = crate::testing::tempdir();
        let text = disk(tmp.path());
        assert!(text.contains("free,") && text.contains("used of"), "{text}");
    }

    #[test]
    fn helpers() {
        assert_eq!(crate::config::group_digits(1234567, Some(',')), "1,234,567");
        assert_eq!(human(512), "512 bytes");
        assert_eq!(human(1536), "1.5 KiB");
        assert_eq!(human(16 * 1024 * 1024 * 1024), "16.0 GiB");
        let gib = 1024 * 1024 * 1024;
        assert_eq!(
            memory(
                platform::Memory {
                    total: 4 * gib,
                    available: gib
                },
                "available"
            ),
            "1.0 GiB available of 4.0 GiB (75% used)"
        );
        let min = std::time::Duration::from_secs(60);
        assert_eq!(uptime(min * 65), "1:05");
        assert_eq!(uptime(min * (1440 + 3)), "1 day, 0:03");
        assert_eq!(uptime(min * (3 * 1440 + 125)), "3 days, 2:05");
        #[cfg(unix)]
        assert_eq!((major(0x803), minor(0x803)), (8, 3));
    }
}
