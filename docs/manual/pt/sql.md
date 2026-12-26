# Encontrar arquivos: SQL e a caixa de busca

O [filespec](filespec.md) escolhe arquivos pelo nome, pela data e pelo tamanho. O Xylem também os encontra por uma condição escrita em SQL, sobre o que sabe de cada arquivo e sobre o conteúdo dele (**W**), e pelas palavras que contêm (**P**). Para ir a um arquivo ou a uma pasta por pedaços do nome, veja [Busca aproximada](fuzzy.md); para todas as formas de encontrar coisas, [Encontrar arquivos e pastas](finding.md).

## Uma condição SQL (W)

**W** recebe uma condição escrita como o `WHERE` de uma consulta SQL, e a lista passa a mostrar apenas os arquivos que a satisfazem, além do filespec. **Ctrl+W** olha apenas para os arquivos marcados. Funciona no diretório, em Branch e em Showall, e somente sobre o que já foi lido (*logged*): um arquivo que o Xylem não está mostrando nunca é resultado.

```sql
ext = 'jpg' AND size > 10000000
ext IN ('md', 'txt') AND age_days < 7
name LIKE 'relatorio%' AND depth >= 2
```

Cada arquivo é uma linha com estas colunas:

| Coluna | O que é |
|---|---|
| `name` | o nome, com a extensão |
| `ext` | a extensão, em minúsculas e sem o ponto (`''` quando não há) |
| `path`, `dir` | o caminho completo do arquivo e o da sua pasta |
| `depth` | quantas pastas abaixo da raiz da árvore fica a pasta do arquivo |
| `size`, `disk` | o tamanho em bytes e o espaço que ocupa no disco |
| `modified` | a data da última alteração, na hora local, como `2026-11-15 09:30:00`: `modified >= '2026-01-01'` |
| `age_days` | dias desde essa alteração (`age_days < 7`: a última semana) |
| `mode` | as permissões como são escritas: `mode = 644` |
| `kind` | `file`, `link` ou `other` |
| `tagged` | se o arquivo está marcado: `NOT tagged` |
| `git` | o status do Git em duas letras (`' M'`, `'M '`, `'??'`, `'  '` se limpo); `NULL` fora de repositório ou com Git desligado |
| `type` | o tipo do arquivo, como no Alt+F (`'PNG image, 800 x 600'`, `'Rust source'`, `'empty'`); lido só quando a condição precisa |
| `dup` | número do grupo de duplicados (1, 2...), se o Alt+D já calculou; `NULL` se não for duplicado |

Os operadores são os do [filtro de tabelas](tables.md#o-filtro-sql): `=`, `<>`, `<`, `<=`, `>`, `>=`, `LIKE`, `ILIKE`, `REGEXP`, `IN`, `IS NULL`, `AND`, `OR`, `NOT` e parênteses. Números são escritos inteiros (`10000000`, não `10e6`). Um nome de coluna inexistente é recusado mostrando a lista das colunas válidas, e uma condição que nenhum arquivo satisfaz não altera a lista.

O título da janela de arquivos mostra a condição após o filespec, e a mensagem informa quantos arquivos casaram. **Ctrl+T** marca todos eles, e a partir daí podem ser copiados, movidos, excluídos ou enviados para um [Batch](execute.md). **W** com o prompt vazio volta a mostrar toda a lista. Na primeira vez, **↑** traz alguns exemplos prontos para editar.

### Dentro dos arquivos: contains()

`contains('texto')` é verdadeiro para um arquivo que contenha o texto, sem diferenciar maiúsculas e minúsculas, assim como a [busca](search.md) do Ctrl+S o encontra (`*` dentro do texto vale por qualquer trecho na mesma linha):

```sql
ext IN ('md', 'txt') AND contains('fatura')
contains('TODO') AND NOT contains('DONE')
```

`contains` sempre lê os arquivos quando a condição roda, o que leva tempo: um índice guarda palavras, não pedaços no meio delas (para usar o índice, veja `words` abaixo). Antes de ler, o Xylem pergunta, informando quantos arquivos e quantos bytes serão lidos: `No index: read the contents of 1,234 files (2.3 GB)?` (em máquina remota, avisa também que serão baixados via SSH). Apenas os arquivos cuja resposta depende do conteúdo são lidos: com `ext = 'md' AND contains('x')`, somente os arquivos `.md`. O rodapé mostra o andamento da leitura e **Esc** a interrompe: a lista passa a mostrar o que foi encontrado até ali, e a mensagem informa que parou.

Alguns arquivos ficam de fora da leitura, e a mensagem ao final informa quantos de cada tipo foram ignorados: arquivos binários (um byte zero nos primeiros 8 KiB), links simbólicos (não são seguidos), arquivos acima de 256 MiB e os que não puderam ser lidos. Um arquivo deixado de fora nunca entra no resultado, nem mesmo em `NOT contains(...)`.

Em montagem de nuvem, `contains` é recusado: cada arquivo precisaria ser baixado. A lista mantém o que foi encontrado no momento da leitura: um arquivo alterado ou criado depois só aparece rodando **W** novamente.

`contains` entra sozinho como condição própria ligada por `AND`, `OR` e `NOT` (`contains('a') = 1` é recusado), e recebe um texto entre aspas.

### Palavras inteiras, prefixos e índice: words()

`words('fatura marco')` é verdadeiro para um arquivo que contenha todas essas palavras, em qualquer ordem e em qualquer posição. Uma palavra é uma sequência de letras e dígitos, comparada sem diferenciar maiúsculas de minúsculas nem acentos: `words('acao')` encontra `Ação`. Ao contrário de `contains`, ela busca palavras inteiras (`words('fatura')` não encontra `faturas`), a menos que você termine a palavra com `*` para buscar por prefixo: `words('fatur*')` (ou `words('andre*')`) encontra qualquer palavra que comece por `fatur` (ou `andre`).

```sql
words('fatura 2024') AND ext IN ('txt', 'md', 'csv')
words('andre*')
```

`words` pode ser respondido por um **índice** do ramo, sem precisar ler os arquivos na hora. **Alt+N** na árvore (ou na janela de arquivos, para a pasta do arquivo) indexa os arquivos lidos do ramo, após confirmação: ele os lê uma vez, em segundo plano, podendo parar com **Esc** e mantendo o que já foi feito. Indexar novamente lê apenas os arquivos que mudaram e remove os que saíram. Em um ramo que já possui índice, Alt+N oferece atualizar o índice ou apagá-lo.

|  | Sem índice | Com índice |
|---|---|---|
| Resposta | lê cada arquivo quando W roda | imediata |
| Custo | tempo a cada condição | tempo e espaço ao indexar |
| Procura | trecho de texto (`contains`) ou palavras/prefixos (`words`) | palavras e prefixos (`words`) |
| Arquivo alterado depois | o conteúdo atual | lido novamente na hora, como sem índice |
| Onde | qualquer lugar lido (*logged*) | apenas nos ramos indexados com Alt+N |

Antes de ler, a confirmação informa ambos: `Index: 3,120 files up to date. No index: read the contents of 12 files (1.2 MiB)?`. Quando o índice responde por todos os arquivos, não há pergunta, e a mensagem informa `answered by the index`. O índice nunca produz resposta desatualizada: um arquivo alterado após ter sido indexado (outro tamanho ou data) é lido novamente na hora.

O que fica fora do índice: arquivos binários, arquivos acima de 64 MiB (W os lê quando necessário), links simbólicos, e pastas e arquivos configurados em `index_ignore` no `config.toml` (ou em F12, página 4, opção E; por padrão: `.git`, `target`, `node_modules`, `.ssh`, `.gnupg`, `.env`, `*.key`, `*.pem`, `id_rsa`, `id_ed25519`). Remover os padrões de segredos copia senhas e chaves privadas para o índice. Arquivos em máquina remota, dentro de arquivo compactado ou em montagem de nuvem não são indexados.

O índice é uma cópia das palavras dos arquivos, mantida no cache do Xylem (`~/.cache/xylem/index`, em uma pasta que só o seu usuário pode ler; `%LOCALAPPDATA%\xylem\cache\index` no Windows) até que você o apague com Alt+N ou exclua essa pasta. Um índice ilegível (corrompido ou de outra versão do Xylem) é informado na confirmação, seus arquivos são lidos normalmente, e Alt+N o reconstrói.

### Uma consulta inteira: SELECT

Quando o que se digita no **W** começa com `SELECT` (ou `WITH`), é uma consulta inteira e não uma condição: a lista fica como está, e a resposta abre como uma [tabela](tables.md) no viewer. Os arquivos da lista são a tabela `files`, com as colunas acima. **Ctrl+W** entrega à consulta apenas os arquivos marcados.

```sql
SELECT ext, count(*) AS quantity, sum(size) AS total_size, avg(size) AS average
FROM files GROUP BY ext ORDER BY total_size DESC

SELECT dir, sum(size) AS bytes FROM files GROUP BY dir HAVING sum(size) > 1000000000

SELECT a.path FROM files a LEFT JOIN files b
  ON b.dir = a.dir AND b.name = a.name || '.sig'
WHERE a.ext = 'iso' AND b.name IS NULL
```

A primeira diz quais extensões ocupam mais espaço; a segunda, as pastas com mais de 1 GB; a terceira, os arquivos `.iso` que não têm uma assinatura ao lado.

`human(n)` escreve um número de bytes como os painéis fazem: `human(sum(size))` dá `1.4 GiB`. É texto, então a ordenação é pelos próprios bytes: `ORDER BY sum(size) DESC`.

Quem roda a consulta é o SQLite, então a linguagem é a dele: `GROUP BY`, `HAVING`, `ORDER BY`, `LIMIT`, `JOIN`, subconsultas, `CASE` e as suas funções (`count`, `sum`, `avg`, `min`, `max`, `group_concat`, `lower`, `substr`, `strftime`...). O que muda em relação a uma condição:

| | Condição (`ext = 'jpg'`) | Consulta inteira (`SELECT ...`) |
|---|---|---|
| `LIKE` | maiúsculas e minúsculas são diferentes; `ILIKE` ignora a diferença | ignora maiúsculas e minúsculas nas letras de A a Z; não existe `ILIKE` |
| `REGEXP` | igual | `name REGEXP '^log-[0-9]{4}'`: uma expressão regular achada em qualquer ponto do texto; diferencia maiúsculas, e `(?i)` no começo ignora a diferença |
| `contains()`, `words()` | uma condição por si; pergunta antes de ler; um arquivo deixado de fora não é resultado | um valor, em qualquer lugar da consulta: 1, 0, ou `NULL` para um arquivo deixado de fora; lê sem perguntar, exceto em outra máquina (veja abaixo) |
| `lines()`, `sha256()` | | o número de linhas de um arquivo de texto e o SHA-256 de qualquer arquivo: veja abaixo. Cada uma lê o seu arquivo inteiro |
| `type` | lido quando a condição precisa dele | igual: cada arquivo só é aberto se a consulta usa a coluna. Fora do disco desta máquina (dentro de um arquivo compactado, em outra máquina, numa montagem de nuvem) nenhum arquivo é aberto, e o tipo é o que o nome diz sozinho |
| `owner`, `group_name` | | o usuário e o grupo donos do arquivo, como o `ls -l` mostra: `GROUP BY owner`, `owner <> 'root'`. Perguntados ao disco para cada arquivo, só se a consulta os usa. `NULL` fora do disco desta máquina, e no Windows. O grupo é `group_name` porque `group` é uma palavra do SQL |
| `tagged` | `NOT tagged` | igual; mostrado como 1 ou 0 |
| `top` | | a pasta de cima: o nome da pasta logo abaixo de onde a lista começa (a pasta, o ramo do Branch, ou a raiz da árvore em Showall) sob a qual o arquivo está, em qualquer profundidade; `.` para um arquivo da própria pasta de partida. `GROUP BY top` soma cada pasta de primeiro nível com todas as subpastas |

[`contains('text')`](#dentro-dos-arquivos-contains) e [`words('a b')`](#palavras-inteiras-prefixos-e-índice-words) olham dentro dos arquivos como numa condição, e podem ir em qualquer lugar de uma consulta:

```sql
SELECT ext, count(*) AS files FROM files WHERE contains('TODO') GROUP BY ext
SELECT top, sum(words('invoice 2024')) AS with_it, count(*) AS files FROM files GROUP BY top
```

Cada uma vale 1 ou 0 para o seu arquivo, e `NULL` para um arquivo deixado de fora (binário, link simbólico, com mais de 256 MiB, ou que não pôde ser lido); assim esse arquivo não é resultado nem de `contains(...)` nem de `NOT contains(...)`, e `WHERE contains('x') IS NULL` os lista. `words` é respondido pelo índice do ramo onde há um; `contains` sempre lê. Não há pergunta antes da leitura: só são lidos os arquivos das linhas que chegam à chamada (com `WHERE ext = 'md' AND contains('x')`, só os `.md`), o rodapé mostra a consulta rodando, e **Esc** a interrompe. Dentro de um arquivo compactado elas leem as entradas dele. Em outra máquina os arquivos são baixados por SSH à medida que são lidos, e ali a consulta pergunta antes: `The query reads the contents of files through SSH: up to 1,234 files (2.3 GiB) may be downloaded. Run it?`. O número é o da lista inteira, o máximo que pode ser: uma consulta não sabe antes de rodar quais arquivos vai ler, então estreite-a (`WHERE ext = 'log' AND contains('x')`) para baixar menos. O índice do `words` é só do disco desta máquina. Numa montagem de nuvem elas são recusadas, como numa condição.

Numa consulta que cita `files` duas vezes, diga qual com a coluna escondida `file_id`: `contains(a.file_id, 'x')`.

#### Linhas e hashes: lines() e sha256()

Outras duas funções leem os arquivos, e não levam nada entre os parênteses:

```sql
SELECT ext, count(*) AS files, sum(lines()) AS lines FROM files GROUP BY ext ORDER BY lines DESC
SELECT path FROM files WHERE sha256() = 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855'
SELECT sha256() AS hash, count(*) AS copies, group_concat(name, ' | ') AS names FROM files GROUP BY hash HAVING copies > 1
```

A primeira conta as linhas de código de cada extensão; a segunda acha o arquivo que tem um hash que alguém publicou; a terceira, os arquivos de mesmo conteúdo entre os da lista.

| | |
|---|---|
| `lines()` | as linhas de um arquivo de texto: cada fim de linha, e mais uma para uma última linha que não o tem. Um arquivo vazio tem 0. `NULL` para os arquivos que `contains()` deixa de fora: binário, link simbólico, acima de 256 MiB ou que não pôde ser lido. `sum(lines())` soma os outros |
| `sha256()` | o SHA-256 do arquivo, nos 64 dígitos que o `sha256sum` escreve, em minúsculas. De qualquer arquivo, texto ou não, de qualquer tamanho. `NULL` para um link simbólico e para um arquivo que não pôde ser lido |

Cada chamada lê o seu arquivo do começo ao fim, então restrinja a consulta antes dela: com `WHERE size > 1000000 AND sha256() = '...'`, só os arquivos acima desse tamanho são lidos. Um arquivo é lido uma vez, por mais vezes que a consulta nomeie a chamada. Como com `contains()`, não há pergunta antes, **Esc** para a consulta, dentro de um arquivo compactado as entradas são lidas, em outra máquina a consulta pergunta antes de baixar, e numa montagem de nuvem elas são recusadas. Com `files` duas vezes na consulta: `lines(a.file_id)`.

Um arquivo de somas de verificação é uma tabela para `file()`, com as colunas `hash`, `name` e `algo`, de modo que uma pasta inteira é conferida contra ele numa consulta só:

```sql
SELECT s.name, CASE WHEN f.name IS NULL THEN 'missing' WHEN sha256(f.file_id) = s.hash THEN 'equal' ELSE 'different' END AS state
FROM file('SHA256SUMS') s LEFT JOIN files f ON f.name = s.name
```

`sha256()` é o único hash que uma consulta calcula, então isto serve a um arquivo de SHA-256. Para conferir um arquivo contra qualquer um dos hashes, há o `H`.

Na tabela do resultado, `\` filtra as linhas e **Ctrl+B** as grava num arquivo com o [Batch](execute.md), como em qualquer tabela. A nota abaixo diz quantas linhas vieram de quantos arquivos, e quanto tempo levou.

**s** ordena as linhas pela coluna sob o cursor, e **s** de novo na mesma coluna as ordena ao contrário; a consulta não roda de novo. A ordem é a do `ORDER BY`: primeiro as células vazias (`NULL`), depois os números pelo valor, depois os textos, sem diferença entre maiúsculas e minúsculas. Uma coluna feita com `human()` é texto, e ordena como texto: para ordenar por tamanho, tenha também os bytes numa coluna (`sum(size) AS bytes`) e ordene por ela. Ordenar apaga as marcas das linhas.

**Ctrl+T** marca na árvore os arquivos das linhas, e daí em diante eles podem ser copiados, movidos ou apagados como quaisquer arquivos marcados. Para isso a consulta precisa dizer qual arquivo é cada linha, com a coluna `path`, ou com `dir` e `name`:

```sql
SELECT path, size FROM files WHERE size > 100000000 ORDER BY size DESC
```

Com linhas marcadas (`m`), só os arquivos delas são marcados; com um filtro ligado, só os das linhas que ele mantém. Um arquivo que está em várias linhas é marcado uma vez. A nota diz quantos foram marcados, quantos já estavam e quantos não estão mais na árvore (apagados ou renomeados depois que a consulta rodou). Um resultado de grupos (`GROUP BY ext`) não tem arquivo nas linhas, e o Ctrl+T diz o que falta.

#### Uma tabela vinda de um arquivo: file()

`file('caminho')` numa consulta é uma tabela guardada num arquivo, para cruzar com a lista: uma planilha com o dono de cada projeto, uma lista de nomes que deveriam existir, uma exportação de outro programa.

```sql
SELECT f.path, o.owner FROM files f JOIN file('owners.csv') o ON o.name = f.name
SELECT o.name FROM file('~/expected.csv') o LEFT JOIN files f ON f.name = o.name WHERE f.name IS NULL
SELECT name FROM files WHERE name NOT IN (SELECT name FROM file('book.xlsx', 2))
```

A primeira acrescenta a cada arquivo o dono que um CSV dá a ele; a segunda, os nomes que o CSV espera e a lista não tem; a terceira, os arquivos que a segunda planilha de um arquivo de planilhas não lista.

| | |
|---|---|
| Formatos | os que o visualizador mostra como [tabela](tables.md): `csv`, `tsv`, `jsonl`, `xlsx`, `ods`, `xls`, `xlsb`, `dbf`, `sqlite`, `parquet`. E um arquivo de somas de verificação, com qualquer nome (`SHA256SUMS`, `name.sha256`, as linhas do `sha256sum` ou do BSD): `hash` em minúsculas, `name` como o arquivo o escreve, `algo`; tudo texto, até 4 MiB dele e 100.000 linhas |
| Caminho | um texto entre aspas, escrito na consulta; relativo à pasta onde a lista começa, ou inteiro (`/data/x.csv`, `~/x.csv`). Sempre um arquivo no disco desta máquina |
| Uma planilha | pelo número, a partir de 1: `file('book.xlsx', 2)`. Sem ele, a primeira |
| Uma tabela de um banco de dados | pelo nome: `file('data.sqlite', 'people')`. Sem ele, a primeira |
| Colunas | os nomes que o arquivo dá. Um nome vazio vira `col3` (pela posição), um repetido `name_2`; um nome com espaços vai entre aspas duplas: `o."Full name"` |
| Valores | uma célula que é número é número, mesmo num CSV: `quota > 9` compara números, e `007` é 7 |
| Limites | 4 arquivos numa consulta, cada um com até 64 MiB de células. Um maior é recusado, não cortado: um cruzamento com metade da tabela daria uma resposta errada |

O arquivo é lido inteiro antes de a consulta começar, pelos leitores do visualizador, e copiado para a memória; ele não é alterado, e o SQLite não o abre. `ATTACH` continua recusado.

Uma consulta só lê. O SQLite trabalha na memória, sobre uma cópia da lista tirada quando a consulta começa, e ele mesmo não abre arquivo nenhum: nada é criado, alterado ou anexado, e `PRAGMA` é recusado. Um comando por vez. Enquanto ela roda, o rodapé mostra a consulta e os segundos, e **Esc** a interrompe. Um resultado maior que 256 MiB é cortado ali, e a nota avisa; uma consulta que precisa de mais de 1 GiB para ordenar ou juntar é recusada.

### Consultas prontas

Para as perguntas que quase todo mundo faz não é preciso escrever SQL: **Alt+V**, depois **Q**, lista as consultas prontas pelo que cada uma responde. **Enter**, ou a tecla ao lado, roda a consulta sobre a lista. **E** põe o SQL dela no prompt do W, para alterar antes de rodar: `LIMIT 20` por `LIMIT 50`, ou `365` dias por `90`.

| | Consulta | O que mostra |
|---|---|---|
| 1 | Space by top folder, with all that is under it | para cada pasta de primeiro nível da lista: tamanho total e número de arquivos, com as subpastas; `.` são os arquivos da própria pasta de partida. Use em Branch ou Showall: numa pasta só existe apenas `.` |
| 2 | Space by extension | para cada extensão: tamanho total, número de arquivos, tamanho médio |
| 3 | The 20 largest files | caminho, tamanho e data |
| 4 | The folders with the most bytes in them | as 20 pastas cujos arquivos próprios (não os das subpastas) somam mais |
| 5 | Large files not changed for over a year | acima de 100 MiB e com mais de 365 dias |
| 6 | How much is kept from each year | arquivos e tamanho total pelo ano da última alteração |
| 7 | Files by range of size | abaixo de 1 KiB, abaixo de 1 MiB, abaixo de 1 GiB, 1 GiB ou mais |
| 8 | What the duplicates waste | para cada grupo de duplicados: cópias, tamanho de cada uma e quanto as cópias a mais ocupam. Rode antes o [Alt+D](duplicates.md): sem ele não há grupos, e a consulta não dá linhas |
| 9 | The same name in more than one folder | nomes que se repetem, e em quantos lugares |
| 0 | Empty files, by folder | quantos arquivos de tamanho 0 cada pasta tem |
| A | What changed in the last 30 days, day by day | arquivos e tamanho total de cada dia |
| B | Names that differ only in upper and lower case | em cada pasta, os nomes que seriam um arquivo só num disco que não distingue `Readme` de `README` (Windows, macOS): quantos, e como cada um está escrito. Só as letras de A a Z são comparadas |
| C | Names that Windows does not take | os arquivos cujo nome tem um caractere que o Windows proíbe (`< > : " \ | ? *` ou um caractere de controle), termina em ponto ou em espaço, ou é um que o Windows guarda para si (`CON`, `PRN`, `AUX`, `NUL`, `COM1` a `COM9`, `LPT1` a `LPT9`, com qualquer extensão), e qual dos três casos |
| D | Paths too long for Windows (260 characters and over) | os caminhos de 260 caracteres ou mais, os mais longos primeiro. O caminho contado é o desta máquina: em outro disco ele começa diferente |

As consultas 3, 5, C e D trazem o caminho de cada arquivo, então **Ctrl+T** no resultado marca esses arquivos: para renomeá-los antes de copiar para outro sistema, por exemplo. As pastas da lista não são olhadas, só os arquivos.

Uma consulta sua entra na mesma lista. Na tabela do resultado dela, **Ctrl+S** pede um título e guarda a consulta com ele; a partir daí **Alt+V**, **Q** a lista depois das prontas, sob `Yours`, com a tecla seguinte (`F`, `G`...; `E` edita). **Enter** a roda e **E** edita o SQL, como nas outras. Para alterar uma consulta guardada, edite-a com **E**, rode, e guarde de novo com **Ctrl+S**: o prompt oferece o título dela, e o mesmo título substitui a consulta antiga. **Del** sobre uma consulta sua a esquece, depois de perguntar.

São guardadas até 20 consultas, com títulos de até 60 caracteres, em `~/.local/state/xylem/history.toml`, ao lado do histórico dos prompts. Uma consulta guardada só pode ler, como qualquer outra.

### De onde vem a ideia

Fazer perguntas a um disco em SQL é uma ideia antiga. No começo dos anos 2000 a Microsoft planejou o WinFS, um armazenamento relacional sobre o NTFS construído com o motor do SQL Server, para a versão do Windows então chamada Longhorn; ele foi tirado dessa versão em 2004 e cancelado em 2006. O interesse do autor pelo assunto vem daí. O Xylem fica com a parte da ideia que não pede um sistema de arquivos novo: os arquivos ficam onde estão, e uma condição SQL escolhe entre os que já foram lidos.

## A caixa de busca (P)

**P** abre uma caixa de busca sobre a tela, e **Ctrl+P** abre sobre os arquivos marcados. Ela localiza arquivos pelas palavras neles contidas, sem uma condição SQL.

Digitar uma condição nela, como `ext = 'exe'`, procura essas palavras dentro
dos arquivos; a caixa avisa e indica o **W**, onde vai uma condição.

À medida que você digita palavras, os arquivos correspondentes aparecem na hora:
- A correspondência é por palavras inteiras, e a última palavra usa busca por prefixo enquanto se digita (`fatura mar` procura `fatura mar*`).
- Quando um ramo possui índice (**Alt+N**), os resultados dos arquivos indexados aparecem imediatamente.
- Se houver arquivos sem índice, a linha de status informa quantos arquivos e bytes não indexados existem. Eles só são lidos mediante confirmação explícita (pressione **Alt+R**, ou **Enter** quando ainda não houver resultados indexados).
- Cada resultado exibe indicador de marcação (`*`), nome do arquivo, diretório, data de modificação e um trecho limpo (~80 caracteres, livre de controles e de overrides bidirecionais) da primeira linha que contém as palavras.
- Teclas na caixa de busca:
  - **↑ / ↓**, **PgUp / PgDn**, **Ctrl+Home / Ctrl+End**: navegam na lista de resultados.
  - **Enter**: vai direto ao arquivo selecionado na janela de arquivos e fecha a caixa de busca.
  - **Ctrl+V**: abre o arquivo no visualizador posicionado diretamente na linha do trecho.
  - **Ctrl+T**: alterna a marcação (tag) do arquivo selecionado diretamente na caixa.
  - **Alt+R**: solicita e inicia a leitura dos arquivos não indexados.
  - **Esc**: cancela a leitura dos arquivos não indexados, ou fecha a caixa de busca.
