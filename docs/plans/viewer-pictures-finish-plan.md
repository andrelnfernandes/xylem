# Fechar as imagens no viewer: plano de implementação

> **Para agentes:** SUB-SKILL OBRIGATÓRIA: superpowers:subagent-driven-development
> (recomendado) ou superpowers:executing-plans, tarefa por tarefa. Os passos usam
> caixas (`- [ ]`) para acompanhar.

**Objetivo:** imagens dentro das linhas e figuras no FB2, uma opção para desligá-las, a
compressão das imagens só no Kitty e no Ghostty ≥ 1.4.0, e o manual.

**Arquitetura:** o FB2 passa a medir as imagens no `Scan` que já faz e entrega ao
`assemble` os mesmos `picture_cells` e `picture_figures` do EPUB; o viewer já carrega
imagens `PictureAt::Binary`. A opção é um campo novo de `ReaderOptions`, que filtra a
`cell` de `render_epub` como o Autoview já faz. A consulta ao terminal ganha o
`XTVERSION`; a decisão de comprimir fica na memória de `graphics.rs`, e `transmit_as`
manda `o=z`.

**Tecnologia:** Rust, `flate2` (já é dependência), `data_encoding`, crate `image`.

**Especificação:** [viewer-pictures-finish.md](viewer-pictures-finish.md).

## Restrições globais

- Todo arquivo de fora é hostil: o FB2 e a resposta do terminal.
- Comprimir só no Kitty, ou no Ghostty com versão semântica ≥ 1.4.0 (`1.4.0-dev` não;
  `1.4.1-dev` sim; `+commit` ignorado). Na dúvida, não comprime.
- Tetos do EPUB valem para o FB2: `MAX_PICTURES` = 10.000, `PICTURE_HEAD` = 64 KiB,
  64 imagens e 32 MiB no terminal.
- Opção: `reader_pictures`, padrão `true`.
- Antes de cada commit: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test` (com `XDG_CACHE_HOME=$HOME/.cache` no Ghostty).
- Commits em inglês, no estilo `Viewer: ...`, sem `Co-Authored-By`. Temporários só em
  `~/.cache/xt-dev/`.

## Foco da revisão

1. **FB2 com muitas fórmulas** (centenas de imagens pequenas): cada imagem é buscada
   por `fb2::picture_bytes`, que lê o livro inteiro de novo. Medir a abertura e a
   rolagem num FB2 de teste com 500 imagens; se ficar lento, registrar (não otimizar
   nesta etapa sem falar com o autor). Teste na Tarefa 2.
2. **Base64 inválido ou cortado no começo de um `<binary>`:** a imagem fica como linha
   de texto, sem pânico. Teste na Tarefa 2.
3. **`<binary>` que não é imagem** (`content-type="text/plain"`, ou bytes que não são
   imagem): linha de texto. Teste na Tarefa 2.
4. **Resposta do terminal fora do formato:** `XTVERSION` sem `ESC \`, maior que 64
   bytes, com bytes de controle, versão `1.4`, `1.4.0.1`, `ghostty abc`, ou só o
   atributo (`ESC [ ? ... c`) sem versão: nunca comprime. Teste na Tarefa 3.
5. **Opção desligada no Autoview e com `A`:** o livro sai como texto, e `A`/`]`/`[`
   abrem as imagens. Teste na Tarefa 1.

---

### Tarefa 1: a opção `reader_pictures`

**Arquivos:**
- Modificar: `src/config.rs` (texto de exemplo perto de `reader_justify`, campo em
  `Options`, padrão, lista de valores salvos, teste)
- Modificar: `src/settings.rs` (`Opt::ReaderPictures`, linha `'H'` em "Reading
  (ebooks)", valor com `yes_no`, troca com `!`)
- Modificar: `src/viewer/reader.rs` (`ReaderOptions.pictures`, `DEFAULT` com `true`)
- Modificar: `src/app/view.rs:214` (`pictures: o.reader_pictures`)
- Modificar: `src/viewer.rs:3336` (o filtro da `cell`)

**Interfaces:**
- Produz: `Options.reader_pictures: bool`; `ReaderOptions.pictures: bool`.

- [ ] **Passo 1: testes que falham.** Em `src/config.rs`:
  `reader_pictures_is_on_unless_the_file_says_false` — `Config::parse("")` dá `true`;
  `"[options]\nreader_pictures = false"` dá `false`. Em `src/viewer.rs`, perto dos
  testes de imagens de livro (`on_for_test((9, 22))`, linha ~11002):
  `with_reader_pictures_off_a_book_has_no_pictures_in_its_lines` — o mesmo EPUB de
  teste daquele teste, com `reader_options.pictures = false`, não tem nenhuma célula
  de imagem na leitura, e `A` na linha `[image: ...]` ainda abre a imagem.
- [ ] **Passo 2:** `cargo test reader_pictures` — falha (campo não existe).
- [ ] **Passo 3: implementar.** Comentário no exemplo: `# Pictures inside the lines
  of a book and figures between its paragraphs, with the terminal's graphics. Off:
  the book is text, and A still opens each picture.` Em `render_epub`:
  `crate::graphics::cell().filter(|_| !autoview && self.reader_options.pictures)`.
  Mudar a opção vale como as outras de leitura (ao reabrir o livro, se elas não
  relerem na hora).
- [ ] **Passo 4:** `cargo test` — passa, incluindo
  `every_option_shows_a_value_and_letters_are_unique`.
- [ ] **Passo 5: commit** `Viewer: an option to read books without their pictures`.

### Tarefa 2: FB2 com imagens nas linhas e figuras

**Arquivos:**
- Modificar: `src/viewer/epub/fb2.rs` (`Scan`, `Scan::read`, `render_with`, testes)
- Modificar: `src/viewer.rs:3400` (passar `screen` ao FB2)
- Modificar: `src/viewer/epub.rs` (tornar `inline_cells`, `PICTURE_HEAD`,
  `MAX_PICTURES` visíveis ao módulo `fb2` se não forem; nada mais muda)

**Interfaces:**
- Consome: `epub::PictureScreen { cell, rows }`, `inline_cells(size, cell, width)`,
  `super::image::size_of(&[u8]) -> Option<(u32, u32)>`, `Front.picture_cells`,
  `Front.picture_figures`, `Front.screen`.
- Produz: `fb2::render_with(bytes, limits, width, screen: Option<PictureScreen>,
  reading)` (novo parâmetro, na mesma posição de `render_pictured`);
  `Scan.sizes: HashMap<String, (u32, u32)>`.

- [ ] **Passo 1: testes que falham** em `fb2.rs`:
  - `with_a_screen_small_images_go_inside_lines_and_large_ones_are_figures`: um FB2
    com um PNG de 10 × 20 dentro de um `<p>` e um de 300 × 200 sozinho na seção;
    com `Some(PictureScreen { cell: (9, 22), rows: 40 })`, `picture_cells` do primeiro
    é `Some(_)` e o segundo está em `picture_figures` com `(300, 200)`.
  - `without_a_screen_every_image_is_a_line_of_text`: o mesmo com `None` — como hoje.
  - `a_binary_that_is_not_an_image_or_is_broken_stays_text`: base64 inválido, base64
    cortado depois de 8 caracteres, `content-type="text/plain"` com texto; nenhum vira
    célula nem figura, sem pânico.
  - `the_size_comes_from_the_binary_never_from_the_book`: um `<image>` com atributos de
    largura e altura mentirosos; vale o cabeçalho do PNG.
  - `a_book_of_many_small_images_opens_in_time` (`#[ignore]`, medição): 500 PNGs de
    10 × 20; imprime o tempo de `render_with` e de 50 `picture_bytes`.
- [ ] **Passo 2:** `cargo test fb2` — falha (assinatura).
- [ ] **Passo 3: implementar.** `Scan::read(text, deadline, measure: bool)`: com
  `measure`, para cada `<binary>` guardar no máximo `PICTURE_HEAD / 3 * 4` caracteres
  de base64 (sem espaços), decodificar o múltiplo de 4 mais longo com
  `BASE64_NOPAD`/`BASE64`, chamar `size_of` e descartar o buffer; um só buffer por vez,
  até 10.000 binários, respeitando o `deadline`. Em `render_with`, `measure =
  screen.is_some()`; `w.pictures_tight = screen.is_some()`; depois do `Translator`,
  para cada `PictureAt::Binary(id)` em `w.pictures`, o tamanho em `scan.sizes`, e daí
  `picture_cells`/`picture_figures` como no EPUB (`epub.rs:352-363`). Em
  `viewer.rs`, passar o `screen` que `render_epub` já calcula.
- [ ] **Passo 4:** `cargo test` — passa; rodar a medição com `--ignored --nocapture`
  e anotar o número no plano (seção "Implementação").
- [ ] **Passo 5:** conferir no terminal das capturas (`docs/screenshots/tools/shot.py`)
  um FB2 com fórmula e figura: a fórmula na cor do texto, a figura entre parágrafos.
- [ ] **Passo 6: commit** `Viewer: the pictures of a FictionBook inside its lines and between its paragraphs`.

### Tarefa 3: a versão do terminal e a compressão

**Arquivos:**
- Modificar: `src/graphics.rs` (`query`, `ask`, `Memory`, `detect`, `describe`,
  `transmit_as`, testes)

**Interfaces:**
- Produz: `fn version(answer: &[u8]) -> Option<&str>`; `fn compresses(terminal:
  Terminal, version: Option<&str>) -> bool`; `Memory.compress: bool`;
  `pub fn compressing() -> bool`; `ask() -> Option<Vec<u8>>` (a resposta lida, ou
  `None` quando não há terminal).

- [ ] **Passo 1: testes que falham:**
  - `query` agora é `"\x1b_Gi=31,s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\\x1b[>0q\x1b[c"`
    (atualizar o teste existente da linha ~738).
  - `the_version_is_read_from_its_answer_only`: `version(b"\x1b_Gi=31;OK\x1b\\\x1bP>|ghostty 1.3.0-dev+0000000\x1b\\\x1b[?62;22;52c")`
    é `Some("ghostty 1.3.0-dev+0000000")`; `kitty(0.35.2)` também; sem `ESC \` final,
    mais de 64 bytes, ou com byte de controle dentro: `None`.
  - `only_kitty_and_ghostty_from_1_4_0_are_sent_compressed`:
    `compresses(Kitty, None)` = `true`; Ghostty com `1.3.0-dev+0000000`, `1.3.2`,
    `1.4.0-dev`, `1.4.0-dev+abc`, `1.4`, `1.4.0.1`, `abc`, `None` = `false`; com
    `1.4.0`, `1.4.0+abc`, `1.4.1-dev`, `1.10.0`, `2.0.0` = `true`.
  - `a_compressed_picture_is_one_zlib_stream_of_its_pixels`: com a compressão ligada,
    a primeira sequência tem `o=z`; as partes juntas, decodificadas de base64 e
    descomprimidas por `flate2::read::ZlibDecoder`, dão os mesmos pixels; o teste
    existente (linha ~935) continua valendo com ela desligada.
  - `the_information_says_when_pictures_go_compressed`: `describe` com Ghostty e
    compressão dá `"the terminal's graphics (Ghostty, compressed)"`.
- [ ] **Passo 2:** `cargo test graphics` — falha.
- [ ] **Passo 3: implementar.** `version`: achar `\x1bP>|`, pegar até `\x1b\\`, só
  ASCII imprimível, no máximo 64 bytes. `compresses`, para o Ghostty:

  ```text
  texto = sem o prefixo "ghostty "; corta no '+' (build fora)
  núcleo, pré = separa no primeiro '-'
  núcleo = exatamente três números u32 separados por '.', senão false
  (a, b, c) > (1, 4, 0)  ou  ((a, b, c) == (1, 4, 0) e não há pré)
  ```

  `detect`: `ask()` devolve a resposta; `says_ok` decide `State::Yes`, e então
  `compress = compresses(t, version(&resposta))`. `transmit_as` lê `compressing()`:
  com ela, comprime os pixels inteiros com `flate2::write::ZlibEncoder` em
  `Compression::fast()`, divide o resultado em `CHUNK` e põe `o=z` na primeira
  sequência. Trocar o comentário de `transmit` (o defeito, a correção na 1.4.0, a regra
  de agora). `describe` acrescenta `, compressed`.
- [ ] **Passo 4:** `cargo test` — passa.
- [ ] **Passo 5:** o autor confere no Ghostty dele (1.3.0-dev): a informação diz sem
  compressão e as imagens aparecem. Se puder, num Kitty ou Ghostty ≥ 1.4.0, com
  compressão.
- [ ] **Passo 6: commit** `Terminal: ask its version, and compress pictures only where it is safe`.

### Tarefa 4: o manual em inglês e o estado dos planos

**Arquivos:**
- Modificar: `docs/manual/viewer.md` (seção "The images of a book", linha ~142, e
  "Images", ~196), `docs/manual/configuration.md` (`reader_pictures`)
- Modificar: `docs/plans/viewer-ebook-pictures-inline.md` (etapas 4 e 5 feitas),
  `docs/plans/viewer-images-kitty.md` (a compressão de volta, com a regra),
  `docs/plans/viewer-pictures-finish.md` ("Implementação"), `BACKLOG.md` (tirar o
  que foi feito de "The images of an ebook" e de "Images in the viewer")

- [ ] **Passo 1:** escrever: o FB2 com imagens como o EPUB; a opção e o que muda
  desligada; que no Kitty e no Ghostty 1.4.0 ou mais novo as imagens vão comprimidas,
  e por quê (por ssh pesa menos).
- [ ] **Passo 2:** `site/build.sh` (ou o que ele usa para checar links) — sem links
  quebrados.
- [ ] **Passo 3: commit** `Manual: pictures in FictionBooks, the option, and compression`.

### Tarefa 5: as traduções

**Arquivos:**
- Modificar: `docs/manual/{pt,es,de,fr,zh}/viewer.md` e `configuration.md`

- [ ] **Passo 1:** traduzir as seções mudadas na Tarefa 4 e a etapa 3 de
  [viewer-ebook-pictures.md](viewer-ebook-pictures.md) (o que já está em inglês sobre
  `A`, `]` `[` e as imagens dentro das linhas), mantendo âncoras e links como nas outras
  traduções ([manual-translations.md](manual-translations.md)).
- [ ] **Passo 2:** checar links do site de novo.
- [ ] **Passo 3: commit** `Manual: the pictures of a book in five languages`.
