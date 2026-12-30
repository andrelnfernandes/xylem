# Ver e liberar o espaço dos índices

Este procedimento lista os índices mantidos pelo seeK, com o que cada um
ocupa, e apaga um deles.

## Passo a passo

1. Na árvore, pressione `K` para abrir a caixa do seeK.
2. Pressione Alt+N. Os índices abrem, uma linha para cada: um índice de
   palavras com o seu tamanho, um catálogo de disco com a sua contagem de
   arquivos, e a data em que cada um foi feito. Aqui, `W` e `F` fazem um de
   cada antes.
3. Navegue até o índice a apagar e pressione Del. O Xylem pergunta: `Delete
   the index of the words of /home/user/projects? (it can be made again)`.
4. Pressione `Y`. O rodapé exibe `The index of /home/user/projects was
   deleted`, e a linha dele some.

![Os quatro passos: K, Alt+N com W e F fazendo um índice e um catálogo, Del no índice, e Y apagando-o](../../screenshots/howto-seek-space.gif)

Apagar um índice libera o espaço dele e nada mais: nenhum arquivo da pasta é
tocado. O seeK então volta a ler os arquivos, como fazia antes do índice.

## Quanto espaço

Um índice de palavras ocupa espaço na proporção do texto dos arquivos que
cobre. Medido no Linux, com o `index_ignore` padrão:

| Pasta | Arquivos | Índice | Feito em | Atualizado em |
|---|---|---|---|---|
| o código-fonte do Xylem (148 MB, dos quais cerca de 9,3 MB de texto) | 19.810, dos quais 3.505 de texto | 3,9 MB | 1,1 s | 0,3 s |
| o diretório pessoal do autor | 949.174, dos quais 447.112 de texto | cerca de 1 GB | 6 min 21 s | 12 s |

Um catálogo de disco ocupa cerca de 60 bytes por arquivo: 110 MB para 1,8
milhão de arquivos.

Os índices ficam no cache do Xylem, em pastas que só o seu usuário pode ler:

| | Linux, macOS, BSD | Windows |
|---|---|---|
| Índices de palavras | `~/.cache/xylem/index` | `%LOCALAPPDATA%\xylem\cache\index` |
| Catálogos | `~/.cache/xylem/catalog` | `%LOCALAPPDATA%\xylem\cache\catalog` |

Fora do Windows, `XDG_CACHE_HOME` muda o lugar de `~/.cache`. Excluir essas
pastas apaga todos os índices; o Alt+N então não lista nenhum.

A linha do topo dos índices os conta: `1 index kept in Xylem's cache`.

Veja também: [um índice](sql.md#o-espaço-que-um-índice-ocupa),
[indexar uma pasta](howto-seek-index.md),
[achar o que enche o disco](howto-disk-space.md).
