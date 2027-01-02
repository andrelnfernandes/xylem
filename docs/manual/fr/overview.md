# Ce qu'est Xylem

Xylem est un gestionnaire de fichiers pour le terminal, piloté au clavier :
une arborescence de répertoires en haut,
les fichiers du répertoire sous le curseur en dessous, des statistiques à droite
et un menu de commandes d'une lettre dans le pied de page. La commande est `xy`.

## L'écran en un coup d'œil

![L'écran de Xylem avec ses cinq parties encadrées et numérotées : 1 en-tête, 2 arborescence, 3 fichiers, 4 statistiques, 5 pied de page](../../screenshots/tree-parts.png)

| | Partie | Ce qu'elle montre |
|---|---|---|
| 1 | En-tête | le chemin du dossier sous le curseur, la version, la date et l'heure |
| 2 | Arborescence | les dossiers, comme dans le panneau latéral d'un gestionnaire de fichiers graphique : ↑ ↓ déplacent, → ouvre un dossier |
| 3 | Fichiers | les fichiers du dossier sous le curseur ; Entrée y va |
| 4 | Statistiques | l'espace sur le disque, et combien de fichiers sont lus, affichés et marqués |
| 5 | Pied de page | les touches qui marchent maintenant : la lettre en surbrillance de chaque mot est sa touche |

Rien n'est à apprendre par cœur. Le pied de page montre toujours les touches
qui marchent là où vous êtes, et maintenir Ctrl ou Alt, ou appuyer sur F4,
montre les autres. F1 ouvre l'aide de ce qui est à l'écran, Échap ferme ce
qui a été ouvert, et une commande qui supprime ou écrase demande d'abord.
[L'écran](screen.md) décrit chaque partie en détail.

## Lecture de répertoires (Logging)

Xylem lit un répertoire en mémoire quand vous le demandez et l'y conserve. C'est
la lecture (*logging*). `→` lit un répertoire, `*` lit toute la branche sous le
curseur et `-` libère une branche de la mémoire.

Deux commandes listent des fichiers lus de plusieurs répertoires à la fois : `B`
(Branch) liste les fichiers du répertoire et de tout ce qui est en dessous, et
`S` (Showall) liste tous les fichiers lus. Dans ces listes, vous marquez des
fichiers avec `T`, puis les commandes Ctrl agissent sur les fichiers marqués :
Ctrl+C les copie, Ctrl+D les supprime, Ctrl+R les renomme avec un masque.

Les fichiers d'un répertoire non lu n'apparaissent dans aucune liste et ne sont
affectés par aucune commande.

## Ce que couvrent les commandes

| Pour faire ceci | Utiliser | Sujet |
|---|---|---|
| Copier ou déplacer, avec ou sans chemins sources | `C`, `M`, Ctrl+C, Alt+C | [Copier et Déplacer](copy-move.md) |
| Supprimer, et restaurer ce qui a été mis à la corbeille | `D`, Ctrl+Z | [Supprimer](delete.md) |
| Renommer un fichier, ou plusieurs avec un masque | `R`, Ctrl+R | [Renommer](rename.md) |
| Afficher certains fichiers par nom, date ou taille | `F` | [Filespec](filespec.md) |
| Comparer deux répertoires | `C` dans l'arbre | [Comparer](compare.md) |
| Voir un fichier en texte, hexadécimal ou tableau | `V` | [La visionneuse](viewer.md) |
| Ouvrir ZIP, 7z et TAR comme des répertoires | Alt+F5 | [Archives](archives.md) |

[Les menus](menus.md) explique l'organisation des touches et
[les commandes](commands.md) les liste toutes.

[Comparaisons](comparison.md) situe Xylem par rapport à d'autres gestionnaires
de fichiers pour le terminal.

## Ce que Xylem laisse à d'autres programmes

Certaines choses, Xylem ne les fait pas lui-même, exprès : un programme dédié
les fait mieux, et Xylem l'intègre.

- **Édition hexadécimale :** Xylem n'a pas d'éditeur hexadécimal à lui : en écrire et en maintenir un
  demanderait beaucoup de travail pour peu d'usage, et modifier des octets à la
  main est un moyen facile de corrompre un fichier. À la place, E sur un
  fichier binaire ouvre `hexedit`, `heh`, `bvi` ou `dhex` (celui qui est
  installé, ou celui que vous choisissez) dans le cadre et les couleurs de
  Xylem, ou un éditeur graphique comme ImHex ou GHex. Voir [Éditer](execute.md). C'est un outil pour peu de gens, qui écrit sur les octets sans retour : il est donc désactivé tant que vous ne l'activez pas dans F12, et cette page dit comment le distinguer de la visionneuse.
- **Éditer du texte :** votre éditeur (`$VISUAL`, `$EDITOR` ou celui défini
  dans F12), et un éditeur différent par type de fichier si vous le souhaitez
  (`[editors]`).
- **SSH :** le `ssh` du système, donc vos clés, l'agent, `~/.ssh/config` et les
  *jump hosts* fonctionnent comme partout ailleurs.
- **Stockage cloud :** Google Drive, S3 et d'autres via `rclone mount` ;
  Xylem reconnaît le montage et s'adapte. Voir [stockage cloud](cloud.md).
- **Git :** le programme `git` lui-même.
- **Paginer du texte brut :** `less`, pour ce qu'il fait mieux : il affiche la sortie d'une commande pendant que la commande écrit encore, la suit comme `tail -f` et prend moins de mémoire. `xy --view` peut sembler l'exception de cette liste, et la différence avec l'éditeur hexadécimal est le coût : un éditeur d'octets serait à écrire et à maintenir, alors que la visionneuse était déjà là et que `--view` ne fait que l'atteindre depuis le shell, pour ce qu'un pager ne lit pas (tableaux, PDF, livres, images, archives). Voir [Un fichier dans la visionneuse](cli.md#un-fichier-dans-la-visionneuse).
- **Ouvrir des fichiers** (O) : le programme du bureau pour chaque type
  (`xdg-open`).
- **Imprimer :** `lp %t` avec eXécuter.
- **Autres formats d'archive :** votre archiveur, avec
  eXécuter ou dans le terminal.

## Fichiers non fiables

Xylem lit chaque fichier comme s'il avait été conçu pour l'attaquer. Afficher un
fichier n'exécute rien de son contenu, extraire une archive n'écrit jamais hors
de la destination et chaque lecteur s'arrête à une limite de taille.
[Sécurité](security.md) liste les limites et ce qui n'est pas couvert.
