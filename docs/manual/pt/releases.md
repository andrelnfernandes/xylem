# Notas de versão

A versão mais recente primeiro. Cada seção lista o que há de novo, o que mudou
para quem usava a versão anterior e as teclas que mudaram. As notas completas
de cada versão estão em `https://github.com/andrelnfernandes/xylem/releases`.

## Próxima versão

**Novidades.**

- Figuras em mais terminais. Além do protocolo do Kitty (Kitty, Ghostty),
  imagens, páginas de PDF, quadrinhos e livros em páginas são desenhados com
  os pixels da tela em qualquer terminal que diga ter o protocolo de imagens
  do iTerm2 (iTerm2, WezTerm, mintty) ou Sixel (Windows Terminal 1.22 ou mais
  novo, foot, xterm com `-ti vt340`). O Xylem pergunta ao terminal e segue a
  resposta, não o nome. [Imagens](viewer.md#imagens)
- `pictures` no arquivo de configuração também aceita `"kitty"`, `"iterm2"` e
  `"sixel"`, para um terminal que tem um deles e não avisa.
- `blocks = "sextants"` ou `"octants"` desenha a figura em caracteres mais
  finos onde o terminal não tem gráficos.
- **Alt+P** toca um vídeo com `mpv --vo=sixel` num terminal com Sixel.
- `xy --graphics` mostra o que o terminal responde pelos seus gráficos.

**Mudou.**

- Uma figura em meios blocos usa a média da luz dos pixels, não dos seus
  níveis: uma linha fina mantém o peso quando a figura é reduzida.
- O Xylem pergunta a todo terminal o que ele desenha ao iniciar (antes, só
  ao Kitty e ao Ghostty), e espera no máximo um segundo pela resposta.
  `pictures = "blocks"` não pergunta nada.

## 0.12.0

**Novidades.**

- **K** (seeK) toma o lugar de `W` e `P`: uma caixa para palavras, encontradas
  no nome ou no texto dos arquivos, uma condição SQL, com o texto como a
  coluna `content` (`content LIKE '%invoice%'`), ou uma consulta inteira. Os
  resultados aparecem enquanto você digita e Enter os torna a lista de
  arquivos. Ele procura na pasta e nas subpastas, e Tab muda isso (esta pasta,
  a lista, os arquivos marcados com Ctrl+K ou o disco todo, lido a partir do
  topo sem registrá-lo). Lê o texto por conta própria, perguntando só acima de
  2 GiB, por SSH e no disco todo, e quando não encontra nada diz por quê: a parte da condição que nenhum arquivo atende, as extensões que
  existem, os arquivos não lidos, os arquivos ocultos e o filespec.
  [seeK](sql.md)
- Um catálogo do disco (F nos índices, Alt+N no seeK): o nome, o tamanho,
  as datas, o modo e o dono de cada arquivo, mantidos no cache. O seeK no disco todo avalia
  primeiro os arquivos do catálogo, com resultados em segundos, e depois
  percorre o disco para atualizar a resposta.
  [Um catálogo do disco](sql.md#um-catálogo-do-disco)
- Alt+N passou para a caixa do seeK, onde abre os índices: uma linha para
  cada índice de palavras e cada catálogo, com o seu tamanho ou arquivos e a
  sua data. W indexa a pasta em que a caixa começou, F cataloga o disco dela,
  F2 escolhe outra pasta, Enter atualiza uma linha e Del a apaga, depois de
  perguntar. O rodapé escreve sobre o que W e F agem. O índice de palavras
  percorre o ramo no disco, lido ou não. Na árvore e na janela de arquivos,
  Alt+N diz para onde foi. [Um índice](sql.md#um-índice)
- Uma consulta inteira (`SELECT` no seeK) roda no lugar escolhido com o Tab:
  além da lista e dos marcados dela, esta pasta, pasta e subpastas e o disco
  todo, lidos do disco quando o Enter a executa, sem registrá-los.
  `SELECT ext, count(*) FROM files GROUP BY ext` num disco de 1,8 milhão de
  arquivos levou cerca de meio minuto.
  [Uma consulta inteira](sql.md#uma-consulta-inteira-select)
- ↑ no seeK, no primeiro resultado, abre as buscas de antes numa lista, como
  nas caixas de Copy, Move e Log. [Teclas na caixa](sql.md#teclas-na-caixa)
- Digitar no seeK não espera mais um índice do disco inteiro: o índice é
  consultado em segundo plano, e só para os arquivos sob a pasta pesquisada.
  [Um índice](sql.md#um-índice)
- A caixa do seeK dá a cada coisa uma linha própria: **Where** mostra os cinco
  lugares lado a lado, com F2 para outra pasta; **Text** diz quem responde
  pelo texto (● o índice para todos os arquivos, ◐ para alguns, com onde está
  a maioria dos outros, ○ nenhum índice, com Alt+W para criar um); a linha
  digitada começa com como é lida (`Words ▸`, `SQL ▸`, `SELECT ▸`), com a
  leitura em palavras simples embaixo, e as teclas continuam as mesmas.
  [A caixa](sql.md#a-caixa)
- **Ctrl+F** no seeK abre um formulário (palavras, nome, texto, tipo, tamanho,
  data e qualquer condição) que escreve a condição da caixa enquanto você o
  preenche, e volta aos seus campos a partir do que está digitado.
  [O formulário](sql.md#o-formulário-ctrlf)
- O que o seeK achou diz isso na lista de arquivos: o título começa com
  `seeK:`, o que foi digitado e onde se procurou, uma coluna dá a pasta de
  cada arquivo, **Esc** volta à pasta, e **K** abre a mesma busca, como
  selecionada. [A caixa](sql.md#a-caixa)
- **P** toca um arquivo de áudio ou um vídeo dentro da moldura do Xylem, com
  o mpv ou o player que `[players]` indica para o arquivo, executado sem shell:
  uma música com `--no-video`, um vídeo em meios blocos coloridos
  (`--vo=tct`). **Alt+P** toca um vídeo com o terminal inteiro, em imagens
  onde o terminal as desenha com o protocolo do Kitty. No visualizador um
  arquivo de áudio ou um vídeo abre como uma página das tags, da duração, do
  tamanho da imagem e do tamanho, onde `P` o toca.
  **Ctrl+P** toca as músicas e os vídeos marcados um após o outro.
  [Tocar áudio e vídeo](files.md#tocar-áudio-e-vídeo)
- Condições e consultas têm as colunas `created`, `owner` e `group_name`,
  perguntadas ao disco só quando são usadas. No Windows o dono e o grupo vêm
  do descritor de segurança do arquivo, no seeK, numa consulta e no modo de
  exibição de dono (Alt+F).
  [Uma condição SQL](sql.md#uma-condição-sql)
- Condições e consultas leem o que os arquivos dizem de si: `title`,
  `author` e `pages` de PDF, Office, EPUB, MOBI, FB2 e quadrinhos; `width`
  e `height` de imagens e vídeos; `camera` e `taken` do EXIF das fotos;
  `artist`, `album`, `year` e `duration` de MP3, FLAC, Ogg e M4A. Só os
  arquivos do tipo certo são abertos, e só quando a condição precisa.
  [O que os arquivos dizem de si](sql.md#o-que-os-arquivos-dizem-de-si)
- O seeK aceita uma consulta inteira, executada pelo SQLite sobre a lista:
  `SELECT ext, sum(size) FROM files GROUP BY ext`. O resultado abre como uma
  tabela, em que `s` ordena pela coluna do cursor, Ctrl+T marca os arquivos
  dele na árvore e Ctrl+S guarda a consulta com um título. Uma consulta tem a
  pasta de cima (`top`), o tipo, o dono e o grupo de cada arquivo, olha dentro
  dos arquivos com `contains()`, `words()`, `lines()` e `sha256()` (dentro de
  um arquivo compactado e por SSH também, onde pergunta antes), e junta a
  lista com uma tabela guardada num arquivo: `file('owners.csv')`. Alt+V, `Q`
  lista 14 consultas prontas e até 20 suas.
  [Uma consulta inteira](sql.md#uma-consulta-inteira-select)
- Uma condição do seeK, do filtro de tabelas e do Batch aceita uma expressão
  regular: `name REGEXP '^log-[0-9]{4}'`. A busca do visualizador também: F4
  no prompt passa por texto, regex e hex.
  [SQL](sql.md#uma-condição-sql), [Busca](viewer.md#busca)
- `xy --view ARQUIVO` mostra um arquivo no visualizador e volta ao shell,
  como um pager: sem moldura, de modo que o mouse do terminal seleciona o
  texto; da entrada padrão (`cmd | xy --view -`); começando numa linha ou num
  texto (`+120`, `+/error`); vários arquivos com `N` e `P`; `-s` e `-tN`; as
  cores do `git log --color` e o negrito de uma página de `man`; Ctrl+Z. Com
  a saída num pipe ou num arquivo, copia os bytes, como o `cat`.
  Uma tabela que chega pelo pipe (CSV, TSV, JSON Lines, SQLite, Parquet,
  XLSX, ODS) abre como tabela.
  `-F` escreve um texto que cabe na tela e termina, como o `less -F`.
  Num texto, `2`, `4` e `8` escolhem a parada de tab e `0` a devolve, também
  com o V.
  [Um arquivo no visualizador](cli.md#um-arquivo-no-visualizador)
- Na árvore, Alt+G enxerta um ramo em outra pasta: um rename no mesmo disco;
  para outro disco, copia o ramo, confere cada arquivo e só então apaga o
  original. [Graft](tree.md#graft)
- Copy e Move dizem a velocidade e quanto falta (`12.0 MiB/s  1:25 left`).
  [Quanto falta](copy-move.md#quanto-falta)
- No Kitty e no Ghostty, um EPUB abre em páginas compostas como as de um
  livro impresso: com as fontes e as folhas de estilo do próprio livro,
  justificado, com as figuras, tabelas e listas, duas páginas lado a lado
  numa tela larga. `T` vai para o texto e volta, e `Y` troca a fonte do texto
  (`book_fonts`). As letras que nem as fontes do livro nem a Noto Serif têm
  (devanágari, árabe, chinês, japonês...) recebem uma fonte do sistema,
  achada pelo `fc-match`. [Um livro em páginas](viewer.md#um-livro-em-páginas)
- Livros Mobipocket (`.mobi`, `.azw`, `.prc`) abrem como livro, no texto e em
  páginas. [Mobipocket](viewer.md#mobipocket)
- Num arquivo Markdown renderizado, o V segue links para um título do
  arquivo (`#install`) e para outro arquivo Markdown ao lado
  (`setup.md#install`): Tab e Shift+Tab escolhem um, Enter ou um clique o
  seguem, e Backspace ou um clique em `Backspace` no rodapé voltam. Um link
  com esquema, com caminho absoluto ou com caminho para fora da pasta do
  primeiro arquivo aberto nunca é seguido.
  [Markdown renderizado](viewer.md#markdown-renderizado)
- `H` num arquivo confere o arquivo com um hash colado ou encontrado num
  arquivo de checksums ao lado (SHA-256, SHA-512, SHA-384, SHA-224, SHA-1);
  sem nenhum dos dois, mostra o SHA-256 e o copia.
  [Conferir um hash](files.md#conferir-um-hash)
- Alt+Y copia o caminho em outras formas: o nome, a pasta, a partir da pasta
  atual, entre aspas para um shell, como endereço `file://`.
  [A área de transferência](files.md#a-área-de-transferência)
- No hex, `I` liga um inspetor de dados: o que os bytes sob um cursor são
  como inteiros, números de ponto flutuante e datas, nas duas ordens de
  bytes. Num arquivo binário, `H` depois do dump mostra as sequências de
  texto que há entre os bytes, com os offsets, como o `strings`.
  [O inspetor de dados](viewer.md#o-inspetor-de-dados),
  [O texto dentro de um arquivo binário](viewer.md#o-texto-dentro-de-um-arquivo-binário)
- O `g` do viewer aceita uma parte do arquivo, além de uma linha ou de um
  deslocamento: `40%` vai a 40% do caminho, num texto, numa árvore, no hex,
  no dump e nas sequências de texto, como já fazia num livro.
  [O viewer](viewer.md)
- Info (Alt+I) conta as linhas, palavras e caracteres de um arquivo de texto
  e lista os atributos estendidos de um arquivo, e um `.torrent` abre como um
  relatório do que ele baixaria. [Informações](info.md),
  [Torrents](viewer.md#torrents)
- **Permissões** (`A`) aceita os modos simbólicos do `chmod` (`u+x,go-w`,
  `a+rX`) além dos octais, numa máquina remota também.
  [Permissões](attributes.md#permissões-a)
- Tab no rename de um arquivo ou diretório muda a caixa do nome: minúsculas,
  MAIÚSCULAS, Iniciais Maiúsculas, na parte onde está o cursor: o nome, ou
  depois do ponto a extensão.
  [Rename](rename.md)
- `xy --chooser-file ARQUIVO` deixa outro programa pedir arquivos a você: um
  editor, um script ou o diálogo "abrir arquivo" dos programas gráficos, pelo
  xdg-desktop-portal-termfilechooser e pelo script que os pacotes instalam
  para ele, `xylem-wrapper.sh`. O Enter grava os arquivos marcados, ou o que
  está sob o cursor, um caminho por linha; `--chooser-nul`, `--chooser-one` e
  `--chooser-dir` dão NUL depois de cada caminho, um arquivo só, uma pasta.
  [Escolher arquivos para outro programa](cli.md#escolher-arquivos-para-outro-programa),
  [Escolher arquivos para um editor, um script ou um diálogo](howto-chooser.md)
- `xy ARQUIVO` abre a pasta do arquivo com o cursor nele, e o atalho do menu
  oferece o Xylem no "Abrir com" de uma pasta num gerenciador de arquivos.
  [O que abrir](cli.md#o-que-abrir)
- No Windows, o `explorer-menu.ps1`, no zip, acrescenta **Open with Xylem**
  ao menu do botão direito do Explorer, para pastas, unidades e arquivos.
  [O menu do Explorer](windows.md#o-menu-do-explorer)
- Três temas: `tropical` (muitas cores quentes sobre um verde-azulado
  escuro), `forest` (tons de verde) e `ocean` (tons de azul do azul-noite ao
  azul-celeste, nenhum deles o do XTree). [Configuração](configuration.md)
- No Windows, segurar Ctrl ou Alt mostra o menu CTRL ou ALT, no Windows
  Terminal e no console clássico, como no kitty e no Ghostty.
  [Os menus](menus.md)
- Criar compactado (F5) sobre um arquivo que existe pergunta se deve
  acrescentar a ele ou substituí-lo. Add grava um novo arquivo compactado com
  os arquivos novos e as entradas antigas copiadas como estão, sem
  descomprimi-las; o arquivo antigo fica até o novo ser verificado.
  [Adicionar a um arquivo compactado](archives.md#adicionar-a-um-arquivo-compactado)
- F4 em criar compactado (F5) move os arquivos para o arquivo compactado:
  depois que ele é lido de volta e verificado, os originais são excluídos
  (para a lixeira com a opção ligada), exceto os que mudaram desde que foram
  lidos.
  [Mover arquivos para um arquivo compactado](archives.md#mover-arquivos-para-um-arquivo-compactado-f4)
- O Alt+F5 abre pelos primeiros bytes um arquivo cujo nome não indica um
  arquivo compactado: um `.xlsx`, `.docx`, `.odt`, `.epub`, `.cbz` ou `.whl`
  é um ZIP, e um 7z ou TAR puro renomeado também abre. Enter continua
  mostrando uma planilha como tabela.
  [Abrir um arquivo compactado](archives.md#abrir-um-arquivo-compactado-altf5)
- Dentro de um arquivo compactado (Alt+F5), `E`, `Ctrl+E` e `Alt+E` extraem
  o arquivo, os arquivos marcados e os arquivos marcados com seus caminhos,
  como no XTreeGold e no ZTreeWin. [Arquivos compactados](archives.md)

**Mais seguro.**

- Figuras, certificados, executáveis e toda tabela (planilhas, SQLite,
  Parquet) são lidos por um processo à parte, como os PDFs já eram; no Linux
  ele se fecha com Landlock e seccomp antes de ler o arquivo. O Autoview
  mostra SQLite, Parquet, `.ods` e `.xls` só onde esse processo está fechado.
  [Segurança](security.md)
- Um banco SQLite aberto no visualizador é só lido: sem `ATTACH`, sem escrita,
  sem extensão. A release é compilada com verificação de overflow, e os
  leitores passam por fuzzing duas vezes por semana.

**Mudou.**

- `W` (Where), `Ctrl+W`, `P` (Phrase) e `Ctrl+P` acabaram: o seeK (`K`,
  `Ctrl+K`) faz o que faziam. Uma configuração que associa `where` ou
  `search_box` passa a ter o seeK. [seeK](sql.md)
- O seeK lê arquivos de texto UTF-16, como os que o Bloco de Notas salva, em
  vez de deixá-los de fora como binários, e o índice de palavras (Alt+N)
  recebe as palavras deles: um índice feito antes é refeito no próximo Alt+N.
  O prompt do Ctrl+S diz que ele desmarca o resto. [Ctrl+S ou seeK?](search.md)
- Numa montagem do rclone ou num compartilhamento SMB, F3, ir a um caminho,
  `V`, o Autoview e o Prune não param mais as teclas enquanto a rede
  responde. [O que muda lá](cloud.md#o-que-muda-lá)
- Enter num diretório da árvore que ainda não foi lido lê o diretório e vai
  para os arquivos dele; antes ia para uma janela que dizia `Not logged`.
  [Navegação](tree.md#navegação)
- Um Norton Guide abre uma entrada por vez, com as suas cores, em vez de um
  documento longo. [Norton Guides](viewer.md#norton-guides)
- Num arquivo binário, `H` precisa de um toque a mais para voltar à visão em
  que o arquivo abriu, já que as sequências de texto vêm depois do dump.
- `E` num arquivo binário só abre um editor hexadecimal depois que você
  liga: `edit_binary` agora vem `false`, porque um editor hexadecimal escreve
  por cima dos bytes sem volta. A tecla `I` na página 1 do F12 traz de volta,
  e uma configuração já gravada continua como estava. [Edit](execute.md)
- A opção `pdf_sandbox` agora é `sandbox`, pois fecha todos esses processos;
  o nome antigo ainda é lido. [Configuração](configuration.md)
- O atalho do menu (`xylem.desktop`) se declara para pastas, e assim um
  desktop pode oferecer o Xylem para abrir uma pasta, ou torná-lo o padrão;
  `xdg-mime default` volta a outro.
- O Treespec (`\` ou `/`) abre vazio, para o que você digita não se somar a
  um caminho que você não pediu: parte do diretório atual, F2 põe o caminho
  atual na linha e ↑ os anteriores. Backspace com a linha vazia ou logo depois
  de uma `/` sobe uma pasta. [Treespec](treespec.md)
- O Filespec (`F`) também abre vazio, então digitar `*.txt` não dá mais
  `**.txt`; F2 traz o atual. [Filespec](filespec.md)
- Prompts que atrapalhavam: New date oferece a data e hora do relógio, que a
  digitação substitui e o Backspace apaga; Rename põe o cursor antes da
  extensão; Trash na pergunta de exclusão manda para a lixeira na hora; Tab
  completa a pasta em Copy, Move e Log, e F2 abre a árvore na pasta
  digitada; criar compactado (F5) abre vazio, com F2 para o nome oferecido;
  V num link para pasta vai até a pasta.
- Criar compactado (F5) lê o novo arquivo compactado de volta antes de dar a
  ele seu nome, e só o mantém se cada entrada tiver o nome, o tamanho, o
  SHA-256 e o destino de link que entraram. Um arquivo que crescia enquanto
  entrava num TAR deixava o arquivo compactado ilegível; agora entra
  exatamente o tamanho do seu cabeçalho, e a mensagem diz quais arquivos
  mudaram enquanto eram lidos. Um FIFO num ZIP não espera mais para sempre.
  [Criar um arquivo compactado](archives.md#criar-um-arquivo-compactado-f5--ctrlf5)
- No Windows, o terminal embutido (Alt+X) e um editor no quadro do Xylem não
  mostravam nada: o ConPTY pergunta onde está o cursor antes de escrever, e
  agora recebe a resposta. O Oops no Windows restaura da Lixeira (ele não
  achava o arquivo quando o Explorer oculta as extensões, como faz por
  padrão).
- Um nome com emoji ou com letras chinesas, japonesas ou coreanas empurrava
  o tamanho, a data e os atributos da sua linha uma coluna para a direita.
  Numa tabela (CSV, planilhas, SQLite, o resultado de uma consulta) e na
  lista do seeK, um nome assim empurrava as barras entre as colunas para a
  direita.
- No console clássico do Windows, cuja fonte não tem os oitavos de bloco, as
  barras vão por metades em vez de mostrar uma caixa. Num arquivo de lote
  (`.bat`), um `%` vindo de um nome é escrito `%%`, para o `cmd` não o
  expandir.
- No Windows, a pergunta da lixeira avisa quando um caminho tem 260
  caracteres ou mais: a Lixeira guarda o item mas não consegue devolvê-lo, e
  o Explorer não avisa. [Excluir](delete.md)
- Uma pasta aberta num caminho de 260 caracteres ou mais aparecia com `\\?\`
  na frente.
- No Windows, o `A` não mudava os atributos de um arquivo cujo caminho tem
  260 caracteres ou mais, e um arquivo assim não era apagado quando era só de
  leitura.
- Com `sort` definido na configuração, o Xylem começa com o cursor no
  primeiro arquivo dessa ordem.
- Um EPUB com mais de 10.000 arquivos dentro abre; o limite agora é 100.000,
  e acima dele o visualizador avisa.
- Ao iniciar, o Xylem remove do cache as pastas temporárias de execuções que
  terminaram sem remover a sua (não no Windows).
- O Esc não parava um log (`*` na árvore), embora o rodapé diga
  `Esc cancel`, e o que se digitava numa caixa só aparecia no fim do
  trabalho. Todo terminal Unix tinha isso.

Obrigado ao zoomosis, que pediu o pager e cinco dessas mudanças, achou e
corrigiu o travamento dele no macOS, fez o leitor de PDF compilar no
FreeBSD e escreveu as partes (`40%`) do `g` no viewer.

## 0.11.0

**Novidades.**

- `V` numa imagem PNG, JPEG, GIF, WebP ou BMP mostra a figura. No Kitty e no
  Ghostty o próprio terminal a desenha com todos os pixels (comprimida para o
  Kitty, e para o Ghostty a partir da 1.4.0); nos outros, em meios blocos.
  `+` e `-` ampliam e reduzem, as setas andam pela figura, e um arraste com o
  mouse mostra aquela parte sozinha. O Autoview também mostra figuras (até 8
  milhões de pixels e 16 MiB), e o Espaço passa pelas imagens marcadas.
  **Pictures in the viewer** (F12, `pictures`) em `blocks` nunca pergunta ao
  terminal e usa sempre meios blocos. [O visualizador](viewer.md#imagens)
- Os ebooks mostram as suas figuras, no Kitty e no Ghostty: as pequenas de um
  EPUB ou de um FictionBook dentro das linhas, uma fórmula na cor do texto, as
  outras como figuras entre os parágrafos. `A` abre a figura da página, e `]`
  `[` passam pelas figuras do livro. **Pictures inside the lines and between
  the paragraphs** (F12, `reader_pictures`) as desliga.
  [As imagens de um livro](viewer.md#as-imagens-de-um-livro)
- Os quadrinhos (`.cbz`, `.cb7`, `.cbt`, sólidos ou não, e `.cbr` por um
  programa que você indica, como o 7-Zip) são lidos como uma revista se lê:
  uma página por vez ou duas lado a lado, como a revista impressa aberta, `W`
  na largura da tela, `]` `[` quadro a quadro (achados pelas sarjetas), uma
  parte escolhida com o mouse, uma grade de 2, 4, 6 ou 8 partes para páginas
  sem quadros achados, e o Espaço seguindo os quadros depois que você os lê.
  `M` lê um mangá da direita para a esquerda, como o `ComicInfo.xml` pode
  dizer; `R` lembra a página, `I` mostra o relatório, e o Autoview mostra a
  capa. [Quadrinhos](viewer.md#quadrinhos)
- Os PDFs são lidos no visualizador, em Rust (hayro), sem biblioteca em C: as
  páginas como as de uma revista, giradas (`>` `<`), sem as margens (`X`), à
  noite (`N`), duas lado a lado como o PDF pede; o sumário (Tab, `]` `[`), os
  rótulos das páginas no `g`, os links para as suas páginas seguidos com um
  clique e nunca para um endereço; `/` em todo o texto, o resultado marcado na
  página, e `T` o texto sozinho; senhas; `R`; um relatório (`I`) com o que o
  PDF poderia fazer e o Xylem nunca faz (JavaScript, programas, arquivos
  dentro, formulários); a primeira página no Autoview. Sem os gráficos do
  terminal, o PDF abre no texto. [PDF](viewer.md#pdf)
- O PDF é lido por um processo à parte, com 2 GiB de memória e 10 segundos
  por página, e no Linux ele se prende antes de ler um byte do arquivo: o
  Landlock tira todo direito sobre arquivos, e o seccomp só deixa passar as
  chamadas que o leitor faz. `pdf_sandbox = false` no arquivo de configuração
  desliga isso. [PDF](viewer.md#o-que-é-lido-e-os-limites)
- Na árvore de um arquivo JSON, YAML ou TOML, `c` copia o valor do nó sob o
  cursor (um objeto ou uma lista como JSON), como `k` copia o caminho, e um
  texto longo inteiro. A busca acha uma linha como a tela a mostra, como
  `voted: false`. [JSON, YAML e TOML](viewer.md#json-yaml-e-toml)

- No Arch Linux, o AUR tem o `xylem-bin`, o binário estático do release,
  mantido por Amir Husayn Panahifar desde a 0.8.0: `yay -S xylem-bin`.
  Obrigado a ele. [Instalação](start.md)

**Mudou.**

- `H` no visualizador vai ao hex de qualquer outra vista; no hex segue para o
  dump, e no dump volta à vista em que o arquivo abriu. A linha de menu cita
  as outras vistas do arquivo, cada uma com a sua tecla.
  [O visualizador](viewer.md)
- O Espaço numa figura não abre mais o prompt de busca: uma figura não tem o
  que buscar. Entre os arquivos marcados (Ctrl+V), o Espaço e o `+` vão ao
  arquivo seguinte e o `-` ao anterior.

## 0.10.0

**Novidades.**

- `E` edita um arquivo numa máquina remota (SSH ou `docker://`): o Xylem baixa
  uma cópia, abre o seu editor e, quando ele fecha, regrava o próprio arquivo
  no servidor (dono, modo, rótulo do SELinux e hard links mantidos), e depois
  o lê de volta para conferir. Arquivos de até 1 MiB. Se o arquivo mudou no
  servidor nesse meio-tempo, ele pergunta antes de sobrescrever; se o envio
  falha, a cópia é guardada e o `E` oferece enviá-la de novo. O `O` numa
  máquina remota agora diz que abriu uma cópia e que as alterações ficam aqui.
  [Máquinas remotas](remote.md#editar-um-arquivo-na-máquina-remota),
  [passo a passo](howto-ssh-edit.md)
- `X` numa janela remota (ssh ou `docker://`) roda a linha naquela máquina,
  na pasta da janela, com `%f`, `%t` e `%d` como os caminhos da máquina.
  Quando termina, as janelas daquela máquina releem suas pastas.
  [Máquinas remotas](remote.md#executar-um-comando-na-máquina-remota)
- `J` compara o conteúdo de dois arquivos lado a lado, com o que mudou
  destacado dentro de cada linha: os dois arquivos marcados, o arquivo e o de
  mesmo nome na outra janela, ou o que você digitar (F2 abre um seletor). `}`
  e `{` vão de uma diferença à seguinte, e `S`, `Tab`, `O`, `W` e as teclas de
  busca funcionam como no visualizador. Arquivos binários são comparados byte
  a byte. Tudo tem limite: o tamanho que o visualizador lê, 3 segundos para o
  diff, 1.000.000 de linhas por lado. [JFC](jfc.md)
- Pacotes do Linux (`.deb`, `.rpm` e `.pkg.tar.*` do Arch) abrem no
  visualizador como um relatório: do que eles avisam, seus scripts de
  instalação, os arquivos com modo e dono, e o que foi e o que não foi lido.
  Nada é instalado, extraído ou executado. A Varredura (Alt+V) tem uma
  categoria nova, Packages, para os que têm scripts de instalação ou avisos
  fortes. [O visualizador](viewer.md#pacotes-do-linux)
- `D` no visualizador mostra o arquivo como dump: 64 bytes por linha, cada
  um como um caractere, depois do seu deslocamento. `O` escolhe o codepage
  (CP437, CP850, 1252, 1251, KOI8-R), a busca e o `g` andam por byte, e `H` e
  `D` mantêm a posição ao alternar com o hexadecimal. Obrigado a zoomosis.
  [O visualizador](viewer.md)
- O Xylem avisa quando roda como root (`ROOT`; `ADMIN` no Windows, como
  Administrador) ou dentro de uma sessão SSH (`SSH machine`): selos na ponta
  esquerda do cabeçalho, bordas vermelhas nas janelas como root, e o selo de
  root nas perguntas que alteram arquivos desta máquina. [A tela](screen.md)
- O Filespec aceita expressões regulares entre barras, misturadas com globs,
  datas e tamanhos: `/^relatorio-\d{4}/`, `/\.jpe?g$/i`.
  [Filespec](filespec.md)
- A renomeação em lote (Ctrl+R) aceita expressões regulares com a flag `r`:
  `s/(\d+)-(\w+)/$2-$1/r`, com grupos `${nome}` e `\U`, `\L`, `\u`, `\l` para
  maiúsculas e minúsculas. Sem o `r`, `s/de/para/` continua literal. Dois
  arquivos que terminariam com o mesmo nome são citados na mensagem.
  [Renomear](rename.md)
- O Ctrl+S procura cada termo em UTF-8, UTF-16 e Windows-1252 ao mesmo tempo
  (F4: text+Unicode, text, hex), e aceita `AND`, `OR`, `NOT`, parênteses, aspas
  e `x'4D5A'`, como o `contains()` do W: `fatura AND NOT rascunho`.
  [Busca](search.md)

**Mudanças.**

- O Git diff no visualizador passou de `D` para Ctrl+D, já que `D` agora é o
  dump. [Git](git.md)
- O F4 exibe os menus Ctrl e Alt, como no ZTreeWin, e o rodapé diz isso; o F9
  continua fazendo o mesmo, até ganhar um comando próprio. Obrigado a
  zoomosis, que apontou isso. [Os menus](menus.md)

**Correções.**

- No macOS, o O abre um arquivo com `open` quando nenhum `opener` está
  definido. Antes ele chamava o `xdg-open`, que o macOS não tem, e nada
  acontecia. Obrigado a zoomosis, que testou o Xylem num Mac.
  [A janela de arquivos](files.md)
- No macOS e no FreeBSD, as estatísticas (`?`) mostram o sistema, o kernel, a
  CPU, o tempo de atividade, a carga e a memória, lidos do `sysctl`; antes
  mostravam pouco mais que o número de threads. [Informações](info.md)
- O Showall (e o Branch) de uma árvore com milhões de arquivos congelava a
  tela por segundos enquanto ordenava a lista: cerca de 5 s com 2.000.000 de
  arquivos. Agora leva bem menos de um segundo (0,66 s na mesma máquina), em
  qualquer ordenação, e a ordem dos arquivos é a mesma de antes.
- A biblioteca que lê planilhas (calamine 0.39) foi atualizada por causa de
  um alerta: um `.xls`, `.xlsb` ou `.ods` montado de propósito podia derrubar
  o Xylem ou fazê-lo ocupar memória sem limite
  ([RUSTSEC-2026-0628](https://rustsec.org/advisories/RUSTSEC-2026-0628)).

## 0.9.0

**Novidades.**

- Os Norton Guides (`.ng`), os arquivos de ajuda do DOS e do Clipper, abrem
  no visualizador como documento: os menus, depois cada entrada numerada
  (`§12`), com seus links e seu see-also apontando para esses números. Tab
  escolhe um link, Enter ou um clique o segue, Backspace volta.
  [O visualizador](viewer.md)
- Busca aproximada (`|`): digite pedaços de um nome (`cfgxy` encontra
  `config/xylem`) e o cursor vai para a melhor pasta, na árvore, ou o melhor
  arquivo da lista, na janela de arquivos. Os resultados aparecem enquanto
  você digita, o melhor primeiro, mesmo numa árvore de milhões de pastas.
  Ctrl+T marca o resultado escolhido e Alt+T a lista.
  [Busca aproximada](fuzzy.md)
- [Encontrar arquivos e pastas](finding.md): uma página que diz qual busca
  responde a qual pergunta.
- Ebooks: EPUB e FictionBook (`.fb2`, `.fb2.zip`) abrem como um livro para
  ler, numa coluna com os parágrafos de um livro impresso: uma folha de rosto,
  Space para a próxima página, `]` `[` para os capítulos, Tab para o sumário,
  Enter para as notas chamadas na página, `g 40%` para uma parte do livro, e
  quanto falta do capítulo e do livro. `I` mostra o relatório do arquivo: o
  que o livro diz de si, e se ele traz scripts, coisas buscadas de fora ou
  DRM. [O visualizador](viewer.md#ebooks)
- `R` num livro lembra onde você parou, e o livro abre ali na próxima vez. Se
  você ligar (página 5 do F12), o Xylem também guarda o tempo que você passou
  lendo cada livro lembrado, as suas sessões e a sua velocidade de leitura,
  só no seu computador. [Tempo de leitura](configuration.md#tempo-de-leitura)
- O F1 abre a ajuda na seção do que você está fazendo: no Batch do
  visualizador (Ctrl+B), em "Batch no visualizador", não no topo da página.
  Links para uma seção de uma página da ajuda agora levam até ela.
- O Xylem pode avisar que saiu uma versão nova. Na primeira vez que abre, ele
  pergunta se pode procurar uma vez por dia; com um sim, busca no site só o
  número da versão mais recente, e a linha do topo diz quando sai uma mais
  nova. Nada é baixado ou instalado. [Versões
  novas](configuration.md#versões-novas)
- Visões (Alt+V): outras formas de olhar a lista. A Varredura (`S`) aponta o
  que numa pasta merece um olhar antes de você abri-la: nomes com caracteres
  ocultos ou extensão dupla (`fatura.pdf.exe`), arquivos setuid e o que
  qualquer um pode gravar, links que saem da pasta ou apontam para nada, e,
  lidos com os próprios leitores e limites do visualizador, executáveis sem
  PIE ou NX ou empacotados, documentos do Office com macros ou modelo remoto,
  patches que sobem para fora com `..`. Enter numa categoria traz os arquivos
  dela de volta para a lista, para o Ctrl+T e o resto. A Linha do tempo (`T`)
  mostra os arquivos da lista num histograma por data, por horas, dias,
  semanas, meses ou anos; Enter numa barra, ou num intervalo, deixa só os
  arquivos dela, como uma condição `W`. A Tabela (`L`), que ordena por qualquer coluna com `s`, abre a lista no
  visualizador de tabelas, um arquivo por linha com as colunas do `W`, mesmo
  uma lista de milhões de arquivos; `W` ali leva o filtro SQL dela de volta
  para a lista. [Visões](views.md)

**Mudanças.**

- `O` no visualizador passa por mais duas codificações, Windows-1251 e
  KOI8-R (cirílico), antes do UTF-16.
- A exibição de tipo (Alt+F) diz `EPUB ebook (ZIP)`, `FB2 ebook` e
  `FB2 ebook (ZIP)`.

**Correções.**

- Com o Git ligado, um repositório grande num sistema de arquivos lento
  (`/mnt/c` no WSL, um compartilhamento de rede) congelava a tela enquanto o
  `git status` rodava, por minutos. O status agora é lido em segundo plano, e
  um repositório lento é relido com menos frequência. [Git](git.md)
- A biblioteca que o Xylem usa para chamadas de sistema (rustix 1.1.6) foi
  atualizada por causa de um alerta sobre atributos estendidos
  ([RUSTSEC-2026-0486](https://rustsec.org/advisories/RUSTSEC-2026-0486)).

## 0.8.0

**Mudança: algumas teclas Alt.** O Alt não repete mais o Ctrl. Ele passa a ser
a outra versão de um comando.

| Tecla | Até a 0.7 | A partir da 0.8 |
|---|---|---|
| Alt+A | Attributes dos arquivos marcados | nada (Ctrl+A) |
| Alt+D | exclui os arquivos marcados | Duplicates (Ctrl+D os exclui) |
| Alt+R | renomeia os arquivos marcados | Release do ramo, como `-` (Ctrl+R os renomeia) |
| Alt+T | marca tudo | nada (Ctrl+T) |
| Alt+U | desmarca tudo | Usage (Ctrl+U desmarca) |
| Alt+W | Usage | nada (Alt+U) |
| Alt+Y | Duplicates | nada (Alt+D) |

Para manter as teclas antigas, inclua-as no `config.toml`, uma a uma ou todas:

```toml
[keys.any]
"alt+a" = "attributes_tagged"
"alt+d" = "delete_tagged"
"alt+r" = "rename_tagged"
"alt+t" = "tag_all"
"alt+u" = "untag_all"
"alt+w" = "usage"
"alt+y" = "duplicates"
```

**Mudança: o rodapé.** Todo comando agora pertence a um menu, e o rodapé tem
três linhas, ou duas em uma tela com largura suficiente para comportar cada menu
em linha única. Em telas estreitas, as palavras são abreviadas antes que
qualquer comando seja omitido. Dentro de arquivos compactados ou em máquinas
remotas, os menus listam apenas o que funciona naquele ambiente.
[Os menus](menus.md)

**Mudança: prompts.** ↑ abre o histórico de um prompt como uma lista; ↓ não
percorre mais as entradas individualmente. `B` em um Branch ou Showall volta à
lista própria do diretório. A janela de arquivos reduzida ocupa um quarto da
altura da tela.

**Novidades.**

- `W` mantém na lista os arquivos que atendem a uma condição SQL; Ctrl+W filtra
  dentre os arquivos marcados. `contains('texto')` lê o conteúdo dos arquivos e
  `words('texto')` consulta o índice construído com Alt+N.
  [Uma condição SQL](sql.md#uma-condição-sql)
- `P` abre uma caixa de busca que lista os arquivos pelas palavras digitadas.
  [A caixa de busca](sql.md)
- Tabelas CSV, TSV, JSON Lines, DBF e SQLite não têm mais limite de linhas no
  visualizador. Planilhas mantêm o limite de 50.000 linhas.
  [Tabelas](tables.md)
- Numa tabela, Enter mostra o registro como ficha, e `c` o copia; `c` também
  copia a estrutura mostrada por `i`. [Tabelas](tables.md)
- Um texto acima de 16 MiB é lido por uma janela, sem limite de tamanho.
  [Arquivos grandes](viewer.md#arquivos-grandes)
- Visualizadores novos: JSON, YAML e TOML como uma árvore que se dobra; logs
  com as cores dos seus níveis, e acompanhamento; patches com um índice de
  arquivos e hunks e o que conferir; notebooks do Jupyter; documentos do
  Office, com suas macros, modelos remotos e texto oculto; executáveis (ELF,
  PE, Mach-O) e certificados e chaves como relatórios. [O visualizador](viewer.md)
- Compila no macOS (ainda não testado num Mac).
- Alt+L torna o diretório sob o cursor a raiz da árvore.
- No Treespec, Ctrl+← remove a última pasta do caminho e Ctrl+→ a restaura.
- `clock_seconds` exibe os segundos no relógio do cabeçalho.
- O mouse, desligado por padrão (F12, página 2, R): a roda, cliques e duplos
  cliques na árvore, nas listas e nas teclas do rodapé, marcar com o botão do
  meio, um menu no botão direito (também a tecla Menu e Shift+F10), e o mouse
  repassado aos programas do terminal integrado e do editor na moldura.
  [O mouse](mouse.md)
- Este manual: páginas sobre a tela, os menus, os comandos de cada menu, o
  vocabulário e as páginas de receitas.

## 0.7.0

**Mudança: leitura de diretórios (Log).** Um diretório é lido apenas quando
solicitado. Mover o cursor sobre um diretório não lido exibe `Not logged`;
`+` ou → realiza a leitura. Anteriormente, passar pelo diretório realizava a
leitura automática. [A janela da árvore](tree.md)

**Mudança: prompts.** Log, e Copy e Move sem tela dividida, abrem vazios.
↑ lista os locais utilizados anteriormente.

**Novidades.**

- Máquinas remotas deixam de ser somente leitura: Copy para elas, Move,
  Rename, Makedir, Delete, Prune, Attributes, New date e Duplicates passam a
  funcionar lá. [Máquinas remotas (SSH)](remote.md)
- `docker://container/caminho` abre um container via `docker exec`.
- Favoritos podem receber nomes, e um favorito em máquina remota retém o
  endereço de conexão. F11 nos prompts de Log, Copy e Move insere um favorito
  no prompt. [Favoritos](bookmarks.md)
- Pastas montadas via rclone e compartilhamentos de rede são lidos em segundo
  plano; a árvore é exibida de imediato.
  [Armazenamento na nuvem (rclone)](cloud.md)
- A tela de Uso permite marcar, excluir, remover ramos (Prune) e visualizar
  diretamente de seu interior.
- Tela inicial, nome e versão no cabeçalho, nomes de arquivo coloridos por tipo
  e bordas arredondadas. [Configuração](configuration.md)

## 0.6.1

Atualiza o leitor de planilhas (calamine 0.38) devido ao comunicado de segurança
RUSTSEC-2026-0436.

## 0.6.0

**Novidades.**

- O visualizador exibe planilhas, CSV, JSON Lines, DBF, SQLite e Parquet como
  tabelas com filtro SQL. Bancos SQLite também aceitam consultas completas de
  somente leitura. [O visualizador](viewer.md)
- Ctrl+B no visualizador grava um arquivo a partir dos registros de uma tabela
  ou linhas de texto: JSON, CSV, XML, HTML, um modelo (*template*) ou tabela
  SQLite. [Batch](execute.md)
- Duplicates localiza arquivos e pastas iguais, em discos locais e por meio dos
  hashes informados pelo rclone. A tecla era Alt+Y; passa a ser Alt+D a partir da
  0.8. [Duplicados](duplicates.md)
- Arquivos Markdown abrem renderizados no visualizador. `T` exibe o código-fonte.
- O visualizador filtra linhas com expressão regular (`&`).
  [Filtrar linhas](filter.md)
- `*` em pasta montada via rclone solicita o ramo inteiro em uma única
  requisição.
- Olhar um repositório Git não executa nada que o repositório indique, exceto se
  a pasta constar em `git_trusted`. [Git](git.md)

## 0.5.0

**Mudança.** `-` na árvore libera o ramo da memória; ← apenas o fecha. `E`
abre o editor dentro da moldura do Xylem.

**Novidades.**

- Medidas de segurança para arquivos hostis: limites de descompressão,
  verificação de caminhos extraídos, caracteres de controle barrados antes do
  terminal. [Segurança](security.md)
- O visualizador quebra linhas (`W`), numera linhas (`#`), pula para uma linha
  (`g`), exibe arquivos `.gz`, `.xz`, `.zst` e `.bz2` descomprimidos e
  reconhece CP437, CP850, Windows-1252 e UTF-16.
- Ajuda em seis idiomas; `L` na ajuda alterna entre eles.
- Ctrl+S na árvore lista apenas os arquivos marcados de tudo o que foi lido.
- Opção Graph no menu Git.
- Ícones com Nerd Fonts, desativados por padrão.
- Pacotes `.deb` e `.rpm`.

## 0.4.0

**Novidades.**

- Tela de Uso: pastas e arquivos de um ramo ordenados pelo espaço que ocupam.
  A tecla era Alt+W; passa a ser Alt+U a partir da 0.8.
  [Uso do disco](usage.md)
- Alt+K Percent exibe a fatia percentual de cada diretório em relação ao
  diretório pai.
- Máquinas remotas via SSH, somente leitura nesta versão.
  [Máquinas remotas (SSH)](remote.md)
- Google Drive, S3 e outros serviços de armazenamento via rclone.
  [Armazenamento na nuvem (rclone)](cloud.md)
- Temas slate, graphite, daylight e vivid.
- `[editors]` no `config.toml` escolhe o editor pelo nome do arquivo, e `E`
  recusa arquivos binários que não possuem editor configurado.
- `xy --man` exibe a página de manual.

## 0.3.0 e anteriores

- 0.3.0: ajuda em F1 e página de manual; arquivos compactados 7z, tar.xz,
  tar.bz2 e tar.zst; modos de exibição por proprietário e tipo (Alt+F); exibição
  de ambos os arquivos em caso de conflito de cópia.
- 0.2.0: mudança do nome do programa de xt para Xylem, e do comando para `xy`.
  Exclusão para a lixeira e Oops, renomeação em lote com máscara e suporte à
  área de transferência.
- 0.1.0: primeira versão, lançada sob o nome xt.
