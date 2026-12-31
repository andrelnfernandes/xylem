# Dateien und Ordner finden

Xylem hat mehrere Wege, Dinge zu finden. Jeder beantwortet eine andere Frage,
und sie fallen in drei Gruppen: an einen Ort gehen, die Liste filtern und in
den Dateien suchen.

| Sie wollen | Taste | Was Sie bekommen |
|---|---|---|
| *Diesen* Ordner, über Teile seines Namens | `\|` im Baum | der Baum-Cursor geht dorthin ([Unscharfe Suche](fuzzy.md)) |
| *Diese* Datei der Liste, über Teile ihres Namens | `\|` im Dateifenster | der Datei-Cursor geht dorthin ([Unscharfe Suche](fuzzy.md)) |
| Einen Pfad, den Sie kennen, Ebene für Ebene | `\` oder `/` | der Baum-Cursor folgt dem, was Sie tippen ([Treespec](treespec.md)) |
| Den nächsten Namen, der mit einem Buchstaben beginnt | Shift+Buchstabe | der Cursor geht dorthin ([Das Baumfenster](tree.md)) |
| Die Dateien mit diesem Namen, Datum oder dieser Größe | `F` | die Liste zeigt nur sie, bis zur nächsten Änderung ([Filespec](filespec.md)) |
| Die Dateien mit diesen Wörtern in Name oder Text, oder die eine Bedingung erfüllen | `K` | die Ergebnisse beim Tippen; Enter macht sie zur Liste ([seeK](sql.md)) |
| Die markierten Dateien mit diesem Text darin | Ctrl+S | die anderen verlieren ihre Markierung ([Markierte Dateien durchsuchen](search.md)) |

## An einen Ort gehen

**Unscharfe Suche** (`|`), **Treespec** (`\`, `/`) und **Shift+Buchstabe**
bewegen den Cursor und ändern sonst nichts. Nehmen Sie `|`, wenn Sie sich an
ein Stück des Namens erinnern, aber nicht daran, wo er ist; Treespec, wenn Sie
den Pfad kennen; Shift+Buchstabe, um im aktuellen Ordner zu springen.

## Die Liste filtern

**Filespec** (`F`) und **seeK** (`K`) bestimmen, welche Dateien das
Dateifenster zeigt, und der Filter bleibt, bis Sie ihn ändern: Der Titel des
Fensters zeigt ihn. `F` ist für Namen, Daten und Größen; seeK für Wörter im
Namen oder im Text oder eine SQL-Bedingung auf alles, was Xylem von einer
Datei weiß. Sie gelten zusammen, und Ctrl+T markiert dann alle Dateien, die
durchgekommen sind.

seeK sucht im Ordner und seinen Unterordnern und liest die noch nicht
eingelesenen von der Platte; mit Tab im Feld ändert sich das auf diesen
Ordner, die Liste, die markierten Dateien oder die ganze Platte. Enter macht
die Ergebnisse zur Liste. Ein Katalog der Platte (Alt+N im Feld) lässt die
ganze Platte in Sekunden antworten.

## In den Dateien suchen

**seeK** (`K`) liest den Text der Dateien von selbst und ist sofort fertig bei
einem mit Alt+N in seinem Feld indizierten Zweig: Wörter finden Dateien über Name oder Text,
und `content LIKE '%text%'` ist Teil einer Bedingung. **Ctrl+S** durchsucht
die markierten Dateien nach einem Stück Text und hebt die Markierung derer
ohne ihn auf, und Ctrl+V zeigt dann jeden Treffer.

Schritt für Schritt: [Dateien nach Wörtern finden](howto-seek-words.md),
[einen Ordner indizieren](howto-seek-index.md) und
[die ganze Platte durchsuchen](howto-seek-disk.md). Ein Index belegt Platz im
Xylem-Cache, etwa 40 % des Textes, den er abdeckt:
[die Messungen](sql.md#der-platz-eines-index).

Beide lesen UTF-8, UTF-16 und Windows-1252. Sie unterscheiden sich darin, was
sie hinterlassen: seeK macht die gefundenen Dateien zur Liste und markiert
nichts; Ctrl+S bleibt in der Liste, die Sie haben, hebt die Markierung der
Dateien ohne den Text auf und behält den Text für **Leertaste** in Ctrl+V.
Ctrl+S sucht auch nach Bytes (Hex).

## Markieren, was gefunden wurde

Jeder dieser Wege endet in Markierungen, wenn Sie auf viele Dateien wirken
wollen:

- `|`: Ctrl+T markiert das gewählte Ergebnis; Alt+T markiert die Liste.
- `K`: Ctrl+T im Feld markiert das gewählte Ergebnis; nach Enter markiert
  Ctrl+T die ganze Liste.
- `F`: Ctrl+T markiert jede Datei, die durchgekommen ist.
- Ctrl+S lässt nur die Dateien markiert, die den Text enthalten.

Dann wirken Ctrl+C, Ctrl+M, Ctrl+D und Batch auf die markierten Dateien.
Siehe [Markierungen](tagging.md).
