# El visor

`V` abre el archivo en el visor (Autoview, F7, lo muestra junto a la lista). Desde el shell, `xy --view ARCHIVO` abre el visor con un solo archivo, y `COMANDO | xy --view -` con lo que escribe un comando, sin marco alrededor del texto; los dos vuelven al shell cuando el visor se cierra (consulta [La línea de comandos](cli.md#un-archivo-en-el-visor)). Los
archivos binarios se abren en hexadecimal. Un archivo grande en disco no se lee entero: el visor lee lo que muestra la pantalla a medida que avanza (consulta [Archivos grandes](#archivos-grandes)). Lo que no se puede leer así muestra solo el principio, hasta el límite de tamaño.
En un enlace a una carpeta (una unión, en Windows), `V` va a esa carpeta.
Las hojas de cálculo, CSV, DBF, SQLite y Parquet se abren como tabla (consulta [Tablas](tables.md)).
Una imagen PNG, JPEG, GIF, WebP o BMP se abre como imagen (consulta [Imágenes](#imágenes)).
Los cómics y los PDF se abren página a página (consulta [Cómics](#cómics) y [PDF](#pdf)).

| Tecla | Qué hace |
|---|---|
| ↑ ↓ PgUp PgDn Home End | desplazar |
| ← → | desplazar lateralmente |
| `H` | hexadecimal, desde cualquier otra vista; `H` de nuevo sigue al volcado, luego, en un archivo que no es texto, a sus secuencias de texto (véase más abajo), y una vez más vuelve a la vista en que se abrió el archivo. La línea de menú nombra las otras vistas del archivo, cada una con su tecla (en un árbol: `Hex Dump Text`); una vista a la que ninguna tecla lleva directamente desde donde estás aparece en minúsculas |
| `O` | siguiente codificación (UTF-8, CP850, 1252, CP437, 1251, KOI8-R, UTF-16) |
| `C` | activar o desactivar colores de sintaxis |
| `W` | activar o desactivar el ajuste de línea |
| `#` o `L` | activar o desactivar números de línea (en modo texto) |
| `2` `4` `8` | en un texto, una parada de tabulación cada tantas columnas; `0` vuelve a la que tenía Xylem al empezar (8, o el `-tN` de [`xy --view`](cli.md)). Se mantiene para los textos siguientes, hasta que Xylem termina |
| `g` o `:` | saltar a una línea (un desplazamiento de byte en hexadecimal, una fila en modo tabla), o a una parte del archivo: `40%` va al 40 % del camino |
| `I` | en hexadecimal, el [inspector de datos](#el-inspector-de-datos): los bytes bajo un cursor como números y fechas |
| `&` | muestra solo las líneas que coinciden, texto simple o regex ([filtrar líneas](filter.md)); en modo tabla, el filtro SQL |
| Ctrl+B | una línea de salida por registro o línea mostrada ([Batch en el visor](execute.md)) |
| `E` | editar el archivo; al volver a Xylem, el visor muestra el contenido nuevo en el mismo lugar (archivos binarios solo con un editor en [`[editors]`](execute.md)) |
| `D` | volcado: 64 bytes por línea, cada uno como un carácter de una página de códigos de un byte (`O` elige CP437, CP850, 1252, 1251 o KOI8-R); `D` de nuevo vuelve. `H` también llega al volcado, después del hexadecimal |
| Ctrl+D | con Git activado: qué cambió desde el último commit, y volver ([Git](git.md)) |
| `T` | tabla o texto, en un archivo que se abrió como tabla; renderizado o fuente, en un archivo Markdown. Desde el hexadecimal o el volcado, vuelve a la tabla, al árbol, al documento o a la imagen; en un archivo sin ninguno de ellos, va al texto |
| `U` | en la vista de los archivos marcados (Ctrl+V): desmarcar el archivo |
| `P` | en un archivo de audio o un vídeo: reproducirlo dentro del marco de Xylem ([Reproducir audio y vídeo](files.md#reproducir-audio-y-vídeo)); en la vista de los archivos marcados (Ctrl+V): el archivo anterior |
| Alt+P | en un vídeo: reproducirlo con el terminal entero |
| `m` | marca este lugar; `'` va a la marca y marca donde estabas, así que `'` otra vez vuelve: dos lugares de un texto, a una tecla el uno del otro. No en una tabla ni en una imagen |
| `y` o Ctrl+Insert | copiar la ruta del archivo al portapapeles |
| Esc o `Q` | cerrar |
| `V` o Enter | cierran también, por ser las teclas que abren el visor desde la lista; con `xy --view` no hacen nada |

## Búsqueda

**F** busca desde el principio, **B** hacia atrás desde el
final, **/** (o `S`) desde la página actual y **\\** hacia atrás desde ella;
**Space** continúa en la misma dirección, **+** y **-** eligen la dirección. La
coincidencia aparece resaltada. En el prompt de búsqueda, **F2** alterna la
distinción de mayúsculas y minúsculas (al ignorarlas, también vale para las
letras con acento: `AÇÃO` encuentra `ação`) y **F4** pasa por texto, expresión regular y hexadecimal
(pares de bytes como `4d 5a`). Un `*` en mitad del término coincide con
cualquier cosa en la misma línea (`error*disk`).

**Una expresión regular** encuentra `INV-\d{6}` o `ERROR .* timeout`, con la sintaxis
del [filtro de líneas](filter.md#expresiones-regulares); **F1** en el prompt la
muestra.

- **`^` y `$`** son el principio y el final de una línea, y una coincidencia se queda
  en una línea.
- **Las mayúsculas** se ignoran salvo que **F2** diga otra cosa; los acentos no se
  ignoran aquí.
- **Una coincidencia de nada** no es una coincidencia: `x*` solo encuentra donde hay
  una `x`.
- **En hex y en dump** busca en los bytes del archivo. Para bytes exactos está el modo
  hexadecimal: `.` no coincide con un byte que no sea UTF-8 válido.
- **Una expresión incorrecta** se rechaza con el motivo, y una que ocuparía más de
  4 MiB compilada es `too big`.
- **Ctrl+S** (los archivos marcados) no tiene expresión regular: allí el mismo texto
  se lee como términos simples.
- **En un archivo de más de 16 MiB**, leído a medida que se mueve la pantalla, una
  coincidencia de más de 64 KiB puede perderse donde se juntan dos de los bloques
  leídos.

**F3** cambia la dirección de la búsqueda, así que F solo hace lo que hace B: hacia delante desde el principio o hacia atrás desde el final.

## Lo que un programa escribió para un terminal

Un texto con las secuencias que un programa escribe para un terminal (`ls --color`, `git log --color`, una sesión guardada) o para una impresora (una página de manual) se muestra como lo mostraría el terminal, y nunca como llegó:

- **Los colores** (`ESC [31m`) se muestran como colores, y sus secuencias se quitan del texto.
- **La negrita y el subrayado** se muestran como dos colores, ya que una línea del visor lleva un color y nada más: el `ESC [1m` y el `ESC [4m` de un terminal, y las letras golpeadas dos veces con un retroceso de una página de manual (`N←N` es una `N` en negrita, `_←N` una subrayada). El texto con color propio lo conserva.
- **Cualquier otra secuencia se descarta**, ya que podría mover el cursor o escribir en el portapapeles (OSC 52), y la cabecera las cuenta, como en `[ANSI: 3 removed]`.
- **`H`** sigue mostrando los bytes tal como son, y una búsqueda mira el texto sin las secuencias.
- **En un archivo de más de 16 MiB**, leído a través de una ventana, las secuencias se muestran como `·`, como en cualquier texto.

El pie dice `Terminal`. Un [log](#logs) recibe esto y los colores de sus niveles; un parche conserva sus propios colores.

## Colores de sintaxis

El código fuente y los scripts se colorean en unos 150 lenguajes (Rust, Python,
shell, C, JavaScript, SQL, YAML, Markdown...), reconocidos por extensión, por
nombre (`Makefile`) o por la primera línea (`#!/bin/bash`). El valor
predeterminado es `syntax_highlight` (página 2 de la
[configuración](configuration.md)). Los colores se mantienen legibles sobre el
fondo del tema actual, y solo se colorean las primeras 20.000 líneas, y ninguna
línea de más de 10.000 caracteres, para que los archivos enormes nunca
ralenticen el visor.

## Markdown renderizado

Los archivos `.md` y `.markdown` se abren renderizados, también en Autoview, dentro de archivadores y comprimidos (`x.md.gz`), y el marco dice `RENDERED`. `T` muestra la fuente en el mismo lugar, y vuelve; `H` pasa por renderizado, hexadecimal y volcado.

Se ven títulos, negrita, cursiva, tachado, código, bloques de código con colores de sintaxis (`C` los apaga), listas anidadas y numeradas, listas de tareas (`[x]`), citas, líneas horizontales y tablas. Nunca se descarga nada, y un enlace no abre nada más que otro archivo Markdown a su lado (abajo):

- Un enlace muestra su dirección real junto al texto, como en `seguro <https://example.com>`, para que el texto no pase por otra dirección.
- Una imagen es una línea de texto: `[image] leyenda <foto.png>`.
- Un diagrama Mermaid es un bloque de código con la etiqueta `mermaid`.
- El HTML y los comentarios HTML siguen visibles como texto.
- El bloque YAML al inicio de un archivo es un bloque de código con la etiqueta `yaml`.

El texto siempre cabe en la ventana, así que `W` no hace nada aquí; ← → alcanzan las columnas de una tabla demasiado ancha. La búsqueda mira el texto de la pantalla, direcciones incluidas, y encuentra una frase que sigue en la fila siguiente. `g` y `#` cuentan las líneas de la fuente. Ctrl+B actúa sobre las líneas de la fuente, todas. `&` pasa al modo texto y filtra allí.

Un archivo de más de 8 MiB se abre como fuente, con un aviso. El renderizado también se detiene en el límite de tiempo (3 s, 100 ms en Autoview) o en su límite de memoria, y la cabecera dice entonces `(rendered only the start)`. Una tabla muestra como máximo 256 columnas. Los caracteres de control aparecen como `·`, incluidos los escritos como entidades, como `&#27;`.

**Seguir un enlace.** Con V, un enlace a un título del mismo archivo (`#install`), a otro archivo Markdown por una ruta relativa (`setup.md`, `docs/setup.md`) o a ambos (`setup.md#install`) se puede seguir. **Tab** y **Shift+Tab** eligen el siguiente o el anterior, y **Enter** sigue el elegido; sin enlace elegido en la pantalla, Enter cierra el visor, como antes. El otro archivo se abre en el mismo visor, renderizado, en el título que nombra el enlace, o al principio. Un título se nombra como lo nombra GitHub: minúsculas, espacios como `-`, sin el resto de la puntuación, así que `## Setup (Linux)` es `#setup-linux`, y un segundo título con el mismo nombre es `#setup-linux-1`. **Backspace** vuelve adonde estabas, a través de hasta 1.000 enlaces. Con el ratón activado, un clic en un enlace lo sigue, y un clic en `Backspace` en el pie vuelve atrás; los botones laterales del ratón (atrás, adelante) no llegan a Xylem. El pie muestra `Tab link` cuando hay enlaces, `Enter follow` cuando hay uno elegido en la pantalla y `Backspace back` cuando hay adónde volver.

Un archivo Markdown se trata como hostil, y un enlace nunca abre, ejecuta ni descarga otra cosa. Estos nunca se siguen y se muestran como antes, con su dirección junto al texto:

- un enlace con esquema: `https:`, `http:`, `file:`, `mailto:`, cualquier otro;
- una ruta absoluta (`/etc/x.md`, `//host/x.md`, `C:/x.md`), una ruta con `\`, `?` o un carácter de control;
- un archivo cuyo nombre no termina en `.md` o `.markdown`, incluido uno cuyo nombre real no termina así (un enlace `x.md` que es un enlace simbólico a `x.txt`);
- una ruta que sale de la carpeta del primer archivo abierto: por `..` por encima de ella o a través de un enlace simbólico; cuenta la ruta real;
- una carpeta, un dispositivo o cualquier cosa que no sea un archivo normal, y un archivo de más de 8 MiB (el límite del renderizado) o que no se renderiza;
- dentro de un archivo comprimido o en una máquina remota, un enlace a otro archivo: allí solo se siguen los enlaces a un título del mismo archivo.

Un enlace que no se puede seguir dice por qué en el aviso, y la vista se queda donde está. Autoview (F7) no sigue ningún enlace.

El propio Markdown oculta algunas cosas: definiciones de enlace que nada usa y celdas de tabla más allá de las columnas de la cabecera. Para verlo todo, `T` muestra la fuente. La cursiva y el tachado dependen de la terminal y de su fuente, por eso también tienen color propio.

## JSON, YAML y TOML

Un `.json` (también `.geojson`, `.har`, `.webmanifest`, y `.jsonc` y `.json5`, con comentarios y coma final), un `.yaml` o `.yml` y un `.toml` (también `Cargo.lock`) se abren como un árbol que se pliega, y el marco dice `TREE: JSON`. Un archivo minificado en una sola línea se lee tan fácil como cualquier otro. Un árbol de hasta 2.000 nodos se abre todo abierto; uno más grande muestra su primer nivel.

| Tecla | Acción |
|---|---|
| ↑ ↓ RePág AvPág Inicio Fin | mueve el cursor |
| → | abre el nodo (otra vez: entra en él) |
| ← | cierra el nodo, o va al de arriba |
| `Enter` | abre o cierra el nodo |
| `*` | abre todo lo que hay bajo el nodo |
| `k` | copia la ruta del nodo: `.servers[2].name` en JSON, `servers.2.name` en YAML y TOML. Una clave con un fin de línea, un carácter de control o de dirección del texto va entre comillas, con esos caracteres escapados (`\n`, `\u202e`), para que pegar la ruta en una shell nunca ejecute una línea de ella |
| `c` | copia el valor del nodo. Un texto, un número u otro valor simple se copia tal cual, el texto sin sus comillas. Un objeto o una lista se copia como JSON, sea cual sea el formato del archivo: en YAML y TOML, un valor que JSON no sabe escribir (una fecha, `1_000`, un alias) pasa a ser texto, y las anclas y las etiquetas quedan fuera. Un texto con un fin de línea, un carácter de control o de dirección del texto se copia entre comillas, con esos caracteres escapados. Un texto largo se copia entero: el árbol guarda sus primeros 4.096 caracteres, y el archivo se lee de nuevo para el resto. Dentro de un objeto o de una lista copiados como JSON, un texto sigue cortado en 4.096 caracteres, y la nota lo dice. Un valor o un nodo de más de 1 MiB no se copia |

El pie muestra la ruta del nodo bajo el cursor. La búsqueda (`F`, `B`, `/`) mira claves y valores, también dentro de nodos cerrados, y abre el camino hasta lo que encuentra. También encuentra una clave con su valor tal como los muestra la fila: `voted: false`, `label: "1"`. `T` muestra el texto en la línea del nodo, y vuelve; `H` pasa por árbol, hexadecimal y volcado. `&`, `g`, `#` y Ctrl+B actúan sobre las líneas del texto.

- Un nodo cerrado dice lo que contiene: `{12 keys}`, `[340 items]`.
- Un número se muestra como lo escribe el archivo: `12345678901234567890` sigue así, y `1_000` en TOML también.
- Una cadena muestra el salto de línea como `↵`.
- Una clave que aparece dos veces en un mismo objeto se muestra dos veces, marcada `dup key`, y la cabecera las cuenta. Los programas no se ponen de acuerdo sobre cuál de las dos vale, lo que puede ocultar un valor en una revisión.
- Un ancla de YAML se muestra como `&a1` y un alias como `*a1`: el alias nunca se expande, así que un archivo hecho para multiplicarse (un "billion laughs") no cuesta más que su texto. Una etiqueta (`!Ref`) aparece antes del valor. Varios documentos quedan bajo una raíz, como `document 1`, `document 2`...

Un archivo no válido, o anidado a más de 512 niveles, se abre como texto, y el aviso dice por qué y en qué línea. El árbol se arma con el archivo entero: uno por encima del límite de lectura se abre como texto. El árbol también se detiene en 2.000.000 nodos (unos 170 MiB de memoria) o cuando construirlo tarda demasiado; entonces contiene solo el comienzo del archivo, y la cabecera dice `(tree of the start only)`. `T` sigue mostrando todo el texto.

## Notebooks de Jupyter

Un `.ipynb` se abre renderizado, celda por celda, y el marco dice `RENDERED`. Arriba: el kernel y cuántas celdas hay de cada tipo.

- Una celda Markdown se renderiza como un archivo Markdown.
- Una celda de código muestra `In [n]:` y su código, con los colores del lenguaje del notebook.
- Las salidas vienen después, marcadas `Out [n]:`: el texto de un stream (`stderr:` cuando son los errores), el texto de un resultado (o su Markdown, renderizado) y un error con su traceback, sin los códigos ANSI del traceback.
- Una salida de imagen, HTML, JavaScript, SVG o LaTeX es una línea que dice qué es y cuánto ocupa, como `[image/png, 34 KiB: not shown]`. Nada de un notebook se ejecuta: ni su código, ni los scripts de sus salidas, ni sus widgets.
- Una celda raw se muestra tal cual.

`T` muestra el JSON del notebook, y `H` sus bytes. Un archivo que no es un notebook que el visor pueda leer (JSON roto, formato desconocido) se abre en su fuente, con un aviso. El formato 3 (con worksheets) también se lee.

## Documentos de Office

Los archivos de Word (`.docx`, `.docm`, `.dotx`), de texto OpenDocument (`.odt`), de PowerPoint (`.pptx`, `.pptm`) y de Impress (`.odp`) se abren como documento: títulos, párrafos, listas, tablas, negrita, cursiva y enlaces, con la dirección real de cada enlace. Una presentación muestra cada diapositiva bajo `Slide n`, con las notas del orador después. Las notas al pie y los comentarios, con sus autores, van al final. Una imagen es una línea, como `[image: media/image1.png]`. El texto de un documento nunca se lee como Markdown.

Antes del texto, un bloque dice lo que el documento trae además de él, ya que mucho de eso no se ve en el programa que lo hizo:

- quién lo escribió, quién lo guardó por última vez, cuándo y con qué;
- `Contains macros`, cuando las tiene. Nunca se leen ni se ejecutan;
- `Fetches from outside when it opens`: una plantilla remota, un objeto OLE o un frame que apuntan fuera del archivo, con sus direcciones. Una plantilla remota es como llegaron ataques como Follina (CVE-2022-30190). Aquí nunca se descarga nada;
- los objetos incrustados, por nombre y tamaño, y cuántos otros enlaces externos hay;
- los cambios controlados: el texto insertado se muestra como `[inserted: ...]` y el borrado como `[deleted: ...]`, porque lo borrado suele ser lo que importa;
- el texto oculto (`[hidden: ...]`), el texto blanco y el de un punto (`[invisible: ...]`), y las diapositivas ocultas.

`H` muestra los bytes, y vuelve; `T` dice que el documento no tiene texto propio. Cada parte del archivo se descomprime solo hasta un límite (64 MiB cada una, 256 MiB en total; 4 MiB en Autoview), y la cabecera dice cuándo el documento quedó cortado. Una parte XML con DTD, o anidada a más de 256 niveles, se rechaza. Los antiguos `.doc` y `.ppt` se abren en hexadecimal, como antes.

## Libros electrónicos

EPUB (`.epub`, versiones 2 y 3), FictionBook (`.fb2`, y `.fb2.zip` con un solo libro dentro) y Mobipocket (`.mobi`, `.azw`, `.prc`; véase [Mobipocket](#mobipocket)) se abren como un libro para leer. En un terminal que dibuja imágenes las imágenes de un libro se muestran en la página: una pequeña (una fórmula) dentro de su línea, una más grande como figura entre los párrafos. En otros terminales una imagen es una línea del texto, como `[image: cover.jpg]`. `A` abre por sí sola la imagen de la página (consulta [las imágenes de un libro](#las-imágenes-de-un-libro)).

**El libro.** Se abre en una portada: el título, el autor, quién lo publicó y cuándo, cuántos capítulos y palabras tiene, y de qué avisa el informe, si de algo. El texto es una columna en el centro de la ventana (70 celdas por defecto), con los párrafos sangrados como en un libro impreso y el título de cada capítulo centrado bajo un adorno. Una separación entre escenas (`* * *`) se dibuja como tal. El pie dice el capítulo en que estás, cuánto llevas del libro, y el tiempo que queda del capítulo y del libro.

| Tecla | Qué hace |
|---|---|
| Space, PgDn | la página siguiente (PgUp la anterior) |
| `]` `[` | el capítulo siguiente o el anterior |
| Tab | el índice: ↑↓ eligen, las letras reducen la lista, Enter va, Esc cierra; Backspace vuelve después adonde estabas |
| Enter | las notas llamadas en la página, en un recuadro: ↑↓ lo desplazan, cualquier otra tecla lo cierra |
| `A` | la imagen de la página, como imagen; Esc vuelve al libro |
| `g` | ir a una línea, o a una parte del libro: `40%` |
| `R` | recordar dónde se quedó el libro; `R` otra vez olvida el libro |
| `I` | el informe sobre el archivo, y de vuelta al libro |
| `Z` | solo el texto, sin el marco ni el pie; Esc vuelve |
| `/` `\` | buscar hacia delante o hacia atrás; `+` y `-` van a la coincidencia siguiente o a la anterior (aquí Space pasa la página) |
| `J` | los párrafos que una conversión cortó en dos, unidos (activado al abrir el libro); de nuevo, como los tiene el libro |
| `T` | el libro en páginas, en un terminal que dibuja imágenes (ver [Un libro en páginas](#un-libro-en-páginas)) |
| `H` | los bytes, y de vuelta |
| Esc | cerrar |

Las notas de un libro (un `aside` de tipo footnote en EPUB, el cuerpo `notes` de un FB2) no están en el texto: cada llamada es un superíndice (`¹`), y Enter muestra las notas llamadas en la página. Un libro Mobipocket no guarda las notas aparte: en él una llamada lleva a un párrafo del texto, y Enter muestra ese párrafo. En el informe están donde el libro las tiene.

### Un libro en páginas

En un terminal que dibuja imágenes, `V` sobre un EPUB o un libro Mobipocket lo abre en páginas, compuestas como un libro impreso: en sus propias fuentes y con sus propias hojas de estilo (un libro Mobipocket no tiene ni unas ni otras: se compone en las de Xylem, con la alineación, las sangrías y los tamaños que su texto pide), las líneas justificadas como el libro pide, sus figuras, tablas y listas en su sitio. `T` va al texto descrito arriba y vuelve, en el mismo lugar. Un FictionBook, un libro dentro de un archivo comprimido o de un paquete, y Autoview siguen en texto.

| Tecla | Qué hace |
|---|---|
| Space, PgDn, → | la página siguiente (PgUp, ← la anterior) |
| Home, End | la primera y la última página |
| Tab, `]` `[` | el índice, y el capítulo siguiente y el anterior, como en un PDF |
| `/` `\`, `}` `{` | buscar hacia delante y hacia atrás desde la página en pantalla, y la coincidencia siguiente y la anterior |
| un clic en la llamada de una nota | la nota, en un recuadro sobre la página |
| Enter | las notas llamadas en las páginas en pantalla |
| un clic en un enlace | la página a la que lleva; Backspace vuelve |
| `+` `-` `0` | letra más grande, más pequeña, y de vuelta al tamaño del texto del terminal |
| `Y` | las fuentes del libro, Noto Serif y las fuentes de `book_fonts`, por turno |
| `J` | los párrafos que una conversión cortó en dos, unidos; de nuevo, como los tiene el libro |
| `N` | noche: los colores invertidos |
| `T` | el texto; de nuevo, las páginas |
| `R`, `I` | recordar dónde se detuvo el libro, y el informe, como en el texto |
| Esc | cerrar |

**La página.** La letra mide la altura de una celda del terminal, por los pasos de `+` y `-` (15% cada uno, de 50% a 300%). Los márgenes miden dos veces la letra, como mucho un octavo de la página. Cuando el visor es más ancho que alto, se ven dos páginas lado a lado (**Two pages side by side in comics**, `reader_spread`); una página sola nunca es más ancha que cuatro quintos de su altura. Las páginas se componen de nuevo para otro tamaño del visor, otra letra, `Y` o `J`, y la página en pantalla pasa a ser la que tiene el mismo lugar del libro. `R` guarda el lugar como lo guarda el texto: un libro recordado en páginas abre en el texto en el mismo lugar, y al revés.

**Qué se compone.** El CSS del libro (los selectores de CSS 2.1 y las propiedades de la letra, la alineación, las sangrías, los márgenes, el `padding`, los saltos de página, los marcadores de lista y el `float` de las imágenes), después de la hoja propia de Xylem para el HTML:

- **Fuentes:** las de `@font-face`, TTF, OTF, WOFF y WOFF2, también las ofuscadas. Una familia que el libro no trae es Noto Serif, incluida en Xylem: no se lee ninguna fuente del sistema para un libro, así que se ve igual en cualquier máquina y por SSH.
- **Imágenes:** una figura va centrada entre los párrafos, una imagen pequeña va en su línea, y una con `float` va a su lado, con las líneas alrededor. El tamaño viene de los píxeles de la imagen, o de `width` y `height` del CSS o del elemento; nunca más ancha que la columna ni más alta que la página.
- **Listas:** el marcador cuelga a la izquierda de la primera línea del elemento: `disc`, `circle`, `square`, números, letras, números romanos y griegos, o ninguno, según `list-style-type` o el atributo `type`; se leen `start` y `value`.
- **Tablas:** cada columna tan ancha como pide su contenido, repartida como en un navegador cuando la tabla es más ancha que la página; se leen `colspan`, `rowspan` y `align`. Una fila de la tabla nunca se corta entre dos páginas. Una fila de una sola celda (las tablas que una conversión usa para maquetar la página) se compone como párrafos. Los bordes y los fondos no se dibujan.
- **Guiones:** una línea que el libro deja partir dentro de una palabra (un guion opcional, `&shy;`) termina con un guion, y se le reserva el sitio. Xylem no divide ninguna palabra por su cuenta.
- **Párrafos unidos:** un libro convertido de un PDF suele cortar un párrafo donde terminaba una página del PDF. Dos párrafos del mismo elemento y clase, con al menos 150 caracteres entre los dos, el primero sin terminar en `.` `!` `?` `:` o `…` y el segundo empezando en minúscula, se unen, en páginas y en el texto. `J` lo desactiva; el pie dice cuántos se unieron.

**`Y`, la fuente.** La opción `book_fonts`, solo en el [archivo de configuración](configuration.md#el-archivo-de-configuración), lista fuentes para leer el libro: nombres de familias, buscados con `fc-match` (Linux y los BSD), o rutas de archivos `.ttf`, `.otf` y `.ttc`, como mucho 16 (`book_fonts = ["Literata", "~/fonts/Inter.ttf"]`). `Y` pasa por las fuentes del propio libro, por Noto Serif y por cada fuente que se pudo leer, y el pie dice su nombre. Un nombre que `fc-match` no encuentra, o un archivo que no es una fuente, queda fuera, y el pie dice `not found`. Por SSH, son las fuentes del servidor.

**Otras escrituras.** Noto Serif tiene las letras latinas, griegas y cirílicas. Cuando un libro tiene letras que ni sus propias fuentes ni Noto Serif tienen (devanagari, árabe, hebreo, tailandés, chino, japonés, coreano y demás, en un libro que no trae fuente para ellas, como nunca la trae un libro Mobipocket), Xylem pide a `fc-match` una fuente del sistema que tenga la más usada de ellas, la envía al proceso del libro y pregunta de nuevo, hasta 24 fuentes de 32 MiB cada una y 96 MiB en total. Una fuente así se usa solo en las letras que faltan a las demás: el resto del libro se compone como antes, y un libro con fuente para cada letra no lee ninguna fuente del sistema. La nota de `Y` dice cuántas se tomaron. Donde no hay `fc-match` (Windows, macOS) o no hay fuente para una escritura, esas letras aparecen como cajas vacías y el pie dice `Some letters of this book have no font on this system`; `T` muestra el texto, que el terminal dibuja con sus propias fuentes.

**La búsqueda, las notas y los enlaces** son los de un PDF: la coincidencia queda marcada en la página, y la búsqueda no da la vuelta al libro. Las notas no se componen en las páginas: un clic en una llamada muestra su nota, y Enter las notas llamadas en pantalla. Un enlace a otra parte del libro va allí; una dirección de internet solo se muestra (`Xylem opens no address`).

**Encerrado.** El libro lo lee, lo compone y lo dibuja un proceso propio, encerrado en Linux como el del PDF (ver [Qué se lee, y los límites](#qué-se-lee-y-los-límites)): lee el libro y las fuentes que recibe, y devuelve las páginas; cualquier otra llamada lo detiene. Las fuentes de `book_fonts`, y las del sistema tomadas para otras escrituras, las lee el visor como bytes, sin mirar dentro, y solo se interpretan en ese proceso. Las fuentes de un libro se leen dentro de topes: 64 fuentes, 16 MiB cada una descomprimida y 64 MiB en total; el flujo de un WOFF2 se lee solo hasta el tamaño que declara. Si el proceso se detiene, el visor lo inicia de nuevo en la misma página, hasta tres veces, y después vuelve al texto, con la razón en el pie.

**Todavía no:** un FictionBook en páginas, la división de palabras por diccionario, los bordes y fondos de las tablas, un texto a un lado con `float`, y un enlace en una imagen.

### Las imágenes de un libro

**En la página.** En un terminal que dibuja imágenes (donde `V` dibuja las [imágenes](#imágenes) con los gráficos del terminal), el libro muestra sus imágenes donde las tiene, por igual en un EPUB, en un FictionBook y en un libro Mobipocket:

- **una imagen pequeña** (de hasta 48 píxeles de alto, como las fórmulas de un libro técnico) va dentro de su línea, tan alta como la línea, entre las palabras que la rodean. Una que es tinta oscura sobre fondo claro, sin color, se dibuja con el color del texto, así que una fórmula se lee como las palabras en cualquier tema;
- **una imagen más grande** es una figura, un bloque propio entre los párrafos, en proporción al texto y nunca más ancha que la columna ni más alta que la pantalla. Al desplazarse la página, se muestran las filas de ella que están en la pantalla. Una figura en un título, en un enlace o en negrita sale a un bloque propio después de él; una en una celda de una tabla (en un EPUB) sale antes de la tabla. En el texto de un elemento de lista, o en una celda de una tabla de un FictionBook, se queda como una línea.

El tamaño de cada imagen sale de sus propios primeros bytes (como mucho 64 KiB de ellos), nunca de lo que dice el libro: una imagen cuyo tamaño no se puede leer se queda como una línea. El terminal guarda como mucho 64 de estas imágenes (32 MiB) a la vez, y las decodificadas ocupan en memoria como mucho 64 MiB; las que llevan más tiempo sin verse salen primero. En Autoview, en tmux, en otros terminales, y con **Imágenes dentro de las líneas** desactivado (**H** en la página 5 de F12, `reader_pictures = false` en el archivo), el libro es texto y cada imagen una línea, como antes; `A` abre cada una en cualquier caso.

**Por sí sola.** `A` abre la primera imagen cuya línea está en la página. Ocupa el lugar del texto y se muestra como cualquier [imagen](#imágenes): entera, dibujada por el terminal en un terminal que dibuja imágenes y con medios bloques en otros. La cabecera nombra la parte del libro que es (`book.epub: OEBPS/images/fig1.png`; en un FictionBook, el id del archivo incrustado en él, como `book.fb2: cover.jpg`; en un libro Mobipocket, el número de su registro, como `book.mobi: 214`), y el pie dice su formato y tamaño y qué imagen del libro es: `PNG 800 x 600, RGBA  ·  3 of 12`.

| Tecla | Qué hace |
|---|---|
| `]` `[`, Space | la imagen siguiente o la anterior del libro, en el orden del texto; una que no se puede mostrar se salta |
| `+` `-` `0` `1`, flechas, PgUp, PgDn | ampliar, reducir y recorrer la imagen, como en cualquier imagen |
| Esc | de vuelta al libro, donde estaba |

En el informe (`I`), Tab también se detiene en la línea de cada imagen, y Enter la abre.

- **No se descarga nada.** Una imagen cuya dirección está en internet nunca se pide: la nota dice `This picture is on the internet: not fetched`, y el informe las cuenta (`Images: 12 (2 from outside, not fetched)`). Una dirección solo se toma como el nombre de una parte del propio libro.
- **Lo que identifica una imagen** son sus primeros bytes, nunca su nombre ni lo que el libro dice de ella. Una parte que no es una imagen PNG, JPEG, GIF, WebP o BMP no se muestra (`Not a picture Xylem reads`): un dibujo SVG, o una imagen que un libro con DRM guarda cifrada.
- **Límites:** una parte se lee entera o nada, dentro del límite de una parte de un libro (64 MiB), y se decodifica dentro de los límites de `V` para las imágenes (64 millones de píxeles). Hay una sola imagen en memoria a la vez. Un FictionBook guarda sus imágenes como texto dentro de su único archivo (base64): el archivo se vuelve a leer para cada imagen, y una que está más allá de la parte del libro que se lee no se muestra. Un libro Mobipocket guarda cada imagen como un registro de su archivo, que también se vuelve a leer para cada una.
- **Mientras se lee** el libro sigue en la pantalla; Esc entonces se queda en el libro.
- Una imagen escrita dentro de la propia página (`data:`) se queda como una línea. Un libro con más de 10.000 imágenes abre solo las 10.000 primeras.
- Los bytes (`H`, `D`) son los del libro, así que no se ofrecen sobre una imagen: primero Esc.

**Recordar dónde te quedaste.** `R` recuerda el libro: al cerrarlo, Xylem guarda el capítulo y la línea en que estabas, y la próxima vez el libro se abre ahí, diciendo `Back at chapter 7 (R forgets this book)`. El pie de un libro recordado empieza por `[R]`. El libro se reconoce por lo que dice ser (su identificador) y su tamaño, no por su nombre, así que un libro movido o renombrado sigue reconociéndose, y otro archivo con el mismo nombre es otro libro. `R` otra vez olvida el libro y borra lo que se guardó de él. Un libro en el que nunca pulsaste `R` no deja nada.

**El tiempo dedicado a leer** se guarda para los libros recordados con `R`, si lo activas (**E** en la página 5 de la [configuración](configuration.md#tiempo-de-lectura)). La portada y el informe dicen entonces cuánto tiempo has leído el libro, en cuántas sesiones, hasta dónde llegaste y desde cuándo; el informe lista las sesiones. El pie muestra el tiempo de esta sesión.

**El informe** (`I`) es lo que el archivo es antes del texto: lo que el libro dice de sí mismo (título, autores, editorial, idioma, fecha, identificador, temas, serie, el programa que lo hizo), y lo que lleva además del texto, ya que un libro de cualquier parte es un archivo de cualquier parte:

- scripts: elementos `<script>`, `onload` y los demás atributos de evento, enlaces `javascript:`, y las partes que un EPUB declara con scripts. Nunca se ejecutan; un lector que ejecuta scripts sí lo haría;
- lo que un lector descargaría de fuera al abrir el libro: imágenes, hojas de estilo, fuentes y marcos con una dirección en internet, listados. Descargarlos le dice a quien esté allí que el libro se abrió, y desde dónde. Aquí no se descarga nada;
- formularios, marcos y objetos incrustados, contados, y el número de enlaces externos;
- DRM: un EPUB cuyos capítulos están cifrados dice con qué (Adobe ADEPT, Readium LCP, Apple FairPlay) y no se puede leer. Un libro Mobipocket con DRM lo dice, y muestra lo que dice de sí mismo y nada de su texto. Las fuentes ofuscadas, habituales en libros vendidos sin DRM, solo se cuentan;
- en un EPUB, las partes que el paquete lista pero el archivo no tiene, las que tiene pero no lista, y las direcciones que salen del paquete;
- en un FB2, los archivos incrustados en él (su número, tipos y tamaño), decodificados solo cuando `A` abre uno como imagen, y una codificación declarada que Xylem no conoce;
- en un libro Mobipocket, las imágenes que lleva (su número, tipos y tamaño), cómo está comprimido su texto, y una página de códigos que Xylem no conoce (el texto se lee entonces como UTF-8).

Después vienen el índice, como enlaces (Tab y Enter los siguen), y el texto completo, con las notas donde el libro las tiene.

**Ajustes** (página 5 de la [configuración](configuration.md)): el ancho de la columna (o la ventana entera), párrafos sangrados y juntos o separados por una fila en blanco, texto justificado, la velocidad de lectura con que se calcula el tiempo restante, y las imágenes en la página. Con Nerd Fonts activado (**M** en la página 2), los adornos son hojas, la barra de progreso se dibuja con los glifos propios de la fuente, y el pie y el índice llevan iconos.

**Qué se lee.** Un FB2 se lee en la codificación que declara (UTF-8, UTF-16, Windows-1251, KOI8-R y las demás de `O`), y `T` muestra su XML. Un EPUB es un ZIP: cada parte se descomprime solo hasta un límite (64 MiB cada una, 256 MiB en total; 4 MiB en Autoview, que dice `V shows it as a book` cuando un libro es más grande), un FB2 se lee hasta 64 MiB, y el informe dice cuándo solo se leyó el principio del libro. Ninguna DTD se lee ni se descarga nunca, un XML con entidades propias se rechaza, el texto nunca entra como Markdown, y las direcciones de un libro se toman solo como nombres de sus propias partes, nunca como rutas en el disco. Los cómics y los PDF tienen secciones propias: [Cómics](#cómics) y [PDF](#pdf).

### Mobipocket

Un libro Mobipocket (`.mobi`, `.azw`, `.prc`: el formato antiguo del Kindle) se abre como los demás libros, con la portada, el informe, el índice, `R` y el tiempo de lectura. Lo que indica que lo es son su nombre y sus primeros bytes (una base de datos Palm de tipo `BOOKMOBI`); un `.prc` que es un programa de Palm sigue siendo bytes.

- **Los capítulos** son lo que el libro pone entre sus saltos de página; un salto de página sin nada después no forma un capítulo. Un capítulo toma el nombre del encabezado con el que empieza; si no, el de la línea del índice que lleva a su comienzo; si no, el de su primera línea, cuando es corta y está destacada (negrita, centrada o en letra grande), como tienen sus títulos los libros hechos con un procesador de textos; si no, `Chapter 7`.
- **El índice** es el del propio libro, cuando dice dónde está: cada línea suya que es un enlace se convierte en una entrada, y una lista dentro de otra es un nivel más profundo. Una página con menos de tres enlaces no se toma como índice. Un libro sin esa página recibe la lista de sus capítulos.
- **Los enlaces** de este formato nombran un byte del texto, no un lugar con nombre. Cada uno lleva a la línea en la que está ese byte: el encabezado, cuando apunta a uno, y si no el párrafo que empieza allí.
- **El texto** se lee como Windows-1252 o UTF-8, según diga el libro, sin comprimir o con compresión PalmDOC, hasta 64 MiB (4 MiB en Autoview). Es HTML de un tipo antiguo, leído como lo haría un navegador: nada tiene que cerrarse, y nada de él se ejecuta ni se descarga.
- **`T`** va de las páginas al texto y vuelve donde el libro está en páginas; en otros terminales no tiene nada que mostrar, porque el archivo no es texto; `H` muestra sus bytes. `J` (unir párrafos cortados) no se ofrece.

**No se lee**, y así se dice en la portada y en el informe, junto con lo que el libro dice de sí mismo (título, autor, editorial):

- un libro con DRM, que es el caso de la mayoría de los comprados;
- un texto comprimido con HUFF/CDIC, que usan algunos libros hechos para la venta;
- un libro que es solo Kindle Format 8 (`.azw3`). Un archivo que lleva una copia antigua y otra en Kindle Format 8 se lee de la copia antigua, y el informe lo dice.

**El archivo es hostil**, como cualquier otro. El formato solo se conoce por lo que la gente averiguó desmontando libros, así que cada posición y cada tamaño que da el archivo se comprueba contra el archivo antes de usarse: un registro que empezaría fuera del archivo, o antes de la lista de registros, no se lee; lo que se descomprime nunca pasa del límite del texto, diga lo que diga el libro; una copia en el texto comprimido nunca llega antes de su propio registro; y el límite de tiempo del visor detiene un libro que tarda demasiado. Una imagen es un registro posterior al texto y ningún otro, y solo se muestra si sus primeros bytes son los de una imagen.

## Norton Guides

Una Norton Guide o una guía de Expert Help (`.ng`), la ayuda en hipertexto de DOS y Clipper, se abre pantalla a pantalla, como lo hacía su lector. Un archivo necesita tanto el nombre `.ng` como la firma de la guía; cualquier otro se abre como antes.

- **La primera pantalla:** el título y los créditos de la guía, lo que la creó, y sus menús, cada elemento un enlace.
- **Una entrada:** una sola en la pantalla, bajo el camino que lleva a ella (`Language › Classes › TBrowse`). Una entrada de lista muestra sus líneas, cada una un enlace; una entrada de texto muestra su texto con la disposición de la guía, y después sus enlaces de véase también. Un enlace que no apunta a ninguna parte dice `(broken link)`.

**Recorrerla.** El primer enlace de una pantalla está elegido. **Tab** y **Shift+Tab** eligen el siguiente o el anterior; **Enter** va a la entrada a la que lleva. **]** y **[** van a la entrada siguiente y a la anterior (las que la entrada nombra, y si no sus vecinas en el archivo). **Backspace** vuelve adonde estabas, a través de hasta 1.000 pantallas; si no hay adónde volver, sube, a la lista bajo la que está la entrada y después a la primera pantalla. Con el ratón activado, un clic en un enlace lo sigue, y un clic en `Backspace` en el pie vuelve atrás. En una guía Enter nunca cierra el visor: lo hace Esc. El pie dice dónde estás: `Entry 25 of 59`.

**Buscar.** Una búsqueda (`/`) recorre toda la guía: cuando no queda nada más en la pantalla, sigue por las otras pantallas, en orden, y muestra la primera que lo tiene. Desde el principio o desde el final, empieza en la primera o en la última pantalla. Backspace vuelve adonde empezó la búsqueda.

**Cómo se ve.** La negrita, el subrayado y el vídeo inverso son los de la terminal. Los colores DOS de una guía no se envían a la terminal: cada uno pasa a ser el color del tema que corresponde a su tono (verde, cian, rojo, magenta, amarillo), en negrita cuando es uno claro; el texto sobre un fondo de color va en inverso en ese color. Las líneas de un menú y de una lista se ven como la guía las escribió, y la elegida va resaltada. Los caracteres de la guía son de la página de códigos 437, con los glifos que DOS dibujaba para los bytes 1 a 31 (`☺ ♥ ► ▲`); nada de una guía llega a la terminal como carácter de control.

Una guía es una red de desplazamientos que podrían mentir: cada uno se comprueba contra el archivo, cada recuento contra su propio registro, y los espacios en que se expande una línea tienen un límite. Lo que está mal en una guía se lista en su primera pantalla, bajo "Problems in this guide", y el resto se sigue mostrando. Una guía se lee entera, hasta 64 MiB; `H` muestra los bytes.

El formato se conoce gracias a Dave Pearson, que lo descifró en los años 90 y ha mantenido legibles las Norton Guides desde entonces: <https://www.davep.org/norton-guides/>. El lector de Xylem es código propio, escrito a partir de su descripción del formato; no incluye código de sus lectores.

## Imágenes

`V` sobre una imagen PNG, JPEG, GIF, WebP o BMP muestra la imagen, entera y con sus proporciones, en el centro de la pantalla. La cabecera dice el formato, el tamaño en píxeles y el tipo de color: `PNG 800 x 600, RGBA`.

En un terminal que dibuja imágenes la imagen la dibuja el propio terminal, con los píxeles de la pantalla: un diagrama o una captura de pantalla se ve tan nítido como en un visor de imágenes, y el texto que contiene se puede leer. Una imagen más grande que el visor se reduce para que quepa; una más pequeña se muestra en su propio tamaño, nunca ampliada. También funciona por ssh, porque el terminal que dibuja es el que tienes delante.

**Qué terminales dibujan imágenes.** Xylem usa uno de tres caminos, el primero que tenga el terminal:

| Camino | Terminales | Qué da |
|---|---|---|
| Protocolo de Kitty | Kitty, Ghostty, [Noctty](windows.md#imágenes-noctty) (Windows) | todos los colores; el terminal guarda la imagen |
| Protocolo de iTerm2 | iTerm2, WezTerm, mintty | todos los colores; la imagen se envía de nuevo cuando cambia |
| Sixel | Windows Terminal 1.22 o posterior, foot, xterm iniciado con `-ti vt340`, mlterm | 256 colores por imagen; se envía de nuevo cuando cambia |

El protocolo de Kitty solo se usa en los terminales de su fila, reconocidos por su `TERM`. Los otros dos se usan en cualquier terminal que diga tener uno cuando Xylem pregunta, se llame como se llame: un terminal que no está en la tabla también puede dibujar imágenes. Konsole, Warp y Contour dicen tener uno y se quedan en medios bloques: dejan marcas en la pantalla cuando la imagen cambia. En Windows Terminal la imagen es menos nítida que en Kitty cuando la fuente es grande: el terminal mide el Sixel en celdas de 10 por 20 píxeles y lo estira a las suyas. `xy --graphics` muestra lo que responde el terminal y el camino elegido.

En cualquier otro terminal, en tmux y en el terminal de dentro de Xylem, la imagen se dibuja con caracteres de medio bloque, dos píxeles por celda. Una pantalla de 200 por 60 celdas muestra entonces 200 por 120 píxeles: lo bastante para saber qué es la imagen, no para ver sus detalles. Una imagen más pequeña que la pantalla crece un número entero de veces, cada píxel un cuadrado.

**Imágenes en el visor** (**S** en la página 2 de F12, `pictures` en el archivo) elige: `auto` usa los gráficos del terminal donde los tiene, `blocks` dibuja siempre con medios bloques y nunca pregunta al terminal qué tiene. La página de información (`?`) dice, en Pictures, cuál está en uso y por qué. Xylem pregunta al terminal una vez, al arrancar, y espera como mucho un segundo por la respuesta (un terminal rápido responde enseguida).

**Nombrar el camino.** En el archivo, `pictures` también acepta `"kitty"`, `"iterm2"` y `"sixel"`: ese camino se usa diga lo que diga el terminal. Sirve para un terminal que tiene uno y no lo dice: el terminal de VS Code dibuja Sixel con `terminal.integrated.enableImages` activado, y no lo anuncia.

**Bloques más finos.** `blocks` en el archivo elige los caracteres de una imagen dibujada sin los gráficos del terminal: `"half"` (el valor por defecto), `"sextants"` (dos por tres bloquecitos por celda) u `"octants"` (dos por cuatro). Los más finos muestran mejor las formas y peor los colores, porque una celda sigue teniendo solo dos colores: buenos para dibujos y diagramas, no para fotos. Necesitan un terminal que dibuje esos caracteres por sí mismo (octantes: Kitty, Ghostty, foot, GNOME Terminal; sextantes: también Alacritty, WezTerm, Windows Terminal 1.25); en los demás salen de la fuente, que puede no tenerlos.

**Comprimidas donde es seguro.** Xylem también pregunta al terminal su nombre y su versión, y se guía por esa respuesta, no por `TERM`. A Kitty, y a Ghostty a partir de 1.4.0, los píxeles van comprimidos (zlib), lo que pesa mucho menos por ssh: una imagen de 1500 por 900 píxeles ocupa unos 7 MiB sin comprimir. Ghostty antes de 1.4.0 podía cerrarse de golpe con una imagen comprimida (corregido en 1.4.0), así que las recibe sin comprimir, igual que una versión de desarrollo de 1.4.0 o un terminal que no dice su versión. La página de información dice `compressed` cuando van así.

- **Lo que identifica una imagen:** sus primeros bytes, nunca su nombre. Una imagen con la extensión equivocada se abre como imagen, y un `.png` que no lo es se abre como lo que sea.
- **`+` y `-`** amplían y reducen la imagen, una vez y media en cada pulsación; `-` se detiene en el tamaño que la muestra entera. **`1`** la muestra en su tamaño real, un píxel de la imagen por cada píxel de la pantalla (con medios bloques, por cada mitad de una celda), que es como se lee el texto de un diagrama grande. **`0`** vuelve a ajustarla entera. El pie dice el tamaño en porcentaje.
- **Las flechas** recorren una imagen que no cabe, un cuarto de lo que se ve cada vez, y RePág y AvPág casi una pantalla entera. Se detienen en los bordes.
- **Una imagen grande ampliada:** el visor guarda una copia más pequeña de una imagen más grande que la pantalla. La primera vez que se amplía, la copia aparece al instante, la imagen entera se lee mientras tanto y después ocupa su lugar, nítida. Permanece en memoria mientras el visor está abierto.
- **`H`** muestra los bytes, `H` otra vez el volcado, luego las secuencias de texto del archivo, y una vez más la imagen. `D` va al volcado y vuelve. Una imagen no tiene texto, así que `T` solo vuelve a ella desde los bytes.
- **Mientras se lee:** la imagen se decodifica en segundo plano y entretanto se ven sus bytes (en Autoview, un marco vacío). Todas las teclas funcionan, y Esc cierra el visor al instante.
- **GIF y WebP animados:** solo el primer fotograma, y la cabecera lo dice (`frame 1 of 12`).
- **Una foto tomada con la cámara girada** se muestra al derecho, por lo que la cámara escribió en ella.
- **Las partes transparentes** muestran la pantalla que hay detrás de la imagen.
- **Dentro de un archivo comprimido o en una máquina remota** funciona igual.

La imagen la lee el propio Xylem, sin ningún programa externo. Lo que va al terminal son los píxeles que Xylem decodificó, nunca el archivo ni su ruta. Se decodifica en un proceso propio (`xy --image-worker`), uno por cada imagen, con un techo de memoria; en Linux ese proceso queda encerrado como el del PDF y no abre ningún archivo, porque los bytes de la imagen se le envían. Lo que vuelve se comprueba contra los límites pedidos. Si el proceso termina mal (sin memoria, detenido), los bytes se quedan y la nota dice por qué, y Esc o el cursor en otro archivo lo detienen. Su tamaño se lee primero: una imagen de más de 64 millones de píxeles, o un archivo de más de 256 MiB, no se decodifica, y la nota dice por qué. Una imagen que no se puede leer se queda como sus bytes. Un PNG que se convirtió como si fuera texto (cada CR LF pasó a LF, como hace un checkout o un commit de Git con los atributos equivocados, o al revés) se reconoce por su firma, que existe para eso: la nota lo dice, y también el tipo del archivo en la lista. Un archivo así está dañado por completo y ningún programa lo lee; el camino de vuelta es la copia de antes de la conversión.

- **Autoview** (F7) muestra la imagen de cada archivo por el que pasa el cursor, y su marco dice el formato y el tamaño. Decodifica menos que `V`: una imagen de más de 8 millones de píxeles, o un archivo de más de 16 MiB, muestra allí sus bytes, y la nota dice por qué; `V` la muestra.
- **Entre los archivos marcados** (Ctrl+V), Espacio va al archivo siguiente, como `N`, y `P` al anterior: una imagen no tiene nada que buscar, y `+` y `-` son su zoom.

Los archivos SVG, HEIC, AVIF, TIFF y RAW de cámara no se leen.

## Cómics

`V` sobre un cómic (`.cbz`, `.cbr`, `.cb7` o `.cbt`) lo lee como se lee un cómic: una página a la vez o dos lado a lado, viñeta por viñeta, al ancho de la pantalla, y recuerda dónde te detuviste. En un terminal que dibuja imágenes las páginas se ven con todos sus píxeles; en cualquier otro terminal, en medios bloques. Lo que el archivo es por dentro viene de sus primeros bytes, no de su nombre: un `.cbr` que es un ZIP se lee como ZIP, y un `.cbz` que es un RAR, como RAR.

| Tecla | Qué hace |
|---|---|
| Espacio, AvPág | la página siguiente; en una página ampliada, primero baja por ella, y pasa al llegar al final; leyendo viñeta por viñeta, la viñeta siguiente |
| RePág, Retroceso | la página anterior; en una página ampliada, primero sube por ella; leyendo viñeta por viñeta, la viñeta anterior |
| ← → | la página anterior y la siguiente, mientras la página se ve entera |
| Inicio, Fin | la primera y la última página |
| `g` | una página por su número |
| `]` `[` | la viñeta siguiente y la anterior, pasando a la página siguiente y volviendo |
| `2` `4` `6` `8` | la página cortada en esa cantidad de partes, para `]` y `[` |
| `W` | la página al ancho de la pantalla |
| `+` `-` `1` | más grande, más pequeña, un píxel de la página por un píxel de la pantalla |
| `0` | la página entera otra vez |
| un arrastre con el ratón | esa parte de la página sola, tan grande como cabe; un clic, la página entera |
| `R` | recuerda dónde se detiene la lectura; otra vez, lo olvida |
| `I` | el informe del cómic; otra vez, las páginas |
| `M` | leer de derecha a izquierda (un manga); otra vez, de izquierda a derecha |
| Esc | cierra |

El pie dice dónde estás: `page 3 of 24`, `pages 4–5 of 24`, `panel 2 of 7`, `part 3 of 6`; el encabezado, el nombre de la página dentro del cómic.

### Las páginas

- **Las páginas** son las imágenes del cómic (JPEG, PNG, GIF, WebP, BMP), en orden natural: `pagina2` antes que `pagina10`, carpeta por carpeta, sin distinguir mayúsculas. Los archivos ocultos, `__MACOSX` y `Thumbs.db` quedan fuera. Las imágenes en AVIF, JPEG XL, TIFF o HEIC no se leen, y un aviso dice cuántas quedaron fuera.
- **Las tres páginas siguientes se leen por adelantado** mientras lees la de la pantalla, y las dos anteriores se guardan, así que la página suele pasar al instante. Con los gráficos del terminal, la página se guarda a tamaño completo y se prepara al tamaño de la pantalla en segundo plano, así que pasarla y ampliarla no piden una segunda lectura; una página de más de 24 millones de píxeles se guarda más pequeña. Las páginas guardadas ocupan como mucho 384 MiB. Esc cierra el visor al instante, se esté leyendo lo que sea.
- **Una página que no se puede mostrar** (no es una imagen, está dañada, pasa de 64 MiB) lo dice en el aviso, y las demás páginas se siguen leyendo.
- **Entre los archivos marcados** (Ctrl+V), Espacio después de la última página pasa al archivo siguiente.

### Al ancho de la pantalla, y el zoom

Una página entera a la altura de un terminal tiene letras demasiado pequeñas para leer. **`W`** muestra la página al ancho de la pantalla, que es como se lee un cómic: Espacio baja por la página y la pasa al llegar al final, y RePág sube y abre la página anterior por el final. El pie dice `width` y el tamaño en porcentaje. `W` otra vez, o `0`, muestra la página entera.

**`+`** y **`-`** amplían y reducen, también desde el ancho, y las flechas se mueven por la página. El zoom y el ancho se mantienen de una página a otra; cada página nueva se abre arriba.

### Viñeta por viñeta

**`]`** muestra la viñeta siguiente sola, tan grande como cabe en la pantalla, y **`[`** la anterior; después de la última viñeta de una página viene la primera de la siguiente, y `[` vuelve igual. Las viñetas se encuentran por las calles entre ellas, las franjas lisas de papel que atraviesan la página, y se leen de izquierda a derecha, de arriba abajo. El pie dice `panel 2 of 7`. Cuando lees viñeta por viñeta, **Espacio** y **AvPág** también van a la viñeta siguiente, y **RePág** y **Retroceso** vuelven, así que todo el cómic se lee solo con Espacio; `0`, `W` o un arrastre con el ratón vuelven a la lectura por páginas. Un clic muestra la página entera para echar un vistazo, y `]`, `[` o Espacio siguen después desde la viñeta en la que estabas.

Una página cuyo dibujo llega hasta los bordes, o sin calles que la atraviesen, no tiene viñetas encontradas: se muestra entera con un aviso, y el siguiente `]` sigue adelante. Para esas páginas hay dos caminos:

- **Un arrastre con el ratón** sobre la página marca una parte, y esa parte se muestra sola, sin nada de la página alrededor, tan grande como cabe, al instante. Las flechas y Espacio se mueven solo dentro de ella. Un clic, o `0`, vuelve a la página entera, y pasar la página también. Funciona en cualquier imagen del visor, no solo en los cómics.
- **`2`, `4`, `6` y `8`** cortan la página en una cuadrícula de esa cantidad de partes iguales: `2` en una mitad de arriba y otra de abajo, `4` en 2 por 2, `6` en 3 filas de 2, `8` en 4 filas de 2. La primera parte aparece enseguida, y `]` y `[` las recorren fila por fila, de izquierda a derecha, y siguen a la página siguiente. Cada parte entra un poco en sus vecinas, así que un globo cortado en su borde se ve entero en la siguiente. La cuadrícula se mantiene de página en página, en lugar de las viñetas encontradas, hasta que `0` muestra la página entera y devuelve las viñetas. El pie dice `part 3 of 6`.

Por defecto, `]` va directo de la última viñeta de una página a la primera de la siguiente. **Comics: ] and [ show a new page whole before its panels** (**K** en la página 5 de F12, `comic_page_first` en el archivo) muestra antes cada página nueva entera, para verla antes de leerla: después de la última viñeta, `]` muestra la página siguiente entera y el siguiente `]` su primera viñeta, y `[` vuelve igual.

### Dos páginas lado a lado

Cuando el visor es más ancho que alto, el cómic se muestra como el impreso abierto: la portada sola, luego las páginas 2 y 3, 4 y 5, la par a la izquierda, porque un dibujo a menudo atraviesa las dos. Una página más ancha que alta (una doble página) se muestra sola en el centro, como la portada, y la página siguiente empieza otro par; lo mismo una página que el `ComicInfo.xml` del cómic marca como doble. El pie dice `pages 4–5 of 24`.

- **Espacio, RePág y las flechas** pasan dos páginas a la vez, y `g` muestra el par que contiene la página.
- **El zoom, `W`, el ratón y la cuadrícula** toman las dos páginas como una sola imagen, y **`]`** recorre las viñetas de la página izquierda y luego las de la derecha. Una página del par sin viñetas encontradas cuenta como una viñeta, la página entera, así que `]` la muestra sola antes de seguir; con una cuadrícula, se corta cada página.
- **Un visor más estrecho** muestra una página, la que estaba a la izquierda; uno más ancho, otra vez el par que la contiene.
- **Qué páginas van juntas** depende de cuáles son dobles: Xylem lee de antemano el comienzo de cada página para saberlo. Un 7z sólido lo averigua al recorrerlo, y un RAR al leer cada página, así que los pares después de una doble página pueden cambiar cuando se conoce su tamaño.

**Two pages side by side in comics** (**J** en la página 5 de F12, `reader_spread` en el archivo) lo desactiva: una página a la vez, sea cual sea el tamaño del visor.

### Un manga, de derecha a izquierda

Un manga se lee de derecha a izquierda: las páginas pasan hacia la izquierda, la página que se lee primero está a la derecha del par, y las viñetas de una fila se leen desde la derecha. Un cómic cuyo `ComicInfo.xml` lo dice (`Manga` en `YesAndRightToLeft`) se abre así; para los muchos que no dicen nada, **`M`** lee el cómic de derecha a izquierda, y `M` otra vez de izquierda a derecha. El pie dice entonces `right to left`.

- **Los pares** son los mismos (la portada sola, luego 2 y 3), con la página que se lee primero a la derecha.
- **`]` y `[`, Espacio y RePág** siguen el orden de lectura: de arriba abajo, y desde la derecha en una fila de viñetas; en dos páginas, primero la de la derecha. La cuadrícula va igual.
- **Las flechas se invierten:** ← va a la página siguiente y → a la anterior, porque las páginas pasan hacia la izquierda.
- **Se guarda con `R`:** en un cómic recordado, el sentido elegido con `M` se guarda con su página y vuelve al abrirlo de nuevo. En uno no recordado dura hasta que se cierra.

### Dónde te detuviste, y el informe

**`R`** recuerda dónde se detiene la lectura del cómic, como en un libro: al abrirlo de nuevo vuelve a esa página (salvo que ya hayas pasado alguna), y `R` otra vez lo olvida. Con **Keep the time spent reading** también se guardan el tiempo leído y las sesiones, y el cómic queda marcado como terminado cuando aparece su última página; un cómic no tiene palabras, así que no hay velocidad ni tiempo restante. Un cómic se conoce por un hash de sus bytes y su tamaño, nunca por su nombre: movido o renombrado, es el mismo cómic. Su nombre, de su `ComicInfo.xml` (la serie y su número, o el título), solo se guarda con **Keep the titles of the books**. Todo está en `reading.toml`, con los libros (ver [Libros electrónicos](#libros-electrónicos)).

**`I`** muestra un informe del cómic en lugar de las páginas, e `I` otra vez vuelve a ellas:

- en qué está el cómic (ZIP, TAR, 7z, sólido o no, o RAR y el programa que lo lee), cuántas páginas tiene y qué quedó fuera;
- la página en pantalla, su nombre dentro del cómic y su formato;
- qué se guarda de la lectura, y el tiempo leído;
- qué dice su `ComicInfo.xml`: título, serie y número, volumen, año, guionista, dibujante, editorial y número de páginas. Se señala un número de páginas que no coincide con las páginas encontradas, y también un cómic que dice que se lee de derecha a izquierda (un manga). El informe también dice en qué sentido se lee el cómic, y por qué.

Las páginas que `ComicInfo.xml` marca como dobles solo cuentan cuando enumera tantas páginas como tiene el cómic, porque su orden es el de quien lo escribió. Se lee como las partes de un libro: hasta 1 MiB, sin DTD y sin entidades propias, solo los campos de arriba, cada uno recortado y sin caracteres de control.

### En Autoview

Autoview muestra la portada (la primera página) como muestra cualquier imagen, dentro de sus límites: hasta 16 MiB y 8 millones de píxeles, y solo hasta donde llega una vista previa dentro del archivo (64 MiB de otras entradas antes de la portada, en un 7z sólido). Una portada más grande, o más profunda, dice `V shows it as a comic`, y lo mismo un cómic en RAR: Autoview nunca ejecuta el programa que lo lee. Las páginas solo se pasan con `V`.

### Qué se lee, y con qué rapidez

Un cómic en ZIP, en TAR o en un 7z que no es sólido va directo a cada página. En un 7z sólido (lo predeterminado de 7-Zip) a una página solo se llega descomprimiendo las anteriores, así que Xylem recorre el cómic una vez, hacia adelante, y guarda las páginas por las que pasa tal como están en el archivo, hasta 256 MiB: seguir adelante es rápido, y volver a una página guardada también, pero un salto lejos espera a las páginas anteriores, y volver más atrás de lo guardado lee el cómic otra vez desde el principio. Un TAR comprimido (`.tar.gz` y similares) no se lee como cómic.

Un cómic solo se lee desde un archivo de este disco: uno dentro de un archivo comprimido o en una máquina remota pide copiarlo aquí primero, y Autoview muestra sus bytes. Como todo archivo, se trata como hostil: no se extrae nada al disco, los nombres dentro de él son solo nombres de entradas, nunca rutas, cada página se lee hasta 64 MiB y se decodifica dentro de los límites de las imágenes del visor, y todo texto que viene de él llega a la pantalla sin caracteres de control.

### Cómics en RAR

Muchos archivos `.cbz` son RAR por dentro, y los `.cbr` casi siempre. Xylem no lee RAR por sí mismo: no hay un lector de RAR en Rust en el que se pueda confiar, y el de C++ no se enlaza en Xylem. Un RAR solo lo lee un programa que tú indiques, uno que acepte los comandos de 7-Zip: **Program that reads comics in RAR** (**I** en la página 5 de F12, `rar_reader` en el archivo), por ejemplo `7z`. Por defecto está vacío, y entonces no se ejecuta ningún programa: el visor dice que el cómic está en RAR y dónde indicar el programa, y muestra sus bytes. El 7-Zip de Debian y Ubuntu solo lee RAR con el paquete `7zip-rar` (`sudo apt install 7zip-rar`); sin él, el aviso lo dice.

El programa se ejecuta en un proceso propio, sin entrada y con una contraseña vacía, así que nunca se queda esperándote. Lo que entrega se lee hasta el límite de una página, tiene un minuto para responder, y se detiene cuando su página queda atrás. Los nombres que da se toman solo como nombres de entradas del cómic.

**Cada página vuelve a ejecutar el programa**, que vuelve a abrir el RAR, y en un RAR sólido cada página descomprime todas las anteriores. Las páginas siguientes se leen mientras lees la de la pantalla, así que pasarlas en orden no espera; un salto lejos sí. Está aquí solo porque al autor le gustan mucho los cómics.

## PDF

`V` en un PDF muestra sus páginas como las de un cómic, con lo que además necesita un documento: el índice, las etiquetas de las páginas, los enlaces, la búsqueda en todo el texto, el texto solo, y las páginas giradas, sin márgenes u oscuras. Un archivo es un PDF por sus primeros bytes (`%PDF-` en los primeros 1024), sea cual sea su nombre. En un terminal que dibuja imágenes las páginas se ven con todos sus píxeles; en cualquier otro terminal una página de texto en medios bloques no se puede leer, así que el PDF se abre en su texto, y `T` muestra las páginas.

| Tecla | Qué hace |
|---|---|
| Space, PgDn | la página siguiente; en una página ampliada, primero baja por ella, y la siguiente al final |
| PgUp, Backspace | la página anterior; en una página ampliada, primero sube por ella. Justo después de un salto (el índice, un enlace, `g`), Backspace vuelve a donde estabas |
| ← → | la página anterior y la siguiente, con la página entera en pantalla |
| Home, End | la primera y la última página |
| `g` | una página por su número, su etiqueta (`iv`, `A-3`) o una fracción del PDF (`40%`) |
| Tab | el índice: ↑↓ eligen, las letras filtran la lista, Enter va, Esc cierra |
| `]` `[` | el capítulo siguiente y el anterior |
| `/` `\` | busca hacia delante y hacia atrás en todo el PDF |
| `}` `{` | el resultado siguiente y el anterior |
| `T` | el texto del PDF; otra vez, las páginas |
| `W` | la página al ancho de la pantalla |
| `+` `-` `1` | más grande, más pequeña, un píxel de la página por un píxel de la pantalla |
| `0` | la página entera otra vez |
| arrastrar con el ratón | esa parte de la página sola, tan grande como quepa; un clic, la página entera |
| un clic en un enlace | la página a la que lleva |
| `>` `<` | las páginas giradas un cuarto de vuelta en el sentido del reloj, y de vuelta |
| `X` | los márgenes blancos recortados; otra vez, la página entera |
| `N` | noche: los colores invertidos; otra vez, como impreso |
| `M` | lee de derecha a izquierda; otra vez, de izquierda a derecha |
| `R` | recuerda dónde se detiene la lectura; otra vez, lo olvida |
| `I` | el informe del PDF; otra vez, las páginas |
| Esc | cierra |

El pie dice `page 4 of 320`, o `page iv (4 of 320)` cuando la página tiene una etiqueta distinta de su número, `pages 4–5 of 320` con dos páginas, y lo que esté activo: `width`, el tamaño en porcentaje, `turned 90°`, `margins cut`, `night`.

### Las páginas

- **Cada página se dibuja al tamaño en que se ve**, y las siguientes se dibujan mientras lees la de la pantalla, como las de un cómic se leen por adelantado. Para ampliarla, la página se dibuja entera con hasta 24 millones de píxeles, así que el zoom sigue nítido hasta unas cinco veces el tamaño de la pantalla.
- **`>` y `<`** giran todas las páginas del PDF un cuarto de vuelta, sumado al giro que la página ya tiene, para un escaneo tumbado de lado. Con `R`, el giro se guarda con la página.
- **`X`** recorta los márgenes blancos de cada página: la página se dibuja pequeña una vez, y lo que no es blanco, con un 2% alrededor, es lo que se ve. Cada página se recorta como es, así que las pares y las impares pueden diferir. Una página en blanco no se recorta.
- **`N`** invierte los colores: el papel blanco se vuelve negro y las letras negras, claras, y las imágenes también se invierten. Dura hasta que el PDF se cierra.
- **Dos páginas lado a lado**, `W`, el zoom y el ratón son los de los cómics (consulta [Dos páginas lado a lado](#dos-páginas-lado-a-lado)). Qué páginas van juntas lo dice el PDF cuando lo dice (`/PageLayout`): `TwoPageLeft` y `TwoColumnLeft` las juntan desde la primera (1–2, 3–4); los demás, y un PDF que no dice nada, dejan la primera sola, como en un libro impreso. Un PDF que dice que se lee de derecha a izquierda (`/Direction /R2L`) se abre como un manga, y `M` lo invierte, como en los cómics. Un PDF no tiene viñetas ni cuadrícula: `]` y `[` son sus capítulos.

### Índice, etiquetas y enlaces

- **Tab** muestra el índice del PDF en lugar de la página, con la entrada de la página en pantalla marcada. Una entrada que no lleva a ninguna página queda en la lista, y Enter en ella no hace nada. Un PDF sin índice dice `This PDF has no contents`.
- **`]` y `[`** van a la entrada siguiente y a la anterior del índice, en el orden de las páginas, en cualquier nivel.
- **Las etiquetas** son los nombres que un PDF da a sus páginas: `i`, `ii` en un prólogo, `A-1` en un apéndice. El pie las muestra, y `g` las acepta sin distinguir mayúsculas; de dos páginas con la misma etiqueta, `g` va a la primera.
- **Un clic en un enlace** a una página del PDF va a ella, y Backspace vuelve. Un enlace a una dirección nunca se abre: la nota muestra la dirección (`Xylem opens no address`), para copiarla de la pantalla. Cualquier otra acción (iniciar un programa, JavaScript, enviar un formulario) nunca se hace, y la nota dice cuál es.

### La búsqueda, y el texto

**`/`** y **`\`** buscan en todo el PDF, hacia delante y hacia atrás desde la página en pantalla, con las reglas de la búsqueda del visor (consulta [Búsqueda](#búsqueda)), línea por línea. El texto lo lee un proceso propio, así que las páginas siguen pasando mientras tanto; la nota dice `Searching page 120 of 320 (Esc stops)`, y Esc la detiene. Un resultado se marca en amarillo en su página, girado y recortado como la página, y **`}`** y **`{`** van al resultado siguiente y al anterior. La búsqueda termina en la última página y en la primera: no da la vuelta. Un PDF de páginas escaneadas no tiene texto, y dice `This PDF has no text (scanned pages?)`.

**`T`** muestra el texto de todas las páginas como un solo documento, con una línea `— page iv (4) —` entre páginas; la búsqueda y las demás teclas del texto del visor funcionan ahí. `T` otra vez vuelve a la página en la que se pulsó. El texto viene de las letras que dibuja la página: las ligaduras se vuelven sus letras, cualquier espacio en blanco un espacio, y una palabra partida con guion al final de una línea queda partida. Se guarda el texto de hasta 64 MiB de páginas; por encima de eso, las páginas más lejanas de la última se leen otra vez cuando hace falta.

### Contraseñas

La mayoría de los PDF llamados protegidos solo restringen imprimir y copiar, y se abren sin preguntar nada. Uno que necesita contraseña la pide al pie de la pantalla: lo que se escribe aparece como puntos y no queda en el historial de los prompts. Tres contraseñas equivocadas, o Esc, muestran sus bytes. La contraseña solo se guarda mientras el PDF está abierto, nunca en el disco, ni siquiera en `reading.toml`.

### Dónde te detuviste, y el informe

**`R`** recuerda dónde se detiene la lectura, como en un cómic: la página, y el giro de `>` y `<`. Un PDF se conoce por un hash del principio de sus bytes y su tamaño, nunca por su nombre. Su título, del `/Title` del propio PDF, solo se guarda con **Keep the titles of the books**.

**`I`** muestra un informe del PDF en lugar de las páginas, e `I` otra vez vuelve a ellas:

- su versión, sus páginas, el tamaño de la primera en milímetros y pulgadas, la página en pantalla;
- su índice, sus etiquetas, cómo van juntas sus páginas y en qué sentido se lee;
- cuántas páginas no tienen texto, entre aquellas cuyo texto se leyó (con `T` o una búsqueda);
- lo que dice de sí mismo: título, autor, asunto, palabras clave, creador, productor, fechas;
- cómo está cifrado (RC4 o AES, y cuántos bits), si se pidió una contraseña, y lo que su dueño no permite (imprimir, modificar, copiar, notas y formularios);
- lo que un PDF puede hacer y Xylem nunca hace: JavaScript (en sus nombres, al abrirse, en las acciones de sus páginas), programas que iniciar, archivos dentro de él (con el tamaño que declara cada uno), formularios (también XFA), y los enlaces que van fuera, con sus direcciones;
- cuántas veces se modificó el archivo después de escrito: cada cambio se añade al final del archivo, así que un PDF firmado y luego modificado muestra páginas distintas de las que se firmaron;
- cómo está encerrado el proceso que lo lee;
- lo que se guarda de la lectura, y el tiempo leído.

Las páginas se recorren para el informe durante 2 segundos como máximo; pasado eso, el informe dice que solo se vieron las primeras páginas.

### En Autoview

Autoview muestra la primera página, dibujada pequeña (8 millones de píxeles como máximo), por un proceso propio con 2 segundos para abrir el PDF y 2 más para dibujarla. Un PDF que necesita contraseña, uno que tarda más y uno de más de 128 MiB muestran sus bytes, con una nota que termina en `V shows it as a PDF`. Las páginas solo se pasan con `V`.

### Qué se lee, y los límites

Un PDF lo lee hayro, un lector escrito en Rust, en un proceso aparte (`xy --pdf-worker`), porque un PDF se toma como hostil: sus flujos comprimidos no tienen límite propio, y una página puede tardar lo que quiera en dibujarse.

- **Encerrado, en Linux:** una vez abierto el PDF, el proceso se encierra antes de leer un byte de él. Landlock le quita todo derecho sobre archivos (y, en los kernels más nuevos, sobre la red y sobre las señales a otros procesos), y seccomp solo deja pasar las llamadas que hace el lector: leer el PDF y las peticiones, escribir las respuestas, memoria nunca ejecutable. Cualquier otra llamada mata el proceso, y la página dice `the reader tried something it may not do, and was stopped`. El informe (`I`) dice cómo está encerrado el lector. Si un PDF se detiene así en todas las páginas, `sandbox = false` en el archivo de configuración deja libre el proceso (consulta [Configuración](configuration.md)).
- **Memoria:** el proceso tiene 2 GiB. En Linux y los BSD el kernel le niega más; en Windows, un job object; en macOS el proceso se vigila a sí mismo y termina al pasarse.
- **Tiempo:** 10 segundos para abrir el PDF y 10 para dibujar una página. Esc cierra el visor al instante, y detiene lo que se está dibujando.
- **Cuando el proceso termina mal** (sin memoria, sin tiempo, con un fallo), la página dice por qué, y la página siguiente lo inicia de nuevo. Tres veces seguidas, o un archivo que cambió mientras tanto, y el PDF se da por perdido.
- **El archivo:** hasta 512 MiB, que el proceso lee entero, y hasta un millón de páginas. Solo de este disco: un PDF dentro de un archivo comprimido o en una máquina remota dice que lo copies aquí antes, y muestra sus bytes.
- **Lo que vuelve** del proceso se comprueba antes de usarlo: los tamaños de las imágenes, las cuentas, los lugares de los enlaces y de las letras. Todo texto del PDF (títulos, etiquetas, direcciones, el texto de las páginas) llega a la pantalla sin caracteres de control.
- **No se hace:** rellenar formularios, notas, JavaScript, leer el texto de páginas escaneadas (OCR), ni PDF cifrados con un método que hayro no lee.

## Ejecutables

Un ejecutable, una biblioteca o un archivo objeto se abre como un informe, sea cual sea su nombre: ELF (Linux, BSD), PE (`.exe`, `.dll`, `.sys` de Windows, también .NET) y Mach-O (macOS, también binarios universales con varias arquitecturas). Se reconoce por sus primeros bytes, nunca por su nombre. El informe dice:

- qué es (ejecutable, biblioteca, objeto, core dump), para qué máquina, 32 o 64 bits, su punto de entrada, y su intérprete, subsistema o sistema mínimo;
- **protecciones**, cada una `yes` o `no`, con `⚠` donde falta: en ELF, PIE, una pila que no ejecuta código (NX), RELRO (completo o parcial), el canario de la pila, FORTIFY y las rutas de bibliotecas (RPATH, RUNPATH: una relativa o una en `/tmp` se marca); en PE, ASLR, ASLR de alta entropía, DEP, Control Flow Guard; en Mach-O, PIE y pila ejecutable;
- **firma**: si la hay y de qué tamaño. **No se verifica**, y el informe lo dice;
- **señales** de algo escondido: una sección de entropía alta (empaquetada o cifrada), el nombre de un empaquetador (UPX...), datos después de la última sección (un overlay, donde los instaladores y algunos malware guardan datos), una sección a la vez escribible y ejecutable, un punto de entrada fuera de toda sección ejecutable;
- **identidad**: build ID, debug link, UUID, ruta del PDB, el compilador, la versión de Go; la fecha de compilación de un PE, que escribe el enlazador y puede ser cualquiera;
- las bibliotecas que necesita, y las listas de secciones, segmentos, importaciones, exportaciones y símbolos, de hasta 2.000 filas cada una.

Nada se ejecuta ni se carga para hacer el informe: ni siquiera `ldd`, que en algunos casos ejecuta el programa. El archivo lo lee un proceso propio (`xy --report-worker`), uno por cada archivo, con un techo de memoria y encerrado en Linux como el de las imágenes; si termina mal se muestran los bytes, y la nota dice por qué. `H` muestra los bytes, y vuelve. Un archivo más grande que el límite de lectura se lee solo donde el informe lo necesita, 256 MiB como máximo en total; Autoview hace el informe del comienzo que leyó, y dice que puede dejar cosas fuera.

## Certificados y claves

Un certificado, una cadena o un conjunto de ellos, una solicitud de certificado (CSR), una lista de revocación (CRL), una clave privada o pública, una clave OpenSSH, `authorized_keys` y `known_hosts` se abren como un informe. El PEM se lee en un archivo con nombre para ello (`.pem`, `.crt`, `.cer`, `.key`, `.csr`, `.crl`, `.pub`...) o sin extensión (`id_ed25519`); el DER en un `.der`, `.cer`, `.crt`, `.crl` o `.csr` que sea un valor DER entero. Un bloque PEM dentro de código fuente o de un documento deja ese archivo como está.

- **Un certificado:** su subject y su issuer (y si es autofirmado), el número de serie, la validez con los días que quedan (vencido, todavía no válido, o que vence en 30 días o menos se marcan `⚠`), la clave pública (RSA por debajo de 2048 bits y DSA se marcan), la firma (MD5 y SHA-1 se marcan), los nombres (se señala un nombre en punycode `xn--`), el uso de la clave, el uso extendido, si es una CA, las direcciones de su CRL y de la información de la autoridad, una extensión crítica desconocida (marcada) y su huella SHA-256.
- **Varios certificados:** el informe dice si están en orden, cada uno emitido por el siguiente, comprobado solo por sus nombres e identificadores de clave. **Aquí no se verifica ninguna firma**, y el informe lo dice.
- **Una clave privada:** solo su tipo y su tamaño (RSA 2048 bits, EC P-256, PKCS#8 cifrada con PBES2...) y, en OpenSSH, si está cifrada y su huella. Sus números nunca aparecen en el informe. En Autoview, una clave privada muestra este informe, nunca su texto, para que no aparezca en la pantalla solo por pasar sobre ella; `T` en el visor muestra el texto.
- **Claves públicas, `authorized_keys` y `known_hosts`:** una fila por clave, con su tipo y tamaño, su huella SHA-256 tal como la escribe `ssh-keygen -l`, y su comentario. Una opción `command=` se marca, porque cambia lo que la clave permite; un host con hash se muestra como tal.

Nada se descarga: las direcciones de una CRL o de un OCSP solo se muestran. Los bloques los lee un proceso propio (`xy --report-worker`), encerrado en Linux, que recibe los bytes y no abre ningún archivo. Antes de que cualquier parser vea un bloque, se comprueban su anidamiento (64 niveles como máximo) y sus longitudes; un archivo tiene como máximo 1.000 bloques de 64 KiB cada uno. No se leen PKCS#12 (`.p12`, `.pfx`) ni claves PGP.

## Torrents

Un archivo `.torrent` se abre como un informe de lo que descargaría: su nombre, el tamaño total y el número de archivos, el tamaño y el número de sus piezas, cuándo y con qué se hizo, su comentario, su info hash (el SHA-1 de su parte `info`, que es lo que nombra el torrent ante un tracker; en la versión 2, también el SHA-256), sus trackers y semillas web, y sus archivos con el tamaño de cada uno, hasta 5.000. **H** muestra los bytes.

No se descarga nada, y no se pregunta a ningún tracker: las direcciones solo se muestran. Una ruta del torrent que saldría de la carpeta de la descarga (una parte que es `..`, está vacía o tiene una barra) se cuenta, y el informe dice cuántas hay, porque un programa que confía en esas rutas escribe en otro lugar. El archivo lo lee el proceso de los informes (`xy --report-worker`), encerrado en Linux, sin recursión, con 64 niveles de anidamiento como máximo y topes en lo que se guarda; uno cortado por la mitad muestra lo que se leyó y lo dice. No se leen los enlaces magnet ni los archivos de reanudación de cada programa.

## Paquetes de Linux

Un paquete Debian (`.deb`, `.udeb`, `.ddeb`), un RPM (`.rpm`) y un paquete de Arch Linux (`.pkg.tar.zst`, `.pkg.tar.xz`, `.pkg.tar.gz`, `.pkg.tar.bz2`) se abren como un informe, con **V** y en Autoview. El paquete solo se lee: no se instala, no se extrae ni se ejecuta nada.

- el resumen: nombre, versión, arquitectura, quién lo hizo, tamaño, descripción, licencia y dirección;
- **Warnings**, o `Nothing flagged.`, los fuertes primero: un archivo setuid o setgid o en el que cualquiera puede escribir, un nombre que sale hacia arriba con `..` o que no es UTF-8, un enlace que sale del paquete, un archivo de dispositivo, un archivo en un lugar que cambia el comportamiento del sistema (`/etc/sudoers.d`, `/etc/pam.d`, `/etc/ld.so.preload`, las listas de fuentes de paquetes), triggers, un script de instalación o archivo de metadatos que aparece más de una vez (vale la última copia, que es la que se muestra) o que es un enlace, y un `.INSTALL` de Arch fuera de los metadatos del paquete (pacman lo ejecuta). Cualquier script de instalación también se lista. `Nothing flagged.` solo dice que estas comprobaciones no encontraron nada: ningún paquete se llama seguro; cuando solo se leyó parte del paquete, dice `Nothing flagged in what was read (see Reading).`;
- **Scripts**: cada script de instalación (`postinst`, `%post`, un `.INSTALL` de Arch...) mostrado como texto, hasta 1 MiB cada uno. Nunca se ejecuta;
- **Triggers** y **Relations** (depende, entra en conflicto, provee...);
- **Files**: una tabla con Mode, Owner, Size, Path y Link. `!` marca un archivo señalado y `(config)` un archivo de configuración;
- la **Signature** (solo en RPM): lo que el paquete dice sobre ella. Se **muestra y nunca se verifica**, y el informe lo dice;
- el **Changelog**, cuando el paquete lo tiene;
- **Reading**: lo que se leyó y lo que no.

`H` muestra los bytes, y vuelve.

**Lo que lee V.** El informe aparece al instante. En un `.deb` y en un paquete de Arch, los modos y los propietarios de los archivos se leen después de la parte de datos, en segundo plano, hasta 60 s y 2 GiB descomprimidos: el encabezado dice que está leyendo, **Esc** lo detiene y el informe dice dónde se detuvo. Un RPM guarda todo en su encabezado, así que no hay nada que esperar. Autoview lee solo el comienzo del paquete, lo dice y sugiere **V**.

En el [Escaneo](views.md), la categoría **Paquetes** lista un paquete con cualquier script de instalación o un aviso fuerte. Cada etapa de la lectura se detiene a los 10 s, así que un paquete Arch comprimido, que se descomprime y luego se lista, puede tardar el doble; **Esc** la detiene. Un paquete dentro de un archivo comprimido se lee de la memoria en las mismas dos etapas. Un paquete cuya lectura se detiene antes de mostrar nada va a **No analizados**.

## Logs

Un log se abre como texto, con los colores de sus niveles, y el pie dice `Log`. Un archivo es un log por su nombre (`.log`, `.out`, `.err`, uno rotado como `app.log.1` o `app.log.2.gz`, `syslog`, `messages`, `kern.log`) o por su contenido: la mayoría de sus primeras líneas empieza con fecha y hora (`2026-11-16 10:00`, `[2026-11-16 ...`, o el `Nov 16 10:00:00` de syslog).

- **Niveles:** la primera palabra de nivel en las primeras 120 columnas de una línea, en mayúsculas o no, le da su color: errores (`ERROR`, `ERR`, `FATAL`, `CRIT`, `PANIC`...) en rojo, avisos (`WARN`, `WARNING`) en amarillo, `DEBUG` y `TRACE` atenuados. También cuenta el `<n>` de syslog al comienzo de una línea, y el nivel de un log en JSON (`"level":"error"`). Una línea sin nivel, como un stack trace, toma el de la anterior. `C` apaga los colores.
- **Colores ANSI:** los colores que un programa escribió en su log (`ESC [31m`) se muestran como colores, y sus secuencias salen del texto. Cualquier otra secuencia se descarta, porque podría mover el cursor o escribir en el portapapeles (OSC 52), y la cabecera las cuenta, como en `[ANSI: 3 removed]`. `H` sigue mostrando los bytes tal cual, y la búsqueda mira el texto sin las secuencias. En un archivo de más de 16 MiB, leído a través de una ventana, las secuencias se muestran como `·`, como en cualquier texto, y los colores son los de los niveles.
- **Seguir:** con la última línea en pantalla (Fin), las líneas nuevas entran a medida que el programa las escribe, y la pantalla se queda al final; la cabecera dice `[FOLLOW]`. El archivo se mira cada medio segundo, también en un recurso compartido de red. Subir, o buscar, deja de seguirlo; Fin lo retoma. Con un filtro (`&`), las líneas nuevas pasan por él. Si el archivo se achicó o cambió en lugar de crecer (rotado o reescrito), la cabecera dice `(the file changed: R reloads)`, y no se lee nada hasta R. Un log comprimido no se sigue.

## Parches

Un `.patch` o `.diff`, o cualquier texto que empiece como uno (`diff --git`, o `---`, `+++` y `@@`), se abre como texto con los colores de un parche. El Git diff (Ctrl+D) se muestra igual. La cabecera lo resume, como en `[12 files, +340 −98]`, y el pie dice dónde está la parte de arriba de la pantalla: `3/12 src/viewer.rs @@ 2/5`.

| Tecla | Acción |
|---|---|
| `]` `[` | archivo siguiente o anterior |
| `}` `{` | hunk siguiente o anterior |
| `Tab` | la lista de los archivos, con `+` y `−` de cada uno; las letras la filtran, `Enter` va a uno |

Algunos cambios hacen más que cambiar líneas, y es fácil pasarlos por alto en una lectura rápida. Se muestran en rojo, y la cabecera los cuenta como `to check`:

- un archivo que pasa a ser ejecutable (`100755`), un enlace simbólico (`120000`) o un submódulo (`160000`);
- una ruta absoluta, que sube con `..`, que entra en `.git` (un hook es código que Git ejecuta), o con caracteres de control, de dirección del texto o invisibles (un nombre como `invoice‮fdp.exe` oculta su extensión real).

La cabecera también cuenta:

- `look unchanged`: una línea quitada y una añadida que solo difieren en lo que no se ve, como espacios, `\r`, caracteres invisibles o letras parecidas (una `а` cirílica en lugar de una `a` latina). El par se muestra en amarillo;
- `hunks with wrong counts`: un hunk cuya línea `@@` no coincide con sus líneas. El índice sigue las líneas que hay, nunca los números;
- `whitespace`: líneas añadidas con un espacio al final, o con un espacio antes de un tabulador en la sangría, como lo señala `git diff --check`.

Una serie de `git format-patch` muestra cada mensaje en la lista, por su asunto. Nunca se aplica nada. En un archivo de más de 16 MiB, leído a través de una ventana, los colores se mantienen, pero no hay índice: `]`, `}` y Tab lo dicen.

## Caracteres de control de dirección

Algunos caracteres invisibles cambian la dirección del texto y pueden hacer que un código parezca distinto de lo que realmente dice (Trojan Source, CVE-2021-42574). El visor nunca los oculta: cada uno aparece como un `·` rojo, y el encabezado indica cuántos hay.

## Codificación del texto

Xylem descubre la codificación solo, en este orden: primero descomprime el archivo, luego busca un BOM (UTF-8, UTF-16 LE o BE), luego UTF-16 sin BOM, luego UTF-8. Un archivo que no es nada de eso es texto antiguo: Xylem elige CP850 (DOS, Europa occidental) o Windows-1252 contando las letras con tilde. Los archivos `.reg` de Windows son UTF-16 y se abren como texto normal.

**O** muestra el archivo en la siguiente codificación: UTF-8, CP850, Windows-1252, CP437, Windows-1251, KOI8-R, UTF-16 LE, UTF-16 BE y de nuevo UTF-8. El pie dice cuál, y la cabecera muestra su nombre cuando no es UTF-8. Si eliges UTF-16 en un archivo que se abrió en hexadecimal, pasa a texto. Tu elección se mantiene después de editar el archivo y volver.

Para usar siempre una sola codificación en los textos antiguos, en lugar de la suposición, pon `legacy_charset` en `cp850`, `cp1252` o `cp437` (**K** en la página 2 de la [configuración](configuration.md)). El valor por defecto es `auto`.

## El inspector de datos

En hexadecimal, `I` activa el inspector de datos: un cuadro que dice qué son los bytes bajo un cursor como números y como fechas, lo que un volcado hexadecimal deja al cálculo mental. `I` otra vez, o Esc, lo desactiva.

El cursor empieza en el primer byte de la pantalla y queda marcado en sus dos dígitos y en su carácter a la derecha. Las flechas lo mueven un byte y una fila, PgUp y PgDn una pantalla, Home y End a los extremos del archivo; cualquier otra tecla hace lo que hace en hexadecimal. Cuando la vista se mueve sin él (la rueda, una búsqueda, un salto a un desplazamiento) el cursor la acompaña, en la misma columna.

El título del cuadro es el desplazamiento del cursor, en hexadecimal y en decimal. Cada fila es una lectura de los bytes que empiezan allí, en orden little-endian y big-endian:

| Fila | Lo que lee |
|---|---|
| `8 bits` | el byte: decimal (y con signo, cuando es negativo), hexadecimal, binario, y su carácter cuando es ASCII imprimible |
| `16 bits`, `32 bits` | un entero, y su valor con signo cuando es negativo |
| `64 bits`, `64 signed` | los mismos ocho bytes, sin signo y con signo |
| `Float 32`, `Float 64` | un número de coma flotante |
| `Unix time 32` | segundos desde 1970 |
| `Unix time 64` | segundos desde 1970, o milisegundos (`(ms)`) cuando los segundos no dan una fecha |
| `FILETIME` | una fecha de Windows: periodos de 100 ns desde 1601 |

Las fechas están en UTC, y solo de 1601 a 9999: cualquier otro valor muestra `—`, igual que un valor cuando el archivo termina antes de su último byte. El cuadro queda abajo, sobre los bytes, y pasa arriba cuando el cursor está allí; una pantalla demasiado pequeña para él no lo muestra.

## El texto dentro de un archivo binario

En un archivo que no es texto (un ejecutable, una imagen, una base de datos, un documento de Office, un archivo de tipo desconocido), `H` después del volcado muestra solo las secuencias de texto que hay entre sus bytes, como hace el comando `strings`, y el marco dice `STRINGS`. Es donde se puede leer una versión, una ruta, una dirección, un mensaje o un nombre guardados dentro de un programa sin ejecutarlo.

```
000003ab   /lib64/ld-linux-x86-64.so.2
000020c1   __gmon_start__
0004a310 w Could not open the file
```

Cada fila es una secuencia de 4 caracteres o más y el desplazamiento, en hexadecimal, donde empieza en el archivo. Una secuencia es texto de un byte por carácter o UTF-8, así que el texto acentuado aparece; una `w` marca una secuencia guardada en UTF-16, dos bytes por carácter, como guardan las suyas los programas de Windows. Una secuencia de más de 100 caracteres sigue en la fila siguiente, con su propio desplazamiento.

- **`F`, `B`, `/`** buscan en las secuencias, y `Space` va a la siguiente encontrada.
- **`g`** pide un desplazamiento y va a la secuencia que lo contiene, o a la primera después.
- **`H`** vuelve a la vista en que se abrió el archivo; desde allí `H` muestra el hexadecimal en el desplazamiento de la secuencia que estaba arriba, para ver los bytes a su alrededor. `D` va al volcado.

Un archivo de texto no tiene ese paso en `H`: sus secuencias serían el propio texto.

Nada del archivo se interpreta: los bytes solo se miran. Los caracteres de control y los que cambian la dirección del texto terminan una secuencia y nunca se muestran. Se miran como mucho los primeros 64 MiB del archivo, dentro del tiempo que el visor tiene para un archivo, y se guardan hasta 500.000 secuencias; cuando se detiene antes del final, la nota dice cuánto se miró.

## Archivos grandes

Con **V**, un archivo en disco de más de 16 MiB no se carga: el visor guarda las líneas cercanas a la pantalla, unas 2000, y lee las demás del archivo a medida que avanza, sin bloquear la pantalla. Una línea aún no leída aparece como `…` por un momento. Así el archivo no tiene límite de tamaño, y la memoria usada no crece con él.

- **Las líneas se cuentan en segundo plano.** El pie muestra `Line 1 of 1,234,567+ (counting…)` y luego el total. **End** y **g** van a cualquier línea ya contada. Esc detiene el recuento, y lo contado se conserva.
- **La búsqueda** (`F`, `B`, `/`, `\`, Space) recorre el archivo en segundo plano: el pie muestra `Searching... line 1,200,000 (Esc stops)`, y la pantalla va a la coincidencia cuando se encuentra.
- **El filtro de líneas** (`&`) recorre todo el archivo en segundo plano, y las líneas aparecen a medida que se encuentran, hasta 1 000 000. Esc lo detiene y conserva lo encontrado.
- **El hexadecimal** (`H`) lee los bytes donde está la pantalla, y su búsqueda también recorre el archivo.
- **Otra codificación** (`O`) vuelve a leer las líneas; con UTF-16 se cuentan de nuevo, porque una línea termina en otro lugar.
- **Sin colores de sintaxis ni Markdown renderizado**: ambos leen el texto desde el principio.
- **Una línea de más de 1 MiB** se corta en pantalla, terminando en `…`; el hexadecimal la muestra entera.
- **Si el archivo cambia** mientras está abierto, el encabezado dice `(the file changed: R reloads)`, y **R** lo vuelve a leer y regresa a la línea en la que estaba.
- **Un Batch** (`Ctrl+B`) sobre el texto sigue leyendo el archivo en memoria, hasta el límite de tamaño de abajo, y avisa cuando eso no es todo el archivo.

Para llegar a una línea, el visor anota dónde empieza cada línea 256.ª, unos 8 bytes por cada 256 líneas, solo en memoria. Los controles de dirección del texto se cuentan en todo el archivo junto con las líneas (en UTF-8), y el encabezado muestra cuántos se han encontrado hasta ahora.

Un archivo comprimido, una entrada de un archivo comprimido, un archivo en una máquina remota y Autoview no se leen así: no se puede saltar dentro de ellos, así que siguen el límite de tamaño de abajo.

## Límite de tamaño

En esos casos, y en los archivos de hasta 16 MiB, el visor lee solo el principio de un archivo demasiado grande, y el encabezado dice `(showing first N MiB)`. Cuánto lee lo decide la opción `viewer_max_size` (**L** en la página 2 de la [configuración](configuration.md)): `auto`, `16`, `64`, `256` o `1024` (MiB). Con `auto`, el valor por defecto, el límite es 1/32 de la RAM de la máquina, nunca menos de 16 MiB ni más de 256 MiB (son 16 MiB si no se puede leer la RAM). La pantalla de configuración muestra el valor en uso, por ejemplo `auto (256 MiB)`.

Dos casos no siguen esta regla. Autoview siempre lee 1 MiB. Un archivo en una máquina remota (SFTP) se lee como máximo hasta 16 MiB, porque Esc no puede cancelar esa lectura.

Un límite mayor cuesta memoria y tiempo: con `1024`, un texto comprimido que se descomprime hasta ese tamaño ocupa unos 2 GiB de RAM. Las líneas muy cortas cuestan más que sus bytes, porque cada línea tiene su propia gestión, y lo mismo pasa con los tabuladores y los caracteres de control de dirección ocultos: el visor guarda líneas hasta cerca del doble del límite de tamaño en memoria y, pasado eso, el encabezado dice `(showing first N lines)`. Un log de líneas normales (unos 100 bytes) nunca se corta por esto.

## Archivos comprimidos

Los archivos que terminan en `.gz`, `.xz`, `.zst` o `.bz2` se abren descomprimidos, como texto. Xylem mira los primeros bytes del archivo, no el nombre, y abre solo un nivel: un `.gz` dentro de otro `.gz` sigue comprimido. El encabezado muestra `gzip → N bytes` (el formato y el tamaño tras descomprimir).

La descompresión tiene límites. El visor lee hasta el límite de tamaño, tarda como máximo 3 s y usa como máximo 64 MiB de memoria para el diccionario de xz o la ventana de zstd. En Autoview los límites son 1 MiB, 100 ms y 16 MiB. Cuando se alcanza el límite de salida o el de tiempo, el encabezado dice `(showing first N bytes decompressed)`. Una nota explica lo que pasó:

- `decompression stopped after 3 s` (100 ms en Autoview)
- `compressed data truncated or corrupt` (datos comprimidos truncados o dañados)
- `needs more than 64 MiB of memory to decompress` (16 MiB en Autoview, con ` (V to view)` cuando los 64 MiB de V pueden bastar)

La nota desaparece con la primera tecla, pero el encabezado conserva el problema: `(truncated or corrupt)`, `(incomplete: …)` cuando el límite de memoria detuvo la descompresión a medias, o `(not decompressed: …)` cuando no se pudo descomprimir nada (entonces los bytes sin procesar se muestran en hexadecimal).

Autoview muestra la nota en su título. En modo hexadecimal (`H`) se ven los bytes descomprimidos. Los colores siguen el nombre sin la extensión de compresión: `app.rs.gz` se colorea como Rust.

Para un `.tar.gz` (o `.tar.xz`...), la nota dice `TAR archive: Alt+F5 opens it as a folder` (Alt+F5 lo abre como una carpeta).

Para ver los bytes comprimidos, desactiva `viewer_decompress` (**J** en la página 2 de la [configuración](configuration.md)).

## Modo tabla

Las hojas de cálculo, CSV, DBF, SQLite y Parquet se abren como una cuadrícula, con filtro SQL: consulta [Tablas](tables.md).

Véase también: [buscar en los archivos marcados](search.md).
