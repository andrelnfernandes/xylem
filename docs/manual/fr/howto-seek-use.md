# Utiliser les fichiers trouvés par seeK

Cette procédure trouve les fichiers JPG de plus de 1 Mo sous `~/projects`, les
place dans un zip, et écrit un fichier CSV avec le nom et la taille de chacun.

## Étapes

1. Dans l'arborescence, placez le curseur sur `projects` et appuyez sur `K`.
2. Saisissez `ext = 'jpg' AND size > 1000000` et appuyez sur Enter. La fenêtre
   de fichiers liste les 12 fichiers trouvés.
3. Appuyez sur Ctrl+T. Les 12 fichiers sont marqués.
4. Appuyez sur Ctrl+F5, saisissez `big-photos.zip` et appuyez sur Enter. Le
   pied de page affiche `Archived 12 files into
   /home/user/projects/big-photos.zip`.
5. Appuyez sur Ctrl+B, saisissez `big-photos.csv` et appuyez sur Enter. Xylem
   demande une ligne à écrire pour chaque fichier marqué.
6. Saisissez `%N;%S` et appuyez sur Enter. Le pied de page affiche `Wrote 12
   lines to /home/user/projects/big-photos.csv`.

![Les six étapes : la condition et Enter, Ctrl+T, Ctrl+F5 créant big-photos.zip, Ctrl+B nommant big-photos.csv, et la ligne %N;%S l'écrivant](../../screenshots/howto-seek-use.gif)

`big-photos.csv` contient alors une ligne par fichier, comme
`DSC_01.jpg;1777400`. Dans la ligne, `%N` est le nom et `%S` la taille ; en
minuscules (`%n`, `%s`), ils sortent entre guillemets pour le shell.
[Batch](execute.md#batch-ctrlb) liste les autres : le chemin, le dossier, le
nom sans extension.

## Autres choses à en faire

La liste de seeK est une liste de fichiers comme une autre. Avec les fichiers
marqués :

| Pour | Appuyez sur |
|---|---|
| les copier dans un dossier | Ctrl+C |
| les copier en gardant leurs dossiers | Alt+C ([comment](howto-copy-with-paths.md)) |
| les déplacer | Ctrl+M |
| les supprimer, ou les envoyer à la corbeille | Ctrl+D |
| les renommer avec un compteur | Ctrl+R ([comment](howto-rename-mask.md)) |
| les utiliser dans une commande shell | Alt+X, puis Alt+O les saisit ([comment](howto-terminal-tagged.md)) |
| écrire un script avec une commande par fichier | Ctrl+B, un nom finissant par `.sh`, et une ligne comme `convert %f %b.png` |

Esc revient au dossier, sans la recherche ; les marques restent.

Voir aussi : [seeK](sql.md), [Marquage et opérations groupées](tagging.md),
[choisir des fichiers avec une condition](howto-sql-filter.md).
