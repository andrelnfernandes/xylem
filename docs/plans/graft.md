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
- Outro disco: recusado na etapa 1; desde a etapa 2, copia e apaga (abaixo).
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

## Etapa 2: outro disco (aprovada em 2026-12-20)

Pedido do autor: "o nosso graft ganha um copy para o destino e apaga na origem
quando se tratar de outro disco e nesse caso ele avisa que na verdade está
movendo de um disco para o outro".

### O que muda para quem usa

- No mesmo disco nada muda: um `rename`, a pergunta `Graft <nome> to <caminho>?`.
- Em outro disco, em vez de recusar, a pergunta é outra e diz o que vai
  acontecer: `Another disk: copy N files (tamanho) to <caminho> and delete the
  original?`. Com `Y`, o ramo é copiado e, só depois de a cópia estar inteira
  e conferida, o original é apagado.
- Vale também quando o `rename` devolve `EXDEV` com o mesmo dispositivo (bind
  mounts): cai na mesma pergunta.

### Tudo ou nada até o apagar

1. **Lista** do ramo lida do disco (não da memória da árvore): arquivos,
   links e pastas, sem seguir links. Recusa antes de começar se houver
   - arquivo especial (pipe, socket, dispositivo), que a cópia não sabe fazer;
   - outro disco montado dentro do ramo;
   - pasta que não dá para ler;
   - menos espaço livre no destino que o tamanho do ramo;
   - origem ou destino numa montagem de nuvem (rclone): cada leitura esperaria
     a rede com a tela parada.
2. **Cópia** para uma pasta temporária oculta ao lado do destino
   (`.<nome>.xy-<pid>.tmp`), criada com `create_dir` (falha se já existir),
   pelo motor de Copy que já existe: progresso, tempo restante, Esc cancela,
   permissões e data de cada arquivo, links copiados como links. O nome final
   só aparece com o ramo completo.
3. **Acerto**, com a cópia terminada sem erro: cria as pastas vazias, confere
   que cada arquivo está lá com o tamanho listado, lê o ramo de origem de novo
   e compara com a lista do passo 1 (nomes, tamanhos, datas). Depois dá às
   pastas as permissões e datas da origem e renomeia a temporária para o nome
   final, conferindo de novo que ele está livre.
4. **Apagar o original**, pelo motor do Prune: os arquivos e depois as pastas,
   as mais fundas primeiro, só o que estava na lista.

Qualquer falha ou cancelamento nos passos 2 e 3 desfaz a cópia (a temporária é
apagada, também pelo motor do Prune) e o original fica intacto. A partir do
passo 4 a cópia já está completa no destino: um erro ou um Esc ali deixa parte
do original no lugar, e a mensagem diz onde.

### Modelo de ameaça

- A origem pode mudar durante a cópia (outro processo, outra pessoa numa pasta
  compartilhada): a segunda leitura do passo 3 pega arquivo novo, apagado ou
  alterado antes de qualquer coisa ser apagada. Entre essa leitura e o fim do
  passo 4 sobra uma janela: um arquivo criado nela não é copiado, mas também
  não é apagado (só se apaga o que foi listado; a pasta dele não fica vazia e
  permanece, com erro relatado). Um arquivo alterado nela se perde.
- Nenhum link é seguido, na lista, na cópia, no desfazer ou no apagar. O motor
  de cópia já recusa escrever através de um link que ele mesmo criou.
- A temporária é criada por nós e só ela é apagada ao desfazer; se já existir
  algo com esse nome, o Graft para antes de copiar.
- Se o Xylem for morto no meio da cópia, a temporária fica no destino; o
  original está inteiro.

### O que a cópia não leva (diferença para o `rename`)

- Dono e grupo, atributos estendidos e ACLs: ficam os de quem copia. É o que o
  Move entre discos já faz.
- Hard links viram arquivos independentes (ocupam o espaço de cada um).
- A data das pastas é posta por melhor esforço (no Windows pode não ser).

### Testes

Um campo só de teste (`graft_other_disk`) faz o Graft tratar o destino como
outro disco, porque a pasta de teste fica num disco só. Cobertos: a cópia com
subpastas, pasta vazia, link, permissões e datas; o `N` na pergunta; um
arquivo que não dá para ler desfaz tudo; Esc no meio da cópia desfaz tudo;
arquivo especial recusa antes de começar. Não cobertos por teste: Esc no meio
do apagar, falta de espaço, origem alterada durante a cópia, e a cópia entre
dois discos de verdade (os testes fingem o outro disco).

## Fora desta etapa

- Mesclar com uma pasta que já existe no destino: continua recusado.
- Máquina remota (o SFTP tem `rename`; faltam as conferências do outro lado).
- Oops (Ctrl+Z) não desfaz um Graft; desfaz-se com outro Graft.
- As marcas dos arquivos do ramo se perdem, como no renomear de pasta.
- A lista do ramo é lida na hora, com a tela parada: num ramo de milhões de
  arquivos são alguns segundos antes da pergunta.
- Decisões que tomei sozinho, a confirmar com o autor: ler o destino como o
  `mv` (o XTree pede só a pasta-mãe), perguntar sempre antes de mover, copiar
  para uma temporária em vez de direto no nome final, e recusar arquivo
  especial e disco montado dentro do ramo em vez de pular.
