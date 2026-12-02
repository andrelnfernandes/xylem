# JFC: comparing two files

`J` in the file window shows two files side by side, the older version on the
left and the newer on the right, scrolling together. Lines only on the left are
red, lines only on the right are green, and in a line that changed the part
that changed is highlighted. It only looks: nothing is merged, edited or
saved. For folders, use [Compare](compare.md) (`C`).

It is the lowercase `j`. A capital letter in the file window jumps to the name
that starts with it, as for every other letter command.

## Which files

`J` picks the two files with the first of these rules that fits:

1. **Two files tagged.** With one, or more than two, tagged, `J` says "Tag two
   files to compare them, or use J on one" and goes on with rules 2 and 3 for
   the file under the cursor. With exactly two, they are compared, the one
   with the older modification date on the left. They may be in different
   directories (Branch, Showall). Both must be regular files (or, on this
   disk, links to one): a FIFO or a device is refused with "NAME is not a
   file", as is one under the cursor.
2. **Split screen** ([F8](split.md)). The file under the cursor is compared
   with the file of the same name in the other window's directory, the current
   one on the left. If the other window shows the same directory on the same
   disk, that would be the file itself, so this rule is skipped.
3. **Otherwise** a prompt asks for the other file, filled in with the current
   directory. **F2** opens the [picker](picker.md), which here accepts files.
   The prompt takes a path on this disk only: when the window shows a remote
   machine or the inside of an archive, the path you type is a file on this
   disk, and the prompt says so. A path that does not exist, or is not a file,
   is reported and the prompt stays.

Each side is read the way **V** reads it: the detected text encoding, `.gz`,
`.xz`, `.zst` and `.bz2` files decompressed, files inside an archive, files on
a remote machine. Both files are read whole, up to the viewer's size limit
(below), before the comparison opens: on a slow network this takes a moment,
and Esc cannot stop that read.

## The screen

A header for each side with its name, size and date (and the encoding, when it
is not UTF-8), the lines with the numbers of each file (a side with no line
there shows a filler), and a status line: how many differences, and how many
lines were removed (`−`), added (`+`) and changed (`~`).

While the diff is worked out, which happens in the background, both texts show
without alignment and the status says `Comparing…`.

The mouse does nothing in the comparison, the wheel included: scroll with the
keys.

## Keys

| Key | What it does |
|---|---|
| Up, Down, PgUp, PgDn, Home, End | scroll both sides together |
| Left, Right | pan sideways (not with wrap on) |
| `}` | next difference |
| `{` | previous difference |
| Tab | moves the focus to the other side |
| `S` | swaps the sides |
| `O` | tries the next text encoding on the side in focus |
| `W` | wraps long lines (the columns stay aligned line by line; Up, Down, PgUp and PgDn then move by screen line, so a line taller than the screen can be read whole) |
| `F`, `B` | search forward or backward, in both sides, starting from the side in focus |
| Space | next match, in the same direction as the last search |
| `+`, `-` | next match, forward or backward |
| Esc | stops a comparison that is still running; Esc again closes the view |

The search works as in [the viewer](viewer.md#searching) and looks at both
sides. Inside the search prompt, F3 flips the direction, as there.

## What the status says

- **Comparing…**: the diff is still being worked out.
- **Files are identical (N lines)**: both sides were read whole and their
  bytes match: the bytes as read, so a `.gz` side is matched decompressed.
- **Same text; the bytes differ (BOM, final newline or encoding)**: the lines
  match, but the files do not: one has a byte order mark, or a newline at the
  end that the other lacks, or the same text in another encoding (UTF-8 and
  CP1252, say). Nothing is marked, since every line is the same.
- **Identical except line ends (CRLF/LF)** or **Identical except trailing
  spaces**: the only differences are those, and they are still marked. Spaces
  at the end of a line that changed stay visible.
- **(approximate: took too long)**: the diff hit its time limit. What it shows
  is correct, but the changed blocks may be larger than they need to be. It
  never says "identical" in this case.
- **(compared up to line N: a side was cut)**: a side was bigger than the
  limit (below) and only its beginning was read. The comparison stops at the
  last line read of the cut side; the rest of the other side is not shown as
  added, and the files are never called identical. **(compared up to lines N
  and M: a side was cut)** is the same when the two sides stop at different
  lines and it is not clear which one was cut (both were, say). A side read
  up to the limit exactly counts as cut, since the file may go on.
- **Binary files are identical (N bytes)** or **Binary files differ at byte N
  (sizes A and B)**: if either side opens as hex, the files are compared byte
  by byte, with no lines, as they are stored: a compressed file is not
  decompressed here. Esc stops it (`Comparison stopped (at byte N)`).
- **Comparison stopped**: Esc stopped a diff before it finished; Esc again
  closes the view.
- **Cannot compare: …**: a side could not be read (the reason follows).
- **Not found**: the search found nothing.
- **Nothing to search in a byte comparison**: `F` and `B` have nothing to look
  at there.
- **Search stopped (took too long): Space continues**: a search that took
  more than 300 ms in one step stops, and Space goes on from there.

Control characters and text-direction characters are shown as `·`, as in the
viewer, so a change that would hide in them still shows. For the same reason,
log files are compared by their raw text: their escapes show as `·`,
and two logs that differ only in colors are different. Tables (CSV, SQLite and
the like) are compared as text, or as bytes if they open as hex, never as
tables.

## Limits

The files are treated as hostile, so everything is bounded.

- **Size:** each side is read up to `viewer_max_size` (**L** on page 2 of the
  [configuration](configuration.md)); a remote file up to the viewer's limit
  for those. A bigger file is compared only at its beginning, and the header
  says so. The window-by-window reading the viewer uses for big text files
  does not apply: the diff needs all the lines.
- **Time:** the diff gets 3 seconds. After that it finishes with a correct but
  less tight result and says `approximate`. Esc stops it earlier.
- **Lines:** up to 1,000,000 lines per side; the rest is not compared and the
  status says where it stopped.
- **Words:** the highlight of what changed inside a line is only done for
  lines of up to 10,000 characters; a longer line is marked whole.
- **Search:** each step of a search gets 300 ms.

## What it does not do

- Merge, edit, apply changes or save a patch.
- Compare folders: that is [Compare](compare.md) (`C`).
- Compare three files.
- Ignore white space as an option: it only tells you when that is the only
  difference.
