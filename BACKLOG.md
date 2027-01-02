# Backlog

What is known to be left to do, kept here so it does not live only on one
machine. The user-facing summary is the website's
[Toward 1.0](https://andrelnfernandes.github.io/xylem/next.html) page; detailed plans are in [docs/plans/](docs/plans/)
(in Portuguese). The order of the work and the rhythm of releases are in
[docs/plans/roadmap.md](docs/plans/roadmap.md).

## Bugs

None open.

## Security

Leftovers of the security pass that came from an external audit
([docs/plans/security.md](docs/plans/security.md); PRs #37 to #40 did the
rest).

1. **Copying many files out of a compressed TAR is slow.** Opening one no longer
   holds the screen up ([docs/plans/compressed-tar.md](docs/plans/compressed-tar.md)),
   and Esc stops a copy, but each file copied decompresses the archive from the
   start again. One pass over the archive could serve all the files asked for.
2. **eXecute (`%f`, `%t`) on Windows.** `cmd` expands `%VAR%` even inside
   quotes, so a name with `%PATH%` in it changes. E and O already avoid it
   by passing the file in `XY_FILE`; commands typed with X still put the
   names in the line. Could pass each file in a variable of its own.
3. **ssh password through a file on Windows.** On Unix the askpass answer
   goes through a named pipe (mode 0600); on Windows it is written to a file
   under `%LOCALAPPDATA%` (private to the user) for a moment. A Windows
   named pipe would avoid the disk. Low priority; needs testing on Windows.
4. **What the table readers still cannot limit**
   ([docs/plans/search-and-table-limits.md](docs/plans/search-and-table-limits.md)).
   An `.ods` is built whole by its reader, up to 100 million cells (about 3 GiB)
   that a small file can ask for with `number-rows-repeated`. `.ods` and `.xls`
   are read by a process apart with 2 GiB of memory, where that reading ends,
   and Esc and the time limit end it at any point. A Parquet
   list can repeat one dictionary value many times within a row, which the smaller
   batches do not bound: Parquet is read by a process apart with 2 GiB of memory,
   and the reading ends there (not tested with such a file).
   Searching from one tagged file to the next in the viewer still holds the screen.
   Parquet files in LZ4 do not open: the crate's `lz4` feature is off (`lz4_flex` only
   brings the dependency). Turning it on means one more reader of hostile files.
5. **SQLite and Parquet's zstd are C libraries: replace them with Rust as soon
   as a usable option appears.** The author's decision. Both are read by a
   process apart since [docs/plans/table-worker.md](docs/plans/table-worker.md),
   shut in on Linux, where Autoview reads them; on Windows, macOS and FreeBSD
   the process is not shut in, and they run only with V. What to watch:
   - zstd: a way for the `parquet` crate to decode through a Rust codec; Xylem
     already has `ruzstd` for `.zst` files. **To investigate, with no date (the
     author asked on 2026-11-14 to be reminded of it):** not waiting for the crate,
     and putting a small crate named `zstd` in its place with `[patch.crates-io]`,
     backed by `ruzstd`. In `parquet` 60.1 the codec is chosen in a fixed
     `create_codec` (`src/compression.rs`), with no hook for another one, and it
     calls only `zstd::bulk::Compressor`, `zstd::bulk::Decompressor`,
     `zstd_safe::get_frame_content_size` and `zstd_safe::compress_bound`; in Xylem
     only `parquet` depends on `zstd`, so `zstd-sys` would leave the tree. Not
     tested. To find out: how much slower `ruzstd` decodes, what to do with
     compression (Xylem only reads Parquet today), the cost of following `parquet`
     at each update, and a fuzz of corrupt Parquet files through it.
   - SQLite: a Rust implementation that reads real SQLite files reliably and is
     mature enough for hostile ones. Limbo is now Turso Database (crate `turso`).
     Checked on 2026-10-30, at 0.9.0-pre: not yet. Replace it when it has reached
     1.0, builds with no C (`default-features = false`, `pure-rust-crypto`, no
     `mimalloc`), and a fuzz of corrupt files no longer makes it panic or hang.
   Once one is replaced, its format can go back to Autoview. Until then, running
   them in a separate, isolated process would contain a bug in them. Also recheck
   the C dependencies whenever these crates are updated: `cargo tree | grep -- -sys`.
6. **chrono is unmaintained** ([RUSTSEC-2026-0543](https://rustsec.org/advisories/RUSTSEC-2026-0543),
   seen on 2026-11-21; ignored by name in `deny.toml`, so the check in CI still
   passes). There is no fixed version. Xylem uses it itself, for dates: the Timeline, `W` and the filespec on
   `modified`, the info panel, archives, and the viewers of certificates and
   binaries, among others. It also comes through `arrow`/`parquet` and `trash`. To
   decide: moving Xylem's own code to another date library (`jiff` or `time`), which
   still leaves chrono in the tree while those crates pull it, and following them.
   Recheck with `cargo tree -i chrono`.

Decided against: wiping the password from memory (`zeroize`: ssh and the
pipe hold it too), and checking where remote symlinks point (copying a link
as a link is what `cp -a` and `rsync -l` do).

## Features

- **MOBI ebooks** (asked on 2026-11-21;
  [docs/plans/viewer-mobi.md](docs/plans/viewer-mobi.md);
  [the manual](docs/manual/viewer.md#mobipocket)): the first stage is done.
  `.mobi`, `.azw` and `.prc` open as a book by the same road as the EPUB and
  the FB2 (the title page, the report, the contents, the notes, the images,
  `R` and the time read), plain or with PalmDOC compression, in Windows-1252
  or UTF-8.
  Checked on 2026-12-19 with thirteen books of the author's, made by calibre
  (0.9 to 3.48) and one by another program, with a Kindle Format 8 copy
  too: every one opens whole, every image is its record, and every line
  of the contents leads to its line of the text. Still open:
  - HUFF/CDIC compression, and books that are only Kindle Format 8
    (`.azw3`): both are said, with the metadata, and their text is not read;
  - the NCX index (INDX records) for the chapters and the contents of a book
    with no contents page; the cover when the text does not show it.
  A book with DRM is only said to be, by decision.
- **Remote machines, phases 3 and 4** (phases 1 and 2 are in 0.4.0, phase 3 in 0.7.0;
  [docs/plans/ssh-write.md](docs/plans/ssh-write.md)):
  3. writing on the remote machine: done (rename, mkdir, copy, move, delete,
     prune, permissions, dates, and Duplicates there). Copying there does not recreate
     symbolic links (OpenSSH's SYMLINK takes its paths in the other order),
     nor copy between two remote machines; downloads still wait for each
     32 KiB block;
  4. finishing: Edit done (`E` downloads a copy, opens the editor and rewrites
     the file itself on the server, up to 1 MiB; see
     [docs/plans/ssh-edit.md](docs/plans/ssh-edit.md)). Open stays a copy
     that does not go back (the message says so). eXecute over ssh is done
     ([docs/plans/ssh-execute.md](docs/plans/ssh-execute.md)). Still to do:
     Git over ssh, periodic refresh instead of inotify.

  Containers without sshd (`docker://`, through `docker exec` and the
  container's `sftp-server`) are done.
- **Disk usage** ([docs/plans/usage.md](docs/plans/usage.md)): phases 1 to 3 are
  done, the actions of phase 3 in 0.7.0. With no date: grouping by type and
  export.
- **Duplicate files** ([docs/plans/usage.md](docs/plans/usage.md), "Duplicados";
  [the manual](docs/manual/duplicates.md)): done on local folders, whole folders
  included, through rclone by the service's hashes, and over SSH (read through
  SFTP; hard links show as pairs there, since SFTP gives no inode). Still open:
  whole folders in the cloud.
- **Cloud mounts** ([docs/plans/cloud-opening.md](docs/plans/cloud-opening.md);
  [the manual](docs/manual/cloud.md)): the tree reads in the background, F3 and
  going to a path included, and `*`, Branch, Usage, Compare and Prune ask rclone for
  the whole branch at once. V and Autoview read the file in a thread, and Esc gives
  it up ([docs/plans/network-off-ui.md](docs/plans/network-off-ui.md)). Automatic Git
  status and inotify stay off there. Still open, all on the main thread: Tab in the
  Treespec; the `stat` per folder of a Prune on an SMB share; the window over a big
  file, read as it scrolls; the start of a book, a comic or a PDF; the viewers
  opened from Duplicates, Usage, Alt+V and a comparison. And while an archive on a
  mount was being read in the background, the main thread was seen waiting for
  rclone, for a reason not found yet.
- **Querying the disk, by name and by content**
  ([docs/plans/query.md](docs/plans/query.md)): done. Stages 1, 2, 4 and 5
  (PRs #118 and #119, 2026-11-15): `W` and `Ctrl+W` keep the files that meet a SQL
  condition, by name, by contents (`contains`, read with no index) or through a
  `tantivy` index per branch, and the search box. Stage 3 (2026-12-19): `W` with
  a `SELECT` runs it in SQLite over the list and shows the result as a table,
  sorted with `s`, where `Ctrl+T` tags in the tree the files of its rows;
  ready-made queries and one's own under Alt+V, Q; `contains()` and `words()`
  inside a query, in an archive and over SSH too; and a table kept in a file
  joins with the list (`JOIN file('owners.csv')`). After it: `lines()` and
  `sha256()` in a query, and three ready-made queries on what Windows and
  macOS would refuse ([docs/plans/swiss-knife.md](docs/plans/swiss-knife.md)).
  From the same plan: Alt+Y copies the path in other forms (the name, the
  folder, in quotes for a shell, `file://`), Info shows the extended
  attributes of a file, and a `.torrent` opens as a report. Left of these:
  `H` checks a file against a hash pasted or found in a checksum file beside
  it, and `file('SHA256SUMS')` is a table in a query. Left of these: MD5 and
  CRC (`.sfv`) are not checked; `H` does not read on another machine nor
  inside an archive; it checks one file, not the tagged ones; a query
  computes only SHA-256;
  `H` after the dump shows the runs of text of a binary file, with their
  offsets. Left of this: only the first 64 MiB are looked at, in the
  viewer's own thread; the least length of a run (4) is fixed; UTF-16 big
  endian and UTF-32 are not found;
  `y` in the viewer has no menu of forms; the origin of a download on Windows
  (the `Zone.Identifier` stream) is not read; `.url`, `.desktop` and
  `.webloc` shortcuts got no report, since they already open as text.
  `I` in hex is a data inspector (the bytes at a cursor as integers, floats
  and dates, in the two byte orders), and Info counts the lines, the words
  and the characters of a text file. Left of these: a file over 32 MiB is
  not counted (no count in the background); the inspector reads no UTF-8,
  GUID or DOS date, and its cursor is not set with the mouse.
  Left of stage 3:
  - the message at the end does not count the files read, answered by the
    index and left out, as that of `W` does;
  - a column made with `human()` sorts as text, not by its value;
  - a sheet of a spreadsheet is picked by its number, not by its name;
  - the title of a column with no `AS` shows the row the query was given:
    `sha256(file_id)` for `sha256()`;
  - names that differ only in case are found for A to Z, not for accented
    letters, and folders are not looked at;
  - `type` off this machine's disk is what the name alone tells, and `owner`
    is not asked of another machine;
  - not measured: over 2,000,000 files, the 1 GiB ceiling, `GROUP BY owner`
    and `type` on a large tree, `contains()` over many files, sorting a result
    of millions of rows.
- **Compare by contents** (asked on 2026-12-02): a mode of Compare (`C`, and `B`
  for the whole branch) that ignores dates and tells files apart by what they
  hold: different sizes are different without reading; equal sizes are read
  side by side and stop at the first byte that differs. Then `A` or `D` tags
  what differs and Alt+C copies only that (the sync Compare already does, by
  whole files, not by blocks inside a file as `rsync` does). Local against
  local first; against a remote machine it means reading the remote files
  through SFTP (no hash on the server without running a command, which waits
  for eXecute over ssh), and in the cloud the service's hashes through rclone,
  as Duplicates does. Mirroring (removing on the other side what this side
  lacks) only with a clear question, since it deletes. Both trees are hostile:
  reads bounded and stoppable with Esc.
- **Regular expressions in W** (asked on 2026-12-02;
  [docs/plans/w-regexp.md](docs/plans/w-regexp.md);
  [the manual](docs/manual/tables.md#the-sql-filter)): done. `REGEXP` and
  `NOT REGEXP` in the SQL condition of W, Ctrl+W, the table filter and the
  Batch, as in `name REGEXP '^log-[0-9]{4}'`, compiled once with a size limit.
  The case counts; `(?i)` ignores it. Not done: a pattern taken from a column.
- **Regular expressions in the viewer's search** (asked on 2026-12-02;
  [docs/plans/viewer-search-regex.md](docs/plans/viewer-search-regex.md);
  [the manual](docs/manual/viewer.md#searching)): done. F4 at the prompt of
  `F`, `B` and `/` goes through text, regex and hex, in text, in hex and in
  every view that searches; Space in Ctrl+V takes the regex to the next tagged
  files, and Ctrl+S reads it as text. Still open: highlighting every match on
  the screen (only the current one is, as with plain text), and a match longer
  than the overlap of two blocks in a text of more than 16 MiB.
- **Links to the tagged files** (asked on 2026-12-02): no command makes a
  link today. One that makes a symbolic link (or, by choice, a hard link) to
  the file under the cursor or to each tagged file, in a folder typed or
  picked with F2, under the file's own name, as Copy would place it: for
  `sites-enabled`, `/usr/local/bin` and the like. A directory gets only a
  symbolic link. Never over an existing name (refused, not asked); the target
  written as typed, absolute or relative to the link (to decide which is the
  default). A hard link across file systems is refused with the reason. On a
  remote machine, SFTP's SYMLINK takes its paths in the other order in
  OpenSSH (see phase 3 above): the target first.
- **Time left in Copy and Move** (asked on 2026-12-02;
  [docs/plans/copy-eta.md](docs/plans/copy-eta.md);
  [the manual](docs/manual/copy-move.md#how-long-is-left)): done. The footer
  shows the rate and the time left, from a cost per byte and a cost per file
  over the last ten seconds. Still open: the same for the other long jobs with
  a byte count (Duplicates, Usage). Not measured: a copy over SSH and on an
  rclone mount. On a local disk the first estimates of a large file are short,
  since the system takes the first gigabytes in memory.
- **One file in the viewer from the shell** (`xy --view FILE`, asked in issue
  191 on 2026-12-17; [docs/plans/cli-view.md](docs/plans/cli-view.md);
  [the manual](docs/manual/cli.md#one-file-in-the-viewer)): done for files
  of this disk (N and P between them) and for the standard input (`COMMAND | xy --view -`, asked in
  the same issue on 2026-12-20), with no frame around the text and with Q or
  Esc back to the shell. Against the pager `most`, still missing: two windows
  on the screen, a number before a key, and following an input that is still
  coming. Blank lines squeezed (`-s`) and the tab width (`-tN`) are done for
  text read whole; not for a file over 16 MiB (`-s`) or for the code of a
  Markdown document (`-tN`). Not tried: the keys with the input in a pipe on macOS, FreeBSD and
  Windows. Still open: a file of another machine or inside an archive, a
  line or page to start at, the next and the previous file of a picture or a
  comic, and `xy FILE` with no option, which would open the whole program
  with the cursor on the file. Not tested: E with a real editor in a
  terminal, and a file read in the background on a slow mount.
- **Images in the viewer** ([docs/plans/viewer-images.md](docs/plans/viewer-images.md),
  [docs/plans/viewer-images-kitty.md](docs/plans/viewer-images-kitty.md);
  [the manual](docs/manual/viewer.md#images)): done. PNG, JPEG, GIF, WebP and
  BMP in V and in Autoview, drawn by the terminal in Kitty and Ghostty and in
  half blocks elsewhere, with zoom, compressed for Kitty and Ghostty from 1.4.0
  (by the version the terminal gives; [docs/plans/viewer-pictures-finish.md](docs/plans/viewer-pictures-finish.md)).
  Each image is decoded in a process of its own, `xy --image-worker`, shut in
  on Linux ([docs/plans/autoview-worker.md](docs/plans/autoview-worker.md)).
  Certificates, keys and executables are read in a process of their own too,
  `xy --report-worker` (same plan); still read in the main process, on
  whatever file the cursor passes over: Linux packages, Office documents and
  an EPUB as text.
  Pictures also go by iTerm2's protocol and by Sixel, in any terminal that
  says it has one (`src/graphics/`: what the terminal answers, the choice,
  the pictures painted over the cells; `xy --graphics` prints the answer).
  Still open: those two ways seen in real terminals (Windows Terminal, foot,
  WezTerm, iTerm2: so far only tests against what their sources say they
  answer); Kitty's placeholder cells asked for by its feature query, in place
  of the list of terminals; tmux with passthrough; EXIF as a report and as
  columns of W; images inside a notebook or a Markdown file;
  animation; SVG, HEIC, AVIF and TIFF. Video frames stay out (they need C
  libraries or outside converters); PDF pages have a reader of their own, in
  Rust (see PDF below).
- **The images of an ebook**
  ([docs/plans/viewer-ebook-pictures.md](docs/plans/viewer-ebook-pictures.md)):
  in an EPUB and in a FictionBook, `A` opens the image on the page as a
  picture, and `]` `[` walk the images of the book (done, the manual in six
  languages included). The images inside the page
  ([docs/plans/viewer-ebook-pictures-inline.md](docs/plans/viewer-ebook-pictures-inline.md),
  [docs/plans/viewer-pictures-finish.md](docs/plans/viewer-pictures-finish.md)):
  in Kitty and Ghostty the small images of an EPUB or a FictionBook show
  inside their lines and the others as figures between the paragraphs, a
  formula in the color of the text, with `reader_pictures` to turn it off
  (done). Left: figures in the cells of a FictionBook table; and in a big
  FictionBook each picture inside a line reads and parses the whole book again
  (0.3 ms on 171 KiB, so near 55 ms on 30 MiB, more zipped or in cp1251: a page
  of 20 formulas fills in over a second). To fix: keep the offset of each
  binary from the first reading, with the decoded text kept while the book is
  open. To check: whether
  an Office document over 16 MiB opens with V (an EPUB did not, and now
  does). Out of that plan, with no date: the cover on the title
  page and in Autoview, images in the middle of the text, and the same key in
  Office documents.
- **Comics** ([docs/plans/viewer-comics.md](docs/plans/viewer-comics.md),
  [docs/plans/viewer-spread.md](docs/plans/viewer-spread.md);
  [the manual](docs/manual/viewer.md#comics)): done. CBZ, CB7 and CBT, solid or
  not, and CBR through a program named in F12; `W`, panels with `]` `[`, a part
  picked with the mouse, a grid, two pages side by side, manga with `M`, `R`,
  `I` with `ComicInfo.xml`, the cover in Autoview. Left out, by decision: a
  compressed TAR, a ZIP with a password, a comic inside an archive or on a
  remote machine (it says to copy it here first), `O` entering a comic as a
  folder, AVIF and JPEG XL pages, and vertical reading with no pages
  (webtoons).
- **PDF** ([docs/plans/viewer-pdf.md](docs/plans/viewer-pdf.md);
  [the manual](docs/manual/viewer.md#pdf)): done, through `hayro` (Rust, no C)
  in a process apart with limits on memory and time. The pages as a comic's,
  turned (`>` `<`), without margins (`X`), at night (`N`), two side by side as
  `/PageLayout` and `/Direction` say; the contents (Tab, `]` `[`), labels in
  `g`, links; a search through all the text and the text alone (`T`);
  passwords; `R`; a report (`I`) with what the PDF could do and Xylem does
  not; the first page in Autoview. Left for later:
  - drawing only the part enlarged, so the zoom stays sharp past about five
    times the screen (the author kept the zoom of the whole page on
    2026-12-12), and `1` as the printed size;
  - opening at the height a link or an item of the contents points to
    (`/XYZ`); the process already gives it;
  - `match 3 of 41` in the footer, the view going to the match on a page
    enlarged, and joining words cut with a hyphen at the end of a line;
  - `T` going back to the page read in the text, not the one it was pressed
    on;
  - a drawing left behind (Esc, a page turned) kills the process, and the next
    page opens the PDF again: on a big PDF, turning fast costs that. The
    drawing could finish and be thrown away instead;
  - a GIF of it for the README and the site.

  Left out: filling in forms, notes, JavaScript, OCR of scanned pages.
- **ISO images as a folder** (asked on 2026-12-02): `.iso` opened with Alt+F5,
  read-only, like the other archives (navigation, View, search, Compare, Copy
  to extract). ISO 9660 with Joliet and Rock Ridge for long names; a hostile
  format like the others: entries with `..` or absolute paths ignored, links
  never followed out, limits on entries and on the directory depth.
- **Linux packages as a folder** (asked on 2026-12-02): today `.deb`, `.rpm` and
  Arch packages open in V as a report; Alt+F5 would open the files they carry
  as a tree. The `.deb` (its `data.tar.*`) and Arch packages are tar inside and
  reuse the TAR reader; `.rpm` needs a reader for its cpio payload. Read-only,
  the same rules as the other archives.
- Postponed by choice: macros, chown. Graft (Alt+G) moves a branch in one
  rename, and to another disk copies it whole, checks the copy and only then
  deletes the original (`docs/plans/graft.md`). Left out: merging into a
  folder that exists, a remote machine, and undoing it with Oops. macOS: to
  look at again when there is a machine to test on. It builds (#123, checked in CI) and watches the
  directories with kqueue, which reports files created, deleted or renamed in a
  directory but not a change in the contents of a file already there: a file that
  grows keeps its old size on screen until the directory is read again. FSEvents
  would report it, but gives the paths resolved (`/private/tmp` for `/tmp`), which
  `watch.rs` would have to map back.
- Left out by decision: Xylem in its own window, external converters, HTML in the
  viewer, a treemap, and what of ZTreeWin serves parity more than use
  (Wash, Volume, Hide, video commands). A feature goes in only when it is useful
  to the people using Xylem (the author's rule, 2026-12-02): so also Zlist, saving and loading the log
  (reading a disk is already fast, and a saved tree of a Drive would be stale
  when opened). Also left out (2026-12-02), from the
  "mount anything as a folder" of Far Manager and Midnight Commander: SQLite as a
  folder (V already opens it as tables with the SQL filter, which is better),
  the Windows registry (Windows is not a priority), and processes as a folder
  with Delete killing one (the key that deletes files would kill processes, and
  as root a Delete in the wrong place brings the system down). FTP, S3 and the
  other services stay with rclone mounts.
- **The mouse** ([docs/plans/mouse.md](docs/plans/mouse.md)): approved by the
  author on 2026-11-18, after being left out before. Off by default, turned on in
  F12; the wheel, clicks on the tree, the lists and the footer, double click, tagging
  with the middle button, a right-click menu, and the mouse passed to the programs of
  the built-in terminal. Done (PR #124). Not yet: clicks on the viewer's list of
  sheets, its structure and its record (the wheel works there), and a right-click
  menu in Usage and Duplicates.
- **New file viewers** ([docs/plans/viewers.md](docs/plans/viewers.md)):
  six subprojects, security first. Done: subproject 1 (encodings, compressed
  files, the size limit; PRs #44 to #49), and the table mode with SQLite and the
  SQL filter (subprojects 2 and 5; PR #63), documented in
  [the manual](docs/manual/viewer.md). The windowed viewer (3) is started by the
  tables, with no limit of rows in 0.8.0
  ([docs/plans/tables-windowed.md](docs/plans/tables-windowed.md)). Still to do:
  Parquet in windows (0.9). The logs (4) are done with the seven viewers below;
  left of them: End reading a windowed text from its end, the end of a compressed
  log read in the background, and following a remote file. The text
  is in windows too ([docs/plans/text-windowed.md](docs/plans/text-windowed.md)): a
  file on disk over 16 MiB is read as the screen moves, with no size limit (one of
  234 MB takes 15 MB of memory, not 475). Left of it: a Batch over such a text still
  reads it into memory up to the limit; in Ctrl+V, a search that finds nothing in a
  big file does not go on to the next tagged file; End waits for the count instead
  of reading the file from its end (for the logs). Fixed-width and multi-record files (SDF,
  CNAB, SPED) are out, by decision (2026-11-11): they go to a separate product
  ([docs/plans/viewer-positional.md](docs/plans/viewer-positional.md)).
  Seven new viewers are done (PR #122, merged on 2026-11-17, with the fixes of
  its audit; the list is in "Viewers novos" of
  [docs/plans/viewers.md](docs/plans/viewers.md)). What each one leaves for later
  is in the "Implementação" section of its spec:
  logs ([viewer-logs.md](docs/plans/viewer-logs.md), which is subproject 4), JSON,
  YAML and TOML as a tree ([viewer-tree.md](docs/plans/viewer-tree.md)), DOCX,
  ODT and PPTX ([viewer-office.md](docs/plans/viewer-office.md)), executables
  ([viewer-binaries.md](docs/plans/viewer-binaries.md)), certificates and keys
  ([viewer-certs.md](docs/plans/viewer-certs.md)), Jupyter notebooks
  ([viewer-jupyter.md](docs/plans/viewer-jupyter.md)) and patches
  ([viewer-patch.md](docs/plans/viewer-patch.md)).
- **Rendered Markdown in the viewer**
  ([docs/plans/markdown.md](docs/plans/markdown.md)): done, on `.md` and
  `.markdown`. Still open: the help's small parser could move to the same
  parser one day (it also feeds the man page); icons with Nerd Fonts were left
  out on purpose, because they add nothing to the rendering itself.
- **Batch over files and records** ([docs/plans/batch.md](docs/plans/batch.md)):
  complete. Left for when they are missed: Parquet and XLSX as outputs. Records into
  `.bat`/`.cmd` wait for item 2 of Security.

- **Views** (Alt+V, [docs/plans/views.md](docs/plans/views.md)): done for
  0.9.0. The Scan and the Timeline (stages 1–3, PR #133), and the Table
  (stage 4). The Table was measured with 2,000,000 files before it was
  written (2026-11-21: a compact snapshot takes 139 MiB and 0.37 s) and again
  as written (2026-11-22: 278 MiB, 150 ms, the snapshot keeping each file's
  entry whole). It sorts by any column (new: the other tables of the viewer
  do not). Left for later: `T` in the Table to tag a file of the list, and
  the compact snapshot of the first measurement.
- **zoxide** (`Z`): the optional appendix of
  [docs/plans/fuzzy-find.md](docs/plans/fuzzy-find.md), whose stages are done
  (0.9.0).
- **New formats** for the viewer: `.deb`, `.rpm` and Arch packages, with their
  install scripts, are done (PR #154, in 0.10.0;
  see [docs/plans/viewer-linux-packages.md](docs/plans/viewer-linux-packages.md)).
  What remains are container images, the systemd journal, EVTX, Arrow and
  Avro, pcap and Firebird: proposals, nothing approved.
- **More package formats** for the same report, proposals, nothing approved:
  - **Alpine `.apk`** (Alpine, Docker images): gzip tar streams with
    `.PKGINFO` and `.pre-install`/`.post-install` scripts, close to the Arch
    package, so most of its reader would serve. The cheapest one left.
  - **FreeBSD `.pkg`**: a tar (zstd, xz or gzip) with `+COMPACT_MANIFEST`
    and `+MANIFEST`, JSON or UCL, holding the metadata, the file list with
    modes and owners, and the install scripts. Needs a bounded parser for
    the manifest.

## Xylem as a programming cockpit

A draft, with no date yet: [docs/plans/cockpit.md](docs/plans/cockpit.md). First come
searching the project, a list of `file:line` locations, and opening the editor at
the right line.

## Translations behind English

During development only the English manual is updated; the other languages (pt,
es, de, fr, zh) are synced later, in one documentation task with the website
rework. The 0.8.0 release synced them all (#126), and the 0.9.0 release synced
them again, the new pages included (`finding.md`, `fuzzy.md`, `views.md`).
Nothing is behind now.

## Tests

- **`term::tests::sync_changes_directory_and_sets_the_tagged_files` failed once
  in about 50 runs** of the whole suite (2026-11-07, home on NFS). `write_script`
  failed and `sync` fell back to the plain ` cd --`. Not reproduced in 60 more
  runs with logging, so the cause is a suspicion: the opener tests remove the
  `run-<pid>` folder that every test in the process shares (`fs::remove_dir(run)`
  in `src/app/tests.rs`), and that may happen between `run_dir()` and the
  `create_dir` of `terminal-<nanos>` in `private_dir`. Two nanosecond names
  alike, or an NFS error of the moment, would give the same symptom. To fix when
  it is caught: log the error of `write_script` in the test.

- **`viewer::image_worker::client::tests::what_the_decoder_refuses_comes_back_in_its_words`
  failed once** in a run of the whole suite (2026-12-18, the machine with a load of
  2.6), and passed in the two runs after it and in five runs alone. It failed in its
  last `assert!` (`src/viewer/image_worker/client.rs`, line 121): the process was sent a
  PNG of 4000 x 2001, over the 8 million pixels Autoview takes, and the reason that came
  back did not say `over the limit of 8 million`. What it said was not kept. A
  suspicion, not checked: under load the process ended in another way (its memory
  ceiling, or a start that failed), and the reason was that of a process that stopped.
  To find out when it is caught again: the message of the `assert!` prints the reason.

## To evaluate

- **What is left of building the Showall list on a huge tree.** The sort that
  held the screen for seconds is fixed in 0.10.0 (it was the first item of Bugs):
  with 2,000,000 files, `Pane::refresh_files` went from 4.9 s to 0.66 s on the
  main thread (from 2.3 s to 0.35 s with 1,000,000), and `model::sort::sort_by`
  alone from 4.7 s to 0.40 s. Measured on 2026-11-22 on a machine with 8 cores
  ([docs/plans/views.md](docs/plans/views.md), "Medição da Tabela"). What is
  left, if a bigger tree asks for it: the filespec costs 0.13 s even for `*`
  (`globset` over every name), and the list is still sorted again each time it
  is rebuilt. Measure with
  `XY_TABLE_N=2000000 cargo test --release table_measure -- --ignored --nocapture`
  and, for the sort alone in every mode,
  `XY_SORT_N=2000000 cargo test --release sort_measure -- --ignored --nocapture`.

- **Reading the tree with several threads on local disks** (asked on
  2026-12-02). A log of a whole branch (`*`, and what logs a branch before
  showing it: Branch, Compare with `B`) goes through
  `Tree::run_job`, one directory at a time on the main thread, within a time
  budget per frame. The four readers of `Reads` (`src/model/tree.rs`) serve only
  mounts that read slowly. Reading several directories at once on a local disk
  (or NFS, SMB) could cut a full log several times over. Measure first: a log of
  `/` and of a big home, cold and warm cache, on SSD and on NFS, against
  `fd`/`find`. If it pays: the readers return the entries and the main thread
  only puts them in the arena, keeping the order of the tree, the device limit,
  Esc and the progress as they are.

- **The memory of a big tree (JSON, YAML, TOML):** the tree stops at 2,000,000
  nodes, which take about 170 MiB; a JSON of 4 MiB such as `[0,0,0,...]` reaches
  that. Nothing breaks, but a lower limit, or nodes made smaller, would weigh
  less (found in the audit of #122).

- **The wheel over less or man in the built-in terminal:** a program on the
  alternate screen that did not ask for the mouse has no scrollback, so the wheel
  does nothing there. xterm's `alternateScroll` sends ↑ and ↓ instead; but some
  programs take ↑ as something else, so it needs a look.

Details from an outside list of suggestions (2026-11-01) that the items above do
not have. Nothing here is decided. The rest of that list was already planned, or
postponed by choice (macros, chown).

- **Symbolic permissions:** A and Ctrl+A take octal only (`755`). They could also
  take `+x` or `u+w`, which change one bit and keep the rest of each tagged file's
  mode, something octal cannot do across files with different modes.
- **Every drive at a glance:** the statistics panel shows only the disk being
  browsed. A view listing every mounted drive with its size, free space and how
  full it is, like a `df` inside Xylem, would show which one is filling up on a
  machine with many drives, and Enter could log that drive. Suggested in the
  first comment on the r/rust post (2026-11-03), from someone with a home server
  of 8 drives. To decide: a view of its own or a page of `?`, and which mounts to
  leave out (`/proc`, `/sys`, `tmpfs`, snaps).

Ideas from the author (2026-12-02). Nothing here is decided or planned yet.

- **Git, aware of the project.** The list already shows the two letters of
  `git status --short` when Git is on ([the manual](docs/manual/git.md)). Still
  missing: ignored files (`!!`, from `git status --ignored`, which costs more on
  a big `target/` or `node_modules/`), a color or mark per status besides the
  letters, the status of a directory in the tree (something below it changed),
  and one key to hide everything `.gitignore` leaves out, in the tree and in the
  lists. To decide: whether the hiding asks Git (`git check-ignore`,
  `git ls-files --others --ignored`) or reads the `.gitignore` files itself
  (the `ignore` crate, not in the tree today), and what it does outside a
  repository and in repositories that are not trusted.
- **Jumping by frecency.** Bookmarks are fixed and go stale; Xylem could score
  the folders logged into most and most recently, as zoxide does, and two or
  three letters would take the pane there. This meets the zoxide appendix of
  [docs/plans/fuzzy-find.md](docs/plans/fuzzy-find.md) (`Z`, not done), which
  chose to call `zoxide` because its database is learned in the shell. To
  decide: a database of Xylem's own (with no dependency, local folders only,
  kept with the history), zoxide's, or both in one list.
- **A file basket.** A list that lasts between directories (and maybe between
  runs) where files from five or six folders are dropped while looking around,
  and then one action on the whole basket: archive, copy or move, send over
  ssh, or pass to a command as `%t`. Tagging plus Ctrl+S (Showall of the tagged
  files) already gathers files of the logged tree, but the tags live in it and
  end with it; the basket would keep files from anywhere. To decide: a
  pane, a view or a list of its own; what happens to an entry whose file is
  moved or deleted; and remote and archive entries in it.
- **Hard links and broken symbolic links in the list.** A symbolic link whose
  target is missing could show in a color of its own, and a file with more than
  one hard link could show its link count, so it is clear that deleting it
  frees no space. The info panel already shows the links of one file, and Usage
  counts hard links once. To decide: a column, a mark or a color; a key or a
  filespec condition to find broken links; and remote files (SFTP gives no
  inode or link count).
- **Shell macros.** Scripts or pipelines run with the context (the file under
  the cursor, the tagged files, the directory of the other pane) without losing
  the place in the tree. eXecute (`X`) already has `%f`, `%t` and `%d`;
  missing are the other pane's directory and files, and saved commands on keys
  or in a menu. Macros were postponed by choice before (see Features): this
  item reopens them. Security item 2 (`%` on Windows) applies here too.

Ideas from a review of the plans (2026-12-06). Nothing here is decided or
planned yet; each one needs a spec and a threat model before any code.

- **Why can I not open this.** For a file and a user, which part of the path
  bars the way: the permissions of each directory down to the file, ACLs, the
  immutable attribute, a read-only mount. What `namei -l` shows, with the
  answer worked out. Most useful over SSH and in containers. To decide: where
  it shows (the info panel or a page of its own), which user is asked about,
  and what SFTP can tell without running a command there.
- **The readers of hostile files shut in by the system.** Landlock and seccomp
  on the process or thread that reads a file for the viewer, so that a bug in
  a reader can neither write to the disk nor open the network. It makes the
  promise that looking runs nothing one that can be checked, and it would let
  SQLite and Parquet's zstd (Security, item 5) go back to Autoview before a
  Rust replacement exists. Linux only, and the larger of the two: the readers
  would have to run in a process of their own. Done for the PDF reader
  (`xy --pdf-worker`, [docs/plans/sandbox-pdf.md](docs/plans/sandbox-pdf.md)):
  Landlock and a seccomp list on Linux, `sandbox` (was `pdf_sandbox`) to turn
  it off. Done for SQLite and Parquet too (`xy --table-worker`,
  [docs/plans/table-worker.md](docs/plans/table-worker.md)), which are back in
  Autoview on Linux; for images (`xy --image-worker`) and for certificates,
  keys and executables (`xy --report-worker`,
  [docs/plans/autoview-worker.md](docs/plans/autoview-worker.md)). Left:
  Windows and macOS, and the readers still in the main process (Linux
  packages, Office documents, an EPUB as text). Mentioned in passing in
  [docs/plans/viewers.md](docs/plans/viewers.md) and
  [docs/plans/query-metadata.md](docs/plans/query-metadata.md).
