# The file window

The file window lists the files of the directory under the tree cursor, or of
a whole branch (`B`) or of everything logged (`S`). **Enter** goes back to the
tree, **Esc** too (at the directory of the selected file).

## Moving around

| Key | What it does |
|---|---|
| ↑ ↓ PgUp PgDn Home End | move the cursor |
| ← → | page up and down (in the column modes: previous and next file) |
| Backspace | show the files of the parent directory |
| Shift+letter, 0–9 | next file starting with it |
| Space | down one line |

## Display modes (Alt+F)

Alt+F cycles between **names in several columns**,
**names and sizes in columns**, **details** (one column with size, date and
permissions, the default) and **long names** (one column, full names only).

Before long names come two more modes:

- **owner**: size, `user:group` and permissions (on Windows, the owner and
  the primary group of the file; not shown inside archives);
- **type**: what each file is, in the spirit of the `file` command ("PNG
  image, 800 x 600", "ELF 64-bit executable", "python3 script", "Rust, UTF-8
  text"...), from the first bytes of the visible files.

In the column modes, files run from left to right, ← → move one file and ↑ ↓
one row; names longer than 20 characters are cut off with `…`. The initial mode
is `file_display` in the [configuration](configuration.md).

## Autoview (F7)

Splits the screen between the list and the contents of the selected file,
which follows the cursor. The file window's keys keep working (`T` tags, for
example); Shift+↑ ↓ PgUp PgDn Home End scroll the contents; `W` toggles soft
wrap, `#` toggles line numbers; F7, Esc or Enter leave. It shows the first
1 MiB of each file (`V` shows up to 16 MiB).

## Opening files

- `V`: the [viewer](viewer.md) (text or hex, with search).
- `E`: the editor ([Edit](execute.md)).
- `O`: the system's default program (`xdg-open`, `open` on macOS: images in
  the image viewer, PDFs in the PDF reader...), in the background. Ctrl+O
  opens all the tagged files. Inside an archive, the entry is first extracted
  to a temporary folder, deleted when Xylem exits. Another program can be set
  in `opener`.
- `P`: play an audio file or a video inside Xylem's frame; Alt+P, a video
  with the whole terminal ([Playing audio and video](#playing-audio-and-video)).
- Alt+F5: open an [archive](archives.md) as a directory.

## Playing audio and video

Xylem has no player of its own. `P` gives the file to one, which runs inside
Xylem's frame as an editor does: its screen in the middle, its keys, and back
to the list or the viewer when it ends.

- An audio file (`.mp3`, `.flac`, `.ogg`, `.opus`, `.m4a`, `.wav`, `.wma`,
  `.aac`, `.ape`, `.wv`, `.aiff`, `.mka`) goes to `mpv --no-video` when mpv
  is installed. With mpv, Space pauses, ← and → go back and on, `9` and `0`
  set the volume, and `q` returns to Xylem.
- A video (`.mp4`, `.m4v`, `.mkv`, `.webm`, `.mov`, `.avi`, `.wmv`, `.flv`,
  `.mpg`, `.mpeg`, `.ts`, `.ogv`, `.3gp`) goes to mpv with `--vo=tct`: the
  picture drawn in the frame with colored half blocks, two pixels a cell,
  enough to see what a video is. mpv's status line is off
  (`--really-quiet`), since it would be written over the picture; the
  picture shows the time when you seek or pause.
- **Alt+P** plays a video with the whole terminal: Xylem leaves the screen to
  mpv and comes back when it ends. In a terminal that draws pictures with
  Kitty's protocol (Kitty, Ghostty, WezTerm, with `pictures` on), mpv draws
  the real picture (`--vo=kitty`); in the others, the half blocks, bigger.
  Alt+P always uses mpv.
- **Ctrl+P** plays the tagged audio files and videos one after the other,
  in the order of the list, with mpv in the frame: with no picture when all
  are songs, in half blocks when one is a video. `<` and `>` go to the
  previous and the next file. The other tagged files are left out, and the
  message says how many. Ctrl+P always uses mpv, and takes up to 256 KB of
  paths at a time (30 000 bytes on Windows, whose command line is shorter).
- `[players]` in the [configuration file](configuration.md) gives other
  files, or the same ones, another player for `P`: name patterns and a
  command, the first match winning, as in `[editors]`. The file is added at
  the end.

  ```toml
  [players]
  "*.mid *.midi" = "timidity"
  "*.mp3" = "mpg123 -C"
  ```

- Without mpv and without a pattern, `P` says so; `O` opens the file in the
  system's program.
- Only files on this machine's disk play: inside an archive or over SSH,
  Copy first.
- The command runs without a shell, and the file is given by its whole path,
  so a name that starts with `-` is not read as an option. mpv also gets
  `--ytdl=no` and `--load-unsafe-playlists=no` after the options of the
  command, and `--` before the file: a playlist or a name that looks like an
  address does not make it fetch anything.
- In the viewer, an audio file or a video opens as a page of what it says of
  itself: title, artist, album, year and length (from the tags of MP3, FLAC,
  Ogg, Opus and M4A), the size of the picture and the length of a video
  (from MP4, M4V and MOV), and the size of the file. `P` there plays it,
  Alt+P plays a video with the whole terminal, and `H` shows its bytes. In
  the view of the tagged files (Ctrl+V), `P` goes to the previous file, as
  before.
- The right-click menu of an audio file or a video has **Play**.

## Hidden direction characters

Some invisible characters change the direction of the text, so a name can look different from what it really is (Trojan Source, CVE-2021-42574; for example `fatura\u{202E}fdp.sh` can look like a harmless PDF). Xylem never sends them to the terminal: in a name they appear marked in red, the footer warns "Name has hidden bidirectional characters" when the cursor is on one, and `O` asks for confirmation before opening it, showing the name with the characters spelled out as `\u{XXXX}`.

## The clipboard

`Y` or Ctrl+Insert copies the path of the file (in the tree, of the directory)
to the clipboard; Ctrl+Y copies the paths of the tagged files, one per line;
`y` in the viewer copies the path of the file being viewed. It works over SSH
and tmux (OSC 52) and keeps the clipboard after Xylem exits, on X11 and Wayland.

Alt+Y opens a menu of the forms the path can be copied in, each with what it
would copy; a digit, or Enter on the line, copies it:

| | Form | What is copied |
|---|---|---|
| 1 | The whole path | what `Y` copies |
| 2 | The name | `report.pdf` |
| 3 | The folder | the folder the file is in |
| 4 | From the current folder | the path below the folder the window is in: in a Branch, `2024/report.pdf` |
| 5 | In quotes, for a shell | the path as one argument of a command line: `'/data/it'\''s here.txt'` |
| 6 | As a `file://` address | `file:///data/a%20b.txt`, for a browser or a document |

With tagged files, the menu has the same forms for all of them under letters
(`A`, `B`...): one path per line, and in quotes all on one line, separated by
spaces, ready to follow a command.

The quotes are the single quotes of a Unix shell, inside which nothing means
anything: a file whose name has `$(...)`, a `;` or a line break stays one
argument and runs nothing when pasted. On Windows they are double quotes. In a
window on another machine the path in quotes is the one there, there is no
`file://` address, and one more form copies the path on that machine without
`user@host:`. Inside an archive there is no `file://` address either.

## Checking a hash

`H` on a file checks it against a hash, to know that a download arrived whole
and is the file its publisher made. It asks for the hash:

- **Paste it** and press Enter. The digits alone, in upper or lower case, with
  a label before them (`sha256:…`), or the whole line of a checksum file all
  do.
- **Enter with nothing typed** looks for a checksum file beside the file: one
  of the file alone (`name.sha256`, `name.sha512`, `name.sha1`...), then one of
  the folder (`SHA256SUMS`, `SHA512SUMS`, `CHECKSUMS`, `checksums.txt`...), and
  takes from it the line of this file.
- **With neither**, the SHA-256 of the file is shown and copied to the
  clipboard, to compare by eye or paste elsewhere.

The kind of hash comes from its length: SHA-256 (64 digits), SHA-512 (128),
SHA-384, SHA-224 and SHA-1 (40). The answer says `MATCHES` or `DOES NOT MATCH`,
against what, and the hash the file has. The file is read in the background:
the footer shows how far it got, and `Esc` stops it.

MD5 is refused, and a match by SHA-1 comes with a warning: a file can be made
on purpose to have the MD5, or the SHA-1, of another, so they tell a damaged
download from a whole one but not a forged file from the real one. A checksum
file protects only as much as where it came from: one downloaded from the same
place as the file says the download is whole, not that the place was honest.

What is pasted and what a checksum file holds are read as text from outside:
only hexadecimal digits of a known length are taken as a hash, the names in a
checksum file are only compared with the name of the file (none is opened or
followed), and at most 4 MiB of it are read. `H` works on this machine's disk,
not on another machine nor inside an archive; there, `sha256()` in a
[query](sql.md#a-whole-query-select) reads the files.

## Other commands

| Key | What it does |
|---|---|
| `T` / `U` | tag / untag the file and move down ([tags](tagging.md)) |
| `C` / `M` | [copy / move](copy-move.md) the file |
| `D` or Del | [delete](delete.md) it (Shift+Del: permanently) |
| `R` | [rename](rename.md) it; Ctrl+R renames the tagged files with a mask |
| `K` / `Ctrl+K` | [seeK](sql.md): find files by words or a SQL condition (folder and subfolders / tagged) |
| `Alt+N` | [index](sql.md#an-index) the words of this branch, or make the [catalog of the disk](sql.md#a-catalog-of-the-disk), so that seeK answers at once |
| `A` | [permissions](attributes.md) |
| `N` | [change the date](attributes.md) |
| Alt+S | [sort](sort.md) |
| Ctrl+S / Ctrl+V | [search the tagged files / view them](search.md) |
| Ctrl+B | [Batch](execute.md): a script with one line per tagged file |
| F5 / Ctrl+F5 | create an [archive](archives.md) with the file / the tagged files |
| Alt+I | Info: details of the file ([information](info.md)) |

See also: [the tree window](tree.md), [the keys in effect](keys.md).
