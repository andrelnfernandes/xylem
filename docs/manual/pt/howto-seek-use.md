# Usar os arquivos que o seeK encontrou

Este procedimento acha os arquivos JPG maiores que 1 MB abaixo de
`~/projects`, coloca-os num zip e grava um arquivo CSV com o nome e o tamanho
de cada um.

## Passo a passo

1. Na árvore, posicione o cursor sobre `projects` e pressione `K`.
2. Digite `ext = 'jpg' AND size > 1000000` e pressione Enter. A janela de
   arquivos lista os 12 arquivos encontrados.
3. Pressione Ctrl+T. Os 12 arquivos são marcados.
4. Pressione Ctrl+F5, digite `big-photos.zip` e pressione Enter. O rodapé
   exibe `Archived 12 files into /home/user/projects/big-photos.zip`.
5. Pressione Ctrl+B, digite `big-photos.csv` e pressione Enter. O Xylem pede
   uma linha a gravar para cada arquivo marcado.
6. Digite `%N;%S` e pressione Enter. O rodapé exibe `Wrote 12 lines to
   /home/user/projects/big-photos.csv`.

![Os seis passos: a condição e Enter, Ctrl+T, Ctrl+F5 fazendo big-photos.zip, Ctrl+B nomeando big-photos.csv, e a linha %N;%S gravando-o](../../screenshots/howto-seek-use.gif)

O `big-photos.csv` fica então com uma linha por arquivo, como
`DSC_01.jpg;1777400`. Na linha, `%N` é o nome e `%S` o tamanho; em minúsculas
(`%n`, `%s`) eles saem entre aspas para o shell. [Batch](execute.md#batch-ctrlb)
lista os outros: o caminho, a pasta, o nome sem extensão.

## Outras coisas a fazer com eles

A lista do seeK é uma lista de arquivos como qualquer outra. Com os arquivos
marcados:

| Para | Pressione |
|---|---|
| copiá-los para uma pasta | Ctrl+C |
| copiá-los mantendo as pastas | Alt+C ([como](howto-copy-with-paths.md)) |
| movê-los | Ctrl+M |
| excluí-los, ou enviá-los para a lixeira | Ctrl+D |
| renomeá-los com um contador | Ctrl+R ([como](howto-rename-mask.md)) |
| usá-los num comando do shell | Alt+X, e o Alt+O os digita ([como](howto-terminal-tagged.md)) |
| gravar um script com um comando por arquivo | Ctrl+B, um nome terminado em `.sh`, e uma linha como `convert %f %b.png` |

Esc volta à pasta, sem a busca; as marcações são preservadas.

Veja também: [seeK](sql.md), [Marcações](tagging.md),
[escolher arquivos com uma condição](howto-sql-filter.md).
