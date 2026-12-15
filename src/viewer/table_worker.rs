//! Tables read in a process apart (docs/plans/table-worker.md): `xy
//! --table-worker` (`worker`) reads the file with the same readers the
//! viewer has (`records`), shut in and with a ceiling on its memory
//! (`crate::viewer::worker`), and gives the viewer (`client`) what the
//! reader gives its sink, in frames (`protocol`). A fault in a reader, or
//! in the C it calls, costs that process and nothing else.

pub mod client;
pub mod protocol;
pub mod worker;
