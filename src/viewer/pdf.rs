//! PDF in the viewer (docs/plans/viewer-pdf.md). A PDF is read and drawn
//! only in a process apart, `xy --pdf-worker` (`worker`), with a ceiling on
//! its memory (`limits`) and a deadline on each request (`client`); the two
//! talk in frames (`protocol`). The viewer itself never parses the file.

// The viewer uses the client from stage 2 of the plan on; until then only
// the tests do.
#![cfg_attr(not(test), allow(dead_code))]

pub mod client;
pub mod limits;
pub mod protocol;
pub mod worker;
