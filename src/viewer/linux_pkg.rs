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
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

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

/// Bytes of the start of a package file the Scan reads for the first phase
/// (the viewer's window, rounded to what a control part needs).
const SCAN_HEAD: u64 = 16 << 20;

/// What the Scan says of a package: `Ok(Some(line))` when it has an install
/// script or a strong warning. Reads as the V does, in two phases and
/// synchronously (the second only for `.deb` and Arch, which have a data tar to
/// list), with `time` for the second. A package that does not qualify and
/// whose second phase stopped early is `Err(why)`: the Scan cannot say it has
/// nothing. `limit` caps the decompressed start of an Arch package.
/// A file that is no package is `Ok(None)`.
pub fn scan_file(path: &Path, limit: u64, time: Duration) -> Result<Option<String>, String> {
    use std::io::Read;
    let mut raw = Vec::new();
    let mut file = crate::viewer::open_regular(path).map_err(|e| format!("cannot be read: {e}"))?;
    let size = file.metadata().map(|m| m.len()).unwrap_or(0);
    (&mut file)
        .take(SCAN_HEAD)
        .read_to_end(&mut raw)
        .map_err(|e| format!("cannot be read: {e}"))?;
    let cut = size > raw.len() as u64;
    let Some((data, cut, compressed)) = unpack(&raw, cut, limit, time)? else {
        return Ok(None);
    };
    let Some(format) = detect(&data) else {
        return Ok(None);
    };
    if compressed && format != Format::Arch {
        return Ok(None);
    }
    let mut pkg = read_head(format, &data, cut)?;
    drop(data);
    let mut note = None;
    if matches!(format, Format::Deb | Format::Arch) {
        let stop = AtomicBool::new(false);
        let tail = read_tail(path, format, time, &stop);
        note = tail.note.clone();
        apply_tail(&mut pkg, tail);
    }
    let warns = checks::warnings(&pkg);
    match (checks::scan_summary(&pkg, &warns), note) {
        (Some(line), _) => Ok(Some(line)),
        (None, Some(why)) => Err(why),
        (None, None) => Ok(None),
    }
}

/// The same for a package already in memory, inside an archive. Best-effort:
/// only the first phase runs (no data tar is read from memory), so a package
/// whose file list is in its data part (a `.deb` without `md5sums`, an Arch
/// package without `.MTREE`) is cleared only by its scripts and what its
/// header says. `data` is the file as stored; an Arch package is decompressed
/// within `limit` bytes and `time`.
pub fn scan_bytes(data: &[u8], limit: u64, time: Duration) -> Result<Option<String>, String> {
    let cut = data.len() as u64 >= limit;
    let Some((data, cut, compressed)) = unpack(data, cut, limit, time)? else {
        return Ok(None);
    };
    let Some(format) = detect(&data) else {
        return Ok(None);
    };
    if compressed && format != Format::Arch {
        return Ok(None);
    }
    let pkg = read_head(format, &data, cut)?;
    let warns = checks::warnings(&pkg);
    Ok(checks::scan_summary(&pkg, &warns))
}

/// `raw` as it is, or decompressed (one level) when it starts as a
/// compressed stream; the flags say whether the result is cut and whether it
/// was decompressed. `None` is a start that gave nothing.
#[allow(clippy::type_complexity)]
fn unpack(
    raw: &[u8],
    cut: bool,
    limit: u64,
    time: Duration,
) -> Result<Option<(std::borrow::Cow<'_, [u8]>, bool, bool)>, String> {
    use std::borrow::Cow;
    let Some(kind) = crate::decompress::sniff(raw) else {
        return Ok(Some((Cow::Borrowed(raw), cut, false)));
    };
    let limits = crate::decompress::Limits {
        output: usize::try_from(limit).unwrap_or(usize::MAX),
        dict: crate::decompress::VIEW_DICT,
        time,
    };
    let d = crate::decompress::decompress(raw, kind, limits);
    // The decoder running out of input is expected when the read cut the file.
    let expected = cut && d.note.as_deref() == Some(crate::decompress::TRUNCATED);
    if d.data.is_empty() {
        return match d.note {
            Some(note) if !expected => Err(note),
            _ => Ok(None),
        };
    }
    Ok(Some((Cow::Owned(d.data), cut || d.cut, true)))
}
