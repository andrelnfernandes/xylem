//! `xy --chooser-file` (docs/plans/chooser-file.md): Enter chooses the
//! tagged files of the list, or the one under the cursor, or with
//! `--chooser-dir` the folder, and Xylem quits for `main` to write them.

use super::*;

impl App {
    /// Why Choose cannot run here, or `None`. Also what the footer asks
    /// before it shows Enter.
    pub(crate) fn choose_refusal(&self) -> Option<String> {
        if self.chooser.is_none() {
            return Some("Choose is for xy --chooser-file".into());
        }
        // Paths that the program that called cannot open, or that would
        // name another file on this disk.
        if self.remote.is_some() {
            return Some("These files are on another machine: choose files of this one".into());
        }
        if self.archive.is_some() {
            return Some("These files are inside an archive: choose files on the disk".into());
        }
        None
    }

    /// `xy --chooser-file FILE path/to/a/file`: the file window, with the
    /// cursor on that file of the root. One the list leaves out (hidden, or
    /// not there any more) leaves the cursor in the tree, as with a folder.
    pub(crate) fn start_at_file(&mut self, name: &std::ffi::OsStr) {
        let dir = self.current();
        if let Some(i) = self
            .files
            .iter()
            .position(|&f| f.dir == dir && self.file(f).name == name)
        {
            self.file_state.select(Some(i));
            self.focus = Focus::Files;
        }
    }

    /// Enter in the chooser: what is chosen, then the way out.
    pub(crate) fn choose(&mut self) {
        match self.chosen_paths() {
            Ok(paths) => {
                self.chosen = Some(paths);
                self.quit_choosing();
            }
            Err(why) => self.message = Some(why),
        }
    }

    /// The paths Enter would choose: the folder (`--chooser-dir`), the file
    /// under the cursor (`--chooser-one`, or nothing tagged), or the tagged
    /// files of the list. A name the caller could misread refuses them all.
    pub(crate) fn chosen_paths(&self) -> Result<Vec<PathBuf>, String> {
        let Some(chooser) = &self.chooser else {
            return Err("Choose is for xy --chooser-file".into());
        };
        let paths = if chooser.dir {
            vec![self.current_path()]
        } else {
            let tagged = self.tagged_items();
            if chooser.one || tagged.is_empty() {
                match self.selected_file() {
                    Some(f) if self.focus == Focus::Files => vec![self.file_path(f)],
                    _ => return Err("No file to choose: Enter goes to the files".into()),
                }
            } else {
                tagged.into_iter().map(|(_, path)| path).collect()
            }
        };
        if let Some(why) = paths
            .iter()
            .find_map(|p| crate::chooser::refusal(p, chooser.nul))
        {
            return Err(why);
        }
        Ok(paths)
    }

    /// Quits with what was chosen, past the same questions as Q, but not
    /// `confirm_quit`: Enter here already said what to do.
    fn quit_choosing(&mut self) {
        if self.remote_send().is_some() {
            self.quit_while_sending(None);
        } else if self.unsent_copies() > 0 {
            self.ask_quit_unsent(None);
        } else if let Some(prog) = self.terminal_program() {
            let q = format!("The terminal is running {prog}. Choose and quit anyway?");
            self.ask(ConfirmKind::Quit, q);
        } else {
            self.should_quit = true;
        }
    }
}
