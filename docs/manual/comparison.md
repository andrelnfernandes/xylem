# Comparisons

## A thank-you

I have used some flavor of XTree since the 1990s, and I have had a paid
ZTreeWin license since 2013. To me, ZTreeWin is still the best text-mode file
manager there is: fast, predictable, entirely driven by the keyboard, and built
around a way of working (log the tree, tag across whole branches, act on the
tags) that no other file manager has matched. Kim Henkel has kept the XTree way
alive on Windows for decades, and Xylem would not exist
without that work.

Xylem is not meant to replace ZTreeWin. It started because I wanted the same
way of working on Linux. It is open source and built on Linux first. It also
builds for Windows, because Rust makes that easy, but that is not a goal of
mine: on Windows, ZTreeWin is well worth its license:
[ztree.com](https://www.ztree.com/), and its users'
[forum](https://groups.io/g/ZTreeWin).

The viewer reads Norton Guides, the help files of DOS and Clipper, thanks to
Dave Pearson, who worked out their format in the 1990s and has kept them
readable ever since:
[davep.org/norton-guides](https://www.davep.org/norton-guides/).

## Other file managers for the terminal

There are many good file managers for the terminal, and most people who try
Xylem already use one. This is how they differ, as fairly as I can put it.
Checked against each project's own documentation in November 2026; these
programs change fast, so if something here is out of date, please open an
issue.

| Program | Layout | Known for |
|---|---|---|
| ranger | three columns (parent, current, preview) | vi keys, previews through scripts, Python to extend it |
| lf | three columns, like ranger | one small binary, fast, shell commands as its extension |
| yazi | three columns | speed (everything asynchronous), image previews, Lua plugins with a package manager, SFTP built in |
| superfile | several panels side by side | a modern look, image previews, themes |
| nnn | one list | tiny and fast, a selection across directories, a disk usage mode, many plugins |
| Midnight Commander (mc) | two panels | the classic: its own viewer and editor, SFTP and archives as folders, the results of Find file in a panel |
| vifm | two panels | vim keys and commands, the results of `:find` as a list to work on, a tree view |
| broot | one tree that fits the screen | fuzzy search over the whole tree, sizes, a staging area to act on files from many folders |
| far2l | two panels | Far Manager for Linux, with its plugins: SFTP, SMB, NFS, WebDAV and S3 (NetRocks), a hex editor, Python scripts |

**What sets Xylem apart.** The tree is read into memory, and one key lists
the files of a whole branch, or of everything read, in one list (Branch,
Showall), narrowed by name, date and size (Filespec) or a SQL condition
(seeK, `K`), with the bytes that match and those tagged counted as you go. Tag what
you want there and copy, move, rename or delete it all at once. Several of
the programs above can put files from many folders in one list too (mc's
panelize, vifm's custom views, yazi's search results, broot's staging area),
or keep a selection across folders (nnn, yazi); in Xylem that
list is how you work all the time, not the result of a search. Besides that, nothing else
here has in the same program:

- tables with a SQL filter for spreadsheets, CSV, SQLite (with `JOIN`) and
  Parquet, and their records turned into a script, a page or a database
  (Batch). A yazi plugin built on DuckDB shows a preview and a summary of
  CSV and Parquet files, with no filter, query or export;
- reports on files you don't trust: the macros, remote templates and hidden
  text of Office documents, the protections and signs of packing of
  executables, the names to check in a patch, with nothing in them run;
- duplicate files and folders, even on Google Drive without downloading them;
- comics read panel by panel, and PDFs read in Rust by a process that, on
  Linux, the kernel shuts in before it reads a byte of the file;
- a built-in terminal whose tree follows the shell's `cd`;
- files from outside treated as hostile everywhere, with a limit on
  everything read ([Security](security.md)).

**Where the others are ahead.** Image previews in more terminals and of more formats (yazi, superfile,
ranger): Xylem draws PNG, JPEG, GIF, WebP and BMP with the terminal's graphics
only in Kitty and Ghostty, and in half blocks elsewhere. A
plugin system and the plugins already written for it (yazi, nnn, ranger, lf,
far2l): Xylem has none, only eXecute and Batch. vi keys from the start
(ranger, lf, yazi, vifm), where Xylem has its own one-letter commands. Years of
use by many people, and macOS builds that are tested, where Xylem is new and
tried on only two Macs (one Intel, one Apple silicon).

## Names

Xylem is an independent project, written from scratch. It is not affiliated
with, endorsed by or connected to Zedtek, Inc. (ZTreeWin), to the owners of
XTree, or to the authors of the other programs named on this page, and it
contains no code from any of them. Their names are mentioned only to describe
what inspired Xylem and how it compares. XTree, ZTree and ZTreeWin are
trademarks of their respective owners.
