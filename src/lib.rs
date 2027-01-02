//! Xylem — text-mode file manager inspired by XTree/ZTreeWin.
//!
//! Usage: `xy [directory]` (default: current directory); `xy --help` for more.
//!
//! The program is this library and a `main.rs` that calls [`main`]. The
//! library exists for the fuzz targets (`fuzz/`), which are programs apart
//! and reach the readers through `fuzz`, compiled only with `cfg(fuzzing)`
//! (and in the tests, which run it over the inputs kept in `fuzz/seeds`).
//! Nothing here is an interface for other programs: it changes with no notice.

// For `fuzz::contained`: a refused allocation as a panic, in the fuzzer only.
#![cfg_attr(fuzzing, feature(alloc_error_hook))]

mod app;
mod archive;
mod bidi;
mod catalog;
mod charset;
mod checksum;
mod chooser;
mod clipboard;
mod compare;
mod config;
mod crash_log;
mod decompress;
mod disk_walk;
mod duplicates;
mod editors;
mod filetype;
#[cfg(any(fuzzing, test))]
pub mod fuzz;
mod fuzzy;
mod git;
mod graphics;
mod help;
mod highlight;
mod icons;
mod index;
mod indexes;
mod info;
mod input;
mod keymap;
mod meta;
mod meta_audio;
mod meta_exif;
mod model;
mod mouse;
mod ops;
mod pane;
mod panic_guard;
mod pathform;
mod picker;
mod platform;
mod players;
mod rclone;
mod reading;
mod remote;
mod scan;
mod search;
mod seek;
mod seek_form;
mod session;
mod settings;
mod shell;
mod state;
mod term;
#[cfg(test)]
mod testing;
mod timeline;
mod ui;
mod update;
mod usage;
mod viewer;
mod watch;

use std::io::{Write, stdout};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{Context, bail};
use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{
    self, Event, KeyboardEnhancementFlags, PopKeyboardEnhancementFlags,
    PushKeyboardEnhancementFlags,
};
use ratatui::crossterm::terminal::{EnterAlternateScreen, LeaveAlternateScreen};
use ratatui::crossterm::{cursor, execute, terminal};

use app::App;

const USAGE: &str = "\
Xylem - text-mode file manager inspired by XTree/ZTreeWin

Usage: xy [--cwd-file FILE] [--chooser-file FILE] [DIRECTORY | FILE | user@host:[PATH] | ssh://[user@]host[:port][/PATH]
          | docker://[user@]container[/PATH]]
       xy [-F] [-s] [-tN] --view FILE... [+LINE | +/TEXT]
       COMMAND | xy [-F] [-s] [-tN] --view - [+LINE | +/TEXT]

Options:
  --view FILE        show FILE in the viewer and nothing else; Q or Esc exits.
                     FILE as - is the standard input (./- is a file named -)
                     With several files, N and P go from one to the other
  +LINE, +/TEXT      with --view: start at that line, or at the first TEXT
  -F                 with --view: a text that fits the screen is written to
                     the terminal and xy ends, with no viewer
  -s                 with --view: several blank lines of a text show as one
  -tN                with --view: a tab stop every N columns (1 to 16; 8)
  --cwd-file FILE    on Alt+Q (quit and change directory), write the current
                     directory to FILE, for a shell function to cd into it
  --chooser-file FILE
                     choose files for another program: Enter writes the
                     tagged files (or the one under the cursor) to FILE, one
                     path per line, and quits with 0; Q or Esc quits with 1
  --chooser-nul      with --chooser-file: end each path with NUL, not a line
  --chooser-one      with --chooser-file: one file, the one under the cursor
  --chooser-dir      with --chooser-file: choose a folder, with Enter in the tree
  --default-config   print a commented configuration file
  --man              show the manual page; redirected, print its source
                     (for `xy --man > ~/.local/share/man/man1/xy.1`)
  --graphics         print what the terminal answers for its graphics, and how
                     pictures are drawn in it (to report a terminal)
  -h, --help         show this help
  -V, --version      show the version";

/// In a terminal, the formatted page through `man` (or groff and a pager);
/// redirected, or without a formatter (Windows), the roff source.
fn show_man_page(page: &str) {
    use std::io::IsTerminal;
    use std::process::{Command, Stdio};

    /// Runs `cmd` with `input` on its stdin; whether it finished well.
    fn feed(cmd: &mut Command, input: &[u8]) -> bool {
        let Ok(mut child) = cmd.stdin(Stdio::piped()).spawn() else {
            return false;
        };
        // A pager quit before the end closes the pipe: not a failure.
        let _ = child.stdin.take().map(|mut stdin| stdin.write_all(input));
        child.wait().is_ok_and(|status| status.success())
    }

    if stdout().is_terminal() {
        // man-db reads the page from stdin with `-l -`.
        if feed(
            Command::new("man").args(["-l", "-"]).stderr(Stdio::null()),
            page.as_bytes(),
        ) {
            return;
        }
        let formatted = Command::new("groff")
            .args(["-man", "-Tutf8"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .and_then(|mut child| {
                if let Some(mut stdin) = child.stdin.take() {
                    stdin.write_all(page.as_bytes())?;
                }
                child.wait_with_output()
            });
        if let Ok(output) = formatted
            && output.status.success()
        {
            let pager = std::env::var("PAGER")
                .ok()
                .filter(|pager| !pager.trim().is_empty())
                .unwrap_or_else(|| "less -R".into());
            let mut words = pager.split_whitespace();
            let shown = words
                .next()
                .is_some_and(|program| feed(Command::new(program).args(words), &output.stdout));
            if !shown {
                let _ = stdout().write_all(&output.stdout);
            }
            return;
        }
    }
    print!("{page}");
}

/// What the command line asks for.
#[derive(Debug, PartialEq)]
enum Invocation {
    /// The file manager, at a directory of this disk or of another machine.
    Run {
        root: Option<PathBuf>,
        remote: Option<remote::Address>,
        cwd_file: Option<PathBuf>,
        /// `--chooser-file FILE`: picking files for another program.
        chooser: Option<chooser::Chooser>,
    },
    /// `--view FILE...`: the viewer on the files, and nothing else.
    View(Vec<PathBuf>, ViewOptions),
    /// `--view -`: the same, on what comes through the standard input.
    ViewStdin(ViewOptions),
    ClipboardDaemon,
    Help,
    Version,
    DefaultConfig,
    Man,
    /// `--graphics`: what the terminal answers for its graphics, printed.
    Graphics,
}

/// Reads the arguments. An option that prints and ends (`--help`...) wins
/// over what came before it, as it always did. The error has no usage text:
/// `main` adds it.
/// What `xy --view` was asked besides the files.
#[derive(Debug, Default, PartialEq)]
struct ViewOptions {
    /// `+LINE` or `+/TEXT`: where the first file starts.
    start: Option<app::ViewStart>,
    /// `-s`: a run of blank lines shows as one.
    squeeze: bool,
    /// `-tN`: the columns of a tab stop.
    tab: Option<usize>,
    /// `-F`: a text that fits the screen is written and the program ends.
    fits: bool,
}

fn parse_args(args: impl Iterator<Item = std::ffi::OsString>) -> Result<Invocation, String> {
    let mut root = None;
    let mut remote = None;
    let mut cwd_file: Option<PathBuf> = None;
    let mut chooser_file: Option<PathBuf> = None;
    let (mut nul, mut one, mut dir) = (false, false, false);
    let mut view: Vec<PathBuf> = Vec::new();
    let mut options = ViewOptions::default();
    let mut args = args;
    while let Some(arg) = args.next() {
        match arg.to_str() {
            Some("--clipboard-daemon") => return Ok(Invocation::ClipboardDaemon),
            Some("--cwd-file") => match args.next() {
                Some(file) => cwd_file = Some(PathBuf::from(file)),
                None => return Err("--cwd-file needs a file name".into()),
            },
            Some("--chooser-file") => match args.next() {
                Some(file) => chooser_file = Some(PathBuf::from(file)),
                None => return Err("--chooser-file needs a file name".into()),
            },
            Some("--chooser-nul") => nul = true,
            Some("--chooser-one") => one = true,
            Some("--chooser-dir") => dir = true,
            // What follows is the file, whatever it looks like: a name that
            // starts with `-` is a name, never an option. `-` alone is the
            // standard input, as in every pager.
            Some("--view") => match args.next() {
                Some(file) => view.push(PathBuf::from(file)),
                None => return Err("--view needs a file name".into()),
            },
            Some("-s") => options.squeeze = true,
            Some("-F") => options.fits = true,
            Some(s) if s.starts_with("-t") && s.len() > 2 => {
                let stop = s[2..]
                    .parse()
                    .ok()
                    .filter(|n| (1..=viewer::TAB_MAX).contains(n));
                match stop {
                    Some(n) => options.tab = Some(n),
                    None => {
                        return Err(format!(
                            "-tN takes a number from 1 to {}: {s}",
                            viewer::TAB_MAX
                        ));
                    }
                }
            }
            Some("-h" | "--help") => return Ok(Invocation::Help),
            Some("-V" | "--version") => return Ok(Invocation::Version),
            Some("--default-config") => return Ok(Invocation::DefaultConfig),
            Some("--man") => return Ok(Invocation::Man),
            Some("--graphics") => return Ok(Invocation::Graphics),
            Some(s) if s.starts_with('-') => return Err(format!("unknown option {s}")),
            // `+120` and `+/text`, as in `most` and `less`. A directory of
            // such a name is `./+120`.
            Some(s) if app::ViewStart::parse(s).is_some() => {
                if options.start.is_some() {
                    return Err("only one +LINE or +/TEXT can be given".into());
                }
                options.start = app::ViewStart::parse(s);
            }
            // After `--view FILE`, one more file: `xy --view a b c`. One that
            // starts with `-` takes a `--view` of its own.
            _ if !view.is_empty() => view.push(PathBuf::from(arg)),
            _ if root.is_some() || remote.is_some() => {
                return Err("only one directory can be given".into());
            }
            Some(text) if remote::Address::parse(text).is_some() => {
                remote = remote::Address::parse(text);
            }
            _ => root = Some(PathBuf::from(arg)),
        }
    }
    let chooser = match chooser_file {
        Some(file) => Some(chooser::Chooser {
            file,
            nul,
            one,
            dir,
        }),
        None => {
            let flags = [
                ("--chooser-nul", nul),
                ("--chooser-one", one),
                ("--chooser-dir", dir),
            ];
            if let Some((flag, _)) = flags.iter().find(|(_, given)| *given) {
                return Err(format!("{flag} goes with --chooser-file"));
            }
            None
        }
    };
    let stdin = view.iter().any(|f| f.as_os_str() == "-");
    match view.len() {
        0 if options.start.is_some() => Err("+LINE and +/TEXT go with --view".into()),
        0 if options != ViewOptions::default() => Err("-s, -tN and -F go with --view".into()),
        // Alt+Q has nowhere to go, and there is no list to start at.
        1.. if root.is_some() || remote.is_some() || cwd_file.is_some() || chooser.is_some() => {
            Err("--view takes files and nothing else".into())
        }
        1 if stdin => Ok(Invocation::ViewStdin(options)),
        // One input to read to its end before anything shows.
        2.. if stdin => Err("--view - goes with no other file".into()),
        1.. => Ok(Invocation::View(view, options)),
        0 => Ok(Invocation::Run {
            root,
            remote,
            cwd_file,
            chooser,
        }),
    }
}

/// `xy --view FILE` (docs/plans/cli-view.md): the viewer on `file`, read as
/// V reads it, and back to the shell when it closes. What is wrong with the
/// name is said before the terminal changes.
fn view(files: &[PathBuf], options: ViewOptions) -> anyhow::Result<()> {
    // In the middle of a pipe, or with the output in a file, there is no
    // screen to show anything on: the bytes go through, as with any pager.
    if !std::io::IsTerminal::is_terminal(&stdout()) {
        return view_to_output(files);
    }
    remove_stale_run_dirs();
    let (paths, label) = match files {
        [_, ..] => {
            // Every name, before the terminal changes.
            let mut paths = Vec::with_capacity(files.len());
            for file in files {
                let path = crate::platform::canonicalize(file)
                    .with_context(|| format!("cannot view {}", file.display()))?;
                if path.is_dir() {
                    bail!("{} is a directory", file.display());
                }
                paths.push(path);
            }
            (paths, None)
        }
        [] => {
            let (path, cut) = stdin_to_file().inspect_err(|_| remove_run_dir())?;
            let label = if cut {
                format!("(standard input, cut at {} MiB)", STDIN_MAX >> 20)
            } else {
                "(standard input)".to_string()
            };
            (vec![path], Some(label))
        }
    };
    viewer::set_pager_text(options.tab, options.squeeze);
    // `-F`: a text that fits the screen needs no viewer.
    if options.fits
        && let [path] = paths.as_slice()
        && let Some(lines) = text_that_fits(path, options.squeeze)
    {
        let written = write_lines(&lines);
        if label.is_some() {
            remove_run_dir();
        }
        return written.context("cannot write to the terminal");
    }
    // The App wants a directory; its list is never shown.
    let root = paths[0]
        .parent()
        .map_or_else(|| PathBuf::from("/"), PathBuf::from);
    let (config, config_error) = config::Config::load();
    let mut app = App::new(root);
    app.session = session::Session::detect();
    // `load` already validated; with an error in the file, `config` is the defaults.
    let _ = app.apply_config(&config);
    app.config_file = config::Config::path();
    app.config_error = config_error.clone();
    app.history_file = state::history_path();
    if let Some(path) = &app.history_file {
        let state = state::load_state(path);
        app.history = state.history;
        app.bookmarks = state.bookmarks;
    }
    // `try_init` also installs a panic hook that restores the terminal. It
    // fails with no terminal to read the keys from (a job of cron).
    let mut terminal = match ratatui::try_init() {
        Ok(terminal) => terminal,
        Err(e) => {
            ratatui::restore();
            if label.is_some() {
                remove_run_dir();
            }
            return Err(e).context("--view needs a terminal for its keys");
        }
    };
    let mut keyboard = Keyboard::detect();
    let mut mouse = Mouse::new();
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if !panic_guard::active() {
            graphics::forget();
            previous(info);
            crash_log::record(info);
        }
    }));
    // Before the file is read: an image is prepared for what the terminal draws.
    graphics::set_grid(app.options.blocks.grid());
    graphics::detect(app.options.pictures);
    app.view_label = label;
    app.view_start = options.start;
    app.view_files(paths);
    let result = run(&mut terminal, &mut app, &mut keyboard, &mut mouse);
    graphics::forget();
    mouse.restore();
    keyboard.restore();
    ratatui::restore();
    remove_run_dir();
    result?;
    // Nobody saw it on the screen: the viewer covered it.
    if let Some(error) = config_error {
        eprintln!("xy: {error}");
    }
    // A key clears the message, and so does closing the viewer with one:
    // what is left is why there was no viewer, or why it went.
    if let Some(why) = app.message.take() {
        bail!("{why}");
    }
    Ok(())
}

/// `xy -F --view FILE`: the lines of `path` when it is a text that fits the
/// screen (`viewer::log::lines_that_fit`), with one row left for the prompt
/// of the shell. `None` for a table, for what is not plainly a text, for
/// what does not fit, and where the size of the screen is not known: all of
/// that opens in the viewer.
fn text_that_fits(path: &std::path::Path, squeeze: bool) -> Option<Vec<viewer::log::AnsiLine>> {
    use std::io::Read;
    if viewer::tabular_loader::is_tabular_candidate(path) {
        return None;
    }
    let (cols, rows) = terminal::size().ok()?;
    // One byte more than can fit, to tell a longer file.
    let most = viewer::log::FIT_MAX as u64 + 1;
    let mut data = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(most)
        .read_to_end(&mut data)
        .ok()?;
    viewer::log::lines_that_fit(
        &data,
        squeeze,
        usize::from(cols),
        usize::from(rows).saturating_sub(1),
    )
}

/// Writes to the terminal the lines `text_that_fits` gave, each piece in its
/// color. The lines carry no sequence of their own: the only ones written
/// here are the colors, through crossterm.
fn write_lines(lines: &[viewer::log::AnsiLine]) -> std::io::Result<()> {
    use ratatui::crossterm::queue;
    use ratatui::crossterm::style::{Color, Print, ResetColor, SetForegroundColor};
    let mut out = stdout().lock();
    for line in lines {
        for (color, piece) in line {
            match *color {
                Some((r, g, b)) => queue!(
                    out,
                    SetForegroundColor(Color::Rgb { r, g, b }),
                    Print(piece),
                    ResetColor
                )?,
                None => queue!(out, Print(piece))?,
            }
        }
        queue!(out, Print("\n"))?;
    }
    out.flush()
}

/// How much of the standard input `xy --view -` keeps.
const STDIN_MAX: u64 = 512 << 20;

/// The folders that earlier runs left behind, when they ended without
/// removing theirs: gone at the start of this one.
fn remove_stale_run_dirs() {
    if let Some(base) = platform::cache_dir() {
        platform::remove_stale_run_dirs(&base);
    }
}

/// The folder of this run, with what was extracted or kept in it.
fn remove_run_dir() {
    if let Some(base) = platform::cache_dir() {
        let _ = std::fs::remove_dir_all(platform::run_dir_path(&base));
    }
}

/// `xy --view -`: the standard input, read to its end into a file of this
/// run's folder (the user's own, removed on exit), so the viewer reads it as
/// any file of this disk, through the same readers and limits. Whether it
/// was cut at [`STDIN_MAX`]. It is read before the terminal changes: Ctrl+C
/// still stops a command that never ends.
fn stdin_to_file() -> anyhow::Result<(PathBuf, bool)> {
    use std::io::{IsTerminal, Read};
    let stdin = std::io::stdin();
    if stdin.is_terminal() {
        bail!("--view - reads the standard input, which is the terminal: COMMAND | xy --view -");
    }
    let path = platform::run_dir()
        .context("cannot keep the standard input")?
        .join("stdin");
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut file = options
        .open(&path)
        .context("cannot keep the standard input")?;
    let read = std::io::copy(&mut stdin.lock().take(STDIN_MAX + 1), &mut file)
        .context("cannot read the standard input")?;
    let cut = read > STDIN_MAX;
    if cut {
        file.set_len(STDIN_MAX)
            .context("cannot keep the standard input")?;
    }
    drop(file);
    // A table has no name to be told by: the kept file takes the extension
    // its bytes say, and the viewer reads it as that table.
    if let Some(extension) = table_extension(&path) {
        let named = path.with_extension(extension);
        if std::fs::rename(&path, &named).is_ok() {
            return Ok((named, cut));
        }
    }
    Ok((path, cut))
}

/// The extension of the table kept in `path`, by its first and last bytes
/// (`tabular_loader::extension_of_bytes`); `None` for anything else, and
/// for a file that cannot be read again.
fn table_extension(path: &std::path::Path) -> Option<&'static str> {
    use std::io::{Read, Seek, SeekFrom};
    use viewer::tabular_loader::{SNIFF, extension_of_bytes};
    let mut file = std::fs::File::open(path).ok()?;
    let size = file.metadata().ok()?.len();
    let mut head = Vec::with_capacity(SNIFF);
    Read::by_ref(&mut file)
        .take(SNIFF as u64)
        .read_to_end(&mut head)
        .ok()?;
    let mut tail = Vec::with_capacity(SNIFF);
    file.seek(SeekFrom::Start(size.saturating_sub(SNIFF as u64)))
        .ok()?;
    file.take(SNIFF as u64).read_to_end(&mut tail).ok()?;
    extension_of_bytes(&head, &tail)
}

/// `xy --view` with its output in a pipe or in a file: the files, or the
/// standard input, copied to the output as they are, as `most`, `less` and
/// `more` do. Nothing of the viewer applies (`+LINE`, `-s`, `-tN`, what
/// reads a table or a PDF). The names are all checked first, so that half an
/// output is not written before a wrong name is said. A reader that leaves
/// early (`| head`) is no error.
fn view_to_output(files: &[PathBuf]) -> anyhow::Result<()> {
    use std::io::ErrorKind::BrokenPipe;
    let mut opened = Vec::with_capacity(files.len());
    for file in files {
        if file.is_dir() {
            bail!("{} is a directory", file.display());
        }
        let handle =
            std::fs::File::open(file).with_context(|| format!("cannot view {}", file.display()))?;
        opened.push((file, handle));
    }
    let mut out = stdout().lock();
    let done = |copied: std::io::Result<u64>, out: &mut std::io::StdoutLock| match copied
        .and_then(|_| out.flush())
    {
        Err(e) if e.kind() != BrokenPipe => Err(e),
        _ => Ok(()),
    };
    if opened.is_empty() {
        let stdin = std::io::stdin();
        if std::io::IsTerminal::is_terminal(&stdin) {
            bail!(
                "--view - reads the standard input, which is the terminal: COMMAND | xy --view -"
            );
        }
        let copied = std::io::copy(&mut stdin.lock(), &mut out);
        return done(copied, &mut out).context("cannot copy the standard input");
    }
    for (file, mut handle) in opened {
        let copied = std::io::copy(&mut handle, &mut out);
        done(copied, &mut out).with_context(|| format!("cannot copy {}", file.display()))?;
    }
    Ok(())
}

/// The whole program: what `xy` runs.
pub fn main() -> anyhow::Result<()> {
    // The processes that read a PDF, read a table and lay out a book for the
    // viewer (docs/plans/viewer-pdf.md, table-worker.md,
    // viewer-ebook-graphic.md): before anything
    // else, so they touch no terminal and no configuration.
    let mut args = std::env::args_os().skip(1);
    let first = args.next();
    if first.as_deref() == Some(std::ffi::OsStr::new(viewer::pdf::worker::ARG)) {
        std::process::exit(viewer::pdf::worker::run(args));
    }
    if first.as_deref() == Some(std::ffi::OsStr::new(viewer::worker::sandbox::CHECK_ARG)) {
        std::process::exit(viewer::worker::sandbox::check());
    }
    if first.as_deref() == Some(std::ffi::OsStr::new(viewer::table_worker::worker::ARG)) {
        std::process::exit(viewer::table_worker::worker::run(args));
    }
    if first.as_deref() == Some(std::ffi::OsStr::new(viewer::image_worker::worker::ARG)) {
        std::process::exit(viewer::image_worker::worker::run(args));
    }
    if first.as_deref() == Some(std::ffi::OsStr::new(viewer::report_worker::worker::ARG)) {
        std::process::exit(viewer::report_worker::worker::run(args));
    }
    if first.as_deref() == Some(std::ffi::OsStr::new(viewer::typeset::worker::ARG)) {
        std::process::exit(viewer::typeset::worker::run(args));
    }
    // Run by ssh as SSH_ASKPASS for a connection Xylem started: the question
    // is the only argument, and the answer goes to stdout.
    if std::env::var_os(remote::askpass::DIR_VAR).is_some() {
        let question = std::env::args().nth(1).unwrap_or_default();
        std::process::exit(remote::askpass::run(&question));
    }
    let (root, remote_address, cwd_file, chooser) = match parse_args(std::env::args_os().skip(1))
        .map_err(|e| anyhow::anyhow!("{e}\n\n{USAGE}"))?
    {
        Invocation::ClipboardDaemon => {
            let _ = clipboard::run_daemon();
            return Ok(());
        }
        Invocation::Help => {
            let config =
                config::Config::path().map_or_else(|| "-".into(), |p| p.display().to_string());
            println!(
                "{USAGE}\n\nConfiguration: {config}\nInside Xylem, F1 (or Alt+H) opens the help about what you are doing."
            );
            return Ok(());
        }
        Invocation::Version => {
            println!("xy {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        Invocation::DefaultConfig => {
            print!("{}", config::DEFAULT_CONFIG);
            return Ok(());
        }
        Invocation::Man => {
            let (config, _) = config::Config::load();
            let lang = help::resolve_language(&config.options.help_language);
            show_man_page(&help::man_page_in(&lang));
            return Ok(());
        }
        Invocation::Graphics => {
            let (config, _) = config::Config::load();
            // In raw mode, for the answer to come without Enter and without
            // showing; the report is printed after it is left.
            let raw = terminal::enable_raw_mode().is_ok();
            graphics::set_grid(config.options.blocks.grid());
            let report = graphics::report(config.options.pictures);
            if raw {
                let _ = terminal::disable_raw_mode();
            }
            print!("{report}");
            return Ok(());
        }
        Invocation::View(files, options) => return view(&files, options),
        Invocation::ViewStdin(options) => return view(&[], options),
        Invocation::Run {
            root,
            remote,
            cwd_file,
            chooser,
        } => (root, remote, cwd_file, chooser),
    };
    let root = match root {
        Some(path) => path,
        None => std::env::current_dir().context("cannot read current directory")?,
    };
    // The place may be a file (a file manager's "Open with", the desktop
    // portal's suggestion): its folder opens with the cursor on it
    // (docs/plans/chooser-file.md).
    let (root, start_file) = match chooser::start_at(&root) {
        Some((dir, name)) => (dir, Some(name)),
        None => (root, None),
    };
    let root = crate::platform::canonicalize(&root)
        .with_context(|| format!("cannot open {}", root.display()))?;
    if !root.is_dir() {
        bail!("{} is not a directory", root.display());
    }

    let migrated = platform::migrate_from_xt();
    remove_stale_run_dirs();
    let (config, config_error) = config::Config::load();
    let mut app = App::new(root);
    // Before the config: the key map it builds puts Choose on Enter.
    app.chooser = chooser.clone();
    app.session = session::Session::detect();
    app.start_sort(config.options.initial_sort());
    app.display = config.options.file_display;
    // `load` already validated; with an error in the file, `config` is the defaults.
    let _ = app.apply_config(&config);
    // After the sort and the options of the config, which make the list.
    if let Some(name) = &start_file {
        app.start_at_file(name);
    }
    app.config_file = config::Config::path();
    app.config_error = config_error.clone();
    app.message = config_error.or_else(|| {
        let (from, to) = migrated.first()?;
        Some(format!(
            "xt is now Xylem: moved {} to {}",
            from.display(),
            to.display()
        ))
    });
    // Not over a connection that may ask for a password at once; nor in the
    // e2e tests, which type at once.
    let splash = config.options.splash
        && remote_address.is_none()
        && std::env::var_os("XY_NO_SPLASH").is_none();
    if let Some(address) = remote_address
        && let Err(e) = app.connect(address)
    {
        app.message = Some(e);
    }
    app.history_file = state::history_path();
    if let Some(path) = &app.history_file {
        let state = state::load_state(path);
        app.history = state.history;
        app.bookmarks = state.bookmarks;
        app.queries = state::usable_queries(state.queries);
    }
    // `init` also installs a panic hook that restores the terminal.
    let mut terminal = ratatui::init();
    let mut keyboard = Keyboard::detect();
    let mut mouse = Mouse::new();
    if splash {
        app.splash = Some(Instant::now() + app::SPLASH);
    }
    // Only in a terminal (`xy` with its output redirected is not a person).
    app.update_state = update::state_path();
    if update::ENABLED && std::io::IsTerminal::is_terminal(&stdout()) {
        app.start_update_check(update::decide(
            config.options.check_updates,
            std::env::var_os(update::ENV_VAR),
        ));
    }
    // Outermost hook: while `panic_guard::catch` runs, a caught panic must
    // not trigger the hooks that restore the terminal.
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if !panic_guard::active() {
            graphics::forget();
            previous(info);
            crash_log::record(info);
        }
    }));
    let result = run(&mut terminal, &mut app, &mut keyboard, &mut mouse);
    graphics::forget();
    mouse.restore();
    keyboard.restore();
    ratatui::restore();
    // Files extracted from ZIP/TAR to open with O, the terminal's script.
    if let Some(base) = platform::cache_dir() {
        let _ = std::fs::remove_dir_all(platform::run_dir_path(&base));
    }
    // Alt+Q: leaves the directory for the shell function to cd into.
    if let Some(dir) = &app.quit_dir {
        match &cwd_file {
            Some(file) => std::fs::write(file, dir.as_os_str().as_encoded_bytes())
                .with_context(|| format!("cannot write {}", file.display()))?,
            None => eprintln!(
                "xy: Alt+Q changes the shell's directory only through a shell function \
                 using --cwd-file (see the README)"
            ),
        }
    }
    result?;
    // xy --chooser-file: 0 with the paths written, 1 with nothing chosen, 2
    // when FILE cannot be written (docs/plans/chooser-file.md).
    if let Some(chooser) = &chooser {
        let Some(paths) = &app.chosen else {
            std::process::exit(1);
        };
        if let Err(e) = chooser::write(&chooser.file, paths, chooser.nul) {
            eprintln!("xy: cannot write {}: {e}", chooser.file.display());
            std::process::exit(2);
        }
    }
    Ok(())
}

/// Kitty keyboard protocol, when the terminal supports it (kitty,
/// WezTerm, foot, Ghostty, Alacritty...).
///
/// - Simple mode: Ctrl+M arrives separately from Enter and Esc is no longer
///   ambiguous. Used while a prompt is open, so typing
///   (accents, dead keys) keeps working as usual.
/// - Full mode: the terminal also reports when each key is pressed
///   and released, including bare Ctrl and Alt; this is what allows switching the menu
///   while Ctrl/Alt is held, as in ZTree.
///
/// Without support (e.g. VTE terminals like Terminator), none of this is enabled.
struct Keyboard {
    supported: bool,
    full: bool,
}

impl Keyboard {
    const SIMPLE: KeyboardEnhancementFlags = KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES;
    const FULL: KeyboardEnhancementFlags = KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
        .union(KeyboardEnhancementFlags::REPORT_EVENT_TYPES)
        .union(KeyboardEnhancementFlags::REPORT_ALL_KEYS_AS_ESCAPE_CODES)
        .union(KeyboardEnhancementFlags::REPORT_ALTERNATE_KEYS);

    fn detect() -> Self {
        let supported = terminal::supports_keyboard_enhancement().unwrap_or(false)
            && execute!(stdout(), PushKeyboardEnhancementFlags(Self::SIMPLE)).is_ok();
        if supported {
            // If the program panics, turn the protocol off before ratatui's
            // hook restores the terminal; otherwise the shell would keep
            // receiving strange key codes. Popping once too often is
            // harmless.
            let previous = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                let _ = execute!(stdout(), PopKeyboardEnhancementFlags);
                let _ = execute!(stdout(), PopKeyboardEnhancementFlags);
                previous(info);
            }));
        }
        Keyboard {
            supported,
            full: false,
        }
    }

    /// Enables full mode outside prompts and disables it inside them.
    fn sync(&mut self, app: &mut App) -> std::io::Result<()> {
        // In the terminal or framed editor, typing must reach the program as
        // usual (accents, dead keys).
        let want_full = self.supported
            && app.prompt.is_none()
            && !app.terminal_focus
            && app.editor_pty.is_none();
        if want_full == self.full {
            return Ok(());
        }
        if want_full {
            execute!(stdout(), PushKeyboardEnhancementFlags(Self::FULL))?;
        } else {
            execute!(stdout(), PopKeyboardEnhancementFlags)?;
        }
        self.full = want_full;
        // In simple mode the release of Ctrl/Alt is not reported.
        app.held = None;
        Ok(())
    }

    fn restore(&mut self) {
        if self.full {
            let _ = execute!(stdout(), PopKeyboardEnhancementFlags);
        }
        if self.supported {
            let _ = execute!(stdout(), PopKeyboardEnhancementFlags);
        }
        self.full = false;
    }

    /// Returns to simple mode after a `restore` (e.g. on coming back from the editor).
    fn resume(&mut self) {
        if self.supported {
            let _ = execute!(stdout(), PushKeyboardEnhancementFlags(Self::SIMPLE));
        }
    }
}

/// The mouse, when the option is on (docs/plans/mouse.md): turned on and off
/// as the option changes, off while another program has the terminal, and
/// sent again when it gives the terminal back, since that program (vim,
/// less) may have turned it off on leaving.
struct Mouse {
    on: bool,
}

impl Mouse {
    fn new() -> Self {
        // A panic with the mouse on would leave the shell receiving the
        // clicks as text. Turning it off when it was not on is harmless.
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let _ = mouse::disable(&mut stdout());
            previous(info);
        }));
        Mouse { on: false }
    }

    fn sync(&mut self, app: &App) -> std::io::Result<()> {
        let want = app.options.mouse;
        if want == self.on {
            return Ok(());
        }
        if want {
            mouse::enable(&mut stdout())?;
        } else {
            mouse::disable(&mut stdout())?;
        }
        self.on = want;
        Ok(())
    }

    fn restore(&mut self) {
        if self.on {
            let _ = mouse::disable(&mut stdout());
        }
    }

    /// After a `restore`: on again if it was on.
    fn resume(&mut self) {
        if self.on {
            let _ = mouse::enable(&mut stdout());
        }
    }
}

/// Hands the terminal to an external program (editor, command) and takes it
/// back when it finishes.
fn run_external(
    terminal: &mut DefaultTerminal,
    keyboard: &mut Keyboard,
    mouse: &mut Mouse,
    ext: &shell::External,
    editor_theme: bool,
) -> std::io::Result<std::process::ExitStatus> {
    mouse.restore();
    keyboard.restore();
    terminal::disable_raw_mode()?;
    execute!(stdout(), LeaveAlternateScreen, cursor::Show)?;

    let theme = (ext.file.is_some() && editor_theme)
        .then(|| app::write_vim_theme(false))
        .flatten();
    let script = theme.as_ref().map(|(_, s)| s.as_path());
    let status = ext.command_with_theme(script).status();
    if let Some((dir, _)) = theme {
        let _ = std::fs::remove_dir_all(dir);
    }
    if ext.wait {
        print!("\n[Xylem] Press Enter to return to Xylem...");
        let _ = stdout().flush();
        let _ = std::io::stdin().read_line(&mut String::new());
    }

    execute!(stdout(), EnterAlternateScreen)?;
    terminal::enable_raw_mode()?;
    keyboard.resume();
    mouse.resume();
    graphics::wiped();
    terminal.clear()?;
    status
}

/// Ctrl+Z in `xy --view`: the terminal goes back to the shell and the
/// program stops, with its whole group, as the terminal itself would stop
/// it; it goes on from here when the shell continues it (`fg`).
#[cfg(unix)]
fn suspend(
    terminal: &mut DefaultTerminal,
    keyboard: &mut Keyboard,
    mouse: &mut Mouse,
) -> std::io::Result<()> {
    use nix::sys::signal::{Signal, kill};
    mouse.restore();
    keyboard.restore();
    graphics::forget();
    terminal::disable_raw_mode()?;
    execute!(stdout(), LeaveAlternateScreen, cursor::Show)?;
    let _ = kill(nix::unistd::Pid::from_raw(0), Signal::SIGTSTP);
    execute!(stdout(), EnterAlternateScreen)?;
    terminal::enable_raw_mode()?;
    keyboard.resume();
    mouse.resume();
    terminal.clear()
}

fn run(
    terminal: &mut DefaultTerminal,
    app: &mut App,
    keyboard: &mut Keyboard,
    mouse: &mut Mouse,
) -> anyhow::Result<()> {
    // Without inotify (limit exhausted, unsupported system), there is just no
    // automatic refresh.
    let mut watcher = watch::Watcher::new().ok();
    let mut redraw = true;
    let mut last_fs_check = Instant::now();
    // The window has the focus: it was just opened from it.
    let mut focused = true;
    while !app.should_quit {
        // `xy --view`: the viewer closed, by whatever way.
        if app.view_only_over() {
            break;
        }
        keyboard.sync(app)?;
        mouse.sync(app)?;
        // Once, and again if the option is turned on later: no key is being
        // read here, so the terminal's answer is.
        graphics::set_grid(app.options.blocks.grid());
        graphics::detect(app.options.pictures);
        if let Some(w) = &mut watcher {
            let dirs = if app.options.auto_refresh {
                app.watched_dirs()
            } else {
                Default::default()
            };
            w.watch_only(dirs);
        }
        app.refresh_git();
        // A connection being made: ssh's questions and the result.
        app.poll_connection();
        app.poll_opening();
        app.apply_reads();
        app.splash_tick(Instant::now());
        app.update_tick();
        redraw |= app.terminal_tick();
        redraw |= app.editor_tick();
        redraw |= app.table_tick();
        app.apply_view_start();
        if redraw {
            graphics::begin_frame();
            terminal.draw(|frame| {
                ui::draw(frame, app);
                graphics::finish(frame.buffer_mut());
            })?;
            graphics::end_frame();
        }
        redraw = true;
        // With work in progress (log, copy...), don't block waiting for a key:
        // process a chunk and redraw the progress.
        if app.busy() && !event::poll(KEY_CHECK)? {
            app.tick(Duration::from_millis(50));
            // A remote edit's file came: its editor.
            start_external(terminal, app, keyboard, mouse);
            continue;
        }
        // Idle, wait for a key for up to half a second; in the meantime,
        // apply the changes seen on disk (batched, so a large copy
        // done by another program doesn't trigger a reread per file).
        // With the terminal or framed editor on screen, wake up often to show
        // what the program writes, but redraw only when it writes something.
        let in_pty = app.terminal_focus || app.editor_pty.is_some();
        let wait = if in_pty {
            15
        } else if app.splash.is_some()
            || app.connecting.is_some()
            || app.opening.is_some()
            || app.reading()
            || app.reading_table()
        {
            100
        } else if app.options.clock_seconds {
            // Wake right after the next second turns, so the clock ticks
            // evenly.
            let into = u64::from(chrono::Local::now().timestamp_subsec_millis()).min(999);
            (1000 - into + 5).min(500)
        } else {
            500
        };
        let waited = wait_event(app, Duration::from_millis(wait), focused)?;
        if waited == Waited::Held {
            continue;
        }
        if waited == Waited::Timeout {
            redraw = !in_pty;
            if last_fs_check.elapsed() >= Duration::from_millis(500) {
                last_fs_check = Instant::now();
                if let Some(w) = &watcher {
                    app.fs_changed(w.changed_dirs());
                }
                redraw = true;
            }
            continue;
        }
        // Press, repeat and release: the App decides which to use.
        match event::read()? {
            // A pager stops as any program of the shell does; `fg` brings it
            // back. In the file manager Ctrl+Z is Oops.
            #[cfg(unix)]
            Event::Key(key)
                if app.view_only
                    && app.viewer.is_some()
                    && app.prompt.is_none()
                    && key.kind == event::KeyEventKind::Press
                    && key.code == event::KeyCode::Char('z')
                    && key.modifiers == event::KeyModifiers::CONTROL =>
            {
                suspend(terminal, keyboard, mouse)?;
            }
            Event::Key(key) => app.handle_key(key),
            // The pointer moving with no button held: nothing to redraw
            // (Windows reports it; Unix does not ask for it).
            Event::Mouse(m) if m.kind == event::MouseEventKind::Moved => {
                redraw = false;
                continue;
            }
            Event::Mouse(m) => app.handle_mouse(m, Instant::now()),
            Event::FocusGained => focused = true,
            // A Ctrl or Alt held into another window is not released here.
            Event::FocusLost => {
                focused = false;
                app.held = None;
            }
            _ => {}
        }
        start_external(terminal, app, keyboard, mouse);
    }
    Ok(())
}

/// How long the loop looks for a key between two chunks of work. Not zero:
/// with `use-dev-tty`, crossterm 0.29 reads the terminal only while time is
/// left (`while !leftover.is_zero()`), so a poll of zero never sees a key
/// that came after the work began; Esc did not stop a log, and what was
/// typed in a box appeared only at its end. One millisecond against the
/// 50 of a chunk.
const KEY_CHECK: Duration = Duration::from_millis(1);

/// How a wait for an event ended.
#[derive(PartialEq)]
enum Waited {
    Event,
    /// Ctrl or Alt was pressed or released (Windows): the footer changes.
    Held,
    Timeout,
}

/// Waits up to `wait` for an event.
///
/// On Windows the menu that shows while Ctrl or Alt is held cannot come from
/// the keys (crossterm drops Ctrl and Alt alone, and their release): the
/// keyboard is asked every 16 ms (a frame at 60 Hz: 50 ms could be felt)
/// instead, while the window has the focus.
/// Not in a prompt, the terminal or the framed editor, the places where the
/// kitty protocol's full mode is off elsewhere.
fn wait_event(app: &mut App, wait: Duration, focused: bool) -> std::io::Result<Waited> {
    #[cfg(windows)]
    {
        let asks =
            focused && app.prompt.is_none() && !app.terminal_focus && app.editor_pty.is_none();
        let start = Instant::now();
        loop {
            let held = if asks {
                let (ctrl, alt) = platform::ctrl_alt_down();
                App::held_menu(ctrl, alt)
            } else {
                None
            };
            if held != app.held {
                app.held = held;
                return Ok(Waited::Held);
            }
            if !asks {
                break;
            }
            let left = wait.saturating_sub(start.elapsed());
            if left.is_zero() {
                return Ok(Waited::Timeout);
            }
            if event::poll(left.min(Duration::from_millis(16)))? {
                return Ok(Waited::Event);
            }
        }
    }
    #[cfg(not(windows))]
    let _ = (&app, focused);
    Ok(if event::poll(wait)? {
        Waited::Event
    } else {
        Waited::Timeout
    })
}

/// Runs the program a key asked for (or a remote edit, once its file is
/// here), framed or with the whole terminal.
fn start_external(
    terminal: &mut DefaultTerminal,
    app: &mut App,
    keyboard: &mut Keyboard,
    mouse: &mut Mouse,
) {
    // Starting a program over a framed editor would kill it: it waits.
    if app.editor_pty.is_some() {
        return;
    }
    let Some(ext) = app.external.take() else {
        return;
    };
    let player = std::mem::take(&mut app.playing);
    if std::mem::take(&mut app.playing_whole) {
        // A video with the whole terminal: the pictures it leaves there are
        // not those Xylem knows.
        let result = run_external(terminal, keyboard, mouse, &ext, false);
        graphics::forget();
        app.message = match result {
            Ok(status) if status.success() => None,
            Ok(status) => Some(format!("The player finished with {status}")),
            Err(e) => Some(format!("Cannot start the player: {e}")),
        };
        return;
    }
    let backgrounded = !player && ext.line.to_string_lossy().trim_end().ends_with('&');
    if ext.file.is_some() && app.options.editor_in_frame && !backgrounded {
        if let Err(e) = app.start_framed(ext, player) {
            if player {
                app.message = Some(format!("Cannot start the player: {e}"));
                return;
            }
            // A remote edit's copy, unchanged, goes.
            app.after_remote_edit();
            app.message = Some(format!("Cannot start editor: {e}"));
        }
    } else {
        let result = run_external(terminal, keyboard, mouse, &ext, app.options.editor_theme);
        app.after_external(result);
    }
}

#[cfg(test)]
mod cli_tests {
    use super::*;

    #[test]
    fn the_key_check_between_chunks_waits_a_little() {
        // A poll of zero reads nothing from the terminal (see KEY_CHECK).
        assert!(!KEY_CHECK.is_zero());
        assert!(KEY_CHECK <= Duration::from_millis(5));
    }

    fn parse(args: &[&str]) -> Result<Invocation, String> {
        parse_args(args.iter().map(std::ffi::OsString::from))
    }

    #[test]
    fn no_argument_is_the_file_manager_here() {
        assert_eq!(
            parse(&[]),
            Ok(Invocation::Run {
                root: None,
                remote: None,
                cwd_file: None,
                chooser: None,
            })
        );
    }

    #[test]
    fn a_directory_and_cwd_file() {
        assert_eq!(
            parse(&["--cwd-file", "out", "some/dir"]),
            Ok(Invocation::Run {
                root: Some(PathBuf::from("some/dir")),
                remote: None,
                cwd_file: Some(PathBuf::from("out")),
                chooser: None,
            })
        );
        assert_eq!(
            parse(&["--cwd-file"]),
            Err("--cwd-file needs a file name".into())
        );
        assert_eq!(
            parse(&["a", "b"]),
            Err("only one directory can be given".into())
        );
        assert_eq!(parse(&["--nope"]), Err("unknown option --nope".into()));
    }

    fn chooser(file: &str, nul: bool, one: bool, dir: bool) -> Option<chooser::Chooser> {
        Some(chooser::Chooser {
            file: PathBuf::from(file),
            nul,
            one,
            dir,
        })
    }

    #[test]
    fn the_chooser_and_its_options() {
        let run = |chooser| {
            Ok(Invocation::Run {
                root: None,
                remote: None,
                cwd_file: None,
                chooser,
            })
        };
        assert_eq!(
            parse(&["--chooser-file", "out"]),
            run(chooser("out", false, false, false))
        );
        // In any order, before or after the file.
        assert_eq!(
            parse(&["--chooser-nul", "--chooser-file", "out", "--chooser-one"]),
            run(chooser("out", true, true, false))
        );
        assert_eq!(
            parse(&["--chooser-dir", "--chooser-file", "out"]),
            run(chooser("out", false, false, true))
        );
        // What follows is the file, whatever it looks like.
        assert_eq!(
            parse(&["--chooser-file", "--chooser-nul"]),
            run(chooser("--chooser-nul", false, false, false))
        );
        // With a place to start and Alt+Q's file.
        assert_eq!(
            parse(&["--cwd-file", "cwd", "--chooser-file", "out", "dir"]),
            Ok(Invocation::Run {
                root: Some(PathBuf::from("dir")),
                remote: None,
                cwd_file: Some(PathBuf::from("cwd")),
                chooser: chooser("out", false, false, false),
            })
        );
    }

    #[test]
    fn chooser_options_need_the_chooser_file() {
        assert_eq!(
            parse(&["--chooser-file"]),
            Err("--chooser-file needs a file name".into())
        );
        for flag in ["--chooser-nul", "--chooser-one", "--chooser-dir"] {
            assert_eq!(
                parse(&[flag]),
                Err(format!("{flag} goes with --chooser-file"))
            );
        }
        assert_eq!(
            parse(&["--view", "a.txt", "--chooser-file", "out"]),
            Err("--view takes files and nothing else".into())
        );
        assert_eq!(
            parse(&["--chooser-file", "out", "--view", "a.txt"]),
            Err("--view takes files and nothing else".into())
        );
    }

    #[test]
    fn a_remote_address_is_not_a_directory() {
        let Ok(Invocation::Run { root, remote, .. }) = parse(&["user@host:/srv"]) else {
            panic!("not a run");
        };
        assert_eq!(root, None);
        assert!(remote.is_some());
    }

    #[test]
    fn the_options_that_print_and_end() {
        assert_eq!(parse(&["-h"]), Ok(Invocation::Help));
        assert_eq!(parse(&["--help"]), Ok(Invocation::Help));
        assert_eq!(parse(&["-V"]), Ok(Invocation::Version));
        assert_eq!(parse(&["--version"]), Ok(Invocation::Version));
        assert_eq!(parse(&["--default-config"]), Ok(Invocation::DefaultConfig));
        assert_eq!(parse(&["--man"]), Ok(Invocation::Man));
        assert_eq!(parse(&["--graphics"]), Ok(Invocation::Graphics));
        // -F goes with --view, before it or after the name.
        for args in [["-F", "--view", "a.txt"], ["--view", "a.txt", "-F"]] {
            let Ok(Invocation::View(_, options)) = parse(&args) else {
                panic!("{args:?}");
            };
            assert!(options.fits && !options.squeeze);
        }
        assert_eq!(parse(&["-F"]), Err("-s, -tN and -F go with --view".into()));
        assert_eq!(
            parse(&["--clipboard-daemon"]),
            Ok(Invocation::ClipboardDaemon)
        );
        // As before `--view` existed: the first of them that is met wins.
        assert_eq!(parse(&["some/dir", "--help"]), Ok(Invocation::Help));
    }

    #[test]
    fn view_takes_one_file_or_several() {
        assert_eq!(
            parse(&["--view", "a.txt"]),
            Ok(Invocation::View(
                vec![PathBuf::from("a.txt")],
                ViewOptions::default()
            ))
        );
        assert_eq!(parse(&["--view"]), Err("--view needs a file name".into()));
        let two = || vec![PathBuf::from("a.txt"), PathBuf::from("-b")];
        // After the first, a name is a file; one that starts with `-` takes
        // a `--view` of its own.
        assert_eq!(
            parse(&["--view", "a.txt", "--view", "-b"]),
            Ok(Invocation::View(two(), ViewOptions::default()))
        );
        assert_eq!(
            parse(&["--view", "a.txt", "user@host:/srv", "some/dir"]),
            Ok(Invocation::View(
                vec![
                    PathBuf::from("a.txt"),
                    PathBuf::from("user@host:/srv"),
                    PathBuf::from("some/dir")
                ],
                ViewOptions::default()
            ))
        );
        assert_eq!(
            parse(&["--view", "a.txt", "-b"]),
            Err("unknown option -b".into())
        );
    }

    #[test]
    fn view_squeezes_blank_lines_and_sets_the_tab_stop() {
        let asked = ViewOptions {
            start: None,
            squeeze: true,
            tab: Some(4),
            fits: false,
        };
        assert_eq!(
            parse(&["-s", "-t4", "--view", "a.txt"]),
            Ok(Invocation::View(vec![PathBuf::from("a.txt")], asked))
        );
        let asked = ViewOptions {
            start: None,
            squeeze: true,
            tab: None,
            fits: false,
        };
        assert_eq!(
            parse(&["--view", "-", "-s"]),
            Ok(Invocation::ViewStdin(asked))
        );
        // Right after --view they are the name.
        assert_eq!(
            parse(&["--view", "-s"]),
            Ok(Invocation::View(
                vec![PathBuf::from("-s")],
                ViewOptions::default()
            ))
        );
        for wrong in ["-t0", "-t17", "-tx", "-t-1"] {
            assert_eq!(
                parse(&[wrong, "--view", "a.txt"]),
                Err(format!("-tN takes a number from 1 to 16: {wrong}"))
            );
        }
        assert_eq!(
            parse(&["-t", "--view", "a"]),
            Err("unknown option -t".into())
        );
        assert_eq!(parse(&["-s"]), Err("-s, -tN and -F go with --view".into()));
        assert_eq!(
            parse(&["-t4", "some/dir"]),
            Err("-s, -tN and -F go with --view".into())
        );
    }

    #[test]
    fn view_of_a_dash_is_the_standard_input() {
        assert_eq!(
            parse(&["--view", "-"]),
            Ok(Invocation::ViewStdin(ViewOptions::default()))
        );
        assert_eq!(
            parse(&["--view", "./-"]),
            Ok(Invocation::View(
                vec![PathBuf::from("./-")],
                ViewOptions::default()
            ))
        );
        assert_eq!(
            parse(&["--view", "-", "a.txt"]),
            Err("--view - goes with no other file".into())
        );
        assert_eq!(
            parse(&["--view", "a.txt", "--view", "-"]),
            Err("--view - goes with no other file".into())
        );
    }

    #[test]
    fn view_starts_at_a_line_or_at_a_text() {
        use app::ViewStart::{Line, Text};
        let starting = |start| ViewOptions {
            start: Some(start),
            ..ViewOptions::default()
        };
        assert_eq!(
            parse(&["--view", "a.txt", "+120"]),
            Ok(Invocation::View(
                vec![PathBuf::from("a.txt")],
                starting(Line(120))
            ))
        );
        assert_eq!(
            parse(&["+/two words", "--view", "-"]),
            Ok(Invocation::ViewStdin(starting(Text("two words".into()))))
        );
        // Right after --view it is the name.
        assert_eq!(
            parse(&["--view", "+120"]),
            Ok(Invocation::View(
                vec![PathBuf::from("+120")],
                ViewOptions::default()
            ))
        );
        assert_eq!(
            parse(&["--view", "a", "+1", "+2"]),
            Err("only one +LINE or +/TEXT can be given".into())
        );
        assert_eq!(
            parse(&["+120"]),
            Err("+LINE and +/TEXT go with --view".into())
        );
        // Not a line and not a text: a directory, as before.
        assert_eq!(
            parse(&["+x"]),
            Ok(Invocation::Run {
                root: Some(PathBuf::from("+x")),
                remote: None,
                cwd_file: None,
                chooser: None,
            })
        );
    }

    #[test]
    fn what_follows_view_is_a_name_and_never_an_option() {
        assert_eq!(
            parse(&["--view", "--help"]),
            Ok(Invocation::View(
                vec![PathBuf::from("--help")],
                ViewOptions::default()
            ))
        );
        assert_eq!(
            parse(&["--view", "-rf"]),
            Ok(Invocation::View(
                vec![PathBuf::from("-rf")],
                ViewOptions::default()
            ))
        );
        // Nor an address of another machine: a file of this disk.
        assert_eq!(
            parse(&["--view", "user@host:file"]),
            Ok(Invocation::View(
                vec![PathBuf::from("user@host:file")],
                ViewOptions::default()
            ))
        );
    }

    #[test]
    fn view_goes_with_nothing_else() {
        let alone = Err("--view takes files and nothing else".to_string());
        assert_eq!(parse(&["some/dir", "--view", "a.txt"]), alone);
        assert_eq!(parse(&["user@host:/srv", "--view", "a.txt"]), alone);
        assert_eq!(parse(&["--cwd-file", "out", "--view", "a.txt"]), alone);
    }
}
