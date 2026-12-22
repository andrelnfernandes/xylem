# La ventana del árbol

El árbol muestra los directorios que han sido registrados (leídos en memoria).
La ventana de archivos debajo lista los archivos del directorio bajo el cursor.

## Moverse

| Tecla | Qué hace |
|---|---|
| ↑ ↓ PgUp PgDn Home End | mover el cursor |
| → o `+` | registrar el directorio, si aún no lo está, y expandirlo: aparecen sus archivos, y sus subdirectorios se listan sin registrar |
| ← | contraerlo (o ir al directorio padre) |
| `-` | liberar la rama de la memoria: lo leído en ella se descarta, con las marcas, y el directorio queda sin registrar |
| Backspace | ir al directorio padre |
| Space | bajar una línea |
| Shift+letra, 0–9 | siguiente directorio que empieza por ese carácter |
| `\` o `/` | [Treespec](treespec.md): ir a un directorio escribiendo su ruta |
| Enter o Tab | ir a la ventana de archivos, registrando antes el directorio si aún no lo está, como hace → (Tab cambia de ventana en [pantalla dividida](split.md)) |

En el árbol, un `+` en el conector (`├─+`) indica un directorio contraído que
tiene subdirectorios, y un `?` (`├─?`), uno aún sin registrar, del que no se
sabe si tiene subdirectorios.

## Registro de directorios

Un directorio solo se lee cuando lo pides. Llevar el cursor a uno sin registrar
muestra `Not logged` en la ventana de archivos, y →, `+` o Enter lo registra. Al
abrir, y con `L`, la raíz se registra y se expande; sus subdirectorios, no. Ir
a un directorio por su ruta ([Treespec](treespec.md)) también lo registra.

`*` registra y expande toda la rama bajo el cursor; durante una lectura larga,
el progreso se muestra en el pie de página y `Esc` cancela. **F3** (o F2) vuelve
a leer el directorio del disco. Xylem también vigila el directorio actual de
cada ventana y lo vuelve a leer por su cuenta cuando otro programa lo modifica
(como máximo una vez cada medio segundo, tras cualquier operación en curso); los
demás directorios siguen necesitando F3.

`L` ([Log](treespec.md)) abre otro directorio en la ventana.

## Listas de archivos

- `B` (Branch): los archivos de toda la rama, registrándola primero.
- `S` (Showall): los archivos de todo lo que se ha registrado.
- Ctrl+S: Showall solo de los archivos marcados. Los archivos que se desmarcan en él siguen en la lista hasta que
  se vuelve a leer (F3); sin ninguna marca, vuelven todos los archivos.
- `F` ([Filespec](filespec.md)): qué archivos se muestran, por nombre, fecha y tamaño.
- `W` ([una condición SQL](sql.md#una-condición-sql-w)): qué archivos se muestran, por una condición sobre su nombre, tamaño, fecha y lugar; `Ctrl+W` sobre los marcados.
- `P` ([caja de búsqueda](sql.md#la-caja-de-búsqueda-p)): busca archivos registrados por palabras mientras escribes, mostrando fragmentos; `Ctrl+P` sobre los marcados.
- `Alt+N` ([índice](sql.md#palabras-enteras-y-un-índice-words)): indexa las palabras de los archivos registrados de la rama, para que `words()` en W responda al instante.

En Branch y Showall, `\` va al directorio del archivo seleccionado. `B` de nuevo vuelve
a la lista del propio directorio.

## Comandos en el árbol

| Tecla | Qué hace |
|---|---|
| `T` / `U` / `I` | marcar / desmarcar / invertir los archivos del directorio ([marcas](tagging.md)) |
| `M` | crear un subdirectorio |
| `R` | renombrar el directorio |
| `D` o Del | eliminar el directorio, si está vacío ([eliminar](delete.md)) |
| Alt+L | Log aquí: convertir este directorio en la raíz del árbol |
| Alt+G | [Graft](#graft): mover el directorio, con todo su contenido, a otra carpeta |
| Alt+P | Prune: eliminar el directorio con todo su contenido |
| `O` o Ctrl+Z | Oops: restaurar lo enviado a la papelera |
| `N` | cambiar la fecha del directorio ([fechas](attributes.md)) |
| `C` / Alt+C | [Comparar](compare.md) con la otra ventana / toda la rama |
| `A` | Avail: sistemas de archivos montados ([información](info.md)) |
| Alt+I | Info: detalles del directorio |
| Alt+K | tamaños, recuento de archivos o porcentajes junto a cada directorio |
| `Y` | copiar la ruta del directorio al portapapeles |
| `X` | [eJecutar](execute.md) un comando de shell |
| Alt+X | la [terminal integrada](terminal.md) |
| F8 | [pantalla dividida](split.md) |
| F11 / Alt+B | [marcadores](bookmarks.md); Ctrl+B guarda uno |

## Graft

Alt+G mueve el directorio bajo el cursor, con todo su contenido, a otro lugar: la rama se corta de donde está y se injerta donde usted diga. Pide el destino, que F2 elige en un árbol y ↑ recupera de los lugares ya usados, y lo lee como `mv` lee uno:

- una carpeta que existe recibe la rama dentro de ella, con el mismo nombre: `core` injertado en `~/projects/harbour` pasa a ser `~/projects/harbour/core`;
- un nombre que nada tiene todavía, en una carpeta que existe, es el nuevo nombre de la rama: `~/projects/harbour/base` mueve `core` allí y lo renombra `base`.

Una ruta relativa parte de al lado del directorio, así que `..` es un nivel más arriba. Antes de mover nada, Xylem muestra la ruta que tendrá la rama y espera `Y`. Después el cursor queda sobre la rama en su nuevo lugar, cuando ese lugar está en el árbol.

Dentro de un disco, Graft es un solo renombrado: tarda lo mismo para diez archivos que para un millón, y o se mueve toda la rama o no se mueve nada.

Se rechaza cuando el destino está dentro de la propia rama (también a través de un enlace), cuando el nombre ya está en uso allí (nunca se reemplaza nada, y nunca se fusionan dos carpetas), en la raíz del árbol, en una máquina remota y dentro de un archivador. Las marcas de los archivos de la rama se pierden, como al renombrar.

### A otro disco

Un renombrado no llega a otro disco, así que allí Graft copia la rama y después elimina el original. La pregunta lo dice antes de que nada empiece:

```
Another disk: copy 1,204 files (3.1 GiB) to /mnt/data/core and delete the original?
```

Con `Y`, los pasos son estos, y la línea de progreso nombra el que está en curso:

1. La rama se copia a una carpeta oculta junto al destino (`.core.xy-<número>.tmp`), con los permisos y la fecha de cada archivo; los enlaces se copian como enlaces. Esc lo detiene.
2. Con todo copiado, se comprueba cada archivo y se vuelve a leer el original: si algo cambió en él mientras tanto, el Graft se detiene. Entonces la carpeta oculta toma el nombre de la rama.
3. Solo entonces se elimina el original.

Si la copia falla o se detiene (pasos 1 y 2), lo copiado se elimina y la rama queda donde estaba, entera: `Graft stopped, nothing was moved`, y el motivo. A partir del paso 3 la copia está completa en el destino; un error o un Esc allí deja parte del original en su sitio, y el mensaje dice dónde.

Antes de preguntar, Graft rechaza una rama que no podría copiar entera: una con una tubería, un socket o un dispositivo dentro, con otro disco montado dentro, con una carpeta que no se puede leer, mayor que el espacio libre en el destino, o en un montaje en la nube (rclone), donde es mejor mover los archivos con Alt+M.

Una copia no es un renombrado en lo que conserva. El propietario y el grupo de los archivos pasan a ser los suyos, los atributos extendidos y las ACL no se copian, y los archivos que eran enlaces duros entre sí pasan a ser archivos separados. Si Xylem se cierra a la fuerza durante la copia, la carpeta oculta queda en el destino, y el original está entero.

### Graft o Move

[Move](copy-move.md) toma archivos, nunca un directorio: una carpeta va a otro lugar o bien entera, con Graft, o bien archivo por archivo, con un Move de los archivos que contiene.

| | Graft (Alt+G) | Move con rutas (Alt+M) |
|---|---|---|
| Qué se mueve | el propio directorio, con todo su contenido | los archivos marcados; sus carpetas se crean de nuevo en el destino |
| Otro disco | copia toda la rama, la comprueba y después elimina el original | copia cada archivo y lo elimina enseguida |
| Detenido a medias, a otro disco | nada se movió: la copia se deshace | los archivos hechos están en el destino, el resto donde estaba |
| Un nombre en uso en el destino | rechazado: nada se fusiona | pregunta, archivo por archivo, qué hacer |
| Qué queda atrás | nada | las carpetas, ahora vacías |
| Archivos no registrados, carpetas vacías | van también | se quedan: solo se mueven los archivos marcados |

Graft basta siempre que la rama vaya de una pieza a un lugar donde nada tiene su nombre, en el mismo disco o en otro. Move hace falta para fusionar la rama con una carpeta que ya existe, o para llevar solo algunos de sus archivos: márquelos (Ctrl+F7 marca la rama, después de que `*` la haya registrado entera), muévalos con sus rutas (Alt+M), y después quite las carpetas que quedaron vacías con Prune (Alt+P), que también elimina cualquier archivo que no se haya movido: mire antes la rama.

Véase también: [la ventana de archivos](files.md), [las teclas activas](keys.md).
