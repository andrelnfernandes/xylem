# Do something with the files seeK found

This finds the JPG files larger than 1 MB under `~/projects`, puts them in
a zip, and writes a CSV file with the name and size of each.

## Steps

1. In the tree, put the cursor on `projects` and press `K`.
2. Type `ext = 'jpg' AND size > 1000000` and press Enter. The file window
   lists the 12 files found.
3. Press Ctrl+T. The 12 files are tagged.
4. Press Ctrl+F5, type `big-photos.zip` and press Enter. The footer says
   `Archived 12 files into /home/user/projects/big-photos.zip`.
5. Press Ctrl+B, type `big-photos.csv` and press Enter. Xylem asks for a
   line to write for each tagged file.
6. Type `%N;%S` and press Enter. The footer says `Wrote 12 lines to
   /home/user/projects/big-photos.csv`.

![The six steps: the condition and Enter, Ctrl+T, Ctrl+F5 making big-photos.zip, Ctrl+B naming big-photos.csv, and the line %N;%S writing it](../screenshots/howto-seek-use.gif)

`big-photos.csv` then has one line per file, such as `DSC_01.jpg;1777400`.
In the line, `%N` is the name and `%S` the size; in lowercase (`%n`, `%s`)
they come out quoted for the shell. [Batch](execute.md#batch-ctrlb) lists
the others: the path, the folder, the name without extension.

## Other things to do with them

The list of seeK is a file list like any other. With the files tagged:

| To | Press |
|---|---|
| copy them to a folder | Ctrl+C |
| copy them keeping their folders | Alt+C ([how](howto-copy-with-paths.md)) |
| move them | Ctrl+M |
| delete them, or send them to the trash | Ctrl+D |
| rename them with a counter | Ctrl+R ([how](howto-rename-mask.md)) |
| use them in a shell command | Alt+X, then Alt+O types them ([how](howto-terminal-tagged.md)) |
| write a script with one command per file | Ctrl+B, a name ending in `.sh`, and a line such as `convert %f %b.png` |

Esc goes back to the folder, without the search; the tags stay.

See also: [seeK](sql.md), [tags](tagging.md),
[picking files with a condition](howto-sql-filter.md).
