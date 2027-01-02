# Comparaisons

## Un remerciement

J'utilise une variante de XTree depuis les années 1990, et j'ai une licence
payée de ZTreeWin depuis 2013. Pour moi, ZTreeWin reste le meilleur
gestionnaire de fichiers en mode texte qui existe : rapide, prévisible,
entièrement piloté au clavier, et construit autour d'une manière de travailler
(lire l'arborescence, marquer des fichiers dans des branches entières, agir sur
les fichiers marqués) qu'aucun autre gestionnaire de fichiers n'a égalée. Kim
Henkel fait vivre la manière XTree sous Windows depuis des décennies, et Xylem
n'existerait pas sans ce travail.

Xylem n'a pas vocation à remplacer ZTreeWin. Il est né parce que je voulais la
même manière de travailler sous Linux. Il est libre et fait d'abord pour Linux.
Il se compile aussi pour Windows, parce que Rust le rend facile, mais ce n'est
pas un objectif pour moi : sous Windows, ZTreeWin vaut largement sa licence :
[ztree.com](https://www.ztree.com/), et le
[forum](https://groups.io/g/ZTreeWin) de ses utilisateurs.

La visionneuse lit les Norton Guides, les fichiers d'aide de DOS et de Clipper,
grâce à Dave Pearson, qui a décrypté leur format dans les années 1990 et les
garde lisibles depuis :
[davep.org/norton-guides](https://www.davep.org/norton-guides/).

## Autres gestionnaires de fichiers pour le terminal

Il existe beaucoup de bons gestionnaires de fichiers pour le terminal, et la
plupart des personnes qui essaient Xylem en utilisent déjà un. Voici ce qui
les distingue, aussi honnêtement que je peux le dire. Vérifié dans la
documentation de chaque projet en novembre 2026 ; ces programmes évoluent
vite, donc si quelque chose ici n'est plus à jour, ouvrez une issue.

| Programme | Disposition | Connu pour |
|---|---|---|
| ranger | trois colonnes (parent, courant, aperçu) | touches vi, aperçus par des scripts, extensible en Python |
| lf | trois colonnes, comme ranger | un seul petit binaire, rapide, des commandes shell comme extensions |
| yazi | trois colonnes | la vitesse (tout est asynchrone), l'aperçu des images, des plugins Lua avec un gestionnaire de paquets, SFTP intégré |
| superfile | plusieurs panneaux côte à côte | un look moderne, l'aperçu des images, des thèmes |
| nnn | une liste | minuscule et rapide, une sélection entre répertoires, un mode d'occupation du disque, de nombreux plugins |
| Midnight Commander (mc) | deux panneaux | le classique : son propre visualiseur et éditeur, SFTP et archives comme dossiers, les résultats de Find file dans un panneau |
| vifm | deux panneaux | les touches et commandes de vim, les résultats de `:find` comme liste de travail, une vue en arborescence |
| broot | une arborescence qui tient dans l'écran | recherche floue dans toute l'arborescence, tailles, une zone de préparation (staging) pour agir sur des fichiers de nombreux dossiers |
| far2l | deux panneaux | Far Manager pour Linux, avec ses plugins : SFTP, SMB, NFS, WebDAV et S3 (NetRocks), un éditeur hexadécimal, des scripts Python |

**Ce qui distingue Xylem.** L'arborescence est lue en mémoire, et une touche
affiche dans une seule liste les fichiers de toute une branche, ou de tout ce
qui a été lu (Branch, Showall), restreints par nom, date et taille (Filespec)
ou par une condition SQL (seeK, `K`), avec les octets correspondants et ceux marqués
comptés au fur et à mesure. Marquez-y ce que vous voulez et copiez, déplacez,
renommez ou supprimez le tout en une fois. Plusieurs des programmes ci-dessus
peuvent aussi rassembler dans une liste des fichiers de nombreux dossiers (le
panelize de mc, les vues personnalisées de vifm, les résultats de recherche de
yazi, la zone de préparation de broot), ou garder une sélection entre dossiers
(nnn, yazi) ; dans Xylem, cette liste est la manière de travailler en
permanence, et non le résultat d'une recherche. En plus de cela, aucun des
autres ne réunit dans un même programme :

- des tableaux avec filtre SQL pour les feuilles de calcul, CSV, SQLite (avec
  `JOIN`) et Parquet, et leurs enregistrements transformés en script, en page
  ou en base de données (Batch). Un plugin de yazi basé sur DuckDB affiche un
  aperçu et un résumé des fichiers CSV et Parquet, sans filtre, requête ni
  export ;
- des rapports sur les fichiers auxquels vous ne faites pas confiance : les
  macros, modèles distants et textes cachés des documents Office, les
  protections et les signes d'un packer dans les exécutables, les noms à
  vérifier dans un patch, sans rien exécuter de leur contenu ;
- les fichiers et dossiers en double, même sur Google Drive sans les
  télécharger ;
- des bandes dessinées lues case par case, et des PDF lus en Rust par un
  processus que, sous Linux, le noyau enferme avant qu'il lise un octet du
  fichier ;
- un terminal intégré dont l'arborescence suit le `cd` du shell ;
- les fichiers venus de l'extérieur traités partout comme hostiles, avec une
  limite sur tout ce qui est lu ([Sécurité](security.md)).

**Là où les autres sont en avance.** L'aperçu des images dans plus de terminaux et pour plus de formats (yazi,
superfile, ranger) : Xylem dessine PNG, JPEG, GIF, WebP et BMP avec les
graphismes du terminal seulement dans Kitty et Ghostty, et en demi-blocs
ailleurs. Un système de plugins et les plugins déjà écrits pour lui (yazi, nnn,
ranger, lf, far2l) : Xylem n'en a pas, seulement eXecute et Batch. Les touches
vi dès le départ (ranger, lf, yazi, vifm), là où Xylem a ses propres commandes
d'une lettre. Des années d'usage par beaucoup de monde, et des versions macOS
testées, là où Xylem est nouveau et essayé sur deux Mac seulement (un Intel, un
Apple silicon).

## Noms

Xylem est un projet indépendant, écrit de zéro. Il n'est ni affilié, ni
approuvé, ni lié à Zedtek, Inc. (ZTreeWin), aux propriétaires de XTree ou aux
auteurs des autres programmes cités sur cette page, et il ne contient aucun
code provenant d'eux. Leurs noms ne sont cités que pour décrire ce qui a
inspiré Xylem et la façon dont il se compare. XTree, ZTree et ZTreeWin sont
des marques de leurs propriétaires respectifs.
