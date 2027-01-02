# Touches de fonction et symboles

Ces touches figurent sur la dernière ligne des menus DIR et FILE, ou n'apparaissent
pas dans les menus parce qu'elles ne font que déplacer le curseur. Elles ne se
combinent pas avec les menus de F4 : après F4, seule la lettre suivante prend
Ctrl ou Alt.

## Touches de fonction

| Touche | Où | Action |
|---|---|---|
| F1 | les deux | Ouvre l'aide sur ce qui est à l'écran. Alt+H fait de même. [Terminaux et touches](terminals.md) |
| F2 | les deux | Relit le répertoire, comme F3. Dans une invite demandant un dossier, ouvre une arborescence pour [le choisir](picker.md). |
| F3 | les deux | Relit le répertoire depuis le disque. |
| F5 | Fichiers | Crée une archive contenant le fichier. Ctrl+F5 : avec les fichiers marqués. Alt+F5 : ouvre une archive. [Archives](archives.md) |
| F7 | Fichiers | Autoview : affiche le contenu du fichier sous le curseur à côté de la liste. [La fenêtre de fichiers](files.md) |
| F8 | les deux | Ouvre une seconde fenêtre à côté de la première, ou la ferme. [Écran partagé](split.md) |
| F4 (F9) | les deux | Affiche le menu CTRL, puis le menu ALT, puis revient au menu normal. [Les menus](menus.md) |
| F10 | les deux | Quitte l'application, comme `Q`. |
| F11 | les deux | Ouvre le gestionnaire de signets, comme Alt+B. Ctrl+F11 enregistre le répertoire courant. [Signets](bookmarks.md) |
| F12 | les deux | Ouvre la configuration. [Configuration](configuration.md) |

## Symboles

| Touche | Où | Action |
|---|---|---|
| `*` | Arborescence | Lit le répertoire sous le curseur et tout ce qui est en dessous. Esc annule. |
| `+` ou → | Arborescence | Lit le répertoire et affiche ses sous-répertoires. |
| `-` | Arborescence | Libère la branche de la mémoire. |
| ← | Arborescence | Replie le répertoire, ou va au répertoire parent. |
| `?` | les deux | Affiche les statistiques de la fenêtre, du disque, de la machine et de Xylem. [Informations](info.md) |
| `\` ou `/` | les deux | Treespec : tapez un chemin et le curseur de l'arbre le suit. Dans un Branch ou Showall, va au répertoire du fichier sous le curseur. [Treespec et Log](treespec.md) |
| `\|` | les deux | Recherche approximative : tapez des morceaux d'un nom, et le curseur va au meilleur dossier (dans l'arborescence) ou fichier de la liste (dans la fenêtre de fichiers). [Recherche approximative](fuzzy.md) |
| `'` | les deux | Saute à un signet : appuyez ensuite sur sa touche. |

## Se déplacer

| Touche | Où | Action |
|---|---|---|
| ↑ ↓ PgUp PgDn Home End | les deux | Déplacent le curseur. |
| Espace | les deux | Descend d'une ligne. |
| Enter | Arborescence | Va à la fenêtre de fichiers. |
| Enter | Fichiers | Revient à l'arborescence. Avec `enter_views` actif, affiche le fichier. |
| Esc | Fichiers | Revient à l'arborescence, sur le répertoire du fichier sous le curseur. |
| Esc | Arborescence | Dans une archive, la ferme. |
| Tab | les deux | En écran partagé, passe à l'autre fenêtre. Sinon, identique à Enter. |
| Backspace | les deux | Va au répertoire parent. |
| Shift+lettre, 0–9 | les deux | Va au répertoire ou fichier suivant dont le nom commence par ce caractère. |
| ← → | Fichiers | Page précédente et suivante. En mode colonnes, fichier précédent et suivant. |

## Pour qui vient de XTree ou de ZTreeWin

Les touches suivent celles de ZTreeWin, qui a gardé celles de XTree. Là où Xylem diffère :

| Fonction | ZTreeWin | Xylem |
|---|---|---|
| Aide | F1 | F1 ou Alt+H (dans GNOME Terminal, F1 ouvre l'aide du terminal) |
| Configuration | Alt+F10 | F12 ou Alt+F10 (sous GNOME, Alt+F10 maximise la fenêtre et n'atteint jamais Xylem) |
| Signets | F11 | F11, Alt+B ou apostrophe `'` (dans GNOME Terminal, F11 bascule le plein écran) |
| Déplacer les fichiers marqués | Ctrl+M | Ctrl+M dans les terminaux avec le protocole kitty ; dans les autres, `F4` `M` (ou Alt+M puis F6) |
| F2 | (rien) | relit le répertoire, comme F3 |
| F9 | menu d'applications | comme F4 (les menus Ctrl/Alt), jusqu'à ce qu'il reçoive une commande à lui |
| F12 | macros | configuration |
| Alt+B | Batch du fichier courant | signets |
| Alt+H | Hide | aide |
| Alt+O | Ouvrir dans une nouvelle fenêtre de terminal | tape les fichiers marqués dans le terminal intégré |
| Alt+D | (rien) | Doublons |
| Alt+T | marquer par attribut | (rien) |
| Alt+U | démarquer par attribut | utilisation du disque |
| Ctrl+G | Global des fichiers marqués | le menu Git (optionnel) |
| Alt+Z | Zlist | le terminal intégré en plein écran |
| `/` | identique à `?` (statistiques) | Treespec, comme `\` (`?` affiche toujours les statistiques) |
| Ctrl+C, Ctrl+M dans l'arborescence | (rien) | Copier/Déplacer les fichiers marqués du répertoire courant |
| Copier le chemin dans le presse-papiers | Ctrl+Insert | Y ou Ctrl+Insert (Ctrl+Y pour les fichiers marqués ; fonctionne via OSC 52 et le presse-papiers système) |

## Modifier une touche

`[keys.any]`, `[keys.tree]` et `[keys.files]` dans `config.toml` associent une
touche à une autre commande, ou à `none`. **K** dans l'aide liste les touches en
vigueur avec ces changements. Voir [configuration](configuration.md).

Voir aussi : [les menus DIR et FILE](commands.md),
[le menu Ctrl](commands-ctrl.md), [le menu Alt](commands-alt.md).
