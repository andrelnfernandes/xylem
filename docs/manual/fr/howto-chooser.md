# Choisir des fichiers pour un éditeur, un script ou une boîte de dialogue

`xy --chooser-file FICHIER` permet à un autre programme de vous demander des
fichiers : Xylem écrit les chemins que vous choisissez dans `FICHIER`, un par
ligne, et le programme les lit. Les touches et les options sont dans
[la ligne de commande](cli.md#choisir-des-fichiers-pour-un-autre-programme).

## Dans un script shell

```sh
list=$(mktemp)
if xy --chooser-file "$list"; then
    while IFS= read -r path; do
        printf 'chosen: %s\n' "$path"
    done < "$list"
fi
rm -f -- "$list"
```

`xy` se termine avec 0 quand quelque chose a été choisi et avec 1 quand vous
êtes parti avec Q, si bien que le `if` saute la boucle quand vous avez
renoncé. Un nom contenant un saut de ligne ne peut pas être choisi de cette
façon ; avec `--chooser-nul`, les chemins se terminent par NUL, et `xargs -0`
les lit quels que soient leurs noms :

```sh
xy --chooser-file "$list" --chooser-nul && xargs -0 -a "$list" du -h
```

## Dans Neovim

Ceci ouvre Xylem dans une fenêtre flottante, dans le dossier du fichier en
cours d'édition, et ouvre dans Neovim les fichiers que vous y choisissez.
Mettez-le dans votre `init.lua`, avec la touche de votre choix à la place de
`<leader>x` :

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

Dans Xylem, marquez les fichiers avec `T` et appuyez sur Enter, ou appuyez sur
Enter sur un seul fichier. Q ferme la fenêtre et n'ouvre rien.

## Comme boîte de dialogue « ouvrir un fichier » des programmes graphiques

Sous Linux, les programmes qui utilisent le portail du bureau (Firefox, les
programmes GTK et Qt) peuvent afficher Xylem dans un terminal au lieu de leur
propre boîte de dialogue, grâce à `xdg-desktop-portal-termfilechooser`. Les
paquets de Xylem installent le script que le portail appelle,
`xylem-wrapper.sh` ; depuis les sources, c'est
`packaging/linux/xylem-wrapper.sh`.

1. Installez `xdg-desktop-portal-termfilechooser` (le paquet de votre
   distribution, l'AUR, ou ses sources).
2. Indiquez-lui d'utiliser Xylem, et quel terminal ouvrir, dans
   `~/.config/xdg-desktop-portal-termfilechooser/config` :

   ```
   [filechooser]
   cmd=xylem-wrapper.sh
   env=TERMCMD=foot
   ```

3. Faites-en le portail pour choisir des fichiers, dans
   `~/.config/xdg-desktop-portal/portals.conf` :

   ```
   [preferred]
   org.freedesktop.impl.portal.FileChooser=termfilechooser
   ```

4. Redémarrez le portail : `systemctl --user restart xdg-desktop-portal`.
5. Essayez : `GTK_USE_PORTAL=1 zenity --file-selection`. Dans Firefox, mettez
   `widget.use-xdg-desktop-portal.file-picker` à 1 dans `about:config`.

Un programme qui prend un seul fichier reçoit le fichier sous le curseur
(`--chooser-one`), et un programme qui demande un dossier reçoit le dossier
sous le curseur dans l'arborescence (`--chooser-dir`).

## Quand le résultat diffère de vos attentes

- **Enregistrer un fichier annule la boîte de dialogue.** Xylem ne demande pas
  encore de nouveau nom, si bien que le script renonce à « enregistrer sous »
  et le programme voit la boîte de dialogue annulée.
- **Enter dit que les fichiers sont dans une archive, ou sur une autre
  machine.** Le programme demandeur ne pourrait pas les ouvrir. Copiez-les
  d'abord dans un dossier.
- **Enter dit que le nom contient un saut de ligne.** Utilisez
  `--chooser-nul`, si le programme qui lit la liste l'accepte. Le portail ne
  l'accepte pas.
- **Rien ne se passe dans la boîte de dialogue.** Lancez le script à la main
  pour voir ses messages : `xylem-wrapper.sh 1 0 0 "$HOME" /tmp/out 1 foot`.

Pas encore essayé avec le portail lui-même : le script a été testé seul, tel
que le portail l'appelle.

Voir aussi : [la ligne de commande](cli.md), [quitter](quit.md),
[Marquage et opérations groupées](tagging.md).
