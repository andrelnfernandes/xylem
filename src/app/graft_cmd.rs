//! Graft (Alt+G) to another disk: the branch is copied whole, checked, and
//! only then deleted where it was. Within one disk a Graft is one rename
//! (see `App::graft`); here it is a Copy and a Prune, with the destination
//! taking its name only when all of the branch is in it.

use super::*;
use std::time::SystemTime;

/// A file or a link of a branch, as it was when the branch was listed.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Entry {
    path: PathBuf,
    size: u64,
    modified: Option<SystemTime>,
    link: bool,
}

/// What a branch has on disk, links not followed: read again after the copy
/// and compared, to tell whether it changed meanwhile.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Branch {
    files: Vec<Entry>,
    /// Each folder, the root first, with its permissions and its date.
    dirs: Vec<(PathBuf, u32, Option<SystemTime>)>,
    bytes: u64,
}

impl Branch {
    /// Lists the branch at `root`. Refuses what a copy cannot take along: a
    /// folder that cannot be read, a special file, another disk mounted
    /// inside.
    fn list(root: &Path) -> Result<Branch, String> {
        let cannot = |p: &Path, e: std::io::Error| format!("Cannot read {}: {e}", p.display());
        let meta = fs::symlink_metadata(root).map_err(|e| cannot(root, e))?;
        if !meta.is_dir() {
            return Err(format!("{} is not a folder", root.display()));
        }
        let disk = platform::device(root, &meta);
        let mut branch = Branch::default();
        let mut stack = vec![(root.to_path_buf(), meta)];
        while let Some((dir, meta)) = stack.pop() {
            let mut names: Vec<PathBuf> = fs::read_dir(&dir)
                .and_then(|entries| entries.map(|e| e.map(|e| e.path())).collect())
                .map_err(|e| cannot(&dir, e))?;
            names.sort();
            branch.dirs.push((
                dir,
                platform::unix_mode(&meta) & 0o7777,
                meta.modified().ok(),
            ));
            for path in names {
                let meta = fs::symlink_metadata(&path).map_err(|e| cannot(&path, e))?;
                let kind = meta.file_type();
                if kind.is_dir() {
                    if platform::device(&path, &meta) != disk {
                        return Err(format!(
                            "{} is another disk mounted inside the branch",
                            path.display()
                        ));
                    }
                    stack.push((path, meta));
                } else if kind.is_file() || kind.is_symlink() {
                    branch.bytes += meta.len();
                    branch.files.push(Entry {
                        path,
                        size: meta.len(),
                        modified: meta.modified().ok(),
                        link: kind.is_symlink(),
                    });
                } else {
                    return Err(format!(
                        "{} is a special file (a pipe, a socket or a device), which Graft cannot copy",
                        path.display()
                    ));
                }
            }
        }
        branch.files.sort();
        branch.dirs.sort();
        Ok(branch)
    }

    fn sources(&self) -> Vec<Source> {
        let source = |f: &Entry| Source {
            path: f.path.clone(),
            size: f.size,
        };
        self.files.iter().map(source).collect()
    }

    fn folders(&self) -> Vec<PathBuf> {
        self.dirs.iter().map(|(d, ..)| d.clone()).collect()
    }
}

/// Where a Graft to another disk is.
#[derive(Debug)]
enum Stage {
    /// Copying the branch to the temporary folder.
    Copy,
    /// The copy has its name: deleting the branch where it was.
    Delete,
    /// The copy failed, for this reason: deleting what was copied.
    Undo(String),
}

/// A Graft to another disk going on.
#[derive(Debug)]
pub(crate) struct Grafting {
    src: PathBuf,
    dest: PathBuf,
    /// The hidden folder next to `dest` the branch is copied to.
    tmp: PathBuf,
    branch: Branch,
    stage: Stage,
}

impl App {
    /// The destination is on another disk: lists the branch, refuses what
    /// cannot be copied, and asks, saying that this Graft is a copy and a
    /// delete.
    pub(crate) fn ask_graft_copy(&mut self, id: NodeId, dest: PathBuf) -> Result<(), String> {
        let src = self.tree.path(id);
        let into = dest.parent().unwrap_or(&dest);
        if self.on_rclone(&src) || self.on_rclone(into) {
            return Err(
                "Graft does not copy to or from a cloud mount: move the files instead".into(),
            );
        }
        let branch = Branch::list(&src)?;
        if let Some(space) = platform::disk_space(into)
            && space.available < branch.bytes
        {
            return Err(format!(
                "Not enough room in {}: the branch has {} and {} are free",
                into.display(),
                crate::info::human(branch.bytes),
                crate::info::human(space.available)
            ));
        }
        let question = format!(
            "Another disk: copy {} files ({}) to {} and delete the original?",
            crate::info::group(branch.files.len() as u64),
            crate::info::human(branch.bytes),
            dest.display()
        );
        self.ask(ConfirmKind::GraftCopy { id, dest }, question);
        Ok(())
    }

    /// Starts the copy of the branch `id` to a temporary folder next to
    /// `dest`. The rest follows from [`App::graft_next`], as each operation
    /// ends.
    pub(crate) fn start_graft_copy(&mut self, id: NodeId, dest: &Path) -> Result<(), String> {
        let src = self.tree.path(id);
        // Listed again: the question may have waited for its answer.
        let branch = Branch::list(&src)?;
        if dest.symlink_metadata().is_ok() {
            return Err(format!("{} already exists", dest.display()));
        }
        let tmp = platform::tmp_path(dest);
        // Never a folder that is already there: only what this Graft
        // creates is deleted when a copy is undone.
        fs::create_dir(&tmp).map_err(|e| format!("Cannot create {}: {e}", tmp.display()))?;
        let mut op = match Operation::transfer(OpKind::Copy, branch.sources(), &tmp, Some(&src)) {
            Ok(op) => op,
            Err(e) => {
                let _ = fs::remove_dir(&tmp);
                return Err(e);
            }
        };
        op.verb = Some("Grafting: copying");
        self.grafting = Some(Grafting {
            src,
            dest: dest.to_path_buf(),
            tmp,
            branch,
            stage: Stage::Copy,
        });
        self.start_op(op);
        Ok(())
    }

    /// An operation of a Graft to another disk ended (`cancelled`: by Esc):
    /// the next one, or the end.
    pub(crate) fn graft_next(&mut self, mut g: Grafting, op: Operation, cancelled: bool) {
        match std::mem::replace(&mut g.stage, Stage::Copy) {
            Stage::Copy => {
                let failed = if cancelled {
                    Err("cancelled".to_string())
                } else if let Some(e) = op.errors.first() {
                    Err(e.clone())
                } else if op.skipped > 0 {
                    Err("a file was skipped".to_string())
                } else {
                    settle(&g)
                };
                match failed {
                    Err(why) => self.graft_undo(g, why),
                    Ok(()) => {
                        let mut op = Operation::prune(g.branch.sources(), g.branch.folders());
                        op.verb = Some("Grafting: deleting the original");
                        g.stage = Stage::Delete;
                        self.grafting = Some(g);
                        self.start_op(op);
                    }
                }
            }
            Stage::Delete => {
                let mut said = format!("Grafted to {}", g.dest.display());
                if cancelled {
                    said.push_str(&format!(
                        ", but deleting the original was stopped: what is left is in {}",
                        g.src.display()
                    ));
                } else if let Some(e) = op.errors.first() {
                    said.push_str(&format!(
                        ", but {} of the original could not be deleted, first: {e}",
                        op.errors.len()
                    ));
                } else {
                    said.push_str(" (copied from another disk)");
                }
                self.graft_show(&g, true);
                self.message = Some(said);
            }
            Stage::Undo(why) => {
                let mut said = format!("Graft stopped, nothing was moved: {why}");
                if cancelled || !op.errors.is_empty() {
                    said.push_str(&format!(
                        ". Part of the copy is left in {}",
                        g.tmp.display()
                    ));
                }
                self.graft_show(&g, false);
                self.message = Some(said);
            }
        }
    }

    /// The copy did not get to its end: deletes what was copied, which is
    /// all in the folder this Graft created.
    fn graft_undo(&mut self, mut g: Grafting, why: String) {
        match Branch::list(&g.tmp) {
            Ok(copied) => {
                let mut op = Operation::prune(copied.sources(), copied.folders());
                op.verb = Some("Grafting: undoing the copy");
                g.stage = Stage::Undo(why);
                self.grafting = Some(g);
                self.start_op(op);
            }
            Err(e) => {
                self.graft_show(&g, false);
                self.message = Some(format!(
                    "Graft stopped, nothing was moved: {why}. The copy is left in {} ({e})",
                    g.tmp.display()
                ));
            }
        }
    }

    /// Rereads both places in every window; with `moved`, the cursor goes
    /// to the branch in its new one.
    fn graft_show(&mut self, g: &Grafting, moved: bool) {
        let mut changed = vec![g.dest.clone()];
        changed.extend(g.src.parent().map(Path::to_path_buf));
        changed.extend(g.dest.parent().map(Path::to_path_buf));
        self.rescan_everywhere(&changed);
        if !moved {
            return;
        }
        // The old place may be gone, or still there with what was left.
        if let Some(parent) = g.src.parent()
            && let Some(id) = self.tree.find(parent)
        {
            self.tree.rescan(id);
            self.refresh_rows(id);
            self.refresh_files();
        }
        self.goto(&g.dest);
        if let Some(into) = g.dest.parent() {
            self.remember_place(&into.to_string_lossy());
        }
    }
}

/// The copy ended with no error: makes it the branch. Creates the folders
/// no file needed, checks each file, checks that the original is as it was
/// listed, gives the folders their permissions and dates, and renames the
/// temporary folder to its name.
fn settle(g: &Grafting) -> Result<(), String> {
    let there = |p: &Path| g.tmp.join(p.strip_prefix(&g.src).unwrap_or(p));
    for (dir, ..) in &g.branch.dirs {
        let copy = there(dir);
        fs::create_dir_all(&copy).map_err(|e| format!("Cannot create {}: {e}", copy.display()))?;
    }
    for file in &g.branch.files {
        let copy = there(&file.path);
        let same = fs::symlink_metadata(&copy).is_ok_and(|m| {
            m.file_type().is_symlink() == file.link && (file.link || m.len() == file.size)
        });
        if !same {
            return Err(format!("the copy of {} is not right", file.path.display()));
        }
    }
    if Branch::list(&g.src)? != g.branch {
        return Err(format!(
            "{} changed while it was being copied",
            g.src.display()
        ));
    }
    if g.dest.symlink_metadata().is_ok() {
        return Err(format!("{} already exists", g.dest.display()));
    }
    // The deepest first: a folder gets its date after all in it is there,
    // and one that cannot be written to is closed last.
    for (dir, mode, modified) in g.branch.dirs.iter().rev() {
        let copy = there(dir);
        #[cfg(unix)]
        platform::set_mode(&copy, *mode)
            .map_err(|e| format!("Cannot set the permissions of {}: {e}", copy.display()))?;
        #[cfg(not(unix))]
        let _ = mode;
        // The date of a folder, where the system lets it be set.
        if let Some(modified) = modified {
            let _ = fs::File::open(&copy).and_then(|f| f.set_modified(*modified));
        }
    }
    fs::rename(&g.tmp, &g.dest).map_err(|e| format!("Cannot name {}: {e}", g.dest.display()))
}
