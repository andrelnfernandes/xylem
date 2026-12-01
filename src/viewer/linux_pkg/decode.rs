//! The compression of a package member, chosen by the suffix of its name.

use std::io::{self, Read};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Codec {
    None,
    Gzip,
    Xz,
    Zstd,
    Bzip2,
    Lzma,
}

/// "data.tar.xz" -> Xz; "control.tar" -> None; anything else is not a tar.
pub fn codec_of(name: &[u8]) -> Option<Codec> {
    let stem_is_tar = |n: &[u8]| n.ends_with(b".tar");
    if stem_is_tar(name) {
        return Some(Codec::None);
    }
    let (stem, codec) = if let Some(s) = name.strip_suffix(b".gz") {
        (s, Codec::Gzip)
    } else if let Some(s) = name.strip_suffix(b".xz") {
        (s, Codec::Xz)
    } else if let Some(s) = name.strip_suffix(b".zst") {
        (s, Codec::Zstd)
    } else if let Some(s) = name.strip_suffix(b".bz2") {
        (s, Codec::Bzip2)
    } else {
        (name.strip_suffix(b".lzma")?, Codec::Lzma)
    };
    stem_is_tar(stem).then_some(codec)
}

pub fn reader<'r, R: Read + 'r>(r: R, codec: Codec, dict: u32) -> io::Result<Box<dyn Read + 'r>> {
    Ok(match codec {
        Codec::None => Box::new(r),
        Codec::Gzip => Box::new(flate2::read::GzDecoder::new(r)),
        Codec::Xz => Box::new(crate::decompress::xz_reader(r, dict)),
        Codec::Zstd => Box::new(crate::decompress::zstd_reader(r, dict)?),
        Codec::Bzip2 => Box::new(bzip2::read::MultiBzDecoder::new(r)),
        Codec::Lzma => Box::new(lzma_rust2::LzmaReader::new_mem_limit(
            r,
            lzma_rust2::lzma2_get_memory_usage(dict),
            None,
        )?),
    })
}

/// Reads at most `cap` bytes; the flag tells that there was more.
#[allow(dead_code)] // The Scan reads a package in memory with it (a later task).
pub fn read_capped(r: &mut dyn Read, cap: usize) -> io::Result<(Vec<u8>, bool)> {
    let (out, cut, err) = read_partial(r, cap);
    match err {
        Some(e) => Err(e),
        None => Ok((out, cut)),
    }
}

/// Like `read_capped`, but keeps what was read before an error and returns the
/// error beside it (a cut or corrupt stream still gives its beginning).
pub fn read_partial(r: &mut dyn Read, cap: usize) -> (Vec<u8>, bool, Option<io::Error>) {
    let mut out = Vec::new();
    let err = r.take(cap as u64 + 1).read_to_end(&mut out).err();
    let cut = out.len() > cap;
    out.truncate(cap);
    (out, cut, err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codecs_follow_the_suffix() {
        assert_eq!(codec_of(b"data.tar.xz"), Some(Codec::Xz));
        assert_eq!(codec_of(b"control.tar"), Some(Codec::None));
        assert_eq!(codec_of(b"control.tar.zst"), Some(Codec::Zstd));
        assert_eq!(codec_of(b"debian-binary"), None);
        assert_eq!(codec_of(b"foo.xz"), None);
    }

    #[test]
    fn read_partial_keeps_what_came_before_the_error() {
        struct Bad(bool);
        impl Read for Bad {
            fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
                if self.0 {
                    return Err(io::Error::other("boom"));
                }
                self.0 = true;
                b[..3].copy_from_slice(b"abc");
                Ok(3)
            }
        }
        let (v, cut, e) = read_partial(&mut Bad(false), 10);
        assert_eq!((v.as_slice(), cut, e.is_some()), (&b"abc"[..], false, true));
    }

    #[test]
    fn read_capped_says_when_it_cut() {
        let (v, cut) = read_capped(&mut &b"abcdef"[..], 4).unwrap();
        assert_eq!((v.as_slice(), cut), (&b"abcd"[..], true));
        let (v, cut) = read_capped(&mut &b"abcd"[..], 4).unwrap();
        assert_eq!((v.as_slice(), cut), (&b"abcd"[..], false));
    }
}
