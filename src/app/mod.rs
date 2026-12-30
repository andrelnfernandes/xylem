//! Application state and command execution.
//!
//! The state of each window (tree, cursors, filespec) lives in [`Pane`];
//! what is global lives here: prompts, questions, ongoing operations and
//! the viewer. `App` gives direct access to the active window (`app.tree`,
//! `app.files`...) via `Deref`.

use std::collections::HashSet;
use std::fs;
use std::io::BufRead;
use std::ops::{Deref, DerefMut};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers, ModifierKeyCode};

use crate::archive::{self, ArchiveItem, ArchiveJob};
use crate::config::{
    self, Choice, Config, CopyPaths, DateFormat, Options, PruneConfirm, Theme, ViewerMaxSize,
};
use crate::editors::Editors;
use crate::git;
use crate::highlight;
use crate::info;
use crate::input::{Command, LineEvent, LineInput};
use crate::keymap::Keymap;
use crate::model::compare::{self, CompareMode};
use crate::model::filespec::{self, DateOrder, Filespec};
use crate::model::rename_mask::{CaseMode, RenameMask};
use crate::model::sort::{Sort, SortKey};
use crate::model::tree::{LogJob, NodeId, ROOT};
use crate::ops::{self, Answer, OpKind, Operation, Side, Source};
pub use crate::pane::{ArchiveContents, FileRef, FileView, Focus, Kbyte, KbyteShow, Pane};
use crate::picker::{Outcome as PickerOutcome, Picker};
use crate::platform;
use crate::search::{self, Pattern, SearchJob, SearchSpec};
use crate::settings::{Outcome, Settings};
use crate::shell::{self, External};
use crate::state::{self, Bookmark, Bookmarks, History};
use crate::term::Terminal;
use crate::viewer::line_filter::LineFilterSpec;
use crate::viewer::{self, Action as ViewerAction, SearchFrom, Viewer};

mod actions;
mod batch_cmd;
pub use batch_cmd::{BatchGuide, BatchPreview, TemplateReading};
mod choose_cmd;
mod commands;
mod compare_cmd;
pub use compare_cmd::{CompareState, CompareView};
mod context_help;
mod context_menu;
pub use context_menu::{ContextMenu, MenuLine};
mod duplicates_cmd;
mod fuzzy_cmd;
pub use fuzzy_cmd::Fuzzy;
mod git_cmd;
mod graft_cmd;
mod hash_cmd;
mod indexes_cmd;
mod mouse;
mod prompts;
mod remote_cmd;
pub use remote_cmd::ConnectFor;
mod remote_edit;
use remote_edit::EditJob;
pub(crate) use remote_edit::RemoteEdit;
mod terminal;
mod usage_cmd;
mod view;
mod views_cmd;
pub use views_cmd::{ScanView, TimelineView};

#[cfg(test)]
mod tests;
#[cfg(test)]
mod views_tests;

pub(crate) use actions::*;
pub(crate) use prompts::*;

pub use prompts::{Confirm, Prompt};
pub use terminal::write_vim_theme;
pub use view::{TaggedView, ViewStart};

/// Directory bookmarks manager state (F11).
#[derive(Debug, Clone, Default)]
pub struct BookmarksView {
    pub selected: usize,
    /// Opened with F11 from the Log, Copy or Move prompt: choosing puts the
    /// place in it, and nothing is changed here.
    pub pick: bool,
    /// The keys of local bookmarks whose folder is gone, checked once when
    /// the list opens (never on a slow mount, nor on a remote machine).
    pub missing: std::collections::BTreeSet<String>,
}

/// An editor running inside Xylem's frame (`editor_in_frame = true`).
pub struct EditorPty {
    pub path: PathBuf,
    /// The program on screen: it has all the keys, Esc included.
    pub program: String,
    pub term: Terminal,
    pub theme_dir: Option<PathBuf>,
    /// A player (P), not an editor.
    pub player: bool,
}

impl Drop for EditorPty {
    fn drop(&mut self) {
        if let Some(dir) = &self.theme_dir {
            // The run's folder stays: see `Terminal`'s drop.
            let _ = fs::remove_dir_all(dir);
        }
    }
}

/// Ongoing read and what to do when it finishes.
pub struct Job {
    pub log: LogJob,
    /// Window whose tree is being read.
    pub pane: usize,
    then: AfterLog,
}

/// `*` on a folder of a cloud mount: its whole listing being asked for.
pub struct CloudLog {
    pub job: crate::rclone::TreeJob,
    pub pane: usize,
    pub id: NodeId,
    /// What to call the remote when it refuses requests.
    pub service: String,
    /// How many refusals make it ask whether to go on.
    pub ask_at: u64,
    /// What to do with the branch once it is in memory.
    pub then: AfterLog,
    /// Reading folder by folder, in case rclone cannot list it.
    pub fallback: LogJob,
}

pub const LOG_SMALLER: &str = "Log smaller folders: * on each one, or + to open them.";

/// Refusals until `*` asks, and again each time after that: a few are normal,
/// and at this point a large Drive is costing minutes.
pub const REFUSALS_TO_ASK: u64 = 100;

/// How long the start screen with the name stays up.
pub const SPLASH: Duration = Duration::from_secs(2);

/// An archive being read in the background (Alt+F5).
pub struct Opening {
    /// The window that opens it.
    pane: usize,
    path: PathBuf,
    listing: crate::archive::Listing<ArchiveContents>,
    /// The progress last shown in the footer.
    shown: String,
}

/// The first bytes of a file on a slow mount, read by a thread for V or
/// for Autoview. Dropped, it stops the thread at its next read.
pub struct ViewRead {
    pub(crate) path: PathBuf,
    pub(crate) load: crate::viewer::LoadOptions,
    /// Ctrl+V: which of the tagged files this is.
    pub(crate) tagged: Option<usize>,
    pub(crate) stop: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub(crate) result: std::sync::mpsc::Receiver<std::io::Result<crate::viewer::Start>>,
}

impl Drop for ViewRead {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

pub(crate) enum AfterLog {
    Refresh,
    OpenBranch(NodeId),
    /// Opens the Branch and compares it with the other window.
    CompareBranch(NodeId, CompareMode),
    /// Asks for confirmation of the Prune of this directory.
    Prune(NodeId),
    /// Opens the Usage view of this branch.
    Usage(NodeId),
    /// Looks for duplicates in this branch.
    Duplicates(NodeId),
    /// The seeK box looks in the branch, now read.
    Seek,
}

/// Which menu the footer shows: the normal one or the Ctrl/Alt commands one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MenuMode {
    #[default]
    Normal,
    Ctrl,
    Alt,
    /// Ctrl+G: the next letter is a Git command.
    Git,
}

/// A whole query of seeK, as it was typed: Esc in its table, an error or no
/// rows open the box again with it, at the same place.
pub struct SelectBack {
    pub sql: String,
    pub universe: crate::seek::Universe,
    /// The folder the box started at.
    pub origin: PathBuf,
}

pub struct App {
    /// One window, or two with the screen split (F8).
    pub panes: Vec<Pane>,
    pub active: usize,
    pub prompt: Option<Prompt>,
    pub confirm: Option<Confirm>,
    /// Message shown until the next key.
    pub message: Option<String>,
    pub job: Option<Job>,
    pub cloud_log: Option<CloudLog>,
    /// Ongoing Ctrl+S.
    pub search_job: Option<SearchJob<FileRef>>,
    /// P / Ctrl+P: floating search box by words.
    pub seek: Option<crate::seek::Seek>,
    /// W with `contains`: the files being read, in the window `.1`; `.2` once
    /// the user said yes to reading them.
    pub content_job: Option<(crate::model::query::ContentJob, usize, bool)>,
    /// W with a SELECT: the query running, in another thread.
    pub select_job: Option<views_cmd::SelectJob>,
    /// H: a file being hashed, in another thread.
    pub hash_job: Option<hash_cmd::HashJob>,
    /// Alt+N in seeK, W: a branch being indexed, in another thread.
    pub index_job: Option<crate::index::IndexJob>,
    /// Alt+N in seeK, F: a catalog of a disk being made, in another thread.
    pub catalog_job: Option<crate::catalog::CatalogJob>,
    /// Alt+N in seeK: the indexes and catalogs there are.
    pub indexes: Option<crate::indexes::Indexes>,
    /// The whole query of seeK last run, to give the box back with it.
    pub select_back: Option<SelectBack>,
    /// Last search term (Ctrl+S and the viewer share it, so that
    /// Space in Ctrl+V continues the search done with Ctrl+S).
    pub search: Option<SearchSpec>,
    /// Batch in the viewer: the preview waiting for Enter.
    pub batch_preview: Option<batch_cmd::BatchPreview>,
    /// Batch in the viewer: being written.
    pub batch_job: Option<viewer::batch::Job>,
    /// How the last line filter was set (regex, case, inverted): the next
    /// one starts the same way.
    pub line_filter: LineFilterSpec,
    pub tagged_view: Option<TaggedView>,
    /// F7: the contents of the selected file next to the list.
    pub autoview: Option<Viewer>,
    /// Alt+D: the analysis running.
    pub duplicates_job: Option<crate::duplicates::Finder>,
    /// Where that analysis started.
    duplicates_root: Option<PathBuf>,
    /// In the cloud, the node of that folder, to read it if the hashes fail.
    duplicates_id: Option<NodeId>,
    /// Why the hashes failed, for the question before reading.
    duplicates_why: Option<String>,
    /// F5: archive being created.
    pub archive_job: Option<ArchiveJob>,
    /// Ongoing Copy/Move/Delete.
    pub op: Option<Operation>,
    /// Files the ongoing copy brings to the temporary folder for `O`, to
    /// open when it ends.
    pub(crate) open_after: Option<Vec<PathBuf>>,
    pub viewer: Option<Viewer>,
    /// J: two files side by side, over everything else.
    pub compare: Option<CompareView>,
    /// Directories that changed on disk and have not been re-read yet.
    pending_changes: HashSet<PathBuf>,
    /// Prompt history, per kind.
    pub history: History,
    /// Directory bookmarks, mapped by key (e.g. "0"-"9", "a"-"z").
    pub bookmarks: Bookmarks,
    /// The queries kept with a title (Ctrl+S in a result; Alt+V, Q lists).
    pub queries: Vec<state::SavedQuery>,
    /// Active bookmarks manager view (F11), if open.
    pub bookmarks_view: Option<BookmarksView>,
    /// Alt+V, S: the Scan of the list, on screen.
    pub scan: Option<ScanView>,
    /// The last Scan, kept when it was left for the list: the same list
    /// opens it again.
    scan_back: Option<ScanView>,
    /// Alt+V, T: the Timeline of the list, on screen.
    pub timeline: Option<TimelineView>,
    /// F1 / Alt+H: the help, over whatever is open (which it leaves as it is).
    pub help: Option<crate::help::Help>,
    /// A remote connection being made, and what it is for.
    pub connecting: Option<(ConnectFor, crate::remote::Connecting)>,
    /// An archive being read, to open when that is done.
    pub opening: Option<Opening>,
    /// V on a slow mount: the file being read, to open when it comes.
    pub view_read: Option<ViewRead>,
    /// `xy --view FILE`: the viewer and nothing else of the program, and
    /// the program ends when the viewer closes (docs/plans/cli-view.md).
    pub view_only: bool,
    /// `xy --view -`: what the header says in place of the path, which is
    /// of a file of Xylem's own. E and the copy of the path are refused.
    pub view_label: Option<String>,
    /// `xy --view FILE +120`: where the viewer starts, once it is open.
    pub view_start: Option<ViewStart>,
    /// Autoview on a slow mount: the file under the cursor, being read.
    pub autoview_read: Option<ViewRead>,
    /// Connections made so far (each gets a folder of its own).
    connections: usize,
    /// Where to save the history on each new entry (no file in tests).
    pub history_file: Option<PathBuf>,
    /// `E` on a remote machine: the edits whose copy is not sent yet.
    pub(crate) remote_edits: Vec<RemoteEdit>,
    /// The edit (its id, see `RemoteEdit`) whose editor is open.
    pub(crate) editing_remote: Option<usize>,
    /// A remote edit's download or send, in the background.
    remote_edit_job: Option<EditJob>,
    /// Remote edits started so far: the next one's id.
    edit_ids: usize,
    /// External program (editor, command) to be run by the main loop,
    /// which hands the terminal over to it.
    pub external: Option<External>,
    /// The remote machine `external` runs on (eXecute in a remote window),
    /// for `after_external` to word ssh's 255 and reread its folders.
    pub(crate) external_remote: Option<std::sync::Arc<crate::remote::Remote>>,
    /// Options from the configuration file.
    pub options: Options,
    /// Root and/or an SSH session: the screen says so. Detected by `main`
    /// only; empty in the tests.
    pub session: crate::session::Session,
    /// Largest part of a file the viewer reads (from `viewer_max_size` and the RAM).
    pub viewer_limit: u64,
    /// The configuration in effect (the config screen starts from it).
    pub config: Config,
    /// Where to save the configuration (no file in tests).
    pub config_file: Option<PathBuf>,
    /// Error reading the file at startup.
    pub config_error: Option<String>,
    pub settings: Option<Settings>,
    /// Directory being deleted by an ongoing Prune.
    pruning: Option<PathBuf>,
    /// A Graft to another disk going on: a copy, then a delete.
    grafting: Option<graft_cmd::Grafting>,
    /// Create archive with F4: once checked, delete what went in (to trash
    /// or not).
    pub(crate) archive_delete: Option<bool>,
    /// What came before the operation going on, said before its summary
    /// (the archive that a move into it created).
    op_note: Option<String>,
    /// Tests only: Graft takes every destination as another disk.
    #[cfg(test)]
    pub(crate) graft_other_disk: bool,
    /// Files or directories trashed during the session, for Oops restoration.
    pub last_trashed: Vec<PathBuf>,
    pub keymap: Keymap,
    /// The `[editors]` table: which editor E uses for each file.
    pub editors: Editors,
    /// The `[players]` table: which program P plays each file with.
    pub players: crate::players::Players,
    pub should_quit: bool,
    /// Until when the start screen with the name stays up (the option `splash`).
    pub splash: Option<Instant>,
    /// The look for a new version (docs/plans/update-check.md).
    pub update: Option<crate::update::UpdateCheck>,
    /// Whether to ask, once the start screen is gone, if Xylem may look for
    /// new versions.
    pub ask_update: bool,
    /// The fetch the check uses, and where it keeps its date (others in the
    /// tests).
    pub update_fetch: crate::update::FetchFn,
    pub update_state: Option<PathBuf>,
    /// Alt+Q: the directory for the shell to go to on exit.
    pub quit_dir: Option<PathBuf>,
    /// `xy --chooser-file`: Xylem picks files for another program.
    pub chooser: Option<crate::chooser::Chooser>,
    /// What Enter chose, written by `main` on the way out. Any command but
    /// Choose empties it, so that a quit declined at its question and a Q
    /// later never hand over that old choice.
    pub chosen: Option<Vec<PathBuf>>,
    /// Ctrl/Alt currently pressed (only on terminals that report it).
    pub held: Option<MenuMode>,
    /// Menu chosen with F4 (or F9); the next letter receives that modifier.
    pub sticky: MenuMode,
    /// Git status of the files on screen (when `git` is on).
    pub git_status: std::rc::Rc<std::cell::RefCell<git::StatusCache>>,
    /// F2 in a prompt that asks for a folder.
    pub picker: Option<Picker>,
    /// What Ctrl+← took off the Treespec path, the last one on top, for
    /// Ctrl+→ to bring back.
    pub treespec_back: Vec<String>,
    /// Alt+X: the shell of the built-in terminal, alive even while hidden.
    pub terminal: Option<Terminal>,
    /// The terminal is on screen and receives the keys.
    pub terminal_focus: bool,
    /// Alt+Z: the terminal takes the whole screen, instead of the bottom.
    pub terminal_full: bool,
    /// The tagged files last put in the shell's `$XY_TAGGED`.
    terminal_tagged: Vec<PathBuf>,
    /// Last directory of the terminal's shell seen, for the tree to follow it.
    terminal_cwd: Option<PathBuf>,
    /// The machine of the terminal on screen (`None`: this one), and the
    /// terminals of the other machines, still running while hidden.
    terminal_host: Option<String>,
    parked_terminals: Vec<(
        Option<String>,
        Terminal,
        Option<std::sync::Arc<crate::remote::Remote>>,
    )>,
    /// The remote machine of the terminal on screen: keeps its connection
    /// (which the terminal's ssh shares) and maps its paths.
    terminal_remote: Option<std::sync::Arc<crate::remote::Remote>>,
    /// Editor running inside Xylem's frame (`editor_in_frame = true`).
    pub editor_pty: Option<EditorPty>,
    /// The program in `external` is a player (P): framed, it says so and
    /// changes no file.
    pub playing: bool,
    /// The player has the whole terminal (Alt+P), not the frame.
    pub playing_whole: bool,
    /// What each part of the last frame drawn is, for the mouse.
    pub hits: crate::mouse::HitMap,
    /// The last click, for a double click.
    pub(crate) last_click: Option<mouse::LastClick>,
    /// What the left button is dragging.
    pub(crate) drag: Option<mouse::Drag>,
    /// The context menu (right button, Menu key, Shift+F10).
    pub context_menu: Option<ContextMenu>,
}

/// The active window.
impl Deref for App {
    type Target = Pane;

    fn deref(&self) -> &Pane {
        &self.panes[self.active]
    }
}

impl DerefMut for App {
    fn deref_mut(&mut self) -> &mut Pane {
        &mut self.panes[self.active]
    }
}

/// How long a log runs before the screen comes back to show its progress. The
/// keys wait while it runs, so a test on a busy machine must not lose them: its
/// small trees get all the time they need.
#[cfg(not(test))]
const JOB_FIRST_STEP: Duration = Duration::from_millis(30);
#[cfg(test)]
const JOB_FIRST_STEP: Duration = Duration::from_secs(60);

impl App {
    pub fn new(root: PathBuf) -> Self {
        let git_status = std::rc::Rc::new(std::cell::RefCell::new(git::StatusCache::default()));
        let mut pane = Pane::new(root);
        pane.git_status = Some(git_status.clone());
        pane.git_enabled = true;
        App {
            panes: vec![pane],
            active: 0,
            prompt: None,
            confirm: None,
            message: None,
            job: None,
            cloud_log: None,
            search_job: None,
            seek: None,
            content_job: None,
            index_job: None,
            catalog_job: None,
            indexes: None,
            select_back: None,
            select_job: None,
            hash_job: None,
            search: None,
            batch_preview: None,
            batch_job: None,
            line_filter: LineFilterSpec::default(),
            tagged_view: None,
            autoview: None,
            duplicates_job: None,
            duplicates_root: None,
            duplicates_id: None,
            duplicates_why: None,
            archive_job: None,
            op: None,
            open_after: None,
            viewer: None,
            compare: None,
            pending_changes: HashSet::new(),
            history: History::new(),
            bookmarks: Bookmarks::new(),
            queries: Vec::new(),
            bookmarks_view: None,
            scan: None,
            scan_back: None,
            timeline: None,
            help: None,
            connecting: None,
            opening: None,
            view_read: None,
            view_only: false,
            view_label: None,
            view_start: None,
            autoview_read: None,
            connections: 0,
            history_file: None,
            remote_edits: Vec::new(),
            editing_remote: None,
            remote_edit_job: None,
            edit_ids: 0,
            external: None,
            external_remote: None,
            options: Options::default(),
            session: crate::session::Session::default(),
            viewer_limit: ViewerMaxSize::default().bytes(platform::memory().map(|m| m.total)),
            config: Config::default(),
            config_file: None,
            config_error: None,
            settings: None,
            pruning: None,
            grafting: None,
            archive_delete: None,
            op_note: None,
            #[cfg(test)]
            graft_other_disk: false,
            last_trashed: Vec::new(),
            keymap: Keymap::default(),
            editors: Editors::default(),
            players: Default::default(),
            should_quit: false,
            splash: None,
            update: None,
            ask_update: false,
            update_fetch: crate::update::fetch_with_curl,
            update_state: None,
            quit_dir: None,
            chooser: None,
            chosen: None,
            held: None,
            sticky: MenuMode::Normal,
            git_status,
            picker: None,
            treespec_back: Vec::new(),
            terminal: None,
            terminal_focus: false,
            terminal_full: false,
            terminal_tagged: Vec::new(),
            terminal_cwd: None,
            terminal_host: None,
            parked_terminals: Vec::new(),
            terminal_remote: None,
            editor_pty: None,
            playing: false,
            playing_whole: false,
            hits: crate::mouse::HitMap::default(),
            last_click: None,
            drag: None,
            context_menu: None,
        }
    }

    pub fn is_split(&self) -> bool {
        self.panes.len() > 1
    }

    /// The other window, when the screen is split.
    pub fn other(&self) -> Option<&Pane> {
        self.is_split().then(|| &self.panes[1 - self.active])
    }

    /// Applies the configuration: options, keys, formats and theme. Used at
    /// startup and when the config screen saves.
    pub fn apply_config(&mut self, config: &Config) -> Result<(), String> {
        let mut keymap = Keymap::from_config(&config.keys, &config.options)?;
        if let Some(chooser) = &self.chooser {
            keymap.bind_choose(chooser.dir);
        }
        let theme = Theme::from_config(config)?;
        let editors = Editors::from_config(&config.editors)?;
        let players = crate::players::Players::from_config(&config.players)?;
        self.keymap = keymap;
        self.editors = editors;
        self.players = players;
        highlight::set_xt_theme(&config.theme, theme.background);
        highlight::set_enabled(config.options.syntax_highlight);
        config::set_theme(theme);
        config::set_formats(config.options.formats());
        self.options = config.options.clone();
        // Trust may have changed: nothing read under the old one stays.
        self.git_status.borrow_mut().invalidate();
        self.viewer_limit = config
            .options
            .viewer_max_size
            .bytes(platform::memory().map(|m| m.total));
        self.config = config.clone();
        for pane in &mut self.panes {
            pane.git_enabled = config.options.git;
            let hidden_changed = pane.tree.show_hidden != config.options.show_hidden;
            pane.tree.show_hidden = config.options.show_hidden;
            if hidden_changed {
                pane.after_change();
            }
        }
        Ok(())
    }

    /// F3 on the config screen: saves (keeping the file's comments)
    /// and applies immediately.
    pub(crate) fn save_settings(&mut self, config: Config) {
        let before = (self.options.reading_stats, self.options.reading_titles);
        let (stats, titles) = (config.options.reading_stats, config.options.reading_titles);
        if let Some(path) = &self.config_file
            && let Err(e) = config.save(path)
        {
            if let Some(s) = &mut self.settings {
                s.message = Some(format!("Cannot save: {e}"));
            }
            return;
        }
        match self.apply_config(&config) {
            Ok(()) => {
                self.settings = None;
                self.message = Some(match &self.config_file {
                    Some(path) => format!("Configuration saved to {}", path.display()),
                    None => "Configuration applied".into(),
                });
                self.reading_options_changed(before.0 && !stats, before.1 && !(titles && stats));
                match config.options.check_updates {
                    Some(true) if crate::update::ENABLED => self.check_for_updates(),
                    Some(true) => {}
                    _ => self.update = None,
                }
            }
            Err(e) => {
                if let Some(s) = &mut self.settings {
                    s.message = Some(format!("Cannot apply: {e}"));
                }
            }
        }
    }

    /// The time read or the titles of the books turned off in F12: the
    /// titles go at once (they say what is read); the time read, if the user
    /// says so.
    fn reading_options_changed(&mut self, stats_off: bool, titles_off: bool) {
        let mut store = crate::reading::load();
        if titles_off && store.books.iter().any(|b| b.title.is_some()) {
            store.clear_titles();
            if let Err(e) = crate::reading::save(&store) {
                self.message = Some(format!("Cannot forget the titles of the books: {e}"));
            }
        }
        let n = store.with_stats();
        if stats_off && n > 0 {
            let books = if n == 1 {
                "1 book".to_string()
            } else {
                format!("{n} books")
            };
            self.ask(
                ConfirmKind::DeleteReadingTime(n),
                format!("Delete the reading time of {books}?"),
            );
        }
    }

    /// Order of dates typed in the Filespec: that of the configured format.
    pub(crate) fn date_order(&self) -> DateOrder {
        match self.options.date_format {
            DateFormat::Iso => DateOrder::Ymd,
            DateFormat::Dmy => DateOrder::Dmy,
            DateFormat::Mdy => DateOrder::Mdy,
        }
    }

    /// Directories to watch on disk: the current ones of each window (excluding
    /// archives).
    pub fn watched_dirs(&self) -> HashSet<PathBuf> {
        self.panes
            .iter()
            .filter(|p| p.archive.is_none() && p.remote.is_none())
            // Adding a watch on a cloud mount waits for the network, and what
            // changes elsewhere would not be seen anyway.
            .filter(|p| !p.tree.reads_slowly(&p.current_path()))
            .map(Pane::current_path)
            .collect()
    }

    /// Disk change notices. They are applied as soon as nothing is
    /// in progress (at the end of a Copy, the directories are re-read
    /// anyway). Returns whether the screen changed.
    pub fn fs_changed(&mut self, dirs: impl IntoIterator<Item = PathBuf>) -> bool {
        self.pending_changes.extend(dirs);
        if self.pending_changes.is_empty() || self.busy() || self.op.is_some() {
            return false;
        }
        let dirs: Vec<PathBuf> = self.pending_changes.drain().collect();
        self.rescan_everywhere(&dirs);
        true
    }

    /// Closes the start screen once its time is up.
    pub fn splash_tick(&mut self, now: Instant) {
        if self.splash.is_some_and(|until| now >= until) {
            self.splash = None;
        }
    }

    /// At the start: look for a new version, ask whether to, or neither.
    pub fn start_update_check(&mut self, decision: crate::update::Decision) {
        use crate::update::Decision;
        match decision {
            Decision::Check => self.check_for_updates(),
            Decision::Ask => self.ask_update = true,
            Decision::DontCheck => {}
        }
    }

    fn check_for_updates(&mut self) {
        if self.update.is_none() {
            let check =
                crate::update::UpdateCheck::start(self.update_state.clone(), self.update_fetch);
            self.update = Some(check);
            self.tell_newer_version();
        }
    }

    /// The question, once nothing else is on the screen; the thread's
    /// answer, when it comes.
    pub fn update_tick(&mut self) {
        if self.ask_update
            && self.splash.is_none()
            && self.confirm.is_none()
            && self.prompt.is_none()
            && self.settings.is_none()
            && self.connecting.is_none()
        {
            self.ask_update = false;
            self.ask(
                ConfirmKind::CheckUpdates,
                "Look for a new version of Xylem once a day? Only the version number is \
                 fetched, from andrelnfernandes.github.io; F12 changes this"
                    .into(),
            );
        }
        if self.update.as_mut().is_some_and(|u| u.poll()) {
            self.tell_newer_version();
        }
    }

    /// A newer version known: said once, unless something else is being said.
    fn tell_newer_version(&mut self) {
        if let Some(newer) = self.update.as_ref().and_then(|u| u.newer())
            && self.message.is_none()
        {
            self.message = Some(format!(
                "Xylem {newer} is out: {}",
                crate::update::RELEASES_URL
            ));
        }
    }

    /// The answer to the question: kept in the configuration file; if it
    /// cannot be written, it holds for this run only.
    pub(crate) fn answer_update_question(&mut self, yes: bool) {
        let mut config = self.config.clone();
        config.options.check_updates = Some(yes);
        let saved = match (&self.config_file, &self.config_error) {
            (Some(_), Some(_)) => Err("the file has errors".to_string()),
            (Some(path), None) => config.save(path),
            (None, _) => Err("no configuration folder".to_string()),
        };
        self.options.check_updates = Some(yes);
        self.config.options.check_updates = Some(yes);
        if let Err(e) = saved {
            self.message = Some(format!(
                "Not saved ({e}): the answer holds until Xylem closes"
            ));
        } else if !yes {
            self.message = Some("Xylem will not look for new versions (F12 changes this)".into());
        }
        if yes {
            self.check_for_updates();
        }
    }

    /// Work going on other than the search box's.
    fn busy_without_box(&self) -> bool {
        self.job.is_some()
            || self.cloud_log.is_some()
            || self.batch_job.is_some()
            || self.search_job.is_some()
            || self.content_job.as_ref().is_some_and(|(_, _, go)| *go)
            || self.index_job.is_some()
            || self.catalog_job.is_some()
            || self.select_job.is_some()
            || self.hash_job.is_some()
            || self.archive_job.is_some()
            || self.duplicates_job.is_some()
            || self.op.as_ref().is_some_and(|op| op.conflict.is_none())
    }

    /// There is ongoing work that does not depend on the user.
    pub fn busy(&self) -> bool {
        self.remote_edit_job.is_some() || self.busy_others()
    }

    /// Ongoing work other than a remote edit's.
    fn busy_others(&self) -> bool {
        self.busy_without_box()
            || self.scan.as_ref().is_some_and(ScanView::running)
            || self.fuzzy_running()
            || self
                .seek
                .as_ref()
                .is_some_and(crate::seek::Seek::wants_tick)
    }

    /// The menu that shows while a key is held, from which of Ctrl and Alt
    /// are down (where the terminal cannot say, as on Windows). Both down is
    /// AltGr on many keyboards, sent as Ctrl+Alt: no menu, so typing with it
    /// does not flash one.
    #[cfg_attr(all(not(windows), not(test)), expect(dead_code))]
    pub fn held_menu(ctrl: bool, alt: bool) -> Option<MenuMode> {
        match (ctrl, alt) {
            (true, false) => Some(MenuMode::Ctrl),
            (false, true) => Some(MenuMode::Alt),
            _ => None,
        }
    }

    /// Menu to show in the footer.
    pub fn menu_mode(&self) -> MenuMode {
        self.held.unwrap_or(self.sticky)
    }

    /// Advances the ongoing work by at most `budget`.
    pub fn tick(&mut self, budget: Duration) {
        // A remote edit's thread works by itself: only its end is looked at,
        // with a little wait when nothing else goes on.
        if self.remote_edit_job.is_some() {
            self.poll_remote_edit();
            if self.remote_edit_job.is_some() && !self.busy_others() {
                std::thread::sleep(budget.min(Duration::from_millis(20)));
                return;
            }
        }
        // The fuzzy find first, and without returning, as the search box: it
        // takes most of the budget, and what goes on behind it goes on too.
        if let Some(wait) = self.fuzzy_tick(budget * 4 / 5)
            && !self.busy_without_box()
            && self.seek.is_none()
        {
            std::thread::sleep(wait.min(budget));
            return;
        }
        // The seeK box first, and without returning: a log or a copy going
        // on behind it goes on too.
        if let Some(seek) = &mut self.seek {
            #[cfg(not(test))]
            const DEBOUNCE: Duration = Duration::from_millis(150);
            #[cfg(test)]
            const DEBOUNCE: Duration = Duration::ZERO;

            if seek.stale() && self.job.is_none() && self.cloud_log.is_none() {
                let waited = seek.last_edit.elapsed();
                // The whole disk is walked again for each search: a longer
                // pause in the typing first.
                let pause = if seek.universe == crate::seek::Universe::Disk {
                    DEBOUNCE * 4
                } else {
                    DEBOUNCE
                };
                if waited >= pause {
                    self.seek_search();
                } else if !self.busy_without_box() {
                    // Nothing else to do: wait for the pause in the typing
                    // instead of spinning.
                    std::thread::sleep((pause - waited).min(budget));
                    return;
                }
            }
            let mut apply = false;
            if let Some(seek) = &mut self.seek {
                seek.step(budget, &self.panes[self.active]);
                if seek.apply_when_done && seek.done() {
                    // Nothing found: the box stays, saying why.
                    seek.apply_when_done = false;
                    apply = !seek.results.is_empty();
                }
            }
            if apply {
                self.apply_seek();
            }
        }
        // The Scan's thread works by itself, and nothing else waits on it.
        if self.scan.as_ref().is_some_and(ScanView::running) {
            self.scan_tick(budget);
        }
        if self.batch_job.is_some() {
            self.batch_tick(budget);
            return;
        }
        if self.duplicates_job.is_some() {
            self.duplicates_tick(budget);
            return;
        }
        if self.cloud_log.is_some() {
            self.cloud_log_tick(budget);
            return;
        }
        if let Some(job) = &mut self.archive_job {
            job.step(budget);
            if job.is_done() {
                let job = self.archive_job.take().unwrap();
                let delete = self.archive_delete.take();
                let replaced = if job.adds() {
                    String::new()
                } else if job.replaces() {
                    ", in place of the old one".to_string()
                } else {
                    String::new()
                };
                let (adds, kept_old, replaced_old, unlisted) =
                    (job.adds(), job.copied, job.replaced, job.unlisted);
                let (count, errors) = (job.total() - job.errors.len(), job.errors.clone());
                // A move deletes only what is still as it was read.
                let (same, changed) = match delete {
                    Some(_) => job.unchanged(),
                    None => (Vec::new(), job.changed.clone()),
                };
                let dest = match job.finish() {
                    Ok(dest) => dest,
                    Err(e) => {
                        let kept = if delete.is_some() {
                            "; nothing was deleted"
                        } else {
                            ""
                        };
                        self.message = Some(format!("Cannot create archive: {e}{kept}"));
                        return;
                    }
                };
                if let Some(dir) = dest.parent() {
                    self.rescan_everywhere(&[dir]);
                }
                let files = if count == 1 { "file" } else { "files" };
                let mut m = if adds {
                    let entries = if kept_old == 1 { "entry" } else { "entries" };
                    let mut m = format!(
                        "Added {count} {files} to {}, with its {kept_old} {entries}",
                        dest.display()
                    );
                    if replaced_old > 0 {
                        m.push_str(&format!(
                            ". {replaced_old} replaced by a new file of the same name"
                        ));
                    }
                    if unlisted > 0 {
                        m.push_str(&format!(
                            ". Kept {unlisted} entries Xylem does not list (.. or absolute names)"
                        ));
                    }
                    m
                } else {
                    format!("Archived {count} {files} into {}{replaced}", dest.display())
                };
                if let Some(e) = errors.first() {
                    m.push_str(&format!(". {} errors, first: {e}", errors.len()));
                }
                if let Some(name) = changed.first() {
                    let why = match delete {
                        Some(_) => "kept, changed while archiving",
                        None => "changed while being read",
                    };
                    m.push_str(&format!(". {} {why}, first: {name}", changed.len()));
                }
                match delete {
                    Some(to_trash) if !same.is_empty() => {
                        let sources = same
                            .into_iter()
                            .map(|(path, size)| ops::Source { path, size })
                            .collect();
                        self.op_note = Some(m);
                        self.start_op(Operation::delete(sources, to_trash));
                    }
                    _ => self.message = Some(m),
                }
            }
            return;
        }
        if self.hash_job.is_some() {
            self.hash_tick();
            // The thread works by itself: only a little wait here.
            if self.hash_job.is_some() {
                std::thread::sleep(budget.min(Duration::from_millis(20)));
            }
            return;
        }
        if self.select_job.is_some() {
            self.select_tick();
            // The thread works by itself: only a little wait here.
            if self.select_job.is_some() {
                std::thread::sleep(budget.min(Duration::from_millis(20)));
            }
            return;
        }
        if let Some(job) = &self.index_job {
            match job.poll() {
                Some(result) => self.finish_index(result),
                // The thread works by itself: only a little wait here.
                None => std::thread::sleep(budget.min(Duration::from_millis(20))),
            }
            return;
        }
        if let Some(job) = &self.catalog_job {
            match job.poll() {
                Some(result) => self.finish_catalog(result),
                None => std::thread::sleep(budget.min(Duration::from_millis(20))),
            }
            return;
        }
        if self.content_job.as_ref().is_some_and(|(_, _, go)| *go) {
            self.content_tick(budget);
            return;
        }
        if let Some(job) = &mut self.search_job {
            let pane = &mut self.panes[self.active];
            for (f, found) in job.step(budget) {
                if !found {
                    pane.tree.file_mut(f.dir, f.idx).tagged = false;
                }
            }
            if job.is_done() {
                self.message = Some(job.summary());
                self.search_job = None;
            }
            return;
        }
        if let Some(op) = &mut self.op {
            op.step(budget);
            if op.is_done() {
                self.finish_op("");
            }
            return;
        }
        let Some(job) = &mut self.job else { return };
        let pane = &mut self.panes[job.pane];
        pane.tree.run_job(&mut job.log, budget);
        if !job.log.is_done() {
            return;
        }
        let Some(job) = self.job.take() else { return };
        self.after_log(job.pane, job.then);
    }

    /// The branch is in memory: what it was read for.
    fn after_log(&mut self, pane: usize, then: AfterLog) {
        let window = &mut self.panes[pane];
        window.refresh_rows(window.current());
        match then {
            AfterLog::OpenBranch(id) => window.set_view(FileView::Branch(id)),
            AfterLog::CompareBranch(id, mode) => {
                window.set_view(FileView::Branch(id));
                self.compare(mode);
            }
            AfterLog::Prune(id) => {
                window.refresh_files();
                self.prepare_prune(id);
            }
            AfterLog::Refresh => window.refresh_files(),
            AfterLog::Usage(id) => window.usage = Some(crate::usage::UsageView::new(id)),
            AfterLog::Duplicates(id) => self.duplicates_logged(id),
            AfterLog::Seek => {
                window.refresh_files();
                if let Some(seek) = &mut self.seek {
                    seek.loading = false;
                    seek.invalidate();
                }
            }
        }
    }

    /// `*`: logs and expands the branch.
    pub(crate) fn expand_all(&mut self) {
        let id = self.current();
        self.log_branch(id, LogJob::new(id, true), AfterLog::Refresh);
    }

    /// Reads a branch for Branch, Usage and Compare: nothing to do if it is
    /// all in memory.
    pub(crate) fn log_for_view(&mut self, id: NodeId, log: LogJob, then: AfterLog) {
        if self.tree.branch_read(id) {
            self.start_job(log, then);
        } else {
            self.log_branch(id, log, then);
        }
    }

    /// `path` is in a folder mounted by rclone, in a window on this machine
    /// and outside an archive.
    pub(crate) fn on_rclone(&self, path: &Path) -> bool {
        self.archive.is_none()
            && self.remote.is_none()
            && crate::info::mount_of(path).is_some_and(|m| crate::rclone::of(&m).is_some())
    }

    /// Reads the branch of `id` with `log`. On a cloud mount, asks for it
    /// all at once instead of folder by folder.
    fn log_branch(&mut self, id: NodeId, log: LogJob, then: AfterLog) {
        let path = self.tree.path(id);
        if self.archive.is_none()
            && self.remote.is_none()
            && let Some(mount) = crate::info::mount_of(&path)
            && let Some(remote) = crate::rclone::of(&mount)
            && let Some(spec) = crate::rclone::spec_of(&remote.spec, &mount.point, &path)
        {
            let service = remote
                .service
                .clone()
                .unwrap_or_else(|| "The service".to_string());
            self.cloud_log = Some(CloudLog {
                service,
                ask_at: REFUSALS_TO_ASK,
                job: crate::rclone::TreeJob::start(
                    "rclone",
                    remote.service.as_deref() == Some("Google Drive"),
                    spec,
                    path,
                ),
                pane: self.active,
                id,
                then,
                fallback: log,
            });
            return;
        }
        self.start_job(log, then);
    }

    fn cloud_log_tick(&mut self, budget: Duration) {
        let Some(log) = &self.cloud_log else { return };
        // Nothing to do here but wait: the thread does the reading.
        let refused = log.job.progress.refused.load(Ordering::Relaxed);
        let Some(result) = log.job.poll() else {
            if refused >= log.ask_at && self.confirm.is_none() {
                let q = format!(
                    "{} refused {refused} requests. Keep trying, or stop and log smaller folders?",
                    log.service
                );
                self.ask_options(ConfirmKind::KeepListing, q, &["Keep trying", "Stop"]);
            }
            std::thread::sleep(budget.min(Duration::from_millis(20)));
            return;
        };
        let Some(log) = self.cloud_log.take() else {
            return;
        };
        let (pane, id, service) = (log.pane, log.id, log.service);
        // Whatever was being asked no longer matters.
        if self
            .confirm
            .as_ref()
            .is_some_and(|c| matches!(c.kind, ConfirmKind::KeepListing))
        {
            self.confirm = None;
        }
        match result {
            Ok(listing) => {
                let window = &mut self.panes[pane];
                window.tree.fill(id, listing, log.fallback.expands());
                window.refresh_files();
                self.after_log(pane, log.then);
            }
            // Reading each folder would only be refused more.
            Err(why) if refused > 0 || why.contains("Error 403") => {
                self.message = Some(format!("{service} refused the listing. {LOG_SMALLER}"));
            }
            // Slower, but it reads what the mount shows.
            Err(why) => {
                self.message = Some(format!(
                    "Reading folder by folder: {}",
                    crate::bidi::escape(&why)
                ));
                self.job = Some(Job {
                    log: log.fallback,
                    pane,
                    then: log.then,
                });
            }
        }
    }

    /// Puts on screen what the windows read in the background.
    pub fn apply_reads(&mut self) {
        let waiting = self.tree.reading();
        for pane in &mut self.panes {
            pane.apply_reads();
        }
        // The Treespec stopped at a folder being read: goes on with what
        // is typed.
        if waiting
            && let Some(Prompt {
                kind: PromptKind::Treespec { .. },
                input,
                ..
            }) = &self.prompt
        {
            let text = input.text.clone();
            self.treespec_follow(&text);
        }
        if let Some(picker) = &mut self.picker {
            picker.apply_reads();
        }
    }

    /// A window is waiting for folders being read in the background.
    pub fn reading(&self) -> bool {
        self.panes.iter().any(|p| p.tree.reading())
            || self.picker.as_ref().is_some_and(Picker::reading)
    }

    pub(crate) fn start_job(&mut self, log: LogJob, then: AfterLog) {
        self.job = Some(Job {
            log,
            pane: self.active,
            then,
        });
        // Small branches finish immediately, without flashing the progress message.
        self.tick(JOB_FIRST_STEP);
    }

    pub(crate) fn start_op(&mut self, op: Operation) {
        self.op = Some(op);
        self.tick(Duration::from_millis(30));
    }

    /// End (or cancellation) of an operation: re-reads the affected directories.
    pub(crate) fn finish_op(&mut self, prefix: &str) {
        let Some(op) = self.op.take() else { return };
        // A step of a Graft to another disk: it says what comes next.
        if let Some(grafting) = self.grafting.take() {
            return self.graft_next(grafting, op, !prefix.is_empty());
        }
        if op.to_trash && !op.trashed.is_empty() {
            self.last_trashed = op.trashed.clone();
        }
        self.rescan_everywhere(&op.touched_dirs());
        for pane in &mut self.panes {
            if let Some(view) = &mut pane.duplicates {
                view.drop_missing();
            }
        }
        // After a Prune, the cursor goes to the parent directory.
        if let Some(root) = self.pruning.take()
            && let Some(parent) = root.parent()
        {
            self.goto(parent);
        }
        let note = self.op_note.take().map(|n| n + ". ").unwrap_or_default();
        self.message = Some(format!("{prefix}{note}{}", op.summary()));
        if let Some(note) = self.duplicates.as_ref().and_then(|v| v.after_delete())
            && let Some(m) = &mut self.message
        {
            m.push_str(&note);
        }
        if let Some(copies) = self.open_after.take() {
            let ready = copies.into_iter().filter(|c| c.exists()).collect();
            self.open_paths(ready, &op.errors);
        }
    }

    /// Re-reads `dirs` in all windows (both may show the same place).
    pub(crate) fn rescan_everywhere<P: AsRef<Path>>(&mut self, dirs: &[P]) {
        for pane in &mut self.panes {
            pane.rescan_paths(dirs);
        }
        self.git_status.borrow_mut().invalidate();
    }

    /// F8: splits the screen into two windows, or goes back to one. The new window
    /// starts at the same root and directory as the current one.
    fn toggle_split(&mut self) {
        if self.is_split() {
            let keep = self.panes.swap_remove(self.active);
            self.panes = vec![keep];
            self.active = 0;
            return;
        }
        // From a remote machine, the new window shows this one, where Xylem
        // started: local on one side, remote on the other.
        if self.remote.is_some() {
            let here = std::env::current_dir()
                .ok()
                .or_else(platform::home_dir)
                .unwrap_or_else(|| PathBuf::from("/"));
            let mut pane = self.new_pane(here);
            pane.sort = self.sort;
            pane.display = self.display;
            self.panes.push(pane);
            return;
        }
        // Inside an archive, the new window shows the disk.
        let base = self.outer.as_deref().unwrap_or(self);
        let mut pane = self.new_pane(base.tree.path(ROOT));
        pane.sort = self.sort;
        pane.display = self.display;
        pane.goto(&base.current_path());
        self.panes.push(pane);
    }

    /// A new window (F8, Log) rooted at `root`, with the options that
    /// apply to every window (show hidden files).
    pub(crate) fn new_pane(&self, root: PathBuf) -> Pane {
        let mut pane = Pane::new(root);
        pane.git_status = Some(self.git_status.clone());
        pane.git_enabled = self.options.git;
        if pane.tree.show_hidden != self.options.show_hidden {
            pane.tree.show_hidden = self.options.show_hidden;
            pane.after_change();
        }
        pane
    }
}
