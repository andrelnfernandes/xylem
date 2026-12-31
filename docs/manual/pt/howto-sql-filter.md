# Escolher arquivos com uma condição SQL

Este procedimento lista os arquivos JPG maiores que 1 MB localizados em
qualquer ponto abaixo de `~/projects` e os marca, prontos para Copiar, Mover ou
Excluir.

## Passo a passo

1. Na árvore, posicione o cursor sobre `projects` e pressione `K`. A caixa do
   seeK abre, procurando na pasta e nas subpastas.
2. Digite `ext = 'jpg' AND size > 1000000`. Os arquivos que atendem à condição
   aparecem enquanto você digita.
3. Pressione Enter. A janela de arquivos os lista, no Branch.
4. Pressione Ctrl+T. Os arquivos exibidos na lista são marcados.

![Os quatro passos: K em projects, a condição digitada com os 12 arquivos que ela acha, Enter, e os 12 arquivos marcados com Ctrl+T](../../screenshots/howto-sql-filter.gif)

O título da janela de arquivos exibe a busca: `seeK: ext = 'jpg' AND
size > 1000000 · in ~/projects and subfolders (12)`. Esc volta à pasta, sem a
busca; as marcas são preservadas. `K` abre a caixa de novo com a mesma
condição, para alterá-la.

## Como escrever a condição

A condição corresponde ao que se segue a `WHERE` em uma consulta SQL. Textos
ficam entre aspas simples e números são escritos inteiros.

| Para manter | Condição |
|---|---|
| arquivos modificados na última semana | `age_days < 7` |
| arquivos Markdown e de texto | `ext IN ('md', 'txt')` |
| nomes iniciados por `report` | `name LIKE 'report%'` |
| nomes como `log-2026.txt`, por uma expressão regular | `name REGEXP '^log-[0-9]{4}'` |
| arquivos ainda não marcados | `NOT tagged` |
| arquivos que contenham um texto | `content LIKE '%invoice%'` |

[Uma condição SQL](sql.md#uma-condição-sql) lista todas as colunas
disponíveis.

## Quando não se comporta como esperado

- **`No column "jpg"`.** O texto foi digitado sem aspas. `ext = jpg` compara
  duas colunas entre si; `ext = 'jpg'` compara o valor com a sequência de texto.
- **Nada é encontrado.** A caixa diz qual parte da condição nenhum arquivo
  atende, e o que a lista deixa de fora (arquivos ocultos, o filespec).
- **Arquivos esperados não aparecem.** Veja a linha `Where`: Tab muda onde a
  caixa procura (marcados, a lista, esta pasta, pasta e subpastas, o disco
  todo), e F2 escolhe outra pasta.
- **`content` solicita confirmação antes de executar.** Só pergunta quando os
  arquivos a ler somam mais de 2 GiB, ou estão em outra máquina.

Veja também: [Filespec](filespec.md), [Marcações](tagging.md),
[copiar arquivos mantendo os caminhos](howto-copy-with-paths.md),
[encontrar arquivos pelas palavras](howto-seek-words.md),
[usar o que o seeK encontrou](howto-seek-use.md).
