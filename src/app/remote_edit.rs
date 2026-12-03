//! `E` on a remote machine: a copy of the file is brought here, the editor
//! runs on it, and on return it is written over the file itself on the
//! server, then read back (docs/plans/ssh-edit.md).

use std::io::{self, Read};
use std::path::Component;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, TryRecvError};

use super::*;
use crate::remote::Remote;
use crate::remote::edit::{self, EDIT_LIMIT, Fetched};

/// Copies made so far by this process (each gets a folder `edit-<n>`).
static EDIT_COPIES: AtomicUsize = AtomicUsize::new(0);

/// "<name> changed on the server": send it anyway?
const CHANGED_OPTIONS: &[&str] = &["Overwrite", "Do not send"];
/// E on a file whose copy was not sent.
const UNSENT_OPTIONS: &[&str] = &["Send it", "Download again", "Cancel"];

/// The one question of Quit: the copies lost, and a program the terminal
/// is running, if any.
pub(super) fn quit_unsent_question(n: usize, running: Option<String>) -> String {
    let mut q = if n == 1 {
        "1 edited copy was not sent to the remote machine and will be lost".to_string()
    } else {
        format!("{n} edited copies were not sent to the remote machine and will be lost")
    };
    if let Some(prog) = running {
        q.push_str(&format!(", and the terminal is running {prog}"));
    }
    q.push_str(". Quit anyway?");
    q
}

/// A file of a remote machine being edited, until its copy is sent (or
/// there is nothing to send).
pub(crate) struct RemoteEdit {
    /// What questions and connections name it by: an index would point at
    /// another edit once an earlier one is gone.
    id: usize,
    /// The connection it was brought over, or the one made again after
    /// that one dropped.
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
    /// nothing, and a server that no longer has it is asked about.
    original: Vec<u8>,
    /// A send held until a question is answered or a connection is made.
    waiting: Option<Waiting>,
    /// The `E` that found this copy not sent: what "Download again" brings.
    again: Option<(Arc<Remote>, PathBuf)>,
}

/// A send that goes on later.
struct Waiting {
    data: Vec<u8>,
    /// Compare the server's file with `original` first.
    check: bool,
    /// The copy was sent before (the question says "since you opened it").
    resend: bool,
}

/// The work of a remote edit in the background, one at a time.
pub(crate) enum EditJob {
    /// Bringing the file `clicked` (a path of the window's tree).
    Download {
        remote: Arc<Remote>,
        clicked: PathBuf,
        rx: Receiver<io::Result<Fetched>>,
    },
    /// Sending the edit with id `edit`.
    Send {
        edit: usize,
        resend: bool,
        rx: Receiver<Sent>,
        /// Quit was refused once during this send: the next one asks.
        quit_refused: bool,
    },
}

/// How a send ended.
pub(crate) enum Sent {
    /// Written; the number is the size of what was sent.
    Saved(u64),
    /// The server no longer has the bytes the copy was made from: nothing
    /// was written, and these are the bytes that were not.
    Changed(Vec<u8>),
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
        // The same file with a copy not sent: that copy first.
        let pending = self
            .remote_edits
            .iter()
            .position(|e| e.remote.address.same_machine(&remote.address) && e.clicked == path);
        if let Some(i) = pending
            && self.ask_unsent(i, remote.clone(), path.clone())
        {
            return;
        }
        self.download(remote, path);
    }

    /// Brings `path` over `remote` in the background.
    fn download(&mut self, remote: Arc<Remote>, path: PathBuf) {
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

    /// Asks what to do with the copy of edit `i`, not sent (and forgets the
    /// edit if its copy is gone). `remote` and `clicked` are the `E` that
    /// found it. False when nothing was asked.
    fn ask_unsent(&mut self, i: usize, remote: Arc<Remote>, clicked: PathBuf) -> bool {
        let edit = &self.remote_edits[i];
        if self.editing_remote == Some(edit.id) {
            self.message = Some(format!("{} is open in the editor", edit.name));
            return true;
        }
        if fs::symlink_metadata(&edit.copy).is_err() {
            self.drop_edit(i);
            return false;
        }
        let question = format!(
            "{} has a copy not sent to {}. Send it, or download again?",
            edit.name,
            edit.remote.address.destination()
        );
        let id = edit.id;
        self.remote_edits[i].again = Some((remote, clicked));
        self.message = None;
        self.ask_options(
            ConfirmKind::UnsentCopy { edit: id },
            question,
            UNSENT_OPTIONS,
        );
        true
    }

    /// The answer to "a copy not sent": send it, download the file again
    /// (the copy goes), or leave it.
    pub(crate) fn answer_unsent(&mut self, id: usize, choice: char) {
        let Some(i) = self.edit_index(id) else {
            return;
        };
        let again = self.remote_edits[i].again.take();
        match choice {
            's' => self.try_send(id, None, true),
            'd' => {
                if self.remote_edit_job.is_some() {
                    self.message = Some("Wait for the remote edit in progress".into());
                    return;
                }
                let edit = &self.remote_edits[i];
                let (remote, clicked) =
                    again.unwrap_or_else(|| (edit.remote.clone(), edit.clicked.clone()));
                self.drop_edit(i);
                self.download(remote, clicked);
            }
            _ => {}
        }
    }

    /// The answer to "it changed on the server": overwrite it, or keep the
    /// copy.
    pub(crate) fn answer_changed(&mut self, id: usize, resend: bool, choice: char) {
        let Some(i) = self.edit_index(id) else {
            return;
        };
        match (choice, self.remote_edits[i].waiting.take()) {
            ('o', Some(waiting)) => self.send_edit(id, waiting.data, false, resend),
            _ => {
                self.message = Some(format!(
                    "Not sent. Your copy stays at {}",
                    self.remote_edits[i].copy.display()
                ));
            }
        }
    }

    /// A remote edit's question given up with Esc (or any key that is not
    /// an answer): as its "No", so that the message says where the copy
    /// stays and nothing is held for a send.
    pub(crate) fn dropped_question(&mut self, kind: &ConfirmKind) {
        match *kind {
            ConfirmKind::EmptyRemoteFile { edit, resend } => {
                self.answer_empty_remote(edit, resend, false)
            }
            ConfirmKind::RemoteChanged { edit, resend } => self.answer_changed(edit, resend, 'd'),
            ConfirmKind::UnsentCopy { edit } => self.answer_unsent(edit, 'c'),
            _ => {}
        }
    }

    /// Whether some edit holds data for a send that goes on later.
    #[cfg(all(test, unix))]
    pub(crate) fn holds_a_send(&self) -> bool {
        self.remote_edits.iter().any(|e| e.waiting.is_some())
    }

    /// Where edit `id` is in `remote_edits`, if it is still there.
    fn edit_index(&self, id: usize) -> Option<usize> {
        self.remote_edits.iter().position(|e| e.id == id)
    }

    /// While a send goes on, why Xylem cannot quit yet.
    pub(crate) fn remote_send(&self) -> Option<String> {
        let Some(EditJob::Send { edit, .. }) = &self.remote_edit_job else {
            return None;
        };
        let edit = &self.remote_edits[self.edit_index(*edit)?];
        Some(format!(
            "Sending {} to {}; quit when it is saved",
            edit.name,
            edit.remote.address.destination()
        ))
    }

    /// Quit (or Alt+Q, with `change_dir`) while a send goes on: refused the
    /// first time, since it would stop the send midway, after the file was
    /// truncated on the server. A send that never ends (a server that does
    /// not answer) must not keep Xylem open: the second time, it asks.
    pub(crate) fn quit_while_sending(&mut self, change_dir: Option<PathBuf>) {
        let Some(why) = self.remote_send() else {
            return;
        };
        let Some(EditJob::Send {
            edit, quit_refused, ..
        }) = &mut self.remote_edit_job
        else {
            return;
        };
        if !*quit_refused {
            *quit_refused = true;
            self.message = Some(why);
            return;
        }
        let id = *edit;
        let Some(i) = self.edit_index(id) else {
            return;
        };
        let edit = &self.remote_edits[i];
        let q = format!(
            "The send of {} to {} has not finished; quitting now may leave it cut on the \
             server. Quit anyway?",
            edit.name,
            edit.remote.address.destination()
        );
        self.ask(ConfirmKind::QuitSending { change_dir }, q);
    }

    /// Edited copies still here: not sent, or not checked on the server.
    /// They are deleted when Xylem exits. A send that waits for a new
    /// connection is one of them, counted once.
    pub(crate) fn unsent_copies(&self) -> usize {
        self.remote_edits.iter().filter(|e| e.copy.exists()).count()
    }

    /// Asks before quitting with copies not sent.
    pub(crate) fn ask_quit_unsent(&mut self, change_dir: Option<PathBuf>) {
        let q = quit_unsent_question(self.unsent_copies(), self.terminal_program());
        self.ask(ConfirmKind::QuitUnsent { change_dir }, q);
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
                if let Some(EditJob::Send { edit, resend, .. }) = self.remote_edit_job.take() {
                    self.sent(edit, resend, sent);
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
        // Another name (a link) for a file with a copy not sent: that copy
        // first, and this download is dropped.
        let pending = self
            .remote_edits
            .iter()
            .position(|e| e.remote.address.same_machine(&remote.address) && e.real == fetched.real);
        if let Some(i) = pending
            && self.ask_unsent(i, remote.clone(), clicked.to_path_buf())
        {
            return;
        }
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
        let id = self.edit_ids;
        self.edit_ids += 1;
        self.remote_edits.push(RemoteEdit {
            id,
            remote,
            clicked: clicked.to_path_buf(),
            real: fetched.real,
            name,
            copy,
            original: fetched.data,
            waiting: None,
            again: None,
        });
        self.editing_remote = Some(id);
        self.external = Some(external);
    }

    /// Writes `data` to a new folder `edit-<n>` of this run (0700), as a new
    /// file `name` (0600) that nothing else had.
    fn make_copy(&mut self, name: &str, data: &[u8]) -> io::Result<PathBuf> {
        let run = platform::run_dir()?;
        let dir = loop {
            // Numbered across every App of the process: the number of a
            // folder already deleted is not used again either.
            let n = EDIT_COPIES.fetch_add(1, Ordering::Relaxed) + 1;
            let dir = run.join(format!("edit-{n}"));
            #[allow(unused_mut)] // only Unix sets the mode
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

    /// The same, knowing how the editor exited (`failed`: its status, as
    /// text, when it was not a success).
    pub(crate) fn after_remote_editor(&mut self, failed: Option<String>) {
        if let Some(id) = self.editing_remote.take() {
            self.try_send(id, failed, false);
        }
    }

    /// Sends the copy of edit `id`, if there is something to send (`resend`:
    /// it was sent before, or kept).
    fn try_send(&mut self, id: usize, failed: Option<String>, resend: bool) {
        let Some(i) = self.edit_index(id) else {
            return;
        };
        let edit = &self.remote_edits[i];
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
            self.ask(ConfirmKind::EmptyRemoteFile { edit: id, resend }, question);
            return;
        }
        self.send_edit(id, data, true, resend);
    }

    /// The answer to "Empty it on the server?" for edit `id`.
    pub(crate) fn answer_empty_remote(&mut self, id: usize, resend: bool, yes: bool) {
        let Some(i) = self.edit_index(id) else {
            return;
        };
        if yes {
            self.send_edit(id, Vec::new(), true, resend);
        } else {
            let edit = &self.remote_edits[i];
            self.message = Some(format!(
                "Nothing sent to {}. Your copy stays at {}",
                edit.remote.address.destination(),
                edit.copy.display()
            ));
        }
    }

    /// Sends `data`, the copy of edit `id`, in the background. With `check`,
    /// only over the bytes it was made from (else the user is asked).
    fn send_edit(&mut self, id: usize, data: Vec<u8>, check: bool, resend: bool) {
        let Some(i) = self.edit_index(id) else {
            return;
        };
        let edit = &self.remote_edits[i];
        let dest = edit.remote.address.destination();
        if self.remote_edit_job.is_some() {
            let why = "another remote edit is in progress";
            self.message = Some(not_saved(&dest, why, &edit.copy));
            return;
        }
        // The connection dropped while the editor was open (a laptop that
        // slept): a new one to the same address, and the send goes on then.
        if !edit.remote.alive() {
            if self.connecting.is_some() {
                let why = "another connection is being made";
                self.message = Some(not_saved(&dest, why, &edit.copy));
                return;
            }
            let (address, name, copy) = (
                edit.remote.address.clone(),
                edit.name.clone(),
                edit.copy.clone(),
            );
            match self.start_connecting(address) {
                Ok(connecting) => {
                    self.message = Some(format!(
                        "Connecting to {dest} to send {name}... (Esc cancels)"
                    ));
                    self.remote_edits[i].waiting = Some(Waiting {
                        data,
                        check,
                        resend,
                    });
                    self.connecting = Some((ConnectFor::Edit(id), connecting));
                }
                Err(e) => self.message = Some(not_saved(&dest, &e.to_string(), &copy)),
            }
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
            // Compared here, right before writing, so that the question is
            // about what the server has now; nothing is written meanwhile.
            let now = if check {
                edit::read_real(&remote, &real).map(|now| now == original)
            } else {
                Ok(true)
            };
            let sent = match now {
                Ok(false) => Sent::Changed(data),
                Ok(true) => match edit::rewrite(&remote, &real, &data) {
                    Ok(()) => Sent::Saved(data.len() as u64),
                    Err(e) => Sent::Failed(e),
                },
                Err(e) => Sent::Failed(e),
            };
            let _ = tx.send(sent);
        });
        self.remote_edit_job = Some(EditJob::Send {
            edit: id,
            resend,
            rx,
            quit_refused: false,
        });
    }

    /// The end of the connection made again for edit `id`: the send goes on
    /// over it, or fails with its error (Esc: "cancelled").
    pub(crate) fn reconnected(&mut self, id: usize, result: io::Result<Arc<Remote>>) {
        let Some(i) = self.edit_index(id) else {
            return;
        };
        let waiting = self.remote_edits[i].waiting.take();
        let edit = &self.remote_edits[i];
        match (result, waiting) {
            (Ok(new), Some(waiting)) => {
                // Other edits brought over the connection that dropped go
                // over the new one too.
                let old = edit.remote.clone();
                for e in &mut self.remote_edits {
                    if Arc::ptr_eq(&e.remote, &old) {
                        e.remote = new.clone();
                    }
                }
                self.send_edit(id, waiting.data, waiting.check, waiting.resend);
            }
            (Ok(_), None) => {}
            (Err(e), _) => {
                let dest = edit.remote.address.destination();
                self.message = Some(not_saved(&dest, &e.to_string(), &edit.copy));
            }
        }
    }

    /// The end of the send of edit `id`: verified, the copy goes; changed on
    /// the server, the user is asked; otherwise it stays, and the message
    /// says where.
    fn sent(&mut self, id: usize, resend: bool, sent: Sent) {
        let Some(i) = self.edit_index(id) else {
            return;
        };
        let edit = &self.remote_edits[i];
        let dest = edit.remote.address.destination();
        match sent {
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
                self.message = Some(saved);
            }
            Sent::Changed(data) => {
                let question = if resend {
                    format!(
                        "{} changed on {dest} since you opened it (a send that failed, or \
                         someone else). Overwrite it?",
                        edit.name
                    )
                } else {
                    format!(
                        "{} changed on {dest} while you edited it. Overwrite it?",
                        edit.name
                    )
                };
                self.remote_edits[i].waiting = Some(Waiting {
                    data,
                    check: false,
                    resend,
                });
                self.message = None;
                self.ask_options(
                    ConfirmKind::RemoteChanged { edit: id, resend },
                    question,
                    CHANGED_OPTIONS,
                );
            }
            Sent::Failed(e) => self.message = Some(not_saved(&dest, &e.to_string(), &edit.copy)),
        }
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
