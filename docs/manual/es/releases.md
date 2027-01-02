# Notas de versión

La versión más reciente primero. Cada sección enumera qué hay de nuevo, qué
cambió para quien usaba la versión anterior y las teclas que cambiaron. Las notas
completas de cada versión se encuentran en
`https://github.com/andrelnfernandes/xylem/releases`.

## Próxima versión

**Novedades.**

- Imágenes en más terminales. Además del protocolo de Kitty (Kitty, Ghostty),
  las imágenes, las páginas de PDF, los cómics y los libros en páginas se
  dibujan con los píxeles de la pantalla en cualquier terminal que diga tener
  el protocolo de imágenes de iTerm2 (iTerm2, WezTerm, mintty) o Sixel
  (Windows Terminal 1.22 o posterior, foot, xterm con `-ti vt340`). Xylem
  pregunta al terminal y se guía por su respuesta, no por su nombre.
  [Imágenes](viewer.md#imágenes)
- `pictures` en el archivo de configuración también acepta `"kitty"`,
  `"iterm2"` y `"sixel"`, para un terminal que tiene uno y no lo dice.
- `blocks = "sextants"` u `"octants"` dibuja la imagen con caracteres más
  finos donde el terminal no tiene gráficos.
- **Alt+P** reproduce un vídeo con `mpv --vo=sixel` en un terminal con Sixel.
- `xy --graphics` muestra lo que responde el terminal por sus gráficos.

**Cambios.**

- Una imagen en medios bloques usa la media de la luz de sus píxeles, no de
  sus niveles: una línea fina conserva su peso cuando la imagen se reduce.
- Xylem pregunta a todo terminal qué dibuja al iniciar (antes, solo a Kitty y
  Ghostty), y espera como máximo un segundo la respuesta.
  `pictures = "blocks"` no pregunta nada.

## 0.12.0

**Novedades.**

- **K** (seeK) ocupa el lugar de `W` y `P`: una sola caja para palabras,
  que busca en el nombre o el texto de los archivos, una condición SQL, con el
  texto como la columna `content` (`content LIKE '%factura%'`), o una consulta
  entera. Los resultados aparecen mientras escribes y Enter los convierte en la
  lista de archivos. Busca en la carpeta y sus subcarpetas, y Tab lo cambia
  (esta carpeta, la lista, los archivos marcados con Ctrl+K o el disco entero,
  leído desde su cabecera sin registrarlo). Lee el texto por sí sola, y solo
  pregunta por encima de 2 GiB, por SSH y en el disco entero; y cuando no
  encuentra nada dice por qué: la parte de la condición que ningún archivo cumple, las
  extensiones que hay, los archivos no leídos, los ocultos y el filespec.
  [seeK](sql.md)
- Un catálogo del disco (F en los índices, Alt+N en seeK): el nombre, el
  tamaño, las fechas, el modo y el propietario de cada archivo, guardados en la caché. seeK en el
  disco entero evalúa primero los archivos del catálogo, con resultados en
  segundos, y luego recorre el disco para poner la respuesta al día.
  [Un catálogo del disco](sql.md#un-catálogo-del-disco)
- Alt+N pasó a la caja de seeK, donde abre los índices: una línea por cada
  índice de palabras y cada catálogo, con su tamaño o sus archivos y su fecha.
  W indexa la carpeta en que empezó la caja, F cataloga su disco, F2 elige
  otra carpeta, Enter actualiza una línea y Del la elimina, después de
  preguntar. El pie escribe sobre qué actúan W y F. El índice de palabras
  recorre la rama en el disco, registrada o no. En el árbol y en la ventana de
  archivos, Alt+N dice adónde fue. [Un índice](sql.md#un-índice)
- Una consulta entera (`SELECT` en seeK) corre sobre el lugar elegido con
  Tab: además de la lista y sus archivos marcados, esta carpeta, carpeta y
  subcarpetas y el disco entero, leídos del disco cuando Enter la ejecuta,
  sin registrarlos. `SELECT ext, count(*) FROM files GROUP BY ext` sobre un
  disco de 1,8 millones de archivos tardó cerca de medio minuto.
  [Una consulta entera](sql.md#una-consulta-entera-select)
- ↑ en seeK, en el primer resultado, abre las búsquedas de antes en una lista,
  como en las cajas de Copy, Move y Log. [Teclas en la caja](sql.md#teclas-en-la-caja)
- Escribir en seeK ya no espera a un índice de un disco entero: el índice se
  consulta en segundo plano, y solo para los archivos bajo la rama buscada.
  [Un índice](sql.md#un-índice)
- La caja de seeK da a cada cosa una fila propia: **Where** muestra los cinco
  lugares uno al lado de otro, con F2 para otra carpeta; **Text** dice quién
  responde por el texto (● el índice para todos los archivos, ◐ para algunos,
  con dónde está la mayoría de los demás, ○ sin índice, con Alt+W para crear
  uno); la línea escrita empieza con cómo se lee (`Words ▸`, `SQL ▸`,
  `SELECT ▸`), con la lectura en palabras sencillas debajo, y las teclas
  siguen siendo las mismas. [La caja](sql.md#la-caja)
- **Ctrl+F** en seeK abre un formulario (palabras, nombre, texto, tipo,
  tamaño, fecha y cualquier condición) que escribe la condición de la caja a
  medida que lo rellenas, y vuelve a sus campos a partir de lo escrito.
  [El formulario](sql.md#el-formulario-ctrlf)
- Lo que encontró seeK lo dice en la lista de archivos: el título empieza con
  `seeK:`, lo escrito y dónde buscó, una columna da la carpeta de cada
  archivo, **Esc** vuelve a la carpeta, y **K** abre la misma búsqueda, como
  seleccionada. [La caja](sql.md#la-caja)
- **P** reproduce un archivo de audio o un vídeo dentro del marco de Xylem,
  con mpv o el reproductor que `[players]` indica para el archivo, ejecutado
  sin shell: una canción con `--no-video`, un vídeo en medios bloques de
  colores (`--vo=tct`). **Alt+P** reproduce un vídeo con el terminal entero,
  en imágenes donde el terminal las dibuja con el protocolo de Kitty. En el
  visor un archivo de audio o un vídeo se abre como una página de sus
  etiquetas, su duración, el tamaño de la imagen y su tamaño, donde `P` lo
  reproduce. **Ctrl+P** reproduce las canciones y los vídeos marcados uno
  tras otro. [Reproducir audio y vídeo](files.md#reproducir-audio-y-vídeo)
- Las condiciones y las consultas tienen las columnas `created`, `owner` y
  `group_name`, preguntadas al disco solo cuando se usan. En Windows el
  propietario y el grupo salen del descriptor de seguridad del archivo, en
  seeK, en una consulta y en el modo de visualización de propietario (Alt+F).
  [Una condición SQL](sql.md#una-condición-sql)
- Las condiciones y las consultas leen lo que los archivos dicen de sí
  mismos: `title`, `author` y `pages` de PDF, Office, EPUB, MOBI, FB2 y
  cómics; `width` y `height` de imágenes y vídeos; `camera` y `taken` del
  EXIF de las fotos; `artist`, `album`, `year` y `duration` de MP3, FLAC,
  Ogg y M4A. Solo se abren los archivos del tipo adecuado, y solo cuando la
  condición lo necesita. [Lo que los archivos dicen de sí mismos](sql.md#lo-que-los-archivos-dicen-de-sí-mismos)
- seeK acepta una consulta entera, ejecutada por SQLite sobre la lista:
  `SELECT ext, sum(size) FROM files GROUP BY ext`. El resultado se abre como
  una tabla, donde `s` ordena por la columna del cursor, Ctrl+T marca sus
  archivos en el árbol y Ctrl+S guarda la consulta con un título. Una
  consulta tiene la carpeta superior (`top`), el tipo, el propietario y el
  grupo de cada archivo, mira dentro de los archivos con `contains()`,
  `words()`, `lines()` y `sha256()` (también dentro de un archivo comprimido
  y por SSH, donde pregunta antes), y une la lista con una tabla guardada en
  un archivo: `file('owners.csv')`. Alt+V, `Q` lista 14 consultas listas y
  hasta 20 propias. [Una consulta entera](sql.md#una-consulta-entera-select)
- Una condición de seeK, del filtro de tablas y del Batch acepta una expresión
  regular: `name REGEXP '^log-[0-9]{4}'`. También la búsqueda del visor,
  donde F4 en el prompt pasa por texto, regex y hex.
  [SQL](sql.md#una-condición-sql), [Búsqueda](viewer.md#búsqueda)
- `xy --view ARCHIVO` muestra un archivo en el visor y vuelve al shell, como
  un paginador: sin marco, de modo que el ratón del terminal selecciona el
  texto; desde la entrada estándar (`cmd | xy --view -`); empezando en una
  línea o en un texto (`+120`, `+/error`); varios archivos con `N` y `P`;
  `-s` y `-tN`; los colores de `git log --color` y la negrita de una página
  de `man`; Ctrl+Z. Con la salida en una tubería o en un archivo, copia los
  bytes, como hace `cat`.
  Una tabla que llega por la tubería (CSV, TSV, JSON Lines, SQLite, Parquet,
  XLSX, ODS) se abre como tabla.
  `-F` escribe un texto que cabe en la pantalla y termina, como `less -F`.
  En un texto, `2`, `4` y `8` fijan la parada de tabulación y `0` la devuelve,
  también con V.
  [Un archivo en el visor](cli.md#un-archivo-en-el-visor)
- En el árbol, Alt+G injerta una rama en otra carpeta: un rename en el mismo
  disco; a otro disco, copia la rama, comprueba cada archivo y solo entonces
  elimina el original. [Graft](tree.md#graft)
- Copy y Move dicen la velocidad y cuánto falta (`12.0 MiB/s  1:25 left`).
  [Cuánto falta](copy-move.md#cuánto-falta)
- En Kitty y Ghostty, un EPUB se abre en páginas compuestas como las de un
  libro impreso: con las fuentes y las hojas de estilo del propio libro,
  justificado, con sus figuras, tablas y listas, dos páginas lado a lado en
  una pantalla ancha. `T` va al texto y vuelve, e `Y` cambia la fuente del
  texto (`book_fonts`). Las letras que ni las fuentes del libro ni Noto Serif
  tienen (devanagari, árabe, chino, japonés...) toman una fuente del sistema,
  buscada con `fc-match`. [Un libro en páginas](viewer.md#un-libro-en-páginas)
- Los libros Mobipocket (`.mobi`, `.azw`, `.prc`) se abren como libro, en el
  texto y en páginas. [Mobipocket](viewer.md#mobipocket)
- En un archivo Markdown renderizado, V sigue enlaces a un título del
  archivo (`#install`) y a otro archivo Markdown a su lado
  (`setup.md#install`): Tab y Shift+Tab eligen uno, Enter o un clic lo
  siguen, y Backspace o un clic en `Backspace` en el pie vuelven. Un enlace
  con esquema, con ruta absoluta o con ruta fuera de la carpeta del primer
  archivo abierto nunca se sigue.
  [Markdown renderizado](viewer.md#markdown-renderizado)
- `H` en un archivo lo comprueba con un hash pegado o encontrado en un
  archivo de sumas de verificación a su lado (SHA-256, SHA-512, SHA-384,
  SHA-224, SHA-1); sin ninguno de los dos, muestra el SHA-256 y lo copia.
  [Comprobar un hash](files.md#comprobar-un-hash)
- Alt+Y copia la ruta en otras formas: el nombre, la carpeta, desde la
  carpeta actual, entre comillas para un shell, como dirección `file://`.
  [El portapapeles](files.md#el-portapapeles)
- En hex, `I` activa un inspector de datos: qué son los bytes bajo un cursor
  como enteros, números de coma flotante y fechas, en los dos órdenes de
  bytes. En un archivo binario, `H` después del volcado muestra las
  secuencias de texto que hay entre sus bytes, con sus desplazamientos, como
  hace `strings`. [El inspector de datos](viewer.md#el-inspector-de-datos),
  [El texto dentro de un archivo binario](viewer.md#el-texto-dentro-de-un-archivo-binario)
- `g` en el visor acepta una parte del archivo además de una línea o un
  desplazamiento: `40%` va al 40 % del camino, en un texto, un árbol, el
  hexadecimal, el volcado y las secuencias de texto, como ya hacía en un
  libro. [El visor](viewer.md)
- Info (Alt+I) cuenta las líneas, palabras y caracteres de un archivo de
  texto y lista los atributos extendidos de un archivo, y un `.torrent` se
  abre como un informe de lo que descargaría. [Información](info.md),
  [Torrents](viewer.md#torrents)
- **Permisos** (`A`) acepta los modos simbólicos de `chmod` (`u+x,go-w`,
  `a+rX`) además de los octales, también en una máquina remota.
  [Permisos](attributes.md#permisos-a)
- Tab en el rename de un archivo o directorio cambia las mayúsculas del
  nombre: minúsculas, MAYÚSCULAS, Iniciales En Mayúscula, en la parte donde
  está el cursor: el nombre o, después del punto, la extensión. [Rename](rename.md)
- `xy --chooser-file ARCHIVO` deja que otro programa te pida archivos: un
  editor, un script o el diálogo "abrir archivo" de los programas gráficos, a
  través de xdg-desktop-portal-termfilechooser y del script que los paquetes
  instalan para él, `xylem-wrapper.sh`. Enter escribe los archivos marcados,
  o el que está bajo el cursor, una ruta por línea; `--chooser-nul`,
  `--chooser-one` y `--chooser-dir` dan NUL tras cada ruta, un solo archivo,
  una carpeta.
  [Elegir archivos para otro programa](cli.md#elegir-archivos-para-otro-programa),
  [Elegir archivos para un editor, un script o un diálogo](howto-chooser.md)
- `xy ARCHIVO` abre la carpeta del archivo con el cursor sobre él, y la
  entrada del menú ofrece Xylem en el "Abrir con" de una carpeta en un gestor
  de archivos. [Qué abrir](cli.md#qué-abrir)
- En Windows, `explorer-menu.ps1`, en el zip, añade **Open with Xylem** al
  menú del botón derecho del Explorador, para carpetas, unidades y archivos.
  [El menú del Explorador](windows.md#el-menú-del-explorador)
- Tres temas: `tropical` (muchos colores cálidos sobre un verde azulado
  oscuro), `forest` (tonos de verde) y `ocean` (tonos de azul del azul noche
  al azur, ninguno el de XTree). [Configuración](configuration.md)
- En Windows, mantener pulsado Ctrl o Alt muestra el menú CTRL o ALT, en
  Windows Terminal y en la consola clásica, como en kitty y Ghostty.
  [Los menús](menus.md)
- Crear archivo comprimido (F5) sobre un archivo que existe pregunta si
  añadir a él o reemplazarlo. Add escribe un nuevo archivo comprimido con los
  archivos nuevos y las entradas antiguas copiadas tal como están, sin
  descomprimirlas; el archivo antiguo se queda hasta que el nuevo está
  verificado.
  [Añadir a un archivo comprimido](archives.md#añadir-a-un-archivo-comprimido)
- F4 en crear archivo comprimido (F5) mueve los archivos al archivo
  comprimido: una vez releído y verificado, los originales se eliminan (a la
  papelera con la opción activada), salvo los que cambiaron desde que se
  leyeron.
  [Mover archivos a un archivo comprimido](archives.md#mover-archivos-a-un-archivo-comprimido-f4)
- Alt+F5 abre por sus primeros bytes un archivo cuyo nombre no indica un
  archivo comprimido: un `.xlsx`, `.docx`, `.odt`, `.epub`, `.cbz` o `.whl`
  es un ZIP, y un 7z o un TAR sin comprimir renombrado también se abre. Enter
  sigue mostrando una hoja de cálculo como tabla.
  [Abrir un archivo comprimido](archives.md#abrir-un-archivo-comprimido-altf5)
- Dentro de un archivo comprimido (Alt+F5), `E`, `Ctrl+E` y `Alt+E` extraen
  el archivo, los archivos marcados y los archivos marcados con sus rutas,
  como en XTreeGold y ZTreeWin. [Archivos comprimidos](archives.md)

**Más seguro.**

- Las imágenes, los certificados, los ejecutables y todas las tablas (hojas
  de cálculo, SQLite, Parquet) los lee un proceso aparte, como ya ocurría con
  los PDF; en Linux se encierra con Landlock y seccomp antes de leer el
  archivo. Autoview muestra SQLite, Parquet, `.ods` y `.xls` solo donde ese
  proceso está encerrado. [Seguridad](security.md)
- Una base de datos SQLite abierta en el visor solo se lee: sin `ATTACH`, sin
  escritura, sin extensiones. La versión se compila con comprobación de
  desbordamiento, y los lectores pasan por fuzzing dos veces por semana.

**Cambios.**

- `W` (Where), `Ctrl+W`, `P` (Phrase) y `Ctrl+P` desaparecen: seeK (`K`,
  `Ctrl+K`) hace lo que hacían. Una configuración que enlaza `where` o
  `search_box` obtiene seeK. [seeK](sql.md)
- seeK lee los archivos de texto UTF-16, como los que guarda el Bloc de
  notas, en lugar de dejarlos fuera como binarios, y el índice de palabras
  (Alt+N) recibe sus palabras: un índice hecho antes se rehace en el próximo
  Alt+N. El prompt de Ctrl+S dice que desmarca el resto.
  [¿Ctrl+S o seeK?](search.md)
- En un montaje de rclone o un recurso compartido SMB, F3, ir a una ruta,
  `V`, Autoview y Prune ya no detienen las teclas mientras la red responde.
  [Qué cambia allí](cloud.md#qué-cambia-allí)
- Enter en un directorio del árbol que no está registrado lo registra y va a
  sus archivos; antes iba a una ventana que decía `Not logged`.
  [Moverse](tree.md#moverse)
- Una Norton Guide se abre una entrada a la vez, con sus colores, en lugar de
  un documento largo. [Norton Guides](viewer.md#norton-guides)
- En un archivo binario, `H` necesita una pulsación más para volver a la
  vista en la que se abrió el archivo, ya que las secuencias de texto vienen
  después del volcado.
- `E` sobre un archivo binario abre un editor hexadecimal solo después de
  que lo actives: `edit_binary` ahora viene en `false`, porque un editor
  hexadecimal escribe sobre los bytes sin vuelta atrás. La tecla `I` en la
  página 1 de F12 lo recupera, y una configuración ya guardada conserva lo
  que tenía. [Editar](execute.md)
- La opción `pdf_sandbox` ahora es `sandbox`, puesto que encierra todos esos
  procesos; el nombre antiguo se sigue leyendo.
  [Configuración](configuration.md)
- La entrada del menú (`xylem.desktop`) se declara para carpetas, así que
  un escritorio puede ofrecer Xylem para abrir una carpeta, o hacerlo el
  predeterminado; `xdg-mime default` vuelve a poner otro.
- El Treespec (`\` o `/`) se abre vacío, para que lo que escribes no se sume a
  una ruta que no pediste: parte del directorio actual, F2 pone la ruta actual
  en la línea y ↑ las anteriores. Backspace con la línea vacía o justo después
  de una `/` sube una carpeta. [Treespec](treespec.md)
- El Filespec (`F`) también se abre vacío, así que escribir `*.txt` ya no da
  `**.txt`; F2 trae el actual. [Filespec](filespec.md)
- Prompts que estorbaban: New date ofrece la fecha y hora del reloj, que lo
  escrito reemplaza y Backspace borra; Rename pone el cursor antes de la
  extensión; Trash en la pregunta de borrado envía a la papelera al instante;
  Tab completa la carpeta en Copy, Move y Log, y F2 abre el árbol en la
  carpeta escrita; crear archivo comprimido (F5) se abre vacío, con F2 para
  el nombre ofrecido; V en un enlace a una carpeta va a la carpeta.
- Crear archivo comprimido (F5) vuelve a leer el nuevo archivo comprimido
  antes de darle su nombre, y lo conserva solo si cada entrada tiene el
  nombre, el tamaño, el SHA-256 y el destino de enlace que entraron. Un
  archivo que crecía mientras entraba en un TAR dejaba el archivo comprimido
  ilegible; ahora entra exactamente el tamaño de su cabecera, y el mensaje
  dice qué archivos cambiaron mientras se leían. Un FIFO en un ZIP ya no
  espera para siempre.
  [Crear un archivo comprimido](archives.md#crear-un-archivo-comprimido-f5--ctrlf5)
- En Windows, la terminal integrada (Alt+X) y un editor en el marco de Xylem
  no mostraban nada: ConPTY pregunta dónde está el cursor antes de escribir,
  y ahora recibe respuesta. Oops en Windows restaura desde la Papelera (no
  encontraba el archivo cuando el Explorador oculta las extensiones, como
  hace por defecto).
- Un nombre con emoji o con letras chinas, japonesas o coreanas empujaba el
  tamaño, la fecha y los atributos de su línea una columna a la derecha. En
  una tabla (CSV, hojas de cálculo, SQLite, el resultado de una consulta) y
  en la lista de seeK, un nombre así empujaba las barras entre las columnas a
  la derecha.
- En la consola clásica de Windows, cuya fuente no tiene octavos de bloque,
  las barras van por mitades en lugar de mostrar una caja. En un archivo por
  lotes (`.bat`), un `%` que viene de un nombre se escribe `%%`, para que
  `cmd` no lo expanda.
- En Windows, la pregunta de la papelera avisa cuando una ruta tiene 260
  caracteres o más: la Papelera guarda el elemento pero no puede devolverlo,
  y el Explorador no lo dice. [Borrar](delete.md)
- Una carpeta abierta en una ruta de 260 caracteres o más mostraba `\\?\`
  delante.
- En Windows, `A` no cambiaba los atributos de un archivo cuya ruta tiene
  260 caracteres o más, y un archivo así no se borraba cuando era de solo
  lectura.
- Con `sort` definido en la configuración, Xylem empieza con el cursor en el
  primer archivo de ese orden.
- Un EPUB con más de 10.000 archivos dentro se abre; el límite es ahora
  100.000, y pasado ese límite el visor lo dice.
- Al iniciar se eliminan de la caché las carpetas temporales de ejecuciones
  que terminaron sin eliminar la suya (no en Windows).
- Esc no detenía una lectura (`*` en el árbol), aunque el pie dice
  `Esc cancel`, y lo que se escribía en una caja aparecía solo al terminar el
  trabajo. Le pasaba en todo terminal Unix.

Gracias a zoomosis, que pidió el paginador y cinco de estos cambios,
encontró y corrigió su bloqueo en macOS, hizo que el lector de PDF
compilara en FreeBSD y escribió las partes (`40%`) de `g` en el visor.

## 0.11.0

**Novedades.**

- `V` en una imagen PNG, JPEG, GIF, WebP o BMP muestra la imagen. En Kitty y
  Ghostty la dibuja el propio terminal con todos sus píxeles (comprimida para
  Kitty, y para Ghostty desde la 1.4.0); en los demás, en medios bloques. `+`
  y `-` amplían y reducen, las flechas se mueven por la imagen, y un arrastre
  con el ratón muestra esa parte sola. Autoview también muestra imágenes
  (hasta 8 millones de píxeles y 16 MiB), y Espacio recorre las imágenes
  marcadas. **Pictures in the viewer** (F12, `pictures`) en `blocks` nunca
  pregunta al terminal y usa siempre medios bloques.
  [El visor](viewer.md#imágenes)
- Los libros electrónicos muestran sus imágenes, en Kitty y Ghostty: las
  pequeñas de un EPUB o un FictionBook dentro de sus líneas, una fórmula en el
  color del texto, las demás como figuras entre los párrafos. `A` abre la
  imagen de la página, y `]` `[` recorren las imágenes del libro. **Pictures
  inside the lines and between the paragraphs** (F12, `reader_pictures`) las
  desactiva. [Las imágenes de un libro](viewer.md#las-imágenes-de-un-libro)
- Los cómics (`.cbz`, `.cb7`, `.cbt`, sólidos o no, y `.cbr` mediante un
  programa que indiques, como 7-Zip) se leen como se lee un cómic: una página
  cada vez o dos lado a lado, como el cómic impreso abierto, `W` al ancho de
  la pantalla, `]` `[` viñeta por viñeta (halladas por las calles entre
  ellas), una parte elegida con el ratón, una cuadrícula de 2, 4, 6 u 8 partes
  para páginas sin viñetas halladas, y Espacio siguiendo las viñetas una vez
  que las lees. `M` lee un manga de derecha a izquierda, como puede decir su
  `ComicInfo.xml`; `R` recuerda la página, `I` muestra el informe, y Autoview
  muestra la portada. [Cómics](viewer.md#cómics)
- Los PDF se leen en el visor, en Rust (hayro), sin biblioteca en C: las
  páginas como las de un cómic, giradas (`>` `<`), sin márgenes (`X`), de
  noche (`N`), dos lado a lado como pide el PDF; el índice (Tab, `]` `[`), las
  etiquetas de las páginas en `g`, los enlaces a sus páginas seguidos con un
  clic y nunca a una dirección; `/` en todo su texto, el resultado marcado en
  la página, y `T` el texto solo; contraseñas; `R`; un informe (`I`) con lo
  que el PDF podría hacer y Xylem nunca hace (JavaScript, programas, archivos
  dentro, formularios); la primera página en Autoview. Sin los gráficos del
  terminal, un PDF se abre en su texto. [PDF](viewer.md#pdf)
- El PDF lo lee un proceso aparte, con 2 GiB de memoria y 10 segundos por
  página, y en Linux se encierra antes de leer un byte del archivo: Landlock
  le quita todo derecho sobre archivos, y seccomp solo deja pasar las llamadas
  que hace el lector. `pdf_sandbox = false` en el archivo de configuración lo
  desactiva. [PDF](viewer.md#qué-se-lee-y-los-límites)
- En el árbol de un archivo JSON, YAML o TOML, `c` copia el valor del nodo
  bajo el cursor (un objeto o una lista como JSON), como `k` copia su ruta, y
  un texto largo entero. La búsqueda encuentra una fila como la muestra la
  pantalla, como `voted: false`. [JSON, YAML y TOML](viewer.md#json-yaml-y-toml)

- En Arch Linux, el AUR tiene `xylem-bin`, el binario estático del release,
  mantenido por Amir Husayn Panahifar desde la 0.8.0: `yay -S xylem-bin`.
  Gracias a él. [Instalación](start.md)

**Cambios.**

- `H` en el visor va al hex desde cualquier otra vista; en el hex sigue al
  dump, y en el dump vuelve a la vista en que se abrió el archivo. La línea de
  menú nombra las otras vistas del archivo, cada una con su tecla.
  [El visor](viewer.md)
- Espacio en una imagen ya no abre la búsqueda: una imagen no tiene nada que
  buscar. Entre los archivos marcados (Ctrl+V), Espacio y `+` van al archivo
  siguiente y `-` al anterior.

## 0.10.0

**Novedades.**

- `E` edita un archivo en una máquina remota (SSH o `docker://`): Xylem
  descarga una copia, abre tu editor y, cuando se cierra, reescribe el propio
  archivo en el servidor (se conservan propietario, modo, etiqueta SELinux y
  enlaces duros), y luego lo vuelve a leer para comprobarlo. Archivos de hasta
  1 MiB. Si el archivo cambió en el servidor entretanto, pregunta antes de
  sobrescribirlo; si el envío falla, la copia se conserva y `E` ofrece enviarla
  de nuevo. `O` en una máquina remota ahora dice que abrió una copia y que los
  cambios se quedan aquí.
  [Máquinas remotas](remote.md#editar-un-archivo-en-la-máquina-remota),
  [paso a paso](howto-ssh-edit.md)
- `X` en una ventana remota (ssh o `docker://`) ejecuta la línea en esa
  máquina, en la carpeta de la ventana, con `%f`, `%t` y `%d` como rutas de la
  máquina. Al terminar, las ventanas de esa máquina vuelven a leer sus
  carpetas. [Máquinas remotas](remote.md#ejecutar-un-comando-en-la-máquina-remota)
- `J` compara el contenido de dos archivos lado a lado, con lo que cambió
  resaltado dentro de cada línea: los dos archivos marcados, el archivo y el
  del mismo nombre en la otra ventana, o el que escribas (F2 abre un selector).
  `}` y `{` van de una diferencia a la siguiente, y `S`, `Tab`, `O`, `W` y las
  teclas de búsqueda funcionan como en el visor. Los archivos binarios se
  comparan byte a byte. Todo tiene límites: el tamaño que lee el visor, 3
  segundos para el diff, 1 000 000 de líneas por lado. [JFC](jfc.md)
- Los paquetes de Linux (`.deb`, `.rpm` y `.pkg.tar.*` de Arch) se abren en el
  visor como un informe: de qué avisan, sus scripts de instalación, los
  archivos con modo y propietario, y lo que se leyó y lo que no. No se instala,
  no se extrae ni se ejecuta nada. El Escaneo (Alt+V) tiene una categoría
  nueva, Paquetes, para los que traen scripts de instalación o avisos fuertes.
  [El visor](viewer.md#paquetes-de-linux)
- `D` en el visor muestra el archivo como volcado: 64 bytes por línea, cada
  uno como un carácter, tras su desplazamiento. `O` elige la página de códigos
  (CP437, CP850, 1252, 1251, KOI8-R), la búsqueda y `g` van por byte, y `H` y
  `D` conservan la posición al alternar con el hexadecimal. Gracias a
  zoomosis. [El visor](viewer.md)
- Xylem indica cuándo se ejecuta como root (`ROOT`; `ADMIN` en Windows, como
  Administrador) o dentro de una sesión SSH (`SSH machine`): insignias en el
  extremo izquierdo del encabezado, bordes de ventana rojos como root, y la
  insignia de root en las preguntas que modifican archivos de esta máquina.
  [La pantalla](screen.md)
- El Filespec admite expresiones regulares entre barras, mezcladas con globs,
  fechas y tamaños: `/^report-\d{4}/`, `/\.jpe?g$/i`. [Filespec](filespec.md)
- El renombrado por lotes (Ctrl+R) admite expresiones regulares con la marca
  `r`: `s/(\d+)-(\w+)/$2-$1/r`, con grupos `${name}` y `\U`, `\L`, `\u`, `\l`
  para mayúsculas y minúsculas. Sin `r`, `s/from/to/` sigue siendo literal.
  Dos archivos que acabarían con el mismo nombre se nombran en el mensaje.
  [Renombrar](rename.md)
- Ctrl+S busca cada término en UTF-8, UTF-16 y Windows-1252 a la vez (F4:
  text+Unicode, text, hex), y admite `AND`, `OR`, `NOT`, paréntesis, comillas
  y `x'4D5A'`, como el `contains()` de W: `invoice AND NOT draft`.
  [Buscar](search.md)

**Cambios.**

- El Git diff del visor pasó de `D` a Ctrl+D, ya que `D` es ahora el volcado.
  [Git](git.md)
- F4 muestra los menús Ctrl y Alt, como en ZTreeWin, y el pie lo indica; F9
  sigue haciendo lo mismo, hasta tener un comando propio. Gracias a zoomosis,
  que lo señaló. [Los menús](menus.md)

**Correcciones.**

- En macOS, O abre un archivo con `open` cuando no hay `opener` configurado.
  Antes llamaba a `xdg-open`, que macOS no tiene, y no pasaba nada. Gracias a
  zoomosis, que probó Xylem en un Mac. [La ventana de archivos](files.md)
- En macOS y FreeBSD, las estadísticas (`?`) muestran el sistema, el kernel, la
  CPU, el tiempo encendido, la carga y la memoria, leídos con `sysctl`; antes
  mostraban poco más que el número de hilos. [Información](info.md)
- Showall (y Branch) de un árbol con millones de archivos congelaba la pantalla
  durante segundos mientras ordenaba la lista: unos 5 s con 2 000 000 de
  archivos. Ahora tarda mucho menos de un segundo (0,66 s en la misma
  máquina), en cualquier orden, y el orden de los archivos es el mismo que
  antes.
- La biblioteca que lee hojas de cálculo (calamine 0.39) se actualizó por un
  aviso: un `.xls`, `.xlsb` u `.ods` manipulado podía hacer caer Xylem o
  hacerle ocupar memoria sin límite
  ([RUSTSEC-2026-0628](https://rustsec.org/advisories/RUSTSEC-2026-0628)).

## 0.9.0

**Novedades.**

- Las Norton Guides (`.ng`), los archivos de ayuda de DOS y Clipper, se abren
  en el visor como un documento: los menús, y después cada entrada numerada
  (`§12`), con sus enlaces y su véase también apuntando a esos números. Tab
  elige un enlace, Enter o un clic lo sigue, Backspace vuelve atrás. [El
  visor](viewer.md)
- Búsqueda aproximada (`|`): escribe trozos de un nombre (`cfgxy` encuentra
  `config/xylem`) y el cursor va a la mejor carpeta, en el árbol, o al mejor
  archivo de la lista, en la ventana de archivos. Los resultados aparecen a
  medida que escribes, el mejor primero, incluso en un árbol de millones de
  carpetas. Ctrl+T marca el resultado elegido y Alt+T la lista. [Búsqueda
  aproximada](fuzzy.md)
- [Encontrar archivos y carpetas](finding.md): una página que dice qué
  búsqueda responde a qué pregunta.
- Libros electrónicos: EPUB y FictionBook (`.fb2`, `.fb2.zip`) se abren como
  un libro para leer, en una columna con los párrafos de un libro impreso: una
  portada, Space para la página siguiente, `]` `[` para los capítulos, Tab
  para el índice, Enter para las notas llamadas en la página, `g 40%` para una
  parte del libro, y cuánto queda del capítulo y del libro. `I` muestra el
  informe sobre el archivo: lo que el libro dice de sí mismo, y si lleva
  scripts, cosas descargadas de fuera o DRM. [El visor](viewer.md#libros-electrónicos)
- `R` en un libro recuerda dónde te quedaste, y el libro se abre ahí la
  próxima vez. Si lo activas (página 5 de F12), Xylem también guarda el tiempo
  que pasaste leyendo cada libro recordado, tus sesiones y tu velocidad de
  lectura, solo en tu ordenador. [Tiempo de
  lectura](configuration.md#tiempo-de-lectura)
- F1 abre la ayuda en la sección de lo que estás haciendo: en el Batch del
  visor (Ctrl+B), en "Batch en el visor", no al principio de la página. Los
  enlaces a una sección de una página de la ayuda llevan ahora a ella.
- Xylem puede saber que hay una versión nueva. La primera vez que arranca,
  pregunta si puede buscarla una vez al día; con un sí, solo descarga del
  sitio web el número de la última versión, y la línea superior dice cuándo
  hay una más nueva. No se descarga ni se instala nada. [Versiones
  nuevas](configuration.md#versiones-nuevas)
- Vistas (Alt+V): otras formas de mirar la lista. El Escaneo (`S`) señala lo
  que en una carpeta merece una mirada antes de abrirlo: nombres con
  caracteres ocultos o una doble extensión (`fatura.pdf.exe`), archivos
  setuid y lo que cualquiera puede escribir, enlaces que salen de la carpeta
  o no apuntan a nada, y, leídos con los propios lectores y límites del visor,
  ejecutables sin PIE o NX o empaquetados, documentos de Office con macros o
  una plantilla remota, parches que se salen con `..`. Enter en una categoría
  devuelve sus archivos a la lista, para Ctrl+T y lo demás. La Línea de tiempo
  (`T`) muestra los archivos de la lista en un histograma por fecha, por
  horas, días, semanas, meses o años; Enter en una barra, o en un rango, deja
  solo sus archivos, como una condición `W`. La Tabla (`L`), que ordena por cualquier columna con `s`, abre la lista en
  el visor de tablas, un archivo por fila con las columnas de `W`, incluso
  una lista de millones de archivos; `W` allí devuelve su filtro SQL a la
  lista. [Vistas](views.md)

**Cambios.**

- `O` en el visor pasa por dos codificaciones más, Windows-1251 y KOI8-R
  (cirílico), antes de UTF-16.
- La visualización Type (Alt+F) dice `EPUB ebook (ZIP)`, `FB2 ebook` y
  `FB2 ebook (ZIP)`.

**Correcciones.**

- Con Git activado, un repositorio grande en un sistema de archivos lento
  (`/mnt/c` desde WSL, una carpeta compartida en red) congelaba la pantalla
  durante minutos mientras se ejecutaba `git status`. El estado se lee ahora
  en segundo plano, y un repositorio lento se vuelve a leer con menos
  frecuencia. [Git](git.md)
- La biblioteca que Xylem usa para las llamadas al sistema (rustix 1.1.6) se
  actualiza por un aviso sobre los atributos extendidos
  ([RUSTSEC-2026-0486](https://rustsec.org/advisories/RUSTSEC-2026-0486)).

## 0.8.0

**Cambio: algunas teclas Alt.** Alt ya no repite Ctrl. Pasa a ser la otra
versión de un comando.

| Tecla | Hasta 0.7 | Desde 0.8 |
|---|---|---|
| Alt+A | Attributes de los archivos marcados | nada (Ctrl+A) |
| Alt+D | elimina los archivos marcados | Duplicates (Ctrl+D los elimina) |
| Alt+R | renombra los archivos marcados | Release de la rama, como `-` (Ctrl+R los renombra) |
| Alt+T | marca todo | nada (Ctrl+T) |
| Alt+U | desmarca todo | Usage (Ctrl+U desmarca) |
| Alt+W | Usage | nada (Alt+U) |
| Alt+Y | Duplicates | nada (Alt+D) |

Para conservar las teclas antiguas, añádelas a `config.toml`, una a una o todas:

```toml
[keys.any]
"alt+a" = "attributes_tagged"
"alt+d" = "delete_tagged"
"alt+r" = "rename_tagged"
"alt+t" = "tag_all"
"alt+u" = "untag_all"
"alt+w" = "usage"
"alt+y" = "duplicates"
```

**Cambio: el pie de página.** Todo comando pertenece ahora a un menú y el pie
consta de tres líneas, o dos en una pantalla suficientemente ancha para mostrar
cada menú en una sola línea. En pantallas estrechas, las palabras se acortan
antes de omitir ningún comando. Dentro de un archivo comprimido y en una máquina
remota, los menús listan solo lo que funciona en ese entorno.
[Los menús](menus.md)

**Cambio: prompts.** ↑ abre el historial de un prompt en forma de lista; ↓ ya no
recorre las entradas individualmente. `B` en un Branch o Showall regresa a la
lista propia del directorio. La ventana de archivos reducida ocupa una cuarta
parte de la altura de la pantalla.

**Novedades.**

- `W` conserva en la lista los archivos que cumplen una condición SQL; Ctrl+W lo
  hace entre los archivos marcados. `contains('texto')` lee el contenido de los
  archivos y `words('texto')` consulta el índice generado con Alt+N.
  [Una condición SQL](sql.md#una-condición-sql)
- `P` abre una caja de búsqueda que lista los archivos por las palabras escritas.
  [La caja de búsqueda](sql.md)
- Las tablas CSV, TSV, JSON Lines, DBF y SQLite no tienen límite de filas en el
  visor. Las hojas de cálculo mantienen el límite de 50.000 filas.
  [Tablas](tables.md)
- En una tabla, Enter muestra el registro como ficha, y `c` lo copia; `c`
  también copia la estructura mostrada por `i`. [Tablas](tables.md)
- Un texto de más de 16 MiB se lee a través de una ventana, sin límite de
  tamaño. [Archivos grandes](viewer.md#archivos-grandes)
- Visores nuevos: JSON, YAML y TOML como un árbol que se pliega; logs con los
  colores de sus niveles, y seguimiento; parches con un índice de archivos y
  hunks y lo que hay que revisar; notebooks de Jupyter; documentos de Office,
  con sus macros, plantillas remotas y texto oculto; ejecutables (ELF, PE,
  Mach-O) y certificados y claves como informes. [El visor](viewer.md)
- Se compila en macOS (todavía sin probar en un Mac).
- Alt+L convierte el directorio bajo el cursor en la raíz del árbol.
- En Treespec, Ctrl+← quita la última carpeta de la ruta y Ctrl+→ la restablece.
- `clock_seconds` muestra los segundos en el reloj del encabezado.
- El ratón, apagado por defecto (F12, página 2, R): la rueda, los clics y
  dobles clics en el árbol, las listas y las teclas del pie, marcar con el
  botón central, un menú en el botón derecho (también la tecla Menú y
  Shift+F10), y el ratón pasado a los programas de la terminal integrada y del
  editor en el marco.
  [El ratón](mouse.md)
- Este manual: las páginas sobre la pantalla, los menús, los comandos de cada
  menú, el vocabulario y las recetas paso a paso.

## 0.7.0

**Cambio: registro de directorios (Log).** Un directorio solo se lee cuando se
solicita expresamente. Mover el cursor sobre uno que no ha sido registrado
muestra `Not logged`; `+` o → lo registra. Antes, pasar por encima de un
directorio lo leía automáticamente. [La ventana del árbol](tree.md)

**Cambio: prompts.** Log, y Copy y Move sin pantalla dividida, se abren vacíos.
↑ lista los lugares utilizados anteriormente.

**Novedades.**

- Las máquinas remotas dejan de ser de solo lectura: Copy hacia ellas, Move,
  Rename, Makedir, Delete, Prune, Attributes, New date y Duplicates funcionan
  allí. [Máquinas remotas (SSH)](remote.md)
- `docker://container/path` abre un contenedor mediante `docker exec`.
- Los marcadores pueden tener nombres y un marcador en máquina remota conserva
  la dirección que lo abre. F11 en los prompts de Log, Copy y Move inserta un
  marcador en el prompt. [Marcadores](bookmarks.md)
- Las carpetas montadas por rclone y los recursos compartidos de red se leen en
  segundo plano; el árbol se muestra al instante.
  [Almacenamiento en la nube (rclone)](cloud.md)
- La vista de Uso permite marcar, eliminar, podar ramas (Prune) y ver archivos
  desde su propio interior.
- Pantalla de inicio, nombre y versión en el encabezado, nombres de archivos
  coloreados por tipo y bordes redondeados. [Configuración](configuration.md)

## 0.6.1

Actualiza el lector de hojas de cálculo (calamine 0.38) por el aviso de
seguridad RUSTSEC-2026-0436.

## 0.6.0

**Novedades.**

- El visor muestra hojas de cálculo, CSV, JSON Lines, DBF, SQLite y Parquet como
  tablas con filtro SQL. Una base de datos SQLite admite además una consulta
  completa de solo lectura. [El visor](viewer.md)
- Ctrl+B en el visor escribe un archivo a partir de los registros de una tabla o
  las líneas de un texto: JSON, CSV, XML, HTML, una plantilla o una tabla
  SQLite. [Batch](execute.md)
- Duplicates localiza archivos y carpetas idénticos, en discos locales y mediante
  los hashes que reporta rclone. La tecla era Alt+Y; pasa a ser Alt+D a partir
  de la 0.8. [Duplicados](duplicates.md)
- Los archivos Markdown se abren renderizados en el visor. `T` muestra el
  código fuente.
- El visor filtra líneas mediante una expresión regular (`&`).
  [Filtrar líneas](filter.md)
- `*` en una carpeta montada por rclone solicita toda la rama en una única
  petición.
- Explorar un repositorio Git no ejecuta nada definido por el repositorio, salvo
  que su carpeta figure en `git_trusted`. [Git](git.md)

## 0.5.0

**Cambio.** `-` en el árbol libera la rama de la memoria; ← solo la contrae. `E`
abre el editor dentro del marco de Xylem.

**Novedades.**

- Medidas de seguridad ante archivos hostiles: límites de descompresión,
  comprobaciones en rutas extraídas, caracteres de control retenidos antes de
  llegar a la terminal. [Seguridad](security.md)
- El visor ajusta líneas (`W`), las numera (`#`), salta a una línea (`g`),
  muestra archivos `.gz`, `.xz`, `.zst` y `.bz2` descomprimidos y reconoce
  CP437, CP850, Windows-1252 y UTF-16.
- Ayuda en seis idiomas; `L` en la ayuda permite alternar entre ellos.
- Ctrl+S en el árbol lista solo los archivos marcados de todo lo registrado.
- Opción Graph en el menú Git.
- Iconos con Nerd Fonts, desactivados por defecto.
- Paquetes `.deb` y `.rpm`.

## 0.4.0

**Novedades.**

- Vista de Uso: las carpetas y archivos de una rama según el espacio que ocupan.
  La tecla era Alt+W; pasa a ser Alt+U a partir de la 0.8.
  [Uso de disco](usage.md)
- Alt+K Percent muestra la cuota porcentual de cada directorio respecto a su
  directorio padre.
- Máquinas remotas a través de SSH, de solo lectura en esta versión.
  [Máquinas remotas (SSH)](remote.md)
- Google Drive, S3 y otros almacenamientos mediante rclone.
  [Almacenamiento en la nube (rclone)](cloud.md)
- Temas slate, graphite, daylight y vivid.
- `[editors]` en `config.toml` selecciona el editor por el nombre del archivo y `E` rechaza archivos binarios que carecen de editor configurado.
- `xy --man` muestra la página de manual.

## 0.3.0 y anteriores

- 0.3.0: ayuda en F1 y página de manual; archivos comprimidos 7z, tar.xz,
  tar.bz2 y tar.zst; modos de visualización por propietario y tipo (Alt+F);
  visualización simultánea de ambos archivos en conflicto de copia.
- 0.2.0: cambio de nombre del programa de xt a Xylem y del comando a `xy`.
  Eliminación a la papelera y Oops, renombrado por lotes con máscara y
  portapapeles.
- 0.1.0: primera versión, publicada como xt.
