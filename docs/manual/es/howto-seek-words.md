# Encontrar archivos por las palabras que contienen

Este procedimiento encuentra los archivos bajo `~/projects` que mencionan
`landlock`, en su nombre o en su texto, y luego conserva solo los grandes con
una condición.

## Paso a paso

1. En el árbol, coloca el cursor sobre `projects` y pulsa `K`. Se abre la caja
   de seeK, que busca en la carpeta y sus subcarpetas.
2. Escribe `landlock`. Los archivos que tienen una palabra que empieza así
   aparecen mientras escribes, cada uno con la primera línea donde se encontró.
3. Pulsa Ctrl+U y escribe `words('landlock*') AND size > 50000`. Es la misma
   búsqueda, ahora como condición SQL, con un tamaño añadido.
4. Pulsa Enter. La ventana de archivos lista los archivos encontrados.

![Los cuatro pasos: K en projects, landlock escrito con los 2 archivos que encuentra, la condición con words() y un tamaño, y Enter listando los 2 archivos](../../screenshots/howto-seek-words.gif)

El título de la ventana de archivos muestra la búsqueda: `seeK: words('landlock*') AND
size > 50000 · in ~/projects and subfolders (2)`. Esc vuelve a la carpeta, sin
la búsqueda. `K` abre la caja otra vez con el mismo texto, para cambiarlo.

## Palabras o una condición

Lo que se escribe se lee como palabras salvo que tenga `=`, `<`, `>`, `!`, un
paréntesis o un texto entre comillas. La línea de la caja empieza por
`Words ▸` o `SQL ▸`, y la fila `↳` debajo dice cómo se leyó.

| Escrito | Encuentra |
|---|---|
| `landlock` | archivos con `landlock` en el nombre, o con una palabra del texto que empieza así |
| `landlock seccomp` | archivos con las dos palabras, cada una en el nombre o en el texto, en cualquier orden |
| `words('landlock*')` | lo mismo que `landlock` para el texto, dentro de una condición |
| `content LIKE '%Landlock::new%'` | archivos cuyo texto tiene ese fragmento, en cualquier lugar de una palabra |

Las mayúsculas y los acentos no cuentan: `acao` encuentra `Ação`.

## Qué se lee

Sin un [índice](howto-seek-index.md), la caja lee el texto de cada archivo que
el resto de la condición deja abierto, cuando dejas de escribir. La fila
`Text` los cuenta: `○ 93 files read from the disk, no index here`. Esc detiene
la lectura y conserva lo encontrado.

Los archivos binarios no se leen, y por eso no se encuentran por su texto: un
byte cero en los primeros 8 KiB hace binario un archivo. Los PDF y los archivos
de Office son binarios aquí: la condición llega a ellos por sus metadatos
(`title`, `author`, `pages`), no por su texto. Tampoco se leen los archivos de
más de 256 MiB ni los enlaces simbólicos.

## Cuando no hace lo que esperas

- **`No column "landlock"`.** Se puso una palabra en una condición sin
  `words()`: `landlock AND size > 50000` lee `landlock` como una columna.
- **Falta un archivo que sabes que tiene la palabra.** Puede ser binario, un
  PDF, o estar fuera del lugar de la fila `Where`. Cuando no se encuentra nada,
  la caja dice cuántos archivos no se leyeron, y por qué.
- **La caja pregunta antes de leer.** Pregunta cuando los archivos que debe
  leer suman más de 2 GiB, están en otra máquina o están en el disco entero.

Véase también: [seeK](sql.md), [un índice de palabras](howto-seek-index.md),
[usar lo que encontró seeK](howto-seek-use.md).
