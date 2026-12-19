//! Checking a file against a hash (`H`, docs/plans/swiss-knife.md): the
//! hash someone pasted, or the one a checksum file beside it gives.
//!
//! What is pasted and what a checksum file holds are text from outside. Only
//! a hash is taken from them, and it has to be hexadecimal digits of a
//! length a known hash has. A name in a checksum file is only compared with
//! the name of the file being checked: it is never opened nor followed.

use std::io::Read;
use std::path::{Path, PathBuf};

use sha2::Digest;

/// The most of a checksum file that is read, and the most entries taken.
const MAX_FILE: u64 = 4 << 20;
const MAX_ENTRIES: usize = 100_000;
const MAX_LINE: usize = 8192;

/// A hash this checks. MD5 is told apart only to say it is not checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Algo {
    Sha1,
    Sha224,
    Sha256,
    Sha384,
    Sha512,
}

impl Algo {
    pub fn name(self) -> &'static str {
        match self {
            Algo::Sha1 => "SHA-1",
            Algo::Sha224 => "SHA-224",
            Algo::Sha256 => "SHA-256",
            Algo::Sha384 => "SHA-384",
            Algo::Sha512 => "SHA-512",
        }
    }

    /// The hash that has this many bytes.
    fn of_len(bytes: usize) -> Option<Algo> {
        Some(match bytes {
            20 => Algo::Sha1,
            28 => Algo::Sha224,
            32 => Algo::Sha256,
            48 => Algo::Sha384,
            64 => Algo::Sha512,
            _ => return None,
        })
    }

    /// The hash a label of a checksum file names: `SHA256`, `sha2-256`.
    fn of_label(label: &str) -> Option<Algo> {
        let l: String = label
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_ascii_lowercase();
        Some(match l.as_str() {
            "sha1" => Algo::Sha1,
            "sha224" | "sha2224" => Algo::Sha224,
            "sha256" | "sha2256" => Algo::Sha256,
            "sha384" | "sha2384" => Algo::Sha384,
            "sha512" | "sha2512" => Algo::Sha512,
            _ => return None,
        })
    }
}

/// Why a text is not a hash to check against.
pub const NOT_A_HASH: &str = "That is not a hash: SHA-256 has 64 hexadecimal digits \
     (SHA-1 40, SHA-512 128)";
pub const MD5: &str = "MD5 is not checked: two different files can be made to have the same \
     one. Use the SHA-256";

/// The bytes of a text of hexadecimal digits, of either case.
fn unhex(text: &str) -> Option<Vec<u8>> {
    if !text.len().is_multiple_of(2) || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).ok())
        .collect()
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A hash of known length in `text`, which is only digits.
fn hash_of(text: &str) -> Result<(Algo, Vec<u8>), &'static str> {
    let bytes = unhex(text).ok_or(NOT_A_HASH)?;
    if bytes.len() == 16 {
        return Err(MD5);
    }
    Algo::of_len(bytes.len())
        .map(|algo| (algo, bytes))
        .ok_or(NOT_A_HASH)
}

/// The hash in what was pasted: the digits alone, with spaces around, with
/// a label before them (`sha256:…`, `SHA256=…`), or a whole line of a
/// checksum file, whose first word is the hash.
pub fn pasted(text: &str) -> Result<(Algo, Vec<u8>), &'static str> {
    let mut first_error = None;
    for word in text.split_whitespace().take(8) {
        let digits = word.rsplit([':', '=']).next().unwrap_or(word);
        match hash_of(digits) {
            Ok(found) => return Ok(found),
            Err(MD5) => return Err(MD5),
            Err(e) => first_error = first_error.or(Some(e)),
        }
    }
    Err(first_error.unwrap_or(NOT_A_HASH))
}

/// One line of a checksum file: a hash, and the name it is of, when the
/// line gives one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub algo: Algo,
    pub hash: Vec<u8>,
    pub name: Option<String>,
}

/// The entries of a checksum file. Lines it does not understand are passed
/// over. The forms read:
///
/// - `sha256sum`: `<hash>  <name>`, or `<hash> *<name>`; a line that starts
///   with `\` has `\\` and `\n` in its name;
/// - BSD and `openssl`: `SHA256 (<name>) = <hash>`, `SHA2-256(<name>)= <hash>`;
/// - a hash alone, as a `.sha256` of one file often is.
pub fn entries(data: &[u8]) -> Vec<Entry> {
    let text = String::from_utf8_lossy(data);
    let mut out = Vec::new();
    for line in text.lines() {
        if out.len() >= MAX_ENTRIES {
            break;
        }
        let line = line.trim_end_matches('\r').trim_start_matches('\u{feff}');
        if line.len() > MAX_LINE || line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(entry) = bsd_line(line).or_else(|| gnu_line(line)) {
            out.push(entry);
        }
    }
    out
}

fn gnu_line(line: &str) -> Option<Entry> {
    let (escaped, line) = match line.strip_prefix('\\') {
        Some(rest) => (true, rest),
        None => (false, line),
    };
    let line = line.trim_start();
    let end = line.find(char::is_whitespace).unwrap_or(line.len());
    let (algo, hash) = hash_of(&line[..end]).ok()?;
    // One space, then a space (text) or `*` (binary), then the name.
    let rest = &line[end..];
    let name = rest
        .strip_prefix(' ')
        .map(|r| r.strip_prefix([' ', '*']).unwrap_or(r))
        .or_else(|| rest.strip_prefix('\t'))
        .map(str::trim_end)
        .filter(|n| !n.is_empty())
        .map(|n| {
            if escaped {
                n.replace("\\n", "\n").replace("\\\\", "\\")
            } else {
                n.to_string()
            }
        });
    Some(Entry { algo, hash, name })
}

fn bsd_line(line: &str) -> Option<Entry> {
    let open = line.find('(')?;
    let algo = Algo::of_label(&line[..open])?;
    let eq = line.rfind('=')?;
    let close = line[..eq].rfind(')')?;
    let (found, hash) = hash_of(line[eq + 1..].trim()).ok()?;
    (found == algo && close > open).then(|| Entry {
        algo,
        hash,
        name: Some(line[open + 1..close].to_string()),
    })
}

/// The entry of a checksum file for the file called `name`: one whose name
/// is that name, with or without folders before it (`./iso/a.iso`,
/// `iso\a.iso`); or the only entry of the file, when that one has no name.
/// The strongest hash is taken when the name has more than one.
pub fn entry_for<'a>(entries: &'a [Entry], name: &str) -> Option<&'a Entry> {
    let last = |n: &str| n.rsplit(['/', '\\']).next().unwrap_or(n).to_string();
    let named = entries
        .iter()
        .filter(|e| e.name.as_deref().is_some_and(|n| last(n) == name))
        .max_by_key(|e| e.hash.len());
    named.or_else(|| match entries {
        [only] if only.name.is_none() => Some(only),
        _ => None,
    })
}

/// The checksum files looked for, for a file called `name`, in the order
/// they are tried: those of the file alone, then those of the folder.
pub fn candidates(name: &str) -> Vec<String> {
    let mut out: Vec<String> = [
        "sha256",
        "sha256sum",
        "sha512",
        "sha512sum",
        "sha1",
        "sha1sum",
        "sha256.txt",
        "sha512.txt",
    ]
    .iter()
    .map(|ext| format!("{name}.{ext}"))
    .collect();
    out.extend(
        [
            "SHA256SUMS",
            "SHA256SUMS.txt",
            "sha256sums",
            "sha256sums.txt",
            "sha256sum.txt",
            "SHA512SUMS",
            "SHA512SUMS.txt",
            "sha512sums",
            "sha512sums.txt",
            "sha512sum.txt",
            "SHA1SUMS",
            "sha1sums.txt",
            "CHECKSUMS",
            "CHECKSUMS.txt",
            "CHECKSUM",
            "checksums.txt",
            "checksum.txt",
        ]
        .map(String::from),
    );
    out
}

/// What a file is to be checked against, and where that came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expected {
    pub algo: Algo,
    pub hash: Vec<u8>,
    /// `the value pasted`, or the name of the checksum file.
    pub from: String,
}

/// The entries of the checksum file at `path`: a regular file, read up to
/// [`MAX_FILE`]. `None`: it cannot be read.
pub fn read(path: &Path) -> Option<Vec<Entry>> {
    let opened = crate::viewer::open_regular(path).ok()?;
    let mut data = Vec::new();
    opened.take(MAX_FILE).read_to_end(&mut data).ok()?;
    Some(entries(&data))
}

/// Looks beside `file` for a checksum file that has its hash. Each one is a
/// regular file, read up to [`MAX_FILE`].
pub fn beside(file: &Path) -> Option<Expected> {
    let name = file.file_name()?.to_str()?;
    let dir = file.parent()?;
    for candidate in candidates(name) {
        let path: PathBuf = dir.join(&candidate);
        // The file itself is not its own checksum file.
        if path == file {
            continue;
        }
        let Some(listed) = read(&path) else {
            continue;
        };
        if let Some(entry) = entry_for(&listed, name) {
            return Some(Expected {
                algo: entry.algo,
                hash: entry.hash.clone(),
                from: candidate,
            });
        }
    }
    None
}

/// A hash being computed.
pub enum Hasher {
    Sha1(sha1::Sha1),
    Sha224(sha2::Sha224),
    Sha256(sha2::Sha256),
    Sha384(sha2::Sha384),
    Sha512(sha2::Sha512),
}

impl Hasher {
    pub fn new(algo: Algo) -> Self {
        match algo {
            Algo::Sha1 => Hasher::Sha1(sha1::Sha1::new()),
            Algo::Sha224 => Hasher::Sha224(sha2::Sha224::new()),
            Algo::Sha256 => Hasher::Sha256(sha2::Sha256::new()),
            Algo::Sha384 => Hasher::Sha384(sha2::Sha384::new()),
            Algo::Sha512 => Hasher::Sha512(sha2::Sha512::new()),
        }
    }

    pub fn update(&mut self, piece: &[u8]) {
        match self {
            Hasher::Sha1(h) => h.update(piece),
            Hasher::Sha224(h) => h.update(piece),
            Hasher::Sha256(h) => h.update(piece),
            Hasher::Sha384(h) => h.update(piece),
            Hasher::Sha512(h) => h.update(piece),
        }
    }

    pub fn finish(self) -> Vec<u8> {
        match self {
            Hasher::Sha1(h) => h.finalize().to_vec(),
            Hasher::Sha224(h) => h.finalize().to_vec(),
            Hasher::Sha256(h) => h.finalize().to_vec(),
            Hasher::Sha384(h) => h.finalize().to_vec(),
            Hasher::Sha512(h) => h.finalize().to_vec(),
        }
    }
}

/// The hash of the file at `path`, read in pieces: `read` is told the bytes
/// of each, and `stop` ends the reading with an error.
pub fn of_file(
    path: &Path,
    algo: Algo,
    read: &dyn Fn(u64),
    stop: &dyn Fn() -> bool,
) -> std::io::Result<Vec<u8>> {
    let mut file = crate::viewer::open_regular(path)?;
    let mut hasher = Hasher::new(algo);
    let mut piece = vec![0; 1 << 20];
    loop {
        if stop() {
            return Err(std::io::Error::other("stopped"));
        }
        match file.read(&mut piece) {
            Ok(0) => return Ok(hasher.finish()),
            Ok(n) => {
                hasher.update(&piece[..n]);
                read(n as u64);
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ABC: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    const EMPTY: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";

    #[test]
    fn what_is_pasted_is_a_hash_only_if_it_is_digits_of_a_known_length() {
        let sha256 = |text: &str| pasted(text).map(|(algo, hash)| (algo, hex(&hash)));
        assert_eq!(sha256(ABC), Ok((Algo::Sha256, ABC.into())));
        assert_eq!(
            sha256(&format!("  {}\n", ABC.to_uppercase())),
            Ok((Algo::Sha256, ABC.into()))
        );
        assert_eq!(
            sha256(&format!("sha256:{ABC}")),
            Ok((Algo::Sha256, ABC.into()))
        );
        assert_eq!(
            sha256(&format!("SHA256 = {ABC}")),
            Ok((Algo::Sha256, ABC.into()))
        );
        // A whole line of a checksum file: its first word.
        assert_eq!(
            sha256(&format!("{ABC}  a.iso")),
            Ok((Algo::Sha256, ABC.into()))
        );
        assert_eq!(pasted(&"a".repeat(40)).map(|f| f.0), Ok(Algo::Sha1));
        assert_eq!(pasted(&"a".repeat(128)).map(|f| f.0), Ok(Algo::Sha512));
        assert_eq!(pasted(&"a".repeat(32)), Err(MD5));
        let odd = [
            String::new(),
            "abc".into(),
            ABC[1..].to_string(),
            "$(rm -rf ~)".into(),
            format!("{}g", &ABC[1..]),
            "é".repeat(32),
        ];
        for not in odd {
            assert_eq!(pasted(&not), Err(NOT_A_HASH), "{not}");
        }
    }

    #[test]
    fn a_checksum_file_is_read_in_the_forms_the_tools_write() {
        let data = format!(
            "# made by hand\n\
             {ABC}  a.iso\r\n\
             {EMPTY} *sub/b with spaces.bin\n\
             \\{ABC}  two\\nlines\\\\x\n\
             SHA256 (c.txt) = {EMPTY}\n\
             SHA2-256(d (1).txt)= {ABC}\n\
             {}  old.md5\n\
             not a line\n\
             SHA256 (short) = abc\n\
             SHA512 (wrong length) = {ABC}\n\
             {ABC}\n",
            "a".repeat(32)
        );
        let got = entries(data.as_bytes());
        let names: Vec<Option<&str>> = got.iter().map(|e| e.name.as_deref()).collect();
        assert_eq!(
            names,
            [
                Some("a.iso"),
                Some("sub/b with spaces.bin"),
                Some("two\nlines\\x"),
                Some("c.txt"),
                Some("d (1).txt"),
                None
            ]
        );
        assert_eq!(hex(&got[1].hash), EMPTY);
        assert!(got.iter().all(|e| e.algo == Algo::Sha256));
        // Found by its name, with or without the folders before it.
        assert_eq!(
            entry_for(&got, "a.iso").map(|e| hex(&e.hash)).as_deref(),
            Some(ABC)
        );
        assert_eq!(
            entry_for(&got, "b with spaces.bin")
                .map(|e| hex(&e.hash))
                .as_deref(),
            Some(EMPTY)
        );
        assert_eq!(entry_for(&got, "iso"), None);
        assert_eq!(entry_for(&got, "missing.iso"), None);
        // A hash alone is that of the file only when it is the only one.
        let alone = entries(format!("{EMPTY}\n").as_bytes());
        assert_eq!(
            entry_for(&alone, "anything")
                .map(|e| hex(&e.hash))
                .as_deref(),
            Some(EMPTY)
        );
        // Two hashes for one name: the longer one.
        let two = entries(format!("{}  a\n{}  a\n", "b".repeat(40), "c".repeat(128)).as_bytes());
        assert_eq!(entry_for(&two, "a").map(|e| e.algo), Some(Algo::Sha512));
    }

    #[test]
    fn a_hostile_checksum_file_gives_hashes_and_nothing_else() {
        // A long line, bytes that are not text, and too many lines.
        let mut data = format!("{}  {}\n", ABC, "n".repeat(MAX_LINE)).into_bytes();
        data.extend_from_slice(b"\xff\xfe\x00 garbage\n");
        data.extend(format!("{ABC}  ../../etc/passwd\n").bytes());
        let got = entries(&data);
        assert_eq!(got.len(), 1);
        // A name with folders is only compared by its last part.
        assert!(entry_for(&got, "passwd").is_some());
        let many = format!("{ABC}  x\n").repeat(MAX_ENTRIES + 10);
        assert_eq!(entries(many.as_bytes()).len(), MAX_ENTRIES);
    }

    #[test]
    fn the_hash_of_a_file_is_found_beside_it_and_computed() {
        let tmp = crate::testing::tempdir();
        let file = tmp.path().join("a.iso");
        std::fs::write(&file, "abc").unwrap();
        assert_eq!(beside(&file), None);
        // The checksum file of the folder, then the one of the file alone,
        // which comes first.
        std::fs::write(
            tmp.path().join("SHA256SUMS"),
            format!("{EMPTY}  other\n{ABC}  a.iso\n"),
        )
        .unwrap();
        let found = beside(&file).unwrap();
        assert_eq!(
            (found.algo, hex(&found.hash), found.from.as_str()),
            (Algo::Sha256, ABC.into(), "SHA256SUMS")
        );
        std::fs::write(tmp.path().join("a.iso.sha256"), format!("{EMPTY}\n")).unwrap();
        assert_eq!(beside(&file).unwrap().from, "a.iso.sha256");
        // A folder with the name of a checksum file is not read.
        let other = tmp.path().join("b.iso");
        std::fs::write(&other, "abc").unwrap();
        std::fs::create_dir(tmp.path().join("b.iso.sha256")).unwrap();
        assert_eq!(beside(&other), None);

        let read = std::cell::Cell::new(0);
        let hash = of_file(&file, Algo::Sha256, &|n| read.set(read.get() + n), &|| {
            false
        })
        .unwrap();
        assert_eq!((hex(&hash), read.get()), (ABC.to_string(), 3));
        assert!(of_file(&file, Algo::Sha256, &|_| (), &|| true).is_err());
        assert!(of_file(tmp.path(), Algo::Sha256, &|_| (), &|| false).is_err());
        let sha1 = of_file(&file, Algo::Sha1, &|_| (), &|| false).unwrap();
        assert_eq!(hex(&sha1), "a9993e364706816aba3e25717850c26c9cd0d89d");
    }
}
