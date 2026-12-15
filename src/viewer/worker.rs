//! What the processes apart have in common: the PDF's (`pdf::worker`) and
//! the book's (`typeset::worker`). Each is this same program, started as
//! `xy ARG MEMORY PATH [free]`, that reads one hostile file and answers
//! requests on its standard input, one at a time, on its standard output.
//!
//! - `limits`: the ceiling the process puts on its own memory.
//! - `sandbox`: how it shuts itself in (Landlock and seccomp, on Linux)
//!   before it reads a byte of the file.
//! - `frames`: the frames the two sides talk in, each read up to a ceiling.
//! - `process`: the viewer's side, which starts the process, waits with a
//!   deadline, kills it and says how it died.

pub mod frames;
pub mod limits;
pub mod process;
pub mod sandbox;

/// The argument that leaves a process free, from the option
/// `pdf_sandbox = false`.
pub const FREE: &str = "free";
