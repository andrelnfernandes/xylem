use super::*;

impl App {
    pub fn handle_key(&mut self, mut key: KeyEvent) {
        // Ctrl/Alt alone only switch the menu while they are held down.
        if let KeyCode::Modifier(m) = key.code {
            let mode = match m {
                ModifierKeyCode::LeftControl | ModifierKeyCode::RightControl => MenuMode::Ctrl,
                ModifierKeyCode::LeftAlt | ModifierKeyCode::RightAlt => MenuMode::Alt,
                _ => return,
            };
            if key.kind == KeyEventKind::Release {
                if self.held == Some(mode) {
                    self.held = None;
                }
            } else {
                self.held = Some(mode);
            }
            return;
        }
        if key.kind == KeyEventKind::Release {
            return;
        }
        // The first key only closes the start screen.
        if self.splash.take().is_some() {
            return;
        }
        if let Some(ed) = &mut self.editor_pty {
            ed.term.send_key(key);
            return;
        }
        if let Some(help) = &mut self.help {
            if !help.handle_key(key) {
                self.help = None;
            }
            return;
        }
        if self.context_menu.is_some() {
            self.context_menu_key(key);
            return;
        }
        if self.terminal_focus {
            self.terminal_key(key);
            return;
        }
        // If the Ctrl/Alt release was lost (e.g. window switch), the
        // next key without it fixes the menu.
        let still_held = match self.held {
            Some(MenuMode::Ctrl) => key.modifiers.contains(KeyModifiers::CONTROL),
            Some(MenuMode::Alt) => key.modifiers.contains(KeyModifiers::ALT),
            _ => true,
        };
        if !still_held {
            self.held = None;
        }

        self.message = None;

        // Help about whatever is in front: the prompt or question stays
        // open underneath, and Esc in the help goes back to it.
        if self.is_help_key(key) {
            self.open_help();
            return;
        }

        if self.seek.is_some() {
            self.seek_key(key);
            return;
        }

        if self.opening.is_some()
            && self.prompt.is_none()
            && self.confirm.is_none()
            && key.code == KeyCode::Esc
        {
            self.cancel_opening();
            return;
        }

        if self.view_read.is_some()
            && self.prompt.is_none()
            && self.confirm.is_none()
            && key.code == KeyCode::Esc
        {
            self.cancel_view_read();
            return;
        }

        if self.connecting.is_some() && self.prompt.is_none() && key.code == KeyCode::Esc {
            self.cancel_connection();
            return;
        }

        if self.downloading_remote_edit()
            && self.prompt.is_none()
            && self.confirm.is_none()
            && key.code == KeyCode::Esc
        {
            self.cancel_remote_download();
            return;
        }

        if let Some(confirm) = self.confirm.take() {
            if let KeyCode::Char(c) = key.code {
                let c = c.to_ascii_lowercase();
                let chosen = confirm.options.iter().any(|o| {
                    o.chars()
                        .next()
                        .is_some_and(|k| k.to_ascii_lowercase() == c)
                });
                if chosen {
                    self.confirmed(confirm.kind, c);
                    return;
                }
            }
            self.dropped_question(&confirm.kind);
            return;
        }
        if let Some(settings) = &mut self.settings {
            match settings.handle_key(key) {
                Outcome::Stay => {}
                Outcome::Close => self.settings = None,
                Outcome::Save(config) => self.save_settings(*config),
            }
            return;
        }
        // A bookmark's name is typed over the list: the keys go to it.
        if self.bookmarks_view.is_some()
            && !self.prompt.as_ref().is_some_and(Prompt::is_bookmark_name)
        {
            self.bookmarks_key(key);
            return;
        }
        if let Some(op) = &mut self.op {
            if op.conflict.is_some() {
                let answer = match key.code {
                    KeyCode::Char('y' | 'Y') => Some(Answer::Yes),
                    KeyCode::Char('n' | 'N') => Some(Answer::No),
                    KeyCode::Char('a' | 'A') => Some(Answer::All),
                    KeyCode::Char('s' | 'S') => Some(Answer::SkipAll),
                    _ => None,
                };
                if let Some(answer) = answer {
                    op.answer(answer);
                    self.tick(Duration::from_millis(30));
                    return;
                }
            }
            if key.code == KeyCode::Esc {
                op.cancel();
                self.open_after = None;
                self.finish_op("Cancelled. ");
            }
            return;
        }
        if let Some(job) = &self.job {
            if key.code == KeyCode::Esc {
                let pane = &mut self.panes[job.pane];
                pane.refresh_rows(pane.current());
                self.job = None;
                self.message = Some("Logging cancelled".into());
            }
            return;
        }
        if self.batch_preview.is_some() {
            self.batch_preview_key(key);
            return;
        }
        if let Some(job) = &self.batch_job {
            if key.code == KeyCode::Esc {
                job.cancel();
            }
            return;
        }
        if let Some(job) = &self.duplicates_job {
            if key.code == KeyCode::Esc {
                job.cancel();
            }
            return;
        }
        if self.cloud_log.is_some() {
            if key.code == KeyCode::Esc {
                self.cloud_log = None;
                self.message = Some("Logging cancelled".into());
            }
            return;
        }
        if self.archive_job.is_some() {
            if key.code == KeyCode::Esc
                && let Some(job) = self.archive_job.take()
            {
                let dest = job.dest.clone();
                job.cancel();
                let kept = match self.archive_delete.take() {
                    Some(_) => ", and nothing was deleted",
                    None => "",
                };
                self.message = Some(format!(
                    "Cancelled: {} was not created{kept}",
                    dest.display()
                ));
            }
            return;
        }
        if let Some(job) = &self.index_job {
            if key.code == KeyCode::Esc {
                job.stop();
                let result = job.wait();
                self.finish_index(result);
            }
            return;
        }
        if let Some(job) = &self.catalog_job {
            if key.code == KeyCode::Esc {
                job.stop();
                let result = job.wait();
                self.finish_catalog(result);
            }
            return;
        }
        if self.select_job.is_some() {
            if key.code == KeyCode::Esc {
                self.stop_select();
            }
            return;
        }
        if self.hash_job.is_some() {
            if key.code == KeyCode::Esc {
                self.stop_hash();
            }
            return;
        }
        if self.content_job.as_ref().is_some_and(|(_, _, go)| *go) {
            if key.code == KeyCode::Esc {
                self.finish_content(true);
            }
            return;
        }
        if let Some(job) = &self.search_job {
            if key.code == KeyCode::Esc {
                self.message = Some(format!(
                    "Search cancelled after {} of {} files",
                    job.done(),
                    job.total()
                ));
                self.search_job = None;
            }
            return;
        }
        if self.picker.is_some() {
            self.picker_key(key);
            return;
        }
        // Alt+N in seeK: the indexes take the keys (Del asks first).
        if self.indexes.is_some() && self.prompt.is_none() {
            self.indexes_key(key);
            return;
        }
        // The history list (↑) takes every key while it is open: the prompt's
        // own (F2, F11, Tab...) come back when it closes.
        if let Some(prompt) = &mut self.prompt
            && prompt.input.list_open()
        {
            prompt.input.handle_key(key);
            prompt.batch_mask_sync();
            let treespec = match prompt.kind {
                PromptKind::Treespec { .. } if !prompt.input.list_open() => {
                    Some(prompt.input.text.clone())
                }
                _ => None,
            };
            self.forget_history();
            if let Some(text) = treespec {
                self.treespec_back.clear();
                self.treespec_follow(&text);
            }
            return;
        }
        // Tab in Copy, Move and Log completes the folder, and the next Tab
        // goes to the next one at that level (Shift+Tab, the one before).
        if matches!(key.code, KeyCode::Tab | KeyCode::BackTab)
            && self.remote.is_none()
            && self.prompt.as_ref().is_some_and(Prompt::picks_bookmark)
        {
            let base = self.outer.as_deref().unwrap_or(self).current_path();
            if let Some(prompt) = &mut self.prompt
                && let Some(done) =
                    complete_folder(&base, &prompt.input.text, key.code == KeyCode::Tab)
            {
                prompt.input.set_text(done);
            }
            return;
        }
        if key.code == KeyCode::F(2) && self.prompt.as_ref().is_some_and(Prompt::is_filespec) {
            let current = self.filespec.text().to_string();
            if let Some(prompt) = &mut self.prompt {
                prompt.input.set_text(current);
            }
            return;
        }
        if key.code == KeyCode::F(2)
            && let Some(prompt) = &mut self.prompt
            && let Some(name) = prompt.offered_name().map(str::to_string)
        {
            prompt.input.set_text(name);
            return;
        }
        if key.code == KeyCode::F(2) && self.prompt.as_ref().is_some_and(Prompt::picks_folder) {
            self.open_picker();
            return;
        }
        if key.code == KeyCode::F(11) && self.prompt.as_ref().is_some_and(Prompt::picks_bookmark) {
            self.pick_bookmark();
            return;
        }
        if self.is_fuzzy() {
            self.fuzzy_key(key);
            return;
        }
        if let Some(Prompt {
            kind: PromptKind::Treespec { origin },
            ..
        }) = &self.prompt
        {
            let origin = *origin;
            self.treespec_key(key, origin);
            return;
        }
        if let Some(prompt) = &mut self.prompt {
            if prompt.is_bookmark_jump() {
                match key.code {
                    KeyCode::Esc => {
                        self.prompt = None;
                    }
                    KeyCode::Char('\'') | KeyCode::Enter => {
                        self.prompt = None;
                        self.open_bookmarks();
                    }
                    KeyCode::Insert | KeyCode::Char('+') => {
                        self.prompt = None;
                        self.start_bookmark_set();
                    }
                    KeyCode::Char(c) if c.is_ascii_alphanumeric() => {
                        self.prompt = None;
                        let key_str = c.to_ascii_lowercase().to_string();
                        if let Some(bm) = self.bookmarks.get(&key_str).cloned() {
                            if let Err(e) = self.jump_to_bookmark(&bm) {
                                self.message = Some(e);
                            }
                        } else if c == 'm' || c == 'M' || c == 'a' || c == 'A' {
                            self.start_bookmark_set();
                        } else {
                            self.message = Some(format!("Bookmark '{c}' not found"));
                        }
                    }
                    _ => {}
                }
                return;
            }
            if prompt.is_bookmark_set() {
                match key.code {
                    KeyCode::Esc => {
                        self.prompt = None;
                    }
                    KeyCode::Char(c) if c.is_ascii_alphanumeric() => {
                        self.prompt = None;
                        self.bookmark_here(c.to_ascii_lowercase().to_string());
                    }
                    _ => {}
                }
                return;
            }
            if matches!(key.code, KeyCode::F(2))
                && let PromptKind::RenameTagged { case_mode, sources } = &mut prompt.kind
            {
                *case_mode = case_mode.next();
                let what = describe(sources);
                let case_suffix = match *case_mode {
                    CaseMode::None => String::new(),
                    other => format!(" [{}]", other.label()),
                };
                prompt.label = format!("RENAME {what} (mask{case_suffix}): ");
                return;
            }
            // Tab in the rename of one file or directory: the name typed so
            // far in the next case (issue 212).
            if key.code == KeyCode::Tab
                && key.modifiers.is_empty()
                && matches!(
                    prompt.kind,
                    PromptKind::RenameFile(_) | PromptKind::RenameDir(_)
                )
            {
                // A file: the part the cursor is in, the name or the
                // extension, and the cursor stays. A directory changes whole.
                let cursor = prompt.input.cursor;
                let name = if matches!(prompt.kind, PromptKind::RenameFile(_)) {
                    crate::model::rename_mask::next_case_of_file(&prompt.input.text, cursor)
                } else {
                    crate::model::rename_mask::next_case(&prompt.input.text)
                };
                prompt.input = LineInput::new(&name).with_history(prompt.input.history());
                prompt.input.set_cursor(cursor);
                return;
            }
            if key.code == KeyCode::F(3)
                && let PromptKind::ViewerSearch { forward, .. } = &mut prompt.kind
            {
                *forward = !*forward;
                prompt.label = prompt.kind.search_label().unwrap_or_default();
                return;
            }
            // F4 in Create archive: copy or move into it. Not kept from one
            // time to the next, so that deleting never comes on by itself.
            if key.code == KeyCode::F(4)
                && let PromptKind::CreateArchive(_, _, delete) = &mut prompt.kind
            {
                *delete = !*delete;
                prompt.label = if *delete {
                    prompt.label.replacen("ARCHIVE ", "ARCHIVE and DELETE ", 1)
                } else {
                    prompt.label.replacen("ARCHIVE and DELETE ", "ARCHIVE ", 1)
                };
                return;
            }
            let tagged = matches!(prompt.kind, PromptKind::SearchTagged { .. });
            if matches!(key.code, KeyCode::F(2) | KeyCode::F(4))
                && let Some(spec) = prompt.kind.search_spec_mut()
            {
                if key.code == KeyCode::F(2) {
                    spec.case_sensitive = !spec.case_sensitive;
                } else if tagged {
                    spec.next_tagged_mode();
                } else {
                    spec.next_viewer_mode();
                }
                prompt.label = prompt.kind.search_label().unwrap_or_default();
                return;
            }
            if matches!(key.code, KeyCode::F(2) | KeyCode::F(3) | KeyCode::F(4))
                && let PromptKind::ViewerLineFilter { spec } = &mut prompt.kind
            {
                match key.code {
                    KeyCode::F(2) => spec.case_sensitive = !spec.case_sensitive,
                    KeyCode::F(3) => spec.invert = !spec.invert,
                    _ => spec.regex = !spec.regex,
                }
                prompt.label = prompt.kind.search_label().unwrap_or_default();
                return;
            }
            // F6: with/without paths; F7: from where the paths start.
            if matches!(key.code, KeyCode::F(6) | KeyCode::F(7))
                && let PromptKind::Transfer {
                    kind,
                    sources,
                    tagged: true,
                    paths,
                    mode,
                    ..
                } = &mut prompt.kind
            {
                if key.code == KeyCode::F(6) {
                    *paths = !*paths;
                } else if *paths {
                    *mode = mode.next();
                } else {
                    *paths = true;
                }
                prompt.label = transfer_label(*kind, sources, true, *paths, *mode);
                return;
            }
            if prompt.batch_mask_key(key) {
                return;
            }
            match prompt.input.handle_key(key) {
                LineEvent::Submit => {
                    let prompt = self.prompt.take().unwrap();
                    self.submit(prompt.kind, prompt.input.text);
                }
                LineEvent::Cancel => match self.prompt.take().map(|p| p.kind) {
                    Some(PromptKind::Askpass { .. }) => self.answer_askpass(None),
                    Some(PromptKind::PdfPassword) => {
                        if let Some(v) = &mut self.viewer {
                            v.refuse_pdf_password();
                        }
                    }
                    _ => {}
                },
                LineEvent::Editing => {}
            }
            return;
        }
        // The comparison (J) is over everything else and takes the keys.
        if self.compare.is_some() {
            self.compare_key(key);
            return;
        }
        // The context menu, from the keyboard (Shift+F10 would otherwise
        // be F10, Quit). Usage and Duplicates keep their keys.
        if context_menu::is_menu_key(key)
            && self.usage.is_none()
            && self.duplicates.is_none()
            && self.scan.is_none()
            && self.timeline.is_none()
        {
            self.open_menu_from_keys();
            return;
        }
        if let Some(viewer) = &mut self.viewer {
            let action = viewer.handle_key(key);
            // V and Enter close the viewer because they open it from the
            // list. With --view no key opened it: only Q and Esc end it.
            let reopens = matches!(key.code, KeyCode::Enter | KeyCode::Char('v' | 'V'));
            if self.view_only && reopens && action == ViewerAction::Close {
                return;
            }
            self.viewer_action(action);
            return;
        }
        if self.autoview.is_some() && self.autoview_key(key) {
            return;
        }
        if self.scan.is_some() {
            self.scan_key(key);
            return;
        }
        if self.timeline.is_some() {
            self.timeline_key(key);
            return;
        }
        // F4 cycles the Normal, Ctrl and Alt menus, as in ZTreeWin (where F9
        // is the applications menu). F9 did it first in Xylem, and keeps doing
        // it until it gets a command of its own, so that no habit breaks.
        if matches!(key.code, KeyCode::F(4) | KeyCode::F(9)) {
            self.sticky = match self.sticky {
                MenuMode::Normal => MenuMode::Ctrl,
                MenuMode::Ctrl => MenuMode::Alt,
                MenuMode::Alt | MenuMode::Git => MenuMode::Normal,
            };
            return;
        }
        // With the Ctrl/Alt menu opened by F4 (or F9), the next letter counts as
        // Ctrl+letter / Alt+letter. Useful where the terminal does not let the
        // combination through (Ctrl+M in Terminator, for example).
        match std::mem::take(&mut self.sticky) {
            MenuMode::Normal => {}
            _ if key.code == KeyCode::Esc => return,
            MenuMode::Git => {
                self.git_action(key);
                return;
            }
            MenuMode::Ctrl if matches!(key.code, KeyCode::Char(_)) => {
                key.modifiers |= KeyModifiers::CONTROL;
            }
            MenuMode::Alt if matches!(key.code, KeyCode::Char(_)) => {
                key.modifiers |= KeyModifiers::ALT;
            }
            _ => {}
        }
        if self.usage.is_some() {
            self.usage_key(key);
            return;
        }
        if self.duplicates.is_some() {
            self.duplicates_key(key);
            return;
        }
        // Shift+letter (and digits): jumps to the next name starting with
        // it, as in ZTreeWin.
        if let KeyCode::Char(c) = key.code
            && !key
                .modifiers
                .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
            && (c.is_uppercase() || c.is_ascii_digit())
        {
            self.spell_jump(c);
            return;
        }
        // Esc gives up a path still being walked on a slow mount.
        if key.code == KeyCode::Esc
            && let Some(path) = self.stop_going()
        {
            self.message = Some(format!("Stopped going to {}", path.display()));
            return;
        }
        // Esc on what seeK found: back to the folder, as before the search.
        if key.code == KeyCode::Esc
            && key.modifiers.is_empty()
            && self.focus == Focus::Files
            && self.query.as_ref().is_some_and(|q| q.seek.is_some())
        {
            self.leave_seek();
            self.sync_autoview();
            return;
        }
        if let Some(cmd) = self.keymap.lookup(key, self.focus) {
            self.apply(cmd);
        }
        self.sync_autoview();
    }

    /// Inside an archive, E (Edit) and Ctrl+E / Alt+E extract, as in
    /// XTreeGold and ZTreeWin: they are Copy, whose keys extract there too.
    fn in_archive_terms(&self, cmd: Command) -> Command {
        match cmd {
            _ if self.archive.is_none() => cmd,
            Command::Edit => Command::Copy {
                tagged: false,
                paths: false,
            },
            Command::Extract { tagged, paths } => Command::Copy { tagged, paths },
            _ => cmd,
        }
    }

    /// Why `cmd` cannot run here (inside an archive, on a remote machine),
    /// or `None`. The menus leave out what this refuses.
    pub(crate) fn refusal(&self, cmd: Command) -> Option<String> {
        if cmd == Command::Choose {
            return self.choose_refusal();
        }
        if matches!(cmd, Command::Extract { .. }) && self.archive.is_none() {
            return Some("Extract is for inside an archive (Alt+F5); here, use Copy".into());
        }
        let writes = matches!(
            cmd,
            Command::Move { .. }
                | Command::Delete { .. }
                | Command::Oops
                | Command::Rename { .. }
                | Command::Attributes { .. }
                | Command::MakeDir
                | Command::Log
                | Command::LogHere
                | Command::Execute
                | Command::Terminal
                | Command::TerminalFull
                | Command::TerminalTagged
                | Command::Prune
                | Command::Graft
                | Command::NewDate { .. }
                | Command::CreateArchive { .. }
        );
        if writes && self.archive.is_some() {
            return Some("Archives are read-only (use Copy to extract)".into());
        }
        // A remote machine: what is not there yet (Oops: it has no trash).
        let remote_writes = matches!(
            cmd,
            Command::Oops
                | Command::TerminalTagged
                | Command::CreateArchive { .. }
                | Command::Batch
        );
        if cmd == Command::LogHere && self.remote.is_some() {
            return Some(
                "Not yet on a remote machine: Log the address with the folder (user@host:folder)"
                    .into(),
            );
        }
        if cmd == Command::Graft && self.remote.is_some() {
            return Some("Not yet on a remote machine: Graft moves a branch on this one".into());
        }
        if remote_writes && self.remote.is_some() {
            return Some(match cmd {
                Command::Oops => "There is no trash on a remote machine to restore from".into(),
                _ => "Not yet on a remote machine: archives and Batch come later".into(),
            });
        }
        if cmd == Command::Execute && self.remote.as_ref().is_some_and(|r| r.is_windows()) {
            return Some("eXecute needs a Unix shell on the remote machine".into());
        }
        None
    }

    pub fn apply(&mut self, cmd: Command) {
        let cmd = self.in_archive_terms(cmd);
        let in_files = self.focus == Focus::Files;
        if cmd != Command::Choose {
            self.chosen = None;
        }
        if let Some(why) = self.refusal(cmd) {
            self.message = Some(why);
            return;
        }
        match cmd {
            Command::Quit if self.remote_send().is_some() => self.quit_while_sending(None),
            Command::QuitChangeDir if self.remote_send().is_some() => {
                let base = self.outer.as_deref().unwrap_or(self);
                let dir = base.current_path();
                self.quit_while_sending(Some(dir));
            }
            Command::Quit if self.unsent_copies() > 0 => self.ask_quit_unsent(None),
            Command::QuitChangeDir if self.unsent_copies() > 0 => {
                let base = self.outer.as_deref().unwrap_or(self);
                let dir = base.current_path();
                self.ask_quit_unsent(Some(dir));
            }
            Command::Quit => match self.terminal_program() {
                Some(prog) => {
                    let q = format!("The terminal is running {prog}. Quit Xylem anyway?");
                    self.ask(ConfirmKind::Quit, q);
                }
                None if self.options.confirm_quit => {
                    self.ask(ConfirmKind::Quit, "Quit Xylem?".into())
                }
                None => self.should_quit = true,
            },
            Command::QuitChangeDir => {
                // Inside a ZIP/TAR, the real directory is where it is located.
                let base = self.outer.as_deref().unwrap_or(self);
                let dir = base.current_path();
                let running = self.terminal_program();
                if self.options.confirm_quit || running.is_some() {
                    let mut q = format!("Quit Xylem and change to {}?", dir.display());
                    if let Some(prog) = running {
                        q = format!("The terminal is running {prog}. {q}");
                    }
                    self.ask(ConfirmKind::QuitChangeDir(dir), q);
                } else {
                    self.quit_dir = Some(dir);
                    self.should_quit = true;
                }
            }
            Command::SwitchWindow => match self.focus {
                Focus::Tree => {
                    // A directory not logged has no list to go to: Enter
                    // logs it first, as Right and then Enter did (issue 211).
                    let cur = self.current();
                    if self.view == FileView::Dir
                        && !self.tree.node(cur).scanned
                        && !self.tree.is_reading(cur)
                    {
                        self.apply_tree(Command::Expand);
                    }
                    self.focus = Focus::Files;
                }
                Focus::Files => self.back_to_tree(),
            },
            // Tab switches window when the screen is split; otherwise it does the same
            // as Enter.
            Command::SwitchPane if self.is_split() => self.active = 1 - self.active,
            Command::SwitchPane => self.apply(Command::SwitchWindow),
            Command::Split => self.toggle_split(),
            Command::Compare => self.ask_compare(false),
            Command::Jfc => self.jfc(),
            Command::Hash => self.prompt_hash(),
            Command::Prune => {
                let id = self.current();
                if id == ROOT {
                    self.message = Some("Cannot prune the root directory".into());
                } else {
                    // Log the whole branch first, to know everything that will be
                    // deleted: in one request on an rclone mount.
                    self.log_for_view(id, LogJob::new(id, false), AfterLog::Prune(id));
                }
            }
            Command::Graft => {
                let id = self.current();
                if id == ROOT {
                    self.message = Some("Cannot graft the root directory".into());
                } else {
                    let name = self.tree.node(id).name.to_string_lossy().into_owned();
                    let label = format!("GRAFT directory {name} to: ");
                    self.open_prompt(PromptKind::Graft(id), label, "");
                }
            }
            Command::Sort => {
                let sort = self.sort;
                self.ask_sort(sort);
            }
            // Empty: ↑ brings the places logged or copied and moved to, and
            // F2 picks one in the tree, from the current directory.
            Command::Log => self.open_prompt(PromptKind::Log, "LOG directory: ".into(), ""),
            Command::LogHere => self.log_here(),
            // Alt+N moved into seeK in 0.12.0: the key says where.
            Command::IndexBranch => {
                self.message = Some(
                    "Alt+N is in seeK now: K, then Alt+N (the indexes of words and disks)".into(),
                );
            }
            Command::Back if in_files => self.back_to_tree(),
            // Choosing for another program: Esc in the tree, with nothing
            // to close, gives up as Q does.
            Command::Back if self.chooser.is_some() && self.outer.is_none() => {
                self.apply(Command::Quit)
            }
            Command::Back => self.close_archive(),
            Command::Choose => self.choose(),
            Command::OpenArchive => self.open_archive(),
            Command::SearchTagged => {
                if self.sources_or_warn(true).is_some() {
                    let mut spec = self.search.clone().unwrap_or_else(|| SearchSpec::new(""));
                    // Ctrl+S has terms with AND, OR and NOT, not a regex:
                    // one left by the viewer's search is read as text.
                    spec.regex = false;
                    let text = spec.text.clone();
                    let kind = PromptKind::SearchTagged { spec };
                    let label = kind.search_label().unwrap_or_default();
                    self.open_prompt(kind, label, &text);
                }
            }
            Command::ViewTagged => self.view_tagged(),
            Command::Treespec => self.start_treespec(),
            Command::FuzzyFind => self.start_fuzzy(),
            Command::FileDisplay => self.cycle_display(),
            Command::NewDate { tagged } => self.prompt_new_date(tagged),
            Command::CreateArchive { tagged } => self.prompt_create_archive(tagged),
            Command::Info => {
                let text = self.info_text();
                self.show_text("Xylem info", text);
            }
            Command::Avail => self.show_text("Xylem avail", info::avail()),
            Command::Stats => {
                let text = self.stats_text();
                self.show_text("Xylem statistics", text);
            }
            Command::Batch => {
                if self.sources_or_warn(true).is_some() {
                    let base = self.outer.as_deref().unwrap_or(self);
                    let default = base.current_path().join(shell::BATCH_FILE);
                    let default = default.to_string_lossy().into_owned();
                    let label = "BATCH: write to file: ".to_string();
                    self.open_prompt(PromptKind::BatchFile, label, &default);
                    // Offered: Enter takes it, a name typed replaces it.
                    if let Some(prompt) = &mut self.prompt {
                        prompt.input.offer();
                    }
                }
            }
            Command::Autoview => {
                // Opens on the files window, with an empty viewer that
                // `sync_autoview` replaces with the selected file.
                self.focus = Focus::Files;
                self.autoview = Some(Viewer::from_bytes(PathBuf::new(), 0, Vec::new()));
            }
            Command::TagBranch | Command::UntagBranch | Command::InvertBranch => {
                let refs = self.branch_matching_files(self.current());
                match cmd {
                    Command::TagBranch => self.set_tags(&refs, |_| true),
                    Command::UntagBranch => self.set_tags(&refs, |_| false),
                    _ => self.set_tags(&refs, |t| !t),
                }
                let tagged = refs.iter().filter(|&&f| self.file(f).tagged).count();
                self.message = Some(format!(
                    "{tagged} of {} logged files in the branch are tagged",
                    refs.len()
                ));
            }
            Command::Kbyte => {
                let k = self.kbyte;
                self.ask_kbyte(k);
            }
            Command::Usage => self.open_usage(),
            Command::Duplicates => self.open_duplicates(),
            Command::Views => self.open_views(),
            Command::ViewScan => self.open_scan(),
            Command::ViewTimeline => self.open_timeline(),
            Command::ViewTable => self.open_list_table(),
            Command::ViewQueries => self.open_queries(),
            Command::OpenWith { tagged } => self.open_with(tagged),
            Command::CompareBranch => self.ask_compare(true),
            Command::Parent => {
                let cur = self.current();
                if self.view == FileView::Dir
                    && let Some(parent) = self.tree.node(cur).parent
                {
                    // On the files window, stays there, showing the parent.
                    self.select_node(parent);
                }
            }
            Command::Settings => {
                self.settings = Some(Settings::new(
                    self.config.clone(),
                    self.config_error.clone(),
                ));
            }
            Command::Help => self.open_help(),
            Command::Edit => {
                if let Some(f) = self.selected_file() {
                    let file = self.file_path(f);
                    if self.remote.is_some() {
                        return self.edit_remote(file);
                    }
                    let cwd = self.current_path();
                    match self.editor_for(&file, &cwd) {
                        Ok(external) => self.external = Some(external),
                        Err(e) => self.message = Some(e),
                    }
                }
            }
            Command::Play | Command::PlayWhole => {
                if let Some(f) = self.selected_file() {
                    let file = self.file_path(f);
                    let cwd = self.current_path();
                    let whole = cmd == Command::PlayWhole;
                    if let Err(e) = self.play(&file, &cwd, whole) {
                        self.message = Some(e);
                    }
                }
            }
            Command::PlayTagged => {
                if let Err(e) = self.play_tagged() {
                    self.message = Some(e);
                }
            }
            Command::Terminal => self.show_terminal(None),
            Command::TerminalFull => self.show_terminal(Some(true)),
            Command::TerminalTagged => {
                self.show_terminal(None);
                if self.terminal_focus {
                    self.type_tagged();
                }
            }
            Command::Execute => {
                let label = format!("EXECUTE in {}: ", fit_name(&self.current_path()));
                self.open_prompt(PromptKind::Execute, label, "");
            }
            // Empty, so typing is not added to the current one (`**.txt`):
            // Enter alone is `*`, F2 brings the current one, ↑ the earlier.
            Command::Filespec => {
                self.open_prompt(PromptKind::Filespec, "FILESPEC: ".into(), "");
            }
            Command::Seek { tagged } => self.open_seek(tagged),
            Command::Showall => self.set_view(FileView::Showall),
            Command::ShowallTagged => {
                let refs = self.logged_matching_files();
                if refs.iter().any(|&f| self.file(f).tagged) {
                    self.set_view_tagged(FileView::Showall);
                } else {
                    self.message = Some("No tagged files match the filespec".into());
                }
            }
            // In Branch or Showall, B goes back to the directory's own list:
            // the same Branch again would change nothing.
            Command::Branch if self.focus == Focus::Files && self.view != FileView::Dir => {
                self.leave_list_view();
            }
            Command::Branch => {
                let id = self.view_root();
                self.log_for_view(id, LogJob::new(id, false), AfterLog::OpenBranch(id));
            }
            Command::ExpandAll => self.expand_all(),
            Command::View => self.open_viewer(),
            Command::Git => self.open_git_menu(),
            Command::Relog => {
                self.git_status.borrow_mut().invalidate();
                let id = self.header_dir();
                // On a cloud mount the answer comes in the background: the
                // window says it is reading, and the list of before stays.
                let later = self.tree.reread(id);
                self.after_change();
                let path = self.tree.path(id);
                self.message = Some(if later {
                    format!("Relogging {}...", path.display())
                } else {
                    format!("Relogged {}", path.display())
                });
            }
            Command::Release => {
                let id = self.current();
                let lost = self.tree.release(id);
                self.after_change();
                let path = self.tree.path(id).display().to_string();
                self.message = Some(match lost {
                    0 => format!("Released {path}"),
                    1 => format!("Released {path} (1 tag dropped)"),
                    n => format!("Released {path} ({n} tags dropped)"),
                });
            }
            Command::Tag | Command::Untag => {
                let tag = cmd == Command::Tag;
                if in_files {
                    if let Some(f) = self.selected_file() {
                        self.set_tags(&[f], |_| tag);
                        self.apply_files(Command::Down);
                    }
                } else {
                    let files = self.files.clone();
                    self.set_tags(&files, |_| tag);
                }
            }
            Command::TagAll | Command::UntagAll => {
                let tag = cmd == Command::TagAll;
                let refs = if in_files {
                    self.files.clone()
                } else {
                    self.logged_matching_files()
                };
                self.set_tags(&refs, |_| tag);
            }
            Command::Invert => {
                let files = self.files.clone();
                self.set_tags(&files, |t| !t);
            }
            Command::Copy { tagged, paths } => self.prompt_transfer(OpKind::Copy, tagged, paths),
            Command::Move { tagged, paths } => self.prompt_transfer(OpKind::Move, tagged, paths),
            Command::Delete {
                tagged: false,
                permanent,
            } if !in_files => self.ask_delete_dir(permanent),
            Command::Delete { tagged, permanent } => {
                let to_trash = if permanent {
                    false
                } else {
                    self.options.delete_to_trash
                };
                if let Some(sources) = self.sources_or_warn(tagged) {
                    self.ask_delete_files(sources, to_trash);
                }
            }
            Command::Oops => self.ask_oops(),
            Command::Attributes { tagged } => self.prompt_chmod(tagged),
            Command::Rename { tagged: true } => {
                if let Some(sources) = self.sources_or_warn(true) {
                    let case_mode = CaseMode::None;
                    // One file is named, not "1 tagged files".
                    let label = format!("RENAME {} (mask): ", describe(&sources));
                    self.open_prompt(
                        PromptKind::RenameTagged { sources, case_mode },
                        label,
                        "*.*",
                    );
                    // `*.*` offered: a mask typed replaces it.
                    if let Some(prompt) = &mut self.prompt {
                        prompt.input.offer();
                    }
                }
            }
            Command::Rename { tagged: false } if in_files => {
                if let Some(f) = self.selected_file() {
                    let name = self.file(f).name.to_string_lossy().into_owned();
                    let tagged_count = self.sources(true).len();
                    let hint = if tagged_count > 0 {
                        format!(" (Ctrl+R to rename {tagged_count} tagged files)")
                    } else {
                        String::new()
                    };
                    let label = format!("RENAME {name}{hint} to: ");
                    self.open_prompt(PromptKind::RenameFile(self.file_path(f)), label, &name);
                    // The cursor before the extension, as Explorer selects only
                    // the name: typing changes the name and keeps `.txt`.
                    let path = Path::new(&name);
                    if path.extension().is_some()
                        && let Some(stem) = path.file_stem()
                        && let Some(prompt) = &mut self.prompt
                    {
                        prompt
                            .input
                            .set_cursor(stem.to_string_lossy().chars().count());
                    }
                }
            }
            Command::Rename { tagged: false } => {
                let id = self.current();
                if id == ROOT {
                    self.message = Some("Cannot rename the root directory".into());
                } else {
                    let name = self.tree.node(id).name.to_string_lossy().into_owned();
                    let label = format!("RENAME directory {name} to: ");
                    self.open_prompt(PromptKind::RenameDir(id), label, &name);
                }
            }
            Command::MakeDir => {
                let id = self.current();
                let label = format!("MAKE DIRECTORY in {}: ", self.tree.path(id).display());
                self.open_prompt(PromptKind::MakeDir(id), label, "");
            }
            Command::Clipboard { tagged } => self.clip(tagged),
            Command::ClipboardAs { form: None, .. } => self.open_path_forms(),
            Command::ClipboardAs {
                tagged,
                form: Some(form),
            } => self.clip_as(tagged, form),
            Command::Bookmarks => self.open_bookmarks(),
            Command::BookmarkJump => self.start_bookmark_jump(),
            Command::BookmarkSet => self.start_bookmark_set(),
            _ => match self.focus {
                Focus::Tree => self.apply_tree(cmd),
                Focus::Files => self.apply_files(cmd),
            },
        }
    }
}

impl App {
    /// The editor E opens `file` with:
    /// 1. a matching filename pattern in `[editors]`,
    /// 2. the usual text editor (`editor` option / `$VISUAL` / `$EDITOR` / `vi`) for text files,
    /// 3. for binary files (when `edit_binary` is true): `binary_editor`, `[editors].binary`,
    ///    or an auto-detected terminal hex editor (`hexedit`, `heh`, `bvi`, `dhex`).
    pub(crate) fn editor_for(&self, file: &Path, cwd: &Path) -> Result<shell::External, String> {
        use crate::editors;
        let name = file.file_name().unwrap_or(file.as_os_str());
        if let Some(choice) = self.editors.match_pattern(name) {
            return match choice {
                editors::Choice::Command(command) => Ok(shell::editor_command(command, file, cwd)),
                editors::Choice::Usual => Ok(shell::editor(file, cwd, &self.options.editor)),
                #[cfg(test)]
                editors::Choice::None => unreachable!(),
            };
        }
        if !editors::is_binary(file) {
            return Ok(shell::editor(file, cwd, &self.options.editor));
        }
        if !self.options.edit_binary {
            return Err(
                "Binary file: E edits bytes only when turned on in F12 (V then H shows them, O opens it in its own program)"
                    .into(),
            );
        }
        let cmd = if !self.options.binary_editor.trim().is_empty() {
            Some(self.options.binary_editor.trim())
        } else if let Some(c) = self.editors.binary_command() {
            Some(c)
        } else {
            shell::detect_binary_editor()
        };
        match cmd {
            Some(command) => Ok(shell::editor_command(command, file, cwd)),
            None => Err(
                "Binary file: no hex editor found (install hexedit, heh or bvi, or set one in F12). O opens it in its own program"
                    .into(),
            ),
        }
    }

    /// P (Alt+P: `whole`) on `file`: asks for its player
    /// (docs/plans/players.md), in the frame or with the whole terminal.
    /// Only a file on this machine's disk, out of any archive.
    pub(crate) fn play(&mut self, file: &Path, cwd: &Path, whole: bool) -> Result<(), String> {
        if self.remote.is_some() {
            return Err("P plays files of this machine: Copy brings this one here".into());
        }
        if self.archive.is_some() {
            return Err("P plays files on the disk: Copy takes this one out of the archive".into());
        }
        let name = file.file_name().unwrap_or(file.as_os_str());
        let mpv = || shell::in_path("mpv");
        let command = if whole {
            let (command, note) = crate::players::whole_command(
                name,
                mpv,
                crate::graphics::video(),
                crate::players::mpv_draws_sixel,
            )?;
            if let Some(note) = note {
                self.message = Some(note.into());
            }
            command
        } else {
            self.players.command_for(name, mpv)?.to_string()
        };
        self.external = Some(crate::players::external(&command, file, cwd)?);
        self.playing = true;
        self.playing_whole = whole;
        Ok(())
    }

    /// Ctrl+P: the tagged songs and videos, one after the other, in mpv in
    /// the frame. The other tagged files are left out, and the message says
    /// how many.
    pub(crate) fn play_tagged(&mut self) -> Result<(), String> {
        if self.remote.is_some() {
            return Err("Ctrl+P plays files of this machine: Copy brings them here".into());
        }
        if self.archive.is_some() {
            return Err(
                "Ctrl+P plays files on the disk: Copy takes them out of the archive".into(),
            );
        }
        let items = self.tagged_items();
        if items.is_empty() {
            return Err("No tagged files".into());
        }
        let cwd = self.current_path();
        let (external, left_out) =
            crate::players::playlist(items.iter().map(|(_, path)| path.as_path()), &cwd, || {
                shell::in_path("mpv")
            })?;
        self.external = Some(external);
        self.playing = true;
        self.playing_whole = false;
        if left_out > 0 {
            let s = if left_out == 1 { "" } else { "s" };
            self.message = Some(format!(
                "Ctrl+P left out {left_out} tagged file{s}: no song or video"
            ));
        }
        Ok(())
    }

    /// K (Ctrl+K: among the tagged files): opens the seeK box, looking in
    /// the folder and its subfolders (in Branch, from where it started).
    pub(crate) fn open_seek(&mut self, tagged: bool) {
        use crate::seek::{Seek, Universe};
        let mut origin = match self.view {
            FileView::Branch(id) => id,
            _ => self.current(),
        };
        let mut universe = if tagged {
            Universe::Tagged
        } else {
            Universe::Branch
        };
        // On what seeK found: the same search, to change it.
        let mut text = String::new();
        if !tagged && let Some(shown) = self.query.as_ref().and_then(|q| q.seek.clone()) {
            text = shown.typed.clone();
            universe = shown.universe;
            if let Some(id) = self.tree.find(&shown.origin) {
                origin = id;
            }
        }
        let mut seek = Seek::new(universe, origin);
        seek.selected_text = !text.is_empty();
        seek.input = self.seek_input(&text);
        self.seek = Some(seek);
        self.seek_search();
    }

    /// F2 in the box: a folder picked in the tree, to look in.
    fn pick_folder_to_seek(&mut self) {
        let Some(seek) = &self.seek else {
            return;
        };
        if self.remote.is_some() || self.archive.is_some() {
            self.message = Some("Another folder is picked only on this machine".into());
            return;
        }
        let start = self.tree.path(seek.origin);
        let windows: Vec<(PathBuf, PathBuf, bool)> = self
            .panes
            .iter()
            .map(|p| {
                let p = p.outer.as_deref().unwrap_or(p);
                (p.tree.path(ROOT), p.current_path(), p.tree.show_hidden)
            })
            .collect();
        self.picker = Some(crate::picker::Picker::new(&windows, self.active, &start));
    }

    /// The folder picked with F2: the box looks in it (and its subfolders,
    /// unless it was on this folder alone).
    pub(crate) fn seek_in(&mut self, dir: &Path) {
        let Some(id) = self.log_dir(dir) else {
            self.message = Some(format!(
                "{} is outside the tree of this window: log it first (L)",
                dir.display()
            ));
            return;
        };
        let Some(seek) = &mut self.seek else {
            return;
        };
        seek.origin = id;
        if seek.universe != crate::seek::Universe::Folder {
            seek.universe = crate::seek::Universe::Branch;
        }
        seek.logged = false;
        seek.invalidate();
        self.stop_seek_log();
        self.seek_search();
    }

    /// Esc on what seeK found: the list of the folder again, without the
    /// search, and the tree at the folder of the file the cursor was on.
    pub(crate) fn leave_seek(&mut self) {
        let typed = self
            .query
            .as_ref()
            .and_then(|q| q.seek.as_ref())
            .map(|s| s.typed.clone())
            .unwrap_or_default();
        self.query = None;
        self.back_to_tree();
        self.message = Some(format!("Search closed: K, then ↑, brings back \"{typed}\""));
    }

    /// The line of the box, with the searches of before for ↑.
    pub(crate) fn seek_input(&self, text: &str) -> LineInput {
        let history = self.history.get("where").cloned().unwrap_or_default();
        LineInput::new(text).with_history(history)
    }

    /// Runs the box's search, after reading the branch from the disk when
    /// the box looks in the subfolders and they are not all logged.
    pub(crate) fn seek_search(&mut self) {
        let Some(seek) = &mut self.seek else {
            return;
        };
        let origin = seek.origin;
        // A whole query reads the disk itself when Enter runs it.
        let select = crate::seek::mode_of(&seek.input.text) == crate::seek::Mode::Select;
        let branch = seek.universe == crate::seek::Universe::Branch && !select;
        if branch && !seek.logged && !self.panes[self.active].tree.branch_read(origin) {
            seek.logged = true;
            seek.loading = true;
            seek.invalidate();
            self.log_for_view(
                origin,
                crate::model::tree::LogJob::new(origin, false),
                crate::app::AfterLog::Seek,
            );
            return;
        }
        if self.job.is_some() || self.cloud_log.is_some() {
            // The branch is still being read: the search waits for it.
            return;
        }
        // The Git status is read in the background: a condition on it waits
        // for it a little, as W did.
        let text = self
            .seek
            .as_ref()
            .map(|s| s.input.text.clone())
            .unwrap_or_default();
        let git = crate::seek::condition(&text)
            .and_then(|c| crate::model::query::FileQuery::parse(&c, false).ok())
            .is_some_and(|q| q.uses_git());
        let mut unknown = false;
        if git {
            self.refresh_git();
            let dir = self.current_path();
            unknown = !self
                .git_status
                .borrow_mut()
                .known(&dir, std::time::Duration::from_secs(2));
        }
        let pane = &self.panes[self.active];
        if let Some(seek) = &mut self.seek {
            seek.update_search(pane);
            if unknown && seek.error.is_none() {
                seek.error =
                    Some("The Git status is still being read: type a space to look again".into());
            }
        }
    }

    /// Stops the reading of the branch begun for the seeK box, if it goes
    /// on; true when it did.
    fn stop_seek_log(&mut self) -> bool {
        let mut stopped = false;
        if let Some(job) = &self.job
            && matches!(job.then, crate::app::AfterLog::Seek)
        {
            let pane = &mut self.panes[job.pane];
            pane.refresh_rows(pane.current());
            self.job = None;
            stopped = true;
        }
        if self
            .cloud_log
            .as_ref()
            .is_some_and(|log| matches!(log.then, crate::app::AfterLog::Seek))
        {
            self.cloud_log = None;
            stopped = true;
        }
        if stopped && let Some(seek) = &mut self.seek {
            seek.loading = false;
        }
        stopped
    }

    pub(crate) fn seek_key(&mut self, key: KeyEvent) {
        let Some(seek) = &mut self.seek else {
            return;
        };
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        // The questions of the box take Enter and Esc only: a letter goes on
        // editing what is typed (and asks again, if it must).
        if seek.confirm_reroot {
            match key.code {
                KeyCode::Enter => self.apply_disk(true),
                KeyCode::Esc => seek.confirm_reroot = false,
                _ => {}
            }
            return;
        }
        if seek.confirming && key.code == KeyCode::Esc {
            seek.stop_reading();
            return;
        }
        // The searches of before (↑) take every key while the list is open.
        if seek.input.list_open() {
            let old = seek.input.text.clone();
            seek.input.handle_key(key);
            if seek.input.text != old {
                seek.last_edit = Instant::now();
                seek.history_at = 0;
            }
            let gone = seek.input.take_forgotten();
            if !gone.is_empty() {
                if let Some(list) = self.history.get_mut("where") {
                    list.retain(|t| !gone.contains(t));
                }
                self.save_history();
            }
            return;
        }
        // The form (Ctrl+F) takes what is typed into its fields, and writes
        // the line of the box from them.
        if let Some(form) = &mut seek.form {
            let alt = key.modifiers.contains(KeyModifiers::ALT);
            match key.code {
                KeyCode::Esc => {
                    seek.form = None;
                    return;
                }
                KeyCode::Char('f') if ctrl => {
                    seek.form = None;
                    return;
                }
                KeyCode::Up => {
                    form.move_by(-1);
                    return;
                }
                KeyCode::Down => {
                    form.move_by(1);
                    return;
                }
                KeyCode::Enter
                | KeyCode::Tab
                | KeyCode::BackTab
                | KeyCode::PageUp
                | KeyCode::PageDown
                | KeyCode::F(_) => {}
                KeyCode::Char('v' | 't') if ctrl => {}
                _ if alt => {}
                _ => {
                    let at = form.at;
                    let old = form.fields[at].text.clone();
                    form.fields[at].handle_key(key);
                    if form.fields[at].text != old {
                        let today = chrono::Local::now().date_naive();
                        match form.to_text(today) {
                            Ok(text) => {
                                form.error = None;
                                if text != seek.input.text {
                                    seek.input.set_text(text);
                                    seek.last_edit = Instant::now();
                                    seek.history_at = 0;
                                }
                            }
                            Err(e) => form.error = Some(e),
                        }
                    }
                    return;
                }
            }
        }
        match key.code {
            KeyCode::Esc => {
                if seek.reading {
                    seek.stop_reading();
                } else if self.stop_seek_log() {
                    // As the footer says: Esc stops the reading of the
                    // branch, and the box looks in what was read.
                    self.message = Some("Logging cancelled".into());
                    self.seek_search();
                } else {
                    self.seek = None;
                }
            }
            KeyCode::Enter => self.seek_enter(),
            KeyCode::Tab | KeyCode::BackTab => {
                seek.universe = seek.universe.next(key.code == KeyCode::Tab);
                // The branch being read was for the universe left (at /, the
                // whole disk): it stops, and is read again if Tab comes back.
                if self.stop_seek_log()
                    && let Some(seek) = &mut self.seek
                {
                    seek.logged = false;
                }
                self.seek_search();
            }
            // ↑ on the first line (or with nothing found): the searches of
            // before, as in the other boxes.
            KeyCode::Up if seek.selected == 0 && seek.input.has_history() => {
                seek.input.handle_key(key);
            }
            KeyCode::Up => seek.move_cursor(-1),
            KeyCode::Down => seek.move_cursor(1),
            KeyCode::PageUp => seek.move_cursor(-(seek.page.max(5) as isize)),
            KeyCode::PageDown => seek.move_cursor(seek.page.max(5) as isize),
            KeyCode::Home if ctrl => {
                seek.selected = 0;
                seek.keep_visible();
                seek.ensure_snippets();
            }
            KeyCode::End if ctrl => {
                seek.selected = seek.results.len().saturating_sub(1);
                seek.keep_visible();
                seek.ensure_snippets();
            }
            // F2: another folder to look in, picked in the tree.
            KeyCode::F(2) => self.pick_folder_to_seek(),
            // Ctrl+F: the form that writes the condition.
            KeyCode::Char('f') if ctrl => {
                match crate::seek_form::SeekForm::from_text(&seek.input.text) {
                    Ok(form) => seek.form = Some(form),
                    Err(e) => self.message = Some(e),
                }
            }
            // Alt+W: indexes the words of the folder, on the indexes screen,
            // which comes back to the box with Esc.
            KeyCode::Char('w' | 'W') if key.modifiers.contains(KeyModifiers::ALT) => {
                let origin = seek.origin;
                let origin = self.tree.path(origin);
                self.open_indexes();
                if self.indexes.is_some() {
                    self.index_words(origin);
                }
            }
            KeyCode::Char('v') if ctrl => {
                if let Some(res) = seek.results.get(seek.selected) {
                    let (path, size, line) = (res.path.clone(), res.size, res.line);
                    self.seek = None;
                    match self.load_viewer(path, size) {
                        Ok(mut v) => {
                            if let Some(line) = line {
                                v.goto_line(line);
                            }
                            self.viewer = Some(v);
                        }
                        Err(e) => self.message = Some(format!("Cannot view file: {e}")),
                    }
                }
            }
            // Alt+N: the indexes, which make seeK answer at once.
            KeyCode::Char('n' | 'N') if key.modifiers.contains(KeyModifiers::ALT) => {
                self.open_indexes();
            }
            KeyCode::Char('t') if ctrl => {
                if let Some(res) = seek.results.get_mut(seek.selected) {
                    let path = res.path.clone();
                    if let Some(t) = self.panes[self.active].toggle_tag_path(&path) {
                        res.tagged = t;
                    }
                }
            }
            _ => {
                let old = seek.input.text.clone();
                // The text brought back by K is as if selected: typing
                // replaces it, Backspace takes it away.
                if std::mem::take(&mut seek.selected_text) {
                    let plain = !key
                        .modifiers
                        .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT);
                    match key.code {
                        KeyCode::Char(_) if plain => seek.input.set_text(String::new()),
                        KeyCode::Backspace | KeyCode::Delete => {
                            seek.input.set_text(String::new());
                            seek.last_edit = Instant::now();
                            return;
                        }
                        _ => {}
                    }
                }
                seek.input.handle_key(key);
                // The search runs in `tick`, once the typing pauses.
                if seek.input.text != old {
                    seek.last_edit = Instant::now();
                    seek.history_at = 0;
                }
            }
        }
    }

    /// Enter in the box: what was found becomes the list. With nothing typed
    /// the list shows everything again; a SELECT opens its table; a reading
    /// still going on is waited for.
    fn seek_enter(&mut self) {
        let Some(seek) = &mut self.seek else {
            return;
        };
        let text = seek.input.text.trim().to_string();
        if text.is_empty() {
            self.seek = None;
            if self.query.is_some() {
                let _ = self.set_query("", false);
            }
            return;
        }
        if crate::seek::mode_of(&text) == crate::seek::Mode::Select {
            let (universe, origin) = (seek.universe, seek.origin);
            self.seek = None;
            // Esc in its table, an error or no rows bring the box back.
            let path = self.tree.path(origin);
            self.select_back = Some(SelectBack {
                sql: text.clone(),
                universe,
                origin: path.clone(),
            });
            self.remember_in("where", &text);
            if let Err(e) = self.start_select_in(&text, universe, &path) {
                self.message = Some(e);
                self.reopen_select_box();
            }
            return;
        }
        if seek.stale() {
            self.seek_search();
        }
        let Some(seek) = &mut self.seek else {
            return;
        };
        if seek.error.is_some() || seek.stale() {
            return;
        }
        if seek.stopped && seek.job.as_ref().is_some_and(|j| !j.is_done()) {
            seek.start_reading();
        }
        if seek.reading || seek.confirming || seek.index_wait.is_some() {
            if seek.confirming {
                seek.start_reading();
            }
            seek.apply_when_done = true;
            return;
        }
        if seek.results.is_empty() {
            return;
        }
        self.apply_seek();
    }

    /// The results become the list, in the view of the universe; nothing is
    /// tagged.
    pub(crate) fn apply_seek(&mut self) {
        use crate::seek::Universe;
        if self
            .seek
            .as_ref()
            .is_some_and(|s| s.universe == Universe::Disk)
        {
            self.apply_disk(false);
            return;
        }
        let Some(mut seek) = self.seek.take() else {
            return;
        };
        let Some(job) = seek.job.take() else {
            return;
        };
        let found = job.found();
        let selected = seek.results.get(seek.selected).map(|r| r.path.clone());
        let origin = self.tree.path(seek.origin);
        let short = crate::ui::home_short(&origin);
        let place = match seek.universe {
            Universe::Tagged => "the tagged files".to_string(),
            Universe::Visible => "the list".to_string(),
            Universe::Folder => format!("in {short}"),
            Universe::Branch => format!("in {short} and subfolders"),
            Universe::Disk => unreachable!("the whole disk goes to apply_disk"),
        };
        let typed = seek.input.text.trim().to_string();
        self.remember_in("where", &typed);
        let shown = crate::model::query::SeekShown {
            typed,
            place,
            universe: seek.universe,
            origin,
        };
        let pane = &mut self.panes[self.active];
        pane.query = Some(job.finish().with_seek(shown));
        match seek.universe {
            Universe::Folder => {
                if pane.current() != seek.origin {
                    pane.select_node(seek.origin);
                }
                pane.set_view(FileView::Dir);
            }
            Universe::Branch => pane.set_view(FileView::Branch(seek.origin)),
            Universe::Tagged | Universe::Disk => pane.set_view(FileView::Showall),
            Universe::Visible => {
                pane.refresh_files();
                pane.focus = Focus::Files;
            }
        }
        if let Some(path) = selected
            && let Some(i) = pane
                .files
                .iter()
                .position(|&f| pane.tree.path(f.dir).join(&pane.file(f).name) == path)
        {
            pane.file_state.select(Some(i));
        }
        let files = if found == 1 { "file" } else { "files" };
        self.message = Some(format!(
            "{} {files} found: Esc goes back to the folder, K changes the search, Ctrl+T tags them",
            crate::info::group(found as u64)
        ));
    }

    /// Enter on the whole disk: the folders of the results are logged and
    /// the list shows the results, in Showall. When some are outside the
    /// tree, the top of the disk becomes the tree of the window, after
    /// asking (`reroot`: it was agreed to), as Log does with a path outside
    /// the tree.
    pub(crate) fn apply_disk(&mut self, reroot: bool) {
        let root = self.tree.path(ROOT);
        let Some(seek) = &mut self.seek else {
            return;
        };
        let Some(disk) = &seek.disk else {
            return;
        };
        let outside = disk.hits.iter().any(|p| !p.starts_with(&root));
        if outside && !reroot {
            seek.confirm_reroot = true;
            return;
        }
        let Some(mut seek) = self.seek.take() else {
            return;
        };
        let Some(disk) = seek.disk.take() else {
            return;
        };
        let top = disk.top.clone();
        let found = disk.hits.len();
        let selected = seek.results.get(seek.selected).map(|r| r.path.clone());
        let typed = seek.input.text.trim().to_string();
        self.remember_in("where", &typed);
        let shown = crate::model::query::SeekShown {
            typed,
            place: format!("on the whole disk {}", crate::ui::home_short(&top)),
            universe: crate::seek::Universe::Disk,
            origin: self.tree.path(seek.origin),
        };
        if outside {
            let (sort, display) = (self.sort, self.display);
            *self.deref_mut() = self.new_pane(top.clone());
            self.display = display;
            self.set_sort(sort);
        }
        let dirs: std::collections::BTreeSet<PathBuf> = disk
            .hits
            .iter()
            .filter_map(|p| p.parent().map(Path::to_path_buf))
            .collect();
        let pane = &mut self.panes[self.active];
        for dir in &dirs {
            pane.log_dir(dir);
        }
        pane.query = Some(disk.finish().with_seek(shown));
        pane.set_view(FileView::Showall);
        if let Some(path) = selected
            && let Some(i) = pane
                .files
                .iter()
                .position(|&f| pane.tree.path(f.dir).join(&pane.file(f).name) == path)
        {
            pane.file_state.select(Some(i));
        }
        let files = if found == 1 { "file" } else { "files" };
        self.message = Some(format!(
            "{} {files} found on the whole disk: Esc goes back to the folder, K changes the search, Ctrl+T tags them",
            crate::info::group(found as u64)
        ));
    }
}
