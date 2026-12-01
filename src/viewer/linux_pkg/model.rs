//! The model of a package, shared by every format reader.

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
    /// RPM: "RSA/SHA256, key ID 0123456789abcdef".
    pub signature: Option<String>,
    /// RPM: the last 10 entries.
    pub changelog: Vec<String>,
    /// "Reading" lines: what was read and what was not.
    pub reading: Vec<String>,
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
