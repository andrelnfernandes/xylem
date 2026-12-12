//! PDF in the viewer (docs/plans/viewer-pdf.md). A PDF is read and drawn
//! only in a process apart, `xy --pdf-worker` (`worker`), with a ceiling on
//! its memory (`limits`) and a deadline on each request (`client`); the two
//! talk in frames (`protocol`). The viewer itself never parses the file.

pub mod client;
pub mod facts;
pub mod limits;
pub mod pages;
pub mod protocol;
pub mod sandbox;
pub mod structure;
#[cfg(test)]
pub mod testing;
pub mod text;
pub mod texts;
pub mod worker;
