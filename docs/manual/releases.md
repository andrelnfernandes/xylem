# Release notes

The newest version first. Each section lists what is new, what changed for
someone who used the version before, and the keys that moved. The full notes
of each version are on
`https://github.com/andrelnfernandes/xylem/releases`.

## Next version

**New.**

- Pictures in more terminals. Besides Kitty's protocol (Kitty, Ghostty),
  images, PDF pages, comics and books in pages are drawn with the pixels of
  the screen in any terminal that says it has iTerm2's image protocol
  (iTerm2, WezTerm, mintty) or Sixel (Windows Terminal 1.22 and later, foot,
  xterm with `-ti vt340`). Xylem asks the terminal and goes by its answer,
  not by its name. [Images](viewer.md#images)
- `pictures` in the configuration file also takes `"kitty"`, `"iterm2"` and
  `"sixel"`, for a terminal that has one of them and does not say so.
- `blocks = "sextants"` or `"octants"` draws a picture in finer characters
  where the terminal has no graphics.
- **Alt+P** plays a video with `mpv --vo=sixel` in a terminal with Sixel.
- `xy --graphics` prints what the terminal answers for its graphics.

**Changed.**

- A picture in half blocks takes the mean of the light of its pixels, not of
  their levels: a thin line keeps its weight when the picture is made
  smaller.
- Xylem asks every terminal what it draws when it starts (before, only Kitty
  and Ghostty), and waits at most a second for the answer.
  `pictures = "blocks"` asks nothing.

## 0.12.0

**New.**

- **K** (seeK) takes the place of `W` and `P`: one box for words, found in
  the name or the text of the files, a SQL condition, with the text as the
  column `content` (`content LIKE '%invoice%'`), or a whole query. The
  results appear as you type and Enter makes them the file list. It looks in
  the folder and its subfolders, and Tab changes that (this folder, the list,
  the tagged files with Ctrl+K, or the whole disk, read from its top without
  logging it). It reads the text by itself, asking only above 2 GiB, over
  SSH and on the whole disk, and when it finds nothing it says why: the part
  of the condition no file meets, the extensions there are, the files not
  read, the hidden files and the filespec. [seeK](sql.md)
- A catalog of the disk (F in the indexes, Alt+N in seeK): the name, size,
  dates, mode and owner of every file, kept in the cache. seeK on the whole disk decides the
  files of the catalog first, with results in seconds, then walks the disk to
  bring the answer up to date. [A catalog of the disk](sql.md#a-catalog-of-the-disk)
- Alt+N moved into the seeK box, where it opens the indexes: one line for
  each index of words and each catalog, with its size or files and its date.
  W indexes the folder the box started at, F catalogs its disk, F2 picks
  another folder, Enter updates a line and Del deletes it, after asking. The
  footer writes out what W and F act on. The index of words walks the branch
  on the disk, logged or not. In the tree and the file window, Alt+N says
  where it went. [An index](sql.md#an-index)
- A whole query (`SELECT` in seeK) runs on the place Tab chose: this folder,
  folder and subfolders, and the whole disk are read from the disk when Enter
  runs it, without logging them, as well as the list and its tagged files.
  `SELECT ext, count(*) FROM files GROUP BY ext` over a disk of 1.8 million
  files took about half a minute. [A whole query](sql.md#a-whole-query-select)
- ↑ in seeK, on the first result, opens the searches of before as a list,
  as in the boxes of Copy, Move and Log. [Keys in the box](sql.md#keys-in-the-box)
- Typing in seeK no longer waits for an index of a whole disk: the index is
  looked up in the background, and only for the files under the branch
  searched. [An index](sql.md#an-index)
- The seeK box gives each thing a row of its own: **Where** shows the five
  places side by side, with F2 for another folder; **Text** says who answers
  for the text (● the index for every file, ◐ for some, with where most of
  the others are, ○ no index, with Alt+W to make one); the line typed starts
  with how it is read (`Words ▸`, `SQL ▸`, `SELECT ▸`), with the reading in
  plain words under it, and the keys stay the same. [The box](sql.md#the-box)
- **Ctrl+F** in seeK opens a form (words, name, text, type, size, date, and
  any condition) that writes the condition of the box as you fill it in, and
  goes back to its fields from what is typed. [The form](sql.md#the-form-ctrlf)
- What seeK found says so in the file list: the title starts with `seeK:`,
  what was typed and where it looked, a column gives the folder of each file,
  **Esc** goes back to the folder, and **K** opens the same search, as if
  selected. [The box](sql.md#the-box)
- **P** plays an audio file or a video inside Xylem's frame, with mpv or
  the player `[players]` names for the file, run without a shell: a song with
  `--no-video`, a video in colored half blocks (`--vo=tct`). **Alt+P** plays
  a video with the whole terminal, in pictures where the terminal draws them
  with Kitty's protocol. In the viewer an audio file or a video opens as a
  page of its tags, length, picture size and size, where `P` plays it.
  **Ctrl+P** plays the tagged songs and videos one after the other.
  [Playing audio and video](files.md#playing-audio-and-video)
- Conditions and queries have the columns `created`, `owner` and
  `group_name`, asked of the disk only when they are used. On Windows the
  owner and the group come from the file's security descriptor, in seeK, in
  a query and in the owner display mode (Alt+F).
  [A SQL condition](sql.md#a-sql-condition)
- Conditions and queries read what files say of themselves: `title`,
  `author` and `pages` of PDF, Office, EPUB, MOBI, FB2 and comics; `width`
  and `height` of pictures and videos; `camera` and `taken` from the EXIF of
  photos; `artist`, `album`, `year` and `duration` of MP3, FLAC, Ogg and
  M4A. Only the files of the right kind are opened, and only when the
  condition needs it. [What files say of themselves](sql.md#what-files-say-of-themselves)
- seeK takes a whole query, run by SQLite over the list:
  `SELECT ext, sum(size) FROM files GROUP BY ext`. The result opens as a
  table, where `s` sorts by the column of the cursor, Ctrl+T tags its files
  in the tree and Ctrl+S keeps the query under a title. A query has the top
  folder (`top`), the type, the owner and the group of each file, looks
  inside the files with `contains()`, `words()`, `lines()` and `sha256()`
  (inside an archive and over SSH too, where it asks first), and joins the
  list with a table kept in a file: `file('owners.csv')`. Alt+V, `Q` lists 14
  ready-made queries and up to 20 of your own.
  [A whole query](sql.md#a-whole-query-select)
- A condition of seeK, of the table filter and of the Batch takes a regular
  expression: `name REGEXP '^log-[0-9]{4}'`. So does the search of the
  viewer, where F4 at the prompt goes through text, regex and hex.
  [SQL](sql.md#a-sql-condition), [Searching](viewer.md#searching)
- `xy --view FILE` shows a file in the viewer and goes back to the shell, as
  a pager: with no frame, so the mouse of the terminal selects text; from the
  standard input (`cmd | xy --view -`); starting at a line or at a text
  (`+120`, `+/error`); several files with `N` and `P`; `-s` and `-tN`; the
  colors of `git log --color` and the bold of a `man` page; Ctrl+Z. With the
  output in a pipe or in a file it copies the bytes, as `cat` does. A table
  that comes through the pipe (CSV, TSV, JSON Lines, SQLite, Parquet, XLSX,
  ODS) opens as a table. `-F` writes a text that fits the screen and ends, as
  `less -F` does. In a text, `2`, `4` and `8` set the tab stop and `0` takes
  it back, with V as well.
  [One file in the viewer](cli.md#one-file-in-the-viewer)
- In the tree, Alt+G grafts a branch to another folder: one rename on the
  same disk; to another disk it copies the branch, checks every file and
  only then deletes the original. [Graft](tree.md#graft)
- Copy and Move say how fast they go and how long is left
  (`12.0 MiB/s  1:25 left`). [How long is left](copy-move.md#how-long-is-left)
- In Kitty and Ghostty, an EPUB opens in pages set as a printed book is: in
  the book's own fonts and style sheets, justified, with its figures, tables
  and lists, two pages side by side on a wide screen. `T` goes to the text
  and back, and `Y` changes the font of the text (`book_fonts`). Letters
  that neither the book's fonts nor Noto Serif have (Devanagari, Arabic,
  Chinese, Japanese...) take a font of the system, found with `fc-match`.
  [A book in pages](viewer.md#a-book-in-pages)
- Mobipocket books (`.mobi`, `.azw`, `.prc`) open as a book, in the text and
  in pages. [Mobipocket](viewer.md#mobipocket)
- In a rendered Markdown file, V follows links to a heading of the file
  (`#install`) and to another Markdown file beside it (`setup.md#install`):
  Tab and Shift+Tab choose one, Enter or a click follows it, and Backspace
  or a click on `Backspace` in the footer goes back. A link with a scheme,
  an absolute path, or a path out of the folder of the first file opened is
  never followed. [Rendered Markdown](viewer.md#rendered-markdown)
- `H` on a file checks it against a hash pasted or found in a checksum file
  beside it (SHA-256, SHA-512, SHA-384, SHA-224, SHA-1); with neither, it
  shows the SHA-256 and copies it. [Checking a hash](files.md#checking-a-hash)
- Alt+Y copies the path in other forms: the name, the folder, from the
  current folder, in quotes for a shell, as a `file://` address.
  [The clipboard](files.md#the-clipboard)
- In hex, `I` turns on a data inspector: what the bytes at a cursor are as
  integers, floats and dates, in both byte orders. In a binary file, `H`
  after the dump shows the runs of text among its bytes, with their offsets,
  as `strings` does. [The data inspector](viewer.md#the-data-inspector),
  [The text inside a binary file](viewer.md#the-text-inside-a-binary-file)
- `g` in the viewer takes a part of the file as well as a line or an offset:
  `40%` goes 40% of the way in, in a text, a tree, hex, the dump and the runs
  of text, as it already did in a book. [The viewer](viewer.md)
- Info (Alt+I) counts the lines, words and characters of a text file and
  lists the extended attributes of a file, and a `.torrent` opens as a report
  of what it would download. [Information](info.md), [Torrents](viewer.md#torrents)
- **Permissions** (`A`) takes the symbolic modes of `chmod` (`u+x,go-w`,
  `a+rX`) besides the octal ones, on a remote machine too.
  [Permissions](attributes.md#permissions-a)
- Tab in the rename of one file or directory changes the case of the name:
  lower, UPPER, Title, on the part the cursor is in: the name, or after the
  dot the extension. [Rename](rename.md)
- `xy --chooser-file FILE` lets another program ask you for files: an
  editor, a script, or the "open file" dialog of graphical programs, through
  xdg-desktop-portal-termfilechooser and the script the packages install
  for it, `xylem-wrapper.sh`. Enter writes the tagged files, or the one
  under the cursor, one path per line; `--chooser-nul`, `--chooser-one` and
  `--chooser-dir` give NUL after each path, one file, a folder.
  [Choosing files for another program](cli.md#choosing-files-for-another-program),
  [Pick files for an editor, a script or a dialog](howto-chooser.md)
- `xy FILE` opens the file's folder with the cursor on it, and the menu
  entry offers Xylem in a file manager's "Open with" for a folder.
  [What to open](cli.md#what-to-open)
- On Windows, `explorer-menu.ps1`, in the zip, adds **Open with Xylem** to
  the right-click menu of Explorer, for folders, drives and files.
  [The Explorer menu](windows.md#the-explorer-menu)
- Three themes: `tropical` (many warm colors on a deep teal), `forest`
  (shades of green) and `ocean` (shades of blue from midnight to azure, none
  of them XTree's). [Configuration](configuration.md)
- On Windows, holding Ctrl or Alt shows the CTRL or ALT menu, in Windows
  Terminal and in the classic console, as in kitty and Ghostty.
  [The menus](menus.md)
- Create archive (F5) onto a file that exists asks whether to add to it or
  replace it. Add writes a new archive with the new files and the old
  entries copied as they are, without decompressing them; the old file
  stays until the new archive is checked.
  [Adding to an archive](archives.md#adding-to-an-archive)
- F4 in Create archive (F5) moves the files into the archive: once it has
  been read back and checked, the originals are deleted (to the trash with
  the option on), except those that changed since they were read.
  [Moving files into an archive](archives.md#moving-files-into-an-archive-f4)
- Alt+F5 opens a file whose name says no archive by its first bytes: an
  `.xlsx`, `.docx`, `.odt`, `.epub`, `.cbz` or `.whl` is a ZIP, and a renamed
  7z or plain TAR opens too. Enter still shows a spreadsheet as a table.
  [Opening an archive](archives.md#opening-an-archive-altf5)
- Inside an archive (Alt+F5), `E`, `Ctrl+E` and `Alt+E` extract the file,
  the tagged files, and the tagged files with their paths, as in XTreeGold
  and ZTreeWin. [Archives](archives.md)

**Safer.**

- Images, certificates, executables and every table (spreadsheets, SQLite,
  Parquet) are read by a process apart, as PDFs already were; on Linux it
  shuts itself in with Landlock and seccomp before it reads the file.
  Autoview shows SQLite, Parquet, `.ods` and `.xls` only where that process
  is shut in. [Security](security.md)
- A SQLite database opened in the viewer is read only: no `ATTACH`, no
  writing, no extension. The release is built with overflow checks, and the
  readers are fuzzed twice a week.

**Changed.**

- `W` (Where), `Ctrl+W`, `P` (Phrase) and `Ctrl+P` are gone: seeK (`K`,
  `Ctrl+K`) does what they did. A configuration that binds `where` or
  `search_box` gets seeK. [seeK](sql.md)
- seeK reads UTF-16 text files, such as those Notepad saves, in place of
  leaving them out as binary, and the word index (Alt+N) gets their words: an
  index made before is made again at the next Alt+N. The Ctrl+S prompt says
  that it untags the rest. [Ctrl+S or seeK?](search.md)
- On an rclone mount or an SMB share, F3, going to a path, `V`, Autoview and
  Prune no longer stop the keys while the network answers.
  [What is different there](cloud.md#what-is-different-there)
- Enter on a directory of the tree that is not logged logs it and goes to
  its files; it used to go to a window that said `Not logged`.
  [Moving around](tree.md#moving-around)
- A Norton Guide opens one entry at a time, in its colors, in place of one
  long document. [Norton Guides](viewer.md#norton-guides)
- In a binary file, `H` takes one press more to come back to the view the
  file opened in, since the runs of text come after the dump.
- `E` on a binary file opens a hex editor only after you turn it on:
  `edit_binary` now comes `false`, since a hex editor writes over the bytes
  with no way back. Key `I` on page 1 of F12 brings it back, and a
  configuration already saved keeps what it had. [Edit](execute.md)
- The option `pdf_sandbox` is now `sandbox`, since it shuts in every such
  process; the old name is still read. [Configuration](configuration.md)
- The menu entry (`xylem.desktop`) declares folders, so a desktop may offer
  Xylem to open a folder, or make it the default; `xdg-mime default` sets
  another one back.
- The Treespec (`\` or `/`) opens empty, so what you type is not added to a
  path you did not ask for: it goes from the current directory, F2 puts the
  current path in the line and ↑ the earlier ones. Backspace on an empty line
  or right after a `/` goes up a folder. [Treespec](treespec.md)
- The Filespec (`F`) opens empty too, so typing `*.txt` no longer gives
  `**.txt`; F2 brings the current one. [Filespec](filespec.md)
- Prompts that got in the way: New date offers the clock's date and time,
  which typing replaces and Backspace clears; Rename puts the cursor before
  the extension; Trash in the delete question goes to the trash at once;
  Tab completes the folder in Copy, Move and Log, and F2 starts the tree on
  the folder typed; Create archive (F5) opens empty, with F2 for the name
  offered; V on a link to a folder goes to the folder.
- Create archive (F5) reads the new archive back before giving it its name,
  and keeps it only if each entry has the name, size, SHA-256 and link target
  that went in. A file that grew while it went into a TAR made the archive
  unreadable; now exactly the size in its header goes in, and the message
  says which files changed while being read. A FIFO in a ZIP no longer waits
  forever. [Creating an archive](archives.md#creating-an-archive-f5--ctrlf5)
- On Windows, the built-in terminal (Alt+X) and an editor in Xylem's frame
  showed nothing: ConPTY asks where the cursor is before it writes, and now
  gets an answer. Oops on Windows restores from the Recycle Bin (it did not
  find the file when Explorer hides extensions, as it does by default).
- A name with an emoji or with Chinese, Japanese or Korean letters pushed
  the size, date and attributes of its line one column to the right. In a
  table (CSV, spreadsheets, SQLite, the result of a query) and in seeK's
  list, such a name pushed the bars between the columns to the right.
- In the classic Windows console, whose font has no eighths of a block, the
  bars go by halves instead of showing a box. In a Batch file (`.bat`), a
  `%` from a file name is written `%%`, so `cmd` does not expand it.
- On Windows, the trash question warns when a path has 260 characters or
  more: the Recycle Bin keeps such an item but cannot put it back, and
  Explorer does not say so. [Delete](delete.md)
- A folder opened on a path of 260 characters or more showed `\\?\` before
  it.
- On Windows, `A` did not change the attributes of a file whose path has
  260 characters or more, and such a file could not be deleted when it was
  read-only.
- With `sort` set in the configuration, Xylem starts with the cursor on the
  first file of that order.
- An EPUB with more than 10,000 files inside opens; the limit is now
  100,000, and past it the viewer says so.
- A start removes from the cache the temporary folders of runs that ended
  without removing theirs (not on Windows).
- Esc did not stop a log (`*` in the tree), though the footer says
  `Esc cancel`, and what was typed in a box showed only when the work ended.
  Every Unix terminal had it.

Thanks to zoomosis, who asked for the pager and for five of these changes,
found and fixed its hang on macOS, made the PDF reader build on FreeBSD, and
wrote the parts (`40%`) of `g` in the viewer.

## 0.11.0

**New.**

- `V` on a PNG, JPEG, GIF, WebP or BMP image shows the picture. In Kitty and
  Ghostty the terminal draws it with every pixel (compressed for Kitty, and
  for Ghostty from 1.4.0); elsewhere, in half blocks. `+` and `-` zoom, the
  arrows move over it, and a drag with the mouse shows that part alone.
  Autoview shows pictures too (up to 8 million pixels and 16 MiB), and Space
  walks the tagged images. **Pictures in the viewer** (F12, `pictures`) set to
  `blocks` never asks the terminal and always uses half blocks.
  [The viewer](viewer.md#images)
- Ebooks show their pictures, in Kitty and Ghostty: the small images of an
  EPUB or a FictionBook inside their lines, a formula in the color of the
  text, the others as figures between the paragraphs. `A` opens the picture
  on the page, and `]` `[` walk the pictures of the book. **Pictures inside
  the lines and between the paragraphs** (F12, `reader_pictures`) turns them
  off.
  [The images of a book](viewer.md#the-images-of-a-book)
- Comics (`.cbz`, `.cb7`, `.cbt`, solid or not, and `.cbr` through a program
  you name, such as 7-Zip) are read as a comic is: a page at a time or two
  side by side as the printed one lies open, `W` as wide as the screen, `]`
  `[` panel by panel (found by the gutters), a part picked with the mouse, a
  grid of 2, 4, 6 or 8 parts for pages with no panels found, and Space
  following the panels once you read them. `M` reads a manga from right to
  left, as its `ComicInfo.xml` may say; `R` remembers the page, `I` shows the
  report, and Autoview shows the cover. [Comics](viewer.md#comics)
- PDFs are read in the viewer, in Rust (hayro), with no C library: the pages
  as a comic's, turned (`>` `<`), without their margins (`X`), at night
  (`N`), two side by side as the PDF asks; the contents (Tab, `]` `[`), the
  labels of the pages in `g`, links to its pages followed with a click and
  never to an address; `/` through all its text, the match marked on the
  page, and `T` the text alone; passwords; `R`; a report (`I`) with what the
  PDF could do and Xylem never does (JavaScript, programs, files inside,
  forms); the first page in Autoview. Without the terminal's graphics, a PDF
  opens on its text. [PDF](viewer.md#pdf)
- The PDF is read by a process apart with 2 GiB of memory and 10 seconds a
  page, and on Linux it shuts itself in before it reads a byte of the file:
  Landlock takes away every right on files, and seccomp lets through only
  the calls the reader makes. `pdf_sandbox = false` in the file turns it off.
  [PDF](viewer.md#what-is-read-and-the-limits)
- In the tree of a JSON, YAML or TOML file, `c` copies the value of the node
  under the cursor (an object or a list as JSON), as `k` copies its path, and
  a long text whole. A search finds a row as the screen shows it, such as
  `voted: false`. [JSON, YAML and TOML](viewer.md#json-yaml-and-toml)

- On Arch Linux, the AUR has `xylem-bin`, the static binary of the release,
  maintained by Amir Husayn Panahifar since 0.8.0: `yay -S xylem-bin`. Thanks to
  him. [Install](start.md)

**Changed.**

- `H` in the viewer goes to hex from any other view; in hex it goes on to the
  dump, and in the dump back to the view the file opened in. The menu line
  names the other views of the file, each with its key. [The viewer](viewer.md)
- Space on a picture no longer opens the search prompt: a picture has
  nothing to search. Among the tagged files (Ctrl+V), Space and `+` go to the
  next file and `-` to the one before.

## 0.10.0

**New.**

- `E` edits a file on a remote machine (SSH or `docker://`): Xylem downloads a
  copy, opens your editor, and when it closes rewrites the file on the server
  itself (owner, mode, SELinux label and hard links kept), then reads it back to
  check. Files up to 1 MiB. If the file changed on the server meanwhile, it asks
  before overwriting; if the send fails, the copy is kept and `E` offers to send
  it again. `O` on a remote machine now says it opened a copy and that changes
  stay here. [Remote machines](remote.md#editing-a-file-on-the-remote-machine),
  [how to](howto-ssh-edit.md)
- `X` in a remote window (ssh or `docker://`) runs the line on that machine,
  in the window's folder, with `%f`, `%t` and `%d` as the machine's paths.
  When it ends, the windows on that machine read their folders again.
  [Remote machines](remote.md#running-a-command-on-the-remote-machine)
- `J` compares the contents of two files side by side, with what changed
  highlighted inside each line: the two tagged files, the file and the one of
  the same name in the other window, or the one you type (F2 opens a picker).
  `}` and `{` go from one difference to the next, and `S`, `Tab`, `O`, `W` and
  the search keys work as in the viewer. Binary files are compared byte by
  byte. Everything is bounded: the size the viewer reads, 3 seconds for the
  diff, 1,000,000 lines per side. [JFC](jfc.md)
- Linux packages (`.deb`, `.rpm` and Arch `.pkg.tar.*`) open in the viewer as
  a report: what they warn about, their install scripts, the files with mode
  and owner, and what was and was not read. Nothing is installed, extracted or
  run. The Scan (Alt+V) has a new category, Packages, for those with install
  scripts or strong warnings. [The viewer](viewer.md#linux-packages)
- `D` in the viewer shows the file as a dump: 64 bytes a row, each one a
  character, after its offset. `O` picks the codepage (CP437, CP850, 1252,
  1251, KOI8-R), search and `g` go by byte, and `H` and `D` keep the place
  when switching with hex. Thanks to zoomosis. [The viewer](viewer.md)
- Xylem says when it runs as root (`ROOT`; `ADMIN` on Windows, as
  Administrator) or inside an SSH session (`SSH machine`): badges at the left
  end of the header, red window borders as root, and the root badge on the
  questions that change files on this machine. [The screen](screen.md)
- The Filespec takes regular expressions between slashes, mixed with globs,
  dates and sizes: `/^report-\d{4}/`, `/\.jpe?g$/i`. [Filespec](filespec.md)
- The batch Rename (Ctrl+R) takes regular expressions with the `r` flag:
  `s/(\d+)-(\w+)/$2-$1/r`, with `${name}` groups and `\U`, `\L`, `\u`, `\l`
  for case. Without `r`, `s/from/to/` stays literal. Two files that would end
  with the same name are named in the message. [Rename](rename.md)
- Ctrl+S looks for each term in UTF-8, UTF-16 and Windows-1252 at once (F4:
  text+Unicode, text, hex), and takes `AND`, `OR`, `NOT`, parentheses, quotes
  and `x'4D5A'`, as W's `contains()`: `invoice AND NOT draft`.
  [Search](search.md)

**Changed.**

- The Git diff in the viewer moved from `D` to Ctrl+D, since `D` is now the
  dump. [Git](git.md)
- F4 shows the Ctrl and Alt menus, as in ZTreeWin, and the footer says so; F9
  still does the same, until it gets a command of its own. Thanks to zoomosis,
  who pointed it out. [The menus](menus.md)

**Fixed.**

- On macOS, O opens a file with `open` when no `opener` is set. It used to
  call `xdg-open`, which macOS does not have, and nothing happened. Thanks to
  zoomosis, who tested Xylem on a Mac. [The file window](files.md)
- On macOS and FreeBSD, the statistics (`?`) show the system, kernel, CPU,
  uptime, load and memory, read from `sysctl`; they showed little more than
  the thread count. [Information](info.md)
- Showall (and Branch) of a tree with millions of files froze the screen for
  seconds while it sorted the list: about 5 s with 2,000,000 files. It now
  takes well under a second (0.66 s on the same machine), in every sort order,
  and the order of the files is the same as before.
- The library that reads spreadsheets (calamine 0.39) is updated for an
  advisory: a crafted `.xls`, `.xlsb` or `.ods` could crash Xylem or make it
  take memory without limit
  ([RUSTSEC-2026-0628](https://rustsec.org/advisories/RUSTSEC-2026-0628)).

## 0.9.0

**New.**

- Norton Guides (`.ng`), the help files of DOS and Clipper, open in the
  viewer as a document: the menus, then each entry numbered (`§12`), with
  its links and its see-also pointing to those numbers. Tab chooses a link,
  Enter or a click follows it, Backspace goes back. [The viewer](viewer.md)
- Fuzzy find (`|`): type pieces of a name (`cfgxy` finds `config/xylem`)
  and the cursor goes to the best folder, in the tree, or file of the list,
  in the file window. The results show as you type, the best first, even in
  a tree of millions of folders. Ctrl+T tags the chosen result and Alt+T the
  list. [Fuzzy find](fuzzy.md)
- [Finding files and folders](finding.md): a page that says which search
  answers which question.
- Ebooks: EPUB and FictionBook (`.fb2`, `.fb2.zip`) open as a book to
  read, in a column with the paragraphs of a printed book: a title page,
  Space for the next page, `]` `[` for chapters, Tab for the contents, Enter
  for the notes called on the page, `g 40%` for a part of the book, and how
  long is left of the chapter and of the book. `I` shows the report on the
  file: what the book says of itself, and whether it carries scripts, things
  fetched from outside or DRM. [The viewer](viewer.md#ebooks)
- `R` in a book remembers where you stopped, and the book opens there next
  time. If you turn it on (page 5 of F12), Xylem also keeps the time you
  spent reading each book remembered, your sessions and your reading speed,
  only on your computer. [Reading time](configuration.md#reading-time)
- F1 opens the help at the section of what you are doing: in the Batch of
  the viewer (Ctrl+B), at "Batch in the viewer", not at the top of the page.
  Links to a section of a page of the help now lead to it.
- Xylem can tell that a new version is out. The first time it starts, it
  asks whether it may look once a day; with a yes, it fetches only the
  number of the latest version from the website, and the top line says when
  a newer one is out. Nothing is downloaded or installed. [New
  versions](configuration.md#new-versions)
- Views (Alt+V): other ways to look at the list. The Scan (`S`) points
  at what in a folder deserves a look before you open it: names
  with hidden characters or a double extension (`fatura.pdf.exe`), setuid
  files and what anyone can write, links that leave the folder or point to
  nothing, and, read with the viewer's own readers and limits, executables
  without PIE or NX or packed, Office documents with macros or a remote
  template, patches that climb out with `..`. Enter on a category brings
  its files back to the list, for Ctrl+T and the rest. The Timeline (`T`)
  shows the files of the list in a histogram by date, by hours, days, weeks,
  months or years; Enter on a bar, or a range, keeps only its files, as a
  `W` condition. The Table (`L`) opens the list in the table viewer, a file
  per row with the columns of `W`, even a list of millions of files; `s`
  sorts it by a column, and `W` there takes its SQL filter back to the list. [Views](views.md)

**Changed.**

- `O` in the viewer goes through two more encodings, Windows-1251 and
  KOI8-R (Cyrillic), before UTF-16.
- The Type display (Alt+F) says `EPUB ebook (ZIP)`, `FB2 ebook` and
  `FB2 ebook (ZIP)`.

**Fixed.**

- With Git on, a big repository on a slow file system (`/mnt/c` from WSL,
  a network share) froze the screen while `git status` ran, for minutes.
  The status is now read in the background, and a slow repository is read
  again less often. [Git](git.md)
- The library Xylem uses for system calls (rustix 1.1.6) is updated for
  an advisory about extended attributes
  ([RUSTSEC-2026-0486](https://rustsec.org/advisories/RUSTSEC-2026-0486)).

## 0.8.0

**Changed: some Alt keys.** Alt no longer repeats Ctrl. It is the other
version of a command.

| Key | Up to 0.7 | From 0.8 |
|---|---|---|
| Alt+A | Attributes of the tagged files | nothing (Ctrl+A) |
| Alt+D | delete the tagged files | Duplicates (Ctrl+D deletes them) |
| Alt+R | rename the tagged files | Release the branch, as `-` (Ctrl+R renames them) |
| Alt+T | tag everything | nothing (Ctrl+T) |
| Alt+U | untag everything | Usage (Ctrl+U untags) |
| Alt+W | Usage | nothing (Alt+U) |
| Alt+Y | Duplicates | nothing (Alt+D) |

To keep the old keys, add them to `config.toml`, one or all of them:

```toml
[keys.any]
"alt+a" = "attributes_tagged"
"alt+d" = "delete_tagged"
"alt+r" = "rename_tagged"
"alt+t" = "tag_all"
"alt+u" = "untag_all"
"alt+w" = "usage"
"alt+y" = "duplicates"
```

**Changed: the footer.** Every command is in a menu, and the footer has
three lines, or two on a screen wide enough to fit each menu on one line. On
a narrow screen the words are shortened before any entry is dropped. Inside
an archive and on a remote machine the menus list only what runs there.
[The menus](menus.md)

**Changed: prompts.** ↑ opens the history of a prompt as a list; ↓ no longer
steps through the entries. `B` in a Branch or Showall goes back to the
directory's own list. The small file window takes a quarter of the screen's
height.

**New.**

- `W` keeps in the list the files that meet a SQL condition, Ctrl+W among
  the tagged files. `contains('text')` reads the files, and `words('text')`
  uses an index built with Alt+N. [A SQL condition](sql.md#a-sql-condition)
- `P` opens a search box that lists files by the words typed.
  [The search box](sql.md)
- CSV, TSV, JSON Lines, DBF and SQLite tables have no limit of rows in the
  viewer. Spreadsheets keep the limit of 50,000 rows. [Tables](tables.md)
- In a table, Enter shows the record as a form, and `c` copies it; `c` also
  copies the structure shown by `i`. [Tables](tables.md)
- A text over 16 MiB is read through a window, with no size limit.
  [Big files](viewer.md#big-files)
- New viewers: JSON, YAML and TOML as a tree that folds; logs with the colors
  of their levels, and follow; patches with an index of files and hunks and
  what to check; Jupyter notebooks; Office documents, with their macros,
  remote templates and hidden text; executables (ELF, PE, Mach-O) and
  certificates and keys as reports. [The viewer](viewer.md)
- It builds on macOS (not tested on a Mac yet).
- Alt+L makes the directory under the cursor the root of the tree.
- In Treespec, Ctrl+← takes the last folder off the path and Ctrl+→ brings
  it back.
- `clock_seconds` shows seconds in the header's clock.
- The mouse, off by default (F12, page 2, R): the wheel, clicks and double
  clicks on the tree, the lists and the footer's keys, tagging with the middle
  button, a menu on the right button (also the Menu key and Shift+F10), and
  the mouse passed to the programs of the built-in terminal and the framed
  editor.
  [The mouse](mouse.md)
- This manual: the pages on the screen, the menus, the commands of each
  menu, the vocabulary and the how-to pages.

## 0.7.0

**Changed: logging.** A directory is read only when you ask. Moving the
cursor over one that is not logged shows `Not logged`; `+` or → logs it.
Before, passing over a directory read it. [The tree window](tree.md)

**Changed: prompts.** Log, and Copy and Move without a split screen, open
empty. ↑ lists the places used before.

**New.**

- Remote machines are no longer read-only: Copy to them, Move, Rename,
  Makedir, Delete, Prune, Attributes, New date and Duplicates work there.
  [Remote machines](remote.md)
- `docker://container/path` opens a container through `docker exec`.
- Bookmarks can have names, and a bookmark on a remote machine keeps the
  address that opens it. F11 in the Log, Copy and Move prompts brings a
  bookmark into the prompt. [Bookmarks](bookmarks.md)
- Folders mounted by rclone and network shares are read in the background;
  the tree shows at once. [Cloud storage](cloud.md)
- The Usage view tags, deletes, prunes and views from inside it.
- The start screen, the name and version in the header, file names colored
  by type and rounded borders. [Configuration](configuration.md)

## 0.6.1

Updates the spreadsheet reader (calamine 0.38) for the advisory
RUSTSEC-2026-0436.

## 0.6.0

**New.**

- The viewer shows spreadsheets, CSV, JSON Lines, DBF, SQLite and Parquet as
  tables, with a SQL filter. A SQLite database also takes a whole read-only
  query. [The viewer](viewer.md)
- Ctrl+B in the viewer writes a file from the records of a table or the
  lines of a text: JSON, CSV, XML, HTML, a template, or a SQLite table.
  [Batch](execute.md)
- Duplicates finds equal files and folders, on local disks and through the
  hashes rclone reports. The key was Alt+Y; it is Alt+D from 0.8.
  [Duplicates](duplicates.md)
- Markdown files open rendered in the viewer. `T` shows the source.
- The viewer filters lines with a regular expression (`&`).
  [Filtering lines](filter.md)
- `*` on a folder mounted by rclone asks for the whole branch in one request.
- Looking at a Git repository runs nothing the repository names, unless its
  folder is in `git_trusted`. [Git](git.md)

## 0.5.0

**Changed.** `-` in the tree releases the branch from memory; ← still only
closes it. `E` opens the editor inside Xylem's frame.

**New.**

- The security measures for hostile files: limits on decompression, checks
  on extracted paths, control characters kept from the terminal.
  [Security](security.md)
- The viewer wraps lines (`W`), numbers them (`#`), jumps to a line (`g`),
  shows `.gz`, `.xz`, `.zst` and `.bz2` files decompressed, and recognizes
  CP437, CP850, Windows-1252 and UTF-16.
- The help in six languages; `L` in the help switches.
- Ctrl+S in the tree lists only the tagged files of everything logged.
- Graph in the Git menu.
- Icons with Nerd Fonts, off by default.
- `.deb` and `.rpm` packages.

## 0.4.0

**New.**

- The Usage view: the folders and files of a branch by the space they take.
  The key was Alt+W; it is Alt+U from 0.8. [Disk usage](usage.md)
- Alt+K Percent shows each directory's share of the one above it.
- Remote machines over SSH, read-only in this version.
  [Remote machines](remote.md)
- Google Drive, S3 and other storage through rclone. [Cloud storage](cloud.md)
- The themes slate, graphite, daylight and vivid.
- `[editors]` in `config.toml` chooses the editor by file name, and `E`
  refuses binary files that have none.
- `xy --man` shows the manual page.

## 0.3.0 and before

- 0.3.0: the help on F1 and the man page; 7z, tar.xz, tar.bz2 and tar.zst
  archives; the owner and type display modes (Alt+F); both files shown in a
  copy conflict.
- 0.2.0: the program was renamed from xt to Xylem, and the command to `xy`.
  Delete to the trash and Oops, batch rename with a mask, and the clipboard.
- 0.1.0: the first version, as xt.
