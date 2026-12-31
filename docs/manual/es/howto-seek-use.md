# Usar los archivos que encontró seeK

Este procedimiento encuentra los archivos JPG mayores de 1 MB bajo
`~/projects`, los pone en un zip y escribe un archivo CSV con el nombre y el
tamaño de cada uno.

## Paso a paso

1. En el árbol, coloca el cursor sobre `projects` y pulsa `K`.
2. Escribe `ext = 'jpg' AND size > 1000000` y pulsa Enter. La ventana de
   archivos lista los 12 archivos encontrados.
3. Pulsa Ctrl+T. Los 12 archivos quedan marcados.
4. Pulsa Ctrl+F5, escribe `big-photos.zip` y pulsa Enter. El pie dice
   `Archived 12 files into /home/user/projects/big-photos.zip`.
5. Pulsa Ctrl+B, escribe `big-photos.csv` y pulsa Enter. Xylem pide una línea
   que escribir para cada archivo marcado.
6. Escribe `%N;%S` y pulsa Enter. El pie dice `Wrote 12 lines to
   /home/user/projects/big-photos.csv`.

![Los seis pasos: la condición y Enter, Ctrl+T, Ctrl+F5 haciendo big-photos.zip, Ctrl+B nombrando big-photos.csv y la línea %N;%S escribiéndolo](../../screenshots/howto-seek-use.gif)

`big-photos.csv` tiene entonces una línea por archivo, como `DSC_01.jpg;1777400`.
En la línea, `%N` es el nombre y `%S` el tamaño; en minúsculas (`%n`, `%s`)
salen entre comillas para el shell. [Batch](execute.md#batch-ctrlb) lista los
demás: la ruta, la carpeta, el nombre sin extensión.

## Otras cosas que hacer con ellos

La lista de seeK es una lista de archivos como cualquier otra. Con los archivos
marcados:

| Para | Pulsa |
|---|---|
| copiarlos a una carpeta | Ctrl+C |
| copiarlos conservando sus carpetas | Alt+C ([cómo](howto-copy-with-paths.md)) |
| moverlos | Ctrl+M |
| eliminarlos, o enviarlos a la papelera | Ctrl+D |
| renombrarlos con un contador | Ctrl+R ([cómo](howto-rename-mask.md)) |
| usarlos en un comando del shell | Alt+X, y después Alt+O los escribe ([cómo](howto-terminal-tagged.md)) |
| escribir un script con un comando por archivo | Ctrl+B, un nombre terminado en `.sh` y una línea como `convert %f %b.png` |

Esc vuelve a la carpeta, sin la búsqueda; las marcas se conservan.

Véase también: [seeK](sql.md), [marcas](tagging.md),
[elegir archivos con una condición](howto-sql-filter.md).
