//! External programs: the editor (`E` key) and shell commands (`X` key).
//!
//! Everything goes through the system's shell (`sh -c` on Unix, `cmd /C` on
//! Windows), with file names always quoted. Names are handled as bytes: on
//! Linux they need not be valid UTF-8.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;

/// A command line to run with the terminal handed over to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct External {
    pub line: OsString,
    pub cwd: PathBuf,
    /// Asks for Enter before returning to Xylem, to give time to read the output.
    pub wait: bool,
    /// The file the line opens, given to it in [`FILE_VAR`] (see [`file_ref`]).
    pub file: Option<PathBuf>,
    /// A program run with these arguments instead of `line` through the
    /// shell (the `ssh` or `docker` of eXecute on a remote machine).
    pub program: Option<(OsString, Vec<OsString>)>,
}

impl External {
    /// The program the line runs, by its name, to tell who has the screen.
    pub fn program_name(&self) -> String {
        if let Some((program, _)) = &self.program {
            let name = Path::new(program)
                .file_name()
                .unwrap_or(program)
                .to_string_lossy();
            return name.strip_suffix(".exe").unwrap_or(&name).to_string();
        }
        let line = self.line.to_string_lossy();
        let first = line.split_whitespace().next().unwrap_or_default();
        let first = first.trim_matches(['"', '\'']);
        let name = first.rsplit(['/', '\\']).next().unwrap_or(first);
        name.strip_suffix(".exe").unwrap_or(name).to_string()
    }

    /// The process that runs the line, in `cwd`.
    #[cfg(test)]
    pub fn command(&self) -> Command {
        self.command_with_theme(None)
    }

    /// Like [`Self::command`], passing `vim_theme` (`-S`) when the editor is
    /// `vi`, `vim` or `nvim`.
    pub fn command_with_theme(&self, vim_theme: Option<&Path>) -> Command {
        if let Some((program, args)) = &self.program {
            let mut cmd = Command::new(program);
            cmd.args(args).current_dir(&self.cwd);
            return cmd;
        }
        let line = match vim_theme {
            Some(_) => line_with_vim_theme(&self.line),
            None => self.line.clone(),
        };
        let mut cmd = shell(&line);
        cmd.current_dir(&self.cwd);
        if let Some(file) = &self.file {
            cmd.env(FILE_VAR, file);
        }
        if let Some(theme) = vim_theme {
            cmd.env(VIM_THEME_VAR, theme);
        }
        cmd
    }
}

/// Environment variable with the file of the editor and opener lines.
pub const FILE_VAR: &str = "XY_FILE";
/// Environment variable with the generated Vim theme script (`-S`).
pub const VIM_THEME_VAR: &str = "XY_VIM_THEME";

/// Terminal hex editors searched on `PATH` when `binary_editor` is empty.
#[cfg(unix)]
pub const BINARY_EDITORS: &[&str] = &["hexedit", "heh", "bvi", "dhex"];
#[cfg(windows)]
pub const BINARY_EDITORS: &[&str] = &["heh", "hexedit", "bvi"];

/// Finds the first installed terminal hex editor on `PATH`.
pub fn detect_binary_editor() -> Option<&'static str> {
    let paths = std::env::var_os("PATH")?;
    for &cand in BINARY_EDITORS {
        let found = std::env::split_paths(&paths).any(|dir| {
            let full = dir.join(cand);
            #[cfg(windows)]
            if !full.is_file() {
                return dir.join(format!("{cand}.exe")).is_file();
            }
            full.is_file()
        });
        if found {
            return Some(cand);
        }
    }
    None
}

/// Whether the command line starts with `vi`, `vim` or `nvim` (including
/// symlinks such as `/usr/bin/editor -> /usr/bin/vim.basic`).
pub fn is_vim_line(line: &OsStr) -> bool {
    let text = line.to_string_lossy();
    let Some(first) = text.split_whitespace().next() else {
        return false;
    };
    let is_vim_name = |name: &str| {
        let lower = name.to_ascii_lowercase();
        let stem = Path::new(&lower)
            .file_stem()
            .and_then(OsStr::to_str)
            .unwrap_or(&lower);
        matches!(
            stem,
            "vi" | "vim" | "nvim" | "gvim" | "rvim" | "view" | "vimdiff" | "nvim-qt"
        ) || lower.starts_with("vim.")
    };
    let bin_path = {
        let p = Path::new(first);
        if p.components().count() > 1 {
            Some(p.to_path_buf())
        } else {
            std::env::var_os("PATH").and_then(|paths| {
                std::env::split_paths(&paths)
                    .map(|dir| dir.join(first))
                    .find(|cand| cand.is_file())
            })
        }
    };
    if let Some(resolved) = bin_path.and_then(|p| std::fs::canonicalize(p).ok())
        && let Some(real_name) = resolved.file_name().and_then(OsStr::to_str)
    {
        let lower = real_name.to_ascii_lowercase();
        if matches!(lower.as_str(), "busybox" | "nvi" | "elvis") {
            return false;
        }
        if is_vim_name(real_name) {
            return true;
        }
    }
    let name = Path::new(first)
        .file_name()
        .and_then(OsStr::to_str)
        .unwrap_or(first);
    is_vim_name(name)
}

/// Appends `-S "$XY_VIM_THEME"` (`-S "%XY_VIM_THEME%"` on Windows) when `line`
/// runs `vi`, `vim` or `nvim`.
pub fn line_with_vim_theme(line: &OsStr) -> OsString {
    if !is_vim_line(line) {
        return line.to_os_string();
    }
    let mut out = line.to_os_string();
    #[cfg(unix)]
    out.push(" -S \"$XY_VIM_THEME\"");
    #[cfg(windows)]
    out.push(" -S \"%XY_VIM_THEME%\"");
    out
}

/// How the editor and opener lines name the file. On Windows, `cmd`
/// expands `%VAR%` even inside quotes, so a name with `%PATH%` in it would
/// change; it takes the name from [`FILE_VAR`] instead, and does not
/// expand what that brings.
#[cfg(windows)]
fn file_ref(_file: &Path) -> &Path {
    Path::new("%XY_FILE%")
}

#[cfg(unix)]
fn file_ref(file: &Path) -> &Path {
    file
}

/// Opens `file` in the editor: the configured one, `$VISUAL`, `$EDITOR`, the
/// Debian/Ubuntu `editor` or `vi` (`notepad` on Windows). May have arguments
/// (`code -w`).
pub fn editor(file: &Path, cwd: &Path, configured: &str) -> External {
    let env = |name| std::env::var(name).ok().filter(|v| !v.trim().is_empty());
    let editor = Some(configured.trim().to_string())
        .filter(|e| !e.is_empty())
        .or_else(|| env("VISUAL"))
        .or_else(|| env("EDITOR"))
        .unwrap_or_else(|| default_editor().into());
    External {
        line: with_file(&editor, file),
        cwd: cwd.to_path_buf(),
        wait: false,
        file: Some(file.to_path_buf()),
        program: None,
    }
}

/// Opens `file` with a command from `[editors]`: `%f` is the file, or it
/// goes at the end.
pub fn editor_command(command: &str, file: &Path, cwd: &Path) -> External {
    let line = if command.contains("%f") {
        expand(command, Some(file_ref(file)), &[], cwd)
    } else {
        with_file(command, file)
    };
    External {
        line,
        cwd: cwd.to_path_buf(),
        wait: false,
        file: Some(file.to_path_buf()),
        program: None,
    }
}

#[cfg(test)]
thread_local! {
    /// What `open_detached` was asked to open with no opener set (tests only).
    pub static OPENED: std::cell::RefCell<Vec<PathBuf>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Opens `file` in the system's default program (`xdg-open`, `open` on
/// macOS, `start` on Windows, or `opener`), without handing over the terminal: the program
/// runs detached in the background.
pub fn open_detached(file: &Path, opener: &str) -> std::io::Result<()> {
    use std::process::Stdio;
    // In tests, never opens real programs on the desktop: only notes the file.
    #[cfg(test)]
    if opener.trim().is_empty() {
        OPENED.with_borrow_mut(|o| o.push(file.to_path_buf()));
        return Ok(());
    }
    let opener = match opener.trim() {
        "" => default_opener(),
        other => other,
    };
    let mut child = shell(&with_file(opener, file))
        .env(FILE_VAR, file)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    // Reaps the process when it finishes, without blocking Xylem.
    std::thread::spawn(move || child.wait());
    Ok(())
}

/// Runs a user command line.
pub fn command(line: OsString, cwd: &Path) -> External {
    External {
        line,
        cwd: cwd.to_path_buf(),
        wait: true,
        file: None,
        program: None,
    }
}

/// Runs `program` with `args` (no shell), waiting for Enter at the end:
/// eXecute on a remote machine. It runs in Xylem's own folder, since the
/// window's folder is not on this machine.
pub fn remote_command(program: OsString, args: Vec<OsString>) -> External {
    External {
        line: OsString::new(),
        cwd: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
        wait: true,
        file: None,
        program: Some((program, args)),
    }
}

/// `program 'file'` (`program "%XY_FILE%"` on Windows).
fn with_file(program: &str, file: &Path) -> OsString {
    let mut out = program.as_bytes().to_vec();
    out.push(b' ');
    out.extend(quote(file_ref(file).as_os_str().as_encoded_bytes()));
    from_bytes(out)
}

/// Bytes put together by this module: UTF-8 text and whole names (or names
/// cut next to an ASCII character) from `as_encoded_bytes`.
fn from_bytes(bytes: Vec<u8>) -> OsString {
    // SAFETY: only joins valid UTF-8 and encoded bytes split at ASCII
    // characters, which is what `from_encoded_bytes_unchecked` allows.
    unsafe { OsString::from_encoded_bytes_unchecked(bytes) }
}

/// `sh` single quoting on any system: `it's` → `'it'\\''s'`.
pub fn sh_quote(s: &[u8]) -> Vec<u8> {
    let mut out = vec![b'\''];
    for &b in s {
        if b == b'\'' {
            out.extend_from_slice(b"'\\''");
        } else {
            out.push(b);
        }
    }
    out.push(b'\'');
    out
}

/// Replaces, in the command line, `%f` with the file under the cursor, `%t` with the
/// tagged files and `%d` with the current directory, all quoted.
/// `%%` becomes `%`.
pub fn expand(template: &str, file: Option<&Path>, tagged: &[PathBuf], dir: &Path) -> OsString {
    let tagged: Vec<&[u8]> = tagged
        .iter()
        .map(|p| p.as_os_str().as_encoded_bytes())
        .collect();
    let out = expand_with(
        template,
        file.map(|f| f.as_os_str().as_encoded_bytes()),
        &tagged,
        dir.as_os_str().as_encoded_bytes(),
        &|s| Ok(quote(s)),
    )
    .expect("local quoting cannot fail");
    from_bytes(out)
}

/// Like `expand`, for a command that runs on a remote machine: paths are
/// raw server bytes quoted for the remote `sh`, on any local system. A path
/// used by the line with a NUL byte refuses the command.
pub fn expand_remote(
    template: &str,
    file: Option<&[u8]>,
    tagged: &[Vec<u8>],
    dir: &[u8],
) -> Result<Vec<u8>, String> {
    let tagged: Vec<&[u8]> = tagged.iter().map(Vec::as_slice).collect();
    expand_with(template, file, &tagged, dir, &|s| {
        if s.contains(&0) {
            Err("A name with a NUL byte cannot go into a command".to_string())
        } else {
            Ok(sh_quote(s))
        }
    })
}

type Quoter = dyn Fn(&[u8]) -> Result<Vec<u8>, String>;

fn expand_with(
    template: &str,
    file: Option<&[u8]>,
    tagged: &[&[u8]],
    dir: &[u8],
    quote: &Quoter,
) -> Result<Vec<u8>, String> {
    let mut out: Vec<u8> = Vec::new();
    let mut chars = template.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '%' {
            let mut buf = [0; 4];
            out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
            continue;
        }
        match chars.peek() {
            Some('f') => {
                chars.next();
                if let Some(f) = file {
                    out.extend(quote(f)?);
                }
            }
            Some('t') => {
                chars.next();
                let quoted = tagged
                    .iter()
                    .map(|p| quote(p))
                    .collect::<Result<Vec<_>, _>>()?;
                out.extend(quoted.join(&b' '));
            }
            Some('d') => {
                chars.next();
                out.extend(quote(dir)?);
            }
            Some('%') => {
                chars.next();
                out.push(b'%');
            }
            _ => out.push(b'%'),
        }
    }
    Ok(out)
}

/// A Batch (Ctrl+B) line for `file`: `%f` path, `%d` directory,
/// `%n` name, `%b` name without extension, `%e` extension, `%s` size. In
/// lowercase they come out quoted (for scripts); in uppercase, as plain
/// text (for lists). `%%` is a `%`.
pub fn batch_line(mask: &str, file: &Path, size: u64) -> Vec<u8> {
    batch_line_in(mask, file, size, false)
}

/// `batch_line` for a script file (`.bat` or `.cmd` on Windows): there `cmd`
/// expands `%NAME%` even inside quotes, so a `%` that comes from a name is
/// written `%%`, which a script reads as one `%`. Elsewhere, the same line.
pub fn batch_script_line(mask: &str, file: &Path, size: u64) -> Vec<u8> {
    batch_line_in(mask, file, size, cfg!(windows))
}

fn batch_line_in(mask: &str, file: &Path, size: u64, double_percent: bool) -> Vec<u8> {
    let name = file.file_name().unwrap_or_default();
    let (base, ext) = split_ext(name.as_encoded_bytes());
    let dir = file.parent().unwrap_or(Path::new(""));
    let size = size.to_string();
    let mut out = Vec::new();
    let mut chars = mask.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '%' {
            let mut buf = [0; 4];
            out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
            continue;
        }
        let Some(&k) = chars.peek() else {
            out.push(b'%');
            continue;
        };
        let value: &[u8] = match k.to_ascii_lowercase() {
            'f' => file.as_os_str().as_encoded_bytes(),
            'd' => dir.as_os_str().as_encoded_bytes(),
            'n' => name.as_encoded_bytes(),
            'b' => base,
            'e' => ext,
            's' => size.as_bytes(),
            '%' => {
                chars.next();
                out.push(b'%');
                continue;
            }
            _ => {
                out.push(b'%');
                continue;
            }
        };
        chars.next();
        let doubled;
        let value = if double_percent && value.contains(&b'%') {
            doubled = value
                .iter()
                .flat_map(|&b| if b == b'%' { vec![b'%', b'%'] } else { vec![b] })
                .collect::<Vec<u8>>();
            &doubled[..]
        } else {
            value
        };
        if k.is_ascii_lowercase() {
            out.extend(quote(value));
        } else {
            out.extend_from_slice(value);
        }
    }
    out
}

/// "photo.tar.gz" → ("photo.tar", "gz"); ".bashrc" and "Makefile" have no
/// extension.
fn split_ext(name: &[u8]) -> (&[u8], &[u8]) {
    match name.iter().rposition(|&b| b == b'.') {
        Some(0) | None => (name, b""),
        Some(i) => (&name[..i], &name[i + 1..]),
    }
}

/// Default file for Ctrl+B.
#[cfg(unix)]
pub const BATCH_FILE: &str = "xy-batch.sh";
#[cfg(unix)]
pub const NEWLINE: &[u8] = b"\n";

/// First line of a Batch file that is a script.
#[cfg(unix)]
pub fn batch_header(file: &Path) -> Option<&'static [u8]> {
    file.extension()
        .is_some_and(|e| e == "sh")
        .then_some(b"#!/bin/sh\n".as_slice())
}

/// The O key's program when none is set: `open` on macOS, `xdg-open` on the
/// other Unix systems.
#[cfg(unix)]
fn default_opener_for(os: &str) -> &'static str {
    if os == "macos" { "open" } else { "xdg-open" }
}
#[cfg(unix)]
fn default_opener() -> &'static str {
    default_opener_for(std::env::consts::OS)
}
#[cfg(unix)]
fn default_editor() -> &'static str {
    if in_path("editor") { "editor" } else { "vi" }
}

#[cfg(unix)]
fn shell(line: &OsStr) -> Command {
    let mut cmd = Command::new("sh");
    cmd.arg("-c").arg(line);
    cmd
}

#[cfg(unix)]
fn quote(s: &[u8]) -> Vec<u8> {
    sh_quote(s)
}

#[cfg(unix)]
fn in_path(name: &str) -> bool {
    std::env::var_os("PATH")
        .is_some_and(|paths| std::env::split_paths(&paths).any(|dir| dir.join(name).is_file()))
}

/// Default file for Ctrl+B.
#[cfg(windows)]
pub const BATCH_FILE: &str = "xy-batch.bat";
#[cfg(windows)]
pub const NEWLINE: &[u8] = b"\r\n";

/// First line of a Batch file that is a script.
#[cfg(windows)]
pub fn batch_header(file: &Path) -> Option<&'static [u8]> {
    file.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("bat") || e.eq_ignore_ascii_case("cmd"))
        .then_some(b"@echo off\r\n".as_slice())
}

#[cfg(windows)]
fn default_opener() -> &'static str {
    "start \"\""
}
#[cfg(windows)]
fn default_editor() -> &'static str {
    "notepad"
}

/// `cmd /S /C "line"`, passed as is: Rust's usual argument quoting is not
/// what `cmd` understands.
#[cfg(windows)]
fn shell(line: &OsStr) -> Command {
    use std::os::windows::process::CommandExt;
    let mut arg = OsString::from("/S /C \"");
    arg.push(line);
    arg.push("\"");
    let mut cmd = Command::new("cmd");
    cmd.raw_arg(arg);
    cmd
}

/// Double quotes: Windows names cannot contain `"`. (`%VAR%` inside a name
/// would still be expanded by `cmd`: the editor and the opener avoid it
/// with `file_ref`.)
#[cfg(windows)]
fn quote(s: &[u8]) -> Vec<u8> {
    let mut out = vec![b'"'];
    out.extend_from_slice(s);
    out.push(b'"');
    out
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::ffi::OsStrExt;
    use std::process::Command;

    /// Runs through the real shell and returns the arguments that arrived.
    fn args_seen_by_shell(line: &OsStr) -> Vec<Vec<u8>> {
        let mut script = OsString::from("for a in ");
        script.push(line);
        script.push("; do printf '%s\\0' \"$a\"; done");
        let out = Command::new("sh").arg("-c").arg(script).output().unwrap();
        out.stdout
            .split(|&b| b == 0)
            .filter(|a| !a.is_empty())
            .map(<[u8]>::to_vec)
            .collect()
    }

    #[test]
    fn expands_placeholders() {
        let line = expand(
            "wc -l %f %% %d",
            Some(Path::new("/a/b c.txt")),
            &[],
            Path::new("/a"),
        );
        assert_eq!(line, "wc -l '/a/b c.txt' % '/a'");
        let tagged = [PathBuf::from("/x/1"), PathBuf::from("/x/2")];
        assert_eq!(
            expand("tar cf t.tar %t", None, &tagged, Path::new("/")),
            "tar cf t.tar '/x/1' '/x/2'"
        );
        assert_eq!(expand("echo %f%z", None, &[], Path::new("/")), "echo %z");
    }

    #[test]
    fn batch_lines() {
        let f = Path::new("/fotos/it's.JPG");
        let line = |m| String::from_utf8(batch_line(m, f, 1234)).unwrap();
        assert_eq!(
            line("convert %f %b.png"),
            "convert '/fotos/it'\\''s.JPG' 'it'\\''s'.png"
        );
        assert_eq!(line("%N;%S;%E;%D"), "it's.JPG;1234;JPG;/fotos");
        assert_eq!(line("100%% %x"), "100% %x");
        assert_eq!(split_ext(b".bashrc"), (&b".bashrc"[..], &b""[..]));
        assert_eq!(split_ext(b"a.tar.gz"), (&b"a.tar"[..], &b"gz"[..]));
    }

    #[test]
    fn a_percent_from_a_name_is_doubled_for_a_windows_script() {
        let f = Path::new("/t/a %PATH% b.txt");
        let line = |m| String::from_utf8(batch_line_in(m, f, 7, true)).unwrap();
        assert_eq!(line("echo %N"), "echo a %%PATH%% b.txt");
        // The mask's own `%%` is still one `%`, as typed.
        assert_eq!(line("echo 100%% %S"), "echo 100% 7");
        // On this system the script line is the plain one.
        assert_eq!(batch_script_line("%N", f, 7), batch_line("%N", f, 7));
    }

    #[test]
    fn quoting_survives_the_real_shell() {
        let tricky = [
            PathBuf::from("it's here.txt"),
            PathBuf::from("$(rm -rf nada) `x` \"q\""),
            PathBuf::from(OsStr::from_bytes(b"caf\xe9")),
        ];
        let line = expand("%t", None, &tricky, Path::new("/"));
        let seen = args_seen_by_shell(&line);
        let expected: Vec<Vec<u8>> = tricky
            .iter()
            .map(|p| p.as_os_str().as_bytes().to_vec())
            .collect();
        assert_eq!(seen, expected);
    }

    #[test]
    fn opens_detached_with_configured_program() {
        let tmp = crate::testing::tempdir();
        let marker = tmp.path().join("opened");
        let opener = format!("cp {} -- ", tmp.path().join("src").display());
        std::fs::write(tmp.path().join("src"), "x").unwrap();
        // "cp src -- <file>": proves the program received the path.
        open_detached(&marker, &opener).unwrap();
        for _ in 0..100 {
            if marker.exists() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        panic!("opener did not run");
    }

    #[test]
    fn the_default_opener_is_open_on_macos_and_xdg_open_elsewhere() {
        assert_eq!(default_opener_for("macos"), "open");
        assert_eq!(default_opener_for("linux"), "xdg-open");
        assert_eq!(default_opener_for("freebsd"), "xdg-open");
    }

    #[test]
    fn editor_uses_env_and_passes_file_as_argument() {
        let ext = editor(Path::new("/tmp/a b.txt"), Path::new("/tmp"), "");
        assert!(ext.line.to_string_lossy().ends_with(" '/tmp/a b.txt'"));
        assert!(!ext.wait);
        let ext = editor(Path::new("/x"), Path::new("/"), "nano -l");
        assert_eq!(ext.line, "nano -l '/x'");
        let cmd = ext.command();
        let envs: Vec<_> = cmd.get_envs().collect();
        assert!(envs.contains(&(OsStr::new("XY_FILE"), Some(OsStr::new("/x")))));
    }

    #[test]
    fn vim_lines_receive_theme_script() {
        for cmd in [
            "vi '/tmp/a.rs'",
            "vim -u NONE '/tmp/a.rs'",
            "/usr/bin/nvim '/tmp/a.rs'",
        ] {
            let themed = line_with_vim_theme(OsStr::new(cmd));
            assert!(
                themed.to_string_lossy().contains(" -S "),
                "expected -S in {themed:?}"
            );
        }
        for cmd in ["nano '/tmp/a.rs'", "hx '/tmp/a.rs'", "micro '/tmp/a.rs'"] {
            assert_eq!(line_with_vim_theme(OsStr::new(cmd)), OsStr::new(cmd));
        }
    }
}

#[cfg(all(test, windows))]
mod windows_tests {
    use super::*;

    /// `cmd` expands `%VAR%` inside quotes: a name with `%PATH%` would
    /// become another one.
    #[test]
    fn names_with_percent_reach_the_program_unchanged() {
        let tmp = crate::testing::tempdir();
        let file = tmp.path().join("100%PATH%.txt");
        std::fs::write(&file, "inside").unwrap();
        for ext in [
            editor(&file, tmp.path(), "type"),
            editor_command("type %f", &file, tmp.path()),
        ] {
            let out = ext.command().output().unwrap();
            assert_eq!(
                String::from_utf8_lossy(&out.stdout).trim(),
                "inside",
                "{ext:?}"
            );
        }
    }
}

#[cfg(test)]
mod remote_tests {
    use super::*;

    #[test]
    fn sh_quote_is_the_same_on_every_system() {
        assert_eq!(sh_quote(b"it's"), b"'it'\\''s'".to_vec());
        assert_eq!(sh_quote(b""), b"''".to_vec());
    }

    #[test]
    fn remote_expansion_quotes_server_paths() {
        let line = expand_remote(
            "ls %f %t %d 100%%",
            Some(b"/etc/a b"),
            &[b"/x/it's".to_vec(), b"/x/\xff$y".to_vec()],
            b"/etc",
        )
        .unwrap();
        assert_eq!(
            line,
            b"ls '/etc/a b' '/x/it'\\''s' '/x/\xff$y' '/etc' 100%".to_vec()
        );
    }

    #[test]
    fn a_nul_in_a_server_name_refuses_the_command() {
        let err = expand_remote("cat %f", Some(b"/etc/a\0b"), &[], b"/etc").unwrap_err();
        assert_eq!(err, "A name with a NUL byte cannot go into a command");
        assert!(expand_remote("uptime", Some(b"/etc/a\0b"), &[], b"/etc").is_ok());
    }
}
