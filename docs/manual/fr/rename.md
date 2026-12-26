# Renommer et renommage par lot

`R` renomme le fichier (dans l'arborescence, le répertoire) sous le curseur :
tapez le nouveau nom. Un nom qui existe déjà est refusé. Le curseur
commence avant l'extension, donc taper change le nom et garde le `.txt` ; Fin
va après elle.

**Tab**, à cette invite, met le nom tapé jusque-là dans la casse suivante :
minuscules, MAJUSCULES, Title Case, puis de nouveau (`my file.txt`,
`MY FILE.txt`, `My File.txt`). Il change la partie où se trouve le curseur :
dans le nom, le nom, et l'extension reste telle quelle ; après le point,
seulement l'extension (`photo.jpg`, `photo.JPG`). L'extension est ce qui suit
le dernier point ; un répertoire change en entier. Une
casse qui laisserait le nom tel quel est sautée. Un nouveau nom qui ne
diffère de l'ancien que par la casse est accepté sur un disque qui ne
distingue pas les deux (macOS, Windows), où il est le nom du fichier lui-même.

## Renommage par lot (Ctrl+R)

Renomme tous les fichiers marqués à l'aide d'un masque, numérotés dans l'ordre
de la liste :

- **Jokers :** `*.jpg` (change l'extension), `new_*.*`, `*_old.*`, `???.*`
  (garde ce nombre de caractères). `*.*` conserve les noms tels quels ; `*.`
  supprime l'extension.
- **Rechercher et remplacer :** `s/foo/bar/` remplace chaque `foo` par `bar` ;
  `s/foo/bar/i` ignore la casse. Sans le drapeau `r`, le texte est littéral :
  `s/./_/` remplace les points.
- **Expressions régulières :** le drapeau `r` fait de la première partie une
  expression régulière et remplace chaque correspondance :
  `s/(\d+)-(\w+)/$2-$1/r` transforme `2026-report.txt` en `report-2026.txt`.
  Dans le remplacement, `$1` ou `${1}` est un groupe, `$0` toute la
  correspondance, `${name}` un groupe nommé (`(?<name>...)`), et `$$` un signe
  dollar. `\U` et `\L` mettent ce qui suit en majuscules ou en minuscules
  jusqu'à `\E` ; `\u` et `\l` seulement le caractère suivant :
  `s/^(\w+)/\U$1/r` donne `PHOTO.jpg`. `ri` ignore aussi la casse.
  Les barres obliques séparent les parties, donc aucune partie ne peut
  contenir de `/`. Une expression invalide, ou un groupe qu'elle n'a pas, est
  refusé avant tout renommage, avec la colonne où l'expression se trompe.
- **Compteurs :** `%d`, `%02d`, `%03d`, `%04d`, `<#>`, `<01>`, `<001>`, `<0001>`
  numérotent les fichiers (1, 01, 001...) : `photo_<001>.*` donne
  `photo_001.jpg`, `photo_002.jpg`...
- **Casse :** `<lower>`, `<upper>`, `<title>` (aussi comme partie nom ou
  extension : `*.<lower>`), ou **F2** à l'invite pour faire défiler minuscules,
  MAJUSCULES et Casse De Titre sur le résultat.

Si le masque donnait le même nom à deux fichiers (ou à un fichier le nom d'un
autre fichier marqué qui garde le sien), rien n'est renommé, et le message
nomme les deux fichiers. Un résultat vide ou qui n'est pas un nom valide est
refusé aussi. Lorsqu'un nouveau nom appartient à un fichier qui doit encore être renommé, Xylem demande
confirmation avant d'écraser un fichier existant, comme dans [Copier et
Déplacer](copy-move.md).

Voir aussi : [marquage](tagging.md).
