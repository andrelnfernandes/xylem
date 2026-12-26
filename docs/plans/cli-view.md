# Plano: `xy --view ARQUIVO`

Origem: pedido de zoomosis em 2026-12-17
([issue 191](https://github.com/andrelnfernandes/xylem/issues/191)): abrir o viewer
interno pela linha de comando e voltar ao shell com Q ou Esc.

Decisões do autor em 2026-12-17: o `--view` é um pager, que mostra o viewer e nada mais
do programa; Esc e Q saem para o shell; o E (editar) fica; abrir o programa inteiro com
o cursor num arquivo é outro recurso, para depois.

## O que existe hoje

- `main` ([src/lib.rs](../../src/lib.rs)) aceita `--cwd-file`, `--default-config`,
  `--man`, `--help`, `--version` e um lugar (pasta, SSH, container). Outra opção com
  `-` é `unknown option`; um arquivo no lugar da pasta é `is not a directory`.
- O viewer vive dentro do `App` (`app.viewer: Option<Viewer>`). V chama
  `App::open_viewer`, que lê o arquivo com `load_viewer(path, size)`, ou numa thread
  quando a pasta é de uma montagem lenta (`views_in_background(path)`,
  `view_in_background(path, None)`). As três recebem o caminho, não o cursor.
- O laço principal (`run`) roda enquanto `app.should_quit` é falso, e a cada volta chama
  `table_tick`, que traz o que o viewer lê em segundo plano (tabela, imagem, a senha de
  um PDF) e as leituras de V em thread.
- Q e Esc no viewer dão `ViewerAction::Close`, que em
  [src/app/view.rs](../../src/app/view.rs) faz `self.viewer = None`. O viewer também é
  fechado por outros caminhos: o editor (`terminal.rs`, `remote_edit.rs`), o Git
  (`git_cmd.rs`) e W na tabela da lista (`views_cmd.rs`).

## O desenho

O `--view` usa o `App` e o laço dele, com o viewer já aberto, a saída trocada e as
teclas que levam a outra tela recusadas. Não há um laço só para o viewer.

Por quê: o que o viewer faz além de mostrar texto passa pelo `App` e pelo laço: o prompt
da busca e da senha do PDF, as leituras em segundo plano, o desenho das imagens pelo
terminal, o F12 das opções do leitor, o editor com E, a posição de leitura de um livro.
Um laço próprio teria de repetir isso tudo, e cada tecla nova do viewer teria de ser
lembrada em dois lugares.

### A linha de comando

```
xy --view ARQUIVO
```

- Um arquivo, deste disco. Sem `-v`: `-V` já é a versão, e as duas letras se confundem.
- Erros, ditos antes de o terminal entrar no modo de tela cheia, com código de saída 1:
  `--view needs a file name`; `cannot view ARQUIVO: <erro do sistema>` quando não
  existe ou não pode ser lido; `ARQUIVO is a directory` para uma pasta.
- `--view` com um lugar (`xy --view a.txt /tmp`) ou com `--cwd-file` é erro: o Alt+Q não
  tem para onde ir.

### A abertura

1. O arquivo é resolvido (`dunce::canonicalize`) e conferido: existe e não é pasta.
2. A configuração é lida como sempre (tema, opções do viewer, quebra de linha, fontes do
   livro).
3. Sem tela de abertura e sem a consulta de versão nova: o programa abre para mostrar
   um arquivo e sai.
4. `app.view_only = true`, e o viewer abre do caminho, com as opções de V: `load_viewer`,
   ou a leitura em thread numa montagem lenta, com a tela dizendo que está lendo.

O cursor da lista não vai ao arquivo e nada depende do que a pasta tem. O `App` precisa
de uma raiz, que é a pasta do arquivo; a lista dela nunca aparece. Se ler essa pasta
pesar na abertura (passo 3 dos passos), o `App` do `--view` passa a nascer sem lê-la.

### As teclas

- **Ficam, porque não saem do viewer:** rolar e ir a uma linha, a busca, hex e texto,
  quebra de linha e números, a codificação, F12, copiar o caminho, as páginas de um
  livro, de um gibi e de um PDF, o filtro e a ordenação de uma tabela, a ajuda (F1).
- **E (editar) fica:** abre o editor no arquivo e volta ao viewer, como o `v` do `less`.
- **Recusadas, com uma nota no rodapé** (`Not available with --view`): as que levam a
  outra tela do programa ou a outro arquivo. Entre elas o arquivo seguinte e o anterior
  de uma imagem ou de um gibi, que andam pela lista da pasta.

A lista das recusadas sai da implementação: cada `ViewerAction` e cada comando que o
viewer repassa ao `App` é classificado numa das três linhas acima, num só lugar, e um
teste confere que nenhum fica sem classe. Uma tecla nova do viewer que ninguém
classificou é recusada no `--view`, e não o contrário.

### A saída

Uma regra no laço principal, e não em cada lugar que fecha o viewer:

> com `view_only`, quando não há viewer, nem leitura de V em andamento, nem editor ou
> programa externo com o terminal, o programa termina.

Assim Q, Esc e qualquer outro caminho que feche o viewer voltam ao shell, e nenhum deixa
o usuário na lista de arquivos. O código de saída é 0.

- **E:** o viewer sai da tela enquanto o editor roda e volta depois. A regra não encerra
  o programa nesse intervalo; quando o editor termina, o arquivo é lido de novo e o
  viewer volta.
- **Leitura em thread que falha ou é cancelada com Esc:** não há viewer para mostrar; o
  programa termina, e a mensagem do erro vai para o stderr depois de o terminal ser
  restaurado, com código 1.

### O que não muda

- **Segurança:** o arquivo passa pelos mesmos leitores e pelos mesmos processos à parte
  (PDF, tabelas, imagens, relatórios, livros) que V usa, com os mesmos limites. O
  `--view` é mais uma porta para eles, e nenhuma nova para o arquivo. O nome do arquivo
  vem do usuário e é tratado como caminho, nunca como opção nem como comando.
- **O estado gravado:** histórico e bookmarks são lidos e não mudam; a posição de
  leitura de um livro é gravada como em V.

## Fora desta entrega

- **`xy ARQUIVO`, sem opção:** abrir o programa inteiro na pasta do arquivo, com o
  cursor nele e sem viewer; Esc não sai. É outro recurso, e continua a ser erro até ter
  o seu plano.
- O arquivo seguinte e o anterior no `--view`.
- Vários arquivos (`xy --view a b c`).
- A entrada padrão (`comando | xy --view -`). Pede ler tudo para a memória ou para um
  arquivo em `~/.cache`, e reabrir o terminal para as teclas.
- Um arquivo de outra máquina (`xy --view user@host:arquivo`) ou de dentro de um
  archive.
- Uma linha ou uma página de partida (`+120`).

## Passos

1. `main`: a opção, os erros e os casos que não combinam. A leitura dos argumentos sai
   para uma função com testes unitários (hoje está dentro de `main`).
2. `App::view_only`, a abertura do caminho e a regra de saída no laço.
3. A classificação das teclas, com o teste, e a medida da abertura: `xy --view` num
   arquivo pequeno dentro de uma pasta com muitos arquivos, contra `less`.
4. Testes e2e ([tests/e2e.rs](../../tests/e2e.rs)): abre e mostra o texto; Q sai com 0;
   Esc sai com 0; uma tecla recusada mostra a nota e o viewer continua; arquivo que não
   existe, pasta e `--view` sem nome dão a mensagem e o código 1 sem mexer no terminal.
5. `USAGE`, a página de `--man`, e por último o manual nos seis idiomas
   ([cli.md](../manual/cli.md), uma linha em [viewer.md](../manual/viewer.md)) e o
   BACKLOG.

Antes do commit: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` e
`cargo test`.

## Implementação (2026-12-17)

Feitos os cinco passos: o `USAGE`, o manual nos seis idiomas
([cli.md](../manual/cli.md#one-file-in-the-viewer), uma linha em
[viewer.md](../manual/viewer.md)) e o item no BACKLOG, com o que fica para depois.

- **Argumentos:** `parse_args` em [src/lib.rs](../../src/lib.rs) devolve um
  `Invocation`; `main` só age sobre ele. O que vem depois de `--view` é o nome, mesmo
  começando com `-` ou parecendo um endereço remoto. `--view` duas vezes é
  `--view shows one file`.
- **Abertura:** `view` (lib.rs) confere o nome, lê a configuração e chama
  `App::view_file`, depois de `graphics::detect`, para a imagem saber o que o terminal
  desenha. O erro de configuração, que o viewer cobriria, vai para o stderr na saída.
- **Saída:** `App::view_only_over`, conferida no topo do laço. O que sobra em
  `app.message` na saída é o motivo de não haver viewer (uma tecla limpa a mensagem, e
  fechar com Q ou Esc é uma tecla): vai para o stderr com código 1.
- **Teclas:** `Action::in_view_only` em [src/viewer.rs](../../src/viewer.rs), um `match`
  sem `_`: uma ação nova não compila até ser classificada. Recusadas hoje: `Batch`
  (Ctrl+B, escreve um arquivo e tem tela própria) e `ToList` (vai para a lista). O diff
  do Git ficou, porque não sai do viewer. As teclas de Ctrl+V (anterior, primeiro,
  último, desmarcar) não fazem nada sem arquivos marcados, como em V, e por isso não
  dão a nota.
- **Enquanto o arquivo é lido em thread:** a tela mostra só a mensagem da leitura, nunca
  a lista (`draw_screen` em [src/ui.rs](../../src/ui.rs)).
- **Medida da abertura** (binário de debug, pseudo-terminal que não responde às
  consultas do terminal, o que soma um tempo fixo): pasta com 2 arquivos, 2,03 s; pasta
  com 50.000 arquivos, 2,22 s. Ler a pasta custa 0,2 s em 50.000 arquivos; o `App` do
  `--view` continua a lê-la. Não medido num terminal real nem em release.
- **Não testado:** E com o editor de verdade num terminal (o teste unitário confere só
  que o viewer espera e volta); a leitura em thread numa montagem lenta com `--view`.

## Etapa 2: pager (aprovada em 2026-12-20)

Origem: zoomosis, na mesma issue, em 2026-12-20: trocaria o Most pelo `xy --view` para a
entrada padrão, e teme que as bordas verticais do viewer atrapalhem a cópia de texto.
Decisões do autor: sem moldura sempre no `--view`; ser pelo menos equivalente ao Most.

### O que foi feito

- **Sem moldura:** `draw_viewer_body` recebe `frameless`; com `app.view_only`, os modos de
  linhas (texto, hex, dump, strings, rendered, tree) são desenhados a partir da coluna 0,
  sem `│`. O que a moldura dizia (`TEXT`, `HEX`) vai para o cabeçalho. Tabela e imagem
  ficam com a moldura. Perde-se a moldura vermelha de quem roda como root.
- **`--view -`:** a entrada padrão é lida até o fim, antes de o terminal mudar, para o
  arquivo `stdin` da pasta desta execução (`platform::run_dir`, 0700, arquivo 0600 criado
  com `create_new`, removida na saída e também quando a leitura falha), até 512 MiB
  (`STDIN_MAX`); o resto é descartado e o cabeçalho diz. O viewer lê esse arquivo como
  qualquer outro, pelos mesmos leitores, processos à parte e limites. O cabeçalho mostra
  `(standard input)` (`App::view_label`), e E e `y` são recusados. Com a entrada num
  terminal, erro e código 1. As teclas vêm de `/dev/tty` pelo crossterm.
- **Space:** no `--view`, sem busca feita, é a próxima tela.
- **O que um programa escreveu para um terminal:** um texto com `ESC [` ou com backspace,
  que não é log nem patch, passa por `log::strip_ansi` (antes só os logs): cores de SGR
  viram cores, o resto das sequências é descartado e contado. Vale também para V e para
  o Autoview. `strip_ansi` passou a ler SGR 1/4/22/24 e a sobreposição por backspace das
  páginas de manual; negrito e sublinhado são duas cores (`BOLD`, `UNDERLINE`), porque a
  linha do viewer só carrega cor. É o que o Most faz.

- **`+LINHA` e `+/TEXTO`** (`ViewStart`, lido em `parse_args`): antes do `--view` ou
  depois do nome; logo depois do `--view` é o nome do arquivo. Aplicado uma vez no laço
  (`App::apply_view_start`), quando o viewer existe, o que numa montagem lenta é depois
  da abertura. O texto é uma busca comum do viewer, do começo, e Space continua nela.
  `xy +120` sem `--view` passou a ser erro; a pasta com esse nome é `./+120`.
- **Marcas:** `m` guarda o lugar e `'` vai a ele e guarda onde se estava (`Viewer::mark`).
  Uma só marca; vale em V também. Fora de tabela e imagem.
- **Ctrl+Z** (Unix, só no `--view`, sem prompt aberto): o terminal é devolvido e o grupo
  do processo recebe SIGTSTP (`suspend` em `lib.rs`); na volta a tela é redesenhada.
  O nix ganhou o recurso `signal`.

### Modelo de ameaça

A entrada padrão é hostil como qualquer arquivo. Nenhuma sequência dela chega ao
terminal: o que não é cor é descartado (OSC 52, cursor, DCS). O backspace só desfaz um
caractere da própria linha e nunca passa do começo dela. A cópia fica em pasta só do
usuário, com nome fixo dentro de uma pasta criada para esta execução; `create_new` não
segue um link deixado ali. O limite de 512 MiB protege o disco de um comando sem fim.

### Contra o Most 5.2 (pelo manual dele)

- **Igual ou melhor:** entrada padrão; gzip na hora (e xz, zstd, bz2); binário em hex
  (e dump, strings, inspetor); busca para frente e para trás, com regex, sem diferença
  de maiúsculas, e hex; ir a uma linha ou a uma porcentagem; rolar de lado; quebra de
  linha; editor com E (de arquivo); negrito e sublinhado de manual em cores; UTF-8 e
  outras codificações; cores ANSI de 256 e 24 bits; números de linha; filtro de linhas;
  tabelas, PDF, livros, imagens, Markdown, JSON.
- **Falta:** duas janelas na tela (Ctrl+X 2) e janelas travadas; prefixo numérico nas
  teclas; apagar o arquivo (`:D`); teclas e cores configuráveis só para o pager;
  `MOST_SWITCHES`. Vários arquivos, `-s` e `-t` entraram na etapa 3.
- **Nenhum dos dois:** acompanhar a entrada que ainda chega.

### Não conferido

- As teclas com a entrada num pipe no macOS, no FreeBSD e no Windows.
- Uma entrada maior que 512 MiB; o disco cheio durante a leitura.
- O Most de verdade, lado a lado, além de quatro casos: instalado pelo autor em 2026-12-21, `most +120`, `most +/texto` com a entrada num pipe, o backspace de uma página de manual e o `ESC [1m` deram o mesmo que aqui. As duas janelas, os vários arquivos, o `-s` e o `-t` não foram rodados nele.

## Etapa 3: vários arquivos, `-s` e `-tN` (pedida pelo autor em 2026-12-21)

- **Vários arquivos:** `xy --view a b c`. Depois do primeiro nome, um argumento sem `-`
  na frente é mais um arquivo; um nome que começa com `-` leva um `--view` próprio. Os
  arquivos entram na mesma estrutura do Ctrl+V (`TaggedView`, agora com `FileRef`
  opcional, pois não são de lista nenhuma): N e P, o `[file 2 of 3]` no cabeçalho e a
  busca que segue para os arquivos seguintes vêm de lá. Todos os nomes são conferidos
  antes de o terminal mudar. `+LINE` e `+/TEXT` valem para o primeiro. `-` (a entrada
  padrão) só sozinho: `--view - goes with no other file`.
- **`-s`:** uma linha em branco depois de outra não entra nas linhas do texto
  (`text_lines_as`). As linhas passam a ser contadas sem elas (números de linha, `+120`,
  G). Escolhido em vez de um filtro de linhas porque o filtro do `&` tem um casador por
  linha, sem memória da linha anterior, e está em oito lugares do viewer. Não vale para
  arquivo acima de 16 MiB (lido por janela), nem para Markdown renderizado, tabela ou
  livro. `H` continua mostrando os bytes como são.
- **`-tN`:** de 1 a 16, 8 sem a opção. Vale para o texto lido inteiro e para o lido por
  janela (os dois passam por `put_line`); não para o código dentro de um Markdown
  renderizado, que segue em 8.
- **Como chegam ao viewer:** dois valores do processo (`viewer::set_pager_text`),
  gravados uma vez antes de qualquer arquivo ser lido. O gerenciador não os muda.
- **Ameaça:** nenhuma entrada nova de dados; o `-tN` é limitado a 16, e o custo de uma
  linha de tabs continua preso ao orçamento de `put_line`.
- **Mudança para quem já usa:** `xy --view a.txt some/dir` era recusado como
  `--view takes a file and nothing else`; agora `some/dir` é o segundo arquivo e o erro
  é `some/dir is a directory`.
- **Conferido no tmux:** `xy -s -t4 --view a.txt b.txt c.txt` (N, P, as bordas, Q com
  código 0), `cat a.txt | xy -s --view -`, um segundo nome que não existe (erro antes da
  tela, código 1), `xy -s` sozinho (código 1). O `most -s -t4 a.txt` deu as mesmas
  linhas.
- **Não conferido:** `most a b c` lado a lado; `-tN` num arquivo acima de 16 MiB.

## Etapa 4: a saída fora de um terminal (aprovada em 2026-12-21)

Achado ao testar `cat a.txt | xy --view - | cat`: a tela ia para o pipe (1654 bytes de
sequências de desenho num arquivo de 8 bytes) e, sem terminal nenhum, o `ratatui::init`
caía com panic e código 101. O `most`, o `less` e o `more` copiam o texto.

- **Saída que não é terminal:** `view_to_output` copia os arquivos, ou a entrada padrão,
  para a saída como estão, e sai com 0. Nada do viewer vale ali (`+LINE`, `-s`, `-tN`,
  descompressão, leitores), nem o limite de 512 MiB, pois nada é guardado. Todos os
  nomes são abertos antes de o primeiro byte sair. `EPIPE` (`| head`) não é erro.
- **Terminal na saída e nenhum para o teclado:** `ratatui::try_init` no lugar de `init`;
  a mensagem é `--view needs a terminal for its keys`, código 1, e o arquivo da entrada
  padrão é removido.
- **Ameaça:** o arquivo sai como está, com as sequências de terminal que tiver; é o que
  qualquer `cat` faz, e só acontece quando a saída não é um terminal.
- **Conferido:** arquivo para arquivo, pipe dos dois lados, `| head` com 100 mil linhas
  (código 0), o próprio binário comparado com `cmp`, nome errado, diretório, e `setsid`
  sem terminal de controle (código 1, sem panic).
- **Fora desta etapa:** o gerenciador (`xy` sem `--view`) com a saída redirecionada
  continua como era.


## Etapa 5: as teclas por `poll(2)` no Unix (aprovada em 2026-12-22)

Relato do zoomosis no issue 191: no macOS, `ls -l | xy --view -` travava antes da
primeira tela e só saía com `pkill`. A causa e a correção são dele.

- **Causa:** com a entrada padrão num pipe, o crossterm lê as teclas de `/dev/tty`. No
  macOS o kqueue (por onde o mio espera) recusa `/dev/tty` com `EINVAL`, e
  `supports_keyboard_enhancement()`, que ignora esse erro, nunca terminava. O terminal
  já estava em modo cru, então Ctrl+C não chegava como sinal.
- **Correção:** a feature `use-dev-tty` do crossterm no Unix, que espera com `poll(2)`.
  Nenhuma crate nova: `filedescriptor` já estava no `Cargo.lock`.
- **Alcance:** troca a leitura de teclas de todo o programa no Unix, não só do
  `--view -`.
- **Conferido no Linux:** a suíte inteira e, no tmux, pipe na entrada, Space, busca,
  redimensionamento, Ctrl+Z com `fg`, e o gerenciador (V, Esc, sair), iguais ao binário
  de antes.
- **Não conferido:** macOS e FreeBSD (pedido ao zoomosis), o mouse e a colagem.


## Etapa 6: a tabela pela entrada padrão (aprovada em 2026-12-23, branch `view-stdin-table`)

Pedido do autor, depois de o teste dos exemplos do manual mostrar que `cat t.csv | xy
--view -` saía como texto e SQLite, Parquet e XLSX em hex: todo leitor de tabela decide
pela extensão, e o arquivo guardado se chamava `stdin`.

- **Desenho:** depois de guardada a entrada, os primeiros e os últimos 64 KiB do arquivo
  são comparados (`tabular_loader::extension_of_bytes`) e o arquivo é renomeado para
  `stdin.<extensão>`. Nenhum leitor mudou: o viewer abre o arquivo como abriria um de
  mesmo nome no disco, pelos mesmos processos e limites.
- **Binários:** SQLite (`SQLite format 3\0`), Parquet (`PAR1` nas duas pontas), e ZIP
  com `xl/workbook.xml` (XLSX) ou `xl/workbook.bin` (XLSB) no diretório, ou com a
  primeira entrada `mimetype` de um ODS.
- **Texto:** até 200 linhas dentro dos primeiros 64 KiB. JSON Lines se toda linha vai
  de `{` a `}`. CSV ou TSV se toda linha tem o mesmo número (um ao menos) de tabulações,
  vírgulas ou pontos e vírgulas fora de aspas, e a primeira linha só tem nomes: nenhum
  campo vazio, nenhum número.
- **O que fica texto, de propósito:** uma linha só, linha em branco, caractere de
  controle (cores de terminal), vírgula seguida de espaço (prosa), aspas abertas no fim
  da linha, e primeira linha com número. A primeira versão não tinha a regra do número
  e transformava a saída do `du` (tamanho, tabulação, caminho) em tabela, com a primeira
  linha como nomes.
- **Fora:** XLS (mesmo contêiner de um DOC) e DBF (sem assinatura).
- **Ameaça:** a detecção só compara bytes e conta separadores; quem interpreta é o
  leitor do formato, que já trata o arquivo como hostil. Um ZIP que só cita o nome da
  pasta de trabalho vai ao leitor de planilhas, como iria um arquivo chamado `.xlsx`.
- **Conferido no tmux (Linux):** CSV, JSON Lines, SQLite, Parquet e XLSX abrem como
  tabela; `git log`, `ps aux`, `ls -l`, `du -a` e um TOML continuam texto; com a saída
  num pipe os bytes passam como antes; a pasta da execução é removida ao sair.
- **Não conferido:** ODS e XLSB pelo pipe (sem amostra no repositório; só o teste
  unitário da detecção), macOS, BSDs e Windows.


## Etapa 7: `-F`, sair quando o texto cabe na tela (aprovada em 2026-12-24, branch `view-quit-if-fits`)

Da comparação com `less`, `more` e `most` (medida em 2026-12-24): com
`PAGER="xy --view -"`, um `git log -1` de uma linha tomava a tela e pedia uma tecla; o
Git chama o `less` com `-F`. O autor decidiu que é escolha do usuário: um parâmetro,
com o padrão como estava, e sem variável de ambiente (`PAGER` e `core.pager` aceitam
argumentos; uma variável única no estilo da `LESS` fica para quando houver mais o que
fixar).

- **Regra:** com `-F`, um arquivo só (ou a entrada padrão), texto em UTF-8 sem NUL, até
  1 MiB, que não seja tabela pela extensão, e cujas linhas caibam em `linhas - 1` da
  tela, contando as linhas que uma linha larga ocupa: escreve e termina com código 0.
  Qualquer outra coisa abre o viewer como sempre.
- **Ameaça:** o que é escrito passa por `log::strip_ansi`, como as linhas do viewer: só
  as cores do texto saem, escritas pelo crossterm; negrito e sublinhado viram as duas
  cores do viewer; qualquer outra sequência é retirada; controles e controles bidi
  viram `·`. Copiar os bytes crus abriria pelo `-F` o que o viewer fecha (título da
  janela, OSC 52).
- **Sem piscar:** a decisão é tomada antes de `ratatui::try_init`; a entrada padrão já
  estava lida.
- **Diferença para o viewer:** um Markdown sai como fonte, não renderizado; outra
  codificação que não UTF-8 abre o viewer.
- **Conferido no tmux (Linux):** `git log -1` com e sem cores (imprime, código 0), texto
  com OSC 0 e OSC 52 (título do painel inalterado), 13 linhas numa tela de 14
  (imprime) e 14 (viewer), `-s`, entrada vazia, CSV pelo pipe (tabela), binário e dois
  arquivos (viewer), `-F` sem `--view` (erro).
- **Não conferido:** Windows (as cores vão pelo crossterm, não testado), macOS, BSDs.

## Etapa 8: `2`, `4`, `8` e `0` escolhem a tabulação no texto (aprovada em 2026-12-25, branch `view-tab-keys`)

Pedido do zoomosis na issue 191: o Tab alternando entre 2, 4 e 8. O Tab já abre o
sumário (livro, PDF, Markdown), anda pelos links e lista os arquivos de um patch; os
números estavam livres no texto e, nos quadrinhos, já dizem "quantos" (`2` `4` `6` `8`
cortam a página, `0` a devolve inteira).

- **Teclas:** `2`, `4` e `8` no modo texto, sem Ctrl nem Alt; `0` volta à tabulação com
  que o programa começou (8, ou a do `-tN`). Uma nota diz `Tab stop: N`. Os outros
  números não fazem nada; os outros valores continuam só no `-tN`.
- **Onde vale:** no texto do próprio arquivo, inteiro na memória ou lido por janela.
  Não em hexa, dump, tabela, nem no Markdown formatado (tabulação fixa em 8) ou num
  documento cujo texto é o Xylem que monta.
- **Como:** as linhas guardam as tabulações já trocadas por espaços, então a troca as
  monta de novo a partir dos bytes, pelo mesmo caminho da troca de codificação (`O`),
  e volta à linha que estava no topo. Nada do arquivo é lido além do que já era.
- **Vale para o processo:** a largura é uma só (a janela de um arquivo grande monta as
  linhas noutra thread), então fica para os textos abertos depois, até o programa
  terminar. Não é gravada na configuração.
- **Fecha uma porta:** número antes de uma tecla, como prefixo de repetição do `less` e
  do `most`, não cabe mais no modo texto.
- **Testado:** unidade (as três larguras, o `0`, os números sem efeito, hexa); num
  terminal: arquivo pequeno, `-t3` com `0`, arquivo de 700 mil linhas (32 MB) perto do
  fim, entrada por pipe.

## Correção: `+LINE` num arquivo lido por janela (2026-12-25, branch `view-line-big`)

`xy --view FILE +500000` num arquivo acima de 16 MiB parava na última linha contada
quando o arquivo abria (a 24.336 num arquivo de 700 mil linhas) e ficava ali, com
`Still counting the lines`. Achado ao testar a Etapa 8; nunca saiu numa versão.

- **Causa:** o `goto_line` limitava a linha pedida às linhas já contadas e esquecia o
  pedido. Para o `g` isso bastava (a pessoa pede de novo); o `+LINE` pede uma vez só,
  logo ao abrir, quando quase nada foi contado.
- **Correção:** a linha pedida além do que foi contado fica guardada (o mesmo `wish`
  que a recarga depois do `E` já usava) e o `poll_text` vai a ela quando a contagem
  chega lá; além do fim, à última. A nota diz `Counting the lines: to line N when the
  count reaches it` e depois `Line N of M`. Vale para o `g` também.
- **Uma tecla que rola o texto desiste da linha:** setas, PgUp, PgDn, Home, End e a
  roda do mouse limpam o pedido, para a tela não pular depois.
- **Com filtro de linhas (`&`)** fica como era: a nota `Still counting the lines`.
- **Testado:** unidade (linha do meio, além do fim, tecla antes); num terminal, o
  arquivo de 700 mil linhas com `+500000`, `+9000000`, `g`, e pelo pipe.

## Em estudo: seguir o pipe, como `tail -f` e o `F` do `less` (2026-12-24)

Hoje a entrada padrão é lida inteira para um arquivo antes de o viewer abrir. Daí dois
limites medidos contra o `less`: um comando que escreve aos poucos (`journalctl -f`, um
`make` longo) só aparece quando termina, e o que chega depois não entra. O `most` tem o
mesmo limite. O autor pediu para registrar como em estudo, sem data.

- **Caminho provável:** abrir o viewer na primeira leitura e continuar copiando o pipe
  para o arquivo guardado numa thread; o viewer já acompanha um arquivo em disco que
  cresce (`follow_tick`), e passaria a acompanhar esse.
- **A decidir:** Ctrl+C enquanto o comando ainda escreve (hoje interrompe o comando,
  porque a tela ainda não mudou); o teto de 512 MiB com uma entrada que não acaba; o
  tipo (tabela, PDF) só é conhecido com os primeiros bytes, e uma tabela não pode ser
  lida pela metade; `+/TEXTO` num texto que ainda não chegou; e o `-F`, que precisa do
  fim da entrada para saber se cabe.
