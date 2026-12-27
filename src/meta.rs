//! What a file says of itself, for seeK's columns: the title, author and
//! pages of a document, the size of a picture and the camera that took it,
//! the tags of a song. Which reader is asked goes by the file's extension
//! alone, so a column on a file of another kind costs nothing; each reader
//! reads only the part of the file it needs, with limits on bytes and time,
//! as everywhere the files are taken as hostile.

use std::io::Read;
use std::path::Path;

/// What a document says of itself.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Doc {
    pub title: Option<String>,
    pub author: Option<String>,
    pub pages: Option<i64>,
}

/// Everything the columns may ask, `None` where the file does not say.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Meta {
    pub title: Option<String>,
    pub author: Option<String>,
    pub pages: Option<i64>,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub camera: Option<String>,
    /// When the photo was taken, written as `modified` is.
    pub taken: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub year: Option<i64>,
    /// Seconds.
    pub duration: Option<f64>,
}

impl Meta {
    /// The value of one of [`COLUMNS`]; `None` for a column it does not
    /// answer, or a field the file does not have.
    pub fn value(&self, column: &str) -> Option<crate::viewer::sql_filter::Value> {
        use crate::viewer::sql_filter::Value;
        let text = |v: &Option<String>| v.clone().map(Value::Text);
        match column.to_ascii_lowercase().as_str() {
            "title" => text(&self.title),
            "author" => text(&self.author),
            "pages" => self.pages.map(Value::Int),
            "width" => self.width.map(Value::Int),
            "height" => self.height.map(Value::Int),
            "camera" => text(&self.camera),
            "taken" => text(&self.taken),
            "artist" => text(&self.artist),
            "album" => text(&self.album),
            "year" => self.year.map(Value::Int),
            "duration" => self.duration.map(Value::Float),
            _ => None,
        }
    }
}

/// The columns [`Meta`] answers.
pub const COLUMNS: &[&str] = &[
    "title", "author", "pages", "width", "height", "camera", "taken", "artist", "album", "year",
    "duration",
];

/// The kinds of file, by what reads them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Pdf,
    Office,
    Epub,
    Mobi,
    Fb2,
    Comic,
    Picture,
    Media,
}

fn kind_of(path: &Path) -> Option<Kind> {
    let name = path.file_name()?.to_str()?.to_ascii_lowercase();
    if name.ends_with(".fb2.zip") {
        return Some(Kind::Fb2);
    }
    let ext = name.rsplit_once('.')?.1;
    Some(match ext {
        "pdf" => Kind::Pdf,
        "docx" | "docm" | "dotx" | "dotm" | "pptx" | "pptm" | "potx" | "potm" | "ppsx" | "xlsx"
        | "xlsm" | "xltx" | "xltm" | "odt" | "ott" | "odp" | "otp" | "ods" | "ots" => Kind::Office,
        "epub" => Kind::Epub,
        "mobi" | "azw" | "azw3" | "prc" => Kind::Mobi,
        "fb2" => Kind::Fb2,
        "cbz" | "cb7" | "cbt" => Kind::Comic,
        "jpg" | "jpeg" | "jpe" | "png" | "gif" | "webp" | "bmp" | "tif" | "tiff" | "dng"
        | "nef" | "cr2" | "arw" | "orf" | "rw2" | "pef" | "srw" => Kind::Picture,
        "mp3" | "flac" | "ogg" | "oga" | "opus" | "m4a" | "m4b" | "mp4" | "m4v" | "mov" => {
            Kind::Media
        }
        _ => return None,
    })
}

/// Reads what `path` says of itself, from this machine's disk. A file of
/// no kind known, or one that cannot be read, says nothing.
pub fn read(path: &Path) -> Meta {
    let Some(kind) = kind_of(path) else {
        return Meta::default();
    };
    if !std::fs::symlink_metadata(path).is_ok_and(|m| m.is_file()) {
        return Meta::default();
    }
    crate::panic_guard::catch(|| read_kind(path, kind))
        .flatten()
        .unwrap_or_default()
}

fn read_kind(path: &Path, kind: Kind) -> Option<Meta> {
    let doc = |d: Doc| Meta {
        title: d.title,
        author: d.author,
        pages: d.pages,
        ..Meta::default()
    };
    Some(match kind {
        Kind::Pdf => doc(crate::viewer::pdf::client::doc_meta(path)?),
        Kind::Office => doc(crate::viewer::office::doc_meta(path)?),
        Kind::Epub => doc(crate::viewer::epub::doc_meta(path)?),
        Kind::Mobi => doc(crate::viewer::epub::mobi::doc_meta(path)?),
        Kind::Fb2 => doc(crate::viewer::epub::fb2::doc_meta(path)?),
        Kind::Comic => doc(crate::viewer::comic::doc_meta(path)?),
        Kind::Picture => picture(path)?,
        Kind::Media => media(path)?,
    })
}

/// Bytes read from the start of a picture: its header, and its EXIF.
const PICTURE_HEAD: u64 = crate::meta_exif::HEAD as u64;

fn picture(path: &Path) -> Option<Meta> {
    let mut head = Vec::new();
    std::fs::File::open(path)
        .ok()?
        .take(PICTURE_HEAD)
        .read_to_end(&mut head)
        .ok()?;
    let size = crate::viewer::image::size_of(&head);
    let (camera, taken) = exif(&head);
    Some(Meta {
        width: size.map(|(w, _)| i64::from(w)),
        height: size.map(|(_, h)| i64::from(h)),
        camera,
        taken,
        ..Meta::default()
    })
}

/// The camera and the date of a photo.
fn exif(head: &[u8]) -> (Option<String>, Option<String>) {
    let exif = crate::meta_exif::read(head);
    (exif.camera, exif.taken)
}

/// The tags and the length of a song or a video, and the picture size of
/// a video ([`crate::meta_audio`]): the reader seeks to the parts it needs.
fn media(path: &Path) -> Option<Meta> {
    let file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    let m = crate::meta_audio::read(&mut std::io::BufReader::new(file), len);
    Some(Meta {
        title: m.title,
        artist: m.artist,
        album: m.album,
        year: m.year,
        duration: m.duration,
        width: m.width,
        height: m.height,
        ..Meta::default()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_reader_goes_by_the_extension() {
        assert_eq!(kind_of(Path::new("a/Book.EPUB")), Some(Kind::Epub));
        assert_eq!(kind_of(Path::new("tale.fb2.zip")), Some(Kind::Fb2));
        assert_eq!(kind_of(Path::new("x.zip")), None);
        assert_eq!(kind_of(Path::new("photo.NEF")), Some(Kind::Picture));
        assert_eq!(kind_of(Path::new("song.opus")), Some(Kind::Media));
        assert_eq!(kind_of(Path::new("README")), None);
    }

    #[test]
    fn documents_say_their_title_author_and_pages() {
        use crate::viewer::office::test_docs::zip;
        let tmp = crate::testing::tempdir();
        let write = |name: &str, bytes: &[u8]| {
            let p = tmp.path().join(name);
            std::fs::write(&p, bytes).unwrap();
            read(&p)
        };
        let core = r#"<cp:coreProperties xmlns:cp="c" xmlns:dc="d"><dc:title>Relatório anual</dc:title><dc:creator>Ana Lima</dc:creator></cp:coreProperties>"#;
        let docx = zip(&[
            ("docProps/core.xml", core),
            (
                "docProps/app.xml",
                "<Properties><Pages>12</Pages></Properties>",
            ),
            ("word/document.xml", "<w:document/>"),
        ]);
        let m = write("r.docx", &docx);
        assert_eq!(m.title.as_deref(), Some("Relatório anual"));
        assert_eq!(m.author.as_deref(), Some("Ana Lima"));
        assert_eq!(m.pages, Some(12));
        let odt = zip(&[(
            "meta.xml",
            r#"<office:document-meta><office:meta><dc:title>Carta</dc:title><meta:initial-creator>Rui</meta:initial-creator><meta:document-statistic meta:page-count="3" meta:word-count="900"/></office:meta></office:document-meta>"#,
        )]);
        let m = write("c.odt", &odt);
        assert_eq!(
            (m.title.as_deref(), m.author.as_deref(), m.pages),
            (Some("Carta"), Some("Rui"), Some(3))
        );
        let epub = zip(&[
            (
                "META-INF/container.xml",
                r#"<container><rootfiles><rootfile full-path="OEBPS/book.opf"/></rootfiles></container>"#,
            ),
            (
                "OEBPS/book.opf",
                r#"<package><metadata xmlns:dc="dc"><dc:title>Dom Casmurro</dc:title><dc:creator>Machado de Assis</dc:creator></metadata><manifest/><spine/></package>"#,
            ),
        ]);
        let m = write("d.epub", &epub);
        assert_eq!(
            (m.title.as_deref(), m.author.as_deref()),
            (Some("Dom Casmurro"), Some("Machado de Assis"))
        );
        let cbz = zip(&[
            (
                "ComicInfo.xml",
                "<ComicInfo><Series>Asterix</Series><Number>4</Number><Writer>Goscinny</Writer><PageCount>48</PageCount></ComicInfo>",
            ),
            ("001.jpg", "x"),
        ]);
        let m = write("a.cbz", &cbz);
        assert_eq!(
            (m.title.as_deref(), m.author.as_deref(), m.pages),
            (Some("Asterix #4"), Some("Goscinny"), Some(48))
        );
        // A file named as one and not one: nothing, and no panic.
        assert_eq!(write("bad.docx", b"not a zip"), Meta::default());
        assert_eq!(write("bad.epub", b"PK\x03\x04 broken"), Meta::default());
    }

    #[test]
    fn a_photo_says_its_camera_and_when_it_was_taken() {
        // A TIFF of one IFD: Make, Model and DateTime, the strings after it.
        let mut b = b"II*\0".to_vec();
        b.extend_from_slice(&8u32.to_le_bytes());
        let strings: [(u16, &[u8]); 3] = [
            (0x010F, b"Canon\0"),
            (0x0110, b"Canon EOS 80D\0"),
            (0x0132, b"2024:03:01 10:20:30\0"),
        ];
        b.extend_from_slice(&(strings.len() as u16).to_le_bytes());
        let mut at = 8 + 2 + 12 * strings.len() as u32 + 4;
        let mut data = Vec::new();
        for (tag, text) in strings {
            b.extend_from_slice(&tag.to_le_bytes());
            b.extend_from_slice(&2u16.to_le_bytes());
            b.extend_from_slice(&(text.len() as u32).to_le_bytes());
            b.extend_from_slice(&at.to_le_bytes());
            at += text.len() as u32;
            data.extend_from_slice(text);
        }
        b.extend_from_slice(&0u32.to_le_bytes());
        b.extend_from_slice(&data);
        let tmp = crate::testing::tempdir();
        let p = tmp.path().join("shot.tif");
        std::fs::write(&p, &b).unwrap();
        let m = read(&p);
        assert_eq!(m.camera.as_deref(), Some("Canon EOS 80D"));
        assert_eq!(m.taken.as_deref(), Some("2024-03-01 10:20:30"));
    }

    #[test]
    fn a_song_says_its_tags() {
        // An ID3v2.3 tag with a title and an artist, in Latin-1.
        let frame = |id: &[u8], text: &str| {
            let mut f = id.to_vec();
            f.extend_from_slice(&(text.len() as u32 + 1).to_be_bytes());
            f.extend_from_slice(&[0, 0, 0]);
            f.extend_from_slice(text.as_bytes());
            f
        };
        let mut frames = frame(b"TIT2", "Garota de Ipanema");
        frames.extend(frame(b"TPE1", "Tom Jobim"));
        frames.extend(frame(b"TYER", "1962"));
        let mut b = b"ID3\x03\0\0".to_vec();
        let n = frames.len() as u32;
        b.extend_from_slice(&[
            (n >> 21) as u8 & 0x7f,
            (n >> 14) as u8 & 0x7f,
            (n >> 7) as u8 & 0x7f,
            n as u8 & 0x7f,
        ]);
        b.extend(frames);
        let tmp = crate::testing::tempdir();
        let p = tmp.path().join("song.mp3");
        std::fs::write(&p, &b).unwrap();
        let m = read(&p);
        assert_eq!(m.title.as_deref(), Some("Garota de Ipanema"));
        assert_eq!(m.artist.as_deref(), Some("Tom Jobim"));
        assert_eq!(m.year, Some(1962));
    }

    #[test]
    fn a_picture_says_its_size_and_a_file_of_no_kind_nothing() {
        let tmp = crate::testing::tempdir();
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbImage::new(3, 2)
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let png = png.into_inner();
        let p = tmp.path().join("a.png");
        std::fs::write(&p, &png).unwrap();
        let m = read(&p);
        assert_eq!((m.width, m.height), (Some(3), Some(2)));
        let q = tmp.path().join("a.txt");
        std::fs::write(&q, "x").unwrap();
        assert_eq!(read(&q), Meta::default());
        assert_eq!(read(&tmp.path().join("gone.png")), Meta::default());
    }
}
