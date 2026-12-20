# A janela da árvore

A árvore mostra os diretórios que foram lidos para a memória (*logged*). A
janela de arquivos logo abaixo lista os arquivos do diretório sob o cursor.

## Navegação

| Tecla | O que faz |
|---|---|
| ↑ ↓ PgUp PgDn Home End | move o cursor |
| → ou `+` | lê o diretório, se ainda não foi lido, e o expande: os arquivos aparecem, e os subdiretórios são listados, ainda não lidos |
| ← | recolhe o diretório (ou vai para o diretório pai) |
| `-` | libera o ramo da memória: o que foi lido nele é descartado, com as marcas, e o diretório fica não lido |
| Backspace | vai para o diretório pai |
| Space | desce uma linha |
| Shift+letra, 0–9 | próximo diretório começando com essa letra ou dígito |
| `\` ou `/` | [Treespec](treespec.md): vai a um diretório digitando seu caminho |
| Enter ou Tab | vai para a janela de arquivos (Tab alterna janelas na [tela dividida](split.md)) |

Na árvore, um `+` no conector (`├─+`) indica um diretório recolhido que possui
subdiretórios, e um `?` (`├─?`), um diretório ainda não lido, do qual não se
sabe se tem subdiretórios.

## Leitura de diretórios (Log)

Um diretório só é lido quando você pede. Levar o cursor até um que não foi lido
mostra `Not logged` na janela de arquivos, e → ou `+` o lê. Na abertura, e com
`L`, a raiz é lida e expandida; os subdiretórios dela, não. Ir a um diretório
pelo caminho ([Treespec](treespec.md)) também o lê.

`*` lê e expande todo o ramo sob o cursor; durante uma leitura longa, o
progresso aparece no rodapé e `Esc` cancela. **F3** (ou F2) relê o diretório do
disco. O Xylem também monitora o diretório atual de cada janela e o relê sozinho
quando outro programa o altera (no máximo uma vez a cada meio segundo, após
qualquer operação em andamento); outros diretórios ainda precisam de F3.

`L` ([Log](treespec.md)) abre outro diretório na janela.

## Listas de arquivos

- `B` (Branch): os arquivos de todo o ramo, lendo-o primeiro.
- `S` (Showall): os arquivos de tudo o que já foi lido.
- Ctrl+S: Showall só dos arquivos marcados. Os
  arquivos desmarcados nele continuam na lista até ela ser relida (F3); sem
  nenhuma marca, voltam todos os arquivos.
- `F` ([Filespec](filespec.md)): quais arquivos são exibidos, por nome, data e tamanho.
- `W` ([uma condição SQL](sql.md#uma-condição-sql-w)): quais arquivos são exibidos, por uma condição sobre nome, tamanho, data, local e conteúdo; `Ctrl+W` sobre os marcados.
- `P` ([caixa de busca](sql.md#a-caixa-de-busca-p)): localiza arquivos lidos por palavras enquanto você digita, mostrando trechos; `Ctrl+P` sobre os marcados.
- `Alt+N` ([índice](sql.md#palavras-inteiras-prefixos-e-índice-words)): indexa as palavras dos arquivos lidos do ramo, para que `words()` em W responda na hora.

Em Branch e Showall, `\` vai para o diretório do arquivo selecionado. `B` de novo volta
para a lista do próprio diretório.

## Comandos na árvore

| Tecla | O que faz |
|---|---|
| `T` / `U` / `I` | marca / desmarca / inverte os arquivos do diretório ([marcações](tagging.md)) |
| `M` | cria um subdiretório |
| `R` | renomeia o diretório |
| `D` ou Del | exclui o diretório, se estiver vazio ([excluir](delete.md)) |
| Alt+L | Log aqui: faz deste diretório a raiz da árvore |
| Alt+G | [Graft](#graft): move o diretório, com tudo o que há nele, para outra pasta |
| Alt+P | Prune: exclui o diretório com tudo o que há nele |
| `O` ou Ctrl+Z | Oops: restaura o que foi enviado para a lixeira |
| `N` | altera a data do diretório ([datas](attributes.md)) |
| `C` / Alt+C | [Compara](compare.md) com a outra janela / todo o ramo |
| `A` | Avail: sistemas de arquivos montados ([informações](info.md)) |
| Alt+I | Info: detalhes do diretório |
| Alt+K | tamanhos, contagens de arquivos ou porcentagens ao lado de cada diretório |
| `Y` | copia o caminho do diretório para a área de transferência |
| `X` | [eXecute](execute.md): executa um comando do shell |
| Alt+X | o [terminal integrado](terminal.md) |
| F8 | [tela dividida](split.md) |
| F11 / Alt+B | [favoritos](bookmarks.md); Ctrl+B salva um |

## Graft

Alt+G move o diretório sob o cursor, com tudo o que há nele, para outro lugar: o ramo é cortado de onde está e enxertado onde você disser. Ele pede o destino, que F2 escolhe numa árvore e ↑ traz de volta dos lugares já usados, e o lê como o `mv` lê um:

- uma pasta que existe recebe o ramo dentro dela, com o mesmo nome: `core` enxertado em `~/projects/harbour` vira `~/projects/harbour/core`;
- um nome que nada tem ainda, numa pasta que existe, é o novo nome do ramo: `~/projects/harbour/base` move `core` para lá e o renomeia para `base`.

Um caminho relativo parte de ao lado do diretório, então `..` é um nível acima. Antes de mover qualquer coisa, o Xylem mostra o caminho que o ramo terá e espera o `Y`. Depois o cursor fica no ramo em seu novo lugar, quando esse lugar está na árvore.

O Graft é um único renomear, então leva o mesmo tempo para dez arquivos e para um milhão, e ou o ramo inteiro se move ou nada dele. Pela mesma razão só funciona dentro de um disco: um destino em outro é recusado, e nada é copiado. Para levar um ramo a outro disco, marque os arquivos dele (Ctrl+F7 marca o ramo) e mova-os com os caminhos (Alt+M).

Também é recusado quando o destino está dentro do próprio ramo (por um link também), quando o nome já está em uso lá (nada é substituído, nunca), na raiz da árvore, numa máquina remota e dentro de um arquivo compactado. As marcas dos arquivos do ramo se perdem, como ao renomear.

Veja também: [a janela de arquivos](files.md), [as teclas em vigor](keys.md).
