# Filespec: o filtro de arquivos

`F` define quais arquivos aparecem na janela de arquivos (cada janela tem o seu
próprio filtro). O filespec atual aparece no título da janela. As
especificações são separadas por espaços, `;` ou `,`, de quatro tipos:

- **nome:** um padrão glob (`*.rs`, `a?c*`, `[abc]*`), sem diferenciar
  maiúsculas e minúsculas; entre aspas, um nome pode conter espaços
  (`"meu arquivo*"`);
- **expressão regular:** entre barras, para o nome
  (`/^relatorio-\d{4}/`); maiúsculas e minúsculas contam, a menos que venha
  um `i` depois (`/\.jpe?g$/i`). Tudo até a barra de fechamento é a
  expressão, espaços e vírgulas incluídos (`/^\d{2,4} /`); uma barra dentro
  dela se escreve `\/`. Expressões se combinam com globs como mais um nome:
  `*.rs /^Cargo\./` mostra os dois;
- **data:** `<`, `=`, `>`, `<=`, `>=` ou `<>` e uma data na ordem do formato
  configurado, com `/`, `.` ou `-` e ano de 2 ou 4 dígitos (`>01/05/2026`;
  `2026-05-01` funciona sempre), ou `TODAY` e `TODAY-n` (`>TODAY-7`: os últimos
  7 dias);
- **tamanho:** o mesmo com um `s` após o operador (`>=s200000`); `K`, `M` e `G`
  também funcionam (`>s100M`).

Um `-` no início nega a condição (`-*.bak`; `-<s1K` é o mesmo que `>=s1K`).
Dentro de cada tipo, especificações positivas são combinadas com OU (OR),
exceto `>a` seguido imediatamente de `<b`, que representa o intervalo entre os
dois (`>=01/05/2026,<=31/05/2026`: maio); `<>` exclui. Entre tipos diferentes,
aplica-se E (AND): `*.txt,=TODAY,<s1000` são os arquivos `.txt` de hoje menores
que 1000 bytes.

Uma expressão roda em tempo proporcional ao nome, seja ela qual for, e uma
grande demais para compilar é recusada; uma inválida é recusada com a coluna
onde ela dá errado.

O prompt abre vazio, para o que você digita não se somar ao filespec atual; **F2** traz o atual para a linha, para mudá-lo. `*` (ou um prompt vazio) mostra tudo. **↑** lista os filespecs anteriores ([histórico](execute.md#histórico)). O histórico guarda o que você digitou.

Para escolher arquivos por uma condição SQL (**W**) ou pelas palavras que contêm (**P**), veja [Encontrar arquivos](sql.md). Para todas as formas de encontrar arquivos e pastas, veja [Encontrar arquivos e pastas](finding.md).

Veja também: [a janela de arquivos](files.md), [marcações](tagging.md) (Ctrl+T
na árvore marca o que corresponde ao filespec).
