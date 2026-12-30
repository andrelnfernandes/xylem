# Indexer un dossier pour trouver les mots aussitôt

Cette procédure crée un index des mots de `~/projects`, pour que seeK réponde
à une recherche de mots à partir de l'index au lieu de lire les fichiers.

## Étapes

1. Dans l'arborescence, placez le curseur sur `projects`, appuyez sur `K` et
   saisissez `landlock`. La rangée `Text` dit que les fichiers ont été lus sur
   le disque : `○ 93 files read from the disk, no index here`.
2. Appuyez sur Alt+N. Les index s'ouvrent ; le pied de page nomme le dossier
   que W indexe : `W words of ~/projects`.
3. Appuyez sur `W`. Xylem lit les fichiers texte du dossier et de ses
   sous-dossiers et garde leurs mots. Le pied de page dit ce qu'il a fait :
   `Indexed /home/user/projects: 64 files indexed, 0 already up to date; left
   out: 29 binary`.
4. Appuyez sur Esc. La boîte cherche à nouveau, et la rangée `Text` dit
   maintenant `● the index of this folder answered for all 93 files`.

![Les quatre étapes : landlock lu sur le disque, Alt+N, W indexant le dossier, et Esc avec l'index qui répond](../../screenshots/howto-seek-index.gif)

Alt+W dans la boîte fait les étapes 2 et 3 en une touche.

## Le tenir à jour

L'index ne se met pas à jour tout seul. Un fichier modifié après son
indexation (taille ou date différente) est relu par la boîte : la réponse n'est
donc jamais fausse, seulement plus lente. Pour mettre l'index à jour, ouvrez
les index avec Alt+N et appuyez sur Enter sur sa ligne : seuls les fichiers
modifiés sont relus, et ceux qui ont disparu sont retirés.

Sur le dossier personnel de l'auteur, 949 174 fichiers, le premier index a pris
6 minutes et 21 secondes ; sa mise à jour après la modification de 27 fichiers
a pris 12 secondes.

## Ce qu'il coûte

L'index est une copie des mots des fichiers texte, conservée dans le cache de
Xylem (`~/.cache/xylem/index`). Sa taille suit la quantité de texte, non la
taille du dossier : les fichiers binaires sont seulement marqués comme
binaires. Un dossier de code source ou de journaux peut avoir un index proche
de la moitié de son texte ; un dossier de photos et de vidéos, un petit.
[La place que prend un index](sql.md#la-place-que-prend-un-index) donne les
mesures, et [une autre procédure](howto-seek-space.md) montre comment voir et
supprimer les index.

Laissés hors de l'index : les fichiers binaires, les fichiers de plus de
64 Mio, les liens symboliques, et les dossiers et fichiers de `index_ignore`
(`.git`, `target`, `node_modules`, `.ssh`, `.gnupg`, `.env`, `*.key`, `*.pem`,
`id_rsa`, `id_ed25519`). La boîte les lit elle-même, et la rangée `Text`
affiche alors `◐` et l'endroit où se trouvent la plupart d'entre eux.

## Quand indexer

- **Utile :** un dossier où vous cherchez souvent des mots, avec beaucoup de
  texte : code, notes, journaux, courrier exporté en texte.
- **Inutile :** un dossier où vous cherchez une seule fois, ou un dossier de
  photos, de vidéos et d'archives, où il y a peu de texte à garder. Une
  recherche par nom, date ou taille n'a jamais besoin d'un index.

Voir aussi : [seeK](sql.md#un-index),
[trouver des fichiers par les mots](howto-seek-words.md),
[un catalogue de tout le disque](howto-seek-disk.md).
