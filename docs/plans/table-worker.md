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

### Etapa 4: SQLite (feita)

O viewer e o Batch leem SQLite pelo processo: `tabular_loader::load_sqlite`,
`load_sqlite_windowed`, a janela (`sqlite_opener`) e `records::read_table`
chamam `table_worker::client`. O que continua no processo principal é o Batch
**escrevendo** um `.sqlite` de saída: o arquivo é do Xylem.

**Decidido pelo autor (2026-12-14):** banco aberto como imutável, com aviso
(decisão 2), e aberto antes de o processo se prender (decisão 6).

**A abertura.** `records::open_sqlite` abre por uma URI `file:…?immutable=1`
(`sqlite_uri`, com todo byte que significaria algo numa URI escrito como
`%XX`). Imutável, o SQLite abre o arquivo do banco e nenhum outro: não trava,
não lê nem cria `-wal`, `-shm` ou `-journal`. A abertura não lê nada do
arquivo (o cabeçalho é lido na primeira instrução), então o processo abre a
conexão, prende-se, e só então lê.

Para saber como abrir, o processo lê o **primeiro pedido antes de se prender**:
ele vem do viewer e diz o formato. Do arquivo, nada é lido solto.

**O aviso.** `records::sqlite_pending` olha só o tamanho de `-wal` e
`-journal` ao lado do banco. Com um deles não vazio, o título da tabela diz
"changes still in the WAL file are not shown" ou "a change was under way: the
journal file is not applied". O custo aceito: um banco sendo escrito naquele
instante pode ser lido pela metade, ou dar erro.

**O arquivo temporário.** `PRAGMA temp_store = MEMORY`: sem ele, um `ORDER BY`
de 200.000 linhas cria um arquivo temporário e o seccomp mata o processo
(`a_large_sort_stays_in_memory` falha se o PRAGMA sair).

**O protocolo ganhou:**

- `Format::Sqlite` e `Part` (a primeira tabela, uma tabela pelo nome, ou o SQL
  digitado), em todo pedido de leitura. Um pedido cabe 1 MiB de SQL, o teto do
  próprio SQLite; acima disso o viewer responde "the query is too long" sem
  iniciar processo.
- `Window { parte, de }`: as colunas e os registros a partir de uma linha
  (`LIMIT -1 OFFSET`), o que a janela pede ao se mover.
- `Count { parte }`, respondido com o número de linhas.

`first_statement`, o teste de só leitura, o `authorizer`, os `sqlite3_limit`, o
modo defensivo, `trusted_schema = OFF` e `query_only` rodam dentro do
processo, como rodavam aqui.

**Um processo por leitura.** Cada leitura, cada janela e cada contagem inicia
um processo, que acaba com ela (`client::SqliteApart` é o `RowSource`). A
contagem e a leitura correm em threads diferentes, cada uma com o seu. Não há
conexão guardada entre uma janela e a seguinte.

**Medido** (`sqlite_process_measure`, em release, 1 milhão de linhas e
118 MiB, três rodadas): as primeiras 2.000 linhas levam 1 ms aqui e 7 a 8 ms
pelo processo; uma janela de 2.000 linhas a partir da linha 500.000, 19 ms
contra 25 ms; a contagem, 24 ms contra 28 ms. São 5 a 6 ms por processo
iniciado.

**As chamadas.** A lista `Calls::Seeks` da etapa 2 bastou, no glibc e no musl:
imutável, o SQLite só faz `pread64` e `fstat` no descritor aberto.

**Conferido** (os testes de `client.rs` e os que já existiam em `records`,
`tabular_loader` e `viewer`, todos agora pelo processo preso): tabela, view,
consulta digitada e seus erros dão o mesmo que o leitor daqui; a janela a
partir de uma linha; a contagem; um nome de arquivo com espaço, `#`, `?`, `%`
e acento; um banco em WAL com o escritor aberto (lido como no último
checkpoint, nada criado na pasta); o mesmo banco numa pasta sem permissão de
escrita.

**Não conferido:** a URI no Windows (letra de unidade, caminho UNC), que só os
testes do CI no Windows exercitam; ARM64.

### Etapa 5: ODS e XLS (feita)

Os dois que o `calamine` monta inteiros (`records::Book::is_built_whole`) são
lidos pelo processo, com V, na troca de planilha e no Batch:
`records::read_spreadsheet` manda `.ods` e `.xls` para
`client::read_sheet`, e lê `.xlsx` e `.xlsb` aqui, como antes.

**O protocolo ganhou** `Format::{Ods, Xls, Xlsx, Xlsb}` e
`Part::Sheet { index, unpacked }`: a posição da planilha e o teto do que o
arquivo descompacta (`Budget::unpacked`), que agora é conferido dentro do
processo. O ZIP de um `.ods` deixou de ser aberto pelo processo principal; ele
só abre o arquivo para dizer o erro do sistema, e não lê nada dele.

**O leitor** passou a receber o arquivo já aberto
(`records::read_spreadsheet_file`), que é o que o processo tem depois de
preso. A conferência do tamanho e o `calamine` usam o mesmo descritor, que
volta ao início entre um e outro (um `.xls` é lido de onde o arquivo está).

**Um processo por leitura**, como no SQLite: trocar de planilha inicia outro.

**O `.xlsx` e o `.xlsb`** já têm formato no protocolo e o processo já os lê
(`Format::book`); só o viewer não os manda para lá. A decisão 5 virou trocar
uma linha de `read_spreadsheet`, mais os testes.

**Medido** (`sheet_process_measure`, em release, três rodadas): um `.ods` de
uma linha, 0,1 a 0,4 ms aqui e 2,6 a 2,7 ms pelo processo; um de 100.000
linhas (624 KiB no disco), 106 a 124 ms aqui e 123 a 132 ms pelo processo. O
`.ods` de 400 bytes que pede 99,6 milhões de células (95 em cada uma de
1.048.576 linhas) acaba em 0,6 s com "it ran out of memory", no teto de
2 GiB, sem dar um registro.

**As chamadas.** `Calls::Seeks` bastou.

**Conferido** (`client.rs`): um `.ods` de duas planilhas e 3.000 linhas, o
`.xls` de `tests/data/book.xls` (feito pelo LibreOffice), uma planilha que o
arquivo não tem, um arquivo que não é planilha e o teto de descompactação dão
os mesmos eventos e o mesmo fim que o leitor daqui; a linha repetida acaba no
teto de memória (256 MiB no teste); Esc 50 ms depois de começar a montagem
volta em menos de 1 s com zero registros.

**Não conferido:** um `.xls` de outro programa que não o LibreOffice, e um
`.xls` grande (o único que há é o de 3 linhas); ARM64 e Windows. No musl os
testes de planilha, do processo e do sandbox passam (50).

### Etapa 6: de volta ao Autoview (feita)

**O Autoview** lê SQLite, Parquet, `.ods` e `.xls` onde o processo fica preso
(`client::shut_in`: Linux, com `sandbox` ligado). Nos outros sistemas, e no
Linux com `sandbox = false`, continua a nota `Parquet or SQLite: V opens the
table` ou `ODS or XLS: V opens the table` (`tabular_loader::left_to_v`, que
tomou o lugar de `uses_c_parser` e `is_built_whole`). Decisão 3.

**O teto e o prazo.** O processo do Autoview tem 256 MiB
(`client::AUTOVIEW_MEMORY`) em vez de 2 GiB, e os 100 ms que o Autoview já dá
às outras tabelas. O teto vai no orçamento da leitura (`Budget::with_memory`),
que o viewer monta em `table_budget`.

**O primeiro quadro é pequeno.** O processo mandava um quadro a cada 1 MiB
lido. Com 100 ms, uma planilha lenta acabava o prazo antes do primeiro quadro
e o Autoview não mostrava linha nenhuma, onde o leitor daqui mostrava as que
tinha. O primeiro quadro de cada leitura agora sai com 32 KiB
(`protocol::FIRST_BATCH_BYTES`), e os seguintes com 1 MiB.

**Medido** (`autoview_table_measure`, em release, três rodadas): o Autoview
num banco SQLite e num Parquet de 1 milhão de linhas mostra as 50.000
primeiras em 50 a 53 ms, dentro dos 100 ms. Um `.xlsx` de 5 MiB
descompactado é recusado em 7 ms pelo teto de 1 MiB do Autoview, como antes.

**A partida do processo não conta no prazo** (correção depois do PR, ao
rodar os testes do alvo Windows no Wine). Os 100 ms do Autoview contavam
desde antes de iniciar o processo. Onde iniciar um processo é lento, um
`.xlsx` deixava de aparecer no Autoview, e na 0.11 ele aparecia, lido no
processo principal. Agora o processo manda um quadro `READY` depois de ler o
primeiro pedido, abrir o arquivo e se prender, antes de ler um byte do
arquivo. O viewer espera esse quadro por até 5 s (`client::START_TIME`; Esc
interrompe) e só então conta o prazo da leitura (`Budget::later`). O arquivo
não tem como alongar essa espera.

**`.xlsx` e `.xlsb`** passaram para o processo, em todos os sistemas (decisão
5): `records::read_spreadsheet` manda as quatro planilhas para
`client::read_sheet`, e o processo principal não abre mais o ZIP nem o XML de
nenhuma. O Autoview continua lendo os dois em todo sistema, como lia.

**Os nomes.** `LoadOptions::c_parsers` virou `asked` (o usuário pediu o
arquivo com V; não é o Autoview). A opção `pdf_sandbox` virou `sandbox`
(decisão 1): o nome antigo é lido (`serde(alias)`), e ao salvar a
configuração a chave antiga é renomeada no lugar, com o seu comentário, porque
as duas no arquivo seriam a mesma opção duas vezes. A opção só existe no
arquivo, não no F12.

**O manual**, nas 6 línguas: a seção "Tables in C libraries" de `tables.md`
virou "The process that reads tables" (memória, tempo, confinamento, o SQLite
imutável e o aviso do WAL, o Autoview por sistema); `configuration.md`,
`viewer.md` e `security.md` dizem `sandbox`.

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

1. **A opção do F12:** decidido, uma só, `sandbox`, com `pdf_sandbox` ainda
   lido (etapa 6).
2. **SQLite em WAL:** decidido, `immutable` com aviso no título (etapa 4).
3. **Autoview fora do Linux:** decidido, só onde o processo fica preso
   (etapa 6).
4. **LZ4 no Parquet:** ligar junto com a etapa 3.
5. **`.xlsx` e `.xlsb`:** decidido, no processo (etapa 6).
6. **Abrir o SQLite antes de prender, ou um VFS próprio:** decidido, abrir
   antes de prender (etapa 4).

## A ordem e o tamanho

Estimativas, a conferir quando cada etapa começar. Uma branch `table-worker`,
um PR por etapa.

| Etapa | O quê | Tamanho |
|---|---|---|
| 1 | O comum sai de `pdf/` (feita) | 2 a 3 dias |
| 2 | O processo e o protocolo, com os testes do protocolo (feita) | 3 a 4 dias |
| 3 | Parquet (feita) | 2 a 3 dias |
| 4 | SQLite (feita) | 1 semana |
| 5 | ODS e XLS (feita) | 1 a 2 dias |
| 6 | Autoview, o nome de `c_parsers`, o manual nas 6 línguas (feita) | 2 a 3 dias |
