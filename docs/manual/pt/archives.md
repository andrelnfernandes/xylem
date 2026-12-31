# Arquivos compactados

## Abrir um arquivo compactado (Alt+F5)

Alt+F5 na janela de arquivos abre, como uma árvore e somente leitura:

- `.zip`, além de `.jar`, `.war` e `.apk`;
- `.7z` (arquivos 7z criptografados não são suportados);
- `.tar`, puro ou comprimido com gzip (`.tar.gz`, `.tgz`), xz (`.tar.xz`,
  `.txz`), bzip2 (`.tar.bz2`, `.tbz2`) ou zstd (`.tar.zst`).

Quando o nome não diz nenhum desses, decidem os primeiros 512 bytes: um
arquivo que começa como ZIP abre como ZIP, qualquer que seja a extensão.
Arquivos do Office e do OpenDocument (`.xlsx`, `.docx`, `.pptx`, `.odt`,
`.ods`), `.epub`, `.cbz`, `.whl`, `.nupkg`, `.vsix`, `.ipa` e `.kmz` são ZIPs:
o Alt+F5 mostra o XML e as imagens de dentro, e o Copy os tira. Um 7z
renomeado e um TAR puro (`ustar` no byte 257) abrem do mesmo jeito. Um TAR
comprimido não é adivinhado (um `.gz` pode conter qualquer coisa), e um `.exe`
autoextraível é recusado: o ZIP dele vem depois do programa. Enter e View
continuam abrindo um `.xlsx` como tabela e um `.epub` como livro.

Navegação, [Filespec](filespec.md), Branch, Showall, marcações,
[Visualizador](viewer.md), [Ctrl+S](search.md) e [Comparar](compare.md)
funcionam dentro dele, e [Copiar](copy-move.md) (Ctrl+C e Alt+C com caminhos
também) extrai os arquivos. Como no XTreeGold e no ZTreeWin, `E` extrai o
arquivo, `Ctrl+E` os arquivos marcados e `Alt+E` os arquivos marcados com
seus caminhos: são o mesmo que C, Ctrl+C e Alt+C, e o menu mostra Extract no
lugar de Edit. Fora de um arquivo compactado, `E` é Edit. `Esc` na árvore
fecha o arquivo compactado e retorna para onde você estava.

Por segurança, entradas com `..` ou caminho absoluto são ignoradas, e links
simbólicos dentro de arquivos compactados nunca são extraídos.

Um TAR comprimido não tem índice, então abri-lo descomprime tudo. Isso acontece
em segundo plano: o rodapé mostra até onde chegou, `Esc` cancela e o resto do
Xylem continua respondendo; a janela muda quando termina. Um arquivo compactado com mais de
1.000.000 de entradas é recusado.

## Criar um arquivo compactado (F5 / Ctrl+F5)

Cria um `.zip`, `.tar`, `.tar.gz` ou `.tgz` (conforme o nome que você digitar)
com o arquivo atual ou os arquivos marcados; O prompt abre vazio: F2 põe o nome
oferecido (o arquivo ou a pasta com `.tar.gz`), e com um nome digitado F2
[escolhe a pasta](picker.md).
Os caminhos internos são relativos à raiz da lista, como no Alt+C: em um
Branch, as subpastas são mantidas. Mostra o progresso e `Esc` cancela; o
arquivo é gravado em um arquivo temporário e só recebe seu nome final ao
terminar. Links simbólicos são armazenados como links.

Quando já existe um arquivo com esse nome, o Xylem pergunta se deve
acrescentar a ele ou substituí-lo (`Add` / `Replace` / `No`; veja
[Adicionar a um arquivo compactado](#adicionar-a-um-arquivo-compactado)).
Com Replace, o arquivo antigo fica até o novo arquivo compactado ser
verificado, e então é substituído de uma vez, mantendo suas permissões. Se o
arquivo antigo mudar enquanto o novo é gravado, ele é mantido e o novo é
descartado. Uma pasta, um link simbólico ou um arquivo com outros hard links
não é substituído: o link viraria um arquivo comum, e os outros nomes ficariam
com o conteúdo antigo. A mesma verificação protege um nome livre: se um
arquivo aparecer ali nesse meio-tempo, ele não é sobrescrito.

Antes de o arquivo compactado receber seu nome, o Xylem o lê de volta do disco
e compara cada entrada com o que entrou: os mesmos nomes na mesma ordem, os
mesmos tamanhos, o mesmo SHA-256 do conteúdo (calculado enquanto cada arquivo
era lido) e os mesmos destinos de link. Se algo difere, o arquivo compactado é
apagado e a mensagem diz qual entrada não bateu. O rodapé mostra isso como
"Checking the archive"; `Esc` também cancela. Em 760 MB levou cerca de 1
segundo, contra cerca de 20 segundos para gravar um `.zip` ou `.tar.gz`.

Um arquivo que muda enquanto é lido entra como foi lido, e a mensagem o conta
("changed while being read"). Num TAR, cujo cabeçalho dá o tamanho antes dos
dados, entram exatamente esses bytes: um arquivo que cresceu é cortado no
tamanho que tinha, e um que encolheu é completado com zeros, para que o
arquivo compactado continue legível. Um FIFO ou outro arquivo especial fica
fora de um ZIP, com um erro, em vez de esperar por quem escreva nele.

### Adicionar a um arquivo compactado

`Add` grava um novo arquivo compactado, ao lado do antigo, com os arquivos
novos primeiro e depois todas as entradas do antigo, e o põe no lugar do
antigo depois de verificado. O arquivo compactado antigo nunca é gravado:
`Esc`, um erro ou uma verificação que falha o deixam byte por byte como
estava. Uma entrada antiga com o nome de um arquivo novo fica de fora, e a
mensagem a conta ("replaced by a new file of the same name"); se o arquivo
novo não puder ser lido, nada a substitui e ela é copiada.

- **ZIP**: as entradas antigas são copiadas sem descomprimir, então a
  compressão, as datas e as permissões delas ficam, e também ficam as entradas
  que o Xylem não consegue ler (criptografadas, ou comprimidas com BZip2). O
  comentário do arquivo compactado fica.
- **TAR**: cada entrada antiga é copiada como bytes, com seus registros de
  nome longo, PAX e esparsos. Um `.tar.gz` é descomprimido e comprimido de
  novo.
- **A verificação** compara os arquivos novos como acima. Uma entrada ZIP
  copiada precisa manter nome, tamanho, CRC-32 e tamanho comprimido, e seus
  bytes comprimidos são lidos até o fim. Uma entrada TAR copiada precisa ser
  lida de volta com os mesmos bytes.

O arquivo compactado antigo pode ter vindo de qualquer lugar, então o Xylem se
recusa a acrescentar quando:

- o conteúdo não é o que o nome diz (um TAR chamado `.zip`);
- um ZIP tem duas entradas com o mesmo nome: uma delas se perderia;
- uma entrada TAR é um hard link para um nome que um arquivo novo substitui:
  o link passaria a apontar para o conteúdo novo;
- ele tem mais de 1.000.000 de entradas, ou um cabeçalho TAR tem checksum
  errado ou um nome longo ou registro PAX acima de 1 MiB;
- o disco tem menos espaço livre que o arquivo compactado antigo mais os
  arquivos novos.

Entradas com um nome que o Xylem não lista (`..` ou caminho absoluto) são
copiadas como estão, e a mensagem as conta. O novo arquivo compactado recebe
as permissões do antigo; o dono é quem roda o Xylem, já que só o root pode dar
um arquivo a outro usuário. Um arquivo compactado aberto no Alt+F5 não é
relido depois de um Add: saia dele e abra de novo.

### Mover arquivos para um arquivo compactado (F4)

`F4` no prompt alterna entre copiar os arquivos para o arquivo compactado e
movê-los: o prompt passa a dizer `ARCHIVE and DELETE`. A escolha não é
guardada, então cada F5 começa copiando. O Enter pergunta antes, com o número
de arquivos e o tamanho deles.

Os originais só são excluídos depois que o arquivo compactado passou pela
verificação acima e recebeu seu nome. Cada arquivo é então olhado de novo, e
só é excluído se ainda tiver o tamanho, a data de modificação e o tipo (no
Unix, também o inode) que tinha antes de ser lido. Um arquivo que mudou,
nesse meio-tempo ou depois, fica, e a mensagem o conta ("kept, changed while
archiving"). Um arquivo que não pôde ser lido não está no arquivo compactado,
então também não é excluído. Um link simbólico é excluído como link; aquilo
para onde ele aponta fica. Pastas que ficam vazias continuam lá; o Prune as
remove.

Os arquivos vão para a lixeira quando a opção "excluir para a lixeira" (F12)
está ligada, como no Excluir, e o Oops os traz de volta. Até a verificação
terminar, `Esc` ou uma verificação que falha deixam todos os originais no
lugar e nenhum arquivo compactado; depois que a exclusão começou, `Esc` a
interrompe e o arquivo compactado está completo. Nada impede outro programa
de gravar num arquivo entre essa última olhada e a exclusão dele.
