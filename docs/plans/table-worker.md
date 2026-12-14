# Plano: os leitores de tabelas num processo à parte

Pedido do autor em 2026-12-14. Fecha pela contenção os itens 4 e 5 de Security do
`BACKLOG.md`: o SQLite e o zstd do Parquet são C, e o leitor de ODS monta a
planilha inteira na memória. O caminho já estava apontado em
[sandbox-pdf.md](sandbox-pdf.md) ("o mesmo caminho serve depois ao SQLite e ao
zstd do Parquet").

**Estado (2026-12-15):** etapa 1 feita na branch `table-worker`.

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
ainda é uma só: passa a vir de quem chama na etapa 3, quando houver uma
segunda.

### Etapa 2: o processo e o protocolo

`xy --table-worker MEMORIA CAMINHO [free]`, na mesma ordem dos outros: o teto de
memória, abrir o arquivo, prender-se, atender os pedidos do stdin no stdout, um
por vez. Um processo lê um arquivo.

Pedidos (um esboço; os nomes se acertam no código):

- `Open { formato, parte }`: a `parte` é a planilha, a tabela, ou uma consulta
  (o `SqlitePart` de hoje). Responde com as planilhas ou tabelas, de qual em
  diante são views, as colunas, se foram cortadas, e a estrutura.
- `Read { de, quantas }`: responde com quadros de linhas, cada um dentro de um
  teto de bytes, e um quadro final com o `End` (`Complete`, `Refused`,
  `OutOfTime`).
- `Count`: responde com quadros de progresso (as linhas até ali, as colunas
  quando crescem) e o total.

Regras do lado do viewer, como no PDF: nada do que o processo responde é
confiado. Cada quadro tem teto; o número de colunas é conferido contra
`MAX_COLS`; uma linha com mais células que as colunas é recusada; os textos
passam pela mesma limpeza para o terminal que passam hoje (ela fica no
`tabular_loader`, do lado de cá).

O `Budget` deixa de atravessar: o prazo e o Esc são do viewer, que mata o
processo. Dentro do processo ficam só os limites que protegem o próprio
processo (o `progress_handler` do SQLite continua, para uma consulta lenta
devolver `OutOfTime` em vez de morrer e reabrir o arquivo).

### Etapa 3: Parquet

O primeiro, por ser o mais simples: só leitura, sem SQL digitado, um arquivo só.

- O arquivo é aberto antes de prender; a `parquet` lê por `ChunkReader` sobre o
  `File` (o `parquet_pages` já é isso).
- A lista do seccomp parte da do PDF mais `pread64` e `lseek`; a lista exata sai
  de um `strace -f` sobre os Parquet dos testes e os reais.
- O Esc mata o processo no meio de uma página: o item "Esc waits for it" do
  backlog some.
- A lista que repete um valor do dicionário muitas vezes numa linha passa a
  bater no teto de memória do processo, e a resposta é "sem memória".
- LZ4 (`lz4` do crate, hoje desligado): com o processo preso, ligar deixa de
  ser "mais um leitor de arquivo hostil" no processo principal. Decisão 4.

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

- **Velocidade:** cada janela de 2.000 linhas atravessa um pipe, serializada. A
  medir, antes de aprovar a etapa 3, num Parquet e num SQLite de 1 GiB: o tempo
  da primeira tela e o de rolar uma janela, hoje e pelo processo. O que se
  espera é que a leitura do disco e a descompressão dominem.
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
| 1 | O comum sai de `pdf/` | 2 a 3 dias |
| 2 | O processo e o protocolo, com os testes do protocolo | 3 a 4 dias |
| 3 | Parquet | 2 a 3 dias |
| 4 | SQLite | 1 semana |
| 5 | ODS e XLS | 1 a 2 dias |
| 6 | Autoview, o nome de `c_parsers`, o manual nas 6 línguas | 2 a 3 dias |
