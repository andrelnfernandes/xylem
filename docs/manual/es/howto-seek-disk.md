# Buscar en todo el disco con un catálogo

Este procedimiento hace un catálogo del disco y luego encuentra todos los
archivos `.mp4` que hay en él, también en carpetas fuera del árbol.

## Paso a paso

1. En el árbol, coloca el cursor sobre `projects` y pulsa `K`.
2. Pulsa Alt+N y después `F`. Xylem recorre el disco en que está `projects`,
   desde su cabecera, y guarda el nombre, el tamaño, las fechas y el
   propietario de cada archivo. Se añade una línea a los índices: `Files of
   the disk /home`, con su número de archivos y la fecha.
3. Pulsa Esc y después Tab. La fila `Where` pasa a `the whole disk`.
4. Escribe `ext = 'mp4'`. Los resultados llegan primero del catálogo; la línea
   bajo `Where` dice después que se comprobó el disco: `/home · checked the disk
   since the catalog of …: 33 folders, 0 new files`.
5. Pulsa Enter. Los resultados están fuera del árbol de la ventana, así que la
   caja pregunta si la cabecera del disco pasa a ser el árbol. Pulsa Enter otra
   vez: la ventana de archivos lista los archivos.

![Los cinco pasos: K en projects, Alt+N y F haciendo el catálogo, Esc y Tab hasta el disco entero, ext = 'mp4' encontrado desde el catálogo y Enter dos veces listando los 2 archivos](../../screenshots/howto-seek-disk.gif)

Cuando la cabecera del disco pasa a ser el árbol, lo registrado antes se
descarta, las marcas incluidas. Esc en la pregunta deja el árbol como estaba.

## Con y sin catálogo

Sin catálogo, seeK en el disco entero recorre todas las carpetas en cada
búsqueda, lo que tarda más o menos lo que `find /`. Con uno, los resultados del
catálogo llegan en segundos, y después el recorrido se hace como antes, para
añadir lo nuevo y quitar lo que ya no está. Cuando el recorrido termina, la
respuesta es la misma de las dos maneras.

El catálogo ocupa unos 60 bytes por archivo en la caché de Xylem
(`~/.cache/xylem/catalog`). En un disco Linux de 1,8 millones de archivos tardó
unos 20 segundos en hacerse y ocupó 110 MB. Guarda nombres, tamaños, fechas y
propietarios, no el texto de los archivos: una búsqueda de palabras en el disco
entero sigue leyendo los archivos, y pregunta antes.

El catálogo no se actualiza solo. Enter sobre su línea en los índices (Alt+N)
lo hace de nuevo.

## Cuando no hace lo que esperas

- **No aparece `the whole disk` en la fila.** En otra máquina, dentro de un
  archivo comprimido y en un montaje en la nube, seeK no busca en el disco
  entero.
- **Al principio falta un archivo que acabas de crear.** El catálogo no lo
  tiene; el recorrido lo encuentra un momento después.
- **Faltan los archivos ocultos.** El recorrido los deja fuera mientras los
  archivos ocultos no se muestran en el árbol.

Véase también: [el disco entero](sql.md#el-disco-entero),
[un catálogo del disco](sql.md#un-catálogo-del-disco),
[el espacio que ocupan los índices](howto-seek-space.md).
