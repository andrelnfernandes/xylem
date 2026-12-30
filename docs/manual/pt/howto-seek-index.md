# Indexar uma pasta para achar palavras na hora

Este procedimento faz um índice das palavras de `~/projects`, para que o seeK
responda a uma busca por palavras a partir do índice em vez de ler os
arquivos.

## Passo a passo

1. Na árvore, posicione o cursor sobre `projects`, pressione `K` e digite
   `landlock`. A linha `Text` diz que os arquivos foram lidos do disco:
   `○ 93 files read from the disk, no index here`.
2. Pressione Alt+N. Os índices abrem; o rodapé indica a pasta que o W indexa:
   `W words of ~/projects`.
3. Pressione `W`. O Xylem lê os arquivos de texto da pasta e das subpastas e
   guarda as suas palavras. O rodapé diz o que foi feito: `Indexed
   /home/user/projects: 64 files indexed, 0 already up to date; left out:
   29 binary`.
4. Pressione Esc. A caixa busca de novo, e a linha `Text` agora diz `● the
   index of this folder answered for all 93 files`.

![Os quatro passos: landlock lido do disco, Alt+N, W indexando a pasta, e Esc com o índice respondendo](../../screenshots/howto-seek-index.gif)

Alt+W na caixa faz os passos 2 e 3 com uma tecla só.

## Mantê-lo atualizado

O índice não se atualiza sozinho. Um arquivo alterado depois de indexado
(outro tamanho ou data) é lido de novo pela caixa, então a resposta nunca
fica errada, só mais lenta. Para atualizar o índice, abra os índices com
Alt+N e pressione Enter na linha dele: só os arquivos que mudaram são lidos
de novo, e os que sumiram são removidos.

No diretório pessoal do autor, com 949.174 arquivos, o primeiro índice levou
6 minutos e 21 segundos; atualizá-lo depois que 27 arquivos mudaram levou 12
segundos.

## Quanto custa

O índice é uma cópia das palavras dos arquivos de texto, mantida no cache do
Xylem (`~/.cache/xylem/index`). O tamanho dele segue a quantidade de texto,
não o tamanho da pasta: arquivos binários são só marcados como binários. Uma
pasta de código-fonte ou de logs pode ter um índice perto da metade do seu
texto; uma pasta de fotos e vídeos, um pequeno.
[O espaço que um índice ocupa](sql.md#o-espaço-que-um-índice-ocupa) traz as
medidas, e [outro procedimento](howto-seek-space.md) mostra como ver e apagar
índices.

Ficam fora do índice: arquivos binários, arquivos acima de 64 MiB, links
simbólicos, e as pastas e arquivos de `index_ignore` (`.git`, `target`,
`node_modules`, `.ssh`, `.gnupg`, `.env`, `*.key`, `*.pem`, `id_rsa`,
`id_ed25519`). A caixa lê esses por conta própria, e a linha `Text` então
mostra `◐` e onde está a maioria deles.

## Quando indexar

- **Vale a pena:** uma pasta em que você procura palavras com frequência, com
  muito texto: código, notas, logs, e-mails exportados como texto.
- **Não vale a pena:** uma pasta em que você procura uma vez, ou uma de fotos,
  vídeos e arquivos compactados, em que há pouco texto a guardar. Uma busca
  por nome, data ou tamanho nunca precisa de índice.

Veja também: [seeK](sql.md#um-índice), [encontrar arquivos pelas palavras](howto-seek-words.md),
[um catálogo do disco todo](howto-seek-disk.md).
