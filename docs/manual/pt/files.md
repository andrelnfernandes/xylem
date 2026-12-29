# A janela de arquivos

A janela de arquivos lista os arquivos do diretório sob o cursor da árvore, de
um ramo inteiro (`B`) ou de tudo o que foi lido (`S`). **Enter** volta para a
árvore, e **Esc** também (no diretório do arquivo selecionado).

## Navegação

| Tecla | O que faz |
|---|---|
| ↑ ↓ PgUp PgDn Home End | move o cursor |
| ← → | sobe e desce uma página (nos modos em colunas: arquivo anterior e próximo) |
| Backspace | mostra os arquivos do diretório pai |
| Shift+letra, 0–9 | próximo arquivo começando com essa letra ou dígito |
| Space | desce uma linha |

## Modos de exibição (Alt+F)

Alt+F alterna entre **nomes em várias colunas**, **nomes
e tamanhos em colunas**, **detalhes** (uma coluna com tamanho, data e
permissões, o padrão) e **nomes longos** (uma coluna, apenas nomes completos).

Antes dos nomes longos vêm mais dois modos:

- **owner** (dono): tamanho, `usuário:grupo` e permissões (no Windows, o dono
  e o grupo primário do arquivo; não exibido dentro de arquivos
  compactados);
- **type** (tipo): o que é cada arquivo, no espírito do comando `file` ("PNG
  image, 800 x 600", "ELF 64-bit executable", "python3 script", "Rust, UTF-8
  text"...), a partir dos primeiros bytes dos arquivos visíveis.

Nos modos em colunas, os arquivos vão da esquerda para a direita, ← → movem um
arquivo e ↑ ↓ uma linha; nomes com mais de 20 caracteres são truncados com `…`.
O modo inicial é `file_display` na [configuração](configuration.md).

## Autoview (F7)

Divide a tela entre a lista e o conteúdo do arquivo selecionado, que acompanha
o cursor. As teclas da janela de arquivos continuam funcionando (`T` marca, por
exemplo); Shift+↑ ↓ PgUp PgDn Home End rolam o conteúdo; `W` alterna a quebra
de linha automática, `#` alterna os números de linha; F7, Esc ou Enter saem.
Exibe o primeiro 1 MiB de cada arquivo (`V` exibe até 16 MiB).

## Abrir arquivos

- `V`: o [visualizador](viewer.md) (texto ou hexadecimal, com busca).
- `E`: o editor ([Edit](execute.md)).
- `O`: o programa padrão do sistema (`xdg-open`, `open` no macOS: imagens no
  visualizador de imagens, PDFs no leitor de PDF...), em segundo plano. Ctrl+O
  abre todos os arquivos marcados. Dentro de um arquivo compactado, o item é
  primeiro extraído para uma pasta temporária, excluída quando o Xylem fecha.
  Outro programa pode ser definido em `opener`.
- `P`: toca um arquivo de áudio ou um vídeo dentro da moldura do Xylem; Alt+P,
  um vídeo com o terminal inteiro ([Tocar áudio e vídeo](#tocar-áudio-e-vídeo)).
- Alt+F5: abre um [arquivo compactado](archives.md) como um diretório.

## Tocar áudio e vídeo

O Xylem não tem um player próprio. `P` entrega o arquivo a um, que roda dentro
da moldura do Xylem como um editor: a tela dele no meio, as teclas dele, e de
volta à lista ou ao visualizador quando ele termina.

- Um arquivo de áudio (`.mp3`, `.flac`, `.ogg`, `.opus`, `.m4a`, `.wav`, `.wma`,
  `.aac`, `.ape`, `.wv`, `.aiff`, `.mka`) vai para `mpv --no-video` quando o mpv
  está instalado. No mpv, Espaço pausa, ← e → voltam e avançam, `9` e `0`
  ajustam o volume, e `q` volta ao Xylem.
- Um vídeo (`.mp4`, `.m4v`, `.mkv`, `.webm`, `.mov`, `.avi`, `.wmv`, `.flv`,
  `.mpg`, `.mpeg`, `.ts`, `.ogv`, `.3gp`) vai para o mpv com `--vo=tct`: a imagem
  desenhada na moldura com meios blocos coloridos, dois pixels por célula, o
  bastante para ver o que é um vídeo. A linha de status do mpv fica desligada
  (`--really-quiet`), já que seria escrita por cima da imagem; a imagem mostra
  o tempo quando você avança, volta ou pausa.
- **Alt+P** toca um vídeo com o terminal inteiro: o Xylem deixa a tela para o
  mpv e volta quando ele termina. Num terminal que desenha imagens com o
  protocolo do Kitty (Kitty, Ghostty, WezTerm, com `pictures` ligado), o mpv
  desenha a imagem real (`--vo=kitty`); nos outros, os meios blocos, maiores.
  Alt+P sempre usa o mpv.
- **Ctrl+P** toca os arquivos de áudio e os vídeos marcados um após o outro,
  na ordem da lista, com o mpv na moldura: sem imagem quando todos são
  músicas, em meios blocos quando um deles é um vídeo. `<` e `>` vão ao
  arquivo anterior e ao próximo. Os outros arquivos marcados ficam de fora, e
  a mensagem diz quantos. Ctrl+P sempre usa o mpv e leva até 256 KB de
  caminhos por vez (30.000 bytes no Windows, cuja linha de comando é mais
  curta).
- `[players]` no [arquivo de configuração](configuration.md) dá a outros
  arquivos, ou aos mesmos, outro player para o `P`: padrões de nome e um
  comando, valendo o primeiro que casar, como em `[editors]`. O arquivo é
  acrescentado no fim.

  ```toml
  [players]
  "*.mid *.midi" = "timidity"
  "*.mp3" = "mpg123 -C"
  ```

- Sem o mpv e sem um padrão, `P` avisa; `O` abre o arquivo no programa do
  sistema.
- Só tocam arquivos do disco desta máquina: dentro de um arquivo compactado ou
  por SSH, use Copy antes.
- O comando roda sem shell, e o arquivo é passado pelo caminho inteiro, então
  um nome que começa com `-` não é lido como opção. O mpv também recebe
  `--ytdl=no` e `--load-unsafe-playlists=no` depois das opções do comando, e
  `--` antes do arquivo: uma playlist ou um nome que parece um endereço não o
  faz buscar nada.
- No visualizador, um arquivo de áudio ou um vídeo abre como uma página do que
  ele diz de si mesmo: título, artista, álbum, ano e duração (das tags de MP3,
  FLAC, Ogg, Opus e M4A), o tamanho da imagem e a duração de um vídeo (de MP4,
  M4V e MOV) e o tamanho do arquivo. `P` ali o toca, Alt+P toca um vídeo com o
  terminal inteiro, e `H` mostra os bytes dele. Na visão dos arquivos marcados
  (Ctrl+V), `P` vai para o arquivo anterior, como antes.
- O menu do clique direito de um arquivo de áudio ou de um vídeo tem **Play**.

## Caracteres de direção escondidos

Alguns caracteres invisíveis mudam a direção do texto, e por isso um nome pode parecer diferente do que realmente é (Trojan Source, CVE-2021-42574; por exemplo, `fatura\u{202E}fdp.sh` pode parecer um PDF inofensivo). O Xylem nunca os envia ao terminal: no nome eles aparecem marcados em vermelho, o rodapé avisa "Name has hidden bidirectional characters" quando o cursor está sobre um deles, e o `O` pede confirmação antes de abrir, mostrando o nome com os caracteres escritos como `\u{XXXX}`.

## A área de transferência

`Y` ou Ctrl+Insert copia o caminho do arquivo (na árvore, do diretório) para a
área de transferência; Ctrl+Y copia os caminhos dos arquivos marcados, um por
linha; `y` no visualizador copia o caminho do arquivo visualizado. Funciona via
SSH e tmux (OSC 52) e mantém a área de transferência após o Xylem fechar, no
X11 e no Wayland.

Alt+Y abre um menu das formas em que o caminho pode ser copiado, cada uma com o que
copiaria; um dígito, ou Enter na linha, copia:

| | Forma | O que é copiado |
|---|---|---|
| 1 | The whole path | o que `Y` copia |
| 2 | The name | `report.pdf` |
| 3 | The folder | a pasta em que o arquivo está |
| 4 | From the current folder | o caminho abaixo da pasta em que a janela está: num Branch, `2024/report.pdf` |
| 5 | In quotes, for a shell | o caminho como um argumento só de uma linha de comando: `'/data/it'\''s here.txt'` |
| 6 | As a `file://` address | `file:///data/a%20b.txt`, para um navegador ou um documento |

Com arquivos marcados, o menu tem as mesmas formas para todos eles sob letras
(`A`, `B`...): um caminho por linha, e entre aspas todos numa linha, separados por
espaços, prontos para vir depois de um comando.

As aspas são as simples de um shell do Unix, dentro das quais nada significa nada: um
arquivo cujo nome tem `$(...)`, um `;` ou uma quebra de linha continua sendo um
argumento só e não executa nada ao ser colado. No Windows são aspas duplas. Numa
janela de outra máquina o caminho entre aspas é o de lá, não há endereço `file://`, e
uma forma a mais copia o caminho naquela máquina sem `user@host:`. Dentro de um
arquivo compactado também não há endereço `file://`.

## Conferir um hash

`H` num arquivo confere-o contra um hash, para saber que um download chegou inteiro
e é o arquivo que quem o publica fez. Ele pede o hash:

- **Cole** e pressione Enter. Servem os dígitos sozinhos, em maiúsculas ou
  minúsculas, com um rótulo antes (`sha256:…`), ou a linha inteira de um arquivo de
  somas.
- **Enter sem digitar nada** procura um arquivo de somas ao lado do arquivo: um do
  arquivo só (`name.sha256`, `name.sha512`, `name.sha1`...), depois um da pasta
  (`SHA256SUMS`, `SHA512SUMS`, `CHECKSUMS`, `checksums.txt`...), e tira dele a linha
  deste arquivo.
- **Sem nenhum dos dois**, o SHA-256 do arquivo é mostrado e copiado para a área de
  transferência, para comparar a olho ou colar em outro lugar.

O tipo do hash sai do tamanho dele: SHA-256 (64 dígitos), SHA-512 (128), SHA-384,
SHA-224 e SHA-1 (40). A resposta diz `MATCHES` ou `DOES NOT MATCH`, contra o quê, e
o hash que o arquivo tem. O arquivo é lido em segundo plano: o rodapé mostra até
onde chegou, e `Esc` para.

MD5 é recusado, e uma conferência por SHA-1 vem com um aviso: um arquivo pode ser
feito de propósito para ter o MD5, ou o SHA-1, de outro, então eles distinguem um
download estragado de um inteiro, mas não um arquivo forjado do verdadeiro. Um
arquivo de somas protege só o tanto que a origem dele protege: um baixado do mesmo
lugar que o arquivo diz que o download está inteiro, não que o lugar era honesto.

O que é colado e o que um arquivo de somas traz são lidos como texto de fora: só
dígitos hexadecimais de um tamanho conhecido valem como hash, os nomes de um arquivo
de somas são só comparados com o nome do arquivo (nenhum é aberto nem seguido), e no
máximo 4 MiB dele são lidos. `H` funciona no disco desta máquina, não em outra
máquina nem dentro de um arquivo compactado; ali, `sha256()` numa
[consulta](sql.md) lê os arquivos.

## Outros comandos

| Tecla | O que faz |
|---|---|
| `T` / `U` | marca / desmarca o arquivo e desce ([marcações](tagging.md)) |
| `C` / `M` | [copia / move](copy-move.md) o arquivo |
| `D` ou Del | [exclui](delete.md) o arquivo (Shift+Del: permanentemente) |
| `R` | [renomeia](rename.md) o arquivo; Ctrl+R renomeia os marcados com máscara |
| `K` / `Ctrl+K` | [seeK](sql.md): encontra arquivos por palavras ou por uma condição SQL (pasta e subpastas / marcados) |
| `Alt+N` | [indexa](sql.md#um-índice) as palavras deste ramo, ou faz o [catálogo do disco](sql.md#um-catálogo-do-disco), para que o seeK responda na hora |
| `A` | [permissões](attributes.md) |
| `N` | [altera a data](attributes.md) |
| Alt+S | [ordena](sort.md) |
| Ctrl+S / Ctrl+V | [busca nos arquivos marcados / visualiza-os](search.md) |
| Ctrl+B | [Batch](execute.md): um script com uma linha por arquivo marcado |
| F5 / Ctrl+F5 | cria um [arquivo compactado](archives.md) com o arquivo / os marcados |
| Alt+I | Info: detalhes do arquivo ([informações](info.md)) |

Veja também: [a janela da árvore](tree.md), [as teclas em vigor](keys.md).
