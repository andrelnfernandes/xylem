# Pick files with a SQL condition

This lists the JPG files larger than 1 MB anywhere under `~/projects` and
tags them, ready for Copy, Move or Delete.

## Steps

1. In the tree, put the cursor on `projects` and press `K`. The seeK box
   opens, looking in the folder and its subfolders.
2. Type `ext = 'jpg' AND size > 1000000`. The files that meet it appear as
   you type.
3. Press Enter. The file window lists them, in Branch.
4. Press Ctrl+T. The files in the list are tagged.

![The four steps: K on projects, the condition typed with the 12 files it finds, Enter, and the 12 files tagged with Ctrl+T](../screenshots/howto-sql-filter.gif)

The title of the file window shows the search: `seeK: ext = 'jpg' AND
size > 1000000 · in ~/projects and subfolders (12)`. Esc goes back to the
folder, without the search; the tags stay. `K` opens the box again with the
same condition, to change it.

## Writing the condition

The condition is what follows `WHERE` in a SQL query. Text goes in single
quotes, and numbers are written whole.

| To keep | Condition |
|---|---|
| files changed in the last week | `age_days < 7` |
| Markdown and text files | `ext IN ('md', 'txt')` |
| names that start with `report` | `name LIKE 'report%'` |
| names such as `log-2026.txt`, by a regular expression | `name REGEXP '^log-[0-9]{4}'` |
| files not tagged yet | `NOT tagged` |
| files that contain a text | `content LIKE '%invoice%'` |

[A SQL condition](sql.md#a-sql-condition) lists the columns.

## When it does not do what you expect

- **`No column "jpg"`.** The text was typed without quotes. `ext = jpg`
  compares two columns; `ext = 'jpg'` compares with the text.
- **Nothing is found.** The box says which part of the condition no file
  meets, and what the list leaves out (hidden files, the filespec).
- **Files you expected are missing.** Look at the row `Where`: Tab changes
  where the box looks (tagged, the list, this folder, folder and
  subfolders, the whole disk), and F2 picks another folder.
- **`content` asks before running.** It asks only when the files to read
  add up to more than 2 GiB, or are on another machine.

See also: [Filespec](filespec.md), [tags](tagging.md),
[copying with paths](howto-copy-with-paths.md),
[finding files by words](howto-seek-words.md),
[using what seeK found](howto-seek-use.md).
