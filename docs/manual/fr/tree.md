# La fenêtre d'arborescence

L'arborescence affiche les répertoires qui ont été lus (chargés en mémoire). La
fenêtre de fichiers située en dessous liste les fichiers du répertoire sous le
curseur.

## Se déplacer

| Touche | Action |
|---|---|
| ↑ ↓ PgUp PgDn Home End | déplacer le curseur |
| → ou `+` | lire le répertoire, s'il ne l'est pas encore, et le déplier : ses fichiers s'affichent, et ses sous-répertoires sont listés, pas encore lus |
| ← | le replier (ou aller au parent) |
| `-` | libérer la branche de la mémoire : ce qui y a été lu est oublié, marques comprises, et le répertoire reste non lu |
| Backspace | aller au répertoire parent |
| Space | descendre d'une ligne |
| Shift+lettre, 0–9 | répertoire suivant commençant par ce caractère |
| `\` ou `/` | [Treespec](treespec.md) : aller à un répertoire en tapant son chemin |
| Enter ou Tab | aller à la fenêtre de fichiers, en lisant d'abord le répertoire s'il ne l'est pas encore, comme le fait → (Tab change de fenêtre en [écran partagé](split.md)) |

Dans l'arborescence, un `+` sur le connecteur (`├─+`) signale un répertoire
replié contenant des sous-répertoires, et un `?` (`├─?`) un répertoire pas
encore lu, dont on ne sait pas s'il a des sous-répertoires.

## Lecture (Logging)

Un répertoire n'est lu que lorsque vous le demandez. Amener le curseur sur un
répertoire non lu affiche `Not logged` dans la fenêtre de fichiers, et →, `+` ou Enter
le lit. Au démarrage, et avec `L`, la racine est lue et dépliée ; ses
sous-répertoires, non. Aller à un répertoire par son chemin
([Treespec](treespec.md)) le lit aussi.

`*` lit et déplie toute la branche sous le curseur ; pendant une lecture longue,
la progression s'affiche dans le pied de page et `Esc` annule. **F3** (ou F2)
relit le répertoire depuis le disque. Xylem surveille aussi le répertoire
courant de chaque fenêtre et le relit automatiquement lorsqu'un autre programme
le modifie (au plus une fois par demi-seconde, après toute opération en cours) ;
les autres répertoires nécessitent toujours F3.

`L` ([Log](treespec.md)) ouvre un autre répertoire dans la fenêtre.

## Listes de fichiers

- `B` (Branch) : les fichiers de toute la branche, en la lisant d'abord.
- `S` (Showall) : les fichiers de tout ce qui a été lu.
- Ctrl+S : Showall des seuls fichiers marqués.
  Les fichiers démarqués y restent jusqu'à ce que la liste soit relue (F3) ;
  sans plus aucune marque, tous les fichiers réapparaissent.
- `F` ([Filespec](filespec.md)) : quels fichiers afficher, par nom, date et taille.
- `W` ([une condition SQL](sql.md#une-condition-sql-w)) : quels fichiers afficher, selon une condition sur leur nom, taille, date et emplacement ; `Ctrl+W` sur les marqués.
- `P` ([boîte de recherche](sql.md#la-boîte-de-recherche-p)) : recherche les fichiers lus par mots au fil de la frappe, avec extraits ; `Ctrl+P` sur les marqués.
- `Alt+N` ([index](sql.md#mots-entiers-et-un-index--words)) : indexe les mots des fichiers lus de la branche, pour que `words()` dans W réponde instantanément.

Dans Branch et Showall, `\` va au répertoire du fichier sélectionné. `B` à nouveau revient
à la liste du répertoire lui-même.

## Commandes dans l'arborescence

| Touche | Action |
|---|---|
| `T` / `U` / `I` | marquer / démarquer / inverser les fichiers du répertoire ([marquage](tagging.md)) |
| `M` | créer un sous-répertoire |
| `R` | renommer le répertoire |
| `D` ou Del | supprimer le répertoire, s'il est vide ([supprimer](delete.md)) |
| Alt+L | Log ici : faire de ce répertoire la racine de l'arborescence |
| Alt+G | [Graft](#graft) : déplacer le répertoire, avec tout son contenu, dans un autre dossier |
| Alt+P | Prune : supprimer le répertoire avec tout son contenu |
| `O` ou Ctrl+Z | Oops : restaurer ce qui a été envoyé à la corbeille |
| `N` | modifier la date du répertoire ([dates](attributes.md)) |
| `C` / Alt+C | [Comparer](compare.md) avec l'autre fenêtre / toute la branche |
| `A` | Avail : systèmes de fichiers montés ([informations](info.md)) |
| Alt+I | Info : détails du répertoire |
| Alt+K | tailles, nombres de fichiers ou pourcentages à côté de chaque répertoire |
| `Y` | copier le chemin du répertoire dans le presse-papiers |
| `X` | [eXécuter](execute.md) une commande shell |
| Alt+X | le [terminal intégré](terminal.md) |
| F8 | [écran partagé](split.md) |
| F11 / Alt+B | [signets](bookmarks.md) ; Ctrl+B en enregistre un |

## Graft

Alt+G déplace le répertoire sous le curseur, avec tout son contenu, à un autre endroit : la branche est coupée là où elle est et greffée là où vous le dites. Xylem demande la destination, que F2 choisit dans une arborescence et que ↑ reprend parmi les lieux déjà utilisés, et la lit comme `mv` en lit une :

- un dossier qui existe reçoit la branche en lui, sous le même nom : `core` greffé sur `~/projects/harbour` devient `~/projects/harbour/core` ;
- un nom que rien ne porte encore, dans un dossier qui existe, est le nouveau nom de la branche : `~/projects/harbour/base` y déplace `core` et le renomme `base`.

Un chemin relatif part d'à côté du répertoire, donc `..` est un niveau plus haut. Avant de rien déplacer, Xylem montre le chemin qu'aura la branche et attend `Y`. Ensuite le curseur est sur la branche à son nouvel endroit, quand cet endroit est dans l'arborescence.

Au sein d'un disque, Graft est un seul renommage : il prend le même temps pour dix fichiers que pour un million, et soit toute la branche se déplace, soit rien.

Il est refusé quand la destination est dans la branche elle-même (par un lien aussi), quand le nom y est déjà pris (rien n'est jamais remplacé, et deux dossiers ne sont jamais fusionnés), sur la racine de l'arborescence, sur une machine distante et dans une archive. Les marques des fichiers de la branche sont perdues, comme lors d'un renommage.

### Vers un autre disque

Un renommage n'atteint pas un autre disque ; là, Graft copie donc la branche puis supprime l'original. La question le dit avant que rien ne commence :

```
Another disk: copy 1,204 files (3.1 GiB) to /mnt/data/core and delete the original?
```

Avec `Y`, les étapes sont les suivantes, et la ligne de progression nomme celle qui est en cours :

1. La branche est copiée dans un dossier caché à côté de la destination (`.core.xy-<numéro>.tmp`), avec les permissions et la date de chaque fichier ; les liens sont copiés comme des liens. Esc l'arrête.
2. Une fois tout copié, chaque fichier est vérifié et l'original est relu : si quelque chose y a changé entre-temps, le Graft s'arrête. Le dossier caché prend alors le nom de la branche.
3. Alors seulement l'original est supprimé.

Si la copie échoue ou est arrêtée (étapes 1 et 2), ce qui a été copié est supprimé et la branche reste où elle était, entière : `Graft stopped, nothing was moved`, et la raison. À partir de l'étape 3, la copie est complète à la destination ; une erreur ou un Esc à ce moment laisse une partie de l'original en place, et le message dit où.

Avant de demander, Graft refuse une branche qu'il ne pourrait pas copier entière : une branche qui contient un tube, un socket ou un périphérique, qui a un autre disque monté à l'intérieur, qui a un dossier illisible, qui est plus grande que la place libre à la destination, ou qui est sur un montage cloud (rclone), où il vaut mieux déplacer les fichiers avec Alt+M.

Une copie n'est pas un renommage dans ce qu'elle conserve. Le propriétaire et le groupe des fichiers deviennent les vôtres, les attributs étendus et les ACL ne sont pas copiés, et les fichiers qui étaient des liens physiques les uns des autres deviennent des fichiers séparés. Si Xylem est tué pendant la copie, le dossier caché reste à la destination, et l'original est entier.

### Graft ou Move

[Move](copy-move.md) prend des fichiers, jamais un répertoire : un dossier va ailleurs soit entier, par Graft, soit fichier par fichier, par un Move des fichiers qu'il contient.

| | Graft (Alt+G) | Move avec chemins (Alt+M) |
|---|---|---|
| Ce qui se déplace | le répertoire lui-même, avec tout son contenu | les fichiers marqués ; leurs dossiers sont recréés à la destination |
| Autre disque | copie toute la branche, la vérifie, puis supprime l'original | copie chaque fichier et le supprime aussitôt |
| Arrêté en cours de route, vers un autre disque | rien n'a bougé : la copie est défaite | les fichiers faits sont à la destination, le reste là où il était |
| Un nom déjà pris à la destination | refusé : rien n'est fusionné | demande, fichier par fichier, quoi faire |
| Ce qui reste derrière | rien | les dossiers, désormais vides |
| Fichiers non lus, dossiers vides | suivent | restent : seuls les fichiers marqués se déplacent |

Graft suffit chaque fois que la branche va d'un seul tenant à un endroit où rien ne porte son nom, sur le même disque ou sur un autre. Move est nécessaire pour fusionner la branche avec un dossier qui existe déjà, ou pour n'emporter que certains de ses fichiers : marquez-les (Ctrl+F7 marque la branche, après que `*` l'a lue en entier), déplacez-les avec leurs chemins (Alt+M), puis retirez les dossiers restés vides avec Prune (Alt+P), qui supprime aussi tout fichier qui ne s'est pas déplacé : regardez la branche d'abord.

Voir aussi : [la fenêtre de fichiers](files.md), [les touches en vigueur](keys.md).
