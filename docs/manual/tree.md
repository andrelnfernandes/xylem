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
| Enter or Tab | go to the file window, logging the directory first if it is not yet, as → does (Tab switches windows in [split screen](split.md)) |

In the tree, a `+` on the connector (`├─+`) marks a collapsed directory that has
subdirectories, and a `?` (`├─?`) one not logged yet, whose subdirectories are
not known.

## Logging

A directory is read only when you ask for it. Moving the cursor to one that is
not logged shows `Not logged` in the file window, and →, `+` or Enter logs it. At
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

Within one disk, Graft is one rename: it takes the same time for ten files as for a million, and either all of the branch moves or none of it.

It is refused when the destination is inside the branch itself (through a link too), when the name is already in use there (nothing is ever replaced, and two folders are never merged), on the root of the tree, on a remote machine and inside an archive. The tags of the files in the branch are lost, as in a rename.

### To another disk

A rename does not reach another disk, so there Graft copies the branch and then deletes the original. The question says so before anything starts:

```
Another disk: copy 1,204 files (3.1 GiB) to /mnt/data/core and delete the original?
```

With `Y`, the steps are these, and the line of progress names the one going on:

1. The branch is copied to a hidden folder next to the destination (`.core.xy-<number>.tmp`), with the permissions and the date of each file; links are copied as links. Esc stops it.
2. With all of it copied, each file is checked, and the original is read again: if anything in it changed meanwhile, the Graft stops. Then the hidden folder takes the name of the branch.
3. Only then the original is deleted.

If the copy fails or is stopped (steps 1 and 2), what was copied is deleted and the branch stays where it was, whole: `Graft stopped, nothing was moved`, and the reason. From step 3 on the copy is complete at the destination; an error or an Esc there leaves part of the original in place, and the message says where.

Before asking, Graft refuses a branch it could not copy whole: one with a pipe, a socket or a device in it, with another disk mounted inside, with a folder that cannot be read, larger than the room free at the destination, or on a cloud mount (rclone), where the files are better moved with Alt+M.

A copy is not a rename in what it keeps. The owner and the group of the files become yours, extended attributes and ACLs are not copied, and files that were hard links of one another become separate files. If Xylem is killed during the copy, the hidden folder stays at the destination, and the original is whole.

### Graft or Move

[Move](copy-move.md) takes files, never a directory: a folder goes to another place either whole, by Graft, or file by file, by a Move of the files in it.

| | Graft (Alt+G) | Move with paths (Alt+M) |
|---|---|---|
| What moves | the directory itself, with everything in it | the tagged files; their folders are created again at the destination |
| Another disk | copies the whole branch, checks it, then deletes the original | copies each file and deletes it at once |
| Stopped halfway, on another disk | nothing moved: the copy is undone | the files done are at the destination, the rest where they were |
| A name in use at the destination | refused: nothing is merged | asks, file by file, what to do |
| What stays behind | nothing | the folders, now empty |
| Files not logged, empty folders | go along | stay: only tagged files move |

Graft is enough whenever the branch goes as one piece to a place where nothing has its name, on the same disk or on another. Move is needed to merge the branch into a folder that already exists, or to take only some of its files: tag them (Ctrl+F7 tags the branch, after `*` has logged all of it), move them with their paths (Alt+M), and then remove the folders left empty with Prune (Alt+P), which also deletes any file that did not move: look at the branch first.

See also: [the file window](files.md), [the keys in effect](keys.md).
