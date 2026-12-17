//! The process that reads a file into a report
//! (docs/plans/autoview-worker.md): `xy --report-worker`, one for each
//! file, as the image's. It runs the readers of certificates and keys
//! (`super::certs`) and of executables (`super::binaries`), and sends back
//! the events of the document, which the viewer lays out. A reader that
//! overflows its stack or its memory ends that process and not the program.
//!
//! - `protocol`: the request (what to read, and the bytes when the viewer
//!   has them) and the answer (the events, or why there are none).
//! - `worker`: the process, shut in before it reads a byte of the file.
//! - `client`: the viewer's side, which starts it, waits and kills it.

pub mod client;
pub mod protocol;
pub mod worker;
