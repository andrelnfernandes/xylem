# Encontrar arquivos e pastas

O Xylem tem várias formas de encontrar coisas. Cada uma responde a uma
pergunta diferente, e elas se dividem em três grupos: ir a um lugar, filtrar a
lista e olhar dentro dos arquivos.

| Você quer | Tecla | O que você obtém |
|---|---|---|
| *Aquela* pasta, por pedaços do nome | `\|` na árvore | o cursor da árvore vai até ela ([Busca aproximada](fuzzy.md)) |
| *Aquele* arquivo da lista, por pedaços do nome | `\|` na janela de arquivos | o cursor de arquivos vai até ele ([Busca aproximada](fuzzy.md)) |
| Um caminho que você conhece, nível por nível | `\` ou `/` | o cursor da árvore segue o que você digita ([Treespec](treespec.md)) |
| O próximo nome que começa com uma letra | Shift+letra | o cursor vai até ele ([A janela da árvore](tree.md)) |
| Os arquivos com este nome, data ou tamanho | `F` | a lista mostra só eles, até ser mudada ([Filespec](filespec.md)) |
| Os arquivos com estas palavras no nome ou no texto, ou que atendem a uma condição | `K` | os resultados enquanto você digita; Enter os torna a lista ([seeK](sql.md)) |
| Os arquivos marcados com este texto | Ctrl+S | os outros são desmarcados ([Busca nos arquivos marcados](search.md)) |

## Ir a um lugar

A **busca aproximada** (`|`), o **Treespec** (`\`, `/`) e **Shift+letra**
movem o cursor, e não mudam mais nada. Use `|` quando você lembra um pedaço do
nome mas não onde ele está; o Treespec quando sabe o caminho; Shift+letra para
pular dentro da pasta em que está.

## Filtrar a lista

O **Filespec** (`F`) e o **seeK** (`K`) decidem quais arquivos a janela de
arquivos mostra, e o filtro fica até você mudá-lo: o título da janela o
mostra. `F` é para nomes, datas e tamanhos; o seeK para palavras no nome ou
no texto, ou uma condição SQL sobre tudo o que o Xylem sabe de um arquivo.
Eles valem juntos, e o Ctrl+T então marca todos os arquivos que passaram.

O seeK olha na pasta e nas subpastas, lendo do disco as que ainda não foram
lidas; Tab na caixa dele muda isso para esta pasta, a lista, os arquivos
marcados ou o disco todo. Enter torna os resultados a lista. Um catálogo do
disco (Alt+N na caixa) faz o disco todo responder em segundos.

## Olhar dentro dos arquivos

O **seeK** (`K`) lê por conta própria o texto dos arquivos, e é instantâneo
num ramo indexado com Alt+N na sua caixa: palavras encontram arquivos pelo
nome ou pelo texto, e `content LIKE '%texto%'` é parte de uma condição. O **Ctrl+S**
procura um trecho de texto nos arquivos marcados e desmarca os que não o
têm, e o Ctrl+V depois mostra cada ocorrência.

Passo a passo: [encontrar arquivos pelas palavras](howto-seek-words.md),
[indexar uma pasta](howto-seek-index.md) e
[procurar no disco todo](howto-seek-disk.md). Um índice ocupa espaço no cache
do Xylem, cerca de 40% do texto que cobre:
[as medidas](sql.md#o-espaço-que-um-índice-ocupa).

Os dois leem UTF-8, UTF-16 e Windows-1252. A diferença está no que deixam:
o seeK faz dos arquivos encontrados a lista e não marca nada; o Ctrl+S fica
na lista que você tem, tira a marca dos arquivos sem o texto e guarda o texto
para o **Espaço** no Ctrl+V. O Ctrl+S também procura bytes (hex).

## Marcar o que foi encontrado

Cada uma dessas formas termina em marcas quando você quer agir sobre muitos
arquivos:

- `|`: Ctrl+T marca o resultado escolhido; Alt+T marca a lista.
- `K`: Ctrl+T na caixa marca o resultado escolhido; depois do Enter, Ctrl+T
  marca a lista toda.
- `F`: Ctrl+T marca todos os arquivos que passaram.
- O Ctrl+S deixa marcados só os arquivos que têm o texto.

Depois, Ctrl+C, Ctrl+M, Ctrl+D e Batch agem sobre os arquivos marcados. Veja
[Marcações](tagging.md).
