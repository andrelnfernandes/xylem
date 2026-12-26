# Trouver des fichiers : SQL et la boîte de recherche

Le [filespec](filespec.md) choisit les fichiers par nom, date et taille. Xylem les trouve aussi par une condition écrite en SQL, sur ce qu'il sait de chaque fichier et sur son contenu (**W**), et par les mots qu'ils contiennent (**P**). Pour aller à un fichier ou un dossier par des morceaux de son nom, voir [Recherche approximative](fuzzy.md) ; pour toutes les façons de trouver, [Trouver des fichiers et des dossiers](finding.md).

## Une condition SQL (W)

**W** prend une condition formulée comme la clause `WHERE` d'une requête SQL, et la liste affiche alors uniquement les fichiers qui y répondent, en plus du filespec. **Ctrl+W** recherche uniquement parmi les fichiers marqués. Cela fonctionne dans le répertoire, dans Branch et dans Showall, et seulement sur ce qui est lu : un fichier que Xylem n'affiche pas ne sera jamais retourné.

```sql
ext = 'jpg' AND size > 10000000
ext IN ('md', 'txt') AND age_days < 7
name LIKE 'rapport%' AND depth >= 2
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
| `age_days` | jours écoulés depuis cette modification (`age_days < 7` : la dernière semaine) |
| `mode` | les permissions telles qu'écrites : `mode = 644` |
| `kind` | `file`, `link` ou `other` |
| `tagged` | si le fichier est marqué : `NOT tagged` |
| `git` | le statut Git en deux lettres (`' M'`, `'M '`, `'??'`, `'  '` si propre) ; `NULL` hors dépôt ou si Git est désactivé |
| `type` | le type de fichier comme dans Alt+F (`'PNG image, 800 x 600'`, `'Rust source'`, `'empty'`) ; lu seulement si la condition le requiert |
| `dup` | numéro du groupe de doublons (1, 2...), si Alt+D a été exécuté ; `NULL` si le fichier n'est pas un doublon |

Les opérateurs sont ceux du [filtre de tables](tables.md#le-filtre-sql) : `=`, `<>`, `<`, `<=`, `>`, `>=`, `LIKE`, `ILIKE`, `REGEXP`, `IN`, `IS NULL`, `AND`, `OR`, `NOT` et parenthèses. Les nombres s'écrivent en entier (`10000000`, non `10e6`). Un nom de colonne inexistant est rejeté avec la liste des colonnes valides, et une condition à laquelle aucun fichier ne correspond ne modifie rien.

Le titre de la fenêtre affiche la condition après le filespec, et le message indique le nombre de fichiers correspondants. **Ctrl+T** les marque tous, permettant de les copier, déplacer, supprimer ou passer à un [Batch](execute.md). **W** avec une saisie vide réaffiche la liste complète. La première fois, **↑** affiche plusieurs exemples modifiables.

### Dans les fichiers : contains()

`contains('texte')` est vrai pour tout fichier contenant ce texte, sans tenir compte des majuscules/minuscules, comme la [recherche](search.md) de Ctrl+S (`*` dans le texte remplace toute chaîne sur la même ligne) :

```sql
ext IN ('md', 'txt') AND contains('facture')
contains('TODO') AND NOT contains('DONE')
```

`contains` lit toujours les fichiers lors de l'exécution, ce qui prend du temps : un index conserve des mots, non des fragments (pour l'index, voir `words` ci-dessous). Avant la lecture, Xylem demande confirmation en indiquant le nombre de fichiers et d'octets à lire : `No index: read the contents of 1,234 files (2.3 GB)?` (sur machine distante, il précise qu'ils seront téléchargés via SSH). Seuls les fichiers dont le résultat dépend du contenu sont lus : avec `ext = 'md' AND contains('x')`, seuls les fichiers `.md`. Le pied de page indique la progression et **Esc** arrête la lecture : la liste affiche alors les résultats trouvés jusqu'alors.

Certains fichiers sont ignorés, et le message final indique le décompte : fichiers binaires (octet zéro dans les 8 premiers Kio), liens symboliques (non suivis), fichiers dépassant 256 Mio et fichiers illisibles. Un fichier ignoré n'est jamais retourné, pas même avec `NOT contains(...)`.

Sur un point de montage cloud, `contains` est refusé : chaque fichier devrait être téléchargé. La liste conserve ce qui a été trouvé lors de la lecture : un fichier modifié ou ajouté ultérieurement ne réapparaît qu'en relançant **W**.

`contains` s'emploie seul comme condition reliée par `AND`, `OR` et `NOT` (`contains('a') = 1` est refusé), et prend un texte entre guillemets.

### Mots entiers et un index : words()

`words('facture mars')` est vrai pour un fichier contenant tous ces mots, dans n'importe quel ordre et emplacement. Un mot est une suite de lettres et chiffres, comparée sans casse ni accents : `words('creation')` trouve `Création`. Contrairement à `contains`, il ne cherche pas de sous-chaîne : `words('facture')` ne trouve pas `factures`. Un `*` placé juste après un mot accepte tout mot commençant par ce préfixe : `words('factur*')` trouve `facture` et `factures`, et `words('andre*')` trouve `André` et `Andrea`.

```sql
words('facture 2024') AND ext IN ('txt', 'md', 'csv')
words('fatur* 2024')
```

`words` peut être résolu par un **index** de la branche, évitant toute lecture directe. **Alt+N** dans l'arborescence (ou dans la fenêtre de fichiers, pour le dossier du fichier) indexe les fichiers lus de la branche après confirmation : il les lit une fois en arrière-plan, **Esc** pouvant arrêter le processus en conservant les fichiers indexés. Le relancer ne lit que les fichiers modifiés et retire ceux qui ont disparu. Sur une branche déjà indexée, Alt+N propose de réindexer ou de supprimer l'index.

|  | Sans index | Avec un index |
|---|---|---|
| Réponse | chaque fichier est lu lors de W | instantanée |
| Coût | temps à chaque requête | temps et espace lors de l'indexation |
| Recherche | fragment de texte (`contains`) ou mots et préfixes (`words`) | mots et préfixes (`words`) |
| Fichier modifié depuis | son contenu actuel | relu directement, comme sans index |
| Emplacement | tout emplacement lu | uniquement dans les branches indexées avec Alt+N |

Avant la lecture, la confirmation indique les deux données : `Index: 3,120 files up to date. No index: read the contents of 12 files (1.2 MiB)?`. Lorsque l'index répond pour tous les fichiers, aucune question n'est posée et le message indique `answered by the index`. L'index ne retourne jamais de fausse information : un fichier modifié après indexation (taille ou date différente) est relu aussitôt.

Ce que l'index ignore : fichiers binaires, fichiers de plus de 64 Mio (W les lit à la demande), liens symboliques et les dossiers et fichiers configurés dans `index_ignore` dans `config.toml` (ou dans F12, page 4, option E ; par défaut : `.git`, `target`, `node_modules`, `.ssh`, `.gnupg`, `.env`, `*.key`, `*.pem`, `id_rsa`, `id_ed25519`). Retirer les motifs de secrets copie clés privées et mots de passe dans l'index. Les fichiers distants, dans une archive ou sur un montage cloud ne sont pas indexés.

L'index est une copie des mots des fichiers conservée dans le cache de Xylem (`~/.cache/xylem/index`, dans un dossier accessible uniquement à vous ; `%LOCALAPPDATA%\xylem\cache\index` sous Windows) jusqu'à suppression via Alt+N ou effacement du dossier. Un index illisible (endommagé ou issu d'une autre version) est signalé, ses fichiers sont lus directement et Alt+N le recrée.

### Une requête entière : SELECT

Quand ce qui est saisi à **W** commence par `SELECT` (ou `WITH`), c'est une requête entière et non une condition : la liste reste telle quelle, et la réponse s'ouvre comme un [tableau](tables.md) dans la visionneuse. Les fichiers de la liste sont la table `files`, avec les colonnes ci-dessus. **Ctrl+W** ne donne à la requête que les fichiers marqués.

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
| `contains()`, `words()` | une condition à part entière ; demande avant de lire ; un fichier laissé de côté n'est pas un résultat | une valeur, n'importe où dans la requête : 1, 0, ou `NULL` pour un fichier laissé de côté ; lit sans demander, sauf sur une autre machine (voir ci-dessous) |
| `lines()`, `sha256()` | | le nombre de lignes d'un fichier texte et le SHA-256 de n'importe quel fichier : voir plus bas. Chacune lit son fichier en entier |
| `type` | lu quand la condition en a besoin | de même : chaque fichier n'est ouvert que si la requête utilise la colonne. Hors du disque de cette machine (dans une archive, sur une autre machine, sur un montage cloud), aucun fichier n'est ouvert, et le type est ce que le nom seul indique |
| `owner`, `group_name` | | l'utilisateur et le groupe propriétaires du fichier, tels que `ls -l` les affiche : `GROUP BY owner`, `owner <> 'root'`. Demandés au disque pour chaque fichier, seulement si la requête les utilise. `NULL` hors du disque de cette machine, et sous Windows. Le groupe s'appelle `group_name` parce que `group` est un mot de SQL |
| `tagged` | `NOT tagged` | pareil ; affiché comme 1 ou 0 |
| `top` | | le dossier du haut : le nom du dossier situé juste sous le point où la liste commence (le dossier, la branche de Branch, ou la racine de l'arborescence dans Showall) et sous lequel se trouve le fichier, à n'importe quelle profondeur ; `.` pour un fichier de ce dossier de départ lui-même. `GROUP BY top` additionne chaque dossier de premier niveau avec tous ses sous-dossiers |

[`contains('text')`](#dans-les-fichiers--contains) et [`words('a b')`](#mots-entiers-et-un-index--words) regardent dans les fichiers comme dans une condition, et peuvent se placer n'importe où dans une requête :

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

Pour les questions que presque tout le monde pose, il n'y a pas de SQL à écrire : **Alt+V**, puis **Q**, liste les requêtes prêtes par ce à quoi chacune répond. **Enter**, ou la touche à côté, exécute la requête sur la liste. **E** met à la place son SQL dans l'invite de W, pour le modifier avant de l'exécuter : `LIMIT 20` en `LIMIT 50`, ou `365` jours en `90`.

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

Poser des questions à un disque en SQL est une idée ancienne. Au début des années 2000, Microsoft a prévu WinFS, un stockage relationnel au-dessus de NTFS construit sur le moteur de SQL Server, pour la version de Windows alors appelée Longhorn ; il a été retiré de cette version en 2004 et abandonné en 2006. L'intérêt de l'auteur pour le sujet vient de là. Xylem prend la partie de l'idée qui ne demande pas de nouveau système de fichiers : les fichiers restent où ils sont, et une condition SQL choisit parmi ceux qui sont déjà lus.

## La boîte de recherche (P)

**P** ouvre une boîte de recherche au-dessus de l'écran, et **Ctrl+P** l'ouvre sur les fichiers marqués. Elle trouve les fichiers selon les mots qu'ils contiennent, sans condition SQL.

Y taper une condition, comme `ext = 'exe'`, cherche ces mots dans les
fichiers ; la boîte le signale et renvoie à **W**, où va une condition.

Au fil de la frappe, les fichiers correspondants s'affichent immédiatement :
- Les mots correspondent à des mots entiers, et le dernier mot utilise la recherche par préfixe lors de la saisie (`facture mar` cherche `facture mar*`).
- Lorsqu'une branche dispose d'un index (**Alt+N**), les résultats des fichiers indexés apparaissent instantanément.
- S'il existe des fichiers non indexés, la barre d'état indique leur nombre et leur taille en octets. Ils ne sont lus que sur confirmation explicite (appuyez sur **Alt+R**, ou sur **Enter** en l'absence de résultat indexé).
- Chaque résultat affiche l'indicateur de marque (`*`), le nom du fichier, son dossier, sa date de modification et un extrait assaini (~80 caractères, sans caractères de contrôle ni inversions bidirectionnelles) de la première ligne correspondante.
- Touches dans la boîte de recherche :
  - **↑ / ↓**, **PgUp / PgDn**, **Ctrl+Home / Ctrl+End** : naviguent dans les résultats.
  - **Enter** : saute directement au fichier sélectionné dans la fenêtre de fichiers et ferme la boîte.
  - **Ctrl+V** : ouvre le fichier dans la visionneuse directement à la ligne de l'extrait.
  - **Ctrl+T** : bascule la marque (tag) du fichier sélectionné directement dans la boîte.
  - **Alt+R** : demande confirmation et lance la lecture des fichiers non indexés.
  - **Esc** : annule la lecture des fichiers non indexés ou ferme la boîte de recherche.
