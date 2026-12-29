//! Alt+V: the views of the list (docs/plans/views.md). Each one answers a
//! question the tree and the list do not, and only reads: what is chosen in
//! it goes back to the classic list as a filter (`Pane::pick`), and from
//! there Ctrl+T, Ctrl+C or Batch act as always.

use std::collections::HashSet;
use std::sync::Arc;

use super::*;
use crate::pane::Pick;
use crate::scan::{self, Category, Found, Hit, Task};

/// The Scan on screen: the categories with what each found, and the thread
/// still asking the disk.
pub struct ScanView {
    /// What was scanned: "Branch /home/me/downloads".
    pub what: String,
    pub files: usize,
    pub folders: usize,
    pub found: Vec<(Category, Found)>,
    pub selected: usize,
    /// The category whose hits are listed, and the hit under the cursor.
    pub open: Option<usize>,
    pub hit: usize,
    pub job: Option<scan::Job>,
    /// Esc stopped the thread: what it did not look at is not known.
    pub stopped: Option<(usize, usize)>,
    /// Where the list was when it was scanned, to come back to it.
    key: ScanKey,
}

/// The list a Scan was made of: the same list opens the same Scan again.
#[derive(Debug, Clone, PartialEq, Eq)]
struct ScanKey {
    pane: usize,
    view: FileView,
    root: PathBuf,
    filespec: String,
    query: Option<String>,
    tags_only: bool,
}

impl ScanView {
    pub fn running(&self) -> bool {
        self.job.is_some()
    }

    #[cfg(test)]
    pub fn found(&self, cat: Category) -> Option<&Found> {
        self.found.iter().find(|(c, _)| *c == cat).map(|(_, f)| f)
    }

    fn found_mut(&mut self, cat: Category) -> &mut Found {
        let i = self.found.iter().position(|(c, _)| *c == cat).unwrap();
        &mut self.found[i].1
    }

    /// Takes in what the thread found; true once it ended.
    fn poll(&mut self) -> bool {
        let Some(job) = &self.job else {
            return true;
        };
        let finished = job.is_finished();
        for (cat, hit) in job.drain() {
            self.found_mut(cat).push(hit);
        }
        if finished {
            self.job = None;
            for (_, found) in &mut self.found {
                found.hits.sort_by(|a, b| a.path.cmp(&b.path));
            }
        }
        finished
    }

    pub fn open_hits(&self) -> Option<(Category, &Found)> {
        let (cat, found) = self.found.get(self.open?)?;
        Some((*cat, found))
    }
}

impl App {
    /// Alt+V: the selector of the views, a small menu with a letter for each.
    pub(crate) fn open_views(&mut self) {
        let run = |label: &str, key: &str, cmd| MenuLine::Run {
            label: label.into(),
            key: key.into(),
            action: context_menu::MenuAction::Cmd(cmd),
        };
        let lines = vec![
            MenuLine::Title("Views of the list".into()),
            run("Scan: what deserves a look", "S", Command::ViewScan),
            run(
                "Timeline: what changed, and when",
                "T",
                Command::ViewTimeline,
            ),
            run(
                "Table: the list, with a SQL filter",
                "L",
                Command::ViewTable,
            ),
            run("Queries: ready-made questions", "Q", Command::ViewQueries),
        ];
        let list = match self.focus {
            Focus::Tree => crate::mouse::List::Tree(crate::mouse::Owner::Main(self.active)),
            Focus::Files => crate::mouse::List::Files(crate::mouse::Owner::Main(self.active)),
        };
        let cursor = match self.focus {
            Focus::Tree => self.tree_state.selected().unwrap_or(0),
            Focus::Files => self.file_state.selected().unwrap_or(0),
        };
        let at = self.hits.row_of(list, cursor).unwrap_or((4, 2));
        self.context_menu = Some(ContextMenu {
            lines,
            selected: 1,
            at,
            letters: true,
        });
    }

    /// Alt+V, Q: the ready-made queries, by what each one answers. Enter
    /// (or its digit) runs one over the list; E puts its SQL in the prompt of
    /// W, to change.
    pub(crate) fn open_queries(&mut self) {
        if self.files.is_empty() {
            self.message = Some("No files in the list to query".into());
            return;
        }
        let mut lines = vec![MenuLine::Title(
            "Queries over the list: Enter runs, E edits the SQL".into(),
        )];
        lines.extend(
            crate::viewer::list_query::READY
                .iter()
                .enumerate()
                .map(|(i, ready)| MenuLine::Run {
                    label: ready.title.into(),
                    key: QUERY_KEYS
                        .chars()
                        .nth(i)
                        .map(String::from)
                        .unwrap_or_default(),
                    action: context_menu::MenuAction::Query(i),
                }),
        );
        if !self.queries.is_empty() {
            lines.push(MenuLine::Title(
                "Yours (Ctrl+S in a result keeps one): Del forgets".into(),
            ));
            let ready = crate::viewer::list_query::READY.len();
            lines.extend(self.queries.iter().enumerate().map(|(i, query)| {
                MenuLine::Run {
                    label: query.shown_title(),
                    key: QUERY_KEYS
                        .chars()
                        .nth(ready + i)
                        .map(String::from)
                        .unwrap_or_default(),
                    action: context_menu::MenuAction::Saved(i),
                }
            }));
        }
        self.context_menu = Some(ContextMenu {
            lines,
            selected: 1,
            at: (4, 2),
            letters: true,
        });
    }

    /// Ctrl+S in the result of a query: asks the title to keep it under,
    /// offering the one it already has.
    pub(crate) fn ask_query_title(&mut self) {
        let Some(sql) = self
            .viewer
            .as_ref()
            .filter(|v| v.result.is_some())
            .map(|v| v.path.to_string_lossy().into_owned())
        else {
            return;
        };
        let title = self
            .queries
            .iter()
            .find(|q| q.sql == sql)
            .map(|q| q.title.clone())
            .unwrap_or_default();
        self.open_prompt(
            PromptKind::QueryTitle { sql },
            "Title to keep this query under: ".into(),
            &title,
        );
    }

    /// Keeps `sql` under `title`, in place of the one that has that title.
    pub(crate) fn save_query(&mut self, sql: String, title: &str) -> Result<(), String> {
        let title = state::check_query_title(title)?;
        if sql.len() > state::QUERY_SQL_MAX {
            return Err("The query is too long to keep (over 8 KiB)".into());
        }
        let same = self
            .queries
            .iter()
            .position(|q| q.title.to_lowercase() == title.to_lowercase());
        let said = match same {
            Some(i) => {
                self.queries[i] = state::SavedQuery { title, sql };
                "Query kept in place of the one with that title"
            }
            None if self.queries.len() >= state::QUERIES_MAX => {
                return Err(format!(
                    "{} queries are kept at most: Del in Alt+V, Q forgets one",
                    state::QUERIES_MAX
                ));
            }
            None => {
                self.queries.push(state::SavedQuery { title, sql });
                "Query kept: Alt+V, Q lists it"
            }
        };
        self.say_of_queries(said.into());
        Ok(())
    }

    /// Forgets the query kept under `title`.
    pub(crate) fn remove_query(&mut self, title: &str) {
        let before = self.queries.len();
        self.queries.retain(|q| q.title != title);
        if self.queries.len() < before {
            self.say_of_queries("Query forgotten".into());
        }
    }

    /// Writes the queries to the state file and says `said`, or why not.
    fn say_of_queries(&mut self, mut said: String) {
        if let Some(file) = &self.history_file
            && let Err(e) = state::save_queries(file, &self.queries)
        {
            said = format!("Cannot save the queries to {}: {e}", file.display());
        }
        match &mut self.viewer {
            Some(v) => v.note = Some(said),
            None => self.message = Some(said),
        }
    }

    fn scan_key_now(&self) -> ScanKey {
        ScanKey {
            pane: self.active,
            view: self.view,
            root: self.tree.path(self.view_root()),
            filespec: self.filespec.text().to_string(),
            query: self.query.as_ref().map(|q| q.text().to_string()),
            tags_only: self.tags_only,
        }
    }

    /// The Scan of the list: the same list as the last one opens that
    /// one again (R scans again).
    pub(crate) fn open_scan(&mut self) {
        let key = self.scan_key_now();
        if let Some(view) = self.scan_back.take()
            && view.key == key
        {
            self.scan = Some(view);
            return;
        }
        self.scan = Some(self.new_scan(key));
    }

    fn new_scan(&mut self, key: ScanKey) -> ScanView {
        // The list as it would be without the choice of a view: a Scan
        // made from a picked list would only find what was picked.
        let pick = self.pick.take();
        if pick.is_some() {
            self.refresh_files();
        }
        let view = self.scan_list(key);
        if pick.is_some() {
            self.pick = pick;
            self.refresh_files();
        }
        view
    }

    /// What can be told at once from memory, and the thread for the rest.
    fn scan_list(&self, key: ScanKey) -> ScanView {
        let pane = &**self;
        let local = pane.remote.is_none() && pane.archive.is_none();
        let root_id = pane.view_root();
        let root = pane.tree.path(root_id);
        let dirs = match pane.view {
            FileView::Dir => vec![pane.current()],
            FileView::Branch(id) => pane.tree.visible_subtree(id),
            FileView::Showall => pane.tree.visible_subtree(ROOT),
        };
        let mut found: Vec<(Category, Found)> = Category::ALL
            .iter()
            .map(|&c| (c, Found::default()))
            .collect();
        let at = |found: &mut Vec<(Category, Found)>, c: Category| -> usize {
            found.iter().position(|(k, _)| *k == c).unwrap()
        };
        let (names, deceiving, perms, links) = (
            at(&mut found, Category::HiddenChars),
            at(&mut found, Category::Deceiving),
            at(&mut found, Category::Permissions),
            at(&mut found, Category::Links),
        );

        // Where the modes are made up by the driver, they say nothing.
        let mounts = if local {
            crate::platform::mounts()
        } else {
            Vec::new()
        };
        let made_up = |path: &Path| -> Option<String> {
            mounts
                .iter()
                .filter(|m| path.starts_with(&m.point))
                .max_by_key(|m| m.point.as_os_str().len())
                .filter(|m| scan::modes_are_made_up(&m.fstype))
                .map(|m| m.fstype.clone())
        };
        let mut fake: std::collections::BTreeSet<String> = Default::default();
        let mut fake_dirs: HashSet<NodeId> = HashSet::new();
        let mut tasks = Vec::new();
        let mut contents = Vec::new();
        // Why the contents are not read here, if they are not.
        let reads: Option<String> = if pane.remote.is_some() {
            Some("Contents not read on a remote machine: each file would come through SSH".into())
        } else if pane.archive.is_none() && pane.tree.reads_slowly(&root) {
            Some("Contents not read on a cloud mount: each file would be downloaded".into())
        } else {
            None
        };
        for &dir in &dirs {
            let path = pane.tree.path(dir);
            match made_up(&path) {
                Some(fs) => {
                    fake.insert(fs);
                    fake_dirs.insert(dir);
                }
                None if local && cfg!(unix) => tasks.push(Task::DirMode(path.clone())),
                None => {}
            }
            if dir != root_id {
                let name = &pane.tree.node(dir).name;
                let mut hit = |i: usize, why: String| {
                    found[i].1.push(Hit {
                        path: path.clone(),
                        dir: true,
                        why,
                    })
                };
                if let Some(why) = scan::hidden_chars(name) {
                    hit(names, why);
                }
                if let Some(why) = scan::deceiving(name) {
                    hit(deceiving, why);
                }
            }
        }
        for &f in &pane.files {
            let entry = pane.file(f);
            let path = || pane.file_path(f);
            if let Some(why) = scan::hidden_chars(&entry.name) {
                found[names].1.push(Hit {
                    path: path(),
                    dir: false,
                    why,
                });
            }
            if let Some(why) = scan::deceiving(&entry.name) {
                found[deceiving].1.push(Hit {
                    path: path(),
                    dir: false,
                    why,
                });
            }
            match entry.kind {
                crate::model::tree::FileKind::File if cfg!(unix) && !fake_dirs.contains(&f.dir) => {
                    if let Some(why) = scan::mode_problem(entry.mode, false) {
                        found[perms].1.push(Hit {
                            path: path(),
                            dir: false,
                            why,
                        });
                    }
                }
                crate::model::tree::FileKind::Symlink if local => tasks.push(Task::Link(path())),
                _ => {}
            }
            if entry.kind == crate::model::tree::FileKind::File && reads.is_none() {
                contents.push(Task::Content(path()));
            }
        }
        // What is in memory first, then the disk's quick answers, then the
        // contents.
        tasks.append(&mut contents);
        for cat in [
            Category::Executables,
            Category::Packages,
            Category::Office,
            Category::Patches,
        ] {
            let i = at(&mut found, cat);
            found[i].1.note = reads.clone();
        }

        // What was not looked at, said in the category.
        found[perms].1.note = if !cfg!(unix) {
            Some("Not here: Windows keeps no setuid nor modes of this kind".into())
        } else if !fake.is_empty() {
            let list = fake.into_iter().collect::<Vec<_>>().join(", ");
            let some = if fake_dirs.len() == dirs.len() {
                "Not checked"
            } else {
                "Not checked in some folders"
            };
            Some(format!(
                "{some}: on {list} the modes are made up by the driver (the same for every file), \
                 so they say nothing"
            ))
        } else if pane.archive.is_some() {
            Some("Inside an archive only the files' modes are checked".into())
        } else if pane.remote.is_some() {
            Some("On a remote machine only the files' modes are checked".into())
        } else {
            None
        };
        found[links].1.note = if pane.archive.is_some() {
            Some("Not looked at inside an archive".into())
        } else if pane.remote.is_some() {
            Some("Not looked at on a remote machine yet".into())
        } else {
            None
        };

        let what = match pane.view {
            FileView::Dir => "Files",
            FileView::Branch(_) => "Branch",
            FileView::Showall => "Showall",
        };
        let what = match &pane.archive {
            Some(archive) => format!("{what} {} (in {})", root.display(), archive.display()),
            None => format!("{what} {}", root.display()),
        };
        let source = match &pane.archive {
            Some(archive) => scan::Source::Archive(archive.clone()),
            None => scan::Source::Disk,
        };
        let limits = scan::Limits::new(self.options.scan_max_files as usize);
        let job =
            (!tasks.is_empty()).then(|| scan::Job::start(tasks, root.clone(), source, limits));
        ScanView {
            what,
            files: pane.files.len(),
            folders: dirs.len(),
            found,
            selected: 0,
            open: None,
            hit: 0,
            job,
            stopped: None,
            key,
        }
    }

    /// Takes in what the Scan's thread found.
    pub(crate) fn scan_tick(&mut self, budget: Duration) {
        let Some(view) = &mut self.scan else {
            return;
        };
        if !view.poll() && !self.busy_without_box() {
            // The thread does the work: only a little wait here.
            std::thread::sleep(budget.min(Duration::from_millis(20)));
        }
    }

    /// The keys of the Scan screen.
    pub(crate) fn scan_key(&mut self, key: KeyEvent) {
        let Some(view) = &mut self.scan else {
            return;
        };
        if let Some(open) = view.open {
            let n = view.found[open].1.hits.len();
            match key.code {
                KeyCode::Esc | KeyCode::Left => view.open = None,
                KeyCode::Up | KeyCode::Char('k') => view.hit = view.hit.saturating_sub(1),
                KeyCode::Down | KeyCode::Char('j') => {
                    view.hit = (view.hit + 1).min(n.saturating_sub(1))
                }
                KeyCode::PageUp => view.hit = view.hit.saturating_sub(10),
                KeyCode::PageDown => view.hit = (view.hit + 10).min(n.saturating_sub(1)),
                KeyCode::Home => view.hit = 0,
                KeyCode::End => view.hit = n.saturating_sub(1),
                KeyCode::Enter => self.scan_to_list(),
                KeyCode::Char('v' | 'V') => self.scan_view_hit(),
                _ => {}
            }
            return;
        }
        let n = view.found.len();
        match key.code {
            KeyCode::Esc if view.running() => {
                let job = view.job.take().unwrap();
                job.stop();
                view.stopped = Some((job.done(), job.total));
                for (cat, hit) in job.drain() {
                    view.found_mut(cat).push(hit);
                }
            }
            KeyCode::Esc => self.close_scan(),
            KeyCode::Up | KeyCode::Char('k') => view.selected = view.selected.saturating_sub(1),
            KeyCode::Down | KeyCode::Char('j') => view.selected = (view.selected + 1).min(n - 1),
            KeyCode::Home => view.selected = 0,
            KeyCode::End => view.selected = n - 1,
            KeyCode::Enter | KeyCode::Right => {
                if view.found[view.selected].1.hits.is_empty() {
                    self.message = Some("Nothing found in this category".into());
                } else {
                    view.open = Some(view.selected);
                    view.hit = 0;
                }
            }
            KeyCode::Char('r' | 'R') => {
                let key = view.key.clone();
                self.scan = None;
                let fresh = self.new_scan(key);
                self.scan = Some(fresh);
            }
            _ => {}
        }
    }

    /// Esc: back to the list as it was; the Scan is kept for Alt+V, S.
    pub(crate) fn close_scan(&mut self) {
        let Some(mut view) = self.scan.take() else {
            return;
        };
        view.open = None;
        // A Scan stopped or still running is not kept: the next one starts over.
        if view.job.is_none() && view.stopped.is_none() {
            self.scan_back = Some(view);
        }
    }

    /// Enter on a hit: the list keeps only the files of its category, with
    /// the cursor on it; a folder is shown in the tree.
    fn scan_to_list(&mut self) {
        let Some(view) = &self.scan else {
            return;
        };
        let Some((cat, found)) = view.open_hits() else {
            return;
        };
        let Some(hit) = found.hits.get(view.hit).cloned() else {
            return;
        };
        let paths: HashSet<PathBuf> = found
            .hits
            .iter()
            .filter(|h| !h.dir)
            .map(|h| h.path.clone())
            .collect();
        let files = paths.len();
        self.close_scan();
        if hit.dir {
            if self.goto(&hit.path) {
                self.focus = Focus::Tree;
                self.message = Some(format!("{}: {}", hit.path.display(), hit.why));
            } else {
                self.message = Some(format!("{} is no longer in the tree", hit.path.display()));
            }
            return;
        }
        self.pick = Some(Pick {
            label: format!("Scan: {}", cat.short()),
            paths: Arc::new(paths),
        });
        self.refresh_files();
        if let Some(i) = self
            .files
            .iter()
            .position(|&f| self.file_path(f) == hit.path)
        {
            self.file_state.select(Some(i));
        }
        self.focus = Focus::Files;
        self.message = Some(format!(
            "{files} file{} from the Scan: Ctrl+T tags them; K, then Enter with nothing typed, shows all again",
            if files == 1 { "" } else { "s" }
        ));
    }

    /// V on a hit: the file in the viewer, with its report; Esc comes back
    /// to the Scan.
    fn scan_view_hit(&mut self) {
        let Some(view) = &self.scan else {
            return;
        };
        let Some((_, found)) = view.open_hits() else {
            return;
        };
        let Some(hit) = found.hits.get(view.hit).cloned() else {
            return;
        };
        if hit.dir {
            self.message = Some("A folder: Enter shows it in the tree".into());
            return;
        }
        let size = self
            .files
            .iter()
            .find(|&&f| self.file_path(f) == hit.path)
            .map(|&f| self.file(f).size)
            .unwrap_or(0);
        match self.load_viewer(hit.path.clone(), size) {
            Ok(v) => self.viewer = Some(v),
            Err(e) => self.message = Some(format!("Cannot view file: {e}")),
        }
    }
}

/// The Timeline on screen.
pub struct TimelineView {
    /// What it was made of: "Branch /home/me/photos".
    pub what: String,
    pub line: crate::timeline::Timeline,
    /// The bar under the cursor, and where a range (Shift+← →) started.
    pub cursor: usize,
    pub anchor: Option<usize>,
    /// `B`: bars by the bytes instead of the files.
    pub bytes: bool,
    /// The first bar on screen, kept by whoever draws it.
    pub offset: std::cell::Cell<usize>,
}

impl TimelineView {
    /// The bars chosen: the range, or the one under the cursor.
    pub fn chosen(&self) -> (usize, usize) {
        let a = self.anchor.unwrap_or(self.cursor);
        (a.min(self.cursor), a.max(self.cursor))
    }

    /// Files and bytes of the bars chosen.
    pub fn chosen_sum(&self) -> (u64, u64) {
        let (a, b) = self.chosen();
        self.line.bars[a..=b].iter().fold((0, 0), |(f, s), bar| {
            (f + bar.files, s.saturating_add(bar.bytes))
        })
    }

    /// The name of what is chosen: one bar, or "from ... to ...".
    pub fn chosen_label(&self) -> String {
        let (a, b) = self.chosen();
        if a == b {
            self.line.label(a)
        } else {
            format!("{} to {}", self.line.label(a), self.line.label(b))
        }
    }
}

impl App {
    /// Alt+V, T: the files of the list by the date they were changed.
    pub(crate) fn open_timeline(&mut self) {
        if self.files.is_empty() {
            self.message = Some("No files in the list".into());
            return;
        }
        let pane = &**self;
        let files = pane.files.iter().map(|&f| {
            let e = pane.file(f);
            (e.modified, e.size)
        });
        let line = crate::timeline::Timeline::new(files, std::time::SystemTime::now());
        if line.bars.is_empty() {
            self.message = Some("No file of the list has a date".into());
            return;
        }
        // The most recent bar that is not in the future.
        let cursor = line
            .bars
            .iter()
            .rposition(|b| b.span != crate::timeline::Span::Future)
            .unwrap_or(0);
        let what = match pane.view {
            FileView::Dir => "Files",
            FileView::Branch(_) => "Branch",
            FileView::Showall => "Showall",
        };
        let what = format!("{what} {}", pane.tree.path(pane.view_root()).display());
        self.timeline = Some(TimelineView {
            what,
            line,
            cursor,
            anchor: None,
            bytes: false,
            offset: std::cell::Cell::new(0),
        });
    }

    /// The keys of the Timeline.
    pub(crate) fn timeline_key(&mut self, key: KeyEvent) {
        let Some(view) = &mut self.timeline else {
            return;
        };
        let last = view.line.bars.len().saturating_sub(1);
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        let moved = |view: &mut TimelineView, to: usize| {
            if shift {
                view.anchor.get_or_insert(view.cursor);
            } else {
                view.anchor = None;
            }
            view.cursor = to.min(last);
        };
        match key.code {
            KeyCode::Esc => self.timeline = None,
            KeyCode::Left | KeyCode::Char('h') => {
                let to = view.cursor.saturating_sub(1);
                moved(view, to)
            }
            KeyCode::Right | KeyCode::Char('l') => {
                let to = view.cursor + 1;
                moved(view, to)
            }
            KeyCode::PageUp => {
                let to = view.cursor.saturating_sub(10);
                moved(view, to)
            }
            KeyCode::PageDown => {
                let to = view.cursor + 10;
                moved(view, to)
            }
            KeyCode::Home => moved(view, 0),
            KeyCode::End => moved(view, last),
            KeyCode::Char('b' | 'B') => view.bytes = !view.bytes,
            KeyCode::Char('+' | '=') | KeyCode::Char('-' | '_') => {
                let finer = matches!(key.code, KeyCode::Char('+' | '='));
                let next = if finer {
                    view.line.scale.finer()
                } else {
                    view.line.scale.coarser()
                };
                let Some(next) = next else {
                    self.message = Some(format!(
                        "No scale {} than {}",
                        if finer { "finer" } else { "coarser" },
                        view.line.scale.name()
                    ));
                    return;
                };
                // The cursor stays on the same moment.
                let here = match view.line.bars[view.cursor].span {
                    crate::timeline::Span::Period { start, .. } => Some(start),
                    _ => None,
                };
                let was_future = view.line.bars[view.cursor].span == crate::timeline::Span::Future;
                if !view.line.set_scale(next) {
                    self.message = Some(format!(
                        "Too many bars by {}: choose a shorter period first (Enter)",
                        next.name()
                    ));
                    return;
                }
                let n = view.line.bars.len();
                view.cursor = match here {
                    Some(t) => view.line.bar_of(t).unwrap_or(0),
                    None if was_future => n - 1,
                    None => 0,
                };
                view.anchor = None;
                self.message = Some(format!("By {}", next.name()));
            }
            KeyCode::Enter => self.timeline_to_list(),
            _ => {}
        }
    }

    /// Enter: the list keeps the files of the bars chosen, as a condition
    /// of W on `modified`, with AND to the one there was.
    fn timeline_to_list(&mut self) {
        let Some(view) = &self.timeline else {
            return;
        };
        let (a, b) = view.chosen();
        let Some(cond) = view.line.condition(a, b) else {
            return;
        };
        let (text, tagged) = match &self.query {
            Some(q) => (format!("({}) AND ({cond})", q.text()), q.tagged()),
            None => (cond, false),
        };
        match self.set_query(&text, tagged) {
            Ok(()) => {
                self.timeline = None;
                self.focus = Focus::Files;
            }
            Err(e) => self.message = Some(e),
        }
    }
}

/// The keys of the ready-made queries in their menu, in order: the digits,
/// then letters. E is not one of them: it edits the query under the cursor.
const QUERY_KEYS: &str = "1234567890ABCDFGHIJKLMNOPRSTUVWXYZ";

/// A query of W running in its own thread.
pub struct SelectJob {
    /// What was typed.
    pub sql: String,
    /// What the files are: "files", "tagged files", "files of the whole
    /// disk"...
    pub of: String,
    pub started: std::time::Instant,
    /// Read from the disk: the folders and files read so far, and whether
    /// the reading goes on (then the query runs).
    pub progress: Arc<SelectProgress>,
    cancel: Arc<std::sync::atomic::AtomicBool>,
    rx: std::sync::mpsc::Receiver<Result<crate::viewer::list_query::QueryResult, String>>,
}

/// How far a query that reads the disk first is.
#[derive(Default)]
pub struct SelectProgress {
    pub folders: std::sync::atomic::AtomicUsize,
    pub files: std::sync::atomic::AtomicUsize,
    pub reading: std::sync::atomic::AtomicBool,
}

impl SelectJob {
    /// The files the query runs over (so far, while the disk is read).
    pub fn files(&self) -> usize {
        self.progress
            .files
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn folders(&self) -> usize {
        self.progress
            .folders
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    pub fn reading(&self) -> bool {
        self.progress
            .reading
            .load(std::sync::atomic::Ordering::Relaxed)
    }
}

/// The most files a whole query reads from the disk: each takes about 130
/// bytes in memory while the query runs.
const SELECT_MAX_FILES: usize = 5_000_000;

/// The files of `top` (only its own, or all below it), read from the disk
/// as seeK reads the whole disk: no link followed, not into another file
/// system, and without what is hidden when hidden files are not shown.
fn walked_list(
    top: &Path,
    below: bool,
    show_hidden: bool,
    progress: &SelectProgress,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<crate::viewer::list_rows::ListSnapshot, String> {
    use std::sync::atomic::Ordering;
    let mut walk = crate::disk_walk::DiskWalk::start(top.to_path_buf(), show_hidden);
    let mut dirs: Vec<(PathBuf, usize)> = Vec::new();
    let mut files = Vec::new();
    while let Some(folder) = walk.next() {
        if cancel.load(Ordering::Relaxed) {
            walk.halt();
            return Err("Query stopped while the disk was read".into());
        }
        if !below && folder.depth > 0 {
            walk.halt();
            break;
        }
        let dir = dirs.len() as u32;
        let mut any = false;
        for entry in folder.files {
            if !show_hidden && entry.is_hidden() {
                continue;
            }
            any = true;
            files.push(crate::viewer::list_rows::ListFile {
                entry,
                dir,
                git: None,
                dup: None,
            });
        }
        if any {
            dirs.push((folder.dir, folder.depth));
        }
        if files.len() > SELECT_MAX_FILES {
            walk.halt();
            return Err(format!(
                "A whole query reads up to {} files: Tab to a smaller place",
                info::group(SELECT_MAX_FILES as u64)
            ));
        }
        progress.folders.fetch_add(1, Ordering::Relaxed);
        progress.files.store(files.len(), Ordering::Relaxed);
    }
    Ok(
        crate::viewer::list_rows::ListSnapshot::new(dirs, files, std::time::SystemTime::now())
            .under(top)
            .on_disk(true)
            .contents_from(crate::viewer::list_rows::ContentsFrom::Disk),
    )
}

impl App {
    /// The list, or its tagged files, copied once and compactly (see
    /// `viewer::list_rows`), with the name of what was copied.
    fn list_snapshot(&self, tagged: bool) -> (String, Arc<crate::viewer::list_rows::ListSnapshot>) {
        let pane = &**self;
        let wants_path = (pane.git_enabled && pane.remote.is_none() && pane.archive.is_none())
            || !pane.duplicate_groups.is_empty();
        let mut dirs: Vec<(PathBuf, usize)> = Vec::new();
        let mut dir_of = std::collections::HashMap::new();
        let mut files = Vec::with_capacity(pane.files.len());
        for &f in &pane.files {
            if tagged && !pane.file(f).tagged {
                continue;
            }
            let dir = *dir_of.entry(f.dir).or_insert_with(|| {
                let mut depth = 0;
                let mut at = f.dir;
                while let Some(parent) = pane.tree.node(at).parent {
                    depth += 1;
                    at = parent;
                }
                dirs.push((pane.tree.path(f.dir), depth));
                (dirs.len() - 1) as u32
            });
            let entry = pane.file(f).clone();
            let (git, dup) = if wants_path {
                let path = dirs[dir as usize].0.join(&entry.name);
                (
                    pane.file_git(&path).map(String::into_boxed_str),
                    pane.dup_group(&path).map(|g| g as u32),
                )
            } else {
                (None, None)
            };
            files.push(crate::viewer::list_rows::ListFile {
                entry,
                dir,
                git,
                dup,
            });
        }
        let what = match pane.view {
            FileView::Dir => "Files",
            FileView::Branch(_) => "Branch",
            FileView::Showall => "Showall",
        };
        let title = format!("{what} {}", pane.tree.path(pane.view_root()).display());
        let root = pane.tree.path(pane.view_root());
        use crate::viewer::list_rows::ContentsFrom;
        // Where `contains()` reads the files from: as W, not on a cloud
        // mount, where each one would be downloaded.
        let contents = match (&pane.remote, &pane.archive) {
            (Some(remote), _) => ContentsFrom::Remote(remote.clone()),
            (None, Some(archive)) => ContentsFrom::Archive(archive.clone()),
            (None, None) if pane.tree.reads_slowly(&root) => ContentsFrom::Nowhere,
            (None, None) => ContentsFrom::Disk,
        };
        let list = Arc::new(
            crate::viewer::list_rows::ListSnapshot::new(dirs, files, std::time::SystemTime::now())
                .under(&root)
                .on_disk(matches!(contents, ContentsFrom::Disk))
                .contents_from(contents),
        );
        (title, list)
    }

    /// Alt+V, L: the list in the table viewer. W in the table brings its
    /// filter back as the list's `W`.
    pub(crate) fn open_list_table(&mut self) {
        if self.files.is_empty() {
            self.message = Some("No files in the list".into());
            return;
        }
        let (title, list) = self.list_snapshot(false);
        match Viewer::from_list(PathBuf::from(title), list) {
            Ok(mut v) => {
                v.note = Some(
                    "s sorts by the column, \\ filters, W takes the filter back to the list".into(),
                );
                self.viewer = Some(v);
            }
            Err(e) => self.message = Some(format!("Cannot show the list as a table: {e}")),
        }
    }

    /// W with a whole query (`SELECT ... FROM files`): SQLite runs it in
    /// another thread over a copy of the list, or of its tagged files, and
    /// the result opens as a table when it ends (see [`App::select_tick`]).
    pub(crate) fn start_select(&mut self, sql: &str, tagged: bool) -> Result<(), String> {
        self.start_select_asked(sql, tagged, false)
    }

    /// [`App::start_select`]; `asked` once the user agreed to the reading of
    /// contents through SSH.
    pub(crate) fn start_select_asked(
        &mut self,
        sql: &str,
        tagged: bool,
        asked: bool,
    ) -> Result<(), String> {
        if self.select_job.is_some() {
            return Err("A query is already running: Esc stops it".into());
        }
        let (_, list) = self.list_snapshot(tagged);
        if list.files.is_empty() {
            return Err(if tagged {
                "No tagged file to query".into()
            } else {
                "No files in the list to query".into()
            });
        }
        // On another machine `contains()` downloads each file it reads: as
        // W, the query asks first. How many it will read is not known before
        // it runs, so the question says the most it can be.
        if !asked && self.remote.is_some() && crate::viewer::list_query::reads_contents(sql) {
            let n = list.files.len();
            let bytes: u64 = list.files.iter().map(|f| f.entry.size).sum();
            let question = format!(
                "The query reads the contents of files through SSH: up to {} {} ({}) may be \
                 downloaded. Run it?",
                info::group(n as u64),
                if n == 1 { "file" } else { "files" },
                crate::usage::size(bytes)
            );
            self.ask(
                ConfirmKind::QueryOverSsh {
                    sql: sql.to_string(),
                    tagged,
                },
                question,
            );
            return Ok(());
        }
        let progress = Arc::new(SelectProgress::default());
        progress
            .files
            .store(list.files.len(), std::sync::atomic::Ordering::Relaxed);
        let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let budget = crate::viewer::records::Budget::cancellable(u64::MAX, cancel.clone());
        let (tx, rx) = std::sync::mpsc::channel();
        let text = sql.to_string();
        std::thread::Builder::new()
            .name("query".into())
            .spawn(move || {
                let result = crate::panic_guard::catch(|| {
                    crate::viewer::list_query::run(&list, &text, &budget)
                })
                .unwrap_or_else(|| Err("The query failed inside SQLite".into()));
                let _ = tx.send(result);
            })
            .map_err(|e| format!("Cannot start the query: {e}"))?;
        self.select_job = Some(SelectJob {
            sql: sql.trim().to_string(),
            of: if tagged { "tagged files" } else { "files" }.into(),
            started: std::time::Instant::now(),
            progress,
            cancel,
            rx,
        });
        Ok(())
    }

    /// Enter on a whole query in seeK: over the place Tab chose. The list
    /// and its tagged files are copied; this folder, its subfolders and the
    /// whole disk are read from the disk in the query's thread, without
    /// going through the tree.
    pub(crate) fn start_select_in(
        &mut self,
        sql: &str,
        universe: crate::seek::Universe,
        origin: &Path,
    ) -> Result<(), String> {
        use crate::seek::Universe;
        let (top, below) = match universe {
            Universe::Tagged => return self.start_select(sql, true),
            Universe::Visible => return self.start_select(sql, false),
            Universe::Folder => (origin.to_path_buf(), false),
            Universe::Branch => (origin.to_path_buf(), true),
            Universe::Disk => (crate::disk_walk::top_of(origin), true),
        };
        if self.remote.is_some() || self.archive.is_some() {
            return Err(
                "Here a whole query runs on the list or its tagged files: Tab to one of them"
                    .into(),
            );
        }
        if self.tree.reads_slowly(&top) {
            return Err(
                "No whole query reads a cloud mount: Tab to the list, or its tagged files".into(),
            );
        }
        if self.select_job.is_some() {
            return Err("A query is already running: Esc stops it".into());
        }
        let progress = Arc::new(SelectProgress::default());
        progress
            .reading
            .store(true, std::sync::atomic::Ordering::Relaxed);
        let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let budget = crate::viewer::records::Budget::cancellable(u64::MAX, cancel.clone());
        let (tx, rx) = std::sync::mpsc::channel();
        let text = sql.to_string();
        let show_hidden = self.tree.show_hidden;
        let (at, stop, walked) = (progress.clone(), cancel.clone(), top.clone());
        std::thread::Builder::new()
            .name("query".into())
            .spawn(move || {
                let result = crate::panic_guard::catch(|| {
                    let list = walked_list(&walked, below, show_hidden, &at, &stop);
                    at.reading
                        .store(false, std::sync::atomic::Ordering::Relaxed);
                    crate::viewer::list_query::run(&Arc::new(list?), &text, &budget)
                })
                .unwrap_or_else(|| Err("The query failed inside SQLite".into()));
                let _ = tx.send(result);
            })
            .map_err(|e| format!("Cannot start the query: {e}"))?;
        let of = match universe {
            Universe::Folder => format!("files of {}", top.display()),
            Universe::Branch => format!("files of {} and its subfolders", top.display()),
            _ => format!("files of the whole disk {}", top.display()),
        };
        self.select_job = Some(SelectJob {
            sql: sql.trim().to_string(),
            of,
            started: std::time::Instant::now(),
            progress,
            cancel,
            rx,
        });
        Ok(())
    }

    /// Looks whether the query of W ended, and shows its result.
    pub(crate) fn select_tick(&mut self) {
        let Some(job) = &self.select_job else {
            return;
        };
        let result = match job.rx.try_recv() {
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Ok(result) => result,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                Err("The query stopped without an answer".into())
            }
        };
        let Some(job) = self.select_job.take() else {
            return;
        };
        let result = match result {
            Ok(result) => result,
            Err(e) => {
                self.message = Some(e);
                self.reopen_select_box();
                return;
            }
        };
        if result.is_empty() {
            self.message = Some("The query gave no rows".into());
            self.reopen_select_box();
            return;
        }
        let rows = result.len();
        let cut = result.cut;
        let of = &job.of;
        let note = format!(
            "{} {} from {} {of} in {:.1} s{}",
            info::group(rows as u64),
            if rows == 1 { "row" } else { "rows" },
            info::group(job.files() as u64),
            job.started.elapsed().as_secs_f64(),
            if cut {
                ": the result was cut at 256 MiB, there are more rows"
            } else {
                ""
            }
        );
        match Viewer::from_query(PathBuf::from(job.sql), Arc::new(result)) {
            Ok(mut v) => {
                v.note = Some(note);
                self.viewer = Some(v);
            }
            Err(e) => self.message = Some(format!("Cannot show the result: {e}")),
        }
    }

    /// Ctrl+T in the result of a query: tags in the tree the files of its
    /// rows (the marked ones, when some are; those the filter keeps). Only a
    /// file the tree still has is tagged, and the note counts the others.
    pub(crate) fn tag_result(&mut self) {
        let Some(paths) = self.viewer.as_ref().and_then(Viewer::result_paths) else {
            return;
        };
        let note = match paths {
            Err(why) => why,
            Ok(paths) => {
                let total = paths.len();
                let pane = &mut self.panes[self.active];
                let mut dirs: std::collections::HashMap<PathBuf, Option<NodeId>> =
                    std::collections::HashMap::new();
                let (mut tagged, mut already) = (0usize, 0usize);
                for path in paths {
                    let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
                        continue;
                    };
                    let node = match dirs.get(dir) {
                        Some(node) => *node,
                        None => {
                            let node = pane.tree.find(dir);
                            dirs.insert(dir.to_path_buf(), node);
                            node
                        }
                    };
                    let Some(node) = node else { continue };
                    let files = &pane.tree.node(node).files;
                    let Some(idx) = files.iter().position(|f| f.name == name) else {
                        continue;
                    };
                    if files[idx].tagged {
                        already += 1;
                    } else {
                        pane.tree.file_mut(node, idx).tagged = true;
                        tagged += 1;
                    }
                }
                let gone = total - tagged - already;
                let mut note = format!(
                    "{} {} tagged in the tree",
                    info::group(tagged as u64),
                    if tagged == 1 { "file" } else { "files" }
                );
                if already > 0 {
                    note.push_str(&format!(", {} already were", info::group(already as u64)));
                }
                if gone > 0 {
                    note.push_str(&format!(
                        ", {} no longer in the tree",
                        info::group(gone as u64)
                    ));
                }
                note
            }
        };
        if let Some(v) = &mut self.viewer {
            v.note = Some(note);
        }
    }

    /// The seeK box again, with the whole query last run, at its place: to
    /// correct it.
    pub(crate) fn reopen_select_box(&mut self) {
        let Some(back) = self.select_back.take() else {
            return;
        };
        // The folder it started at, if the tree still has it.
        let origin = self
            .tree
            .find(&back.origin)
            .unwrap_or_else(|| self.current());
        let mut seek = crate::seek::Seek::new(back.universe, origin);
        seek.input = self.seek_input(&back.sql);
        self.seek = Some(seek);
        self.seek_search();
    }

    /// Esc while the query of W runs: SQLite is told to stop, and its
    /// thread ends by itself.
    pub(crate) fn stop_select(&mut self) {
        if let Some(job) = self.select_job.take() {
            job.cancel.store(true, std::sync::atomic::Ordering::Relaxed);
            self.message = Some(format!(
                "Query stopped after {:.1} s",
                job.started.elapsed().as_secs_f64()
            ));
        }
    }

    /// W in the table of the list: its SQL filter becomes the list's
    /// condition of W, with AND to the one there was.
    pub(crate) fn list_table_to_list(&mut self) {
        let Some(v) = &mut self.viewer else {
            return;
        };
        let Some(cond) = v.table.as_ref().and_then(|t| t.active_filter.clone()) else {
            v.note = Some("No filter: \\ filters the table, then W takes it to the list".into());
            return;
        };
        let (text, tagged) = match &self.query {
            Some(q) => (format!("({}) AND ({cond})", q.text()), q.tagged()),
            None => (cond, false),
        };
        match self.set_query(&text, tagged) {
            Ok(()) => {
                self.viewer = None;
                self.focus = Focus::Files;
            }
            Err(e) => {
                if let Some(v) = &mut self.viewer {
                    v.note = Some(e);
                }
            }
        }
    }
}
