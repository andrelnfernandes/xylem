# Spec: consultar o disco, por fora e por dentro dos arquivos

Origem: conversa de 2026-11-14. Um recurso necessário, para o qual não há
implementações robustas no mercado (corrigido em 2026-12-18: a consulta em si existe em
linha de comando, o `fselect`; o que não se achou é ela dentro de um gerenciador de
arquivos, com o resultado onde se age; ver "O que já existe no mercado"). A sugestão foi consultar os arquivos da árvore
com SQL e agir sobre o resultado; o autor perguntou se valeria para o **conteúdo** dos arquivos,
como o Google Desktop fazia, com a preocupação da performance.

**De onde vem o interesse do autor** (registrado em 2026-12-18): do WinFS, o
armazenamento relacional que a Microsoft planejou para o Windows então chamado Longhorn.
Ele ficava sobre o NTFS e usava o motor do SQL Server: os dados dos arquivos continuavam
no NTFS, e os metadados e as relações iam para o banco. Vinha de mais longe, do sistema
de arquivos de objetos prometido para o Cairo em 1992; foi demonstrado em 2003, tirado
do Longhorn em agosto de 2004 e cancelado em junho de 2006, com as peças repartidas
entre o SQL Server e o ADO.NET. Quem trabalhou nele resumiu o problema como escopo. O
Xylem fica com a parte da ideia que não pede um sistema de arquivos novo: os arquivos
ficam onde estão, e o SQL consulta a árvore já lida. Fontes: o artigo "WinFS" da
Wikipedia e os blogs arquivados da Microsoft (o do time do WinFS, de junho de 2006, e
"What happened to WinFS?").

**Estado: aprovado pelo autor em 2026-11-14** ("a busca em arquivos usando SQL e
indexando com a tantivy está aprovada"). **Nada implementado.** A aprovação é do
recurso e do motor do índice; as decisões marcadas com **(?)**, reunidas no fim,
continuam em aberto até o autor confirmar cada uma, e a ordem das etapas é a deste
documento.

## Andamento

Lido por quem retoma o trabalho; atualizado ao fim de cada etapa.

- **Decidido pelo autor em 2026-11-14:**
  - o motor da etapa 3 é o **SQLite que já está no projeto**, lendo a árvore por uma
    tabela virtual (`files`) e o conteúdo por funções (`contains`, `words`): ele só
    interpreta e calcula, não guarda nada (confirmado em 2026-12-18; guardar as linhas
    num SQLite em disco é uma opção a estudar, para quem quiser: ver "O catálogo"). As
    etapas 1 e 2 usam o mini-SQL
    (`sql_filter.rs`), mantido como subconjunto da sintaxe do SQLite;
  - a tecla é provisória: **`W`** (de WHERE) para os arquivos da lista e **`Ctrl+W`**
    para os marcados, até o autor escolher a definitiva;
  - o autor pediu o desenvolvimento sem a presença dele na madrugada de 2026-11-15,
    até onde for possível.
- **Etapa 1: feita** na branch `query` (sem commit, esperando autorização).
  - `src/model/query.rs`: `FileQuery` (a condição, pelo `sql_filter.rs`) e as colunas
    de `files`: `name`, `ext`, `path`, `dir`, `depth`, `size`, `disk`, `modified`,
    `age_days`, `mode`, `kind`, `tagged`. `git`, `type` e `dup` ficaram para depois.
  - `modified` é texto na hora local (`2026-11-15 09:30:00`), que compara como texto
    com uma data; a idade é a coluna `age_days`, em vez de `now - 30d`, que pediria
    estender o mini-SQL.
  - `Pane::query`, aplicada em `refresh_files` e `branch_matching_files` (então
    Ctrl+T na árvore também marca só o que a condição mostra). `W` e `Ctrl+W`
    abrem o prompt; o histórico começa com quatro exemplos; uma condição que não
    pega nada não muda a lista. O título da lista mostra a condição.
  - O mini-SQL não lê `10e6`: os números vão por extenso.
  - Manual: a seção "A SQL condition (W)" em `filespec.md` (só inglês).
  - Conferido no app real (build de debug): em Branch no `src` do Xylem,
    `ext = 'rs' AND size > 100000` deixou os 5 arquivos que o `find` acha, e o título
    mostrou a condição.
- **Etapa 2: feita** na branch `query` (sem commit), na madrugada de 2026-11-15, sem o
  autor.
  - O mini-SQL ganhou chamada de função (`Expr::Call`), aceita só por
    `SqlFilter::parse_with_calls`: o filtro de tabelas do viewer continua recusando.
  - `contains('texto')`: só como condição por si (sob `AND`, `OR`, `NOT`), com um
    texto entre aspas; mesmo casamento do Ctrl+S (`Pattern`, sem diferença de
    maiúsculas, `*` dentro da linha).
  - **A ordem é a performance,** por lógica de três valores (`decide`): o que o resto
    da condição decide não é lido, em `AND` e em `OR`. Não reordena nada.
  - `ContentJob` lê em passos no `tick`, como o Ctrl+S; com vários termos, lê o
    arquivo uma vez por termo. Esc para e a lista mostra o que achou.
  - **Regra 3 do autor:** antes de ler, uma confirmação diz que é sem índice, quantos
    arquivos e quantos bytes (`No index: read the contents of N files (X)?`); por SSH
    acrescenta que serão baixados. O rodapé mostra o progresso, e a mensagem final
    diz `N files read, with no index` e o que ficou de fora.
  - **Ficam de fora,** e a mensagem conta cada um: binários (byte zero nos primeiros
    8 KiB), links simbólicos, arquivos acima de 256 MiB e ilegíveis. Um arquivo de
    fora nunca é resultado, nem de `NOT contains(...)`.
  - **Decisão 4 (recomendação seguida):** recusado em montagem de nuvem; por SSH,
    confirmação (a mesma de sempre, com o aviso do download).
  - O resultado fica guardado como conjunto de caminhos (`FileQuery::hits`): um
    arquivo mudado ou novo só aparece rodando W de novo.
  - Conferido no app real (build de debug): `ext = 'rs' AND contains('LineSource')`
    em Branch no `src` perguntou "No index: read the contents of 70 files (2.3 MiB)?"
    e deixou os 3 arquivos que o `grep` acha.
- **Etapa 4: feita** na branch `query` (sem commit), na mesma madrugada, sem o autor.
  - `tantivy` 0.27 como dependência **opcional e ligada por padrão** (feature
    `index`, com `default-features = false` e `mmap`, `lz4-compression`: nenhum C
    novo; o único `zstd-sys` continua sendo o do Parquet). Compila com e sem ela.
  - **Tecla provisória: `Alt+N`** (iNdex) no ramo sob o cursor (na lista, a pasta do
    arquivo). `Alt+W` estava livre, mas era a tecla antiga do Usage, que um teste
    exige continuar livre. Num ramo com índice, Alt+N oferece "Index again", "Delete
    the index" ou "No".
  - **`words('a b')`:** todas as palavras, inteiras, sem diferença de maiúsculas nem de
    acentos. A separação de palavras é nossa (`words_of`, `WordSplitter`), a mesma ao
    indexar e ao ler um arquivo; o índice guarda as palavras já separadas e só as
    divide nos espaços (`whitespace`). Prefixo (`fatur*`): feito pelo autor em 2026-11-15 (`WordPat`, e `PhrasePrefixQuery`
    de uma palavra só no índice, que vira uma busca por faixa no dicionário e não
    pede reindexar; sem limite de expansões, para o índice nunca responder errado).
  - **Índice:** em `~/.cache/xylem/index/<FNV-1a do caminho do ramo>/`, modo 0700,
    com o caminho do ramo num arquivo `branch` e a versão em `version`. Por arquivo:
    caminho, tamanho, data e as palavras. Indexar de novo lê só o que mudou e tira o
    que sumiu; commit a cada 2.000 arquivos, e Esc guarda o que foi feito.
  - **Na consulta:** um arquivo com tamanho e data iguais aos do índice é respondido
    por ele; os outros são lidos. A pergunta diz os dois números (regra 3), e sem nada
    a ler não pergunta.
  - **Ficam fora do índice:** binários, arquivos acima de 64 MiB (W lê esses quando
    pedido), links, `.git`, `target`, `node_modules`, `.ssh`, `.gnupg`, `.env`,
    `*.key`, `*.pem`, `id_rsa`, `id_ed25519`. A lista **não é configurável ainda**.
    Remoto, arquivo compactado e nuvem: sem índice.
  - **Índice ilegível** (estragado ou de outra versão): a consulta avisa e lê os
    arquivos; Alt+N o refaz do zero. Os erros e pânicos da tantivy passam por
    `panic_guard`.
  - Um binário entra no índice marcado como tal (sem palavras): a consulta o deixa de
    fora sem lê-lo. Versão do índice: 2 (uma de outra versão é refeita).
  - O mini-SQL passou a aceitar `NOT LIKE` e `NOT ILIKE`, como o SQLite.
  - **Conferido no app real** (release e debug, HOME isolado): a árvore do Xylem (429
    arquivos logados fora de `target`) indexada em 1,5 s no release, índice de 452 KB;
    indexar de novo leu só o arquivo que mudou; `dir NOT LIKE '%/target%' AND dir NOT
    LIKE '%/.git%' AND words('memchr')` respondeu sem pergunta ("420 answered by the
    index") os mesmos 4 arquivos que o `grep -w`. O binário release foi de 17,4 MB para
    20,5 MB, e a compilação do release de cerca de 2 min para 3 min 45 s.
  - **Medido em um ramo grande** (2026-11-15, release, HOME isolado, 200.000 arquivos sintéticos em 2.000 pastas em `~/.cache/xt-dev/bigtree/`):
    - Leitura da árvore (`*`, expand all): 4,03 s, RSS 38,0 MB (pico 38,0 MB).
    - Indexação (`Alt+N`): 6,07 s para indexar os 200.000 arquivos (29,3 MiB de texto).
    - Tamanho do índice no disco: 7,5 MB.
    - Consulta `W` com `words('tantivy')` em Branch sobre os 200.000 arquivos (sem pergunta, 200.000 respondidos pelo índice): 0,58 s, 12.244 arquivos casados, delta RSS +78,9 MB (pico 158,1 MB). Como ficou bem abaixo dos limites (~1 s e ~200 MB), não exigiu otimização imediata.
    - Consulta `W` com `contains('synthetic')` sem índice: 1,10 s até a exibição da pergunta de confirmação de leitura ("No index: read the contents of 200,000 files (29.3 MiB)?").
  - Fuzz de índice corrompido: ainda não medido (só o teste de arquivos trocados por lixo).
  - Só UTF-8 é indexado direito (outra codificação vira `�` nas palavras); as células
    das tabelas (CSV, XLSX...) entram como texto cru, não pelos leitores do viewer.
  - **`index_ignore` configurável (2026-11-15):** opção `index_ignore` no `config.toml`
    e na tela de configuração (F12, página 4, E), mantendo por padrão os padrões de
    pastas e arquivos de segredos/build; aviso na tela se padrões de segredos forem
    removidos. Testes em `src/index.rs`, `src/settings.rs` e `src/app/tests.rs`.
  - **Notas de versão (2026-11-15):** adicionada seção sobre W, `contains()`, `words()`
    com prefixo e o índice em `.github/release-notes/v0.8.0.md`.
  - **Colunas `git`, `type` e `dup` (2026-11-15):**
    - `COLUMNS` e `QueryContext` ganharam suporte a `git`, `type` e `dup`.
    - `git`: status do Git em duas letras (`' M'`, `'M '`, `'??'`, `'  '` se limpo); `NULL` fora de repositório ou com Git desligado.
    - `type`: descrição do arquivo via Alt+F (`describe_file`), avaliado de forma lazy (sob `AND`, curto-circuita e não lê do disco se a condição anterior for falsa); aproveita o cache de tipos de 10.000 entradas do `Pane`.
    - `dup`: número do grupo de duplicados (1-based: 1, 2, ...), persistido em `duplicate_groups` do `Pane` mesmo após fechar a tela Alt+D com Esc; `NULL` se o arquivo não for duplicado ou Alt+D não foi rodado.
    - Manuais em inglês (`docs/manual/filespec.md`) e português (`docs/manual/pt/filespec.md`) atualizados.
    - Testes unitários em `src/model/query.rs` e no nível de app em `src/app/tests.rs` (`w_filters_by_git_type_and_dup_columns`).
- **Etapa 5: caixa de busca feita** (2026-11-15, branch `query-next`):
  - Experiência do Google Desktop sem SQL via tecla `P` (arquivos da lista) e `Ctrl+P` (arquivos marcados), implementada em `src/search_box.rs`.
  - Converte as palavras digitadas em `words('...')` com casamento de prefixo na última palavra (`fatura mar` busca `fatura mar*`).
  - Resposta imediata dos arquivos indexados pelo índice (`Alt+N`). Arquivos não indexados informam a quantidade e o tamanho em bytes e só são lidos com confirmação explícita (`Alt+R` ou `Enter` quando sem resultados indexados), lidos de forma incremental no `tick`.
  - Cada linha de resultado exibe marcação de tag (`*`), nome, pasta, data e trecho saneado da primeira linha onde as palavras aparecem (~80 caracteres, livre de controles e de overrides bidirecionais / Trojan Source).
  - Teclas na caixa: ↑↓, PgUp/PgDn, Ctrl+Home/Ctrl+End navegam na lista de resultados; Enter vai direto ao arquivo na janela de arquivos e fecha a caixa; `Ctrl+V` abre no viewer posicionado na linha do trecho; `Ctrl+T` alterna a marcação (tag) do arquivo diretamente na caixa; `Alt+R` confirma e inicia a leitura de arquivos não indexados; `Esc` cancela leitura em andamento ou fecha a caixa.
  - Manual atualizado em `docs/manual/filespec.md`, `tree.md` e `files.md`.
  - Testes unitários em `src/search_box.rs` e testes no nível de app em `src/app/tests.rs` cobrindo fluxo com índice, busca em marcados com `Ctrl+P`, leitura de arquivos sem índice com confirmação, `Ctrl+V`, `Ctrl+T`, e navegação/Esc.
- **Revisão da etapa 5 e das colunas (2026-11-15, Claude, branch `query-next`):**
  - **Corrigido:**
    - **A caixa não buscava no app real:** a busca roda no `tick`, que o laço
      principal só chama com `busy()`, e a caixa não estava nele (os testes buscavam
      na hora de digitar, por um `#[cfg(test)]`). Agora `busy()` inclui a caixa enquanto
      ela espera a pausa na digitação ou lê arquivos (`SearchBox::wants_tick`), o
      `tick` dorme até a pausa em vez de girar, e o atalho dos testes saiu.
    - **A caixa parava o log:** o `tick` retornava na caixa antes do trabalho de logar;
      agora ela roda primeiro e o resto segue.
    - **Um arquivo hostil derrubava o Xylem:** `sanitize_snippet` cortava a linha pela
      posição achada numa cópia em minúsculas (`İ` vira `i̇`, um byte a mais), no meio
      de um caractere. Agora a palavra é achada caractere a caractere, como `words()`
      as separa (`first_match`), e o trecho é calculado sob `panic_guard`.
    - **O trecho lia sem limite:** o resto de uma linha longa era descartado sem contar;
      um arquivo de 64 MiB sem quebras era lido inteiro. Agora todo byte lido conta no
      limite de 1 MiB.
    - **Remoto e arquivo compactado:** o trecho abria o caminho com `File::open`; agora
      lê pelo `content_opener` da janela, e numa máquina remota não mostra trecho (a
      tela esperaria a rede). A coluna `type` no `ContentJob` lia o caminho local; agora
      usa `Pane::type_of`, o mesmo do Alt+F (pela rede no remoto, só pelo nome num
      arquivo compactado).
    - Testes que falhavam antes: `a_snippet_is_cut_between_characters`,
      `a_snippet_reads_at_most_its_limit`,
      `the_search_box_keeps_the_loop_awake_until_it_has_searched`.
    - **Conferido no app real** (debug, HOME isolado), na árvore do Xylem: sem índice, a
      caixa diz "9 unindexed files (170.1 KiB) · Alt+R to read", o Alt+R pergunta, e com
      "y" acha `Cargo.lock` e `Cargo.toml`; depois do Alt+N, em Branch, acha 5 arquivos
      pelo índice, com o trecho e a linha (`L48: memchr = "2"`), e avisa "26,375
      unindexed files (17.6 GiB)" (o `target/`).
  - **Ainda em aberto:**
    - a coluna `type` em `refresh_files` lê o começo dos arquivos na thread da tela,
      também numa máquina remota (pela rede) e numa montagem de nuvem (um download por
      arquivo); o cache de tipos é zerado ao passar de 10.000 entradas;
    - cada pausa na digitação refaz candidatos, `Lookup` e trechos na thread da tela
      (~0,6 s por consulta em 200.000 arquivos, pela medição do passo 1);
    - `o'brien` vira `words('o''brien*')`, que o mini-SQL recusa (ele não entende `''`
      como o SQLite), e a caixa fica vazia sem dizer por quê;
    - a árvore de 200.000 arquivos das medições não existe mais em
      `~/.cache/xt-dev/bigtree/`: os números não foram reconferidos.
- **Etapa 3, primeira parte: feita** na branch `query-select` (2026-12-19).
  - `src/viewer/list_query.rs`: o SQLite em memória lê a lista por uma tabela virtual
    `files` sobre o `ListSnapshot` da Tabela do Alt+V (a cópia compacta da lista). As
    colunas são as do W menos `type`: `name`, `ext`, `path`, `dir`, `depth`, `size`,
    `disk`, `modified`, `age_days`, `mode`, `kind`, `tagged`, `git`, `dup`, com os
    valores de `file_value`, os mesmos do W.
  - **Entrada pelo próprio W:** o texto que começa com `SELECT` ou `WITH` é uma
    consulta inteira; qualquer outro continua sendo a condição de sempre. `Ctrl+W` dá à
    consulta só os marcados. A lista não muda.
  - **Roda em outra thread**, sobre a cópia da lista tirada na hora; o rodapé mostra a
    consulta e os segundos, e Esc para (pelo `progress_handler` do SQLite). O resultado
    fica na memória e abre no modo tabela do viewer, onde o filtro `\` e o Batch
    (Ctrl+B) funcionam; a nota diz linhas, arquivos e tempo.
  - **O que a consulta pode:** só ler. Autorizador próprio (`may`): `SELECT`, leitura
    e funções, menos `load_extension`; nenhum `PRAGMA`, `ATTACH` ou escrita. Modo
    defensivo, extensões desligadas, os limites de `limit_sqlite_sizes` (que o leitor
    de `.sqlite` já usa), `temp_store = MEMORY`, um comando por vez.
  - **Tetos:** resultado de até 256 MiB (o que passa é cortado e a nota diz); o SQLite
    pode alocar até 1 GiB (`hard_heap_limit`, que vale para o processo inteiro), e a
    consulta que pede mais falha com erro em vez de tomar a memória da máquina.
  - **`REGEXP`** registrado com a mesma biblioteca `regex` e a mesma construção
    (`regex_build::build`) do W: acha em qualquer ponto, diferencia maiúsculas, `(?i)`
    ignora. O padrão escrito na consulta é compilado uma vez.
  - **`LIKE` ficou como o SQLite faz** (ignora maiúsculas em A-Z; conferido por
    teste), diferente do W. O manual diz a diferença numa tabela. Alinhar os dois
    continua sendo decisão do autor.
  - **Roda no processo principal, não no processo das tabelas.** O ponto estava
    "levantado, sem decisão". Escolhido assim para começar porque a tabela virtual lê
    a lista que já está na memória, sem copiar 2.000.000 de linhas para outro processo,
    e porque o SQLite aqui não abre arquivo nenhum: recebe a consulta que o usuário
    digitou e nomes de arquivos como valores. O custo: um defeito do SQLite derruba o
    Xylem em vez de um processo à parte, e o teto de memória é o do `hard_heap_limit`,
    não o do processo fechado. **A decidir pelo autor** se passa para o processo das
    tabelas antes de publicar.
  - Conferido no app real (build de debug, HOME isolado), em Branch no `src` do Xylem:
    `SELECT ext, count(*), sum(size), round(avg(size)) FROM files GROUP BY ext ORDER BY
    3 DESC`, e, com o ramo logado, `SELECT dir, count(*), sum(size) FROM files WHERE
    name REGEXP '\.rs$' GROUP BY dir HAVING count(*) > 3 ORDER BY bytes DESC LIMIT 5`:
    5 linhas sobre 172 arquivos, o número que o `find` conta. No viewer, `&` com uma
    consulta inteira responde que isso é só para bancos SQLite, e a condição filtra.
  - **Não medido nesta versão:** o tempo com 2.000.000 de arquivos. A medição do plano
    lia os campos direto; aqui cada célula passa por `file_value`, que compara o nome
    da coluna como texto e monta `path` a cada leitura. Medir antes de dar por pronto.
    O teto de 1 GiB não foi exercitado até o erro.
  - **2.000.000 é pouco para medir (autor, 2026-12-19):** "minha máquina tem cerca de
    1.600.000 arquivos, máquinas com mais de 2 milhões de arquivos devem ser
    relativamente comuns." O número veio do critério do catálogo, não de quantos
    arquivos as máquinas têm. **A medir com 2, 5 e 10 milhões, no código desta branch.**
    O autor vai testar numa máquina maior, com 96 GB de RAM e bem mais arquivos. O que
    anotar lá, com o disco inteiro logado e em Showall:
    - o tempo de logar e a memória do Xylem depois (o BACKLOG tem essa medição em
      aberto): pode ser isso, e não a consulta, o que limita primeiro;
    - o tempo que a nota do resultado diz para: por extensão (`GROUP BY ext`), por
      pasta (`GROUP BY dir`), por nome repetido (`GROUP BY name HAVING count(*) > 1`),
      os 20 maiores (`ORDER BY size DESC LIMIT 20`) e um `SELECT * FROM files`;
    - a memória do processo durante cada uma;
    - se alguma é recusada pelo teto de 1 GiB do SQLite ("The query needs more memory
      than it may take") ou cortada nos 256 MiB do resultado.
    O que se espera, por extrapolação e sem medida: o SQLite agrupa ordenando, então os
    1,5 a 3 s de 2 milhões viram algo como 8 a 20 s com 10 milhões; a cópia da lista
    passa de 278 MiB para perto de 1,4 GiB. Os dois tetos foram escolhidos pensando em
    2 milhões e devem ser revistos com esses números, assim como a leitura das colunas
    (`file_value`) e a conclusão de que o catálogo sai da etapa 3.
  - **Marcar na árvore os arquivos do resultado: feito** (2026-12-19, mesma branch).
    - **`Ctrl+T` na tabela do resultado** (a tecla que marca tudo na lista). O `t` sem
      Ctrl é o modo Texto do viewer.
    - **Que arquivo é cada linha:** a coluna `path`, ou `dir` e `name` juntos, pelo nome
      da coluna no resultado (um `AS` muda isso). Sem elas (um `GROUP BY ext`), a nota
      diz o que falta: "To tag the files, the query must give path, or dir and name".
    - **Quais linhas:** as marcadas com `m`, se houver; e só as que o filtro `\` da
      tabela mantém. Lidas do resultado guardado, não da grade, que só tem a janela.
      Um arquivo em várias linhas (um `JOIN`) é marcado uma vez.
    - **Só o que a árvore ainda tem** (regra 1): o caminho é procurado na árvore pela
      pasta e pelo nome; o que não está mais lá é contado e dito ("N no longer in the
      tree"), nunca marcado. A nota diz também quantos já estavam marcados.
    - A marca vale para o arquivo mesmo que o filespec da lista não o mostre agora.
    - Conferido no app real: `SELECT path, size FROM files WHERE size > 150000 ORDER BY
      size DESC` na pasta `src` deu os 2 arquivos que o `find` acha; Ctrl+T respondeu "2
      files tagged in the tree", e o painel mostrou 996.223 bytes marcados, a soma dos
      dois.
    - Não medido com um resultado de milhões de linhas.
  - **Consultas prontas: feitas** (2026-12-19, mesma branch).
    - **Alt+V, Q** abre um menu com as dez de fábrica, pelo título em linguagem comum
      (`list_query::READY`). Enter ou o dígito ao lado (1 a 9, e 0) roda sobre a lista;
      **E** põe o SQL no prompt do W, para alterar. O comando é `view_queries`, sem tecla
      própria, como as outras visões.
    - São as dez do plano (2, 4, 5, 6, 7, 8, 11, 12, 17, 23 da lista de teste), com os
      tamanhos por `human()` e a ordem pelos bytes. A 7 usa `substr(modified, 1, 4)` em
      vez de `strftime`. As de arquivo (maiores, grandes e parados) trazem `path`, e o
      Ctrl+T marca; a dos duplicados traz um caminho de exemplo por grupo.
    - **`human(n)`**: função registrada no SQLite, que escreve bytes como os painéis
      (`usage::size`: `1.4 GiB`). É texto: ordena-se pelos bytes. Resolve "tamanhos
      legíveis" da lista de faltas pelo lado da função, não da tabela.
    - Um teste roda as dez sobre uma lista pequena: nenhuma dá erro de SQL.
    - Conferido no app real: o menu aparece com as dez; `1` deu `rs, 2.0 MiB, 44,
      47.2 KiB` na pasta `src`; E na segunda pôs o SQL no prompt, e Enter deu 20 linhas.
    - **Não feito:** guardar consultas do usuário com título (pede decidir onde no
      arquivo de configuração); rodar uma consulta pronta só sobre os marcados (com E
      e Ctrl+W dá).
    - **Visto de passagem, sem investigar:** rodando o Xylem dentro do `tmux`, a
      primeira tecla depois de abrir é perdida (Alt+V, `b`), mesmo esperando 4 s; a
      segunda em diante funciona. Pode ser só do `tmux`.
  - **A coluna da pasta de cima, `top`: feita** (2026-12-19, mesma branch).
    - **O que é:** o nome da pasta logo abaixo de onde a lista começa (a pasta, o ramo
      do Branch, ou a raiz da árvore em Showall) sob a qual o arquivo está, em qualquer
      profundidade. Um arquivo da própria pasta de partida tem `.`. `GROUP BY top` soma
      cada pasta de primeiro nível com as subpastas.
    - **O nome, não o caminho:** todas têm o mesmo pai, então o nome não se repete, e
      cabe na tabela.
    - **Só na consulta inteira, não na condição do W:** depende de onde a lista começa,
      que o `Place` da condição não tem. O `ListSnapshot` recebe a raiz (`under`) e
      calcula uma vez por pasta. Sem raiz (a Tabela do Alt+V não passa por aqui), `NULL`.
    - **Consulta pronta nova, a primeira do menu:** "Space by top folder, with all that
      is under it". As outras desceram uma posição; a décima primeira tem a letra `A`
      (as teclas do menu passaram a ser os dígitos e depois letras, menos o `E`).
    - Conferido no app real, em Branch no `src` do Xylem: as 8 linhas (`viewer` 2.3 MiB
      e 89 arquivos, `.` 2.0 MiB e 44, `app` 870.5 KiB e 20...) batem em bytes e em
      número de arquivos com a soma feita por fora, em Python.
    - Numa pasta só (sem Branch) a coluna é `.` em todas as linhas: o manual diz.
  - **As colunas `type`, `owner` e `group_name`: feitas** (2026-12-19, mesma branch).
    - **Lidas só quando a consulta usa a coluna**, sem código nosso para isso: o SQLite
      só pede à tabela virtual a coluna de uma linha onde a consulta precisa dela. Um
      `WHERE ext = 'jpg' AND type LIKE 'PNG%'` abre só os `.jpg`. Das duas saídas que o
      plano deixava para o dono (ler quando usado, ou guardar uid e gid ao ler a pasta),
      ficou a primeira; a segunda continua possível se a medição pedir.
    - **`type`** é o do Alt+F (`filetype::describe`), que lê os primeiros 512 bytes.
      **`owner` e `group_name`** vêm de `platform::owner` (um `lstat` por arquivo, os
      nomes lembrados por id); a consulta que usa os dois pergunta ao disco uma vez por
      linha.
    - **O grupo chama `group_name`, não `group`** como o autor pediu: `group` é palavra
      do SQL (`GROUP BY`), e a coluna teria de ser escrita entre aspas em toda consulta.
      **A confirmar com o autor** o nome.
    - **Roda na thread da consulta**, não na da tela: diferente do `type` na condição do
      W, que o plano registra como pendência por ler na thread da tela.
    - **Fora do disco desta máquina** (arquivo compactado, máquina remota, montagem de
      nuvem): nenhum arquivo é aberto, `type` é o que o nome diz sozinho (quase sempre
      só `file`) e `owner` e `group_name` são `NULL`. Numa máquina remota o Xylem sabe o
      dono (`Remote::owner`), mas seria uma ida à rede por arquivo: ficou de fora.
    - Conferido no app real em `/etc`: `GROUP BY owner, group_name` deu `root, root,
      103` e `root, shadow, 4`, os números do `find -printf '%u:%g'`; `GROUP BY type`
      deu `ASCII text` 88, `file` 6, `sh script` 2 e os links.
    - Não medido: o tempo de `GROUP BY owner` e de `GROUP BY type` numa árvore grande
      (um `lstat`, ou uma abertura, por arquivo). Entra na medição que o autor vai fazer.
    - A consulta 1 da lista de teste (a do autor, por `type`) e a 10 (por `owner`)
      passam a rodar.
  - **`contains()` e `words()` dentro da consulta: feitos** (2026-12-19, mesma branch).
    - **Como a função sabe o arquivo:** a tabela `files` ganhou uma coluna escondida,
      `file_id` (o número da linha; `SELECT *` não a mostra), e o texto da consulta é
      reescrito antes de chegar ao SQLite: `contains('x')` vira `contains(file_id, 'x')`.
      Só é reescrita a chamada cujo primeiro argumento é um texto entre aspas, fora de
      aspas e de comentários (`with_file_ids`, um leitor de tokens pequeno, sem analisar
      o SQL). Numa consulta com `files` duas vezes o SQLite recusa com `ambiguous column
      name: file_id`, e quem escreve diz qual: `contains(a.file_id, 'x')`.
      - Descartado: a função ler "a linha atual" do cursor. Daria resposta errada, sem
        erro, num `JOIN`, numa subconsulta ou depois de um `ORDER BY`.
    - **A função só abre arquivo da lista**, pelo número da linha, nunca por um caminho
      escrito na consulta.
    - **O que o W deixa de fora vira `NULL`** (binário, link simbólico, mais de 256 MiB,
      ilegível): pela lógica de três valores do SQL não é resultado nem de
      `contains(...)` nem de `NOT contains(...)`, a mesma regra do W, e `contains('x') IS
      NULL` lista esses arquivos.
    - **É um valor, em qualquer lugar da consulta** (`sum(contains('TODO'))`), diferente
      do W, onde só vale como condição por si.
    - **`words()` responde pelo índice** do ramo quando ele tem o arquivo como está
      (`index::lookup`, uma vez por texto); o resto é lido. `contains()` sempre lê.
      A leitura é a do W (`model::query::read_for`, com `Pattern` e `WordSplitter`).
    - **Sem pergunta antes de ler**, diferente do W: a consulta não sabe de antemão
      quantos arquivos vai abrir. Lê só as linhas que chegam à chamada, na thread da
      consulta; o Esc para, também no meio de um arquivo. **A confirmar com o autor**
      se basta.
    - **Só no disco desta máquina** nesta primeira parte; arquivo compactado e máquina
      remota vieram depois (ver "fora do disco desta máquina", abaixo).
    - **A mensagem do fim não conta** os lidos, os respondidos pelo índice e os deixados
      de fora, como a do W conta. Fica em aberto.
    - Conferido no app real em Branch sobre `src` (172 arquivos): `sum(contains('TODO'))`
      por `top` deu 1, 0, 0, 0, 0, 0, 0, 2, os números do `grep -lia`; `sum(words(
      'budget'))` deu 9, 7, 2, 1, 0, 0, 0, 30, os do `grep` com `_` contando como
      separador (o `grep -w` dá 8 e 27, porque para ele `_` é letra).
    - Não medido: árvore grande; o Esc no meio de um arquivo grande no app real (só o
      teste de `read_for`).
  - **As consultas do usuário, guardadas com título: feitas** (2026-12-19, mesma branch).
    - **Guardar:** Ctrl+S na tabela do resultado pede um título e guarda a consulta que
      deu aquele resultado. O rodapé da tabela mostra a tecla.
    - **Listar e rodar:** Alt+V, Q mostra as do usuário depois das prontas, sob o título
      `Yours`, com as teclas seguintes (`B`, `C`...). Enter roda, E põe o SQL no prompt
      do W, como nas prontas.
    - **Alterar:** não há tela de edição. E, rodar, Ctrl+S: o prompt oferece o título
      que a consulta já tem, e o mesmo título (sem diferença de maiúsculas) substitui.
    - **Apagar:** Del sobre uma consulta do usuário, com pergunta antes.
    - **Onde ficam:** no arquivo de estado (`~/.local/state/xylem/history.toml`, chave
      `[[queries]]`), ao lado do histórico e dos marcadores de pasta, e não no
      `config.toml` como o desenho dizia: é o arquivo que o programa já grava sozinho,
      inteiro ou nada, legível só pelo dono. **A confirmar com o autor.**
    - **Limites:** 20 consultas (cada uma tem uma tecla no menu), título de até 60
      caracteres sem caracteres de controle nem de direção, SQL de até 8 KiB.
    - **O arquivo pode ter sido escrito à mão ou por outro:** ao ler, a consulta sem
      título, sem texto ou longa demais fica de fora, as além da vigésima também, e o
      título é mostrado sem caracteres de controle. O SQL guardado roda pela mesma
      conexão que só lê.
    - Uma versão anterior do Xylem que grave o arquivo de estado perde as consultas
      guardadas (ela não conhece a chave).
    - Conferido no app real: Ctrl+S com o título "How many of each kind" gravou a
      consulta no arquivo (modo 0600); depois de fechar e abrir, o menu a mostrou com a
      tecla `B`, e `B` rodou.
    - **Não feito:** mudar a ordem das consultas; rodar uma guardada só sobre os
      marcados (com E e Ctrl+W dá).
  - **Ordenar o resultado com `s` na tabela: feito** (2026-12-19, mesma branch).
    - `s` ordena pelas células da coluna do cursor; `s` de novo na mesma coluna
      inverte. A consulta não roda de novo: as linhas guardadas são as mesmas
      (`Arc`), e o resultado ordenado guarda só a ordem, um número de 4 bytes por
      linha.
    - **A ordem é a do `ORDER BY` do SQLite:** `NULL` primeiro, depois os números pelo
      valor, depois os textos, depois os bytes. Nos textos, sem diferença de maiúsculas
      (como a tabela da lista ordena os nomes), o que difere do `ORDER BY` puro.
      Ordenação estável: empates ficam na ordem da consulta.
    - **Uma coluna de `human()` é texto** e ordena como texto (`1.4 GiB` antes de
      `2.0 KiB`). O manual diz para ter os bytes numa coluna também. Fica em aberto
      ordenar essas colunas pelo valor.
    - O filtro `\` continua ligado depois de ordenar; as marcas das linhas são
      apagadas, porque as linhas mudam de lugar. Ctrl+T e Ctrl+B usam as linhas na
      ordem mostrada.
    - Conferido no app real em Branch sobre `src`: `sum(size)` por `top`, `s` duas
      vezes na coluna dos bytes deu a ordem decrescente do `find` somado por pasta.
    - Não medido: o tempo de ordenar um resultado de milhões de linhas (roda na
      thread da tela).
  - **`JOIN` com um arquivo de fora: feito** (2026-12-19, mesma branch).
    - **Sintaxe:** `file('caminho')` no lugar de uma tabela: `FROM files f JOIN
      file('owners.csv') o ON o.name = f.name`. Uma planilha de um livro pelo número
      (`file('book.xlsx', 2)`), uma tabela de um banco pelo nome (`file('d.sqlite',
      'people')`).
    - **Como chega ao SQLite:** o texto da consulta é lido antes (`with_outside_files`,
      o mesmo leitor de tokens do `contains`), cada `file(...)` é trocado pelo nome de
      uma tabela (`"file_1"`), e o arquivo é lido e copiado para essa tabela, uma
      tabela comum do banco em memória, antes de o autorizador ser instalado. O SQLite
      nunca abre o arquivo; `ATTACH` continua recusado.
      - Tabela comum, e não virtual: o SQLite monta sozinho um índice para o `JOIN`
        (o plano mediu que o `JOIN` sobre a virtual sem índice é quadrático).
      - Descartada a função de tabela (`FROM file('x')` como módulo): o SQLite exige
        as colunas fixas ao registrar o módulo, e elas vêm do arquivo.
    - **Modelo de ameaça:** o caminho é texto escrito na consulta, nunca valor de uma
      linha (`file(name)` é recusado). O arquivo é hostil: é lido pelos leitores do
      visualizador (`records::read_table`; planilha, banco SQLite e Parquet no
      processo à parte), que só entregam células e nomes. Os nomes das colunas são
      limpos (sem caracteres de controle nem de direção, até 64 caracteres, vazio vira
      `col3`, repetido vira `name_2`) e vão entre aspas no `CREATE TABLE`. Tem de ser
      um arquivo comum (não pasta, não FIFO).
    - **Limites:** 4 arquivos por consulta, 64 MiB de células cada. Acima disso é
      recusado, não cortado: um `JOIN` com metade da tabela daria resposta errada. As
      linhas contam também no teto de 1 GiB do SQLite.
    - **Tipos:** as colunas têm afinidade `NUMERIC`: célula que é número vira número
      mesmo num CSV (`quota > 9` compara números), e `007` vira 7. **A confirmar com o
      autor**; a alternativa é tudo texto, com `CAST` onde se quer número.
    - **Caminho relativo** conta da pasta onde a lista começa; `~/` é a pasta do
      usuário. Sempre no disco desta máquina, mesmo com a janela em máquina remota ou
      em arquivo compactado.
    - Conferido no app real sobre `src`: `LEFT JOIN` com um CSV de 30 linhas agrupado
      por equipe deu `(none)` 14, `core` 15, `ui` 15 e os mesmos bytes de uma contagem
      em Python; o mesmo com `file('teams.sqlite', 'people')` (lido pelo processo à
      parte) deu `core` 15 e `ui` 15.
    - Não conferido: planilha, Parquet e dBase como arquivo de fora (o caminho é o
      mesmo `read_table`, mas não rodei); arquivo perto dos 64 MiB; uma planilha pelo
      nome (só pelo número).
    - Os erros de SQL mostram o nome `"file_1"`, não o caminho.
  - **`contains()` e `words()` fora do disco desta máquina: feitos** (2026-12-19, mesma
    branch).
    - **De onde lê:** a cópia da lista diz de onde vem o conteúdo (`ContentsFrom`):
      o disco, o arquivo compactado em que a lista está, ou a máquina remota. A
      consulta usa os mesmos leitores do W: `archive::Extractor` (as entradas saem em
      fluxo, de uma thread que abre o arquivo compactado uma vez) e `Remote::open`
      (SFTP, em pedaços). O leitor é criado no primeiro arquivo lido: uma consulta sem
      `contains` não abre o arquivo compactado.
    - **Montagem de nuvem continua recusada**, com a frase do W ("each one would be
      downloaded").
    - **O índice de `words()`** só vale no disco desta máquina, como no W.
    - **Na máquina remota a consulta pergunta antes de ler** (pedido do autor em
      2026-12-19, depois da primeira versão sem pergunta): `The query reads the
      contents of files through SSH: up to N files (X) may be downloaded. Run it?`.
      - Pergunta quando a janela é remota e o texto da consulta chama `contains` ou
        `words` fora de aspas e comentários (`reads_contents`). Um nome que só parece
        chamada dá uma pergunta a mais, nunca uma a menos.
      - O número é o da lista inteira (ou dos marcados, com Ctrl+W), o máximo: a
        consulta não sabe antes de rodar quais linhas chegam à chamada. O W diz o
        número exato porque decide o resto da condição antes.
      - Vale para o W, para as consultas prontas e para as guardadas. "Não" não roda
        nada.
      - No disco e em arquivo compactado continua sem pergunta.
    - A sessão SFTP da janela é uma só, com um `Mutex`: enquanto a consulta lê um
      pedaço, outra operação da tela na mesma máquina espera esse pedaço.
    - `type` continua sendo o que o nome diz, e `owner` e `group_name` `NULL`, fora do
      disco.
    - Conferido no app real: um zip de `app`, `model` e `search` (30 arquivos), aberto
      com Alt+F5, em Branch: `sum(contains('TODO'))` e `sum(words('budget'))` por pasta
      deram os números do `grep` nas pastas de origem (0/7, 0/2, 0/0).
    - A máquina remota só foi conferida no teste, que fala com o `sftp-server` do
      OpenSSH de verdade; não rodei o app contra uma máquina por SSH.
    - Não medido: arquivo compactado grande (num `.tar.gz` cada entrada pedida fora de
      ordem relê o arquivo desde o início); muitos arquivos por SSH.
  - **A etapa 3 está feita** no que o plano listava. Em aberto, registrado acima: a
    pergunta antes de ler, a contagem de lidos e deixados de fora na mensagem do fim,
    ordenar colunas de `human()` pelo valor, uma planilha pelo nome, e as medições na
    máquina maior. O manual tem a seção "A whole query: SELECT" em `sql.md`, com as
    cinco traduções.

## A ideia

A árvore lida é uma tabela, `files`, com uma linha por arquivo. Uma consulta escolhe
linhas; o resultado vira **marcas**; e com marcas o Xylem já faz tudo: copiar, mover,
apagar, Batch, digitar no terminal (Alt+O).

```sql
ext = 'jpg' AND size > 10e6 AND modified < '2024-01-01'
ext IN ('md', 'txt') AND contains('fatura')
```

Em duas frentes, que se somam:

- **Por fora:** nome, tamanho, data, tipo. Está tudo na memória; a resposta é imediata.
- **Por dentro:** o texto dos arquivos. Sem índice no começo; com índice, por ramo,
  para a resposta na hora que o Google Desktop dava.

## Regras decididas pelo autor (2026-11-14)

1. **A busca é sempre sobre os arquivos logados que estão na lista.** Nunca aparece
   um arquivo que o Xylem não está mostrando: todo resultado pode ser marcado, visto
   e copiado ali mesmo. O índice só acelera; um arquivo que está no índice mas não na
   lista não é resultado. Para procurar num ramo, ele precisa estar logado (`*`,
   Branch), como para qualquer outra operação.
2. **Sem Ctrl, os arquivos da lista; com Ctrl, os marcados.** A mesma tecla com e sem
   Ctrl, como no resto do Xylem (e como o Ctrl+S de hoje, que procura nos marcados).
   O rodapé e o título do prompt dizem em qual dos dois a busca está sendo feita.
3. **Com índice e sem índice é dito com todas as letras.** Antes de rodar, o prompt
   mostra o que vai acontecer: quantos arquivos têm índice em dia, quantos serão
   lidos direto, e o tamanho do que será lido. Depois, o resultado diz o mesmo. O
   manual explica a diferença numa tabela:

   | | Sem índice | Com índice |
   |---|---|---|
   | Resposta | lê cada arquivo na hora | imediata |
   | Custo | tempo a cada busca | tempo e espaço ao indexar |
   | Procura | pedaço de texto (`contains`) ou palavras (`words`) | palavras (`words`) |
   | Arquivo mudado | sempre o conteúdo atual | lido direto se mais novo que o índice |
   | Onde | qualquer lugar logado | só nos ramos que o usuário mandou indexar |

Consequência da regra 1 para a etapa 5: a caixa de busca procura no que está logado,
não em todos os ramos indexados. Um ramo indexado e não logado precisa ser logado
antes; como o índice sabe quais arquivos tem, logar esse ramo pode ser oferecido ali.

## O que já existe e se aproveita

- **`src/viewer/sql_filter.rs`**: o mini-SQL do viewer. Só o predicado do `WHERE`
  (`=`, `<`, `LIKE`, `ILIKE`, `IN`, `IS NULL`, `AND`, `OR`, `NOT`), em Rust puro, sem
  dependência, com recursão limitada. Avalia sobre qualquer coisa que implemente
  `RowContext`: um arquivo da árvore pode ser uma linha. **Não tem** `SELECT`, `GROUP
  BY`, `ORDER BY`, `JOIN` nem chamada de função.
- **`src/search.rs`**: a busca do Ctrl+S. `SearchJob` anda por uma lista de arquivos com
  orçamento de tempo por passo (a tela fica livre, Esc para), e `matches_reader`
  responde sim ou não por arquivo, linha a linha.
- **O modo tabela do viewer** e o **Batch sobre registros**: para mostrar e exportar um
  resultado com colunas.
- **SQLite** (`rusqlite`, C): faz `JOIN` e `GROUP BY`, mas só roda com `V`, e o item 5
  de Segurança do backlog quer trocá-lo por Rust.
- **O cockpit** (`cockpit.md`): a busca no projeto com lista de `arquivo:linha` é a
  mesma peça vista de outro lado. Ver "Relação com o cockpit".

## As colunas de `files`

| Coluna | Vem de | Custo |
|---|---|---|
| `name`, `ext`, `path`, `dir`, `depth` | a árvore | nenhum |
| `size`, `disk`, `modified`, `mode`, `kind` | a árvore (`FileEntry`) | nenhum |
| `tagged` | a árvore | nenhum |
| `git` | o status do Git, se ligado | o que já custa hoje |
| `type` | o tipo do Alt+F (`filetype.rs`) | lê o começo do arquivo |
| `dup` | o grupo de Duplicados, se já calculado | nenhum; vazio se não foi |
| `contains('…')` | o conteúdo | lê o arquivo, ou consulta o índice |

Nomes de coluna em inglês, como os comandos. `modified` aceita data (`'2024-01-01'`) e
idade (`modified > now - 30d` **(?)** pede extensão do mini-SQL).

## Etapas

Cada uma é um PR que se sustenta sozinho; dá para parar depois de qualquer uma.

### 1. Filtro de arquivos: o `WHERE` sobre a árvore

A menor versão útil, quase sem código novo: um **filespec com predicado**. Em Branch
e Showall (ou na pasta), um prompt recebe o predicado e a lista de arquivos passa a
mostrar só o que casa. `Ctrl+T` marca tudo, como hoje. O rodapé diz quantos casaram.

- Usa `sql_filter.rs` como está, com um `RowContext` sobre `FileEntry`.
- Histórico do prompt com exemplos prontos já na primeira vez (quem não sabe SQL copia
  e muda): "maiores que 100 MB", "mexidos esta semana", "imagens sem marca".
- Erro de sintaxe mostra a posição, como no filtro do viewer.
- Já entrega "marcar por atributo", que o Alt+T do ZTreeWin fazia.

### 2. `contains('texto')`, sem índice

- O mini-SQL ganha chamada de função (só as da lista: `contains`, depois `words`).
- **A ordem é a performance:** primeiro as condições baratas, sobre todos; o conteúdo só
  dos que sobraram. `ext = 'md' AND contains('x')` abre só os `.md`. Vale para `AND`; num
  `OR` com `contains`, lê tudo, e o rodapé avisa antes de começar.
- Roda como o Ctrl+S: em segundo plano, progresso, Esc, e o resultado parcial fica.
- Limites: tamanho por arquivo, binários de fora por padrão, links simbólicos não
  seguidos. O rodapé diz o que ficou de fora, nunca mostra um resultado cortado como
  completo.
- Em nuvem (rclone) e por SSH, ler o conteúdo é baixar: pede confirmação com o total
  em bytes, ou é recusado na nuvem **(?)**.

### 3. Resultado como tabela: `SELECT`, `GROUP BY`, `JOIN`

O que chama a atenção: "quais notas desta planilha não têm o PDF na pasta?", "quanto
ocupa cada extensão?" (o "Usage por tipo" do backlog). O resultado abre no modo tabela
do viewer; uma tecla marca na árvore os arquivos das linhas; o Batch exporta.

O motor foi decidido pelo autor em 2026-11-14: o SQLite em memória. A comparação que
levou a isso:

| Opção | A favor | Contra |
|---|---|---|
| SQLite em memória | pronto; `JOIN` com outro `.sqlite` de graça | é C; contraria o item 5 |
| Estender o mini-SQL (`GROUP BY`, `ORDER BY`, `JOIN` de duas tabelas) | Rust, sem dependência, limites nossos | código nosso a escrever e testar |

Atenuante do SQLite aqui: ele não leria arquivo hostil, só dados que o Xylem montou
(nomes entram como valores ligados, nunca como texto da consulta). O risco é menor que
o de abrir um `.sqlite` baixado.

**Colunas a mais, pedidas pelo autor em 2026-12-18** ("eu acrescentaria ainda owner ou
author"). São duas coisas diferentes, e ficam em tempos diferentes:

- **`owner` e `group`, na etapa 3:** o dono e o grupo no sistema de arquivos, como o
  `ls -l` mostra. O Xylem já os obtém para o painel de informações
  (`platform::unix::owner`, `Remote::owner`); no Windows a função devolve vazio, e numa
  montagem de nuvem não há dono real: `NULL` nos dois casos. O dono não está na entrada
  da árvore, então é uma consulta ao sistema por arquivo. Duas saídas, a escolher
  medindo numa árvore grande: ler só quando a consulta usa a coluna, como `type`, ou
  guardar o uid e o gid ao ler a pasta, que já faz o `stat`. Serve a `GROUP BY owner`
  num servidor compartilhado e a `owner <> 'eu'` para achar o que é de root.
- **`author`, depois, com plano próprio:** o autor gravado dentro do documento (PDF,
  DOCX, EPUB, FictionBook). Pede abrir e interpretar cada arquivo com um leitor, e o
  arquivo é hostil: vale o que a seção Segurança diz de indexar (só a pedido, só
  leitores já revistos, limite de tamanho e de tempo, no processo fechado). Melhor como
  uma família de metadados (`author`, `title`, `pages`, e o EXIF das imagens, que o
  BACKLOG já cita), lida sob confirmação como o `contains()` sem índice, ou guardada no
  índice do Alt+N.

**Levantado na mesma conversa, sem decisão do autor:**

- **Agrupamento:** com o SQLite, as funções são as dele (`count`, `sum`, `total`, `avg`,
  `min`, `max`, `group_concat`), e `HAVING`, `ORDER BY` e `LIMIT` vêm junto. Recomendado
  aceitar `HAVING`.
- **`LIKE` e `ILIKE`:** no mini-SQL do W, `LIKE` diferencia maiúsculas e há `ILIKE`; no
  SQLite, `LIKE` ignora maiúsculas em ASCII por padrão e não há `ILIKE` (a conferir na
  documentação). Alinhar os dois é uma decisão.
- **`REGEXP`:** o SQLite só o tem se a função for registrada; registrar com a mesma
  biblioteca `regex` do W faz a condição valer igual nos dois.
- **Onde roda e o que pode:** no processo das tabelas, fechado no Linux, recebendo as
  linhas de `files` sem abrir arquivo; só `SELECT`, sem `ATTACH`, `PRAGMA`, extensões
  nem escrita; limites de linhas e de tempo, com Esc.
- **`JOIN` com um arquivo de fora** (uma planilha, outro `.sqlite`) abre um arquivo
  hostil dentro da consulta: melhor como uma segunda parte da etapa.

#### O catálogo: as linhas de `files` num SQLite em disco (a estudar)

**Ideia do autor em 2026-12-18, a estudar, sem decisão:** "algum modo de manter esses
dados em um sqlite físico, tipo a indexação que já fazemos. Vai exigir que o usuário
atualize antes de usar, pois o Xylem não ficará vigiando modificações no sistema de
arquivos."

**O que não muda:** o SQLite "só interpreta e calcula, não guarda nada" continua sendo a
regra. A consulta da etapa 3 roda sobre a árvore lida, pela tabela virtual, sem arquivo
nenhum. O catálogo é uma opção para o usuário que quiser guardar os dados e ganhar tempo
nas próximas consultas, como o índice de palavras é uma opção para o `words()`. Quem não
pedir nunca tem um.

**Critério do autor (2026-12-18):** "se até uns 2 milhões de arquivos não fizer
diferença, acredito que mais de 90% dos usuários não precisariam do arquivo sqlite salvo
em disco." Então:

- se a consulta sobre a árvore lida, com 2.000.000 de arquivos, responder em tempo de
  uso interativo, **o catálogo sai da etapa 3**. A etapa começa mais simples: sem
  escrita em disco e sem regra nova no processo fechado;
- ele fica como ideia para onde ler a árvore é caro seja qual for o número de arquivos
  (montagem de nuvem, SSH lento, compartilhamento de rede), e para guardar retratos do
  mesmo ramo no tempo, que é outro uso.

O que já se mediu aponta para isso sem fechar a questão: com 2.000.000 de arquivos, o
retrato da árvore para a Tabela do Alt+V leva 150 ms e 278 MiB, e refazer a lista do
Showall 0,66 s ([views.md](views.md), "Medição da Tabela"; BACKLOG, "To evaluate"). Uma
árvore já lida não custa nada para consultar. Faltam duas medidas: um `GROUP BY` do
SQLite sobre a tabela virtual com esse número de linhas, que é o único custo novo da
etapa, e o tempo de ler a árvore, que é o que o catálogo pouparia (o BACKLOG tem em
aberto a medição de um log de `/` e de um home grande).

O que segue é um rascunho de desenho para esse estudo.

- **O quê:** uma tabela `files` com uma linha por arquivo do ramo e as colunas que vêm
  da leitura da pasta: `name`, `ext`, `path`, `dir`, `depth`, `size`, `disk`,
  `modified`, `mode`, `kind`, e `owner` e `group` (guardados aqui, o custo de obtê-los
  fica na atualização, não na consulta). Mais uma tabela pequena com a raiz do ramo, a
  data da atualização, quantos arquivos e a versão do formato.
- **Onde:** `~/.cache/xylem/catalog/<hash da raiz do ramo>.sqlite`, em pasta de modo
  0700, ao lado de `index/`. Um arquivo por ramo, como o índice.
- **Quem pede:** o usuário, ramo por ramo, e só quem quer. Nada é catalogado sem pedir,
  e nada roda com o Xylem fechado. A sugerir: o mesmo Alt+N, que passaria a perguntar pelas duas coisas
  (as palavras e o catálogo), ou uma tecla só dele.
- **Atualizar:** lê o ramo de novo e troca as linhas numa transação só: uma atualização
  parada com Esc deixa o catálogo anterior inteiro. Não é incremental no começo; uma
  árvore só de `stat` é rápida, e medir diz se precisa.
- **Sem catálogo, tudo como antes:** a consulta lê a árvore, e o resultado é o de
  agora.
- **Com catálogo, a consulta diz a idade.** O `SELECT` roda sobre ele sem ler o ramo, e
  o resultado mostra de quando é: `as of 2026-12-18 10:32, 2 days ago`. A decidir como
  o usuário escolhe entre o catálogo e a árvore quando tem os dois: uma pergunta, uma
  tecla no prompt, ou o catálogo só para o ramo que não está lido.
- **Velho pode estar errado.** É a diferença para o índice de palavras, onde o arquivo
  mais novo que o índice é lido direto e o índice velho só deixa a consulta mais lenta.
  Aqui o catálogo é o dado: um arquivo apagado depois da atualização ainda aparece. Por
  isso a idade vai sempre à vista, e por isso:
  - **agir sobre o resultado confere antes.** Marcar na árvore os arquivos das linhas só
    marca os que existem e têm o mesmo tamanho e a mesma data; os outros são contados e
    ditos (`12 changed since the catalog, not tagged`);
  - **quando o ramo está lido na árvore**, comparar o catálogo com ela é de graça (está
    na memória): a consulta pode dizer `340 files differ from what is logged` e oferecer
    atualizar. A decidir se vale a complicação.
- **O que não vai para o catálogo:** `tagged`, `git` e `dup`, que são da sessão e
  mudam sem o disco mudar. A decidir: ficam fora da etapa 3, ou entram por uma tabela
  temporária montada na hora da consulta com o que a sessão sabe. `type` custa ler o
  começo de cada arquivo: fora por padrão, ou a pedido na atualização.
- **`contains()` e `words()`** numa consulta sobre o catálogo respondem pelo índice do
  ramo, se houver; sem índice, pedem a leitura com confirmação, como no W.
- **O que o catálogo dá:** consultar sem ler a árvore inteira (um ramo grande,
  uma montagem lenta), e guardar mais de um retrato do mesmo ramo para cruzar com `JOIN`:
  "o que cresceu desde o mês passado". Retratos com data ficam para depois, mas o
  formato deve permitir.

Segurança, além do que a seção Segurança já diz:

- **Quem escreve.** O SQLite é C e roda no processo das tabelas, fechado no Linux. Para
  escrever o catálogo, esse processo precisa de permissão de escrita em um lugar só, a
  pasta `catalog/` (uma regra a mais do Landlock, e as chamadas de escrita no filtro).
  O processo principal manda as linhas; o SQLite nunca abre outro arquivo.
- **Nomes são hostis:** entram como valores ligados. Um nome que não é UTF-8 precisa de
  decisão: guardar como texto com o caractere de substituição (o que o W mostra hoje) e
  os bytes numa coluna à parte, para a conferência antes de agir achar o arquivo certo.
- **O catálogo no disco é lido de volta.** Fica na pasta do usuário, modo 0700, com a
  mesma confiança do índice; mesmo assim é aberto só para leitura na consulta, com o
  autorizador que já existe (`sqlite_may`), e um catálogo que não abre ou é de outra
  versão é dito e refeito, nunca derruba o Xylem.
- **É uma cópia dos nomes e caminhos do ramo**, guardada depois que o Xylem fecha. Vai
  dito no manual, com o comando de apagar, como o índice. As pastas que o índice deixa
  de fora por costumarem ter segredo (`.ssh`, `.gnupg`) têm nomes de arquivos que também
  dizem algo: a decidir se a mesma lista vale aqui.

A medir antes de decidir: quanto tempo o catálogo poupa de fato. Ler a árvore de um
disco local já é rápido (por isso salvar e carregar o log ficou fora, no BACKLOG); o
ganho deve aparecer em ramo muito grande, em rede e em nuvem. Medir a consulta sobre a
árvore lida contra a consulta sobre o catálogo com 2.000.000 de arquivos, o tempo de
catalogar e o tamanho do arquivo. Se o ganho for pequeno, o catálogo não se justifica.

#### Sobre o que a consulta roda

Vale a regra 1 do autor, que o W já segue: `files` são os arquivos logados que estão na
lista. No diretório, a consulta vê aquela pasta; em Branch, o ramo; em Showall, tudo o
que está logado; com Ctrl, só os marcados. O limite a uma pasta vem de onde se está, sem
escrever caminho. No `osquery` o caminho é obrigatório no `WHERE` porque ele não tem uma
lista atual; aqui a navegação faz esse papel. Dentro da consulta também se restringe,
por `dir` e `path` (`WHERE dir LIKE '/dados/fotos/%'`).

#### Consultas prontas, para quem não escreve SQL

**Ideia do autor em 2026-12-18:** "poderíamos deixar algumas consultas prontas para quem
não entende de sql". O W já tem um começo disso: na primeira vez, ↑ lista exemplos para
alterar. Proposta de desenho:

- **Uma lista com títulos em linguagem comum**, não o SQL. Enter roda e abre o resultado
  na tabela.
- **Uma tecla põe o SQL da consulta escolhida no prompt, para editar.** A lista também
  ensina: trocar `20` por `50`, ou `365` por `90`.
- **As do usuário:** uma consulta escrita pode ser guardada com um título e aparece na
  mesma lista; ficam no arquivo de configuração.
- **Só leem**, como toda a etapa: quem age são os comandos de sempre sobre o resultado.
- **Os títulos são texto da interface**, que é em inglês; a explicação vai nos manuais
  traduzidos.

De fábrica, umas dez, as que respondem ao que todo mundo pergunta (os números são os da
lista abaixo): espaço por extensão (2), os 20 maiores arquivos (4), pastas com mais
bytes (5), grandes e parados há mais de um ano (6), quanto se guarda de cada ano (7),
arquivos por faixa de tamanho (8), o que os duplicados desperdiçam (11), o mesmo nome em
mais de uma pasta (12), arquivos vazios por pasta (17), o que mudou nos últimos 30 dias
(23). As de auditoria e as de pares ficam no manual, como exemplos.

Isso torna mais necessárias duas coisas da lista de faltas no fim desta seção: os
tamanhos legíveis no resultado (quem não escreve SQL não lê `sum(size)` em bytes) e a
pasta de primeiro nível ("quanto ocupa cada pasta" é a primeira que essa pessoa procura).

#### O que já existe no mercado

Levantado em 2026-12-18. Só o `fselect` foi conferido por busca nesse dia; o resto é do
que se conhece, sem verificação.

| Produto | O que faz | O que não tem |
|---|---|---|
| `fselect` (Rust, linha de comando) | sintaxe parecida com SQL sobre arquivos, com `where`, `group by`, `order by`, `limit` e agregados; lê dimensões de imagem, tags de áudio e dentro de arquivos compactados | `JOIN`; o resultado é texto no terminal |
| `osquery` | o sistema operacional como tabelas SQL (SQLite por baixo), com uma tabela `file` | feito para inventário e segurança; pede o caminho no `WHERE` |
| SQLite com `fileio` (`fsdir()`) | um diretório como tabela, o mesmo mecanismo da etapa 3 | interface: é para quem usa o `sqlite3` |
| DuckDB (`glob()`) | SQL completo sobre uma lista de arquivos | é uma ferramenta de dados, não de arquivos |
| Log Parser, da Microsoft | SQL sobre logs e sobre o sistema de arquivos | fora de linha há muito tempo |
| TreeSize, WizTree, WinDirStat | relatórios fixos: por extensão, maiores, mais antigos, por dono | escrever outra pergunta |
| Everything | busca instantânea com sintaxe própria | agrupamento |
| BeOS (BFS), Windows Search, Spotlight | consultas sobre atributos, indexadas pelo sistema | SQL à vista de quem usa |

O que o Xylem teria e os outros não: o resultado como tabela dentro do gerenciador, e
agir sobre ele com os comandos de sempre (marcar, copiar, mover, apagar, Batch). Os
analisadores de disco confirmam a ideia das consultas prontas: existem porque a maioria
quer a resposta sem escrever a pergunta.

#### DuckDB no lugar do SQLite: não

Perguntado pelo autor em 2026-12-18. Conclusão: ficar com o SQLite e medir.

- **A favor do DuckDB:** é colunar e paraleliza o `GROUP BY` (a documentação descreve
  uma tabela de agregação paralela para milhões de grupos; os múltiplos achados, como 75
  vezes em 10 milhões de linhas, vêm de blogs sem metodologia). Lê CSV, Parquet e JSON
  direto na consulta. Tem, pelo que se conhece, `ILIKE` e regex embutidos (a conferir).
- **Contra:** a documentação dele diz que rodar SQL não confiável no mesmo processo é
  inseguro por projeto e pede isolamento pelo sistema além das configurações
  (`enable_external_access`, `lock_configuration`). É uma biblioteca grande em C++ a
  mais, contra o item 5 de Segurança, que já quer tirar o SQLite. Ler arquivos direto é
  um leitor novo de arquivo hostil, fora dos limites dos leitores do Xylem. Aumenta o
  tempo de compilação e o binário (não medido). O SQLite já está no projeto, no processo
  fechado, com autorizador e limites.
- **O que decide:** o tempo de um `GROUP BY` do SQLite sobre 2.000.000 de linhas da
  tabela virtual. Se ficar em tempo de uso interativo, não há o que trocar. Se não
  ficar, avaliar antes o DataFusion, que é Rust e usa o Arrow que o projeto já tem pelo
  Parquet (sugestão não pesquisada).

#### O que o Log Parser fazia, e o que falta para isso

O Log Parser rodava SQL sobre o **conteúdo** de logs e arquivos de dados: "conte os
erros por hora neste log". O autor achou isso interessante em 2026-12-18.

- **O Xylem já tem:** o filtro SQL (`WHERE`) sobre CSV, TSV, JSON Lines, planilhas,
  Parquet e dBase; a consulta inteira (`SELECT`, `JOIN`, `GROUP BY`) só dentro de um
  banco SQLite; e o log como texto, com cores por nível, acompanhamento e filtro de
  linhas com regex.
- **Não tem:** `SELECT` e `GROUP BY` sobre CSV, JSON Lines ou Parquet (só se filtram
  linhas); e o log como tabela, com data, nível e mensagem em colunas. Um log em JSON
  Lines já abre como tabela.
- **Como chegar lá com o mesmo motor:** em vez de `files`, uma tabela virtual com as
  linhas que o leitor de tabelas do Xylem já produz. O `GROUP BY` sobre um CSV sai sem
  leitor novo e com os limites de hoje. O log como tabela pede um leitor por formato
  (syslog, Apache, nginx), que é trabalho à parte. Fica como continuação da etapa 3, sem
  data.

#### Medição: o SQLite sobre 2.000.000 de linhas (2026-12-18)

Pedida pelo autor. Um programa à parte (fora do repositório, em
`~/.cache/xt-dev/sqlmeasure`; quando a etapa for escrita, um teste `*_measure` ignorado
toma o lugar dele), com o `rusqlite` 0.41.1 do projeto (SQLite 3.54.1 embutido),
compilado em release, num i5-1135G7 de 8 núcleos. Os dados são inventados: 2.000.000 de
arquivos em 125.000 pastas, 39 extensões com poucas concentrando a maioria, nomes
repetidos, `modified` já como texto. A tabela virtual percorre essas linhas na memória e
não aceita restrição nenhuma (sem índice). Cada número é de uma rodada; duas rodadas
seguidas deram os mesmos tempos com menos de 3% de diferença.

| Consulta (número da lista abaixo) | Tabela virtual | Tabela do SQLite em memória |
|---|---|---|
| 2: espaço por extensão | 1,54 s | 1,64 s |
| 3: extensões acima de 1 GiB (`HAVING`) | 1,48 s | 1,59 s |
| 4: os 20 maiores | 0,08 s | 0,21 s |
| 5: pastas com mais bytes | 2,49 s | 2,32 s |
| 6: grandes e antigos | 0,13 s | 0,22 s |
| 7: por ano | 2,10 s | 2,15 s |
| 8: por faixa de tamanho | 0,71 s | 0,78 s |
| 12: mesmo nome em várias pastas | 2,19 s | 2,28 s |
| 13: nomes que só diferem em maiúsculas | 3,08 s | 2,78 s |
| 18: por profundidade | 1,08 s | 1,10 s |
| 20: escrita para todos | 0,13 s | 0,24 s |
| 14: RAW sem JPG (`LEFT JOIN`) | parada aos 60 s, com 144 linhas | 0,70 s; com índice em `(dir, ext)`, 0,25 s |

Para escala, a mesma soma por uma tabela de hash em Rust, sem SQL: 0,05 s por extensão
e 0,07 s por pasta.

O que os números dizem:

- **Filtrar e ordenar é imediato** (0,1 a 0,2 s). **Agrupar leva de 0,7 a 3 s.** O SQLite
  agrupa ordenando as linhas, não por hash: daí as 30 vezes de distância para a tabela
  de hash. É usável, mas está no limite do que se chama interativo, e o limite de 3 s
  que as consultas num banco SQLite têm hoje cortaria a 13.
- **A tabela virtual e a tabela do SQLite dão os mesmos tempos** para agrupar. Guardar
  as linhas no SQLite não acelera a consulta. Isso responde ao critério do catálogo: com
  a árvore lida, o catálogo em disco não poupa nada na consulta; só pouparia ler a
  árvore.
- **O `JOIN` é a exceção.** Sobre a tabela virtual sem índice ele é quadrático e não
  termina. Copiar as linhas para uma tabela do SQLite leva 1,2 s e 288 MiB, e aí o
  `JOIN` sai em 0,7 s (o SQLite monta um índice sozinho). Para uma consulta com `JOIN`,
  ou se copia antes, ou a tabela virtual passa a aceitar igualdade em `dir` e `name`
  (`best_index`).
- **Os arquivos temporários do SQLite.** Por padrão a ordenação vai para um arquivo
  temporário, e assim os agrupamentos saem em metade do tempo (0,83 s por extensão em
  vez de 1,54 s). No processo fechado não há onde escrever, e o Xylem não escreve em
  `/tmp`: os números da tabela são com `temp_store = MEMORY`, que é o que valeria.
- **Memória:** a tabela virtual não gasta nada no SQLite; o processo todo usou 350 MiB
  na primeira rodada, quase tudo das linhas inventadas. Com a cópia e o índice, 890 MiB.

**Decidido pelo autor em 2026-12-18, depois da medição: "por enquanto, ficaremos com
sqlite."** Os 1,5 a 3 s para agrupar 2.000.000 de arquivos são aceitos por ora, e os
agrupamentos não são refeitos em Rust nem se troca de motor. O que segue fica como o que
rever se o tempo incomodar no uso:

- se 1,5 a 3 s para agrupar 2.000.000 de arquivos serve. Com 200.000 arquivos deve ficar
  dez vezes menor (não medido);
- se não servir, o que acelera é agrupar por hash: fazer em Rust os agrupamentos das
  consultas prontas, que são poucos e conhecidos, e deixar o SQLite para o que o usuário
  escreve; ou um motor que agrupe por hash (DataFusion, DuckDB), com o custo já descrito.

Não medido: dados reais, outra máquina, `type` e `owner`, `contains()` dentro de um
`SELECT`, e o tempo de passar as linhas do processo principal para o processo fechado.

#### Consultas para testar quando a etapa 3 estiver pronta

Pedido do autor em 2026-12-18: guardar aqui consultas úteis a quem usa, para rodar
quando a funcionalidade existir. Nenhuma foi executada: a etapa 3 não está feita, e a
sintaxe é a do SQLite escrita de cabeça. Cada uma diz o que responde e o que exercita.

A do autor, que deu origem à lista, era:
`select type, sum(bytes) as total_size, count(files) as quantity, avg(bytes) as
average_size from files (ou for filesystem?) group by type order by 2 desc`. Nas
colunas do plano o tamanho é `size`, a contagem é `count(*)` e a tabela é `files`:

```sql
-- 1. Os tipos que mais gastam espaço. (GROUP BY, três agregados, ORDER BY por posição)
SELECT type, sum(size) AS total_size, count(*) AS quantity, avg(size) AS average_size
FROM files GROUP BY type ORDER BY 2 DESC;
```

`type` lê o começo de cada arquivo; a 2 responde quase o mesmo sem ler nada.

**Espaço**

```sql
-- 2. O mesmo por extensão, sem abrir arquivo. (o "Usage por tipo" do BACKLOG)
SELECT ext, sum(size) AS total_size, count(*) AS quantity, avg(size) AS average_size
FROM files GROUP BY ext ORDER BY total_size DESC;

-- 3. Só as extensões que passam de 1 GiB. (HAVING)
SELECT ext, sum(size) AS total_size FROM files
GROUP BY ext HAVING sum(size) > 1073741824 ORDER BY total_size DESC;

-- 4. Os 20 maiores arquivos. (ORDER BY, LIMIT)
SELECT path, size FROM files ORDER BY size DESC LIMIT 20;

-- 5. As pastas com mais bytes nelas mesmas (sem as subpastas).
SELECT dir, sum(size) AS total_size, count(*) AS quantity
FROM files GROUP BY dir ORDER BY total_size DESC LIMIT 20;

-- 6. Grandes e parados: mais de 100 MiB sem mudança há mais de um ano.
SELECT path, size, modified FROM files
WHERE size > 104857600 AND age_days > 365 ORDER BY size DESC;

-- 7. Quanto se guarda de cada ano. (função de data sobre `modified`)
SELECT strftime('%Y', modified) AS year, count(*) AS quantity, sum(size) AS total_size
FROM files GROUP BY year ORDER BY year;

-- 8. Arquivos por faixa de tamanho. (CASE)
SELECT CASE WHEN size < 1024 THEN '1: under 1 KiB'
            WHEN size < 1048576 THEN '2: under 1 MiB'
            WHEN size < 1073741824 THEN '3: under 1 GiB'
            ELSE '4: 1 GiB and over' END AS range,
       count(*) AS quantity, sum(size) AS total_size
FROM files GROUP BY range ORDER BY range;

-- 9. Onde o disco gasta mais do que o arquivo tem (blocos), e onde gasta menos
--    (arquivos esparsos, compressão do sistema de arquivos).
SELECT ext, sum(size) AS in_files, sum(disk) AS on_disk, sum(disk) - sum(size) AS slack
FROM files GROUP BY ext ORDER BY slack DESC LIMIT 20;

-- 10. Quanto cada dono ocupa. (pede `owner`)
SELECT owner, count(*) AS quantity, sum(size) AS total_size
FROM files GROUP BY owner ORDER BY total_size DESC;
```

**Duplicados e nomes repetidos**

```sql
-- 11. O que os duplicados desperdiçam, grupo a grupo. (pede Alt+D antes; `dup`)
SELECT dup, count(*) AS copies, min(size) AS each, (count(*) - 1) * min(size) AS wasted
FROM files WHERE dup IS NOT NULL GROUP BY dup ORDER BY wasted DESC;

-- 12. O mesmo nome em mais de uma pasta.
SELECT name, count(*) AS places, sum(size) AS total_size
FROM files GROUP BY name HAVING count(*) > 1 ORDER BY places DESC, name;

-- 13. Nomes que só diferem em maiúsculas na mesma pasta: colidem ao copiar para
--     Windows ou macOS.
SELECT dir, lower(name) AS folded, count(*) AS quantity
FROM files GROUP BY dir, lower(name) HAVING count(*) > 1;
```

**Pares que faltam** (o `JOIN` da tabela com ela mesma; o exemplo do plano era "quais
notas não têm o PDF na pasta")

```sql
-- 14. Fotos RAW sem o JPG ao lado. (LEFT JOIN, o nome sem a extensão calculado)
SELECT a.path FROM files a
LEFT JOIN files b
  ON b.dir = a.dir AND b.ext = 'jpg'
 AND substr(b.name, 1, length(b.name) - 4) = substr(a.name, 1, length(a.name) - 4)
WHERE a.ext = 'cr2' AND b.name IS NULL;

-- 15. Fontes sem teste: cada `x.rs` de `src` sem um `x_test.rs` em lugar nenhum.
SELECT a.path FROM files a
WHERE a.ext = 'rs' AND a.name NOT LIKE '%\_test.rs' ESCAPE '\'
  AND NOT EXISTS (SELECT 1 FROM files b
                  WHERE b.name = substr(a.name, 1, length(a.name) - 3) || '_test.rs');
```

**Arrumação e auditoria**

```sql
-- 16. As pastas com mais arquivos.
SELECT dir, count(*) AS quantity FROM files GROUP BY dir ORDER BY quantity DESC LIMIT 20;

-- 17. Arquivos vazios, por pasta.
SELECT dir, count(*) AS quantity FROM files WHERE size = 0 GROUP BY dir ORDER BY quantity DESC;

-- 18. Quantos arquivos em cada profundidade.
SELECT depth, count(*) AS quantity, sum(size) AS total_size
FROM files GROUP BY depth ORDER BY depth;

-- 19. Caminhos longos demais para outros sistemas.
SELECT length(path) AS characters, path FROM files
WHERE length(path) > 255 ORDER BY characters DESC;

-- 20. Arquivos que qualquer um pode escrever. (`mode` é escrito como 644: o último
--     algarismo com o bit 2)
SELECT path, mode, owner FROM files WHERE kind = 'file' AND mode % 10 IN (2, 3, 6, 7);

-- 21. Extensões que aparecem uma vez só: o que destoa do resto.
SELECT ext, min(path) AS the_file FROM files GROUP BY ext HAVING count(*) = 1 ORDER BY ext;

-- 22. Links simbólicos, por pasta.
SELECT dir, count(*) AS quantity FROM files WHERE kind = 'link' GROUP BY dir;

-- 23. O que mudou nos últimos 30 dias, dia a dia.
SELECT substr(modified, 1, 10) AS day, count(*) AS quantity, sum(size) AS total_size
FROM files WHERE age_days < 30 GROUP BY day ORDER BY day DESC;
```

**Com o que a sessão sabe** (`git`, `tagged`) **e com o conteúdo**

```sql
-- 24. O estado do repositório em números. (pede o Git ligado)
SELECT git, count(*) AS quantity, sum(size) AS total_size
FROM files WHERE git IS NOT NULL GROUP BY git ORDER BY quantity DESC;

-- 25. Os maiores arquivos fora do controle de versão.
SELECT path, size FROM files WHERE git = '??' ORDER BY size DESC LIMIT 20;

-- 26. O que está marcado, por extensão, antes de copiar ou apagar.
SELECT ext, count(*) AS quantity, sum(size) AS total_size
FROM files WHERE tagged GROUP BY ext ORDER BY total_size DESC;

-- 27. Onde estão os TODO, por extensão. (contains() dentro de um SELECT: lê os
--     arquivos, com a confirmação de sempre, ou responde pelo índice)
SELECT ext, count(*) AS quantity FROM files WHERE contains('TODO')
GROUP BY ext ORDER BY quantity DESC;
```

O que a lista pede e o plano ainda não tem, a decidir quando a etapa for escrita:

- **A pasta de cima** (a primeira abaixo da raiz do ramo), para somar por ramo com as
  subpastas: "quanto ocupa cada pasta de primeiro nível". Com `dir` só se soma pasta a
  pasta (a 5), e cortar o caminho com as funções de texto do SQLite fica ilegível. Uma
  coluna `top`, ou uma função `under(dir, n)`.
- **O nome sem a extensão** (`stem`), que a 14 e a 15 calculam com `substr` e erram
  quando a extensão não tem três letras.
- **`REGEXP` no SQLite**, para nomes com caracteres fora do ASCII ou com espaço no fim:
  `name REGEXP '[^\x20-\x7E]'`.
- **Tamanhos legíveis no resultado:** `sum(size)` sai em bytes. Ou a tabela do resultado
  mostra a coluna como tamanho, ou há uma função (`human(n)`).
- **`LIKE` com `ESCAPE`** (a 15): o mini-SQL do W não tem; no SQLite existe.
- **`tagged`, `git` e `dup`** só existem com a árvore lida na sessão: as 11 e 24 a 26
  não rodam sobre um catálogo em disco.

### 4. Índice por ramo

Para o conteúdo responder na hora. **Pedido pelo usuário, ramo por ramo**, como o Log:
"indexe este ramo". Nada é indexado sem pedir, e não há serviço em segundo plano
quando o Xylem está fechado.

- **Motor: `tantivy`** (ver "A tantivy, conferida").
- **Onde:** `~/.cache/xylem/index/<hash da raiz do ramo>/`, modo 0700.
- **O quê:** texto, e depois as células das tabelas que o viewer já lê (CSV, XLSX,
  Parquet, SQLite), pelos mesmos leitores e com os mesmos limites. PDF e Office com
  texto corrido ficam fora: pedem leitores novos de arquivo hostil.
- **Guardado por arquivo:** caminho, tamanho e data, para saber se mudou.
- **Atualização:** ao indexar de novo, só o que mudou (tamanho ou data), o que é novo e
  o que sumiu. Na consulta, arquivo mais novo que o índice é lido direto, como na etapa
  2: o índice velho deixa a consulta mais lenta, nunca errada.
- **Fora por padrão:** `.git`, `target`, `node_modules`, e o que costuma ter segredo
  (`.ssh`, `.gnupg`, `.env`, `*.key`, `*.pem`), com lista configurável. O índice é uma
  cópia pesquisável do conteúdo: isso vai dito no manual, com o comando de apagar.
- **Índice corrompido ou de outra versão:** erro ou pânico ao abrir descarta e avisa;
  nunca derruba o Xylem (`panic_guard.rs`).
- **Nuvem e SSH:** sem índice no começo.

### 5. A caixa de busca: a experiência do Google Desktop

Uma tecla, uma caixa, digitar e ver os resultados chegando, sem SQL. Sobre os arquivos
logados da lista (com Ctrl, os marcados), por nome e por conteúdo. Cada linha: arquivo, trecho
com o termo, data. Enter vai ao arquivo (ou abre o viewer na linha); `T` marca.

É a porta de entrada para quem não escreve consultas, e o que aparece no GIF. A lista
é a mesma do histórico dos prompts (`HistoryList`) com outra fonte.

## Subcadeia ou palavra **(?)**

Um índice de texto guarda **palavras**; a busca de hoje acha **pedaços** (`fatur` acha
`faturamento`). São respostas diferentes, e esconder isso gera resultado que muda
conforme haja índice ou não. Recomendação: duas funções, cada uma com um sentido só.

- `contains('fatur')`: pedaço de texto, exato, sempre lendo o arquivo (etapa 2).
- `words('fatura 2024')`: palavras inteiras (e prefixo com `fatur*`), pelo índice onde
  houver e lendo onde não houver, com a mesma separação de palavras nos dois caminhos.

A caixa de busca (etapa 5) usa `words`.

## Performance: o que se sabe e o que medir

Medições realizadas em 2026-11-15 (build release, máquina Linux x86_64, disco local SSD NVMe, HOME isolado):

1. **Árvore do Xylem** (429 arquivos logados fora de `target`):
   - Primeira indexação: 1,5 s, índice de 452 KB.
   - Reindexação sem mudanças: imediata (lê apenas o que mudou).
   - Consulta `words('memchr')`: imediata ("420 answered by the index").

2. **Ramo grande sintético** (`~/.cache/xt-dev/bigtree/`, 200.000 arquivos de texto em 2.000 pastas, 29,3 MiB de texto, 790 MB em disco):
   - Leitura completa da árvore (`*`, expand all): 4,03 s, RSS 38,0 MB (pico 38,0 MB).
   - Primeira indexação (`Alt+N`): 6,07 s para ler e indexar todos os 200.000 arquivos.
   - Tamanho do índice no disco: 7,5 MB.
   - Consulta `W` com `words('tantivy')` em Branch sobre os 200.000 arquivos: **0,58 s** de resposta, 12.244 arquivos casados, delta RSS de **+78,9 MB** (pico total 158,1 MB), sem pergunta (200.000 respondidos pelo índice).
   - Consulta `W` com `contains('synthetic')` sem índice: 1,10 s até abrir a pergunta de confirmação de leitura ("No index: read the contents of 200,000 files (29.3 MiB)?").

O que se conclui: mesmo em um ramo com 200.000 arquivos, o tempo de consulta pelo índice fica em ~0,58 s e o consumo de memória adicional fica em ~79 MB, bem abaixo dos limites de tolerância (~1 s e ~200 MB), confirmando que a implementação atende com folga e não exige cache ou pré-filtragem complexa no momento.

## A tantivy, conferida

Conferido em 2026-11-14, num projeto de rascunho em `~/.cache/xt-dev/tantivy-check`
(só `cargo tree`, sem compilar):

- Versão **0.27.0**, Rust mínimo 1.88.
- Com `default-features = false` e `features = ["mmap", "lz4-compression"]`: **128
  crates** na árvore (parte já está no Xylem, que tem 283), **nenhuma dependência em
  C**. O único `-sys` é `linux-raw-sys`, que são definições de chamadas do sistema em
  Rust.
- As features padrão incluem `columnar-zstd-compression`, que traz o zstd em C:
  **desligar**, como no Parquet.
- Não conferido: tempo de compilação, tamanho do binário, comportamento com índice
  corrompido (fuzz), e se a separação de palavras dela serve para português (acentos,
  `ação` = `AÇÃO`, que o `search.rs` já trata).

Fica atrás de uma feature do Cargo (`index`), para o binário sem ela continuar
pequeno e para os pacotes poderem escolher.

Por que não as alternativas: o FTS5 do SQLite funcionaria, mas é C e rodaria sem
ninguém pedir; o DuckDB é C++, bem maior, e busca textual não é o forte dele.

## Segurança

- **A consulta só lê.** Quem age são os comandos de sempre, com as confirmações de
  sempre. Não há `UPDATE` nem `DELETE` sobre `files`.
- **Nomes e conteúdo são hostis:** entram como valores, nunca como texto da consulta;
  na tela, sem caracteres de controle nem bidi, com tamanho limitado, como o resto.
- **Limites:** tamanho da consulta e profundidade (o mini-SQL já tem), número de linhas
  do resultado, bytes lidos por arquivo, tempo por passo. Passou do limite, para e diz.
- **Indexar é abrir arquivos sem o `V`.** Por isso só a pedido, só os leitores que já
  passaram pela revisão de segurança, cada arquivo com limite de tamanho e de tempo, e
  um arquivo que faz o leitor falhar é pulado e contado, sem parar a indexação.
- **O índice** fica no cache do usuário, modo 0700; apagar o índice é um comando.

## Relação com o cockpit

A "busca no projeto" do `cockpit.md` devolve **linhas** (`arquivo:linha: texto`); a
consulta devolve **arquivos**. É o mesmo motor de leitura com duas saídas. Sugestão:
fazer a busca com linhas uma vez só (em `search.rs`), e as duas telas usam: a lista de
locais do cockpit e o trecho mostrado na caixa de busca (etapa 5).

## Decisões em aberto

1. **A tecla.** Decidido: a mesma letra sem Ctrl (a lista) e com Ctrl (os marcados).
   Falta escolher a letra: `Q` é Quit e `S` é Showall (com Ctrl+S já sendo a busca nos
   marcados). Para a etapa 1, estender o Filespec (`F`), que aceitaria predicado além
   de máscara **(?)**; para a busca por conteúdo, uma letra a escolher.
2. **O motor da etapa 3:** decidido pelo autor em 2026-11-14, e confirmado em
   2026-12-18: o SQLite que já está no projeto, lendo a árvore pela tabela virtual
   `files` (ver "Andamento"). O mini-SQL segue nas etapas 1 e 2.
3. **`contains` e `words` separados?** Recomendo sim.
4. **Conteúdo na nuvem:** confirmar com o total em bytes, ou recusar. Recomendo recusar
   na nuvem e confirmar por SSH.
5. **O motor do índice é a tantivy:** decidido pelo autor em 2026-11-14. Em aberto só
   se entra como dependência opcional; recomendo sim, feature `index`.
6. **Onde a etapa 5 entra no roteiro:** é a mais visível, mas depende da 4.

## Fora deste estudo

- Indexador do disco inteiro em segundo plano, com o Xylem fechado.
- PDF, DOCX e outros formatos que pedem leitor novo. Os metadados de dentro dos
  arquivos (EXIF das fotos, ID3 das músicas, autor dos documentos) têm um estudo à
  parte: [query-metadata.md](query-metadata.md).
- E-mail, histórico do navegador e o resto do que o Google Desktop indexava.
- Busca por significado (embeddings) e qualquer coisa que mande conteúdo para fora da
  máquina.
- Consultas que escrevem.
