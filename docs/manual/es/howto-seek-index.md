# Indexar una carpeta para encontrar palabras al instante

Este procedimiento hace un índice de las palabras de `~/projects`, para que
seeK responda a una búsqueda de palabras desde el índice en lugar de leer los
archivos.

## Paso a paso

1. En el árbol, coloca el cursor sobre `projects`, pulsa `K` y escribe
   `landlock`. La fila `Text` dice que los archivos se leyeron del disco:
   `○ 93 files read from the disk, no index here`.
2. Pulsa Alt+N. Se abren los índices; el pie nombra la carpeta que indexa W:
   `W words of ~/projects`.
3. Pulsa `W`. Xylem lee los archivos de texto de la carpeta y sus subcarpetas y
   guarda sus palabras. El pie dice lo que hizo: `Indexed
   /home/user/projects: 64 files indexed, 0 already up to date; left out:
   29 binary`.
4. Pulsa Esc. La caja busca otra vez, y la fila `Text` dice ahora `● the
   index of this folder answered for all 93 files`.

![Los cuatro pasos: landlock leído del disco, Alt+N, W indexando la carpeta y Esc con el índice respondiendo](../../screenshots/howto-seek-index.gif)

Alt+W en la caja hace los pasos 2 y 3 con una sola tecla.

## Mantenerlo al día

El índice no se actualiza solo. Un archivo cambiado después de indexarse (otro
tamaño o fecha) lo vuelve a leer la caja, así que la respuesta nunca es
incorrecta, solo más lenta. Para poner el índice al día, abre los índices con
Alt+N y pulsa Enter sobre su línea: solo se vuelven a leer los archivos que
cambiaron, y los que ya no están se descartan.

En el directorio personal del autor, 949 174 archivos, el primer índice tardó 6
minutos y 21 segundos; actualizarlo después de que cambiaran 27 archivos tardó
12 segundos.

## Lo que cuesta

El índice es una copia de las palabras de los archivos de texto, guardada en la
caché de Xylem (`~/.cache/xylem/index`). Su tamaño sigue a la cantidad de
texto, no al tamaño de la carpeta: los archivos binarios solo se marcan como
binarios. Una carpeta de código fuente o de registros puede tener un índice de
cerca de la mitad de su texto; una carpeta de fotos y vídeos, uno pequeño.
[El espacio que ocupa un índice](sql.md#el-espacio-que-ocupa-un-índice) tiene
las medidas, y [otro procedimiento](howto-seek-space.md) muestra cómo ver y
eliminar índices.

Quedan fuera del índice: los archivos binarios, los archivos de más de 64 MiB,
los enlaces simbólicos, y las carpetas y archivos de `index_ignore` (`.git`,
`target`, `node_modules`, `.ssh`, `.gnupg`, `.env`, `*.key`, `*.pem`,
`id_rsa`, `id_ed25519`). La caja los lee por sí sola, y la fila `Text` muestra
entonces `◐` y dónde está la mayoría de ellos.

## Cuándo indexar

- **Vale la pena:** una carpeta en la que buscas palabras a menudo, con mucho
  texto: código, notas, registros, correo exportado como texto.
- **No vale la pena:** una carpeta en la que buscas una sola vez, o una de
  fotos, vídeos y archivos comprimidos, donde hay poco texto que guardar. Una
  búsqueda por nombre, fecha o tamaño nunca necesita un índice.

Véase también: [seeK](sql.md#un-índice), [encontrar archivos por palabras](howto-seek-words.md),
[un catálogo del disco entero](howto-seek-disk.md).
