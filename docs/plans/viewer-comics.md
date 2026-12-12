# Quadrinhos no viewer: CBZ, CB7, CBT e CBR

Pedido do autor em 2026-12-08, depois das imagens no viewer. Aprovado no mesmo dia,
com a regra do CBR abaixo. O autor lê quadrinhos: o viewer é para ler revistas
inteiras, não só para folhear.

## Por quê

Agora que o viewer desenha imagens (Kitty e Ghostty, meios blocos no resto), uma revista
em quadrinhos é só um arquivo compactado de imagens em ordem. O Xylem já lê ZIP, 7z e TAR
em Rust (`src/archive.rs`) e já mostra PNG, JPEG, GIF, WebP e BMP com zoom
(`src/viewer/image.rs`).

## Formatos

| Extensão | O que é | Leitura |
|---|---|---|
| `.cbz` | ZIP | `archive.rs` (`zip`) |
| `.cb7` | 7z | `archive.rs` (`sevenz_rust2`) |
| `.cbt` | TAR | `archive.rs` |
| `.cbr` | RAR, ou um ZIP/7z renomeado | pelos primeiros bytes |

**CBR (regra do autor):** o tipo vem dos primeiros bytes, nunca da extensão. Se for ZIP
(`PK\x03\x04`) ou 7z (`7z\xBC\xAF\x27\x1C`), abre como tal. Se for RAR de verdade
(`Rar!\x1A\x07\x00` ou `Rar!\x1A\x07\x01\x00`), o viewer diz: "This is a RAR archive:
Xylem does not read RAR yet." e mostra os bytes (`H`), como faz com o que não reconhece.
Não há descompressor de RAR em Rust puro maduro, e a `unrar` é C++: fica de fora pela
mesma regra que tira o C dos leitores de arquivos hostis.

## Como se lê

- **`V` numa revista abre a primeira página** ocupando a tela, com a imagem do jeito que
  `V` já mostra uma imagem (zoom com `+` `-`, setas movendo, `0` volta).
- **Space e PgDn** vão para a página seguinte, **PgUp** e Backspace para a anterior,
  **Home** e **End** para a primeira e a última; o rodapé mostra `página 3 de 24`.
  Numa página com zoom, as setas movem a imagem, como hoje.
- **As páginas** são as entradas que são imagem (pelos primeiros bytes, não pelo nome),
  em ordem natural de nome (`page2` antes de `page10`, pastas incluídas no nome),
  ignorando `__MACOSX/`, arquivos ocultos e `Thumbs.db`. O `ComicInfo.xml`, se houver,
  dá título, série, número e autores para uma página de informação (`I`).
- **O Autoview mostra a capa** (a primeira página), em meios blocos ou com os gráficos,
  como uma imagem solta.
- **`R` guarda a página onde a leitura parou**, como nos livros, no mesmo
  `reading.toml`, pela mesma identificação por hash.
- **Duas páginas lado a lado** (decidido em 2026-12-08, em
  [viewer-spread.md](viewer-spread.md)): quando a área é mais larga que alta, a capa
  sozinha à direita e depois os pares do impresso, **pares à esquerda e ímpares à
  direita** (2-3, 4-5), porque nos comics um desenho muitas vezes atravessa a página par
  e a ímpar seguinte. Uma página dupla (mais larga que alta, ou `DoublePage="true"` no
  `ComicInfo.xml`) ocupa as duas metades sozinha. A página atual é um índice de página,
  não uma imagem. A opção `reader_spread` vale aqui também.
- **Leitura da direita para a esquerda (mangá):** fora da primeira versão.

## Arquivo hostil

- Limites de `archive.rs`: número de entradas, tamanho dos caminhos, `MAX_SKIP` no 7z
  sólido e no TAR comprimido; `..` e caminhos absolutos nunca saem do arquivo (aqui nada
  é extraído para o disco: as páginas vão para a memória).
- Cada página passa pelos limites de imagem que já existem (tamanho declarado, memória
  decodificada, tempo, Esc).
- A página seguinte é lida em segundo plano; a tela nunca espera a descompressão.
- Um 7z sólido ou um `.cbt.gz` lê tudo de novo a cada página pulada para trás: ver se
  vale guardar as páginas já lidas, com teto de memória (a decidir no plano, medindo).

## Não objetivos

- RAR de verdade.
- PDF de quadrinhos. Quando este plano foi escrito, isso pedia uma biblioteca em C.
  Desde 2026-12-12 o `hayro` desenha PDF em Rust puro: ver
  [viewer-pdf.md](viewer-pdf.md).
- Editar, converter ou reempacotar.

## Etapas

1. CBZ, CB7 e CBT em `V`: páginas, teclas, rodapé, CBR pelos bytes com o aviso do RAR.
2. A capa no Autoview.
3. `R` e o `ComicInfo.xml`.
4. Duas páginas lado a lado ([viewer-spread.md](viewer-spread.md)).
5. O manual em inglês e as traduções.
