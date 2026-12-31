# Choisir des fichiers avec une condition SQL

Cette procédure liste les fichiers JPG de plus de 1 Mo situés sous `~/projects`
et les marque, prêts pour Copier, Déplacer ou Supprimer.

## Étapes

1. Dans l'arborescence, placez le curseur sur `projects` et appuyez sur `K`. La
   boîte seeK s'ouvre, cherchant dans le dossier et ses sous-dossiers.
2. Saisissez `ext = 'jpg' AND size > 1000000`. Les fichiers qui y répondent
   apparaissent au fil de la frappe.
3. Appuyez sur Enter. La fenêtre de fichiers les liste, dans Branch.
4. Appuyez sur Ctrl+T. Les fichiers de la liste sont marqués.

![Les quatre étapes : K sur projects, la condition saisie avec les 12 fichiers qu'elle trouve, Entrée, et les 12 fichiers marqués avec Ctrl+T](../../screenshots/howto-sql-filter.gif)

Le titre de la fenêtre de fichiers affiche la recherche : `seeK: ext = 'jpg' AND
size > 1000000 · in ~/projects and subfolders (12)`. Esc revient au dossier,
sans la recherche ; les marques sont conservées. `K` rouvre la boîte avec la
même condition, pour la modifier.

## Écrire la condition

La condition correspond à ce qui suit `WHERE` dans une requête SQL. Le texte se
place entre guillemets simples et les nombres s'écrivent entiers.

| Pour conserver | Condition |
|---|---|
| fichiers modifiés au cours des 7 derniers jours | `age_days < 7` |
| fichiers Markdown et texte | `ext IN ('md', 'txt')` |
| noms commençant par `report` | `name LIKE 'report%'` |
| noms tels que `log-2026.txt`, par une expression régulière | `name REGEXP '^log-[0-9]{4}'` |
| fichiers pas encore marqués | `NOT tagged` |
| fichiers contenant un texte | `content LIKE '%invoice%'` |

[Une condition SQL](sql.md#une-condition-sql) liste toutes les colonnes.

## Quand le résultat diffère de vos attentes

- **`No column "jpg"`.** Le texte a été saisi sans guillemets. `ext = jpg`
  compare deux colonnes entre elles ; `ext = 'jpg'` compare avec la chaîne.
- **Rien n'est trouvé.** La boîte dit quelle partie de la condition aucun
  fichier ne remplit, et ce que la liste écarte (fichiers cachés, filespec).
- **Des fichiers attendus manquent.** Regardez la rangée `Where` : Tab change
  l'endroit où la boîte cherche (marqués, la liste, ce dossier, dossier et
  sous-dossiers, tout le disque), et F2 choisit un autre dossier.
- **`content` demande confirmation avant exécution.** Elle ne le fait que si
  les fichiers à lire dépassent 2 Gio au total, ou sont sur une autre machine.

Voir aussi : [Filespec](filespec.md),
[Marquage et opérations groupées](tagging.md),
[copier des fichiers en gardant les chemins](howto-copy-with-paths.md),
[trouver des fichiers par les mots](howto-seek-words.md),
[utiliser les fichiers trouvés par seeK](howto-seek-use.md).
