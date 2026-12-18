# Plano: expressões regulares no W (`REGEXP`)

Pedido do autor em 2026-12-02 (BACKLOG, "Regular expressions in W"); feito em
2026-12-18, na branch `w-regexp`.

## O que havia

A condição SQL do W, do Ctrl+W, do filtro de tabelas (`&` numa tabela) e do Batch tem
`LIKE` e `ILIKE` para texto, com `%` e `_`. Nomes como `log-2026.txt` contra
`log-26.txt`, ou "termina em `.bak` ou `.tmp`", não se dizem com eles.

Os quatro leem a condição com o mesmo parser (`src/viewer/sql_filter.rs`) e a avaliam
linha a linha, ou arquivo a arquivo, com `eval_expr`.

## O que mudou

Um operador novo, ao lado de `LIKE` e `ILIKE`:

```
name REGEXP '^log-[0-9]{4}'
name NOT REGEXP '\.(bak|tmp)$'
```

- **Acha em qualquer parte do texto**, como o `REGEXP` do MySQL e do SQLite e o `grep`.
  Para o texto inteiro, `^` e `$`.
- **Diferencia maiúsculas**, como o `LIKE` daqui. Para ignorar, `(?i)` no começo do
  padrão.
- **O padrão é um texto entre aspas.** Uma coluna ou um número no lugar dele é recusado:
  `REGEXP takes a pattern in quotes`.
- **`NOT REGEXP`** é a negação, como `NOT LIKE`.
- **Um valor que não é texto** (um número, uma data) é casado como aparece escrito.
- **Uma célula vazia** não casa com padrão nenhum, nem com `.*`. `NOT REGEXP` sobre ela
  é verdadeiro, como `NOT LIKE` aqui.
- **Vale nos quatro lugares** que leem a condição, porque o parser é um só: W, Ctrl+W, o
  filtro de tabelas e as condições do Batch.

## Como

- `Expr::Regexp { expr, pattern }` na árvore. O padrão é compilado quando a condição é
  lida (`parse_regexp`), uma vez: a avaliação por arquivo ou por linha só casa.
- `Regexp` embrulha o `regex::Regex` para a árvore continuar comparável (`PartialEq`
  pelo texto do padrão).
- A compilação usa `model::regex_build::build`, o mesmo do Filespec e do Rename em lote:
  limite de 8 MiB para a expressão compilada, e o erro numa linha com a coluna
  (`invalid regex /a(b/ at column 2: ...`).
- `columns_in` e `check_calls` (as duas funções que percorrem a árvore fora da
  avaliação) passam pelo lado esquerdo do operador.

## Segurança

- Nomes de arquivo e células são hostis. A biblioteca `regex` casa em tempo linear no
  tamanho do texto, sem retrocesso.
- O limite de tamanho impede um padrão digitado (`\w{9000}{9000}`) de tomar a memória;
  ele é recusado ao ler a condição.
- Compilar e casar só usam memória: nenhuma chamada nova ao sistema, onde quer que a
  condição seja avaliada.

## Não feito

- **`IREGEXP`** ou outro nome para a forma que ignora maiúsculas: `(?i)` já serve, e não
  há palavra-chave padrão para isso.
- **Padrão vindo de uma coluna** (`a REGEXP b`): pediria compilar por linha.
- **Nomes que não são UTF-8** são vistos pelo W como texto com o caractere de
  substituição, como nos outros operadores.

## Testes

- `viewer::sql_filter::tests`: acha em qualquer parte, âncoras, maiúsculas e `(?i)`,
  `NOT REGEXP`, junto de `AND`/`OR`, números, célula vazia; padrão inválido, grande
  demais e fora de aspas; colunas e igualdade da árvore.
- `model::query::tests`: o W por nome, extensão e pasta, com `contains()` ao lado, e o
  erro do padrão.

Não testado à mão no programa rodando.
