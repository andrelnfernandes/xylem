# Permissions et dates

## Permissions (A)

`A` modifie les permissions du fichier sous le curseur (Ctrl+A : des fichiers
marqués), en octal (`644`, `755`) ou comme `chmod` les prend (`u+x`, `go-w`,
`a=r`), avec plusieurs changements séparés par des virgules : `u=rwx,go=rx`.

- **Qui :** `u` le propriétaire, `g` le groupe, `o` les autres, `a` les trois.
- **Quoi :** `+` ajoute, `-` retire, `=` fixe exactement. `r`, `w` et `x` ; `X`
  est `x` seulement pour un répertoire ou pour un fichier que quelqu'un peut
  déjà exécuter ; `s` est le set-user-id ou le set-group-id, et `t` le sticky
  bit. `g=u` donne au groupe ce qu'a le propriétaire.
- **Personne de nommé** (`+x`) vaut pour les trois, moins ce que retient votre
  umask, comme avec `chmod` : avec un umask de 022, `+w` ne laisse écrire que
  le propriétaire.
- **Chaque fichier part de ses propres permissions :** `u+x` sur les fichiers
  marqués ajoute ce bit à chacun et laisse le reste de chacun tel quel.
- **Un texte erroné est refusé en entier**, avant qu'aucun fichier ne change.
  Les liens symboliques sont ignorés.

Les réponses ont été vérifiées avec le `chmod` de GNU sous Linux. Comme là,
`=` sur un répertoire garde ses bits set-id sauf s'ils sont nommés.

Sous Windows, `A` modifie les attributs R, H, S et A : `RA`
définit exactement ceux-ci, `+H -A` en active ou en désactive certains. La liste
des fichiers les affiche sous la forme `r-sa`. Voir [Windows](windows.md).

## Nouvelle date (N)

`N` modifie la date de modification du fichier ou du répertoire (Ctrl+N : des
fichiers marqués). L'invite est préremplie avec la date actuelle dans votre
format ; elle accepte aussi `now` et `today`. Avec seulement la date (sans
`HH:MM`), chaque fichier conserve son heure. Les liens symboliques sont ignorés
(la date modifierait celle du fichier vers lequel ils pointent).

La date proposée est celle de l'horloge, affichée sélectionnée : ce que vous
tapez la remplace et Backspace l'efface, et une flèche, Début ou Fin permet
de la modifier.

Le format de date se règle à la page 1 de la [configuration](configuration.md).
