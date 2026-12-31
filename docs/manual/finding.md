# Finding files and folders

Xylem has several ways of finding things. Each answers a different question,
and they fall into three groups: going to one place, filtering the list, and
looking inside the files.

| You want | Key | What you get |
|---|---|---|
| *That* folder, by pieces of its name | `\|` in the tree | the tree cursor goes there ([Fuzzy find](fuzzy.md)) |
| *That* file of the list, by pieces of its name | `\|` in the file window | the file cursor goes there ([Fuzzy find](fuzzy.md)) |
| A path you know, level by level | `\` or `/` | the tree cursor follows what you type ([Treespec](treespec.md)) |
| The next name starting with a letter | Shift+letter | the cursor goes there ([The tree window](tree.md)) |
| The files with this name, date or size | `F` | the list shows only them, until changed ([Filespec](filespec.md)) |
| The files with these words in their name or text, or that meet a condition | `K` | the results as you type; Enter makes them the list ([seeK](sql.md)) |
| The tagged files with this text in them | Ctrl+S | the others are untagged ([Searching tagged files](search.md)) |

## Going to one place

**Fuzzy find** (`|`), **Treespec** (`\`, `/`) and **Shift+letter** move the
cursor, and change nothing else. Use `|` when you remember a piece of the name
but not where it is; Treespec when you know the path; Shift+letter to jump
within the folder you are in.

## Filtering the list

**Filespec** (`F`) and **seeK** (`K`) decide which files the file window
shows, and the filter stays until you change it: the title of the window
shows it. `F` is for names, dates and sizes; seeK for words in the name or
the text, or a SQL condition on anything Xylem knows of a file. They apply
together, and Ctrl+T then tags all the files that passed.

seeK looks in the folder and its subfolders, reading from the disk those not
logged yet; Tab in its box changes that to this folder, the list, the tagged
files or the whole disk. Enter makes the results the list. A catalog of the
disk (Alt+N in the box) makes the whole disk answer in seconds.

## Looking inside the files

**seeK** (`K`) reads the text of the files by itself, and is instant on a
branch indexed with Alt+N in its box: words find files by name or text, and
`content LIKE '%text%'` is part of a condition. **Ctrl+S** searches the
tagged files for a piece of text and untags those without it, and Ctrl+V then
shows each match.

Step by step: [finding files by words](howto-seek-words.md),
[indexing a folder](howto-seek-index.md) and
[searching the whole disk](howto-seek-disk.md). An index takes space in
Xylem's cache, about 40% of the text it covers:
[the measures](sql.md#the-space-an-index-takes).

Both read UTF-8, UTF-16 and Windows-1252. They differ in what they leave:
seeK makes the files found the list and tags nothing; Ctrl+S stays in the
list you have, takes the tags off the files without the text, and keeps the
text for **Space** in Ctrl+V. Ctrl+S also searches for bytes (hex).

## Tagging what was found

Every one of these ends in tags when you want to act on many files:

- `|`: Ctrl+T tags the chosen result; Alt+T tags the list.
- `K`: Ctrl+T in the box tags the chosen result; after Enter, Ctrl+T tags the
  whole list.
- `F`: Ctrl+T tags every file that passed.
- Ctrl+S keeps tagged only the files that have the text.

Then Ctrl+C, Ctrl+M, Ctrl+D and Batch act on the tagged files. See
[Tags](tagging.md).
