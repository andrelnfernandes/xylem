# La línea de comandos

```
xy [--cwd-file ARCHIVO] [DÓNDE]
xy --chooser-file ARCHIVO [--chooser-nul] [--chooser-one] [--chooser-dir] [DÓNDE]
xy [-F] [-s] [-tN] --view ARCHIVO... [+LÍNEA | +/TEXTO]
COMANDO | xy [-F] [-s] [-tN] --view - [+LÍNEA | +/TEXTO]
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

En Windows, `explorer-menu.ps1`, en el zip de la versión, añade **Open with
Xylem** al menú del botón derecho del Explorador, para carpetas, unidades y
archivos: véase [Windows](windows.md#el-menú-del-explorador).

## Elegir archivos para otro programa

`xy --chooser-file ARCHIVO` permite que otro programa te pida archivos: un
editor, un script o el diálogo "abrir archivo" de un programa gráfico. Xylem
se abre como de costumbre, con `CHOOSING` en la cabecera, y todo funciona como
siempre: Branch, Showall, Filespec, seeK (`K`) y la búsqueda difusa, así que los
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

**Lo que no es.** No es un paginador escrito para ocupar el lugar de `less`. Es el visor que Xylem ya tenía, alcanzado desde el shell, y lo que añade a un paginador es lo que un paginador no lee: una tabla con su filtro, un PDF, un libro, una imagen, un archivador, los bytes en hexadecimal. Para texto puro `less` sigue siendo la mejor herramienta en tres cosas, medidas con un texto de 188 MB:

- **Muestra mientras lee.** Xylem lee la entrada estándar hasta el final antes de la primera pantalla, así que un comando que escribe poco a poco no muestra nada hasta que termina. `less` muestra la primera línea al instante.
- **Sigue.** La `F` de `less` y `tail -f` siguen mostrando lo que llega. Xylem sigue un archivo del disco que crece, y no una tubería.
- **Usa menos memoria:** unos 3 MiB frente a 16 a 18 MiB.

Para vigilar un registro mientras se escribe, o como paginador de todos los comandos en una máquina pequeña, quédate con `less`. Ver también [Lo que Xylem deja a otros programas](comparison.md#lo-que-xylem-deja-a-otros-programas).

- **Q o Esc** vuelve al shell. El código de salida es 0.
- **Sin marco alrededor del texto.** Las líneas empiezan en la primera columna de la pantalla, así que una selección hecha con el ratón del terminal copia solo el texto, sin `│` a los lados. La cabecera dice lo que dice el marco después de `V` (`TEXT`, `HEX`, `RENDERED`). Una tabla conserva su cuadrícula y una imagen su marco.
- **Varios archivos:** `xy --view a.txt b.txt c.txt` abre el primero, y la cabecera dice `[file 1 of 3]`. **N** va al siguiente y **P** al anterior, como entre los archivos marcados después de Ctrl+V. Una búsqueda que no encuentra nada más en un archivo sigue en los que vienen después (antes, buscando hacia atrás). Todos los nombres se comprueban antes de que cambie la pantalla, y `+120` o `+/texto` es para el primer archivo. Un nombre que empieza por `-`, después del primero, lleva su propio `--view`: `xy --view a.txt --view -b`.
- **`-s`** muestra varias líneas en blanco seguidas como una sola, como hacen `most -s` y `less -s`. Las líneas se cuentan entonces sin las que se quitaron, en los números de línea y en `+120`. **`-t4`** pone una parada de tabulación cada 4 columnas (de 1 a 16; sin `-t`, 8). Las dos van antes de `--view` o después del primer nombre, y son para texto: una tabla, un documento Markdown mostrado renderizado o un libro no cambian. Tampoco se juntan las líneas en blanco de un archivo de más de 16 MiB, ya que se lee a través de una ventana.
- **`-F`** escribe en el terminal un texto que cabe en la pantalla y termina, sin visor y sin tecla que pulsar, como `less -F`: lo que Git quiere de su paginador, para un `git log -1` de una línea. Sin `-F` el visor se abre siempre. Vale para un archivo o la entrada estándar, y para texto puro en UTF-8 de hasta 1 MiB: una tabla, un PDF, una imagen, un texto en otra codificación, varios archivos y un texto más largo que la pantalla (se deja una fila para el indicador del shell, y una línea más ancha que la pantalla cuenta las filas que ocupa) abren el visor como siempre. Lo que se escribe pasó por lo mismo que las líneas del visor: solo los colores llegan al terminal, la negrita y el subrayado como los dos colores del visor, cualquier otra secuencia de escape se quita, y un carácter de control se muestra como `·`. Va antes de `--view` o después del primer nombre, como `-s`.
- **Espacio** es la pantalla siguiente hasta que se busca algo; después de una búsqueda va a la coincidencia siguiente, como después de `V`.
- **`+120`** empieza en la línea 120, y **`+/texto`** en la primera línea con ese texto, sin distinguir mayúsculas de minúsculas; Espacio va entonces a la siguiente. Van antes de `--view` o después del nombre: `xy --view notas.txt +/todo`. Justo después de `--view` son el nombre del archivo.
- **Ctrl+Z** detiene el programa y devuelve el terminal al shell, como en cualquier paginador; `fg` lo trae de vuelta donde estaba. No en Windows. En el gestor de archivos Ctrl+Z es Oops.
- **V y Enter no hacen nada.** En el gestor de archivos cierran el visor porque lo abren desde la lista; aquí ninguna tecla lo abrió.
- **Las teclas del visor** funcionan como después de `V`: moverse y GOTO, la búsqueda, hexadecimal y texto, ajuste de línea y números de línea, la codificación, el filtro de líneas y el de una tabla, las páginas de un libro, de un cómic o de un PDF, las opciones del lector, el diff de Git, la ayuda (F1).
- **E** abre tu editor con el archivo y vuelve al visor con el contenido nuevo.
- **Una tecla que saldría del visor** se rechaza, y el visor dice `Not available with --view`: hoy es el Batch de los registros (Ctrl+B).
- **Lo que sigue a `--view` es el nombre**, tenga el aspecto que tenga: `xy --view -x` muestra el archivo `-x`.
- **Un nombre que no se puede mostrar** se dice antes de que cambie la pantalla, con código de salida 1: `cannot view FILE` y el motivo, o `FILE is a directory`. `--view` no admite ni un directorio, ni la dirección de otra máquina, ni `--cwd-file`: `--view takes files and nothing else`.
- **Un archivo cuya lectura falla después** (en un montaje lento, donde se lee en segundo plano y Esc cancela) termina el programa con el motivo y código de salida 1.

El archivo pasa por los mismos lectores y los mismos procesos aparte que con `V`, con los mismos límites ([Seguridad](security.md)). Todavía no se lee así: un archivo de otra máquina o de dentro de un archivador.

### La entrada estándar

`COMANDO | xy --view -` muestra lo que escribe un comando, como hacen `less` y `most`: `git log | xy --view -`, `journalctl -b | xy --view -`. Un archivo llamado `-` es `./-`.

- **Se lee primero hasta el final**, antes de que cambie la pantalla, así que Ctrl+C todavía detiene un comando que nunca termina. Lo que llega mientras lees no se sigue. Así que no hace lo que hacen `tail -f` o la `F` de `less`: con un comando que sigue escribiendo (`journalctl -f`), nada se muestra hasta que termina.
- **Qué es** lo dicen sus bytes, ya que no hay nombre: texto, una tabla, un PDF, una imagen, el informe de un archivador. Qué tablas, en [Ejemplos en una tubería](#ejemplos-en-una-tubería).
- **Hasta 512 MiB** se guardan, y la cabecera dice `(standard input, cut at 512 MiB)` cuando había más. Se guardan en un archivo del propio Xylem, en su carpeta de caché, legible solo por ti y eliminado cuando el programa termina. Si el programa se mata antes, el archivo queda hasta que Xylem se inicia de nuevo, que elimina lo que dejó una ejecución que ya no existe (no en Windows).
- **E e `y`** se rechazan (`Not available for the standard input`): no hay un archivo tuyo que editar, ni una ruta que copiar.
- **Una página de manual:** `MANPAGER="xy --view -" man ls` la muestra con su negrita y su subrayado, cada uno en un color (consulta [Lo que un programa escribió para un terminal](viewer.md#lo-que-un-programa-escribió-para-un-terminal)).
- **Sin tubería** (`xy --view -` escrito solo) lo dice y termina con código de salida 1.

Las teclas vienen del terminal mientras el texto viene de la tubería. Probado en Linux, macOS y FreeBSD.

### La salida en una tubería o en un archivo

Con la salida en cualquier sitio que no sea un terminal (`xy --view notas.txt | head`, `man ls | xy --view - > ls.txt`, un `PAGER` con `xy --view -` dentro de un script), no hay pantalla donde mostrar el visor, así que los bytes pasan tal como son, como con `most`, `less` y `more`:

- **Los archivos, uno tras otro**, o la entrada estándar, se copian a la salida, y el código de salida es 0. Un lector que se va antes (`| head`) no es un error.
- **Nada del visor se aplica:** `+120`, `-s` y `-t4` se ignoran, un archivo comprimido sale comprimido y un PDF como sus bytes, y la entrada estándar no tiene límite de tamaño.
- **Todos los nombres se comprueban antes:** uno erróneo se dice con código de salida 1 y no se escribe nada.

Con un terminal en la salida y ninguno para las teclas (una tarea de cron con la salida en un terminal), dice `--view needs a terminal for its keys` y termina con código de salida 1.

### Ejemplos en una tubería

Al final de una tubería, con la pantalla como salida, el visor se abre sobre lo que escribió el comando:

```bash
git log --stat | xy --view -            # el historial, con los colores de git si se piden (--color)
git diff | xy --view -                  # la cabecera cuenta los archivos y las líneas cambiadas
journalctl -b | xy --view - +/error     # empieza en la primera línea con "error"; Espacio es la siguiente
ps aux | xy --view - +/ssh
make 2>&1 | xy -s --view -              # varias líneas en blanco seguidas se muestran como una
```

Como paginador de otro programa:

```bash
PAGER="xy -F --view -" git log          # -F: una salida corta se escribe y xy termina
git config --global core.pager "xy -F --view -"
MANPAGER="xy --view -" man ls
```

En medio de una tubería, o con la salida en un archivo, copia los bytes, como `cat`:

```bash
xy --view notas.txt todo.txt | grep -n todo
man ls | xy --view - > ls.txt
```

Una tabla también se abre como tabla por la tubería, reconocida por sus bytes:

```bash
curl -s https://example.org/data.csv | xy --view -
sqlite3 -csv -header app.db 'select * from users' | xy --view -
cat report.xlsx | xy --view -
```

- **SQLite, Parquet, XLSX, XLSB y ODS** se reconocen por su firma, o por el libro nombrado en el ZIP.
- **JSON Lines** cuando cada línea es un objeto entre `{` y `}`.
- **CSV y TSV** cuando cada línea tiene el mismo número de comas, de puntos y coma o de tabuladores, y la primera línea tiene nombres y ningún número. Así `du`, que escribe un tamaño, un tabulador y una ruta, sigue siendo un texto, y también un texto con una línea en blanco, con colores de terminal o con una coma seguida de un espacio.
- **No se reconocen:** XLS y DBF, y un CSV sin línea de nombres. Délos por el nombre del archivo (`xy --view data.xls`).

Solo se miran las primeras 200 líneas, dentro de los primeros 64 KiB.

## Opciones

| Opción | Qué hace |
|---|---|
| `--view ARCHIVO...` | Muestra `ARCHIVO` en el visor y nada más; Q o Esc sale. Con varios, N y P van de uno a otro. `-` es la entrada estándar, sola. Consulta [Un archivo en el visor](#un-archivo-en-el-visor). |
| `+LÍNEA`, `+/TEXTO` | Con `--view`: empieza en esa línea, o en la primera línea con `TEXTO`. |
| `-F` | Con `--view`: un texto que cabe en la pantalla se escribe en el terminal y `xy` termina, sin visor. |
| `-s` | Con `--view`: varias líneas en blanco de un texto se muestran como una. |
| `-tN` | Con `--view`: una parada de tabulación cada `N` columnas de un texto, de 1 a 16. En el visor, `2`, `4` y `8` la cambian y `0` la devuelve. |
| `--cwd-file ARCHIVO` | Al pulsar Alt+Q, escribe el directorio actual en `ARCHIVO`. Una función del shell lo lee y cambia de directorio. [Salir y cambiar el directorio de la shell](quit.md) incluye la función. |
| `--chooser-file ARCHIVO` | Enter escribe los archivos elegidos en `ARCHIVO` y sale, para que otro programa los lea. Consulta [Elegir archivos para otro programa](#elegir-archivos-para-otro-programa). |
| `--chooser-nul`, `--chooser-one`, `--chooser-dir` | Con `--chooser-file`: NUL después de cada ruta; un solo archivo; una carpeta. |
| `--default-config` | Muestra un archivo de configuración con cada opción, su valor predeterminado y un comentario explicativo. |
| `--man` | Muestra la página de manual, en el idioma de la ayuda. Con la salida redirigida, imprime su código fuente roff. Ver [La página de manual](#la-página-de-manual). |
| `--graphics` | Muestra lo que responde el terminal cuando se le pregunta por sus gráficos, y cómo se dibujan las imágenes en él: para informar de un terminal en el que salen mal. Ver [Imágenes](viewer.md#imágenes). |
| `-h`, `--help` | Muestra las opciones y la ruta del archivo de configuración. |
| `-V`, `--version` | Muestra la versión. |

## La página de manual

`xy --man` muestra la página de manual, que es este manual en una sola página.

- **El idioma** es el de la ayuda: la opción `help_language` del [archivo de configuración](configuration.md#el-archivo-de-configuración), `"auto"` (de `LC_ALL`, `LC_MESSAGES` y `LANG`) o un código como `"en"` o `"es"`. Lo que un idioma aún no tiene sale en inglés.
- **En un terminal** pasa por `man -l -`. Donde eso falla, por `groff -man -Tutf8` y el programa de `PAGER`, o `less -R` sin `PAGER`.
- **Con la salida redirigida**, o sin `man` ni `groff` (Windows), imprime el código fuente de la página, en roff.

Los paquetes `.deb` y `.rpm` instalan la página, así que `man xy` la muestra. Desde un binario o desde Cargo:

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
| `PAGER` | El paginador de `xy --man` donde `man` no puede mostrar la página. |
| `LC_ALL`, `LC_MESSAGES`, `LANG` | El idioma de la ayuda y de `xy --man`, con `help_language = "auto"`. |
| `XY_DOCKER` | El programa usado para direcciones `docker://`. `XY_DOCKER=podman` utiliza Podman. |

Dentro de la terminal integrada, Xylem establece `XY_TERMINAL=1` y, en bash,
zsh y fish, `XY_TAGGED` con los archivos marcados. Consulta
[la terminal integrada](terminal.md).

Véase también: [configuración](configuration.md).
