# La ventana de archivos

La ventana de archivos lista los archivos del directorio bajo el cursor del
árbol, o de toda una rama (`B`) o de todo lo registrado (`S`). **Enter** vuelve
al árbol, y **Esc** también (en el directorio del archivo seleccionado).

## Moverse

| Tecla | Qué hace |
|---|---|
| ↑ ↓ PgUp PgDn Home End | mover el cursor |
| ← → | página arriba y abajo (en los modos de columnas: archivo anterior y siguiente) |
| Backspace | mostrar los archivos del directorio padre |
| Shift+letra, 0–9 | siguiente archivo que empieza por ese carácter |
| Space | bajar una línea |

## Modos de visualización (Alt+F)

Alt+F alterna entre **nombres en varias columnas**,
**nombres y tamaños en columnas**, **detalles** (una columna con tamaño, fecha
y permisos, el modo predeterminado) y **nombres largos** (una columna, solo
nombres completos).

Antes de nombres largos vienen dos modos más:

- **propietario**: tamaño, `usuario:grupo` y permisos (en Windows, el propietario
  y el grupo primario del archivo; no se muestra dentro de archivos
  comprimidos);
- **tipo**: qué es cada archivo, al estilo del comando `file` ("PNG image, 800 x
  600", "ELF 64-bit executable", "python3 script", "Rust, UTF-8 text"...), a
  partir de los primeros bytes de los archivos visibles.

En los modos de columnas, los archivos van de izquierda a derecha, ← → mueven un
archivo y ↑ ↓ una fila; los nombres de más de 20 caracteres se cortan con `…`.
El modo inicial es `file_display` en la [configuración](configuration.md).

## Autoview (F7)

Divide la pantalla entre la lista y el contenido del archivo seleccionado, que
sigue al cursor. Las teclas de la ventana de archivos siguen funcionando (`T`
marca, por ejemplo); Shift+↑ ↓ PgUp PgDn Home End desplazan el contenido; `W`
alterna el ajuste de línea, `#` alterna los números de línea; F7, Esc o Enter
salen. Muestra el primer 1 MiB de cada archivo (`V` muestra hasta 16 MiB).

## Abrir archivos

- `V`: el [visor](viewer.md) (texto o hexadecimal, con búsqueda).
- `E`: el editor ([Editar](execute.md)).
- `O`: el programa predeterminado del sistema (`xdg-open`, `open` en macOS:
  imágenes en el visor de imágenes, PDF en el lector de PDF...), en segundo
  plano. Ctrl+O abre todos los archivos marcados. Dentro de un archivo
  comprimido, la entrada se extrae primero a una carpeta temporal que se
  elimina al salir de Xylem. Se puede configurar otro programa en `opener`.
- `P`: reproducir un archivo de audio o un vídeo dentro del marco de Xylem;
  Alt+P, un vídeo con el terminal entero
  ([Reproducir audio y vídeo](#reproducir-audio-y-vídeo)).
- Alt+F5: abrir un [archivo comprimido](archives.md) como directorio.

## Reproducir audio y vídeo

Xylem no tiene reproductor propio. `P` entrega el archivo a uno, que se
ejecuta dentro del marco de Xylem como un editor: su pantalla en el centro,
sus teclas, y de vuelta a la lista o al visor cuando termina.

- Un archivo de audio (`.mp3`, `.flac`, `.ogg`, `.opus`, `.m4a`, `.wav`, `.wma`,
  `.aac`, `.ape`, `.wv`, `.aiff`, `.mka`) va a `mpv --no-video` cuando mpv
  está instalado. Con mpv, Espacio pausa, ← y → retroceden y avanzan, `9` y
  `0` ajustan el volumen, y `q` vuelve a Xylem.
- Un vídeo (`.mp4`, `.m4v`, `.mkv`, `.webm`, `.mov`, `.avi`, `.wmv`, `.flv`,
  `.mpg`, `.mpeg`, `.ts`, `.ogv`, `.3gp`) va a mpv con `--vo=tct`: la imagen
  dibujada en el marco con medios bloques de colores, dos píxeles por celda,
  suficiente para ver qué es un vídeo. La línea de estado de mpv está apagada
  (`--really-quiet`), porque se escribiría sobre la imagen; la imagen muestra
  el tiempo cuando avanzas, retrocedes o pausas.
- **Alt+P** reproduce un vídeo con el terminal entero: Xylem deja la pantalla
  a mpv y vuelve cuando termina. En un terminal que dibuja imágenes con el
  protocolo de Kitty (Kitty, Ghostty, WezTerm, con `pictures` activado), mpv
  dibuja la imagen real (`--vo=kitty`); en los demás, los medios bloques, más
  grandes. Alt+P siempre usa mpv.
- **Ctrl+P** reproduce los archivos de audio y los vídeos marcados uno tras
  otro, en el orden de la lista, con mpv en el marco: sin imagen cuando todos
  son canciones, en medios bloques cuando uno es un vídeo. `<` y `>` van al
  archivo anterior y al siguiente. Los demás archivos marcados quedan fuera,
  y el mensaje dice cuántos. Ctrl+P siempre usa mpv y toma hasta 256 KB de
  rutas a la vez (30 000 bytes en Windows, cuya línea de comandos es más
  corta).
- `[players]` en el [archivo de configuración](configuration.md) da a otros
  archivos, o a los mismos, otro reproductor para `P`: patrones de nombre y un
  comando, y gana la primera coincidencia, como en `[editors]`. El archivo se
  añade al final.

  ```toml
  [players]
  "*.mid *.midi" = "timidity"
  "*.mp3" = "mpg123 -C"
  ```

- Sin mpv y sin un patrón, `P` lo dice; `O` abre el archivo en el programa del
  sistema.
- Solo se reproducen archivos del disco de esta máquina: dentro de un archivo
  comprimido o por SSH, primero Copy.
- El comando se ejecuta sin shell, y el archivo se pasa por su ruta completa,
  así que un nombre que empieza por `-` no se lee como una opción. mpv recibe
  además `--ytdl=no` y `--load-unsafe-playlists=no` después de las opciones
  del comando, y `--` antes del archivo: una lista de reproducción o un nombre
  que parece una dirección no le hace descargar nada.
- En el visor, un archivo de audio o un vídeo se abre como una página de lo
  que dice de sí mismo: título, artista, álbum, año y duración (de las
  etiquetas de MP3, FLAC, Ogg, Opus y M4A), el tamaño de la imagen y la
  duración de un vídeo (de MP4, M4V y MOV) y el tamaño del archivo. `P` allí
  lo reproduce, Alt+P reproduce un vídeo con el terminal entero, y `H` muestra
  sus bytes. En la vista de los archivos marcados (Ctrl+V), `P` va al archivo
  anterior, como antes.
- El menú del clic derecho de un archivo de audio o de un vídeo tiene **Play**.

## Caracteres de dirección ocultos

Algunos caracteres invisibles cambian la dirección del texto, así que un nombre puede parecer distinto de lo que realmente es (Trojan Source, CVE-2021-42574; por ejemplo, `fatura\u{202E}fdp.sh` puede parecer un PDF inofensivo). Xylem nunca los envía al terminal: en el nombre aparecen marcados en rojo, el pie avisa "Name has hidden bidirectional characters" cuando el cursor está sobre uno, y `O` pide confirmación antes de abrirlo, mostrando el nombre con los caracteres escritos como `\u{XXXX}`.

## El portapapeles

`Y` o Ctrl+Insert copia la ruta del archivo (en el árbol, del directorio) al
portapapeles; Ctrl+Y copia las rutas de los archivos marcados, una por línea;
`y` en el visor copia la ruta del archivo que se está viendo. Funciona por SSH y
tmux (OSC 52) y conserva el portapapeles tras salir de Xylem, en X11 y Wayland.

Alt+Y abre un menú de las formas en que se puede copiar la ruta, cada una con lo que
copiaría; un dígito, o Enter sobre la línea, la copia:

| | Forma | Qué se copia |
|---|---|---|
| 1 | The whole path | lo que copia `Y` |
| 2 | The name | `report.pdf` |
| 3 | The folder | la carpeta en la que está el archivo |
| 4 | From the current folder | la ruta por debajo de la carpeta en la que está la ventana: en un Branch, `2024/report.pdf` |
| 5 | In quotes, for a shell | la ruta como un solo argumento de una línea de comandos: `'/data/it'\''s here.txt'` |
| 6 | As a `file://` address | `file:///data/a%20b.txt`, para un navegador o un documento |

Con archivos marcados, el menú tiene las mismas formas para todos ellos bajo letras
(`A`, `B`...): una ruta por línea, y entre comillas todas en una línea, separadas por
espacios, listas para seguir a un comando.

Las comillas son las simples de un shell de Unix, dentro de las cuales nada significa
nada: un archivo cuyo nombre tiene `$(...)`, un `;` o un salto de línea sigue siendo
un solo argumento y no ejecuta nada al pegarlo. En Windows son comillas dobles. En
una ventana de otra máquina la ruta entre comillas es la de allí, no hay dirección
`file://`, y una forma más copia la ruta en esa máquina sin `user@host:`. Dentro de
un archivador tampoco hay dirección `file://`.

## Comprobar un hash

`H` sobre un archivo lo comprueba contra un hash, para saber que una descarga llegó
entera y es el archivo que hizo quien lo publica. Pide el hash:

- **Péguelo** y pulse Enter. Sirven los dígitos solos, en mayúsculas o minúsculas,
  con una etiqueta delante (`sha256:…`), o la línea entera de un archivo de sumas.
- **Enter sin escribir nada** busca un archivo de sumas junto al archivo: uno del
  archivo solo (`name.sha256`, `name.sha512`, `name.sha1`...), luego uno de la
  carpeta (`SHA256SUMS`, `SHA512SUMS`, `CHECKSUMS`, `checksums.txt`...), y toma de
  él la línea de este archivo.
- **Sin ninguno de los dos**, se muestra el SHA-256 del archivo y se copia al
  portapapeles, para compararlo a ojo o pegarlo en otro lugar.

El tipo de hash sale de su longitud: SHA-256 (64 dígitos), SHA-512 (128), SHA-384,
SHA-224 y SHA-1 (40). La respuesta dice `MATCHES` o `DOES NOT MATCH`, contra qué, y
el hash que tiene el archivo. El archivo se lee en segundo plano: el pie muestra
hasta dónde llegó, y `Esc` lo detiene.

MD5 se rechaza, y una coincidencia por SHA-1 llega con un aviso: un archivo puede
hacerse a propósito para que tenga el MD5, o el SHA-1, de otro, así que distinguen
una descarga dañada de una entera, pero no un archivo falsificado del verdadero. Un
archivo de sumas protege solo tanto como su procedencia: uno descargado del mismo
lugar que el archivo dice que la descarga está entera, no que el lugar fuera
honesto.

Lo que se pega y lo que contiene un archivo de sumas se leen como texto de fuera:
solo se toman como hash dígitos hexadecimales de una longitud conocida, los nombres
de un archivo de sumas solo se comparan con el nombre del archivo (ninguno se abre
ni se sigue), y se leen como mucho 4 MiB de él. `H` funciona en el disco de esta
máquina, no en otra máquina ni dentro de un archivador; allí, `sha256()` en una
[consulta](sql.md) lee los archivos.

## Otros comandos

| Tecla | Qué hace |
|---|---|
| `T` / `U` | marcar / desmarcar el archivo y bajar ([marcas](tagging.md)) |
| `C` / `M` | [copiar / mover](copy-move.md) el archivo |
| `D` o Del | [eliminarlo](delete.md) (Shift+Del: permanentemente) |
| `R` | [renombrarlo](rename.md); Ctrl+R renombra los archivos marcados con una máscara |
| `K` / `Ctrl+K` | [seeK](sql.md): encontrar archivos por palabras o una condición SQL (carpeta y subcarpetas / marcados) |
| `Alt+N` | [indexar](sql.md#un-índice) las palabras de esta rama, o hacer el [catálogo del disco](sql.md#un-catálogo-del-disco), para que seeK responda al instante |
| `A` | [permisos](attributes.md) |
| `N` | [cambiar la fecha](attributes.md) |
| Alt+S | [ordenar](sort.md) |
| Ctrl+S / Ctrl+V | [buscar en los archivos marcados / verlos](search.md) |
| Ctrl+B | [Batch](execute.md): un script con una línea por archivo marcado |
| F5 / Ctrl+F5 | crear un [archivo comprimido](archives.md) con el archivo / los archivos marcados |
| Alt+I | Info: detalles del archivo ([información](info.md)) |

Véase también: [la ventana del árbol](tree.md), [las teclas activas](keys.md).
