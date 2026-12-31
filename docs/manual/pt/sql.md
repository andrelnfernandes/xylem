# Encontrar arquivos: seeK

**K** (seeK) encontra arquivos pelo que o Xylem sabe de cada um (nome, extensão, tamanho, datas, permissões, tipo) e pelo texto dentro deles, e os mostra na lista de arquivos, onde todo comando funciona sobre eles: copiar, mover, excluir, renomear, Batch. **Ctrl+K** olha entre os arquivos marcados. O [filespec](filespec.md) (**F**) continua sendo o filtro rápido por nome, data e tamanho. Para ir a um arquivo ou a uma pasta por pedaços do nome, veja [Busca aproximada](fuzzy.md); para todas as formas de encontrar coisas, [Encontrar arquivos e pastas](finding.md).

## A caixa

**K** abre uma caixa sobre a tela. De cima para baixo, cada linha tem uma função:

| Linha | O que diz |
|---|---|
| Where | os cinco lugares onde procurar, com o da busca marcado, e embaixo a pasta e quantos arquivos ela tem |
| Text | quem responde pelo texto dos arquivos: o índice, os arquivos lidos do disco, ou ninguém, quando a condição não precisa do texto |
| (o meio) | os resultados enquanto você digita; sem nada digitado, exemplos; com Ctrl+F, [o formulário](#o-formulário-ctrlf) |
| a linha | o que se digita, depois de como é lido: `Words ▸`, `SQL ▸` ou `SELECT ▸` |
| ↳ | como a linha é lida, em palavras simples, ou o que há de errado nela |
| as teclas | as mesmas teclas sempre, para o que se digita |

O que se digita é lido de uma de três maneiras:

| Digitado | Lido como | O que encontra |
|---|---|---|
| `fatura marco` | palavras | os arquivos que têm cada palavra no nome, ou no começo de uma palavra do texto |
| `ext = 'pdf' AND size > 1000000` | uma condição SQL | os arquivos que a satisfazem: veja [as colunas](#uma-condição-sql) |
| `SELECT ext, count(*) FROM files GROUP BY ext` | uma consulta inteira | uma tabela, no visualizador: veja [abaixo](#uma-consulta-inteira-select) |

Um texto é uma condição quando tem `=`, `<`, `>`, `!`, um parêntese ou um texto entre aspas, ou quando é feito só de nomes de colunas e palavras do SQL (`NOT tagged`). Qualquer outra coisa são palavras, então `o'brien` e `name` são palavras.

Os resultados aparecem enquanto você digita, com a sua pasta (a partir da pasta onde se procurou), a data e, quando o texto foi lido, a primeira linha onde estão as palavras. **Enter** os mostra na lista de arquivos, na visão do lugar onde se procurou (veja abaixo), com o cursor no resultado escolhido; nada é marcado. **Ctrl+T** na lista então marca todos.

O título da janela de arquivos então começa com `seeK:`, o que foi digitado e onde se procurou (`seeK: invoice · in ~/docs and subfolders (12)`), e uma coluna dá a pasta de cada arquivo. A borda de baixo dela diz o que vem em seguida: **Esc** volta à pasta, sem a busca, com a árvore na pasta do arquivo onde estava o cursor; **K** abre a caixa de novo com a mesma busca, como selecionada: uma letra digitada toma o seu lugar, uma seta a mantém para alterá-la, Backspace a apaga (e **Enter** sem nada digitado mostra de novo toda a lista).

### Onde ele procura

A linha **Where** mostra os cinco lugares lado a lado, com o da busca marcado, e embaixo a pasta e quantos arquivos ela tem. **Tab** vai ao próximo lugar, Shift+Tab ao anterior; numa tela estreita a linha mostra só o lugar da busca e para onde o Tab vai. **F2** escolhe outra pasta numa árvore, como nos índices: a caixa então procura nela e nas subpastas (ou só nela, quando estava em "esta pasta"). Uma pasta fora da árvore da janela precisa ser registrada antes.

| Lugar | Os arquivos olhados | Enter os mostra em |
|---|---|---|
| marcados | os arquivos marcados de tudo o que foi lido (o lugar do **Ctrl+K**) | Showall |
| a lista | os arquivos da lista como a janela os mostra: pasta, Branch ou Showall | a mesma visão |
| esta pasta | os arquivos da pasta, sem as subpastas | a pasta |
| pasta e subpastas | a pasta e todas as subpastas abaixo dela (o lugar do **K**) | Branch |
| o disco todo | todas as pastas do disco em que a pasta está, a partir do topo, lidas ou não | Showall |

A pasta é a que está sob o cursor da árvore, ou o topo do Branch quando a janela mostra um. As subpastas ainda não lidas são lidas do disco quando a caixa olha nelas pela primeira vez, como o **B** as lê. Os arquivos ocultos e o filespec contam como na lista: um arquivo que a lista não mostraria não é olhado.

### O disco todo

O topo é `C:\` no Windows, e nos outros sistemas a pasta onde o sistema de arquivos da pasta está montado (`/`, ou `/home` quando é um disco à parte). A caixa lê todas as pastas dali, em segundo plano, sem registrá-las na árvore, e não entra em outro disco montado dentro dele, nem em pastas ocultas enquanto os arquivos ocultos não são mostrados; não segue nenhum link simbólico. A linha do rodapé conta as pastas e os arquivos lidos, e **Esc** a para, guardando o que foi achado. As pastas que não podem ser lidas (sem permissão) são contadas, e ditas quando nada é achado.

Uma condição sobre o texto, e palavras, leem os arquivos do disco todo: a caixa pergunta antes. **Enter** com os resultados registra só as pastas em que eles estão e os mostra em Showall. Quando algumas estão fora da árvore da janela, ela pergunta antes, e o topo do disco passa a ser a árvore da janela, como faz o **L** com um caminho fora da árvore: o que foi lido é descartado, as marcas inclusive.

O disco todo vale só para as pastas desta máquina: não em outra máquina, dentro de um arquivo compactado nem em montagem de nuvem.

Com um [catálogo do disco](#um-catálogo-do-disco) feito com Alt+N na caixa, a caixa procura primeiro no catálogo, e seus resultados vêm em segundos; depois ela percorre o disco como acima e atualiza a resposta. A linha do rodapé diz qual das duas coisas ela está fazendo.

### Palavras

Cada palavra deve estar no nome do arquivo, em qualquer ponto dele, ou no começo de uma palavra do texto: `fatura` encontra `Fatura-03.pdf` e um arquivo que diz `faturas`, mas não um que diz só `refatura`. Maiúsculas e acentos não contam: `acao` encontra `Ação`. Todas as palavras devem ser encontradas, cada uma no nome ou no texto, em qualquer ordem.

### Leitura dos arquivos

A caixa lê o texto dos arquivos quando o que foi digitado precisa disso, por conta própria, quando a digitação para: a linha **Text** mostra quantos arquivos ela já leu, e **Esc** a interrompe, mantendo o que foi encontrado. **Enter** durante a leitura mostra os resultados na lista quando ela termina. Só são lidos os arquivos que o resto da condição deixa em aberto: com `ext = 'md' AND content LIKE '%x%'`, apenas os arquivos `.md`. Um ramo com [índice](#um-índice) responde pelas palavras sem ler.

A linha **Text** diz quem responde, com uma marca na frente:

| Marca | |
|---|---|
| ● | o índice respondeu por todos os arquivos, ou nada precisou ser lido |
| ◐ | o índice respondeu por alguns arquivos; os outros foram lidos, e a linha diz onde está a maioria deles (`most in target/`, uma pasta que o índice deixa de fora) |
| ○ | nenhum índice aqui: todos os arquivos foram lidos; **Alt+W** indexa a pasta |
| ◷ | o índice está sendo consultado; a digitação continua |
| ■ | a leitura foi interrompida com Esc; Enter lê o resto |

Sem nada digitado, ela diz qual índice responderia pelas palavras, ou que não há nenhum e Alt+W cria um; para uma condição que não precisa do texto, que nomes, datas e tamanhos respondem na hora.

Ela pergunta antes, na mesma linha (`Enter reads the text of 1,234 files (2.3 GiB); Esc does not`) quando os arquivos a ler somam mais de 2 GiB, em outra máquina, onde são baixados por SSH, e no disco todo. A digitação continua enquanto ela pergunta. Em montagem de nuvem o texto não é lido: cada arquivo precisaria ser baixado.

Alguns arquivos não são lidos: arquivos binários (um byte zero nos primeiros 8 KiB, a menos que o arquivo seja texto UTF-16), links simbólicos (não são seguidos), arquivos acima de 256 MiB e os que não puderam ser lidos. Um arquivo não lido nunca é resultado, nem de `NOT`.

### Quando nada é encontrado

A caixa continua aberta e diz o que pode ter deixado os arquivos de fora:

- qual parte de uma condição nenhum arquivo satisfaz (`No file here meets: ext = 'exe'`) e, para uma sobre `ext`, as extensões que existem, as mais comuns primeiro;
- quantos arquivos não foram lidos, e por quê (binário, acima de 256 MiB, links, ilegíveis);
- para palavras, como elas são procuradas;
- os arquivos ocultos e os que o filespec deixa fora da lista;
- que a busca foi só nesta pasta, na lista ou entre os marcados, quando **Tab** olharia em mais lugares;
- uma condição que ela não consegue ler, com o que está errado, ou as colunas que existem.

### Teclas na caixa

| Tecla | |
|---|---|
| Enter | mostra os resultados na lista; sem nada digitado, toda a lista de novo; um `SELECT` abre a sua tabela |
| Tab, Shift+Tab | o próximo lugar onde procurar, ou o anterior |
| F2 | outra pasta onde procurar, escolhida numa árvore |
| Ctrl+F | [o formulário](#o-formulário-ctrlf), que escreve a condição; Ctrl+F de novo volta à linha |
| ↑ ↓ PgUp PgDn, Ctrl+Home, Ctrl+End | movem entre os resultados |
| ↑ no primeiro resultado | as buscas de antes, numa lista: ↑ ↓ escolhem, digitar filtra, Enter põe uma na linha, Del a esquece, Esc fecha a lista |
| Ctrl+V | abre o resultado no visualizador, na linha encontrada |
| Ctrl+T | marca ou desmarca o resultado |
| Alt+N | os [índices](#um-índice): criá-los, atualizá-los ou apagá-los |
| Alt+W | indexa as palavras da pasta, na tela dos índices; Esc volta à caixa |
| Esc | interrompe a leitura; fora isso, fecha a caixa |
| F1 | esta página |

### O formulário (Ctrl+F)

**Ctrl+F** na caixa mostra um formulário no meio dela, um campo por linha, com o que cada um aceita ao lado. O que se preenche vira na hora a linha da caixa, então a caixa busca como faz com a digitação, e a linha, inteira, mostra a condição escrita: o formulário é também um jeito de aprender como cada coisa se diz em SQL.

| Campo | Aceita | Escreve |
|---|---|---|
| Words | palavras, como digitadas na caixa | `(name ILIKE '%invoice%' OR words('invoice*'))` para cada palavra |
| Name has | uma parte do nome, ou um padrão com `*` e `?` | `name ILIKE '%report%'`, `name ILIKE 'report%.pdf'` |
| Text has | palavras do texto, cada uma pelo começo | `words('contract* 2026*')` |
| Type | extensões, com ou sem o ponto | `ext = 'pdf'`, `ext IN ('pdf', 'docx')` |
| Size | um tamanho, depois de `>`, `<`, `>=`, `<=` (`>=` quando não há nenhum), ou um intervalo `1M..5M`; k, M, G e T contam por 1024 | `size > 1048576`, `(size >= 1048576 AND size <= 5242880)` |
| Modified | `today`, `yesterday`, `week`, `month`, `year`, um número de dias, um ano, um mês ou um dia (`2026`, `2026-03`, `2026-03-31`: esse período), depois de `>=` ou `<` (desde, antes de), ou um intervalo `2026-01-01..2026-03-31` | `age_days <= 7`, `(modified >= '2026-03-01' AND modified < '2026-04-01')` |
| More (SQL) | qualquer condição, como na caixa | ela mesma, entre parênteses quando tem um OR |

Com só Words preenchido, a linha são essas palavras, lidas como palavras. **↑ ↓** movem entre os campos; **Enter** mostra os resultados na lista; **Tab** continua mudando o lugar; **Esc** ou **Ctrl+F** volta à linha, com o que o formulário escreveu. Um campo que não pode ser lido (um tamanho `big`) é apontado em vermelho, e a linha mantém o que tinha.

O formulário abre com o que está digitado: palavras vão para Words, e cada parte de uma condição que o formulário poderia ter escrito volta ao seu campo; qualquer outra parte vai para More, então nada se perde. Uma consulta inteira (`SELECT`) não tem formulário.

## Uma condição SQL

Uma condição é escrita como o `WHERE` de uma consulta SQL. Algumas para alterar:

```sql
ext = 'jpg' AND size > 10000000
ext IN ('md', 'txt') AND age_days < 7
name LIKE 'relatorio%' AND depth >= 2
ext IN ('md', 'txt') AND content LIKE '%fatura%'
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
| `created` | a data de criação do arquivo, escrita como `modified`: `created >= '2026-12-01'`. `NULL` onde o sistema de arquivos não a guarda, em outra máquina e dentro de um arquivo compactado |
| `age_days` | dias desde essa alteração (`age_days < 7`: a última semana) |
| `mode` | as permissões como são escritas: `mode = 644` |
| `kind` | `file`, `link` ou `other` |
| `tagged` | se o arquivo está marcado: `NOT tagged` |
| `owner`, `group_name` | o usuário e o grupo donos do arquivo, como o `ls -l` mostra: `owner <> 'root'`. No Windows, o dono e o grupo primário do descritor de segurança do arquivo (`Administrators`), ou o SID de uma conta apagada depois (`S-1-5-21-…-1001`). Em outra máquina, os números que o SFTP envia (`1000`); `NULL` dentro de um arquivo compactado. O grupo é `group_name` porque `group` é uma palavra do SQL |
| `git` | o status do Git em duas letras (`' M'`, `'M '`, `'??'`, `'  '` se limpo); `NULL` fora de repositório ou com Git desligado |
| `type` | o tipo do arquivo, como no Alt+F (`'PNG image, 800 x 600'`, `'Rust source'`, `'empty'`); lido só quando a condição precisa |
| `dup` | número do grupo de duplicados (1, 2...), se o Alt+D já calculou; `NULL` se não for duplicado |
| `content` | o texto dentro do arquivo, só com `LIKE` ou `ILIKE`: veja [abaixo](#o-texto-de-dentro-content) |
| `title`, `author`, `pages` | o que um documento diz de si: veja [O que os arquivos dizem de si](#o-que-os-arquivos-dizem-de-si) |
| `width`, `height`, `camera`, `taken` | o tamanho de uma imagem, e a câmera e a data no EXIF de uma foto |
| `artist`, `album`, `year`, `duration` | as tags de uma música, e a duração dela em segundos |

Os operadores são os do [filtro de tabelas](tables.md#o-filtro-sql): `=`, `<>`, `<`, `<=`, `>`, `>=`, `LIKE`, `ILIKE`, `REGEXP`, `IN`, `IS NULL`, `AND`, `OR`, `NOT` e parênteses. Números são escritos inteiros (`10000000`, não `10e6`). Um nome de coluna inexistente é recusado mostrando a lista das colunas válidas.

### O texto de dentro: content

`content LIKE '%fatura%'` é verdadeiro para um arquivo que tenha `fatura` no texto, em qualquer caso: `ILIKE` e `LIKE` são iguais aqui. O `%` das pontas pode ser omitido, já que ela sempre procura um pedaço do texto; um `%` dentro vale por qualquer trecho na mesma linha (`content LIKE 'erro%disco'`), e `_` é um caractere comum. `content NOT LIKE '%rascunho%'` pega os arquivos que não o têm.

```sql
ext IN ('md', 'txt') AND content LIKE '%fatura%'
content LIKE '%TODO%' AND content NOT LIKE '%DONE%'
```

Cada texto é procurado em UTF-8, UTF-16 e Windows-1252 de uma vez, como o **Ctrl+S** o procura ([Buscar nos arquivos marcados](search.md)). Um arquivo UTF-16, como um `.txt` salvo pelo Bloco de Notas, é lido como texto e não fica de fora como binário: ele é reconhecido pela marca de ordem de bytes ou, sem ela, pelos bytes zero que o texto latino em UTF-16 tem de um lado de cada par. `words` e o índice também acham as palavras dele. `content` aceita só `LIKE` e `ILIKE`, e um texto entre aspas.

As funções das versões anteriores continuam valendo: `contains('fatura')` é `content LIKE '%fatura%'`, e `words('fatura marco')` é verdadeiro para um arquivo que tenha todas essas palavras, inteiras, em qualquer ordem (`words('fatur*')` pega as palavras que começam por isso).

### O que os arquivos dizem de si

Alguns arquivos trazem fatos sobre si mesmos, e estas colunas os leem:

```sql
author LIKE '%Machado%' AND ext IN ('epub', 'pdf')
camera LIKE 'Canon%' AND taken >= '2024-01-01'
width >= 3000 AND height >= 2000
artist = 'Tom Jobim' AND duration > 300
```

| Coluna | Lida de |
|---|---|
| `title`, `author` | PDF (o dicionário Info), Word, PowerPoint, Excel e OpenDocument (`core.xml`, `meta.xml`), EPUB (o OPF), MOBI e AZW, FB2, e quadrinhos com um `ComicInfo.xml` (o título, ou a série e o número; o roteirista). `title` é também a tag de título de uma música ou de um vídeo |
| `pages` | PDF, Word e Writer (as páginas que o programa que salvou contou), PowerPoint e Impress (os slides), quadrinhos |
| `width`, `height` | PNG, JPEG, GIF, WebP e BMP, pelo cabeçalho; vídeos MP4 e MOV |
| `camera` | a marca e o modelo no EXIF de um JPEG, TIFF, PNG, WebP ou de um arquivo raw baseado em TIFF (`.dng`, `.nef`, `.cr2`...): `Canon EOS 80D` |
| `taken` | a data em que a foto foi tirada (`DateTimeOriginal`), escrita como `modified`: `taken >= '2024-06-01'` |
| `artist`, `album`, `year` | as tags de MP3 (ID3), FLAC, Ogg Vorbis e Opus, e M4A |
| `duration` | a duração desses, e dos vídeos MP4 e MOV, em segundos: `duration > 600` |

O leitor é escolhido pela extensão, então uma coluna não custa nada num arquivo de outro tipo, e é `NULL` nele. Cada um lê só o que precisa (o cabeçalho de uma imagem, as partes de metadados de um documento, as tags de uma música), com limites de bytes e de tempo, e só quando a condição chega à coluna: com `ext = 'pdf' AND author = 'x'`, só os PDFs são abertos. Um PDF é aberto pelo mesmo processo isolado que o visualizador usa. Eles são lidos só no disco desta máquina: `NULL` em outra máquina e dentro de um arquivo compactado. Um quadrinho em RAR fica de fora, pois lê-lo exige o programa externo.

### Um índice

**Alt+W** na caixa do seeK indexa as palavras da pasta onde ela procura, nesta tela, e Esc volta à caixa, que então responde pelo índice. **Alt+N** na caixa do seeK abre os **índices**: uma linha para cada índice de palavras e cada catálogo de disco que existe, com o seu tamanho ou a sua contagem de arquivos e a sua data. Esc volta à caixa como ela estava, e busca de novo.

| Tecla | |
|---|---|
| W | indexa as palavras da pasta em que a caixa começou (esta seção) |
| F | faz o [catálogo do disco](#um-catálogo-do-disco) em que essa pasta está |
| F2 | escolhe outra pasta numa árvore, e indexa as palavras dela |
| Enter, U | atualiza o índice da linha: para palavras, só os arquivos que mudaram; um catálogo é feito de novo |
| Del, D | apaga o índice da linha, depois de perguntar |
| Esc | interrompe o que está sendo feito; fora isso, volta à caixa |

O rodapé escreve a pasta sobre a qual W age e o disco sobre o qual F age, antes que uma das duas teclas seja apertada. Desde a 0.12.0, Alt+N na árvore e na janela de arquivos só diz que os índices estão no seeK.

As palavras, e `words()`, podem ser respondidas por um **índice** do ramo, e então nada é lido. O índice percorre o ramo no disco uma vez, lido ou não, em segundo plano, podendo parar com **Esc** e mantendo o que já foi feito: pastas ocultas também, sem seguir links simbólicos, sem entrar em outro sistema de arquivos montado dentro dele, nem no próprio cache do Xylem. Indexar novamente lê apenas os arquivos que mudaram e remove os que saíram.

|  | Sem índice | Com índice |
|---|---|---|
| Resposta | cada arquivo é lido quando o seeK roda | imediata |
| Custo | tempo a cada condição | tempo ao indexar, e [espaço no cache](#o-espaço-que-um-índice-ocupa) |
| Procura | palavras, e pedaços de texto (`content LIKE`) | palavras e começos de palavras |
| Arquivo alterado depois | o conteúdo atual | lido novamente, como sem índice |
| Onde | qualquer lugar lido (*logged*) | apenas nos ramos indexados com Alt+N |

A caixa lê por conta própria só os arquivos que o índice não responde. O índice é consultado em segundo plano, e a digitação continua enquanto isso: num índice do disco inteiro a primeira busca leva alguns segundos, as seguintes menos, e só contam os arquivos sob a pasta pesquisada. O índice nunca torna uma condição errada: um arquivo alterado após ter sido indexado (outro tamanho ou data) é lido novamente. Um índice ilegível é informado na caixa.

O que fica fora do índice: arquivos binários, arquivos acima de 64 MiB (o seeK os lê), links simbólicos, e estas pastas e arquivos, que são grandes e mudam o tempo todo ou guardam segredos: `.git`, `target`, `node_modules`, `.ssh`, `.gnupg`, `.env`, `*.key`, `*.pem`, `id_rsa`, `id_ed25519`. A lista de padrões ignorados pode ser configurada com `index_ignore` no `config.toml` ou na tela de configuração (F12, página 4, E). Remover os padrões de segredos copia senhas e chaves privadas para o índice. Arquivos em máquina remota, dentro de arquivo compactado ou em montagem de nuvem não são indexados.

O índice é uma cópia das palavras dos arquivos, mantida no cache do Xylem (`~/.cache/xylem/index`, em uma pasta que só o seu usuário pode ler; `%LOCALAPPDATA%\xylem\cache\index` no Windows) até que você o apague nos índices ou exclua essa pasta. Um índice ilegível (corrompido ou de outra versão do Xylem) é informado na caixa, seus arquivos são lidos no lugar dele, e Enter na sua linha nos índices o reconstrói.

### O espaço que um índice ocupa

Um índice guarda as palavras dos arquivos de texto do ramo: arquivos binários (os PDF e os do Office entre eles) são só marcados como binários, e não ocupam quase nada. O tamanho dele segue a quantidade de texto, não o tamanho do ramo. Medido no Linux, com o `index_ignore` padrão:

| Ramo | Arquivos | Índice | Feito em | Feito de novo, nada mudou |
|---|---|---|---|---|
| o código-fonte do Xylem (148 MB, dos quais cerca de 9,3 MB de texto) | 19.810, dos quais 3.505 de texto | 3,9 MB | 1,1 s | 0,3 s |
| um diretório pessoal | 949.174, dos quais 447.112 de texto | cerca de 1 GB | 6 min 21 s | 12 s (27 arquivos tinham mudado) |

Nesses dois, o índice ocupou cerca de 40% do texto indexado, ou cerca de 2,4 KB por arquivo de texto. Um ramo de código, notas ou logs fica com um índice grande; um de fotos, vídeos e arquivos compactados, com um pequeno. Os índices (Alt+N) mostram o tamanho de cada um, e Del apaga um: veja [como](howto-seek-space.md).

### Um catálogo do disco

O seeK no [disco todo](#o-disco-todo) percorre todas as pastas do disco a cada busca, o que leva mais ou menos o tempo de um `find /`. Um **catálogo** guarda o que essa varredura lê, para que as buscas seguintes respondam primeiro a partir dele. **F** nos índices (Alt+N na caixa) o faz: percorre o disco a partir do topo como o seeK faz, pastas ocultas inclusive, e guarda o nome, o tamanho, as datas, o modo, o dono e o grupo de cada arquivo. O rodapé conta as pastas e os arquivos, e **Esc** o para, mantendo o catálogo de antes.

Com um catálogo, o seeK no disco todo trabalha em duas partes:

1. Ele avalia os arquivos do catálogo e mostra o que eles encontram. Um arquivo encontrado ali é conferido no disco antes (ainda existe, mesmo tamanho e data); um apagado ou alterado desde então não é mostrado.
2. Ele percorre o disco, como sem catálogo, e avalia só os arquivos que o catálogo não tinha como estão agora: novos, alterados ou com outro modo. Um arquivo achado no catálogo que a varredura não vê mais sai dos resultados quando a varredura termina.

Quando a varredura termina, a resposta é a mesma que sem catálogo. Uma condição sobre `owner`, `group_name` ou `created` avalia de novo todos os arquivos na varredura, pois uma troca de dono não muda o tamanho nem a data. O texto dos arquivos (`content`, palavras) é lido uma vez, na primeira parte, para os arquivos que o catálogo tinha.

**Enter** espera a varredura, como sem catálogo. **Esc** durante a varredura a para e mantém o que foi achado; Enter então mostra isso.

|  | Sem catálogo | Com catálogo |
|---|---|---|
| Primeiros resultados | à medida que a varredura os acha | em segundos |
| Resposta inteira | quando a varredura termina | quando a varredura termina, um pouco depois |
| Custo | a varredura, a cada busca | o catálogo: uma varredura e cerca de 60 bytes por arquivo no cache |
| Mantido atualizado | (nada é guardado) | por você, com Enter nos índices; o seeK confere o disco de todo modo |

Medido num disco Linux de 1,8 milhão de arquivos: o catálogo levou cerca de 20 segundos para ser feito e ocupou 110 MB, e o seeK avaliou todos os seus arquivos em menos de 3 segundos.

As colunas de metadados (`title`, `camera`, `artist`...) não estão no catálogo: são lidas dos arquivos quando uma condição as usa. O catálogo é uma lista dos nomes de todos os arquivos do disco, mantida no cache do Xylem (`~/.cache/xylem/catalog`, em uma pasta que só o seu usuário pode ler; `%LOCALAPPDATA%\xylem\cache\catalog` no Windows) até que você o apague nos índices ou exclua essa pasta. Um catálogo ilegível (corrompido ou de outra versão do Xylem) é informado na caixa, e o disco é percorrido como sem catálogo.

### Uma consulta inteira: SELECT

Quando o que se digita no **K** começa com `SELECT` (ou `WITH`), é uma consulta inteira e não uma condição: a lista fica como está, e a resposta abre como uma [tabela](tables.md) no viewer. A tabela `files`, com as colunas acima, tem os arquivos do lugar escolhido com o Tab:

| Lugar | A tabela `files` |
|---|---|
| marcados | os arquivos marcados da lista |
| a lista | os arquivos da lista, como a janela de arquivos os mostra |
| esta pasta | os arquivos da pasta em que o seeK começou, lidos do disco |
| pasta e subpastas | essa pasta e todas as pastas abaixo dela, lidas do disco |
| o disco todo | todas as pastas a partir do topo do disco, lidas do disco |

Os três últimos são lidos quando o **Enter** executa a consulta, como o seeK lê [o disco todo](#o-disco-todo): sem seguir nenhum link simbólico, sem entrar em outro disco montado dentro dele, e sem os arquivos e pastas ocultos enquanto eles não são mostrados. A árvore não muda, e nenhuma pasta é registrada. O rodapé conta as pastas e os arquivos lidos, depois os segundos da consulta; **Esc** para qualquer um dos dois. O catálogo do disco não é usado: uma consulta precisa de uma resposta só, e a varredura a dá. Uma consulta lê até 5.000.000 de arquivos (cada um ocupa cerca de 130 bytes de memória enquanto ela roda); com mais, ela avisa. Em outra máquina, dentro de um arquivo compactado e numa montagem de nuvem, uma consulta roda só na lista ou nos marcados dela. As colunas `git` e `dup` ficam vazias para os arquivos lidos do disco. Medido num disco Linux de 1,8 milhão de arquivos: `SELECT ext, count(*) FROM files GROUP BY ext` no disco todo levou cerca de meio minuto.

**Esc** na tabela devolve a caixa com a consulta e o lugar, para corrigi-la; uma consulta com erro, ou sem nenhuma linha, também devolve.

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
| `contains()`, `words()` | uma condição por si (`content LIKE`); lido pela caixa; um arquivo deixado de fora não é resultado | um valor, em qualquer lugar da consulta: 1, 0, ou `NULL` para um arquivo deixado de fora; lê sem perguntar, exceto em outra máquina (veja abaixo) |
| `lines()`, `sha256()` | | o número de linhas de um arquivo de texto e o SHA-256 de qualquer arquivo: veja abaixo. Cada uma lê o seu arquivo inteiro |
| `type` | lido quando a condição precisa dele | igual: cada arquivo só é aberto se a consulta usa a coluna. Fora do disco desta máquina (dentro de um arquivo compactado, em outra máquina, numa montagem de nuvem) nenhum arquivo é aberto, e o tipo é o que o nome diz sozinho |
| `owner`, `group_name`, `created`, e as de [o que os arquivos dizem de si](#o-que-os-arquivos-dizem-de-si) | igual, perguntados ao disco só quando a condição os usa | igual, perguntados só se a consulta os usa: `GROUP BY owner`, `GROUP BY camera`. `NULL` fora do disco desta máquina |
| `tagged` | `NOT tagged` | igual; mostrado como 1 ou 0 |
| `top` | | a pasta de cima: o nome da pasta logo abaixo de onde a lista começa (a pasta, o ramo do Branch, ou a raiz da árvore em Showall) sob a qual o arquivo está, em qualquer profundidade; `.` para um arquivo da própria pasta de partida. `GROUP BY top` soma cada pasta de primeiro nível com todas as subpastas |

[`contains('text')`](#o-texto-de-dentro-content) e [`words('a b')`](#o-texto-de-dentro-content) olham dentro dos arquivos como numa condição, e podem ir em qualquer lugar de uma consulta:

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

Um arquivo de somas de verificação é uma tabela para [`file()`](#uma-consulta-inteira-select), com as colunas `hash`, `name` e `algo`, de modo que uma pasta inteira é conferida contra ele numa consulta só:

```sql
SELECT s.name, CASE WHEN f.name IS NULL THEN 'missing' WHEN sha256(f.file_id) = s.hash THEN 'equal' ELSE 'different' END AS state
FROM file('SHA256SUMS') s LEFT JOIN files f ON f.name = s.name
```

`sha256()` é o único hash que uma consulta calcula, então isto serve a um arquivo de SHA-256. Para conferir um arquivo contra qualquer um dos hashes, há o [`H`](files.md#conferir-um-hash).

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

Para as perguntas que quase todo mundo faz não é preciso escrever SQL: **Alt+V**, depois **Q**, lista as consultas prontas pelo que cada uma responde. **Enter**, ou a tecla ao lado, roda a consulta sobre a lista. **E** põe o SQL dela na caixa do seeK, para alterar antes de rodar: `LIMIT 20` por `LIMIT 50`, ou `365` dias por `90`.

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

Fazer perguntas a um disco em SQL é uma ideia antiga. No começo dos anos 2000 a Microsoft planejou o WinFS, um armazenamento relacional sobre o NTFS construído com o motor do SQL Server, para a versão do Windows então chamada Longhorn; ele foi tirado dessa versão em 2004 e cancelado em 2006. O interesse do autor pelo assunto vem daí. O Xylem fica com a parte da ideia que não pede um sistema de arquivos novo: os arquivos ficam onde estão, e uma condição SQL escolhe entre eles.
