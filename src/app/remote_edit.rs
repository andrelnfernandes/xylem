//! `E` on a remote machine: a copy of the file is brought here, the editor
//! runs on it, and on return it is written over the file itself on the
//! server, then read back (docs/plans/ssh-edit.md).

use std::io::{self, Read};
use std::path::Component;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, TryRecvError};

use super::*;
use crate::remote::Remote;
use crate::remote::edit::{self, EDIT_LIMIT, Fetched};

/// A file of a remote machine being edited, until its copy is sent (or
/// there is nothing to send).
pub(crate) struct RemoteEdit {
    remote: Arc<Remote>,
    /// The path of the window's tree it was started from.
    clicked: PathBuf,
    /// Its canonical path on the server: what is rewritten.
    real: Vec<u8>,
    /// The name shown: the last component of `real`.
    name: String,
    /// The local copy the editor opens, in a folder of its own.
    copy: PathBuf,
    /// What the server had when it was brought: the copy unchanged sends
    /// nothing, and a server that no longer has it is not overwritten.
    original: Vec<u8>,
}

/// The work of a remote edit in the background, one at a time.
pub(crate) enum EditJob {
    /// Bringing the file `clicked` (a path of the window's tree).
    Download {
        remote: Arc<Remote>,
        clicked: PathBuf,
        rx: Receiver<io::Result<Fetched>>,
    },
    /// Sending the edit whose copy is `copy`.
    Send { copy: PathBuf, rx: Receiver<Sent> },
}

/// How a send ended.
pub(crate) enum Sent {
    /// Written; the number is the size of what was sent.
    Saved(u64),
    /// The server no longer has the bytes the copy was made from.
    Changed,
    Failed(io::Error),
}

impl App {
    /// `E` on `path`, a file of the active window's tree on a remote
    /// machine: brings it over in the background, then opens the editor.
    pub(crate) fn edit_remote(&mut self, path: PathBuf) {
        if self.remote_edit_job.is_some() {
            self.message = Some("Wait for the remote edit in progress".into());
            return;
        }
        let Some(remote) = self.remote.clone() else {
            return;
        };
        let (tx, rx) = mpsc::channel();
        let (r, p) = (remote.clone(), path.clone());
        std::thread::spawn(move || {
            let _ = tx.send(edit::fetch(&r, &p));
        });
        self.message = Some(format!(
            "Downloading {} from {}...",
            clicked_name(&path),
            remote.address.destination()
        ));
        self.remote_edit_job = Some(EditJob::Download {
            remote,
            clicked: path,
            rx,
        });
    }

    /// Whether Esc now drops a download: the send has no Esc, since stopping
    /// it midway would cut the file on the server.
    pub(crate) fn downloading_remote_edit(&self) -> bool {
        matches!(self.remote_edit_job, Some(EditJob::Download { .. }))
    }

    /// While a send goes on, why Xylem cannot quit yet.
    pub(crate) fn remote_send(&self) -> Option<String> {
        let Some(EditJob::Send { copy, .. }) = &self.remote_edit_job else {
            return None;
        };
        let edit = self.remote_edits.iter().find(|e| &e.copy == copy)?;
        Some(format!(
            "Sending {} to {}; quit when it is saved",
            edit.name,
            edit.remote.address.destination()
        ))
    }

    /// Esc while downloading: the result is dropped when it comes.
    pub(crate) fn cancel_remote_download(&mut self) {
        if let Some(EditJob::Download { clicked, .. }) = self.remote_edit_job.take() {
            self.message = Some(format!("Download of {} cancelled", clicked_name(&clicked)));
        }
    }

    /// Called by `tick`: the end of the download or of the send.
    pub(crate) fn poll_remote_edit(&mut self) {
        match &self.remote_edit_job {
            None => {}
            // A framed editor is open: the new one waits for it to exit,
            // since starting another would kill it.
            Some(EditJob::Download { .. }) if self.editor_pty.is_some() => {}
            Some(EditJob::Download { rx, .. }) => {
                let result = match rx.try_recv() {
                    Err(TryRecvError::Empty) => return,
                    Ok(result) => result,
                    Err(TryRecvError::Disconnected) => {
                        Err(io::Error::other("the download stopped"))
                    }
                };
                if let Some(EditJob::Download {
                    remote, clicked, ..
                }) = self.remote_edit_job.take()
                {
                    self.downloaded(remote, &clicked, result);
                }
            }
            Some(EditJob::Send { rx, .. }) => {
                let sent = match rx.try_recv() {
                    Err(TryRecvError::Empty) => return,
                    Ok(sent) => sent,
                    Err(TryRecvError::Disconnected) => {
                        Sent::Failed(io::Error::other("the send stopped"))
                    }
                };
                if let Some(EditJob::Send { copy, .. }) = self.remote_edit_job.take() {
                    self.sent(&copy, sent);
                }
            }
        }
    }

    /// The file is here: makes its copy and hands it to the editor.
    fn downloaded(&mut self, remote: Arc<Remote>, clicked: &Path, result: io::Result<Fetched>) {
        let dest = remote.address.destination();
        let fetched = match result {
            Ok(fetched) => fetched,
            Err(e) if edit::is_too_large(&e) => {
                self.message = Some(
                    "Too large to edit on the remote machine (over 1 MiB): Copy it here, edit, \
                     Copy it back"
                        .into(),
                );
                return;
            }
            Err(e) => {
                self.message = Some(format!("Cannot edit on {dest}: {e}"));
                return;
            }
        };
        let name = shown_name(&fetched.real, clicked);
        let copy = match self.make_copy(&name, &fetched.data) {
            Ok(copy) => copy,
            Err(e) => {
                self.message = Some(format!("Cannot edit on {dest}: {e}"));
                return;
            }
        };
        let dir = copy.parent().unwrap_or(Path::new("")).to_path_buf();
        // The same rule as E here: a binary file needs a hex editor.
        let external = match self.editor_for(&copy, &dir) {
            Ok(external) => external,
            Err(e) => {
                remove_copy(&copy);
                self.message = Some(e);
                return;
            }
        };
        // A link (or a path with `..`) edits another file: says which.
        self.message = (fetched.real != remote.remote_path(clicked)).then(|| {
            format!(
                "Editing {} on {dest}",
                String::from_utf8_lossy(&fetched.real)
            )
        });
        self.remote_edits.push(RemoteEdit {
            remote,
            clicked: clicked.to_path_buf(),
            real: fetched.real,
            name,
            copy,
            original: fetched.data,
        });
        self.editing_remote = Some(self.remote_edits.len() - 1);
        self.external = Some(external);
    }

    /// Writes `data` to a new folder `edit-<n>` of this run (0700), as a new
    /// file `name` (0600) that nothing else had.
    fn make_copy(&mut self, name: &str, data: &[u8]) -> io::Result<PathBuf> {
        let run = platform::run_dir()?;
        let dir = loop {
            self.edit_copies += 1;
            let dir = run.join(format!("edit-{}", self.edit_copies));
            let mut builder = fs::DirBuilder::new();
            #[cfg(unix)]
            std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
            match builder.create(&dir) {
                Ok(()) => break dir,
                // Left by another edit of this run: the next number.
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e),
            }
        };
        let copy = dir.join(name);
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let written = options
            .open(&copy)
            .and_then(|mut f| io::Write::write_all(&mut f, data));
        if let Err(e) = written {
            remove_copy(&copy);
            return Err(e);
        }
        Ok(copy)
    }

    /// Back from the editor: sends the copy, if there is something to send.
    /// Nothing happens unless the editor was opened by a remote edit.
    pub(crate) fn after_remote_edit(&mut self) {
        self.after_remote_editor(None);
    }

    /// The same, knowing how the editor exited (`failed`: its status, when
    /// it was not a success; a framed editor has none).
    pub(crate) fn after_remote_editor(&mut self, failed: Option<std::process::ExitStatus>) {
        let Some(i) = self.editing_remote.take() else {
            return;
        };
        let Some(edit) = self.remote_edits.get(i) else {
            return;
        };
        let dest = edit.remote.address.destination();
        let copy = edit.copy.clone();
        let data = match read_copy(&copy) {
            Ok(data) => data,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                self.drop_edit(i);
                self.message = Some(format!("The copy was deleted; nothing sent to {dest}"));
                return;
            }
            Err(e) => {
                self.message = Some(not_saved(&dest, &e.to_string(), &copy));
                return;
            }
        };
        if data.len() as u64 > EDIT_LIMIT {
            self.message = Some(format!(
                "The copy is over 1 MiB; not sent. It stays at {}",
                copy.display()
            ));
            return;
        }
        if data == edit.original {
            self.drop_edit(i);
            self.message = Some(
                "No changes; nothing sent (if the editor did not wait, set it to wait, e.g. \
                 code --wait)"
                    .into(),
            );
            return;
        }
        // An editor quitting with an error (Vim's :cq) means: do not save.
        if let Some(status) = failed {
            self.message = Some(format!(
                "The editor exited with {status}; nothing sent. Your copy stays at {}",
                copy.display()
            ));
            return;
        }
        if data.is_empty() {
            let question = format!("The copy of {} is empty. Empty it on {dest}?", edit.name);
            self.ask(ConfirmKind::EmptyRemoteFile(copy), question);
            return;
        }
        self.send_edit(i, data);
    }

    /// The answer to "Empty it on the server?" for the edit with `copy`.
    pub(crate) fn answer_empty_remote(&mut self, copy: &Path, yes: bool) {
        let Some(i) = self.remote_edits.iter().position(|e| e.copy == copy) else {
            return;
        };
        if yes {
            self.send_edit(i, Vec::new());
        } else {
            let dest = self.remote_edits[i].remote.address.destination();
            self.message = Some(format!(
                "Nothing sent to {dest}. Your copy stays at {}",
                copy.display()
            ));
        }
    }

    /// Sends `data`, the copy of edit `i`, in the background: only over the
    /// bytes it was made from.
    fn send_edit(&mut self, i: usize, data: Vec<u8>) {
        let edit = &self.remote_edits[i];
        let dest = edit.remote.address.destination();
        if self.remote_edit_job.is_some() {
            let why = "another remote edit is in progress";
            self.message = Some(not_saved(&dest, why, &edit.copy));
            return;
        }
        self.message = Some(format!("Sending {} to {dest}...", edit.name));
        let (remote, real, original) = (
            edit.remote.clone(),
            edit.real.clone(),
            edit.original.clone(),
        );
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let sent = match edit::read_real(&remote, &real) {
                Ok(now) if now != original => Sent::Changed,
                Ok(_) => match edit::rewrite(&remote, &real, &data) {
                    Ok(()) => Sent::Saved(data.len() as u64),
                    Err(e) => Sent::Failed(e),
                },
                Err(e) => Sent::Failed(e),
            };
            let _ = tx.send(sent);
        });
        self.remote_edit_job = Some(EditJob::Send {
            copy: edit.copy.clone(),
            rx,
        });
    }

    /// The end of the send of the edit with `copy`: verified, the copy goes;
    /// otherwise it stays, and the message says where.
    fn sent(&mut self, copy: &Path, sent: Sent) {
        let Some(i) = self.remote_edits.iter().position(|e| e.copy == copy) else {
            return;
        };
        let edit = &self.remote_edits[i];
        let dest = edit.remote.address.destination();
        self.message = Some(match sent {
            Sent::Saved(size) => {
                let saved = format!("Saved {} on {dest}", edit.name);
                let shown = edit
                    .remote
                    .virtual_path(&String::from_utf8_lossy(&edit.real));
                let (clicked, real) = (edit.clicked.clone(), edit.real.clone());
                self.drop_edit(i);
                self.reload_remote_view(&clicked, &real, shown.as_deref(), size);
                // Its size and date in the window.
                if let Some(dir) = shown.as_deref().and_then(Path::parent) {
                    self.rescan_everywhere(&[dir]);
                }
                saved
            }
            Sent::Changed => not_saved(&dest, "it changed on the server", copy),
            Sent::Failed(e) => not_saved(&dest, &e.to_string(), copy),
        });
    }

    /// After a send: if the viewer shows the file that was rewritten, shows
    /// its new text. The file is the one clicked, the one at `real` on the
    /// server, or the one the viewer's own path leads to (no server call).
    fn reload_remote_view(
        &mut self,
        clicked: &Path,
        real: &[u8],
        shown_here: Option<&Path>,
        size: u64,
    ) {
        let Some(remote) = self.remote.clone() else {
            return;
        };
        let Some(v) = &self.viewer else { return };
        if v.on_disk
            || !(v.path == clicked
                || remote.remote_path(&v.path) == real
                || Some(&*v.path) == shown_here)
        {
            return;
        }
        let (path, page, width) = (v.path.clone(), v.page, v.width);
        match self.load_viewer(path, size) {
            Ok(mut new) => {
                (new.page, new.width) = (page, width);
                self.viewer = Some(new);
            }
            Err(e) => {
                self.viewer = None;
                self.tagged_view = None;
                self.message = Some(format!("Cannot view file: {e}"));
            }
        }
    }

    /// Forgets edit `i`, removing its copy and folder.
    fn drop_edit(&mut self, i: usize) {
        let edit = self.remote_edits.remove(i);
        remove_copy(&edit.copy);
    }
}

/// The name of a path of the tree, for the messages.
fn clicked_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// The name of the copy: the last component of `real`, which the server
/// chose, so only when it is a plain name; else the name clicked.
fn shown_name(real: &[u8], clicked: &Path) -> String {
    let last = real.rsplit(|&b| b == b'/').next().unwrap_or_default();
    let name = String::from_utf8_lossy(last).into_owned();
    if is_plain_name(&name) {
        return name;
    }
    let name = clicked_name(clicked);
    if is_plain_name(&name) {
        name
    } else {
        "file".into()
    }
}

/// One normal component, with nothing a path could read otherwise.
fn is_plain_name(name: &str) -> bool {
    let mut parts = Path::new(name).components();
    matches!(parts.next(), Some(Component::Normal(_)))
        && parts.next().is_none()
        && !name.contains(['/', '\\', '\0'])
}

/// The copy, up to one byte past the limit (it may have grown).
fn read_copy(copy: &Path) -> io::Result<Vec<u8>> {
    let mut data = Vec::new();
    fs::File::open(copy)?
        .take(EDIT_LIMIT + 1)
        .read_to_end(&mut data)?;
    Ok(data)
}

/// Removes the copy and its folder, made for it alone.
fn remove_copy(copy: &Path) {
    let _ = fs::remove_file(copy);
    if let Some(dir) = copy.parent() {
        let _ = fs::remove_dir(dir);
    }
}

fn not_saved(dest: &str, why: &str, copy: &Path) -> String {
    format!(
        "Not saved on {dest}: {why}. Your copy stays at {}",
        copy.display()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_server_never_chooses_a_path_for_the_copy() {
        let clicked = Path::new("test@testhost:/etc/x.conf");
        assert_eq!(shown_name(b"/etc/real.conf", clicked), "real.conf");
        for real in [&b"/etc/.."[..], b"/", b"", b"/etc/.", b"a\\b", b"/etc/a\0b"] {
            assert_eq!(shown_name(real, clicked), "x.conf", "{real:?}");
        }
        assert_eq!(shown_name(b"/", Path::new("/")), "file");
    }
}
