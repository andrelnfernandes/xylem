# Archives

## Opening an archive (Alt+F5)

Alt+F5 in the file window opens, as a tree and read-only:

- `.zip`, also `.jar`, `.war` and `.apk`;
- `.7z` (encrypted 7z archives are not supported);
- `.tar`, plain or compressed with gzip (`.tar.gz`, `.tgz`), xz (`.tar.xz`,
  `.txz`), bzip2 (`.tar.bz2`, `.tbz2`) or zstd (`.tar.zst`).

When the name says none of these, the first 512 bytes decide: a file that
starts as a ZIP opens as one, whatever its extension. Office and OpenDocument
files (`.xlsx`, `.docx`, `.pptx`, `.odt`, `.ods`), `.epub`, `.cbz`, `.whl`,
`.nupkg`, `.vsix`, `.ipa` and `.kmz` are ZIPs, so Alt+F5 shows the XML and
pictures inside, and Copy takes them out. A renamed 7z and a plain TAR
(`ustar` at byte 257) open the same way. A compressed TAR is not guessed (a
`.gz` may hold anything), and a self-extracting `.exe` is refused: its ZIP
comes after the program. Enter and View still open an `.xlsx` as a table and
an `.epub` as a book.

Navigation, [Filespec](filespec.md), Branch, Showall, tags,
[View](viewer.md), [Ctrl+S](search.md) and [Compare](compare.md) work inside
it, and [Copy](copy-move.md) (Ctrl+C and Alt+C with paths too) extracts the
files. As in XTreeGold and ZTreeWin, `E` extracts the file, `Ctrl+E` the
tagged files and `Alt+E` the tagged files with their paths: they are the same
as C, Ctrl+C and Alt+C, and the menu shows Extract in place of Edit. Outside an
archive, `E` is Edit. `Esc` in the tree closes the archive and returns to
where you were.

For safety, entries with `..` or an absolute path are ignored, and symbolic
links inside archives are never extracted.

A compressed TAR has no index, so opening one decompresses all of it. That
happens in the background: the footer shows how far it got, `Esc` cancels, and
the rest of Xylem keeps answering; the window changes when it is done. An
archive with more than 1,000,000 entries is refused.

## Creating an archive (F5 / Ctrl+F5)

Creates a `.zip`, `.tar`, `.tar.gz` or `.tgz` (according to the name you type)
with the current file or the tagged files; The prompt opens empty: F2 puts in the name offered
(the file or folder with `.tar.gz`), and on a typed name F2 [picks the folder](picker.md).
The paths inside are relative to the list's root, as with Alt+C: in a Branch,
subfolders are kept. It shows progress and `Esc` cancels; the file is written
to a temporary file and only gets its name at the end. Symbolic links are
stored as links. An existing file is not overwritten.

Before the archive gets its name, Xylem reads it back from the disk and
compares each entry with what went in: the same names in the same order, the
same sizes, the same SHA-256 of the contents (computed as each file was read)
and the same link targets. If anything differs, the archive is deleted and the
message says which entry did not match. The footer shows this as "Checking the
archive"; `Esc` cancels it too. On 760 MB it took about 1 second, against about
20 seconds to write a `.zip` or `.tar.gz`.

A file that changes while it is read goes in as it was read, and the message
counts it ("changed while being read"). In a TAR, whose header gives the size
before the data, exactly that many bytes go in: a file that grew is cut at the
size it had, and one that shrank is filled with zeros, so the archive stays
readable. A FIFO or other special file is left out of a ZIP, with an error,
instead of waiting for a writer.

### Moving files into an archive (F4)

`F4` in the prompt switches between copying the files into the archive and
moving them: the prompt then reads `ARCHIVE and DELETE`. The choice is not
kept, so each F5 starts by copying. Enter asks first, with the number of files
and their size.

The originals are deleted only after the archive has passed the check above
and got its name. A file is then looked at again, and is deleted only if it
still has the size, modification time and type (on Unix, also the inode) that
it had before it was read. A file that changed, meanwhile or since, stays,
and the message counts it ("kept, changed while archiving"). A file that could
not be read is not in the archive, so it is not deleted either. A symbolic
link is deleted as a link; what it points to stays. Folders left empty stay;
Prune removes them.

The files go to the trash when the "delete to trash" option (F12) is on, as
with Delete, and Oops brings them back. Until the check ends, `Esc` or a
failed check leaves every original in place and no archive; once the deleting
has started, `Esc` stops it and the archive is complete. Nothing stops another
program from writing to a file between that last look and its deletion.
