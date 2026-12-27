use super::*;

impl App {
    /// Back from an external program: the disk may have changed.
    /// Alt+X (or Alt+Z, in full screen): shows the terminal, starting the
    /// shell the first time. If the shell is waiting at the prompt, it goes
    /// to the tree's directory and `$XY_TAGGED` gets the tagged files.
    pub(crate) fn show_terminal(&mut self, full: Option<bool>) {
        let dir = self.current_path();
        let tagged: Vec<PathBuf> = self.sources(true).into_iter().map(|s| s.path).collect();
        let remote = self.remote.clone();
        self.switch_terminal(remote.as_ref().map(|r| r.address.destination()));
        if self.terminal.is_none() {
            let spawned = match &remote {
                // ssh -t to the window's machine, starting in its directory;
                // ssh itself runs here, in the home directory.
                Some(r) => {
                    let (program, args) = r.terminal_command(&dir);
                    let home = platform::home_dir().unwrap_or_else(std::env::temp_dir);
                    Terminal::spawn_remote(&program, &args, &home)
                }
                None => {
                    let history = self
                        .options
                        .terminal_history
                        .then(platform::state_dir)
                        .flatten();
                    Terminal::spawn(&dir, history.as_deref())
                }
            };
            match spawned {
                Ok(t) => {
                    self.terminal = Some(t);
                    self.terminal_cwd = Some(dir.clone());
                    self.terminal_tagged.clear();
                    self.terminal_remote = remote.clone();
                }
                Err(e) => {
                    self.message = Some(format!("Cannot start the shell: {e}"));
                    return;
                }
            }
        }
        if remote.is_some() {
            // Nothing is typed into a remote shell: Xylem cannot tell whether
            // a program is running there.
            self.terminal_focus = true;
            if let Some(full) = full {
                self.terminal_full = full;
            }
            return;
        }
        let shell_dir = self.terminal.as_ref().and_then(Terminal::cwd);
        let shell_dir = shell_dir.or_else(|| self.terminal_cwd.clone());
        let cd = (shell_dir.as_ref() != Some(&dir)).then_some(dir.as_path());
        if let Some(t) = &mut self.terminal
            && (cd.is_some() || tagged != self.terminal_tagged)
            && t.at_prompt()
        {
            t.sync(cd, &tagged);
            self.terminal_tagged = tagged;
        }
        self.terminal_cwd = Some(dir);
        self.terminal_focus = true;
        if let Some(full) = full {
            self.terminal_full = full;
        }
    }

    /// Keys while the terminal is on screen: everything goes to the shell,
    /// except the terminal commands (Alt+X back to Xylem, Alt+Z full screen,
    /// Alt+O types the tagged files) and Shift+PgUp/PgDn (scrollback).
    pub(crate) fn terminal_key(&mut self, key: KeyEvent) {
        match self.keymap.lookup(key, self.focus) {
            Some(Command::Terminal) => return self.hide_terminal(),
            Some(Command::TerminalFull) => {
                self.terminal_full = !self.terminal_full;
                return;
            }
            Some(Command::TerminalTagged) => return self.type_tagged(),
            _ => {}
        }
        let shift = key.modifiers == KeyModifiers::SHIFT;
        let Some(t) = &mut self.terminal else {
            self.terminal_focus = false;
            return;
        };
        match key.code {
            KeyCode::PageUp if shift => t.scroll(10),
            KeyCode::PageDown if shift => t.scroll(-10),
            _ => t.send_key(key),
        }
    }

    /// Puts on screen the terminal of `host` (`None`: this machine),
    /// parking the one that was there; it keeps running.
    fn switch_terminal(&mut self, host: Option<String>) {
        if host == self.terminal_host {
            return;
        }
        if let Some(t) = self.terminal.take() {
            let parked = (self.terminal_host.take(), t, self.terminal_remote.take());
            self.parked_terminals.push(parked);
        }
        self.terminal_remote = None;
        if let Some(i) = self.parked_terminals.iter().position(|(h, ..)| *h == host) {
            let (_, t, remote) = self.parked_terminals.swap_remove(i);
            self.terminal = Some(t);
            self.terminal_remote = remote;
        }
        self.terminal_host = host;
        self.terminal_cwd = None;
        self.terminal_tagged.clear();
    }

    /// Types the tagged files at the cursor, quoted and relative to the
    /// shell's directory when inside it.
    pub(crate) fn type_tagged(&mut self) {
        if self.terminal.as_ref().is_some_and(Terminal::is_remote) {
            self.message = Some("Alt+O types local files; not in a remote terminal yet".into());
            return;
        }
        let tagged = self.sources(true);
        let Some(t) = &mut self.terminal else {
            return;
        };
        if tagged.is_empty() {
            return;
        }
        let cwd = t.cwd().unwrap_or_default();
        let paths: Vec<PathBuf> = tagged
            .into_iter()
            .map(|s| typed_path(s.path, &cwd))
            .collect();
        let text = shell::expand("%t ", None, &paths, Path::new(""));
        t.write(text.as_encoded_bytes());
    }

    pub(crate) fn hide_terminal(&mut self) {
        self.terminal_focus = false;
        // What the commands changed on disk.
        let dirs: Vec<PathBuf> = self.watched_dirs().into_iter().collect();
        self.rescan_everywhere(&dirs);
    }

    /// Called by the main loop: notices when the shell exits and makes the
    /// tree follow its `cd`s. Returns whether the terminal must be redrawn.
    pub fn terminal_tick(&mut self) -> bool {
        let Some(t) = &mut self.terminal else {
            return false;
        };
        if t.exited() {
            self.terminal = None;
            self.terminal_remote = None;
            self.terminal_cwd = None;
            self.terminal_tagged.clear();
            if self.terminal_focus {
                self.hide_terminal();
            }
            self.message = Some("The terminal's shell has exited".into());
            return true;
        }
        let dirty = t.take_dirty();
        if dirty {
            t.on_output();
        }
        // A remote shell: the directory it reports (OSC 7), inside the window.
        if dirty
            && t.is_remote()
            && let Some(reported) = t.reported_dir()
            && let Some(remote) = self.terminal_remote.clone()
        {
            let reported = PathBuf::from(reported);
            if self.terminal_cwd.as_ref() != Some(&reported) {
                self.terminal_cwd = Some(reported.clone());
                self.message = None;
                let inside = remote.virtual_path(&reported.to_string_lossy());
                match inside {
                    Some(path) if self.current_path() == path || self.goto(&path) => {}
                    _ => {
                        self.message = Some(format!(
                            "The shell is in {} on {}, outside the tree",
                            reported.display(),
                            remote.address.destination()
                        ));
                    }
                }
            }
            return dirty;
        }
        if dirty
            && let Some(cwd) = t.cwd()
            && self.terminal_cwd.as_ref() != Some(&cwd)
        {
            self.terminal_cwd = Some(cwd.clone());
            let cwd = crate::platform::canonicalize(&cwd).unwrap_or(cwd);
            self.message = None;
            if self.current_path() != cwd && !self.goto(&cwd) {
                // Outside the tree's root (or hidden): the tree stays where
                // it got, and says why.
                self.message = Some(format!(
                    "The shell is in {}, outside the tree ({} logs another directory)",
                    cwd.display(),
                    self.keymap.key_for(Command::Log).unwrap_or("L".into())
                ));
            }
        }
        dirty
    }

    pub fn after_external(&mut self, result: std::io::Result<std::process::ExitStatus>) {
        let remote = self.external_remote.take();
        // 255 is ssh's own code (not the container's, through docker).
        let over_ssh = remote
            .as_ref()
            .is_some_and(|r| r.address.via == crate::remote::Via::Ssh);
        let failed = match &result {
            Ok(status) if !status.success() => Some(status.to_string()),
            _ => None,
        };
        self.message = match result {
            Ok(status) if status.success() => None,
            Ok(status) if over_ssh && status.code() == Some(255) => Some(
                "Command finished with exit status: 255 (also ssh's own code: the connection may have failed)"
                    .into(),
            ),
            Ok(status) => Some(format!("Command finished with {status}")),
            Err(e) => Some(format!("Cannot run command: {e}")),
        };
        self.reload_after_edit();
        if let Some(remote) = remote {
            self.reread_remote(&remote.address);
        }
        self.after_remote_editor(failed);
    }

    /// Rereads, through SFTP, the folders open in the windows on the machine
    /// at `address` (inotify does not see the server). Local windows are left
    /// as they are.
    fn reread_remote(&mut self, address: &crate::remote::Address) {
        let same = |p: &Pane| {
            p.remote
                .as_ref()
                .is_some_and(|r| r.address.same_machine(address))
        };
        let dirs: Vec<PathBuf> = self
            .panes
            .iter()
            .filter(|p| same(p))
            .map(Pane::current_path)
            .collect();
        for pane in self.panes.iter_mut().filter(|p| same(p)) {
            pane.rescan_paths(&dirs);
        }
    }

    /// Rescans watched directories and reloads the open viewer (or diff) after
    /// an external or framed editor finishes.
    pub(crate) fn reload_after_edit(&mut self) {
        let dirs: Vec<PathBuf> = self.watched_dirs().into_iter().collect();
        self.rescan_everywhere(&dirs);
        // Back from the editor (E in the viewer): shows the new contents
        // (in a diff, the new diff).
        if let Some(v) = &mut self.viewer {
            let in_diff = v.behind.is_some();
            let file = match &mut v.behind {
                Some(file) => &mut **file,
                None => v,
            };
            if file.on_disk
                && let Err(e) = file.reload()
            {
                self.viewer = None;
                self.tagged_view = None;
                self.message = Some(format!("Cannot view file: {e}"));
                return;
            }
            if in_diff {
                let file = self.viewer.take().and_then(|v| v.behind).map(|b| *b);
                self.viewer = file;
                self.git_status.borrow_mut().invalidate();
                self.refresh_git();
                self.toggle_diff();
            }
        }
    }

    /// Starts the editor inside Xylem's frame (`editor_in_frame = true`).
    #[cfg(test)]
    pub fn start_framed_editor(&mut self, ext: External) -> anyhow::Result<()> {
        self.start_framed(ext, false)
    }

    /// Starts an editor, or a player (P), inside Xylem's frame.
    pub fn start_framed(&mut self, ext: External, player: bool) -> anyhow::Result<()> {
        let path = ext.file.clone().unwrap_or_default();
        let program = ext.program_name();
        let theme = (self.options.editor_theme && !player)
            .then(|| write_vim_theme(true))
            .flatten();
        let script = theme.as_ref().map(|(_, s)| s.as_path());
        match Terminal::spawn_external(&ext, script) {
            Ok(term) => {
                self.editor_pty = Some(EditorPty {
                    path,
                    program,
                    term,
                    theme_dir: theme.map(|(d, _)| d),
                    player,
                });
                Ok(())
            }
            Err(e) => {
                if let Some((dir, _)) = theme {
                    let _ = std::fs::remove_dir_all(dir);
                }
                Err(e)
            }
        }
    }

    /// Called by the main loop while a framed editor is open: notices when it
    /// exits (returning to the file list or viewer) and returns whether the
    /// screen must be redrawn.
    pub fn editor_tick(&mut self) -> bool {
        let Some(ed) = &mut self.editor_pty else {
            return false;
        };
        if ed.term.exited() {
            // An editor quitting with an error (Vim's :cq) sends nothing.
            let failed = ed.term.failure();
            let player = ed.player;
            self.editor_pty = None;
            if player {
                // A player changes no file.
                return true;
            }
            self.reload_after_edit();
            self.after_remote_editor(failed);
            return true;
        }
        ed.term.take_dirty()
    }

    /// A program running in the built-in terminal (not just the shell at its
    /// prompt), which quitting would end, maybe with unsaved work.
    pub(crate) fn terminal_program(&mut self) -> Option<String> {
        let describe = |host: &Option<String>, t: &mut Terminal| match (t.is_remote(), host) {
            (true, Some(host)) if !t.exited() => Some(format!("a session on {host}")),
            (true, _) => None,
            (false, _) => t.foreground_program(),
        };
        let host = self.terminal_host.clone();
        if let Some(t) = &mut self.terminal
            && let Some(program) = describe(&host, t)
        {
            return Some(program);
        }
        self.parked_terminals
            .iter_mut()
            .find_map(|(host, t, _)| describe(host, t))
    }
}

/// Writes a temporary Vim/Neovim highlight script matching the active Xylem
/// theme into a private directory (`0700`). Returns `(dir, script_path)` so
/// the caller can delete `dir` when the editor finishes.
pub fn write_vim_theme(in_frame: bool) -> Option<(PathBuf, PathBuf)> {
    let dir = crate::term::private_dir().ok()?;
    let script = dir.join("theme.vim");
    let contents = config::theme().vim_script(in_frame);
    if std::fs::write(&script, contents).is_err() {
        let _ = std::fs::remove_dir_all(&dir);
        return None;
    }
    Some((dir, script))
}

/// How Alt+O types `path` in a shell at `cwd`: relative when it is inside.
/// A name starting with `-` gets `./`, or the command would take it for an
/// option (`rm -rf`).
fn typed_path(path: PathBuf, cwd: &Path) -> PathBuf {
    match path.strip_prefix(cwd) {
        Ok(rel) if !cwd.as_os_str().is_empty() => {
            if rel.as_os_str().as_encoded_bytes().first() == Some(&b'-') {
                Path::new(".").join(rel)
            } else {
                rel.to_path_buf()
            }
        }
        _ => path,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_like_options_are_typed_with_dot_slash() {
        let cwd = Path::new("/w");
        let typed = |p: &str| typed_path(PathBuf::from(p), cwd);
        assert_eq!(typed("/w/a.txt"), Path::new("a.txt"));
        assert_eq!(typed("/w/-rf"), Path::new("./-rf"));
        assert_eq!(typed("/w/sub/-x"), Path::new("sub/-x"));
        assert_eq!(typed("/elsewhere/-x"), Path::new("/elsewhere/-x"));
        assert_eq!(
            typed_path(PathBuf::from("-x"), Path::new("")),
            Path::new("-x")
        );
    }

    #[cfg(unix)]
    #[test]
    fn framed_editor_runs_in_pty_and_reloads_when_done() {
        let tmp = crate::testing::tempdir();
        let file = tmp.path().join("note.txt");
        std::fs::write(&file, "before\n").unwrap();

        let mut app = App::new(tmp.path().to_path_buf());
        app.apply(Command::SwitchWindow);
        app.apply(Command::View);
        assert!(app.viewer.is_some());

        let ext = shell::editor_command("printf 'after\\n' > %f", &file, tmp.path());
        app.start_framed_editor(ext).unwrap();
        assert_eq!(app.editor_pty.as_ref().unwrap().program, "printf");

        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while app.editor_pty.is_some() && std::time::Instant::now() < deadline {
            app.editor_tick();
            std::thread::sleep(Duration::from_millis(15));
        }
        assert!(app.editor_pty.is_none(), "framed editor did not exit");
        let lines = app.viewer.as_mut().unwrap().styled(5);
        assert_eq!(lines[0].segments[0].0, "after");
    }
}
