# La fenêtre de fichiers

La fenêtre de fichiers liste les fichiers du répertoire sous le curseur de
l'arborescence, ou de toute une branche (`B`), ou de tout ce qui est lu (`S`).
**Enter** revient à l'arborescence, **Esc** aussi (sur le répertoire du fichier
sélectionné).

## Se déplacer

| Touche | Action |
|---|---|
| ↑ ↓ PgUp PgDn Home End | déplacer le curseur |
| ← → | page précédente et suivante (dans les modes en colonnes : fichier précédent et suivant) |
| Backspace | afficher les fichiers du répertoire parent |
| Shift+lettre, 0–9 | fichier suivant commençant par ce caractère |
| Space | descendre d'une ligne |

## Modes d'affichage (Alt+F)

Alt+F fait défiler **noms sur plusieurs colonnes**,
**noms et tailles en colonnes**, **détails** (une colonne avec taille, date et
permissions, le mode par défaut) et **noms longs** (une colonne, noms complets
uniquement).

Avant les noms longs viennent deux autres modes :

- **propriétaire** : taille, `utilisateur:groupe` et permissions (sous Windows, le
  propriétaire et le groupe principal du fichier ; non affiché dans les
  archives) ;
- **type** : la nature de chaque fichier, dans l'esprit de la commande `file`
  (« PNG image, 800 x 600 », « ELF 64-bit executable », « python3 script »,
  « Rust, UTF-8 text »...), d'après les premiers octets des fichiers visibles.

Dans les modes en colonnes, les fichiers se suivent de gauche à droite, ← →
avancent d'un fichier et ↑ ↓ d'une ligne ; les noms de plus de 20 caractères
sont tronqués avec `…`. Le mode initial est `file_display` dans la
[configuration](configuration.md).

## Autoview (F7)

Partage l'écran entre la liste et le contenu du fichier sélectionné, qui suit
le curseur. Les touches de la fenêtre de fichiers continuent de fonctionner (`T`
marque, par exemple) ; Shift+↑ ↓ PgUp PgDn Home End font défiler le contenu ;
`W` active ou désactive le retour à la ligne automatique, `#` les numéros de
ligne ; F7, Esc ou Enter quittent. Il affiche le premier 1 Mio de chaque fichier
(`V` affiche jusqu'à 16 Mio).

## Ouvrir des fichiers

- `V` : la [visionneuse](viewer.md) (texte ou hexadécimal, avec recherche).
- `E` : l'éditeur ([Éditer](execute.md)).
- `O` : le programme par défaut du système (`xdg-open`, `open` sur macOS : les
  images dans la visionneuse d'images, les PDF dans le lecteur PDF...), en
  arrière-plan. Ctrl+O ouvre tous les fichiers marqués. Dans une archive,
  l'entrée est d'abord extraite vers un dossier temporaire, supprimé à la
  fermeture de Xylem. Un autre programme peut être défini dans `opener`.
- `P` : lire un fichier audio ou une vidéo à l'intérieur du cadre de Xylem ;
  Alt+P, une vidéo avec tout le terminal
  ([Lecture audio et vidéo](#lecture-audio-et-vidéo)).
- Alt+F5 : ouvrir une [archive](archives.md) comme un répertoire.

## Lecture audio et vidéo

Xylem n'a pas de lecteur propre. `P` confie le fichier à un lecteur, qui
s'exécute à l'intérieur du cadre de Xylem comme un éditeur : son écran au
milieu, ses touches, et retour à la liste ou à la visionneuse quand il se
termine.

- Un fichier audio (`.mp3`, `.flac`, `.ogg`, `.opus`, `.m4a`, `.wav`, `.wma`,
  `.aac`, `.ape`, `.wv`, `.aiff`, `.mka`) va à `mpv --no-video` quand mpv est
  installé. Avec mpv, Espace met en pause, ← et → reculent et avancent, `9`
  et `0` règlent le volume, et `q` revient à Xylem.
- Une vidéo (`.mp4`, `.m4v`, `.mkv`, `.webm`, `.mov`, `.avi`, `.wmv`, `.flv`,
  `.mpg`, `.mpeg`, `.ts`, `.ogv`, `.3gp`) va à mpv avec `--vo=tct` : l'image
  dessinée dans le cadre en demi-blocs colorés, deux pixels par cellule,
  assez pour voir ce qu'est une vidéo. La ligne d'état de mpv est coupée
  (`--really-quiet`), car elle s'écrirait par-dessus l'image ; l'image montre
  le temps quand vous avancez, reculez ou mettez en pause.
- **Alt+P** lit une vidéo avec tout le terminal : Xylem laisse l'écran à mpv
  et revient quand il se termine. Dans un terminal qui dessine des images
  avec le protocole de Kitty (Kitty, Ghostty, WezTerm, avec `pictures`
  activé), mpv dessine la vraie image (`--vo=kitty`) ; dans les autres, les
  demi-blocs, plus grands. Alt+P utilise toujours mpv.
- **Ctrl+P** lit les fichiers audio et les vidéos marqués l'un après
  l'autre, dans l'ordre de la liste, avec mpv dans le cadre : sans image quand
  tous sont des morceaux, en demi-blocs quand l'un est une vidéo. `<` et `>`
  passent au fichier précédent et au suivant. Les autres fichiers marqués
  sont laissés de côté, et le message dit combien. Ctrl+P utilise toujours
  mpv, et prend jusqu'à 256 KB de chemins à la fois (30 000 octets sous
  Windows, dont la ligne de commande est plus courte).
- `[players]` dans le [fichier de configuration](configuration.md) donne à
  d'autres fichiers, ou aux mêmes, un autre lecteur pour `P` : des motifs de
  nom et une commande, le premier qui correspond l'emportant, comme dans
  `[editors]`. Le fichier est ajouté à la fin.

  ```toml
  [players]
  "*.mid *.midi" = "timidity"
  "*.mp3" = "mpg123 -C"
  ```

- Sans mpv et sans motif, `P` le dit ; `O` ouvre le fichier dans le programme
  du système.
- Seuls les fichiers du disque de cette machine sont lus : dans une archive ou
  par SSH, faites d'abord Copy.
- La commande s'exécute sans shell, et le fichier est donné par son chemin
  complet, si bien qu'un nom qui commence par `-` n'est pas lu comme une
  option. mpv reçoit aussi `--ytdl=no` et `--load-unsafe-playlists=no` après
  les options de la commande, et `--` avant le fichier : une liste de lecture
  ou un nom qui ressemble à une adresse ne lui fait rien télécharger.
- Dans la visionneuse, un fichier audio ou une vidéo s'ouvre comme une page de
  ce qu'il dit de lui-même : titre, artiste, album, année et durée (d'après
  les étiquettes des MP3, FLAC, Ogg, Opus et M4A), la taille de l'image et la
  durée d'une vidéo (d'après les MP4, M4V et MOV) et la taille du fichier.
  `P` y lance la lecture, Alt+P lit une vidéo avec tout le terminal, et `H`
  montre ses octets. Dans la vue des fichiers marqués (Ctrl+V), `P` va au
  fichier précédent, comme avant.
- Le menu du clic droit d'un fichier audio ou d'une vidéo a **Play**.

## Caractères de direction cachés

Certains caractères invisibles changent le sens d'écriture du texte, si bien qu'un nom peut paraître différent de ce qu'il est vraiment (Trojan Source, CVE-2021-42574 ; par exemple, `fatura\u{202E}fdp.sh` peut ressembler à un PDF inoffensif). Xylem ne les envoie jamais au terminal : dans le nom, ils apparaissent marqués en rouge, le pied de page avertit « Name has hidden bidirectional characters » quand le curseur est sur un tel nom, et `O` demande confirmation avant d'ouvrir, en montrant le nom avec les caractères écrits sous la forme `\u{XXXX}`.

## Le presse-papiers

`Y` ou Ctrl+Insert copie le chemin du fichier (dans l'arborescence, celui du
répertoire) dans le presse-papiers ; Ctrl+Y copie les chemins des fichiers
marqués, un par ligne ; `y` dans la visionneuse copie le chemin du fichier
consulté. Cela fonctionne via SSH et tmux (OSC 52) et conserve le presse-papiers
après la fermeture de Xylem, sous X11 et Wayland.

Alt+Y ouvre un menu des formes sous lesquelles le chemin peut être copié, chacune avec
ce qu'elle copierait ; un chiffre, ou Entrée sur la ligne, la copie :

| | Forme | Ce qui est copié |
|---|---|---|
| 1 | The whole path | ce que copie `Y` |
| 2 | The name | `report.pdf` |
| 3 | The folder | le dossier où se trouve le fichier |
| 4 | From the current folder | le chemin sous le dossier où se trouve la fenêtre : dans un Branch, `2024/report.pdf` |
| 5 | In quotes, for a shell | le chemin comme un seul argument d'une ligne de commande : `'/data/it'\''s here.txt'` |
| 6 | As a `file://` address | `file:///data/a%20b.txt`, pour un navigateur ou un document |

Avec des fichiers marqués, le menu a les mêmes formes pour eux tous sous des lettres
(`A`, `B`...) : un chemin par ligne, et entre guillemets tous sur une ligne, séparés
par des espaces, prêts à suivre une commande.

Les guillemets sont les apostrophes d'un shell Unix, entre lesquelles rien ne signifie
rien : un fichier dont le nom contient `$(...)`, un `;` ou un saut de ligne reste un
seul argument et n'exécute rien une fois collé. Sous Windows, ce sont des guillemets
doubles. Dans une fenêtre sur une autre machine, le chemin entre guillemets est celui
de là-bas, il n'y a pas d'adresse `file://`, et une forme de plus copie le chemin sur
cette machine sans `user@host:`. Dans une archive, il n'y a pas non plus d'adresse
`file://`.

## Vérifier une empreinte

`H` sur un fichier le vérifie contre une empreinte, pour savoir qu'un téléchargement
est arrivé entier et qu'il est le fichier que son éditeur a produit. Il demande
l'empreinte :

- **Collez-la** et appuyez sur Entrée. Les chiffres seuls, en majuscules ou en
  minuscules, avec une étiquette devant (`sha256:…`), ou la ligne entière d'un
  fichier de sommes conviennent tous.
- **Entrée sans rien taper** cherche un fichier de sommes à côté du fichier : un du
  fichier seul (`name.sha256`, `name.sha512`, `name.sha1`...), puis un du dossier
  (`SHA256SUMS`, `SHA512SUMS`, `CHECKSUMS`, `checksums.txt`...), et y prend la ligne
  de ce fichier.
- **Sans l'un ni l'autre**, le SHA-256 du fichier est montré et copié dans le
  presse-papiers, pour le comparer à l'œil ou le coller ailleurs.

Le type d'empreinte vient de sa longueur : SHA-256 (64 chiffres), SHA-512 (128),
SHA-384, SHA-224 et SHA-1 (40). La réponse dit `MATCHES` ou `DOES NOT MATCH`, contre
quoi, et l'empreinte qu'a le fichier. Le fichier est lu en arrière-plan : le pied de
page montre où il en est, et `Esc` l'arrête.

MD5 est refusé, et une concordance par SHA-1 vient avec un avertissement : un fichier
peut être fabriqué exprès pour avoir le MD5, ou le SHA-1, d'un autre ; ils
distinguent donc un téléchargement abîmé d'un entier, mais pas un fichier falsifié du
vrai. Un fichier de sommes ne protège qu'autant que sa provenance : téléchargé au
même endroit que le fichier, il dit que le téléchargement est entier, pas que
l'endroit était honnête.

Ce qui est collé et ce que contient un fichier de sommes sont lus comme du texte venu
de l'extérieur : seuls des chiffres hexadécimaux d'une longueur connue sont pris pour
une empreinte, les noms d'un fichier de sommes sont seulement comparés au nom du
fichier (aucun n'est ouvert ni suivi), et 4 MiB au plus en sont lus. `H` fonctionne
sur le disque de cette machine, pas sur une autre machine ni dans une archive ; là,
`sha256()` dans une [requête](sql.md) lit les fichiers.

## Autres commandes

| Touche | Action |
|---|---|
| `T` / `U` | marquer / démarquer le fichier et descendre ([marquage](tagging.md)) |
| `C` / `M` | [copier / déplacer](copy-move.md) le fichier |
| `D` ou Del | le [supprimer](delete.md) (Shift+Del : définitivement) |
| `R` | le [renommer](rename.md) ; Ctrl+R renomme les fichiers marqués avec un masque |
| `K` / `Ctrl+K` | [seeK](sql.md) : trouver des fichiers par des mots ou une condition SQL (dossier et sous-dossiers / marqués) |
| `Alt+N` | [indexer](sql.md#un-index) les mots de cette branche, ou faire le [catalogue du disque](sql.md#un-catalogue-du-disque), pour que seeK réponde instantanément |
| `A` | [permissions](attributes.md) |
| `N` | [modifier la date](attributes.md) |
| Alt+S | [trier](sort.md) |
| Ctrl+S / Ctrl+V | [rechercher dans les fichiers marqués / les voir](search.md) |
| Ctrl+B | [Batch](execute.md) : un script avec une ligne par fichier marqué |
| F5 / Ctrl+F5 | créer une [archive](archives.md) avec le fichier / les fichiers marqués |
| Alt+I | Info : détails du fichier ([informations](info.md)) |

Voir aussi : [la fenêtre d'arborescence](tree.md), [les touches en vigueur](keys.md).
