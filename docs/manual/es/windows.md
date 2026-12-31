# Windows

Xylem también compila para Windows (Windows Terminal o la consola clásica). Allí
pasa las pruebas automatizadas, pero aún no se ha usado en el día a día, así que
cabe esperar detalles por pulir. Qué cambia:

- **Atributos** (`A`) edita R, H, S y A: `RA` deja exactamente
  esos, `+H -A` activa o desactiva algunos. La lista de archivos los muestra
  como `r-sa`.
- Los archivos y directorios **ocultos** son los que tienen el atributo H (un
  nombre que empieza por un punto es un nombre normal).
- **eJecutar** y **Editar** pasan por `cmd`, con los nombres entre comillas
  dobles. Un `%NOMBRE%` dentro de un nombre de archivo sigue siendo expandido
  por `cmd`.
- El editor predeterminado es `notepad`, `O` usa `start` y Ctrl+B sugiere
  `xy-batch.bat` (empezando por `@echo off`).
- Eliminar un archivo de solo lectura lo elimina, igual que hace `rm` en Linux.
- Copiar enlaces simbólicos requiere el Modo para desarrolladores o permisos de
  administrador.
- El modo de visualización de propietario (Alt+F), y `owner` y `group_name` en
  seeK, dan el propietario y el grupo primario del descriptor de seguridad del
  archivo, por el nombre de la cuenta sin el dominio (`Administrators:None`).
  Una cuenta borrada después aparece como su SID, como en el Explorador
  (`S-1-5-21-…-1001`).
- Configuración en `%APPDATA%\xylem\config.toml`, historial en
  `%LOCALAPPDATA%\xylem\`.
- La terminal integrada (Alt+X) ejecuta `cmd` (`%COMSPEC%`). Entrar en ella
  sigue llevando la shell al directorio del árbol, pero el árbol no sigue los
  `cd` de la shell y no existe `$XY_TAGGED`.

Para Alt+Q en PowerShell, véase [salir](quit.md).

## El menú del Explorador

`explorer-menu.ps1`, junto a `xy.exe` en el zip de la versión, añade **Open
with Xylem** al menú del botón derecho del Explorador. En una carpeta, en el
espacio vacío de una carpeta y en una unidad abre esa carpeta como la raíz del
árbol; en un archivo, su carpeta con el cursor sobre el archivo. Solo cambia
tu parte del registro (`HKCU\Software\Classes`), así que no necesita
administrador:

```
powershell -ExecutionPolicy Bypass -File explorer-menu.ps1
```

En Windows 11 la entrada está en **Mostrar más opciones**. `-Uninstall` la
quita, y `-Path` indica un `xy.exe` que está en otro lugar; sin él, el script
usa el que tiene al lado, si no el del `PATH`. Ejecútalo de nuevo después de
mover `xy.exe`.

## Imágenes: Noctty

Windows Terminal y la consola clásica no pasan a Xylem los gráficos del
terminal, así que en ellos las imágenes, los cómics y las páginas de PDF se
dibujan con medios bloques (ver [el visor](viewer.md#imágenes)).
[Noctty](https://noctty.com), un terminal para Windows hecho sobre Ghostty,
los dibuja con todos sus píxeles, como Ghostty en Linux y macOS. No hay nada
que configurar: Xylem pregunta al terminal qué tiene, y la página de
información (`?`) dice, en Pictures, `the terminal's graphics (Ghostty,
compressed)`.

Scoop instala Noctty sin permisos de administrador y lo pone en el `PATH`:

```
scoop bucket add noctty https://github.com/amanthanvi/scoop-noctty
scoop install noctty/noctty
```

Su zip portátil tampoco necesita administrador; su instalador, WinGet y
Chocolatey sí.

Noctty solo dibuja imágenes con OpenGL 4.3. Por Escritorio remoto y en una
máquina virtual sin aceleración 3D pasa a Direct3D, que dibuja el texto pero
no las imágenes: el visor muestra entonces un marco vacío. Ahí, pon
**Imágenes en el visor** (**S** en la página 2 de F12) en `blocks`.
