# Procurar no disco inteiro com um catálogo

Este procedimento faz um catálogo do disco e depois acha todos os arquivos
`.mp4` nele, inclusive em pastas fora da árvore.

## Passo a passo

1. Na árvore, posicione o cursor sobre `projects` e pressione `K`.
2. Pressione Alt+N e depois `F`. O Xylem percorre o disco em que `projects`
   está, a partir do topo, e guarda o nome, o tamanho, as datas e o dono de
   cada arquivo. Uma linha é acrescentada aos índices: `Files of the disk
   /home`, com a contagem de arquivos e a data.
3. Pressione Esc e depois Tab. A linha `Where` passa para `the whole disk`.
4. Digite `ext = 'mp4'`. Os resultados vêm primeiro do catálogo; a linha
   abaixo de `Where` diz então que o disco foi conferido: `/home · checked
   the disk since the catalog of …: 33 folders, 0 new files`.
5. Pressione Enter. Os resultados estão fora da árvore da janela, então a
   caixa pergunta se o topo do disco passa a ser a árvore. Pressione Enter de
   novo: a janela de arquivos lista os arquivos.

![Os cinco passos: K em projects, Alt+N e F fazendo o catálogo, Esc e Tab para o disco todo, ext = 'mp4' achado pelo catálogo, e Enter duas vezes listando os 2 arquivos](../../screenshots/howto-seek-disk.gif)

Quando o topo do disco passa a ser a árvore, o que tinha sido lido (*logged*)
antes é descartado, as marcações inclusive. Esc na pergunta mantém a árvore
como estava.

## Com e sem catálogo

Sem catálogo, o seeK no disco todo percorre todas as pastas a cada busca, o
que leva mais ou menos o tempo de um `find /`. Com um, os resultados do
catálogo chegam em segundos, e a varredura então roda como antes, para
acrescentar o que é novo e tirar o que sumiu. Quando a varredura termina, a
resposta é a mesma nos dois casos.

O catálogo ocupa cerca de 60 bytes por arquivo no cache do Xylem
(`~/.cache/xylem/catalog`). Num disco Linux de 1,8 milhão de arquivos, ele
levou cerca de 20 segundos para ser feito e ocupou 110 MB. Ele guarda nomes,
tamanhos, datas e donos, não o texto dos arquivos: uma busca por palavras no
disco todo ainda lê os arquivos, e pergunta antes.

O catálogo não se atualiza sozinho. Enter na linha dele nos índices (Alt+N)
o faz de novo.

## Quando não se comporta como esperado

- **Não há `the whole disk` na linha.** Em outra máquina, dentro de um arquivo
  compactado e numa montagem de nuvem, o seeK não procura no disco todo.
- **Um arquivo que você acabou de criar falta no início.** O catálogo não o
  tem; a varredura o acha um momento depois.
- **Faltam arquivos ocultos.** A varredura os deixa de fora enquanto os
  arquivos ocultos não são mostrados na árvore.

Veja também: [o disco todo](sql.md#o-disco-todo),
[um catálogo do disco](sql.md#um-catálogo-do-disco),
[o espaço que os índices ocupam](howto-seek-space.md).
