//! Alt+N in seeK: the indexes screen (`crate::indexes`), and the making,
//! updating and deleting of the indexes of words and the catalogs of disks.

use super::*;
use crate::indexes::{Indexes, What};

impl App {
    /// Alt+N in the seeK box: the indexes, over the box, which comes back
    /// with Esc. W and F act on the folder the box started at.
    pub(crate) fn open_indexes(&mut self) {
        if self.remote.is_some() || self.archive.is_some() {
            self.message = Some("The indexes are only for folders of this machine".into());
            return;
        }
        let Some(seek) = self.seek.take() else {
            return;
        };
        let origin = self.tree.path(seek.origin);
        self.indexes = Some(Indexes::new(origin, Some(Box::new(seek))));
    }

    /// Esc: the box again, searching anew (an index may have changed).
    pub(crate) fn close_indexes(&mut self) {
        let Some(ix) = self.indexes.take() else {
            return;
        };
        if let Some(mut seek) = ix.seek {
            seek.invalidate();
            self.seek = Some(*seek);
            self.seek_search();
        }
    }

    pub(crate) fn indexes_key(&mut self, key: KeyEvent) {
        let Some(ix) = &mut self.indexes else {
            return;
        };
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Esc => self.close_indexes(),
            KeyCode::Up => ix.move_cursor(-1),
            KeyCode::Down => ix.move_cursor(1),
            KeyCode::PageUp => ix.move_cursor(-10),
            KeyCode::PageDown => ix.move_cursor(10),
            KeyCode::Home if ctrl => ix.selected = 0,
            KeyCode::End if ctrl => ix.move_cursor(isize::MAX),
            KeyCode::Char('w' | 'W') => {
                let origin = ix.origin.clone();
                self.index_words(origin);
            }
            KeyCode::Char('f' | 'F') => {
                let top = crate::disk_walk::top_of(&ix.origin);
                self.catalog_disk(top);
            }
            KeyCode::F(2) => self.pick_folder_to_index(),
            KeyCode::Enter | KeyCode::Char('u' | 'U') => {
                let Some(entry) = ix.selected().cloned() else {
                    self.message = Some("No index yet: W, F or F2 makes one".into());
                    return;
                };
                match entry.what {
                    What::Words => self.index_words(entry.path),
                    What::Disk => self.catalog_disk(entry.path),
                }
            }
            KeyCode::Delete | KeyCode::Char('d' | 'D') => {
                let Some(entry) = ix.selected().cloned() else {
                    return;
                };
                let question = match entry.what {
                    What::Words => format!(
                        "Delete the index of the words of {}? (it can be made again)",
                        entry.path.display()
                    ),
                    What::Disk => format!(
                        "Delete the catalog of the disk {}? (it can be made again)",
                        entry.path.display()
                    ),
                };
                self.ask(
                    crate::app::prompts::ConfirmKind::DeleteIndex {
                        what: entry.what,
                        path: entry.path,
                    },
                    question,
                );
            }
            _ => {}
        }
    }

    /// W, F2, or Enter on a line of words: indexes the words of `root`,
    /// read from the disk.
    pub(crate) fn index_words(&mut self, root: PathBuf) {
        if !crate::index::available() {
            self.message = Some("This Xylem was built without the index of words".into());
            return;
        }
        if self.tree.reads_slowly(&root) {
            self.message = Some("No index on a cloud mount: each file would be downloaded".into());
            return;
        }
        let ignore = self.options.index_ignore.clone();
        self.index_job = Some(crate::index::IndexJob::start(root, ignore));
    }

    /// F, or Enter on a line of a disk: makes the catalog of the disk `top`.
    pub(crate) fn catalog_disk(&mut self, top: PathBuf) {
        if self.tree.reads_slowly(&top) {
            self.message = Some("No catalog of a cloud mount".into());
            return;
        }
        self.catalog_job = Some(crate::catalog::CatalogJob::start(top));
    }

    /// F2: a folder picked in the tree, whose words are then indexed.
    fn pick_folder_to_index(&mut self) {
        let Some(ix) = &self.indexes else {
            return;
        };
        let start = ix.origin.clone();
        let windows: Vec<(PathBuf, PathBuf, bool)> = self
            .panes
            .iter()
            .map(|p| {
                let p = p.outer.as_deref().unwrap_or(p);
                (p.tree.path(ROOT), p.current_path(), p.tree.show_hidden)
            })
            .collect();
        self.picker = Some(Picker::new(&windows, self.active, &start));
    }

    /// Yes to the question of Del.
    pub(crate) fn delete_index_entry(&mut self, what: What, path: &Path) {
        self.message = Some(match what {
            What::Words => match crate::index::delete(path) {
                Ok(true) => format!("The index of {} was deleted", path.display()),
                Ok(false) => format!("{} has no index", path.display()),
                Err(e) => format!("Cannot delete the index of {}: {e}", path.display()),
            },
            What::Disk => match crate::catalog::delete(path) {
                Ok(true) => format!("The catalog of {} was deleted", path.display()),
                Ok(false) => format!("{} has no catalog", path.display()),
                Err(e) => format!("Cannot delete the catalog of {}: {e}", path.display()),
            },
        });
        if let Some(ix) = &mut self.indexes {
            ix.reload();
        }
    }
}
