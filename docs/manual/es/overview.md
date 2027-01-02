# Qué es Xylem

Xylem es un gestor de archivos para la terminal, manejado con el teclado: un
árbol de directorios arriba, los archivos del
directorio bajo el cursor abajo, estadísticas a la derecha y un menú de comandos
de una letra en el pie de página. El comando es `xy`.

## La pantalla de un vistazo

![La pantalla de Xylem con sus cinco partes enmarcadas y numeradas: 1 encabezado, 2 árbol, 3 archivos, 4 estadísticas, 5 pie de página](../../screenshots/tree-parts.png)

| | Parte | Qué muestra |
|---|---|---|
| 1 | Encabezado | la ruta de la carpeta bajo el cursor, la versión, la fecha y la hora |
| 2 | Árbol | las carpetas, como en el panel lateral de un gestor de archivos gráfico: ↑ ↓ mueven, → abre una carpeta |
| 3 | Archivos | los archivos de la carpeta bajo el cursor; Enter va a ellos |
| 4 | Estadísticas | el espacio en el disco, y cuántos archivos están registrados, mostrados y marcados |
| 5 | Pie de página | las teclas que funcionan ahora: la letra resaltada de cada palabra es su tecla |

No hay que aprender nada de memoria. El pie de página siempre muestra las
teclas que funcionan donde estás, y mantener Ctrl o Alt, o pulsar F4, muestra
las demás. F1 abre la ayuda de lo que está en pantalla, Esc cierra lo que se
abrió, y un comando que borra o sobrescribe pregunta antes.
[La pantalla](screen.md) describe cada parte en detalle.

## Registro de directorios (Log)

Xylem lee un directorio en la memoria cuando lo solicitas y lo mantiene allí.
Esto se denomina registrar (*logging*). `→` registra un directorio, `*` registra
toda la rama bajo el cursor y `-` libera la rama de la memoria.

Dos comandos listan archivos registrados de más de un directorio a la vez: `B`
(Branch) lista los archivos del directorio y de todo lo que está debajo de él, y
`S` (Showall) lista todos los archivos registrados. En estas listas puedes
marcar archivos con `T`, y los comandos con Ctrl actúan sobre los archivos
marcados: Ctrl+C los copia, Ctrl+D los elimina, Ctrl+R los renombra con una
máscara.

Los archivos de un directorio que no ha sido registrado no aparecen en ninguna
lista ni se ven afectados por ningún comando.

## Qué abarcan los comandos

| Para hacer esto | Usa | Tema |
|---|---|---|
| Copiar o mover, con o sin las rutas de origen | `C`, `M`, Ctrl+C, Alt+C | [Copiar y mover](copy-move.md) |
| Eliminar, y restaurar lo enviado a la papelera | `D`, Ctrl+Z | [Eliminar](delete.md) |
| Renombrar un archivo, o varios con una máscara | `R`, Ctrl+R | [Renombrar](rename.md) |
| Mostrar solo ciertos archivos, por nombre, fecha o tamaño | `F` | [Filespec](filespec.md) |
| Comparar dos directorios | `C` en el árbol | [Comparar](compare.md) |
| Ver un archivo como texto, hexadecimal o tabla | `V` | [El visor](viewer.md) |
| Abrir ZIP, 7z y TAR como directorios | Alt+F5 | [Archivos comprimidos](archives.md) |

[Los menús](menus.md) explica cómo se organizan las teclas y
[los comandos](commands.md) lista todos ellos.

[Comparaciones](comparison.md) pone a Xylem al lado de otros gestores de
archivos para la terminal.

## Lo que Xylem deja a otros programas

Algunas cosas Xylem no las hace por sí mismo, a propósito: un programa
dedicado las hace mejor, y Xylem lo integra.

- **Edición hexadecimal:** Xylem no tiene un editor hexadecimal propio: escribir y mantener uno sería mucho
  trabajo para poco uso, y editar bytes a mano es una forma fácil de corromper
  un archivo. En su lugar, E sobre un archivo binario abre `hexedit`, `heh`,
  `bvi` o `dhex` (el que esté instalado, o el que elijas) dentro del marco y
  los colores de Xylem, o uno gráfico como ImHex o GHex. Consulta
  [Editar](execute.md). Es una herramienta para pocos y escribe sobre los bytes sin vuelta atrás: por eso viene desactivado hasta que lo actives en F12, y allí se explica cómo distinguirlo del visor.
- **Editar texto:** tu editor (`$VISUAL`, `$EDITOR` o el definido en F12), y un
  editor distinto por tipo de archivo si quieres (`[editors]`).
- **SSH:** el `ssh` del sistema, así que tus claves, el agente,
  `~/.ssh/config` y los *jump hosts* funcionan como en cualquier otro sitio.
- **Almacenamiento en la nube:** Google Drive, S3 y otros mediante
  `rclone mount`; Xylem reconoce el montaje y se adapta. Consulta
  [almacenamiento en la nube](cloud.md).
- **Git:** el propio programa `git`.
- **Paginar texto puro:** `less`, por lo que hace mejor: muestra la salida de un comando mientras el comando todavía escribe, la sigue como `tail -f` y usa menos memoria. `xy --view` puede parecer la excepción de esta lista, y la diferencia con el editor hexadecimal es el coste: un editor de bytes habría que escribirlo y mantenerlo, mientras que el visor ya estaba ahí y `--view` solo lo alcanza desde el shell, para lo que un paginador no lee (tablas, PDF, libros, imágenes, archivadores). Ver [Un archivo en el visor](cli.md#un-archivo-en-el-visor).
- **Abrir archivos** (O): el programa del escritorio para cada tipo
  (`xdg-open`).
- **Imprimir:** `lp %t` con eJecutar.
- **Otros formatos de archivo comprimido:** tu compresor,
  con eJecutar o en la terminal.

## Archivos en los que no confías

Xylem lee cada archivo como si hubiera sido diseñado para atacarlo. Ver un
archivo no ejecuta nada de su interior, extraer un archivo comprimido no escribe
fuera del destino y cada lector se detiene ante un límite de tamaño.
[Seguridad](security.md) detalla los límites y lo que no está cubierto.
