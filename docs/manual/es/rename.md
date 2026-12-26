# Renombrar y renombrado por lotes

`R` renombra el archivo (en el árbol, el directorio) bajo el cursor: escribe el
nombre nuevo. Un nombre que ya exista se rechaza. El cursor
empieza antes de la extensión, así que escribir cambia el nombre y conserva
el `.txt`; Fin va detrás de ella.

**Tab** en ese prompt pone el nombre escrito hasta ahora en la siguiente
forma: minúsculas, MAYÚSCULAS, Title Case, y vuelta a empezar (`my file.txt`,
`MY FILE.txt`, `My File.txt`). Cambia la parte donde está el cursor: en el
nombre, el nombre, y la extensión queda como está; después del punto, solo la
extensión (`photo.jpg`, `photo.JPG`). La extensión es lo que sigue al último
punto; una carpeta cambia entera. Una forma que dejaría el nombre como está se salta. Un nombre nuevo que solo
se diferencia del antiguo en mayúsculas y minúsculas se acepta en un disco que
no las distingue (macOS, Windows), donde es el propio nombre del archivo.

## Renombrado por lotes (Ctrl+R)

Renombra todos los archivos marcados con una máscara, numerados en el orden de
la lista:

- **Comodines:** `*.jpg` (cambia la extensión), `new_*.*`, `*_old.*`, `???.*`
  (conserva ese número de caracteres). `*.*` deja los nombres como están; `*.`
  quita la extensión.
- **Buscar y reemplazar:** `s/foo/bar/` reemplaza cada `foo` por `bar`;
  `s/foo/bar/i` ignora mayúsculas y minúsculas. Sin la marca `r` el texto es
  literal: `s/./_/` reemplaza los puntos.
- **Expresiones regulares:** la marca `r` hace de la primera parte una
  expresión regular y reemplaza cada coincidencia: `s/(\d+)-(\w+)/$2-$1/r`
  convierte `2026-report.txt` en `report-2026.txt`. En el reemplazo, `$1` o
  `${1}` es un grupo, `$0` la coincidencia entera, `${name}` un grupo con
  nombre (`(?<name>...)`) y `$$` un signo de dólar. `\U` y `\L` pasan lo que
  sigue a mayúsculas o minúsculas hasta `\E`; `\u` y `\l` solo el siguiente
  carácter: `s/^(\w+)/\U$1/r` da `PHOTO.jpg`. `ri` además ignora mayúsculas y
  minúsculas. Las barras separan las partes, así que ninguna de ellas puede
  contener una `/`. Una expresión no válida, o un grupo que no tiene, se
  rechaza antes de renombrar nada, indicando la columna donde falla la
  expresión.
- **Contadores:** `%d`, `%02d`, `%03d`, `%04d`, `<#>`, `<01>`, `<001>`, `<0001>`
  numeran los archivos (1, 01, 001...): `photo_<001>.*` produce
  `photo_001.jpg`, `photo_002.jpg`...
- **Mayúsculas y minúsculas:** `<lower>`, `<upper>`, `<title>` (también en la
  parte del nombre o de la extensión: `*.<lower>`), o **F2** en el prompt para
  alternar minúsculas, MAYÚSCULAS y Tipo Título sobre el resultado.

Si la máscara diera el mismo nombre a dos archivos (o a un archivo el nombre de
otro archivo marcado que conserva el suyo), no se renombra nada, y el mensaje
nombra ambos archivos. Un resultado vacío o que no sea un nombre válido también
se rechaza. Cuando un nombre nuevo pertenece a un archivo que aún está pendiente de renombrarse,
Xylem pregunta antes de sobrescribirlo, como en
[Copiar y mover](copy-move.md).

Véase también: [marcas](tagging.md).
