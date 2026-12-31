# Encontrar arquivos pelas palavras que contêm

Este procedimento acha os arquivos abaixo de `~/projects` que mencionam
`landlock`, no nome ou no texto, e depois mantém só os grandes com uma
condição.

## Passo a passo

1. Na árvore, posicione o cursor sobre `projects` e pressione `K`. A caixa do
   seeK abre, procurando na pasta e nas subpastas.
2. Digite `landlock`. Os arquivos que têm uma palavra começando por ele
   aparecem enquanto você digita, cada um com a primeira linha em que foi
   encontrado.
3. Pressione Ctrl+U e digite `words('landlock*') AND size > 50000`. É a mesma
   busca, agora como uma condição SQL, com um tamanho a mais.
4. Pressione Enter. A janela de arquivos lista os arquivos encontrados.

![Os quatro passos: K em projects, landlock digitado com os 2 arquivos que ele acha, a condição com words() e um tamanho, e Enter listando os 2 arquivos](../../screenshots/howto-seek-words.gif)

O título da janela de arquivos exibe a busca: `seeK: words('landlock*') AND
size > 50000 · in ~/projects and subfolders (2)`. Esc volta à pasta, sem a
busca. `K` abre a caixa de novo com o mesmo texto, para alterá-lo.

## Palavras ou uma condição

O que se digita é lido como palavras, a menos que tenha `=`, `<`, `>`, `!`,
um parêntese ou um texto entre aspas. A linha da caixa começa com `Words ▸`
ou `SQL ▸`, e a linha `↳` abaixo dela diz como foi lido.

| Digitado | Acha |
|---|---|
| `landlock` | arquivos com `landlock` no nome, ou com uma palavra do texto que começa com ele |
| `landlock seccomp` | arquivos com as duas palavras, cada uma no nome ou no texto, em qualquer ordem |
| `words('landlock*')` | o mesmo que `landlock` para o texto, dentro de uma condição |
| `content LIKE '%Landlock::new%'` | arquivos cujo texto tem esse trecho, em qualquer ponto de uma palavra |

Maiúsculas e acentos não contam: `acao` acha `Ação`.

## O que é lido

Sem um [índice](howto-seek-index.md), a caixa lê o texto de cada arquivo que
o resto da condição deixa em aberto, assim que você para de digitar. A linha
`Text` os conta: `○ 93 files read from the disk, no index here`. Esc
interrompe a leitura e mantém o que foi encontrado.

Arquivos binários não são lidos, e por isso não são achados pelo texto: um
byte zero nos primeiros 8 KiB torna um arquivo binário. Arquivos PDF e do
Office são binários aqui: a condição chega a eles pelos metadados (`title`,
`author`, `pages`), não pelo texto. Arquivos acima de 256 MiB e links
simbólicos também não são lidos.

## Quando não se comporta como esperado

- **`No column "landlock"`.** Uma palavra foi posta numa condição sem
  `words()`: `landlock AND size > 50000` lê `landlock` como uma coluna.
- **Falta um arquivo que você sabe que tem a palavra.** Ele pode ser binário,
  um PDF, ou estar fora do lugar indicado na linha `Where`. Quando nada é
  encontrado, a caixa diz quantos arquivos não foram lidos, e por quê.
- **A caixa pergunta antes de ler.** Ela pergunta quando os arquivos a ler
  somam mais de 2 GiB, estão em outra máquina ou estão no disco todo.

Veja também: [seeK](sql.md), [um índice de palavras](howto-seek-index.md),
[usar o que o seeK encontrou](howto-seek-use.md).
