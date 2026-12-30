# Chercher dans tout le disque avec un catalogue

Cette procédure crée un catalogue du disque, puis y trouve tous les fichiers
`.mp4`, y compris dans des dossiers hors de l'arborescence.

## Étapes

1. Dans l'arborescence, placez le curseur sur `projects` et appuyez sur `K`.
2. Appuyez sur Alt+N, puis sur `F`. Xylem parcourt le disque où se trouve
   `projects`, depuis son haut, et garde le nom, la taille, les dates et le
   propriétaire de chaque fichier. Une ligne s'ajoute aux index : `Files of
   the disk /home`, avec son nombre de fichiers et la date.
3. Appuyez sur Esc, puis sur Tab. La rangée `Where` passe à `the whole disk`.
4. Saisissez `ext = 'mp4'`. Les résultats viennent d'abord du catalogue ; la
   ligne sous `Where` dit ensuite que le disque a été vérifié : `/home ·
   checked the disk since the catalog of …: 33 folders, 0 new files`.
5. Appuyez sur Enter. Les résultats sont hors de l'arborescence de la fenêtre,
   donc la boîte demande si le haut du disque devient l'arborescence. Appuyez à
   nouveau sur Enter : la fenêtre de fichiers liste les fichiers.

![Les cinq étapes : K sur projects, Alt+N et F créant le catalogue, Esc et Tab vers tout le disque, ext = 'mp4' trouvé à partir du catalogue, et Enter deux fois listant les 2 fichiers](../../screenshots/howto-seek-disk.gif)

Quand le haut du disque devient l'arborescence, ce qui avait été lu avant est
abandonné, marques comprises. Esc à la question garde l'arborescence telle
qu'elle était.

## Avec et sans catalogue

Sans catalogue, seeK sur tout le disque parcourt tous les dossiers à chaque
recherche, ce qui prend à peu près le temps de `find /`. Avec un catalogue,
les résultats du catalogue arrivent en quelques secondes, puis le parcours
s'exécute comme avant, pour ajouter ce qui est nouveau et retirer ce qui a
disparu. Quand le parcours se termine, la réponse est la même dans les deux
cas.

Le catalogue prend environ 60 octets par fichier dans le cache de Xylem
(`~/.cache/xylem/catalog`). Sur un disque Linux de 1,8 million de fichiers, il
a pris environ 20 secondes à faire et 110 Mo. Il contient les noms, les
tailles, les dates et les propriétaires, non le texte des fichiers : une
recherche de mots sur tout le disque lit toujours les fichiers, et demande
d'abord.

Le catalogue ne se met pas à jour tout seul. Enter sur sa ligne dans les index
(Alt+N) le refait.

## Quand le résultat diffère de vos attentes

- **Pas de `the whole disk` dans la rangée.** Sur une autre machine, dans une
  archive et sur un montage cloud, seeK ne cherche pas dans tout le disque.
- **Un fichier que vous venez de créer manque d'abord.** Le catalogue ne l'a
  pas ; le parcours le trouve un instant plus tard.
- **Des fichiers cachés manquent.** Le parcours les laisse de côté tant que
  les fichiers cachés ne sont pas affichés dans l'arborescence.

Voir aussi : [tout le disque](sql.md#tout-le-disque),
[un catalogue du disque](sql.md#un-catalogue-du-disque),
[la place que prennent les index](howto-seek-space.md).
