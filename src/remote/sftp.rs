//! A small SFTP (version 3) client: what Xylem needs to browse, read and
//! change a remote machine. It talks to any byte stream; in use, the stdin and stdout
//! of `ssh -s host sftp`.
//!
//! The protocol is draft-ietf-secsh-filexfer-02, the version every OpenSSH
//! server speaks: packets of `length (u32) type (u8) payload`, requests with
//! an id, big-endian integers, strings as `length (u32) bytes`. Paths and
//! names are bytes, as the server has them.

use std::io::{self, Read, Write};

const INIT: u8 = 1;
const VERSION: u8 = 2;
const OPEN: u8 = 3;
const CLOSE: u8 = 4;
const READ: u8 = 5;
const WRITE: u8 = 6;
const LSTAT: u8 = 7;
const FSTAT: u8 = 8;
const SETSTAT: u8 = 9;
const FSETSTAT: u8 = 10;
const OPENDIR: u8 = 11;
const READDIR: u8 = 12;
const REMOVE: u8 = 13;
const MKDIR: u8 = 14;
const RMDIR: u8 = 15;
const REALPATH: u8 = 16;
const STAT: u8 = 17;
const RENAME: u8 = 18;
const READLINK: u8 = 19;
const EXTENDED: u8 = 200;
const EXTENDED_REPLY: u8 = 201;
const STATUS: u8 = 101;
const HANDLE: u8 = 102;
const DATA: u8 = 103;
const NAME: u8 = 104;
const ATTRS: u8 = 105;

const FX_EOF: u32 = 1;
const FX_NO_SUCH_FILE: u32 = 2;
const FX_PERMISSION_DENIED: u32 = 3;

const ATTR_SIZE: u32 = 0x1;
const ATTR_UIDGID: u32 = 0x2;
const ATTR_PERMISSIONS: u32 = 0x4;
const ATTR_ACMODTIME: u32 = 0x8;
const ATTR_EXTENDED: u32 = 0x8000_0000;

const OPEN_READ: u32 = 0x1;
const OPEN_WRITE: u32 = 0x2;
const OPEN_CREAT: u32 = 0x8;
const OPEN_TRUNC: u32 = 0x10;
const OPEN_EXCL: u32 = 0x20;

/// Largest packet accepted from the server (data replies are far smaller).
const MAX_PACKET: usize = 1024 * 1024;

/// What a READ asks for at most: every server accepts 32 KiB.
pub const READ_CHUNK: u32 = 32 * 1024;

/// What a WRITE sends at most, for the same reason.
const WRITE_CHUNK: usize = 32 * 1024;

/// WRITEs sent before waiting for an answer: SFTP answers each request, and
/// waiting for every one would make each block cost a round trip.
const IN_FLIGHT: usize = 16;

/// File attributes; each one only if the server sent it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Attrs {
    pub size: Option<u64>,
    pub uid: Option<u32>,
    pub gid: Option<u32>,
    /// Type and permission bits, as in `st_mode`.
    pub permissions: Option<u32>,
    /// Seconds since the epoch (sent together with `mtime`).
    pub atime: Option<u32>,
    /// Seconds since the epoch.
    pub mtime: Option<u32>,
}

impl Attrs {
    fn file_type(&self) -> Option<u32> {
        self.permissions.map(|p| p & 0o170000)
    }

    pub fn is_dir(&self) -> bool {
        self.file_type() == Some(0o040000)
    }

    pub fn is_symlink(&self) -> bool {
        self.file_type() == Some(0o120000)
    }

    pub fn is_file(&self) -> bool {
        // A server that sends no type: taken as a file.
        matches!(self.file_type(), Some(0o100000) | None)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirEntry {
    pub name: Vec<u8>,
    pub attrs: Attrs,
}

/// Whether a name from the server is a single name in its directory. A
/// hostile server could send `../x` or `/etc/x`, which joined to a local
/// path would point outside the copy's destination.
fn is_plain_name(name: &[u8]) -> bool {
    let separator = |b: &u8| *b == b'/' || *b == 0 || (cfg!(windows) && matches!(b, b'\\' | b':'));
    !name.is_empty() && name != b"." && name != b".." && !name.iter().any(separator)
}

/// An open file or directory on the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Handle(Vec<u8>);

pub struct Sftp<R, W> {
    reader: R,
    writer: W,
    next_id: u32,
    /// An answer went missing or made no sense: the replies can no longer
    /// be matched to the requests, so nothing more is asked.
    broken: bool,
    /// The server offers `posix-rename@openssh.com`: a rename that replaces
    /// the destination in one step.
    posix_rename: bool,
    /// The server offers `statvfs@openssh.com`, which tells filesystems apart.
    statvfs: bool,
}

/// The extension that renames over an existing file.
const POSIX_RENAME: &[u8] = b"posix-rename@openssh.com";
/// The extension that describes the filesystem a path is on.
const STATVFS: &[u8] = b"statvfs@openssh.com";

/// What tells one filesystem from another: its id, and its total blocks and
/// inodes (an id alone is 0 on some filesystems).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Filesystem {
    pub fsid: u64,
    pub blocks: u64,
    pub files: u64,
}

// ---------------------------------------------------------------- encoding

struct Out(Vec<u8>);

impl Out {
    fn new(kind: u8, id: Option<u32>) -> Self {
        let mut out = Out(vec![0, 0, 0, 0, kind]);
        if let Some(id) = id {
            out.u32(id);
        }
        out
    }
    fn u32(&mut self, v: u32) -> &mut Self {
        self.0.extend(v.to_be_bytes());
        self
    }
    fn u64(&mut self, v: u64) -> &mut Self {
        self.0.extend(v.to_be_bytes());
        self
    }
    fn string(&mut self, s: &[u8]) -> &mut Self {
        self.u32(s.len() as u32);
        self.0.extend(s);
        self
    }
    fn finish(mut self) -> Vec<u8> {
        let len = (self.0.len() - 4) as u32;
        self.0[..4].copy_from_slice(&len.to_be_bytes());
        self.0
    }
}

struct In<'a>(&'a [u8]);

fn malformed() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "malformed SFTP reply")
}

impl In<'_> {
    fn take(&mut self, n: usize) -> io::Result<&[u8]> {
        if self.0.len() < n {
            return Err(malformed());
        }
        let (head, rest) = self.0.split_at(n);
        self.0 = rest;
        Ok(head)
    }
    fn u32(&mut self) -> io::Result<u32> {
        Ok(u32::from_be_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn u64(&mut self) -> io::Result<u64> {
        Ok(u64::from_be_bytes(self.take(8)?.try_into().unwrap()))
    }
    fn string(&mut self) -> io::Result<Vec<u8>> {
        let len = self.u32()? as usize;
        Ok(self.take(len)?.to_vec())
    }
    fn attrs(&mut self) -> io::Result<Attrs> {
        let flags = self.u32()?;
        let mut a = Attrs::default();
        if flags & ATTR_SIZE != 0 {
            a.size = Some(self.u64()?);
        }
        if flags & ATTR_UIDGID != 0 {
            a.uid = Some(self.u32()?);
            a.gid = Some(self.u32()?);
        }
        if flags & ATTR_PERMISSIONS != 0 {
            a.permissions = Some(self.u32()?);
        }
        if flags & ATTR_ACMODTIME != 0 {
            a.atime = Some(self.u32()?);
            a.mtime = Some(self.u32()?);
        }
        if flags & ATTR_EXTENDED != 0 {
            for _ in 0..self.u32()? {
                self.string()?;
                self.string()?;
            }
        }
        Ok(a)
    }
}

/// A STATUS reply as an error (or `Ok` for SSH_FX_OK).
fn status(payload: &mut In) -> io::Result<u32> {
    let code = payload.u32()?;
    let message = String::from_utf8_lossy(&payload.string().unwrap_or_default()).into_owned();
    let kind = match code {
        0 | FX_EOF => return Ok(code),
        FX_NO_SUCH_FILE => io::ErrorKind::NotFound,
        FX_PERMISSION_DENIED => io::ErrorKind::PermissionDenied,
        _ => io::ErrorKind::Other,
    };
    let message = if message.is_empty() {
        format!("SFTP error {code}")
    } else {
        message
    };
    Err(io::Error::new(kind, message))
}

/// The names of the extensions a VERSION reply offers. A malformed list
/// ends where it stops making sense: an extension is only ever an option.
fn extensions(body: &[u8]) -> Vec<Vec<u8>> {
    let mut p = In(body);
    let mut names = Vec::new();
    if p.u32().is_err() {
        return names;
    }
    while !p.0.is_empty() {
        let (Ok(name), Ok(_data)) = (p.string(), p.string()) else {
            break;
        };
        names.push(name);
    }
    names
}

// ---------------------------------------------------------------- client

impl<R: Read, W: Write> Sftp<R, W> {
    /// Starts the session (INIT / VERSION).
    pub fn init(reader: R, writer: W) -> io::Result<Self> {
        let mut sftp = Sftp {
            reader,
            writer,
            next_id: 1,
            broken: false,
            posix_rename: false,
            statvfs: false,
        };
        let mut out = Out::new(INIT, None);
        out.u32(3);
        sftp.writer.write_all(&out.finish())?;
        sftp.writer.flush()?;
        let (kind, body) = sftp.read_packet()?;
        if kind != VERSION {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "the server does not speak SFTP",
            ));
        }
        let offered = extensions(&body);
        sftp.posix_rename = offered.iter().any(|e| e == POSIX_RENAME);
        sftp.statvfs = offered.iter().any(|e| e == STATVFS);
        Ok(sftp)
    }

    fn read_packet(&mut self) -> io::Result<(u8, Vec<u8>)> {
        let mut len = [0u8; 4];
        self.reader.read_exact(&mut len).map_err(|e| {
            if e.kind() == io::ErrorKind::UnexpectedEof {
                io::Error::new(
                    io::ErrorKind::ConnectionAborted,
                    "the connection was closed",
                )
            } else {
                e
            }
        })?;
        let len = u32::from_be_bytes(len) as usize;
        if len == 0 || len > MAX_PACKET {
            return Err(malformed());
        }
        let mut body = vec![0u8; len];
        self.reader.read_exact(&mut body)?;
        let kind = body[0];
        body.remove(0);
        Ok((kind, body))
    }

    /// Sends a request built by `fill` and returns the reply's type and
    /// payload (after the id).
    fn request(&mut self, kind: u8, fill: impl FnOnce(&mut Out)) -> io::Result<(u8, Vec<u8>)> {
        let id = self.send(kind, fill)?;
        let (reply_id, reply, body) = self.receive()?;
        if reply_id != id {
            self.broken = true;
            return Err(malformed());
        }
        Ok((reply, body))
    }

    /// Sends a request without waiting for its answer; its id.
    fn send(&mut self, kind: u8, fill: impl FnOnce(&mut Out)) -> io::Result<u32> {
        if self.broken {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "the SFTP session is out of step: reconnect",
            ));
        }
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        let mut out = Out::new(kind, Some(id));
        fill(&mut out);
        let sent = self.writer.write_all(&out.finish());
        if let Err(e) = sent.and_then(|()| self.writer.flush()) {
            self.broken = true;
            return Err(e);
        }
        Ok(id)
    }

    /// The next answer: its id, type and payload (after the id).
    fn receive(&mut self) -> io::Result<(u32, u8, Vec<u8>)> {
        let received = self.read_packet().and_then(|(reply, body)| {
            let mut payload = In(&body);
            Ok((payload.u32()?, reply, payload.0.to_vec()))
        });
        if received.is_err() {
            self.broken = true;
        }
        received
    }

    /// A request answered with STATUS (OK) or `expected`.
    fn expect(
        &mut self,
        kind: u8,
        expected: u8,
        fill: impl FnOnce(&mut Out),
    ) -> io::Result<Vec<u8>> {
        let (reply, body) = self.request(kind, fill)?;
        match reply {
            r if r == expected => Ok(body),
            STATUS => {
                status(&mut In(&body))?;
                Err(io::Error::other("unexpected SFTP status"))
            }
            _ => Err(malformed()),
        }
    }

    /// A request answered only with a STATUS, which must be OK.
    fn expect_ok(&mut self, kind: u8, fill: impl FnOnce(&mut Out)) -> io::Result<()> {
        let (reply, body) = self.request(kind, fill)?;
        match reply {
            STATUS => match status(&mut In(&body))? {
                0 => Ok(()),
                _ => Err(malformed()),
            },
            _ => Err(malformed()),
        }
    }

    /// The absolute, canonical form of `path` ("." is the home directory).
    pub fn realpath(&mut self, path: &[u8]) -> io::Result<Vec<u8>> {
        let body = self.expect(REALPATH, NAME, |o| {
            o.string(path);
        })?;
        let mut p = In(&body);
        if p.u32()? == 0 {
            return Err(malformed());
        }
        p.string()
    }

    pub fn stat(&mut self, path: &[u8]) -> io::Result<Attrs> {
        let body = self.expect(STAT, ATTRS, |o| {
            o.string(path);
        })?;
        In(&body).attrs()
    }

    /// Like `stat`, without following a final symlink.
    pub fn lstat(&mut self, path: &[u8]) -> io::Result<Attrs> {
        let body = self.expect(LSTAT, ATTRS, |o| {
            o.string(path);
        })?;
        In(&body).attrs()
    }

    pub fn read_link(&mut self, path: &[u8]) -> io::Result<Vec<u8>> {
        let body = self.expect(READLINK, NAME, |o| {
            o.string(path);
        })?;
        let mut p = In(&body);
        if p.u32()? == 0 {
            return Err(malformed());
        }
        p.string()
    }

    fn close(&mut self, handle: &Handle) -> io::Result<()> {
        let (reply, body) = self.request(CLOSE, |o| {
            o.string(&handle.0);
        })?;
        match reply {
            STATUS => status(&mut In(&body)).map(|_| ()),
            _ => Err(malformed()),
        }
    }

    /// The entries of directory `path`, without "." and "..". Attributes
    /// are those of the entries themselves (symlinks are not followed).
    pub fn list_dir(&mut self, path: &[u8]) -> io::Result<Vec<DirEntry>> {
        let body = self.expect(OPENDIR, HANDLE, |o| {
            o.string(path);
        })?;
        let handle = Handle(In(&body).string()?);
        let mut entries = Vec::new();
        let result = loop {
            let (reply, body) = match self.request(READDIR, |o| {
                o.string(&handle.0);
            }) {
                Ok(r) => r,
                Err(e) => break Err(e),
            };
            let mut p = In(&body);
            match reply {
                NAME => {
                    let count = p.u32()?;
                    for _ in 0..count {
                        let name = p.string()?;
                        let _long = p.string()?;
                        let attrs = p.attrs()?;
                        if is_plain_name(&name) {
                            entries.push(DirEntry { name, attrs });
                        }
                    }
                }
                STATUS => match status(&mut p) {
                    Ok(_) => break Ok(()),
                    Err(e) => break Err(e),
                },
                _ => break Err(malformed()),
            }
        };
        let closed = self.close(&handle);
        result?;
        closed?;
        Ok(entries)
    }

    pub fn open(&mut self, path: &[u8]) -> io::Result<Handle> {
        let body = self.expect(OPEN, HANDLE, |o| {
            o.string(path).u32(OPEN_READ).u32(0);
        })?;
        Ok(Handle(In(&body).string()?))
    }

    /// Up to `len` bytes from `offset`; empty at the end of the file.
    pub fn read(&mut self, handle: &Handle, offset: u64, len: u32) -> io::Result<Vec<u8>> {
        let (reply, body) = self.request(READ, |o| {
            o.string(&handle.0).u64(offset).u32(len.min(READ_CHUNK));
        })?;
        let mut p = In(&body);
        match reply {
            DATA => p.string(),
            STATUS => status(&mut p).map(|_| Vec::new()),
            _ => Err(malformed()),
        }
    }

    pub fn close_file(&mut self, handle: &Handle) -> io::Result<()> {
        self.close(handle)
    }

    /// Creates `path` for writing, failing if anything is there (a symlink
    /// included), readable only by its owner until [`Sftp::fsetstat`].
    pub fn create_new(&mut self, path: &[u8]) -> io::Result<Handle> {
        let body = self.expect(OPEN, HANDLE, |o| {
            o.string(path)
                .u32(OPEN_WRITE | OPEN_CREAT | OPEN_EXCL)
                .u32(ATTR_PERMISSIONS)
                .u32(0o600);
        })?;
        Ok(Handle(In(&body).string()?))
    }

    /// Opens an existing `path` for writing from scratch: truncated, never
    /// created (so a missing file is an error), and with no attributes, so
    /// its owner, group and mode stay as they are.
    pub fn open_rewrite(&mut self, path: &[u8]) -> io::Result<Handle> {
        let body = self.expect(OPEN, HANDLE, |o| {
            o.string(path).u32(OPEN_WRITE | OPEN_TRUNC).u32(0);
        })?;
        Ok(Handle(In(&body).string()?))
    }

    /// Writes `data` at `offset`, in blocks, with up to [`IN_FLIGHT`] of
    /// them waiting for an answer. Returns only when every block has been
    /// answered, so the session is free for other requests afterwards.
    pub fn write_all(&mut self, handle: &Handle, offset: u64, data: &[u8]) -> io::Result<()> {
        let mut waiting: Vec<u32> = Vec::with_capacity(IN_FLIGHT);
        let mut failed = None;
        let mut blocks = data.chunks(WRITE_CHUNK).enumerate();
        loop {
            if failed.is_none()
                && waiting.len() < IN_FLIGHT
                && let Some((i, block)) = blocks.next()
            {
                let at = offset + (i * WRITE_CHUNK) as u64;
                waiting.push(self.send(WRITE, |o| {
                    o.string(&handle.0).u64(at).string(block);
                })?);
                continue;
            }
            if waiting.is_empty() {
                break;
            }
            // Answers may come in any order, but each one only once, and
            // only for a block that was sent.
            let (id, reply, body) = self.receive()?;
            let Some(pos) = waiting.iter().position(|&w| w == id) else {
                self.broken = true;
                return Err(malformed());
            };
            waiting.swap_remove(pos);
            let result = match reply {
                STATUS => status(&mut In(&body)).and_then(|code| match code {
                    0 => Ok(()),
                    _ => Err(malformed()),
                }),
                _ => {
                    self.broken = true;
                    Err(malformed())
                }
            };
            // After a failure the rest is not sent, but what was sent is
            // still answered: those answers are read before returning.
            if let Err(e) = result {
                failed.get_or_insert(e);
            }
        }
        failed.map_or(Ok(()), Err)
    }

    /// The attributes of an open file.
    pub fn fstat(&mut self, handle: &Handle) -> io::Result<Attrs> {
        let body = self.expect(FSTAT, ATTRS, |o| {
            o.string(&handle.0);
        })?;
        In(&body).attrs()
    }

    /// Sets the permission bits and the date of an open file.
    pub fn fsetstat(&mut self, handle: &Handle, mode: u32, mtime: Option<u32>) -> io::Result<()> {
        self.expect_ok(FSETSTAT, |o| {
            o.string(&handle.0);
            match mtime {
                Some(t) => o
                    .u32(ATTR_PERMISSIONS | ATTR_ACMODTIME)
                    .u32(mode)
                    .u32(t)
                    .u32(t),
                None => o.u32(ATTR_PERMISSIONS).u32(mode),
            };
        })
    }

    /// Sets the permission bits of `path` (which follows a symlink: callers
    /// look first).
    pub fn set_mode(&mut self, path: &[u8], mode: u32) -> io::Result<()> {
        self.expect_ok(SETSTAT, |o| {
            o.string(path).u32(ATTR_PERMISSIONS).u32(mode);
        })
    }

    /// Sets the access and modification times of `path` (the same caveat).
    pub fn set_times(&mut self, path: &[u8], atime: u32, mtime: u32) -> io::Result<()> {
        self.expect_ok(SETSTAT, |o| {
            o.string(path).u32(ATTR_ACMODTIME).u32(atime).u32(mtime);
        })
    }

    /// Removes an empty directory.
    pub fn rmdir(&mut self, path: &[u8]) -> io::Result<()> {
        self.expect_ok(RMDIR, |o| {
            o.string(path);
        })
    }

    /// The filesystem `path` is on (`statvfs@openssh.com`).
    pub fn filesystem(&mut self, path: &[u8]) -> io::Result<Filesystem> {
        if !self.statvfs {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "this server cannot tell one disk from another",
            ));
        }
        let body = self.expect(EXTENDED, EXTENDED_REPLY, |o| {
            o.string(STATVFS).string(path);
        })?;
        // bsize, frsize, blocks, bfree, bavail, files, ffree, favail, fsid...
        let mut p = In(&body);
        let mut field = [0u64; 9];
        for f in &mut field {
            *f = p.u64()?;
        }
        Ok(Filesystem {
            fsid: field[8],
            blocks: field[2],
            files: field[5],
        })
    }

    /// Removes a file, or a symlink itself.
    pub fn remove(&mut self, path: &[u8]) -> io::Result<()> {
        self.expect_ok(REMOVE, |o| {
            o.string(path);
        })
    }

    /// Creates directory `path`, with the server's default permissions.
    pub fn mkdir(&mut self, path: &[u8]) -> io::Result<()> {
        self.expect_ok(MKDIR, |o| {
            o.string(path).u32(0);
        })
    }

    /// Whether [`Sftp::rename`] can replace a file.
    pub fn can_replace(&self) -> bool {
        self.posix_rename
    }

    /// Renames `from` to `to`. An existing `to` is replaced only with
    /// `replace`, and only by a server that can do it in one step: the plain
    /// RENAME of SFTP v3 refuses an existing destination (OpenSSH links and
    /// then unlinks), which is what keeps an unasked overwrite from happening.
    pub fn rename(&mut self, from: &[u8], to: &[u8], replace: bool) -> io::Result<()> {
        if !replace {
            return self.expect_ok(RENAME, |o| {
                o.string(from).string(to);
            });
        }
        if !self.posix_rename {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "this server cannot replace a file when renaming",
            ));
        }
        self.expect_ok(EXTENDED, |o| {
            o.string(POSIX_RENAME).string(from).string(to);
        })
    }
}

#[cfg(all(test, unix))]
pub mod tests {
    use super::*;
    use std::os::unix::ffi::OsStrExt;
    use std::path::Path;
    use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

    /// Where OpenSSH's own SFTP server is, when it is installed.
    pub fn server_program() -> Option<&'static str> {
        [
            "/usr/lib/openssh/sftp-server",
            "/usr/libexec/openssh/sftp-server",
            "/usr/lib/ssh/sftp-server",
            "/usr/libexec/sftp-server",
        ]
        .into_iter()
        .find(|p| Path::new(p).exists())
    }

    /// OpenSSH's own SFTP server, spoken to over stdio (no network).
    pub fn server() -> Option<(Child, Sftp<ChildStdout, ChildStdin>)> {
        let program = server_program()?;
        let mut child = Command::new(program)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let (stdout, stdin) = (child.stdout.take()?, child.stdin.take()?);
        Some((child, Sftp::init(stdout, stdin).expect("SFTP handshake")))
    }

    fn bytes(p: &Path) -> &[u8] {
        p.as_os_str().as_bytes()
    }

    #[test]
    fn lists_reads_and_reports_errors_against_openssh() {
        let Some((mut child, mut sftp)) = server() else {
            eprintln!("sftp-server not installed: skipped");
            return;
        };
        let tmp = crate::testing::tempdir();
        let dir = tmp.path();
        std::fs::create_dir(dir.join("sub")).unwrap();
        let big: Vec<u8> = (0..100_000u32).map(|i| (i % 251) as u8).collect();
        std::fs::write(dir.join("big.bin"), &big).unwrap();
        std::os::unix::fs::symlink("big.bin", dir.join("link")).unwrap();

        let real = sftp.realpath(bytes(dir)).unwrap();
        assert_eq!(real, bytes(&dir.canonicalize().unwrap()));

        let mut entries = sftp.list_dir(bytes(dir)).unwrap();
        entries.sort_by(|a, b| a.name.cmp(&b.name));
        let names: Vec<&[u8]> = entries.iter().map(|e| e.name.as_slice()).collect();
        assert_eq!(names, [&b"big.bin"[..], b"link", b"sub"]);
        assert_eq!(entries[0].attrs.size, Some(100_000));
        assert!(entries[0].attrs.is_file() && entries[0].attrs.mtime.is_some());
        assert!(entries[1].attrs.is_symlink());
        assert!(entries[2].attrs.is_dir());
        assert_eq!(
            sftp.read_link(bytes(&dir.join("link"))).unwrap(),
            b"big.bin"
        );
        assert!(sftp.stat(bytes(&dir.join("link"))).unwrap().is_file());

        // Reading in chunks gives the file back.
        let handle = sftp.open(bytes(&dir.join("big.bin"))).unwrap();
        let mut data = Vec::new();
        loop {
            let chunk = sftp.read(&handle, data.len() as u64, READ_CHUNK).unwrap();
            if chunk.is_empty() {
                break;
            }
            data.extend(chunk);
        }
        sftp.close_file(&handle).unwrap();
        assert_eq!(data, big);

        let err = sftp.list_dir(bytes(&dir.join("nope"))).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::NotFound);
        let err = sftp.open(bytes(&dir.join("nope"))).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::NotFound);
        let _ = child.kill();
    }

    #[test]
    fn makes_directories_and_renames_against_openssh() {
        let Some((mut child, mut sftp)) = server() else {
            return;
        };
        assert!(sftp.posix_rename, "OpenSSH offers posix-rename");
        let tmp = crate::testing::tempdir();
        let dir = tmp.path();
        sftp.mkdir(bytes(&dir.join("new"))).unwrap();
        assert!(dir.join("new").is_dir());
        let err = sftp.mkdir(bytes(&dir.join("new"))).unwrap_err();
        assert_ne!(err.kind(), io::ErrorKind::NotFound, "{err:?}");

        std::fs::write(dir.join("a"), "a").unwrap();
        std::fs::write(dir.join("b"), "b").unwrap();
        sftp.rename(bytes(&dir.join("a")), bytes(&dir.join("c")), false)
            .unwrap();
        assert!(!dir.join("a").exists());
        // Without `replace`, an existing destination is kept.
        assert!(
            sftp.rename(bytes(&dir.join("c")), bytes(&dir.join("b")), false)
                .is_err()
        );
        assert_eq!(std::fs::read(dir.join("b")).unwrap(), b"b");
        sftp.rename(bytes(&dir.join("c")), bytes(&dir.join("b")), true)
            .unwrap();
        assert_eq!(std::fs::read(dir.join("b")).unwrap(), b"a");
        // A directory, too.
        sftp.rename(bytes(&dir.join("new")), bytes(&dir.join("old")), false)
            .unwrap();
        assert!(dir.join("old").is_dir());
        let _ = child.kill();
    }

    #[test]
    fn writes_files_against_openssh() {
        let Some((mut child, mut sftp)) = server() else {
            return;
        };
        let tmp = crate::testing::tempdir();
        let path = tmp.path().join("new.bin");
        // More blocks than are ever in flight, and a last one that is short.
        let data: Vec<u8> = (0..(IN_FLIGHT * WRITE_CHUNK * 2 + 77))
            .map(|i| (i % 253) as u8)
            .collect();
        let handle = sftp.create_new(bytes(&path)).unwrap();
        sftp.write_all(&handle, 0, &data[..1000]).unwrap();
        sftp.write_all(&handle, 1000, &data[1000..]).unwrap();
        assert_eq!(sftp.fstat(&handle).unwrap().size, Some(data.len() as u64));
        sftp.fsetstat(&handle, 0o640, Some(1_000_000_000)).unwrap();
        sftp.set_mode(bytes(&path), 0o604).unwrap();
        assert_eq!(
            sftp.stat(bytes(&path)).unwrap().permissions.unwrap() & 0o777,
            0o604
        );
        sftp.set_mode(bytes(&path), 0o640).unwrap();
        sftp.set_times(bytes(&path), 7, 1_000_000_000).unwrap();
        assert_eq!(sftp.stat(bytes(&path)).unwrap().atime, Some(7));
        sftp.close_file(&handle).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), data);
        let meta = std::fs::metadata(&path).unwrap();
        assert_eq!(
            std::os::unix::fs::PermissionsExt::mode(&meta.permissions()) & 0o777,
            0o640
        );
        let mtime = meta
            .modified()
            .unwrap()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap();
        assert_eq!(mtime.as_secs(), 1_000_000_000);

        // Never over what is there, a symlink included.
        assert!(sftp.create_new(bytes(&path)).is_err());
        std::os::unix::fs::symlink(&path, tmp.path().join("link")).unwrap();
        assert!(sftp.create_new(bytes(&tmp.path().join("link"))).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), data);
        // A symlink is removed as itself.
        sftp.remove(bytes(&tmp.path().join("link"))).unwrap();
        assert!(path.exists());
        sftp.remove(bytes(&path)).unwrap();
        assert!(!path.exists());
        let _ = child.kill();
    }

    #[test]
    fn removes_directories_and_tells_disks_apart_against_openssh() {
        let Some((mut child, mut sftp)) = server() else {
            return;
        };
        let tmp = crate::testing::tempdir();
        let dir = tmp.path().join("d");
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("f"), "f").unwrap();
        assert!(sftp.rmdir(bytes(&dir)).is_err(), "not empty");
        std::fs::remove_file(dir.join("f")).unwrap();
        crate::testing::wait_for_nfs(&dir);
        sftp.rmdir(bytes(&dir)).unwrap();
        assert!(!dir.exists());

        assert!(sftp.statvfs, "OpenSSH offers statvfs");
        let here = sftp.filesystem(bytes(tmp.path())).unwrap();
        assert_eq!(here, sftp.filesystem(bytes(tmp.path())).unwrap());
        // /proc is always another filesystem.
        assert_ne!(here, sftp.filesystem(b"/proc").unwrap());
        let _ = child.kill();
    }

    #[test]
    fn a_closed_connection_is_an_error_not_a_hang() {
        let Some((mut child, mut sftp)) = server() else {
            return;
        };
        child.kill().unwrap();
        let _ = child.wait();
        let err = sftp.realpath(b".").unwrap_err();
        assert!(
            matches!(
                err.kind(),
                io::ErrorKind::ConnectionAborted | io::ErrorKind::BrokenPipe
            ),
            "{err:?}"
        );
    }

    #[test]
    fn names_that_leave_their_directory_are_dropped() {
        for ok in [&b"a.txt"[..], b".bashrc", b"..x", b"a b"] {
            assert!(is_plain_name(ok), "{ok:?}");
        }
        for bad in [&b""[..], b".", b"..", b"../x", b"/etc/x", b"a/b", b"a\0b"] {
            assert!(!is_plain_name(bad), "{bad:?}");
        }
    }

    /// A scripted server: `replies` are what it sends, in order, whatever
    /// is asked; what the client sends is kept.
    fn scripted(replies: &[Vec<u8>]) -> io::Result<Sftp<io::Cursor<Vec<u8>>, Vec<u8>>> {
        Sftp::init(io::Cursor::new(replies.concat()), Vec::new())
    }

    fn packet(kind: u8, fill: impl FnOnce(&mut Out)) -> Vec<u8> {
        let mut out = Out::new(kind, None);
        fill(&mut out);
        out.finish()
    }

    fn version(extensions: &[u8]) -> Vec<u8> {
        packet(VERSION, |o| {
            o.u32(3);
            o.0.extend(extensions);
        })
    }

    fn status_reply(id: u32, code: u32) -> Vec<u8> {
        packet(STATUS, |o| {
            o.u32(id).u32(code).string(b"").string(b"");
        })
    }

    #[test]
    fn a_hostile_server_cannot_turn_its_answers_into_success() {
        // Garbage after the version: no extensions, and still a session.
        let sftp = scripted(&[version(&[0, 0, 0, 9, b'x'])]).unwrap();
        assert!(!sftp.posix_rename);

        // No posix-rename: replacing is refused before anything is sent.
        let mut sftp = scripted(&[version(&[])]).unwrap();
        let sent = sftp.writer.len();
        let err = sftp.rename(b"/a", b"/b", true).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::Unsupported);
        assert_eq!(sftp.writer.len(), sent);

        // EOF is no answer to a MKDIR, nor is another request's id.
        let mut sftp = scripted(&[version(&[]), status_reply(1, FX_EOF)]).unwrap();
        assert!(sftp.mkdir(b"/x").is_err());
        let mut sftp = scripted(&[version(&[]), status_reply(7, 0)]).unwrap();
        assert!(sftp.mkdir(b"/x").is_err());
        // A failure stays a failure, with the server's code.
        let mut sftp = scripted(&[version(&[]), status_reply(1, FX_PERMISSION_DENIED)]).unwrap();
        let err = sftp.rename(b"/a", b"/b", false).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);
        // The connection ending mid-answer is an error, not a success.
        let mut sftp = scripted(&[version(&[])]).unwrap();
        assert!(sftp.mkdir(b"/x").is_err());

        // Writes: answers in any order are fine...
        let blocks = [3, 1, 4, 2].map(|id| status_reply(id, 0));
        let mut sftp = scripted(&[&[version(&[])][..], &blocks].concat()).unwrap();
        let data = vec![7u8; WRITE_CHUNK * 3 + 1];
        sftp.write_all(&Handle(b"h".to_vec()), 0, &data).unwrap();
        // ...an answer for a block never sent, or twice for one, is not.
        for ids in [[1, 9], [1, 1]] {
            let replies = ids.map(|id| status_reply(id, 0));
            let mut sftp = scripted(&[&[version(&[])][..], &replies].concat()).unwrap();
            let data = vec![7u8; WRITE_CHUNK * 2];
            assert!(sftp.write_all(&Handle(b"h".to_vec()), 0, &data).is_err());
            // And then the session is not trusted any more.
            let err = sftp.mkdir(b"/x").unwrap_err();
            assert_eq!(err.kind(), io::ErrorKind::BrokenPipe, "{ids:?}");
        }
        // A failed block fails the write, after the other answers are read:
        // the session goes on.
        let replies = [
            status_reply(1, 0),
            status_reply(2, FX_PERMISSION_DENIED),
            status_reply(3, 0),
            status_reply(4, 0),
        ];
        let mut sftp = scripted(&[&[version(&[])][..], &replies].concat()).unwrap();
        let data = vec![7u8; WRITE_CHUNK * 3];
        let err = sftp
            .write_all(&Handle(b"h".to_vec()), 0, &data)
            .unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::PermissionDenied);
        sftp.mkdir(b"/x").unwrap();
        // EOF is not an answer to a WRITE.
        let replies = [status_reply(1, FX_EOF)];
        let mut sftp = scripted(&[&[version(&[])][..], &replies].concat()).unwrap();
        assert!(sftp.write_all(&Handle(b"h".to_vec()), 0, b"x").is_err());

        // No statvfs: disks cannot be told apart, and that is said.
        let mut sftp = scripted(&[version(&[])]).unwrap();
        let err = sftp.filesystem(b"/").unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::Unsupported);
        // A short answer is no answer.
        let mut ext = Vec::new();
        for s in [STATVFS, b"2"] {
            ext.extend((s.len() as u32).to_be_bytes());
            ext.extend(s);
        }
        let short = packet(EXTENDED_REPLY, |o| {
            o.u32(1).u64(4096).u64(4096);
        });
        let mut sftp = scripted(&[version(&ext), short]).unwrap();
        assert!(sftp.filesystem(b"/").is_err());

        // The extension, when offered, is what replaces.
        let mut ext = Vec::new();
        for s in [POSIX_RENAME, b"1"] {
            ext.extend((s.len() as u32).to_be_bytes());
            ext.extend(s);
        }
        let mut sftp = scripted(&[version(&ext), status_reply(1, 0)]).unwrap();
        assert!(sftp.posix_rename);
        sftp.rename(b"/a", b"/b", true).unwrap();
        let sent = &sftp.writer[sftp.writer.len() - 40..];
        assert!(sent.windows(POSIX_RENAME.len()).any(|w| w == POSIX_RENAME));
    }
}
