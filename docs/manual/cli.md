# The command line

```
xy [--cwd-file FILE] [WHERE]
xy [-s] [-tN] --view FILE... [+LINE | +/TEXT]
COMMAND | xy [-s] [-tN] --view - [+LINE | +/TEXT]
```

## What to open

| `WHERE` | Opens |
|---|---|
| nothing | the current directory |
| `DIRECTORY` | that directory, as the root of the tree |
| `user@host:` or `user@host:PATH` | a machine over SSH, at the home directory or at `PATH` |
| `ssh://[user@]host[:port][/PATH]` | the same, with a port |
| `docker://[user@]container[/PATH]` | a running container, through `docker exec` |

The same addresses work in `L` (Log) inside Xylem. See
[remote machines](remote.md).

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
- **A name that cannot be shown** is said before the screen changes, with exit code 1: `cannot view FILE` and the reason, or `FILE is a directory`. `--view` goes with no directory, no address of another machine and no `--cwd-file`: `--view takes files and nothing else`.
- **A file that fails to read after that** (on a slow mount, where it is read in the background and Esc cancels) ends the program with the reason and exit code 1.

The file goes through the same readers and the same separate processes as with `V`, with the same limits ([Security](security.md)). Not read this way yet: a file of another machine or inside an archive.

### The standard input

`COMMAND | xy --view -` shows what a command writes, as `less` and `most` do: `git log | xy --view -`, `journalctl -b | xy --view -`. A file named `-` is `./-`.

- **It is read to its end first**, before the screen changes, so Ctrl+C still stops a command that never ends. What comes in while you read is not followed.
- **What it is** is told by its bytes, since there is no name: text, a table, a PDF, a picture, an archive's report. For which tables, see [Examples in a pipe](#examples-in-a-pipe).
- **Up to 512 MiB** are kept, and the header says `(standard input, cut at 512 MiB)` when there was more. They are kept in a file of Xylem's own, in its cache folder, readable only by you and removed when the program ends. If the program is killed before that, the file stays until Xylem starts again, which removes what a run that is gone left behind (not on Windows).
- **E and `y`** are refused (`Not available for the standard input`): there is no file of yours to edit, and no path to copy.
- **A manual page:** `MANPAGER="xy --view -" man ls` shows it with its bold and its underline, each in a color (see [What a program wrote for a terminal](viewer.md#what-a-program-wrote-for-a-terminal)).
- **With no pipe** (`xy --view -` typed alone) it says so and ends with exit code 1.

The keys come from the terminal while the text comes from the pipe. Tried on Linux; on macOS and the BSDs it is written to work the same way and has not been tried yet.

### The output in a pipe or in a file

With the output anywhere but a terminal (`xy --view notes.txt | head`, `man ls | xy --view - > ls.txt`, a `PAGER` set to `xy --view -` under a script), there is no screen to show the viewer on, so the bytes go through as they are, as with `most`, `less` and `more`:

- **The files, one after the other**, or the standard input, are copied to the output, and the exit code is 0. A reader that leaves early (`| head`) is no error.
- **Nothing of the viewer applies:** `+120`, `-s` and `-t4` are ignored, a compressed file comes out compressed and a PDF as its bytes, and the standard input has no limit of size.
- **Every name is checked first:** a wrong one is said with exit code 1 and nothing is written.

With a terminal for the output and none for the keys (a job of cron with the output on a terminal), it says `--view needs a terminal for its keys` and ends with exit code 1.

### Examples in a pipe

At the end of a pipe, with the screen for the output, the viewer opens on what the command wrote:

```bash
git log --stat | xy --view -            # the history, with git's colors when asked (--color)
git diff | xy --view -                  # the header counts the files and the lines changed
journalctl -b | xy --view - +/error     # starts at the first line with "error"; Space is the next
ps aux | xy --view - +/ssh
make 2>&1 | xy -s --view -              # several blank lines in a row show as one
```

As the pager of another program:

```bash
PAGER="xy --view -" git log
MANPAGER="xy --view -" man ls
```

In the middle of a pipe, or with the output in a file, it copies the bytes, as `cat` does:

```bash
xy --view notes.txt todo.txt | grep -n todo
man ls | xy --view - > ls.txt
```

A table opens as a table through the pipe too, told by its bytes:

```bash
curl -s https://example.org/data.csv | xy --view -
sqlite3 -csv -header app.db 'select * from users' | xy --view -
cat report.xlsx | xy --view -
```

- **SQLite, Parquet, XLSX, XLSB and ODS** are told by their signature, or by the workbook named in the ZIP.
- **JSON Lines** when every line is an object between `{` and `}`.
- **CSV and TSV** when every line has the same number of commas, of semicolons or of tabs, and the first line has names and no number. So `du`, which writes a size, a tab and a path, stays a text, and so does a text with a blank line, with colors of a terminal, or with a comma followed by a space.
- **Not told:** XLS and DBF, and a CSV with no line of names. Give those by the name of the file (`xy --view data.xls`).

Only the first 200 lines are looked at, within the first 64 KiB.

## Options

| Option | What it does |
|---|---|
| `--view FILE...` | Shows `FILE` in the viewer and nothing else; Q or Esc exits. With several, N and P go from one to the other. `-` is the standard input, alone. See [One file in the viewer](#one-file-in-the-viewer). |
| `+LINE`, `+/TEXT` | With `--view`: starts at that line, or at the first line with `TEXT`. |
| `-s` | With `--view`: several blank lines of a text show as one. |
| `-tN` | With `--view`: a tab stop every `N` columns of a text, from 1 to 16. |
| `--cwd-file FILE` | On Alt+Q, writes the current directory to `FILE`. A shell function reads it and changes directory. [Quitting](quit.md) has the function. |
| `--default-config` | Prints a configuration file with every option, its default and a comment. |
| `--man` | Shows the manual page, in the language of the help. With the output redirected, prints its source. See [The manual page](#the-manual-page). |
| `-h`, `--help` | Shows the options and the path of the configuration file. |
| `-V`, `--version` | Shows the version. |

## The manual page

`xy --man` shows the manual page, which is this manual in one page.

- **The language** is the one of the help: the option `help_language` of the [configuration file](configuration.md#the-configuration-file), `"auto"` (from `LC_ALL`, `LC_MESSAGES` and `LANG`) or a code such as `"en"` or `"pt"`. What a language does not have yet comes in English.
- **In a terminal** it goes through `man -l -`. Where that fails, through `groff -man -Tutf8` and the program of `PAGER`, or `less -R` with no `PAGER`.
- **With the output redirected**, or with neither `man` nor `groff` (Windows), it prints the source of the page, in roff.

The `.deb` and `.rpm` packages install the page, so `man xy` shows it. From a binary or from Cargo:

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
| `PAGER` | The pager of `xy --man` where `man` cannot show the page. |
| `LC_ALL`, `LC_MESSAGES`, `LANG` | The language of the help and of `xy --man`, with `help_language = "auto"`. |
| `XY_DOCKER` | The program used for `docker://` addresses. `XY_DOCKER=podman` uses Podman. |

Inside the built-in terminal Xylem sets `XY_TERMINAL=1` and, in bash, zsh
and fish, `XY_TAGGED` with the tagged files. See
[the built-in terminal](terminal.md).

See also: [configuration](configuration.md).
