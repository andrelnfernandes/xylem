# La ligne de commande

```
xy [--cwd-file FICHIER] [LIEU]
xy --view FICHIER
```

## Quoi ouvrir

| `LIEU` | Ouvre |
|---|---|
| rien | le répertoire courant |
| `RÉPERTOIRE` | ce répertoire, comme racine de l'arborescence |
| `user@host:` ou `user@host:CHEMIN` | une machine via SSH, dans son dossier personnel ou sur `CHEMIN` |
| `ssh://[user@]host[:port][/CHEMIN]` | identique, en précisant le port |
| `docker://[user@]container[/CHEMIN]` | un conteneur en cours d'exécution, via `docker exec` |

Les mêmes adresses fonctionnent dans la commande `L` (Log) au sein de Xylem.
Voir [machines distantes](remote.md).

## Un fichier dans la visionneuse

`xy --view FICHIER` affiche un fichier de ce disque dans [la visionneuse](viewer.md), comme le fait `V`, et rien d'autre du programme : un pager pour tout ce que la visionneuse lit (texte, tableaux, livres, images, PDF, rapports).

- **Q ou Esc** revient au shell. Le code de sortie est 0.
- **V et Enter ne font rien.** Dans le gestionnaire de fichiers elles ferment la visionneuse parce qu'elles l'ouvrent depuis la liste ; ici aucune touche ne l'a ouverte.
- **Les touches de la visionneuse** fonctionnent comme après `V` : se déplacer et GOTO, la recherche, hexadécimal et texte, retour à la ligne et numéros de ligne, l'encodage, le filtre des lignes et celui d'un tableau, les pages d'un livre, d'une bande dessinée ou d'un PDF, les options du lecteur, le diff Git, l'aide (F1).
- **E** ouvre votre éditeur sur le fichier et revient à la visionneuse avec le nouveau contenu.
- **Une touche qui quitterait la visionneuse** est refusée, et la visionneuse dit `Not available with --view` : aujourd'hui, c'est le Batch des enregistrements (Ctrl+B).
- **Ce qui suit `--view` est le nom**, quelle que soit son allure : `xy --view -x` affiche le fichier `-x`.
- **Un nom qui ne peut pas être affiché** est signalé avant que l'écran ne change, avec le code de sortie 1 : `cannot view FILE` et la raison, ou `FILE is a directory`. `--view` prend un fichier et ne va ni avec un répertoire ni avec `--cwd-file`.
- **Un fichier dont la lecture échoue ensuite** (sur un montage lent, où il est lu en arrière-plan et où Esc annule) termine le programme avec la raison et le code de sortie 1.

Le fichier passe par les mêmes lecteurs et les mêmes processus à part qu'avec `V`, avec les mêmes limites ([Sécurité](security.md)). Pas encore lus de cette façon : l'entrée standard, plusieurs fichiers, un fichier d'une autre machine ou à l'intérieur d'une archive.

## Options

| Option | Action |
|---|---|
| `--view FICHIER` | Affiche `FICHIER` dans la visionneuse et rien d'autre ; Q ou Esc quitte. Voir [Un fichier dans la visionneuse](#un-fichier-dans-la-visionneuse). |
| `--cwd-file FICHIER` | Avec Alt+Q, écrit le répertoire courant dans `FICHIER`. Une fonction shell le lit et change de répertoire. [Quitter et changer le répertoire du shell](quit.md) fournit cette fonction. |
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
