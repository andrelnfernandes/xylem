# Ver y liberar el espacio de los índices

Este procedimiento lista los índices que guarda seeK, con lo que ocupa cada uno,
y elimina uno de ellos.

## Paso a paso

1. En el árbol, pulsa `K` para abrir la caja de seeK.
2. Pulsa Alt+N. Se abren los índices, una línea por cada uno: un índice de
   palabras con su tamaño, un catálogo de un disco con su número de archivos, y
   la fecha en que se hizo cada uno. Aquí `W` y `F` hacen antes uno de cada.
3. Ve al índice que deseas eliminar y pulsa Del. Xylem pregunta: `Delete the index
   of the words of /home/user/projects? (it can be made again)`.
4. Pulsa `Y`. El pie dice `The index of /home/user/projects was
   deleted`, y su línea desaparece.

![Los cuatro pasos: K, Alt+N con W y F haciendo un índice y un catálogo, Del sobre el índice e Y eliminándolo](../../screenshots/howto-seek-space.gif)

Eliminar un índice libera su espacio y nada más: no se toca ningún archivo de la
carpeta. seeK vuelve entonces a leer los archivos, como antes del índice.

## Cuánto espacio

Un índice de palabras ocupa espacio en proporción al texto de los archivos que
cubre. Medido en Linux, con el `index_ignore` por defecto:

| Carpeta | Archivos | Índice | Hecho en | Actualizado en |
|---|---|---|---|---|
| el código fuente de Xylem (148 MB, unos 9,3 MB de ellos texto) | 19 810, de ellos 3505 de texto | 3,9 MB | 1,1 s | 0,3 s |
| el directorio personal del autor | 949 174, de ellos 447 112 de texto | cerca de 1 GB | 6 min 21 s | 12 s |

Un catálogo de un disco ocupa unos 60 bytes por archivo: 110 MB para 1,8
millones de archivos.

Los índices se guardan en la caché de Xylem, en carpetas que solo tú puedes leer:

| | Linux, macOS, BSD | Windows |
|---|---|---|
| Índices de palabras | `~/.cache/xylem/index` | `%LOCALAPPDATA%\xylem\cache\index` |
| Catálogos | `~/.cache/xylem/catalog` | `%LOCALAPPDATA%\xylem\cache\catalog` |

Fuera de Windows, `XDG_CACHE_HOME` cambia el lugar de `~/.cache`. Eliminar esas
carpetas elimina todos los índices; Alt+N no lista entonces ninguno.

La línea superior de los índices los cuenta: `1 index kept in Xylem's cache`.

Véase también: [un índice](sql.md#el-espacio-que-ocupa-un-índice),
[indexar una carpeta](howto-seek-index.md),
[encontrar lo que llena el disco](howto-disk-space.md).
