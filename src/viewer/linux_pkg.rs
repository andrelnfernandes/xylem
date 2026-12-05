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
/// list), with `time` for each (so a compressed Arch package may take twice
/// that), and `stop` (the Scan's Esc) stopping the second. A package that
/// does not qualify and whose second phase stopped early is `Err(why)`: the
/// Scan cannot say it has nothing. `limit` caps the decompressed start of an
/// Arch package. A file that is no package is `Ok(None)`.
pub fn scan_file(
    path: &Path,
    limit: u64,
    time: Duration,
    stop: &AtomicBool,
) -> Result<Option<String>, String> {
    use std::io::Read;
    let mut raw = Vec::new();
    let mut file = crate::viewer::open_regular(path).map_err(|e| format!("cannot be read: {e}"))?;
    let size = file.metadata().map(|m| m.len()).unwrap_or(0);
    (&mut file)
        .take(SCAN_HEAD)
        .read_to_end(&mut raw)
        .map_err(|e| format!("cannot be read: {e}"))?;
    let cut = size > raw.len() as u64;
    scan_package(&raw, cut, limit, time, |format| {
        read_tail(path, format, time, stop)
    })
}

/// The same for a package already in memory, inside an archive: `data` is
/// the file as stored (at most `limit` bytes), and both phases read it from
/// memory, with the same caps.
pub fn scan_bytes(
    data: &[u8],
    limit: u64,
    time: Duration,
    stop: &AtomicBool,
) -> Result<Option<String>, String> {
    let cut = data.len() as u64 >= limit;
    scan_package(data, cut, limit, time, |format| {
        tail::read_tail_bytes(data, format, time, stop)
    })
}

/// Both phases of the Scan over the start `raw` of a package; `tail` reads
/// the second.
fn scan_package(
    raw: &[u8],
    cut: bool,
    limit: u64,
    time: Duration,
    tail: impl FnOnce(Format) -> Tail,
) -> Result<Option<String>, String> {
    let Some((data, cut, compressed)) = unpack(raw, cut, limit, time)? else {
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
        let tail = tail(format);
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

#[cfg(test)]
mod tests {
    use super::testpkg::{self, Item, Value};
    use super::*;
    use crate::decompress::{VIEW_DICT, memory_note};
    use decode::Codec;
    use proptest::collection::vec;
    use proptest::prelude::*;
    use std::io::Write;
    use std::time::Instant;

    const BOUND: Duration = Duration::from_secs(5);

    const CONTROL: &[u8] =
        b"Package: demo\nVersion: 1.0\nArchitecture: amd64\nInstalled-Size: 12\n\
Depends: libc6 (>= 2.36), foo | bar\nDescription: A demo\n long text\n";
    const MD5SUMS: &[u8] = b"d41d8cd98f00b204e9800998ecf8427e  usr/bin/demo\n\
d41d8cd98f00b204e9800998ecf8427e  usr/share/doc/demo/copyright\n";
    const PKGINFO: &str = "# Generated by makepkg\npkgname = demo\npkgver = 1.0-1\n\
pkgdesc = A demo\nbuilddate = 1700000000\nsize = 4096\narch = x86_64\nlicense = MIT\n\
depend = glibc\ndepend = bash>=5\nbackup = etc/demo.conf\n";
    const INSTALL: &str = "post_install() {\n  echo hello\n  systemctl enable demo\n}\n";
    const MTREE: &str = "#mtree\n/set type=file uid=0 gid=0 mode=644\n\
./usr/bin/demo mode=755 size=10\n./etc/demo.conf size=5\n\
./usr/lib/l type=link link=demo mode=777\n./usr/bin type=dir mode=755\n";

    fn items() -> Vec<Item> {
        vec![
            Item {
                path: "usr/bin/demo",
                mode: 0o4755,
                user: "root",
                link: None,
                body: b"binary",
            },
            Item {
                path: "etc/demo.conf",
                mode: 0o644,
                user: "root",
                link: None,
                body: b"conf",
            },
            Item {
                path: "usr/lib/l",
                mode: 0o777,
                user: "root",
                link: Some("demo"),
                body: b"",
            },
        ]
    }

    fn rpm_tags() -> Vec<(u32, Value)> {
        vec![
            (1000, Value::Str("demo")),
            (1001, Value::Str("1.0")),
            (1002, Value::Str("1")),
            (1022, Value::Str("x86_64")),
            (1024, Value::Str("echo hi\n")),
            (1086, Value::Str("/bin/sh")),
            (1116, Value::I32s(vec![0, 0, 1])),
            (1117, Value::Strs(vec!["demo", "su", "demo.conf"])),
            (1118, Value::Strs(vec!["/usr/bin/", "/etc/"])),
            (1030, Value::I16s(vec![0o100755, 0o104755, 0o100644])),
            (1039, Value::Strs(vec!["root", "root", "root"])),
            (1040, Value::Strs(vec!["root", "root", "root"])),
            (1028, Value::I32s(vec![10, 20, 30])),
            (1036, Value::Strs(vec!["", "", ""])),
            (1037, Value::I32s(vec![0, 0, 1])),
        ]
    }

    fn deb_pkg() -> Vec<u8> {
        testpkg::deb(
            &[
                ("control", CONTROL),
                ("md5sums", MD5SUMS),
                ("postinst", b"#!/bin/sh\nset -e\necho hi\n"),
                ("prerm", b"#!/bin/sh\nexit 0\n"),
                ("triggers", b"interest-noawait /usr/share/x\n"),
            ],
            &items(),
            Codec::Gzip,
            Codec::Gzip,
        )
    }

    fn arch_pkg() -> Vec<u8> {
        testpkg::arch(PKGINFO, Some(INSTALL), Some(MTREE), &items())
    }

    fn rpm_pkg() -> Vec<u8> {
        testpkg::rpm(&rpm_tags(), true)
    }

    fn timed<T>(f: impl FnOnce() -> T) -> T {
        let start = Instant::now();
        let r = f();
        assert!(start.elapsed() < BOUND, "took {:?}", start.elapsed());
        r
    }

    /// Reads and renders whatever the head gives.
    fn head_and_render(format: Format, data: &[u8], cut: bool) -> Option<Package> {
        let pkg = read_head(format, data, cut).ok()?;
        let _ = render(&pkg, Duration::from_secs(2), 1 << 20, 80);
        Some(pkg)
    }

    fn tail_and_render(format: Format, bytes: &[u8]) {
        let dir = crate::testing::tempdir();
        let mut f = tempfile::NamedTempFile::new_in(dir.path()).unwrap();
        f.write_all(bytes).unwrap();
        f.flush().unwrap();
        let stop = AtomicBool::new(false);
        let tail = read_tail(f.path(), format, Duration::from_secs(5), &stop);
        if let Ok(mut pkg) = read_head(format, bytes, true) {
            apply_tail(&mut pkg, tail);
            let _ = render(&pkg, Duration::from_secs(2), 1 << 20, 80);
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]

        #[test]
        fn any_bytes_after_a_deb_magic(rest in vec(any::<u8>(), 0..4096), cut in any::<bool>()) {
            let mut data = b"!<arch>\n".to_vec();
            data.extend_from_slice(&rest);
            timed(|| { head_and_render(Format::Deb, &data, cut); });
            // The same bytes behind a believable first member.
            let mut data = deb_pkg()[..68].to_vec();
            data.extend_from_slice(&rest);
            timed(|| { head_and_render(Format::Deb, &data, cut); });
        }

        #[test]
        fn any_bytes_after_an_rpm_lead(rest in vec(any::<u8>(), 0..4096), cut in any::<bool>()) {
            let mut data = vec![0xed, 0xab, 0xee, 0xdb, 3, 0, 0, 0, 0, 1];
            data.extend_from_slice(&[0; 86]);
            data.extend_from_slice(&rest);
            timed(|| { head_and_render(Format::Rpm, &data, cut); });
            // The same bytes as a header section behind a real lead.
            let mut data = rpm_pkg()[..96].to_vec();
            data.extend_from_slice(&[0x8e, 0xad, 0xe8, 0x01, 0, 0, 0, 0]);
            data.extend_from_slice(&rest);
            timed(|| { head_and_render(Format::Rpm, &data, cut); });
        }

        #[test]
        fn any_bytes_in_mtree_and_pkginfo(
            mtree in vec(any::<u8>(), 0..2048),
            pkginfo in vec(any::<u8>(), 0..2048),
            cut in any::<bool>(),
        ) {
            let info = String::from_utf8_lossy(&pkginfo).into_owned();
            let data = testpkg::arch_raw(&info, Some(INSTALL), Some(&mtree), &items());
            timed(|| { head_and_render(Format::Arch, &data, cut); });
            // A good .PKGINFO with the hostile .MTREE, and the reverse.
            let data = testpkg::arch_raw(PKGINFO, None, Some(&mtree), &items());
            timed(|| { head_and_render(Format::Arch, &data, cut); });
            let data = testpkg::arch_raw(&info, None, Some(MTREE.as_bytes()), &items());
            timed(|| { head_and_render(Format::Arch, &data, cut); });
        }

        #[test]
        fn any_text_in_a_deb_control_part(
            control in vec(any::<u8>(), 0..2048),
            script in vec(any::<u8>(), 0..1024),
            md5 in vec(any::<u8>(), 0..1024),
        ) {
            let data = testpkg::deb(
                &[("control", &control), ("postinst", &script), ("md5sums", &md5)],
                &items(),
                Codec::None,
                Codec::None,
            );
            timed(|| { head_and_render(Format::Deb, &data, false); });
        }

        #[test]
        fn any_cut_of_a_valid_deb_in_a_file(at in 0usize..4000) {
            let d = deb_pkg();
            let cut = at % (d.len() + 1);
            timed(|| tail_and_render(Format::Deb, &d[..cut]));
        }

        #[test]
        fn any_cut_of_a_valid_arch_in_a_file(at in 0usize..8000) {
            let d = arch_pkg();
            let cut = at % (d.len() + 1);
            timed(|| tail_and_render(Format::Arch, &d[..cut]));
        }

        #[test]
        fn any_changed_bytes_of_a_valid_package(
            which in 0usize..3,
            changes in vec((any::<usize>(), any::<u8>()), 1..16),
        ) {
            let (format, mut d) = match which {
                0 => (Format::Deb, deb_pkg()),
                1 => (Format::Rpm, rpm_pkg()),
                _ => (Format::Arch, arch_pkg()),
            };
            for (at, b) in changes {
                let n = d.len();
                d[at % n] = b;
            }
            timed(|| {
                head_and_render(format, &d, false);
                let _ = scan_bytes(&d, 1 << 20, Duration::from_secs(2), &AtomicBool::new(false));
            });
        }

        #[test]
        fn scan_bytes_on_any_bytes_never_panics(rest in vec(any::<u8>(), 0..2048), which in 0usize..4) {
            let mut d = match which {
                0 => b"!<arch>\n".to_vec(),
                1 => vec![0xed, 0xab, 0xee, 0xdb],
                2 => vec![0x1f, 0x8b, 8, 0],
                _ => Vec::new(),
            };
            d.extend_from_slice(&rest);
            timed(|| { let _ = scan_bytes(&d, 1 << 20, Duration::from_secs(2), &AtomicBool::new(false)); });
        }
    }

    #[test]
    fn any_cut_of_a_valid_package() {
        for (format, d) in [
            (Format::Deb, deb_pkg()),
            (Format::Rpm, rpm_pkg()),
            (Format::Arch, arch_pkg()),
        ] {
            // The whole package reads without a cut note.
            assert!(read_head(format, &d, false).is_ok());
            // Every cut point, each under the bound on its own: a cut that
            // hangs the reader fails here, while the sum of thousands of cuts
            // of a millisecond each (the Arch package is several KiB) is free
            // to stretch when the whole suite loads the machine.
            for cut in 0..=d.len() {
                timed(|| head_and_render(format, &d[..cut], true));
            }
        }
    }

    #[test]
    fn a_valid_package_is_read_as_what_it_is() {
        for (format, d) in [
            (Format::Deb, deb_pkg()),
            (Format::Rpm, rpm_pkg()),
            (Format::Arch, arch_pkg()),
        ] {
            assert_eq!(detect(&d), Some(format));
            let p = head_and_render(format, &d, false).unwrap();
            assert!(!p.summary.is_empty());
            assert!(!p.files.is_empty() || format == Format::Deb);
        }
    }

    /// A gzip stream that inflates to `n` zero bytes, written by hand with the
    /// fixed Huffman code (one literal, then matches of 258 bytes at distance
    /// 1): encoding a GiB with a real encoder takes half a minute in a debug
    /// build. The trailer is not valid; a reader that stops early never
    /// reaches it.
    fn gzip_of_zeros(n: usize) -> Vec<u8> {
        struct Bits {
            out: Vec<u8>,
            acc: u32,
            used: u32,
        }
        impl Bits {
            /// `count` bits of `value`, most significant first (a Huffman code).
            fn code(&mut self, value: u32, count: u32) {
                for i in (0..count).rev() {
                    self.acc |= ((value >> i) & 1) << self.used;
                    self.used += 1;
                    if self.used == 8 {
                        self.out.push(self.acc as u8);
                        self.acc = 0;
                        self.used = 0;
                    }
                }
            }
        }
        let mut b = Bits {
            out: vec![0x1f, 0x8b, 8, 0, 0, 0, 0, 0, 0, 0xff],
            acc: 0,
            used: 0,
        };
        // Final block, fixed codes (BTYPE 01, least significant bit first).
        b.acc = 0b011;
        b.used = 3;
        b.code(0x30, 8); // literal 0
        for _ in 0..(n - 1) / 258 {
            b.code(0b1100_0101, 8); // length 258
            b.code(0, 5); // distance 1
        }
        b.code(0, 7); // end of block
        while b.used != 0 {
            b.code(0, 1);
        }
        b.out.extend_from_slice(&[0; 8]);
        b.out
    }

    #[test]
    fn the_hand_made_gzip_of_zeros_inflates_to_zeros() {
        use std::io::Read;
        let z = gzip_of_zeros(1 << 20);
        let mut out = vec![1u8; 1 << 19];
        flate2::read::GzDecoder::new(&z[..])
            .read_exact(&mut out)
            .unwrap();
        assert!(out.iter().all(|&c| c == 0));
    }

    #[test]
    fn a_gzip_bomb_in_control_stops_at_the_cap() {
        let bomb = gzip_of_zeros(1 << 30);
        let mut d = b"!<arch>\n".to_vec();
        testpkg::member(&mut d, "debian-binary", b"2.0\n");
        testpkg::member(&mut d, "control.tar.gz", &bomb);
        let p = timed(|| read_head(Format::Deb, &d, false)).unwrap();
        assert!(
            p.reading.iter().any(|l| l == deb::HEADER_CUT),
            "{:?}",
            p.reading
        );
        // And the Scan's bounded read of the same file.
        timed(|| {
            let _ = scan_bytes(&d, 1 << 30, Duration::from_secs(2), &AtomicBool::new(false));
        });
    }

    #[test]
    fn an_xz_with_a_huge_dictionary_is_refused() {
        // A block header that declares a 4 GiB dictionary.
        let xz = crate::decompress::test_util::xz_header_with_dict_props(40);
        let mut d = b"!<arch>\n".to_vec();
        testpkg::member(&mut d, "debian-binary", b"2.0\n");
        testpkg::member(&mut d, "control.tar.xz", &xz);
        let e = timed(|| read_head(Format::Deb, &d, false)).unwrap_err();
        assert!(e.contains(&memory_note(VIEW_DICT)), "{e}");
    }
}
