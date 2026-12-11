//! Comics in RAR, read by a program outside Xylem that takes the commands of
//! 7-Zip (docs/plans/viewer-comics.md). There is no RAR reader in Rust that
//! can be trusted, and the one in C++ is not linked in: the program reads the
//! hostile file in a process of its own, and the page it gives is decoded
//! here, in Rust, as any other.
//!
//! What it says is hostile too: its output is read up to a limit, each run
//! has a time to end, a stop kills it, and the names it gives are taken only
//! as names of entries, never as paths on the disk, patterns or lists.

use std::ffi::OsStr;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::archive::{Entry, EntryKind, MAX_ENTRIES};

/// The program set in F12 (`rar_reader`). Empty, none is used: no program
/// outside Xylem runs unless the user names it.
static CHOSEN: Mutex<String> = Mutex::new(String::new());

/// The most bytes of a listing.
const MAX_LISTING: u64 = if cfg!(test) { 1 << 20 } else { 64 << 20 };

/// The most bytes kept of what the program says went wrong.
const MAX_ERROR: u64 = 4096;

/// How long a run may take before it is killed.
const MAX_TIME: Duration = if cfg!(test) {
    Duration::from_secs(5)
} else {
    Duration::from_secs(60)
};

/// Sets the program from the options (see [`chosen`]).
pub fn set(program: &str) {
    *CHOSEN.lock().unwrap_or_else(|e| e.into_inner()) = program.trim().to_string();
}

/// The program to read a RAR with, if the user named one.
pub fn chosen() -> Option<String> {
    let set = CHOSEN.lock().unwrap_or_else(|e| e.into_inner()).clone();
    (!set.is_empty()).then_some(set)
}

/// What a run gave: what it wrote, up to the limit asked (one byte more says
/// it went over), whether it ended well, and the start of what it said went
/// wrong.
struct Output {
    out: Vec<u8>,
    ok: bool,
    errors: String,
}

/// Runs `program` with `args`, with nothing to read and its output read up to
/// `limit` + 1 bytes. Killed when `stop` is set or it takes too long.
fn run(program: &str, args: &[&OsStr], limit: u64, stop: &AtomicBool) -> Result<Output, String> {
    let name = super::clean(program);
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Cannot run {name}: {e}"))?;
    let (Some(stdout), Some(stderr)) = (child.stdout.take(), child.stderr.take()) else {
        let _ = child.kill();
        let _ = child.wait();
        return Err(format!("Cannot run {name}"));
    };
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut out = Vec::new();
        let read = stdout.take(limit + 1).read_to_end(&mut out);
        let _ = tx.send(read.map(|_| out));
    });
    let (etx, erx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut stderr = stderr;
        let mut errors = Vec::new();
        let _ = (&mut stderr).take(MAX_ERROR).read_to_end(&mut errors);
        let _ = etx.send(errors);
        // What is past the start is read and let go, so the program never
        // waits on a full pipe.
        let _ = std::io::copy(&mut stderr, &mut std::io::sink());
    });
    let started = Instant::now();
    let out = loop {
        match rx.recv_timeout(Duration::from_millis(20)) {
            Ok(read) => break read,
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                break Err(std::io::Error::other("the output was lost"));
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if stop.load(Ordering::Relaxed) || started.elapsed() > MAX_TIME {
            let _ = child.kill();
            let _ = child.wait();
            return Err(if stop.load(Ordering::Relaxed) {
                "Stopped".into()
            } else {
                format!("{name} took too long")
            });
        }
    };
    // Over the limit, the rest is not wanted.
    let over = out.as_ref().is_ok_and(|o| o.len() as u64 > limit);
    if over {
        let _ = child.kill();
    }
    let status = child.wait().map_err(|e| format!("{name}: {e}"))?;
    let errors = erx
        .recv_timeout(Duration::from_secs(1))
        .map(|e| String::from_utf8_lossy(&e).into_owned())
        .unwrap_or_default();
    let out = out.map_err(|e| format!("Cannot read what {name} gives: {e}"))?;
    Ok(Output {
        out,
        ok: status.success() || over,
        errors,
    })
}

/// What the program said went wrong, in words.
fn trouble(program: &str, errors: &str) -> String {
    let name = super::clean(program);
    if errors.contains("Unsupported Method") {
        format!("{name} cannot decompress RAR (on Debian and Ubuntu the package 7zip-rar adds it)")
    } else if errors.contains("assword") || errors.contains("encrypted") {
        "This comic is encrypted".into()
    } else {
        let said = errors
            .lines()
            .map(str::trim)
            .find(|l| l.starts_with("ERROR") || l.contains("rror"))
            .unwrap_or("");
        if said.is_empty() {
            format!("{name} could not read it")
        } else {
            format!("{name}: {}", super::clean(said))
        }
    }
}

/// The entries of the archive at `path`, as the program lists them.
pub fn list(program: &str, path: &Path, stop: &AtomicBool) -> Result<Vec<Entry>, String> {
    let args: [&OsStr; 6] = [
        "l".as_ref(),
        "-slt".as_ref(),
        "-sccUTF-8".as_ref(),
        "-p".as_ref(),
        "--".as_ref(),
        path.as_os_str(),
    ];
    let output = run(program, &args, MAX_LISTING, stop)?;
    if output.out.len() as u64 > MAX_LISTING {
        return Err("The list of its pages is too long".into());
    }
    if !output.ok {
        return Err(trouble(program, &output.errors));
    }
    parse(&String::from_utf8_lossy(&output.out))
}

/// The entries in a listing of `l -slt`: after the line of dashes, blocks of
/// `Key = Value` lines, one for each entry.
fn parse(text: &str) -> Result<Vec<Entry>, String> {
    let Some((_, entries)) = text.split_once("\n----------\n") else {
        return Err("Its list of pages cannot be read".into());
    };
    let mut out = Vec::new();
    for block in entries.split("\n\n") {
        let mut path = None;
        let mut size = 0;
        let mut folder = false;
        for line in block.lines() {
            let Some((key, value)) = line.split_once(" = ") else {
                continue;
            };
            match key {
                "Path" => path = Some(value.to_string()),
                "Size" => size = value.trim().parse().unwrap_or(0),
                "Folder" => folder = value.trim() == "+",
                _ => {}
            }
        }
        let Some(path) = path.map(PathBuf::from) else {
            continue;
        };
        let safe = path.components().all(|c| matches!(c, Component::Normal(_)));
        if !safe || path.as_os_str().is_empty() {
            continue;
        }
        if out.len() >= MAX_ENTRIES {
            return Err(format!("Too many entries (the limit is {MAX_ENTRIES})"));
        }
        out.push(Entry {
            path,
            size,
            modified: None,
            mode: 0o644,
            kind: if folder {
                EntryKind::Dir
            } else {
                EntryKind::File
            },
        });
    }
    Ok(out)
}

/// The bytes of `entry` in the archive at `path`, up to `limit` + 1. The
/// name is taken as it is, never as a pattern (`-spd`); one that 7-Zip
/// would take as a list of names (`@`) is refused.
pub fn extract(
    program: &str,
    path: &Path,
    entry: &Path,
    limit: u64,
    stop: &AtomicBool,
) -> Result<Vec<u8>, String> {
    if entry.as_os_str().to_string_lossy().starts_with('@') {
        return Err("A name that cannot be passed to the program".into());
    }
    let args: [&OsStr; 8] = [
        "e".as_ref(),
        "-so".as_ref(),
        "-spd".as_ref(),
        "-sccUTF-8".as_ref(),
        "-p".as_ref(),
        "--".as_ref(),
        path.as_os_str(),
        entry.as_os_str(),
    ];
    let output = run(program, &args, limit, stop)?;
    if !output.ok || output.out.is_empty() {
        return Err(trouble(program, &output.errors));
    }
    Ok(output.out)
}

#[cfg(all(test, unix))]
pub(crate) mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    /// A program that answers as 7-Zip would, from a shell script: the
    /// listing in `listing`, and for `e` the bytes of the file named as the
    /// last argument, from `dir`.
    pub(crate) fn fake(dir: &Path, listing: &str, extra: &str) -> String {
        let pages = dir.join("pages");
        std::fs::create_dir_all(&pages).unwrap();
        std::fs::write(dir.join("listing.txt"), listing).unwrap();
        let script = dir.join("fake7z");
        let body = format!(
            "#!/bin/sh\n{extra}\ncase \"$1\" in\n  l) cat '{}' ;;\n  e) for last; do :; done; cat '{}'/\"$last\" || exit 2 ;;\nesac\n",
            dir.join("listing.txt").display(),
            pages.display(),
        );
        std::fs::write(&script, body).unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        script.to_string_lossy().into_owned()
    }

    pub(crate) fn listing(names: &[&str]) -> String {
        let mut out = String::from("7-Zip\n\nPath = x.cbz\nType = Rar5\n\n----------\n");
        for name in names {
            out.push_str(&format!(
                "Path = {name}\nFolder = -\nSize = 10\nAttributes = A\n\n"
            ));
        }
        out
    }

    #[test]
    fn a_listing_gives_the_entries_and_leaves_out_what_leaves_the_archive() {
        let text = format!(
            "{}Path = dir\nFolder = +\nSize = 0\n\n",
            listing(&["a/1.jpg", "../evil.jpg", "/etc/passwd", "2.jpg"])
        );
        let entries = parse(&text).unwrap();
        let names: Vec<_> = entries
            .iter()
            .map(|e| (e.path.to_string_lossy().into_owned(), e.kind))
            .collect();
        assert_eq!(
            names,
            [
                ("a/1.jpg".to_string(), EntryKind::File),
                ("2.jpg".to_string(), EntryKind::File),
                ("dir".to_string(), EntryKind::Dir),
            ]
        );
        assert!(parse("no dashes here").is_err());
    }

    #[test]
    fn the_program_reads_a_page_and_what_goes_wrong_is_said() {
        let dir = crate::testing::tempdir();
        let program = fake(dir.path(), &listing(&["1.jpg"]), "");
        std::fs::write(dir.path().join("pages/1.jpg"), b"the bytes").unwrap();
        let stop = AtomicBool::new(false);
        let comic = dir.path().join("x.cbz");
        let got = extract(&program, &comic, Path::new("1.jpg"), 100, &stop).unwrap();
        assert_eq!(got, b"the bytes");
        // Over the limit: one byte more, and no more.
        let got = extract(&program, &comic, Path::new("1.jpg"), 3, &stop).unwrap();
        assert_eq!(got.len(), 4);
        // A page it cannot give.
        let why = extract(&program, &comic, Path::new("2.jpg"), 100, &stop).unwrap_err();
        assert!(why.ends_with("could not read it"), "{why}");
        // A name 7-Zip would take as a list of names.
        assert!(extract(&program, &comic, Path::new("@list"), 100, &stop).is_err());
        let entries = list(&program, &comic, &stop).unwrap();
        assert_eq!(entries.len(), 1);
        assert!(run("/no/such/program", &[], 10, &stop).is_err());
    }

    #[test]
    fn a_7zip_without_rar_is_told_and_one_that_hangs_is_stopped() {
        let dir = crate::testing::tempdir();
        let program = fake(
            dir.path(),
            "",
            "if [ \"$1\" = e ]; then echo 'ERROR: Unsupported Method : 1.jpg' >&2; exit 2; fi",
        );
        let stop = AtomicBool::new(false);
        let comic = dir.path().join("x.cbz");
        let why = extract(&program, &comic, Path::new("1.jpg"), 100, &stop).unwrap_err();
        assert!(why.contains("7zip-rar"), "{why}");

        let slow = fake(dir.path(), "", "sleep 30");
        let stop = std::sync::Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            flag.store(true, Ordering::Relaxed);
        });
        let started = Instant::now();
        assert_eq!(list(&slow, &comic, &stop).unwrap_err(), "Stopped");
        assert!(started.elapsed() < Duration::from_secs(5));
    }
}
