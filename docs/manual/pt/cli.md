# A linha de comando

```
xy [--cwd-file ARQUIVO] [ONDE]
xy --view ARQUIVO
```

## O que abrir

| `ONDE` | Abre |
|---|---|
| nada | o diretório atual |
| `DIRETÓRIO` | esse diretório, como a raiz da árvore |
| `user@host:` ou `user@host:CAMINHO` | uma máquina por SSH, no diretório pessoal ou em `CAMINHO` |
| `ssh://[user@]host[:porta][/CAMINHO]` | o mesmo, especificando a porta |
| `docker://[user@]container[/CAMINHO]` | um container em execução, via `docker exec` |

Os mesmos endereços funcionam no comando `L` (Log) dentro do Xylem. Veja
[máquinas remotas](remote.md).

## Um arquivo no visualizador

`xy --view ARQUIVO` mostra um arquivo deste disco no [visualizador](viewer.md), como o `V` faz, e nada mais do programa: um pager para tudo o que o visualizador lê (texto, tabelas, livros, imagens, PDF, relatórios).

- **Q ou Esc** volta ao shell. O código de saída é 0.
- **V e Enter não fazem nada.** No gerenciador de arquivos elas fecham o visualizador porque o abrem a partir da lista; aqui nenhuma tecla o abriu.
- **As teclas do visualizador** funcionam como depois do `V`: andar e GOTO, a busca, hexadecimal e texto, quebra de linha e números de linha, a codificação, o filtro de linhas e o de uma tabela, as páginas de um livro, de um gibi ou de um PDF, as opções do leitor, o diff do Git, a ajuda (F1).
- **E** abre o seu editor no arquivo e volta ao visualizador com o conteúdo novo.
- **Uma tecla que sairia do visualizador** é recusada, e o visualizador diz `Not available with --view`: hoje é o Batch dos registros (Ctrl+B).
- **O que vem depois de `--view` é o nome**, seja qual for a aparência: `xy --view -x` mostra o arquivo `-x`.
- **Um nome que não pode ser mostrado** é dito antes de a tela mudar, com código de saída 1: `cannot view FILE` e o motivo, ou `FILE is a directory`. `--view` recebe um arquivo e não combina com um diretório nem com `--cwd-file`.
- **Um arquivo cuja leitura falha depois disso** (numa montagem lenta, onde ele é lido em segundo plano e Esc cancela) encerra o programa com o motivo e código de saída 1.

O arquivo passa pelos mesmos leitores e pelos mesmos processos à parte que com o `V`, com os mesmos limites ([Segurança](security.md)). Ainda não lidos assim: a entrada padrão, vários arquivos, um arquivo de outra máquina ou de dentro de um arquivo compactado.

## Opções

| Opção | O que faz |
|---|---|
| `--view ARQUIVO` | Mostra `ARQUIVO` no visualizador e nada mais; Q ou Esc sai. Veja [Um arquivo no visualizador](#um-arquivo-no-visualizador). |
| `--cwd-file ARQUIVO` | Ao pressionar Alt+Q, grava o diretório atual em `ARQUIVO`. Uma função do shell o lê e muda de diretório. [Sair e mudar o diretório do shell](quit.md) traz a função. |
| `--default-config` | Exibe um arquivo de configuração com todas as opções, seus valores padrão e comentários. |
| `--man` | Exibe a página de manual. Se a saída for redirecionada, grava seu código-fonte troff. |
| `-h`, `--help` | Exibe as opções da linha de comando e o caminho do arquivo de configuração. |
| `-V`, `--version` | Exibe a versão do programa. |

## Instalar a página de manual

Os pacotes `.deb` e `.rpm` a instalam automaticamente. A partir de um binário avulso ou do Cargo:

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
| `XY_DOCKER` | O programa usado para endereços `docker://`. `XY_DOCKER=podman` usa o Podman. |

Dentro do terminal integrado, o Xylem define `XY_TERMINAL=1` e, no bash, zsh
e fish, `XY_TAGGED` com os caminhos dos arquivos marcados. Veja
[o terminal integrado](terminal.md).

Veja também: [configuração](configuration.md).
