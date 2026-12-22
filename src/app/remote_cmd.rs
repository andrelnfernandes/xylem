//! Remote windows: connecting, with ssh's questions (password, unknown
//! host) asked in the footer.

use std::sync::Arc;

use super::*;
use crate::remote::{Address, Connecting, Remote, askpass};

/// What a connection being made is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectFor {
    /// The window at this index goes to the remote machine.
    Pane(usize),
    /// The remote edit with this id is sent over it, its own connection
    /// having dropped.
    Edit(usize),
}

impl App {
    /// `L` (or the command line) with a remote address: connects in the
    /// background; the window changes when the connection is made.
    pub(crate) fn connect(&mut self, address: Address) -> Result<(), String> {
        // Replacing it would drop an edit's send halfway.
        if matches!(self.connecting, Some((ConnectFor::Edit(_), _))) {
            return Err("Cannot connect: another connection is being made".into());
        }
        let connecting = self
            .start_connecting(address)
            .map_err(|e| format!("Cannot connect: {e}"))?;
        self.message = Some(format!(
            "Connecting to {}... (Esc cancels)",
            connecting.address.destination()
        ));
        self.connecting = Some((ConnectFor::Pane(self.active), connecting));
        Ok(())
    }

    /// Starts ssh (or docker) towards `address`, with a folder of its own.
    pub(crate) fn start_connecting(&mut self, address: Address) -> std::io::Result<Connecting> {
        let run = platform::run_dir()?;
        self.connections += 1;
        Connecting::start(address, &run, self.connections)
    }

    /// Called on every pass of the main loop while connecting: asks ssh's questions and
    /// opens the remote window when the connection is made.
    pub fn poll_connection(&mut self) {
        let Some((_, connecting)) = &mut self.connecting else {
            return;
        };
        let Some(result) = connecting.poll() else {
            let question = connecting.askpass.question();
            let asking = matches!(
                self.prompt.as_ref().map(|p| &p.kind),
                Some(PromptKind::Askpass { .. })
            );
            if let Some(question) = question
                && !asking
                && self.prompt.is_none()
                && self.confirm.is_none()
            {
                let secret = askpass::is_secret(&question);
                self.open_prompt(
                    PromptKind::Askpass { secret },
                    askpass::one_line(&question),
                    "",
                );
            }
            return;
        };
        let (purpose, connecting) = self.connecting.take().unwrap();
        let destination = connecting.address.destination();
        if matches!(
            self.prompt.as_ref().map(|p| &p.kind),
            Some(PromptKind::Askpass { .. })
        ) {
            self.prompt = None;
        }
        let pane = match purpose {
            ConnectFor::Pane(pane) => pane,
            ConnectFor::Edit(edit) => return self.reconnected(edit, result.map(Arc::new)),
        };
        match result {
            Ok(remote) => {
                let old = &self.panes[pane];
                let (sort, display) = (old.sort, old.display);
                let mut new = Pane::from_remote(Arc::new(remote));
                if new.tree.show_hidden != self.options.show_hidden {
                    new.tree.show_hidden = self.options.show_hidden;
                    new.after_change();
                }
                new.display = display;
                self.panes[pane] = new;
                self.panes[pane].start_sort(sort);
                self.message = Some(format!("Connected to {destination}"));
            }
            Err(e) => self.message = Some(format!("Cannot connect to {destination}: {e}")),
        }
    }

    /// The answer to ssh's question (`None`: the user gave up).
    pub(crate) fn answer_askpass(&mut self, answer: Option<&str>) {
        if let Some((_, connecting)) = &self.connecting
            && connecting.askpass.answer(answer).is_err()
        {
            self.message = Some("ssh is no longer waiting for an answer".into());
        }
    }

    /// Esc while connecting: kills ssh.
    pub(crate) fn cancel_connection(&mut self) {
        match self.connecting.take() {
            Some((ConnectFor::Pane(_), connecting)) => {
                self.message = Some(format!(
                    "Connection to {} cancelled",
                    connecting.address.destination()
                ));
            }
            Some((ConnectFor::Edit(edit), _)) => {
                self.reconnected(edit, Err(std::io::Error::other("cancelled")));
            }
            None => {}
        }
    }

    /// eXecute in a remote window: `%f`, `%t` and `%d` become the server's
    /// paths, and the line runs there, in the window's folder.
    pub(crate) fn execute_remote(&mut self, remote: Arc<Remote>, text: &str) -> Result<(), String> {
        const NUL: &str = "A name with a NUL byte cannot go into a command";
        if text.contains('\0') {
            return Err(NUL.into());
        }
        let file = self.selected_file().filter(|_| self.focus == Focus::Files);
        let file = file.map(|f| remote.remote_path(&self.file_path(f)));
        let tagged: Vec<Vec<u8>> = self
            .sources(true)
            .iter()
            .map(|s| remote.remote_path(&s.path))
            .collect();
        let dir = self.current_path();
        let line = shell::expand_remote(text, file.as_deref(), &tagged, &remote.remote_path(&dir))?;
        let (program, args) = remote.execute_command(&dir, &line)?;
        self.external = Some(shell::remote_command(program, args));
        self.external_remote = Some(remote);
        Ok(())
    }
}
