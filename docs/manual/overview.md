# What Xylem is

Xylem is a file manager that runs in a terminal, driven by the keyboard: a
directory tree at the top, the files of the directory under the cursor below
it, statistics on the right, and a menu of one-letter commands in the footer. The command is `xy`.

## The screen at a glance

![The screen of Xylem with its five parts framed and numbered: 1 header, 2 tree, 3 files, 4 statistics, 5 footer](../screenshots/tree-parts.png)

| | Part | What it shows |
|---|---|---|
| 1 | Header | the path of the folder under the cursor, the version, the date and the time |
| 2 | Tree | the folders, as in the side panel of a graphical file manager: ↑ ↓ move, → opens a folder |
| 3 | Files | the files of the folder under the cursor; Enter goes to them |
| 4 | Statistics | the space on the disk, and how many files are read, shown and tagged |
| 5 | Footer | the keys that work now: the highlighted letter of each word is its key |

Nothing has to be learned by heart. The footer always shows the keys that
work where you are, and holding Ctrl or Alt, or pressing F4, shows the
others. F1 opens the help for what is on the screen, Esc closes what was
opened, and a command that deletes or overwrites asks first.
[The screen](screen.md) describes each part in detail.

## Logging

Xylem reads a directory into memory when you ask for it, and keeps it there.
This is called logging. `→` logs one directory, `*` logs the whole branch
under the cursor, and `-` releases a branch from memory.

Two commands list logged files from more than one directory at once: `B`
(Branch) lists the files of the directory and everything below it, and `S`
(Showall) lists every logged file. In these lists you tag files with `T`, and
the Ctrl commands then act on the tagged files: Ctrl+C copies them, Ctrl+D
deletes them, Ctrl+R renames them with a mask.

Files in a directory that is not logged do not appear in any list and are
not affected by any command.

## What the commands cover

| To do this | Use | Topic |
|---|---|---|
| Copy or move, with or without the source paths | `C`, `M`, Ctrl+C, Alt+C | [Copy and Move](copy-move.md) |
| Delete, and restore what went to the trash | `D`, Ctrl+Z | [Delete](delete.md) |
| Rename one file, or many with a mask | `R`, Ctrl+R | [Rename](rename.md) |
| Show only some files, by name, date or size | `F` | [Filespec](filespec.md) |
| Compare two directories | `C` in the tree | [Compare](compare.md) |
| View a file as text, hex or a table | `V` | [The viewer](viewer.md) |
| Open ZIP, 7z and TAR as directories | Alt+F5 | [Archives](archives.md) |

[The menus](menus.md) explains how the keys are organized, and
[the commands](commands.md) lists all of them.

[Comparisons](comparison.md) sets Xylem beside other file managers for the
terminal.

## What Xylem leaves to other programs

Some things Xylem does not do on its own on purpose: a dedicated program does
them better, and Xylem brings it in.

- **Hex editing:** Xylem has no hex editor of its own: writing and maintaining one would be a lot of work for little
  use, and editing raw bytes by hand is an easy way to corrupt a file. Instead,
  E on a binary file, once turned on in F12, opens `hexedit`, `heh`, `bvi` or `dhex` (whichever is
  installed, or the one you choose) inside Xylem's frame and colors, or a
  graphical one such as ImHex or GHex. It is a tool for few people and it
  writes over the bytes with no way back, so [Edit](execute.md) says how to
  tell it from the viewer and how to turn it off.
- **Editing text:** your editor (`$VISUAL`, `$EDITOR`, or the one set in F12),
  and a different editor per file type if you want (`[editors]`).
- **SSH:** the system's `ssh`, so your keys, agent, `~/.ssh/config` and jump
  hosts work as they do everywhere else.
- **Cloud storage:** Google Drive, S3 and others through `rclone mount`; Xylem
  recognizes the mount and adapts. See [cloud storage](cloud.md).
- **Git:** the `git` program itself.
- **Paging plain text:** `less`, for what it does better: it shows a command's
  output while the command still writes, follows it as `tail -f` does, and
  takes less memory. `xy --view` may look like the exception to this list,
  and the difference from the hex editor is the cost: an editor of bytes
  would have to be written and kept, while the viewer was already there and
  `--view` only reaches it from the shell, for what a pager does not read
  (tables, PDF, books, pictures, archives). See
  [One file in the viewer](cli.md#one-file-in-the-viewer).
- **Opening files** (O): the desktop's program for each type (`xdg-open`).
- **Printing:** `lp %t` with eXecute.
- **Other archive formats:** your archiver, with eXecute or
  in the terminal.

## Files you do not trust

Xylem reads every file as if it were written to attack it. Viewing a file
runs nothing from it, extracting an archive does not write outside the
destination, and each reader stops at a size limit.
[Security](security.md) lists the limits and what is not covered.
