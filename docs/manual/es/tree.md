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
| Enter o Tab | ir a la ventana de archivos (Tab cambia de ventana en [pantalla dividida](split.md)) |

En el árbol, un `+` en el conector (`├─+`) indica un directorio contraído que
tiene subdirectorios, y un `?` (`├─?`), uno aún sin registrar, del que no se
sabe si tiene subdirectorios.

## Registro de directorios

Un directorio solo se lee cuando lo pides. Llevar el cursor a uno sin registrar
muestra `Not logged` en la ventana de archivos, y → o `+` lo registra. Al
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

Graft es un solo renombrado, así que tarda lo mismo para diez archivos que para un millón, y o se mueve toda la rama o no se mueve nada. Por la misma razón solo funciona dentro de un disco: un destino en otro se rechaza, y no se copia nada. Para llevar una rama a otro disco, marque sus archivos (Ctrl+F7 marca la rama) y muévalos con sus rutas (Alt+M).

También se rechaza cuando el destino está dentro de la propia rama (también a través de un enlace), cuando el nombre ya está en uso allí (nunca se reemplaza nada), en la raíz del árbol, en una máquina remota y dentro de un archivador. Las marcas de los archivos de la rama se pierden, como al renombrar.

Véase también: [la ventana de archivos](files.md), [las teclas activas](keys.md).
