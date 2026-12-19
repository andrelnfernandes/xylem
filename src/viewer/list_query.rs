//! A whole query over the file list: `SELECT ext, sum(size) FROM files GROUP
//! BY ext` (docs/plans/query.md, stage 3).
//!
//! SQLite reads the list through a virtual table, `files`, over the same
//! snapshot the Table of Alt+V shows ([`ListSnapshot`]), with the values `W`
//! sees. It parses and computes, and keeps nothing: the database is in
//! memory, holds no table of its own, and no file is opened. The names of the
//! files reach SQLite as values of the table, never as text of the query.
//!
//! The query may only read ([`may`]), is stopped by its budget, and its
//! result is kept in memory up to [`RESULT_BYTES`].

use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeSet, HashSet};
use std::ffi::{CStr, c_int};
use std::marker::PhantomData;
use std::ops::ControlFlow;
use std::path::PathBuf;
use std::sync::Arc;

use rusqlite::functions::FunctionFlags;
use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
use rusqlite::types::ValueRef;
use rusqlite::vtab::{Context, Filters, IndexInfo, Module, VTab, VTabConnection, VTabCursor};
use rusqlite::{Connection, ffi};

use super::list_rows::ListSnapshot;
use super::records::{
    Budget, Cell, End, Progress, RecordSink, RowSource, is_interrupted, limit_sqlite_sizes,
    limit_sqlite_time,
};
use super::sql_filter::{Expr, RowContext, Value, eval_expr};
use super::table::TableGrid;
use super::table_window::Opener;

/// The columns of `files`: those of `W`, and `top` (the folder of the first
/// level each file is under), `owner` and `group_name`. `type`, `owner` and
/// `group_name` ask the disk about each file, and only when a query uses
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
];

/// What SQLite is told the table is. The order is that of [`COLUMNS`].
const SCHEMA: &CStr =
    c"CREATE TABLE x(name TEXT, ext TEXT, path TEXT, dir TEXT, top TEXT, depth INTEGER, \
    size INTEGER, disk INTEGER, modified TEXT, age_days REAL, mode INTEGER, kind TEXT, \
    tagged INTEGER, git TEXT, dup INTEGER, type TEXT, owner TEXT, group_name TEXT)";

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
];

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
        let column = usize::try_from(i).ok().and_then(|i| COLUMNS.get(i));
        let value = match column {
            // Not a column of W: it depends on where the list starts.
            Some(&"top") => self.list.top(self.at).map(|t| Value::Text(t.into())),
            Some(&"type") => self.file_type().map(Value::Text),
            Some(&"owner") => self.owner(false).map(Value::Text),
            Some(&"group_name") => self.owner(true).map(Value::Text),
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

/// A database in memory whose only table is `files`, the rows of `list`.
fn open(list: &Arc<ListSnapshot>) -> Result<Connection, String> {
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
    const MODULE: Module<FilesTab> = Module::eponymous_only_module();
    conn.create_module(c"files", &MODULE, Some(list.clone()))
        .map_err(fail)?;
    // Last: the PRAGMAs above are not among what it lets through.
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
    rows: Vec<Box<[Kept]>>,
    /// There were more rows than [`RESULT_BYTES`] holds.
    pub cut: bool,
}

impl QueryResult {
    pub fn len(&self) -> usize {
        self.rows.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rows.is_empty()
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
        for (i, row) in self.rows.iter().enumerate() {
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
        self.rows[i].iter().map(|c| c.cell().display()).collect()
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
    let mut conn = open(list)?;
    limit_sqlite_time(&mut conn, budget)?;
    let sql = sql.trim().trim_end_matches(';');
    let mut stmt = conn.prepare(sql).map_err(query_error)?;
    let cols = stmt.column_count();
    if cols == 0 || !stmt.readonly() {
        return Err("A query only reads: SELECT ... FROM files".into());
    }
    let columns: Vec<String> = stmt.column_names().map(str::to_string).collect();
    let mut result = QueryResult {
        columns,
        rows: Vec::new(),
        cut: false,
    };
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
            result.cut = true;
            break;
        }
        result.rows.push(kept.into_boxed_slice());
    }
    Ok(result)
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
        for (i, row) in result.rows.iter().enumerate().skip(from) {
            if (i - from) & 0xFF == 0 && budget.over() {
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
        assert_eq!(
            got,
            [[
                "b.JPG",
                "jpg",
                "/data/photos/b.JPG",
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

    #[test]
    fn w_tells_a_query_from_a_condition() {
        assert!(is_select("select * from files"));
        assert!(is_select("  WITH t AS (SELECT 1) SELECT * FROM t"));
        assert!(!is_select("ext = 'jpg'"));
        assert!(!is_select("selected = 1"));
    }
}
