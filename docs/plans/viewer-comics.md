# Quadrinhos no viewer: CBZ, CB7, CBT e CBR

Pedido do autor em 2026-12-08, depois das imagens no viewer. Aprovado no mesmo dia,
com a regra do CBR abaixo. O autor lê quadrinhos: o viewer é para ler revistas
inteiras, não só para folhear.

**Revisado em 2026-12-11 contra o código da `main` (91a4410), antes da implementação,
e aprovado pelo autor no mesmo dia**, com as cinco escolhas de
[Decidido pelo autor](#decidido-pelo-autor). O que a revisão mudou está em
[O que a revisão mudou](#o-que-a-revisão-mudou).

## Por quê

Agora que o viewer desenha imagens (Kitty e Ghostty, meios blocos no resto), uma revista
em quadrinhos é só um arquivo compactado de imagens em ordem. O Xylem já lê ZIP, 7z e TAR
em Rust (`src/archive.rs`) e já mostra PNG, JPEG, GIF, WebP e BMP com zoom
(`src/viewer/image.rs`).

## Formatos

A extensão diz que o arquivo é um quadrinho; **o que ele é por dentro vem sempre dos
primeiros bytes**, nas quatro extensões (a regra que o autor deu para o CBR vale para
todas: um `.cbz` que é um RAR renomeado existe tanto quanto um `.cbr` que é um ZIP).

| Extensão | O que costuma ser |
|---|---|
| `.cbz` | ZIP |
| `.cb7` | 7z |
| `.cbt` | TAR |
| `.cbr` | RAR, ou um ZIP/7z renomeado |

| Primeiros bytes | Lido como |
|---|---|
| `PK\x03\x04` (ou `PK\x05\x06`, um ZIP vazio) | ZIP |
| `7z\xBC\xAF\x27\x1C` | 7z |
| `ustar` na posição 257 | TAR |
| `Rar!\x1A\x07\x00` ou `Rar!\x1A\x07\x01\x00` | RAR: pelo programa externo (abaixo) |
| outra coisa | não é um quadrinho: o viewer mostra o arquivo como mostraria sem a extensão |

**RAR de verdade:** lido por um programa externo, num processo separado (decidido pelo
autor em 2026-12-11, depois de ver que a maioria dos seus `.cbz` é RAR por dentro). Não
há descompressor de RAR em Rust puro maduro, e a `unrar` é C++: ligada ao Xylem, ela
quebraria a regra que tira o C dos leitores de arquivos hostis. Num processo à parte, o
código C++ lê o arquivo hostil fora do Xylem, e a imagem continua decodificada em Rust.

- **O programa** é uma opção, como o editor: `rar_reader` em `[options]`, com uma linha
  em "Reading (ebooks)" no F12, **padrão em branco**. **Em branco, nenhum programa
  roda** e o RAR não é lido (o autor não quer forçar o uso de programa externo; nada é
  procurado no `PATH`). Informado, o Xylem usa o programa dado, que precisa entender os
  comandos do 7-Zip (`l -slt` e `e -so`). O 7-Zip lê RAR4 e RAR5 só com o codec de RAR,
  que no Debian e no Ubuntu vem no pacote `7zip-rar`; sem ele, a página diz isso.
- **Sem programa:** o viewer diz que é um RAR e que o programa que o lê (o `7z`) se
  informa no F12, e mostra os bytes.
- **Limites:** a saída da listagem e a de cada página são lidas até um teto (a página
  até `MAX_PAGE`); cada chamada tem tempo máximo; Esc, virar a página ou fechar o
  viewer matam o processo. Sem entrada (stdin fechado) e com senha vazia (`-p`), o
  programa nunca espera o usuário. Os nomes que ele devolve são texto hostil: caminhos
  com `..` ou absolutos são ignorados, e nenhum nome é tomado como curinga (`-spd`) ou
  como lista de arquivos (nome começando com `@` não é página).
- **RAR sólido:** cada página descomprime as anteriores, como no 7z sólido; a mesma
  solução da etapa 3 (passada em sequência, páginas guardadas) vale aqui depois.
- **A documentação diz** (pedido do autor) que é bem mais lento que os leitores do
  próprio Xylem, e que só foi posto porque o autor gosta muito de quadrinhos.

**No código:** hoje `archive::Reader::open` escolhe o tipo só pelo nome
(`Kind::detect`, que não conhece `.cbz`). É preciso uma abertura com o tipo já decidido
(`Reader::open_as(path, kind)` ou equivalente) e, no módulo dos quadrinhos, a função
que lê os primeiros bytes. `Kind::detect` não muda: `O` na janela de arquivos continua
sem entrar num quadrinho como pasta (ver Não objetivos).

**O que fica de fora do contêiner:**

- **TAR comprimido** (`.cbt` com bytes de gzip, xz, bzip2 ou zstd): não é lido como
  quadrinho ("A compressed TAR is not read as a comic"). É raríssimo e só traz o
  problema da leitura em sequência.
- **ZIP com senha:** "This comic is encrypted", sem pedir senha.
- **ZIP com página em método que não é *stored* nem *deflate*** (o `zip` é compilado só
  com `deflate`): a página diz o erro; as outras são lidas.

## As páginas

- **Quais entradas são páginas:** as que são arquivo e têm extensão de imagem lida
  (`jpg`, `jpeg`, `png`, `gif`, `webp`, `bmp`, sem diferença de maiúsculas). A extensão
  só serve para contar e ordenar; **na hora de mostrar, valem os primeiros bytes**
  (`image::detect`): um `.jpg` que é PNG é lido como PNG, e uma página que não é imagem
  mostra "Page 7 is not an image that can be shown" e continua contando como página.
  Decidir pelos bytes já na listagem obrigaria a descomprimir o arquivo inteiro num 7z
  sólido ou num TAR só para abrir a capa.
- **O que é ignorado:** qualquer caminho com um componente começando por `.` ou igual a
  `__MACOSX`; `Thumbs.db` e `desktop.ini`; arquivos compactados dentro do quadrinho.
  Imagens em formato não lido (AVIF, JPEG XL, TIFF) não são páginas: a página de
  informação diz quantas ficaram de fora e de que tipo.
- **Ordem natural**, que não existe ainda no código e precisa ser escrita:
  - o caminho é comparado componente a componente (pastas incluídas);
  - sem diferença de maiúsculas;
  - cada sequência de dígitos vale como número (`page2` antes de `page10`), comparada
    **sem converter para inteiro**: tirados os zeros à esquerda, a mais longa é a maior
    e, no mesmo comprimento, a ordem dos dígitos. Um nome hostil com dez mil dígitos não
    pode estourar nem custar mais que uma comparação de texto;
  - empate: a ordem dos bytes do caminho, para a ordem ser total e sempre a mesma.
- **Um quadrinho sem páginas** diz "No pages in this comic" e mostra os bytes.
- **GIF e WebP animados:** o primeiro quadro, como numa imagem solta.

## Como se lê

- **`V` numa revista abre a primeira página** ocupando a tela, com a imagem do jeito que
  `V` já mostra uma imagem (`+` `-` `0` `1`, setas movendo).
- **Páginas:** Space e PgDn vão para a seguinte, PgUp e Backspace para a anterior, Home
  e End para a primeira e a última. `g` pede o número da página, como nos livros. O
  rodapé mostra `page 3 of 24` (a interface é em inglês).
- **Largura da tela (`W`):** a página ocupa a largura inteira e rola na vertical. É o
  modo de leitura de verdade: uma página inteira na altura de um terminal tem letras
  pequenas demais nos gráficos e ilegíveis nos meios blocos. `W` de novo, ou `0`, volta
  à página inteira. (`W` hoje alterna a quebra de linha, que não significa nada numa
  imagem.)
- **Com zoom ou na largura da tela:** Space e PgDn descem 90% do que aparece (o que
  PgDn já faz hoje numa imagem com zoom, em `picture_key`) e, **no fim da página,
  passam para a seguinte**; PgUp e Backspace sobem e, no topo, voltam à anterior, que
  abre no fim. As setas movem a imagem, como hoje.
- **O zoom fica ao virar a página** (a escala ou a largura da tela); a página nova abre
  no topo, centrada na horizontal.
- **Entre arquivos marcados:** hoje, numa imagem, Space vai ao próximo arquivo marcado
  (`src/app/view.rs`, `viewer_action`). Num quadrinho Space vira a página, e só na
  última página vai ao próximo arquivo marcado. Home e End com Alt continuam sendo o
  primeiro e o último marcado.
- **Página de informação (`I`):** o contêiner, o número de páginas, o que ficou de
  fora, o tamanho e o formato da página atual e, se houver, o que o `ComicInfo.xml` diz.
- **O Autoview mostra a capa** (a primeira página na ordem natural), em meios blocos ou
  com os gráficos, como uma imagem solta, dentro dos limites do Autoview
  (`image::AUTOVIEW`: 16 MiB e 8 milhões de pixels). Uma capa acima disso, ou funda
  demais num contêiner sem acesso direto (mais de `MAX_SKIP` antes dela), diz
  `V shows it as a comic`, como os livros grandes dizem.
- **`R` guarda a página onde a leitura parou**, como nos livros, no mesmo
  `reading.toml` (detalhes em [`R` e o `ComicInfo.xml`](#r-e-o-comicinfoxml)).
- **Duas páginas lado a lado** (decidido em 2026-12-08, em
  [viewer-spread.md](viewer-spread.md)): quando a área é mais larga que alta, a capa
  sozinha à direita e depois os pares do impresso, **pares à esquerda e ímpares à
  direita** (2-3, 4-5), porque nos comics um desenho muitas vezes atravessa a página par
  e a ímpar seguinte. Uma página dupla (mais larga que alta, ou `DoublePage="true"` no
  `ComicInfo.xml`) ocupa as duas metades sozinha. A página atual é um índice de página,
  não uma imagem. A opção `reader_spread` vale aqui também.
- **Leitura da direita para a esquerda (mangá):** fora da primeira versão. Se o
  `ComicInfo.xml` disser `Manga="YesAndRightToLeft"`, a página de informação avisa que a
  revista se lê da direita para a esquerda e que o Xylem ainda não inverte.

## Ler as páginas sem reler o arquivo

Hoje `Reader::extract` anda do começo do arquivo até a entrada pedida, a cada chamada,
no TAR e no 7z. Para ler uma revista isso é quadrático **também para a frente**, não só
ao voltar: a página 150 de um CBT de 400 MiB releria quase tudo a cada virada. E com um
limite de bytes (`limit != u64::MAX`) a leitura desiste depois de `MAX_SKIP` (64 MiB),
menos que uma revista comum. Cada contêiner precisa do seu acesso:

| Contêiner | Acesso a uma página |
|---|---|
| ZIP | direto, pelo índice (`by_index`), como hoje |
| TAR | direto: a posição dos dados de cada entrada é guardada na listagem (`tar::Entry::raw_file_position`) e a leitura vai até lá com `seek` |
| 7z não sólido | direto, pelo bloco da entrada (`ArchiveReader::read_file`; conferir na documentação da `sevenz-rust2` 0.24 que ele não passa pelos blocos anteriores) |
| 7z sólido | em sequência: uma thread anda pelo arquivo uma vez, para a frente, e entrega as páginas na ordem em que estão nele |

- **Limite por página separado do limite de pulo.** O tamanho que a entrada declara é
  conferido antes de ler (acima de 64 MiB a página é recusada), e a leitura é cortada
  nesse teto de qualquer jeito, porque o tamanho declarado mente (`take(limite + 1)`).
  O `read_file` do 7z devolve um `Vec` inteiro: só é chamado depois da conferência.
- **Guardar as páginas já lidas, comprimidas** (os bytes do JPEG ou PNG, não os
  pixels), com teto de **256 MiB**, saindo primeiro a mais distante da página atual. No
  7z sólido isso faz voltar algumas páginas ser imediato; voltar além do que está
  guardado recomeça a passada do início, com a nota `Reading the comic again from its
  start` e Esc cancelando. Isto fecha o "a decidir medindo" da versão anterior do
  plano: a medida que falta é só o teto.
- **O arquivo não tem limite de tamanho total:** as páginas são lidas uma a uma.
  O número de entradas segue `MAX_ENTRIES` e `MAX_PATH_BYTES`, e a listagem roda em
  outra thread (`archive::Listing`), cancelada ao sair.

## Decodificar e desenhar

- **Uma imagem é decodificada por vez no programa inteiro** (`image::DECODING`), e uma
  decodificação começada não pode ser interrompida. Virar dez páginas depressa não pode
  enfileirar dez decodificações: **só a última página pedida é decodificada**; as que
  foram ultrapassadas têm o `stop` marcado antes de começar (`image::read` já devolve
  `None` nesse caso).
- **A página seguinte é decodificada em segundo plano** depois que a atual aparece; a
  tela nunca espera a descompressão. Ficam em memória no máximo três imagens
  decodificadas: a atual, a seguinte e a anterior. Com os gráficos do terminal cada uma
  pode ter até 64 MiB (`KEEP_GRAPHICS`), então o teto é 192 MiB, além dos 256 MiB das
  páginas comprimidas.
- **O zoom que pede a imagem inteira** (`want_whole_image`) relê a página dos bytes
  comprimidos guardados, não do arquivo.
- **Nos gráficos do terminal, a página anterior é apagada do terminal ao virar**
  (`graphics::forget`), para a memória do terminal não crescer com a revista.
- **Por ssh sem compressão** (Ghostty antes da 1.4.0) cada virada manda alguns MiB em
  base64. Medir numa página comum e anotar aqui; se pesar, o manual diz.

## Zoom no quadro

Registrado em 2026-12-11, a pedido do autor. As letras ficam pequenas na página
inteira, e os leitores de quadrinhos ampliam um quadro de cada vez. Sem uma ferramenta
de visão com IA, quem escolhe o quadro é o leitor, com o mouse (etapa 7). Depois, os
quadros podem ser achados pelas calhas, sem IA (etapa 8).

Partiu de um prompt achado pelo autor, escrito para um leitor gráfico. Do prompt ficam:
o retângulo arrastado, a posição relativa à página (de 0 a 1, para a janela poder
mudar de tamanho), o arraste em qualquer direção, o corte no que sai da página, o
tamanho mínimo, o clique simples voltando à página inteira e a lista de testes. O resto
não se aplica a um programa de terminal, como diz cada item abaixo.

### Etapa 7: o quadro escolhido com o mouse

- **O arraste com o botão esquerdo sobre a página** marca um retângulo. O terminal dá
  o mouse em células, não em pixels: um arraste é ter passado de pelo menos uma célula
  (o limite de 12 px do prompt). A página ocupa umas 80 x 50 células, o que basta para
  escolher um quadro. O mouse já é tratado em `src/app/mouse.rs`, com o arraste do
  botão esquerdo.
- **Durante o arraste, a borda do retângulo** é desenhada com caracteres nas células
  do contorno. Nada semitransparente: o terminal não sobrepõe nada a uma imagem, e a
  borda cobre só a linha dela.
- **Ao soltar, o quadro é ampliado direto, sem animação.** Cada passo de uma animação
  mandaria a imagem inteira de novo ao terminal (vários MB por quadro, no protocolo
  Kitty), lento e pesado.
- **O retângulo vira escala e centro do `image::View`**, que já é a câmera do viewer
  (escala, centro e largura): uma função pura em `src/viewer/image.rs` faz a conversão,
  da célula à posição na página, descontando as faixas vazias em volta dela. A
  escala é a que faz o retângulo caber inteiro no quadro, sem distorcer, centrado no
  eixo que sobra. Nenhum módulo de câmera à parte.
- **Para voltar à página inteira:** um clique simples ou `0`. O Esc continua fechando
  o viewer.
- **Na troca de página**, o zoom do quadro escolhido volta à página inteira: ele só
  vale para aquele quadro. O zoom de `+` e `-` e a largura (`W`) continuam de uma
  página para a outra, como já decidido.
- **Com gráficos e em meios blocos.**
- **Os comentários do código ficam em inglês**, como no resto do Xylem (o prompt
  pedia português).
- **Testes:** da célula à posição na página com faixas vazias em volta; arraste de
  baixo para cima e da direita para a esquerda; arraste que sai da página; clique
  simples contra arraste; o retângulo inteiro no quadro, sem distorção; a troca de
  página voltando à página inteira.

### Etapa 8: de quadro em quadro

- **Os quadros achados pelas calhas**, as faixas de cor uniforme entre os quadros
  (brancas ou pretas, na maioria dos quadrinhos ocidentais). O corte XY procura
  faixas horizontais e verticais dessa cor que atravessam a página e a divide nelas,
  de novo em cada parte. Algumas centenas de linhas de Rust sobre a imagem já
  decodificada, sem dependência nova.
- **Uma tecla vai ao quadro seguinte e ao anterior**, na ordem de leitura (de cima
  para baixo, da esquerda para a direita); depois do último quadro, a página vira.
- **Falha** em quadros sem borda, em arte que vaza o quadro e em alguns mangás. Aí a
  seleção com o mouse (etapa 7) é o recurso.
- **Fica para decidir na etapa:** a tecla, a ordem da direita para a esquerda dos
  mangás, o que fazer numa página em que nada foi achado, e como a imagem hostil não
  faz o corte demorar (um teto de profundidade e de quadros por página).

## Duas páginas lado a lado (etapa 6)

Plano escrito em 2026-12-12, a pedido do autor, depois de ver um leitor de quadrinhos
mostrar a revista aberta. As regras dos pares são as de [viewer-spread.md](viewer-spread.md);
aqui fica como o leitor de quadrinhos as cumpre. Os livros (EPUB e FB2) ficam para
uma etapa própria: a opção nasce agora, mas só os quadrinhos a seguem.

### O par é uma imagem só

O viewer hoje desenha uma `image::Picture` por vez, e tudo o que veio depois se apoia
nela: o zoom (`image::View`), a largura da tela (`W`), o retângulo do mouse
(`framing`), os quadros achados (`Picture::parts`), o Kitty, que guarda uma imagem
mostrada (`memory.shown`), e os meios blocos.

- **As duas páginas de um par são juntadas numa imagem nova**, lado a lado, na mesma
  altura: a mais alta é reduzida à altura da outra, cada uma com a sua proporção, sem
  espaço entre elas, como no impresso. O par vai ao viewer como se fosse uma página,
  e o zoom, `W`, o mouse, o Kitty e os meios blocos funcionam sem mudar nada.
- **Os quadros do par** são os da página da esquerda e depois os da direita, com as
  posições levadas para a imagem juntada. Assim `]` e `[` percorrem a página da
  esquerda, depois a da direita, depois o par seguinte.
- **A imagem juntada tem um teto** de [`WHOLE_PIXELS`](#a-página-já-do-tamanho-da-tela-2026-12-11)
  (24 milhões de pixels). Acima dele, as duas são reduzidas na mesma proporção. Duas
  páginas de 2000 x 3000 cabem inteiras (12 milhões); duas de 3840 x 5373 ficam com
  uns 76% de cada lado, ainda mais que uma tela 4K.
- **Juntar é feito numa thread**, como a decodificação, e o resultado já sai do tamanho
  da tela (`Picture::prepare`). As páginas continuam lidas e guardadas uma a uma; só o
  par na tela existe juntado.
- **Ampliar um par** (`+`, `]`, um retângulo do mouse) pede as duas páginas inteiras
  e junta de novo, como hoje `want_whole_image` pede a página inteira.

Contra desenhar duas imagens separadas: duas imagens no Kitty, dois `Shown`, o mouse
decidindo em qual página caiu, o zoom atravessando as duas e os meios blocos em duas
metades. Cada uma dessas partes precisaria mudar, e o zoom num desenho que atravessa
as páginas seria o mais difícil.

### Quando

- **A área do viewer em pixels é mais larga que alta** (células vezes o tamanho da
  célula; nos meios blocos, 1 × 2) e `reader_spread` é `auto`. Na janela focada (`f`)
  ou dividida, vale a área de cada momento. Uma janela que estreita volta a uma página;
  uma que alarga passa a duas, no par que contém a página da esquerda de antes.
- **`reader_spread = "auto" | "off"`** em `[options]`, com uma linha em "Reading
  (ebooks)" no F12; padrão `auto`. Por ora o F12 diz que vale para os quadrinhos.

### Os pares

- **Uma função pura** dá os pares a partir dos tamanhos conhecidos das páginas: a
  página 1 sozinha; depois, uma página mais larga que alta fica sozinha (página dupla),
  e as outras vão de duas em duas; a que sobra antes de uma página dupla ou no fim
  fica sozinha. Uma página de tamanho ainda desconhecido conta como estreita.
- **A página atual continua um índice de página** (`Comic::current`), a da esquerda do
  par, ou a única. Mudar de uma para duas páginas, ou os pares mudarem, só muda o par
  que contém essa página.
- **Os tamanhos vêm de três lugares:**
  1. **Acesso direto** (ZIP, TAR simples, 7z não sólido): uma thread lê os primeiros
     64 KiB de cada página (o `PICTURE_HEAD` dos livros, que basta para achar o SOF de
     um JPEG depois do EXIF) e usa `image::size_of`. Num CBZ de 150 páginas são
     uns 10 MB lidos, em menos de um segundo. Ela para quando o quadrinho fecha.
  2. **7z sólido**: a passada que já atravessa o arquivo anota o tamanho de cada página
     por onde passa. Antes de ela chegar, as páginas contam como estreitas.
  3. **Cada página decodificada** confirma o seu tamanho, que vale mais que o do
     cabeçalho.
  O RAR, lido pelo programa externo, fica só com o terceiro: chamar o `unrar` por
  página só para saber o tamanho custaria uma chamada por página.
- **Um tamanho que chega depois pode mudar os pares** de páginas adiante. O par na
  tela muda só se a página da esquerda dele passar a ser outra; o viewer então mostra
  o par novo, sem aviso. No acesso direto, a thread termina antes de o leitor passar
  das primeiras páginas.
- **Arquivo hostil:** um cabeçalho que mente sobre o tamanho só muda os pares, e a
  decodificação corrige. Nada é alocado pelo tamanho do cabeçalho.

### Teclas e rodapé

- **Space, PgDn e →** avançam um par; **PgUp, Backspace e ←**, um par para trás;
  **Home** e **End**, o primeiro e o último; **G** vai ao par que contém a página.
  Num par ampliado, Space e PgUp continuam descendo e subindo antes de virar.
- **O rodapé** diz `pages 4–5 of 67`, e com um quadro, `pages 4–5 of 67, panel 3 of 11`.
  O nome do arquivo da página, que hoje o rodapé mostra, fica o da esquerda.
- **Leitura adiante**: `AHEAD` passa a cobrir o par seguinte inteiro, e o par anterior
  fica guardado (`near` aceita duas páginas atrás).

### Decidido pelo autor

- **A página sozinha** (a capa, a página dupla, a última par) **fica centrada**, como
  hoje, e não na metade dela (decidido em 2026-12-12). Muda o que
  [viewer-spread.md](viewer-spread.md) dizia, "a capa sozinha à direita": assim a capa
  fica maior e não sobra meia tela preta. Uma página sozinha não é juntada a nada; vai
  à tela como vai hoje.

### Fica de fora

- `DoublePage="true"` do `ComicInfo.xml`, que entra com a etapa 5.
- A leitura da direita para a esquerda (mangá), em que os pares se invertem.
- Os livros (EPUB e FB2).

### Testes

- **Os pares**, numa função pura: a capa sozinha; 2-3, 4-5; uma página dupla sozinha e
  a seguinte abrindo um par; a última par sozinha; tamanhos desconhecidos; um proptest
  em que toda página está em exatamente um par, em ordem, e nenhum par tem uma página
  dupla junto de outra.
- **A imagem juntada**: alturas diferentes reduzidas à menor, o teto de pixels, os
  quadros das duas páginas na ordem e nas posições certas.
- **Os tamanhos**: lidos dos cabeçalhos num CBZ e num CBT; anotados pela passada do 7z
  sólido; um cabeçalho mentiroso corrigido pela decodificação.
- **O viewer**: uma área larga mostra pares e uma estreita, uma página; redimensionar
  mantém a página da esquerda; Space, PgUp, Home, End e G de par em par; `]` passando
  da página da esquerda para a da direita; `reader_spread = "off"`.
- **Medir**, numa revista real em release: o tempo de juntar um par e o de virar um
  par já guardado.

### Etapas da implementação

1. A função dos pares e os testes dela.
2. Os tamanhos: a thread do acesso direto, a anotação da passada sólida e a das páginas
   decodificadas.
3. A imagem juntada, com os quadros, numa thread.
4. O viewer: o par na tela, as teclas, o rodapé, a leitura adiante e a mudança de
   tamanho da área.
5. A opção `reader_spread` e a linha no F12.
6. Os manuais e as medições aqui.

## Mangá: da direita para a esquerda

Plano escrito em 2026-12-12, a pedido do autor, depois do leitor completo (etapas 1 a
9). Um mangá se lê da direita para a esquerda: as páginas viram para a esquerda, a
página de número menor fica à direita no par, e os quadros de uma linha se leem da
direita para a esquerda. Hoje o relatório (`I`) só avisa que o Xylem não faz isso.

### Quando

- **Pelo `ComicInfo.xml`:** `Manga="YesAndRightToLeft"` liga a leitura da direita para
  a esquerda ao abrir. `Yes` sozinho (mangá, sem dizer o sentido) e `No` não mudam nada.
- **Por uma tecla, `M`**, para os mangás sem `ComicInfo.xml` (a maioria dos que
  circulam): liga e desliga nesta revista. A nota diz `Right to left (M: left to
  right)`. `M` está livre no viewer de imagem; no modo tabela continua sendo o que é.
- **Guardado só com `R`:** numa revista lembrada, o sentido escolhido com `M` vai para
  o `reading.toml`, com a página (um campo novo do `Record`, `rtl`, só escrito quando
  difere do que o `ComicInfo.xml` diz). Numa revista não lembrada, vale até fechar.
  Nada se guarda de uma revista só por ela ter sido aberta.

### O que muda

- **Os pares:** os mesmos (a capa sozinha, depois 2-3, 4-5), com a página de número
  menor à direita. A imagem juntada recebe as páginas na ordem inversa; a lombada
  (`Picture::spine`) continua dizendo onde acaba a da esquerda.
- **Os quadros:** de cima para baixo, e em cada linha da direita para a esquerda. O
  corte XY (`panels::find`) inverte a ordem das partes quando corta em colunas. Os
  quadros são achados na thread de leitura, antes de se saber o sentido (o `M` pode vir
  depois, e o `ComicInfo.xml` chega depois da primeira página): a thread acha as duas
  ordens de uma vez (o corte é o mesmo; só a ordem das colunas muda, então a segunda
  ordem sai da mesma árvore, sem varrer a imagem de novo) e a `Picture` guarda as duas.
- **No par:** os quadros da página da direita (a primeira) e depois os da esquerda; a
  página do par sem quadros achados continua valendo um quadro.
- **A grade (`2` `4` `6` `8`):** linha por linha, da direita para a esquerda; no par, a
  página da direita primeiro.
- **As teclas:** `]` e `[`, Espaço e PgUp seguem a ordem de leitura, sem mudar de
  sentido. **As setas se invertem:** ← vai para a página seguinte e → para a anterior,
  como nos leitores de mangá, porque a página vira para a esquerda. Home e End, `g`, `W`,
  o zoom e o mouse não mudam.
- **O rodapé** acrescenta `right to left`: `pages 4–5 of 24 · right to left`.
- **O relatório** diz o sentido e de onde veio (`ComicInfo.xml`, ou `M`), no lugar do
  aviso de hoje.
- **O Autoview** não muda: mostra a capa.

### Decidido pelo autor

Aprovado em 2026-12-12, as três como recomendadas: a tecla `M` (sem opção no F12), as
setas invertidas da direita para a esquerda, e o sentido guardado só com `R`.

1. **A tecla `M`.** Recomendo `M` (de mangá, e livre). Outra opção seria uma opção no
   F12 "ler quadrinhos da direita para a esquerda", para quem só lê mangá; não
   recomendo como padrão, porque mistura revistas, mas pode vir junto se quiser.
2. **As setas invertidas** no sentido da direita para a esquerda. Recomendo inverter,
   como os leitores de mangá; a alternativa é ← sempre voltar.
3. **Guardar o sentido só com `R`.** Recomendo, pela mesma regra de privacidade do
   resto do `reading.toml`.

### Fica de fora

- A leitura vertical, de cima para baixo sem páginas (webtoons): é outro formato de
  leitura, com páginas muito altas; o `W` já dá algo parecido.
- Detectar mangá pelo desenho ou pelo nome do arquivo.

### Testes

- O corte XY nas duas ordens: uma página de 2 x 2 quadros dá 1, 2, 3, 4 e, da direita
  para a esquerda, 2, 1, 4, 3; uma grade de 3 x 2 também; o proptest de que as duas
  ordens têm os mesmos quadros.
- O `ComicInfo.xml` com `YesAndRightToLeft` liga o sentido; `Yes` e `No` não.
- O par invertido: a página de número menor à direita, os quadros da direita primeiro,
  a lombada certa.
- As teclas: `M` liga e desliga, `]` segue a ordem nova, ← vai adiante e → volta.
- `R` guarda o sentido escolhido com `M` e o devolve ao abrir de novo; sem `R`, nada.

### Etapas da implementação

1. As duas ordens dos quadros em `panels.rs` e na `Picture`, com os testes.
2. O sentido no viewer: `M`, o `ComicInfo.xml`, o par invertido, a grade, as setas, o
   rodapé e o relatório.
3. O sentido guardado com `R`.
4. Os manuais nas seis línguas, o GIF se valer a pena, e as medições aqui.

## `R` e o `ComicInfo.xml`

- **Identidade:** um quadrinho não diz quem é de forma confiável. Vale o hash dos
  primeiros `MAX_BOOK_HASH` bytes do arquivo mais o tamanho, o caminho que
  `reading::identity` já tem para o livro sem identificador.
- **O lugar:** `Record.chapter = 0` e `Record.line` = o índice da página (a partir de
  0), nunca o do par. `farthest` é a página mais adiantada sobre o total; `finished`
  quando a última página aparece.
- **O tempo de leitura** (`reading_stats`): só os segundos e as sessões. Não há
  palavras, então não há velocidade nem tempo restante na primeira versão.
- **O título** (`reading_titles`): `Series` com `Number`, ou `Title`, do
  `ComicInfo.xml`; sem ele, nada (nunca o nome do arquivo).
- **`ComicInfo.xml`:** procurado na raiz, sem diferença de maiúsculas. É XML hostil e
  segue as regras dos livros: lido até 1 MiB, nenhum DTD lido ou buscado, entidades
  próprias recusadas. Só os campos conhecidos são lidos (`Title`, `Series`, `Number`,
  `Volume`, `Year`, `Writer`, `Penciller`, `Publisher`, `PageCount`, `Manga`,
  `Pages/Page`), cada um cortado num tamanho fixo.
- **`DoublePage`:** os índices de `Pages/Page@Image` seguem a ordem de quem escreveu o
  arquivo, que pode não ser a ordem natural daqui. Só valem se o número de `Page` for
  igual ao número de páginas encontradas; senão são ignorados e vale só "mais larga
  que alta".

## Arquivo hostil

- Limites de `archive.rs`: número de entradas, tamanho dos caminhos; `..` e caminhos
  absolutos nunca saem do arquivo (aqui nada é extraído para o disco: as páginas vão
  para a memória).
- Cada página passa pelos limites de imagem que já existem (`image::VIEW`: tamanho
  declarado, pixels, memória do decodificador) e pelo `panic_guard`.
- **Todo texto que vem do arquivo e chega à tela** (campos do `ComicInfo.xml`, nomes de
  entradas na página de informação, mensagens de erro que citam o arquivo) passa pelo
  filtro que tira caracteres de controle, como `image::plain` faz com os erros do
  decodificador: um nome de entrada com sequências de escape não pode comandar o
  terminal.
- A ordem natural não aloca nem converte números (acima).
- Nada espera na thread da tela: listagem, leitura da página e decodificação são de
  outras threads, e Esc sai a qualquer momento.

## O que seria um fracasso

- Virar a página ficar mais lento a cada página, em qualquer contêiner.
- A memória crescer com o tamanho da revista, no Xylem ou no terminal.
- Uma página fora de ordem (`page10` antes de `page2`), ou uma ordem que muda de uma
  abertura para outra.
- Um arquivo hostil travando a tela, passando dos tetos ou fazendo o Xylem cair.
- Um teste que passe só com ZIP: as regras de páginas, ordem e teclas têm de valer nos
  três contêineres.

## Não objetivos

- RAR lido dentro do Xylem (só pelo programa externo).
- PDF de quadrinhos. Quando este plano foi escrito, isso pedia uma biblioteca em C.
  Desde 2026-12-12 o `hayro` desenha PDF em Rust puro: ver
  [viewer-pdf.md](viewer-pdf.md).
- Editar, converter ou reempacotar.
- TAR comprimido, ZIP com senha.
- **Um quadrinho dentro de outro arquivo compactado ou numa máquina remota:** o leitor
  precisa do arquivo no disco. O viewer diz "A comic inside an archive or on a remote
  machine: copy it here first" e mostra os bytes.
- **Entrar num quadrinho como pasta** (`O`): `Kind::detect` não passa a conhecer as
  extensões; `O` continua abrindo o quadrinho em outro programa.
- AVIF, JPEG XL e TIFF (os decodificadores não estão compilados).

## Decidido pelo autor

Aprovado em 2026-12-11, as cinco como recomendadas.

1. **A tecla da largura da tela é `W`.**
2. **Space no fim de uma página com zoom vira a página**, como os leitores de
   quadrinhos fazem.
3. **Space na última página, entre arquivos marcados, vai ao próximo arquivo.**
4. **TAR comprimido fica de fora.** A versão anterior do plano citava um `.cbt.gz`;
   lê-lo custaria o mesmo caminho em sequência do 7z sólido.
5. **Os tetos:** 64 MiB por página comprimida e 256 MiB de páginas guardadas. São
   estimativas, não medidas: quem implementar mede numa revista comum e anota aqui.

## Fica com quem implementar

- Onde o código mora. `src/viewer.rs` já tem 11.753 linhas: o leitor de quadrinhos
  (contêiner pelos bytes, lista e ordem das páginas, a thread de leitura, o que fica
  guardado, o `ComicInfo.xml`) vai num módulo próprio, `src/viewer/comic.rs`, e o
  viewer só guarda o estado e encaminha as teclas, reaproveitando `ViewMode::Image`,
  `picture_key` e o desenho que já existem.
- Onde o quadrinho é reconhecido ao abrir. Um arquivo grande hoje vira texto em janela
  (`Viewer::open`, perto de `!epub::is_epub(&path)`): o quadrinho precisa ser decidido
  antes disso, e o viewer não deve ler o arquivo inteiro para a memória.
- Como a passada em sequência do 7z sólido espera o próximo pedido (o `for_each_entries`
  é um callback: a thread pode ficar parada dentro dele).
- Os textos exatos das mensagens e da página de informação.

## Testes

Os arquivos de teste são montados no próprio teste (`zip`, `tar` e a `sevenz-rust2`
com `compress`, que já é dependência de desenvolvimento), nunca guardados no
repositório.

- A ordem natural: os casos do texto, mais um `proptest` de que a ordem é total
  (antissimétrica e transitiva) para nomes quaisquer.
- O contêiner pelos bytes, nas quatro extensões trocadas entre si, e a mensagem do RAR.
- As mesmas páginas, na mesma ordem, em ZIP, TAR, 7z não sólido e 7z sólido.
- Ler a página N não relê as anteriores (contando os bytes lidos, como `Watch` já
  conta), em cada contêiner com acesso direto; no sólido, ir para a frente lê cada
  byte uma vez.
- Hostis: tamanho declarado menor que o real, página acima do teto, página que não é
  imagem, imagem cortada, um milhão de entradas, nomes com escape e com `..`,
  `ComicInfo.xml` com DTD e com entidades próprias, arquivo truncado no meio.
- As teclas: páginas, zoom que fica, Space no fim da página, o rodapé.
- Virar depressa decodifica só a última página pedida.

## Etapas

Cada etapa é um PR que passa em `cargo fmt --check`, `cargo clippy --all-targets -- -D
warnings` e `cargo test`.

1. **CBZ em `V`:** o contêiner pelos bytes (com a mensagem do RAR, nas quatro
   extensões), as páginas e a ordem natural, as teclas, o rodapé, a página seguinte em
   segundo plano, o apagar no terminal.
2. **A largura da tela** e Space rolando e virando a página.
3. **CB7 e CBT:** o acesso direto no TAR e no 7z não sólido, a passada em sequência e
   as páginas guardadas no 7z sólido.
4. **A capa no Autoview.**
5. **`R`, a página de informação e o `ComicInfo.xml`.**
6. **Duas páginas lado a lado** ([viewer-spread.md](viewer-spread.md)). Saber qual é o
   par de uma página exige saber quais das anteriores são duplas, isto é, o tamanho de
   todas elas (`image::size_of` nos primeiros bytes de cada uma): barato com acesso
   direto, uma passada inteira no 7z sólido. Plano em
   [Duas páginas lado a lado](#duas-páginas-lado-a-lado-etapa-6).
7. **O zoom no quadro escolhido com o mouse** (ver "Zoom no quadro").
8. **De quadro em quadro**, com os quadros achados pelas calhas (ver "Zoom no
   quadro"). A seleção com o mouse continua para quando a detecção errar.
9. **O manual** em inglês e as traduções, por último. O manual hoje diz que quadrinhos
   não são lidos (`docs/manual/viewer.md` e as cinco traduções, na seção dos livros):
   essa frase muda. Conferir também o README, o site e o comentário de `reading.toml`
   em `src/config.rs`, que falam só de livros.

## O que a revisão mudou

- **O contêiner vem dos bytes nas quatro extensões**, não só no CBR; e `Reader::open`
  hoje só abre pelo nome, o que o plano não dizia.
- **Páginas pela extensão na listagem e pelos bytes na hora de mostrar**: "pelos
  primeiros bytes" na listagem obrigaria a descomprimir tudo no 7z sólido e no TAR.
- **A leitura quadrática vale para a frente também**, e `MAX_SKIP` (64 MiB) impediria
  ler uma revista comum: entrou a seção do acesso por contêiner e as páginas guardadas.
- **A ordem natural foi definida** (não existe no código) com a regra dos dígitos sem
  conversão.
- **Entraram a largura da tela, o zoom que fica e Space no fim da página**: sem isso o
  viewer folheia mas não lê.
- **Conflitos de teclas resolvidos:** Space entre arquivos marcados, PgUp e PgDn com
  zoom (que já movem a imagem hoje).
- **Uma decodificação por vez:** só a última página pedida, e os tetos de memória.
- **`R` detalhado:** a identidade pelo hash, o que vai em `chapter` e `line`, sem
  palavras nem velocidade.
- **`ComicInfo.xml` como XML hostil**, e o texto do arquivo filtrado antes da tela.
- **Não objetivos novos:** TAR comprimido, senha, quadrinho dentro de arquivo ou
  remoto, `O` como pasta, AVIF e JPEG XL.
- **Rodapé em inglês** (`page 3 of 24`), como o resto da interface.
- **Etapas:** CBZ primeiro e sozinho; CB7 e CBT numa etapa própria, que é onde está o
  trabalho de leitura.

## Implementação

### Etapa 1 (2026-12-11, branch `comics-cbz`)

- **Módulo:** `src/viewer/comic.rs`. `container` lê os primeiros 512 bytes; `pages`
  filtra e ordena as entradas (chave de ordem natural por pasta, com os números como
  texto sem os zeros à esquerda e o desempate pelos bytes); `Comic` guarda a listagem
  (`archive::Listing::start_as`), a thread que lê as páginas de um `archive::Reader`
  aberto uma vez (`Reader::open_as`, novo), a página sendo lida, a seguinte lida
  adiante e as vizinhas já decodificadas.
- **Viewer:** `Viewer::open` chama `start_comic` só com `V` (`c_parsers` e `tables`),
  com o arquivo no disco e sem compressão. ZIP abre as páginas; 7z e TAR dizem que
  ainda não são lidos (etapa 3); TAR comprimido e RAR dizem por quê; o resto abre como
  sem a extensão. Um `.cbz` vindo de um arquivo compactado ou de outra máquina
  (`from_file`) diz para copiá-lo antes.
- **Teclas:** Space e PgDn, PgUp e Backspace, Home e End, `g` (`GOTO page`), e as
  setas ← → quando a página aparece inteira (não estavam no plano: com zoom elas movem
  a imagem, como antes). Space e PgDn descem a página ampliada e só no fim a viram (o
  item 2 da decisão do autor já entrou aqui); a página anterior abre no fim. Space
  depois da última página devolve `Action::NextFile`, que o app troca pelo próximo
  arquivo marcado.
- **Tela:** o rodapé diz `page 3 of 24`, o título mostra o nome da página (filtrado),
  e a linha de teclas troca para as do quadrinho.
- **Imagens fora do formato** (AVIF, JPEG XL, TIFF, HEIC): a nota diz quantas ficaram
  de fora ao abrir, até a página de informação da etapa 5.
- **Falta:** a largura da tela (`W`, etapa 2); CB7 e CBT (etapa 3); o Autoview (etapa
  4); `R`, `I` e o `ComicInfo.xml` (etapa 5); conferir no terminal do autor, com
  gráficos e em meios blocos, uma revista de verdade.

### Etapa 2 (2026-12-11): a largura da tela

- `image::View` ganhou `width`: sem `scale`, a escala sai da largura do quadro a cada
  desenho (`layout`), então acompanha a janela quando ela muda. `View::enlarged` diz se
  a figura não está inteira; as setas, PgUp e PgDn e os meios blocos passaram a usá-lo.
- `W` num quadrinho liga a largura (a página abre no topo e pede a imagem inteira, se a
  guardada for menor) e, de novo, volta à página inteira. `+`, `-` e `1` partem da
  escala que aparece e saem da largura; `0` volta à página inteira. A largura fica de
  uma página para a outra, como o zoom.
- O rodapé diz `width 400%`; a linha de teclas ganhou `W width`.
- Space descendo e virando no fim já tinha entrado na etapa 1.

### Etapa 7 (2026-12-11): o quadro escolhido com o mouse

- `image::picture_point` leva um ponto do quadro, em pixels, a um ponto da página (de
  0 a 1), descontando as faixas vazias e cortando o que sai dela; `image::framing` faz
  do retângulo, em qualquer direção, a escala que o mostra inteiro e o centro, com
  `MIN_PICK` (1% do lado) de tamanho mínimo e a página inteira quando ele não amplia.
- O desenho guarda onde pôs a figura (`PicturePlace`: o quadro de células e os pixels
  da célula, os do terminal ou 1 x 2 em meios blocos). O botão esquerdo sobre a figura
  (`Spot::Scroll` do viewer) começa `Drag::Picture`; o arraste desenha a borda nas
  células; ao soltar, a parte vira a vista, sem animação. Soltar na mesma célula é um
  clique: volta à página inteira.
- `picked` faz a troca de página voltar à página inteira; `+`, `-`, `0`, `1` e `W`
  desligam `picked`, então o zoom deles fica de uma página para a outra.
- Vale para qualquer imagem do viewer, não só quadrinhos: custa o mesmo.
- **Conferido pelo autor no Ghostty (2026-12-11):** um quadro alto numa tela larga
  ampliava só 2x (a altura limita) e mostrava a largura inteira da página em volta, e
  o leitor não reconheceu o quadro escolhido. Agora a vista guarda os limites da parte
  (`View::bounds`): `layout` só mostra o que está dentro deles, com o quadro vazio em
  volta, e as setas, PgUp, PgDn e Space andam só ali dentro. `+`, `-`, `0` e `1` tiram
  os limites e partem do que aparece.
- **O Xylem fechou durante um zoom (2026-12-11):** com os limites, `layout` fazia
  `clamp(first, last - seen)`, e o arredondamento deixava `last - seen` um fio abaixo
  de `first`; o `clamp` de `f64` entra em pânico nisso, também em release. Trocado por
  `min` e `max`, e um `proptest` em `graphics` desenha qualquer vista de qualquer
  figura, com e sem limites, sem pânico.

### Etapa 3 (2026-12-12): CB7 e CBT

- **TAR simples:** `archive::Reader` indexa o TAR uma vez com `entries_with_seek` (só
  os cabeçalhos; os dados nunca são lidos) e guarda a posição dos dados de cada entrada
  (`raw_file_position`), o tamanho e o tipo. A página é lida com `seek` até lá e
  `take(tamanho)`. Vale para toda prévia de TAR simples, não só quadrinhos: o
  `MAX_SKIP` passa a valer só para o TAR comprimido.
- **7z não sólido:** `ArchiveReader::read_file`, que vai direto ao bloco da entrada
  (conferido no código da `sevenz-rust2` 0.24.1: no não sólido ele faz `seek` até o
  bloco e lê só a entrada, conferindo o CRC). Só para entradas de até `DIRECT_MAX`
  (64 MiB), porque devolve um `Vec` inteiro; no sólido o `read_file` leria cada entrada
  anterior do bloco inteira para a memória, e não é usado.
- **7z sólido:** `src/viewer/comic/solid.rs`. Uma thread percorre os blocos para a
  frente (`BlockDecoder::for_each_entries`, parada dentro do callback quando precisa
  esperar) e guarda as páginas como estão no arquivo, até `KEPT` (256 MiB). Quem pede
  uma página a pega do que foi guardado, ou espera a thread chegar nela; atrás da
  thread e não guardada, a thread recomeça do bloco da página. Acima do teto saem as
  páginas mais distantes da pedida, para qualquer lado, enquanto estiverem mais
  longe que a nova; se todas estão mais perto, a thread espera o leitor seguir. Cada
  página é lida até `MAX_PAGE` + 1 bytes (acima disso fica recusada, e o pedido
  responde na hora); o resto é lido e jogado fora; a parada é olhada a cada 64 KiB.
  Um bloco danificado vira erro para quem espera, nunca espera sem fim.
- **Medido** com A Besta refeita em 7z sólido (`7z a -ms=on`, 49 MB, um bloco, 149
  páginas) e em TAR, em release: no CBT qualquer página em ~20 ms; no CB7 a página 1
  em 50 ms, um salto para a 51 em 0,4 s e para a 149 em 1 s (a passada até lá), e
  depois qualquer página já passada em ~5 ms.
- **Não fiz** a nota "Reading the comic again from its start": a volta além do guardado
  mostra o "Reading..." de sempre. Com 256 MiB guardados, isso só acontece em
  revistas maiores que o teto.
- O viewer deixou de recusar CB7 e CBT; o TAR comprimido continua recusado.

### Etapa 8 (2026-12-11): de quadro em quadro

- `src/viewer/comic/panels.rs`: o corte XY sobre a página reduzida a 600 px no lado
  maior (`Picture::small`, pelo `thumbnail` da crate `image`). O fundo é a cor de pelo
  menos um terço da borda (em degraus de 32 por canal, a média da cor que venceu);
  sem ela, nenhum quadro. Uma linha é calha com até 1% de pixels fora do fundo; uma
  calha tem pelo menos 2 px (1/300 do lado). Corta por linhas e, se não der, por
  colunas, até 12 níveis; aparas das bordas vazias; quadros com menos de 1% da página
  saem (o número da página); menos de dois quadros conta como nenhum. No máximo 64.
- Roda na thread que lê a página, junto da redução para a tela, e fica na figura
  (`Picture::parts`). Menos de 1 ms por página em release.
- `]` e `[` (o mesmo par das imagens dos livros, livre num quadrinho): o quadro aparece
  como a parte escolhida com o mouse (`image::framing`, com os limites). Depois do
  último, o primeiro da página seguinte; antes do primeiro, o último da anterior
  (`panel_wanted`, aplicado quando a página chega). Uma página sem quadros aparece
  inteira com "No panels found on this page: ] goes on, a drag picks one", e o próximo
  `]` segue. O rodapé diz `page 3 of 24, panel 2 of 5`; a linha de teclas ganhou
  `] [ panel`. `+`, `-`, `0`, `1`, `W` e o mouse saem dos quadros.
- **Conferido em 12 páginas das revistas do autor:** acertou A Besta (tiras finas, e
  um título), Alien Legion (2 a 4 quadros) e A Irmandade do Aço (7 quadros); a Cruz
  Sangrenta, com o desenho sangrando até a borda, não dá quadros (ou dá a página em
  dois blocos), e aí o mouse resolve.
- **Fica para depois:** a ordem da direita para a esquerda dos mangás (precisa de uma
  opção ou de saber que o livro é mangá, pelo `ComicInfo.xml` da etapa 5), e Space
  seguir os quadros quando eles estão em uso.

### A grade escolhida pelo leitor (2026-12-12)

Ideia do autor, para as páginas cujos quadros não são achados: `2`, `4`, `6` e `8`
dividem a página numa grade de partes iguais (2 x 1, 2 x 2, 3 x 2, 4 x 2, em linhas
por colunas), e `0` volta ao normal.

- **As partes** (`panels::grid`) vão na ordem de leitura, linha por linha e da
  esquerda para a direita, e cada uma avança `OVERLAP` (5% da página) sobre as
  vizinhas: um balão cortado numa borda aparece inteiro na parte seguinte.
- **A grade toma o lugar dos quadros achados** para `]` e `[` (`Viewer::panel_parts`)
  e fica de página em página, como o zoom, até `0`, que mostra a página inteira e
  traz os quadros achados de volta. Misturar os dois na mesma leitura confundiria a
  ordem.
- **No par**, cada página é dividida, pela lombada que a imagem juntada guarda
  (`Picture::spine`): as partes da esquerda, depois as da direita.
- **O rodapé** diz `part 2 of 4`, e a linha de teclas ganhou `2 4 6 8 grid`.
- **Testes:** as partes da grade (forma, ordem, sobreposição, dentro de uma página do
  par) e, pelo mouse, a grade numa página, mantida na seguinte, desfeita com `0`, e
  no par.

### Uma página do par sem quadros achados (2026-12-12)

Visto pelo autor em A Cruz Sangrenta: a página da esquerda de um par tinha a arte
vazando até as margens, sem calhas que a atravessassem, e `panels::find` não achou
nada nela; os quadros do par eram só os da direita, e `]` pulava a página da esquerda.
Agora, no par (`Picture::join`), uma página sem quadros achados vale um quadro, a
página inteira: `]` a mostra sozinha, ampliada, e segue para os da direita. Uma
página sozinha sem quadros continua como antes (inteira, com o aviso). Testes em
`image.rs` e `src/app/mouse.rs`.

### A página inteira antes dos quadros (2026-12-12)

Pedido do autor: ao passar de uma página para outra com `]`, ver a página inteira
antes do primeiro quadro, à escolha. A opção `comic_page_first` (**K** em "Reading
(ebooks)" no F12, padrão desligada, como era) faz cada página aparecer inteira antes
dos quadros, nos dois sentidos, como o caminho inverso exato: para a frente, o último
quadro, a página seguinte inteira, o primeiro quadro dela; para trás, o primeiro
quadro, a página inteira, o último quadro da página anterior. Teste em
`src/app/mouse.rs`.

### Mangá, da direita para a esquerda (2026-12-12)

Feito como o plano "Mangá: da direita para a esquerda", com as três decisões do autor.

- **As duas ordens dos quadros** (`panels::find_both`): cada quadro guarda o caminho do
  corte até ele (`Step`: em linhas ou em colunas, qual parte de quantas), e a ordem da
  direita para a esquerda é a mesma lista ordenada por esse caminho com os cortes em
  colunas invertidos. A imagem é varrida uma vez só. A `Picture` guarda as duas
  (`parts`, `parts_rtl`), e o par juntado monta as duas: da direita para a esquerda, a
  página da direita primeiro.
- **O sentido** (`Comic::rtl`): o que `M` escolheu (`Memory::rtl`), senão o que o
  `ComicInfo.xml` diz. `M` refaz a página na tela; o par junta as páginas trocadas, a
  lombada continua a da esquerda; a grade e as setas seguem o sentido; o rodapé diz
  `right to left`; o relatório diz o sentido e por quê.
- **Guardado com `R`:** `Record.rtl`, só quando a escolha difere do `ComicInfo.xml`
  (voltar ao que ele diz apaga o campo); `clear_stats` o mantém.
- **A linha de teclas** não ganhou `M`: não cabe nas 120 colunas. O rodapé diz `right to
  left` quando está ligado, e o manual traz a tecla.
- **Testes:** o corte nas duas ordens (linhas e colunas) e a grade invertida; o
  proptest de que as duas ordens têm os mesmos quadros; o par juntado nas duas ordens;
  pelo mouse, `M`, ← adiante, o rodapé, o primeiro quadro na página da direita e a
  partir da direita, → de volta e `m` desligando; o `ComicInfo.xml` com
  `YesAndRightToLeft` ligando o sentido; e o sentido guardado só com `R`.

### Espaço seguindo os quadros, e a linha de teclas (2026-12-12)

- **Espaço e PgDn seguem os quadros** depois de um `]` ou de uma grade, e PgUp e
  Backspace voltam, como `]` e `[` (`Viewer::by_panels`). Valem também na página
  mostrada inteira antes dos quadros (`comic_page_first`). `0`, `W` e um arraste do
  mouse voltam à leitura por páginas. No último quadro da última página, o Espaço faz o
  de sempre (o próximo arquivo marcado). Um clique que volta à página inteira agora
  tira também o `panel` do rodapé.
- **A linha de teclas** cortava em 120 colunas ("…", visto no GIF): ficou
  `Space page`, `] [ panel`, `2468 grid`, `W width`, `0 fit`, `g go to`, `I report`,
  `R remember`, `Esc close`, 98 colunas. `+` e `-` saíram da linha, como as setas, e
  continuam valendo.
- **Teste** em `src/app/mouse.rs`: Espaço, PgDn, PgUp e Backspace pelos quadros, o fim
  da revista, `0`, a página inteira antes dos quadros, e a linha de teclas inteira.
- **O GIF** foi gravado de novo, com a linha nova.

### Etapa 9 (2026-12-12): o manual

A seção de quadrinhos do manual foi reescrita inteira, nas seis línguas, como uma
vitrine do leitor: uma abertura com o que ele faz, a tabela de teclas, e as
subseções as páginas, a largura e o zoom, quadro a quadro (com o arraste do mouse e
a grade), duas páginas lado a lado, `R` e `I`, o Autoview, o que é lido e com que
rapidez (com o arquivo hostil), e o RAR. Corrigido no caminho: o Autoview não lê um
TAR comprimido como quadrinho, e o texto anterior dizia que sim. A página de
configuração liga às opções novas da página 5 do F12; o README (inglês e
português), a página inicial do site e o comentário de `reading_stats` em
`src/config.rs` passaram a falar dos quadrinhos. O site foi montado e o verificador
de links passou.

### Etapa 5 (2026-12-12): `R`, a página de informação e o `ComicInfo.xml`

- **`ComicInfo.xml`** (`src/viewer/comic/info.rs`): achado pelo nome, sem diferença de
  maiúsculas, o mais perto da raiz (não só na raiz: muitos quadrinhos têm tudo numa
  pasta). Lido pelo `package::Xml` dos livros, sem DTD e sem entidades próprias, até
  1 MiB e 2 s; só os campos conhecidos, cada um sem caracteres de controle e cortado
  em 200 caracteres; até 100 mil `Page`. Uma thread o lê logo depois da listagem
  (`Comic::read_extras`): pelo `archive::Reader` como prévia, ou pelo programa no RAR.
- **`DoublePage`** entra nos pares (`Comic::spread_of`) só quando o número de `Page` é
  igual ao de páginas achadas, como o plano pedia.
- **`R`** (`src/viewer/comic/memory.rs`): a mesma thread, depois do `ComicInfo.xml`,
  calcula a identidade pelos primeiros `MAX_BOOK_HASH` bytes e o tamanho, aos
  pedaços (`reading::identity_of_file`, o mesmo hash de `reading::identity` sem
  identificador, sem guardar o arquivo na memória). Com a identidade, um quadrinho
  lembrado volta à página guardada, se o leitor ainda está na primeira. O lugar é
  gravado ao fechar (`Drop`), como nos livros; com `reading_stats`, os segundos e as
  sessões; `finished` quando a última página aparece. O nome (série e número, ou
  título) só com `reading_titles`.
- **`I`** troca as páginas por um relatório (`Viewer::comic_report_doc`), montado com
  `DocEvents`: o texto do arquivo entra como texto, nunca como Markdown. Contêiner,
  páginas e o que ficou de fora, a página na tela com o nome e o formato, o que é
  guardado da leitura, e o que o `ComicInfo.xml` diz, com o aviso de leitura da
  direita para a esquerda, a contagem de páginas que não bate e as páginas duplas
  ignoradas. A linha de teclas ganhou `I report` e `R remember`.
- **Testes:** o `ComicInfo.xml` (campos, páginas duplas, DTD recusado, campo longo e
  com escape, raiz que não é `ComicInfo`, a entrada mais perto da raiz); no `Comic`,
  o `ComicInfo.xml` lido, as páginas duplas nos pares e a identidade igual à de
  `reading::identity`; no viewer, `R` guardando e voltando à página, o relatório com
  `I` e `R` de novo esquecendo; e o tempo lido com a opção, sem palavras.

### Etapa 4 (2026-12-12): a capa no Autoview

- **`comic::cover`** lê a capa (a primeira página na ordem natural) numa thread, de
  uma vez: abre o arquivo, lista as entradas, extrai a primeira página como uma prévia
  e a decodifica nos limites de `image::AUTOVIEW` (16 MiB, 8 milhões de pixels). Não
  usa o `Comic`: nada fica guardado, nada é lido adiante, e no 7z sólido não há
  passada.
- **O viewer** (`start_cover`) manda o resultado pelo `image_task` de uma imagem solta,
  que o Autoview já acompanha (`poll_picture`). Se a capa não puder aparecer, a tela
  volta aos bytes, com o motivo.
- **`V shows it as a comic`:** uma capa acima do limite de bytes, uma funda demais
  (mais de `MAX_SKIP` antes dela, num 7z sólido) e um RAR. **O Autoview nunca roda o
  programa do RAR**, porque ele leria o que o cursor só atravessa.
- **Dois defeitos achados nas prévias de 7z sólido**, em `archive::Reader::extract`,
  que valem para qualquer prévia, não só a capa:
  1. `ArchiveReader::new` liga o LZMA2 em uma thread por núcleo, e o decodificador
     descomprime o bloco inteiro adiantado. A capa de A Besta (49 MB, um bloco só)
     levava 1,4 s; numa thread só, 7 ms. Uma prévia agora decodifica numa thread.
  2. `ArchiveReader::for_each_entries` da sevenz-rust2 0.24 ignora o "pare" do
     callback e segue para os blocos seguintes; depois da entrada achada, cada entrada
     seguinte era lida até o fim. Agora o callback devolve "pare" de imediato.
- **Medido em release**, A Besta: a capa em 83 ms no CB7 sólido e em 72 ms no CBT,
  quase tudo a decodificação do JPEG. Em debug, o mesmo.
- **Testes:** a capa em ZIP, TAR e 7z sólido, a primeira na ordem natural; acima do
  limite de bytes; funda demais; sem páginas; capa que não é imagem; no viewer, o
  Autoview com a capa, os bytes com o motivo e o RAR sem programa.

### Etapa 6 (2026-12-12): duas páginas lado a lado

- **Os pares** em `src/viewer/comic/spread.rs`: `spreads` e `spread_of`, funções puras
  sobre "esta página é dupla?", com um proptest (toda página em exatamente um par, em
  ordem, nenhuma página dupla acompanhada). `Sizes` guarda os tamanhos por caminho, com
  um número de versão; o tamanho de uma página decodificada vale mais que o do
  cabeçalho.
- **Os tamanhos:** `Comic::read_heads`, numa thread, lê 64 KiB de cada página no ZIP, no
  TAR simples e no 7z não sólido; a passada do 7z sólido anota cada página por onde
  passa; `decode_page` anota a página decodificada (o único caminho do RAR).
- **A imagem juntada** (`Picture::join`, em `image.rs`): na mesma altura, a mais alta
  reduzida, com os quadros das duas levados para a imagem juntada. **Mudou do plano:**
  não precisou de thread. Com os gráficos, o par é juntado já no tamanho da tela, a
  partir das cópias que as páginas trazem prontas (`pixels_at`), e leva 1 ms; ampliar
  (`+`, `W`, `1`, `]`, o mouse) junta de novo no tamanho das páginas, até 48 milhões
  de pixels (duas vezes `WHOLE_PIXELS`).
- **Medido em release**, A Besta (páginas de 1280 x 1894): 1,2 ms no tamanho da tela,
  7 ms inteiro. Duas páginas de 3840 x 5373: 2 ms no tamanho da tela, 57 ms inteiro.
  Em debug, o mesmo.
- **O viewer** guarda o par (`Pair`: a página da direita e as duas como foram lidas). A
  página da direita é lida junto com a atual (`Comic::set_partner` e `read_partner`)
  e não entra na leitura adiante. `near` passou a guardar duas páginas atrás (o par
  anterior). Uma página do par que não pode ser lida deixa a outra sozinha, com o
  aviso.
- **A janela que muda de tamanho**, e os tamanhos que chegam, marcam `comic_check`:
  o par é refeito se a página da esquerda passa a ser outra, ou se a imagem juntada
  foi feita para outro tamanho de tela.
- **A opção** ficou `reader_spread = true | false` (padrão `true`), não `"auto" |
  "off"`: só há dois valores. **J** na página "Reading (ebooks)" do F12.
- **Ampliar um par não lê as páginas de novo:** usa os pixels já guardados. Com os
  gráficos, uma página guardada reduzida é só a que passa de 24 milhões de pixels;
  nos meios blocos, as páginas guardadas já são pequenas.
- **Testes:** os pares e o proptest; a imagem juntada (alturas diferentes, o teto, o
  tamanho pedido, os quadros); os tamanhos aprendidos num CBZ, num CBT e num CB7
  sólido; o viewer de par em par (capa, página dupla, Space, PgDn, PgUp, setas, Home,
  End, `g`, janela estreita e larga de novo, a opção desligada); e, pelo mouse, `]`
  passando dos quadros da página da esquerda para os da direita, com o rodapé
  `pages 2–3 of 3, panel 1 of 5`. Os testes antigos de mouse ficam com uma página por
  vez.

### Páginas inteiras e leitura adiante (2026-12-11)

- Medido numa revista em RAR do autor (páginas JPEG de 3840 x 5373, build release): o
  7z tira uma página em ~20 ms, decodificar leva ~94 ms, reduzir para 4096 px leva
  ~407 ms e converter para RGBA ~26 ms. Guardar os bytes extraídos não ganharia nada;
  a demora era a redução, e com zoom ou `W` a página ainda era lida de novo inteira.
- Com gráficos, a página é pedida inteira (`MAX_SIDE`) e guardada assim até
  `WHOLE_PIXELS` (24 milhões de pixels, ~92 MiB em RGBA); acima, vai a 4096 px. A
  imagem pedida para ampliar nunca é reduzida. Em meios blocos, nada muda.
- Leitura adiante: as `AHEAD` (3) páginas seguintes, uma de cada vez, e a anterior
  guardada. Teto de `KEPT_BYTES` (384 MiB) além da página da tela: só lê outra se
  couber mais uma do tamanho da maior guardada; acima dele saem as mais distantes, e a
  que saiu (ou falhou) não é lida adiante de novo.

### A página já do tamanho da tela (2026-12-11)

- O autor via uns 3 s por página no `cargo run`. Medido numa página de 3840 x 5373:
  decodificar 136 ms e reduzir para a tela 208 ms em release; 4,6 s e 5,8 s em debug.
- A redução para a tela era feita no desenho, mesmo nas páginas lidas adiante. Agora
  a thread que lê a página também a reduz para o tamanho em que ela aparece inteira
  (`graphics::whole_size`, a partir do último quadro desenhado, guardado no
  `Comic::set_screen`), e `Picture::scaled` devolve essa cópia na hora. Só com os
  gráficos do terminal; nos meios blocos a figura já é pequena.
- `Picture::scaled` não copia mais os pixels em release (empresta a fatia ao
  `resize`).
- `[profile.dev.package."*"] opt-level = 3` no `Cargo.toml`: decodificar caiu de 5 s
  para 0,17 s em debug. A redução não caiu, porque o `resize` genérico é compilado no
  próprio Xylem; em debug ela passa pelo `DynamicImage::resize_exact`, que a crate
  `image` compila otimizada (0,25 s, com a cópia dos pixels).

### RAR pelo programa externo (2026-12-11)

- `src/viewer/comic/program.rs`: lista com `l -slt -sccUTF-8 -p --` e lê cada página
  com `e -so -spd -sccUTF-8 -p --`, sem entrada, a saída lida até o teto, o erro só no
  começo (4 KiB), tempo máximo de 60 s, e o processo morto quando a página é deixada
  para trás ou o viewer fecha. "Unsupported Method" vira o aviso do `7zip-rar`.
- `rar_reader` em `[options]` e a linha `I` em "Reading (ebooks)" no F12; em branco,
  `(none: comics in RAR are not read)`, e o viewer diz para informar o programa.
- Conferido no 7-Zip 26.00 do autor (pacote `7zip` do Ubuntu, sem o codec de RAR): a
  listagem funciona e a extração diz "Unsupported Method"; com o `7zip-rar` instalado
  falta conferir uma revista inteira.

### Correção (2026-12-12): um clique no meio dos quadros

- **Achado pelo autor:** lendo quadro a quadro, um clique para ver a página inteira e
  depois `]` voltava ao primeiro quadro; antes, seguia de onde parou. O commit que fez
  o Espaço seguir os quadros passou a apagar o quadro atual no clique.
- **Agora** o clique guarda o quadro lido (`Viewer::panel_left`) e mostra a página
  inteira; `]`, `[` e o Espaço (a leitura por quadros continua) seguem dele. Virar a
  página, `0`, `W`, o zoom, a grade, um arraste e uma vista nova o esquecem.
- **Teste:** `a_click_on_a_panel_shows_the_page_and_the_reading_goes_on_from_there`
  (`src/app/mouse.rs`), que sem a correção volta ao quadro 1. O manual, nas seis
  línguas, diz o que o clique faz no meio dos quadros.
