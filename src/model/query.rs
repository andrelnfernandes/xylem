//! A condition over the files of the list, written as the `WHERE` of a SQL
//! query: `ext = 'jpg' AND size > 10000000`. Each file is a row of a table,
//! `files`, and the list keeps those the condition takes.
//!
//! The condition is read by the viewer's small SQL (`sql_filter`), kept to
//! what SQLite also takes, so that the same text can later be the `WHERE` of
//! a whole query (see `docs/plans/query.md`).
//!
//! `contains('text')` looks inside the files, with no index: each file is
//! read when the rest of the condition cannot decide without it, in steps
//! (see [`ContentJob`]), so the screen stays free and Esc stops it.

use std::collections::HashSet;
use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use crate::model::tree::{FileEntry, FileKind};
use crate::search::{Opener, Pattern, SearchSpec};
use crate::viewer::sql_filter::{
    BinaryOp, Expr, RowContext, SqlFilter, Value, columns_in, eval_expr,
};

/// The columns of `files`, in the order the help shows them.
pub const COLUMNS: &[&str] = &[
    "name",
    "ext",
    "path",
    "dir",
    "depth",
    "size",
    "disk",
    "modified",
    "created",
    "age_days",
    "mode",
    "kind",
    "tagged",
    "owner",
    "group_name",
    "git",
    "type",
    "dup",
    "title",
    "author",
    "pages",
    "width",
    "height",
    "camera",
    "taken",
    "artist",
    "album",
    "year",
    "duration",
];

/// A file bigger than this is not read for `contains`.
pub const MAX_READ: u64 = 256 << 20;
/// What is looked at to tell a binary file, which `contains` leaves out.
const BINARY_PROBE: usize = 8 << 10;

/// Whether `start`, the first bytes of a file, is UTF-16 text: `Some(true)`
/// for big endian. A byte order mark decides; without one, the text is
/// taken for UTF-16 when the zero bytes of the probe all fall on one side of
/// the pairs and fill at least half of that side, as Latin text in UTF-16
/// does. A binary file has zeros on both sides.
pub fn utf16_order(start: &[u8]) -> Option<bool> {
    match start {
        [0xFF, 0xFE, ..] => return Some(false),
        [0xFE, 0xFF, ..] => return Some(true),
        _ => {}
    }
    let probe = &start[..start.len().min(BINARY_PROBE) & !1];
    let pairs = probe.len() / 2;
    if pairs < 2 {
        return None;
    }
    let (mut even, mut odd) = (0, 0);
    for pair in probe.as_chunks::<2>().0 {
        even += usize::from(pair[0] == 0);
        odd += usize::from(pair[1] == 0);
    }
    match (even, odd) {
        (0, odd) if odd * 2 >= pairs => Some(false),
        (even, 0) if even * 2 >= pairs => Some(true),
        _ => None,
    }
}

/// The text of a file for `contains` and `words`: UTF-8 and the one-byte
/// encodings as they are, UTF-16 turned into UTF-8; `None` for a binary
/// file, which is left out. Up to [`BINARY_PROBE`] bytes are gathered first,
/// however small the pieces the reader gives.
pub fn text_reader<R: BufRead>(mut reader: R) -> std::io::Result<Option<TextReader<R>>> {
    let mut start = Vec::new();
    while start.len() < BINARY_PROBE {
        match reader.fill_buf() {
            Ok([]) => break,
            Ok(piece) => {
                let n = piece.len().min(BINARY_PROBE - start.len());
                start.extend_from_slice(&piece[..n]);
                reader.consume(n);
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            // An entry of an archive, or a file of another machine, may have
            // nothing more to give yet: what came decides.
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock && !start.is_empty() => break,
            Err(e) => return Err(e),
        }
    }
    let plain = !start.contains(&0) && !matches!(start[..], [0xFF, 0xFE, ..] | [0xFE, 0xFF, ..]);
    let order = utf16_order(&start);
    let head = std::io::Read::chain(std::io::Cursor::new(start), reader);
    if plain {
        return Ok(Some(TextReader::Plain(head)));
    }
    Ok(order.map(|big| TextReader::Utf16(Utf16Text::new(head, big))))
}

/// The bytes [`text_reader`] gathered, then the rest of the file.
pub type Head<R> = std::io::Chain<std::io::Cursor<Vec<u8>>, R>;

/// What [`text_reader`] gives.
pub enum TextReader<R> {
    Plain(Head<R>),
    Utf16(Utf16Text<Head<R>>),
}

impl<R: BufRead> std::io::Read for TextReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let have = self.fill_buf()?;
        let n = have.len().min(buf.len());
        buf[..n].copy_from_slice(&have[..n]);
        self.consume(n);
        Ok(n)
    }
}

impl<R: BufRead> BufRead for TextReader<R> {
    fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
        match self {
            TextReader::Plain(r) => r.fill_buf(),
            TextReader::Utf16(r) => r.fill_buf(),
        }
    }

    fn consume(&mut self, amt: usize) {
        match self {
            TextReader::Plain(r) => r.consume(amt),
            TextReader::Utf16(r) => r.consume(amt),
        }
    }
}

/// UTF-16 read as UTF-8, a piece at a time: the byte order mark is dropped,
/// and a lone surrogate or a last odd byte becomes U+FFFD.
pub struct Utf16Text<R> {
    inner: R,
    big: bool,
    out: Vec<u8>,
    pos: usize,
    /// The first byte of a pair whose second is in the next piece.
    odd: Option<u8>,
    /// A high surrogate waiting for its low one.
    high: Option<u16>,
    started: bool,
}

impl<R: BufRead> Utf16Text<R> {
    fn new(inner: R, big: bool) -> Self {
        Utf16Text {
            inner,
            big,
            out: Vec::new(),
            pos: 0,
            odd: None,
            high: None,
            started: false,
        }
    }

    fn push(&mut self, c: char) {
        let mut b = [0; 4];
        self.out.extend_from_slice(c.encode_utf8(&mut b).as_bytes());
    }

    fn unit(&mut self, u: u16) {
        if !self.started {
            self.started = true;
            if u == 0xFEFF {
                return;
            }
        }
        if let Some(high) = self.high.take() {
            if (0xDC00..=0xDFFF).contains(&u) {
                let c = 0x10000 + ((u32::from(high) - 0xD800) << 10) + (u32::from(u) - 0xDC00);
                self.push(char::from_u32(c).unwrap_or(char::REPLACEMENT_CHARACTER));
                return;
            }
            self.push(char::REPLACEMENT_CHARACTER);
        }
        match u {
            0xD800..=0xDBFF => self.high = Some(u),
            0xDC00..=0xDFFF => self.push(char::REPLACEMENT_CHARACTER),
            u => self.push(char::from_u32(u32::from(u)).unwrap_or(char::REPLACEMENT_CHARACTER)),
        }
    }
}

impl<R: BufRead> std::io::Read for Utf16Text<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let have = self.fill_buf()?;
        let n = have.len().min(buf.len());
        buf[..n].copy_from_slice(&have[..n]);
        self.consume(n);
        Ok(n)
    }
}

impl<R: BufRead> BufRead for Utf16Text<R> {
    fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
        while self.pos >= self.out.len() {
            self.out.clear();
            self.pos = 0;
            let piece = self.inner.fill_buf()?.to_vec();
            if piece.is_empty() {
                if self.odd.take().is_some() | self.high.take().is_some() {
                    self.push(char::REPLACEMENT_CHARACTER);
                }
                break;
            }
            self.inner.consume(piece.len());
            let mut bytes = piece.as_slice();
            let joined;
            if let Some(first) = self.odd.take() {
                joined = [&[first], bytes].concat();
                bytes = &joined;
            }
            let (pairs, rest) = bytes.as_chunks::<2>();
            for pair in pairs {
                let u = if self.big {
                    u16::from_be_bytes(*pair)
                } else {
                    u16::from_le_bytes(*pair)
                };
                self.unit(u);
            }
            self.odd = rest.first().copied();
        }
        Ok(&self.out[self.pos..])
    }

    fn consume(&mut self, amt: usize) {
        self.pos = (self.pos + amt).min(self.out.len());
    }
}

/// A condition ready to run.
#[derive(Debug, Clone)]
pub struct FileQuery {
    text: String,
    expr: Expr,
    /// Only the tagged files are looked at (Ctrl).
    tagged: bool,
    /// It asks for `path`, `dir` or `depth`: the folder of each file is needed.
    places: bool,
    /// The texts of its `contains` and `words`, each once, in order.
    terms: Vec<Term>,
    /// With `contains`: the files that met it when the contents were read.
    hits: Option<Arc<HashSet<PathBuf>>>,
    /// Made by seeK: what was typed there and where it looked, for the title
    /// of the list and for K to search again.
    pub seek: Option<Arc<SeekShown>>,
}

/// What the list shows came from seeK.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeekShown {
    /// As typed in the box.
    pub typed: String,
    /// Where it looked, in words: "folder and subfolders of ~/docs".
    pub place: String,
    pub universe: crate::seek::Universe,
    /// The folder the box started at.
    pub origin: PathBuf,
}

/// What a function of the condition looks for in a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Term {
    /// The text in quotes.
    pub text: String,
    /// `words`: the words of the text, as [`word_pats`] splits them; `None`
    /// for `contains`, which looks for the text as it is.
    pub words: Option<Vec<WordPat>>,
}

/// One word `words()` looks for: the whole word, or any word that starts with
/// it (`fatur*`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WordPat {
    pub word: String,
    pub prefix: bool,
}

impl WordPat {
    pub fn matches(&self, word: &str) -> bool {
        if self.prefix {
            word.starts_with(&self.word)
        } else {
            word == self.word
        }
    }
}

/// Splits a text into the words `words()` and the index look for: runs of
/// letters and digits, in lower case and without accents (`Ação` is `acao`).
/// The index and the reading of a file split them the same way.
pub fn words_of(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut word = String::new();
    for c in text.chars() {
        if c.is_alphanumeric() {
            for low in c.to_lowercase() {
                word.push(fold(low));
            }
        } else if !word.is_empty() {
            out.push(std::mem::take(&mut word));
        }
    }
    if !word.is_empty() {
        out.push(word);
    }
    // A word that long is not a word: the index leaves it out too.
    out.retain(|w| w.len() <= MAX_WORD);
    out
}

/// Splits the argument of `words()` into the words it looks for, with `prefix`
/// on those followed by `*` (`fatur*`).
pub fn word_pats(text: &str) -> Vec<WordPat> {
    let mut out = Vec::new();
    let mut word = String::new();
    for c in text.chars() {
        if c.is_alphanumeric() {
            for low in c.to_lowercase() {
                word.push(fold(low));
            }
        } else if !word.is_empty() {
            out.push(WordPat {
                word: std::mem::take(&mut word),
                prefix: c == '*',
            });
        }
    }
    if !word.is_empty() {
        out.push(WordPat {
            word,
            prefix: false,
        });
    }
    out.retain(|w| w.word.len() <= MAX_WORD);
    out
}

/// The longest word kept, in bytes.
pub const MAX_WORD: usize = 64;

/// The letter without its accent, for the Latin letters that have one.
fn fold(c: char) -> char {
    match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' => 'a',
        'ç' => 'c',
        'è' | 'é' | 'ê' | 'ë' => 'e',
        'ì' | 'í' | 'î' | 'ï' => 'i',
        'ñ' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' => 'o',
        'ù' | 'ú' | 'û' | 'ü' => 'u',
        'ý' | 'ÿ' => 'y',
        c => c,
    }
}

/// Where a file is, for the columns that say it.
#[derive(Debug, Clone, Copy)]
pub struct Place<'a> {
    /// The folder of the file.
    pub dir: &'a Path,
    /// How many folders below the root of the tree that folder is.
    pub depth: usize,
}

/// Checks that each call is a `contains` of one text, standing as a condition
/// of its own (under AND, OR and NOT), and notes its text in `terms`.
fn check_calls(expr: &Expr, standing: bool, terms: &mut Vec<Term>) -> Result<(), String> {
    match expr {
        Expr::Call { name, args } => {
            let name = name.to_ascii_lowercase();
            if name != "contains" && name != "words" {
                return Err(format!(
                    "No function {name}(): there are contains('text') and words('text')"
                ));
            }
            let [Expr::Literal(Value::Text(text))] = args.as_slice() else {
                return Err(format!(
                    "{name}() takes one text in quotes: {name}('invoice')"
                ));
            };
            let words = (name == "words").then(|| word_pats(text));
            if text.is_empty() || words.as_ref().is_some_and(Vec::is_empty) {
                return Err(format!("{name}('{text}') has nothing to look for"));
            }
            if !standing {
                return Err(format!(
                    "{name}() is a condition of its own: use it with AND, OR, NOT"
                ));
            }
            let term = Term {
                text: text.clone(),
                words,
            };
            if !terms.contains(&term) {
                terms.push(term);
            }
            Ok(())
        }
        Expr::Binary {
            op: BinaryOp::And | BinaryOp::Or,
            left,
            right,
        } => {
            check_calls(left, true, terms)?;
            check_calls(right, true, terms)
        }
        Expr::Not(inner) => check_calls(inner, standing, terms),
        Expr::Binary { left, right, .. } => {
            check_calls(left, false, terms)?;
            check_calls(right, false, terms)
        }
        Expr::IsNull(inner) | Expr::IsNotNull(inner) => check_calls(inner, false, terms),
        Expr::Regexp { expr, .. } => check_calls(expr, false, terms),
        Expr::InList { expr, list, .. } => {
            check_calls(expr, false, terms)?;
            list.iter().try_for_each(|e| check_calls(e, false, terms))
        }
        Expr::Literal(_) | Expr::Column(_) => Ok(()),
    }
}

/// `content LIKE '%invoice%'` is `contains('invoice')`: `content` is the text
/// inside the file, and LIKE on it always looks for a piece of it, in any
/// case. The `%` at the ends may be left out; one inside stands for anything
/// on the same line (`contains`' `*`), and `_` is an ordinary character.
/// `content` with anything other than LIKE or ILIKE is refused.
fn content_calls(expr: Expr) -> Result<Expr, String> {
    const HOW: &str = "content goes with LIKE: content LIKE '%invoice%'";
    let is_content = |e: &Expr| matches!(e, Expr::Column(c) if c.eq_ignore_ascii_case("content"));
    Ok(match expr {
        Expr::Binary {
            op: BinaryOp::Like | BinaryOp::ILike,
            left,
            right,
        } if is_content(&left) => {
            let Expr::Literal(Value::Text(pattern)) = *right else {
                return Err(HOW.into());
            };
            let mut text = String::new();
            for piece in pattern.split('%').filter(|p| !p.is_empty()) {
                if !text.is_empty() {
                    text.push('*');
                }
                text.push_str(piece);
            }
            if text.trim().is_empty() {
                return Err(format!("content LIKE '{pattern}' has nothing to look for"));
            }
            Expr::Call {
                name: "contains".into(),
                args: vec![Expr::Literal(Value::Text(text))],
            }
        }
        Expr::Column(c) if c.eq_ignore_ascii_case("content") => return Err(HOW.into()),
        Expr::Regexp { expr, .. } if is_content(&expr) => return Err(HOW.into()),
        Expr::Binary { op, left, right } => Expr::Binary {
            op,
            left: Box::new(content_calls(*left)?),
            right: Box::new(content_calls(*right)?),
        },
        Expr::Not(inner) => Expr::Not(Box::new(content_calls(*inner)?)),
        Expr::IsNull(inner) => Expr::IsNull(Box::new(content_calls(*inner)?)),
        Expr::IsNotNull(inner) => Expr::IsNotNull(Box::new(content_calls(*inner)?)),
        Expr::Regexp { expr, pattern } => Expr::Regexp {
            expr: Box::new(content_calls(*expr)?),
            pattern,
        },
        Expr::InList {
            expr,
            list,
            negated,
        } => Expr::InList {
            expr: Box::new(content_calls(*expr)?),
            list: list
                .into_iter()
                .map(content_calls)
                .collect::<Result<_, _>>()?,
            negated,
        },
        other @ (Expr::Literal(_) | Expr::Column(_) | Expr::Call { .. }) => other,
    })
}

/// What is asked of the disk about a file, apart from the listing: when it
/// was created, and who owns it (`user:group`). Either is `None` where the
/// file system, the platform or the place (an archive) does not tell.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stat {
    pub created: Option<SystemTime>,
    pub owner: Option<String>,
}

impl Stat {
    /// Asks this machine's disk, not following a symlink.
    pub fn of_disk(path: &Path) -> Stat {
        Stat {
            created: std::fs::symlink_metadata(path)
                .and_then(|m| m.created())
                .ok(),
            owner: crate::platform::owner(path),
        }
    }
}

/// Asks [`Stat`] of a file, from where the window reads its files.
pub type StatOf = Box<dyn Fn(&Path) -> Stat>;

/// Asks [`crate::meta::Meta`] of a file, from where the window reads it.
pub type MetaOf = Box<dyn Fn(&Path) -> crate::meta::Meta>;

/// How a window asks its files what the listing does not say: the type,
/// [`Stat`] and [`crate::meta::Meta`], each only when a condition needs it.
pub struct Probes {
    pub type_of: TypeOf,
    pub stat_of: StatOf,
    pub meta_of: MetaOf,
}

/// The probes of this machine's disk, for the tests.
#[cfg(test)]
pub fn local_probes() -> Probes {
    Probes {
        type_of: local_type(),
        stat_of: local_stat(),
        meta_of: local_meta(),
    }
}

/// [`crate::meta::read`], for the tests.
#[cfg(test)]
pub fn local_meta() -> MetaOf {
    Box::new(crate::meta::read)
}

/// [`Stat::of_disk`], for the tests.
#[cfg(test)]
pub fn local_stat() -> StatOf {
    Box::new(Stat::of_disk)
}

/// Context beyond what [`FileEntry`] holds: location, Git status, duplicate
/// group, and lazy readers for the file's type and its [`Stat`].
#[derive(Default)]
pub struct QueryContext<'a> {
    pub place: Option<Place<'a>>,
    pub git: Option<&'a str>,
    pub dup: Option<i64>,
    pub lazy_type: Option<&'a dyn Fn() -> Option<String>>,
    pub lazy_stat: Option<&'a dyn Fn() -> Stat>,
    pub lazy_meta: Option<&'a dyn Fn() -> crate::meta::Meta>,
}

impl FileQuery {
    /// Reads the condition; `tagged` keeps it to the tagged files. An error
    /// says what is wrong, or which columns there are.
    pub fn parse(text: &str, tagged: bool) -> Result<Self, String> {
        let text = text.trim();
        let expr = content_calls(SqlFilter::parse_with_calls(text)?)?;
        let mut used = Vec::new();
        columns_in(&expr, &mut used);
        if let Some(unknown) = used
            .iter()
            .find(|c| !COLUMNS.contains(&c.to_ascii_lowercase().as_str()))
        {
            return Err(format!(
                "No column \"{unknown}\": there are {} and content",
                COLUMNS.join(", ")
            ));
        }
        let mut terms = Vec::new();
        check_calls(&expr, true, &mut terms)?;
        let places = used.iter().any(|c| {
            matches!(
                c.to_ascii_lowercase().as_str(),
                "path"
                    | "dir"
                    | "depth"
                    | "git"
                    | "type"
                    | "dup"
                    | "created"
                    | "owner"
                    | "group_name"
            ) || crate::meta::COLUMNS.contains(&c.to_ascii_lowercase().as_str())
        });
        Ok(FileQuery {
            text: text.to_string(),
            expr,
            tagged,
            places,
            terms,
            hits: None,
            seek: None,
        })
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    /// The condition, as made by seeK with `shown`.
    pub fn with_seek(self, shown: SeekShown) -> FileQuery {
        FileQuery {
            seek: Some(Arc::new(shown)),
            ..self
        }
    }

    /// The condition with the files found by reading them elsewhere (the
    /// walk of a whole disk): what the list then shows.
    pub fn with_hits(self, hits: HashSet<PathBuf>) -> FileQuery {
        FileQuery {
            hits: Some(Arc::new(hits)),
            ..self
        }
    }

    /// Whether the condition asks for the Git status.
    pub fn uses_git(&self) -> bool {
        let mut used = Vec::new();
        columns_in(&self.expr, &mut used);
        used.iter().any(|c| c.eq_ignore_ascii_case("git"))
    }

    /// Whether the condition asks for a column of [`Stat`]: `created`,
    /// `owner` or `group_name`.
    pub fn uses_stat(&self) -> bool {
        let mut used = Vec::new();
        columns_in(&self.expr, &mut used);
        used.iter().any(|c| {
            ["created", "owner", "group_name"]
                .iter()
                .any(|s| c.eq_ignore_ascii_case(s))
        })
    }

    /// Only the tagged files are looked at.
    pub fn tagged(&self) -> bool {
        self.tagged
    }

    /// The condition needs to know where each file is (see [`Place`]).
    pub fn needs_place(&self) -> bool {
        self.places || self.reads_contents()
    }

    /// The terms of its `contains` and `words`.
    pub fn terms(&self) -> &[Term] {
        &self.terms
    }

    /// It has `contains` or `words`: the files must be read, or looked up in
    /// an index (see [`ContentJob`]).
    pub fn reads_contents(&self) -> bool {
        !self.terms.is_empty()
    }

    /// Whether the list keeps `file`. `ctx` gives the place, Git status,
    /// duplicate group and lazy type evaluation when needed.
    pub fn matches(&self, file: &FileEntry, ctx: &QueryContext<'_>, now: SystemTime) -> bool {
        if self.tagged && !file.tagged {
            return false;
        }
        if self.reads_contents() {
            return match (&self.hits, ctx.place) {
                (Some(hits), Some(place)) => hits.contains(&place.dir.join(&file.name)),
                _ => false,
            };
        }
        let row = Row {
            file,
            place: ctx.place,
            now,
            found: None,
            git: ctx.git,
            dup: ctx.dup,
            lazy_type: ctx.lazy_type,
            lazy_stat: ctx.lazy_stat,
            stat: std::cell::OnceCell::new(),
            lazy_meta: ctx.lazy_meta,
            meta: std::cell::OnceCell::new(),
        };
        eval_expr(&self.expr, &row).is_ok_and(|v| v.is_truthy())
    }

    /// Whether the file meets the condition, knowing for each term whether
    /// the file has it (`found`, in the order of the terms); without that,
    /// `None` when only its contents can tell.
    pub fn decide(
        &self,
        file: &FileEntry,
        ctx: &QueryContext<'_>,
        now: SystemTime,
        found: &[Option<bool>],
    ) -> Option<bool> {
        if self.tagged && !file.tagged {
            return Some(false);
        }
        let row = Row {
            file,
            place: ctx.place,
            now,
            found: Some((self.terms.as_slice(), found)),
            git: ctx.git,
            dup: ctx.dup,
            lazy_type: ctx.lazy_type,
            lazy_stat: ctx.lazy_stat,
            stat: std::cell::OnceCell::new(),
            lazy_meta: ctx.lazy_meta,
            meta: std::cell::OnceCell::new(),
        };
        decide(&self.expr, &row)
    }
}

/// Three answers: yes, no, or `None` when a `contains` not read yet decides.
/// `check_calls` keeps the calls where only AND, OR and NOT are above them.
fn decide(expr: &Expr, row: &Row<'_>) -> Option<bool> {
    match expr {
        Expr::Binary {
            op: BinaryOp::And,
            left,
            right,
        } => match (decide(left, row), decide(right, row)) {
            (Some(false), _) | (_, Some(false)) => Some(false),
            (Some(true), Some(true)) => Some(true),
            _ => None,
        },
        Expr::Binary {
            op: BinaryOp::Or,
            left,
            right,
        } => match (decide(left, row), decide(right, row)) {
            (Some(true), _) | (_, Some(true)) => Some(true),
            (Some(false), Some(false)) => Some(false),
            _ => None,
        },
        Expr::Not(inner) => decide(inner, row).map(|b| !b),
        Expr::Call { name, args } => {
            let (terms, found) = row.found?;
            let Some(Expr::Literal(Value::Text(text))) = args.first() else {
                return Some(false);
            };
            let words = name.eq_ignore_ascii_case("words");
            let i = terms
                .iter()
                .position(|t| t.text == *text && t.words.is_some() == words)?;
            found.get(i).copied().flatten()
        }
        _ => Some(eval_expr(expr, row).is_ok_and(|v| v.is_truthy())),
    }
}

/// The value of `column` for a file, as `W` sees it: the Table view
/// (Alt+V) shows the list with these values, so that its filter and `W`
/// agree. `type` and the functions are not columns here.
pub fn file_value(
    column: &str,
    file: &FileEntry,
    place: Option<Place<'_>>,
    now: SystemTime,
    git: Option<&str>,
    dup: Option<i64>,
) -> Option<Value> {
    if column.eq_ignore_ascii_case("type") {
        return None;
    }
    Row {
        file,
        place,
        now,
        found: None,
        git,
        dup,
        lazy_type: None,
        lazy_stat: None,
        stat: std::cell::OnceCell::new(),
        lazy_meta: None,
        meta: std::cell::OnceCell::new(),
    }
    .get_value(column)
}

/// One file as a row of `files`.
struct Row<'a> {
    file: &'a FileEntry,
    place: Option<Place<'a>>,
    now: SystemTime,
    /// The terms of `contains`, and whether the file has each one.
    found: Option<(&'a [Term], &'a [Option<bool>])>,
    git: Option<&'a str>,
    dup: Option<i64>,
    lazy_type: Option<&'a dyn Fn() -> Option<String>>,
    lazy_stat: Option<&'a dyn Fn() -> Stat>,
    /// Asked once per row, whichever of its columns comes first.
    stat: std::cell::OnceCell<Stat>,
    lazy_meta: Option<&'a dyn Fn() -> crate::meta::Meta>,
    meta: std::cell::OnceCell<crate::meta::Meta>,
}

impl Row<'_> {
    /// The [`Stat`] of the file: from the window's reader, or else from this
    /// machine's disk where the place is known.
    fn stat(&self) -> &Stat {
        self.stat
            .get_or_init(|| match (self.lazy_stat, self.place) {
                (Some(f), _) => f(),
                (None, Some(place)) => Stat::of_disk(&place.dir.join(&self.file.name)),
                (None, None) => Stat::default(),
            })
    }

    /// What the file says of itself: from the window's reader, or else
    /// from this machine's disk where the place is known.
    fn meta(&self) -> &crate::meta::Meta {
        self.meta
            .get_or_init(|| match (self.lazy_meta, self.place) {
                (Some(f), _) => f(),
                (None, Some(place)) => crate::meta::read(&place.dir.join(&self.file.name)),
                (None, None) => crate::meta::Meta::default(),
            })
    }

    /// `user` or `group` of the owner.
    fn owner(&self, group: bool) -> Option<Value> {
        let both = self.stat().owner.as_deref()?;
        let (user, of_group) = both.split_once(':').unwrap_or((both, ""));
        let name = if group { of_group } else { user };
        (!name.is_empty()).then(|| Value::Text(name.to_string()))
    }
}

/// A time as the columns write it: local, `2026-11-15 09:30:00`.
fn local_text(t: SystemTime) -> Value {
    let local: chrono::DateTime<chrono::Local> = t.into();
    Value::Text(local.format("%Y-%m-%d %H:%M:%S").to_string())
}

impl RowContext for Row<'_> {
    fn get_value(&self, column: &str) -> Option<Value> {
        let f = self.file;
        let text = |s: std::borrow::Cow<'_, str>| Some(Value::Text(s.into_owned()));
        match column.to_ascii_lowercase().as_str() {
            "name" => text(f.name.to_string_lossy()),
            // In lower case and without the dot; empty with no extension.
            "ext" => {
                let ext = Path::new(&f.name).extension().unwrap_or_default();
                Some(Value::Text(ext.to_string_lossy().to_lowercase()))
            }
            "path" => text(self.place?.dir.join(&f.name).to_string_lossy()),
            "dir" => text(self.place?.dir.to_string_lossy()),
            "depth" => Some(Value::Int(self.place?.depth as i64)),
            "size" => Some(Value::Int(f.size as i64)),
            "disk" => Some(Value::Int(f.disk as i64)),
            // Local time, written so that it compares as text:
            // `modified >= '2026-01-01'`.
            "modified" => Some(local_text(f.modified?)),
            "created" => Some(local_text(self.stat().created?)),
            "owner" => self.owner(false),
            "group_name" => self.owner(true),
            c if crate::meta::COLUMNS.contains(&c) => self.meta().value(c),
            // Days since it was changed; negative for a date in the future.
            "age_days" => {
                let modified = f.modified?;
                let secs = match self.now.duration_since(modified) {
                    Ok(d) => d.as_secs_f64(),
                    Err(e) => -e.duration().as_secs_f64(),
                };
                Some(Value::Float(secs / 86_400.0))
            }
            // The permissions as they are written: 644, 755.
            "mode" => {
                let octal = format!("{:o}", f.mode & 0o7777);
                Some(Value::Int(octal.parse().unwrap_or(0)))
            }
            "kind" => Some(Value::Text(
                match f.kind {
                    FileKind::File => "file",
                    FileKind::Symlink => "link",
                    FileKind::Other => "other",
                }
                .to_string(),
            )),
            "tagged" => Some(Value::Bool(f.tagged)),
            "git" => self.git.map(|s| Value::Text(s.to_string())),
            "dup" => self.dup.map(Value::Int),
            "type" => {
                let what = if let Some(f) = self.lazy_type {
                    f()
                } else {
                    self.place.map(|place| {
                        let path = place.dir.join(&self.file.name);
                        crate::filetype::describe(&path, self.file.kind, self.file.size, true)
                    })
                };
                what.map(Value::Text)
            }
            _ => None,
        }
    }
}

/// The file of the list being looked at, with what the condition needs of it.
pub struct Candidate {
    pub path: PathBuf,
    pub dir: PathBuf,
    pub depth: usize,
    pub file: FileEntry,
    pub git: Option<String>,
    pub dup: Option<i64>,
}

/// Splits a text read in pieces into [`words_of`]'s words, the same as if it
/// were read whole: a piece is cut only after a byte that cannot be inside a
/// word (an ASCII byte that is not a letter or a digit).
#[derive(Default)]
pub struct WordSplitter {
    carry: Vec<u8>,
}

/// A piece of text with no place to cut it this long is cut anyway: its words
/// are longer than [`MAX_WORD`], and left out.
const MAX_CARRY: usize = 4 << 10;

impl WordSplitter {
    /// Gives the words of `bytes`, keeping a word that may go on.
    pub fn feed(&mut self, bytes: &[u8], mut each: impl FnMut(String)) {
        self.carry.extend_from_slice(bytes);
        let cut = self
            .carry
            .iter()
            .rposition(|&b| b.is_ascii() && !b.is_ascii_alphanumeric())
            .map(|i| i + 1)
            .or((self.carry.len() > MAX_CARRY).then_some(self.carry.len()));
        if let Some(cut) = cut {
            let rest = self.carry.split_off(cut);
            words_of(&String::from_utf8_lossy(&self.carry))
                .into_iter()
                .for_each(&mut each);
            self.carry = rest;
        }
    }

    /// The words left at the end of the text.
    pub fn finish(&mut self, each: impl FnMut(String)) {
        let rest = std::mem::take(&mut self.carry);
        words_of(&String::from_utf8_lossy(&rest))
            .into_iter()
            .for_each(each);
    }
}

/// How a file is being looked at for a term.
enum Scan {
    /// `contains`: what the next step needs of what was read.
    Text(Vec<u8>),
    /// `words`: the words not found yet.
    Words(WordSplitter, Vec<WordPat>),
}

/// The file being read, from one step to the next.
struct Reading {
    /// Which term is being looked for.
    term: usize,
    reader: Box<dyn BufRead>,
    scan: Scan,
}

/// Reads `reader` for the words `left` until all are found, the text ends or
/// `until` comes: `None` if not finished.
fn scan_words(
    reader: &mut dyn BufRead,
    splitter: &mut WordSplitter,
    left: &mut Vec<WordPat>,
    until: Instant,
) -> std::io::Result<Option<bool>> {
    loop {
        if left.is_empty() {
            return Ok(Some(true));
        }
        let chunk = match reader.fill_buf() {
            Ok(chunk) => chunk,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => return Ok(None),
            Err(e) => return Err(e),
        };
        if chunk.is_empty() {
            splitter.finish(|w| {
                left.retain(|p| !p.matches(&w));
            });
            return Ok(Some(left.is_empty()));
        }
        let n = chunk.len();
        splitter.feed(chunk, |w| {
            left.retain(|p| !p.matches(&w));
        });
        reader.consume(n);
        if Instant::now() >= until {
            return Ok(None);
        }
    }
}

/// Reads a file to the end for one term, for who cannot read it in steps (a
/// function of a whole query): `None` for a binary file, which is left out.
/// `stop` is asked now and then, and ends the reading with an error.
pub fn read_for(
    term: &Term,
    reader: &mut dyn BufRead,
    stop: &dyn Fn() -> bool,
) -> std::io::Result<Option<bool>> {
    // An entry of an archive, or a file of another machine, may have nothing
    // to give yet.
    loop {
        match reader.fill_buf() {
            Ok(_) => break,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                if stop() {
                    return Err(std::io::Error::other("the reading was stopped"));
                }
            }
            Err(e) => return Err(e),
        }
    }
    let Some(mut text) = text_reader(reader)? else {
        return Ok(None);
    };
    let reader: &mut dyn BufRead = &mut text;
    let pattern = match &term.words {
        Some(_) => None,
        None => Some(Pattern::new(&SearchSpec::new(&term.text)).map_err(std::io::Error::other)?),
    };
    let mut scan = match &term.words {
        None => Scan::Text(Vec::new()),
        Some(words) => Scan::Words(WordSplitter::default(), words.clone()),
    };
    loop {
        if stop() {
            return Err(std::io::Error::other("the reading was stopped"));
        }
        let until = Instant::now() + Duration::from_millis(100);
        let step = match (&mut scan, &pattern) {
            (Scan::Text(kept), Some(pattern)) => pattern.scan(reader, kept, until)?,
            (Scan::Words(splitter, left), _) => scan_words(reader, splitter, left, until)?,
            (Scan::Text(_), None) => return Ok(Some(false)),
        };
        if let Some(has) = step {
            return Ok(Some(has));
        }
    }
}

/// Gives a file to `each`, piece by piece, to its end, for a function of a
/// whole query that reads all of it (`lines()`, `sha256()`). With
/// `text_only`, a binary file is left out, as [`read_for`] leaves it:
/// `false`, and nothing was given. `stop` is asked at each piece, and ends
/// the reading with an error.
pub fn read_whole(
    reader: &mut dyn BufRead,
    text_only: bool,
    stop: &dyn Fn() -> bool,
    each: &mut dyn FnMut(&[u8]),
) -> std::io::Result<bool> {
    let mut first = true;
    loop {
        if stop() {
            return Err(std::io::Error::other("the reading was stopped"));
        }
        let piece = match reader.fill_buf() {
            Ok(piece) => piece,
            // An entry of an archive, or a file of another machine, may
            // have nothing to give yet.
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => continue,
            Err(e) => return Err(e),
        };
        if piece.is_empty() {
            return Ok(true);
        }
        if first && text_only && piece[..piece.len().min(BINARY_PROBE)].contains(&0) {
            return Ok(false);
        }
        first = false;
        each(piece);
        let read = piece.len();
        reader.consume(read);
    }
}

/// What the reading of the contents left out, and why.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Skipped {
    pub binary: usize,
    pub links: usize,
    pub too_big: usize,
    pub unreadable: usize,
}

impl Skipped {
    /// Adds what another reading left out.
    pub fn add(&mut self, other: Skipped) {
        self.binary += other.binary;
        self.links += other.links;
        self.too_big += other.too_big;
        self.unreadable += other.unreadable;
    }

    fn total(&self) -> usize {
        self.binary + self.links + self.too_big + self.unreadable
    }
}

/// A file to read, and what is known of each term in it so far.
struct Item {
    c: Candidate,
    found: Vec<Option<bool>>,
}

/// What an index up to date knows of a file.
#[derive(Debug, PartialEq, Eq)]
pub enum Known {
    /// For each term, whether the file has it (`None` where the index cannot
    /// tell: `contains`).
    Terms(Vec<Option<bool>>),
    /// It is binary: left out, as when it is read.
    Binary,
}

/// Tells what a file is, as Alt+F shows it, from where the window reads its
/// files: the disk, an open archive (by its name only), or a remote machine.
pub type TypeOf = Box<dyn Fn(&Path, &FileEntry) -> String>;

/// What a file is, read from this machine's disk, for the tests.
#[cfg(test)]
pub fn local_type() -> TypeOf {
    Box::new(|path, f| crate::filetype::describe(path, f.kind, f.size, true))
}

/// The index's answer for a file, when it has the file as it is now.
pub type IndexAnswer<'a> = &'a dyn Fn(&Candidate) -> Option<Known>;

/// A condition with `contains` or `words` going over the files of the list:
/// the files the rest of the condition decides are not read, nor those an
/// index answers for.
pub struct ContentJob {
    query: FileQuery,
    open: Opener,
    /// For the columns the listing does not answer.
    probes: Probes,
    /// The files to read, and how many of them are done.
    items: Vec<Item>,
    next: usize,
    reading: Option<Reading>,
    hits: HashSet<PathBuf>,
    /// The files an index answered for, with no reading.
    pub from_index: usize,
    pub bytes_total: u64,
    pub bytes_done: u64,
    pub skipped: Skipped,
    pub first_error: Option<String>,
}

impl ContentJob {
    /// Decides what it can of `candidates` at once, with the help of `index`;
    /// the rest is read by `step`.
    pub fn new(
        query: FileQuery,
        candidates: Vec<Candidate>,
        open: Opener,
        probes: Probes,
        now: SystemTime,
        index: IndexAnswer<'_>,
    ) -> Self {
        let terms = query.terms.len();
        let mut hits = HashSet::new();
        let mut items = Vec::new();
        let mut skipped = Skipped::default();
        let mut from_index = 0;
        for c in candidates {
            let place = Place {
                dir: &c.dir,
                depth: c.depth,
            };
            let mut found = vec![None; terms];
            let lazy_type: &dyn Fn() -> Option<String> =
                &|| Some((probes.type_of)(&c.path, &c.file));
            let lazy_stat: &dyn Fn() -> Stat = &|| (probes.stat_of)(&c.path);
            let lazy_meta: &dyn Fn() -> crate::meta::Meta = &|| (probes.meta_of)(&c.path);
            let ctx = QueryContext {
                place: Some(place),
                git: c.git.as_deref(),
                dup: c.dup,
                lazy_type: Some(lazy_type),
                lazy_stat: Some(lazy_stat),
                lazy_meta: Some(lazy_meta),
            };
            let mut decided = query.decide(&c.file, &ctx, now, &found);
            if decided.is_none() {
                match index(&c) {
                    Some(Known::Terms(known)) => {
                        found = known;
                        decided = query.decide(&c.file, &ctx, now, &found);
                        from_index += usize::from(decided.is_some());
                    }
                    Some(Known::Binary) => {
                        skipped.binary += 1;
                        from_index += 1;
                        continue;
                    }
                    None => {}
                }
            }
            match decided {
                Some(true) => {
                    hits.insert(c.path);
                }
                Some(false) => {}
                // Read only what is a file, of a size that can be read.
                None if c.file.kind == FileKind::Symlink => skipped.links += 1,
                None if c.file.kind != FileKind::File => skipped.unreadable += 1,
                None if c.file.size > MAX_READ => skipped.too_big += 1,
                None => items.push(Item { c, found }),
            }
        }
        let bytes_total = items.iter().map(|i| i.c.file.size).sum();
        ContentJob {
            query,
            open,
            probes,
            items,
            next: 0,
            reading: None,
            hits,
            from_index,
            bytes_total,
            bytes_done: 0,
            skipped,
            first_error: None,
        }
    }

    /// The files to be read.
    pub fn total(&self) -> usize {
        self.items.len()
    }

    /// The files read so far.
    pub fn done(&self) -> usize {
        self.next
    }

    pub fn is_done(&self) -> bool {
        self.next >= self.items.len()
    }

    pub fn current(&self) -> Option<&Path> {
        self.items.get(self.next).map(|i| i.c.path.as_path())
    }

    /// The files to be read, read or not yet.
    pub fn to_read(&self) -> impl Iterator<Item = &Path> {
        self.items.iter().map(|i| i.c.path.as_path())
    }

    pub fn found(&self) -> usize {
        self.hits.len()
    }

    pub fn hits(&self) -> &HashSet<PathBuf> {
        &self.hits
    }

    fn skip(&mut self, why: fn(&mut Skipped) -> &mut usize, error: Option<String>) {
        *why(&mut self.skipped) += 1;
        if self.first_error.is_none() {
            self.first_error = error;
        }
        self.reading = None;
        self.bytes_done += self.items[self.next].c.file.size;
        self.next += 1;
    }

    /// Opens the file being read for its next term not known yet, or decides
    /// it: false when it is done with (decided, or left out).
    fn open_next(&mut self) -> bool {
        let item = &self.items[self.next];
        let place = Place {
            dir: &item.c.dir,
            depth: item.c.depth,
        };
        let probes = &self.probes;
        let lazy_type: &dyn Fn() -> Option<String> =
            &|| Some((probes.type_of)(&item.c.path, &item.c.file));
        let lazy_stat: &dyn Fn() -> Stat = &|| (probes.stat_of)(&item.c.path);
        let lazy_meta: &dyn Fn() -> crate::meta::Meta = &|| (probes.meta_of)(&item.c.path);
        let ctx = QueryContext {
            place: Some(place),
            git: item.c.git.as_deref(),
            dup: item.c.dup,
            lazy_type: Some(lazy_type),
            lazy_stat: Some(lazy_stat),
            lazy_meta: Some(lazy_meta),
        };
        let decided = self
            .query
            .decide(&item.c.file, &ctx, SystemTime::now(), &item.found);
        let term = item.found.iter().position(Option::is_none);
        let (Some(term), None) = (term, decided) else {
            if decided == Some(true) {
                self.hits.insert(item.c.path.clone());
            }
            self.bytes_done += item.c.file.size;
            self.next += 1;
            return false;
        };
        // Each reading looks whether it is text, and in which encoding.
        let opened = (self.open)(&item.c.path).and_then(|reader| {
            Ok(match text_reader(reader)? {
                Some(text) => (false, Box::new(text) as Box<dyn BufRead>),
                None => (true, Box::new(std::io::empty()) as Box<dyn BufRead>),
            })
        });
        let scan = match &self.query.terms[term].words {
            None => Scan::Text(Vec::new()),
            Some(words) => Scan::Words(WordSplitter::default(), words.clone()),
        };
        match opened {
            Ok((true, _)) => self.skip(|s| &mut s.binary, None),
            Ok((false, reader)) => {
                self.reading = Some(Reading { term, reader, scan });
                return true;
            }
            Err(e) => {
                let error = format!("{}: {e}", item.c.path.display());
                self.skip(|s| &mut s.unreadable, Some(error));
            }
        }
        false
    }

    /// Reads until `budget` runs out, going on from where the last step
    /// stopped. A file is read again for each term it still needs, and not
    /// for one the others already decide.
    pub fn step(&mut self, budget: Duration) {
        let until = Instant::now() + budget;
        while self.next < self.items.len() {
            if self.reading.is_none() && !self.open_next() {
                continue;
            }
            let Some(mut reading) = self.reading.take() else {
                continue;
            };
            let scanned = match &mut reading.scan {
                Scan::Text(kept) => {
                    match Pattern::new(&SearchSpec::new(&self.query.terms[reading.term].text)) {
                        Ok(pattern) => pattern.scan(&mut reading.reader, kept, until),
                        Err(e) => Err(std::io::Error::other(e)),
                    }
                }
                Scan::Words(splitter, left) => {
                    scan_words(&mut reading.reader, splitter, left, until)
                }
            };
            match scanned {
                // Not finished: on in the next step.
                Ok(None) => {
                    self.reading = Some(reading);
                    break;
                }
                Ok(Some(has)) => self.items[self.next].found[reading.term] = Some(has),
                Err(e) => {
                    let error = format!("{}: {e}", self.items[self.next].c.path.display());
                    self.skip(|s| &mut s.unreadable, Some(error));
                }
            }
            if Instant::now() >= until {
                break;
            }
        }
    }

    /// What the reading has left out so far.
    pub fn skipped(&self) -> Skipped {
        self.skipped
    }

    /// The condition, with the files found so far: what the list then shows.
    pub fn finish(self) -> FileQuery {
        FileQuery {
            hits: Some(Arc::new(self.hits)),
            ..self.query
        }
    }

    /// What was read and what was left out, for the message at the end.
    pub fn summary(&self, stopped: bool) -> String {
        let n = self.found();
        let files = if n == 1 { "file meets" } else { "files meet" };
        let mut read = if stopped {
            format!(
                "stopped after reading {} of {} files",
                self.next,
                self.items.len()
            )
        } else {
            format!("{} files read, with no index", self.items.len())
        };
        if self.from_index > 0 {
            read.push_str(&format!("; {} answered by the index", self.from_index));
        }
        let mut s = format!("{n} {files} the condition ({read}");
        let skipped = self.skipped;
        if skipped.total() > 0 {
            let mut parts = Vec::new();
            for (count, what) in [
                (skipped.binary, "binary"),
                (skipped.links, "links"),
                (skipped.too_big, "over 256 MiB"),
                (skipped.unreadable, "unreadable"),
            ] {
                if count > 0 {
                    parts.push(format!("{count} {what}"));
                }
            }
            s.push_str(&format!("; left out: {}", parts.join(", ")));
        }
        s.push(')');
        if let Some(e) = &self.first_error {
            s.push_str(&format!(". First error: {e}"));
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn file(name: &str, size: u64) -> FileEntry {
        FileEntry {
            name: name.into(),
            size,
            disk: size,
            link: None,
            modified: None,
            mode: 0o644,
            kind: FileKind::File,
            tagged: false,
        }
    }

    fn takes(query: &str, f: &FileEntry) -> bool {
        let place = Place {
            dir: Path::new("/data/photos"),
            depth: 1,
        };
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000 * 86_400);
        let ctx = QueryContext {
            place: Some(place),
            ..Default::default()
        };
        FileQuery::parse(query, false)
            .unwrap()
            .matches(f, &ctx, now)
    }

    #[test]
    fn a_condition_takes_files_by_a_regular_expression() {
        let log = file("log-2026.txt", 10);
        assert!(takes("name REGEXP '^log-[0-9]{4}'", &log));
        assert!(!takes("name REGEXP '^log-[0-9]{5}'", &log));
        assert!(takes("name NOT REGEXP '\\.bak$' AND size < 100", &log));
        assert!(takes("ext REGEXP '^(txt|md)$'", &log));
        assert!(takes("dir REGEXP 'photos$'", &log));
        // contains() stays a condition of its own next to it.
        assert!(FileQuery::parse("name REGEXP 'x' AND contains('y')", false).is_ok());
        let why = FileQuery::parse("name REGEXP 'a('", false).err().unwrap();
        assert!(why.starts_with("invalid regex /a(/"), "{why}");
    }

    #[test]
    fn created_and_owner_are_asked_once_and_only_when_needed() {
        let f = file("a.txt", 0);
        let place = Place {
            dir: Path::new("/data"),
            depth: 0,
        };
        let count = std::cell::Cell::new(0);
        let asked = &count;
        let day = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000 * 86_400);
        let stat = |owner: &'static str| {
            move || {
                asked.set(asked.get() + 1);
                Stat {
                    created: Some(day),
                    owner: Some(owner.to_string()),
                }
            }
        };
        let takes = |query: &str, lazy: &dyn Fn() -> Stat| {
            let ctx = QueryContext {
                place: Some(place),
                lazy_stat: Some(lazy),
                ..Default::default()
            };
            FileQuery::parse(query, false)
                .unwrap()
                .matches(&f, &ctx, SystemTime::now())
        };
        let ana = stat("ana:staff");
        assert!(takes("owner = 'ana' AND group_name = 'staff'", &ana));
        assert_eq!(asked.get(), 1, "one question for both columns");
        assert!(takes(
            "created < '1973-01-01' AND created > '1972-01-01'",
            &ana
        ));
        assert!(!takes("owner <> 'ana'", &ana));
        // The other side of AND decides first: the disk is not asked.
        asked.set(0);
        assert!(!takes("size > 0 AND owner = 'ana'", &ana));
        assert_eq!(asked.get(), 0);
        // An owner with no group: group_name is NULL.
        assert!(takes("group_name IS NULL", &stat("ana")));
        // Nothing known (inside an archive): NULL, and no file is taken.
        let none = || Stat::default();
        assert!(takes("owner IS NULL AND created IS NULL", &none));
        assert!(!takes("owner = 'ana'", &none));
    }

    #[cfg(unix)]
    #[test]
    fn the_disk_says_who_owns_a_file() {
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("a");
        std::fs::write(&path, "x").unwrap();
        let stat = Stat::of_disk(&path);
        let owner = stat.owner.expect("an owner on Unix");
        assert!(owner.contains(':'), "{owner}");
        assert_eq!(Stat::of_disk(&tmp.path().join("gone")), Stat::default());
    }

    #[test]
    fn content_like_looks_for_a_piece_of_the_text() {
        let q = FileQuery::parse("ext = 'md' AND content LIKE '%Tax invoice%'", false).unwrap();
        assert_eq!(q.terms().len(), 1);
        assert_eq!(q.terms()[0].text, "Tax invoice");
        assert!(q.terms()[0].words.is_none());
        // The % at the ends may go; one inside is anything on the line.
        let q = FileQuery::parse("content ILIKE 'error%disk'", false).unwrap();
        assert_eq!(q.terms()[0].text, "error*disk");
        let q = FileQuery::parse("content NOT LIKE '%draft%'", false).unwrap();
        assert!(q.reads_contents());
        for wrong in [
            "content = 'x'",
            "content LIKE '%%'",
            "content REGEXP 'x'",
            "content",
        ] {
            assert!(FileQuery::parse(wrong, false).is_err(), "{wrong}");
        }
        let why = FileQuery::parse("contents LIKE 'x'", false).err().unwrap();
        assert!(why.ends_with("and content"), "{why}");
    }

    #[test]
    fn a_condition_takes_files_by_name_size_and_place() {
        let f = file("Beach.JPG", 20_000_000);
        assert!(takes("ext = 'jpg'", &f));
        assert!(takes("EXT = 'jpg' AND size > 10000000", &f));
        assert!(!takes("ext = 'jpg' AND size > 100000000", &f));
        assert!(takes("name LIKE 'Beach%'", &f));
        assert!(takes("ext IN ('png', 'jpg')", &f));
        assert!(takes("dir = '/data/photos' AND depth = 1", &f));
        // The path is joined as the system joins it (`\` on Windows).
        let path = Path::new("/data/photos").join("Beach.JPG");
        assert!(takes(&format!("path = '{}'", path.display()), &f));
        assert!(takes("path LIKE '%Beach.JPG'", &f));
        assert!(takes("mode = 644 AND kind = 'file'", &f));
        assert!(takes("NOT tagged", &f));
        // No extension is the empty text.
        assert!(takes("ext = ''", &file("Makefile", 1)));
    }

    #[test]
    fn git_dup_and_type_columns_filter_and_short_circuit() {
        let f = file("image.png", 100);
        let place = Place {
            dir: Path::new("/data"),
            depth: 0,
        };
        let now = SystemTime::now();

        let ctx = |git, dup| QueryContext {
            place: Some(place),
            git,
            dup,
            lazy_type: None,
            lazy_stat: None,
            lazy_meta: None,
        };

        // git column
        let q_git_mod = FileQuery::parse("git = ' M'", false).unwrap();
        let q_git_clean = FileQuery::parse("git = '  '", false).unwrap();
        let q_git_null = FileQuery::parse("git IS NULL", false).unwrap();
        let q_git_not_null = FileQuery::parse("git IS NOT NULL", false).unwrap();

        assert!(q_git_mod.matches(&f, &ctx(Some(" M"), None), now));
        assert!(!q_git_mod.matches(&f, &ctx(Some("  "), None), now));
        assert!(q_git_clean.matches(&f, &ctx(Some("  "), None), now));
        assert!(q_git_null.matches(&f, &ctx(None, None), now));
        assert!(!q_git_null.matches(&f, &ctx(Some("??"), None), now));
        assert!(q_git_not_null.matches(&f, &ctx(Some("??"), None), now));

        // dup column
        let q_dup_1 = FileQuery::parse("dup = 1", false).unwrap();
        let q_dup_null = FileQuery::parse("dup IS NULL", false).unwrap();
        let q_dup_not_null = FileQuery::parse("dup IS NOT NULL", false).unwrap();

        assert!(q_dup_1.matches(&f, &ctx(None, Some(1)), now));
        assert!(!q_dup_1.matches(&f, &ctx(None, Some(2)), now));
        assert!(!q_dup_1.matches(&f, &ctx(None, None), now));
        assert!(q_dup_null.matches(&f, &ctx(None, None), now));
        assert!(q_dup_not_null.matches(&f, &ctx(None, Some(1)), now));

        // type column & lazy evaluation
        let called = std::sync::atomic::AtomicBool::new(false);
        let lazy: &dyn Fn() -> Option<String> = &|| {
            called.store(true, std::sync::atomic::Ordering::SeqCst);
            Some("PNG image, 100 x 100".to_string())
        };
        let ctx_lazy = QueryContext {
            place: Some(place),
            git: None,
            dup: None,
            lazy_type: Some(lazy),
            lazy_stat: None,
            lazy_meta: None,
        };

        // When left condition is false, right condition (type) should not be evaluated
        let q_short = FileQuery::parse("ext = 'jpg' AND type LIKE 'PNG%'", false).unwrap();
        assert!(!q_short.matches(&f, &ctx_lazy, now));
        assert!(
            !called.load(std::sync::atomic::Ordering::SeqCst),
            "lazy_type should not be called when short-circuited"
        );

        // When left condition is true, right condition is evaluated
        let q_eval = FileQuery::parse("ext = 'png' AND type LIKE 'PNG%'", false).unwrap();
        assert!(q_eval.matches(&f, &ctx_lazy, now));
        assert!(
            called.load(std::sync::atomic::Ordering::SeqCst),
            "lazy_type should be called"
        );
    }

    #[test]
    fn dates_compare_as_text_and_as_an_age() {
        let mut f = file("a.txt", 1);
        // 990 days after 1970: ten days before `now` in `takes`.
        f.modified = Some(SystemTime::UNIX_EPOCH + Duration::from_secs(990 * 86_400));
        assert!(takes("age_days < 11 AND age_days > 9", &f));
        assert!(takes(
            "modified >= '1972-01-01' AND modified < '1973-01-01'",
            &f
        ));
        assert!(!takes("modified >= '1973-01-01'", &f));
        // A file with no date has neither.
        let undated = file("b.txt", 1);
        assert!(!takes("age_days < 11", &undated));
        assert!(takes("modified IS NULL", &undated));
    }

    #[test]
    fn with_ctrl_only_the_tagged_files_are_looked_at() {
        let mut f = file("a.txt", 1);
        let query = FileQuery::parse("size > 0", true).unwrap();
        assert!(!query.matches(&f, &QueryContext::default(), SystemTime::now()));
        f.tagged = true;
        assert!(query.matches(&f, &QueryContext::default(), SystemTime::now()));
        assert!(!query.needs_place());
        assert!(FileQuery::parse("depth > 2", false).unwrap().needs_place());
    }

    #[test]
    fn a_wrong_condition_says_what_is_wrong() {
        let err = FileQuery::parse("colour = 'red'", false).unwrap_err();
        assert!(
            err.starts_with("No column \"colour\": there are name, ext"),
            "{err}"
        );
        assert!(FileQuery::parse("size >", false).is_err());
        // A text compared with a number takes nothing, and does not fail.
        assert!(!takes("name > 5", &file("a", 1)));
    }

    #[test]
    fn contains_is_a_condition_of_its_own() {
        let q = FileQuery::parse("ext = 'md' AND contains('invoice')", false).unwrap();
        assert!(q.reads_contents() && q.needs_place());
        let q = FileQuery::parse("NOT contains('a') OR contains('b') OR contains('a')", false);
        let texts: Vec<String> = q.unwrap().terms().iter().map(|t| t.text.clone()).collect();
        assert_eq!(texts, ["a", "b"]);
        for (bad, says) in [
            ("contains('a') = 1", "a condition of its own"),
            ("contains(name)", "one text in quotes"),
            ("contains('')", "nothing to look for"),
            ("sum('a')", "No function sum()"),
            ("words('...')", "nothing to look for"),
        ] {
            let err = FileQuery::parse(bad, false).unwrap_err();
            assert!(err.contains(says), "{bad}: {err}");
        }
        // The table filter of the viewer takes no functions.
        assert!(SqlFilter::parse("contains('a')").is_err());
    }

    /// Files of `texts` in a folder, as candidates of the list.
    fn candidates(texts: &[(&str, &[u8])]) -> (tempfile::TempDir, Vec<Candidate>) {
        let tmp = crate::testing::tempdir();
        let dir = tmp.path().to_path_buf();
        let list = texts
            .iter()
            .map(|(name, text)| {
                std::fs::write(dir.join(name), text).unwrap();
                Candidate {
                    path: dir.join(name),
                    dir: dir.clone(),
                    depth: 0,
                    file: file(name, text.len() as u64),
                    git: None,
                    dup: None,
                }
            })
            .collect();
        (tmp, list)
    }

    fn run(query: &str, list: Vec<Candidate>) -> ContentJob {
        let q = FileQuery::parse(query, false).unwrap();
        let mut job = ContentJob::new(
            q,
            list,
            Box::new(crate::search::open_file),
            local_probes(),
            SystemTime::now(),
            &|_| None,
        );
        while !job.is_done() {
            job.step(Duration::from_millis(50));
        }
        job
    }

    fn names(job: ContentJob) -> Vec<String> {
        let q = job.finish();
        let mut found: Vec<String> = q
            .hits
            .unwrap()
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        found.sort();
        found
    }

    #[test]
    fn only_the_files_the_rest_cannot_decide_are_read() {
        let (_tmp, list) = candidates(&[
            ("a.md", b"the Invoice of May\n"),
            ("b.md", b"nothing here\n"),
            ("c.txt", b"an invoice, but not markdown\n"),
        ]);
        let job = run("ext = 'md' AND contains('invoice')", list);
        assert_eq!(job.total(), 2, "c.txt is decided without reading it");
        assert!(
            job.summary(false)
                .starts_with("1 file meets the condition (2 files read, with no index")
        );
        assert_eq!(names(job), ["a.md"]);
    }

    #[test]
    fn several_terms_or_and_not() {
        let texts: &[(&str, &[u8])] = &[
            ("both", b"apple\nbanana\n"),
            ("apple", b"apple pie\n"),
            ("none", b"cherry\n"),
        ];
        let (_tmp, list) = candidates(texts);
        assert_eq!(
            names(run("contains('apple') AND contains('banana')", list)),
            ["both"]
        );
        let (_tmp, list) = candidates(texts);
        assert_eq!(names(run("NOT contains('apple')", list)), ["none"]);
        let (_tmp, list) = candidates(texts);
        // `name = 'none'` decides that one without reading it.
        let job = run("name = 'none' OR contains('banana')", list);
        assert_eq!(job.total(), 2);
        assert_eq!(names(job), ["both", "none"]);
    }

    #[test]
    fn binary_files_and_links_are_left_out_and_said() {
        let (tmp, mut list) = candidates(&[("text", b"key here\n"), ("bin", b"key\0here\n")]);
        let mut link = file("link", 4);
        link.kind = FileKind::Symlink;
        list.push(Candidate {
            path: tmp.path().join("link"),
            dir: tmp.path().to_path_buf(),
            depth: 0,
            file: link,
            git: None,
            dup: None,
        });
        let job = run("contains('key')", list);
        assert_eq!(job.skipped.binary, 1);
        assert_eq!(job.skipped.links, 1);
        let said = job.summary(false);
        assert!(said.contains("left out: 1 binary, 1 links"), "{said}");
        assert_eq!(names(job), ["text"]);
    }

    /// `text` in UTF-16, little or big endian, with or without a BOM.
    fn utf16(text: &str, big: bool, bom: bool) -> Vec<u8> {
        let units = bom.then_some(0xFEFF).into_iter().chain(text.encode_utf16());
        units
            .flat_map(|u| {
                if big {
                    u.to_be_bytes()
                } else {
                    u.to_le_bytes()
                }
            })
            .collect()
    }

    #[test]
    fn utf16_is_told_by_its_mark_or_its_zeros() {
        assert_eq!(utf16_order(&utf16("ação", false, true)), Some(false));
        assert_eq!(utf16_order(&utf16("ação", true, true)), Some(true));
        assert_eq!(utf16_order(&utf16("invoice", false, false)), Some(false));
        assert_eq!(utf16_order(&utf16("invoice", true, false)), Some(true));
        // Zeros on both sides of the pairs, or too few: binary.
        assert_eq!(utf16_order(b"MZ\x90\0\x03\0\0\0\x04\0\0\0"), None);
        assert_eq!(utf16_order(b"key\0here\n"), None);
        assert_eq!(utf16_order(b"x\0"), None);
        assert_eq!(utf16_order(b"plain text"), None);
    }

    #[test]
    fn utf16_is_read_as_utf8_across_pieces() {
        let read = |bytes: &[u8], piece: usize| {
            let inner = std::io::BufReader::with_capacity(piece, std::io::Cursor::new(bytes));
            let mut out = String::new();
            let mut text = text_reader(inner).unwrap().expect("text");
            std::io::Read::read_to_string(&mut text, &mut out).unwrap();
            out
        };
        let text = "Fatura de março 🧾\r\nação";
        for piece in [1, 3, 4, 7, 4096] {
            for big in [false, true] {
                for bom in [false, true] {
                    assert_eq!(
                        read(&utf16(text, big, bom), piece),
                        text,
                        "{piece} {big} {bom}"
                    );
                }
            }
        }
        // A lone surrogate and a last odd byte are U+FFFD.
        assert_eq!(
            read(&[0xFF, 0xFE, b'a', 0, 0x00, 0xD8, b'b', 0, b'c'], 4),
            "a\u{FFFD}b\u{FFFD}"
        );
        // Plain text and Windows-1252 pass as they are.
        let inner = std::io::BufReader::with_capacity(3, &b"caf\xe9 au lait"[..]);
        let mut out = Vec::new();
        std::io::Read::read_to_end(&mut text_reader(inner).unwrap().unwrap(), &mut out).unwrap();
        assert_eq!(out, b"caf\xe9 au lait");
    }

    #[test]
    fn utf16_files_are_read_not_left_out_as_binary() {
        let le = utf16("A Fatura de Março\r\n", false, true);
        let be = utf16("a fatura de março\n", true, false);
        let (_tmp, list) = candidates(&[
            ("le.txt", &le),
            ("be.txt", &be),
            ("bin", b"MZ\x90\0\x03\0\0\0"),
        ]);
        let job = run("contains('março')", list);
        assert_eq!(job.skipped.binary, 1);
        assert_eq!(names(job), ["be.txt", "le.txt"]);
        let (_tmp, list) = candidates(&[("le.txt", &le), ("be.txt", &be)]);
        assert_eq!(
            names(run("words('fatura marco')", list)),
            ["be.txt", "le.txt"]
        );
        let (_tmp, list) = candidates(&[("le.txt", &le)]);
        assert_eq!(names(run("content LIKE '%de Mar%'", list)), ["le.txt"]);
    }

    #[test]
    fn a_file_gone_is_unreadable_and_the_rest_goes_on() {
        let (tmp, list) = candidates(&[("a", b"x\n"), ("b", b"x\n")]);
        std::fs::remove_file(tmp.path().join("a")).unwrap();
        let job = run("contains('x')", list);
        assert_eq!(job.skipped.unreadable, 1);
        assert!(job.summary(false).contains("First error:"));
        assert_eq!(names(job), ["b"]);
    }

    #[test]
    fn a_file_is_read_whole_for_one_term_until_told_to_stop() {
        let term = |text: &str, words: bool| Term {
            text: text.into(),
            words: words.then(|| word_pats(text)),
        };
        let read = |term: &Term, bytes: &[u8], stop: bool| {
            read_for(term, &mut std::io::Cursor::new(bytes.to_vec()), &|| stop)
        };
        assert_eq!(
            read(&term("voic", false), b"An Invoice\n", false).unwrap(),
            Some(true)
        );
        assert_eq!(
            read(&term("voic", true), b"An Invoice\n", false).unwrap(),
            Some(false)
        );
        assert_eq!(
            read(&term("invoice an", true), b"An Invoice\n", false).unwrap(),
            Some(true)
        );
        assert_eq!(read(&term("x", false), b"x\0", false).unwrap(), None);
        assert!(read(&term("x", false), b"x", true).is_err());
    }

    #[test]
    fn a_file_is_given_whole_piece_by_piece_until_told_to_stop() {
        let give = |bytes: &[u8], text_only: bool, stop: bool| {
            let mut got = Vec::new();
            // Pieces of 3 bytes, to see more than one.
            let mut reader = std::io::BufReader::with_capacity(3, std::io::Cursor::new(bytes));
            read_whole(&mut reader, text_only, &|| stop, &mut |piece| {
                got.extend_from_slice(piece)
            })
            .map(|whole| (whole, got))
        };
        assert_eq!(
            give(b"one\ntwo\n", true, false).unwrap(),
            (true, b"one\ntwo\n".to_vec())
        );
        assert_eq!(give(b"", true, false).unwrap(), (true, Vec::new()));
        // A binary file is left out of what reads text, and given to the rest.
        assert_eq!(give(b"a\0b", true, false).unwrap(), (false, Vec::new()));
        assert_eq!(
            give(b"a\0b", false, false).unwrap(),
            (true, b"a\0b".to_vec())
        );
        assert!(give(b"one", false, true).is_err());
    }

    #[test]
    fn words_are_split_the_same_whole_or_in_pieces() {
        assert_eq!(
            words_of("Ação, FATURA-2024 e ünico_x"),
            ["acao", "fatura", "2024", "e", "unico", "x"]
        );
        let text = "uma Fatura de março, paga em 2024; ação concluída.\n".repeat(50);
        let mut whole = Vec::new();
        let mut splitter = WordSplitter::default();
        for piece in text.as_bytes().chunks(7) {
            splitter.feed(piece, |w| whole.push(w));
        }
        splitter.finish(|w| whole.push(w));
        assert_eq!(whole, words_of(&text));
    }

    #[test]
    fn words_finds_whole_words_and_contains_pieces() {
        let texts: &[(&str, &[u8])] = &[
            ("a", "Fatura de Março\n".as_bytes()),
            ("b", b"faturamento anual\n"),
        ];
        let (_tmp, list) = candidates(texts);
        assert_eq!(names(run("words('fatura marco')", list)), ["a"]);
        let (_tmp, list) = candidates(texts);
        assert_eq!(names(run("words('fatur*')", list)), ["a", "b"]);
        let (_tmp, list) = candidates(texts);
        assert_eq!(names(run("words('fatur* anual')", list)), ["b"]);
        let (_tmp, list) = candidates(texts);
        assert_eq!(names(run("contains('fatura')", list)), ["a", "b"]);
    }

    #[test]
    fn what_an_index_answers_is_not_read() {
        let (_tmp, list) = candidates(&[("a", b"apple\n"), ("b", b"apple\n")]);
        let q = FileQuery::parse("words('apple')", false).unwrap();
        // The index says "a" has no apple: it is believed, and not read.
        let index = |c: &Candidate| (c.file.name == "a").then(|| Known::Terms(vec![Some(false)]));
        let mut job = ContentJob::new(
            q,
            list,
            Box::new(crate::search::open_file),
            local_probes(),
            SystemTime::now(),
            &index,
        );
        assert_eq!((job.total(), job.from_index), (1, 1));
        while !job.is_done() {
            job.step(Duration::from_millis(50));
        }
        assert!(job.summary(false).contains("1 answered by the index"));
        assert_eq!(names(job), ["b"]);
    }

    /// An expression of Ctrl+S, written for Ctrl+S and for W.
    #[derive(Debug, Clone)]
    enum Cond {
        Term(usize),
        And(Box<Cond>, Box<Cond>),
        Or(Box<Cond>, Box<Cond>),
        Not(Box<Cond>),
    }

    impl Cond {
        fn write(&self, terms: &[String], w: bool) -> String {
            match self {
                Cond::Term(i) if w => format!("contains('{}')", terms[*i]),
                Cond::Term(i) => format!("\"{}\"", terms[*i]),
                Cond::And(a, b) => format!("({} AND {})", a.write(terms, w), b.write(terms, w)),
                Cond::Or(a, b) => format!("({} OR {})", a.write(terms, w), b.write(terms, w)),
                Cond::Not(a) => format!("NOT ({})", a.write(terms, w)),
            }
        }
    }

    fn cond() -> impl proptest::strategy::Strategy<Value = Cond> {
        use proptest::prelude::*;
        (0usize..3)
            .prop_map(Cond::Term)
            .prop_recursive(4, 12, 2, |inner| {
                prop_oneof![
                    (inner.clone(), inner.clone()).prop_map(|(a, b)| Cond::And(a.into(), b.into())),
                    (inner.clone(), inner.clone()).prop_map(|(a, b)| Cond::Or(a.into(), b.into())),
                    inner.prop_map(|a| Cond::Not(a.into())),
                ]
            })
    }

    proptest::proptest! {
        #![proptest_config(proptest::prelude::ProptestConfig::with_cases(128))]
        /// `a AND b` in Ctrl+S and `contains('a') AND contains('b')` in W keep
        /// the same files, in text+Unicode and in text only.
        #[test]
        fn ctrl_s_and_w_contains_agree(
            cond in cond(),
            terms in proptest::collection::vec("[abAB éÉç]{1,3}", 3),
            texts in proptest::collection::vec("[abAB éÉç\n]{0,40}", 1..6),
        ) {
            use crate::search::{SearchJob, SearchSpec};
            use std::collections::HashMap;
            let dir = PathBuf::from("/m");
            let contents: HashMap<PathBuf, Vec<u8>> = texts
                .iter()
                .enumerate()
                .map(|(i, t)| (dir.join(i.to_string()), t.clone().into_bytes()))
                .collect();
            let opener = || -> Opener {
                let contents = contents.clone();
                Box::new(move |p: &Path| {
                    let data = contents.get(p).cloned().unwrap_or_default();
                    Ok(Box::new(std::io::Cursor::new(data)) as Box<dyn BufRead>)
                })
            };
            let list = (0..texts.len())
                .map(|i| Candidate {
                    path: dir.join(i.to_string()),
                    dir: dir.clone(),
                    depth: 0,
                    file: file(&i.to_string(), texts[i].len() as u64),
                    git: None,
                    dup: None,
                })
                .collect();
            let w = FileQuery::parse(&cond.write(&terms, true), false).unwrap();
            let mut job = ContentJob::new(
                w,
                list,
                opener(),
                local_probes(),
                SystemTime::now(),
                &|_| None,
            );
            while !job.is_done() {
                job.step(Duration::from_millis(50));
            }
            let mut by_w: Vec<usize> = (0..texts.len())
                .filter(|&i| job.hits().contains(&dir.join(i.to_string())))
                .collect();
            by_w.sort_unstable();
            for unicode in [true, false] {
                let spec = SearchSpec { unicode, ..SearchSpec::new(&cond.write(&terms, false)) };
                let items = (0..texts.len()).map(|i| (i, dir.join(i.to_string()))).collect();
                let mut search = SearchJob::new(spec, items, opener()).unwrap();
                let mut by_s = Vec::new();
                while !search.is_done() {
                    by_s.extend(search.step(Duration::from_millis(50)).into_iter().filter(|r| r.1).map(|r| r.0));
                }
                by_s.sort_unstable();
                proptest::prop_assert_eq!(&by_s, &by_w, "unicode {}", unicode);
            }
        }
    }
}
