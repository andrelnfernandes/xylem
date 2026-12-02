//! The model of a package, shared by every format reader.

use super::limits::{NAMES_BUDGET, OWNER_MAX_LEN, PATH_MAX_LEN};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Deb,
    Rpm,
    Arch,
}

/// Where the file list came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FilesFrom {
    Md5sums,
    RpmHeader,
    Mtree,
    Tar,
    None,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileEntry {
    /// "/usr/bin/x", already escaped (see `escape_bytes`).
    pub path: String,
    /// With the type bits (S_IFDIR etc.) when known.
    pub mode: Option<u32>,
    /// Name, or the uid in decimal when only that exists.
    pub user: Option<String>,
    pub group: Option<String>,
    pub size: Option<u64>,
    /// Target of a symbolic link, escaped.
    pub link: Option<String>,
    pub config: bool,
    /// The original name was not UTF-8.
    pub not_utf8: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Script {
    pub name: String,
    pub interpreter: Option<String>,
    pub body: String,
    pub cut: bool,
}

#[derive(Debug, Clone)]
pub struct Package {
    pub format: Format,
    /// In the order they appear.
    pub summary: Vec<(String, String)>,
    /// "Depends" -> ["libc6 (>= 2.36)", ...]
    pub relations: Vec<(String, Vec<String>)>,
    pub scripts: Vec<Script>,
    /// RPM: trigger names; deb: lines of `triggers`.
    pub triggers: Vec<String>,
    pub files: Vec<FileEntry>,
    pub files_from: FilesFrom,
    /// The data tar was read to its end (only meaningful with
    /// `files_from == Tar`): a partial list cannot tell a file is missing.
    pub tail_complete: bool,
    /// Arch: the .MTREE, kept to compare with the tar.
    pub declared: Option<Vec<FileEntry>>,
    /// Arch: the .MTREE's list was read to its end (it did not stop at a cap
    /// or an error): a partial one cannot tell that a file is not there.
    pub mtree_complete: bool,
    /// RPM: "RSA/SHA256, key ID 0123456789abcdef".
    pub signature: Option<String>,
    /// RPM: the last 10 entries.
    pub changelog: Vec<String>,
    /// "Reading" lines: what was read and what was not.
    pub reading: Vec<String>,
    /// Strong warnings found by the readers themselves (a script that
    /// appears twice, or that is a link).
    pub notices: Vec<String>,
}

impl Package {
    pub fn new(format: Format, files_from: FilesFrom) -> Self {
        Package {
            format,
            summary: Vec::new(),
            relations: Vec::new(),
            scripts: Vec::new(),
            triggers: Vec::new(),
            files: Vec::new(),
            files_from,
            tail_complete: false,
            declared: None,
            mtree_complete: false,
            signature: None,
            changelog: Vec::new(),
            reading: Vec::new(),
            notices: Vec::new(),
        }
    }
}

/// At most `max` bytes of a name, not splitting a UTF-8 character; the flag
/// tells that it was cut.
pub fn cut_name(raw: &[u8], max: usize) -> (&[u8], bool) {
    if raw.len() <= max {
        return (raw, false);
    }
    let head = &raw[..max];
    // The start of the last character: at most 3 continuation bytes back.
    let start = (head.len().saturating_sub(4)..head.len())
        .rev()
        .find(|&i| head[i] & 0xc0 != 0x80)
        .unwrap_or(head.len());
    let incomplete = std::str::from_utf8(&head[start..]).is_err_and(|e| e.error_len().is_none());
    (if incomplete { &head[..start] } else { head }, true)
}

/// `escape` of a name cut to `max` bytes, with "…" when it was cut.
fn cut_text(raw: &[u8], max: usize, escape: fn(&[u8]) -> String) -> String {
    let (head, cut) = cut_name(raw, max);
    let mut out = escape(head);
    if cut {
        out.push('…');
    }
    out
}

/// A path or link target: `escape` of it cut to `PATH_MAX_LEN` bytes.
pub fn long_name(raw: &[u8], escape: fn(&[u8]) -> String) -> String {
    cut_text(raw, PATH_MAX_LEN, escape)
}

/// An owner or group name, escaped and cut to `OWNER_MAX_LEN` bytes.
pub fn owner_name(raw: &[u8]) -> String {
    cut_text(raw, OWNER_MAX_LEN, escape_bytes)
}

/// What is left of `NAMES_BUDGET` for one file list.
pub struct Names {
    left: usize,
}

#[cfg(test)]
thread_local! {
    /// A smaller `NAMES_BUDGET` for the tests of this thread.
    pub static TEST_NAMES_BUDGET: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

impl Default for Names {
    fn default() -> Self {
        #[cfg(test)]
        if let Some(left) = TEST_NAMES_BUDGET.get() {
            return Names { left };
        }
        Names { left: NAMES_BUDGET }
    }
}

impl Names {
    /// Takes the bytes of `f`'s names: false, and nothing taken, when they do
    /// not fit (the list stops there).
    pub fn take(&mut self, f: &FileEntry) -> bool {
        let len = |s: &Option<String>| s.as_ref().map_or(0, String::len);
        let n = f.path.len() + len(&f.link) + len(&f.user) + len(&f.group);
        if n > self.left {
            return false;
        }
        self.left -= n;
        true
    }
}

/// The "Reading" line of a list stopped by `NAMES_BUDGET` after `files`.
pub fn names_cut(files: usize) -> String {
    format!(
        "the file list stops after {files} files: their names pass {} MiB",
        NAMES_BUDGET >> 20
    )
}

/// The strong warning of a script (`script`) or metadata file whose entry is
/// not a regular file, so its bytes are not in the package.
pub fn not_regular(name: &str, link: bool, script: bool) -> String {
    let what = if link { "a link" } else { "not a regular file" };
    let shown = if script { "what runs" } else { "what is read" };
    format!("{name} is {what}: {shown} is not shown")
}

/// The strong warning of a name the package holds more than once.
pub fn repeated(name: &str, times: usize) -> String {
    format!("{name} appears {times} times: the last one is shown")
}

/// Valid UTF-8 passes through; every other byte becomes `\xNN`. Control
/// characters are left alone: the viewer cleans them on screen and the Scan
/// finds them with `scan::hidden_chars`.
pub fn escape_bytes(b: &[u8]) -> String {
    let mut out = String::with_capacity(b.len());
    let mut rest = b;
    loop {
        match std::str::from_utf8(rest) {
            Ok(s) => {
                out.push_str(s);
                return out;
            }
            Err(e) => {
                let (good, bad) = rest.split_at(e.valid_up_to());
                // `good` is valid by construction of `valid_up_to`.
                out.push_str(&String::from_utf8_lossy(good));
                let n = e.error_len().unwrap_or(bad.len()).max(1);
                for byte in &bad[..n] {
                    out.push_str(&format!("\\x{byte:02x}"));
                }
                rest = &bad[n..];
            }
        }
    }
}

/// Drops a leading "./" and "/", empty and "." components, and puts a single
/// "/" in front. The result is escaped like `escape_bytes`.
pub fn package_path(raw: &[u8]) -> String {
    let mut out = String::from("/");
    let mut first = true;
    for part in raw.split(|&c| c == b'/') {
        if part.is_empty() || part == b"." {
            continue;
        }
        if !first {
            out.push('/');
        }
        first = false;
        out.push_str(&escape_bytes(part));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cut_does_not_split_a_character() {
        let mut raw = "a".repeat(PATH_MAX_LEN - 1).into_bytes();
        raw.extend_from_slice("çç".as_bytes());
        let (head, cut) = cut_name(&raw, PATH_MAX_LEN);
        assert!(cut);
        assert_eq!(head.len(), PATH_MAX_LEN - 1);
        // A name at the limit is whole.
        let raw = "a".repeat(PATH_MAX_LEN);
        assert_eq!(
            cut_name(raw.as_bytes(), PATH_MAX_LEN),
            (raw.as_bytes(), false)
        );
    }

    #[test]
    fn escape_keeps_every_byte() {
        assert_eq!(escape_bytes(b"a\xffb"), "a\\xffb");
        assert_eq!(escape_bytes("ção".as_bytes()), "ção");
    }

    #[test]
    fn package_paths_are_absolute_once() {
        assert_eq!(package_path(b"./usr/bin/x"), "/usr/bin/x");
        assert_eq!(package_path(b"usr/bin/x"), "/usr/bin/x");
        assert_eq!(package_path(b"//usr//bin/x"), "/usr/bin/x");
        assert_eq!(package_path(b"./"), "/");
    }

    #[test]
    fn escape_handles_truncated_sequences() {
        assert_eq!(escape_bytes(b"a\xe3\x81"), "a\\xe3\\x81");
        assert_eq!(escape_bytes(b"\xc3\xa7\xff"), "ç\\xff");
        assert_eq!(package_path(b"./a\xffb/c"), "/a\\xffb/c");
    }
}
