# Editar un archivo de configuración en un servidor

Este procedimiento edita `/etc/nginx/nginx.conf` en `root@webserver` desde esta
máquina, en tu propio editor, y comprueba el resultado en el servidor.

## Paso a paso

1. Pulsa `L`, escribe `root@webserver:/etc/nginx` y pulsa Enter. La ventana
   muestra ese directorio del servidor. (Si ssh pide una contraseña, la pregunta
   aparece en el pie.)
2. Coloca el cursor sobre `nginx.conf` y pulsa `E`. El pie dice
   `Downloading nginx.conf from root@webserver...`.
3. Tu editor se abre con una copia del archivo. Edita y guarda, y luego sal del
   editor.
4. Lee el pie: `Saved nginx.conf on root@webserver`. El archivo del servidor se
   reescribió y se volvió a leer, y contiene exactamente lo que guardaste.
5. Prueba la nueva configuración en el servidor: pulsa `X` y escribe
   `nginx -t && systemctl reload nginx`. La línea se ejecuta en el servidor, en
   la carpeta de la ventana, y la recarga solo ocurre si la prueba pasa. (Alt+X
   abre en su lugar una shell allí, para más de una línea; Alt+X de nuevo te
   devuelve a Xylem.)

Xylem nunca recarga ni reinicia nada: solo escribe el archivo.

## Antes de empezar

- El editor tiene que **esperar** a que cierres el archivo. Los editores de
  terminal lo hacen. Para uno gráfico, configura `code --wait`, `subl -w` o
  `gedit -s` en la página 1 de **F12**. Si no espera, el pie dice
  `No changes; nothing sent (if the editor did not wait, set it to wait, e.g. code --wait)`.
- El usuario de la dirección es el que escribe. Usa `root@` (o un usuario que
  pueda escribir el archivo): Xylem nunca usa `sudo`.
- El archivo está limitado a 1 MiB.

## Cuando no hace lo que esperas

- **`Not saved on root@webserver: ... Your copy stays at <copy>`.** La escritura
  falló (un permiso, un disco lleno, una conexión caída) y el archivo del
  servidor no cambió, o puede estar incompleto si el mensaje dice que la
  relectura no coincidió: míralo. Tu edición está en la copia. Corrige la causa
  y pulsa `E` sobre el mismo archivo: Xylem pregunta
  `Send it, or download again?`. Elige **Send it**. Las copias se borran cuando
  Xylem termina, así que salir pregunta antes (`1 edited copy was not sent ...
  Quit anyway?`): responde No y copia el archivo a otro sitio, o envíalo, antes
  de salir.
- **`nginx.conf changed on root@webserver while you edited it. Overwrite it?`**
  Alguien (o un programa) cambió el archivo entretanto. **Do not send** conserva
  tu copia y deja en paz el archivo del servidor; mira el archivo del servidor
  con `V` y combina los cambios a mano. **Overwrite** lo reemplaza con el tuyo.
- **`Too large to edit ...`.** El archivo supera 1 MiB. Cópialo aquí, edítalo y
  cópialo de vuelta.
- **`The editor exited with ...; nothing sent`.** El editor terminó con un error
  (`:cq` de Vim), que Xylem interpreta como "no guardar", en el marco o no.
- **`Sending ...; quit when it is saved`.** Salir espera al envío. Si el
  servidor dejó de responder, sal de nuevo: Xylem pregunta `The send of ... has
  not finished; quitting now may leave it cut on the server. Quit anyway?`, y
  Yes sale, dejando quizá cortado el archivo del servidor: míralo.
- **El archivo es un enlace** (`sites-enabled/x` apuntando a
  `sites-available/x`). Se edita el destino, y el pie dice
  `Editing <path> on root@webserver`.
- **La conexión se cayó mientras editabas.** Xylem vuelve a conectarse antes de
  enviar (Esc cancela, y la copia se conserva).

Véase también: [máquinas remotas](remote.md#editar-un-archivo-en-la-máquina-remota),
[Editar](execute.md), [ejecutar un comando en el servidor](remote.md#ejecutar-un-comando-en-la-máquina-remota),
[copiar archivos por SSH](howto-ssh-copy.md).
