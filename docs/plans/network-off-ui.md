# Plano: a rede fora da thread da interface

Etapa 4 do endurecimento para a 1.0. Origem: o que [cloud-opening.md](cloud-opening.md)
deixou síncrono. Numa pasta montada pelo rclone (ou num compartilhamento de rede), cada
leitura é um pedido ao serviço; feita na thread da interface, a tela para até a resposta
chegar, e Esc não é visto.

Os casos, resolvidos um de cada vez, cada um do jeito mais simples. Só depois de prontos
se tira deles o que tiverem em comum (cancelar, prazo, progresso).

Decisões do autor em 2026-12-15: uma branch (`network-off-ui`), um commit por caso; o
Autoview entra na etapa e lê em segundo plano; o Prune lê o ramo pelo rclone.

## O que já existe

`Tree` tem uma fila de leitura com quatro threads (`Reads`). `touch` e `expand` pedem a
pasta e voltam na hora; o laço principal chama `apply_reads`, que põe na árvore o que
chegou, mantendo as marcas, o que já foi lido abaixo e o cursor. Enquanto a pasta sob o
cursor não chega, a janela de arquivos diz `reading...`. Uma montagem que trava segura só
a thread.

## Caso 1: F3 e a releitura depois de uma operação

Hoje `Tree::rescan` lê a pasta na hora. F3 (`Command::Relog`) e a releitura das pastas
tocadas por uma cópia, um move ou um delete (`Pane::rescan_path`) esperam a rede.

- `Tree::reread(id)`: numa pasta lenta, pede a leitura à fila e volta; em disco local,
  faz o `rescan` de sempre. Diz qual dos dois fez.
- F3 diz `Relogging <pasta>...` quando a leitura foi pedida, e a janela mostra
  `reading...` até ela chegar. A lista antiga fica na tela enquanto isso.
- Uma releitura que falha esvazia a pasta e mostra o erro, como o `rescan`.
- Os outros usos de `rescan` (criar pasta e ir a ela, renomear, sair de um archive)
  continuam síncronos: precisam do resultado para pôr o cursor. Ficam anotados aqui.

## Caso 2: ir a um caminho digitado

`Pane::goto` anda pelo caminho lendo cada pasta (`walk(path, true)`). O Treespec, enquanto
se digita, já anda sem esperar e continua quando a pasta chega.

- A janela guarda o destino (`going`). `goto` anda até a primeira pasta lenta ainda não
  lida, pede essa pasta e volta, com o cursor na pasta mais funda já conhecida.
- Quando uma leitura chega, a janela continua a andar dali. Termina ao chegar, ou quando a
  pasta lida não tem o próximo nome (o cursor fica na última que existe, como hoje).
- Qualquer movimento do cursor na árvore, outro `goto`, ou Esc desiste do destino.

Como ficou: `goto` responde `true` quando para numa pasta ainda não lida, para que o Log e
o salto a um bookmark não troquem a raiz da janela. O movimento do cursor é percebido na
chegada da leitura: se o cursor não está mais na pasta em que o `goto` parou, o destino é
abandonado. Esc mostra `Stopped going to <caminho>`.

Fica como está: Tab e Shift+Tab no Treespec (`treespec_complete`, `treespec_sibling`)
ainda leem a pasta na thread da tela, e o Log ainda chama `canonicalize` e `is_dir` no
caminho antes de andar (um `stat` por componente, sem listar pastas).

## Caso 3: abrir o Prune

Hoje lê o ramo pasta por pasta (`start_job`) e depois faz um `stat` de cada pasta, para
deixar de fora outro disco montado dentro do ramo.

- Numa montagem do rclone, o ramo vem de uma vez (`log_branch`, como Branch, Usage e
  Compare): um pedido em segundo plano, com progresso, Esc e a pergunta sobre pedidos
  recusados.
- Sem o `stat` por pasta numa montagem do rclone, como o Usage. Consequência igual à de
  lá: outro disco montado dentro de uma montagem do rclone não seria separado.

Como ficou: Alt+P e o Prune da vista Usage passam por `log_for_view`. Com o ramo todo já
lido, nada é pedido ao rclone e a lista sai do que está na árvore, como antes. A lista é
montada por `prune_list(id, one_disk)`; `prepare_prune` passa `one_disk` falso quando a
pasta está numa montagem do rclone (`App::on_rclone`). Num compartilhamento SMB o `stat`
por pasta continua.

## Caso 4: o viewer e o Autoview

V lê na thread da interface até o limite do viewer (ou o começo, quando abre em janela), e
o Autoview lê cada arquivo por onde o cursor passa. Na nuvem, cada um é um download.

- Numa pasta lenta, a leitura dos bytes vai para uma thread. V mostra que está lendo e
  Esc desiste; a thread presa é abandonada. Quando os bytes chegam, o viewer é montado
  deles na thread da interface, como hoje.
- O Autoview usa a mesma leitura: o painel diz que está lendo, e mover o cursor abandona a
  leitura anterior.
- A decidir ao chegar no caso: os formatos que leem o arquivo de novo depois de abrir
  (pacotes, imagens, tabelas, PDF), que já usam threads ou processos próprios.

Como ficou: `Viewer::open` foi dividido em `Start::read` (abre o arquivo e lê o começo ou
tudo até o limite; é o que roda na thread) e `Viewer::open_read` (monta o viewer dos
bytes). `App::view_read` guarda a leitura de V e de Ctrl+V, `App::autoview_read` a do
Autoview. `table_tick` recolhe o resultado e a tela acorda a cada 100 ms enquanto há
leitura. Descartar a leitura (Esc, cursor em outro arquivo, F7) liga um sinal que faz a
próxima leitura da thread falhar; uma thread parada no `open` ou num `read` fica até o
sistema responder.

Enquanto V lê, as outras teclas continuam valendo, como na abertura de um archive; o
viewer abre quando os bytes chegam. Com Ctrl+V, o arquivo anterior fica na tela com a
nota `Reading <nome> (Esc cancels)`.

Decidido sobre os formatos que leem o arquivo de novo: ficam como estão. Pacotes, imagens
e tabelas já leem em thread ou processo próprio. Continuam na thread da tela, depois dos
primeiros bytes: a janela sobre um arquivo grande (cada trecho lido ao rolar e o `stat` do
`file_stamp`), um documento Office ou binário maior que os bytes lidos, e o começo de um
livro, de um gibi ou de um PDF.

Também continuam síncronos os outros lugares que abrem o viewer: a vista Duplicates, a
vista Usage, os resultados de uma vista (Alt+V), os dois lados de uma comparação e a
volta de uma edição remota.

## Fora desta etapa

- SSH: a leitura remota também é síncrona e tem seu próprio limite; não é montagem.
- O caso sem causa conhecida do BACKLOG (a thread da interface esperando o rclone com um
  archive da montagem sendo lido em segundo plano).

## Testes

Sem rede: `Tree::slow` e `Pane::slow` marcam a árvore como lenta sobre uma pasta
temporária, como nos testes de [cloud-opening.md](cloud-opening.md).
