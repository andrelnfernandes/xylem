//! The fonts the person may set a book in, besides its own and Noto Serif:
//! the families of the `book_fonts` option, each found as its files. The
//! viewer never reads into a font: a family's files come from `fc-match`
//! (fontconfig, a program of its own, where there is one), or are the paths
//! the person wrote; their bytes go to the book's process, shut in, which
//! reads them as it reads the book's own fonts
//! (docs/plans/viewer-ebook-graphic.md, "A escolha da fonte").

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;

use super::protocol::{MAX_FACE, MAX_FAMILIES};

/// The entries of `book_fonts`, for the books opened from now on.
static WANTED: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Sets the entries of `book_fonts` (as `pdf_sandbox` is set: before a
/// file is opened).
pub fn set_wanted(entries: &[String]) {
    let mut wanted = WANTED.lock().unwrap_or_else(|e| e.into_inner());
    if *wanted != entries {
        *wanted = entries.to_vec();
    }
}

/// The entries of `book_fonts`.
pub fn wanted() -> Vec<String> {
    WANTED.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// A family the person chose, as found: the name it is shown by, and the
/// files of its styles (at most four: regular, italic, bold, bold italic).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Family {
    pub name: String,
    pub files: Vec<PathBuf>,
}

/// The families of `entries` found on this machine, in their order, and the
/// entries that were not. An entry is a family's name, or the path of a
/// `.ttf`, `.otf` or `.ttc` file (`~/` for the home folder). Past
/// [`MAX_FAMILIES`], the rest are left out unsaid.
pub fn find(entries: &[String]) -> (Vec<Family>, Vec<String>) {
    let mut found = Vec::new();
    let mut missing = Vec::new();
    for entry in entries.iter().take(MAX_FAMILIES) {
        let entry = entry.trim();
        if entry.is_empty() {
            continue;
        }
        let family = if is_path(entry) {
            from_path(entry)
        } else {
            from_fontconfig(entry)
        };
        match family {
            Some(f) => found.push(f),
            None => missing.push(entry.to_string()),
        }
    }
    (found, missing)
}

/// Whether an entry is the path of a file rather than a family's name.
fn is_path(entry: &str) -> bool {
    let lower = entry.to_ascii_lowercase();
    entry.contains('/')
        || entry.contains('\\')
        || [".ttf", ".otf", ".ttc"].iter().any(|e| lower.ends_with(e))
}

/// A family of one file, named by the file.
fn from_path(entry: &str) -> Option<Family> {
    let path = match entry.strip_prefix("~/") {
        Some(rest) => crate::platform::home_dir()?.join(rest),
        None => PathBuf::from(entry),
    };
    if !path.is_file() {
        return None;
    }
    let name = path.file_stem()?.to_string_lossy().into_owned();
    Some(Family {
        name,
        files: vec![path],
    })
}

/// The styles asked of fontconfig, regular first.
const STYLES: [&str; 4] = ["", ":italic", ":bold", ":bold:italic"];

/// A family found by `fc-match`: its regular face must be of the family
/// asked (fontconfig answers with another when there is none); its other
/// styles are kept when they are too, each file once.
fn from_fontconfig(name: &str) -> Option<Family> {
    let mut files: Vec<PathBuf> = Vec::new();
    for (i, style) in STYLES.iter().enumerate() {
        let pattern = format!("{}{style}", escape(name));
        let Some((families, file)) = fc_match(&pattern) else {
            if i == 0 {
                return None;
            }
            continue;
        };
        let same = families
            .split(',')
            .any(|f| f.trim().eq_ignore_ascii_case(name));
        if !same {
            if i == 0 {
                return None;
            }
            continue;
        }
        if !files.contains(&file) {
            files.push(file);
        }
    }
    Some(Family {
        name: name.to_string(),
        files,
    })
}

/// A family's name in a fontconfig pattern: `\`, `-`, `:` and `,` mean
/// something there.
fn escape(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    for c in name.chars() {
        if matches!(c, '\\' | '-' | ':' | ',') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// What `fc-match` answers for `pattern`: the families of the face, and
/// its file. `None` when the program is not there or says nothing of use.
fn fc_match(pattern: &str) -> Option<(String, PathBuf)> {
    let output = Command::new("fc-match")
        .arg("--format=%{family}\n%{file}")
        .arg(pattern)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !output.status.success() || output.stdout.len() > 64 * 1024 {
        return None;
    }
    let text = String::from_utf8(output.stdout).ok()?;
    let (families, file) = text.split_once('\n')?;
    let file = PathBuf::from(file.trim_end_matches('\n'));
    (file.is_absolute() && !families.is_empty()).then(|| (families.to_string(), file))
}

/// The bytes of a font file, for the book's process: a file, of at most
/// [`MAX_FACE`] bytes. Nothing in it is looked at here.
pub fn read(path: &Path) -> Option<Vec<u8>> {
    read_within(path, MAX_FACE)
}

/// The bytes of a font file of at most `most` bytes.
pub fn read_within(path: &Path, most: usize) -> Option<Vec<u8>> {
    let file = std::fs::File::open(path).ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > most as u64 {
        return None;
    }
    let mut data = Vec::with_capacity(meta.len() as usize);
    file.take(most as u64 + 1).read_to_end(&mut data).ok()?;
    (data.len() <= most).then_some(data)
}

/// The font file of this machine that fontconfig gives for `letter`: a
/// serif one where there is one, to go with the text. The pattern is made
/// here from the number of the letter alone, so nothing a book says reaches
/// the command. `None` where there is no `fc-match`; fontconfig answers with
/// some font even when none has the letter, and the book's process is the
/// one to find that out.
pub fn covering(letter: char) -> Option<PathBuf> {
    let pattern = format!("serif:charset={:x}", u32::from(letter));
    fc_match(&pattern).map(|(_, file)| file)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_a_family_of_one_file_and_a_name_not_found_is_said() {
        let dir = tempfile::tempdir().unwrap();
        let font = dir.path().join("My Face.ttf");
        std::fs::write(&font, b"anything").unwrap();
        let entries = vec![
            font.to_string_lossy().into_owned(),
            dir.path().join("gone.otf").to_string_lossy().into_owned(),
            "   ".into(),
            "No Family Is Named Like This 0x5eed".into(),
        ];
        let (found, missing) = find(&entries);
        assert_eq!(
            found,
            [Family {
                name: "My Face".into(),
                files: vec![font.clone()],
            }]
        );
        assert_eq!(missing.len(), 2, "{missing:?}");
        assert!(missing[1].starts_with("No Family"));
        assert_eq!(read(&font).as_deref(), Some(&b"anything"[..]));
        assert_eq!(read(dir.path()), None, "a folder is not a font");
    }

    #[test]
    fn a_name_is_escaped_for_fontconfig() {
        assert_eq!(escape("Noto Serif"), "Noto Serif");
        assert_eq!(escape("A-B:C,D\\"), "A\\-B\\:C\\,D\\\\");
        assert!(is_path("~/fonts/x.TTF") && is_path("C:\\f") && !is_path("Literata"));
    }
}
