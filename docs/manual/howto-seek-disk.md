# Search the whole disk with a catalog

This makes a catalog of the disk, then finds every `.mp4` file on it, in
folders outside the tree as well.

## Steps

1. In the tree, put the cursor on `projects` and press `K`.
2. Press Alt+N, then `F`. Xylem walks the disk `projects` is on, from its
   top, and keeps the name, size, dates and owner of every file. A line
   is added to the indexes: `Files of the disk /home`, with its count of
   files and the date.
3. Press Esc, then Tab. The row `Where` moves to `the whole disk`.
4. Type `ext = 'mp4'`. The results come from the catalog first; the line
   under `Where` then says the disk was checked: `/home · checked the disk
   since the catalog of …: 33 folders, 0 new files`.
5. Press Enter. The results are outside the tree of the window, so the box
   asks whether the top of the disk becomes the tree. Press Enter again:
   the file window lists the files.

![The five steps: K on projects, Alt+N and F making the catalog, Esc and Tab to the whole disk, ext = 'mp4' found from the catalog, and Enter twice listing the 2 files](../screenshots/howto-seek-disk.gif)

When the top of the disk becomes the tree, what was logged before is
dropped, the tags included. Esc at the question keeps the tree as it was.

## With and without a catalog

Without a catalog, seeK on the whole disk walks every folder at each search,
which takes about as long as `find /`. With one, the results of the catalog
come in seconds, and the walk then runs as before, to add what is new and
take out what is gone. When the walk ends, the answer is the same either
way.

The catalog takes about 60 bytes a file in Xylem's cache
(`~/.cache/xylem/catalog`). On a Linux disk of 1.8 million files it took
about 20 seconds to make and 110 MB. It holds names, sizes, dates and
owners, not the text of the files: a search for words on the whole disk
still reads the files, and asks first.

The catalog is not updated by itself. Enter on its line in the indexes
(Alt+N) makes it again.

## When it does not do what you expect

- **No `the whole disk` in the row.** On another machine, inside an archive
  and on a cloud mount, seeK does not search the whole disk.
- **A file you just made is missing at first.** The catalog does not have
  it; the walk finds it a moment later.
- **Hidden files are missing.** The walk leaves them out while hidden files
  are not shown in the tree.

See also: [the whole disk](sql.md#the-whole-disk),
[a catalog of the disk](sql.md#a-catalog-of-the-disk),
[the space the indexes take](howto-seek-space.md).
