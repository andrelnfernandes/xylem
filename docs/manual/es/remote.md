# Máquinas remotas (SSH)

Xylem puede mostrar los archivos de otra máquina, accesible por SSH, como un
árbol: sola o con esta máquina al lado en [pantalla dividida](split.md).

## Abrir una

Escribe la dirección en `L` ([Log](treespec.md)) o pásala a `xy` en la línea de
comandos:

- `user@host:` — el directorio personal; `user@host:/srv/www` — ese directorio;
- `ssh://[user@]host[:port][/path]` — con un puerto o sin usuario (como en tu
  `~/.ssh/config`).

Xylem ejecuta tu propio `ssh`, así que lo que usas en una terminal funciona
igual: `~/.ssh/config` (alias de hosts, puertos, ProxyJump), claves, el agente y
`known_hosts`. No hace falta instalar nada en la otra máquina: Xylem habla SFTP,
que viene en cualquier servidor SSH (Linux, BSD, macOS, Windows).

Para volver sin escribir de nuevo la dirección, guarda la carpeta como
[marcador](bookmarks.md) (Ctrl+F11) y ponle un nombre.

## Contraseñas y preguntas

Cuando ssh pide algo, la pregunta aparece en el pie de página:

- una **contraseña** o la **frase de paso** de una clave: se escribe oculta;
  Enter la envía, Esc abandona la conexión. Xylem se la pasa a ssh y no guarda
  nada.
- un **host desconocido**: el host y la huella de su clave, para comprobarla
  antes de responder `yes` (ssh la recuerda luego en `known_hosts`, como de
  costumbre).

`Esc` mientras se conecta cancela. Con una clave y el agente, no se pregunta
nada.

![ssh pidiendo la contraseña de deploy@webserver en el pie de Xylem](../../screenshots/remote-password.png)

## Qué funciona

El árbol, la ventana de archivos, [Filespec](filespec.md), Branch, Showall, las
marcas, [el visor](viewer.md), [Ctrl+S y Ctrl+V](search.md), Autoview, Info
(Alt+I), los modos de visualización (propietario muestra los identificadores de
usuario y grupo, que es lo que envía SFTP), [Comparar](compare.md) y Abrir (`O`
descarga una copia y la abre aquí; los cambios en esa copia se quedan aquí).

**Copiar** trae archivos a esta máquina, con sus permisos y fechas (al segundo,
tal como los guarda SFTP), pero nadie más aquí puede escribirlos: el grupo y los
demás pierden la escritura. Un servidor Windows se inventa sus modos
(`-rw----rwx`), así que sus archivos llegan como `644`. Con la pantalla dividida, sugiere la ventana de esta
máquina como destino. Alt+C (con rutas) también funciona, con rutas que empiezan
en la raíz de la ventana remota.

![Pantalla dividida: tres copias de seguridad marcadas en la máquina remota, a la izquierda, a punto de copiarse a una carpeta de esta máquina, a la derecha](../../screenshots/remote.png)

**Renombrar** (un archivo, un directorio o los archivos marcados con una
máscara) y **crear directorios** funcionan en la máquina remota igual que aquí.
Un renombrado nunca reemplaza un archivo sin preguntar; tras un sí, el servidor
lo reemplaza en un solo paso si puede (OpenSSH puede), y si no, Xylem lo dice y
deja ambos.

**Copiar a la máquina remota** también funciona: desde la ventana de esta
máquina; con la pantalla dividida, la ventana remota es el destino sugerido; o
escribe una ruta de la ventana remota, o su dirección (`usuario@host:/srv/www`,
dentro de la carpeta con la que se abrió la ventana). Cada archivo se escribe
en un archivo temporal junto al destino, se comprueba su tamaño, recibe sus
permisos (sin setuid ni setgid) y su fecha, y solo entonces se pone en su
lugar; Esc borra el archivo temporal. Copiar dentro de la máquina remota
funciona igual. Los enlaces simbólicos no se recrean allí, y se informa.

**Mover** funciona en todas las direcciones: de aquí a la máquina remota y de
vuelta (el original se borra solo cuando la copia ya está en su lugar y
comprobada), y dentro de la máquina remota (un renombrado allí). **Eliminar**,
**Prune** y las mismas acciones en Usage también funcionan. En una máquina
remota **no hay papelera**: la pregunta lo dice, y Oops no tiene nada que
restaurar. Nada se borra a través de un enlace simbólico: un enlace se borra
como tal. Prune deja fuera otros discos montados dentro de la rama, que se
distinguen con la extensión `statvfs` de OpenSSH; en un servidor sin ella,
Prune se rechaza.

**Atributos** toma permisos en octal (`644`) o como los toma `chmod` (`u+x`),
como una máquina Unix, incluso desde Windows. El umask de esa máquina no se
conoce, así que allí un cambio tiene que nombrar a alguien (`a+x`, nunca
`+x`); **Nueva fecha** pone la fecha, al segundo. Ninguno pasa por un
enlace simbólico. [Duplicados](duplicates.md) también funciona allí.

**Editar** (`E`) también funciona: consulta [Editar un archivo en la máquina
remota](#editar-un-archivo-en-la-máquina-remota). Y también **eJecutar**:
consulta [Ejecutar un comando en la máquina
remota](#ejecutar-un-comando-en-la-máquina-remota). F3 vuelve a leer un
directorio; no hay actualización automática.

**F8** en una ventana remota abre una ventana en esta máquina (la carpeta donde
se inició Xylem), para tener ambas lado a lado.

## Editar un archivo en la máquina remota

`E` sobre un archivo de una ventana remota lo abre en tu editor y, cuando el
editor se cierra, el archivo del servidor se reescribe con lo que guardaste. El
[paso a paso](howto-ssh-edit.md) lo muestra con el archivo de configuración de
un servidor.

### Qué ocurre

1. Xylem descarga el archivo. El pie dice `Downloading <name> from <dest>...`
   (`<dest>` es `user@host`, o `docker:container` para un contenedor). **Esc**
   detiene la descarga y no queda nada: `Download of <name> cancelled`.
2. El archivo se abre en tu editor, a partir de una copia en esta máquina, igual
   que `E` aquí: [el mismo editor, marco y tema](execute.md). Un archivo binario
   necesita un editor hexadecimal, como aquí.
3. Editas y guardas en el editor, y luego sales de él. (Un editor en el marco,
   `editor_in_frame`, funciona igual. Si la descarga de otro archivo termina
   mientras un editor en el marco está abierto, espera a que ese editor se
   cierre.)
4. Xylem vuelve a leer la copia. Si cambió, el pie dice
   `Sending <name> to <dest>...` y el archivo del servidor se reescribe.
5. Xylem vuelve a leer el archivo del servidor y comprueba que contiene
   exactamente los bytes que envió. Solo entonces el pie dice
   `Saved <name> on <dest>`, la copia se borra y la ventana muestra el nuevo
   tamaño y la nueva fecha. Si el visor (`V`) mostraba ese archivo, muestra el
   texto nuevo.

El editor debe **esperar** a que cierres el archivo. Los editores de terminal
(`vim`, `nano`, `nvim`, `micro`) lo hacen. Los gráficos vuelven enseguida salvo
que se les indique lo contrario: `code --wait`, `subl -w`, `gedit -s`.
Configúralo en la página 1 de **F12** (o en `$VISUAL`). Si el editor no espera,
Xylem encuentra la copia sin cambios y dice `No changes; nothing sent (if the
editor did not wait, set it to wait, e.g. code --wait)`. No se pierde nada: la
copia se borró, así que pulsa `E` de nuevo, ahora con el editor configurado para
esperar.

### Se reescribe el propio archivo

Xylem abre para escritura el archivo existente en el servidor, lo vacía y
escribe el contenido nuevo. Nunca escribe un archivo temporal para renombrarlo
sobre el original, que es lo que hace Copiar. Así, el archivo conserva lo que lo
hace ser ese archivo: propietario, grupo, permisos, etiqueta SELinux y sus
enlaces duros. Por eso `/etc/nginx/nginx.conf`, un archivo que solo root puede
leer, sigue legible por los mismos usuarios después de una edición.

El precio: la escritura no es atómica. Durante un momento el archivo está vacío
o escrito a medias. Un programa que lo lea justo entonces ve eso. Por eso el
envío **no se puede detener con Esc** (detenerlo dejaría el archivo cortado), y
por eso salir de Xylem se rechaza mientras dura: `Sending <name> to <dest>; quit
when it is saved`. Un archivo de hasta 1 MiB se envía en mucho menos de un
segundo. Un envío que no termina (un servidor que dejó de responder) no debe
mantener Xylem abierto, así que salir de nuevo durante el mismo envío pregunta:
`The send of <name> to <dest> has not finished; quitting now may leave it cut on
the server. Quit anyway?` **Yes** sale (Alt+Q a su directorio), y el archivo del
servidor puede quedar cortado; **No** se queda.

### El límite de 1 MiB

Tanto el archivo del servidor como la copia editada están limitados a **1 MiB**
(1 048 576 bytes). Esto es para archivos de configuración, scripts y notas, y
acota el tiempo durante el que un archivo está abierto para reescribirse. Es
fijo: no hay opción para cambiarlo.

- Un archivo mayor en el servidor no se descarga:
  `Too large to edit on the remote machine (over 1 MiB): Copy it here, edit, Copy it back`.
- Una copia que creció por encima de 1 MiB en el editor no se envía:
  `The copy is over 1 MiB; not sent. It stays at <copy>`.

### Enlaces simbólicos y otros archivos

Un enlace simbólico se sigue: se edita el archivo al que apunta, y el pie dice
cuál: `Editing <path> on <dest>`. Otros nombres del mismo archivo (un enlace en
`sites-enabled` a un archivo en `sites-available`) acaban en el mismo lugar. El
enlace en sí no se toca.

Un enlace que no apunta a nada, un directorio y cualquier archivo que no sea un
archivo regular (un dispositivo, un socket) se rechazan:
`Cannot edit on <dest>: <reason>`, donde el motivo puede ser
`not a regular file`.

### Cuando no se envía nada

Xylem no envía nada, y dice por qué, cuando:

- **La copia no cambió**, o no guardaste: `No changes; nothing sent ...`, como
  arriba.
- **La copia se borró** mientras editabas: `The copy was deleted; nothing sent
  to <dest>`.
- **La copia supera 1 MiB**, como arriba.
- **El editor terminó con un error**, como `:cq` de Vim, que significa "no
  guardar", en el marco o no: `The editor exited with <status>; nothing sent.
  Your copy stays at <copy>`.
- **La copia está vacía.** Un archivo vacío puede ser lo que quieres, o un
  error, así que Xylem pregunta: `The copy of <name> is empty. Empty it on
  <dest>?` Responder que no (o Esc) dice `Nothing sent to <dest>. Your copy
  stays at <copy>`.

### Cambió en el servidor mientras editabas

Antes de escribir, Xylem compara lo que tiene el servidor con lo que descargó
(por los bytes, no por la fecha, que un servidor puede no actualizar). Si
difieren, alguien o algo cambió el archivo entretanto, y escribir perdería ese
cambio. La pregunta es `<name> changed on <dest> while you edited it. Overwrite
it?`, con dos opciones:

| Opción | Qué hace |
|---|---|
| Overwrite | escribe tu copia sobre lo que tiene ahora el servidor |
| Do not send | no envía nada: `Not sent. Your copy stays at <copy>` |

Esc equivale a Do not send. No hay diff. Si no sabes qué cambió, elige Do not
send, mira el archivo del servidor (ábrelo con `V`) y decide.

### Cuando el envío falla: la copia conservada

Si el envío no se completa, el pie dice
`Not saved on <dest>: <reason>. Your copy stays at <copy>`, y la copia se
conserva, con lo que editaste. El motivo es lo que dijo el servidor o la
conexión: `Permission denied`, `No such file`, una conexión caída. También
puede ser `the server has other bytes than those sent`, cuando la relectura no
coincide; el archivo del servidor queda entonces en un estado desconocido, así
que míralo antes que nada.

Pulsa `E` de nuevo sobre el mismo archivo. Xylem pregunta
`<name> has a copy not sent to <dest>. Send it, or download again?`:

| Opción | Qué hace |
|---|---|
| Send it | envía la copia de nuevo, sin abrir el editor |
| Download again | borra la copia y descarga el archivo de nuevo |
| Cancel (o Esc) | deja todo como está |

Con "Send it", la comparación se hace contra la **primera** descarga, así que se
detecta un cambio en el servidor desde entonces: la pregunta pasa a ser
`<name> changed on <dest> since you opened it (a send that failed, or someone
else). Overwrite it?`, con las mismas dos opciones. Mientras la copia está
abierta en el editor, `E` dice `<name> is open in the editor`. Mientras otra
descarga o envío está en curso, dice `Wait for the remote edit in progress`.

Las copias conservadas se borran cuando Xylem termina, así que salir avisa
antes: `1 edited copy was not sent to the remote machine and will be lost. Quit
anyway?` (`<n> edited copies were ...` si son varias). **No** se queda; copia la
que necesites desde su ruta, o envíala con `E`, y luego sal. La misma pregunta
sustituye a `Quit?` (también con Alt+Q). Por un envío en curso no se pregunta:
Xylem no saldrá hasta que termine, salvo que salgas dos veces (consulta "Se
reescribe el propio archivo", arriba).

### Una conexión que se cayó

Si la conexión se cayó mientras el editor estaba abierto (un portátil que se
suspendió, una VPN que se reconectó), Xylem abre una nueva a la misma dirección
antes de enviar: `Connecting to <dest> to send <name>... (Esc cancels)`. Si ssh
pide una contraseña, la pregunta aparece como de costumbre. **Esc** cancela la
conexión: el pie dice `Not saved on <dest>: cancelled. Your copy stays at
<copy>`, y `E` sobre el archivo ofrece enviarla.

### Permisos

La escritura la hace el usuario con el que te conectaste, como sería con `ssh`.
Xylem nunca usa `sudo` y nunca lo pide. Como **root** todo funciona. Con otro
usuario, un archivo en el que no puedes escribir se descarga y se edita igual, y
el rechazo aparece en el envío, con la copia conservada:
`Not saved on <dest>: Permission denied. Your copy stays at <copy>`. Para editar
archivos del sistema, conéctate con un usuario que pueda escribirlos
(`root@host:/etc`).

### La copia y los secretos

La copia vive en una carpeta privada de esta ejecución de Xylem (`edit-<n>` en
su directorio de ejecución, modo `0700`), y el archivo de la copia tiene modo
`0600`, así que otros usuarios de esta máquina no pueden leerlo, aunque el
archivo del servidor sea un `.env` o una clave. Se borra en cuanto el envío se
verifica, o cuando no hay nada que enviar, y cualquier copia conservada se borra
cuando Xylem termina. El nombre de la copia es el nombre real del archivo, para
que el editor elija la sintaxis correcta; el servidor nunca decide dónde va la
copia en esta máquina.

### Abrir (`O`) no es Editar

`O` en una máquina remota abre una **copia** en el programa que tu sistema usa
para ese tipo de archivo. No vuelve nada, guardes como guardes: el mensaje lo
dice, `Opened a copy; changes stay here (use E to edit on <dest>)` (`Opened <n>
copies; ...` si son varios archivos). Usa `E` para cambiar el archivo del
servidor.

### Contenedores

`E` en una ventana `docker://` funciona igual, a través del `sftp-server` del
contenedor. Un archivo que está en una carpeta montada de esta máquina (`-v`) se
reescribe allí, y es un archivo de esta máquina.

### Los mensajes

| Mensaje | Qué dice |
|---|---|
| `Downloading <name> from <dest>...` | el archivo se está trayendo; Esc lo detiene |
| `Download of <name> cancelled` | pulsaste Esc; no se conservó nada |
| `Wait for the remote edit in progress` | una descarga o un envío a la vez |
| `<name> is open in the editor` | `E` de nuevo sobre un archivo que se está editando |
| `Editing <path> on <dest>` | el archivo era un enlace: esta es la ruta real |
| `Cannot edit on <dest>: <reason>` | no se pudo traer el archivo o hacer la copia |
| `Too large to edit on the remote machine (over 1 MiB): ...` | el archivo del servidor supera 1 MiB |
| `No changes; nothing sent (...)` | la copia está como se descargó |
| `The copy was deleted; nothing sent to <dest>` | la copia ya no existe |
| `The copy is over 1 MiB; not sent. It stays at <copy>` | la edición creció demasiado |
| `The editor exited with <status>; nothing sent. Your copy stays at <copy>` | el editor terminó con un error |
| `The copy of <name> is empty. Empty it on <dest>?` | se pregunta por una copia vacía |
| `Nothing sent to <dest>. Your copy stays at <copy>` | rechazaste vaciarlo |
| `Connecting to <dest> to send <name>... (Esc cancels)` | la conexión se cayó y se está rehaciendo |
| `Sending <name> to <dest>...` | el archivo se está reescribiendo; sin Esc |
| `Sending <name> to <dest>; quit when it is saved` | Xylem no sale durante un envío |
| `The send of <name> to <dest> has not finished; quitting now may leave it cut on the server. Quit anyway?` | saliste de nuevo durante el mismo envío |
| `Saved <name> on <dest>` | reescrito y releído: es lo que guardaste |
| `Not saved on <dest>: <reason>. Your copy stays at <copy>` | el envío falló; la copia se conserva |
| `<name> changed on <dest> while you edited it. Overwrite it?` | el archivo del servidor no es el descargado |
| `<name> changed on <dest> since you opened it (...). Overwrite it?` | lo mismo, en un reenvío |
| `Not sent. Your copy stays at <copy>` | elegiste Do not send |
| `<name> has a copy not sent to <dest>. Send it, or download again?` | `E` sobre un archivo con una copia conservada |
| `Opened a copy; changes stay here (use E to edit on <dest>)` | `O` en una máquina remota |

## Ejecutar un comando en la máquina remota

**X** en una ventana remota pide una línea, como aquí, y la ejecuta **en la
máquina remota**, en la carpeta de la ventana, como el usuario con el que
entraste (root, si entraste como root). Por ejemplo:

```
nginx -t && systemctl reload nginx
sshd -t
systemctl restart %f        (con el cursor sobre un archivo .service)
chmod 640 %t
```

`%f`, `%t` y `%d` se convierten en las rutas de la máquina, cada una entre
comillas simples, y `%%` en un `%`. La línea se ejecuta con `sh`, no con la
shell de inicio de sesión. Un nombre con un byte NUL hace que se rechace el
comando: "A name with a NUL byte cannot go into a command". Si la carpeta de la
ventana ya no existe, no se ejecuta nada y el código de salida es 1.

Al final Xylem dice "Press Enter to return to Xylem", como con una `X` local.
Una línea que empieza por `@` queda fuera del historial, y el historial funciona
como antes. El código de salida 255 por ssh muestra "Command finished with exit
status: 255 (also ssh's own code: the connection may have failed)". Después, las
ventanas de esa máquina vuelven a leer sus carpetas.

Una línea muy larga (por ejemplo `%t` con muchos cientos de archivos marcados)
puede ser rechazada por el sistema como "Argument list too long"; marca menos
archivos o usa un patrón en el servidor.

En Linux y macOS el comando reutiliza la conexión ya abierta, así que no se
vuelve a pedir la contraseña; en Windows, ssh la pide en la terminal. En una
ventana `docker://` la línea se ejecuta en el contenedor, como el usuario de
`exec` (el de la dirección, si lo hay).

Un servidor Windows se rechaza: "eXecute needs a Unix shell on the remote
machine". Batch, Alt+O y los archivos comprimidos aún no están allí: "Not yet on
a remote machine: archives and Batch come later".

## La terminal en la máquina remota

**Alt+X** en una ventana remota abre una shell en esa máquina (`ssh -t`),
empezando en el directorio de la ventana; en una ventana local, la shell local,
como antes (cada una sigue ejecutándose mientras la otra está en pantalla). En
Linux y macOS la shell remota reutiliza la conexión ya establecida, por lo que
no vuelve a pedir la contraseña; en Windows, ssh la pide en la terminal.

![La shell de la máquina remota bajo su árbol, tras cd logs: el árbol la ha seguido hasta logs](../../screenshots/remote-terminal.png)

El árbol sigue los `cd` de la shell remota cuando la shell informa de su
directorio mediante la secuencia OSC 7. Muchos sistemas ya lo hacen; para bash,
añade esto a `~/.bashrc` **en la máquina remota**:

```bash
PROMPT_COMMAND='printf "\033]7;file://%s%s\007" "$HOSTNAME" "$PWD"'
```

Xylem nunca escribe en una shell remota (no puede saber si hay un programa en
ejecución allí), y Alt+O y `$XY_TAGGED` son solo para terminales locales. Salir
con una terminal remota abierta pregunta antes.

## tmux o screen iniciados al entrar

Algunas personas inician tmux (o screen) automáticamente al entrar por SSH,
desde `~/.bashrc` en la máquina remota, para que si se cae la conexión (un Wi-Fi
inestable, una VPN que se reconecta) no muera lo que se estaba ejecutando: al
volver a entrar se retoma la misma sesión. Por ejemplo:

```bash
if [ -n "$SSH_CONNECTION" ] && [ -z "$TMUX" ]; then
    tmux attach-session -t remote 2>/dev/null || tmux new-session -s remote
fi
```

En ese caso, la terminal remota de Xylem también se abre dentro de tmux. Todo
funciona, salvo que **el árbol no sigue los `cd` de la shell**: tmux se sitúa
entre la shell y Xylem, se queda la secuencia OSC 7 y no la reenvía.

La shell remota de Xylem arranca con `XY_TERMINAL=1` definida, igual que la
local, de modo que el inicio de sesión puede distinguir ambas. Añadir esa
comprobación a la condición mantiene tmux para tu `ssh` habitual y lo omite
cuando conecta Xylem:

```bash
if [ -n "$SSH_CONNECTION" ] && [ -z "$TMUX" ] && [ -z "$XY_TERMINAL" ]; then
    tmux attach-session -t remote 2>/dev/null || tmux new-session -s remote
fi
```

Dentro de Xylem la shell no necesita tmux para sobrevivir: sigue ejecutándose
mientras Xylem está abierto, y si la conexión se cae, la ventana remota cae con
ella de todos modos.

## Contenedores (Docker, Podman)

Un contenedor de esta máquina se abre igual, sin `sshd` dentro:

- `docker://contenedor` — su directorio de trabajo; `docker://contenedor/app` —
  ese directorio; `docker://usuario@contenedor/app` — como ese usuario
  (`docker exec -u`).

Xylem ejecuta `docker exec` y, dentro del contenedor, su propio `sftp-server`,
el mismo programa que usa un servidor SSH. La mayoría de las imágenes no lo
tienen: instálalo en el contenedor (`apk add openssh-sftp-server` en Alpine,
`apt install openssh-sftp-server` en Debian y Ubuntu, `dnf install
openssh-server` en Fedora), o Xylem dirá que falta. La imagen necesita `sh`,
así que las imágenes distroless quedan fuera.

Todo lo anterior funciona ahí como en una máquina remota, y **Alt+X** abre
una shell en el contenedor, en la carpeta de la ventana. Con **Podman**, inicia
Xylem con `XY_DOCKER=podman`. `DOCKER_HOST` y los contextos de docker valen
como siempre.

Xylem solo ejecuta `docker exec`: no inicia, no cambia ni descarga ningún
contenedor. Lo que escribes va al contenedor, salvo en carpetas montadas desde
esta máquina (`-v`): esas son archivos de esta máquina.

Para Google Drive, S3 y otros servicios de almacenamiento en la nube, véase
[Almacenamiento en la nube](cloud.md).
