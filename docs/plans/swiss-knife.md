# Plano: o canivete — coisas baratas que ainda faltam

Origem: conversa de 2026-12-19. O autor disse que o Xylem deve ser uma espécie de
canivete suíço para arquivos, e pediu ideias baratas de implementar em que ainda não se
tinha pensado. Saíram catorze, cada uma apoiada em algo que o Xylem já tem.

**Estado:** as catorze estão registradas aqui a pedido do autor. As três primeiras foram
aprovadas na mesma conversa ("vamos começar com 1, 2 e 3") e estão feitas; ver
"Implementação". As outras onze não estão aprovadas nem especificadas: cada uma pede o
seu desenho e o seu modelo de ameaça antes de qualquer código.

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
   como o `strings`), UTF-16 também, e como a busca e o `g` andam nele.
6. **Inspetor de dados no hex.** Os bytes sob o cursor lidos como inteiro de 16, 32 e 64
   bits nas duas ordens, ponto flutuante e data Unix. A decidir: onde aparece (uma
   linha do rodapé ou um painel).
7. **A contagem do texto.** Linhas, palavras, caracteres e a linha mais longa, no
   relatório `I` de um arquivo de texto. Para um arquivo lido em janela, a contagem
   corre em segundo plano.
8. **`.torrent` e atalhos.** O `.torrent` (bencode) como relatório: nome, arquivos e
   tamanhos, rastreadores; `.url`, `.desktop` e `.webloc` mostrando para onde apontam.
   São parsers novos diante de arquivo hostil: limites de profundidade, de tamanho e de
   número de itens, e nada do que eles dizem é aberto ou executado.

### Em cima dos comandos de arquivo

9. **Conferir um hash colado.** Uma tecla calcula o SHA-256 do arquivo sob o cursor e
   compara com o que está na área de transferência. A decidir: a tecla, outros hashes
   (o tamanho do texto colado diz qual), e o que fazer com um arquivo grande (em
   segundo plano, com `Esc`).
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
    como qualquer texto hostil, com teto de tamanho e de quantidade.
14. **Variantes de copiar o caminho.** Relativo, entre aspas para o shell, como
    `file://`, e como `host:caminho` num painel de SSH.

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
