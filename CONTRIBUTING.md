# Contributing

Bug reports, ideas and pull requests are welcome:
[issues](https://github.com/andrelnfernandes/xylem/issues). Security
problems go privately through
[GitHub Security Advisories](https://github.com/andrelnfernandes/xylem/security/advisories/new)
([SECURITY.md](SECURITY.md)).

## Before a pull request

These three must pass:

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

`cargo test` also runs the end-to-end tests (`tests/e2e.rs`: the real `xy`
in a pseudo-terminal, driven by keys, on Linux) and property tests
(proptest) on the Filespec and the rename masks.

Every file Xylem reads is treated as hostile: a parser gets a limit on what
it reads and allocates, and a test with a crafted file. The manual
(`docs/manual/`) is also the help (F1) and the man page, so a change in
behaviour changes its topic too; [TRANSLATING.md](docs/manual/TRANSLATING.md)
says how the five translations follow.

## Structure

The main parts:

- `src/model/` — in-memory directory tree (arena), independent of the UI
- `src/app/` — global state (prompts, operations) and command execution
- `src/pane.rs` — one window: tree, file list, cursors and filespec
- `src/input.rs` — commands and the prompts' text field
- `src/keymap.rs` — default keys and configuration overrides
- `src/help.rs` — the help (F1): topics, links, and the man page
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
- `src/seek.rs`, `src/seek_form.rs` — seeK (`K`): the box, its form (Ctrl+F) and the search
- `src/index.rs`, `src/catalog.rs`, `src/indexes.rs` — the index of words, the catalog of a disk, and the screen that lists them (Alt+N in seeK)
- `src/disk_walk.rs` — the walk of a whole disk for seeK, without logging it
- `src/scan.rs`, `src/timeline.rs` — the Scan and the Timeline (Alt+V)
- `src/chooser.rs` — `xy --chooser-file`: picking files for another program
- `src/players.rs` — which program `P` plays a file with (`[players]`)
- `docs/manual/` — the manual: the help's topics, in Markdown
- [`demo/`](demo/README.md) — files in every format and Batch templates to try
- `docs/screenshots/tools/` — regenerates the screenshots, GIFs and the video (`run.sh`, Linux)
- `tests/e2e.rs` — end-to-end tests: the real `xy` in a pseudo-terminal, driven by keys (Linux); `cargo test` also runs property tests (proptest) on the Filespec and the rename masks
- `docs/icons/` — the icon, in SVG, PNG (16 to 512) and ICO
- `build.rs` — embeds the icon in `xy.exe` (Windows)
- `packaging/linux/` — menu entry (`xylem.desktop`) and the `.deb` and `.rpm` packages (`packages.sh`)
- `site/` — the website
