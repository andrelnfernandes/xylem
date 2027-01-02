# O que é o Xylem

O Xylem é um gerenciador de arquivos que roda no terminal, guiado pelo
teclado: uma árvore de diretórios no topo, os arquivos
do diretório sob o cursor abaixo dela, estatísticas à direita e um menu de
comandos de uma letra no rodapé. O comando é `xy`.

## A tela num relance

![A tela do Xylem com as cinco partes contornadas e numeradas: 1 cabeçalho, 2 árvore, 3 arquivos, 4 estatísticas, 5 rodapé](../../screenshots/tree-parts.png)

| | Parte | O que mostra |
|---|---|---|
| 1 | Cabeçalho | o caminho da pasta sob o cursor, a versão, a data e a hora |
| 2 | Árvore | as pastas, como no painel lateral de um gerenciador de arquivos gráfico: ↑ ↓ movem, → abre uma pasta |
| 3 | Arquivos | os arquivos da pasta sob o cursor; Enter vai até eles |
| 4 | Estatísticas | o espaço no disco, e quantos arquivos foram lidos, estão à mostra e estão marcados |
| 5 | Rodapé | as teclas que funcionam agora: a letra destacada de cada palavra é a tecla dela |

Nada precisa ser decorado. O rodapé sempre mostra as teclas que funcionam
onde você está, e segurar Ctrl ou Alt, ou apertar F4, mostra as outras. F1
abre a ajuda do que está na tela, Esc fecha o que foi aberto, e um comando
que apaga ou sobrescreve pergunta antes. [A tela](screen.md) descreve cada
parte em detalhe.

## Leitura de diretórios (Log)

O Xylem lê um diretório para a memória quando você solicita, e o mantém lá.
Isso se chama leitura (*logging*). `→` lê um diretório, `*` lê todo o ramo
sob o cursor e `-` libera o ramo da memória.

Dois comandos listam arquivos lidos de mais de um diretório de uma só vez: `B`
(Branch) lista os arquivos do diretório e de tudo abaixo dele, e `S`
(Showall) lista todos os arquivos lidos. Nessas listas você marca arquivos com
`T`, e os comandos com Ctrl atuam sobre os arquivos marcados: Ctrl+C copia,
Ctrl+D exclui, Ctrl+R renomeia com uma máscara.

Arquivos em um diretório que não foi lido não aparecem em nenhuma lista e não
são afetados por nenhum comando.

## O que os comandos cobrem

| Para fazer isto | Use | Tópico |
|---|---|---|
| Copiar ou mover, com ou sem os caminhos de origem | `C`, `M`, Ctrl+C, Alt+C | [Copiar e Mover](copy-move.md) |
| Excluir, e restaurar o que foi para a lixeira | `D`, Ctrl+Z | [Excluir](delete.md) |
| Renomear um arquivo, ou vários com uma máscara | `R`, Ctrl+R | [Renomear](rename.md) |
| Exibir apenas alguns arquivos, por nome, data ou tamanho | `F` | [Filespec](filespec.md) |
| Comparar dois diretórios | `C` na árvore | [Comparar](compare.md) |
| Ver um arquivo como texto, hexadecimal ou tabela | `V` | [O visualizador](viewer.md) |
| Abrir ZIP, 7z e TAR como diretórios | Alt+F5 | [Arquivos compactados](archives.md) |

[Os menus](menus.md) explica como as teclas estão organizadas, e
[os comandos](commands.md) lista todos eles.

[Comparações](comparison.md) põe o Xylem ao lado de outros gerenciadores de
arquivos para o terminal.

## O que o Xylem deixa para outros programas

Algumas coisas o Xylem não faz sozinho, de propósito: um programa dedicado as
faz melhor, e o Xylem o traz para dentro.

- **Edição hexadecimal:** O Xylem não tem um editor hexadecimal próprio: escrever e manter um seria muito
  trabalho para pouco uso, e editar bytes à mão é um jeito fácil de corromper
  um arquivo. Em vez disso, E num arquivo binário abre o `hexedit`, `heh`,
  `bvi` ou `dhex` (o que estiver instalado, ou o que você escolher) dentro da
  moldura e das cores do Xylem, ou um gráfico como o ImHex ou o GHex. Veja
  [Edit](execute.md). É uma ferramenta para poucos e escreve por cima dos bytes sem volta: por isso vem desligado até você ligar no F12, e lá está como distingui-lo do visualizador.
- **Editar texto:** o seu editor (`$VISUAL`, `$EDITOR` ou o definido no F12),
  e um editor diferente por tipo de arquivo, se você quiser (`[editors]`).
- **SSH:** o `ssh` do sistema, então suas chaves, o agente, o `~/.ssh/config`
  e os *jump hosts* funcionam como em qualquer outro lugar.
- **Armazenamento em nuvem:** Google Drive, S3 e outros via `rclone mount`; o
  Xylem reconhece a montagem e se adapta. Veja
  [armazenamento em nuvem](cloud.md).
- **Git:** o próprio programa `git`.
- **Paginar texto puro:** o `less`, pelo que ele faz melhor: mostra a saída de um comando enquanto o comando ainda escreve, acompanha como o `tail -f` e gasta menos memória. O `xy --view` pode parecer a exceção desta lista, e a diferença para o editor hexadecimal é o custo: um editor de bytes teria de ser escrito e mantido, enquanto o visualizador já estava pronto e o `--view` só o alcança a partir do shell, para o que um pager não lê (tabelas, PDF, livros, figuras, arquivos compactados). Veja [Um arquivo no visualizador](cli.md#um-arquivo-no-visualizador).
- **Abrir arquivos** (O): o programa do ambiente gráfico para cada tipo
  (`xdg-open`).
- **Imprimir:** `lp %t` com o eXecute.
- **Outros formatos de arquivo compactado:** o seu
  compactador, com o eXecute ou no terminal.

## Arquivos em que você não confia

O Xylem lê cada arquivo como se tivesse sido preparado para atacá-lo. Ver um
arquivo não executa nada dele, extrair um arquivo compactado não grava fora do
destino e cada leitor para em um limite de tamanho.
[Segurança](security.md) lista os limites e o que não está coberto.
