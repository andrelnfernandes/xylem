//! A process apart shut in by the kernel (docs/plans/sandbox-pdf.md), on
//! Linux, once its file is open and before a byte of it is read:
//!
//! - **Landlock** handles every right on files the kernel knows and grants
//!   none: nothing can be opened, created, removed, renamed or run. On newer
//!   kernels it also closes TCP (ABI 4) and signals and abstract Unix sockets
//!   to other processes (ABI 6). Best effort: what the kernel has.
//! - **seccomp** lets through only the calls the reader makes ([`Calls`]),
//!   found with `strace` on real and broken files; any other kills the process
//!   (`SIGSYS`), which the viewer tells as `Failure::Forbidden`.
//!
//! The reader needs no file but the PDF (hayro carries its fonts and CMaps)
//! and draws in this one thread (`num_threads: 0`).

/// How the process was shut in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Shut {
    /// The Landlock ABI enforced; `None`, none (no Landlock in the kernel).
    pub landlock: Option<u8>,
    /// The seccomp filter is on.
    pub seccomp: bool,
}

/// How a reader reads its file, which says the calls it is let make.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Calls {
    /// From its start to its end, once: the PDF and the book, read whole
    /// into memory. `read` on the file and on the input, and nothing else.
    Stream,
    /// Here and there: a table (`table_worker`), whose reader goes to the
    /// footer, then to each page, on the file and on copies of its
    /// descriptor. Also the calls that move in a file, read at a place,
    /// say its size and copy its descriptor; none of them takes a path.
    Seeks,
}

/// Shuts the process in, as far as the system allows. `file` is the file it
/// reads, the only one it may read besides its input.
pub fn shut_in(file: Option<&std::fs::File>, calls: Calls) -> Shut {
    imp::shut_in(file, calls)
}

/// The argument of the process that says how the kernel shuts a process in
/// here: `xy --sandbox-check`.
pub const CHECK_ARG: &str = "--sandbox-check";

/// The process of [`CHECK_ARG`]: shuts itself in as a reader with no file
/// does, writes what the kernel enforced (two bytes: the Landlock ABI, 0 for
/// none, and whether the seccomp filter is on) and ends. It reads nothing.
pub fn check() -> i32 {
    use std::io::Write;
    let shut = shut_in(None, Calls::Stream);
    let answer = [
        shut.landlock.map_or(0, |abi| abi.max(1)),
        u8::from(shut.seccomp),
    ];
    match std::io::stdout().write_all(&answer) {
        Ok(()) => 0,
        Err(_) => 1,
    }
}

/// What [`check`] wrote; anything else is a process that is not shut in.
pub fn checked(answer: &[u8]) -> Shut {
    match answer {
        [landlock, seccomp @ (0 | 1)] => Shut {
            landlock: (*landlock > 0).then_some(*landlock),
            seccomp: *seccomp == 1,
        },
        _ => Shut::default(),
    }
}

/// For the tests (debug builds only): tries what a process must not do once
/// shut in, says on stdout what it could, and ends. A forbidden call kills
/// it (`SIGSYS`) before it says anything.
#[cfg(debug_assertions)]
pub fn probe(what: &str, path: &std::path::Path) -> i32 {
    let done = match what {
        "open" => std::fs::File::open(path).is_ok(),
        "create" => std::fs::File::create(path.with_extension("probe")).is_ok(),
        "connect" => {
            std::net::TcpStream::connect("127.0.0.1:9").is_ok()
                || std::net::TcpListener::bind("127.0.0.1:0").is_ok()
        }
        "spawn" => std::process::Command::new("true").status().is_ok(),
        _ => return 2,
    };
    println!("{what} {}", if done { "done" } else { "refused" });
    0
}

#[cfg(target_os = "linux")]
mod imp {
    use super::{Calls, Shut};

    pub fn shut_in(file: Option<&std::fs::File>, calls: Calls) -> Shut {
        use std::os::fd::AsRawFd;
        let file = file.map(AsRawFd::as_raw_fd);
        // Landlock first: its own calls are not on the list of seccomp.
        let landlock = landlock();
        Shut {
            landlock,
            seccomp: seccomp(file, calls),
        }
    }

    fn landlock() -> Option<u8> {
        use landlock::{
            ABI, Access, AccessFs, AccessNet, LandlockStatus, Ruleset, RulesetAttr, RulesetStatus,
            Scope,
        };
        // The newest ABI this crate knows: the kernel's own is used, as far
        // as it goes (best effort, the default).
        const ALL: ABI = ABI::V6;
        let status = Ruleset::default()
            .handle_access(AccessFs::from_all(ALL))
            .ok()?
            .handle_access(AccessNet::from_all(ALL))
            .ok()?
            .scope(Scope::from_all(ALL))
            .ok()?
            .create()
            .ok()?
            .restrict_self()
            .ok()?;
        match (status.ruleset, status.landlock) {
            (RulesetStatus::NotEnforced, _) => None,
            (_, LandlockStatus::Available { effective_abi, .. }) => Some(effective_abi as u8),
            _ => Some(0),
        }
    }

    #[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
    fn seccomp(pdf: Option<i32>, calls: Calls) -> bool {
        use seccompiler::{
            BpfProgram, SeccompAction, SeccompCmpArgLen, SeccompCmpOp, SeccompCondition,
            SeccompFilter, SeccompRule,
        };
        use std::collections::BTreeMap;

        let when = |arg: u8, op: SeccompCmpOp, value: u64| {
            SeccompCondition::new(arg, SeccompCmpArgLen::Dword, op, value)
                .and_then(|c| SeccompRule::new(vec![c]))
        };
        let on_fd = |fds: &[i32]| -> Result<Vec<SeccompRule>, seccompiler::BackendError> {
            fds.iter()
                .map(|&fd| when(0, SeccompCmpOp::Eq, fd as u64))
                .collect()
        };
        let build = || -> Result<BpfProgram, seccompiler::Error> {
            let mut rules: BTreeMap<i64, Vec<SeccompRule>> = BTreeMap::new();
            // Any arguments: memory, the clock, randomness for HashMap, the
            // end, and the files the process already holds being closed.
            for call in [
                nix::libc::SYS_brk,
                nix::libc::SYS_munmap,
                nix::libc::SYS_mremap,
                nix::libc::SYS_madvise,
                nix::libc::SYS_futex,
                nix::libc::SYS_getrandom,
                nix::libc::SYS_clock_gettime,
                nix::libc::SYS_rt_sigprocmask,
                nix::libc::SYS_rt_sigreturn,
                nix::libc::SYS_sigaltstack,
                nix::libc::SYS_getpid,
                nix::libc::SYS_gettid,
                nix::libc::SYS_close,
                nix::libc::SYS_exit,
                nix::libc::SYS_exit_group,
            ] {
                rules.insert(call, Vec::new());
            }
            // The requests and the file are read; the answers and the errors
            // written.
            let mut reads = vec![0];
            reads.extend(pdf);
            match calls {
                Calls::Stream => {
                    rules.insert(nix::libc::SYS_read, on_fd(&reads)?);
                }
                Calls::Seeks => {
                    // Copies of the file's descriptor are read too. No call
                    // let through opens a file, so any descriptor read is
                    // one the process held when it was shut in.
                    rules.insert(nix::libc::SYS_read, Vec::new());
                    // Moving in the file, reading at a place, its size.
                    for call in [
                        nix::libc::SYS_lseek,
                        nix::libc::SYS_pread64,
                        nix::libc::SYS_fstat,
                    ] {
                        rules.insert(call, Vec::new());
                    }
                    // The size again, as the std and musl ask for it: by
                    // the descriptor, with an empty path (`AT_EMPTY_PATH`).
                    // The filter cannot see that the path is empty; with
                    // one, the call would tell that a file exists and its
                    // size, and still open nothing.
                    let empty = nix::libc::AT_EMPTY_PATH as u64;
                    rules.insert(
                        nix::libc::SYS_statx,
                        vec![when(2, SeccompCmpOp::MaskedEq(empty), empty)?],
                    );
                    rules.insert(
                        nix::libc::SYS_newfstatat,
                        vec![when(3, SeccompCmpOp::MaskedEq(empty), empty)?],
                    );
                }
            }
            rules.insert(nix::libc::SYS_write, on_fd(&[1, 2])?);
            // Memory, never executable.
            rules.insert(
                nix::libc::SYS_mmap,
                vec![when(
                    2,
                    SeccompCmpOp::MaskedEq(nix::libc::PROT_EXEC as u64),
                    0,
                )?],
            );
            // The std asks whether a file is still open when it closes it
            // (`F_GETFD`); nothing else of `fcntl` for a file read once.
            let mut fcntl = vec![when(1, SeccompCmpOp::Eq, nix::libc::F_GETFD as u64)?];
            if calls == Calls::Seeks {
                // A copy of the file's descriptor (`File::try_clone`).
                fcntl.push(when(
                    1,
                    SeccompCmpOp::Eq,
                    nix::libc::F_DUPFD_CLOEXEC as u64,
                )?);
                // musl then marks the copy close-on-exec again, for the
                // kernels that did not; no other flag of a descriptor.
                fcntl.push(SeccompRule::new(vec![
                    SeccompCondition::new(
                        1,
                        SeccompCmpArgLen::Dword,
                        SeccompCmpOp::Eq,
                        nix::libc::F_SETFD as u64,
                    )?,
                    SeccompCondition::new(
                        2,
                        SeccompCmpArgLen::Dword,
                        SeccompCmpOp::Eq,
                        nix::libc::FD_CLOEXEC as u64,
                    )?,
                ])?);
            }
            rules.insert(nix::libc::SYS_fcntl, fcntl);
            // `abort`, when the memory runs out: a signal to itself only
            // (`tgkill` in glibc, `tkill` in musl).
            let me = u64::from(std::process::id());
            for call in [nix::libc::SYS_tgkill, nix::libc::SYS_tkill] {
                rules.insert(call, vec![when(0, SeccompCmpOp::Eq, me)?]);
            }
            let filter = SeccompFilter::new(
                rules,
                SeccompAction::KillProcess,
                SeccompAction::Allow,
                std::env::consts::ARCH.try_into()?,
            )?;
            Ok(filter.try_into()?)
        };
        match build() {
            Ok(program) => seccompiler::apply_filter(&program).is_ok(),
            Err(_) => false,
        }
    }

    /// Another architecture: seccompiler makes filters only for x86_64 and
    /// aarch64, and Landlock stays alone.
    #[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
    fn seccomp(_pdf: Option<i32>, _calls: Calls) -> bool {
        false
    }
}

#[cfg(not(target_os = "linux"))]
mod imp {
    use super::{Calls, Shut};

    pub fn shut_in(_file: Option<&std::fs::File>, _calls: Calls) -> Shut {
        Shut::default()
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use std::os::unix::process::ExitStatusExt;
    use std::process::Command;

    /// Runs the real process on `pdf`, shut in or free, to try `what`
    /// (`worker::probe`): what it said, or that the kernel killed it.
    fn probe(arg: &str, pdf: &std::path::Path, free: bool, what: &str) -> String {
        let xy = super::super::process::program().unwrap();
        let shut = if free { super::super::FREE } else { "shut" };
        let out = Command::new(xy)
            .args([arg, "2147483648"])
            .arg(pdf)
            .args([shut, what])
            .env_clear()
            .output()
            .unwrap();
        if out.status.signal() == Some(nix::libc::SIGSYS) {
            return "killed".into();
        }
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    #[test]
    fn the_process_shut_in_can_do_nothing_but_read_its_pdf() {
        let tmp = crate::testing::tempdir();
        let pdf = tmp.path().join("a.pdf");
        std::fs::write(
            &pdf,
            crate::viewer::pdf::testing::pdf(&[(crate::viewer::pdf::testing::SQUARE, false)]),
        )
        .unwrap();
        // The PDF's process, the table's and the report's, which are let
        // make more calls (`Calls::Seeks`) when they have a file, and the
        // image's, which has no file at all: none of them does any of this.
        for arg in [
            crate::viewer::pdf::worker::ARG,
            crate::viewer::table_worker::worker::ARG,
            crate::viewer::image_worker::worker::ARG,
            crate::viewer::report_worker::worker::ARG,
        ] {
            for what in ["open", "create", "connect", "spawn"] {
                // Free, it can: the prison is what stops it.
                assert_eq!(
                    probe(arg, &pdf, true, what),
                    format!("{what} done"),
                    "{arg} {what}"
                );
                // Shut in: killed by seccomp, or refused by Landlock alone
                // on an architecture without the filter.
                let shut = probe(arg, &pdf, false, what);
                assert!(
                    shut == "killed" || shut == format!("{what} refused"),
                    "{arg} {what}: {shut}"
                );
            }
        }
    }

    #[test]
    fn the_process_that_checks_says_what_the_kernel_enforced() {
        use super::{Shut, checked};
        // What the process writes, and what is no answer of its.
        let both = Shut {
            landlock: Some(6),
            seccomp: true,
        };
        assert_eq!(checked(&[6, 1]), both);
        let filter = Shut {
            landlock: None,
            seccomp: true,
        };
        assert_eq!(checked(&[0, 1]), filter);
        for none in [&[][..], &[6], &[6, 2], &[6, 1, 0]] {
            assert_eq!(checked(none), Shut::default(), "{none:?}");
        }
        // The real process, here: on these architectures the filter is on.
        let here = super::super::process::shut_here();
        if cfg!(any(target_arch = "x86_64", target_arch = "aarch64")) {
            assert!(here.seccomp, "{here:?}");
        } else {
            assert!(!here.seccomp, "{here:?}");
        }
    }

    #[test]
    fn autoview_takes_a_parser_in_c_only_behind_the_seccomp_filter() {
        use super::super::process::shut_in_enough;
        use super::Shut;
        let shut = |landlock, seccomp| Shut { landlock, seccomp };
        assert!(shut_in_enough(true, shut(Some(6), true)));
        // An old kernel: the filter with no Landlock.
        assert!(shut_in_enough(true, shut(None, true)));
        // Another architecture: Landlock alone.
        assert!(!shut_in_enough(true, shut(Some(6), false)));
        assert!(!shut_in_enough(true, shut(None, false)));
        // `sandbox = false`.
        assert!(!shut_in_enough(false, shut(Some(6), true)));
    }

    #[test]
    fn a_death_by_a_forbidden_call_is_told_apart() {
        let sys = std::process::ExitStatus::from_raw(nix::libc::SIGSYS);
        assert!(super::super::process::killed_by_the_sandbox(Some(sys)));
        let abort = std::process::ExitStatus::from_raw(nix::libc::SIGABRT);
        assert!(!super::super::process::killed_by_the_sandbox(Some(abort)));
        assert!(!super::super::process::killed_by_the_sandbox(None));
    }
}
