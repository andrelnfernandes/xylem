# Cloud storage (rclone)

Xylem has no Google Drive or S3 client of its own, but it does not need one:
[rclone](https://rclone.org) mounts them (and some 70 other services:
OneDrive, Dropbox, Backblaze B2, Cloudflare R2, MinIO...) as a folder, and
Xylem works on that folder like on any other. Everything works there:
logging, Branch, tags, the viewer, Copy and Move in both directions, Rename,
Makedir, Delete.

## Why rclone

Xylem reaches Google Drive and Amazon S3 through rclone and has no code of
its own for either service, for two reasons:

- An app that reads all of someone's Google Drive files needs Google's
  verification and a yearly security assessment. Without them it shows an
  "unverified app" warning and is limited to a few users.
- The official S3 library would be a large dependency for one service.
  rclone already supports S3 and some 70 other services.

## Setting up (once)

Install rclone (`apt install rclone`, `dnf install rclone`, `brew install
rclone`, or from [rclone.org](https://rclone.org/downloads/)) and create a
remote with `rclone config`. You give it a name, which is what goes before
the colon below.

- **Google Drive:** storage type `drive`; the defaults are fine. rclone opens
  the browser for you to sign in with Google and allow it. On a machine
  without a browser (over SSH), answer *no* to the browser question: rclone
  shows a command to run with `rclone authorize` on a machine that has one.
- **Amazon S3:** storage type `s3`, provider `AWS`, then either the access key
  and secret, or *env_auth* to use what the AWS tools already use
  (`~/.aws/credentials`, environment variables, the instance's role). Other
  S3 services (R2, MinIO, Wasabi...) are other providers in the same list.

`rclone lsd gdrive:` (or `rclone lsd s3:`) lists the top folders (the
buckets, in S3): if it works, the remote is ready.

## Mounting and opening

Linux, with a remote called `gdrive`:

```bash
mkdir -p ~/gdrive
rclone mount gdrive: ~/gdrive --vfs-cache-mode writes --daemon
xy ~/gdrive
```

For S3, the same with `s3:` (every bucket) or `s3:my-bucket` (one of them).
`fusermount -u ~/gdrive` unmounts.

- `--vfs-cache-mode writes` keeps a local copy of files being written, which
  editors (`E`) and some programs need.
- `--dir-cache-time 1h` keeps directory listings longer than the default 5
  minutes: logging again (F3) is faster, but changes made elsewhere take
  longer to show.

On **macOS**, `rclone mount` needs [macFUSE](https://osxfuse.github.io);
`rclone nfsmount gdrive: ~/gdrive` needs nothing extra. On **Windows**, it
needs [WinFsp](https://winfsp.dev) and mounts on a drive letter:
`rclone mount gdrive: X:`, then `xy X:\`.

To have the folder at hand, save it as a [bookmark](bookmarks.md) (Alt+B).

On Linux, Xylem notices the folders mounted by rclone: the DISK panel shows
the service (Google Drive, Amazon S3, OneDrive...) and, below it, the remote
(`rclone gdrive:`). Info (Alt+I) and Avail (`A`) show them too. The service
comes from rclone's configuration file (`~/.config/rclone/rclone.conf`, or
`$RCLONE_CONFIG`); when it is encrypted, the panel just says rclone.

## What is different there

**It is slower than a local disk.** Every read goes through rclone and the
service's network. Viewing a file, opening an archive or logging a large folder
can take seconds or minutes, and the screen may not respond until the service
answers. On Google Drive, your own `client_id` gives you a request quota of your own: see
the section on error 403 below.

- **Everything goes over the network.** Each directory read is a request, and
  a service like Google Drive refuses them when they are too many. So, on a
  mounted folder, `*`, Branch (`B`), the Usage view, Compare on a branch and Prune (Alt+P) ask
  rclone for the whole branch in a single listing, which is far quicker, unless
  it is all read already; Esc leaves the tree as it was. If rclone fails or shows
  other folders than the mount, they read folder by folder. Only `*` expands the
  tree.
- **The screen does not wait.** The tree shows at once and fills in as folders
  arrive, also when you open one (→ or `+`); the file window says `reading...`
  meanwhile. F3 reads the folder again in the background, and the list from before stays
  until the answer comes. Going to a path (Log, a bookmark) moves the cursor down
  as each folder arrives; moving the cursor or Esc gives it up.
- **The viewer does not wait either.** V and Autoview (F7) read the file in the
  background. V shows `Reading <name> (Esc cancels)` and opens when the file
  comes; Autoview shows `Reading...` and drops the read when the cursor moves to
  another file. A file too big to be read whole is read piece by piece as you
  scroll, and each piece still waits for the network.
- **Changes made elsewhere** (in the browser, on the phone) show up only after
  F3, and after the directory cache expires (`--dir-cache-time`).
- **Delete:** answer `P` (permanently) rather than `T`: on Linux, the trash
  of a mounted folder is a `.Trash-` folder (with your user number) at its
  top, so the file would stay in the remote, taking space. Google Drive
  keeps what rclone deletes in the Drive's own trash anyway; on S3 a deleted
  file is gone, unless the bucket has versioning.
- **Permissions and owners** are not kept: the mount shows the same ones for
  every file, and Attributes cannot change them. Dates are kept.
- **Git:** the file list shows no status letters on a mounted folder, because `git status`
  reads the whole repository through the network. Ctrl+G still works there.
- **Google Docs, Sheets and Slides** are not files: rclone shows them exported
  (`.docx`, `.xlsx`, `.pptx`), with size 0. `--drive-skip-gdocs` hides them.
- **S3 has no real directories**, only names with `/` in them: an empty
  directory may vanish once unmounted, and renaming or moving a directory
  copies and deletes each file in it.

## Network shares (SMB, WSL)

The tree also reads in the background on a folder shared over a network: SMB
(`cifs`), SSHFS, WebDAV (`davfs`) and, under WSL, a Windows share mounted by its
UNC path:

```
sudo mount -t drvfs '\\server\share$' /mnt/share
```

There, as on an rclone mount, the file list shows no Git letters (Ctrl+G still
works), changes made elsewhere show up after F3, and the Treespec does not wait
for a folder being read: the cursor follows what you type as folders arrive.
`/`, Tab and Enter still wait for their read. `*`, Branch, Usage and Prune read folder
by folder, with progress and Esc. F3, going to a path, V and Autoview do not
wait there either.

Not recognized: a share mapped to a drive letter in Windows
(`mount -t drvfs Z: /mnt/z`) looks like a local disk from Linux, so mount it by
its UNC path. NFS is read as a local disk.

## When the service refuses: error 403

Google Drive limits how many requests it takes per minute. On a Drive crowded
with small files and folders (backups of projects, `node_modules`, editor
extensions), **403 errors are common**: `Quota exceeded`, `rateLimitExceeded`.
rclone waits and tries again, so everything slows down, and in the end it may
give up. Any file manager that reads folder by folder through the mount meets
the same limit.

What Xylem does: `*` shows how many requests were refused and, after 100, asks
whether to keep trying or stop; stopping leaves the tree as it was. If rclone
gives up, Xylem says so and does not read folder by folder on its own, because
that would only be refused more.

What helps, starting with the first:

- **Log by folders.** Instead of `*` at the root, use `*` on smaller folders, or
  open them with → or `+`. It is often the better way on a crowded Drive.
- **Your own `client_id`.** Unless you made one, rclone uses a client shared with
  its other users, and so is the quota. Making your own is free:
  [rclone's guide](https://rclone.org/drive/#making-your-own-client-id) explains
  it. Afterwards, authorize again with `rclone config`. The limits of your
  account remain, but other people's use no longer counts against you.
- **Keep listings longer:** `--dir-cache-time 1h` on `rclone mount`.
- **Remove what can be recreated.** Fewer folders mean fewer requests, for any
  program.

## Finding what fills your Google Drive

When the Drive keeps asking for a bigger storage plan, Xylem can show where
the space goes before you pay for more. Mount the Drive, go to its root, log
it all with `*` (on a large Drive it takes a while) and choose Alt+K →
**Percent** ([Directory sizes](info.md)): each folder shows how much of the
one above it takes, with a bar against the largest of its siblings. Follow
the biggest bars down to the old backups, videos and duplicates.

The [Usage view](usage.md) (Alt+U, at the Drive's root) goes further: the
files and folders together, largest first, so a single huge file shows as
well as a full folder. And Branch (`B`) lists the files of a whole folder:
[sorted](sort.md) by size, largest first (Alt+S, then `O` for descending and
`S` for Size), the biggest come on top.

A few things count toward the storage plan without showing in the mount:

- **The Drive's trash** takes space until it is emptied (or 30 days pass).
  `rclone about gdrive:` shows the total, used and trashed; mounting with
  `--drive-trashed-only` shows only what is in the trash.
- **Gmail and Google Photos** share the same storage, and only the Drive's
  files are in the mount. If `rclone about` shows much more used than the
  mount adds up to, the rest is probably there.
- **Google Docs, Sheets and Slides** show with size 0, but newer ones count
  toward the storage.
- Files **shared with you** do not count: they are in their owner's storage.
