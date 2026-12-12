# Duas páginas lado a lado: livros (EPUB, FB2) e quadrinhos

Pedido e decidido pelo autor em 2026-12-08. Vale para os livros lidos no viewer (EPUB
e FB2, que já têm páginas na leitura) e para os quadrinhos de
[viewer-comics.md](viewer-comics.md), que seguem a mesma regra de pares.

## Por quê

Ler como num livro aberto. Num terminal largo, uma coluna de 70 células no meio deixa
metade da tela vazia; duas páginas lado a lado aproveitam o espaço e leem como o
impresso. Nos quadrinhos é mais que conforto: um desenho muitas vezes atravessa a
página par e a ímpar seguinte como uma imagem só, e só se vê inteiro com as duas
juntas, no par certo.

## Os pares, como no impresso

- **A página 1 (a capa, ou a página de rosto do livro) fica sozinha, à direita.** Nos
  quadrinhos, a página sozinha fica centrada (decidido em 2026-12-12, ver a etapa 6 em
  [viewer-comics.md](viewer-comics.md#duas-páginas-lado-a-lado-etapa-6)).
- Depois, **pares à esquerda e ímpares à direita**: 2-3, 4-5, 6-7.
- Ir para qualquer página mostra o par que a contém. **Space e PgDn** avançam um par,
  **PgUp** volta um; Home e End vão ao primeiro e ao último.
- O rodapé diz as duas: `páginas 4–5 de 312` (no livro, no lugar do que diz hoje a
  página; o resto do rodapé fica).
- A última página, se for par, fica sozinha à esquerda.

## Livros (EPUB e FB2)

Um livro comum não tem número de página: o texto se reorganiza conforme a largura.
As páginas são as do Xylem, cada uma uma tela de linhas da coluna de leitura.

- **Quando:** a janela comporta duas colunas na largura de leitura (`reader_width`,
  70 por padrão) com um espaço entre elas (4 células) e as margens de hoje. Com
  `reader_width = 0` (a janela inteira), nunca. Uma janela que estreita volta a uma
  página; uma que alarga passa a duas.
- **Numeração corrida desde a página de rosto** (escolha do autor, "A"): o texto segue
  sem buracos; um capítulo começa onde o anterior acabou, à esquerda ou à direita.
- **O tamanho da janela muda os pares.** Ao redimensionar, a numeração é refeita, e o
  livro abre no par onde está o texto em que a leitura estava (a primeira linha da
  página da esquerda de antes), como hoje ele guarda o lugar ao refazer o layout.
- **O que acompanha:** a busca (`/`, `\`) e o salto (`g`, Tab nos conteúdos, um link)
  mostram o par que contém o destino, com o destaque na página certa. Enter (as notas
  da página) junta as notas chamadas nas duas. `A` abre a primeira imagem do par. `R`
  guarda o lugar como hoje (a linha, não o número da página, que depende da janela).
- **As imagens dentro do livro** (Kitty e Ghostty) valem nas duas páginas, cada figura
  no máximo da largura da sua coluna.
- `Z` (só o texto) mostra o par sem moldura.

## Quadrinhos

- **Quando:** a área do viewer, em pixels (células vezes o tamanho da célula; nos meios
  blocos, uma célula vale 1 × 2), é mais larga que alta. Cada página ocupa uma metade,
  inteira e com a proporção dela, encostada no meio (a da esquerda alinhada à direita, a
  da direita à esquerda), como um livro aberto.
- **Página dupla:** uma imagem mais larga que alta, ou marcada `DoublePage="true"` no
  `ComicInfo.xml`, ocupa as duas metades sozinha e conta como um par; a página seguinte
  começa um par novo, à esquerda.
- O zoom (`+`, `-`, `0`, `1`) e as setas, num par, valem para as duas como uma imagem
  só (a decidir no plano, se for simples; senão o zoom mostra uma página só).

## A opção

`reader_spread = "auto" | "off"` em `[options]`, com uma linha em "Reading (ebooks)" no
F12; padrão `auto`. Vale para livros e quadrinhos. `off`: uma página por vez, como hoje.

## Não objetivos

- **EPUB de layout fixo** (`rendition:layout pre-paginated`, com `page-spread-left` e
  `page-spread-right` no livro): o Xylem não monta páginas de layout fixo. Mais adiante,
  um desses cujas páginas são só uma imagem cada pode ser lido como um quadrinho, com os
  pares que o livro diz.
- **Capítulo começando sempre à direita**, com meia tela vazia (a numeração "B"):
  recusada pelo autor em favor do texto corrido.
- **Leitura da direita para a esquerda (mangá):** os pares se invertem; fica para
  depois, junto com a dos quadrinhos.
- Mais de duas páginas.

## O que seria um fracasso

- Perder o lugar da leitura ao redimensionar ou ao ligar e desligar a opção.
- Um desenho de página dupla partido ao meio, ou o par errado (ímpar à esquerda) num
  quadrinho.
- Um teste que passe só num tamanho de janela: a regra dos pares tem de valer para
  qualquer largura e altura.

## Abordagens consideradas

- **Numeração (escolhida: A, corrida desde a página de rosto)**, contra **B, cada
  capítulo à direita**, mais fiel ao impresso, mas com várias meias telas vazias por
  livro.
- **Quando mostrar duas, no livro:** pela largura de leitura (escolhido), contra uma
  largura fixa de janela. A largura de leitura já é o que o leitor escolheu como
  confortável; duas colunas assim é o mesmo conforto duas vezes.
- **Quando mostrar duas, no quadrinho:** pela proporção da área em pixels (escolhido),
  contra uma largura mínima em células, que não diz nada sem o tamanho da célula.

## Fica com quem implementar

Onde guardar a página atual (índice de página, não de imagem, para que mostrar duas
seja só escolher o par), o espaço exato entre as colunas e as margens, e como a busca
destaca a página certa do par.
