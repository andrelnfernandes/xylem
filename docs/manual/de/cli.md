# Die Befehlszeile

```
xy [--cwd-file DATEI] [ORT]
xy --view DATEI
```

## Was geöffnet wird

| `ORT` | Öffnet |
|---|---|
| nichts | das aktuelle Verzeichnis |
| `VERZEICHNIS` | dieses Verzeichnis als Wurzel des Baums |
| `user@host:` oder `user@host:PFAD` | einen Rechner über SSH, im Home-Verzeichnis oder unter `PFAD` |
| `ssh://[user@]host[:port][/PFAD]` | dasselbe mit Portangabe |
| `docker://[user@]container[/PFAD]` | einen laufenden Container über `docker exec` |

Dieselben Adressen funktionieren beim Befehl `L` (Log) innerhalb von Xylem.
Siehe [entfernte Rechner](remote.md).

## Eine Datei im Betrachter

`xy --view DATEI` zeigt eine Datei dieses Datenträgers im [Betrachter](viewer.md), wie `V` es tut, und sonst nichts vom Programm: ein Pager für alles, was der Betrachter liest (Text, Tabellen, Bücher, Bilder, PDF, Berichte).

- **Q oder Esc** kehrt zur Shell zurück. Der Exit-Code ist 0.
- **V und Enter tun nichts.** Im Dateimanager schließen sie den Betrachter, weil sie ihn aus der Liste öffnen; hier hat ihn keine Taste geöffnet.
- **Die Tasten des Betrachters** funktionieren wie nach `V`: Bewegen und GOTO, die Suche, Hex und Text, Zeilenumbruch und Zeilennummern, die Zeichenkodierung, der Filter für Zeilen und für eine Tabelle, die Seiten eines Buchs, eines Comics oder eines PDFs, die Optionen des Lesers, der Git-Diff, die Hilfe (F1).
- **E** öffnet Ihren Editor mit der Datei und kehrt mit dem neuen Inhalt zum Betrachter zurück.
- **Eine Taste, die den Betrachter verlassen würde**, wird abgelehnt, und der Betrachter meldet `Not available with --view`: Heute ist das der Batch der Datensätze (Ctrl+B).
- **Was auf `--view` folgt, ist der Name**, wie auch immer er aussieht: `xy --view -x` zeigt die Datei `-x`.
- **Ein Name, der sich nicht anzeigen lässt**, wird gemeldet, bevor sich der Bildschirm ändert, mit Exit-Code 1: `cannot view FILE` und der Grund, oder `FILE is a directory`. `--view` nimmt eine Datei und verträgt sich weder mit einem Verzeichnis noch mit `--cwd-file`.
- **Eine Datei, deren Lesen danach scheitert** (auf einem langsamen Mount, wo sie im Hintergrund gelesen wird und Esc abbricht), beendet das Programm mit dem Grund und Exit-Code 1.

Die Datei durchläuft dieselben Leser und dieselben getrennten Prozesse wie mit `V`, mit denselben Grenzen ([Sicherheit](security.md)). Auf diesem Weg noch nicht gelesen: die Standardeingabe, mehrere Dateien, eine Datei auf einem anderen Rechner oder in einem Archiv.

## Optionen

| Option | Funktion |
|---|---|
| `--view DATEI` | Zeigt `DATEI` im Betrachter und sonst nichts; Q oder Esc beendet. Siehe [Eine Datei im Betrachter](#eine-datei-im-betrachter). |
| `--cwd-file DATEI` | Schreibt bei Alt+Q das aktuelle Verzeichnis in `DATEI`. Eine Shell-Funktion liest es aus und wechselt das Verzeichnis. [Beenden und Verzeichnis der Shell wechseln](quit.md) enthält die Funktion. |
| `--default-config` | Gibt eine kommentierte Konfigurationsdatei mit allen Optionen und Standardwerten aus. |
| `--man` | Zeigt die Handbuchseite an. Bei umgeleiteter Ausgabe wird deren roff-Quelltext ausgegeben. |
| `-h`, `--help` | Zeigt die Optionen und den Pfad der Konfigurationsdatei an. |
| `-V`, `--version` | Zeigt die Version an. |

## Die Handbuchseite installieren

Die `.deb`- und `.rpm`-Pakete installieren sie automatisch. Aus einer Binärdatei
oder über Cargo:

```bash
mkdir -p ~/.local/share/man/man1 && xy --man > ~/.local/share/man/man1/xy.1
```

## Mit einer kommentierten Konfiguration starten

```bash
mkdir -p ~/.config/xylem && xy --default-config > ~/.config/xylem/config.toml
```

Dies überschreibt eine bestehende `config.toml`.

## Umgebungsvariablen

| Variable | Wirkung |
|---|---|
| `XDG_CONFIG_HOME` | Die Konfiguration wird aus `$XDG_CONFIG_HOME/xylem/` statt `~/.config/xylem/` gelesen. |
| `SHELL` | Die Shell des integrierten Terminals. |
| `VISUAL`, `EDITOR` | Der Editor für `E`, falls in der Konfiguration keiner festgelegt ist. |
| `XY_DOCKER` | Das Programm für `docker://`-Adressen. `XY_DOCKER=podman` verwendet Podman. |

Innerhalb des integrierten Terminals setzt Xylem `XY_TERMINAL=1` sowie in bash,
zsh und fish `XY_TAGGED` mit den markierten Dateien. Siehe
[das integrierte Terminal](terminal.md).

Siehe auch: [Konfiguration](configuration.md).
