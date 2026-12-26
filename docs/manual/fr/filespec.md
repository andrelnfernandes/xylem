# Filespec : le filtre de fichiers

`F` définit quels fichiers s'affichent dans la fenêtre de fichiers (chaque
fenêtre a son propre filtre). Le filespec actif apparaît dans le titre de la
fenêtre. Les spécifications sont séparées par des espaces, `;` ou `,`, et sont
de quatre types :

- **nom :** un motif glob (`*.rs`, `a?c*`, `[abc]*`), insensible à la casse ;
  entre guillemets, un nom peut contenir des espaces (`"mon fichier*"`) ;
- **expression régulière :** entre barres obliques, pour le nom
  (`/^report-\d{4}/`) ; la casse compte, sauf si un `i` suit (`/\.jpe?g$/i`).
  Tout jusqu'à la barre oblique fermante fait partie de l'expression, espaces et
  virgules compris (`/^\d{2,4} /`) ; une barre oblique à l'intérieur s'écrit
  `\/`. Les expressions se combinent avec les globs comme un nom de plus :
  `*.rs /^Cargo\./` affiche les deux ;
- **date :** `<`, `=`, `>`, `<=`, `>=` ou `<>` suivi d'une date dans l'ordre du
  format configuré, avec `/`, `.` ou `-` et une année à 2 ou 4 chiffres
  (`>01/05/2026` ; `2026-05-01` fonctionne toujours), ou `TODAY` et `TODAY-n`
  (`>TODAY-7` : les 7 derniers jours) ;
- **taille :** de même avec un `s` après l'opérateur (`>=s200000`) ; `K`, `M` et
  `G` fonctionnent aussi (`>s100M`).

Un `-` au début inverse la condition (`-*.bak` ; `-<s1K` équivaut à `>=s1K`). Au
sein de chaque type, les spécifications positives sont combinées par OU (OR),
sauf `>a` immédiatement suivi de `<b`, qui désigne l'intervalle entre les deux
(`>=01/05/2026,<=31/05/2026` : le mois de mai) ; `<>` exclut. Entre différents
types, ET (AND) s'applique : `*.txt,=TODAY,<s1000` désigne les fichiers `.txt`
d'aujourd'hui de moins de 1000 octets.

Une expression s'exécute en un temps proportionnel au nom, quelle qu'elle soit,
et une expression trop grande pour être compilée est refusée ; une expression
invalide est refusée avec la colonne où elle se trompe.

L'invite s'ouvre vide, pour que ce que vous tapez ne s'ajoute pas au filespec courant ; **F2** ramène le filespec courant dans la ligne, pour le modifier. `*` (ou une invite vide) affiche tout. **↑** liste les filespecs précédents ([historique](execute.md#historique)). L'historique garde ce que vous avez tapé.

Pour choisir des fichiers par une condition SQL (**W**) ou par les mots qu'ils contiennent (**P**), voir [Trouver des fichiers](sql.md). Pour toutes les façons de trouver des fichiers et des dossiers, voir [Trouver des fichiers et des dossiers](finding.md).

Voir aussi : [la fenêtre de fichiers](files.md), [marquage](tagging.md) (Ctrl+T
dans l'arborescence marque ce qui correspond au filespec).
