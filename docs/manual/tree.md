# The tree window

The tree shows the directories that have been logged (read into memory). The
file window below it lists the files of the directory under the cursor.

## Moving around

| Key | What it does |
|---|---|
| ↑ ↓ PgUp PgDn Home End | move the cursor |
| → or `+` | log the directory, if it is not yet, and expand it: its files show, and its subdirectories are listed, not logged |
| ← | collapse it (or go to the parent) |
| `-` | release the branch from memory: what was read in it is dropped, tags included, and the directory is left not logged |
| Backspace | go to the parent directory |
| Space | down one line |
| Shift+letter, 0–9 | next directory starting with it |
| `\` or `/` | [Treespec](treespec.md): go to a directory by typing its path |
| Enter or Tab | go to the file window (Tab switches windows in [split screen](split.md)) |

In the tree, a `+` on the connector (`├─+`) marks a collapsed directory that has
subdirectories, and a `?` (`├─?`) one not logged yet, whose subdirectories are
not known.

## Logging

A directory is read only when you ask for it. Moving the cursor to one that is
not logged shows `Not logged` in the file window, and → or `+` logs it. At
start, and with `L`, the root is logged and expanded; its subdirectories are
not. Going to a directory by its path ([Treespec](treespec.md)) logs it too.

`*` logs and expands the whole branch under the cursor; during a long log,
progress shows in the footer and `Esc` cancels. **F3** (or F2) rereads the
directory from disk. Xylem also watches the current directory of each window
and rereads it on its own when another program changes it (at most once every
half second, after any operation in progress); other directories still need F3.

`L` ([Log](treespec.md)) opens another directory in the window.

## Lists of files

- `B` (Branch): the files of the whole branch, logging it first.
- `S` (Showall): the files of everything that has been logged.
- Ctrl+S: Showall of the tagged files only. Files
  untagged in it stay listed until the list is reread (F3); with no tags left,
  all the files show again.
- `F` ([Filespec](filespec.md)): which files show, by name, date and size.
- `W` ([a SQL condition](sql.md#a-sql-condition-w)): which files show, by a condition on their name, size, date and place; `Ctrl+W` on the tagged ones.
- `P` ([search box](sql.md#the-search-box-p)): finds logged files by words as you type, showing snippets; `Ctrl+P` on the tagged ones.
- `Alt+N` ([index](sql.md#whole-words-and-an-index-words)): indexes the words of the branch's logged files, so that `words()` in W answers at once.

In Branch and Showall, `\` goes to the directory of the selected file. `B` again goes back to the
directory's own list.

## Commands in the tree

| Key | What it does |
|---|---|
| `T` / `U` / `I` | tag / untag / invert the files of the directory ([tags](tagging.md)) |
| `M` | make a subdirectory |
| `R` | rename the directory |
| `D` or Del | delete the directory, if empty ([delete](delete.md)) |
| Alt+L | Log here: make this directory the root of the tree |
| Alt+G | [Graft](#graft): move the directory, with everything in it, to another folder |
| Alt+P | Prune: delete the directory with everything in it |
| `O` or Ctrl+Z | Oops: restore what went to the trash |
| `N` | change the directory's date ([dates](attributes.md)) |
| `C` / Alt+C | [Compare](compare.md) with the other window / the whole branch |
| `A` | Avail: mounted file systems ([information](info.md)) |
| Alt+I | Info: details of the directory |
| Alt+K | sizes, file counts or percentages next to each directory |
| `Y` | copy the directory's path to the clipboard |
| `X` | [eXecute](execute.md) a shell command |
| Alt+X | the [built-in terminal](terminal.md) |
| F8 | [split screen](split.md) |
| F11 / Alt+B | [bookmarks](bookmarks.md); Ctrl+B saves one |

## Graft

Alt+G moves the directory under the cursor, with everything in it, to another place: the branch is cut from where it is and grafted where you say. It asks for the destination, which F2 picks in a tree and ↑ brings back from the places already used, and reads it as `mv` reads one:

- a folder that exists takes the branch inside it, under the same name: `core` grafted to `~/projects/harbour` becomes `~/projects/harbour/core`;
- a name that nothing has yet, in a folder that exists, is the new name of the branch: `~/projects/harbour/base` moves `core` there and renames it `base`.

A relative path starts beside the directory, so `..` is one level up. Before anything moves, Xylem shows the path the branch will have and waits for `Y`. Afterwards the cursor is on the branch in its new place, when that place is in the tree.

Graft is one rename, so it takes the same time for ten files as for a million, and either all of the branch moves or none of it. For the same reason it works only within one disk: a destination on another is refused, and nothing is copied. To take a branch to another disk, tag its files (Ctrl+F7 tags the branch) and move them with their paths (Alt+M).

It is also refused when the destination is inside the branch itself (through a link too), when the name is already in use there (nothing is ever replaced), on the root of the tree, on a remote machine and inside an archive. The tags of the files in the branch are lost, as in a rename.

See also: [the file window](files.md), [the keys in effect](keys.md).
