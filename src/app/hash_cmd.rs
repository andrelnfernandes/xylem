//! `H`: the hash of the file under the cursor, checked against one that is
//! pasted or that a checksum file beside it gives (`crate::checksum`).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use super::*;
use crate::checksum::{self, Algo, Expected};

/// A file being hashed, in another thread.
pub struct HashJob {
    pub name: String,
    pub algo: Algo,
    /// What the hash is checked against; `None`: it is only shown.
    expected: Option<Expected>,
    pub size: u64,
    /// The bytes read so far.
    pub read: Arc<AtomicU64>,
    pub started: std::time::Instant,
    cancel: Arc<AtomicBool>,
    rx: std::sync::mpsc::Receiver<std::io::Result<Vec<u8>>>,
}

impl App {
    /// `H`: asks for the hash to check the file against.
    pub(crate) fn prompt_hash(&mut self) {
        if self.remote.is_some() || self.archive.is_some() {
            self.message = Some("Hash reads a file of this machine's disk".into());
            return;
        }
        let Some(file) = (self.focus == Focus::Files)
            .then(|| self.selected_file())
            .flatten()
        else {
            return;
        };
        let path = self.file_path(file);
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let label = format!("HASH {name}: paste the one to check (Enter: look beside the file): ");
        self.open_prompt(PromptKind::Hash(path), label, "");
    }

    /// The answer of the prompt: what was pasted, or nothing, and then a
    /// checksum file beside the file is looked for; with none, the SHA-256
    /// is only shown.
    pub(crate) fn start_hash(&mut self, path: PathBuf, pasted: &str) -> Result<(), String> {
        if self.hash_job.is_some() {
            return Err("A file is already being hashed: Esc stops it".into());
        }
        let expected = if pasted.trim().is_empty() {
            checksum::beside(&path)
        } else {
            let (algo, hash) = checksum::pasted(pasted)?;
            Some(Expected {
                algo,
                hash,
                from: "the value pasted".into(),
            })
        };
        let algo = expected.as_ref().map_or(Algo::Sha256, |e| e.algo);
        let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let cancel = Arc::new(AtomicBool::new(false));
        let read = Arc::new(AtomicU64::new(0));
        let (tx, rx) = std::sync::mpsc::channel();
        let (stop, done) = (cancel.clone(), read.clone());
        std::thread::Builder::new()
            .name("hash".into())
            .spawn(move || {
                let result = checksum::of_file(
                    &path,
                    algo,
                    &|n| {
                        done.fetch_add(n, Ordering::Relaxed);
                    },
                    &|| stop.load(Ordering::Relaxed),
                );
                let _ = tx.send(result);
            })
            .map_err(|e| format!("Cannot start the hash: {e}"))?;
        self.hash_job = Some(HashJob {
            name,
            algo,
            expected,
            size,
            read,
            started: std::time::Instant::now(),
            cancel,
            rx,
        });
        Ok(())
    }

    /// Looks whether the hash ended, and says what it found.
    pub(crate) fn hash_tick(&mut self) {
        let Some(job) = &self.hash_job else {
            return;
        };
        let result = match job.rx.try_recv() {
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Ok(result) => result,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Err(std::io::Error::other(
                "the reading stopped without an answer",
            )),
        };
        let Some(job) = self.hash_job.take() else {
            return;
        };
        self.message = Some(match result {
            Err(e) => format!("Cannot hash {}: {e}", job.name),
            Ok(hash) => said(&job.name, job.algo, &hash, job.expected.as_ref()),
        });
    }

    /// Esc while a file is hashed.
    pub(crate) fn stop_hash(&mut self) {
        if let Some(job) = self.hash_job.take() {
            job.cancel.store(true, Ordering::Relaxed);
            self.message = Some(format!("Hash of {} stopped", job.name));
        }
    }
}

/// What is said of a hash: that it is the one expected, that it is not, or
/// the hash itself, which then goes to the clipboard too.
fn said(name: &str, algo: Algo, hash: &[u8], expected: Option<&Expected>) -> String {
    let algo_name = algo.name();
    // A file made on purpose can have the SHA-1 of another.
    let weak = match algo {
        Algo::Sha1 => {
            ". SHA-1 does not tell a forged file apart: check the SHA-256 if there is one"
        }
        _ => "",
    };
    match expected {
        Some(e) if e.hash == hash => {
            format!(
                "{name} MATCHES {}: {algo_name} {}{weak}",
                e.from,
                checksum::hex(hash)
            )
        }
        Some(e) => format!(
            "{name} DOES NOT MATCH {}: its {algo_name} is {}, not {}",
            e.from,
            checksum::hex(hash),
            checksum::hex(&e.hash)
        ),
        None => {
            let text = checksum::hex(hash);
            let _ = crate::clipboard::set_clipboard(&text);
            format!("{algo_name} of {name}, copied to the clipboard: {text}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_said_of_a_hash_tells_a_match_from_a_mismatch() {
        let expected = |hash: &[u8]| Expected {
            algo: Algo::Sha256,
            hash: hash.to_vec(),
            from: "SHA256SUMS".into(),
        };
        assert_eq!(
            said(
                "a.iso",
                Algo::Sha256,
                &[0xab, 1],
                Some(&expected(&[0xab, 1]))
            ),
            "a.iso MATCHES SHA256SUMS: SHA-256 ab01"
        );
        assert_eq!(
            said(
                "a.iso",
                Algo::Sha256,
                &[0xab, 1],
                Some(&expected(&[0xab, 2]))
            ),
            "a.iso DOES NOT MATCH SHA256SUMS: its SHA-256 is ab01, not ab02"
        );
        let sha1 = said("a", Algo::Sha1, &[1], Some(&expected(&[1])));
        assert!(
            sha1.starts_with("a MATCHES") && sha1.contains("forged"),
            "{sha1}"
        );
        assert_eq!(
            said("a.iso", Algo::Sha256, &[0xab, 1], None),
            "SHA-256 of a.iso, copied to the clipboard: ab01"
        );
        assert_eq!(crate::clipboard::copied().as_deref(), Some("ab01"));
    }
}
