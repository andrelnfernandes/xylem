# Mit den Dateien arbeiten, die seeK gefunden hat

Diese Anleitung findet die JPG-Dateien über 1 MB unter `~/projects`, packt sie
in ein Zip und schreibt eine CSV-Datei mit Name und Größe jeder Datei.

## Schritte

1. Setzen Sie den Cursor im Baum auf `projects` und drücken Sie `K`.
2. Geben Sie `ext = 'jpg' AND size > 1000000` ein und drücken Sie Enter. Das
   Dateifenster listet die 12 gefundenen Dateien auf.
3. Drücken Sie Ctrl+T. Die 12 Dateien werden markiert.
4. Drücken Sie Ctrl+F5, geben Sie `big-photos.zip` ein und drücken Sie Enter.
   Die Fußzeile meldet `Archived 12 files into
   /home/user/projects/big-photos.zip`.
5. Drücken Sie Ctrl+B, geben Sie `big-photos.csv` ein und drücken Sie Enter.
   Xylem fragt nach einer Zeile, die für jede markierte Datei geschrieben wird.
6. Geben Sie `%N;%S` ein und drücken Sie Enter. Die Fußzeile meldet `Wrote 12
   lines to /home/user/projects/big-photos.csv`.

![Die sechs Schritte: die Bedingung und Enter, Ctrl+T, Ctrl+F5 erstellt big-photos.zip, Ctrl+B benennt big-photos.csv, und die Zeile %N;%S schreibt sie](../../screenshots/howto-seek-use.gif)

`big-photos.csv` hat dann eine Zeile pro Datei, etwa `DSC_01.jpg;1777400`. In
der Zeile ist `%N` der Name und `%S` die Größe; kleingeschrieben (`%n`, `%s`)
kommen sie für die Shell in Anführungszeichen heraus.
[Batch](execute.md#batch-ctrlb) listet die anderen auf: den Pfad, den Ordner,
den Namen ohne Endung.

## Weiteres mit ihnen tun

Die Liste von seeK ist eine Dateiliste wie jede andere. Mit den markierten
Dateien:

| Um | Drücken Sie |
|---|---|
| sie in einen Ordner zu kopieren | Ctrl+C |
| sie mit ihren Ordnern zu kopieren | Alt+C ([wie](howto-copy-with-paths.md)) |
| sie zu verschieben | Ctrl+M |
| sie zu löschen oder in den Papierkorb zu verschieben | Ctrl+D |
| sie mit einem Zähler umzubenennen | Ctrl+R ([wie](howto-rename-mask.md)) |
| sie in einem Shell-Befehl zu verwenden | Alt+X, dann tippt Alt+O sie ein ([wie](howto-terminal-tagged.md)) |
| ein Skript mit einem Befehl pro Datei zu schreiben | Ctrl+B, ein Name mit der Endung `.sh` und eine Zeile wie `convert %f %b.png` |

Esc kehrt zum Ordner zurück, ohne die Suche; die Markierungen bleiben erhalten.

Siehe auch: [seeK](sql.md), [Markierungen](tagging.md),
[Dateien mit einer Bedingung auswählen](howto-sql-filter.md).
