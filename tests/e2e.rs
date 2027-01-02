//! End-to-end tests: the real `xy` in a pseudo-terminal, driven by keys and
//! checked on the screen it draws and on the files it changes. Each run has
//! a home of its own, so the user's configuration is never touched.
#![cfg(target_os = "linux")]

use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use portable_pty::{Child, CommandBuilder, MasterPty, PtySize, native_pty_system};

const ROWS: u16 = 30;
const COLS: u16 = 110;

/// What the terminal of a test answers to the device attributes, and to the
/// questions for the size of a cell (`CSI 16 t`, and iTerm2's own).
#[derive(Clone, Copy)]
struct Answers {
    attributes: &'static [u8],
    cell: &'static [u8],
    iterm_cell: &'static [u8],
}

/// A terminal with no graphics.
const PLAIN: Answers = Answers {
    attributes: b"\x1b[?62;22c",
    cell: b"",
    iterm_cell: b"",
};

struct Xy {
    keys: Arc<Mutex<Box<dyn Write + Send>>>,
    screen: Arc<Mutex<vt100::Parser>>,
    /// Everything the program wrote, as it came.
    written: Arc<Mutex<Vec<u8>>>,
    child: Box<dyn Child + Send + Sync>,
    _master: Box<dyn MasterPty + Send>,
}

impl Xy {
    /// Starts `xy` with `args`, with `home` as its home.
    fn start(home: &Path, args: &[&str]) -> Xy {
        Self::start_with(home, args, &[])
    }

    /// The same, with more environment variables.
    fn start_with(home: &Path, args: &[&str], env: &[(&str, &str)]) -> Xy {
        Self::start_program(Path::new(env!("CARGO_BIN_EXE_xy")), home, args, env)
    }

    /// The same, from the program at `program`.
    fn start_program(program: &Path, home: &Path, args: &[&str], env: &[(&str, &str)]) -> Xy {
        Self::start_in(program, home, args, env, PLAIN)
    }

    /// The same, in a terminal that answers `answers`.
    fn start_in(
        program: &Path,
        home: &Path,
        args: &[&str],
        env: &[(&str, &str)],
        answers: Answers,
    ) -> Xy {
        let pair = native_pty_system()
            .openpty(PtySize {
                rows: ROWS,
                cols: COLS,
                pixel_width: 0,
                pixel_height: 0,
            })
            .unwrap();
        let mut cmd = CommandBuilder::new(program);
        cmd.args(args);
        cmd.env_clear();
        for (name, value) in [
            ("HOME", home.to_str().unwrap()),
            ("PATH", "/usr/bin:/bin"),
            ("TERM", "xterm-256color"),
            ("SHELL", "/bin/sh"),
            ("LANG", "C.UTF-8"),
            // The tests type at once: no start screen to take the first key.
            ("XY_NO_SPLASH", "1"),
            // Nor the question about new versions, nor the network.
            ("XYLEM_CHECK_UPDATES", "0"),
        ] {
            cmd.env(name, value);
        }
        for (name, value) in env {
            cmd.env(name, value);
        }
        let child = pair.slave.spawn_command(cmd).unwrap();
        drop(pair.slave);
        let keys = Arc::new(Mutex::new(pair.master.take_writer().unwrap()));
        let screen = Arc::new(Mutex::new(vt100::Parser::new(ROWS, COLS, 0)));
        let mut output = pair.master.try_clone_reader().unwrap();
        let written = Arc::new(Mutex::new(Vec::new()));
        let written2 = written.clone();
        let (screen2, keys2) = (screen.clone(), keys.clone());
        thread::spawn(move || {
            let mut buf = [0u8; 8192];
            while let Ok(n) = output.read(&mut buf) {
                if n == 0 {
                    break;
                }
                let data = &buf[..n];
                written2.lock().unwrap().extend_from_slice(data);
                let mut parser = screen2.lock().unwrap();
                parser.process(data);
                // Answers what a terminal would: the cursor position and
                // the device attributes (which tell crossterm, quickly,
                // that the kitty keyboard protocol is not there).
                let mut answer = Vec::new();
                if contains(data, b"\x1b[6n") {
                    let (row, col) = parser.screen().cursor_position();
                    answer.extend(format!("\x1b[{};{}R", row + 1, col + 1).bytes());
                }
                // In the order asked: the size of a cell before the device
                // attributes, which end the wait for the answer.
                if contains(data, b"\x1b[16t") {
                    answer.extend(answers.cell);
                }
                if contains(data, b"\x1b]1337;ReportCellSize") {
                    answer.extend(answers.iterm_cell);
                }
                if contains(data, b"\x1b[c") {
                    answer.extend(answers.attributes);
                }
                drop(parser);
                if !answer.is_empty() {
                    let _ = keys2.lock().unwrap().write_all(&answer);
                }
            }
        });
        Xy {
            keys,
            screen,
            written,
            child,
            _master: pair.master,
        }
    }

    /// Types `keys` (raw bytes: "\r" is Enter, "\x14" Ctrl+T, "\x1bq" Alt+Q).
    fn press(&self, keys: &str) {
        let mut w = self.keys.lock().unwrap();
        w.write_all(keys.as_bytes()).unwrap();
        w.flush().unwrap();
        drop(w);
        // A lone Esc must not merge with the next key into an Alt+key.
        thread::sleep(Duration::from_millis(if keys == "\x1b" { 150 } else { 60 }));
    }

    fn contents(&self) -> String {
        self.screen.lock().unwrap().screen().contents()
    }

    /// Waits (up to 10 s) for `text` on the screen.
    fn wait_for(&self, text: &str) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !self.contents().contains(text) {
            assert!(
                Instant::now() < deadline,
                "{text:?} did not appear on the screen:\n{}",
                self.contents()
            );
            thread::sleep(Duration::from_millis(30));
        }
    }

    /// Waits for `xy` to exit and returns whether it succeeded.
    fn wait_exit(&mut self) -> bool {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return status.success();
            }
            assert!(
                Instant::now() < deadline,
                "xy did not exit:\n{}",
                self.contents()
            );
            thread::sleep(Duration::from_millis(30));
        }
    }

    /// Waits for `xy` to exit and returns its exit code.
    fn wait_exit_code(&mut self) -> u32 {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return status.exit_code();
            }
            assert!(
                Instant::now() < deadline,
                "xy did not exit:\n{}",
                self.contents()
            );
            thread::sleep(Duration::from_millis(30));
        }
    }

    fn quit(&mut self) {
        self.press("q");
        self.wait_for("Quit Xylem?");
        self.press("y");
        assert!(self.wait_exit(), "xy failed");
    }
}

impl Drop for Xy {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.windows(needle.len()).any(|w| w == needle)
}

/// A home and, inside it, a project with `a.rs`, `b.txt` and `sub/`.
fn sample() -> (tempfile::TempDir, PathBuf) {
    let home = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let project = home.path().join("project");
    std::fs::create_dir_all(project.join("sub")).unwrap();
    std::fs::write(project.join("a.rs"), "fn main() {}\n").unwrap();
    std::fs::write(project.join("b.txt"), "hello\n").unwrap();
    (home, project)
}

/// Waits (up to 10 s) for `check` to hold, for effects on disk.
fn eventually(what: &str, check: impl Fn() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while !check() {
        assert!(Instant::now() < deadline, "{what}");
        thread::sleep(Duration::from_millis(30));
    }
}

fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Enough zeros in a `.tar.gz` to keep it reading while the test looks.
fn big_tar_gz(path: &Path) {
    let gz = flate2::write::GzEncoder::new(
        std::fs::File::create(path).unwrap(),
        flate2::Compression::fast(),
    );
    let mut tar = tar::Builder::new(gz);
    let size = 256 * 1024 * 1024u64;
    let mut header = tar::Header::new_gnu();
    header.set_size(size);
    header.set_mode(0o644);
    header.set_cksum();
    tar.append_data(&mut header, "zeros", std::io::repeat(0).take(size))
        .unwrap();
    tar.into_inner().unwrap().finish().unwrap();
}

#[test]
fn a_compressed_tar_being_read_leaves_the_screen_free_and_esc_cancels() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let dir = tmp.path().join("files");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    big_tar_gz(&dir.join("big.tar.gz"));

    let mut xy = Xy::start(&home, &[dir.to_str().unwrap()]);
    xy.wait_for("big.tar.gz");
    xy.press("\r");
    xy.press("\x1b[15;3~"); // Alt+F5
    xy.wait_for("(Esc cancels)");
    xy.press("\x1b");
    xy.wait_for("cancelled");
    assert!(!xy.contents().contains("zeros"));
    xy.quit();
}

#[test]
fn man_redirected_prints_the_roff_source() {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_xy"))
        .arg("--man")
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(output.stdout.starts_with(b".TH XY 1 "));
}

/// `xy` run to its end with no terminal: its code and what it wrote to stderr.
fn run_to_end(home: &Path, args: &[&str]) -> (Option<i32>, String) {
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_xy"))
        .args(args)
        .env_clear()
        .env("HOME", home)
        .env("PATH", "/usr/bin:/bin")
        .stdin(std::process::Stdio::null())
        .output()
        .unwrap();
    (
        output.status.code(),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

#[test]
fn view_shows_the_file_and_q_goes_back_to_the_shell() {
    let (home, project) = sample();
    let file = project.join("b.txt");
    let mut xy = Xy::start(home.path(), &["--view", file.to_str().unwrap()]);
    xy.wait_for("hello");
    assert!(
        !xy.contents().contains("a.rs"),
        "the list of files shows:\n{}",
        xy.contents()
    );
    xy.press("q");
    assert!(xy.wait_exit(), "Q: exit code 0");
}

/// `COMMAND | xy --view -`, in a terminal: the keys come from the terminal
/// while the text comes through the pipe.
#[cfg(unix)]
#[test]
fn view_of_a_dash_pages_the_standard_input() {
    let (home, _project) = sample();
    let xy = env!("CARGO_BIN_EXE_xy");
    // A manual page's bold (`N\bN`) among the lines.
    let script = format!(
        "{{ printf 'N\\bNA\\bAM\\bME\\bE\\n'; seq 1 300; }} | '{xy}' --view -; echo code=$?; sleep 1"
    );
    let mut sh = Xy::start_program(Path::new("/bin/sh"), home.path(), &["-c", &script], &[]);
    sh.wait_for("(standard input)");
    sh.wait_for("NAME");
    assert!(!sh.contents().contains('│'), "a frame:\n{}", sh.contents());
    sh.wait_for("Line 1 of 301");
    sh.press(" ");
    eventually("Space did not show the next screen", || {
        !sh.contents().contains("Line 1 of 301")
    });
    assert!(sh.contents().contains("of 301"), "{}", sh.contents());
    sh.press("q");
    sh.wait_for("code=0");
    let kept = home.path().join(".cache/xylem");
    let left = std::fs::read_dir(&kept).map_or(0, |d| {
        d.filter(|e| {
            e.as_ref()
                .is_ok_and(|e| e.file_name().to_string_lossy().starts_with("run-"))
        })
        .count()
    });
    assert_eq!(left, 0, "the copy of the input stays in {}", kept.display());
    assert!(sh.wait_exit(), "the shell ends");
}

#[test]
fn view_esc_goes_back_to_the_shell() {
    let (home, project) = sample();
    let file = project.join("b.txt");
    let mut xy = Xy::start(home.path(), &["--view", file.to_str().unwrap()]);
    xy.wait_for("hello");
    xy.press("\x1b");
    assert!(xy.wait_exit(), "Esc: exit code 0");
}

#[test]
fn view_v_and_enter_stay_in_the_viewer() {
    let (home, project) = sample();
    let file = project.join("b.txt");
    let mut xy = Xy::start(home.path(), &["--view", file.to_str().unwrap()]);
    xy.wait_for("hello");
    xy.press("v");
    xy.press("\r");
    // A key of the viewer answers after them: the program is still there.
    xy.press("h");
    xy.wait_for("00000000");
    xy.press("q");
    assert!(xy.wait_exit());
}

#[test]
fn view_of_several_files_goes_through_them_with_blank_lines_squeezed() {
    let (home, project) = sample();
    let one = project.join("one.txt");
    let two = project.join("two.txt");
    std::fs::write(&one, "top\n\n\n\n\tend of one\n").unwrap();
    std::fs::write(&two, "second file\n").unwrap();
    let args = [
        "-s",
        "-t4",
        "--view",
        one.to_str().unwrap(),
        two.to_str().unwrap(),
    ];
    let mut xy = Xy::start(home.path(), &args);
    xy.wait_for("[file 1 of");
    // Three blank lines are one, and the tab is four columns.
    xy.wait_for("    end of one");
    let screen = xy.contents();
    let rows: Vec<&str> = screen.lines().map(str::trim_end).collect();
    assert_eq!(rows[1..4], ["top", "", "    end of one"], "{screen}");
    xy.press("n");
    xy.wait_for("[file 2 of");
    xy.wait_for("second file");
    xy.press("q");
    assert!(xy.wait_exit());
}

#[test]
fn view_with_the_output_in_a_pipe_copies_the_bytes_as_a_pager_does() {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let (home, project) = sample();
    let one = project.join("one.bin");
    let two = project.join("two.txt");
    std::fs::write(&one, b"a\tb\n\n\n\x00\xff\x1b[31m").unwrap();
    std::fs::write(&two, "second\n").unwrap();
    let xy = |args: &[&str]| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_xy"));
        cmd.args(args)
            .env_clear()
            .env("HOME", home.path())
            .env("PATH", "/usr/bin:/bin")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        cmd
    };
    // The files, one after the other, as they are: no screen, and nothing
    // of -s, -tN or +LINE.
    let args = [
        "-s",
        "-t4",
        "--view",
        one.to_str().unwrap(),
        two.to_str().unwrap(),
        "+2",
    ];
    let output = xy(&args).stdin(Stdio::null()).output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stdout, b"a\tb\n\n\n\x00\xff\x1b[31msecond\n");
    // The standard input, in the middle of a pipe.
    let mut child = xy(&["--view", "-"]).stdin(Stdio::piped()).spawn().unwrap();
    child.stdin.take().unwrap().write_all(b"x\ny\n").unwrap();
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stdout, b"x\ny\n");
    // A wrong name is said before anything is written.
    let args = ["--view", two.to_str().unwrap(), "gone.txt"];
    let output = xy(&args).stdin(Stdio::null()).output().unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("cannot view gone.txt"));
}

#[test]
fn view_refuses_a_key_that_leaves_the_viewer_and_stays() {
    let (home, project) = sample();
    let file = project.join("t.csv");
    std::fs::write(&file, "name,qty\npear,3\nfig,5\n").unwrap();
    let mut xy = Xy::start(home.path(), &["--view", file.to_str().unwrap()]);
    xy.wait_for("pear");
    xy.press("\x02"); // Ctrl+B: Batch of the records
    xy.wait_for("Not available with --view");
    xy.wait_for("pear");
    xy.press("q");
    assert!(xy.wait_exit());
}

#[test]
fn view_says_what_is_wrong_with_the_name_and_leaves_the_terminal_alone() {
    let (home, project) = sample();
    let enter_alternate_screen = "\x1b[?1049h";
    let gone = project.join("gone.txt");
    for (args, said) in [
        (vec!["--view", gone.to_str().unwrap()], "cannot view "),
        (vec!["--view", project.to_str().unwrap()], " is a directory"),
        (vec!["--view"], "--view needs a file name"),
        (vec!["--view", "-", "x"], "--view - goes with no other file"),
        (
            vec![project.to_str().unwrap(), "--view", "a"],
            "--view takes files and nothing else",
        ),
        (
            vec!["-t99", "--view", "a"],
            "-tN takes a number from 1 to 16",
        ),
    ] {
        let output = std::process::Command::new(env!("CARGO_BIN_EXE_xy"))
            .args(&args)
            .env_clear()
            .env("HOME", home.path())
            .env("PATH", "/usr/bin:/bin")
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{args:?}: {stderr}");
        assert!(stderr.contains(said), "{args:?}: {stderr}");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(!stdout.contains(enter_alternate_screen), "{args:?}");
    }
    let (code, stderr) = run_to_end(home.path(), &["--view"]);
    assert_eq!(code, Some(1));
    assert!(stderr.contains("Usage: xy"), "{stderr}");
}

#[test]
fn opens_tags_copies_and_quits() {
    let (home, project) = sample();
    let mut xy = Xy::start(home.path(), &[project.to_str().unwrap()]);
    xy.wait_for("a.rs");
    xy.wait_for("b.txt");
    xy.press("\r"); // file window
    xy.press("\x14"); // Ctrl+T: tag all
    xy.press("\x03"); // Ctrl+C: copy the tagged files
    xy.wait_for("COPY");
    xy.press("\x15"); // Ctrl+U: clear the prompt
    xy.press(&format!("{}\r", project.join("sub").display()));
    xy.wait_for("Copied 2 of 2");
    assert_eq!(names_in(&project.join("sub")), ["a.rs", "b.txt"]);
    xy.quit();
}

#[test]
fn filespec_filters_the_list() {
    let (home, project) = sample();
    let mut xy = Xy::start(home.path(), &[project.to_str().unwrap()]);
    xy.wait_for("b.txt");
    xy.press("f");
    xy.wait_for("FILESPEC");
    xy.press("\x15");
    xy.press("*.rs\r");
    xy.wait_for("Files: *.rs");
    let screen = xy.contents();
    assert!(
        screen.contains("a.rs") && !screen.contains("b.txt"),
        "{screen}"
    );
    xy.quit();
}

#[test]
fn batch_rename_with_a_mask() {
    let (home, project) = sample();
    let mut xy = Xy::start(home.path(), &[project.to_str().unwrap()]);
    xy.wait_for("b.txt");
    xy.press("\r");
    xy.press("\x14"); // tag all
    xy.press("\x12"); // Ctrl+R: rename the tagged files
    xy.wait_for("RENAME");
    xy.press("\x15");
    xy.press("file_<01>.*\r");
    eventually("the files were not renamed", || {
        names_in(&project) == ["file_01.rs", "file_02.txt", "sub"]
    });
    xy.quit();
}

#[test]
fn marked_records_show_in_the_table_and_are_what_a_batch_writes() {
    let (home, project) = sample();
    std::fs::write(project.join("0.csv"), "id,name\n1,ana\n2,bob\n").unwrap();
    let out = project.join("out.txt");
    let xy = Xy::start(home.path(), &[project.to_str().unwrap()]);
    xy.wait_for("b.txt");
    xy.press("\r"); // file window, on 0.csv
    xy.press("v");
    xy.wait_for("ana");
    xy.press("\x1b[B"); // Down, to bob
    xy.press("m");
    xy.wait_for("1 marked");
    xy.wait_for("2*│");
    xy.press("\x02"); // Ctrl+B
    xy.wait_for("BATCH: write to file");
    xy.press("\x15");
    xy.press(&format!("{}\r", out.display()));
    xy.wait_for("Only the 1 marked records");
    xy.press("%{name}\r");
    xy.wait_for("Enter");
    xy.press("\r");
    xy.wait_for("Wrote 1 records");
    let text = std::fs::read_to_string(&out).unwrap();
    assert_eq!(text.trim_end(), "bob");
}

#[test]
fn batch_in_the_viewer_chooses_and_reads_a_template_on_the_screen() {
    let (home, project) = sample();
    std::fs::write(project.join("0.txt"), "<x>\n").unwrap();
    let templates = home.path().join(".config/xylem/batch");
    std::fs::create_dir_all(&templates).unwrap();
    std::fs::write(
        templates.join("page.tpl"),
        "%%# Makes a page. Long text here.\n%%record\n<p>%{line}</p>\n",
    )
    .unwrap();
    let out = project.join("out.html");
    let xy = Xy::start(home.path(), &[project.to_str().unwrap()]);
    xy.wait_for("b.txt");
    xy.press("\r"); // file window, on 0.txt
    xy.press("v");
    xy.wait_for("<x>");
    xy.press("\x02"); // Ctrl+B
    xy.wait_for("BATCH: write to file");
    xy.press("\x15");
    xy.press(&format!("{}\r", out.display()));
    xy.wait_for("Makes a page.");
    xy.press("\x1b[B"); // Down
    xy.wait_for("> :page");
    xy.press("\x1bOR"); // F3
    xy.wait_for("Template :page");
    xy.wait_for("<p>%{line}</p>");
    xy.press("\r"); // Enter uses it: the preview
    xy.wait_for("<p>&lt;x&gt;</p>");
    xy.press("\r");
    xy.wait_for("Wrote 1 records");
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "<p>&lt;x&gt;</p>\n");
}

#[test]
fn batch_in_the_viewer_uses_a_template_of_the_configuration() {
    let (home, project) = sample();
    std::fs::write(project.join("0.txt"), "<x>\n").unwrap();
    let templates = home.path().join(".config/xylem/batch");
    std::fs::create_dir_all(&templates).unwrap();
    std::fs::write(
        templates.join("page.tpl"),
        "%%header\n<h1>%{#name} %{$LANG}</h1>\n%%record\n<p>%{line}</p>\n%%footer\n<hr>%{count}\n",
    )
    .unwrap();
    let out = project.join("out.html");
    let xy = Xy::start(home.path(), &[project.to_str().unwrap()]);
    xy.wait_for("b.txt");
    xy.press("\r"); // file window, on 0.txt
    xy.press("v");
    xy.wait_for("<x>");
    xy.press("\x02"); // Ctrl+B
    xy.wait_for("BATCH: write to file");
    xy.press("\x15");
    xy.press(&format!("{}\r", out.display()));
    xy.wait_for("A mask says what to write");
    xy.wait_for(":page");
    xy.press(":page\r");
    xy.wait_for("<p>&lt;x&gt;</p>");
    xy.wait_for("Reads from the environment: LANG");
    xy.press("\r");
    xy.wait_for("Wrote 1 records");
    assert_eq!(
        std::fs::read_to_string(&out).unwrap(),
        "<h1>0.txt C.UTF-8</h1>\n<p>&lt;x&gt;</p>\n<hr>1\n"
    );
}

#[test]
fn a_repository_runs_its_filters_only_in_a_folder_added_to_the_trusted_ones() {
    let (home, project) = sample();
    let config = home.path().join(".config/xylem/config.toml");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(&config, "[options]\ngit = true\n").unwrap();
    let git = |args: &[&str]| {
        let done = std::process::Command::new("git")
            .arg("-C")
            .arg(&project)
            .args(args)
            .output()
            .unwrap();
        assert!(done.status.success(), "git {args:?}");
    };
    git(&["init", "-q"]);
    git(&["config", "filter.own.clean", "cat"]);

    let mut xy = Xy::start(home.path(), &[project.to_str().unwrap()]);
    xy.wait_for("b.txt");
    xy.press("\x07"); // Ctrl+G
    xy.press("s");
    xy.wait_for("defines filters");

    xy.press("\x1b[24~"); // F12
    xy.wait_for("Trusted Git folders");
    xy.wait_for("(none: all are hostile)");
    xy.press("k");
    xy.wait_for("DANGER");
    xy.press("~/project\r");
    xy.wait_for("~/project");
    xy.press("\x1b[13~"); // F3
    xy.wait_for("Configuration saved");
    let saved = std::fs::read_to_string(&config).unwrap();
    assert!(saved.contains(r#"git_trusted = ["~/project"]"#), "{saved}");

    xy.press("\x07");
    xy.press("s");
    xy.wait_for("No commits yet");
    xy.press("\x1b");
    xy.quit();
}

#[test]
fn a_database_says_which_table_is_open_and_how_to_change_it() {
    let (home, project) = sample();
    let db = project.join("0.db");
    rusqlite::Connection::open(&db)
        .unwrap()
        .execute_batch(
            "CREATE TABLE first (a); INSERT INTO first VALUES (1);
             CREATE TABLE second (b); INSERT INTO second VALUES (2);",
        )
        .unwrap();
    let xy = Xy::start(home.path(), &[project.to_str().unwrap()]);
    xy.wait_for("b.txt");
    xy.press("\r"); // file window, on 0.db
    xy.press("v");
    xy.wait_for("TABLE [1/2: first]");
    xy.wait_for("[ ] other table");
    xy.press("]");
    xy.wait_for("TABLE [2/2: second]");
    xy.press("[");
    xy.wait_for("TABLE [1/2: first]");
}

#[test]
fn esc_stops_a_query_with_the_screen_free_and_the_next_closes() {
    let (home, project) = sample();
    let db = project.join("0.db");
    rusqlite::Connection::open(&db)
        .unwrap()
        .execute_batch("CREATE TABLE first (a); CREATE TABLE second (b);")
        .unwrap();
    let mut xy = Xy::start(home.path(), &[project.to_str().unwrap()]);
    xy.wait_for("b.txt");
    xy.press("\r"); // file window, on 0.db
    xy.press("v");
    xy.wait_for("TABLE [1/2: first]");
    xy.press("&");
    xy.wait_for("SQL (WHERE");
    // Never gives a row: only a limit or the user ends it.
    xy.press(
        "SELECT x FROM (WITH RECURSIVE c(x) AS (SELECT 1 UNION ALL SELECT x + 1 FROM c) \
         SELECT x FROM c) WHERE x < 0\r",
    );
    xy.wait_for("Esc stops");
    xy.press("\x1b");
    xy.wait_for("Table reading stopped");
    // It stays on the table it had.
    assert!(xy.contents().contains("TABLE [1/2: first]"));
    xy.press("\x1b");
    xy.wait_for("b.txt");
    xy.quit();
}

#[test]
fn alt_q_leaves_the_directory_for_the_shell() {
    let (home, project) = sample();
    let cwd_file = home.path().join("cwd");
    let mut xy = Xy::start(
        home.path(),
        &[
            "--cwd-file",
            cwd_file.to_str().unwrap(),
            project.to_str().unwrap(),
        ],
    );
    xy.wait_for("sub");
    xy.press("\x1b[B"); // ↓ to sub
    xy.press("\x1bq"); // Alt+Q
    xy.wait_for("Quit Xylem and change to");
    xy.press("y");
    assert!(xy.wait_exit());
    let dir = std::fs::read_to_string(&cwd_file).unwrap();
    assert_eq!(Path::new(&dir), project.join("sub"));
}

/// `xy --chooser-file` (docs/plans/chooser-file.md) on `project`.
fn start_chooser(home: &Path, project: &Path, out: &Path) -> Xy {
    let args = [
        "--chooser-file",
        out.to_str().unwrap(),
        project.to_str().unwrap(),
    ];
    let xy = Xy::start(home, &args);
    xy.wait_for("CHOOSING");
    xy.wait_for("b.txt");
    xy
}

#[test]
fn the_chooser_writes_the_tagged_files_and_quits_with_0() {
    let (home, project) = sample();
    let out = home.path().join("out");
    // What the portal or a script made before: emptied, not added to.
    std::fs::write(&out, "/an/old/choice\n").unwrap();
    let mut xy = start_chooser(home.path(), &project, &out);
    xy.press("\r"); // file window
    xy.wait_for("Enter choose");
    xy.press("t");
    xy.press("t"); // a.rs and b.txt tagged
    xy.press("\r");
    assert_eq!(xy.wait_exit_code(), 0);
    let expected = format!(
        "{}\n{}\n",
        project.join("a.rs").display(),
        project.join("b.txt").display()
    );
    assert_eq!(std::fs::read_to_string(&out).unwrap(), expected);
}

#[test]
fn the_chooser_given_a_file_starts_on_it() {
    let (home, project) = sample();
    let out = home.path().join("out");
    let file = project.join("b.txt");
    let args = [
        "--chooser-file",
        out.to_str().unwrap(),
        file.to_str().unwrap(),
    ];
    let mut xy = Xy::start(home.path(), &args);
    xy.wait_for("CHOOSING");
    xy.wait_for("Enter choose");
    xy.press("\r");
    assert_eq!(xy.wait_exit_code(), 0);
    let expected = format!("{}\n", project.join("b.txt").display());
    assert_eq!(std::fs::read_to_string(&out).unwrap(), expected);
}

#[test]
fn a_file_as_the_place_opens_its_folder_on_it() {
    // As a file manager's "Open with" calls it: `xy %f`.
    let (home, project) = sample();
    let file = project.join("b.txt");
    let mut xy = Xy::start(home.path(), &[file.to_str().unwrap()]);
    xy.wait_for("b.txt");
    xy.press("v"); // views the file under the cursor: b.txt, not a.rs
    xy.wait_for("hello");
    xy.press("q");
    xy.quit();
    // A name that is not there is still an error, with the screen untouched.
    let missing = project.join("missing");
    let (code, output) = run_to_end(home.path(), &[missing.to_str().unwrap()]);
    assert_eq!(code, Some(1));
    assert!(output.contains("cannot open"), "{output}");
}

/// `packaging/linux/xylem-wrapper.sh` as xdg-desktop-portal-termfilechooser
/// calls it, with no TERMCMD: `xy` runs in the test's own terminal.
fn start_wrapper(home: &Path, multiple: &str, directory: &str, path: &Path, out: &Path) -> Xy {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("packaging/linux/xylem-wrapper.sh");
    let bin = Path::new(env!("CARGO_BIN_EXE_xy")).parent().unwrap();
    let search = format!("{}:/usr/bin:/bin", bin.display());
    let args = [
        script.to_str().unwrap(),
        multiple,
        directory,
        "0",
        path.to_str().unwrap(),
        out.to_str().unwrap(),
        "0",
    ];
    Xy::start_program(Path::new("/bin/sh"), home, &args, &[("PATH", &search)])
}

#[test]
fn the_portal_wrapper_gives_the_files_one_per_line() {
    let (home, project) = sample();
    let out = home.path().join("out");
    let mut xy = start_wrapper(home.path(), "1", "0", &project.join("a.rs"), &out);
    xy.wait_for("CHOOSING");
    xy.wait_for("Enter choose (tagged or this)");
    xy.press("t");
    xy.press("t");
    xy.press("\r");
    assert_eq!(xy.wait_exit_code(), 0);
    let expected = format!(
        "{}\n{}\n",
        project.join("a.rs").display(),
        project.join("b.txt").display()
    );
    assert_eq!(std::fs::read_to_string(&out).unwrap(), expected);
}

#[test]
fn the_portal_wrapper_asks_one_file_or_a_folder_as_the_program_does() {
    // One file: the one under the cursor, even with others tagged.
    let (home, project) = sample();
    let out = home.path().join("out");
    let mut xy = start_wrapper(home.path(), "0", "0", &project.join("a.rs"), &out);
    xy.wait_for("Enter choose this file");
    xy.press("t"); // tags a.rs, the cursor goes to b.txt
    xy.press("\r");
    assert_eq!(xy.wait_exit_code(), 0);
    let expected = format!("{}\n", project.join("b.txt").display());
    assert_eq!(std::fs::read_to_string(&out).unwrap(), expected);

    // A folder: Enter in the tree. A suggestion that is not there starts at
    // the nearest folder that is.
    let mut xy = start_wrapper(home.path(), "0", "1", &project.join("gone/x"), &out);
    xy.wait_for("Enter choose this folder");
    xy.press("\r");
    assert_eq!(xy.wait_exit_code(), 0);
    let expected = format!("{}\n", project.display());
    assert_eq!(std::fs::read_to_string(&out).unwrap(), expected);
}

#[test]
fn the_portal_wrapper_cancels_a_save_without_starting_xy() {
    let (home, project) = sample();
    let out = home.path().join("out");
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("packaging/linux/xylem-wrapper.sh");
    let status = std::process::Command::new("/bin/sh")
        .arg(&script)
        .args(["0", "0", "1"])
        .arg(project.join("new.txt"))
        .arg(&out)
        .arg("0")
        .env("PATH", "/nowhere")
        .stderr(std::process::Stdio::null())
        .status()
        .unwrap();
    assert_eq!(status.code(), Some(1));
    assert!(!out.exists());
}

#[test]
fn the_chooser_left_with_q_writes_nothing_and_quits_with_1() {
    let (home, project) = sample();
    let out = home.path().join("out");
    std::fs::write(&out, "before").unwrap();
    let mut xy = start_chooser(home.path(), &project, &out);
    xy.press("q");
    xy.wait_for("Quit Xylem?");
    xy.press("y");
    assert_eq!(xy.wait_exit_code(), 1);
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "before");
}

#[test]
fn the_chooser_that_cannot_write_says_why_and_quits_with_2() {
    let (home, project) = sample();
    let out = home.path().join("missing").join("out");
    let mut xy = start_chooser(home.path(), &project, &out);
    xy.press("\r");
    xy.wait_for("Enter choose");
    xy.press("\r");
    assert_eq!(xy.wait_exit_code(), 2);
    xy.wait_for("cannot write");
}

#[test]
fn moves_the_configuration_of_xt() {
    let (home, project) = sample();
    let old = home.path().join(".config/xt");
    std::fs::create_dir_all(&old).unwrap();
    std::fs::write(old.join("config.toml"), "[options]\nconfirm_quit = false\n").unwrap();
    let mut xy = Xy::start(home.path(), &[project.to_str().unwrap()]);
    xy.wait_for("xt is now Xylem");
    let new = home.path().join(".config/xylem/config.toml");
    assert!(new.exists() && !old.exists());
    // The moved configuration is in effect: no confirmation to quit.
    xy.press("q");
    assert!(xy.wait_exit());
}

#[test]
fn f1_opens_the_help_about_what_is_in_front() {
    let (home, project) = sample();
    let mut xy = Xy::start(home.path(), &[project.to_str().unwrap()]);
    xy.wait_for("b.txt");
    xy.press("\x1bOP"); // F1, as the terminal sends it
    xy.wait_for("Help: The tree window");
    xy.press("\x1b");
    xy.wait_for("DIR");
    xy.press("\r");
    xy.press("c");
    xy.wait_for("COPY");
    xy.press("\x1bh"); // Alt+H, inside the prompt
    xy.wait_for("Help: Copy and Move");
    xy.press("\t"); // a link...
    xy.press("\r"); // ...followed
    xy.wait_for("Help: Split screen");
    xy.press("\x7f"); // Backspace: back
    xy.wait_for("Help: Copy and Move");
    xy.press("\x1b");
    xy.wait_for("COPY"); // the prompt is still there
    xy.press("\x1b");
    xy.quit();
}

/// A throwaway sshd on localhost, run as the current user, with a key that
/// has a passphrase (so ssh asks through Xylem). `None` without sshd.
struct Sshd {
    dir: tempfile::TempDir,
    child: std::process::Child,
}

impl Sshd {
    fn start() -> Option<Sshd> {
        let sshd = ["/usr/sbin/sshd", "/usr/local/sbin/sshd"]
            .into_iter()
            .find(|p| Path::new(p).exists())?;
        let sftp = [
            "/usr/lib/openssh/sftp-server",
            "/usr/libexec/openssh/sftp-server",
            "/usr/lib/ssh/sftp-server",
        ]
        .into_iter()
        .find(|p| Path::new(p).exists())?;
        // A short path: Unix sockets and ssh's ControlPath have limits.
        let dir = tempfile::Builder::new()
            .prefix("xy-ssh")
            .tempdir_in("/tmp")
            .ok()?;
        let d = dir.path();
        let run = |cmd: &str, args: &[&str]| {
            std::process::Command::new(cmd)
                .args(args)
                .stdout(std::process::Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
        };
        let key = |name: &str, pass: &str| {
            run(
                "ssh-keygen",
                &[
                    "-q",
                    "-t",
                    "ed25519",
                    "-N",
                    pass,
                    "-f",
                    d.join(name).to_str().unwrap(),
                ],
            )
        };
        if !key("host", "") || !key("user", "xyzzy") {
            return None;
        }
        std::fs::copy(d.join("user.pub"), d.join("authorized_keys")).ok()?;
        let port = 20_000 + std::process::id() % 20_000;
        let p = |name: &str| d.join(name).display().to_string();
        std::fs::write(
            d.join("sshd_config"),
            format!(
                "Port {port}\nListenAddress 127.0.0.1\nHostKey {}\nPidFile {}\n\
                 AuthorizedKeysFile {}\nPasswordAuthentication no\nKbdInteractiveAuthentication no\n\
                 UsePAM no\nStrictModes no\nSubsystem sftp {sftp}\n",
                p("host"),
                p("sshd.pid"),
                p("authorized_keys")
            ),
        )
        .ok()?;
        std::fs::write(
            d.join("ssh_config"),
            format!(
                "Host localhost\n  Port {port}\n  IdentityFile {}\n  IdentitiesOnly yes\n  \
                 UserKnownHostsFile {}\n  StrictHostKeyChecking ask\n",
                p("user"),
                p("known_hosts")
            ),
        )
        .ok()?;
        let wrapper = d.join("ssh");
        std::fs::write(
            &wrapper,
            format!("#!/bin/sh\nexec ssh -F {} \"$@\"\n", p("ssh_config")),
        )
        .ok()?;
        run("chmod", &["755", wrapper.to_str().unwrap()]);
        let child = std::process::Command::new(sshd)
            .args(["-D", "-f", d.join("sshd_config").to_str().unwrap()])
            .stderr(std::process::Stdio::null())
            .spawn()
            .ok()?;
        thread::sleep(Duration::from_millis(500));
        Some(Sshd { dir, child })
    }

    fn wrapper(&self) -> String {
        self.dir.path().join("ssh").display().to_string()
    }
}

impl Drop for Sshd {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Needs sshd: `cargo test -- --ignored remote`.
#[test]
#[ignore]
fn remote_machine_asks_through_xylem_and_browses() {
    let Some(sshd) = Sshd::start() else {
        eprintln!("sshd not installed: skipped");
        return;
    };
    let (home, project) = sample();
    let user = std::env::var("USER").unwrap();
    let address = format!("{user}@localhost:{}", project.display());
    let mut xy = Xy::start_with(home.path(), &[&address], &[("XY_SSH", &sshd.wrapper())]);
    xy.wait_for("Unknown host");
    xy.press("yes\r");
    xy.wait_for("Enter passphrase");
    xy.press("xyzzy");
    assert!(xy.contents().contains("•••••"), "the passphrase is masked");
    xy.press("\r");
    xy.wait_for("Connected to");
    xy.wait_for("Remote:");
    xy.press("\r");
    xy.wait_for("a.rs");
    xy.press("v");
    xy.wait_for("fn main() {}");
    xy.press("\x1b");
    xy.quit();
}

#[test]
fn markdown_opens_rendered_and_the_keys_reach_the_source() {
    let (home, project) = sample();
    std::fs::write(
        project.join("a.md"),
        "# Heading\n\nSome **bold** words and [safe](https://evil.example/x).\n\n\
         | Name | Value |\n|---|---|\n| one | two |\n\n```mermaid\ngraph TD\n```\n\n\
         <!-- hidden -->\n\nA\u{1b}[31mB\n",
    )
    .unwrap();
    let mut xy = Xy::start(home.path(), &[project.to_str().unwrap()]);
    xy.wait_for("a.md");
    xy.press("\r"); // file window
    xy.wait_for("a.md");
    xy.press("\x1b[H"); // Home: a.md is the first file
    xy.press("v");
    xy.wait_for("RENDERED");
    // A frame arrives in pieces, top to bottom, and the title is in the first:
    // only the document's last line says that the lines above it are there.
    xy.wait_for("A·[31mB");
    let screen = xy.contents();
    assert!(screen.contains("═══════"), "{screen}");
    assert!(screen.contains("Some bold words"), "{screen}");
    assert!(screen.contains("safe <https://evil.example/x>"), "{screen}");
    assert!(screen.contains("Name │ Value"), "{screen}");
    assert!(screen.contains("─ mermaid ─"), "{screen}");
    assert!(screen.contains("<!-- hidden -->"), "{screen}");
    assert!(screen.contains("A·[31mB"), "{screen}");
    assert!(!screen.contains("**bold**"), "{screen}");

    // A search, then the source, then hex and dump, and back to the document.
    xy.press("f");
    xy.press("safe\r");
    xy.wait_for("RENDERED");
    xy.press("t");
    xy.wait_for(" TEXT ");
    xy.wait_for("**bold**");
    xy.press("h");
    xy.wait_for(" HEX ");
    xy.press("h");
    xy.wait_for(" DUMP ");
    xy.press("h");
    xy.wait_for("RENDERED");
    xy.press("\x1b");
    xy.quit();
}

/// A stand-in for `docker`: logs its arguments, knows one container, `web`,
/// and runs here what would run inside it (so `sftp-server` is this
/// machine's).
#[cfg(unix)]
fn fake_docker(dir: &Path) -> PathBuf {
    let path = dir.join("docker");
    std::fs::write(
        &path,
        "#!/bin/sh\n\
         echo \"$@\" >> \"$(dirname \"$0\")/docker.log\"\n\
         [ \"$1\" = exec ] || exit 2\n\
         while [ \"$1\" != \"--\" ]; do shift; done\n\
         shift\n\
         [ \"$1\" = web ] || { echo \"Error response from daemon: No such container: $1\" >&2; exit 1; }\n\
         shift\n\
         exec \"$@\"\n",
    )
    .unwrap();
    let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
    std::fs::set_permissions(&path, mode).unwrap();
    path
}

#[cfg(unix)]
#[test]
fn a_container_opens_through_docker_exec() {
    let (home, project) = sample();
    if !Path::new("/usr/lib/openssh/sftp-server").exists() {
        eprintln!("sftp-server not installed: skipped");
        return;
    }
    let docker = fake_docker(home.path());
    let docker = docker.to_str().unwrap();
    let address = format!("docker://web{}", project.display());
    let mut xy = Xy::start_with(home.path(), &[&address], &[("XY_DOCKER", docker)]);
    xy.wait_for("Connected to docker:web");
    xy.wait_for("Remote: docker:web");
    xy.press("\r");
    xy.wait_for("a.rs");
    xy.press("v");
    xy.wait_for("fn main() {}");
    xy.press("\x1b");
    xy.quit();
    let log = std::fs::read_to_string(home.path().join("docker.log")).unwrap();
    assert!(log.starts_with("exec -i -- web sh -c "), "{log}");

    // docker's own words when it cannot.
    let mut xy = Xy::start_with(home.path(), &["docker://nope"], &[("XY_DOCKER", docker)]);
    xy.wait_for("Cannot connect to docker:nope: Error response from daemon");
    xy.quit();
}

/// A real container, with Docker or Podman (`$XY_DOCKER`, or whichever is
/// installed), removed at the end.
#[cfg(unix)]
struct Container {
    /// Runs the real program with the real home, whatever `xy`'s is.
    wrapper: tempfile::TempDir,
    program: String,
    name: String,
}

#[cfg(unix)]
impl Container {
    fn start() -> Option<Container> {
        let program = std::env::var("XY_DOCKER").ok().or_else(|| {
            [
                "/usr/bin/docker",
                "/usr/local/bin/docker",
                "/usr/bin/podman",
            ]
            .into_iter()
            .find(|p| Path::new(p).exists())
            .map(String::from)
        })?;
        let name = format!("xy-e2e-{}", std::process::id());
        let started = std::process::Command::new(&program)
            .args(["run", "-d", "--rm", "--name", &name])
            .args(["docker.io/library/alpine:3.20", "sleep", "600"])
            .output()
            .ok()?;
        if !started.status.success() {
            eprintln!("{}", String::from_utf8_lossy(&started.stderr));
            return None;
        }
        let wrapper = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).ok()?;
        let mut script = String::from("#!/bin/sh\n");
        for var in ["HOME", "XDG_RUNTIME_DIR", "DOCKER_HOST", "PATH"] {
            if let Ok(value) = std::env::var(var) {
                script.push_str(&format!("export {var}='{value}'\n"));
            }
        }
        script.push_str(&format!("exec '{program}' \"$@\"\n"));
        let path = wrapper.path().join("docker");
        std::fs::write(&path, script).ok()?;
        let mode = std::os::unix::fs::PermissionsExt::from_mode(0o755);
        std::fs::set_permissions(&path, mode).ok()?;
        Some(Container {
            wrapper,
            program,
            name,
        })
    }

    fn wrapper(&self) -> String {
        self.wrapper.path().join("docker").display().to_string()
    }

    /// Runs `script` in the container; whether it succeeded.
    fn sh(&self, script: &str) -> bool {
        std::process::Command::new(&self.program)
            .args(["exec", &self.name, "sh", "-c", script])
            .status()
            .is_ok_and(|s| s.success())
    }
}

#[cfg(unix)]
impl Drop for Container {
    fn drop(&mut self) {
        let _ = std::process::Command::new(&self.program)
            .args(["rm", "-f", &self.name])
            .output();
    }
}

/// Needs Docker or Podman, and the network for Alpine's package:
/// `cargo test -- --ignored container`.
#[cfg(unix)]
#[test]
#[ignore]
fn a_real_container_is_browsed_and_changed() {
    let Some(container) = Container::start() else {
        eprintln!("no docker or podman: skipped");
        return;
    };
    assert!(container.sh("mkdir -p /srv/x && echo hi > /srv/x/hello.txt"));
    let (home, _) = sample();
    let address = format!("docker://{}/srv/x", container.name);
    let env = [("XY_DOCKER", container.wrapper())];
    let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();

    // Plain Alpine has no sftp-server: said so.
    let mut xy = Xy::start_with(home.path(), &[&address], &env);
    xy.wait_for("no sftp-server in the container");
    xy.quit();

    assert!(container.sh("apk add --no-cache openssh-sftp-server >/dev/null"));
    let xy = Xy::start_with(home.path(), &[&address], &env);
    xy.wait_for("Connected to docker:");
    xy.press("m");
    xy.press("made\r");
    xy.wait_for("Created docker:");
    assert!(container.sh("test -d /srv/x/made"));
    xy.press("\r");
    xy.wait_for("hello.txt");
    xy.press("r");
    xy.press("\x15bye.txt\r");
    xy.wait_for("bye.txt");
    assert!(container.sh("test -f /srv/x/bye.txt && ! test -e /srv/x/hello.txt"));

    // Alt+X: a shell in the container, in the window's folder.
    xy.press("\x1bx");
    xy.press("echo \"in $(pwd)\"\r");
    xy.wait_for("in /srv/x");
}

/// Where `text` first is on the screen, below the header (whose path may
/// have it too): (column, row), from 0.
fn position_of(xy: &Xy, text: &str) -> (u16, u16) {
    let parser = xy.screen.lock().unwrap();
    for (y, row) in parser.screen().rows(0, COLS).enumerate().skip(1) {
        if let Some(i) = row.find(text) {
            return (row[..i].chars().count() as u16, y as u16);
        }
    }
    panic!("{text:?} is not on the screen");
}

fn mouse_on(xy: &Xy) -> bool {
    let parser = xy.screen.lock().unwrap();
    parser.screen().mouse_protocol_mode() != vt100::MouseProtocolMode::None
}

#[test]
fn the_mouse_turned_on_in_f12_clicks_and_survives_a_program() {
    let (home, project) = sample();
    let mut xy = Xy::start(home.path(), &[project.to_str().unwrap()]);
    xy.wait_for("b.txt");
    assert!(!mouse_on(&xy), "off by default");

    xy.press("\x1b[24~"); // F12
    xy.wait_for("Programs and formats");
    xy.press("\x1b[6~"); // PgDn: Display and sorting
    xy.wait_for("Mouse (clicks");
    xy.press("r");
    xy.press("\x1b[13~"); // F3
    xy.wait_for("Configuration saved");
    eventually("the mouse on", || mouse_on(&xy));
    let saved = std::fs::read_to_string(home.path().join(".config/xylem/config.toml")).unwrap();
    assert!(saved.contains("mouse = true"), "{saved}");
    {
        let parser = xy.screen.lock().unwrap();
        assert_eq!(
            parser.screen().mouse_protocol_encoding(),
            vt100::MouseProtocolEncoding::Sgr
        );
    }

    // A click on `sub` in the tree: the folder of the header.
    let (x, y) = position_of(&xy, "sub");
    xy.press(&format!(
        "\x1b[<0;{};{}M\x1b[<0;{};{}m",
        x + 1,
        y + 1,
        x + 1,
        y + 1
    ));
    xy.wait_for("project/sub");

    // The right button on the folder: its menu; Esc closes it.
    let (x, y) = position_of(&xy, "sub");
    xy.press(&format!(
        "\x1b[<2;{};{}M\x1b[<2;{};{}m",
        x + 1,
        y + 1,
        x + 1,
        y + 1
    ));
    xy.wait_for("Make a directory");
    xy.press("\x1b");
    eventually("the menu closed", || {
        !xy.contents().contains("Make a directory")
    });

    // A program that turns the mouse off as it ends (vim, less): Xylem
    // turns it on again when it gets the terminal back.
    xy.press("x");
    xy.wait_for("EXECUTE");
    xy.press("printf '\\033[?1000l\\033[?1002l\\033[?1006l'\r");
    xy.wait_for("Press Enter to return");
    eventually("the program turned it off", || !mouse_on(&xy));
    xy.press("\r");
    eventually("the mouse on again", || mouse_on(&xy));
    xy.quit();
}

/// A PDF of `pages` pages, each with a black square and a line of text.
fn pdf_of(pages: usize) -> Vec<u8> {
    use pdf_writer::{Finish, Name, Rect, Ref};
    let mut pdf = pdf_writer::Pdf::new();
    let (catalog, tree, font) = (Ref::new(1), Ref::new(2), Ref::new(3));
    let ids: Vec<(Ref, Ref)> = (0..pages as i32)
        .map(|i| (Ref::new(10 + 2 * i), Ref::new(11 + 2 * i)))
        .collect();
    pdf.catalog(catalog).pages(tree);
    pdf.pages(tree)
        .kids(ids.iter().map(|(page, _)| *page))
        .count(pages as i32);
    for (page_id, content) in &ids {
        let mut page = pdf.page(*page_id);
        page.media_box(Rect::new(0.0, 0.0, 612.0, 792.0))
            .parent(tree)
            .contents(*content);
        page.resources().fonts().pair(Name(b"F1"), font);
        page.finish();
        pdf.stream(
            *content,
            b"0 0 0 rg 0 0 100 100 re f BT /F1 24 Tf 200 400 Td (Xylem) Tj ET",
        );
    }
    pdf.type1_font(font).base_font(Name(b"Helvetica"));
    pdf.finish()
}

#[test]
fn v_on_a_pdf_draws_its_pages_in_a_process_apart_and_turns_them() {
    let home = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let project = home.path().join("project");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(project.join("doc.pdf"), pdf_of(3)).unwrap();
    let mut xy = Xy::start(home.path(), &[project.to_str().unwrap()]);
    xy.wait_for("doc.pdf");
    xy.press("\r");
    xy.press("v");
    // No graphics in this terminal: the text first, read by `xy
    // --pdf-worker`; T shows the pages, drawn by it, in half blocks.
    xy.wait_for("The text of the PDF");
    xy.wait_for("Xylem");
    xy.press("T");
    xy.wait_for("The pages (T: the text)");
    xy.wait_for("Tab contents");
    xy.press("\x1b[H");
    xy.wait_for("page 1 of 3");
    // A search, through the prompt, marks the match on its page.
    xy.press("/");
    xy.press("xylem\r");
    xy.wait_for("Found on page 1");
    // The screen is wider than tall: the cover alone, then two pages side
    // by side, as in a comic.
    xy.press(" ");
    xy.wait_for("pages 2\u{2013}3 of 3");
    xy.press("\x1b[H");
    xy.wait_for("page 1 of 3");
    xy.press("\x1b");
    xy.quit();
}

#[test]
fn a_pdf_opens_after_the_program_file_was_replaced() {
    // Found on 2026-12-12: a new build replaced target/debug/xy while xy
    // was open, and no PDF could be read any more, its process started from
    // a file deleted. The same happens when a package upgrade replaces
    // /usr/bin/xy. Here: xy runs from a second name of its file, which is
    // taken away before the PDF opens.
    let home = tempfile::tempdir_in(env!("CARGO_TARGET_TMPDIR")).unwrap();
    let project = home.path().join("project");
    std::fs::create_dir_all(&project).unwrap();
    std::fs::write(project.join("doc.pdf"), pdf_of(2)).unwrap();
    let program = home.path().join("xy");
    std::fs::hard_link(env!("CARGO_BIN_EXE_xy"), &program).unwrap();
    let mut xy = Xy::start_program(&program, home.path(), &[project.to_str().unwrap()], &[]);
    xy.wait_for("doc.pdf");
    std::fs::remove_file(&program).unwrap();
    xy.press("\r");
    xy.press("v");
    xy.wait_for("The text of the PDF");
    xy.wait_for("Xylem");
    xy.press("\x1b");
    xy.quit();
}

/// A picture of `width` by `height` pixels, as a PNG file in `dir`.
fn png(dir: &Path, width: u32, height: u32) -> PathBuf {
    let picture = image::RgbImage::from_fn(width, height, |x, y| {
        image::Rgb([(x * 255 / width) as u8, (y * 255 / height) as u8, 90])
    });
    let path = dir.join("picture.png");
    picture.save(&path).unwrap();
    path
}

impl Xy {
    /// Waits (up to 10 s) for the program to have written `bytes`; gives
    /// everything it wrote until then.
    fn wait_written(&self, bytes: &[u8]) -> Vec<u8> {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let written = self.written.lock().unwrap().clone();
            if contains(&written, bytes) {
                return written;
            }
            assert!(
                Instant::now() < deadline,
                "{:?} was not written; on the screen:\n{}",
                String::from_utf8_lossy(bytes),
                self.contents()
            );
            thread::sleep(Duration::from_millis(30));
        }
    }
}

/// In a terminal that says it draws Sixel, as Windows Terminal does (cells
/// of 10 by 20 pixels, `4` in its device attributes), a picture goes as one
/// Sixel sequence, at its cells, inside one update of the screen.
#[test]
fn a_terminal_with_sixel_is_sent_the_picture_as_sixel() {
    let home = tempfile::tempdir().unwrap();
    let picture = png(home.path(), 200, 100);
    let windows_terminal = Answers {
        attributes: b"\x1b[?61;4;6;7;14;21;22;23;24;28;32;42c",
        cell: b"\x1b[6;20;10t",
        iterm_cell: b"",
    };
    let mut xy = Xy::start_in(
        Path::new(env!("CARGO_BIN_EXE_xy")),
        home.path(),
        &["--view", picture.to_str().unwrap()],
        &[],
        windows_terminal,
    );
    let written = xy.wait_written(b"\x1bP0;1;0q");
    let text = String::from_utf8_lossy(&written);
    let at = text.find("\x1bP0;1;0q").unwrap();
    // The update begins before it, and the cursor is kept and moved.
    let before = &text[..at];
    assert!(before.contains("\x1b[?2026h"), "{before:?}");
    let moved = before
        .rfind("\x1b7\x1b[")
        .expect("the cursor is kept, then moved");
    assert!(before[moved..].ends_with('H'), "{:?}", &before[moved..]);
    // 200 by 100 pixels in cells of 10 by 20: twenty cells by five, so a
    // canvas of exactly 200 by 100.
    assert!(
        text[at..].starts_with("\x1bP0;1;0q\"1;1;200;100#"),
        "{:?}",
        &text[at..at + 40]
    );
    // It ends, the cursor goes back, and the update ends.
    let written = xy.wait_written(b"\x1b\\\x1b8");
    let text = String::from_utf8_lossy(&written);
    let end = text.find("\x1b\\\x1b8").unwrap();
    let sixel = &text[at..end];
    assert!(!sixel.contains('\n') && !sixel.ends_with('-'));
    xy.wait_written(b"\x1b[?2026l");
    // No placeholder of Kitty's protocol, no half block.
    assert!(!xy.contents().contains('\u{2580}'), "{}", xy.contents());
    xy.press("q");
    assert!(xy.wait_exit(), "Q: exit code 0");
}

/// In a terminal that answers iTerm2's question for the size of a cell, a
/// picture goes by iTerm2's protocol: shown, never saved, with no name.
#[test]
fn a_terminal_with_the_protocol_of_iterm2_is_sent_the_picture_as_a_file() {
    let home = tempfile::tempdir().unwrap();
    let picture = png(home.path(), 200, 100);
    let wezterm = Answers {
        attributes: b"\x1b[?65;4;6;18;22c",
        cell: b"\x1b[6;20;10t",
        iterm_cell: b"\x1b]1337;ReportCellSize=20.0;10.0;1.0\x1b\\",
    };
    let mut xy = Xy::start_in(
        Path::new(env!("CARGO_BIN_EXE_xy")),
        home.path(),
        &["--view", picture.to_str().unwrap()],
        &[],
        wezterm,
    );
    let start =
        "\x1b]1337;File=inline=1;width=20;height=5;preserveAspectRatio=0;doNotMoveCursor=1:";
    let written = xy.wait_written(start.as_bytes());
    let text = String::from_utf8_lossy(&written);
    assert!(
        !text.contains("name=") && !text.contains("\x1bP0;1;0q"),
        "no name, and no Sixel"
    );
    xy.wait_written(b"\x07\x1b8");
    xy.press("q");
    assert!(xy.wait_exit(), "Q: exit code 0");
}

/// In a terminal that says nothing of graphics, a picture is half blocks,
/// and nothing of a picture protocol is written.
#[test]
fn a_terminal_with_no_graphics_is_sent_half_blocks() {
    let home = tempfile::tempdir().unwrap();
    let picture = png(home.path(), 200, 100);
    let mut xy = Xy::start(home.path(), &["--view", picture.to_str().unwrap()]);
    xy.wait_for("\u{2580}");
    let written = xy.written.lock().unwrap().clone();
    assert!(!contains(&written, b"\x1bP0;1;0q") && !contains(&written, b"\x1b]1337;File"));
    assert!(
        !contains(&written, b"\x1b_G"),
        "Kitty's query goes only to a terminal known for it"
    );
    xy.press("q");
    assert!(xy.wait_exit(), "Q: exit code 0");
}

/// With `blocks = "octants"` a picture drawn in characters takes two by
/// four little blocks a cell: octants of Unicode 16 on the screen, and the
/// information of the viewer unchanged.
#[test]
fn the_option_blocks_draws_a_picture_in_octants() {
    let home = tempfile::tempdir().unwrap();
    let config = home.path().join(".config/xylem");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(
        config.join("config.toml"),
        "[options]\nblocks = \"octants\"\n",
    )
    .unwrap();
    // A chessboard of squares of 3 pixels: no cell of it is of one color.
    let picture = image::RgbImage::from_fn(240, 120, |x, y| {
        let v = if (x / 3 + y / 3) % 2 == 0 { 255 } else { 0 };
        image::Rgb([v, v, v])
    });
    let path = home.path().join("board.png");
    picture.save(&path).unwrap();
    let mut xy = Xy::start(home.path(), &["--view", path.to_str().unwrap()]);
    let deadline = Instant::now() + Duration::from_secs(10);
    let octant = |c: char| ('\u{1CD00}'..='\u{1CDE5}').contains(&c);
    while !xy.contents().chars().any(octant) {
        assert!(
            Instant::now() < deadline,
            "no octant on the screen:\n{}",
            xy.contents()
        );
        thread::sleep(Duration::from_millis(30));
    }
    xy.press("q");
    assert!(xy.wait_exit(), "Q: exit code 0");
}
