# Plano: as imagens de um ebook dentro da página

Origem: conversa de 2026-12-07, depois das etapas 1 e 2 de
[viewer-ebook-pictures.md](viewer-ebook-pictures.md) (`A` abre a imagem da página). O autor
abriu um livro técnico de programação em EPUB e viu que aquilo não basta: as
imagens são pequenas e estão no meio das frases, e uma imagem sozinha na tela, sem o texto
em volta, não diz nada.

**Estado: aprovado pelo autor em 2026-12-07 ("Sim, aprovo"), com as oito recomendações de
"Decisões". Etapas 1 a 3 implementadas em 2026-12-07; ver "Implementação". A ordem das
etapas mudou depois de medir mais dez livros; ver "O que os outros livros mostraram".** As marcas **(?)** ficam como registro de onde havia
alternativa; vale a recomendação de cada uma.

## O que se mediu no livro

- 650 imagens no arquivo; 501 são fórmulas (`eq-chapter-3-57-1.png`...), PNGs de 30 pixels
  de altura e 37 de largura na mediana, pretas sobre branco opaco.
- 511 `<img>` no texto, em 29 capítulos. Só 2 estão sozinhas num bloco; 509 estão dentro de
  um parágrafo, como `<span><img alt="equation image" .../></span>`.
- Por altura: 487 imagens até 32 px, 14 até 64 px, 43 até 200 px, 106 maiores (figuras e
  tabelas de até 1100 × 1517).
- Hoje a frase fica `to compute the multiplicative inverse [image:
  ../Images/eq-chapter-3-57-1.png] of a number [image: ...]`, e `A` mostra um "1/x" de
  13 × 30 pixels no meio de uma tela vazia.

Uma simulação da fórmula reduzida à altura de uma linha (feita fora do Xylem) mostrou:

- com célula de 44 px de altura (tela de alta densidade), lê-se bem;
- com célula de 22 px, `1/x` se reconhece e `1 − 1·2⁻²⁴` fica no limite: a imagem tem 30 px,
  e não há como ficar mais nítida que o original;
- em meios blocos uma linha tem 2 pixels de altura: não há o que mostrar.

## O que muda para quem usa

Num terminal com os gráficos do Kitty (Kitty e Ghostty, como nas imagens de hoje), o livro
mostra as imagens onde elas estão:

- **A imagem pequena fica dentro da linha**, no lugar do `[image: ...]`, com a altura de
  uma linha de texto e a largura que as proporções pedirem. A frase continua em volta dela.
- **A figura fica entre os parágrafos**, na coluna do texto, e rola com ele: ao rolar, a
  parte dela que está na tela aparece, e a outra não.
- **`A` continua** abrindo a primeira imagem da página sozinha, para ampliar uma figura.
- **Enquanto uma imagem é lida**, o lugar dela fica reservado, vazio. Se ela não puder ser
  mostrada, o lugar fica marcado, e `A` diz por quê.

Nos outros terminais, no tmux e no terminal de dentro do Xylem nada muda: a linha
`[image: ...]` e a tecla `A`. No Autoview também nada muda.

No relatório (`I`) as imagens continuam como linhas de texto: ele é a lista do que o livro
carrega, e Tab e Enter já levam a cada uma.

## Modelo de ameaça

O que já vale para `A` continua valendo: só partes do próprio pacote, nada buscado, o
formato dito pelos primeiros bytes, os limites do pacote e os do leitor de imagens, e ao
terminal só pixels decodificados, sem compressão. O que é novo:

- **O tamanho de cada imagem é lido ao abrir o livro**, e só o tamanho: os primeiros bytes
  da parte (até 64 KiB), nunca os pixels. Conta no tempo e no total do pacote, como as
  outras partes. Um tamanho de zero, ou acima de 65.535 de lado, é uma imagem que não
  entra na página (fica a linha de texto).
- **`width` e `height` do HTML não são usados**: o livro pode dizer o que quiser. O que
  vale é o cabeçalho da imagem.
- **O que a página reserva tem teto**: uma imagem dentro da linha não passa da largura da
  coluna; uma figura não passa da largura da coluna nem da altura da tela menos duas
  linhas. Um livro não consegue encher a tela de vazio com um cabeçalho que mente.
- **Decodifica-se só o que está na tela**, uma imagem por vez, em segundo plano. As
  decodificadas ficam numa reserva com teto de memória (64 MiB **(?)**); a que não se usa
  há mais tempo sai primeiro.
- **O terminal guarda poucas imagens**: no máximo 64 **(?)**, e 32 MiB de pixels enviados.
  Passando disso, a que não aparece há mais tempo é apagada. Uma página com mais imagens
  do que o teto mostra as primeiras e deixa as outras reservadas, vazias.
- **Uma imagem que mente o tamanho** (o cabeçalho diz 30 × 30 e os pixels são outros) é
  reduzida para o lugar reservado; o lugar não muda depois de disposto.
- **Ao sair do livro, ou num pânico, todas as imagens são apagadas do terminal**, como a
  única de hoje.

## Desenho

### Os tamanhos (`src/viewer/epub.rs`)

Ao guardar cada imagem (`PictureAt::Part`), o leitor lê o tamanho dela pelo cabeçalho e
guarda junto. São até 10.000 imagens; cada uma é uma abertura de parte do ZIP e uma
leitura curta. Se o tempo do pacote acabar no meio, as que faltam ficam sem tamanho, e
portanto como linha de texto.

O leitor também diz se a imagem está **sozinha num bloco** (um `<p>`, `<div>` ou
`<figure>` sem outro texto) ou **no meio do texto**.

### Dentro da linha ou em bloco

- **Dentro da linha:** imagem no meio do texto com até 48 px de altura **(?)**. Ocupa uma
  linha de altura e `N` células de largura, com a imagem ajustada à altura da célula,
  para mais ou para menos (até 2× para mais).
- **Em bloco:** as outras. Mostrada no tamanho dela multiplicado pela razão entre a
  altura da célula e 20 px **(?)** (para a figura manter a proporção com o texto numa
  tela de alta densidade), sem passar da coluna nem da tela.

Uma imagem no meio do texto mais alta que 48 px vira bloco: quebra o parágrafo antes e
depois dela.

### A disposição (`src/viewer/markdown.rs`)

- **Dentro da linha:** na hora de escrever a linha, o texto `[image: ...]` é trocado por
  `N` espaços que não quebram. O salto que já existe para a imagem (`i<n>`, o mesmo que
  `A` usa) marca onde ela está: linha, primeira e última célula. Como não há espaço comum
  no meio, a quebra de linha nunca parte a imagem. `N` depende do tamanho da célula em
  pixels, que se sabe ao abrir o livro.
- **Em bloco:** um item novo da disposição, com o número da imagem. `Doc::layout(width)`
  calcula quantas colunas e linhas ele toma para aquela largura e escreve uma fileira por
  linha, cada uma sabendo que linha da imagem é.
- **Se o tamanho da célula muda** (a fonte do terminal aumentou), o livro é disposto de
  novo, mantendo o lugar da leitura, como já acontece quando a largura muda. Para as
  imagens dentro da linha isso é ler os capítulos de novo; acontece raramente.

### O terminal (`src/graphics.rs`)

Hoje a memória dos gráficos guarda uma imagem, com um id fixo. Passa a guardar várias:

- cada imagem na tela tem um id próprio, numa faixa fixa; o id vai na cor das células de
  marcação, como hoje;
- por quadro, anota-se quais foram desenhadas; as que não foram ficam guardadas até o
  teto, e saem pela ordem de uso;
- a imagem sozinha do visualizador (`V` numa imagem, `A` no livro) passa a ser um caso
  disso, com o id de hoje.

Cada célula de marcação diz a linha e a coluna da imagem que mostra: uma figura cortada
pela borda da tela, ou coberta por um menu, não pede nada a mais.

### Na tela (`src/ui.rs`)

Ao desenhar as linhas do livro, para cada imagem na tela: se ela está decodificada, é
enviada ao terminal (se ainda não foi) e as células dela viram células de marcação; se
não está, as células ficam vazias e a imagem entra na fila de leitura.

### Fundo das fórmulas

As fórmulas são pretas sobre branco, e num tema escuro viram caixas brancas. Para as
imagens **dentro da linha**, e só quando a imagem é escura sobre claro e sem cor (os
cantos claros ou transparentes, os pixels todos cinzas), o escuro vira "tinta": o que se
envia é a cor do texto com a transparência dada pelo escuro de cada pixel. A fórmula fica
como o texto em volta.

Se a cor do texto no tema não é uma cor em RGB (é uma das 16 do terminal), o Xylem não
sabe que cor ela é: a imagem vai como está, com o fundo dela.

As figuras em bloco vão sempre como estão.

## Decisões

1. **Onde a imagem pequena fica (?)**. Recomendação: dentro da linha, com uma linha de
   altura. Alternativa: uma linha própria para cada fórmula, mais alta e mais nítida, que
   parte a frase em pedaços.
2. **O limite entre linha e bloco (?)**. Recomendação: 48 px de altura. No livro medido,
   487 imagens têm até 32 px e 14 entre 33 e 64.
3. **Tinta ou caixa branca (?)**. Recomendação: tinta, só dentro da linha e só para imagem
   escura sobre claro; o resto como está.
4. **O tamanho das figuras (?)**. Recomendação: proporcional ao texto (altura da célula
   sobre 20 px), nunca maior que a coluna ou que a tela.
5. **Sem os gráficos do terminal (?)**. Recomendação: nada muda (linha de texto e `A`).
   Desenhar as figuras em meios blocos é possível depois, para as grandes; as fórmulas
   não têm como.
6. **`A` numa imagem pequena (?)**. Recomendação: abrir ampliada (a imagem menor que um
   quarto da tela abre no maior múltiplo inteiro que couber, até 8×), em vez do ponto no
   meio da tela de hoje. Pequeno, e vale para qualquer imagem aberta com `V`.
7. **Uma opção para desligar (?)**. Recomendação: `pictures = true` em `[reader]`, e no
   F12, para quem prefere só o texto.
8. **Os tetos (?)**. Recomendação: 64 imagens e 32 MiB no terminal, 64 MiB decodificados.

## O que os outros livros mostraram

Em 2026-12-07 o autor juntou mais dez EPUBs, com e sem imagens, para ver se o plano serve
aos livros comuns. Contando os `<img>` de cada um, pela altura que o cabeçalho da imagem
diz e por estarem sozinhos num bloco ou no meio do texto:

| Livro | `<img>` | sozinhas num bloco | até 48 px | acima de 200 px |
|---|---|---|---|---|
| ensaio de economia | 540 | 535 | 0 | 536 |
| guia ilustrado | 97 | 96 | 0 | 63 |
| três romances e um poema | 4 a 22 | quase todas | 0 a 5 | a maioria |
| divulgação de física | 96 | 83 | 29 | 56 |
| divulgação de matemática | 274 | 197 | 115 | 51 |
| livro de estatística | 1046 | 436 | 941 | 32 |
| livro de programação (o primeiro) | 511 | 146 | 361 | 105 |
| um livro só de texto | 5 | 1 | 0 | 5 |

O que se tira disso:

- **No livro comum, a imagem é uma figura grande sozinha num bloco.** As imagens pequenas
  dentro da linha são dos livros técnicos e de matemática. As figuras em bloco servem a
  mais livros, e por isso passaram a ser a etapa 2.
- **Sete dos onze livros têm um `<svg>` que só embrulha uma `<image>`**, quase sempre a
  capa. Hoje o leitor pula o `<svg>` inteiro e escreve `[image]`. Um `<svg>` que só tem
  uma `<image>` de uma parte do livro deve valer como essa imagem. Entra na etapa 2.
- **O livro de estatística tem o texto inteiro dentro de tabelas** de disposição, e este
  plano deixava as imagens em células de tabela como texto. Nele, nada apareceria. A
  decidir na etapa 2: tratar uma tabela de uma coluna só como texto corrido, ou desenhar
  as imagens também nas células.
- **Num dos romances, sete imagens não deram o tamanho** ao programa de medição (que não é
  o do Xylem). A conferir com o leitor do Xylem na etapa 2.

## Etapas

1. **A base e as imagens dentro da linha (EPUB):** os tamanhos ao abrir, a reserva de
   imagens decodificadas, as várias imagens no terminal, os espaços reservados na linha e
   o desenho. O terminal das capturas (`shot.py`) passa a guardar várias imagens, para
   conferir no livro de exemplo. Com os testes. **Feita.**
2. **As figuras em bloco:** a figura na disposição, cortada ao rolar, os tetos de
   tamanho; o `<svg>` que embrulha uma imagem. **Feita.** As tabelas de disposição
   ficaram de fora: ver "Implementação".
3. **A tinta** das fórmulas, e `A` ampliando a imagem pequena. **Feita.**
4. **FB2:** o tamanho pelo começo do base64 de cada `<binary>`; o resto é igual.
   **Feita** em [viewer-pictures-finish.md](viewer-pictures-finish.md).
5. **A opção, o manual em inglês e as traduções** (junto com a etapa 3 de
   [viewer-ebook-pictures.md](viewer-ebook-pictures.md), que ficou esperando esta).
   **Feita** em [viewer-pictures-finish.md](viewer-pictures-finish.md): a opção é
   `reader_pictures`, em `[options]`.

## Testes

- O tamanho de cada imagem vem do cabeçalho, nunca do HTML; imagem sem tamanho, de
  tamanho zero ou grande demais fica como linha de texto.
- Uma imagem dentro da linha reserva as células certas para dois tamanhos de célula, não
  é partida pela quebra de linha e não passa da largura da coluna.
- Uma figura reserva as linhas certas, e ao rolar as fileiras que estão na tela são as da
  parte certa dela.
- O que vai ao terminal: cada imagem uma vez, com o seu id; ao passar do teto sai a que
  não aparece há mais tempo; ao sair do livro saem todas.
- A reserva de decodificadas respeita o teto de memória.
- A tinta só em imagem escura sobre claro e sem cor; com cor de texto que não é RGB, a
  imagem vai como está.
- Sem os gráficos do terminal, o livro é o de hoje, linha por linha.
- Um livro hostil: um cabeçalho que diz 65.535 × 65.535 numa imagem de 1 × 1, mil imagens
  numa página, uma imagem que estoura o limite de pixels ao decodificar.
- A página do livro de exemplo, no terminal das capturas, com as fórmulas nas frases.

## Fora deste plano

- **Imagens em células de tabela e em blocos de código:** continuam como texto.
- **A capa** na página de título e no Autoview: continua fora, como em
  [viewer-ebook-pictures.md](viewer-ebook-pictures.md).
- **Sixel e iTerm2**, e a compressão do que é enviado: os itens que já estão no
  `BACKLOG.md` para as imagens. Sobre ssh, uma página com figuras grandes envia alguns
  megabytes; as fórmulas, poucos kilobytes cada.
- **Documentos de Office, notebooks e Markdown** com imagens: o mesmo caminho serve
  depois.
- **MathML e SVG:** o Xylem não desenha nenhum dos dois.

## Implementação

### Etapa 1: a base e as imagens dentro da linha (2026-12-07)

- **`src/viewer/image.rs`**: `size_of` (o tamanho pelo cabeçalho, sem decodificar) e
  `Picture::boxed` (a imagem no meio de um quadro de células inteiras, até 2× maior).
- **`src/viewer/package.rs`**: `Package::head`, os primeiros bytes de uma parte, contados
  no total do pacote.
- **`src/viewer/epub.rs`**: `render_pictured` recebe o tamanho da célula; `inline_cells`
  diz quantas células uma imagem toma (até 48 px de altura, a altura de uma linha, nunca
  mais larga que a coluna nem que 297 células); `reserve_pictures` troca, só no livro
  para ler, o texto `[image: ...]` por células `U+2800` (um branco que não é espaço, e
  por isso a linha não quebra na imagem). `Book.picture_cells`. O relatório fica como
  era.
- **`src/graphics.rs`**: `show_small`, 64 lugares com um número de imagem cada
  (`0x585A00` em diante), 32 MiB no total, saindo a que não é desenhada há mais tempo;
  `cell()`; um quadro sem nenhuma apaga todas.
- **`src/viewer.rs`**: `InlinePictures` (as decodificadas, com teto de 64 MiB, as que
  falharam, as pedidas e a que está sendo lida), `inline_pictures_on_screen`,
  `inline_picture`, `poll_inline`. A leitura dos bytes de uma imagem do livro
  (`book_picture_bytes`) é a mesma de `A`.
- **`src/ui.rs`**: depois de desenhar as linhas, as células de cada imagem decodificada
  viram células de marcação com a cor do lugar dela.
- **`docs/screenshots/tools/shot.py`**: o terminal das capturas guarda as imagens pelo
  número, e a cor da célula diz de qual é.

O que ficou diferente do desenho, ou por fazer:

- **O critério de "dentro da linha" é só a altura** (até 48 px), esteja a imagem no meio
  do texto ou sozinha num bloco. Estar sozinha num bloco passa a contar na etapa 2.
- **Os espaços em volta da imagem** são os que o livro tem: com as imagens dentro da
  linha, o leitor não põe os espaços que punha em volta de `[image: ...]`.
- **Quando o tamanho da fonte do terminal muda, o livro não é disposto de novo.** As
  células reservadas ficam as de quando o livro foi aberto; reabrir o livro acerta. Por
  fazer.
- **A imagem que não pode ser mostrada deixa as células vazias**, sem marca. Por fazer.
- **Os tamanhos só são lidos quando o terminal desenha imagens**: nos outros, abrir o
  livro custa o mesmo que antes.

Conferido no livro de programação, no terminal das capturas, com célula de 9 × 22: as
fórmulas aparecem nas frases, em caixas brancas (a tinta é a etapa 3). Testes: onze novos.

### Etapa 2: as figuras em bloco (2026-12-07)

- **`src/viewer/markdown.rs`**: uma figura é uma linha própria de 297 células `U+2800`
  (`FIGURE_CELLS`), toda ela um link para o lugar da imagem. `Doc::set_figures` recebe o
  tamanho da célula, o máximo de linhas e o tamanho de cada figura; `layout` dá a ela as
  colunas e as linhas (`figure_cells`), no meio da coluna, com uma linha em branco antes
  e outra depois, e guarda onde ficou (`figures_placed`). Não foi preciso uma peça nova:
  cada fileira da figura mostra as primeiras células da mesma linha.
- **Tamanho:** o da imagem vezes a altura da célula sobre 20 px (de 1× a 3×), nunca mais
  larga que a coluna nem mais alta que a tela menos duas linhas, com as proporções. Ao
  mudar a largura, a figura é disposta de novo e lida de novo para as células novas.
- **`src/viewer/epub.rs`**: `Book.picture_figures`; `reserve_pictures` dá a cada figura
  um parágrafo só dela, partindo o parágrafo em que ela estava. Uma figura que não está
  num parágrafo (num título, no texto de um item de lista) fica como linha de texto.
- **`<svg>` com uma `<image>`:** vale como essa imagem (a capa de sete dos onze livros).
  Com mais de uma, ou nenhuma, continua `[image]`.
- **`src/viewer.rs`**: `pictures_on_screen` devolve as imagens das linhas e as figuras,
  cada uma com as fileiras que estão na tela; `page_picture` lê a imagem para as células
  dela, e de novo se as células mudarem. Uma figura é lida com os limites do Autoview
  para imagens (8 milhões de pixels).
- **`src/ui.rs`**: as fileiras da figura que estão na tela viram células de marcação.

O que ficou diferente do desenho, ou por fazer:

- **A altura máxima de uma figura é a da tela quando o livro foi aberto**; não acompanha
  uma janela que muda de altura depois.
- **As tabelas de disposição ficaram de fora.** No livro de estatística a página sai como
  uma tabela de três colunas, uma com o texto: não é o caso simples de uma coluna só.
  Pede um olhar próprio no leitor de tabelas do EPUB; as imagens em células continuam
  como texto.
- **As sete imagens sem tamanho de um dos romances** não foram conferidas.

Um erro antigo apareceu e foi corrigido junto: **um EPUB com mais de 16 MiB não abria
como livro com `V`**. O visualizador abria uma janela sobre os bytes do arquivo, como faz
com um texto grande, e a nota dizia `Too big to read here: V shows it as a book`. Agora
um EPUB nunca é aberto em janela: é lido do arquivo, parte por parte. Os documentos de
Office grandes devem ter o mesmo problema; não foi conferido.

Conferido no terminal das capturas, com célula de 9 × 22: a capa de um romance (num
`<svg>`), as páginas escaneadas do ensaio de economia (39 MB) rolando com a figura
cortada no alto, e o livro de programação. Testes: seis novos.

### Etapa 3: a tinta das fórmulas e `A` ampliando (2026-12-07)

- **`src/viewer/image.rs`**: `Picture::is_ink` diz se a imagem é tinta sobre papel (os
  quatro cantos claros ou transparentes, nenhum pixel com cor, algum pixel escuro), e
  `Picture::boxed_ink` a desenha na cor dada, cada pixel tão opaco quanto é escuro: o
  fundo claro deixa a tela aparecer.
- **`src/viewer.rs`**: a imagem **dentro da linha** que é tinta vai na cor do texto
  (`set_picture_ink`, que a tela chama a cada quadro). Mudando a cor (outro tema), as das
  linhas são lidas de novo. As figuras vão sempre como são.
- **`src/ui.rs`**: `ink_color` dá a cor do texto do tema.
- **`A` numa imagem pequena de um livro** (`small_picture_times`): se ela cabe pelo menos
  quatro vezes na tela em cada direção, abre no maior múltiplo inteiro que couber, até
  8×. O rodapé mostra `800%`, e `0` volta ao tamanho dela.

O que ficou diferente do desenho:

- **A cor do texto quase nunca é RGB.** Os temas do Xylem usam as cores do terminal
  (branco sobre azul, cinza sobre preto), e com a regra do plano a tinta não valeria para
  quase ninguém. Para uma das cores do terminal, a tinta usa o tom que a maioria dos
  terminais mostra para ela (a tabela em `ink_color`). Não precisa ser exato: é a cor do
  texto, mais ou menos, sobre o mesmo fundo em que o texto se lê. Só com a cor padrão do
  terminal (`Reset`), que pode ser qualquer uma, a imagem vai como está.
- **A ampliação com `A` vale só para as imagens de um livro**, não para qualquer imagem
  aberta com `V`: uma imagem solta continua abrindo no tamanho dela, como o manual diz.
  Em meios blocos nada mudou: lá a imagem pequena já cresce sozinha.

Conferido no livro de programação, no terminal das capturas: as fórmulas saem na cor do
texto, sem a caixa branca, e `A` abre o `1/x` de 13 × 30 a 800%. Testes: cinco novos.

### Figuras em títulos e dentro de links (2026-12-07)

O autor abriu o livro de divulgação de matemática no Ghostty e comparou com outro leitor:
o título de cada capítulo é uma imagem (`<h1><img/></h1>`), e no Xylem saía como
`[image: ...]`. A etapa 2 deixava como texto toda figura que não estivesse direto num
parágrafo. Nos onze livros, as figuras estão em `p`, em `h1` (22 delas, em dois livros),
e dentro de `a`, `span` ou `strong` num parágrafo.

Agora (`reserve_pictures`):

- a figura **direto num parágrafo** continua partindo o parágrafo onde está;
- a figura **num título**, ou **dentro de um link, de negrito ou de itálico** num
  parágrafo, sai de onde está e vira um parágrafo próprio logo depois do bloco;
- só fica como texto a figura no texto de um item de lista ou numa célula de tabela.

Conferido no livro, no terminal das capturas: o título em imagem do primeiro capítulo
aparece sob o ornamento do capítulo, como no outro leitor.

### A fórmula de traço fino que saía com caixa branca (2026-12-07)

No Ghostty do autor (célula de 21 px de altura), duas fórmulas de uma página saíam na
cor do texto e a terceira, um épsilon de 8 × 30, com a caixa branca. A imagem era
reduzida à altura da célula antes de se decidir se era tinta sobre papel, e na redução o
traço fino ficava cinza: o pixel mais escuro passava de 63 para 126, no limite. No
terminal das capturas, com célula de 22 px, o mesmo épsilon ficava do lado certo do
limite, e por isso não apareceu lá.

Agora a imagem de dentro da linha é guardada como está no livro (até 2048 de lado), a
decisão é tomada sobre os pixels dela, e só então ela é reduzida para as células. O teste
novo usa um traço de um pixel, cinza, e quatro tamanhos de célula.

### Figuras em células de tabela (2026-12-07)

No livro de programação, a abertura de cada parte é uma tabela de duas células: um
desenho e, ao lado, a legenda. O outro leitor desenha a tabela com a imagem dentro; o
Xylem escrevia `[image: ...]` na célula. As tabelas do Xylem são de texto, e uma figura
não cabe numa célula.

Agora, com os gráficos do terminal:

- **uma figura numa célula sai da tabela** e fica antes dela, como um bloco próprio; a
  coluna que ela deixou vazia some, e uma tabela que só tinha a figura deixa de existir;
- **uma imagem pequena numa célula** (uma fórmula) continua como texto, onde está.

Para decidir isso ao ler os capítulos, o tamanho de cada imagem que o livro lista passou
a ser lido **antes** deles (`Writer.sizes`), e não depois.

O livro de estatística, que tem o texto todo em tabelas, é o caso seguinte.

### A tabela que só dispõe a página (2026-12-07)

No livro de estatística cada página é uma tabela: uma fileira com três células para ir às
outras páginas, depois **uma célula só, com `colspan="3"`, que contém a página inteira**
(parágrafos, títulos, imagens e outras tabelas), e a fileira de navegação outra vez. O
Xylem lia isso como tabela de dados: a página virava o texto de uma célula, tudo junto,
numa coluna estreita ao lado de duas colunas vazias. O autor comparou com outro leitor,
que mostra a página como texto.

Agora (`Frame::FlowCell`, em `src/viewer/epub.rs`): uma célula sozinha na sua fileira e
tão larga quanto a tabela inteira (`colspan` de 2 ou mais, e não menor que a fileira mais
larga até ali) não é um dado. As fileiras antes dela viram uma tabela, o que está nela é
lido como se não houvesse tabela, e as fileiras depois dela viram outra tabela. Vale com
ou sem os gráficos do terminal: é a leitura do texto que muda.

Numa tabela de dados, uma célula que atravessa todas as colunas (um título sobre a
tabela) passa a partir a tabela em duas, com o texto dela entre as partes. Nada se perde.

Conferido no livro, no terminal das capturas: a página é texto corrido, a figura fica
entre "Page 2" e a legenda dela, a equação numerada aparece como figura com o número
abaixo, e as fórmulas pequenas ficam dentro das frases. As duas fileiras de navegação de
cada página continuam aparecendo, como tabelas pequenas.
