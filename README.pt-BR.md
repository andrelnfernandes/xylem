<img src="docs/icons/xylem.svg" width="96" align="right" alt="Ícone do Xylem">

# Xylem

[Site](https://andrelnfernandes.github.io/xylem/pt/) · [Read in English](README.md)

Um gerenciador de arquivos de teclado para o terminal, na linha do XTree e do
ZTree: uma só lista reúne arquivos de muitas pastas, e um comando age sobre
todos os marcados.

![Todas as fotos dos projetos, de todas as pastas, reunidas numa lista Branch e marcadas de uma vez](docs/screenshots/demo-branch.gif)

## Instalação

Formas rápidas, da [versão mais recente](https://github.com/andrelnfernandes/xylem/releases/latest):

| Sistema | Como |
|---|---|
| Debian, Ubuntu | `sudo apt install ./xylem-fm_*_amd64.deb` (ou `_arm64`) |
| Fedora e outros sistemas RPM | `sudo dnf install ./xylem-fm-*.x86_64.rpm` (ou `.aarch64`) |
| Qualquer Linux | `xy-*-x86_64-unknown-linux-musl.tar.gz` (ou `aarch64`): um só arquivo estático, `xy` |
| Windows (experimental) | descompacte `xy-*-x86_64-pc-windows-msvc.zip` e rode o `xy.exe` |
| Arch Linux | `yay -S xylem-bin`, do AUR, mantido fora do projeto |

Cada arquivo de uma versão tem um `.sha256` ao lado. O Homebrew e o Cargo
compilam o Xylem a partir do código-fonte: o Homebrew em alguns minutos, o
Cargo compilando algumas centenas de crates, o que demora, com Rust e um
compilador C.

```bash
brew install andrelnfernandes/xylem/xylem    # macOS e Linux
cargo install --locked xylem-fm
```

[Instalar e os primeiros cinco minutos](docs/manual/pt/start.md) tem os
detalhes: a entrada no menu, a página de manual, atualizar e remover.

## Primeiros passos

`xy` abre a pasta em que você está. Cinco teclas para começar:

| Tecla | O que faz |
|---|---|
| `B` | Branch: todos os arquivos do diretório sob o cursor e de tudo abaixo dele, numa lista só |
| `F` | Filespec: deixa na lista só os arquivos que combinam, como `*.pdf` |
| `T` | marca o arquivo sob o cursor (Ctrl+T marca todos os da lista) |
| Ctrl+C | copia os arquivos marcados para uma pasta (Ctrl+D os apaga, depois de perguntar) |
| F1 | ajuda sobre onde você está (Alt+H onde o terminal fica com o F1) |

`Q` sai. O rodapé sempre mostra as teclas que funcionam onde você está, e
segurar Ctrl ou Alt (ou apertar F4) mostra as outras. Para o shell ficar na
pasta em que você estava, o Alt+Q precisa de uma pequena função de shell:
[Sair](docs/manual/pt/quit.md).

## Por que o Xylem?

| Você quer... | O jeito de sempre | No Xylem |
|---|---|---|
| agir sobre arquivos espalhados por muitas pastas | entrar em cada pasta, ou fazer uma busca e trabalhar no resultado | `B` lista todos os arquivos de um ramo numa lista só: filtre, marque, e copie, mova ou apague todos de uma vez |
| achar arquivos pelo que há dentro deles | `grep -r`, `find` e um script para juntar os dois | `K` (seeK) aceita palavras, uma condição SQL ou uma consulta inteira, até no disco inteiro, e os resultados viram a lista de arquivos |
| olhar dentro de um CSV, uma planilha, um SQLite ou um Parquet | outro programa, ou um plugin de prévia | uma grade com filtro SQL, e os registros transformados em script, página ou banco de dados |
| conferir um arquivo em que você não confia | abrir e torcer, ou várias ferramentas | um relatório do que ele esconde (as macros de um arquivo do Office, as proteções que faltam num executável); nada nele é executado |

Como ele se compara com ranger, yazi, nnn, mc, broot e outros, inclusive onde
eles estão à frente: [Comparações](docs/manual/pt/comparison.md).

## O que ele faz

- **Outras máquinas:** servidores por SSH e contêineres abrem como uma árvore;
  Google Drive, S3 e outros armazenamentos pelo rclone. [Máquinas remotas](docs/manual/pt/remote.md)
- **Um visualizador para cada arquivo:** Markdown com seus links, PDFs, livros
  EPUB e Mobipocket, quadrinhos, arquivos do Office, imagens e logs de milhões
  de linhas. [O visualizador](docs/manual/pt/viewer.md)
- **Tabelas e SQL:** SQLite, planilhas, CSV e Parquet abrem como tabelas,
  filtradas com SQL. [Tabelas](docs/manual/pt/tables.md)
- **Espaço:** o Usage ordena um ramo por tamanho, e o Duplicates acha arquivos
  e pastas iguais. [Como liberar espaço](docs/manual/pt/howto-disk-space.md)
- **Um terminal dentro:** Alt+X abre um shell embaixo da árvore, que acompanha
  o `cd` dele. [O terminal](docs/manual/pt/terminal.md)
- **Arquivos compactados:** ZIP, 7z e TAR abrem como pastas; arquivos são
  acrescentados, movidos para dentro e extraídos. [Arquivos compactados](docs/manual/pt/archives.md)
- **A partir do shell:** `xy --view ARQUIVO` é um pager para tudo o que o
  visualizador lê, e `xy --chooser-file` deixa outro programa pedir arquivos a
  você. [A linha de comando](docs/manual/pt/cli.md)
- **E também:** áudio e vídeo pelo mpv, status do Git, quinze temas, teclas
  configuráveis e ajuda em seis línguas.

Mais imagens: [telas e vídeos](https://andrelnfernandes.github.io/xylem/pt/screenshots.html).

## Antes da 1.0

Teclas e menus ainda podem mudar até a 1.0. Na 0.12, o seeK (`K`) tomou o
lugar do `W` e do `P`, e o `P` agora toca áudio e vídeo. As
[notas das versões](docs/manual/pt/releases.md) dizem o que mudou em cada uma.

## Segurança

Todo arquivo, arquivo compactado, nome que um servidor manda e repositório Git
é lido como hostil: ver um arquivo não executa nada dele, extrair um arquivo
compactado não grava nada fora do destino, e cada leitor para num limite.
[Segurança](docs/manual/pt/security.md) lista o que o Xylem faz e o que você
pode desligar; relate um problema em particular pelo
[GitHub Security Advisories](https://github.com/andrelnfernandes/xylem/security/advisories/new)
([SECURITY.md](SECURITY.md), em inglês).

## Documentação

F1 abre a ajuda do que está na tela. A mesma ajuda é
[o manual](docs/manual/pt/index.md), aqui no GitHub e no
[site](https://andrelnfernandes.github.io/xylem/pt/manual.html), e a página de
manual (`xy --man`). Ela vem em inglês, português, espanhol, francês, alemão e
chinês; as quatro últimas não foram revisadas por falantes nativos, e
[sugestões são bem-vindas](docs/manual/TRANSLATING.md#reviews-wanted).

O que falta fazer está no [BACKLOG.md](BACKLOG.md); como o código está
organizado, no [CONTRIBUTING.md](CONTRIBUTING.md) (ambos em inglês).

## Licença

O Xylem é distribuído sob a [licença MIT](LICENSE). É um projeto
independente, escrito do zero, sem código e sem ligação com o XTree, o
ZTreeWin ou os outros programas com que é comparado; os nomes pertencem aos
seus donos ([Comparações](docs/manual/pt/comparison.md#nomes)).
