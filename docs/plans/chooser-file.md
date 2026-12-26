# Plano: `xy --chooser-file ARQUIVO` (o Xylem como seletor de arquivos)

Origem: a comparação com o hunter em 2026-12-25 (ele sai e põe os arquivos escolhidos
em variáveis do shell). O ranger (`--choosefiles`), o yazi e o superfile
(`--chooser-file`) e o nnn (`-p`) têm o mesmo recurso. Este plano fecha as perguntas
abertas lendo o código.

Decisões do autor em 2026-12-25: seguir todas as recomendações marcadas **(?)** abaixo
(`--chooser-one` e `--chooser-dir` entram; Esc na tela principal sai; `WHERE` como
arquivo só no modo seletor; modo salvar e saída padrão depois) e começar a etapa 1.

## Para que serve

- **Editores:** abrir arquivos no Neovim, no Helix ou no Vim a partir do `xy` num
  terminal flutuante, como fazem o yazi.nvim e o nnn.vim.
- **Scripts:** `xy --chooser-file "$f" && xargs -0 -a "$f" comando` (com
  `--chooser-nul`).
- **O diálogo "abrir arquivo" dos programas gráficos**, pelo
  `xdg-desktop-portal-termfilechooser` (fork mantido: hunkyburrito), que chama um script
  com um arquivo de saída.
- **O que só o Xylem tem aqui:** escolher arquivos de muitas pastas numa lista (Branch,
  Showall, Filespec, `W`, a busca aproximada). Nos outros seletores se escolhe pasta a
  pasta.

## O que existe hoje

- `parse_args` ([src/lib.rs](../../src/lib.rs), `Invocation::Run { root, remote,
  cwd_file }`) aceita `--cwd-file FILE`. `--view` recusa `--cwd-file`.
- Alt+Q (`Command::QuitChangeDir`, [src/app/commands.rs](../../src/app/commands.rs))
  põe a pasta em `app.quit_dir` e liga `should_quit`, passando pelas confirmações de
  saída de [src/app/prompts.rs](../../src/app/prompts.rs): `confirm_quit`, um programa
  rodando no terminal embutido, um envio por SSH em curso (`QuitSending`), cópias não
  enviadas (`QuitUnsent`).
- Depois que o terminal é restaurado, `main` escreve `quit_dir` no `cwd_file` com
  `std::fs::write`: segue um link simbólico, cria com a umask, não confere nada. O
  processo sai com 0 mesmo quando nada foi escrito.
- As operações de grupo agem sobre **os marcados da lista atual** (a pasta, ou o Branch
  ou Showall aberto): `View::tagged_items()` em [src/app/view.rs](../../src/app/view.rs).
- Enter: na janela de arquivos é `Command::View`; na árvore é `Command::SwitchWindow`
  (que antes loga a pasta, issue 211). `enter_views` não muda isso na árvore.
- Dentro de um ZIP/TAR, `app.outer` é `Some`: os caminhos da lista não existem no disco.
  Numa janela remota, os caminhos são do servidor.

## O contrato do portal (lido em 2026-12-25)

O `xdg-desktop-portal-termfilechooser` chama o script configurado em `cmd=` com seis
argumentos e depois o `TERMCMD`:

| Arg | Nome | Valor |
|---|---|---|
| 1 | multiple | `0`/`1`: o programa aceita vários arquivos |
| 2 | directory | `0`/`1`: escolher uma pasta |
| 3 | save | `0`/`1`: modo salvar |
| 4 | path | arquivo ou pasta sugerido pelo programa |
| 5 | out | arquivo onde escrever o escolhido |
| 6 | debug | `0`/`1` |
| 7… | TERMCMD | o terminal onde rodar, como prefixo do comando |

Os scripts do próprio projeto passam `out` direto ao seletor (`yazi --chooser-file`,
`nnn -p`), que escreve um caminho por linha. **A conferir no código C do portal** (em
`src/`, não lido): se ele aceita nomes que não são UTF-8, se um `out` vazio é cancelar,
e o que `create_help_file` escreve no modo salvar.

## O que entra

### A linha de comando

```
xy [--chooser-file FILE [--chooser-nul] [--chooser-one] [--chooser-dir]]
   [--cwd-file FILE] [WHERE]
```

- `--chooser-file FILE`: liga o modo seletor. Junto com `--cwd-file` vale, como no yazi:
  Alt+Q continua escrevendo a pasta.
- `--chooser-nul`: separa os caminhos por NUL, e não por nova linha.
- `--chooser-one`: um arquivo só. Para o `multiple=0` do portal. **Decidido:** *
  entra, é barato; sem ele um programa que pede um arquivo recebe vários e fica com o
  primeiro em silêncio.*
- `--chooser-dir`: escolher uma pasta, não arquivos. Para o `directory=1` do portal.
  **Decidido:** * entra, é barato (ver a tecla abaixo).*
- Erros de `parse_args`: `--chooser-nul`, `--chooser-one` e `--chooser-dir` sem
  `--chooser-file`; `--chooser-file` sem nome; qualquer um deles com `--view` (como
  `--cwd-file` hoje).
- `WHERE` é onde o seletor começa. Um caminho de arquivo no lugar da pasta (o `path` do
  portal muitas vezes é um arquivo) abre a pasta dele com o cursor no arquivo. Hoje é
  erro (`is not a directory`). **Decidido:** * só no modo seletor, para não mudar
  o `xy ARQUIVO` de hoje sem decidir à parte.*

`Invocation::Run` ganha um campo `chooser: Option<Chooser>`, com o arquivo e as três
opções; `App` ganha `chooser: Option<ChooserMode>` (sem o arquivo, que só `main` usa) e
`chosen: Option<Vec<PathBuf>>`.

### A tecla que escolhe

- **Janela de arquivos: Enter** escolhe. Neste modo deixa de abrir o viewer, que
  continua no `V`. Com marcados na lista, escolhe os marcados; sem marcados, o arquivo
  sob o cursor. Com `--chooser-one`, sempre o arquivo sob o cursor, e se houver marcados
  o rodapé avisa que eles foram deixados de lado.
- **Árvore:** Enter faz o que faz hoje (vai para a lista). Com `--chooser-dir`, Enter na
  árvore escolhe a pasta sob o cursor, e a janela de arquivos não escolhe nada.
- A tecla fica no `keymap` como um comando novo (`Command::Choose`), ligado ao Enter só
  quando o modo está ligado, para que `[keys.files]` possa trocá-lo.
- **`Q` e Esc** saem sem escolher, com código 1. Esc fecha antes o que estiver aberto
  (prompt, viewer, menu), como hoje; só sai do programa a partir da tela principal.
  **Decidido:** * Esc na tela principal sai, como no nnn e no yazi; hoje Esc
  ali não faz nada, conferir.*
- Escolher passa pelas mesmas confirmações de saída do Q (envio em curso, cópias não
  enviadas, programa no terminal embutido), com `chosen` guardado no `ConfirmKind`. Um
  envio por SSH cortado no meio por um seletor seria pior que o seletor demorar.

### O que pode ser escolhido

- Só caminhos que existem no disco desta máquina. **Recusados com a razão no rodapé**,
  sem sair: entradas de dentro de um ZIP/TAR (`app.outer.is_some()`), de uma janela
  remota, e o pseudo-arquivo da entrada padrão.
- Montagens lentas (rclone, SMB, sshfs) valem: o caminho existe localmente.
- Caminhos absolutos, como a lista os tem (`file_path`), sem `canonicalize`: um link
  simbólico escolhido chega como link, que é o que o usuário viu.

### Como o arquivo é escrito

Os caminhos vão ser lidos por outro programa, e os nomes vêm de fora: são hostis.

- Um caminho por linha, cada um terminado por `\n` (o último também). Com
  `--chooser-nul`, terminados por `\0`.
- Sem `--chooser-nul`, **um nome com `\n` é recusado** no momento de escolher, com a
  razão e a dica de `--chooser-nul`, e nada é escrito. Um nome com `\r` também, pela
  mesma razão (um leitor no Windows ou um `read` com CRLF partiria o caminho).
- Os bytes do nome como estão (`as_encoded_bytes`), sem conversão para UTF-8: o que
  quem chamou recebe abre o mesmo arquivo. No Windows isso é WTF-8; aceitável, mas
  dizer no manual.
- O arquivo é escrito depois que o terminal é restaurado, como o `cwd_file`, num
  `write_chooser(file, paths, nul)` separado de `main`, para testar.
- Abre com truncar e criar; se for criado, com modo 0600 (`OpenOptions::mode` no Unix).
  Um arquivo que já existe é truncado: o portal e os scripts criam o `out` antes. Segue
  link simbólico, porque o caminho foi dado por quem chamou, como no `--cwd-file`.
- **Cancelar não toca no arquivo**, para quem chamou distinguir pelo código de saída e,
  no caso do portal, pelo arquivo vazio.

### Códigos de saída

| Código | Quando |
|---|---|
| 0 | escolheu e escreveu |
| 1 | saiu sem escolher (Q, Esc, Alt+Q) |
| 2 | não conseguiu escrever o arquivo (com a razão em stderr) |

Hoje `main` devolve `anyhow::Result`; um erro sai com 1. É preciso `process::exit`
com os três valores no fim de `main`, depois da limpeza que já existe (`run_dir`).

### Na tela

- O cabeçalho diz `CHOOSING`, e o rodapé `Enter choose · Q cancel` no lugar das teclas
  de saída. Com `--chooser-dir`, `Enter choose this folder`. Com `--chooser-one`,
  `choose one file`.
- O F1 da tela principal ganha um parágrafo sobre o modo.
- O resto continua igual. `O`, `E` e `X` pedem o que pedem hoje; o modo não roda nada
  sozinho.

### Fora desta etapa

- **Modo salvar** (`save=1` do portal: o usuário escolhe pasta e digita um nome). O
  script de exemplo trata `save=1` saindo sem escrever, e o programa gráfico vê um
  cancelamento. **Decidido:** * depois, num plano próprio; precisa de um prompt
  de nome e da conferência de sobrescrever.*
- **Saída padrão** (`xy --pick | xargs`), com a tela em `/dev/tty` como o fzf: mexe em
  onde a tela é desenhada, no terminal embutido e nos testes e2e. Depois.
- **`file://` URIs:** quem chama converte; o portal já faz isso.

## Modelo de ameaça

- **Nomes hostis viram linhas de outro programa:** o separador, a recusa de `\n` e `\r`
  e o `--chooser-nul` existem por isso. O `xargs -d '\n'` e o `while read` são os
  leitores típicos; nenhum nome pode partir uma linha em duas.
- **Nada roda sozinho:** escolher só escreve um arquivo. O script do portal recebe
  argumentos do portal, não do arquivo; os argumentos vão entre aspas no script de
  exemplo.
- **O arquivo de saída:** modo 0600 quando criado; truncado, nunca acrescentado (um
  resto de uma escolha anterior viraria escolha).
- **Caminhos que não existem para quem chamou** (archive, remoto) são recusados, para
  que outro programa não abra um caminho que por acaso exista com outro conteúdo.

## Documentação

- `docs/manual/cli.md`: seção "Choosing files for another program", com as opções, o
  formato e os códigos de saída. `--help` e a página man ganham as linhas.
- Um howto novo, `docs/manual/howto-chooser.md`: Neovim (um terminal flutuante com
  `termopen` que lê o arquivo na saída), Helix (`:sh` com o arquivo), um script de
  shell, e o portal.
- `packaging/linux/xy-termfilechooser.sh`: o script do portal, no formato do
  `yazi-wrapper.sh` (seis argumentos, `TERMCMD`, `--chooser-one` quando `multiple=0`,
  `--chooser-dir` quando `directory=1`, sair sem escrever quando `save=1`).
- Release notes. As traduções dos manuais por último, como de costume.

## Etapas

1. `parse_args` e `Invocation::Run` com as opções e seus erros; `write_chooser` com os
   testes da escrita. Nada na tela ainda: até a etapa 2, `main` recusa
   `--chooser-file` com `not available yet`, para que nada finja escolher.
2. O modo no `App`: `Command::Choose`, Enter nas duas janelas, as recusas, as
   confirmações de saída, cabeçalho e rodapé; os códigos de saída em `main`.
   **Feitas as etapas 1 e 2 (2026-12-26, branch `chooser-file`, sem push).** Diferenças
   do desenho acima: Esc na janela de arquivos volta para a árvore, como sempre, e só na
   árvore (fora de um archive) cancela; o F1 do modo foi para a etapa 5, junto com a
   seção do manual para a qual ele aponta; o `--help` já lista as opções. Qualquer
   comando que não seja Choose esquece a escolha, para que um "não" numa pergunta de
   saída e um Q depois não entreguem a escolha antiga.
3. `WHERE` como arquivo no modo seletor. **Feita em 2026-12-26:** `chooser::start_at`
   separa a pasta e o nome (de um link, a pasta do link, não a do destino; um nome que
   não existe abre como sempre, com o erro de sempre), e `App::start_at_file` põe o
   cursor nele na janela de arquivos, depois da ordenação e das opções da configuração.
   Um arquivo que a lista não mostra (oculto) deixa o cursor na árvore.

   **Estendido em 2026-12-26 (pedido do autor):** o mesmo vale fora do seletor,
   `xy ARQUIVO`, para o "Abrir com" de outros gerenciadores. O `xylem.desktop` passou a
   ter `Exec=xy %f` e `MimeType=inode/directory;`, o que põe o Xylem no "Abrir com" de
   pastas. No Windows, uma chave `Directory\shell` no registro faria o mesmo no
   Explorer; não entrou.

   **No Explorer, em 2026-12-26 (pedido do autor):** `packaging/windows/explorer-menu.ps1`,
   no zip da versão para Windows, grava em `HKCU\Software\Classes` o verbo
   "Open with Xylem" para pastas (`Directory`, `Directory\Background`), unidades
   (`Drive`) e arquivos (`*`); `-Uninstall` o remove. As pastas vão como `"%V\."`,
   porque uma unidade é `C:\` e a barra antes da aspa viraria aspa nos argumentos do
   xy; `C:\pasta\.` abre a mesma pasta, e um teste confere isso. O CI em Windows roda
   o script, lê o registro e o remove; um clique no Explorer de verdade não foi
   testado.
4. O script do portal, testado à mão com um programa GTK (Firefox ou `zenity
   --file-selection`, que usa o portal com `GTK_USE_PORTAL=1`).

   **Feita em 2026-12-26, menos o teste à mão.** O script é
   `packaging/linux/xylem-wrapper.sh`, no nome que os do portal usam (`cmd=xylem-wrapper.sh`);
   o `.deb` e o `.rpm` o instalam em `/usr/share/xdg-desktop-portal-termfilechooser/`,
   uma das pastas onde o portal procura. O que o código C do portal mostrou
   (`src/filechooser/filechooser.c`, lido em 2026-12-26):
   - o arquivo de saída é `/tmp/termfilechooser-UID.portal`, esvaziado antes; o portal o
     separa por `\n` e faz as URIs `file://` codificando os bytes, então nada de
     `--chooser-nul`;
   - código de saída diferente de 0, ou arquivo vazio, é falha do pedido: o programa vê
     o diálogo cancelado;
   - no modo salvar o portal cria antes um arquivo de ajuda no caminho sugerido e espera
     uma linha; o script sai com 1 e o portal apaga o arquivo de ajuda;
   - o portal troca `'` por `'\''` no caminho sugerido; o script começa na pasta mais
     próxima que existe, ou na home.

   `multiple=0` vira `--chooser-one`, `directory=1` vira `--chooser-dir`. Três e2e rodam o
   script com o TERMCMD vazio, com o `xy` no pty do teste. O teste com o portal de
   verdade ficou para depois: ele não está instalado nesta máquina, e instalá-lo muda o
   portal de arquivos do desktop.
5. Manual, howto, release notes; traduções por último. **Feita em 2026-12-26:** a seção
   "Choosing files for another program" no `cli.md` (teclas, opções, o que é gravado,
   recusas, códigos de saída), o `FILE` em "What to open" e as opções na tabela; o howto
   `howto-chooser.md` (shell, Neovim, o portal) no índice; o F1 no modo seletor abre
   essa seção; a página man vem do manual. As cinco traduções seguem o inglês, com as
   âncoras nos títulos de cada língua. As release notes ficam para o lançamento, como
   nos outros PRs depois da 0.11.0. O Helix saiu do howto: o exemplo precisaria ser
   testado num Helix de verdade.

## Testes

- **`parse_args`:** cada opção sozinha e junta; as combinações recusadas; um nome de
  arquivo que começa com `-` depois de `--chooser-file`.
- **`write_chooser`:** um caminho, vários, `\n` e `\0`, nome não UTF-8 (Unix), arquivo
  novo com modo 0600, arquivo existente truncado. Proptest: com `--chooser-nul`, partir
  a saída por `\0` devolve os mesmos caminhos.
- **`App`:** Enter com e sem marcados, `--chooser-one` com marcados, `--chooser-dir` na
  árvore, recusa dentro de um ZIP e numa janela remota, nome com `\n` recusado sem
  `--chooser-nul`, Enter fora do modo ainda abre o viewer, escolher com uma cópia não
  enviada passa pela confirmação.
- **e2e** ([tests/e2e.rs](../../tests/e2e.rs)): abrir com `--chooser-file`, marcar dois
  arquivos, Enter, ler o arquivo e o código 0; Q, código 1 e arquivo intocado; um
  `out` num diretório sem permissão, código 2.
