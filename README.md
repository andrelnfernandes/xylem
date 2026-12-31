<img src="docs/icons/xylem.svg" width="96" align="right" alt="Xylem icon">

# Xylem

[Website](https://andrelnfernandes.github.io/xylem/) · [Leia em português](README.pt-BR.md)

A file manager for the terminal that reads your data with SQL and opens the
files you don't trust without running anything in them. Built the XTree way:
your disk as one tree, files from many folders gathered in one list, and one
key to act on them all.

> **Before 1.0.** Xylem has not reached version 1.0 yet. Until it does,
> commands may move between menus, keys may change, and options may be
> renamed. The aim is to keep the old commands familiar while adding new
> features, and that sometimes means changing a shortcut. The
> [release notes](docs/manual/releases.md) list what changed in each
> version, with the keys that moved.

![Xylem in use: the built-in terminal with the tree following a cd, tagging files in a Branch and typing them into a command with Alt+O](docs/screenshots/demo-intro.gif)

## Why Xylem?

| You want to... | The usual way | In Xylem |
|---|---|---|
| look inside a CSV, a spreadsheet, SQLite or Parquet | another program, or a preview plugin | a grid with a SQL filter, `JOIN` in SQLite, and the records turned into a script, a page or a database |
| check a file you don't trust | open it and hope, or several tools | a report of what it hides: the macros and remote templates of an Office file, the missing protections and packed sections of an executable, the deceptive names in a patch; nothing in it runs |
| act on files spread over many folders | go into each folder, or run a search and work on its results | `B` lists every file of a branch in one list: narrow it, tag, and copy, move or delete them all at once |
| free space on Google Drive | download the files to compare them | duplicates found by the hashes Drive already keeps, with nothing downloaded |

How it compares with ranger, yazi, nnn, mc, broot and others, including where
they are ahead: [Comparisons](docs/manual/comparison.md).

## Quick start (30 seconds)

```bash
cargo install --locked xylem-fm      # needs Rust and a C compiler
xy
```

No Rust? The
[latest release](https://github.com/andrelnfernandes/xylem/releases/latest)
has static binaries for Linux (x86_64 and ARM64), `.deb` and `.rpm` packages,
and an experimental Windows build; on macOS and Linux there is Homebrew too, and
on Arch the AUR. [Installation](#installation) has the details.

Five keys to start:

| Key | What it does |
|---|---|
| `B` | Branch: every file of the directory under the cursor and all below it, in one list |
| `F` | Filespec: keeps in the list only the files that match, such as `*.pdf` |
| `T` | tags the file under the cursor (Ctrl+T tags every file in the list) |
| Ctrl+C | copies the tagged files to one folder (Ctrl+D deletes them, after asking) |
| F1 | help about where you are (Alt+H where the terminal keeps F1) |

`Q` quits. The footer always shows the keys that work where you are.

## What it does

- **Open almost anything right there:** SQLite with full `JOIN` queries,
  spreadsheets, CSV, Parquet, JSON, Markdown, logs and archives.
- **Turn data into files:** one table becomes a page, a SQL script or a database,
  with a preview before anything is written.
- **Free up space:** see what takes room, and find duplicate files and folders,
  even on Google Drive without downloading them.
- **Reach beyond your disk:** work on servers over SSH and in containers as on
  your own disk, and with Google Drive, S3 and other clouds through rclone.
- **Stay in one place:** a built-in terminal whose tree follows your `cd`, and Git
  status right in the file list.
- **Open files you don't trust:** nothing in them runs, and everything has a limit.
- **Make it yours:** twelve themes, configurable keys, and help in six languages.

In more detail:

- **One tree, many files:** a directory tree logged into memory, the file window
  below it, Branch and Showall to list the files of a whole branch or of
  everything logged, and tags that group operations act on.
- **File operations:** copy and move (with or without the paths, with progress
  and conflict details), delete to the trash with Oops to restore, Prune,
  rename with masks or regular expressions, permissions and dates, Compare
  between two windows, and `J` to compare two files side by side.
- **Finding things:** Filespec by name (globs or regular expressions), date and
  size, Treespec to type a path,
  the fuzzy find (`|`) for a folder or file by pieces of its name, a SQL
  condition (seeK, `K`) by name, date, size or contents, bookmarks,
  and Ctrl+S to search the tagged files for text, in UTF-8, UTF-16 and
  Windows-1252 at once, with `AND`, `OR` and `NOT`.
- **Views of the list (Alt+V):** the Scan points at what in a folder deserves
  a look (hidden characters in names, setuid files, executables without
  protections, Office documents with macros), the Timeline shows the files by
  date, and the Table opens the list in the table viewer.
- **A pager from the shell:** `xy --view FILE` shows one file in the viewer
  and nothing else, and `COMMAND | xy --view -` what a command writes, as
  `less` and `most` do, for text, tables, books, pictures and PDFs
  ([the command line](docs/manual/cli.md#one-file-in-the-viewer)).
- **Looking inside:** a text, hex and dump viewer with search, a line filter with
  regular expressions and syntax colors, Markdown shown rendered, EPUB, FB2
  and Mobipocket ebooks to read as a book, comics (CBZ, CB7, CBT, and CBR through 7-Zip) read
  panel by panel or two pages side by side, PDFs with their contents, a search
  through all their text, turning and cut margins, Norton Guides, Linux packages (`.deb`, `.rpm`,
  Arch), a table mode with a SQL filter for
  spreadsheets, CSV, JSON Lines, DBF, SQLite and Parquet, and Ctrl+B to turn
  those records or lines into a script, JSON, SQL or anything else,
  Autoview next to the list, ZIP, 7z and TAR archives opened as directories,
  and display modes that show owners or what each file is.
- **Duplicates:** Alt+D finds files and whole folders with the same contents,
  without downloading anything from a folder mounted by rclone, and always
  leaves one copy.
- **Where the space goes:** the Usage view (Alt+U) lists a branch's folders
  and files by the space they take, largest first, down to what fills the
  disk; Alt+K Percent shows each folder's share right in the tree.
- **And more:** a built-in terminal whose tree follows the shell, remote
  machines over SSH and containers through `docker exec` (copy, move, rename,
  delete, permissions and dates there, Edit that rewrites the file in place,
  eXecute that runs a line there, and their own terminal), badges that say
  when Xylem runs as root or inside an SSH session, Google Drive,
  S3 and other cloud storage through rclone, network shares read in the
  background, bookmarks with names, an optional Git menu, the clipboard, a
  configuration screen and themes.

## Screenshots


The directory tree, the file window and the statistics:

![Xylem: directory tree, file window and statistics](docs/screenshots/tree.png)

**Branch** (`B`) lists the files of a whole branch; tagged files (`T`) are
highlighted and counted on the right:

![Branch view with three tagged files](docs/screenshots/branch-tagged.png)

**Split window** (F8), each side with its own directory:

![Split window: photos on the left, source code on the right](docs/screenshots/split.png)

**Menus on Ctrl and Alt**: holding Ctrl or Alt shows what each letter does
with it (in terminals with the kitty keyboard protocol; elsewhere F9 switches
the menus):

![Holding Ctrl and then Alt changes the menu at the bottom; then Ctrl+G shows the Git menu](docs/screenshots/demo-menus.gif)

**A SQLite database** in the viewer: the list of tables, a filter, a query with a
`JOIN`, and a `DELETE` refused, since Xylem only reads:

![A SQLite database: the list of tables, a filter on orders, a query joining two tables, and a DELETE refused](docs/screenshots/demo-sqlite.gif)

**Batch** (Ctrl+B): a table becomes a page, a SQL script and a database, each with a
preview, and each value escaped for that kind of file:

![A table of customers written by Batch as an HTML page, as a SQL script and as a SQLite database](docs/screenshots/demo-batch.gif)

**Comics** in the viewer: the cover in Autoview, two pages side by side, panel by
panel with `]`, and the report on the comic with `I`. The episode is
[Pepper&Carrot](https://www.peppercarrot.com) 6, by David Revoy (CC BY 4.0):

![A comic: its cover in Autoview, then pages 2 and 3 side by side, panel after panel from the left page to the right one, the pair whole again and the report on the comic](docs/screenshots/demo-comics.gif)

**Viewer** (`V`), with syntax colors:

![Viewer showing Rust code with syntax colors](docs/screenshots/viewer.png)

**Built-in terminal** (Alt+X): a `cd` in the shell takes the tree along, and
Alt+O types the tagged files at the prompt:

![Three tagged photos typed into wc -c with Alt+O](docs/screenshots/terminal-tagged.png)

**Git** (optional): status letters in the file list and the Git menu (Ctrl+G):

![File list with Git status letters and the GIT menu in the footer](docs/screenshots/git-menu.png)

**Usage** (Alt+U): where the space goes, folders and files together by the
space they take:

![The Usage view of a home folder: an old backup file at the top, then the projects, videos and downloads folders](docs/screenshots/usage.png)

**Themes**: besides the classic blue, `dark`, `light`, `mono`, `norton`,
`solarized`, `gruvbox` (below), `nord`, and three that look at home on today's
desktops: `slate` (in the style of Windows Terminal), `graphite` and `daylight`
(macOS in dark and light mode), `vivid`, with strong colors for
presentations, and `tropical`, `forest` (shades of green) and `ocean` (shades
of blue):

![The gruvbox theme](docs/screenshots/theme-gruvbox.png)

## Usage

```bash
xy [directory]                 # the file manager
xy --view FILE...              # one file, or several, in the viewer: a pager
COMMAND | xy --view -          # what a command writes, from the standard input
```

With no argument, it opens the current directory. `xy --help` shows the
options. To have the shell end up in the directory you were in when you quit
with Alt+Q, add the small shell function from
[Quitting and changing the shell's directory](docs/manual/quit.md).

### As a pager (`xy --view`)

`xy --view` is the viewer alone, with no file manager around it, used as a
pager for whatever the viewer reads: text, and also what `less` and `most` do
not read, as a table, a PDF, a book or a picture. It reads a file or the
standard input, and Q or Esc goes back to the shell.

It does not take the place of `less` for plain text: it reads a pipe to its
end before the first screen, and does not follow one as `tail -f` does.

```bash
xy --view server.log +/error            # starts at the first line with "error"
xy --view report.pdf data.xlsx          # N and P go from one file to the other
git log --stat | xy --view -            # the standard input
journalctl -b | xy --view -
curl -s https://example.org/data.csv | xy --view -    # a table opens as a table
PAGER="xy -F --view -" git diff         # as a pager; -F: a short output is written and xy ends
MANPAGER="xy --view -" man ls
xy --view notes.txt | grep -n todo      # in a pipe it copies the bytes, as cat does
```

The text has no frame, so the mouse of the terminal selects it. The colors of
`git log --color` and the bold of a manual page show as such, and no other
escape sequence reaches the terminal.
[The command line](docs/manual/cli.md#one-file-in-the-viewer) has the rest.

**Coming from 0.7?** Some Alt keys changed in 0.8 (Alt+U is now Usage, Alt+D
Duplicates); the [release notes](docs/manual/releases.md) have the table and
the lines for `config.toml` that bring the old ones back.

## Installation

**Ready-made binary:** download the archive for your system from the
[Releases](https://github.com/andrelnfernandes/xylem/releases) page: Linux
x86_64 or ARM64 (static, runs on any distribution) or Windows x86_64.
Extract it and put `xy` (`xy.exe`) somewhere on your `PATH`, e.g.:

```bash
tar xzf xy-v0.12.0-x86_64-unknown-linux-musl.tar.gz
install -m 755 xy-v0.12.0-x86_64-unknown-linux-musl/xy ~/.local/bin/
```

Each archive has a `.sha256` next to it, to check with `sha256sum -c`.

**Package (.deb or .rpm):** the releases from 0.5.0 on also have packages for
Debian, Ubuntu and their derivatives (`.deb`) and for Fedora, RHEL, openSUSE
and theirs (`.rpm`), for x86_64 and ARM64 (`arm64`/`aarch64` in the name).
Besides `xy`, they install the menu entry, the icons and the man page:

```bash
sudo apt install ./xylem-fm_*_amd64.deb     # Debian, Ubuntu
sudo dnf install ./xylem-fm-*.x86_64.rpm    # Fedora, RHEL (zypper on openSUSE)
```

The package is called `xylem-fm`, as on crates.io. It comes from the
Releases page, not from a repository, so it is not updated by itself: install
the next one the same way. To remove it, `sudo apt remove xylem-fm` or
`sudo dnf remove xylem-fm`.

**Homebrew (macOS and Linux):** from Xylem's own tap. It builds Xylem from
its source, so installing takes a few minutes; `brew upgrade` brings the next
version:

```bash
brew install andrelnfernandes/xylem/xylem
```

**Arch Linux:** the AUR has `xylem-bin`, which installs the static binary of
the Releases page, maintained by Amir Husayn Panahifar since 0.8.0. Thank you,
Amir!

```bash
yay -S xylem-bin     # or another AUR helper
```

**With Cargo** (needs Rust, via [rustup](https://rustup.rs), and a C compiler,
for SQLite and zstd), from
[crates.io](https://crates.io/crates/xylem-fm), where Xylem is called
`xylem-fm` (the name `xylem` was taken); the command is `xy`:

```bash
cargo install --locked xylem-fm
```

Or the latest code, straight from GitHub, or from a clone of the
repository (in the project folder):

```bash
cargo install --locked --git https://github.com/andrelnfernandes/xylem
cargo install --locked --path .
```

The binary goes to `~/.cargo/bin/xy` (which rustup already puts on your `PATH`).
To update, run the same command again; to remove it, `cargo uninstall xylem-fm`.

**Menu entry (Linux, optional; the packages already have it):** to have
Xylem in your desktop's application menu, opening in a terminal, run this in
a clone of the repository. `xy` must be on the `PATH` your desktop sees
(`~/.local/bin` usually is; `~/.cargo/bin` not always).

```bash
for s in 16 32 48 64 128 256 512; do
    install -Dm644 docs/icons/xylem-$s.png ~/.local/share/icons/hicolor/${s}x$s/apps/xylem.png
done
install -Dm644 docs/icons/xylem.svg ~/.local/share/icons/hicolor/scalable/apps/xylem.svg
install -Dm644 packaging/linux/xylem.desktop ~/.local/share/applications/xylem.desktop
```

**Man page (optional; the packages already have it):** in a terminal,
`xy --man` shows it; redirected, it prints the source to install (the
release archives for Linux also include it as `xy.1`):

```bash
mkdir -p ~/.local/share/man/man1 && xy --man > ~/.local/share/man/man1/xy.1
```

## Documentation

**F1** (or **Alt+H**, in terminals that keep F1 for themselves, like GNOME
Terminal) opens help about what you are doing: inside a prompt, the help for
that prompt; in a window, the help for that window, with links to the rest.

The same help is [the manual](docs/manual/index.md), readable here on GitHub,
and the man page (`xy --man`). Where to start:

- [What Xylem is](docs/manual/overview.md) and
  [the first five minutes](docs/manual/start.md);
- [the screen](docs/manual/screen.md), [the menus](docs/manual/menus.md) and
  the [vocabulary](docs/manual/glossary.md);
- the commands of each menu: [DIR and FILE](docs/manual/commands.md),
  [Ctrl](docs/manual/commands-ctrl.md) and [Alt](docs/manual/commands-alt.md);
- how-to pages with an animation of each step, such as
  [copying files with their paths](docs/manual/howto-copy-with-paths.md) and
  [finding what fills the disk](docs/manual/howto-disk-space.md);
- [release notes](docs/manual/releases.md) and
  [comparisons with other file managers](docs/manual/comparison.md).

The help also comes in Portuguese, Spanish, French, German and Chinese. The
Spanish, French, German and Chinese translations have not been reviewed by
native speakers: if you read one of these languages, [suggestions are welcome](docs/manual/TRANSLATING.md#reviews-wanted).

## Security: hostile files

Xylem should never crash, hang, run code, write outside the destination or
exhaust memory because of what a file contains or how it is named, even when
the file was crafted to do so. Files you download, archives you open, names a
remote server sends and repositories you clone are all treated as hostile. Any
such malfunction is a serious bug, and it will be fixed promptly once reported.

Nevertheless, bugs happen. Here is what Xylem does to keep the risk small:

- Everything Xylem reads on its own (text, hex, encodings, compressed files,
  archives, Markdown, spreadsheets, CSV, JSON Lines, DBF) goes through
  memory-safe Rust parsers. The
  exception is SQLite databases and Parquet files, read by libraries in C:
  they run in a process apart, with a ceiling on its memory and time, shut in
  by the kernel on Linux; on the other systems only when you open such a file
  with V, never in Autoview. No
  external program runs on a file unless you ask for it with E, O or X.
- Everything has a limit: how much is read, how much is decompressed, how long
  it takes and how much memory a decompressor may use. Only one level of
  compression is undone, and nothing is written to disk to show a file.
- Control characters and bidirectional controls (Trojan Source) never reach
  the terminal. Names with hidden bidi characters are marked, and O asks
  before opening them.
- When extracting archives or copying from a remote machine, paths with `..` or
  absolute paths are refused, symbolic links in archives are not extracted,
  setuid bits are dropped and names sent by an SFTP server are checked.
- Looking at a Git repository runs nothing it names: no hooks, `core.fsmonitor`,
  external diffs or text conversions, unless its folder is under `git_trusted`.
  One with filters of its own gets no markers, Status, Diff or Blame there.
- The dependencies are checked against the RustSec database in CI.

You can make the attack surface smaller still:

- Turn off decompression in the viewer (`viewer_decompress = false`, F12)
  if you browse untrusted folders with Autoview, or keep Autoview (F7) closed
  there.
- Leave Git integration off (`git = false`, the default) for repositories you
  did not create.
- Do not run Xylem as root.
- Open untrusted files with O only when you trust the program that will open
  them: Xylem hands the file over to it.

Found a problem? Please report it privately [via GitHub Security Advisories](https://github.com/andrelnfernandes/xylem/security/advisories/new), not in a public issue.
[SECURITY.md](SECURITY.md) says what counts as a vulnerability, what limits each
reader on each system and how to check a download.

## Roadmap

### Done

- The core (phases 0 to 4): the classic screen, the tree and the file
  window, Filespec, Showall and Branch, tags and group operations, the split
  window, Compare, archives, Edit and eXecute, configuration, themes,
  configurable keys, the help and persistent history.
- Beyond it: the built-in terminal, remote machines over SSH and containers
  (browsing, writing there, editing files in place, running commands, their
  terminal), cloud storage through rclone, with
  a large Drive opening at once, Git, the Usage view and its actions, bookmarks
  with names, Oops, binary files in a hex editor of your choice,
  Nerd Fonts icons, the help in six languages and an experimental Windows
  build.
- The viewer: encodings found by itself, compressed files, a configurable
  size limit, soft wrap, line numbers, goto line, a line filter, protection
  against hidden text direction characters, and a [table mode](docs/manual/viewer.md)
  with a SQL filter, and whole queries on SQLite, for spreadsheets (XLSX, ODS),
  CSV, JSON Lines, DBF with its memo files, SQLite and Parquet, and rendered
  Markdown.
- Batch (Ctrl+B) over tagged files, the records of a table or the lines of a
  text, with templates, conditions, totals and output to SQLite.
- Duplicates (Alt+D): files and whole folders, on local disks and through the
  hashes rclone gives.
- Finding: seeK (`K`), by words or a SQL condition, with an index of the
  contents, and the fuzzy find (`|`); the views of the list (Alt+V).
- Comparing two files side by side (`J`), and Linux packages in the viewer.

### Next

- **Remote machines (SSH):** Git over ssh, and periodic refresh.
- **Hardening:** the leftovers of the security pass, listed in
  [BACKLOG.md](BACKLOG.md).

### For later

- Windows: it builds and passes the tests (see
  [Windows](docs/manual/windows.md)), but it is not a priority. macOS: it
  builds, CI checks it, and it has been tested on a Mac; it installs with
  Cargo, with no ready-made binary yet.
- Postponed by choice: macros and chown.

The full list of what is left, including the developers' notes, is in
[BACKLOG.md](BACKLOG.md), and the order of the work is in
[the roadmap](docs/plans/roadmap.md) (in Portuguese).

## Structure

- `src/model/` — in-memory directory tree (arena), independent of the UI
- `src/app/` — global state (prompts, operations) and command execution
- `src/pane.rs` — one window: tree, file list, cursors and filespec
- `src/input.rs` — commands and the prompts' text field
- `src/keymap.rs` — default keys and configuration overrides
- `src/help.rs` — the help (F1): topics, links, and the man page
- `docs/manual/` — the manual: the help's topics, in Markdown
- [`demo/`](demo/README.md) — files in every format and Batch templates to try
- `src/filetype.rs` — what a file is, for the Type display mode
- `src/ui.rs` — screen drawing (ratatui)
- `src/viewer.rs` — text/hex viewer
- `src/viewer/` — table mode, rendered Markdown, line filter, SQL filter and Batch over records
- `src/usage.rs` — the Usage view
- `src/duplicates.rs` — finding duplicates
- `src/search.rs` — text search, in tagged files and in the viewer
- `src/decompress.rs` — compressed files, with limits
- `src/charset.rs` — text encodings
- `src/bidi.rs` — the guard against hidden text direction characters
- `src/archive.rs` — ZIP, 7z and TAR reading; ZIP and TAR creation
- `src/watch.rs` — notifications of changes on disk (inotify)
- `src/shell.rs` — editor and shell commands (with safe quoting)
- `src/editors.rs` — which editor E uses for each file (`[editors]`)
- `src/term.rs` — built-in terminal (pseudo-terminal, key codes, colors)
- `src/git.rs` — Git menu (Ctrl+G) and status markers, through the `git` program
- `src/rclone.rs` — folders mounted by rclone: which service, and its listings and hashes
- `src/remote/` — remote machines: SFTP over the system's `ssh`
- `src/config.rs` — configuration file, themes and formats
- `src/settings.rs` — configuration screen (F12)
- `src/state.rs` — prompt history between runs
- `src/model/compare.rs` — Compare rules
- `src/model/filespec.rs` — file filter
- `src/ops/` — copy, move and delete, in steps (progress, conflicts, cancellation)
- `docs/screenshots/tools/` — regenerates the README screenshots (`run.sh`, Linux)
- `tests/e2e.rs` — end-to-end tests: the real `xy` in a pseudo-terminal, driven by keys (Linux); `cargo test` also runs property tests (proptest) on the Filespec and the rename masks
- `docs/icons/` — the icon, in SVG, PNG (16 to 512) and ICO
- `build.rs` — embeds the icon in `xy.exe` (Windows)
- `packaging/linux/` — menu entry (`xylem.desktop`) and the `.deb` and `.rpm` packages (`packages.sh`)
- `site/` — the website

## About

It was called **xt** until version 0.1; on its first run, it moves xt's
configuration, history and bookmarks to its own folders. The name: the xylem is the
tissue that carries water through a tree.

## Disclaimer

Xylem is an independent project, written from scratch, with no code from and no
connection to XTree, ZTreeWin or the other programs it is compared with. Their
names belong to their owners; see [Comparisons](docs/manual/comparison.md#names).

## License

Xylem is released under the [MIT License](LICENSE).
