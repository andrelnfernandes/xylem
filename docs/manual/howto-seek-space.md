# See and free the space the indexes take

This lists the indexes kept by seeK, with what each takes, and deletes one.

## Steps

1. In the tree, press `K` to open the seeK box.
2. Press Alt+N. The indexes open, one line for each: an index of words with
   its size, a catalog of a disk with its count of files, and the date
   each was made. Here `W` and `F` make one of each first.
3. Move to the index to delete and press Del. Xylem asks: `Delete the index
   of the words of /home/user/projects? (it can be made again)`.
4. Press `Y`. The footer says `The index of /home/user/projects was
   deleted`, and its line goes.

![The four steps: K, Alt+N with W and F making an index and a catalog, Del on the index, and Y deleting it](../screenshots/howto-seek-space.gif)

Deleting an index frees its space and nothing else: no file of the folder is
touched. seeK then reads the files again, as it did before the index.

## How much space

An index of words takes space in proportion to the text of the files it
covers. Measured on Linux, with the default `index_ignore`:

| Folder | Files | Index | Made in | Updated in |
|---|---|---|---|---|
| the source of Xylem (148 MB, about 9.3 MB of it text) | 19,810, of them 3,505 text | 3.9 MB | 1.1 s | 0.3 s |
| the home folder of the author | 949,174, of them 447,112 text | about 1 GB | 6 min 21 s | 12 s |

A catalog of a disk takes about 60 bytes a file: 110 MB for 1.8 million
files.

The indexes are kept in Xylem's cache, in folders only you can read:

| | Linux, macOS, BSD | Windows |
|---|---|---|
| Indexes of words | `~/.cache/xylem/index` | `%LOCALAPPDATA%\xylem\cache\index` |
| Catalogs | `~/.cache/xylem/catalog` | `%LOCALAPPDATA%\xylem\cache\catalog` |

Outside Windows, `XDG_CACHE_HOME` moves `~/.cache`. Deleting those folders
deletes every index; Alt+N then lists none.

The top line of the indexes counts them: `1 index kept in Xylem's cache`.

See also: [an index](sql.md#the-space-an-index-takes),
[indexing a folder](howto-seek-index.md),
[finding what fills the disk](howto-disk-space.md).
