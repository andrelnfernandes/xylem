# Trouver des fichiers et des dossiers

Xylem a plusieurs façons de trouver les choses. Chacune répond à une question
différente, et elles forment trois groupes : aller à un endroit, filtrer la
liste, et regarder dans les fichiers.

| Vous voulez | Touche | Ce que vous obtenez |
|---|---|---|
| *Ce* dossier, par des morceaux de son nom | `\|` dans l'arborescence | le curseur de l'arborescence y va ([Recherche approximative](fuzzy.md)) |
| *Ce* fichier de la liste, par des morceaux de son nom | `\|` dans la fenêtre de fichiers | le curseur de fichiers y va ([Recherche approximative](fuzzy.md)) |
| Un chemin que vous connaissez, niveau par niveau | `\` ou `/` | le curseur de l'arborescence suit ce que vous tapez ([Treespec](treespec.md)) |
| Le nom suivant qui commence par une lettre | Shift+lettre | le curseur y va ([La fenêtre d'arborescence](tree.md)) |
| Les fichiers de ce nom, cette date ou cette taille | `F` | la liste ne montre qu'eux, jusqu'à ce que ce soit changé ([Filespec](filespec.md)) |
| Les fichiers qui ont ces mots dans leur nom ou leur texte, ou qui remplissent une condition | `K` | les résultats au fil de la frappe ; Enter en fait la liste ([seeK](sql.md)) |
| Les fichiers marqués qui contiennent ce texte | Ctrl+S | les autres sont démarqués ([Rechercher dans les fichiers marqués](search.md)) |

## Aller à un endroit

La **recherche approximative** (`|`), le **Treespec** (`\`, `/`) et
**Shift+lettre** déplacent le curseur, et ne changent rien d'autre. Utilisez `|`
quand vous vous souvenez d'un morceau du nom mais pas de l'endroit ; le Treespec
quand vous connaissez le chemin ; Shift+lettre pour sauter dans le dossier où
vous êtes.

## Filtrer la liste

Le **Filespec** (`F`) et **seeK** (`K`) décident des fichiers que montre la
fenêtre de fichiers, et le filtre reste jusqu'à ce que vous le changiez : le
titre de la fenêtre l'affiche. `F` sert aux noms, dates et tailles ; seeK aux
mots du nom ou du texte, ou à une condition SQL sur tout ce que Xylem sait d'un
fichier. Ils s'appliquent ensemble, et Ctrl+T marque ensuite tous les fichiers
qui sont passés.

seeK cherche dans le dossier et ses sous-dossiers, en lisant sur le disque ceux
qui ne sont pas encore lus ; Tab dans sa boîte change cela en ce dossier, la
liste, les fichiers marqués ou tout le disque. Enter fait des résultats la
liste. Un catalogue du disque (Alt+N dans la boîte) fait répondre tout le disque en
quelques secondes.

## Regarder dans les fichiers

**seeK** (`K`) lit lui-même le texte des fichiers, et répond instantanément sur
une branche indexée avec Alt+N dans sa boîte : des mots trouvent des fichiers par leur nom ou
leur texte, et `content LIKE '%text%'` fait partie d'une condition. **Ctrl+S**
cherche un morceau de texte dans les fichiers marqués et démarque ceux qui ne
l'ont pas, et Ctrl+V montre ensuite chaque correspondance.

Pas à pas : [trouver des fichiers par les mots](howto-seek-words.md),
[indexer un dossier](howto-seek-index.md) et
[chercher dans tout le disque](howto-seek-disk.md). Un index prend de la place
dans le cache de Xylem, environ 40 % du texte qu'il couvre :
[les mesures](sql.md#la-place-que-prend-un-index).

Les deux lisent UTF-8, UTF-16 et Windows-1252. Ils diffèrent par ce qu'ils
laissent : seeK fait des fichiers trouvés la liste et ne marque rien ; Ctrl+S
reste dans la liste que vous avez, retire la marque des fichiers sans le
texte et garde le texte pour **Espace** dans Ctrl+V. Ctrl+S cherche aussi des
octets (hex).

## Marquer ce qui a été trouvé

Chacune de ces recherches aboutit à des marques quand vous voulez agir sur
beaucoup de fichiers :

- `|` : Ctrl+T marque le résultat choisi ; Alt+T marque la liste.
- `K` : Ctrl+T dans la boîte marque le résultat choisi ; après Enter, Ctrl+T
  marque toute la liste.
- `F` : Ctrl+T marque tous les fichiers qui sont passés.
- Ctrl+S ne garde marqués que les fichiers qui contiennent le texte.

Ensuite Ctrl+C, Ctrl+M, Ctrl+D et Batch agissent sur les fichiers marqués. Voir
[Marquage](tagging.md).
