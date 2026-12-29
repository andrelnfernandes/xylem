//! The camera and the date a photo carries in its EXIF block, read from the
//! first bytes of a JPEG, TIFF (and the raw formats built on TIFF), PNG or
//! WebP file.
//!
//! The file is from outside and may be built to break the reader. Every
//! offset and count is checked against the buffer before use, every loop
//! has a fixed bound, nothing recurses, and the only allocations are the two
//! strings returned, each capped at `MAX_STR` bytes. Only IFD0 and the Exif
//! IFD it points to are read, and no chain of IFDs is followed, so an IFD
//! that points to itself cannot make a loop.

/// What a photo says of itself.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Exif {
    /// Make and model, as `Canon EOS 80D` (the make left out when the model already starts with it), trimmed, NULs removed.
    pub camera: Option<String>,
    /// DateTimeOriginal (else DateTimeDigitized, else DateTime), written `YYYY-MM-DD HH:MM:SS`; None when absent or not a valid date (e.g. `0000:00:00 00:00:00`).
    pub taken: Option<String>,
}

/// How many bytes from the start of a file `read` wants.
pub const HEAD: usize = 256 * 1024;

/// The most JPEG segments, PNG chunks or RIFF chunks walked before giving up.
const MAX_BLOCKS: usize = 64;
/// The most entries read from one IFD.
const MAX_ENTRIES: usize = 1000;
/// The most bytes taken from one string.
const MAX_STR: usize = 256;

const TAG_MAKE: u16 = 0x010F;
const TAG_MODEL: u16 = 0x0110;
const TAG_DATE_TIME: u16 = 0x0132;
const TAG_EXIF_IFD: u16 = 0x8769;
const TAG_DATE_ORIGINAL: u16 = 0x9003;
const TAG_DATE_DIGITIZED: u16 = 0x9004;

const TYPE_ASCII: u16 = 2;
const TYPE_LONG: u16 = 4;
const TYPE_IFD: u16 = 13;

const EXIF_PREFIX: &[u8] = b"Exif\0\0";
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Reads EXIF from the first bytes of a file (the caller passes up to HEAD bytes).
pub fn read(head: &[u8]) -> Exif {
    let head = &head[..head.len().min(HEAD)];
    match tiff_block(head) {
        Some(tiff) => read_tiff(tiff),
        None => Exif::default(),
    }
}

/// The TIFF structure inside the container, found by its first bytes.
fn tiff_block(b: &[u8]) -> Option<&[u8]> {
    if b.starts_with(&[0xFF, 0xD8]) {
        jpeg_exif(b)
    } else if b.starts_with(b"II*\0") || b.starts_with(b"MM\0*") {
        Some(b)
    } else if b.starts_with(PNG_SIGNATURE) {
        png_exif(b)
    } else if b.len() >= 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        webp_exif(b)
    } else {
        None
    }
}

/// The APP1 segment that starts `Exif\0\0`, before the scan data.
fn jpeg_exif(b: &[u8]) -> Option<&[u8]> {
    let mut pos = 2usize;
    for _ in 0..MAX_BLOCKS {
        if *b.get(pos)? != 0xFF {
            return None;
        }
        // Fill bytes: any number of 0xFF before the marker. Each step moves
        // forward, so the loop ends at the end of the buffer.
        while *b.get(pos + 1)? == 0xFF {
            pos += 1;
        }
        let marker = *b.get(pos + 1)?;
        match marker {
            0xD9 | 0xDA => return None,
            0x01 | 0xD0..=0xD7 => {
                pos += 2;
                continue;
            }
            _ => {}
        }
        let len = usize::from(be16(b, pos + 2)?);
        if len < 2 {
            return None;
        }
        let end = pos.checked_add(2)?.checked_add(len)?;
        let seg = b.get(pos + 4..end)?;
        if marker == 0xE1
            && let Some(tiff) = seg.strip_prefix(EXIF_PREFIX)
        {
            return Some(tiff);
        }
        pos = end;
    }
    None
}

/// The `eXIf` chunk, before the image data.
fn png_exif(b: &[u8]) -> Option<&[u8]> {
    let mut pos = PNG_SIGNATURE.len();
    for _ in 0..MAX_BLOCKS {
        let len = usize::try_from(be32(b, pos)?).ok()?;
        let kind = b.get(pos + 4..pos + 8)?;
        if kind == b"IDAT" || kind == b"IEND" {
            return None;
        }
        let start = pos + 8;
        let end = start.checked_add(len)?;
        let data = b.get(start..end)?;
        if kind == b"eXIf" {
            return Some(data);
        }
        // The CRC after the data.
        pos = end.checked_add(4)?;
    }
    None
}

/// The `EXIF` chunk of a RIFF/WEBP file; some writers put `Exif\0\0` first.
fn webp_exif(b: &[u8]) -> Option<&[u8]> {
    let mut pos = 12usize;
    for _ in 0..MAX_BLOCKS {
        let kind = b.get(pos..pos + 4)?;
        let len = usize::try_from(le32(b, pos + 4)?).ok()?;
        let start = pos + 8;
        let end = start.checked_add(len)?;
        let data = b.get(start..end)?;
        if kind == b"EXIF" {
            return Some(data.strip_prefix(EXIF_PREFIX).unwrap_or(data));
        }
        // Chunks are padded to an even length.
        pos = end.checked_add(len & 1)?;
    }
    None
}

/// The camera and the date from a TIFF structure, its offsets counted from
/// its first byte.
fn read_tiff(b: &[u8]) -> Exif {
    let tiff = match b.get(0..2) {
        Some(b"II") => Tiff { b, big: false },
        Some(b"MM") => Tiff { b, big: true },
        _ => return Exif::default(),
    };
    if tiff.u16(2) != Some(42) {
        return Exif::default();
    }
    let Some(ifd0) = tiff.u32(4).and_then(|o| usize::try_from(o).ok()) else {
        return Exif::default();
    };

    let make = tiff.find(ifd0, TAG_MAKE).and_then(|e| tiff.ascii(e));
    let model = tiff.find(ifd0, TAG_MODEL).and_then(|e| tiff.ascii(e));
    let exif_ifd = tiff.find(ifd0, TAG_EXIF_IFD).and_then(|e| tiff.pointer(e));

    let mut taken = None;
    if let Some(sub) = exif_ifd {
        for tag in [TAG_DATE_ORIGINAL, TAG_DATE_DIGITIZED] {
            taken = tiff.find(sub, tag).and_then(|e| tiff.date(e));
            if taken.is_some() {
                break;
            }
        }
    }
    if taken.is_none() {
        taken = tiff.find(ifd0, TAG_DATE_TIME).and_then(|e| tiff.date(e));
    }

    Exif {
        camera: camera(make, model),
        taken,
    }
}

/// One IFD entry: its type, its count, and where its 4-byte value field is.
#[derive(Clone, Copy)]
struct Entry {
    kind: u16,
    count: u32,
    field: usize,
}

/// A TIFF structure and its byte order.
struct Tiff<'a> {
    b: &'a [u8],
    big: bool,
}

impl Tiff<'_> {
    fn u16(&self, pos: usize) -> Option<u16> {
        if self.big {
            be16(self.b, pos)
        } else {
            le16(self.b, pos)
        }
    }

    fn u32(&self, pos: usize) -> Option<u32> {
        if self.big {
            be32(self.b, pos)
        } else {
            le32(self.b, pos)
        }
    }

    /// The entry with this tag in the IFD at `ifd`, reading at most
    /// `MAX_ENTRIES` entries and none past the buffer.
    fn find(&self, ifd: usize, tag: u16) -> Option<Entry> {
        let n = usize::from(self.u16(ifd)?).min(MAX_ENTRIES);
        let first = ifd.checked_add(2)?;
        for i in 0..n {
            let at = first.checked_add(i * 12)?;
            let entry_tag = self.u16(at)?;
            if entry_tag == tag {
                return Some(Entry {
                    kind: self.u16(at + 2)?,
                    count: self.u32(at + 4)?,
                    field: at + 8,
                });
            }
        }
        None
    }

    /// The offset an IFD pointer entry holds.
    fn pointer(&self, e: Entry) -> Option<usize> {
        if (e.kind != TYPE_LONG && e.kind != TYPE_IFD) || e.count == 0 {
            return None;
        }
        usize::try_from(self.u32(e.field)?).ok()
    }

    /// An ASCII value: up to the first NUL, at most `MAX_STR` bytes, control
    /// characters dropped, trimmed; None when nothing is left.
    fn ascii(&self, e: Entry) -> Option<String> {
        if e.kind != TYPE_ASCII || e.count == 0 {
            return None;
        }
        let count = usize::try_from(e.count).ok()?;
        let start = if count <= 4 {
            e.field
        } else {
            usize::try_from(self.u32(e.field)?).ok()?
        };
        let len = count.min(MAX_STR);
        let raw = self.b.get(start..start.checked_add(len)?)?;
        let raw = raw.split(|&c| c == 0).next().unwrap_or(raw);
        let text: String = String::from_utf8_lossy(raw)
            .chars()
            .filter(|c| !c.is_control())
            .collect();
        let text = text.trim();
        (!text.is_empty()).then(|| text.to_string())
    }

    fn date(&self, e: Entry) -> Option<String> {
        self.ascii(e).and_then(|s| date(&s))
    }
}

/// Make and model in one name, the make left out when the model already
/// starts with it or with its first word (`NIKON CORPORATION`, `NIKON D750`).
fn camera(make: Option<String>, model: Option<String>) -> Option<String> {
    match (make, model) {
        (None, None) => None,
        (Some(one), None) | (None, Some(one)) => Some(one),
        (Some(make), Some(model)) => {
            let model_low = model.to_lowercase();
            let make_low = make.to_lowercase();
            let first = make_low.split_whitespace().next().unwrap_or("");
            let model_first = model_low.split_whitespace().next().unwrap_or("");
            if model_low.starts_with(&make_low) || first == model_first {
                Some(model)
            } else {
                Some(format!("{make} {model}"))
            }
        }
    }
}

/// `YYYY:MM:DD HH:MM:SS` (also with `-` between the date fields) written
/// `YYYY-MM-DD HH:MM:SS`, when each field is in range.
fn date(s: &str) -> Option<String> {
    let b = s.as_bytes();
    if b.len() < 19 {
        return None;
    }
    let num = |from: usize, to: usize| -> Option<u32> {
        let digits = b.get(from..to)?;
        if !digits.iter().all(u8::is_ascii_digit) {
            return None;
        }
        Some(
            digits
                .iter()
                .fold(0u32, |n, d| n * 10 + u32::from(d - b'0')),
        )
    };
    let date_sep = |c: u8| c == b':' || c == b'-';
    if !date_sep(b[4]) || !date_sep(b[7]) || b[10] != b' ' || b[13] != b':' || b[16] != b':' {
        return None;
    }
    let (year, month, day) = (num(0, 4)?, num(5, 7)?, num(8, 10)?);
    let (hour, minute, second) = (num(11, 13)?, num(14, 16)?, num(17, 19)?);
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    if year == 0 || day == 0 || day > days || hour > 23 || minute > 59 || second > 60 {
        return None;
    }
    Some(format!(
        "{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02}"
    ))
}

fn get<const N: usize>(b: &[u8], pos: usize) -> Option<[u8; N]> {
    b.get(pos..pos.checked_add(N)?)?.try_into().ok()
}

fn be16(b: &[u8], pos: usize) -> Option<u16> {
    get(b, pos).map(u16::from_be_bytes)
}

fn le16(b: &[u8], pos: usize) -> Option<u16> {
    get(b, pos).map(u16::from_le_bytes)
}

fn be32(b: &[u8], pos: usize) -> Option<u32> {
    get(b, pos).map(u32::from_be_bytes)
}

fn le32(b: &[u8], pos: usize) -> Option<u32> {
    get(b, pos).map(u32::from_le_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A value for the test TIFF builder.
    enum V {
        Ascii(&'static str),
        Long(u32),
        /// Type, count and value field as given, to build broken entries.
        Raw(u16, u32, u32),
    }

    fn put16(out: &mut Vec<u8>, big: bool, v: u16) {
        out.extend_from_slice(&if big {
            v.to_be_bytes()
        } else {
            v.to_le_bytes()
        });
    }

    fn put32(out: &mut Vec<u8>, big: bool, v: u32) {
        out.extend_from_slice(&if big {
            v.to_be_bytes()
        } else {
            v.to_le_bytes()
        });
    }

    /// One IFD placed at `base`, its long strings right after it.
    fn ifd(base: usize, big: bool, entries: &[(u16, V)]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut data = Vec::new();
        let data_at = base + 2 + entries.len() * 12 + 4;
        put16(&mut out, big, entries.len() as u16);
        for (tag, v) in entries {
            put16(&mut out, big, *tag);
            match v {
                V::Ascii(s) => {
                    let mut bytes = s.as_bytes().to_vec();
                    bytes.push(0);
                    put16(&mut out, big, TYPE_ASCII);
                    put32(&mut out, big, bytes.len() as u32);
                    if bytes.len() <= 4 {
                        bytes.resize(4, 0);
                        out.extend_from_slice(&bytes);
                    } else {
                        put32(&mut out, big, (data_at + data.len()) as u32);
                        data.extend_from_slice(&bytes);
                    }
                }
                V::Long(n) => {
                    put16(&mut out, big, TYPE_LONG);
                    put32(&mut out, big, 1);
                    put32(&mut out, big, *n);
                }
                V::Raw(kind, count, field) => {
                    put16(&mut out, big, *kind);
                    put32(&mut out, big, *count);
                    put32(&mut out, big, *field);
                }
            }
        }
        put32(&mut out, big, 0);
        out.extend_from_slice(&data);
        out
    }

    /// A TIFF structure: IFD0 at 8, then the Exif IFD when given.
    fn tiff(big: bool, ifd0: Vec<(u16, V)>, exif: Option<Vec<(u16, V)>>) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(if big { b"MM\0*" } else { b"II*\0" });
        put32(&mut out, big, 8);
        let mut entries = ifd0;
        match exif {
            None => out.extend(ifd(8, big, &entries)),
            Some(sub) => {
                entries.push((TAG_EXIF_IFD, V::Long(0)));
                let len = ifd(8, big, &entries).len();
                entries.pop();
                entries.push((TAG_EXIF_IFD, V::Long((8 + len) as u32)));
                out.extend(ifd(8, big, &entries));
                out.extend(ifd(8 + len, big, &sub));
            }
        }
        out
    }

    fn sample(big: bool) -> Vec<u8> {
        tiff(
            big,
            vec![
                (TAG_MAKE, V::Ascii("Canon")),
                (TAG_MODEL, V::Ascii("Canon EOS 80D")),
                (TAG_DATE_TIME, V::Ascii("2020:01:01 00:00:00")),
            ],
            Some(vec![(TAG_DATE_ORIGINAL, V::Ascii("2019:07:14 18:30:05"))]),
        )
    }

    fn expected() -> Exif {
        Exif {
            camera: Some("Canon EOS 80D".into()),
            taken: Some("2019-07-14 18:30:05".into()),
        }
    }

    fn jpeg(tiff: &[u8]) -> Vec<u8> {
        let mut out = vec![0xFF, 0xD8];
        // An APP0 (JFIF) first, as most files have.
        out.extend_from_slice(&[0xFF, 0xE0, 0, 7, b'J', b'F', b'I', b'F', 0]);
        // An APP1 that is XMP, to be skipped.
        out.extend_from_slice(&[0xFF, 0xE1, 0, 6, b'h', b't', b't', b'p']);
        let len = 2 + EXIF_PREFIX.len() + tiff.len();
        out.extend_from_slice(&[0xFF, 0xE1]);
        out.extend_from_slice(&(len as u16).to_be_bytes());
        out.extend_from_slice(EXIF_PREFIX);
        out.extend_from_slice(tiff);
        out.extend_from_slice(&[0xFF, 0xDA, 0, 2, 1, 2, 3]);
        out
    }

    fn png_chunk(out: &mut Vec<u8>, kind: &[u8], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        out.extend_from_slice(&[0; 4]);
    }

    fn webp(payload: &[u8]) -> Vec<u8> {
        let mut body = b"WEBP".to_vec();
        for (kind, data) in [(&b"VP8X"[..], &[0u8; 9][..]), (b"EXIF", payload)] {
            body.extend_from_slice(kind);
            body.extend_from_slice(&(data.len() as u32).to_le_bytes());
            body.extend_from_slice(data);
            if data.len() % 2 == 1 {
                body.push(0);
            }
        }
        let mut out = b"RIFF".to_vec();
        out.extend_from_slice(&(body.len() as u32).to_le_bytes());
        out.extend(body);
        out
    }

    #[test]
    fn jpeg_both_byte_orders() {
        assert_eq!(read(&jpeg(&sample(false))), expected());
        assert_eq!(read(&jpeg(&sample(true))), expected());
    }

    #[test]
    fn jpeg_stops_at_scan_data() {
        let mut b = vec![0xFF, 0xD8, 0xFF, 0xDA, 0, 2];
        b.extend(jpeg(&sample(false)));
        assert_eq!(read(&b), Exif::default());
    }

    #[test]
    fn jpeg_with_fill_bytes_and_restart_markers() {
        let mut b = vec![0xFF, 0xD8, 0xFF, 0xFF, 0xFF, 0xD0];
        b.extend_from_slice(&jpeg(&sample(true))[2..]);
        assert_eq!(read(&b), expected());
    }

    #[test]
    fn tiff_file() {
        assert_eq!(read(&sample(false)), expected());
        assert_eq!(read(&sample(true)), expected());
    }

    #[test]
    fn png_exif_chunk() {
        let mut b = PNG_SIGNATURE.to_vec();
        png_chunk(&mut b, b"IHDR", &[0; 13]);
        png_chunk(&mut b, b"eXIf", &sample(true));
        png_chunk(&mut b, b"IEND", &[]);
        assert_eq!(read(&b), expected());
    }

    #[test]
    fn png_stops_at_image_data() {
        let mut b = PNG_SIGNATURE.to_vec();
        png_chunk(&mut b, b"IDAT", &[1, 2, 3]);
        png_chunk(&mut b, b"eXIf", &sample(true));
        assert_eq!(read(&b), Exif::default());
    }

    #[test]
    fn webp_exif_with_and_without_prefix() {
        assert_eq!(read(&webp(&sample(false))), expected());
        let mut prefixed = EXIF_PREFIX.to_vec();
        prefixed.extend(sample(false));
        assert_eq!(read(&webp(&prefixed)), expected());
        // An odd length, for the padding byte.
        let mut odd = sample(true);
        odd.push(0);
        assert_eq!(read(&webp(&odd)), expected());
    }

    fn camera_of(make: Option<&'static str>, model: Option<&'static str>) -> Option<String> {
        let mut entries = Vec::new();
        if let Some(m) = make {
            entries.push((TAG_MAKE, V::Ascii(m)));
        }
        if let Some(m) = model {
            entries.push((TAG_MODEL, V::Ascii(m)));
        }
        read(&tiff(false, entries, None)).camera
    }

    #[test]
    fn make_and_model_joined() {
        assert_eq!(
            camera_of(Some("Canon"), Some("Canon EOS 80D")).as_deref(),
            Some("Canon EOS 80D")
        );
        assert_eq!(
            camera_of(Some("FUJIFILM"), Some("X-T3")).as_deref(),
            Some("FUJIFILM X-T3")
        );
        assert_eq!(
            camera_of(Some("NIKON CORPORATION"), Some("NIKON D750")).as_deref(),
            Some("NIKON D750")
        );
        assert_eq!(
            camera_of(Some("Apple"), Some("apple iPhone")).as_deref(),
            Some("apple iPhone")
        );
        assert_eq!(camera_of(Some("  Sony  "), None).as_deref(), Some("Sony"));
        assert_eq!(camera_of(None, Some("DMC-GH4")).as_deref(), Some("DMC-GH4"));
        assert_eq!(camera_of(Some(" "), Some("")), None);
        assert_eq!(camera_of(None, None), None);
    }

    #[test]
    fn strings_cut_at_nul_and_cleaned() {
        let b = tiff(false, vec![(TAG_MAKE, V::Ascii("Ri\x1bco\0h junk"))], None);
        assert_eq!(read(&b).camera.as_deref(), Some("Rico"));
        // Short strings live in the value field itself.
        let b = tiff(true, vec![(TAG_MODEL, V::Ascii("K1"))], None);
        assert_eq!(read(&b).camera.as_deref(), Some("K1"));
    }

    #[test]
    fn date_fallback_order() {
        let both = tiff(
            false,
            vec![(TAG_DATE_TIME, V::Ascii("2001:01:01 01:01:01"))],
            Some(vec![
                (TAG_DATE_DIGITIZED, V::Ascii("2002:02:02 02:02:02")),
                (TAG_DATE_ORIGINAL, V::Ascii("2003:03:03 03:03:03")),
            ]),
        );
        assert_eq!(read(&both).taken.as_deref(), Some("2003-03-03 03:03:03"));
        let digitized = tiff(
            false,
            vec![(TAG_DATE_TIME, V::Ascii("2001:01:01 01:01:01"))],
            Some(vec![(TAG_DATE_DIGITIZED, V::Ascii("2002:02:02 02:02:02"))]),
        );
        assert_eq!(
            read(&digitized).taken.as_deref(),
            Some("2002-02-02 02:02:02")
        );
        let plain = tiff(
            true,
            vec![(TAG_DATE_TIME, V::Ascii("2001:01:01 01:01:01"))],
            None,
        );
        assert_eq!(read(&plain).taken.as_deref(), Some("2001-01-01 01:01:01"));
        // An invalid original gives way to the next one.
        let zero = tiff(
            false,
            vec![(TAG_DATE_TIME, V::Ascii("2001:01:01 01:01:01"))],
            Some(vec![(TAG_DATE_ORIGINAL, V::Ascii("0000:00:00 00:00:00"))]),
        );
        assert_eq!(read(&zero).taken.as_deref(), Some("2001-01-01 01:01:01"));
    }

    #[test]
    fn invalid_dates() {
        for s in [
            "0000:00:00 00:00:00",
            "2019:13:01 00:00:00",
            "2019:02:29 00:00:00",
            "2019:04:31 00:00:00",
            "2019:01:01 24:00:00",
            "2019:01:01 00:60:00",
            "2019/01/01 00:00:00",
            "2019:01:01",
            "    :  :     :  :  ",
            "２019:01:01 00:00:00",
        ] {
            assert_eq!(date(s), None, "{s}");
        }
        assert_eq!(
            date("2020:02:29 23:59:60").as_deref(),
            Some("2020-02-29 23:59:60")
        );
        assert_eq!(
            date("2020-02-29 01:02:03").as_deref(),
            Some("2020-02-29 01:02:03")
        );
        let b = tiff(
            false,
            vec![(TAG_DATE_TIME, V::Ascii("0000:00:00 00:00:00"))],
            None,
        );
        assert_eq!(read(&b).taken, None);
    }

    #[test]
    fn truncated_and_garbage() {
        let full = jpeg(&sample(false));
        for n in 0..full.len() {
            let _ = read(&full[..n]);
        }
        for b in [
            &b""[..],
            b"\xFF",
            b"\xFF\xD8",
            b"\xFF\xD8\xFF",
            b"\xFF\xD8\xFF\xE1\x00",
            b"\xFF\xD8\xFF\xE1\x00\x01",
            b"\xFF\xD8\xFF\xE1\xFF\xFFExif\0\0",
            b"II*\0",
            b"MM\0*\xFF\xFF\xFF\xFF",
            b"II+\0\x08\0\0\0",
            b"RIFF\0\0\0\0WEBP",
            b"RIFF\0\0\0\0WEBPEXIF\xFF\xFF\xFF\xFF",
            b"\x89PNG\r\n\x1a\n\xFF\xFF\xFF\xFFeXIf",
        ] {
            assert_eq!(read(b), Exif::default());
        }
    }

    #[test]
    fn offsets_outside_the_buffer() {
        let b = tiff(
            false,
            vec![
                (TAG_MAKE, V::Raw(TYPE_ASCII, 10, 0xFFFF_FFF0)),
                (TAG_MODEL, V::Raw(TYPE_ASCII, 10, 1_000_000)),
                (TAG_EXIF_IFD, V::Long(0xFFFF_FFFF)),
                (TAG_DATE_TIME, V::Raw(TYPE_ASCII, 20, 4000)),
            ],
            None,
        );
        assert_eq!(read(&b), Exif::default());
        let mut header = b"II*\0".to_vec();
        header.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        assert_eq!(read(&header), Exif::default());
    }

    #[test]
    fn ifd_pointing_to_itself() {
        let b = tiff(
            true,
            vec![
                (TAG_MAKE, V::Ascii("Leica")),
                (TAG_EXIF_IFD, V::Long(8)),
                (TAG_DATE_TIME, V::Ascii("2010:10:10 10:10:10")),
            ],
            None,
        );
        let e = read(&b);
        assert_eq!(e.camera.as_deref(), Some("Leica"));
        assert_eq!(e.taken.as_deref(), Some("2010-10-10 10:10:10"));
    }

    #[test]
    fn huge_counts() {
        // A string whose count is far past the buffer: only MAX_STR bytes are
        // looked at, and they are not all there.
        let b = tiff(
            false,
            vec![(TAG_MAKE, V::Raw(TYPE_ASCII, u32::MAX, 8))],
            None,
        );
        assert_eq!(read(&b).camera, None);
        // A string capped at MAX_STR.
        let mut b = tiff(
            false,
            vec![(TAG_MAKE, V::Raw(TYPE_ASCII, u32::MAX, 26))],
            None,
        );
        b.extend(std::iter::repeat_n(b'A', 1000));
        assert_eq!(read(&b).camera.map(|s| s.len()), Some(MAX_STR));
        // An IFD that claims 65535 entries in a short buffer.
        let mut b = b"II*\0\x08\0\0\0\xFF\xFF".to_vec();
        b.extend_from_slice(&[0; 40]);
        assert_eq!(read(&b), Exif::default());
        // An IFD that claims 65535 entries, all present, none wanted.
        let mut b = b"MM\0*\0\0\0\x08\xFF\xFF".to_vec();
        b.extend(std::iter::repeat_n(0u8, 65535 * 12));
        assert_eq!(read(&b), Exif::default());
    }

    #[test]
    fn entries_past_the_cap_are_not_read() {
        let mut entries: Vec<(u16, V)> = (0..MAX_ENTRIES).map(|_| (0x0001, V::Long(0))).collect();
        entries.push((TAG_MAKE, V::Ascii("Pentax")));
        assert_eq!(read(&tiff(false, entries, None)).camera, None);
    }

    #[test]
    fn no_panic_on_random_and_mutated_input() {
        let mut seed: u64 = 0x2545_F491_4F6C_DD1D;
        let mut next = move || {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as u32
        };
        let mut seeds = vec![
            jpeg(&sample(false)),
            jpeg(&sample(true)),
            sample(true),
            webp(&sample(false)),
        ];
        let mut p = PNG_SIGNATURE.to_vec();
        png_chunk(&mut p, b"eXIf", &sample(false));
        seeds.push(p);
        let prefixes: [&[u8]; 5] = [
            b"\xFF\xD8",
            b"II*\0",
            b"MM\0*",
            PNG_SIGNATURE,
            b"RIFF\0\0\0\0WEBP",
        ];

        for round in 0..20_000 {
            let mut b = if round % 2 == 0 {
                let mut b = seeds[next() as usize % seeds.len()].clone();
                for _ in 0..1 + next() % 8 {
                    let i = next() as usize % b.len();
                    b[i] = next() as u8;
                }
                let cut = next() as usize % (b.len() + 1);
                b.truncate(cut);
                b
            } else {
                let mut b = prefixes[next() as usize % prefixes.len()].to_vec();
                for _ in 0..next() % 300 {
                    b.push(next() as u8);
                }
                b
            };
            let _ = read(&b);
            b.reverse();
            let _ = read(&b);
        }
    }
}
