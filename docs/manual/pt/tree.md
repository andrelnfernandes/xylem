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
| Enter ou Tab | vai para a janela de arquivos, lendo antes o diretório se ele ainda não foi lido, como faz → (Tab alterna janelas na [tela dividida](split.md)) |

Na árvore, um `+` no conector (`├─+`) indica um diretório recolhido que possui
subdiretórios, e um `?` (`├─?`), um diretório ainda não lido, do qual não se
sabe se tem subdiretórios.

## Leitura de diretórios (Log)

Um diretório só é lido quando você pede. Levar o cursor até um que não foi lido
mostra `Not logged` na janela de arquivos, e →, `+` ou Enter o lê. Na abertura, e com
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

Dentro de um disco, o Graft é um único renomear: leva o mesmo tempo para dez arquivos e para um milhão, e ou o ramo inteiro se move ou nada dele.

É recusado quando o destino está dentro do próprio ramo (por um link também), quando o nome já está em uso lá (nada é substituído, nunca, e duas pastas nunca são mescladas), na raiz da árvore, numa máquina remota e dentro de um arquivo compactado. As marcas dos arquivos do ramo se perdem, como ao renomear.

### Para outro disco

Um renomear não alcança outro disco, então ali o Graft copia o ramo e depois exclui o original. A pergunta diz isso antes de qualquer coisa começar:

```
Another disk: copy 1,204 files (3.1 GiB) to /mnt/data/core and delete the original?
```

Com `Y`, os passos são estes, e a linha de progresso diz qual está em andamento:

1. O ramo é copiado para uma pasta oculta ao lado do destino (`.core.xy-<número>.tmp`), com as permissões e a data de cada arquivo; links são copiados como links. Esc interrompe.
2. Com tudo copiado, cada arquivo é conferido e o original é lido de novo: se algo nele mudou nesse meio-tempo, o Graft para. Então a pasta oculta recebe o nome do ramo.
3. Só então o original é excluído.

Se a cópia falha ou é interrompida (passos 1 e 2), o que foi copiado é excluído e o ramo fica onde estava, inteiro: `Graft stopped, nothing was moved`, e o motivo. A partir do passo 3 a cópia está completa no destino; um erro ou um Esc ali deixa parte do original no lugar, e a mensagem diz onde.

Antes de perguntar, o Graft recusa um ramo que não conseguiria copiar inteiro: um que tenha um pipe, um socket ou um dispositivo, que tenha outro disco montado dentro, que tenha uma pasta que não dá para ler, que seja maior que o espaço livre no destino, ou que esteja numa montagem de nuvem (rclone), onde é melhor mover os arquivos com Alt+M.

Uma cópia não é um renomear no que ela preserva. O dono e o grupo dos arquivos passam a ser os seus, atributos estendidos e ACLs não são copiados, e arquivos que eram hard links uns dos outros viram arquivos separados. Se o Xylem for morto durante a cópia, a pasta oculta fica no destino, e o original está inteiro.

### Graft ou Move

O [Move](copy-move.md) pega arquivos, nunca um diretório: uma pasta vai para outro lugar ou inteira, pelo Graft, ou arquivo por arquivo, por um Move dos arquivos que há nela.

| | Graft (Alt+G) | Move com caminhos (Alt+M) |
|---|---|---|
| O que se move | o próprio diretório, com tudo o que há nele | os arquivos marcados; as pastas deles são criadas de novo no destino |
| Outro disco | copia o ramo inteiro, confere e depois exclui o original | copia cada arquivo e o exclui em seguida |
| Interrompido no meio, para outro disco | nada se moveu: a cópia é desfeita | os arquivos feitos estão no destino, o resto onde estava |
| Um nome em uso no destino | recusado: nada é mesclado | pergunta, arquivo por arquivo, o que fazer |
| O que fica para trás | nada | as pastas, agora vazias |
| Arquivos não lidos, pastas vazias | vão junto | ficam: só os arquivos marcados se movem |

O Graft basta sempre que o ramo vai inteiro para um lugar onde nada tem o nome dele, no mesmo disco ou em outro. O Move é necessário para mesclar o ramo com uma pasta que já existe, ou para levar só alguns dos arquivos dele: marque-os (Ctrl+F7 marca o ramo, depois de `*` tê-lo lido inteiro), mova-os com os caminhos (Alt+M), e depois remova as pastas que ficaram vazias com o Prune (Alt+P), que também exclui qualquer arquivo que não tenha sido movido: olhe o ramo antes.

Veja também: [a janela de arquivos](files.md), [as teclas em vigor](keys.md).
