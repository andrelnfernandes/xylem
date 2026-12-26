# Escolher arquivos para um editor, um script ou um diálogo

`xy --chooser-file ARQUIVO` deixa outro programa pedir arquivos a você: o
Xylem grava em `ARQUIVO` os caminhos que você escolhe, um por linha, e o
programa os lê. As teclas e as opções estão em
[a linha de comando](cli.md#escolher-arquivos-para-outro-programa).

## Num script do shell

```sh
list=$(mktemp)
if xy --chooser-file "$list"; then
    while IFS= read -r path; do
        printf 'chosen: %s\n' "$path"
    done < "$list"
fi
rm -f -- "$list"
```

O `xy` sai com 0 quando algo foi escolhido e com 1 quando você saiu com Q, e
assim o `if` pula o laço quando você desistiu. Um nome com quebra de linha não
pode ser escolhido assim; com `--chooser-nul` os caminhos terminam em NUL, e o
`xargs -0` os lê, sejam quais forem os nomes:

```sh
xy --chooser-file "$list" --chooser-nul && xargs -0 -a "$list" du -h
```

## No Neovim

Isto abre o Xylem numa janela flutuante, na pasta do arquivo em edição, e abre
no Neovim os arquivos que você escolher lá. Ponha no seu `init.lua`, com a
tecla que preferir no lugar de `<leader>x`:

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

No Xylem, marque os arquivos com `T` e pressione Enter, ou pressione Enter
sobre um arquivo. Q fecha a janela e não abre nada.

## Como o diálogo "abrir arquivo" dos programas gráficos

No Linux, os programas que usam o portal do desktop (o Firefox, os programas
GTK e Qt) podem mostrar o Xylem num terminal no lugar do próprio diálogo, pelo
`xdg-desktop-portal-termfilechooser`. Os pacotes do Xylem instalam o script
que o portal chama, `xylem-wrapper.sh`; nos fontes ele é
`packaging/linux/xylem-wrapper.sh`.

1. Instale o `xdg-desktop-portal-termfilechooser` (o pacote da sua
   distribuição, o AUR ou os fontes dele).
2. Diga a ele para usar o Xylem, e qual terminal abrir, em
   `~/.config/xdg-desktop-portal-termfilechooser/config`:

   ```
   [filechooser]
   cmd=xylem-wrapper.sh
   env=TERMCMD=foot
   ```

3. Faça dele o portal de escolher arquivos, em
   `~/.config/xdg-desktop-portal/portals.conf`:

   ```
   [preferred]
   org.freedesktop.impl.portal.FileChooser=termfilechooser
   ```

4. Reinicie o portal: `systemctl --user restart xdg-desktop-portal`.
5. Experimente: `GTK_USE_PORTAL=1 zenity --file-selection`. No Firefox, ponha
   `widget.use-xdg-desktop-portal.file-picker` em 1 no `about:config`.

Um programa que aceita um arquivo recebe o arquivo sob o cursor
(`--chooser-one`), e um que pede uma pasta recebe a pasta sob o cursor na
árvore (`--chooser-dir`).

## Quando não faz o que você espera

- **Salvar um arquivo cancela o diálogo.** O Xylem ainda não pede um nome
  novo, então o script desiste do "salvar como" e o programa vê o diálogo
  cancelado.
- **O Enter diz que os arquivos estão dentro de um archive, ou em outra
  máquina.** O programa que pediu não conseguiria abri-los. Copie-os antes
  para uma pasta.
- **O Enter diz que o nome tem uma quebra de linha.** Use `--chooser-nul`, se o
  programa que lê a lista aceitar. O portal não aceita.
- **Nada acontece no diálogo.** Rode o script à mão para ver as mensagens:
  `xylem-wrapper.sh 1 0 0 "$HOME" /tmp/out 1 foot`.

Ainda não testado com o portal em si: o script foi testado sozinho, como o
portal o chama.

Veja também: [a linha de comando](cli.md), [sair](quit.md),
[marcação](tagging.md).
