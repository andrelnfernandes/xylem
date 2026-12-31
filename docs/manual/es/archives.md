# Archivos comprimidos

## Abrir un archivo comprimido (Alt+F5)

Alt+F5 en la ventana de archivos abre, como un árbol y en modo de solo lectura:

- `.zip`, además de `.jar`, `.war` y `.apk`;
- `.7z` (no se admiten archivos 7z cifrados);
- `.tar`, sin comprimir o comprimido con gzip (`.tar.gz`, `.tgz`), xz
  (`.tar.xz`, `.txz`), bzip2 (`.tar.bz2`, `.tbz2`) o zstd (`.tar.zst`).

Cuando el nombre no indica ninguno de estos, deciden los primeros 512 bytes:
un archivo que empieza como ZIP se abre como ZIP, sea cual sea su extensión.
Los archivos de Office y OpenDocument (`.xlsx`, `.docx`, `.pptx`, `.odt`,
`.ods`), `.epub`, `.cbz`, `.whl`, `.nupkg`, `.vsix`, `.ipa` y `.kmz` son ZIP:
Alt+F5 muestra el XML y las imágenes que contienen, y Copy los extrae. Un 7z
renombrado y un TAR sin comprimir (`ustar` en el byte 257) se abren igual. Un
TAR comprimido no se adivina (un `.gz` puede contener cualquier cosa), y un
`.exe` autoextraíble se rechaza: su ZIP va después del programa. Enter y View
siguen abriendo un `.xlsx` como tabla y un `.epub` como libro.

La navegación, [Filespec](filespec.md), Branch, Showall, las marcas,
[el visor](viewer.md), [Ctrl+S](search.md) y [Comparar](compare.md) funcionan
dentro de él, y [Copiar](copy-move.md) (también Ctrl+C y Alt+C con rutas)
extrae los archivos. Como en XTreeGold y ZTreeWin, `E` extrae el archivo,
`Ctrl+E` los archivos marcados y `Alt+E` los archivos marcados con sus rutas:
equivalen a C, Ctrl+C y Alt+C, y el menú muestra Extract en lugar de Edit.
Fuera de un archivo comprimido, `E` es Edit. `Esc` en el árbol cierra el
archivo comprimido y vuelve adonde estabas.

Por seguridad, se ignoran las entradas con `..` o con ruta absoluta, y los
enlaces simbólicos dentro de archivos comprimidos nunca se extraen.

Un TAR comprimido no tiene índice, así que abrirlo descomprime todo. Eso ocurre
en segundo plano: el pie muestra hasta dónde llegó, `Esc` cancela y el resto de
Xylem sigue respondiendo; la ventana cambia al terminar. Un archivo comprimido con
más de 1.000.000 de entradas se rechaza.

## Crear un archivo comprimido (F5 / Ctrl+F5)

Crea un `.zip`, `.tar`, `.tar.gz` o `.tgz` (según el nombre que escribas) con el
archivo actual o los archivos marcados; El prompt se abre vacío: F2 pone el nombre
ofrecido (el archivo o la carpeta con `.tar.gz`), y con un nombre escrito F2
[elige la carpeta](picker.md). Las
rutas internas son relativas a la raíz de la lista, igual que con Alt+C: en un
Branch se conservan las subcarpetas. Muestra el progreso y `Esc` cancela; el
archivo se escribe en un archivo temporal y solo recibe su nombre al final. Los
enlaces simbólicos se guardan como enlaces.

Cuando ya existe un archivo con ese nombre, Xylem pregunta si añadir a él o
reemplazarlo (`Add` / `Replace` / `No`; ver
[Añadir a un archivo comprimido](#añadir-a-un-archivo-comprimido)).
Con Replace, el archivo antiguo se queda hasta que el nuevo archivo
comprimido ha sido verificado, y entonces se reemplaza de una vez,
conservando sus permisos. Si el archivo antiguo cambia mientras se escribe el
nuevo, se conserva y el nuevo se descarta. Una carpeta, un enlace simbólico o
un archivo con otros enlaces duros no se reemplaza: el enlace se convertiría
en un archivo normal, y los otros nombres conservarían el contenido antiguo.
La misma comprobación protege un nombre libre: si mientras tanto aparece allí
un archivo, no se sobrescribe.

Antes de que el archivo comprimido reciba su nombre, Xylem lo vuelve a leer
del disco y compara cada entrada con lo que entró: los mismos nombres en el
mismo orden, los mismos tamaños, el mismo SHA-256 del contenido (calculado al
leer cada archivo) y los mismos destinos de enlace. Si algo difiere, el
archivo comprimido se borra y el mensaje dice qué entrada no coincidió. El pie
lo muestra como "Checking the archive"; `Esc` también lo cancela. Con 760 MB
tardó cerca de 1 segundo, frente a unos 20 segundos para escribir un `.zip` o
un `.tar.gz`.

Un archivo que cambia mientras se lee entra tal como se leyó, y el mensaje lo
cuenta ("changed while being read"). En un TAR, cuya cabecera da el tamaño
antes de los datos, entran exactamente esos bytes: un archivo que creció se
corta en el tamaño que tenía, y uno que encogió se rellena con ceros, para que
el archivo comprimido siga siendo legible. Un FIFO u otro archivo especial
queda fuera de un ZIP, con un error, en lugar de esperar a que alguien escriba
en él.

### Añadir a un archivo comprimido

`Add` escribe un nuevo archivo comprimido, junto al antiguo, con los archivos
nuevos primero y después todas las entradas del antiguo, y lo pone en el lugar
del antiguo una vez verificado. En el archivo comprimido antiguo nunca se
escribe: `Esc`, un error o una comprobación que falla lo dejan byte a byte
como estaba. Una entrada antigua con el nombre de un archivo nuevo queda
fuera, y el mensaje la cuenta ("replaced by a new file of the same name"); si
el archivo nuevo no se puede leer, nada la reemplaza y se copia.

- **ZIP**: las entradas antiguas se copian sin descomprimirlas, así que su
  compresión, fechas y permisos se mantienen, y también las entradas que Xylem
  no puede leer (cifradas, o comprimidas con BZip2). El comentario del archivo
  comprimido se mantiene.
- **TAR**: cada entrada antigua se copia como bytes, con sus registros de
  nombre largo, PAX y dispersos. Un `.tar.gz` se descomprime y se vuelve a
  comprimir.
- **La comprobación** compara los archivos nuevos como arriba. Una entrada ZIP
  copiada debe conservar su nombre, tamaño, CRC-32 y tamaño comprimido, y sus
  bytes comprimidos se leen hasta el final. Una entrada TAR copiada debe
  leerse de vuelta con los mismos bytes.

El archivo comprimido antiguo puede venir de cualquier parte, así que Xylem se
niega a añadir cuando:

- su contenido no es lo que dice su nombre (un TAR llamado `.zip`);
- un ZIP tiene dos entradas con el mismo nombre: una de ellas se perdería;
- una entrada TAR es un enlace duro a un nombre que reemplaza un archivo
  nuevo: el enlace apuntaría entonces al contenido nuevo;
- tiene más de 1.000.000 de entradas, o una cabecera TAR tiene un checksum
  erróneo o un nombre largo o registro PAX de más de 1 MiB;
- el disco tiene menos espacio libre que el archivo comprimido antiguo más los
  archivos nuevos.

Las entradas con un nombre que Xylem no lista (`..` o una ruta absoluta) se
copian tal como están, y el mensaje las cuenta. El nuevo archivo comprimido
recibe los permisos del antiguo; su dueño es quien ejecuta Xylem, ya que solo
root puede dar un archivo a otro usuario. Un archivo comprimido abierto en
Alt+F5 no se vuelve a leer después de un Add: sal de él y ábrelo de nuevo.

### Mover archivos a un archivo comprimido (F4)

`F4` en el prompt alterna entre copiar los archivos al archivo comprimido y
moverlos: el prompt pasa a decir `ARCHIVE and DELETE`. La elección no se
guarda, así que cada F5 empieza copiando. Enter pregunta antes, con el número
de archivos y su tamaño.

Los originales se eliminan solo después de que el archivo comprimido ha pasado
la comprobación de arriba y ha recibido su nombre. Entonces se vuelve a mirar
cada archivo, y se elimina solo si aún tiene el tamaño, la fecha de
modificación y el tipo (en Unix, también el inodo) que tenía antes de leerse.
Un archivo que cambió, mientras tanto o después, se queda, y el mensaje lo
cuenta ("kept, changed while archiving"). Un archivo que no se pudo leer no
está en el archivo comprimido, así que tampoco se elimina. Un enlace simbólico
se elimina como enlace; aquello a lo que apunta se queda. Las carpetas que
quedan vacías se quedan; Prune las quita.

Los archivos van a la papelera cuando la opción "eliminar a la papelera" (F12)
está activada, como al eliminar, y Oops los devuelve. Hasta que termina la
comprobación, `Esc` o una comprobación fallida dejan todos los originales en
su sitio y ningún archivo comprimido; una vez empezado el borrado, `Esc` lo
detiene y el archivo comprimido está completo. Nada impide que otro programa
escriba en un archivo entre esa última mirada y su eliminación.
