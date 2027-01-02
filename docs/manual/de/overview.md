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

## Was Xylem anderen Programmen überlässt

Manches macht Xylem absichtlich nicht selbst: Ein spezialisiertes Programm
kann es besser, und Xylem bindet es ein.

- **Hex-Bearbeitung:** Xylem hat keinen eigenen Hex-Editor: Einen zu schreiben und zu pflegen wäre viel
  Arbeit für wenig Nutzen, und Bytes von Hand zu bearbeiten ist ein leichter
  Weg, eine Datei zu beschädigen. Stattdessen öffnet E auf einer Binärdatei
  `hexedit`, `heh`, `bvi` oder `dhex` (den installierten oder den von Ihnen
  gewählten) im Rahmen und in den Farben von Xylem, oder einen grafischen wie
  ImHex oder GHex. Siehe [Bearbeiten](execute.md). Er ist ein Werkzeug für wenige und überschreibt die Bytes ohne Weg zurück: deshalb ist er ausgeschaltet, bis Sie ihn in F12 einschalten, und dort steht auch, wie man ihn vom Betrachter unterscheidet.
- **Text bearbeiten:** Ihr Editor (`$VISUAL`, `$EDITOR` oder der in F12
  eingestellte), und auf Wunsch ein eigener Editor je Dateityp (`[editors]`).
- **SSH:** das `ssh` des Systems, sodass Ihre Schlüssel, der Agent,
  `~/.ssh/config` und Jump-Hosts wie überall sonst funktionieren.
- **Cloud-Speicher:** Google Drive, S3 und andere über `rclone mount`; Xylem
  erkennt die Einbindung und passt sich an. Siehe [Cloud-Speicher](cloud.md).
- **Git:** das Programm `git` selbst.
- **Reinen Text blättern:** `less`, für das, was es besser kann: es zeigt die Ausgabe eines Befehls, während der Befehl noch schreibt, folgt ihr wie `tail -f` und braucht weniger Speicher. `xy --view` mag wie die Ausnahme in dieser Liste aussehen, und der Unterschied zum Hex-Editor sind die Kosten: ein Editor für Bytes müsste geschrieben und gepflegt werden, während der Betrachter schon da war und `--view` ihn nur von der Shell aus erreicht, für das, was ein Pager nicht liest (Tabellen, PDF, Bücher, Bilder, Archive). Siehe [Eine Datei im Betrachter](cli.md#eine-datei-im-betrachter).
- **Dateien öffnen** (O): das Programm der Arbeitsumgebung für jeden Typ
  (`xdg-open`).
- **Drucken:** `lp %t` mit eXecute.
- **Andere Archivformate:** Ihr Packprogramm, mit eXecute
  oder im Terminal.

## Nicht vertrauenswürdige Dateien

Xylem liest jede Datei so ein, als wäre sie darauf ausgelegt, das Programm
anzugreifen. Das Anzeigen einer Datei führt nichts daraus aus, das Entpacken
eines Archivs schreibt nicht außerhalb des Zielorts und jeder Leser stoppt an
einem Größenlimit. [Sicherheit](security.md) listet die Limits auf und was nicht
abgedeckt ist.
