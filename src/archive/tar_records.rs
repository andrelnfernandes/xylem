//! Reading a TAR record by record, as bytes: what Add copies from an
//! archive that already exists into the new one, without extracting it.
//!
//! A record is everything that makes one entry: the GNU long name and long
//! link records (`L`, `K`), the PAX record of the entry (`x`), the header,
//! the GNU sparse extension blocks, and the data. A PAX global record (`g`)
//! is a record on its own, with no name.
//!
//! The archive is hostile: every header's checksum is checked, the records
//! that are read into memory (long names, PAX) have a ceiling, and so do the
//! sparse extension blocks and the records before a header. The crate's raw
//! mode is not used: it takes the sparse extension blocks of a GNU sparse
//! file for data, and ignores the size given by a PAX record (the size of a
//! file over 8 GiB), so it stops on legitimate archives.

use std::io::{self, Read, Write};

pub const BLOCK: usize = 512;

/// The largest long name, long link or PAX record read into memory.
const MAX_META: u64 = 1024 * 1024;
/// The most records (`L`, `K`, `x`) before one header.
const MAX_METAS: usize = 16;
/// The most GNU sparse extension blocks of one entry (21 parts each).
const MAX_SPARSE_BLOCKS: usize = 4096;

/// One record, read up to its data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Head {
    /// The entry's name, as the `tar` crate gives it (PAX `path`, else the
    /// GNU long name, else the header's prefix and name). Empty for a PAX
    /// global record.
    pub name: Vec<u8>,
    /// The header's type flag (`b'0'` file, `b'1'` hard link, `b'2'`
    /// symbolic link, `b'g'` global record...).
    pub flag: u8,
    /// The link's target (PAX `linkpath`, else the GNU long link, else the
    /// header's).
    pub link: Vec<u8>,
    /// Bytes of data after the header (without the padding).
    pub size: u64,
    /// The bytes before the data: the records before the header, the header
    /// and its sparse extension blocks.
    pub bytes: Vec<u8>,
}

impl Head {
    /// A regular file (type `0`, `\0` or the old `7`).
    pub fn is_file(&self) -> bool {
        matches!(self.flag, b'0' | 0 | b'7')
    }
}

/// Reads the records of a TAR one by one. After [`next`](Self::next), the
/// data must be taken with [`copy_data`](Self::copy_data) or
/// [`skip_data`](Self::skip_data) before the next record.
pub struct Records<R> {
    input: R,
    /// Data of the last record not yet taken, with its padding.
    left: u64,
    done: bool,
}

fn bad(why: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why.into())
}

impl<R: Read> Records<R> {
    pub fn new(input: R) -> Self {
        Records {
            input,
            left: 0,
            done: false,
        }
    }

    /// One block, or `None` at the end of the input before it begins.
    fn block(&mut self) -> io::Result<Option<[u8; BLOCK]>> {
        let mut block = [0; BLOCK];
        let mut got = 0;
        while got < BLOCK {
            match self.input.read(&mut block[got..]) {
                Ok(0) => break,
                Ok(n) => got += n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        match got {
            0 => Ok(None),
            BLOCK => Ok(Some(block)),
            _ => Err(bad("the archive ends in the middle of a block")),
        }
    }

    fn need_block(&mut self) -> io::Result<[u8; BLOCK]> {
        self.block()?
            .ok_or_else(|| bad("the archive ends in the middle of an entry"))
    }

    /// The next record, or `None` at the end: a zeroed block, or the end of
    /// the input, as `tar` accepts.
    pub fn next(&mut self) -> io::Result<Option<Head>> {
        if self.left > 0 {
            self.skip_data()?;
        }
        if self.done {
            return Ok(None);
        }
        let mut bytes = Vec::new();
        let (mut long_name, mut long_link) = (None, None);
        let (mut pax_path, mut pax_link, mut pax_size) = (None, None, None);
        let mut metas = 0;
        loop {
            let Some(block) = self.block()? else {
                if bytes.is_empty() {
                    self.done = true;
                    return Ok(None);
                }
                return Err(bad("the archive ends after a record with no entry"));
            };
            if block.iter().all(|&b| b == 0) {
                if bytes.is_empty() {
                    self.done = true;
                    return Ok(None);
                }
                return Err(bad("the archive ends after a record with no entry"));
            }
            check_sum(&block)?;
            let flag = block[156];
            let size = header_size(&block)?;
            bytes.extend_from_slice(&block);
            match flag {
                b'L' | b'K' | b'x' => {
                    metas += 1;
                    if metas > MAX_METAS {
                        return Err(bad("too many records before an entry"));
                    }
                    let data = self.meta(size, &mut bytes)?;
                    match flag {
                        b'L' => long_name = Some(until_nul(&data).to_vec()),
                        b'K' => long_link = Some(until_nul(&data).to_vec()),
                        _ => {
                            for (key, value) in pax_records(&data)? {
                                match key {
                                    b"path" => pax_path = Some(value.to_vec()),
                                    b"linkpath" => pax_link = Some(value.to_vec()),
                                    b"size" => pax_size = Some(pax_number(value)?),
                                    _ => {}
                                }
                            }
                        }
                    }
                }
                b'g' => {
                    if metas > 0 {
                        return Err(bad("a global record inside an entry"));
                    }
                    // Its data is copied like any entry's.
                    self.left = round_up(size)?;
                    return Ok(Some(Head {
                        name: Vec::new(),
                        flag,
                        link: Vec::new(),
                        size,
                        bytes,
                    }));
                }
                _ => {
                    if flag == b'S' && block[482] != 0 {
                        let mut extended = true;
                        let mut count = 0;
                        while extended {
                            count += 1;
                            if count > MAX_SPARSE_BLOCKS {
                                return Err(bad("too many sparse blocks in an entry"));
                            }
                            let ext = self.need_block()?;
                            extended = ext[504] != 0;
                            bytes.extend_from_slice(&ext);
                        }
                    }
                    let size = pax_size.unwrap_or(size);
                    let name = pax_path
                        .or(long_name)
                        .unwrap_or_else(|| header_name(&block));
                    let link = pax_link
                        .or(long_link)
                        .unwrap_or_else(|| until_nul(&block[157..257]).to_vec());
                    self.left = round_up(size)?;
                    return Ok(Some(Head {
                        name,
                        flag,
                        link,
                        size,
                        bytes,
                    }));
                }
            }
        }
    }

    /// Reads the data of a long name or PAX record, with its padding, into
    /// `bytes`, and returns the data.
    fn meta(&mut self, size: u64, bytes: &mut Vec<u8>) -> io::Result<Vec<u8>> {
        if size > MAX_META {
            return Err(bad("a name or PAX record over 1 MiB"));
        }
        let padded = round_up(size)? as usize;
        let start = bytes.len();
        bytes.resize(start + padded, 0);
        self.input
            .read_exact(&mut bytes[start..])
            .map_err(|_| bad("the archive ends in the middle of an entry"))?;
        Ok(bytes[start..start + size as usize].to_vec())
    }

    /// Writes the data of the last record, with its padding, to `out`, and
    /// feeds it to `seen` (the padding too).
    pub fn copy_data(
        &mut self,
        out: &mut dyn Write,
        seen: &mut dyn FnMut(&[u8]),
    ) -> io::Result<()> {
        while !self.copy_some(out, seen, u64::MAX)? {}
        Ok(())
    }

    /// As [`copy_data`](Self::copy_data), but stops after about `most`
    /// bytes: true once all the data is copied.
    pub fn copy_some(
        &mut self,
        out: &mut dyn Write,
        seen: &mut dyn FnMut(&[u8]),
        most: u64,
    ) -> io::Result<bool> {
        let mut buf = vec![0; 64 * 1024];
        let mut copied = 0u64;
        while self.left > 0 {
            if copied >= most {
                return Ok(false);
            }
            let want = buf
                .len()
                .min(usize::try_from(self.left).unwrap_or(usize::MAX));
            let n = self.input.read(&mut buf[..want])?;
            if n == 0 {
                return Err(bad("the archive ends in the middle of an entry"));
            }
            out.write_all(&buf[..n])?;
            seen(&buf[..n]);
            self.left -= n as u64;
            copied += n as u64;
        }
        Ok(true)
    }

    /// Passes over the data of the last record.
    pub fn skip_data(&mut self) -> io::Result<()> {
        self.copy_data(&mut io::sink(), &mut |_| {})
    }
}

fn round_up(size: u64) -> io::Result<u64> {
    size.checked_next_multiple_of(BLOCK as u64)
        .ok_or_else(|| bad("an entry with an impossible size"))
}

/// The header's checksum must be the sum of its bytes, with the checksum
/// field as spaces: unsigned, as POSIX says, or signed, as some old tars
/// wrote it.
fn check_sum(block: &[u8; BLOCK]) -> io::Result<()> {
    let stored = octal(&block[148..156]).ok_or_else(|| bad("a header with no checksum"))?;
    let (mut unsigned, mut signed) = (0u64, 0i64);
    for (i, &b) in block.iter().enumerate() {
        let b = if (148..156).contains(&i) { b' ' } else { b };
        unsigned += u64::from(b);
        signed += i64::from(b as i8);
    }
    if stored == unsigned || i64::try_from(stored).is_ok_and(|s| s == signed) {
        Ok(())
    } else {
        Err(bad("a header with a wrong checksum"))
    }
}

/// An octal field: digits, with spaces or NULs around them.
fn octal(field: &[u8]) -> Option<u64> {
    let field = until_nul(field);
    let digits = field.trim_ascii();
    if digits.is_empty() {
        return Some(0);
    }
    let mut n: u64 = 0;
    for &d in digits {
        if !(b'0'..=b'7').contains(&d) {
            return None;
        }
        n = n.checked_mul(8)?.checked_add(u64::from(d - b'0'))?;
    }
    Some(n)
}

/// The size field: octal, or base 256 (GNU) when its first bit is set.
fn header_size(block: &[u8; BLOCK]) -> io::Result<u64> {
    let field = &block[124..136];
    if field[0] & 0x80 != 0 {
        if field[0] & 0x40 != 0 {
            return Err(bad("an entry with a negative size"));
        }
        let mut n: u64 = u64::from(field[0] & 0x3f);
        for &b in &field[1..] {
            n = n
                .checked_mul(256)
                .and_then(|n| n.checked_add(u64::from(b)))
                .ok_or_else(|| bad("an entry with an impossible size"))?;
        }
        return Ok(n);
    }
    octal(field).ok_or_else(|| bad("a header whose size is not a number"))
}

/// The name of a header: with the prefix of a POSIX (ustar) header. A GNU
/// header keeps other fields there.
fn header_name(block: &[u8; BLOCK]) -> Vec<u8> {
    let name = until_nul(&block[..100]);
    let prefix = until_nul(&block[345..500]);
    if &block[257..263] == b"ustar\0" && !prefix.is_empty() {
        [prefix, b"/", name].concat()
    } else {
        name.to_vec()
    }
}

fn until_nul(field: &[u8]) -> &[u8] {
    field.split(|&b| b == 0).next().unwrap_or_default()
}

/// The `key=value` pairs of a PAX record: `LEN key=value\n`, where LEN
/// counts the whole line.
fn pax_records(data: &[u8]) -> io::Result<Vec<(&[u8], &[u8])>> {
    let mut out = Vec::new();
    let mut rest = data;
    while !rest.is_empty() {
        if rest.iter().all(|&b| b == 0) {
            break;
        }
        let space = rest
            .iter()
            .position(|&b| b == b' ')
            .ok_or_else(|| bad("a PAX record with no length"))?;
        let len = std::str::from_utf8(&rest[..space])
            .ok()
            .and_then(|s| s.parse::<usize>().ok())
            .filter(|&len| len > space + 1 && len <= rest.len())
            .ok_or_else(|| bad("a PAX record with a wrong length"))?;
        let line = &rest[space + 1..len];
        let line = line
            .strip_suffix(b"\n")
            .ok_or_else(|| bad("a PAX record with no end of line"))?;
        let eq = line
            .iter()
            .position(|&b| b == b'=')
            .ok_or_else(|| bad("a PAX record with no ="))?;
        out.push((&line[..eq], &line[eq + 1..]));
        rest = &rest[len..];
    }
    Ok(out)
}

fn pax_number(value: &[u8]) -> io::Result<u64> {
    std::str::from_utf8(value)
        .ok()
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| bad("a PAX size that is not a number"))
}

/// Fuzzing: reads every record of `data`, copying it, and the copy must
/// read back as the same records.
#[cfg(any(fuzzing, test))]
pub fn fuzz(data: &[u8]) {
    let mut copy = Vec::new();
    let mut heads = Vec::new();
    let mut records = Records::new(data);
    loop {
        match records.next() {
            Ok(Some(head)) => {
                copy.extend_from_slice(&head.bytes);
                if records.copy_data(&mut copy, &mut |_| {}).is_err() {
                    return;
                }
                heads.push(head);
            }
            Ok(None) => break,
            Err(_) => return,
        }
    }
    let mut again = Records::new(copy.as_slice());
    for head in heads {
        let read = again
            .next()
            .expect("the copy reads")
            .expect("as many records");
        assert_eq!(read, head, "the copy reads as the same record");
    }
    assert!(again.next().expect("the copy reads").is_none());
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Copies every record of `tar` and returns the copy, ended with two
    /// zeroed blocks, and the records.
    fn copy_all(tar: &[u8]) -> io::Result<(Vec<u8>, Vec<Head>)> {
        let mut copy = Vec::new();
        let mut heads = Vec::new();
        let mut records = Records::new(tar);
        while let Some(head) = records.next()? {
            copy.extend_from_slice(&head.bytes);
            records.copy_data(&mut copy, &mut |_| {})?;
            heads.push(head);
        }
        copy.extend_from_slice(&[0; 2 * BLOCK]);
        Ok((copy, heads))
    }

    fn header(name: &str, flag: u8, size: u64) -> [u8; BLOCK] {
        let mut h = tar::Header::new_gnu();
        h.set_path(name).unwrap();
        h.set_size(size);
        h.set_entry_type(tar::EntryType::new(flag));
        h.set_mode(0o644);
        h.set_cksum();
        *h.as_bytes()
    }

    fn data(bytes: &[u8]) -> Vec<u8> {
        let mut out = bytes.to_vec();
        out.resize(bytes.len().div_ceil(BLOCK) * BLOCK, 0);
        out
    }

    #[test]
    fn copies_gnu_and_pax_archives_byte_for_byte() {
        for gnu in [true, false] {
            let mut b = tar::Builder::new(Vec::new());
            let long = format!("{}/file.txt", "d".repeat(150));
            for (name, body) in [("a.txt", &b"alpha"[..]), (long.as_str(), b"long")] {
                let mut h = if gnu {
                    tar::Header::new_gnu()
                } else {
                    tar::Header::new_ustar()
                };
                h.set_size(body.len() as u64);
                h.set_mode(0o644);
                if gnu {
                    b.append_data(&mut h, name, body).unwrap();
                } else {
                    let pax = [("path", name.as_bytes())];
                    b.append_pax_extensions(pax).unwrap();
                    h.set_path("short").unwrap();
                    h.set_cksum();
                    b.append(&h, body).unwrap();
                }
            }
            let mut h = tar::Header::new_gnu();
            h.set_entry_type(tar::EntryType::Symlink);
            h.set_size(0);
            b.append_link(&mut h, "link", "a.txt").unwrap();
            let tar = b.into_inner().unwrap();
            let (copy, heads) = copy_all(&tar).unwrap();
            assert_eq!(copy, tar, "gnu {gnu}");
            let names: Vec<_> = heads.iter().map(|h| h.name.clone()).collect();
            assert_eq!(
                names,
                [b"a.txt".to_vec(), long.into_bytes(), b"link".to_vec()]
            );
            assert_eq!(heads[2].flag, b'2');
            assert_eq!(heads[2].link, b"a.txt");
        }
    }

    /// The two cases where the crate's raw mode stops.
    #[test]
    fn copies_a_sparse_file_of_many_parts_and_a_size_given_by_pax() {
        // GNU sparse with an extension block: 4 parts in the header, more
        // after it.
        let mut h = header("sparse", b'S', 1024);
        h[482] = 1;
        // The checksum again, after the change.
        let mut t = tar::Header::new_old();
        t.as_mut_bytes().copy_from_slice(&h);
        t.set_cksum();
        let h = *t.as_bytes();
        let mut ext = [0u8; BLOCK];
        ext[0..12].copy_from_slice(b"00000001000\0");
        ext[504] = 0;
        let body = vec![7u8; 1024];
        let pax_body = b"13 size=1000\n";
        let pax = header("PaxHeaders/big", b'x', pax_body.len() as u64);
        let big = header("big", b'0', 0);
        let tar = [
            &h[..],
            &ext,
            &body,
            &pax,
            &data(pax_body),
            &big,
            &data(&[9; 1000]),
            &[0; 2 * BLOCK],
        ]
        .concat();
        let (copy, heads) = copy_all(&tar).unwrap();
        assert_eq!(copy, tar);
        assert_eq!(heads[0].name, b"sparse");
        assert_eq!(heads[0].bytes.len(), 2 * BLOCK);
        assert_eq!(heads[1].name, b"big");
        assert_eq!(heads[1].size, 1000);
    }

    /// Archives made by GNU tar (`fuzz/seeds/tar_records`): GNU with a
    /// sparse file of 7 parts (an extension block), a long name, a link and
    /// a hard link; PAX with a long name; PAX sparse.
    #[test]
    fn copies_archives_made_by_gnu_tar_byte_for_byte() {
        let seeds = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("fuzz/seeds/tar_records");
        let Ok(dir) = std::fs::read_dir(&seeds) else {
            return;
        };
        let mut sparse = false;
        for entry in dir {
            let tar = std::fs::read(entry.unwrap().path()).unwrap();
            let (copy, heads) = copy_all(&tar).unwrap();
            // The rest of the original is zeros, to its last block.
            assert_eq!(copy, tar[..copy.len()]);
            assert!(tar[copy.len()..].iter().all(|&b| b == 0));
            sparse |= heads
                .iter()
                .any(|h| h.flag == b'S' && h.bytes.len() > BLOCK);
        }
        assert!(sparse, "a sparse file with an extension block");
    }

    #[test]
    fn refuses_a_wrong_checksum_an_oversized_record_and_a_cut_archive() {
        let mut h = header("a", b'0', 5);
        h[0] = b'b';
        let tar = [&h[..], &data(b"hello")].concat();
        let e = copy_all(&tar).unwrap_err();
        assert!(e.to_string().contains("checksum"), "{e}");

        let big = header("PaxHeaders/a", b'x', MAX_META + 1);
        let e = copy_all(&big).unwrap_err();
        assert!(e.to_string().contains("over 1 MiB"), "{e}");

        let h = header("a", b'0', 5000);
        let tar = [&h[..], &[1; BLOCK]].concat();
        let e = copy_all(&tar).unwrap_err();
        assert!(e.to_string().contains("ends in the middle"), "{e}");

        // Ends without the zeroed blocks: accepted, as `tar` does.
        let h = header("a", b'0', 5);
        let tar = [&h[..], &data(b"hello")].concat();
        assert_eq!(copy_all(&tar).unwrap().1.len(), 1);
    }

    #[test]
    fn the_fuzz_target_takes_what_it_is_given() {
        let mut b = tar::Builder::new(Vec::new());
        let mut h = tar::Header::new_gnu();
        h.set_size(3);
        b.append_data(&mut h, "x", &b"abc"[..]).unwrap();
        let tar = b.into_inner().unwrap();
        fuzz(&tar);
        for cut in 0..tar.len() {
            fuzz(&tar[..cut]);
        }
        fuzz(&[0xff; 2048]);
    }
}
