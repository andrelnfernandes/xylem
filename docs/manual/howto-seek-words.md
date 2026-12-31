# Find files by the words in them

This finds the files under `~/projects` that mention `landlock`, in their
name or in their text, then keeps only the large ones with a condition.

## Steps

1. In the tree, put the cursor on `projects` and press `K`. The seeK box
   opens, looking in the folder and its subfolders.
2. Type `landlock`. The files that have a word starting with it appear as
   you type, each with the first line where it was found.
3. Press Ctrl+U and type `words('landlock*') AND size > 50000`. The same
   search, now as a SQL condition, with a size added.
4. Press Enter. The file window lists the files found.

![The four steps: K on projects, landlock typed with the 2 files it finds, the condition with words() and a size, and Enter listing the 2 files](../screenshots/howto-seek-words.gif)

The title of the file window shows the search: `seeK: words('landlock*') AND
size > 50000 · in ~/projects and subfolders (2)`. Esc goes back to the
folder, without the search. `K` opens the box again with the same text, to
change it.

## Words or a condition

What is typed is read as words unless it has `=`, `<`, `>`, `!`, a
parenthesis or a text in quotes. The line in the box starts with `Words ▸`
or `SQL ▸`, and the row `↳` under it says how it was read.

| Typed | Finds |
|---|---|
| `landlock` | files with `landlock` in the name, or a word of the text that starts with it |
| `landlock seccomp` | files with both words, each in the name or the text, in any order |
| `words('landlock*')` | the same as `landlock` for the text, inside a condition |
| `content LIKE '%Landlock::new%'` | files whose text has that piece, anywhere in a word |

Case and accents do not count: `acao` finds `Ação`.

## What is read

With no [index](howto-seek-index.md), the box reads the text of every file
the rest of the condition leaves open, once you stop typing. The row
`Text` counts them: `○ 93 files read from the disk, no index here`. Esc
stops the reading and keeps what was found.

Binary files are not read, and so are not found by their text: a zero byte
in the first 8 KiB makes a file binary. PDF and Office files are binary
here: the condition reaches them by their metadata (`title`, `author`,
`pages`), not by their text. Files over 256 MiB and symbolic links are not
read either.

## When it does not do what you expect

- **`No column "landlock"`.** A word was put in a condition without
  `words()`: `landlock AND size > 50000` reads `landlock` as a column.
- **A file you know has the word is missing.** It may be binary, a PDF, or
  outside the place in the row `Where`. When nothing is found, the box says
  how many files were not read, and why.
- **The box asks before reading.** It asks when the files to read add up to
  more than 2 GiB, are on another machine, or are on the whole disk.

See also: [seeK](sql.md), [an index of words](howto-seek-index.md),
[using what seeK found](howto-seek-use.md).
