//! What a sound or video file says of itself: title, artist, album, year,
//! length and, for a video, the picture size.
//!
//! Formats: MP3 (ID3v2, ID3v1, MPEG frame headers), FLAC, Ogg Vorbis and
//! Opus, and MP4/M4A/MOV. Every file is treated as hostile: each read is at
//! a known offset with a fixed cap, every loop has a bound, a size from the
//! file is checked against what is left before it is used, and no allocation
//! grows past the caps below because of a number the file holds.

use std::io::{Read, Seek, SeekFrom};

/// What a sound (or video) file says of itself.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Media {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    /// The year of the recording (from TYER/TDRC/DATE/©day: the first 4 digits).
    pub year: Option<i64>,
    /// Seconds.
    pub duration: Option<f64>,
    /// Picture size of a video (MP4 tkhd of the first video track).
    pub width: Option<i64>,
    pub height: Option<i64>,
}

/// The most characters kept of a text field.
const MAX_STR: usize = 256;
/// The most bytes of a text value decoded (UTF-16 of 256 characters, with room).
const MAX_TEXT_BYTES: usize = 2048;
/// The most of an ID3v2 tag, or of a FLAC comment block, that is read.
const MAX_TAG: usize = 1 << 20;
/// How far past the tag the first MPEG frame is looked for.
const SYNC_SCAN: usize = 64 * 1024;
/// The most of an Ogg file read for its header packets.
const OGG_HEAD: usize = 256 * 1024;
/// How much of the end of an Ogg file is searched for the last page.
const OGG_TAIL: u64 = 64 * 1024;
/// The most FLAC metadata blocks looked at.
const FLAC_BLOCKS: usize = 64;
/// The most comments taken from a Vorbis comment list.
const MAX_COMMENTS: u32 = 10_000;
/// How deep MP4 boxes are followed, and how many are looked at in all.
const BOX_DEPTH: u32 = 8;
const BOX_COUNT: usize = 10_000;

/// Reads `file` (of `len` bytes), choosing the format by its first bytes.
pub fn read<R: Read + Seek>(file: &mut R, len: u64) -> Media {
    let mut m = Media::default();
    let head = read_at(file, 0, 12);
    if head.starts_with(b"ID3") {
        let end = id3v2(file, &mut m).unwrap_or(0);
        // Some FLAC files carry an ID3v2 tag before "fLaC".
        if read_at(file, end, 4) == b"fLaC" {
            flac(file, end, len, &mut m);
        } else {
            mp3(file, end, len, &mut m);
        }
    } else if head.starts_with(b"fLaC") {
        flac(file, 0, len, &mut m);
    } else if head.starts_with(b"OggS") {
        ogg(file, len, &mut m);
    } else if head.len() >= 8 && is_mp4_start(&head[4..8]) {
        mp4(file, len, &mut m);
    } else if head.len() >= 4 && frame_header(&head[..4]).is_some() {
        mp3(file, 0, len, &mut m);
    }
    m
}

/// Box types an MP4 or QuickTime file begins with.
fn is_mp4_start(kind: &[u8]) -> bool {
    matches!(
        kind,
        b"ftyp" | b"moov" | b"mdat" | b"free" | b"wide" | b"skip"
    )
}

/// At most `n` bytes from `off`; fewer at the end of the file or on an error.
fn read_at<R: Read + Seek>(f: &mut R, off: u64, n: usize) -> Vec<u8> {
    let mut buf = Vec::new();
    if f.seek(SeekFrom::Start(off)).is_err() {
        return buf;
    }
    let _ = (&mut *f).take(n as u64).read_to_end(&mut buf);
    buf
}

fn bytes<const N: usize>(b: &[u8], i: usize) -> Option<[u8; N]> {
    b.get(i..i.checked_add(N)?)?.try_into().ok()
}

fn be16(b: &[u8], i: usize) -> Option<u16> {
    bytes(b, i).map(u16::from_be_bytes)
}

fn be32(b: &[u8], i: usize) -> Option<u32> {
    bytes(b, i).map(u32::from_be_bytes)
}

fn be64(b: &[u8], i: usize) -> Option<u64> {
    bytes(b, i).map(u64::from_be_bytes)
}

fn le16(b: &[u8], i: usize) -> Option<u16> {
    bytes(b, i).map(u16::from_le_bytes)
}

fn le32(b: &[u8], i: usize) -> Option<u32> {
    bytes(b, i).map(u32::from_le_bytes)
}

fn le64(b: &[u8], i: usize) -> Option<u64> {
    bytes(b, i).map(u64::from_le_bytes)
}

/// Sets `slot` only if it is empty: the first value found wins.
fn fill<T>(slot: &mut Option<T>, value: Option<T>) {
    if slot.is_none() {
        *slot = value;
    }
}

/// A length in seconds, only if it is a positive finite number.
fn seconds(x: f64) -> Option<f64> {
    (x.is_finite() && x > 0.0).then_some(x)
}

/// A text value made fit to show: NUL-separated values joined with "; ",
/// control characters and byte order marks dropped, cut at `MAX_STR`.
fn clean(s: &str) -> Option<String> {
    let mut out = String::new();
    let mut count = 0;
    for part in s.split('\0') {
        let part: String = part
            .chars()
            .filter(|c| !c.is_control() && *c != '\u{FEFF}')
            .collect();
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if !out.is_empty() {
            out.push_str("; ");
            count += 2;
        }
        for c in part.chars() {
            if count >= MAX_STR {
                break;
            }
            out.push(c);
            count += 1;
        }
        if count >= MAX_STR {
            break;
        }
    }
    let out = out.trim();
    (!out.is_empty()).then(|| out.to_string())
}

/// The first 4 digits in a row, as a year.
fn year(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    b.windows(4)
        .find(|w| w.iter().all(u8::is_ascii_digit))
        .and_then(|w| std::str::from_utf8(w).ok()?.parse().ok())
}

fn latin1(b: &[u8]) -> String {
    b.iter().map(|&c| char::from(c)).collect()
}

fn utf16(b: &[u8], big_endian: bool) -> String {
    let units = b.as_chunks::<2>().0.iter().map(|&c| {
        if big_endian {
            u16::from_be_bytes(c)
        } else {
            u16::from_le_bytes(c)
        }
    });
    char::decode_utf16(units)
        .map(|r| r.unwrap_or('\u{FFFD}'))
        .collect()
}

// ---------------------------------------------------------------- ID3 / MP3

/// A 28-bit size kept in 4 bytes of 7 bits; `None` if a byte has its top bit.
fn syncsafe(b: &[u8], i: usize) -> Option<u32> {
    let s: [u8; 4] = bytes(b, i)?;
    if s.iter().any(|&x| x & 0x80 != 0) {
        return None;
    }
    Some(s.iter().fold(0u32, |acc, &x| (acc << 7) | u32::from(x)))
}

/// Undoes ID3 unsynchronisation: 0xFF 0x00 becomes 0xFF.
fn deunsync(b: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(b.len());
    let mut prev = 0u8;
    for &x in b {
        if !(prev == 0xFF && x == 0x00) {
            out.push(x);
        }
        prev = x;
    }
    out
}

/// The text of an ID3v2 text frame: an encoding byte, then the text.
fn id3_text(data: &[u8]) -> Option<String> {
    let (&enc, rest) = data.split_first()?;
    let rest = &rest[..rest.len().min(MAX_TEXT_BYTES)];
    let s = match enc {
        0 => latin1(rest),
        1 => match rest {
            [0xFE, 0xFF, tail @ ..] => utf16(tail, true),
            [0xFF, 0xFE, tail @ ..] => utf16(tail, false),
            _ => utf16(rest, false),
        },
        2 => utf16(rest, true),
        3 => String::from_utf8_lossy(rest).into_owned(),
        _ => return None,
    };
    clean(&s)
}

/// Reads the ID3v2 tag at the start into `m`; gives the offset after it.
fn id3v2<R: Read + Seek>(f: &mut R, m: &mut Media) -> Option<u64> {
    let h = read_at(f, 0, 10);
    if h.len() < 10 || &h[..3] != b"ID3" {
        return None;
    }
    let ver = h[3];
    let flags = h[5];
    if !(2..=4).contains(&ver) || h[4] == 0xFF {
        return None;
    }
    let size = syncsafe(&h, 6)?;
    let mut end = 10 + u64::from(size);
    if ver == 4 && flags & 0x10 != 0 {
        end += 10; // footer
    }
    // In v2.2 this flag means compression, which no one defined: no frames.
    if ver == 2 && flags & 0x40 != 0 {
        return Some(end);
    }
    let body = read_at(f, 10, (size as usize).min(MAX_TAG));
    let unsync = flags & 0x80 != 0;
    let body = if unsync && ver < 4 {
        deunsync(&body)
    } else {
        body
    };
    let mut pos = 0usize;
    if flags & 0x40 != 0 {
        // Extended header: v2.3 size leaves itself out, v2.4 counts itself.
        let skip = if ver == 3 {
            be32(&body, 0).and_then(|n| (n as usize).checked_add(4))
        } else {
            syncsafe(&body, 0).map(|n| n as usize)
        };
        match skip {
            Some(n) if n <= body.len() => pos = n,
            _ => return Some(end),
        }
    }
    id3_frames(&body, pos, ver, unsync, m);
    Some(end)
}

fn id3_frames(body: &[u8], mut pos: usize, ver: u8, unsync: bool, m: &mut Media) {
    let (hdr, idlen) = if ver == 2 { (6, 3) } else { (10, 4) };
    // Each turn moves `pos` forward by at least `hdr`, so this ends.
    while pos + hdr <= body.len() {
        let id = &body[pos..pos + idlen];
        if id[0] == 0 {
            break; // padding
        }
        let size = match ver {
            2 => bytes::<3>(body, pos + 3).map(|b| u32::from_be_bytes([0, b[0], b[1], b[2]])),
            3 => be32(body, pos + 4),
            // Some v2.4 writers put plain sizes; take those when not syncsafe.
            _ => syncsafe(body, pos + 4).or_else(|| be32(body, pos + 4)),
        };
        let Some(size) = size else { break };
        let fflags = if ver >= 3 {
            be16(body, pos + 8).unwrap_or(0)
        } else {
            0
        };
        let start = pos + hdr;
        let Some(stop) = start.checked_add(size as usize) else {
            break;
        };
        if stop > body.len() {
            break;
        }
        let raw = &body[start..stop];
        pos = stop;
        let kind = match id {
            b"TIT2" | b"TT2" => 0,
            b"TPE1" | b"TP1" => 1,
            b"TALB" | b"TAL" => 2,
            b"TYER" | b"TDRC" | b"TYE" => 3,
            _ => continue,
        };
        let data = match id3_frame_data(raw, ver, fflags, unsync) {
            Some(d) => d,
            None => continue,
        };
        let text = id3_text(&data);
        match kind {
            0 => fill(&mut m.title, text),
            1 => fill(&mut m.artist, text),
            2 => fill(&mut m.album, text),
            _ => fill(&mut m.year, text.as_deref().and_then(year)),
        }
    }
}

/// The content of a frame after its flags are applied; `None` if it is
/// compressed or encrypted, which this does not undo.
fn id3_frame_data(raw: &[u8], ver: u8, fflags: u16, unsync: bool) -> Option<Vec<u8>> {
    let low = fflags & 0xFF;
    match ver {
        3 => {
            if low & 0xC0 != 0 {
                return None;
            }
            let skip = if low & 0x20 != 0 { 1 } else { 0 };
            raw.get(skip..).map(<[u8]>::to_vec)
        }
        4 => {
            if low & 0x0C != 0 {
                return None;
            }
            let mut skip = 0;
            if low & 0x40 != 0 {
                skip += 1; // group byte
            }
            if low & 0x01 != 0 {
                skip += 4; // data length indicator
            }
            let rest = raw.get(skip..)?;
            Some(if unsync || low & 0x02 != 0 {
                deunsync(rest)
            } else {
                rest.to_vec()
            })
        }
        _ => Some(raw.to_vec()),
    }
}

/// Reads an ID3v1 tag in the last 128 bytes into the empty fields of `m`;
/// says whether there is one.
fn id3v1<R: Read + Seek>(f: &mut R, len: u64, m: &mut Media) -> bool {
    if len < 128 {
        return false;
    }
    let t = read_at(f, len - 128, 128);
    if t.len() < 128 || &t[..3] != b"TAG" {
        return false;
    }
    let field = |b: &[u8]| {
        let b = b.split(|&c| c == 0).next().unwrap_or(&[]);
        clean(&latin1(b))
    };
    fill(&mut m.title, field(&t[3..33]));
    fill(&mut m.artist, field(&t[33..63]));
    fill(&mut m.album, field(&t[63..93]));
    fill(&mut m.year, field(&t[93..97]).as_deref().and_then(year));
    true
}

/// An MPEG audio frame header.
#[derive(Debug, Clone, Copy)]
struct Frame {
    mpeg1: bool,
    layer: u8,
    mono: bool,
    /// Bits per second.
    bitrate: u32,
    sample_rate: u32,
    samples: u32,
    size: usize,
}

fn frame_header(h: &[u8]) -> Option<Frame> {
    let [b0, b1, b2, b3]: [u8; 4] = bytes(h, 0)?;
    if b0 != 0xFF || b1 & 0xE0 != 0xE0 {
        return None;
    }
    // 0 = MPEG 2.5, 2 = MPEG 2, 3 = MPEG 1.
    let version = (b1 >> 3) & 3;
    let layer = match (b1 >> 1) & 3 {
        1 => 3,
        2 => 2,
        3 => 1,
        _ => return None,
    };
    if version == 1 {
        return None;
    }
    let mpeg1 = version == 3;
    let bi = usize::from(b2 >> 4);
    let si = usize::from((b2 >> 2) & 3);
    if bi == 0 || bi == 15 || si == 3 {
        return None;
    }
    const V1L1: [u32; 15] = [
        0, 32, 64, 96, 128, 160, 192, 224, 256, 288, 320, 352, 384, 416, 448,
    ];
    const V1L2: [u32; 15] = [
        0, 32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384,
    ];
    const V1L3: [u32; 15] = [
        0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
    ];
    const V2L1: [u32; 15] = [
        0, 32, 48, 56, 64, 80, 96, 112, 128, 144, 160, 176, 192, 224, 256,
    ];
    const V2L23: [u32; 15] = [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160];
    let kbps = match (mpeg1, layer) {
        (true, 1) => V1L1[bi],
        (true, 2) => V1L2[bi],
        (true, _) => V1L3[bi],
        (false, 1) => V2L1[bi],
        (false, _) => V2L23[bi],
    };
    let base = [44100, 48000, 32000][si];
    let sample_rate = match version {
        3 => base,
        2 => base / 2,
        _ => base / 4,
    };
    let samples = match (layer, mpeg1) {
        (1, _) => 384,
        (2, _) | (3, true) => 1152,
        _ => 576,
    };
    let bitrate = kbps * 1000;
    let pad = u32::from((b2 >> 1) & 1);
    let size = if layer == 1 {
        (12 * bitrate / sample_rate + pad) * 4
    } else {
        samples / 8 * bitrate / sample_rate + pad
    };
    Some(Frame {
        mpeg1,
        layer,
        mono: b3 >> 6 == 3,
        bitrate,
        sample_rate,
        samples,
        size: size as usize,
    })
}

/// Fills `m` from an MP3 whose audio starts at `start`: ID3v1 for empty
/// fields, and the length from the first frame.
fn mp3<R: Read + Seek>(f: &mut R, start: u64, len: u64, m: &mut Media) {
    let end = if id3v1(f, len, m) { len - 128 } else { len };
    fill(&mut m.duration, mp3_duration(f, start, end));
}

fn mp3_duration<R: Read + Seek>(f: &mut R, start: u64, end: u64) -> Option<f64> {
    if start >= end {
        return None;
    }
    // Room past the scan for a whole first frame (at most 2,881 bytes).
    let buf = read_at(f, start, SYNC_SCAN + 4096);
    let last = buf.len().checked_sub(4)?.min(SYNC_SCAN);
    let (at, fr) = (0..=last).find_map(|i| {
        let fr = frame_header(&buf[i..])?;
        // The next frame must look right too, when it is within the buffer.
        let next = i + fr.size;
        if next + 4 <= buf.len() && frame_header(&buf[next..]).is_none() {
            return None;
        }
        Some((i, fr))
    })?;
    if let Some(frames) = vbr_frames(&buf, at, &fr).filter(|&n| n > 0) {
        return seconds(f64::from(frames) * f64::from(fr.samples) / f64::from(fr.sample_rate));
    }
    let audio = end.saturating_sub(start + at as u64);
    seconds(audio as f64 * 8.0 / f64::from(fr.bitrate))
}

/// The frame count of a Xing/Info or VBRI header in the frame at `at`.
fn vbr_frames(buf: &[u8], at: usize, fr: &Frame) -> Option<u32> {
    let side = match (fr.mpeg1, fr.mono) {
        (true, false) => 32,
        (true, true) | (false, false) => 17,
        (false, true) => 9,
    };
    let x = at + 4 + side;
    let tag = buf.get(x..x + 4);
    if fr.layer == 3 && (tag == Some(&b"Xing"[..]) || tag == Some(&b"Info"[..])) {
        let flags = be32(buf, x + 4)?;
        return if flags & 1 != 0 {
            be32(buf, x + 8)
        } else {
            None
        };
    }
    let v = at + 4 + 32;
    if buf.get(v..v + 4) == Some(&b"VBRI"[..]) {
        return be32(buf, v + 14);
    }
    None
}

// --------------------------------------------------------------------- FLAC

/// Fills `m` from a FLAC stream whose "fLaC" is at `base`.
fn flac<R: Read + Seek>(f: &mut R, base: u64, len: u64, m: &mut Media) {
    let mut pos = base + 4;
    for _ in 0..FLAC_BLOCKS {
        let h = read_at(f, pos, 4);
        if h.len() < 4 {
            break;
        }
        let last = h[0] & 0x80 != 0;
        let kind = h[0] & 0x7F;
        let size = u32::from_be_bytes([0, h[1], h[2], h[3]]);
        let body = pos + 4;
        if body + u64::from(size) > len || kind == 127 {
            break;
        }
        match kind {
            0 if size >= 18 => {
                let s = read_at(f, body, 18);
                if s.len() == 18 {
                    let rate =
                        (u32::from(s[10]) << 12) | (u32::from(s[11]) << 4) | u32::from(s[12] >> 4);
                    let total = (u64::from(s[13] & 0x0F) << 32)
                        | u64::from(u32::from_be_bytes([s[14], s[15], s[16], s[17]]));
                    if rate > 0 && total > 0 {
                        fill(&mut m.duration, seconds(total as f64 / f64::from(rate)));
                    }
                }
            }
            4 => {
                let c = read_at(f, body, (size as usize).min(MAX_TAG));
                vorbis_comments(&c, m);
            }
            _ => {}
        }
        pos = body + u64::from(size);
        if last {
            break;
        }
    }
}

/// Reads a Vorbis comment list (vendor, count, then `KEY=value` entries).
fn vorbis_comments(b: &[u8], m: &mut Media) {
    let _ = vorbis_comments_inner(b, m);
}

fn vorbis_comments_inner(b: &[u8], m: &mut Media) -> Option<()> {
    let vendor = le32(b, 0)? as usize;
    let mut pos = vendor.checked_add(4)?;
    let count = le32(b, pos)?;
    pos += 4;
    for _ in 0..count.min(MAX_COMMENTS) {
        let n = le32(b, pos)? as usize;
        pos += 4;
        let end = pos.checked_add(n)?;
        let entry = b.get(pos..end)?;
        pos = end;
        let Some(eq) = entry.iter().position(|&c| c == b'=') else {
            continue;
        };
        let key = &entry[..eq];
        let value = &entry[eq + 1..];
        let value = String::from_utf8_lossy(&value[..value.len().min(MAX_TEXT_BYTES)]);
        if key.eq_ignore_ascii_case(b"TITLE") {
            fill(&mut m.title, clean(&value));
        } else if key.eq_ignore_ascii_case(b"ARTIST") {
            fill(&mut m.artist, clean(&value));
        } else if key.eq_ignore_ascii_case(b"ALBUM") {
            fill(&mut m.album, clean(&value));
        } else if key.eq_ignore_ascii_case(b"DATE") {
            fill(&mut m.year, year(&value));
        }
    }
    Some(())
}

// ---------------------------------------------------------------------- Ogg

/// The first `want` packets of the first logical stream in `buf`, with its
/// serial number. A packet cut by the end of `buf` is given as far as it goes.
fn ogg_packets(buf: &[u8], want: usize) -> (Option<u32>, Vec<Vec<u8>>) {
    let mut serial = None;
    let mut packets = Vec::new();
    let mut cur = Vec::new();
    let mut pos = 0usize;
    // Each page moves `pos` forward by at least 27 bytes.
    'pages: while packets.len() < want && pos + 27 <= buf.len() {
        if &buf[pos..pos + 4] != b"OggS" || buf[pos + 4] != 0 {
            break;
        }
        let Some(page_serial) = le32(buf, pos + 14) else {
            break;
        };
        let nseg = usize::from(buf[pos + 26]);
        let Some(table) = buf.get(pos + 27..pos + 27 + nseg) else {
            break;
        };
        let mut data = pos + 27 + nseg;
        let page_end = data + table.iter().map(|&x| usize::from(x)).sum::<usize>();
        if page_serial == *serial.get_or_insert(page_serial) {
            for &lace in table {
                let lace = usize::from(lace);
                let seg = &buf[data.min(buf.len())..(data + lace).min(buf.len())];
                cur.extend_from_slice(seg);
                if seg.len() < lace {
                    break 'pages;
                }
                data += lace;
                if lace < 255 {
                    packets.push(std::mem::take(&mut cur));
                    if packets.len() >= want {
                        break 'pages;
                    }
                }
            }
        }
        pos = page_end;
    }
    if packets.len() < want && !cur.is_empty() {
        packets.push(cur);
    }
    (serial, packets)
}

/// The granule position of the last page of stream `serial` in the last
/// `OGG_TAIL` bytes.
fn ogg_last_granule<R: Read + Seek>(f: &mut R, len: u64, serial: u32) -> Option<u64> {
    let start = len.saturating_sub(OGG_TAIL);
    let tail = read_at(f, start, OGG_TAIL as usize);
    let top = tail.len().checked_sub(27)?;
    (0..=top).rev().find_map(|p| {
        if &tail[p..p + 4] != b"OggS" || tail[p + 4] != 0 {
            return None;
        }
        let g = le64(&tail, p + 6)?;
        // -1 means no packet ends on this page; other negatives are invalid.
        if (g as i64) < 0 || le32(&tail, p + 14)? != serial {
            return None;
        }
        Some(g)
    })
}

fn ogg<R: Read + Seek>(f: &mut R, len: u64, m: &mut Media) {
    let head = read_at(f, 0, OGG_HEAD);
    let (serial, packets) = ogg_packets(&head, 2);
    let (Some(serial), Some(first)) = (serial, packets.first()) else {
        return;
    };
    let second = packets.get(1);
    // (samples per second, samples to drop at the start)
    let clock = if first.starts_with(b"\x01vorbis") {
        if let Some(c) = second.filter(|p| p.starts_with(b"\x03vorbis")) {
            vorbis_comments(&c[7..], m);
        }
        le32(first, 12).map(|r| (u64::from(r), 0))
    } else if first.starts_with(b"OpusHead") {
        if let Some(c) = second.filter(|p| p.starts_with(b"OpusTags")) {
            vorbis_comments(&c[8..], m);
        }
        le16(first, 10).map(|p| (48_000, u64::from(p)))
    } else {
        None
    };
    let Some((rate, skip)) = clock.filter(|c| c.0 > 0) else {
        return;
    };
    if let Some(g) = ogg_last_granule(f, len, serial) {
        fill(
            &mut m.duration,
            seconds(g.saturating_sub(skip) as f64 / rate as f64),
        );
    }
}

// ---------------------------------------------------------------------- MP4

/// A box: its type, and where its content starts and ends.
struct Bx {
    kind: [u8; 4],
    start: u64,
    end: u64,
}

/// Lists boxes, counting them all against `BOX_COUNT`.
struct Boxes<'a, R> {
    f: &'a mut R,
    count: usize,
}

impl<R: Read + Seek> Boxes<'_, R> {
    /// The boxes in `start..end`. A box that claims more than is left is cut
    /// at `end`; a size smaller than its header stops the list.
    fn children(&mut self, start: u64, end: u64, depth: u32) -> Vec<Bx> {
        let mut out = Vec::new();
        if depth > BOX_DEPTH {
            return out;
        }
        let mut pos = start;
        while pos.checked_add(8).is_some_and(|p| p <= end) && self.count < BOX_COUNT {
            self.count += 1;
            let h = read_at(self.f, pos, 16);
            let (Some(size32), Some(kind)) = (be32(&h, 0), bytes::<4>(&h, 4)) else {
                break;
            };
            let (hdr, size) = match size32 {
                0 => (8, end - pos),
                1 => match be64(&h, 8) {
                    Some(n) => (16, n),
                    None => break,
                },
                n => (8, u64::from(n)),
            };
            if size < hdr {
                break;
            }
            let box_end = pos.saturating_add(size).min(end);
            let body = pos + hdr;
            if body > box_end {
                break;
            }
            out.push(Bx {
                kind,
                start: body,
                end: box_end,
            });
            pos = box_end;
        }
        out
    }

    fn body(&mut self, b: &Bx, n: usize) -> Vec<u8> {
        let n = n.min(usize::try_from(b.end - b.start).unwrap_or(usize::MAX));
        read_at(self.f, b.start, n)
    }
}

fn mp4<R: Read + Seek>(f: &mut R, len: u64, m: &mut Media) {
    let mut w = Boxes { f, count: 0 };
    let top = w.children(0, len, 0);
    if let Some(moov) = top.iter().find(|b| &b.kind == b"moov") {
        mp4_moov(&mut w, moov, m);
    }
}

fn mp4_moov<R: Read + Seek>(w: &mut Boxes<'_, R>, moov: &Bx, m: &mut Media) {
    for b in w.children(moov.start, moov.end, 1) {
        match &b.kind {
            b"mvhd" => {
                let h = w.body(&b, 32);
                let (scale, dur) = if h.first() == Some(&1) {
                    (be32(&h, 20), be64(&h, 24))
                } else {
                    (be32(&h, 12), be32(&h, 16).map(u64::from))
                };
                if let (Some(scale), Some(dur)) = (scale, dur) {
                    // All ones means the length is not known.
                    if scale > 0 && dur != u64::MAX && dur != u64::from(u32::MAX) {
                        fill(&mut m.duration, seconds(dur as f64 / f64::from(scale)));
                    }
                }
            }
            b"trak" => mp4_trak(w, &b, m),
            b"udta" => {
                for u in w.children(b.start, b.end, 2) {
                    if &u.kind == b"meta" {
                        mp4_meta(w, &u, 3, m);
                    }
                }
            }
            b"meta" => mp4_meta(w, &b, 2, m),
            _ => {}
        }
    }
}

fn mp4_trak<R: Read + Seek>(w: &mut Boxes<'_, R>, trak: &Bx, m: &mut Media) {
    if m.width.is_some() {
        return;
    }
    let mut size = None;
    let mut video = false;
    for b in w.children(trak.start, trak.end, 2) {
        match &b.kind {
            b"tkhd" => {
                let h = w.body(&b, 96);
                let at = if h.first() == Some(&1) { 88 } else { 76 };
                if let (Some(wd), Some(ht)) = (be32(&h, at), be32(&h, at + 4)) {
                    size = Some((i64::from(wd >> 16), i64::from(ht >> 16)));
                }
            }
            b"mdia" => {
                for c in w.children(b.start, b.end, 3) {
                    if &c.kind == b"hdlr" {
                        video |= w.body(&c, 12).get(8..12) == Some(&b"vide"[..]);
                    }
                }
            }
            _ => {}
        }
    }
    if let (true, Some((wd, ht))) = (video, size)
        && wd > 0
        && ht > 0
    {
        m.width = Some(wd);
        m.height = Some(ht);
    }
}

fn mp4_meta<R: Read + Seek>(w: &mut Boxes<'_, R>, meta: &Bx, depth: u32, m: &mut Media) {
    // ISO meta is a full box (4 bytes of version and flags); QuickTime's is
    // not, and its first child's type then sits at offset 4.
    let peek = read_at(w.f, meta.start + 4, 4);
    let start = if peek == b"hdlr" || peek == b"ilst" {
        meta.start
    } else {
        meta.start + 4
    };
    if start > meta.end {
        return;
    }
    for b in w.children(start, meta.end, depth + 1) {
        if &b.kind != b"ilst" {
            continue;
        }
        for item in w.children(b.start, b.end, depth + 2) {
            let kind = match &item.kind {
                b"\xA9nam" => 0,
                b"\xA9ART" => 1,
                b"\xA9alb" => 2,
                b"\xA9day" => 3,
                _ => continue,
            };
            let Some(data) = w
                .children(item.start, item.end, depth + 3)
                .into_iter()
                .find(|d| &d.kind == b"data")
            else {
                continue;
            };
            let d = w.body(&data, 8 + MAX_TEXT_BYTES);
            // Type 1 is UTF-8; the top byte of the type word is a version.
            if be32(&d, 0).map(|t| t & 0x00FF_FFFF) != Some(1) {
                continue;
            }
            let text = d.get(8..).map(String::from_utf8_lossy);
            let text = text.as_deref().and_then(clean);
            match kind {
                0 => fill(&mut m.title, text),
                1 => fill(&mut m.artist, text),
                2 => fill(&mut m.album, text),
                _ => fill(&mut m.year, text.as_deref().and_then(year)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    fn run(b: &[u8]) -> Media {
        read(&mut Cursor::new(b), b.len() as u64)
    }

    fn close(a: Option<f64>, b: f64) -> bool {
        a.is_some_and(|a| (a - b).abs() < 0.01)
    }

    // ---- ID3 / MP3 builders

    fn ss(n: u32) -> [u8; 4] {
        [
            ((n >> 21) & 0x7F) as u8,
            ((n >> 14) & 0x7F) as u8,
            ((n >> 7) & 0x7F) as u8,
            (n & 0x7F) as u8,
        ]
    }

    fn id3(ver: u8, frames: &[(&[u8; 4], Vec<u8>)]) -> Vec<u8> {
        let mut body = Vec::new();
        for (id, data) in frames {
            body.extend_from_slice(*id);
            let n = data.len() as u32;
            if ver == 4 {
                body.extend_from_slice(&ss(n));
            } else {
                body.extend_from_slice(&n.to_be_bytes());
            }
            body.extend_from_slice(&[0, 0]);
            body.extend_from_slice(data);
        }
        body.extend_from_slice(&[0; 16]); // padding
        let mut out = b"ID3".to_vec();
        out.extend_from_slice(&[ver, 0, 0]);
        out.extend_from_slice(&ss(body.len() as u32));
        out.extend_from_slice(&body);
        out
    }

    fn utf16le_bom(s: &str) -> Vec<u8> {
        let mut v = vec![1, 0xFF, 0xFE];
        for u in s.encode_utf16() {
            v.extend_from_slice(&u.to_le_bytes());
        }
        v.extend_from_slice(&[0, 0]);
        v
    }

    fn utf8(s: &str) -> Vec<u8> {
        let mut v = vec![3];
        v.extend_from_slice(s.as_bytes());
        v
    }

    /// MPEG-1 Layer III, 128 kbit/s, 44.1 kHz, stereo: 417 bytes a frame.
    const HDR: [u8; 4] = [0xFF, 0xFB, 0x90, 0x00];

    fn frames(n: usize) -> Vec<u8> {
        let mut v = Vec::new();
        for _ in 0..n {
            let mut fr = vec![0u8; 417];
            fr[..4].copy_from_slice(&HDR);
            v.extend_from_slice(&fr);
        }
        v
    }

    fn xing_frame(count: u32) -> Vec<u8> {
        let mut fr = vec![0u8; 417];
        fr[..4].copy_from_slice(&HDR);
        fr[36..40].copy_from_slice(b"Xing");
        fr[40..44].copy_from_slice(&1u32.to_be_bytes());
        fr[44..48].copy_from_slice(&count.to_be_bytes());
        fr
    }

    fn id3v1_tag(title: &str, artist: &str, album: &str, year: &str) -> Vec<u8> {
        let mut t = vec![0u8; 128];
        t[..3].copy_from_slice(b"TAG");
        let mut put = |at: usize, s: &str, n: usize| {
            let b = s.as_bytes();
            t[at..at + b.len().min(n)].copy_from_slice(&b[..b.len().min(n)]);
        };
        put(3, title, 30);
        put(33, artist, 30);
        put(63, album, 30);
        put(93, year, 4);
        t
    }

    #[test]
    fn id3v23_utf16_and_xing() {
        let mut f = id3(
            3,
            &[
                (b"TIT2", utf16le_bom("Título")),
                (b"TPE1", utf16le_bom("Artista")),
                (b"TALB", vec![0, b'A', b'l', b'b', 0]),
                (b"TYER", vec![0, b'1', b'9', b'9', b'7']),
            ],
        );
        f.extend_from_slice(&xing_frame(1000));
        f.extend_from_slice(&frames(3));
        let m = run(&f);
        assert_eq!(m.title.as_deref(), Some("Título"));
        assert_eq!(m.artist.as_deref(), Some("Artista"));
        assert_eq!(m.album.as_deref(), Some("Alb"));
        assert_eq!(m.year, Some(1997));
        assert!(
            close(m.duration, 1000.0 * 1152.0 / 44100.0),
            "{:?}",
            m.duration
        );
    }

    #[test]
    fn id3v24_utf8_utf16be_and_cbr() {
        let mut be = vec![2];
        for u in "Álbum".encode_utf16() {
            be.extend_from_slice(&u.to_be_bytes());
        }
        let mut f = id3(
            4,
            &[
                (b"TIT2", utf8("Canção")),
                (b"TPE1", utf8("Um\0Dois")),
                (b"TALB", be),
                (b"TDRC", utf8("2004-05-06")),
            ],
        );
        let tag = f.len();
        f.extend_from_slice(&frames(100));
        let m = run(&f);
        assert_eq!(m.title.as_deref(), Some("Canção"));
        assert_eq!(m.artist.as_deref(), Some("Um; Dois"));
        assert_eq!(m.album.as_deref(), Some("Álbum"));
        assert_eq!(m.year, Some(2004));
        let want = ((f.len() - tag) * 8) as f64 / 128_000.0;
        assert!(close(m.duration, want), "{:?} {want}", m.duration);
    }

    #[test]
    fn id3v22_frames() {
        let mut body = Vec::new();
        for (id, text) in [(b"TT2", "Old"), (b"TP1", "Band"), (b"TYE", "1988")] {
            body.extend_from_slice(id);
            let n = (text.len() + 1) as u32;
            body.extend_from_slice(&n.to_be_bytes()[1..]);
            body.push(0);
            body.extend_from_slice(text.as_bytes());
        }
        let mut f = b"ID3\x02\x00\x00".to_vec();
        f.extend_from_slice(&ss(body.len() as u32));
        f.extend_from_slice(&body);
        f.extend_from_slice(&frames(10));
        let m = run(&f);
        assert_eq!(m.title.as_deref(), Some("Old"));
        assert_eq!(m.artist.as_deref(), Some("Band"));
        assert_eq!(m.year, Some(1988));
        assert!(m.duration.is_some());
    }

    #[test]
    fn id3v1_fills_empty_fields() {
        let mut f = id3(3, &[(b"TIT2", utf8("From v2"))]);
        let tag = f.len();
        f.extend_from_slice(&frames(50));
        f.extend_from_slice(&id3v1_tag("From v1", "Singer", "Record", "1979"));
        let m = run(&f);
        assert_eq!(m.title.as_deref(), Some("From v2"));
        assert_eq!(m.artist.as_deref(), Some("Singer"));
        assert_eq!(m.album.as_deref(), Some("Record"));
        assert_eq!(m.year, Some(1979));
        // The 128 bytes of the ID3v1 tag are not audio.
        let want = ((f.len() - tag - 128) * 8) as f64 / 128_000.0;
        assert!(close(m.duration, want));
    }

    #[test]
    fn bare_mp3_with_only_id3v1() {
        let mut f = frames(20);
        f.extend_from_slice(&id3v1_tag("T", "A", "", "x"));
        let m = run(&f);
        assert_eq!(m.title.as_deref(), Some("T"));
        assert_eq!(m.album, None);
        assert_eq!(m.year, None);
        assert!(close(m.duration, (20.0 * 417.0 * 8.0) / 128_000.0));
    }

    #[test]
    fn id3_sizes_past_the_end() {
        // Tag size far beyond the file, frame size beyond the tag.
        let mut f = b"ID3\x03\x00\x00\x7F\x7F\x7F\x7F".to_vec();
        f.extend_from_slice(b"TIT2\xFF\xFF\xFF\xFF\x00\x00\x03abc");
        assert_eq!(run(&f).title, None);
        // A size byte with its top bit set is not syncsafe: no tag.
        let f = b"ID3\x04\x00\x00\x80\x00\x00\x00".to_vec();
        assert_eq!(run(&f), Media::default());
        // Extended header longer than the tag.
        let mut f = b"ID3\x03\x00\x40\x00\x00\x00\x10".to_vec();
        f.extend_from_slice(&[0x7F, 0xFF, 0xFF, 0xFF]);
        f.extend_from_slice(&[0; 12]);
        assert_eq!(run(&f).title, None);
    }

    #[test]
    fn unsynchronised_v23_tag() {
        // Latin-1 "x\u{FF}y", with the 0x00 that unsynchronisation adds.
        let data = [0u8, b'x', 0xFF, 0x00, b'y'];
        let mut body = b"TIT2".to_vec();
        body.extend_from_slice(&4u32.to_be_bytes());
        body.extend_from_slice(&[0, 0]);
        body.extend_from_slice(&data);
        let mut f = b"ID3\x03\x00\x80".to_vec();
        f.extend_from_slice(&ss(body.len() as u32));
        f.extend_from_slice(&body);
        assert_eq!(run(&f).title.as_deref(), Some("x\u{FF}y"));
    }

    #[test]
    fn long_text_is_cut() {
        let long = "x".repeat(5000);
        let f = id3(3, &[(b"TIT2", utf8(&long))]);
        assert_eq!(run(&f).title.map(|t| t.chars().count()), Some(MAX_STR));
    }

    // ---- FLAC

    fn vc(vendor: &str, entries: &[&str]) -> Vec<u8> {
        let mut v = (vendor.len() as u32).to_le_bytes().to_vec();
        v.extend_from_slice(vendor.as_bytes());
        v.extend_from_slice(&(entries.len() as u32).to_le_bytes());
        for e in entries {
            v.extend_from_slice(&(e.len() as u32).to_le_bytes());
            v.extend_from_slice(e.as_bytes());
        }
        v
    }

    fn flac_file(rate: u64, total: u64, comments: &[&str]) -> Vec<u8> {
        let mut f = b"fLaC".to_vec();
        f.extend_from_slice(&[0, 0, 0, 34]);
        let mut si = vec![0u8; 34];
        let packed = (rate << 44) | (1 << 41) | (15 << 36) | total;
        si[10..18].copy_from_slice(&packed.to_be_bytes());
        f.extend_from_slice(&si);
        let c = vc("ref", comments);
        f.push(0x84);
        f.extend_from_slice(&(c.len() as u32).to_be_bytes()[1..]);
        f.extend_from_slice(&c);
        f.extend_from_slice(&[0xFF, 0xF8, 0, 0]);
        f
    }

    #[test]
    fn flac_comments_and_duration() {
        let f = flac_file(
            44100,
            441_000,
            &[
                "title=Song",
                "ARTIST=Me",
                "Album=Disc",
                "DATE=1999-01-01",
                "junk",
            ],
        );
        let m = run(&f);
        assert_eq!(m.title.as_deref(), Some("Song"));
        assert_eq!(m.artist.as_deref(), Some("Me"));
        assert_eq!(m.album.as_deref(), Some("Disc"));
        assert_eq!(m.year, Some(1999));
        assert!(close(m.duration, 10.0));
    }

    #[test]
    fn flac_after_id3() {
        let mut f = id3(3, &[(b"TPE1", utf8("Tagged"))]);
        f.extend_from_slice(&flac_file(48000, 96_000, &["TITLE=X"]));
        let m = run(&f);
        assert_eq!(m.artist.as_deref(), Some("Tagged"));
        assert_eq!(m.title.as_deref(), Some("X"));
        assert!(close(m.duration, 2.0));
    }

    #[test]
    fn flac_bad_sizes() {
        // Block length past the end.
        let f = b"fLaC\x84\xFF\xFF\xFF\x00\x00\x00\x00".to_vec();
        assert_eq!(run(&f), Media::default());
        // Comment count huge, vendor length huge.
        let mut c = 0xFFFF_FFFFu32.to_le_bytes().to_vec();
        c.extend_from_slice(&[0; 8]);
        let mut f = b"fLaC\x84".to_vec();
        f.extend_from_slice(&(c.len() as u32).to_be_bytes()[1..]);
        f.extend_from_slice(&c);
        assert_eq!(run(&f), Media::default());
        let mut c = 0u32.to_le_bytes().to_vec();
        c.extend_from_slice(&0xFFFF_FFFFu32.to_le_bytes());
        c.extend_from_slice(&0xFFFF_FFF0u32.to_le_bytes());
        let mut f = b"fLaC\x84".to_vec();
        f.extend_from_slice(&(c.len() as u32).to_be_bytes()[1..]);
        f.extend_from_slice(&c);
        assert_eq!(run(&f), Media::default());
        // Many empty blocks: the walk stops at FLAC_BLOCKS.
        let mut f = b"fLaC".to_vec();
        for _ in 0..1000 {
            f.extend_from_slice(&[1, 0, 0, 0]);
        }
        assert_eq!(run(&f), Media::default());
    }

    // ---- Ogg

    fn page(serial: u32, granule: u64, seq: u32, kind: u8, packets: &[&[u8]]) -> Vec<u8> {
        let mut table = Vec::new();
        let mut body = Vec::new();
        for p in packets {
            let mut n = p.len();
            while n >= 255 {
                table.push(255);
                n -= 255;
            }
            table.push(n as u8);
            body.extend_from_slice(p);
        }
        let mut v = b"OggS\x00".to_vec();
        v.push(kind);
        v.extend_from_slice(&granule.to_le_bytes());
        v.extend_from_slice(&serial.to_le_bytes());
        v.extend_from_slice(&seq.to_le_bytes());
        v.extend_from_slice(&[0; 4]);
        v.push(table.len() as u8);
        v.extend_from_slice(&table);
        v.extend_from_slice(&body);
        v
    }

    #[test]
    fn ogg_vorbis() {
        let mut id = b"\x01vorbis".to_vec();
        id.extend_from_slice(&0u32.to_le_bytes());
        id.push(2);
        id.extend_from_slice(&44100u32.to_le_bytes());
        id.extend_from_slice(&[0; 13]);
        let mut com = b"\x03vorbis".to_vec();
        // A long vendor string so the packet spans several segments.
        com.extend_from_slice(&vc(
            &"v".repeat(600),
            &["TITLE=Ogg", "artist=Who", "DATE=2011"],
        ));
        com.push(1);
        let mut f = page(7, 0, 0, 2, &[&id]);
        f.extend_from_slice(&page(7, 0, 1, 0, &[&com, b"\x05vorbis-setup"]));
        f.extend_from_slice(&page(7, 44100, 2, 0, &[&[0; 300]]));
        // A page of another stream at the end must not be taken.
        f.extend_from_slice(&page(7, 88200, 3, 4, &[&[0; 100]]));
        f.extend_from_slice(&page(9, 999_999, 0, 4, &[&[0; 10]]));
        let m = run(&f);
        assert_eq!(m.title.as_deref(), Some("Ogg"));
        assert_eq!(m.artist.as_deref(), Some("Who"));
        assert_eq!(m.year, Some(2011));
        assert!(close(m.duration, 2.0), "{:?}", m.duration);
    }

    #[test]
    fn ogg_opus() {
        let mut head = b"OpusHead\x01\x02".to_vec();
        head.extend_from_slice(&312u16.to_le_bytes());
        head.extend_from_slice(&44100u32.to_le_bytes());
        head.extend_from_slice(&[0, 0, 0]);
        let mut tags = b"OpusTags".to_vec();
        tags.extend_from_slice(&vc("lib", &["ALBUM=Opus Album", "title=Op"]));
        let mut f = page(1, 0, 0, 2, &[&head]);
        f.extend_from_slice(&page(1, 0, 1, 0, &[&tags]));
        f.extend_from_slice(&page(1, 48_000 * 3 + 312, 2, 4, &[&[0; 50]]));
        let m = run(&f);
        assert_eq!(m.album.as_deref(), Some("Opus Album"));
        assert_eq!(m.title.as_deref(), Some("Op"));
        assert!(close(m.duration, 3.0), "{:?}", m.duration);
    }

    #[test]
    fn ogg_truncated_and_bad() {
        let f = page(1, 0, 0, 2, &[b"OpusHead\x01\x02"]);
        assert_eq!(run(&f).duration, None);
        // Segment table running past the end.
        let mut f = page(1, 0, 0, 2, &[&[0; 600]]);
        f.truncate(40);
        assert_eq!(run(&f), Media::default());
        // Granule -1 everywhere.
        let mut id = b"\x01vorbis".to_vec();
        id.extend_from_slice(&[0, 0, 0, 0, 1]);
        id.extend_from_slice(&8000u32.to_le_bytes());
        let mut f = page(3, 0, 0, 2, &[&id]);
        f.extend_from_slice(&page(3, u64::MAX, 1, 0, &[&[0; 20]]));
        let m = run(&f);
        assert_eq!(m.duration, None);
    }

    // ---- MP4

    fn bx(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut v = ((body.len() + 8) as u32).to_be_bytes().to_vec();
        v.extend_from_slice(kind);
        v.extend_from_slice(body);
        v
    }

    fn tkhd(w: u32, h: u32) -> Vec<u8> {
        let mut b = vec![0u8; 84];
        b[76..80].copy_from_slice(&(w << 16).to_be_bytes());
        b[80..84].copy_from_slice(&(h << 16).to_be_bytes());
        bx(b"tkhd", &b)
    }

    fn hdlr(kind: &[u8; 4]) -> Vec<u8> {
        let mut b = vec![0u8; 24];
        b[8..12].copy_from_slice(kind);
        bx(b"hdlr", &b)
    }

    fn item(kind: &[u8; 4], text: &str) -> Vec<u8> {
        let mut d = 1u32.to_be_bytes().to_vec();
        d.extend_from_slice(&[0; 4]);
        d.extend_from_slice(text.as_bytes());
        bx(kind, &bx(b"data", &d))
    }

    fn mp4_file() -> Vec<u8> {
        let mut mvhd = vec![0u8; 100];
        mvhd[12..16].copy_from_slice(&1000u32.to_be_bytes());
        mvhd[16..20].copy_from_slice(&5500u32.to_be_bytes());
        let sound = bx(b"trak", &[tkhd(0, 0), bx(b"mdia", &hdlr(b"soun"))].concat());
        let video = bx(
            b"trak",
            &[tkhd(1920, 1080), bx(b"mdia", &hdlr(b"vide"))].concat(),
        );
        let ilst = bx(
            b"ilst",
            &[
                item(b"\xA9nam", "Name"),
                item(b"\xA9ART", "Artist"),
                item(b"\xA9alb", "Album"),
                item(b"\xA9day", "2020-01-01T00:00:00Z"),
            ]
            .concat(),
        );
        let meta = bx(b"meta", &[vec![0; 4], hdlr(b"mdir"), ilst].concat());
        let moov = bx(
            b"moov",
            &[bx(b"mvhd", &mvhd), sound, video, bx(b"udta", &meta)].concat(),
        );
        // A 64-bit sized free box before moov, an mdat after.
        let mut free = 1u32.to_be_bytes().to_vec();
        free.extend_from_slice(b"free");
        free.extend_from_slice(&24u64.to_be_bytes());
        free.extend_from_slice(&[0; 8]);
        [
            bx(b"ftyp", b"M4A \0\0\0\0"),
            free,
            moov,
            bx(b"mdat", &[0; 64]),
        ]
        .concat()
    }

    #[test]
    fn mp4_tags_duration_and_size() {
        let m = run(&mp4_file());
        assert_eq!(m.title.as_deref(), Some("Name"));
        assert_eq!(m.artist.as_deref(), Some("Artist"));
        assert_eq!(m.album.as_deref(), Some("Album"));
        assert_eq!(m.year, Some(2020));
        assert!(close(m.duration, 5.5));
        assert_eq!((m.width, m.height), (Some(1920), Some(1080)));
    }

    #[test]
    fn mp4_mvhd_version_1_and_quicktime_meta() {
        let mut mvhd = vec![0u8; 112];
        mvhd[0] = 1;
        mvhd[20..24].copy_from_slice(&600u32.to_be_bytes());
        mvhd[24..32].copy_from_slice(&6000u64.to_be_bytes());
        // QuickTime meta: no version and flags before its children.
        let meta = bx(
            b"meta",
            &[hdlr(b"mdta"), bx(b"ilst", &item(b"\xA9nam", "QT"))].concat(),
        );
        let moov = bx(b"moov", &[bx(b"mvhd", &mvhd), meta].concat());
        let f = [bx(b"ftyp", b"qt  "), moov].concat();
        let m = run(&f);
        assert!(close(m.duration, 10.0));
        assert_eq!(m.title.as_deref(), Some("QT"));
    }

    #[test]
    fn mp4_bad_sizes() {
        // Box size past the end, size 0 (to the end), size under the header.
        let mut f = bx(b"ftyp", b"isom");
        f.extend_from_slice(&0xFFFF_FFF0u32.to_be_bytes());
        f.extend_from_slice(b"moov");
        f.extend_from_slice(&bx(b"mvhd", &[0; 4]));
        assert_eq!(run(&f).duration, None);
        let mut f = bx(b"ftyp", b"isom");
        f.extend_from_slice(&0u32.to_be_bytes());
        f.extend_from_slice(b"moov");
        f.extend_from_slice(&3u32.to_be_bytes());
        f.extend_from_slice(b"mvhd");
        assert_eq!(run(&f), Media::default());
        // Largesize huge, and largesize under the header.
        for big in [u64::MAX, 4] {
            let mut f = bx(b"ftyp", b"isom");
            f.extend_from_slice(&1u32.to_be_bytes());
            f.extend_from_slice(b"moov");
            f.extend_from_slice(&big.to_be_bytes());
            assert_eq!(run(&f), Media::default());
        }
        // Claimed length much bigger than the data.
        let f = mp4_file();
        let m = read(&mut Cursor::new(&f), u64::MAX);
        assert_eq!(m.title.as_deref(), Some("Name"));
    }

    #[test]
    fn mp4_box_count_is_capped() {
        let mut f = bx(b"ftyp", b"isom");
        for _ in 0..BOX_COUNT + 10 {
            f.extend_from_slice(&bx(b"free", &[]));
        }
        f.extend_from_slice(&mp4_file());
        assert_eq!(run(&f).title, None);
    }

    // ---- garbage

    #[test]
    fn empty_and_unknown() {
        assert_eq!(run(&[]), Media::default());
        assert_eq!(run(b"ID3"), Media::default());
        assert_eq!(run(b"plain text, nothing more"), Media::default());
        assert_eq!(run(&[0xFF; 3]), Media::default());
    }

    /// Truncations, flipped bytes, false lengths and random bytes after each
    /// magic: none may panic.
    #[test]
    fn no_panic_on_damaged_input() {
        let mut seed = 0x2545_F491_4F6C_DD1Du64;
        let mut next = move || {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize
        };
        let mut samples = vec![
            mp4_file(),
            flac_file(44100, 1000, &["TITLE=a", "DATE=2000"]),
            {
                let mut f = id3(4, &[(b"TIT2", utf8("t")), (b"TALB", utf16le_bom("a"))]);
                f.extend_from_slice(&xing_frame(5));
                f.extend_from_slice(&frames(2));
                f.extend_from_slice(&id3v1_tag("a", "b", "c", "2000"));
                f
            },
            {
                let mut head = b"OpusHead\x01\x02".to_vec();
                head.extend_from_slice(&[0; 9]);
                let mut f = page(1, 0, 0, 2, &[&head]);
                f.extend_from_slice(&page(
                    1,
                    0,
                    1,
                    0,
                    &[&[b"OpusTags".as_slice(), &vc("v", &["TITLE=x"])].concat()],
                ));
                f.extend_from_slice(&page(1, 1000, 2, 4, &[&[0; 30]]));
                f
            },
        ];
        for magic in [
            &b"ID3\x03\x00\x00"[..],
            b"fLaC",
            b"OggS\x00",
            b"\0\0\0\x20ftyp",
            &HDR,
        ] {
            let mut v = magic.to_vec();
            for _ in 0..600 {
                v.push(next() as u8);
            }
            samples.push(v);
        }
        for s in &samples {
            for _ in 0..400 {
                let mut v = s.clone();
                for _ in 0..next() % 6 {
                    if !v.is_empty() {
                        let i = next() % v.len();
                        v[i] = next() as u8;
                    }
                }
                let cut = next() % (v.len() + 1);
                v.truncate(cut);
                let _ = run(&v);
                let lie = match next() % 3 {
                    0 => 0,
                    1 => u64::MAX,
                    _ => (next() as u64) << 8,
                };
                let _ = read(&mut Cursor::new(&v), lie);
            }
        }
    }
}
