//! F2 in prompts that ask for a folder (Copy, Move, Log, and the folder of
//! Ctrl+B and F5): picks it in a tree, as in ZTreeWin. In the prompt of J,
//! it picks a file: Enter on a folder goes to its files.
//!
//! Each window's tree is opened again, with its own cursor: browsing here
//! never moves the windows behind it.

use std::path::{Path, PathBuf};

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

use crate::input::Command;
use crate::keymap::Keymap;
use crate::pane::{Focus, Pane};

pub struct Picker {
    /// One tree per window (Tab switches, with the screen split).
    pub panes: Vec<Pane>,
    pub active: usize,
    /// Picks a file (J), not a folder.
    pub files: bool,
}

/// What a key did in the picker.
#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Stay,
    Cancel,
    Chosen(PathBuf),
}

impl Picker {
    /// `windows`: for each window, its root and current directory. Starts in
    /// the active one, at `start` when it is inside its tree.
    pub fn new(windows: &[(PathBuf, PathBuf, bool)], active: usize, start: &Path) -> Self {
        let panes = windows
            .iter()
            .enumerate()
            .map(|(i, (root, current, show_hidden))| {
                let mut pane = Pane::new(root.clone());
                pane.tree.show_hidden = *show_hidden;
                if !(i == active && pane.goto(start)) {
                    pane.goto(current);
                }
                pane
            })
            .collect();
        Picker {
            panes,
            active,
            files: false,
        }
    }

    /// The same, picking a file: Enter on a folder goes to its files, and
    /// Enter on a file chooses it.
    pub fn for_file(windows: &[(PathBuf, PathBuf, bool)], active: usize, start: &Path) -> Self {
        Picker {
            files: true,
            ..Picker::new(windows, active, start)
        }
    }

    /// Puts on screen what its windows read in the background.
    pub fn apply_reads(&mut self) {
        for pane in &mut self.panes {
            pane.apply_reads();
        }
    }

    pub fn reading(&self) -> bool {
        self.panes.iter().any(|p| p.tree.reading())
    }

    pub fn pane(&self) -> &Pane {
        &self.panes[self.active]
    }

    pub fn pane_mut(&mut self) -> &mut Pane {
        &mut self.panes[self.active]
    }

    pub fn handle_key(&mut self, key: KeyEvent, keymap: &Keymap) -> Outcome {
        // Picking a file, the cursor may be on the files of a folder.
        let focus = if self.files {
            self.pane().focus
        } else {
            Focus::Tree
        };
        match key.code {
            KeyCode::Esc if focus == Focus::Files => {
                self.pane_mut().focus = Focus::Tree;
                return Outcome::Stay;
            }
            KeyCode::Esc | KeyCode::F(2) => return Outcome::Cancel,
            KeyCode::Enter => {
                let files = self.files;
                let pane = self.pane_mut();
                return match (focus, pane.selected_file()) {
                    (Focus::Tree, _) if files => {
                        // Logged, if it was not: its files are read.
                        pane.apply_tree(Command::Expand);
                        pane.focus = Focus::Files;
                        Outcome::Stay
                    }
                    (Focus::Tree, _) => Outcome::Chosen(pane.current_path()),
                    (Focus::Files, Some(f)) => Outcome::Chosen(pane.file_path(f)),
                    (Focus::Files, None) => Outcome::Stay,
                };
            }
            KeyCode::Tab | KeyCode::BackTab if self.panes.len() > 1 => {
                self.active = (self.active + 1) % self.panes.len();
                return Outcome::Stay;
            }
            KeyCode::Char(c)
                if !key
                    .modifiers
                    .intersects(KeyModifiers::CONTROL | KeyModifiers::ALT)
                    && (c.is_uppercase() || c.is_ascii_digit()) =>
            {
                self.pane_mut().spell_jump(c);
                return Outcome::Stay;
            }
            _ => {}
        }
        // The tree's or the file list's own movement keys, as configured.
        match keymap.lookup(key, focus) {
            Some(
                cmd @ (Command::Up
                | Command::Down
                | Command::PageUp
                | Command::PageDown
                | Command::Home
                | Command::End
                | Command::Left
                | Command::Right),
            ) if focus == Focus::Files => self.pane_mut().apply_files(cmd),
            Some(
                cmd @ (Command::Up
                | Command::Down
                | Command::PageUp
                | Command::PageDown
                | Command::Home
                | Command::End
                | Command::Expand
                | Command::Collapse
                | Command::Release),
            ) if focus == Focus::Tree => {
                // Nothing to release in the picker: `-` only collapses.
                let cmd = match cmd {
                    Command::Release => Command::Collapse,
                    cmd => cmd,
                };
                self.pane_mut().apply_tree(cmd);
            }
            _ => {}
        }
        Outcome::Stay
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn browses_and_chooses() {
        let tmp = crate::testing::tempdir();
        let root = tmp.path().to_path_buf();
        fs::create_dir_all(root.join("a/deep")).unwrap();
        fs::create_dir_all(root.join("b")).unwrap();
        let km = Keymap::default();

        // Starts at `start` (inside the tree), else at the current directory.
        let mut p = Picker::new(
            &[(root.clone(), root.clone(), true)],
            0,
            &root.join("a/deep"),
        );
        assert_eq!(p.pane().current_path(), root.join("a/deep"));
        p.handle_key(key(KeyCode::Char('B')), &km);
        assert_eq!(p.pane().current_path(), root.join("b"));
        assert_eq!(
            p.handle_key(key(KeyCode::Enter), &km),
            Outcome::Chosen(root.join("b"))
        );

        let mut p = Picker::new(
            &[(root.clone(), root.join("a"), true)],
            0,
            Path::new("/nowhere"),
        );
        assert_eq!(p.pane().current_path(), root.join("a"));
        p.handle_key(key(KeyCode::Up), &km);
        assert_eq!(p.pane().current_path(), root);
        assert_eq!(p.handle_key(key(KeyCode::Esc), &km), Outcome::Cancel);
    }

    #[test]
    fn tab_switches_between_windows() {
        let (one, two) = (crate::testing::tempdir(), crate::testing::tempdir());
        let (one, two) = (one.path().to_path_buf(), two.path().to_path_buf());
        let windows = [
            (one.clone(), one.clone(), true),
            (two.clone(), two.clone(), true),
        ];
        let mut p = Picker::new(&windows, 0, &one);
        let km = Keymap::default();
        p.handle_key(key(KeyCode::Tab), &km);
        assert_eq!(
            p.handle_key(key(KeyCode::Enter), &km),
            Outcome::Chosen(two.clone())
        );
        p.handle_key(key(KeyCode::Tab), &km);
        assert_eq!(p.pane().current_path(), one);
    }

    #[test]
    fn picking_a_file_esc_goes_back_to_the_folders() {
        let tmp = crate::testing::tempdir();
        let root = tmp.path().to_path_buf();
        fs::create_dir_all(root.join("empty")).unwrap();
        fs::write(root.join("f.txt"), "f").unwrap();
        let km = Keymap::default();
        let mut p = Picker::for_file(&[(root.clone(), root.clone(), true)], 0, &root);
        p.handle_key(key(KeyCode::Enter), &km);
        assert_eq!(p.pane().focus, Focus::Files);
        p.handle_key(key(KeyCode::Esc), &km);
        assert_eq!(p.pane().focus, Focus::Tree);
        // A folder without files: Enter there chooses nothing.
        p.handle_key(key(KeyCode::Down), &km);
        assert_eq!(p.pane().current_path(), root.join("empty"));
        p.handle_key(key(KeyCode::Enter), &km);
        assert_eq!(p.handle_key(key(KeyCode::Enter), &km), Outcome::Stay);
        p.handle_key(key(KeyCode::Esc), &km);
        assert_eq!(p.handle_key(key(KeyCode::Esc), &km), Outcome::Cancel);
    }
}
