# Rechercher dans les fichiers marqués

## Ctrl+S

Recherche dans tous les fichiers marqués de la liste et **démarque ceux qui ne
correspondent pas**, avec progression et `Esc` pour arrêter. Cela fonctionne
aussi à l'intérieur des [archives](archives.md).

**Ctrl+S ou seeK ?** Ctrl+K (seeK sur les fichiers marqués) avec
`content LIKE '%texte%'` trouve les mêmes fichiers, mais en fait la liste et
laisse les marques comme elles étaient. Ctrl+S garde la liste et resserre les
marques, pour que le prochain Ctrl+C ou Ctrl+M n'agisse que sur les fichiers
qui ont le texte, et Ctrl+V parcourt ensuite leurs correspondances. Il cherche
aussi des octets (hex), ce que seeK ne fait pas.

À l'invite, **F2** active ou désactive la sensibilité à la casse (en ignorant la
casse, cela vaut aussi pour les lettres accentuées : `AÇÃO` trouve `ação`) et
**F4** passe d'un mode à l'autre parmi trois :

- **text+Unicode** (par défaut) : chaque terme est cherché à la fois en UTF-8,
  en UTF-16 (petit et grand boutiste, avec ou sans BOM) et en Windows-1252, en
  une seule lecture de chaque fichier. Un fichier enregistré en UTF-16 par le
  Bloc-notes se trouve en tapant le mot comme d'habitude.
- **text** : UTF-8 seulement, ligne par ligne, comme le lit le `contains()` de seeK.
- **hex** : des paires d'octets telles que `4d 5a`.

### Termes, AND, OR et NOT

Plusieurs termes peuvent être combinés, comme dans le `contains()` de [seeK](sql.md) :

| Saisie | Garde les fichiers qui ont |
|---|---|
| `invoice AND 2026` | les deux |
| `jpg OR png` | l'un ou l'autre |
| `invoice AND NOT draft` | le premier et pas le second |
| `(jpg OR png) AND NOT thumb` | les parenthèses regroupent |
| `"tax invoice"` | le texte entre guillemets, espaces compris |
| `x'4D5A' AND x'504B'` | ces octets, comme les littéraux binaires de SQL |

`invoice AND 2026` garde ici les mêmes fichiers que
`contains('invoice') AND contains('2026')` dans seeK. NOT passe avant AND, et AND
avant OR. Les opérateurs s'écrivent en majuscules : `salt and pepper` est un
seul terme, les trois mots tels que tapés, de sorte qu'une recherche d'avant
garde son sens. Des mots sans rien entre eux forment un seul terme ; un terme
avec des parenthèses ou un `"` se met entre guillemets (`""` entre guillemets
est un guillemet). Jusqu'à 16 termes. La recherche arrête de lire un fichier dès
que le résultat est décidé : un AND qui a échoué, un OR qui a trouvé son terme.

### Ce que text+Unicode laisse à text

- Un `*` au milieu d'un terme correspond à n'importe quoi sur la même ligne
  (`error*disk`), et un tel terme ne s'étend jamais sur plusieurs lignes. En
  text+Unicode, un terme avec un `*` est cherché comme texte seulement (UTF-8),
  et le message de fin le signale.
- En ignorant la casse, les lettres qui ont une forme majuscule et une forme
  minuscule sont trouvées dans les deux casses dans tous les encodages (latin,
  grec, cyrillique). Une lettre comme `ß`, dont la majuscule fait deux lettres,
  est cherchée telle que tapée, et le message le signale.
- Une occurrence en UTF-16 ne compte qu'à une position paire du fichier, et une
  occurrence en Windows-1252 seulement quand elle n'est pas un morceau d'une
  lettre UTF-8 (`Ã` est le premier octet de `é` en UTF-8), de sorte qu'un terme
  n'est pas trouvé par accident. Un terme dans une écriture dont les octets
  UTF-16 ressemblent à de l'ASCII (le chinois, par exemple) peut encore
  correspondre à du texte ASCII ordinaire : passez alors en text avec **F4**,
  pour l'UTF-8 seulement.

## Ctrl+V

Ouvre les fichiers marqués dans la [visionneuse](viewer.md), l'un après
l'autre : **N**ext et **P**rev changent de fichier (Alt+Home et Alt+End :
premier et dernier) et **U** démarque le fichier courant. Le terme recherché est
partagé avec Ctrl+S : après un Ctrl+S, **Space** dans Ctrl+V va directement à
l'occurrence suivante, en passant au fichier marqué suivant lorsque la fin du
fichier est atteinte.

Enchaînement courant : marquer des fichiers (`T`, ou Ctrl+T dans une vue
Branch), chercher un terme avec Ctrl+S, ouvrir avec Ctrl+V, puis appuyer sur
Space pour parcourir les occurrences d'un fichier à l'autre.
