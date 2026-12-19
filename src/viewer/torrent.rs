//! A `.torrent` file as a report (docs/plans/swiss-knife.md): what it would
//! download, how big, from which trackers. Nothing is downloaded, and no
//! address or path it names is opened: they are only shown.
//!
//! The file is bencode, read as hostile. It is walked token by token with
//! no recursion: the containers open are a `Vec`, at most [`MAX_DEPTH`]
//! deep; a text never reaches past the end of the file; the tokens, the
//! files and the trackers kept all have a ceiling. The pieces (20 bytes of
//! hash for each) are counted, never copied.

use std::path::Path;

use chrono::DateTime;

use super::doc_events::{DocEvents, Report};

/// Containers open one inside another: a torrent of version 2 nests one for
/// each folder of a path.
const MAX_DEPTH: usize = 64;
/// Tokens read: a torrent of a million files has a few million.
const MAX_TOKENS: usize = 8_000_000;
/// Files listed; the others are counted and added up.
const MAX_FILES: usize = 5_000;
const MAX_TRACKERS: usize = 200;
/// The most of a text of the file that is shown (a name, a comment).
const MAX_TEXT: usize = 500;
const MAX_EVENTS: usize = 100_000;

/// A file called `.torrent` that starts as a bencode dictionary does.
pub fn detect(path: &Path, data: &[u8]) -> bool {
    path.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("torrent"))
        && data.first() == Some(&b'd')
        && data.get(1).is_some_and(u8::is_ascii_digit)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Token<'a> {
    Int(i64),
    Bytes(&'a [u8]),
    List,
    Dict,
    End,
}

/// The next token of `data` at `*at`, which moves past it.
fn token<'a>(data: &'a [u8], at: &mut usize) -> Result<Token<'a>, &'static str> {
    let cut = "the file ends in the middle";
    match *data.get(*at).ok_or(cut)? {
        b'i' => {
            let end = data[*at..]
                .iter()
                .take(24)
                .position(|&b| b == b'e')
                .ok_or("a number with no end")?;
            let text =
                std::str::from_utf8(&data[*at + 1..*at + end]).map_err(|_| "a bad number")?;
            let n = text.parse::<i64>().map_err(|_| "a bad number")?;
            *at += end + 1;
            Ok(Token::Int(n))
        }
        b'l' => {
            *at += 1;
            Ok(Token::List)
        }
        b'd' => {
            *at += 1;
            Ok(Token::Dict)
        }
        b'e' => {
            *at += 1;
            Ok(Token::End)
        }
        b'0'..=b'9' => {
            let colon = data[*at..]
                .iter()
                .take(20)
                .position(|&b| b == b':')
                .ok_or("a text with no length")?;
            let len = std::str::from_utf8(&data[*at..*at + colon])
                .ok()
                .and_then(|t| t.parse::<usize>().ok())
                .ok_or("a bad length")?;
            let start = *at + colon + 1;
            let end = start
                .checked_add(len)
                .filter(|&e| e <= data.len())
                .ok_or(cut)?;
            *at = end;
            Ok(Token::Bytes(&data[start..end]))
        }
        _ => Err("this is not a torrent"),
    }
}

/// A container being read: a list, or a dictionary with the key whose value
/// comes next (`None`: a key comes next).
struct Open<'a> {
    dict: bool,
    key: Option<&'a [u8]>,
    /// A file of the list of files: its length and its path so far.
    length: Option<u64>,
    path: Vec<&'a [u8]>,
}

/// What the report tells.
#[derive(Default)]
struct Torrent<'a> {
    name: Option<&'a [u8]>,
    comment: Option<&'a [u8]>,
    created_by: Option<&'a [u8]>,
    created: Option<i64>,
    piece_length: Option<i64>,
    /// The bytes of the hashes of the pieces: 20 for each.
    pieces: usize,
    /// The length of a torrent of one file.
    length: Option<u64>,
    private: bool,
    version: Option<i64>,
    trackers: Vec<&'a [u8]>,
    more_trackers: usize,
    seeds: Vec<&'a [u8]>,
    files: Vec<(String, u64)>,
    file_count: usize,
    total: u64,
    /// Paths that would leave the folder of the download.
    escaping: usize,
    /// Where the dictionary `info` is in the file: its hash names the torrent.
    info: Option<(usize, usize)>,
}

fn shown(bytes: &[u8]) -> String {
    let text = String::from_utf8_lossy(bytes);
    match text.char_indices().nth(MAX_TEXT) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text.into_owned(),
    }
}

impl<'a> Torrent<'a> {
    /// A file of the torrent: the parts of its path, and its length.
    fn file(&mut self, parts: &[&'a [u8]], length: u64) {
        self.file_count += 1;
        self.total = self.total.saturating_add(length);
        let leaves = |p: &&[u8]| {
            p.is_empty() || *p == b"." || *p == b".." || p.contains(&b'/') || p.contains(&b'\\')
        };
        if parts.is_empty() || parts.iter().any(leaves) {
            self.escaping += 1;
        }
        if self.files.len() < MAX_FILES {
            let path = parts.iter().map(|p| shown(p)).collect::<Vec<_>>().join("/");
            self.files.push((path, length));
        }
    }

    fn tracker(&mut self, address: &'a [u8]) {
        if self.trackers.contains(&address) {
        } else if self.trackers.len() < MAX_TRACKERS {
            self.trackers.push(address);
        } else {
            self.more_trackers += 1;
        }
    }
}

/// Reads the file. `Err`: it is not bencode to its end; what was read until
/// then is in the first part.
fn read(data: &[u8]) -> (Torrent<'_>, Result<(), &'static str>) {
    let mut t = Torrent::default();
    let mut open: Vec<Open<'_>> = Vec::new();
    let mut at = 0;
    let mut info_from = None;
    for _ in 0..MAX_TOKENS {
        let from = at;
        let tok = match token(data, &mut at) {
            Ok(tok) => tok,
            Err(why) => return (t, Err(why)),
        };
        // The keys above this value, from the outermost dictionary in.
        let keys: Vec<&[u8]> = open.iter().filter_map(|o| o.key).collect();
        // A key of a dictionary: kept until its value comes.
        if let Some(top) = open.last_mut()
            && top.dict
            && top.key.is_none()
            && tok != Token::End
        {
            let Token::Bytes(key) = tok else {
                return (t, Err("a key that is not a text"));
            };
            top.key = Some(key);
            continue;
        }
        if open.is_empty() && tok != Token::Dict {
            return (t, Err("this is not a torrent"));
        }
        match tok {
            Token::Dict | Token::List => {
                if open.len() >= MAX_DEPTH {
                    return (t, Err("it is nested too deep"));
                }
                if keys == [b"info".as_slice()] && open.len() == 1 {
                    info_from = Some(from);
                }
                open.push(Open {
                    dict: tok == Token::Dict,
                    key: None,
                    length: None,
                    path: Vec::new(),
                });
                continue;
            }
            Token::End => {
                let Some(closed) = open.pop() else {
                    return (t, Err("this is not a torrent"));
                };
                // One of `info.files`: a dictionary inside the list.
                if closed.dict
                    && keys == [b"info".as_slice(), b"files".as_slice()]
                    && open.len() == 3
                {
                    t.file(&closed.path, closed.length.unwrap_or(0));
                }
                if open.len() == 1 && keys == [b"info".as_slice()] {
                    t.info = info_from.map(|from| (from, at));
                }
                if open.is_empty() {
                    return (t, Ok(()));
                }
            }
            Token::Int(n) => match keys.as_slice() {
                [b"creation date"] => t.created = Some(n),
                [b"info", b"piece length"] => t.piece_length = Some(n),
                [b"info", b"length"] => t.length = u64::try_from(n).ok(),
                [b"info", b"private"] => t.private = n == 1,
                [b"info", b"meta version"] => t.version = Some(n),
                [b"info", b"files", b"length"] => {
                    if let Some(file) = open.last_mut() {
                        file.length = u64::try_from(n).ok();
                    }
                }
                // Version 2: `file tree`, a dictionary for each part of the
                // path, and under an empty key what the file is.
                [b"info", b"file tree", parts @ .., b"", b"length"] => {
                    let parts = parts.to_vec();
                    t.file(&parts, u64::try_from(n).unwrap_or(0));
                }
                _ => {}
            },
            Token::Bytes(text) => match keys.as_slice() {
                [b"announce"] => t.tracker(text),
                [b"announce-list"] => t.tracker(text),
                [b"url-list"] => {
                    if t.seeds.len() < MAX_TRACKERS {
                        t.seeds.push(text);
                    }
                }
                [b"comment"] => t.comment = Some(text),
                [b"created by"] => t.created_by = Some(text),
                [b"info", b"name"] => t.name = Some(text),
                [b"info", b"pieces"] => t.pieces = text.len(),
                [b"info", b"files", b"path"] => {
                    // The list `path` is inside the dictionary of the file.
                    let n = open.len();
                    if n >= 2 && open[n - 2].path.len() < MAX_DEPTH {
                        open[n - 2].path.push(text);
                    }
                }
                _ => {}
            },
        }
        // The value of a key is read: the next token is a key again.
        if let Some(top) = open.last_mut()
            && top.dict
        {
            top.key = None;
        }
    }
    (t, Err("it has too many parts to read"))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The report on the torrent in `data`. It reads nothing but `data`: it is
/// what the process apart runs (`super::report_worker`).
pub fn report(data: &[u8]) -> Result<Report, String> {
    use sha1::Digest;
    let (t, ended) = read(data);
    if t.info.is_none() && t.name.is_none() && t.trackers.is_empty() {
        return Err(match ended {
            Err(why) => format!("Cannot read this torrent: {why}"),
            Ok(()) => "This torrent says nothing of what it holds".into(),
        });
    }
    let size = |n: u64| {
        format!(
            "{} ({} bytes)",
            crate::usage::size(n),
            crate::info::group(n)
        )
    };
    let mut d = DocEvents::new(MAX_EVENTS);
    d.heading(1, "Torrent");
    if let Err(why) = ended {
        d.paragraph(&format!(
            "The file could not be read to its end ({why}): what follows is what was read."
        ));
    }
    if let Some(name) = t.name {
        d.field("Name", &shown(name));
    }
    // One file: its length and its name are those of the torrent.
    let (count, total) = match (t.file_count, t.length) {
        (0, Some(length)) => (1, length),
        (n, _) => (n, t.total),
    };
    d.field("Size", &size(total));
    d.field("Files", &crate::info::group(count as u64));
    if let Some(piece) = t.piece_length.and_then(|p| u64::try_from(p).ok()) {
        let pieces = match t.pieces {
            0 => String::new(),
            bytes => format!(", {} pieces", crate::info::group((bytes / 20) as u64)),
        };
        d.field(
            "Pieces",
            &format!("{} each{pieces}", crate::usage::size(piece)),
        );
    }
    if let Some(version) = t.version {
        d.field("Version", &version.to_string());
    }
    if t.private {
        d.field("Private", "yes: only its own trackers are asked for peers");
    }
    if let Some(when) = t.created.and_then(|s| DateTime::from_timestamp(s, 0)) {
        d.field("Created", &when.format("%Y-%m-%d %H:%M UTC").to_string());
    }
    if let Some(by) = t.created_by {
        d.field("Created by", &shown(by));
    }
    if let Some(comment) = t.comment {
        d.field("Comment", &shown(comment));
    }
    if let Some((from, to)) = t.info {
        let info = &data[from..to];
        if t.pieces > 0 || t.version != Some(2) {
            d.field("Info hash", &hex(&sha1::Sha1::digest(info)));
        }
        if t.version == Some(2) {
            use sha2::Digest as _;
            d.field("Info hash (version 2)", &hex(&sha2::Sha256::digest(info)));
        }
    }
    if t.escaping > 0 {
        d.paragraph(&format!(
            "{} of its paths would leave the folder of the download (a part that is empty, \
             `..`, or has a slash): a program that trusts them writes elsewhere.",
            crate::info::group(t.escaping as u64)
        ));
    }
    if !t.trackers.is_empty() {
        d.heading(2, "Trackers");
        d.start_list(false);
        for tracker in &t.trackers {
            d.item(&shown(tracker));
        }
        d.end_list(false);
        if t.more_trackers > 0 {
            d.paragraph(&format!(
                "And {} more.",
                crate::info::group(t.more_trackers as u64)
            ));
        }
    }
    if !t.seeds.is_empty() {
        d.heading(2, "Web seeds");
        d.start_list(false);
        for seed in &t.seeds {
            d.item(&shown(seed));
        }
        d.end_list(false);
    }
    if !t.files.is_empty() {
        d.heading(2, "Files");
        let rows: Vec<Vec<String>> = t
            .files
            .iter()
            .map(|(path, length)| vec![path.clone(), crate::usage::size(*length)])
            .collect();
        d.table(&["Path".into(), "Size".into()], &rows);
        if t.file_count > t.files.len() {
            d.paragraph(&format!(
                "Only the first {} of {} files are listed.",
                crate::info::group(t.files.len() as u64),
                crate::info::group(t.file_count as u64)
            ));
        }
    }
    Ok(Report {
        cut: d.cut || ended.is_err(),
        events: d.events,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn text(data: &[u8]) -> String {
        let doc = report(data)
            .unwrap()
            .doc(Duration::from_secs(5), 16 << 20, 100);
        (0..doc.line_count())
            .map(|i| doc.line(i).to_string())
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn s(text: &str) -> String {
        format!("{}:{text}", text.len())
    }

    #[test]
    fn a_torrent_of_several_files_says_what_it_would_download() {
        let pieces = "x".repeat(60);
        let info = format!(
            "d{}ld{}i1000e{}l{}{}eed{}i24e{}l{}eee{}{}{}i16384e{}{}e",
            s("files"),
            s("length"),
            s("path"),
            s("docs"),
            s("read me.txt"),
            s("length"),
            s("path"),
            s("a.iso"),
            s("name"),
            s("The Album"),
            s("piece length"),
            s("pieces"),
            s(&pieces),
        );
        let data = format!(
            "d{}{}{}ll{}el{}ee{}{}{}i1700000000e{}{}e",
            s("announce"),
            s("http://tracker.example/announce"),
            s("announce-list"),
            s("http://tracker.example/announce"),
            s("udp://other.example:6969"),
            s("comment"),
            s("a comment"),
            s("creation date"),
            s("info"),
            info,
        );
        let got = text(data.as_bytes());
        for line in [
            "Name: The Album",
            "Size: 1.0 KiB (1,024 bytes)",
            "Files: 2",
            "Pieces: 16.0 KiB each, 3 pieces",
            "Created: 2023-11-14 22:13 UTC",
            "Comment: a comment",
            "http://tracker.example/announce",
            "udp://other.example:6969",
            "docs/read me.txt",
            "a.iso",
        ] {
            assert!(got.contains(line), "{line}\n{got}");
        }
        // The tracker named twice is listed once.
        assert_eq!(
            got.matches("http://tracker.example/announce").count(),
            1,
            "{got}"
        );
        // The hash is of the bytes of `info` as they are in the file.
        use sha1::Digest;
        let hash = hex(&sha1::Sha1::digest(info.as_bytes()));
        assert!(got.contains(&format!("Info hash: {hash}")), "{got}");
        assert!(!got.contains("leave the folder"), "{got}");
    }

    #[test]
    fn a_torrent_of_one_file_and_one_of_version_2() {
        let one = format!(
            "d{}d{}i5000e{}{}{}i1eee",
            s("info"),
            s("length"),
            s("name"),
            s("a.iso"),
            s("private")
        );
        let got = text(one.as_bytes());
        assert!(
            got.contains("Files: 1") && got.contains("5,000 bytes"),
            "{got}"
        );
        assert!(got.contains("Private: yes"), "{got}");

        // `file tree`: a/b.txt of 7 bytes and c of 3.
        let leaf = |n: u32| format!("d0:d{}i{n}eee", s("length"));
        let two = format!(
            "d{}d{}d{}d{}{}e{}{}e{}i2e{}{}ee",
            s("info"),
            s("file tree"),
            s("a"),
            s("b.txt"),
            leaf(7),
            s("c"),
            leaf(3),
            s("meta version"),
            s("name"),
            s("v2"),
        );
        let got = text(two.as_bytes());
        assert!(
            got.contains("Files: 2") && got.contains("(10 bytes)"),
            "{got}"
        );
        assert!(
            got.contains("a/b.txt") && got.contains("Version: 2"),
            "{got}"
        );
        assert!(got.contains("Info hash (version 2): "), "{got}");
    }

    #[test]
    fn hostile_torrents_are_refused_or_told_and_never_followed() {
        // Paths that would leave the folder are counted and said.
        let file = |parts: &[&str]| {
            let path: String = parts.iter().map(|p| s(p)).collect();
            format!("d{}i1e{}l{path}ee", s("length"), s("path"))
        };
        let data = format!(
            "d{}d{}l{}{}{}e{}{}ee",
            s("info"),
            s("files"),
            file(&["..", "..", "etc", "passwd"]),
            file(&["/abs"]),
            file(&["fine.txt"]),
            s("name"),
            s("x"),
        );
        let got = text(data.as_bytes());
        assert!(
            got.contains("2 of its paths would leave the folder"),
            "{got}"
        );

        // Nested past the ceiling, and a text longer than the file.
        let deep = format!("d{}{}", s("info"), "l".repeat(100_000));
        assert!(
            report(deep.as_bytes())
                .err()
                .unwrap()
                .contains("nested too deep")
        );
        let long = format!("d{}d{}99999999999:abc", s("info"), s("name"));
        assert!(
            report(long.as_bytes())
                .err()
                .unwrap()
                .contains("ends in the middle")
        );
        for bad in ["", "d", "i5e", "de", "d4:infoi1ee", "li1ee", "d3:fooe"] {
            assert!(report(bad.as_bytes()).is_err(), "{bad}");
        }
        // Cut in the middle: what was read is shown, and it says so.
        let cut = format!("d{}d{}{}{}l", s("info"), s("name"), s("half"), s("files"));
        let got = text(cut.as_bytes());
        assert!(got.contains("could not be read to its end") && got.contains("Name: half"));
        assert!(report(cut.as_bytes()).unwrap().cut);
        // Control characters of a name do not reach the screen.
        let esc = format!("d{}d{}{}ee", s("info"), s("name"), s("a\x1b[2Jb"));
        assert!(!text(esc.as_bytes()).contains('\x1b'));
    }

    #[test]
    fn only_a_file_called_torrent_that_starts_as_one_is_a_torrent() {
        assert!(detect(Path::new("a.torrent"), b"d8:announce"));
        assert!(detect(Path::new("A.TORRENT"), b"d4:info"));
        assert!(!detect(Path::new("a.torrent"), b"<html>"));
        assert!(!detect(Path::new("a.txt"), b"d8:announce"));
        assert!(!detect(Path::new("a.torrent"), b"de"));
    }
}
