<img src="docs/icons/xylem.svg" width="96" align="right" alt="Xylem icon">

# Xylem

[Website](https://andrelnfernandes.github.io/xylem/) · [Leia em português](README.pt-BR.md)

A keyboard file manager for the terminal, in the line of XTree and ZTree: one
list holds files from many folders, and one command acts on all you tagged.

![Every photo of the projects, from all their folders, gathered in one Branch list and tagged at once](docs/screenshots/demo-branch.gif)

## Install

Fast ways, from the [latest release](https://github.com/andrelnfernandes/xylem/releases/latest):

| System | How |
|---|---|
| Debian, Ubuntu | `sudo apt install ./xylem-fm_*_amd64.deb` (or `_arm64`) |
| Fedora and other RPM systems | `sudo dnf install ./xylem-fm-*.x86_64.rpm` (or `.aarch64`) |
| Any Linux | `xy-*-x86_64-unknown-linux-musl.tar.gz` (or `aarch64`): one static file, `xy` |
| Windows (experimental) | unzip `xy-*-x86_64-pc-windows-msvc.zip` and run `xy.exe` |
| Arch Linux | `yay -S xylem-bin`, from the AUR, maintained outside the project |

Every file of a release has a `.sha256` beside it. Homebrew and Cargo build
Xylem from the source instead: Homebrew in a few minutes, Cargo compiling
several hundred crates, which takes a while, with Rust and a C compiler.

```bash
brew install andrelnfernandes/xylem/xylem    # macOS and Linux
cargo install --locked xylem-fm
```

[Install and first five minutes](docs/manual/start.md) has the details: the
menu entry, the man page, updating and removing.

## First steps

`xy` opens the folder you are in. Five keys to start:

| Key | What it does |
|---|---|
| `B` | Branch: every file of the directory under the cursor and all below it, in one list |
| `F` | Filespec: keeps in the list only the files that match, such as `*.pdf` |
| `T` | tags the file under the cursor (Ctrl+T tags every file in the list) |
| Ctrl+C | copies the tagged files to one folder (Ctrl+D deletes them, after asking) |
| F1 | help about where you are (Alt+H where the terminal keeps F1) |

`Q` quits. The footer always shows the keys that work where you are, and
holding Ctrl or Alt (or pressing F4) shows the others. To leave the shell in
the folder you were in, Alt+Q needs a small shell function:
[Quitting](docs/manual/quit.md).

## Why Xylem?

| You want to... | The usual way | In Xylem |
|---|---|---|
| act on files spread over many folders | go into each folder, or run a search and work on its results | `B` lists every file of a branch in one list: narrow it, tag, and copy, move or delete them all at once |
| find files by what is inside them | `grep -r`, `find`, and a script to join them | `K` (seeK) takes words, a SQL condition or a whole query, up to the whole disk, and its results become the file list |
| look inside a CSV, a spreadsheet, SQLite or Parquet | another program, or a preview plugin | a grid with a SQL filter, and the records turned into a script, a page or a database |
| check a file you don't trust | open it and hope, or several tools | a report of what it hides (the macros of an Office file, the missing protections of an executable); nothing in it runs |

How it compares with ranger, yazi, nnn, mc, broot and others, including where
they are ahead: [Comparisons](docs/manual/comparison.md).

## What it does

- **Other machines:** servers over SSH and containers open as a tree; Google
  Drive, S3 and other storage through rclone. [Remote machines](docs/manual/remote.md)
- **A viewer for every file:** Markdown with its links, PDFs, EPUB and
  Mobipocket books, comics, Office files, images and logs of millions of
  lines. [The viewer](docs/manual/viewer.md)
- **Tables and SQL:** SQLite, spreadsheets, CSV and Parquet open as tables,
  filtered with SQL. [Tables](docs/manual/tables.md)
- **Space:** Usage sorts a branch by size, and Duplicates finds equal files
  and folders. [How to free space](docs/manual/howto-disk-space.md)
- **A terminal inside:** Alt+X opens a shell under the tree, which follows its
  `cd`. [The terminal](docs/manual/terminal.md)
- **Archives:** ZIP, 7z and TAR open as folders; files are added, moved in and
  extracted. [Archives](docs/manual/archives.md)
- **From the shell:** `xy --view FILE` is a pager for anything the viewer
  reads, and `xy --chooser-file` lets another program ask you for files.
  [The command line](docs/manual/cli.md)
- **Also:** audio and video through mpv, Git status, fifteen themes,
  configurable keys, and help in six languages.

More pictures: [screenshots and videos](https://andrelnfernandes.github.io/xylem/screenshots.html).

## Before 1.0

Keys and menus may still change until 1.0. In 0.12, seeK (`K`) took the place
of `W` and `P`, and `P` now plays audio and video. The
[release notes](docs/manual/releases.md) list what changed in each version.

## Security

Every file, archive, name a server sends and Git repository is read as
hostile: viewing a file runs nothing from it, extracting an archive writes
nothing outside the destination, and every reader stops at a limit.
[Security](docs/manual/security.md) lists what Xylem does and what you can
turn off; report a problem privately through
[GitHub Security Advisories](https://github.com/andrelnfernandes/xylem/security/advisories/new)
([SECURITY.md](SECURITY.md)).

## Documentation

F1 opens the help for what is on the screen. The same help is
[the manual](docs/manual/index.md), here on GitHub and on the
[website](https://andrelnfernandes.github.io/xylem/manual.html), and the man
page (`xy --man`). It comes in English, Portuguese, Spanish, French, German
and Chinese; the last four have not been reviewed by native speakers, and
[suggestions are welcome](docs/manual/TRANSLATING.md#reviews-wanted).

What is left to do is in [BACKLOG.md](BACKLOG.md); how the code is laid out,
in [CONTRIBUTING.md](CONTRIBUTING.md).

## License

Xylem is released under the [MIT License](LICENSE). It is an independent
project, written from scratch, with no code from and no connection to XTree,
ZTreeWin or the other programs it is compared with; their names belong to
their owners ([Comparisons](docs/manual/comparison.md#names)).
