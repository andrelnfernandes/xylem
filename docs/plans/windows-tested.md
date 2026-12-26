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
  `platform::ctrl_alt_down` (`GetAsyncKeyState`), consultada a cada 50 ms enquanto a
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
