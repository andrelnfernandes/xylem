# Trouver des fichiers par les mots qu'ils contiennent

Cette procédure trouve les fichiers sous `~/projects` qui mentionnent
`landlock`, dans leur nom ou dans leur texte, puis ne garde que les gros avec
une condition.

## Étapes

1. Dans l'arborescence, placez le curseur sur `projects` et appuyez sur `K`. La
   boîte seeK s'ouvre, cherchant dans le dossier et ses sous-dossiers.
2. Saisissez `landlock`. Les fichiers qui ont un mot commençant ainsi
   apparaissent au fil de la frappe, chacun avec la première ligne où il a été
   trouvé.
3. Appuyez sur Ctrl+U et saisissez `words('landlock*') AND size > 50000`. La
   même recherche, désormais sous forme de condition SQL, avec une taille en
   plus.
4. Appuyez sur Enter. La fenêtre de fichiers liste les fichiers trouvés.

![Les quatre étapes : K sur projects, landlock saisi avec les 2 fichiers qu'il trouve, la condition avec words() et une taille, et Enter listant les 2 fichiers](../../screenshots/howto-seek-words.gif)

Le titre de la fenêtre de fichiers affiche la recherche : `seeK: words('landlock*') AND
size > 50000 · in ~/projects and subfolders (2)`. Esc revient au dossier,
sans la recherche. `K` rouvre la boîte avec le même texte, pour le modifier.

## Des mots ou une condition

Ce qui est saisi est lu comme des mots, sauf s'il contient `=`, `<`, `>`,
`!`, une parenthèse ou un texte entre guillemets. La ligne de la boîte
commence par `Words ▸` ou `SQL ▸`, et la rangée `↳` en dessous dit comment
elle a été lue.

| Saisi | Trouve |
|---|---|
| `landlock` | les fichiers avec `landlock` dans le nom, ou un mot du texte qui commence ainsi |
| `landlock seccomp` | les fichiers avec les deux mots, chacun dans le nom ou le texte, dans n'importe quel ordre |
| `words('landlock*')` | la même chose que `landlock` pour le texte, à l'intérieur d'une condition |
| `content LIKE '%Landlock::new%'` | les fichiers dont le texte contient ce morceau, n'importe où dans un mot |

La casse et les accents ne comptent pas : `acao` trouve `Ação`.

## Ce qui est lu

Sans [index](howto-seek-index.md), la boîte lit le texte de chaque fichier que
le reste de la condition laisse ouvert, dès que vous arrêtez de taper. La
rangée `Text` les compte : `○ 93 files read from the disk, no index here`. Esc
arrête la lecture et garde ce qui a été trouvé.

Les fichiers binaires ne sont pas lus, et ne sont donc pas trouvés par leur
texte : un octet zéro dans les 8 premiers Kio rend un fichier binaire. Les
fichiers PDF et Office sont binaires ici : la condition les atteint par leurs
métadonnées (`title`, `author`, `pages`), non par leur texte. Les fichiers de
plus de 256 Mio et les liens symboliques ne sont pas lus non plus.

## Quand le résultat diffère de vos attentes

- **`No column "landlock"`.** Un mot a été placé dans une condition sans
  `words()` : `landlock AND size > 50000` lit `landlock` comme une colonne.
- **Un fichier dont vous savez qu'il contient le mot manque.** Il est peut-être
  binaire, un PDF, ou hors de l'endroit indiqué dans la rangée `Where`. Quand
  rien n'est trouvé, la boîte dit combien de fichiers n'ont pas été lus, et
  pourquoi.
- **La boîte demande avant de lire.** Elle le fait quand les fichiers à lire
  dépassent 2 Gio au total, sont sur une autre machine, ou sur tout le disque.

Voir aussi : [seeK](sql.md), [un index des mots](howto-seek-index.md),
[utiliser les fichiers trouvés par seeK](howto-seek-use.md).
