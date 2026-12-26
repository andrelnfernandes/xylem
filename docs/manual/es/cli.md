# La línea de comandos

```
xy [--cwd-file ARCHIVO] [DÓNDE]
xy --chooser-file ARCHIVO [--chooser-nul] [--chooser-one] [--chooser-dir] [DÓNDE]
xy [-s] [-tN] --view ARCHIVO... [+LÍNEA | +/TEXTO]
COMANDO | xy [-s] [-tN] --view - [+LÍNEA | +/TEXTO]
```

## Qué abrir

| `DÓNDE` | Abre |
|---|---|
| nada | el directorio actual |
| `DIRECTORIO` | ese directorio, como raíz del árbol |
| `ARCHIVO` | su directorio, como raíz, con el cursor sobre el archivo en la ventana de archivos |
| `user@host:` o `user@host:RUTA` | una máquina por SSH, en el directorio personal o en `RUTA` |
| `ssh://[user@]host[:puerto][/RUTA]` | lo mismo, especificando el puerto |
| `docker://[user@]container[/RUTA]` | un contenedor en ejecución, mediante `docker exec` |

Las mismas direcciones funcionan en el comando `L` (Log) dentro de Xylem. Consulta
[máquinas remotas](remote.md).

Un archivo es lo que pasa el "Abrir con" de un gestor de archivos: la entrada
del menú (`xylem.desktop`) ejecuta `xy %f` y ofrece Xylem para carpetas, así
que Thunar, Nautilus, Dolphin y los demás lo muestran en "Abrir con" para una
carpeta, y para un archivo una vez que eliges Xylem como otra aplicación. Un
archivo oculto, que la lista no muestra, deja el cursor en el árbol.

## Elegir archivos para otro programa

`xy --chooser-file ARCHIVO` permite que otro programa te pida archivos: un
editor, un script o el diálogo "abrir archivo" de un programa gráfico. Xylem
se abre como de costumbre, con `CHOOSING` en la cabecera, y todo funciona como
siempre: Branch, Showall, Filespec, `W` y la búsqueda difusa, así que los
archivos pueden venir de muchas carpetas.

| Tecla | Qué hace |
|---|---|
| Enter, en la ventana de archivos | escribe en `ARCHIVO` los archivos marcados de la lista, o el archivo bajo el cursor cuando no hay ninguno marcado, y sale |
| Enter, en el árbol | va a los archivos, como siempre (con `--chooser-dir`, elige la carpeta) |
| Q, o Esc en el árbol | sale sin elegir nada |
| V | muestra el archivo en el visor, ya que Enter ya no lo hace |

| Opción | Qué hace |
|---|---|
| `--chooser-nul` | termina cada ruta con un byte NUL en lugar de un salto de línea |
| `--chooser-one` | un solo archivo: Enter elige el archivo bajo el cursor, marcado o no |
| `--chooser-dir` | una carpeta: Enter en el árbol elige la carpeta bajo el cursor |

- **Lo que se escribe:** una ruta absoluta por línea, cada una terminada en un
  salto de línea, con los bytes de cada nombre tal como están en el disco. Un
  enlace sigue siendo un enlace. `ARCHIVO` se vacía primero, así que nada de
  lo que quedaba antes cuenta, y uno nuevo solo lo puedes leer tú.
- **Un nombre con un salto de línea** se leería como dos rutas, así que se
  rechaza con el motivo y no se escribe nada. Con `--chooser-nul` se puede
  elegir. Un `\r` en un nombre se rechaza del mismo modo.
- **Se rechazan, con el motivo:** los archivos de dentro de un archivador y
  los archivos de una máquina remota, que el programa que los pidió no podría
  abrir.
- **Las preguntas de Q siguen apareciendo:** un envío a una máquina remota en
  curso, copias editadas sin enviar, un programa en ejecución en la terminal
  integrada. `confirm_quit` no vuelve a preguntar: Enter ya lo dijo.
- **Alt+Q** sigue escribiendo el directorio en el `--cwd-file`, y sale sin
  elegir nada.

| Código de salida | Cuándo |
|---|---|
| 0 | las rutas se escribieron |
| 1 | no se eligió nada (Q, Esc, Alt+Q) |
| 2 | no se pudo escribir `ARCHIVO`; el motivo va a la salida de error estándar |

[Elegir archivos para un editor, un script o un diálogo](howto-chooser.md)
tiene ejemplos para Neovim, el shell y el diálogo "abrir archivo" del
escritorio.

## Un archivo en el visor

`xy --view ARCHIVO` muestra un archivo de este disco en [el visor](viewer.md), como hace `V`, y nada más del programa: un paginador para todo lo que el visor lee (texto, tablas, libros, imágenes, PDF, informes).

- **Q o Esc** vuelve al shell. El código de salida es 0.
- **Sin marco alrededor del texto.** Las líneas empiezan en la primera columna de la pantalla, así que una selección hecha con el ratón del terminal copia solo el texto, sin `│` a los lados. La cabecera dice lo que dice el marco después de `V` (`TEXT`, `HEX`, `RENDERED`). Una tabla conserva su cuadrícula y una imagen su marco.
- **Varios archivos:** `xy --view a.txt b.txt c.txt` abre el primero, y la cabecera dice `[file 1 of 3]`. **N** va al siguiente y **P** al anterior, como entre los archivos marcados después de Ctrl+V. Una búsqueda que no encuentra nada más en un archivo sigue en los que vienen después (antes, buscando hacia atrás). Todos los nombres se comprueban antes de que cambie la pantalla, y `+120` o `+/texto` es para el primer archivo. Un nombre que empieza por `-`, después del primero, lleva su propio `--view`: `xy --view a.txt --view -b`.
- **`-s`** muestra varias líneas en blanco seguidas como una sola, como hacen `most -s` y `less -s`. Las líneas se cuentan entonces sin las que se quitaron, en los números de línea y en `+120`. **`-t4`** pone una parada de tabulación cada 4 columnas (de 1 a 16; sin `-t`, 8). Las dos van antes de `--view` o después del primer nombre, y son para texto: una tabla, un documento Markdown mostrado renderizado o un libro no cambian. Tampoco se juntan las líneas en blanco de un archivo de más de 16 MiB, ya que se lee a través de una ventana.
- **Espacio** es la pantalla siguiente hasta que se busca algo; después de una búsqueda va a la coincidencia siguiente, como después de `V`.
- **`+120`** empieza en la línea 120, y **`+/texto`** en la primera línea con ese texto, sin distinguir mayúsculas de minúsculas; Espacio va entonces a la siguiente. Van antes de `--view` o después del nombre: `xy --view notas.txt +/todo`. Justo después de `--view` son el nombre del archivo.
- **Ctrl+Z** detiene el programa y devuelve el terminal al shell, como en cualquier paginador; `fg` lo trae de vuelta donde estaba. No en Windows. En el gestor de archivos Ctrl+Z es Oops.
- **V y Enter no hacen nada.** En el gestor de archivos cierran el visor porque lo abren desde la lista; aquí ninguna tecla lo abrió.
- **Las teclas del visor** funcionan como después de `V`: moverse y GOTO, la búsqueda, hexadecimal y texto, ajuste de línea y números de línea, la codificación, el filtro de líneas y el de una tabla, las páginas de un libro, de un cómic o de un PDF, las opciones del lector, el diff de Git, la ayuda (F1).
- **E** abre tu editor con el archivo y vuelve al visor con el contenido nuevo.
- **Una tecla que saldría del visor** se rechaza, y el visor dice `Not available with --view`: hoy es el Batch de los registros (Ctrl+B).
- **Lo que sigue a `--view` es el nombre**, tenga el aspecto que tenga: `xy --view -x` muestra el archivo `-x`.
- **Un nombre que no se puede mostrar** se dice antes de que cambie la pantalla, con código de salida 1: `cannot view FILE` y el motivo, o `FILE is a directory`. `--view` toma un archivo y no admite ni un directorio ni `--cwd-file`.
- **Un archivo cuya lectura falla después** (en un montaje lento, donde se lee en segundo plano y Esc cancela) termina el programa con el motivo y código de salida 1.

El archivo pasa por los mismos lectores y los mismos procesos aparte que con `V`, con los mismos límites ([Seguridad](security.md)). Todavía no se lee así: un archivo de otra máquina o de dentro de un archivador.

### La entrada estándar

`COMANDO | xy --view -` muestra lo que escribe un comando, como hacen `less` y `most`: `git log | xy --view -`, `journalctl -b | xy --view -`. Un archivo llamado `-` es `./-`.

- **Se lee primero hasta el final**, antes de que cambie la pantalla, así que Ctrl+C todavía detiene un comando que nunca termina. Lo que llega mientras lees no se sigue.
- **Qué es** lo dicen sus bytes, ya que no hay nombre: texto, una tabla, un PDF, una imagen, el informe de un archivador.
- **Hasta 512 MiB** se guardan, y la cabecera dice `(standard input, cut at 512 MiB)` cuando había más. Se guardan en un archivo del propio Xylem, en su carpeta de caché, legible solo por ti y eliminado cuando el programa termina.
- **E e `y`** se rechazan (`Not available for the standard input`): no hay un archivo tuyo que editar, ni una ruta que copiar.
- **Una página de manual:** `MANPAGER="xy --view -" man ls` la muestra con su negrita y su subrayado, cada uno en un color (consulta [Lo que un programa escribió para un terminal](viewer.md#lo-que-un-programa-escribió-para-un-terminal)).
- **Sin tubería** (`xy --view -` escrito solo) lo dice y termina con código de salida 1.

Las teclas vienen del terminal mientras el texto viene de la tubería. Probado solo en Linux.

### La salida en una tubería o en un archivo

Con la salida en cualquier sitio que no sea un terminal (`xy --view notas.txt | head`, `man ls | xy --view - > ls.txt`, un `PAGER` con `xy --view -` dentro de un script), no hay pantalla donde mostrar el visor, así que los bytes pasan tal como son, como con `most`, `less` y `more`:

- **Los archivos, uno tras otro**, o la entrada estándar, se copian a la salida, y el código de salida es 0. Un lector que se va antes (`| head`) no es un error.
- **Nada del visor se aplica:** `+120`, `-s` y `-t4` se ignoran, un archivo comprimido sale comprimido y un PDF como sus bytes, y la entrada estándar no tiene límite de tamaño.
- **Todos los nombres se comprueban antes:** uno erróneo se dice con código de salida 1 y no se escribe nada.

Con un terminal en la salida y ninguno para las teclas (una tarea de cron con la salida en un terminal), dice `--view needs a terminal for its keys` y termina con código de salida 1.

## Opciones

| Opción | Qué hace |
|---|---|
| `--view ARCHIVO...` | Muestra `ARCHIVO` en el visor y nada más; Q o Esc sale. Con varios, N y P van de uno a otro. `-` es la entrada estándar, sola. Consulta [Un archivo en el visor](#un-archivo-en-el-visor). |
| `+LÍNEA`, `+/TEXTO` | Con `--view`: empieza en esa línea, o en la primera línea con `TEXTO`. |
| `-s` | Con `--view`: varias líneas en blanco de un texto se muestran como una. |
| `-tN` | Con `--view`: una parada de tabulación cada `N` columnas de un texto, de 1 a 16. |
| `--cwd-file ARCHIVO` | Al pulsar Alt+Q, escribe el directorio actual en `ARCHIVO`. Una función del shell lo lee y cambia de directorio. [Salir y cambiar el directorio de la shell](quit.md) incluye la función. |
| `--chooser-file ARCHIVO` | Enter escribe los archivos elegidos en `ARCHIVO` y sale, para que otro programa los lea. Consulta [Elegir archivos para otro programa](#elegir-archivos-para-otro-programa). |
| `--chooser-nul`, `--chooser-one`, `--chooser-dir` | Con `--chooser-file`: NUL después de cada ruta; un solo archivo; una carpeta. |
| `--default-config` | Muestra un archivo de configuración con cada opción, su valor predeterminado y un comentario explicativo. |
| `--man` | Muestra la página de manual. Con la salida redirigida, imprime su código fuente roff. |
| `-h`, `--help` | Muestra las opciones y la ruta del archivo de configuración. |
| `-V`, `--version` | Muestra la versión. |

## Instalar la página de manual

Los paquetes `.deb` y `.rpm` la instalan automáticamente. Desde un binario o desde Cargo:

```bash
mkdir -p ~/.local/share/man/man1 && xy --man > ~/.local/share/man/man1/xy.1
```

## Iniciar desde una configuración comentada

```bash
mkdir -p ~/.config/xylem && xy --default-config > ~/.config/xylem/config.toml
```

Esto sobrescribe un `config.toml` existente.

## Variables de entorno

| Variable | Efecto |
|---|---|
| `XDG_CONFIG_HOME` | La configuración se lee desde `$XDG_CONFIG_HOME/xylem/` en lugar de `~/.config/xylem/`. |
| `SHELL` | La shell de la terminal integrada. |
| `VISUAL`, `EDITOR` | El editor para `E`, cuando no se especifica ninguno en la configuración. |
| `XY_DOCKER` | El programa usado para direcciones `docker://`. `XY_DOCKER=podman` utiliza Podman. |

Dentro de la terminal integrada, Xylem establece `XY_TERMINAL=1` y, en bash,
zsh y fish, `XY_TAGGED` con los archivos marcados. Consulta
[la terminal integrada](terminal.md).

Véase también: [configuración](configuration.md).
