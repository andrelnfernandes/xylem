# Elegir archivos con una condición SQL

Este procedimiento lista los archivos JPG mayores de 1 MB ubicados bajo
`~/projects` y los marca, listos para Copiar, Mover o Eliminar.

## Paso a paso

1. En el árbol, coloca el cursor sobre `projects` y pulsa `K`. Se abre la caja
   de seeK, que busca en la carpeta y sus subcarpetas.
2. Escribe `ext = 'jpg' AND size > 1000000`. Los archivos que la cumplen
   aparecen mientras escribes.
3. Pulsa Enter. La ventana de archivos los lista, en Branch.
4. Pulsa Ctrl+T. Los archivos de la lista quedan marcados.

![Los cuatro pasos: K en projects, la condición escrita con los 12 archivos que encuentra, Enter y los 12 archivos marcados con Ctrl+T](../../screenshots/howto-sql-filter.gif)

El título de la ventana de archivos muestra la búsqueda: `seeK: ext = 'jpg' AND
size > 1000000 · in ~/projects and subfolders (12)`. Esc vuelve a la carpeta,
sin la búsqueda; las marcas se conservan. `K` abre la caja otra vez con la
misma condición, para cambiarla.

## Escribir la condición

La condición corresponde a lo que sigue a `WHERE` en una consulta SQL. El texto
va entre comillas simples y los números se escriben enteros.

| Para conservar | Condición |
|---|---|
| archivos modificados en la última semana | `age_days < 7` |
| archivos Markdown y de texto | `ext IN ('md', 'txt')` |
| nombres que empiezan por `report` | `name LIKE 'report%'` |
| nombres como `log-2026.txt`, por una expresión regular | `name REGEXP '^log-[0-9]{4}'` |
| archivos no marcados todavía | `NOT tagged` |
| archivos que contienen un texto | `content LIKE '%invoice%'` |

[Una condición SQL](sql.md#una-condición-sql) lista todas las columnas.

## Cuando no hace lo que esperas

- **`No column "jpg"`.** El texto se escribió sin comillas. `ext = jpg` compara
  dos columnas; `ext = 'jpg'` compara con la cadena de texto.
- **No se encuentra nada.** La caja dice qué parte de la condición no cumple
  ningún archivo, y qué deja fuera la lista (archivos ocultos, el filespec).
- **Faltan archivos esperados.** Mira la fila `Where`: Tab cambia dónde busca la
  caja (marcados, la lista, esta carpeta, carpeta y subcarpetas, el disco
  entero), y F2 elige otra carpeta.
- **`content` pide confirmación antes de ejecutarse.** Solo pregunta cuando los
  archivos que debe leer suman más de 2 GiB, o están en otra máquina.

Véase también: [Filespec](filespec.md),
[Marcas y operaciones en grupo](tagging.md),
[copiar archivos conservando las rutas](howto-copy-with-paths.md),
[encontrar archivos por palabras](howto-seek-words.md),
[usar lo que encontró seeK](howto-seek-use.md).
