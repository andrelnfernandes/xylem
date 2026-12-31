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
enlaces simbólicos se guardan como enlaces. Un archivo existente no se
sobrescribe.
