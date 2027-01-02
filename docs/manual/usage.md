# Disk usage (Alt+U)

**Alt+U** logs the whole branch of the current directory and lists its
folders and files by the space they take, largest first, with a bar and their
share of the directory. Enter goes into a folder.
[Finding what fills the disk](howto-disk-space.md) has the steps.

**Changed in version 0.8.** Usage was Alt+W, and Alt+U untagged everything,
which is now only Ctrl+U. See the [release notes](releases.md).

```
       32.9 GiB ████████████████   45%   wsl-ubuntu-backup.tar
       18.9 GiB █████████▏         26%  /projetos
 .      5.5 GiB ██▋               7.6%  /.local
 >    154.6 MiB                      -  /boot
```

- **The bar** is drawn against the largest item of the directory, so the
  differences between the items show, on a track as wide as the largest;
  **the percentage** is the item's share of the directory. The color says how
  much that share is: up to 10% (green, in most themes), up to 40% (amber),
  more (red). Each theme has its own (`bar_low`, `bar_mid` and `bar_high` in
  `[colors]`).
- **Folders and files are mixed**, by size: a single large file (an old
  backup, an ISO image) shows among the folders. Folders start with `/`.
- **The line at the bottom** has the totals of the directory: on the disk,
  apparent, the number of files, and how much they are of the disk's used
  space and of the whole disk. At the top of a disk, it says how much of the
  used space was found: what is missing is in folders that could not be read,
  in the file system's own data, or in deleted files still open.
- **The panel on the right** shows the item under the cursor: the space on
  the disk and apparent, files, date, and its share of the used space and of
  the disk.

## On the disk or apparent

By default, sizes are **the space on the disk**, as `du` counts it: a file
takes whole blocks (4 KiB, usually), so a small file takes more than its
size, and a sparse file (a virtual machine's disk) or a compressed one less.
**A** switches to the **apparent** size, the files' own sizes. The line at
the bottom always shows both.

## What the analysis counts

- **One disk at a time.** Another file system mounted inside the branch
  (another disk, `/boot`, a USB drive, a folder mounted by rclone, `/proc`)
  is not logged or counted: it shows with `>` and the space that file system
  uses, and Enter starts an analysis of it.
- **Hard links count once.** Two names for the same file take its space
  once: the first found counts, the others show with `H` and no size.
- **Hidden files count**, even when the tree does not show them, so that the
  totals add up.
- Links (`@`) count for the link itself; they are not followed.

## Marks

| Mark | Meaning |
|---|---|
| `>` | another disk, not counted |
| `!` | the folder could not be read (usually permission) |
| `.` | something inside could not be read: it may take more |
| `H` | another hard link of a file already counted |
| `@` | a symbolic link or special file |
| `e` | an empty folder |

## Acting on what you find

The questions are the same as in the file window, and the totals follow right
after, with the view still open.

- **Del on a folder** deletes it with all it holds, to the trash if that is your
  setting; Alt+P does it permanently, with the typed confirmation of Prune.
- **Tagging a folder** tags all its files, hidden ones too. `■` marks a file or
  a whole folder tagged, `□` a folder partly tagged, and the line at the bottom
  says how many are tagged in the folder listed, and how much they take. Ctrl+D
  deletes those. The tags stay when you close the view, for Copy or Move.
- **Another disk is never touched.** A `>` line cannot be tagged or deleted, and
  tagging or deleting a branch stops where another disk is mounted. Del refuses
  a folder with a disk mounted inside it; Alt+P deletes all but that.
- In an archive or on a remote machine, only tagging and viewing work.

## Keys

| Key | What it does |
|---|---|
| ↑ ↓ PgUp PgDn Home End | move |
| Enter or → | go into the folder (on `>`: analyze that disk); on a file, view it |
| Backspace or ← | back to the folder above |
| `\` | close the view, with the tree on the folder listed |
| `A` | space on the disk or apparent |
| `C` | show or hide the number of files |
| `S` | sort by size, name, number of files or date |
| `T` / `U` | tag or untag the file, or all the files of the folder |
| Ctrl+T / Ctrl+U | tag or untag everything in the folder listed |
| Del, Shift+Del | delete the file or the folder (Shift: permanently) |
| Ctrl+D, Ctrl+Shift+Del | delete the files tagged in the folder listed (Shift: permanently) |
| Alt+P | [Prune](delete.md) the folder |
| `V` | view the file |
| `D` | look for [duplicates](duplicates.md) in the folder listed |
| F3 | read the folder listed again, with all that is below it |
| Esc or Alt+U | close |

Tab, F8, Alt+X (the terminal) and F12 work as usual with the view open.

Analyzing a large disk logs every folder into memory: it takes a while (the
footer shows the progress, and Esc cancels) and some memory, about a few
hundred megabytes for millions of files. As an ordinary user, some folders
of the system cannot be read (`!`), so the totals of `/` are short: the
line at the bottom says how many.

Each Alt+U reads the branch again, folders already logged included, so what
another program deleted or wrote since shows in the sizes; it takes as long
as the first time.
