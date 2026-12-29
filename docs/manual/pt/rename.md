# Renomear e renomeação em lote

`R` renomeia o arquivo (na árvore, o diretório) sob o cursor: digite o novo
nome. Um nome que já exista é recusado. O cursor
começa antes da extensão, então digitar muda o nome e mantém o `.txt`; End
vai para depois dela.

**Tab** nesse prompt põe o nome digitado até ali na próxima caixa:
minúsculas, MAIÚSCULAS, Title Case, e de novo (`my file.txt`, `MY FILE.txt`,
`My File.txt`). Ele muda a parte onde está o cursor: no nome, o nome, e a
extensão fica como está; depois do ponto, só a extensão (`photo.jpg`,
`photo.JPG`). A extensão é o que vem depois do último ponto; uma pasta muda
inteira. Uma caixa que
deixaria o nome como está é pulada. Um nome novo que só difere do antigo na
caixa é aceito num disco que não distingue as duas (macOS, Windows), onde ele
é o nome do próprio arquivo.

## Renomeação em lote (Ctrl+R)

Renomeia todos os arquivos marcados com uma máscara, numerados na ordem da
lista:

- **Curingas:** `*.jpg` (muda a extensão), `novo_*.*`, `*_antigo.*`, `???.*`
  (mantém essa quantidade de caracteres). `*.*` mantém os nomes como estão;
  `*.` remove a extensão.
- **Buscar e substituir:** `s/foo/bar/` substitui cada `foo` por `bar`;
  `s/foo/bar/i` ignora maiúsculas e minúsculas. Sem a flag `r` o texto é
  literal: `s/./_/` substitui pontos.
- **Expressões regulares:** a flag `r` faz da primeira parte uma expressão
  regular e substitui cada ocorrência: `s/(\d+)-(\w+)/$2-$1/r` transforma
  `2026-relatorio.txt` em `relatorio-2026.txt`. Na substituição, `$1` ou
  `${1}` é um grupo, `$0` a ocorrência inteira, `${nome}` um grupo nomeado
  (`(?<nome>...)`), e `$$` um cifrão. `\U` e `\L` passam o que vem depois
  para maiúsculas ou minúsculas até o `\E`; `\u` e `\l` só o próximo
  caractere: `s/^(\w+)/\U$1/r` gera `FOTO.jpg`. `ri` também ignora
  maiúsculas e minúsculas. As barras separam as partes, então nenhuma das
  partes pode conter uma `/`. Uma expressão inválida, ou um grupo que ela não
  tem, é recusado antes que qualquer coisa seja renomeada, com a coluna onde a
  expressão dá errado.
- **Contadores:** `%d`, `%02d`, `%03d`, `%04d`, `<#>`, `<01>`, `<001>`, `<0001>`
  numeram os arquivos (1, 01, 001...): `foto_<001>.*` gera `foto_001.jpg`,
  `foto_002.jpg`...
- **Caixa (maiúsculas/minúsculas):** `<lower>`, `<upper>`, `<title>` (também na
  parte do nome ou da extensão: `*.<lower>`), ou **F2** no prompt para alternar
  entre minúsculas, MAIÚSCULAS e Iniciais Maiúsculas no resultado.

Se a máscara der o mesmo nome a dois arquivos (ou a um arquivo o nome de outro
arquivo marcado que mantém o seu), nada é renomeado, e a mensagem cita os dois
arquivos. Um resultado vazio ou que não é um nome válido também é recusado.
Quando um novo nome pertence a um arquivo que ainda será renomeado, o Xylem
pergunta antes de sobrescrevê-lo, como em [Copiar e Mover](copy-move.md).

Veja também: [marcações](tagging.md).
