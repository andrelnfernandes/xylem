//! The fonts a book is set in: its own, which its sheets declare
//! (`@font-face`), and for what it brings none of, Xylem's (decision 2 of
//! docs/plans/viewer-ebook-graphic.md): Noto Serif, in its four styles,
//! embedded (OFL; `assets/fonts/OFL.txt`). A font of the system is read
//! only for letters none of those has (a book in Devanagari, Arabic or
//! Chinese with no font of its own), as a fallback
//! ([`Fonts::register_fallback`]); a book whose letters all have a font
//! looks the same on any machine, a server reached by SSH too.
//!
//! A book's fonts are hostile: they are read by skrifa (Rust, through
//! Parley's font collection), each up to [`MAX_FONT`], drawn with no hinting,
//! and a WOFF or WOFF2 is unpacked here within ceilings of its own.

use std::borrow::Cow;
use std::io::Read;
use std::sync::Arc;

use parley::fontique::{
    Blob, Collection, CollectionOptions, FontInfoOverride, FontStyle, FontWeight, GenericFamily,
    Script, ScriptExt, SourceCache,
};
use parley::{FontContext, LayoutContext};

/// The largest font of a book, as a file and unpacked.
pub const MAX_FONT: usize = 16 << 20;
/// The largest font of the system taken for a script the book's fonts lack
/// (a collection of the Chinese, Japanese and Korean faces of one family is
/// some 26 MiB), how many of them, and the most bytes of them all.
pub const MAX_FALLBACK: usize = 32 << 20;
pub const MAX_FALLBACKS: usize = 24;
pub const MAX_FALLBACKS_BYTES: usize = 96 << 20;
/// The most tables of a WOFF.
pub const MAX_TABLES: usize = 64;

/// The algorithms of `META-INF/encryption.xml` that only obfuscate a font.
pub const OBFUSCATIONS: [&str; 2] = [
    "http://www.idpf.org/2008/embedding",
    "http://ns.adobe.com/pdf/enc#RC",
];

const NOTO_SERIF: [&[u8]; 4] = [
    include_bytes!("../../../assets/fonts/NotoSerif-Regular.ttf"),
    include_bytes!("../../../assets/fonts/NotoSerif-Italic.ttf"),
    include_bytes!("../../../assets/fonts/NotoSerif-Bold.ttf"),
    include_bytes!("../../../assets/fonts/NotoSerif-BoldItalic.ttf"),
];

/// The fonts and the scratch space of the layout, made once for a book.
pub struct Fonts {
    pub fonts: FontContext,
    pub layout: LayoutContext<()>,
    /// The fonts taken for the scripts the others lack: how many, and their
    /// bytes.
    fallbacks: (usize, usize),
}

impl Fonts {
    /// Xylem's own fonts, and no others: every generic family (`serif`,
    /// `sans-serif`, `monospace`...) and every fallback is Noto Serif for now.
    pub fn new() -> Self {
        let mut collection = Collection::new(CollectionOptions {
            shared: false,
            system_fonts: false,
        });
        let mut families = Vec::new();
        for data in NOTO_SERIF {
            let blob = Blob::new(Arc::new(data));
            for (family, _) in collection.register_fonts(blob, None) {
                if !families.contains(&family) {
                    families.push(family);
                }
            }
        }
        for generic in [
            GenericFamily::Serif,
            GenericFamily::SansSerif,
            GenericFamily::Monospace,
            GenericFamily::SystemUi,
            GenericFamily::UiSerif,
        ] {
            collection.set_generic_families(generic, families.iter().copied());
        }
        Fonts {
            fonts: FontContext {
                collection,
                source_cache: SourceCache::default(),
            },
            layout: LayoutContext::new(),
            fallbacks: (0, 0),
        }
    }
}

impl Fonts {
    /// A font of the system for the letters no other font here has (see
    /// [`Fonts::missing`]): registered under a name of Xylem's own and made a
    /// fallback of every script, after those before it. A fallback is asked
    /// only where the fonts of the text have no glyph, and there letter by
    /// letter, so a font serves what it has and no more. (The samples fontique
    /// keeps of each script do not tell what a font serves: that of Arabic is
    /// its rare signs, which a font with every Arabic letter may lack.) As
    /// hostile as a font of the book: read here, shut in, within
    /// [`MAX_FALLBACK`]. False when it cannot be read or is one too many.
    pub fn register_fallback(&mut self, data: &[u8]) -> bool {
        let (count, bytes) = self.fallbacks;
        let Some(data) = sfnt(data) else {
            return false;
        };
        if count >= MAX_FALLBACKS
            || data.len() > MAX_FALLBACK
            || bytes + data.len() > MAX_FALLBACKS_BYTES
        {
            return false;
        }
        let size = data.len();
        let family = format!("Xylem\u{1}fallback {count}");
        let blob = Blob::new(Arc::new(data.into_owned()));
        let info = FontInfoOverride {
            family_name: Some(&family),
            ..Default::default()
        };
        let registered = self.fonts.collection.register_fonts(blob, Some(info));
        let serves = !registered.is_empty();
        for (id, _) in registered {
            for (script, _) in Script::all_samples() {
                self.fonts
                    .collection
                    .append_fallbacks(*script, std::iter::once(id));
            }
        }
        if serves {
            self.fallbacks = (count + 1, bytes + size);
        }
        serves
    }

    /// Those of `letters`, in their order, that no font registered here has
    /// a glyph for: the book's, Xylem's, the person's and the fallbacks
    /// alike. At most `most` of them.
    pub fn missing(&mut self, letters: &[char], most: usize) -> Vec<char> {
        let collection = &mut self.fonts.collection;
        let ids: Vec<_> = collection.family_ids().collect();
        let mut faces = Vec::new();
        for id in ids {
            let Some(family) = collection.family(id) else {
                continue;
            };
            for face in family.fonts() {
                if let Some(blob) = face.load(Some(&mut self.fonts.source_cache)) {
                    faces.push((blob, face.charmap_index()));
                }
            }
        }
        let maps: Vec<_> = faces
            .iter()
            .filter_map(|(blob, index)| index.charmap(blob.as_ref()))
            .collect();
        letters
            .iter()
            .copied()
            .filter(|&c| !maps.iter().any(|map| map.map(c).is_some()))
            .take(most)
            .collect()
    }
}

impl Fonts {
    /// A font of the book, as one of its sheets declares it: under the
    /// family the sheet names, with its weight and slant. False when the
    /// file is not a font that can be read.
    pub fn register_face(&mut self, data: &[u8], family: &str, weight: u16, italic: bool) -> bool {
        let Some(data) = sfnt(data) else {
            return false;
        };
        if data.len() > MAX_FONT {
            return false;
        }
        let blob = Blob::new(Arc::new(data.into_owned()));
        let info = FontInfoOverride {
            family_name: Some(family),
            weight: Some(FontWeight::new(f32::from(weight))),
            style: Some(if italic {
                FontStyle::Italic
            } else {
                FontStyle::Normal
            }),
            ..Default::default()
        };
        !self
            .fonts
            .collection
            .register_fonts(blob, Some(info))
            .is_empty()
    }
}

impl Fonts {
    /// A font file of family `n` of those the person chose (`book_fonts`),
    /// under a name of Xylem's own, [`chosen_family`], so that no family of
    /// the book is taken for it. Its weight and slant are its own. As
    /// hostile as a font of the book: read here, shut in, within
    /// [`MAX_FONT`]. False when it is not a font that can be read.
    pub fn register_chosen(&mut self, data: &[u8], n: usize) -> bool {
        let Some(data) = sfnt(data) else {
            return false;
        };
        if data.len() > MAX_FONT {
            return false;
        }
        let family = chosen_family(n);
        let blob = Blob::new(Arc::new(data.into_owned()));
        let info = FontInfoOverride {
            family_name: Some(&family),
            ..Default::default()
        };
        !self
            .fonts
            .collection
            .register_fonts(blob, Some(info))
            .is_empty()
    }
}

/// The name family `n` of those the person chose is registered under: no
/// sheet of a book names it (a book's families are kept in lowercase, and
/// this one has a character no CSS name has unquoted).
pub fn chosen_family(n: usize) -> String {
    format!("Xylem\u{1}chosen {n}")
}

/// Undoes the obfuscation of a font (not DRM: its key is in the book). IDPF:
/// the first 1040 bytes XOR the SHA-1 of the book's identifier, its white
/// space taken out. Adobe: the first 1024 bytes XOR the 16 bytes of the
/// identifier's UUID. False when the algorithm or the key is not known.
pub fn deobfuscate(data: &mut [u8], algorithm: &str, identifier: &str) -> bool {
    use sha1::Digest;
    let (key, count): (Vec<u8>, usize) = match algorithm {
        "http://www.idpf.org/2008/embedding" => {
            let id: String = identifier
                .chars()
                .filter(|c| !matches!(c, ' ' | '\t' | '\r' | '\n'))
                .collect();
            (sha1::Sha1::digest(id.as_bytes()).to_vec(), 1040)
        }
        "http://ns.adobe.com/pdf/enc#RC" => {
            let hex: String = identifier
                .trim()
                .trim_start_matches("urn:uuid:")
                .chars()
                .filter(char::is_ascii_hexdigit)
                .collect();
            if hex.len() != 32 {
                return false;
            }
            let key = (0..16)
                .filter_map(|i| u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok())
                .collect::<Vec<u8>>();
            (key, 1024)
        }
        _ => return false,
    };
    if key.is_empty() {
        return false;
    }
    for (i, byte) in data.iter_mut().take(count).enumerate() {
        *byte ^= key[i % key.len()];
    }
    true
}

/// A font as TrueType or OpenType: as it is, or unpacked from a WOFF or a
/// WOFF2 ([`super::woff2`]). `None` for anything else.
pub fn sfnt(data: &[u8]) -> Option<Cow<'_, [u8]>> {
    match data.get(..4)? {
        [0, 1, 0, 0] | b"true" | b"OTTO" | b"ttcf" => Some(Cow::Borrowed(data)),
        b"wOFF" => woff(data).map(Cow::Owned),
        b"wOF2" => super::woff2::unpack(data).map(Cow::Owned),
        _ => None,
    }
}

fn u16_at(d: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(d.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(d: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_be_bytes(d.get(at..at + 4)?.try_into().ok()?))
}

/// A WOFF unpacked into the font it holds: each table inflated (zlib) or
/// copied, within [`MAX_TABLES`] and [`MAX_FONT`].
fn woff(d: &[u8]) -> Option<Vec<u8>> {
    let flavor = u32_at(d, 4)?;
    let tables = usize::from(u16_at(d, 12)?);
    if tables == 0 || tables > MAX_TABLES {
        return None;
    }
    let mut dir = Vec::with_capacity(tables);
    let mut total = 12 + 16 * tables;
    for t in 0..tables {
        let at = 44 + 20 * t;
        let tag = u32_at(d, at)?;
        let offset = u32_at(d, at + 4)? as usize;
        let packed = u32_at(d, at + 8)? as usize;
        let length = u32_at(d, at + 12)? as usize;
        let checksum = u32_at(d, at + 16)?;
        if packed > length || offset.checked_add(packed)? > d.len() || length > MAX_FONT {
            return None;
        }
        total = total.checked_add(length.next_multiple_of(4))?;
        if total > MAX_FONT {
            return None;
        }
        dir.push((tag, offset, packed, length, checksum));
    }
    let mut out = Vec::with_capacity(total);
    out.extend_from_slice(&flavor.to_be_bytes());
    out.extend_from_slice(&(tables as u16).to_be_bytes());
    let power = 1usize << (usize::BITS - 1 - tables.leading_zeros());
    let range = (power * 16) as u16;
    out.extend_from_slice(&range.to_be_bytes());
    out.extend_from_slice(&(power.trailing_zeros() as u16).to_be_bytes());
    out.extend_from_slice(&((tables * 16) as u16 - range).to_be_bytes());
    let mut at = 12 + 16 * tables;
    for &(tag, _, _, length, checksum) in &dir {
        out.extend_from_slice(&tag.to_be_bytes());
        out.extend_from_slice(&checksum.to_be_bytes());
        out.extend_from_slice(&(at as u32).to_be_bytes());
        out.extend_from_slice(&(length as u32).to_be_bytes());
        at += length.next_multiple_of(4);
    }
    for &(_, offset, packed, length, _) in &dir {
        let raw = &d[offset..offset + packed];
        if packed == length {
            out.extend_from_slice(raw);
        } else {
            let mut table = Vec::with_capacity(length);
            flate2::read::ZlibDecoder::new(raw)
                .take(length as u64 + 1)
                .read_to_end(&mut table)
                .ok()?;
            if table.len() != length {
                return None;
            }
            out.extend_from_slice(&table);
        }
        out.resize(out.len().next_multiple_of(4), 0);
    }
    Some(out)
}

impl Default for Fonts {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use std::io::Write;

    pub const BOLD: &[u8] = NOTO_SERIF[2];

    /// A WOFF of `font`, its tables packed with zlib.
    pub fn woff_of(font: &[u8]) -> Vec<u8> {
        let tables = usize::from(u16_at(font, 4).unwrap());
        let mut dir = Vec::new();
        let mut data = Vec::new();
        let start = 44 + 20 * tables;
        for t in 0..tables {
            let rec = 12 + 16 * t;
            let tag = u32_at(font, rec).unwrap();
            let checksum = u32_at(font, rec + 4).unwrap();
            let offset = u32_at(font, rec + 8).unwrap() as usize;
            let length = u32_at(font, rec + 12).unwrap() as usize;
            let raw = &font[offset..offset + length];
            let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
            z.write_all(raw).unwrap();
            let packed = z.finish().unwrap();
            let packed = if packed.len() < length {
                packed
            } else {
                raw.to_vec()
            };
            dir.push((tag, start + data.len(), packed.len(), length, checksum));
            data.extend_from_slice(&packed);
            data.resize(data.len().next_multiple_of(4), 0);
        }
        let mut out = Vec::new();
        out.extend_from_slice(b"wOFF");
        out.extend_from_slice(&font[..4]);
        out.extend_from_slice(&((start + data.len()) as u32).to_be_bytes());
        out.extend_from_slice(&(tables as u16).to_be_bytes());
        out.resize(44, 0);
        for (tag, offset, packed, length, checksum) in dir {
            for n in [tag, offset as u32, packed as u32, length as u32, checksum] {
                out.extend_from_slice(&n.to_be_bytes());
            }
        }
        out.extend_from_slice(&data);
        out
    }

    #[test]
    fn a_woff_unpacks_into_the_font_it_holds() {
        let w = woff_of(BOLD);
        assert!(w.len() < BOLD.len(), "packed");
        let font = sfnt(&w).unwrap();
        // The same tables, with the same bytes.
        let tables = usize::from(u16_at(BOLD, 4).unwrap());
        assert_eq!(u16_at(&font, 4), Some(tables as u16));
        for t in 0..tables {
            let (a, b) = (12 + 16 * t, 12 + 16 * t);
            let tag = u32_at(BOLD, a).unwrap();
            assert_eq!(u32_at(&font, b), Some(tag));
            let len = u32_at(BOLD, a + 12).unwrap() as usize;
            let (oa, ob) = (
                u32_at(BOLD, a + 8).unwrap() as usize,
                u32_at(&font, b + 8).unwrap() as usize,
            );
            assert_eq!(&BOLD[oa..oa + len], &font[ob..ob + len], "table {t}");
        }
        let mut fonts = Fonts::new();
        assert!(fonts.register_face(&w, "from woff", 400, false));
        // What is not a font, and a WOFF that lies, are refused.
        assert!(!fonts.register_face(b"not a font at all", "x", 400, false));
        let mut lying = w.clone();
        lying[44 + 8..44 + 12].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(sfnt(&lying).is_none());
        assert!(sfnt(b"wOF2 and the rest").is_none());
        assert!(sfnt(&super::super::woff2::tests::woff2_of(BOLD)).is_some());
    }

    #[test]
    fn letters_no_font_has_are_missing_until_a_fallback_brings_them() {
        let mut fonts = Fonts::new();
        // Noto Serif has Latin, Greek and Cyrillic, and no Devanagari or Han.
        let letters = ['é', 'α', 'ж', 'क', '中'];
        assert_eq!(fonts.missing(&letters, 9), ['क', '中']);
        assert_eq!(fonts.missing(&letters, 1), ['क']);
        // What is not a font is no fallback; a font is, up to the ceiling.
        assert!(!fonts.register_fallback(b"not a font at all"));
        assert!(!fonts.register_fallback(&vec![0; MAX_FALLBACK + 1]));
        for _ in 0..MAX_FALLBACKS {
            assert!(fonts.register_fallback(BOLD));
        }
        assert!(!fonts.register_fallback(BOLD), "one too many");
        // A fallback with none of the letters leaves them missing.
        assert_eq!(fonts.missing(&letters, 9), ['क', '中']);
    }

    #[test]
    fn obfuscated_fonts_come_back() {
        let id = " urn:uuid:12345678-9abc-def0-1234-56789abcdef0 ";
        for algorithm in OBFUSCATIONS {
            let mut data = BOLD.to_vec();
            assert!(deobfuscate(&mut data, algorithm, id));
            assert_ne!(data[..16], BOLD[..16], "{algorithm}");
            assert_eq!(data[2000..], BOLD[2000..], "only the start");
            assert!(deobfuscate(&mut data, algorithm, id));
            assert_eq!(data, BOLD, "{algorithm}");
        }
        assert!(!deobfuscate(&mut [0; 4], "http://other", id));
        assert!(!deobfuscate(&mut [0; 4], OBFUSCATIONS[1], "not a uuid"));
    }
}
