# Plano: abrir as imagens de um ebook

Origem: conversa de 2026-12-07, depois das imagens no visualizador
([viewer-images.md](viewer-images.md), [viewer-images-kitty.md](viewer-images-kitty.md)).
O leitor de ebooks ([viewer-ebooks.md](viewer-ebooks.md)) deixou as imagens de fora: cada
`<img>` é uma linha `[image: images/fig1.png]`, e o relatório diz `Images: N (not shown)`.
O autor perguntou se mostrá-las seria complexo. Há três tamanhos:

1. **abrir a imagem pela linha dela**, no visualizador de imagens que já existe;
2. a capa, no começo do livro e no Autoview;
3. as imagens no meio do texto, rolando com ele.

Este plano é o tamanho 1. Os outros dois ficam em "Fora deste plano", com o que cada um
pede.

**Estado: aprovado pelo autor em 2026-12-07 ("Sim, aprovo"), com as cinco recomendações
de "Decisões". Etapas 1 (EPUB) e 2 (FB2) implementadas em 2026-12-07; ver "Implementação".** As marcas **(?)** ficam como registro de onde havia
alternativa; vale a recomendação de cada uma.

## O que muda para quem usa

Num livro aberto com `V`, uma tecla abre a imagem que está na página. A imagem toma a
área do texto, como qualquer imagem aberta com `V`: inteira, com as proporções, desenhada
pelo terminal no Kitty e no Ghostty e em meios blocos nos outros. Esc volta ao livro, na
mesma página.

| Tecla | Onde | O que faz |
|---|---|---|
| `A` **(?)** | no livro | abre a primeira imagem da página; sem imagem na página, a nota diz `No pictures on this page` |
| `]` `[` | na imagem | a imagem seguinte ou a anterior do livro, na ordem do texto |
| Espaço | na imagem | a imagem seguinte, como `]` **(?)** |
| `+` `-` `0` `1`, setas, PgUp, PgDn | na imagem | o zoom e o deslocamento, como em qualquer imagem |
| Esc | na imagem | volta ao livro, onde ele estava |
| Tab, depois Enter | no relatório (`I`) | Tab já anda pelos links; passa a parar também em cada `[image: ...]`, e Enter abre a imagem **(?)** |

O cabeçalho diz de onde a imagem vem: `livro.epub: OEBPS/images/fig1.png`. O rodapé diz o
formato e o tamanho, como hoje, e a posição entre as imagens do livro:
`PNG 800 x 600, RGBA  ·  3 of 12`.

A linha `[image: ...]` continua no texto como está. O relatório passa de
`Images: N (not shown)` para `Images: N`, com quantas delas não se podem abrir, quando
houver (`Images: 12 (2 from outside, not fetched)`).

### O que não abre, e o que a nota diz

- **Imagem de fora** (`https://...`): nunca é buscada. `This picture is on the internet: not fetched`.
- **`data:` no `src`**: fica como linha. `This picture is inside the page: not shown` (ver "Fora deste plano").
- **Parte que não existe no livro**: `The book has no such picture`.
- **Formato que o Xylem não lê** (SVG, AVIF, TIFF...): `Not a picture Xylem reads: SVG`, ou só `Not a picture Xylem reads` quando os primeiros bytes não dizem o que é.
- **Imagem cifrada** (livro com DRM, `encryption.xml`): os bytes não são de imagem; a mesma nota do item anterior.
- **Imagem grande demais ou estragada**: a nota do leitor de imagens, como hoje (`more than 64 million pixels`, ou o erro da leitura).

Em todos esses casos o livro continua na tela, onde estava.

## Modelo de ameaça

O livro é hostil, e as imagens dentro dele também. O que vale:

- **Nada é buscado nem executado.** Um `src` só é aceito como nome de uma parte do
  próprio pacote, resolvido com o `resolve` de `package.rs` a partir da pasta do
  capítulo. `..` para fora do pacote, caminho absoluto e qualquer esquema (`http:`,
  `file:`, `data:`) não abrem.
- **O que diz que é imagem são os primeiros bytes**, nunca o nome nem o `media-type` do
  manifesto: o `image::detect` de hoje.
- **A parte é lida com os limites do pacote** (`Limits.part` e `Limits.total` de
  `package.rs`): uma imagem que descomprime além do limite não é lida. Cada abertura lê
  uma parte só.
- **A imagem é decodificada com os limites do `V`** (`image::VIEW`: 64 milhões de pixels,
  512 MiB de memória), o tamanho lido do cabeçalho antes de decodificar. O limite de
  arquivo de 256 MiB não se aplica: quem limita os bytes é o pacote, que é menor.
- **Uma imagem de cada vez na memória.** Ao passar para a seguinte, ou ao voltar ao
  livro, a anterior é solta, e a imagem que o terminal guarda é apagada, como hoje.
- **A lista de imagens do livro tem limite**: 10.000 referências; as que passam disso
  ficam só como linha, e o relatório diz que a lista foi cortada.
- **O caminho no cabeçalho** vem do livro: caracteres de controle e de direção de texto
  não podem chegar à tela como vieram (a conferir na implementação se a limpeza dos
  nomes de arquivo já cobre o cabeçalho), e ele é cortado em 200 caracteres, como a
  linha `[image: ...]` já é.
- **Leitura e decodificação em segundo plano**, com a trava `image::DECODING` (uma
  decodificação por vez). Esc volta ao livro na hora, sem esperar.
- **Ao terminal vão só os pixels decodificados**, nunca os bytes do livro nem um caminho,
  e sem compressão (ver o caso do Ghostty em [viewer-images-kitty.md](viewer-images-kitty.md)).

## Desenho

### As referências (`src/viewer/epub.rs`)

Hoje o leitor conta a imagem e escreve `[image: src]` como texto. Passa a guardar, para
cada uma, o nome da parte a que o `src` leva (ou por que não leva a nenhuma), e a marcar o
texto `[image: ...]` como um salto do documento, com um destino próprio (`p1`, `p2`...),
do mesmo modo que a chamada de uma nota é um salto para `n12`.

`Book` ganha `pictures`, na ordem do texto: para cada destino, a parte do pacote ou o
motivo de não abrir. O `Doc` já sabe em que linha e coluna está cada salto, e o
visualizador já sabe quais saltos estão na tela: é assim que Enter acha as notas chamadas
na página (`open_notes`). Achar as imagens da página é a mesma conta.

No relatório, onde Tab e Enter já seguem saltos (`follow_jump`), um salto cujo destino é
uma imagem abre a imagem em vez de rolar o documento.

### A leitura

A tecla dispara uma tarefa em segundo plano, como a das imagens de hoje (`ImageTask`):
abre o pacote de novo sobre os bytes do livro, lê a parte, e entrega os bytes ao
`image::read` com `Source::Bytes`. De onde vêm os bytes do livro (os que o visualizador já
guarda, ou o arquivo lido de novo) se decide na implementação, pelo que custar menos
memória; se o arquivo for lido de novo e tiver mudado, a nota diz que o livro mudou e a
imagem não abre.

Enquanto lê, o livro fica na tela com a nota `Reading the image…`. Pronta, o visualizador
passa ao modo de imagem.

### A imagem na tela

O `Viewer` já tem tudo do modo de imagem (`picture`, `picture_view`, `picture_key`,
`draw_picture`). O que falta é saber que a imagem é de um livro: um estado novo com o
índice da imagem entre as do livro e o modo e a posição a que Esc volta. Com ele:

- Esc, em vez de fechar o visualizador, solta a imagem e volta ao livro;
- `]`, `[` e Espaço trocam de imagem (pulando as que não abrem, com a nota da última que
  falhou se nenhuma abrir);
- `H`, `D` e `E` não são oferecidos: os bytes na tela seriam os do livro, não os da
  imagem. A nota diz `Esc goes back to the book`;
- o zoom que relê a imagem inteira (`want_whole_image`) relê a parte do pacote, não o
  arquivo.

O rótulo do modo continua ` PICTURE `. O rodapé ganha `]` `[` e a posição (`3 of 12`).

### Autoview

Nada muda: o Autoview de um ebook mostra o que mostra hoje, e a tecla não existe lá. A
capa no Autoview é o tamanho 2.

## Decisões

1. **A tecla (?)**. Recomendação: `A`. No visualizador as letras livres são `A`, `J` e
   `X`; `P` (de *picture*) é o arquivo marcado anterior, `M` e `O` têm uso. Alternativa:
   juntar as imagens ao Enter das notas, numa caixa só, o que mistura duas coisas e pede
   uma lista para escolher.
2. **Espaço na imagem (?)**. Recomendação: a imagem seguinte do livro, como `]`. Numa
   imagem solta, Espaço vai ao próximo arquivo marcado; dentro do livro isso tiraria o
   leitor do livro.
3. **Várias imagens na página (?)**. Recomendação: a tecla abre a primeira, e `]` leva às
   outras. Sem lista para escolher.
4. **O relatório (?)**. Recomendação: sim, Tab para nas imagens e Enter abre. O mecanismo
   já está lá, e o relatório é onde se vê tudo o que o livro carrega.
5. **FB2 nesta leva (?)**. Recomendação: sim, como etapa 2. As imagens do FB2 são
   `<binary>` em base64 dentro do XML: a leitura é outra (achar o `binary` pelo `id`,
   decodificar o base64 com limite), o resto é igual.

## Etapas

1. **EPUB**: as referências no leitor, a tecla, a leitura em segundo plano, a imagem na
   tela, a volta ao livro, `]` `[`, o relatório, as notas dos casos que não abrem. Com os
   testes e o manual em inglês.
2. **FB2**: a leitura do `<binary>`, com o limite de tamanho e de tempo do leitor de FB2.
3. **Traduções** do manual (pt, es, de, fr, zh), no fim.

## Testes

- O leitor guarda a parte certa para `src` relativo, com `../`, com `%20`, e para `href`
  de `<image>` de um SVG embutido.
- Não abrem, cada um com a sua nota: `https://`, `data:`, `file:`, caminho absoluto, `..`
  para fora do pacote, parte que falta.
- Uma parte que não é imagem (texto, SVG, bytes cifrados) deixa o livro na tela.
- Uma imagem acima do limite de pixels, e uma parte acima do limite do pacote, não são
  decodificadas.
- A tecla abre a primeira imagem da página; sem imagem na página, só a nota.
- `]` e `[` andam pelas imagens do livro e param nas pontas; pulam as que não abrem.
- Esc na imagem volta ao livro na mesma linha, e não fecha o visualizador; Esc durante a
  leitura cancela e fica no livro.
- No relatório, Tab para nas imagens e Enter abre.
- Ao sair da imagem, a que o terminal guardava é apagada (a sequência `a=d`).
- Mais de 10.000 imagens: as primeiras abrem, o relatório diz que a lista foi cortada.
- Um fuzz de livros com imagens cortadas e estragadas, como o do leitor de imagens.

## Fora deste plano

- **A capa** (tamanho 2): achar a capa (`cover-image` no manifesto do EPUB 3, `meta
  name="cover"` no 2, `coverpage` no FB2) e mostrá-la na página de título e no Autoview.
  Independente deste plano; aproveita a leitura de parte feita aqui.
- **Imagens no meio do texto** (tamanho 3): reservar linhas para cada imagem ao dispor a
  página (o tamanho lido só do cabeçalho), rolagem com a imagem cortada, várias imagens
  no terminal ao mesmo tempo (hoje é uma só, com um id fixo), decodificar só as da tela e
  soltar as que saem, refazer tudo ao mudar a largura.
- **`data:` no `src`**: imagem em base64 dentro da página. Pede guardar ou reler o texto
  do capítulo; fica como linha.
- **SVG**: o Xylem não desenha SVG ([viewer-images.md](viewer-images.md)).
- **Os outros documentos com imagens**: DOCX, ODT, PPTX, notebooks Jupyter e Markdown têm
  a mesma linha `[image: ...]`. O caminho feito aqui serve aos pacotes de Office quase
  sem mudança; fica para depois de usar nos ebooks.
- **Guardar a imagem num arquivo** (extrair do livro): é outro pedido. A verificar, se
  for pedido: se Alt+F5 já abre um EPUB como pasta, por ser um ZIP.

## Implementação

### Etapa 1: EPUB (2026-12-07)

- **`src/viewer/epub.rs`**: `PictureAt` (`Part`, `Outside`, `Inline`, `Nowhere`),
  `picture_place`/`picture_index` (o lugar `i<n>`; os outros lugares do livro são `c`,
  `h`, `n` e `k`), `picture_bytes` (abre o pacote de novo e lê uma parte, inteira ou
  nada) e `Book.pictures`. O `Writer` guarda cada imagem em `picture()` e escreve a
  linha `[image: ...]` como link para o lugar dela (`inline`). Só o EPUB liga
  `pictures_open`: no FB2 a linha continua texto, até a etapa 2.
- **`src/viewer/reader.rs`**: `Reader.pictures`.
- **`src/viewer.rs`**: `BookPicture` (a imagem na tela e para onde Esc volta) e
  `BookPictureRead` (o que a tarefa de imagem está lendo). `open_page_picture` (`A`),
  `read_book_picture`, `book_picture_arrived`, `walk_book_pictures` (`]`, `[`, Espaço),
  `close_book_picture` (Esc) e `book_picture_key`. O relatório abre pela `follow_jump`.
  O zoom que pede a imagem inteira relê a parte do livro.
- **`src/ui.rs`**: o cabeçalho com a parte (limpa por `sanitize_cell`, 200 caracteres), o
  rodapé `PICTURE` com `] [ picture`, `Esc book` e `n of N`, e `A picture` no menu do
  livro.

O que ficou diferente do desenho:

- **De onde vêm os bytes do livro:** do arquivo, quando o livro é um arquivo no disco sem
  compressão por fora (não se copia o livro na memória a cada imagem); senão, dos bytes
  que o visualizador já tem. Se o arquivo mudou no meio, não há nota própria: o pacote
  não abre ou a parte não está lá, e a nota é a desses casos.
- **Caminho absoluto no `src`** (`/cover.jpg`): é da raiz do pacote, como o `resolve` já
  faz para os links; nunca do disco.
- **A contagem `n of N`** conta todas as imagens do livro, também as que não abrem.
- **Qualquer outra letra sobre a imagem** (não só `H`, `D` e `E`) dá a nota
  `Esc goes back to the book`.
- **O fuzz de livros com imagens estragadas** não foi escrito: a imagem cortada é um caso
  do teste, e o leitor de imagens já tem o seu fuzz.

Testes: nove novos (três no leitor, cinco no visualizador, um na tela). Manual em inglês
atualizado ("The images of a book"); as traduções ficam para a etapa 3.

### Etapa 2: FB2 (2026-12-07)

- **`PictureAt::Binary(id)`**: a imagem de um FictionBook é o `<binary>` com esse `id`.
  O tradutor do FB2 (`Translator::image`) diz ao `Writer` onde a imagem está
  (`next_picture`), em vez de o `Writer` ler o endereço: `#id` conhecido é `Binary`,
  `#id` que não está no arquivo é `Nowhere`, endereço da internet é `Outside`.
- **`fb2::picture_bytes`**: lê o livro de novo (o arquivo, ou o único `.fb2` de um ZIP,
  por `raw_book`, que a leitura do livro também usa), acha o primeiro `<binary>` com o
  `id` e decodifica o base64, com ou sem o `=` do fim. Só entrega o arquivo embutido
  inteiro: um `<binary>` que o limite de uma parte cortou no meio não é mostrado
  (`This picture is past the part of the book that is read`).
- **Visualizador**: `read_book_picture` escolhe a leitura pelo tipo; `]` e `[` andam
  também pelos `Binary`. O cabeçalho mostra o `id` (`book.fb2: cover.jpg`).
- **Relatório**: `Images: N` também no FB2, e `Embedded files` deixou de dizer
  `(not decoded)`.

O limite próprio do base64 (`limits.part / 3 * 4` caracteres) fica como defesa: o arquivo
já é cortado no limite de uma parte antes, então na prática quem age é o corte.

A capa do FB2 (`coverpage`, na descrição) não é uma imagem do texto: só aparece se o
corpo a usar. Fica com a capa, em "Fora deste plano".

Testes: três novos (dois no leitor de FB2, um no visualizador, por arquivo e por bytes).
