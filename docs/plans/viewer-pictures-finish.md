# Fechar as imagens no viewer: FB2, a opção, o manual e a compressão

Aprovado pelo autor em 2026-12-08, para a próxima release (0.11.0). Fecha o que
ficou pendente em [viewer-ebook-pictures-inline.md](viewer-ebook-pictures-inline.md)
(etapas 4 e 5), em [viewer-ebook-pictures.md](viewer-ebook-pictures.md) (etapa 3) e
em [viewer-images-kitty.md](viewer-images-kitty.md) ("O defeito do Ghostty, depois do
relato").

## Por quê

A release vai anunciar as imagens dentro dos livros. Hoje elas só valem no EPUB, não
há como desligá-las, e o manual só fala delas em inglês. Além disso, as imagens vão
ao terminal sem compressão (7 MiB em base64 numa área de 1500 × 900), o que pesa por
ssh. A compressão foi tirada porque derrubava o Ghostty 1.3; ela volta só onde o
Xylem tem certeza de que o terminal a aguenta.

## Objetivos

1. **FB2 como o EPUB.** As imagens pequenas dentro das linhas, as outras como
   figuras entre os parágrafos, a fórmula na cor do texto, com os mesmos tetos (64
   imagens e 32 MiB no terminal, 64 MiB decodificados). O tamanho de cada imagem sai
   do começo do base64 do seu `<binary>`, nunca do texto do livro.
2. **Uma opção para desligar.** `reader_pictures = true` em `[options]`, junto das
   outras opções de leitura (`reader_width`, `reader_justify`; o plano antigo falava de
   uma seção `[reader]`, que não existe), com uma linha em "Reading (ebooks)" no F12.
   Desligada, o livro mostra só o texto, como sem os gráficos do terminal; `A` e `]` `[` continuam
   abrindo as imagens.
3. **O manual.** Em inglês: as imagens dentro dos livros, o FB2, a opção, a
   compressão. Depois as traduções (pt, es, de, fr, zh), junto com a etapa 3 de
   [viewer-ebook-pictures.md](viewer-ebook-pictures.md).
4. **Compressão só onde é segura.** A consulta ao terminal passa a pedir também a
   versão (`XTVERSION`, `ESC [ > 0 q`), antes do pedido de atributos que encerra a
   espera. Comprime (`o=z`, zlib pelo `flate2`):
   - no **Kitty**, sempre (aceita `o=z` desde o começo do protocolo);
   - no **Ghostty**, só se a versão, comparada como versão semântica, for **≥ 1.4.0**.
     `1.4.0-dev` é anterior a `1.4.0` e fica de fora (uma compilação de
     desenvolvimento pode ser anterior à correção, PR 14422 do Ghostty); `1.4.1-dev`
     entra. O `+commit` é ignorado;
   - sem resposta, ou com resposta que não segue o formato: sem compressão.

   A página de informações diz se as imagens vão comprimidas.

## Não objetivos

- Sixel, iTerm2, tmux com passthrough, WezTerm, Konsole.
- Imagens em notebooks, Markdown e documentos do Office.
- Quadrinhos (CBZ, CB7, CBT, CBR): especificação própria, em
  [viewer-comics.md](viewer-comics.md).
- Figuras em células de tabela no FB2 (o EPUB as tira da tabela): tabelas com imagens
  são raras no FB2; ficam como linha de texto.

## O que seria um fracasso

- Derrubar o terminal do usuário. Na dúvida sobre a versão, não comprime.
- Um FB2 hostil (cabeçalho mentindo o tamanho, base64 enorme ou inválido, mil
  imagens) travando a tela, passando dos tetos ou fazendo o Xylem cair.

## A resposta do Ghostty, conferida

No Ghostty do autor (2026-12-08), `printf '\e[>0q'` respondeu
`ESC P > | ghostty 1.3.0-dev+0000000 ESC \`. O Kitty responde `kitty(0.x.y)` no mesmo
lugar. A resposta é texto de fora: lida até `MAX_ANSWER`, aceita só no formato
`ESC P > | <texto> ESC \`, e a versão só se for `ghostty ` seguido de números.

## Abordagens consideradas

- **Opção:** um booleano próprio (escolhido), contra um terceiro valor de `pictures`
  (`auto`, `blocks`, `no_books`). O booleano é mais claro, e as duas coisas são
  independentes: a forma de desenhar e se o livro mostra imagens.
- **Versão do terminal:** `XTVERSION` pela própria consulta (escolhido), contra
  `TERM_PROGRAM_VERSION`. A variável de ambiente não passa pelo ssh, que é onde a
  compressão mais ajuda; a consulta vai pelo próprio terminal.
- **Ghostty de desenvolvimento:** comparação semântica (escolhido), contra comprimir
  em toda `1.4.0-dev`. Mais conservador, ao custo de quem usa a 1.4 de
  desenvolvimento ficar sem compressão até a 1.4.0.

## Fica com quem implementar

O nível de compressão (rápido), como o FB2 reaproveita o código do EPUB, onde a
versão fica guardada junto do estado da consulta, e o texto da linha no F12.

## Implementação (2026-12-08)

- **A opção:** `reader_pictures` em `[options]`, `H` em "Reading (ebooks)" no F12,
  `ReaderOptions.pictures`; desligada, `render_epub` não passa a `cell`, como no
  Autoview.
- **FB2:** `Scan::read` mede cada `<binary>` quando há tela de imagens (no máximo
  `PICTURE_HEAD` bytes, um de cada vez, `head_size`); `render_with` recebe o
  `PictureScreen` e reparte em células e figuras por `cells_and_figures`, agora comum
  com o EPUB. Medido (release): um FB2 de 500 fórmulas abre em 7 ms, e cada imagem é
  relida do livro em 0,3 ms (livro de 171 KiB; cresce com o tamanho do livro).
- **Compressão:** `version` lê a resposta do `XTVERSION` (ASCII imprimível, até 64
  bytes), `compresses` decide, `Memory.compress` guarda, `transmit_as` manda `o=z`
  com `Compression::fast()`. A página de informações diz `(Ghostty, compressed)`.
- **Falta conferir:** no Ghostty do autor, que as imagens continuam aparecendo (sem
  compressão); num Kitty ou Ghostty ≥ 1.4.0, com compressão.
