# Plano: próximos passos e ritmo de releases

Origem: conversa de 2026-11-01, depois de conferir backlog, planos e textos.
Aprovado pelo autor: **primeiro fechar o que foi começado e não terminado, depois
seguir a lista do que é novo**, com um release por semana, passando a um a cada 15
dias quando as mudanças ficarem mais raras.

Este arquivo diz a ordem e o ritmo. O detalhe de cada frente continua no plano dela,
e o [BACKLOG](../../BACKLOG.md) continua sendo a lista completa do que falta.

## Ritmo de releases

- **Semanal** por enquanto: sai o que estiver pronto no `main`. Um release nunca
  espera um trabalho pela metade; o que não ficou pronto vai no da semana seguinte.
- **Passa a cada 15 dias** quando dois releases seguidos trouxerem só correções ou
  mudanças pequenas. Volta a ser semanal se um ciclo grande recomeçar.
- **Semana sem nada novo para o usuário não tem release.**
- **Correção de segurança não espera:** sai na hora, como `0.x.1`.
- **O `main` fica sempre pronto para lançar:** trabalho que não cabe numa semana é
  fatiado em partes que funcionam sozinhas, ou fica em branch até funcionar.

### Roteiro de cada release

Segue o que foi feito na 0.5.0:

1. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` e `cargo test`;
   em mudanças sensíveis a `cfg`, `clippy --target x86_64-pc-windows-gnu`.
2. Num PR de versão: `Cargo.toml` e `Cargo.lock`, os exemplos de versão nos READMEs e
   no site, e as notas em `.github/release-notes/<tag>.md`, em linguagem de usuário.
3. Conferir site, READMEs, manual (6 línguas) e BACKLOG contra o que entra.
4. **Com autorização do autor:** merge e push da tag. O `release.yml` confere se a tag
   bate com o `Cargo.toml`, compila, publica no GitHub e no crates.io.
5. Conferir a página do release e instalar um dos pacotes.

O site é publicado sozinho quando muda no `main`, então texto que anuncia recurso novo
entra junto com o release, nunca antes.

## Parte 1: fechar o que está aberto

As semanas são estimativas e contam a partir da semana de 2026-11-02. Cada frente com
mais de uma semana ganha spec próprio antes de começar. O tamanho das fatias de SSH e
do viewer ainda será conferido nesses specs.

| Semana | Release | O que entra | Plano |
|---|---|---|---|
| 1 | 0.6.0 | **TAR comprimido:** listar uma vez, em segundo plano e com cancelamento, e reaproveitar a lista na cópia. Mais a branch `docs-catch-up-with-features` e o que já está no `main`: Batch, Markdown, Duplicados, leitura segura do Git | BACKLOG, Security 1 |
| 2 | 0.7.0 | **Ações na Usage (fase 3):** marcar, apagar, Prune, viewer (feito) | [usage.md](usage.md) |
| 3 | 0.7.0 | **Nuvem:** a raiz de um Drive grande sem tela em branco; Branch, Usage e Compare pedindo o ramo de uma vez ao rclone (feito). **Segurança:** busca em entrada enorme de archive, leitores de tabela com limites e Esc, e o `.xlsx` minúsculo que derrubava o programa (feito) | [cloud-opening.md](cloud-opening.md), [search-and-table-limits.md](search-and-table-limits.md) |
| 4 | 0.7.0 | **SSH 3a:** camada de sistema de arquivos sob `ops`, com mkdir e renomear no remoto (feito) | [ssh-write.md](ssh-write.md) |
| 5 | 0.7.0 | **`docker://`:** containers sem sshd, pelo `sftp-server` via `docker exec` (feito) | [ssh-write.md](ssh-write.md) |
| 6 | 0.7.0 | **SSH 3b:** enviar para o remoto (copiar) (feito) | |
| 7 | 0.7.0 | **SSH 3c:** apagar e mover no remoto (feito) | |
| 8 | 0.7.0 | **SSH 3d:** permissões e datas; Duplicados por SSH passa a fazer sentido (feito) | |
| 9 | 0.10.0 | **SSH 4a:** Edit por cópia temporária que volta ao salvar (feito); Open abre uma cópia e nada volta | [ssh-edit.md](ssh-edit.md) |
| 10 | 0.10.0 | **SSH 4b:** atualização periódica no lugar do inotify. eXecute por ssh: feito (2026-12-02) | [ssh-execute.md](ssh-execute.md) |
| 11 | | **SSH 4c:** Git por ssh | |
| 12 a 14 | 0.8.0 | **Viewer em janelas (subprojeto 3):** índice de linhas em segundo plano, leitura sob demanda, Esc cancela. É o coração do viewer: fica em branch até busca, quebra de linha, "ir para a linha" e cores funcionarem (feito) | [viewers.md](viewers.md) |
| 15 | 0.8.0 | **Logs (subprojeto 4):** follow, ir para o fim, cor por nível, ANSI só SGR (feito) | [viewers.md](viewers.md) |

A 0.6.1 (2026-11-03) foi só a correção de segurança do calamine. Os releases semanais
pararam depois dela, e a **0.7.0** juntou as semanas 2 a 8 com o que veio fora da tabela:
compartilhamentos de rede em segundo plano, log sob demanda, os prompts do `L`, do Copy e
do Move vazios, e os favoritos com nome. Os layouts posicionais entraram no `main` e saíram
antes dela (ver "Fora, por decisão").

A **0.8.0** traz o viewer em janelas (texto e tabelas sem limite de linhas) e os logs
(linhas 12 a 15), e fora da tabela: as teclas Alt como no ZTreeWin, todo comando num menu,
os filtros por SQL (W, Alt+N) e a caixa de busca (P), o mouse, mais seis viewers (árvore
JSON/YAML/TOML, patches, Jupyter, Office, executáveis, certificados) e o build no macOS.

A **0.10.0** traz o Edit e o eXecute em máquinas remotas (linhas 9 e 10), e fora da
tabela: o JFC (`J`), os pacotes Linux no viewer, o modo Dump (PR #153, de zoomosis),
os selos de root e SSH, expressões regulares no Filespec e no Rename, o Ctrl+S em
UTF-8, UTF-16 e Windows-1252 com `AND`, `OR` e `NOT`, e as correções do macOS e do
FreeBSD. A 0.11.0, que chegou a ter seção nas notas, foi juntada a ela antes do
lançamento.

A **0.11.0** (2026-12-12) traz as figuras no viewer (Kitty e Ghostty, e meios blocos
nos outros terminais) e nos ebooks, o leitor de quadrinhos (CBZ, CB7, CBT e CBR por um
programa; [viewer-comics.md](viewer-comics.md)), o leitor de PDF em Rust
([viewer-pdf.md](viewer-pdf.md)) num processo preso pelo kernel no Linux
([sandbox-pdf.md](sandbox-pdf.md)), e o `c` que copia o valor de um nó da árvore.

A **0.12.0** troca o `W` e o `P` pelo seeK (`K`): uma caixa só para palavras, uma
condição SQL ou uma consulta inteira (SQLite sobre a lista; [query.md](query.md)), com
os resultados enquanto se digita, na pasta, na lista, nos marcados ou no disco inteiro,
um catálogo do disco, as colunas `created`, `owner` e `group_name` e o que os arquivos
dizem de si ([query-metadata.md](query-metadata.md)). Traz também as expressões
regulares nas condições e na busca do viewer, o `xy --view` como pager
([cli-view.md](cli-view.md)), o Xylem como escolhedor de arquivos de outro programa
([chooser-file.md](chooser-file.md)), o `P` que toca áudio e vídeo, três temas, o Graft
([graft.md](graft.md)), a velocidade e o tempo restante do Copy e do Move
([copy-eta.md](copy-eta.md)), os livros em páginas e os Mobipocket, as ferramentas
pequenas ([swiss-knife.md](swiss-knife.md)), os leitores de imagens, certificados,
executáveis e tabelas em processos à parte ([table-worker.md](table-worker.md),
[autoview-worker.md](autoview-worker.md)), as montagens de nuvem sem travar as teclas
([network-off-ui.md](network-off-ui.md)) e duas rodadas de correções no Windows.

Decisões já tomadas:

- **Usage, fase 3:** `D` continua abrindo Duplicados; apagar fica em Del e Shift+Del.
- **Usage, fase 4:** o treemap sai. Agrupar por tipo e exportar ficam sem data.
- **Escrita remota trata o servidor como hostil,** como já faz a leitura: cada spec
  dessa frente traz o seu modelo de ameaça.

## Parte 2: o que é novo

Depois da Parte 1, nesta ordem:

1. **JFC (feito, 2026-12-02, PR #155):** comparar o conteúdo de dois arquivos, sem depender de `diff %t` no eXecute. [jfc.md](jfc.md)

O Zlist (salvar e recarregar o log), que era o item 2, saiu em 2026-12-02: ver "Fora, por
decisão".

**Mouse** ([mouse.md](mouse.md)), aprovado em 2026-11-18 (antes estava em "Fora, por
decisão"): desligado por padrão, ligado no F12. Quatro etapas, cerca de 3 semanas, na
branch `mouse`, com um PR só no fim; como fica em branch até terminar, não segura os
releases. Feito: PR #124, na 0.8.0.

**Favoritos com nome, e de máquinas remotas** ([named-bookmarks.md](named-bookmarks.md)),
aprovados em 2026-11-12: feitos, na 0.7.0.

## Em paralelo: divulgação

Não concorre com as frentes acima, e cada item é pequeno:

- **Um GIF curto por recurso:** Batch, SQLite, formatos, Markdown e duplicados estão no
  site, gravados por `docs/screenshots/tools/run.sh`. Falta duplicados no Drive sem
  baixar nada.
- **Onde as pessoas instalam:** AUR, Homebrew e nixpkgs depois da 0.6.0; repositório
  apt, COPR ou PPA para atualizar sozinho ([packages.md](packages.md)).
- **macOS:** reavaliar quando houver uma máquina para testar.
- **Manual no site e tela de abertura** ([site.md](site.md)): o manual em mdBook
  com menu lateral, nas 6 línguas, com o título Xylem File Manager; e uma abertura
  de 2 segundos com o nome em arte de blocos. O executável continua `xy`.

## Sem data

- **Cockpit de programação** ([cockpit.md](cockpit.md)): rascunho. Primeiro busca no
  projeto, lista de locais e editor na linha certa. Fica para um release depois da 0.6.0;
  a ordem em relação às frentes acima ainda será decidida.
- **Seguir o pipe no `xy --view -`** ([cli-view.md](cli-view.md), "Em estudo"): mostrar
  enquanto lê e acompanhar o que chega, como o `tail -f` e o `F` do `less`. Em estudo
  desde 2026-12-24, sem data.
- **Sobras de segurança que dependem do Windows:** eXecute (item 2, que também libera
  registros em `.bat`/`.cmd`) e senha do ssh (item 3). Windows não é prioridade.
- **O que os leitores de tabela ainda não limitam (item 4):** `.ods` montado inteiro e
  Parquet com listas; depende do calamine e da crate `parquet`
  ([search-and-table-limits.md](search-and-table-limits.md)).
- **SQLite e zstd em Rust (item 5):** acompanhar; depende de terceiros.
- **Pequenos, ainda não aprovados:** Enter no Graph abre o `git show`
  ([git-graph.md](git-graph.md)); `+` sem logar os arquivos das subpastas
  ([release-branch.md](release-branch.md)); Tags-Only fora do Showall
  ([showall-tagged.md](showall-tagged.md)).
- **Sixel, anotado em 2026-12-13:** hoje as imagens e páginas do viewer (PDF,
  quadrinhos, imagens e, depois, o ebook em páginas) usam só o protocolo do Kitty com
  células de marcação, e só no Kitty e no Ghostty; nos outros terminais saem em
  meios-blocos. O Sixel levaria os gráficos ao WezTerm, Konsole, foot, xterm, Windows
  Terminal (1.22+), VS Code e iTerm2. Custos: paleta de até 256 cores (pontilhado nas
  fotos), a imagem inteira reenviada a cada troca de página ou rolagem (pesa via ssh),
  e sem células de marcação o Xylem apaga e redesenha a imagem quando algo a cobre.
  Ordem: Kitty onde houver, Sixel nos outros terminais gráficos, meios-blocos ou modo
  texto no resto.
- **Zoom do PDF pelo mouse, anotado em 2026-12-13:** ampliar uma área da página do PDF
  marcando-a com o mouse ainda deixa as imagens um pouco serrilhadas. O autor decidiu
  não gastar tempo com isso por enquanto.
- **`+` e `-` no EPUB em páginas, anotado em 2026-12-13:** mudar o tamanho da letra
  recompõe o livro e, em alguns casos, a tela vai para outra página, perto da que
  estava, em vez de ficar no mesmo trecho. Será corrigido no futuro.
- **Extras:** pastas inteiras nos duplicados da nuvem; o parser do
  help no `pulldown-cmark`; Parquet e XLSX como saída do Batch.

## Fora, por decisão

**Regra do autor (2026-12-02):** um recurso só entra quando tem utilidade para quem usa o
Xylem.

**Zlist, desde 2026-12-02:** salvar e recarregar o log da árvore. Com SSD e o log sob
demanda em segundo plano, ler um disco já é rápido; no Drive a árvore salva estaria velha
ao abrir, e marcar ou apagar olhando para ela é perigoso; e seria mais um formato hostil
para ler.

Conversores externos (o mais arriscado, e `O` e `X` já cobrem o uso), Xylem em janela
própria, HTML no viewer, treemap e o resto da lista do ZTreeWin que serve mais à
paridade do que ao uso (Wash, Volume, Hide, comandos de vídeo).

**Do "montar qualquer coisa como pasta" (Far Manager, Midnight Commander), desde
2026-12-02:** SQLite como pasta (o `V` já abre como tabelas, com o filtro SQL, o que é
melhor), o Registro do Windows (Windows não é prioridade) e processos como pasta com
Delete matando um processo (a tecla que apaga arquivos mataria processos, e como root um
Delete no lugar errado derruba o sistema). FTP, S3 e os outros serviços ficam com o
rclone. Entraram no BACKLOG: ISO e pacotes Linux como pasta.

**Arquivos posicionais e multi-registro (SDF, CNAB, SPED, COBOL), desde 2026-11-11:**
chegaram ao `main` pelo PR #103 e foram retirados antes de qualquer release. Vão para um
produto separado; o registro está em [viewer-positional.md](viewer-positional.md). As
tabelas que o viewer já lê (DBF, CSV, SQLite, planilhas, Parquet) cobrem o que o público
do Xylem precisa.
