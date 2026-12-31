# Voir et libérer la place des index

Cette procédure liste les index gardés par seeK, avec ce que chacun prend, et
en supprime un.

## Étapes

1. Dans l'arborescence, appuyez sur `K` pour ouvrir la boîte seeK.
2. Appuyez sur Alt+N. Les index s'ouvrent, une ligne pour chacun : un index de
   mots avec sa taille, un catalogue d'un disque avec son nombre de fichiers,
   et la date de création de chacun. Ici, `W` et `F` en créent d'abord un de
   chaque.
3. Allez sur l'index à supprimer et appuyez sur Del. Xylem demande : `Delete
   the index of the words of /home/user/projects? (it can be made again)`.
4. Appuyez sur `Y`. Le pied de page affiche `The index of /home/user/projects
   was deleted`, et sa ligne disparaît.

![Les quatre étapes : K, Alt+N avec W et F créant un index et un catalogue, Del sur l'index, et Y le supprimant](../../screenshots/howto-seek-space.gif)

Supprimer un index libère sa place et rien d'autre : aucun fichier du dossier
n'est touché. seeK lit ensuite à nouveau les fichiers, comme avant l'index.

## Combien de place

Un index de mots prend une place proportionnelle au texte des fichiers qu'il
couvre. Mesuré sous Linux, avec l'`index_ignore` par défaut :

| Dossier | Fichiers | Index | Créé en | Mis à jour en |
|---|---|---|---|---|
| le source de Xylem (148 Mo, dont environ 9,3 Mo de texte) | 19 810, dont 3 505 texte | 3,9 Mo | 1,1 s | 0,3 s |
| le dossier personnel de l'auteur | 949 174, dont 447 112 texte | environ 1 Go | 6 min 21 s | 12 s |

Un catalogue d'un disque prend environ 60 octets par fichier : 110 Mo pour
1,8 million de fichiers.

Les index sont gardés dans le cache de Xylem, dans des dossiers que vous seul
pouvez lire :

| | Linux, macOS, BSD | Windows |
|---|---|---|
| Index de mots | `~/.cache/xylem/index` | `%LOCALAPPDATA%\xylem\cache\index` |
| Catalogues | `~/.cache/xylem/catalog` | `%LOCALAPPDATA%\xylem\cache\catalog` |

Hors Windows, `XDG_CACHE_HOME` déplace `~/.cache`. Supprimer ces dossiers
supprime tous les index ; Alt+N n'en liste alors aucun.

La ligne du haut des index les compte : `1 index kept in Xylem's cache`.

Voir aussi : [un index](sql.md#la-place-que-prend-un-index),
[indexer un dossier](howto-seek-index.md),
[trouver ce qui remplit le disque](howto-disk-space.md).
