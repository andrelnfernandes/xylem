# Buscar en los archivos marcados

## Ctrl+S

Busca en todos los archivos marcados de la lista y **desmarca los que no
coinciden**, con barra de progreso y `Esc` para detener. También funciona dentro
de [archivos comprimidos](archives.md).

**¿Ctrl+S o seeK?** Ctrl+K (seeK en los marcados) con
`content LIKE '%texto%'` encuentra los mismos archivos, pero los convierte en
la lista y deja las marcas como estaban. Ctrl+S mantiene la lista y reduce
las marcas, para que el siguiente Ctrl+C o Ctrl+M actúe solo sobre los
archivos con el texto, y Ctrl+V recorre después sus coincidencias. También
busca bytes (hex), lo que seeK no hace.

En el prompt, **F2** alterna la distinción de mayúsculas y minúsculas (al
ignorarlas, también vale para las letras con acento: `AÇÃO` encuentra `ação`) y
**F4** recorre tres modos:

- **text+Unicode** (el predeterminado): cada término se busca a la vez en UTF-8,
  UTF-16 (little y big endian, con o sin BOM) y Windows-1252, en una sola
  lectura de cada archivo. Un archivo guardado por el Bloc de notas en UTF-16 se
  encuentra escribiendo la palabra como siempre.
- **text**: solo UTF-8, línea a línea, como lo lee el `contains()` de seeK.
- **hex**: pares de bytes como `4d 5a`.

### Términos, AND, OR y NOT

Se pueden combinar varios términos, como en el `contains()` de [seeK](sql.md):

| Escrito | Conserva los archivos que tienen |
|---|---|
| `invoice AND 2026` | ambos |
| `jpg OR png` | uno u otro |
| `invoice AND NOT draft` | el primero y no el segundo |
| `(jpg OR png) AND NOT thumb` | los paréntesis agrupan |
| `"tax invoice"` | el texto entre comillas, con sus espacios |
| `x'4D5A' AND x'504B'` | esos bytes, como los literales binarios de SQL |

Aquí `invoice AND 2026` conserva los mismos archivos que
`contains('invoice') AND contains('2026')` en seeK. NOT va antes que AND, y AND
antes que OR. Los operadores se escriben en mayúsculas: `salt and pepper` es un
solo término, las tres palabras tal como se escribieron, así que una búsqueda de
antes conserva su significado. Las palabras sin nada entre ellas son un solo
término; un término con paréntesis o una `"` va entre comillas (`""` dentro de
comillas es una comilla). Hasta 16 términos. La búsqueda deja de leer un archivo
en cuanto está decidido: un AND que ha fallado, un OR que ha encontrado su
término.

### Lo que text+Unicode deja a text

- Un `*` en mitad de un término coincide con cualquier cosa en la misma línea
  (`error*disk`), y un término así nunca cruza un salto de línea. En
  text+Unicode, un término con `*` se busca solo como texto (UTF-8), y el
  mensaje final lo indica.
- Al ignorar mayúsculas y minúsculas, las letras con una forma mayúscula y una
  minúscula se encuentran en ambas formas en todas las codificaciones (latina,
  griega, cirílica). Una letra como `ß`, cuya mayúscula son dos letras, se busca
  tal como se escribió, y el mensaje lo indica.
- Una coincidencia en UTF-16 solo cuenta en una posición par del archivo, y una
  en Windows-1252 solo cuando no es un trozo de una letra UTF-8 (`Ã` es el
  primer byte de `é` en UTF-8), para que un término no se encuentre por
  casualidad. Un término en una escritura cuyos bytes UTF-16 parecen ASCII
  (el chino, por ejemplo) aún puede coincidir con texto ASCII simple: **F4**
  a text, entonces, para solo UTF-8.

## Ctrl+V

Abre los archivos marcados en el [visor](viewer.md), uno tras otro: **N**ext y
**P**rev cambian de archivo (Alt+Home y Alt+End: primero y último) y **U**
desmarca el archivo actual. El término se comparte con Ctrl+S: después de un
Ctrl+S, **Space** en Ctrl+V va directamente a la siguiente coincidencia, pasando
al siguiente archivo marcado cuando se acaba el archivo actual.

Un recorrido habitual: marcar archivos (`T`, o Ctrl+T en un Branch), buscar un
término con Ctrl+S, abrir Ctrl+V y pulsar Space para recorrer las coincidencias
entre los archivos.
