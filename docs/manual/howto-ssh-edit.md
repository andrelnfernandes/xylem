# Edit a config file on a server

This edits `/etc/nginx/nginx.conf` on `root@webserver` from this machine, in
your own editor, and checks the result on the server.

## Steps

1. Press `L`, type `root@webserver:/etc/nginx` and press Enter. The window
   shows that directory of the server. (If ssh asks for a password, the
   question shows in the footer.)
2. Put the cursor on `nginx.conf` and press `E`. The footer says
   `Downloading nginx.conf from root@webserver...`.
3. Your editor opens on a copy of the file. Edit and save, then quit the
   editor.
4. Read the footer: `Saved nginx.conf on root@webserver`. The file on the
   server was rewritten and read back, and it holds exactly what you saved.
5. Test the new configuration on the server: press `X` and type
   `nginx -t && systemctl reload nginx`. The line runs on the server, in the
   window's folder, and the reload happens only if the test passes. (Alt+X
   opens a shell there instead, for more than one line; Alt+X again brings
   you back.)

Xylem never reloads or restarts anything: it only writes the file.

## Before you start

- The editor has to **wait** until you close the file. Terminal editors do.
  For a graphical one set `code --wait`, `subl -w` or `gedit -s` on page 1 of
  **F12**. If it does not wait, the footer says
  `No changes; nothing sent (if the editor did not wait, set it to wait, e.g. code --wait)`.
- The login in the address is the one that writes. Use `root@` (or a login that
  may write the file): Xylem never uses `sudo`.
- The file is limited to 1 MiB.

## When it does not do what you expect

- **`Not saved on root@webserver: ... Your copy stays at <copy>`.** The write
  failed (a permission, a full disk, a dropped connection) and the file on the
  server was not changed, or may be incomplete if the message says the read-back
  differed: look at it. Your edit is in the copy. Fix the cause and press `E` on
  the same file: Xylem asks `Send it, or download again?`. Choose **Send it**.
  Copies are deleted when Xylem exits, so quitting asks first (`1 edited copy
  was not sent ... Quit anyway?`): answer No and copy the file somewhere, or
  send it, before you quit.
- **`nginx.conf changed on root@webserver while you edited it. Overwrite it?`**
  Someone (or a program) changed the file meanwhile. **Do not send** keeps your
  copy and leaves the server's file alone; look at the server's file with `V`
  and merge by hand. **Overwrite** replaces it with yours.
- **`Too large to edit ...`.** The file is over 1 MiB. Copy it here, edit it
  and copy it back.
- **`The editor exited with ...; nothing sent`.** The editor quit with an error
  (Vim's `:cq`), which Xylem takes as "do not save", in the frame or not.
- **`Sending ...; quit when it is saved`.** Quitting waits for the send. If the
  server stopped answering, quit again: Xylem asks `The send of ... has not
  finished; quitting now may leave it cut on the server. Quit anyway?`, and Yes
  quits, leaving the file on the server maybe cut: look at it.
- **The file is a link** (`sites-enabled/x` pointing to `sites-available/x`).
  The target is edited, and the footer says `Editing <path> on root@webserver`.
- **The connection dropped while you edited.** Xylem connects again before
  sending (Esc cancels, and the copy stays).

See also: [remote machines](remote.md#editing-a-file-on-the-remote-machine),
[Edit](execute.md), [running a command on the server](remote.md#running-a-command-on-the-remote-machine),
[copy files over SSH](howto-ssh-copy.md).
