# Permissions and dates

## Permissions (A)

`A` changes the permissions of the file under the cursor (Ctrl+A: of the
tagged files), in octal (`644`, `755`) or as `chmod` takes them (`u+x`,
`go-w`, `a=r`), with several changes separated by commas: `u=rwx,go=rx`.

- **Who:** `u` the owner, `g` the group, `o` the others, `a` all three.
- **What:** `+` adds, `-` takes away, `=` sets exactly. `r`, `w` and `x`; `X` is
  `x` only for a directory or for a file somebody can already run; `s` is
  set-user-id or set-group-id, and `t` the sticky bit. `g=u` gives the group
  what the owner has.
- **Nobody named** (`+x`) is for all three, less what your umask holds back,
  as in `chmod`: with a umask of 022, `+w` lets only the owner write.
- **Each file starts from its own permissions:** `u+x` on tagged files adds
  that one bit to each and leaves the rest of each as it was.
- **A wrong text is refused whole**, before any file changes. Symbolic links
  are skipped.

The answers were checked against GNU `chmod` on Linux. As there, `=` on a
directory keeps its set-id bits unless they are named.

On Windows, `A` edits the attributes R, H, S and A: `RA` sets
exactly those, `+H -A` turns some on or off. The file list shows them as
`r-sa`. See [Windows](windows.md).

## New date (N)

`N` changes the modification date of the file or directory (Ctrl+N: of the
tagged files). The prompt comes filled with the current date in your format;
it also accepts `now` and `today`. With only the date (no `HH:MM`), each file
keeps its own time of day. Symbolic links are skipped (the date would change
that of the file they point to).

The date offered is the clock's, shown as selected: what you type replaces
it and Backspace clears it, and an arrow, Home or End lets you edit it.

The date format is set on page 1 of the [configuration](configuration.md).
