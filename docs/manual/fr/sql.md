# Trouver des fichiers : seeK

**K** (seeK) trouve les fichiers d'après ce que Xylem sait de chacun (nom, extension, taille, dates, permissions, type) et d'après le texte qu'ils contiennent, et les affiche dans la liste de fichiers, où toutes les commandes s'appliquent : copier, déplacer, supprimer, renommer, Batch. **Ctrl+K** cherche parmi les fichiers marqués. Le [filespec](filespec.md) (**F**) reste le filtre rapide par nom, date et taille. Pour aller à un fichier ou un dossier par des morceaux de son nom, voir [Recherche approximative](fuzzy.md) ; pour toutes les façons de trouver, [Trouver des fichiers et des dossiers](finding.md).

## La boîte

**K** ouvre une boîte au-dessus de l'écran. De haut en bas, chaque rangée a un seul rôle :

| Rangée | Ce qu'elle dit |
|---|---|
| Where | les cinq endroits où chercher, celui où l'on cherche marqué, et en dessous le dossier et combien de fichiers il contient |
| Text | qui répond pour le texte des fichiers : l'index, les fichiers lus sur le disque, ou personne, quand la condition n'a pas besoin de texte |
| (le milieu) | les résultats au fil de la frappe ; sans saisie, des exemples ; avec Ctrl+F, [le formulaire](#le-formulaire-ctrlf) |
| la ligne | ce qui est saisi, après la façon dont c'est lu : `Words ▸`, `SQL ▸` ou `SELECT ▸` |
| ↳ | comment la ligne est lue, en mots simples, ou ce qui ne va pas |
| les touches | les mêmes touches à chaque fois, pour ce qui est saisi |

Ce qui est saisi est lu de l'une de trois façons :

| Saisie | Lue comme | Ce qu'elle trouve |
|---|---|---|
| `facture mars` | des mots | les fichiers qui ont chaque mot dans leur nom, ou au début d'un mot de leur texte |
| `ext = 'pdf' AND size > 1000000` | une condition SQL | les fichiers qui y répondent : voir [les colonnes](#une-condition-sql) |
| `SELECT ext, count(*) FROM files GROUP BY ext` | une requête entière | un tableau, dans la visionneuse : voir [plus bas](#une-requête-entière--select) |

Un texte est une condition quand il contient `=`, `<`, `>`, `!`, une parenthèse ou un texte entre guillemets, ou quand il n'est fait que de noms de colonnes et de mots de SQL (`NOT tagged`). Tout le reste est des mots : `o'brien` et `name` sont donc des mots.

Les résultats apparaissent au fil de la frappe, avec leur dossier (à partir du dossier où l'on cherche), la date et, quand le texte a été lu, la première ligne où se trouvent les mots. **Enter** les affiche dans la liste de fichiers, dans la vue de l'endroit où l'on a cherché (voir plus bas), avec le curseur sur le résultat choisi ; rien n'est marqué. **Ctrl+T** dans la liste les marque ensuite tous.

Le titre de la fenêtre de fichiers commence alors par `seeK:`, ce qui a été saisi et l'endroit où l'on a cherché (`seeK: invoice · in ~/docs and subfolders (12)`), et une colonne donne le dossier de chaque fichier. Sa bordure du bas dit la suite : **Esc** revient au dossier, sans la recherche, avec l'arborescence sur le dossier du fichier où était le curseur ; **K** rouvre la boîte avec la même recherche, comme sélectionnée : une lettre saisie prend sa place, une flèche la garde pour la modifier, Backspace l'efface (et **Enter** sans rien saisir réaffiche la liste complète).

### Où elle cherche

La rangée **Where** montre les cinq endroits côte à côte, celui où l'on cherche marqué, et en dessous le dossier et combien de fichiers il contient. **Tab** passe à l'endroit suivant, Shift+Tab au précédent ; sur un écran étroit, la rangée ne montre que l'endroit où l'on cherche et celui où Tab va. **F2** choisit un autre dossier dans une arborescence, comme pour les index : la boîte cherche alors dans ce dossier et ses sous-dossiers (ou dans lui seul, quand elle était sur « this folder »). Un dossier hors de l'arborescence de la fenêtre doit d'abord être lu.

| Endroit | Les fichiers regardés | Enter les affiche dans |
|---|---|---|
| tagged | les fichiers marqués de tout ce qui est lu (l'endroit de **Ctrl+K**) | Showall |
| the list | les fichiers de la liste tels que la fenêtre les montre : dossier, Branch ou Showall | la même vue |
| this folder | les fichiers du dossier, sans ses sous-dossiers | le dossier |
| folder and subfolders | le dossier et tous les sous-dossiers en dessous (l'endroit de **K**) | Branch |
| the whole disk | tous les dossiers du disque où se trouve le dossier, depuis son haut, lus ou non | Showall |

Le dossier est celui sous le curseur de l'arborescence, ou le haut de la Branch quand la fenêtre en montre une. Les sous-dossiers pas encore lus sont lus sur le disque quand la boîte y cherche pour la première fois, comme **B** les lit. Les fichiers cachés et le filespec comptent comme dans la liste : un fichier que la liste n'afficherait pas n'est pas regardé.

### Tout le disque

Le haut est `C:\` sous Windows, et ailleurs le dossier où le système de fichiers du dossier est monté (`/`, ou `/home` quand c'est un disque à part). La boîte lit tous les dossiers à partir de là, en arrière-plan, sans les lire dans l'arborescence, et n'entre ni dans un autre disque monté à l'intérieur, ni dans les dossiers cachés tant que les fichiers cachés ne sont pas affichés ; elle ne suit aucun lien symbolique. La ligne du bas compte les dossiers et les fichiers lus, et **Esc** l'arrête en gardant ce qui a été trouvé. Les dossiers illisibles (sans permission) sont comptés, et signalés quand rien n'est trouvé.

Une condition sur le texte, et des mots, lisent les fichiers de tout le disque : la boîte demande d'abord. **Enter** avec les résultats ne lit que les dossiers où ils se trouvent et les affiche dans Showall. Quand certains sont hors de l'arborescence de la fenêtre, elle demande d'abord, et le haut du disque devient l'arborescence de la fenêtre, comme le fait **L** avec un chemin hors de l'arborescence : ce qui était lu est abandonné, marques comprises.

Tout le disque ne vaut que pour les dossiers de cette machine : pas sur une autre machine, dans une archive ni sur un montage cloud.

Avec un [catalogue du disque](#un-catalogue-du-disque) fait avec Alt+N dans la boîte, la boîte cherche d'abord dans le catalogue, et ses résultats arrivent en quelques secondes ; ensuite elle parcourt le disque comme ci-dessus et met la réponse à jour. La ligne du bas dit laquelle des deux choses elle fait.

### Les mots

Chaque mot doit se trouver dans le nom du fichier, n'importe où, ou au début d'un mot de son texte : `facture` trouve `Facture-03.pdf`, et un fichier qui dit `factures`, mais pas un qui dit seulement `refacture`. La casse et les accents ne comptent pas : `creation` trouve `Création`. Tous les mots doivent être trouvés, chacun dans le nom ou dans le texte, dans n'importe quel ordre.

### La lecture des fichiers

La boîte lit le texte des fichiers quand ce qui a été saisi l'exige, d'elle-même, une fois la frappe terminée : la rangée **Text** montre combien de fichiers elle a lus, et **Esc** l'arrête en gardant ce qui a été trouvé. **Enter** pendant la lecture affiche les résultats dans la liste quand elle se termine. Seuls sont lus les fichiers que le reste de la condition laisse ouverts : avec `ext = 'md' AND content LIKE '%x%'`, seuls les fichiers `.md`. Une branche avec un [index](#un-index) répond pour les mots sans lire.

La rangée **Text** dit qui répond, avec une marque devant :

| Marque | |
|---|---|
| ● | l'index a répondu pour tous les fichiers, ou rien n'avait à être lu |
| ◐ | l'index a répondu pour certains fichiers ; les autres ont été lus, et la rangée dit où se trouvent la plupart d'entre eux (`most in target/`, un dossier que l'index laisse de côté) |
| ○ | pas d'index ici : tous les fichiers ont été lus ; **Alt+W** indexe le dossier |
| ◷ | l'index est en cours d'interrogation ; la frappe continue |
| ■ | la lecture a été arrêtée avec Esc ; Enter lit le reste |

Sans saisie, elle dit quel index répondrait pour des mots, ou qu'il n'y en a pas et qu'Alt+W en crée un ; pour une condition qui n'a pas besoin de texte, que les noms, les dates et les tailles répondent tout de suite.

Elle demande d'abord, dans la même rangée (`Enter reads the text of 1,234 files (2.3 GiB); Esc does not`) quand les fichiers à lire dépassent 2 Gio au total, sur une autre machine, où ils sont téléchargés par SSH, et sur tout le disque. La frappe continue pendant qu'elle demande. Sur un montage cloud, le texte n'est pas lu : chaque fichier serait téléchargé.

Certains fichiers ne sont pas lus : fichiers binaires (un octet zéro dans leurs 8 premiers Kio, sauf si le fichier est du texte UTF-16), liens symboliques (ils ne sont pas suivis), fichiers de plus de 256 Mio, et ceux qui n'ont pas pu être lus. Un fichier non lu n'est jamais un résultat, pas même de `NOT`.

### Quand rien n'est trouvé

La boîte reste ouverte et dit ce qui a pu écarter les fichiers :

- quelle partie d'une condition aucun fichier ne remplit (`No file here meets: ext = 'exe'`), et pour une condition sur `ext`, les extensions présentes, les plus fréquentes d'abord ;
- combien de fichiers n'ont pas été lus, et pourquoi (binaires, de plus de 256 Mio, liens, illisibles) ;
- pour des mots, comment ils sont cherchés ;
- les fichiers cachés et ceux que le filespec écarte de la liste ;
- qu'elle n'a cherché que dans ce dossier, dans la liste ou parmi les fichiers marqués, quand **Tab** chercherait plus largement ;
- une condition qu'elle ne peut pas lire, avec ce qui ne va pas, ou les colonnes qui existent.

### Touches dans la boîte

| Touche | |
|---|---|
| Enter | affiche les résultats dans la liste ; sans saisie, la liste complète à nouveau ; un `SELECT` ouvre son tableau |
| Tab, Shift+Tab | l'endroit suivant où chercher, ou le précédent |
| F2 | un autre dossier où chercher, choisi dans une arborescence |
| Ctrl+F | [le formulaire](#le-formulaire-ctrlf), qui écrit la condition ; Ctrl+F à nouveau revient à la ligne |
| ↑ ↓ PgUp PgDn, Ctrl+Home, Ctrl+End | se déplacent parmi les résultats |
| ↑ sur le premier résultat | les recherches d'avant, en liste : ↑ ↓ choisissent, taper filtre, Entrée en met une dans la ligne, Suppr l'oublie, Échap ferme la liste |
| Ctrl+V | ouvre le résultat dans la visionneuse, à la ligne trouvée |
| Ctrl+T | marque ou démarque le résultat |
| Alt+N | les [index](#un-index) : les créer, les mettre à jour ou les supprimer |
| Alt+W | indexe les mots du dossier, sur l'écran des index ; Esc revient à la boîte |
| Esc | arrête la lecture ; sinon ferme la boîte |
| F1 | cette page |

### Le formulaire (Ctrl+F)

**Ctrl+F** dans la boîte affiche un formulaire en son milieu, un champ par rangée, avec à côté ce que chacun accepte. Ce qui est rempli devient aussitôt la ligne de la boîte, si bien que la boîte cherche comme avec la frappe, et la ligne, entière, montre la condition écrite : le formulaire est aussi une façon d'apprendre comment chaque chose se dit en SQL.

| Champ | Accepte | Écrit |
|---|---|---|
| Words | des mots, comme saisis dans la boîte | `(name ILIKE '%invoice%' OR words('invoice*'))` pour chaque mot |
| Name has | une partie du nom, ou un motif avec `*` et `?` | `name ILIKE '%report%'`, `name ILIKE 'report%.pdf'` |
| Text has | des mots du texte, chacun par son début | `words('contract* 2026*')` |
| Type | des extensions, avec ou sans le point | `ext = 'pdf'`, `ext IN ('pdf', 'docx')` |
| Size | une taille, après `>`, `<`, `>=`, `<=` (`>=` s'il n'y en a aucun), ou un intervalle `1M..5M` ; k, M, G et T comptent par 1024 | `size > 1048576`, `(size >= 1048576 AND size <= 5242880)` |
| Modified | `today`, `yesterday`, `week`, `month`, `year`, un nombre de jours, une année, un mois ou un jour (`2026`, `2026-03`, `2026-03-31` : cette période), après `>=` ou `<` (depuis, avant), ou un intervalle `2026-01-01..2026-03-31` | `age_days <= 7`, `(modified >= '2026-03-01' AND modified < '2026-04-01')` |
| More (SQL) | toute condition, comme dans la boîte | elle-même, entre parenthèses quand elle contient un OR |

Avec seulement Words rempli, la ligne est ces mots, lus comme des mots. **↑ ↓** passent d'un champ à l'autre ; **Enter** affiche les résultats dans la liste ; **Tab** change toujours l'endroit ; **Esc** ou **Ctrl+F** revient à la ligne, avec ce que le formulaire a écrit. Un champ qui ne peut pas être lu (une taille `big`) est signalé en rouge, et la ligne garde ce qu'elle avait.

Le formulaire s'ouvre sur ce qui est saisi : les mots vont dans Words, et chaque partie d'une condition que le formulaire aurait pu écrire retourne dans son champ ; toute autre partie va dans More, si bien que rien n'est perdu. Une requête entière (`SELECT`) n'a pas de formulaire.

## Une condition SQL

Une condition s'écrit comme la clause `WHERE` d'une requête SQL. Quelques-unes à modifier :

```sql
ext = 'jpg' AND size > 10000000
ext IN ('md', 'txt') AND age_days < 7
name LIKE 'rapport%' AND depth >= 2
ext IN ('md', 'txt') AND content LIKE '%facture%'
```

Chaque fichier constitue une ligne avec ces colonnes :

| Colonne | Définition |
|---|---|
| `name` | le nom complet, avec son extension |
| `ext` | l'extension, en minuscules et sans le point (`''` en l'absence d'extension) |
| `path`, `dir` | le chemin complet du fichier et de son dossier |
| `depth` | nombre de dossiers sous la racine de l'arborescence où se trouve le fichier |
| `size`, `disk` | la taille en octets et l'espace occupé sur le disque |
| `modified` | la date de dernière modification, heure locale, ex. `2026-11-15 09:30:00`: `modified >= '2026-01-01'` |
| `created` | la date de création du fichier, écrite comme `modified` : `created >= '2026-12-01'`. `NULL` là où le système de fichiers ne la garde pas, sur une autre machine et dans une archive |
| `age_days` | jours écoulés depuis cette modification (`age_days < 7` : la dernière semaine) |
| `mode` | les permissions telles qu'écrites : `mode = 644` |
| `kind` | `file`, `link` ou `other` |
| `tagged` | si le fichier est marqué : `NOT tagged` |
| `owner`, `group_name` | l'utilisateur et le groupe propriétaires du fichier, tels que `ls -l` les affiche : `owner <> 'root'`. Sous Windows, le propriétaire et le groupe principal du descripteur de sécurité du fichier (`Administrators`), ou le SID d'un compte supprimé depuis (`S-1-5-21-…-1001`). Sur une autre machine, les numéros qu'envoie SFTP (`1000`) ; `NULL` dans une archive. Le groupe s'appelle `group_name` parce que `group` est un mot de SQL |
| `git` | le statut Git en deux lettres (`' M'`, `'M '`, `'??'`, `'  '` si propre) ; `NULL` hors dépôt ou si Git est désactivé |
| `type` | le type de fichier comme dans Alt+F (`'PNG image, 800 x 600'`, `'Rust source'`, `'empty'`) ; lu seulement si la condition le requiert |
| `dup` | numéro du groupe de doublons (1, 2...), si Alt+D a été exécuté ; `NULL` si le fichier n'est pas un doublon |
| `content` | le texte à l'intérieur du fichier, seulement avec `LIKE` ou `ILIKE` : voir [plus bas](#le-texte-dedans--content) |
| `title`, `author`, `pages` | ce qu'un document dit de lui-même : voir [Ce que les fichiers disent d'eux-mêmes](#ce-que-les-fichiers-disent-deux-mêmes) |
| `width`, `height`, `camera`, `taken` | la taille d'une image, et l'appareil et la date dans l'EXIF d'une photo |
| `artist`, `album`, `year`, `duration` | les étiquettes d'un morceau, et sa durée en secondes |

Les opérateurs sont ceux du [filtre de tables](tables.md#le-filtre-sql) : `=`, `<>`, `<`, `<=`, `>`, `>=`, `LIKE`, `ILIKE`, `REGEXP`, `IN`, `IS NULL`, `AND`, `OR`, `NOT` et parenthèses. Les nombres s'écrivent en entier (`10000000`, non `10e6`). Un nom de colonne inexistant est rejeté avec la liste des colonnes valides.

### Le texte dedans : content

`content LIKE '%facture%'` est vrai pour un fichier qui a `facture` dans son texte, sans tenir compte de la casse : `ILIKE` et `LIKE` sont ici identiques. Les `%` aux extrémités peuvent être omis, puisqu'il cherche toujours un morceau du texte ; un `%` à l'intérieur remplace n'importe quoi sur la même ligne (`content LIKE 'erreur%disque'`), et `_` est un caractère ordinaire. `content NOT LIKE '%brouillon%'` prend les fichiers qui ne l'ont pas.

```sql
ext IN ('md', 'txt') AND content LIKE '%facture%'
content LIKE '%TODO%' AND content NOT LIKE '%DONE%'
```

Chaque texte est cherché en UTF-8, UTF-16 et Windows-1252 à la fois, comme **Ctrl+S** le cherche ([Rechercher dans les fichiers marqués](search.md)). Un fichier UTF-16, comme un `.txt` enregistré par le Bloc-notes, est lu comme du texte et n'est pas écarté comme binaire : il est reconnu à sa marque d'ordre des octets ou, sans elle, aux octets zéro que le texte latin en UTF-16 a d'un côté de chaque paire. `words` et l'index trouvent aussi ses mots. `content` n'accepte que `LIKE` et `ILIKE`, et un texte entre guillemets.

Les fonctions des versions précédentes fonctionnent toujours : `contains('facture')` équivaut à `content LIKE '%facture%'`, et `words('facture mars')` est vrai pour un fichier qui a tous ces mots, entiers, dans n'importe quel ordre (`words('factur*')` prend les mots qui commencent ainsi).

### Ce que les fichiers disent d'eux-mêmes

Certains fichiers portent des informations sur eux-mêmes, et ces colonnes les lisent :

```sql
author LIKE '%Machado%' AND ext IN ('epub', 'pdf')
camera LIKE 'Canon%' AND taken >= '2024-01-01'
width >= 3000 AND height >= 2000
artist = 'Tom Jobim' AND duration > 300
```

| Colonne | Lue dans |
|---|---|
| `title`, `author` | PDF (son dictionnaire Info), Word, PowerPoint, Excel et OpenDocument (`core.xml`, `meta.xml`), EPUB (l'OPF), MOBI et AZW, FB2, et bandes dessinées avec un `ComicInfo.xml` (le titre, sinon la série et le numéro ; le scénariste). `title` est aussi l'étiquette de titre d'un morceau ou d'une vidéo |
| `pages` | PDF, Word et Writer (les pages comptées par le programme qui l'a enregistré), PowerPoint et Impress (les diapositives), bandes dessinées |
| `width`, `height` | PNG, JPEG, GIF, WebP et BMP, d'après leur en-tête ; vidéos MP4 et MOV |
| `camera` | la marque et le modèle dans l'EXIF d'un JPEG, TIFF, PNG, WebP ou d'un fichier raw fondé sur TIFF (`.dng`, `.nef`, `.cr2`...) : `Canon EOS 80D` |
| `taken` | la date de la prise de vue (`DateTimeOriginal`), écrite comme `modified` : `taken >= '2024-06-01'` |
| `artist`, `album`, `year` | les étiquettes des MP3 (ID3), FLAC, Ogg Vorbis et Opus, et M4A |
| `duration` | la durée de ceux-ci, et des vidéos MP4 et MOV, en secondes : `duration > 600` |

Le lecteur est choisi d'après l'extension : une colonne ne coûte donc rien sur un fichier d'une autre sorte, et vaut `NULL` à cet endroit. Chacun lit seulement ce qu'il lui faut (l'en-tête d'une image, les parties de métadonnées d'un document, les étiquettes d'un morceau), avec des limites d'octets et de temps, et seulement quand la condition atteint la colonne : avec `ext = 'pdf' AND author = 'x'`, seuls les PDF sont ouverts. Un PDF est ouvert par le même processus isolé que celui du visualiseur. Elles ne sont lues que sur le disque de cette machine : `NULL` sur une autre machine et dans une archive. Une bande dessinée en RAR est laissée de côté, car la lire demande le programme externe.

### Un index

**Alt+W** dans la boîte de seeK indexe les mots du dossier où elle cherche, sur cet écran, et Esc revient à la boîte, qui répond alors à partir de l'index. **Alt+N** dans la boîte de seeK ouvre les **index** : une ligne pour chaque index de mots et chaque catalogue d'un disque qui existe, avec sa taille ou son nombre de fichiers et sa date. Esc revient à la boîte telle qu'elle était, et cherche à nouveau.

| Touche | |
|---|---|
| W | indexe les mots du dossier où la boîte a commencé (cette section) |
| F | fait le [catalogue du disque](#un-catalogue-du-disque) où se trouve ce dossier |
| F2 | choisit un autre dossier dans une arborescence, et indexe ses mots |
| Enter, U | met à jour l'index de la ligne : pour des mots, seulement les fichiers modifiés ; un catalogue est refait |
| Del, D | supprime l'index de la ligne, après confirmation |
| Esc | arrête ce qui est en cours de création ; sinon revient à la boîte |

Le pied de page écrit le dossier sur lequel agit W et le disque sur lequel agit F avant que l'une des deux touches soit pressée. Depuis la 0.12.0, Alt+N dans l'arborescence et la fenêtre de fichiers dit seulement que les index sont dans seeK.

Les mots, et `words()`, peuvent être résolus par un **index** de la branche, évitant toute lecture directe. L'index parcourt une fois la branche sur le disque, lue ou non, en arrière-plan, **Esc** pouvant l'arrêter en conservant les fichiers indexés : les dossiers cachés aussi, sans suivre de lien symbolique, sans entrer dans un autre système de fichiers monté à l'intérieur ni dans le propre cache de Xylem. Le relancer ne lit que les fichiers modifiés et retire ceux qui ont disparu.

|  | Sans index | Avec un index |
|---|---|---|
| Réponse | chaque fichier est lu quand seeK s'exécute | instantanée |
| Coût | temps à chaque requête | temps lors de l'indexation, et [place dans le cache](#la-place-que-prend-un-index) |
| Recherche | des mots, et des morceaux de texte (`content LIKE`) | des mots et des débuts de mots |
| Fichier modifié depuis | son contenu actuel | relu directement, comme sans index |
| Emplacement | tout emplacement lu | uniquement dans les branches indexées avec Alt+N |

La boîte ne lit d'elle-même que les fichiers auxquels l'index ne répond pas. L'index est interrogé en arrière-plan, et la frappe continue pendant ce temps : sur un index de tout un disque, la première recherche prend quelques secondes, les suivantes moins, et seuls comptent les fichiers sous la branche cherchée. L'index ne retourne jamais de fausse information : un fichier modifié après indexation (taille ou date différente) est relu aussitôt. Un index illisible est signalé dans la boîte.

Ce que l'index ignore : fichiers binaires, fichiers de plus de 64 Mio (seeK les lit), liens symboliques et les dossiers et fichiers configurés dans `index_ignore` dans `config.toml` (ou dans F12, page 4, option E ; par défaut : `.git`, `target`, `node_modules`, `.ssh`, `.gnupg`, `.env`, `*.key`, `*.pem`, `id_rsa`, `id_ed25519`). Retirer les motifs de secrets copie clés privées et mots de passe dans l'index. Les fichiers distants, dans une archive ou sur un montage cloud ne sont pas indexés.

L'index est une copie des mots des fichiers conservée dans le cache de Xylem (`~/.cache/xylem/index`, dans un dossier accessible uniquement à vous ; `%LOCALAPPDATA%\xylem\cache\index` sous Windows) jusqu'à suppression dans les index ou effacement du dossier. Un index illisible (endommagé ou issu d'une autre version) est signalé dans la boîte, ses fichiers sont lus directement et Enter sur sa ligne dans les index le recrée.

### La place que prend un index

Un index garde les mots des fichiers texte de la branche : les fichiers binaires (dont les fichiers PDF et Office) sont seulement marqués comme binaires, et ne prennent presque rien. Sa taille suit la quantité de texte, non la taille de la branche. Mesuré sous Linux, avec l'`index_ignore` par défaut :

| Branche | Fichiers | Index | Créé en | Refait, rien n'ayant changé |
|---|---|---|---|---|
| le source de Xylem (148 Mo, dont environ 9,3 Mo de texte) | 19 810, dont 3 505 texte | 3,9 Mo | 1,1 s | 0,3 s |
| un dossier personnel | 949 174, dont 447 112 texte | environ 1 Go | 6 min 21 s | 12 s (27 fichiers avaient changé) |

Sur ces deux branches, l'index a pris environ 40 % du texte indexé, soit environ 2,4 Ko par fichier texte. Une branche de code, de notes ou de journaux obtient un gros index ; une branche de photos, de vidéos et d'archives, un petit. Les index (Alt+N) affichent la taille de chacun, et Del en supprime un : voir [comment](howto-seek-space.md).

### Un catalogue du disque

seeK sur [tout le disque](#tout-le-disque) parcourt tous les dossiers du disque à chaque recherche, ce qui prend à peu près le temps de `find /`. Un **catalogue** garde ce que ce parcours lit, pour que les recherches suivantes répondent d'abord à partir de lui. **F** dans les index (Alt+N dans la boîte) le fait : il parcourt le disque depuis son haut comme le fait seeK, dossiers cachés compris, et garde le nom, la taille, les dates, le mode, le propriétaire et le groupe de chaque fichier. Le pied de page compte les dossiers et les fichiers, et **Esc** l'arrête en gardant le catalogue d'avant.

Avec un catalogue, seeK sur tout le disque travaille en deux parties :

1. Il évalue les fichiers du catalogue et affiche ce qu'ils trouvent. Un fichier trouvé là est d'abord vérifié sur le disque (toujours présent, même taille et même date) ; un fichier supprimé ou modifié depuis n'est pas affiché.
2. Il parcourt le disque, comme sans catalogue, et n'évalue que les fichiers que le catalogue n'avait pas tels qu'ils sont maintenant : nouveaux, modifiés ou avec un autre mode. Un fichier trouvé dans le catalogue que le parcours ne voit plus quitte les résultats quand le parcours se termine.

Quand le parcours se termine, la réponse est la même que sans catalogue. Une condition sur `owner`, `group_name` ou `created` évalue de nouveau tous les fichiers pendant le parcours, car un changement de propriétaire ne change ni la taille ni la date. Le texte des fichiers (`content`, mots) est lu une fois, dans la première partie, pour les fichiers que le catalogue avait.

**Enter** attend le parcours, comme sans catalogue. **Esc** pendant le parcours l'arrête et garde ce qui a été trouvé ; Enter affiche alors cela.

|  | Sans catalogue | Avec un catalogue |
|---|---|---|
| Premiers résultats | au fil du parcours | en quelques secondes |
| Réponse entière | quand le parcours se termine | quand le parcours se termine, un peu plus tard |
| Coût | le parcours, à chaque recherche | le catalogue : un parcours et environ 60 octets par fichier dans le cache |
| Tenu à jour | (rien n'est gardé) | par vous, avec Enter dans les index ; seeK vérifie le disque de toute façon |

Mesuré sur un disque Linux de 1,8 million de fichiers : le catalogue a pris environ 20 secondes à faire et 110 Mo, et seeK a évalué tous ses fichiers en moins de 3 secondes.

Les colonnes de métadonnées (`title`, `camera`, `artist`...) ne sont pas dans le catalogue : elles sont lues dans les fichiers quand une condition les utilise. Le catalogue est une liste des noms de tous les fichiers du disque, conservée dans le cache de Xylem (`~/.cache/xylem/catalog`, dans un dossier accessible uniquement à vous ; `%LOCALAPPDATA%\xylem\cache\catalog` sous Windows) jusqu'à suppression dans les index ou effacement du dossier. Un catalogue illisible (endommagé ou issu d'une autre version de Xylem) est signalé dans la boîte, et le disque est parcouru comme sans catalogue.

### Une requête entière : SELECT

Quand ce qui est saisi à **K** commence par `SELECT` (ou `WITH`), c'est une requête entière et non une condition : la liste reste telle quelle, et **Enter** ouvre la réponse comme un [tableau](tables.md) dans la visionneuse. La table `files`, avec les colonnes ci-dessus, a les fichiers de l'endroit choisi avec Tab :

| Endroit | La table `files` |
|---|---|
| tagged | les fichiers marqués de la liste |
| the list | les fichiers de la liste, tels que la fenêtre de fichiers les montre |
| this folder | les fichiers du dossier où seeK a commencé, lus sur le disque |
| folder and subfolders | ce dossier et tous les dossiers en dessous, lus sur le disque |
| the whole disk | tous les dossiers depuis le haut du disque, lus sur le disque |

Les trois derniers sont lus quand **Enter** exécute la requête, comme seeK lit [tout le disque](#tout-le-disque) : sans suivre aucun lien symbolique, sans entrer dans un autre disque monté à l'intérieur, et sans les fichiers et dossiers cachés tant qu'ils ne sont pas affichés. L'arborescence ne change pas, et aucun dossier n'y est lu. Le pied de page compte les dossiers et les fichiers lus, puis les secondes de la requête ; **Esc** arrête l'un ou l'autre. Le catalogue du disque n'est pas utilisé : une requête a besoin d'une seule réponse, et le parcours la donne. Une requête lit jusqu'à 5 000 000 de fichiers (chacun prend environ 130 octets de mémoire pendant qu'elle tourne) ; au-delà, elle le dit. Sur une autre machine, dans une archive et sur un montage cloud, une requête ne porte que sur la liste ou ses fichiers marqués. Les colonnes `git` et `dup` sont vides pour les fichiers lus sur le disque. Mesuré sur un disque Linux de 1,8 million de fichiers : `SELECT ext, count(*) FROM files GROUP BY ext` sur tout le disque a pris environ une demi-minute.

**Esc** dans la table rend la boîte avec la requête et son endroit, pour la corriger ; une requête en erreur, ou sans aucune ligne, la rend aussi.

```sql
SELECT ext, count(*) AS quantity, sum(size) AS total_size, avg(size) AS average
FROM files GROUP BY ext ORDER BY total_size DESC

SELECT dir, sum(size) AS bytes FROM files GROUP BY dir HAVING sum(size) > 1000000000

SELECT a.path FROM files a LEFT JOIN files b
  ON b.dir = a.dir AND b.name = a.name || '.sig'
WHERE a.ext = 'iso' AND b.name IS NULL
```

La première dit quelles extensions prennent le plus de place ; la deuxième, les dossiers de plus de 1 Go ; la troisième, les fichiers `.iso` qui n'ont pas de signature à côté d'eux.

`human(n)` écrit un nombre d'octets comme le font les panneaux : `human(sum(size))` donne `1.4 GiB`. C'est du texte, on trie donc par les octets eux-mêmes : `ORDER BY sum(size) DESC`.

La requête est exécutée par SQLite, le langage est donc celui de SQLite : `GROUP BY`, `HAVING`, `ORDER BY`, `LIMIT`, `JOIN`, sous-requêtes, `CASE` et ses fonctions (`count`, `sum`, `avg`, `min`, `max`, `group_concat`, `lower`, `substr`, `strftime`...). Ce qui diffère d'une condition :

| | Condition (`ext = 'jpg'`) | Requête entière (`SELECT ...`) |
|---|---|---|
| `LIKE` | majuscules et minuscules diffèrent ; `ILIKE` ignore la différence | ignore la casse des lettres de A à Z ; il n'y a pas de `ILIKE` |
| `REGEXP` | de même | `name REGEXP '^log-[0-9]{4}'` : une expression régulière trouvée n'importe où dans le texte ; la casse compte, `(?i)` au début l'ignore |
| `contains()`, `words()` | une condition à part entière (`content LIKE`) ; lu par la boîte ; un fichier laissé de côté n'est pas un résultat | une valeur, n'importe où dans la requête : 1, 0, ou `NULL` pour un fichier laissé de côté ; lit sans demander, sauf sur une autre machine (voir ci-dessous) |
| `lines()`, `sha256()` | | le nombre de lignes d'un fichier texte et le SHA-256 de n'importe quel fichier : voir plus bas. Chacune lit son fichier en entier |
| `type` | lu quand la condition en a besoin | de même : chaque fichier n'est ouvert que si la requête utilise la colonne. Hors du disque de cette machine (dans une archive, sur une autre machine, sur un montage cloud), aucun fichier n'est ouvert, et le type est ce que le nom seul indique |
| `owner`, `group_name`, `created`, et celles de [ce que les fichiers disent d'eux-mêmes](#ce-que-les-fichiers-disent-deux-mêmes) | pareil, demandés au disque seulement si la condition en a besoin | pareil, demandés seulement si la requête les utilise : `GROUP BY owner`, `GROUP BY camera`. `NULL` hors du disque de cette machine |
| `tagged` | `NOT tagged` | pareil ; affiché comme 1 ou 0 |
| `top` | | le dossier du haut : le nom du dossier situé juste sous le point où la liste commence (le dossier, la branche de Branch, ou la racine de l'arborescence dans Showall) et sous lequel se trouve le fichier, à n'importe quelle profondeur ; `.` pour un fichier de ce dossier de départ lui-même. `GROUP BY top` additionne chaque dossier de premier niveau avec tous ses sous-dossiers |

[`contains('text')`](#le-texte-dedans--content) et [`words('a b')`](#le-texte-dedans--content) regardent dans les fichiers comme dans une condition, et peuvent se placer n'importe où dans une requête :

```sql
SELECT ext, count(*) AS files FROM files WHERE contains('TODO') GROUP BY ext
SELECT top, sum(words('invoice 2024')) AS with_it, count(*) AS files FROM files GROUP BY top
```

Chacune vaut 1 ou 0 pour son fichier, et `NULL` pour un fichier laissé de côté (binaire, lien symbolique, de plus de 256 MiB, ou illisible) : un tel fichier n'est donc un résultat ni de `contains(...)` ni de `NOT contains(...)` ; `WHERE contains('x') IS NULL` les liste. `words` est résolu par l'index de la branche là où il y en a un ; `contains` lit toujours. Il n'y a pas de question avant la lecture : seuls sont lus les fichiers des lignes qui atteignent l'appel (avec `WHERE ext = 'md' AND contains('x')`, seuls les `.md`), le pied de page montre la requête en cours, et **Esc** l'arrête. Dans une archive, elles lisent ses entrées. Sur une autre machine, les fichiers sont téléchargés par SSH au fil de la lecture, et là la requête demande d'abord : `The query reads the contents of files through SSH: up to 1,234 files (2.3 GiB) may be downloaded. Run it?`. Le nombre est celui de toute la liste, le plus qu'il puisse être : une requête ne sait pas avant de s'exécuter quels fichiers elle lira, donc restreignez-la (`WHERE ext = 'log' AND contains('x')`) pour télécharger moins. L'index de `words` ne concerne que le disque de cette machine. Sur un montage cloud, elles sont refusées, comme dans une condition.

Dans une requête qui nomme `files` deux fois, la colonne cachée `file_id` dit laquelle : `contains(a.file_id, 'x')`.

#### Lignes et empreintes : lines() et sha256()

Deux autres fonctions lisent les fichiers, et ne prennent rien entre leurs parenthèses :

```sql
SELECT ext, count(*) AS files, sum(lines()) AS lines FROM files GROUP BY ext ORDER BY lines DESC
SELECT path FROM files WHERE sha256() = 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855'
SELECT sha256() AS hash, count(*) AS copies, group_concat(name, ' | ') AS names FROM files GROUP BY hash HAVING copies > 1
```

La première compte les lignes de code de chaque extension ; la deuxième trouve le fichier qui a une empreinte que quelqu'un a publiée ; la troisième, les fichiers de même contenu parmi ceux de la liste.

| | |
|---|---|
| `lines()` | les lignes d'un fichier texte : chaque fin de ligne, et une de plus pour une dernière ligne qui n'en a pas. Un fichier vide en a 0. `NULL` pour les fichiers que `contains()` laisse de côté : binaire, lien symbolique, plus de 256 MiB, ou illisible. `sum(lines())` additionne les autres |
| `sha256()` | le SHA-256 du fichier, dans les 64 chiffres qu'écrit `sha256sum`, en minuscules. De n'importe quel fichier, texte ou non, de n'importe quelle taille. `NULL` pour un lien symbolique et pour un fichier qui n'a pas pu être lu |

Chaque appel lit son fichier du début à la fin : restreignez donc la requête avant lui. Avec `WHERE size > 1000000 AND sha256() = '...'`, seuls les fichiers au-dessus de cette taille sont lus. Un fichier est lu une seule fois, quel que soit le nombre de fois où la requête nomme l'appel. Comme pour `contains()`, aucune question n'est posée avant, **Esc** arrête la requête, dans une archive ce sont ses entrées qui sont lues, sur une autre machine la requête demande avant de télécharger, et sur un montage cloud elles sont refusées. Avec `files` deux fois dans la requête : `lines(a.file_id)`.

Un fichier de sommes de contrôle est un tableau pour `file()`, avec les colonnes `hash`, `name` et `algo`, si bien qu'un dossier entier est vérifié contre lui en une seule requête :

```sql
SELECT s.name, CASE WHEN f.name IS NULL THEN 'missing' WHEN sha256(f.file_id) = s.hash THEN 'equal' ELSE 'different' END AS state
FROM file('SHA256SUMS') s LEFT JOIN files f ON f.name = s.name
```

`sha256()` est la seule empreinte qu'une requête calcule : cela sert donc à un fichier de SHA-256. Pour vérifier un fichier contre n'importe laquelle des empreintes, il y a `H`.

Dans le tableau du résultat, `\` filtre les lignes et **Ctrl+B** les écrit dans un fichier avec [Batch](execute.md), comme dans tout tableau. La note en dessous dit combien de lignes sont venues de combien de fichiers, et en combien de temps.

**s** trie les lignes selon la colonne sous le curseur, et **s** de nouveau sur la même colonne les trie dans l'autre sens ; la requête n'est pas relancée. L'ordre est celui de `ORDER BY` : les cellules vides (`NULL`) d'abord, puis les nombres selon leur valeur, puis les textes, sans différence entre majuscules et minuscules. Une colonne faite avec `human()` est du texte, et se trie comme du texte : pour trier par taille, ayez aussi les octets dans une colonne (`sum(size) AS bytes`) et triez sur celle-là. Le tri efface les marques des lignes.

**Ctrl+T** marque dans l'arborescence les fichiers des lignes, et à partir de là ils peuvent être copiés, déplacés ou supprimés comme tous les fichiers marqués. Pour cela la requête doit dire quel fichier est chaque ligne, avec la colonne `path`, ou avec `dir` et `name` :

```sql
SELECT path, size FROM files WHERE size > 100000000 ORDER BY size DESC
```

Avec des lignes marquées (`m`), seuls leurs fichiers sont marqués ; avec un filtre actif, seulement ceux des lignes qu'il garde. Un fichier présent dans plusieurs lignes est marqué une fois. La note dit combien ont été marqués, combien l'étaient déjà et combien ne sont plus dans l'arborescence (supprimés ou renommés depuis l'exécution de la requête). Un résultat de groupes (`GROUP BY ext`) n'a aucun fichier dans ses lignes, et Ctrl+T dit ce qui manque.

#### Une table venue d'un fichier : file()

`file('chemin')` dans une requête est une table gardée dans un fichier, à joindre à la liste : un tableur avec le propriétaire de chaque projet, une liste de noms qui devraient exister, un export d'un autre programme.

```sql
SELECT f.path, o.owner FROM files f JOIN file('owners.csv') o ON o.name = f.name
SELECT o.name FROM file('~/expected.csv') o LEFT JOIN files f ON f.name = o.name WHERE f.name IS NULL
SELECT name FROM files WHERE name NOT IN (SELECT name FROM file('book.xlsx', 2))
```

La première ajoute à chaque fichier le propriétaire qu'un CSV lui donne ; la deuxième, les noms que le CSV attend et que la liste n'a pas ; la troisième, les fichiers que la deuxième feuille d'un tableur ne liste pas.

| | |
|---|---|
| Formats | ceux que la visionneuse montre comme [tableau](tables.md) : `csv`, `tsv`, `jsonl`, `xlsx`, `ods`, `xls`, `xlsb`, `dbf`, `sqlite`, `parquet`. Et un fichier de sommes de contrôle, quel que soit son nom (`SHA256SUMS`, `name.sha256`, les lignes de `sha256sum` ou de BSD) : `hash` en minuscules, `name` tel que le fichier l'écrit, `algo` ; tout en texte, jusqu'à 4 MiB et 100 000 lignes |
| Chemin | un texte entre guillemets, écrit dans la requête ; relatif au dossier où la liste commence, ou entier (`/data/x.csv`, `~/x.csv`). Toujours un fichier sur le disque de cette machine |
| Une feuille | par son numéro, à partir de 1 : `file('book.xlsx', 2)`. Sans lui, la première |
| Une table d'une base de données | par son nom : `file('data.sqlite', 'people')`. Sans lui, la première |
| Colonnes | les noms que donne le fichier. Un nom vide devient `col3` (selon sa place), un nom répété `name_2` ; un nom avec des espaces se met entre guillemets doubles : `o."Full name"` |
| Valeurs | une cellule qui est un nombre est un nombre, même dans un CSV : `quota > 9` compare des nombres, et `007` vaut 7 |
| Limites | 4 fichiers dans une requête, chacun d'au plus 64 MiB de cellules. Un fichier plus gros est refusé, non tronqué : une jointure avec la moitié d'une table donnerait une réponse fausse |

Le fichier est lu en entier avant le départ de la requête, par les lecteurs de la visionneuse, et copié en mémoire ; il n'est pas modifié, et SQLite ne l'ouvre pas. `ATTACH` reste refusé.

Une requête ne fait que lire. SQLite travaille en mémoire, sur une copie de la liste prise au départ de la requête, et n'ouvre lui-même aucun fichier : rien n'est créé, modifié ni attaché, et `PRAGMA` est refusé. Une instruction à la fois. Pendant qu'elle s'exécute, le pied de page montre la requête et les secondes, et **Esc** l'arrête. Un résultat de plus de 256 Mio est coupé là, et la note le dit ; une requête qui demande plus de 1 Gio pour trier ou joindre est refusée.

### Requêtes prêtes

Pour les questions que presque tout le monde pose, il n'y a pas de SQL à écrire : **Alt+V**, puis **Q**, liste les requêtes prêtes par ce à quoi chacune répond. **Enter**, ou la touche à côté, exécute la requête sur la liste. **E** met à la place son SQL dans la boîte seeK, pour le modifier avant de l'exécuter : `LIMIT 20` en `LIMIT 50`, ou `365` jours en `90`.

| | Requête | Ce qu'elle montre |
|---|---|---|
| 1 | Space by top folder, with all that is under it | pour chaque dossier de premier niveau de la liste : taille totale et nombre de fichiers, sous-dossiers compris ; `.` désigne les fichiers du dossier de départ lui-même. À utiliser dans Branch ou Showall : dans un seul dossier il n'y a que `.` |
| 2 | Space by extension | pour chaque extension : taille totale, nombre de fichiers, taille moyenne |
| 3 | The 20 largest files | chemin, taille et date |
| 4 | The folders with the most bytes in them | les 20 dossiers dont les fichiers propres (pas ceux de leurs sous-dossiers) pèsent le plus |
| 5 | Large files not changed for over a year | plus de 100 Mio et plus de 365 jours |
| 6 | How much is kept from each year | fichiers et taille totale par année de la dernière modification |
| 7 | Files by range of size | moins de 1 Kio, moins de 1 Mio, moins de 1 Gio, 1 Gio et plus |
| 8 | What the duplicates waste | pour chaque groupe de doublons : copies, taille de chacune et ce que prennent les copies en trop. Lancez d'abord [Alt+D](duplicates.md) : sans cela il n'y a pas de groupes, et la requête ne donne aucune ligne |
| 9 | The same name in more than one folder | les noms qui se répètent, et en combien d'endroits |
| 0 | Empty files, by folder | combien de fichiers de taille 0 chaque dossier contient |
| A | What changed in the last 30 days, day by day | fichiers et taille totale pour chaque jour |
| B | Names that differ only in upper and lower case | dans chaque dossier, les noms qui ne feraient qu'un seul fichier sur un disque qui ne distingue pas `Readme` de `README` (Windows, macOS) : combien, et comment chacun est écrit. Seules les lettres de A à Z sont comparées |
| C | Names that Windows does not take | les fichiers dont le nom contient un caractère que Windows interdit (`< > : " \ | ? *` ou un caractère de contrôle), se termine par un point ou une espace, ou est l'un de ceux que Windows se réserve (`CON`, `PRN`, `AUX`, `NUL`, `COM1` à `COM9`, `LPT1` à `LPT9`, avec n'importe quelle extension), et lequel des trois cas |
| D | Paths too long for Windows (260 characters and over) | les chemins de 260 caractères et plus, les plus longs d'abord. Le chemin compté est celui de cette machine : sur un autre disque, il commence autrement |

Les requêtes 3, 5, C et D donnent le chemin de chaque fichier, si bien que **Ctrl+T** dans leur résultat marque ces fichiers : pour les renommer avant de les copier vers un autre système, par exemple. Les dossiers de la liste ne sont pas examinés, seulement ses fichiers.

Une requête à vous entre dans la même liste. Dans le tableau de son résultat, **Ctrl+S** demande un titre et garde la requête sous ce titre ; dès lors **Alt+V**, **Q** la liste après les requêtes toutes faites, sous `Yours`, avec la touche suivante (`F`, `G`... ; `E` modifie). **Enter** l'exécute et **E** modifie son SQL, comme pour les autres. Pour changer une requête gardée, modifiez-la avec **E**, exécutez-la et gardez-la de nouveau avec **Ctrl+S** : l'invite propose son titre, et le même titre remplace l'ancienne requête. **Del** sur une requête à vous l'oublie, après confirmation.

Jusqu'à 20 requêtes sont gardées, avec des titres d'au plus 60 caractères, dans `~/.local/state/xylem/history.toml`, à côté de l'historique des invites. Une requête gardée ne peut que lire, comme toute autre.

### D'où vient l'idée

Poser des questions à un disque en SQL est une idée ancienne. Au début des années 2000, Microsoft a prévu WinFS, un stockage relationnel au-dessus de NTFS construit sur le moteur de SQL Server, pour la version de Windows alors appelée Longhorn ; il a été retiré de cette version en 2004 et abandonné en 2006. L'intérêt de l'auteur pour le sujet vient de là. Xylem prend la partie de l'idée qui ne demande pas de nouveau système de fichiers : les fichiers restent où ils sont, et une condition SQL choisit parmi eux.
