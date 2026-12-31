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
terminar. Links simbólicos são armazenados como links. Um arquivo existente não
é sobrescrito.
