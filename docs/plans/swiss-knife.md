# Plano: o canivete — coisas baratas que ainda faltam

Origem: conversa de 2026-12-19. O autor disse que o Xylem deve ser uma espécie de
canivete suíço para arquivos, e pediu ideias baratas de implementar em que ainda não se
tinha pensado. Saíram catorze, cada uma apoiada em algo que o Xylem já tem.

**Estado:** as catorze estão registradas aqui a pedido do autor. As três primeiras foram
aprovadas na mesma conversa ("vamos começar com 1, 2 e 3") e estão feitas; ver
"Implementação". A 8, a 13 e a 14 foram aprovadas em seguida ("podemos fazer 8, 13 e
14?") e estão feitas; ver "8, 13 e 14". A 9 veio depois ("vamos fazer a 9, a conferência
de hash") e está feita; ver "9". As outras sete não estão aprovadas nem
especificadas: cada uma pede o seu desenho e o seu modelo de ameaça antes de qualquer
código.

## As ideias

### Em cima das consultas

1. **`lines()` numa consulta.** As linhas de cada arquivo de texto, lidas pelo mesmo
   caminho de `contains()`. `SELECT ext, sum(lines()) FROM files GROUP BY ext` é um
   contador de linhas de código. **Feita.**
2. **`sha256()` numa consulta.** O SHA-256 de cada arquivo. Acha um arquivo pelo hash
   publicado, e os de mesmo conteúdo com `GROUP BY`. **Feita.**
3. **Consultas prontas de portabilidade.** Nomes que só diferem em maiúsculas e
   minúsculas, nomes que o Windows não aceita, caminhos longos demais para o Windows.
   **Feita.**
4. **Linha do tempo.** Uma consulta pronta com os arquivos por mês da última mudança.
   Já existe por ano (consulta 6) e por dia nos últimos 30 dias (consulta A); falta o
   mês. Custo: um texto de consulta. Limite: o menu tem 34 teclas, e com 14 prontas e 20
   guardadas não sobra nenhuma; entrar mais uma pede tirar uma, baixar o teto das
   guardadas, ou um menu de duas páginas.

### Em cima do visualizador

5. **Modo `strings`.** Um modo a mais no ciclo do `H`: só as sequências de texto de um
   arquivo binário, cada uma com o seu deslocamento. A decidir: o tamanho mínimo (4,
   como o `strings`), UTF-16 também, e como a busca e o `g` andam nele. **Feita.**
6. **Inspetor de dados no hex.** Os bytes sob o cursor lidos como inteiro de 16, 32 e 64
   bits nas duas ordens, ponto flutuante e data Unix. A decidir: onde aparece (uma
   linha do rodapé ou um painel).
7. **A contagem do texto.** Linhas, palavras, caracteres e a linha mais longa, no
   relatório `I` de um arquivo de texto. Para um arquivo lido em janela, a contagem
   corre em segundo plano.
8. **`.torrent` e atalhos.** O `.torrent` (bencode) como relatório: nome, arquivos e
   tamanhos, rastreadores; `.url`, `.desktop` e `.webloc` mostrando para onde apontam.
   São parsers novos diante de arquivo hostil: limites de profundidade, de tamanho e de
   número de itens, e nada do que eles dizem é aberto ou executado. **O `.torrent` está
   feito; os atalhos ficaram de fora**, ver abaixo.

### Em cima dos comandos de arquivo

9. **Conferir um hash colado.** Uma tecla calcula o SHA-256 do arquivo sob o cursor e
   compara com o que está na área de transferência. A decidir: a tecla, outros hashes
   (o tamanho do texto colado diz qual), e o que fazer com um arquivo grande (em
   segundo plano, com `Esc`). Da conversa de 2026-12-19: a comparação pode ser contra um
   valor colado ou contra um hash baixado. Para o colado, um prompt onde se cola (o
   colar do terminal funciona por SSH e no tmux; o Xylem hoje só escreve na área de
   transferência, e ler por OSC 52 costuma vir desligado). Para o baixado, um
   `nome.sha256` ao lado ou um `SHA256SUMS` na pasta: procura-se a linha do arquivo, e
   só o hash é lido dela. Esse leitor é o que falta a `file('SHA256SUMS')`. **Feita.**
10. **Nomes com normalização Unicode diferente.** O mesmo nome em NFC e em NFD (macOS e
    Linux) parece igual e não é. Achar, e corrigir renomeando. A decidir: se é uma
    coluna de `W`, uma consulta pronta ou um comando; pede uma tabela de normalização
    (um crate a mais, a conferir).
11. **Converter fim de linha e codificação.** O visualizador já sabe os dois; falta
    gravar uma cópia em LF ou CRLF, ou em UTF-8. Nunca sobre o original: nome novo, e
    arquivo temporário até o fim.
12. **Dividir e juntar arquivos.** Partes de tamanho fixo e a volta, com o hash do todo
    para conferir. Grava vários arquivos: a mesma disciplina de `F5` (temporário, nada
    sobrescrito, `Esc`).
13. **Atributos estendidos no painel de informações.** Os `user.*` do arquivo, com a
    marca de quarentena do macOS e a origem de um download. São texto de fora: mostrados
    como qualquer texto hostil, com teto de tamanho e de quantidade. **Feita.**
14. **Variantes de copiar o caminho.** Relativo, entre aspas para o shell, como
    `file://`, e como `host:caminho` num painel de SSH. **Feita**, com Alt+Y.

## 1, 2 e 3: o que foi decidido

### `lines()` e `sha256()`

- **Sem nada entre os parênteses.** A consulta recebe a linha antes de o SQLite a ver:
  `lines()` vira `lines(file_id)`, como `contains('x')` vira `contains(file_id, 'x')`.
  Com `files` duas vezes na consulta, diz-se qual: `lines(a.file_id)`.
- **`lines()` conta como o `wc -l`, mais um** para uma última linha sem fim de linha.
  Um arquivo vazio tem 0. Deixa de fora o que `contains()` deixa (binário, link
  simbólico, acima de 256 MiB, o que não pôde ser lido): `NULL`, que `sum()` ignora.
- **`sha256()` lê qualquer arquivo**, texto ou não, de qualquer tamanho: um hash de uma
  imagem de disco de 4 GiB é o uso comum. `NULL` só para o link simbólico e para o que
  não pôde ser lido. O resultado é o texto de 64 dígitos em minúsculas que o
  `sha256sum` escreve.
- **Cada arquivo é lido uma vez** por função, quantas vezes a consulta a nomear; o que
  se guarda é o número de linhas ou os 32 bytes do hash, por linha da lista.
- **Onde a lista está:** disco, dentro de um arquivo compactado, outra máquina por SSH,
  como `contains()`. Em montagem de nuvem, recusadas, com a mesma frase.

### Modelo de ameaça

Nada novo é interpretado: os dois só contam bytes ou os somam num hash. O que vale é o
que já valia para `contains()`:

- só um arquivo da lista é aberto, pelo número da sua linha, nunca por um caminho que a
  consulta escreve;
- só arquivo comum: link simbólico, dispositivo e FIFO ficam de fora;
- a leitura é em pedaços, e o `Esc` e o prazo são olhados a cada pedaço;
- em outra máquina a consulta pergunta antes, porque cada arquivo lido é baixado: a
  pergunta que já existe passou a valer também para as duas funções;
- `sha256()` não tem o teto de 256 MiB, de propósito. O custo é tempo, não memória (o
  arquivo passa em pedaços), e o `Esc` para.

### As consultas prontas

| Tecla | Título | Como |
|---|---|---|
| B | Names that differ only in upper and lower case | `GROUP BY dir, lower(name)` com mais de um nome |
| C | Names that Windows does not take | `REGEXP` para os caracteres proibidos, o ponto ou espaço no fim, e os nomes reservados |
| D | Paths too long for Windows (260 characters and over) | `length(path) >= 260` |

C e D dão `path`, então `Ctrl+T` marca os arquivos para renomear.

## Implementação (2026-12-19)

Branch `query-functions`, a partir do `main` depois dos PRs 195 e 196.

- **`src/model/query.rs`**: `read_whole`, que entrega um arquivo em pedaços até o fim,
  deixa de fora o binário se pedido, e para quando mandam.
- **`src/viewer/list_query.rs`**: `READERS` (as quatro funções que leem); `with_file_ids`
  e `reads_contents` passam a conhecer as duas novas; `Contents::whole`, `lines` e
  `sha256`, com o que já foi lido guardado por linha; as duas funções em
  `add_contents`; três entradas em `READY`.
- **`src/app/tests.rs`**: o menu tem 14 prontas, e a primeira guardada fica na tecla
  `F` (o `E` edita).
- **Manual em inglês** (`docs/manual/sql.md`) e **BACKLOG**. As traduções ficam para o
  fim, com o OK do autor.

### Conferido no programa

- Em Branch sobre `src` (172 arquivos): `sum(lines())` por `top` deu `viewer` 68.742,
  `.` 57.886, `app` 24.663, `model` 5.472, `search` 1.002, iguais ao `wc -l` de cada
  pasta.
- `sha256()` de três arquivos: os dígitos que a tabela mostra são os do `sha256sum`. A
  coluna corta o texto na largura da tela; o fim de cada hash foi conferido nos testes,
  não na tela.
- As consultas B e C numa pasta com `Readme.md` e `README.MD`, `a:b.txt`, `dot.`, `NUL`
  e `con.tar.gz`: uma linha em B, as quatro em C, cada uma com o seu motivo, e
  `console.txt` de fora.
- A consulta D só nos testes (um caminho de 260 caracteres).
- Não conferido no programa: dentro de um arquivo compactado e por SSH (o caminho de
  leitura é o de `contains()`, que tem os seus testes), e `Esc` no meio de um arquivo
  grande.

### O que ficou de fora

- **O título da coluna mostra a linha que a consulta recebeu:** `sha256(file_id)` para
  `sha256()`. Já era assim com `contains()`. Um `AS` resolve; arrumar pede dar nome às
  colunas a partir do texto original.
- **`file('SHA256SUMS')` é recusado:** não é uma das tabelas que `file()` lê. Com o
  arquivo transformado em CSV, a junção pelo hash funciona. Ensinar `file()` a ler
  arquivos de checksum é o resto da ideia de "arquivos de checksum como tabela".
- **Maiúsculas e minúsculas só de A a Z:** o `lower()` é o do SQLite. `É` e `é` não
  contam como o mesmo nome. E só os arquivos são olhados, não as pastas.
- **O caminho contado em D é o desta máquina.** Noutro disco ele começa diferente; a
  consulta não sabe para onde os arquivos vão.
- **Não medido:** `sha256()` e `lines()` sobre uma árvore grande, e a memória do que se
  guarda por linha (40 bytes por arquivo com hash) com milhões de arquivos.

## 8, 13 e 14: o que foi decidido e feito (2026-12-19)

Branch `file-knife`, em cima de `query-functions`.

### 14: Alt+Y, as formas do caminho

- **A tecla é Alt+Y.** Era de Duplicates até a 0.7 e estava livre; `Y` copia o caminho
  inteiro e Ctrl+Y os dos marcados, como antes. No menu ALT a palavra é `Yank`.
- **Um menu, não uma opção.** Cada linha mostra o que copiaria para o arquivo sob o
  cursor; um dígito copia. Com arquivos marcados, as mesmas formas para todos eles, sob
  letras: um caminho por linha, e entre aspas todos numa linha, separados por espaço.
- **As formas:** inteiro, o nome, a pasta, a partir da pasta atual, entre aspas para um
  shell, endereço `file://`. Em outra máquina não há `file://`, as aspas levam o
  caminho de lá, e há uma forma a mais, o caminho de lá sem `user@host:` (o caminho
  inteiro de uma janela remota já é `user@host:/caminho`, a forma do `scp`). Dentro de
  um arquivo compactado não há `file://`.
- **Ameaça: o nome do arquivo é texto de fora, e vai ser colado num shell.** As aspas
  são as simples do `sh` (`shell::sh_quote`, que o `X` já usa), dentro das quais nada
  vale nada. Um teste passa nomes com `$(...)`, crase, `;`, quebra de linha e `-rf`
  por um `sh` de verdade e confere que chega um argumento só. No Windows são aspas
  duplas, que um nome lá não pode ter; não foi testado num shell do Windows.
- **`file://`:** todo byte que não é letra, dígito, `-._~/` vira `%XX`, byte a byte, de
  modo que um nome que não é UTF-8 também tem endereço.
- **De fora:** `y` no visualizador continua copiando só o caminho inteiro.

### 13: os atributos estendidos no Info

- **No Alt+I**, depois das linhas de hoje, um bloco `Extended attributes` com
  `nome = valor`, só quando o arquivo tem algum. Nada novo quando não tem.
- **Unix apenas** (Linux, macOS, BSDs), com o crate `xattr`, que já estava na árvore
  pelo `tar`. No Windows a origem de um download fica num fluxo `Zone.Identifier`:
  não é lido, por não haver onde testar.
- **Ameaça: nome e valor são texto de quem fez o arquivo.** Um valor só é mostrado
  como texto se for UTF-8 sem caractere de controle (um NUL no fim é tirado, como o do
  rótulo do SELinux); senão, os primeiros 32 bytes em hexadecimal e o tamanho. Até 64
  atributos, nomes de até 100 caracteres, valores de até 200. O `com.apple.ResourceFork`
  não é lido: é um arquivo inteiro guardado como atributo.
- **Do próprio arquivo, nunca do que um link aponta.**
- **Não aparece** em outra máquina (o SFTP não os dá) nem dentro de um arquivo.
- Os caracteres de direção (bidi) de um valor passam por aqui e são tratados pelo
  visualizador, como em qualquer texto que ele mostra.

### 8: o `.torrent` como relatório

- **Só o `.torrent`.** Os atalhos (`.url`, `.desktop`, `.webloc` em XML) já abrem como
  texto, e o texto já mostra para onde apontam: um relatório acrescentaria pouco. O
  `.webloc` binário continua ilegível; fica anotado, sem prioridade.
- **Detecção:** a extensão `.torrent` e os dois primeiros bytes de um dicionário de
  bencode (`d` e um dígito). Só pelos bytes não daria: `d` e um dígito é pouco.
- **O relatório:** nome, tamanho total e número de arquivos, tamanho e número das
  peças, versão, se é privado, quando e por quem foi feito, comentário, o hash de
  `info` (SHA-1; na versão 2, o SHA-256 também), rastreadores, sementes web e a tabela
  dos arquivos (até 5.000). Versão 1 (`files`) e versão 2 (`file tree`).
- **Ameaça:**
  - nada é baixado e nenhum rastreador é consultado; os endereços são só texto;
  - o leitor (`src/viewer/torrent.rs`) anda no arquivo token por token, sem recursão:
    os contêineres abertos são um `Vec`, de no máximo 64; um texto nunca passa do fim
    do arquivo; até 8.000.000 de tokens; 200 rastreadores e 5.000 arquivos guardados
    (os outros são contados e somados); as peças são contadas, nunca copiadas;
  - um caminho que sairia da pasta do download (uma parte `..`, vazia, ou com barra) é
    contado, e o relatório diz quantos são;
  - roda no processo dos relatórios (`xy --report-worker`), como os certificados: um
    pedido novo no protocolo, `Request::Torrent`, que só leva os bytes;
  - um arquivo cortado no meio mostra o que foi lido e diz que foi cortado;
  - um alvo de fuzz novo, `torrent`, com dois arquivos de partida.

### Conferido no programa (2026-12-19)

- Alt+Y num arquivo chamado `it's a file.txt`: as seis formas no menu, e a de aspas
  copiou `'/…/it'\''s a file.txt'`.
- Alt+I num arquivo com `user.xdg.origin.url`: o bloco apareceu com o endereço.
- `V` num `.torrent` de três arquivos feito à mão: 700,0 MiB, 67 peças, os dois
  rastreadores, o aviso de um caminho com `..`, e o hash de `info` igual ao calculado
  por fora (`9b47240199e9bd93654a39b35dc7a784d88f699b`).
- Não conferido no programa: Alt+Y com marcados, numa janela de SSH e dentro de um
  arquivo compactado (só nos testes); um `.torrent` real, da rede; o `.torrent` no
  Autoview; nada disso no macOS nem no Windows.

## 9: a conferência de hash (2026-12-19)

Branch `hash-check`, em cima de `file-knife`.

### O que foi decidido

- **A tecla é `H`, na janela de arquivos**, com a palavra `Hash` no menu. Estava livre.
- **Um prompt só, com três saídas:**
  - colou um hash e Enter: confere contra ele;
  - Enter sem nada: procura um arquivo de checksums ao lado e confere contra a linha
    deste arquivo;
  - nem um nem outro: mostra o SHA-256 e copia para a área de transferência.
- **O colado vem pelo prompt**, não pela leitura da área de transferência: o colar do
  terminal funciona em qualquer lugar, e o Xylem continua só escrevendo nela. O que se
  cola pode ser os dígitos, em maiúsculas ou minúsculas, com um rótulo (`sha256:…`), ou
  a linha inteira de um arquivo de checksums. O prompt não guarda histórico.
- **Os arquivos procurados**, nesta ordem: os do arquivo só (`nome.sha256`,
  `.sha256sum`, `.sha512`, `.sha512sum`, `.sha1`, `.sha1sum`, `.sha256.txt`,
  `.sha512.txt`), depois os da pasta (`SHA256SUMS`, `SHA512SUMS`, `SHA1SUMS`,
  `CHECKSUMS`, `checksums.txt` e variações). O primeiro que tiver a linha do arquivo
  vale.
- **As formas lidas:** a do `sha256sum` (`hash  nome`, `hash *nome`, e a linha que
  começa com `\`), a do BSD e do `openssl` (`SHA256 (nome) = hash`), e o hash sozinho.
- **O tipo sai do tamanho:** SHA-1 (40 dígitos), SHA-224, SHA-256, SHA-384, SHA-512.
- **MD5 é recusado**, com a razão: dois arquivos diferentes podem ser feitos para ter o
  mesmo. Uma conferência por SHA-1 passa, com o aviso de que ele não distingue um
  arquivo forjado. Decisão do assistente, a confirmar pelo autor: muitos espelhos
  ainda publicam só `MD5SUMS`, e aceitar com aviso é a alternativa (pede o crate
  `md-5`, que não está na árvore).
- **Em segundo plano**, numa thread, com o rodapé dizendo o quanto já leu, e `Esc`
  para.
- **A resposta diz `MATCHES` ou `DOES NOT MATCH`**, contra o quê, e o hash que o
  arquivo tem; no que não bate, o esperado também.
- **`file('SHA256SUMS')` numa consulta** passou a ser uma tabela, com `hash`, `name` e
  `algo`, pelo mesmo leitor. As colunas são texto: um hash só de dígitos não vira
  número.

### Modelo de ameaça

- **O que se cola e o que o arquivo de checksums traz são texto de fora.** Só vale como
  hash o que é só dígitos hexadecimais de um tamanho conhecido; o resto é recusado com
  uma frase fixa, sem repetir o que foi colado.
- **Um nome do arquivo de checksums nunca é aberto nem seguido:** só é comparado, pela
  sua última parte, com o nome do arquivo sob o cursor. `../../etc/passwd` é só o nome
  `passwd`.
- **Limites:** 4 MiB lidos do arquivo de checksums, 100.000 linhas aproveitadas, linhas
  de até 8.192 bytes; só arquivo comum, aberto sem bloquear.
- **O que a conferência prova, e o que não prova**, está dito no manual: um arquivo de
  checksums baixado do mesmo lugar que o arquivo diz que o download chegou inteiro, não
  que o lugar era honesto. Assinaturas (`.asc`, `.sig`) não são conferidas.
- **O arquivo conferido é lido como bytes**, em pedaços de 1 MiB; nada dele é
  interpretado.

### Implementação

- **`src/checksum.rs`** (novo): `pasted`, `entries`, `entry_for`, `candidates`, `read`,
  `beside`, `Hasher`, `of_file`.
- **`src/app/hash_cmd.rs`** (novo): o prompt, `HashJob`, o que é dito no fim.
- **`src/viewer/list_query.rs`**: `checksum_rows`, e `copy_outside` recorre a ele
  quando o arquivo não é uma das tabelas.
- Tecla, comando, menu, rodapé e ajuda de contexto nos lugares de sempre.

### Conferido no programa

- `H` num arquivo com o hash colado: `MATCHES the value pasted`, com o hash igual ao do
  `sha256sum`.
- Com o último dígito trocado: `DOES NOT MATCH`, com os dois hashes.
- Enter sem nada, com um `SHA256SUMS` na pasta: `MATCHES SHA256SUMS`.
- Num arquivo de 3 GiB: o rodapé mostrou a porcentagem, e `Esc` parou.
- Não conferido no programa: a forma do BSD, `nome.sha256`, SHA-1 e SHA-512, e
  `file('SHA256SUMS')` (só nos testes); nada no macOS nem no Windows.

### O que ficou de fora

- MD5 e CRC32 (`.sfv`).
- Em outra máquina e dentro de um arquivo compactado, `H` recusa; ali `sha256()` numa
  consulta lê os arquivos.
- Os arquivos marcados: `H` confere um arquivo. Para vários, a consulta com
  `file('SHA256SUMS')`.
- Uma consulta só calcula SHA-256: um `SHA512SUMS` é lido como tabela, mas não há
  `sha512()` para comparar.
- Gravar um arquivo de checksums dos marcados (a outra metade da ideia de "arquivos de
  checksum como tabela").
- A mensagem do que não bate tem dois hashes e não cabe numa tela estreita; o começo,
  `DOES NOT MATCH`, cabe.

## 5: o modo strings (2026-12-19)

Branch `strings-mode`, em cima de `hash-check`.

### O que foi decidido

- **`H` depois do dump**, e só num arquivo que não é texto: hex, dump, as sequências de
  texto, e de volta à visão em que o arquivo abriu. Num arquivo de texto o ciclo
  continua com três passos, porque as sequências seriam o próprio texto. Para os
  binários, voltar ao começo custa um `H` a mais do que antes.
- **Sem tecla direta.** `S` já é a busca (sinônimo de `/`). A linha de menu nomeia
  `Strings` só entre as visões dos bytes (em hex e no dump): na de uma imagem ou de um
  quadrinho não há lugar, e um teste confere que as teclas cabem inteiras.
- **Uma sequência é** 4 caracteres ou mais que se mostram: ASCII, UTF-8 de mais de um
  byte (texto acentuado aparece), e UTF-16 little endian com caracteres ASCII, marcado
  com `w`. O tab conta, como no `strings`.
- **Cada linha:** o deslocamento em hexadecimal, como no hex, e o texto. Uma sequência
  de mais de 100 caracteres continua na linha seguinte, com o seu deslocamento.
- **A busca** olha as sequências; **`g`** recebe um deslocamento e vai à sequência que o
  contém, ou à primeira depois dele.
- **O lugar é mantido entre os modos dos bytes:** do dump para as sequências, a que
  contém o byte do topo; das sequências para o hex, o byte onde a do topo começa.

### Modelo de ameaça

- **Nada é interpretado**: os bytes são só olhados. O leitor (`src/viewer/strings.rs`)
  não tem recursão nem estrutura a seguir.
- **O que agiria no terminal não entra numa sequência:** um caractere de controle (o
  ESC de uma sequência ANSI) ou de direção do texto (bidi) termina a sequência e nunca
  é mostrado. UTF-8 inválido termina a sequência.
- **Tetos:** os primeiros 64 MiB do arquivo, o tempo que o visualizador já dá a um
  arquivo, 500.000 linhas e 32 MiB de texto guardado. Quando para antes do fim, a nota
  diz quanto foi olhado.
- **Um arquivo lido em janela** (acima de 16 MiB, no disco) tem os seus primeiros
  64 MiB lidos do disco, como arquivo comum, sem bloquear.

### Implementação

- **`src/viewer/strings.rs`** (novo): `extract`, `Found`, `Row`, `row_at`, `line`.
- **`src/viewer.rs`**: `ViewMode::Strings`; `has_strings`, `ensure_strings` (as
  sequências são achadas na primeira vez que o modo é pedido), `find_strings`; o ciclo
  em `toggle_mode`; `keep_offset` passa a conhecer os três modos dos bytes; `goto_line`.
- **`src/ui.rs`**: a moldura `STRINGS` e `Run N of M` no rodapé.
- Dez testes antigos descreviam o ciclo de três passos num binário e foram mudados.

### Conferido no programa

- Num executável de 11,8 MB (`/usr/bin/ls` desta máquina): as quatro primeiras linhas,
  com os deslocamentos, são as de `strings -t x -n 4`. O total foi 107.091, contra
  99.927 do `strings`: a diferença são as sequências em UTF-8 e UTF-16, que o `strings`
  não acha sem opções, e as longas cortadas em linhas.
- De volta ao hex, o topo ficou no deslocamento da sequência que estava no topo.
- Num arquivo de 141 MB, lido em janela: as sequências apareceram, a busca achou
  `gmon_start`, e a nota disse `288,558 runs of text in the first 27.9 MiB of the
  file: the rest was not looked at`. Foi o tempo que parou, não os 64 MiB: o binário
  era o de depuração. **Não medido no binário de release.**

### O que ficou de fora

- Olhar o arquivo inteiro, em segundo plano: hoje é só o começo, na thread do
  visualizador, dentro do tempo dele.
- O tamanho mínimo (4) é fixo.
- UTF-16 big endian e UTF-32.
- Um arquivo dentro de um arquivo compactado ou de outra máquina: vale o que o
  visualizador leu dele.
- As sequências como coluna ou função numa consulta.

## 6 e 7: o inspetor de dados e a contagem do texto (2026-12-19)

Branch `inspect-count`, a partir de `main` (pedido do autor: "Vamos fazer a ideia 6 e
a 7"). As decisões abaixo são do assistente, a confirmar pelo autor.

### 6: o inspetor de dados no hex

- **Tecla:** `I` no modo hex liga e desliga. Estava livre ali (no visualizador o `I`
  só valia em tabela, livro e quadrinho).
- **Um cursor de byte**, que o hex não tinha: começa no primeiro byte da tela e
  aparece marcado nos dois dígitos e no caractere à direita. Com o inspetor ligado,
  as setas andam um byte e uma linha, Page Up e Page Down uma tela, Home e End os
  extremos do arquivo, e Esc desliga (sem fechar o visualizador). As outras teclas
  fazem o que fazem no hex. Se a tela anda sem ele (roda do mouse, pesquisa, ir a um
  deslocamento), o cursor acompanha, na mesma coluna da linha mais próxima.
- **Onde aparece: uma caixa** (a dúvida registrada era rodapé ou painel). Dez valores
  em duas ordens de byte não cabem numa linha. A caixa fica embaixo, à direita, sobre
  os bytes, e passa para cima quando a linha do cursor está embaixo. O título diz o
  deslocamento, em hexadecimal e em decimal. Numa tela com menos de 50 colunas ou
  sem altura para ela, não é desenhada.
- **O que mostra**, em little-endian e big-endian: 8 bits (decimal, com sinal quando
  negativo, hexadecimal, binário e o caractere ASCII), 16 e 32 bits (com sinal quando
  negativo), 64 bits sem e com sinal, ponto flutuante de 32 e 64, hora Unix de 32
  bits, hora Unix de 64 (segundos; milissegundos quando os segundos não dão data) e
  FILETIME do Windows (acrescentado: aparece em executáveis, atalhos e registros).
  As datas são em UTC e só valem de 1601 a 9999; fora disso, `—`. Os bytes que
  faltam no fim do arquivo também dão `—`.
- **Arquivo lido em janela:** os bytes vêm do mesmo trecho que o hex já busca para a
  tela, que traz uma linha além dela; o inspetor não lê nada por conta própria.

**Modelo de ameaça.** O inspetor só lê até oito bytes que o visualizador já tem. Cada
valor é um número fixo de bytes lido como está, sem tamanho nem deslocamento vindo
do arquivo. O que vai para a tela são dígitos e letras do próprio Xylem; do arquivo,
só um caractere ASCII imprimível. Um teste passa 2.000 sequências arbitrárias e
confere dez linhas de texto imprimível, cada valor em até 30 caracteres.

**Implementação.** `src/viewer/inspect.rs` (`rows`, com os testes dos valores);
`src/viewer.rs` (`inspect`, `inspect_key`, `inspect_follows`, `inspected`,
`hex_cursor_segments`); `src/ui.rs` (`draw_inspector` e a dica do rodapé).

### 7: a contagem do texto no Info

- **Onde:** no Info (Alt+I) de um arquivo regular, numa seção `TEXT`: codificação,
  linhas, palavras, caracteres e a linha mais longa (quantos caracteres e em que
  linha; de duas iguais, a primeira).
- **Como conta:** uma linha termina em LF, e a última vale se tiver algo; palavra é
  o que fica entre espaços em branco (Unicode); caractere é ponto de código, com os
  fins de linha, como o `wc -m`; o CR de um CRLF não entra no comprimento da linha; a
  marca de ordem de bytes não é caractere.
- **Codificação:** a mesma detecção do visualizador (`charset::detect`). Arquivo que
  ela dá como binário não ganha a seção; arquivo vazio também não.
- **Limite:** o arquivo é lido inteiro e decodificado, até 32 MiB. Acima disso a
  seção diz `not counted: over 32 MiB` e nada é lido.
- **Não conta** numa montagem em que cada leitura passa pela rede (rclone, SMB,
  SSHFS, WebDAV), para o Info não segurar a tela; nem em outra máquina ou dentro de
  um arquivo compactado, onde o Info já é outro.

**Modelo de ameaça.** Só arquivo regular (conferido de novo depois de aberto), nunca
um link, um pipe ou um dispositivo; a leitura para em 32 MiB mais um byte mesmo que
o arquivo cresça; o texto contado não vai para a tela, só os números.

**Implementação.** `src/info.rs`: `count_text`, `text_rows`, `MAX_COUNTED`.

### Conferido

- No programa (tmux): o inspetor num arquivo montado com um inteiro, um `double` e
  uma hora Unix conhecidos mostrou os três valores certos; o cursor aparece nos
  dígitos e no caractere, e as setas o movem.
- O Info com a contagem **não foi visto no programa** (o Alt+I não chegou pelo tmux);
  o teste chama `path_info`, que é o texto que o Alt+I mostra.

### O que ficou de fora

- A contagem em segundo plano para arquivo acima de 32 MiB, que a ideia previa.
- No inspetor: UTF-8 e UTF-16 no cursor, GUID, data do DOS, LEB128; escolher o
  cursor com o mouse; levar o cursor ao que a pesquisa achou; o inspetor no dump.
- Em tela estreita a caixa cobre parte dos bytes.
