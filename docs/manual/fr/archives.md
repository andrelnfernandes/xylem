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
symboliques sont stockés en tant que liens.

Quand un fichier de ce nom existe, Xylem demande s'il faut y ajouter ou le
remplacer (`Add` / `Replace` / `No` ; voir
[Ajouter à une archive](#ajouter-à-une-archive)).
Avec Replace, l'ancien fichier reste jusqu'à ce que la nouvelle archive ait
été vérifiée, puis il est remplacé en une seule étape, en gardant ses
permissions. Si l'ancien fichier change pendant l'écriture du nouveau, il est
gardé et le nouveau est abandonné. Un dossier, un lien symbolique ou un
fichier ayant d'autres liens physiques n'est pas remplacé : le lien
deviendrait un fichier ordinaire, et les autres noms garderaient l'ancien
contenu. La même vérification protège un nom libre : si un fichier y apparaît
entre-temps, il n'est pas écrasé.

Avant que l'archive reçoive son nom, Xylem la relit depuis le disque et
compare chaque entrée avec ce qui y est entré : les mêmes noms dans le même
ordre, les mêmes tailles, le même SHA-256 du contenu (calculé pendant la
lecture de chaque fichier) et les mêmes cibles de lien. Si quelque chose
diffère, l'archive est supprimée et le message indique quelle entrée ne
correspondait pas. Le pied de page affiche cela comme « Checking the
archive » ; `Esc` l'annule aussi. Sur 760 Mo, cela a pris environ 1 seconde,
contre environ 20 secondes pour écrire un `.zip` ou un `.tar.gz`.

Un fichier qui change pendant sa lecture entre tel qu'il a été lu, et le
message le compte (« changed while being read »). Dans un TAR, dont l'en-tête
donne la taille avant les données, exactement autant d'octets entrent : un
fichier qui a grandi est coupé à la taille qu'il avait, et un fichier qui a
rétréci est complété par des zéros, pour que l'archive reste lisible. Un FIFO
ou un autre fichier spécial est laissé hors d'un ZIP, avec une erreur, au lieu
d'attendre qu'on y écrive.

### Ajouter à une archive

`Add` écrit une nouvelle archive, à côté de l'ancienne, avec d'abord les
nouveaux fichiers puis chaque entrée de l'ancienne archive, et la met à la
place de l'ancienne une fois vérifiée. L'ancienne archive n'est jamais
écrite : `Esc`, une erreur ou une vérification qui échoue la laissent octet
pour octet telle qu'elle était. Une ancienne entrée portant le nom d'un
nouveau fichier est laissée de côté, et le message la compte (« replaced by a
new file of the same name ») ; si le nouveau fichier ne peut pas être lu, rien
ne la remplace et elle est copiée.

- **ZIP** : les anciennes entrées sont copiées sans être décompressées, donc
  leur compression, leurs dates et leurs permissions restent, ainsi que les
  entrées que Xylem ne sait pas lire (chiffrées, ou compressées avec BZip2).
  Le commentaire de l'archive reste.
- **TAR** : chaque ancienne entrée est copiée telle quelle, octet par octet,
  avec ses enregistrements de nom long, PAX et sparse. Un `.tar.gz` est
  décompressé puis recompressé.
- **La vérification** compare les nouveaux fichiers comme ci-dessus. Une
  entrée ZIP copiée doit garder son nom, sa taille, son CRC-32 et sa taille
  compressée, et ses octets compressés sont lus jusqu'au bout. Une entrée TAR
  copiée doit se relire avec les mêmes octets.

L'ancienne archive peut venir de n'importe où, donc Xylem refuse d'ajouter
quand :

- son contenu n'est pas ce que dit son nom (un TAR nommé `.zip`) ;
- un ZIP contient deux entrées du même nom : l'une d'elles serait perdue ;
- une entrée TAR est un lien physique vers un nom qu'un nouveau fichier
  remplace : le lien pointerait alors vers le nouveau contenu ;
- elle contient plus de 1 000 000 d'entrées, ou un en-tête TAR a une somme de
  contrôle fausse ou un nom long ou un enregistrement PAX de plus de 1 Mio ;
- le disque a moins d'espace libre que l'ancienne archive plus les nouveaux
  fichiers.

Les entrées dont Xylem ne liste pas le nom (`..` ou un chemin absolu) sont
copiées telles quelles, et le message les compte. La nouvelle archive reçoit
les permissions de l'ancienne ; son propriétaire est l'utilisateur qui lance
Xylem, car seul root peut donner un fichier à un autre utilisateur. Une
archive ouverte avec Alt+F5 n'est pas relue après un Add : quittez-la et
rouvrez-la.

### Déplacer des fichiers dans une archive (F4)

`F4` à l'invite bascule entre copier les fichiers dans l'archive et les
déplacer : l'invite affiche alors `ARCHIVE and DELETE`. Le choix n'est pas
gardé, donc chaque F5 commence par copier. Enter demande d'abord
confirmation, avec le nombre de fichiers et leur taille.

Les originaux ne sont supprimés qu'une fois que l'archive a passé la
vérification ci-dessus et reçu son nom. Chaque fichier est alors examiné de
nouveau, et n'est supprimé que s'il a encore la taille, la date de
modification et le type (sous Unix, aussi l'inode) qu'il avait avant d'être
lu. Un fichier qui a changé, entre-temps ou depuis, reste, et le message le
compte (« kept, changed while archiving »). Un fichier qui n'a pas pu être lu
n'est pas dans l'archive, donc il n'est pas supprimé non plus. Un lien
symbolique est supprimé en tant que lien ; ce vers quoi il pointe reste. Les
dossiers devenus vides restent ; Prune les supprime.

Les fichiers vont à la corbeille quand l'option « supprimer vers la
corbeille » (F12) est active, comme avec Supprimer, et Oops les ramène.
Jusqu'à la fin de la vérification, `Esc` ou une vérification qui échoue
laissent tous les originaux en place et aucune archive ; une fois la
suppression commencée, `Esc` l'arrête et l'archive est complète. Rien
n'empêche un autre programme d'écrire dans un fichier entre ce dernier examen
et sa suppression.
