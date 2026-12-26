# Estudo: os ebooks desenhados como páginas, com fontes de verdade

Pedido do autor em 2026-12-13: estudar mostrar os EPUBs em modo gráfico, como o PDF,
com fontes de larguras e tamanhos variáveis, negrito, itálico, parágrafos justificados
ou não, e o que mais o formato permitir. Isto é um estudo, não um spec aprovado: no fim
estão a recomendação e o que o autor decide.

## O que existe hoje

- **O texto:** `src/viewer/epub.rs` lê o pacote (com os limites de `package`), o OPF, o
  sumário e os capítulos em XHTML, e os transforma em eventos de Markdown, que o
  `markdown::Doc` desenha em células do terminal. Negrito e itálico viram atributos do
  terminal; a fonte é a do terminal, de largura fixa; o justificado é uma opção que
  estica espaços. O CSS do livro só é olhado para listar endereços de fora.
- **As figuras dentro do livro** (Kitty e Ghostty, 0.11.0): pequenas dentro da linha,
  grandes entre os parágrafos, desenhadas pelo terminal.
- **O PDF** (0.11.0) já tem tudo o que um livro desenhado precisaria em volta da página:
  um processo à parte (`xy --pdf-worker`) com teto de memória e tempo, preso pelo kernel
  no Linux; páginas como figuras (`image::Picture`) do tamanho do quadro; duas lado a
  lado; `W`, zoom e mouse; links clicáveis; resultados da pesquisa marcados na página
  pelas caixas dos caracteres; `R`; o relatório; o Autoview.

O que falta é o meio: transformar XHTML e CSS em páginas desenhadas.

## O que o formato permite

O EPUB 3 é XHTML com CSS (o perfil do EPUB é o CSS 2.1 e partes do CSS 3), num ZIP:

- **Texto:** famílias de fonte, tamanhos, negrito (pesos), itálico, versalete
  (`font-variant: small-caps`), sublinhado e riscado, sobrescrito e subscrito,
  espaçamento entre letras, altura da linha, cor.
- **Parágrafos:** alinhamento (esquerda, direita, centro, justificado), recuo da
  primeira linha, margens, hifenização (`hyphens: auto`, pela língua do `xml:lang`).
- **Blocos:** títulos, citações, listas com marcadores, tabelas, linhas horizontais,
  quebras de página (`page-break-before`, `break-before`), imagens com largura relativa.
- **Fontes embutidas** (`@font-face`, TTF, OTF, WOFF, WOFF2), muitas vezes ofuscadas: o
  algoritmo do IDPF faz XOR dos primeiros 1040 bytes com o SHA-1 do identificador do
  livro, e o da Adobe, dos primeiros 1024 com os bytes do UUID. Não é DRM: o Xylem já
  lê o `encryption.xml` e sabe quais fontes estão assim.
- **Direção e escrita:** da direita para a esquerda (`page-progression-direction`,
  `dir`), e escrita vertical (`writing-mode`, livros japoneses e chineses), com ruby.
- **Livros de página fixa** (`rendition:layout pre-paginated`): cada página é um
  XHTML de tamanho fixo, como num livro infantil ou num quadrinho em EPUB.
- **Outros:** SVG, MathML, áudio e vídeo, scripts (que o Xylem nunca roda).

## Três caminhos

### A. Um motor de HTML e CSS completo: o Blitz

O Blitz (DioxusLabs) junta o Stylo (o CSS do Servo e do Firefox), o Taffy (caixas,
flexbox, grid) e o Parley (texto), e desenha com o Vello. Daria o CSS quase inteiro, com
a cascata certa.

- **Contra:** ainda é experimental (os crates estavam em `0.1.0-alpha`), puxa o Stylo
  inteiro (dezenas de crates do Servo; o binário cresceria muito), o desenho foi feito
  para GPU (o caminho do `vello_cpu` é novo), e o Xylem dependeria do ritmo de um
  projeto que muda de forma a cada versão. Um motor de navegador inteiro é também a
  maior superfície possível para um arquivo hostil.

### B. Um compositor nosso, sobre peças da Linebender que já estão na árvore (recomendado)

- **Texto: o Parley** (Linebender), o mesmo que o Blitz usa: texto rico (faixas com
  fonte, tamanho, peso, estilo, espaçamento, sublinhado), forma dos glifos pelo HarfRust
  (a tradução do HarfBuzz para Rust), bidirecional, quebra de linha, alinhamento com
  justificado, troca de fonte quando falta um caractere, e caixas dentro da linha (para
  as figuras pequenas). As fontes são lidas pelo `skrifa`, que já está na árvore pela
  `hayro`.
- **Desenho: o `vello_cpu`**, que já está na árvore pela `hayro` e desenha um trecho de
  glifos (`glyph_run`) com o recurso `text`, que hoje está desligado. As figuras, as
  linhas e as marcas da pesquisa vão no mesmo desenho.
- **CSS: um subconjunto nosso**, com o `cssparser` (o leitor de CSS do Servo, só o
  tokenizador) e uma cascata pequena: seletores de elemento, classe, id, descendente e
  filho, a especificidade, o atributo `style`, a herança, e as unidades px, pt, em, rem
  e %. O que não está no subconjunto é ignorado, como um leitor de ebook faz.
- **Caixas:** fluxo de blocos (margens, recuo, alinhamento), listas, tabelas simples,
  figuras (largura máxima do quadro), quebras de página. Sem `float` e sem flexbox no
  começo: um livro raramente precisa deles, e a figura flutuante vira um bloco.
- **A favor:** o Xylem decide cada coisa que lê e cada teto; o tamanho cresce pouco
  (Parley, HarfRust, `cssparser`, e as fontes de reserva); e o desenho é o mesmo do PDF.
- **Contra:** é trabalho de verdade (abaixo, em etapas), e o CSS será sempre um
  subconjunto: um livro que dependa de CSS elaborado sai mais simples que no Apple Books.

### C. Sem desenhar páginas: o protocolo de tamanhos de texto do Kitty

O Kitty (desde a 0.40) tem um protocolo para escrever texto em tamanhos maiores
(títulos em dobro, por exemplo). Barato, mas continua sendo a fonte do terminal, de
largura fixa, sem itálico de verdade onde o terminal não tem, e só no Kitty. Não atende
o pedido; fica como melhoria possível do modo texto.

## O desenho do caminho B

### Onde roda

Num processo à parte, como o PDF: o mesmo `xy`, com outro argumento (`--book-worker`),
os mesmos tetos de memória e tempo, e a mesma prisão do kernel no Linux (Landlock e
seccomp: o processo abre o livro antes de se prender e só lê dele). O livro inteiro é
hostil: o XHTML, o CSS e, principalmente, as fontes embutidas, o ponto clássico de
ataque a um leitor. O `skrifa` é Rust sem `unsafe` próprio e passa pelo fuzzing do
Google, mas a prisão é o que segura um erro que escape.

Os pedidos seguem os do PDF: abrir (os capítulos e o sumário), compor um capítulo num
tamanho de página e de fonte (quantas páginas deu), desenhar uma página (a figura, os
links e as caixas dos caracteres, para a pesquisa e para o `R`).

### As fontes

- **As do livro**, pelo `@font-face`: desofuscadas (IDPF e Adobe), TTF, OTF e WOFF (zlib,
  que já temos); WOFF2 pede o `brotli` (já na árvore) e as transformações das tabelas,
  numa etapa própria. Tetos: tamanho de cada fonte, número de fontes. Sem hinting (o
  interpretador de instruções TrueType é a parte mais complexa de um leitor de fontes, e
  em telas de alta densidade não faz falta).
- **As de reserva**, para o que o livro não traz: embutidas no Xylem (decisão 2), uma
  serifada e uma sem serifa com latim, grego e cirílico, em quatro estilos, e uma
  monoespaçada, todas de licença livre (OFL): por exemplo a Literata (feita pelo Google
  para ler livros) e a família Noto. Custo a medir: alguns MB. CJK não cabe embutido (só
  uma fonte chinesa tem dezenas de MB): um livro em chinês sem fonte própria usaria as
  do sistema, se a decisão 2 permitir, ou mostraria o modo texto.
- **Uma opção para ignorar as fontes do livro** e usar sempre as de reserva, como os
  leitores de ebook têm.

### A página

- **Do tamanho do quadro**, em pixels (células vezes o tamanho da célula), com margens.
  O tamanho da fonte parte da altura da célula e muda com `+` e `-`, que compõem de novo
  (não ampliam a figura).
- **Duas lado a lado** num quadro mais largo que alto, como no PDF e nos quadrinhos.
- **Paginação por capítulo, sob demanda:** compor um capítulo é rápido (o Parley compõe
  milhares de linhas em milissegundos); o total de páginas do livro é calculado em
  segundo plano, e o rodapé diz `page 12 of ~340` até saber.
- **Linhas viúvas e órfãs** e as quebras pedidas pelo CSS; a hifenização numa etapa
  própria (decisão 3), porque o justificado sem ela abre buracos nas linhas estreitas.
- **Noite** (`N`), como no PDF: as cores invertidas.

### O que continua igual

- **O modo texto** fica: num terminal sem gráficos é o único, e com gráficos uma tecla
  troca entre os dois (decisão 4). `R` guarda o lugar como capítulo e posição no texto,
  o que vale nos dois modos: trocar de modo não perde a página.
- **Sumário (Tab), notas, links, pesquisa, `I`**: os mesmos, com os resultados marcados
  na página e os links clicáveis, como no PDF.

## O livro é hostil

- **CSS:** tetos para o tamanho de cada folha, o número de regras, seletores por regra e
  a profundidade da cascata; números absurdos (`font-size: 1e9px`) cortados a faixas
  razoáveis; `url()` só para partes do pacote (fontes e imagens), nunca para fora.
- **XHTML:** o leitor de hoje (sem DTD, com limites de profundidade e de elementos).
- **Fontes:** tamanho e número limitados, só por partes do pacote, sem hinting.
- **Composição:** teto de linhas por capítulo, de elementos por página, de tempo por
  página (o processo é morto, como no PDF), e da memória.
- **Nada roda:** scripts, formulários e mídia continuam só citados no relatório.

## O custo

- **Binário:** o Parley, o HarfRust e o `cssparser` (alguns MB) e as fontes de reserva
  (alguns MB, conforme a decisão 2). O `vello_cpu` e o `skrifa` já estão lá.
- **Código:** o maior trabalho é a cascata do CSS e as caixas; o texto e o desenho vêm
  prontos.

## Etapas

1. **Protótipo e medição:** um capítulo composto com as fontes de reserva, negrito,
  itálico, títulos, justificado, desenhado pelo `vello_cpu` no Kitty, num processo à
  parte. Medir o tempo de composição, a memória e o crescimento do binário. Se o
  resultado não convencer, o estudo para aqui.
2. **O CSS do livro** (o subconjunto e a cascata) e **as fontes do livro**
  (desofuscação, TTF, OTF, WOFF).
3. **O leitor:** paginação, duas páginas, `+` `-`, margens, `R` comum aos dois modos,
  sumário, a tecla que troca de modo.
4. **Figuras, links, notas e pesquisa** na página.
5. **Listas, tabelas, hifenização, WOFF2, a escolha da fonte** (as fontes do sistema
  que a pessoa configurar, com `F`; ver "A escolha da fonte", abaixo) **e os parágrafos
  cortados pela conversão** (ver "Os parágrafos cortados", abaixo).
6. **Os manuais** nas seis línguas.

Ficam fora, de começo: livros de página fixa, escrita vertical e ruby, SVG, MathML.

## Para o autor decidir

**Decidido pelo autor:** aprovado em 2026-12-13, as quatro como recomendadas.

1. **O caminho B** (recomendado), contra o Blitz (mais CSS, muito mais peso e risco) e
   contra o protocolo de tamanhos do Kitty (barato, mas não é o pedido).
2. **As fontes de reserva embutidas** (recomendado: o resultado é o mesmo em qualquer
   máquina, inclusive num servidor por SSH, onde quase não há fontes), contra usar as
   fontes do sistema (binário menor, mas cada máquina mostra o livro de um jeito, e ler
   arquivos de fonte do sistema é mais um caminho até o processo preso).
3. **A hifenização** numa etapa própria (recomendado), com os padrões de Knuth-Liang
   das línguas mais comuns embutidos (o crate `hyphenation`), contra não hifenizar e
   deixar o justificado desligado por padrão.
4. **A tecla que troca entre texto e páginas**: `T`, como no PDF, onde ela já alterna
   entre as páginas e o texto (recomendado; `g` e `G` são o "ir para" do viewer). Hoje
   o `T` de um FB2 mostra o XML dele: esse XML passaria a ficar no `H` e no `D`, com os
   bytes, ou numa tecla própria. O modo de abertura num terminal com gráficos é a
   pergunta junto: páginas (recomendado) ou texto.

## Fontes da pesquisa

- [Parley (Linebender)](https://github.com/linebender/parley) e
  [a documentação](https://docs.rs/crate/parley/latest)
- [Blitz (DioxusLabs)](https://github.com/DioxusLabs/blitz) e
  [blitz-renderer-vello](https://docs.rs/crate/blitz-renderer-vello/latest)
- [vello_cpu](https://docs.rs/crate/vello_cpu/0.1.0)
- [A ofuscação de fontes do IDPF](https://idpf.org/epub/20/spec/FontManglingSpec.html)
  e [a variante da Adobe, num exemplo](https://gist.github.com/Earnestly/7cd5f1a52f4a6d299fca68d25dd6fa6b)

## Implementação

### Etapa 1 (2026-12-13, branch `ebook-pages`): o protótipo

Feita com o autor fora, que autorizou as decisões e os commits (sem push); as decisões
tomadas estão marcadas com **Decidido na ausência do autor**, para ele rever.

- **`src/viewer/typeset/`**, ainda sem ligação com o viewer:
  - `fonts.rs`: as fontes de reserva registradas no Parley, sem nenhuma fonte do
    sistema (`system_fonts: false`; o recurso `system` do Parley desligado). Toda
    família genérica (`serif`, `sans-serif`, `monospace`) e toda reserva caem nelas.
  - `blocks.rs`: o XHTML de um capítulo lido pelo leitor de XHTML dos ebooks (sem DTD,
    profundidade, tempo) em blocos (parágrafo, título 1 a 6, citação, item de lista com
    o marcador, texto pré-formatado, linha horizontal), cada um com trechos de negrito,
    itálico, monoespaçado, sobrescrito, subscrito, sublinhado, riscado e `small`. Os
    espaços colapsam como no HTML; `head`, scripts e estilos ficam de fora. Tetos: 100
    mil blocos, 64 KiB por bloco, 8 MiB por capítulo.
  - `layout.rs`: cada bloco composto pelo Parley (a família, o tamanho por tipo de
    bloco, altura da linha 1,4, negrito, itálico, sobrescrito e subscrito pelo
    `VerticalAlign`, sublinhado e riscado), justificado ou não, com o recuo da primeira
    linha depois de outro parágrafo, como num livro. As linhas vão para páginas: uma
    página tem linhas inteiras, um título leva consigo duas linhas do que vem depois, e
    um parágrafo não deixa a primeira linha sozinha no pé da página. Teto de 200 mil
    linhas por capítulo e de tamanho de fonte (6 a 200 px).
  - `draw.rs`: a página desenhada pelo `vello_cpu` (o recurso `text` ligado): glifos
    pretos sem hinting, sublinhado e riscado, as linhas horizontais, sobre papel branco.
    Tetos: 24 milhões de pixels e 65535 de lado.
  - `epub::chapter_texts`: o XHTML dos capítulos na ordem do spine, com os limites do
    livro lido como texto; capítulos cifrados e que não são XHTML ficam de fora.
- **Decidido na ausência do autor:**
  - **As fontes de reserva são a Noto Serif** (regular, itálico, negrito, negrito
    itálico), copiadas do pacote `fonts-noto-core` desta máquina, sem baixar nada; a
    licença OFL e os direitos estão em `assets/fonts/OFL.txt`, e as fontes vão no
    crate (`include` do `Cargo.toml`). 2,4 MB. A sem serifa e a monoespaçada ficam para
    quando o CSS pedir por elas (etapa 2): até lá, tudo sai em Noto Serif. A Literata,
    citada no estudo, não está instalada aqui.
  - **O protótipo roda no próprio processo, nos testes**: o processo à parte, com a
    prisão, entra com o leitor (etapa 3), quando há páginas para pedir. Nada do que foi
    feito chega ao usuário ainda.
  - **Para ver as páginas**, um teste ignorado (`typeset_measure`) compõe um livro
    inteiro e grava em `~/.cache/xt-dev/book-pages/` as quatro primeiras páginas do
    capítulo mais longo, em PNG: `kitty +kitten icat` as mostra no terminal.
- **Medido** (binário de release, página de 1000 x 1400 pixels, texto de 28 px,
  justificado):

  | Livro | Capítulos | Linhas | Páginas | Compor tudo | Desenhar uma página |
  |---|---|---|---|---|---|
  | O Hobbit (português) | 5 | 9.863 | 313 | 100 ms | 10–11 ms |
  | The Grand Design | 20 | 4.805 | 164 | 51 ms | 10–12 ms |
  | Purgatório (Dante) | 4 | 6.275 | 199 | 70 ms | 6–10 ms |

  **O binário** de release cresce 4,4 MB (de 33.083.512 para 37.501.304 bytes), medido
  com um build à parte que chama o compositor (como nada do programa o chama ainda, o
  build do branch descarta tudo e cresce só 35 KB): 2,4 MB das fontes e uns 2 MB de
  código (o Parley, o HarfRust, o desenho de glifos do `vello_cpu` e uma segunda versão
  do `skrifa`, a 0.49 do Parley ao lado da 0.50 da `hayro`).

  Compor o livro inteiro de uma vez custa menos que desenhar dez páginas: o total de
  páginas pode ser exato desde a abertura, sem o `~` previsto no estudo.
- **Visto nas páginas:** acentos, aspas e travessões certos, ligaduras (`fi`), itálico
  e negrito nas fontes certas, recuo de parágrafo, linhas órfãs evitadas. Sem a
  hifenização, o justificado abre espaços largos em algumas linhas (a etapa 5). O que
  depende do CSS do livro ainda não aparece: uma capitular feita com imagem ou estilo
  próprio, uma epígrafe alinhada à direita.
- **Testes:** os blocos (os tipos, os trechos, as listas, o que fica de fora, os
  tetos, o DTD recusado), a composição (cada linha em uma página só, em ordem, dentro
  da altura; as linhas justificadas chegando à margem; o título maior; negrito,
  itálico e regular em três fontes) e o desenho (tinta dentro das margens, papel fora,
  pixels opacos, os tetos).
- **Conclusão da etapa 1:** o caminho B se confirma. O Parley e o `vello_cpu` dão um
  livro impresso de boa qualidade, rápido o bastante para compor o livro inteiro na
  abertura. Próxima: a etapa 2 (o CSS e as fontes do livro).

### Etapa 2 (2026-12-13, branch `ebook-pages`): o CSS e as fontes do livro

Também feita com o autor fora; as decisões estão marcadas como na etapa 1.

- **`tree.rs`:** o XHTML do capítulo vira uma árvore de elementos e textos (o CSS
  precisa dos pais e do irmão anterior de cada elemento), com as folhas que o capítulo
  cita, na ordem: `<link rel="stylesheet">` e o texto dos `<style>`. Tetos: 200 mil
  elementos, 8 MiB de texto, 64 folhas, 1 MiB de `<style>`.
- **`css.rs`:** a cascata.
  - **Decidido na ausência do autor: o `simplecss`** (Linebender, MIT/Apache, sem
    `unsafe`), e não o `cssparser`, citado no estudo: o `simplecss` já lê CSS 2.1,
    ordena as regras por especificidade e compara os seletores (elemento, classe, id,
    atributo, descendente, filho, irmão adjacente, `:first-child`, `:lang`) com a
    árvore, por um `Element` que escrevemos sobre ela. Ele pula as regras com `@`: o
    `@font-face` é lido à parte (`font_faces`), com o `DeclarationTokenizer` dele.
  - **A ordem:** a folha própria do Xylem para o HTML (`USER_AGENT`: o que é bloco, o
    que some, títulos, negrito, itálico, citações, listas, `p + p` com recuo, como num
    livro impresso), as folhas do livro na ordem do capítulo, o atributo `style`, e os
    `!important` por último.
  - **As propriedades:** `display` (bloco, em linha, item de lista, nenhum),
    `font-family`, `font-size` (px, pt, pc, in, cm, mm, em, rem, ex, %, as palavras
    `small` a `xx-large`, `smaller`, `larger`), `font-weight` (inclusive `bolder` e
    `lighter`), `font-style`, `font-variant: small-caps` (pela variante `smcp` da
    fonte), `text-align`, `text-indent`, `line-height`, `letter-spacing`,
    `text-transform`, `white-space`, `text-decoration`, `vertical-align`, `margin` e os
    quatro lados, `page-break-before/after` e `break-before/after`, e `inherit`. O
    resto é ignorado.
  - **Os pixels:** 16 pixels de CSS são o tamanho do texto de um parágrafo na página
    (`medium`); `%` horizontal é da largura da coluna.
  - **Tetos:** 4.000 regras por capítulo, 64 declarações num `style`; tamanho de fonte
    de 6 a 200 px; comprimentos até 10.000 px; margens até meia coluna e 20 linhas;
    nenhum bloco mais estreito que um quinto da coluna; e, passado o prazo, as regras
    do livro deixam de ser comparadas (fica a folha do Xylem).
- **`blocks.rs`** reescrito: os blocos saem dos estilos calculados (cada elemento de
  bloco ou item de lista é um bloco; os trechos, no estilo dos elementos em linha em
  que estão), com as margens dos blocos em volta somadas, o espaço acima do bloco (o
  maior entre a margem de baixo do anterior e a de cima dele) e as quebras de página.
- **`layout.rs`:** cada trecho na sua família (a lista do CSS, terminada pela serifada
  do Xylem), tamanho, peso, inclinação, versalete, espaçamento, sobrescrito e
  subscrito; cada bloco no seu alinhamento, recuo, altura de linha e margens; a quebra
  de página pedida pelo livro.
- **As fontes do livro** (`fonts.rs`, `book.rs`, `epub::pages_source`):
  - `pages_source` entrega os capítulos, as folhas (até 200, 1 MiB cada, 4 MiB ao
    todo) e as fontes do pacote (até 64, 16 MiB cada, 64 MiB ao todo), as ofuscadas
    já desofuscadas: IDPF (os primeiros 1040 bytes com o SHA-1 do identificador, sem
    os espaços) e Adobe (os primeiros 1024 com os 16 bytes do UUID). O SHA-1 vem do
    crate `sha1` 0.11, que usa o mesmo `digest` do `sha2` que já estava na árvore.
  - Cada `@font-face` de cada folha é registrado com o nome de família que a folha
    usa, o peso e a inclinação dele; o arquivo é achado no livro pelo endereço,
    relativo à folha, nunca fora do livro (`locate`).
  - TTF, OTF, coleções e WOFF (desempacotado aqui: cada tabela inflada pelo `flate2`,
    até 64 tabelas e 16 MiB). WOFF2 fica para a etapa 5, como no estudo.
- **Medido** (release, página de 1000 x 1400, 28 px):

  | Livro | Folhas | Fontes do livro | Páginas | Compor tudo |
  |---|---|---|---|---|
  | O Hobbit | 1 | nenhuma | 367 | 108 ms |
  | The Grand Design | 1 | 4 (ofuscadas, registradas) | 163 | 66 ms |
  | Purgatório | 1 | nenhuma | 264 | 84 ms |
  | O Castelo Animado | 2 | nenhuma | 461 | 99 ms |
  | Modern C | 1 | 1 WOFF2 (não lida) | 713 | 305 ms |
  | Freakonomics | 1 | nenhuma | 490 | 124 ms |

  O total de páginas mudou da etapa 1 porque agora as margens, os tamanhos e as
  quebras são os do livro.
- **Visto nas páginas** do The Grand Design: o texto na fonte do próprio livro
  (desofuscada), a epígrafe recuada e em itálico, a assinatura alinhada à direita, o
  começo do capítulo e os nomes em versalete. A primeira página do capítulo sai em
  branco: o título é uma imagem dentro do `<h1>` (etapa 4) e o parágrafo seguinte pede
  uma quebra de página; a capitular também é imagem.
- **Testes:** a árvore (elementos, irmãos, pais, folhas, tetos), a cascata (a folha do
  Xylem, especificidade, ordem, `!important`, `style`, unidades, herança, valores
  hostis cortados, `display: none`, quebras, `text-transform`, `@font-face`), os
  blocos a partir do CSS (alinhamento, margens, recuo, versalete, quebra), a
  composição (quebra pedida, sem espaço no topo da página, alinhado à direita,
  margens), o WOFF (as mesmas tabelas, os mesmos bytes; o que não é fonte e um WOFF
  que mente, recusados), a desofuscação (as duas, ida e volta), os endereços (nunca
  fora do livro) e um capítulo composto na fonte do livro, vinda de um WOFF.
- **Próxima:** a etapa 3, o leitor: ligar tudo ao viewer num processo à parte, com a
  prisão, paginação, duas páginas, `+` `-`, `R` comum aos dois modos e `T` entre texto
  e páginas.

### Etapa 3: o roteiro (proposto em 2026-12-13)

O leitor de páginas já existe: os quadrinhos e o PDF passam pelo `comic::Comic`, que
vira páginas, mostra duas lado a lado, lê adiante, guarda o lugar com `R`, tem o `I` e o
mouse. O livro entra como mais uma fonte de páginas dele, como o PDF entrou.

- **3a. O processo do livro: `xy --book-worker MEM PATH [free]`**, no molde do PDF:
  - Lê o arquivo inteiro para a memória (até 512 MiB, como o PDF) e só então se prende
    (`pdf::sandbox`, o mesmo Landlock e seccomp, agora sem nenhum arquivo aberto: o
    ZIP é lido da memória). Teto de memória pelo `pdf::limits`.
  - As mensagens nos mesmos quadros do PDF (`read_frame`, `write_frame`), com os
    pedidos:
    - `Open`: lê o pacote (`epub::pages_source`, um FB2 fica para depois) e registra as
      fontes; responde quantos capítulos e o sumário (título, capítulo).
    - `Typeset { largura, altura, margem, tamanho, justificado }`: compõe o livro
      inteiro (medido: 50 a 300 ms); responde, para cada página, o capítulo e onde
      ela começa no texto do capítulo, de 0 a 1.
    - `Render { página }`: a figura da página.
  - O `Process` do cliente do PDF passa a servir aos dois (o argumento e os bytes de
    cada pedido); o do livro tem os mesmos prazos, mortes e `Failure`.
- **3b. No leitor:**
  - `comic::Source::Book`: as páginas só são compostas quando o tamanho do quadro é
    conhecido; um quadro novo (outro tamanho do terminal, uma ou duas páginas) ou `+`
    e `-` (o tamanho da letra, em passos) compõe de novo, e a página na tela passa a
    ser a que contém o mesmo lugar do texto.
  - Duas páginas lado a lado num quadro mais largo que alto, cada uma com metade da
    largura; uma só, com a largura toda (até uma largura de leitura confortável,
    centrada).
  - `V` num EPUB, num terminal com gráficos, abre as páginas; sem gráficos, o texto,
    como hoje. `T` troca entre os dois, no mesmo lugar: o capítulo e a fração do
    texto dele, nos dois sentidos.
  - `R`: o registro do livro de hoje (capítulo e linha), o mesmo nos dois modos; nas
    páginas, a linha vem da fração do capítulo, e volta a ela ao abrir.
  - `Tab`: o sumário do livro, que leva à primeira página do capítulo.
  - `N` (noite), `I` e o mouse como no PDF.
- **3c. Testes, verificações e esta seção**, com as medidas.

Ficam para depois: o FB2 em páginas (o `T` dele continua mostrando o XML até lá), e a
fração dentro do capítulo como lugar exato (ela erra por uma página, no máximo, porque o
texto do modo texto e o das páginas não são contados igual).

### Etapa 3 (2026-12-13, branch `ebook-pages`): o leitor

Feita pelo roteiro acima, aprovado pelo autor.

- **O processo do livro** (`typeset/worker.rs`, `protocol.rs`, `client.rs`):
  `xy --book-worker MEM PATH [free]`. Abre o arquivo, se prende com o mesmo Landlock e
  seccomp do PDF (`pdf::sandbox`, sem mudar a lista de chamadas), lê o arquivo inteiro
  (até 512 MiB) só com `read`, e lê o ZIP da memória. Os pedidos `Open`, `Typeset` e
  `Render` vão nos quadros do PDF; cada resposta é conferida ao chegar (contagens que
  os bytes não comportam, lugares fora de 0 a 1, capítulos inexistentes no sumário, uma
  figura de outro tamanho que a página pedida). O `Process` do cliente do PDF passou a
  servir aos dois (`Process::start(arg, ...)`, `ask_frame`); o do livro abre de novo e
  recompõe na página de antes quando o processo morre, até três mortes seguidas.
- **Os capítulos numerados como no modo texto:** `pages_source` agora tem um capítulo
  para cada parte do spine (vazio quando cifrado ou não XHTML), e traz o sumário com o
  capítulo de cada entrada.
- **Onde cada página começa:** `Typeset::starts`, a fração dos bytes do texto do
  capítulo antes da primeira linha da página; não muda com o tamanho da página nem da
  letra, e é o que liga as páginas ao texto.
- **No leitor de páginas** (`comic::Source::Book`): a lista de páginas só fica pronta
  quando o livro é composto pela primeira vez; outro tamanho de quadro, uma ou duas
  páginas, ou `+` `-` pedem outra composição (uma de cada vez; a última pedida vence),
  e a página na tela passa a ser a que contém o mesmo lugar (`Update::Relaid`). O
  sumário do livro vira o sumário do PDF, com a primeira página de cada capítulo, e
  assim `Tab`, `]` e `[` são os do PDF.
- **No viewer:**
  - `V` num EPUB (não FB2, não comprimido, no disco), num terminal com gráficos: o
    texto é lido como sempre e o livro abre nas páginas (`start_book`).
  - **A página:** o quadro inteiro, ou metade dele quando duas páginas cabem lado a
    lado (a opção `spread` e um quadro mais largo que alto); uma página sozinha nunca é
    mais larga que 4/5 da altura. A letra é a altura da célula vezes o `+` `-` (passos
    de 15%, de 50% a 300%; `0` volta a 100%); a margem, duas vezes a letra, até 1/8 da
    largura.
  - **`T`** troca entre as páginas e o texto: das páginas, o texto na linha que
    corresponde à fração da página no capítulo; do texto, a página que contém a
    fração da linha.
  - **`R` e o relógio da leitura** são os do texto, nos dois modos: nas páginas, o
    viewer põe o texto na linha da página, faz o que o texto faz, e volta
    (`with_book_text`). Ao abrir um livro lembrado, as páginas abrem no lugar
    guardado.
  - **`I`** mostra o relatório do livro, que é o do texto. **`N`** inverte as cores.
    `+` `-` `0` mudam a letra; os números, `>` `<` e `X` não fazem nada num livro.
  - Uma falha do processo do livro volta ao texto, com a razão no rodapé.
- **Medido** com os livros do autor, pelo processo preso (Landlock ABI 8 e seccomp), no
  build de debug que os testes usam (o de release é umas quatro vezes mais rápido):
  The Grand Design abre em 49 ms, compõe 163 páginas em 272 ms e desenha uma página em
  8 a 17 ms; O Hobbit compõe 367 páginas em 436 ms; Modern C, 713 páginas em 1,25 s.
- **Testes:** o protocolo (ida e volta, respostas que mentem), o processo (abrir,
  compor, desenhar, pedidos fora de ordem, o que não é livro), o cliente (pelo processo
  de verdade, preso), e o viewer (abrir nas páginas com gráficos e no texto sem eles;
  `T` nos dois sentidos no mesmo lugar; `Tab` até o capítulo; `+` com mais páginas no
  mesmo capítulo; `I`; `R` guardado nas páginas e o livro reaberto na mesma página).
  Um teste ignorado (`book_process_measure`) mede um livro de verdade pelo processo.
- **Ainda não:** a pesquisa nas páginas, os links e as figuras (etapa 4); o FB2 em
  páginas; e o leitor visto num terminal com gráficos pelo autor.

### Etapa 4, primeira parte (2026-12-13, branch `ebook-pages`): as figuras

- **As imagens do pacote** vão ao processo do livro com o resto (`pages_source`): as que
  o manifesto lista como `image/*` (não SVG), até 4.000, 32 MiB cada e 256 MiB ao todo,
  nunca as cifradas. O tamanho de cada uma vem do cabeçalho (`image::size_of`).
- **Cada `<img src>`, e cada `<image href>` dentro de um `<svg>`** (uma capa costuma vir
  assim; o SVG mesmo não é desenhado), vira um bloco de imagem, com as margens e as
  quebras do elemento. O endereço é achado no livro como os das fontes (`locate`, nunca
  fora dele); uma imagem que não está lá, ou num formato não lido, não ocupa lugar.
- **O tamanho na página:** um pixel da imagem é um pixel de CSS (16 deles são o tamanho
  da letra), nunca mais largo que o bloco nem mais alto que a página de texto, com as
  proporções; centrada. Uma imagem que não cabe embaixo do que veio antes vai para a
  página seguinte. Uma página que começa por uma imagem tem o lugar do bloco dela no
  texto (a imagem conta como um caractere, para as páginas de imagens seguidas não
  terem o mesmo lugar).
- **O desenho:** o processo decodifica a imagem com os limites do `V` (64 milhões de
  pixels, 512 MiB para o decodificador), no tamanho em que aparece, e a cola sobre o
  papel (a transparência mostra o papel). As imagens já decodificadas ficam guardadas,
  até 256 MiB, para uma página de volta não decodificar de novo. Tudo dentro da prisão:
  a lista do seccomp não precisou mudar.
- **Visto** no The Grand Design: a capa, a página de rosto, a ilustração de abertura, a
  imagem do título do capítulo (antes, uma página em branco), a charge e o mapa com as
  legendas. A capitular, que o livro põe dentro da linha, sai por enquanto como um
  bloco acima do parágrafo. Também compõem e desenham sem erro O Hobbit, O Castelo
  Animado, Modern C e The Golden Ratio.
- **Testes:** o bloco de imagem (`<img>`, `<image>` num SVG, endereço vazio), o tamanho
  (pelos pixels, pela coluna, pela página), a imagem que não cabe numa página nova, a
  que não foi achada, e uma imagem desenhada de verdade pelo processo.
- **Falta nesta etapa:** a imagem pequena dentro da linha (a capitular, um ícone), a
  largura pedida pelo CSS ou pelo atributo (`width: 50%`), e depois os links, as notas e
  a pesquisa nas páginas.

### Etapa 4, segunda parte (2026-12-13, branch `ebook-pages`): a imagem na linha e o tamanho pedido

- **Na linha ou sozinha:** uma imagem entra no texto do bloco onde está, num U+FFFC
  que a representa, e o Parley a compõe como uma caixa do tamanho dela, na linha de
  base, que a linha cresce para conter. Se o bloco não tem outra coisa além de imagens,
  espaços e quebras (o `<p class="center"><img/></p>` de uma figura, a capa), cada
  imagem vira um bloco dela, centrado, como na primeira parte. Um U+FFFC do próprio
  livro é tirado do texto; até 256 imagens por bloco.
- **O tamanho pedido:** `width` e `height` do CSS, e os atributos `width` e `height`
  de `<img>` e `<svg>` (abaixo de toda folha, como no navegador): pixels de CSS, ou uma
  fração da largura do bloco (`width`) ou da altura do texto da página (`height`), até
  dez vezes. A imagem cabe no que pede com as proporções (nunca distorcida); se pede
  as duas, a menor escala vale. Depois, nunca mais larga que o bloco nem mais alta que
  a página. Pedir é também poder aumentar (`width: 100%` numa imagem pequena).
- **Não achada:** sozinha, não ocupa lugar; na linha, é uma caixa sem tamanho.
- **O desenho:** as imagens da linha são coladas, com as da página, depois do texto,
  na posição que o Parley deu à caixa.
- **Visto** no The Grand Design: a capitular de cada capítulo (um `<img>` dentro de um
  `<span>` com `float: left`) agora fica na primeira linha do parágrafo, com o resto da
  linha ao lado dela, e não mais num bloco acima. O texto ainda não a contorna: o
  `float` está para depois.
- **Testes:** a imagem sozinha e a na linha, o U+FFFC do livro, os tamanhos pedidos
  pelo CSS e pelos atributos, a caixa na linha (e a da imagem não achada), o encaixe
  (metade da coluna, a altura da página, 100 × 100, três vezes a coluna, 1em na linha),
  e uma imagem desenhada pelo processo dentro da linha.
- **Falta nesta etapa:** o `float` (o Parley 0.14 tem caixas flutuantes, mas pedem que
  as linhas sejam quebradas por nós), os links, as notas e a pesquisa nas páginas.

### Etapa 4, terceira parte (2026-12-13, branch `ebook-pages`): a pesquisa nas páginas

- **As teclas e a tela são as do PDF:** `/` e `\` procuram a partir da página na tela,
  `}` e `{` vão ao resultado seguinte e ao anterior, Esc para uma pesquisa em curso, e
  o resultado fica marcado em amarelo translúcido na página (e escurece com `N`, como
  o resto). A pesquisa não dá a volta no livro.
- **O texto vem de um segundo processo do livro**, com a mesma prisão, aberto na
  primeira pesquisa e composto nas mesmas páginas da tela, como no PDF: as páginas
  continuam virando enquanto ele lê. Ele responde a um pedido novo, `Text { page }`,
  com o texto da página e a caixa de cada caractere (de 0 a 1 da página). A resposta
  é conferida como a do PDF: no máximo 200.000 caracteres, uma caixa para cada um,
  cada número dentro da página.
- **O texto de uma página:** as linhas de um bloco unidas por um espaço, para achar
  palavras que passam de uma linha à outra; os blocos separados por quebras de linha,
  e cada bloco é procurado sozinho. A caixa de cada caractere vem dos clusters do
  Parley (a justificação incluída); uma imagem na linha não tem caractere. Um
  resultado que passa de uma linha à outra ganha uma marca em cada linha (isso também
  vale para o PDF: um caractere todo abaixo da caixa anterior começa outra).
- **Com `+`, `-` ou outra janela**, as páginas são outras: o processo do texto, o
  resultado e a marca são descartados, e a pesquisa seguinte começa de novo.
- **Testes:** o texto da página (os blocos, as linhas unidas, as caixas dentro da
  coluna, da esquerda para a direita, a caixa de uma palavra sobre a tinta dela), o
  pedido de ida e volta e no processo, um resultado em duas linhas, e a pesquisa no
  visor: uma frase que passa de uma linha à outra, a marca, `}` sem outro resultado, e
  a mesma pesquisa depois de `+`.
- **Limites:** um texto da direita para a esquerda sai na ordem visual de cada linha,
  e um parágrafo que passa de uma página à outra é procurado em cada página
  separadamente.
- **Falta nesta etapa:** o `float`, os links e as notas.

### Etapa 4, quarta parte (2026-12-13, branch `ebook-pages`): as notas e os links

- **As notas saem das páginas,** como no livro para ler: um `aside` cujo `epub:type` é
  `footnote`, `endnote`, `note` ou `rearnote` não é composto.
- **Os blocos guardam os links** (`<a href>`): os bytes do texto, o endereço como o
  livro escreve, e se é a chamada de uma nota (`epub:type` `noteref`, uma classe com
  `noteref` ou `footnote`, ou um `<sup>` em volta ou dentro dele, a regra do modo
  texto mais o `<sup>` dentro). Guardam também os `id` dos elementos e o byte onde
  começam. Até 20.000 links e 50.000 `id` por capítulo, 2.048 bytes por endereço.
- **O processo sabe a página de cada `id`:** ao compor, cada `id` de cada capítulo vai
  para a página que tem o byte dele; cada capítulo, para a primeira página dele.
- **Um pedido novo, `Links { page }`,** devolve os links da página: a caixa de cada um
  (uma por linha, de 0 a 1 da página), o texto (até 64 caracteres), se é chamada de
  nota, e o destino: a parte e o fragmento achados no livro (`locate`, nunca fora
  dele) e a página deles, ou um endereço de fora. A resposta é conferida: até 4.096
  links, cada número dentro da página, cada texto limitado.
- **No visor,** a página do livro chega com os links dela, como a do PDF:
  - **um clique numa chamada** mostra a nota numa caixa sobre a página (a página some
    embaixo, para os gráficos do terminal não a desenharem por cima). O texto da nota é
    o do livro para ler (`reader.notes`), achado pela parte e pelo fragmento (um mapa
    novo, `note_places`). Uma nota que o modo texto não conhece leva à página dela;
  - **Enter** mostra numa caixa as notas chamadas nas páginas da tela, cada uma uma vez,
    ou diz `No notes are called on this page`. ↑↓ rolam, outra tecla fecha;
  - **um clique num link do livro** vai à página dele, e Backspace volta;
  - **um endereço de fora** só é mostrado (`Xylem opens no address`); um lugar que
    não está nas páginas diz `This link leads nowhere in the book`.
- **Medido:** o The Grand Design e O Hobbit compõem no mesmo tempo de antes.
- **Testes:** os links, os `id` e a nota escondida nos blocos; os links de uma página
  pelo processo (a nota, o link para outra página, o endereço de fora, as caixas); o
  pedido de ida e volta; e no visor, Enter com a nota, a tecla que fecha, o link
  seguido e Backspace, e a página sem chamada.
- **Limites:** um link numa imagem (uma capa que leva ao começo) não é clicável; um
  link que começa num bloco e termina em outro fica só na parte do segundo.
- **Falta nesta etapa:** o `float`.

### Etapa 4, quinta parte (2026-12-13, branch `ebook-pages`): a imagem num lado, o texto em volta

- **O CSS lê `float`** (`left`, `right`, `inline-start`, `inline-end`, `none`). Uma
  imagem com `float`, ou dentro de um elemento da linha com `float` (a capitular do The
  Grand Design é um `<img>` num `<span class="dropcaps">` com `float: left`), fica num
  lado: não tem caractere no texto, só o lugar onde vem. Se o bloco não tem palavras
  para contornar a imagem, ela vira uma imagem sozinha, centrada, como antes.
- **A composição:** a imagem é uma caixa flutuante do Parley 0.14 (`FloatedBox`). As
  linhas são quebradas uma a uma (`break_lines`); onde a caixa vem, ela fica no alto da
  linha, no seu lado e depois das que já estão lá, e cada linha ao lado dela começa
  depois dela (ou acaba antes, à direita), com um respiro de um quarto do tamanho da
  letra (`set_line_x`, `set_line_max_advance`). Uma linha nunca fica mais estreita
  que um quinto da coluna. A imagem tem no máximo quatro quintos da largura do bloco.
  A justificação e o recuo da primeira linha seguem valendo.
- **A página:** um parágrafo com uma imagem num lado não começa num pé de página onde
  ela não cabe inteira, e o que vem depois começa embaixo dela quando ela é mais alta
  que o parágrafo. A imagem é desenhada com as linhas onde ela começa.
- **Visto** no The Grand Design: a capitular de cada capítulo fica à esquerda, com as
  duas primeiras linhas ao lado e o resto do parágrafo embaixo, como no livro impresso.
  O Hobbit, O Castelo Animado, The Golden Ratio, Freakonomics e Statistics for
  Epidemiology compõem sem erro e nos mesmos tempos de antes.
- **Testes:** a imagem num lado nos blocos (pelo elemento em volta, por ela mesma, e
  sozinha), as linhas ao lado de uma imagem à esquerda e de uma à direita (com a
  justificação), o bloco seguinte embaixo de uma imagem alta, e uma imagem num lado
  desenhada pelo processo.
- **Limites:** um texto num lado (uma letra grande num `<span>` com `float`, sem
  imagem) continua na linha; uma imagem num lado não passa para o parágrafo seguinte
  (o seguinte começa embaixo dela); um bloco inteiro com `float` (um `<div>`) é
  composto como um bloco comum.
- **Notado, sem relação com o `float`:** a folha do próprio Xylem recua o parágrafo
  que vem depois de outro (`p + p`), e um livro que não recua o primeiro parágrafo de
  um capítulo por não dizer nada (como a classe `nonindent` do The Grand Design, que
  só justifica) sai com esse recuo.
- **A etapa 4 está completa:** as figuras, a imagem na linha, o tamanho pedido, a
  pesquisa, as notas, os links e a imagem num lado.

### A escolha da fonte (aprovada em 2026-12-13, para a etapa 5)

Pedido do autor: trocar a fonte do livro como no Kindle, com as fontes da máquina, sem
embutir mais fontes no Xylem.

- **O padrão não muda** (decisão 2): o livro sai na fonte que ele traz, e no que não
  traz, na Noto Serif embutida; igual em toda máquina e por SSH.
- **A opção `book_fonts`**, só no arquivo de configuração: uma lista de famílias que a
  pessoa quer poder usar (`book_fonts = ["Literata", "Inter"]`), ou de caminhos de
  arquivos `.ttf` e `.otf`. Vazia por padrão.
- **A tecla `F`**, nas páginas, alterna entre a fonte do livro, a Noto Serif e as
  famílias da opção, e compõe o livro de novo, no mesmo lugar, como `+` e `-`. A escolha
  vale para o texto do livro; os títulos e as capitulares feitos de imagem ficam como
  são.
- **Uma fonte do sistema é tratada como hostil**, como as do livro: um arquivo em
  `~/.local/share/fonts` pode ter vindo de qualquer lugar. Por isso:
  - o viewer nunca interpreta uma fonte: o caminho de cada família vem do `fc-match`
    (fontconfig, um programa à parte, no Linux e nos BSDs), ou é o caminho que a pessoa
    escreveu; no macOS e no Windows, só caminhos;
  - o processo do livro recebe os caminhos, abre os arquivos antes de se prender (como
    abre o livro) e só os lê preso, com os tetos das fontes do livro (16 MiB cada, até
    os quatro estilos de cada família, TTF, OTF e coleções);
  - um arquivo que não abre, ou não é uma fonte, fica de fora, e o relatório (`I`) diz
    qual.
- **Por SSH** valem as fontes do servidor, onde o processo do livro roda.
- **O binário não cresce.**

### Os parágrafos cortados (aprovado em 2026-12-13, para a etapa 5)

Visto pelo autor no Purgatório: um EPUB convertido de um PDF tem um `<p>` para cada
pedaço de texto entre as quebras de página do original, e o parágrafo se parte no meio
da frase ("afirmara ter viajado até" / "o Purgatório ( Inferno XXVI)..."). O leitor
obedece ao livro; a correção é juntar o que a conversão partiu, sem juntar o que é
separado de verdade.

- **Dois parágrafos seguidos se juntam** quando:
  1. o primeiro não termina com pontuação de fim de frase (`.` `!` `?` `:` `…`, nem com
     aspas ou parêntese que fecham depois dela);
  2. o segundo começa com letra minúscula;
  3. os dois têm o mesmo estilo (o mesmo elemento, a mesma classe, o mesmo estilo
     calculado), para não juntar um parágrafo com uma legenda, uma citação ou um
     título;
  4. o primeiro é longo (várias linhas na página). É o que protege a poesia: um verso
     termina muitas vezes sem pontuação e o seguinte começa com minúscula, mas é
     curto; o parágrafo cortado pela página costuma ser longo.
- **Junta-se com um espaço**, e o segundo perde o recuo de primeira linha.
- **Ligado por padrão**, com uma tecla que desliga no livro aberto (a decidir qual) e
  compõe de novo; o rodapé diz quantos parágrafos foram juntados.
- **Vale para os dois modos**, o de páginas e o de texto, para que mostrem o mesmo
  livro e o `T` e o `R` continuem no mesmo lugar.
- **Fica de fora:** um parágrafo curto cortado pela página (continua separado, um erro
  raro e inofensivo); o corte antes de um nome ou número com maiúscula ("(século" /
  "XIX)."); e os números de página e cabeçalhos do PDF que a conversão deixou no meio do
  texto ("12", "Purgatório"), que tirar seria arriscado (um número sozinho pode ser do
  livro).

### Etapa 5: o roteiro (aprovado em 2026-12-13)

O estado de cada item no começo da etapa: o marcador de uma lista entra no texto como
uma palavra, sem recuo pendurado nem `list-style-type`; cada célula de uma tabela é um
parágrafo; o Parley já quebra a linha num hífen opcional (`&shy;`) mas não desenha o
hífen; o Brotli que o WOFF2 pede já está na árvore (pelo leitor de PDF), faltando
remontar `glyf` e `loca`.

Seis partes, cada uma com o seu commit:

1. **Os parágrafos cortados**, nos dois modos, como aprovado acima; a tecla que desliga
   é `J`.
2. **A escolha da fonte**, como aprovada acima, mas na tecla `Y`: o `F` já procura
   desde o começo no visor.
3. **As listas:** o marcador pendurado fora do texto, `list-style-type` (disc, circle,
   square, decimal, letras, romanos, none), `start` e `value`.
4. **As tabelas:** colunas da largura do conteúdo, cada célula composta na sua largura,
   a altura da linha da tabela pela célula mais alta, e uma linha da tabela nunca
   cortada entre duas páginas.
5. **O hífen:** desenhado no fim da linha quebrada num `&shy;` do livro. A hifenização
   por dicionário fica de fora por ora (aumenta o binário e pede saber a língua do
   livro).
6. **WOFF2**, com os tetos das outras fontes do livro e testes com arquivos malformados.

### Etapa 5, parte 1 (2026-12-13, branch `ebook-pages`): os parágrafos cortados

- **A regra num lugar só,** `src/viewer/joins.rs`, que os dois modos chamam: o
  parágrafo de antes tem pelo menos 150 caracteres e não termina com `.` `!` `?` `:`
  `…` (com aspas ou parêntese que fecham depois deles), e o seguinte começa com letra
  minúscula. Os dois têm o mesmo elemento e a mesma classe (`p.calibre2`).
- **No modo texto** (`epub.rs`): cada parágrafo guarda o elemento e a classe do bloco em
  que está, o fim do seu texto e quantos caracteres tem. Quando o texto do parágrafo
  seguinte chega e a regra vale, o fim do parágrafo anterior é retirado e o texto
  continua depois de um espaço, sem recuo. Um parágrafo não continua em outro capítulo,
  nem depois de uma quebra de cena. FB2 fica de fora.
- **Nas páginas** (`blocks::join_cut`): os blocos de texto seguidos com a mesma origem e
  o mesmo alinhamento, tamanho e margens, sem quebra de página pedida entre eles e sem
  título, se juntam pela mesma regra. As corridas de estilo, as imagens, os links e os
  `id` do segundo vêm atrás, deslocados. A página pede a junção num bit novo do pedido
  de composição.
- **Ligado por padrão; `J`** desliga e liga, nos dois modos. O texto é lido de novo e as
  páginas são compostas de novo, no mesmo lugar, e o relógio da leitura continua. O
  rodapé diz quantos parágrafos foram juntados, ou que estão como o livro os tem.
- **Visto** no Purgatório: "afirmara ter viajado até" / "o Purgatório (Inferno XXVI)"
  agora é um parágrafo só, nas páginas (página 23). O corte "Marco Polo" /
  "[Longfellow 67]" fica, porque o segundo começa com `[`, como o desenho previa para
  o que não começa com minúscula.
- **O teste de medida** ganhou `XY_FIND`: desenha as páginas em que um texto aparece.
- **Testes:** a regra (o corte, cada pontuação de fim, o parêntese sem ponto, a
  maiúscula, o número, o travessão, o verso curto); o modo texto (junta, não junta uma
  legenda de outra classe nem os versos, desligado não junta); as páginas (as corridas,
  o itálico e o link no lugar); e `J` nos dois modos.

**Ajuste de 2026-12-13, pedido pelo autor** (cortes que ficaram no Purgatório, rodando
o modo texto): em quatro dos cinco casos vistos o primeiro pedaço era curto ("Apesar de
ter dado nome aos personagens e lugares, é preciso" / "conhecê-los..."): o parágrafo
começava no pé da página do PDF. A condição 4 passa de "o primeiro é longo" para **"os
dois juntos têm pelo menos 150 caracteres"**: dois versos quase nunca chegam a isso, um
parágrafo cortado sim. No modo texto, por isso, a junção é decidida quando o segundo
parágrafo termina: o fim do primeiro e o começo do segundo viram o espaço entre eles.
Três pedaços seguidos (curto, médio, longo) viram um. No Purgatório, "é preciso /
conhecê-los", "até onde / sabemos", "tempo em / uma ou mais", "cumprindo penas / que
tem" e "não é / punição" agora são um parágrafo cada. Continuam separados, como o
desenho previa, "como faz / Dante)" (maiúscula) e "confirmada 2 / nas obras" (o número
de página do PDF).


### Etapa 5, parte 2 (2026-12-13, branch `ebook-pages`): a escolha da fonte

Como aprovado em "A escolha da fonte", na tecla `Y`, com uma diferença no caminho dos
arquivos (abaixo).

- **A opção `book_fonts`**, só no arquivo de configuração, vazia por padrão: nomes de
  família ou caminhos de `.ttf`, `.otf` e `.ttc` (`~/` para a pasta pessoal), até 16.
  Um nome é procurado pelo `fc-match` nos quatro estilos (regular, itálico, negrito,
  negrito itálico). O regular tem de ser da família pedida, porque o fontconfig responde
  com outra quando não há. Um estilo que cai em outra família fica de fora, e cada
  arquivo entra uma vez. O app guarda a opção como guarda `pdf_sandbox`, antes de abrir
  o arquivo; a procura roda na linha de execução que abre o livro, fora da tela.
- **O caminho dos arquivos:** o desenho dizia que o processo do livro abriria os
  arquivos antes de se prender. Em vez disso, o viewer lê os bytes de cada arquivo (até
  16 MiB, sem olhar dentro) e os manda num pedido novo, `Face`. O processo, já preso,
  lê a fonte como lê as do livro (skrifa, o mesmo teto, WOFF também) e responde se ela
  serve. A segurança é a mesma: nenhuma fonte é interpretada fora do processo preso.
  Não foi preciso mudar os argumentos do processo nem o que o Landlock deixa abrir, e
  funciona igual no Windows e no macOS. Um processo que morre e começa de novo recebe os
  arquivos de novo.
- **O nome registrado** é de Xylem (`Xylem\u{1}chosen N`), que nenhuma folha de estilo
  de um livro nomeia. O peso e a inclinação são os da própria fonte.
- **A página** leva a fonte num byte a mais do pedido de composição: 0 é a do livro, 1 é
  a Noto Serif, e 2 em diante são as famílias escolhidas. Quando a escolha não é a do
  livro, toda corrida de texto usa só a família escolhida, com a Noto Serif para o que
  ela não tem.
- **`Y`**, nas páginas, passa pela fonte do livro, pela Noto Serif e pelas famílias que
  o processo conseguiu ler, e compõe de novo no mesmo lugar. O `y` continua copiando o
  caminho. O rodapé diz a fonte e, no lugar do relatório (`I`), o que não foi achado
  ("not found: ..."). Sem `book_fonts`, lembra que a opção existe.
- **Visto:** O Castelo Animado em DejaVu Serif (pelo nome; o DejaVu Serif desta máquina
  não tem itálico, então a família ficou com dois arquivos) e The Grand Design em
  DejaVu Sans (pelo caminho, no lugar das quatro fontes do livro), os dois com o
  processo preso (Landlock 8 e seccomp). O teste de medida ganhou `XY_FONT`.
- **Testes:** o protocolo (o pedido `Face`, a resposta `Faced`, uma fonte fora da
  faixa recusada); o layout (a fonte do livro, a Noto Serif, a escolhida, e uma
  escolhida que não foi lida); o processo (só a família com um arquivo legível entra, e
  a página sai diferente); a procura (um caminho, um nome não achado, o escape do
  padrão do fontconfig); e `Y` no viewer.

### Etapa 5, parte 3 (2026-12-13, branch `ebook-pages`): as listas

- **O marcador fora do texto:** o primeiro bloco de cada item leva o marcador à parte,
  no estilo do item. Ele é composto num layout próprio e desenhado à esquerda da
  primeira linha: o fim do marcador fica meia letra antes do texto, e a linha de base
  é a da primeira linha. Não entra no texto do bloco, então a pesquisa e a junção dos
  parágrafos não o veem. Um item nunca é juntado ao anterior. Um marcador mais largo que
  a margem da lista pode avançar sobre a margem da página, mas não passa dela.
- **`list-style-type`** e o atalho `list-style` (a primeira palavra que for um tipo):
  disc, circle, square, decimal, decimal-leading-zero, lower/upper-alpha (e -latin),
  lower/upper-roman, lower-greek e none. A folha de Xylem dá disc ao `ul` e decimal ao
  `ol`; uma lista de pontos dentro de outra recebe circle, e no terceiro nível square.
  Um número que o tipo não sabe escrever (letra para 0, romano depois de 3999) sai em
  algarismos.
- **O atributo `type`** de `ol`, `ul` e `li` (`1`, `a`, `A`, `i`, `I`, ou um nome de
  tipo) fica acima da folha de Xylem e abaixo da do livro.
- **`start`** no `ol` e **`value`** no `li`; depois de um `value`, a contagem segue
  dele. Os dois são limitados a um bilhão para cada lado.
- **`padding-left` e `padding-right`** (e esses lados do atalho `padding`) passam a
  recuar o texto como uma margem, porque nada de borda ou fundo é desenhado. Muitos
  livros recuam a lista assim (`ul { margin-left: 0; padding-left: 2em }`).
- **Visto** no Java: The Legend (página 31): a lista de quadrados que a folha do livro
  pede, com o marcador pendurado e as linhas seguintes de cada item alinhadas ao texto,
  não ao marcador.
- **Testes:** os marcadores (start, value, type sob a folha, os níveis de pontos, none,
  o atalho, cada tipo e os números que ele não escreve, o start enorme); o padding e o
  item que não se junta; o layout (o marcador à esquerda, na linha de base, só no
  primeiro bloco do item, e desenhado).

### Etapa 5, parte 4 (2026-12-13, branch `ebook-pages`): as tabelas

- **Cada célula continua sendo um bloco** (ou vários, um por parágrafo dela), agora com
  a sua célula: a tabela (o número dela no capítulo), a linha, a primeira coluna, as
  colunas que ocupa, e as bordas da tabela. Por isso a pesquisa, os links, as notas e
  o desenho funcionam nas tabelas sem mudança. Cada bloco pertence à tabela mais
  interna em volta dele (até 16 tabelas uma dentro da outra).
- **Uma linha de uma célula só, na primeira coluna, não é linha:** os blocos dela viram
  parágrafos. Assim, uma página posta inteira numa tabela (livros convertidos fazem
  isso: a navegação na primeira linha, a página na segunda) é lida como texto, e uma
  nota debaixo da tabela (`colspan` sobre todas) também. Uma célula sozinha ao lado de
  uma célula de cima que desce (`rowspan`) continua na tabela.
- **`colspan` e `rowspan`:** uma célula que desce várias linhas ocupa a coluna nas
  linhas seguintes, e as células delas vêm depois. A altura dela conta só na primeira
  linha. Até 64 colunas e 1000 linhas por célula; uma célula depois da 64ª coluna vira
  um parágrafo debaixo da tabela.
- **A largura das colunas** vem do conteúdo, como num navegador. Cada célula é medida
  pela largura mínima (as palavras uma debaixo da outra) e pela máxima (sem quebrar as
  linhas):
  - quando a soma das máximas cabe, cada coluna fica na máxima;
  - quando nem a das mínimas cabe, as mínimas encolhem por igual;
  - no meio, cada coluna recebe a mínima mais a mesma fração do que falta até a máxima.

  Uma célula sobre várias colunas alarga essas colunas por igual quando elas não a
  comportam. Entre duas colunas há 0,75 letra.
- **A linha da tabela** fica inteira numa página. Os blocos de uma célula ficam um
  debaixo do outro, as células lado a lado, e a linha tem a altura da célula mais alta.
  Entre duas linhas há 0,4 letra. Uma linha mais alta que uma página é composta como
  parágrafos, uma célula debaixo da outra.
- **O atributo `align`** de `td`, `th`, `tr`, `p`, `div` e dos títulos vira
  `text-align`, acima da folha de Xylem e abaixo da do livro (livros convertidos
  alinham os números das tabelas assim).
- **Visto** no Statistics for Epidemiology (página 28): a página toda numa tabela de
  layout, com a tabela de dados dentro. A tabela 2.1 sai em cinco colunas; os títulos
  com `colspan` ficam sobre as suas colunas, os números alinhados à direita pelo
  `align`, e a nota "Source" e o texto seguem como parágrafos. Na primeira medida, com
  a regra antiga (tabela dentro de célula não é tabela), cada célula saía na largura
  toda.
- **Fica de fora:** bordas e fundos (nada é desenhado em volta das células), `valign`,
  e `width` das colunas e da tabela.
- **Testes:** as células (a linha, a coluna, a linha de uma célula só, a legenda e o
  que vem antes e depois fora da tabela, a tabela dentro de uma célula, `rowspan`, o
  teto de colunas);
  o layout (as colunas na largura das palavras, as células de uma linha na mesma
  altura, a célula longa com a sobra e a linha da altura dela, sessenta linhas sem
  nenhuma cortada).

### Etapa 5, parte 5 (2026-12-14, branch `ebook-pages`): o hífen do `&shy;`

- **O hífen desenhado:** uma linha que o Parley quebrou num hífen opcional (U+00AD)
  ganha um `-` depois dos seus últimos glifos, na linha de base dela e no estilo do
  texto que ela termina (fonte, tamanho, negrito, itálico). O `-` é composto uma vez
  para cada estilo do bloco. A última linha de um bloco não ganha hífen, nem um `&shy;`
  que não quebrou a linha.
- **O lugar do hífen:** a linha que termina num `&shy;` e cujo hífen passaria da margem
  é quebrada e alinhada mais estreita, descontada a largura do hífen; o hífen termina
  na margem, também no texto justificado. Se a linha mais estreita passa a quebrar num
  espaço, ela continua quebrada mais estreita (na largura toda o hífen voltaria) e é
  alinhada na largura toda. Cada linha estreitada muda as de baixo, então as linhas são
  quebradas de novo, no máximo quatro vezes; um hífen que ainda passe depois disso é
  desenhado na margem. Os blocos sem `&shy;` são quebrados uma vez só, como antes.
  Um bloco com imagem ao lado não reserva o lugar: o hífen fica pendurado na margem.
- **A busca:** o `&shy;` não entra no texto da página, e a linha quebrada nele não põe
  espaço, então "Verantwortlichkeit" quebrada em "Ver-" / "antwortlichkeit" é achada
  inteira. O rótulo dos links também perde os `&shy;`.
- **Visto** num EPUB alemão feito para isso em `~/.cache/xt-dev/shy.epub` (nenhum dos 22
  livros daqui tem `&shy;`): "jahrzehnte-", "Ver-" e "jahr-" terminam na margem do
  texto justificado.
- **Fica de fora:** a hifenização por dicionário, como no roteiro.
- **Teste:** um parágrafo com `&shy;` em todas as palavras: cada linha que termina num
  `&shy;` tem um hífen e só elas; o hífen fica depois dos glifos, na linha de base, e
  dentro da coluna; o último `&shy;` do bloco não é desenhado; o texto da página tem as
  palavras inteiras, sem `&shy;`; e há tinta onde o hífen é desenhado.

### Etapa 5, parte 6 (2026-12-14, branch `ebook-pages`): WOFF2

- **O desempacotamento** fica em `src/viewer/typeset/woff2.rs`, chamado por
  `fonts::sfnt` quando o arquivo começa com `wOF2`; o resto (o registro, o desenho sem
  hinting) é o mesmo das outras fontes do livro.
  - O diretório: até 64 tabelas (`MAX_TABLES`), cada uma e a soma delas até 16 MiB
    (`MAX_FONT`), sem tabela repetida, os números UIntBase128 sem zero à esquerda nem
    mais de 32 bits. Transformação só onde a especificação define uma (`glyf` e `loca`,
    `hmtx`); um `loca` transformado não tem bytes próprios; `glyf` e `loca`
    transformados juntos ou nenhum; um `hmtx` transformado pede o `glyf` transformado.
  - O Brotli (o crate `brotli` 8, já na árvore pelo hayro, agora também dependência
    direta) é lido só até o tamanho que o diretório declara, mais um byte: um fluxo que
    desempacota mais que isso (uma bomba) é recusado sem ser lido até o fim.
  - O `glyf` transformado é remontado glifo a glifo dos sete fluxos (contornos,
    pontos, flags, coordenadas, compostos, caixas, instruções), com cada leitura
    conferida contra o fim do seu fluxo: até 65535 pontos por glifo, coordenadas em 16
    bits, caixa obrigatória num composto e proibida num glifo vazio, o bit de
    sobreposição de volta na primeira flag. O `loca` sai no formato que o arquivo pede
    (curto recusado quando o `glyf` passa de 128 KiB) e o `indexToLocFormat` do `head`
    é acertado. O `hmtx` transformado volta com os avanços e, onde o arquivo os omite,
    a borda esquerda de cada glifo como `lsb`.
  - A fonte de saída tem os registros em ordem de tag, com o checksum de cada tabela,
    e não passa de 16 MiB.
  - Uma coleção (`ttcf`) em WOFF2 é recusada.
- **No leitor do EPUB** (`epub.rs`), a extensão `.woff2` passou a contar como fonte
  (antes só pelo tipo do manifesto): um livro que declarasse o arquivo como
  `application/octet-stream` tinha o WOFF2 ignorado.
- **Visto** num EPUB feito para isso em `~/.cache/xt-dev/woff2.epub`, pelo processo
  isolado: Lato regular e itálico, Open Sans Extra Bold (os três com `glyf` e `loca`
  transformados) e Roboto Slab Bold (CFF) saem nas suas fontes, com acentos, aspas e as
  ligaduras fi e fl. A Font Awesome também desempacota. Nenhum WOFF2 real daqui
  transforma o `hmtx`; essa parte é coberta pelos testes.
- **Testes:**
  - A Noto Serif Bold empacotada por um codificador de teste (que transforma `glyf`,
    `loca` e `hmtx` e escolhe a forma de cada ponto como o codificador da
    especificação) volta com as mesmas tabelas byte a byte e os mesmos glifos (pontos,
    instruções, caixas, compostos), e é registrada.
  - O `loca` curto, a sobreposição, uma caixa dada, e `lsb` dados e omitidos.
  - Todas as formas de ponto e os números UIntBase128 e 255UInt16, com os que mentem.
  - Arquivos que mentem: todos os cortes de um arquivo bom, coleção, nenhuma tabela ou
    tabelas demais, tabela acima do teto, tamanhos que não batem, a bomba de Brotli,
    tabela repetida, transformações que não existem ou incompletas, fluxo além do fim.
  - 120 arquivos e 120 `glyf` danificados ao acaso (com semente fixa), sem pânico.
  - No leitor do EPUB, a fonte achada pelo tipo ou pela extensão.

### Etapa 6 (2026-12-14, branch `ebook-pages`): os manuais

- **`viewer.md`, nas seis línguas:** uma seção nova, "A book in pages" (`Um livro em
  páginas`, `Un libro en páginas`, `Un livre en pages`, `Ein Buch in Seiten`,
  `分页阅读电子书`), dentro de "Ebooks", antes das imagens de um livro:
  - onde as páginas abrem (Kitty e Ghostty, EPUB no disco; FB2, livro comprimido e
    Autoview continuam em texto) e o `T` entre os dois modos;
  - a tabela de teclas;
  - a página (a letra, os passos de `+` `-`, as margens, duas páginas com
    `reader_spread`, a recomposição no mesmo lugar, o `R` comum aos dois modos);
  - o que é composto (o CSS, as fontes e a Noto Serif, as imagens, as listas, as
    tabelas, os hífens do `&shy;`, os parágrafos juntados);
  - o `Y` e a opção `book_fonts`;
  - a pesquisa, as notas e os links;
  - a prisão do processo, os tetos das fontes e o recomeço depois de uma falha;
  - o que ainda não existe.

  Na tabela do modo texto entraram `J` e `T`.
- **`configuration.md`, nas seis línguas:** `book_fonts` na lista das opções que só
  existem no arquivo.
- **`config.rs`:** o comentário de `reader_spread` no arquivo padrão diz que ela vale
  também para os PDFs e os livros em páginas.
- **As notas de versão** (`releases.md`) ficam para quando a versão sair, como nas
  outras.
- Os testes do manual (`help::tests`) conferem os títulos, os links e as âncoras de
  cada língua, e o layout de 20 a 200 colunas.

### As letras sem fonte: a reserva por escrita (aprovada em 2026-12-23, branch `book-script-fonts`)

Relato do autor: num Mobipocket de 28 línguas, as páginas em devanágari, tâmil, árabe,
tailandês, chinês e outras saíam só com quadradinhos. Um Mobipocket não traz fontes, e a
Noto Serif embutida só tem latim, grego e cirílico; a decisão 2 dizia que nenhuma fonte do
sistema era lida. O autor aprovou mudar isso para as letras que nenhuma fonte tem.

- **Quem sabe o que falta:** o processo do livro, fechado, que é quem tem o texto e as
  fontes. Pedido novo `Missing`: as letras fora do ASCII do livro, as mais usadas
  primeiro, que nenhuma fonte registrada tem (as do livro, a Noto Serif, as do
  `book_fonts`, as reservas já recebidas); até 64 por resposta. Ficam de fora espaços,
  controles e os caracteres que só dizem como as letras se juntam ou em que sentido correm.
- **Quem procura a fonte:** o viewer, com `fc-match "serif:charset=<hex>"` para a letra
  mais usada das que faltam. O padrão é feito só do número da letra, então nada que o
  livro diz chega à linha de comando. O viewer lê o arquivo como bytes, sem olhar dentro
  (até 32 MiB: a coleção CJK da Noto Serif tem 26 MiB), e manda no pedido novo `Fallback`.
  Depois pergunta de novo, porque uma fonte costuma trazer a escrita inteira. Cada letra
  é tentada uma vez; no máximo 48 tentativas e 24 fontes, 96 MiB no total.
- **Como a fonte é usada:** registrada com um nome do Xylem e posta como reserva de todas
  as escritas, depois das anteriores. O Parley só consulta a reserva quando as fontes do
  texto não têm a letra, e escolhe letra a letra, então uma fonte serve o que tem e nada
  mais. A primeira tentativa usava as amostras de escrita do fontique para decidir a que
  escritas cada fonte servia; não funciona: a amostra do árabe são sinais raros (U+0600 e
  seguintes) que a DejaVu Sans, com todas as letras árabes, não tem.
- **O que não muda:** um livro em que toda letra tem fonte não dispara nenhum `fc-match`
  e não lê fonte do sistema. Onde não há `fc-match` (Windows, macOS) nada muda.
- **Aviso:** com 16 letras ou mais ainda sem fonte, o rodapé diz `Some letters of this
  book have no font on this system: T shows the text`. A nota do `Y` diz quantas fontes
  do sistema foram tomadas.
- **Processo reiniciado:** as mesmas fontes são mandadas de novo, sem perguntar outra vez.
- **Conferido:** no livro do relato, 8 fontes tomadas (sete Noto Serif e a DejaVu Sans
  para árabe e hebraico), abertura em 0,3 s, 238 páginas; páginas em devanágari, japonês
  e árabe (ligado, da direita para a esquerda) conferidas como imagem.
- **Não conferido:** as páginas no Kitty ou no Ghostty, macOS, os BSDs, e um livro com
  fontes próprias que cobrem só parte de uma escrita.
- **Fora:** escolher a reserva pela língua (`lang`) do trecho, que distinguiria chinês de
  japonês na mesma coleção; uma opção para desligar a reserva.
