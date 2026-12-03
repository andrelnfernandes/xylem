//! Text encodings for the viewer: UTF-16, CP437, CP850, Windows-1252, plus
//! detection and a CP850/1252 guess for data that is not valid UTF-8.

use std::borrow::Cow;

use crate::viewer::looks_binary;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Charset {
    Utf8,
    Utf16Le,
    Utf16Be,
    Cp437,
    Cp850,
    Cp1252,
    Cp1251,
    Koi8R,
}

impl Charset {
    pub fn name(self) -> &'static str {
        match self {
            Charset::Utf8 => "UTF-8",
            Charset::Utf16Le => "UTF-16LE",
            Charset::Utf16Be => "UTF-16BE",
            Charset::Cp437 => "CP437",
            Charset::Cp850 => "CP850",
            Charset::Cp1252 => "Windows-1252",
            Charset::Cp1251 => "Windows-1251",
            Charset::Koi8R => "KOI8-R",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Charset::Utf8 => "Unicode",
            Charset::Utf16Le => "Unicode, little-endian",
            Charset::Utf16Be => "Unicode, big-endian",
            Charset::Cp437 => "DOS, United States",
            Charset::Cp850 => "DOS, Western Europe",
            Charset::Cp1252 => "Windows, Western Europe",
            Charset::Cp1251 => "Windows, Cyrillic",
            Charset::Koi8R => "Unix, Russian",
        }
    }

    /// Cycle order: UTF-8 -> CP850 -> 1252 -> CP437 -> 1251 -> KOI8-R ->
    /// UTF-16LE -> UTF-16BE.
    pub fn next(self) -> Charset {
        match self {
            Charset::Utf8 => Charset::Cp850,
            Charset::Cp850 => Charset::Cp1252,
            Charset::Cp1252 => Charset::Cp437,
            Charset::Cp437 => Charset::Cp1251,
            Charset::Cp1251 => Charset::Koi8R,
            Charset::Koi8R => Charset::Utf16Le,
            Charset::Utf16Le => Charset::Utf16Be,
            Charset::Utf16Be => Charset::Utf8,
        }
    }

    /// Cycle order in dump mode: CP437 -> CP850 -> Windows-1252 ->
    /// Windows-1251 -> KOI8-R -> CP437.
    pub fn next_dump(self) -> Charset {
        match self {
            Charset::Cp437 => Charset::Cp850,
            Charset::Cp850 => Charset::Cp1252,
            Charset::Cp1252 => Charset::Cp1251,
            Charset::Cp1251 => Charset::Koi8R,
            Charset::Koi8R => Charset::Cp437,
            _ => Charset::Cp437,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Detected {
    pub charset: Charset,
    pub binary: bool,
}

const GUESS_WINDOW: usize = 64 * 1024;
const UTF16_MIN_BYTES: usize = 16;

/// Detection steps 2 to 6 (decompression happens before this).
/// `fallback` is the fixed legacy charset; `None` uses the heuristic.
pub fn detect(data: &[u8], fallback: Option<Charset>) -> Detected {
    let text = |charset| Detected {
        charset,
        binary: false,
    };
    // 2. BOM.
    if data.starts_with(&[0xEF, 0xBB, 0xBF]) {
        return text(Charset::Utf8);
    }
    if data.starts_with(&[0xFF, 0xFE]) {
        return text(Charset::Utf16Le);
    }
    if data.starts_with(&[0xFE, 0xFF]) {
        return text(Charset::Utf16Be);
    }
    // 3. UTF-16 without BOM (before the binary test: it is full of zeros).
    if let Some(cs) = sniff_utf16(data) {
        return text(cs);
    }
    // 4. Null byte: hex.
    if looks_binary(data) {
        return Detected {
            charset: Charset::Utf8,
            binary: true,
        };
    }
    // 5. Valid UTF-8, allowing a sequence cut at the end.
    match std::str::from_utf8(data) {
        Ok(_) => return text(Charset::Utf8),
        Err(e) if e.error_len().is_none() => return text(Charset::Utf8),
        Err(_) => {}
    }
    // 6. Legacy.
    text(fallback.unwrap_or_else(|| guess_legacy(data)))
}

fn sniff_utf16(data: &[u8]) -> Option<Charset> {
    let probe = &data[..data.len().min(crate::viewer::BINARY_PROBE)];
    if probe.len() < UTF16_MIN_BYTES {
        return None;
    }
    let (mut even_zero, mut odd_zero) = (0usize, 0usize);
    for (i, &b) in probe.iter().enumerate() {
        if b == 0 {
            if i % 2 == 0 {
                even_zero += 1;
            } else {
                odd_zero += 1;
            }
        }
    }
    let even_n = probe.len().div_ceil(2);
    let odd_n = probe.len() / 2;
    // Integer math: 70% of one parity are zero and at most 5% of the other.
    if odd_zero * 100 >= odd_n * 70 && even_zero * 100 <= even_n * 5 {
        Some(Charset::Utf16Le)
    } else if even_zero * 100 >= even_n * 70 && odd_zero * 100 <= odd_n * 5 {
        Some(Charset::Utf16Be)
    } else {
        None
    }
}

pub fn decode(data: &[u8], charset: Charset) -> Cow<'_, str> {
    match charset {
        // Valid UTF-8 is not copied: a big text would be in memory once more.
        Charset::Utf8 => {
            let data = data.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(data);
            String::from_utf8_lossy(data)
        }
        Charset::Utf16Le => decode_utf16(data, &[0xFF, 0xFE], u16::from_le_bytes).into(),
        Charset::Utf16Be => decode_utf16(data, &[0xFE, 0xFF], u16::from_be_bytes).into(),
        Charset::Cp437 => decode_table(data, &CP437).into(),
        Charset::Cp850 => decode_table(data, &CP850).into(),
        Charset::Cp1252 => decode_table(data, &CP1252).into(),
        Charset::Cp1251 => decode_table(data, &CP1251).into(),
        Charset::Koi8R => decode_table(data, &KOI8_R).into(),
    }
}

/// The encoding an XML prolog or a `charset=` names (`windows-1251`,
/// `KOI8-R`, `utf-8`), if it is one of these.
pub fn from_label(label: &str) -> Option<Charset> {
    let l = label.trim().to_ascii_lowercase().replace('_', "-");
    Some(match l.as_str() {
        "utf-8" | "utf8" => Charset::Utf8,
        "utf-16le" => Charset::Utf16Le,
        "utf-16be" | "utf-16" => Charset::Utf16Be,
        "windows-1251" | "cp1251" | "x-cp1251" => Charset::Cp1251,
        "koi8-r" | "koi8r" | "cskoi8r" => Charset::Koi8R,
        // Latin-1 is 1252 but for 0x80-0x9F, which Latin-1 leaves to
        // control characters no text uses.
        "windows-1252" | "cp1252" | "iso-8859-1" | "latin1" | "latin-1" | "us-ascii" | "ascii" => {
            Charset::Cp1252
        }
        "ibm850" | "cp850" => Charset::Cp850,
        "ibm437" | "cp437" => Charset::Cp437,
        _ => return None,
    })
}

fn decode_utf16(data: &[u8], bom: &[u8], unit: fn([u8; 2]) -> u16) -> String {
    let data = data.strip_prefix(bom).unwrap_or(data);
    // as_chunks drops an odd trailing byte (it lands in the remainder).
    let (pairs, _) = data.as_chunks::<2>();
    let units = pairs.iter().map(|&c| unit(c));
    char::decode_utf16(units)
        .map(|r| r.unwrap_or('\u{FFFD}'))
        .collect()
}

fn decode_table(data: &[u8], table: &[char; 128]) -> String {
    data.iter()
        .map(|&b| {
            if b < 0x80 {
                b as char
            } else {
                table[(b - 0x80) as usize]
            }
        })
        .collect()
}

/// Decodes raw bytes for dump mode: `0x00` becomes CP437 `0xFA` (`·`),
/// other ASCII control bytes become `·`, printable ASCII stays as-is, and
/// `0x80..=0xFF` are looked up in the selected single-byte codepage, with
/// the soft hyphen shown as `-`. Each byte is one cell on screen.
pub fn decode_dump(data: &[u8], charset: Charset) -> String {
    let table = match charset {
        Charset::Cp437 => &CP437,
        Charset::Cp850 => &CP850,
        Charset::Cp1252 => &CP1252,
        Charset::Cp1251 => &CP1251,
        Charset::Koi8R => &KOI8_R,
        _ => &CP437,
    };
    let null_char = CP437[0xFA - 0x80];
    data.iter()
        .map(|&b| {
            if b == 0 {
                null_char
            } else if b < 0x20 || b == 0x7F {
                '·'
            } else if b < 0x80 {
                b as char
            } else {
                match table[(b - 0x80) as usize] {
                    // Some terminals draw the soft hyphen with no width,
                    // which would pull the rest of the row one cell left.
                    '\u{AD}' => '-',
                    c => c,
                }
            }
        })
        .collect()
}

/// Chooses CP850 or Windows-1252 from the first 64 KiB. Ties go to 1252.
pub fn guess_legacy(data: &[u8]) -> Charset {
    let data = &data[..data.len().min(GUESS_WINDOW)];
    let (mut p850, mut p1252) = (0u32, 0u32);
    for (i, &b) in data.iter().enumerate() {
        if b < 0x80 {
            continue;
        }
        let idx = (b - 0x80) as usize;
        let prev = i.checked_sub(1).map(|j| data[j]);
        let next = data.get(i + 1).copied();
        let neighbor = [prev, next]
            .into_iter()
            .flatten()
            .find(|n| n.is_ascii_alphabetic());
        if let Some(n) = neighbor {
            let lower = n.is_ascii_lowercase();
            let same_case = |c: char| {
                c.is_alphabetic()
                    && if lower {
                        c.is_lowercase()
                    } else {
                        c.is_uppercase()
                    }
            };
            if same_case(CP850[idx]) {
                p850 += 1;
            }
            if same_case(CP1252[idx]) {
                p1252 += 1;
            }
        }
        if (0xB3..=0xDA).contains(&b) {
            let boxish = |n: Option<u8>| n.is_some_and(|n| (0xB0..=0xDF).contains(&n));
            if boxish(prev) || boxish(next) {
                p850 += 1;
            }
        }
        if matches!(b, 0x81 | 0x8D | 0x8F | 0x90 | 0x9D) {
            p850 += 1;
        }
    }
    if p850 > p1252 {
        Charset::Cp850
    } else {
        Charset::Cp1252
    }
}

#[rustfmt::skip]
pub(crate) const CP437: [char; 128] = [
    // 0x80
    'Ç', 'ü', 'é', 'â', 'ä', 'à', 'å', 'ç', 'ê', 'ë', 'è', 'ï', 'î', 'ì', 'Ä', 'Å',
    // 0x90
    'É', 'æ', 'Æ', 'ô', 'ö', 'ò', 'û', 'ù', 'ÿ', 'Ö', 'Ü', '¢', '£', '¥', '₧', 'ƒ',
    // 0xA0
    'á', 'í', 'ó', 'ú', 'ñ', 'Ñ', 'ª', 'º', '¿', '⌐', '¬', '½', '¼', '¡', '«', '»',
    // 0xB0
    '░', '▒', '▓', '│', '┤', '╡', '╢', '╖', '╕', '╣', '║', '╗', '╝', '╜', '╛', '┐',
    // 0xC0
    '└', '┴', '┬', '├', '─', '┼', '╞', '╟', '╚', '╔', '╩', '╦', '╠', '═', '╬', '╧',
    // 0xD0
    '╨', '╤', '╥', '╙', '╘', '╒', '╓', '╫', '╪', '┘', '┌', '█', '▄', '▌', '▐', '▀',
    // 0xE0
    'α', 'ß', 'Γ', 'π', 'Σ', 'σ', 'µ', 'τ', 'Φ', 'Θ', 'Ω', 'δ', '∞', 'φ', 'ε', '∩',
    // 0xF0
    '≡', '±', '≥', '≤', '⌠', '⌡', '÷', '≈', '°', '∙', '·', '√', 'ⁿ', '²', '■', '\u{A0}',
];

#[rustfmt::skip]
pub(crate) const CP850: [char; 128] = [
    // 0x80
    'Ç', 'ü', 'é', 'â', 'ä', 'à', 'å', 'ç', 'ê', 'ë', 'è', 'ï', 'î', 'ì', 'Ä', 'Å',
    // 0x90
    'É', 'æ', 'Æ', 'ô', 'ö', 'ò', 'û', 'ù', 'ÿ', 'Ö', 'Ü', 'ø', '£', 'Ø', '×', 'ƒ',
    // 0xA0
    'á', 'í', 'ó', 'ú', 'ñ', 'Ñ', 'ª', 'º', '¿', '®', '¬', '½', '¼', '¡', '«', '»',
    // 0xB0
    '░', '▒', '▓', '│', '┤', 'Á', 'Â', 'À', '©', '╣', '║', '╗', '╝', '¢', '¥', '┐',
    // 0xC0
    '└', '┴', '┬', '├', '─', '┼', 'ã', 'Ã', '╚', '╔', '╩', '╦', '╠', '═', '╬', '¤',
    // 0xD0
    'ð', 'Ð', 'Ê', 'Ë', 'È', 'ı', 'Í', 'Î', 'Ï', '┘', '┌', '█', '▄', '¦', 'Ì', '▀',
    // 0xE0
    'Ó', 'ß', 'Ô', 'Ò', 'õ', 'Õ', 'µ', 'þ', 'Þ', 'Ú', 'Û', 'Ù', 'ý', 'Ý', '¯', '´',
    // 0xF0
    '\u{AD}', '±', '‗', '¾', '¶', '§', '÷', '¸', '°', '¨', '·', '¹', '³', '²', '■', '\u{A0}',
];

#[rustfmt::skip]
pub(crate) const CP1252: [char; 128] = [
    // 0x80
    '€', '\u{FFFD}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{FFFD}', 'Ž', '\u{FFFD}',
    // 0x90
    '\u{FFFD}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{FFFD}', 'ž', 'Ÿ',
    // 0xA0
    '\u{A0}', '¡', '¢', '£', '¤', '¥', '¦', '§', '¨', '©', 'ª', '«', '¬', '\u{AD}', '®', '¯',
    // 0xB0
    '°', '±', '²', '³', '´', 'µ', '¶', '·', '¸', '¹', 'º', '»', '¼', '½', '¾', '¿',
    // 0xC0
    'À', 'Á', 'Â', 'Ã', 'Ä', 'Å', 'Æ', 'Ç', 'È', 'É', 'Ê', 'Ë', 'Ì', 'Í', 'Î', 'Ï',
    // 0xD0
    'Ð', 'Ñ', 'Ò', 'Ó', 'Ô', 'Õ', 'Ö', '×', 'Ø', 'Ù', 'Ú', 'Û', 'Ü', 'Ý', 'Þ', 'ß',
    // 0xE0
    'à', 'á', 'â', 'ã', 'ä', 'å', 'æ', 'ç', 'è', 'é', 'ê', 'ë', 'ì', 'í', 'î', 'ï',
    // 0xF0
    'ð', 'ñ', 'ò', 'ó', 'ô', 'õ', 'ö', '÷', 'ø', 'ù', 'ú', 'û', 'ü', 'ý', 'þ', 'ÿ',
];

/// Windows-1251: Cyrillic, as in many FictionBook files.
#[rustfmt::skip]
pub(crate) const CP1251: [char; 128] = [
    // 0x80
    'Ђ', 'Ѓ', '‚', 'ѓ', '„', '…', '†', '‡', '€', '‰', 'Љ', '‹', 'Њ', 'Ќ', 'Ћ', 'Џ',
    // 0x90
    'ђ', '‘', '’', '“', '”', '•', '–', '—', '\u{FFFD}', '™', 'љ', '›', 'њ', 'ќ', 'ћ', 'џ',
    // 0xA0
    '\u{A0}', 'Ў', 'ў', 'Ј', '¤', 'Ґ', '¦', '§', 'Ё', '©', 'Є', '«', '¬', '\u{AD}', '®', 'Ї',
    // 0xB0
    '°', '±', 'І', 'і', 'ґ', 'µ', '¶', '·', 'ё', '№', 'є', '»', 'ј', 'Ѕ', 'ѕ', 'ї',
    // 0xC0
    'А', 'Б', 'В', 'Г', 'Д', 'Е', 'Ж', 'З', 'И', 'Й', 'К', 'Л', 'М', 'Н', 'О', 'П',
    // 0xD0
    'Р', 'С', 'Т', 'У', 'Ф', 'Х', 'Ц', 'Ч', 'Ш', 'Щ', 'Ъ', 'Ы', 'Ь', 'Э', 'Ю', 'Я',
    // 0xE0
    'а', 'б', 'в', 'г', 'д', 'е', 'ж', 'з', 'и', 'й', 'к', 'л', 'м', 'н', 'о', 'п',
    // 0xF0
    'р', 'с', 'т', 'у', 'ф', 'х', 'ц', 'ч', 'ш', 'щ', 'ъ', 'ы', 'ь', 'э', 'ю', 'я',
];

/// KOI8-R: Russian, the older Unix encoding.
#[rustfmt::skip]
pub(crate) const KOI8_R: [char; 128] = [
    // 0x80
    '─', '│', '┌', '┐', '└', '┘', '├', '┤', '┬', '┴', '┼', '▀', '▄', '█', '▌', '▐',
    // 0x90
    '░', '▒', '▓', '⌠', '■', '∙', '√', '≈', '≤', '≥', '\u{A0}', '⌡', '°', '²', '·', '÷',
    // 0xA0
    '═', '║', '╒', 'ё', '╓', '╔', '╕', '╖', '╗', '╘', '╙', '╚', '╛', '╜', '╝', '╞',
    // 0xB0
    '╟', '╠', '╡', 'Ё', '╢', '╣', '╤', '╥', '╦', '╧', '╨', '╩', '╪', '╫', '╬', '©',
    // 0xC0
    'ю', 'а', 'б', 'ц', 'д', 'е', 'ф', 'г', 'х', 'и', 'й', 'к', 'л', 'м', 'н', 'о',
    // 0xD0
    'п', 'я', 'р', 'с', 'т', 'у', 'ж', 'в', 'ь', 'ы', 'з', 'ш', 'э', 'щ', 'ч', 'ъ',
    // 0xE0
    'Ю', 'А', 'Б', 'Ц', 'Д', 'Е', 'Ф', 'Г', 'Х', 'И', 'Й', 'К', 'Л', 'М', 'Н', 'О',
    // 0xF0
    'П', 'Я', 'Р', 'С', 'Т', 'У', 'Ж', 'В', 'Ь', 'Ы', 'З', 'Ш', 'Э', 'Щ', 'Ч', 'Ъ',
];

#[cfg(test)]
pub(crate) mod test_util {
    /// Encodes `s` with a 0x80-0xFF table (reverse lookup); ASCII passes through.
    pub(crate) fn encode(s: &str, table: &[char; 128]) -> Vec<u8> {
        s.chars()
            .map(|c| {
                if (c as u32) < 0x80 {
                    c as u8
                } else {
                    0x80 + table
                        .iter()
                        .position(|&t| t == c)
                        .expect("char not in table") as u8
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::test_util::encode;
    use super::*;
    use proptest::prelude::*;

    const PT: &str = "Ação, coração e informação não são fáceis; café à vista.";

    #[test]
    fn tables_are_ascii_below_0x80_and_known_above() {
        assert_eq!(decode(b"abc\t\n", Charset::Cp850), "abc\t\n");
        assert_eq!(
            decode(&[0x87, 0xA0, 0xC6, 0xE4, 0xB3, 0xDA], Charset::Cp850),
            "çáãõ│┌"
        );
        assert_eq!(decode(&[0x87, 0xE0, 0xB3], Charset::Cp437), "çα│");
        assert_eq!(
            decode(&[0x80, 0x87, 0xE7, 0x81], Charset::Cp1252),
            "€‡ç\u{FFFD}"
        );
    }

    #[test]
    fn cyrillic_tables_and_labels() {
        let ru = "Съешь же ещё этих мягких французских булок, да выпей чаю. Ёж";
        for (table, cs) in [(&CP1251, Charset::Cp1251), (&KOI8_R, Charset::Koi8R)] {
            assert_eq!(decode(&encode(ru, table), cs), ru);
        }
        // Known bytes, as the standards give them.
        assert_eq!(decode(&[0xC0, 0xFF, 0xA8, 0xB9], Charset::Cp1251), "АяЁ№");
        assert_eq!(decode(&[0xE2, 0xC1, 0xB3, 0xA3], Charset::Koi8R), "БаЁё");
        assert_eq!(from_label(" Windows-1251 "), Some(Charset::Cp1251));
        assert_eq!(from_label("koi8_r"), Some(Charset::Koi8R));
        assert_eq!(from_label("UTF-8"), Some(Charset::Utf8));
        assert_eq!(from_label("ebcdic"), None);
    }

    #[test]
    fn guesses_cp850_and_1252_from_portuguese() {
        assert_eq!(guess_legacy(&encode(PT, &CP850)), Charset::Cp850);
        assert_eq!(guess_legacy(&encode(PT, &CP1252)), Charset::Cp1252);
        assert_eq!(guess_legacy(b"plain ascii"), Charset::Cp1252); // tie
    }

    #[test]
    fn detects_in_order() {
        assert_eq!(detect("ação".as_bytes(), None).charset, Charset::Utf8);
        assert_eq!(detect(&"ação".as_bytes()[..4], None).charset, Charset::Utf8); // cut mid-sequence
        assert_eq!(detect(&encode(PT, &CP850), None).charset, Charset::Cp850);
        assert_eq!(
            detect(&encode(PT, &CP1252), Some(Charset::Cp437)).charset,
            Charset::Cp437
        );
        let le: Vec<u8> = "plain text here"
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        let be: Vec<u8> = "plain text here"
            .encode_utf16()
            .flat_map(u16::to_be_bytes)
            .collect();
        assert_eq!(
            (detect(&le, None).charset, detect(&le, None).binary),
            (Charset::Utf16Le, false)
        );
        assert_eq!(detect(&be, None).charset, Charset::Utf16Be);
        assert!(detect(b"\x7FELF\0\x01\x02", None).binary);
    }

    #[test]
    fn utf16_with_bom_crlf_and_a_cut() {
        let reg = "\u{FEFF}Windows Registry Editor Version 5.00\r\n\r\n[HKEY_CURRENT_USER]\r\n";
        let mut bytes: Vec<u8> = reg.encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(detect(&bytes, None).charset, Charset::Utf16Le);
        bytes.push(0x41); // odd byte at the end
        assert!(
            decode(&bytes, Charset::Utf16Le)
                .starts_with("Windows Registry Editor Version 5.00\r\n")
        );
        assert_eq!(decode(&[0x00, 0xD8], Charset::Utf16Le), "\u{FFFD}"); // lone surrogate
    }

    #[test]
    fn next_cycles_through_all_eight() {
        let mut c = Charset::Utf8;
        let mut seen = vec![];
        for _ in 0..8 {
            seen.push(c);
            c = c.next();
        }
        assert_eq!(c, Charset::Utf8);
        assert_eq!(seen[1], Charset::Cp850);
        assert_eq!(seen[4], Charset::Cp1251);
        assert_eq!(seen[5], Charset::Koi8R);
        assert_eq!(seen[7], Charset::Utf16Be);
    }

    #[test]
    fn next_dump_cycles_through_five_single_byte_codepages() {
        let mut c = Charset::Cp437;
        let mut seen = vec![];
        for _ in 0..5 {
            seen.push(c);
            c = c.next_dump();
        }
        assert_eq!(c, Charset::Cp437);
        assert_eq!(
            seen,
            [
                Charset::Cp437,
                Charset::Cp850,
                Charset::Cp1252,
                Charset::Cp1251,
                Charset::Koi8R
            ]
        );
        // Any non-dump charset falls back to CP437.
        assert_eq!(Charset::Utf8.next_dump(), Charset::Cp437);
    }

    #[test]
    fn decode_dump_replaces_nulls_with_cp437_0xfa_and_respects_codepage() {
        let raw = [0x00, b'A', b'\n', 0x7F, 0x87, 0xC0];
        assert_eq!(decode_dump(&raw, Charset::Cp437), "·A··ç└");
        assert_eq!(decode_dump(&raw, Charset::Cp850), "·A··ç└");
        assert_eq!(decode_dump(&raw, Charset::Cp1252), "·A··‡À");
        assert_eq!(decode_dump(&raw, Charset::Cp1251), "·A··‡А");
        assert_eq!(decode_dump(&raw, Charset::Koi8R), "·A··┤ю");
    }

    #[test]
    fn decode_dump_gives_one_cell_per_byte() {
        let all: Vec<u8> = (0..=255).collect();
        let mut cs = Charset::Cp437;
        for _ in 0..5 {
            let row = decode_dump(&all, cs);
            assert_eq!(row.chars().count(), 256, "{cs:?}");
            for (b, c) in row.chars().enumerate() {
                let width = ratatui::text::Span::raw(c.to_string()).width();
                assert_eq!(width, 1, "{cs:?} byte {b:#04X} gives {c:?}");
                assert!(!c.is_control(), "{cs:?} byte {b:#04X} gives {c:?}");
            }
            cs = cs.next_dump();
        }
        assert_eq!(decode_dump(&[0xAD], Charset::Cp1252), "-");
        assert_eq!(decode_dump(&[0xF0], Charset::Cp850), "-");
    }

    proptest! {
        #[test]
        fn never_panics(bytes in prop::collection::vec(any::<u8>(), 0..4096), k in 0usize..8) {
            let cs = [Charset::Utf8, Charset::Utf16Le, Charset::Utf16Be, Charset::Cp437, Charset::Cp850, Charset::Cp1252, Charset::Cp1251, Charset::Koi8R][k];
            let _ = detect(&bytes, None);
            let _ = guess_legacy(&bytes);
            let _ = decode(&bytes, cs);
            let _ = decode_dump(&bytes, cs);
        }
    }
}
