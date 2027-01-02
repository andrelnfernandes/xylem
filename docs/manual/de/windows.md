# Windows

Xylem lässt sich auch für Windows kompilieren (Windows Terminal oder klassische
Konsole). Es besteht dort die automatisierten Tests, wurde aber im Alltag noch nicht genutzt – rechnen Sie also noch mit kleineren Ecken und Kanten. Was sich
gegenüber Linux ändert:

- **Berechtigungen / Attribute** (`A`) bearbeitet R, H, S und A: `RA` setzt genau diese Attribute, `+H -A` schaltet einzelne ein
  oder aus. In der Dateiliste erscheinen sie als `r-sa`.
- **Versteckte** Dateien und Verzeichnisse sind solche mit dem Attribut H (ein
  mit einem Punkt beginnender Name ist unter Windows ein gewöhnlicher Name).
- **Ausführen (eXecute)** und **Bearbeiten (Edit)** laufen über `cmd`, mit
  Dateinamen in doppelten Anführungszeichen. Ein `%NAME%` innerhalb eines
  Dateinamens wird von `cmd` dennoch als Umgebungsvariable interpretiert.
- Der Standardeditor ist `notepad`, `O` verwendet `start`, und Ctrl+B schlägt
  `xy-batch.bat` vor (beginnend mit `@echo off`).
- Das Löschen einer schreibgeschützten Datei entfernt diese ohne
  Sonderbehandlung, genau wie `rm` unter Linux.
- Das Kopieren symbolischer Links erfordert den Entwicklermodus oder
  Administratorrechte.
- Der Anzeigemodus für Eigentümer (Alt+F) sowie `owner` und `group_name` in
  seeK geben den Eigentümer und die Primärgruppe aus dem Sicherheitsdeskriptor
  der Datei an, als Kontoname ohne Domäne (`Administrators:None`). Ein seither
  gelöschtes Konto erscheint als seine SID, wie im Explorer
  (`S-1-5-21-…-1001`).
- Die Konfiguration liegt in `%APPDATA%\xylem\config.toml`, der Verlauf in
  `%LOCALAPPDATA%\xylem\`.
- Das integrierte Terminal (Alt+X) startet `cmd` (`%COMSPEC%`). Beim Betreten
  wechselt die Shell zwar in das Verzeichnis des Baums, der Baum folgt jedoch
  nicht den `cd`-Befehlen der Shell, und `$XY_TAGGED` steht nicht zur
  Verfügung.

Für Alt+Q in PowerShell siehe [Beenden](quit.md).

## Bilder

In Windows Terminal ab 1.22 werden Bilder, PDF-Seiten, Comics und Bücher in Seiten mit den Pixeln des Bildschirms gezeichnet, über Sixel: 256 Farben je Bild, auf Zellen, die das Terminal als 10 mal 20 Pixel nimmt und auf seine Schrift streckt, sodass eine Seite lesbar, aber weniger scharf ist als in Kitty unter Linux. Noctty, ein Terminal auf dem Kern von Ghostty, hat das Kitty-Protokoll mit allen Farben; es zeichnet Bilder nur mit OpenGL 4.3 (das die meisten virtuellen Maschinen und der Remotedesktop nicht haben). Die klassische Konsole und ein Terminal über einem älteren ConPTY zeigen Halbblöcke. `xy --graphics` gibt aus, was das Terminal geantwortet hat. Siehe [Bilder](viewer.md#bilder).

## Das Explorer-Menü

`explorer-menu.ps1`, neben `xy.exe` im Zip der Version, fügt dem
Rechtsklickmenü des Explorers **Open with Xylem** hinzu. Auf einem Ordner, auf
der leeren Fläche eines Ordners und auf einem Laufwerk öffnet es diesen Ordner
als Wurzel des Baums; auf einer Datei ihren Ordner mit dem Cursor auf der
Datei. Es ändert nur Ihren Teil der Registry (`HKCU\Software\Classes`) und
braucht daher keinen Administrator:

```
powershell -ExecutionPolicy Bypass -File explorer-menu.ps1
```

Unter Windows 11 steht der Eintrag unter **Weitere Optionen anzeigen**.
`-Uninstall` entfernt ihn, und `-Path` nennt eine `xy.exe` an anderer Stelle;
ohne diese Angabe nimmt das Skript die neben sich, sonst die im `PATH`. Führen
Sie es nach dem Verschieben von `xy.exe` erneut aus.

## Bilder: Noctty

Windows Terminal zeichnet Bilder, Comics und PDF-Seiten über Sixel, mit 256
Farben je Bild, und die klassische Konsole mit Halbblöcken (siehe
[den Betrachter](viewer.md#bilder)). [Noctty](https://noctty.com), ein
Terminal für Windows auf der Grundlage von Ghostty, zeichnet sie mit jedem
Pixel und allen Farben, wie Ghostty unter Linux und macOS. Es
ist nichts einzustellen: Xylem fragt das Terminal, was es kann, und die
Informationsseite (`?`) sagt unter Pictures `the terminal's graphics
(Ghostty, compressed)`.

Scoop installiert Noctty ohne Administratorrechte und legt es in den `PATH`:

```
scoop bucket add noctty https://github.com/amanthanvi/scoop-noctty
scoop install noctty/noctty
```

Sein portables Zip braucht ebenfalls keinen Administrator; sein
Installationsprogramm, WinGet und Chocolatey schon.

Noctty zeichnet Bilder nur mit OpenGL 4.3. Über Remotedesktop und in einer
virtuellen Maschine ohne 3D-Beschleunigung weicht es auf Direct3D aus, das den
Text zeichnet, aber nicht die Bilder: Der Betrachter zeigt dann einen leeren
Rahmen. Stellen Sie dort **Bilder im Betrachter** (**S** auf Seite 2 von F12)
auf `blocks`.
