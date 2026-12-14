//! WOFF2 fonts of a book (<https://www.w3.org/TR/WOFF2/>), unpacked into the
//! TrueType or OpenType font they hold. The file is hostile like every font
//! of the book: its tables are no more than [`MAX_TABLES`], each of them and
//! the font unpacked no larger than [`MAX_FONT`], and the Brotli stream is
//! read up to the size its directory declares and no further. The `glyf`
//! and `loca` tables a WOFF2 keeps transformed (its glyphs cut into streams
//! of contours, points, flags and coordinates) are put back together, and
//! so is a transformed `hmtx`. A collection (`ttcf`) is refused.

use std::io::Read;

use super::fonts::{MAX_FONT, MAX_TABLES};

/// The tags a WOFF2 names by their number.
const TAGS: [&[u8; 4]; 63] = [
    b"cmap", b"head", b"hhea", b"hmtx", b"maxp", b"name", b"OS/2", b"post", b"cvt ", b"fpgm",
    b"glyf", b"loca", b"prep", b"CFF ", b"VORG", b"EBDT", b"EBLC", b"gasp", b"hdmx", b"kern",
    b"LTSH", b"PCLT", b"VDMX", b"vhea", b"vmtx", b"BASE", b"GDEF", b"GPOS", b"GSUB", b"EBSC",
    b"JSTF", b"MATH", b"CBDT", b"CBLC", b"COLR", b"CPAL", b"SVG ", b"sbix", b"acnt", b"avar",
    b"bdat", b"bloc", b"bsln", b"cvar", b"fdsc", b"feat", b"fmtx", b"fvar", b"gvar", b"hsty",
    b"just", b"lcar", b"mort", b"morx", b"opbd", b"prop", b"trak", b"Zapf", b"Silf", b"Glat",
    b"Gloc", b"Feat", b"Sill",
];

/// The most points of one glyph (its contours end at 16-bit indices).
const MAX_POINTS: usize = 0xFFFF;

/// Bytes read in order, every read checked against the end.
struct Reader<'a> {
    d: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn new(d: &'a [u8]) -> Self {
        Reader { d, at: 0 }
    }

    fn bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        let b = self.d.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(b)
    }

    fn u8(&mut self) -> Option<u8> {
        Some(self.bytes(1)?[0])
    }

    fn u16(&mut self) -> Option<u16> {
        Some(u16::from_be_bytes(self.bytes(2)?.try_into().ok()?))
    }

    fn i16(&mut self) -> Option<i16> {
        Some(i16::from_be_bytes(self.bytes(2)?.try_into().ok()?))
    }

    fn u32(&mut self) -> Option<u32> {
        Some(u32::from_be_bytes(self.bytes(4)?.try_into().ok()?))
    }

    /// A UIntBase128: up to five bytes, seven bits each, the high bit set
    /// on all but the last; no leading zero byte, nothing past 32 bits.
    fn base128(&mut self) -> Option<u32> {
        let mut value: u32 = 0;
        for i in 0..5 {
            let b = self.u8()?;
            if i == 0 && b == 0x80 {
                return None;
            }
            if value & 0xFE00_0000 != 0 {
                return None;
            }
            value = (value << 7) | u32::from(b & 0x7F);
            if b & 0x80 == 0 {
                return Some(value);
            }
        }
        None
    }

    /// A 255UInt16: one byte below 253, else a word or one more byte.
    fn u255(&mut self) -> Option<u16> {
        match self.u8()? {
            253 => self.u16(),
            255 => Some(u16::from(self.u8()?) + 253),
            254 => Some(u16::from(self.u8()?) + 253 * 2),
            code => Some(u16::from(code)),
        }
    }
}

/// A table of the directory: its tag, its length unpacked, the bytes it
/// takes in the Brotli stream, and whether it is transformed.
struct Entry {
    tag: [u8; 4],
    length: usize,
    stored: usize,
    transformed: bool,
}

/// The font a WOFF2 holds, or `None` when it is not one that can be read
/// within the ceilings.
pub fn unpack(d: &[u8]) -> Option<Vec<u8>> {
    let mut r = Reader::new(d);
    if r.bytes(4)? != b"wOF2" {
        return None;
    }
    let flavor = r.u32()?;
    if flavor == u32::from_be_bytes(*b"ttcf") {
        return None;
    }
    let _length = r.u32()?;
    let tables = usize::from(r.u16()?);
    let _reserved = r.u16()?;
    let _sfnt_size = r.u32()?;
    let compressed = r.u32()? as usize;
    // The version, and the metadata and private blocks, not read.
    r.bytes(2 + 2 + 4 * 5)?;
    if tables == 0 || tables > MAX_TABLES {
        return None;
    }
    let mut entries: Vec<Entry> = Vec::with_capacity(tables);
    let mut stored_total = 0usize;
    for _ in 0..tables {
        let flags = r.u8()?;
        let tag = match flags & 63 {
            63 => r.u32()?.to_be_bytes(),
            i => *TAGS[usize::from(i)],
        };
        let version = flags >> 6;
        let length = r.base128()? as usize;
        let glyphs = &tag == b"glyf" || &tag == b"loca";
        // glyf and loca: 0 is the transform, 3 none; the others: 0 is none,
        // and only hmtx has one, 1.
        let transformed = match (glyphs, version) {
            (true, 0) => true,
            (true, 3) | (false, 0) => false,
            (false, 1) if &tag == b"hmtx" => true,
            _ => return None,
        };
        let stored = if transformed {
            r.base128()? as usize
        } else {
            length
        };
        if (&tag == b"loca" && transformed && stored != 0)
            || length > MAX_FONT
            || stored > MAX_FONT
            || entries.iter().any(|e| e.tag == tag)
        {
            return None;
        }
        stored_total = stored_total.checked_add(stored)?;
        if stored_total > MAX_FONT {
            return None;
        }
        entries.push(Entry {
            tag,
            length,
            stored,
            transformed,
        });
    }
    let find = |tag: &[u8; 4]| entries.iter().position(|e| &e.tag == tag);
    let (glyf, loca) = (find(b"glyf"), find(b"loca"));
    let glyf_transformed = glyf.is_some_and(|g| entries[g].transformed);
    let loca_transformed = loca.is_some_and(|l| entries[l].transformed);
    if glyf_transformed != loca_transformed || (glyf_transformed && loca.is_none()) {
        return None;
    }
    if find(b"hmtx").is_some_and(|h| entries[h].transformed) && !glyf_transformed {
        return None;
    }
    let start = r.at;
    let packed = d.get(start..start.checked_add(compressed)?)?;
    let mut data = Vec::with_capacity(stored_total);
    brotli::Decompressor::new(packed, 4096)
        .take(stored_total as u64 + 1)
        .read_to_end(&mut data)
        .ok()?;
    if data.len() != stored_total {
        return None;
    }
    // Each table's bytes in the stream, one after the other, unpadded.
    let mut at = 0usize;
    let mut stored: Vec<&[u8]> = Vec::with_capacity(tables);
    for e in &entries {
        stored.push(&data[at..at + e.stored]);
        at += e.stored;
    }
    let mut out: Vec<Option<Vec<u8>>> = vec![None; tables];
    let mut xmins: Vec<i16> = Vec::new();
    if let (true, Some(g), Some(l)) = (glyf_transformed, glyf, loca) {
        let rebuilt = rebuild_glyf(stored[g])?;
        xmins = rebuilt.xmins;
        out[g] = Some(rebuilt.glyf);
        out[l] = Some(rebuilt.loca);
        if let Some(h) = find(b"head") {
            let mut head = stored[h].to_vec();
            if let Some(format) = head.get_mut(50..52) {
                format.copy_from_slice(&rebuilt.format.to_be_bytes());
            }
            out[h] = Some(head);
        }
    }
    if let Some(h) = find(b"hmtx").filter(|&h| entries[h].transformed) {
        let hhea = find(b"hhea").map(|i| stored[i])?;
        let metrics = usize::from(u16::from_be_bytes(hhea.get(34..36)?.try_into().ok()?));
        out[h] = Some(rebuild_hmtx(stored[h], metrics, &xmins)?);
    }
    let tables: Vec<([u8; 4], Vec<u8>)> = entries
        .iter()
        .zip(out)
        .zip(&stored)
        .map(|((e, made), raw)| {
            let table = made.unwrap_or_else(|| raw.to_vec());
            (e.tag, table)
        })
        .collect();
    // A table not transformed is as long as the directory says.
    for (e, (_, t)) in entries.iter().zip(&tables) {
        if !e.transformed && t.len() != e.length {
            return None;
        }
    }
    sfnt(flavor, tables)
}

/// A font of `tables`: its header, its records sorted by tag, each table
/// padded to four bytes, within [`MAX_FONT`].
fn sfnt(flavor: u32, mut tables: Vec<([u8; 4], Vec<u8>)>) -> Option<Vec<u8>> {
    tables.sort_by_key(|t| t.0);
    let n = tables.len();
    let mut total = 12 + 16 * n;
    for (_, t) in &tables {
        total = total.checked_add(t.len().next_multiple_of(4))?;
    }
    if total > MAX_FONT {
        return None;
    }
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&flavor.to_be_bytes());
    out.extend_from_slice(&(n as u16).to_be_bytes());
    let power = 1usize << (usize::BITS - 1 - n.leading_zeros());
    let range = (power * 16) as u16;
    out.extend_from_slice(&range.to_be_bytes());
    out.extend_from_slice(&(power.trailing_zeros() as u16).to_be_bytes());
    out.extend_from_slice(&((n * 16) as u16 - range).to_be_bytes());
    let mut at = 12 + 16 * n;
    for (tag, t) in &tables {
        out.extend_from_slice(tag);
        out.extend_from_slice(&checksum(t).to_be_bytes());
        out.extend_from_slice(&(at as u32).to_be_bytes());
        out.extend_from_slice(&(t.len() as u32).to_be_bytes());
        at += t.len().next_multiple_of(4);
    }
    for (_, t) in &tables {
        out.extend_from_slice(t);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    Some(out)
}

/// The sum of a table's 32-bit words, the last padded with zeros.
fn checksum(t: &[u8]) -> u32 {
    t.chunks(4).fold(0u32, |sum, c| {
        let mut word = [0u8; 4];
        word[..c.len()].copy_from_slice(c);
        sum.wrapping_add(u32::from_be_bytes(word))
    })
}

/// The glyphs put back together: `glyf`, `loca` in its format (0 short,
/// 1 long), and the left edge of each glyph, for a transformed `hmtx`.
struct Glyphs {
    glyf: Vec<u8>,
    loca: Vec<u8>,
    format: u16,
    xmins: Vec<i16>,
}

/// The flags of a simple glyph's point in TrueType.
const ON_CURVE: u8 = 0x01;
const X_SHORT: u8 = 0x02;
const Y_SHORT: u8 = 0x04;
const REPEAT: u8 = 0x08;
const X_SAME: u8 = 0x10;
const Y_SAME: u8 = 0x20;
const OVERLAP_SIMPLE: u8 = 0x40;

/// The flags of a component of a composite glyph.
const ARGS_ARE_WORDS: u16 = 0x0001;
const HAVE_SCALE: u16 = 0x0008;
const MORE_COMPONENTS: u16 = 0x0020;
const HAVE_X_AND_Y_SCALE: u16 = 0x0040;
const HAVE_TWO_BY_TWO: u16 = 0x0080;
const HAVE_INSTRUCTIONS: u16 = 0x0100;

/// A transformed `glyf` put back together (section 5.1 of the
/// specification): its header, its seven streams, and the glyphs read from
/// them one by one.
fn rebuild_glyf(d: &[u8]) -> Option<Glyphs> {
    let mut h = Reader::new(d);
    let _reserved = h.u16()?;
    let options = h.u16()?;
    let glyphs = usize::from(h.u16()?);
    let format = h.u16()?;
    if format > 1 {
        return None;
    }
    // The sizes of the seven streams, then the streams.
    let mut sizes = [0usize; 7];
    for size in &mut sizes {
        *size = h.u32()? as usize;
    }
    let mut streams: Vec<Reader<'_>> = Vec::with_capacity(7);
    for size in sizes {
        streams.push(Reader::new(h.bytes(size)?));
    }
    let overlaps = if options & 1 != 0 {
        Some(h.bytes(glyphs.div_ceil(8))?)
    } else {
        None
    };
    let [
        mut contours,
        mut points,
        mut flags,
        mut coords,
        mut composite,
        mut bbox,
        mut instructions,
    ]: [Reader<'_>; 7] = streams.try_into().ok()?;
    let boxed = bbox.bytes(4 * glyphs.div_ceil(32))?;
    let mut glyf: Vec<u8> = Vec::new();
    let mut offsets: Vec<usize> = Vec::with_capacity(glyphs + 1);
    let mut xmins = vec![0i16; glyphs];
    for g in 0..glyphs {
        offsets.push(glyf.len());
        let n = contours.i16()?;
        let has_box = boxed[g >> 3] & (0x80 >> (g & 7)) != 0;
        match n {
            0 => {
                if has_box {
                    return None;
                }
            }
            -1 => {
                if !has_box {
                    return None;
                }
                let b = [bbox.i16()?, bbox.i16()?, bbox.i16()?, bbox.i16()?];
                xmins[g] = b[0];
                let start = composite.at;
                let mut instructed = false;
                loop {
                    let f = composite.u16()?;
                    let _glyph = composite.u16()?;
                    let mut skip = if f & ARGS_ARE_WORDS != 0 { 4 } else { 2 };
                    if f & HAVE_SCALE != 0 {
                        skip += 2;
                    } else if f & HAVE_X_AND_Y_SCALE != 0 {
                        skip += 4;
                    } else if f & HAVE_TWO_BY_TWO != 0 {
                        skip += 8;
                    }
                    composite.bytes(skip)?;
                    instructed |= f & HAVE_INSTRUCTIONS != 0;
                    if f & MORE_COMPONENTS == 0 {
                        break;
                    }
                }
                glyf.extend_from_slice(&(-1i16).to_be_bytes());
                for v in b {
                    glyf.extend_from_slice(&v.to_be_bytes());
                }
                glyf.extend_from_slice(&composite.d[start..composite.at]);
                if instructed {
                    let len = usize::from(coords.u255()?);
                    glyf.extend_from_slice(&(len as u16).to_be_bytes());
                    glyf.extend_from_slice(instructions.bytes(len)?);
                }
            }
            n if n > 0 => {
                let overlap = overlaps.is_some_and(|o| o[g >> 3] & (0x80 >> (g & 7)) != 0);
                let given = if has_box {
                    Some([bbox.i16()?, bbox.i16()?, bbox.i16()?, bbox.i16()?])
                } else {
                    None
                };
                let simple = Simple {
                    contours: n as usize,
                    overlap,
                    given,
                };
                xmins[g] = simple.write(
                    &mut points,
                    &mut flags,
                    &mut coords,
                    &mut instructions,
                    &mut glyf,
                )?;
            }
            _ => return None,
        }
        glyf.resize(glyf.len().next_multiple_of(4), 0);
        if glyf.len() > MAX_FONT {
            return None;
        }
    }
    offsets.push(glyf.len());
    let mut loca = Vec::with_capacity(offsets.len() * if format == 0 { 2 } else { 4 });
    for o in offsets {
        if format == 0 {
            loca.extend_from_slice(&u16::try_from(o / 2).ok()?.to_be_bytes());
        } else {
            loca.extend_from_slice(&u32::try_from(o).ok()?.to_be_bytes());
        }
    }
    Some(Glyphs {
        glyf,
        loca,
        format,
        xmins,
    })
}

/// A simple glyph being read: how many contours, whether it overlaps, and
/// its box when the file gives it.
struct Simple {
    contours: usize,
    overlap: bool,
    given: Option<[i16; 4]>,
}

impl Simple {
    /// Reads the glyph from the streams and writes it in TrueType to
    /// `glyf`; its left edge.
    fn write(
        &self,
        points: &mut Reader<'_>,
        flags: &mut Reader<'_>,
        coords: &mut Reader<'_>,
        instructions: &mut Reader<'_>,
        glyf: &mut Vec<u8>,
    ) -> Option<i16> {
        let mut ends: Vec<u16> = Vec::with_capacity(self.contours.min(MAX_POINTS));
        let mut total = 0usize;
        for _ in 0..self.contours {
            let count = usize::from(points.u255()?);
            total += count;
            if count == 0 || total > MAX_POINTS {
                return None;
            }
            ends.push((total - 1) as u16);
        }
        let marks = flags.bytes(total)?;
        let mut deltas: Vec<(bool, i16, i16)> = Vec::with_capacity(total);
        let (mut x, mut y) = (0i32, 0i32);
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for &mark in marks {
            let (on, dx, dy) = triplet(mark, coords)?;
            x += dx;
            y += dy;
            let (sx, sy) = (i16::try_from(dx).ok()?, i16::try_from(dy).ok()?);
            if i16::try_from(x).is_err() || i16::try_from(y).is_err() {
                return None;
            }
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
            deltas.push((on, sx, sy));
        }
        let length = usize::from(coords.u255()?);
        let code = instructions.bytes(length)?;
        let b = match self.given {
            Some(b) => b,
            None => [x0 as i16, y0 as i16, x1 as i16, y1 as i16],
        };
        glyf.extend_from_slice(&(self.contours as i16).to_be_bytes());
        for v in b {
            glyf.extend_from_slice(&v.to_be_bytes());
        }
        for e in ends {
            glyf.extend_from_slice(&e.to_be_bytes());
        }
        glyf.extend_from_slice(&(length as u16).to_be_bytes());
        glyf.extend_from_slice(code);
        // The flags, runs of the same one packed with REPEAT.
        let mut marks: Vec<u8> = deltas
            .iter()
            .map(|&(on, dx, dy)| {
                let mut f = if on { ON_CURVE } else { 0 };
                f |= match dx {
                    0 => X_SAME,
                    1..=255 => X_SHORT | X_SAME,
                    -255..=-1 => X_SHORT,
                    _ => 0,
                };
                f |= match dy {
                    0 => Y_SAME,
                    1..=255 => Y_SHORT | Y_SAME,
                    -255..=-1 => Y_SHORT,
                    _ => 0,
                };
                f
            })
            .collect();
        if self.overlap
            && let Some(first) = marks.first_mut()
        {
            *first |= OVERLAP_SIMPLE;
        }
        let mut i = 0;
        while i < marks.len() {
            let f = marks[i];
            let run = marks[i..].iter().take(256).take_while(|&&m| m == f).count();
            if run > 1 {
                glyf.push(f | REPEAT);
                glyf.push((run - 1) as u8);
            } else {
                glyf.push(f);
            }
            i += run;
        }
        marks.clear();
        for &(_, dx, _) in &deltas {
            match dx {
                0 => {}
                -255..=255 => glyf.push(dx.unsigned_abs() as u8),
                _ => glyf.extend_from_slice(&dx.to_be_bytes()),
            }
        }
        for &(_, _, dy) in &deltas {
            match dy {
                0 => {}
                -255..=255 => glyf.push(dy.unsigned_abs() as u8),
                _ => glyf.extend_from_slice(&dy.to_be_bytes()),
            }
        }
        Some(b[0])
    }
}

/// A point of a simple glyph from its flag byte and the bytes after it in
/// the coordinates stream (section 5.2 of the specification): whether it is
/// on the curve, and how far it moves from the one before.
fn triplet(mark: u8, coords: &mut Reader<'_>) -> Option<(bool, i32, i32)> {
    let on = mark & 0x80 == 0;
    let f = i32::from(mark & 0x7F);
    let sign = |bit: i32, v: i32| if bit & 1 != 0 { v } else { -v };
    let take = match f {
        0..84 => 1,
        84..120 => 2,
        120..124 => 3,
        _ => 4,
    };
    let b: Vec<i32> = coords.bytes(take)?.iter().map(|&v| i32::from(v)).collect();
    let (dx, dy) = match f {
        0..10 => (0, sign(f, ((f & 14) << 7) + b[0])),
        10..20 => (sign(f, (((f - 10) & 14) << 7) + b[0]), 0),
        20..84 => {
            let b0 = f - 20;
            (
                sign(f, 1 + (b0 & 0x30) + (b[0] >> 4)),
                sign(f >> 1, 1 + ((b0 & 0x0C) << 2) + (b[0] & 0x0F)),
            )
        }
        84..120 => {
            let b0 = f - 84;
            (
                sign(f, 1 + ((b0 / 12) << 8) + b[0]),
                sign(f >> 1, 1 + (((b0 % 12) >> 2) << 8) + b[1]),
            )
        }
        120..124 => (
            sign(f, (b[0] << 4) + (b[1] >> 4)),
            sign(f >> 1, ((b[1] & 0x0F) << 8) + b[2]),
        ),
        _ => (
            sign(f, (b[0] << 8) + b[1]),
            sign(f >> 1, (b[2] << 8) + b[3]),
        ),
    };
    Some((on, dx, dy))
}

/// A transformed `hmtx` put back together (section 5.4): the advances, and
/// the left side bearings it gives or, where it leaves them out, the left
/// edges of the glyphs.
fn rebuild_hmtx(d: &[u8], metrics: usize, xmins: &[i16]) -> Option<Vec<u8>> {
    let glyphs = xmins.len();
    let mut r = Reader::new(d);
    let flags = r.u8()?;
    if flags & 0xFC != 0 || metrics == 0 || metrics > glyphs {
        return None;
    }
    let mut advances = Vec::with_capacity(metrics);
    for _ in 0..metrics {
        advances.push(r.u16()?);
    }
    let mut bearings = Vec::with_capacity(glyphs);
    for (g, &xmin) in xmins.iter().enumerate() {
        let left_out = if g < metrics {
            flags & 1 != 0
        } else {
            flags & 2 != 0
        };
        bearings.push(if left_out { xmin } else { r.i16()? });
    }
    let mut out = Vec::with_capacity(4 * metrics + 2 * (glyphs - metrics));
    for (g, bearing) in bearings.iter().enumerate() {
        if let Some(advance) = advances.get(g) {
            out.extend_from_slice(&advance.to_be_bytes());
        }
        out.extend_from_slice(&bearing.to_be_bytes());
    }
    Some(out)
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::viewer::typeset::fonts::tests::BOLD;
    use std::io::Write;

    fn u16_at(d: &[u8], at: usize) -> u16 {
        u16::from_be_bytes(d[at..at + 2].try_into().unwrap())
    }

    fn i16_at(d: &[u8], at: usize) -> i16 {
        i16::from_be_bytes(d[at..at + 2].try_into().unwrap())
    }

    fn u32_at(d: &[u8], at: usize) -> u32 {
        u32::from_be_bytes(d[at..at + 4].try_into().unwrap())
    }

    /// The tables of a TrueType font, by tag.
    pub fn tables_of(font: &[u8]) -> Vec<([u8; 4], Vec<u8>)> {
        let n = usize::from(u16_at(font, 4));
        (0..n)
            .map(|t| {
                let rec = 12 + 16 * t;
                let tag: [u8; 4] = font[rec..rec + 4].try_into().unwrap();
                let offset = u32_at(font, rec + 8) as usize;
                let length = u32_at(font, rec + 12) as usize;
                (tag, font[offset..offset + length].to_vec())
            })
            .collect()
    }

    fn table<'a>(tables: &'a [([u8; 4], Vec<u8>)], tag: &[u8; 4]) -> &'a [u8] {
        &tables.iter().find(|t| &t.0 == tag).unwrap().1
    }

    /// A glyph of `glyf` read back: its contours' ends, its points (on the
    /// curve, x, y, absolute), its instructions and box; or a composite's
    /// bytes as they are.
    #[derive(Debug, PartialEq)]
    pub enum Glyph {
        Empty,
        Simple {
            ends: Vec<u16>,
            points: Vec<(bool, i32, i32)>,
            code: Vec<u8>,
            bbox: [i16; 4],
            overlap: bool,
        },
        Composite {
            bbox: [i16; 4],
            rest: Vec<u8>,
        },
    }

    /// The glyphs of a font, read from its `glyf` by its `loca`.
    pub fn glyphs_of(tables: &[([u8; 4], Vec<u8>)]) -> Vec<Glyph> {
        let glyf = table(tables, b"glyf");
        let loca = table(tables, b"loca");
        let long = i16_at(table(tables, b"head"), 50) == 1;
        let glyphs = usize::from(u16_at(table(tables, b"maxp"), 4));
        let at = |g: usize| {
            if long {
                u32_at(loca, 4 * g) as usize
            } else {
                2 * usize::from(u16_at(loca, 2 * g))
            }
        };
        (0..glyphs)
            .map(|g| read_glyph(&glyf[at(g)..at(g + 1)]))
            .collect()
    }

    fn read_glyph(d: &[u8]) -> Glyph {
        if d.is_empty() {
            return Glyph::Empty;
        }
        let n = i16_at(d, 0);
        let bbox = [i16_at(d, 2), i16_at(d, 4), i16_at(d, 6), i16_at(d, 8)];
        if n < 0 {
            // The composite's bytes up to the end of its components and
            // instructions; the padding left out.
            let mut at = 10;
            let mut instructed = false;
            loop {
                let f = u16_at(d, at);
                at += 4 + if f & ARGS_ARE_WORDS != 0 { 4 } else { 2 };
                at += if f & HAVE_SCALE != 0 {
                    2
                } else if f & HAVE_X_AND_Y_SCALE != 0 {
                    4
                } else if f & HAVE_TWO_BY_TWO != 0 {
                    8
                } else {
                    0
                };
                instructed |= f & HAVE_INSTRUCTIONS != 0;
                if f & MORE_COMPONENTS == 0 {
                    break;
                }
            }
            if instructed {
                at += 2 + usize::from(u16_at(d, at));
            }
            return Glyph::Composite {
                bbox,
                rest: d[10..at].to_vec(),
            };
        }
        let n = n as usize;
        let ends: Vec<u16> = (0..n).map(|c| u16_at(d, 10 + 2 * c)).collect();
        let total = usize::from(ends[n - 1]) + 1;
        let mut at = 10 + 2 * n;
        let len = usize::from(u16_at(d, at));
        let code = d[at + 2..at + 2 + len].to_vec();
        at += 2 + len;
        let mut marks = Vec::with_capacity(total);
        while marks.len() < total {
            let f = d[at];
            at += 1;
            marks.push(f);
            if f & REPEAT != 0 {
                for _ in 0..d[at] {
                    marks.push(f);
                }
                at += 1;
            }
        }
        let mut read = |short: u8, same: u8| -> Vec<i32> {
            let mut v = 0;
            marks
                .iter()
                .map(|&f| {
                    if f & short != 0 {
                        let b = i32::from(d[at]);
                        at += 1;
                        v += if f & same != 0 { b } else { -b };
                    } else if f & same == 0 {
                        v += i32::from(i16_at(d, at));
                        at += 2;
                    }
                    v
                })
                .collect()
        };
        let xs = read(X_SHORT, X_SAME);
        let ys = read(Y_SHORT, Y_SAME);
        let points = marks
            .iter()
            .zip(xs.into_iter().zip(ys))
            .map(|(&f, (x, y))| (f & ON_CURVE != 0, x, y))
            .collect();
        Glyph::Simple {
            ends,
            points,
            code,
            bbox,
            overlap: marks[0] & OVERLAP_SIMPLE != 0,
        }
    }

    fn put_u255(out: &mut Vec<u8>, v: u16) {
        match v {
            0..253 => out.push(v as u8),
            253..506 => {
                out.push(255);
                out.push((v - 253) as u8);
            }
            506..759 => {
                out.push(254);
                out.push((v - 506) as u8);
            }
            _ => {
                out.push(253);
                out.extend_from_slice(&v.to_be_bytes());
            }
        }
    }

    fn put_base128(out: &mut Vec<u8>, v: u32) {
        let mut groups = vec![(v & 0x7F) as u8];
        let mut rest = v >> 7;
        while rest != 0 {
            groups.push(((rest & 0x7F) as u8) | 0x80);
            rest >>= 7;
        }
        out.extend(groups.iter().rev());
    }

    /// The flag and bytes of a point, as the encoder of the specification
    /// writes them.
    fn put_triplet(marks: &mut Vec<u8>, coords: &mut Vec<u8>, on: bool, dx: i32, dy: i32) {
        let (ax, ay) = (dx.abs(), dy.abs());
        let on_bit = if on { 0 } else { 128 };
        let x_sign = i32::from(dx >= 0);
        let y_sign = i32::from(dy >= 0);
        let xy = x_sign + 2 * y_sign;
        let flag = if dx == 0 && ay < 1280 {
            coords.push((ay & 0xFF) as u8);
            ((ay & 0xF00) >> 7) + y_sign
        } else if dy == 0 && ax < 1280 {
            coords.push((ax & 0xFF) as u8);
            10 + ((ax & 0xF00) >> 7) + x_sign
        } else if ax < 65 && ay < 65 {
            coords.push(((((ax - 1) & 0xF) << 4) | ((ay - 1) & 0xF)) as u8);
            20 + ((ax - 1) & 0x30) + (((ay - 1) & 0x30) >> 2) + xy
        } else if ax < 769 && ay < 769 {
            coords.push(((ax - 1) & 0xFF) as u8);
            coords.push(((ay - 1) & 0xFF) as u8);
            84 + 12 * (((ax - 1) & 0x300) >> 8) + (((ay - 1) & 0x300) >> 6) + xy
        } else if ax < 4096 && ay < 4096 {
            coords.push((ax >> 4) as u8);
            coords.push((((ax & 0xF) << 4) | (ay >> 8)) as u8);
            coords.push((ay & 0xFF) as u8);
            120 + xy
        } else {
            coords.extend_from_slice(&[(ax >> 8) as u8, ax as u8, (ay >> 8) as u8, ay as u8]);
            124 + xy
        };
        marks.push((on_bit + flag) as u8);
    }

    /// The transformed `glyf` of `glyphs`: the boxes of simple glyphs given
    /// only where they differ from their points'; overlaps in a bitmap.
    pub fn transform_glyf(glyphs: &[Glyph], format: u16) -> Vec<u8> {
        let n = glyphs.len();
        let mut s: [Vec<u8>; 7] = Default::default();
        let mut boxed = vec![0u8; 4 * n.div_ceil(32)];
        let mut overlaps = vec![0u8; n.div_ceil(8)];
        let mut bboxes = Vec::new();
        for (g, glyph) in glyphs.iter().enumerate() {
            match glyph {
                Glyph::Empty => s[0].extend_from_slice(&0i16.to_be_bytes()),
                Glyph::Composite { bbox, rest } => {
                    s[0].extend_from_slice(&(-1i16).to_be_bytes());
                    boxed[g >> 3] |= 0x80 >> (g & 7);
                    bbox.iter()
                        .for_each(|v| bboxes.extend_from_slice(&v.to_be_bytes()));
                    // The components to their stream, the instructions to
                    // theirs, their length to the coordinates'.
                    let mut at = 0;
                    let mut instructed = false;
                    loop {
                        let f = u16_at(rest, at);
                        at += 4 + if f & ARGS_ARE_WORDS != 0 { 4 } else { 2 };
                        at += if f & HAVE_SCALE != 0 {
                            2
                        } else if f & HAVE_X_AND_Y_SCALE != 0 {
                            4
                        } else if f & HAVE_TWO_BY_TWO != 0 {
                            8
                        } else {
                            0
                        };
                        instructed |= f & HAVE_INSTRUCTIONS != 0;
                        if f & MORE_COMPONENTS == 0 {
                            break;
                        }
                    }
                    s[4].extend_from_slice(&rest[..at]);
                    if instructed {
                        let len = u16_at(rest, at);
                        put_u255(&mut s[3], len);
                        s[6].extend_from_slice(&rest[at + 2..at + 2 + usize::from(len)]);
                    }
                }
                Glyph::Simple {
                    ends,
                    points,
                    code,
                    bbox,
                    overlap,
                } => {
                    s[0].extend_from_slice(&(ends.len() as i16).to_be_bytes());
                    let mut last = -1i32;
                    for &e in ends {
                        put_u255(&mut s[1], (i32::from(e) - last) as u16);
                        last = i32::from(e);
                    }
                    let (mut x, mut y) = (0, 0);
                    for &(on, px, py) in points {
                        let (flags, rest) = s.split_at_mut(3);
                        put_triplet(&mut flags[2], &mut rest[0], on, px - x, py - y);
                        (x, y) = (px, py);
                    }
                    put_u255(&mut s[3], code.len() as u16);
                    s[6].extend_from_slice(code);
                    let computed = [
                        points.iter().map(|p| p.1).min().unwrap() as i16,
                        points.iter().map(|p| p.2).min().unwrap() as i16,
                        points.iter().map(|p| p.1).max().unwrap() as i16,
                        points.iter().map(|p| p.2).max().unwrap() as i16,
                    ];
                    if computed != *bbox {
                        boxed[g >> 3] |= 0x80 >> (g & 7);
                        bbox.iter()
                            .for_each(|v| bboxes.extend_from_slice(&v.to_be_bytes()));
                    }
                    if *overlap {
                        overlaps[g >> 3] |= 0x80 >> (g & 7);
                    }
                }
            }
        }
        let mut bbox_stream = boxed;
        bbox_stream.extend_from_slice(&bboxes);
        s[5] = bbox_stream;
        let with_overlaps = overlaps.iter().any(|&b| b != 0);
        let mut out = Vec::new();
        out.extend_from_slice(&0u16.to_be_bytes());
        out.extend_from_slice(&u16::from(with_overlaps).to_be_bytes());
        out.extend_from_slice(&(n as u16).to_be_bytes());
        out.extend_from_slice(&format.to_be_bytes());
        for stream in &s {
            out.extend_from_slice(&(stream.len() as u32).to_be_bytes());
        }
        for stream in &s {
            out.extend_from_slice(stream);
        }
        if with_overlaps {
            out.extend_from_slice(&overlaps);
        }
        out
    }

    /// The tables of a WOFF2, in their order: tag, length unpacked, and the
    /// bytes stored with whether they are transformed.
    pub type Stored = Vec<([u8; 4], usize, Vec<u8>, bool)>;

    /// A WOFF2 of `tables` as given, its stream packed by Brotli.
    pub fn woff2_from(flavor: u32, tables: &Stored) -> Vec<u8> {
        let mut dir = Vec::new();
        let mut stream = Vec::new();
        for (tag, length, bytes, transformed) in tables {
            let index = TAGS.iter().position(|t| *t == tag);
            let glyphs = tag == b"glyf" || tag == b"loca";
            let version: u8 = match (glyphs, transformed) {
                (true, true) => 0,
                (true, false) => 3,
                (false, false) => 0,
                (false, true) => 1,
            };
            dir.push(index.map_or(63, |i| i as u8) | (version << 6));
            if index.is_none() {
                dir.extend_from_slice(tag);
            }
            put_base128(&mut dir, *length as u32);
            if *transformed {
                put_base128(&mut dir, bytes.len() as u32);
            }
            stream.extend_from_slice(bytes);
        }
        let mut packed = Vec::new();
        {
            let mut w = brotli::CompressorWriter::new(&mut packed, 4096, 9, 22);
            w.write_all(&stream).unwrap();
        }
        let mut out = Vec::new();
        out.extend_from_slice(b"wOF2");
        out.extend_from_slice(&flavor.to_be_bytes());
        out.extend_from_slice(&0u32.to_be_bytes());
        out.extend_from_slice(&(tables.len() as u16).to_be_bytes());
        out.extend_from_slice(&0u16.to_be_bytes());
        out.extend_from_slice(&0u32.to_be_bytes());
        out.extend_from_slice(&(packed.len() as u32).to_be_bytes());
        out.resize(48, 0);
        out.extend_from_slice(&dir);
        out.extend_from_slice(&packed);
        let total = out.len() as u32;
        out[8..12].copy_from_slice(&total.to_be_bytes());
        out
    }

    /// A WOFF2 of `font`, its `glyf` and `loca` transformed, and its `hmtx`
    /// too when its bearings are the glyphs' left edges.
    pub fn woff2_of(font: &[u8]) -> Vec<u8> {
        let tables = tables_of(font);
        let glyphs = glyphs_of(&tables);
        let format = u16_at(table(&tables, b"head"), 50);
        let metrics = usize::from(u16_at(table(&tables, b"hhea"), 34));
        let xmin = |g: &Glyph| match g {
            Glyph::Empty => 0,
            Glyph::Simple { bbox, .. } | Glyph::Composite { bbox, .. } => bbox[0],
        };
        let hmtx = table(&tables, b"hmtx");
        let edges = (0..metrics).all(|g| i16_at(hmtx, 4 * g + 2) == xmin(&glyphs[g]));
        let stored: Stored = tables
            .iter()
            .map(|(tag, t)| match tag {
                b"glyf" => (*tag, t.len(), transform_glyf(&glyphs, format), true),
                b"loca" => (*tag, t.len(), Vec::new(), true),
                b"hmtx" if edges => {
                    let mut h = vec![1u8];
                    for g in 0..metrics {
                        h.extend_from_slice(&hmtx[4 * g..4 * g + 2]);
                    }
                    h.extend_from_slice(&hmtx[4 * metrics..]);
                    (*tag, t.len(), h, true)
                }
                _ => (*tag, t.len(), t.clone(), false),
            })
            .collect();
        woff2_from(u32_at(font, 0), &stored)
    }

    /// The tags of a WOFF2's directory, with whether each is transformed.
    fn directory(w: &[u8]) -> Vec<([u8; 4], bool)> {
        let mut r = Reader::new(w);
        r.bytes(12).unwrap();
        let n = r.u16().unwrap();
        r.bytes(48 - 14).unwrap();
        (0..n)
            .map(|_| {
                let f = r.u8().unwrap();
                let tag = match f & 63 {
                    63 => r.u32().unwrap().to_be_bytes(),
                    i => *TAGS[usize::from(i)],
                };
                r.base128().unwrap();
                let v = f >> 6;
                let t = if &tag == b"glyf" || &tag == b"loca" {
                    v == 0
                } else {
                    v != 0
                };
                if t {
                    r.base128().unwrap();
                }
                (tag, t)
            })
            .collect()
    }

    #[test]
    fn a_woff2_unpacks_into_the_glyphs_and_tables_of_its_font() {
        let w = woff2_of(BOLD);
        // glyf, loca and hmtx are transformed.
        let dir = directory(&w);
        for tag in [b"glyf", b"loca", b"hmtx"] {
            assert!(
                dir.contains(&(*tag, true)),
                "{}",
                String::from_utf8_lossy(tag)
            );
        }
        assert!(
            w.len() < BOLD.len() / 2,
            "packed: {} of {}",
            w.len(),
            BOLD.len()
        );
        let font = unpack(&w).expect("unpacked");
        let (a, b) = (tables_of(BOLD), tables_of(&font));
        assert_eq!(a.len(), b.len());
        // The tables not transformed come back byte for byte, hmtx too.
        for (tag, t) in &a {
            if tag != b"glyf" && tag != b"loca" {
                assert_eq!(table(&b, tag), &t[..], "{}", String::from_utf8_lossy(tag));
            }
        }
        // The glyphs come back with the same points, instructions and boxes.
        let (ga, gb) = (glyphs_of(&a), glyphs_of(&b));
        assert_eq!(ga.len(), gb.len());
        assert!(ga.iter().any(|g| matches!(g, Glyph::Composite { .. })));
        for (g, (x, y)) in ga.iter().zip(&gb).enumerate() {
            assert_eq!(x, y, "glyph {g}");
        }
        // Sorted records, so a reader may search them.
        let tags: Vec<_> = b.iter().map(|t| t.0).collect();
        assert!(tags.is_sorted());
        // And the font is read and set like the TrueType.
        let mut fonts = crate::viewer::typeset::fonts::Fonts::new();
        assert!(fonts.register_face(&w, "from woff2", 700, false));
    }

    #[test]
    fn the_short_loca_overlaps_and_bearings_given_come_back_too() {
        let tables = tables_of(BOLD);
        let all = glyphs_of(&tables);
        // The whole glyf is past what a short loca reaches: refused.
        assert!(rebuild_glyf(&transform_glyf(&all, 0)).is_none());
        let mut glyphs: Vec<Glyph> = all.into_iter().take(60).collect();
        // An overlapping glyph, and a box wider than its points.
        let simple = glyphs
            .iter()
            .position(|g| matches!(g, Glyph::Simple { .. }))
            .unwrap();
        if let Glyph::Simple { overlap, bbox, .. } = &mut glyphs[simple] {
            *overlap = true;
            bbox[2] += 7;
        }
        let glyf = transform_glyf(&glyphs, 0);
        let rebuilt = rebuild_glyf(&glyf).unwrap();
        assert_eq!(rebuilt.format, 0);
        assert_eq!(rebuilt.loca.len(), 2 * (glyphs.len() + 1));
        let mut back = tables.clone();
        for (tag, t) in &mut back {
            match &*tag {
                b"glyf" => *t = rebuilt.glyf.clone(),
                b"loca" => *t = rebuilt.loca.clone(),
                b"head" => t[50..52].copy_from_slice(&0u16.to_be_bytes()),
                b"maxp" => t[4..6].copy_from_slice(&(glyphs.len() as u16).to_be_bytes()),
                _ => {}
            }
        }
        assert_eq!(glyphs_of(&back), glyphs);
        // Bearings given for the first glyphs, left out for the others.
        // The flags, the advances, then the bearings given.
        let xmins = [5i16, -3, 9, 11];
        let mut ordered = vec![2u8];
        ordered.extend_from_slice(&500u16.to_be_bytes());
        ordered.extend_from_slice(&600u16.to_be_bytes());
        ordered.extend_from_slice(&1i16.to_be_bytes());
        ordered.extend_from_slice(&2i16.to_be_bytes());
        let hmtx = rebuild_hmtx(&ordered, 2, &xmins).unwrap();
        let mut want = Vec::new();
        for (adv, lsb) in [(500u16, 1i16), (600, 2)] {
            want.extend_from_slice(&adv.to_be_bytes());
            want.extend_from_slice(&lsb.to_be_bytes());
        }
        want.extend_from_slice(&9i16.to_be_bytes());
        want.extend_from_slice(&11i16.to_be_bytes());
        assert_eq!(hmtx, want);
        // Reserved bits, and more metrics than glyphs, are refused.
        assert!(rebuild_hmtx(&[4, 0, 0], 1, &xmins).is_none());
        assert!(rebuild_hmtx(&ordered, 5, &xmins).is_none());
    }

    #[test]
    fn every_point_form_comes_back() {
        let moves = [
            (0, 0),
            (0, 5),
            (0, -1279),
            (300, 0),
            (-1279, 0),
            (1, 1),
            (-64, 64),
            (64, -1),
            (65, 3),
            (-768, 768),
            (769, 1),
            (-4095, 4095),
            (4096, -2),
            (32767, -32768),
        ];
        for (k, &(dx, dy)) in moves.iter().enumerate() {
            for on in [true, false] {
                let (mut marks, mut coords) = (Vec::new(), Vec::new());
                put_triplet(&mut marks, &mut coords, on, dx, dy);
                let mut r = Reader::new(&coords);
                assert_eq!(triplet(marks[0], &mut r), Some((on, dx, dy)), "{k}");
                assert_eq!(r.at, coords.len(), "{k}: every byte read");
            }
        }
        // Numbers of the directory and of the streams.
        for v in [0u32, 1, 127, 128, 16383, 16384, u32::MAX] {
            let mut b = Vec::new();
            put_base128(&mut b, v);
            assert_eq!(Reader::new(&b).base128(), Some(v));
        }
        for v in [0u16, 252, 253, 505, 506, 758, 759, u16::MAX] {
            let mut b = Vec::new();
            put_u255(&mut b, v);
            assert_eq!(Reader::new(&b).u255(), Some(v));
        }
        // A leading zero, more than 32 bits, more than five bytes: refused.
        assert_eq!(Reader::new(&[0x80, 0x01]).base128(), None);
        assert_eq!(Reader::new(&[0x90, 0x80, 0x80, 0x80, 0x00]).base128(), None);
        assert_eq!(Reader::new(&[0x81; 6]).base128(), None);
    }

    /// A WOFF2 of a few tables of `BOLD`, not transformed.
    fn plain(tags: &[&[u8; 4]]) -> Stored {
        let tables = tables_of(BOLD);
        tags.iter()
            .map(|tag| {
                let t = table(&tables, tag).to_vec();
                (**tag, t.len(), t, false)
            })
            .collect()
    }

    #[test]
    fn a_woff2_that_lies_is_refused_and_never_read_past_its_ceilings() {
        let flavor = 0x0001_0000;
        let good = woff2_from(flavor, &plain(&[b"cmap", b"head", b"maxp"]));
        assert!(unpack(&good).is_some());
        // Every cut of a good file.
        for end in 0..good.len() {
            assert!(unpack(&good[..end]).is_none(), "cut at {end}");
        }
        // A collection.
        assert!(
            unpack(&woff2_from(
                u32::from_be_bytes(*b"ttcf"),
                &plain(&[b"cmap"])
            ))
            .is_none()
        );
        // No tables, or more than the ceiling.
        let mut none = good.clone();
        none[12..14].copy_from_slice(&0u16.to_be_bytes());
        assert!(unpack(&none).is_none());
        let mut many = good.clone();
        many[12..14].copy_from_slice(&((MAX_TABLES + 1) as u16).to_be_bytes());
        assert!(unpack(&many).is_none());
        // A table longer than a font may be.
        let mut huge = plain(&[b"cmap"]);
        huge[0].1 = MAX_FONT + 1;
        assert!(unpack(&woff2_from(flavor, &huge)).is_none());
        // A length that does not match the bytes: shorter, longer.
        for delta in [-1i64, 1] {
            let mut wrong = plain(&[b"cmap", b"head"]);
            wrong[1].1 = (wrong[1].1 as i64 + delta) as usize;
            assert!(unpack(&woff2_from(flavor, &wrong)).is_none(), "{delta}");
        }
        // A stream that unpacks to more than the directory declares (a
        // bomb): read up to the declared size and refused.
        let mut bomb = plain(&[b"cmap"]);
        bomb[0].2 = vec![0u8; 8 << 20];
        bomb[0].1 = 16;
        let packed = woff2_from(flavor, &bomb);
        assert!(packed.len() < 64 << 10);
        assert!(unpack(&packed).is_none());
        // The same table twice; a transform other tables do not have; a
        // transformed loca with bytes of its own; a transformed glyf without
        // its loca; a transformed hmtx without a transformed glyf.
        assert!(unpack(&woff2_from(flavor, &plain(&[b"cmap", b"cmap"]))).is_none());
        let mut odd = plain(&[b"cmap"]);
        odd[0].3 = true;
        assert!(unpack(&woff2_from(flavor, &odd)).is_none());
        let glyphs = glyphs_of(&tables_of(BOLD));
        let glyf = transform_glyf(&glyphs, 1);
        let mut loca_bytes = plain(&[b"head", b"maxp"]);
        loca_bytes.push((*b"glyf", 1, glyf.clone(), true));
        loca_bytes.push((*b"loca", 1, vec![0; 4], true));
        assert!(unpack(&woff2_from(flavor, &loca_bytes)).is_none());
        let mut alone = plain(&[b"head", b"maxp"]);
        alone.push((*b"glyf", 1, glyf, true));
        assert!(unpack(&woff2_from(flavor, &alone)).is_none());
        let mut hmtx = plain(&[b"head", b"hhea", b"hmtx", b"maxp"]);
        hmtx[2].3 = true;
        assert!(unpack(&woff2_from(flavor, &hmtx)).is_none());
        // Bytes past the end of the file for the stream.
        let mut short = good.clone();
        let total = u32_at(&short, 20) + 1;
        short[20..24].copy_from_slice(&total.to_be_bytes());
        assert!(unpack(&short).is_none());
    }

    #[test]
    fn a_damaged_woff2_or_glyf_is_refused_without_a_panic() {
        // Bytes changed all over a whole font, and all over its glyf as
        // transformed (after the Brotli stream, where a change reaches the
        // glyphs' own numbers).
        let w = woff2_of(BOLD);
        let glyphs = glyphs_of(&tables_of(BOLD));
        let glyf = transform_glyf(&glyphs, 1);
        let mut seed = 0x2545_F491_4F6C_DD1Du64;
        let mut next = || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed
        };
        for _ in 0..120 {
            let mut d = w.clone();
            for _ in 0..1 + next() % 4 {
                let at = (next() as usize) % d.len();
                d[at] ^= 1 << (next() % 8);
            }
            let _ = unpack(&d);
            let mut g = glyf.clone();
            for _ in 0..1 + next() % 4 {
                let at = (next() as usize) % g.len();
                g[at] = next() as u8;
            }
            let _ = rebuild_glyf(&g);
        }
        // A stream's size past the end of the glyf; a glyph with points
        // past what its streams hold; an empty glyph with a box.
        let mut g = glyf.clone();
        g[8..12].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(rebuild_glyf(&g).is_none());
        let few = transform_glyf(
            &[Glyph::Simple {
                ends: vec![2],
                points: vec![(true, 0, 0), (true, 10, 0), (false, 5, 9)],
                code: vec![],
                bbox: [0, 0, 10, 9],
                overlap: false,
            }],
            1,
        );
        assert!(rebuild_glyf(&few).is_some());
        // The flags stream cut short by one.
        let mut cut = few.clone();
        let flags = u32_at(&cut, 16);
        cut[16..20].copy_from_slice(&(flags - 1).to_be_bytes());
        assert!(rebuild_glyf(&cut).is_none());
        let mut boxed = transform_glyf(&[Glyph::Empty], 1);
        // The bitmap is the first byte of the bbox stream.
        let at = 36
            + (0..5)
                .map(|s| u32_at(&boxed, 8 + 4 * s) as usize)
                .sum::<usize>();
        boxed[at] = 0x80;
        assert!(rebuild_glyf(&boxed).is_none());
    }
}
