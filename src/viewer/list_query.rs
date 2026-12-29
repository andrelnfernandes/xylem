//! A whole query over the file list: `SELECT ext, sum(size) FROM files GROUP
//! BY ext` (docs/plans/query.md, stage 3).
//!
//! SQLite reads the list through a virtual table, `files`, over the same
//! snapshot the Table of Alt+V shows ([`ListSnapshot`]), with the values `W`
//! sees. It parses and computes, and keeps nothing: the database is in
//! memory and holds no table of its own. The names of the files reach SQLite
//! as values of the table, never as text of the query. A file is opened only
//! for what a query asks of its contents: `type`, `contains()` and `words()`
//! (see [`Contents`]), and only a file of the list.
//!
//! A query may also name a table kept in a file from outside,
//! `file('owners.csv')`, to join with `files`. That file is read before the
//! query runs, by the readers of the viewer, and copied into a table of the
//! database in memory (see [`copy_outside`]); SQLite itself never opens it.
//!
//! The query may only read ([`may`]), is stopped by its budget, and its
//! result is kept in memory up to [`RESULT_BYTES`].

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::ffi::{CStr, c_int};
use std::marker::PhantomData;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use rusqlite::functions::FunctionFlags;
use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
use rusqlite::types::ValueRef;
use rusqlite::vtab::{Context, Filters, IndexInfo, Module, VTab, VTabConnection, VTabCursor};
use rusqlite::{Connection, ffi};

use super::list_rows::{ContentsFrom, ListSnapshot};
use super::records::{
    Budget, Cell, End, Progress, RecordSink, RowSource, is_interrupted, limit_sqlite_sizes,
    limit_sqlite_time,
};
use super::sql_filter::{Expr, RowContext, Value, eval_expr};
use super::table::TableGrid;
use super::table_window::Opener;
use crate::model::query::{Candidate, Known, MAX_READ, Term, read_for, read_whole, word_pats};
use crate::model::tree::FileKind;

/// The columns of `files`: those of `W`, and `top` (the folder of the first
/// level each file is under), `owner`, `group_name` and `created`. `type`,
/// `owner`, `group_name` and `created` ask the disk about each file, and only when a query uses
/// them: SQLite asks for a column of a row only where the query needs it.
/// The group is not `group`, a word of SQL that would need quotes.
pub const COLUMNS: &[&str] = &[
    "name",
    "ext",
    "path",
    "dir",
    "top",
    "depth",
    "size",
    "disk",
    "modified",
    "age_days",
    "mode",
    "kind",
    "tagged",
    "git",
    "dup",
    "type",
    "owner",
    "group_name",
    "created",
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

/// What SQLite is told the table is. The order is that of [`COLUMNS`].
const SCHEMA: &CStr =
    c"CREATE TABLE x(name TEXT, ext TEXT, path TEXT, dir TEXT, top TEXT, depth INTEGER, \
    size INTEGER, disk INTEGER, modified TEXT, age_days REAL, mode INTEGER, kind TEXT, \
    tagged INTEGER, git TEXT, dup INTEGER, type TEXT, owner TEXT, group_name TEXT, \
    created TEXT, title TEXT, author TEXT, pages INTEGER, width INTEGER, height INTEGER, \
    camera TEXT, taken TEXT, artist TEXT, album TEXT, year INTEGER, duration REAL, \
    file_id INTEGER HIDDEN)";

/// The column after those of [`COLUMNS`], which `SELECT *` does not show:
/// the number of the row, by which `contains()` and `words()` know their
/// file.
const FILE_ID: &str = "file_id";

/// The most a result may take in memory; what comes after is left out, and
/// the table says so.
pub const RESULT_BYTES: usize = 256 << 20;

/// The most SQLite may allocate, in the whole process: a sort or a join that
/// asks for more fails with "out of memory" instead of taking the machine's.
const HEAP_LIMIT: i64 = 1 << 30;

/// A query ready to run, for who does not write SQL.
pub struct Ready {
    /// What it answers, as the menu says it.
    pub title: &'static str,
    pub sql: &'static str,
}

/// The ready-made queries (Alt+V, Q): the menu gives each a digit, and a
/// letter past the tenth. Sizes are shown by `human()` and sorted by the bytes. Those of
/// single files give `path`, so that Ctrl+T tags them.
pub const READY: &[Ready] = &[
    Ready {
        title: "Space by top folder, with all that is under it",
        sql: "SELECT top, human(sum(size)) AS total, count(*) AS files FROM files \
              GROUP BY top ORDER BY sum(size) DESC",
    },
    Ready {
        title: "Space by extension",
        sql: "SELECT ext, human(sum(size)) AS total, count(*) AS files, \
              human(avg(size)) AS average FROM files GROUP BY ext ORDER BY sum(size) DESC",
    },
    Ready {
        title: "The 20 largest files",
        sql: "SELECT path, human(size) AS readable, modified FROM files \
              ORDER BY size DESC LIMIT 20",
    },
    Ready {
        title: "The folders with the most bytes in them",
        sql: "SELECT dir, human(sum(size)) AS total, count(*) AS files FROM files \
              GROUP BY dir ORDER BY sum(size) DESC LIMIT 20",
    },
    Ready {
        title: "Large files not changed for over a year",
        sql: "SELECT path, human(size) AS readable, modified FROM files \
              WHERE size > 104857600 AND age_days > 365 ORDER BY size DESC",
    },
    Ready {
        title: "How much is kept from each year",
        sql: "SELECT substr(modified, 1, 4) AS year, count(*) AS files, \
              human(sum(size)) AS total FROM files GROUP BY year ORDER BY year",
    },
    Ready {
        title: "Files by range of size",
        sql: "SELECT CASE WHEN size < 1024 THEN '1: under 1 KiB' \
              WHEN size < 1048576 THEN '2: under 1 MiB' \
              WHEN size < 1073741824 THEN '3: under 1 GiB' \
              ELSE '4: 1 GiB and over' END AS range, count(*) AS files, \
              human(sum(size)) AS total FROM files GROUP BY range ORDER BY range",
    },
    Ready {
        title: "What the duplicates waste (after Alt+D)",
        sql: "SELECT dup, count(*) AS copies, human(min(size)) AS each, \
              human((count(*) - 1) * min(size)) AS wasted, min(path) AS one_of_them \
              FROM files WHERE dup IS NOT NULL GROUP BY dup \
              ORDER BY (count(*) - 1) * min(size) DESC",
    },
    Ready {
        title: "The same name in more than one folder",
        sql: "SELECT name, count(*) AS places, human(sum(size)) AS total FROM files \
              GROUP BY name HAVING count(*) > 1 ORDER BY places DESC, name",
    },
    Ready {
        title: "Empty files, by folder",
        sql: "SELECT dir, count(*) AS files FROM files WHERE size = 0 \
              GROUP BY dir ORDER BY files DESC",
    },
    Ready {
        title: "What changed in the last 30 days, day by day",
        sql: "SELECT substr(modified, 1, 10) AS day, count(*) AS files, \
              human(sum(size)) AS total FROM files WHERE age_days < 30 \
              GROUP BY day ORDER BY day DESC",
    },
    // What would not go to a disk of Windows or macOS as it is. `lower()`
    // is SQLite's, which knows only A to Z.
    Ready {
        title: "Names that differ only in upper and lower case",
        sql: "SELECT dir, lower(name) AS as_one, count(*) AS names, \
              group_concat(name, ' | ') AS written FROM files \
              GROUP BY dir, lower(name) HAVING count(*) > 1 ORDER BY dir, as_one",
    },
    Ready {
        title: "Names that Windows does not take",
        sql: "SELECT path, CASE WHEN name REGEXP '[<>:\"|?*\\\\\\x00-\\x1f]' \
              THEN 'a character it forbids' \
              WHEN name REGEXP '[. ]$' THEN 'ends with a dot or a space' \
              ELSE 'a name it keeps for itself' END AS why FROM files \
              WHERE name REGEXP '[<>:\"|?*\\\\\\x00-\\x1f]' OR name REGEXP '[. ]$' \
              OR name REGEXP '(?i)^(con|prn|aux|nul|com[1-9]|lpt[1-9])(\\.|$)' ORDER BY path",
    },
    Ready {
        title: "Paths too long for Windows (260 characters and over)",
        sql: "SELECT length(path) AS characters, path FROM files \
              WHERE length(path) >= 260 ORDER BY characters DESC",
    },
];

/// The functions of a query that read the contents of the files.
const READERS: [&str; 4] = ["contains", "words", "lines", "sha256"];

/// Whether a query calls `contains()`, `words()`, `lines()` or `sha256()`,
/// and so reads the contents of files: asked before it runs where reading costs (another
/// machine). A name that only looks like a call counts too: at worst a
/// question more.
pub fn reads_contents(sql: &str) -> bool {
    let bytes = sql.as_bytes();
    let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'$' || b >= 0x80;
    let (mut i, mut before) = (0, b' ');
    while i < bytes.len() {
        if let Some(end) = skip_opaque(bytes, i) {
            before = bytes[end - 1];
            i = end;
        } else if word(bytes[i]) {
            let start = i;
            while i < bytes.len() && word(bytes[i]) {
                i += 1;
            }
            let name = &sql[start..i];
            let ours = READERS.iter().any(|f| name.eq_ignore_ascii_case(f));
            let next = bytes[i..].iter().find(|b| !b.is_ascii_whitespace());
            if ours && before != b'.' && next == Some(&b'(') {
                return true;
            }
            before = bytes[i - 1];
        } else {
            if !bytes[i].is_ascii_whitespace() {
                before = bytes[i];
            }
            i += 1;
        }
    }
    false
}

/// Whether what was typed at `W` is a whole query and not a condition.
pub fn is_select(text: &str) -> bool {
    let first: String = text
        .trim_start()
        .chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect();
    first.eq_ignore_ascii_case("select") || first.eq_ignore_ascii_case("with")
}

#[repr(C)]
struct FilesTab {
    base: ffi::sqlite3_vtab,
    list: Arc<ListSnapshot>,
}

// SAFETY: `base` is the first field of a `repr(C)` struct, as SQLite needs.
unsafe impl<'vtab> VTab<'vtab> for FilesTab {
    type Aux = Arc<ListSnapshot>;
    type Cursor = FilesCursor<'vtab>;

    fn connect(
        _db: &mut VTabConnection,
        aux: Option<&Arc<ListSnapshot>>,
        _module: &[u8],
        _database: &[u8],
        _table: &[u8],
        _args: &[&[u8]],
    ) -> rusqlite::Result<(Cow<'static, CStr>, Self)> {
        let list = aux
            .ok_or_else(|| rusqlite::Error::ModuleError("no file list".into()))?
            .clone();
        let tab = FilesTab {
            base: ffi::sqlite3_vtab::default(),
            list,
        };
        Ok((Cow::Borrowed(SCHEMA), tab))
    }

    /// Always the whole list, in its order: there is no index to offer.
    fn best_index(&self, info: &mut IndexInfo) -> rusqlite::Result<bool> {
        let rows = self.list.files.len();
        info.set_estimated_cost(rows as f64);
        info.set_estimated_rows(rows as i64);
        Ok(true)
    }

    fn open(&'vtab mut self) -> rusqlite::Result<FilesCursor<'vtab>> {
        Ok(FilesCursor {
            base: ffi::sqlite3_vtab_cursor::default(),
            list: self.list.clone(),
            at: 0,
            owner: RefCell::new(None),
            meta: RefCell::new(None),
            phantom: PhantomData,
        })
    }
}

#[repr(C)]
struct FilesCursor<'vtab> {
    base: ffi::sqlite3_vtab_cursor,
    list: Arc<ListSnapshot>,
    at: usize,
    /// The row whose owner was last asked, and the answer (`user:group`):
    /// a query that wants both asks the disk once.
    owner: RefCell<Option<(usize, Option<String>)>>,
    /// The row whose [`crate::meta::Meta`] was last read, and what it said.
    meta: RefCell<Option<(usize, crate::meta::Meta)>>,
    phantom: PhantomData<&'vtab FilesTab>,
}

impl FilesCursor<'_> {
    /// What the file of this row is, as Alt+F says it: read from its first
    /// bytes on this machine's disk, told by the name alone elsewhere.
    fn file_type(&self) -> Option<String> {
        let entry = &self.list.files.get(self.at)?.entry;
        let path = self.list.path(self.at)?;
        Some(crate::filetype::describe(
            &path,
            entry.kind,
            entry.size,
            self.list.is_on_disk(),
        ))
    }

    /// What the file of this row says of itself ([`crate::meta`]), asked
    /// once per row. `None` off this machine's disk.
    fn meta(&self, column: &str) -> Option<Value> {
        if !self.list.is_on_disk() {
            return None;
        }
        let mut last = self.meta.borrow_mut();
        if last.as_ref().is_none_or(|(row, _)| *row != self.at) {
            let meta = self
                .list
                .path(self.at)
                .map(|path| crate::meta::read(&path))
                .unwrap_or_default();
            *last = Some((self.at, meta));
        }
        last.as_ref()?.1.value(column)
    }

    /// When the file of this row was created, as `modified` is written.
    /// `None` off this machine's disk, and where the file system does not
    /// keep it.
    fn created(&self) -> Option<Value> {
        if !self.list.is_on_disk() {
            return None;
        }
        let path = self.list.path(self.at)?;
        let created = std::fs::symlink_metadata(&path)
            .and_then(|m| m.created())
            .ok()?;
        let local: chrono::DateTime<chrono::Local> = created.into();
        Some(Value::Text(local.format("%Y-%m-%d %H:%M:%S").to_string()))
    }

    /// The owner of the file of this row, or its group. `None` where there
    /// is none to ask: off this machine's disk, and on Windows.
    fn owner(&self, group: bool) -> Option<String> {
        if !self.list.is_on_disk() {
            return None;
        }
        let mut last = self.owner.borrow_mut();
        if last.as_ref().is_none_or(|(row, _)| *row != self.at) {
            let both = self
                .list
                .path(self.at)
                .and_then(|path| crate::platform::owner(&path));
            *last = Some((self.at, both));
        }
        let both = last.as_ref()?.1.as_deref()?;
        let (user, of_group) = both.split_once(':')?;
        Some(if group { of_group } else { user }.to_string())
    }
}

// SAFETY: `base` is the first field of a `repr(C)` struct, as SQLite needs.
unsafe impl VTabCursor for FilesCursor<'_> {
    fn filter(
        &mut self,
        _idx: c_int,
        _str: Option<&str>,
        _args: &Filters<'_>,
    ) -> rusqlite::Result<()> {
        self.at = 0;
        Ok(())
    }

    fn next(&mut self) -> rusqlite::Result<()> {
        self.at += 1;
        Ok(())
    }

    fn eof(&self) -> bool {
        self.at >= self.list.files.len()
    }

    fn column(&self, ctx: &mut Context, i: c_int) -> rusqlite::Result<()> {
        if usize::try_from(i).is_ok_and(|i| i == COLUMNS.len()) {
            return ctx.set_result(self.at as i64);
        }
        let column = usize::try_from(i).ok().and_then(|i| COLUMNS.get(i));
        let value = match column {
            // Not a column of W: it depends on where the list starts.
            Some(&"top") => self.list.top(self.at).map(|t| Value::Text(t.into())),
            Some(&"type") => self.file_type().map(Value::Text),
            Some(&"owner") => self.owner(false).map(Value::Text),
            Some(&"group_name") => self.owner(true).map(Value::Text),
            Some(&"created") => self.created(),
            Some(c) if crate::meta::COLUMNS.contains(c) => self.meta(c),
            Some(c) => self.list.value(self.at, c),
            None => None,
        };
        match value {
            None | Some(Value::Null) => ctx.set_result(rusqlite::types::Null),
            Some(Value::Bool(b)) => ctx.set_result(b),
            Some(Value::Int(n)) => ctx.set_result(n),
            Some(Value::Float(x)) => ctx.set_result(x),
            Some(Value::Text(s)) => ctx.set_result(&s),
        }
    }

    fn rowid(&self) -> rusqlite::Result<i64> {
        Ok(self.at as i64)
    }
}

/// What a query may do: read, and call functions. No PRAGMA, no ATTACH, no
/// table made or changed, whoever asks.
fn may(action: &AuthAction<'_>) -> Authorization {
    let allowed = match action {
        AuthAction::Select | AuthAction::Recursive | AuthAction::Read { .. } => true,
        AuthAction::Function { function_name } => {
            !function_name.eq_ignore_ascii_case("load_extension")
        }
        _ => false,
    };
    if allowed {
        Authorization::Allow
    } else {
        Authorization::Deny
    }
}

/// `a REGEXP 'pattern'`, with the expressions of `W`: the pattern is found
/// anywhere in the text, case matters, `(?i)` ignores it. NULL is no match.
fn add_regexp(conn: &Connection) -> rusqlite::Result<()> {
    conn.create_scalar_function(
        "regexp",
        2,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
        |ctx| {
            type Failure = Box<dyn std::error::Error + Send + Sync + 'static>;
            // Compiled once for a pattern written in the query.
            let regex: Arc<regex::Regex> = ctx.get_or_create_aux(0, |pattern| {
                let pattern = pattern.as_str().map_err(|e| Failure::from(e.to_string()))?;
                crate::model::regex_build::build(pattern, false).map_err(Failure::from)
            })?;
            Ok(match ctx.get_raw(1) {
                ValueRef::Text(text) => Some(regex.is_match(&String::from_utf8_lossy(text))),
                ValueRef::Integer(n) => Some(regex.is_match(&n.to_string())),
                ValueRef::Real(x) => Some(regex.is_match(&x.to_string())),
                ValueRef::Null | ValueRef::Blob(_) => None,
            })
        },
    )
}

/// `human(n)`: a number of bytes as the panels show it (`1.4 GiB`), for a
/// result someone reads. It is text: to sort, the bytes themselves
/// (`ORDER BY sum(size)`). NULL stays NULL.
fn add_human(conn: &Connection) -> rusqlite::Result<()> {
    conn.create_scalar_function(
        "human",
        1,
        FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC,
        |ctx| {
            let bytes = match ctx.get_raw(0) {
                ValueRef::Integer(n) => n as f64,
                ValueRef::Real(x) => x,
                _ => return Ok(None),
            };
            // An average has decimals, and nothing here is below zero.
            Ok(Some(crate::usage::size(bytes.round().max(0.0) as u64)))
        },
    )
}

/// `contains('text')` and `words('a b')` in a query, as in `W`, and `lines()`
/// and `sha256()`. They have to know their file, so the query is given the
/// row to each call before SQLite sees it: `contains('x')` becomes
/// `contains(file_id, 'x')`, and `lines()` becomes `lines(file_id)`. Only a
/// call whose first argument is a text in quotes, or that has none, is
/// changed, so a query over two `files` can say which:
/// `contains(a.file_id, 'x')`, `lines(a.file_id)`.
///
/// The text of the query is read only to find those calls: what is inside
/// quotes or a comment is left as it is.
fn with_file_ids(sql: &str) -> String {
    let bytes = sql.as_bytes();
    let mut out = String::with_capacity(sql.len() + 16);
    let mut copied = 0;
    let mut i = 0;
    // The last byte that was not a space, before the word being looked at.
    let mut before = b' ';
    let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'$' || b >= 0x80;
    while i < bytes.len() {
        let b = bytes[i];
        // A text or a name in quotes: to its closing quote (doubled inside).
        let close = match b {
            b'\'' | b'"' | b'`' => Some(b),
            b'[' => Some(b']'),
            _ => None,
        };
        if let Some(close) = close {
            i += 1;
            while i < bytes.len() {
                if bytes[i] == close {
                    if close != b']' && bytes.get(i + 1) == Some(&close) {
                        i += 1;
                    } else {
                        break;
                    }
                }
                i += 1;
            }
            i += 1;
            before = close;
        } else if bytes[i..].starts_with(b"--") {
            i += bytes[i..]
                .iter()
                .position(|&c| c == b'\n')
                .unwrap_or(bytes.len() - i);
        } else if bytes[i..].starts_with(b"/*") {
            i += 2;
            while i < bytes.len() && !bytes[i..].starts_with(b"*/") {
                i += 1;
            }
            i += 2;
        } else if word(b) {
            let start = i;
            while i < bytes.len() && word(bytes[i]) {
                i += 1;
            }
            let name = &sql[start..i];
            let ours = READERS.iter().any(|f| name.eq_ignore_ascii_case(f));
            let mut at = i;
            let spaces = |at: &mut usize| {
                while bytes.get(*at).is_some_and(u8::is_ascii_whitespace) {
                    *at += 1;
                }
            };
            spaces(&mut at);
            if ours && before != b'.' && bytes.get(at) == Some(&b'(') {
                let open = at + 1;
                at = open;
                spaces(&mut at);
                // A text to look for comes after the row; with nothing
                // between the parentheses, the row is all there is.
                let after = match bytes.get(at) {
                    Some(b'\'') => Some(", "),
                    Some(b')') => Some(""),
                    _ => None,
                };
                if let Some(after) = after {
                    out.push_str(&sql[copied..open]);
                    out.push_str(FILE_ID);
                    out.push_str(after);
                    copied = open;
                }
            }
            before = bytes[i - 1];
        } else {
            if !b.is_ascii_whitespace() {
                before = b;
            }
            i += 1;
        }
    }
    out.push_str(&sql[copied.min(sql.len())..]);
    out
}

/// What one `contains` or `words` of a query looks for, and what is known
/// of it so far.
struct Looked {
    term: Term,
    /// `words`: what the indexes of the branch know, looked up once.
    index: Option<crate::index::Lookup>,
    /// The answer for each row already asked: a query that names the call
    /// twice reads the file once.
    known: HashMap<u32, Option<bool>>,
}

/// Opens a file of the list for reading, from where the list is.
type Open = crate::archive::ThreadOpener;

/// The contents of the files of the list, for `contains()` and `words()`.
///
/// Only a file of the list is opened, by the number of its row, never by a
/// path the query writes. It is read from where the list is: this machine's
/// disk, the archive it is inside of, or another machine through SSH; on a
/// cloud mount the query is refused, as `W` refuses there. What `W` leaves out is NULL here, so it is never a
/// result, not even of `NOT contains(...)`: a binary file, a symbolic link,
/// a file over [`MAX_READ`], one that cannot be read.
struct Contents {
    list: Arc<ListSnapshot>,
    budget: Budget,
    looked: Mutex<HashMap<(bool, String), Looked>>,
    /// The lines of each row already counted, and the hash of each already
    /// read: a query that names the call twice reads the file once.
    counted: Mutex<HashMap<u32, Option<i64>>>,
    hashed: Mutex<HashMap<u32, Option<[u8; 32]>>>,
    /// Made at the first file read: an archive is opened only if asked.
    open: Mutex<Option<Open>>,
}

impl Contents {
    /// Opens the file at `path`, from where the list is.
    fn reader(&self, path: &std::path::Path) -> std::io::Result<Box<dyn std::io::BufRead>> {
        let mut open = self.open.lock().unwrap_or_else(|e| e.into_inner());
        let open = open.get_or_insert_with(|| match self.list.contents() {
            ContentsFrom::Archive(archive) => crate::archive::search_opener_for_a_thread(archive),
            ContentsFrom::Remote(remote) => {
                let remote = remote.clone();
                Box::new(move |path: &std::path::Path| {
                    let file = remote.open(path)?;
                    Ok(Box::new(std::io::BufReader::new(file)) as Box<dyn std::io::BufRead>)
                })
            }
            ContentsFrom::Disk | ContentsFrom::Nowhere => Box::new(crate::search::open_file),
        });
        open(path)
    }

    fn has(&self, row: i64, text: &str, words: bool) -> Result<Option<bool>, String> {
        let name = if words { "words" } else { "contains" };
        if matches!(self.list.contents(), ContentsFrom::Nowhere) {
            return Err(format!(
                "{name}() does not read files on a cloud mount: each one would be downloaded"
            ));
        }
        let mut looked = self.looked.lock().unwrap_or_else(|e| e.into_inner());
        let key = (words, text.to_string());
        if !looked.contains_key(&key) {
            let term = Term {
                text: text.to_string(),
                words: words.then(|| word_pats(text)),
            };
            if text.is_empty() || term.words.as_ref().is_some_and(Vec::is_empty) {
                return Err(format!("{name}('{text}') has nothing to look for"));
            }
            // The indexes are of this machine's disk.
            let on_disk = matches!(self.list.contents(), ContentsFrom::Disk);
            let index = match (words && on_disk, self.list.root()) {
                (true, Some(root)) => Some(crate::index::lookup(
                    &crate::index::touching(root),
                    std::slice::from_ref(&term),
                )),
                _ => None,
            };
            let known = HashMap::new();
            looked.insert(key.clone(), Looked { term, index, known });
        }
        let Some(looked) = looked.get_mut(&key) else {
            return Ok(None);
        };
        let Some((at, file)) = u32::try_from(row)
            .ok()
            .and_then(|at| Some((at, self.list.files.get(at as usize)?)))
        else {
            return Ok(None);
        };
        if let Some(known) = looked.known.get(&at) {
            return Ok(*known);
        }
        let answer = self.look(looked, at as usize, file)?;
        looked.known.insert(at, answer);
        Ok(answer)
    }

    /// Reads the file of a row to its end, giving it piece by piece.
    /// `None`: a file that is left out. With `text_only`, what `W` leaves
    /// out; without, only what is not a file or cannot be read, whatever
    /// its size.
    fn whole(
        &self,
        name: &str,
        row: i64,
        text_only: bool,
        each: &mut dyn FnMut(&[u8]),
    ) -> Result<Option<()>, String> {
        if matches!(self.list.contents(), ContentsFrom::Nowhere) {
            return Err(format!(
                "{name}() does not read files on a cloud mount: each one would be downloaded"
            ));
        }
        let Some((at, file)) = usize::try_from(row)
            .ok()
            .and_then(|at| Some((at, self.list.files.get(at)?)))
        else {
            return Ok(None);
        };
        let entry = &file.entry;
        if entry.kind != FileKind::File || (text_only && entry.size > MAX_READ) {
            return Ok(None);
        }
        let Some(path) = self.list.path(at) else {
            return Ok(None);
        };
        let read = self.reader(&path).and_then(|mut reader| {
            read_whole(&mut reader, text_only, &|| self.budget.over(), each)
        });
        match read {
            Ok(true) => Ok(Some(())),
            Ok(false) => Ok(None),
            Err(_) if self.budget.over() => Err("the query was stopped".into()),
            // One that cannot be read is left out.
            Err(_) => Ok(None),
        }
    }

    /// `lines()`: how many lines a text file has, as `wc -l` counts them
    /// but for a last line with no end, which is a line too.
    fn lines(&self, row: i64) -> Result<Option<i64>, String> {
        let Ok(at) = u32::try_from(row) else {
            return Ok(None);
        };
        let known = self
            .counted
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&at)
            .copied();
        if let Some(known) = known {
            return Ok(known);
        }
        let (mut lines, mut last) = (0_i64, b'\n');
        let read = self.whole("lines", row, true, &mut |piece| {
            lines += memchr::memchr_iter(b'\n', piece).count() as i64;
            last = piece[piece.len() - 1];
        })?;
        let answer = read.map(|()| lines + i64::from(last != b'\n'));
        self.counted
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(at, answer);
        Ok(answer)
    }

    /// `sha256()`: the SHA-256 of a file, of any size, text or not, in the
    /// 64 hexadecimal digits `sha256sum` writes.
    fn sha256(&self, row: i64) -> Result<Option<String>, String> {
        use sha2::Digest;
        let Ok(at) = u32::try_from(row) else {
            return Ok(None);
        };
        let hex = |hash: [u8; 32]| hash.iter().map(|b| format!("{b:02x}")).collect::<String>();
        let known = self
            .hashed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&at)
            .copied();
        if let Some(known) = known {
            return Ok(known.map(hex));
        }
        let mut hash = sha2::Sha256::new();
        let read = self.whole("sha256", row, false, &mut |piece| hash.update(piece))?;
        let answer: Option<[u8; 32]> = read.map(|()| hash.finalize().into());
        self.hashed
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(at, answer);
        Ok(answer.map(hex))
    }

    /// Asks the index, then the file itself.
    fn look(
        &self,
        looked: &Looked,
        at: usize,
        file: &super::list_rows::ListFile,
    ) -> Result<Option<bool>, String> {
        let entry = &file.entry;
        if entry.kind != FileKind::File || entry.size > MAX_READ {
            return Ok(None);
        }
        let Some(path) = self.list.path(at) else {
            return Ok(None);
        };
        if let Some(index) = &looked.index {
            let (dir, depth) = self.list.dirs[file.dir as usize].clone();
            let candidate = Candidate {
                path: path.clone(),
                dir,
                depth,
                file: entry.clone(),
                git: None,
                dup: None,
            };
            match index.answer(&candidate) {
                Some(Known::Binary) => return Ok(None),
                Some(Known::Terms(terms)) => {
                    if let Some(Some(has)) = terms.first() {
                        return Ok(Some(*has));
                    }
                }
                None => {}
            }
        }
        let read = self
            .reader(&path)
            .and_then(|mut reader| read_for(&looked.term, &mut reader, &|| self.budget.over()));
        match read {
            Ok(answer) => Ok(answer),
            Err(_) if self.budget.over() => Err("the query was stopped".into()),
            // One that cannot be read is left out, as a binary one is.
            Err(_) => Ok(None),
        }
    }
}

/// `contains(file_id, 'text')` and `words(file_id, 'a b')`: see [`Contents`].
/// The file may change while the query runs, so SQLite is not told the
/// answer is always the same.
fn add_contents(conn: &Connection, contents: &Arc<Contents>) -> rusqlite::Result<()> {
    for (name, words) in [("contains", false), ("words", true)] {
        let contents = contents.clone();
        conn.create_scalar_function(name, 2, FunctionFlags::SQLITE_UTF8, move |ctx| {
            type Failure = Box<dyn std::error::Error + Send + Sync + 'static>;
            let row = match ctx.get_raw(0) {
                ValueRef::Integer(row) => row,
                // No row: the side of a LEFT JOIN with no file.
                ValueRef::Null => return Ok(None),
                _ => {
                    let e = format!("{name}() takes one text in quotes: {name}('text')");
                    return Err(rusqlite::Error::UserFunctionError(Failure::from(e)));
                }
            };
            let ValueRef::Text(text) = ctx.get_raw(1) else {
                let e = format!("{name}() takes one text in quotes: {name}('text')");
                return Err(rusqlite::Error::UserFunctionError(Failure::from(e)));
            };
            contents
                .has(row, &String::from_utf8_lossy(text), words)
                .map_err(|e| rusqlite::Error::UserFunctionError(Failure::from(e)))
        })?;
    }
    // `lines(file_id)` and `sha256(file_id)`: the row and nothing else.
    type Failure = Box<dyn std::error::Error + Send + Sync + 'static>;
    let failed = |e: String| rusqlite::Error::UserFunctionError(Failure::from(e));
    let row_of = move |ctx: &rusqlite::functions::Context<'_>, name: &str| match ctx.get_raw(0) {
        ValueRef::Integer(row) => Ok(Some(row)),
        // No row: the side of a LEFT JOIN with no file.
        ValueRef::Null => Ok(None),
        _ => Err(failed(format!(
            "{name}() takes nothing between its parentheses: {name}()"
        ))),
    };
    let of = contents.clone();
    conn.create_scalar_function(
        "lines",
        1,
        FunctionFlags::SQLITE_UTF8,
        move |ctx| match row_of(ctx, "lines")? {
            Some(row) => of.lines(row).map_err(failed),
            None => Ok(None),
        },
    )?;
    let of = contents.clone();
    conn.create_scalar_function(
        "sha256",
        1,
        FunctionFlags::SQLITE_UTF8,
        move |ctx| match row_of(ctx, "sha256")? {
            Some(row) => of.sha256(row).map_err(failed),
            None => Ok(None),
        },
    )?;
    Ok(())
}

/// The most the cells of a file from outside may take: it is copied whole
/// into SQLite's memory before the query runs.
pub const OUTSIDE_BYTES: usize = 64 << 20;
/// How many files from outside a query may name.
const OUTSIDE_FILES: usize = 4;
/// The longest name of a column of a file from outside, in characters.
const OUTSIDE_NAME: usize = 64;

/// What `file('path', part)` asks for besides the path.
#[derive(Debug, Clone, PartialEq, Eq)]
enum OutsidePart {
    /// The first sheet or table.
    First,
    /// A sheet of a spreadsheet, from 1.
    Sheet(usize),
    /// A table of a database.
    Table(String),
}

/// A file from outside named in a query: `file('owners.csv')`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct OutsideFile {
    path: String,
    part: OutsidePart,
}

const OUTSIDE_USAGE: &str = "file() takes the path of a table in quotes: file('list.csv'); \
     a sheet by its number, file('book.xlsx', 2); a table by its name, file('data.sqlite', 'people')";

/// Where the text or name in quotes that starts at `i` ends (after its
/// closing quote, doubled inside), or the comment that starts there.
fn skip_opaque(bytes: &[u8], i: usize) -> Option<usize> {
    let close = match bytes.get(i)? {
        b'\'' | b'"' | b'`' => bytes[i],
        b'[' => b']',
        b'-' if bytes[i..].starts_with(b"--") => {
            let line = bytes[i..].iter().position(|&c| c == b'\n');
            return Some(line.map_or(bytes.len(), |n| i + n));
        }
        b'/' if bytes[i..].starts_with(b"/*") => {
            let end = bytes[i + 2..].windows(2).position(|w| w == b"*/");
            return Some(end.map_or(bytes.len(), |n| i + 2 + n + 2));
        }
        _ => return None,
    };
    let mut at = i + 1;
    while at < bytes.len() {
        if bytes[at] == close {
            if close != b']' && bytes.get(at + 1) == Some(&close) {
                at += 1;
            } else {
                return Some(at + 1);
            }
        }
        at += 1;
    }
    Some(bytes.len())
}

/// Finds the files from outside a query names, and gives the query with
/// each `file('path')` changed into the name of the table it is copied to
/// (`"file_1"`, `"file_2"`...): SQLite then sees an ordinary table, with
/// the columns of the file. The same file named twice is one table.
///
/// As in [`with_file_ids`], the text is read only to find those calls, and
/// only a path written in the query is ever opened: never a value of a row.
fn with_outside_files(sql: &str) -> Result<(String, Vec<OutsideFile>), String> {
    let bytes = sql.as_bytes();
    let word = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'$' || b >= 0x80;
    let spaces = |at: &mut usize| {
        while bytes.get(*at).is_some_and(u8::is_ascii_whitespace) {
            *at += 1;
        }
    };
    // A text in quotes at `at`: what it says, and where it ends.
    let text = |at: usize| -> Option<(String, usize)> {
        if bytes.get(at) != Some(&b'\'') {
            return None;
        }
        let end = skip_opaque(bytes, at)?;
        let inner = sql.get(at + 1..end.checked_sub(1)?)?;
        (end > at + 1 && bytes[end - 1] == b'\'').then(|| (inner.replace("''", "'"), end))
    };
    let mut files: Vec<OutsideFile> = Vec::new();
    let mut out = String::with_capacity(sql.len());
    let (mut copied, mut i, mut before) = (0, 0, b' ');
    while i < bytes.len() {
        if let Some(end) = skip_opaque(bytes, i) {
            before = bytes[end - 1];
            i = end;
        } else if word(bytes[i]) {
            let start = i;
            while i < bytes.len() && word(bytes[i]) {
                i += 1;
            }
            let mut at = i;
            spaces(&mut at);
            let ours = sql[start..i].eq_ignore_ascii_case("file")
                && before != b'.'
                && bytes.get(at) == Some(&b'(');
            before = bytes[i - 1];
            if !ours {
                continue;
            }
            at += 1;
            spaces(&mut at);
            let (path, mut at) = text(at).ok_or(OUTSIDE_USAGE)?;
            spaces(&mut at);
            let mut part = OutsidePart::First;
            if bytes.get(at) == Some(&b',') {
                at += 1;
                spaces(&mut at);
                if let Some((name, end)) = text(at) {
                    part = OutsidePart::Table(name);
                    at = end;
                } else {
                    let digits = at;
                    while bytes.get(at).is_some_and(u8::is_ascii_digit) {
                        at += 1;
                    }
                    let sheet = sql[digits..at].parse().ok().filter(|n| *n >= 1);
                    part = OutsidePart::Sheet(sheet.ok_or(OUTSIDE_USAGE)?);
                }
                spaces(&mut at);
            }
            if bytes.get(at) != Some(&b')') || path.trim().is_empty() {
                return Err(OUTSIDE_USAGE.into());
            }
            let file = OutsideFile { path, part };
            let n = match files.iter().position(|f| *f == file) {
                Some(n) => n,
                None if files.len() >= OUTSIDE_FILES => {
                    return Err(format!(
                        "A query reads at most {OUTSIDE_FILES} files from outside"
                    ));
                }
                None => {
                    files.push(file);
                    files.len() - 1
                }
            };
            out.push_str(&sql[copied..start]);
            out.push_str(&format!("\"file_{}\"", n + 1));
            copied = at + 1;
            i = at + 1;
            before = b')';
        } else {
            if !bytes[i].is_ascii_whitespace() {
                before = bytes[i];
            }
            i += 1;
        }
    }
    out.push_str(&sql[copied.min(sql.len())..]);
    Ok((out, files))
}

/// The rows of a file from outside, as its reader gives them.
#[derive(Default)]
struct OutsideRows {
    columns: Vec<String>,
    rows: Vec<Vec<Kept>>,
    bytes: usize,
    /// It has more than [`OUTSIDE_BYTES`]: the reading was refused.
    over: bool,
    /// Its cells are text whatever they look like: a hash of digits alone
    /// is not a number.
    text: bool,
}

/// A file of checksums (`SHA256SUMS`, `name.sha256`) as a table, for
/// `file()`: `hash`, `name` and `algo` of each line understood.
fn checksum_rows(path: &std::path::Path) -> Option<OutsideRows> {
    let entries = crate::checksum::read(path).filter(|e| !e.is_empty())?;
    let mut rows = OutsideRows {
        columns: vec!["hash".into(), "name".into(), "algo".into()],
        text: true,
        ..Default::default()
    };
    for entry in entries {
        let name = match &entry.name {
            Some(name) => Kept::Text(name.as_str().into()),
            None => Kept::Null,
        };
        rows.bytes += 3 * std::mem::size_of::<Kept>() + 2 * entry.hash.len();
        rows.rows.push(vec![
            Kept::Text(crate::checksum::hex(&entry.hash).into()),
            name,
            Kept::Text(entry.algo.name().into()),
        ]);
    }
    Some(rows)
}

impl RecordSink for OutsideRows {
    fn sheets(&mut self, _names: &[String], _current: usize) {}

    fn columns(&mut self, names: &[String]) {
        self.columns = names.to_vec();
    }

    fn columns_cut(&mut self) {}

    fn record(&mut self, cells: &[Cell<'_>]) -> ControlFlow<()> {
        let row: Vec<Kept> = cells
            .iter()
            .map(|cell| match cell {
                Cell::Null => Kept::Null,
                Cell::Bool(b) => Kept::Int(i64::from(*b)),
                Cell::Int(n) => Kept::Int(*n),
                Cell::Float(x) => Kept::Float(*x),
                Cell::Text(s) => {
                    self.bytes += s.len();
                    Kept::Text(s.as_ref().into())
                }
                Cell::Bytes(b) => {
                    self.bytes += b.len();
                    Kept::Bytes((*b).into())
                }
            })
            .collect();
        self.bytes += row.len() * std::mem::size_of::<Kept>();
        if self.bytes > OUTSIDE_BYTES {
            self.over = true;
            return ControlFlow::Break(());
        }
        self.rows.push(row);
        ControlFlow::Continue(())
    }
}

/// The names of the columns of a file from outside, made into names a
/// query can write: what the file says is not trusted. Without control or
/// direction characters, at most [`OUTSIDE_NAME`] long, none empty (`col3`)
/// and none twice, whatever the case (`name_2`).
fn outside_names(names: &[String], width: usize) -> Vec<String> {
    let mut taken: HashSet<String> = HashSet::new();
    (0..width)
        .map(|i| {
            let said: String = names
                .get(i)
                .map(|n| n.trim())
                .unwrap_or_default()
                .chars()
                .take(OUTSIDE_NAME)
                .map(|c| {
                    if c.is_control() || crate::bidi::is_bidi(c) {
                        '_'
                    } else {
                        c
                    }
                })
                .collect();
            let base = if said.is_empty() {
                format!("col{}", i + 1)
            } else {
                said
            };
            let mut name = base.clone();
            let mut n = 2;
            while !taken.insert(name.to_lowercase()) {
                name = format!("{base}_{n}");
                n += 1;
            }
            name
        })
        .collect()
}

/// Reads `file` with the readers of the viewer (a spreadsheet, a database
/// and a Parquet file in the process apart) and copies it into `table`, a
/// table of the database in memory. The file is from outside and is not
/// trusted: it only gives cells and names, and too many of them are refused
/// instead of cut, since a join with half a table gives a wrong answer.
fn copy_outside(
    conn: &Connection,
    table: &str,
    file: &OutsideFile,
    base: Option<&std::path::Path>,
    budget: &Budget,
) -> Result<(), String> {
    use super::records::{SqlitePart, read_table};
    let shown = crate::bidi::escape(&file.path);
    let path = crate::ops::resolve_path(&file.path, base.unwrap_or(std::path::Path::new("/")));
    match std::fs::metadata(&path) {
        Ok(meta) if meta.is_file() => {}
        Ok(_) => return Err(format!("file('{shown}') is not a file")),
        Err(e) => return Err(format!("file('{shown}'): {e}")),
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let database = matches!(ext.as_str(), "sqlite" | "sqlite3" | "db");
    let book = matches!(ext.as_str(), "xlsx" | "ods" | "xls" | "xlsb");
    let (sheet, part) = match &file.part {
        OutsidePart::First => (0, SqlitePart::First),
        OutsidePart::Sheet(n) if book => (n - 1, SqlitePart::First),
        OutsidePart::Table(name) if database => (0, SqlitePart::Table(name)),
        OutsidePart::Sheet(_) => {
            return Err(format!(
                "file('{shown}', number): only a spreadsheet has sheets"
            ));
        }
        OutsidePart::Table(_) => {
            return Err(format!(
                "file('{shown}', 'name'): only a database has tables; a sheet goes by its number"
            ));
        }
    };
    let mut rows = OutsideRows::default();
    let out_of_time = match read_table(&path, sheet, part, budget.clone(), &mut rows) {
        Ok(end) => matches!(end, End::OutOfTime),
        // Not a table by its name: a file of checksums is one all the same.
        Err(e) if e == "Not supported" => match checksum_rows(&path) {
            Some(checksums) => {
                rows = checksums;
                false
            }
            None => {
                return Err(format!(
                    "file('{shown}'): not a table Xylem reads (csv, tsv, jsonl, xlsx, ods, \
                     xls, xlsb, dbf, sqlite, parquet, or a file of checksums)"
                ));
            }
        },
        Err(e) => return Err(format!("file('{shown}'): {e}")),
    };
    if rows.over {
        return Err(format!(
            "file('{shown}') is too large to join: over 64 MiB of cells"
        ));
    }
    if out_of_time || budget.over() {
        return Err("The query was stopped".into());
    }
    let width = rows
        .rows
        .iter()
        .map(Vec::len)
        .max()
        .unwrap_or(0)
        .max(rows.columns.len());
    if width == 0 {
        return Err(format!("file('{shown}') has no columns"));
    }
    let quoted = |name: &str| format!("\"{}\"", name.replace('"', "\"\""));
    // NUMERIC: a cell that is a number compares as one, whatever the file
    // says it is (a CSV has only text); any other text stays text.
    let columns: Vec<String> = outside_names(&rows.columns, width)
        .iter()
        .map(|name| {
            format!(
                "{} {}",
                quoted(name),
                if rows.text { "TEXT" } else { "NUMERIC" }
            )
        })
        .collect();
    let fail = |e: rusqlite::Error| format!("file('{shown}'): {}", query_error(e));
    conn.execute_batch(&format!(
        "BEGIN; CREATE TABLE {}({})",
        quoted(table),
        columns.join(", ")
    ))
    .map_err(fail)?;
    {
        let marks = vec!["?"; width].join(", ");
        let mut insert = conn
            .prepare(&format!("INSERT INTO {} VALUES ({marks})", quoted(table)))
            .map_err(fail)?;
        for row in &rows.rows {
            let cells = (0..width).map(|i| match row.get(i) {
                None | Some(Kept::Null) => rusqlite::types::Value::Null,
                Some(Kept::Int(n)) => (*n).into(),
                Some(Kept::Float(x)) => (*x).into(),
                Some(Kept::Text(s)) => s.to_string().into(),
                Some(Kept::Bytes(b)) => b.to_vec().into(),
            });
            insert
                .execute(rusqlite::params_from_iter(cells))
                .map_err(fail)?;
        }
    }
    conn.execute_batch("COMMIT").map_err(fail)
}

/// A database in memory whose tables are `files`, the rows of `list`, and
/// the files from outside the query names, copied.
fn open(
    list: &Arc<ListSnapshot>,
    budget: &Budget,
    outside: &[OutsideFile],
) -> Result<Connection, String> {
    let fail = |e: rusqlite::Error| format!("Failed to prepare the query: {e}");
    let mut conn = Connection::open_in_memory().map_err(fail)?;
    // SAFETY: the handle is a valid connection, kept by rusqlite.
    unsafe {
        for (option, on) in [
            (ffi::SQLITE_DBCONFIG_DEFENSIVE, 1),
            (ffi::SQLITE_DBCONFIG_ENABLE_LOAD_EXTENSION, 0),
        ] {
            ffi::sqlite3_db_config(conn.handle(), option, on, std::ptr::null_mut::<i32>());
        }
    }
    // What a large ORDER BY or GROUP BY would write to a temporary file
    // stays in memory, under the ceiling: a query creates no file.
    conn.execute_batch("PRAGMA trusted_schema = OFF; PRAGMA temp_store = MEMORY;")
        .map_err(fail)?;
    // SQLite answers with the ceiling it took: none, and nothing runs.
    let ceiling: i64 = conn
        .query_row(&format!("PRAGMA hard_heap_limit = {HEAP_LIMIT}"), [], |r| {
            r.get(0)
        })
        .map_err(fail)?;
    if ceiling != HEAP_LIMIT {
        return Err("Failed to limit the memory of the query".into());
    }
    limit_sqlite_sizes(&conn)?;
    add_regexp(&conn).map_err(fail)?;
    add_human(&conn).map_err(fail)?;
    let contents = Arc::new(Contents {
        list: list.clone(),
        budget: budget.clone(),
        looked: Mutex::new(HashMap::new()),
        counted: Mutex::new(HashMap::new()),
        hashed: Mutex::new(HashMap::new()),
        open: Mutex::new(None),
    });
    add_contents(&conn, &contents).map_err(fail)?;
    const MODULE: Module<FilesTab> = Module::eponymous_only_module();
    conn.create_module(c"files", &MODULE, Some(list.clone()))
        .map_err(fail)?;
    for (n, file) in outside.iter().enumerate() {
        copy_outside(&conn, &format!("file_{}", n + 1), file, list.root(), budget)?;
    }
    // Last: the PRAGMAs and the tables above are not among what it lets
    // through.
    conn.authorizer(Some(|context: AuthContext<'_>| may(&context.action)))
        .map_err(fail)?;
    Ok(conn)
}

/// A cell of a result.
#[derive(Debug, Clone, PartialEq)]
enum Kept {
    Null,
    Int(i64),
    Float(f64),
    Text(Box<str>),
    Bytes(Box<[u8]>),
}

impl Kept {
    fn cell(&self) -> Cell<'_> {
        match self {
            Kept::Null => Cell::Null,
            Kept::Int(n) => Cell::Int(*n),
            Kept::Float(x) => Cell::Float(*x),
            Kept::Text(s) => Cell::Text(Cow::Borrowed(s)),
            Kept::Bytes(b) => Cell::Bytes(b),
        }
    }
}

/// The rows a query gave.
#[derive(Debug)]
pub struct QueryResult {
    pub columns: Vec<String>,
    /// The rows as the query gave them, shared by the result sorted
    /// another way.
    rows: Arc<Vec<Box<[Kept]>>>,
    /// The rows in the order `s` asked for, by their numbers; `None` for
    /// the order of the query.
    order: Option<Vec<u32>>,
    /// The column it is sorted by with `s`, and whether descending.
    pub sort: Option<(usize, bool)>,
    /// There were more rows than [`RESULT_BYTES`] holds.
    pub cut: bool,
}

/// What a cell sorts by, in the order of SQLite's `ORDER BY`: NULL first,
/// then the numbers by their value, then the texts, then the bytes. Texts
/// without the difference of case, as the table of the list sorts names.
#[derive(PartialEq, PartialOrd)]
enum SortKey<'a> {
    Null,
    Number(f64),
    Text(String, &'a str),
    Bytes(&'a [u8]),
}

impl Kept {
    fn sort_key(&self) -> SortKey<'_> {
        match self {
            Kept::Null => SortKey::Null,
            Kept::Int(n) => SortKey::Number(*n as f64),
            // SQLite keeps no NaN: it is NULL there.
            Kept::Float(x) => SortKey::Number(*x),
            Kept::Text(s) => SortKey::Text(s.to_lowercase(), s),
            Kept::Bytes(b) => SortKey::Bytes(b),
        }
    }
}

impl QueryResult {
    /// The row shown at `i`.
    fn row(&self, i: usize) -> Option<&[Kept]> {
        let at = match &self.order {
            Some(order) => *order.get(i)? as usize,
            None => i,
        };
        self.rows.get(at).map(|row| &**row)
    }

    /// The rows as they are shown, from the one at `from`.
    fn rows_from(&self, from: usize) -> impl Iterator<Item = &[Kept]> {
        (from..self.rows.len()).filter_map(|i| self.row(i))
    }

    /// The same rows sorted by the column at `column`, descending or not:
    /// `s` in the table. The rows themselves are shared, not copied. A
    /// stable sort: ties keep the order of the query.
    pub fn sorted_by(&self, column: usize, descending: bool) -> QueryResult {
        let mut order: Vec<u32> = (0..self.rows.len() as u32).collect();
        order.sort_by(|a, b| {
            let key = |i: &u32| self.rows[*i as usize].get(column).map(Kept::sort_key);
            key(a)
                .partial_cmp(&key(b))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        if descending {
            order.reverse();
        }
        QueryResult {
            columns: self.columns.clone(),
            rows: self.rows.clone(),
            order: Some(order),
            sort: Some((column, descending)),
            cut: self.cut,
        }
    }

    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    #[cfg(test)]
    fn opener_for_test(self) -> Box<dyn RowSource> {
        Box::new(ResultRows(Arc::new(self)))
    }

    /// The source a table window reads it through.
    pub fn opener(self: &Arc<Self>) -> Opener {
        let result = self.clone();
        Arc::new(move || Ok(Box::new(ResultRows(result.clone())) as Box<dyn RowSource>))
    }

    /// The files the rows are of: those of the rows in `marked` (all, when
    /// none is), that `filter` keeps. A row says its file by a column
    /// `path`, or by `dir` and `name`; a file of several rows comes once.
    pub fn paths(
        &self,
        marked: &BTreeSet<usize>,
        filter: Option<&Expr>,
    ) -> Result<Vec<PathBuf>, String> {
        let column = |name: &str| {
            self.columns
                .iter()
                .position(|c| c.eq_ignore_ascii_case(name))
        };
        let (path, dir, name) = (column("path"), column("dir"), column("name"));
        if path.is_none() && (dir.is_none() || name.is_none()) {
            return Err(
                "To tag the files, the query must give path, or dir and name: SELECT path, ..."
                    .into(),
            );
        }
        let names: Vec<String> = self
            .columns
            .iter()
            .map(|c| TableGrid::sanitize_cell(c))
            .collect();
        let text = |cell: &Kept| match cell {
            Kept::Text(s) => Some(s.to_string()),
            _ => None,
        };
        let mut seen = HashSet::new();
        let mut paths = Vec::new();
        for (i, row) in self.rows_from(0).enumerate() {
            if !marked.is_empty() && !marked.contains(&i) {
                continue;
            }
            if let Some(filter) = filter {
                let ctx = RowCells { names: &names, row };
                if !eval_expr(filter, &ctx).is_ok_and(|v| v.is_truthy()) {
                    continue;
                }
            }
            let file = match path {
                Some(path) => text(&row[path]).map(PathBuf::from),
                None => dir
                    .zip(name)
                    .and_then(|(d, n)| Some(PathBuf::from(text(&row[d])?).join(text(&row[n])?))),
            };
            // A row with no file (NULL, a number): nothing to tag.
            if let Some(file) = file
                && seen.insert(file.clone())
            {
                paths.push(file);
            }
        }
        Ok(paths)
    }

    /// The cells of row `i` as the grid shows them.
    #[cfg(test)]
    pub fn shown(&self, i: usize) -> Vec<String> {
        let row = self.row(i).unwrap_or_default();
        row.iter().map(|c| c.cell().display()).collect()
    }
}

/// A row of a result for the filter of the table, which sees each cell as
/// the table shows it.
struct RowCells<'a> {
    names: &'a [String],
    row: &'a [Kept],
}

impl RowContext for RowCells<'_> {
    fn get_value(&self, column: &str) -> Option<Value> {
        let by_name = self
            .names
            .iter()
            .position(|n| n.eq_ignore_ascii_case(column));
        // A column by its letter, as in any table.
        let index = by_name.or_else(|| match column.as_bytes() {
            [b] if b.is_ascii_alphabetic() => Some((b.to_ascii_uppercase() - b'A') as usize),
            _ => None,
        })?;
        self.row
            .get(index)
            .map(|c| Value::infer(&c.cell().display()))
    }
}

/// What went wrong, in the words the prompt shows.
fn query_error(error: rusqlite::Error) -> String {
    use rusqlite::ErrorCode;
    match &error {
        e if is_interrupted(e) => "The query was stopped".into(),
        rusqlite::Error::MultipleStatement => "One query at a time: only one statement".into(),
        rusqlite::Error::SqliteFailure(e, _)
            if e.code == ErrorCode::AuthorizationForStatementDenied =>
        {
            "A query only reads: SELECT ... FROM files".into()
        }
        rusqlite::Error::SqliteFailure(e, _) if e.code == ErrorCode::OutOfMemory => {
            "The query needs more memory than it may take (1 GiB)".into()
        }
        rusqlite::Error::SqliteFailure(_, Some(text)) => format!("SQL error: {text}"),
        e => format!("SQL error: {e}"),
    }
}

/// Runs `sql` over the files of `list`, until its last row, the budget
/// running out or the result reaching [`RESULT_BYTES`].
pub fn run(list: &Arc<ListSnapshot>, sql: &str, budget: &Budget) -> Result<QueryResult, String> {
    let (sql, outside) = with_outside_files(sql.trim().trim_end_matches(';'))?;
    let mut conn = open(list, budget, &outside)?;
    limit_sqlite_time(&mut conn, budget)?;
    // Esc while a file is being read comes as an error of the function.
    let query_error = |e: rusqlite::Error| match budget.over() {
        true => "The query was stopped".into(),
        false => query_error(e),
    };
    let sql = with_file_ids(&sql);
    let mut stmt = conn.prepare(&sql).map_err(query_error)?;
    let cols = stmt.column_count();
    if cols == 0 || !stmt.readonly() {
        return Err("A query only reads: SELECT ... FROM files".into());
    }
    let columns: Vec<String> = stmt.column_names().map(str::to_string).collect();
    let mut kept_rows = Vec::new();
    let mut cut = false;
    let mut bytes = 0usize;
    let mut rows = stmt.query([]).map_err(query_error)?;
    while let Some(row) = rows.next().map_err(query_error)? {
        let mut kept = Vec::with_capacity(cols);
        for i in 0..cols {
            kept.push(match row.get_ref(i) {
                Ok(ValueRef::Null) | Err(_) => Kept::Null,
                Ok(ValueRef::Integer(n)) => Kept::Int(n),
                Ok(ValueRef::Real(x)) => Kept::Float(x),
                Ok(ValueRef::Text(t)) => {
                    bytes += t.len();
                    Kept::Text(String::from_utf8_lossy(t).into())
                }
                Ok(ValueRef::Blob(b)) => {
                    bytes += b.len();
                    Kept::Bytes(b.into())
                }
            });
        }
        bytes += cols * std::mem::size_of::<Kept>() + std::mem::size_of::<Box<[Kept]>>();
        if bytes > RESULT_BYTES {
            cut = true;
            break;
        }
        kept_rows.push(kept.into_boxed_slice());
    }
    Ok(QueryResult {
        columns,
        rows: Arc::new(kept_rows),
        order: None,
        sort: None,
        cut,
    })
}

/// The rows of a [`QueryResult`], for the table window.
struct ResultRows(Arc<QueryResult>);

impl RowSource for ResultRows {
    fn read_from(
        &mut self,
        from: usize,
        budget: Budget,
        sink: &mut dyn RecordSink,
    ) -> Result<End, String> {
        let result = &self.0;
        sink.columns(&result.columns);
        let mut cells = Vec::with_capacity(result.columns.len());
        for (i, row) in result.rows_from(from).enumerate() {
            if i & 0xFF == 0 && budget.over() {
                return Ok(End::OutOfTime);
            }
            cells.clear();
            cells.extend(row.iter().map(Kept::cell));
            if sink.record(&cells) == ControlFlow::Break(()) {
                return Ok(End::Refused);
            }
        }
        Ok(End::Complete)
    }

    fn count(
        &mut self,
        _budget: Budget,
        progress: &mut Progress<'_>,
    ) -> Result<Option<usize>, String> {
        let rows = self.0.rows.len();
        progress(rows, None);
        Ok(Some(rows))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::tree::{FileEntry, FileKind};
    use crate::viewer::list_rows::ListFile;
    use std::time::{Duration, SystemTime};

    fn file(name: &str, dir: u32, size: u64, tagged: bool) -> ListFile {
        ListFile {
            entry: FileEntry {
                name: name.into(),
                size,
                disk: size,
                modified: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000)),
                mode: 0o644,
                kind: FileKind::File,
                tagged,
                link: None,
            },
            dir,
            git: None,
            dup: None,
        }
    }

    fn list() -> Arc<ListSnapshot> {
        Arc::new(
            ListSnapshot::new(
                vec![
                    (PathBuf::from("/data"), 0),
                    (PathBuf::from("/data/photos"), 1),
                ],
                vec![
                    file("a.jpg", 1, 3000, false),
                    file("b.JPG", 1, 5000, true),
                    file("notes.md", 0, 100, false),
                    file("log-2024.txt", 0, 40, false),
                    file("Makefile", 0, 7, false),
                ],
                SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_086_400),
            )
            .under(std::path::Path::new("/data")),
        )
    }

    fn budget() -> Budget {
        Budget::new(Duration::from_secs(20), u64::MAX)
    }

    fn rows(sql: &str) -> Vec<Vec<String>> {
        let result = run(&list(), sql, &budget()).unwrap();
        (0..result.len()).map(|i| result.shown(i)).collect()
    }

    #[test]
    fn a_query_groups_the_files_by_extension() {
        let result = run(
            &list(),
            "SELECT ext, sum(size) AS total_size, count(*) AS quantity FROM files \
             GROUP BY ext ORDER BY 2 DESC",
            &budget(),
        )
        .unwrap();
        assert_eq!(result.columns, ["ext", "total_size", "quantity"]);
        assert_eq!(result.shown(0), ["jpg", "8000", "2"]);
        assert_eq!(result.shown(1), ["md", "100", "1"]);
        assert_eq!(result.len(), 4);
        assert!(!result.cut);
    }

    #[test]
    fn the_columns_are_those_of_w() {
        let got = rows(
            "SELECT name, ext, path, dir, top, depth, size, disk, modified >= '2023-11-14', \
             age_days, mode, kind, tagged, git, dup, type, owner, group_name \
             FROM files WHERE name = 'b.JPG'",
        );
        let path = PathBuf::from("/data/photos")
            .join("b.JPG")
            .display()
            .to_string();
        assert_eq!(
            got,
            [[
                "b.JPG",
                "jpg",
                // The path is joined as this system joins it: `\` on Windows.
                &path,
                "/data/photos",
                "photos",
                "1",
                "5000",
                "5000",
                "1",
                "1",
                "644",
                "file",
                "1",
                "",
                "",
                // Not on this machine's disk: what the name alone tells, no owner.
                "file",
                "",
                ""
            ]]
        );
    }

    #[test]
    fn having_join_and_a_condition_on_tagged() {
        assert_eq!(
            rows("SELECT dir, count(*) FROM files GROUP BY dir HAVING count(*) > 2"),
            [["/data", "3"]]
        );
        assert_eq!(rows("SELECT name FROM files WHERE tagged"), [["b.JPG"]]);
        // SQLite's LIKE ignores the case of ASCII letters, unlike that of W.
        assert_eq!(
            rows("SELECT count(*) FROM files WHERE name LIKE '%.jpg'"),
            [["2"]]
        );
        // The files that have another of the same extension beside them.
        assert_eq!(
            rows(
                "SELECT a.name, b.name FROM files a JOIN files b \
                 ON a.dir = b.dir AND a.ext = b.ext AND a.name < b.name"
            ),
            [["a.jpg", "b.JPG"]]
        );
    }

    #[test]
    fn regexp_is_that_of_w() {
        assert_eq!(
            rows("SELECT name FROM files WHERE name REGEXP '^log-[0-9]{4}'"),
            [["log-2024.txt"]]
        );
        // Case matters, unless the pattern says otherwise.
        assert_eq!(
            rows("SELECT count(*) FROM files WHERE name REGEXP 'jpg$'"),
            [["1"]]
        );
        assert_eq!(
            rows("SELECT count(*) FROM files WHERE name REGEXP '(?i)jpg$'"),
            [["2"]]
        );
        let err = run(&list(), "SELECT name REGEXP '(' FROM files", &budget()).unwrap_err();
        assert!(err.starts_with("SQL error"), "{err}");
    }

    #[test]
    fn a_query_only_reads() {
        for sql in [
            "CREATE TABLE t(a)",
            "DELETE FROM files",
            "ATTACH DATABASE '/tmp/x.db' AS x",
            "PRAGMA temp_store = FILE",
            "SELECT load_extension('x')",
            "SELECT * FROM pragma_database_list",
            "VACUUM INTO '/tmp/x.db'",
        ] {
            let err = run(&list(), sql, &budget()).unwrap_err();
            assert!(
                err.starts_with("A query only reads") || err.starts_with("SQL error"),
                "{sql}: {err}"
            );
        }
        let err = run(&list(), "SELECT 1; SELECT 2", &budget()).unwrap_err();
        assert_eq!(err, "One query at a time: only one statement");
    }

    #[test]
    fn a_name_is_a_value_and_never_sql() {
        let hostile = "x'; DROP TABLE files; --.txt";
        let list = Arc::new(ListSnapshot::new(
            vec![(PathBuf::from("/d"), 0)],
            vec![file(hostile, 0, 1, false)],
            SystemTime::now(),
        ));
        let result = run(&list, "SELECT name FROM files", &budget()).unwrap();
        assert_eq!(result.shown(0), [hostile]);
    }

    #[test]
    fn a_query_with_no_end_is_stopped() {
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(true));
        let budget = Budget::cancellable(u64::MAX, stop);
        let err = run(
            &list(),
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n) \
             SELECT count(*) FROM n",
            &budget,
        )
        .unwrap_err();
        assert_eq!(err, "The query was stopped");
    }

    #[test]
    fn the_table_reads_a_result_from_any_row() {
        struct Names(Vec<String>);
        impl RecordSink for Names {
            fn sheets(&mut self, _: &[String], _: usize) {}
            fn columns(&mut self, _: &[String]) {}
            fn columns_cut(&mut self) {}
            fn record(&mut self, cells: &[Cell<'_>]) -> ControlFlow<()> {
                self.0.push(cells[0].display());
                ControlFlow::Continue(())
            }
        }
        let result =
            Arc::new(run(&list(), "SELECT name FROM files ORDER BY name", &budget()).unwrap());
        let mut source = (result.opener())().unwrap();
        let mut sink = Names(Vec::new());
        let end = source.read_from(3, budget(), &mut sink).unwrap();
        assert_eq!(end, End::Complete);
        assert_eq!(sink.0, ["log-2024.txt", "notes.md"]);
    }

    #[test]
    fn the_rows_of_a_result_say_their_files() {
        let none = BTreeSet::new();
        let by_path = run(
            &list(),
            "SELECT path, size FROM files ORDER BY name",
            &budget(),
        )
        .unwrap();
        let all = by_path.paths(&none, None).unwrap();
        assert_eq!(all.len(), 5);
        assert_eq!(all[0], PathBuf::from("/data/Makefile"));
        // Only the marked rows, and only those the filter keeps.
        let marked = BTreeSet::from([1, 2]);
        assert_eq!(
            by_path.paths(&marked, None).unwrap(),
            [
                PathBuf::from("/data/photos/a.jpg"),
                PathBuf::from("/data/photos/b.JPG")
            ]
        );
        let filter = crate::viewer::sql_filter::SqlFilter::parse("size > 4000").unwrap();
        assert_eq!(
            by_path.paths(&none, Some(&filter)).unwrap(),
            [PathBuf::from("/data/photos/b.JPG")]
        );
        // By dir and name; a file of two rows comes once.
        let joined = run(
            &list(),
            "SELECT a.dir, a.name FROM files a JOIN files b ON a.dir = b.dir WHERE a.ext = 'md'",
            &budget(),
        )
        .unwrap();
        assert_eq!(joined.len(), 3);
        assert_eq!(
            joined.paths(&none, None).unwrap(),
            [PathBuf::from("/data/notes.md")]
        );
        // Groups have no file to tag.
        let groups = run(
            &list(),
            "SELECT ext, count(*) FROM files GROUP BY ext",
            &budget(),
        )
        .unwrap();
        let err = groups.paths(&none, None).unwrap_err();
        assert!(err.starts_with("To tag the files"), "{err}");
    }

    #[test]
    fn every_ready_made_query_runs() {
        let mut with_rows = 0;
        for ready in READY {
            let result = run(&list(), ready.sql, &budget())
                .unwrap_or_else(|e| panic!("{}: {e}", ready.title));
            with_rows += usize::from(!result.is_empty());
        }
        // All but the large old files, the duplicates, the repeated names
        // and the empty files, which this list has none of.
        assert_eq!(with_rows, 7);
        let by_top = run(&list(), READY[0].sql, &budget()).unwrap();
        assert_eq!(by_top.shown(0), ["photos", "7.8 KiB", "2"]);
        assert_eq!(by_top.shown(1), [".", "147 B", "3"]);
        let by_ext = run(&list(), READY[1].sql, &budget()).unwrap();
        assert_eq!(by_ext.columns, ["ext", "total", "files", "average"]);
        assert_eq!(by_ext.shown(0), ["jpg", "7.8 KiB", "2", "3.9 KiB"]);
        // The largest files say their path: Ctrl+T can tag them.
        let largest = run(&list(), READY[2].sql, &budget()).unwrap();
        let files = largest.paths(&BTreeSet::new(), None).unwrap();
        assert_eq!(files[0], PathBuf::from("/data/photos/b.JPG"));
    }

    #[test]
    fn human_shows_bytes_as_the_panels_do() {
        assert_eq!(
            rows("SELECT human(0), human(1536), human(1073741824), human(NULL), human(2.6)"),
            [["0 B", "1.5 KiB", "1.0 GiB", "", "3 B"]]
        );
    }

    #[test]
    fn top_is_the_first_folder_below_the_root_of_the_list() {
        let list = Arc::new(
            ListSnapshot::new(
                vec![
                    (PathBuf::from("/r"), 0),
                    (PathBuf::from("/r/a"), 1),
                    (PathBuf::from("/r/a/deep/er"), 3),
                    (PathBuf::from("/r/b"), 1),
                ],
                vec![
                    file("0", 0, 1, false),
                    file("1", 1, 10, false),
                    file("2", 2, 100, false),
                    file("3", 3, 1000, false),
                ],
                SystemTime::now(),
            )
            .under(std::path::Path::new("/r")),
        );
        let sum = "SELECT top, sum(size) FROM files GROUP BY top ORDER BY top";
        let result = run(&list, sum, &budget()).unwrap();
        let got: Vec<_> = (0..result.len()).map(|i| result.shown(i)).collect();
        assert_eq!(got, [[".", "1"], ["a", "110"], ["b", "1000"]]);
        // A list that was given no root: no top folder to tell.
        let none = Arc::new(ListSnapshot::new(
            vec![(PathBuf::from("/r/a"), 1)],
            vec![file("1", 0, 10, false)],
            SystemTime::now(),
        ));
        let result = run(&none, "SELECT top IS NULL FROM files", &budget()).unwrap();
        assert_eq!(result.shown(0), ["1"]);
    }

    #[test]
    fn type_and_owner_come_from_the_disk_when_the_files_are_on_it() {
        let tmp = crate::testing::tempdir();
        std::fs::write(tmp.path().join("a.png"), b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR").unwrap();
        // A text with the name of an image: the bytes say what it is.
        std::fs::write(tmp.path().join("b.jpg"), "plain words\n").unwrap();
        let snapshot = |disk: bool| {
            Arc::new(
                ListSnapshot::new(
                    vec![(tmp.path().to_path_buf(), 0)],
                    vec![file("a.png", 0, 16, false), file("b.jpg", 0, 12, false)],
                    SystemTime::now(),
                )
                .on_disk(disk),
            )
        };
        let sql = "SELECT name, type, owner, group_name FROM files ORDER BY name";
        let on = run(&snapshot(true), sql, &budget()).unwrap();
        assert!(on.shown(0)[1].starts_with("PNG image"), "{:?}", on.shown(0));
        assert!(on.shown(1)[1].contains("text"), "{:?}", on.shown(1));
        #[cfg(unix)]
        {
            let both = crate::platform::owner(&tmp.path().join("a.png")).unwrap();
            let (user, group) = both.split_once(':').unwrap();
            assert_eq!(on.shown(0)[2..], [user, group]);
            let by_owner = "SELECT owner, count(*) FROM files GROUP BY owner";
            let grouped = run(&snapshot(true), by_owner, &budget()).unwrap();
            assert_eq!(grouped.shown(0), [user, "2"]);
        }
        // Not said to be on the disk: nothing is opened, no owner is asked.
        let off = run(&snapshot(false), sql, &budget()).unwrap();
        assert_eq!(off.shown(1)[1..], ["file", "", ""]);
    }

    /// The files of a folder of the disk, as a list that may be read.
    fn on_disk(dir: &std::path::Path, files: &[(&str, &[u8])]) -> Arc<ListSnapshot> {
        let entries = files
            .iter()
            .map(|(name, bytes)| {
                std::fs::write(dir.join(name), bytes).unwrap();
                let mut f = file(name, 0, bytes.len() as u64, false);
                f.entry.modified = std::fs::metadata(dir.join(name)).unwrap().modified().ok();
                f
            })
            .collect();
        Arc::new(
            ListSnapshot::new(vec![(dir.to_path_buf(), 0)], entries, SystemTime::now())
                .under(dir)
                .on_disk(true),
        )
    }

    fn first_column(list: &Arc<ListSnapshot>, sql: &str) -> Vec<String> {
        let result = run(list, sql, &budget()).unwrap();
        (0..result.len())
            .map(|i| result.shown(i).remove(0))
            .collect()
    }

    #[test]
    fn a_call_is_given_its_row_and_nothing_else_is_touched() {
        for (sql, becomes) in [
            (
                "SELECT name FROM files WHERE contains('a') AND NOT Words ( 'b c')",
                "SELECT name FROM files WHERE contains(file_id, 'a') AND NOT Words (file_id,  'b c')",
            ),
            // The row is already said, or it is not a call of ours.
            ("contains(a.file_id, 'x')", "contains(a.file_id, 'x')"),
            (
                "t.contains('x') + mycontains('x')",
                "t.contains('x') + mycontains('x')",
            ),
            // Inside quotes and comments nothing is a call.
            (
                "SELECT 'contains(''x'')', \"words('x')\" -- contains('x')\n/* words('x') */",
                "SELECT 'contains(''x'')', \"words('x')\" -- contains('x')\n/* words('x') */",
            ),
            ("SELECT 'open", "SELECT 'open"),
            ("contains(", "contains("),
            ("ação = contains('é')", "ação = contains(file_id, 'é')"),
            // With nothing between the parentheses, the row is all there is.
            (
                "SELECT sum(lines()), SHA256 ( ) FROM files",
                "SELECT sum(lines(file_id)), SHA256 (file_id ) FROM files",
            ),
            (
                "lines(a.file_id) + t.lines()",
                "lines(a.file_id) + t.lines()",
            ),
            (
                "count(*) AS lines, 'sha256()'",
                "count(*) AS lines, 'sha256()'",
            ),
        ] {
            assert_eq!(with_file_ids(sql), becomes, "{sql}");
        }
    }

    #[test]
    fn contains_and_words_read_the_files_of_the_list() {
        let tmp = crate::testing::tempdir();
        let list = on_disk(
            tmp.path(),
            &[
                ("a.txt", b"The Invoice of March\n"),
                ("b.txt", b"invoices and a\xc3\xa7\xc3\xa3o\n"),
                ("c.bin", b"invoice\0\0binary"),
                ("d.txt", b"nothing here\n"),
            ],
        );
        let names = |sql: &str| first_column(&list, sql);
        assert_eq!(
            names("SELECT name FROM files WHERE contains('invoice') ORDER BY name"),
            ["a.txt", "b.txt"]
        );
        // Whole words, with no case and no accents; `*` for what starts so.
        assert_eq!(
            names("SELECT name FROM files WHERE words('march invoice')"),
            ["a.txt"]
        );
        assert_eq!(
            names("SELECT name FROM files WHERE words('invoice* acao')"),
            ["b.txt"]
        );
        // A binary file is left out: NULL, on neither side of NOT.
        assert_eq!(
            names("SELECT name FROM files WHERE NOT contains('invoice')"),
            ["d.txt"]
        );
        assert_eq!(
            names("SELECT name FROM files WHERE contains('invoice') IS NULL"),
            ["c.bin"]
        );
        // Among the columns and with GROUP BY, and of each side of a join.
        assert_eq!(
            run(
                &list,
                "SELECT ext, sum(contains('invoice')) FROM files GROUP BY ext ORDER BY ext",
                &budget()
            )
            .map(|r| (r.shown(0), r.shown(1)))
            .unwrap(),
            (
                vec!["bin".to_string(), "".into()],
                vec!["txt".into(), "2".into()]
            )
        );
        assert_eq!(
            names(
                "SELECT a.name || '+' || b.name FROM files a JOIN files b ON a.name < b.name \
                 WHERE contains(a.file_id, 'march') AND contains(b.file_id, 'nothing')"
            ),
            ["a.txt+d.txt"]
        );
    }

    #[test]
    fn contains_says_what_it_cannot_do() {
        let tmp = crate::testing::tempdir();
        let list = on_disk(tmp.path(), &[("a.txt", b"text\n")]);
        let fails = |list: &Arc<ListSnapshot>, sql: &str| run(list, sql, &budget()).err().unwrap();
        for (sql, why) in [
            ("SELECT contains('') FROM files", "nothing to look for"),
            ("SELECT words('...') FROM files", "nothing to look for"),
            (
                "SELECT contains(name) FROM files",
                "wrong number of arguments",
            ),
            (
                "SELECT contains(file_id, 5) FROM files",
                "one text in quotes",
            ),
            // Two tables: which one is not said.
            (
                "SELECT 1 FROM files a JOIN files b WHERE contains('x')",
                "ambiguous column name: file_id",
            ),
        ] {
            let said = fails(&list, sql);
            assert!(said.contains(why), "{sql}: {said}");
        }
        // A file that is gone is left out, not an error.
        std::fs::remove_file(tmp.path().join("a.txt")).unwrap();
        assert_eq!(
            first_column(&list, "SELECT contains('text') IS NULL FROM files"),
            ["1"]
        );
        // On a cloud mount nothing is opened.
        let said = fails(&self::list(), "SELECT name FROM files WHERE contains('x')");
        assert!(
            said.contains("does not read files on a cloud mount"),
            "{said}"
        );
        // The row is not among the columns of `SELECT *`.
        let all = run(&self::list(), "SELECT * FROM files", &budget()).unwrap();
        assert_eq!(all.columns, COLUMNS);
    }

    #[test]
    fn lines_counts_the_lines_of_the_text_files() {
        let tmp = crate::testing::tempdir();
        let list = on_disk(
            tmp.path(),
            &[
                ("a.rs", b"one\ntwo\n"),
                // A last line with no end is a line too.
                ("b.rs", b"one\ntwo\nthree"),
                ("c.txt", b""),
                ("d.bin", b"one\n\0two\n"),
            ],
        );
        let cells = |sql: &str| {
            let result = run(&list, sql, &budget()).unwrap();
            (0..result.len())
                .map(|i| result.shown(i))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            cells("SELECT name, lines() FROM files ORDER BY name"),
            [["a.rs", "2"], ["b.rs", "3"], ["c.txt", "0"], ["d.bin", ""]]
        );
        // The lines of code of each extension; the binary file counts for none.
        assert_eq!(
            cells("SELECT ext, sum(lines()), count(lines()) FROM files GROUP BY ext ORDER BY ext"),
            [["bin", "", "0"], ["rs", "5", "2"], ["txt", "0", "1"]]
        );
        assert_eq!(
            cells("SELECT name FROM files WHERE lines() > 2 OR lines() IS NULL ORDER BY name"),
            [["b.rs"], ["d.bin"]]
        );
        assert_eq!(
            cells(
                "SELECT a.name, b.name FROM files a JOIN files b \
                 ON lines(a.file_id) + 1 = lines(b.file_id)"
            ),
            [["a.rs", "b.rs"]]
        );
    }

    #[test]
    fn sha256_is_that_of_sha256sum_for_any_file() {
        use sha2::Digest;
        let tmp = crate::testing::tempdir();
        let binary = [b"\0\x01binary\n".as_slice(); 5000].concat();
        let list = on_disk(
            tmp.path(),
            &[
                ("a.txt", b"abc"),
                ("b.txt", b""),
                ("c.bin", &binary),
                ("d.txt", b"abc"),
            ],
        );
        let cells = |sql: &str| {
            let result = run(&list, sql, &budget()).unwrap();
            (0..result.len())
                .map(|i| result.shown(i))
                .collect::<Vec<_>>()
        };
        let of_binary: String = sha2::Sha256::digest(&binary)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(
            cells("SELECT name, sha256() FROM files ORDER BY name"),
            [
                [
                    "a.txt",
                    "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
                ],
                [
                    "b.txt",
                    "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
                ],
                ["c.bin", &of_binary],
                [
                    "d.txt",
                    "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
                ],
            ]
        );
        // A file found by the hash someone published, and the equal ones.
        assert_eq!(
            cells(
                "SELECT name FROM files WHERE sha256() = \
                 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855'"
            ),
            [["b.txt"]]
        );
        assert_eq!(
            cells(
                "SELECT group_concat(name, '+') FROM files GROUP BY sha256() \
                 HAVING count(*) > 1"
            ),
            [["a.txt+d.txt"]]
        );
    }

    #[test]
    fn a_file_of_checksums_joins_with_the_hashes_of_the_list() {
        let tmp = crate::testing::tempdir();
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        let empty = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        // A hash of digits alone stays text: it is not a number.
        let digits = "1".repeat(64);
        std::fs::write(
            tmp.path().join("SHA256SUMS"),
            format!("{abc}  good.txt\n{abc}  changed.txt\n{empty} *gone.txt\n{digits}  odd\n"),
        )
        .unwrap();
        let list = on_disk(
            tmp.path(),
            &[
                ("good.txt", b"abc"),
                ("changed.txt", b"abd"),
                ("new.txt", b"x"),
            ],
        );
        let cells = |sql: &str| {
            let result = run(&list, sql, &budget()).unwrap();
            (0..result.len())
                .map(|i| result.shown(i))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            cells("SELECT name, algo, hash FROM file('SHA256SUMS') WHERE name = 'odd'"),
            [["odd", "SHA-256", digits.as_str()]]
        );
        // Each line of the file of checksums against the file of that name.
        assert_eq!(
            cells(
                "SELECT s.name, CASE WHEN f.name IS NULL THEN 'missing' \
                 WHEN sha256(f.file_id) = s.hash THEN 'equal' ELSE 'different' END \
                 FROM file('SHA256SUMS') s LEFT JOIN files f ON f.name = s.name \
                 WHERE s.name <> 'odd' ORDER BY s.name"
            ),
            [
                ["changed.txt", "different"],
                ["gone.txt", "missing"],
                ["good.txt", "equal"]
            ]
        );
        // What is not a table nor a file of checksums is still refused.
        std::fs::write(tmp.path().join("notes"), "nothing like a hash\n").unwrap();
        let said = run(&list, "SELECT * FROM file('notes')", &budget())
            .err()
            .unwrap();
        assert!(said.contains("or a file of checksums"), "{said}");
    }

    #[test]
    fn lines_and_sha256_say_what_they_cannot_do() {
        let tmp = crate::testing::tempdir();
        let list = on_disk(tmp.path(), &[("a.txt", b"text\n")]);
        let fails = |list: &Arc<ListSnapshot>, sql: &str| run(list, sql, &budget()).err().unwrap();
        for (sql, why) in [
            (
                "SELECT lines(name) FROM files",
                "nothing between its parentheses: lines()",
            ),
            ("SELECT sha256('x') FROM files", "wrong number of arguments"),
            (
                "SELECT 1 FROM files a JOIN files b WHERE lines() > 1",
                "ambiguous column name: file_id",
            ),
        ] {
            let said = fails(&list, sql);
            assert!(said.contains(why), "{sql}: {said}");
        }
        // A query told to stop reads no file to its end.
        let stopped = Budget::new(Duration::ZERO, u64::MAX);
        let said = run(&list, "SELECT sha256() FROM files", &stopped)
            .err()
            .unwrap();
        assert!(said.contains("stopped"), "{said}");
        // A file that is gone is left out, not an error.
        std::fs::remove_file(tmp.path().join("a.txt")).unwrap();
        assert_eq!(
            first_column(
                &list,
                "SELECT lines() IS NULL AND sha256() IS NULL FROM files"
            ),
            ["1"]
        );
        // On a cloud mount nothing is opened.
        for sql in ["SELECT lines() FROM files", "SELECT sha256() FROM files"] {
            let said = fails(&self::list(), sql);
            assert!(
                said.contains("does not read files on a cloud mount"),
                "{said}"
            );
        }
    }

    #[test]
    fn the_ready_made_queries_tell_what_another_system_would_refuse() {
        let long = format!("{}.txt", "n".repeat(250));
        let names = [
            "Readme.md",
            "README.MD",
            "notes.txt",
            "a:b.txt",
            "what?.txt",
            "tab\there",
            "ends. ",
            "dot.",
            "NUL",
            "con.tar.gz",
            "Lpt1.txt",
            "console.txt",
            "com10",
            long.as_str(),
        ];
        let files = names.iter().map(|name| file(name, 0, 1, false)).collect();
        let list = Arc::new(ListSnapshot::new(
            vec![(PathBuf::from("/data"), 0)],
            files,
            SystemTime::now(),
        ));
        let ready = |title: &str| {
            let sql = READY
                .iter()
                .find(|r| r.title.starts_with(title))
                .unwrap()
                .sql;
            let result = run(&list, sql, &budget()).unwrap();
            (0..result.len())
                .map(|i| result.shown(i))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            ready("Names that differ only in upper"),
            [["/data", "readme.md", "2", "Readme.md | README.MD"]]
        );
        let refused = ready("Names that Windows does not take");
        let why = |name: &str| {
            // A control character is shown as a dot in the middle.
            let name = name.replace('\t', "·");
            let path = PathBuf::from("/data").join(name).display().to_string();
            refused
                .iter()
                .find(|row| row[0] == path)
                .map(|row| row[1].as_str())
        };
        for name in ["a:b.txt", "what?.txt", "tab\there"] {
            assert_eq!(why(name), Some("a character it forbids"), "{name}");
        }
        for name in ["ends. ", "dot."] {
            assert_eq!(why(name), Some("ends with a dot or a space"), "{name}");
        }
        for name in ["NUL", "con.tar.gz", "Lpt1.txt"] {
            assert_eq!(why(name), Some("a name it keeps for itself"), "{name}");
        }
        for name in [
            "Readme.md",
            "notes.txt",
            "console.txt",
            "com10",
            long.as_str(),
        ] {
            assert_eq!(why(name), None, "{name}");
        }
        let too_long = ready("Paths too long for Windows");
        assert_eq!(too_long.len(), 1);
        assert_eq!(too_long[0][0], "260");
    }

    #[cfg(feature = "index")]
    #[test]
    fn words_is_answered_by_the_index_of_the_branch() {
        let tmp = crate::testing::tempdir();
        crate::index::TEST_BASE.with_borrow_mut(|b| *b = Some(tmp.path().join("indexes")));
        let root = tmp.path().join("branch");
        std::fs::create_dir(&root).unwrap();
        let list = on_disk(
            &root,
            &[("a.txt", b"apple pie\n"), ("b.txt", b"grape jam\n")],
        );
        let path = root.join("a.txt");
        let stamp = |f: &ListFile| crate::index::Stamp::of(f.entry.size, f.entry.modified);
        let to_index = list
            .files
            .iter()
            .enumerate()
            .map(|(i, f)| crate::index::ToIndex {
                path: list.path(i).unwrap(),
                stamp: stamp(f),
            })
            .collect();
        crate::index::IndexJob::start_files(root.clone(), to_index)
            .wait()
            .unwrap();
        // Other words, with the size and the date the index knows: an answer
        // with the old words comes from the index, not from the file.
        let modified = list.files[0].entry.modified.unwrap();
        std::fs::write(&path, b"lemon pie\n").unwrap();
        std::fs::File::options()
            .write(true)
            .open(&path)
            .unwrap()
            .set_modified(modified)
            .unwrap();
        let sql = "SELECT name FROM files WHERE words('apple')";
        assert_eq!(first_column(&list, sql), ["a.txt"]);
        // `contains` always reads.
        let sql = "SELECT name FROM files WHERE contains('lemon')";
        assert_eq!(first_column(&list, sql), ["a.txt"]);
    }

    #[test]
    fn a_result_is_sorted_by_a_column_as_order_by_would() {
        let result = run(
            &list(),
            "SELECT name, size, CASE WHEN ext = 'md' THEN NULL WHEN size > 100 THEN size / 2.0 \
             ELSE ext END AS mixed FROM files",
            &budget(),
        )
        .unwrap();
        let column = |r: &QueryResult, c: usize| -> Vec<String> {
            (0..r.len()).map(|i| r.shown(i).remove(c)).collect()
        };
        // Names with no difference of case; numbers by their value.
        let by_name = result.sorted_by(0, false);
        assert_eq!(
            column(&by_name, 0),
            ["a.jpg", "b.JPG", "log-2024.txt", "Makefile", "notes.md"]
        );
        assert_eq!(by_name.sort, Some((0, false)));
        let by_size = result.sorted_by(1, true);
        assert_eq!(column(&by_size, 1), ["5000", "3000", "100", "40", "7"]);
        // NULL, then numbers, then texts (the empty one first).
        assert_eq!(
            column(&result.sorted_by(2, false), 2),
            ["", "1500", "2500", "", "txt"]
        );
        // The rows of the query are as they were, and the files of the
        // rows are those of the sorted ones.
        assert_eq!(column(&result, 0)[0], "a.jpg");
        let dirs = run(&list(), "SELECT dir, name, size FROM files", &budget()).unwrap();
        let largest = dirs.sorted_by(2, true);
        let first = BTreeSet::from([0]);
        assert_eq!(
            largest.paths(&first, None).unwrap(),
            [PathBuf::from("/data/photos/b.JPG")]
        );
        // The table reads it in that order, from any row.
        let mut source = largest.opener_for_test();
        struct Names(Vec<String>);
        impl RecordSink for Names {
            fn columns(&mut self, _: &[String]) {}
            fn sheets(&mut self, _: &[String], _: usize) {}
            fn columns_cut(&mut self) {}
            fn record(&mut self, cells: &[Cell<'_>]) -> ControlFlow<()> {
                self.0.push(cells[1].display());
                ControlFlow::Continue(())
            }
        }
        let mut names = Names(Vec::new());
        source.read_from(3, budget(), &mut names).unwrap();
        assert_eq!(names.0, ["log-2024.txt", "Makefile"]);
    }

    #[test]
    fn a_file_from_outside_is_found_in_the_text_of_the_query() {
        let file = |path: &str, part: OutsidePart| OutsideFile {
            path: path.into(),
            part,
        };
        let (sql, files) = with_outside_files(
            "SELECT * FROM files f JOIN File ( 'o''wners.csv' ) o ON o.name = f.name \
             JOIN file('b.xlsx', 2) JOIN file('d.sqlite' , 'people') JOIN file('o''wners.csv')",
        )
        .unwrap();
        assert_eq!(
            sql,
            "SELECT * FROM files f JOIN \"file_1\" o ON o.name = f.name \
             JOIN \"file_2\" JOIN \"file_3\" JOIN \"file_1\""
        );
        assert_eq!(
            files,
            [
                file("o'wners.csv", OutsidePart::First),
                file("b.xlsx", OutsidePart::Sheet(2)),
                file("d.sqlite", OutsidePart::Table("people".into())),
            ]
        );
        // Not a call of ours, or inside quotes or a comment.
        for sql in [
            "SELECT 'file(''x'')', t.file('x'), myfile('x'), file FROM files -- file('x')",
            "SELECT 1 /* file('x') */",
        ] {
            assert_eq!(with_outside_files(sql).unwrap(), (sql.to_string(), vec![]));
        }
        // A path is a text written in the query, never a value of a row.
        for sql in [
            "SELECT * FROM file(name)",
            "SELECT * FROM file('a' || 'b')",
            "SELECT * FROM file('')",
            "SELECT * FROM file('a.xlsx', 0)",
            "SELECT * FROM file('a.csv'",
        ] {
            let said = with_outside_files(sql).unwrap_err();
            assert!(said.starts_with("file() takes the path"), "{sql}: {said}");
        }
        let five = "SELECT 1 FROM file('1'), file('2'), file('3'), file('4'), file('5')";
        assert!(with_outside_files(five).unwrap_err().contains("at most 4"));
    }

    #[test]
    fn a_query_joins_the_list_with_a_file_from_outside() {
        let tmp = crate::testing::tempdir();
        let list = on_disk(
            tmp.path(),
            &[
                ("a.txt", b"a"),
                ("b.txt", b"bb"),
                ("c.txt", b"ccc"),
                ("10", b"x"),
            ],
        );
        std::fs::write(
            tmp.path().join("owners.csv"),
            "name,owner,quota\na.txt,ana,9\nc.txt,carl,10\n10,dan,007\ngone.txt,eve,1\n",
        )
        .unwrap();
        let rows = |sql: &str| -> Vec<Vec<String>> {
            let result = run(&list, sql, &budget()).unwrap();
            (0..result.len()).map(|i| result.shown(i)).collect()
        };
        // The path is taken from where the list starts.
        assert_eq!(
            rows(
                "SELECT f.name, o.owner FROM files f JOIN file('owners.csv') o \
                 ON o.name = f.name ORDER BY f.name"
            ),
            [["10", "dan"], ["a.txt", "ana"], ["c.txt", "carl"]]
        );
        // What the file lists and the list does not have, and the other way.
        assert_eq!(
            rows(
                "SELECT o.name FROM file('owners.csv') o LEFT JOIN files f \
                 ON f.name = o.name WHERE f.name IS NULL"
            ),
            [["gone.txt"]]
        );
        assert_eq!(
            rows("SELECT name FROM files WHERE name NOT IN (SELECT name FROM file('owners.csv'))"),
            [["b.txt"]]
        );
        // A cell that is a number is a number: 10 is over 9, and 007 is 7.
        assert_eq!(
            rows("SELECT owner, quota FROM file('owners.csv') WHERE quota > 8 ORDER BY quota"),
            [["ana", "9"], ["carl", "10"]]
        );
        assert_eq!(
            rows("SELECT sum(quota), typeof(owner) FROM file('owners.csv')"),
            [["27", "text"]]
        );
        // The whole path, and JSON Lines, whose columns grow as it is read.
        let lines = tmp.path().join("notes.jsonl");
        std::fs::write(
            &lines,
            "{\"name\": \"a.txt\"}\n{\"name\": \"b.txt\", \"note\": \"keep\"}\n",
        )
        .unwrap();
        let sql = format!(
            "SELECT f.size, n.note FROM files f JOIN file('{}') n ON n.name = f.name ORDER BY 1",
            lines.display()
        );
        assert_eq!(rows(&sql), [["1", ""], ["2", "keep"]]);
        // A query still only reads, the table from outside too.
        let said = run(&list, "DELETE FROM file('owners.csv')", &budget()).unwrap_err();
        assert!(said.contains("only reads"), "{said}");
    }

    #[test]
    fn the_names_of_the_columns_of_a_file_from_outside_are_not_trusted() {
        let tmp = crate::testing::tempdir();
        let list = on_disk(tmp.path(), &[("a.txt", b"a")]);
        std::fs::write(
            tmp.path().join("bad.csv"),
            "Name,name,,a\"b); DROP TABLE x; --,\u{202e}rtl\n1,2,3,4,5\n",
        )
        .unwrap();
        let result = run(&list, "SELECT * FROM file('bad.csv')", &budget()).unwrap();
        assert_eq!(
            result.columns,
            ["Name", "name_2", "col3", "a\"b); DROP TABLE x; --", "_rtl"]
        );
        assert_eq!(result.shown(0), ["1", "2", "3", "4", "5"]);
        assert_eq!(
            outside_names(&["x".repeat(200), "X".repeat(200)], 3),
            [
                "x".repeat(64),
                format!("{}_2", "X".repeat(64)),
                "col3".into()
            ]
        );
    }

    #[test]
    fn a_file_from_outside_that_cannot_be_joined_says_why() {
        let tmp = crate::testing::tempdir();
        let list = on_disk(
            tmp.path(),
            &[("a.txt", b"a"), ("list.csv", b"name\na.txt\n")],
        );
        std::fs::create_dir(tmp.path().join("sub.csv")).unwrap();
        for (sql, why) in [
            ("SELECT * FROM file('none.csv')", "file('none.csv'): "),
            ("SELECT * FROM file('sub.csv')", "is not a file"),
            ("SELECT * FROM file('a.txt')", "not a table Xylem reads"),
            (
                "SELECT * FROM file('list.csv', 2)",
                "only a spreadsheet has sheets",
            ),
            (
                "SELECT * FROM file('list.csv', 't')",
                "only a database has tables",
            ),
            (
                "SELECT missing FROM file('list.csv')",
                "no such column: missing",
            ),
        ] {
            let said = run(&list, sql, &budget()).unwrap_err();
            assert!(said.contains(why), "{sql}: {said}");
        }
        // Too many cells are refused, not cut.
        let mut rows = OutsideRows::default();
        let cell = "x".repeat(1 << 20);
        let mut taken = 0;
        while rows.record(&[Cell::Text(cell.as_str().into())]) == ControlFlow::Continue(()) {
            taken += 1;
        }
        assert!(rows.over);
        assert_eq!(taken, 63);
    }

    #[test]
    fn a_query_that_reads_contents_is_told_from_one_that_does_not() {
        for sql in [
            "SELECT name FROM files WHERE contains('x')",
            "SELECT sum(Words ('a b')) FROM files",
            "SELECT 1 FROM files a JOIN files b WHERE contains(a.file_id, 'x')",
            "SELECT ext, sum(lines()) FROM files GROUP BY ext",
            "SELECT path FROM files WHERE sha256() = 'ab'",
        ] {
            assert!(reads_contents(sql), "{sql}");
        }
        for sql in [
            "SELECT name FROM files WHERE name LIKE '%contains(%'",
            "SELECT 1 AS contains, words FROM files -- contains('x')",
            "SELECT t.contains('x'), mycontains('x') FROM files /* words('x') */",
            "SELECT count(*) AS lines FROM files -- sha256()",
        ] {
            assert!(!reads_contents(sql), "{sql}");
        }
    }

    #[test]
    fn w_tells_a_query_from_a_condition() {
        assert!(is_select("select * from files"));
        assert!(is_select("  WITH t AS (SELECT 1) SELECT * FROM t"));
        assert!(!is_select("ext = 'jpg'"));
        assert!(!is_select("selected = 1"));
    }
}
