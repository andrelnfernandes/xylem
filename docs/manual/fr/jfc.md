# JFC : comparer deux fichiers

`J` dans la fenêtre de fichiers affiche deux fichiers côte à côte, l'ancienne
version à gauche et la nouvelle à droite, qui défilent ensemble. Les lignes
présentes seulement à gauche sont en rouge, celles présentes seulement à droite
en vert, et dans une ligne modifiée, la partie qui a changé est en surbrillance.
Il ne fait que montrer : rien n'est fusionné, modifié ni enregistré. Pour des
dossiers, utilisez [Comparer](compare.md) (`C`).

C'est le `j` minuscule. Une majuscule dans la fenêtre de fichiers saute au nom
qui commence par elle, comme pour toutes les autres commandes à une lettre.

## Quels fichiers

`J` choisit les deux fichiers avec la première de ces règles qui s'applique :

1. **Deux fichiers marqués.** Avec un seul fichier marqué, ou plus de deux,
   `J` affiche « Tag two files to compare them, or use J on one » et passe aux
   règles 2 et 3 pour le fichier sous le curseur. Avec exactement deux, ils
   sont comparés, celui dont la date de modification est la plus ancienne à
   gauche. Ils peuvent être dans des répertoires différents (Branch, Showall).
   Les deux doivent être des fichiers ordinaires (ou, sur ce disque, des liens
   vers un tel fichier) : un FIFO ou un périphérique est refusé avec « NAME is
   not a file », de même que celui sous le curseur.
2. **Écran partagé** ([F8](split.md)). Le fichier sous le curseur est comparé
   avec le fichier du même nom dans le répertoire de l'autre fenêtre, le
   fichier courant à gauche. Si l'autre fenêtre montre le même répertoire sur
   le même disque, ce serait le fichier lui-même : cette règle est donc sautée.
3. **Sinon**, une invite demande l'autre fichier, préremplie avec le répertoire
   courant. **F2** ouvre le [sélecteur](picker.md), qui accepte ici des
   fichiers. L'invite ne prend qu'un chemin sur ce disque : quand la fenêtre
   montre une machine distante ou l'intérieur d'une archive, le chemin tapé est
   un fichier de ce disque, et l'invite le dit. Un chemin qui n'existe pas, ou
   qui n'est pas un fichier, est signalé et l'invite reste ouverte.

Chaque côté est lu comme **V** le lit : l'encodage de texte détecté, les
fichiers `.gz`, `.xz`, `.zst` et `.bz2` décompressés, les fichiers dans une
archive, les fichiers sur une machine distante. Les deux fichiers sont lus en
entier, jusqu'à la limite de taille de la visionneuse (voir plus bas), avant que
la comparaison ne s'ouvre : sur un réseau lent, cela prend un moment, et Esc ne
peut pas arrêter cette lecture.

## L'écran

Un en-tête pour chaque côté avec son nom, sa taille et sa date (et l'encodage,
quand ce n'est pas UTF-8), les lignes avec les numéros de chaque fichier (un côté
sans ligne à cet endroit affiche un remplissage), et une ligne d'état : combien
de différences, et combien de lignes ont été supprimées (`−`), ajoutées (`+`)
et modifiées (`~`).

Pendant le calcul du diff, qui se fait en arrière-plan, les deux textes
s'affichent sans alignement et l'état indique `Comparing…`.

La souris ne fait rien dans la comparaison, la molette comprise : faites défiler
avec les touches.

## Touches

| Touche | Ce qu'elle fait |
|---|---|
| Up, Down, PgUp, PgDn, Home, End | font défiler les deux côtés ensemble |
| Left, Right | décalent sur le côté (pas avec le retour à la ligne) |
| `}` | différence suivante |
| `{` | différence précédente |
| Tab | passe le focus à l'autre côté |
| `S` | échange les côtés |
| `O` | essaie l'encodage de texte suivant sur le côté qui a le focus |
| `W` | renvoie les longues lignes à la ligne (les colonnes restent alignées ligne par ligne ; Up, Down, PgUp et PgDn avancent alors par ligne d'écran, de sorte qu'une ligne plus haute que l'écran se lit en entier) |
| `F`, `B` | cherchent vers l'avant ou vers l'arrière, dans les deux côtés, à partir du côté qui a le focus |
| Space | occurrence suivante, dans le sens de la dernière recherche |
| `+`, `-` | occurrence suivante, vers l'avant ou vers l'arrière |
| Esc | arrête une comparaison encore en cours ; Esc à nouveau ferme la vue |

La recherche fonctionne comme dans [la visionneuse](viewer.md#rechercher) et
regarde les deux côtés. Dans l'invite de recherche, F3 inverse le sens, comme
là-bas.

## Ce que dit l'état

- **Comparing…** : le diff est encore en cours de calcul.
- **Files are identical (N lines)** : les deux côtés ont été lus en entier et
  leurs octets sont les mêmes : les octets tels que lus, donc un côté `.gz` est
  comparé décompressé.
- **Same text; the bytes differ (BOM, final newline or encoding)** : les lignes
  correspondent, mais pas les fichiers : l'un a une marque d'ordre des octets,
  ou un saut de ligne final que l'autre n'a pas, ou le même texte dans un autre
  encodage (UTF-8 et CP1252, par exemple). Rien n'est marqué, puisque toutes les
  lignes sont les mêmes.
- **Identical except line ends (CRLF/LF)** ou **Identical except trailing
  spaces** : ce sont les seules différences, et elles sont quand même marquées.
  Les espaces en fin d'une ligne modifiée restent visibles.
- **(approximate: took too long)** : le diff a atteint sa limite de temps. Ce
  qu'il montre est correct, mais les blocs modifiés peuvent être plus grands que
  nécessaire. Dans ce cas, il ne dit jamais « identical ».
- **(compared up to line N: a side was cut)** : un côté dépassait la limite
  (voir plus bas) et seul son début a été lu. La comparaison s'arrête à la
  dernière ligne lue du côté coupé ; le reste de l'autre côté n'est pas montré
  comme ajouté, et les fichiers ne sont jamais déclarés identiques. **(compared
  up to lines N and M: a side was cut)** est la même chose quand les deux côtés
  s'arrêtent à des lignes différentes et qu'on ne sait pas lequel a été coupé
  (les deux l'ont été, par exemple). Un côté lu exactement jusqu'à la limite
  compte comme coupé, puisque le fichier peut continuer.
- **Binary files are identical (N bytes)** ou **Binary files differ at byte N
  (sizes A and B)** : si l'un des côtés s'ouvre en hexadécimal, les fichiers
  sont comparés octet par octet, sans lignes, tels qu'ils sont stockés : un
  fichier compressé n'est pas décompressé ici. Esc l'arrête
  (`Comparison stopped (at byte N)`).
- **Comparison stopped** : Esc a arrêté un diff avant sa fin ; Esc à nouveau
  ferme la vue.
- **Cannot compare: …** : un côté n'a pas pu être lu (la raison suit).
- **Not found** : la recherche n'a rien trouvé.
- **Nothing to search in a byte comparison** : `F` et `B` n'ont rien à y
  chercher.
- **Search stopped (took too long): Space continues** : une recherche qui a
  pris plus de 300 ms en une étape s'arrête, et Space reprend à partir de là.

Les caractères de contrôle et de direction du texte s'affichent comme `·`, comme
dans la visionneuse, de sorte qu'une modification qui s'y cacherait reste
visible. Pour la même raison, les journaux sont comparés par leur texte brut :
leurs séquences d'échappement s'affichent comme `·`, et deux journaux qui ne
diffèrent que par les couleurs sont différents. Les tableaux (CSV, SQLite et
autres) sont comparés comme du texte, ou comme des octets s'ils s'ouvrent en
hexadécimal, jamais comme des tableaux.

## Limites

Les fichiers sont traités comme hostiles : tout est donc borné.

- **Taille :** chaque côté est lu jusqu'à `viewer_max_size` (**L** à la page 2
  de la [configuration](configuration.md)) ; un fichier distant jusqu'à la
  limite de la visionneuse pour ceux-ci. Un fichier plus gros n'est comparé
  qu'à son début, et l'en-tête le dit. La lecture fenêtre par fenêtre que la
  visionneuse utilise pour les gros fichiers texte ne s'applique pas : le diff a
  besoin de toutes les lignes.
- **Temps :** le diff dispose de 3 secondes. Ensuite, il termine avec un
  résultat correct mais moins serré et indique `approximate`. Esc l'arrête plus
  tôt.
- **Lignes :** jusqu'à 1 000 000 de lignes par côté ; le reste n'est pas
  comparé et l'état indique où il s'est arrêté.
- **Mots :** la surbrillance de ce qui a changé dans une ligne n'est faite que
  pour les lignes jusqu'à 10 000 caractères ; une ligne plus longue est marquée
  en entier.
- **Recherche :** chaque étape d'une recherche dispose de 300 ms.

## Ce qu'il ne fait pas

- Fusionner, modifier, appliquer des changements ou enregistrer un patch.
- Comparer des dossiers : c'est [Comparer](compare.md) (`C`).
- Comparer trois fichiers.
- Ignorer les espaces en option : il dit seulement quand c'est la seule
  différence.
