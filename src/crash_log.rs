//! What a panic of the file manager leaves behind: the hooks of ratatui and
//! `Keyboard`/`Mouse` restore the terminal and print the message, and this
//! module also keeps it in `~/.local/state/xylem/crash.log` (or
//! `$XDG_STATE_HOME/xylem/...`), with the version and a backtrace, and says
//! where on stderr. A crash that scrolled away, or one that came from a
//! menu launcher with no shell to show it, can still be read and reported.
//!
//! Only the last crash is kept: one file, at most [`MAX_BYTES`], readable by
//! the user alone. The message may hold a file name or text from a hostile
//! file, so control characters are written as `\u{..}` and cannot move the
//! cursor or change the colours of the terminal that shows the file.

use std::io::Write;
use std::path::{Path, PathBuf};

/// The file, inside the state folder.
const FILE_NAME: &str = "crash.log";
/// The most the report keeps: the end of a long backtrace is cut.
const MAX_BYTES: usize = 64 << 10;

/// `text` with every control character but the newline and the tab written
/// as an escape: what is shown or kept never drives the terminal.
fn sanitize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if (c.is_control() && c != '\n' && c != '\t') || crate::bidi::is_bidi(c) {
            out.push_str(&c.escape_unicode().to_string());
        } else {
            out.push(c);
        }
    }
    out
}

/// The message of a panic: its `&str` or `String` payload.
fn payload_text(info: &std::panic::PanicHookInfo<'_>) -> String {
    let payload = info.payload();
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "(no message)".to_string()
    }
}

/// The text of the report, at most [`MAX_BYTES`] long.
fn report(message: &str, location: &str, thread: &str, backtrace: &str) -> String {
    let text = format!(
        "xy {} ({} {}) panicked\nthread: {thread}\nat: {location}\nmessage: {message}\n\nbacktrace:\n{backtrace}\n",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
    );
    let mut text = sanitize(&text);
    if text.len() > MAX_BYTES {
        let mut cut = MAX_BYTES;
        while !text.is_char_boundary(cut) {
            cut -= 1;
        }
        text.truncate(cut);
        text.push_str("\n(cut)\n");
    }
    text
}

/// Writes `text` to `dir/crash.log`, replacing the last one, readable by
/// the user alone. A link in its place is not followed: it is removed first.
fn save(dir: &Path, text: &str) -> std::io::Result<PathBuf> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(dir)?;
    let path = dir.join(FILE_NAME);
    match std::fs::remove_file(&path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options.open(&path)?;
    file.write_all(text.as_bytes())?;
    Ok(path)
}

/// Called by the outermost panic hook once the terminal is restored and the
/// message printed: keeps the report and says where it is, or why it could
/// not be kept. Never panics itself (a panic in a hook aborts).
pub fn record(info: &std::panic::PanicHookInfo<'_>) {
    let message = payload_text(info);
    let location = info
        .location()
        .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
        .unwrap_or_else(|| "(unknown)".to_string());
    let current = std::thread::current();
    let thread = current.name().unwrap_or("(unnamed)");
    let backtrace = std::backtrace::Backtrace::force_capture().to_string();
    let text = report(&message, &location, thread, &backtrace);
    let saved = match crate::platform::state_dir() {
        Some(dir) => save(&dir, &text).map_err(|e| e.to_string()),
        None => Err("no home directory".to_string()),
    };
    let mut stderr = std::io::stderr().lock();
    let _ = match saved {
        Ok(path) => writeln!(
            stderr,
            "xy: internal error; the report is in {}",
            sanitize(&path.display().to_string())
        ),
        Err(e) => writeln!(
            stderr,
            "xy: internal error (the report could not be kept: {})",
            sanitize(&e)
        ),
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_and_direction_characters_cannot_reach_the_terminal() {
        let shown = sanitize("a\x1b[2Jb\rc\u{202e}d\ne\tf");
        assert_eq!(shown, "a\\u{1b}[2Jb\\u{d}c\\u{202e}d\ne\tf");
    }

    #[test]
    fn the_report_says_what_where_and_which_version() {
        let text = report("boom \x07", "src/seek.rs:10:5", "main", "0: frame");
        assert!(text.contains(concat!("xy ", env!("CARGO_PKG_VERSION"))));
        assert!(text.contains("at: src/seek.rs:10:5"));
        assert!(text.contains("message: boom \\u{7}"));
        assert!(text.contains("0: frame"));
    }

    #[test]
    fn a_long_report_is_cut() {
        let text = report("x", "here", "main", &"é".repeat(MAX_BYTES));
        assert!(text.len() <= MAX_BYTES + "\n(cut)\n".len());
        assert!(text.ends_with("(cut)\n"));
    }

    #[test]
    fn the_report_replaces_the_last_one_and_is_private() {
        let tmp = crate::testing::tempdir();
        let dir = tmp.path().join("state");
        save(&dir, "first").unwrap();
        let path = save(&dir, "second").unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "second");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_link_in_its_place_is_not_followed() {
        let tmp = crate::testing::tempdir();
        let dir = tmp.path().join("state");
        std::fs::create_dir_all(&dir).unwrap();
        let target = tmp.path().join("elsewhere");
        std::fs::write(&target, "keep").unwrap();
        std::os::unix::fs::symlink(&target, dir.join(FILE_NAME)).unwrap();
        save(&dir, "report").unwrap();
        assert_eq!(std::fs::read_to_string(&target).unwrap(), "keep");
        assert_eq!(
            std::fs::read_to_string(dir.join(FILE_NAME)).unwrap(),
            "report"
        );
    }
}
