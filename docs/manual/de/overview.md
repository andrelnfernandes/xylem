# Was Xylem ist

Xylem ist ein Dateimanager für das Terminal, der mit der Tastatur bedient
wird: ein Verzeichnisbaum oben, die
Dateien des Verzeichnisses unter dem Cursor darunter, Statistiken rechts und ein
Menü mit Ein-Buchstaben-Befehlen in der Fußzeile. Der Befehl lautet `xy`.

## Der Bildschirm auf einen Blick

![Der Bildschirm von Xylem mit seinen fünf Teilen, umrahmt und nummeriert: 1 Kopfzeile, 2 Baum, 3 Dateien, 4 Statistiken, 5 Fußzeile](../../screenshots/tree-parts.png)

| | Teil | Was er zeigt |
|---|---|---|
| 1 | Kopfzeile | den Pfad des Ordners unter dem Cursor, die Version, Datum und Uhrzeit |
| 2 | Baum | die Ordner, wie in der Seitenleiste eines grafischen Dateimanagers: ↑ ↓ bewegen, → öffnet einen Ordner |
| 3 | Dateien | die Dateien des Ordners unter dem Cursor; Enter wechselt zu ihnen |
| 4 | Statistiken | den Platz auf dem Datenträger und wie viele Dateien eingelesen, angezeigt und markiert sind |
| 5 | Fußzeile | die Tasten, die jetzt gehen: der hervorgehobene Buchstabe jedes Worts ist seine Taste |

Auswendig lernen muss man nichts. Die Fußzeile zeigt immer die Tasten, die
dort gehen, wo Sie sind, und Ctrl oder Alt halten, oder F4 drücken, zeigt die
anderen. F1 öffnet die Hilfe zu dem, was auf dem Bildschirm ist, Esc schließt,
was geöffnet wurde, und ein Befehl, der löscht oder überschreibt, fragt
vorher. [Der Bildschirm](screen.md) beschreibt jeden Teil im Detail.

## Einlesen von Verzeichnissen (Logging)

Xylem liest ein Verzeichnis in den Speicher ein, wenn Sie es anfordern, und
behält es dort. Das nennt man Einlesen (*logging*). `→` liest ein Verzeichnis
ein, `*` liest den gesamten Zweig unter dem Cursor ein, und `-` gibt einen
Zweig aus dem Speicher frei.

Zwei Befehle listen eingelesene Dateien aus mehreren Verzeichnissen gleichzeitig
auf: `B` (Branch) listet die Dateien des Verzeichnisses und aller darunter
liegenden Verzeichnisse auf, und `S` (Showall) listet alle eingelesenen Dateien
auf. In diesen Listen markieren Sie Dateien mit `T`, und die Ctrl-Befehle wirken
dann auf die markierten Dateien: Ctrl+C kopiert sie, Ctrl+D löscht sie, Ctrl+R
benennt sie mit einer Maske um.

Dateien in einem nicht eingelesenen Verzeichnis erscheinen in keiner Liste und
werden von keinem Befehl berührt.

## Was die Befehle abdecken

| Aufgabe | Tastenkürzel | Thema |
|---|---|---|
| Kopieren oder Verschieben, mit oder ohne Quellpfade | `C`, `M`, Ctrl+C, Alt+C | [Kopieren und Verschieben](copy-move.md) |
| Löschen und Wiederherstellen aus dem Papierkorb | `D`, Ctrl+Z | [Löschen](delete.md) |
| Eine oder mehrere Dateien mit Maske umbenennen | `R`, Ctrl+R | [Umbenennen](rename.md) |
| Bestimmte Dateien nach Name, Datum oder Größe filtern | `F` | [Filespec](filespec.md) |
| Zwei Verzeichnisse vergleichen | `C` im Baum | [Vergleichen](compare.md) |
| Datei als Text, Hexadezimal oder Tabelle ansehen | `V` | [Der Betrachter](viewer.md) |
| ZIP, 7z und TAR wie Verzeichnisse öffnen | Alt+F5 | [Archive](archives.md) |

[Die Menüs](menus.md) erklärt die Anordnung der Tasten und
[die Befehle](commands.md) listet alle auf.

[Vergleiche](comparison.md) stellt Xylem anderen Dateimanagern für das
Terminal gegenüber.

## Nicht vertrauenswürdige Dateien

Xylem liest jede Datei so ein, als wäre sie darauf ausgelegt, das Programm
anzugreifen. Das Anzeigen einer Datei führt nichts daraus aus, das Entpacken
eines Archivs schreibt nicht außerhalb des Zielorts und jeder Leser stoppt an
einem Größenlimit. [Sicherheit](security.md) listet die Limits auf und was nicht
abgedeckt ist.
