# Index a folder so words are found at once

This makes an index of the words of `~/projects`, so that seeK answers a
search for words from the index instead of reading the files.

## Steps

1. In the tree, put the cursor on `projects`, press `K` and type
   `landlock`. The row `Text` says the files were read from the disk:
   `○ 93 files read from the disk, no index here`.
2. Press Alt+N. The indexes open; the footer names the folder W indexes:
   `W words of ~/projects`.
3. Press `W`. Xylem reads the text files of the folder and its subfolders
   and keeps their words. The footer says what it did: `Indexed
   /home/user/projects: 64 files indexed, 0 already up to date; left out:
   29 binary`.
4. Press Esc. The box searches again, and the row `Text` now says `● the
   index of this folder answered for all 93 files`.

![The four steps: landlock read from the disk, Alt+N, W indexing the folder, and Esc with the index answering](../screenshots/howto-seek-index.gif)

Alt+W in the box does steps 2 and 3 in one key.

## Keeping it up to date

The index is not updated by itself. A file changed after it was indexed
(another size or date) is read again by the box, so the answer is never
wrong, only slower. To bring the index up to date, open the indexes with
Alt+N and press Enter on its line: only the files that changed are read
again, and those that are gone are dropped.

On the home folder of the author, 949,174 files, the first index took 6
minutes and 21 seconds; updating it after 27 files had changed took 12
seconds.

## What it costs

The index is a copy of the words of the text files, kept in Xylem's cache
(`~/.cache/xylem/index`). Its size follows the amount of text, not the size
of the folder: binary files are only marked as binary. A folder of source
code or logs can have an index near half its text; a folder of photos and
videos, a small one. [The space an index takes](sql.md#the-space-an-index-takes)
has the measures, and [another how-to](howto-seek-space.md) shows how to see
and delete indexes.

Left out of the index: binary files, files over 64 MiB, symbolic links,
and the folders and files of `index_ignore` (`.git`, `target`,
`node_modules`, `.ssh`, `.gnupg`, `.env`, `*.key`, `*.pem`, `id_rsa`,
`id_ed25519`). The box reads those by itself, and the row `Text` then shows
`◐` and where most of them are.

## When to index

- **Worth it:** a folder you search for words often, with a lot of text:
  code, notes, logs, mail exported as text.
- **Not worth it:** a folder you search once, or one of photos, videos and
  archives, where there is little text to keep. A search by name, date or
  size never needs an index.

See also: [seeK](sql.md#an-index), [finding files by words](howto-seek-words.md),
[a catalog of the whole disk](howto-seek-disk.md).
