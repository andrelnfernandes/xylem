//! Linux package report (`.deb`, `.rpm` and Arch packages): metadata,
//! relations, maintainer scripts and the file list, read without extracting
//! anything and without running anything. Package files are hostile input.

// Later tasks of the package viewer use these items.
#[allow(dead_code)]
pub mod ar;
#[allow(dead_code)]
pub mod arch;
#[allow(dead_code)]
pub mod checks;
#[allow(dead_code)]
pub mod deb;
#[allow(dead_code)]
pub mod decode;
#[allow(dead_code)]
pub mod limits;
#[allow(dead_code)]
pub mod model;
#[allow(dead_code)]
pub mod report;
#[allow(dead_code)]
pub mod rpm;
#[allow(dead_code)]
pub mod tail;
#[cfg(test)]
mod testpkg;

#[allow(unused_imports)]
pub use model::{FileEntry, FilesFrom, Format, Package, Script, escape_bytes, package_path};
#[allow(unused_imports)]
pub use report::render;
#[allow(unused_imports)]
pub use tail::{Tail, apply_tail, read_tail};

// Used by the viewer in a later task.
#[allow(dead_code)]
/// The format of a package file, from its first bytes.
pub fn detect(data: &[u8]) -> Option<Format> {
    if deb::is_deb(data) {
        Some(Format::Deb)
    } else if rpm::is_rpm(data) {
        Some(Format::Rpm)
    } else if arch::is_arch(data) {
        Some(Format::Arch)
    } else {
        None
    }
}

// Used by the viewer in a later task.
#[allow(dead_code)]
/// The report of a package from its head. `cut` tells that `data` is only the
/// beginning of the file.
pub fn read_head(format: Format, data: &[u8], cut: bool) -> Result<Package, String> {
    match format {
        Format::Deb => deb::read_head(data, cut),
        Format::Rpm => rpm::read_head(data, cut),
        Format::Arch => arch::read_head(data, cut),
    }
}
