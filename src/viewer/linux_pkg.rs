//! Linux package report (`.deb`, `.rpm` and Arch packages): metadata,
//! relations, maintainer scripts and the file list, read without extracting
//! anything and without running anything. Package files are hostile input.

pub mod ar;
pub mod arch;
pub mod checks;
pub mod deb;
pub mod decode;
pub mod limits;
pub mod model;
pub mod report;
pub mod rpm;
pub mod tail;
#[cfg(test)]
pub mod testpkg;

#[cfg(test)]
pub use model::{FilesFrom, Script};
pub use model::{Format, Package};
pub use report::render;
pub use tail::{Tail, apply_tail, read_tail};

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

/// The report of a package from its head. `cut` tells that `data` is only the
/// beginning of the file.
pub fn read_head(format: Format, data: &[u8], cut: bool) -> Result<Package, String> {
    match format {
        Format::Deb => deb::read_head(data, cut),
        Format::Rpm => rpm::read_head(data, cut),
        Format::Arch => arch::read_head(data, cut),
    }
}
