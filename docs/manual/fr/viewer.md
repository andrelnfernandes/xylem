# La visionneuse

`V` ouvre le fichier dans la visionneuse (Autoview, F7, l'affiche à côté de la
liste). Depuis le shell, `xy --view FICHIER` ouvre la visionneuse sur un seul fichier, et `COMMANDE | xy --view -` sur ce qu'écrit une commande, sans cadre autour du texte ; les deux reviennent au shell quand la visionneuse se ferme (voir [La ligne de commande](cli.md#un-fichier-dans-la-visionneuse)). Les fichiers binaires s'ouvrent en hexadécimal. Un gros fichier sur disque n'est pas lu en entier : la visionneuse lit ce que l'écran montre à mesure qu'il avance (voir [Gros fichiers](#gros-fichiers)). Ce qui ne peut pas être lu ainsi n'affiche que son début, jusqu'à la limite de taille.
Sur un lien vers un dossier (une jonction, sous Windows), `V` va dans ce dossier.
Les feuilles de calcul, CSV, DBF, SQLite et Parquet s'ouvrent en tableau (voir [Tableaux](tables.md)).
Une image PNG, JPEG, GIF, WebP ou BMP s'ouvre comme une image (voir [Images](#images)).
Les bandes dessinées et les PDF s'ouvrent page par page (voir [Bandes dessinées](#bandes-dessinées) et [PDF](#pdf)).

| Touche | Action |
|---|---|
| ↑ ↓ PgUp PgDn Home End | faire défiler |
| ← → | faire défiler horizontalement |
| `H` | hexadécimal, depuis n'importe quelle autre vue ; `H` à nouveau passe au dump, puis, dans un fichier qui n'est pas du texte, à ses suites de texte (voir plus bas), et encore une fois revient à la vue dans laquelle le fichier s'est ouvert. La ligne de menu nomme les autres vues du fichier, chacune avec sa touche (dans un arbre : `Hex Dump Text`) ; une vue qu'aucune touche n'atteint directement d'où vous êtes est en minuscules |
| `O` | encodage suivant (UTF-8, CP850, 1252, CP437, 1251, KOI8-R, UTF-16) |
| `C` | activer ou désactiver la coloration syntaxique |
| `W` | activer ou désactiver le retour à la ligne automatique |
| `#` ou `L` | activer ou désactiver les numéros de ligne (en mode texte) |
| `2` `4` `8` | dans un texte, un taquet de tabulation toutes les tant de colonnes ; `0` revient à celui avec lequel Xylem a démarré (8, ou le `-tN` de [`xy --view`](cli.md)). Il reste pour les textes suivants, jusqu'à la fin de Xylem |
| `g` ou `:` | aller à une ligne (un décalage d'octet en hexadécimal, une ligne de la grille en mode tableau), ou à une partie du fichier : `40%` va à 40 % du chemin |
| `I` | en hexadécimal, l'[inspecteur de données](#linspecteur-de-données) : les octets sous un curseur en nombres et en dates |
| `&` | n'affiche que les lignes qui correspondent, texte simple ou regex ([filtrer les lignes](filter.md)) ; en mode tableau, le filtre SQL |
| Ctrl+B | une ligne de sortie par enregistrement ou ligne affichée ([Batch dans la visionneuse](execute.md)) |
| `E` | éditer le fichier ; de retour dans Xylem, la visionneuse affiche le nouveau contenu au même endroit (fichiers binaires uniquement avec un éditeur dans [`[editors]`](execute.md)) |
| `D` | dump : 64 octets par ligne, chacun comme un caractère d'une page de codes à un octet (`O` choisit CP437, CP850, 1252, 1251 ou KOI8-R) ; `D` à nouveau revient. `H` atteint aussi le dump, après l'hexadécimal |
| Ctrl+D | avec Git activé : ce qui a changé depuis le dernier commit, et retour ([Git](git.md)) |
| `T` | tableau ou texte, dans un fichier ouvert en tableau ; rendu ou source, dans un fichier Markdown. Depuis l'hexadécimal ou le dump, retour au tableau, à l'arbre, au document ou à l'image ; dans un fichier sans aucun d'eux, au texte |
| `U` | dans la vue des fichiers marqués (Ctrl+V) : démarquer le fichier |
| `P` | dans un fichier audio ou une vidéo : le lire à l'intérieur du cadre de Xylem ([Lecture audio et vidéo](files.md#lecture-audio-et-vidéo)) ; dans la vue des fichiers marqués (Ctrl+V) : le fichier précédent |
| Alt+P | dans une vidéo : la lire avec tout le terminal |
| `m` | marquer cet endroit ; `'` va à la marque et marque l'endroit où vous étiez, si bien que `'` de nouveau y revient : deux endroits d'un texte, à une touche l'un de l'autre. Pas dans un tableau ni dans une image |
| `y` ou Ctrl+Insert | copier le chemin du fichier dans le presse-papiers |
| Esc ou `Q` | fermer |
| `V` ou Enter | ferment aussi, étant les touches qui ouvrent la visionneuse depuis la liste ; avec `xy --view` elles ne font rien |

## Rechercher

**F** cherche depuis le début, **B** à rebours depuis la
fin, **/** (ou `S`) depuis la page courante et **\\** à rebours depuis celle-ci ;
**Space** poursuit dans la même direction, **+** et **-** choisissent la
direction. L'occurrence trouvée est mise en surbrillance. À l'invite de
recherche, **F2** active ou désactive la sensibilité à la casse (en ignorant la
casse, cela vaut aussi pour les lettres accentuées : `AÇÃO` trouve `ação`) et **F4**
passe par texte, expression régulière et hexadécimal (paires d'octets telles que `4d 5a`). Un `*`
au milieu du terme correspond à n'importe quelle suite de caractères sur la même
ligne (`error*disk`).

**Une expression régulière** trouve `INV-\d{6}` ou `ERROR .* timeout`, avec la syntaxe
du [filtre de lignes](filter.md#expressions-régulières) ; **F1** à l'invite la
montre.

- **`^` et `$`** sont le début et la fin d'une ligne, et une occurrence reste dans une
  seule ligne.
- **La casse** est ignorée tant que **F2** ne dit pas le contraire ; les accents ne
  sont pas ignorés ici.
- **Une occurrence de rien** n'en est pas une : `x*` ne trouve que là où il y a un `x`.
- **En hex et en dump** elle parcourt les octets du fichier. Pour des octets exacts il
  y a le mode hexadécimal : `.` ne correspond pas à un octet qui n'est pas de l'UTF-8
  valide.
- **Une expression incorrecte** est refusée avec la raison, et une expression qui
  prendrait plus de 4 MiB une fois compilée est `too big`.
- **Ctrl+S** (les fichiers marqués) n'a pas d'expression régulière : le même texte y
  est lu comme de simples termes.
- **Dans un fichier de plus de 16 MiB**, lu à mesure que l'écran se déplace, une
  occurrence de plus de 64 KiB peut être manquée là où deux des blocs lus se
  rejoignent.

**F3** inverse le sens de la recherche, si bien que F seul fait ce que fait B : vers l'avant depuis le début ou vers l'arrière depuis la fin.

## Ce qu'un programme a écrit pour un terminal

Un texte contenant les séquences qu'un programme écrit pour un terminal (`ls --color`, `git log --color`, une session enregistrée) ou pour une imprimante (une page de manuel) est affiché comme le terminal l'afficherait, et jamais tel qu'il est arrivé :

- **Les couleurs** (`ESC [31m`) s'affichent comme des couleurs, et leurs séquences sont retirées du texte.
- **Le gras et le souligné** s'affichent comme deux couleurs, puisqu'une ligne de la visionneuse porte une couleur et rien d'autre : le `ESC [1m` et le `ESC [4m` d'un terminal, et les lettres frappées deux fois avec un retour arrière d'une page de manuel (`N←N` est un `N` gras, `_←N` un `N` souligné). Le texte qui a sa propre couleur la garde.
- **Toute autre séquence est écartée**, puisqu'elle pourrait déplacer le curseur ou écrire dans le presse-papiers (OSC 52), et l'en-tête les compte, comme dans `[ANSI: 3 removed]`.
- **`H`** affiche toujours les octets tels qu'ils sont, et une recherche regarde le texte sans les séquences.
- **Dans un fichier de plus de 16 MiB**, lu à travers une fenêtre, les séquences s'affichent comme `·`, comme dans tout texte.

Le pied de page dit `Terminal`. Un [journal](#journaux) reçoit cela et les couleurs de ses niveaux ; un patch garde ses propres couleurs.

## Coloration syntaxique

Le code source et les scripts sont colorés dans environ 150 langages (Rust,
Python, shell, C, JavaScript, SQL, YAML, Markdown...), reconnus par leur
extension, leur nom (`Makefile`) ou leur première ligne (`#!/bin/bash`). Le
réglage par défaut est `syntax_highlight` (page 2 de la
[configuration](configuration.md)). Les couleurs restent lisibles sur l'arrière-plan
du thème actif, et seules les 20 000 premières lignes sont colorées, et aucune
ligne de plus de 10 000 caractères, afin que les très gros fichiers ne
ralentissent jamais la visionneuse.

## Markdown rendu

Les fichiers `.md` et `.markdown` s'ouvrent rendus, aussi dans Autoview, dans les archives et compressés (`x.md.gz`), et le cadre indique `RENDERED`. `T` montre la source au même endroit, et revient ; `H` passe par le rendu, l'hexadécimal et le dump.

Vous voyez les titres, le gras, l'italique, le barré, le code, les blocs de code avec coloration syntaxique (`C` la coupe), les listes imbriquées et numérotées, les listes de tâches (`[x]`), les citations, les lignes horizontales et les tableaux. Rien n'est jamais téléchargé, et un lien n'ouvre rien d'autre qu'un autre fichier Markdown à côté (ci-dessous) :

- Un lien montre sa véritable adresse à côté du texte, comme dans `sûr <https://example.com>`, pour que le texte ne se fasse pas passer pour une autre adresse.
- Une image est une ligne de texte : `[image] légende <photo.png>`.
- Un diagramme Mermaid est un bloc de code étiqueté `mermaid`.
- Le HTML et les commentaires HTML restent visibles comme texte.
- Le bloc YAML au début d'un fichier est un bloc de code étiqueté `yaml`.

Le texte tient toujours dans la fenêtre, donc `W` ne fait rien ici ; ← → atteignent les colonnes d'un tableau trop large. La recherche regarde le texte à l'écran, adresses comprises, et trouve une phrase qui continue sur la rangée suivante. `g` et `#` comptent les lignes de la source. Ctrl+B agit sur les lignes de la source, toutes. `&` passe en mode texte et y filtre.

Un fichier de plus de 8 Mio s'ouvre en source, avec un avis. Le rendu s'arrête aussi à la limite de temps (3 s, 100 ms dans Autoview) ou à sa limite de mémoire, et l'en-tête indique alors `(rendered only the start)`. Un tableau montre au plus 256 colonnes. Les caractères de contrôle apparaissent en `·`, y compris ceux écrits en entités comme `&#27;`.

**Suivre un lien.** Avec V, un lien vers un titre du même fichier (`#install`), vers un autre fichier Markdown par un chemin relatif (`setup.md`, `docs/setup.md`) ou vers les deux (`setup.md#install`) peut être suivi. **Tab** et **Shift+Tab** choisissent le suivant ou le précédent, et **Enter** suit celui qui est choisi ; sans lien choisi à l'écran, Enter ferme la visionneuse, comme avant. L'autre fichier s'ouvre dans la même visionneuse, rendu, au titre que le lien nomme, ou à son début. Un titre est nommé comme GitHub le nomme : en minuscules, les espaces en `-`, sans les autres signes de ponctuation, donc `## Setup (Linux)` est `#setup-linux`, et un deuxième titre du même nom est `#setup-linux-1`. **Backspace** revient là où vous étiez, sur jusqu'à 1 000 liens. Avec la souris activée, un clic sur un lien le suit, et un clic sur `Backspace` dans le pied de page revient en arrière ; les boutons latéraux de la souris (précédent, suivant) n'arrivent pas à Xylem. Le pied de page montre `Tab link` quand il y a des liens, `Enter follow` quand l'un est choisi à l'écran et `Backspace back` quand il y a un endroit où revenir.

Un fichier Markdown est traité comme hostile, et un lien n'ouvre, n'exécute ni ne télécharge jamais rien d'autre. Ceux-ci ne sont jamais suivis et s'affichent comme avant, leur adresse à côté du texte :

- un lien avec un schéma : `https:`, `http:`, `file:`, `mailto:`, tout autre ;
- un chemin absolu (`/etc/x.md`, `//host/x.md`, `C:/x.md`), un chemin avec `\`, `?` ou un caractère de contrôle ;
- un fichier dont le nom ne finit pas par `.md` ou `.markdown`, y compris un dont le vrai nom ne finit pas ainsi (un lien `x.md` qui est un lien symbolique vers `x.txt`) ;
- un chemin qui sort du dossier du premier fichier ouvert : par `..` au-dessus de lui ou par un lien symbolique ; c'est le vrai chemin qui compte ;
- un dossier, un périphérique ou tout ce qui n'est pas un fichier ordinaire, et un fichier de plus de 8 Mio (la limite du rendu) ou qui ne se rend pas ;
- dans une archive ou sur une machine distante, un lien vers un autre fichier : on n'y suit que les liens vers un titre du même fichier.

Un lien qui ne peut pas être suivi dit pourquoi dans l'avis, et la vue reste où elle est. Autoview (F7) ne suit aucun lien.

Markdown lui-même cache certaines choses : les définitions de liens que rien n'utilise et les cellules au-delà des colonnes de l'en-tête. Pour tout voir, `T` montre la source. L'italique et le barré dépendent du terminal et de sa police, ils ont donc aussi leur propre couleur.

## JSON, YAML et TOML

Un `.json` (aussi `.geojson`, `.har`, `.webmanifest`, et `.jsonc` et `.json5`, avec commentaires et virgule finale), un `.yaml` ou `.yml` et un `.toml` (aussi `Cargo.lock`) s'ouvrent comme un arbre qui se replie, et le cadre indique `TREE: JSON`. Un fichier minifié sur une seule ligne se lit aussi facilement qu'un autre. Un arbre de 2 000 nœuds au plus s'ouvre entièrement déplié ; un plus grand montre son premier niveau.

| Touche | Action |
|---|---|
| ↑ ↓ PgUp PgDn Home End | déplace le curseur |
| → | déplie le nœud (encore : y entre) |
| ← | replie le nœud, ou va à celui du dessus |
| `Enter` | déplie ou replie le nœud |
| `*` | déplie tout sous le nœud |
| `k` | copie le chemin du nœud : `.servers[2].name` en JSON, `servers.2.name` en YAML et TOML. Une clé avec une fin de ligne, un caractère de contrôle ou de direction du texte est mise entre guillemets, ces caractères échappés (`\n`, `\u202e`), pour que coller le chemin dans un shell n'en exécute jamais une ligne |
| `c` | copie la valeur du nœud. Un texte, un nombre ou une autre valeur simple est copié tel quel, le texte sans ses guillemets. Un objet ou une liste est copié en JSON, quel que soit le format du fichier : en YAML et TOML, une valeur que JSON ne sait pas écrire (une date, `1_000`, un alias) devient un texte, et les ancres et les tags sont laissés de côté. Un texte avec une fin de ligne, un caractère de contrôle ou de direction du texte est copié entre guillemets, ces caractères échappés. Un texte long est copié en entier : l'arbre garde ses 4 096 premiers caractères, et le fichier est relu pour le reste. Dans un objet ou une liste copiés en JSON, un texte reste coupé à 4 096 caractères, et la note le dit. Une valeur ou un nœud de plus de 1 Mio n'est pas copié |

Le pied de page montre le chemin du nœud sous le curseur. Une recherche (`F`, `B`, `/`) regarde les clés et les valeurs, y compris dans les nœuds repliés, et ouvre le chemin jusqu'à ce qu'elle trouve. Elle trouve aussi une clé avec sa valeur telles que la ligne les montre : `voted: false`, `label: "1"`. `T` montre le texte à la ligne du nœud, et revient ; `H` passe par l'arbre, l'hexadécimal et le dump. `&`, `g`, `#` et Ctrl+B agissent sur les lignes du texte.

- Un nœud replié dit ce qu'il contient : `{12 keys}`, `[340 items]`.
- Un nombre est montré tel que le fichier l'écrit : `12345678901234567890` reste ainsi, et `1_000` en TOML aussi.
- Une chaîne montre un saut de ligne comme `↵`.
- Une clé qui apparaît deux fois dans un même objet est montrée deux fois, marquée `dup key`, et l'en-tête les compte. Les programmes ne s'accordent pas sur celle des deux qui l'emporte, ce qui peut cacher une valeur lors d'une relecture.
- Une ancre YAML apparaît comme `&a1` et un alias comme `*a1` : un alias n'est jamais développé, donc un fichier fait pour se multiplier (un « billion laughs ») ne coûte pas plus que son texte. Une étiquette (`!Ref`) apparaît avant sa valeur. Plusieurs documents sont placés sous une racine, comme `document 1`, `document 2`...

Un fichier invalide, ou imbriqué sur plus de 512 niveaux, s'ouvre comme texte, et l'avis dit pourquoi et à quelle ligne. L'arbre est construit à partir du fichier entier : un fichier au-delà de la limite de lecture s'ouvre comme texte. L'arbre s'arrête aussi à 2 000 000 nœuds (environ 170 Mio de mémoire) ou quand sa construction prend trop de temps ; il ne contient alors que le début du fichier, et l'en-tête affiche `(tree of the start only)`. `T` montre toujours tout le texte.

## Notebooks Jupyter

Un `.ipynb` s'ouvre rendu, cellule par cellule, et le cadre indique `RENDERED`. En haut : le noyau, et combien de cellules il y a de chaque sorte.

- Une cellule Markdown est rendue comme un fichier Markdown.
- Une cellule de code montre `In [n]:` et son code, dans les couleurs du langage du notebook.
- Ses sorties suivent, marquées `Out [n]:` : le texte d'un flux (`stderr:` quand ce sont les erreurs), le texte d'un résultat (ou son Markdown, rendu), et une erreur avec sa trace, sans les codes ANSI de la trace.
- Une sortie image, HTML, JavaScript, SVG ou LaTeX est une ligne qui dit ce qu'elle est et sa taille, comme `[image/png, 34 KiB: not shown]`. Rien d'un notebook n'est exécuté : ni son code, ni les scripts de ses sorties, ni ses widgets.
- Une cellule raw est montrée telle quelle.

`T` montre le JSON du notebook, et `H` ses octets. Un fichier qui n'est pas un notebook que la visionneuse sait lire (JSON cassé, format inconnu) s'ouvre sur sa source, avec un avis. Le format 3 (avec worksheets) est lu aussi.

## Documents Office

Les fichiers Word (`.docx`, `.docm`, `.dotx`), texte OpenDocument (`.odt`), PowerPoint (`.pptx`, `.pptm`) et Impress (`.odp`) s'ouvrent comme un document : titres, paragraphes, listes, tableaux, gras, italique et liens, avec l'adresse réelle de chaque lien. Une présentation montre chaque diapositive sous `Slide n`, suivie des notes de l'orateur. Les notes de bas de page et les commentaires, avec leurs auteurs, viennent à la fin. Une image est une ligne, comme `[image: media/image1.png]`. Le texte d'un document n'est jamais lu comme du Markdown.

Avant le texte, un bloc dit ce que le document contient en plus, car beaucoup de cela ne se voit pas dans le programme qui l'a créé :

- qui l'a écrit, qui l'a enregistré en dernier, quand et avec quoi ;
- `Contains macros`, s'il en a. Elles ne sont jamais lues ni exécutées ;
- `Fetches from outside when it opens` : un modèle distant, un objet OLE ou un cadre qui pointent hors du fichier, avec leurs adresses. Un modèle distant est la voie par laquelle des attaques comme Follina (CVE-2022-30190) sont arrivées. Rien n'est jamais téléchargé ici ;
- les objets incorporés, par nom et taille, et le nombre d'autres liens externes ;
- les modifications suivies : le texte inséré apparaît comme `[inserted: ...]` et le texte supprimé comme `[deleted: ...]`, car ce qui a été supprimé est souvent ce qui compte ;
- le texte masqué (`[hidden: ...]`), le texte blanc et le texte d'un point (`[invisible: ...]`), et les diapositives masquées.

`H` montre les octets, et revient ; `T` dit que le document n'a pas de texte propre. Chaque partie du fichier n'est décompressée que jusqu'à une limite (64 Mio chacune, 256 Mio en tout ; 4 Mio dans l'Autoview), et l'en-tête dit quand le document a été coupé. Une partie XML avec une DTD, ou imbriquée sur plus de 256 niveaux, est refusée. Les anciens `.doc` et `.ppt` s'ouvrent en hexadécimal, comme avant.

## Livres numériques

EPUB (`.epub`, versions 2 et 3), FictionBook (`.fb2`, et `.fb2.zip` contenant un seul livre) et Mobipocket (`.mobi`, `.azw`, `.prc` ; voir [Mobipocket](#mobipocket)) s'ouvrent comme un livre à lire. Dans un terminal qui dessine les images, les images d'un livre s'affichent sur la page : une petite (une formule) dans sa ligne, une plus grande comme une figure entre les paragraphes. Ailleurs, une image est une ligne du texte, comme `[image: cover.jpg]`. `A` ouvre seule l'image de la page (voir [les images d'un livre](#les-images-dun-livre)).

**Le livre.** Il s'ouvre sur une page de titre : le titre, l'auteur, qui l'a publié et quand, combien de chapitres et de mots il compte, et ce dont le rapport avertit, s'il y a lieu. Le texte est une colonne au milieu de la fenêtre (70 cellules par défaut), avec les paragraphes en retrait comme dans un livre imprimé et le titre de chaque chapitre centré sous un ornement. Une séparation entre scènes (`* * *`) est dessinée comme telle. Le pied de page indique le chapitre où vous êtes, où vous en êtes dans le livre, et le temps restant dans le chapitre et dans le livre.

| Touche | Action |
|---|---|
| Space, PgDn | la page suivante (PgUp la précédente) |
| `]` `[` | le chapitre suivant ou précédent |
| Tab | la table des matières : ↑↓ choisissent, des lettres réduisent la liste, Enter y va, Esc ferme ; Backspace revient ensuite là où vous étiez |
| Enter | les notes appelées sur la page, dans un cadre : ↑↓ le font défiler, toute autre touche le ferme |
| `A` | l'image de la page, en tant qu'image ; Esc revient au livre |
| `g` | aller à une ligne, ou à une partie du livre : `40%` |
| `R` | mémoriser où le livre s'est arrêté ; `R` à nouveau oublie le livre |
| `I` | le rapport sur le fichier, et retour au livre |
| `Z` | le texte seul, sans le cadre ni le pied de page ; Esc revient |
| `/` `\` | chercher en avant ou en arrière ; `+` et `-` vont à la correspondance suivante ou précédente (ici, Space tourne la page) |
| `J` | les paragraphes qu'une conversion a coupés en deux, réunis (activé à l'ouverture du livre) ; à nouveau, tels que le livre les a |
| `T` | le livre en pages, dans un terminal qui dessine les images (voir [Un livre en pages](#un-livre-en-pages)) |
| `H` | les octets, et retour |
| Esc | fermer |

Les notes d'un livre (un `aside` EPUB de type footnote, le corps `notes` d'un FB2) ne sont pas dans le texte : chaque appel est un exposant (`¹`), et Enter montre les notes appelées sur la page. Un livre Mobipocket ne garde pas ses notes à part : un appel y mène à un paragraphe du texte, et Enter montre ce paragraphe. Dans le rapport, elles sont là où le livre les place.

### Un livre en pages

Dans un terminal qui dessine les images, `V` sur un EPUB ou un livre Mobipocket l'ouvre en pages, composées comme un livre imprimé : dans ses propres polices et avec ses propres feuilles de style (un livre Mobipocket n'a ni les unes ni les autres : il est composé dans celles de Xylem, avec l'alignement, les retraits et les tailles que son texte demande), les lignes justifiées comme le livre le demande, ses figures, tableaux et listes à leur place. `T` passe au texte décrit plus haut et revient, au même endroit. Un FictionBook, un livre dans un fichier compressé ou dans une archive, et l'Autoview restent en texte.

| Touche | Ce qu'elle fait |
|---|---|
| Space, PgDn, → | la page suivante (PgUp, ← la précédente) |
| Home, End | la première et la dernière page |
| Tab, `]` `[` | la table des matières, et le chapitre suivant et le précédent, comme dans un PDF |
| `/` `\`, `}` `{` | chercher en avant et en arrière depuis la page à l'écran, et l'occurrence suivante et la précédente |
| un clic sur l'appel d'une note | la note, dans un cadre sur la page |
| Enter | les notes appelées sur les pages à l'écran |
| un clic sur un lien | la page où il mène ; Backspace revient |
| `+` `-` `0` | caractères plus grands, plus petits, et retour à la taille du texte du terminal |
| `Y` | les polices du livre, Noto Serif et les polices de `book_fonts`, tour à tour |
| `J` | les paragraphes qu'une conversion a coupés en deux, réunis ; à nouveau, tels que le livre les a |
| `N` | nuit : les couleurs inversées |
| `T` | le texte ; à nouveau, les pages |
| `R`, `I` | mémoriser où le livre s'est arrêté, et le rapport, comme dans le texte |
| Esc | fermer |

**La page.** Les caractères ont la hauteur d'une cellule du terminal, multipliée par les pas de `+` et `-` (15 % chacun, de 50 % à 300 %). Les marges font deux fois la taille des caractères, au plus un huitième de la page. Quand la visionneuse est plus large que haute, deux pages s'affichent côte à côte (**Two pages side by side in comics**, `reader_spread`) ; une page seule n'est jamais plus large que les quatre cinquièmes de sa hauteur. Les pages sont recomposées pour une autre taille de la visionneuse, une autre taille de caractères, `Y` ou `J`, et la page à l'écran devient celle qui a le même endroit du livre. `R` garde l'endroit comme le texte le garde : un livre mémorisé en pages s'ouvre dans le texte au même endroit, et inversement.

**Ce qui est composé.** Le CSS du livre (les sélecteurs de CSS 2.1 et les propriétés des caractères, de l'alignement, des retraits, des marges, du `padding`, des sauts de page, des marqueurs de liste et le `float` des images), après la feuille propre à Xylem pour le HTML :

- **Polices :** celles de `@font-face`, TTF, OTF, WOFF et WOFF2, obfusquées comprises. Une famille que le livre n'apporte pas est Noto Serif, intégrée à Xylem : aucune police du système n'est lue pour un livre, qui s'affiche donc de la même façon sur toute machine et par SSH.
- **Images :** une figure est centrée entre les paragraphes, une petite image va dans sa ligne, et une image avec `float` va sur son côté, les lignes autour. La taille vient des pixels de l'image, ou de `width` et `height` du CSS ou de l'élément ; jamais plus large que la colonne ni plus haute que la page.
- **Listes :** le marqueur est suspendu à gauche de la première ligne de l'élément : `disc`, `circle`, `square`, chiffres, lettres, chiffres romains et grecs, ou aucun, selon `list-style-type` ou l'attribut `type` ; `start` et `value` sont lus.
- **Tableaux :** chaque colonne aussi large que son contenu le demande, répartie comme dans un navigateur quand le tableau est plus large que la page ; `colspan`, `rowspan` et `align` sont lus. Une ligne du tableau n'est jamais coupée entre deux pages. Une ligne d'une seule cellule (les tableaux qu'une conversion utilise pour mettre la page en forme) est composée comme des paragraphes. Les bordures et les fonds ne sont pas dessinés.
- **Traits d'union :** une ligne que le livre permet de couper dans un mot (un trait d'union conditionnel, `&shy;`) se termine par un trait d'union, et sa place est réservée. Xylem ne coupe aucun mot de lui-même.
- **Paragraphes réunis :** un livre converti depuis un PDF coupe souvent un paragraphe là où finissait une page du PDF. Deux paragraphes du même élément et de la même classe, d'au moins 150 caractères à eux deux, le premier ne finissant pas par `.` `!` `?` `:` ou `…` et le second commençant par une minuscule, sont réunis, en pages et dans le texte. `J` le désactive ; le pied de page dit combien ont été réunis.

**`Y`, la police.** L'option `book_fonts`, seulement dans le [fichier de configuration](configuration.md#le-fichier-de-configuration), liste des polices pour lire le livre : des noms de familles, trouvés avec `fc-match` (Linux et les BSD), ou des chemins de fichiers `.ttf`, `.otf` et `.ttc`, au plus 16 (`book_fonts = ["Literata", "~/fonts/Inter.ttf"]`). `Y` passe par les polices du livre, par Noto Serif et par chaque police qui a pu être lue, et le pied de page la nomme. Un nom que `fc-match` ne trouve pas, ou un fichier qui n'est pas une police, est laissé de côté, et le pied de page dit `not found`. Par SSH, ce sont les polices du serveur.

**Autres écritures.** Noto Serif a les lettres latines, grecques et cyrilliques. Quand un livre a des lettres que ni ses propres polices ni Noto Serif n'ont (devanagari, arabe, hébreu, thaï, chinois, japonais, coréen et ainsi de suite, dans un livre qui n'apporte pas de police pour elles, comme un livre Mobipocket n'en apporte jamais), Xylem demande à `fc-match` une police du système qui a la plus utilisée d'entre elles, l'envoie au processus du livre et redemande, jusqu'à 24 polices de 32 Mio chacune et 96 Mio en tout. Une telle police ne sert qu'aux lettres qui manquent aux autres : le reste du livre est composé comme avant, et un livre qui a une police pour chaque lettre ne lit aucune police du système. La note de `Y` dit combien ont été prises. Là où il n'y a pas de `fc-match` (Windows, macOS) ou pas de police pour une écriture, ces lettres apparaissent comme des cases vides et le pied de page dit `Some letters of this book have no font on this system` ; `T` montre le texte, que le terminal dessine avec ses propres polices.

**La recherche, les notes et les liens** sont ceux d'un PDF : l'occurrence est marquée sur la page, et la recherche ne fait pas le tour du livre. Les notes ne sont pas composées dans les pages : un clic sur un appel montre sa note, et Enter les notes appelées à l'écran. Un lien vers une autre partie du livre y mène ; une adresse sur internet est seulement montrée (`Xylem opens no address`).

**Enfermé.** Le livre est lu, composé et dessiné par un processus à lui, enfermé sous Linux comme celui du PDF (voir [Ce qui est lu, et les limites](#ce-qui-est-lu-et-les-limites)) : il lit le livre et les polices qu'on lui envoie, et renvoie les pages ; tout autre appel l'arrête. Les polices de `book_fonts`, et celles du système prises pour d'autres écritures, sont lues par la visionneuse comme des octets, sans regarder dedans, et interprétées seulement dans ce processus. Les polices d'un livre sont lues dans des plafonds : 64 polices, 16 Mio chacune décompressée et 64 Mio en tout ; le flux d'un WOFF2 n'est lu que jusqu'à la taille qu'il déclare. Si le processus s'arrête, la visionneuse le relance à la même page, jusqu'à trois fois, puis revient au texte, la raison dans le pied de page.

**Pas encore :** un FictionBook en pages, la coupure des mots par dictionnaire, les bordures et les fonds des tableaux, un texte placé sur un côté avec `float`, et un lien sur une image.

### Les images d'un livre

**Sur la page.** Dans un terminal qui dessine les images (où `V` dessine les [images](#images) avec les graphismes du terminal), le livre montre ses images là où il les a, dans un EPUB, dans un FictionBook et dans un livre Mobipocket de la même façon :

- **une petite image** (jusqu'à 48 pixels de haut, comme les formules d'un livre technique) va dans sa ligne, de la hauteur de la ligne, entre les mots qui l'entourent. Une image d'encre sombre sur fond clair, sans couleur, est dessinée dans la couleur du texte, de sorte qu'une formule se lit comme les mots dans n'importe quel thème ;
- **une image plus grande** est une figure, un bloc à part entre les paragraphes, proportionnée au texte et jamais plus large que la colonne ni plus haute que l'écran. Quand la page défile, les lignes de la figure qui sont à l'écran s'affichent. Une figure dans un titre, dans un lien ou en gras sort en un bloc à part après lui ; une figure dans une cellule de tableau (dans un EPUB) sort avant le tableau. Dans le texte d'un élément de liste, ou dans une cellule d'un tableau FictionBook, elle reste une ligne.

La taille de chaque image vient de ses propres premiers octets (64 Kio au plus), jamais de ce que dit le livre : une image dont la taille ne peut être lue reste une ligne. Le terminal garde au plus 64 de ces images (32 Mio) à la fois, et celles décodées en mémoire occupent au plus 64 Mio ; celles qui n'ont pas été vues depuis le plus longtemps partent les premières. Dans l'Autoview, dans tmux, dans les autres terminaux, et avec **Pictures inside the lines** désactivé (**H** à la page 5 de F12, `reader_pictures = false` dans le fichier), le livre est du texte et chaque image une ligne, comme avant ; `A` ouvre chacune dans tous les cas.

**Seule.** `A` ouvre la première image dont la ligne est sur la page. Elle prend la place du texte et s'affiche comme toute [image](#images) : entière, dessinée par le terminal dans un terminal qui dessine les images et en demi-blocs ailleurs. L'en-tête nomme la partie du livre qu'elle est (`book.epub: OEBPS/images/fig1.png` ; dans un FictionBook, l'id du fichier incorporé, comme `book.fb2: cover.jpg` ; dans un livre Mobipocket, le numéro de son enregistrement, comme `book.mobi: 214`), et le pied de page indique son format, sa taille et quelle image du livre elle est : `PNG 800 x 600, RGBA  ·  3 of 12`.

| Touche | Action |
|---|---|
| `]` `[`, Space | l'image suivante ou précédente du livre, dans l'ordre du texte ; une image qui ne peut être affichée est sautée |
| `+` `-` `0` `1`, flèches, PgUp, PgDn | agrandir, réduire et parcourir l'image, comme pour toute image |
| Esc | retour au livre, là où il était |

Dans le rapport (`I`), Tab s'arrête aussi à la ligne de chaque image, et Enter l'ouvre.

- **Rien n'est récupéré.** Une image dont l'adresse est sur internet n'est jamais demandée : la note indique `This picture is on the internet: not fetched`, et le rapport les compte (`Images: 12 (2 from outside, not fetched)`). Une adresse n'est jamais prise que comme le nom d'une partie du livre lui-même.
- **Ce qui identifie une image,** ce sont ses premiers octets, jamais son nom ni ce que le livre en dit. Une partie qui n'est pas une image PNG, JPEG, GIF, WebP ou BMP n'est pas affichée (`Not a picture Xylem reads`) : un dessin SVG, ou une image qu'un livre avec DRM garde chiffrée.
- **Limites :** une partie est lue entière ou pas du tout, dans la limite d'une partie de livre (64 Mio), et décodée dans les limites de `V` pour les images (64 millions de pixels). Une seule image est en mémoire à la fois. Un FictionBook garde ses images sous forme de texte dans son unique fichier (base64) : le fichier est relu pour chaque image, et une image au-delà de la partie du livre qui est lue n'est pas affichée. Un livre Mobipocket garde chaque image comme un enregistrement de son fichier, qui est lui aussi relu pour chacune.
- **Pendant la lecture,** le livre reste à l'écran ; Esc reste alors dans le livre.
- Une image écrite dans la page elle-même (`data:`) reste une ligne. Un livre de plus de 10 000 images n'ouvre que les 10 000 premières.
- Les octets (`H`, `D`) sont ceux du livre, ils ne sont donc pas proposés sur une image : d'abord Esc.

**Mémoriser où vous vous êtes arrêté.** `R` mémorise le livre : quand vous le fermez, Xylem conserve le chapitre et la ligne où vous étiez, et la fois suivante le livre s'ouvre là, en disant `Back at chapter 7 (R forgets this book)`. Le pied de page d'un livre mémorisé commence par `[R]`. Le livre est reconnu par ce qu'il dit être (son identifiant) et sa taille, pas par son nom : un livre déplacé ou renommé est donc toujours reconnu, et un autre fichier du même nom est un autre livre. `R` à nouveau oublie le livre et supprime ce qui en était conservé. Un livre sur lequel vous n'avez jamais appuyé sur `R` ne laisse rien derrière lui.

**Le temps passé à lire** est conservé pour les livres mémorisés avec `R`, si vous l'activez (**E** à la page 5 de la [configuration](configuration.md#temps-de-lecture)). La page de titre et le rapport disent alors depuis combien de temps vous lisez le livre, en combien de sessions, jusqu'où vous êtes allé et depuis quand ; le rapport liste les sessions. Le pied de page montre le temps de cette session.

**Le rapport** (`I`) montre ce qu'est le fichier avant le texte : ce que le livre dit de lui-même (titre, auteurs, éditeur, langue, date, identifiant, sujets, série, le programme qui l'a créé), et ce qu'il contient en plus de son texte, car un livre venu de n'importe où est un fichier venu de n'importe où :

- les scripts : éléments `<script>`, `onload` et les autres attributs d'événement, liens `javascript:`, et les parties qu'un EPUB déclare scriptées. Ils ne sont jamais exécutés ; une liseuse qui exécute les scripts le ferait ;
- ce qu'une liseuse irait chercher à l'extérieur à l'ouverture du livre : images, feuilles de style, polices et cadres avec une adresse sur internet, listés. Les récupérer apprend à qui se trouve là-bas que le livre a été ouvert, et d'où. Rien n'est récupéré ici ;
- formulaires, cadres et objets incorporés, comptés, et le nombre de liens vers l'extérieur ;
- DRM : un EPUB dont les chapitres sont chiffrés dit par quoi (Adobe ADEPT, Readium LCP, Apple FairPlay) et ne peut pas être lu. Un livre Mobipocket avec DRM le dit, et montre ce qu'il dit de lui-même et rien de son texte. Les polices obscurcies, courantes dans les livres vendus sans DRM, sont seulement comptées ;
- dans un EPUB, les parties que le paquet liste mais que le fichier n'a pas, celles qu'il a mais ne liste pas, et les adresses qui sortent du paquet ;
- dans un FB2, les fichiers incorporés (leur nombre, leurs types et leur taille), décodés seulement quand `A` en ouvre un comme image, et un encodage déclaré que Xylem ne connaît pas ;
- dans un livre Mobipocket, les images qu'il contient (leur nombre, leurs types et leur taille), la façon dont son texte est compressé, et une page de codes que Xylem ne connaît pas (le texte est alors lu en UTF-8).

Viennent ensuite la table des matières, sous forme de liens (Tab et Enter les suivent), et le texte entier, avec les notes là où le livre les place.

**Réglages** (page 5 de la [configuration](configuration.md)) : la largeur de la colonne (ou la fenêtre entière), paragraphes en retrait et accolés ou séparés par une ligne vide, texte justifié, la vitesse de lecture avec laquelle le temps restant est calculé, et les images sur la page. Avec Nerd Fonts activé (**M** à la page 2), les ornements sont des feuilles, la barre de progression est dessinée avec les glyphes de la police, et le pied de page et la table des matières reçoivent des icônes.

**Ce qui est lu.** Un FB2 est lu dans l'encodage qu'il déclare (UTF-8, UTF-16, Windows-1251, KOI8-R et les autres de `O`), et `T` montre son XML. Un EPUB est un ZIP : chaque partie n'est décompressée que jusqu'à une limite (64 Mio chacune, 256 Mio en tout ; 4 Mio dans l'Autoview, qui indique `V shows it as a book` quand un livre est plus gros), un FB2 est lu jusqu'à 64 Mio, et le rapport dit quand seul le début du livre a été lu. Aucune DTD n'est jamais lue ni récupérée, un XML avec ses propres entités est refusé, le texte n'est jamais traité comme du Markdown, et les adresses d'un livre ne sont prises que comme noms de ses propres parties, jamais comme chemins sur le disque. Les bandes dessinées et les PDF ont leurs propres sections : [Bandes dessinées](#bandes-dessinées) et [PDF](#pdf).

### Mobipocket

Un livre Mobipocket (`.mobi`, `.azw`, `.prc` : l'ancien format du Kindle) s'ouvre comme les autres livres, avec la page de titre, le rapport, la table des matières, `R` et le temps de lecture. Ce qui le fait reconnaître, c'est son nom et ses premiers octets (une base de données Palm de type `BOOKMOBI`) ; un `.prc` qui est un programme Palm reste des octets.

- **Les chapitres** sont ce que le livre met entre ses sauts de page ; un saut de page que rien ne suit ne fait pas un chapitre. Un chapitre porte le nom du titre par lequel il commence ; sinon, celui de la ligne de la table des matières qui mène à son début ; sinon, celui de sa première ligne, quand elle est courte et mise en valeur (en gras, centrée ou en grands caractères), comme les livres faits avec un traitement de texte ont leurs titres ; sinon, `Chapter 7`.
- **La table des matières** est celle du livre lui-même, quand il dit où elle se trouve : chaque ligne qui est un lien devient une entrée, et une liste dans une liste est un niveau plus profond. Une page de moins de trois liens n'est pas prise pour une table des matières. Un livre sans cette page reçoit la liste de ses chapitres.
- **Les liens** de ce format nomment un octet du texte, pas un endroit portant un nom. Chacun mène à la ligne où se trouve cet octet : le titre, quand il en désigne un, sinon le paragraphe qui commence là.
- **Le texte** est lu en Windows-1252 ou en UTF-8, selon ce que dit le livre, brut ou avec la compression PalmDOC, jusqu'à 64 MiB (4 MiB dans l'Autoview). C'est du HTML d'un type ancien, lu comme le ferait un navigateur : rien n'a besoin d'être fermé, et rien n'y est exécuté ni récupéré.
- **`T`** passe des pages au texte et revient là où le livre est en pages ; ailleurs il n'a rien à montrer, puisque le fichier n'est pas du texte ; `H` montre ses octets. `J` (joindre les paragraphes coupés) n'est pas proposé.

**N'est pas lu**, et c'est dit sur la page de titre et dans le rapport, avec ce que le livre dit de lui-même (titre, auteur, éditeur) :

- un livre avec DRM, ce qui est le cas de la plupart de ceux qui sont achetés ;
- un texte compressé avec HUFF/CDIC, qu'utilisent certains livres faits pour la vente ;
- un livre qui n'est qu'en Kindle Format 8 (`.azw3`). Un fichier qui contient une ancienne copie et une copie en Kindle Format 8 est lu depuis l'ancienne copie, et le rapport le dit.

**Le fichier est hostile**, comme tout autre. Le format n'est connu que par ce que des gens ont trouvé en démontant des livres, si bien que chaque position et chaque taille que donne le fichier est vérifiée par rapport au fichier avant d'être utilisée : un enregistrement qui commencerait hors du fichier, ou avant la liste des enregistrements, n'est pas lu ; ce qui est décompressé ne dépasse jamais la limite du texte, quoi que prétende le livre ; une copie dans le texte compressé ne remonte jamais avant son propre enregistrement ; et la limite de temps de la visionneuse arrête un livre qui prend trop de temps. Une image est un enregistrement situé après le texte et aucun autre, affiché seulement si ses premiers octets sont ceux d'une image.

## Norton Guides

Un Norton Guide ou un guide Expert Help (`.ng`), l'aide hypertexte de DOS et de Clipper, s'ouvre un écran à la fois, comme le faisait son lecteur. Un fichier doit avoir à la fois le nom `.ng` et la signature du guide ; tout autre fichier s'ouvre comme avant.

- **Le premier écran :** le titre et les crédits du guide, ce qui l'a créé, et ses menus, chaque élément étant un lien.
- **Une entrée :** une seule à l'écran, sous le chemin qui y mène (`Language › Classes › TBrowse`). Une entrée de liste montre ses lignes, chacune un lien ; une entrée de texte montre son texte avec la mise en page du guide, puis ses liens « voir aussi ». Un lien qui ne mène nulle part indique `(broken link)`.

**Le parcourir.** Le premier lien d'un écran est choisi. **Tab** et **Shift+Tab** choisissent le suivant ou le précédent ; **Enter** va à l'entrée vers laquelle il mène. **]** et **[** vont à l'entrée suivante et à la précédente (celles que l'entrée nomme, sinon ses voisines dans le fichier). **Backspace** revient là où vous étiez, sur jusqu'à 1 000 écrans ; quand il n'y a nulle part où revenir, il remonte, à la liste sous laquelle se trouve l'entrée puis au premier écran. Avec la souris activée, un clic sur un lien le suit, et un clic sur `Backspace` dans le pied de page revient en arrière. Dans un guide, Enter ne ferme jamais la visionneuse : c'est Esc qui le fait. Le pied de page dit où vous êtes : `Entry 25 of 59`.

**Rechercher.** Une recherche (`/`) parcourt le guide entier : quand il n'y a plus rien à l'écran, elle continue par les autres écrans, dans l'ordre, et montre le premier qui le contient. Depuis le début ou la fin, elle commence au premier ou au dernier écran. Backspace revient là où la recherche a commencé.

**Son aspect.** Le gras, le souligné et l'inverse sont ceux du terminal. Les couleurs DOS d'un guide ne sont pas envoyées au terminal : chacune devient la couleur du thème qui correspond à sa teinte (vert, cyan, rouge, magenta, jaune), en gras quand elle est claire ; un texte sur un fond coloré est en inverse dans cette couleur. Les lignes d'un menu et d'une liste ont l'aspect que le guide leur a donné, et celle qui est choisie est mise en évidence. Les caractères du guide sont en page de code 437, avec les glyphes que DOS dessinait pour les octets 1 à 31 (`☺ ♥ ► ▲`) ; rien dans un guide n'atteint le terminal comme caractère de contrôle.

Un guide est un réseau de décalages qui pourraient mentir : chacun est vérifié par rapport au fichier, chaque compte par rapport à son propre enregistrement, et les espaces auxquels une ligne s'étend ont une limite. Ce qui ne va pas dans un guide est listé sur son premier écran, sous « Problems in this guide », et le reste s'affiche quand même. Un guide est lu en entier, jusqu'à 64 Mio ; `H` montre les octets.

Le format est connu grâce à Dave Pearson, qui l'a décrypté dans les années 1990 et garde les Norton Guides lisibles depuis : <https://www.davep.org/norton-guides/>. Le lecteur de Xylem est son propre code, écrit à partir de sa description du format ; il n'inclut aucun code de ses lecteurs.

## Images

`V` sur une image PNG, JPEG, GIF, WebP ou BMP montre l'image, entière et dans ses proportions, au milieu de l'écran. L'en-tête indique le format, la taille en pixels et le type de couleur : `PNG 800 x 600, RGBA`.

Dans un terminal qui dessine les images, c'est le terminal lui-même qui dessine l'image, avec les pixels de l'écran : un diagramme ou une capture d'écran est aussi net que dans une visionneuse d'images, et le texte qu'il contient se lit. Une image plus grande que le visualiseur est réduite pour y tenir ; une plus petite s'affiche à sa propre taille, jamais agrandie. Cela fonctionne aussi par ssh, puisque le terminal qui dessine est celui que vous avez devant vous.

**Quels terminaux dessinent les images.** Xylem utilise l'une de trois voies, la première que possède le terminal :

| Voie | Terminaux | Ce qu'elle donne |
|---|---|---|
| Protocole de Kitty | Kitty, Ghostty, [Noctty](windows.md#images-avec-noctty) (Windows) | toutes les couleurs ; le terminal garde l'image |
| Protocole d'iTerm2 | iTerm2, WezTerm, mintty | toutes les couleurs ; l'image est renvoyée quand elle change |
| Sixel | Windows Terminal 1.22 ou plus récent, foot, xterm lancé avec `-ti vt340`, mlterm | 256 couleurs par image ; renvoyée quand elle change |

Le protocole de Kitty n'est utilisé que dans les terminaux de sa ligne, reconnus par leur `TERM`. Les deux autres le sont dans tout terminal qui dit en avoir un quand Xylem le lui demande, quel que soit son nom : un terminal absent du tableau peut donc aussi dessiner les images. Konsole, Warp et Contour disent en avoir un et restent en demi-blocs : ils laissent des traces à l'écran quand l'image change. Dans Windows Terminal, l'image est moins nette que dans Kitty quand la police est grande : le terminal mesure le Sixel sur des cellules de 10 par 20 pixels et l'étire aux siennes. `xy --graphics` affiche ce que répond le terminal et la voie choisie.

Dans tout autre terminal, dans tmux et dans le terminal intégré à Xylem, l'image est dessinée avec des caractères demi-bloc, deux pixels par cellule. Un écran de 200 sur 60 cellules montre alors 200 sur 120 pixels : assez pour reconnaître l'image, pas pour en voir le détail. Une image plus petite que l'écran grandit d'un nombre entier de fois, chaque pixel formant un carré.

**Images dans le visualiseur** (**S** à la page 2 de F12, `pictures` dans le fichier) choisit : `auto` utilise les graphismes du terminal là où il en a, `blocks` dessine toujours en demi-blocs et ne demande jamais au terminal ce dont il dispose. La page d'informations (`?`) indique, sous Pictures, lequel est utilisé et pourquoi. Xylem interroge le terminal une fois, au démarrage, et attend la réponse une seconde au plus (un terminal rapide répond aussitôt).

**Nommer la voie.** Dans le fichier, `pictures` accepte aussi `"kitty"`, `"iterm2"` et `"sixel"` : cette voie est utilisée quoi que dise le terminal. C'est pour un terminal qui en a une et ne le dit pas : le terminal de VS Code dessine le Sixel une fois `terminal.integrated.enableImages` activé, et ne l'annonce pas.

**Blocs plus fins.** `blocks` dans le fichier choisit les caractères d'une image dessinée sans les graphiques du terminal : `"half"` (par défaut), `"sextants"` (deux par trois petits blocs par cellule) ou `"octants"` (deux par quatre). Les plus fins rendent mieux les formes et moins bien les couleurs, car une cellule n'a toujours que deux couleurs : bons pour les dessins et les schémas, pas pour les photos. Ils demandent un terminal qui dessine lui-même ces caractères (octants : Kitty, Ghostty, foot, GNOME Terminal ; sextants : aussi Alacritty, WezTerm, Windows Terminal 1.25) ; ailleurs ils viennent de la police, qui peut ne pas les avoir.

**Compressées là où c'est sûr.** Xylem demande aussi au terminal son nom et sa version, et se fie à cette réponse, pas à `TERM`. Vers Kitty, et vers Ghostty à partir de la 1.4.0, les pixels partent compressés (zlib), ce qui pèse bien moins par ssh : une image de 1500 sur 900 pixels fait environ 7 Mio non compressée. Ghostty avant la 1.4.0 pouvait planter sur une image compressée (corrigé dans la 1.4.0) : il les reçoit donc non compressées, de même qu'une version de développement de la 1.4.0 ou un terminal qui ne dit pas sa version. La page d'informations indique `compressed` quand elles partent ainsi.

- **Ce qui identifie une image :** ses premiers octets, jamais son nom. Une image avec la mauvaise extension s'ouvre comme une image, et un `.png` qui n'en est pas un s'ouvre comme ce qu'il est.
- **`+` et `-`** agrandissent et réduisent l'image, d'une fois et demie à chaque appui ; `-` s'arrête à la taille qui la montre entière. **`1`** la montre à sa taille réelle, un pixel de l'image pour chaque pixel de l'écran (en demi-blocs, pour chaque moitié de cellule) : c'est ainsi que se lit le texte d'un grand diagramme. **`0`** l'ajuste de nouveau entière. Le pied de page indique la taille en pourcentage.
- **Les flèches** parcourent une image qui ne tient pas, d'un quart de ce qui est visible à la fois, et PgPréc et PgSuiv de presque un écran entier. Elles s'arrêtent aux bords.
- **Une grande image agrandie :** le visualiseur garde une copie réduite d'une image plus grande que l'écran. La première fois qu'on l'agrandit, la copie s'affiche aussitôt, l'image entière est lue pendant ce temps puis prend sa place, nette. Elle reste en mémoire tant que le visualiseur est ouvert.
- **`H`** montre les octets, `H` encore le dump, puis les suites de texte du fichier, et une fois de plus l'image. `D` va au dump et en revient. Une image n'a pas de texte, donc `T` ne fait qu'y revenir depuis les octets.
- **Pendant la lecture :** l'image est décodée en arrière-plan et ses octets s'affichent en attendant (dans Autoview, un cadre vide). Toutes les touches fonctionnent, et Échap ferme le visualiseur aussitôt.
- **GIF et WebP animés :** seule la première image, et l'en-tête le dit (`frame 1 of 12`).
- **Une photo prise avec l'appareil tourné** s'affiche dans le bon sens, d'après ce que l'appareil y a écrit.
- **Les parties transparentes** laissent voir l'écran derrière l'image.
- **Dans une archive ou sur une machine distante,** cela fonctionne de la même façon.

L'image est lue par Xylem lui-même, sans programme extérieur. Ce qui part vers le terminal, ce sont les pixels que Xylem a décodés, jamais le fichier ni son chemin. Elle est décodée dans un processus à elle (`xy --image-worker`), un par image, avec un plafond de mémoire ; sous Linux ce processus est enfermé comme celui du PDF et n'ouvre aucun fichier, puisque les octets de l'image lui sont envoyés. Ce qui revient est vérifié contre les limites demandées. Si le processus finit mal (plus de mémoire, arrêté), les octets restent et la note dit pourquoi, et Esc ou le curseur sur un autre fichier l'arrêtent. Sa taille est lue d'abord : une image de plus de 64 millions de pixels, ou un fichier de plus de 256 Mio, n'est pas décodée, et la note dit pourquoi. Une image illisible reste affichée en octets. Un PNG qui a été converti comme s'il était du texte (chaque CR LF devenu LF, comme le fait un checkout ou un commit Git avec les mauvais attributs, ou l'inverse) se reconnaît à sa signature, qui existe pour cela : la note le dit, et le type du fichier dans la liste aussi. Un tel fichier est abîmé de bout en bout et aucun programme ne le lit ; le chemin du retour est la copie d'avant la conversion.

- **Autoview** (F7) montre l'image de chaque fichier sur lequel passe le curseur, et son cadre indique le format et la taille. Il décode moins que `V` : une image de plus de 8 millions de pixels, ou un fichier de plus de 16 Mio, y montre ses octets, et la note dit pourquoi ; `V` l'affiche.
- **Parmi les fichiers marqués** (Ctrl+V), Espace passe au fichier suivant, comme `N`, et `P` au précédent : une image n'a rien à chercher, et `+` et `-` sont son zoom.

Les fichiers SVG, HEIC, AVIF, TIFF et RAW d'appareil photo ne sont pas lus.

## Bandes dessinées

`V` sur une bande dessinée (`.cbz`, `.cbr`, `.cb7` ou `.cbt`) la lit comme on lit une bande dessinée : une page à la fois ou deux côte à côte, case par case, à la largeur de l'écran, et retient où vous vous êtes arrêté. Dans un terminal qui dessine les images les pages s'affichent avec tous leurs pixels ; dans tout autre terminal, en demi-blocs. Ce que le fichier est à l'intérieur vient de ses premiers octets, pas de son nom : un `.cbr` qui est un ZIP est lu comme un ZIP, et un `.cbz` qui est un RAR, comme un RAR.

| Touche | Action |
|---|---|
| Espace, PgSuiv | la page suivante ; sur une page agrandie, la descend d'abord, et tourne la page en bas ; en lisant case par case, la case suivante |
| PgPréc, Retour arrière | la page précédente ; sur une page agrandie, la remonte d'abord ; en lisant case par case, la case précédente |
| ← → | la page précédente et la suivante, tant que la page s'affiche entière |
| Début, Fin | la première et la dernière page |
| `g` | une page par son numéro |
| `]` `[` | la case suivante et la précédente, en passant à la page suivante et en revenant |
| `2` `4` `6` `8` | la page découpée en autant de parts, pour `]` et `[` |
| `W` | la page à la largeur de l'écran |
| `+` `-` `1` | plus grand, plus petit, un pixel de la page pour un pixel de l'écran |
| `0` | la page entière à nouveau |
| un glisser à la souris | cette partie de la page seule, aussi grande que possible ; un clic, la page entière |
| `R` | retient où s'arrête la lecture ; de nouveau, l'oublie |
| `I` | le rapport sur la bande dessinée ; de nouveau, les pages |
| `M` | lire de droite à gauche (un manga) ; de nouveau, de gauche à droite |
| Échap | ferme |

Le pied de page dit où vous en êtes : `page 3 of 24`, `pages 4–5 of 24`, `panel 2 of 7`, `part 3 of 6` ; l'en-tête, le nom de la page dans la bande dessinée.

### Les pages

- **Les pages** sont les images de la bande dessinée (JPEG, PNG, GIF, WebP, BMP), dans l'ordre naturel : `page2` avant `page10`, dossier par dossier, sans tenir compte de la casse. Les fichiers cachés, `__MACOSX` et `Thumbs.db` sont laissés de côté. Les images en AVIF, JPEG XL, TIFF ou HEIC ne sont pas lues, et une note dit combien ont été laissées de côté.
- **Les trois pages suivantes sont lues d'avance** pendant que vous lisez celle à l'écran, et les deux précédentes restent, de sorte qu'une page tourne d'ordinaire aussitôt. Avec les graphismes du terminal, une page est gardée en taille réelle et préparée à la taille de l'écran en arrière-plan, de sorte que la tourner et l'agrandir ne demandent pas de seconde lecture ; une page de plus de 24 millions de pixels est gardée plus petite. Les pages gardées occupent au plus 384 Mio. Échap ferme la visionneuse aussitôt, quoi qu'il soit en train de lire.
- **Une page qui ne peut pas être affichée** (pas une image, endommagée, plus de 64 Mio) le dit dans la note, et les autres pages sont toujours lues.
- **Parmi les fichiers marqués** (Ctrl+V), Espace après la dernière page passe au fichier suivant.

### À la largeur de l'écran, et le zoom

Une page entière à la hauteur d'un terminal a des lettres trop petites pour être lues. **`W`** montre la page à la largeur de l'écran, qui est la façon de lire une bande dessinée : Espace descend la page et la tourne en bas, et PgPréc remonte et ouvre la page précédente par le bas. Le pied de page indique `width` et la taille en pourcentage. `W` de nouveau, ou `0`, montre la page entière.

**`+`** et **`-`** agrandissent et réduisent, aussi à partir de la largeur, et les flèches se déplacent sur la page. Le zoom et la largeur restent d'une page à l'autre ; chaque nouvelle page s'ouvre en haut.

### Case par case

**`]`** montre la case suivante seule, aussi grande que l'écran le permet, et **`[`** la précédente ; après la dernière case d'une page vient la première de la suivante, et `[` revient de même. Les cases sont trouvées par les gouttières entre elles, les bandes unies de papier qui traversent la page, et lues de gauche à droite, de haut en bas. Le pied de page indique `panel 2 of 7`. Quand vous lisez case par case, **Espace** et **PgSuiv** vont aussi à la case suivante, et **PgPréc** et **Retour arrière** reviennent, de sorte que toute la bande dessinée se lit avec Espace seul ; `0`, `W` ou un glisser à la souris reviennent à la lecture par pages. Un clic montre la page entière pour un coup d'œil, et `]`, `[` ou Espace reprennent ensuite depuis la case où vous étiez.

Une page dont le dessin va jusqu'aux bords, ou sans gouttières qui la traversent, n'a pas de cases trouvées : elle s'affiche entière avec une note, et le `]` suivant continue. Pour ces pages il y a deux moyens :

- **Un glisser à la souris** sur la page marque une partie, et cette partie s'affiche seule, sans rien de la page autour, aussi grande que possible, aussitôt. Les flèches et Espace ne se déplacent qu'à l'intérieur. Un clic, ou `0`, revient à la page entière, et tourner la page aussi. Cela marche pour toute image de la visionneuse, pas seulement les bandes dessinées.
- **`2`, `4`, `6` et `8`** découpent la page en une grille d'autant de parts égales : `2` en une moitié haute et une basse, `4` en 2 sur 2, `6` en 3 rangées de 2, `8` en 4 rangées de 2. La première part s'affiche aussitôt, et `]` et `[` les parcourent rangée par rangée, de gauche à droite, puis passent à la page suivante. Chaque part déborde un peu sur ses voisines, de sorte qu'une bulle coupée à son bord apparaît entière dans la suivante. La grille reste de page en page, à la place des cases trouvées, jusqu'à ce que `0` montre la page entière et ramène les cases. Le pied de page indique `part 3 of 6`.

Par défaut, `]` va directement de la dernière case d'une page à la première de la suivante. **Comics: ] and [ show a new page whole before its panels** (**K** à la page 5 de F12, `comic_page_first` dans le fichier) montre d'abord chaque nouvelle page entière, pour la voir avant de la lire : après la dernière case, `]` montre la page suivante entière et le `]` suivant sa première case, et `[` revient de même.

### Deux pages côte à côte

Quand la visionneuse est plus large que haute, la bande dessinée s'affiche comme l'imprimée ouverte : la couverture seule, puis les pages 2 et 3, 4 et 5, la paire à gauche, car un dessin traverse souvent les deux. Une page plus large que haute (une double page) s'affiche seule au milieu, comme la couverture, et la page suivante commence une nouvelle paire ; de même pour une page que le `ComicInfo.xml` de la bande dessinée marque comme double. Le pied de page indique `pages 4–5 of 24`.

- **Espace, PgPréc et les flèches** tournent deux pages à la fois, et `g` montre la paire qui contient la page.
- **Le zoom, `W`, la souris et la grille** prennent les deux pages comme une seule image, et **`]`** parcourt les cases de la page de gauche puis celles de droite. Une page de la paire sans cases trouvées compte comme une case, la page entière, et `]` la montre seule avant de continuer ; avec une grille, chaque page est découpée.
- **Une visionneuse plus étroite** montre une page, celle qui était à gauche ; une plus large, de nouveau la paire qui la contient.
- **Quelles pages vont ensemble** dépend de celles qui sont doubles : Xylem lit d'avance le début de chaque page pour le savoir. Un 7z solide l'apprend en le parcourant, et un RAR à la lecture de chaque page, de sorte que les paires après une double page peuvent changer une fois sa taille connue.

**Two pages side by side in comics** (**J** à la page 5 de F12, `reader_spread` dans le fichier) le désactive : une page à la fois, quelle que soit la taille de la visionneuse.

### Un manga, de droite à gauche

Un manga se lit de droite à gauche : les pages se tournent vers la gauche, la page lue en premier est à droite de la paire, et les cases d'une rangée se lisent depuis la droite. Une bande dessinée dont le `ComicInfo.xml` le dit (`Manga` à `YesAndRightToLeft`) s'ouvre ainsi ; pour les nombreuses qui ne disent rien, **`M`** lit la bande dessinée de droite à gauche, et `M` de nouveau de gauche à droite. Le pied de page indique alors `right to left`.

- **Les paires** sont les mêmes (la couverture seule, puis 2 et 3), avec la page lue en premier à droite.
- **`]` et `[`, Espace et PgPréc** suivent l'ordre de lecture : de haut en bas, et depuis la droite dans une rangée de cases ; sur deux pages, celle de droite d'abord. La grille va de même.
- **Les flèches s'inversent :** ← va à la page suivante et → à la précédente, puisque les pages se tournent vers la gauche.
- **Gardé avec `R` :** dans une bande dessinée retenue, le sens choisi avec `M` est gardé avec sa page et revient à la réouverture. Dans une qui n'est pas retenue, il dure jusqu'à sa fermeture.

### Où vous vous êtes arrêté, et le rapport

**`R`** retient où s'arrête la lecture de la bande dessinée, comme pour un livre : rouverte, elle revient à cette page (sauf si vous en avez déjà tourné), et `R` de nouveau l'oublie. Avec **Keep the time spent reading**, le temps de lecture et les sessions sont aussi gardés, et la bande dessinée est marquée finie dès que sa dernière page s'affiche ; une bande dessinée n'a pas de mots, donc ni vitesse ni temps restant. Une bande dessinée est reconnue par un hachage de ses octets et de sa taille, jamais par son nom : déplacée ou renommée, c'est la même. Son nom, tiré de son `ComicInfo.xml` (la série et son numéro, ou le titre), n'est gardé qu'avec **Keep the titles of the books**. Tout cela est dans `reading.toml`, avec les livres (voir [Livres numériques](#livres-numériques)).

**`I`** montre un rapport sur la bande dessinée à la place des pages, et `I` de nouveau y revient :

- dans quoi elle est (ZIP, TAR, 7z, solide ou non, ou RAR et le programme qui le lit), combien de pages elle a et ce qui a été laissé de côté ;
- la page à l'écran, son nom dans la bande dessinée et son format ;
- ce qui est gardé de la lecture, et le temps de lecture ;
- ce que dit son `ComicInfo.xml` : titre, série et numéro, volume, année, scénariste, dessinateur, éditeur et nombre de pages. Un nombre de pages qui ne correspond pas aux pages trouvées est signalé, de même qu'une bande dessinée qui dit se lire de droite à gauche (un manga). Le rapport dit aussi dans quel sens la bande dessinée est lue, et pourquoi.

Les pages que `ComicInfo.xml` marque comme doubles ne comptent que s'il liste autant de pages que la bande dessinée en a, car son ordre est celui de qui l'a écrit. Il est lu comme les parties d'un livre : jusqu'à 1 Mio, sans DTD ni entités propres, seulement les champs ci-dessus, chacun raccourci et sans caractères de contrôle.

### Dans l'Autoview

L'Autoview montre la couverture (la première page) comme il montre toute image, dans ses limites : jusqu'à 16 Mio et 8 millions de pixels, et seulement aussi loin dans le fichier qu'un aperçu va (64 Mio d'autres entrées avant la couverture, dans un 7z solide). Une couverture plus grande, ou plus profonde, indique `V shows it as a comic`, de même qu'une bande dessinée en RAR : l'Autoview ne lance jamais le programme qui la lit. Les pages ne se tournent qu'avec `V`.

### Ce qui est lu, et à quelle vitesse

Une bande dessinée en ZIP, en TAR ou dans un 7z non solide va directement à chaque page. Dans un 7z solide (le choix par défaut de 7-Zip), on n'atteint une page qu'en décompressant celles d'avant, donc Xylem parcourt la bande dessinée une fois, vers l'avant, et garde les pages qu'il passe telles qu'elles sont dans le fichier, jusqu'à 256 Mio : avancer est rapide, revenir à une page gardée aussi, mais un saut loin devant attend les pages d'avant, et revenir au-delà de ce qui est gardé relit la bande dessinée depuis le début. Un TAR compressé (`.tar.gz` et semblables) n'est pas lu comme une bande dessinée.

Une bande dessinée n'est lue que depuis un fichier de ce disque : une bande dessinée dans une archive ou sur une machine distante demande d'être copiée ici d'abord, et l'Autoview montre ses octets. Comme tout fichier, elle est tenue pour hostile : rien n'est extrait sur le disque, les noms qu'elle contient ne sont que des noms d'entrées, jamais des chemins, chaque page est lue jusqu'à 64 Mio et décodée dans les limites des images de la visionneuse, et tout texte qui en vient arrive à l'écran sans caractères de contrôle.

### Bandes dessinées en RAR

Beaucoup de fichiers `.cbz` sont des RAR à l'intérieur, et les `.cbr` presque toujours. Xylem ne lit pas le RAR lui-même : il n'existe pas de lecteur de RAR en Rust digne de confiance, et celui en C++ n'est pas lié à Xylem. Un RAR n'est lu que par un programme que vous indiquez, qui accepte les commandes de 7-Zip : **Program that reads comics in RAR** (**I** à la page 5 de F12, `rar_reader` dans le fichier), par exemple `7z`. Il est vide par défaut, et alors aucun programme ne s'exécute : la visionneuse dit que la bande dessinée est en RAR et où indiquer le programme, et montre ses octets. Le 7-Zip de Debian et d'Ubuntu ne lit le RAR qu'avec le paquet `7zip-rar` (`sudo apt install 7zip-rar`) ; sans lui, la note le dit.

Le programme s'exécute dans un processus à part, sans entrée et avec un mot de passe vide, il n'attend donc jamais après vous. Ce qu'il donne est lu jusqu'à la limite d'une page, il a une minute pour répondre, et il est arrêté quand sa page est laissée derrière. Les noms qu'il donne ne sont pris que comme noms d'entrées de la bande dessinée.

**Chaque page relance le programme**, qui rouvre le RAR, et dans un RAR solide chaque page décompresse toutes celles d'avant. Les pages suivantes sont lues pendant que vous lisez celle de l'écran, donc les tourner dans l'ordre n'attend pas ; un saut loin en avant attend. Il n'est là que parce que l'auteur aime beaucoup les bandes dessinées.

## PDF

`V` sur un PDF montre ses pages comme celles d'une bande dessinée, avec ce qu'il faut de plus à un document : sa table des matières, les étiquettes de ses pages, ses liens, une recherche dans tout son texte, le texte seul, et les pages tournées, sans leurs marges ou sombres. Un fichier est un PDF par ses premiers octets (`%PDF-` dans les 1024 premiers), quel que soit son nom. Dans un terminal qui dessine les images, les pages s'affichent avec tous leurs pixels ; dans tout autre terminal, une page de texte en demi-blocs ne se lit pas, alors le PDF s'ouvre sur son texte, et `T` montre les pages.

| Touche | Ce qu'elle fait |
|---|---|
| Space, PgDn | la page suivante ; sur une page agrandie, d'abord vers son bas, et la suivante à son bas |
| PgUp, Backspace | la page précédente ; sur une page agrandie, d'abord vers son haut. Juste après un saut (la table des matières, un lien, `g`), Backspace revient là où vous étiez |
| ← → | la page précédente et la suivante, quand la page s'affiche en entier |
| Home, End | la première et la dernière page |
| `g` | une page par son numéro, son étiquette (`iv`, `A-3`) ou une part du PDF (`40%`) |
| Tab | la table des matières : ↑↓ choisissent, les lettres filtrent la liste, Entrée y va, Échap ferme |
| `]` `[` | le chapitre suivant et le précédent |
| `/` `\` | cherche en avant et en arrière dans tout le PDF |
| `}` `{` | le résultat suivant et le précédent |
| `T` | le texte du PDF ; de nouveau, les pages |
| `W` | la page à la largeur de l'écran |
| `+` `-` `1` | plus grand, plus petit, un pixel de la page pour un pixel de l'écran |
| `0` | la page entière de nouveau |
| un glisser à la souris | cette partie de la page seule, aussi grande qu'elle tient ; un clic, la page entière |
| un clic sur un lien | la page où il mène |
| `>` `<` | les pages tournées d'un quart de tour dans le sens des aiguilles d'une montre, et retour |
| `X` | les marges blanches coupées ; de nouveau, la page entière |
| `N` | nuit : les couleurs inversées ; de nouveau, comme imprimé |
| `M` | lit de droite à gauche ; de nouveau, de gauche à droite |
| `R` | retient où s'arrête la lecture ; de nouveau, l'oublie |
| `I` | le rapport sur le PDF ; de nouveau, les pages |
| Échap | ferme |

Le pied de page indique `page 4 of 320`, ou `page iv (4 of 320)` quand la page a une étiquette autre que son numéro, `pages 4–5 of 320` sur deux pages, et ce qui est actif : `width`, la taille en pourcentage, `turned 90°`, `margins cut`, `night`.

### Les pages

- **Chaque page est dessinée à la taille où elle s'affiche**, et les pages suivantes sont dessinées pendant que vous lisez celle de l'écran, comme celles d'une bande dessinée sont lues d'avance. Pour l'agrandir, la page est dessinée entière avec jusqu'à 24 millions de pixels, et le zoom reste net jusqu'à environ cinq fois la taille de l'écran.
- **`>` et `<`** tournent toutes les pages du PDF d'un quart de tour, en plus de la rotation que la page a déjà, pour une page scannée couchée. Avec `R`, la rotation est gardée avec la page.
- **`X`** coupe les marges blanches de chaque page : la page est dessinée en petit une fois, et ce qui n'est pas blanc, avec 2 % autour, est ce qui s'affiche. Chaque page est coupée telle qu'elle est, donc les paires et les impaires peuvent différer. Une page blanche n'est pas coupée.
- **`N`** inverse les couleurs : le papier blanc devient noir et les lettres noires claires, et les images s'inversent aussi. Cela dure jusqu'à la fermeture du PDF.
- **Deux pages côte à côte**, `W`, le zoom et la souris sont ceux des bandes dessinées (voir [Deux pages côte à côte](#deux-pages-côte-à-côte)). Quelles pages vont ensemble vient du PDF quand il le dit (`/PageLayout`) : `TwoPageLeft` et `TwoColumnLeft` les associent dès la première (1–2, 3–4) ; les autres, et un PDF qui ne dit rien, laissent la première seule, comme dans un livre imprimé. Un PDF qui dit se lire de droite à gauche (`/Direction /R2L`) s'ouvre comme un manga, et `M` l'inverse, comme dans les bandes dessinées. Un PDF n'a ni cases ni grille : `]` et `[` sont ses chapitres.

### Table des matières, étiquettes et liens

- **Tab** montre la table des matières du PDF à la place de la page, l'entrée de la page à l'écran marquée. Une entrée qui ne mène à aucune page reste dans la liste, et Entrée dessus ne fait rien. Un PDF sans table des matières indique `This PDF has no contents`.
- **`]` et `[`** vont à l'entrée suivante et à la précédente de la table des matières, dans l'ordre des pages, à tous les niveaux.
- **Les étiquettes** sont les noms qu'un PDF donne à ses pages : `i`, `ii` pour une préface, `A-1` pour une annexe. Le pied de page les montre, et `g` les accepte sans tenir compte de la casse ; de deux pages à la même étiquette, `g` va à la première.
- **Un clic sur un lien** vers une page du PDF y va, et Backspace revient. Un lien vers une adresse n'est jamais ouvert : la note montre l'adresse (`Xylem opens no address`), à copier depuis l'écran. Toute autre action (lancer un programme, JavaScript, envoyer un formulaire) n'est jamais faite, et la note dit ce qu'elle est.

### La recherche, et le texte

**`/`** et **`\`** cherchent dans tout le PDF, en avant et en arrière depuis la page à l'écran, avec les règles de la recherche de la visionneuse (voir [Rechercher](#rechercher)), ligne par ligne. Le texte est lu par un processus à lui, donc les pages tournent toujours pendant ce temps ; la note indique `Searching page 120 of 320 (Esc stops)`, et Échap arrête. Un résultat est marqué en jaune sur sa page, tourné et coupé comme la page, et **`}`** et **`{`** vont au résultat suivant et au précédent. La recherche s'arrête à la dernière page et à la première : elle ne fait pas le tour. Un PDF de pages scannées n'a pas de texte, et indique `This PDF has no text (scanned pages?)`.

**`T`** montre le texte de toutes les pages comme un seul document, avec une ligne `— page iv (4) —` entre les pages ; la recherche et les autres touches du texte de la visionneuse y fonctionnent. `T` de nouveau revient à la page où il a été pressé. Le texte vient des lettres que la page dessine : les ligatures deviennent leurs lettres, tout espace blanc un espace, et un mot coupé par un trait d'union en fin de ligne reste coupé. Le texte de jusqu'à 64 Mio de pages est gardé ; au-delà, les pages les plus éloignées de la dernière sont relues quand il le faut.

### Mots de passe

La plupart des PDF dits protégés ne font que restreindre l'impression et la copie, et s'ouvrent sans rien demander. Celui qui a besoin d'un mot de passe le demande en bas de l'écran : ce qui est tapé s'affiche en points et n'est pas gardé dans l'historique des invites. Trois mauvais mots de passe, ou Échap, montrent ses octets. Le mot de passe n'est gardé que tant que le PDF est ouvert, jamais sur le disque, pas même dans `reading.toml`.

### Où vous vous êtes arrêté, et le rapport

**`R`** retient où s'arrête la lecture, comme pour une bande dessinée : la page, et la rotation de `>` et `<`. Un PDF est reconnu par un hachage du début de ses octets et de sa taille, jamais par son nom. Son titre, tiré du `/Title` du PDF lui-même, n'est gardé qu'avec **Keep the titles of the books**.

**`I`** montre un rapport sur le PDF à la place des pages, et `I` de nouveau y revient :

- sa version, ses pages, la taille de la première en millimètres et en pouces, la page à l'écran ;
- sa table des matières, ses étiquettes, comment ses pages vont ensemble et dans quel sens il se lit ;
- combien de pages n'ont pas de texte, parmi celles dont le texte a été lu (par `T` ou une recherche) ;
- ce qu'il dit de lui-même : titre, auteur, sujet, mots-clés, créateur, producteur, dates ;
- comment il est chiffré (RC4 ou AES, et combien de bits), si un mot de passe a été demandé, et ce que son propriétaire n'autorise pas (imprimer, modifier, copier, notes et formulaires) ;
- ce qu'un PDF peut faire et que Xylem ne fait jamais : JavaScript (dans ses noms, à l'ouverture, dans les actions de ses pages), des programmes à lancer, des fichiers à l'intérieur (avec la taille que chacun déclare), des formulaires (XFA aussi), et les liens qui vont dehors, avec leurs adresses ;
- combien de fois le fichier a été modifié après avoir été écrit : chaque modification s'ajoute à la fin du fichier, donc un PDF signé puis modifié montre d'autres pages que celles qui ont été signées ;
- comment le processus qui le lit est enfermé ;
- ce qui est gardé de la lecture, et le temps de lecture.

Les pages sont parcourues pour le rapport pendant 2 secondes au plus ; au-delà, le rapport dit que seules les premières pages ont été vues.

### Dans l'Autoview

L'Autoview montre la première page, dessinée en petit (8 millions de pixels au plus), par un processus à lui, avec 2 secondes pour ouvrir le PDF et 2 de plus pour la dessiner. Un PDF qui demande un mot de passe, un qui prend plus de temps et un de plus de 128 Mio montrent leurs octets, avec une note qui se termine par `V shows it as a PDF`. Les pages ne se tournent qu'avec `V`.

### Ce qui est lu, et les limites

Un PDF est lu par hayro, un lecteur écrit en Rust, dans un processus à part (`xy --pdf-worker`), car un PDF est tenu pour hostile : ses flux compressés n'ont pas de limite propre, et une page peut prendre autant de temps qu'elle veut à se dessiner.

- **Enfermé, sous Linux :** une fois le PDF ouvert, le processus s'enferme avant d'en lire un octet. Landlock lui retire tout droit sur les fichiers (et, sur les noyaux récents, sur le réseau et les signaux aux autres processus), et seccomp ne laisse passer que les appels que fait le lecteur : lire le PDF et les requêtes, écrire les réponses, une mémoire jamais exécutable. Tout autre appel tue le processus, et la page indique `the reader tried something it may not do, and was stopped`. Le rapport (`I`) dit comment le lecteur est enfermé. Si un PDF s'arrête ainsi à chaque page, `sandbox = false` dans le fichier de configuration laisse le processus libre (voir [Configuration](configuration.md)).
- **Mémoire :** le processus a 2 Gio. Sous Linux et les BSD, le noyau lui refuse davantage ; sous Windows, un job object ; sous macOS, le processus se surveille lui-même et s'arrête au-delà.
- **Temps :** 10 secondes pour ouvrir le PDF et 10 pour dessiner une page. Échap ferme la visionneuse aussitôt, et arrête ce qui est en train d'être dessiné.
- **Quand le processus finit mal** (plus de mémoire, plus de temps, un échec), la page dit pourquoi, et la page suivante le relance. Trois fois de suite, ou un fichier qui a changé entre-temps, et le PDF est abandonné.
- **Le fichier :** jusqu'à 512 Mio, que le processus lit en entier, et jusqu'à un million de pages. Seulement depuis ce disque : un PDF dans une archive ou sur une machine distante dit de le copier ici d'abord, et montre ses octets.
- **Ce qui revient** du processus est vérifié avant d'être utilisé : les tailles des images, les comptes, les places des liens et des lettres. Tout texte du PDF (titres, étiquettes, adresses, le texte des pages) arrive à l'écran sans caractères de contrôle.
- **Non fait :** remplir des formulaires, les notes, JavaScript, lire le texte des pages scannées (OCR), et les PDF chiffrés avec une méthode que hayro ne lit pas.

## Exécutables

Un exécutable, une bibliothèque ou un fichier objet s'ouvre comme un rapport, quel que soit son nom : ELF (Linux, BSD), PE (`.exe`, `.dll`, `.sys` de Windows, aussi .NET) et Mach-O (macOS, aussi les binaires universels à plusieurs architectures). Il est reconnu à ses premiers octets, jamais à son nom. Le rapport indique :

- ce que c'est (exécutable, bibliothèque, objet, core dump), pour quelle machine, 32 ou 64 bits, son point d'entrée, et son interpréteur, son sous-système ou son système minimal ;
- les **protections**, chacune `yes` ou `no`, avec `⚠` là où elle manque : en ELF, PIE, une pile qui n'exécute pas de code (NX), RELRO (complet ou partiel), le canari de pile, FORTIFY et les chemins de bibliothèques (RPATH, RUNPATH : un chemin relatif ou dans `/tmp` est marqué) ; en PE, ASLR, ASLR à haute entropie, DEP, Control Flow Guard ; en Mach-O, PIE et une pile exécutable ;
- la **signature** : s'il y en a une, et sa taille. Elle n'est **pas vérifiée**, et le rapport le dit ;
- les **signes** de quelque chose de caché : une section à forte entropie (compressée ou chiffrée), le nom d'un packer (UPX...), des données après la dernière section (un overlay, où des installeurs et certains malwares gardent des données), une section à la fois inscriptible et exécutable, un point d'entrée hors de toute section exécutable ;
- l'**identité** : build ID, debug link, UUID, chemin du PDB, le compilateur, la version de Go ; la date de compilation d'un PE, que l'éditeur de liens écrit et qui peut être n'importe laquelle ;
- les bibliothèques dont il a besoin, et les listes des sections, segments, imports, exports et symboles, de 2 000 lignes au plus chacune.

Rien n'est exécuté ni chargé pour faire le rapport : pas même `ldd`, qui exécute le programme dans certains cas. Le fichier est lu par un processus à lui (`xy --report-worker`), un par fichier, avec un plafond de mémoire et enfermé sous Linux comme celui des images ; s'il finit mal les octets s'affichent, et la note dit pourquoi. `H` montre les octets, et revient. Un fichier plus grand que la limite de lecture n'est lu que là où le rapport en a besoin, 256 Mio au plus en tout ; l'Autoview fait le rapport sur le début qu'il a lu, et dit qu'il peut manquer des choses.

## Certificats et clés

Un certificat, une chaîne ou un lot de certificats, une demande de certificat (CSR), une liste de révocation (CRL), une clé privée ou publique, une clé OpenSSH, `authorized_keys` et `known_hosts` s'ouvrent comme un rapport. Le PEM est lu dans un fichier nommé pour cela (`.pem`, `.crt`, `.cer`, `.key`, `.csr`, `.crl`, `.pub`...) ou sans extension (`id_ed25519`) ; le DER dans un `.der`, `.cer`, `.crt`, `.crl` ou `.csr` qui est une valeur DER entière. Un bloc PEM dans du code source ou un document laisse ce fichier tel quel.

- **Un certificat :** son subject et son issuer (et s'il est auto-signé), son numéro de série, sa validité avec les jours restants (expiré, pas encore valide, ou expirant dans 30 jours ou moins sont marqués `⚠`), sa clé publique (RSA sous 2048 bits et DSA sont marqués), sa signature (MD5 et SHA-1 sont marqués), ses noms (un nom en punycode `xn--` est signalé), l'usage de la clé, l'usage étendu, s'il s'agit d'une CA, les adresses de sa CRL et des informations de l'autorité, une extension critique inconnue (marquée), et son empreinte SHA-256.
- **Plusieurs certificats :** le rapport dit s'ils sont dans l'ordre, chacun émis par le suivant, vérifié uniquement par leurs noms et leurs identifiants de clé. **Aucune signature n'est vérifiée ici**, et le rapport le dit.
- **Une clé privée :** seulement son type et sa taille (RSA 2048 bits, EC P-256, PKCS#8 chiffrée avec PBES2...) et, pour OpenSSH, si elle est chiffrée et son empreinte. Ses nombres ne sont jamais montrés dans le rapport. Dans l'Autoview, une clé privée montre ce rapport, jamais son texte, pour qu'elle n'apparaisse pas à l'écran simplement en passant dessus ; `T` dans la visionneuse montre le texte.
- **Clés publiques, `authorized_keys` et `known_hosts` :** une ligne par clé, avec son type et sa taille, son empreinte SHA-256 telle que l'écrit `ssh-keygen -l`, et son commentaire. Une option `command=` est marquée, car elle change ce que la clé permet ; un hôte haché apparaît comme tel.

Rien n'est téléchargé : les adresses d'une CRL ou d'un OCSP sont seulement montrées. Les blocs sont lus par un processus à lui (`xy --report-worker`), enfermé sous Linux, qui reçoit les octets et n'ouvre aucun fichier. Avant qu'un parseur ne voie un bloc, son imbrication (64 niveaux au plus) et ses longueurs sont vérifiées ; un fichier a au plus 1 000 blocs de 64 Kio chacun. PKCS#12 (`.p12`, `.pfx`) et les clés PGP ne sont pas lus.

## Torrents

Un fichier `.torrent` s'ouvre comme un rapport de ce qu'il téléchargerait : son nom, la taille totale et le nombre de fichiers, la taille et le nombre de ses pièces, quand et avec quoi il a été créé, son commentaire, son info hash (le SHA-1 de sa partie `info`, qui désigne le torrent auprès d'un tracker ; pour la version 2, le SHA-256 aussi), ses trackers et ses sources web, et ses fichiers avec la taille de chacun, jusqu'à 5 000. **H** montre les octets.

Rien n'est téléchargé, et aucun tracker n'est interrogé : les adresses sont seulement montrées. Un chemin du torrent qui sortirait du dossier du téléchargement (une partie qui est `..`, vide, ou qui contient une barre oblique) est compté, et le rapport dit combien il y en a, car un programme qui se fie à de tels chemins écrit ailleurs. Le fichier est lu par le processus des rapports (`xy --report-worker`), enfermé sous Linux, sans récursion, avec au plus 64 niveaux d'imbrication et des plafonds sur ce qui est gardé ; un fichier coupé au milieu montre ce qui a été lu et le dit. Les liens magnet et les fichiers de reprise de chaque programme ne sont pas lus.

## Paquets Linux

Un paquet Debian (`.deb`, `.udeb`, `.ddeb`), un RPM (`.rpm`) et un paquet Arch Linux (`.pkg.tar.zst`, `.pkg.tar.xz`, `.pkg.tar.gz`, `.pkg.tar.bz2`) s'ouvrent comme un rapport, avec **V** et dans Autoview. Le paquet est seulement lu : rien n'est installé, extrait ni exécuté.

- le résumé : nom, version, architecture, qui l'a fait, taille, description, licence et adresse ;
- **Warnings**, ou `Nothing flagged.`, les plus graves d'abord : un fichier setuid ou setgid ou que tout le monde peut écrire, un nom qui remonte avec `..` ou qui n'est pas en UTF-8, un lien qui sort du paquet, un fichier de périphérique, un fichier à un endroit qui change le comportement du système (`/etc/sudoers.d`, `/etc/pam.d`, `/etc/ld.so.preload`, les listes de sources de paquets), les triggers, un script d'installation ou un fichier de métadonnées qui apparaît plus d'une fois (c'est la dernière copie qui compte, et elle est affichée) ou qui est un lien, et un `.INSTALL` d'Arch hors des métadonnées du paquet (pacman l'exécute). Tout script d'installation est aussi listé. `Nothing flagged.` dit seulement que ces vérifications n'ont rien trouvé : aucun paquet n'est déclaré sûr ; quand seule une partie du paquet a été lue, il dit `Nothing flagged in what was read (see Reading).` ;
- **Scripts** : chaque script d'installation (`postinst`, `%post`, un `.INSTALL` d'Arch...) affiché comme texte, jusqu'à 1 Mio chacun. Il n'est jamais exécuté ;
- **Triggers** et **Relations** (dépend, est en conflit, fournit...) ;
- **Files** : un tableau avec Mode, Owner, Size, Path et Link. `!` marque un fichier signalé et `(config)` un fichier de configuration ;
- la **Signature** (RPM seulement) : ce que le paquet en dit. Elle est **affichée et jamais vérifiée**, et le rapport le dit ;
- le **Changelog**, quand le paquet en a un ;
- **Reading** : ce qui a été lu et ce qui ne l'a pas été.

`H` montre les octets, et revient.

**Ce que lit V.** Le rapport apparaît aussitôt. Pour un `.deb` et un paquet Arch, les modes et les propriétaires des fichiers sont lus ensuite dans la partie données, en arrière-plan, jusqu'à 60 s et 2 Gio décompressés : l'en-tête dit qu'il lit, **Esc** l'arrête et le rapport dit où il s'est arrêté. Un RPM garde tout dans son en-tête, il n'y a donc rien à attendre. Autoview ne lit que le début du paquet, le dit et suggère **V**.

Dans le [Scan](views.md), la catégorie **Paquets** liste un paquet avec un script d'installation ou un avertissement grave. Chaque étape de la lecture s'arrête après 10 s : un paquet Arch compressé, décompressé puis listé, peut donc prendre le double ; **Esc** l'arrête. Un paquet dans une archive est lu en mémoire, avec les deux mêmes étapes. Un paquet dont la lecture s'arrête avant de montrer quoi que ce soit va dans **Non analysés**.

## Journaux

Un journal s'ouvre comme texte, avec les couleurs de ses niveaux, et le pied de page indique `Log`. Un fichier est un journal par son nom (`.log`, `.out`, `.err`, un fichier tourné comme `app.log.1` ou `app.log.2.gz`, `syslog`, `messages`, `kern.log`) ou par son contenu : la plupart de ses premières lignes commencent par une date et une heure (`2026-11-16 10:00`, `[2026-11-16 ...`, ou le `Nov 16 10:00:00` de syslog).

- **Niveaux :** le premier mot de niveau dans les 120 premières colonnes d'une ligne, en majuscules ou non, lui donne sa couleur : les erreurs (`ERROR`, `ERR`, `FATAL`, `CRIT`, `PANIC`...) en rouge, les avertissements (`WARN`, `WARNING`) en jaune, `DEBUG` et `TRACE` estompés. Le `<n>` de syslog en début de ligne compte aussi, ainsi que le niveau d'un journal en JSON (`"level":"error"`). Une ligne sans niveau, comme une trace de pile, prend celui de la précédente. `C` éteint les couleurs.
- **Couleurs ANSI :** les couleurs qu'un programme a écrites dans son journal (`ESC [31m`) sont montrées comme des couleurs, et leurs séquences sont retirées du texte. Toute autre séquence est écartée, car elle pourrait déplacer le curseur ou écrire dans le presse-papiers (OSC 52), et l'en-tête les compte, comme dans `[ANSI: 3 removed]`. `H` montre toujours les octets tels qu'ils sont, et une recherche porte sur le texte sans les séquences. Dans un fichier de plus de 16 Mio, lu à travers une fenêtre, les séquences apparaissent comme `·`, comme dans tout texte, et les couleurs sont celles des niveaux.
- **Suivre :** avec la dernière ligne à l'écran (End), les nouvelles lignes arrivent à mesure que le programme les écrit, et l'écran reste à la fin ; l'en-tête indique `[FOLLOW]`. Le fichier est examiné toutes les demi-secondes, aussi sur un partage réseau. Remonter, ou chercher, arrête le suivi ; End le reprend. Avec un filtre (`&`), les nouvelles lignes passent par lui. Si le fichier a rétréci ou changé au lieu de grandir (tourné ou réécrit), l'en-tête indique `(the file changed: R reloads)`, et rien n'est lu jusqu'à R. Un journal compressé n'est pas suivi.

## Patchs

Un `.patch` ou un `.diff`, ou tout texte qui commence comme l'un d'eux (`diff --git`, ou `---`, `+++` et `@@`), s'ouvre comme texte avec les couleurs d'un patch. Le Git diff (Ctrl+D) s'affiche de la même façon. L'en-tête le résume, comme dans `[12 files, +340 −98]`, et le pied de page dit où se trouve le haut de l'écran : `3/12 src/viewer.rs @@ 2/5`.

| Touche | Action |
|---|---|
| `]` `[` | fichier suivant ou précédent |
| `}` `{` | hunk suivant ou précédent |
| `Tab` | la liste des fichiers, avec `+` et `−` pour chacun ; des lettres la filtrent, `Enter` va à l'un d'eux |

Certains changements font plus que modifier des lignes, et passent facilement inaperçus à une lecture rapide. Ils sont montrés en rouge, et l'en-tête les compte comme `to check` :

- un fichier qui devient exécutable (`100755`), un lien symbolique (`120000`) ou un sous-module (`160000`) ;
- un chemin absolu, qui remonte avec `..`, qui entre dans `.git` (un hook est du code que Git exécute), ou qui contient des caractères de contrôle, de direction du texte ou invisibles (un nom comme `invoice‮fdp.exe` cache sa vraie extension).

L'en-tête compte aussi :

- `look unchanged` : une ligne retirée et une ligne ajoutée qui ne diffèrent que par ce qui ne se voit pas, comme des espaces, `\r`, des caractères invisibles ou des lettres qui se ressemblent (un `а` cyrillique pour un `a` latin). La paire est montrée en jaune ;
- `hunks with wrong counts` : un hunk dont la ligne `@@` ne correspond pas à ses lignes. L'index suit les lignes qui sont là, jamais les nombres ;
- `whitespace` : des lignes ajoutées avec une espace en fin de ligne, ou une espace avant une tabulation dans l'indentation, comme le signale `git diff --check`.

Une série de `git format-patch` montre chaque message dans la liste, par son sujet. Rien n'est jamais appliqué. Dans un fichier de plus de 16 Mio, lu à travers une fenêtre, les couleurs restent, mais il n'y a pas d'index : `]`, `}` et Tab le disent.

## Caractères de contrôle de direction

Certains caractères invisibles changent le sens d'écriture du texte et peuvent faire paraître un code différent de ce qu'il dit vraiment (Trojan Source, CVE-2021-42574). La visionneuse ne les cache jamais : chacun apparaît sous la forme d'un `·` rouge, et l'en-tête indique combien il y en a.

## Encodage du texte

Xylem trouve l'encodage seul, dans cet ordre : d'abord il décompresse le fichier, puis cherche un BOM (UTF-8, UTF-16 LE ou BE), puis de l'UTF-16 sans BOM, puis de l'UTF-8. Un fichier qui n'est rien de tout cela est un vieux texte : Xylem choisit CP850 (DOS, Europe occidentale) ou Windows-1252 en comptant les lettres accentuées. Les exports `.reg` de Windows sont en UTF-16 et s'ouvrent comme du texte normal.

**O** affiche le fichier dans l'encodage suivant : UTF-8, CP850, Windows-1252, CP437, Windows-1251, KOI8-R, UTF-16 LE, UTF-16 BE, puis de nouveau UTF-8. Le pied de page dit lequel, et l'en-tête montre son nom quand ce n'est pas de l'UTF-8. Si vous choisissez l'UTF-16 pour un fichier ouvert en hexadécimal, il passe en texte. Votre choix reste après avoir modifié le fichier et être revenu.

Pour toujours utiliser un seul encodage pour les vieux textes, au lieu de la devinette, réglez `legacy_charset` sur `cp850`, `cp1252` ou `cp437` (**K** à la page 2 de la [configuration](configuration.md)). La valeur par défaut est `auto`.

## L'inspecteur de données

En hexadécimal, `I` active l'inspecteur de données : un cadre qui dit ce que sont les octets sous un curseur en nombres et en dates, ce qu'un dump hexadécimal laisse au calcul mental. `I` à nouveau, ou Esc, le désactive.

Le curseur part du premier octet à l'écran et il est marqué dans ses deux chiffres et dans son caractère à droite. Les flèches le déplacent d'un octet et d'une ligne, PgUp et PgDn d'un écran, Home et End aux extrémités du fichier ; toute autre touche fait ce qu'elle fait en hexadécimal. Quand la vue bouge sans lui (la molette, une recherche, un saut à un décalage), le curseur suit, dans la même colonne.

Le titre du cadre est le décalage du curseur, en hexadécimal et en décimal. Chaque ligne est une lecture des octets qui commencent là, dans l'ordre little-endian et big-endian :

| Ligne | Ce qu'elle lit |
|---|---|
| `8 bits` | l'octet : décimal (et signé, quand il est négatif), hexadécimal, binaire, et son caractère quand c'est de l'ASCII imprimable |
| `16 bits`, `32 bits` | un entier, et sa valeur signée quand elle est négative |
| `64 bits`, `64 signed` | les mêmes huit octets, non signés et signés |
| `Float 32`, `Float 64` | un nombre à virgule flottante |
| `Unix time 32` | des secondes depuis 1970 |
| `Unix time 64` | des secondes depuis 1970, ou des millisecondes (`(ms)`) quand les secondes ne donnent pas de date |
| `FILETIME` | une date de Windows : des périodes de 100 ns depuis 1601 |

Les dates sont en UTC, et seulement de 1601 à 9999 : toute autre valeur affiche `—`, comme le fait une valeur quand le fichier se termine avant son dernier octet. Le cadre se tient en bas, sur les octets, et passe en haut quand le curseur s'y trouve ; un écran trop petit pour lui ne l'affiche pas.

## Le texte dans un fichier binaire

Dans un fichier qui n'est pas du texte (un exécutable, une image, une base de données, un document Office, un fichier de type inconnu), `H` après le dump ne montre que les suites de texte trouvées parmi ses octets, comme le fait la commande `strings`, et le cadre dit `STRINGS`. C'est là qu'on lit une version, un chemin, une adresse, un message ou un nom gardés dans un programme, sans l'exécuter.

```
000003ab   /lib64/ld-linux-x86-64.so.2
000020c1   __gmon_start__
0004a310 w Could not open the file
```

Chaque ligne est une suite de 4 caractères ou plus et le décalage, en hexadécimal, où elle commence dans le fichier. Une suite est du texte d'un octet par caractère ou de l'UTF-8 : le texte accentué apparaît donc ; un `w` marque une suite gardée en UTF-16, deux octets par caractère, comme les programmes Windows gardent les leurs. Une suite de plus de 100 caractères continue sur la ligne suivante, avec son propre décalage.

- **`F`, `B`, `/`** cherchent dans les suites, et `Space` va à la suivante trouvée.
- **`g`** demande un décalage et va à la suite qui le contient, ou à la première après lui.
- **`H`** revient à la vue dans laquelle le fichier s'est ouvert ; de là, `H` montre l'hexadécimal au décalage de la suite qui était en haut, pour voir les octets autour. `D` va au dump.

Un fichier texte n'a pas cette étape dans `H` : ses suites seraient le texte lui-même.

Rien dans le fichier n'est interprété : les octets sont seulement regardés. Les caractères de contrôle et ceux qui changent la direction du texte terminent une suite et ne sont jamais montrés. Au plus les 64 premiers MiB du fichier sont regardés, dans le temps que la visionneuse accorde à un fichier, et jusqu'à 500 000 suites sont gardées ; quand cela s'arrête avant la fin, la note dit combien a été regardé.

## Gros fichiers

Avec **V**, un fichier sur disque de plus de 16 Mio n'est pas chargé : la visionneuse garde les lignes proches de l'écran, environ 2 000, et lit les autres dans le fichier à mesure qu'il avance, sans bloquer l'écran. Une ligne pas encore lue s'affiche comme `…` un instant. Le fichier n'a ainsi pas de limite de taille, et la mémoire utilisée ne grandit pas avec lui.

- **Les lignes sont comptées en arrière-plan.** Le pied de page affiche `Line 1 of 1,234,567+ (counting…)` puis le total. **End** et **g** vont à toute ligne déjà comptée. Esc arrête le comptage, et ce qui a été compté reste.
- **La recherche** (`F`, `B`, `/`, `\`, Space) parcourt le fichier en arrière-plan : le pied de page affiche `Searching... line 1,200,000 (Esc stops)`, et l'écran va à l'occurrence quand elle est trouvée.
- **Le filtre de lignes** (`&`) parcourt tout le fichier en arrière-plan, et les lignes apparaissent à mesure qu'elles sont trouvées, jusqu'à 1 000 000. Esc l'arrête et garde ce qui a été trouvé.
- **L'hexadécimal** (`H`) lit les octets là où se trouve l'écran, et sa recherche parcourt aussi le fichier.
- **Un autre encodage** (`O`) relit les lignes ; en UTF-16 elles sont recomptées, car une ligne se termine ailleurs.
- **Pas de coloration syntaxique ni de Markdown rendu** : tous deux lisent le texte depuis le début.
- **Une ligne de plus de 1 Mio** est coupée à l'écran et se termine par `…` ; l'hexadécimal la montre en entier.
- **Si le fichier change** pendant qu'il est ouvert, l'en-tête indique `(the file changed: R reloads)`, et **R** le relit et revient à la ligne où il était.
- **Un Batch** (`Ctrl+B`) sur le texte lit toujours le fichier en mémoire, jusqu'à la limite de taille ci-dessous, et le signale quand ce n'est pas tout le fichier.

Pour atteindre une ligne, la visionneuse note où commence chaque 256e ligne, environ 8 octets pour 256 lignes, uniquement en mémoire. Les contrôles de direction du texte sont comptés sur tout le fichier en même temps que les lignes (en UTF-8), et l'en-tête montre combien en ont été trouvés jusque-là.

Un fichier compressé, une entrée d'archive, un fichier sur une machine distante et Autoview ne sont pas lus ainsi : on ne peut pas sauter à l'intérieur, ils suivent donc la limite de taille ci-dessous.

## Limite de taille

Dans ces cas, et pour les fichiers jusqu'à 16 Mio, la visionneuse ne lit que le début d'un fichier trop gros, et l'en-tête indique `(showing first N MiB)`. La quantité lue dépend de l'option `viewer_max_size` (**L** à la page 2 de la [configuration](configuration.md)) : `auto`, `16`, `64`, `256` ou `1024` (Mio). Avec `auto`, la valeur par défaut, la limite est 1/32 de la RAM de la machine, jamais moins de 16 Mio ni plus de 256 Mio (16 Mio si la RAM ne peut pas être lue). L'écran de configuration affiche la valeur utilisée, par exemple `auto (256 MiB)`.

Deux cas font exception. Autoview lit toujours 1 Mio. Un fichier sur une machine distante (SFTP) est lu jusqu'à 16 Mio au plus, car Esc ne peut pas annuler cette lecture.

Une limite plus grande coûte de la mémoire et du temps : avec `1024`, un texte compressé qui se décompresse jusqu'à cette taille occupe environ 2 Gio de RAM. Les lignes très courtes coûtent plus que leurs octets, car chaque ligne a sa propre gestion, et il en va de même pour les tabulations et les caractères de contrôle de direction cachés : la visionneuse garde des lignes jusqu'à environ deux fois la limite de taille en mémoire et, au-delà, l'en-tête indique `(showing first N lines)`. Un journal de lignes ordinaires (environ 100 octets) n'est jamais coupé pour cette raison.

## Fichiers compressés

Les fichiers qui se terminent par `.gz`, `.xz`, `.zst` ou `.bz2` s'ouvrent décompressés, en texte. Xylem regarde les premiers octets du fichier, pas le nom, et n'ouvre qu'un seul niveau : un `.gz` dans un `.gz` reste compressé. L'en-tête affiche `gzip → N bytes` (le format et la taille après décompression).

La décompression a des limites. La visionneuse lit jusqu'à la limite de taille, prend au plus 3 s et utilise au plus 64 Mio de mémoire pour le dictionnaire xz ou la fenêtre zstd. Dans Autoview, les limites sont 1 Mio, 100 ms et 16 Mio. Quand la limite de sortie ou de temps est atteinte, l'en-tête indique `(showing first N bytes decompressed)`. Une note dit ce qui s'est passé :

- `decompression stopped after 3 s` (100 ms dans Autoview)
- `compressed data truncated or corrupt` (données compressées tronquées ou corrompues)
- `needs more than 64 MiB of memory to decompress` (16 Mio dans Autoview, avec ` (V to view)` quand les 64 Mio de V peuvent suffire)

La note disparaît à la première touche, mais l'en-tête garde le problème : `(truncated or corrupt)`, `(incomplete: …)` quand la limite de mémoire a arrêté la décompression en cours de route, ou `(not decompressed: …)` quand rien n'a pu être décompressé (les octets bruts sont alors affichés en hexadécimal).

Autoview affiche la note dans son titre. En mode hexadécimal (`H`), on voit les octets décompressés. Les couleurs suivent le nom sans l'extension de compression : `app.rs.gz` est coloré comme du Rust.

Pour un `.tar.gz` (ou `.tar.xz`...), la note dit `TAR archive: Alt+F5 opens it as a folder` (Alt+F5 l'ouvre comme un dossier).

Pour voir les octets compressés, désactivez `viewer_decompress` (**J** à la page 2 de la [configuration](configuration.md)).

## Mode tableau

Les feuilles de calcul, CSV, DBF, SQLite et Parquet s'ouvrent en grille, avec un filtre SQL : voir [Tableaux](tables.md).

Voir aussi : [rechercher dans les fichiers marqués](search.md).
