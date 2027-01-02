# Notes de version

La version la plus récente en premier. Chaque section détaille les nouveautés,
les changements pour les utilisateurs de la version précédente et les touches
modifiées. Les notes complètes de chaque version sont disponibles sur
`https://github.com/andrelnfernandes/xylem/releases`.

## Prochaine version

**Nouveautés.**

- Des images dans plus de terminaux. Outre le protocole de Kitty (Kitty,
  Ghostty), les images, les pages de PDF, les bandes dessinées et les livres
  en pages sont dessinés avec les pixels de l'écran dans tout terminal qui
  dit avoir le protocole d'images d'iTerm2 (iTerm2, WezTerm, mintty) ou Sixel
  (Windows Terminal 1.22 ou plus récent, foot, xterm avec `-ti vt340`). Xylem
  interroge le terminal et suit sa réponse, pas son nom.
  [Images](viewer.md#images)
- `pictures` dans le fichier de configuration accepte aussi `"kitty"`,
  `"iterm2"` et `"sixel"`, pour un terminal qui en a un et ne le dit pas.
- `blocks = "sextants"` ou `"octants"` dessine l'image avec des caractères
  plus fins là où le terminal n'a pas de graphiques.
- **Alt+P** lit une vidéo avec `mpv --vo=sixel` dans un terminal avec Sixel.
- `xy --graphics` affiche ce que répond le terminal pour ses graphiques.

**Changements.**

- Une image en demi-blocs prend la moyenne de la lumière de ses pixels, non
  de leurs niveaux : une ligne fine garde son poids quand l'image est
  réduite.
- Xylem demande à tout terminal ce qu'il dessine au démarrage (avant,
  seulement à Kitty et Ghostty), et attend la réponse une seconde au plus.
  `pictures = "blocks"` ne demande rien.

## 0.12.0

**Nouveautés.**

- **K** (seeK) prend la place de `W` et de `P` : une seule boîte pour des
  mots, trouvés dans le nom ou le texte des fichiers, une condition SQL, avec
  le texte comme colonne `content` (`content LIKE '%invoice%'`), ou une requête
  entière. Les résultats apparaissent au fil de la frappe et Enter en fait la
  liste de fichiers. Elle cherche dans le dossier et ses sous-dossiers, et Tab
  change cela (ce dossier, la liste, les fichiers marqués avec Ctrl+K ou tout le disque, lu
  depuis son haut sans le lire dans l'arborescence). Elle lit le texte
  d'elle-même, ne demandant qu'au-delà de 2 Gio, par SSH et sur tout le disque,
  et quand elle ne trouve rien elle dit pourquoi : la partie de la condition
  qu'aucun fichier ne remplit, les extensions présentes, les fichiers non lus,
  les fichiers cachés et le filespec. [seeK](sql.md)
- Un catalogue du disque (F dans les index, Alt+N dans seeK) : le nom, la
  taille, les dates, le mode et le propriétaire de chaque fichier, gardés dans le cache. seeK sur
  tout le disque évalue d'abord les fichiers du catalogue, avec des résultats
  en quelques secondes, puis parcourt le disque pour mettre la réponse à jour.
  [Un catalogue du disque](sql.md#un-catalogue-du-disque)
- Alt+N est passé dans la boîte de seeK, où il ouvre les index : une ligne
  pour chaque index de mots et chaque catalogue, avec sa taille ou ses
  fichiers et sa date. W indexe le dossier où la boîte a commencé, F catalogue
  son disque, F2 choisit un autre dossier, Enter met à jour une ligne et Del
  la supprime, après confirmation. Le pied de page écrit sur quoi agissent W
  et F. L'index des mots parcourt la branche sur le disque, lue ou non. Dans
  l'arborescence et la fenêtre de fichiers, Alt+N dit où il est passé.
  [Un index](sql.md#un-index)
- Une requête entière (`SELECT` dans seeK) porte sur l'endroit choisi avec
  Tab : en plus de la liste et de ses fichiers marqués, ce dossier, dossier
  et sous-dossiers et tout le disque, lus sur le disque quand Enter
  l'exécute, sans les lire dans l'arborescence.
  `SELECT ext, count(*) FROM files GROUP BY ext` sur un disque de
  1,8 million de fichiers a pris environ une demi-minute.
  [Une requête entière](sql.md#une-requête-entière--select)
- ↑ dans seeK, sur le premier résultat, ouvre les recherches d'avant en liste,
  comme dans les boîtes de Copy, Move et Log. [Touches dans la boîte](sql.md#touches-dans-la-boîte)
- La frappe dans seeK n'attend plus un index de tout un disque : l'index est
  interrogé en arrière-plan, et seulement pour les fichiers sous la branche
  cherchée. [Un index](sql.md#un-index)
- La boîte de seeK donne à chaque chose sa propre rangée : **Where** montre les
  cinq endroits côte à côte, avec F2 pour un autre dossier ; **Text** dit qui
  répond pour le texte (● l'index pour tous les fichiers, ◐ pour certains,
  avec l'endroit où se trouvent la plupart des autres, ○ pas d'index, avec
  Alt+W pour en créer un) ; la ligne saisie commence par la façon dont elle
  est lue (`Words ▸`, `SQL ▸`, `SELECT ▸`), avec la lecture en mots simples
  en dessous, et les touches restent les mêmes. [La boîte](sql.md#la-boîte)
- **Ctrl+F** dans seeK ouvre un formulaire (mots, nom, texte, type, taille,
  date et toute condition) qui écrit la condition de la boîte au fur et à
  mesure qu'on le remplit, et retrouve ses champs à partir de ce qui est
  saisi. [Le formulaire](sql.md#le-formulaire-ctrlf)
- Ce que seeK a trouvé se lit dans la liste de fichiers : le titre commence
  par `seeK:`, ce qui a été saisi et l'endroit où l'on a cherché, une colonne
  donne le dossier de chaque fichier, **Esc** revient au dossier, et **K**
  ouvre la même recherche, comme sélectionnée. [La boîte](sql.md#la-boîte)
- **P** lit un fichier audio ou une vidéo à l'intérieur du cadre de Xylem,
  avec mpv ou le lecteur que `[players]` désigne pour le fichier, exécuté sans
  shell : un morceau avec `--no-video`, une vidéo en demi-blocs colorés
  (`--vo=tct`). **Alt+P** lit une vidéo avec tout le terminal, en images là où
  le terminal les dessine avec le protocole de Kitty. Dans la visionneuse, un
  fichier audio ou une vidéo s'ouvre comme une page de ses étiquettes, de sa
  durée, de la taille de l'image et de sa taille, où `P` le lit.
  **Ctrl+P** lit les morceaux et les vidéos marqués l'un après l'autre.
  [Lecture audio et vidéo](files.md#lecture-audio-et-vidéo)
- Les conditions et les requêtes ont les colonnes `created`, `owner` et
  `group_name`, demandées au disque seulement quand elles sont utilisées.
  Sous Windows, le propriétaire et le groupe viennent du descripteur de
  sécurité du fichier, dans seeK, dans une requête et dans le mode d'affichage
  propriétaire (Alt+F).
  [Une condition SQL](sql.md#une-condition-sql)
- Les conditions et les requêtes lisent ce que les fichiers disent
  d'eux-mêmes : `title`, `author` et `pages` des PDF, Office, EPUB, MOBI,
  FB2 et bandes dessinées ; `width` et `height` des images et des vidéos ;
  `camera` et `taken` de l'EXIF des photos ; `artist`, `album`, `year` et
  `duration` des MP3, FLAC, Ogg et M4A. Seuls les fichiers du bon type sont
  ouverts, et seulement quand la condition en a besoin.
  [Ce que les fichiers disent d'eux-mêmes](sql.md#ce-que-les-fichiers-disent-deux-mêmes)
- seeK accepte une requête entière, exécutée par SQLite sur la liste :
  `SELECT ext, sum(size) FROM files GROUP BY ext`. Le résultat s'ouvre comme
  une table, où `s` trie selon la colonne du curseur, Ctrl+T marque ses
  fichiers dans l'arborescence et Ctrl+S garde la requête sous un titre. Une
  requête a le dossier de premier niveau (`top`), le type, le propriétaire et
  le groupe de chaque fichier, regarde dans les fichiers avec `contains()`,
  `words()`, `lines()` et `sha256()` (dans une archive et par SSH aussi, où
  elle demande d'abord), et joint la liste à une table gardée dans un
  fichier : `file('owners.csv')`. Alt+V, `Q` liste 14 requêtes toutes faites
  et jusqu'à 20 des vôtres.
  [Une requête entière](sql.md#une-requête-entière--select)
- Une condition de seeK, du filtre de tables et du Batch accepte une
  expression régulière : `name REGEXP '^log-[0-9]{4}'`. La recherche de la
  visionneuse aussi, où F4 à l'invite passe par texte, regex et hex.
  [SQL](sql.md#une-condition-sql), [Rechercher](viewer.md#rechercher)
- `xy --view FICHIER` montre un fichier dans la visionneuse et revient au
  shell, comme un pager : sans cadre, si bien que la souris du terminal
  sélectionne le texte ; depuis l'entrée standard (`cmd | xy --view -`) ; en
  commençant à une ligne ou à un texte (`+120`, `+/error`) ; plusieurs
  fichiers avec `N` et `P` ; `-s` et `-tN` ; les couleurs de
  `git log --color` et le gras d'une page de `man` ; Ctrl+Z. Avec la sortie
  dans un tube ou dans un fichier, il copie les octets, comme `cat`.
  Un tableau qui arrive par le tube (CSV, TSV, JSON Lines, SQLite, Parquet,
  XLSX, ODS) s'ouvre comme tableau.
  `-F` écrit un texte qui tient à l'écran et se termine, comme `less -F`.
  Dans un texte, `2`, `4` et `8` fixent le taquet de tabulation et `0` le
  rétablit, avec V aussi.
  [Un fichier dans la visionneuse](cli.md#un-fichier-dans-la-visionneuse)
- Dans l'arborescence, Alt+G greffe une branche dans un autre dossier : un
  rename sur le même disque ; vers un autre disque, il copie la branche,
  vérifie chaque fichier et alors seulement supprime l'original.
  [Graft](tree.md#graft)
- Copy et Move disent leur vitesse et le temps qu'il reste
  (`12.0 MiB/s  1:25 left`).
  [Combien de temps il reste](copy-move.md#combien-de-temps-il-reste)
- Dans Kitty et Ghostty, un EPUB s'ouvre en pages composées comme celles
  d'un livre imprimé : dans les polices et les feuilles de style du livre,
  justifié, avec ses figures, ses tableaux et ses listes, deux pages côte à
  côte sur un écran large. `T` va au texte et en revient, et `Y` change la
  police du texte (`book_fonts`). Les lettres que ni les polices du livre ni Noto
  Serif n'ont (devanagari, arabe, chinois, japonais...) prennent une police
  du système, trouvée avec `fc-match`.
  [Un livre en pages](viewer.md#un-livre-en-pages)
- Les livres Mobipocket (`.mobi`, `.azw`, `.prc`) s'ouvrent comme un livre,
  dans le texte et en pages. [Mobipocket](viewer.md#mobipocket)
- Dans un fichier Markdown rendu, V suit les liens vers un titre du
  fichier (`#install`) et vers un autre fichier Markdown à côté
  (`setup.md#install`) : Tab et Shift+Tab en choisissent un, Entrée ou un clic
  le suit, et Retour arrière ou un clic sur `Backspace` dans le pied de page
  revient. Un lien avec un schéma, un chemin absolu ou un chemin hors du
  dossier du premier fichier ouvert n'est jamais suivi.
  [Markdown rendu](viewer.md#markdown-rendu)
- `H` sur un fichier le vérifie contre une empreinte collée ou trouvée dans
  un fichier de sommes de contrôle à côté de lui (SHA-256, SHA-512, SHA-384,
  SHA-224, SHA-1) ; sans l'une ni l'autre, il montre le SHA-256 et le copie.
  [Vérifier une empreinte](files.md#vérifier-une-empreinte)
- Alt+Y copie le chemin sous d'autres formes : le nom, le dossier, depuis le
  dossier courant, entre guillemets pour un shell, comme adresse `file://`.
  [Le presse-papiers](files.md#le-presse-papiers)
- En hex, `I` active un inspecteur de données : ce que sont les octets sous
  un curseur comme entiers, nombres à virgule flottante et dates, dans les
  deux ordres d'octets. Dans un fichier binaire, `H` après le dump montre les
  suites de texte trouvées parmi ses octets, avec leurs décalages, comme
  `strings`. [L'inspecteur de données](viewer.md#linspecteur-de-données),
  [Le texte dans un fichier binaire](viewer.md#le-texte-dans-un-fichier-binaire)
- `g` dans la visionneuse prend une partie du fichier en plus d'une ligne ou
  d'un décalage : `40%` va à 40 % du chemin, dans un texte, un arbre, en
  hexadécimal, dans le dump et dans les suites de texte, comme il le faisait
  déjà dans un livre. [La visionneuse](viewer.md)
- Info (Alt+I) compte les lignes, les mots et les caractères d'un fichier
  texte et liste les attributs étendus d'un fichier, et un `.torrent` s'ouvre
  comme un rapport de ce qu'il téléchargerait. [Informations](info.md),
  [Torrents](viewer.md#torrents)
- **Permissions** (`A`) accepte les modes symboliques de `chmod` (`u+x,go-w`,
  `a+rX`) en plus des modes octaux, sur une machine distante aussi.
  [Permissions](attributes.md#permissions-a)
- Tab dans le rename d'un fichier ou d'un répertoire change la casse du nom :
  minuscules, MAJUSCULES, Initiales En Majuscule, sur la partie où se
  trouve le curseur : le nom ou, après le point, l'extension. [Rename](rename.md)
- `xy --chooser-file FICHIER` permet à un autre programme de vous demander
  des fichiers : un éditeur, un script, ou la boîte de dialogue « ouvrir un
  fichier » des programmes graphiques, via xdg-desktop-portal-termfilechooser
  et le script que les paquets installent pour lui, `xylem-wrapper.sh`.
  Enter écrit les fichiers marqués, ou celui sous le curseur, un chemin par
  ligne ; `--chooser-nul`, `--chooser-one` et `--chooser-dir` donnent un NUL
  après chaque chemin, un seul fichier, un dossier.
  [Choisir des fichiers pour un autre programme](cli.md#choisir-des-fichiers-pour-un-autre-programme),
  [Choisir des fichiers pour un éditeur, un script ou une boîte de dialogue](howto-chooser.md)
- `xy FICHIER` ouvre le dossier du fichier avec le curseur dessus, et
  l'entrée du menu propose Xylem dans le « Ouvrir avec » d'un dossier dans un
  gestionnaire de fichiers. [Quoi ouvrir](cli.md#quoi-ouvrir)
- Sous Windows, `explorer-menu.ps1`, dans le zip, ajoute **Open with Xylem**
  au menu du clic droit de l'Explorateur, pour les dossiers, les lecteurs et
  les fichiers. [Le menu de l'Explorateur](windows.md#le-menu-de-lexplorateur)
- Trois thèmes : `tropical` (beaucoup de couleurs chaudes sur un bleu canard
  sombre), `forest` (nuances de vert) et `ocean` (nuances de bleu, du bleu
  nuit à l'azur, aucune celle de XTree). [Configuration](configuration.md)
- Sous Windows, maintenir Ctrl ou Alt affiche le menu CTRL ou ALT, dans
  Windows Terminal et dans la console classique, comme dans kitty et Ghostty.
  [Les menus](menus.md)
- Créer une archive (F5) sur un fichier qui existe demande s'il faut y
  ajouter ou le remplacer. Add écrit une nouvelle archive avec les nouveaux
  fichiers et les anciennes entrées copiées telles quelles, sans les
  décompresser ; l'ancien fichier reste jusqu'à ce que la nouvelle archive
  soit vérifiée.
  [Ajouter à une archive](archives.md#ajouter-à-une-archive)
- F4 dans créer une archive (F5) déplace les fichiers dans l'archive : une
  fois qu'elle a été relue et vérifiée, les originaux sont supprimés (vers la
  corbeille avec l'option active), sauf ceux qui ont changé depuis leur
  lecture.
  [Déplacer des fichiers dans une archive](archives.md#déplacer-des-fichiers-dans-une-archive-f4)
- Alt+F5 ouvre d'après ses premiers octets un fichier dont le nom n'indique
  aucune archive : un `.xlsx`, `.docx`, `.odt`, `.epub`, `.cbz` ou `.whl`
  est un ZIP, et un 7z ou un TAR non compressé renommé s'ouvre aussi. Entrée
  montre toujours un tableur comme un tableau.
  [Ouvrir une archive](archives.md#ouvrir-une-archive-altf5)
- Dans une archive (Alt+F5), `E`, `Ctrl+E` et `Alt+E` extraient le fichier,
  les fichiers marqués et les fichiers marqués avec leurs chemins, comme dans
  XTreeGold et ZTreeWin. [Archives](archives.md)

**Plus sûr.**

- Les images, les certificats, les exécutables et toutes les tables (feuilles
  de calcul, SQLite, Parquet) sont lus par un processus à part, comme les PDF
  l'étaient déjà ; sous Linux il s'enferme avec Landlock et seccomp avant de
  lire le fichier. Autoview ne montre SQLite, Parquet, `.ods` et `.xls` que
  là où ce processus est enfermé. [Sécurité](security.md)
- Une base SQLite ouverte dans la visionneuse est seulement lue : pas
  d'`ATTACH`, pas d'écriture, pas d'extension. La version est compilée avec
  les vérifications de dépassement, et les lecteurs passent au fuzzing deux
  fois par semaine.

**Changements.**

- `W` (Where), `Ctrl+W`, `P` (Phrase) et `Ctrl+P` n'existent plus : seeK
  (`K`, `Ctrl+K`) fait ce qu'ils faisaient. Une configuration qui lie `where`
  ou `search_box` reçoit seeK. [seeK](sql.md)
- seeK lit les fichiers texte UTF-16, comme ceux qu'enregistre le Bloc-notes,
  au lieu de les écarter comme binaires, et l'index des mots (Alt+N) reçoit
  leurs mots : un index fait avant est refait au prochain Alt+N. L'invite de
  Ctrl+S dit qu'il démarque le reste. [Ctrl+S ou seeK ?](search.md)
- Sur un montage rclone ou un partage SMB, F3, aller à un chemin, `V`,
  Autoview et Prune n'arrêtent plus les touches pendant que le réseau répond.
  [Ce qui change](cloud.md#ce-qui-change)
- Enter sur un répertoire de l'arborescence qui n'est pas encore lu le lit
  et va à ses fichiers ; il allait auparavant à une fenêtre qui disait
  `Not logged`. [Se déplacer](tree.md#se-déplacer)
- Un Norton Guide s'ouvre une entrée à la fois, dans ses couleurs, au lieu
  d'un long document. [Norton Guides](viewer.md#norton-guides)
- Dans un fichier binaire, `H` demande un appui de plus pour revenir à la vue
  dans laquelle le fichier s'est ouvert, puisque les suites de texte viennent
  après le dump.
- `E` sur un fichier binaire n'ouvre un éditeur hexadécimal qu'après que
  vous l'avez activé : `edit_binary` vaut maintenant `false` au départ, car
  un éditeur hexadécimal écrit sur les octets sans retour. La touche `I` à la
  page 1 de F12 le rétablit, et une configuration déjà enregistrée garde ce
  qu'elle avait. [Éditer](execute.md)
- L'option `pdf_sandbox` est maintenant `sandbox`, puisqu'elle enferme tous
  ces processus ; l'ancien nom est encore lu.
  [Configuration](configuration.md)
- L'entrée du menu (`xylem.desktop`) se déclare pour les dossiers : un
  bureau peut donc proposer Xylem pour ouvrir un dossier, ou en faire le
  programme par défaut ; `xdg-mime default` en remet un autre.
- Le Treespec (`\` ou `/`) s'ouvre vide, pour que ce que vous tapez ne
  s'ajoute pas à un chemin que vous n'avez pas demandé : il part du répertoire
  courant, F2 met le chemin courant dans la ligne et ↑ les précédents.
  Backspace sur une ligne vide ou juste après un `/` remonte d'un dossier.
  [Treespec](treespec.md)
- Le Filespec (`F`) s'ouvre vide aussi, donc taper `*.txt` ne donne plus
  `**.txt` ; F2 ramène le filespec courant. [Filespec](filespec.md)
- Des invites qui gênaient : New date propose la date et l'heure de
  l'horloge, que la saisie remplace et que Backspace efface ; Rename place le
  curseur avant l'extension ; Trash dans la question de suppression envoie
  aussitôt à la corbeille ; Tab complète le dossier dans Copy, Move et Log, et
  F2 ouvre l'arborescence sur le dossier tapé ; créer une archive (F5)
  s'ouvre vide, avec F2 pour le nom proposé ; V sur un lien vers un dossier
  va dans ce dossier.
- Créer une archive (F5) relit la nouvelle archive avant de lui donner son
  nom, et ne la garde que si chaque entrée a le nom, la taille, le SHA-256 et
  la cible de lien qui y sont entrés. Un fichier qui grandissait pendant son
  entrée dans un TAR rendait l'archive illisible ; désormais c'est exactement
  la taille de son en-tête qui entre, et le message indique quels fichiers ont
  changé pendant leur lecture. Un FIFO dans un ZIP n'attend plus
  indéfiniment. [Créer une archive](archives.md#créer-une-archive-f5--ctrlf5)
- Sous Windows, le terminal intégré (Alt+X) et un éditeur dans le cadre de
  Xylem n'affichaient rien : ConPTY demande où est le curseur avant d'écrire,
  et reçoit maintenant une réponse. Oops sous Windows restaure depuis la
  Corbeille (il ne trouvait pas le fichier quand l'Explorateur masque les
  extensions, comme par défaut).
- Un nom avec un emoji ou des lettres chinoises, japonaises ou coréennes
  poussait la taille, la date et les attributs de sa ligne d'une colonne
  vers la droite. Dans un tableau (CSV, tableurs, SQLite, le résultat d'une
  requête) et dans la liste de seeK, un tel nom poussait les barres entre
  les colonnes vers la droite.
- Dans la console Windows classique, dont la police n'a pas les huitièmes de
  bloc, les barres vont par moitiés au lieu d'afficher une case. Dans un
  fichier batch (`.bat`), un `%` venant d'un nom est écrit `%%`, pour que
  `cmd` ne l'expande pas.
- Sous Windows, la question de la corbeille prévient quand un chemin a 260
  caractères ou plus : la Corbeille garde l'élément mais ne peut pas le
  remettre en place, et l'Explorateur ne le dit pas. [Supprimer](delete.md)
- Un dossier ouvert sur un chemin de 260 caractères ou plus affichait `\\?\`
  devant.
- Sous Windows, `A` ne changeait pas les attributs d'un fichier dont le
  chemin a 260 caractères ou plus, et un tel fichier ne se supprimait pas
  quand il était en lecture seule.
- Avec `sort` défini dans la configuration, Xylem démarre avec le curseur sur
  le premier fichier de cet ordre.
- Un EPUB de plus de 10 000 fichiers s'ouvre ; la limite est maintenant de
  100 000, et au-delà la visionneuse le dit.
- Un démarrage supprime du cache les dossiers temporaires des exécutions qui
  se sont terminées sans supprimer le leur (pas sous Windows).
- Échap n'arrêtait pas une lecture (`*` dans l'arbre), bien que le bas de
  l'écran dise `Esc cancel`, et ce qu'on tapait dans une boîte n'apparaissait
  qu'à la fin du travail. Tout terminal Unix l'avait.

Merci à zoomosis, qui a demandé le pager et cinq de ces changements, a
trouvé et corrigé son blocage sous macOS, a fait compiler le lecteur de PDF
sous FreeBSD, et a écrit les parties (`40%`) de `g` dans la visionneuse.

## 0.11.0

**Nouveautés.**

- `V` sur une image PNG, JPEG, GIF, WebP ou BMP montre l'image. Dans Kitty et
  Ghostty, le terminal la dessine lui-même avec tous ses pixels (compressée
  pour Kitty, et pour Ghostty à partir de 1.4.0) ; ailleurs, en demi-blocs.
  `+` et `-` agrandissent et réduisent, les flèches se déplacent dans l'image,
  et un glisser à la souris montre cette partie seule. L'Autoview montre aussi
  les images (jusqu'à 8 millions de pixels et 16 Mio), et Espace parcourt les
  images marquées. **Pictures in the viewer** (F12, `pictures`) sur `blocks`
  ne demande jamais rien au terminal et utilise toujours les demi-blocs.
  [La visionneuse](viewer.md#images)
- Les livres numériques montrent leurs images, dans Kitty et Ghostty : les
  petites d'un EPUB ou d'un FictionBook dans leurs lignes, une formule dans la
  couleur du texte, les autres en figures entre les paragraphes. `A` ouvre
  l'image de la page, et `]` `[` parcourent les images du livre. **Pictures
  inside the lines and between the paragraphs** (F12, `reader_pictures`) les
  désactive. [Les images d'un livre](viewer.md#les-images-dun-livre)
- Les bandes dessinées (`.cbz`, `.cb7`, `.cbt`, solides ou non, et `.cbr` par
  un programme que vous indiquez, comme 7-Zip) se lisent comme une bande
  dessinée : une page à la fois ou deux côte à côte, comme l'album imprimé
  ouvert, `W` à la largeur de l'écran, `]` `[` case par case (trouvées par les
  gouttières), une partie choisie à la souris, une grille de 2, 4, 6 ou 8
  parties pour les pages sans cases trouvées, et Espace qui suit les cases une
  fois que vous les lisez. `M` lit un manga de droite à gauche, comme son
  `ComicInfo.xml` peut le dire ; `R` retient la page, `I` montre le rapport, et
  l'Autoview montre la couverture.
  [Bandes dessinées](viewer.md#bandes-dessinées)
- Les PDF se lisent dans la visionneuse, en Rust (hayro), sans bibliothèque en
  C : les pages comme celles d'une bande dessinée, tournées (`>` `<`), sans
  leurs marges (`X`), de nuit (`N`), deux côte à côte comme le demande le
  PDF ; la table des matières (Tab, `]` `[`), les étiquettes des pages dans
  `g`, les liens vers ses pages suivis d'un clic et jamais vers une adresse ;
  `/` dans tout son texte, le résultat marqué sur la page, et `T` le texte
  seul ; les mots de passe ; `R` ; un rapport (`I`) avec ce que le PDF pourrait
  faire et que Xylem ne fait jamais (JavaScript, programmes, fichiers à
  l'intérieur, formulaires) ; la première page dans l'Autoview. Sans les
  graphismes du terminal, un PDF s'ouvre sur son texte. [PDF](viewer.md#pdf)
- Le PDF est lu par un processus à part, avec 2 Gio de mémoire et 10 secondes
  par page, et sous Linux il s'enferme avant de lire un octet du fichier :
  Landlock lui retire tout droit sur les fichiers, et seccomp ne laisse passer
  que les appels que fait le lecteur. `pdf_sandbox = false` dans le fichier de
  configuration le désactive. [PDF](viewer.md#ce-qui-est-lu-et-les-limites)
- Dans l'arbre d'un fichier JSON, YAML ou TOML, `c` copie la valeur du nœud
  sous le curseur (un objet ou une liste en JSON), comme `k` copie son chemin,
  et un long texte en entier. La recherche trouve une ligne telle que l'écran
  la montre, comme `voted: false`.
  [JSON, YAML et TOML](viewer.md#json-yaml-et-toml)

- Sous Arch Linux, l'AUR a `xylem-bin`, le binaire statique de la release,
  maintenu par Amir Husayn Panahifar depuis la 0.8.0 : `yay -S xylem-bin`.
  Merci à lui. [Installation](start.md)

**Changements.**

- `H` dans la visionneuse va à l'hexadécimal depuis n'importe quelle autre
  vue ; dans l'hexadécimal il passe au dump, et dans le dump il revient à la
  vue où le fichier s'est ouvert. La ligne de menu nomme les autres vues du
  fichier, chacune avec sa touche. [La visionneuse](viewer.md)
- Espace sur une image n'ouvre plus l'invite de recherche : une image n'a
  rien à chercher. Parmi les fichiers marqués (Ctrl+V), Espace et `+` vont au
  fichier suivant et `-` au précédent.

## 0.10.0

**Nouveautés.**

- `E` modifie un fichier sur une machine distante (SSH ou `docker://`) : Xylem
  télécharge une copie, ouvre votre éditeur et, quand il se ferme, réécrit le
  fichier sur le serveur lui-même (propriétaire, mode, étiquette SELinux et
  liens physiques conservés), puis le relit pour vérifier. Fichiers jusqu'à
  1 Mio. Si le fichier a changé sur le serveur entre-temps, il demande avant
  d'écraser ; si l'envoi échoue, la copie est conservée et `E` propose de la
  renvoyer. `O` sur une machine distante dit maintenant qu'il a ouvert une
  copie et que les modifications restent ici.
  [Machines distantes](remote.md#modifier-un-fichier-sur-la-machine-distante),
  [pas à pas](howto-ssh-edit.md)
- `X` dans une fenêtre distante (ssh ou `docker://`) exécute la ligne sur cette
  machine, dans le dossier de la fenêtre, avec `%f`, `%t` et `%d` comme chemins
  de la machine. À la fin, les fenêtres sur cette machine relisent leurs
  dossiers.
  [Machines distantes](remote.md#exécuter-une-commande-sur-la-machine-distante)
- `J` compare le contenu de deux fichiers côte à côte, avec ce qui a changé en
  surbrillance dans chaque ligne : les deux fichiers marqués, le fichier et
  celui du même nom dans l'autre fenêtre, ou celui que vous tapez (F2 ouvre un
  sélecteur). `}` et `{` vont d'une différence à la suivante, et `S`, `Tab`,
  `O`, `W` et les touches de recherche fonctionnent comme dans la visionneuse.
  Les fichiers binaires sont comparés octet par octet. Tout est borné : la
  taille que lit la visionneuse, 3 secondes pour le diff, 1 000 000 de lignes
  par côté. [JFC](jfc.md)
- Les paquets Linux (`.deb`, `.rpm` et `.pkg.tar.*` d'Arch) s'ouvrent dans la
  visionneuse comme un rapport : ce dont ils avertissent, leurs scripts
  d'installation, les fichiers avec mode et propriétaire, et ce qui a été lu ou
  non. Rien n'est installé, extrait ni exécuté. Le Scan (Alt+V) a une nouvelle
  catégorie, Paquets, pour ceux qui ont des scripts d'installation ou des
  avertissements graves. [La visionneuse](viewer.md#paquets-linux)
- `D` dans la visionneuse montre le fichier en dump : 64 octets par ligne,
  chacun comme un caractère, après son décalage. `O` choisit la page de codes
  (CP437, CP850, 1252, 1251, KOI8-R), la recherche et `g` vont par octet, et
  `H` et `D` gardent la position en passant de l'hexadécimal au dump. Merci à
  zoomosis. [La visionneuse](viewer.md)
- Xylem signale quand il tourne en root (`ROOT` ; `ADMIN` sous Windows, en tant
  qu'Administrateur) ou dans une session SSH (`SSH machine`) : des badges à
  l'extrémité gauche de l'en-tête, des bordures de fenêtres rouges en root, et
  le badge root sur les questions qui modifient des fichiers de cette machine.
  [L'écran](screen.md)
- Le Filespec accepte des expressions régulières entre barres obliques,
  mêlées aux globs, aux dates et aux tailles : `/^report-\d{4}/`,
  `/\.jpe?g$/i`. [Filespec](filespec.md)
- Le renommage par lot (Ctrl+R) accepte des expressions régulières avec le
  drapeau `r` : `s/(\d+)-(\w+)/$2-$1/r`, avec des groupes `${name}` et `\U`,
  `\L`, `\u`, `\l` pour la casse. Sans `r`, `s/from/to/` reste littéral. Deux
  fichiers qui finiraient avec le même nom sont nommés dans le message.
  [Renommer](rename.md)
- Ctrl+S cherche chaque terme à la fois en UTF-8, UTF-16 et Windows-1252 (F4 :
  text+Unicode, text, hex), et accepte `AND`, `OR`, `NOT`, les parenthèses, les
  guillemets et `x'4D5A'`, comme le `contains()` de W :
  `invoice AND NOT draft`. [Rechercher](search.md)

**Changements.**

- Le Git diff de la visionneuse passe de `D` à Ctrl+D, car `D` est maintenant
  le dump. [Git](git.md)
- F4 affiche les menus Ctrl et Alt, comme dans ZTreeWin, et le pied de page le
  dit ; F9 fait toujours la même chose, jusqu'à ce qu'il reçoive une commande à
  lui. Merci à zoomosis, qui l'a signalé. [Les menus](menus.md)

**Corrections.**

- Sous macOS, O ouvre un fichier avec `open` quand aucun `opener` n'est défini.
  Il appelait `xdg-open`, que macOS n'a pas, et rien ne se passait. Merci à
  zoomosis, qui a testé Xylem sur un Mac. [La fenêtre de fichiers](files.md)
- Sous macOS et FreeBSD, les statistiques (`?`) montrent le système, le noyau,
  le processeur, le temps de fonctionnement, la charge et la mémoire, lus avec
  `sysctl` ; elles ne montraient guère plus que le nombre de threads.
  [Informations](info.md)
- Showall (et Branch) d'une arborescence de millions de fichiers figeait
  l'écran pendant des secondes le temps de trier la liste : environ 5 s avec
  2 000 000 de fichiers. Cela prend maintenant bien moins d'une seconde
  (0,66 s sur la même machine), dans tous les ordres de tri, et l'ordre des
  fichiers est le même qu'avant.
- La bibliothèque qui lit les tableurs (calamine 0.39) est mise à jour pour
  une alerte : un `.xls`, `.xlsb` ou `.ods` forgé pouvait faire planter Xylem
  ou lui faire prendre de la mémoire sans limite
  ([RUSTSEC-2026-0628](https://rustsec.org/advisories/RUSTSEC-2026-0628)).

## 0.9.0

**Nouveautés.**

- Les Norton Guides (`.ng`), les fichiers d'aide de DOS et de Clipper,
  s'ouvrent dans la visionneuse comme un document : les menus, puis chaque
  entrée numérotée (`§12`), avec ses liens et ses « voir aussi » renvoyant à
  ces numéros. Tab choisit un lien, Enter ou un clic le suit, Backspace revient
  en arrière. [La visionneuse](viewer.md)
- Recherche approximative (`|`) : tapez des morceaux d'un nom (`cfgxy` trouve
  `config/xylem`) et le curseur va au meilleur dossier, dans l'arborescence, ou
  fichier de la liste, dans la fenêtre de fichiers. Les résultats s'affichent à
  mesure que vous tapez, le meilleur en premier, même dans une arborescence de
  millions de dossiers. Ctrl+T marque le résultat choisi et Alt+T la liste.
  [Recherche approximative](fuzzy.md)
- [Trouver des fichiers et des dossiers](finding.md) : une page qui dit quelle
  recherche répond à quelle question.
- Livres numériques : EPUB et FictionBook (`.fb2`, `.fb2.zip`) s'ouvrent comme
  un livre à lire, dans une colonne aux paragraphes de livre imprimé : une page
  de titre, Space pour la page suivante, `]` `[` pour les chapitres, Tab pour la
  table des matières, Enter pour les notes appelées sur la page, `g 40%` pour
  une partie du livre, et le temps restant du chapitre et du livre. `I` montre
  le rapport sur le fichier : ce que le livre dit de lui-même, et s'il contient
  des scripts, des choses récupérées à l'extérieur ou des DRM. [La
  visionneuse](viewer.md#livres-numériques)
- `R` dans un livre mémorise où vous vous êtes arrêté, et le livre s'ouvre là
  la fois suivante. Si vous l'activez (page 5 de F12), Xylem conserve aussi le
  temps passé à lire chaque livre mémorisé, vos sessions et votre vitesse de
  lecture, uniquement sur votre ordinateur. [Temps de
  lecture](configuration.md#temps-de-lecture)
- F1 ouvre l'aide à la section de ce que vous faites : dans le Batch de la
  visionneuse (Ctrl+B), à « Batch dans la visionneuse », pas en haut de la page.
  Les liens vers une section d'une page de l'aide y mènent désormais.
- Xylem peut savoir qu'une nouvelle version est sortie. Au premier démarrage,
  il demande s'il peut chercher une fois par jour ; avec un oui, il ne récupère
  du site web que le numéro de la dernière version, et la ligne du haut indique
  quand une plus récente est sortie. Rien n'est téléchargé ni installé.
  [Nouvelles versions](configuration.md#nouvelles-versions)
- Vues (Alt+V) : d'autres façons de regarder la liste. Le Scan (`S`) montre ce
  qui, dans un dossier, mérite un coup d'œil avant de l'ouvrir : noms avec des
  caractères cachés ou une double extension (`fatura.pdf.exe`), fichiers setuid
  et ce que n'importe qui peut écrire, liens qui sortent du dossier ou ne
  mènent nulle part, et, lus avec les lecteurs et les limites de la visionneuse,
  exécutables sans PIE ni NX ou compressés, documents Office avec macros ou
  modèle distant, patchs qui sortent avec `..`. Enter sur une catégorie ramène
  ses fichiers dans la liste, pour Ctrl+T et le reste. La Timeline (`T`) montre
  les fichiers de la liste dans un histogramme par date, par heures, jours,
  semaines, mois ou années ; Enter sur une barre, ou une plage, ne garde que ses
  fichiers, comme une condition `W`. La Table (`L`), triée par n'importe quelle colonne avec `s`, ouvre la liste dans la
  visionneuse de tableaux, un fichier par ligne avec les colonnes de `W`, même
  une liste de millions de fichiers ; `W` y renvoie son filtre SQL à la liste.
  [Vues](views.md)

**Changements.**

- `O` dans la visionneuse passe par deux encodages de plus, Windows-1251 et
  KOI8-R (cyrillique), avant l'UTF-16.
- L'affichage Type (Alt+F) indique `EPUB ebook (ZIP)`, `FB2 ebook` et
  `FB2 ebook (ZIP)`.

**Corrections.**

- Avec Git activé, un grand dépôt sur un système de fichiers lent (`/mnt/c`
  depuis WSL, un partage réseau) figeait l'écran pendant que `git status`
  tournait, pendant des minutes. L'état est désormais lu en arrière-plan, et un
  dépôt lent est relu moins souvent. [Git](git.md)
- La bibliothèque que Xylem utilise pour les appels système (rustix 1.1.6) est
  mise à jour pour un avis concernant les attributs étendus
  ([RUSTSEC-2026-0486](https://rustsec.org/advisories/RUSTSEC-2026-0486)).

## 0.8.0

**Changement : certaines touches Alt.** Alt ne répète plus Ctrl. Il devient
l'autre version d'une commande.

| Touche | Jusqu'à 0.7 | À partir de 0.8 |
|---|---|---|
| Alt+A | Attributes des fichiers marqués | rien (Ctrl+A) |
| Alt+D | supprime les fichiers marqués | Duplicates (Ctrl+D les supprime) |
| Alt+R | renomme les fichiers marqués | Release de la branche, comme `-` (Ctrl+R les renomme) |
| Alt+T | marque tout | rien (Ctrl+T) |
| Alt+U | démarque tout | Usage (Ctrl+U démarque) |
| Alt+W | Usage | rien (Alt+U) |
| Alt+Y | Duplicates | rien (Alt+D) |

Pour conserver les anciennes touches, ajoutez-les dans `config.toml`, une à une
ou toutes :

```toml
[keys.any]
"alt+a" = "attributes_tagged"
"alt+d" = "delete_tagged"
"alt+r" = "rename_tagged"
"alt+t" = "tag_all"
"alt+u" = "untag_all"
"alt+w" = "usage"
"alt+y" = "duplicates"
```

**Changement : le pied de page.** Chaque commande fait désormais partie d'un
menu et le pied de page comporte trois lignes, ou deux sur un écran assez large
pour afficher chaque menu sur une seule ligne. Sur un écran étroit, les mots
sont raccourcis avant qu'une commande ne soit omise. Dans une archive ou sur une
machine distante, les menus ne listent que ce qui y fonctionne.
[Les menus](menus.md)

**Changement : invites.** ↑ ouvre l'historique d'une invite sous forme de liste ;
↓ ne fait plus défiler les entrées une par une. `B` dans un Branch ou Showall
revient à la liste propre du répertoire. La fenêtre de fichiers réduite occupe un
quart de la hauteur de l'écran.

**Nouveautés.**

- `W` conserve dans la liste les fichiers répondant à une condition SQL ; Ctrl+W
  filtre parmi les fichiers marqués. `contains('texte')` lit le contenu des
  fichiers et `words('texte')` consulte l'index construit avec Alt+N.
  [Une condition SQL](sql.md#une-condition-sql)
- `P` ouvre une boîte de recherche listant les fichiers selon les mots saisis.
  [La boîte de recherche](sql.md)
- Les tableaux CSV, TSV, JSON Lines, DBF et SQLite n'ont plus de limite de
  lignes dans la visionneuse. Les feuilles de calcul conservent la limite de
  50 000 lignes. [Tableaux](tables.md)
- Dans un tableau, Enter montre l'enregistrement en fiche, et `c` le copie ;
  `c` copie aussi la structure affichée par `i`. [Tableaux](tables.md)
- Un texte de plus de 16 Mio est lu à travers une fenêtre, sans limite de
  taille. [Gros fichiers](viewer.md#gros-fichiers)
- Nouvelles visionneuses : JSON, YAML et TOML en arbre repliable ; journaux
  aux couleurs de leurs niveaux, et suivi ; patchs avec un index des fichiers
  et des hunks et ce qu'il faut vérifier ; notebooks Jupyter ; documents
  Office, avec leurs macros, modèles distants et texte masqué ; exécutables
  (ELF, PE, Mach-O) et certificats et clés sous forme de rapports.
  [La visionneuse](viewer.md)
- Il se compile sur macOS (pas encore testé sur un Mac).
- Alt+L fait du répertoire sous le curseur la racine de l'arborescence.
- Dans Treespec, Ctrl+← retire le dernier dossier du chemin et Ctrl+→ le
  restaure.
- `clock_seconds` affiche les secondes sur l'horloge de l'en-tête.
- La souris, désactivée par défaut (F12, page 2, R) : la molette, les clics et
  doubles clics sur l'arborescence, les listes et les touches du bas de
  l'écran, le marquage avec le bouton du milieu, un menu sur le bouton droit
  (aussi la touche Menu et Shift+F10), et la souris transmise aux programmes du
  terminal intégré et de l'éditeur dans le cadre.
  [La souris](mouse.md)
- Ce manuel : les pages sur l'écran, les menus, les commandes de chaque menu, le
  vocabulaire et les recettes pas à pas.

## 0.7.0

**Changement : lecture (Logging).** Un répertoire n'est lu que sur demande
explicite. Déplacer le curseur sur un répertoire non lu affiche `Not logged` ;
`+` ou → le lit. Auparavant, passer dessus le lisait automatiquement.
[La fenêtre d'arborescence](tree.md)

**Changement : invites.** Log, ainsi que Copy et Move sans écran partagé,
s'ouvrent vides. ↑ liste les emplacements utilisés auparavant.

**Nouveautés.**

- Les machines distantes ne sont plus en lecture seule : Copy vers elles, Move,
  Rename, Makedir, Delete, Prune, Attributes, New date et Duplicates y
  fonctionnent. [Machines distantes (SSH)](remote.md)
- `docker://container/path` ouvre un conteneur via `docker exec`.
- Les signets peuvent être nommés et un signet sur machine distante conserve son
  adresse de connexion. F11 dans les invites Log, Copy et Move insère un signet
  dans l'invite. [Signets](bookmarks.md)
- Les dossiers montés par rclone et les partages réseau sont lus en arrière-plan ;
  l'arborescence s'affiche immédiatement.
  [Stockage cloud (rclone)](cloud.md)
- La vue Utilisation permet de marquer, supprimer, élaguer (Prune) et visualiser
  directement depuis son interface.
- Écran de démarrage, nom et version dans l'en-tête, noms de fichiers colorés
  selon le type et bordures arrondies. [Configuration](configuration.md)

## 0.6.1

Mise à jour du lecteur de feuilles de calcul (calamine 0.38) suite à l'avis de
sécurité RUSTSEC-2026-0436.

## 0.6.0

**Nouveautés.**

- La visionneuse affiche feuilles de calcul, CSV, JSON Lines, DBF, SQLite et
  Parquet comme tableaux avec filtre SQL. Une base SQLite accepte en plus une
  requête complète en lecture seule. [La visionneuse](viewer.md)
- Ctrl+B dans la visionneuse écrit un fichier depuis les enregistrements d'un
  tableau ou les lignes d'un texte : JSON, CSV, XML, HTML, gabarit ou table
  SQLite. [Batch](execute.md)
- Duplicates trouve les fichiers et dossiers identiques, sur disque local et via
  les empreintes fournies par rclone. La touche était Alt+Y ; elle devient Alt+D
  dès la 0.8. [Doublons](duplicates.md)
- Les fichiers Markdown s'ouvrent rendus dans la visionneuse. `T` affiche la
  source.
- La visionneuse filtre les lignes par expression régulière (`&`).
  [Filtrer les lignes](filter.md)
- `*` sur un dossier monté par rclone demande toute la branche en une seule
  requête.
- L'exploration d'un dépôt Git n'exécute rien défini par le dépôt, sauf si son
  dossier figure dans `git_trusted`. [Git](git.md)

## 0.5.0

**Changement.** `-` dans l'arborescence libère la branche de la mémoire ; ← ne
fait que la replier. `E` ouvre l'éditeur dans le cadre de Xylem.

**Nouveautés.**

- Mesures de sécurité pour fichiers hostiles : limites de décompression,
  contrôles des chemins extraits, blocage des caractères de contrôle vers le
  terminal. [Sécurité](security.md)
- La visionneuse replie les lignes (`W`), les numérote (`#`), saute à une ligne
  (`g`), affiche les fichiers `.gz`, `.xz`, `.zst` et `.bz2` décompressés et
  reconnaît CP437, CP850, Windows-1252 et UTF-16.
- Aide en six langues ; `L` dans l'aide permet d'en changer.
- Ctrl+S dans l'arborescence liste uniquement les fichiers marqués de tout ce qui
  a été lu.
- Graph dans le menu Git.
- Icônes Nerd Fonts, désactivées par défaut.
- Paquets `.deb` et `.rpm`.

## 0.4.0

**Nouveautés.**

- Vue Utilisation : dossiers et fichiers d'une branche ordonnés selon l'espace
  occupé. La touche était Alt+W ; elle devient Alt+U dès la 0.8.
  [Utilisation du disque](usage.md)
- Alt+K Percent affiche la part de chaque répertoire par rapport à son parent.
- Machines distantes via SSH, en lecture seule dans cette version.
  [Machines distantes (SSH)](remote.md)
- Google Drive, S3 et autres stockages via rclone.
  [Stockage cloud (rclone)](cloud.md)
- Thèmes slate, graphite, daylight et vivid.
- `[editors]` dans `config.toml` choisit l'éditeur par nom de fichier et `E`
  refuse les binaires sans éditeur configuré.
- `xy --man` affiche la page de manuel.

## 0.3.0 et versions antérieures

- 0.3.0 : aide sur F1 et page de manuel ; archives 7z, tar.xz, tar.bz2 et
  tar.zst ; modes d'affichage par propriétaire et type (Alt+F) ; affichage des
  deux fichiers lors d'un conflit de copie.
- 0.2.0 : le programme passe de xt à Xylem, et la commande à `xy`. Corbeille et
  Oops, renommage par lot avec masque et presse-papiers.
- 0.1.0 : première version, publiée sous le nom xt.
