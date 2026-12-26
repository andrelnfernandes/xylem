# Pick files for an editor, a script or a dialog

`xy --chooser-file FILE` lets another program ask you for files: Xylem
writes the paths you choose to `FILE`, one per line, and the program reads
them. The keys and the options are in
[the command line](cli.md#choosing-files-for-another-program).

## In a shell script

```sh
list=$(mktemp)
if xy --chooser-file "$list"; then
    while IFS= read -r path; do
        printf 'chosen: %s\n' "$path"
    done < "$list"
fi
rm -f -- "$list"
```

`xy` quits with 0 when something was chosen and 1 when you left with Q, so
the `if` skips the loop when you gave up. A name with a line break cannot be
chosen this way; with `--chooser-nul` the paths end in NUL, and `xargs -0`
reads them whatever their names:

```sh
xy --chooser-file "$list" --chooser-nul && xargs -0 -a "$list" du -h
```

## In Neovim

This opens Xylem in a floating window at the folder of the file being
edited, and opens in Neovim the files you choose there. Put it in your
`init.lua`, with the key you prefer in place of `<leader>x`:

```lua
vim.keymap.set("n", "<leader>x", function()
  local out = vim.fn.tempname()
  local dir = vim.fn.expand("%:p:h")
  if dir == "" then
    dir = vim.fn.getcwd()
  end
  local w = math.floor(vim.o.columns * 0.9)
  local h = math.floor(vim.o.lines * 0.9)
  local win = vim.api.nvim_open_win(vim.api.nvim_create_buf(false, true), true, {
    relative = "editor",
    width = w,
    height = h,
    row = math.floor((vim.o.lines - h) / 2),
    col = math.floor((vim.o.columns - w) / 2),
    border = "rounded",
  })
  vim.fn.termopen({ "xy", "--chooser-file", out, dir }, {
    on_exit = function(_, code)
      vim.api.nvim_win_close(win, true)
      if code == 0 then
        for _, path in ipairs(vim.fn.readfile(out)) do
          vim.cmd.edit(vim.fn.fnameescape(path))
        end
      end
      vim.fn.delete(out)
    end,
  })
  vim.cmd.startinsert()
end)
```

In Xylem, tag the files with `T` and press Enter, or press Enter on one
file. Q closes the window and opens nothing.

## As the "open file" dialog of graphical programs

On Linux, programs that use the desktop portal (Firefox, the GTK and Qt
programs) can show Xylem in a terminal instead of their own dialog, through
`xdg-desktop-portal-termfilechooser`. Xylem's packages install the script
the portal calls, `xylem-wrapper.sh`; from the sources it is
`packaging/linux/xylem-wrapper.sh`.

1. Install `xdg-desktop-portal-termfilechooser` (your distribution's
   package, the AUR, or its sources).
2. Tell it to use Xylem, and which terminal to open, in
   `~/.config/xdg-desktop-portal-termfilechooser/config`:

   ```
   [filechooser]
   cmd=xylem-wrapper.sh
   env=TERMCMD=foot
   ```

3. Make it the portal for choosing files, in
   `~/.config/xdg-desktop-portal/portals.conf`:

   ```
   [preferred]
   org.freedesktop.impl.portal.FileChooser=termfilechooser
   ```

4. Restart the portal: `systemctl --user restart xdg-desktop-portal`.
5. Try it: `GTK_USE_PORTAL=1 zenity --file-selection`. In Firefox, set
   `widget.use-xdg-desktop-portal.file-picker` to 1 in `about:config`.

A program that takes one file gets the file under the cursor
(`--chooser-one`), and one that asks for a folder gets the folder under the
cursor in the tree (`--chooser-dir`).

## When it does not do what you expect

- **Saving a file cancels the dialog.** Xylem does not ask for a new name
  yet, so the script gives up on "save as" and the program sees the dialog
  cancelled.
- **Enter says the files are inside an archive, or on another machine.**
  The program that asked could not open them. Copy them to a folder first.
- **Enter says the name has a line break.** Use `--chooser-nul`, if the
  program that reads the list can take it. The portal cannot.
- **Nothing happens in the dialog.** Run the script by hand to see its
  messages: `xylem-wrapper.sh 1 0 0 "$HOME" /tmp/out 1 foot`.

Not tried yet with the portal itself: the script was tested alone, as the
portal calls it.

See also: [the command line](cli.md), [quitting](quit.md),
[tags](tagging.md).
