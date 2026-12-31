# Archives

## Ouvrir une archive (Alt+F5)

Alt+F5 dans la fenêtre de fichiers ouvre, sous forme d'arborescence et en
lecture seule :

- `.zip`, ainsi que `.jar`, `.war` et `.apk` ;
- `.7z` (les archives 7z chiffrées ne sont pas prises en charge) ;
- `.tar`, non compressé ou compressé avec gzip (`.tar.gz`, `.tgz`), xz
  (`.tar.xz`, `.txz`), bzip2 (`.tar.bz2`, `.tbz2`) ou zstd (`.tar.zst`).

Quand le nom n'indique aucun de ces formats, les 512 premiers octets
décident : un fichier qui commence comme un ZIP s'ouvre comme un ZIP, quelle
que soit son extension. Les fichiers Office et OpenDocument (`.xlsx`, `.docx`,
`.pptx`, `.odt`, `.ods`), `.epub`, `.cbz`, `.whl`, `.nupkg`, `.vsix`, `.ipa`
et `.kmz` sont des ZIP : Alt+F5 montre le XML et les images qu'ils
contiennent, et Copy les extrait. Un 7z renommé et un TAR non compressé
(`ustar` à l'octet 257) s'ouvrent de la même façon. Un TAR compressé n'est pas
deviné (un `.gz` peut contenir n'importe quoi), et un `.exe` auto-extractible
est refusé : son ZIP vient après le programme. Entrée et View ouvrent toujours
un `.xlsx` comme un tableau et un `.epub` comme un livre.

La navigation, [Filespec](filespec.md), Branch, Showall, le marquage, la
[visionneuse](viewer.md), [Ctrl+S](search.md) et [Comparer](compare.md) y
fonctionnent, et [Copier](copy-move.md) (Ctrl+C et Alt+C avec chemins également)
en extrait les fichiers. Comme dans XTreeGold et ZTreeWin, `E` extrait le
fichier, `Ctrl+E` les fichiers marqués et `Alt+E` les fichiers marqués avec
leurs chemins : ce sont les mêmes commandes que C, Ctrl+C et Alt+C, et le menu
affiche Extract à la place de Edit. Hors d'une archive, `E` est Edit. `Esc`
dans l'arborescence ferme l'archive et revient là où vous étiez.

Par sécurité, les entrées contenant `..` ou un chemin absolu sont ignorées, et
les liens symboliques présents dans les archives ne sont jamais extraits.

Un TAR compressé n'a pas d'index : l'ouvrir décompresse donc tout. Cela se passe
en arrière-plan : le pied de page montre l'avancement, `Esc` annule et le reste de
Xylem continue de répondre ; la fenêtre change à la fin. Une archive de plus de
1 000 000 d'entrées est refusée.

## Créer une archive (F5 / Ctrl+F5)

Crée une archive `.zip`, `.tar`, `.tar.gz` ou `.tgz` (selon le nom que vous
tapez) avec le fichier courant ou les fichiers marqués. L'invite s'ouvre
vide : F2 met le nom proposé (le fichier ou le dossier avec `.tar.gz`), et sur
un nom tapé F2 [choisit le dossier](picker.md). Les chemins à l'intérieur sont relatifs à la racine de la
liste, comme avec Alt+C : dans une vue Branch, les sous-dossiers sont conservés.
Une barre de progression s'affiche et `Esc` annule ; l'archive est écrite dans
un fichier temporaire et ne reçoit son nom définitif qu'à la fin. Les liens
symboliques sont stockés en tant que liens. Un fichier existant n'est pas
écrasé.
