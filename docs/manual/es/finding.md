# Encontrar archivos y carpetas

Xylem tiene varias formas de encontrar cosas. Cada una responde a una pregunta
distinta, y se dividen en tres grupos: ir a un sitio, filtrar la lista y mirar
dentro de los archivos.

| Quieres | Tecla | Qué obtienes |
|---|---|---|
| *Esa* carpeta, por trozos de su nombre | `\|` en el árbol | el cursor del árbol va allí ([Búsqueda aproximada](fuzzy.md)) |
| *Ese* archivo de la lista, por trozos de su nombre | `\|` en la ventana de archivos | el cursor de archivos va allí ([Búsqueda aproximada](fuzzy.md)) |
| Una ruta que conoces, nivel a nivel | `\` o `/` | el cursor del árbol sigue lo que escribes ([Treespec](treespec.md)) |
| El siguiente nombre que empieza por una letra | Shift+letra | el cursor va allí ([La ventana del árbol](tree.md)) |
| Los archivos con este nombre, fecha o tamaño | `F` | la lista muestra solo esos, hasta que se cambie ([Filespec](filespec.md)) |
| Los archivos con estas palabras en su nombre o su texto, o que cumplen una condición | `K` | los resultados mientras escribes; Enter los convierte en la lista ([seeK](sql.md)) |
| Los archivos marcados que contienen este texto | Ctrl+S | los demás se desmarcan ([Buscar en archivos marcados](search.md)) |

## Ir a un sitio

La **búsqueda aproximada** (`|`), **Treespec** (`\`, `/`) y **Shift+letra**
mueven el cursor, y no cambian nada más. Usa `|` cuando recuerdas un trozo del
nombre pero no dónde está; Treespec cuando conoces la ruta; Shift+letra para
saltar dentro de la carpeta en la que estás.

## Filtrar la lista

El **Filespec** (`F`) y **seeK** (`K`) deciden qué archivos muestra la
ventana de archivos, y el filtro se mantiene hasta que lo cambias: el título
de la ventana lo muestra. `F` es para nombres, fechas y tamaños; seeK para
palabras del nombre o del texto, o una condición SQL sobre todo lo que Xylem
sabe de un archivo. Se aplican juntos, y Ctrl+T marca después todos los
archivos que pasaron.

seeK busca en la carpeta y sus subcarpetas, leyendo del disco las que aún no
están registradas; Tab en su caja lo cambia a esta carpeta, la lista, los
archivos marcados o el disco entero. Enter convierte los resultados en la
lista. Un catálogo del disco (Alt+N en la caja) hace que el disco entero responda en
segundos.

## Mirar dentro de los archivos

**seeK** (`K`) lee por sí solo el texto de los archivos, y es instantáneo en
una rama indexada con Alt+N en su caja: las palabras encuentran archivos por su nombre o
su texto, y `content LIKE '%texto%'` es parte de una condición. **Ctrl+S**
busca un trozo de texto en los archivos marcados y desmarca los que no lo
tienen, y Ctrl+V muestra después cada coincidencia.

Paso a paso: [encontrar archivos por palabras](howto-seek-words.md),
[indexar una carpeta](howto-seek-index.md) y
[buscar en todo el disco](howto-seek-disk.md). Un índice ocupa espacio en la
caché de Xylem, cerca del 40% del texto que cubre:
[las medidas](sql.md#el-espacio-que-ocupa-un-índice).

Los dos leen UTF-8, UTF-16 y Windows-1252. Se diferencian en lo que dejan:
seeK convierte los archivos encontrados en la lista y no marca nada; Ctrl+S
se queda en la lista que tiene, quita la marca a los archivos sin el texto y
guarda el texto para **Espacio** en Ctrl+V. Ctrl+S también busca bytes (hex).

## Marcar lo encontrado

Todas estas formas terminan en marcas cuando quieres actuar sobre muchos
archivos:

- `|`: Ctrl+T marca el resultado elegido; Alt+T marca la lista.
- `K`: Ctrl+T en la caja marca el resultado elegido; después de Enter, Ctrl+T
  marca toda la lista.
- `F`: Ctrl+T marca todos los archivos que pasaron.
- Ctrl+S deja marcados solo los archivos que tienen el texto.

Después Ctrl+C, Ctrl+M, Ctrl+D y Batch actúan sobre los archivos marcados.
Consulta [Marcas](tagging.md).
