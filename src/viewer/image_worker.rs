//! The process that decodes an image (docs/plans/autoview-worker.md):
//! `xy --image-worker`, one for each image, as the PDF's, the book's and the
//! table's. A decoder that overflows its stack or its memory ends that
//! process and not the program.
//!
//! - `protocol`: the request (the limits and the bytes of the image) and
//!   the answer (what the header says and the picture kept, or why not).
//! - `worker`: the process, which shuts itself in before it reads the
//!   request and opens no file.
//! - `client`: the viewer's side, which starts it, waits and kills it.

pub mod client;
pub mod protocol;
pub mod worker;
