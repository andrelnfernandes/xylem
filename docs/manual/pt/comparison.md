# Comparações

## Um agradecimento

Uso alguma variante do XTree desde os anos 1990 e tenho uma licença paga do
ZTreeWin desde 2013. Para mim, o ZTreeWin continua sendo o melhor gerenciador
de arquivos em modo texto que existe: rápido, previsível, todo no teclado, e
construído em torno de um jeito de trabalhar (ler a árvore, marcar arquivos em
ramos inteiros, agir sobre as marcações) que nenhum outro gerenciador de
arquivos igualou. Kim Henkel mantém vivo o jeito XTree no Windows há décadas,
e o Xylem não existiria sem esse trabalho.

O Xylem não pretende substituir o ZTreeWin. Ele começou porque eu queria o
mesmo jeito de trabalhar no Linux. É aberto e feito primeiro para o Linux.
Também compila para Windows, porque o Rust torna isso fácil, mas essa não é
uma meta minha: no Windows, o ZTreeWin vale muito a licença:
[ztree.com](https://www.ztree.com/), e o [fórum](https://groups.io/g/ZTreeWin)
dos seus usuários.

O visualizador lê os Norton Guides, os arquivos de ajuda do DOS e do Clipper,
graças a Dave Pearson, que decifrou o formato deles nos anos 1990 e os mantém
legíveis desde então:
[davep.org/norton-guides](https://www.davep.org/norton-guides/).

## Outros gerenciadores de arquivos para o terminal

Há muitos bons gerenciadores de arquivos para o terminal, e a maioria de quem
experimenta o Xylem já usa um. É assim que eles se diferenciam, da forma mais
justa que consigo. Conferido na documentação de cada projeto em novembro de
2026; esses programas mudam rápido, então, se algo aqui estiver
desatualizado, abra uma issue.

| Programa | Disposição | Conhecido por |
|---|---|---|
| ranger | três colunas (pasta de cima, atual, pré-visualização) | teclas do vi, pré-visualizações por scripts, Python para estendê-lo |
| lf | três colunas, como o ranger | um único binário pequeno, rápido, comandos do shell como extensão |
| yazi | três colunas | velocidade (tudo assíncrono), pré-visualização de imagens, plugins em Lua com gerenciador de pacotes, SFTP embutido |
| superfile | vários painéis lado a lado | visual moderno, pré-visualização de imagens, temas |
| nnn | uma lista | minúsculo e rápido, seleção entre diretórios, um modo de uso do disco, muitos plugins |
| Midnight Commander (mc) | dois painéis | o clássico: visualizador e editor próprios, SFTP e arquivos compactados como pastas, os resultados do Find file num painel |
| vifm | dois painéis | teclas e comandos do vim, os resultados do `:find` como uma lista para trabalhar, uma visão em árvore |
| broot | uma árvore que cabe na tela | busca aproximada na árvore inteira, tamanhos, uma área de preparação (staging) para agir sobre arquivos de várias pastas |
| far2l | dois painéis | o Far Manager para Linux, com seus plugins: SFTP, SMB, NFS, WebDAV e S3 (NetRocks), um editor hexadecimal, scripts em Python |

**O que diferencia o Xylem.** A árvore é lida para a memória, e uma tecla
mostra numa lista só os arquivos de um ramo inteiro, ou de tudo o que foi lido
(Branch, Showall), filtrados por nome, data e tamanho (Filespec) ou por uma
condição SQL (seeK, `K`), com os bytes que combinam e os marcados contados enquanto
você trabalha. Marque ali o que quiser e copie, mova, renomeie ou exclua tudo
de uma vez. Vários dos programas acima também juntam numa lista arquivos de
muitas pastas (o panelize do mc, as visões personalizadas do vifm, os
resultados de busca do yazi, a área de preparação do broot), ou mantêm uma
seleção entre pastas (nnn, yazi); no Xylem, essa lista é o
jeito de trabalhar o tempo todo, não o resultado de uma busca. Além disso, nenhum dos outros tem no
mesmo programa:

- tabelas com filtro SQL para planilhas, CSV, SQLite (com `JOIN`) e Parquet,
  com os registros transformados num script, numa página ou num banco de dados
  (Batch). Um plugin do yazi feito com o DuckDB mostra uma prévia e um resumo
  de arquivos CSV e Parquet, sem filtro, consulta ou exportação;
- relatórios sobre arquivos em que você não confia: as macros, os templates
  remotos e o texto oculto de documentos do Office, as proteções e os sinais de
  empacotamento de executáveis, os nomes a conferir num patch, sem rodar nada
  do que há neles;
- arquivos e pastas duplicados, até no Google Drive, sem baixá-los;
- quadrinhos lidos quadro a quadro, e PDFs lidos em Rust por um processo que,
  no Linux, o kernel prende antes de ele ler um byte do arquivo;
- um terminal integrado cuja árvore acompanha o `cd` do shell;
- arquivos de fora tratados como hostis em toda parte, com limite em tudo o que
  é lido ([Segurança](security.md)).

**Onde os outros estão à frente.** Pré-visualização de imagens em mais terminais e de mais formatos (yazi,
superfile, ranger): o Xylem desenha PNG, JPEG, GIF, WebP e BMP com os gráficos
do terminal só no Kitty e no Ghostty, e em meios blocos nos outros. Um sistema de plugins e os plugins já escritos para ele
(yazi, nnn, ranger, lf, far2l): o Xylem não tem, só o eXecute e o Batch.
Teclas do vi desde o início (ranger, lf, yazi, vifm), onde o Xylem tem seus
próprios comandos de uma letra. Anos de uso por muita gente, e versões para
macOS testadas, enquanto o Xylem é novo e foi testado em só dois Macs (um
Intel, um Apple silicon).

## Nomes

O Xylem é um projeto independente, escrito do zero. Não é afiliado, endossado
nem ligado à Zedtek, Inc. (ZTreeWin), aos donos do XTree ou aos autores dos
outros programas citados nesta página, e não contém código de nenhum deles. Os
nomes aparecem só para descrever o que inspirou o Xylem e como ele se compara.
XTree, ZTree e ZTreeWin são marcas de seus respectivos donos.
