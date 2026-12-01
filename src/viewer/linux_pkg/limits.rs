//! Every cap of the package reader, in one place.

use std::time::Duration;

/// Decompressed bytes read from the data tar (`data.tar`, or the Arch tar).
pub const TAIL_BYTES: u64 = 2 << 30;
/// How long the V's second phase (the data tar's headers) may read: it runs
/// in the background and Esc stops it, so it may take longer than the first.
pub const TAIL_TIME: Duration = Duration::from_secs(60);
/// Most bytes of one GNU long-name/long-link or pax record that the tail lets
/// the `tar` crate read (it reads such a record whole into memory).
pub const LONG_RECORD_MAX: u64 = 1 << 20;
/// Bytes of one path or link target kept from the data tar; longer ones are
/// cut and end in "…".
pub const PATH_MAX_LEN: usize = 4096;
/// File entries read.
pub const MAX_FILES: usize = 1_000_000;
/// File list lines shown in the report; the rest is counted.
pub const FILES_SHOWN: usize = 10_000;
/// Bytes of each maintainer script shown.
pub const SCRIPT_MAX: usize = 1 << 20;
/// Decompressed bytes of `control.tar` and of `.MTREE`.
pub const CONTROL_MAX: u64 = 16 << 20;
/// Bytes of an RPM header section.
pub const RPM_HEADER_MAX: u64 = 256 << 20;
/// Entries of an RPM header index.
pub const RPM_INDEX_MAX: usize = 100_000;
/// Events (entries, members) read before giving up.
pub const MAX_EVENTS: usize = 1_000_000;
/// Bytes of one owner or group name kept; longer ones are cut and end in "…".
pub const OWNER_MAX_LEN: usize = 256;
/// Bytes of the names kept for one package's file list (paths, link targets,
/// owners and groups, after the cuts above): past it, the list stops and the
/// "Reading" lines say where.
pub const NAMES_BUDGET: usize = 128 << 20;
