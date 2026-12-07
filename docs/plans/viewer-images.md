# Plano: imagens no viewer

Origem: pedido do autor em 2026-12-02 (BACKLOG, "Images in the viewer") e conversa de
2026-12-06. **Aprovado pelo autor em 2026-12-06 ("Sim, aprovo"), com as três
recomendações de "Decisões". Nada implementado.** Cada etapa é um PR.

As imagens tinham sido descartadas no plano das Visões ([views.md](views.md)) por dois
motivos: um protocolo por terminal, e um decodificador alimentado com arquivos hostis.
Este plano responde aos dois: a primeira etapa não usa protocolo nenhum, e o
decodificador roda com limites postos antes de ler um pixel.

## Objetivo

`V` numa imagem mostra a imagem, ajustada ao quadro, em vez do hex de hoje. O Autoview
mostra a imagem ao passar o cursor. Com vários arquivos marcados, `Ctrl+V` e Espaço
passam de uma imagem para a próxima.

## Formatos

- **Na primeira versão:** PNG, JPEG, GIF, WebP e BMP.
- **GIF e WebP animados:** só o primeiro quadro. O título diz `quadro 1 de N` quando o
  número de quadros é conhecido sem decodificar o resto.
- **Fora:** SVG (é XML com referências externas e pede um renderizador grande), HEIC e
  AVIF (decodificadores em C), TIFF e RAW (superfície grande; só se alguém pedir),
  animação, PDF e vídeo.

## Detecção

Pelos bytes iniciais, nunca pelo nome: uma imagem com extensão errada abre como imagem,
e um arquivo `.png` que não é PNG abre como o que for (texto ou hex). O `filetype.rs` já
reconhece PNG, JPEG e WebP por esses bytes; a detecção do viewer usa a mesma tabela, com
GIF (`GIF87a`, `GIF89a`) e BMP (`BM` e um tamanho de cabeçalho conhecido).

No `viewer.rs`, a imagem entra como os outros formatos de relatório (`v.exe`, `v.cert`,
perto da linha 1689): um campo próprio, decidido depois dos formatos que têm
precedência.

## Dependência

Só a crate `image` 0.25, com `default-features = false` e os recursos `png`, `jpeg`,
`gif`, `webp` e `bmp`. Conferido em 2026-12-06 num projeto de teste: são 25 crates,
todas em Rust, e `cargo tree | grep -- -sys` não acha nenhuma. Os recursos padrão
ficam fora porque trazem `rayon`, o codificador de AVIF, EXR e TIFF.

Decodificadores que entram: `png` (com `fdeflate` e `miniz_oxide`), `zune-jpeg`, `gif`
(com `weezl`), `image-webp`. Conferir de novo a cada atualização.

## Leitor

1. **Cabeçalho primeiro.** O leitor pede ao decodificador só as dimensões e o tipo de
   cor. Se a imagem passa do limite de pixels, não é decodificada: o viewer diz o
   formato, as dimensões e o limite, e abre em hex.
2. **Limites antes de decodificar.** `Limits` com `max_image_width`,
   `max_image_height` e `max_alloc`. A documentação da crate diz que só largura e
   altura são limites estritos; `max_alloc` depende de cada decodificador. Por isso o
   limite de pixels do passo 1 é conferido pelo Xylem, não deixado só à crate.
3. **Numa thread.** A decodificação não tem ponto de parada. Ela roda fora da thread
   principal: a tela fica livre, a nota diz que está lendo, e o Esc fecha o viewer na
   hora, abandonando o resultado. A thread termina sozinha, porque o tamanho do arquivo e o número de
   pixels são limitados. Uma por vez: pedir outra imagem enquanto uma decodifica
   descarta o resultado da primeira ao chegar.
4. **Redução.** A imagem decodificada é reduzida para o tamanho do quadro e a original
   é solta, salvo com zoom (abaixo). O que fica na memória é do tamanho da tela.
5. **Pânico contido.** A chamada passa por `panic_guard::catch`, como os outros
   leitores: um pânico num decodificador vira "não foi possível ler", e o hex abre.

### Limites

| | `V` | Autoview |
|---|---|---|
| Tamanho do arquivo | 256 MiB | 16 MiB |
| Pixels | 64 milhões (256 MiB em RGBA) | 8 milhões (32 MiB) |
| Lado | 65.535 | 65.535 |

64 milhões de pixels cobrem as fotos de celular de 50 MP. Acima do limite, o viewer
diz o tamanho e abre em hex.

## Desenho na tela

### Etapa 1: meios blocos

Cada célula mostra dois pixels, um sobre o outro: o caractere `▀` com a cor de frente
no pixel de cima e a de fundo no de baixo. Código próprio, sem crate além da `image`.
Funciona em qualquer terminal com cor de 24 bits, no tmux, por ssh, no terminal
embutido do Xylem e nas capturas do site, que só registram células de texto.

- **Proporção:** uma célula tem cerca de duas vezes a altura da largura, então dois
  pixels por célula ficam quase quadrados. A imagem é ajustada ao quadro mantendo a
  proporção, e centrada.
- **Transparência:** o canal alfa é composto sobre a cor de fundo do tema.
- **Terminal sem 24 bits:** as cores são aproximadas para a paleta de 256. A regra que
  o Xylem já usa para saber se o terminal tem 24 bits vale aqui.
- **Resolução:** uma tela de 200 × 60 dá 200 × 120 pixels. Serve para reconhecer a
  imagem, não para ver detalhe; é o que a etapa 2 resolve.

### Etapa 2: gráficos do terminal

Kitty primeiro (o Ghostty e o WezTerm falam o mesmo protocolo), depois Sixel e iTerm2.
A decidir depois da etapa 1, com os meios blocos em uso: a crate `ratatui-image` ou um
escritor próprio só do protocolo Kitty. O que se sabe da `ratatui-image` 12.0.0
(conferido em 2026-12-06):

- Aceita o `ratatui` 0.30.
- O recurso padrão `chafa-dyn` liga a biblioteca C `libchafa`: teria de ficar
  desligado.
- Sem ele, traz `icy_sixel`, `base64-simd`, `rand`, `rustix` e `self_cell`, em Rust.
- Descobre o protocolo escrevendo consultas no terminal e lendo a resposta. Isso tem
  de acontecer na partida, antes da leitura de teclas do crossterm, com tempo limite;
  a resposta é mais uma entrada de fora.

Na etapa 2, os meios blocos continuam sendo o que se usa quando o terminal não tem
gráficos, no tmux sem passthrough e no terminal embutido.

## O que o usuário faz

- **`V`:** a imagem ajustada ao quadro. O título traz o formato, as dimensões em
  pixels, o tipo de cor e o tamanho do arquivo.
- **`+` e `-`:** ampliam e reduzem; as setas deslocam a parte visível; uma tecla volta
  ao ajuste (a definir no PR, entre as livres do viewer). Com zoom, a imagem original
  fica na memória enquanto o viewer está aberto, dentro do limite de pixels.
- **`H` e `D`:** hex e dump, como nos outros formatos. A linha de menu lista as outras
  visões, como já faz.
- **Autoview:** a imagem no painel, com os limites menores. Passar o cursor depressa
  por muitas imagens não acumula decodificações (passo 3 do leitor).
- **`Ctrl+V` e Espaço:** a próxima imagem marcada.
- **Archives e máquinas remotas:** o viewer recebe os bytes pelo caminho de hoje, com
  os limites de tamanho que esse caminho já tem.

## Segurança

Todo arquivo é hostil, e os decodificadores de imagem são dos alvos mais atacados que
existem.

- **Bomba de descompressão:** um arquivo de 1 KiB pode declarar 100.000 × 100.000
  pixels. Contido pelo cabeçalho lido primeiro e pelo limite de pixels do Xylem.
- **Tempo:** JPEG progressivo com muitas passadas, PNG entrelaçado, GIF com milhares
  de quadros. Contido pelo limite de pixels, pelo quadro único e pela thread: nada
  prende a tela, e o Esc sempre responde.
- **Memória:** `max_alloc` na crate e, além dele, o teto de pixels conferido antes.
- **Nada do arquivo vai ao terminal como veio.** Na etapa 1 o terminal recebe só `▀` e
  cores. Na etapa 2, só pixels codificados pelo Xylem (base64 ou Sixel); no Kitty,
  nunca o modo em que o terminal lê um arquivo por caminho.
- **Texto de dentro da imagem** (comentários, blocos `tEXt`) não é mostrado nesta
  versão. Quando for (ver "Para depois"), passa pelo tratamento de texto hostil.
- **Sem programa de fora e sem C.**
- **Fuzz desde o primeiro PR:** arquivos truncados e com bytes trocados em cada
  formato, e um teste de propriedade: nenhum arquivo de até N bytes faz o leitor
  entrar em pânico, passar do limite de memória ou do tempo.

## Etapas (um PR cada)

1. **Leitor e meios blocos no `V`:** detecção, limites, thread, redução, desenho,
   título, `H`/`D`, testes e fuzz. Manual em inglês.
2. **Autoview e `Ctrl+V`:** limites menores, descarte da decodificação atrasada.
3. **Zoom e deslocamento.**
4. **Gráficos do terminal (etapa 2 do desenho),** com spec próprio antes:
   [viewer-images-kitty.md](viewer-images-kitty.md), proposto em 2026-12-06 para vir
   antes das etapas 2 e 3, depois que um diagrama se mostrou ilegível em meios blocos.

As traduções do manual e a página do site entram no fim, numa tarefa só.

## Decisões (aprovadas em 2026-12-06, todas pela recomendação)

1. **Meios blocos primeiro,** com código próprio; a `ratatui-image` é avaliada só na
   etapa de gráficos.
2. **Formatos da primeira versão:** PNG, JPEG, GIF, WebP e BMP.
3. **Limite de pixels:** 64 milhões no `V` e 8 milhões no Autoview.

## Questões abertas

- A tecla que volta ao ajuste, e se `+`/`-` conflitam com o que o viewer já faz nessas
  teclas em outros modos.
- Se a redução usa um filtro que suaviza (melhor em fotos) ou o vizinho mais próximo
  (melhor em ícones e capturas de tela), ou escolhe pelo tamanho.
- O título do GIF: contar os quadros pede percorrer o arquivo; decidir se vale.

## Para depois

- **EXIF como relatório** e como colunas do `W`
  ([query-metadata.md](query-metadata.md)): data, câmera, GPS, orientação. Sem ele,
  uma foto de celular gravada deitada aparece deitada; aplicar a orientação pode
  entrar antes do relatório, se incomodar.
- **Imagens dentro de EPUB, notebook Jupyter e Markdown,** com o leitor já testado.
- **Animação.**
- **Miniaturas na lista** (uma grade de imagens do diretório).

## Implementação (2026-12-06, etapa 1)

No branch `viewer-images`, ainda sem revisão do autor. O leitor é `src/viewer/image.rs`;
o modo novo do viewer é `ViewMode::Image`, com o rótulo `PICTURE` na tela.

O que ficou diferente do plano, ou foi decidido ao fazer:

- **Esc fecha o viewer** enquanto a imagem é decodificada, em vez de só parar a
  leitura: a decodificação costuma levar milissegundos, e um Esc preso por ela pediria
  dois toques para sair. A thread abandonada confere um aviso antes de começar e não
  decodifica; a que já começou termina sozinha.
- **Uma decodificação por vez no programa inteiro,** por um `Mutex`: a que foi
  abandonada termina antes de a próxima ocupar memória.
- **Fica na memória uma figura de no máximo 1024 pixels de lado** (4 MiB), reduzida
  logo depois de decodificar. É dela que sai o ajuste a cada tamanho de tela, guardado
  até o quadro mudar. O zoom da etapa 3 vai precisar da original.
- **A orientação do EXIF é aplicada** (estava em "Para depois"): duas linhas com a
  crate, e sem ela a foto de celular aparece deitada.
- **O GIF conta os quadros** andando pelos blocos, sem decodificar nenhum; um WebP
  animado só diz `first frame`.
- **Redução pela média** dos pixels que cada ponto representa; ampliação por número
  inteiro de vezes, até 16, com pixels quadrados.
- **O transparente não é pintado:** a célula fica com o fundo do terminal, qualquer
  que seja a cor dele. O mesmo vale para a meia linha que sobra numa altura ímpar. Na
  primeira versão ela saía preta nos temas cujo fundo não é uma cor fixa (achado pelo
  autor num diagrama de 1541 × 372).
- **Sem aproximação para 256 cores:** o Xylem já desenha os temas em 24 bits.
- **Rodapé e cabeçalho próprios:** só `Hex Dump Edit` e Esc, sem Find, Wrap, cores,
  codepage nem a porcentagem; o aviso de caracteres bidi não aparece numa figura.
- **Limites do `V`:** arquivo de 256 MiB, 64 milhões de pixels, 512 MiB de memória
  pedida pelo decodificador, lado de 65.535.
- **Autoview** continua mostrando os bytes (etapa 2).

Testes: detecção, os cinco formatos, o limite de pixels, redução e ampliação, alfa,
GIF, leitura do arquivo, e um fuzz com cada imagem cortada em todo comprimento e com
cada um dos primeiros 200 bytes trocado por quatro valores.

## Implementação (2026-12-06, etapa 2: Autoview e `Ctrl+V`)

- **Autoview decodifica** com os limites menores: arquivo de 16 MiB, 8 milhões de
  pixels, 64 MiB de memória pedida. Acima disso mostra os bytes e a nota diz por quê.
- **Quadro vazio enquanto lê,** e não os bytes: passando o cursor por várias imagens, o
  hex piscava entre uma e outra. No `V` continuam os bytes.
- **O título do Autoview diz o formato e o tamanho,** porque ele não tem rodapé próprio.
- **Sem acúmulo:** cada arquivo novo solta a leitura do anterior, que não começa se
  ainda esperava a vez (o `Mutex` da etapa 1).
- **O laço principal consulta o Autoview** só pela imagem (`poll_picture`), sem o resto
  do que o `V` lê em segundo plano.
- **Espaço numa figura:** não há o que procurar nela, então no `Ctrl+V` o Espaço e o `+`
  vão para o próximo arquivo marcado e o `-` para o anterior; fora dele, e com `/` ou
  `F`, uma nota diz que uma figura não tem o que procurar, e nenhum prompt abre.
- **Com os gráficos do terminal** o Autoview usa o mesmo caminho do `V`: a imagem é
  enviada a cada arquivo, no tamanho do quadro.

## Implementação (2026-12-06: o PNG convertido como texto)

Achado pelo autor num repositório em que um commit converteu CR LF em LF dentro de 53
imagens e um PDF. O viewer recusava os JPEG com uma nota, mas abria os PNG em hex sem
dizer nada, porque a assinatura deles já não batia e nem eram reconhecidos como imagem.

- **A assinatura do PNG denuncia a conversão:** sem o CR (`89 50 4E 47 0A 1A 0A`), ou
  com um CR a mais. O viewer mostra os bytes com a nota do que aconteceu, no `V` e no
  Autoview, e o tipo do arquivo na lista diz o mesmo.
- **Nada é consertado:** desfazer a conversão seria adivinhar quais LF eram CR LF. O
  manual diz que o caminho de volta é a cópia de antes.
- **JPEG não tem como ser denunciado assim:** fica a nota do decodificador.

## Implementação (2026-12-06, etapa 3: zoom e deslocamento)

- **Teclas:** `+` (e `=`) amplia e `-` reduz, uma vez e meia por toque; `-` para no
  tamanho que mostra a imagem inteira. `1` mostra no tamanho real (um pixel da imagem
  para cada pixel da tela; em meios blocos, para cada meia célula). `0` volta ao ajuste:
  é a tecla que estava em aberto. As setas deslocam um quarto do que aparece, PgUp e
  PgDn quase uma tela, e param nas bordas.
- **`+` e `-` deixam de andar entre os arquivos marcados numa figura** (etapa 2): são o
  zoom. No `Ctrl+V`, Espaço e `N` avançam e `P` volta.
- **O estado é uma escala e um ponto central** (`image::View`), e a geometria é uma
  função pura (`image::layout`): que parte aparece, de que tamanho, sem sair da figura.
  A tela devolve ao viewer o que desenhou, e as teclas partem disso.
- **Ampliação máxima de 16 vezes** o tamanho real.
- **A imagem inteira é lida ao ampliar,** uma vez, quando a figura guardada é uma cópia
  menor (1024 ou 4096 de lado): a cópia aparece ampliada na hora, e a inteira toma o
  lugar dela quando chega. Fica na memória enquanto o viewer está aberto, dentro do
  limite de 64 milhões de pixels (256 MiB), como o plano previa.
- **Amostragem da parte:** pela média ao reduzir e pixel a pixel ao ampliar, de modo
  que uma imagem ampliada mostra os pixels como são. A cor é pesada pela transparência,
  para um pixel transparente não escurecer os vizinhos. A figura inteira sem zoom
  continua com o filtro que mantém o texto nítido.
- **Nos gráficos do terminal** só a parte que aparece é enviada, de novo a cada
  deslocamento ou mudança de escala. O recorte do próprio protocolo, cogitado no plano,
  não foi usado: pediria mandar a imagem inteira ao terminal.
- **O rodapé** mostra as teclas da figura e, com zoom, a porcentagem.
- **No Autoview** não há zoom: as teclas dele são outras.
