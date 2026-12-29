# Copy and Move

`C` copies and `M` moves the file under the cursor; Ctrl+C and Ctrl+M the
tagged files; Alt+C and Alt+M the tagged files recreating their paths. The
prompt asks for the destination.

## The destination

A directory (relative to the directory under the tree cursor, absolute, or with
`~`) or, for a single file, a new name. With the screen
[split](split.md), the other window's directory is suggested. **F2** opens a
tree to [pick the folder](picker.md); **↑** opens the earlier destinations
as a [list](execute.md#history).

**Tab** completes the name of a folder from what is typed (case ignored), and
each Tab after it goes to the next folder at that level (Shift+Tab, the one
before); Log does the same.

Without a split, the prompt opens empty, as in [Log](treespec.md), and the
list of **↑** has the same places: the folders copied or moved to and those
logged, the last one at the bottom. Enter on an empty prompt does nothing.

**F11** brings a [bookmark](bookmarks.md) into the prompt.

A destination folder that does not exist yet is created after you confirm.

## With or without paths

Ctrl+C / Ctrl+M put all the tagged files straight into the destination. Alt+C /
Alt+M recreate each file's path there; where that path starts depends on the
mode. For `/home/me/proj/src/ops/mod.rs`, listed from `src/ops` (the list's
root: the current directory, the Branch root, or the root of the tree in
Showall), copied to `dest`:

| Mode | Result | |
|---|---|---|
| Full | `dest/home/me/proj/src/ops/mod.rs` | from the root of the disk (default) |
| Tree | `dest/src/ops/mod.rs` | from the root of Xylem's tree (here `proj`) |
| Current | `dest/ops/mod.rs` | from the list's root, its name included |
| Relative | `dest/mod.rs` | only what is below the list's root |

At the prompt, **F6** switches between with and without paths and **F7** cycles
the modes; both show in the prompt itself. The starting mode is `copy_paths`
(page 4 of the [configuration](configuration.md)). Inside an archive, paths
start at most at the archive's root.

## How long is left

While a copy or a move runs, the footer shows the bar, the percentage and the
bytes, and after two seconds of work the rate and the time left:
`12.0 MiB/s  1:25 left`.

- **The time left** counts a cost per byte and a cost per file, both taken from
  the last ten seconds of work: many small files after a large one are not
  promised at once, and a slower link shows within seconds.
- **The rate** shows only while bytes are being copied. A move inside one disk
  renames the files and copies nothing: it has a time and no rate.
- **The wait for an answer** (the file already exists) is not counted.
- **On a narrow screen** the rate goes first and then the time, so the rest of
  the line stays as it was.
- **A large file on a local disk** starts fast, while the system holds it in
  memory, and slows down when it is written: the first estimates are short.

## When the file already exists

Xylem asks **Yes** / **No** / **All** / **Skip all**, showing the size and date
of the new file and of the existing one, and whether the existing one is newer
or older, larger or smaller. `Esc` cancels the whole operation.

## Safety

The copy is made to a temporary file that only replaces the destination at the
end: cancelling or an error never leaves a half-written file. Permissions and
modification time are preserved, and symbolic links are copied as links.
Moving across disks copies and then deletes.

See also: [tags](tagging.md), [archives](archives.md) (Copy extracts from them).
