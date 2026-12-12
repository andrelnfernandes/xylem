//! The PDF process shut in by the kernel (docs/plans/sandbox-pdf.md), on
//! Linux, once the PDF is open and before a byte of it is read:
//!
//! - **Landlock** handles every right on files the kernel knows and grants
//!   none: nothing can be opened, created, removed, renamed or run. On newer
//!   kernels it also closes TCP (ABI 4) and signals and abstract Unix sockets
//!   to other processes (ABI 6). Best effort: what the kernel has.
//! - **seccomp** lets through only the calls the reader makes, found with
//!   `strace` on real and broken PDFs; any other kills the process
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

/// Shuts the process in, as far as the system allows. `pdf` is the PDF, the
/// only file it may read besides its input.
pub fn shut_in(pdf: Option<&std::fs::File>) -> Shut {
    imp::shut_in(pdf)
}

#[cfg(target_os = "linux")]
mod imp {
    use super::Shut;

    pub fn shut_in(pdf: Option<&std::fs::File>) -> Shut {
        use std::os::fd::AsRawFd;
        let pdf = pdf.map(AsRawFd::as_raw_fd);
        // Landlock first: its own calls are not on the list of seccomp.
        let landlock = landlock();
        Shut {
            landlock,
            seccomp: seccomp(pdf),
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
    fn seccomp(pdf: Option<i32>) -> bool {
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
            // The requests and the PDF are read; the answers and the errors
            // written.
            let mut reads = vec![0];
            reads.extend(pdf);
            rules.insert(nix::libc::SYS_read, on_fd(&reads)?);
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
            // (`F_GETFD`); nothing else of `fcntl`.
            rules.insert(
                nix::libc::SYS_fcntl,
                vec![when(1, SeccompCmpOp::Eq, nix::libc::F_GETFD as u64)?],
            );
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
    fn seccomp(_pdf: Option<i32>) -> bool {
        false
    }
}

#[cfg(not(target_os = "linux"))]
mod imp {
    use super::Shut;

    pub fn shut_in(_pdf: Option<&std::fs::File>) -> Shut {
        Shut::default()
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use std::os::unix::process::ExitStatusExt;
    use std::process::Command;

    /// Runs the real process on `pdf`, shut in or free, to try `what`
    /// (`worker::probe`): what it said, or that the kernel killed it.
    fn probe(pdf: &std::path::Path, free: bool, what: &str) -> String {
        let xy = super::super::client::program().unwrap();
        let shut = if free {
            super::super::worker::FREE
        } else {
            "shut"
        };
        let out = Command::new(xy)
            .args([super::super::worker::ARG, "2147483648"])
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
            super::super::testing::pdf(&[(super::super::testing::SQUARE, false)]),
        )
        .unwrap();
        for what in ["open", "create", "connect", "spawn"] {
            // Free, it can: the prison is what stops it.
            assert_eq!(probe(&pdf, true, what), format!("{what} done"), "{what}");
            // Shut in: killed by seccomp, or refused by Landlock alone on
            // an architecture without the filter.
            let shut = probe(&pdf, false, what);
            assert!(
                shut == "killed" || shut == format!("{what} refused"),
                "{what}: {shut}"
            );
        }
    }

    #[test]
    fn a_death_by_a_forbidden_call_is_told_apart() {
        let sys = std::process::ExitStatus::from_raw(nix::libc::SIGSYS);
        assert!(super::super::client::killed_by_the_sandbox(Some(sys)));
        let abort = std::process::ExitStatus::from_raw(nix::libc::SIGABRT);
        assert!(!super::super::client::killed_by_the_sandbox(Some(abort)));
        assert!(!super::super::client::killed_by_the_sandbox(None));
    }
}
