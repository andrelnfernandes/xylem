//! Built-in terminal (Alt+X): the user's shell running in a pseudo-terminal,
//! drawn inside Xylem's screen.
//!
//! `portable-pty` runs the shell (PTY on Unix, ConPTY on Windows), `vt100`
//! interprets what it writes and `tui-term` draws the screen. A thread
//! reads the shell's output; the main loop only draws and sends keys.
//!
//! To change the shell's directory and set `$XY_TAGGED`, Xylem writes a small
//! script in a private folder (under `~/.cache/xylem`) and types ` . script` at
//! the prompt.

use std::ffi::OsStr;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{
    KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind,
};
use ratatui::layout::Rect;
use ratatui::style::Color;

use vt100::{MouseProtocolEncoding, MouseProtocolMode};

use crate::config::TerminalTheme;

use crate::shell;

/// Lines kept above the screen (Shift+PgUp/PgDn).
const SCROLLBACK: usize = 2000;

pub struct Terminal {
    parser: Arc<Mutex<vt100::Parser>>,
    /// The shell wrote something since the last draw.
    dirty: Arc<AtomicBool>,
    /// Times the program asked where the cursor is (`ESC [ 6 n`), still to
    /// answer. ConPTY asks it first thing on Windows and shows nothing
    /// until it gets the answer.
    queries: Arc<AtomicUsize>,
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn Child + Send + Sync>,
    size: (u16, u16),
    kind: ShellKind,
    /// The script typed at the prompt by `sync`, in a folder only we can write to.
    script: Option<PathBuf>,
    /// A `sync` asked for before the shell showed its first prompt: typed
    /// earlier, the line would show up twice (echoed, then at the prompt).
    pending: Option<(Option<PathBuf>, Vec<PathBuf>)>,
    prompt_seen: bool,
    /// A shell on a remote machine (through ssh): Xylem cannot see its
    /// processes, so it never types into it.
    remote: bool,
    /// The last directory the shell reported with OSC 7.
    reported: Arc<Mutex<Option<String>>>,
    /// How the program exited, once it has: a framed editor's error means
    /// "do not save" to a remote edit.
    status: Option<portable_pty::ExitStatus>,
}

/// Picks out the OSC 7 sequences (`ESC ] 7 ; file://host/path`, ended by BEL
/// or ESC \) with which shells report their directory, across reads.
#[derive(Default)]
struct Osc7 {
    pending: Vec<u8>,
}

impl Osc7 {
    /// The path of the last complete sequence in `data`, if any.
    fn feed(&mut self, data: &[u8]) -> Option<String> {
        self.pending.extend_from_slice(data);
        let mut found = None;
        let mut rest = 0;
        let start = b"\x1b]7;";
        while let Some(i) = find(&self.pending[rest..], start) {
            let body = rest + i + start.len();
            let end = self.pending[body..]
                .iter()
                .enumerate()
                .find(|(_, b)| **b == 0x07 || **b == 0x1b)
                .map(|(j, b)| (body + j, *b));
            let Some((end, terminator)) = end else {
                // Incomplete: keep it for the next read (but not forever).
                self.pending.drain(..rest + i);
                if self.pending.len() > 4096 {
                    self.pending.clear();
                }
                return found;
            };
            if terminator == 0x07 || self.pending.get(end + 1) == Some(&b'\\') {
                found = file_url_path(&self.pending[body..end]).or(found);
            }
            rest = end + 1;
        }
        // Nothing open: keep only what could be the start of a sequence.
        let keep = self.pending.len().saturating_sub(start.len());
        self.pending.drain(..keep.max(rest).min(self.pending.len()));
        found
    }
}

/// Counts the questions "where is the cursor?" (`ESC [ 6 n`, Device Status
/// Report) in what a program writes, across reads.
#[derive(Default)]
struct CursorQueries {
    /// The end of the last read that could be the start of one.
    tail: Vec<u8>,
}

impl CursorQueries {
    const QUERY: &'static [u8] = b"\x1b[6n";

    fn count(&mut self, data: &[u8]) -> usize {
        let mut joined = std::mem::take(&mut self.tail);
        joined.extend_from_slice(data);
        let found = joined
            .windows(Self::QUERY.len())
            .filter(|w| *w == Self::QUERY)
            .count();
        // Keep what could be a query cut in two, but not one already counted.
        let keep = (1..Self::QUERY.len())
            .rev()
            .find(|&k| joined.len() >= k && joined.ends_with(&Self::QUERY[..k]))
            .unwrap_or(0);
        self.tail = joined[joined.len() - keep..].to_vec();
        found
    }
}

/// The answer to `ESC [ 6 n`: the cursor's row and column, from 1.
fn cursor_report(row: u16, col: u16) -> String {
    format!("\x1b[{};{}R", row + 1, col + 1)
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|w| w == needle)
}

/// `file://host/a%20b` → `/a b`.
fn file_url_path(url: &[u8]) -> Option<String> {
    let url = std::str::from_utf8(url).ok()?;
    let rest = url.strip_prefix("file://")?;
    let path = &rest[rest.find('/')?..];
    let bytes = path.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && let Some(hex) = path.get(i + 1..i + 3)
            && let Ok(b) = u8::from_str_radix(hex, 16)
        {
            out.push(b);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).ok()
}

/// How to write the script for the user's shell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ShellKind {
    /// bash, zsh, ksh: `XY_TAGGED=('a' 'b')`.
    Arrays,
    /// fish: `set -g XY_TAGGED 'a' 'b'`, and `source` instead of `.`.
    Fish,
    /// Other POSIX shells (sh, dash): without arrays, only the `cd`.
    Posix,
    /// `cmd` (Windows): the `cd` is typed directly.
    Cmd,
}

impl ShellKind {
    fn of(shell: &str) -> Self {
        let name = Path::new(shell)
            .file_stem()
            .and_then(OsStr::to_str)
            .unwrap_or("")
            .to_ascii_lowercase();
        match name.as_str() {
            "bash" | "zsh" | "ksh" | "mksh" => ShellKind::Arrays,
            "fish" => ShellKind::Fish,
            _ if cfg!(windows) => ShellKind::Cmd,
            _ => ShellKind::Posix,
        }
    }
}

impl Terminal {
    /// Starts the user's shell (`$SHELL`, `%COMSPEC%` on Windows) in `cwd`.
    /// `history`: folder for a shell history of the terminal's own, apart
    /// from the one of the user's other terminals (`None`: the usual one).
    pub fn spawn(cwd: &Path, history: Option<&Path>) -> anyhow::Result<Self> {
        Self::spawn_shell(&default_shell(), &[], cwd, history)
    }

    /// A terminal on a remote machine: `program` is ssh with `args` (see
    /// `Remote::terminal_command`), started locally in `cwd`.
    pub fn spawn_remote(program: &OsStr, args: &[String], cwd: &Path) -> anyhow::Result<Self> {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mut t = Self::spawn_shell(&program.to_string_lossy(), &args, cwd, None)?;
        t.remote = true;
        Ok(t)
    }

    /// Runs an editor command line inside a PTY, to draw inside Xylem's frame.
    pub fn spawn_external(ext: &shell::External, vim_theme: Option<&Path>) -> anyhow::Result<Self> {
        let size = (24, 80);
        let pair = native_pty_system().openpty(pty_size(size))?;
        let line = match vim_theme {
            Some(_) => shell::line_with_vim_theme(&ext.line),
            None => ext.line.clone(),
        };
        // A program with its arguments (a player): no shell between.
        let direct = ext.program.as_ref().map(|(program, args)| {
            let mut c = CommandBuilder::new(program);
            c.args(args);
            c
        });
        let mut cmd = direct.unwrap_or_else(|| {
            #[cfg(unix)]
            let mut c = CommandBuilder::new("sh");
            #[cfg(unix)]
            c.arg("-c");
            #[cfg(windows)]
            let mut c = CommandBuilder::new("cmd");
            #[cfg(windows)]
            c.arg("/C");
            c.arg(&line);
            c
        });
        cmd.cwd(&ext.cwd);
        cmd.env("XY_TERMINAL", "1");
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        if let Some(file) = &ext.file {
            cmd.env(shell::FILE_VAR, file);
        }
        if let Some(theme) = vim_theme {
            cmd.env(shell::VIM_THEME_VAR, theme);
        }
        let child = pair.slave.spawn_command(cmd)?;
        drop(pair.slave);

        let parser = Arc::new(Mutex::new(vt100::Parser::new(size.0, size.1, 0)));
        let dirty = Arc::new(AtomicBool::new(true));
        let mut reader = pair.master.try_clone_reader()?;
        let reported = Arc::new(Mutex::new(None));
        let queries = Arc::new(AtomicUsize::new(0));
        let (p, d, q) = (parser.clone(), dirty.clone(), queries.clone());
        std::thread::spawn(move || {
            let mut buf = [0u8; 8192];
            let mut repeats = Repeats::default();
            let mut expanded = Vec::new();
            let mut asks = CursorQueries::default();
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 {
                    break;
                }
                q.fetch_add(asks.count(&buf[..n]), Ordering::Relaxed);
                repeats.expand(&buf[..n], &mut expanded);
                p.lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .process(&expanded);
                d.store(true, Ordering::Relaxed);
            }
            d.store(true, Ordering::Relaxed);
        });
        let writer = pair.master.take_writer()?;
        Ok(Terminal {
            parser,
            dirty,
            queries,
            master: pair.master,
            writer,
            child,
            size,
            kind: ShellKind::Posix,
            script: None,
            pending: None,
            prompt_seen: false,
            remote: false,
            reported,
            status: None,
        })
    }

    fn spawn_shell(
        shell: &str,
        args: &[&str],
        cwd: &Path,
        history: Option<&Path>,
    ) -> anyhow::Result<Self> {
        let size = (24, 80);
        let pair = native_pty_system().openpty(pty_size(size))?;
        let kind = ShellKind::of(shell);
        let mut cmd = CommandBuilder::new(shell);
        cmd.args(args);
        cmd.cwd(cwd);
        // Lets scripts and prompts know they are inside Xylem.
        cmd.env("XY_TERMINAL", "1");
        if let Some(dir) = history
            && let Some((name, value)) = history_env(shell, dir)
        {
            // Without the folder, the shell would just not save the history.
            let _ = fs::create_dir_all(dir);
            cmd.env(name, value);
        }
        let child = pair.slave.spawn_command(cmd)?;
        // Without this, the reader never sees EOF when the shell exits.
        drop(pair.slave);

        let parser = Arc::new(Mutex::new(vt100::Parser::new(size.0, size.1, SCROLLBACK)));
        let dirty = Arc::new(AtomicBool::new(true));
        let mut reader = pair.master.try_clone_reader()?;
        let reported = Arc::new(Mutex::new(None));
        let queries = Arc::new(AtomicUsize::new(0));
        let (p, d, r, q) = (
            parser.clone(),
            dirty.clone(),
            reported.clone(),
            queries.clone(),
        );
        std::thread::spawn(move || {
            let mut buf = [0u8; 8192];
            let mut osc7 = Osc7::default();
            let mut repeats = Repeats::default();
            let mut expanded = Vec::new();
            let mut asks = CursorQueries::default();
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 {
                    break;
                }
                q.fetch_add(asks.count(&buf[..n]), Ordering::Relaxed);
                if let Some(dir) = osc7.feed(&buf[..n]) {
                    *r.lock().unwrap_or_else(|e| e.into_inner()) = Some(dir);
                }
                repeats.expand(&buf[..n], &mut expanded);
                p.lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .process(&expanded);
                d.store(true, Ordering::Relaxed);
            }
            d.store(true, Ordering::Relaxed);
        });
        let writer = pair.master.take_writer()?;
        Ok(Terminal {
            parser,
            dirty,
            queries,
            master: pair.master,
            writer,
            child,
            size,
            kind,
            script: None,
            pending: None,
            prompt_seen: false,
            remote: false,
            reported,
            status: None,
        })
    }

    pub fn parser(&self) -> MutexGuard<'_, vt100::Parser> {
        self.parser.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Whether there is new output to draw (and clears the flag). Answers
    /// first where the cursor is, if the program asked.
    pub fn take_dirty(&mut self) -> bool {
        let asked = self.queries.swap(0, Ordering::Relaxed);
        if asked > 0 {
            let (row, col) = self.parser().screen().cursor_position();
            let answer = cursor_report(row, col);
            for _ in 0..asked {
                let _ = self.writer.write_all(answer.as_bytes());
            }
            let _ = self.writer.flush();
        }
        self.dirty.swap(false, Ordering::Relaxed)
    }

    pub fn exited(&mut self) -> bool {
        if self.status.is_none()
            && let Ok(Some(status)) = self.child.try_wait()
        {
            self.status = Some(status);
        }
        self.status.is_some()
    }

    /// Once `exited`: how, when it was not a success (as in "exit status:
    /// 1"); `None` for a success or a program still running.
    pub fn failure(&self) -> Option<String> {
        let status = self.status.as_ref().filter(|s| !s.success())?;
        Some(match status.signal() {
            Some(signal) => format!("signal: {signal}"),
            None => format!("exit status: {}", status.exit_code()),
        })
    }

    /// Adjusts the PTY and the screen to the area where it is drawn.
    pub fn resize(&mut self, rows: u16, cols: u16) {
        let size = (rows.max(1), cols.max(1));
        if size == self.size {
            return;
        }
        self.size = size;
        let _ = self.master.resize(pty_size(size));
        self.parser().screen_mut().set_size(size.0, size.1);
    }

    pub fn write(&mut self, bytes: &[u8]) {
        let _ = self.writer.write_all(bytes);
        let _ = self.writer.flush();
    }

    /// Sends a key, coded as xterm does.
    pub fn send_key(&mut self, key: KeyEvent) {
        let app_cursor = self.parser().screen().application_cursor();
        if let Some(bytes) = encode_key(key, app_cursor) {
            // Typing brings the view back from the scrollback.
            self.parser().screen_mut().set_scrollback(0);
            self.write(&bytes);
        }
    }

    /// The mouse over the panel, at column `col`, row `row` of it: to the
    /// program, if it asked for the mouse, coded as it asked. If not (the
    /// shell at its prompt), the wheel moves through the scrollback, as
    /// Shift+PgUp/PgDn, and clicks do nothing.
    pub fn send_mouse(&mut self, ev: MouseEvent, col: u16, row: u16, lines: usize) {
        let (mode, encoding) = {
            let parser = self.parser();
            let screen = parser.screen();
            (
                screen.mouse_protocol_mode(),
                screen.mouse_protocol_encoding(),
            )
        };
        if mode == MouseProtocolMode::None {
            let lines = isize::try_from(lines).unwrap_or(isize::MAX);
            match ev.kind {
                MouseEventKind::ScrollUp => self.scroll(lines),
                MouseEventKind::ScrollDown => self.scroll(-lines),
                _ => {}
            }
            return;
        }
        // Never past the panel, even for a drag that left it.
        let col = col.min(self.size.1 - 1);
        let row = row.min(self.size.0 - 1);
        if let Some(bytes) = encode_mouse(ev, col, row, mode, encoding) {
            self.parser().screen_mut().set_scrollback(0);
            self.write(&bytes);
        }
    }

    /// Shift+PgUp/PgDn: moves through the lines that went off the screen.
    pub fn scroll(&mut self, lines: isize) {
        let mut parser = self.parser();
        let screen = parser.screen_mut();
        let pos = screen.scrollback().saturating_add_signed(lines);
        screen.set_scrollback(pos);
    }

    /// Brings the shell in line with Xylem: goes to `cd` (if given) and sets
    /// `$XY_TAGGED` to the tagged files. Only call with the shell at the
    /// prompt (`at_prompt`), or the line goes to whatever program is running.
    pub fn sync(&mut self, cd: Option<&Path>, tagged: &[PathBuf]) {
        if !self.prompt_seen {
            self.pending = Some((cd.map(Path::to_path_buf), tagged.to_vec()));
            return;
        }
        let expand = |template: &str, file: Option<&Path>| {
            shell::expand(template, file, tagged, cd.unwrap_or(Path::new(""))).into_encoded_bytes()
        };
        if self.kind == ShellKind::Cmd {
            if cd.is_some() {
                self.write(&expand("cd /d %d\r", None));
            }
            return;
        }
        let mut script = Vec::new();
        if cd.is_some() {
            script.extend(expand("cd -- %d\n", None));
        }
        match self.kind {
            ShellKind::Arrays => script.extend(expand("XY_TAGGED=(%t)\n", None)),
            ShellKind::Fish => script.extend(expand("set -g XY_TAGGED %t\n", None)),
            ShellKind::Posix | ShellKind::Cmd => {}
        }
        if script.is_empty() {
            return;
        }
        let source = if self.kind == ShellKind::Fish {
            " source %f\r"
        } else {
            // The space keeps the line out of the history (bash's
            // ignorespace, zsh's HIST_IGNORE_SPACE).
            " . %f\r"
        };
        match self.write_script(&script) {
            Ok(path) => self.write(&expand(source, Some(&path))),
            // Without the script, at least the `cd`.
            Err(_) if cd.is_some() => self.write(&expand(" cd -- %d\r", None)),
            Err(_) => {}
        }
    }

    /// Called when the shell writes something: once the first prompt is on
    /// screen (the cursor after some text), runs the postponed `sync`.
    pub fn on_output(&mut self) {
        if self.prompt_seen {
            return;
        }
        let ready = {
            let parser = self.parser();
            let screen = parser.screen();
            screen.cursor_position().1 > 0
        };
        if ready {
            self.prompt_seen = true;
            if let Some((cd, tagged)) = self.pending.take() {
                self.sync(cd.as_deref(), &tagged);
            }
        }
    }

    fn write_script(&mut self, contents: &[u8]) -> std::io::Result<PathBuf> {
        let path = match &self.script {
            Some(path) => path.clone(),
            None => {
                let path = private_dir()?.join("sync.sh");
                self.script = Some(path.clone());
                path
            }
        };
        fs::write(&path, contents)?;
        Ok(path)
    }

    /// The shell is in the foreground, i.e. no program started from it is
    /// running (so a typed `cd` goes to the shell, not to vim).
    pub fn at_prompt(&self) -> bool {
        if self.remote {
            return false;
        }
        #[cfg(unix)]
        {
            let pid = self.child.process_id();
            pid.is_some() && self.master.process_group_leader().map(|g| g as u32) == pid
        }
        #[cfg(not(unix))]
        false
    }

    /// The program started from the shell that is in the foreground (e.g.
    /// `vim`), which quitting Xylem would end: `None` at the prompt. Its name
    /// comes from /proc; elsewhere it is just "a program".
    pub fn foreground_program(&mut self) -> Option<String> {
        if self.remote {
            return None;
        }
        #[cfg(unix)]
        {
            if self.exited() || self.at_prompt() {
                return None;
            }
            let pgid = self.master.process_group_leader()?;
            let comm = fs::read_to_string(format!("/proc/{pgid}/comm"));
            Some(comm.map_or("a program".into(), |c| c.trim().to_string()))
        }
        #[cfg(not(unix))]
        None
    }

    /// The shell's current directory, to make the tree follow it: from
    /// /proc on Linux, else what the shell reported with OSC 7. `None` for a
    /// remote shell (see `reported_dir`).
    pub fn cwd(&self) -> Option<PathBuf> {
        if self.remote {
            return None;
        }
        let pid = self.child.process_id()?;
        if cfg!(target_os = "linux") {
            std::fs::read_link(format!("/proc/{pid}/cwd")).ok()
        } else {
            self.reported_dir().map(PathBuf::from)
        }
    }

    /// The directory the shell last reported with OSC 7 (on a remote
    /// machine, a path there).
    pub fn reported_dir(&self) -> Option<String> {
        self.reported
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    pub fn is_remote(&self) -> bool {
        self.remote
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = self.child.kill();
        if let Some(dir) = self.script.as_deref().and_then(Path::parent) {
            // The run's folder stays until `main` removes it on exit: an
            // operation in the background may be about to write to it.
            let _ = fs::remove_dir_all(dir);
        }
    }
}

/// A new folder for the script, inside Xylem's folder for this run
/// (`~/.cache/xylem/run-<pid>`, readable only by the user). One per terminal, so
/// that two terminals (in the tests) never share a script.
pub fn private_dir() -> std::io::Result<PathBuf> {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.subsec_nanos());
    let dir = crate::platform::run_dir()?.join(format!("terminal-{nanos}"));
    // Private already: `run_dir` is readable only by the user.
    fs::create_dir(&dir)?;
    Ok(dir)
}

/// Colors for the terminal: default text and background, and the 16 basic
/// ones (`None` keeps the terminal's).
struct Palette {
    text: Color,
    background: Color,
    ansi: Option<[u32; 16]>,
}

fn palette(theme: TerminalTheme, text: Color, background: Color) -> Option<Palette> {
    let (fg, bg, ansi) = match theme {
        TerminalTheme::Native => return None,
        TerminalTheme::Xylem => {
            return Some(Palette {
                text,
                background,
                ansi: None,
            });
        }
        TerminalTheme::Solarized => (
            0x839496,
            0x002b36,
            [
                0x073642, 0xdc322f, 0x859900, 0xb58900, 0x268bd2, 0xd33682, 0x2aa198, 0xeee8d5,
                0x586e75, 0xcb4b16, 0x93a1a1, 0x657b83, 0x839496, 0x6c71c4, 0x93a1a1, 0xfdf6e3,
            ],
        ),
        TerminalTheme::Gruvbox => (
            0xebdbb2,
            0x282828,
            [
                0x282828, 0xcc241d, 0x98971a, 0xd79921, 0x458588, 0xb16286, 0x689d6a, 0xa89984,
                0x928374, 0xfb4934, 0xb8bb26, 0xfabd2f, 0x83a598, 0xd3869b, 0x8ec07c, 0xebdbb2,
            ],
        ),
        TerminalTheme::Nord => (
            0xd8dee9,
            0x2e3440,
            [
                0x3b4252, 0xbf616a, 0xa3be8c, 0xebcb8b, 0x81a1c1, 0xb48ead, 0x88c0d0, 0xe5e9f0,
                0x4c566a, 0xbf616a, 0xa3be8c, 0xebcb8b, 0x81a1c1, 0xb48ead, 0x8fbcbb, 0xeceff4,
            ],
        ),
        TerminalTheme::Dracula => (
            0xf8f8f2,
            0x282a36,
            [
                0x21222c, 0xff5555, 0x50fa7b, 0xf1fa8c, 0xbd93f9, 0xff79c6, 0x8be9fd, 0xf8f8f2,
                0x6272a4, 0xff6e6e, 0x69ff94, 0xffffa5, 0xd6acff, 0xff92df, 0xa4ffff, 0xffffff,
            ],
        ),
        TerminalTheme::OneDark => (
            0xabb2bf,
            0x282c34,
            [
                0x282c34, 0xe06c75, 0x98c379, 0xe5c07b, 0x61afef, 0xc678dd, 0x56b6c2, 0xabb2bf,
                0x5c6370, 0xe06c75, 0x98c379, 0xe5c07b, 0x61afef, 0xc678dd, 0x56b6c2, 0xffffff,
            ],
        ),
    };
    Some(Palette {
        text: Color::from_u32(fg),
        background: Color::from_u32(bg),
        ansi: Some(ansi),
    })
}

/// Repaints the terminal's cells (already drawn in `area`) with the colors
/// of `theme`: the default ones become the theme's text and background, and
/// the 16 basic ones its palette. 256-color and RGB stay as they are.
/// `text`/`background` are Xylem's, for the `xylem` theme.
pub fn apply_theme(
    buf: &mut Buffer,
    area: Rect,
    theme: TerminalTheme,
    text: Color,
    background: Color,
) {
    let Some(p) = palette(theme, text, background) else {
        return;
    };
    let map = |c: Color, default: Color| match c {
        Color::Reset => default,
        Color::Indexed(i) if i < 16 => p
            .ansi
            .map_or(c, |ansi| Color::from_u32(ansi[usize::from(i)])),
        other => other,
    };
    for y in area.top()..area.bottom() {
        for x in area.left()..area.right() {
            if let Some(cell) = buf.cell_mut((x, y)) {
                cell.fg = map(cell.fg, p.text);
                cell.bg = map(cell.bg, p.background);
            }
        }
    }
}

/// The variable that points the shell to a history file of its own, in
/// `dir`: `HISTFILE` (one file per shell, as the formats differ) or, in
/// fish, `fish_history` (a session name; fish keeps the file in its folder).
/// The variable is only a default: an rc file that sets `HISTFILE`
/// unconditionally wins.
fn history_env(shell: &str, dir: &Path) -> Option<(&'static str, std::ffi::OsString)> {
    let stem = Path::new(shell)
        .file_stem()
        .and_then(OsStr::to_str)?
        .to_ascii_lowercase();
    match (ShellKind::of(shell), stem.as_str()) {
        (ShellKind::Cmd, _) => None,
        (ShellKind::Fish, _) => Some(("fish_history", "xylem".into())),
        (_, name) => Some((
            "HISTFILE",
            dir.join(format!("{name}_history")).into_os_string(),
        )),
    }
}

fn pty_size((rows, cols): (u16, u16)) -> PtySize {
    PtySize {
        rows,
        cols,
        pixel_width: 0,
        pixel_height: 0,
    }
}

fn default_shell() -> String {
    let var = if cfg!(windows) { "COMSPEC" } else { "SHELL" };
    std::env::var(var)
        .ok()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| if cfg!(windows) { "cmd.exe" } else { "/bin/sh" }.into())
}

/// The bytes an xterm sends for the mouse event `ev` at column `col`, row
/// `row` (from 0) of the program's screen, in the `mode` and `encoding` it
/// asked for; `None` for what that mode does not report.
pub fn encode_mouse(
    ev: MouseEvent,
    col: u16,
    row: u16,
    mode: MouseProtocolMode,
    encoding: MouseProtocolEncoding,
) -> Option<Vec<u8>> {
    use MouseProtocolMode as M;
    let button = |b: MouseButton| match b {
        MouseButton::Left => 0u32,
        MouseButton::Middle => 1,
        MouseButton::Right => 2,
    };
    let sgr = encoding == MouseProtocolEncoding::Sgr;
    let (code, release) = match ev.kind {
        MouseEventKind::Down(b) => (button(b), false),
        MouseEventKind::Up(b) if mode != M::Press => (if sgr { button(b) } else { 3 }, true),
        MouseEventKind::Drag(b) if matches!(mode, M::ButtonMotion | M::AnyMotion) => {
            (button(b) + 32, false)
        }
        MouseEventKind::Moved if mode == M::AnyMotion => (3 + 32, false),
        MouseEventKind::ScrollUp => (64, false),
        MouseEventKind::ScrollDown => (65, false),
        MouseEventKind::ScrollLeft => (66, false),
        MouseEventKind::ScrollRight => (67, false),
        _ => return None,
    };
    // X10 (press only) has no modifiers.
    let mods = if mode == M::Press {
        0
    } else {
        let m = ev.modifiers;
        u32::from(m.contains(KeyModifiers::SHIFT)) * 4
            + u32::from(m.contains(KeyModifiers::ALT)) * 8
            + u32::from(m.contains(KeyModifiers::CONTROL)) * 16
    };
    let code = code + mods;
    let (x, y) = (u32::from(col) + 1, u32::from(row) + 1);
    let mut out = Vec::new();
    match encoding {
        MouseProtocolEncoding::Sgr => {
            let end = if release { 'm' } else { 'M' };
            out.extend_from_slice(format!("\x1b[<{code};{x};{y}{end}").as_bytes());
        }
        // One byte each, 32 + the value: no column past 223.
        MouseProtocolEncoding::Default => {
            out.extend_from_slice(b"\x1b[M");
            for v in [code, x.min(223), y.min(223)] {
                out.push(u8::try_from(32 + v).unwrap_or(u8::MAX));
            }
        }
        // The same values as characters, up to 2015.
        MouseProtocolEncoding::Utf8 => {
            out.extend_from_slice(b"\x1b[M");
            for v in [code, x.min(2015), y.min(2015)] {
                let c = char::from_u32(32 + v).unwrap_or(' ');
                let mut buf = [0; 4];
                out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
            }
        }
    }
    Some(out)
}

/// The bytes an xterm sends for `key`. `app_cursor`: the program asked for
/// the arrows in "application" mode (`ESC O A` instead of `ESC [ A`).
pub fn encode_key(key: KeyEvent, app_cursor: bool) -> Option<Vec<u8>> {
    let mods = key.modifiers;
    let ctrl = mods.contains(KeyModifiers::CONTROL);
    let alt = mods.contains(KeyModifiers::ALT);
    // xterm's modifier parameter: 1 + Shift(1) + Alt(2) + Ctrl(4).
    let param =
        1 + u8::from(mods.contains(KeyModifiers::SHIFT)) + 2 * u8::from(alt) + 4 * u8::from(ctrl);
    let csi = |end: &str| {
        if param > 1 {
            format!("\x1b[1;{param}{end}").into_bytes()
        } else if app_cursor {
            format!("\x1bO{end}").into_bytes()
        } else {
            format!("\x1b[{end}").into_bytes()
        }
    };
    let tilde = |n: u8| {
        if param > 1 {
            format!("\x1b[{n};{param}~").into_bytes()
        } else {
            format!("\x1b[{n}~").into_bytes()
        }
    };
    let mut out = match key.code {
        KeyCode::Char(c) if ctrl => {
            let b = match c.to_ascii_lowercase() {
                c @ 'a'..='z' => c as u8 - b'a' + 1,
                ' ' | '@' | '2' => 0,
                '[' | '3' => 0x1b,
                '\\' | '4' => 0x1c,
                ']' | '5' => 0x1d,
                '^' | '6' => 0x1e,
                '_' | '-' | '/' | '7' => 0x1f,
                '?' | '8' => 0x7f,
                _ => return None,
            };
            vec![b]
        }
        KeyCode::Char(c) => c.to_string().into_bytes(),
        KeyCode::Enter => vec![b'\r'],
        KeyCode::Tab => vec![b'\t'],
        KeyCode::BackTab => b"\x1b[Z".to_vec(),
        KeyCode::Backspace if ctrl => vec![0x08],
        KeyCode::Backspace => vec![0x7f],
        KeyCode::Esc => vec![0x1b],
        KeyCode::Up => csi("A"),
        KeyCode::Down => csi("B"),
        KeyCode::Right => csi("C"),
        KeyCode::Left => csi("D"),
        KeyCode::Home => csi("H"),
        KeyCode::End => csi("F"),
        KeyCode::Insert => tilde(2),
        KeyCode::Delete => tilde(3),
        KeyCode::PageUp => tilde(5),
        KeyCode::PageDown => tilde(6),
        KeyCode::F(n @ 1..=4) => {
            let end = (b'P' + n - 1) as char;
            if param > 1 {
                format!("\x1b[1;{param}{end}").into_bytes()
            } else {
                format!("\x1bO{end}").into_bytes()
            }
        }
        KeyCode::F(n @ 5..=12) => tilde([15, 17, 18, 19, 20, 21, 23, 24][usize::from(n - 5)]),
        _ => return None,
    };
    // Alt on a plain key: ESC before it (special keys carry it in `param`).
    if alt
        && matches!(
            key.code,
            KeyCode::Char(_) | KeyCode::Enter | KeyCode::Backspace
        )
    {
        out.insert(0, 0x1b);
    }
    Some(out)
}

/// The most one repeat sequence writes: wider than a line, which is what programs
/// use it for, and small enough that hostile output cannot grow much.
const MAX_REPEAT: usize = 1024;
/// A longer control sequence is not a repeat, and is not held any more.
const MAX_HELD: usize = 32;

/// Where [`Repeats`] is in the stream, which arrives cut at any byte.
#[derive(Default, Clone, Copy, PartialEq)]
enum RepeatState {
    #[default]
    Text,
    /// After ESC.
    Escape,
    /// In the rest of a two-byte escape sequence with intermediates.
    EscapeRest,
    /// In a control sequence, held until it is known whether it is a repeat.
    Control,
    /// In a control sequence that is not a repeat.
    ControlRest,
    /// In a string (OSC, DCS...): its bytes are not text.
    StringBody,
}

/// Writes out REP (`CSI n b`), which `xterm-256color` promises and `vt100` ignores.
/// `hexedit` writes a row of dots or zeros with it, and without this they would
/// be missing from the screen. All the other bytes pass as they came.
#[derive(Default)]
struct Repeats {
    state: RepeatState,
    /// The control sequence not yet known.
    held: Vec<u8>,
    /// The character just written, if nothing else came after it.
    last: Vec<u8>,
    /// A UTF-8 character still incomplete, and the bytes it lacks.
    partial: Vec<u8>,
    lacking: usize,
}

impl Repeats {
    fn expand(&mut self, input: &[u8], out: &mut Vec<u8>) {
        out.clear();
        for &byte in input {
            match self.state {
                RepeatState::Text => self.text(byte, out),
                RepeatState::Escape => self.escape(byte, out),
                RepeatState::EscapeRest => {
                    if !self.starts_escape(byte) {
                        out.push(byte);
                        if (0x30..=0x7e).contains(&byte) {
                            self.state = RepeatState::Text;
                        }
                    }
                }
                RepeatState::Control => self.control(byte, out),
                RepeatState::ControlRest => {
                    if !self.starts_escape(byte) {
                        out.push(byte);
                        if (0x40..=0x7e).contains(&byte) || matches!(byte, 0x18 | 0x1a) {
                            self.state = RepeatState::Text;
                        }
                    }
                }
                RepeatState::StringBody => {
                    if !self.starts_escape(byte) {
                        out.push(byte);
                        if matches!(byte, 0x07 | 0x18 | 0x1a) {
                            self.state = RepeatState::Text;
                        }
                    }
                }
            }
        }
    }

    fn starts_escape(&mut self, byte: u8) -> bool {
        if byte != 0x1b {
            return false;
        }
        self.held.clear();
        self.held.push(byte);
        self.state = RepeatState::Escape;
        true
    }

    fn text(&mut self, byte: u8, out: &mut Vec<u8>) {
        if self.lacking > 0 {
            if byte & 0xc0 == 0x80 {
                out.push(byte);
                self.partial.push(byte);
                self.lacking -= 1;
                if self.lacking == 0 {
                    std::mem::swap(&mut self.last, &mut self.partial);
                    self.partial.clear();
                }
                return;
            }
            self.lacking = 0;
            self.partial.clear();
        }
        if self.starts_escape(byte) {
            return;
        }
        self.last.clear();
        out.push(byte);
        match byte {
            0x20..=0x7e => self.last.push(byte),
            0xc2..=0xf4 => {
                self.partial.push(byte);
                self.lacking = match byte {
                    0xc2..=0xdf => 1,
                    0xe0..=0xef => 2,
                    _ => 3,
                };
            }
            _ => {}
        }
    }

    fn escape(&mut self, byte: u8, out: &mut Vec<u8>) {
        if byte == b'[' {
            self.held.push(byte);
            self.state = RepeatState::Control;
            return;
        }
        self.last.clear();
        out.append(&mut self.held);
        if self.starts_escape(byte) {
            return;
        }
        out.push(byte);
        self.state = match byte {
            b']' | b'P' | b'X' | b'^' | b'_' => RepeatState::StringBody,
            0x20..=0x2f => RepeatState::EscapeRest,
            _ => RepeatState::Text,
        };
    }

    fn control(&mut self, byte: u8, out: &mut Vec<u8>) {
        if (0x20..=0x3f).contains(&byte) && self.held.len() < MAX_HELD {
            self.held.push(byte);
            return;
        }
        if byte == b'b'
            && let Some(count) = repeat_count(&self.held[2..])
        {
            self.held.clear();
            self.state = RepeatState::Text;
            for _ in 0..count {
                out.extend_from_slice(&self.last);
            }
            return;
        }
        self.last.clear();
        out.append(&mut self.held);
        if self.starts_escape(byte) {
            return;
        }
        out.push(byte);
        self.state = if (0x40..=0x7e).contains(&byte) || matches!(byte, 0x18 | 0x1a) {
            RepeatState::Text
        } else {
            RepeatState::ControlRest
        };
    }
}

/// How many times `params` of a control sequence ask for, if only a number.
fn repeat_count(params: &[u8]) -> Option<usize> {
    if !params.iter().all(u8::is_ascii_digit) {
        return None;
    }
    let count = params.iter().fold(0usize, |n, d| {
        n.saturating_mul(10).saturating_add(usize::from(d - b'0'))
    });
    Some(count.clamp(1, MAX_REPEAT))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_queries_are_counted_even_cut_between_reads() {
        let mut q = CursorQueries::default();
        assert_eq!(q.count(b"hello\x1b[6n"), 1);
        assert_eq!(q.count(b"\x1b["), 0);
        assert_eq!(q.count(b"6nx\x1b[6n\x1b[6n"), 3);
        // Other sequences are not questions.
        assert_eq!(q.count(b"\x1b[5n\x1b[16n\x1b[6m"), 0);
        // A query is not counted twice for being kept as a tail.
        assert_eq!(q.count(b"\x1b[6"), 0);
        assert_eq!(q.count(b"n"), 1);
        assert_eq!(q.count(b""), 0);
        assert_eq!(cursor_report(0, 0), "\x1b[1;1R");
        assert_eq!(cursor_report(4, 9), "\x1b[5;10R");
    }

    /// What a stream of output leaves on a screen, cut every `step` bytes.
    fn screen_of(output: &[u8], step: usize) -> String {
        let mut parser = vt100::Parser::new(4, 80, 0);
        let mut repeats = Repeats::default();
        let mut out = Vec::new();
        for piece in output.chunks(step) {
            repeats.expand(piece, &mut out);
            parser.process(&out);
        }
        parser.screen().contents()
    }

    #[test]
    fn a_repeat_writes_the_character_however_the_output_is_cut() {
        let output = "0\x1b[7b   é\x1b[2bx.\x1b[3b|\x1b[b;\x1b[0b".as_bytes();
        for step in 1..=output.len() {
            assert_eq!(screen_of(output, step), "00000000   éééx....||;;", "{step}");
        }
    }

    #[test]
    fn only_a_repeat_right_after_a_character_writes_anything() {
        // Nothing before it, a line, a color, a string, or another repeat's end.
        assert_eq!(screen_of(b"\x1b[5bA", 1), "A");
        assert_eq!(screen_of(b"a\n\x1b[5b", 1), "a");
        assert_eq!(screen_of(b"a\x1b[31m\x1b[5b", 1), "a");
        assert_eq!(screen_of(b"a\x1b]0;title\x07\x1b[5b", 1), "a");
        // Other sequences that end in b are not repeats.
        assert_eq!(screen_of(b"a\x1b[?5b", 1), "a");
        assert_eq!(screen_of(b"a\x1b[1;5b", 1), "a");
        assert_eq!(screen_of(b"a\x1b[ 5b", 1), "a");
        // A broken character repeats nothing.
        assert_eq!(screen_of(b"\xc3\x1b[5b", 1), "");
    }

    #[test]
    fn a_hostile_repeat_stays_small() {
        let mut repeats = Repeats::default();
        let mut out = Vec::new();
        repeats.expand(b"\xf0\x9f\x98\x80\x1b[99999999999999999999999b", &mut out);
        assert_eq!(out.len(), 4 + 4 * MAX_REPEAT);
    }

    #[test]
    fn all_but_repeats_passes_as_it_came() {
        let output: &[u8] = b"plain \xc3\xa9 \x1b[1;31mred\x1b[0m \x1b]0;a b z\x07 \x1bP1\x1b\\ \
              \x1b(B \x1b\x1b[2J \x1b[\x18x \x1b[1\n2m \x1b[?25l \xff";
        let long = [b"\x1b[".as_slice(), &[b'1'; 200], b"m tail"].concat();
        for sample in [output, &long] {
            for step in 1..=sample.len() {
                let mut repeats = Repeats::default();
                let (mut all, mut out) = (Vec::new(), Vec::new());
                for piece in sample.chunks(step) {
                    repeats.expand(piece, &mut out);
                    all.extend_from_slice(&out);
                }
                assert_eq!(all, sample, "cut every {step}");
            }
        }
    }

    fn key(code: KeyCode, mods: KeyModifiers) -> Vec<u8> {
        encode_key(KeyEvent::new(code, mods), false).unwrap()
    }

    fn mouse(kind: MouseEventKind, mods: KeyModifiers) -> MouseEvent {
        MouseEvent {
            kind,
            column: 0,
            row: 0,
            modifiers: mods,
        }
    }

    /// The mode and the encoding a program leaves after writing `asked`.
    fn modes(asked: &[u8]) -> (MouseProtocolMode, MouseProtocolEncoding) {
        let mut parser = vt100::Parser::new(24, 80, 0);
        parser.process(asked);
        let screen = parser.screen();
        (
            screen.mouse_protocol_mode(),
            screen.mouse_protocol_encoding(),
        )
    }

    #[test]
    fn encodes_the_mouse_as_the_program_asked() {
        let none = KeyModifiers::NONE;
        let left = MouseEventKind::Down(MouseButton::Left);
        let (mode, enc) = modes(b"\x1b[?1000h\x1b[?1006h");
        let at = |kind, mods, col, row| encode_mouse(mouse(kind, mods), col, row, mode, enc);
        assert_eq!(at(left, none, 5, 3).unwrap(), b"\x1b[<0;6;4M");
        let up = MouseEventKind::Up(MouseButton::Left);
        assert_eq!(at(up, none, 5, 3).unwrap(), b"\x1b[<0;6;4m");
        let right = MouseEventKind::Down(MouseButton::Right);
        assert_eq!(
            at(right, KeyModifiers::CONTROL, 0, 0).unwrap(),
            b"\x1b[<18;1;1M"
        );
        let wheel = MouseEventKind::ScrollDown;
        assert_eq!(at(wheel, none, 300, 0).unwrap(), b"\x1b[<65;301;1M");
        // 1000 does not report the moves with a button held; 1002 does.
        let drag = MouseEventKind::Drag(MouseButton::Left);
        assert_eq!(at(drag, none, 1, 1), None);
        let (mode, enc) = modes(b"\x1b[?1002h\x1b[?1006h");
        let ev = mouse(drag, none);
        assert_eq!(encode_mouse(ev, 1, 1, mode, enc).unwrap(), b"\x1b[<32;2;2M");

        // The old encoding: a byte each, the column held at 223.
        let (mode, enc) = modes(b"\x1b[?1000h");
        let ev = mouse(left, none);
        assert_eq!(
            encode_mouse(ev, 300, 2, mode, enc).unwrap(),
            b"\x1b[M \xff#"
        );
        let ev = mouse(up, none);
        assert_eq!(encode_mouse(ev, 0, 0, mode, enc).unwrap(), b"\x1b[M#!!");
        // UTF-8: past 95 the values are characters.
        let (mode, enc) = modes(b"\x1b[?1000h\x1b[?1005h");
        let ev = mouse(left, none);
        assert_eq!(
            encode_mouse(ev, 199, 0, mode, enc).unwrap(),
            "\x1b[M \u{e8}!".as_bytes()
        );
        // X10: presses only, with no modifiers.
        let (mode, enc) = modes(b"\x1b[?9h");
        assert_eq!(mode, MouseProtocolMode::Press);
        let ev = mouse(left, KeyModifiers::SHIFT);
        assert_eq!(encode_mouse(ev, 0, 0, mode, enc).unwrap(), b"\x1b[M !!");
        assert_eq!(encode_mouse(mouse(up, none), 0, 0, mode, enc), None);
    }

    #[test]
    fn encodes_like_xterm() {
        let none = KeyModifiers::NONE;
        assert_eq!(key(KeyCode::Char('ç'), none), "ç".as_bytes());
        assert_eq!(key(KeyCode::Char('c'), KeyModifiers::CONTROL), [3]);
        assert_eq!(key(KeyCode::Char('b'), KeyModifiers::ALT), b"\x1bb");
        assert_eq!(key(KeyCode::Up, none), b"\x1b[A");
        assert_eq!(key(KeyCode::Right, KeyModifiers::CONTROL), b"\x1b[1;5C");
        assert_eq!(key(KeyCode::Delete, none), b"\x1b[3~");
        assert_eq!(key(KeyCode::F(1), none), b"\x1bOP");
        assert_eq!(key(KeyCode::F(5), none), b"\x1b[15~");
        let app = encode_key(KeyEvent::new(KeyCode::Up, none), true).unwrap();
        assert_eq!(app, b"\x1bOA");
    }

    /// Waits (up to 10 s) for `text` to appear on the screen.
    #[cfg(target_os = "linux")]
    fn wait_for(term: &Terminal, text: &str) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while !term.parser().screen().contents().contains(text) {
            assert!(
                std::time::Instant::now() < deadline,
                "{text:?} did not appear:\n{}",
                term.parser().screen().contents()
            );
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    #[cfg(target_os = "linux")]
    fn bash(cwd: &Path) -> Terminal {
        let mut term =
            Terminal::spawn_shell("bash", &["--norc", "--noprofile"], cwd, None).unwrap();
        term.write(b"PS1='$ '\r");
        term
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn runs_a_shell_and_follows_its_directory() {
        let dir = crate::testing::tempdir();
        let sub = dir.path().join("sub");
        fs::create_dir(&sub).unwrap();
        let mut term = bash(dir.path());
        term.write(b"cd sub && echo XT-$((1+1))\r");
        wait_for(&term, "XT-2");
        assert_eq!(
            term.cwd().unwrap().canonicalize().unwrap(),
            sub.canonicalize().unwrap()
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_mouse_scrolls_back_at_the_prompt_and_goes_to_a_program_that_asks() {
        let dir = crate::testing::tempdir();
        let mut term = bash(dir.path());
        term.resize(10, 40);
        term.write(b"seq 1 50; echo XT-$((1+1))\r");
        wait_for(&term, "XT-2");
        let ev = |kind| MouseEvent {
            kind,
            column: 0,
            row: 0,
            modifiers: KeyModifiers::NONE,
        };
        // The shell did not ask: the wheel goes back through what scrolled
        // off, a click does nothing.
        term.send_mouse(ev(MouseEventKind::ScrollUp), 0, 0, 3);
        assert_eq!(term.parser().screen().scrollback(), 3);
        term.send_mouse(ev(MouseEventKind::ScrollDown), 0, 0, 3);
        assert_eq!(term.parser().screen().scrollback(), 0);

        // A program that asks gets the click where it was on the panel,
        // held inside it; the line discipline echoes it as ^[.
        term.write(b"printf '\\033[?1000h\\033[?1006h'; cat -v\r");
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while term.parser().screen().mouse_protocol_mode() == MouseProtocolMode::None {
            assert!(std::time::Instant::now() < deadline, "no mouse mode");
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let left = MouseEventKind::Down(MouseButton::Left);
        term.send_mouse(ev(left), 5, 3, 3);
        wait_for(&term, "^[[<0;6;4M");
        term.send_mouse(ev(left), 300, 300, 3);
        wait_for(&term, "^[[<0;40;10M");
        term.write(b"\x03");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn sync_changes_directory_and_sets_the_tagged_files() {
        let dir = crate::testing::tempdir();
        let sub = dir.path().join("it's here");
        fs::create_dir(&sub).unwrap();
        let mut term = bash(dir.path());
        // Before the first prompt, the sync waits for it.
        let tagged = [sub.join("a b.txt"), sub.join("c.txt")];
        term.sync(Some(&sub), &tagged);
        assert!(term.pending.is_some());
        // As in the app, on every output until the prompt is there. (Waiting
        // for "$ " is not enough: the typed `PS1='$ '` echoes it before bash
        // prints its first prompt.)
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while term.pending.is_some() {
            assert!(
                std::time::Instant::now() < deadline,
                "no prompt:\n{}",
                term.parser().screen().contents()
            );
            std::thread::sleep(std::time::Duration::from_millis(20));
            term.on_output();
        }
        term.write(b"echo n=${#XY_TAGGED[@]} \"${XY_TAGGED[0]##*/}\" \"$PWD\"\r");
        wait_for(&term, &format!("n=2 a b.txt {}", sub.display()));
        assert!(term.at_prompt());
        // The script lives inside the run's private folder, and goes away
        // with the terminal.
        let script = term.script.clone().unwrap();
        let run = script.parent().and_then(Path::parent).unwrap();
        let mode = fs::metadata(run).unwrap().permissions();
        assert_eq!(
            std::os::unix::fs::PermissionsExt::mode(&mode) & 0o777,
            0o700
        );
        drop(term);
        assert!(!script.exists());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn names_the_program_running_in_the_foreground() {
        let dir = crate::testing::tempdir();
        let mut term = bash(dir.path());
        term.write(b"echo READY\r");
        wait_for(&term, "READY");
        assert_eq!(term.foreground_program(), None);
        term.write(b"sleep 30\r");
        // Bash forks, gives the terminal to the child and only then does the
        // child exec `sleep`: for a moment the foreground program is still
        // called "bash". Wait for the name, not just for a program.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while term.foreground_program().as_deref() != Some("sleep") {
            assert!(
                std::time::Instant::now() < deadline,
                "sleep did not start: {:?}",
                term.foreground_program()
            );
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
    }

    #[test]
    fn picks_out_the_directory_shells_report() {
        let mut osc7 = Osc7::default();
        assert_eq!(osc7.feed(b"plain output\r\n"), None);
        // BEL-terminated, with percent-encoding.
        assert_eq!(
            osc7.feed(b"x\x1b]7;file://host/home/a%20b\x07$ ")
                .as_deref(),
            Some("/home/a b")
        );
        // Split across two reads, ended by ESC \.
        assert_eq!(osc7.feed(b"\x1b]7;file://h/tm"), None);
        assert_eq!(osc7.feed(b"p/x\x1b\\").as_deref(), Some("/tmp/x"));
        // The last of several wins; other OSC sequences are ignored.
        assert_eq!(
            osc7.feed(b"\x1b]0;title\x07\x1b]7;file://h/a\x07\x1b]7;file://h/b\x07")
                .as_deref(),
            Some("/b")
        );
    }

    #[test]
    fn themes_repaint_default_and_basic_colors_only() {
        let area = Rect::new(0, 0, 3, 1);
        let mut buf = Buffer::empty(area);
        buf[(1, 0)]
            .set_fg(Color::Indexed(1))
            .set_bg(Color::Indexed(200));
        buf[(2, 0)].set_fg(Color::Rgb(1, 2, 3));
        let mut native = buf.clone();
        apply_theme(
            &mut native,
            area,
            TerminalTheme::Native,
            Color::White,
            Color::Blue,
        );
        assert_eq!(native, buf);

        apply_theme(
            &mut buf,
            area,
            TerminalTheme::Gruvbox,
            Color::White,
            Color::Blue,
        );
        assert_eq!(buf[(0, 0)].fg, Color::from_u32(0xebdbb2));
        assert_eq!(buf[(0, 0)].bg, Color::from_u32(0x282828));
        assert_eq!(buf[(1, 0)].fg, Color::from_u32(0xcc241d));
        assert_eq!(buf[(1, 0)].bg, Color::Indexed(200));
        assert_eq!(buf[(2, 0)].fg, Color::Rgb(1, 2, 3));

        let mut xy = Buffer::empty(area);
        xy[(1, 0)].set_fg(Color::Indexed(1));
        apply_theme(
            &mut xy,
            area,
            TerminalTheme::Xylem,
            Color::White,
            Color::Blue,
        );
        assert_eq!((xy[(0, 0)].fg, xy[(0, 0)].bg), (Color::White, Color::Blue));
        assert_eq!(xy[(1, 0)].fg, Color::Indexed(1));
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn own_history_file() {
        let dir = crate::testing::tempdir();
        let history = dir.path().join("state");
        let mut term = Terminal::spawn_shell(
            "bash",
            &["--norc", "--noprofile"],
            dir.path(),
            Some(&history),
        )
        .unwrap();
        term.write(b"echo \"H=$HISTFILE\"\r");
        wait_for(
            &term,
            &format!("H={}", history.join("bash_history").display()),
        );
        assert!(history.is_dir());
        assert_eq!(
            history_env("/usr/bin/fish", &history),
            Some(("fish_history", "xylem".into()))
        );
    }

    #[test]
    fn shell_kinds() {
        assert_eq!(ShellKind::of("/usr/bin/zsh"), ShellKind::Arrays);
        assert_eq!(ShellKind::of("/usr/bin/fish"), ShellKind::Fish);
        assert_eq!(
            ShellKind::of("/bin/sh"),
            if cfg!(windows) {
                ShellKind::Cmd
            } else {
                ShellKind::Posix
            }
        );
    }
}
