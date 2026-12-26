# Finding files: SQL and the search box

The [filespec](filespec.md) picks files by name, date and size. Xylem also finds them by a condition written in SQL, on what it knows of each file and on its contents (**W**), and by the words in them (**P**). To go to one file or folder by pieces of its name, see [Fuzzy find](fuzzy.md); for every way of finding things, [Finding files and folders](finding.md).

## A SQL condition (W)

**W** takes a condition written as the `WHERE` of a SQL query, and the list then shows only the files that meet it, on top of the filespec. **Ctrl+W** looks only at the tagged files. It works in the directory, in Branch and in Showall, and only on what is logged: a file Xylem is not showing is never a result.

```sql
ext = 'jpg' AND size > 10000000
ext IN ('md', 'txt') AND age_days < 7
name LIKE 'report%' AND depth >= 2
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
| `age_days` | days since that change (`age_days < 7`: the last week) |
| `mode` | the permissions as they are written: `mode = 644` |
| `kind` | `file`, `link` or `other` |
| `tagged` | whether the file is tagged: `NOT tagged` |
| `git` | the two-letter Git status (`' M'`, `'M '`, `'??'`, `'  '` if clean); `NULL` outside a repository or when Git is off |
| `type` | what the file is, as in Alt+F (`'PNG image, 800 x 600'`, `'Rust source'`, `'empty'`); read only when the condition needs it |
| `dup` | duplicate group number (1, 2...), if Alt+D has run; `NULL` if not a duplicate |

The operators are those of the [table filter](tables.md#the-sql-filter): `=`, `<>`, `<`, `<=`, `>`, `>=`, `LIKE`, `ILIKE`, `REGEXP`, `IN`, `IS NULL`, `AND`, `OR`, `NOT` and parentheses. Numbers are written whole (`10000000`, not `10e6`). A name of a column that does not exist is refused with the list of those that do, and a condition that no file meets changes nothing.

The title of the file window shows the condition after the filespec, and the message says how many files met it. **Ctrl+T** then tags them all, and from there they can be copied, moved, deleted or sent to a [Batch](execute.md). **W** with an empty prompt shows the whole list again. The first time, **↑** lists a few examples to change.

### Inside the files: contains()

`contains('text')` is true for a file that has the text in it, in any case, as the [search](search.md) of Ctrl+S finds it (`*` inside the text stands for anything on the same line):

```sql
ext IN ('md', 'txt') AND contains('invoice')
contains('TODO') AND NOT contains('DONE')
```

`contains` always reads the files when the condition runs, and that takes time: an index keeps words, not pieces of them (for the index, see `words` below). Before reading, Xylem asks, saying how many files and how many bytes it is going to read: `No index: read the contents of 1,234 files (2.3 GB)?` (on a remote machine it adds that they are downloaded through SSH). Only the files whose answer depends on their contents are read: with `ext = 'md' AND contains('x')`, only the `.md` files. The footer shows how far the reading went, and **Esc** stops it: the list then shows what was found so far, and the message says it stopped.

Some files are not read, and the message at the end says how many of each were left out: binary files (a zero byte in their first 8 KiB), symbolic links (they are not followed), files over 256 MiB, and those that could not be read. A file left out is never a result, not even of `NOT contains(...)`.

On a cloud mount, `contains` is refused: each file would have to be downloaded. The list keeps what was found when it was read: a file changed or added later shows again only when **W** is run again.

`contains` goes alone, as a condition of its own joined by `AND`, `OR` and `NOT` (`contains('a') = 1` is refused), and takes one text in quotes.

### Whole words, and an index: words()

`words('invoice march')` is true for a file that has all those words, in any order and anywhere in it. A word is a run of letters and digits, compared without case and without accents: `words('acao')` finds `Ação`. Unlike `contains`, it does not find a piece of a word: `words('invoice')` does not find `invoices`. A `*` right after a word takes any word that starts with it: `words('invoice*')` finds `invoice` and `invoices`, and `words('andre*')` finds `André` and `Andrea`.

```sql
words('invoice 2024') AND ext IN ('txt', 'md', 'csv')
words('fatur* 2024')
```

`words` can be answered by an **index** of the branch, and then nothing is read. **Alt+N** in the tree (or in the file window, for the folder of the file) indexes the logged files of the branch, after asking: it reads them once, in the background, with **Esc** stopping it and keeping what was done. Doing it again reads only the files that changed, and drops those that are gone. On a branch that has an index, Alt+N offers to index it again or to delete the index.

|  | No index | With an index |
|---|---|---|
| Answer | each file is read when W runs | at once |
| Cost | time at every condition | time and space when indexing |
| Looks for | a piece of text (`contains`) or words and prefixes (`words`) | words and prefixes (`words`) |
| A file changed since | its contents now | read again, as with no index |
| Where | anywhere logged | only in the branches indexed with Alt+N |

Before reading, the question says both: `Index: 3,120 files up to date. No index: read the contents of 12 files (1.2 MiB)?`. When the index answers for every file, there is no question, and the message says `answered by the index`. The index never makes a condition wrong: a file changed after it was indexed (another size or date) is read again.

What the index leaves out: binary files, files over 64 MiB (W reads them when asked), symbolic links, and these folders and files, which are big and change all the time or hold secrets: `.git`, `target`, `node_modules`, `.ssh`, `.gnupg`, `.env`, `*.key`, `*.pem`, `id_rsa`, `id_ed25519`. The list of ignored patterns can be configured with `index_ignore` in `config.toml` or on the setup screen (F12, page 4, E). Removing secret patterns copies them into the index. Files on a remote machine, in an archive or on a cloud mount are not indexed.

The index is a copy of the words of the files, kept in Xylem's cache (`~/.cache/xylem/index`, in a folder only you can read; `%LOCALAPPDATA%\xylem\cache\index` on Windows) until you delete it with Alt+N, or delete that folder. An index that cannot be read (damaged, or of another version of Xylem) is said in the question, its files are read instead, and Alt+N makes it again.

### A whole query: SELECT

When what is typed at **W** starts with `SELECT` (or `WITH`), it is a whole query and not a condition: the list stays as it is, and the answer opens as a [table](tables.md) in the viewer. The files of the list are the table `files`, with the columns above. **Ctrl+W** gives the query only the tagged files.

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
| `contains()`, `words()` | a condition of its own; asks before reading; a file left out is no result | a value, anywhere in the query: 1, 0, or `NULL` for a file left out; reads with no question, except on another machine (see below) |
| `lines()`, `sha256()` | | the number of lines of a text file, and the SHA-256 of any file: see [below](#a-whole-query-select). Each reads its file whole |
| `type` | read when the condition needs it | the same: each file is opened only if the query uses the column. Off this machine's disk (inside an archive, on another machine, on a cloud mount) no file is opened, and the type is what the name alone tells |
| `owner`, `group_name` | | the user and the group that own the file, as `ls -l` shows them: `GROUP BY owner`, `owner <> 'root'`. Asked of the disk for each file, only if the query uses them. `NULL` off this machine's disk, and on Windows. The group is `group_name` because `group` is a word of SQL |
| `tagged` | `NOT tagged` | the same; shown as 1 or 0 |
| `top` | | the top folder: the name of the folder right below where the list starts (the folder, the branch, or the root of the tree in Showall) that the file is under, at any depth; `.` for a file of that starting folder itself. `GROUP BY top` adds up each first-level folder with all its subfolders |

[`contains('text')`](#inside-the-files-contains) and [`words('a b')`](#whole-words-and-an-index-words) look inside the files as in a condition, and can go anywhere in a query:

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

For the questions most people ask, there is no SQL to write: **Alt+V**, then **Q**, lists the ready-made queries by what each one answers. **Enter**, or the key beside it, runs the query over the list. **E** puts its SQL in the prompt of W instead, to change before running: `LIMIT 20` into `LIMIT 50`, or `365` days into `90`.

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

Asking a disk questions in SQL is an old idea. In the early 2000s Microsoft planned WinFS, a relational store over NTFS built on the SQL Server engine, for the Windows release then called Longhorn; it was taken out of that release in 2004 and cancelled in 2006. The author's interest in the subject comes from there. Xylem takes the part of the idea that needs no new file system: the files stay where they are, and a SQL condition picks among those already read.

## The search box (P)

**P** opens a search box over the screen, and **Ctrl+P** opens it on the tagged files. It finds files by the words in them, without a SQL condition.

Typing a condition there, such as `ext = 'exe'`, looks for those words inside
the files; the box says so and points to **W**, where a condition goes.

As you type words, files matching them appear as you type:
- Words match whole words, and the last word uses prefix search while typing (`fatura mar` looks for `fatura mar*`).
- When a branch has an index (**Alt+N**), results from indexed files appear instantly.
- If there are unindexed files, the status line says how many unindexed files and bytes there are. They are only read with explicit confirmation (press **Alt+R**, or **Enter** when there are no indexed results yet).
- Each result shows its tag indicator (`*`), file name, directory, modification date, and a clean snippet (~80 characters, free of controls and bidirectional overrides) from the first line matching the query.
- Keys inside the search box:
  - **↑ / ↓**, **PgUp / PgDn**, **Ctrl+Home / Ctrl+End**: navigate the results list.
  - **Enter**: goes directly to the selected file in the file window and closes the search box.
  - **Ctrl+V**: opens the file in the viewer directly at the line of the snippet.
  - **Ctrl+T**: toggles the tag on the selected file directly in the search box.
  - **Alt+R**: asks and starts reading unindexed files.
  - **Esc**: cancels reading unindexed files, or closes the search box.
