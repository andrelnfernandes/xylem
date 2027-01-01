# Remote machines (SSH)

Xylem can show the files of another machine, reached with SSH, as a tree:
alone, or with this machine next to it in [split screen](split.md).

## Opening one

Type the address in `L` ([Log](treespec.md)), or give it to `xy` on the
command line:

- `user@host:` — the home directory; `user@host:/srv/www` — that directory;
- `ssh://[user@]host[:port][/path]` — with a port, or without a user (as in
  your `~/.ssh/config`).

Xylem runs your own `ssh`, so what you use in a terminal works the same:
`~/.ssh/config` (host aliases, ports, ProxyJump), keys, the agent and
`known_hosts`. Nothing needs installing on the other machine: Xylem talks
SFTP, which every SSH server has (Linux, BSD, macOS, Windows).

To come back without typing the address again, save the folder as a
[bookmark](bookmarks.md) (Ctrl+F11) and give it a name.

## Passwords and questions

When ssh asks for something, the question shows in the footer:

- a **password** or a key's **passphrase**: typed hidden; Enter sends it,
  Esc gives up the connection. Xylem passes it to ssh and keeps nothing.
- an **unknown host**: the host and its key's fingerprint, to check before
  answering `yes` (ssh then remembers it in `known_hosts`, as usual).

`Esc` while connecting cancels. With a key and the agent, nothing is asked.

![ssh asking for deploy@webserver's password in Xylem's footer](../screenshots/remote-password.png)

## What works

The tree, the file window, [Filespec](filespec.md), Branch, Showall, tags,
[the viewer](viewer.md), [Ctrl+S and Ctrl+V](search.md), Autoview, Info
(Alt+I), the display modes (owner shows user and group ids, which is what SFTP
sends), [Compare](compare.md) and Open (`O` downloads a copy and opens it
here; changes to that copy stay here).

**Copy** brings files here, with their permissions and dates (to the second,
as SFTP keeps them), but no one else here gets to write them: the group and the
others lose write. A Windows server makes its modes up (`-rw----rwx`), so its
files come as `644`. With the screen split, it suggests this machine's window
as the destination. Alt+C (with paths) works too, with paths starting at the
remote window's root.

![Split screen: three backups tagged on the remote machine, on the left, about to be copied into a folder of this machine, on the right](../screenshots/remote.png)

**Rename** (a file, a directory, or the tagged files with a mask) and
**Makedir** work on the remote machine as they do here. A rename never
replaces a file without asking; when you say yes, the server replaces it in
one step if it can (OpenSSH can), and otherwise Xylem says so and leaves both.

**Copy to the remote machine** works too: from this machine's window, with
the screen split the remote window is the suggested destination; or type a
path of the remote window, or its address (`user@host:/srv/www`, inside the
folder the window was opened on). Each file is written to a temporary file
next to the destination, checked for size, given its permissions (without
setuid and setgid) and date, and only then put in place; Esc removes the
temporary file. Copying within the remote machine works the same way.
Symbolic links are not recreated there, and are reported.

**Move** works in every direction: from here to the remote machine and back
(the original is removed only once the copy is in place and checked), and
within the remote machine (a rename there). **Delete**, **Prune** and the
same actions in Usage work too. There is **no trash** on a remote machine:
the question says so, and Oops has nothing to restore. Nothing is removed
through a symbolic link: a link is removed as itself. Prune leaves out other
disks mounted inside the branch, told apart with the `statvfs` extension of
OpenSSH; on a server without it, Prune is refused.

**Attributes** take permissions in octal (`644`) or as `chmod` takes them
(`u+x`), as a Unix machine does, even from Windows. The umask of that machine
is not known, so there a change has to name somebody (`a+x`, never `+x`); **New date** sets the date, to the second. Neither goes through
a symbolic link. [Duplicates](duplicates.md) works there too.

**Edit** (`E`) works too: see [Editing a file on the remote
machine](#editing-a-file-on-the-remote-machine). So does **eXecute**: see
[Running a command on the remote machine](#running-a-command-on-the-remote-machine).
F3 rereads a directory; there is no automatic refresh.

**F8** in a remote window opens a window on this machine (the folder Xylem
started in), so you have both side by side.

## Editing a file on the remote machine

`E` on a file of a remote window opens it in your editor, and when the editor
closes, the file on the server is rewritten with what you saved. The
[step-by-step](howto-ssh-edit.md) shows it with a server's config file.

### What happens

1. Xylem downloads the file. The footer says `Downloading <name> from <dest>...`
   (`<dest>` is `user@host`, or `docker:container` for a container). **Esc**
   stops the download and nothing is left behind: `Download of <name> cancelled`.
2. The file opens in your editor, from a copy on this machine, just as `E`
   does here: [the same editor, frame and theme](execute.md). A binary file
   needs a hex editor, as it does here.
3. You edit and save in the editor, then quit it. (A framed editor,
   `editor_in_frame`, works the same. If the download of another file ends
   while a framed editor is open, it waits for that editor to close.)
4. Xylem reads the copy back. If it changed, the footer says
   `Sending <name> to <dest>...` and the server's file is rewritten.
5. Xylem reads the file back from the server and checks that it holds exactly
   the bytes it sent. Only then the footer says `Saved <name> on <dest>`, the
   copy is deleted, and the window shows the new size and date. If the viewer
   (`V`) was showing that file, it shows the new text.

The editor must **wait** until you close the file. Terminal editors (`vim`,
`nano`, `nvim`, `micro`) do. Graphical ones return at once unless told
otherwise: `code --wait`, `subl -w`, `gedit -s`. Set it on page 1 of **F12**
(or in `$VISUAL`). If the editor does not wait, Xylem finds the copy unchanged
and says `No changes; nothing sent (if the editor did not wait, set it to wait,
e.g. code --wait)`. Nothing is lost: the copy was deleted, so press `E` again,
now with the editor set to wait.

### The file itself is rewritten

Xylem opens the existing file on the server for writing, empties it and writes
the new content. It never writes a temporary file and renames it over the
original, which is what Copy does. So the file keeps what makes it that file:
owner, group, permissions, SELinux label, and its hard links. This is why
`/etc/nginx/nginx.conf`, a file only root can read, stays readable by the same
users after an edit.

The price: the write is not atomic. For a moment the file is empty or half
written. A program that reads it right then sees that. That is why the send
**cannot be stopped with Esc** (stopping would leave the file cut), and why
quitting Xylem is refused while it runs: `Sending <name> to <dest>; quit when it
is saved`. A file of up to 1 MiB goes in well under a second. A send that does
not end (a server that stopped answering) must not keep Xylem open, so quitting
again during the same send asks: `The send of <name> to <dest> has not finished;
quitting now may leave it cut on the server. Quit anyway?` **Yes** quits (Alt+Q
to its directory), and the file on the server may be left cut; **No** stays.

### The 1 MiB limit

Both the file on the server and the edited copy are limited to **1 MiB**
(1,048,576 bytes). This is for configuration files, scripts and notes, and it
bounds the time during which a file is open for rewriting. It is fixed: there
is no option for it.

- A bigger file on the server is not downloaded:
  `Too large to edit on the remote machine (over 1 MiB): Copy it here, edit, Copy it back`.
- A copy that grew past 1 MiB in the editor is not sent:
  `The copy is over 1 MiB; not sent. It stays at <copy>`.

### Symbolic links and other files

A symbolic link is followed: the file it points to is edited, and the footer
says which: `Editing <path> on <dest>`. Other names of the same file (a link in
`sites-enabled` to a file in `sites-available`) end in the same place. The link
itself is not touched.

A link that points nowhere, a directory and any file that is not a regular file
(a device, a socket) are refused: `Cannot edit on <dest>: <reason>`, where the
reason may be `not a regular file`.

### When nothing is sent

Xylem sends nothing, and says why, when:

- **The copy is unchanged**, or you did not save: `No changes; nothing sent ...`
  as above.
- **The copy was deleted** while you edited: `The copy was deleted; nothing sent
  to <dest>`.
- **The copy is over 1 MiB**, as above.
- **The editor exited with an error**, such as Vim's `:cq`, which means "do not
  save", framed or not: `The editor exited with <status>; nothing sent. Your
  copy stays at <copy>`.
- **The copy is empty.** An empty file may be what you want, or a mistake, so
  Xylem asks: `The copy of <name> is empty. Empty it on <dest>?` Answering no
  (or Esc) says `Nothing sent to <dest>. Your copy stays at <copy>`.

### It changed on the server while you edited

Before writing, Xylem compares what the server has with what it downloaded (by
the bytes, not by date, which a server may not update). If they differ, someone
or something changed the file meanwhile, and writing would lose that change. The
question is `<name> changed on <dest> while you edited it. Overwrite it?`, with
two choices:

| Choice | What it does |
|---|---|
| Overwrite | writes your copy over what the server has now |
| Do not send | sends nothing: `Not sent. Your copy stays at <copy>` |

Esc is the same as Do not send. There is no diff. If you do not know what
changed, choose Do not send, look at
the server's file (open it with `V`), and decide.

### When the send fails: the kept copy

If the send does not complete, the footer says
`Not saved on <dest>: <reason>. Your copy stays at <copy>`, and the copy is
kept, with what you edited. The reason is what the server or the connection
said: `Permission denied`, `No such file`, a dropped connection. It can also be
`the server has other bytes than those sent`, when the read-back does not match;
the file on the server is then in an unknown state, so look at it before
anything else.

Press `E` again on the same file. Xylem asks
`<name> has a copy not sent to <dest>. Send it, or download again?`:

| Choice | What it does |
|---|---|
| Send it | sends the copy again, without opening the editor |
| Download again | deletes the copy and downloads the file anew |
| Cancel (or Esc) | leaves everything as it is |

On "Send it", the comparison is against the **first** download, so a change on
the server since then is caught: the question becomes
`<name> changed on <dest> since you opened it (a send that failed, or someone
else). Overwrite it?`, with the same two choices. While the copy is open in the
editor, `E` says `<name> is open in the editor`. While another download or send
runs, it says `Wait for the remote edit in progress`.

Kept copies are deleted when Xylem exits, so quitting warns first: `1 edited
copy was not sent to the remote machine and will be lost. Quit anyway?` (`<n>
edited copies were ...` for several). **No** stays; copy the one you need from
its path, or send it with `E`, then quit. The same question replaces `Quit?`
(Alt+Q too). A send in progress is not asked about: Xylem will not quit until
it ends, unless you quit twice (see "The file itself is rewritten" above).

### A connection that dropped

If the connection dropped while the editor was open (a laptop that slept, a VPN
that reconnected), Xylem opens a new one to the same address before sending:
`Connecting to <dest> to send <name>... (Esc cancels)`. If ssh asks for a
password, the question shows as usual. **Esc** cancels the connection: the
footer says `Not saved on <dest>: cancelled. Your copy stays at <copy>`, and
`E` on the file offers to send it.

### Permissions

The write is made by the login you connected with, as it would be with `ssh`.
Xylem never uses `sudo` and never asks for it. As **root** everything works.
With another login, a file you cannot write is downloaded and edited all the
same, and the refusal shows at the send, with the copy kept:
`Not saved on <dest>: Permission denied. Your copy stays at <copy>`. To edit
system files, connect as a login that may write them (`root@host:/etc`).

### The copy and secrets

The copy lives in a private folder of this run of Xylem (`edit-<n>` in its run
directory, mode `0700`), and the copy's file has mode `0600`, so other users of
this machine cannot read it, even when the file on the server is a `.env` or a
key. It is deleted as soon as the send is verified, or when there is nothing to
send, and any kept copy is deleted when Xylem exits. The name of the copy is
the real name of the file, so the editor picks the right syntax; the server
never decides where on this machine the copy goes.

### Open (`O`) is not Edit

`O` on a remote machine opens a **copy** in the program your system uses for
that file type. Nothing goes back, however you save: the message says so,
`Opened a copy; changes stay here (use E to edit on <dest>)` (`Opened <n>
copies; ...` for several files). Use `E` to change the file on the server.

### Containers

`E` on a `docker://` window works the same, through the container's
`sftp-server`. A file that is a mounted folder of this machine (`-v`) is
rewritten there, and is this machine's file.

### The messages

| Message | What it says |
|---|---|
| `Downloading <name> from <dest>...` | the file is being brought; Esc stops it |
| `Download of <name> cancelled` | you pressed Esc; nothing was kept |
| `Wait for the remote edit in progress` | one download or send at a time |
| `<name> is open in the editor` | `E` again on a file being edited |
| `Editing <path> on <dest>` | the file was a link: this is the real path |
| `Cannot edit on <dest>: <reason>` | the file could not be brought or the copy made |
| `Too large to edit on the remote machine (over 1 MiB): ...` | the file on the server is over 1 MiB |
| `No changes; nothing sent (...)` | the copy is as downloaded |
| `The copy was deleted; nothing sent to <dest>` | the copy is gone |
| `The copy is over 1 MiB; not sent. It stays at <copy>` | the edit grew too much |
| `The editor exited with <status>; nothing sent. Your copy stays at <copy>` | the editor quit with an error |
| `The copy of <name> is empty. Empty it on <dest>?` | an empty copy is asked about |
| `Nothing sent to <dest>. Your copy stays at <copy>` | you refused to empty it |
| `Connecting to <dest> to send <name>... (Esc cancels)` | the connection dropped and is being made again |
| `Sending <name> to <dest>...` | the file is being rewritten; no Esc |
| `Sending <name> to <dest>; quit when it is saved` | Xylem will not quit during a send |
| `The send of <name> to <dest> has not finished; quitting now may leave it cut on the server. Quit anyway?` | you quit again during the same send |
| `Saved <name> on <dest>` | rewritten and read back: it is what you saved |
| `Not saved on <dest>: <reason>. Your copy stays at <copy>` | the send failed; the copy is kept |
| `<name> changed on <dest> while you edited it. Overwrite it?` | the server's file is not the one downloaded |
| `<name> changed on <dest> since you opened it (...). Overwrite it?` | the same, on a resend |
| `Not sent. Your copy stays at <copy>` | you chose Do not send |
| `<name> has a copy not sent to <dest>. Send it, or download again?` | `E` on a file with a kept copy |
| `Opened a copy; changes stay here (use E to edit on <dest>)` | `O` on a remote machine |

## Running a command on the remote machine

**X** in a remote window asks for a line, as it does here, and runs it **on
the remote machine**, in the window's folder, as the user you logged in as
(root, if you logged in as root). For example:

```
nginx -t && systemctl reload nginx
sshd -t
systemctl restart %f        (with the cursor on a .service file)
chmod 640 %t
```

`%f`, `%t` and `%d` become the machine's paths, each in single quotes, and
`%%` a `%`. The line runs with `sh`, not with the login shell. A name with a
NUL byte refuses the command: "A name with a NUL byte cannot go into a
command". If the window's folder is gone, nothing runs and the exit status is
1.

At the end Xylem says "Press Enter to return to Xylem", as with a local `X`.
A line starting with `@` stays out of the history, and the history works as
before. Exit status 255 over ssh shows "Command finished with exit status:
255 (also ssh's own code: the connection may have failed)". After it, the
windows on that machine read their folders again.

A very long line (for example `%t` with many hundreds of tagged files) can be
refused by the system as "Argument list too long"; tag fewer files, or use a
pattern on the server.

On Linux and macOS the command reuses the connection already open, so no
password is asked again; on Windows, ssh asks for it in the terminal. In a
`docker://` window the line runs in the container, as the `exec` user (the
one in the address, if any).

A Windows server is refused: "eXecute needs a Unix shell on the remote
machine". Batch, Alt+O and the archives are not there yet: "Not yet on a
remote machine: archives and Batch come later".

## The terminal on the remote machine

**Alt+X** in a remote window opens a shell on that machine (`ssh -t`),
starting in the window's directory; in a local window, the local shell, as
before (each one keeps running while the other is on screen). On Linux and
macOS the remote shell reuses the connection already made, so the password is
not asked again; on Windows, ssh asks for it in the terminal.

![The remote machine's shell under its tree, after cd logs: the tree has followed it to logs](../screenshots/remote-terminal.png)

The tree follows the remote shell's `cd` when the shell reports its directory
with the OSC 7 sequence. Many systems do it already; for bash, add this to
`~/.bashrc` **on the remote machine**:

```bash
PROMPT_COMMAND='printf "\033]7;file://%s%s\007" "$HOSTNAME" "$PWD"'
```

Xylem never types into a remote shell (it cannot see whether a program is
running there), and Alt+O and `$XY_TAGGED` are for local terminals only.
Quitting with a remote terminal open asks first.

## tmux or screen started on login

Some people start tmux (or screen) automatically when they log in over SSH,
from `~/.bashrc` on the remote machine, so that a dropped connection (a
flaky Wi-Fi, a VPN that reconnects) does not kill what was running: logging
in again resumes the same session. For example:

```bash
if [ -n "$SSH_CONNECTION" ] && [ -z "$TMUX" ]; then
    tmux attach-session -t remote 2>/dev/null || tmux new-session -s remote
fi
```

Then Xylem's remote terminal also opens inside tmux. Everything works, except
that **the tree does not follow the shell's `cd`**: tmux sits between the
shell and Xylem, keeps the OSC 7 sequence for itself and does not pass it on.

Xylem's remote shell starts with `XY_TERMINAL=1` set, as the local one does,
so the login can tell the two apart. Adding that test to the condition keeps
tmux for your usual `ssh` and leaves it out when Xylem connects:

```bash
if [ -n "$SSH_CONNECTION" ] && [ -z "$TMUX" ] && [ -z "$XY_TERMINAL" ]; then
    tmux attach-session -t remote 2>/dev/null || tmux new-session -s remote
fi
```

Inside Xylem the shell does not need tmux to survive: it keeps running while
Xylem is open, and if the connection drops, the remote window goes with it
anyway.

## Containers (Docker, Podman)

A container on this machine opens the same way, with no `sshd` in it:

- `docker://container` — its working directory; `docker://container/app` —
  that directory; `docker://user@container/app` — as that user (`docker exec -u`).

Xylem runs `docker exec` and, inside the container, its own `sftp-server`,
the same program an SSH server uses. Most images do not have it: install it
in the container (`apk add openssh-sftp-server` on Alpine, `apt install
openssh-sftp-server` on Debian and Ubuntu, `dnf install openssh-server` on
Fedora), or Xylem says it is missing. The image needs `sh`, so distroless
images are left out.

Everything above works there as on a remote machine, and **Alt+X** opens a
shell in the container, in the window's folder. With **Podman**, start Xylem
with `XY_DOCKER=podman`. `DOCKER_HOST` and docker contexts apply as usual.

Xylem only ever runs `docker exec`: it does not start, change or download any
container. What you write goes into the container, except in folders mounted
from this machine (`-v`): those are this machine's files.

For Google Drive, S3 and other cloud storage, see [Cloud storage](cloud.md).
