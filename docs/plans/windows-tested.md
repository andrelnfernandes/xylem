# Plano: o Windows deixa de ser "experimental"

Origem: em 2026-12-26, com uma VM Windows 11 nesta máquina (quickemu, QEMU/KVM), o
autor perguntou se dava para testar mais e parar de chamar a versão Windows de
experimental. Decisão do autor: escrever esta lista e fazer a rodada na VM.

## Por que o rótulo existe

O CI compila e roda a suíte no Windows, mas ninguém usou o Xylem lá. O primeiro dia na
VM mostrou a diferença:

- o menu do Explorer e o `xy ARQUIVO` funcionaram de primeira;
- Ctrl e Alt segurados não trocavam o menu. O crossterm descarta Ctrl, Alt e Shift
  sozinhos no Windows (`VK_SHIFT | VK_CONTROL | VK_MENU => None`), além das solturas,
  e `supports_keyboard_enhancement()` sempre devolve `false` lá. Correção:
  `platform::ctrl_alt_down` (`GetAsyncKeyState`), consultada a cada 16 ms (eram 50 ms; o autor notava o atraso) enquanto a
  janela tem o foco (`wait_event` em `src/lib.rs`). Esse tipo de falha só aparece
  quando alguém usa o programa no Windows.

## O ambiente

- Windows 11 Pro 25H2, em inglês, sem ativação, numa conta local de administrador
  ("Quickemu"). O teclado é ABNT2, com US como segundo layout.
- `~/VMs/windows-11-English-United-States.conf`, no quickemu. A automação passa pelo
  monitor do QEMU (`~/.cache/xt-dev/vm.py`: `shot`, `cmd`, `type`).
- O `xy.exe` é compilado aqui (`--target x86_64-pc-windows-gnu`,
  `CARGO_TARGET_DIR=~/.cache/xt-dev/target-win`). Ele vai para a VM num ISO trocado no
  drive `ide0-cd0` e é copiado para `C:\Tools\Xylem`.
- Os terminais testados: o Windows Terminal (o padrão do Windows 11) e o console
  clássico (conhost, `conhost.exe cmd`).

## A lista

Cada item passa no Windows Terminal. Os itens com **(C)** também passam no console
clássico.

### Teclado e tela

1. **(C)** Ctrl e Alt segurados trocam o rodapé para CTRL e ALT, e o menu volta ao
   soltar. AltGr (Ctrl+Alt) não mostra menu. Trocar de janela com a tecla segurada não
   deixa o menu preso. F4 e F9 continuam funcionando.
   - 2026-12-26, Windows Terminal e conhost: Ctrl mostra CTRL, Alt mostra ALT, e
     soltar volta a DIR (teclas seguradas pelo `sendkey … 2000` do QEMU, com capturas
     a cada 0,5 s). Falta conferir no teclado de verdade: o AltGr do ABNT2 e a troca
     de janela com a tecla segurada. Pelo QEMU, Ctrl+Alt deu resultados diferentes
     conforme a ordem das teclas, então não serve de prova.
2. **(C)** Letras com acento e teclas mortas do ABNT2 em prompts (`~a`, `'e`, `ç`), no
   Filespec e na busca aproximada.
3. **(C)** Redimensionar a janela: o layout se ajusta, inclusive com o rodapé estreito.
4. Mouse, com a opção ligada: clique, roda e duplo clique na árvore e na lista.
5. Ícones (Nerd Fonts), se a fonte estiver instalada. Sem a fonte, a opção desligada
   não mostra lixo.
6. Os temas, inclusive `tropical`, `forest` e `ocean`, no Windows Terminal (cores de
   24 bits) e no conhost.
   - 2026-12-26, conhost: a barra de uso do disco mostra um caractere sem glifo (uma
     caixa com `?`) na ponta da parte cheia. A fonte padrão do conhost não tem esse
     caractere. No Windows Terminal ele aparece normalmente.

### Arquivos

7. Atributos (`A`): `RA` define exatamente R e A, `+H -A` liga e desliga, e a lista
   mostra `r-sa`.
8. Ocultos: o atributo H esconde e mostra. Um nome com ponto no começo é um nome
   comum.
9. Copiar, mover, renomear e apagar: nomes com espaço, acento, emoji e caminho com
   mais de 260 caracteres. Também para outro drive (um pendrive virtual) e de arquivo
   somente leitura (apagar remove, como o `rm`).
10. Links simbólicos e junções: mostrados como link. Copiar sem o Modo de
    Desenvolvedor dá uma mensagem clara, e com ele funciona.
11. A lixeira, se o Windows tiver uma para o Xylem (Oops e Delete).
12. Pastas sem permissão (`C:\System Volume Information`): aparecem com `?` e não
    travam o log.
13. Atualização automática: um arquivo criado pelo Explorer aparece sem F3.

### Programas

14. eXecute e Edit pelo `cmd`: nomes com espaço, `&`, `^` e `%NAME%` (documentado: o
    `cmd` expande). O notepad é o editor padrão.
15. `O` abre com o programa associado (`start`).
16. Ctrl+B: `xy-batch.bat` começa com `@echo off` e roda.
17. Terminal embutido (Alt+X), com `cmd`: entra na pasta da árvore, digita, sai. Os
    acentos do ABNT2 chegam ao `cmd`.
18. Alt+Q no PowerShell, seguindo [quit.md](../manual/quit.md): o shell termina na
    pasta escolhida.
19. O seletor: `xy --chooser-file out.txt`, Enter escolhe, e o arquivo tem os caminhos
    com `\`.

### Visualizador e o resto

20. O visualizador: texto UTF-8 e UTF-16 com BOM (comum no Windows), finais de linha
    CRLF, binário, imagem e PDF.
21. Arquivos compactados: abrir zip, 7z e tar.xz, e extrair para uma pasta com acento.
22. Git: instalar o Git for Windows na VM e ver o status na árvore e na lista.
23. Configuração em `%APPDATA%\xylem\config.toml` e histórico em
    `%LOCALAPPDATA%\xylem\`: são criados, lidos e sobrevivem a reiniciar o Xylem.
24. F1 e a ajuda em português (`--lang pt` ou a configuração).
25. O menu do Explorer: os testes de 2026-12-26 passaram (pasta, fundo da pasta, drive,
    arquivo com espaço, `-Uninstall`), no PowerShell 5.1.

### Pequenos incômodos

Pedido do autor em 2026-12-26: as coisas pequenas que um usuário real nota logo. Um
prompt que já vem preenchido quando o esperado era vazio, ou o contrário. O cursor no
lugar errado. Um valor padrão que precisa ser apagado antes de digitar. Nada disso
quebra um teste automático, mas incomoda todo dia.

Em cada prompt, anote o que aparece ao abrir e compare com o esperado:

- **o texto inicial:** vazio, o valor atual ou o último valor usado;
- **o cursor:** no fim, no começo ou com o texto selecionado;
- **a primeira tecla:** substitui o texto inicial ou acrescenta a ele (o costume do
  XTree e do ZTree é substituir);
- **Home, End, Ctrl+Esquerda e Ctrl+Direita;** colar com Ctrl+V e com o botão direito
  do Windows Terminal;
- **o histórico com a seta para cima:** traz o último valor deste prompt, e não o de
  outro;
- **Esc** cancela sem mudar nada, e **Enter** com o campo vazio faz o que o rodapé
  promete ou dá uma mensagem clara;
- **caminhos:** aceitam `\` e `/`, aspas em volta (como o Explorer copia com "Copy as
  path") e `C:` sem barra.

Os prompts, com o esperado. Quando o observado for outro, decida se a regra está
errada ou se o Xylem está errado:

| Tecla | Prompt | Esperado ao abrir |
|---|---|---|
| R | renomear arquivo ou pasta | o nome atual, o cursor antes da extensão |
| Ctrl+R | renomear marcados com máscara | a última máscara, ou `*.*` |
| C, M | destino de cópia e movimento | a pasta da outra janela (F8) ou o último destino |
| Alt+C, Alt+M | destino com caminhos | igual a C e M |
| Ctrl+C, Ctrl+M | destino dos marcados | igual a C e M |
| Makedir | nova pasta | vazio |
| New date | data e hora | a data do arquivo, no formato que o prompt aceita |
| A | atributos | os atributos atuais (`RA`) |
| F | Filespec | o Filespec atual |
| \ ou / | Treespec | vazio; F2 põe a pasta atual, ↑ o histórico (mudado em 2026-12-26, pedido do autor) |
| W, Ctrl+W | condição SQL | a última condição |
| \| | busca aproximada | vazio |
| X | eXecute | vazio, com o histórico na seta para cima |
| Ctrl+B | arquivo de lote | `xy-batch.bat` |
| L | Log | vazio; F2 escolhe numa árvore, ↑ o histórico (já era assim) |
| Alt+G | Graft | a pasta atual |
| H | hash | vazio, pronto para colar |
| Alt+C (comparar), Compare | comparar com | a pasta da outra janela |
| Alt+F5 | criar arquivo compactado | o nome do arquivo ou da pasta, com extensão |
| B, Alt+B | marcador | vazio para o nome, a lista para pular |
| Duplicates | exportar a lista | um nome de arquivo padrão na pasta atual |
| no visualizador | ir para a linha, filtro SQL, lote | vazio, a última condição, `xy-batch.bat` |
| ao abrir PDF ou ssh | senha | vazio, com o texto mascarado |

As teclas da tabela vêm dos menus e podem estar desatualizadas: confira cada uma no
rodapé ao testar. Valem também no Linux, mas o teste é aqui porque é onde ninguém usou
o programa.

## Como registrar

Ao lado de cada item vai o resultado, a data e o terminal: passou, ou o defeito e o
commit que o corrigiu. Um defeito vira um teste automatizado quando der para testar
fora do Windows: a regra fica numa função pura, como `App::held_menu`.

## Quando trocar o texto

Com a lista passando, troque "experimental" por uma frase que diga o que foi coberto,
algo como "testado no Windows 11, no Windows Terminal e no console clássico":

- [README.md](../../README.md) (linhas 43 e 400) e
  [README.pt-BR.md](../../README.pt-BR.md) (44 e 407);
- `comparison.md` nas 6 línguas;
- o início de `windows.md` nas 6 línguas ("expect rough edges");
- uma linha em `releases.md` e nas notas da versão.

## O que fica de fora

- Windows 10, Windows em ARM e PCs reais: a VM é um Windows 11 x86-64.
- O uso diário. Uma rodada acha o óbvio, não o que aparece depois de semanas. Por isso
  o texto diz "testado", não "suporte completo".

## Rodada de 2026-12-26 (Windows Terminal, salvo onde diz conhost)

`xy.exe` deste branch, compilado aqui; arquivos de teste em `C:\T` (nomes com
acento, emoji, `&`, `^` e `%`, UTF-16 com BOM, CRLF, CSV, PNG, PDF, zip, 7z e
tar.xz).

### Passaram

- 1: Ctrl e Alt segurados (Windows Terminal e conhost).
- 2: é, ã e ç pelas teclas mortas do ABNT2, no Filespec.
- 3: maximizar a janela ajusta o layout.
- 7: `A` com `AR` (fica `-r--a`) e `+H -A` (fica `--h--`).
- 9: copiar para uma pasta com acento, pelo F2 do prompt; copiar um link
  simbólico (continua link); apagar um arquivo somente leitura.
- 10: link simbólico de arquivo, de pasta e junção aparecem como link (`@`,
  `l`).
- 11: lixeira e Oops (depois da correção abaixo).
- 12: `System Volume Information` aparece com `?` e não trava.
- 13: um arquivo criado pelo PowerShell aparece sem F3.
- 14: eXecute com nome acentuado; `%PATH%` no nome é expandido pelo `cmd`,
  como o `windows.md` avisa.
- 15: `O` abre pelo programa associado (o Windows pergunta qual, para `.csv`).
- 17: terminal embutido (depois da correção abaixo), com acentos e emoji.
- 18: Alt+Q no PowerShell, com a função do `quit.md`, para uma pasta com
  acento.
- 19: `--chooser-file`: saída 0, caminho com `\` e acento.
- 20: UTF-16LE com acentos e japonês; PNG desenhado; PDF só com imagem avisa
  e mostra as páginas com `T`.
- 21: zip aberto com Alt+F5 e um arquivo extraído dele.
- 23: `config.toml` em `%APPDATA%\xylem` e `history.toml` em
  `%LOCALAPPDATA%\xylem`.
- 25: menu do Explorer (rodada anterior).

### Defeitos achados e corrigidos

- **Terminal embutido e editor no quadro vazios.** O `portable-pty` abre o
  ConPTY com `PSEUDOCONSOLE_INHERIT_CURSOR`, e o ConPTY pergunta onde está o
  cursor (`ESC [ 6 n`) antes de escrever qualquer coisa. O `vt100` não
  responde, e o `cmd` esperava para sempre. Agora a leitura conta as
  perguntas (`CursorQueries`) e `take_dirty` responde `ESC [ linha ; coluna R`.
- **Oops não achava o arquivo na Lixeira.** Com o Explorer ocultando as
  extensões (o padrão), a crate `trash` 5.2.9 dava `crlf` para `crlf.txt`. A
  5.4.2 lê `PKEY_FileName`. A atualização traz `jiff` (datas).
- **Nome com emoji ou letras CJK desalinhava a linha.** `fit` e `fit_tail`
  contavam caracteres, não colunas; agora usam `unicode-width`. Também no
  Linux.
- **"1 files"** nas mensagens de Attributes, Permissions, da compactação e do
  índice.
- **Rodapé do terminal no Windows** prometia o `cd` seguido pela árvore e o
  `$XY_TAGGED`, que não existem lá.
- **Filespec abria com `*`**: digitar `*.txt` dava `**.txt`. Agora abre vazio,
  F2 traz o atual, Enter sozinho é `*`.
- **Treespec**: o rodapé não mostrava o F2.

### Incômodos para decidir

- **Rename** abre com o nome e o cursor no fim, depois da extensão. O Explorer
  seleciona só o nome. Proposta: cursor antes da extensão.
- **New date** abre com a data do arquivo, e a digitação se soma a ela. Abrir
  vazio (F2 traz a data atual) ou a primeira tecla substituir o texto?
- **Attributes** abre com os atributos atuais e soma (`A` + `R` = `AR`). Aqui
  somar faz sentido, mas é diferente dos outros prompts.
- **Delete → Trash** pergunta duas vezes: a primeira pergunta oferece Trash e
  a segunda confirma "MOVE … to trash?".
- **Tab não completa caminhos** nos prompts de destino (Copy, Move, Log): uma
  pasta com acento precisa ser digitada inteira ou escolhida com F2.
- **F2 no prompt de destino descarta o que foi digitado** e abre a árvore na
  raiz, não no caminho digitado.
- **F5 (criar compactado)** sugere `arquivo.zip.tar.gz` para um zip.
- **V numa junção** diz "Access is denied (os error 5)", o erro cru do sistema.
- **Barra de disco no conhost**: caractere sem glifo (item 6).

### Não testado ainda

4 (mouse), 5 (ícones; falta a fonte), 6 (temas, só o atual), 8 (esconder os
ocultos), 16 (Ctrl+B), 22 (Git; falta instalar o Git for Windows), 24 (ajuda
em português), a lista inteira no conhost e os prompts que faltam da tabela.

### Decisões do autor (2026-12-26)

| Incômodo | Decisão |
|---|---|
| Rename | o cursor abre antes da extensão |
| New date | abre com a data e hora **atuais** (do relógio, como o autor lembra do XTree e do ZTree), não a do arquivo; enquanto o texto não foi mexido, o primeiro Backspace apaga tudo e a primeira tecla digitada substitui tudo; setas, Home e End passam a editar a data oferecida (revisto pelo autor no mesmo dia; antes: abrir vazio) |
| Delete → Trash | Trash na primeira pergunta já move para a lixeira, sem a segunda pergunta |
| Tab nos destinos (Copy, Move, Log) | completa o nome da pasta como no Treespec; Tabs seguidos passam pelas próximas pastas do mesmo nível |
| F2 no destino | a árvore abre na pasta digitada (ou na mais próxima que existir); Esc volta com o texto intacto |
| F5, criar compactado | abre vazio; F2 traz o nome sugerido |
| V num link para pasta ou junção | vai para a pasta de destino na árvore |
| Attributes | fica como está: abre com os atuais e soma |

Feito e conferido na VM em 2026-12-26 (Windows Terminal): New date com a
hora do relógio destacada, e a primeira tecla substitui; Rename com o cursor
antes de `.txt`; Tab completa `pa` → `Pasta com acentuação`; F2 com `Pas`
abre a árvore nessa pasta, mostra o texto digitado, e Esc o mantém; F5 abre
vazio e F2 traz `C:\T\utf16.txt.tar.gz`; Trash na primeira pergunta manda
direto; V na junção vai a `C:\T\downloads`; Filespec vazio com "F2 current".
O cursor do prompt agora é posto por colunas, não por caracteres (uma letra
larga antes dele o deslocava).

## Segunda rodada de 2026-12-26

### Passaram

- 6: `tropical`, `forest` e `ocean` no Windows Terminal. Como administrador
  as bordas ficam vermelhas de propósito (o aviso de root); as cores sem
  elevação ficam para o autor (item 6 da lista abaixo).
- 8: com `show_hidden = false`, o arquivo com atributo H some da lista.
- 16: Ctrl+B escreve `@echo off` e uma linha por arquivo marcado.
- 24: `help_language = "pt"` abre a ajuda em português.
- Caminho de mais de 300 caracteres: V, cópia para fora e lixeira funcionam.
- Console clássico (conhost): barra de disco, imagem (o conhost do Windows 11
  desenha sixel), terminal embutido, Ctrl e Alt segurados.
- Prompts da tabela: Hash, Alt+C, Ctrl+C e Graft abrem vazios, com histórico
  e F2; sem marcadores, `'` abre o "SET BOOKMARK".

### Defeitos achados e corrigidos

- **Barra de disco no conhost** com caixa `?`: a Consolas não tem os oitavos
  de bloco. Sem `WT_SESSION` no Windows, as barras vão por meios blocos (`▌`,
  `▄`), em `usage::fine_blocks`.
- **Ctrl+R** abria com `*.*` e somava o que se digitava; agora `*.*` é
  oferecido (a primeira tecla substitui). E dizia "RENAME 1 tagged files":
  agora diz o nome do arquivo.
- **Caminho do lote (Ctrl+B)** também é oferecido: Enter aceita, digitar
  substitui.
- **`%` de um nome num `.bat`**: o `cmd` expande `%PATH%` mesmo entre aspas.
  Num script `.bat`/`.cmd`, o `%` vindo de um nome agora é escrito `%%`
  (`shell::batch_script_line`).

### Lixeira com caminho longo

A Lixeira do Windows não guarda o local original de um caminho com 260
caracteres ou mais: o item fica lá com o local vazio, e nem o Oops nem o
Explorer o devolvem. Decisão do autor: avisar, o que o Explorer não faz. A
pergunta da lixeira diz "The path has 260 characters or more: the Recycle Bin
keeps it but cannot put it back, nor can Oops", e o T da pergunta de exclusão
permanente passa a perguntar em vez de agir na hora
(`platform::trash_warning`). Conferido na VM.

Detalhe visual ainda aberto: com a raiz da árvore num caminho de mais de 260
caracteres, ela aparece com o prefixo `\\?\` (o `dunce` não o tira quando o
caminho é longo demais para a forma comum).

## Ctrl e Alt: o atraso que ainda se nota (2026-12-26)

Com a consulta a cada 16 ms ficou melhor, mas o autor ainda nota o atraso,
mais ao soltar a tecla. A causa é o crossterm: no Windows ele descarta Ctrl,
Alt e as solturas, e `supports_keyboard_enhancement()` devolve sempre
`false`, então `REPORT_EVENT_TYPES` não é atendido lá. Decisão do autor:
manter assim. Se usuários de Windows reclamarem, ele abre um pedido no
crossterm para entregar esses eventos quando o programa pede
`REPORT_EVENT_TYPES`; com isso, o caminho do kitty serviria também no Windows
e a consulta sairia.

## Para o autor testar (o que a automação pelo QEMU não cobre bem)

Na VM ou num Windows de verdade, com o `xy.exe` deste branch. Ao lado de cada
item: o resultado e o que incomodou, mesmo que pequeno.

1. **AltGr do ABNT2.** Com o layout PTB2 (Win+Espaço), digite `/`, `?` e `°`
   (AltGr+Q, AltGr+W, AltGr+E) no Filespec e no Rename. Esperado: o caractere
   entra e nenhum menu CTRL ou ALT pisca.
2. **Alt+Tab com Alt segurado.** Segure Alt no Xylem (aparece ALT), troque de
   janela com Alt+Tab e volte. Esperado: o menu não fica preso em ALT.
3. **Acentos de verdade.** Digite nomes com ã, é, ç, ü no Rename, no Makedir e
   no Filespec, com as teclas mortas do teclado físico.
4. **Mouse.** Ligue o mouse (F12, página 2) e teste clique, duplo clique, roda
   e o menu do botão direito na árvore, na lista e no visualizador.
5. **Ícones.** Instale uma Nerd Font no Windows Terminal (por exemplo,
   CaskaydiaCove Nerd Font), ligue os ícones no F12 e veja a árvore e a lista.
6. **Cores sem administrador.** Num PowerShell sem elevação (sem o selo
   `ADMIN`), veja os temas `tropical`, `forest`, `ocean` e o padrão. Como
   administrador as bordas ficam vermelhas de propósito.
7. **Outro disco.** Com um pendrive ou um segundo disco: copie e mova uma
   pasta grande (alguns GB) de C: para lá e de volta. Veja a velocidade, o
   tempo que falta e o Esc no meio da cópia.
8. **Rede.** Num compartilhamento SMB (`\\servidor\pasta` ou uma letra
   mapeada): Log, F3, V num arquivo grande e uma cópia. Esperado: as teclas
   não travam enquanto a rede responde.
9. **OneDrive.** Na pasta do OneDrive com arquivos só na nuvem: a lista não
   deve baixar nada só por mostrar; V baixa o arquivo.
10. **Git.** Instale o Git for Windows e abra um repositório: o status na
    árvore e na lista, e o Ctrl+G.
11. **Editores.** `E` com o notepad (padrão) e com outro editor configurado,
    por exemplo `code -w %f` no F12. Esperado: o Xylem espera o editor fechar
    e relê o arquivo.
12. **Área de transferência.** Alt+Y copia o caminho; cole no Explorer e no
    PowerShell. Cole um caminho num prompt com Ctrl+V e com o botão direito do
    Windows Terminal.
13. **Compactados.** Crie um zip com F5 e abra no Explorer; abra um 7z e um
    tar.xz com Alt+F5 e extraia uma pasta para outro disco.
14. **Pasta do usuário.** Log em `C:\Users\<você>` com os ocultos escondidos e
    mostrados (F12): AppData, NTUSER.DAT, as junções antigas como
    "Application Data".
15. **Janela estreita e zoom.** F8 (tela dividida) numa janela pequena, e
    Ctrl+= / Ctrl+- no Windows Terminal: nada cortado de forma estranha.
16. **A ajuda em português.** Leia algumas páginas (F1) procurando frases
    estranhas ou traduções erradas.
17. **Uso de um dia.** Use o Xylem no lugar do Explorer por algumas horas e
    anote cada coisa que incomodar.
