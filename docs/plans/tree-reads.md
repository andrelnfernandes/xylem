# Plano: ler a árvore com várias threads

Pedido do autor em 2027-01-02 ("o log do disco com n threads"). Está no BACKLOG como
"Reading the tree with several threads on local disks", com a regra de medir primeiro.
É polimento de desempenho, dentro do caminho da 1.0.

**Estado: aprovado pelo autor em 2027-01-02, com `min(núcleos, 8)` threads.** A medição
com o cache frio (etapa 2) pode mudar esse número.

## Como é hoje

- Um log de ramo (`*`, o Branch e o Showall que logam antes de mostrar, o Compare com
  `B`, o Usage com Alt+U) é um `LogJob` que o `Tree::run_job` (`src/model/tree.rs`)
  avança na thread principal: um diretório por vez, dentro do orçamento de tempo de cada
  quadro, para o progresso aparecer e o Esc ser visto.
- Cada diretório custa um `read_dir` e um `stat` por entrada (`read_dir_entries`).
- Os quatro leitores de `Reads` (`READERS = 4`) só servem montagens lentas (rclone,
  SMB), onde cada pedido vai pela rede.
- O Usage limita o log a um disco (`LogJob::one_disk`). Para cada subpasta,
  `Tree::device` chama `reads_slowly`, que chama `info::mount_of`, que lê de novo a
  lista inteira de montagens do sistema (`/proc/self/mountinfo` no Linux).

## O que foi medido (2027-01-02)

Máquina do autor: 8 núcleos, SSD com ext4 sob LVM, Linux. Build de release. Um
protótipo (não commitado; guardado em `~/.cache/xt-dev/tree-reads-bench.patch` e, só o módulo de teste, em `~/.cache/xt-dev/tree-reads-bench.rs`) põe `n`
threads lendo com o mesmo `read_dir_entries`, e a thread principal só põe na árvore o
que volta e pede os filhos. Cache do sistema **quente** (cada árvore lida antes); o
cache frio precisa de root para esvaziar (`drop_caches`) e ficou por medir.

| Árvore | Hoje | 1 thread | 2 | 4 | 8 | 16 |
|---|---|---|---|---|---|---|
| `/usr` (26 mil pastas, 339 mil arquivos) | 0,74 s | 0,80 s | 0,44 s | 0,25 s | 0,20 s | 0,19 s |
| `/usr` limitado a um disco (o caminho do Usage) | 2,13 s | — | — | — | — | — |
| `/` inteiro (239 mil pastas, 2,5 milhões de arquivos) | 5,6 s | 6,1 s | 3,5 s | 2,2 s | 1,7 s | 2,0 s |

Para comparar, no mesmo `/usr` quente: `find -xdev` 0,28 s (só os nomes), `find -printf
'%s %T@'` 0,59 s (com `stat`, como o Xylem), `fd -u` 2,55 s.

O que os números dizem:

1. **Com 8 threads, o log fica 3,3 a 3,7 vezes mais rápido** com o cache quente. Acima de
   8 (o número de núcleos) não ganha, e com 16 piora no disco inteiro.
2. **O limite de um disco custa quase três vezes o log** (2,13 s contra 0,74 s), por
   reler a lista de montagens a cada pasta. É um conserto à parte, pequeno, e vale com ou
   sem threads.
3. Com o cache frio o ganho deve ser maior num SSD (vários pedidos na fila do disco ao
   mesmo tempo) e menor num disco giratório (a cabeça pula entre pastas). Isso é o que
   falta medir antes de fixar o número de threads.

## O desenho

### 1. O limite de um disco sem reler as montagens

- `reads_slowly` e `device` param de chamar `mount_of` a cada pasta: a lista de
  montagens é lida uma vez por job (ou guardada no `Tree` com uma data, relida se
  passar de alguns segundos), e a busca do ponto de montagem usa essa cópia.
- O `stat` da pasta para saber o disco continua, mas sai da thread principal na etapa 2.

### 2. Os leitores no disco local

- O `Tree` ganha um conjunto de leitores para o disco local, do mesmo jeito que `Reads`:
  uma fila, threads que leem com `read_dir_entries` e um canal de volta. A fila é
  última-a-entrar-primeiro-a-sair, como hoje, para o log descer por um ramo antes de
  abrir o seguinte, o que segura a memória da fila.
- **Quantos (?):** recomendação, `min(núcleos, 8)`, pelo que foi medido; 4 se o cache
  frio mostrar que mais threads atrapalham num disco giratório. Um número na
  configuração só se alguém pedir.
- A thread principal, dentro do orçamento de cada quadro, tira do canal o que chegou:
  cria os nós, põe os arquivos, marca `scanned` e `expanded` como o `run_job` faz, conta
  `dirs` e pede os filhos. Nada muda na árvore fora da thread principal.
- **A ordem:** os filhos de cada pasta continuam ordenados (o `read_dir_entries` já
  ordena). O que muda é a ordem em que as pastas entram no vetor de nós, e nada no
  código depende dela: o fuzzy, o Showall e o Usage percorrem pelos filhos. Um teste
  confere que a árvore lida com threads é igual à lida em série.
- **Um disco só:** o leitor faz o `stat` da pasta e devolve o dispositivo junto; uma
  pasta de outro disco volta sem ser lida, e a thread principal não pede os filhos dela.
- **Ler de novo (`again`):** o leitor lê, e a thread principal aplica com o `apply` que
  já existe, guardando as marcações.
- **Esc:** fecha a fila e descarta o que ainda chegar. Uma thread presa numa montagem
  que travou fica para trás, como em `Reads`.
- **Erros:** a pasta sem permissão volta com o erro, que vai para `error` do nó, como
  hoje.
- **O que não muda:** montagens lentas continuam com `Reads` e os seus 4 leitores (o
  rclone dita o ritmo); máquinas remotas (`lister`) e arquivos compactados
  (`is_virtual`) continuam em série. A escolha é por pasta, como hoje: uma montagem
  lenta dentro de um ramo local vai para `Reads`.
- **O progresso:** o rodapé continua dizendo quantas pastas já foram lidas e quantas
  esperam; "esperam" passa a contar as que estão na fila e as que estão sendo lidas.

### 3. Fora desta etapa, a medir depois

- `sort_by_key` com `sort_key` cria uma `String` em minúsculas a cada comparação; um
  `sort_by_cached_key` faz isso uma vez por nome. Medir no perfil antes de mudar.
- O Showall de milhões de arquivos, que tem a sua própria entrada no BACKLOG.
- O walk do seeK no disco inteiro (`src/disk_walk.rs`) usa uma thread só; pode usar os
  mesmos leitores depois.

## Segurança

- Os leitores só leem: `read_dir` e `stat`, sem seguir links simbólicos, como hoje.
- Nenhum dado da árvore é mexido fora da thread principal; as threads só devolvem o que
  leram pelo canal.
- O limite de memória da árvore é o de hoje: as threads não leem à frente sem fim,
  porque a fila só recebe as pastas que a thread principal pediu.

## Testes

- A árvore lida com threads é igual à lida em série: os mesmos nós, filhos na mesma
  ordem, os mesmos arquivos, numa árvore gerada com pastas vazias, sem permissão, links
  simbólicos e nomes com maiúsculas.
- O limite de um disco: um teste que conta as leituras da lista de montagens (uma por
  job), e o de hoje que confere que outro disco fica de fora.
- Esc no meio: o job para, a árvore fica consistente e o que chega depois é descartado.
- `again`: as marcações ficam depois de ler de novo.
- Os testes de `LogJob` que já existem continuam passando, inclusive o de orçamento
  zero (um passo por chamada).

## Etapas

1. O limite de um disco sem reler as montagens, com o teste. Pequena e separada.
   **Feita em 2027-01-02:** o `Tree` guarda a lista de montagens por 2 s
   (`MOUNTS_FRESH`), e `info::mount_in` procura o ponto de montagem nessa cópia. O log
   de `/usr` limitado a um disco caiu de 2,13 s para 0,82 s (sem o limite, 0,76 s).
   Testes: `a_log_on_one_disk_reads_the_mounts_once` e
   `the_mounts_are_read_again_once_stale`.
2. **Medir com o cache frio** (o autor, com `sudo sh -c 'echo 3 >
   /proc/sys/vm/drop_caches'` antes de cada rodada; o comando está no patch do
   protótipo) e fixar o número de threads.
3. Os leitores no disco local, com os testes acima.
   **Feita em 2027-01-02:** `LocalReads` (até `LOCAL_READERS_MAX = 8` threads, ou o
   número de núcleos se for menor) vive dentro do `LogJob`, começa no primeiro passo e
   para quando o job é largado (Esc). O `run_job` pede as pastas aos leitores e põe o que
   volta na árvore (`put_read`, `put_reread`), pelo menos uma pasta por chamada; o
   caminho antigo ficou como `run_job_here`, para máquinas remotas e arquivos
   compactados, e as montagens lentas continuam lidas na thread principal. Medido em
   release, cache quente: `/usr` 0,74 s → 0,22 s; `/` 5,7 s → 1,9 s; `/usr` num disco só
   (Usage) 0,88 s → 0,23 s.
4. Conferir no tmux: `*` na raiz, o Usage de `/`, Esc no meio, um relog, e uma pasta
   sem permissão.
   **Feita em 2027-01-02:** `*` em `/usr` (25.939 pastas, o rodapé com o progresso),
   `*` em `/` com Esc no meio (as threads acabam), Usage de `/` (outros discos de fora).
5. Medir de novo, com o cache quente e o frio, e pôr os números nas notas da versão.
6. Manuais por último: a nota da versão nas 6 línguas; o resto do manual não muda
   (a ordem e as teclas são as mesmas).
