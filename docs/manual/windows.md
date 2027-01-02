# Windows

Xylem also builds for Windows (Windows Terminal or the classic console). It
passes the automated tests there, but has not been used day to day yet, so
expect rough edges. What changes:

- **Attributes** (`A`) edits R, H, S and A: `RA` sets exactly
  those, `+H -A` turns some on or off. The file list shows them as `r-sa`.
- **Hidden** files and directories are the ones with the H attribute (a name
  starting with a dot is an ordinary name).
- **eXecute** and **Edit** go through `cmd`, with names in double quotes. A
  `%NAME%` inside a file name is still expanded by `cmd`.
- The default editor is `notepad`, `O` uses `start`, and Ctrl+B suggests
  `xy-batch.bat` (starting with `@echo off`).
- Deleting a read-only file deletes it, as `rm` does on Linux.
- Copying symbolic links needs Developer Mode or administrator rights.
- The owner display mode (Alt+F), and `owner` and `group_name` in seeK, give
  the owner and the primary group of the file's security descriptor, by
  account name without the domain (`Administrators:None`). An account deleted
  since shows as its SID, as in Explorer (`S-1-5-21-…-1001`).
- Configuration in `%APPDATA%\xylem\config.toml`, history in
  `%LOCALAPPDATA%\xylem\`.
- The built-in terminal (Alt+X) runs `cmd` (`%COMSPEC%`). Entering it still
  takes the shell to the tree's directory, but the tree does not follow the
  shell's `cd`s, and there is no `$XY_TAGGED`.

For Alt+Q in PowerShell, see [quitting](quit.md).

## Pictures

In Windows Terminal 1.22 and later, images, PDF pages, comics and books in pages are drawn with the pixels of the screen, by Sixel: 256 colors a picture, on cells the terminal takes as 10 by 20 pixels and stretches to its font, so a page can be read but is less sharp than in Kitty on Linux. Noctty, a terminal on Ghostty's core, has Kitty's protocol, with every color; it draws pictures only with OpenGL 4.3 (not in most virtual machines, nor over Remote Desktop). The classic console, and a terminal over an older ConPTY, show half blocks. `xy --graphics` prints what the terminal answered. See [Images](viewer.md#images).

## The Explorer menu

`explorer-menu.ps1`, beside `xy.exe` in the zip of the release, adds **Open
with Xylem** to the right-click menu of Explorer. On a folder, on the empty
space of a folder and on a drive it opens that folder as the root of the
tree; on a file, its folder with the cursor on the file. It changes only your
part of the registry (`HKCU\Software\Classes`), so it needs no administrator:

```
powershell -ExecutionPolicy Bypass -File explorer-menu.ps1
```

On Windows 11 the entry is under **Show more options**. `-Uninstall` removes
it, and `-Path` names an `xy.exe` that is elsewhere; without it, the script
takes the one beside it, else the one on `PATH`. Run it again after moving
`xy.exe`.

## Pictures: Noctty

Windows Terminal draws images, comics and PDF pages by Sixel, with 256
colors a picture, and the classic console in half blocks (see
[the viewer](viewer.md#images)). [Noctty](https://noctty.com), a terminal for
Windows built on Ghostty, draws them with every pixel and every color, as
Ghostty does on Linux and macOS. Nothing has to be set: Xylem asks the
terminal what it has, and the information page (`?`) says, under Pictures,
`the terminal's graphics (Ghostty, compressed)`.

Scoop installs Noctty without administrator rights, and puts it on `PATH`:

```
scoop bucket add noctty https://github.com/amanthanvi/scoop-noctty
scoop install noctty/noctty
```

Its portable zip needs no administrator either; its installer, WinGet and
Chocolatey do.

Noctty draws pictures only with OpenGL 4.3. Over Remote Desktop and in a
virtual machine without 3D acceleration it falls back to Direct3D, which
draws the text but not the pictures: the viewer then shows an empty frame.
There, set **Pictures in the viewer** (**S** on page 2 of F12) to `blocks`.
