# Plano: os leitores de tabelas num processo à parte

Pedido do autor em 2026-12-14. Fecha pela contenção os itens 4 e 5 de Security do
`BACKLOG.md`: o SQLite e o zstd do Parquet são C, e o leitor de ODS monta a
planilha inteira na memória. O caminho já estava apontado em
[sandbox-pdf.md](sandbox-pdf.md) ("o mesmo caminho serve depois ao SQLite e ao
zstd do Parquet").

**Estado (2026-12-15):** etapas 1 e 2 feitas na branch `table-worker`. O viewer
ainda lê o Parquet no próprio processo: passa a usar o processo novo na etapa 3.

## Por quê

Hoje esses leitores rodam numa thread do processo principal. O que os limita é o
que cada biblioteca aceita: o `progress_handler` do SQLite, o `Budget` entre
registros, o `parquet_pages` recusando páginas grandes. O que escapa:

- uma falha de memória no SQLite ou no zstd tem o processo inteiro à mão: os
  arquivos do usuário, a rede, o ssh aberto;
- um `.ods` pequeno pede até 100 milhões de células (cerca de 3 GiB), e nem o
  tempo nem o Esc param essa parte;
- uma página de Parquet é descomprimida inteira, e o Esc espera por ela;
- por isso SQLite e Parquet só abrem com V, nunca no Autoview.

Num processo preso, com teto de memória e morto pelo viewer no prazo ou no Esc,
os quatro deixam de depender da biblioteca.

## A costura que já existe

Conferido no código em 2026-12-14:

- O viewer só fala com os leitores por dois traits de `src/viewer/records.rs`:
  `RecordSink` (recebe `sheets`, `first_view`, `columns`, `columns_cut`,
  `structure` e `record`) e `RowSource` (`read_from(from, budget, sink)` e
  `count(budget, progress)`).
- A janela sobre uma tabela grande reabre a fonte por um `Opener`
  (`table_window.rs`), na thread que vai ler, e lê de `WINDOW_ROWS` (2.000) em
  2.000 linhas.
- As leituras partem de poucos lugares: `tabular_loader::load_sqlite`,
  `load_sqlite_windowed`, `load_parquet`, `load_spreadsheet`, e
  `records::read_table` no Batch (`batch.rs`).
- Os valores atravessam como `Cell` (`Null`, `Bool`, `Int`, `Float`, `Text`,
  `Bytes`), que já é um formato fechado.
- O processo de ebooks (`typeset/worker.rs`) já importa de
  `crate::viewer::pdf` os limites, o sandbox, os quadros e o `Refusal`.

Então o processo novo entra como mais uma implementação de `RowSource`: um
representante que manda o pedido pelo pipe e entrega ao `RecordSink` o que
voltar. O grid, a janela, o filtro e o Batch não mudam.

## O desenho

### Etapa 1: o que é comum sai de `pdf/` (feita)

Um módulo `src/viewer/worker/` com o que os três processos usam, movido sem
mudar o comportamento:

- `limits` (o teto de memória nos três sistemas, sem core);
- `sandbox` (Landlock e seccomp), com a lista de chamadas vinda de quem chama: a
  do PDF e a dos ebooks são as de hoje, a das tabelas é outra;
- `read_frame`, `write_frame` e `read_frame_within`;
- do lado do viewer, o `Process` de `pdf/client.rs`: iniciar, esperar com prazo
  olhando o Esc a cada 20 ms, matar, guardar o fim do stderr, contar as mortes
  seguidas, distinguir a morte por memória e a pelo sandbox.

`pdf/` e `typeset/` passam a usar o módulo. Os testes dos dois continuam
passando sem mudança: é o critério de pronto desta etapa.

Como ficou: `worker/limits.rs` e `worker/sandbox.rs` vieram de `pdf/` como
estavam; `worker/frames.rs` tem os três `*_frame` e o teste deles;
`worker/process.rs` tem o `Process`, o programa a iniciar e a opção do sandbox.
O `Process` devolve um `Death` (sem memória, tempo, Esc, chamada proibida, não
iniciou, outro), que o `Failure` do PDF e dos livros recebe por `From`; as
recusas (`Refusal`) continuam de cada leitor. A lista de chamadas do seccomp
passou a vir de quem chama na etapa 2.

### Etapa 2: o processo e o protocolo (feita)

`xy --table-worker MEMORIA CAMINHO [free]`, na mesma ordem dos outros: o teto de
memória, abrir o arquivo, prender-se, atender os pedidos do stdin no stdout. Um
processo lê um arquivo. Está em `src/viewer/table_worker/` (`protocol.rs`,
`worker.rs`, `client.rs`).

**O protocolo, como ficou.** O processo roda o mesmo leitor de `records` que o
viewer roda hoje, e manda ao viewer o que o leitor entrega ao `RecordSink`, na
ordem em que entrega:

- `Read { formato }`: lê o arquivo do começo. A resposta é um quadro de eventos
  (as planilhas, de qual em diante são views, as colunas, se foram cortadas, a
  estrutura, os registros) que termina dizendo se vem mais ou como a leitura
  acabou (`Complete`, `Refused`, `OutOfTime`, ou o erro do leitor, com o mesmo
  texto de hoje).
- `Next`: o viewer pegou o quadro e quer o seguinte. O processo junta cerca de
  1 MiB de registros por quadro e não manda quadro que ninguém pediu, então
  nada se acumula do lado do viewer quando ele lê mais devagar.
- Um registro acima de 256 MiB não passa: a leitura acaba com erro.

Do lado do viewer, `client::read(caminho, formato, orçamento, sink)` tem a mesma
forma de `records::read_parquet`. Nada do que o processo responde é confiado:
cada quadro tem teto; as colunas, no máximo `MAX_COLS`; um registro com mais
células que as colunas nomeadas, um texto que não é UTF-8, uma contagem que
mente ou bytes depois do fim recusam o quadro e matam o processo. Os textos
passam pela mesma limpeza para o terminal de hoje, que continua do lado de cá.

O `Budget` não atravessa: o prazo e o Esc são do viewer, que mata o processo e
devolve `OutOfTime`, como o leitor de hoje devolve. Quando o sink recusa um
registro, o viewer larga o processo, que morre.

**O que saiu diferente do esboço:**

- Não há `Open` separado do `Read`: os leitores de `records` entregam os
  metadados e os registros numa passada só, e o protocolo segue isso.
- `Read { de }` (a janela a partir de uma linha) e `Count` ficam para a etapa do
  SQLite. O Parquet não tem `RowSource` hoje (é lido do começo, até 50.000
  linhas na grade), então não haveria como testá-los agora.
- O único formato ligado é o Parquet, para o processo ter o que ler nos testes.
  `records::read_parquet_file` lê de um `File` já aberto.
- `client::read` ainda não é chamado pelo viewer (está com `allow(dead_code)`):
  é a etapa 3.

**O sandbox por leitor.** `sandbox::shut_in` recebe `Calls`: `Stream` (o PDF e o
livro, como antes) ou `Seeks` (as tabelas). `Seeks` libera a mais, achadas com
`strace` no binário glibc e no musl (o dos pacotes):

- `read` em qualquer descritor (o leitor copia o descritor do arquivo; nenhuma
  chamada liberada abre arquivo, então todo descritor já era do processo);
- `lseek`, `pread64`, `fstat`;
- `statx` e `newfstatat` só com `AT_EMPTY_PATH` (o tamanho, pelo descritor). O
  filtro não vê se o caminho está vazio: com um caminho, a chamada diria que um
  arquivo existe e o seu tamanho, sem abrir nada;
- `fcntl` com `F_DUPFD_CLOEXEC`, e com `F_SETFD` só para `FD_CLOEXEC` (o musl
  marca a cópia de novo).

O teste do sandbox (abrir, criar, conectar, iniciar um programa) roda agora nos
dois processos.

**Medido** (`table_process_measure`, em release, Parquet de 2 milhões de linhas
e 100 MiB, três rodadas): a primeira tela (2.000 linhas) leva 1 a 3 ms aqui e 7
a 12 ms pelo processo; a grade inteira (50.000 linhas), 10 a 19 ms contra 20 a
26 ms; o arquivo todo, 300 ms contra 490 a 520 ms.

### Etapa 3: Parquet (feita)

O viewer lê Parquet pelo processo: `tabular_loader::load_parquet` (V) e
`records::read_table` (o Batch) chamam `client::read`. O leitor de
`records` não mudou, e roda agora só dentro do processo
(`records::read_parquet_file`); `records::read_parquet`, que lê aqui, ficou só
para os testes compararem os dois lados.

- **O erro de abrir:** o viewer abre o arquivo e o fecha antes de iniciar o
  processo, só para dizer por que não abre com as palavras do sistema ("No such
  file", "Permission denied"), como antes. Nada é lido desse descritor.
- **Os arquivos conferidos no processo preso:** as 16 combinações que a `parquet`
  escreve (sem compressão, Snappy, Gzip e Zstd; páginas v1 e v2; com e sem
  dicionário), com o mesmo resultado do leitor daqui, no binário glibc e no
  musl. **Falta:** arquivos de outros escritores (Spark, pyarrow, DuckDB,
  Impala). Não há nenhum nesta máquina; o repositório `apache/parquet-testing`
  tem uma coleção.
- **Esc no meio de uma página:** o viewer olha o Esc a cada 20 ms enquanto
  espera um quadro, e mata o processo. Num arquivo de uma página só, de
  128 MiB, o primeiro registro leva 160 ms (build de debug); com Esc aos 15 ms,
  a leitura volta 8 a 28 ms depois, sem registro nenhum
  (`esc_in_the_middle_of_a_page_ends_the_process`). O item "Esc waits for it" do
  backlog saiu.
- **O teto de memória:** o processo tem 2 GiB (`MAX_MEMORY`). O mesmo arquivo,
  com um teto de 128 MiB, acaba em "The reader of the table failed: it ran out
  of memory" (`the_ceiling_of_memory_ends_the_reading`). A lista que repete um
  valor do dicionário muitas vezes numa linha passa a bater nesse teto; não foi
  testada com um arquivo assim.
- **LZ4** continua desligado: decisão 4, do autor.

### Etapa 4: SQLite

O mais delicado, por três razões.

**As chamadas.** O SQLite usa `pread64`, `fstat`, `fcntl` (os locks), e pode
querer `openat` para o `-journal`, o `-wal` e o `-shm`. O arquivo principal é
aberto antes de prender, mas o SQLite abre pelo nome, não por um descritor já
aberto. Dois caminhos:

- abrir a conexão (`open_sqlite`) **antes** de prender e prender depois. É o
  mais simples, e o cabeçalho lido antes de prender é pouco; mas a abertura de
  um banco em WAL lê o `-wal`, que é entrada hostil lida solta;
- ou um VFS próprio, só de leitura, sobre o `File` já aberto. Mais código, e
  nada do arquivo é lido solto.

**O WAL.** Um banco em modo WAL, aberto só para leitura, precisa criar ou
escrever o `-shm`, o que o Landlock proíbe. Com `immutable=1` o SQLite não
toca em `-wal` nem `-shm`, mas ignora o que está pendente no WAL: mostra o banco
como estava no último checkpoint. Decisão 2.

**O arquivo temporário.** Um `ORDER BY` ou um `GROUP BY` grande quer um arquivo
temporário. `PRAGMA temp_store = MEMORY` os põe na memória, dentro do teto do
processo.

Dentro do processo continuam o modo defensivo, `trusted_schema = OFF`,
`query_only`, o `authorizer` e os `sqlite3_limit` (branch `hardening-step-1`): o
processo preso contém uma falha, e eles diminuem a chance de haver uma.

O SQL digitado pelo usuário (`SqlitePart::Query`, o filtro, a consulta inteira)
vai como texto no `Open`; `first_statement` e `is_write_statement` continuam
valendo.

**O que fica no processo principal:** o Batch **escrevendo** um `.sqlite` de
saída (`batch.rs`): o arquivo é do Xylem, não é entrada hostil. O Batch
**lendo** um SQLite ou um Parquet passa pelo processo, como o viewer. A etapa 3
de `query.md` (o resultado de W como tabela, pelo SQLite) trabalha sobre um
banco em memória com dados do próprio Xylem; fica como está planejada.

### Etapa 5: ODS e XLS

Os dois que o `calamine` monta inteiros (`is_built_whole`). No processo, o
`RLIMIT_AS` fecha o caso do `number-rows-repeated`: a planilha que pede 3 GiB
morre no teto, e o viewer diz "sem memória". O `.xlsx` e o `.xlsb` podem ir
junto, pelo mesmo caminho, ou ficar para quando os outros leitores do Autoview
forem para um processo (decisão 5).

### Etapa 6: de volta ao Autoview

Com os três formatos no processo, `uses_c_parser` deixa de ter o que dizer, e
SQLite e Parquet voltam ao Autoview, com um teto de memória e um prazo menores,
como o PDF faz com a primeira página. Só no Linux, ou em todos? Decisão 3.

O campo `c_parsers` de `LoadOptions`, usado hoje como "isto é Autoview?", troca
de nome aqui.

## O custo

- **Velocidade:** cada janela de 2.000 linhas atravessa um pipe, serializada.
  Medido no Parquet (etapa 2): cerca de 7 ms a mais na primeira tela e 100 ns a
  mais por linha. Falta medir o SQLite, e um arquivo de 1 GiB.
- **Iniciar o processo:** um a cada arquivo aberto. No PDF isso já é aceito; no
  Autoview, medir.
- **Trocar de planilha ou de tabela:** um `Open` novo no mesmo processo, sem
  reiniciar.
- **A janela reabre a fonte por um `Opener`:** cada `Opener` passa a dar um
  representante do mesmo processo, ou um processo por leitor (a contagem e a
  leitura correm ao mesmo tempo hoje, em threads). O mais simples é um processo
  por `RowSource`; conferir quantos ficam vivos ao mesmo tempo.

## Os testes

- Os de `records.rs` e `tabular_loader.rs` rodam contra os leitores direto,
  como hoje, e de novo pelo processo: o mesmo resultado dos dois lados.
- Como no PDF: o processo preso não abre, não cria, não conecta, não inicia
  nada; a morte por chamada proibida e a por memória são distinguidas.
- O `.ods` de `number-rows-repeated` morre no teto e o viewer continua.
- Um processo que responde lixo (quadro grande demais, colunas demais, linha
  maior que as colunas) é recusado: testes de propriedade sobre o protocolo.
- Esc no meio de uma página de Parquet volta em menos de um tique do viewer.
- E2E: abrir um SQLite e um Parquet com V e, depois da etapa 6, passar o
  cursor por eles com o Autoview aberto.

## O que cada sistema garante

| | Teto de memória | Prazo e Esc | Sem arquivos, rede e processos |
|---|---|---|---|
| Linux | `RLIMIT_AS` | sim | Landlock e seccomp |
| Windows | Job Object | sim | não |
| macOS | vigia de memória | sim | não |
| BSDs | `RLIMIT_AS` | sim | não |

O manual e o `SECURITY.md` dizem isso. Prender o processo no Windows (um token
restrito ou um AppContainer) e no macOS fica para um plano próprio.

## Para o autor decidir

1. **A opção do F12:** uma só para os três processos (`pdf_sandbox` vira, por
   exemplo, `sandbox`, com o nome antigo ainda lido), ou uma por leitor.
2. **SQLite em WAL:** abrir como `immutable` e dizer no título que o que está
   no WAL não aparece, ou recusar com a razão quando houver um `-wal` não
   vazio, ou deixar o `-shm` ser criado (uma exceção no Landlock para a pasta
   do banco, que é escrever no disco do usuário só por olhar).
3. **Autoview fora do Linux:** SQLite e Parquet voltam ao Autoview em todos os
   sistemas (contidos só pela memória e pelo tempo), ou só onde o processo fica
   preso.
4. **LZ4 no Parquet:** ligar junto com a etapa 3.
5. **`.xlsx` e `.xlsb`:** no processo já aqui, ou depois, com os outros
   leitores do Autoview.
6. **Abrir o SQLite antes de prender, ou um VFS próprio** (etapa 4).

## A ordem e o tamanho

Estimativas, a conferir quando cada etapa começar. Uma branch `table-worker`,
um PR por etapa.

| Etapa | O quê | Tamanho |
|---|---|---|
| 1 | O comum sai de `pdf/` (feita) | 2 a 3 dias |
| 2 | O processo e o protocolo, com os testes do protocolo (feita) | 3 a 4 dias |
| 3 | Parquet | 2 a 3 dias |
| 4 | SQLite | 1 semana |
| 5 | ODS e XLS | 1 a 2 dias |
| 6 | Autoview, o nome de `c_parsers`, o manual nas 6 línguas | 2 a 3 dias |
