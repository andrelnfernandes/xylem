# La ligne de commande

```
xy [--cwd-file FICHIER] [LIEU]
xy --chooser-file FICHIER [--chooser-nul] [--chooser-one] [--chooser-dir] [LIEU]
xy [-s] [-tN] --view FICHIER... [+LIGNE | +/TEXTE]
COMMANDE | xy [-s] [-tN] --view - [+LIGNE | +/TEXTE]
```

## Quoi ouvrir

| `LIEU` | Ouvre |
|---|---|
| rien | le répertoire courant |
| `RÉPERTOIRE` | ce répertoire, comme racine de l'arborescence |
| `FICHIER` | son répertoire, comme racine, avec le curseur sur le fichier dans la fenêtre de fichiers |
| `user@host:` ou `user@host:CHEMIN` | une machine via SSH, dans son dossier personnel ou sur `CHEMIN` |
| `ssh://[user@]host[:port][/CHEMIN]` | identique, en précisant le port |
| `docker://[user@]container[/CHEMIN]` | un conteneur en cours d'exécution, via `docker exec` |

Les mêmes adresses fonctionnent dans la commande `L` (Log) au sein de Xylem.
Voir [machines distantes](remote.md).

Un fichier est ce que passe le « Ouvrir avec » d'un gestionnaire de fichiers :
l'entrée de menu (`xylem.desktop`) exécute `xy %f` et propose Xylem pour les
dossiers, si bien que Thunar, Nautilus, Dolphin et les autres le listent dans
« Ouvrir avec » pour un dossier, et pour un fichier une fois que vous avez
choisi Xylem comme autre application. Un fichier caché, que la liste n'affiche
pas, laisse le curseur dans l'arborescence.

## Choisir des fichiers pour un autre programme

`xy --chooser-file FICHIER` permet à un autre programme de vous demander des
fichiers : un éditeur, un script, ou la boîte de dialogue « ouvrir un fichier »
d'un programme graphique. Xylem s'ouvre comme d'habitude, avec `CHOOSING` dans
l'en-tête, et tout fonctionne comme toujours : Branch, Showall, Filespec, `W`
et la recherche approximative, si bien que les fichiers peuvent venir de
nombreux dossiers.

| Touche | Action |
|---|---|
| Enter, dans la fenêtre de fichiers | écrit les fichiers marqués de la liste dans `FICHIER`, ou le fichier sous le curseur quand aucun n'est marqué, et quitte |
| Enter, dans l'arborescence | va aux fichiers, comme toujours (avec `--chooser-dir`, choisit le dossier) |
| Q, ou Esc dans l'arborescence | quitte sans rien choisir |
| V | affiche le fichier, puisque Enter ne le fait plus |

| Option | Action |
|---|---|
| `--chooser-nul` | termine chaque chemin par un octet NUL au lieu d'un saut de ligne |
| `--chooser-one` | un seul fichier : Enter choisit le fichier sous le curseur, marqué ou non |
| `--chooser-dir` | un dossier : Enter dans l'arborescence choisit le dossier sous le curseur |

- **Ce qui est écrit :** un chemin absolu par ligne, chacun terminé par un saut
  de ligne, avec les octets de chaque nom tels qu'ils sont sur le disque. Un
  lien reste un lien. `FICHIER` est d'abord vidé, si bien que rien de ce qui
  s'y trouvait avant ne compte, et un nouveau fichier n'est lisible que par
  vous.
- **Un nom contenant un saut de ligne** se lirait comme deux chemins : il est
  donc refusé avec la raison, et rien n'est écrit. Avec `--chooser-nul`, il
  peut être choisi. Un `\r` dans un nom est refusé de la même façon.
- **Refusés, avec la raison :** les fichiers à l'intérieur d'une archive et
  les fichiers d'une machine distante, que le programme demandeur ne pourrait
  pas ouvrir.
- **Les questions de Q sont toujours posées :** un envoi vers une machine
  distante en cours, des copies modifiées non envoyées, un programme qui tourne
  dans le terminal intégré. `confirm_quit` ne redemande pas : Enter l'a déjà
  dit.
- **Alt+Q** écrit toujours le répertoire dans le `--cwd-file`, et quitte sans
  rien choisir.

| Code de sortie | Quand |
|---|---|
| 0 | les chemins ont été écrits |
| 1 | rien n'a été choisi (Q, Esc, Alt+Q) |
| 2 | `FICHIER` n'a pas pu être écrit ; la raison va sur la sortie d'erreur standard |

[Choisir des fichiers pour un éditeur, un script ou une boîte de dialogue](howto-chooser.md)
donne des exemples pour Neovim, le shell et la boîte de dialogue « ouvrir un
fichier » du bureau.

## Un fichier dans la visionneuse

`xy --view FICHIER` affiche un fichier de ce disque dans [la visionneuse](viewer.md), comme le fait `V`, et rien d'autre du programme : un pager pour tout ce que la visionneuse lit (texte, tableaux, livres, images, PDF, rapports).

- **Q ou Esc** revient au shell. Le code de sortie est 0.
- **Pas de cadre autour du texte.** Les lignes commencent à la première colonne de l'écran, si bien qu'une sélection faite avec la souris du terminal copie le texte seul, sans `│` sur les côtés. L'en-tête dit ce que dit le cadre après `V` (`TEXT`, `HEX`, `RENDERED`). Un tableau garde sa grille et une image son cadre.
- **Plusieurs fichiers :** `xy --view a.txt b.txt c.txt` ouvre le premier, et l'en-tête dit `[file 1 of 3]`. **N** va au suivant et **P** au précédent, comme parmi les fichiers marqués après Ctrl+V. Une recherche qui ne trouve plus rien dans un fichier continue dans ceux qui le suivent (dans ceux qui le précèdent, en cherchant vers l'arrière). Tous les noms sont vérifiés avant que l'écran ne change, et `+120` ou `+/texte` vaut pour le premier fichier. Un nom qui commence par `-`, après le premier, prend son propre `--view` : `xy --view a.txt --view -b`.
- **`-s`** affiche plusieurs lignes vides à la suite comme une seule, comme le font `most -s` et `less -s`. Les lignes sont alors comptées sans celles qui ont été retirées, dans les numéros de ligne et dans `+120`. **`-t4`** met un taquet de tabulation toutes les 4 colonnes (de 1 à 16 ; sans `-t`, 8). Les deux se placent avant `--view` ou après le premier nom, et valent pour le texte : un tableau, un document Markdown affiché rendu ou un livre ne changent pas. Les lignes vides d'un fichier de plus de 16 MiB ne sont pas réunies non plus, puisqu'il est lu à travers une fenêtre.
- **Espace** est l'écran suivant tant que rien n'est cherché ; après une recherche elle va à l'occurrence suivante, comme après `V`.
- **`+120`** commence à la ligne 120, et **`+/texte`** à la première ligne contenant ce texte, sans tenir compte de la casse ; Espace va alors à la suivante. Ils se placent avant `--view` ou après le nom : `xy --view notes.txt +/todo`. Juste après `--view`, ils sont le nom du fichier.
- **Ctrl+Z** arrête le programme et rend le terminal au shell, comme avec n'importe quel pager ; `fg` le ramène là où il était. Pas sous Windows. Dans le gestionnaire de fichiers, Ctrl+Z est Oops.
- **V et Enter ne font rien.** Dans le gestionnaire de fichiers elles ferment la visionneuse parce qu'elles l'ouvrent depuis la liste ; ici aucune touche ne l'a ouverte.
- **Les touches de la visionneuse** fonctionnent comme après `V` : se déplacer et GOTO, la recherche, hexadécimal et texte, retour à la ligne et numéros de ligne, l'encodage, le filtre des lignes et celui d'un tableau, les pages d'un livre, d'une bande dessinée ou d'un PDF, les options du lecteur, le diff Git, l'aide (F1).
- **E** ouvre votre éditeur sur le fichier et revient à la visionneuse avec le nouveau contenu.
- **Une touche qui quitterait la visionneuse** est refusée, et la visionneuse dit `Not available with --view` : aujourd'hui, c'est le Batch des enregistrements (Ctrl+B).
- **Ce qui suit `--view` est le nom**, quelle que soit son allure : `xy --view -x` affiche le fichier `-x`.
- **Un nom qui ne peut pas être affiché** est signalé avant que l'écran ne change, avec le code de sortie 1 : `cannot view FILE` et la raison, ou `FILE is a directory`. `--view` prend un fichier et ne va ni avec un répertoire ni avec `--cwd-file`.
- **Un fichier dont la lecture échoue ensuite** (sur un montage lent, où il est lu en arrière-plan et où Esc annule) termine le programme avec la raison et le code de sortie 1.

Le fichier passe par les mêmes lecteurs et les mêmes processus à part qu'avec `V`, avec les mêmes limites ([Sécurité](security.md)). Pas encore lu de cette façon : un fichier d'une autre machine ou à l'intérieur d'une archive.

### L'entrée standard

`COMMANDE | xy --view -` affiche ce qu'écrit une commande, comme le font `less` et `most` : `git log | xy --view -`, `journalctl -b | xy --view -`. Un fichier nommé `-` est `./-`.

- **Elle est d'abord lue jusqu'au bout**, avant que l'écran ne change, si bien que Ctrl+C arrête encore une commande qui ne finit jamais. Ce qui arrive pendant la lecture n'est pas suivi.
- **Ce qu'elle est** se déduit de ses octets, puisqu'il n'y a pas de nom : du texte, un tableau, un PDF, une image, le rapport d'une archive.
- **Jusqu'à 512 MiB** sont gardés, et l'en-tête dit `(standard input, cut at 512 MiB)` quand il y en avait plus. Ils sont gardés dans un fichier propre à Xylem, dans son dossier de cache, lisible par vous seul et supprimé quand le programme se termine.
- **E et `y`** sont refusées (`Not available for the standard input`) : il n'y a pas de fichier à vous à modifier, ni de chemin à copier.
- **Une page de manuel :** `MANPAGER="xy --view -" man ls` l'affiche avec son gras et son souligné, chacun dans une couleur (voir [Ce qu'un programme a écrit pour un terminal](viewer.md#ce-quun-programme-a-écrit-pour-un-terminal)).
- **Sans tube** (`xy --view -` tapé seul), il le dit et se termine avec le code de sortie 1.

Les touches viennent du terminal tandis que le texte vient du tube. Essayé sous Linux seulement.

### La sortie dans un tube ou dans un fichier

Avec la sortie ailleurs que dans un terminal (`xy --view notes.txt | head`, `man ls | xy --view - > ls.txt`, un `PAGER` réglé sur `xy --view -` dans un script), il n'y a pas d'écran où afficher la visionneuse, si bien que les octets passent tels quels, comme avec `most`, `less` et `more` :

- **Les fichiers, l'un après l'autre**, ou l'entrée standard, sont copiés vers la sortie, et le code de sortie est 0. Un lecteur qui part avant la fin (`| head`) n'est pas une erreur.
- **Rien de la visionneuse ne s'applique :** `+120`, `-s` et `-t4` sont ignorés, un fichier compressé sort compressé et un PDF sous forme de ses octets, et l'entrée standard n'a pas de limite de taille.
- **Tous les noms sont vérifiés d'abord :** un nom erroné est signalé avec le code de sortie 1 et rien n'est écrit.

Avec un terminal en sortie et aucun pour les touches (une tâche cron dont la sortie est un terminal), il dit `--view needs a terminal for its keys` et se termine avec le code de sortie 1.

## Options

| Option | Action |
|---|---|
| `--view FICHIER...` | Affiche `FICHIER` dans la visionneuse et rien d'autre ; Q ou Esc quitte. Avec plusieurs, N et P vont de l'un à l'autre. `-` est l'entrée standard, seule. Voir [Un fichier dans la visionneuse](#un-fichier-dans-la-visionneuse). |
| `+LIGNE`, `+/TEXTE` | Avec `--view` : commence à cette ligne, ou à la première ligne contenant `TEXTE`. |
| `-s` | Avec `--view` : plusieurs lignes vides d'un texte s'affichent comme une seule. |
| `-tN` | Avec `--view` : un taquet de tabulation toutes les `N` colonnes d'un texte, de 1 à 16. |
| `--cwd-file FICHIER` | Avec Alt+Q, écrit le répertoire courant dans `FICHIER`. Une fonction shell le lit et change de répertoire. [Quitter et changer le répertoire du shell](quit.md) fournit cette fonction. |
| `--chooser-file FICHIER` | Enter écrit les fichiers choisis dans `FICHIER` et quitte, pour qu'un autre programme les lise. Voir [Choisir des fichiers pour un autre programme](#choisir-des-fichiers-pour-un-autre-programme). |
| `--chooser-nul`, `--chooser-one`, `--chooser-dir` | Avec `--chooser-file` : NUL après chaque chemin ; un seul fichier ; un dossier. |
| `--default-config` | Affiche un fichier de configuration commenté listant chaque option avec sa valeur par défaut. |
| `--man` | Affiche la page de manuel. Si la sortie est redirigée, imprime sa source roff. |
| `-h`, `--help` | Affiche les options et l'emplacement du fichier de configuration. |
| `-V`, `--version` | Affiche la version. |

## Installer la page de manuel

Les paquets `.deb` et `.rpm` l'installent automatiquement. À partir d'un binaire ou de Cargo :

```bash
mkdir -p ~/.local/share/man/man1 && xy --man > ~/.local/share/man/man1/xy.1
```

## Démarrer avec une configuration commentée

```bash
mkdir -p ~/.config/xylem && xy --default-config > ~/.config/xylem/config.toml
```

Cela écrase un éventuel `config.toml` existant.

## Variables d'environnement

| Variable | Effet |
|---|---|
| `XDG_CONFIG_HOME` | La configuration est lue depuis `$XDG_CONFIG_HOME/xylem/` au lieu de `~/.config/xylem/`. |
| `SHELL` | Le shell du terminal intégré. |
| `VISUAL`, `EDITOR` | L'éditeur pour `E`, lorsqu'aucun n'est défini dans la configuration. |
| `XY_DOCKER` | Le programme utilisé pour les adresses `docker://`. `XY_DOCKER=podman` utilise Podman. |

Dans le terminal intégré, Xylem définit `XY_TERMINAL=1` et, sous bash, zsh et
fish, `XY_TAGGED` contenant les fichiers marqués. Voir
[le terminal intégré](terminal.md).

Voir aussi : [configuration](configuration.md).
