//! seeK (K, Ctrl+K on the tagged files): finds files by what is known of
//! them and by the text inside them, in one box.
//!
//! What is typed is read one of three ways ([`Mode`]): words, looked for in
//! the name or the text of each file (`invoice march`); a condition in SQL
//! over the columns of the files (`ext = 'pdf' AND size > 1000000`, with
//! `content LIKE '%x%'` for the text); or a whole `SELECT`, which opens a
//! table. The box looks in a [`Universe`] chosen with Tab, reads the files
//! by itself when the condition needs their text (an index made with Alt+N
//! answers for words without reading), and when it finds nothing it says
//! what may have kept the files out. Enter shows what was found in the
//! file list, where every command works on it.

use std::collections::{HashMap, HashSet};
use std::io::BufRead;
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime};

use crate::catalog::CatalogRead;
use crate::disk_walk::{DiskWalk, Folder};
use crate::input::LineInput;
use crate::model::query::{
    Candidate, ContentJob, FileQuery, Skipped, Stat, Term, WordPat, words_of,
};
use crate::model::tree::NodeId;
use crate::pane::Pane;

/// One result found by the box.
#[derive(Debug, Clone)]
pub struct SearchResult {
    pub path: PathBuf,
    pub name: std::ffi::OsString,
    pub dir: PathBuf,
    pub size: u64,
    pub modified: Option<SystemTime>,
    pub line: Option<usize>,
    pub snippet: Option<String>,
    pub tagged: bool,
}

/// Where the box looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Universe {
    /// The tagged files, of everything logged.
    Tagged,
    /// The files of the list, as the file window shows them.
    Visible,
    /// The files of the folder, without its subfolders.
    Folder,
    /// The folder and all its subfolders, read from the disk if they are
    /// not logged yet.
    Branch,
    /// Every folder of the disk the folder is on, from its top, read
    /// without being logged ([`crate::disk_walk`]).
    Disk,
}

impl Universe {
    /// In the order the box shows them, and Tab goes through them.
    pub const ALL: [Universe; 5] = [
        Universe::Tagged,
        Universe::Visible,
        Universe::Folder,
        Universe::Branch,
        Universe::Disk,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Universe::Tagged => "tagged",
            Universe::Visible => "the list",
            Universe::Folder => "this folder",
            Universe::Branch => "folder and subfolders",
            Universe::Disk => "the whole disk",
        }
    }

    /// The next one (Tab), or the one before (Shift+Tab).
    pub fn next(self, forward: bool) -> Universe {
        let i = Universe::ALL.iter().position(|&u| u == self).unwrap_or(0);
        let n = Universe::ALL.len();
        Universe::ALL[if forward {
            (i + 1) % n
        } else {
            (i + n - 1) % n
        }]
    }
}

/// What the list leaves out of the files of the universe, before any
/// condition: for saying why nothing was found.
#[derive(Debug, Default, Clone)]
pub struct Census {
    /// Every file of the folders, shown or not.
    pub files: usize,
    /// Hidden, while hidden files are not shown.
    pub hidden: usize,
    /// Shown, but left out by the filespec.
    pub filespec: usize,
    /// Shown and tagged.
    pub tagged: usize,
    /// The first folder has subfolders.
    pub subfolders: bool,
}

/// How the box reads what was typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Words, each looked for in the name or the text of the file.
    Words,
    /// A condition in SQL.
    Condition,
    /// A whole query, `SELECT ...`: Enter opens its table.
    Select,
}

/// The words of SQL a condition is made of.
const KEYWORDS: [&str; 12] = [
    "and", "or", "not", "like", "ilike", "regexp", "in", "is", "null", "between", "true", "false",
];

/// Tells words from a condition. A condition has an operator or a text in
/// quotes (`ext = 'exe'`, `size>1000`, `contains('x')`), or is made only of column
/// names and words of SQL with at least one of those words or `tagged`
/// (`NOT tagged`). Everything else is words: `invoice 2026`, `name`.
pub fn mode_of(text: &str) -> Mode {
    let words: Vec<String> = text.split_whitespace().map(str::to_lowercase).collect();
    let Some(first) = words.first() else {
        return Mode::Words;
    };
    if first == "select" || first == "with" {
        return Mode::Select;
    }
    // One quote alone is a word's (`o'brien`, `d'água`); a text in quotes
    // has two.
    let quotes = |q: char| text.chars().filter(|&c| c == q).count() >= 2;
    if text.contains(['=', '<', '>', '!', '(', ')']) || quotes('\'') || quotes('"') {
        return Mode::Condition;
    }
    let sql = |w: &String| KEYWORDS.contains(&w.as_str()) || w == "tagged";
    let known =
        |w: &String| sql(w) || w == "content" || crate::model::query::COLUMNS.contains(&w.as_str());
    if words.iter().all(known) && words.iter().any(sql) {
        Mode::Condition
    } else {
        Mode::Words
    }
}

/// The condition the box runs for `text`: the text itself for a condition,
/// and for words, each one in the name (anywhere in it) or at the start of a
/// word of the text: `invoice` finds `Invoice-03.pdf` and a file that says
/// `invoices`. `None` with nothing typed.
pub fn condition(text: &str) -> Option<String> {
    match mode_of(text) {
        Mode::Condition | Mode::Select => Some(text.trim().to_string()),
        Mode::Words => {
            let parts: Vec<String> = text
                .split_whitespace()
                .map(|w| {
                    // The SQL here escapes a quote with a backslash; the
                    // `%` after the word keeps a backslash at its end from
                    // taking the closing quote.
                    let name = format!("name ILIKE '%{}%'", w.replace('\'', "\\'"));
                    let starts: Vec<String> = words_of(w).iter().map(|p| format!("{p}*")).collect();
                    if starts.is_empty() {
                        name
                    } else {
                        format!("({name} OR words('{}'))", starts.join(" "))
                    }
                })
                .collect();
            (!parts.is_empty()).then(|| parts.join(" AND "))
        }
    }
}

/// The parts of a condition joined by AND at its top (outside quotes and
/// parentheses), as they were typed: for saying which one no file meets.
pub fn and_parts(text: &str) -> Vec<String> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut depth = 0i32;
    let mut quoted = false;
    let lower = text.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            // A quote escaped inside a text in quotes does not end it.
            b'\\' if quoted => i += 1,
            b'\'' => quoted = !quoted,
            b'(' if !quoted => depth += 1,
            b')' if !quoted => depth -= 1,
            b'a' if !quoted
                && depth == 0
                && lower[i..].starts_with("and")
                && (i == 0 || bytes[i - 1].is_ascii_whitespace())
                && bytes.get(i + 3).is_none_or(u8::is_ascii_whitespace)
                // `BETWEEN 1 AND 2` keeps its AND.
                && !lower[start..i].split_whitespace().any(|w| w == "between") =>
            {
                parts.push(text[start..i].trim().to_string());
                start = i + 3;
                i += 3;
                continue;
            }
            _ => {}
        }
        i += 1;
    }
    parts.push(text[start..].trim().to_string());
    parts.retain(|p| !p.is_empty());
    parts
}

/// The folder just below `top` that holds most of `paths` (`target`), when
/// it holds at least half of them; `.` for the files of `top` itself.
fn most_in<'a>(
    top: &std::path::Path,
    paths: impl Iterator<Item = &'a std::path::Path>,
) -> Option<String> {
    let mut counts: HashMap<String, usize> = HashMap::new();
    let mut total = 0;
    for path in paths {
        total += 1;
        let Ok(rel) = path.strip_prefix(top) else {
            continue;
        };
        let mut parts = rel.components();
        let first = parts.next();
        let below = parts.next().is_some();
        let key = match first {
            Some(c) if below => c.as_os_str().to_string_lossy().into_owned(),
            _ => ".".to_string(),
        };
        *counts.entry(key).or_default() += 1;
    }
    let (folder, n) = counts
        .into_iter()
        .max_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)))?;
    (n * 2 >= total && folder != ".").then_some(folder)
}

/// How the box reads `text`, in a few words: for the line under it.
pub fn reading(text: &str) -> String {
    let text = text.trim();
    match mode_of(text) {
        Mode::Select => {
            "a whole query: Enter runs it on the place chosen and opens its table".into()
        }
        Mode::Condition => "a condition in SQL on what is known of each file".into(),
        Mode::Words => {
            let words: Vec<String> = text
                .split_whitespace()
                .map(|w| format!("\"{w}\""))
                .collect();
            match words.len() {
                0 => String::new(),
                1 => format!(
                    "{}: in the name, or at the start of a word of the text",
                    words[0]
                ),
                n => format!(
                    "{} and {}: each in the name, or at the start of a word of the text, in any order",
                    words[..n - 1].join(", "),
                    words[n - 1]
                ),
            }
        }
    }
}

/// Bytes the box reads by itself, without asking; more asks first.
const AUTO_READ: u64 = 2 << 30;

/// Maximum bytes read from a single file to find a snippet.
const MAX_SNIPPET_BYTES: usize = 1024 * 1024;
/// Maximum lines read from a file to find a snippet.
const MAX_SNIPPET_LINES: usize = 1000;
/// Maximum bytes per line when reading for snippet (prevents DOS on huge lines).
const MAX_LINE_READ: usize = 4096;

/// Sanitizes a line into a ~`max_len` character snippet:
/// - Replaces bidi controls and control characters with spaces.
/// - Collapses multiple spaces.
/// - Focuses around the first matching word if possible.
pub fn sanitize_snippet(line: &str, terms: &[Term], max_len: usize) -> String {
    let mut clean = String::with_capacity(line.len());
    let mut prev_space = false;
    for c in line.chars() {
        if crate::bidi::is_bidi(c) || c.is_control() {
            if !prev_space {
                clean.push(' ');
                prev_space = true;
            }
        } else {
            prev_space = c.is_whitespace();
            clean.push(c);
        }
    }
    let clean = clean.trim();
    if clean.is_empty() {
        return String::new();
    }

    let owned = snippet_pats(terms);
    let pats: Vec<&WordPat> = owned.iter().collect();

    // Where the first word that matches starts, in characters of `clean`.
    // Found word by word, as `words()` sees them: a lower case letter can
    // take more or fewer bytes than its capital, so a position in a lower
    // case copy of the text is not one in `clean`.
    let first_match_char_idx = first_match(clean, &pats);

    let total_chars = clean.chars().count();
    if total_chars <= max_len {
        return clean.to_string();
    }

    let start = match first_match_char_idx {
        Some(idx) if idx > 25 => (idx - 20).min(total_chars.saturating_sub(max_len)),
        _ => 0,
    };

    let snippet_chars: String = clean.chars().skip(start).take(max_len).collect();
    let mut result = String::new();
    if start > 0 {
        result.push('…');
    }
    result.push_str(snippet_chars.trim());
    if start + max_len < total_chars {
        result.push('…');
    }
    result
}

/// The words a snippet is looked for by: those of `words`, and the words of
/// the text of `contains` (`content LIKE`), each taken by its start.
fn snippet_pats(terms: &[Term]) -> Vec<WordPat> {
    terms
        .iter()
        .flat_map(|t| match &t.words {
            Some(words) => words.clone(),
            None => words_of(&t.text)
                .into_iter()
                .map(|word| WordPat { word, prefix: true })
                .collect(),
        })
        .collect()
}

/// The position, in characters, of the first word of `text` that one of
/// `pats` takes.
fn first_match(text: &str, pats: &[&WordPat]) -> Option<usize> {
    let mut word = String::new();
    let mut start = 0;
    for (i, c) in text.chars().chain(std::iter::once(' ')).enumerate() {
        if c.is_alphanumeric() {
            if word.is_empty() {
                start = i;
            }
            word.push(c);
        } else if !word.is_empty() {
            let found = words_of(&word)
                .first()
                .is_some_and(|w| pats.iter().any(|p| p.matches(w)));
            if found {
                return Some(start);
            }
            word.clear();
        }
    }
    None
}

/// Reads the start of a file (up to 1 MiB, 1,000 lines) to find the first
/// line where the words of `terms` appear.
pub fn find_snippet(reader: impl BufRead, terms: &[Term]) -> Option<(usize, String)> {
    let owned = snippet_pats(terms);
    let pats: Vec<&WordPat> = owned.iter().collect();
    if pats.is_empty() {
        return None;
    }

    let mut reader = reader;
    // Every byte read counts, also those of a line too long that are passed
    // over: a file of one huge line is not read whole.
    let mut bytes_read = 0;
    let mut line_buf = Vec::new();
    let mut first_partial: Option<(usize, String)> = None;

    for line_no in 1..=MAX_SNIPPET_LINES {
        line_buf.clear();
        let mut read_for_line = 0;
        let mut hit_newline = false;

        while read_for_line < MAX_LINE_READ {
            let chunk = reader.fill_buf().ok()?;
            if chunk.is_empty() {
                break;
            }
            if let Some(pos) = chunk.iter().position(|&b| b == b'\n') {
                let take = pos + 1;
                let actual = take.min(MAX_LINE_READ.saturating_sub(read_for_line));
                line_buf.extend_from_slice(&chunk[..actual]);
                reader.consume(take);
                bytes_read += take;
                read_for_line += actual;
                hit_newline = true;
                break;
            }
            let take = chunk.len().min(MAX_LINE_READ.saturating_sub(read_for_line));
            line_buf.extend_from_slice(&chunk[..take]);
            reader.consume(take);
            bytes_read += take;
            read_for_line += take;
        }

        if !hit_newline && read_for_line >= MAX_LINE_READ {
            // Discard remainder of oversized line up to newline
            while bytes_read < MAX_SNIPPET_BYTES {
                let chunk = reader.fill_buf().ok()?;
                if chunk.is_empty() {
                    break;
                }
                if let Some(pos) = chunk.iter().position(|&b| b == b'\n') {
                    reader.consume(pos + 1);
                    bytes_read += pos + 1;
                    break;
                }
                let len = chunk.len();
                reader.consume(len);
                bytes_read += len;
            }
        }

        if line_buf.is_empty() {
            break;
        }

        // Check for binary null byte
        if line_buf.contains(&0) {
            return None;
        }

        let line_str = String::from_utf8_lossy(&line_buf);
        let words_in_line = words_of(&line_str);

        let matches_all = pats
            .iter()
            .all(|pat| words_in_line.iter().any(|w| pat.matches(w)));
        if matches_all {
            return Some((line_no, sanitize_snippet(&line_str, terms, 80)));
        }

        if first_partial.is_none() {
            let matches_any = pats
                .iter()
                .any(|pat| words_in_line.iter().any(|w| pat.matches(w)));
            if matches_any {
                first_partial = Some((line_no, sanitize_snippet(&line_str, terms, 80)));
            }
        }

        if bytes_read >= MAX_SNIPPET_BYTES {
            break;
        }
    }

    first_partial
}

/// The search of a whole disk: the folders come from a thread, a batch at a
/// time, and each batch is decided (and its files read) as one
/// [`ContentJob`]. The results are kept by path only, as a disk has more
/// files than memory would hold.
///
/// With a catalog of the disk ([`crate::catalog`], Alt+N), its folders come
/// first, and what they find is shown before the walk ends; the walk then
/// decides again the files the catalog did not have as they are now, and
/// takes out what no longer meets the condition.
pub struct DiskSearch {
    pub top: PathBuf,
    /// Started now, or once the reading of the text is agreed to.
    pub walk: Option<DiskWalk>,
    /// The catalog being read, before the walk.
    pub catalog: Option<CatalogRead>,
    /// There is a catalog, to read once the reading starts.
    wants_catalog: bool,
    /// When the catalog was made.
    pub made: Option<SystemTime>,
    /// Why the catalog could not be read.
    pub catalog_broken: Option<String>,
    /// The files of the catalog ([`crate::catalog::mark`]): the walk does
    /// not count them again, and does not read their text again.
    known: HashSet<u64>,
    /// Files the catalog found that the walk has not seen yet: those left
    /// when it ends are gone.
    unconfirmed: HashSet<PathBuf>,
    /// The files the catalog had (and the walk is not counting again).
    pub from_catalog: usize,
    show_hidden: bool,
    query: FileQuery,
    /// The condition asks for the owner or the date of creation, which the
    /// catalog may have old: the walk decides its files again.
    uses_stat: bool,
    lookup: crate::index::Lookup,
    /// The batch being decided, and its files: path, size, date.
    job: Option<ContentJob>,
    /// That batch came from the catalog.
    job_from_catalog: bool,
    batch: Vec<(PathBuf, u64, Option<SystemTime>)>,
    /// Every file found.
    pub hits: HashSet<PathBuf>,
    pub skipped: Skipped,
}

impl DiskSearch {
    /// The condition with every file found: what the list shows.
    pub fn finish(self) -> FileQuery {
        self.query.with_hits(self.hits)
    }
}

/// The file is still as the catalog had it: the same size and date.
fn still_as(path: &std::path::Path, size: u64, modified: Option<SystemTime>) -> bool {
    std::fs::symlink_metadata(path).is_ok_and(|m| m.len() == size && m.modified().ok() == modified)
}

/// Results the box keeps to show; more are found and go to the list.
const MAX_SHOWN: usize = 100_000;

/// The state of the seeK box.
/// A search waiting for its indexes: what it found out before, to go on
/// with when the thread answers.
pub struct IndexWait {
    rx: std::sync::mpsc::Receiver<crate::index::Lookup>,
    _stop: StopOnDrop,
    text: String,
    query: FileQuery,
    candidates: Vec<Candidate>,
    dirs: Vec<NodeId>,
    tagged: bool,
}

/// Tells the thread of a search typed over to give up.
struct StopOnDrop(std::sync::Arc<std::sync::atomic::AtomicBool>);

impl Drop for StopOnDrop {
    fn drop(&mut self) {
        self.0.store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

pub struct Seek {
    pub input: LineInput,
    pub universe: Universe,
    /// The folder the box was opened from: "this folder" and the top of
    /// "folder and subfolders".
    pub origin: NodeId,
    pub last_edit: Instant,
    /// What the results answer: the text and the universe.
    searched: Option<(String, Universe)>,
    pub mode: Mode,
    /// What is wrong with the condition typed.
    pub error: Option<String>,
    pub results: Vec<SearchResult>,
    pub selected: usize,
    pub scroll: usize,
    pub page: usize,
    pub terms: Vec<Term>,
    /// The condition with what was found, for the list; with the reading of
    /// the files that only their text decides.
    pub job: Option<ContentJob>,
    /// The files of the universe the list shows (before the condition).
    pub candidates: usize,
    pub census: Census,
    pub reading: bool,
    /// The reading is big, or over SSH: asked first (y/n).
    pub confirming: bool,
    /// Enter came while reading: the list gets the results when it ends.
    pub apply_when_done: bool,
    /// Esc stopped the reading.
    pub stopped: bool,
    /// The branch was read from the disk for this origin.
    pub logged: bool,
    /// It is being read now.
    pub loading: bool,
    /// Why nothing was found, line by line.
    pub explanation: Vec<String>,
    /// The index of a branch could not be read.
    pub broken_index: Option<String>,
    /// F2 went this far back in the history.
    pub history_at: usize,
    /// The results found, by path, to show those the reading finds.
    known: HashMap<PathBuf, SearchResult>,
    /// The extensions of the universe, most common first, when a part on
    /// `ext` is what no file meets.
    exts: Vec<(String, usize)>,
    /// The parts of the condition no file meets.
    zero_parts: Vec<String>,
    /// Opens a result for its snippet, as the pane reads its files (on disk,
    /// or inside an open archive); `None` on a remote machine, where the
    /// screen would wait for the network.
    open: Option<crate::search::Opener>,
    remote: bool,
    /// The search of the whole disk, when that is the universe.
    pub disk: Option<DiskSearch>,
    /// The indexes being looked up for the words typed, in a thread: the
    /// box goes on taking keys meanwhile.
    pub index_wait: Option<IndexWait>,
    /// Enter found results outside the tree: asked whether the top of the
    /// disk may become the tree of the window (y/n).
    pub confirm_reroot: bool,
    /// The condition needs the text of the files (words, `contains`).
    pub reads_text: bool,
    /// The indexes of words that cover the place searched, or part of it.
    pub index_roots: Vec<PathBuf>,
    /// The files an index answered for, with no reading.
    pub from_index: usize,
    /// Where most of the files left to read are, below the place searched
    /// (`target`): what the index does not cover.
    pub unindexed_in: Option<String>,
    /// Ctrl+F: the form that writes the text of the box.
    pub form: Option<crate::seek_form::SeekForm>,
    /// The folder looked in (the top of the disk, on the whole disk): the
    /// folders of the results are said from it.
    pub origin_path: PathBuf,
    /// The text came back with K on what was found: as if it were selected,
    /// a letter typed takes its place, and an arrow keeps it to change it.
    pub selected_text: bool,
}

impl Seek {
    pub fn new(universe: Universe, origin: NodeId) -> Self {
        Seek {
            input: LineInput::new(""),
            universe,
            origin,
            last_edit: Instant::now(),
            searched: None,
            mode: Mode::Words,
            error: None,
            results: Vec::new(),
            selected: 0,
            scroll: 0,
            page: 10,
            terms: Vec::new(),
            job: None,
            candidates: 0,
            census: Census::default(),
            reading: false,
            confirming: false,
            apply_when_done: false,
            stopped: false,
            logged: false,
            loading: false,
            explanation: Vec::new(),
            broken_index: None,
            history_at: 0,
            known: HashMap::new(),
            exts: Vec::new(),
            zero_parts: Vec::new(),
            open: None,
            remote: false,
            disk: None,
            index_wait: None,
            confirm_reroot: false,
            reads_text: false,
            index_roots: Vec::new(),
            from_index: 0,
            unindexed_in: None,
            form: None,
            origin_path: PathBuf::new(),
            selected_text: false,
        }
    }

    /// The results do not answer what is typed, or the universe, yet.
    pub fn stale(&self) -> bool {
        self.searched.as_ref() != Some(&(self.input.text.clone(), self.universe))
    }

    /// Asks for the search again, as after a change of the files.
    pub fn invalidate(&mut self) {
        self.searched = None;
    }

    /// The box has work for `tick`: a search waiting for the pause in the
    /// typing, or files being read.
    pub fn wants_tick(&self) -> bool {
        self.stale() || self.reading || self.index_wait.is_some()
    }

    /// Nothing more to read: the results are all there are.
    pub fn done(&self) -> bool {
        !self.stale() && !self.reading && !self.confirming && self.index_wait.is_none()
    }

    /// What the reading left out.
    pub fn skipped(&self) -> Skipped {
        match (&self.disk, &self.job) {
            (Some(d), _) => d.skipped,
            (None, Some(j)) => j.skipped(),
            (None, None) => Skipped::default(),
        }
    }

    /// The bytes still to read.
    pub fn bytes_left(&self) -> u64 {
        self.job
            .as_ref()
            .map_or(0, |j| j.bytes_total.saturating_sub(j.bytes_done))
    }

    fn clear(&mut self) {
        self.error = None;
        self.results.clear();
        self.terms.clear();
        self.job = None;
        self.known.clear();
        self.reading = false;
        self.confirming = false;
        self.stopped = false;
        self.explanation.clear();
        self.zero_parts.clear();
        self.exts.clear();
        self.broken_index = None;
        self.disk = None;
        self.index_wait = None;
        self.confirm_reroot = false;
        self.reads_text = false;
        self.index_roots.clear();
        self.from_index = 0;
        self.unindexed_in = None;
        self.selected = 0;
        self.scroll = 0;
    }

    /// Runs what is typed over the universe: what the names, dates and sizes
    /// decide is there at once, and the files only their text decides are
    /// read in steps by [`Seek::step`] (or asked first, when they are many).
    pub fn update_search(&mut self, pane: &Pane) {
        let text = self.input.text.clone();
        self.origin_path = pane.tree.path(self.origin);
        if self.universe == Universe::Disk {
            self.origin_path = crate::disk_walk::top_of(&self.origin_path);
        }
        self.searched = Some((text.clone(), self.universe));
        self.clear();
        self.mode = mode_of(&text);
        // A whole query runs when Enter is pressed: on the list or its
        // tagged files, counted here, or on files read from the disk then
        // (`App::start_select_in`).
        if self.mode == Mode::Select {
            self.census = Census::default();
            self.candidates = match self.universe {
                Universe::Tagged | Universe::Visible => {
                    pane.list_count(self.universe == Universe::Tagged)
                }
                _ => 0,
            };
            return;
        }
        if self.universe == Universe::Disk {
            self.start_disk(pane, &text);
            return;
        }
        let (dirs, tagged) = pane.seek_dirs(self.universe, self.origin);
        self.census = pane.census(&dirs);
        let candidates = pane.candidates_in(&dirs, tagged);
        self.candidates = candidates.len();
        let local = pane.remote.is_none() && pane.archive.is_none();
        let Some(cond) = condition(&text) else {
            // Nothing typed: which indexes would answer for words here.
            if local {
                self.index_roots = crate::index::touching(&pane.tree.path(self.origin));
            }
            return;
        };
        if self.mode == Mode::Select {
            return;
        }
        let query = match FileQuery::parse(&cond, tagged) {
            Ok(q) => q,
            Err(e) => {
                self.error = Some(e);
                return;
            }
        };
        let root = pane.tree.path(crate::model::tree::ROOT);
        if query.reads_contents() && local && pane.tree.reads_slowly(&root) {
            self.error = Some(
                "The text of the files is not read on a cloud mount: each one would be downloaded"
                    .into(),
            );
            return;
        }
        self.terms = query.terms().to_vec();
        self.reads_text = query.reads_contents();
        let uses_index = self.terms.iter().any(|t| t.words.is_some()) && local;
        let roots = if uses_index {
            crate::index::located(&crate::index::touching(&root))
        } else {
            Vec::new()
        };
        self.index_roots = roots.iter().map(|(r, _)| r.clone()).collect();
        if roots.is_empty() {
            let lookup = crate::index::Lookup::default();
            self.found_in_index(pane, &text, query, candidates, &dirs, tagged, lookup);
            return;
        }
        // An index of a whole disk takes seconds to look up the first time:
        // in a thread, so that typing goes on.
        let (tx, rx) = std::sync::mpsc::channel();
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (terms, flag) = (self.terms.clone(), stop.clone());
        let spawned = std::thread::Builder::new()
            .name("seek-index".into())
            .spawn(move || {
                let lookup = crate::index::lookup_under(&roots, &terms, Some(&root), &flag);
                let _ = tx.send(lookup);
            });
        if spawned.is_err() {
            let lookup = crate::index::Lookup::default();
            self.found_in_index(pane, &text, query, candidates, &dirs, tagged, lookup);
            return;
        }
        self.index_wait = Some(IndexWait {
            rx,
            _stop: StopOnDrop(stop),
            text,
            query,
            candidates,
            dirs,
            tagged,
        });
    }

    /// Whether the indexes answered the search waiting for them: then it
    /// goes on with what they said.
    fn poll_index(&mut self, pane: &Pane) {
        let Some(wait) = &self.index_wait else {
            return;
        };
        let lookup = match wait.rx.try_recv() {
            Ok(lookup) => lookup,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => crate::index::Lookup::default(),
        };
        let Some(wait) = self.index_wait.take() else {
            return;
        };
        let IndexWait {
            text,
            query,
            candidates,
            dirs,
            tagged,
            ..
        } = wait;
        self.found_in_index(pane, &text, query, candidates, &dirs, tagged, lookup);
    }

    /// The rest of [`Seek::update_search`], once the indexes answered.
    #[allow(clippy::too_many_arguments)]
    fn found_in_index(
        &mut self,
        pane: &Pane,
        text: &str,
        query: FileQuery,
        candidates: Vec<Candidate>,
        dirs: &[NodeId],
        tagged: bool,
        lookup: crate::index::Lookup,
    ) {
        self.broken_index = lookup.broken.first().map(|(root, why)| {
            format!(
                "The index of {} could not be read ({why}): Alt+N, Enter on it, makes it again",
                root.display()
            )
        });
        self.known = candidates
            .iter()
            .map(|c| {
                let result = SearchResult {
                    path: c.path.clone(),
                    name: c.file.name.clone(),
                    dir: c.dir.clone(),
                    size: c.file.size,
                    modified: c.file.modified,
                    line: None,
                    snippet: None,
                    tagged: c.file.tagged,
                };
                (c.path.clone(), result)
            })
            .collect();
        // What no file meets, part by part, when the names, dates and sizes
        // already say that nothing is found.
        let parts: Vec<String> = if self.mode == Mode::Condition {
            and_parts(text)
        } else {
            Vec::new()
        };
        let now = SystemTime::now();
        self.remote = pane.remote.is_some();
        self.open = pane.remote.is_none().then(|| pane.content_opener());
        let job = ContentJob::new(
            query,
            candidates,
            pane.content_opener(),
            pane.probes(),
            now,
            &|c| lookup.answer(c),
        );
        let nothing = job.found() == 0 && job.total() == 0;
        // Taken again only when nothing was found: it is rarely needed.
        let candidates = if nothing {
            pane.candidates_in(dirs, tagged)
        } else {
            Vec::new()
        };
        if nothing && parts.len() == 1 && !self.terms.is_empty() {
            // One part, with the text: what is not found is the text.
        } else if nothing && parts.len() == 1 {
            self.zero_parts = parts;
        } else if nothing {
            for part in parts {
                let Ok(q) = FileQuery::parse(&part, tagged) else {
                    continue;
                };
                if q.reads_contents() {
                    continue;
                }
                let one = ContentJob::new(
                    q,
                    pane.candidates_in(dirs, tagged),
                    pane.content_opener(),
                    pane.probes(),
                    now,
                    &|_| None,
                );
                if one.found() == 0 {
                    self.zero_parts.push(part);
                }
            }
        }
        if nothing
            && (self.zero_parts.iter().any(|p| mentions_ext(p))
                || (self.zero_parts.is_empty() && mentions_ext(text)))
        {
            let mut counts: HashMap<String, usize> = HashMap::new();
            for c in &candidates {
                let ext = std::path::Path::new(&c.file.name)
                    .extension()
                    .map(|e| e.to_string_lossy().to_lowercase())
                    .unwrap_or_default();
                *counts.entry(ext).or_default() += 1;
            }
            let mut exts: Vec<(String, usize)> = counts.into_iter().collect();
            exts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            exts.truncate(8);
            self.exts = exts;
        }
        self.from_index = job.from_index;
        let top = pane.tree.path(self.origin);
        self.unindexed_in = most_in(&top, job.to_read());
        self.job = Some(job);
        self.take_hits();
        if self.job.as_ref().is_some_and(|j| j.total() > 0) {
            if self.remote || self.bytes_left() > AUTO_READ {
                self.confirming = true;
            } else {
                self.reading = true;
            }
        } else {
            self.explain();
        }
    }

    /// The whole disk: nothing is known before the walk, which starts at
    /// once, or after asking when the text of the files is to be read.
    fn start_disk(&mut self, pane: &Pane, text: &str) {
        self.census = Census::default();
        self.candidates = 0;
        let Some(cond) = condition(text) else {
            // Nothing typed: which indexes would answer for words here.
            if pane.remote.is_none() && pane.archive.is_none() {
                let top = crate::disk_walk::top_of(&pane.tree.path(self.origin));
                self.index_roots = crate::index::touching(&top);
            }
            return;
        };
        if self.mode == Mode::Select {
            return;
        }
        if pane.remote.is_some() || pane.archive.is_some() {
            self.error = Some("The whole disk is only for the folders of this machine".into());
            return;
        }
        let top = crate::disk_walk::top_of(&pane.tree.path(self.origin));
        if pane.tree.reads_slowly(&top) {
            self.error = Some(
                "The whole disk is not read on a cloud mount: each folder would be downloaded"
                    .into(),
            );
            return;
        }
        let query = match FileQuery::parse(&cond, false) {
            Ok(q) => q,
            Err(e) => {
                self.error = Some(e);
                return;
            }
        };
        self.terms = query.terms().to_vec();
        self.reads_text = query.reads_contents();
        if self.terms.iter().any(|t| t.words.is_some()) {
            self.index_roots = crate::index::touching(&top);
        }
        let lookup = if self.terms.iter().any(|t| t.words.is_some()) {
            crate::index::lookup(&crate::index::touching(&top), query.terms())
        } else {
            crate::index::Lookup::default()
        };
        let reads = query.reads_contents();
        let uses_stat = query.uses_stat();
        let (wants_catalog, made, catalog_broken) = match crate::catalog::about(&top) {
            None => (false, None, None),
            Some(Ok(about)) => (true, Some(about.made), None),
            Some(Err(e)) => (false, None, Some(e)),
        };
        self.open = Some(Box::new(crate::search::open_file));
        self.disk = Some(DiskSearch {
            top,
            walk: None,
            catalog: None,
            wants_catalog,
            made,
            catalog_broken,
            known: HashSet::new(),
            unconfirmed: HashSet::new(),
            from_catalog: 0,
            show_hidden: pane.tree.show_hidden,
            query,
            uses_stat,
            lookup,
            job: None,
            job_from_catalog: false,
            batch: Vec::new(),
            hits: HashSet::new(),
            skipped: Skipped::default(),
        });
        if reads {
            self.confirming = true;
        } else {
            self.start_reading();
        }
    }

    /// The whole disk: takes the folders read (from the catalog first, if
    /// there is one), decides them a batch at a time, and reads their files,
    /// for at most `budget`.
    fn step_disk(&mut self, budget: Duration, pane: &Pane) {
        let until = Instant::now() + budget;
        let mut finished = false;
        let mut found = Vec::new();
        let mut gone = HashSet::new();
        let Some(d) = &mut self.disk else {
            return;
        };
        loop {
            if let Some(job) = &mut d.job {
                job.step(until.saturating_duration_since(Instant::now()));
                if !job.is_done() {
                    break;
                }
                let job = d.job.take().expect("a job");
                d.skipped.add(job.skipped());
                let hits = job.hits();
                for (path, size, modified) in d.batch.drain(..) {
                    if hits.contains(&path) {
                        // Changed since the catalog: the walk decides it.
                        if d.job_from_catalog && !still_as(&path, size, modified) {
                            continue;
                        }
                        if d.job_from_catalog {
                            d.unconfirmed.insert(path.clone());
                        }
                        if d.hits.insert(path.clone()) {
                            found.push(SearchResult {
                                name: path.file_name().unwrap_or_default().to_owned(),
                                dir: path.parent().map(PathBuf::from).unwrap_or_default(),
                                path,
                                size,
                                modified,
                                line: None,
                                snippet: None,
                                tagged: false,
                            });
                        }
                    } else if !d.job_from_catalog && d.hits.remove(&path) {
                        gone.insert(path);
                    }
                }
            }
            if Instant::now() >= until {
                break;
            }
            let (folders, from_catalog) = if let Some(catalog) = &mut d.catalog {
                let folders = catalog.take(32);
                if folders.is_empty() {
                    if catalog.is_done() {
                        d.catalog_broken = catalog.broken();
                        d.catalog = None;
                        continue;
                    }
                    std::thread::sleep(
                        until
                            .saturating_duration_since(Instant::now())
                            .min(Duration::from_millis(10)),
                    );
                    break;
                }
                (folders, true)
            } else {
                let Some(walk) = &mut d.walk else {
                    break;
                };
                let folders = walk.take(32);
                if folders.is_empty() {
                    if walk.is_done() {
                        finished = true;
                    } else {
                        // The thread is reading: no turning round meanwhile.
                        std::thread::sleep(
                            until
                                .saturating_duration_since(Instant::now())
                                .min(Duration::from_millis(10)),
                        );
                    }
                    break;
                }
                (folders, false)
            };
            let mut candidates = Vec::new();
            let mut stats = HashMap::new();
            for Folder {
                dir,
                depth,
                files,
                stats: kept,
                ..
            } in folders
            {
                let mut kept = kept.into_iter();
                for file in files {
                    let stat = kept.next();
                    let path = dir.join(&file.name);
                    let mark = crate::catalog::mark(&path, &file);
                    // Counted, and decided, once: by the catalog. Again only
                    // what may have changed with the same mark: its owner.
                    let counted = if from_catalog {
                        d.known.insert(mark);
                        true
                    } else {
                        if !d.unconfirmed.is_empty() {
                            d.unconfirmed.remove(&path);
                        }
                        let known = d.known.contains(&mark);
                        if known && !d.uses_stat {
                            continue;
                        }
                        !known
                    };
                    if counted {
                        self.census.files += 1;
                    }
                    if !d.show_hidden && file.is_hidden() {
                        self.census.hidden += usize::from(counted);
                        continue;
                    }
                    if !pane.filespec.matches_entry(&file) {
                        self.census.filespec += usize::from(counted);
                        continue;
                    }
                    if d.uses_stat
                        && let Some(stat) = stat
                    {
                        stats.insert(path.clone(), stat);
                    }
                    d.batch.push((path.clone(), file.size, file.modified));
                    if counted {
                        self.candidates += 1;
                        d.from_catalog += usize::from(from_catalog);
                    }
                    candidates.push(Candidate {
                        path,
                        dir: dir.clone(),
                        depth,
                        file,
                        git: None,
                        dup: None,
                    });
                }
            }
            let lookup = &d.lookup;
            d.job_from_catalog = from_catalog;
            d.job = Some(ContentJob::new(
                d.query.clone(),
                candidates,
                Box::new(crate::search::open_file),
                crate::model::query::Probes {
                    type_of: Box::new(|path, f| {
                        crate::filetype::describe(path, f.kind, f.size, true)
                    }),
                    // The catalog's, for its files; the disk's, for the walk's.
                    stat_of: Box::new(move |path| {
                        stats
                            .get(path)
                            .cloned()
                            .unwrap_or_else(|| Stat::of_disk(path))
                    }),
                    meta_of: Box::new(crate::meta::read),
                },
                SystemTime::now(),
                &|c| lookup.answer(c),
            ));
        }
        if finished {
            // What the catalog found and the walk did not see is gone.
            for path in d.unconfirmed.drain() {
                if d.hits.remove(&path) {
                    gone.insert(path);
                }
            }
        }
        if !gone.is_empty() {
            self.results.retain(|r| !gone.contains(&r.path));
            self.selected = self.selected.min(self.results.len().saturating_sub(1));
        }
        if !found.is_empty() || !gone.is_empty() {
            let selected = self.results.get(self.selected).map(|r| r.path.clone());
            for r in found {
                if self.results.len() >= MAX_SHOWN {
                    break;
                }
                let at = self
                    .results
                    .partition_point(|x| (&x.name, &x.dir) < (&r.name, &r.dir));
                self.results.insert(at, r);
            }
            if let Some(path) = selected {
                self.selected = self
                    .results
                    .iter()
                    .position(|r| r.path == path)
                    .unwrap_or(0);
            }
            self.keep_visible();
            self.ensure_snippets();
        }
        if finished {
            self.reading = false;
            self.explain();
        }
    }

    /// How many files were found: on the whole disk, more than the box shows.
    pub fn found(&self) -> usize {
        self.disk
            .as_ref()
            .map_or(self.results.len(), |d| d.hits.len())
    }

    /// The hits of the job not among the results yet.
    fn take_hits(&mut self) {
        let Some(job) = &self.job else {
            return;
        };
        if job.found() == self.results.len() {
            return;
        }
        let have: std::collections::HashSet<PathBuf> =
            self.results.iter().map(|r| r.path.clone()).collect();
        let new: Vec<SearchResult> = job
            .hits()
            .iter()
            .filter(|p| !have.contains(*p))
            .filter_map(|p| self.known.get(p).cloned())
            .collect();
        let selected = self.results.get(self.selected).map(|r| r.path.clone());
        self.results.extend(new);
        self.results
            .sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.dir.cmp(&b.dir)));
        if let Some(path) = selected {
            self.selected = self
                .results
                .iter()
                .position(|r| r.path == path)
                .unwrap_or(0);
        }
        self.keep_visible();
        self.ensure_snippets();
    }

    /// Starts the reading the box asked about.
    pub fn start_reading(&mut self) {
        if let Some(d) = &mut self.disk {
            if d.wants_catalog {
                d.wants_catalog = false;
                match CatalogRead::open(&d.top, d.show_hidden) {
                    Some(Ok(read)) => d.catalog = Some(read),
                    Some(Err(e)) => d.catalog_broken = Some(e),
                    None => {}
                }
            }
            if d.walk.is_none() {
                d.walk = Some(DiskWalk::start(d.top.clone(), d.show_hidden));
            }
            self.reading = true;
            self.stopped = false;
        } else if self.job.as_ref().is_some_and(|j| !j.is_done()) {
            self.reading = true;
            self.stopped = false;
        }
        self.confirming = false;
    }

    /// Esc while reading: what was found so far stays.
    pub fn stop_reading(&mut self) {
        if let Some(d) = &mut self.disk {
            // The thread ends; what was found, and what was counted, stays.
            if let Some(walk) = &d.walk {
                walk.halt();
            }
            if let Some(catalog) = &d.catalog {
                catalog.halt();
            }
            d.job = None;
        }
        self.reading = false;
        self.confirming = false;
        self.apply_when_done = false;
        self.stopped = true;
        self.explain();
    }

    /// Reads the files for at most `budget`.
    pub fn step(&mut self, budget: Duration, pane: &Pane) {
        self.poll_index(pane);
        if !self.reading {
            return;
        }
        if self.disk.is_some() {
            self.step_disk(budget, pane);
            return;
        }
        let Some(job) = &mut self.job else {
            self.reading = false;
            return;
        };
        job.step(budget);
        let finished = job.is_done();
        self.take_hits();
        if finished {
            self.reading = false;
            self.explain();
        }
    }

    /// Says what may have kept the files out, when nothing was found.
    fn explain(&mut self) {
        self.explanation = if self.results.is_empty() && self.error.is_none() {
            explanation(self)
        } else {
            Vec::new()
        };
    }

    /// Extracts snippets for the rows on the screen.
    pub fn ensure_snippets(&mut self) {
        if self.terms.is_empty() {
            return;
        }
        let start = self.scroll;
        let end = (self.scroll + self.page.max(10)).min(self.results.len());
        for i in start..end {
            if self.results[i].snippet.is_none() {
                let (path, terms) = (&self.results[i].path, &self.terms);
                // A file that makes the reading fail shows no snippet.
                let found = self.open.as_ref().and_then(|open| {
                    let reader = open(path).ok()?;
                    crate::panic_guard::catch(|| find_snippet(reader, terms)).flatten()
                });
                if let Some((line, snip)) = found {
                    self.results[i].line = Some(line);
                    self.results[i].snippet = Some(snip);
                } else {
                    self.results[i].snippet = Some(String::new());
                }
            }
        }
    }

    /// Moves the selection cursor by `delta`.
    pub fn move_cursor(&mut self, delta: isize) {
        if self.results.is_empty() {
            self.selected = 0;
            self.scroll = 0;
            return;
        }
        let len = self.results.len();
        if delta < 0 {
            self.selected = self.selected.saturating_sub((-delta) as usize);
        } else {
            self.selected = (self.selected + delta as usize).min(len.saturating_sub(1));
        }
        self.keep_visible();
        self.ensure_snippets();
    }

    /// Ensures the selected row is visible within `scroll .. scroll + page`.
    pub fn keep_visible(&mut self) {
        let page = self.page.max(1);
        if self.selected < self.scroll {
            self.scroll = self.selected;
        } else if self.selected >= self.scroll + page {
            self.scroll = self.selected + 1 - page;
        }
        self.scroll = self.scroll.min(self.results.len().saturating_sub(page));
    }
}

/// The part is about the extension.
fn mentions_ext(part: &str) -> bool {
    part.split(|c: char| !c.is_alphanumeric() && c != '_')
        .any(|w| w.eq_ignore_ascii_case("ext"))
}

/// The lines that say why nothing was found: what the universe holds, the
/// parts of the condition no file meets, the files not read, and what the
/// list itself leaves out.
fn explanation(seek: &Seek) -> Vec<String> {
    let g = |n: usize| crate::info::group(n as u64);
    let plural = |n: usize, one: &str, many: &str| {
        if n == 1 {
            format!("1 {one}")
        } else {
            format!("{} {many}", g(n))
        }
    };
    let mut lines = Vec::new();
    let census = &seek.census;
    if seek.candidates == 0 {
        lines.push(match seek.universe {
            Universe::Tagged if census.tagged == 0 => {
                "No file is tagged: Tab looks in the folder and its subfolders instead".to_string()
            }
            _ => format!(
                "There are no files to look in, in {}",
                seek.universe.label()
            ),
        });
    } else if seek.stopped
        && let Some(d) = &seek.disk
    {
        let folders = d.walk.as_ref().map_or(0, DiskWalk::folders);
        lines.push(format!(
            "Stopped after looking at {} files in {} folders of {}",
            g(seek.candidates),
            g(folders),
            d.top.display()
        ));
        if d.made.is_none() {
            lines.push(
                "Alt+N, then F, makes a catalog of the disk: then seeK answers before the walk ends"
                    .to_string(),
            );
        }
    } else if seek.stopped
        && let Some(job) = &seek.job
    {
        lines.push(format!(
            "Stopped after reading {} of {} files: Enter goes on reading",
            g(job.done()),
            g(job.total())
        ));
    }
    for part in &seek.zero_parts {
        lines.push(format!("No file here meets: {part}"));
    }
    if !seek.exts.is_empty() {
        let list: Vec<String> = seek
            .exts
            .iter()
            .map(|(e, n)| {
                let e = if e.is_empty() { "(none)" } else { e.as_str() };
                format!("{e} ({})", g(*n))
            })
            .collect();
        lines.push(format!("  The extensions here: {}", list.join(", ")));
    }
    {
        let s = seek.skipped();
        let mut parts = Vec::new();
        for (count, what) in [
            (s.binary, "binary"),
            (s.too_big, "over 256 MiB"),
            (s.links, "links"),
            (s.unreadable, "unreadable"),
        ] {
            if count > 0 {
                parts.push(format!("{} {what}", g(count)));
            }
        }
        if !parts.is_empty() {
            let total = s.binary + s.too_big + s.links + s.unreadable;
            lines.push(format!(
                "{} not read: {}",
                plural(total, "file was", "files were"),
                parts.join(", ")
            ));
        }
    }
    if seek.mode == Mode::Words && seek.candidates > 0 {
        lines.push(
            "Each word must be in the name, or begin a word of the text inside: invoice finds invoices, not reinvoice"
                .to_string(),
        );
    }
    if census.hidden > 0 {
        lines.push(format!(
            "{} not looked in: hidden files are not shown (F12, page 2, shows them)",
            plural(census.hidden, "hidden file was", "hidden files were")
        ));
    }
    if census.filespec > 0 {
        lines.push(format!(
            "The filespec leaves {} out (F changes it)",
            plural(census.filespec, "file", "files")
        ));
    }
    match seek.universe {
        Universe::Folder if census.subfolders => {
            lines.push("Only this folder was looked in: Tab takes in its subfolders".to_string());
        }
        Universe::Visible => {
            lines
                .push("Only the files of the list were looked in: Tab looks elsewhere".to_string());
        }
        Universe::Tagged if census.tagged > 0 => {
            lines.push("Only the tagged files were looked in: Tab looks elsewhere".to_string());
        }
        _ => {}
    }
    if let Some(walk) = seek.disk.as_ref().and_then(|d| d.walk.as_ref())
        && walk.unreadable() > 0
    {
        lines.push(format!(
            "{} could not be read (no permission): their files were not looked at",
            plural(walk.unreadable(), "folder", "folders")
        ));
    }
    if let Some(e) = seek.disk.as_ref().and_then(|d| d.catalog_broken.as_ref()) {
        lines.push(format!("The catalog of the disk was not read ({e})"));
    }
    if let Some(broken) = &seek.broken_index {
        lines.push(broken.clone());
    }
    lines
}

#[cfg(test)]
mod tests {
    #[test]
    fn most_files_to_read_are_said_by_their_folder() {
        use std::path::{Path, PathBuf};
        let top = Path::new("/p");
        let paths: Vec<PathBuf> = ["/p/target/a", "/p/target/b/c", "/p/src/x", "/p/y"]
            .iter()
            .map(PathBuf::from)
            .collect();
        assert_eq!(
            super::most_in(top, paths.iter().map(PathBuf::as_path)).as_deref(),
            Some("target")
        );
        // No folder with half of them: nothing to say.
        let spread: Vec<PathBuf> = ["/p/a/1", "/p/b/2", "/p/c/3"]
            .iter()
            .map(PathBuf::from)
            .collect();
        assert_eq!(
            super::most_in(top, spread.iter().map(PathBuf::as_path)),
            None
        );
    }

    #[test]
    fn the_line_under_the_box_says_how_the_text_is_read() {
        assert_eq!(
            super::reading("invoice"),
            "\"invoice\": in the name, or at the start of a word of the text"
        );
        assert!(
            super::reading("invoice march 2026")
                .starts_with("\"invoice\", \"march\" and \"2026\": each")
        );
        assert!(super::reading("size > 5").starts_with("a condition in SQL"));
        assert!(super::reading("SELECT 1").starts_with("a whole query"));
    }

    #[test]
    fn an_escaped_quote_does_not_end_the_text_in_quotes() {
        assert_eq!(
            super::and_parts("name LIKE '%o\\'brien AND x%' AND ext = 'pdf'"),
            ["name LIKE '%o\\'brien AND x%'", "ext = 'pdf'"]
        );
    }

    use super::*;
    use std::io::Read;

    #[test]
    fn sanitize_snippet_strips_controls_and_bidi() {
        let terms = vec![Term {
            text: "fatura".to_string(),
            words: Some(vec![WordPat {
                word: "fatura".to_string(),
                prefix: false,
            }]),
        }];
        let raw = "Relatório\tcom \u{202E}fatura\u{202C} de teste\r\n";
        let clean = sanitize_snippet(raw, &terms, 80);
        assert!(!clean.contains('\t'));
        assert!(!clean.contains('\r'));
        assert!(!clean.contains('\n'));
        assert!(!crate::bidi::has_bidi(&clean));
        assert!(clean.contains("fatura"));
    }

    fn term(word: &str) -> Vec<Term> {
        vec![Term {
            text: word.into(),
            words: Some(vec![WordPat {
                word: word.into(),
                prefix: false,
            }]),
        }]
    }

    /// A lower case letter can take more bytes than its capital: `İ` (2
    /// bytes) is `i̇` (3). The snippet once cut the line where the lower case
    /// copy said, in the middle of an `é`, and Xylem fell.
    #[test]
    fn a_snippet_is_cut_between_characters() {
        let line = format!("{}tantivy{}", "İ".repeat(30), "é".repeat(100));
        let snippet = sanitize_snippet(&line, &term("tantivy"), 80);
        assert!(snippet.contains("tantivy"), "{snippet}");
        // The words are found without accents, as words() finds them.
        let line = format!("{} a Ação final", "x".repeat(100));
        let snippet = sanitize_snippet(&line, &term("acao"), 40);
        assert!(snippet.contains("Ação"), "{snippet}");
    }

    /// Counts what is read through it.
    struct Counting<R> {
        inner: R,
        read: usize,
    }

    impl<R: std::io::Read> std::io::Read for Counting<R> {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            let n = self.inner.read(buf)?;
            self.read += n;
            Ok(n)
        }
    }

    /// A file of one huge line was read whole to find a snippet.
    #[test]
    fn a_snippet_reads_at_most_its_limit() {
        let mut counting = Counting {
            inner: std::io::repeat(b'a').take(64 << 20),
            read: 0,
        };
        let reader = std::io::BufReader::new(&mut counting);
        assert_eq!(find_snippet(reader, &term("tantivy")), None);
        assert!(
            counting.read <= MAX_SNIPPET_BYTES + (64 << 10),
            "{} bytes read",
            counting.read
        );
    }

    #[test]
    fn a_condition_typed_in_the_box_is_told_apart_from_words() {
        for condition in [
            "ext = 'exe'",
            "ext='exe'",
            "size > 1000000",
            "name LIKE 'rel%'",
            "ext IN ('md', 'txt')",
            "tagged IS NOT NULL",
            "git != '  '",
            "NOT tagged",
            "tagged",
            "contains('x')",
        ] {
            assert_eq!(mode_of(condition), Mode::Condition, "{condition}");
        }
        for words in [
            "invoice 2026",
            "name of the file",
            "size matters",
            "type",
            "",
            "name",
        ] {
            assert_eq!(mode_of(words), Mode::Words, "{words}");
        }
        assert_eq!(mode_of("SELECT ext, count(*) FROM files"), Mode::Select);
        assert_eq!(
            mode_of("with x as (select 1) select * from x"),
            Mode::Select
        );
    }

    #[test]
    fn words_are_looked_for_in_the_name_or_at_the_start_of_words_of_the_text() {
        assert_eq!(condition("  "), None);
        assert_eq!(
            condition("Fatura mar").unwrap(),
            "(name ILIKE '%Fatura%' OR words('fatura*')) AND (name ILIKE '%mar%' OR words('mar*'))"
        );
        // A quote is escaped; a word of no letters is only looked for in names.
        assert_eq!(
            condition("o'brien -").unwrap(),
            r"(name ILIKE '%o\'brien%' OR words('o* brien*')) AND name ILIKE '%-%'"
        );
        assert_eq!(condition("ext = 'pdf'").unwrap(), "ext = 'pdf'");
        // Each of them is a condition the files can be asked.
        for text in ["Fatura mar", "o'brien -", "ação 2026"] {
            let parsed = FileQuery::parse(&condition(text).unwrap(), false);
            assert!(parsed.is_ok(), "{text}: {:?}", parsed.err());
        }
    }

    #[test]
    fn a_condition_is_cut_at_the_ands_of_its_top() {
        assert_eq!(
            and_parts("ext = 'pdf' AND size > 10 and name LIKE 'a and b%'"),
            ["ext = 'pdf'", "size > 10", "name LIKE 'a and b%'"]
        );
        assert_eq!(
            and_parts("(ext = 'a' AND size > 1) OR tagged"),
            ["(ext = 'a' AND size > 1) OR tagged"]
        );
        assert_eq!(and_parts("brand = 1"), ["brand = 1"]);
        assert_eq!(and_parts("size BETWEEN 1 AND 2"), ["size BETWEEN 1 AND 2"]);
    }

    #[test]
    fn universes_go_round_with_tab() {
        let mut u = Universe::Branch;
        for _ in 0..Universe::ALL.len() {
            u = u.next(true);
        }
        assert_eq!(u, Universe::Branch);
        assert_eq!(Universe::Branch.next(true), Universe::Disk);
        assert_eq!(Universe::Disk.next(true), Universe::Tagged);
        assert_eq!(Universe::Tagged.next(false), Universe::Disk);
    }
}
