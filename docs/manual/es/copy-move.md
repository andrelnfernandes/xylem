# Copiar y mover

`C` copia y `M` mueve el archivo bajo el cursor; Ctrl+C y Ctrl+M los archivos
marcados; Alt+C y Alt+M los archivos marcados recreando sus rutas. El prompt
pide el destino.

## El destino

Un directorio (relativo al directorio bajo el cursor del árbol, absoluto o con
`~`) o, para un solo archivo, un nombre nuevo. Con la pantalla
[dividida](split.md), se sugiere el directorio de la otra ventana. **F2** abre
un árbol para [elegir la carpeta](picker.md); **↑** abre los destinos
anteriores como una [lista](execute.md#historial).

**Tab** completa el nombre de una carpeta a partir de lo escrito (sin
distinguir mayúsculas), y cada Tab siguiente pasa a la carpeta siguiente del
mismo nivel (Shift+Tab, a la anterior); Log hace lo mismo.

Sin la pantalla dividida, el prompt se abre vacío, como en [Log](treespec.md), y
la lista de **↑** tiene los mismos lugares: las carpetas a las que se copió o
movió y las registradas con Log, con el último abajo. Enter con el prompt vacío no hace
nada.

**F11** trae un [marcador](bookmarks.md) al prompt.

Una carpeta de destino que aún no exista se crea después de confirmar.

## Con o sin rutas

Ctrl+C / Ctrl+M ponen todos los archivos marcados directamente en el destino.
Alt+C / Alt+M recrean allí la ruta de cada archivo; dónde empieza esa ruta
depende del modo. Para `/home/me/proj/src/ops/mod.rs`, listado desde `src/ops`
(la raíz de la lista: el directorio actual, la raíz de Branch o la raíz del
árbol en Showall), copiado a `dest`:

| Modo | Resultado | |
|---|---|---|
| Full | `dest/home/me/proj/src/ops/mod.rs` | desde la raíz del disco (predeterminado) |
| Tree | `dest/src/ops/mod.rs` | desde la raíz del árbol de Xylem (aquí `proj`) |
| Current | `dest/ops/mod.rs` | desde la raíz de la lista, incluido su nombre |
| Relative | `dest/mod.rs` | solo lo que está por debajo de la raíz de la lista |

En el prompt, **F6** alterna entre con y sin rutas y **F7** recorre los modos;
ambos se muestran en el propio prompt. El modo inicial es `copy_paths` (página
4 de la [configuración](configuration.md)). Dentro de un archivo comprimido, las
rutas empiezan como máximo en la raíz del archivo comprimido.

## Cuánto falta

Mientras una copia o un movimiento está en curso, el pie muestra la barra, el
porcentaje y los bytes, y tras dos segundos de trabajo la tasa y el tiempo que
falta: `12.0 MiB/s  1:25 left`.

- **El tiempo que falta** cuenta un coste por byte y un coste por archivo, ambos
  tomados de los últimos diez segundos de trabajo: muchos archivos pequeños
  después de uno grande no se prometen para ya, y un enlace más lento se nota en
  segundos.
- **La tasa** aparece solo mientras se copian bytes. Un movimiento dentro de un
  mismo disco renombra los archivos y no copia nada: tiene tiempo y no tiene tasa.
- **La espera de una respuesta** (el archivo ya existe) no se cuenta.
- **En una pantalla estrecha** sale primero la tasa y después el tiempo, de modo
  que el resto de la línea queda como estaba.
- **Un archivo grande en un disco local** empieza rápido, mientras el sistema lo
  guarda en memoria, y va más despacio cuando se escribe: las primeras
  estimaciones son cortas.

## Cuando el archivo ya existe

Xylem pregunta **Yes** / **No** / **All** / **Skip all**, mostrando el
tamaño y la fecha del archivo nuevo y del existente, y si el existente es más
reciente o más antiguo, más grande o más pequeño. `Esc` cancela toda la
operación.

## Seguridad

La copia se hace en un archivo temporal que solo reemplaza al destino al final:
cancelar o un error nunca deja un archivo a medio escribir. Los permisos y la
fecha de modificación se conservan, y los enlaces simbólicos se copian como
enlaces. Mover entre discos distintos copia y luego elimina.

Véase también: [marcas](tagging.md), [archivos comprimidos](archives.md) (Copiar
extrae de ellos).
