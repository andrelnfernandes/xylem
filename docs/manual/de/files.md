# Das Dateifenster

Das Dateifenster listet die Dateien des Verzeichnisses unter dem Baum-Cursor
auf, oder die eines gesamten Zweigs (`B`) bzw. aller eingelesenen
Verzeichnisse (`S`). **Enter** kehrt zum Baum zurück, **Esc** ebenfalls (beim
Verzeichnis der ausgewählten Datei).

## Navigation

| Taste | Funktion |
|---|---|
| ↑ ↓ PgUp PgDn Home End | Cursor bewegen |
| ← → | seitenweise hoch und runter (in den Spaltenmodi: vorherige und nächste Datei) |
| Backspace | Dateien des übergeordneten Verzeichnisses anzeigen |
| Shift+Buchstabe, 0–9 | nächste Datei mit diesem Anfangsbuchstaben |
| Space | eine Zeile nach unten |

## Anzeigemodi (Alt+F)

Alt+F wechselt zwischen **Namen in mehreren
Spalten**, **Namen und Größen in Spalten**, **Details** (eine Spalte mit Größe,
Datum und Berechtigungen, Standard) und **langen Namen** (eine Spalte, nur
vollständige Namen).

Vor den langen Namen gibt es zwei weitere Modi:

- **owner**: Größe, `Benutzer:Gruppe` und Berechtigungen (unter Windows der
  Eigentümer und die Primärgruppe der Datei; in Archiven nicht angezeigt);
- **type**: um was für eine Datei es sich handelt, im Sinne des Befehls `file`
  („PNG image, 800 x 600", „ELF 64-bit executable", „python3 script", „Rust,
  UTF-8 text"...), ermittelt aus den ersten Bytes der sichtbaren Dateien.

In den Spaltenmodi verlaufen die Dateien von links nach rechts, ← → bewegen um
eine Datei und ↑ ↓ um eine Zeile; Namen mit mehr als 20 Zeichen werden mit `…`
abgekürzt. Der anfängliche Modus wird über `file_display` in der
[Konfiguration](configuration.md) festgelegt.

## Autoview (F7)

Teilt den Bildschirm zwischen der Dateiliste und dem Inhalt der ausgewählten
Datei, der dem Cursor folgt. Die Tasten des Dateifensters funktionieren
weiterhin (`T` markiert beispielsweise); Shift+↑ ↓ PgUp PgDn Home End scrollen
den Inhalt; `W` schaltet den Zeilenumbruch um, `#` die Zeilennummern; F7, Esc
oder Enter beenden die Ansicht. Angezeigt wird das erste 1 MiB jeder Datei (`V`
zeigt bis zu 16 MiB).

## Dateien öffnen

- `V`: der [Betrachter](viewer.md) (Text oder Hex, mit Suche).
- `E`: der Editor ([Bearbeiten](execute.md)).
- `O`: das Standardprogramm des Systems (`xdg-open`, `open` unter macOS:
  Bilder im Bildbetrachter, PDFs im PDF-Reader...) im Hintergrund. Ctrl+O
  öffnet alle markierten Dateien. Innerhalb eines Archivs wird der Eintrag
  zuerst in einen temporären Ordner entpackt, der beim Beenden von Xylem
  gelöscht wird. Ein anderes Programm kann unter `opener` eingestellt werden.
- `P`: eine Audiodatei oder ein Video innerhalb des Xylem-Rahmens abspielen;
  Alt+P: ein Video mit dem ganzen Terminal
  ([Audio und Video abspielen](#audio-und-video-abspielen)).
- Alt+F5: ein [Archiv](archives.md) wie ein Verzeichnis öffnen.

## Audio und Video abspielen

Xylem hat keinen eigenen Player. `P` übergibt die Datei an einen, der wie ein
Editor innerhalb des Xylem-Rahmens läuft: sein Bildschirm in der Mitte, seine
Tasten, und zurück zur Liste oder zum Betrachter, wenn er endet.

- Eine Audiodatei (`.mp3`, `.flac`, `.ogg`, `.opus`, `.m4a`, `.wav`, `.wma`,
  `.aac`, `.ape`, `.wv`, `.aiff`, `.mka`) geht an `mpv --no-video`, wenn mpv
  installiert ist. In mpv pausiert die Leertaste, ← und → springen zurück und
  vor, `9` und `0` stellen die Lautstärke ein, und `q` kehrt zu Xylem zurück.
- Ein Video (`.mp4`, `.m4v`, `.mkv`, `.webm`, `.mov`, `.avi`, `.wmv`, `.flv`,
  `.mpg`, `.mpeg`, `.ts`, `.ogv`, `.3gp`) geht an mpv mit `--vo=tct`: das Bild
  wird im Rahmen mit farbigen Halbblöcken gezeichnet, zwei Pixel pro Zelle,
  genug, um zu sehen, was ein Video ist. Die Statuszeile von mpv ist aus
  (`--really-quiet`), da sie über das Bild geschrieben würde; das Bild zeigt
  die Zeit, wenn Sie springen oder pausieren.
- **Alt+P** spielt ein Video mit dem ganzen Terminal ab: Xylem überlässt den
  Bildschirm mpv und kehrt zurück, wenn es endet. In einem Terminal, das
  Bilder mit dem Kitty-Protokoll zeichnet (Kitty, Ghostty, WezTerm, mit
  eingeschaltetem `pictures`), zeichnet mpv das echte Bild (`--vo=kitty`); in
  den anderen die Halbblöcke, größer. Alt+P verwendet immer mpv.
- **Ctrl+P** spielt die markierten Audiodateien und Videos nacheinander ab,
  in der Reihenfolge der Liste, mit mpv im Rahmen: ohne Bild, wenn alle
  Lieder sind, in Halbblöcken, wenn eines ein Video ist. `<` und `>` gehen zur
  vorigen und zur nächsten Datei. Die anderen markierten Dateien bleiben
  außen vor, und die Meldung sagt, wie viele. Ctrl+P verwendet immer mpv und
  nimmt bis zu 256 KB Pfade auf einmal (30.000 Bytes unter Windows, dessen
  Befehlszeile kürzer ist).
- `[players]` in der [Konfigurationsdatei](configuration.md) gibt anderen
  Dateien, oder denselben, einen anderen Player für `P`: Namensmuster und ein
  Befehl, wobei der erste Treffer gewinnt, wie in `[editors]`. Die Datei wird
  am Ende angehängt.

  ```toml
  [players]
  "*.mid *.midi" = "timidity"
  "*.mp3" = "mpg123 -C"
  ```

- Ohne mpv und ohne Muster sagt `P` das; `O` öffnet die Datei mit dem
  Programm des Systems.
- Nur Dateien auf der Platte dieser Maschine werden abgespielt: in einem
  Archiv oder über SSH zuerst Copy.
- Der Befehl läuft ohne Shell, und die Datei wird mit ihrem ganzen Pfad
  übergeben, sodass ein Name, der mit `-` beginnt, nicht als Option gelesen
  wird. mpv erhält außerdem `--ytdl=no` und `--load-unsafe-playlists=no` nach
  den Optionen des Befehls und `--` vor der Datei: eine Playlist oder ein Name,
  der wie eine Adresse aussieht, lässt ihn nichts abrufen.
- Im Betrachter öffnet sich eine Audiodatei oder ein Video als Seite dessen,
  was sie über sich selbst sagen: Titel, Interpret, Album, Jahr und Länge (aus
  den Tags von MP3, FLAC, Ogg, Opus und M4A), die Bildgröße und die Länge
  eines Videos (aus MP4, M4V und MOV) und die Größe der Datei. `P` spielt sie
  dort ab, Alt+P spielt ein Video mit dem ganzen Terminal ab, und `H` zeigt
  die Bytes. In der Ansicht der markierten Dateien (Ctrl+V) geht `P` wie
  bisher zur vorherigen Datei.
- Das Rechtsklickmenü einer Audiodatei oder eines Videos hat **Play**.

## Versteckte Richtungszeichen

Manche unsichtbaren Zeichen ändern die Schreibrichtung, sodass ein Name anders aussehen kann, als er wirklich lautet (Trojan Source, CVE-2021-42574; zum Beispiel kann `fatura\u{202E}fdp.sh` wie ein harmloses PDF aussehen). Xylem sendet sie nie an das Terminal: Im Namen erscheinen sie rot markiert, die Fußzeile warnt mit "Name has hidden bidirectional characters", wenn der Cursor auf einem solchen Namen steht, und `O` fragt vor dem Öffnen nach und zeigt den Namen mit den als `\u{XXXX}` ausgeschriebenen Zeichen.

## Die Zwischenablage

`Y` oder Ctrl+Insert kopiert den Pfad der Datei (im Baum den des
Verzeichnisses) in die Zwischenablage; Ctrl+Y kopiert die Pfade der markierten
Dateien, einen pro Zeile; `y` im Betrachter kopiert den Pfad der betrachteten
Datei. Dies funktioniert auch über SSH und tmux (OSC 52) und behält den Inhalt
der Zwischenablage nach dem Beenden von Xylem unter X11 und Wayland bei.

Alt+Y öffnet ein Menü der Formen, in denen der Pfad kopiert werden kann, jede mit dem,
was sie kopieren würde; eine Ziffer oder Enter auf der Zeile kopiert:

| | Form | Was kopiert wird |
|---|---|---|
| 1 | The whole path | was `Y` kopiert |
| 2 | The name | `report.pdf` |
| 3 | The folder | der Ordner, in dem die Datei liegt |
| 4 | From the current folder | der Pfad unterhalb des Ordners, in dem das Fenster steht: in einem Branch `2024/report.pdf` |
| 5 | In quotes, for a shell | der Pfad als ein Argument einer Befehlszeile: `'/data/it'\''s here.txt'` |
| 6 | As a `file://` address | `file:///data/a%20b.txt`, für einen Browser oder ein Dokument |

Mit markierten Dateien hat das Menü dieselben Formen für alle unter Buchstaben
(`A`, `B`...): ein Pfad pro Zeile, und in Anführungszeichen alle in einer Zeile,
durch Leerzeichen getrennt, bereit, einem Befehl zu folgen.

Die Anführungszeichen sind die einfachen einer Unix-Shell, in denen nichts eine
Bedeutung hat: eine Datei, deren Name `$(...)`, ein `;` oder einen Zeilenumbruch
enthält, bleibt beim Einfügen ein einziges Argument und führt nichts aus. Unter
Windows sind es doppelte Anführungszeichen. In einem Fenster auf einem anderen
Rechner ist der Pfad in Anführungszeichen der dortige, es gibt keine
`file://`-Adresse, und eine weitere Form kopiert den Pfad auf jenem Rechner ohne
`user@host:`. In einem Archiv gibt es ebenfalls keine `file://`-Adresse.

## Einen Hash prüfen

`H` auf einer Datei prüft sie gegen einen Hash, um zu wissen, dass ein Download
vollständig angekommen ist und die Datei ist, die ihr Herausgeber erstellt hat. Es
fragt nach dem Hash:

- **Einfügen** und Enter drücken. Die Ziffern allein, in Groß- oder
  Kleinbuchstaben, mit einem Etikett davor (`sha256:…`) oder die ganze Zeile einer
  Prüfsummendatei gehen alle.
- **Enter ohne Eingabe** sucht eine Prüfsummendatei neben der Datei: eine der Datei
  allein (`name.sha256`, `name.sha512`, `name.sha1`...), dann eine des Ordners
  (`SHA256SUMS`, `SHA512SUMS`, `CHECKSUMS`, `checksums.txt`...), und nimmt daraus
  die Zeile dieser Datei.
- **Ohne beides** wird der SHA-256 der Datei gezeigt und in die Zwischenablage
  kopiert, um ihn mit dem Auge zu vergleichen oder anderswo einzufügen.

Die Art des Hashes ergibt sich aus seiner Länge: SHA-256 (64 Ziffern), SHA-512
(128), SHA-384, SHA-224 und SHA-1 (40). Die Antwort sagt `MATCHES` oder `DOES NOT
MATCH`, wogegen, und den Hash, den die Datei hat. Die Datei wird im Hintergrund
gelesen: die Fußzeile zeigt, wie weit sie ist, und `Esc` hält an.

MD5 wird abgelehnt, und eine Übereinstimmung per SHA-1 kommt mit einer Warnung: eine
Datei kann absichtlich so gemacht werden, dass sie den MD5 oder den SHA-1 einer
anderen hat; sie unterscheiden also einen beschädigten Download von einem
vollständigen, aber keine gefälschte Datei von der echten. Eine Prüfsummendatei
schützt nur so weit wie ihre Herkunft: eine, die vom selben Ort wie die Datei
heruntergeladen wurde, sagt, dass der Download vollständig ist, nicht, dass der Ort
ehrlich war.

Was eingefügt wird und was eine Prüfsummendatei enthält, wird als Text von außen
gelesen: nur hexadezimale Ziffern bekannter Länge gelten als Hash, die Namen in
einer Prüfsummendatei werden nur mit dem Namen der Datei verglichen (keiner wird
geöffnet oder verfolgt), und höchstens 4 MiB davon werden gelesen. `H` arbeitet auf
dem Datenträger dieses Rechners, nicht auf einem anderen Rechner und nicht in einem
Archiv; dort liest `sha256()` in einer [Abfrage](sql.md) die Dateien.

## Weitere Befehle

| Taste | Funktion |
|---|---|
| `T` / `U` | Datei markieren / Markierung aufheben und nach unten gehen ([Markierungen](tagging.md)) |
| `C` / `M` | Datei [kopieren / verschieben](copy-move.md) |
| `D` oder Del | Datei [löschen](delete.md) (Shift+Del: endgültig) |
| `R` | Datei [umbenennen](rename.md); Ctrl+R benennt markierte Dateien mit einer Maske um |
| `K` / `Ctrl+K` | [seeK](sql.md): Dateien über Wörter oder eine SQL-Bedingung finden (Ordner und Unterordner / markierte) |
| `Alt+N` | die Wörter dieses Zweigs [indizieren](sql.md#ein-index) oder den [Katalog der Platte](sql.md#ein-katalog-der-platte) erstellen, damit seeK sofort antwortet |
| `A` | [Berechtigungen](attributes.md) |
| `N` | [Datum ändern](attributes.md) |
| Alt+S | [Sortieren](sort.md) |
| Ctrl+S / Ctrl+V | [markierte Dateien durchsuchen / betrachten](search.md) |
| Ctrl+B | [Batch](execute.md): ein Skript mit einer Zeile pro markierter Datei |
| F5 / Ctrl+F5 | ein [Archiv](archives.md) mit der Datei / den markierten Dateien erstellen |
| Alt+I | Info: Details zur Datei ([Informationen](info.md)) |

Siehe auch: [das Baumfenster](tree.md), [die aktiven Tasten](keys.md).
