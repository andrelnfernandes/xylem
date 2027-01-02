# A linha de comando

```
xy [--cwd-file ARQUIVO] [ONDE]
xy --chooser-file ARQUIVO [--chooser-nul] [--chooser-one] [--chooser-dir] [ONDE]
xy [-F] [-s] [-tN] --view ARQUIVO... [+LINHA | +/TEXTO]
COMANDO | xy [-F] [-s] [-tN] --view - [+LINHA | +/TEXTO]
```

## O que abrir

| `ONDE` | Abre |
|---|---|
| nada | o diretório atual |
| `DIRETÓRIO` | esse diretório, como a raiz da árvore |
| `ARQUIVO` | o diretório dele, como a raiz, com o cursor no arquivo na janela de arquivos |
| `user@host:` ou `user@host:CAMINHO` | uma máquina por SSH, no diretório pessoal ou em `CAMINHO` |
| `ssh://[user@]host[:porta][/CAMINHO]` | o mesmo, especificando a porta |
| `docker://[user@]container[/CAMINHO]` | um container em execução, via `docker exec` |

Os mesmos endereços funcionam no comando `L` (Log) dentro do Xylem. Veja
[máquinas remotas](remote.md).

Um arquivo é o que o "Abrir com" de um gerenciador de arquivos passa: o atalho
do menu (`xylem.desktop`) roda `xy %f` e se oferece para pastas, e assim o
Thunar, o Nautilus, o Dolphin e os outros o listam no "Abrir com" de uma pasta,
e no de um arquivo depois que você escolhe o Xylem como outro aplicativo. Um
arquivo oculto, que a lista não mostra, deixa o cursor na árvore.

No Windows, o `explorer-menu.ps1`, no zip da versão, acrescenta **Open with
Xylem** ao menu do botão direito do Explorer, para pastas, unidades e
arquivos: veja [Windows](windows.md#o-menu-do-explorer).

## Escolher arquivos para outro programa

`xy --chooser-file ARQUIVO` deixa outro programa pedir arquivos a você: um
editor, um script ou o diálogo "abrir arquivo" de um programa gráfico. O Xylem
abre como sempre, com `CHOOSING` no cabeçalho, e tudo funciona como sempre:
Branch, Showall, Filespec, o seeK (`K`) e a busca aproximada, e assim os
arquivos podem vir de muitas pastas.

| Tecla | O que faz |
|---|---|
| Enter, na janela de arquivos | grava em `ARQUIVO` os arquivos marcados da lista, ou o arquivo sob o cursor quando nenhum está marcado, e sai |
| Enter, na árvore | vai para os arquivos, como sempre (com `--chooser-dir`, escolhe a pasta) |
| Q, ou Esc na árvore | sai sem escolher nada |
| V | mostra o arquivo, já que o Enter não mostra mais |

| Opção | O que faz |
|---|---|
| `--chooser-nul` | termina cada caminho com um byte NUL em vez de uma quebra de linha |
| `--chooser-one` | um arquivo só: o Enter escolhe o arquivo sob o cursor, marcado ou não |
| `--chooser-dir` | uma pasta: o Enter na árvore escolhe a pasta sob o cursor |

- **O que é gravado:** um caminho absoluto por linha, cada um terminado por uma
  quebra de linha, com os bytes de cada nome como estão no disco. Um link
  continua link. `ARQUIVO` é esvaziado antes, para que nada de antes conte, e um
  novo só pode ser lido por você.
- **Um nome com quebra de linha** seria lido como dois caminhos, então é
  recusado com a razão, e nada é gravado. Com `--chooser-nul` ele pode ser
  escolhido. Um `\r` no nome é recusado da mesma forma.
- **Recusados, com a razão:** arquivos de dentro de um archive e arquivos de
  uma máquina remota, que o programa que pediu não conseguiria abrir.
- **As perguntas do Q continuam:** um envio a uma máquina remota em andamento,
  cópias editadas não enviadas, um programa rodando no terminal integrado. O
  `confirm_quit` não pergunta de novo: o Enter já disse.
- **Alt+Q** continua gravando o diretório no `--cwd-file`, e sai sem escolher
  nada.

| Código de saída | Quando |
|---|---|
| 0 | os caminhos foram gravados |
| 1 | nada foi escolhido (Q, Esc, Alt+Q) |
| 2 | não foi possível gravar `ARQUIVO`; a razão vai para a saída de erro |

[Escolher arquivos para um editor, um script ou um diálogo](howto-chooser.md)
traz exemplos para o Neovim, o shell e o diálogo "abrir arquivo" do desktop.

## Um arquivo no visualizador

`xy --view ARQUIVO` mostra um arquivo deste disco no [visualizador](viewer.md), como o `V` faz, e nada mais do programa: um pager para tudo o que o visualizador lê (texto, tabelas, livros, imagens, PDF, relatórios).

**O que ele não é.** Não é um pager escrito para tomar o lugar do `less`. É o visualizador que o Xylem já tinha, alcançado a partir do shell, e o que ele acrescenta a um pager é o que um pager não lê: uma tabela com o filtro dela, um PDF, um livro, uma figura, um arquivo compactado, os bytes em hexadecimal. Para texto puro o `less` continua sendo a melhor ferramenta em três coisas, medidas num texto de 188 MB:

- **Ele mostra enquanto lê.** O Xylem lê a entrada padrão até o fim antes da primeira tela, então um comando que escreve aos poucos não mostra nada até terminar. O `less` mostra a primeira linha na hora.
- **Ele acompanha.** O `F` do `less` e o `tail -f` continuam mostrando o que chega. O Xylem acompanha um arquivo do disco que cresce, e não um pipe.
- **Ele gasta menos memória:** cerca de 3 MiB contra 16 a 18 MiB.

Para acompanhar um log enquanto ele é escrito, ou como pager de todo comando numa máquina pequena, fique com o `less`. Veja também [O que o Xylem deixa para outros programas](comparison.md#o-que-o-xylem-deixa-para-outros-programas).

- **Q ou Esc** volta ao shell. O código de saída é 0.
- **Sem moldura em volta do texto.** As linhas começam na primeira coluna da tela, e assim uma seleção feita com o mouse do terminal copia só o texto, sem `│` dos lados. O cabeçalho diz o que a moldura diz depois do `V` (`TEXT`, `HEX`, `RENDERED`). Uma tabela mantém a grade, e uma figura a moldura.
- **Vários arquivos:** `xy --view a.txt b.txt c.txt` abre o primeiro, e o cabeçalho diz `[file 1 of 3]`. **N** vai ao próximo e **P** ao anterior, como entre os arquivos marcados depois de Ctrl+V. Uma busca que não acha mais nada num arquivo segue nos que vêm depois dele (antes dele, buscando para trás). Todos os nomes são conferidos antes de a tela mudar, e `+120` ou `+/texto` vale para o primeiro arquivo. Um nome que começa com `-`, depois do primeiro, leva um `--view` próprio: `xy --view a.txt --view -b`.
- **`-s`** mostra várias linhas em branco seguidas como uma só, como fazem `most -s` e `less -s`. As linhas passam a ser contadas sem as que saíram, nos números de linha e no `+120`. **`-t4`** põe uma parada de tab a cada 4 colunas (de 1 a 16; sem `-t`, 8). As duas vão antes de `--view` ou depois do primeiro nome, e são para texto: uma tabela, um documento Markdown mostrado renderizado ou um livro não mudam. Um arquivo acima de 16 MiB também não tem as linhas em branco juntadas, pois é lido por uma janela.
- **`-F`** escreve no terminal um texto que cabe na tela e termina, sem visualizador e sem tecla para apertar, como o `less -F`: o que o Git quer do pager dele, para um `git log -1` de uma linha. Sem `-F` o visualizador sempre abre. Vale para um arquivo ou a entrada padrão, e para texto puro em UTF-8 de até 1 MiB: uma tabela, um PDF, uma figura, um texto em outra codificação, vários arquivos e um texto maior que a tela (uma linha fica para o prompt, e uma linha mais larga que a tela conta as linhas que ocupa) abrem o visualizador como sempre. O que é escrito passou pelo mesmo que as linhas do visualizador: só as cores chegam ao terminal, o negrito e o sublinhado como as duas cores do visualizador, qualquer outra sequência de escape é retirada, e um caractere de controle aparece como `·`. Vai antes de `--view` ou depois do primeiro nome, como o `-s`.
- **Espaço** é a próxima tela até que algo seja buscado; depois de uma busca vai à próxima ocorrência, como depois do `V`.
- **`+120`** começa na linha 120, e **`+/texto`** na primeira linha com esse texto, sem diferenciar maiúsculas de minúsculas; o Espaço então vai à próxima. Vão antes de `--view` ou depois do nome: `xy --view notas.txt +/todo`. Logo depois de `--view` são o nome do arquivo.
- **Ctrl+Z** para o programa e devolve o terminal ao shell, como em qualquer pager; `fg` o traz de volta onde estava. Não no Windows. No gerenciador de arquivos Ctrl+Z é o Oops.
- **V e Enter não fazem nada.** No gerenciador de arquivos elas fecham o visualizador porque o abrem a partir da lista; aqui nenhuma tecla o abriu.
- **As teclas do visualizador** funcionam como depois do `V`: andar e GOTO, a busca, hexadecimal e texto, quebra de linha e números de linha, a codificação, o filtro de linhas e o de uma tabela, as páginas de um livro, de um gibi ou de um PDF, as opções do leitor, o diff do Git, a ajuda (F1).
- **E** abre o seu editor no arquivo e volta ao visualizador com o conteúdo novo.
- **Uma tecla que sairia do visualizador** é recusada, e o visualizador diz `Not available with --view`: hoje é o Batch dos registros (Ctrl+B).
- **O que vem depois de `--view` é o nome**, seja qual for a aparência: `xy --view -x` mostra o arquivo `-x`.
- **Um nome que não pode ser mostrado** é dito antes de a tela mudar, com código de saída 1: `cannot view FILE` e o motivo, ou `FILE is a directory`. `--view` não combina com um diretório, nem com o endereço de outra máquina, nem com `--cwd-file`: `--view takes files and nothing else`.
- **Um arquivo cuja leitura falha depois disso** (numa montagem lenta, onde ele é lido em segundo plano e Esc cancela) encerra o programa com o motivo e código de saída 1.

O arquivo passa pelos mesmos leitores e pelos mesmos processos à parte que com o `V`, com os mesmos limites ([Segurança](security.md)). Ainda não lido assim: um arquivo de outra máquina ou de dentro de um arquivo compactado.

### A entrada padrão

`COMANDO | xy --view -` mostra o que um comando escreve, como fazem o `less` e o `most`: `git log | xy --view -`, `journalctl -b | xy --view -`. Um arquivo chamado `-` é `./-`.

- **Ela é lida até o fim primeiro**, antes de a tela mudar, e assim Ctrl+C ainda para um comando que nunca termina. O que chega enquanto você lê não é acompanhado. Então ele não faz o que o `tail -f` ou o `F` do `less` fazem: com um comando que continua escrevendo (`journalctl -f`), nada aparece até ele terminar.
- **O que ela é** se sabe pelos bytes, já que não há nome: texto, uma tabela, um PDF, uma figura, o relatório de um arquivo compactado. Quais tabelas, em [Exemplos num pipe](#exemplos-num-pipe).
- **Até 512 MiB** são guardados, e o cabeçalho diz `(standard input, cut at 512 MiB)` quando havia mais. Ficam num arquivo do próprio Xylem, na pasta de cache dele, legível só por você e removido quando o programa termina. Se o programa for morto antes disso, o arquivo fica até o Xylem iniciar de novo, que remove o que uma execução que não existe mais deixou (não no Windows).
- **E e `y`** são recusados (`Not available for the standard input`): não há arquivo seu para editar, nem caminho para copiar.
- **Uma página de manual:** `MANPAGER="xy --view -" man ls` a mostra com o negrito e o sublinhado, cada um numa cor (veja [O que um programa escreveu para um terminal](viewer.md#o-que-um-programa-escreveu-para-um-terminal)).
- **Sem pipe** (`xy --view -` digitado sozinho) ele avisa e termina com código de saída 1.

As teclas vêm do terminal enquanto o texto vem do pipe. Testado no Linux, no macOS e no FreeBSD.

### A saída num pipe ou num arquivo

Com a saída em qualquer lugar que não seja um terminal (`xy --view notas.txt | head`, `man ls | xy --view - > ls.txt`, um `PAGER` com `xy --view -` dentro de um script), não há tela onde mostrar o visualizador, e os bytes passam como são, como no `most`, no `less` e no `more`:

- **Os arquivos, um depois do outro**, ou a entrada padrão, são copiados para a saída, e o código de saída é 0. Um leitor que sai antes (`| head`) não é erro.
- **Nada do visualizador vale:** `+120`, `-s` e `-t4` são ignorados, um arquivo comprimido sai comprimido e um PDF como os seus bytes, e a entrada padrão não tem limite de tamanho.
- **Todos os nomes são conferidos antes:** um nome errado é dito com código de saída 1 e nada é escrito.

Com um terminal na saída e nenhum para as teclas (uma tarefa do cron com a saída num terminal), ele diz `--view needs a terminal for its keys` e termina com código de saída 1.

### Exemplos num pipe

No fim de um pipe, com a tela como saída, o visualizador abre sobre o que o comando escreveu:

```bash
git log --stat | xy --view -            # o histórico, com as cores do git quando pedidas (--color)
git diff | xy --view -                  # o cabeçalho conta os arquivos e as linhas alteradas
journalctl -b | xy --view - +/error     # começa na primeira linha com "error"; Espaço é a próxima
ps aux | xy --view - +/ssh
make 2>&1 | xy -s --view -              # várias linhas em branco seguidas aparecem como uma
```

Como pager de outro programa:

```bash
PAGER="xy -F --view -" git log          # -F: uma saída curta é escrita e o xy termina
git config --global core.pager "xy -F --view -"
MANPAGER="xy --view -" man ls
```

No meio de um pipe, ou com a saída num arquivo, ele copia os bytes, como o `cat`:

```bash
xy --view notas.txt todo.txt | grep -n todo
man ls | xy --view - > ls.txt
```

Uma tabela também abre como tabela pelo pipe, reconhecida pelos bytes:

```bash
curl -s https://example.org/data.csv | xy --view -
sqlite3 -csv -header app.db 'select * from users' | xy --view -
cat report.xlsx | xy --view -
```

- **SQLite, Parquet, XLSX, XLSB e ODS** são reconhecidos pela assinatura, ou pela pasta de trabalho nomeada no ZIP.
- **JSON Lines** quando cada linha é um objeto entre `{` e `}`.
- **CSV e TSV** quando cada linha tem o mesmo número de vírgulas, de pontos e vírgulas ou de tabulações, e a primeira linha tem nomes e nenhum número. Assim o `du`, que escreve um tamanho, uma tabulação e um caminho, continua um texto, e também um texto com uma linha em branco, com cores de terminal ou com uma vírgula seguida de espaço.
- **Não reconhecidos:** XLS e DBF, e um CSV sem linha de nomes. Dê esses pelo nome do arquivo (`xy --view data.xls`).

Só as primeiras 200 linhas são olhadas, dentro dos primeiros 64 KiB.

## Opções

| Opção | O que faz |
|---|---|
| `--view ARQUIVO...` | Mostra `ARQUIVO` no visualizador e nada mais; Q ou Esc sai. Com vários, N e P vão de um ao outro. `-` é a entrada padrão, sozinha. Veja [Um arquivo no visualizador](#um-arquivo-no-visualizador). |
| `+LINHA`, `+/TEXTO` | Com `--view`: começa nessa linha, ou na primeira linha com `TEXTO`. |
| `-F` | Com `--view`: um texto que cabe na tela é escrito no terminal e o `xy` termina, sem visualizador. |
| `-s` | Com `--view`: várias linhas em branco de um texto aparecem como uma. |
| `-tN` | Com `--view`: uma parada de tab a cada `N` colunas de um texto, de 1 a 16. No visualizador, `2`, `4` e `8` a mudam e `0` a devolve. |
| `--cwd-file ARQUIVO` | Ao pressionar Alt+Q, grava o diretório atual em `ARQUIVO`. Uma função do shell o lê e muda de diretório. [Sair e mudar o diretório do shell](quit.md) traz a função. |
| `--chooser-file ARQUIVO` | O Enter grava os arquivos escolhidos em `ARQUIVO` e sai, para outro programa ler. Veja [Escolher arquivos para outro programa](#escolher-arquivos-para-outro-programa). |
| `--chooser-nul`, `--chooser-one`, `--chooser-dir` | Com `--chooser-file`: NUL depois de cada caminho; um arquivo só; uma pasta. |
| `--default-config` | Exibe um arquivo de configuração com todas as opções, seus valores padrão e comentários. |
| `--man` | Exibe a página de manual, na língua da ajuda. Se a saída for redirecionada, grava seu código-fonte roff. Veja [A página de manual](#a-página-de-manual). |
| `--graphics` | Mostra o que o terminal responde quando perguntado pelos seus gráficos, e como as figuras são desenhadas nele: para relatar um terminal em que elas saem erradas. Veja [Imagens](viewer.md#imagens). |
| `-h`, `--help` | Exibe as opções da linha de comando e o caminho do arquivo de configuração. |
| `-V`, `--version` | Exibe a versão do programa. |

## A página de manual

`xy --man` mostra a página de manual, que é este manual numa página só.

- **A língua** é a da ajuda: a opção `help_language` do [arquivo de configuração](configuration.md#o-arquivo-de-configuração), `"auto"` (de `LC_ALL`, `LC_MESSAGES` e `LANG`) ou um código como `"en"` ou `"pt"`. O que uma língua ainda não tem vem em inglês.
- **Num terminal** ela passa pelo `man -l -`. Onde isso falha, pelo `groff -man -Tutf8` e pelo programa de `PAGER`, ou `less -R` sem `PAGER`.
- **Com a saída redirecionada**, ou sem `man` nem `groff` (Windows), sai o código-fonte da página, em roff.

Os pacotes `.deb` e `.rpm` instalam a página, então `man xy` a mostra. A partir de um binário avulso ou do Cargo:

```bash
mkdir -p ~/.local/share/man/man1 && xy --man > ~/.local/share/man/man1/xy.1
```

## Começar com uma configuração comentada

```bash
mkdir -p ~/.config/xylem && xy --default-config > ~/.config/xylem/config.toml
```

Isto sobrescreve um arquivo `config.toml` existente.

## Variáveis de ambiente

| Variável | Efeito |
|---|---|
| `XDG_CONFIG_HOME` | A configuração é lida de `$XDG_CONFIG_HOME/xylem/` em vez de `~/.config/xylem/`. |
| `SHELL` | O shell do terminal integrado. |
| `VISUAL`, `EDITOR` | O editor para `E`, quando nenhum estiver definido na configuração. |
| `PAGER` | O pager do `xy --man` onde o `man` não consegue mostrar a página. |
| `LC_ALL`, `LC_MESSAGES`, `LANG` | A língua da ajuda e do `xy --man`, com `help_language = "auto"`. |
| `XY_DOCKER` | O programa usado para endereços `docker://`. `XY_DOCKER=podman` usa o Podman. |

Dentro do terminal integrado, o Xylem define `XY_TERMINAL=1` e, no bash, zsh
e fish, `XY_TAGGED` com os caminhos dos arquivos marcados. Veja
[o terminal integrado](terminal.md).

Veja também: [configuração](configuration.md).
