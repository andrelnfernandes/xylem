# PDF no viewer

Pedido do autor em 2026-12-12, depois das imagens, dos livros e dos quadrinhos no
viewer. **Aprovado pelo autor no mesmo dia**, com as sete escolhas de
[Decidido pelo autor](#para-o-autor-decidir) como recomendadas.

## Por quê

No começo do projeto um leitor de PDF não fazia sentido: o Xylem não desenhava
imagens. Agora o viewer mostra imagens (Kitty e Ghostty, meios blocos no resto), lê
livros e lê quadrinhos página a página, em pares, com zoom e com `R`. Um PDF é, para
quem lê, uma sequência de páginas desenhadas: o que falta é quem as desenhe, e isso
agora existe em Rust puro.

O autor pediu o básico de um bom leitor: zoom da página, rotação, duas páginas lado a
lado, pesquisa no PDF inteiro, capítulos, ir para uma página e lembrar onde parou. Na
mesma conversa, Claude acrescentou: ajustar à largura e à página, cortar as margens,
seguir os links internos e voltar, rótulos de página, modo noturno, modo texto quando
o terminal não tem gráficos, o relatório (`I`) e a senha.

## A biblioteca: `hayro`

[`hayro`](https://github.com/LaurenzV/hayro) 0.10 (Apache-2.0 OR MIT), do ecossistema
do Typst: lê, interpreta e desenha PDF em Rust puro. Conferido em 2026-12-12 num
projeto de teste em `~/.cache/xt-dev/pdfprobe`:

- **Nenhum C:** 90 crates na árvore, nenhuma `-sys`, `cc` ou `bindgen`. JPEG
  (`zune-jpeg`), JPEG 2000, JBIG2, CCITT, fontes Type1 e CFF e os CMaps são subcrates
  em Rust. O binário musl estático continua possível.
- **`unsafe`:** `hayro`, `hayro-interpret` e `vello_cpu` (o rasterizador) têm
  `forbid(unsafe_code)`. O `hayro-syntax` só usa `unsafe` com a feature `unsafe`
  (SIMD, `zlib-rs`), que fica desligada.
- **O que dá:** a página em bitmap (`hayro::render`, `render_into` com uma
  transformação, para desenhar só uma parte); cada glifo com o seu Unicode
  (`Glyph::as_unicode`) e a sua posição, pelo `Device` de `hayro-interpret`; senha
  (`Pdf::new_with_password`, RC4 e AES); `Metadata` (o dicionário Info); por página,
  `media_box`, `crop_box` e `rotation`; e o acesso a qualquer objeto
  (`XRef::get`, `root_id`), que é por onde se leem o sumário, os rótulos e os links.
- **O que não dá pronto:** sumário (`Outlines`), rótulos de página (`PageLabels`),
  destinos com nome (`Dests` e a árvore de nomes) e links. As chaves existem no
  `hayro-syntax`; o código que percorre esses objetos é nosso (ver
  [Sumário, rótulos e links](#sumário-rótulos-e-links)).
- **O que o próprio projeto diz que falta:** ele se chama de experimental; sem
  *blending*, isolamento e *knockout groups* (só a aparência de algumas páginas); o
  desempenho ainda não foi trabalhado. Testado contra mais de 1400 PDFs.
- **MSRV 1.92** (o toolchain daqui é o 1.99).
- **Features:** as padrão, `embed-fonts` e `embed-cmaps`. Sem `embed-fonts`, um PDF
  que usa as 14 fontes padrão sem embuti-las (comum em PDFs antigos) sai sem texto ou
  com outra fonte; sem `embed-cmaps`, o texto em chinês, japonês e coreano. O peso
  delas no binário é medido na etapa 1.

### O que ficou de fora, e por quê

| Crate | Por quê |
|---|---|
| `pdfium-render` | Liga ao PDFium (C++) |
| `mupdf` | C, e AGPL-3.0 |
| `pdf_oxide` | Muito grande (OCR, ML, assinaturas, Python), e a renderização é outra feature. Plano B só para o texto, se a ordem de leitura que sai dos glifos do `hayro` decepcionar |
| `lopdf`, `pdf-extract` | Não desenham; junto do `hayro` seriam dois parsers do mesmo arquivo hostil |
| `pdf` (pdf-rs) | Parado |

## O PDF é o arquivo mais hostil do viewer

Um PDF é um programa: fluxos comprimidos dentro de fluxos, objetos que se referem uns
aos outros, fontes embutidas (outro parser), imagens em cinco formatos e uma linguagem
de desenho sem limite de operações. Lendo o código do `hayro-syntax` 0.10:

- **O Flate não tem teto de saída.** Um fluxo de 10 MB que se descomprime em vários
  GB passa, e a memória acaba.
- **`Pdf::new` quer o arquivo inteiro na memória** (`PdfData` é um `Arc<[u8]>`).
- **Nada limita o tempo** de interpretar uma página: um fluxo com milhões de
  operações, ou padrões aninhados, prendem a thread pelo tempo que quiserem.
- **Pânico** num caso não previsto é possível, como em qualquer parser.

Uma thread com `catch_unwind` resolve só o último. Por isso o plano é outro:

### O desenho num processo à parte

O mesmo binário, `xy`, chamado com um argumento escondido, como o `SSH_ASKPASS` já
faz em `src/remote/mod.rs`. Ele lê o PDF e responde a pedidos por pipes. O viewer
nunca abre o PDF com o `hayro`: só fala com esse processo.

- **Os pedidos:** abrir (o caminho, e a senha, se houver, pelo pipe, nunca na linha de
  comando); a estrutura (número de páginas, tamanhos, rótulos, sumário, links,
  `PageLayout`, o relatório); desenhar a página N, numa escala e rotação, inteira ou
  uma parte, num tamanho máximo; o texto da página N, com a caixa de cada caractere.
- **Os tetos, impostos de fora:** no Linux e nos BSDs, `setrlimit` (`RLIMIT_AS`, a
  memória, e `RLIMIT_CORE` zero) antes de ler o arquivo. No Windows, um *Job Object*
  com limite de memória (a `windows-sys` precisa da feature
  `Win32_System_JobObjects`). No macOS o `RLIMIT_AS` não é respeitado: o viewer mede a
  memória do processo (`proc_pid_rusage`) enquanto espera a resposta e o mata acima do
  teto. **Cada pedido tem um tempo máximo**; passou dele, o processo é morto.
- **Morreu, recomeça:** um processo que morreu (pânico, memória, tempo) é trocado por
  outro na próxima ação. A página que o matou diz `This page could not be drawn
  (out of memory)` ou `(took too long)`, e as outras continuam sendo lidas. Três mortes
  seguidas no mesmo PDF param a leitura, com a nota de por quê.
- **A resposta também é hostil:** o viewer confere que o bitmap tem `largura ×
  altura × 4` bytes e está abaixo do teto pedido, e que todo texto vem em UTF-8 válido;
  o texto passa pelo filtro de controles e de direção antes da tela, como nos
  quadrinhos.
- **Esc cancela:** mata o processo se ele estiver no meio de um pedido que ninguém
  espera mais. Virar dez páginas depressa desenha só a última, como nos quadrinhos.
- **O processo não herda nada** além dos pipes: sem terminal, sem variáveis além das
  necessárias.

Em troca, há o custo de copiar o bitmap pelo pipe (uma página do tamanho de uma tela
4K tem 33 MB; medir na etapa 1) e o de manter o processo. A alternativa, desenhar numa
thread, é a [decisão 1](#para-o-autor-decidir).

## Quando o arquivo é um PDF

- **Pelos primeiros bytes:** `%PDF-` em qualquer lugar dos primeiros 1024 bytes (a
  especificação permite lixo antes). A extensão não conta: um `.pdf` sem `%PDF-` abre
  como abriria sem a extensão.
- **Só com `V`** (como os quadrinhos, pelo `c_parsers`), com o arquivo no disco. Um PDF
  dentro de um arquivo compactado ou numa máquina remota diz "A PDF inside an archive
  or on a remote machine: copy it here first" e mostra os bytes.
- **Tamanho máximo do arquivo:** um teto ([decisão 2](#para-o-autor-decidir)), porque
  o processo lê o arquivo inteiro para a memória. Acima dele, a nota diz por quê e
  mostra os bytes.
- **Senha:** primeiro com a senha vazia (a maioria dos PDFs "protegidos" só tem a
  senha do dono, que restringe imprimir e copiar, e abre sem pedir nada). Se não abrir,
  o viewer pede a senha, como o `g` pede a página. A senha não é guardada em lugar
  nenhum, nem no `reading.toml`. Três tentativas erradas mostram os bytes.
- **Sem gráficos no terminal** (nem Kitty nem Ghostty), uma página de texto em meios
  blocos é ilegível: o PDF abre no modo texto
  ([decisão 4](#para-o-autor-decidir)), com a nota `T shows the pages`.

## Como se lê

As teclas seguem as dos quadrinhos e dos livros sempre que a função é a mesma. As
novas estão na [decisão 3](#para-o-autor-decidir).

| Tecla | O que faz |
|---|---|
| Space, PgDn | a página seguinte; numa página ampliada, desce e, no fim, vira |
| PgUp, Backspace | a anterior; ampliada, sobe e, no topo, volta. Logo depois de um salto (sumário, link, `g`), Backspace volta para onde estava, como nos livros |
| ← → | a anterior e a seguinte, com a página inteira na tela |
| Home, End | a primeira e a última |
| `g` | uma página: o número, o rótulo (`iv`, `A-3`) ou `40%` |
| Tab | o sumário: ↑↓ escolhem, letras filtram, Enter vai, Esc fecha |
| `]` `[` | o capítulo seguinte e o anterior |
| `W` | a página na largura da tela |
| `+` `-` `1` | maior, menor, 100% (um ponto do PDF a 1/72 de polegada, pelo tamanho da célula) |
| `0` | a página inteira de novo |
| arraste do mouse | aquela parte da página, do tamanho que couber; um clique, a página inteira |
| `>` `<` | gira 90° no sentido do relógio e no contrário |
| `X` | corta as margens brancas, e de novo as devolve |
| `N` | modo noturno (cores invertidas), e de novo o normal |
| `/` `\` | pesquisa para a frente e para trás no PDF inteiro; `}` e `{` vão ao resultado seguinte e ao anterior (`+` e `-`, que fazem isso nos livros, aqui são o zoom, como nos quadrinhos) |
| `T` | o texto do PDF, e de novo as páginas |
| `R` | lembra onde parou; de novo, esquece |
| `I` | o relatório, e de novo as páginas |
| `H` | os bytes, e de novo as páginas |
| Esc | fecha |

O rodapé diz `page 4 of 320`; com rótulos, `page iv (4 of 320)`; em par,
`pages 4–5 of 320`; e o que estiver ligado: `width`, `200%`, `rotated 90°`,
`cropped`, `night`, `match 3 of 41`.

### Desenhar a página

- **Sempre do tamanho da tela, nunca maior:** o PDF é vetorial, então o zoom não
  amplia um bitmap; desenha de novo, na escala nova. Com zoom, o processo desenha só a
  parte que aparece (`render_into` com a transformação da vista), do tamanho da área
  do viewer em pixels. Nenhum desenho passa de `WHOLE_PIXELS` (24 milhões), e
  o `hayro` não passa de 65535 pixels de lado (`u16`): a escala é cortada antes.
- **Ao mover uma página ampliada** (setas, PgUp, PgDn), o pedaço já desenhado é
  deslocado na hora e o pedaço novo é pedido; quem segura a seta não enfileira
  desenhos: só o último é pedido.
- **A vista é a dos quadrinhos** (`image::View`: escala, centro, largura, limites), e
  o desenho, a `image::Picture`. O que muda é de onde vem a figura: em vez de
  decodificar uma imagem, pede ao processo.
- **A seguinte e a anterior** são desenhadas em segundo plano depois que a atual
  aparece, no tamanho da tela; no máximo três páginas desenhadas em memória.
- **O zoom fica ao virar a página**, como nos quadrinhos; a página nova abre no topo.
- **Nos gráficos do terminal**, a página anterior é apagada ao virar
  (`graphics::forget`).

### Rotação

- `>` e `<` giram a vista de 90 em 90 graus, somados à rotação que a página já tem
  (`/Rotate`). Vale para todas as páginas do PDF até fechar.
- `R` guarda a rotação junto da página (um PDF escaneado de lado), num campo novo do
  `Record`, só escrito quando não é zero.

### Cortar as margens

- `X` acha, numa versão pequena da página já desenhada (como o corte XY dos quadrinhos
  usa `Picture::small`), o retângulo do que não é fundo e passa a mostrar só ele. A
  página inteira e a largura da tela passam a valer para esse retângulo.
- O corte é calculado por página (as margens das pares e das ímpares diferem), com uma
  folga de 2% para não colar no texto. Uma página sem nada (em branco) não é cortada.
- O retângulo vem de pixels desenhados pelo próprio Xylem, não do arquivo: não há o que
  o PDF minta aqui.

### Modo noturno

- `N` inverte as cores da figura antes de ir à tela, no viewer (não no processo): o
  branco vira preto e o texto preto, claro. As imagens da página também se invertem;
  é o que os leitores fazem. Vale até fechar o PDF.

### Duas páginas lado a lado

- **As regras dos quadrinhos** ([viewer-spread.md](viewer-spread.md), a etapa 6 de
  [viewer-comics.md](viewer-comics.md)): a área mais larga que alta e
  `reader_spread = "auto"`; o par é uma imagem só (`Picture::join`); a página
  sozinha fica centrada; uma página mais larga que alta fica sozinha.
- **Quais páginas vão juntas** vem do PDF quando ele diz: `/PageLayout` no catálogo
  `TwoPageRight` ou `TwoColumnRight` põem a primeira sozinha (como um livro impresso:
  1, 2-3, 4-5); `TwoPageLeft` e `TwoColumnLeft` juntam desde a primeira (1-2, 3-4).
  Sem dizer, como um livro impresso ([decisão 5](#para-o-autor-decidir)).
- **Da direita para a esquerda:** `/ViewerPreferences /Direction /R2L` liga a ordem do
  mangá (a página menor à direita, setas invertidas), e `M` liga e desliga, como nos
  quadrinhos.
- **Os tamanhos das páginas** vêm da estrutura (o `crop_box` e a rotação de cada uma),
  todos de uma vez ao abrir: não há o problema dos quadrinhos de só saber o tamanho
  depois de ler a página.

## Sumário, rótulos e links

Código nosso, no processo, sobre os objetos do `hayro-syntax`. Tudo é hostil:

- **O sumário (`/Outlines`):** a árvore de `First`, `Next` e `Kids`, com teto de
  profundidade (32), de itens (10.000) e um conjunto dos objetos já visitados (um
  `Next` que volta a um item anterior não gira para sempre). O título vem em
  PDFDocEncoding ou UTF-16BE, é cortado em 256 caracteres e passa pelo filtro.
- **O destino de cada item:** `/Dest` (uma lista com a página, ou um nome) ou `/A` com
  `/S /GoTo`. Os nomes são procurados em `/Dests` do catálogo e na árvore de nomes
  (`/Names /Dests`), com os mesmos tetos. Um item sem destino válido fica no sumário,
  cinza, e Enter nele não faz nada. A posição dentro da página (`/XYZ` com o topo)
  vale quando a página está na largura da tela: ela abre naquela altura.
- **Tab** mostra o sumário como o dos livros (`src/viewer/reader.rs`), com o item da
  página atual marcado. Sem sumário, Tab diz `This PDF has no contents`.
- **`]` e `[`** vão ao item seguinte e ao anterior do sumário, na ordem das páginas,
  em qualquer nível. Sem sumário, dizem o mesmo.
- **Os rótulos (`/PageLabels`):** a árvore de números, com os mesmos tetos; cada
  faixa com o estilo (`D`, `R`, `r`, `A`, `a`), o prefixo (cortado em 32
  caracteres) e o começo (`/St`, conferido antes de somar, sem estourar). Os números
  romanos e as letras são escritos por nós, com teto (acima de 3999 o romano vira o
  número). `g` aceita o rótulo; dois rótulos iguais vão ao primeiro.
- **Os links:** as anotações `/Link` de cada página, com o retângulo. Um clique num
  link interno (`/Dest`, ou `/A` `/GoTo`) vai ao destino, e Backspace volta. Um link
  externo (`/URI`) **não é aberto**: a nota mostra o endereço (filtrado), que o
  leitor pode copiar da tela.
  `/Launch`, `/GoToR`, `/JavaScript`, `/SubmitForm` e o resto **nunca são seguidos**; a
  nota diz o que é, e o relatório os lista.

## A pesquisa e o texto

- **O texto de cada página** vem dos glifos (`Device::draw_glyph_run`), com a caixa de
  cada caractere na página. A ordem é a do fluxo da página, juntada em linhas pela
  posição: uma linha nova quando a base muda, um espaço quando o intervalo passa de
  uma fração do tamanho da fonte. Ligaduras (`ﬁ`) viram as letras. Um hífen no fim da
  linha fica como está (juntar palavras fica para depois).
- **A pesquisa no PDF inteiro:** o processo extrai o texto das páginas em segundo
  plano, da atual para a frente e depois do começo, e o viewer o guarda (até 64 MiB;
  acima disso, as páginas mais distantes saem e são extraídas de novo se preciso). `/`
  procura a partir da página atual; enquanto a extração não chega, a nota diz
  `Searching page 120 of 320` e Esc para. As regras de comparação são as do viewer:
  sem diferença de maiúsculas e de acentos, com F2 como sempre.
- **O resultado é marcado na página:** a caixa dos caracteres encontrados vira um
  retângulo pintado por cima da figura, no viewer (uma cor translúcida sobre os
  pixels, antes de ir ao terminal). Com zoom, a vista vai até ele.
- **Um PDF sem texto** (escaneado) diz `This PDF has no text (scanned pages?)` na
  primeira pesquisa; OCR fica de fora.
- **`T`, o modo texto:** o texto do PDF inteiro na janela de texto do viewer, uma
  página depois da outra, com uma linha `— page iv (4) —` entre elas. Ali valem a
  pesquisa, o filtro `&` e o Batch de sempre. `T` de novo volta às páginas, na página
  em que o texto estava.

## `R`, o relatório e o Autoview

- **`R`**, como nos livros e nos quadrinhos, no `reading.toml`: `chapter = 0`, `line` =
  o índice da página (a partir de 0), `farthest`, `finished` na última página, e a
  rotação. **A identidade** é o hash dos primeiros `MAX_BOOK_HASH` bytes mais o
  tamanho, como nos quadrinhos ([decisão 6](#para-o-autor-decidir)). O título, só com
  `reading_titles`: o `/Title` do Info, filtrado; nunca o nome do arquivo.
- **`I`, o relatório**, montado com os eventos do `markdown::Builder` como os outros
  relatórios:
  - versão do PDF, número de páginas, tamanho da primeira (em mm e polegadas);
  - o Info: título, autor, assunto, criador, produtor, datas (filtrados e cortados);
  - cifrado ou não, com que algoritmo, e as restrições do dono (imprimir, copiar);
  - quantos itens no sumário, se há rótulos, `PageLayout` e `Direction`;
  - **o que um PDF pode fazer e o Xylem não faz**, como aviso: JavaScript (no
    `/Names /JavaScript`, no `/OpenAction`, em ações `/AA`), `/Launch`, arquivos
    embutidos (`/EmbeddedFiles`, com nome e tamanho declarado), formulários
    (`/AcroForm`, XFA), links externos (quantos, e os endereços, filtrados);
  - quantas atualizações incrementais o arquivo tem (cada `startxref`): um PDF
    assinado e depois alterado mostra uma página diferente da que foi assinada;
  - quantas páginas não têm texto.
- **O Autoview** mostra a primeira página pequena, desenhada pelo processo, com um
  tempo máximo curto (2 s) e o teto de pixels do Autoview (`image::AUTOVIEW`). Passou
  do tempo, ou o PDF é cifrado com senha, mostra o título e o número de páginas.

## Fica de fora

- Editar, anotar, preencher formulários, assinar, imprimir.
- Executar JavaScript, abrir links externos, seguir `/Launch` e `/GoToR`, tocar mídia.
- OCR.
- Validar assinaturas digitais (o relatório só diz que existem).
- Rolagem contínua (as páginas umas embaixo das outras): Space no fim da página já
  vira; pode vir depois.
- O leitor de quadrinhos dentro de um PDF de quadrinhos (`]` de quadro em quadro, a
  grade): em PDF, `]` é capítulo. Fica para quando o autor quiser.
- O conteúdo dos PDFs no índice do `W` (tantivy) e em `contains()`: o mesmo extrator
  serve, mas é outro plano, junto de [query-metadata.md](query-metadata.md).
- Copiar o texto de uma parte da página.
- Restringir o processo com Landlock ou seccomp (no Linux, ele não precisaria abrir
  nada além do PDF): depois, se valer.

## Testes

Os PDFs de teste são montados no próprio teste com a `pdf-writer` (do Typst, Rust
puro, só como dependência de desenvolvimento), nunca guardados no repositório; a
exceção é a da [decisão 7](#para-o-autor-decidir).

- **O processo:** abrir, desenhar, extrair, morrer e recomeçar. Uma bomba de Flate
  morre pelo teto de memória; uma página com milhões de operações, pelo tempo; nos
  dois casos o viewer mostra a nota, a página seguinte abre e o Xylem não cai. Uma
  resposta com o tamanho do bitmap errado é recusada.
- **Hostis, no proptest:** bytes quaisquer e mutações de um PDF válido, pelo
  processo: sempre uma resposta, um erro ou um tempo esgotado, nunca o Xylem caindo
  ou esperando sem fim. Sumário com ciclo, com 100 níveis, com 100 mil itens;
  árvore de nomes com ciclo; `/St` enorme; títulos com escapes e controles de
  direção.
- **A estrutura:** sumário com destinos explícitos, com nome e por `/GoTo`; rótulos
  `i ii iii 1 2 A-1`; `g` com número, rótulo e porcentagem; `PageLayout` nos quatro
  valores e `Direction /R2L`.
- **O texto:** a ordem de duas colunas simples, ligaduras, acentos, a caixa de um
  resultado no lugar certo, com e sem rotação.
- **A vista:** a escala nunca passa do teto de pixels nem de 65535 de lado; o corte
  das margens numa página com margem e numa em branco; a rotação somada ao `/Rotate`.
- **As teclas:** as da tabela, Backspace depois de um salto e sem salto, o rodapé.
- **`R`:** a página e a rotação guardadas e devolvidas.
- **Medir em release**, num PDF de texto, num escaneado e num com muitos vetores (um
  mapa): o tempo de abrir, de desenhar uma página do tamanho da tela, de extrair o
  texto do PDF inteiro, a memória do processo e o peso do `hayro` no binário.

## Etapas

Cada etapa é um PR que passa em `cargo fmt --check`, `cargo clippy --all-targets -- -D
warnings` e `cargo test`.

1. **O processo:** o argumento escondido, os pedidos, os tetos de memória e tempo
   (Linux, Windows, macOS), morrer e recomeçar, a conferência das respostas, os
   testes hostis. A `hayro` entra aqui. Medições anotadas neste plano.
2. **`V` num PDF:** a detecção, a senha, a página do tamanho da tela, as teclas de
   página, o rodapé, as vizinhas em segundo plano.
3. **A vista:** `W`, `+` `-` `1` `0`, o arraste do mouse, desenhar só a parte
   ampliada, a rotação, o corte das margens, o modo noturno.
4. **A estrutura:** o sumário (Tab, `]` `[`), os rótulos e `g`, os links e Backspace.
5. **O texto:** a extração, a pesquisa marcada na página, o modo texto (`T`), e o modo
   texto ao abrir sem gráficos.
6. **Duas páginas, `R`, `I` e o Autoview.**
7. **Os manuais** nas seis línguas, por último, e o README e o site.

## Para o autor decidir

**Decidido pelo autor:** aprovado em 2026-12-12, as sete como recomendadas.

1. **O desenho num processo à parte** (recomendado), contra numa thread do próprio
   Xylem. Na thread é mais simples e mais rápido (sem copiar o bitmap), mas uma bomba
   de Flate ou uma página sem fim derrubam ou travam o Xylem inteiro; só o pânico se
   pega. Um PR ao `hayro` com teto no Flate ajudaria nos dois casos, mas não resolve o
   tempo.
2. **Os tetos:** recomendo 512 MiB para o arquivo, 2 GiB de memória para o processo,
   10 s por página desenhada (o Esc corta antes) e 2 s no Autoview. São estimativas:
   quem implementar mede e anota aqui.
3. **As teclas novas:** `>` `<` para girar (`R` já é lembrar), `X` para cortar as
   margens, `N` para o modo noturno, `T` para o texto, e Tab e `]` `[` como nos livros.
   Os resultados da pesquisa vão com `}` `{` (como os trechos de um patch), porque
   `+` e `-` ficam com o zoom, como nos quadrinhos; nos livros eles são a pesquisa.
4. **Sem gráficos no terminal, abrir no modo texto** (recomendado), contra abrir em
   meios blocos, que só servem para ver a forma da página.
5. **Pares sem `/PageLayout`:** como um livro impresso, com a primeira sozinha
   (recomendado, é o que os quadrinhos fazem), contra juntar desde a primeira (1-2,
   3-4), que serve melhor a slides e artigos.
6. **A identidade de `R`:** o hash do começo do arquivo mais o tamanho
   (recomendado), contra o `/ID` do trailer, que sobrevive a pequenas edições mas
   pode faltar ou se repetir entre PDFs feitos do mesmo modelo.
7. **Um PDF cifrado para os testes:** a `pdf-writer` não cifra. Recomendo um PDF
   pequeno, feito uma vez com o `qpdf`, em `demo/` (onde já estão os arquivos de
   demonstração), com a senha no próprio teste.

## Implementação

### Etapa 1 (2026-12-12, branch `pdf-viewer`): o processo à parte

- **Módulo:** `src/viewer/pdf/`. `protocol` tem os quadros e as mensagens; `worker`
  é o processo; `limits`, os tetos de memória; `client`, o lado do viewer. O viewer
  ainda não o usa (etapa 2): o módulo tem `allow(dead_code)` fora dos testes.
- **O processo é `xy --pdf-worker MEMÓRIA CAMINHO`**, decidido no começo de `main`,
  antes de qualquer outra coisa. O caminho vai na linha de comando (o sistema o passa
  como está, sem conversão); a senha, só pelo pipe. **Um processo por PDF:** o `Pdf`
  do `hayro` é "vazado" (`Box::leak`) para as páginas e o cache dele viverem com o
  processo, que acaba com o PDF.
- **Os pedidos desta etapa:** abrir (a versão e o tamanho de cada página, com o
  `/Rotate`) e desenhar (página, escala, quartos de volta, uma parte ou a página
  inteira, teto de pixels). Sumário, rótulos, links, texto e relatório entram nas
  etapas deles.
- **Os tetos:** no Linux e nos BSDs, `RLIMIT_AS` e `RLIMIT_CORE` zero, postos pelo
  próprio processo antes de ler o arquivo. No Windows, um *Job Object* com limite de
  memória, em que o processo entra (`AssignProcessToJobObject` sobre si mesmo). **No
  macOS mudou do plano:** em vez de o viewer medir o processo, uma thread do próprio
  processo olha o pico de memória residente (`getrusage`) a cada 20 ms e sai com o
  código 86 acima do teto. Dá no mesmo e não precisa de código do macOS no viewer.
  O macOS não foi compilado aqui; o Windows foi (`cargo check --target
  x86_64-pc-windows-gnu`).
- **Por que morreu:** "memory allocation of" no fim do stderr (o Rust aborta assim
  quando o `RLIMIT_AS` recusa) ou o código 86 dão `OutOfMemory`; o tempo esgotado,
  `TooLong`; o Esc, `Cancelled` (que não conta como morte); o resto, `Crashed`. Um
  pânico dentro de um pedido é pego no processo e respondido como recusa, sem morte.
- **Recomeçar:** o processo que morreu é trocado no próximo pedido, que abre o PDF de
  novo. Se o arquivo mudou entretanto (outro número de páginas ou tamanhos), o PDF é
  dado por perdido: as páginas já não seriam as mesmas. Três mortes seguidas, também.
- **Achado no teste:** um milhão de retângulos dentro da página esgota 512 MiB, porque
  o `vello_cpu` guarda os comandos até o fim do desenho. O teto de memória pega isso
  também, e o teste do tempo usa retângulos fora da página.
- **O PDF cifrado de `demo/`** (decisão 7) ficou para a etapa 2, que é onde a senha é
  pedida: o `qpdf` não está instalado aqui.
- **Medido em release** (desenho da página inteira com 2000 pixels de altura, cópia
  pelo pipe incluída):

  | PDF | Páginas | Abrir | Uma página | Memória do processo |
  |---|---|---|---|---|
  | Livro de texto (5,5 MB) | 442 | 7 ms | 23–32 ms | 66 MiB |
  | Manual de 389 páginas (18 MB) | 389 | 16 ms | 28–83 ms | 90 MiB |
  | Manual escaneado, colorido (2 MB) | 8 | 4 ms | 55–64 ms | 74 MiB |
  | Quadrinho escaneado (14 MB) | 18 | 11 ms | 31–39 ms | 55 MiB |

  O binário de release passou de 26,1 MB para 32,1 MB (+6,0 MB, 23%) com o `hayro` e
  as fontes e CMaps embutidos.

### Etapa 2 (2026-12-12): `V` num PDF

- **O PDF é mais uma fonte de páginas do leitor de quadrinhos** (`comic::Source::Pdf`),
  como o ZIP e o RAR. A thread que lê as páginas abre o PDF no processo à parte, diz
  quantas páginas ele tem e o tamanho de cada uma (em pontos, que bastam para os
  pares) e depois desenha cada página pedida. Assim vêm prontos, sem código novo:
  virar páginas, `g`, duas páginas lado a lado (os pares dos quadrinhos, por enquanto
  sem o `/PageLayout`), `W`, `+` `-` `0` `1`, o arraste do mouse, `R` (pelo hash do
  começo do arquivo, decisão 6), `M` e o `I`.
- **O tamanho do desenho** (`pdf::pages::scale`): com os gráficos do terminal, o do
  quadro onde a página aparece; sem eles, 1024 pixels no lado maior (o `KEEP` das
  imagens); pedida inteira (para ampliar), até 24 milhões de pixels. Desenhar só a
  parte ampliada é a etapa 3.
- **Reconhecido pelos primeiros bytes** (`%PDF-` nos primeiros 1024), só com `V`. Um
  PDF grande não abre a janela de texto antes. Dentro de um arquivo compactado ou
  numa máquina remota, a nota diz para copiá-lo antes, como nos quadrinhos.
- **A senha:** um prompt mascarado (`PromptKind::PdfPassword`), fora do histórico,
  aberto pelo app quando o viewer pede (`take_password_request`). Três senhas
  erradas, ou Esc, mostram os bytes. A senha só fica na fonte do PDF aberto, e o
  `Debug` dela não a mostra.
- **`]` `[` e a grade (`2` `4` `6` `8`) não fazem nada num PDF:** na etapa 4, `]` e
  `[` são os capítulos.
- **O relatório (`I`)** é o dos quadrinhos sem a parte do `ComicInfo.xml`; o do PDF é a
  etapa 6.
- **Mudou da decisão 7:** o PDF cifrado dos testes é montado no próprio teste
  (`pdf::testing::encrypted`: o método de 40 bits do PDF 1.1, RC4 com MD5, escritos
  ali só para os testes), em vez de um arquivo em `demo/`. Nada fica guardado no
  repositório. Achado nele: o hayro converte a senha para PDFDocEncoding, como manda a
  especificação; o teste usa uma senha ASCII.
- **Testes:** no viewer (abrir pelos bytes com outro nome, virar, os avisos dizendo
  "PDF", a senha três vezes, Esc, o que não é PDF, o Autoview que o deixa para o
  `V`), no app (o prompt mascarado e fora do histórico) e um e2e com o `xy` de
  verdade num pseudoterminal, que confere o processo à parte chamado pelo próprio
  binário.
- **Falta conferir no terminal do autor**, com os gráficos (Kitty, Ghostty): o e2e
  roda em meios blocos.

### Etapa 3 (2026-12-12): girar, cortar as margens, modo noturno

- **A vista do PDF** (`pdf::pages::View`: quartos de volta, margens cortadas, noite)
  vai em cada pedido de página à thread que as lê. Mudar a vista esquece as páginas já
  lidas e lê de novo as que estão na tela (`Comic::set_pdf_view`). Girar ou cortar
  põe a página inteira de novo, porque mudam a forma dela; a noite mantém o zoom.
- **`>` e `<`** giram de 90 em 90 graus, pelo processo à parte (o `Render.turns` da
  etapa 1). Os tamanhos das páginas para os pares giram junto. `R` guarda a rotação
  (`Record.turns`, escrito só quando não é zero) e a devolve ao abrir.
- **`X`:** cada página é desenhada uma vez com 300 pixels no lado maior; o retângulo
  da tinta (um canal abaixo de 230 sobre o branco), com 2% de folga, fica guardado
  na thread por página e vira a parte desenhada (`Render.region`), girada com a
  página. Uma página em branco não é cortada.
- **`N`:** as cores invertidas na thread, logo depois do desenho.
- **O rodapé** diz `turned 90°`, `margins cut`, `night`; a linha de teclas ganhou
  `> < turn`, `X margins` e `N night` (e perdeu `+ -` e `I`, que são os dos
  quadrinhos, para caber em 120 colunas).
- **Medido em release, a página inteira para o zoom** (cerca de 21 milhões de
  pixels, cópia pelo pipe incluída): 200–260 ms por página, e o processo chega a
  230 MiB. Um livro de páginas largas (5,5 MB) passa do teto de 24 milhões a 5700
  pixels de altura e é desenhado menor.
- **Não feito:**
  - *Desenhar só a parte ampliada*, em vez da página inteira com até 24 milhões de
    pixels. **Decidido pelo autor em 2026-12-12: fica o zoom da página inteira**; a
    parte ampliada pode vir depois, se fizer falta. O zoom de hoje funciona e fica nítido até umas cinco vezes a tela; a parte
    ampliada daria nitidez sem limite e menos memória, mas muda o caminho de
    exibição dos quadrinhos (`image::View` e a `Picture` inteira), que hoje supõe uma
    figura da página toda.
  - *`1` como 100% do impresso:* hoje, como nos quadrinhos, é um pixel da página
    inteira para um pixel da tela.
- **Achado:** o Esc ou uma página deixada para trás no meio de um desenho matam o
  processo (etapa 1), e o próximo pedido abre o PDF de novo. Num PDF grande, virar
  depressa custa reabrir o arquivo. Se pesar, o pedido abandonado pode terminar e
  ser jogado fora, em vez de matar o processo.

### Etapa 4 (2026-12-12): sumário, rótulos e links

- **No processo** (`pdf::structure`): o sumário (`/Outlines`), os rótulos
  (`/PageLabels`) e os links de uma página (`/Annots` com `/Subtype /Link`), sobre os
  objetos do `hayro-syntax`, com os tetos do plano: 32 níveis, 10.000 itens, os
  objetos já visitados lembrados (um `/Next` ou um `/Kids` que volta não gira),
  títulos de 256 caracteres, prefixos de 32, endereços de 2048, 1000 links por
  página. O sumário é percorrido com uma pilha própria, sem recursão. Os textos vêm em
  UTF-16, UTF-8 (PDF 2.0) ou PDFDocEncoding. Os destinos: `/Dest` ou `/A /GoTo`,
  explícitos ou com nome (`/Dests` do catálogo e a árvore `/Names /Dests`, pelos
  `/Limits`), com a altura de `/XYZ`, `/FitH`, `/FitBH` e `/FitR`. Os romanos passam
  a algarismos acima de 3999; as letras, acima de 260.
- **No protocolo:** os pedidos `Structure` e `Links`, e as respostas conferidas como as
  outras (contagens contra os bytes que restam, posições finitas).
- **O sumário e os rótulos** chegam com a abertura do PDF. Rótulos em número diferente
  do de páginas são ignorados.
- **Os links de cada página** são pedidos uma vez, levados para a posição da figura
  (girada, cortada) e guardados nela (`Picture::links`); a `Picture::join` os leva para
  o par. Um clique num link de página vai até ela; um endereço só aparece na nota
  ("Xylem opens no address"); outra ação (`Launch`, `JavaScript`...) também só é
  dita.
- **Tab** mostra o sumário como o dos livros (`SheetList`), no lugar da figura (que o
  terminal desenharia por cima da lista). **`]` e `[`** vão à entrada seguinte e à
  anterior, na ordem das páginas, em qualquer nível. **`g`** aceita o rótulo (sem
  diferença de maiúsculas), o número ou `40%`. **Backspace**, na página aonde um salto
  levou (sumário, link, `g`), volta para onde estava; fora disso, é a página anterior.
- **O rodapé** diz `page iv (4 of 320)` quando o rótulo não é o número. A linha de
  teclas do PDF ficou: `Tab contents`, `] [ chapter`, `W width`, `> < turn`, `X crop`,
  `N night`, `g go to`, `Esc close` (Space, `0`, `+` `-`, `R` e `I` continuam).
- **Não feito:** abrir a página na altura do destino (`/XYZ`) na largura da tela; a
  altura já vem do processo (`Entry.down`, `LinkTo::Page.down`). `/PageLayout` e
  `/Direction` ficam com as duas páginas, na etapa 6.
- **Testes:** a estrutura num PDF escrito à mão (`pdf::testing::raw`, `book`) e em
  PDFs hostis (ciclos de `/Next`, de `/Kids` de nomes e de rótulos, cem níveis, `/St`
  enorme); o protocolo com contagens que mentem; os links girados e cortados; no
  viewer, o sumário, os capítulos, o `g`, os links e a volta; e um clique do mouse
  num link desenhado.

### Etapa 5 (2026-12-12): o texto, a pesquisa e `T`

- **No processo** (`pdf::text`): a página é interpretada pelo hayro para um `Device`
  que só guarda os glifos, cada um com o seu Unicode e a sua caixa: o avanço do glifo
  na largura e o corpo (de −0,2 a 0,8 dele) na altura, nas posições da página
  desenhada. Linha nova quando a base muda mais de meio corpo ou o texto volta à
  esquerda; um espaço quando o intervalo passa de um sexto do corpo. O texto que não
  aparece (modo 3, como sobre uma página escaneada) também conta; o contorno de um
  texto preenchido e contornado conta uma vez. Ligaduras viram as letras, e todo
  espaço em branco (tabulação, espaço sem quebra) vira um espaço só, nunca dois:
  achado num livro real, que separava as palavras com tabulações desenhadas. Teto de
  200 mil caracteres por página.
- **No protocolo:** o pedido `Text`, conferido como os outros (uma caixa para cada
  caractere, e os números finitos).
- **No viewer** (`pdf::texts`): uma thread com outro processo à parte lê o texto das
  páginas que a pesquisa pede, para não disputar com o desenho; as páginas lidas
  ficam guardadas até 64 MiB, saindo as mais distantes da última pedida.
- **A pesquisa:** `/` e `\` (e F e B) entram pelo `Viewer::search` de sempre; o app
  deixou de dizer "A picture has nothing to search" num PDF. Ela anda página a página
  a partir da atual, linha a linha (`*` não atravessa linhas), sem dar a volta no fim;
  a nota diz a página procurada, e Esc para. O resultado vai para a página, com as
  caixas dos caracteres pintadas de amarelo translúcido pela thread que desenha (como
  os links, giradas e cortadas). `}` e `{` vão ao seguinte e ao anterior. Um PDF sem
  texto diz `This PDF has no text (scanned pages?)`.
- **`T`:** o texto de todas as páginas, lido e mostrado como documento (os
  parágrafos são as linhas da página), com `— page iv (4) —` entre as páginas. Ali
  valem a pesquisa e o resto do documento. `T` de novo volta à página onde estava.
  **Sem gráficos no terminal** (decisão 4), o PDF abre no texto, e `T` mostra as
  páginas.
- **Num PDF, virar a página tira a nota anterior** (um resultado, o texto), para o
  rodapé voltar a dizer a página; nos quadrinhos, como antes.
- **Medido** com o `xy` de debug (as dependências otimizadas): o texto das 442
  páginas de um livro (480 mil caracteres) em 0,8 s; das 389 de um manual, em 0,55 s.
- **Não feito:** `match 3 of 41` no rodapé (precisaria do texto de todas as páginas
  antes); levar a vista até o resultado quando a página está ampliada; voltar do texto
  para a página onde a leitura estava no texto (volta à página onde `T` foi apertado);
  juntar as palavras partidas por hífen no fim da linha.
- **A linha de teclas do PDF** trocou `> < turn` por `R remember` (pedido do autor em
  2026-12-12: o `R` funcionava, mas não aparecia). `>` e `<` continuam.
- **O processo à parte é iniciado por `/proc/self/exe` no Linux** (achado pelo autor
  em 2026-12-12): uma compilação nova trocou o `target/debug/xy` com o Xylem aberto,
  o caminho de `current_exe` passou a ser um arquivo apagado, e nenhum PDF abria mais
  ("the reader could not be started"). Uma atualização do pacote faria o mesmo com o
  `/usr/bin/xy`. `/proc/self/exe` é o programa que está rodando, mesmo apagado, e o
  processo à parte é sempre da mesma versão que o viewer. No Windows o programa em uso
  não pode ser trocado; no macOS fica o `current_exe` (um processo de outra versão
  responderia algo que a conferência das respostas recusa). Um e2e roda o `xy` por um
  segundo nome do arquivo, tirado antes de abrir o PDF.

### Etapa 6 (2026-12-12): duas páginas como o PDF diz, `I` e o Autoview

- **`/PageLayout` e `/Direction`** são lidos ao abrir (`pdf::facts::layout`) e vêm no
  `Document`, conferidos como o resto: um byte cada, só os valores conhecidos.
  `TwoPageLeft` e `TwoColumnLeft` juntam as páginas desde a primeira (1-2, 3-4); os
  outros, e nenhum, deixam a primeira sozinha, como os quadrinhos
  (`spread::spreads` ganhou `cover_alone`). Uma página mais larga que alta continua
  sozinha. `SinglePage` e `OneColumn` não desligam as duas páginas: quem decide é a
  largura do quadro e o `reader_spread`, como nos quadrinhos. `/Direction /R2L` faz o
  papel do `Manga` do `ComicInfo.xml`: liga a ordem da direita para a esquerda, e `M`
  contra ele fica guardado como escolha.
- **O que o PDF diz de si** vem de um pedido novo, `Facts` (`pdf::facts::read`), feito
  pela thread que desenha logo depois da primeira página, para não atrasá-la. A
  resposta é uma lista de fatos de tipos conhecidos (`protocol::Fact`), cada um com um
  texto de até 8 KiB, no máximo 256; o relatório escolhe os rótulos e limpa os textos.
  - O Info: título, autor, assunto, palavras-chave, criador, produtor, datas.
  - **A cifra:** a hayro não diz. O último `/Encrypt N G R` do arquivo (no trailer ou
    no dicionário do xref em stream) leva ao dicionário; dele saem o método (RC4 40 ou
    128 bits, AES 128 ou 256), a revisão e o que o dono não permite (`/P`: imprimir,
    alterar, copiar, notas e formulários). Um `/Encrypt` com o dicionário no lugar
    diz só que é cifrado.
  - **O que ele poderia fazer:** JavaScript (nos nomes, no `/OpenAction`, nas ações
    `/AA` do documento, das páginas e das anotações), `/Launch`, arquivos embutidos
    (`/EmbeddedFiles`, nome e o tamanho que declaram, 50 listados), formulário
    (`/AcroForm`, com XFA ou não) e os links para fora (contados, 50 listados, cada
    endereço uma vez). As páginas são percorridas por até 2 s (`FACTS_TIME`) e 100 mil
    anotações; passou disso, o relatório diz que só as primeiras foram vistas.
  - **Atualizações incrementais:** cada `startxref` que aponta para algum lugar, menos
    o primeiro (o `startxref 0` de um PDF linearizado não conta).
- **`I`** mostra, depois do que os quadrinhos já mostravam: a versão, o tamanho da
  primeira página (mm e polegadas), o sumário, os rótulos, o layout e o que ele faz
  com as duas páginas, a direção, as páginas sem texto, o Info, a cifra (e se a
  senha foi pedida), e "What it could do, and Xylem does not". O título vira o nome
  da leitura no `reading.toml`, com `reading_titles`, como o do `ComicInfo.xml`.
- **Páginas sem texto:** contadas pela thread do texto (`Texts::without_text`), das
  páginas que ela já leu; contar todas ao abrir custaria a leitura do texto inteiro.
  O relatório diz "N of the M read (T reads them all)" até `T` ou uma pesquisa ler
  todas.
- **O Autoview** desenha a primeira página (`pdf::pages::cover`) num processo à parte
  com 512 MiB de memória, 2 s para abrir e 2 s para desenhar (`COVER_TIME`), no
  tamanho das imagens do Autoview (`KEEP` sem gráficos, `KEEP_GRAPHICS` com eles, e o
  teto de 8 milhões de pixels). Um PDF acima de 128 MiB (`COVER_FILE`) não é aberto
  pelo Autoview: o processo lê o arquivo inteiro a cada passagem do cursor. Com senha,
  ou passando do tempo, a nota diz o porquê e termina em "V shows it as a PDF", sobre
  os bytes.
- **Mudou do plano:** quando o tempo acaba, o Autoview diz o número de páginas, mas
  não o título, que exigiria mais um pedido; e num PDF com senha não há título nem
  páginas sem a senha.
- **Medido** com o `xy` de debug (dependências otimizadas), em três PDFs reais (442,
  389 e 16 páginas): abrir em 6–15 ms, os fatos em 1–6 ms (o livro de 442 páginas com
  128 links para fora), a primeira página a 1024 pixels em 11–75 ms.
- **Testes:** o protocolo (o layout e a direção conferidos, fatos desconhecidos), os
  pares desde a primeira, os fatos de um PDF montado à mão (Info, JavaScript em três
  lugares, `/Launch`, arquivos embutidos, XFA, endereço repetido, o tempo esgotado), a
  cifra do PDF cifrado dos testes, e no viewer um PDF `TwoPageLeft` e `/R2L` com Info
  e um link com um escape no endereço (que o relatório não mostra), e o Autoview (a
  página pequena, e o PDF com senha).

### Etapa 7 (2026-12-12): os manuais, o README e o site

- **O manual** (`docs/manual/viewer.md` e as traduções `pt`, `es`, `fr`, `de`, `zh`)
  ganhou a seção `## PDF`, depois dos quadrinhos: as teclas, o rodapé, as páginas
  (desenho, `>` `<`, `X`, `N`, duas páginas com `/PageLayout` e `/Direction`), o
  sumário, os rótulos e os links, a pesquisa e `T`, as senhas, `R` e o relatório, o
  Autoview, e o que é lido e os limites (o processo à parte, 2 GiB, 10 s, 512 MiB,
  as respostas conferidas, o que não é feito). A abertura do viewer diz que os
  quadrinhos e os PDFs abrem página a página, e a frase dos ebooks deixou de dizer que
  o PDF não é lido.
- **O README** (inglês e português) põe os PDFs entre o que o viewer mostra, e a
  página inicial do site (`site/home/text/en.toml`, `pt.toml`), na lista dos formatos.
- **Fica para o autor:** um GIF do PDF para o README e para a página de capturas do
  site, como o dos quadrinhos (`demo-comics`), gravado num terminal com gráficos.
