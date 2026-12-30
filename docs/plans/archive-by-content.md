# Plano: Alt+F5 reconhece o arquivo compactado pelos primeiros bytes

Pedido do autor em 2026-12-29: um `.xlsx` abre como tabela com Enter, mas
Alt+F5 recusava com "Not an archive". Feito na branch `archive-by-content`.

## O que havia

`archive::Kind::detect` ia só pelo nome: `.zip`, `.jar`, `.war` e `.apk` eram
ZIP. Tudo que reabre o arquivo pelo caminho (o extrator do Copy, o View de
uma entrada, a busca dentro dele, o Compare, o Scan) chama `Reader::open`,
que ia pelo nome também.

## O que mudou

- `Kind::sniff` lê no máximo 512 bytes e reconhece ZIP (`PK\x03\x04`, ou
  `PK\x05\x06` quando vazio), 7z (`7z\xBC\xAF\x27\x1C`) e TAR simples
  (`ustar` no byte 257). Não adivinha TAR comprimido (um `.gz` sozinho não é
  TAR) e deixa de fora o `.exe` autoextraível (o ZIP não está no começo).
- `Kind::of` = nome primeiro, bytes quando o nome não diz nada. O nome vence:
  um `.zip` que não é ZIP continua um ZIP quebrado.
- `Reader::open` usa `Kind::of`. Assim toda reabertura pelo caminho acha o
  mesmo tipo, sem levar o tipo no painel: as cinco chamadas (extrator, View,
  busca, Compare, Scan) passam a funcionar sem mudança.
- `open_archive` (Alt+F5) usa `Kind::of`; a mensagem passa a dizer que nem o
  nome nem os primeiros bytes indicam ZIP, 7z ou TAR.
- Enter e V não mudam: o `.xlsx` segue abrindo como tabela.

## Segurança

- A leitura dos bytes usa `viewer::open_regular`: `O_NONBLOCK` e recusa do que
  não é arquivo regular, para um FIFO não travar a tela.
- Os limites contra arquivo hostil (entradas, tamanho dos caminhos,
  `..`, links) ficam no `Reader`, que é o mesmo; há teste com um TAR
  renomeado.
- Entre o Alt+F5 e uma reabertura o arquivo pode ser trocado por outro de
  outro tipo; então a reabertura acha o tipo novo, e o leitor dele trata o
  conteúdo como hostil, como sempre.

## Manuais

`docs/manual/archives.md` e a nota da 0.12.0 em `releases.md`, só em inglês;
as seis traduções esperam o OK do autor.
