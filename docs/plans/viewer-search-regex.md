# Plano: expressões regulares na busca do visualizador

Pedido do autor em 2026-12-02 (BACKLOG, "Regular expressions in the viewer's search");
feito em 2026-12-18, na branch `viewer-search-regex`.

## O que havia

`F`, `B`, `/` e `\` procuram texto simples (com `*` no meio do termo) ou bytes em hex.
Um regex só valia no filtro de linhas (`&`, F4). Achar `INV-\d{6}` ou
`ERROR .* timeout` num log pedia filtrar antes.

Toda busca do visualizador passa por `Pattern` (`src/search.rs`): uma linha de texto
(`find_in_line`, `rfind_in_line`), os bytes de um arquivo (`find_in_bytes`,
`rfind_in_bytes`) e um arquivo lido aos poucos (`scan`). O texto, o texto em janelas, o
hex, o dump, a árvore, as páginas de um PDF e a comparação (J) chamam só esses métodos.

## O que mudou

- **`SearchSpec` ganhou `regex`**, e `Pattern` a variante `Regex`, com a expressão
  compilada duas vezes: para texto (`regex::Regex`) e para bytes
  (`regex::bytes::Regex`). Como os modos do visualizador só chamam os métodos de
  `Pattern`, todos passam a aceitar o regex sem mudança neles.
- **F4 no prompt da busca** passa por texto, regex e hex (antes: texto e hex). O rótulo
  diz `FIND (regex, ignore case): `. O modo fica para a próxima busca, como o hex já
  ficava.
- **F2** vale para o regex: sem diferenciar maiúsculas, a menos que se peça.
- **F1** no prompt, em modo regex, abre a página do filtro de linhas, onde está a
  sintaxe; o rodapé do prompt mostra `F1 regex help`.
- **Um regex que não compila** é recusado numa linha, com a mensagem da biblioteca:
  `Invalid regex: ...`, ou `Invalid regex: too big`. A função que faz essa linha saiu do
  filtro de linhas para `search::regex_error`, e os dois a usam.

## Decisões

- **Um casamento vazio não é um achado.** `x*` casa com o texto vazio em toda posição, e
  `^` ou `$` só com ele. A busca segue adiante a partir do caractere seguinte; um regex
  que só casa com o vazio diz "not found".
- **`^` e `$` são o começo e o fim da linha** no texto, porque a busca é linha a linha.
  Na leitura de um arquivo aos poucos (o que decide se o próximo arquivo marcado tem o
  termo), o fim de linha é tirado antes de casar, para `$` valer ali também.
- **O Espaço do Ctrl+V leva o regex** (a pergunta do BACKLOG): continua a busca no
  arquivo aberto e passa aos próximos arquivos marcados com o mesmo regex.
- **O Ctrl+S não tem regex.** Ele tem termos com AND, OR e NOT, e o termo é
  compartilhado com o visualizador. Um regex deixado pelo visualizador é lido como texto
  quando o prompt do Ctrl+S abre, e o F4 dele não o traz de volta.
- **Hex vem antes de regex** quando os dois estão ligados (não acontece pelo F4).
- **O realce fica como é:** só o achado atual. O item do BACKLOG pedia realçar todos os
  casamentos na tela; fica para depois, porque muda o desenho de todos os modos e vale
  igual para a busca por texto.

## Segurança

- A biblioteca `regex` casa em tempo linear no tamanho do que lê, sem retrocesso: nem
  um padrão digitado nem um arquivo hostil a fazem demorar mais que isso.
- **Limite de 4 MiB** para cada expressão compilada (`size_limit`), para um padrão
  como `\w{9000}{9000}` não tomar a memória. O filtro de linhas segue com o limite
  padrão da biblioteca.
- Os limites que já existiam valem: a linha de até 1 MiB na leitura aos poucos, os
  blocos da busca no texto em janelas.

## Limites conhecidos

- **Texto em janelas e hex de arquivo grande** (a outra pergunta do BACKLOG): a busca
  nos bytes lê blocos de 4 MiB com 64 KiB de sobreposição. Um casamento mais longo que a
  sobreposição, atravessando o fim de um bloco, não é achado, e um casamento guloso
  cortado pelo fim do bloco pode aparecer mais curto. O mesmo limite já valia para o
  texto simples; com `.*` fica mais fácil de encontrar.
- **Em bytes**, `.` não casa com um byte que não seja UTF-8 válido, e `\xFF` é o
  caractere U+00FF, não o byte. Para bytes exatos há o modo hex.
- **Para trás**, os casamentos são contados da esquerda, sem sobreposição: o achado é o
  último deles que começa antes do cursor.

## Testes

- `search::tests`: achar numa linha para frente e para trás (posições em caracteres, com
  acentos), F2, o casamento vazio, `^` a partir do meio da linha, bytes para frente e
  para trás, um regex inválido e um grande demais, hex antes de regex, a leitura linha a
  linha, o ciclo do F4.
- `app::tests`: F4 no prompt, a busca e o Espaço com regex, o modo guardado, o regex
  inválido na nota; o Ctrl+S lendo como texto.
- `viewer::tests`: o regex nos bytes, em hex.
- `viewer::text_window::tests`: o regex no texto em janelas, nos dois sentidos.

Não testado à mão no programa rodando: PDF, árvore (JSON), comparação (J) e livros, que
usam os mesmos métodos.
