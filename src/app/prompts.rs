use super::*;
use crate::viewer::ViewMode;

/// Text field open in the footer.
pub struct Prompt {
    pub label: String,
    pub input: LineInput,
    pub(crate) kind: PromptKind,
}

pub(crate) enum PromptKind {
    Filespec,
    /// Duplicates: where to write the list.
    ExportDuplicates,
    /// H: the hash to check the file at this path against.
    Hash(PathBuf),
    Transfer {
        kind: OpKind,
        sources: Vec<Source>,
        tagged: bool,
        /// Recreate each file's path at the destination, from the base
        /// of `mode` (Alt+C / Alt+M; F6 toggles, F7 changes the mode).
        paths: bool,
        mode: CopyPaths,
        bases: PathBases,
    },
    RenameFile(PathBuf),
    RenameDir(NodeId),
    RenameTagged {
        sources: Vec<Source>,
        case_mode: CaseMode,
    },
    MakeDir(NodeId),
    /// Alt+G: where the branch of this directory goes.
    Graft(NodeId),
    Chmod(Vec<PathBuf>),
    Log,
    /// J: the file to compare `left` with, `(window, path, size)`.
    CompareWith {
        left: (usize, PathBuf, u64),
    },
    Execute,
    /// Ctrl+S: terms to search for in the tagged files, with AND, OR, NOT
    /// (F2 and F4 change the options).
    SearchTagged {
        spec: SearchSpec,
    },
    /// Search inside the viewer.
    ViewerSearch {
        spec: SearchSpec,
        forward: bool,
        from: SearchFrom,
    },
    /// Treespec: the tree cursor follows what is typed; Esc goes back
    /// to `origin`.
    Treespec {
        origin: NodeId,
    },
    /// `|`: the fuzzy find, with its search going on.
    Fuzzy(Box<Fuzzy>),
    /// New date: date and time for these paths.
    NewDate(Vec<PathBuf>),
    /// Batch: first the file to create, then the line mask.
    BatchFile,
    BatchMask {
        file: PathBuf,
    },
    /// F5: name of the archive to create from these files.
    /// What to put in it, the name offered (F2 on the empty line), and
    /// whether the files are deleted once checked in the archive (F4).
    CreateArchive(Vec<ArchiveItem>, String, bool),
    /// Confirmation of a Prune: the typed text must be `word`.
    Prune {
        root: PathBuf,
        word: String,
        files: Vec<Source>,
        dirs: Vec<PathBuf>,
    },
    /// Quick jump to a directory bookmark (').
    BookmarkJump,
    /// Set a directory bookmark for the current directory (Ctrl+F11).
    BookmarkSet,
    /// The name of this bookmark (F2 in the manager).
    BookmarkName(String),
    /// Goto line in the viewer (g / :).
    ViewerGoto,
    /// SQL filter in the viewer (WHERE ... / query).
    ViewerSqlFilter,
    /// Batch in the viewer: first the file to create, then the line mask.
    ViewerBatchFile,
    ViewerBatchMask {
        file: PathBuf,
        guide: BatchGuide,
    },
    /// Line filter in the viewer's text mode (F2, F3 and F4 change the options).
    ViewerLineFilter {
        spec: LineFilterSpec,
    },
    /// A question from ssh while connecting: a password (`secret`, shown
    /// masked) or a yes/no.
    Askpass {
        secret: bool,
    },
    /// The password of a PDF in the viewer: shown masked, kept in no
    /// history.
    PdfPassword,
    /// Ctrl+S in the result of a query: the title to keep `sql` under.
    QueryTitle {
        sql: String,
    },
}

impl PromptKind {
    /// Prompts of the same kind share history (↑/↓).
    fn history_key(&self) -> Option<&'static str> {
        Some(match self {
            PromptKind::Filespec => "filespec",
            PromptKind::ExportDuplicates => "export",
            // One list of places: those logged and those copied or moved to.
            PromptKind::Transfer { .. } | PromptKind::Log | PromptKind::Graft(_) => PLACES,
            PromptKind::Treespec { .. } => "treespec",
            PromptKind::CompareWith { .. } => "compare_with",
            PromptKind::NewDate(_) => "date",
            PromptKind::BatchFile | PromptKind::ViewerBatchFile => "batch_file",
            PromptKind::BatchMask { .. } | PromptKind::ViewerBatchMask { .. } => "batch_mask",
            PromptKind::CreateArchive(..) => "archive",
            PromptKind::Execute => "execute",
            PromptKind::MakeDir(_) => "mkdir",
            PromptKind::RenameTagged { .. } => "rename_mask",
            PromptKind::SearchTagged { .. } | PromptKind::ViewerSearch { .. } => "search",
            PromptKind::ViewerGoto => "goto",
            PromptKind::ViewerSqlFilter => "sql_filter",
            PromptKind::ViewerLineFilter { .. } => "line_filter",
            PromptKind::Chmod(_) => "chmod",
            PromptKind::RenameFile(_)
            | PromptKind::RenameDir(_)
            | PromptKind::Prune { .. }
            | PromptKind::BookmarkJump
            | PromptKind::BookmarkSet
            | PromptKind::BookmarkName(_)
            | PromptKind::Askpass { .. }
            | PromptKind::PdfPassword
            | PromptKind::QueryTitle { .. }
            // A hash is pasted once, for one file.
            | PromptKind::Hash(_)
            | PromptKind::Fuzzy(_) => {
                return None;
            }
        })
    }
}

impl PromptKind {
    pub(crate) fn search_spec_mut(&mut self) -> Option<&mut SearchSpec> {
        match self {
            PromptKind::SearchTagged { spec } | PromptKind::ViewerSearch { spec, .. } => Some(spec),
            _ => None,
        }
    }

    pub(crate) fn search_label(&self) -> Option<String> {
        Some(match self {
            PromptKind::SearchTagged { spec } => {
                format!(
                    "SEARCH tagged, untag the rest ({}): ",
                    spec.tagged_mode_label()
                )
            }
            PromptKind::ViewerSearch { spec, forward, .. } => {
                let dir = if *forward { "FIND" } else { "FIND backward" };
                format!("{dir} ({}): ", spec.mode_label())
            }
            PromptKind::ViewerLineFilter { spec } => {
                format!("FILTER lines ({}): ", spec.mode_label())
            }
            _ => return None,
        })
    }
}

/// Entries kept per prompt kind.
const HISTORY_SIZE: usize = 100;

/// The history of places: those logged and those copied or moved to.
const PLACES: &str = "log";
/// The history Copy and Move kept before they shared [`PLACES`].
const OLD_DESTINATIONS: &str = "destination";

impl PromptKind {
    /// Asks for a folder (F2 picks it in a tree): `Some(true)` when the
    /// text is a file and only its folder is picked.
    pub(crate) fn folder(&self) -> Option<bool> {
        match self {
            PromptKind::Transfer { .. } | PromptKind::Log | PromptKind::Graft(_) => Some(false),
            PromptKind::BatchFile | PromptKind::CreateArchive(..) => Some(true),
            _ => None,
        }
    }
}

impl Prompt {
    /// F2 opens the folder picker (in the prompt of J, to pick a file).
    pub fn picks_folder(&self) -> bool {
        self.kind.folder().is_some() || self.picks_file()
    }

    /// F2 picks a file: the prompt of J.
    pub fn picks_file(&self) -> bool {
        matches!(self.kind, PromptKind::CompareWith { .. })
    }

    /// The Copy/Move prompt for tagged files accepts F6 (with/without paths).
    pub fn toggles_paths(&self) -> bool {
        matches!(self.kind, PromptKind::Transfer { tagged: true, .. })
    }

    /// Search prompts accept F2 (case) and F4 (text/hex; in Ctrl+S,
    /// text+Unicode/text/hex).
    pub fn is_search(&self) -> bool {
        matches!(
            self.kind,
            PromptKind::SearchTagged { .. } | PromptKind::ViewerSearch { .. }
        )
    }

    /// Find in the viewer also accepts F3 (forward or backward).
    pub fn is_viewer_search(&self) -> bool {
        matches!(self.kind, PromptKind::ViewerSearch { .. })
    }

    /// Find in the viewer, with a regular expression (F1 explains them).
    pub fn is_regex_search(&self) -> bool {
        matches!(&self.kind, PromptKind::ViewerSearch { spec, .. } if spec.regex && !spec.hex)
    }

    /// The line filter's prompt accepts F2 (case), F3 (invert) and F4
    /// (text/regex).
    pub fn is_line_filter(&self) -> bool {
        matches!(self.kind, PromptKind::ViewerLineFilter { .. })
    }

    /// What the screen explains about the mask being typed.
    pub fn batch_guide(&self) -> Option<&BatchGuide> {
        match &self.kind {
            PromptKind::ViewerBatchMask { guide, .. } => Some(guide),
            _ => None,
        }
    }

    pub fn is_bookmark_jump(&self) -> bool {
        matches!(self.kind, PromptKind::BookmarkJump)
    }

    pub fn is_bookmark_set(&self) -> bool {
        matches!(self.kind, PromptKind::BookmarkSet)
    }

    /// The name of a bookmark, typed over the bookmarks manager.
    pub fn is_bookmark_name(&self) -> bool {
        matches!(self.kind, PromptKind::BookmarkName(_))
    }

    /// F11 brings a bookmark into it: Log, Copy and Move.
    pub fn picks_bookmark(&self) -> bool {
        matches!(self.kind, PromptKind::Log | PromptKind::Transfer { .. })
    }

    /// The Filespec: F2 brings the current one into the line.
    pub fn is_filespec(&self) -> bool {
        matches!(self.kind, PromptKind::Filespec)
    }

    /// Create archive, where F4 switches between copy and move.
    pub fn is_create_archive(&self) -> bool {
        matches!(self.kind, PromptKind::CreateArchive(..))
    }

    /// Create archive with nothing typed yet: the name F2 puts in the line.
    pub fn offered_name(&self) -> Option<&str> {
        match &self.kind {
            PromptKind::CreateArchive(_, name, _) if self.input.text.is_empty() => Some(name),
            _ => None,
        }
    }

    /// A password: shown masked.
    pub fn is_secret(&self) -> bool {
        matches!(
            self.kind,
            PromptKind::Askpass { secret: true } | PromptKind::PdfPassword
        )
    }

    pub fn is_treespec(&self) -> bool {
        matches!(self.kind, PromptKind::Treespec { .. })
    }

    pub fn fuzzy(&self) -> Option<&Fuzzy> {
        match &self.kind {
            PromptKind::Fuzzy(f) => Some(f),
            _ => None,
        }
    }

    pub fn fuzzy_mut(&mut self) -> Option<&mut Fuzzy> {
        match &mut self.kind {
            PromptKind::Fuzzy(f) => Some(f),
            _ => None,
        }
    }

    pub fn is_rename_tagged(&self) -> bool {
        matches!(self.kind, PromptKind::RenameTagged { .. })
    }

    /// The rename of one file or of one directory, where Tab changes the
    /// case of the name.
    pub fn is_rename_one(&self) -> bool {
        matches!(
            self.kind,
            PromptKind::RenameFile(_) | PromptKind::RenameDir(_)
        )
    }

    #[cfg(test)]
    pub fn is_goto(&self) -> bool {
        matches!(self.kind, PromptKind::ViewerGoto)
    }
}

/// Where Alt+C / Alt+M recreate the paths from, in each mode.
pub(crate) struct PathBases {
    full: PathBuf,
    tree: PathBuf,
    current: PathBuf,
    relative: PathBuf,
}

impl PathBases {
    /// For a list whose root is `relative`, in a tree rooted at `tree`.
    /// Inside an archive, paths never go above it.
    fn new(relative: PathBuf, tree: PathBuf, archive: bool) -> Self {
        let mut current = relative
            .parent()
            .map_or(relative.clone(), Path::to_path_buf);
        let mut full = relative
            .ancestors()
            .last()
            .map_or(relative.clone(), Path::to_path_buf);
        if archive {
            full = tree.clone();
            if !current.starts_with(&tree) {
                current = tree.clone();
            }
        }
        PathBases {
            full,
            tree,
            current,
            relative,
        }
    }

    fn get(&self, mode: CopyPaths) -> &Path {
        match mode {
            CopyPaths::Full => &self.full,
            CopyPaths::Tree => &self.tree,
            CopyPaths::Current => &self.current,
            CopyPaths::Relative => &self.relative,
        }
    }
}

pub(crate) fn transfer_label(
    kind: OpKind,
    sources: &[Source],
    tagged: bool,
    paths: bool,
    mode: CopyPaths,
) -> String {
    let verb = if kind == OpKind::Copy { "COPY" } else { "MOVE" };
    let mode = match (tagged, paths) {
        (false, _) => String::new(),
        (true, false) => " (no paths)".into(),
        (true, true) => format!(" (with paths: {})", mode.as_str()),
    };
    format!("{verb} {}{mode} to: ", describe(sources))
}

/// Footer question, answered with a key: the first letter of one of
/// the options. Any other key gives up.
pub struct Confirm {
    pub question: String,
    pub options: &'static [&'static str],
    pub(crate) kind: ConfirmKind,
}

const YES_NO: &[&str] = &["Yes", "No"];
/// Why Add cannot start, as the message says it.
fn add_error(dest: &Path, e: std::io::Error) -> String {
    format!("Cannot add to {}: {e}", dest.display())
}

/// What a new archive does with a file already at its name.
#[derive(Clone, Copy)]
enum Onto {
    Nothing,
    Replace,
    Add,
}

const ADD_REPLACE_NO: &[&str] = &["Add", "Replace", "No"];
const COMPARE_OPTIONS: &[&str] = &[
    "Unique",
    "Newer",
    "Older",
    "Identical",
    "Different",
    "All new (unique + newer)",
    "Branch on/off",
];

pub(crate) enum ConfirmKind {
    /// Del in the menu of queries: forget the one kept under this title.
    RemoveQuery(String),
    /// A whole query with `contains()` on another machine: run it,
    /// downloading the files it reads.
    QueryOverSsh {
        sql: String,
        tagged: bool,
    },
    Quit,
    /// Alt+Q: quit and leave this directory for the shell.
    QuitChangeDir(PathBuf),
    /// Quitting with edited copies of remote files not sent (and so lost);
    /// `change_dir` is Alt+Q's directory.
    QuitUnsent {
        change_dir: Option<PathBuf>,
    },
    /// Quitting again while a remote edit is being sent, which may never
    /// end; `change_dir` is Alt+Q's directory.
    QuitSending {
        change_dir: Option<PathBuf>,
    },
    DeleteFiles {
        sources: Vec<Source>,
        to_trash: bool,
    },
    /// Duplicates: folders equal to another that stays.
    DeleteFolders {
        dirs: Vec<PathBuf>,
        to_trash: bool,
    },
    /// Duplicates: the branch is on a network, and reading it costs.
    ReadThroughNetwork(NodeId),
    /// `*` in the cloud: the service keeps refusing requests.
    KeepListing,
    /// W with `contains`: read the contents of the files, with no index?
    ReadContents,
    /// Del in the indexes (Alt+N in seeK): delete this index or catalog?
    DeleteIndex {
        what: crate::indexes::What,
        path: PathBuf,
    },
    DeleteDir {
        id: NodeId,
        to_trash: bool,
    },
    RestoreTrash(Vec<PathBuf>),
    /// Alt+G: move the branch of `id` to `dest`, its new path?
    Graft {
        id: NodeId,
        dest: PathBuf,
    },
    /// Alt+G to another disk: copy the branch to `dest` and delete it here?
    GraftCopy {
        id: NodeId,
        dest: PathBuf,
    },
    /// F5 onto a file that exists (`replace`), or with F4 (`delete`, to
    /// trash or not): archive these files into `dest`, and replace it or
    /// delete them once checked?
    Archive {
        dest: PathBuf,
        items: Vec<ArchiveItem>,
        replace: bool,
        delete: Option<bool>,
    },
    /// Copy/Move to a folder that does not exist yet: create it first?
    CreateDest {
        kind: OpKind,
        sources: Vec<Source>,
        dest: PathBuf,
        paths_from: Option<PathBuf>,
    },
    /// `branch`: compares the whole branch, not just the directory.
    Compare {
        branch: bool,
    },
    /// Sort order being chosen (Order and Path first change this copy).
    Sort(Sort),
    /// Alt+K being chosen (All/Tagged and Branch/Directory change the copy).
    Kbyte(Kbyte),
    /// `O` on a name with hidden bidi controls: open these anyway?
    OpenHidden {
        sources: Vec<Source>,
    },
    /// F12 with the time read turned off: delete what was kept of it?
    DeleteReadingTime(usize),
    /// At the first start: may Xylem look for new versions?
    CheckUpdates,
    /// The copy of a remote edit (by its id) came back empty: empty the
    /// file on the server? (No keeps the copy.)
    EmptyRemoteFile {
        edit: usize,
        resend: bool,
    },
    /// The file of a remote edit changed on the server since it was brought:
    /// overwrite it? (`resend`: the copy was sent before, or kept.)
    RemoteChanged {
        edit: usize,
        resend: bool,
    },
    /// `E` on a remote file whose copy was not sent: send it, or bring the
    /// file again?
    UnsentCopy {
        edit: usize,
    },
}

const KBYTE_OPTIONS: &[&str] = &[
    "Size",
    "Count",
    "Percent",
    "None",
    "All",
    "Tagged",
    "Branch",
    "Directory",
];

const SORT_OPTIONS: &[&str] = &["Name", "Ext", "Date", "Size", "Order", "Path first"];

impl App {
    /// Builds the Prune list and asks for the typed confirmation. Other mount
    /// points inside the branch are left out (so a mounted USB drive
    /// inside it is not deleted by mistake). On an rclone mount the folders
    /// are not checked: each check would wait for the network, as in Usage.
    pub(crate) fn prepare_prune(&mut self, id: NodeId) {
        let root = self.tree.path(id);
        let one_disk = !self.on_rclone(&root);
        let list = match self.prune_list(id, one_disk) {
            Ok(list) => list,
            Err(e) => {
                self.message = Some(format!("Cannot prune {}: {e}", root.display()));
                return;
            }
        };
        let PruneList {
            files,
            dirs,
            mounts,
            unreadable,
        } = list;

        let name = fit_name(&root);
        let word = match self.options.prune_confirmation {
            PruneConfirm::Prune => "PRUNE".to_string(),
            PruneConfirm::Name => name.clone(),
            PruneConfirm::Y => "Y".to_string(),
        };
        let bytes: u64 = files.iter().map(|f| f.size).sum();
        let mut warnings = String::new();
        if mounts > 0 {
            warnings.push_str(&format!(", skipping {mounts} mount point(s)"));
        }
        if unreadable > 0 {
            warnings.push_str(&format!(", {unreadable} unreadable dir(s)"));
        }
        let label = format!(
            "PRUNE {name}: {} files, {} dirs, {} bytes{warnings}. Type {word} to confirm: ",
            files.len(),
            dirs.len(),
            bytes
        );
        let kind = PromptKind::Prune {
            root,
            word,
            files,
            dirs,
        };
        self.open_prompt(kind, label, "");
    }

    /// What a Prune of `id` deletes, from what the tree has logged. With
    /// `one_disk`, each folder's disk is asked for (one `stat`, or one SFTP
    /// request) and a folder on another disk, or gone, is left out with
    /// what is below it.
    pub(crate) fn prune_list(&self, id: NodeId, one_disk: bool) -> std::io::Result<PruneList> {
        // On a remote machine, where SFTP gives no device, the filesystem
        // tells the disks apart.
        let remote = self.remote.clone();
        let disk = |path: &Path| match &remote {
            Some(r) => r.filesystem(path).map(Disk::Remote),
            None => fs::symlink_metadata(path).map(|m| Disk::Local(platform::device(path, &m))),
        };
        let root_dev = match one_disk {
            true => Some(disk(&self.tree.path(id))?),
            false => None,
        };
        let mut list = PruneList::default();
        let mut stack = vec![id];
        while let Some(n) = stack.pop() {
            let path = self.tree.path(n);
            if let Some(root_dev) = &root_dev {
                match disk(&path) {
                    Ok(d) if d == *root_dev => {}
                    Ok(_) => {
                        list.mounts += 1;
                        continue;
                    }
                    Err(_) => continue,
                }
            }
            let node = self.tree.node(n);
            list.unreadable += usize::from(node.error.is_some());
            for f in &node.files {
                list.files.push(Source {
                    path: path.join(&f.name),
                    size: f.size,
                });
            }
            stack.extend(node.children.iter().copied());
            list.dirs.push(path);
        }
        Ok(list)
    }

    pub(crate) fn ask_kbyte(&mut self, k: Kbyte) {
        let files = if k.tagged_only {
            "tagged files"
        } else {
            "all files"
        };
        let scope = if k.branch { "branch" } else { "directory" };
        let q = format!("KBYTE: show in the tree ({files}, per {scope}):");
        self.ask_options(ConfirmKind::Kbyte(k), q, KBYTE_OPTIONS);
    }

    pub(crate) fn ask_sort(&mut self, sort: Sort) {
        let order = if sort.descending {
            "descending"
        } else {
            "ascending"
        };
        let path = if sort.path_first { ", path first" } else { "" };
        let q = format!("SORT files ({order}{path}) by:");
        self.ask_options(ConfirmKind::Sort(sort), q, SORT_OPTIONS);
    }

    pub(crate) fn ask_compare(&mut self, branch: bool) {
        let Some(other) = self.other() else {
            self.message = Some("Compare needs the split window (F8)".into());
            return;
        };
        let scope = if branch { "branch" } else { "directory" };
        let q = format!(
            "COMPARE {scope} {} with {} and tag:",
            fit_name(&self.current_path()),
            fit_name(&other.current_path())
        );
        self.ask_options(ConfirmKind::Compare { branch }, q, COMPARE_OPTIONS);
    }

    /// F5 / Ctrl+F5: asks for the archive name. Inside an archive, paths
    /// are relative to the list root (as in Alt+C).
    pub(crate) fn prompt_create_archive(&mut self, tagged: bool) {
        let Some(sources) = self.sources_or_warn(tagged) else {
            return;
        };
        let base = self.tree.path(self.view_root());
        let items: Vec<ArchiveItem> = sources
            .iter()
            .map(|s| ArchiveItem {
                name: archive::entry_name(
                    s.path
                        .strip_prefix(&base)
                        .unwrap_or(Path::new(s.path.file_name().unwrap_or_default())),
                ),
                path: s.path.clone(),
                size: s.size,
            })
            .collect();
        let stem = match sources.as_slice() {
            [one] => fit_name(&one.path),
            _ => fit_name(&base),
        };
        let default = self.current_path().join(format!("{stem}.tar.gz"));
        let default = default.to_string_lossy().into_owned();
        let label = format!("ARCHIVE {} to (.zip, .tar, .tar.gz): ", describe(&sources));
        // Empty: F2 brings the name offered, and on a typed name the tree.
        self.open_prompt(PromptKind::CreateArchive(items, default, false), label, "");
    }

    /// F5 on Enter, onto a file that `exists` or with F4 (`delete`): says
    /// what will be archived, and what replaced or deleted.
    fn ask_archive(&mut self, dest: PathBuf, items: Vec<ArchiveItem>, exists: bool, delete: bool) {
        let to_trash = self.options.delete_to_trash;
        let bytes = items.iter().map(|i| i.size).sum();
        let files = if items.len() == 1 { "file" } else { "files" };
        let what = format!(
            "{} {files} ({})",
            crate::info::group(items.len() as u64),
            crate::info::human(bytes)
        );
        let then = match (delete, to_trash) {
            (false, _) => "",
            (true, true) => ", and move the originals to trash",
            (true, false) => ", and delete the originals",
        };
        let (q, options) = if exists {
            let q = format!(
                "{} exists: ADD {what} to it, or REPLACE it, once checked{then}?",
                fit_name(&dest)
            );
            (q, ADD_REPLACE_NO)
        } else {
            let q = format!("ARCHIVE {what} into {}, check it{then}?", fit_name(&dest));
            (q, YES_NO)
        };
        let kind = ConfirmKind::Archive {
            dest,
            items,
            replace: exists,
            delete: delete.then_some(to_trash),
        };
        self.ask_options(kind, q, options);
    }

    /// Starts writing the archive: new, in place of the file at `dest`, or
    /// with the entries of the archive there; `delete` (to trash or not)
    /// deletes the files that went in once it is checked.
    fn start_archive(
        &mut self,
        dest: &Path,
        items: Vec<ArchiveItem>,
        onto: Onto,
        delete: Option<bool>,
    ) -> Result<(), String> {
        let job = match onto {
            Onto::Nothing => ArchiveJob::new(dest, items),
            Onto::Replace => ArchiveJob::replacing(dest, items),
            Onto::Add => Ok(ArchiveJob::adding(dest, items).map_err(|e| add_error(dest, e))?),
        }
        .map_err(|e| format!("Cannot create archive: {e}"))?;
        self.archive_job = Some(job);
        self.archive_delete = delete;
        self.tick(Duration::from_millis(30));
        Ok(())
    }

    /// N: asks for the new date, prefilled with the current one (of the file or directory).
    pub(crate) fn prompt_new_date(&mut self, tagged: bool) {
        let paths: Vec<PathBuf> = if self.focus == Focus::Tree && !tagged {
            vec![self.current_path()]
        } else {
            match self.sources_or_warn(tagged) {
                Some(s) => s.into_iter().map(|s| s.path).collect(),
                None => return,
            }
        };
        // The clock's date and time, as XTree and ZTree offer it: what is
        // typed replaces it, and Backspace takes it all.
        let pattern = self.options.date_format.pattern();
        let now = chrono::Local::now().format(pattern).to_string();
        let what = match paths.as_slice() {
            [one] => fit_name(one),
            many => format!("{} tagged files", many.len()),
        };
        let label = format!("NEW DATE for {what} (date [HH:MM], now, today): ");
        self.open_prompt(PromptKind::NewDate(paths), label, &now);
        if let Some(prompt) = &mut self.prompt {
            prompt.input.offer();
        }
    }

    pub(crate) fn open_prompt(&mut self, kind: PromptKind, label: String, text: &str) {
        let mut history = kind
            .history_key()
            .and_then(|k| self.history.get(k).cloned())
            .unwrap_or_default();
        // Copy and Move had a list of their own (`destination`): what is in it
        // stays within reach, as the oldest places.
        if kind.history_key() == Some(PLACES)
            && let Some(old) = self.history.get(OLD_DESTINATIONS)
        {
            let mut all: Vec<String> = old
                .iter()
                .filter(|d| !history.contains(d))
                .cloned()
                .collect();
            all.append(&mut history);
            history = all;
        }
        self.prompt = Some(Prompt {
            label,
            input: LineInput::new(text).with_history(history),
            kind,
        });
    }

    pub(crate) fn remember(&mut self, kind: &PromptKind, text: &str) {
        // A destination is kept by `remember_place`, resolved, and only a folder.
        if matches!(kind, PromptKind::Transfer { .. }) {
            return;
        }
        if let Some(key) = kind.history_key() {
            self.remember_in(key, text);
        }
    }

    /// A folder files were copied or moved to: the Log, Copy and Move prompts
    /// offer it (↑) among the places logged. Absolute: a relative path would
    /// change meaning next time, from another directory.
    pub(crate) fn remember_place(&mut self, place: &str) {
        self.remember_in(PLACES, place);
    }

    pub(crate) fn remember_in(&mut self, key: &str, text: &str) {
        if text.trim().is_empty() {
            return;
        }
        // Leading "@": do not save (e.g. command with a password).
        if self.options.history_skip_at && text.trim_start().starts_with('@') {
            return;
        }
        let list = self.history.entry(key.to_string()).or_default();
        list.retain(|t| t != text);
        list.push(text.to_string());
        if list.len() > HISTORY_SIZE {
            list.remove(0);
        }
        self.save_history();
    }

    pub(crate) fn save_history(&mut self) {
        if let Some(path) = &self.history_file
            && let Err(e) = state::save_history(path, &self.history)
        {
            self.message = Some(format!("Cannot save history to {}: {e}", path.display()));
        }
    }

    /// Takes out of the saved history what Del took out of the prompt's list.
    /// A place goes also from the list Copy and Move kept before.
    pub(crate) fn forget_history(&mut self) {
        let Some(prompt) = &mut self.prompt else {
            return;
        };
        let gone = prompt.input.take_forgotten();
        let Some(key) = prompt.kind.history_key() else {
            return;
        };
        if gone.is_empty() {
            return;
        }
        let mut keys = vec![key];
        if key == PLACES {
            keys.push(OLD_DESTINATIONS);
        }
        for key in keys {
            if let Some(list) = self.history.get_mut(key) {
                list.retain(|t| !gone.contains(t));
            }
        }
        self.save_history();
    }

    pub(crate) fn ask(&mut self, kind: ConfirmKind, question: String) {
        self.ask_options(kind, question, YES_NO);
    }

    pub(crate) fn ask_options(
        &mut self,
        kind: ConfirmKind,
        question: String,
        options: &'static [&'static str],
    ) {
        self.confirm = Some(Confirm {
            question,
            options,
            kind,
        });
    }

    pub(crate) fn submit(&mut self, kind: PromptKind, text: String) {
        self.remember(&kind, &text);
        let result = match kind {
            PromptKind::Filespec => Filespec::parse_with(&text, self.date_order()).map(|spec| {
                self.filespec = spec;
                self.refresh_files();
            }),
            PromptKind::QueryTitle { sql } => self.save_query(sql, &text),
            PromptKind::Log => self.log(&text),
            PromptKind::CompareWith { left } => {
                self.compare_with(left, &text);
                Ok(())
            }
            PromptKind::Askpass { .. } => {
                self.answer_askpass(Some(&text));
                Ok(())
            }
            PromptKind::PdfPassword => {
                if let Some(v) = &mut self.viewer {
                    v.give_pdf_password(text);
                }
                Ok(())
            }
            PromptKind::NewDate(paths) => self.new_date(&paths, &text),
            PromptKind::BatchFile => {
                let base = self.outer.as_deref().unwrap_or(self).current_path();
                let file = ops::resolve_path(&text, &base);
                if fs::symlink_metadata(&file).is_ok() {
                    Err(format!("{} already exists", file.display()))
                } else {
                    let label = format!(
                        "BATCH line per tagged file (%f %d %n %b %e %s; uppercase = unquoted) into {}: ",
                        fit_name(&file)
                    );
                    self.open_prompt(PromptKind::BatchMask { file }, label, "");
                    Ok(())
                }
            }
            PromptKind::BatchMask { file } => self.write_batch(&file, &text),
            PromptKind::CreateArchive(items, _, delete) => {
                let dest = ops::resolve_path(&text, &self.current_path());
                // The archive itself is not included in it.
                let items: Vec<ArchiveItem> =
                    items.into_iter().filter(|i| i.path != dest).collect();
                let exists = fs::symlink_metadata(&dest).is_ok();
                if let Err(e) = ArchiveJob::check_name(&dest) {
                    Err(format!("Cannot create archive: {e}"))
                } else if exists && let Err(e) = ArchiveJob::check_replace(&dest) {
                    Err(format!("{} already exists, and {e}", dest.display()))
                } else if exists || delete {
                    self.ask_archive(dest, items, exists, delete);
                    Ok(())
                } else {
                    self.start_archive(&dest, items, Onto::Nothing, None)
                }
            }
            PromptKind::ExportDuplicates => self.export_duplicates(&text),
            PromptKind::Hash(path) => self.start_hash(path, &text),
            // Navigation already happened while typing; Enter waits for what
            // was still being read, to get to the end. Outside the tree, it
            // becomes a Log.
            PromptKind::Treespec { .. } => match self.treespec_target(&text, true) {
                Some(id) => {
                    self.show_node(id);
                    Ok(())
                }
                None => self.log(&text),
            },
            // Its own keys close it (`fuzzy_key`): nothing is left to do.
            PromptKind::Fuzzy(_) => Ok(()),
            PromptKind::SearchTagged { mut spec } => {
                spec.text = text;
                self.start_search(spec)
            }
            PromptKind::ViewerSearch {
                mut spec,
                forward,
                from,
            } => {
                spec.text = text;
                if self.compare.is_some() {
                    self.compare_search(spec, forward, true);
                } else {
                    self.viewer_search(spec, forward, Some(from));
                }
                Ok(())
            }
            PromptKind::ViewerGoto => {
                let clean = text.trim().trim_start_matches(':').trim();
                if let Some(v) = &mut self.viewer {
                    if v.mode == ViewMode::Image && v.is_pdf() && v.comic_page().is_some() {
                        v.goto_pdf(clean);
                    } else if v.mode == ViewMode::Image && v.comic_page().is_some() {
                        match clean.parse::<usize>() {
                            Ok(page) => v.goto_page(page),
                            _ => v.note = Some(format!("Invalid page number: {text}")),
                        }
                    } else if v.mode == ViewMode::Table {
                        let rows = v.grid_rows();
                        if let Some(t) = &mut v.table {
                            match clean.parse::<usize>() {
                                Ok(row) if row > 0 => v.note = Some(t.goto_row(row, rows)),
                                _ => v.note = Some(format!("Invalid row number: {text}")),
                            }
                        }
                    } else if clean.ends_with('%')
                        && (v.is_book()
                            || matches!(
                                v.mode,
                                ViewMode::Text
                                    | ViewMode::Rendered
                                    | ViewMode::Tree
                                    | ViewMode::Hex
                                    | ViewMode::Dump
                                    | ViewMode::Strings
                            ))
                    {
                        match clean.trim_end_matches('%').trim().parse::<f64>() {
                            Ok(p) if (0.0..=100.0).contains(&p) => v.goto_percent(p),
                            _ if v.is_book() => {
                                v.note = Some(format!("Not a part of the book: {text}"))
                            }
                            _ => v.note = Some(format!("Invalid percentage: {text}")),
                        }
                    } else if matches!(v.mode, ViewMode::Text | ViewMode::Rendered | ViewMode::Tree)
                    {
                        match clean.parse::<usize>() {
                            Ok(line) if line > 0 => v.goto_line(line),
                            _ => v.note = Some(format!("Invalid line number: {text}")),
                        }
                    } else {
                        let offset = usize::from_str_radix(
                            clean.trim_start_matches("0x").trim_start_matches("0X"),
                            16,
                        )
                        .or_else(|_| clean.parse::<usize>());
                        match offset {
                            Ok(off) => v.goto_line(off),
                            _ => v.note = Some(format!("Invalid offset: {text}")),
                        }
                    }
                }
                Ok(())
            }
            PromptKind::ViewerSqlFilter => {
                if let Some(v) = &mut self.viewer {
                    v.sql_prompt(&text);
                }
                Ok(())
            }
            PromptKind::ViewerBatchFile => {
                self.viewer_batch_file(&text);
                Ok(())
            }
            PromptKind::ViewerBatchMask { file, .. } => {
                self.viewer_batch_mask(file, &text);
                Ok(())
            }
            PromptKind::ViewerLineFilter { mut spec } => {
                spec.text = text;
                if let Some(v) = &mut self.viewer {
                    v.note = Some(v.apply_line_filter(&spec));
                }
                self.line_filter = spec;
                Ok(())
            }
            PromptKind::Prune {
                root,
                word,
                files,
                dirs,
            } => {
                if text.trim().eq_ignore_ascii_case(&word) {
                    self.on_this_side(Operation::prune(files, dirs)).map(|op| {
                        self.pruning = Some(root);
                        self.start_op(op);
                    })
                } else {
                    Err("Prune cancelled: confirmation did not match".into())
                }
            }
            PromptKind::Execute => {
                // The "@" (do not save in history) is not passed to the shell.
                let text = text.trim_start().strip_prefix('@').unwrap_or(&text);
                if text.trim().is_empty() {
                    Ok(())
                } else if let Some(remote) = self.remote.clone() {
                    self.execute_remote(remote, text)
                } else {
                    let file = self.selected_file().filter(|_| self.focus == Focus::Files);
                    let file = file.map(|f| self.file_path(f));
                    let tagged: Vec<PathBuf> =
                        self.sources(true).into_iter().map(|s| s.path).collect();
                    let dir = self.current_path();
                    let line = shell::expand(text, file.as_deref(), &tagged, &dir);
                    self.external = Some(shell::command(line, &dir));
                    Ok(())
                }
            }
            PromptKind::Transfer {
                kind,
                sources,
                paths,
                mode,
                bases,
                ..
            } => {
                match self.typed_remote_dest(&text) {
                    // Nothing typed: no destination, nothing to do.
                    _ if text.trim().is_empty() => Ok(()),
                    Err(e) => Err(e),
                    Ok(remote) => {
                        let dest = remote.unwrap_or_else(|| {
                            ops::resolve_path(&text, &self.tree.path(self.current()))
                        });
                        let paths_from = paths.then(|| bases.get(mode).to_path_buf());
                        let side = self.side_of(&dest);
                        let new_dir =
                            needs_new_dir(&side, &dest, sources.len(), paths_from.is_some());
                        // A folder on this machine is a place to log later; a new
                        // name for one file is not.
                        if matches!(side, Side::Local) && (new_dir || dest.is_dir()) {
                            self.remember_place(&dest.to_string_lossy());
                        } else if crate::remote::Address::parse(&text).is_some() {
                            // An address, as typed: Log takes it too.
                            self.remember_place(&text);
                        }
                        if new_dir {
                            let question = format!("Create the missing folder {}?", dest.display());
                            let kind = ConfirmKind::CreateDest {
                                kind,
                                sources,
                                dest,
                                paths_from,
                            };
                            self.ask(kind, question);
                            Ok(())
                        } else {
                            self.start_transfer(kind, sources, &dest, paths_from.as_deref())
                        }
                    }
                }
            }
            PromptKind::RenameFile(path) => self.rename_file(&path, &text),
            PromptKind::RenameDir(id) => self.rename_dir(id, &text),
            PromptKind::RenameTagged { sources, case_mode } => {
                self.rename_tagged(sources, case_mode, &text);
                Ok(())
            }
            PromptKind::MakeDir(id) => self.make_dir(id, &text),
            // Nothing typed: no destination, nothing to do.
            PromptKind::Graft(_) if text.trim().is_empty() => Ok(()),
            PromptKind::Graft(id) => self.graft_target(id, &text).and_then(|(dest, other)| {
                if other {
                    return self.ask_graft_copy(id, dest);
                }
                let name = self.tree.node(id).name.to_string_lossy().into_owned();
                let question = format!("Graft {name} to {}?", dest.display());
                self.ask(ConfirmKind::Graft { id, dest }, question);
                Ok(())
            }),
            PromptKind::Chmod(paths) => self.chmod(&paths, &text),
            PromptKind::BookmarkJump => {
                let trimmed = text.trim();
                if trimmed.is_empty() {
                    self.open_bookmarks();
                    Ok(())
                } else {
                    let key = trimmed
                        .chars()
                        .next()
                        .unwrap()
                        .to_ascii_lowercase()
                        .to_string();
                    if let Some(bm) = self.bookmarks.get(&key).cloned() {
                        self.jump_to_bookmark(&bm)
                    } else {
                        Err(format!("Bookmark '{key}' not found"))
                    }
                }
            }
            PromptKind::BookmarkName(key) => self.name_bookmark(&key, &text),
            PromptKind::BookmarkSet => {
                let trimmed = text.trim();
                if let Some(c) = trimmed.chars().next().filter(|c| c.is_ascii_alphanumeric()) {
                    self.bookmark_here(c.to_ascii_lowercase().to_string());
                    Ok(())
                } else {
                    Err("Bookmark key must be 0-9 or a-z".into())
                }
            }
        };
        if let Err(e) = result {
            self.message = Some(e);
        }
    }

    /// `op`, on this window's files: on its remote machine, if it has one.
    pub(crate) fn on_this_side(&self, op: Operation) -> Result<Operation, String> {
        match &self.remote {
            Some(remote) => op.on_remote(remote.clone()),
            None => Ok(op),
        }
    }

    /// The prompt `kind` changes or deletes files that already exist on
    /// this machine: as root, it says so. Copy and Move always do, as far as
    /// it can tell: the destination is still being typed.
    pub(crate) fn prompt_changes_local_files(&self, kind: &PromptKind) -> bool {
        match kind {
            PromptKind::Transfer { .. } => true,
            PromptKind::RenameFile(_)
            | PromptKind::RenameDir(_)
            | PromptKind::Graft(_)
            | PromptKind::RenameTagged { .. }
            | PromptKind::Chmod(_)
            | PromptKind::NewDate(_)
            | PromptKind::Prune { .. }
            | PromptKind::CreateArchive(_, _, true) => self.remote.is_none(),
            _ => false,
        }
    }

    /// The same for the confirmation `kind`.
    pub(crate) fn confirm_changes_local_files(&self, kind: &ConfirmKind) -> bool {
        match kind {
            ConfirmKind::DeleteFiles { .. }
            | ConfirmKind::DeleteDir { .. }
            | ConfirmKind::Graft { .. }
            | ConfirmKind::GraftCopy { .. }
            | ConfirmKind::Archive { .. }
            | ConfirmKind::DeleteFolders { .. } => self.remote.is_none(),
            // A Move from here deletes the files here once copied.
            ConfirmKind::CreateDest {
                kind,
                sources,
                dest,
                ..
            } => {
                matches!(self.side_of(dest), Side::Local)
                    || (matches!(kind, OpKind::Move)
                        && sources
                            .iter()
                            .any(|s| matches!(self.side_of(&s.path), Side::Local)))
            }
            _ => false,
        }
    }

    /// The machine `path` is on: the remote one of the window whose tree it
    /// is in, or this one.
    pub(crate) fn side_of(&self, path: &Path) -> Side {
        let remote = self
            .panes
            .iter()
            .filter_map(|p| p.remote.as_ref())
            .find(|r| path.starts_with(&r.root));
        Side::of(remote)
    }

    /// A typed destination on a remote machine: a path of a remote window
    /// (`user@host:/home/user/x`, as the other window suggests), or an
    /// address (`user@host:/home/user/x`) of a machine a window is connected
    /// to. `None`: a path of this machine.
    pub(crate) fn typed_remote_dest(&self, text: &str) -> Result<Option<PathBuf>, String> {
        let remotes = || self.panes.iter().filter_map(|p| p.remote.as_ref());
        // Not joined to the current directory: it is not one of its own.
        let typed = ops::resolve_path(text, Path::new(""));
        if remotes().any(|r| typed.starts_with(&r.root)) {
            return Ok(Some(typed));
        }
        let Some(address) = crate::remote::Address::parse(text) else {
            return Ok(None);
        };
        let destination = address.destination();
        let Some(remote) = remotes().find(|r| r.address.destination() == destination) else {
            return Err(format!(
                "Not connected to {destination}: open it with L, then copy to its window"
            ));
        };
        if address.path.is_empty() {
            return Ok(Some(remote.root.clone()));
        }
        remote.virtual_path(&address.path).map(Some).ok_or_else(|| {
            format!(
                "{} is outside the remote window ({})",
                address.path,
                remote.root.display()
            )
        })
    }

    /// Starts a Copy/Move to `dest` (reading from the open archive, if any).
    fn start_transfer(
        &mut self,
        kind: OpKind,
        sources: Vec<Source>,
        dest: &Path,
        paths_from: Option<&Path>,
    ) -> Result<(), String> {
        let side = self.side_of(dest);
        let (archive, remote) = (self.archive.clone(), self.remote.clone());
        let entries = self.archive_entries.clone();
        Operation::transfer_to(kind, sources, dest, paths_from, side)
            .and_then(|op| match (&archive, remote) {
                (_, Some(remote)) => op.reading_remote(remote),
                (Some(path), None) => op.reading_archive(path, entries),
                (None, None) => Ok(op),
            })
            .map(|op| self.start_op(op))
    }

    pub(crate) fn confirmed(&mut self, kind: ConfirmKind, choice: char) {
        let yes = choice == 'y';
        match kind {
            ConfirmKind::Graft { id, dest } => {
                if yes && let Err(e) = self.graft(id, &dest) {
                    self.message = Some(e);
                }
            }
            ConfirmKind::GraftCopy { id, dest } => {
                if yes && let Err(e) = self.start_graft_copy(id, &dest) {
                    self.message = Some(e);
                }
            }
            ConfirmKind::Archive {
                dest,
                items,
                replace,
                delete,
            } => {
                let onto = match (replace, choice) {
                    (true, 'a') => Onto::Add,
                    (true, 'r') => Onto::Replace,
                    (false, 'y') => Onto::Nothing,
                    _ => return,
                };
                if let Err(e) = self.start_archive(&dest, items, onto, delete) {
                    self.message = Some(e);
                }
            }
            ConfirmKind::CreateDest {
                kind,
                sources,
                dest,
                paths_from,
            } => {
                if !yes {
                    return;
                }
                let started = self
                    .side_of(&dest)
                    .create_dir_all(&dest)
                    .map_err(|e| format!("Cannot create {}: {e}", dest.display()))
                    .and_then(|()| {
                        self.start_transfer(kind, sources, &dest, paths_from.as_deref())
                    });
                if let Err(e) = started {
                    self.message = Some(e);
                }
            }
            ConfirmKind::Compare { branch } => match CompareMode::from_key(choice) {
                // Not a compare mode: it was "Branch on/off", so ask again.
                None => self.ask_compare(!branch),
                Some(mode) if branch => {
                    let id = self.current();
                    let log = LogJob::new(id, false);
                    self.log_for_view(id, log, AfterLog::CompareBranch(id, mode));
                }
                Some(mode) => self.compare(mode),
            },
            ConfirmKind::Kbyte(mut k) => {
                match choice {
                    's' => k.show = KbyteShow::Size,
                    'c' => k.show = KbyteShow::Count,
                    'p' => k.show = KbyteShow::Percent,
                    'n' => k.show = KbyteShow::None,
                    other => {
                        match other {
                            'a' => k.tagged_only = false,
                            't' => k.tagged_only = true,
                            'b' => k.branch = true,
                            _ => k.branch = false,
                        }
                        return self.ask_kbyte(k);
                    }
                }
                self.kbyte = k;
            }
            ConfirmKind::Sort(mut sort) => {
                sort.key = match choice {
                    'o' => {
                        sort.descending = !sort.descending;
                        return self.ask_sort(sort);
                    }
                    'p' => {
                        sort.path_first = !sort.path_first;
                        return self.ask_sort(sort);
                    }
                    'n' => SortKey::Name,
                    'e' => SortKey::Ext,
                    'd' => SortKey::Date,
                    _ => SortKey::Size,
                };
                self.set_sort(sort);
            }
            ConfirmKind::ReadContents => match (&mut self.content_job, yes) {
                (Some((_, _, go)), true) => {
                    *go = true;
                    self.tick(Duration::from_millis(30));
                }
                _ => {
                    self.content_job = None;
                    self.message = Some("Nothing read: the list did not change".into());
                }
            },
            ConfirmKind::DeleteIndex { what, path } => {
                if yes {
                    self.delete_index_entry(what, &path);
                }
            }
            ConfirmKind::QueryOverSsh { sql, tagged } => {
                if !yes {
                    self.message = Some("The query was not run".into());
                } else if let Err(why) = self.start_select_asked(&sql, tagged, true) {
                    self.message = Some(why);
                }
            }
            ConfirmKind::RemoveQuery(title) => {
                if yes {
                    self.remove_query(&title);
                }
            }
            ConfirmKind::DeleteReadingTime(n) => {
                if yes {
                    let mut store = crate::reading::load();
                    store.clear_stats();
                    self.message = Some(match crate::reading::save(&store) {
                        Ok(()) => format!("The reading time of {n} books was deleted"),
                        Err(e) => format!("Cannot delete the reading time: {e}"),
                    });
                } else {
                    self.message = Some(
                        "The reading time stays kept, hidden: it shows again if turned on".into(),
                    );
                }
            }
            ConfirmKind::CheckUpdates => self.answer_update_question(yes),
            ConfirmKind::EmptyRemoteFile { edit, resend } => {
                self.answer_empty_remote(edit, resend, yes)
            }
            ConfirmKind::RemoteChanged { edit, resend } => {
                self.answer_changed(edit, resend, choice)
            }
            ConfirmKind::UnsentCopy { edit } => self.answer_unsent(edit, choice),
            ConfirmKind::KeepListing => {
                if choice == 's' {
                    self.cloud_log = None;
                    self.message = Some(format!("Stopped. {LOG_SMALLER}"));
                } else if let Some(log) = &mut self.cloud_log {
                    let refused = log.job.progress.refused.load(Ordering::Relaxed);
                    log.ask_at = refused + REFUSALS_TO_ASK;
                }
            }
            _ if !yes
                && !matches!(
                    kind,
                    ConfirmKind::DeleteFiles { .. }
                        | ConfirmKind::DeleteDir { .. }
                        | ConfirmKind::DeleteFolders { .. }
                ) => {}
            // Quitting anyway: the send may be cut on the server.
            ConfirmKind::QuitSending { change_dir } if self.remote_send().is_some() => {
                self.quit_dir = change_dir;
                self.should_quit = true;
            }
            // The send ended meanwhile: as Quit would now.
            ConfirmKind::QuitSending { change_dir } => match change_dir {
                Some(dir) => self.confirmed(ConfirmKind::QuitChangeDir(dir), 'y'),
                None => self.confirmed(ConfirmKind::Quit, 'y'),
            },
            ConfirmKind::Quit if self.remote_send().is_some() => self.quit_while_sending(None),
            ConfirmKind::QuitChangeDir(dir) if self.remote_send().is_some() => {
                self.quit_while_sending(Some(dir))
            }
            ConfirmKind::QuitUnsent { change_dir } if self.remote_send().is_some() => {
                self.quit_while_sending(change_dir)
            }
            // A copy may have been left since this was asked.
            ConfirmKind::Quit if self.unsent_copies() > 0 => self.ask_quit_unsent(None),
            ConfirmKind::QuitChangeDir(dir) if self.unsent_copies() > 0 => {
                self.ask_quit_unsent(Some(dir))
            }
            ConfirmKind::QuitUnsent { change_dir } => {
                self.quit_dir = change_dir;
                self.should_quit = true;
            }
            ConfirmKind::Quit => self.should_quit = true,
            ConfirmKind::OpenHidden { sources } => self.open_sources(sources),
            ConfirmKind::QuitChangeDir(dir) => {
                self.quit_dir = Some(dir);
                self.should_quit = true;
            }
            ConfirmKind::DeleteFiles {
                sources,
                mut to_trash,
            } => {
                // Trash in the first question goes there at once: Oops brings
                // it back, so a second question would only be in the way. Not
                // a path the Recycle Bin cannot put back: that one is said.
                if choice == 't'
                    && !to_trash
                    && platform::trash_warning(sources.iter().map(|s| s.path.as_path())).is_some()
                {
                    return self.ask_delete_files(sources, true);
                }
                let yes = yes || (choice == 't' && !to_trash);
                if choice == 't' {
                    to_trash = true;
                }
                if choice == 'p' && to_trash {
                    return self.ask_delete_files(sources, false);
                }
                if yes {
                    match self.on_this_side(Operation::delete(sources, to_trash)) {
                        Ok(op) => self.start_op(op),
                        Err(e) => self.message = Some(e),
                    }
                }
            }
            ConfirmKind::DeleteFolders { dirs, mut to_trash } => {
                if choice == 't'
                    && !to_trash
                    && platform::trash_warning(dirs.iter().map(PathBuf::as_path)).is_some()
                {
                    return self.ask_delete_folders(dirs, true);
                }
                let yes = yes || (choice == 't' && !to_trash);
                if choice == 't' {
                    to_trash = true;
                }
                if choice == 'p' && to_trash {
                    return self.ask_delete_folders(dirs, false);
                }
                if yes {
                    self.delete_folders(dirs, to_trash);
                }
            }
            ConfirmKind::ReadThroughNetwork(id) => {
                if yes {
                    self.duplicates_compare(id);
                }
            }
            ConfirmKind::DeleteDir { id, mut to_trash } => {
                if choice == 't'
                    && !to_trash
                    && platform::trash_warning([self.tree.path(id).as_path()]).is_some()
                {
                    return self.ask_delete_dir_with(id, true);
                }
                let yes = yes || (choice == 't' && !to_trash);
                if choice == 't' {
                    to_trash = true;
                }
                if choice == 'p' && to_trash {
                    return self.ask_delete_dir_with(id, false);
                }
                if yes {
                    let path = self.tree.path(id);
                    let parent = self.tree.node(id).parent.unwrap_or(ROOT);
                    let removed = match &self.remote {
                        Some(remote) => remote.remove_dir(&path),
                        None if to_trash => platform::trash_file(&path),
                        None => fs::remove_dir(&path),
                    };
                    match removed {
                        Ok(()) => {
                            if to_trash {
                                self.last_trashed = vec![path.clone()];
                            }
                            self.tree.rescan(parent);
                            self.refresh_rows(parent);
                            self.refresh_files();
                            self.rescan_everywhere(&[&path]);
                            let action = if to_trash { "Moved" } else { "Deleted" };
                            let suffix = if to_trash { " to trash" } else { "" };
                            self.message = Some(format!("{action} {}{suffix}", path.display()));
                        }
                        Err(e) => {
                            let action = if to_trash {
                                "move directory to trash"
                            } else {
                                "delete directory"
                            };
                            self.message = Some(format!("Cannot {action}: {e}"));
                        }
                    }
                }
            }
            ConfirmKind::RestoreTrash(paths) => {
                if yes {
                    match platform::restore_trash_paths(&paths) {
                        Ok(_) => {
                            let dirs: Vec<_> = paths.iter().filter_map(|p| p.parent()).collect();
                            self.rescan_everywhere(&dirs);
                            self.message =
                                Some(format!("Restored {} from trash", describe_paths(&paths)));
                            self.last_trashed.clear();
                        }
                        Err(e) => {
                            self.message = Some(format!("Cannot restore from trash: {e}"));
                        }
                    }
                }
            }
        }
    }

    pub(crate) fn prompt_transfer(&mut self, kind: OpKind, tagged: bool, paths: bool) {
        let Some(sources) = self.sources_or_warn(tagged) else {
            return;
        };
        self.prompt_transfer_of(kind, sources, tagged, paths);
    }

    pub(crate) fn prompt_transfer_of(
        &mut self,
        kind: OpKind,
        sources: Vec<Source>,
        tagged: bool,
        paths: bool,
    ) {
        let mode = self.options.copy_paths;
        let label = transfer_label(kind, &sources, tagged, paths, mode);
        // With the screen split, the natural destination is the other window.
        // Otherwise empty, as in Log: ↑ brings the places used, F2 the tree.
        let default = match self.other() {
            Some(other) => other.current_path().to_string_lossy().into_owned(),
            None => String::new(),
        };
        let prompt = PromptKind::Transfer {
            kind,
            sources,
            tagged,
            paths,
            mode,
            bases: PathBases::new(
                self.tree.path(self.view_root()),
                self.tree.path(ROOT),
                self.archive.is_some() || self.remote.is_some(),
            ),
        };
        self.open_prompt(prompt, label, &default);
    }

    pub(crate) fn prompt_chmod(&mut self, tagged: bool) {
        let Some(sources) = self.sources_or_warn(tagged) else {
            return;
        };
        if let Some(remote) = &self.remote {
            if remote.is_windows() {
                self.message = Some("Permissions do not apply on a Windows machine".into());
                return;
            }
            let mode = remote
                .attrs(&sources[0].path)
                .ok()
                .and_then(|a| a.permissions)
                .map(platform::octal_mode_text)
                .unwrap_or_default();
            let label = format!(
                "PERMISSIONS for {} (octal, or as chmod: u+x,go-w): ",
                describe(&sources)
            );
            let paths = sources.into_iter().map(|s| s.path).collect();
            return self.open_prompt(PromptKind::Chmod(paths), label, &mode);
        }
        let mode = fs::metadata(&sources[0].path)
            .map(|m| platform::mode_text(platform::mode(&m)))
            .unwrap_or_default();
        let label = platform::mode_prompt(&describe(&sources));
        let paths = sources.into_iter().map(|s| s.path).collect();
        self.open_prompt(PromptKind::Chmod(paths), label, &mode);
    }

    pub(crate) fn ask_delete_files(&mut self, sources: Vec<Source>, to_trash: bool) {
        let label = describe(&sources);
        let to_trash = to_trash && self.remote.is_none();
        let q = match &self.remote {
            Some(r) => format!(
                "DELETE {label} on {}? There is no trash there: this cannot be undone.",
                r.address.destination()
            ),
            None if to_trash => format!(
                "MOVE {label} to trash?{}",
                platform::trash_warning(sources.iter().map(|s| s.path.as_path()))
                    .unwrap_or_default()
            ),
            None => format!("DELETE {label}? This cannot be undone."),
        };
        let options: &'static [&'static str] = match (&self.remote, to_trash) {
            (Some(_), _) => &["Yes", "No"],
            (None, true) => &["Yes", "No", "Permanent"],
            (None, false) => &["Yes", "No", "Trash"],
        };
        self.ask_options(ConfirmKind::DeleteFiles { sources, to_trash }, q, options);
    }

    pub(crate) fn ask_delete_dir(&mut self, permanent: bool) {
        let to_trash = if permanent {
            false
        } else {
            self.options.delete_to_trash
        };
        self.ask_delete_dir_with(self.current(), to_trash);
    }

    pub(crate) fn ask_delete_dir_with(&mut self, id: NodeId, to_trash: bool) {
        if id == ROOT {
            self.message = Some("Cannot delete the root directory".into());
            return;
        }
        self.tree.scan(id);
        self.tree.rescan(id);
        let node = self.tree.node(id);
        if !node.files.is_empty() || !node.children.is_empty() {
            self.message = Some("Directory is not empty".into());
            self.after_change();
            return;
        }
        let name = node.name.to_string_lossy();
        let to_trash = to_trash && self.remote.is_none();
        let q = match &self.remote {
            Some(r) => format!("DELETE directory {name} on {}?", r.address.destination()),
            None if to_trash => format!(
                "MOVE directory {name} to trash?{}",
                platform::trash_warning([self.tree.path(id).as_path()]).unwrap_or_default()
            ),
            None => format!("DELETE directory {name}?"),
        };
        let options: &'static [&'static str] = match (&self.remote, to_trash) {
            (Some(_), _) => &["Yes", "No"],
            (None, true) => &["Yes", "No", "Permanent"],
            (None, false) => &["Yes", "No", "Trash"],
        };
        self.ask_options(ConfirmKind::DeleteDir { id, to_trash }, q, options);
    }

    pub(crate) fn ask_oops(&mut self) {
        if !self.last_trashed.is_empty() {
            let label = describe_paths(&self.last_trashed);
            let q = format!("RESTORE {label} from trash?");
            let paths = self.last_trashed.clone();
            self.ask(ConfirmKind::RestoreTrash(paths), q);
            return;
        }
        match platform::latest_trash_item() {
            Ok(Some(item)) => {
                let name = item.name.clone();
                let q = format!("RESTORE {name} from trash?");
                self.ask(ConfirmKind::RestoreTrash(vec![item.original_path]), q);
            }
            Ok(None) => {
                self.message = Some("Trash is empty (nothing to restore)".into());
            }
            Err(e) => {
                self.message = Some(format!("Cannot check trash: {e}"));
            }
        }
    }
}

/// A Copy/Move destination that does not exist and is not a new name for a
/// single file (in an existing folder): it would have to be created first.
/// What a Prune deletes, and what it leaves out.
#[derive(Default)]
pub(crate) struct PruneList {
    pub files: Vec<Source>,
    pub dirs: Vec<PathBuf>,
    /// Folders on another disk, left out.
    pub mounts: usize,
    /// Folders the tree could not read.
    pub unreadable: usize,
}

/// The disk a folder is on, for Prune.
#[derive(PartialEq, Eq)]
enum Disk {
    Local(u64),
    Remote(crate::remote::sftp::Filesystem),
}

fn needs_new_dir(side: &Side, dest: &Path, sources: usize, paths: bool) -> bool {
    let new_name = !paths && sources == 1 && dest.parent().is_some_and(|p| side.is_dir(p));
    !side.exists(dest) && !new_name
}

/// Tab in Copy, Move and Log: the folder whose name starts with the last
/// piece of `text` (case ignored), from `base` when the text is relative;
/// on a name already complete, the next folder at that level (the one
/// before, with `forward` false), round. The text keeps its form: what was
/// relative stays relative. None when there is no folder to offer.
pub(crate) fn complete_folder(base: &Path, text: &str, forward: bool) -> Option<String> {
    let (dir, partial) = match text.rfind(std::path::is_separator) {
        Some(i) => (&text[..=i], &text[i + 1..]),
        None => ("", text),
    };
    let parent = ops::resolve_path(if dir.is_empty() { "." } else { dir }, base);
    let mut names: Vec<String> = fs::read_dir(&parent)
        .ok()?
        .filter_map(Result::ok)
        // `metadata` follows a link: a link to a folder is offered too.
        .filter(|e| fs::metadata(e.path()).is_ok_and(|m| m.is_dir()))
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    names.sort_by_key(|n| n.to_lowercase());
    let lower = partial.to_lowercase();
    let chosen = match names.iter().position(|n| n.to_lowercase() == lower) {
        Some(i) if !partial.is_empty() => {
            let len = names.len();
            let next = if forward {
                (i + 1) % len
            } else {
                (i + len - 1) % len
            };
            names.get(next)
        }
        _ => {
            let mut starting = names
                .iter()
                .filter(|n| n.to_lowercase().starts_with(&lower));
            if forward {
                starting.next()
            } else {
                starting.next_back()
            }
        }
    }?;
    Some(format!("{dir}{chosen}"))
}
