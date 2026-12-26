# Elegir archivos para un editor, un script o un diálogo

`xy --chooser-file ARCHIVO` permite que otro programa te pida archivos: Xylem
escribe en `ARCHIVO` las rutas que eliges, una por línea, y el programa las
lee. Las teclas y las opciones están en
[la línea de comandos](cli.md#elegir-archivos-para-otro-programa).

## En un script del shell

```sh
list=$(mktemp)
if xy --chooser-file "$list"; then
    while IFS= read -r path; do
        printf 'chosen: %s\n' "$path"
    done < "$list"
fi
rm -f -- "$list"
```

`xy` termina con 0 cuando se eligió algo y con 1 cuando saliste con Q, así
que el `if` se salta el bucle cuando desististe. Un nombre con un salto de
línea no se puede elegir de este modo; con `--chooser-nul` las rutas terminan
en NUL, y `xargs -0` las lee sean cuales sean sus nombres:

```sh
xy --chooser-file "$list" --chooser-nul && xargs -0 -a "$list" du -h
```

## En Neovim

Esto abre Xylem en una ventana flotante en la carpeta del archivo que se está
editando, y abre en Neovim los archivos que eliges allí. Ponlo en tu
`init.lua`, con la tecla que prefieras en lugar de `<leader>x`:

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

En Xylem, marca los archivos con `T` y pulsa Enter, o pulsa Enter sobre un
archivo. Q cierra la ventana y no abre nada.

## Como el diálogo "abrir archivo" de los programas gráficos

En Linux, los programas que usan el portal del escritorio (Firefox, los
programas GTK y Qt) pueden mostrar Xylem en un terminal en lugar de su propio
diálogo, mediante `xdg-desktop-portal-termfilechooser`. Los paquetes de Xylem
instalan el script que llama el portal, `xylem-wrapper.sh`; desde el código
fuente es `packaging/linux/xylem-wrapper.sh`.

1. Instala `xdg-desktop-portal-termfilechooser` (el paquete de tu
   distribución, el AUR o su código fuente).
2. Indícale que use Xylem, y qué terminal abrir, en
   `~/.config/xdg-desktop-portal-termfilechooser/config`:

   ```
   [filechooser]
   cmd=xylem-wrapper.sh
   env=TERMCMD=foot
   ```

3. Hazlo el portal para elegir archivos, en
   `~/.config/xdg-desktop-portal/portals.conf`:

   ```
   [preferred]
   org.freedesktop.impl.portal.FileChooser=termfilechooser
   ```

4. Reinicia el portal: `systemctl --user restart xdg-desktop-portal`.
5. Pruébalo: `GTK_USE_PORTAL=1 zenity --file-selection`. En Firefox, pon
   `widget.use-xdg-desktop-portal.file-picker` a 1 en `about:config`.

Un programa que acepta un solo archivo recibe el archivo bajo el cursor
(`--chooser-one`), y uno que pide una carpeta recibe la carpeta bajo el cursor
en el árbol (`--chooser-dir`).

## Cuando no hace lo que esperas

- **Guardar un archivo cancela el diálogo.** Xylem todavía no pide un nombre
  nuevo, así que el script desiste en "guardar como" y el programa ve el
  diálogo cancelado.
- **Enter dice que los archivos están dentro de un archivador, o en otra
  máquina.** El programa que los pidió no podría abrirlos. Cópialos antes a
  una carpeta.
- **Enter dice que el nombre tiene un salto de línea.** Usa `--chooser-nul`,
  si el programa que lee la lista lo admite. El portal no lo admite.
- **No pasa nada en el diálogo.** Ejecuta el script a mano para ver sus
  mensajes: `xylem-wrapper.sh 1 0 0 "$HOME" /tmp/out 1 foot`.

Todavía no se ha probado con el propio portal: el script se probó solo, tal
como lo llama el portal.

Véase también: [la línea de comandos](cli.md), [salir](quit.md),
[marcas](tagging.md).
