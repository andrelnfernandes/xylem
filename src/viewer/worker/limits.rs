//! The ceiling on the memory of the PDF process, put by the process on
//! itself before it reads the file.
//!
//! - Linux and FreeBSD: `RLIMIT_AS` (`RLIMIT_VMEM` on FreeBSD); NetBSD and
//!   OpenBSD: `RLIMIT_DATA`. An allocation above it fails, and Rust
//!   aborts with "memory allocation of N bytes failed", which the viewer
//!   reads on stderr.
//! - macOS does not hold to `RLIMIT_AS`: a thread looks at the peak resident
//!   memory every 20 ms and ends the process with `OUT_OF_MEMORY` above the
//!   ceiling.
//! - Windows: a Job Object with a memory limit, which the process joins.
//!
//! No core file either: a crash on a hostile PDF should leave nothing behind.

/// The exit code of a process ended for its memory by its own watch.
pub const OUT_OF_MEMORY: i32 = 86;

pub fn apply(memory: u64) {
    imp::apply(memory);
}

#[cfg(all(unix, not(target_os = "macos")))]
mod imp {
    use nix::sys::resource::{Resource, rlim_t, setrlimit};

    /// The ceiling on the address space. `nix` names it `RLIMIT_VMEM` on
    /// FreeBSD, where `RLIMIT_AS` is an alias of it, and leaves it out on
    /// NetBSD and OpenBSD: there the data segment, which `malloc` grows.
    #[cfg(not(any(target_os = "freebsd", target_os = "netbsd", target_os = "openbsd")))]
    const ADDRESS_SPACE: Resource = Resource::RLIMIT_AS;
    #[cfg(target_os = "freebsd")]
    const ADDRESS_SPACE: Resource = Resource::RLIMIT_VMEM;
    #[cfg(any(target_os = "netbsd", target_os = "openbsd"))]
    const ADDRESS_SPACE: Resource = Resource::RLIMIT_DATA;

    pub fn apply(memory: u64) {
        let _ = setrlimit(Resource::RLIMIT_CORE, 0, 0);
        let memory = limit(memory);
        let _ = setrlimit(ADDRESS_SPACE, memory, memory);
    }

    /// `memory` as an `rlim_t`, which is `u64` on Linux and `i64` on the
    /// BSDs: a value above its range is its largest.
    #[allow(clippy::useless_conversion, clippy::unnecessary_fallible_conversions)]
    fn limit(memory: u64) -> rlim_t {
        rlim_t::try_from(memory).unwrap_or(rlim_t::MAX)
    }
}

#[cfg(target_os = "macos")]
mod imp {
    use nix::sys::resource::{Resource, UsageWho, getrusage, setrlimit};
    use std::time::Duration;

    pub fn apply(memory: u64) {
        let _ = setrlimit(Resource::RLIMIT_CORE, 0, 0);
        std::thread::spawn(move || {
            loop {
                // In bytes on macOS.
                if let Ok(usage) = getrusage(UsageWho::RUSAGE_SELF)
                    && usage.max_rss() as u64 > memory
                {
                    std::process::exit(super::OUT_OF_MEMORY);
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        });
    }
}

#[cfg(windows)]
mod imp {
    use windows_sys::Win32::System::JobObjects::{
        AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION,
        JOB_OBJECT_LIMIT_PROCESS_MEMORY, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
        JobObjectExtendedLimitInformation, SetInformationJobObject,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    pub fn apply(memory: u64) {
        // SAFETY: the calls get valid pointers (null for the optional
        // attributes and name, a zeroed structure that lives through the
        // call) and the handles they return. The job handle is never
        // closed: it holds the limit while the process lives.
        unsafe {
            let job = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if job.is_null() {
                return;
            }
            let mut info: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            info.BasicLimitInformation.LimitFlags =
                JOB_OBJECT_LIMIT_PROCESS_MEMORY | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
            info.ProcessMemoryLimit = usize::try_from(memory).unwrap_or(usize::MAX);
            let set = SetInformationJobObject(
                job,
                JobObjectExtendedLimitInformation,
                (&raw const info).cast(),
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            );
            if set != 0 {
                AssignProcessToJobObject(job, GetCurrentProcess());
            }
        }
    }
}
