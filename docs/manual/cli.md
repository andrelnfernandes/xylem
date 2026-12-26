# The command line

```
xy [--cwd-file FILE] [WHERE]
xy --chooser-file FILE [--chooser-nul] [--chooser-one] [--chooser-dir] [WHERE]
xy [-s] [-tN] --view FILE... [+LINE | +/TEXT]
COMMAND | xy [-s] [-tN] --view - [+LINE | +/TEXT]
```

## What to open

| `WHERE` | Opens |
|---|---|
| nothing | the current directory |
| `DIRECTORY` | that directory, as the root of the tree |
| `FILE` | its directory, as the root, with the cursor on the file in the file window |
| `user@host:` or `user@host:PATH` | a machine over SSH, at the home directory or at `PATH` |
| `ssh://[user@]host[:port][/PATH]` | the same, with a port |
| `docker://[user@]container[/PATH]` | a running container, through `docker exec` |

The same addresses work in `L` (Log) inside Xylem. See
[remote machines](remote.md).

A file is what a file manager's "Open with" passes: the menu entry
(`xylem.desktop`) runs `xy %f` and offers Xylem for folders, so Thunar,
Nautilus, Dolphin and the others list it in "Open with" for a folder,
and for a file once you pick Xylem as another application. A hidden file,
which the list does not show, leaves the cursor in the tree.

## Choosing files for another program

`xy --chooser-file FILE` lets another program ask you for files: an editor,
a script, or the "open file" dialog of a graphical program. Xylem opens as
usual, with `CHOOSING` in the header, and everything works as always:
Branch, Showall, Filespec, `W` and the fuzzy find, so the files can come
from many folders.

| Key | What it does |
|---|---|
| Enter, in the file window | writes the tagged files of the list to `FILE`, or the file under the cursor when none is tagged, and quits |
| Enter, in the tree | goes to the files, as always (with `--chooser-dir`, chooses the folder) |
| Q, or Esc in the tree | quits choosing nothing |
| V | views the file, since Enter no longer does |

| Option | What it does |
|---|---|
| `--chooser-nul` | ends each path with a NUL byte instead of a line break |
| `--chooser-one` | one file only: Enter chooses the file under the cursor, tagged or not |
| `--chooser-dir` | a folder: Enter in the tree chooses the folder under the cursor |

- **What is written:** one absolute path per line, each ending in a line
  break, the bytes of each name as they are on the disk. A link stays a
  link. `FILE` is emptied first, so nothing left from before counts, and a
  new one is readable only by you.
- **A name with a line break** would read as two paths, so it is refused
  with the reason, and nothing is written. With `--chooser-nul` it can be
  chosen. A `\r` in a name is refused the same way.
- **Refused, with the reason:** files inside an archive and files of a
  remote machine, which the program that asked could not open.
- **The questions of Q still come:** a send to a remote machine in
  progress, edited copies not sent, a program running in the built-in
  terminal. `confirm_quit` does not ask again: Enter already said it.
- **Alt+Q** still writes the directory to the `--cwd-file`, and quits
  choosing nothing.

| Exit code | When |
|---|---|
| 0 | the paths were written |
| 1 | nothing was chosen (Q, Esc, Alt+Q) |
| 2 | `FILE` could not be written; the reason goes to the standard error |

[Pick files for an editor, a script or a dialog](howto-chooser.md) has
examples for Neovim, the shell and the desktop's "open file" dialog.

## One file in the viewer

`xy --view FILE` shows one file of this disk in [the viewer](viewer.md), as `V` does, and nothing else of the program: a pager for whatever the viewer reads (text, tables, books, pictures, PDF, reports).

- **Q or Esc** goes back to the shell. The exit code is 0.
- **No frame around the text.** The lines start at the first column of the screen, so a selection made with the terminal's mouse copies the text alone, with no `│` at its sides. The header says what the frame says after `V` (`TEXT`, `HEX`, `RENDERED`). A table keeps its grid and a picture its frame.
- **Several files:** `xy --view a.txt b.txt c.txt` opens the first, and the header says `[file 1 of 3]`. **N** goes to the next and **P** to the one before, as among the tagged files after Ctrl+V. A search that finds nothing more in a file goes on in the ones after it (before it, searching backward). Every name is checked before the screen changes, and `+120` or `+/text` is for the first file. A name that starts with `-`, after the first, takes a `--view` of its own: `xy --view a.txt --view -b`.
- **`-s`** shows several blank lines in a row as one, as `most -s` and `less -s` do. The lines are then counted without the ones left out, in the line numbers and in `+120`. **`-t4`** puts a tab stop every 4 columns (1 to 16; with no `-t`, 8). Both go before `--view` or after the first name, and are for text: a table, a Markdown document shown rendered or a book are not changed. Nor is a file over 16 MiB squeezed, since it is read through a window.
- **Space** is the next screen until something is searched; after a search it goes to the next match, as after `V`.
- **`+120`** starts at line 120, and **`+/text`** at the first line with that text, with the case ignored; Space then goes to the next one. They go before `--view` or after the name: `xy --view notes.txt +/todo`. Right after `--view` they are the name of the file.
- **Ctrl+Z** stops the program and gives the terminal back to the shell, as with any pager; `fg` brings it back where it was. Not on Windows. In the file manager Ctrl+Z is Oops.
- **V and Enter do nothing.** In the file manager they close the viewer because they open it from the list; here no key opened it.
- **The keys of the viewer** work as they do after `V`: moving and GOTO, the search, hex and text, wrapping and line numbers, the encoding, the filter of lines and of a table, the pages of a book, a comic or a PDF, the options of the reader, the Git diff, the help (F1).
- **E** opens your editor on the file and comes back to the viewer with the new contents.
- **A key that would leave the viewer** is refused, and the viewer says `Not available with --view`: today that is the Batch of the records (Ctrl+B).
- **What follows `--view` is the name**, whatever it looks like: `xy --view -x` shows the file `-x`.
- **A name that cannot be shown** is said before the screen changes, with exit code 1: `cannot view FILE` and the reason, or `FILE is a directory`. `--view` takes one file and goes with no directory and no `--cwd-file`.
- **A file that fails to read after that** (on a slow mount, where it is read in the background and Esc cancels) ends the program with the reason and exit code 1.

The file goes through the same readers and the same separate processes as with `V`, with the same limits ([Security](security.md)). Not read this way yet: a file of another machine or inside an archive.

### The standard input

`COMMAND | xy --view -` shows what a command writes, as `less` and `most` do: `git log | xy --view -`, `journalctl -b | xy --view -`. A file named `-` is `./-`.

- **It is read to its end first**, before the screen changes, so Ctrl+C still stops a command that never ends. What comes in while you read is not followed.
- **What it is** is told by its bytes, since there is no name: text, a table, a PDF, a picture, an archive's report.
- **Up to 512 MiB** are kept, and the header says `(standard input, cut at 512 MiB)` when there was more. They are kept in a file of Xylem's own, in its cache folder, readable only by you and removed when the program ends.
- **E and `y`** are refused (`Not available for the standard input`): there is no file of yours to edit, and no path to copy.
- **A manual page:** `MANPAGER="xy --view -" man ls` shows it with its bold and its underline, each in a color (see [What a program wrote for a terminal](viewer.md#what-a-program-wrote-for-a-terminal)).
- **With no pipe** (`xy --view -` typed alone) it says so and ends with exit code 1.

The keys come from the terminal while the text comes from the pipe. Tried on Linux only.

### The output in a pipe or in a file

With the output anywhere but a terminal (`xy --view notes.txt | head`, `man ls | xy --view - > ls.txt`, a `PAGER` set to `xy --view -` under a script), there is no screen to show the viewer on, so the bytes go through as they are, as with `most`, `less` and `more`:

- **The files, one after the other**, or the standard input, are copied to the output, and the exit code is 0. A reader that leaves early (`| head`) is no error.
- **Nothing of the viewer applies:** `+120`, `-s` and `-t4` are ignored, a compressed file comes out compressed and a PDF as its bytes, and the standard input has no limit of size.
- **Every name is checked first:** a wrong one is said with exit code 1 and nothing is written.

With a terminal for the output and none for the keys (a job of cron with the output on a terminal), it says `--view needs a terminal for its keys` and ends with exit code 1.

## Options

| Option | What it does |
|---|---|
| `--view FILE...` | Shows `FILE` in the viewer and nothing else; Q or Esc exits. With several, N and P go from one to the other. `-` is the standard input, alone. See [One file in the viewer](#one-file-in-the-viewer). |
| `+LINE`, `+/TEXT` | With `--view`: starts at that line, or at the first line with `TEXT`. |
| `-s` | With `--view`: several blank lines of a text show as one. |
| `-tN` | With `--view`: a tab stop every `N` columns of a text, from 1 to 16. |
| `--cwd-file FILE` | On Alt+Q, writes the current directory to `FILE`. A shell function reads it and changes directory. [Quitting](quit.md) has the function. |
| `--chooser-file FILE` | Enter writes the chosen files to `FILE` and quits, for another program to read. See [Choosing files for another program](#choosing-files-for-another-program). |
| `--chooser-nul`, `--chooser-one`, `--chooser-dir` | With `--chooser-file`: NUL after each path; one file only; a folder. |
| `--default-config` | Prints a configuration file with every option, its default and a comment. |
| `--man` | Shows the manual page. With the output redirected, prints its source. |
| `-h`, `--help` | Shows the options and the path of the configuration file. |
| `-V`, `--version` | Shows the version. |

## Installing the manual page

The `.deb` and `.rpm` packages install it. From a binary or from Cargo:

```bash
mkdir -p ~/.local/share/man/man1 && xy --man > ~/.local/share/man/man1/xy.1
```

## Starting from a commented configuration

```bash
mkdir -p ~/.config/xylem && xy --default-config > ~/.config/xylem/config.toml
```

This overwrites an existing `config.toml`.

## Environment variables

| Variable | Effect |
|---|---|
| `XDG_CONFIG_HOME` | The configuration is read from `$XDG_CONFIG_HOME/xylem/` instead of `~/.config/xylem/`. |
| `SHELL` | The shell of the built-in terminal. |
| `VISUAL`, `EDITOR` | The editor for `E`, when none is set in the configuration. |
| `XY_DOCKER` | The program used for `docker://` addresses. `XY_DOCKER=podman` uses Podman. |

Inside the built-in terminal Xylem sets `XY_TERMINAL=1` and, in bash, zsh
and fish, `XY_TAGGED` with the tagged files. See
[the built-in terminal](terminal.md).

See also: [configuration](configuration.md).
