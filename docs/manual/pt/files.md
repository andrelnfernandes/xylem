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

- **owner** (dono): tamanho, `usuário:grupo` e permissões (não exibido no
  Windows nem dentro de arquivos compactados);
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
- Alt+F5: abre um [arquivo compactado](archives.md) como um diretório.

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
| `W` / `Ctrl+W` | filtra por [condição SQL](sql.md#uma-condição-sql-w) (lista / marcados) |
| `P` / `Ctrl+P` | [caixa de busca](sql.md#a-caixa-de-busca-p): localiza arquivos por palavras enquanto você digita |
| `Alt+N` | [indexa](sql.md#palavras-inteiras-prefixos-e-índice-words) este ramo, para o words() no W e na caixa de busca |
| `A` | [permissões](attributes.md) |
| `N` | [altera a data](attributes.md) |
| Alt+S | [ordena](sort.md) |
| Ctrl+S / Ctrl+V | [busca nos arquivos marcados / visualiza-os](search.md) |
| Ctrl+B | [Batch](execute.md): um script com uma linha por arquivo marcado |
| F5 / Ctrl+F5 | cria um [arquivo compactado](archives.md) com o arquivo / os marcados |
| Alt+I | Info: detalhes do arquivo ([informações](info.md)) |

Veja também: [a janela da árvore](tree.md), [as teclas em vigor](keys.md).
