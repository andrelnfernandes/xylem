# JFC: comparar dos archivos

`J` en la ventana de archivos muestra dos archivos lado a lado, la versión más
antigua a la izquierda y la más reciente a la derecha, desplazándose juntas. Las
líneas que solo están a la izquierda salen en rojo, las que solo están a la
derecha en verde, y en una línea que cambió se resalta la parte que cambió. Solo
muestra: no se fusiona, edita ni guarda nada. Para carpetas, usa
[Comparar](compare.md) (`C`).

Es la `j` minúscula. Una letra mayúscula en la ventana de archivos salta al
nombre que empieza por ella, como en todos los demás comandos de letra.

## Qué archivos

`J` elige los dos archivos con la primera de estas reglas que se cumpla:

1. **Dos archivos marcados.** Con uno, o con más de dos, marcados, `J` dice "Tag
   two files to compare them, or use J on one" y sigue con las reglas 2 y 3 para
   el archivo bajo el cursor. Con exactamente dos, se comparan, el de fecha de
   modificación más antigua a la izquierda. Pueden estar en directorios
   distintos (Branch, Showall). Ambos deben ser archivos regulares (o, en este
   disco, enlaces a uno): un FIFO o un dispositivo se rechaza con "NAME is not
   a file", igual que si está bajo el cursor.
2. **Pantalla dividida** ([F8](split.md)). El archivo bajo el cursor se compara
   con el archivo del mismo nombre en el directorio de la otra ventana, el
   actual a la izquierda. Si la otra ventana muestra el mismo directorio en el
   mismo disco, sería el mismo archivo, así que esta regla se omite.
3. **En otro caso**, un prompt pide el otro archivo, con el directorio actual ya
   escrito. **F2** abre el [selector](picker.md), que aquí acepta archivos. El
   prompt solo admite una ruta de este disco: cuando la ventana muestra una
   máquina remota o el interior de un archivo comprimido, la ruta que escribes
   es un archivo de este disco, y el prompt lo indica. Una ruta que no existe, o
   que no es un archivo, se informa y el prompt sigue abierto.

Cada lado se lee como lo lee **V**: la codificación de texto detectada, los
archivos `.gz`, `.xz`, `.zst` y `.bz2` descomprimidos, archivos dentro de un
archivo comprimido, archivos en una máquina remota. Ambos archivos se leen
enteros, hasta el límite de tamaño del visor (abajo), antes de que se abra la
comparación: en una red lenta esto tarda un momento, y Esc no puede detener esa
lectura.

## La pantalla

Un encabezado para cada lado con su nombre, tamaño y fecha (y la codificación,
cuando no es UTF-8), las líneas con los números de cada archivo (un lado sin
línea en ese punto muestra un relleno) y una línea de estado: cuántas
diferencias, y cuántas líneas se quitaron (`−`), se añadieron (`+`) y cambiaron
(`~`).

Mientras se calcula el diff, lo que ocurre en segundo plano, ambos textos se
muestran sin alinear y el estado dice `Comparing…`.

El ratón no hace nada en la comparación, la rueda incluida: desplázate con las
teclas.

## Teclas

| Tecla | Qué hace |
|---|---|
| Up, Down, PgUp, PgDn, Home, End | desplazan ambos lados juntos |
| Left, Right | desplazan hacia los lados (no con el ajuste de líneas activado) |
| `}` | diferencia siguiente |
| `{` | diferencia anterior |
| Tab | pasa el foco al otro lado |
| `S` | intercambia los lados |
| `O` | prueba la siguiente codificación de texto en el lado con el foco |
| `W` | ajusta las líneas largas (las columnas siguen alineadas línea a línea; Up, Down, PgUp y PgDn se mueven entonces por línea de pantalla, para que una línea más alta que la pantalla se pueda leer entera) |
| `F`, `B` | buscar hacia delante o hacia atrás, en ambos lados, empezando por el lado con el foco |
| Space | siguiente coincidencia, en la misma dirección que la última búsqueda |
| `+`, `-` | siguiente coincidencia, hacia delante o hacia atrás |
| Esc | detiene una comparación que aún está en curso; Esc de nuevo cierra la vista |

La búsqueda funciona como en [el visor](viewer.md#búsqueda) y mira en ambos
lados. Dentro del prompt de búsqueda, F3 invierte la dirección, como allí.

## Qué dice el estado

- **Comparing…**: el diff aún se está calculando.
- **Files are identical (N lines)**: ambos lados se leyeron enteros y sus bytes
  coinciden: los bytes tal como se leyeron, así que un lado `.gz` se compara
  descomprimido.
- **Same text; the bytes differ (BOM, final newline or encoding)**: las líneas
  coinciden, pero los archivos no: uno tiene una marca de orden de bytes (BOM),
  o un salto de línea al final que al otro le falta, o el mismo texto en otra
  codificación (UTF-8 y CP1252, por ejemplo). No se marca nada, pues todas las
  líneas son iguales.
- **Identical except line ends (CRLF/LF)** o **Identical except trailing
  spaces**: las únicas diferencias son esas, y aun así se marcan. Los espacios
  al final de una línea que cambió siguen visibles.
- **(approximate: took too long)**: el diff alcanzó su límite de tiempo. Lo que
  muestra es correcto, pero los bloques cambiados pueden ser más grandes de lo
  necesario. En este caso nunca dice "identical".
- **(compared up to line N: a side was cut)**: un lado era mayor que el límite
  (abajo) y solo se leyó su comienzo. La comparación se detiene en la última
  línea leída del lado cortado; el resto del otro lado no se muestra como
  añadido, y los archivos nunca se dan por idénticos. **(compared up to lines N
  and M: a side was cut)** es lo mismo cuando los dos lados se detienen en
  líneas distintas y no está claro cuál se cortó (los dos, por ejemplo). Un lado
  leído exactamente hasta el límite cuenta como cortado, pues el archivo puede
  continuar.
- **Binary files are identical (N bytes)** o **Binary files differ at byte N
  (sizes A and B)**: si alguno de los lados se abre en hexadecimal, los archivos
  se comparan byte a byte, sin líneas, tal como están guardados: un archivo
  comprimido no se descomprime aquí. Esc lo detiene
  (`Comparison stopped (at byte N)`).
- **Comparison stopped**: Esc detuvo un diff antes de que terminara; Esc de
  nuevo cierra la vista.
- **Cannot compare: …**: un lado no se pudo leer (sigue el motivo).
- **Not found**: la búsqueda no encontró nada.
- **Nothing to search in a byte comparison**: `F` y `B` no tienen nada que
  mirar ahí.
- **Search stopped (took too long): Space continues**: una búsqueda que tardó
  más de 300 ms en un paso se detiene, y Space continúa desde ahí.

Los caracteres de control y los de dirección del texto se muestran como `·`,
como en el visor, para que un cambio que se escondería en ellos siga viéndose.
Por la misma razón, los archivos de log se comparan por su texto en bruto: sus
secuencias de escape se muestran como `·`, y dos logs que solo difieren en los
colores son distintos. Las tablas (CSV, SQLite y similares) se comparan como
texto, o como bytes si se abren en hexadecimal, nunca como tablas.

## Límites

Los archivos se tratan como hostiles, así que todo tiene un límite.

- **Tamaño:** cada lado se lee hasta `viewer_max_size` (**L** en la página 2 de
  la [configuración](configuration.md)); un archivo remoto, hasta el límite del
  visor para ellos. Un archivo mayor solo se compara en su comienzo, y el
  encabezado lo indica. La lectura por ventanas que usa el visor para los
  archivos de texto grandes no se aplica: el diff necesita todas las líneas.
- **Tiempo:** el diff tiene 3 segundos. Pasado ese tiempo, termina con un
  resultado correcto pero menos ajustado y dice `approximate`. Esc lo detiene
  antes.
- **Líneas:** hasta 1 000 000 de líneas por lado; el resto no se compara y el
  estado dice dónde se detuvo.
- **Palabras:** el resaltado de lo que cambió dentro de una línea solo se hace
  en líneas de hasta 10 000 caracteres; una línea más larga se marca entera.
- **Búsqueda:** cada paso de una búsqueda tiene 300 ms.

## Lo que no hace

- Fusionar, editar, aplicar cambios o guardar un parche.
- Comparar carpetas: eso es [Comparar](compare.md) (`C`).
- Comparar tres archivos.
- Ignorar los espacios en blanco como opción: solo te avisa cuando esa es la
  única diferencia.
