# Encontrar archivos: SQL y la caja de búsqueda

El [filespec](filespec.md) elige archivos por nombre, fecha y tamaño. Xylem también los encuentra por una condición escrita en SQL, sobre lo que sabe de cada archivo y sobre su contenido (**W**), y por las palabras que contienen (**P**). Para ir a un archivo o una carpeta por trozos de su nombre, consulta [Búsqueda aproximada](fuzzy.md); para todas las formas de encontrar cosas, [Encontrar archivos y carpetas](finding.md).

## Una condición SQL (W)

**W** toma una condición escrita como el `WHERE` de una consulta SQL, y la lista pasa a mostrar solo los archivos que la cumplen, además del filespec. **Ctrl+W** busca solo en los archivos marcados. Funciona en el directorio, en Branch y en Showall, y únicamente sobre lo que está registrado: un archivo que Xylem no esté mostrando nunca es un resultado.

```sql
ext = 'jpg' AND size > 10000000
ext IN ('md', 'txt') AND age_days < 7
name LIKE 'informe%' AND depth >= 2
```

Cada archivo es una fila con estas columnas:

| Columna | Qué es |
|---|---|
| `name` | el nombre, con su extensión |
| `ext` | la extensión, en minúsculas y sin el punto (`''` cuando no tiene) |
| `path`, `dir` | la ruta completa del archivo y de su carpeta |
| `depth` | cuántas carpetas por debajo de la raíz del árbol está la carpeta del archivo |
| `size`, `disk` | el tamaño en bytes y el espacio que ocupa en disco |
| `modified` | la fecha del último cambio, hora local, como `2026-11-15 09:30:00`: `modified >= '2026-01-01'` |
| `age_days` | días transcurridos desde ese cambio (`age_days < 7`: la última semana) |
| `mode` | los permisos tal como se escriben: `mode = 644` |
| `kind` | `file`, `link` u `other` |
| `tagged` | si el archivo está marcado: `NOT tagged` |
| `git` | el estado de Git en dos letras (`' M'`, `'M '`, `'??'`, `'  '` si está limpio); `NULL` fuera de repositorio o con Git desactivado |
| `type` | qué es el archivo, como en Alt+F (`'PNG image, 800 x 600'`, `'Rust source'`, `'empty'`); se lee solo cuando la condición lo necesita |
| `dup` | número de grupo de duplicados (1, 2...), si Alt+D se ejecutó; `NULL` si no es un duplicado |

Los operadores son los del [filtro de tablas](tables.md#el-filtro-sql): `=`, `<>`, `<`, `<=`, `>`, `>=`, `LIKE`, `ILIKE`, `REGEXP`, `IN`, `IS NULL`, `AND`, `OR`, `NOT` y paréntesis. Los números se escriben enteros (`10000000`, no `10e6`). Un nombre de columna que no existe se rechaza indicando la lista de las disponibles, y una condición que ningún archivo cumple no cambia nada.

El título de la ventana de archivos muestra la condición después del filespec, y el mensaje dice cuántos archivos la cumplieron. **Ctrl+T** los marca todos, y desde ahí se pueden copiar, mover, eliminar o enviar a un [Batch](execute.md). **W** con el prompt vacío vuelve a mostrar la lista completa. La primera vez, **↑** muestra varios ejemplos para modificar.

### Dentro de los archivos: contains()

`contains('texto')` es verdadero para un archivo que contiene ese texto, sin distinguir mayúsculas de minúsculas, tal como lo encuentra la [búsqueda](search.md) de Ctrl+S (`*` dentro del texto representa cualquier cosa en la misma línea):

```sql
ext IN ('md', 'txt') AND contains('factura')
contains('TODO') AND NOT contains('DONE')
```

`contains` siempre lee los archivos cuando se ejecuta la condición, lo cual lleva tiempo: un índice guarda palabras, no fragmentos de ellas (para el índice, véase `words` abajo). Antes de leer, Xylem pregunta cuántos archivos y bytes va a leer: `No index: read the contents of 1,234 files (2.3 GB)?` (en máquina remota añade que se descargarán por SSH). Solo se leen los archivos cuya respuesta depende de su contenido: con `ext = 'md' AND contains('x')`, solo los archivos `.md`. El pie de pantalla muestra el progreso y **Esc** lo detiene: la lista muestra entonces lo encontrado hasta ese momento, y el mensaje avisa de que se detuvo.

Algunos archivos quedan fuera de la lectura, y el mensaje final cuenta cuántos fueron de cada tipo: binarios (un byte cero en los primeros 8 KiB), enlaces simbólicos (no se siguen), archivos de más de 256 MiB e ilegibles. Un archivo excluido nunca es resultado, ni siquiera de `NOT contains(...)`.

En montajes en la nube, `contains` se rechaza: habría que descargar cada archivo. La lista guarda lo encontrado al momento de leer: un archivo modificado o añadido más tarde solo vuelve a aparecer ejecutando **W** otra vez.

`contains` va solo, como una condición propia unida mediante `AND`, `OR` y `NOT` (`contains('a') = 1` se rechaza), y toma un texto entre comillas.

### Palabras enteras y un índice: words()

`words('factura marzo')` es verdadero para un archivo que contiene todas esas palabras, en cualquier orden y lugar. Una palabra es una secuencia de letras y dígitos, comparada sin mayúsculas ni acentos: `words('accion')` encuentra `Acción`. A diferencia de `contains`, no busca fragmentos de palabra: `words('factura')` no encuentra `facturas`. Un `*` inmediatamente después de una palabra coincide con cualquier palabra que empiece por ella: `words('factura*')` encuentra `factura` y `facturas`, y `words('andre*')` encuentra `André` y `Andrea`.

```sql
words('factura 2024') AND ext IN ('txt', 'md', 'csv')
words('fatur* 2024')
```

`words` puede responderse mediante un **índice** de la rama, y entonces no se lee ningún archivo. **Alt+N** en el árbol (o en la ventana de archivos, para la carpeta del archivo) indexa los archivos registrados de la rama tras pedir confirmación: los lee una vez en segundo plano, pudiendo detenerse con **Esc** conservando lo realizado. Ejecutarlo de nuevo lee únicamente los archivos que cambiaron y elimina los que desaparecieron. En una rama que ya tiene índice, Alt+N ofrece indexarla de nuevo o eliminar el índice.

|  | Sin índice | Con índice |
|---|---|---|
| Respuesta | cada archivo se lee al ejecutar W | al instante |
| Coste | tiempo en cada consulta | tiempo y espacio al indexar |
| Qué busca | fragmento de texto (`contains`) o palabras y prefijos (`words`) | palabras y prefijos (`words`) |
| Archivo modificado después | su contenido actual | leído de nuevo, como sin índice |
| Dónde | en cualquier lugar registrado | solo en las ramas indexadas con Alt+N |

Antes de leer, la confirmación indica ambos datos: `Index: 3,120 files up to date. No index: read the contents of 12 files (1.2 MiB)?`. Cuando el índice responde por todos los archivos, no hay pregunta y el mensaje dice `answered by the index`. El índice nunca genera una respuesta incorrecta: un archivo modificado después de indexarse (otro tamaño o fecha) se vuelve a leer al momento.

Lo que el índice deja fuera: archivos binarios, archivos de más de 64 MiB (W los lee cuando se solicita), enlaces simbólicos y estas carpetas y archivos configurados en `index_ignore` en `config.toml` (o en F12, página 4, opción E; por defecto: `.git`, `target`, `node_modules`, `.ssh`, `.gnupg`, `.env`, `*.key`, `*.pem`, `id_rsa`, `id_ed25519`). Quitar los patrones de secretos copia contraseñas y claves privadas al índice. Los archivos en máquinas remotas, dentro de archivos comprimidos o en montajes en la nube no se indexan.

El índice es una copia de las palabras de los archivos guardada en la caché de Xylem (`~/.cache/xylem/index`, en una carpeta que solo tú puedes leer; `%LOCALAPPDATA%\xylem\cache\index` en Windows) hasta que se elimine con Alt+N o se borre esa carpeta. Un índice ilegible (dañado o de otra versión de Xylem) se avisa en la confirmación, sus archivos se leen directamente y Alt+N lo reconstruye.

### Una consulta entera: SELECT

Cuando lo que se escribe en **W** empieza por `SELECT` (o `WITH`), es una consulta entera y no una condición: la lista queda como está, y la respuesta se abre como una [tabla](tables.md) en el visor. Los archivos de la lista son la tabla `files`, con las columnas de arriba. **Ctrl+W** da a la consulta solo los archivos marcados.

```sql
SELECT ext, count(*) AS quantity, sum(size) AS total_size, avg(size) AS average
FROM files GROUP BY ext ORDER BY total_size DESC

SELECT dir, sum(size) AS bytes FROM files GROUP BY dir HAVING sum(size) > 1000000000

SELECT a.path FROM files a LEFT JOIN files b
  ON b.dir = a.dir AND b.name = a.name || '.sig'
WHERE a.ext = 'iso' AND b.name IS NULL
```

La primera dice qué extensiones ocupan más espacio; la segunda, las carpetas con más de 1 GB; la tercera, los archivos `.iso` que no tienen una firma al lado.

`human(n)` escribe un número de bytes como lo hacen los paneles: `human(sum(size))` da `1.4 GiB`. Es texto, así que se ordena por los bytes mismos: `ORDER BY sum(size) DESC`.

La consulta la ejecuta SQLite, así que el lenguaje es el de SQLite: `GROUP BY`, `HAVING`, `ORDER BY`, `LIMIT`, `JOIN`, subconsultas, `CASE` y sus funciones (`count`, `sum`, `avg`, `min`, `max`, `group_concat`, `lower`, `substr`, `strftime`...). Lo que cambia respecto a una condición:

| | Condición (`ext = 'jpg'`) | Consulta entera (`SELECT ...`) |
|---|---|---|
| `LIKE` | mayúsculas y minúsculas son distintas; `ILIKE` ignora la diferencia | ignora mayúsculas y minúsculas en las letras de la A a la Z; no hay `ILIKE` |
| `REGEXP` | igual | `name REGEXP '^log-[0-9]{4}'`: una expresión regular que se busca en cualquier punto del texto; distingue mayúsculas, y `(?i)` al principio las ignora |
| `contains()`, `words()` | una condición por sí sola; pregunta antes de leer; un archivo dejado fuera no es resultado | un valor, en cualquier lugar de la consulta: 1, 0, o `NULL` para un archivo dejado fuera; lee sin preguntar, salvo en otra máquina (véase abajo) |
| `lines()`, `sha256()` | | el número de líneas de un archivo de texto y el SHA-256 de cualquier archivo: véase más abajo. Cada una lee su archivo entero |
| `type` | se lee cuando la condición lo necesita | igual: cada archivo se abre solo si la consulta usa la columna. Fuera del disco de esta máquina (dentro de un archivo comprimido, en otra máquina, en un montaje de nube) no se abre ningún archivo, y el tipo es lo que dice el nombre por sí solo |
| `owner`, `group_name` | | el usuario y el grupo dueños del archivo, como los muestra `ls -l`: `GROUP BY owner`, `owner <> 'root'`. Se preguntan al disco por cada archivo, solo si la consulta los usa. `NULL` fuera del disco de esta máquina, y en Windows. El grupo es `group_name` porque `group` es una palabra de SQL |
| `tagged` | `NOT tagged` | igual; se muestra como 1 o 0 |
| `top` | | la carpeta de arriba: el nombre de la carpeta que está justo debajo de donde empieza la lista (la carpeta, la rama de Branch, o la raíz del árbol en Showall) y bajo la cual está el archivo, a cualquier profundidad; `.` para un archivo de esa misma carpeta de partida. `GROUP BY top` suma cada carpeta de primer nivel con todas sus subcarpetas |

[`contains('text')`](#dentro-de-los-archivos-contains) y [`words('a b')`](#palabras-enteras-y-un-índice-words) miran dentro de los archivos como en una condición, y pueden ir en cualquier lugar de una consulta:

```sql
SELECT ext, count(*) AS files FROM files WHERE contains('TODO') GROUP BY ext
SELECT top, sum(words('invoice 2024')) AS with_it, count(*) AS files FROM files GROUP BY top
```

Cada una vale 1 o 0 para su archivo, y `NULL` para un archivo que se deja fuera (binario, un enlace simbólico, de más de 256 MiB, o que no se pudo leer), de modo que ese archivo no es resultado ni de `contains(...)` ni de `NOT contains(...)`; `WHERE contains('x') IS NULL` los lista. `words` se responde con el índice de la rama donde lo hay; `contains` siempre lee. No hay pregunta antes de leer: solo se leen los archivos de las filas que llegan a la llamada (con `WHERE ext = 'md' AND contains('x')`, solo los `.md`), el pie de pantalla muestra la consulta en curso, y **Esc** la detiene. Dentro de un archivo comprimido leen sus entradas. En otra máquina los archivos se descargan por SSH a medida que se leen, y allí la consulta pregunta antes: `The query reads the contents of files through SSH: up to 1,234 files (2.3 GiB) may be downloaded. Run it?`. El número es la lista entera, lo máximo que puede ser: una consulta no sabe antes de ejecutarse qué archivos va a leer, así que acótela (`WHERE ext = 'log' AND contains('x')`) para descargar menos. El índice de `words` es solo del disco de esta máquina. En un montaje de nube se rechazan, como en una condición.

En una consulta que nombra `files` dos veces, se dice cuál con su columna oculta `file_id`: `contains(a.file_id, 'x')`.

#### Líneas y hashes: lines() y sha256()

Otras dos funciones leen los archivos, y no llevan nada entre sus paréntesis:

```sql
SELECT ext, count(*) AS files, sum(lines()) AS lines FROM files GROUP BY ext ORDER BY lines DESC
SELECT path FROM files WHERE sha256() = 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855'
SELECT sha256() AS hash, count(*) AS copies, group_concat(name, ' | ') AS names FROM files GROUP BY hash HAVING copies > 1
```

La primera cuenta las líneas de código de cada extensión; la segunda encuentra el archivo que tiene un hash que alguien publicó; la tercera, los archivos con el mismo contenido entre los de la lista.

| | |
|---|---|
| `lines()` | las líneas de un archivo de texto: cada fin de línea, y una más por una última línea que no lo tiene. Un archivo vacío tiene 0. `NULL` para los archivos que `contains()` deja fuera: binario, un enlace simbólico, de más de 256 MiB o que no se pudo leer. `sum(lines())` suma los demás |
| `sha256()` | el SHA-256 del archivo, en los 64 dígitos que escribe `sha256sum`, en minúsculas. De cualquier archivo, sea texto o no, de cualquier tamaño. `NULL` para un enlace simbólico y para un archivo que no se pudo leer |

Cada llamada lee su archivo de principio a fin, así que acote la consulta antes: con `WHERE size > 1000000 AND sha256() = '...'` solo se leen los archivos de más de ese tamaño. Un archivo se lee una vez, por muchas veces que la consulta nombre la llamada. Como con `contains()`, no hay pregunta previa, **Esc** detiene la consulta, dentro de un archivador se leen sus entradas, en otra máquina la consulta pregunta antes de descargar, y en un montaje en la nube se rechazan. Con `files` dos veces en la consulta: `lines(a.file_id)`.

Un archivo de sumas de comprobación es una tabla para `file()`, con las columnas `hash`, `name` y `algo`, de modo que una carpeta entera se comprueba contra él en una sola consulta:

```sql
SELECT s.name, CASE WHEN f.name IS NULL THEN 'missing' WHEN sha256(f.file_id) = s.hash THEN 'equal' ELSE 'different' END AS state
FROM file('SHA256SUMS') s LEFT JOIN files f ON f.name = s.name
```

`sha256()` es el único hash que calcula una consulta, así que esto sirve para un archivo de SHA-256. Para comprobar un archivo contra cualquiera de los hashes está `H`.

En la tabla del resultado, `\` filtra las filas y **Ctrl+B** las escribe en un archivo con [Batch](execute.md), como en cualquier tabla. La nota de abajo dice cuántas filas salieron de cuántos archivos, y cuánto tardó.

**s** ordena las filas por la columna bajo el cursor, y **s** otra vez en la misma columna las ordena al revés; la consulta no se ejecuta de nuevo. El orden es el de `ORDER BY`: primero las celdas vacías (`NULL`), después los números por su valor, después los textos, sin diferencia entre mayúsculas y minúsculas. Una columna hecha con `human()` es texto, y se ordena como texto: para ordenar por tamaño, tenga también los bytes en una columna (`sum(size) AS bytes`) y ordene por ella. Ordenar borra las marcas de las filas.

**Ctrl+T** marca en el árbol los archivos de las filas, y a partir de ahí se pueden copiar, mover o borrar como cualquier archivo marcado. Para eso la consulta tiene que decir qué archivo es cada fila, con la columna `path`, o con `dir` y `name`:

```sql
SELECT path, size FROM files WHERE size > 100000000 ORDER BY size DESC
```

Con filas marcadas (`m`), solo se marcan sus archivos; con un filtro activo, solo los de las filas que el filtro conserva. Un archivo que está en varias filas se marca una vez. La nota dice cuántos se marcaron, cuántos ya lo estaban y cuántos ya no están en el árbol (borrados o renombrados desde que se ejecutó la consulta). Un resultado de grupos (`GROUP BY ext`) no tiene ningún archivo en sus filas, y Ctrl+T dice qué falta.

#### Una tabla de un archivo: file()

`file('ruta')` en una consulta es una tabla guardada en un archivo, para cruzarla con la lista: una hoja de cálculo con el dueño de cada proyecto, una lista de nombres que deberían existir, una exportación de otro programa.

```sql
SELECT f.path, o.owner FROM files f JOIN file('owners.csv') o ON o.name = f.name
SELECT o.name FROM file('~/expected.csv') o LEFT JOIN files f ON f.name = o.name WHERE f.name IS NULL
SELECT name FROM files WHERE name NOT IN (SELECT name FROM file('book.xlsx', 2))
```

La primera añade a cada archivo el dueño que le da un CSV; la segunda, los nombres que el CSV espera y la lista no tiene; la tercera, los archivos que la segunda hoja de una hoja de cálculo no lista.

| | |
|---|---|
| Formatos | los que el visor muestra como [tabla](tables.md): `csv`, `tsv`, `jsonl`, `xlsx`, `ods`, `xls`, `xlsb`, `dbf`, `sqlite`, `parquet`. Y un archivo de sumas de comprobación, se llame como se llame (`SHA256SUMS`, `name.sha256`, las líneas de `sha256sum` o de BSD): `hash` en minúsculas, `name` como lo escribe el archivo, `algo`; todo texto, hasta 4 MiB y 100.000 líneas |
| Ruta | un texto entre comillas, escrito en la consulta; relativa a la carpeta donde empieza la lista, o entera (`/data/x.csv`, `~/x.csv`). Siempre un archivo en el disco de esta máquina |
| Una hoja | por su número, desde 1: `file('book.xlsx', 2)`. Sin él, la primera |
| Una tabla de una base de datos | por su nombre: `file('data.sqlite', 'people')`. Sin él, la primera |
| Columnas | los nombres que da el archivo. Un nombre vacío pasa a ser `col3` (por su lugar), uno repetido `name_2`; un nombre con espacios va entre comillas dobles: `o."Full name"` |
| Valores | una celda que es un número es un número, incluso en un CSV: `quota > 9` compara números, y `007` es 7 |
| Límites | 4 archivos en una consulta, cada uno de hasta 64 MiB de celdas. Uno mayor se rechaza, no se corta: un cruce con media tabla daría una respuesta equivocada |

El archivo se lee entero antes de que empiece la consulta, con los lectores del visor, y se copia a la memoria; no se modifica, y SQLite no lo abre. `ATTACH` sigue rechazado.

Una consulta solo lee. SQLite trabaja en memoria, sobre una copia de la lista tomada cuando la consulta empieza, y no abre por sí mismo ningún archivo: no se crea, cambia ni adjunta nada, y `PRAGMA` se rechaza. Una sentencia cada vez. Mientras se ejecuta, el pie muestra la consulta y los segundos, y **Esc** la detiene. Un resultado de más de 256 MiB se corta ahí, y la nota lo dice; una consulta que necesita más de 1 GiB para ordenar o combinar se rechaza.

### Consultas listas

Para las preguntas que casi todos hacen no hay que escribir SQL: **Alt+V**, luego **Q**, lista las consultas listas por lo que cada una responde. **Enter**, o la tecla que tiene al lado, ejecuta la consulta sobre la lista. **E** pone en cambio su SQL en el prompt de W, para cambiarlo antes de ejecutar: `LIMIT 20` por `LIMIT 50`, o `365` días por `90`.

| | Consulta | Qué muestra |
|---|---|---|
| 1 | Space by top folder, with all that is under it | para cada carpeta de primer nivel de la lista: tamaño total y número de archivos, subcarpetas incluidas; `.` son los archivos de la propia carpeta de partida. Úsela en Branch o Showall: en una sola carpeta solo hay `.` |
| 2 | Space by extension | para cada extensión: tamaño total, número de archivos, tamaño medio |
| 3 | The 20 largest files | ruta, tamaño y fecha |
| 4 | The folders with the most bytes in them | las 20 carpetas cuyos archivos propios (no los de sus subcarpetas) suman más |
| 5 | Large files not changed for over a year | más de 100 MiB y más de 365 días |
| 6 | How much is kept from each year | archivos y tamaño total por el año del último cambio |
| 7 | Files by range of size | menos de 1 KiB, menos de 1 MiB, menos de 1 GiB, 1 GiB o más |
| 8 | What the duplicates waste | para cada grupo de duplicados: copias, tamaño de cada una y lo que ocupan las copias de más. Ejecute antes [Alt+D](duplicates.md): sin eso no hay grupos, y la consulta no da filas |
| 9 | The same name in more than one folder | nombres que se repiten, y en cuántos lugares |
| 0 | Empty files, by folder | cuántos archivos de tamaño 0 tiene cada carpeta |
| A | What changed in the last 30 days, day by day | archivos y tamaño total de cada día |
| B | Names that differ only in upper and lower case | en cada carpeta, los nombres que serían un solo archivo en un disco que no distingue `Readme` de `README` (Windows, macOS): cuántos, y cómo está escrito cada uno. Solo se comparan las letras de la A a la Z |
| C | Names that Windows does not take | los archivos cuyo nombre tiene un carácter que Windows prohíbe (`< > : " \ | ? *` o un carácter de control), termina en punto o en espacio, o es uno que Windows se reserva (`CON`, `PRN`, `AUX`, `NUL`, `COM1` a `COM9`, `LPT1` a `LPT9`, con cualquier extensión), y cuál de los tres casos |
| D | Paths too long for Windows (260 characters and over) | las rutas de 260 caracteres o más, las más largas primero. La ruta contada es la de esta máquina: en otro disco empieza de otro modo |

Las consultas 3, 5, C y D dan la ruta de cada archivo, así que **Ctrl+T** en su resultado marca esos archivos: para renombrarlos antes de copiarlos a otro sistema, por ejemplo. No se miran las carpetas de la lista, solo sus archivos.

Una consulta propia entra en la misma lista. En la tabla de su resultado, **Ctrl+S** pide un título y guarda la consulta con él; desde entonces **Alt+V**, **Q** la lista después de las ya hechas, bajo `Yours`, con la tecla siguiente (`F`, `G`...; `E` edita). **Enter** la ejecuta y **E** edita su SQL, como con las demás. Para cambiar una consulta guardada, edítela con **E**, ejecútela y guárdela de nuevo con **Ctrl+S**: el prompt ofrece su título, y el mismo título reemplaza la consulta anterior. **Del** sobre una consulta propia la olvida, tras preguntar.

Se guardan hasta 20 consultas, con títulos de hasta 60 caracteres, en `~/.local/state/xylem/history.toml`, junto al historial de los prompts. Una consulta guardada solo puede leer, como cualquier otra.

### De dónde viene la idea

Hacerle preguntas a un disco en SQL es una idea antigua. A principios de los años 2000 Microsoft planeó WinFS, un almacenamiento relacional sobre NTFS construido con el motor de SQL Server, para la versión de Windows que entonces se llamaba Longhorn; se retiró de esa versión en 2004 y se canceló en 2006. El interés del autor por el tema viene de ahí. Xylem toma la parte de la idea que no necesita un sistema de archivos nuevo: los archivos se quedan donde están, y una condición SQL elige entre los que ya se han leído.

## La caja de búsqueda (P)

**P** abre una caja de búsqueda sobre la pantalla, y **Ctrl+P** la abre sobre los archivos marcados. Busca archivos por las palabras que contienen, sin necesidad de una condición SQL.

Escribir una condición en ella, como `ext = 'exe'`, busca esas palabras dentro
de los archivos; la caja lo avisa e indica **W**, donde va una condición.

A medida que escribes palabras, los archivos que coinciden aparecen mientras escribes:
- Las palabras coinciden enteras, y la última palabra busca por prefijo mientras se escribe (`factura mar` busca `factura mar*`).
- Cuando una rama tiene índice (**Alt+N**), los resultados de los archivos indexados aparecen al instante.
- Si hay archivos sin índice, la línea de estado indica cuántos archivos y bytes faltan por indexar. Solo se leen con confirmación explícita (pulsa **Alt+R**, o **Enter** si todavía no hay resultados indexados).
- Cada resultado muestra el indicador de marcado (`*`), nombre del archivo, directorio, fecha de modificación y un fragmento limpio (~80 caracteres, sin caracteres de control ni overrides bidireccionales) de la primera línea que coincide con la búsqueda.
- Teclas en la caja de búsqueda:
  - **↑ / ↓**, **PgUp / PgDn**, **Ctrl+Home / Ctrl+End**: navegan por la lista de resultados.
  - **Enter**: salta directamente al archivo seleccionado en la ventana de archivos y cierra la caja de búsqueda.
  - **Ctrl+V**: abre el archivo en el visor directamente en la línea del fragmento.
  - **Ctrl+T**: conmuta la marca del archivo seleccionado directamente en la caja de búsqueda.
  - **Alt+R**: solicita confirmación e inicia la lectura de archivos no indexados.
  - **Esc**: cancela la lectura de archivos no indexados o cierra la caja de búsqueda.
