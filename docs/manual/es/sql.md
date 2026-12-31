# Encontrar archivos: seeK

**K** (seeK) encuentra archivos por lo que Xylem sabe de cada uno (nombre, extensión, tamaño, fechas, permisos, tipo) y por el texto que tienen dentro, y los muestra en la lista de archivos, donde todos los comandos actúan sobre ellos: copiar, mover, eliminar, renombrar, Batch. **Ctrl+K** busca entre los archivos marcados. El [filespec](filespec.md) (**F**) sigue siendo el filtro rápido por nombre, fecha y tamaño. Para ir a un archivo o una carpeta por trozos de su nombre, consulta [Búsqueda aproximada](fuzzy.md); para todas las formas de encontrar cosas, [Encontrar archivos y carpetas](finding.md).

## La caja

**K** abre una caja sobre la pantalla. De arriba abajo, cada fila tiene una función:

| Fila | Qué dice |
|---|---|
| Where | los cinco lugares donde buscar, con el de la búsqueda marcado, y debajo la carpeta y cuántos archivos tiene |
| Text | quién responde por el texto de los archivos: el índice, los archivos leídos del disco, o nadie, cuando la condición no necesita el texto |
| (el medio) | los resultados mientras escribes; sin nada escrito, ejemplos; con Ctrl+F, [el formulario](#el-formulario-ctrlf) |
| la línea | lo que se escribe, tras cómo se lee: `Words ▸`, `SQL ▸` o `SELECT ▸` |
| ↳ | cómo se lee la línea, en palabras sencillas, o qué tiene mal |
| las teclas | las mismas teclas siempre, para lo que se escribe |

Lo que se escribe se lee de una de tres maneras:

| Escrito | Se lee como | Qué encuentra |
|---|---|---|
| `factura marzo` | palabras | los archivos que tienen cada palabra en su nombre, o al comienzo de una palabra de su texto |
| `ext = 'pdf' AND size > 1000000` | una condición SQL | los archivos que la cumplen: véanse [las columnas](#una-condición-sql) |
| `SELECT ext, count(*) FROM files GROUP BY ext` | una consulta entera | una tabla, en el visor: véase [más abajo](#una-consulta-entera-select) |

Un texto es una condición cuando tiene `=`, `<`, `>`, `!`, un paréntesis o un texto entre comillas, o cuando está hecho solo de nombres de columnas y palabras de SQL (`NOT tagged`). Cualquier otra cosa son palabras, así que `o'brien` y `name` son palabras.

Los resultados aparecen mientras escribes, con su carpeta (a partir de la carpeta donde se buscó), la fecha y, cuando se leyó el texto, la primera línea donde están las palabras. **Enter** los muestra en la lista de archivos, en la vista del lugar donde se buscó (véase abajo), con el cursor en el resultado elegido; no se marca nada. **Ctrl+T** en la lista los marca todos.

El título de la ventana de archivos empieza entonces con `seeK:`, lo escrito y dónde buscó (`seeK: invoice · in ~/docs and subfolders (12)`), y una columna da la carpeta de cada archivo. Su borde de abajo dice qué viene después: **Esc** vuelve a la carpeta, sin la búsqueda, con el árbol en la carpeta del archivo donde estaba el cursor; **K** abre la caja otra vez con la misma búsqueda, como seleccionada: una letra escrita ocupa su lugar, una flecha la conserva para cambiarla, Retroceso la borra (y **Enter** sin nada escrito vuelve a mostrar la lista completa).

### Dónde busca

La fila **Where** muestra los cinco lugares uno al lado de otro, con el de la búsqueda marcado, y debajo la carpeta y cuántos archivos tiene. **Tab** va al lugar siguiente, Shift+Tab al anterior; en una pantalla estrecha la fila muestra solo el lugar de la búsqueda y adónde va Tab. **F2** elige otra carpeta en un árbol, como en los índices: la caja busca entonces en ella y en sus subcarpetas (o solo en ella, cuando estaba en "this folder"). Una carpeta fuera del árbol de la ventana tiene que registrarse antes.

| Lugar | Los archivos que mira | Enter los muestra en |
|---|---|---|
| tagged | los archivos marcados de todo lo registrado (el lugar de **Ctrl+K**) | Showall |
| the list | los archivos de la lista tal como los muestra la ventana: carpeta, Branch o Showall | la misma vista |
| this folder | los archivos de la carpeta, sin sus subcarpetas | la carpeta |
| folder and subfolders | la carpeta y cada subcarpeta bajo ella (el lugar de **K**) | Branch |
| the whole disk | todas las carpetas del disco en que está la carpeta, desde su cabecera, registradas o no | Showall |

La carpeta es la que está bajo el cursor del árbol, o la cabecera de la rama cuando la ventana muestra una. Las subcarpetas que aún no están registradas se leen del disco la primera vez que la caja busca en ellas, como las lee **B**. Los archivos ocultos y el filespec cuentan como en la lista: un archivo que la lista no mostraría no se mira.

### El disco entero

La cabecera es `C:\` en Windows, y en los demás sistemas la carpeta donde está montado el sistema de archivos de la carpeta (`/`, o `/home` cuando es un disco aparte). La caja lee desde allí todas las carpetas en segundo plano, sin registrarlas en el árbol, y no entra en otro disco montado dentro de él ni en carpetas ocultas mientras los archivos ocultos no se muestran; no sigue ningún enlace simbólico. La línea de abajo cuenta las carpetas y los archivos leídos, y **Esc** la detiene, conservando lo encontrado. Las carpetas que no se pueden leer (sin permiso) se cuentan, y se dice cuando no se encuentra nada.

Una condición sobre el texto, y palabras, leen los archivos del disco entero: la caja pregunta antes. **Enter** con los resultados registra solo las carpetas en que están y los muestra en Showall. Cuando algunas quedan fuera del árbol de la ventana, pregunta antes, y la cabecera del disco pasa a ser el árbol de la ventana, como hace **L** con una ruta fuera del árbol: lo leído se descarta, las marcas incluidas.

El disco entero es solo para las carpetas de esta máquina: no en otra máquina, dentro de un archivo comprimido ni en un montaje en la nube.

Con un [catálogo del disco](#un-catálogo-del-disco) hecho con Alt+N en la caja, la caja busca primero en el catálogo, y sus resultados llegan en segundos; luego recorre el disco como arriba y pone la respuesta al día. La línea de abajo dice cuál de las dos cosas está haciendo.

### Palabras

Cada palabra debe estar en el nombre del archivo, en cualquier lugar, o al comienzo de una palabra de su texto: `factura` encuentra `Factura-03.pdf` y un archivo que dice `facturas`, pero no uno que dice solo `prefactura`. Las mayúsculas y los acentos no cuentan: `accion` encuentra `Acción`. Deben encontrarse todas las palabras, cada una en el nombre o en el texto, en cualquier orden.

### Leer los archivos

La caja lee el texto de los archivos cuando lo escrito lo necesita, por sí sola, cuando se deja de escribir: la fila **Text** muestra cuántos archivos ha leído, y **Esc** lo detiene, conservando lo encontrado. **Enter** mientras lee muestra los resultados en la lista cuando termina. Solo se leen los archivos que el resto de la condición deja abiertos: con `ext = 'md' AND content LIKE '%x%'`, solo los `.md`. Una rama con [índice](#un-índice) responde por las palabras sin leer.

La fila **Text** dice quién responde, con una marca delante:

| Marca | |
|---|---|
| ● | el índice respondió por todos los archivos, o no hubo que leer nada |
| ◐ | el índice respondió por algunos archivos; los demás se leyeron, y la fila dice dónde está la mayoría (`most in target/`, una carpeta que el índice deja fuera) |
| ○ | aquí no hay índice: se leyeron todos los archivos; **Alt+W** indexa la carpeta |
| ◷ | se está consultando el índice; se puede seguir escribiendo |
| ■ | la lectura se detuvo con Esc; Enter lee el resto |

Sin nada escrito dice qué índice respondería por las palabras, o que no hay ninguno y Alt+W crea uno; para una condición que no necesita el texto, que los nombres, las fechas y los tamaños responden al momento.

Pregunta antes, en la misma fila (`Enter reads the text of 1,234 files (2.3 GiB); Esc does not`) cuando los archivos que hay que leer suman más de 2 GiB, en otra máquina, donde se descargan por SSH, y en el disco entero. Se puede seguir escribiendo mientras pregunta. En un montaje en la nube el texto no se lee: habría que descargar cada archivo.

Algunos archivos no se leen: binarios (un byte cero en los primeros 8 KiB, salvo que el archivo sea texto UTF-16), enlaces simbólicos (no se siguen), archivos de más de 256 MiB y los que no se pudieron leer. Un archivo que no se lee nunca es resultado, ni siquiera de `NOT`.

### Cuando no se encuentra nada

La caja queda abierta y dice qué puede haber dejado fuera a los archivos:

- qué parte de una condición no cumple ningún archivo (`No file here meets: ext = 'exe'`), y para una sobre `ext`, las extensiones que hay, las más comunes primero;
- cuántos archivos no se leyeron, y por qué (binarios, de más de 256 MiB, enlaces, ilegibles);
- para las palabras, cómo se buscan;
- los archivos ocultos y los que el filespec deja fuera de la lista;
- que buscó solo en esta carpeta, en la lista o entre los marcados, cuando **Tab** buscaría en más;
- una condición que no puede leer, con lo que está mal, o las columnas que hay.

### Teclas en la caja

| Tecla | |
|---|---|
| Enter | muestra los resultados en la lista; sin nada escrito, la lista completa otra vez; un `SELECT` abre su tabla |
| Tab, Shift+Tab | el lugar siguiente donde buscar, o el anterior |
| F2 | otra carpeta donde buscar, elegida en un árbol |
| Ctrl+F | [el formulario](#el-formulario-ctrlf), que escribe la condición; Ctrl+F otra vez vuelve a la línea |
| ↑ ↓ PgUp PgDn, Ctrl+Home, Ctrl+End | se mueven entre los resultados |
| ↑ en el primer resultado | las búsquedas de antes, en una lista: ↑ ↓ eligen, escribir filtra, Enter pone una en la línea, Supr la olvida, Esc cierra la lista |
| Ctrl+V | abre el resultado en el visor, en la línea encontrada |
| Ctrl+T | marca o desmarca el resultado |
| Alt+N | los [índices](#un-índice): crearlos, actualizarlos o eliminarlos |
| Alt+W | indexa las palabras de la carpeta, en la pantalla de los índices; Esc vuelve a la caja |
| Esc | detiene la lectura; si no, cierra la caja |
| F1 | esta página |

### El formulario (Ctrl+F)

**Ctrl+F** en la caja muestra un formulario en medio de ella, un campo por fila, con lo que admite cada uno al lado. Lo que se rellena pasa al momento a la línea de la caja, así que la caja busca como al escribir, y la línea, entera, muestra la condición escrita: el formulario es también una forma de aprender cómo se dice cada cosa en SQL.

| Campo | Admite | Escribe |
|---|---|---|
| Words | palabras, como se escriben en la caja | `(name ILIKE '%invoice%' OR words('invoice*'))` por cada palabra |
| Name has | una parte del nombre, o un patrón con `*` y `?` | `name ILIKE '%report%'`, `name ILIKE 'report%.pdf'` |
| Text has | palabras del texto, cada una por su comienzo | `words('contract* 2026*')` |
| Type | extensiones, con o sin el punto | `ext = 'pdf'`, `ext IN ('pdf', 'docx')` |
| Size | un tamaño, tras `>`, `<`, `>=`, `<=` (`>=` si no hay ninguno), o un intervalo `1M..5M`; k, M, G y T cuentan por 1024 | `size > 1048576`, `(size >= 1048576 AND size <= 5242880)` |
| Modified | `today`, `yesterday`, `week`, `month`, `year`, un número de días, un año, un mes o un día (`2026`, `2026-03`, `2026-03-31`: ese periodo), tras `>=` o `<` (desde, antes de), o un intervalo `2026-01-01..2026-03-31` | `age_days <= 7`, `(modified >= '2026-03-01' AND modified < '2026-04-01')` |
| More (SQL) | cualquier condición, como en la caja | ella misma, entre paréntesis cuando tiene un OR |

Con solo Words rellenado, la línea son esas palabras, leídas como palabras. **↑ ↓** se mueven entre los campos; **Enter** muestra los resultados en la lista; **Tab** sigue cambiando el lugar; **Esc** o **Ctrl+F** vuelve a la línea, con lo que escribió el formulario. Un campo que no se puede leer (un tamaño `big`) se señala en rojo, y la línea conserva lo que tenía.

El formulario se abre con lo escrito: las palabras van a Words, y cada parte de una condición que el formulario podría haber escrito vuelve a su campo; cualquier otra parte va a More, así que no se pierde nada. Una consulta entera (`SELECT`) no tiene formulario.

## Una condición SQL

Una condición se escribe como el `WHERE` de una consulta SQL. Algunas para modificar:

```sql
ext = 'jpg' AND size > 10000000
ext IN ('md', 'txt') AND age_days < 7
name LIKE 'informe%' AND depth >= 2
ext IN ('md', 'txt') AND content LIKE '%factura%'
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
| `created` | la fecha de creación del archivo, escrita como `modified`: `created >= '2026-12-01'`. `NULL` donde el sistema de archivos no la guarda, en otra máquina y dentro de un archivo comprimido |
| `age_days` | días transcurridos desde ese cambio (`age_days < 7`: la última semana) |
| `mode` | los permisos tal como se escriben: `mode = 644` |
| `kind` | `file`, `link` u `other` |
| `tagged` | si el archivo está marcado: `NOT tagged` |
| `owner`, `group_name` | el usuario y el grupo dueños del archivo, como los muestra `ls -l`: `owner <> 'root'`. En Windows, el propietario y el grupo primario del descriptor de seguridad del archivo (`Administrators`), o el SID de una cuenta borrada después (`S-1-5-21-…-1001`). En otra máquina, los números que envía SFTP (`1000`); `NULL` dentro de un archivo comprimido. El grupo es `group_name` porque `group` es una palabra de SQL |
| `git` | el estado de Git en dos letras (`' M'`, `'M '`, `'??'`, `'  '` si está limpio); `NULL` fuera de repositorio o con Git desactivado |
| `type` | qué es el archivo, como en Alt+F (`'PNG image, 800 x 600'`, `'Rust source'`, `'empty'`); se lee solo cuando la condición lo necesita |
| `dup` | número de grupo de duplicados (1, 2...), si Alt+D se ejecutó; `NULL` si no es un duplicado |
| `content` | el texto dentro del archivo, solo con `LIKE` o `ILIKE`: véase [más abajo](#el-texto-de-dentro-content) |
| `title`, `author`, `pages` | lo que un documento dice de sí: véase [Lo que los archivos dicen de sí mismos](#lo-que-los-archivos-dicen-de-sí-mismos) |
| `width`, `height`, `camera`, `taken` | el tamaño de una imagen, y la cámara y la fecha en el EXIF de una foto |
| `artist`, `album`, `year`, `duration` | las etiquetas de una canción, y su duración en segundos |

Los operadores son los del [filtro de tablas](tables.md#el-filtro-sql): `=`, `<>`, `<`, `<=`, `>`, `>=`, `LIKE`, `ILIKE`, `REGEXP`, `IN`, `IS NULL`, `AND`, `OR`, `NOT` y paréntesis. Los números se escriben enteros (`10000000`, no `10e6`). Un nombre de columna que no existe se rechaza indicando la lista de las disponibles.

### El texto de dentro: content

`content LIKE '%factura%'` es verdadero para un archivo que tiene `factura` en su texto, sin distinguir mayúsculas de minúsculas: aquí `ILIKE` y `LIKE` son lo mismo. El `%` de los extremos puede omitirse, ya que siempre busca un fragmento del texto; un `%` dentro representa cualquier cosa en la misma línea (`content LIKE 'error%disco'`), y `_` es un carácter común. `content NOT LIKE '%borrador%'` toma los archivos que no lo tienen.

```sql
ext IN ('md', 'txt') AND content LIKE '%factura%'
content LIKE '%TODO%' AND content NOT LIKE '%DONE%'
```

Cada texto se busca a la vez en UTF-8, UTF-16 y Windows-1252, como lo busca **Ctrl+S** ([Buscar en archivos marcados](search.md)). Un archivo UTF-16, como un `.txt` guardado por el Bloc de notas, se lee como texto y no queda fuera como binario: se reconoce por su marca de orden de bytes o, sin ella, por los bytes cero que el texto latino en UTF-16 tiene a un lado de cada par. `words` y el índice también encuentran sus palabras. `content` solo acepta `LIKE` e `ILIKE`, y un texto entre comillas.

Las funciones de versiones anteriores siguen funcionando: `contains('factura')` es `content LIKE '%factura%'`, y `words('factura marzo')` es verdadero para un archivo que tiene todas esas palabras, enteras, en cualquier orden (`words('factura*')` toma las palabras que empiezan así).

### Lo que los archivos dicen de sí mismos

Algunos archivos llevan datos sobre sí mismos, y estas columnas los leen:

```sql
author LIKE '%Machado%' AND ext IN ('epub', 'pdf')
camera LIKE 'Canon%' AND taken >= '2024-01-01'
width >= 3000 AND height >= 2000
artist = 'Tom Jobim' AND duration > 300
```

| Columna | Leída de |
|---|---|
| `title`, `author` | PDF (su diccionario Info), Word, PowerPoint, Excel y OpenDocument (`core.xml`, `meta.xml`), EPUB (el OPF), MOBI y AZW, FB2, y cómics con un `ComicInfo.xml` (el título, o si no la serie y el número; el guionista). `title` es también la etiqueta de título de una canción o de un vídeo |
| `pages` | PDF, Word y Writer (las páginas que contó el programa que lo guardó), PowerPoint e Impress (las diapositivas), cómics |
| `width`, `height` | PNG, JPEG, GIF, WebP y BMP, por su cabecera; vídeos MP4 y MOV |
| `camera` | la marca y el modelo en el EXIF de un JPEG, TIFF, PNG, WebP o de un archivo raw basado en TIFF (`.dng`, `.nef`, `.cr2`...): `Canon EOS 80D` |
| `taken` | la fecha en que se tomó la foto (`DateTimeOriginal`), escrita como `modified`: `taken >= '2024-06-01'` |
| `artist`, `album`, `year` | las etiquetas de MP3 (ID3), FLAC, Ogg Vorbis y Opus, y M4A |
| `duration` | la duración de esos, y de los vídeos MP4 y MOV, en segundos: `duration > 600` |

El lector se elige por la extensión, así que una columna no cuesta nada en un archivo de otra clase, y allí es `NULL`. Cada uno lee solo lo que necesita (la cabecera de una imagen, las partes de metadatos de un documento, las etiquetas de una canción), con límites de bytes y de tiempo, y solo cuando la condición llega a la columna: con `ext = 'pdf' AND author = 'x'`, solo se abren los PDF. Un PDF lo abre el mismo proceso aislado que usa el visor. Se leen solo en el disco de esta máquina: `NULL` en otra máquina y dentro de un archivo comprimido. Un cómic en RAR queda fuera, porque leerlo exige el programa externo.

### Un índice

**Alt+W** en la caja de seeK indexa las palabras de la carpeta donde busca, en esta pantalla, y Esc vuelve a la caja, que entonces responde desde el índice. **Alt+N** en la caja de seeK abre los **índices**: una línea por cada índice de palabras y cada catálogo de un disco que haya, con su tamaño o su número de archivos y su fecha. Esc vuelve a la caja tal como estaba, y busca otra vez.

| Tecla | |
|---|---|
| W | indexa las palabras de la carpeta en que empezó la caja (esta sección) |
| F | hace el [catálogo del disco](#un-catálogo-del-disco) en que está esa carpeta |
| F2 | elige otra carpeta en un árbol, e indexa sus palabras |
| Enter, U | actualiza el índice de la línea: para palabras, solo los archivos que cambiaron; un catálogo se hace de nuevo |
| Del, D | elimina el índice de la línea, después de preguntar |
| Esc | detiene lo que se está haciendo; si no, vuelve a la caja |

El pie escribe la carpeta sobre la que actúa W y el disco sobre el que actúa F antes de pulsar cualquiera de las dos teclas. Desde la 0.12.0, Alt+N en el árbol y en la ventana de archivos solo dice que los índices están en seeK.

Las palabras, y `words()`, pueden responderse mediante un **índice** de la rama, y entonces no se lee ningún archivo. El índice recorre una vez la rama en el disco, registrada o no, en segundo plano, pudiendo detenerse con **Esc** conservando lo realizado: también las carpetas ocultas, sin seguir enlaces simbólicos, sin entrar en otro sistema de archivos montado dentro ni en la propia caché de Xylem. Ejecutarlo de nuevo lee únicamente los archivos que cambiaron y elimina los que desaparecieron.

|  | Sin índice | Con índice |
|---|---|---|
| Respuesta | cada archivo se lee al ejecutar seeK | al instante |
| Coste | tiempo en cada consulta | tiempo al indexar, y [espacio en la caché](#el-espacio-que-ocupa-un-índice) |
| Qué busca | palabras y fragmentos de texto (`content LIKE`) | palabras y comienzos de palabras |
| Archivo modificado después | su contenido actual | leído de nuevo, como sin índice |
| Dónde | en cualquier lugar registrado | solo en las ramas indexadas con Alt+N |

La caja lee por sí sola solo los archivos por los que el índice no responde. El índice se consulta en segundo plano, y se puede seguir escribiendo mientras tanto: en un índice de un disco entero la primera búsqueda tarda unos segundos, las siguientes menos, y solo cuentan los archivos bajo la rama buscada. El índice nunca genera una respuesta incorrecta: un archivo modificado después de indexarse (otro tamaño o fecha) se vuelve a leer al momento. Un índice ilegible se avisa en la caja.

Lo que el índice deja fuera: archivos binarios, archivos de más de 64 MiB (seeK los lee), enlaces simbólicos y estas carpetas y archivos configurados en `index_ignore` en `config.toml` (o en F12, página 4, opción E; por defecto: `.git`, `target`, `node_modules`, `.ssh`, `.gnupg`, `.env`, `*.key`, `*.pem`, `id_rsa`, `id_ed25519`). Quitar los patrones de secretos copia contraseñas y claves privadas al índice. Los archivos en máquinas remotas, dentro de archivos comprimidos o en montajes en la nube no se indexan.

El índice es una copia de las palabras de los archivos guardada en la caché de Xylem (`~/.cache/xylem/index`, en una carpeta que solo tú puedes leer; `%LOCALAPPDATA%\xylem\cache\index` en Windows) hasta que se elimine en los índices o se borre esa carpeta. Un índice ilegible (dañado o de otra versión de Xylem) se avisa en la caja, sus archivos se leen directamente y Enter en su línea de los índices lo reconstruye.

### El espacio que ocupa un índice

Un índice guarda las palabras de los archivos de texto de la rama: los archivos binarios (entre ellos los PDF y los archivos de Office) solo se marcan como binarios, y casi no ocupan nada. Su tamaño sigue a la cantidad de texto, no al tamaño de la rama. Medido en Linux, con el `index_ignore` por defecto:

| Rama | Archivos | Índice | Hecho en | Hecho de nuevo, sin cambios |
|---|---|---|---|---|
| el código fuente de Xylem (148 MB, unos 9,3 MB de ellos texto) | 19 810, de ellos 3505 de texto | 3,9 MB | 1,1 s | 0,3 s |
| un directorio personal | 949 174, de ellos 447 112 de texto | cerca de 1 GB | 6 min 21 s | 12 s (habían cambiado 27 archivos) |

En estas dos, el índice ocupó cerca del 40% del texto indexado, o unos 2,4 KB por archivo de texto. Una rama de código, notas o registros tiene un índice grande; una de fotos, vídeos y archivos comprimidos, uno pequeño. Los índices (Alt+N) muestran el tamaño de cada uno, y Del elimina uno: véase [cómo](howto-seek-space.md).

### Un catálogo del disco

seeK en [el disco entero](#el-disco-entero) recorre todas las carpetas del disco en cada búsqueda, lo que tarda más o menos lo que `find /`. Un **catálogo** guarda lo que lee ese recorrido, para que las búsquedas siguientes respondan primero a partir de él. **F** en los índices (Alt+N en la caja) lo hace: recorre el disco desde su cabecera como lo hace seeK, carpetas ocultas incluidas, y guarda el nombre, el tamaño, las fechas, el modo, el propietario y el grupo de cada archivo. El pie cuenta las carpetas y los archivos, y **Esc** lo detiene, conservando el catálogo de antes.

Con un catálogo, seeK en el disco entero trabaja en dos partes:

1. Evalúa los archivos del catálogo y muestra lo que encuentran. Un archivo encontrado ahí se comprueba antes en el disco (sigue ahí, mismo tamaño y fecha); uno eliminado o cambiado desde entonces no se muestra.
2. Recorre el disco, como sin catálogo, y evalúa solo los archivos que el catálogo no tenía tal como están ahora: nuevos, cambiados o con otro modo. Un archivo encontrado en el catálogo que el recorrido ya no ve sale de los resultados cuando el recorrido termina.

Cuando el recorrido termina, la respuesta es la misma que sin catálogo. Una condición sobre `owner`, `group_name` o `created` evalúa de nuevo todos los archivos en el recorrido, ya que un cambio de propietario no cambia el tamaño ni la fecha. El texto de los archivos (`content`, palabras) se lee una vez, en la primera parte, para los archivos que tenía el catálogo.

**Enter** espera al recorrido, como sin catálogo. **Esc** durante el recorrido lo detiene y conserva lo encontrado; Enter muestra entonces eso.

|  | Sin catálogo | Con catálogo |
|---|---|---|
| Primeros resultados | a medida que el recorrido los encuentra | en segundos |
| Respuesta entera | cuando el recorrido termina | cuando el recorrido termina, un poco más tarde |
| Coste | el recorrido, en cada búsqueda | el catálogo: un recorrido y unos 60 bytes por archivo en la caché |
| Puesto al día | (no se guarda nada) | por ti, con Enter en los índices; seeK comprueba el disco de todos modos |

Medido en un disco Linux de 1,8 millones de archivos: el catálogo tardó unos 20 segundos en hacerse y ocupó 110 MB, y seeK evaluó todos sus archivos en menos de 3 segundos.

Las columnas de metadatos (`title`, `camera`, `artist`...) no están en el catálogo: se leen de los archivos cuando una condición las usa. El catálogo es una lista de los nombres de todos los archivos del disco, guardada en la caché de Xylem (`~/.cache/xylem/catalog`, en una carpeta que solo tú puedes leer; `%LOCALAPPDATA%\xylem\cache\catalog` en Windows) hasta que se elimine en los índices o se borre esa carpeta. Un catálogo ilegible (dañado o de otra versión de Xylem) se avisa en la caja, y el disco se recorre como sin catálogo.

### Una consulta entera: SELECT

Cuando lo que se escribe en **K** empieza por `SELECT` (o `WITH`), es una consulta entera y no una condición: la lista queda como está, y **Enter** abre la respuesta como una [tabla](tables.md) en el visor. La tabla `files`, con las columnas de arriba, tiene los archivos del lugar elegido con Tab:

| Lugar | La tabla `files` |
|---|---|
| tagged | los archivos marcados de la lista |
| the list | los archivos de la lista, tal como los muestra la ventana de archivos |
| this folder | los archivos de la carpeta donde empezó seeK, leídos del disco |
| folder and subfolders | esa carpeta y cada carpeta bajo ella, leídas del disco |
| the whole disk | todas las carpetas desde la cabecera del disco, leídas del disco |

Los tres últimos se leen cuando **Enter** ejecuta la consulta, como seeK lee [el disco entero](#el-disco-entero): sin seguir ningún enlace simbólico, sin entrar en otro disco montado dentro, y sin los archivos y carpetas ocultos mientras no se muestran. El árbol no cambia, y no se registra ninguna carpeta. El pie cuenta las carpetas y los archivos leídos, y luego los segundos de la consulta; **Esc** detiene cualquiera de las dos cosas. El catálogo del disco no se usa: una consulta necesita una sola respuesta, y el recorrido la da. Una consulta lee hasta 5 000 000 de archivos (cada uno ocupa unos 130 bytes de memoria mientras corre); con más, lo dice. En otra máquina, dentro de un archivo comprimido y en un montaje en la nube, una consulta corre solo sobre la lista o sus archivos marcados. Las columnas `git` y `dup` quedan vacías para los archivos leídos del disco. Medido en un disco Linux de 1,8 millones de archivos: `SELECT ext, count(*) FROM files GROUP BY ext` sobre el disco entero tardó cerca de medio minuto.

**Esc** en la tabla devuelve la caja con la consulta y su lugar, para corregirla; una consulta con un error, o sin filas, también la devuelve.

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
| `contains()`, `words()` | una condición por sí sola (`content LIKE`); la lee la caja; un archivo dejado fuera no es resultado | un valor, en cualquier lugar de la consulta: 1, 0, o `NULL` para un archivo dejado fuera; lee sin preguntar, salvo en otra máquina (véase abajo) |
| `lines()`, `sha256()` | | el número de líneas de un archivo de texto y el SHA-256 de cualquier archivo: véase más abajo. Cada una lee su archivo entero |
| `type` | se lee cuando la condición lo necesita | igual: cada archivo se abre solo si la consulta usa la columna. Fuera del disco de esta máquina (dentro de un archivo comprimido, en otra máquina, en un montaje de nube) no se abre ningún archivo, y el tipo es lo que dice el nombre por sí solo |
| `owner`, `group_name`, `created` y las de [lo que los archivos dicen de sí mismos](#lo-que-los-archivos-dicen-de-sí-mismos) | igual, preguntados al disco solo cuando la condición los necesita | igual, preguntados solo si la consulta los usa: `GROUP BY owner`, `GROUP BY camera`. `NULL` fuera del disco de esta máquina |
| `tagged` | `NOT tagged` | igual; se muestra como 1 o 0 |
| `top` | | la carpeta de arriba: el nombre de la carpeta que está justo debajo de donde empieza la lista (la carpeta, la rama de Branch, o la raíz del árbol en Showall) y bajo la cual está el archivo, a cualquier profundidad; `.` para un archivo de esa misma carpeta de partida. `GROUP BY top` suma cada carpeta de primer nivel con todas sus subcarpetas |

[`contains('text')`](#el-texto-de-dentro-content) y [`words('a b')`](#el-texto-de-dentro-content) miran dentro de los archivos como en una condición, y pueden ir en cualquier lugar de una consulta:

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

Para las preguntas que casi todos hacen no hay que escribir SQL: **Alt+V**, luego **Q**, lista las consultas listas por lo que cada una responde. **Enter**, o la tecla que tiene al lado, ejecuta la consulta sobre la lista. **E** pone en cambio su SQL en la caja de seeK, para cambiarlo antes de ejecutar: `LIMIT 20` por `LIMIT 50`, o `365` días por `90`.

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

Hacerle preguntas a un disco en SQL es una idea antigua. A principios de los años 2000 Microsoft planeó WinFS, un almacenamiento relacional sobre NTFS construido con el motor de SQL Server, para la versión de Windows que entonces se llamaba Longhorn; se retiró de esa versión en 2004 y se canceló en 2006. El interés del autor por el tema viene de ahí. Xylem toma la parte de la idea que no necesita un sistema de archivos nuevo: los archivos se quedan donde están, y una condición SQL elige entre ellos.
