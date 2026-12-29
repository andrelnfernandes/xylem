//! `xy --chooser-file FILE` (docs/plans/chooser-file.md): Xylem picks files
//! for another program, an editor, a script or the desktop's "open file"
//! dialog, and writes their paths into `FILE`.
//!
//! The names come from outside and the list goes to another program, which
//! splits it into paths: a name must never turn into two lines. Without
//! `--chooser-nul`, a name with a line break is refused before anything is
//! written.

use std::ffi::OsString;
use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// What the command line asked of the chooser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chooser {
    /// Where the chosen paths go.
    pub file: PathBuf,
    /// `--chooser-nul`: each path ends with a NUL, not with a line break.
    pub nul: bool,
    /// `--chooser-one`: one file only, for a program that takes one.
    pub one: bool,
    /// `--chooser-dir`: a folder, not files.
    pub dir: bool,
}

/// The place to open named a file (a file manager's "Open with", or the
/// desktop portal's suggestion to the chooser): its folder and its name,
/// for the cursor to start on it. `None` for a
/// folder, or a name that is not there, which open as they always did. The
/// folder is that of the name given, not of what a link points to: the
/// cursor goes on the link, as it was named.
pub fn start_at(path: &Path) -> Option<(PathBuf, OsString)> {
    if path.is_dir() || std::fs::symlink_metadata(path).is_err() {
        return None;
    }
    let name = path.file_name()?.to_os_string();
    let dir = match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir.to_path_buf(),
        _ => PathBuf::from("."),
    };
    Some((dir, name))
}

/// Why `path` cannot be chosen, or `None` when it can. A relative path
/// would be read against the caller's folder, not the one shown; a line
/// break (`\r` too, which a reader of CRLF lines drops) would split the
/// path in two for a reader of lines.
pub fn refusal(path: &Path, nul: bool) -> Option<String> {
    if !path.is_absolute() {
        return Some(format!("{} is not an absolute path", path.display()));
    }
    let bytes = path.as_os_str().as_encoded_bytes();
    if !nul && bytes.iter().any(|&b| b == b'\n' || b == b'\r') {
        return Some(format!(
            "{} has a line break in its name: use --chooser-nul",
            path.display()
        ));
    }
    None
}

/// The bytes written for `paths`: each one as it is on the disk (no
/// conversion to UTF-8, so the caller opens the same file), ended by a line
/// break, or by a NUL with `nul`. A path [`refusal`] turns down is an error,
/// and nothing is made.
pub fn encode(paths: &[PathBuf], nul: bool) -> io::Result<Vec<u8>> {
    let end = if nul { b'\0' } else { b'\n' };
    let mut out = Vec::new();
    for path in paths {
        if let Some(why) = refusal(path, nul) {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, why));
        }
        out.extend_from_slice(path.as_os_str().as_encoded_bytes());
        out.push(end);
    }
    Ok(out)
}

/// Writes `paths` into `file`. A file that exists is emptied first (the
/// desktop portal and the scripts make it before calling): what a previous
/// choice left must not count as chosen. A new one is readable only by the
/// user. The link `file` may be is followed, since the caller named it, as
/// with `--cwd-file`. Nothing is written when a path is refused.
pub fn write(file: &Path, paths: &[PathBuf], nul: bool) -> io::Result<()> {
    let bytes = encode(paths, nul)?;
    let mut options = OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut out = options.open(file)?;
    out.write_all(&bytes)?;
    out.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// `path` made absolute on every system: on Windows `/a` has no drive
    /// and is relative to the current one, so it gets `C:` in front.
    fn abs(path: &str) -> PathBuf {
        PathBuf::from(if cfg!(windows) {
            format!("C:{path}")
        } else {
            path.to_string()
        })
    }

    /// The bytes [`encode`] writes for `path`.
    fn bytes(path: &Path) -> &[u8] {
        path.as_os_str().as_encoded_bytes()
    }

    #[test]
    fn one_path_per_line_each_ended() {
        let paths = [abs("/a/b.txt"), abs("/c d/e")];
        let joined = |end: u8| [bytes(&paths[0]), &[end], bytes(&paths[1]), &[end]].concat();
        assert_eq!(encode(&paths, false).unwrap(), joined(b'\n'));
        assert_eq!(encode(&paths, true).unwrap(), joined(b'\0'));
        assert_eq!(encode(&[], false).unwrap(), b"");
    }

    #[test]
    fn a_line_break_in_a_name_needs_nul() {
        for name in ["/x/a\nb", "/x/a\rb"] {
            let path = abs(name);
            let why = refusal(&path, false).unwrap();
            assert!(why.contains("--chooser-nul"), "{why}");
            assert!(encode(std::slice::from_ref(&path), false).is_err());
            assert_eq!(refusal(&path, true), None);
            let mut expected = bytes(&path).to_vec();
            expected.push(0);
            assert_eq!(encode(&[path], true).unwrap(), expected);
        }
    }

    #[test]
    fn a_file_as_the_place_starts_in_its_folder() {
        let tmp = crate::testing::tempdir();
        let file = tmp.path().join("a.txt");
        std::fs::write(&file, "a").unwrap();
        assert_eq!(
            start_at(&file),
            Some((tmp.path().to_path_buf(), OsString::from("a.txt")))
        );
        assert_eq!(start_at(tmp.path()), None, "a folder opens as it did");
        assert_eq!(start_at(&tmp.path().join("missing")), None);
        assert_eq!(
            start_at(Path::new("only-a-name")).map(|(d, _)| d),
            None,
            "not there"
        );
    }

    #[test]
    fn a_folder_with_a_dot_at_the_end_is_that_folder() {
        // What the Explorer menu passes for a folder or a drive
        // (packaging/windows/explorer-menu.ps1): `C:\Users\me\.`.
        let tmp = crate::testing::tempdir();
        let dotted = tmp.path().join(".");
        assert_eq!(start_at(&dotted), None, "a folder, not a file");
        assert_eq!(
            dunce::canonicalize(&dotted).unwrap(),
            dunce::canonicalize(tmp.path()).unwrap()
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_link_to_a_file_starts_on_the_link() {
        let tmp = crate::testing::tempdir();
        std::fs::create_dir(tmp.path().join("far")).unwrap();
        std::fs::write(tmp.path().join("far/real"), "a").unwrap();
        let link = tmp.path().join("link");
        std::os::unix::fs::symlink(tmp.path().join("far/real"), &link).unwrap();
        assert_eq!(
            start_at(&link),
            Some((tmp.path().to_path_buf(), OsString::from("link")))
        );
        // A broken link is a name that is there, too.
        let broken = tmp.path().join("broken");
        std::os::unix::fs::symlink(tmp.path().join("none"), &broken).unwrap();
        assert_eq!(start_at(&broken).map(|(_, n)| n), Some("broken".into()));
    }

    #[test]
    fn a_relative_path_is_refused() {
        let why = refusal(Path::new("a/b"), true).unwrap();
        assert!(why.contains("not an absolute path"), "{why}");
    }

    #[cfg(unix)]
    #[test]
    fn a_name_that_is_not_utf8_goes_as_it_is() {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;
        let path = PathBuf::from(OsStr::from_bytes(b"/x/caf\xe9"));
        assert_eq!(encode(&[path], false).unwrap(), b"/x/caf\xe9\n");
    }

    #[test]
    fn an_existing_file_is_emptied_first() {
        let tmp = crate::testing::tempdir();
        let file = tmp.path().join("out");
        std::fs::write(&file, "/old/choice/that/was/longer\n").unwrap();
        let new = abs("/new");
        write(&file, std::slice::from_ref(&new), false).unwrap();
        assert_eq!(std::fs::read(&file).unwrap(), [bytes(&new), b"\n"].concat());
    }

    #[test]
    fn a_refused_path_leaves_the_file_as_it_was() {
        let tmp = crate::testing::tempdir();
        let file = tmp.path().join("out");
        std::fs::write(&file, "before").unwrap();
        let paths = [abs("/good"), abs("/bad\nname")];
        assert!(write(&file, &paths, false).is_err());
        assert_eq!(std::fs::read(&file).unwrap(), b"before");
    }

    #[cfg(unix)]
    #[test]
    fn a_new_file_is_only_for_the_user() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = crate::testing::tempdir();
        let file = tmp.path().join("out");
        write(&file, &[PathBuf::from("/a")], true).unwrap();
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn a_folder_that_does_not_exist_is_an_error() {
        let tmp = crate::testing::tempdir();
        let file = tmp.path().join("missing").join("out");
        assert!(write(&file, &[abs("/a")], false).is_err());
    }

    proptest! {
        /// With NUL, splitting the output at each NUL gives back the paths.
        #[test]
        fn nul_output_splits_back_into_the_paths(
            // No `\` or `:` either: on Windows they would make a name a
            // path of its own, which `join` puts in place of `/r`.
            names in prop::collection::vec("[^\u{0}/\\\\:]{1,12}", 0..6)
        ) {
            let paths: Vec<PathBuf> = names.iter().map(|n| abs("/r").join(n)).collect();
            let out = encode(&paths, true).unwrap();
            let back: Vec<PathBuf> = out
                .split(|&b| b == 0)
                .filter(|part| !part.is_empty())
                .map(|part| PathBuf::from(String::from_utf8(part.to_vec()).unwrap()))
                .collect();
            prop_assert_eq!(back, paths);
        }
    }
}
