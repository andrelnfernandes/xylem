//! Editing a remote file in place: fetching it, rereading it and rewriting it.

use std::fmt;
use std::io;
use std::path::Path;

use super::Remote;

/// The largest file that is edited: it is kept whole in memory, and compared
/// byte by byte.
pub const EDIT_LIMIT: u64 = 1 << 20;

/// A remote file brought over.
#[derive(Debug)]
pub struct Fetched {
    /// Its canonical path on the server, with every link followed.
    pub real: Vec<u8>,
    pub data: Vec<u8>,
}

/// The file is past [`EDIT_LIMIT`].
#[derive(Debug)]
struct TooLarge;

impl fmt::Display for TooLarge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the file is larger than {} bytes", EDIT_LIMIT)
    }
}

impl std::error::Error for TooLarge {}

/// Whether `e` is the refusal of a file past [`EDIT_LIMIT`].
pub fn is_too_large(e: &io::Error) -> bool {
    e.get_ref().is_some_and(|inner| inner.is::<TooLarge>())
}

/// Brings `path`, a path of the window's tree, resolving links on the server
/// so that what is edited and sent back is the file itself.
pub fn fetch(remote: &Remote, path: &Path) -> io::Result<Fetched> {
    let real = remote.sftp().realpath(&remote.remote_path(path))?;
    if !remote.sftp().lstat(&real)?.is_file() {
        return Err(io::Error::other("not a regular file"));
    }
    let data = read_real(remote, &real)?;
    if data.len() as u64 > EDIT_LIMIT {
        return Err(io::Error::other(TooLarge));
    }
    Ok(Fetched { real, data })
}

/// What is in the file at `real`, up to `EDIT_LIMIT + 1` bytes (one past the
/// limit tells the caller it grew, and no server can make this read more).
pub fn read_real(remote: &Remote, real: &[u8]) -> io::Result<Vec<u8>> {
    let handle = remote.sftp().open(real)?;
    let mut data = Vec::new();
    let read = loop {
        let want = (EDIT_LIMIT + 1 - data.len() as u64).min(u64::from(super::sftp::READ_CHUNK));
        if want == 0 {
            break Ok(());
        }
        match remote.sftp().read(&handle, data.len() as u64, want as u32) {
            Ok(chunk) if chunk.is_empty() => break Ok(()),
            Ok(chunk) => data.extend(chunk.into_iter().take(want as usize)),
            Err(e) => break Err(e),
        }
    };
    let closed = remote.sftp().close_file(&handle);
    read.and(closed)?;
    Ok(data)
}

/// Replaces the content of the existing file at `real` with `data`, keeping
/// the file itself (owner, mode, label, links), then reads it back to check
/// that the server has exactly those bytes.
pub fn rewrite(remote: &Remote, real: &[u8], data: &[u8]) -> io::Result<()> {
    // Nothing past the limit reaches the server, not even a truncation.
    if data.len() as u64 > EDIT_LIMIT {
        return Err(io::Error::other(TooLarge));
    }
    if !remote.sftp().lstat(real)?.is_file() {
        return Err(io::Error::other("not a regular file"));
    }
    let handle = remote.sftp().open_rewrite(real)?;
    let written = remote.sftp().write_all(&handle, 0, data);
    let closed = remote.sftp().close_file(&handle);
    written.and(closed)?;
    if read_real(remote, real)? != data {
        return Err(io::Error::other(
            "the server has other bytes than those sent",
        ));
    }
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::remote::for_tests;
    use std::os::unix::fs::{MetadataExt, PermissionsExt, symlink};

    #[test]
    fn fetch_follows_a_link_to_its_file() {
        let tmp = crate::testing::tempdir();
        std::fs::create_dir(tmp.path().join("sites-available")).unwrap();
        std::fs::create_dir(tmp.path().join("sites-enabled")).unwrap();
        std::fs::write(tmp.path().join("sites-available/x"), "a\n").unwrap();
        symlink("../sites-available/x", tmp.path().join("sites-enabled/x")).unwrap();
        let Some(remote) = for_tests(tmp.path()) else {
            return;
        };
        let got = fetch(&remote, &remote.root.join("sites-enabled/x")).unwrap();
        assert_eq!(got.data, b"a\n");
        assert!(got.real.ends_with(b"/sites-available/x"));
    }

    #[test]
    fn fetch_refuses_a_dangling_link_and_a_directory() {
        let tmp = crate::testing::tempdir();
        std::fs::create_dir(tmp.path().join("dir")).unwrap();
        symlink("nowhere", tmp.path().join("dangling")).unwrap();
        let Some(remote) = for_tests(tmp.path()) else {
            return;
        };
        for name in ["dangling", "dir"] {
            let e = fetch(&remote, &remote.root.join(name)).unwrap_err();
            assert!(!is_too_large(&e), "{name}: {e}");
        }
    }

    #[test]
    fn fetch_refuses_over_the_limit() {
        let tmp = crate::testing::tempdir();
        std::fs::write(tmp.path().join("big"), vec![b'x'; EDIT_LIMIT as usize + 1]).unwrap();
        std::fs::write(tmp.path().join("ok"), vec![b'x'; EDIT_LIMIT as usize]).unwrap();
        let Some(remote) = for_tests(tmp.path()) else {
            return;
        };
        let e = fetch(&remote, &remote.root.join("big")).unwrap_err();
        assert!(is_too_large(&e), "{e}");
        let ok = fetch(&remote, &remote.root.join("ok")).unwrap();
        assert_eq!(ok.data.len() as u64, EDIT_LIMIT);
    }

    #[test]
    fn rewrite_keeps_the_file_itself() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("f");
        std::fs::write(&path, "one\ntwo\nthree\n").unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600)).unwrap();
        let ino = std::fs::metadata(&path).unwrap().ino();
        let Some(remote) = for_tests(tmp.path()) else {
            return;
        };
        let got = fetch(&remote, &remote.root.join("f")).unwrap();
        rewrite(&remote, &got.real, b"one\n").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"one\n");
        let meta = std::fs::metadata(&path).unwrap();
        assert_eq!(meta.permissions().mode() & 0o7777, 0o600);
        assert_eq!(meta.ino(), ino);
    }

    #[test]
    fn rewrite_through_a_link_keeps_the_link() {
        let tmp = crate::testing::tempdir();
        std::fs::write(tmp.path().join("target"), "old\n").unwrap();
        symlink("target", tmp.path().join("link")).unwrap();
        let Some(remote) = for_tests(tmp.path()) else {
            return;
        };
        let got = fetch(&remote, &remote.root.join("link")).unwrap();
        rewrite(&remote, &got.real, b"new\n").unwrap();
        let meta = std::fs::symlink_metadata(tmp.path().join("link")).unwrap();
        assert!(meta.is_symlink());
        assert_eq!(std::fs::read(tmp.path().join("target")).unwrap(), b"new\n");
    }

    #[test]
    fn rewrite_never_creates_a_file() {
        let tmp = crate::testing::tempdir();
        let Some(remote) = for_tests(tmp.path()) else {
            return;
        };
        let real = remote.remote_path(&remote.root.join("missing"));
        assert!(rewrite(&remote, &real, b"x").is_err());
        assert!(!tmp.path().join("missing").exists());
    }

    #[test]
    fn rewrite_refuses_over_the_limit_before_opening() {
        let tmp = crate::testing::tempdir();
        std::fs::write(tmp.path().join("f"), "old\n").unwrap();
        let Some(remote) = for_tests(tmp.path()) else {
            return;
        };
        let real = remote.remote_path(&remote.root.join("f"));
        let big = vec![b'x'; EDIT_LIMIT as usize + 1];
        let e = rewrite(&remote, &real, &big).unwrap_err();
        assert!(is_too_large(&e), "{e}");
        assert_eq!(std::fs::read(tmp.path().join("f")).unwrap(), b"old\n");
    }

    #[test]
    fn read_real_stops_past_the_limit() {
        let tmp = crate::testing::tempdir();
        std::fs::write(tmp.path().join("big"), vec![b'x'; EDIT_LIMIT as usize + 10]).unwrap();
        let Some(remote) = for_tests(tmp.path()) else {
            return;
        };
        let real = remote.remote_path(&remote.root.join("big"));
        assert_eq!(
            read_real(&remote, &real).unwrap().len() as u64,
            EDIT_LIMIT + 1
        );
    }

    #[test]
    fn alive_until_killed() {
        let tmp = crate::testing::tempdir();
        let Some(remote) = for_tests(tmp.path()) else {
            return;
        };
        assert!(remote.alive());
        remote.kill_for_tests();
        assert!(!remote.alive());
    }
}
