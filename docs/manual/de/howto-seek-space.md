# Den Platz der Indizes sehen und freigeben

Diese Anleitung listet die von seeK behaltenen Indizes auf, mit dem Platz, den
jeder belegt, und löscht einen davon.

## Schritte

1. Drücken Sie im Baum `K`, um das seeK-Feld zu öffnen.
2. Drücken Sie Alt+N. Die Indizes öffnen sich, eine Zeile für jeden: ein Index
   der Wörter mit seiner Größe, ein Katalog einer Platte mit der Zahl seiner
   Dateien, und das Datum, an dem jeder erstellt wurde. Hier erstellen `W` und
   `F` zuerst je einen.
3. Bewegen Sie sich zu dem zu löschenden Index und drücken Sie Del. Xylem
   fragt: `Delete the index of the words of /home/user/projects? (it can be
   made again)`.
4. Drücken Sie `Y`. Die Fußzeile meldet `The index of /home/user/projects was
   deleted`, und seine Zeile verschwindet.

![Die vier Schritte: K, Alt+N mit W und F, die einen Index und einen Katalog erstellen, Del auf dem Index, und Y löscht ihn](../../screenshots/howto-seek-space.gif)

Das Löschen eines Index gibt seinen Platz frei und sonst nichts: Keine Datei
des Ordners wird angerührt. seeK liest die Dateien dann wieder, wie vor dem
Index.

## Wie viel Platz

Ein Index der Wörter belegt Platz im Verhältnis zum Text der Dateien, die er
abdeckt. Gemessen unter Linux, mit dem voreingestellten `index_ignore`:

| Ordner | Dateien | Index | Erstellt in | Aktualisiert in |
|---|---|---|---|---|
| der Quellcode von Xylem (148 MB, davon etwa 9,3 MB Text) | 19.810, davon 3.505 Text | 3,9 MB | 1,1 s | 0,3 s |
| das Home-Verzeichnis des Autors | 949.174, davon 447.112 Text | etwa 1 GB | 6 min 21 s | 12 s |

Ein Katalog einer Platte belegt etwa 60 Bytes pro Datei: 110 MB für 1,8
Millionen Dateien.

Die Indizes liegen im Xylem-Cache, in Ordnern, die nur Sie lesen können:

| | Linux, macOS, BSD | Windows |
|---|---|---|
| Indizes der Wörter | `~/.cache/xylem/index` | `%LOCALAPPDATA%\xylem\cache\index` |
| Kataloge | `~/.cache/xylem/catalog` | `%LOCALAPPDATA%\xylem\cache\catalog` |

Außerhalb von Windows verlegt `XDG_CACHE_HOME` den Ordner `~/.cache`. Das
Löschen dieser Ordner löscht jeden Index; Alt+N listet dann keinen auf.

Die oberste Zeile der Indizes zählt sie: `1 index kept in Xylem's cache`.

Siehe auch: [ein Index](sql.md#der-platz-eines-index),
[einen Ordner indizieren](howto-seek-index.md),
[finden, was die Platte füllt](howto-disk-space.md).
