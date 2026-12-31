# Finding files: seeK

**K** (seeK) finds files by what Xylem knows of each one (name, extension, size, dates, permissions, type) and by the text inside them, and shows them in the file list, where every command works on them: copy, move, delete, rename, Batch. **Ctrl+K** looks among the tagged files. The [filespec](filespec.md) (**F**) stays the quick filter by name, date and size. To go to one file or folder by pieces of its name, see [Fuzzy find](fuzzy.md); for every way of finding things, [Finding files and folders](finding.md).

## The box

**K** opens a box over the screen. From the top down, each row has one job:

| Row | What it says |
|---|---|
| Where | the five places to look in, the one searched marked, and under it the folder and how many files it has |
| Text | who answers for the text of the files: the index, the files read from the disk, or nobody, when the condition needs no text |
| (the middle) | the results as you type; with nothing typed, examples; with Ctrl+F, [the form](#the-form-ctrlf) |
| the line | what is typed, after how it is read: `Words ▸`, `SQL ▸` or `SELECT ▸` |
| ↳ | how the line is read, in plain words, or what is wrong with it |
| the keys | the same keys every time, for what is typed |

What is typed is read one of three ways:

| Typed | Read as | What it finds |
|---|---|---|
| `invoice march` | words | the files that have each word in their name, or at the start of a word of their text |
| `ext = 'pdf' AND size > 1000000` | a SQL condition | the files that meet it: see [the columns](#a-sql-condition) |
| `SELECT ext, count(*) FROM files GROUP BY ext` | a whole query | a table, in the viewer: see [below](#a-whole-query-select) |

A text is a condition when it has `=`, `<`, `>`, `!`, a parenthesis or a text in quotes, or when it is made only of column names and words of SQL (`NOT tagged`). Anything else is words, so `o'brien` and `name` are words.

The results appear as you type, with their folder (from the folder looked in), the date and, when the text was read, the first line where the words are. **Enter** shows them in the file list, in the view of the place looked in (see below), with the cursor on the result chosen; nothing is tagged. **Ctrl+T** in the list then tags them all.

The title of the file window then starts with `seeK:`, what was typed and where it looked (`seeK: invoice · in ~/docs and subfolders (12)`), and a column gives the folder of each file. Its bottom border says what comes next: **Esc** goes back to the folder, without the search, with the tree on the folder of the file the cursor was on; **K** opens the box again with the same search, as if selected: a letter typed takes its place, an arrow keeps it to change it, Backspace clears it (and **Enter** with nothing typed shows the whole list again).

### Where it looks

The row **Where** shows the five places side by side, the one searched marked, and under it the folder and how many files it has. **Tab** goes to the next place, Shift+Tab to the one before; on a narrow screen the row shows only the place searched and where Tab goes. **F2** picks another folder in a tree, as the indexes do: the box then looks in it and its subfolders (or in it alone, when it was on "this folder"). A folder outside the tree of the window has to be logged first.

| Place | The files looked at | Enter shows them in |
|---|---|---|
| tagged | the tagged files of everything logged (the place of **Ctrl+K**) | Showall |
| the list | the files of the list as the window shows them: folder, Branch or Showall | the same view |
| this folder | the files of the folder, without its subfolders | the folder |
| folder and subfolders | the folder and every subfolder under it (the place of **K**) | Branch |
| the whole disk | every folder of the disk the folder is on, from its top, logged or not | Showall |

The folder is the one under the tree cursor, or the top of the Branch when the window shows one. Subfolders not logged yet are read from the disk when the box first looks in them, as **B** reads them. Hidden files and the filespec count as in the list: a file the list would not show is not looked at.

### The whole disk

The top is `C:\` on Windows, and elsewhere the folder where the file system of the folder is mounted (`/`, or `/home` when it is a disk of its own). The box reads every folder from there in the background, without logging them in the tree, and does not go into another disk mounted inside it, nor into hidden folders while hidden files are not shown; it follows no symbolic link. The line at the bottom counts the folders and files read, and **Esc** stops it, keeping what was found. Folders that cannot be read (no permission) are counted, and said when nothing is found.

A condition on the text, and words, read the files of the whole disk: the box asks first. **Enter** with the results logs only the folders they are in and shows them in Showall. When some are outside the tree of the window, it asks first, and the top of the disk becomes the tree of the window, as **L** does with a path outside the tree: what was read is dropped, the tags included.

The whole disk is only for the folders of this machine: not on another machine, inside an archive or on a cloud mount.

With a [catalog of the disk](#a-catalog-of-the-disk) made with Alt+N in the box, the box looks in the catalog first, and its results come in seconds; then it walks the disk as above and brings the answer up to date. The line at the bottom says which of the two it is doing.

### Words

Each word must be in the name of the file, anywhere in it, or at the start of a word of its text: `invoice` finds `Invoice-03.pdf`, and a file that says `invoices`, but not one that says only `reinvoice`. Case and accents do not count: `acao` finds `Ação`. All the words must be found, each in the name or in the text, in any order.

### Reading the files

The box reads the text of the files when what was typed needs it, by itself, once the typing stops: the row **Text** shows how many files it has read, and **Esc** stops it, keeping what was found. **Enter** while it reads shows the results in the list when it ends. Only the files the rest of the condition leaves open are read: with `ext = 'md' AND content LIKE '%x%'`, only the `.md` files. A branch with an [index](#an-index) answers for words without reading.

The row **Text** says who answers, with a mark in front:

| Mark | |
|---|---|
| ● | the index answered for every file, or nothing had to be read |
| ◐ | the index answered for some files; the others were read, and the row says where most of them are (`most in target/`, a folder the index leaves out) |
| ○ | no index here: every file was read; **Alt+W** indexes the folder |
| ◷ | the index is being looked up; typing goes on |
| ■ | the reading was stopped with Esc; Enter reads the rest |

With nothing typed it says which index would answer for words, or that there is none and Alt+W makes one; for a condition that needs no text, that names, dates and sizes answer at once.

It asks first, in the same row (`Enter reads the text of 1,234 files (2.3 GiB); Esc does not`), when the files to read add up to more than 2 GiB, on another machine, where they are downloaded through SSH, and on the whole disk. Typing goes on while it asks. On a cloud mount the text is not read: each file would be downloaded.

Some files are not read: binary files (a zero byte in their first 8 KiB, unless the file is UTF-16 text), symbolic links (they are not followed), files over 256 MiB, and those that could not be read. A file not read is never a result, not even of `NOT`.

### When nothing is found

The box stays open and says what may have kept the files out:

- which part of a condition no file meets (`No file here meets: ext = 'exe'`), and for one on `ext`, the extensions there are, most common first;
- how many files were not read, and why (binary, over 256 MiB, links, unreadable);
- for words, how they are looked for;
- the hidden files and those the filespec leaves out of the list;
- that it looked only in this folder, in the list or among the tagged files, when **Tab** would look in more;
- a condition it cannot read, with what is wrong, or the columns there are.

### Keys in the box

| Key | |
|---|---|
| Enter | shows the results in the list; with nothing typed, the whole list again; a `SELECT` opens its table |
| Tab, Shift+Tab | the next place to look in, or the one before |
| F2 | another folder to look in, picked in a tree |
| Ctrl+F | [the form](#the-form-ctrlf), which writes the condition; Ctrl+F again goes back to the line |
| ↑ ↓ PgUp PgDn, Ctrl+Home, Ctrl+End | move among the results |
| ↑ on the first result | the searches of before, as a list: ↑ ↓ choose, typing filters, Enter puts one in the line, Del forgets it, Esc closes the list |
| Ctrl+V | opens the result in the viewer, at the line found |
| Ctrl+T | tags or untags the result |
| Alt+N | the [indexes](#an-index): make, update or delete them |
| Alt+W | indexes the words of the folder, on the indexes screen; Esc comes back to the box |
| Esc | stops the reading; otherwise closes the box |
| F1 | this page |

### The form (Ctrl+F)

**Ctrl+F** in the box shows a form in the middle of it, one field per row, with what each takes beside it. What is filled in becomes the line of the box at once, so the box searches as it does with typing, and the line, whole, shows the condition written: the form is also a way to learn how each thing is said in SQL.

| Field | Takes | Writes |
|---|---|---|
| Words | words, as typed in the box | `(name ILIKE '%invoice%' OR words('invoice*'))` for each word |
| Name has | a part of the name, or a pattern with `*` and `?` | `name ILIKE '%report%'`, `name ILIKE 'report%.pdf'` |
| Text has | words of the text, each by its start | `words('contract* 2026*')` |
| Type | extensions, with or without the dot | `ext = 'pdf'`, `ext IN ('pdf', 'docx')` |
| Size | a size, after `>`, `<`, `>=`, `<=` (`>=` when none), or a range `1M..5M`; k, M, G and T count by 1024 | `size > 1048576`, `(size >= 1048576 AND size <= 5242880)` |
| Modified | `today`, `yesterday`, `week`, `month`, `year`, a number of days, a year, a month or a day (`2026`, `2026-03`, `2026-03-31`: that period), after `>=` or `<` (since, before), or a range `2026-01-01..2026-03-31` | `age_days <= 7`, `(modified >= '2026-03-01' AND modified < '2026-04-01')` |
| More (SQL) | any condition, as in the box | itself, in parentheses when it has an OR |

With only Words filled in, the line is those words, read as words. **↑ ↓** move between the fields; **Enter** shows the results in the list; **Tab** still changes the place; **Esc** or **Ctrl+F** goes back to the line, with what the form wrote. A field that cannot be read (a size of `big`) is said in red, and the line keeps what it had.

The form opens on what is typed: words go to Words, and each part of a condition the form could have written goes back to its field; any other part goes to More, so nothing is lost. A whole query (`SELECT`) has no form.

## A SQL condition

A condition is written as the `WHERE` of a SQL query. Some to change:

```sql
ext = 'jpg' AND size > 10000000
ext IN ('md', 'txt') AND age_days < 7
name LIKE 'report%' AND depth >= 2
ext IN ('md', 'txt') AND content LIKE '%invoice%'
```

Each file is a row with these columns:

| Column | What it is |
|---|---|
| `name` | the name, with its extension |
| `ext` | the extension, in lower case and without the dot (`''` when there is none) |
| `path`, `dir` | the full path of the file, and of its folder |
| `depth` | how many folders below the root of the tree the file's folder is |
| `size`, `disk` | the size in bytes, and the space it takes on the disk |
| `modified` | the date of the last change, local time, as `2026-11-15 09:30:00`: `modified >= '2026-01-01'` |
| `created` | the date the file was created, written as `modified`: `created >= '2026-12-01'`. `NULL` where the file system does not keep it, on another machine and inside an archive |
| `age_days` | days since that change (`age_days < 7`: the last week) |
| `mode` | the permissions as they are written: `mode = 644` |
| `kind` | `file`, `link` or `other` |
| `tagged` | whether the file is tagged: `NOT tagged` |
| `owner`, `group_name` | the user and the group that own the file, as `ls -l` shows them: `owner <> 'root'`. On Windows, the owner and the primary group of the file's security descriptor (`Administrators`), or the SID of an account deleted since (`S-1-5-21-…-1001`). On another machine, the numbers SFTP sends (`1000`); `NULL` inside an archive. The group is `group_name` because `group` is a word of SQL |
| `git` | the two-letter Git status (`' M'`, `'M '`, `'??'`, `'  '` if clean); `NULL` outside a repository or when Git is off |
| `type` | what the file is, as in Alt+F (`'PNG image, 800 x 600'`, `'Rust source'`, `'empty'`); read only when the condition needs it |
| `dup` | duplicate group number (1, 2...), if Alt+D has run; `NULL` if not a duplicate |
| `content` | the text inside the file, only with `LIKE` or `ILIKE`: see [below](#the-text-inside-content) |
| `title`, `author`, `pages` | what a document says of itself: see [What files say of themselves](#what-files-say-of-themselves) |
| `width`, `height`, `camera`, `taken` | the size of a picture, and the camera and date in a photo's EXIF |
| `artist`, `album`, `year`, `duration` | the tags of a song, and its length in seconds |

The operators are those of the [table filter](tables.md#the-sql-filter): `=`, `<>`, `<`, `<=`, `>`, `>=`, `LIKE`, `ILIKE`, `REGEXP`, `IN`, `IS NULL`, `AND`, `OR`, `NOT` and parentheses. Numbers are written whole (`10000000`, not `10e6`). A name of a column that does not exist is refused with the list of those that do.

### The text inside: content

`content LIKE '%invoice%'` is true for a file that has `invoice` in its text, in any case: `ILIKE` and `LIKE` are the same here. The `%` at the ends may be left out, since it always looks for a piece of the text; a `%` inside stands for anything on the same line (`content LIKE 'error%disk'`), and `_` is an ordinary character. `content NOT LIKE '%draft%'` takes the files that do not have it.

```sql
ext IN ('md', 'txt') AND content LIKE '%invoice%'
content LIKE '%TODO%' AND content NOT LIKE '%DONE%'
```

Each text is looked for in UTF-8, UTF-16 and Windows-1252 at once, as **Ctrl+S** looks for it ([Searching tagged files](search.md)). A UTF-16 file, such as a `.txt` saved by Notepad, is read as text and not left out as binary: it is told by its byte order mark or, without one, by the zero bytes that Latin text in UTF-16 has on one side of each pair. `words` and the index find its words too. `content` takes only `LIKE` and `ILIKE`, and a text in quotes.

The functions of earlier versions still work: `contains('invoice')` is `content LIKE '%invoice%'`, and `words('invoice march')` is true for a file that has all those words, whole, in any order (`words('invoice*')` takes the words that start with it).

### What files say of themselves

Some files carry facts about themselves, and these columns read them:

```sql
author LIKE '%Machado%' AND ext IN ('epub', 'pdf')
camera LIKE 'Canon%' AND taken >= '2024-01-01'
width >= 3000 AND height >= 2000
artist = 'Tom Jobim' AND duration > 300
```

| Column | Read from |
|---|---|
| `title`, `author` | PDF (its Info dictionary), Word, PowerPoint, Excel and OpenDocument (`core.xml`, `meta.xml`), EPUB (the OPF), MOBI and AZW, FB2, and comics with a `ComicInfo.xml` (the title, else the series and number; the writer). `title` is also the title tag of a song or a video |
| `pages` | PDF, Word and Writer (the pages the program that saved it counted), PowerPoint and Impress (the slides), comics |
| `width`, `height` | PNG, JPEG, GIF, WebP and BMP, from their header; MP4 and MOV videos |
| `camera` | the make and model in the EXIF of a JPEG, TIFF, PNG, WebP or a raw file built on TIFF (`.dng`, `.nef`, `.cr2`...): `Canon EOS 80D` |
| `taken` | the date the photo was taken (`DateTimeOriginal`), written as `modified`: `taken >= '2024-06-01'` |
| `artist`, `album`, `year` | the tags of MP3 (ID3), FLAC, Ogg Vorbis and Opus, and M4A |
| `duration` | the length of those, and of MP4 and MOV videos, in seconds: `duration > 600` |

The reader is chosen by the extension, so a column costs nothing on a file of another kind, and is `NULL` there. Each reads only what it needs (the header of a picture, the metadata parts of a document, the tags of a song), with limits on bytes and time, and only when the condition reaches the column: with `ext = 'pdf' AND author = 'x'`, only the PDFs are opened. A PDF is opened by the same shut-in process the viewer uses. They are read on this machine's disk only: `NULL` on another machine and inside an archive. A comic in RAR is left out, as reading it takes the outside program.

### An index

**Alt+W** in the seeK box indexes the words of the folder it looks in, on this screen, and Esc comes back to the box, which then answers from the index. **Alt+N** in the seeK box opens the **indexes**: one line for each index of words and each catalog of a disk there is, with its size or its count of files and its date. Esc goes back to the box as it was, and searches again.

| Key | |
|---|---|
| W | indexes the words of the folder the box started at (this section) |
| F | makes the [catalog of the disk](#a-catalog-of-the-disk) that folder is on |
| F2 | picks another folder in a tree, and indexes its words |
| Enter, U | updates the index of the line: for words, only the files that changed; a catalog is made again |
| Del, D | deletes the index of the line, after asking |
| Esc | stops what is being made; otherwise goes back to the box |

The footer writes out the folder W and the disk F act on before either key is pressed. Since 0.12.0, Alt+N in the tree and the file window says only that the indexes are in seeK.

Words, and `words()`, can be answered by an **index** of the branch, and then nothing is read. The index walks the branch on the disk once, logged or not, in the background, with **Esc** stopping it and keeping what was done: hidden folders too, no symbolic link followed, not into another file system mounted inside, and not into Xylem's own cache. Doing it again reads only the files that changed, and drops those that are gone.

|  | No index | With an index |
|---|---|---|
| Answer | each file is read when seeK runs | at once |
| Cost | time at every condition | time when indexing, and [space in the cache](#the-space-an-index-takes) |
| Looks for | words, and pieces of text (`content LIKE`) | words and the starts of words |
| A file changed since | its contents now | read again, as with no index |
| Where | anywhere logged | only in the branches indexed with Alt+N |

The box reads by itself only the files the index does not answer for. The index is looked up in the background, and typing goes on meanwhile: on an index of a whole disk the first search takes a few seconds, the next ones less, and only the files under the branch searched count. The index never makes a condition wrong: a file changed after it was indexed (another size or date) is read again. An index that cannot be read is said in the box.

What the index leaves out: binary files, files over 64 MiB (seeK reads them), symbolic links, and these folders and files, which are big and change all the time or hold secrets: `.git`, `target`, `node_modules`, `.ssh`, `.gnupg`, `.env`, `*.key`, `*.pem`, `id_rsa`, `id_ed25519`. The list of ignored patterns can be configured with `index_ignore` in `config.toml` or on the setup screen (F12, page 4, E). Removing secret patterns copies them into the index. Files on a remote machine, in an archive or on a cloud mount are not indexed.

The index is a copy of the words of the files, kept in Xylem's cache (`~/.cache/xylem/index`, in a folder only you can read; `%LOCALAPPDATA%\xylem\cache\index` on Windows) until you delete it in the indexes, or delete that folder. An index that cannot be read (damaged, or of another version of Xylem) is said in the box, its files are read instead, and Enter on its line in the indexes makes it again.

### The space an index takes

An index keeps the words of the text files of the branch: binary files (PDF and Office files among them) are only marked as binary, and take next to nothing. Its size follows the amount of text, not the size of the branch. Measured on Linux, with the default `index_ignore`:

| Branch | Files | Index | Made in | Made again, nothing changed |
|---|---|---|---|---|
| the source of Xylem (148 MB, about 9.3 MB of it text) | 19,810, of them 3,505 text | 3.9 MB | 1.1 s | 0.3 s |
| a home folder | 949,174, of them 447,112 text | about 1 GB | 6 min 21 s | 12 s (27 files had changed) |

On these two, the index took about 40% of the text indexed, or about 2.4 KB a text file. A branch of code, notes or logs gets a large index; one of photos, videos and archives a small one. The indexes (Alt+N) show the size of each, and Del deletes one: see [how](howto-seek-space.md).

### A catalog of the disk

seeK on [the whole disk](#the-whole-disk) walks every folder of the disk at each search, which takes about as long as `find /`. A **catalog** keeps what that walk reads, so that the next searches answer from it first. **F** in the indexes (Alt+N in the box) makes it: it walks the disk from its top as seeK does, hidden folders included, and keeps the name, size, dates, mode, owner and group of every file. The footer counts the folders and files, and **Esc** stops it, keeping the catalog of before.

With a catalog, seeK on the whole disk works in two parts:

1. It decides the files of the catalog, and shows what they find. A file found there is checked on the disk first (still there, same size and date); one deleted or changed since is not shown.
2. It walks the disk, as with no catalog, and decides only the files the catalog did not have as they are now: new, changed, or with another mode. A file found in the catalog that the walk no longer sees leaves the results when the walk ends.

When the walk ends, the answer is the same as without a catalog. A condition on `owner`, `group_name` or `created` decides all the files again in the walk, since a change of owner does not change the size or the date. The text of the files (`content`, words) is read once, in the first part, for the files the catalog had.

**Enter** waits for the walk, as with no catalog. **Esc** during the walk stops it and keeps what was found; Enter then shows that.

|  | No catalog | With a catalog |
|---|---|---|
| First results | as the walk finds them | in seconds |
| Whole answer | when the walk ends | when the walk ends, a little later |
| Cost | the walk, at every search | the catalog: a walk and about 60 bytes a file in the cache |
| Kept up to date | (nothing kept) | by you, with Enter in the indexes; seeK checks the disk anyway |

Measured on a Linux disk of 1.8 million files: the catalog took about 20 seconds to make and 110 MB, and seeK decided all its files in under 3 seconds.

The metadata columns (`title`, `camera`, `artist`...) are not in the catalog: they are read from the files when a condition uses them. The catalog is a list of the names of every file of the disk, kept in Xylem's cache (`~/.cache/xylem/catalog`, in a folder only you can read; `%LOCALAPPDATA%\xylem\cache\catalog` on Windows) until you delete it in the indexes, or delete that folder. A catalog that cannot be read (damaged, or of another version of Xylem) is said in the box, and the disk is walked as with no catalog.

### A whole query: SELECT

When what is typed at **K** starts with `SELECT` (or `WITH`), it is a whole query and not a condition: the list stays as it is, and **Enter** opens the answer as a [table](tables.md) in the viewer. The table `files`, with the columns above, has the files of the place Tab chose:

| Place | The table `files` |
|---|---|
| tagged | the tagged files of the list |
| the list | the files of the list, as the file window shows them |
| this folder | the files of the folder seeK started at, read from the disk |
| folder and subfolders | that folder and every folder below it, read from the disk |
| the whole disk | every folder from the top of the disk, read from the disk |

The last three are read when Enter runs the query, as seeK reads [the whole disk](#the-whole-disk): no symbolic link followed, not into another disk mounted inside, and without the hidden files and folders while those are not shown. The tree does not change, and no folder is logged. The footer counts the folders and files read, then the seconds of the query; **Esc** stops either. The catalog of the disk is not used: a query needs one answer, and the walk gives it. A query reads up to 5,000,000 files (each takes about 130 bytes of memory while it runs); on more, it says so. On another machine, inside an archive and on a cloud mount, a query runs only on the list or its tagged files. The columns `git` and `dup` are empty for files read from the disk. Measured on a Linux disk of 1.8 million files: `SELECT ext, count(*) FROM files GROUP BY ext` on the whole disk took about half a minute.

**Esc** in the table gives the box back with the query and its place, to correct it; a query with an error, or with no rows, gives it back too.

```sql
SELECT ext, count(*) AS quantity, sum(size) AS total_size, avg(size) AS average
FROM files GROUP BY ext ORDER BY total_size DESC

SELECT dir, sum(size) AS bytes FROM files GROUP BY dir HAVING sum(size) > 1000000000

SELECT a.path FROM files a LEFT JOIN files b
  ON b.dir = a.dir AND b.name = a.name || '.sig'
WHERE a.ext = 'iso' AND b.name IS NULL
```

The first one says which extensions take the most space; the second, the folders with more than 1 GB; the third, the `.iso` files with no signature beside them.

`human(n)` writes a number of bytes as the panels do: `human(sum(size))` gives `1.4 GiB`. It is text, so sort by the bytes themselves: `ORDER BY sum(size) DESC`.

The query is run by SQLite, so the language is SQLite's: `GROUP BY`, `HAVING`, `ORDER BY`, `LIMIT`, `JOIN`, subqueries, `CASE`, and its functions (`count`, `sum`, `avg`, `min`, `max`, `group_concat`, `lower`, `substr`, `strftime`...). What differs from a condition:

| | Condition (`ext = 'jpg'`) | Whole query (`SELECT ...`) |
|---|---|---|
| `LIKE` | upper and lower case differ; `ILIKE` ignores the difference | ignores the case of the letters A to Z; there is no `ILIKE` |
| `REGEXP` | the same | `name REGEXP '^log-[0-9]{4}'`: a regular expression found anywhere in the text; case matters, `(?i)` at the start ignores it |
| `contains()`, `words()` | a condition of its own (`content LIKE`); read by the box; a file left out is no result | a value, anywhere in the query: 1, 0, or `NULL` for a file left out; reads with no question, except on another machine (see below) |
| `lines()`, `sha256()` | | the number of lines of a text file, and the SHA-256 of any file: see [below](#a-whole-query-select). Each reads its file whole |
| `type` | read when the condition needs it | the same: each file is opened only if the query uses the column. Off this machine's disk (inside an archive, on another machine, on a cloud mount) no file is opened, and the type is what the name alone tells |
| `owner`, `group_name`, `created`, and those of [what files say of themselves](#what-files-say-of-themselves) | the same, asked of the disk only when the condition needs them | the same, asked only if the query uses them: `GROUP BY owner`, `GROUP BY camera`. `NULL` off this machine's disk |
| `tagged` | `NOT tagged` | the same; shown as 1 or 0 |
| `top` | | the top folder: the name of the folder right below where the list starts (the folder, the branch, or the root of the tree in Showall) that the file is under, at any depth; `.` for a file of that starting folder itself. `GROUP BY top` adds up each first-level folder with all its subfolders |

[`contains('text')`](#the-text-inside-content) and [`words('a b')`](#the-text-inside-content) look inside the files as in a condition, and can go anywhere in a query:

```sql
SELECT ext, count(*) AS files FROM files WHERE contains('TODO') GROUP BY ext
SELECT top, sum(words('invoice 2024')) AS with_it, count(*) AS files FROM files GROUP BY top
```

Each one is 1 or 0 for its file, and `NULL` for a file that is left out (binary, a symbolic link, over 256 MiB, or one that could not be read), so such a file is a result neither of `contains(...)` nor of `NOT contains(...)`; `WHERE contains('x') IS NULL` lists them. `words` is answered by the index of the branch where there is one; `contains` always reads. There is no question before the reading: only the files of the rows that reach the call are read (with `WHERE ext = 'md' AND contains('x')`, only the `.md` files), the footer shows the query running, and **Esc** stops it. Inside an archive they read its entries. On another machine the files are downloaded through SSH as they are read, and there the query asks first: `The query reads the contents of files through SSH: up to 1,234 files (2.3 GiB) may be downloaded. Run it?`. The number is the whole list, the most it can be: a query does not know before it runs which files it will read, so narrow it (`WHERE ext = 'log' AND contains('x')`) to download less. The index of `words` is only of this machine's disk. On a cloud mount they are refused, as in a condition.

In a query that names `files` twice, say which one with its hidden column `file_id`: `contains(a.file_id, 'x')`.

#### Lines and hashes: lines() and sha256()

Two more functions read the files, and take nothing between their parentheses:

```sql
SELECT ext, count(*) AS files, sum(lines()) AS lines FROM files GROUP BY ext ORDER BY lines DESC
SELECT path FROM files WHERE sha256() = 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855'
SELECT sha256() AS hash, count(*) AS copies, group_concat(name, ' | ') AS names FROM files GROUP BY hash HAVING copies > 1
```

The first one counts the lines of code of each extension; the second finds the file that has a hash someone published; the third, the files with the same contents among those of the list.

| | |
|---|---|
| `lines()` | the lines of a text file: every line end, and one more for a last line that has none. An empty file has 0. `NULL` for the files `contains()` leaves out: binary, a symbolic link, over 256 MiB, or one that could not be read. `sum(lines())` adds up the others |
| `sha256()` | the SHA-256 of the file, in the 64 digits `sha256sum` writes, lower case. Of any file, text or not, of any size. `NULL` for a symbolic link and for a file that could not be read |

Each call reads its file from start to end, so narrow the query before it: with `WHERE size > 1000000 AND sha256() = '...'`, only the files over that size are read. A file is read once however many times the query names the call. As with `contains()`, there is no question first, **Esc** stops the query, inside an archive the entries are read, on another machine the query asks before it downloads, and on a cloud mount they are refused. With `files` twice in the query: `lines(a.file_id)`.

A file of checksums is a table for [`file()`](#a-whole-query-select), with the columns `hash`, `name` and `algo`, so a whole folder is checked against it in one query:

```sql
SELECT s.name, CASE WHEN f.name IS NULL THEN 'missing' WHEN sha256(f.file_id) = s.hash THEN 'equal' ELSE 'different' END AS state
FROM file('SHA256SUMS') s LEFT JOIN files f ON f.name = s.name
```

`sha256()` is the only hash a query computes, so this serves a file of SHA-256. To check one file against any of the hashes, there is [`H`](files.md#checking-a-hash).

In the table of the result, `\` filters the rows and **Ctrl+B** writes them to a file with [Batch](execute.md), as in any table. The note below it says how many rows came from how many files, and how long it took.

**s** sorts the rows by the column under the cursor, and **s** again on the same column sorts them the other way; the query does not run again. The order is that of `ORDER BY`: empty cells (`NULL`) first, then numbers by their value, then texts, without the difference of upper and lower case. A column made with `human()` is text, and sorts as text: to sort by size, have the bytes in a column too (`sum(size) AS bytes`) and sort by that one. Sorting clears the marks of the rows.

**Ctrl+T** tags in the tree the files of the rows, and from there they can be copied, moved or deleted as any tagged files. For that the query must say which file each row is, with the column `path`, or with `dir` and `name`:

```sql
SELECT path, size FROM files WHERE size > 100000000 ORDER BY size DESC
```

With rows marked (`m`), only their files are tagged; with a filter on, only those of the rows it keeps. A file of several rows is tagged once. The note says how many were tagged, how many already were, and how many are no longer in the tree (deleted or renamed since the query ran). A result of groups (`GROUP BY ext`) has no file in its rows, and Ctrl+T says what is missing.

#### A table from a file: file()

`file('path')` in a query is a table kept in a file, to join with the list: a spreadsheet with the owner of each project, a list of names that should exist, an export from another program.

```sql
SELECT f.path, o.owner FROM files f JOIN file('owners.csv') o ON o.name = f.name
SELECT o.name FROM file('~/expected.csv') o LEFT JOIN files f ON f.name = o.name WHERE f.name IS NULL
SELECT name FROM files WHERE name NOT IN (SELECT name FROM file('book.xlsx', 2))
```

The first one adds to each file the owner a CSV gives it; the second, the names the CSV expects and the list does not have; the third, the files the second sheet of a spreadsheet does not list.

| | |
|---|---|
| Formats | those the viewer shows as a [table](tables.md): `csv`, `tsv`, `jsonl`, `xlsx`, `ods`, `xls`, `xlsb`, `dbf`, `sqlite`, `parquet`. And a file of checksums, whatever its name (`SHA256SUMS`, `name.sha256`, the lines of `sha256sum` or of BSD): `hash` in lower case, `name` as the file writes it, `algo`; all text, up to 4 MiB of it and 100,000 lines |
| Path | a text in quotes, written in the query; relative to the folder where the list starts, or whole (`/data/x.csv`, `~/x.csv`). Always a file on this machine's disk |
| A sheet | by its number, from 1: `file('book.xlsx', 2)`. Without it, the first |
| A table of a database | by its name: `file('data.sqlite', 'people')`. Without it, the first |
| Columns | the names the file gives. An empty name becomes `col3` (by its place), a repeated one `name_2`; a name with spaces goes in double quotes: `o."Full name"` |
| Values | a cell that is a number is a number, even in a CSV: `quota > 9` compares numbers, and `007` is 7 |
| Limits | 4 files in a query, each of up to 64 MiB of cells. A bigger one is refused, not cut: a join with half a table would give a wrong answer |

The file is read whole before the query starts, by the readers of the viewer, and copied to memory; it is not changed, and SQLite does not open it. `ATTACH` stays refused.

A query only reads. SQLite works in memory, over a copy of the list taken when the query starts, and opens no file itself: nothing is created, changed or attached, and `PRAGMA` is refused. One statement at a time. While it runs, the footer shows the query and the seconds, and **Esc** stops it. A result bigger than 256 MiB is cut there, and the note says so; a query that needs more than 1 GiB to sort or join is refused.

### Ready-made queries

For the questions most people ask, there is no SQL to write: **Alt+V**, then **Q**, lists the ready-made queries by what each one answers. **Enter**, or the key beside it, runs the query over the list. **E** puts its SQL in the seeK box instead, to change before running: `LIMIT 20` into `LIMIT 50`, or `365` days into `90`.

| | Query | What it shows |
|---|---|---|
| 1 | Space by top folder, with all that is under it | for each first-level folder of the list: total size and number of files, subfolders included; `.` is the files of the starting folder itself. Use it in Branch or Showall: in a single folder there is only `.` |
| 2 | Space by extension | for each extension: total size, number of files, average size |
| 3 | The 20 largest files | path, size and date |
| 4 | The folders with the most bytes in them | the 20 folders whose own files (not those of their subfolders) add up to the most |
| 5 | Large files not changed for over a year | over 100 MiB and older than 365 days |
| 6 | How much is kept from each year | files and total size by the year of the last change |
| 7 | Files by range of size | under 1 KiB, under 1 MiB, under 1 GiB, 1 GiB and over |
| 8 | What the duplicates waste | for each group of duplicates: copies, size of each, and what the extra copies take. Run [Alt+D](duplicates.md) first: without it there are no groups, and the query gives no rows |
| 9 | The same name in more than one folder | names that repeat, and in how many places |
| 0 | Empty files, by folder | how many files of size 0 each folder has |
| A | What changed in the last 30 days, day by day | files and total size for each day |
| B | Names that differ only in upper and lower case | in each folder, the names that would be one file on a disk that does not tell `Readme` from `README` (Windows, macOS): how many, and how each is written. Only the letters A to Z are compared |
| C | Names that Windows does not take | the files whose name has a character Windows forbids (`< > : " \ | ? *` or a control character), ends with a dot or a space, or is one Windows keeps for itself (`CON`, `PRN`, `AUX`, `NUL`, `COM1` to `COM9`, `LPT1` to `LPT9`, with any extension), and which of the three |
| D | Paths too long for Windows (260 characters and over) | the paths of 260 characters and over, longest first. The path counted is the one on this machine: on another disk it starts differently |

Queries 3, 5, C and D give the path of each file, so **Ctrl+T** in their result tags those files: to rename them before copying to another system, for one. The folders of the list are not looked at, only its files.

A query of your own goes in the same list. In the table of its result, **Ctrl+S** asks for a title and keeps the query under it; from then on **Alt+V**, **Q** lists it after the ready-made ones, under `Yours`, with the next key (`F`, `G`...; `E` edits). **Enter** runs it and **E** edits its SQL, as with the others. To change a kept query, edit it with **E**, run it, and keep it again with **Ctrl+S**: the prompt offers its title, and the same title replaces the old query. **Del** on a query of yours forgets it, after asking.

Up to 20 queries are kept, with titles of up to 60 characters, in `~/.local/state/xylem/history.toml`, beside the history of the prompts. A kept query can only read, as any other.

### Where the idea comes from

Asking a disk questions in SQL is an old idea. In the early 2000s Microsoft planned WinFS, a relational store over NTFS built on the SQL Server engine, for the Windows release then called Longhorn; it was taken out of that release in 2004 and cancelled in 2006. The author's interest in the subject comes from there. Xylem takes the part of the idea that needs no new file system: the files stay where they are, and a SQL condition picks among them.
