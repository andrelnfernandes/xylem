# Dateien für einen Editor, ein Skript oder einen Dialog auswählen

`xy --chooser-file DATEI` lässt ein anderes Programm Sie nach Dateien fragen:
Xylem schreibt die Pfade, die Sie auswählen, in `DATEI`, einen pro Zeile, und
das Programm liest sie. Die Tasten und die Optionen stehen in
[der Befehlszeile](cli.md#dateien-für-ein-anderes-programm-auswählen).

## In einem Shell-Skript

```sh
list=$(mktemp)
if xy --chooser-file "$list"; then
    while IFS= read -r path; do
        printf 'chosen: %s\n' "$path"
    done < "$list"
fi
rm -f -- "$list"
```

`xy` endet mit 0, wenn etwas ausgewählt wurde, und mit 1, wenn Sie es mit Q
verlassen haben, sodass das `if` die Schleife überspringt, wenn Sie aufgegeben
haben. Ein Name mit einem Zeilenumbruch lässt sich so nicht auswählen; mit
`--chooser-nul` enden die Pfade mit NUL, und `xargs -0` liest sie, wie auch
immer sie heißen:

```sh
xy --chooser-file "$list" --chooser-nul && xargs -0 -a "$list" du -h
```

## In Neovim

Dies öffnet Xylem in einem schwebenden Fenster im Ordner der bearbeiteten
Datei und öffnet in Neovim die Dateien, die Sie dort auswählen. Tragen Sie es
in Ihre `init.lua` ein, mit der Taste Ihrer Wahl anstelle von `<leader>x`:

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

Markieren Sie in Xylem die Dateien mit `T` und drücken Sie Enter, oder drücken
Sie Enter auf einer Datei. Q schließt das Fenster und öffnet nichts.

## Als „Datei öffnen“-Dialog grafischer Programme

Unter Linux können Programme, die das Desktop-Portal verwenden (Firefox, die
GTK- und Qt-Programme), Xylem in einem Terminal statt ihres eigenen Dialogs
zeigen, über `xdg-desktop-portal-termfilechooser`. Die Pakete von Xylem
installieren das Skript, das das Portal aufruft, `xylem-wrapper.sh`; in den
Quellen ist es `packaging/linux/xylem-wrapper.sh`.

1. Installieren Sie `xdg-desktop-portal-termfilechooser` (das Paket Ihrer
   Distribution, das AUR oder seine Quellen).
2. Sagen Sie ihm in
   `~/.config/xdg-desktop-portal-termfilechooser/config`, dass es Xylem
   verwenden soll und welches Terminal es öffnen soll:

   ```
   [filechooser]
   cmd=xylem-wrapper.sh
   env=TERMCMD=foot
   ```

3. Machen Sie es in `~/.config/xdg-desktop-portal/portals.conf` zum Portal für
   die Auswahl von Dateien:

   ```
   [preferred]
   org.freedesktop.impl.portal.FileChooser=termfilechooser
   ```

4. Starten Sie das Portal neu: `systemctl --user restart xdg-desktop-portal`.
5. Probieren Sie es aus: `GTK_USE_PORTAL=1 zenity --file-selection`. Setzen
   Sie in Firefox `widget.use-xdg-desktop-portal.file-picker` in
   `about:config` auf 1.

Ein Programm, das eine Datei nimmt, bekommt die Datei unter dem Cursor
(`--chooser-one`), und eines, das nach einem Ordner fragt, bekommt den Ordner
unter dem Cursor im Baum (`--chooser-dir`).

## Wenn es nicht tut, was Sie erwarten

- **Das Speichern einer Datei bricht den Dialog ab.** Xylem fragt noch nicht
  nach einem neuen Namen, daher gibt das Skript bei „Speichern unter“ auf, und
  das Programm sieht den Dialog als abgebrochen.
- **Enter sagt, die Dateien liegen in einem Archiv oder auf einem anderen
  Rechner.** Das fragende Programm könnte sie nicht öffnen. Kopieren Sie sie
  zuerst in einen Ordner.
- **Enter sagt, der Name hat einen Zeilenumbruch.** Verwenden Sie
  `--chooser-nul`, wenn das Programm, das die Liste liest, es verarbeiten kann.
  Das Portal kann es nicht.
- **Im Dialog passiert nichts.** Führen Sie das Skript von Hand aus, um seine
  Meldungen zu sehen: `xylem-wrapper.sh 1 0 0 "$HOME" /tmp/out 1 foot`.

Mit dem Portal selbst noch nicht ausprobiert: Das Skript wurde allein getestet,
so wie das Portal es aufruft.

Siehe auch: [die Befehlszeile](cli.md), [Beenden und Verzeichnis der Shell
wechseln](quit.md), [Markierungen und Gruppenoperationen](tagging.md).
