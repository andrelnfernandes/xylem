//! The viewer's side of a process apart: starts it, sends a frame, waits for
//! the answer with a deadline, kills it on Esc or when the time is up, and
//! says how it died. What the frames mean is each reader's own
//! (`pdf::client`, `typeset::client`).

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use super::frames::{read_frame_within, write_frame};
use super::limits::OUT_OF_MEMORY;
use super::sandbox::Shut;

/// What is kept of the process's stderr: its end.
const KEPT_ERRORS: usize = 4096;
/// How often the wait looks at Esc and at the clock.
const TICK: Duration = Duration::from_millis(20);

/// How a process failed to answer. But for `Start`, it is dead by then.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Death {
    /// It ran out of the memory it is allowed, and died.
    OutOfMemory,
    /// It took longer than allowed, and was killed.
    TooLong,
    /// It died some other way, or wrote a frame over its ceiling.
    Crashed,
    /// Esc: it was killed because no one waits for it any more.
    Cancelled,
    /// It could not be started.
    Start,
    /// It tried a call the kernel does not let it make, shut in as it is
    /// (`super::sandbox`), and was killed.
    Forbidden,
}

/// The program that is the process: this one. In the tests, the `xy`
/// that `cargo test` builds for the e2e tests (see [`test_program`]).
///
/// On Linux, `/proc/self/exe`: the program running, even once its file was
/// replaced (an upgrade of the package, a new build) and the path of
/// `current_exe` names a file deleted. So the PDF process is always of the
/// same version as the viewer that speaks to it.
pub(crate) fn program() -> Option<PathBuf> {
    let me = std::env::current_exe().ok()?;
    if cfg!(test) {
        return Some(test_program(&me));
    }
    let running = Path::new("/proc/self/exe");
    if cfg!(any(target_os = "linux", target_os = "android")) && running.exists() {
        return Some(running.to_path_buf());
    }
    Some(me)
}

/// The `xy` the unit tests start: no variable of Cargo names it for them,
/// and where the test program is depends on the version of Cargo
/// (`target/debug/deps/`, or `target/debug/build/xylem-fm/<hash>/out/` in
/// the newer layout). So it is looked for in the folders above the test
/// program, and then in the project's `target/debug`, for a `build-dir`
/// apart.
fn test_program(me: &Path) -> PathBuf {
    let name = format!("xy{}", std::env::consts::EXE_SUFFIX);
    let project = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/debug");
    me.ancestors()
        .skip(1)
        .chain(std::iter::once(project.as_path()))
        .map(|dir| dir.join(&name))
        .find(|xy| xy.is_file())
        .unwrap_or_else(|| panic!("no {name} above {}: `cargo test` builds it", me.display()))
}

/// Whether the process is shut in (`pdf_sandbox`, on unless the user turned
/// it off).
static SHUT: AtomicBool = AtomicBool::new(true);

/// Sets whether the next processes are shut in.
pub fn set_sandbox(on: bool) {
    SHUT.store(on, Ordering::Relaxed);
}

/// Whether the processes are shut in (`pdf_sandbox`).
pub fn sandbox_on() -> bool {
    SHUT.load(Ordering::Relaxed)
}

/// How the kernel shuts a process in on this machine: asked once of a
/// process that shuts itself in and reads nothing (`sandbox::check`), and
/// kept. Nothing enforced where there is no sandbox (other systems), and
/// where that process cannot be started or answers anything else.
pub fn shut_here() -> Shut {
    static HERE: OnceLock<Shut> = OnceLock::new();
    *HERE.get_or_init(|| {
        if !cfg!(target_os = "linux") {
            return Shut::default();
        }
        // A fuzz target is not `xy` and cannot be started as one.
        if cfg!(fuzzing) {
            return Shut {
                landlock: None,
                seccomp: true,
            };
        }
        let Some(program) = program() else {
            return Shut::default();
        };
        Command::new(program)
            .arg(super::sandbox::CHECK_ARG)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .env_clear()
            .output()
            .ok()
            .filter(|out| out.status.success())
            .map_or_else(Shut::default, |out| super::sandbox::checked(&out.stdout))
    })
}

/// Whether a process that reads for Autoview, on whatever file the cursor
/// passes over, is shut in enough for a parser in C: the option is on
/// (`on`) and the kernel enforces the seccomp filter (`shut`), which is what
/// stops every call but the ones the reader makes. Landlock alone
/// (an architecture with no filter) closes the files and the network and
/// leaves the other calls open: not enough.
pub fn shut_in_enough(on: bool, shut: Shut) -> bool {
    on && shut.seccomp
}

/// Whether the process ended by a call seccomp forbids (`SIGSYS`).
pub(crate) fn killed_by_the_sandbox(status: Option<std::process::ExitStatus>) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        status.and_then(|s| s.signal()) == Some(nix::libc::SIGSYS)
    }
    #[cfg(not(unix))]
    {
        let _ = status;
        false
    }
}

/// One running process: the PDF's (`--pdf-worker`) or the book's
/// (`--book-worker`), which take the same arguments and speak in the same
/// frames.
pub(crate) struct Process {
    child: Child,
    input: ChildStdin,
    answers: Receiver<std::io::Result<Option<Vec<u8>>>>,
    /// The ceiling on each frame waited for, to the thread that reads them:
    /// one for each wait. That thread reads the length of a frame and then
    /// waits here for the ceiling of whoever asks for it, so an answer that
    /// comes before the wait begins is not measured against no ceiling.
    ceilings: Sender<u32>,
    errors: Arc<Mutex<Vec<u8>>>,
}

impl Process {
    /// Starts `xy ARG MEMORY PATH [free]`.
    pub(crate) fn start(arg: &str, path: &Path, memory: u64) -> Result<Process, Death> {
        let mut command = Command::new(program().ok_or(Death::Start)?);
        command
            .arg(arg)
            .arg(memory.to_string())
            .arg(path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            // Nothing of Xylem's environment: the process needs none.
            .env_clear();
        if !SHUT.load(Ordering::Relaxed) {
            command.arg(super::FREE);
        }
        #[cfg(windows)]
        if let Some(root) = std::env::var_os("SystemRoot") {
            command.env("SystemRoot", root);
        }
        let mut child = command.spawn().map_err(|_| Death::Start)?;
        let (Some(input), Some(mut output), Some(mut stderr)) =
            (child.stdin.take(), child.stdout.take(), child.stderr.take())
        else {
            let _ = child.kill();
            let _ = child.wait();
            return Err(Death::Start);
        };
        let (ceilings, asked) = mpsc::channel::<u32>();
        let (send, answers) = mpsc::channel();
        std::thread::spawn(move || {
            loop {
                // No one waits any more (the `Process` is gone): no frame
                // is let through.
                let frame = read_frame_within(&mut output, || asked.recv().unwrap_or(0));
                let last = !matches!(frame, Ok(Some(_)));
                if send.send(frame).is_err() || last {
                    return;
                }
            }
        });
        let errors = Arc::new(Mutex::new(Vec::new()));
        let kept = errors.clone();
        std::thread::spawn(move || {
            let mut buf = [0; 1024];
            while let Ok(n) = stderr.read(&mut buf) {
                if n == 0 {
                    return;
                }
                let mut kept = kept.lock().unwrap_or_else(|e| e.into_inner());
                kept.extend_from_slice(&buf[..n]);
                let over = kept.len().saturating_sub(KEPT_ERRORS);
                kept.drain(..over);
            }
        });
        Ok(Process {
            child,
            input,
            answers,
            ceilings,
            errors,
        })
    }

    /// Sends the frame `request` and waits for the frame that answers it,
    /// of at most `ceiling` bytes, for `time`. Any failure leaves the
    /// process dead; so must an answer the caller cannot read (`kill`).
    pub(crate) fn ask_frame(
        &mut self,
        request: &[u8],
        ceiling: u32,
        time: Duration,
        stop: &AtomicBool,
    ) -> Result<Vec<u8>, Death> {
        if write_frame(&mut self.input, request).is_err() {
            return Err(self.death());
        }
        self.wait_frame(ceiling, time, stop)
    }

    /// Waits for the next frame the process sends with nothing asked, of at
    /// most `ceiling` bytes, for `time`. It fails as `ask_frame` does.
    pub(crate) fn wait_frame(
        &mut self,
        ceiling: u32,
        time: Duration,
        stop: &AtomicBool,
    ) -> Result<Vec<u8>, Death> {
        let _ = self.ceilings.send(ceiling);
        let deadline = Instant::now() + time;
        loop {
            match self.answers.recv_timeout(TICK) {
                Ok(Ok(Some(frame))) => return Ok(frame),
                Ok(_) | Err(RecvTimeoutError::Disconnected) => return Err(self.death()),
                Err(RecvTimeoutError::Timeout) => {
                    if stop.load(Ordering::Relaxed) {
                        self.kill();
                        return Err(Death::Cancelled);
                    }
                    if Instant::now() >= deadline {
                        self.kill();
                        return Err(Death::TooLong);
                    }
                }
            }
        }
    }

    /// The process stopped answering: why.
    fn death(&mut self) -> Death {
        // The output closed; the process is ending, or wrote something past
        // its ceiling and is killed.
        let _ = self.child.kill();
        let status = self.child.wait().ok();
        // The thread that reads stderr ends with the process; a moment for it.
        let until = Instant::now() + Duration::from_millis(200);
        let said_memory = loop {
            let said = {
                let kept = self.errors.lock().unwrap_or_else(|e| e.into_inner());
                memchr::memmem::find(&kept, b"memory allocation of").is_some()
            };
            if said || Instant::now() >= until {
                break said;
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        if said_memory || status.and_then(|s| s.code()) == Some(OUT_OF_MEMORY) {
            Death::OutOfMemory
        } else if killed_by_the_sandbox(status) {
            Death::Forbidden
        } else {
            Death::Crashed
        }
    }

    pub(crate) fn kill(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        self.kill();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewer::image::AUTOVIEW;
    use crate::viewer::image_worker::protocol::{max_answer, request};
    use crate::viewer::image_worker::worker::ARG;

    /// The process may answer before the viewer begins to wait (a loaded
    /// machine): the answer is then measured against the ceiling of that
    /// wait, not against none.
    #[test]
    fn an_answer_that_comes_before_the_wait_is_still_read() {
        let stop = AtomicBool::new(false);
        let mut process = Process::start(ARG, Path::new("-"), 256 << 20).unwrap();
        write_frame(&mut process.input, &request(AUTOVIEW, b"not an image")).unwrap();
        // Long enough for the process to answer and end.
        std::thread::sleep(Duration::from_millis(500));
        let frame = process.wait_frame(max_answer(AUTOVIEW), Duration::from_secs(20), &stop);
        assert!(frame.is_ok(), "{frame:?}");
    }

    #[test]
    fn a_frame_over_the_ceiling_of_its_wait_is_refused() {
        let stop = AtomicBool::new(false);
        let mut process = Process::start(ARG, Path::new("-"), 256 << 20).unwrap();
        let asked = request(AUTOVIEW, b"not an image");
        let frame = process.ask_frame(&asked, 2, Duration::from_secs(20), &stop);
        assert_eq!(frame, Err(Death::Crashed));
    }
}
