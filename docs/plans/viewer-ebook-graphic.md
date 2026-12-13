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
5. **Listas, tabelas, hifenização, WOFF2.**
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
