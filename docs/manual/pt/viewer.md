# O visualizador

`V` abre o arquivo no visualizador (o Autoview, F7, o mostra ao lado da lista).
Do shell, `xy --view ARQUIVO` abre o visualizador num só arquivo, e `COMANDO | xy --view -` no que um comando escreve, sem moldura em volta do texto; os dois voltam ao shell quando o visualizador fecha (veja [A linha de comando](cli.md#um-arquivo-no-visualizador)).
Arquivos binários abrem em hexadecimal. Um arquivo grande no disco não é lido inteiro: o visualizador lê o que a tela mostra conforme ela anda (veja [Arquivos grandes](#arquivos-grandes)). O que não pode ser lido assim mostra só o começo, até o limite de tamanho.
Num link para uma pasta (uma junção, no Windows), `V` vai até essa pasta.
Planilhas, CSV, DBF, SQLite e Parquet abrem como tabela (veja [Tabelas](tables.md)).
Uma imagem PNG, JPEG, GIF, WebP ou BMP abre como figura (veja [Imagens](#imagens)).
Os quadrinhos e os PDFs abrem página a página (veja [Quadrinhos](#quadrinhos) e [PDF](#pdf)).

| Tecla | O que faz |
|---|---|
| ↑ ↓ PgUp PgDn Home End | rola verticalmente |
| ← → | rola horizontalmente |
| `H` | hexadecimal, a partir de qualquer outra visão; `H` de novo segue para o dump, depois, num arquivo que não é texto, para as sequências de texto dele (veja abaixo), e mais uma vez volta à visão em que o arquivo abriu. A linha de menu lista as outras visões do arquivo, cada uma com a sua tecla (numa árvore: `Hex Dump Text`); uma visão a que nenhuma tecla leva direto de onde você está aparece em minúsculas |
| `O` | próxima codificação (UTF-8, CP850, 1252, CP437, 1251, KOI8-R, UTF-16) |
| `C` | ativa ou desativa as cores de sintaxe |
| `W` | ativa ou desativa a quebra de linha automática |
| `#` ou `L` | ativa ou desativa os números de linha (no modo texto) |
| `2` `4` `8` | num texto, uma parada de tab a cada tantas colunas; `0` volta à que o Xylem tinha ao começar (8, ou o `-tN` de [`xy --view`](cli.md)). Fica valendo para os próximos textos, até o Xylem terminar |
| `g` ou `:` | pula para uma linha (um deslocamento de byte em hexadecimal, uma linha da grade no modo tabela), ou para uma parte do arquivo: `40%` vai a 40% do caminho |
| `I` | em hexadecimal, o [inspetor de dados](#o-inspetor-de-dados): os bytes sob um cursor como números e datas |
| `&` | mostra só as linhas que combinam, texto simples ou regex ([filtrar linhas](filter.md)); no modo tabela, o filtro SQL |
| Ctrl+B | uma linha de saída por registro ou linha mostrada ([Batch no visualizador](execute.md)) |
| `E` | edita o arquivo; de volta ao Xylem, o visualizador mostra o novo conteúdo na mesma posição (arquivos binários somente com um editor em [`[editors]`](execute.md)) |
| `D` | dump: 64 bytes por linha, cada um como um caractere de um codepage de um byte (`O` escolhe CP437, CP850, 1252, 1251 ou KOI8-R); `D` de novo volta. O `H` também chega ao dump, depois do hexadecimal |
| Ctrl+D | com Git ativo: mostra o que mudou desde o último commit, e volta ([Git](git.md)) |
| `T` | tabela ou texto, num arquivo que abriu como tabela; renderizado ou fonte, num arquivo Markdown. Do hexadecimal ou do dump, volta à tabela, à árvore, ao documento ou à figura; num arquivo sem nenhum desses, vai ao texto |
| `U` | na visão dos arquivos marcados (Ctrl+V): desmarca o arquivo |
| `P` | num arquivo de áudio ou num vídeo, toca-o dentro da moldura do Xylem ([Tocar áudio e vídeo](files.md#tocar-áudio-e-vídeo)); na visão dos arquivos marcados (Ctrl+V), o arquivo anterior |
| Alt+P | num vídeo, toca-o com o terminal inteiro |
| `m` | marca este lugar; `'` vai até a marca e marca onde você estava, e assim `'` de novo volta: dois lugares de um texto, a uma tecla um do outro. Não numa tabela nem numa figura |
| `y` ou Ctrl+Insert | copia o caminho do arquivo para a área de transferência |
| Esc ou `Q` | fecha |
| `V` ou Enter | fecham também, por serem as teclas que abrem o visualizador a partir da lista; com `xy --view` não fazem nada |

## Busca

**F** busca desde o início, **B** de trás para frente a
partir do fim, **/** (ou `S`) a partir da página atual e **\\** para trás a
partir dela; **Space** continua na mesma direção, **+** e **-** escolhem a
direção. A ocorrência é destacada. No prompt de busca, **F2** alterna a
diferenciação de maiúsculas e minúsculas (ao ignorar maiúsculas/minúsculas,
isso vale também para letras acentuadas: `AÇÃO` encontra `ação`) e **F4** passa por
texto, expressão regular e hexadecimal (pares de bytes como `4d 5a`). Um `*` no meio do termo
corresponde a qualquer trecho na mesma linha (`error*disk`).

**Uma expressão regular** encontra `INV-\d{6}` ou `ERROR .* timeout`, com a sintaxe
do [filtro de linhas](filter.md#expressões-regulares); **F1** no prompt a mostra.

- **`^` e `$`** são o começo e o fim de uma linha, e uma ocorrência fica numa linha
  só.
- **Maiúsculas e minúsculas** são ignoradas, a menos que **F2** diga o contrário; os
  acentos não são ignorados aqui.
- **Uma ocorrência de nada** não é uma ocorrência: `x*` só encontra onde há um `x`.
- **Em hex e em dump** ela procura nos bytes do arquivo. Para bytes exatos há o modo
  hexadecimal: `.` não corresponde a um byte que não seja UTF-8 válido.
- **Uma expressão errada** é recusada com o motivo, e uma que ocuparia mais de 4 MiB
  compilada é `too big`.
- **Ctrl+S** (os arquivos marcados) não tem expressão regular: lá o mesmo texto é
  lido como termos simples.
- **Num arquivo de mais de 16 MiB**, lido conforme a tela se move, uma ocorrência de
  mais de 64 KiB pode não ser encontrada onde dois dos blocos lidos se juntam.

**F3** inverte a direção da busca, e assim o F sozinho faz o que o B faz: para a frente desde o início ou para trás desde o fim.

## O que um programa escreveu para um terminal

Um texto com as sequências que um programa escreve para um terminal (`ls --color`, `git log --color`, uma sessão gravada) ou para uma impressora (uma página de manual) é mostrado como o terminal o mostraria, e nunca como veio:

- **As cores** (`ESC [31m`) aparecem como cores, e as sequências delas saem do texto.
- **Negrito e sublinhado** aparecem como duas cores, já que uma linha do visualizador leva uma cor e nada mais: o `ESC [1m` e o `ESC [4m` de um terminal, e as letras batidas duas vezes com um backspace de uma página de manual (`N←N` é um `N` em negrito, `_←N` um sublinhado). O texto que tem cor própria fica com ela.
- **Qualquer outra sequência é descartada**, pois poderia mover o cursor ou escrever na área de transferência (OSC 52), e o cabeçalho as conta, como em `[ANSI: 3 removed]`.
- **`H`** ainda mostra os bytes como são, e uma busca olha o texto sem as sequências.
- **Num arquivo acima de 16 MiB**, lido por uma janela, as sequências aparecem como `·`, como em qualquer texto.

O rodapé diz `Terminal`. Um [log](#logs) recebe isso e as cores dos níveis; um patch fica com as cores dele.

## Cores de sintaxe

Código-fonte e scripts são coloridos em cerca de 150 linguagens (Rust, Python,
shell, C, JavaScript, SQL, YAML, Markdown...), reconhecidas pela extensão, pelo
nome (`Makefile`) ou pela primeira linha (`#!/bin/bash`). O padrão é
`syntax_highlight` (página 2 da [configuração](configuration.md)). As cores
permanecem legíveis sobre o fundo do tema atual, e apenas as primeiras 20.000
linhas são coloridas, e nenhuma linha com mais de 10.000 caracteres, para que
arquivos enormes nunca deixem o visualizador lento.

## Markdown renderizado

Arquivos `.md` e `.markdown` abrem renderizados, também no Autoview, dentro de arquivos compactados e comprimidos (`x.md.gz`), e a moldura diz `RENDERED`. `T` mostra a fonte no mesmo lugar, e volta; `H` passa por renderizado, hexadecimal e dump.

Você vê títulos, negrito, itálico, riscado, código, blocos de código com cores de sintaxe (`C` as desliga), listas aninhadas e numeradas, listas de tarefas (`[x]`), citações, linhas horizontais e tabelas. Nada é baixado, e um link não abre nada além de outro arquivo Markdown ao lado (abaixo):

- Um link mostra o endereço real ao lado do texto, como em `seguro <https://example.com>`, para que o texto não se passe por outro endereço.
- Uma imagem é uma linha de texto: `[image] legenda <foto.png>`.
- Um diagrama Mermaid é um bloco de código com o rótulo `mermaid`.
- HTML e comentários HTML continuam visíveis como texto.
- O bloco YAML no início de um arquivo é um bloco de código com o rótulo `yaml`.

O texto sempre cabe na janela, então `W` não faz nada aqui; ← → alcançam as colunas de uma tabela larga demais. A busca olha o texto da tela, incluindo os endereços, e encontra uma frase que continua na linha seguinte. `g` e `#` contam as linhas da fonte. Ctrl+B age sobre as linhas da fonte, todas elas. `&` passa para o modo texto e filtra lá.

Um arquivo acima de 8 MiB abre na fonte, com um aviso. A renderização também para no limite de tempo (3 s, 100 ms no Autoview) ou no seu limite de memória, e o cabeçalho então diz `(rendered only the start)`. Uma tabela mostra no máximo 256 colunas. Caracteres de controle aparecem como `·`, inclusive os escritos como entidades, como `&#27;`.

**Seguir um link.** Com V, um link para um título do mesmo arquivo (`#install`), para outro arquivo Markdown por um caminho relativo (`setup.md`, `docs/setup.md`) ou para os dois (`setup.md#install`) pode ser seguido. **Tab** e **Shift+Tab** escolhem o próximo ou o anterior, e **Enter** segue o escolhido; sem link escolhido na tela, Enter fecha o visualizador, como antes. O outro arquivo abre no mesmo visualizador, renderizado, no título que o link nomeia, ou no início. Um título tem o nome que o GitHub lhe dá: minúsculas, espaços como `-`, sem a outra pontuação, então `## Setup (Linux)` é `#setup-linux`, e um segundo título com o mesmo nome é `#setup-linux-1`. **Backspace** volta para onde você estava, por até 1.000 links. Com o mouse ligado, um clique num link o segue, e um clique em `Backspace` no rodapé volta; os botões laterais do mouse (voltar, avançar) não chegam ao Xylem. O rodapé mostra `Tab link` quando há links, `Enter follow` quando um está escolhido na tela e `Backspace back` quando há para onde voltar.

Um arquivo Markdown é tratado como hostil, e um link nunca abre, executa ou baixa outra coisa. Estes nunca são seguidos e aparecem como antes, com o endereço ao lado do texto:

- um link com esquema: `https:`, `http:`, `file:`, `mailto:`, qualquer outro;
- um caminho absoluto (`/etc/x.md`, `//host/x.md`, `C:/x.md`), um caminho com `\`, `?` ou um caractere de controle;
- um arquivo cujo nome não termina em `.md` ou `.markdown`, inclusive um cujo nome real não termina (um link `x.md` que é um link simbólico para `x.txt`);
- um caminho que sai da pasta do primeiro arquivo aberto: por `..` acima dela ou por um link simbólico; vale o caminho real;
- uma pasta, um dispositivo ou qualquer coisa que não seja um arquivo comum, e um arquivo acima de 8 MiB (o limite da renderização) ou que não renderiza;
- dentro de um arquivo compactado ou numa máquina remota, um link para outro arquivo: ali só se seguem links para um título do mesmo arquivo.

Um link que não pode ser seguido diz por quê no aviso, e a vista fica onde está. O Autoview (F7) não segue nenhum link.

O próprio Markdown esconde algumas coisas: definições de link que nada usa e células de tabela além das colunas do cabeçalho. Para ver tudo, `T` mostra a fonte. Itálico e riscado dependem do terminal e da fonte, por isso também têm cor própria.

## JSON, YAML e TOML

Um `.json` (também `.geojson`, `.har`, `.webmanifest`, e `.jsonc` e `.json5`, com comentários e vírgula sobrando), um `.yaml` ou `.yml` e um `.toml` (também o `Cargo.lock`) abrem como uma árvore que se dobra, e a moldura diz `TREE: JSON`. Um arquivo minificado numa linha só fica tão legível quanto qualquer outro. Uma árvore de até 2.000 nós abre toda aberta; uma maior mostra o primeiro nível.

| Tecla | Ação |
|---|---|
| ↑ ↓ PgUp PgDn Home End | move o cursor |
| → | abre o nó (de novo: entra nele) |
| ← | fecha o nó, ou vai ao de cima |
| `Enter` | abre ou fecha o nó |
| `*` | abre tudo abaixo do nó |
| `k` | copia o caminho do nó: `.servers[2].name` em JSON, `servers.2.name` em YAML e TOML. Uma chave com fim de linha, caractere de controle ou de direção do texto vai entre aspas, com esses caracteres escapados (`\n`, `\u202e`), para que colar o caminho num shell nunca execute uma linha dele |
| `c` | copia o valor do nó. Um texto, um número ou outro valor simples é copiado como está, o texto sem as aspas. Um objeto ou uma lista é copiado como JSON, qualquer que seja o formato do arquivo: em YAML e TOML, um valor que o JSON não sabe escrever (uma data, `1_000`, um alias) vira texto, e âncoras e tags ficam de fora. Um texto com fim de linha, caractere de controle ou de direção do texto é copiado entre aspas, com esses caracteres escapados. Um texto longo é copiado inteiro: a árvore guarda os primeiros 4.096 caracteres, e o arquivo é lido de novo para o resto. Dentro de um objeto ou de uma lista copiados como JSON, um texto continua cortado em 4.096 caracteres, e a nota avisa. Um valor ou um nó com mais de 1 MiB não é copiado |

O rodapé mostra o caminho do nó sob o cursor. A busca (`F`, `B`, `/`) olha chaves e valores, também dentro de nós fechados, e abre o caminho até o que achou. Ela também acha uma chave com o seu valor como a linha os mostra: `voted: false`, `label: "1"`. `T` mostra o texto na linha do nó, e volta; `H` passa por árvore, hexadecimal e dump. `&`, `g`, `#` e Ctrl+B agem sobre as linhas do texto.

- Um nó fechado diz o que tem: `{12 keys}`, `[340 items]`.
- Um número aparece como o arquivo o escreve: `12345678901234567890` continua assim, e `1_000` no TOML também.
- Uma string mostra a quebra de linha como `↵`.
- Uma chave que aparece duas vezes no mesmo objeto é mostrada duas vezes, marcada `dup key`, e o cabeçalho conta quantas são. Os programas discordam sobre qual das duas vale, o que pode esconder um valor numa revisão.
- Uma âncora de YAML aparece como `&a1` e um alias como `*a1`: o alias nunca é expandido, então um arquivo feito para se multiplicar (um "billion laughs") não custa mais que o seu texto. Uma tag (`!Ref`) aparece antes do valor. Vários documentos ficam sob uma raiz, como `document 1`, `document 2`...

Um arquivo inválido, ou aninhado mais fundo que 512 níveis, abre como texto, e o aviso diz por quê e em que linha. A árvore é montada com o arquivo inteiro: um acima do limite de leitura abre como texto. A árvore também para em 2.000.000 de nós (cerca de 170 MiB de memória) ou quando montá-la demora demais; ela então tem só o começo do arquivo, e o cabeçalho diz `(tree of the start only)`. `T` continua mostrando o texto todo.

## Notebooks do Jupyter

Um `.ipynb` abre renderizado, célula por célula, e a moldura diz `RENDERED`. No alto: o kernel e quantas células há de cada tipo.

- Uma célula Markdown é renderizada como um arquivo Markdown.
- Uma célula de código mostra `In [n]:` e o código, com as cores da linguagem do notebook.
- As saídas vêm depois, marcadas `Out [n]:`: o texto de um stream (`stderr:` quando são os erros), o texto de um resultado (ou o Markdown dele, renderizado) e um erro com o seu traceback, sem os códigos ANSI do traceback.
- Uma saída de imagem, HTML, JavaScript, SVG ou LaTeX é uma linha que diz o que é e o tamanho, como `[image/png, 34 KiB: not shown]`. Nada num notebook é executado: nem o código, nem os scripts das saídas, nem os widgets.
- Uma célula raw aparece como está.

`T` mostra o JSON do notebook, e `H` os bytes. Um arquivo que não é um notebook que o viewer consiga ler (JSON quebrado, formato desconhecido) abre na fonte, com um aviso. O formato 3 (com worksheets) também é lido.

## Documentos do Office

Arquivos do Word (`.docx`, `.docm`, `.dotx`), de texto OpenDocument (`.odt`), do PowerPoint (`.pptx`, `.pptm`) e do Impress (`.odp`) abrem como documento: títulos, parágrafos, listas, tabelas, negrito, itálico e links, com o endereço real de cada link. Uma apresentação mostra cada slide sob `Slide n`, com as notas do apresentador depois. Notas de rodapé e comentários, com os autores, vêm no fim. Uma imagem é uma linha, como `[image: media/image1.png]`. O texto de um documento nunca é lido como Markdown.

Antes do texto, um bloco diz o que o documento traz além dele, já que muito disso não aparece no programa que o fez:

- quem o escreveu, quem o salvou por último, quando e com quê;
- `Contains macros`, quando tem. Elas nunca são lidas nem executadas;
- `Fetches from outside when it opens`: um modelo remoto, um objeto OLE ou um frame que apontam para fora do arquivo, com os endereços. Um modelo remoto é como ataques como o Follina (CVE-2022-30190) chegaram. Nada é baixado aqui;
- os objetos embutidos, por nome e tamanho, e quantos outros links externos há;
- revisões: o texto inserido aparece como `[inserted: ...]` e o apagado como `[deleted: ...]`, porque o que foi apagado costuma ser o que interessa;
- texto oculto (`[hidden: ...]`), texto branco e texto de um ponto (`[invisible: ...]`), e slides ocultos.

`H` mostra os bytes, e volta; `T` diz que o documento não tem texto próprio. Cada parte do arquivo é descomprimida só até um limite (64 MiB cada, 256 MiB no total; 4 MiB no Autoview), e o cabeçalho diz quando o documento foi cortado. Uma parte XML com DTD, ou aninhada mais fundo que 256 níveis, é recusada. Os antigos `.doc` e `.ppt` abrem em hexadecimal, como antes.

## Ebooks

EPUB (`.epub`, versões 2 e 3), FictionBook (`.fb2`, e `.fb2.zip` com um único livro dentro) e Mobipocket (`.mobi`, `.azw`, `.prc`; veja [Mobipocket](#mobipocket)) abrem como um livro para ler. Num terminal que desenha figuras as imagens de um livro aparecem na página: uma pequena (uma fórmula) dentro da sua linha, uma maior como figura entre os parágrafos. Nos outros terminais uma imagem é uma linha do texto, como `[image: cover.jpg]`. `A` abre sozinha a imagem da página (veja [as imagens de um livro](#as-imagens-de-um-livro)).

**O livro.** Ele abre numa folha de rosto: o título, o autor, quem o publicou e quando, quantos capítulos e palavras tem, e o que o relatório aponta, se houver algo. O texto é uma coluna no meio da janela (70 células por padrão), com os parágrafos recuados como num livro impresso e o título de cada capítulo centralizado sob um ornamento. Uma quebra entre cenas (`* * *`) é desenhada como tal. O rodapé diz o capítulo em que você está, quanto já andou no livro, e o tempo que falta no capítulo e no livro.

| Tecla | O que faz |
|---|---|
| Space, PgDn | a próxima página (PgUp a anterior) |
| `]` `[` | o próximo ou o anterior capítulo |
| Tab | o sumário: ↑↓ escolhem, letras estreitam a lista, Enter vai, Esc fecha; Backspace depois volta para onde você estava |
| Enter | as notas chamadas na página, num quadro: ↑↓ o rolam, qualquer outra tecla o fecha |
| `A` | a imagem da página, como figura; Esc volta ao livro |
| `g` | vai para uma linha, ou para uma parte do livro: `40%` |
| `R` | lembra onde o livro parou; `R` de novo esquece o livro |
| `I` | o relatório do arquivo, e de volta ao livro |
| `Z` | só o texto, sem a moldura e o rodapé; Esc volta |
| `/` `\` | busca para a frente ou para trás; `+` e `-` vão à próxima ou à anterior ocorrência (Space aqui vira a página) |
| `J` | os parágrafos que uma conversão cortou em dois, juntados (ligado quando o livro abre); de novo, como o livro os tem |
| `T` | o livro em páginas, num terminal que desenha figuras (veja [Um livro em páginas](#um-livro-em-páginas)) |
| `H` | os bytes, e volta |
| Esc | fecha |

As notas de um livro (um `aside` de tipo footnote no EPUB, o corpo `notes` de um FB2) não ficam no texto: cada chamada é um sobrescrito (`¹`), e Enter mostra as notas chamadas na página. Um livro Mobipocket não guarda as notas à parte: nele uma chamada leva a um parágrafo do texto, e Enter mostra esse parágrafo. No relatório elas ficam onde o livro as tem.

### Um livro em páginas

Num terminal que desenha figuras, `V` num EPUB ou num livro Mobipocket o abre em páginas, compostas como num livro impresso: nas fontes e com as folhas de estilo do próprio livro (um livro Mobipocket não tem nem umas nem outras: é composto nas do Xylem, com o alinhamento, os recuos e os tamanhos que o seu texto pede), as linhas justificadas como o livro pede, as figuras, tabelas e listas no lugar. `T` vai para o texto descrito acima e volta, no mesmo lugar. Um FictionBook, um livro dentro de um arquivo comprimido ou de um pacote, e o Autoview continuam em texto.

| Tecla | O que faz |
|---|---|
| Space, PgDn, → | a próxima página (PgUp, ← a anterior) |
| Home, End | a primeira e a última página |
| Tab, `]` `[` | o sumário, e o próximo e o anterior capítulo, como num PDF |
| `/` `\`, `}` `{` | busca para a frente e para trás a partir da página na tela, e a próxima e a anterior ocorrência |
| um clique na chamada de uma nota | a nota, num quadro sobre a página |
| Enter | as notas chamadas nas páginas da tela |
| um clique num link | a página a que ele leva; Backspace volta |
| `+` `-` `0` | letra maior, menor, e de volta ao tamanho do texto do terminal |
| `Y` | as fontes do livro, a Noto Serif e as fontes de `book_fonts`, uma de cada vez |
| `J` | os parágrafos que uma conversão cortou em dois, juntados; de novo, como o livro os tem |
| `N` | noite: as cores invertidas |
| `T` | o texto; de novo, as páginas |
| `R`, `I` | lembra onde o livro parou, e o relatório, como no texto |
| Esc | fecha |

**A página.** A letra tem a altura de uma célula do terminal, vezes os passos de `+` e `-` (15% cada, de 50% a 300%). As margens têm duas vezes a letra, no máximo um oitavo da página. Quando o visor é mais largo que alto, duas páginas aparecem lado a lado (**Two pages side by side in comics**, `reader_spread`); uma página sozinha nunca é mais larga que quatro quintos da altura. As páginas são compostas de novo para outro tamanho do visor, outra letra, `Y` ou `J`, e a página na tela passa a ser a que tem o mesmo lugar no livro. `R` guarda o lugar como o texto o guarda: um livro lembrado nas páginas abre no texto no mesmo lugar, e o contrário também.

**O que é composto.** O CSS do livro (os seletores do CSS 2.1 e as propriedades da letra, do alinhamento, dos recuos, das margens, do `padding`, das quebras de página, dos marcadores de lista, e o `float` das imagens), depois da folha do próprio Xylem para o HTML:

- **Fontes:** as do `@font-face`, TTF, OTF, WOFF e WOFF2, as ofuscadas também. Uma família que o livro não traz é a Noto Serif, embutida no Xylem: nenhuma fonte do sistema é lida para um livro, então ele fica igual em qualquer máquina e pelo SSH.
- **Imagens:** uma figura fica centrada entre os parágrafos, uma imagem pequena entra na sua linha, e uma com `float` vai para o seu lado, com as linhas em volta. O tamanho vem dos pixels da imagem, ou de `width` e `height` do CSS ou do elemento; nunca mais larga que a coluna nem mais alta que a página.
- **Listas:** o marcador fica pendurado à esquerda da primeira linha do item: `disc`, `circle`, `square`, números, letras, algarismos romanos e gregos, ou nenhum, pelo `list-style-type` ou pelo atributo `type`; `start` e `value` são lidos.
- **Tabelas:** cada coluna tão larga quanto o conteúdo pede, repartida como num navegador quando a tabela é mais larga que a página; `colspan`, `rowspan` e `align` são lidos. Uma linha da tabela nunca é cortada entre duas páginas. Uma linha de uma célula só (as tabelas que uma conversão usa para arrumar a página) é composta como parágrafos. Bordas e fundos não são desenhados.
- **Hífens:** uma linha que o livro deixa quebrar dentro de uma palavra (um hífen opcional, `&shy;`) termina com um hífen, e o lugar dele é reservado. O Xylem não hifeniza nenhuma palavra por conta própria.
- **Parágrafos juntados:** um livro convertido de um PDF costuma cortar um parágrafo onde uma página do PDF acabava. Dois parágrafos do mesmo elemento e classe, com pelo menos 150 caracteres juntos, o primeiro sem terminar em `.` `!` `?` `:` ou `…` e o segundo começando com letra minúscula, são juntados, nas páginas e no texto. `J` desliga isso; o rodapé diz quantos foram juntados.

**`Y`, a fonte.** A opção `book_fonts`, só no [arquivo de configuração](configuration.md#o-arquivo-de-configuração), lista fontes para ler o livro: nomes de famílias, achados pelo `fc-match` (Linux e os BSDs), ou caminhos de arquivos `.ttf`, `.otf` e `.ttc`, no máximo 16 (`book_fonts = ["Literata", "~/fonts/Inter.ttf"]`). `Y` passa pelas fontes do próprio livro, pela Noto Serif e por cada fonte que pôde ser lida, e o rodapé diz o nome dela. Um nome que o `fc-match` não acha, ou um arquivo que não é fonte, fica de fora, e o rodapé diz `not found`. Pelo SSH, são as fontes do servidor.

**Outras escritas.** A Noto Serif tem as letras latinas, gregas e cirílicas. Quando um livro tem letras que nem as fontes dele nem a Noto Serif têm (devanágari, árabe, hebraico, tailandês, chinês, japonês, coreano e assim por diante, num livro que não traz fonte para elas, como um livro Mobipocket nunca traz), o Xylem pede ao `fc-match` uma fonte do sistema que tenha a mais usada delas, manda ao processo do livro e pergunta de novo, até 24 fontes de 32 MiB cada e 96 MiB ao todo. Uma fonte dessas é usada só nas letras que faltam às outras: o resto do livro é composto como antes, e um livro com fonte para toda letra não lê fonte nenhuma do sistema. A nota do `Y` diz quantas foram tomadas. Onde não há `fc-match` (Windows, macOS) ou não há fonte para uma escrita, essas letras aparecem como caixas vazias e o rodapé diz `Some letters of this book have no font on this system`; `T` mostra o texto, que o terminal desenha com as fontes dele.

**Busca, notas e links** são os de um PDF: a ocorrência fica marcada na página, e a busca não dá a volta no livro. As notas não são compostas nas páginas: um clique numa chamada mostra a nota, e Enter as notas chamadas na tela. Um link para outra parte do livro vai até lá; um endereço da internet só é mostrado (`Xylem opens no address`).

**Preso.** O livro é lido, composto e desenhado por um processo próprio, preso no Linux como o do PDF (veja [O que é lido, e os limites](#o-que-é-lido-e-os-limites)): ele lê o livro e as fontes que recebe, e devolve as páginas; qualquer outra chamada o para. As fontes de `book_fonts`, e as do sistema tomadas para outras escritas, são lidas pelo visor como bytes, sem olhar dentro, e interpretadas só nesse processo. As fontes de um livro são lidas dentro de tetos: 64 fontes, 16 MiB cada desempacotada e 64 MiB ao todo; o fluxo de um WOFF2 é lido só até o tamanho que ele declara. Se o processo para, o visor o começa de novo na mesma página, até três vezes, e depois volta ao texto, com a razão no rodapé.

**Ainda não:** um FictionBook em páginas, a hifenização por dicionário, as bordas e os fundos das tabelas, um texto num lado com `float`, e um link numa imagem.

### As imagens de um livro

**Na página.** Num terminal que desenha figuras (onde o `V` desenha [imagens](#imagens) com os gráficos do terminal), o livro mostra as suas imagens onde as tem, num EPUB, num FictionBook e num livro Mobipocket igualmente:

- **uma imagem pequena** (até 48 pixels de altura, como as fórmulas de um livro técnico) entra na sua linha, da altura da linha, entre as palavras em volta. Uma que é tinta escura sobre fundo claro, sem cor, é desenhada na cor do texto, então uma fórmula se lê como as palavras em qualquer tema;
- **uma imagem maior** é uma figura, um bloco só dela entre os parágrafos, em proporção ao texto e nunca mais larga que a coluna nem mais alta que a tela. Conforme a página rola, aparecem as linhas dela que estão na tela. Uma figura num título, num link ou em negrito sai num bloco próprio depois dele; uma numa célula de tabela (num EPUB) sai antes da tabela. No texto de um item de lista, ou numa célula de uma tabela de FictionBook, ela continua uma linha.

O tamanho de cada imagem vem dos seus próprios primeiros bytes (no máximo 64 KiB deles), nunca do que o livro diz: uma imagem cujo tamanho não pode ser lido continua uma linha. O terminal guarda no máximo 64 dessas imagens (32 MiB) de cada vez, e as decodificadas ocupam no máximo 64 MiB de memória; as que estão há mais tempo sem ser vistas saem primeiro. No Autoview, no tmux, em outros terminais, e com **Pictures inside the lines** desligado (**H** na página 5 do F12, `reader_pictures = false` no arquivo), o livro é texto e cada imagem uma linha, como antes; `A` abre cada uma de qualquer jeito.

**Sozinha.** `A` abre a primeira imagem cuja linha está na página. Ela toma o lugar do texto e é mostrada como qualquer [imagem](#imagens): inteira, desenhada pelo terminal num terminal que desenha figuras e em meios blocos nos outros. O cabeçalho diz que parte do livro ela é (`book.epub: OEBPS/images/fig1.png`; num FictionBook, o id do arquivo embutido nele, como `book.fb2: cover.jpg`; num livro Mobipocket, o número do seu registro, como `book.mobi: 214`), e o rodapé diz o formato e o tamanho dela e qual imagem do livro ela é: `PNG 800 x 600, RGBA  ·  3 of 12`.

| Tecla | O que faz |
|---|---|
| `]` `[`, Space | a próxima ou a anterior imagem do livro, na ordem do texto; uma que não pode ser mostrada é pulada |
| `+` `-` `0` `1`, setas, PgUp, PgDn | ampliam, reduzem e percorrem a figura, como em qualquer imagem |
| Esc | volta ao livro, onde ele estava |

No relatório (`I`), o Tab também para na linha de cada imagem, e o Enter a abre.

- **Nada é buscado.** Uma imagem cujo endereço está na internet nunca é pedida: a nota diz `This picture is on the internet: not fetched`, e o relatório as conta (`Images: 12 (2 from outside, not fetched)`). Um endereço só é tomado como o nome de uma parte do próprio livro.
- **O que identifica uma imagem** são os seus primeiros bytes, nunca o nome nem o que o livro diz dela. Uma parte que não é uma imagem PNG, JPEG, GIF, WebP ou BMP não é mostrada (`Not a picture Xylem reads`): um desenho SVG, ou uma imagem que um livro com DRM guarda cifrada.
- **Limites:** uma parte é lida inteira ou não é lida, dentro do limite de uma parte de um livro (64 MiB), e decodificada dentro dos limites do `V` para imagens (64 milhões de pixels). Uma imagem fica na memória de cada vez. Um FictionBook guarda as suas imagens como texto dentro do seu único arquivo (base64): o arquivo é lido de novo para cada imagem, e uma que esteja além da parte do livro que é lida não é mostrada. Um livro Mobipocket guarda cada imagem como um registro do seu arquivo, que também é lido de novo para cada uma.
- **Enquanto ela é lida** o livro continua na tela; o Esc então fica no livro.
- Uma imagem escrita dentro da própria página (`data:`) continua uma linha. Um livro com mais de 10.000 imagens abre só as primeiras 10.000.
- Os bytes (`H`, `D`) são os do livro, então não são oferecidos sobre uma imagem: Esc primeiro.

**Lembrar onde você parou.** `R` lembra o livro: quando você o fecha, o Xylem guarda o capítulo e a linha em que você estava, e na próxima vez o livro abre ali, dizendo `Back at chapter 7 (R forgets this book)`. O rodapé de um livro lembrado começa com `[R]`. O livro é reconhecido pelo que ele diz ser (seu identificador) e pelo tamanho, não pelo nome, então um livro movido ou renomeado continua reconhecido, e outro arquivo com o mesmo nome é outro livro. `R` de novo esquece o livro e apaga o que foi guardado dele. Um livro em que você nunca apertou `R` não deixa nada para trás.

**O tempo gasto lendo** é guardado para os livros lembrados com `R`, se você o ligar (**E** na página 5 da [configuração](configuration.md#tempo-de-leitura)). A folha de rosto e o relatório então dizem há quanto tempo você lê o livro, em quantas sessões, até onde chegou e desde quando; o relatório lista as sessões. O rodapé mostra o tempo desta sessão.

**O relatório** (`I`) é o que o arquivo é antes do texto: o que o livro diz de si (título, autores, editora, idioma, data, identificador, assuntos, série, o programa que o fez), e o que ele traz além do texto, já que um livro de qualquer lugar é um arquivo de qualquer lugar:

- scripts: elementos `<script>`, `onload` e os outros atributos de evento, links `javascript:`, e as partes que um EPUB declara com scripts. Eles nunca são executados; um leitor que executa scripts os executaria;
- o que um leitor buscaria fora quando o livro abre: imagens, folhas de estilo, fontes e frames com um endereço na internet, listados. Buscá-los avisa a quem está lá que o livro foi aberto, e de onde. Nada é buscado aqui;
- formulários, frames e objetos embutidos, contados, e o número de links para fora;
- DRM: um EPUB cujos capítulos estão cifrados diz com quê (Adobe ADEPT, Readium LCP, Apple FairPlay) e não pode ser lido. Um livro Mobipocket com DRM diz que tem, e mostra o que diz de si mesmo e nada do seu texto. Fontes ofuscadas, comuns em livros vendidos sem DRM, são só contadas;
- num EPUB, as partes que o pacote lista mas o arquivo não tem, as que ele tem mas não lista, e endereços que sobem para fora do pacote;
- num FB2, os arquivos embutidos nele (quantos, de que tipos e de que tamanho), decodificados só quando o `A` abre um como imagem, e uma codificação declarada que o Xylem não conhece;
- num livro Mobipocket, as imagens que ele traz (quantas, de que tipos e de que tamanho), como o seu texto está comprimido, e uma página de código que o Xylem não conhece (o texto é então lido como UTF-8).

Depois vêm o sumário, como links (Tab e Enter os seguem), e o texto inteiro, com as notas onde o livro as tem.

**Ajustes** (página 5 da [configuração](configuration.md)): a largura da coluna (ou a janela inteira), parágrafos recuados e encostados ou separados por uma linha em branco, texto justificado, a velocidade de leitura com que o tempo que falta é contado, e as figuras na página. Com o Nerd Fonts ligado (**M** na página 2), os ornamentos são folhas, a barra de progresso é desenhada com os glifos da própria fonte, e o rodapé e o sumário ganham ícones.

**O que é lido.** Um FB2 é lido na codificação que declara (UTF-8, UTF-16, Windows-1251, KOI8-R e as outras do `O`), e `T` mostra o XML dele. Um EPUB é um ZIP: cada parte é descomprimida só até um limite (64 MiB cada, 256 MiB no total; 4 MiB no Autoview, que diz `V shows it as a book` quando um livro é maior), e um FB2 é lido até 64 MiB, e o relatório diz quando só o começo do livro foi lido. Nenhum DTD é lido ou buscado, um XML com entidades próprias é recusado, o texto nunca entra como Markdown, e os endereços de um livro são tomados só como nomes das suas próprias partes, nunca como caminhos no disco. Os quadrinhos e os PDFs têm seções próprias: [Quadrinhos](#quadrinhos) e [PDF](#pdf).

### Mobipocket

Um livro Mobipocket (`.mobi`, `.azw`, `.prc`: o formato antigo do Kindle) abre como os outros livros, com a página de rosto, o relatório, o sumário, `R` e o tempo de leitura. O que diz que é um são o nome e os primeiros bytes (um banco de dados Palm de tipo `BOOKMOBI`); um `.prc` que é um programa do Palm continua sendo bytes.

- **Os capítulos** são o que o livro põe entre as suas quebras de página; uma quebra de página sem nada depois não faz capítulo. Um capítulo leva o nome do cabeçalho com que começa; senão, o da linha do sumário que leva ao seu começo; senão, o da sua primeira linha, quando ela é curta e está em destaque (negrito, centralizada ou em letra grande), como os livros feitos num processador de texto têm os seus títulos; senão, `Chapter 7`.
- **O sumário** é o do próprio livro, quando ele diz onde está: cada linha dele que é um link vira uma entrada, e uma lista dentro de outra é um nível mais fundo. Uma página com menos de três links não é tomada como sumário. Um livro sem essa página fica com a lista dos seus capítulos.
- **Os links** deste formato dizem um byte do texto, não um lugar com nome. Cada um leva à linha em que esse byte está: o cabeçalho, quando aponta para um, senão o parágrafo que começa ali.
- **O texto** é lido como Windows-1252 ou UTF-8, conforme o livro diz, cru ou com a compressão PalmDOC, até 64 MiB (4 MiB no Autoview). É HTML de um tipo antigo, lido como um navegador leria: nada precisa fechar, e nada nele é executado ou buscado.
- **`T`** vai das páginas para o texto e volta onde o livro está em páginas; nos outros terminais não tem o que mostrar, já que o arquivo não é texto; `H` mostra os bytes. `J` (juntar parágrafos cortados) não é oferecido.

**Não é lido**, e isso é dito na página de rosto e no relatório, junto com o que o livro diz de si mesmo (título, autor, editora):

- um livro com DRM, que é o caso da maioria dos comprados;
- um texto comprimido com HUFF/CDIC, que alguns livros feitos para venda usam;
- um livro que é só Kindle Format 8 (`.azw3`). Um arquivo que traz uma cópia antiga e outra em Kindle Format 8 é lido pela cópia antiga, e o relatório avisa.

**O arquivo é hostil**, como qualquer outro. O formato só é conhecido pelo que as pessoas descobriram desmontando livros, então cada posição e cada tamanho que o arquivo dá é conferido contra o arquivo antes de ser usado: um registro que começaria fora do arquivo, ou antes da lista de registros, não é lido; o que é descomprimido nunca passa do limite do texto, diga o livro o que disser; uma cópia no texto comprimido nunca alcança antes do seu próprio registro; e o limite de tempo do visualizador interrompe um livro que demora demais. Uma imagem é um registro depois do texto e nenhum outro, mostrado só se os seus primeiros bytes forem os de uma imagem.

## Norton Guides

Um Norton Guide ou um guia do Expert Help (`.ng`), a ajuda em hipertexto do DOS e do Clipper, abre uma tela por vez, como o leitor dele fazia. Um arquivo precisa do nome `.ng` e da assinatura do guia; qualquer outro abre como antes.

- **A primeira tela:** o título e os créditos do guia, o que o fez, e os seus menus, cada item um link.
- **Uma entrada:** uma só na tela, sob o caminho que leva a ela (`Language › Classes › TBrowse`). Uma entrada de lista mostra suas linhas, cada uma um link; uma entrada de texto mostra o texto com o layout do guia, e depois seus links de see-also. Um link que não aponta para nada diz `(broken link)`.

**Percorrer o guia.** O primeiro link de uma tela já vem escolhido. **Tab** e **Shift+Tab** escolhem o próximo ou o anterior; **Enter** vai à entrada a que ele leva. **]** e **[** vão à entrada seguinte e à anterior (as que a entrada nomeia, senão as vizinhas no arquivo). **Backspace** volta para onde você estava, por até 1.000 telas; sem ter para onde voltar, sobe, para a lista acima da entrada e depois para a primeira tela. Com o mouse ligado, um clique num link o segue, e um clique em `Backspace` no rodapé volta. Num guia, Enter nunca fecha o visualizador: o Esc fecha. O rodapé diz onde você está: `Entry 25 of 59`.

**Buscar.** Uma busca (`/`) olha o guia inteiro: sem mais nada na tela, segue pelas outras telas, em ordem, e mostra a primeira que tem o que se procura. Do começo ou do fim, parte da primeira ou da última tela. Backspace volta para onde a busca começou.

**A aparência.** Negrito, sublinhado e inverso são os do terminal. As cores de DOS de um guia não são enviadas ao terminal: cada uma vira a cor do tema que corresponde ao seu matiz (verde, ciano, vermelho, magenta, amarelo), em negrito quando é uma cor clara; texto sobre fundo colorido fica em inverso naquela cor. As linhas de um menu e de uma lista aparecem como o guia as escreveu, e a escolhida fica em destaque. Os caracteres do guia são da página de código 437, com os glifos que o DOS desenhava para os bytes 1 a 31 (`☺ ♥ ► ▲`); nada num guia chega ao terminal como caractere de controle.

Um guia é uma teia de deslocamentos que podem mentir: cada um é conferido contra o arquivo, cada contagem contra o seu próprio registro, e os espaços em que uma linha se expande têm um limite. O que está errado num guia é listado na primeira tela, em "Problems in this guide", e o resto aparece mesmo assim. Um guia é lido inteiro, até 64 MiB; `H` mostra os bytes.

O formato é conhecido graças a Dave Pearson, que o decifrou nos anos 1990 e mantém os Norton Guides legíveis desde então: <https://www.davep.org/norton-guides/>. O leitor do Xylem é código próprio, escrito a partir da descrição que ele fez do formato; não inclui código dos leitores dele.

## Imagens

`V` numa imagem PNG, JPEG, GIF, WebP ou BMP mostra a figura, inteira e com as suas proporções, no meio da tela. O cabeçalho diz o formato, o tamanho em pixels e o tipo de cor: `PNG 800 x 600, RGBA`.

Num terminal que desenha figuras a figura é desenhada pelo próprio terminal, com os pixels da tela: um diagrama ou uma captura de tela fica tão nítido quanto num visualizador de imagens, e o texto que está nele pode ser lido. Uma imagem maior que o visualizador é reduzida para caber; uma menor aparece no seu próprio tamanho, nunca ampliada. Funciona também por ssh, porque o terminal que desenha é o que está na sua frente.

**Quais terminais desenham figuras.** O Xylem usa um de três caminhos, o primeiro que o terminal tiver:

| Caminho | Terminais | O que dá |
|---|---|---|
| Protocolo do Kitty | Kitty, Ghostty, [Noctty](windows.md#figuras-o-noctty) (Windows) | todas as cores; o terminal guarda a figura |
| Protocolo do iTerm2 | iTerm2, WezTerm, mintty | todas as cores; a figura é enviada de novo quando muda |
| Sixel | Windows Terminal 1.22 ou mais novo, foot, xterm iniciado com `-ti vt340`, mlterm | 256 cores por figura; enviada de novo quando muda |

O protocolo do Kitty só é usado nos terminais da sua linha, reconhecidos pelo `TERM`. Os outros dois são usados em qualquer terminal que diga ter um deles quando o Xylem pergunta, seja qual for o nome: um terminal fora da tabela também pode desenhar figuras. O Konsole, o Warp e o Contour dizem ter um e ficam nos meios blocos: deixam marcas na tela quando a figura muda. No Windows Terminal a figura fica menos nítida que no Kitty quando a fonte é grande: o terminal mede o Sixel em células de 10 por 20 pixels e o estica para as suas. `xy --graphics` mostra o que o terminal responde e o caminho escolhido.

Em qualquer outro terminal, no tmux e no terminal de dentro do Xylem, a figura é desenhada com caracteres de meio bloco, dois pixels por célula. Uma tela de 200 por 60 células mostra então 200 por 120 pixels: o bastante para saber o que a imagem é, não para ver os detalhes. Uma figura menor que a tela cresce um número inteiro de vezes, cada pixel um quadrado.

**Figuras no visualizador** (**S** na página 2 do F12, `pictures` no arquivo) escolhe: `auto` usa os gráficos do terminal onde ele os tem, `blocks` desenha sempre em meios blocos e nunca pergunta ao terminal o que ele tem. A página de informações (`?`) diz, em Pictures, qual está em uso e por quê. O Xylem pergunta ao terminal uma vez, ao iniciar, e espera no máximo um segundo pela resposta (um terminal rápido responde na hora).

**Nomear o caminho.** No arquivo, `pictures` também aceita `"kitty"`, `"iterm2"` e `"sixel"`: esse caminho é usado, diga o terminal o que disser. Serve para um terminal que tem um deles e não avisa: o terminal do VS Code desenha Sixel com `terminal.integrated.enableImages` ligado, e não o lista.

**Blocos mais finos.** `blocks` no arquivo escolhe os caracteres de uma figura desenhada sem os gráficos do terminal: `"half"` (o padrão), `"sextants"` (dois por três bloquinhos por célula) ou `"octants"` (dois por quatro). Os mais finos mostram melhor as formas e pior as cores, porque uma célula continua com só duas cores: bons para desenhos e diagramas, não para fotos. Pedem um terminal que desenhe esses caracteres por conta própria (octantes: Kitty, Ghostty, foot, GNOME Terminal; sextantes: também Alacritty, WezTerm, Windows Terminal 1.25); nos outros eles vêm da fonte, que pode não os ter.

**Comprimida onde é seguro.** O Xylem também pergunta ao terminal o nome e a versão dele, e decide por essa resposta, não pelo `TERM`. Para o Kitty, e para o Ghostty a partir do 1.4.0, os pixels vão comprimidos (zlib), o que pesa muito menos por ssh: uma figura de 1500 por 900 pixels tem cerca de 7 MiB sem compressão. O Ghostty antes do 1.4.0 podia travar com uma figura comprimida (corrigido no 1.4.0), então recebe as figuras sem compressão, assim como uma versão de desenvolvimento do 1.4.0 ou um terminal que não diz a sua versão. A página de informações diz `compressed` quando elas vão assim.

- **O que identifica uma imagem:** os seus primeiros bytes, nunca o nome. Uma imagem com a extensão errada abre como figura, e um `.png` que não é PNG abre como o que for.
- **`+` e `-`** ampliam e reduzem a figura, uma vez e meia a cada toque; o `-` para no tamanho que a mostra inteira. **`1`** a mostra no tamanho real, um pixel da imagem para cada pixel da tela (em meios blocos, para cada metade de uma célula), que é como se lê o texto de um diagrama grande. **`0`** volta a ajustá-la inteira. O rodapé diz o tamanho em porcentagem.
- **As setas** percorrem uma figura que não cabe, um quarto do que aparece de cada vez, e PgUp e PgDn quase uma tela inteira. Elas param nas bordas.
- **Uma imagem grande ampliada:** o visualizador guarda uma cópia menor de uma imagem maior que a tela. Na primeira vez em que ela é ampliada a cópia aparece na hora, a imagem inteira é lida enquanto isso e depois toma o lugar dela, nítida. Ela fica na memória enquanto o visualizador está aberto.
- **`H`** mostra os bytes, `H` de novo o dump, depois as sequências de texto do arquivo, e mais uma vez a figura. `D` vai ao dump e volta. Uma figura não tem texto, então `T` só volta a ela a partir dos bytes.
- **Enquanto é lida:** a imagem é decodificada em segundo plano e os seus bytes aparecem nesse meio-tempo (no Autoview, um quadro vazio). Todas as teclas funcionam, e Esc fecha o visualizador na hora.
- **GIF e WebP animados:** só o primeiro quadro, e o cabeçalho diz isso (`frame 1 of 12`).
- **Uma foto tirada com a câmera virada** aparece na posição certa, pelo que a câmera gravou nela.
- **As partes transparentes** mostram a tela que está atrás da figura.
- **Dentro de um arquivo compactado ou numa máquina remota** funciona do mesmo jeito.

A imagem é lida pelo próprio Xylem, sem nenhum programa de fora. O que vai para o terminal são os pixels que o Xylem decodificou, nunca o arquivo nem o seu caminho. Ela é decodificada num processo próprio (`xy --image-worker`), um para cada imagem, com um teto de memória; no Linux esse processo fica preso como o do PDF e não abre arquivo nenhum, porque os bytes da imagem são enviados a ele. O que volta é conferido contra os limites pedidos. Se o processo termina mal (sem memória, interrompido), os bytes ficam e a nota diz por quê, e Esc ou o cursor em outro arquivo o encerram. O tamanho é lido primeiro: uma imagem com mais de 64 milhões de pixels, ou um arquivo com mais de 256 MiB, não é decodificada, e a nota diz por quê. Uma imagem que não pode ser lida fica como os seus bytes. Um PNG que foi convertido como se fosse texto (cada CR LF virou LF, como faz um checkout ou um commit do Git com os atributos errados, ou o contrário) é reconhecido pela assinatura, que existe para isso: a nota diz o que houve, e o tipo do arquivo na lista também. Um arquivo assim está danificado por inteiro e nenhum programa o lê; o caminho de volta é a cópia de antes da conversão.

- **O Autoview** (F7) mostra a figura de cada imagem por onde o cursor passa, e o quadro dele diz o formato e o tamanho. Ele decodifica menos que o `V`: uma imagem com mais de 8 milhões de pixels, ou um arquivo com mais de 16 MiB, mostra ali os seus bytes, e a nota diz por quê; o `V` a mostra.
- **Entre os arquivos marcados** (Ctrl+V), Espaço vai para o próximo arquivo, como o `N`, e `P` para o anterior: uma figura não tem o que procurar, e `+` e `-` são o zoom dela.

Arquivos SVG, HEIC, AVIF, TIFF e RAW de câmera não são lidos.

## Quadrinhos

`V` numa revista em quadrinhos (`.cbz`, `.cbr`, `.cb7` ou `.cbt`) a lê como se lê um quadrinho: uma página de cada vez ou duas lado a lado, quadro a quadro, na largura da tela, e lembra onde você parou. Num terminal que desenha figuras as páginas aparecem com todos os pixels; em qualquer outro terminal, em meios blocos. O que o arquivo é por dentro vem dos primeiros bytes, não do nome: um `.cbr` que é ZIP é lido como ZIP, e um `.cbz` que é RAR, como RAR.

| Tecla | O que faz |
|---|---|
| Espaço, PgDn | a página seguinte; numa página ampliada, desce por ela antes, e vira no fim; lendo quadro a quadro, o quadro seguinte |
| PgUp, Backspace | a página anterior; numa página ampliada, sobe por ela antes; lendo quadro a quadro, o quadro anterior |
| ← → | a página anterior e a seguinte, enquanto a página aparece inteira |
| Home, End | a primeira e a última página |
| `g` | uma página pelo número |
| `]` `[` | o quadro seguinte e o anterior, passando para a próxima página e voltando |
| `2` `4` `6` `8` | a página dividida em tantas partes, para `]` e `[` |
| `W` | a página na largura da tela |
| `+` `-` `1` | maior, menor, um pixel da página para um pixel da tela |
| `0` | a página inteira de novo |
| um arraste com o mouse | aquela parte da página sozinha, do maior tamanho que cabe; um clique, a página inteira |
| `R` | lembra onde a leitura para; de novo, esquece |
| `I` | o relatório da revista; de novo, as páginas |
| `M` | lê da direita para a esquerda (um mangá); de novo, da esquerda para a direita |
| Esc | fecha |

O rodapé diz onde você está: `page 3 of 24`, `pages 4–5 of 24`, `panel 2 of 7`, `part 3 of 6`; o cabeçalho, o nome da página dentro da revista.

### As páginas

- **As páginas** são as imagens da revista (JPEG, PNG, GIF, WebP, BMP), em ordem natural: `pagina2` antes de `pagina10`, pasta por pasta, sem diferença de maiúsculas. Arquivos ocultos, `__MACOSX` e `Thumbs.db` ficam de fora. Imagens em AVIF, JPEG XL, TIFF ou HEIC não são lidas, e um aviso diz quantas ficaram de fora.
- **As três páginas seguintes são lidas adiante** enquanto você lê a da tela, e as duas anteriores ficam guardadas, então a página costuma virar na hora. Com os gráficos do terminal, a página é guardada no tamanho inteiro e preparada no tamanho da tela em segundo plano, então virá-la e ampliá-la não pedem uma segunda leitura; uma página de mais de 24 milhões de pixels é guardada menor. As páginas guardadas ocupam no máximo 384 MiB. O Esc fecha o viewer na hora, seja o que for que esteja sendo lido.
- **Uma página que não pode ser mostrada** (não é imagem, está danificada, passa de 64 MiB) diz isso no aviso, e as outras páginas continuam sendo lidas.
- **Entre os arquivos marcados** (Ctrl+V), Espaço depois da última página vai para o arquivo seguinte.

### Na largura da tela, e o zoom

Uma página inteira na altura de um terminal tem letras pequenas demais para ler. **`W`** mostra a página na largura da tela, que é como um quadrinho se lê: Espaço desce pela página e vira no fim dela, e PgUp sobe e abre a página anterior pelo fim. O rodapé diz `width` e o tamanho em porcentagem. `W` de novo, ou `0`, mostra a página inteira.

**`+`** e **`-`** ampliam e reduzem, também a partir da largura, e as setas andam pela página. O zoom e a largura ficam de uma página para a outra; cada página nova abre no topo.

### Quadro a quadro

**`]`** mostra o quadro seguinte sozinho, do maior tamanho que cabe na tela, e **`[`** o anterior; depois do último quadro de uma página vem o primeiro da seguinte, e `[` volta do mesmo jeito. Os quadros são achados pelas calhas entre eles, as faixas lisas de papel que atravessam a página, e lidos da esquerda para a direita, de cima para baixo. O rodapé diz `panel 2 of 7`. Quando você lê quadro a quadro, **Espaço** e **PgDn** também vão ao quadro seguinte, e **PgUp** e **Backspace** voltam, então a revista inteira se lê só com o Espaço; `0`, `W` ou um arraste com o mouse voltam à leitura por páginas. Um clique mostra a página inteira para uma olhada, e `]`, `[` ou o Espaço seguem depois do quadro em que você estava.

Uma página com arte que vaza até as bordas, ou sem calhas que a atravessem, não tem quadros achados: aparece inteira com um aviso, e o próximo `]` segue em frente. Para essas páginas há dois caminhos:

- **Um arraste com o mouse** sobre a página marca uma parte, e essa parte aparece sozinha, sem nada da página em volta, do maior tamanho que cabe, na hora. As setas e o Espaço andam só dentro dela. Um clique, ou `0`, volta à página inteira, e virar a página também. Funciona em qualquer imagem do viewer, não só nos quadrinhos.
- **`2`, `4`, `6` e `8`** dividem a página numa grade de tantas partes iguais: `2` numa metade de cima e uma de baixo, `4` em 2 por 2, `6` em 3 linhas de 2, `8` em 4 linhas de 2. A primeira parte aparece na hora, e `]` e `[` as percorrem linha por linha, da esquerda para a direita, e seguem para a página seguinte. Cada parte avança um pouco sobre as vizinhas, então um balão cortado na borda aparece inteiro na parte seguinte. A grade fica de página em página, no lugar dos quadros achados, até que `0` mostre a página inteira e traga os quadros de volta. O rodapé diz `part 3 of 6`.

Por padrão, `]` vai direto do último quadro de uma página ao primeiro da seguinte. **Comics: ] and [ show a new page whole before its panels** (**K** na página 5 do F12, `comic_page_first` no arquivo) mostra antes cada página nova inteira, para vê-la antes de lê-la: depois do último quadro, `]` mostra a página seguinte inteira e o próximo `]` o primeiro quadro dela, e `[` volta do mesmo jeito.

### Duas páginas lado a lado

Quando o viewer é mais largo que alto, a revista aparece como a impressa aberta: a capa sozinha, depois as páginas 2 e 3, 4 e 5, a par à esquerda, porque um desenho muitas vezes atravessa as duas. Uma página mais larga que alta (uma página dupla) aparece sozinha no meio, como a capa, e a página seguinte começa um par novo; o mesmo vale para uma página que o `ComicInfo.xml` da revista marca como dupla. O rodapé diz `pages 4–5 of 24`.

- **Espaço, PgUp e as setas** viram duas páginas de cada vez, e `g` mostra o par que contém a página.
- **O zoom, o `W`, o mouse e a grade** tomam as duas páginas como uma imagem só, e **`]`** percorre os quadros da página da esquerda e depois os da direita. Uma página do par sem quadros achados conta como um quadro, a página inteira, então `]` a mostra sozinha antes de seguir; com uma grade, cada página é dividida.
- **Um viewer mais estreito** mostra uma página, a que estava à esquerda; um mais largo, de novo o par que a contém.
- **Que páginas vão juntas** depende de quais são duplas: o Xylem lê antes o começo de cada página para saber. Um 7z sólido descobre isso ao percorrê-lo, e um RAR ao ler cada página, então os pares depois de uma página dupla podem mudar quando o tamanho dela fica conhecido.

**Two pages side by side in comics** (**J** na página 5 do F12, `reader_spread` no arquivo) desliga isso: uma página de cada vez, seja qual for o tamanho do viewer.

### Um mangá, da direita para a esquerda

Um mangá se lê da direita para a esquerda: as páginas viram para a esquerda, a página lida primeiro fica à direita no par, e os quadros de uma linha se leem a partir da direita. Uma revista cujo `ComicInfo.xml` diz isso (`Manga` em `YesAndRightToLeft`) abre assim; para as muitas que não dizem nada, **`M`** lê a revista da direita para a esquerda, e `M` de novo da esquerda para a direita. O rodapé então diz `right to left`.

- **Os pares** são os mesmos (a capa sozinha, depois 2 e 3), com a página lida primeiro à direita.
- **`]` e `[`, Espaço e PgUp** seguem a ordem de leitura: de cima para baixo, e a partir da direita numa linha de quadros; em duas páginas, a da direita primeiro. A grade vai do mesmo jeito.
- **As setas se invertem:** ← vai para a página seguinte e → para a anterior, porque as páginas viram para a esquerda.
- **Guardado com `R`:** numa revista lembrada, o sentido escolhido com `M` fica guardado com a página dela e volta quando ela abre de novo. Numa não lembrada, vale até ela fechar.

### Onde você parou, e o relatório

**`R`** lembra onde a leitura da revista parou, como num livro: aberta de novo, ela volta àquela página (a não ser que você já tenha virado alguma), e `R` de novo a esquece. Com **Keep the time spent reading**, o tempo lido e as sessões também são guardados, e a revista fica marcada como terminada quando a última página aparece; uma revista não tem palavras, então não há velocidade nem tempo restante. Uma revista é reconhecida por um hash dos seus bytes e do seu tamanho, nunca pelo nome: movida ou renomeada, é a mesma revista. O nome dela, do `ComicInfo.xml` (a série e o número, ou o título), só é guardado com **Keep the titles of the books**. Tudo isso fica no `reading.toml`, junto com os livros (veja [Ebooks](#ebooks)).

**`I`** mostra um relatório da revista no lugar das páginas, e `I` de novo volta a elas:

- em que a revista está (ZIP, TAR, 7z, sólido ou não, ou RAR e o programa que o lê), quantas páginas tem e o que ficou de fora;
- a página na tela, o nome dela dentro da revista e o formato;
- o que é guardado da leitura, e o tempo lido;
- o que o `ComicInfo.xml` dela diz: título, série e número, volume, ano, roteirista, desenhista, editora e número de páginas. Um número de páginas que não bate com as páginas achadas é apontado, e também uma revista que diz que se lê da direita para a esquerda (um mangá). O relatório também diz em que sentido a revista é lida, e por quê.

As páginas que o `ComicInfo.xml` marca como duplas só contam quando ele lista tantas páginas quanto a revista tem, porque a ordem dele é a de quem o escreveu. Ele é lido como as partes de um livro: até 1 MiB, sem DTD e sem entidades próprias, só os campos acima, cada um cortado e sem caracteres de controle.

### No Autoview

O Autoview mostra a capa (a primeira página) como mostra qualquer imagem, dentro dos limites dele: até 16 MiB e 8 milhões de pixels, e só até onde uma prévia vai dentro do arquivo (64 MiB de outras entradas antes da capa, num 7z sólido). Uma capa maior, ou mais funda, diz `V shows it as a comic`, e uma revista em RAR também: o Autoview nunca roda o programa que a lê. As páginas só viram com `V`.

### O que é lido, e com que rapidez

Uma revista em ZIP, em TAR ou num 7z que não é sólido vai direto a cada página. Num 7z sólido (o padrão do 7-Zip) uma página só é alcançada descomprimindo as anteriores, então o Xylem percorre a revista uma vez, para a frente, e guarda as páginas por onde passa como estão no arquivo, até 256 MiB: seguir em frente é rápido, e voltar a uma página guardada também, mas um salto para longe espera as páginas antes dele, e voltar além do que está guardado lê a revista de novo desde o começo. Um TAR comprimido (`.tar.gz` e parecidos) não é lido como quadrinho.

Uma revista só é lida de um arquivo deste disco: uma dentro de um arquivo compactado ou numa máquina remota diz para copiá-la para cá antes, e o Autoview mostra os bytes dela. Como todo arquivo, ela é tratada como hostil: nada é extraído para o disco, os nomes dentro dela são só nomes de entradas, nunca caminhos, cada página é lida até 64 MiB e decodificada dentro dos limites das imagens do viewer, e todo texto que vem dela chega à tela sem caracteres de controle.

### Quadrinhos em RAR

Muitos arquivos `.cbz` são RAR por dentro, e os `.cbr` quase sempre são. O Xylem não lê RAR sozinho: não há leitor de RAR em Rust confiável, e o que existe, em C++, não é ligado ao Xylem. Um RAR só é lido por um programa que você indicar, um que aceite os comandos do 7-Zip: **Program that reads comics in RAR** (**I** na página 5 do F12, `rar_reader` no arquivo), por exemplo `7z`. Por padrão fica vazio, e então nenhum programa roda: o viewer diz que a revista está em RAR e onde indicar o programa, e mostra os bytes dela. O 7-Zip do Debian e do Ubuntu só lê RAR com o pacote `7zip-rar` (`sudo apt install 7zip-rar`); sem ele, o aviso diz isso.

O programa roda num processo próprio, sem entrada e com senha vazia, então nunca fica esperando você. O que ele entrega é lido até o limite de uma página, ele tem um minuto para responder, e é parado quando a página dele fica para trás. Os nomes que ele dá são tomados só como nomes de entradas da revista.

**Cada página roda o programa de novo**, que abre o RAR de novo, e num RAR sólido cada página descomprime todas as anteriores. As páginas seguintes são lidas enquanto você lê a da tela, então virá-las em ordem não espera; um salto para longe espera. Está aqui só porque o autor gosta muito de quadrinhos.

## PDF

`V` num PDF mostra as páginas dele como as de uma revista em quadrinhos, com o que um documento precisa além disso: o sumário, os rótulos das páginas, os links, a pesquisa em todo o texto, o texto sozinho, e as páginas giradas, sem as margens ou escuras. Um arquivo é PDF pelos primeiros bytes (`%PDF-` nos primeiros 1024), seja qual for o nome. Num terminal que desenha figuras as páginas aparecem com todos os pixels; em qualquer outro terminal, uma página de texto em meios blocos não se lê, então o PDF abre no texto, e `T` mostra as páginas.

| Tecla | O que faz |
|---|---|
| Space, PgDn | a página seguinte; numa página ampliada, desce por ela antes, e a seguinte no fim dela |
| PgUp, Backspace | a página anterior; numa página ampliada, sobe por ela antes. Logo depois de um salto (o sumário, um link, `g`), Backspace volta para onde você estava |
| ← → | a página anterior e a seguinte, com a página inteira na tela |
| Home, End | a primeira e a última página |
| `g` | uma página pelo número, pelo rótulo (`iv`, `A-3`) ou por uma fração do PDF (`40%`) |
| Tab | o sumário: ↑↓ escolhem, letras filtram a lista, Enter vai, Esc fecha |
| `]` `[` | o capítulo seguinte e o anterior |
| `/` `\` | pesquisa para a frente e para trás no PDF inteiro |
| `}` `{` | o resultado seguinte e o anterior |
| `T` | o texto do PDF; de novo, as páginas |
| `W` | a página na largura da tela |
| `+` `-` `1` | maior, menor, um pixel da página para um pixel da tela |
| `0` | a página inteira de novo |
| um arraste do mouse | aquela parte da página sozinha, do tamanho que couber; um clique, a página inteira |
| um clique num link | a página aonde ele leva |
| `>` `<` | as páginas giradas um quarto de volta no sentido do relógio, e de volta |
| `X` | as margens brancas cortadas; de novo, a página inteira |
| `N` | noite: as cores invertidas; de novo, como impresso |
| `M` | lê da direita para a esquerda; de novo, da esquerda para a direita |
| `R` | lembra onde a leitura parou; de novo, esquece |
| `I` | o relatório do PDF; de novo, as páginas |
| Esc | fecha |

O rodapé diz `page 4 of 320`, ou `page iv (4 of 320)` quando a página tem um rótulo diferente do número, `pages 4–5 of 320` em duas páginas, e o que estiver ligado: `width`, o tamanho em porcentagem, `turned 90°`, `margins cut`, `night`.

### As páginas

- **Cada página é desenhada no tamanho em que aparece**, e as seguintes são desenhadas enquanto você lê a da tela, como as páginas de uma revista são lidas adiante. Para ampliar, a página é desenhada inteira com até 24 milhões de pixels, e o zoom fica nítido até umas cinco vezes o tamanho da tela.
- **`>` e `<`** giram todas as páginas do PDF um quarto de volta, somado ao giro que a página já tem, para uma página escaneada deitada. Com `R`, o giro é guardado junto com a página.
- **`X`** corta as margens brancas de cada página: a página é desenhada pequena uma vez, e o que não é branco, com 2% em volta, é o que aparece. Cada página é cortada como é, então as pares e as ímpares podem diferir. Uma página em branco não é cortada.
- **`N`** inverte as cores: o papel branco fica preto e as letras pretas, claras, e as figuras também se invertem. Vale até o PDF fechar.
- **Duas páginas lado a lado**, `W`, o zoom e o mouse são os dos quadrinhos (veja [Duas páginas lado a lado](#duas-páginas-lado-a-lado)). Quais páginas vão juntas vem do PDF, quando ele diz (`/PageLayout`): `TwoPageLeft` e `TwoColumnLeft` juntam desde a primeira (1–2, 3–4); os outros, e um PDF que não diz nada, deixam a primeira sozinha, como num livro impresso. Um PDF que diz que é lido da direita para a esquerda (`/Direction /R2L`) abre como um mangá, e `M` o inverte, como nos quadrinhos. Um PDF não tem quadros nem grade: `]` e `[` são os capítulos dele.

### Sumário, rótulos e links

- **Tab** mostra o sumário do PDF no lugar da página, com o item da página da tela marcado. Um item que não leva a nenhuma página fica na lista, e Enter nele não faz nada. Um PDF sem sumário diz `This PDF has no contents`.
- **`]` e `[`** vão ao item seguinte e ao anterior do sumário, na ordem das páginas, em qualquer nível.
- **Os rótulos** são os nomes que um PDF dá às páginas: `i`, `ii` num prefácio, `A-1` num apêndice. O rodapé os mostra, e `g` os aceita sem diferença de maiúsculas; de duas páginas com o mesmo rótulo, `g` vai à primeira.
- **Um clique num link** para uma página do PDF vai até ela, e Backspace volta. Um link para um endereço nunca é aberto: a nota mostra o endereço (`Xylem opens no address`), para copiar da tela. Qualquer outra ação (iniciar um programa, JavaScript, enviar um formulário) nunca é feita, e a nota diz o que ela é.

### A pesquisa, e o texto

**`/`** e **`\`** pesquisam o PDF inteiro, para a frente e para trás a partir da página da tela, com as regras da pesquisa do viewer (veja [Busca](#busca)), linha a linha. O texto é lido por um processo próprio, então as páginas continuam virando enquanto isso; a nota diz `Searching page 120 of 320 (Esc stops)`, e Esc para. Um resultado é marcado em amarelo na página dele, girado e cortado como a página, e **`}`** e **`{`** vão ao resultado seguinte e ao anterior. A pesquisa termina na última página e na primeira: não dá a volta. Um PDF de páginas escaneadas não tem texto, e diz `This PDF has no text (scanned pages?)`.

**`T`** mostra o texto de todas as páginas como um documento só, com uma linha `— page iv (4) —` entre as páginas; a pesquisa e as outras teclas do texto do viewer valem ali. `T` de novo volta à página em que foi apertado. O texto vem das letras que a página desenha: as ligaduras viram as letras, qualquer espaço em branco vira um espaço, e uma palavra partida com hífen no fim da linha fica partida. Fica guardado o texto de até 64 MiB de páginas; acima disso, as páginas mais distantes da última são lidas de novo quando precisar.

### Senhas

A maioria dos PDFs ditos protegidos só restringe imprimir e copiar, e abre sem perguntar nada. Um que precisa de senha a pede no pé da tela: o que é digitado aparece como pontos e não fica no histórico dos prompts. Três senhas erradas, ou Esc, mostram os bytes. A senha só fica guardada enquanto o PDF está aberto, nunca no disco, nem no `reading.toml`.

### Onde você parou, e o relatório

**`R`** lembra onde a leitura parou, como numa revista: a página, e o giro de `>` e `<`. Um PDF é reconhecido por um hash do começo dos seus bytes e do seu tamanho, nunca pelo nome. O título dele, do `/Title` do próprio PDF, só é guardado com **Keep the titles of the books**.

**`I`** mostra um relatório do PDF no lugar das páginas, e `I` de novo volta a elas:

- a versão, as páginas, o tamanho da primeira em milímetros e polegadas, a página da tela;
- o sumário, os rótulos, como as páginas vão juntas e em que sentido ele é lido;
- quantas páginas não têm texto, entre aquelas cujo texto foi lido (por `T` ou por uma pesquisa);
- o que ele diz de si: título, autor, assunto, palavras-chave, criador, produtor, datas;
- como ele é cifrado (RC4 ou AES, e quantos bits), se uma senha foi pedida, e o que o dono não permite (imprimir, alterar, copiar, notas e formulários);
- o que um PDF pode fazer e o Xylem nunca faz: JavaScript (nos nomes, ao abrir, nas ações das páginas), programas a iniciar, arquivos dentro dele (com o tamanho que cada um declara), formulários (XFA também), e os links que vão para fora, com os endereços;
- quantas vezes o arquivo foi alterado depois de escrito: cada alteração é somada ao fim do arquivo, e um PDF assinado e depois alterado mostra páginas diferentes das que foram assinadas;
- como o processo que o lê está preso;
- o que é guardado da leitura, e o tempo lido.

As páginas são percorridas para o relatório por 2 segundos no máximo; passado isso, o relatório diz que só as primeiras páginas foram vistas.

### No Autoview

O Autoview mostra a primeira página, desenhada pequena (8 milhões de pixels no máximo), por um processo próprio, com 2 segundos para abrir o PDF e mais 2 para desenhá-la. Um PDF que precisa de senha, um que demora mais e um acima de 128 MiB mostram os bytes, com uma nota que termina em `V shows it as a PDF`. As páginas só viram com `V`.

### O que é lido, e os limites

Um PDF é lido pelo hayro, um leitor escrito em Rust, num processo à parte (`xy --pdf-worker`), porque um PDF é tomado como hostil: os fluxos comprimidos dele não têm limite próprio, e uma página pode demorar o quanto quiser para ser desenhada.

- **Preso, no Linux:** depois de abrir o PDF, o processo se prende antes de ler um byte dele. O Landlock tira todo direito sobre arquivos (e, nos kernels mais novos, sobre a rede e sobre sinais a outros processos), e o seccomp só deixa passar as chamadas que o leitor faz: ler o PDF e os pedidos, escrever as respostas, memória nunca executável. Qualquer outra chamada mata o processo, e a página diz `the reader tried something it may not do, and was stopped`. O relatório (`I`) diz como o leitor está preso. Se um PDF parar assim em todas as páginas, `sandbox = false` no arquivo de configuração deixa o processo solto (veja [Configuração](configuration.md)).
- **Memória:** o processo tem 2 GiB. No Linux e nos BSDs, o kernel recusa o que passar disso; no Windows, um job object; no macOS, o processo se observa e termina acima disso.
- **Tempo:** 10 segundos para abrir o PDF e 10 para desenhar uma página. Esc fecha o viewer na hora, e para o que está sendo desenhado.
- **Quando o processo termina mal** (sem memória, sem tempo, com falha), a página diz por quê, e a próxima página o inicia de novo. Três vezes seguidas, ou um arquivo que mudou nesse meio-tempo, e o PDF é dado por perdido.
- **O arquivo:** até 512 MiB, que o processo lê inteiro, e até um milhão de páginas. Só deste disco: um PDF dentro de um arquivo compactado ou numa máquina remota diz para copiá-lo para cá antes, e mostra os bytes.
- **O que volta** do processo é conferido antes de ser usado: os tamanhos das figuras, as contagens, os lugares dos links e das letras. Todo texto do PDF (títulos, rótulos, endereços, o texto das páginas) chega à tela sem caracteres de controle.
- **Não feito:** preencher formulários, notas, JavaScript, ler o texto de páginas escaneadas (OCR), e PDFs cifrados com um método que o hayro não lê.

## Executáveis

Um executável, uma biblioteca ou um arquivo objeto abre como um relatório, seja qual for o nome: ELF (Linux, BSD), PE (`.exe`, `.dll`, `.sys` do Windows, também .NET) e Mach-O (macOS, também binários universais com várias arquiteturas). Ele é reconhecido pelos primeiros bytes, nunca pelo nome. O relatório diz:

- o que é (executável, biblioteca, objeto, core dump), para que máquina, 32 ou 64 bits, o ponto de entrada, e o interpretador, o subsistema ou o sistema mínimo;
- **proteções**, cada uma `yes` ou `no`, com `⚠` onde falta: no ELF, PIE, pilha que não executa código (NX), RELRO (total ou parcial), o canário da pilha, FORTIFY e os caminhos de biblioteca (RPATH, RUNPATH: um relativo ou um em `/tmp` é marcado); no PE, ASLR, ASLR de alta entropia, DEP, Control Flow Guard; no Mach-O, PIE e pilha executável;
- **assinatura**: se tem e de que tamanho. Ela **não é verificada**, e o relatório diz isso;
- **sinais** de algo escondido: uma seção de entropia alta (empacotada ou cifrada), o nome de um empacotador (UPX...), dados depois da última seção (um overlay, onde instaladores e alguns malwares guardam dados), uma seção ao mesmo tempo gravável e executável, um ponto de entrada fora de toda seção executável;
- **identidade**: build ID, debug link, UUID, caminho do PDB, o compilador, a versão do Go; a data de compilação de um PE, que o linker escreve e pode ser qualquer uma;
- as bibliotecas de que precisa, e as listas de seções, segmentos, importações, exportações e símbolos, de até 2.000 linhas cada.

Nada é executado ou carregado para fazer o relatório: nem o `ldd`, que em alguns casos executa o programa. O arquivo é lido por um processo próprio (`xy --report-worker`), um para cada arquivo, com um teto de memória e preso no Linux como o das imagens; se ele termina mal os bytes aparecem, e a nota diz por quê. `H` mostra os bytes, e volta. Um arquivo maior que o limite de leitura é lido só onde o relatório precisa, 256 MiB no máximo ao todo; o Autoview faz o relatório do começo que leu, e diz que ele pode deixar coisas de fora.

## Certificados e chaves

Um certificado, uma corrente ou um conjunto deles, um pedido de certificado (CSR), uma lista de revogação (CRL), uma chave privada ou pública, uma chave OpenSSH, `authorized_keys` e `known_hosts` abrem como relatório. O PEM é lido num arquivo com nome para isso (`.pem`, `.crt`, `.cer`, `.key`, `.csr`, `.crl`, `.pub`...) ou sem extensão (`id_ed25519`); o DER num `.der`, `.cer`, `.crt`, `.crl` ou `.csr` que seja um valor DER inteiro. Um bloco PEM dentro de código-fonte ou de um documento deixa esse arquivo como está.

- **Um certificado:** o subject e o issuer (e se é autoassinado), o número de série, a validade com os dias que faltam (vencido, ainda não válido, ou vencendo em até 30 dias ficam marcados `⚠`), a chave pública (RSA abaixo de 2048 bits e DSA são marcados), a assinatura (MD5 e SHA-1 são marcados), os nomes (um nome em punycode `xn--` é apontado), o uso da chave, o uso estendido, se é uma CA, os endereços da CRL e das informações da autoridade, uma extensão crítica desconhecida (marcada), e o fingerprint SHA-256.
- **Vários certificados:** o relatório diz se estão em ordem, cada um emitido pelo seguinte, conferido só pelos nomes e pelos identificadores de chave. **Nenhuma assinatura é verificada aqui**, e o relatório diz isso.
- **Uma chave privada:** só o tipo e o tamanho (RSA 2048 bits, EC P-256, PKCS#8 cifrada com PBES2...) e, no OpenSSH, se está cifrada e o fingerprint. Os números dela nunca aparecem no relatório. No Autoview, uma chave privada mostra este relatório, nunca o texto, para que ela não apareça na tela só por passar sobre ela; `T` no viewer mostra o texto.
- **Chaves públicas, `authorized_keys` e `known_hosts`:** uma linha por chave, com o tipo e o tamanho, o fingerprint SHA-256 como o `ssh-keygen -l` o escreve, e o comentário. Uma opção `command=` é marcada, porque muda o que a chave permite; um host com hash aparece como tal.

Nada é baixado: os endereços de uma CRL ou de um OCSP só são mostrados. Os blocos são lidos por um processo próprio (`xy --report-worker`), preso no Linux, que recebe os bytes e não abre arquivo nenhum. Antes que qualquer parser veja um bloco, o aninhamento (no máximo 64 níveis) e os tamanhos são conferidos; um arquivo tem no máximo 1.000 blocos de 64 KiB cada. PKCS#12 (`.p12`, `.pfx`) e chaves PGP não são lidos.

## Torrents

Um arquivo `.torrent` abre como um relatório do que ele baixaria: o nome, o tamanho total e o número de arquivos, o tamanho e o número das peças, quando e com o que foi feito, o comentário, o info hash (o SHA-1 da parte `info`, que é o que identifica o torrent para um rastreador; na versão 2, o SHA-256 também), os rastreadores e as sementes web, e os arquivos com o tamanho de cada um, até 5.000. **H** mostra os bytes.

Nada é baixado, e nenhum rastreador é consultado: os endereços são só mostrados. Um caminho do torrent que sairia da pasta do download (uma parte que é `..`, vazia, ou tem uma barra) é contado, e o relatório diz quantos são, porque um programa que confia nesses caminhos grava em outro lugar. O arquivo é lido pelo processo dos relatórios (`xy --report-worker`), preso no Linux, sem recursão, com no máximo 64 níveis de aninhamento e tetos no que é guardado; um arquivo cortado no meio mostra o que foi lido e diz isso. Links magnet e os arquivos de retomada de cada programa não são lidos.

## Pacotes do Linux

Um pacote Debian (`.deb`, `.udeb`, `.ddeb`), um RPM (`.rpm`) e um pacote do Arch Linux (`.pkg.tar.zst`, `.pkg.tar.xz`, `.pkg.tar.gz`, `.pkg.tar.bz2`) abrem como um relatório, com **V** e no Autoview. O pacote só é lido: nada é instalado, extraído ou executado.

- o resumo: nome, versão, arquitetura, quem o fez, tamanho, descrição, licença e endereço;
- **Warnings**, ou `Nothing flagged.`, os fortes primeiro: um arquivo setuid ou setgid ou em que qualquer um pode gravar, um nome que sobe para fora com `..` ou que não é UTF-8, um link que sai do pacote, um arquivo de dispositivo, um arquivo num lugar que muda o comportamento do sistema (`/etc/sudoers.d`, `/etc/pam.d`, `/etc/ld.so.preload`, as listas de fontes de pacotes), triggers, um script de instalação ou arquivo de metadados que aparece mais de uma vez (vale a última cópia, que é a mostrada) ou que é um link, e um `.INSTALL` do Arch fora dos metadados do pacote (o pacman o executa). Qualquer script de instalação também é listado. `Nothing flagged.` diz só que essas verificações não encontraram nada: nenhum pacote é chamado de seguro; quando só parte do pacote foi lida, diz `Nothing flagged in what was read (see Reading).`;
- **Scripts**: cada script de instalação (`postinst`, `%post`, um `.INSTALL` do Arch...) mostrado como texto, até 1 MiB cada. Ele nunca é executado;
- **Triggers** e **Relations** (depende, conflita, fornece...);
- **Files**: uma tabela com Mode, Owner, Size, Path e Link. `!` marca um arquivo assinalado e `(config)` um arquivo de configuração;
- a **Signature** (só no RPM): o que o pacote diz sobre ela. Ela é **mostrada e nunca verificada**, e o relatório diz isso;
- o **Changelog**, quando o pacote tem um;
- **Reading**: o que foi lido e o que não foi.

`H` mostra os bytes, e volta.

**O que o V lê.** O relatório aparece na hora. Num `.deb` e num pacote do Arch, os modos e os donos dos arquivos são lidos em seguida da parte de dados, em segundo plano, até 60 s e 2 GiB descomprimidos: o cabeçalho diz que está lendo, **Esc** interrompe, e o relatório diz onde parou. Um RPM guarda tudo no cabeçalho, então não há o que esperar. O Autoview lê só o começo do pacote, diz isso e sugere o **V**.

Na [Varredura](views.md), a categoria **Packages** lista um pacote com qualquer script de instalação ou um aviso forte. Cada etapa da leitura para em 10 s, então um pacote Arch comprimido, que é descomprimido e depois listado, pode levar o dobro; o **Esc** para. Um pacote dentro de um arquivo compactado é lido da memória nas mesmas duas etapas. Um pacote cuja leitura para antes de mostrar qualquer coisa vai para **Não analisados**.

## Logs

Um log abre como texto, com as cores dos seus níveis, e o rodapé diz `Log`. Um arquivo é log pelo nome (`.log`, `.out`, `.err`, um rodado como `app.log.1` ou `app.log.2.gz`, `syslog`, `messages`, `kern.log`) ou pelo conteúdo: a maioria das primeiras linhas começa com data e hora (`2026-11-16 10:00`, `[2026-11-16 ...`, ou o `Nov 16 10:00:00` do syslog).

- **Níveis:** a primeira palavra de nível nas primeiras 120 colunas de uma linha, em maiúsculas ou não, dá a cor dela: erros (`ERROR`, `ERR`, `FATAL`, `CRIT`, `PANIC`...) em vermelho, avisos (`WARN`, `WARNING`) em amarelo, `DEBUG` e `TRACE` apagados. O `<n>` do syslog no começo da linha também conta, e o nível de um log em JSON também (`"level":"error"`). Uma linha sem nível, como um stack trace, fica com o da linha anterior. `C` desliga as cores.
- **Cores ANSI:** as cores que um programa gravou no log (`ESC [31m`) aparecem como cores, e as sequências saem do texto. Qualquer outra sequência é descartada, porque poderia mover o cursor ou escrever no clipboard (OSC 52), e o cabeçalho conta quantas, como em `[ANSI: 3 removed]`. `H` continua mostrando os bytes como estão, e a busca olha o texto sem as sequências. Num arquivo acima de 16 MiB, lido por uma janela, as sequências aparecem como `·`, como em qualquer texto, e as cores são as dos níveis.
- **Seguir:** com a última linha na tela (End), as linhas novas entram conforme o programa as escreve, e a tela fica no fim; o cabeçalho diz `[FOLLOW]`. O arquivo é olhado a cada meio segundo, também num compartilhamento de rede. Subir, ou buscar, para de seguir; End volta a seguir. Com um filtro (`&`), as linhas novas passam por ele. Se o arquivo encolheu ou mudou em vez de crescer (rodado ou reescrito), o cabeçalho diz `(the file changed: R reloads)`, e nada é lido até o R. Um log comprimido não é seguido.

## Patches

Um `.patch` ou `.diff`, ou qualquer texto que comece como um (`diff --git`, ou `---`, `+++` e `@@`), abre como texto com as cores de um patch. O Git diff (Ctrl+D) aparece do mesmo jeito. O cabeçalho resume, como em `[12 files, +340 −98]`, e o rodapé diz onde está o alto da tela: `3/12 src/viewer.rs @@ 2/5`.

| Tecla | Ação |
|---|---|
| `]` `[` | próximo ou anterior arquivo |
| `}` `{` | próximo ou anterior hunk |
| `Tab` | a lista dos arquivos, com `+` e `−` de cada um; letras filtram, `Enter` vai a um |

Algumas mudanças fazem mais que mudar linhas, e passam despercebidas numa leitura rápida. Elas aparecem em vermelho, e o cabeçalho as conta como `to check`:

- um arquivo que passa a ser executável (`100755`), um link simbólico (`120000`) ou um submódulo (`160000`);
- um caminho absoluto, que sobe com `..`, que entra em `.git` (um hook é código que o Git executa), ou com caracteres de controle, de direção do texto ou invisíveis (um nome como `invoice‮fdp.exe` esconde sua extensão real).

O cabeçalho também conta:

- `look unchanged`: uma linha removida e uma adicionada que só diferem no que não se vê, como espaços, `\r`, caracteres invisíveis ou letras parecidas (um `а` cirílico no lugar de um `a` latino). O par aparece em amarelo;
- `hunks with wrong counts`: um hunk cuja linha `@@` não bate com as suas linhas. O índice segue as linhas que estão lá, nunca os números;
- `whitespace`: linhas adicionadas com espaço no fim, ou com espaço antes de tab no recuo, como o `git diff --check` aponta.

Uma série do `git format-patch` mostra cada mensagem na lista, pelo assunto. Nada é aplicado. Num arquivo acima de 16 MiB, lido por uma janela, as cores ficam, mas não há índice: `]`, `}` e Tab dizem isso.

## Caracteres de controle de direção

Alguns caracteres invisíveis mudam a direção do texto e podem fazer um código parecer diferente do que ele realmente diz (Trojan Source, CVE-2021-42574). O visualizador nunca os esconde: cada um aparece como um `·` vermelho, e o cabeçalho informa quantos são.

## Codificação do texto

O Xylem descobre a codificação sozinho, nesta ordem: primeiro descomprime o arquivo, depois procura um BOM (UTF-8, UTF-16 LE ou BE), depois UTF-16 sem BOM, depois UTF-8. Um arquivo que não é nada disso é texto antigo: o Xylem escolhe CP850 (DOS, Europa Ocidental) ou Windows-1252 contando as letras acentuadas. Os arquivos `.reg` do Windows são UTF-16 e abrem como texto normal.

**O** mostra o arquivo na próxima codificação: UTF-8, CP850, Windows-1252, CP437, Windows-1251, KOI8-R, UTF-16 LE, UTF-16 BE e de volta ao UTF-8. O rodapé diz qual, e o cabeçalho mostra o nome quando não é UTF-8. Se você escolher UTF-16 num arquivo que abriu em hexadecimal, ele passa para texto. Sua escolha continua depois de editar o arquivo e voltar.

Para usar sempre uma só codificação nos textos antigos, em vez do palpite, defina `legacy_charset` como `cp850`, `cp1252` ou `cp437` (**K** na página 2 da [configuração](configuration.md)). O padrão é `auto`.

## O inspetor de dados

Em hexadecimal, `I` liga o inspetor de dados: uma caixa que diz o que os bytes sob um cursor são como números e como datas, aquilo que um dump hexadecimal deixa para a conta de cabeça. `I` de novo, ou Esc, desliga.

O cursor começa no primeiro byte da tela e fica marcado nos seus dois dígitos e no seu caractere à direita. As setas o movem um byte e uma linha, PgUp e PgDn uma tela, Home e End para as pontas do arquivo; qualquer outra tecla faz o que faz em hexadecimal. Quando a vista se move sem ele (a roda do mouse, uma busca, um salto para um deslocamento) o cursor vai junto, na mesma coluna.

O título da caixa é o deslocamento do cursor, em hexadecimal e em decimal. Cada linha é uma leitura dos bytes que começam ali, em ordem little-endian e big-endian:

| Linha | O que ela lê |
|---|---|
| `8 bits` | o byte: decimal (e com sinal, quando negativo), hexadecimal, binário, e o seu caractere quando é ASCII imprimível |
| `16 bits`, `32 bits` | um inteiro, e o valor com sinal quando é negativo |
| `64 bits`, `64 signed` | os mesmos oito bytes, sem sinal e com sinal |
| `Float 32`, `Float 64` | um número de ponto flutuante |
| `Unix time 32` | segundos desde 1970 |
| `Unix time 64` | segundos desde 1970, ou milissegundos (`(ms)`) quando os segundos não dão uma data |
| `FILETIME` | uma data do Windows: períodos de 100 ns desde 1601 |

As datas estão em UTC, e só de 1601 a 9999: qualquer outro valor mostra `—`, como faz um valor quando o arquivo acaba antes do seu último byte. A caixa fica embaixo, sobre os bytes, e passa para cima quando o cursor está ali; uma tela pequena demais para ela não a mostra.

## O texto dentro de um arquivo binário

Num arquivo que não é texto (um executável, uma figura, um banco de dados, um documento do Office, um arquivo de tipo desconhecido), `H` depois do dump mostra só as sequências de texto que há entre os bytes, como o comando `strings` faz, e a moldura diz `STRINGS`. É onde se lê uma versão, um caminho, um endereço, uma mensagem ou um nome guardados dentro de um programa, sem executá-lo.

```
000003ab   /lib64/ld-linux-x86-64.so.2
000020c1   __gmon_start__
0004a310 w Could not open the file
```

Cada linha é uma sequência de 4 caracteres ou mais e o deslocamento, em hexadecimal, onde ela começa no arquivo. Uma sequência é texto de um byte por caractere ou UTF-8, então o texto acentuado aparece; um `w` marca uma sequência guardada em UTF-16, dois bytes por caractere, como os programas do Windows guardam as deles. Uma sequência de mais de 100 caracteres continua na linha seguinte, com o seu deslocamento.

- **`F`, `B`, `/`** buscam nas sequências, e `Space` vai à próxima encontrada.
- **`g`** pede um deslocamento e vai à sequência que o contém, ou à primeira depois dele.
- **`H`** volta à visão em que o arquivo abriu; de lá, `H` mostra o hex no deslocamento da sequência que estava no topo, para ver os bytes em volta. `D` vai ao dump.

Um arquivo de texto não tem esse passo no `H`: as sequências seriam o próprio texto.

Nada do arquivo é interpretado: os bytes são só olhados. Caracteres de controle e os que mudam a direção do texto terminam uma sequência e nunca são mostrados. No máximo os primeiros 64 MiB do arquivo são olhados, dentro do tempo que o visualizador tem para um arquivo, e até 500.000 sequências são guardadas; quando para antes do fim, a nota diz quanto foi olhado.

## Arquivos grandes

Com **V**, um arquivo no disco maior que 16 MiB não é carregado: o visualizador guarda as linhas perto da tela, umas 2.000, e lê as outras do arquivo conforme ela anda, sem prender a tela. Uma linha ainda não lida aparece como `…` por um instante. Assim o arquivo não tem limite de tamanho, e a memória usada não cresce com ele.

- **As linhas são contadas em segundo plano.** O rodapé mostra `Line 1 of 1,234,567+ (counting…)` e depois o total. **End** e **g** vão a qualquer linha já contada. Esc para a contagem, e o que foi contado fica.
- **A busca** (`F`, `B`, `/`, `\`, Space) percorre o arquivo em segundo plano: o rodapé mostra `Searching... line 1,200,000 (Esc stops)`, e a tela vai até a ocorrência quando ela é encontrada.
- **O filtro de linhas** (`&`) percorre o arquivo inteiro em segundo plano, e as linhas aparecem conforme são encontradas, até 1.000.000 delas. Esc o para e mantém o que foi encontrado.
- **O hexadecimal** (`H`) lê os bytes onde a tela está, e a busca dele também percorre o arquivo.
- **Outra codificação** (`O`) lê as linhas de novo; com UTF-16 elas são contadas de novo, porque uma linha termina em outro lugar.
- **Sem cores de sintaxe e sem Markdown renderizado**: os dois leem o texto desde o início.
- **Uma linha com mais de 1 MiB** é cortada na tela, terminando em `…`; o hexadecimal a mostra inteira.
- **Se o arquivo mudar** enquanto está aberto, o cabeçalho diz `(the file changed: R reloads)`, e **R** o lê de novo e volta à linha em que estava.
- **Um Batch** (`Ctrl+B`) sobre o texto ainda lê o arquivo para a memória, até o limite de tamanho abaixo, e avisa quando isso não é o arquivo inteiro.

Para chegar a uma linha, o visualizador anota onde começa cada 256ª linha, cerca de 8 bytes a cada 256 linhas, só na memória. Os caracteres de controle de direção são contados no arquivo inteiro junto com as linhas (em UTF-8), e o cabeçalho mostra quantos foram achados até ali.

Um arquivo comprimido, um item de um arquivo compactado, um arquivo numa máquina remota e o Autoview não são lidos assim: não há como pular dentro deles, então seguem o limite de tamanho abaixo.

## Limite de tamanho

Nesses casos, e nos arquivos de até 16 MiB, o visualizador lê só o início de um arquivo grande demais, e o cabeçalho diz `(showing first N MiB)`. Quanto ele lê é a opção `viewer_max_size` (**L** na página 2 da [configuração](configuration.md)): `auto`, `16`, `64`, `256` ou `1024` (MiB). Com `auto`, o padrão, o limite é 1/32 da RAM da máquina, nunca menos de 16 MiB e nunca mais de 256 MiB (são 16 MiB quando não é possível ler a RAM). A tela de configuração mostra o valor em uso, por exemplo `auto (256 MiB)`.

Dois casos não seguem essa regra. O Autoview sempre lê 1 MiB. Um arquivo em uma máquina remota (SFTP) é lido até 16 MiB, no máximo, porque o Esc não consegue cancelar essa leitura.

Um limite maior custa memória e tempo: com `1024`, um texto comprimido que descomprime para esse tamanho ocupa cerca de 2 GiB de RAM. Linhas muito curtas custam mais do que os seus bytes, porque cada linha tem o seu próprio controle, e o mesmo vale para tabulações e caracteres de controle de direção escondidos: o visualizador guarda linhas até cerca do dobro do limite de tamanho na memória e, passado isso, o cabeçalho diz `(showing first N lines)`. Um log de linhas comuns (uns 100 bytes) nunca é cortado por isso.

## Arquivos comprimidos

Arquivos terminados em `.gz`, `.xz`, `.zst` ou `.bz2` abrem descomprimidos, como texto. O Xylem olha os primeiros bytes do arquivo, não o nome, e abre só um nível: um `.gz` dentro de um `.gz` continua comprimido. O cabeçalho mostra `gzip → N bytes` (o formato e o tamanho depois de descomprimir).

A descompressão tem limites. O visualizador lê até o limite de tamanho, leva no máximo 3 s e usa no máximo 64 MiB de memória para o dicionário do xz ou a janela do zstd. No Autoview os limites são 1 MiB, 100 ms e 16 MiB. Quando o limite de saída ou o de tempo é atingido, o cabeçalho diz `(showing first N bytes decompressed)`. Uma nota explica o que aconteceu:

- `decompression stopped after 3 s` (100 ms no Autoview)
- `compressed data truncated or corrupt` (dados comprimidos truncados ou corrompidos)
- `needs more than 64 MiB of memory to decompress` (16 MiB no Autoview, com ` (V to view)` quando os 64 MiB do V podem bastar)

A nota some na primeira tecla, mas o cabeçalho guarda o problema: `(truncated or corrupt)`, `(incomplete: …)` quando o limite de memória parou a descompressão no meio, ou `(not decompressed: …)` quando nada pôde ser descomprimido (aí os bytes brutos aparecem em hexadecimal).

O Autoview mostra a nota no título. No modo hexadecimal (`H`) você vê os bytes descomprimidos. As cores seguem o nome sem a extensão de compressão: `app.rs.gz` é colorido como Rust.

Para um `.tar.gz` (ou `.tar.xz`...), a nota diz `TAR archive: Alt+F5 opens it as a folder` (o Alt+F5 abre o arquivo como uma pasta).

Para ver os bytes comprimidos, desligue `viewer_decompress` (**J** na página 2 da [configuração](configuration.md)).

## Modo tabela

Planilhas, CSV, DBF, SQLite e Parquet abrem como uma grade, com filtro SQL: veja [Tabelas](tables.md).

Veja também: [busca nos arquivos marcados](search.md).
