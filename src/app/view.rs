use super::*;
use crate::viewer::{LoadOptions, ViewMode, tabular_loader};

/// Where `xy --view` starts: `+120` or `+/text` on the command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ViewStart {
    Line(usize),
    Text(String),
}

impl ViewStart {
    /// `+` and a line number, or `+/` and a text; anything else is not one.
    pub fn parse(arg: &str) -> Option<Self> {
        let rest = arg.strip_prefix('+')?;
        match rest.strip_prefix('/') {
            Some(text) => (!text.is_empty()).then(|| ViewStart::Text(text.to_string())),
            None => (!rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
                .then(|| rest.parse().ok())
                .flatten()
                .map(ViewStart::Line),
        }
    }
}

/// View of the tagged files (Ctrl+V): the files and which one is open. Also
/// the files of `xy --view A B C`, which are of no list: no `FileRef`.
pub struct TaggedView {
    pub items: Vec<(Option<FileRef>, PathBuf)>,
    pub index: usize,
}

/// The name of `path`, for a message.
fn name_of(path: &Path) -> String {
    crate::bidi::escape(&path.file_name().unwrap_or_default().to_string_lossy())
}

impl ViewRead {
    /// What the thread read, once it has; an error if the thread is gone.
    fn poll(&self) -> Option<std::io::Result<viewer::Start>> {
        match self.result.try_recv() {
            Ok(result) => Some(result),
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                Some(Err(std::io::Error::other("the read stopped")))
            }
        }
    }
}

impl App {
    /// Autoview's own keys: F7, Esc and Enter exit; Shift+arrows scroll
    /// the content. Returns whether the key was used.
    pub(crate) fn autoview_key(&mut self, key: KeyEvent) -> bool {
        match key.code {
            KeyCode::F(7) | KeyCode::Esc | KeyCode::Enter => {
                self.autoview = None;
                true
            }
            KeyCode::Char('w' | 'W') => {
                if let Some(v) = &mut self.autoview {
                    v.toggle_wrap();
                }
                true
            }
            KeyCode::Char('#' | 'l' | 'L') => {
                if let Some(v) = &mut self.autoview {
                    v.toggle_line_numbers();
                }
                true
            }
            KeyCode::Up
            | KeyCode::Down
            | KeyCode::PageUp
            | KeyCode::PageDown
            | KeyCode::Home
            | KeyCode::End
                if key.modifiers.contains(KeyModifiers::SHIFT) =>
            {
                if let Some(v) = &mut self.autoview {
                    v.scroll(key.code);
                }
                true
            }
            _ => false,
        }
    }

    /// Keeps the Autoview showing the selected file.
    pub(crate) fn sync_autoview(&mut self) {
        let Some(current) = &self.autoview else {
            return;
        };
        let Some(f) = self.selected_file() else {
            return;
        };
        let path = self.file_path(f);
        if current.path == path {
            return;
        }
        let (page, width) = (current.page, current.width);
        let (wrap, line_numbers) = (current.wrap, current.line_numbers);
        let size = self.file(f).size;
        let load = self.autoview_load_options();
        // The cursor moved on: what was being read is for another file.
        self.autoview_read = None;
        let mut v = if self.views_in_background(&path) {
            self.autoview_read = Some(Self::start_view_read(path.clone(), load, None));
            let mut v = Viewer::from_bytes(path, size, Vec::new());
            v.note = Some("Reading...".into());
            v
        } else {
            self.load_viewer_with(path.clone(), size, load)
                .unwrap_or_else(|e| {
                    Viewer::from_bytes(path, 0, format!("Cannot view file: {e}").into_bytes())
                })
        };
        (v.page, v.width) = (page, width);
        v.wrap = wrap;
        v.line_numbers = line_numbers;
        self.autoview = Some(v);
    }

    /// A file of the active window is read by a thread before the viewer
    /// shows it: on a slow mount (rclone, SMB), where reading it waits for
    /// the network.
    fn views_in_background(&self, path: &Path) -> bool {
        self.remote.is_none() && self.archive.is_none() && self.tree.reads_slowly(path)
    }

    /// Starts the thread that reads what the viewer needs of `path` first.
    fn start_view_read(path: PathBuf, load: LoadOptions, tagged: Option<usize>) -> ViewRead {
        let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let (send, result) = std::sync::mpsc::channel();
        let (file, flag) = (path.clone(), stop.clone());
        std::thread::spawn(move || {
            // Nobody waiting any more is not an error.
            let _ = send.send(viewer::Start::read(&file, &load, &flag));
        });
        ViewRead {
            path,
            load,
            tagged,
            stop,
            result,
        }
    }

    /// V on a slow mount: says the file is being read, and leaves the keys.
    fn view_in_background(&mut self, path: PathBuf, tagged: Option<usize>) {
        let mut load = self.view_load_options(false);
        load.in_background = true;
        let text = format!("Reading {} (Esc cancels)", name_of(&path));
        match &mut self.viewer {
            Some(v) => v.note = Some(text),
            None => self.message = Some(text),
        }
        self.view_read = Some(Self::start_view_read(path, load, tagged));
    }

    /// Esc while V reads a file on a slow mount: lets its thread go.
    pub(crate) fn cancel_view_read(&mut self) {
        if let Some(read) = self.view_read.take() {
            let text = format!("Reading {} cancelled", name_of(&read.path));
            match &mut self.viewer {
                Some(v) => v.note = Some(text),
                None => self.message = Some(text),
            }
        }
    }

    /// What a thread read for V or for Autoview: true if something arrived.
    fn poll_view_reads(&mut self) -> bool {
        let mut arrived = false;
        if let Some(result) = self.view_read.as_ref().and_then(ViewRead::poll) {
            let read = self.view_read.take().unwrap();
            arrived = true;
            let reading = format!("Reading {} (Esc cancels)", name_of(&read.path));
            if self.message.as_deref() == Some(reading.as_str()) {
                self.message = None;
            }
            match result {
                Ok(start) => {
                    let mut v = self.viewer_of(read.path.clone(), start, read.load);
                    if read.tagged.is_some()
                        && let Some(old) = &self.viewer
                    {
                        (v.page, v.width) = (old.page, old.width);
                    }
                    self.viewer = Some(v);
                    if let (Some(index), Some(tv)) = (read.tagged, &mut self.tagged_view) {
                        tv.index = index;
                    }
                }
                Err(e) => {
                    let msg = format!("Cannot view file: {e}");
                    match &mut self.viewer {
                        Some(v) => v.note = Some(msg),
                        None => self.message = Some(msg),
                    }
                }
            }
        }
        if let Some(result) = self.autoview_read.as_ref().and_then(ViewRead::poll) {
            let read = self.autoview_read.take().unwrap();
            // Autoview closed, or showing another file by now: not shown.
            if let Some(old) = self.autoview.as_ref().filter(|v| v.path == read.path) {
                let (page, width) = (old.page, old.width);
                let (wrap, line_numbers) = (old.wrap, old.line_numbers);
                let mut v = match result {
                    Ok(start) => self.viewer_of(read.path.clone(), start, read.load),
                    Err(e) => Viewer::from_bytes(
                        read.path.clone(),
                        0,
                        format!("Cannot view file: {e}").into_bytes(),
                    ),
                };
                (v.page, v.width) = (page, width);
                v.wrap = wrap;
                v.line_numbers = line_numbers;
                self.autoview = Some(v);
                arrived = true;
            }
        }
        arrived
    }

    /// The viewer of a file on this disk whose start a thread read.
    fn viewer_of(&self, path: PathBuf, start: viewer::Start, load: LoadOptions) -> Viewer {
        self.set_viewer_programs();
        self.dressed(Viewer::open_read(path, start, load))
    }

    /// What the viewer's own processes take from the settings.
    fn set_viewer_programs(&self) {
        crate::viewer::comic::set_rar_reader(&self.options.rar_reader);
        crate::viewer::pdf::client::set_sandbox(self.options.sandbox);
        crate::viewer::typeset::choice::set_wanted(&self.options.book_fonts);
    }

    /// `v` with what the settings say about every viewer.
    fn dressed(&self, mut v: Viewer) -> Viewer {
        if !v.on_disk && v.note.is_none() && tabular_loader::is_tabular_candidate(&v.path) {
            v.note = Some("Tables are shown only for files on this disk".into());
        }
        v.wrap = self.options.viewer_wrap;
        v.line_numbers = self.options.viewer_line_numbers;
        v.reader_options = self.reader_options();
        v
    }

    /// A table being read in the viewer, or a comparison being worked out:
    /// true if there is something new to show.
    pub fn table_tick(&mut self) -> bool {
        let table = self.viewer.as_mut().is_some_and(Viewer::poll_table);
        // A PDF that needs a password: asked once, when no other question is.
        if self.prompt.is_none()
            && self.confirm.is_none()
            && let Some(label) = self.viewer.as_mut().and_then(Viewer::take_password_request)
        {
            self.open_prompt(PromptKind::PdfPassword, label, "");
        }
        // Autoview reads nothing in the background but an image.
        let picture = self.autoview.as_mut().is_some_and(Viewer::poll_picture);
        let read = self.poll_view_reads();
        self.poll_compare() || table || picture || read
    }

    /// The viewer reads a table, or a comparison is worked out: the screen
    /// wakes up often to show what arrives.
    pub fn reading_table(&self) -> bool {
        self.viewer.as_ref().is_some_and(Viewer::table_busy)
            || self.autoview.as_ref().is_some_and(Viewer::reading_picture)
            || self.view_read.is_some()
            || self.autoview_read.is_some()
            || self.comparing()
    }

    /// `xy --view FILE`: the viewer on `path`, a file of this disk, read as V
    /// reads it. A file that cannot be read leaves no viewer and the reason
    /// in `message`, which ends the program (`view_only_over`).
    #[cfg(test)]
    pub fn view_file(&mut self, path: PathBuf) {
        self.view_files(vec![path]);
    }

    /// `xy --view A B C`: the viewer on the first, and N and P through the
    /// others, as Ctrl+V goes through the tagged files.
    pub fn view_files(&mut self, mut paths: Vec<PathBuf>) {
        self.view_only = true;
        if paths.len() > 1 {
            let items = paths.iter().cloned().map(|p| (None, p)).collect();
            self.tagged_view = Some(TaggedView { items, index: 0 });
        }
        let Some(path) = (!paths.is_empty()).then(|| paths.swap_remove(0)) else {
            return;
        };
        if self.views_in_background(&path) {
            self.view_in_background(path, None);
            return;
        }
        let size = std::fs::metadata(&path).map_or(0, |m| m.len());
        match self.load_viewer(path, size) {
            Ok(v) => self.viewer = Some(v),
            Err(e) => self.message = Some(format!("Cannot view file: {e}")),
        }
    }

    /// `+LINE` or `+/TEXT`, once: when the viewer is there, which on a slow
    /// mount is some time after the program starts.
    pub fn apply_view_start(&mut self) {
        if self.view_start.is_none() {
            return;
        }
        // A PDF that opens on its text has no line yet while it is read.
        match &self.viewer {
            Some(v) if !v.settling() => {}
            _ => return,
        }
        match self.view_start.take() {
            Some(ViewStart::Line(line)) => {
                if let Some(v) = &mut self.viewer {
                    v.goto_line(line);
                }
            }
            Some(ViewStart::Text(text)) => {
                let spec = SearchSpec {
                    unicode: false,
                    ..SearchSpec::new(&text)
                };
                self.search = Some(spec.clone());
                self.viewer_search(spec, true, Some(SearchFrom::Edge));
            }
            None => {}
        }
    }

    /// With `xy --view`, there is nothing left to show: no viewer, no file
    /// being read for it, and no editor or other program with the terminal.
    /// One rule here, and not one in each place that closes the viewer, so
    /// that none of them leaves the user in the list of files.
    pub fn view_only_over(&self) -> bool {
        self.view_only
            && self.viewer.is_none()
            && self.view_read.is_none()
            && self.external.is_none()
            && self.editor_pty.is_none()
    }

    pub(crate) fn open_viewer(&mut self) {
        let Some(f) = self.selected_file() else {
            return;
        };
        self.tagged_view = None;
        let path = self.file_path(f);
        // A link to a folder (a junction on Windows) has nothing to show as a
        // file: V goes to the folder, as following the link.
        if self.remote.is_none()
            && self.archive.is_none()
            && self.file(f).kind == crate::model::tree::FileKind::Symlink
            && fs::metadata(&path).is_ok_and(|m| m.is_dir())
        {
            if let Err(e) = self.log(&path.to_string_lossy()) {
                self.message = Some(e);
            }
            return;
        }
        if self.views_in_background(&path) {
            self.view_in_background(path, None);
            return;
        }
        match self.load_viewer(path, self.file(f).size) {
            Ok(v) => self.viewer = Some(v),
            Err(e) => self.message = Some(format!("Cannot view file: {e}")),
        }
    }

    /// Opens `path` in the viewer (from inside the ZIP/TAR, if applicable).
    pub(crate) fn load_viewer(&self, path: PathBuf, size: u64) -> std::io::Result<Viewer> {
        let mut load = self.view_load_options(self.remote.is_some());
        load.in_background = true;
        self.load_viewer_with(path, size, load)
    }

    /// One side of a comparison: `path` read as V reads it, but from window
    /// `pane` (its machine, or the archive it is in) and whole up to the
    /// viewer's limit, a big file too: no window over the text, no peek at
    /// a table.
    pub(crate) fn load_side(
        &self,
        pane: usize,
        path: PathBuf,
        size: u64,
    ) -> std::io::Result<Viewer> {
        let pane = self
            .panes
            .get(pane)
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, "no such window"))?;
        self.load_side_in(Some(pane), path, size)
    }

    /// The same, from this disk, whatever the windows show: the file typed
    /// in the prompt of J.
    pub(crate) fn load_disk_side(&self, path: PathBuf, size: u64) -> std::io::Result<Viewer> {
        self.load_side_in(None, path, size)
    }

    fn load_side_in(
        &self,
        pane: Option<&Pane>,
        path: PathBuf,
        size: u64,
    ) -> std::io::Result<Viewer> {
        let mut load = self.view_load_options(pane.is_some_and(|p| p.remote.is_some()));
        load.in_background = false;
        load.tables = false;
        load.strip_ansi = false;
        self.load_viewer_in(pane, path, size, load)
    }

    /// How V reads a file, of a remote machine or not.
    fn view_load_options(&self, remote: bool) -> LoadOptions {
        // A remote read is synchronous and Esc cannot cancel it: capped.
        let limit = if remote {
            self.viewer_limit.min(viewer::MAX_BYTES)
        } else {
            self.viewer_limit
        };
        let mut load = LoadOptions::view(limit);
        load.decompress = self.options.viewer_decompress;
        load.fallback = self.options.legacy_charset.fallback();
        load.reader = self.reader_options();
        load
    }

    fn autoview_load_options(&self) -> LoadOptions {
        let mut load = LoadOptions::autoview();
        load.decompress = self.options.viewer_decompress;
        load.fallback = self.options.legacy_charset.fallback();
        load.reader = self.reader_options();
        load
    }

    pub(crate) fn load_viewer_with(
        &self,
        path: PathBuf,
        size: u64,
        load: LoadOptions,
    ) -> std::io::Result<Viewer> {
        self.load_viewer_in(Some(&self.panes[self.active]), path, size, load)
    }

    /// Reads `path` as a file of `pane`: from its remote machine, from inside
    /// its archive, or from the disk (`None`: from the disk).
    fn load_viewer_in(
        &self,
        pane: Option<&Pane>,
        path: PathBuf,
        size: u64,
        load: LoadOptions,
    ) -> std::io::Result<Viewer> {
        let v = if let Some(remote) = pane.and_then(|p| p.remote.as_ref()) {
            let data = remote.read(&path, load.limits.output as u64)?;
            Viewer::from_file(path, size, data, load)
        } else {
            match pane.and_then(|p| p.archive.as_ref()) {
                Some(root) => {
                    let entry = path.strip_prefix(root).unwrap_or(&path).to_path_buf();
                    let mut data = Vec::new();
                    archive::Reader::open(root)?.extract(
                        &entry,
                        &mut data,
                        load.limits.output as u64,
                    )?;
                    Viewer::from_file(path, size, data, load)
                }
                None => {
                    self.set_viewer_programs();
                    Viewer::open(path, load)?
                }
            }
        };
        Ok(self.dressed(v))
    }

    /// The settings of the reader of books, from F12.
    pub(crate) fn reader_options(&self) -> crate::viewer::reader::ReaderOptions {
        let o = &self.options;
        crate::viewer::reader::ReaderOptions {
            width: o.reader_width,
            blocks: o.reader_paragraphs == crate::config::Paragraphs::Block,
            justify: o.reader_justify,
            pictures: o.reader_pictures,
            wpm: o.reading_wpm,
            nerd: o.icons == crate::config::IconStyle::NerdFonts,
            stats: o.reading_stats,
            idle: o.reading_idle,
            titles: o.reading_titles,
            spread: o.reader_spread,
            page_first: o.comic_page_first,
        }
    }

    /// Reads a file's contents for the search: from disk, or from inside the
    /// open ZIP/TAR.
    pub(crate) fn content_opener(&self) -> search::Opener {
        if let Some(remote) = self.remote.clone() {
            return Box::new(move |path: &Path| {
                let file = remote.open(path)?;
                Ok(Box::new(std::io::BufReader::new(file)) as Box<dyn BufRead>)
            });
        }
        match &self.archive {
            Some(root) => archive::search_opener(root),
            None => Box::new(search::open_file),
        }
    }

    /// The list's tagged files, with their paths.
    pub(crate) fn tagged_items(&self) -> Vec<(FileRef, PathBuf)> {
        self.files
            .iter()
            .copied()
            .filter(|&f| self.file(f).tagged)
            .map(|f| (f, self.file_path(f)))
            .collect()
    }

    /// Ctrl+S: searches the tagged files, bit by bit, untagging those without
    /// the term.
    pub(crate) fn start_search(&mut self, spec: SearchSpec) -> Result<(), String> {
        let job = SearchJob::new(spec.clone(), self.tagged_items(), self.content_opener())?;
        self.search = Some(spec);
        self.search_job = Some(job);
        self.tick(Duration::from_millis(30));
        Ok(())
    }

    /// Ctrl+V: opens the first tagged file; N/P go through the others.
    pub(crate) fn view_tagged(&mut self) {
        let items: Vec<_> = self
            .tagged_items()
            .into_iter()
            .map(|(f, path)| (Some(f), path))
            .collect();
        if items.is_empty() {
            self.message = Some("No tagged files".into());
            return;
        }
        self.tagged_view = Some(TaggedView { items, index: 0 });
        if !self.show_tagged(0) {
            self.tagged_view = None;
        }
    }

    /// Shows tagged file `index` in the viewer, keeping the screen size.
    pub(crate) fn show_tagged(&mut self, index: usize) -> bool {
        let Some((f, path)) = self
            .tagged_view
            .as_ref()
            .and_then(|tv| tv.items.get(index).cloned())
        else {
            return false;
        };
        if self.views_in_background(&path) {
            self.view_in_background(path, Some(index));
            return true;
        }
        let size = match f {
            Some(f) => self.tree.node(f.dir).files.get(f.idx).map_or(0, |e| e.size),
            None => std::fs::metadata(&path).map_or(0, |m| m.len()),
        };
        match self.load_viewer(path, size) {
            Ok(mut v) => {
                if let Some(old) = &self.viewer {
                    (v.page, v.width) = (old.page, old.width);
                }
                self.viewer = Some(v);
                if let Some(tv) = &mut self.tagged_view {
                    tv.index = index;
                }
                true
            }
            Err(e) => {
                let msg = format!("Cannot view file: {e}");
                match &mut self.viewer {
                    Some(v) => v.note = Some(msg),
                    None => self.message = Some(msg),
                }
                false
            }
        }
    }

    /// P (Alt+P: `whole`) in the viewer: plays the file it shows (in a
    /// diff, the file).
    fn viewer_play(&mut self, whole: bool) {
        let current = self.current_path();
        let Some(v) = &self.viewer else {
            return;
        };
        let v = v.behind.as_deref().unwrap_or(v);
        let path = v.path.clone();
        let result = if !v.on_disk || self.view_label.is_some() {
            Err("P plays files on the disk".to_string())
        } else {
            let cwd = path.parent().map_or(current, Path::to_path_buf);
            self.play(&path, &cwd, whole)
        };
        if let Err(e) = result
            && let Some(v) = &mut self.viewer
        {
            v.note = Some(e);
        }
    }

    pub(crate) fn viewer_action(&mut self, action: ViewerAction) {
        if self.view_only && action.in_view_only() == viewer::InViewOnly::Refused {
            if let Some(v) = &mut self.viewer {
                v.note = Some("Not available with --view".into());
            }
            return;
        }
        // The file is Xylem's copy, gone when the program ends: nothing to
        // edit, and a path that leads nowhere.
        if self.view_label.is_some()
            && matches!(action, ViewerAction::Edit | ViewerAction::CopyPath)
        {
            if let Some(v) = &mut self.viewer {
                v.note = Some("Not available for the standard input".into());
            }
            return;
        }
        let position = self
            .tagged_view
            .as_ref()
            .map(|tv| (tv.index, tv.items.len()));
        // A picture has nothing to search: among the tagged files, Space
        // goes to the next one instead (`+` and `-` are its zoom). The pages
        // of a PDF have their text.
        let picture = self
            .viewer
            .as_ref()
            .is_some_and(|v| v.mode == ViewMode::Image && !v.is_pdf());
        let action = match action {
            ViewerAction::Continue { forward } if picture && position.is_some() => {
                if forward.unwrap_or(true) {
                    ViewerAction::Next
                } else {
                    ViewerAction::Prev
                }
            }
            // Space past the last page of a comic.
            ViewerAction::NextFile if position.is_some() => ViewerAction::Next,
            ViewerAction::NextFile => return,
            ViewerAction::Continue { .. } | ViewerAction::Search { .. } if picture => {
                if let Some(v) = &mut self.viewer {
                    v.note = Some("A picture has nothing to search".into());
                }
                return;
            }
            action => action,
        };
        match action {
            ViewerAction::None | ViewerAction::NextFile => {}
            ViewerAction::Close => {
                // The table of a whole query of seeK: back to its box.
                let query = self
                    .select_back
                    .as_ref()
                    .zip(self.viewer.as_ref())
                    .is_some_and(|(b, v)| v.path == Path::new(&b.sql));
                self.viewer = None;
                self.tagged_view = None;
                if query {
                    self.reopen_select_box();
                } else {
                    self.select_back = None;
                }
            }
            ViewerAction::CopyPath => {
                if let Some(v) = &mut self.viewer {
                    let text = v.path.to_string_lossy().into_owned();
                    let _ = crate::clipboard::set_clipboard(&text);
                    v.note = Some(format!("Copied to clipboard: {text}"));
                }
            }
            ViewerAction::Diff => self.toggle_diff(),
            ViewerAction::PlayWhole => self.viewer_play(true),
            ViewerAction::Edit => {
                let current = self.current_path();
                let remote = self.remote.is_some();
                let Some(v) = &mut self.viewer else {
                    return;
                };
                // In a diff, the file it shows.
                let v = match &mut v.behind {
                    Some(file) => file,
                    None => v,
                };
                if !v.on_disk {
                    if remote {
                        let path = v.path.clone();
                        self.edit_remote(path);
                    } else {
                        v.note = Some("Only files on disk can be edited".into());
                    }
                    return;
                }
                let cwd = v.path.parent().map_or(current, Path::to_path_buf);
                let path = v.path.clone();
                match self.editor_for(&path, &cwd) {
                    Ok(external) => self.external = Some(external),
                    Err(e) => {
                        if let Some(v) = &mut self.viewer {
                            let v = match &mut v.behind {
                                Some(file) => file,
                                None => v,
                            };
                            v.note = Some(e);
                        }
                    }
                }
            }
            ViewerAction::Next | ViewerAction::Prev | ViewerAction::First | ViewerAction::Last => {
                let Some((i, n)) = position else {
                    if action == ViewerAction::Next
                        && let Some(v) = &mut self.viewer
                    {
                        v.toggle_line_numbers();
                    }
                    // P, out of Ctrl+V: plays the file.
                    if action == ViewerAction::Prev {
                        self.viewer_play(false);
                    }
                    return;
                };
                let target = match action {
                    ViewerAction::Next => (i + 1).min(n - 1),
                    ViewerAction::Prev => i.saturating_sub(1),
                    ViewerAction::First => 0,
                    _ => n - 1,
                };
                if target != i {
                    self.show_tagged(target);
                } else if let Some(v) = &mut self.viewer {
                    let edge = if target == 0 { "First" } else { "Last" };
                    let what = if self.view_only {
                        "file"
                    } else {
                        "tagged file"
                    };
                    v.note = Some(format!("{edge} {what}"));
                }
            }
            ViewerAction::GotoLine => {
                let Some(v) = &self.viewer else { return };
                let label = match v.mode {
                    ViewMode::Image if v.is_pdf() && v.comic_page().is_some() => {
                        let total = v.comic_page().map_or(1, |(_, total)| total);
                        format!("GOTO page (1-{total}), its label, or a part (40%): ")
                    }
                    ViewMode::Image if v.comic_page().is_some() => {
                        let total = v.comic_page().map_or(1, |(_, total)| total);
                        format!("GOTO page (1-{total}): ")
                    }
                    ViewMode::Image => {
                        if let Some(v) = &mut self.viewer {
                            v.note = Some("A picture has no lines to go to".into());
                        }
                        return;
                    }
                    ViewMode::Rendered if v.is_book() => {
                        let total = v.total_lines().max(1);
                        format!("GOTO line (1-{total}), or a part of the book (40%): ")
                    }
                    ViewMode::Text | ViewMode::Rendered | ViewMode::Tree => {
                        let total = v.total_lines().max(1);
                        format!("GOTO line (1-{total}), or a part (40%): ")
                    }
                    ViewMode::Hex | ViewMode::Dump | ViewMode::Strings => {
                        let max = v.size.saturating_sub(1);
                        format!("GOTO offset (0-{max:X}), or a part (40%): ")
                    }
                    ViewMode::Table => {
                        let total = v
                            .table
                            .as_ref()
                            .map_or("1".into(), |t| match t.known_rows() {
                                0 => "1".to_string(),
                                _ => t.total_text(),
                            });
                        format!("GOTO row (1-{total}): ")
                    }
                };
                self.open_prompt(PromptKind::ViewerGoto, label, "");
            }
            ViewerAction::FilterSql => {
                let Some(v) = &self.viewer else { return };
                let current = v
                    .table
                    .as_ref()
                    .and_then(|t| t.active_filter.clone().or_else(|| t.query.clone()))
                    .unwrap_or_default();
                let label = if crate::viewer::tabular_loader::is_sqlite(&v.path) {
                    "SQL (WHERE ... or SELECT ...): "
                } else {
                    "SQL Filter (WHERE ...): "
                };
                self.open_prompt(PromptKind::ViewerSqlFilter, label.to_string(), &current);
            }
            ViewerAction::Batch => self.viewer_batch(),
            ViewerAction::ToList => self.list_table_to_list(),
            ViewerAction::TagResult => self.tag_result(),
            ViewerAction::SaveQuery => self.ask_query_title(),
            ViewerAction::FilterLines => {
                let Some(v) = &self.viewer else { return };
                let spec = v.line_filter().cloned().unwrap_or_else(|| LineFilterSpec {
                    text: String::new(),
                    ..self.line_filter.clone()
                });
                let text = spec.text.clone();
                let kind = PromptKind::ViewerLineFilter { spec };
                let label = kind.search_label().unwrap_or_default();
                self.open_prompt(kind, label, &text);
            }
            ViewerAction::Untag => {
                let Some(f) = self
                    .tagged_view
                    .as_ref()
                    .and_then(|tv| tv.items.get(tv.index))
                    .and_then(|(f, _)| *f)
                else {
                    return;
                };
                self.tree.file_mut(f.dir, f.idx).tagged = false;
                if let Some(v) = &mut self.viewer {
                    v.note = Some("Untagged".into());
                }
            }
            ViewerAction::Search { forward, from } => {
                let spec = self.search.clone().unwrap_or_else(|| SearchSpec::new(""));
                let text = spec.text.clone();
                let kind = PromptKind::ViewerSearch {
                    spec,
                    forward,
                    from,
                };
                let label = kind.search_label().unwrap_or_default();
                self.open_prompt(kind, label, &text);
            }
            ViewerAction::Continue { forward } => {
                let dir = forward.unwrap_or_else(|| self.viewer.as_ref().is_none_or(|v| v.forward));
                match self.search.clone() {
                    Some(spec) => self.viewer_search(spec, dir, None),
                    // A pager: with nothing searched yet, Space is the next
                    // screen, as in `more`, `less` and `most`.
                    None if self.view_only && forward.is_none() => {
                        if let Some(v) = &mut self.viewer {
                            v.scroll_down(v.page.max(1));
                        }
                    }
                    None => self.viewer_action(ViewerAction::Search {
                        forward: dir,
                        from: SearchFrom::Page,
                    }),
                }
            }
        }
    }

    /// Searches the open file; in Ctrl+V, if there is no more in it,
    /// moves on to the next tagged files (or the previous ones, going backwards).
    pub(crate) fn viewer_search(
        &mut self,
        spec: SearchSpec,
        forward: bool,
        from: Option<SearchFrom>,
    ) {
        let pattern = match Pattern::new(&spec) {
            Ok(p) => p,
            Err(e) => {
                if let Some(v) = &mut self.viewer {
                    v.note = Some(e);
                }
                return;
            }
        };
        let text = spec.text.clone();
        self.search = Some(spec);
        let Some(viewer) = &mut self.viewer else {
            return;
        };
        let found = match from {
            Some(from) => viewer.search(&pattern, forward, from),
            None => viewer.search_next(&pattern, forward),
        };
        if found {
            return;
        }
        if let Some(tv) = &self.tagged_view {
            let candidates: Vec<(usize, PathBuf)> = if forward {
                (tv.index + 1..tv.items.len())
                    .map(|i| (i, tv.items[i].1.clone()))
                    .collect()
            } else {
                (0..tv.index)
                    .rev()
                    .map(|i| (i, tv.items[i].1.clone()))
                    .collect()
            };
            let open = self.content_opener();
            for (i, path) in candidates {
                let has = open(&path)
                    .and_then(|r| pattern.matches_reader(r))
                    .unwrap_or(false);
                if has && self.show_tagged(i) {
                    if let Some(v) = &mut self.viewer {
                        v.search(&pattern, forward, SearchFrom::Edge);
                    }
                    return;
                }
            }
        }
        if let Some(v) = &mut self.viewer {
            v.note = Some(format!("\"{text}\" not found"));
        }
    }
}
