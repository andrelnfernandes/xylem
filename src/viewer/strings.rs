//! The texts inside a file that is not text (docs/plans/swiss-knife.md): what
//! `strings` gives, as a mode of the viewer. Each row is a run of characters
//! and the place in the file where it starts.
//!
//! Two kinds of run are found: bytes that are text (ASCII, and UTF-8 of
//! more than one byte), and UTF-16 little endian whose characters are
//! ASCII, as the programs of Windows keep their texts. The bytes are only
//! looked at, never interpreted as anything else; how much is read, how
//! many rows and how much text are kept, and the time, all have a ceiling.

use std::time::Instant;

/// The fewest characters that make a run, as in `strings`.
pub const MIN_CHARS: usize = 4;
/// The most characters of a row: a longer run goes on in the next row.
pub const ROW_CHARS: usize = 100;
/// The most of a file that is looked at.
pub const MAX_SCAN: usize = 64 << 20;
/// The most rows kept, and the most bytes of their text.
const MAX_ROWS: usize = 500_000;
const MAX_TEXT: usize = 32 << 20;

/// A run of text found in the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// Where it starts in the file.
    pub offset: u64,
    pub text: String,
    /// It is UTF-16 in the file: two bytes for each character.
    pub wide: bool,
}

/// The runs of a file, in the order they are in it.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Found {
    pub rows: Vec<Row>,
    /// How many bytes were looked at.
    pub scanned: u64,
    /// The file goes on after what was looked at, or a ceiling was reached.
    pub cut: bool,
}

impl Found {
    /// The row that holds the byte at `offset`, or the first after it.
    pub fn row_at(&self, offset: u64) -> usize {
        let after = self.rows.partition_point(|r| r.offset <= offset);
        match after.checked_sub(1) {
            Some(i) if self.rows[i].offset + self.rows[i].bytes() > offset => i,
            _ => after.min(self.rows.len().saturating_sub(1)),
        }
    }

    /// The row as the viewer shows it: the offset as in hex, a mark for
    /// UTF-16, and the text.
    pub fn line(&self, row: usize) -> String {
        match self.rows.get(row) {
            Some(r) => format!(
                "{:08x} {} {}",
                r.offset,
                if r.wide { 'w' } else { ' ' },
                r.text
            ),
            None => String::new(),
        }
    }
}

impl Row {
    /// How many bytes of the file the row stands for.
    fn bytes(&self) -> u64 {
        match self.wide {
            true => 2 * self.text.len() as u64,
            false => self.text.len() as u64,
        }
    }
}

/// A character that belongs to a run: one that shows. A tab counts, as in
/// `strings`; the other controls, and what changes the direction of the
/// text, do not.
fn shows(c: char) -> bool {
    c == '\t' || !(c.is_control() || crate::bidi::is_bidi(c))
}

/// The character of UTF-8 at the start of `bytes`, and how many bytes it
/// takes, if it is one that shows.
fn utf8_at(bytes: &[u8]) -> Option<(char, usize)> {
    let first = *bytes.first()?;
    if first < 0x80 {
        let c = first as char;
        return shows(c).then_some((c, 1));
    }
    let len = match first {
        0xc2..=0xdf => 2,
        0xe0..=0xef => 3,
        0xf0..=0xf4 => 4,
        _ => return None,
    };
    let c = std::str::from_utf8(bytes.get(..len)?)
        .ok()?
        .chars()
        .next()?;
    shows(c).then_some((c, len))
}

/// How many characters of UTF-16 little endian, all ASCII that shows, start
/// at `bytes`.
fn wide_run(bytes: &[u8]) -> usize {
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .take_while(|pair| pair[1] == 0 && pair[0] < 0x80 && shows(pair[0] as char))
        .count()
}

/// The runs of text in `data`, which starts at `base` in its file. `more`
/// says the file goes on after `data`; `until` ends the looking.
pub fn extract(data: &[u8], base: u64, more: bool, until: Instant) -> Found {
    let mut found = Found {
        scanned: data.len() as u64,
        cut: more,
        ..Default::default()
    };
    let mut kept = 0;
    let mut i = 0;
    while i < data.len() {
        // The clock is looked at now and then, not at every byte.
        if i % (1 << 16) == 0 && Instant::now() >= until {
            found.scanned = i as u64;
            found.cut = true;
            break;
        }
        let wide = wide_run(&data[i..]);
        let (text, len, is_wide) = if wide >= MIN_CHARS {
            let text: String = data[i..i + 2 * wide]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pair| pair[0] as char)
                .collect();
            (text, 2 * wide, true)
        } else {
            let mut text = String::new();
            let mut len = 0;
            while let Some((c, n)) = utf8_at(&data[i + len..]) {
                text.push(c);
                len += n;
            }
            (text, len, false)
        };
        if text.chars().count() < MIN_CHARS {
            // One byte on, not past the run: a run of two bytes a
            // character may start inside it.
            i += 1;
            continue;
        }
        // A long run is cut in rows, each with its own offset.
        let chars: Vec<char> = text.chars().collect();
        let mut at = i as u64;
        for piece in chars.chunks(ROW_CHARS) {
            let piece: String = piece.iter().collect();
            if found.rows.len() >= MAX_ROWS || kept + piece.len() > MAX_TEXT {
                found.cut = true;
                found.scanned = i as u64;
                return found;
            }
            kept += piece.len();
            let bytes = if is_wide {
                2 * piece.len()
            } else {
                piece.len()
            } as u64;
            found.rows.push(Row {
                offset: base + at,
                text: piece,
                wide: is_wide,
            });
            at += bytes;
        }
        i += len;
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn later() -> Instant {
        Instant::now() + Duration::from_secs(20)
    }

    fn rows(data: &[u8]) -> Vec<(u64, String, bool)> {
        extract(data, 0, false, later())
            .rows
            .into_iter()
            .map(|r| (r.offset, r.text, r.wide))
            .collect()
    }

    #[test]
    fn the_runs_of_text_of_a_binary_file_come_with_their_offsets() {
        let mut data = b"\x7fELF\x01\x02\0\0".to_vec();
        data.extend_from_slice(b"/lib64/ld-linux.so.2\0abc\0GLIBC_2.34\x01\xff");
        data.extend_from_slice("ação e reação\n".as_bytes());
        // A program of Windows keeps its texts two bytes a character.
        data.extend("Wide text".encode_utf16().flat_map(u16::to_le_bytes));
        data.extend_from_slice(&[0, 0, 0xff]);
        let got = rows(&data);
        assert_eq!(
            got,
            [
                (8, "/lib64/ld-linux.so.2".into(), false),
                (33, "GLIBC_2.34".into(), false),
                (45, "ação e reação".into(), false),
                (63, "Wide text".into(), true),
            ]
        );
        // "ELF" and "abc" are under four characters.
        let found = extract(&data, 1000, true, later());
        assert_eq!(found.rows[0].offset, 1008);
        assert!(found.cut);
        assert_eq!(found.line(0), "000003f0   /lib64/ld-linux.so.2");
        assert_eq!(found.line(3), "00000427 w Wide text");
        assert_eq!(found.line(9), "");
    }

    #[test]
    fn a_row_is_found_by_the_byte_it_holds() {
        let found = extract(b"\0\0aaaa\0\0\0\0bbbbbb\0", 0, false, later());
        assert_eq!(found.rows.len(), 2);
        // Inside the first, between the two, inside the second, past it.
        assert_eq!(
            [0, 2, 5, 7, 10, 15, 99].map(|offset| found.row_at(offset)),
            [0, 0, 0, 1, 1, 1, 1]
        );
        assert_eq!(Found::default().row_at(5), 0);
    }

    #[test]
    fn what_would_act_on_the_terminal_is_no_part_of_a_run() {
        // An escape sequence, a direction control and a bad UTF-8 end a run.
        let got = rows("good\x1b[2Jtext\u{202e}more\u{80}tail then\tgoes on".as_bytes());
        let texts: Vec<&str> = got.iter().map(|r| r.1.as_str()).collect();
        assert_eq!(texts, ["good", "[2Jtext", "more", "tail then\tgoes on"]);
        assert!(rows(b"\xc3\x28\xe2\x82\xff\xf0\x9f").is_empty());
        assert!(rows(b"").is_empty());
    }

    #[test]
    fn a_long_run_is_cut_in_rows_and_the_ceilings_hold() {
        let long = "x".repeat(ROW_CHARS * 2 + 5);
        let got = rows(long.as_bytes());
        assert_eq!(got.len(), 3);
        assert_eq!(
            got.iter().map(|r| (r.0, r.1.len())).collect::<Vec<_>>(),
            [
                (0, ROW_CHARS),
                (ROW_CHARS as u64, ROW_CHARS),
                (2 * ROW_CHARS as u64, 5)
            ]
        );
        // Out of time: what was found so far, and it says it was cut.
        let found = extract(&b"text\0".repeat(100_000), 0, false, Instant::now());
        assert!(found.cut && found.rows.is_empty() && found.scanned == 0);
        // Too many rows.
        let many = extract(&b"abcd\0".repeat(MAX_ROWS + 10), 0, false, later());
        assert_eq!(many.rows.len(), MAX_ROWS);
        assert!(many.cut);
    }
}
