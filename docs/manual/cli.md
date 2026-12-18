# The command line

```
xy [--cwd-file FILE] [WHERE]
xy --view FILE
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
- **V and Enter do nothing.** In the file manager they close the viewer because they open it from the list; here no key opened it.
- **The keys of the viewer** work as they do after `V`: moving and GOTO, the search, hex and text, wrapping and line numbers, the encoding, the filter of lines and of a table, the pages of a book, a comic or a PDF, the options of the reader, the Git diff, the help (F1).
- **E** opens your editor on the file and comes back to the viewer with the new contents.
- **A key that would leave the viewer** is refused, and the viewer says `Not available with --view`: today that is the Batch of the records (Ctrl+B).
- **What follows `--view` is the name**, whatever it looks like: `xy --view -x` shows the file `-x`.
- **A name that cannot be shown** is said before the screen changes, with exit code 1: `cannot view FILE` and the reason, or `FILE is a directory`. `--view` takes one file and goes with no directory and no `--cwd-file`.
- **A file that fails to read after that** (on a slow mount, where it is read in the background and Esc cancels) ends the program with the reason and exit code 1.

The file goes through the same readers and the same separate processes as with `V`, with the same limits ([Security](security.md)). Not read this way yet: standard input, several files, a file of another machine or inside an archive.

## Options

| Option | What it does |
|---|---|
| `--view FILE` | Shows `FILE` in the viewer and nothing else; Q or Esc exits. See [One file in the viewer](#one-file-in-the-viewer). |
| `--cwd-file FILE` | On Alt+Q, writes the current directory to `FILE`. A shell function reads it and changes directory. [Quitting](quit.md) has the function. |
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
