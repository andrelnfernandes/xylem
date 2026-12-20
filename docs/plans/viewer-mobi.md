# Plano: MOBI como livro no viewer

Pedido em 2026-11-21 (BACKLOG, "MOBI ebooks"), começado em 2026-12-19: "vamos começar a
implementação do reader do MOBI na mesma forma do epub reader". O autor ficou ausente
durante o trabalho e deixou as decisões comigo, para mostrar na volta: estão todas na
seção **Decisões**, cada uma com a razão e com o que seria a alternativa.

## Objetivo

Um `.mobi` (e `.azw`, `.prc`) abre como um EPUB e um FB2 abrem: a página de rosto, o
texto em coluna, o relatório (`I`), o sumário, as notas, `R` e o tempo de leitura. Nada
disso é código novo: o MOBI é traduzido para o mesmo `Writer` do EPUB
(`src/viewer/epub.rs`), como o FB2 já faz (`src/viewer/epub/fb2.rs`).

## O formato, e o que se lê dele

- **Banco Palm** (PalmDB): cabeçalho de 78 bytes, com `BOOKMOBI` em 60 e o número de
  registros em 76; depois a lista, 8 bytes por registro, cujos 4 primeiros são onde ele
  começa. Um registro vai do seu começo ao começo do seguinte.
- **Registro 0**: cabeçalho PalmDOC (compressão, tamanho do texto, quantos registros de
  texto, cifra), cabeçalho MOBI (codificação, versão, primeiro registro de imagem, onde
  está o título, as marcas do que vem no fim de cada registro), e os metadados EXTH
  (autor, editora, descrição, ISBN, assunto, data, ASIN, idioma).
- **Texto**: os registros 1 a N, cada um com até 4096 bytes de texto, crus ou em PalmDOC
  (LZ77). No fim de cada registro pode haver bytes que não são texto (índices, e os bytes
  de um caractere cortado pelo fim do registro): são medidos de trás para a frente e
  tirados.
- **O texto é HTML de 1999**: atributos sem aspas (`filepos=0000012345`), `<p>` que nunca
  fecha, maiúsculas, `&` solto. Os links dizem o byte do texto a que levam (`filepos`),
  as imagens o número do seu registro (`recindex`), e `<mbp:pagebreak/>` separa os
  capítulos. O sumário do livro é uma página do próprio texto, apontada por
  `<guide><reference type="toc" filepos=...>`.

### De onde vêm os números

Os deslocamentos foram escritos de memória e depois conferidos, em 2026-12-19, com as
páginas MOBI, PDB e PalmDOC do wiki do MobileRead: o cabeçalho Palm (tipo em 60, número
de registros em 76, lista em 78, 8 bytes por item), o PalmDOC (compressão 1, 2 e 17480;
cifra em 12), o MOBI (codificação em 28, versão em 36, nome em 84 e 88, primeira imagem
em 108, marca do EXTH `0x40` em 128, marcas do fim de registro em 240, válidas com
cabeçalho de 228 bytes ou mais e versão 5 ou mais), o EXTH (o tamanho de cada item inclui
os 8 bytes do tipo e do tamanho; 100, 101, 103, 104, 105, 106, 108, 109, 113, 121, 503,
524), a ordem e o tamanho das entradas do fim de registro, e as faixas de bytes do
PalmDOC. Tudo bateu.

### Conferido com livros reais (2026-12-19)

O autor pôs treze livros em `~/Downloads`: doze dizem ter sido feitos pelo calibre (de 0.9.25
a 3.48), e o que não diz traz cópia KF8 junto; de 12 KiB a 747 KiB de texto, de
nenhuma a 64 imagens; um deles é um quadrinho, só de imagens. Todos em PalmDOC, UTF-8,
versão 6, com as duas marcas de fim de registro (`0x3`).

- O texto de cada um saiu com exatamente o tamanho que o cabeçalho declara, e é UTF-8
  válido: as tabelas, o PalmDOC e os bytes do fim de registro estão certos.
- Cada imagem citada no texto é um registro que começa como JPEG: `recindex` conta a
  partir de 1 sobre o primeiro registro de imagem, como eu lembrava.
- Cada linha de cada sumário leva a uma linha do texto, e é a linha certa (conferi o
  texto da linha de chegada contra o título da entrada).
- O livro com cópia KF8 é lido pela cópia antiga, e o relatório diz que há a outra.
- O mais lento levou 0,26 s (compilação de depuração).

O que os livros mudaram no desenho está nas decisões 3, 4 e 5. **Continua sem conferir**:
um livro só em KF8 (que a versão 8 no cabeçalho é a marca, vem da minha memória do
KindleUnpack), um com HUFF/CDIC, um com DRM e um em Windows-1252: nenhum dos treze é
assim.

## Decisões

1. **Um módulo filho do EPUB**, `src/viewer/epub/mobi.rs`, pelo caminho do FB2:
   `render_with` devolve o mesmo `Book`, montado por `assemble`. Alternativa: um leitor
   à parte, que teria de repetir a página de rosto, o relatório, as notas e o `R`.
2. **Um leitor de HTML próprio, tolerante, em cima dos bytes.** O `Xml` do EPUB
   (`quick-xml`) recusa atributos sem aspas e conta com as marcas fechadas, e o MOBI não
   é XML. Além disso `filepos` conta bytes do texto como ele está no arquivo, então o
   leitor precisa dizer em que byte cada marca começa: por isso ele anda nos bytes e só
   decodifica cada pedaço de texto. São cerca de 200 linhas, sem dependência nova.
3. **Capítulo é o que fica entre duas quebras de página.** Uma quebra sem nada depois
   não faz capítulo. O título vem, nesta ordem: do cabeçalho com que ele começa; da linha
   do sumário que leva ao seu começo; da sua primeira linha, se for curta (até 80
   caracteres) e estiver em destaque (negrito, centralizada, fonte grande); do título do
   livro, no primeiro; e por fim `Chapter 7`. A terceira regra veio dos livros reais:
   doze dos treze não usam `<h1>`…`<h6>` nenhuma vez, os títulos são parágrafos em
   negrito. Alternativa para capítulos e títulos: o índice NCX do livro (registros
   INDX), que é outro formato inteiro para ler; ficou de fora (ver abaixo).
4. **Sumário: a página de sumário do próprio livro**, lida na passada inicial (ela
   costuma estar no fim do arquivo, e os títulos dos capítulos precisam dela antes). Do
   byte que o `guide` aponta até a quebra de página seguinte, cada link vira uma entrada;
   listas e citações aninhadas dão o nível, contado a partir da menos funda (os livros do
   calibre embrulham a página toda em `<blockquote>`). Uma página com menos de três links
   não é sumário: num livro com cópia KF8 o `guide` apontava para uma página
   com duas chamadas de nota. Sem sumário, vale a lista dos capítulos.
5. **Links por byte, até a linha.** Uma passada antes da leitura junta os bytes apontados
   (até 200.000). Na leitura, ao passar por um deles: se o que vem antes de qualquer
   texto é um cabeçalho, o link leva ao cabeçalho; senão, à linha do texto que começa
   ali. A primeira versão levava ao começo do capítulo, como o EPUB faz com um `id` que
   não é de cabeçalho, e os livros reais mostraram que não serve: num deles 20 entradas
   do sumário caíam no mesmo capítulo de 17.000 palavras. Para isso o documento ganhou
   um **lugar no meio do texto** (`DocEvents::place`, `Writer::mark`): um evento que não
   mostra nada e dá nome à linha em que está. É a única mudança em código que o EPUB e o
   Markdown também usam (`src/viewer/markdown.rs`): só vale em documento com lugares, e
   o cabeçalho com `id` continua como era. O primeiro elemento depois do byte também
   recebe o `id`, e é assim que o parágrafo de uma nota é guardado para o Enter.
6. **O que HTML fecha sozinho, eu fecho**: `<p>` ao abrir outro bloco, `<li>` no
   `<li>` seguinte, `<td>`/`<tr>` idem. Sem isso, 10.000 parágrafos nunca fechados
   passavam do teto de 512 elementos abertos do `Writer` e o resto do livro perdia a
   forma. Há um teste com 5.000.
7. **Imagens: o registro, e só ele.** `recindex="00012"` é o 12º registro a contar do
   primeiro de imagem. O lugar da imagem é `PictureAt::Binary(número do registro)`, o
   mesmo tipo do FB2, e o viewer decide pelo começo do arquivo qual dos dois leitores
   chamar (`embedded_picture`). Só vale um registro depois do texto; o tamanho em pixels
   vem dos primeiros bytes do registro, nunca do livro. `A`, `]`, `[`, as imagens dentro
   da linha e as figuras funcionam como no FB2.
8. **Codificação**: 1252 e UTF-8, que são as duas que o formato tem. Outra página de
   código é dita no relatório e o texto é lido como UTF-8, como o FB2 faz com uma
   codificação desconhecida. `&#151;` e os outros números de 128 a 159 são lidos como o
   Windows-1252 os tem (travessão, aspas), como os navegadores fazem.
9. **O que não é lido é dito, com os metadados à mostra.** DRM (cifra diferente de zero
   no cabeçalho), HUFF/CDIC e livro só em KF8 abrem com a página de rosto, o relatório
   com título, autor e editora, e uma linha dizendo por que o texto não está ali. O DRM
   aparece no relatório como no EPUB (`Protected by DRM (Mobipocket)`). Alternativa:
   mostrar os bytes com uma nota; escolhi o livro vazio porque os metadados não são
   cifrados e é o que se quer saber de um arquivo desses.
10. **HUFF/CDIC fica para uma segunda etapa.** Sei o algoritmo, mas não tenho na máquina
    nenhum livro com essa compressão nem ferramenta que faça um, e um teste feito pelo
    meu próprio codificador só provaria que concordo comigo mesmo. Não entrego
    descompressor de arquivo hostil sem um arquivo de verdade para conferir.
11. **KF8 (AZW3) fica para uma segunda etapa.** É um formato parecido com o EPUB por
    dentro (esqueletos e fragmentos, links `kindle:pos:fid`, CSS), não uma variação do
    MOBI antigo. Um arquivo com as duas cópias (o que o KindleGen faz) é lido pela
    antiga, e o relatório avisa que há a outra.
12. **`.prc` e `.azw3` entram pelo nome, mas só com `BOOKMOBI` nos bytes.** Um `.prc`
    que é programa do Palm continua sendo bytes.
13. **Em páginas, como o EPUB; sem `J`.** (Mudada em 2026-12-19, a pedido do autor: a
    primeira versão ficava só em texto.) Num terminal com gráficos o `V` abre o livro em
    páginas, pelo mesmo compositor do EPUB (processo à parte), e `T` troca entre as
    páginas e o texto. O `Translator` escreve, na mesma passada que alimenta o `Writer`,
    o XHTML de cada capítulo (`Xhtml`): os mesmos capítulos, na mesma ordem, para que
    página e linha do texto digam o mesmo lugar. O MOBI não tem CSS nem fontes: os
    atributos do HTML antigo viram `style` (`align`; `width` de parágrafo é o recuo da
    primeira linha e `height` o espaço acima; `size` de `<font>`; `<center>`); só os
    elementos de uma lista fixa são escritos, e de atributos só `id`, `href`, `align`,
    `colspan` e `rowspan`; um link leva ao `id` posto onde o `filepos` aponta; a imagem
    é o seu registro, dentro dos tetos de imagens do EPUB. Livro que não pode ser lido
    é uma página que diz por quê. Juntar parágrafos cortados (`J`) continua só do EPUB,
    e `H` vai aos bytes.
14. **Lido no processo do viewer, como o EPUB e o FB2 em texto.** Não há decodificador
    em C nem biblioteca de terceiros no caminho: é Rust seguro, com `panic_guard` em
    volta. As imagens são decodificadas no processo à parte que já existe.
15. **Tipo de arquivo**: `Mobipocket ebook`, pelos bytes; `.mobi`, `.azw` e `.azw3` na
    categoria de documentos.
16. **Um alvo de fuzz próprio**, `mobipocket`, em vez de mais um caso no `ebook` (cujos
    quatro casos do primeiro byte já estão tomados): lê o livro com e sem tela de
    imagens e pede os primeiros registros como imagem.

## Modelo de ameaça

O arquivo vem de qualquer lugar, e o formato só é conhecido por engenharia reversa.

| O que o arquivo pode mentir | O que acontece |
|---|---|
| Número de registros maior que a lista | A lista inteira tem de caber no arquivo, senão não é um livro |
| Começo de registro fora do arquivo, antes da lista, ou depois do seguinte | O registro não existe: o texto para ali e o livro é dito cortado |
| Tamanho do texto enorme | O teto é o menor entre o declarado e o limite de uma parte (64 MiB; 4 MiB no Autoview) |
| PalmDOC que copia de antes do registro, ou par cortado | O registro termina ali |
| PalmDOC que expande (2 bytes viram 10) | Limitado pelo mesmo teto, conferido a cada byte |
| Tamanho dos bytes do fim maior que o registro | O registro fica vazio, nada é lido fora dele |
| Tamanho do cabeçalho MOBI ou do EXTH errado | Cada campo só é lido se couber no registro 0; EXTH para no primeiro item que não cabe (teto de 2.000 itens) |
| `recindex` apontando para o cabeçalho ou para o texto | Só registros depois do texto são imagens |
| `filepos` fora do texto, repetido aos milhares | Teto de 200.000 lugares; um que não é alcançado não leva a lugar nenhum |
| Marcas nunca fechadas, aninhadas sem fim | Teto de 256 abertas aqui e de 512 no `Writer` |
| Scripts, formulários, endereços de fora | Contados no relatório pelo `Writer`, como no EPUB; nada é executado nem buscado |
| Livro que demora | O limite de tempo do viewer, conferido a cada 64 registros e a cada 4.096 marcas |

## Implementação (2026-12-19)

- `src/viewer/epub/mobi.rs`: `Palm` (registros), `Header` (PalmDOC, MOBI, EXTH),
  `trailing`, `unpack`, `text_of`, `Html` (o leitor tolerante), `Scan` (lugares e
  sumário), `Translator` (para o `Writer`), `metadata`, `picture_bytes`, `render_with`;
  e `test_books`, que monta livros para os testes e para as sementes.
- `src/viewer.rs`: campo `mobi`; `embedded_picture`; o ramo do MOBI em `render_epub`;
  fora do `J`; um arquivo grande não é aberto em janela.
- `src/viewer/typeset/worker.rs`: o livro que começa como MOBI vem de
  `mobi::pages_source`. `src/viewer/typeset/layout.rs`: um trecho maior que o texto do
  seu bloco ganha linha mais alta na mesma proporção (vale também para o EPUB).
- `src/filetype.rs`: `Mobipocket ebook`, e as extensões na categoria de documentos.
- `src/fuzz.rs`, `fuzz/`: o alvo `mobipocket`, três sementes, a linha no workflow.
- Testes: 17 no módulo (PalmDOC, bytes do fim, o HTML, o livro, imagens, links e notas,
  codificações, o que não é lido, arquivo cortado em cada byte e cada byte dos
  cabeçalhos trocado por quatro valores), um no viewer (abrir do disco e de dentro de
  um arquivo, capítulos, `A` na imagem, `.prc` que não é livro), um em `filetype`.

## O que ficou de fora

- **HUFF/CDIC** e **KF8** (decisões 10 e 11).
- **O índice NCX** (registros INDX): daria capítulos e sumário mesmo em livro sem página
  de sumário. Hoje esses livros têm a lista dos capítulos pelas quebras de página.
- **A capa** (EXTH 201) quando o texto não a mostra: `A` só abre imagens que o texto
  cita.
- **PalmDOC puro** (`TEXtREAd`, texto sem HTML): não é MOBI; abre como bytes.
- **O idioma pelo código de localidade** do cabeçalho, quando o EXTH 524 não vem.
