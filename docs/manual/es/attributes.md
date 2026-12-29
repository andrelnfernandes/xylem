# Permisos y fechas

## Permisos (A)

`A` cambia los permisos del archivo bajo el cursor (Ctrl+A: de los archivos
marcados), en octal (`644`, `755`) o como los toma `chmod` (`u+x`, `go-w`,
`a=r`), con varios cambios separados por comas: `u=rwx,go=rx`.

- **Quién:** `u` el propietario, `g` el grupo, `o` los demás, `a` los tres.
- **Qué:** `+` añade, `-` quita, `=` fija exactamente. `r`, `w` y `x`; `X` es
  `x` solo para un directorio o para un archivo que alguien ya puede ejecutar;
  `s` es el set-user-id o el set-group-id, y `t` el sticky bit. `g=u` da al
  grupo lo que tiene el propietario.
- **Nadie nombrado** (`+x`) vale para los tres, menos lo que retiene tu umask,
  como en `chmod`: con un umask de 022, `+w` deja escribir solo al
  propietario.
- **Cada archivo parte de sus propios permisos:** `u+x` en los archivos
  marcados añade ese bit a cada uno y deja el resto de cada uno como estaba.
- **Un texto erróneo se rechaza entero**, antes de que cambie ningún archivo.
  Los enlaces simbólicos se saltan.

Las respuestas se comprobaron contra el `chmod` de GNU en Linux. Como allí,
`=` en un directorio conserva sus bits set-id salvo que se nombren.

En Windows, `A` edita los atributos R, H, S y A: `RA` deja
exactamente esos, `+H -A` activa o desactiva algunos. La lista de archivos los
muestra como `r-sa`. Véase [Windows](windows.md).

## Nueva fecha (N)

`N` cambia la fecha de modificación del archivo o directorio (Ctrl+N: de los
archivos marcados). El prompt aparece relleno con la fecha actual en tu
formato; también acepta `now` y `today`. Si solo se indica la fecha (sin
`HH:MM`), cada archivo conserva su propia hora del día. Los enlaces simbólicos
se omiten (cambiar la fecha cambiaría la del archivo al que apuntan).

La fecha ofrecida es la del reloj y aparece seleccionada: lo que escribes la
reemplaza y Backspace la borra, y una flecha, Inicio o Fin permite editarla.

El formato de fecha se configura en la página 1 de la
[configuración](configuration.md).
