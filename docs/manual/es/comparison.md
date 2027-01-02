# Comparaciones

## Un agradecimiento

Uso alguna variante de XTree desde los años noventa y tengo una licencia
pagada de ZTreeWin desde 2013. Para mí, ZTreeWin sigue siendo el mejor gestor
de archivos en modo texto que existe: rápido, predecible, manejado por
completo con el teclado y construido en torno a una forma de trabajar (leer el
árbol, marcar archivos en ramas enteras, actuar sobre las marcas) que ningún
otro gestor de archivos ha igualado. Kim Henkel mantiene viva la forma de
trabajar de XTree en Windows desde hace décadas, y Xylem no existiría sin ese
trabajo.

Xylem no pretende reemplazar a ZTreeWin. Empezó porque yo quería la misma
forma de trabajar en Linux. Es de código abierto y está hecho primero para
Linux. También compila para Windows, porque Rust lo hace fácil, pero esa no es
una meta mía: en Windows, ZTreeWin vale con creces su licencia:
[ztree.com](https://www.ztree.com/), y el [foro](https://groups.io/g/ZTreeWin)
de sus usuarios.

El visor lee Norton Guides, los archivos de ayuda de DOS y Clipper, gracias a
Dave Pearson, que descifró su formato en los años 90 y los ha mantenido
legibles desde entonces:
[davep.org/norton-guides](https://www.davep.org/norton-guides/).

## Otros gestores de archivos para la terminal

Hay muchos buenos gestores de archivos para la terminal, y la mayoría de
quienes prueban Xylem ya usan uno. Así se diferencian, con la mayor justicia
que puedo. Verificado en la documentación de cada proyecto en noviembre de
2026; estos programas cambian rápido, así que si algo aquí está
desactualizado, abre una issue.

| Programa | Disposición | Conocido por |
|---|---|---|
| ranger | tres columnas (directorio padre, actual, vista previa) | teclas de vi, vistas previas mediante scripts, Python para extenderlo |
| lf | tres columnas, como ranger | un único binario pequeño, rápido, comandos de shell como extensión |
| yazi | tres columnas | velocidad (todo asíncrono), vista previa de imágenes, plugins en Lua con gestor de paquetes, SFTP integrado |
| superfile | varios paneles lado a lado | un aspecto moderno, vista previa de imágenes, temas |
| nnn | una lista | diminuto y rápido, una selección entre directorios, un modo de uso del disco, muchos plugins |
| Midnight Commander (mc) | dos paneles | el clásico: visor y editor propios, SFTP y archivos comprimidos como carpetas, los resultados de Find file en un panel |
| vifm | dos paneles | teclas y comandos de vim, los resultados de `:find` como una lista sobre la que trabajar, una vista de árbol |
| broot | un árbol que cabe en la pantalla | búsqueda aproximada en todo el árbol, tamaños, un área de preparación (staging) para actuar sobre archivos de muchas carpetas |
| far2l | dos paneles | Far Manager para Linux, con sus plugins: SFTP, SMB, NFS, WebDAV y S3 (NetRocks), un editor hexadecimal, scripts en Python |

**Lo que distingue a Xylem.** El árbol se lee en memoria, y una tecla muestra
en una sola lista los archivos de toda una rama, o de todo lo leído (Branch,
Showall), acotados por nombre, fecha y tamaño (Filespec) o por una condición
SQL (seeK, `K`), con los bytes que coinciden y los marcados contados sobre la
marcha. Marca allí lo que quieras y cópialo, muévelo, renómbralo o elimínalo
todo de una vez. Varios de los programas de arriba también pueden reunir en
una lista archivos de muchas carpetas (el panelize de mc, las vistas
personalizadas de vifm, los resultados de búsqueda de yazi, el área de
preparación de broot), o mantener una selección entre carpetas (nnn, yazi); en
Xylem esa lista es la forma de trabajar todo el tiempo, no el resultado de una
búsqueda. Además, ninguno de los demás reúne en un mismo programa:

- tablas con filtro SQL para hojas de cálculo, CSV, SQLite (con `JOIN`) y
  Parquet, con sus registros convertidos en un script, una página o una base
  de datos (Batch). Un plugin de yazi basado en DuckDB muestra una vista previa
  y un resumen de archivos CSV y Parquet, sin filtro, consulta ni exportación;
- informes sobre archivos en los que no confías: las macros, plantillas remotas
  y texto oculto de los documentos de Office, las protecciones y señales de
  empaquetado de los ejecutables, los nombres que revisar en un parche, sin
  ejecutar nada de lo que contienen;
- archivos y carpetas duplicados, incluso en Google Drive sin descargarlos;
- cómics leídos viñeta por viñeta, y PDF leídos en Rust por un proceso que, en
  Linux, el kernel encierra antes de que lea un byte del archivo;
- una terminal integrada cuyo árbol sigue el `cd` del shell;
- los archivos de fuera tratados como hostiles en todas partes, con un límite
  para todo lo que se lee ([Seguridad](security.md)).

**Donde los demás van por delante.** Vista previa de imágenes en más terminales y de más formatos (yazi,
superfile, ranger): Xylem dibuja PNG, JPEG, GIF, WebP y BMP con los gráficos
del terminal solo en Kitty y Ghostty, y con medios bloques en los demás. Un sistema de plugins y los plugins ya escritos para él
(yazi, nnn, ranger, lf, far2l): Xylem no tiene, solo eXecute y Batch. Teclas
de vi desde el principio (ranger, lf, yazi, vifm), donde Xylem tiene sus
propios comandos de una letra. Años de uso por mucha gente, y versiones para
macOS probadas, mientras que Xylem es nuevo y se ha probado solo en dos Mac
(uno Intel, otro Apple silicon).

## Nombres

Xylem es un proyecto independiente, escrito desde cero. No está afiliado,
avalado ni vinculado a Zedtek, Inc. (ZTreeWin), a los propietarios de XTree ni
a los autores de los demás programas mencionados en esta página, y no contiene
código de ninguno de ellos. Sus nombres se mencionan solo para describir lo
que inspiró a Xylem y cómo se compara. XTree, ZTree y ZTreeWin son marcas de
sus respectivos propietarios.
