//! Linux package report (`.deb`, `.rpm` and Arch packages): metadata,
//! relations, maintainer scripts and the file list, read without extracting
//! anything and without running anything. Package files are hostile input.

// Later tasks of the package viewer use these items.
#[allow(dead_code)]
pub mod checks;
#[allow(dead_code)]
pub mod limits;
#[allow(dead_code)]
pub mod model;

#[allow(unused_imports)]
pub use model::{FileEntry, FilesFrom, Format, Package, Script, escape_bytes, package_path};
