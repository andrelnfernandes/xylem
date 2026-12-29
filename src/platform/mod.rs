//! What depends on the operating system: permissions, file identity,
//! disk space, mounted file systems, the machine (statistics screen) and
//! where configuration, state and temporary files live.
//!
//! Each system has its own module with the same functions; the rest of Xylem
//! only calls `platform::...`.

use std::net::IpAddr;
use std::path::PathBuf;
use std::time::Duration;

#[cfg(unix)]
mod unix;
#[cfg(unix)]
pub use unix::*;

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::*;

/// Space on a file system, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiskSpace {
    pub total: u64,
    /// Free, including what is reserved for the superuser.
    pub free: u64,
    /// Free for the current user.
    pub available: u64,
}

/// A mounted file system (Linux) or a drive (Windows).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mount {
    /// What is mounted: the device, or what a network or FUSE file system
    /// serves (for rclone, the remote: `gdrive:`). Empty on Windows.
    pub source: String,
    pub point: PathBuf,
    pub fstype: String,
}

impl Mount {
    /// Each read here goes through a network, slow enough to hold the screen:
    /// a cloud folder (rclone), an SMB, SSH or WebDAV share. Under WSL, `9p` and
    /// `drvfs` also serve the Windows drives (`C:\`, fast); only a UNC source
    /// (`\\server\share`) is a share. NFS is left out on purpose: it is often
    /// `$HOME`, on a LAN, and reading it in the background would turn off the
    /// automatic Git status there.
    pub fn reads_slowly(&self) -> bool {
        match self.fstype.as_str() {
            "9p" | "drvfs" => self.source.starts_with(r"\\"),
            "fuse.rclone" | "cifs" | "smb3" | "smbfs" | "fuse.sshfs" | "davfs" => true,
            _ => false,
        }
    }
}

/// Physical memory or swap, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Memory {
    pub total: u64,
    /// What can still be used without swapping out (Linux `MemAvailable`).
    pub available: u64,
}

/// The machine and Xylem's process, for the statistics screen (`?`). What the
/// system does not tell stays `None`.
#[derive(Debug, Default, Clone)]
pub struct System {
    /// Distribution or edition: "Ubuntu 24.04.1 LTS", "Windows 11 Pro 23H2".
    pub os: Option<String>,
    /// "Linux 6.8.0-45-generic", "Windows NT build 22631.4317".
    pub kernel: Option<String>,
    pub host: Option<String>,
    pub cpu: Option<String>,
    pub uptime: Option<Duration>,
    /// Load average over 1, 5 and 15 minutes (Unix).
    pub load: Option<[f64; 3]>,
    pub memory: Option<Memory>,
    pub swap: Option<Memory>,
    /// Memory used by Xylem itself (resident set / working set).
    pub xt_memory: Option<u64>,
}

/// The network: interfaces that are up (without loopback) and their
/// addresses, the default gateway and the DNS servers.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Network {
    pub interfaces: Vec<Interface>,
    pub gateway: Option<IpAddr>,
    pub dns: Vec<IpAddr>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interface {
    pub name: String,
    /// Address and prefix length (the netmask in CIDR notation).
    pub addrs: Vec<(IpAddr, u8)>,
}

impl Network {
    /// Adds an address to its interface, leaving out the loopback and the
    /// IPv6 link-local addresses (fe80::/10, present on every interface).
    fn add(&mut self, name: &str, ip: IpAddr, prefix: u8) {
        let link_local = matches!(ip, IpAddr::V6(v6) if v6.segments()[0] & 0xffc0 == 0xfe80);
        if ip.is_loopback() || ip.is_unspecified() || link_local {
            return;
        }
        match self.interfaces.iter_mut().find(|i| i.name == name) {
            Some(i) => i.addrs.push((ip, prefix)),
            None => self.interfaces.push(Interface {
                name: name.to_string(),
                addrs: vec![(ip, prefix)],
            }),
        }
    }
}

/// Name of Xylem's folders (configuration, state, temporary files).
const DIR_NAME: &str = "xylem";

/// Name of the folders before Xylem was called Xylem: see
/// [`migrate_from_xt`].
const OLD_DIR_NAME: &str = "xt";

/// Directory of Xylem's configuration (`config.toml`).
pub fn config_dir() -> Option<PathBuf> {
    Some(config_base()?.join(DIR_NAME))
}

/// Directory of the state kept between runs (history).
pub fn state_dir() -> Option<PathBuf> {
    Some(state_base()?.join(DIR_NAME))
}

/// Xylem used to be called xt: moves xt's configuration and state (and the
/// built-in terminal's fish history) to Xylem's names, when the old one
/// exists and the new one doesn't. Each pair has the same parent, so it is
/// a plain rename. Returns what was moved, `(from, to)`.
pub fn migrate_from_xt() -> Vec<(PathBuf, PathBuf)> {
    let mut pairs = Vec::new();
    for base in [config_base(), state_base()].into_iter().flatten() {
        pairs.push((base.join(OLD_DIR_NAME), base.join(DIR_NAME)));
    }
    if let Some(fish) = fish_data_dir() {
        pairs.push((fish.join("xt_history"), fish.join("xylem_history")));
    }
    move_missing(pairs)
}

/// Renames each `(old, new)` whose `old` exists and `new` doesn't.
fn move_missing(pairs: Vec<(PathBuf, PathBuf)>) -> Vec<(PathBuf, PathBuf)> {
    pairs
        .into_iter()
        .filter(|(old, new)| old.exists() && !new.exists() && std::fs::rename(old, new).is_ok())
        .collect()
}

/// Directory of Xylem's temporary files (`$XDG_CACHE_HOME/xylem`,
/// `~/.cache/xylem`; `%LOCALAPPDATA%\xylem\cache` on Windows). Inside the
/// user's own space, never in the shared `/tmp`.
pub fn cache_dir() -> Option<PathBuf> {
    cache_base()
}

/// A folder of this run of Xylem inside `cache_dir`, readable only by the user
/// and removed on exit (by `main`): files extracted from ZIP/TAR, the
/// built-in terminal's script. Created if missing.
pub fn run_dir() -> std::io::Result<PathBuf> {
    let base = cache_dir().ok_or_else(|| std::io::Error::other("no home directory"))?;
    let dir = run_dir_path(&base);
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(&dir)?;
    Ok(dir)
}

/// Where `run_dir` is, without creating it (to remove it on exit).
pub fn run_dir_path(base: &std::path::Path) -> PathBuf {
    base.join(format!("run-{}", std::process::id()))
}

/// The most folders of other runs one start removes: a start is not held
/// by a cache with thousands of them, and the next start goes on.
const MAX_STALE_RUNS: usize = 256;

/// Removes from `base` the `run-<pid>` folders of runs that ended without
/// removing theirs (killed, or the terminal closed): those whose process no
/// longer exists. How many were removed.
///
/// A folder is left alone when its process is alive, even if the number now
/// belongs to another program, when it is this run's, when its name is not
/// `run-` and digits, and when it is a link (which is not followed). Where
/// nothing here says whether a process is alive (Windows), none is removed.
pub fn remove_stale_run_dirs(base: &std::path::Path) -> usize {
    let Ok(entries) = std::fs::read_dir(base) else {
        return 0;
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        if removed == MAX_STALE_RUNS {
            break;
        }
        let name = entry.file_name();
        let Some(pid) = name
            .to_str()
            .and_then(|name| name.strip_prefix("run-"))
            .filter(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|digits| digits.parse::<u32>().ok())
        else {
            continue;
        };
        // `file_type` does not follow a link.
        let is_dir = entry.file_type().is_ok_and(|kind| kind.is_dir());
        if !is_dir || pid == std::process::id() || process_exists(pid) != Some(false) {
            continue;
        }
        if std::fs::remove_dir_all(entry.path()).is_ok() {
            removed += 1;
        }
    }
    removed
}

/// Whether a process of this number exists, of whatever program and user;
/// `None` where this cannot be told.
#[cfg(unix)]
fn process_exists(pid: u32) -> Option<bool> {
    use nix::errno::Errno;
    // 0 and the negative numbers name groups of processes, not one.
    let pid = i32::try_from(pid).ok().filter(|pid| *pid > 0)?;
    // The null signal: only the check that it could be sent.
    match nix::sys::signal::kill(nix::unistd::Pid::from_raw(pid), None) {
        Ok(()) | Err(Errno::EPERM) => Some(true),
        Err(Errno::ESRCH) => Some(false),
        Err(_) => None,
    }
}

#[cfg(not(unix))]
fn process_exists(_pid: u32) -> Option<bool> {
    None
}

/// Octal permissions as typed, e.g. "644" or "0755": what a Unix machine
/// takes, here or remote.
pub fn parse_octal_mode(text: &str) -> Result<u32, String> {
    let text = text.trim();
    let valid = (3..=4).contains(&text.len()) && text.chars().all(|c| ('0'..='7').contains(&c));
    if !valid {
        return Err("Permissions must be 3 or 4 octal digits, e.g. 644".into());
    }
    u32::from_str_radix(text, 8).map_err(|e| e.to_string())
}

/// Permissions as `chmod` takes them: octal (`644`), or symbolic clauses
/// separated by commas (`u+x`, `go-w`, `a=r`, `g=u`, `+X`), worked out from
/// `current`, the `st_mode` of the file (its type bits say whether it is a
/// directory, for `X`). Gives the twelve permission bits.
///
/// A clause with nobody named (`+x`) is for everybody, less the bits of
/// `umask`, as in `chmod`. With `umask` unknown (a file of another machine)
/// such a clause is refused: guessing could open a file to everybody.
pub fn parse_chmod(text: &str, current: u32, umask: Option<u32>) -> Result<u32, String> {
    let text = text.trim();
    if text.chars().all(|c| c.is_ascii_digit()) {
        return parse_octal_mode(text);
    }
    const USER: u32 = 0o4700;
    const GROUP: u32 = 0o2070;
    const OTHER: u32 = 0o1007;
    let wrong = || format!("Permissions are octal (644) or as in chmod (u+x,go-w): {text}");
    let is_dir = current & 0o170000 == 0o040000;
    let mut mode = current & 0o7777;
    for clause in text.split(',') {
        let ops = clause.find(['+', '-', '=']).ok_or_else(wrong)?;
        let (who, mut rest) = clause.split_at(ops);
        let mut affected = 0;
        for c in who.chars() {
            affected |= match c {
                'u' => USER,
                'g' => GROUP,
                'o' => OTHER,
                'a' => USER | GROUP | OTHER,
                _ => return Err(wrong()),
            };
        }
        // Nobody named: everybody, and the umask holds its bits back.
        let held = if who.is_empty() {
            affected = USER | GROUP | OTHER;
            umask.ok_or_else(|| format!("Say whose permissions, as in u+x or a+x: {clause}"))?
                & 0o777
        } else {
            0
        };
        while !rest.is_empty() {
            let op = rest.as_bytes()[0];
            rest = &rest[1..];
            let end = rest.find(['+', '-', '=']).unwrap_or(rest.len());
            let (perms, after) = rest.split_at(end);
            rest = after;
            // What is asked, as bits of the three of them at once.
            let mut value = 0;
            match perms {
                // The bits somebody has now, given to those named.
                "u" | "g" | "o" => {
                    let shift = match perms {
                        "u" => 6,
                        "g" => 3,
                        _ => 0,
                    };
                    let bits = (mode >> shift) & 0o7;
                    value = bits << 6 | bits << 3 | bits;
                }
                _ => {
                    for c in perms.chars() {
                        value |= match c {
                            'r' => 0o444,
                            'w' => 0o222,
                            'x' => 0o111,
                            // Somebody can run it, as the mode is by now
                            // (`a-x+X` gives nothing back, as in GNU chmod).
                            'X' if is_dir || mode & 0o111 != 0 => 0o111,
                            'X' => 0,
                            's' => 0o6000,
                            't' => 0o1000,
                            _ => return Err(wrong()),
                        };
                    }
                }
            }
            let value = value & affected & !held;
            match op {
                b'+' => mode |= value,
                b'-' => mode &= !value,
                _ => {
                    // A directory keeps its set-id bits unless they are
                    // named, as in GNU chmod: clearing them by accident
                    // changes who owns what is created inside.
                    let kept = if is_dir { 0o6000 & !value } else { 0 };
                    mode = (mode & !(affected & !kept)) | value;
                }
            }
        }
    }
    Ok(mode)
}

/// Starting text of a permissions prompt: `644`.
pub fn octal_mode_text(mode: u32) -> String {
    format!("{:03o}", mode & 0o7777)
}

/// Hidden temporary file next to `dst` (so the final rename is atomic),
/// named after this run.
pub fn tmp_path(dst: &std::path::Path) -> PathBuf {
    let name = dst.file_name().unwrap_or_default().to_string_lossy();
    dst.with_file_name(format!(".{name}.xy-{}.tmp", std::process::id()))
}

/// Creates `tmp_path(dst)` for writing, never opening what is already
/// there: in a shared folder someone else could have put a link with that
/// name, pointing to one of the user's files. Whatever is there is removed
/// (a link, not its target) and the creation tried once more.
pub fn create_tmp(dst: &std::path::Path) -> std::io::Result<(std::fs::File, PathBuf)> {
    let tmp = tmp_path(dst);
    let create = || {
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
    };
    let file = match create() {
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            std::fs::remove_file(&tmp)?;
            create()?
        }
        other => other?,
    };
    Ok((file, tmp))
}

fn env_dir(name: &str) -> Option<PathBuf> {
    std::env::var_os(name)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

/// Moves a file or directory to the system trash (FreeDesktop Trash on Linux,
/// Recycle Bin on Windows). In tests, to a trash of the test's own.
pub fn trash_file(path: &std::path::Path) -> std::io::Result<()> {
    #[cfg(test)]
    {
        test_trash::trash_file(path)
    }
    #[cfg(not(test))]
    system_trash_file(path)
}

/// `dunce::canonicalize`, also without the `\\?\` prefix on a path too long
/// for the plain form (`plain_path`): what people read and type.
pub fn canonicalize(path: impl AsRef<std::path::Path>) -> std::io::Result<std::path::PathBuf> {
    dunce::canonicalize(path).map(plain_path)
}

/// `\\?\C:\a` → `C:\a` and `\\?\UNC\srv\share\a` → `\\srv\share\a`, on Windows.
/// `dunce` keeps the verbatim form for a path of `MAX_PATH` or more; Rust's
/// standard library adds it back by itself when it hands a long path to
/// Windows, so the plain form still opens. Kept when the prefix is needed
/// for another reason: a name ending in a dot or a space, or a device name
/// (`CON`, `NUL`, `COM1`...), would mean another file without it.
pub fn plain_path(path: std::path::PathBuf) -> std::path::PathBuf {
    if !cfg!(windows) {
        return path;
    }
    match path.to_str().and_then(plain_text) {
        Some(plain) => std::path::PathBuf::from(plain),
        None => path,
    }
}

/// `plain_path` on text: `None` when it is not a verbatim path that can go
/// without its prefix.
fn plain_text(text: &str) -> Option<String> {
    let (plain, rest) = if let Some(rest) = text.strip_prefix("\\\\?\\UNC\\") {
        (format!("\\\\{rest}"), rest)
    } else {
        let rest = text.strip_prefix("\\\\?\\")?;
        let drive = rest.as_bytes();
        if !(drive.len() >= 2 && drive[0].is_ascii_alphabetic() && drive[1] == b':')
            || drive.get(2).is_some_and(|&b| b != b'\\')
        {
            return None;
        }
        (rest.to_string(), &rest[2..])
    };
    let ordinary = |name: &str| {
        let stem = name.split('.').next().unwrap_or("").to_ascii_uppercase();
        let device = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
            || ((stem.starts_with("COM") || stem.starts_with("LPT"))
                && stem.len() == 4
                && stem.as_bytes()[3].is_ascii_digit());
        !name.is_empty()
            && name != "."
            && name != ".."
            && !name.ends_with('.')
            && !name.ends_with(' ')
            && !name.contains('/')
            && !device
    };
    rest.split('\\')
        .filter(|n| !n.is_empty())
        .all(ordinary)
        .then_some(plain)
}

/// The undoing of `plain_path`, for a Win32 call that is handed a path
/// directly, as UTF-16 without the final zero: `C:\a` → `\\?\C:\a` and
/// `\\srv\share\a` → `\\?\UNC\srv\share\a`, when the path is too long for
/// the plain form. Rust's standard library does this for its own calls;
/// GetNamedSecurityInfoW and the like fail on such a path without it.
/// `full` must already be absolute and normalized (GetFullPathNameW): the
/// prefix turns off Windows' own clean-up of `.`, `..` and `/`. Short
/// paths, paths that already have a prefix and relative ones stay as they
/// are. 248 is where std starts adding it: `MAX_PATH` less room for the 8.3
/// name a directory must leave for its files.
#[cfg(any(windows, test))]
fn verbatim_wide(full: &[u16]) -> Vec<u16> {
    let back = u16::from(b'\\');
    let unit = |i: usize| full.get(i).copied();
    if full.len() < 248 {
        return full.to_vec();
    }
    let drive = unit(0).is_some_and(|c| c < 128 && (c as u8).is_ascii_alphabetic())
        && unit(1) == Some(u16::from(b':'))
        && unit(2) == Some(back);
    let unc = unit(0) == Some(back) && unit(1) == Some(back);
    let prefixed = unc
        && matches!(unit(2), Some(c) if c == u16::from(b'?') || c == u16::from(b'.'))
        && unit(3) == Some(back);
    let head: &str = if drive {
        "\\\\?\\"
    } else if unc && !prefixed {
        "\\\\?\\UNC"
    } else {
        return full.to_vec();
    };
    // For UNC the path's own `\\` loses one backslash: `\\?\UNC` + `\srv...`.
    let rest = if drive { full } else { &full[1..] };
    head.encode_utf16().chain(rest.iter().copied()).collect()
}

/// Whether the system trash would lose where `path` came from. The Windows
/// Recycle Bin keeps no original place for a path of `MAX_PATH` (260)
/// characters or more: the item stays there, and neither Oops nor Explorer
/// can put it back. Explorer does not say so; Xylem does, before.
pub fn trash_forgets_place(path: &std::path::Path) -> bool {
    cfg!(windows) && too_long_for_recycle_bin(path)
}

/// 260 UTF-16 units or more, as Windows counts a path.
fn too_long_for_recycle_bin(path: &std::path::Path) -> bool {
    path.to_string_lossy().encode_utf16().count() >= 260
}

/// The warning a trash question carries when some of `paths` would lose
/// their place in the trash (`trash_forgets_place`), or `None`.
pub fn trash_warning<'a>(paths: impl IntoIterator<Item = &'a std::path::Path>) -> Option<String> {
    let long = paths.into_iter().filter(|p| trash_forgets_place(p)).count();
    trash_warning_for(long)
}

fn trash_warning_for(long: usize) -> Option<String> {
    match long {
        0 => None,
        1 => Some(
            " The path has 260 characters or more: the Recycle Bin keeps it but \
             cannot put it back, nor can Oops."
                .into(),
        ),
        n => Some(format!(
            " {n} paths have 260 characters or more: the Recycle Bin keeps them but \
             cannot put them back, nor can Oops."
        )),
    }
}

/// Returns the most recently deleted item from the trash, if any.
pub fn latest_trash_item() -> Result<Option<TrashEntry>, String> {
    #[cfg(test)]
    {
        Ok(test_trash::latest_item())
    }
    #[cfg(not(test))]
    system_latest_trash_item()
}

/// Restores the trash items corresponding to the specified original paths.
pub fn restore_trash_paths(paths: &[PathBuf]) -> Result<usize, String> {
    #[cfg(test)]
    {
        test_trash::restore_paths(paths)
    }
    #[cfg(not(test))]
    system_restore_trash_paths(paths)
}

fn system_trash_file(path: &std::path::Path) -> std::io::Result<()> {
    #[cfg(all(
        unix,
        not(target_os = "macos"),
        not(target_os = "ios"),
        not(target_os = "android")
    ))]
    {
        // Try `gio trash` first if available, which immediately notifies GVFS / desktop
        // environments (GNOME, XFCE, MATE, Cinnamon) via D-Bus that the trash has changed.
        if let Ok(status) = std::process::Command::new("gio")
            .arg("trash")
            .arg(path)
            // Its error messages would land on top of the interface.
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            && status.success()
        {
            return Ok(());
        }
    }
    trash::delete(path).map_err(|e| std::io::Error::other(e.to_string()))
}

/// An item in the trash that can be restored.
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct TrashEntry {
    pub name: String,
    pub original_path: PathBuf,
    pub time_deleted: i64,
}

fn system_latest_trash_item() -> Result<Option<TrashEntry>, String> {
    #[cfg(any(
        target_os = "windows",
        all(
            unix,
            not(target_os = "macos"),
            not(target_os = "ios"),
            not(target_os = "android")
        )
    ))]
    {
        let mut items = trash::os_limited::list().map_err(|e| e.to_string())?;
        if items.is_empty() {
            return Ok(None);
        }
        items.sort_by_key(|i| std::cmp::Reverse(i.time_deleted));
        let item = &items[0];
        Ok(Some(TrashEntry {
            name: item.name.to_string_lossy().into_owned(),
            original_path: item.original_path(),
            time_deleted: item.time_deleted,
        }))
    }
    #[cfg(not(any(
        target_os = "windows",
        all(
            unix,
            not(target_os = "macos"),
            not(target_os = "ios"),
            not(target_os = "android")
        )
    )))]
    {
        Err("Trash restore is not supported on this platform".into())
    }
}

fn system_restore_trash_paths(paths: &[PathBuf]) -> Result<usize, String> {
    #[cfg(any(
        target_os = "windows",
        all(
            unix,
            not(target_os = "macos"),
            not(target_os = "ios"),
            not(target_os = "android")
        )
    ))]
    {
        let all_items = trash::os_limited::list().map_err(|e| e.to_string())?;
        let mut to_restore = Vec::new();
        for path in paths {
            let mut matching: Vec<_> = all_items
                .iter()
                .filter(|item| item.original_path() == *path)
                .cloned()
                .collect();
            matching.sort_by_key(|item| std::cmp::Reverse(item.time_deleted));
            if let Some(item) = matching.into_iter().next() {
                to_restore.push(item);
            }
        }
        if to_restore.is_empty() {
            return Err("No matching files found in trash".into());
        }
        let count = to_restore.len();
        trash::os_limited::restore_all(to_restore).map_err(|e| e.to_string())?;
        Ok(count)
    }
    #[cfg(not(any(
        target_os = "windows",
        all(
            unix,
            not(target_os = "macos"),
            not(target_os = "ios"),
            not(target_os = "android")
        )
    )))]
    {
        let _ = paths;
        Err("Trash restore is not supported on this platform".into())
    }
}

/// In tests the user's trash is left alone: trashed items move to a
/// temporary folder of the test (its thread), which remembers where they
/// came from.
#[cfg(test)]
mod test_trash {
    use std::cell::RefCell;
    use std::fs;
    use std::path::{Path, PathBuf};

    use super::TrashEntry;

    struct Trash {
        dir: tempfile::TempDir,
        /// (original path, where it is now), oldest first.
        items: Vec<(PathBuf, PathBuf)>,
    }

    thread_local! {
        static TRASH: RefCell<Option<Trash>> = const { RefCell::new(None) };
    }

    pub fn trash_file(path: &Path) -> std::io::Result<()> {
        TRASH.with(|t| {
            let mut t = t.borrow_mut();
            let t = t.get_or_insert_with(|| Trash {
                dir: crate::testing::tempdir(),
                items: Vec::new(),
            });
            let stored = t.dir.path().join(t.items.len().to_string());
            fs::rename(path, &stored)?;
            t.items.push((path.to_path_buf(), stored));
            Ok(())
        })
    }

    pub fn latest_item() -> Option<TrashEntry> {
        TRASH.with(|t| {
            let t = t.borrow();
            let (original, _) = t.as_ref()?.items.last()?;
            Some(TrashEntry {
                name: original.file_name()?.to_string_lossy().into_owned(),
                original_path: original.clone(),
                time_deleted: 0,
            })
        })
    }

    pub fn restore_paths(paths: &[PathBuf]) -> Result<usize, String> {
        TRASH.with(|t| {
            let mut t = t.borrow_mut();
            let mut count = 0;
            if let Some(t) = t.as_mut() {
                for path in paths {
                    if let Some(i) = t.items.iter().rposition(|(o, _)| o == path) {
                        let (original, stored) = t.items.remove(i);
                        fs::rename(stored, original).map_err(|e| e.to_string())?;
                        count += 1;
                    }
                }
            }
            if count == 0 {
                return Err("No matching files found in trash".into());
            }
            Ok(count)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn the_folders_of_runs_that_are_gone_are_removed_and_no_other() {
        let base = tempfile::tempdir().unwrap();
        let at = |name: &str| base.path().join(name);
        // A process that ended: its number is free, at least for a while.
        let mut child = std::process::Command::new("true").spawn().unwrap();
        let gone = child.id();
        child.wait().unwrap();
        let stale = at(&format!("run-{gone}"));
        std::fs::create_dir_all(stale.join("deep")).unwrap();
        std::fs::write(stale.join("deep/stdin"), b"kept by mistake").unwrap();
        // This run's, a live process's (init), other names, a file, a link.
        let own = at(&format!("run-{}", std::process::id()));
        let kept = [
            own,
            at("run-1"),
            at("run-"),
            at("run-12x"),
            at("run-0"),
            at("index"),
        ];
        for dir in &kept {
            std::fs::create_dir(dir).unwrap();
        }
        std::fs::write(at("run-4000000001"), b"a file").unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("mine"), b"not of the cache").unwrap();
        std::os::unix::fs::symlink(outside.path(), at(&format!("run-{}", gone + 1))).ok();

        assert_eq!(remove_stale_run_dirs(base.path()), 1);
        assert!(!stale.exists());
        assert!(kept.iter().all(|dir| dir.is_dir()), "{kept:?}");
        assert!(at("run-4000000001").is_file());
        assert!(outside.path().join("mine").is_file());
        // Nothing left to remove, and no folder at all is no error.
        assert_eq!(remove_stale_run_dirs(base.path()), 0);
        assert_eq!(remove_stale_run_dirs(&at("missing")), 0);
    }

    const FILE: u32 = 0o100000;
    const DIR: u32 = 0o040000;

    #[test]
    fn chmod_takes_octal_and_symbolic_modes() {
        let on = |text: &str, now: u32| parse_chmod(text, now, Some(0o022)).unwrap();
        assert_eq!(on("600", FILE | 0o644), 0o600);
        assert_eq!(on("0755", FILE | 0o644), 0o755);
        assert_eq!(on("u+x", FILE | 0o644), 0o744);
        assert_eq!(on("go-r", FILE | 0o644), 0o600);
        assert_eq!(on("a=r", FILE | 0o755), 0o444);
        assert_eq!(on("u=rwx,go=rx", FILE | 0o600), 0o755);
        assert_eq!(on("u+r-w", FILE | 0o200), 0o400);
        // The bits of another: the group gets what the owner has.
        assert_eq!(on("g=u", FILE | 0o750), 0o770);
        assert_eq!(on("o=g", FILE | 0o750), 0o755);
        // X: a directory, or a file somebody can run already.
        assert_eq!(on("a+X", FILE | 0o644), 0o644);
        assert_eq!(on("a+X", FILE | 0o744), 0o755);
        assert_eq!(on("a+X", DIR | 0o644), 0o755);
        // Set-id and sticky, each for whom it is.
        assert_eq!(on("u+s", FILE | 0o755), 0o4755);
        assert_eq!(on("g+s", DIR | 0o755), 0o2755);
        assert_eq!(on("o+t", DIR | 0o777), 0o1777);
        assert_eq!(on("u+t,o+s", FILE | 0o755), 0o755);
        // A directory keeps its set-id bits under `=` unless they are named.
        assert_eq!(on("g=rx", DIR | 0o2775), 0o2755);
        assert_eq!(on("g=rx", FILE | 0o2775), 0o755);
        // Nobody named: everybody, less what the umask holds back.
        assert_eq!(on("+x", FILE | 0o644), 0o755);
        assert_eq!(on("+w", FILE | 0o444), 0o644);
        assert_eq!(on("=rw", FILE | 0o777), 0o644);
        assert_eq!(on("-w", FILE | 0o666), 0o466);
        assert_eq!(on("a+w", FILE | 0o444), 0o666);
    }

    #[test]
    fn chmod_refuses_what_it_does_not_read() {
        for wrong in [
            "", "u", "u+q", "z+x", "rwx", "u+x,", ",u+x", "64", "888", "u+x 644", "u=7",
        ] {
            assert!(
                parse_chmod(wrong, FILE | 0o644, Some(0o022)).is_err(),
                "{wrong:?}"
            );
        }
        // With the umask not known, a clause has to name somebody.
        let said = parse_chmod("+x", FILE | 0o644, None).unwrap_err();
        assert!(said.contains("Say whose permissions"), "{said}");
        assert_eq!(parse_chmod("a+x", FILE | 0o644, None), Ok(0o755));
        assert_eq!(parse_chmod("644", FILE | 0o755, None), Ok(0o644));
    }

    /// The same answers as the `chmod` of this machine, on a file and on a
    /// directory, under two umasks.
    #[cfg(target_os = "linux")]
    #[test]
    fn chmod_agrees_with_the_chmod_of_the_system() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let clauses = [
            "u+x",
            "go-rwx",
            "a=r",
            "+x",
            "-w",
            "=rw",
            "+X",
            "a+X",
            "g=u",
            "o=g",
            "u=g",
            "u+s",
            "g+s",
            "+t",
            "o+t",
            "u+t",
            "a=",
            "ug=rwx,o=",
            "u+rwx-x",
            "go=u",
            "+s",
            "=",
            "o-t,g-s",
            "a-x+X",
            "u=rwxs,g=rxs,o=rxt",
        ];
        for umask in ["022", "077"] {
            for start in [0o644u32, 0o755, 0o600, 0o000, 0o4755, 0o2775, 0o1777] {
                for dir in [false, true] {
                    for clause in clauses {
                        let path = tmp.path().join("x");
                        if dir {
                            std::fs::create_dir(&path).unwrap();
                        } else {
                            std::fs::write(&path, "").unwrap();
                        }
                        let set = |mode| {
                            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode))
                        };
                        set(start).unwrap();
                        let now = std::fs::metadata(&path).unwrap().permissions().mode();
                        let mask = u32::from_str_radix(umask, 8).unwrap();
                        let ours = parse_chmod(clause, now, Some(mask)).unwrap();
                        let status = std::process::Command::new("sh")
                            .arg("-c")
                            .arg(format!("umask {umask}; chmod -- \"$1\" \"$2\" 2>/dev/null"))
                            .arg("sh")
                            .arg(clause)
                            .arg(&path)
                            .status()
                            .unwrap();
                        let theirs = std::fs::metadata(&path).unwrap().permissions().mode();
                        set(0o700).unwrap();
                        if dir {
                            std::fs::remove_dir(&path).unwrap();
                        } else {
                            std::fs::remove_file(&path).unwrap();
                        }
                        // chmod exits 1 when the umask held something back.
                        let _ = status;
                        assert_eq!(
                            ours,
                            theirs & 0o7777,
                            "{clause} on {start:o}, dir {dir}, umask {umask}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn network_shares_read_slowly_and_local_drives_do_not() {
        let mount = |source: &str, fstype: &str| Mount {
            source: source.into(),
            point: PathBuf::from("/mnt/x"),
            fstype: fstype.into(),
        };
        for (source, fstype) in [
            (r"\\10.51.200.61\html$", "9p"),
            (r"\\server\share", "drvfs"),
            ("//server/share", "cifs"),
            ("//server/share", "smb3"),
            ("gdrive:", "fuse.rclone"),
            ("user@host:/srv", "fuse.sshfs"),
            ("https://dav.example/", "davfs"),
        ] {
            assert!(mount(source, fstype).reads_slowly(), "{source} {fstype}");
        }
        for (source, fstype) in [
            (r"C:\", "9p"),
            (r"D:\", "drvfs"),
            ("drivers", "9p"),
            ("server:/home", "nfs4"),
            ("/dev/sda1", "ext4"),
            ("tmpfs", "tmpfs"),
        ] {
            assert!(!mount(source, fstype).reads_slowly(), "{source} {fstype}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_planted_link_is_replaced_not_followed() {
        let tmp = crate::testing::tempdir();
        let victim = tmp.path().join("victim");
        std::fs::write(&victim, "keep").unwrap();
        let dst = tmp.path().join("out.txt");
        std::os::unix::fs::symlink(&victim, tmp_path(&dst)).unwrap();
        let (mut file, path) = create_tmp(&dst).unwrap();
        std::io::Write::write_all(&mut file, b"new").unwrap();
        assert_eq!(std::fs::read_to_string(&victim).unwrap(), "keep");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "new");
        assert!(!std::fs::symlink_metadata(&path).unwrap().is_symlink());
    }

    #[test]
    fn moves_xt_folders_only_when_new_ones_are_missing() {
        let tmp = crate::testing::tempdir();
        let dir = |name: &str| tmp.path().join(name);
        for name in ["config/xt", "state/xt", "state/xylem"] {
            std::fs::create_dir_all(dir(name)).unwrap();
        }
        std::fs::write(dir("config/xt/config.toml"), "x").unwrap();
        std::fs::write(dir("state/xt/history.toml"), "old").unwrap();
        let pairs = vec![
            (dir("config/xt"), dir("config/xylem")),
            (dir("state/xt"), dir("state/xylem")),
            (dir("fish/xt_history"), dir("fish/xylem_history")),
        ];
        let moved = move_missing(pairs);
        assert_eq!(moved, vec![(dir("config/xt"), dir("config/xylem"))]);
        assert!(dir("config/xylem/config.toml").exists() && !dir("config/xt").exists());
        // Xylem already has its own state: xt's stays where it is.
        assert!(dir("state/xt/history.toml").exists());
    }

    /// Uses the real system trash, so it only runs on request:
    /// `cargo test -- --ignored system_trash_and_restore`.
    #[test]
    #[ignore]
    fn system_trash_and_restore() {
        let tmp = crate::testing::tempdir();
        let file = tmp.path().join("xy-trash-test.txt");
        std::fs::write(&file, "x").unwrap();
        system_trash_file(&file).unwrap();
        assert!(!file.exists());
        let latest = system_latest_trash_item().unwrap().expect("empty trash");
        assert_eq!(latest.original_path, file);
        assert_eq!(
            system_restore_trash_paths(std::slice::from_ref(&file)),
            Ok(1)
        );
        assert!(file.exists());
    }
}

#[cfg(test)]
mod recycle_bin_tests {
    use super::*;

    #[test]
    fn a_long_path_gets_the_prefix_for_a_direct_win32_call() {
        let w = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
        let text = |v: Vec<u16>| String::from_utf16(&v).unwrap();
        let long = "p".repeat(300);
        assert_eq!(
            text(verbatim_wide(&w(&format!("C:\\T\\{long}")))),
            format!("\\\\?\\C:\\T\\{long}")
        );
        assert_eq!(
            text(verbatim_wide(&w(&format!("\\\\srv\\share\\{long}")))),
            format!("\\\\?\\UNC\\srv\\share\\{long}")
        );
        // Already prefixed, short, or not absolute: as it is.
        for kept in [
            format!("\\\\?\\C:\\T\\{long}"),
            format!("\\\\.\\C:\\T\\{long}"),
            format!("\\\\?\\UNC\\srv\\share\\{long}"),
            format!("T\\{long}"),
            format!("C:T\\{long}"),
            "C:\\T\\short.txt".to_string(),
            "\\\\srv\\share\\a".to_string(),
        ] {
            assert_eq!(text(verbatim_wide(&w(&kept))), kept);
        }
        // From 248 units on, as std does.
        let at = |n: usize| format!("C:\\{}", "q".repeat(n - 3));
        assert_eq!(text(verbatim_wide(&w(&at(247)))), at(247));
        assert_eq!(
            text(verbatim_wide(&w(&at(248)))),
            format!("\\\\?\\{}", at(248))
        );
    }

    #[test]
    fn a_long_verbatim_path_loses_its_prefix_when_nothing_needs_it() {
        let long = "p".repeat(300);
        assert_eq!(
            plain_text(&format!("\\\\?\\C:\\T\\{long}")),
            Some(format!("C:\\T\\{long}"))
        );
        assert_eq!(
            plain_text("\\\\?\\UNC\\srv\\share\\a"),
            Some("\\\\srv\\share\\a".into())
        );
        assert_eq!(plain_text("\\\\?\\C:\\"), Some("C:\\".into()));
        // The prefix is needed: without it these are other files.
        assert_eq!(plain_text("\\\\?\\C:\\T\\name."), None);
        assert_eq!(plain_text("\\\\?\\C:\\T\\name "), None);
        assert_eq!(plain_text("\\\\?\\C:\\T\\con.txt"), None);
        assert_eq!(plain_text("\\\\?\\C:\\T\\COM1"), None);
        assert_eq!(plain_text("\\\\?\\Volume{1234}\\a"), None);
        assert_eq!(plain_text("C:\\T"), None);
        // `COMMON` and `console` are ordinary names.
        assert_eq!(
            plain_text("\\\\?\\C:\\COMMON\\console"),
            Some("C:\\COMMON\\console".into())
        );
    }

    #[test]
    fn a_path_of_260_characters_loses_its_place_in_the_recycle_bin() {
        let short = std::path::PathBuf::from(format!("C:\\T\\{}", "a".repeat(200)));
        let long = std::path::PathBuf::from(format!("C:\\T\\{}", "a".repeat(260)));
        assert!(!too_long_for_recycle_bin(&short));
        assert!(too_long_for_recycle_bin(&long));
        // Only Windows has that Recycle Bin.
        assert_eq!(trash_forgets_place(&long), cfg!(windows));
        assert_eq!(trash_warning_for(0), None);
        assert!(trash_warning_for(1).unwrap().contains("The path has 260"));
        assert!(trash_warning_for(3).unwrap().contains("3 paths have 260"));
    }
}
