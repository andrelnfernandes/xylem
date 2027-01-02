# Windows

O Xylem também compila para Windows (Windows Terminal ou o console clássico).
Ele passa nos testes automatizados lá, mas ainda não foi usado no dia a dia,
então espere algumas arestas. O que muda:

- **Atributos** (`A`) edita R, H, S e A: `RA` define
  exatamente esses, `+H -A` ativa ou desativa alguns. A lista de arquivos os
  exibe como `r-sa`.
- Arquivos e diretórios **ocultos** são aqueles com o atributo H (um nome
  começando com ponto é um nome comum).
- **eXecute** e **Edit** passam pelo `cmd`, com os nomes entre aspas duplas. Um
  `%NOME%` dentro de um nome de arquivo ainda é expandido pelo `cmd`.
- O editor padrão é `notepad`, `O` usa `start` e Ctrl+B sugere `xy-batch.bat`
  (começando com `@echo off`).
- Excluir um arquivo somente leitura o exclui, assim como `rm` faz no Linux.
- Copiar links simbólicos exige o Modo de Desenvolvedor ou privilégios de
  administrador.
- O modo de exibição de dono (Alt+F), e `owner` e `group_name` no seeK, dão o
  dono e o grupo primário do descritor de segurança do arquivo, pelo nome da
  conta sem o domínio (`Administrators:None`). Uma conta apagada depois
  aparece como o seu SID, como no Explorer (`S-1-5-21-…-1001`).
- Configuração em `%APPDATA%\xylem\config.toml`, histórico em
  `%LOCALAPPDATA%\xylem\`.
- O terminal integrado (Alt+X) executa `cmd` (`%COMSPEC%`). Entrar nele ainda
  leva o shell para o diretório da árvore, mas a árvore não acompanha os `cd`s
  do shell, e não há `$XY_TAGGED`.

Para usar Alt+Q no PowerShell, veja [sair](quit.md).

## Figuras

No Windows Terminal 1.22 ou mais novo, imagens, páginas de PDF, quadrinhos e livros em páginas são desenhados com os pixels da tela, por Sixel: 256 cores por figura, em células que o terminal toma como de 10 por 20 pixels e estica para a sua fonte, de modo que uma página se lê, mas fica menos nítida que no Kitty do Linux. O Noctty, um terminal feito sobre o núcleo do Ghostty, tem o protocolo do Kitty, com todas as cores; ele só desenha figuras com OpenGL 4.3 (que a maioria das máquinas virtuais e a Área de Trabalho Remota não têm). O console clássico, e um terminal sobre um ConPTY mais antigo, mostram meios blocos. `xy --graphics` mostra o que o terminal respondeu. Veja [Imagens](viewer.md#imagens).

## O menu do Explorer

O `explorer-menu.ps1`, ao lado do `xy.exe` no zip da versão, acrescenta **Open
with Xylem** ao menu do botão direito do Explorer. Numa pasta, no espaço vazio
de uma pasta e numa unidade, abre essa pasta como a raiz da árvore; num
arquivo, a pasta dele com o cursor no arquivo. Ele muda só a sua parte do
registro (`HKCU\Software\Classes`), e assim não precisa de administrador:

```
powershell -ExecutionPolicy Bypass -File explorer-menu.ps1
```

No Windows 11 a entrada fica em **Mostrar mais opções**. `-Uninstall` a
remove, e `-Path` aponta um `xy.exe` que está em outro lugar; sem ele, o script
usa o que está ao seu lado, senão o do `PATH`. Rode-o de novo depois de mover
o `xy.exe`.

## Figuras: o Noctty

O Windows Terminal desenha imagens, quadrinhos e páginas de PDF por Sixel,
com 256 cores por figura, e o console clássico em meios blocos (veja
[o visualizador](viewer.md#imagens)). O [Noctty](https://noctty.com), um
terminal para Windows feito sobre o Ghostty, desenha-os com todos os pixels e
todas as cores, como o Ghostty faz no Linux e no macOS. Não há
nada a configurar: o Xylem pergunta ao terminal o que ele tem, e a página de
informações (`?`) diz, em Pictures, `the terminal's graphics (Ghostty,
compressed)`.

O Scoop instala o Noctty sem privilégios de administrador e o coloca no
`PATH`:

```
scoop bucket add noctty https://github.com/amanthanvi/scoop-noctty
scoop install noctty/noctty
```

O zip portátil também dispensa administrador; o instalador, o WinGet e o
Chocolatey precisam dele.

O Noctty só desenha figuras com OpenGL 4.3. Pela Área de Trabalho Remota e
numa máquina virtual sem aceleração 3D ele passa para o Direct3D, que desenha
o texto mas não as figuras: o visualizador mostra então um quadro vazio. Nesse
caso, ponha **Figuras no visualizador** (**S** na página 2 do F12) em
`blocks`.
