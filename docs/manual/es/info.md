# Información

- **Info (Alt+I):** tipo, tamaño, permisos, propietario y grupo, fechas
  (modificación, acceso y cambio), inodo, enlaces y dispositivo del archivo o
  directorio; para un enlace, adónde apunta; para un directorio, también lo que
  hay registrado en él y en su rama.
  En Linux, macOS y los BSD, también los atributos extendidos del archivo, cuando
  tiene alguno: de dónde dice un navegador o `wget` que vino una descarga
  (`user.xdg.origin.url`), la cuarentena de macOS (`com.apple.quarantine`), la
  etiqueta de SELinux, las ACL. Son texto escrito por quien hizo el archivo: un
  valor que no es texto simple se muestra como sus primeros bytes en hexadecimal,
  se listan hasta 64 atributos, y los de un enlace simbólico son los suyos, no los
  del archivo al que apunta. No se muestran en otra máquina ni dentro de un
  archivador.
  Para un archivo de texto, también su recuento, bajo `TEXT`: la codificación, las
  líneas, las palabras, los caracteres y la línea más larga, con su número. Una
  línea termina en un salto de línea (la última cuenta cuando tiene algo), una
  palabra es lo que hay entre espacios en blanco, y un carácter es un punto de
  código, incluidos los finales de línea, como cuenta `wc -m`. El archivo se lee
  entero para ello, así que uno de más de 32 MiB dice `not counted`, y un archivo
  en un montaje donde cada lectura pasa por una red (rclone, SMB, SSHFS, WebDAV)
  no se cuenta.
- **Avail (`A` en el árbol):** los sistemas de archivos montados con total,
  usado, libre y % usado, como `df`.
- **Estadísticas (`?`):** lo que la ventana ha registrado, la lista, los
  archivos marcados y el disco (punto de montaje, libre y usado); debajo, la
  máquina (sistema y kernel, CPU, tiempo activo, carga, memoria y swap, shell,
  terminal), la red (direcciones de cada interfaz, puerta de enlace y DNS) y el
  propio Xylem (versión, PID, memoria, ejecutable y archivo de configuración).
  En macOS y FreeBSD, la máquina se lee con `sysctl` (sin swap en FreeBSD).

## Tamaños de directorios (Alt+K)

Muestra a la derecha de cada directorio en el árbol el tamaño (**S**ize, total
en K), el recuento (**C**ount) de archivos o el porcentaje (**P**ercent);
**N**one lo desactiva. Antes de elegir, **A**ll o **T**agged cuentan todos los
archivos o solo los marcados, y **B**ranch o **D**irectory suman toda la rama o
solo el directorio. Los directorios aún no registrados muestran `?`. Cada
ventana tiene su propio ajuste.

**Percent** muestra qué parte del directorio superior ocupa cada rama, junto con
una barra: el directorio más grande entre sus hermanos llena la barra y los
demás se dibujan en proporción, de modo que el que ocupa el espacio destaca. Su
color indica qué proporción del directorio superior representa: hasta el 10%
(verde, en la mayoría de los temas), hasta el 40% (ámbar) o más (rojo). Siempre
suma ramas completas. Los archivos del directorio superior cuentan en su total,
por lo que las partes de sus subdirectorios pueden sumar menos del 100%. Para
encontrar qué llena un disco, registra primero la rama con `*`: un directorio
aún no registrado cuenta como vacío. Con Google Drive o S3 montados mediante
rclone, así es como se encuentra qué los llena: véase
[Almacenamiento en la nube](cloud.md). Para un disco entero, la
[vista de uso](usage.md) (Alt+U) hace más: archivos y carpetas juntos, el
espacio en el disco y los enlaces duros contados una sola vez.
