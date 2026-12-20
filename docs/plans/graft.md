# Graft (Alt+G): mover um ramo da árvore

Pedido do autor em 2026-12-20: mover `~/projetos/core` para
`~/projetos/harbour/core` sem sair do Xylem. Estava em "adiados por opção" no
BACKLOG e como "passo seguinte" em `alt-ctrl-semantics.md`.

## O que faz

Alt+G na árvore, sobre um diretório que não é a raiz, pede o destino e move o
diretório com tudo abaixo dele, num único `rename`.

1. Pedido `GRAFT directory <nome> to:`, com o histórico de lugares (o mesmo de
   Log, Copy e Move) e F2 para escolher a pasta numa árvore.
2. O destino é lido como o `mv` lê:
   - uma pasta que existe recebe o ramo dentro dela, com o mesmo nome;
   - um nome que ainda não existe, numa pasta que existe, é o novo nome do ramo.
   Caminho relativo parte da pasta ao lado do diretório (o pai dele), não do
   próprio diretório, que seria sempre "dentro de si mesmo".
3. Pergunta `Graft <nome> to <caminho final>?` antes de mover. É o que evita
   que um erro de digitação vire um novo nome sem o autor ver.
4. Depois: a árvore relê o pai antigo e o novo, as outras janelas também, o
   cursor vai para o ramo no lugar novo (se estiver nesta árvore) e a pasta de
   destino entra no histórico de lugares.

## Recusas

- A raiz da árvore.
- Dentro de si mesmo. A comparação é pelos caminhos reais (`canonicalize`) do
  pai antigo e do pai novo, então um link para o ramo, ou para uma pasta dele,
  também é recusado. O próprio diretório não é seguido: um link na árvore é
  movido como link.
- O lugar onde já está.
- Nome já em uso no destino (arquivo, pasta ou link): nada é substituído. É
  conferido de novo na hora do `rename`, porque a resposta à pergunta pode
  demorar.
- Pasta de destino que não existe ou não é pasta. O Graft não cria pastas.
- Outro disco: compara o dispositivo do diretório com o da pasta de destino
  antes de perguntar, e trata `EXDEV` do `rename` do mesmo jeito (subvolumes
  btrfs têm dispositivos diferentes e também recusam).
- Máquina remota e dentro de arquivo compactado (`refusal`).
- Destino com endereço de máquina remota.

## Modelo de ameaça

- Nada é lido do conteúdo do ramo: o Graft só usa nomes e metadados.
- Não substitui nada. O `rename` do sistema substitui uma pasta vazia sem
  avisar; a conferência dupla reduz a janela, mas não a fecha: entre a
  conferência e o `rename`, uma pasta vazia criada por outro processo com o
  mesmo nome seria substituída. Fechar de vez pede `renameat2` com
  `RENAME_NOREPLACE` (Linux) e o equivalente em cada sistema. Não feito.
- Como root, o pedido e a pergunta avisam, como os outros comandos que mudam
  arquivos.

## Fora desta etapa

- Outro disco: copiar o ramo e apagar a origem, com progresso, cancelamento e
  o que fazer se parar no meio. No manual, o caminho de hoje: marcar o ramo
  (Ctrl+F7) e mover com caminhos (Alt+M).
- Máquina remota (o SFTP tem `rename`; faltam as conferências do outro lado).
- Oops (Ctrl+Z) não desfaz um Graft; desfaz-se com outro Graft.
- As marcas dos arquivos do ramo se perdem, como no renomear de pasta.
- Decisões que tomei sozinho, a confirmar com o autor: ler o destino como o
  `mv` (o XTree pede só a pasta-mãe), perguntar sempre antes de mover, e
  recusar outro disco em vez de copiar.
