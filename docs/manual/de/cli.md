# Die Befehlszeile

```
xy [--cwd-file DATEI] [ORT]
xy --chooser-file DATEI [--chooser-nul] [--chooser-one] [--chooser-dir] [ORT]
xy [-s] [-tN] --view DATEI... [+ZEILE | +/TEXT]
BEFEHL | xy [-s] [-tN] --view - [+ZEILE | +/TEXT]
```

## Was geöffnet wird

| `ORT` | Öffnet |
|---|---|
| nichts | das aktuelle Verzeichnis |
| `VERZEICHNIS` | dieses Verzeichnis als Wurzel des Baums |
| `DATEI` | ihr Verzeichnis als Wurzel, mit dem Cursor auf der Datei im Dateifenster |
| `user@host:` oder `user@host:PFAD` | einen Rechner über SSH, im Home-Verzeichnis oder unter `PFAD` |
| `ssh://[user@]host[:port][/PFAD]` | dasselbe mit Portangabe |
| `docker://[user@]container[/PFAD]` | einen laufenden Container über `docker exec` |

Dieselben Adressen funktionieren beim Befehl `L` (Log) innerhalb von Xylem.
Siehe [entfernte Rechner](remote.md).

Eine Datei ist das, was „Öffnen mit“ eines Dateimanagers übergibt: Der
Menüeintrag (`xylem.desktop`) führt `xy %f` aus und bietet Xylem für Ordner
an, sodass Thunar, Nautilus, Dolphin und die anderen es unter „Öffnen mit“
für einen Ordner aufführen, und für eine Datei, sobald Sie Xylem als andere
Anwendung gewählt haben. Bei einer versteckten Datei, die die Liste nicht
zeigt, bleibt der Cursor im Baum.

## Dateien für ein anderes Programm auswählen

`xy --chooser-file DATEI` lässt ein anderes Programm Sie nach Dateien fragen:
ein Editor, ein Skript oder der „Datei öffnen“-Dialog eines grafischen
Programms. Xylem öffnet sich wie gewohnt, mit `CHOOSING` in der Kopfzeile, und
alles funktioniert wie immer: Branch, Showall, Filespec, `W` und die unscharfe
Suche, sodass die Dateien aus vielen Ordnern kommen können.

| Taste | Funktion |
|---|---|
| Enter, im Dateifenster | schreibt die markierten Dateien der Liste in `DATEI`, oder die Datei unter dem Cursor, wenn keine markiert ist, und beendet |
| Enter, im Baum | wechselt wie immer zu den Dateien (mit `--chooser-dir` wählt es den Ordner) |
| Q, oder Esc im Baum | beendet, ohne etwas auszuwählen |
| V | zeigt die Datei im Betrachter, da Enter das nicht mehr tut |

| Option | Funktion |
|---|---|
| `--chooser-nul` | beendet jeden Pfad mit einem NUL-Byte statt mit einem Zeilenumbruch |
| `--chooser-one` | nur eine Datei: Enter wählt die Datei unter dem Cursor, markiert oder nicht |
| `--chooser-dir` | ein Ordner: Enter im Baum wählt den Ordner unter dem Cursor |

- **Was geschrieben wird:** ein absoluter Pfad pro Zeile, jeder mit einem
  Zeilenumbruch am Ende, die Bytes jedes Namens so, wie sie auf dem
  Datenträger stehen. Ein Link bleibt ein Link. `DATEI` wird zuerst geleert,
  sodass nichts von vorher zählt, und eine neue ist nur für Sie lesbar.
- **Ein Name mit einem Zeilenumbruch** würde als zwei Pfade gelesen, daher wird
  er mit dem Grund abgelehnt, und nichts wird geschrieben. Mit `--chooser-nul`
  lässt er sich auswählen. Ein `\r` in einem Namen wird ebenso abgelehnt.
- **Abgelehnt, mit dem Grund:** Dateien in einem Archiv und Dateien eines
  entfernten Rechners, die das fragende Programm nicht öffnen könnte.
- **Die Fragen von Q kommen weiterhin:** ein laufendes Senden an einen
  entfernten Rechner, bearbeitete, noch nicht gesendete Kopien, ein Programm,
  das im integrierten Terminal läuft. `confirm_quit` fragt nicht noch einmal:
  Enter hat es schon gesagt.
- **Alt+Q** schreibt weiterhin das Verzeichnis in die `--cwd-file` und beendet,
  ohne etwas auszuwählen.

| Exit-Code | Wann |
|---|---|
| 0 | die Pfade wurden geschrieben |
| 1 | nichts wurde ausgewählt (Q, Esc, Alt+Q) |
| 2 | `DATEI` ließ sich nicht schreiben; der Grund geht an die Standardfehlerausgabe |

[Dateien für einen Editor, ein Skript oder einen Dialog auswählen](howto-chooser.md)
hat Beispiele für Neovim, die Shell und den „Datei öffnen“-Dialog des Desktops.

## Eine Datei im Betrachter

`xy --view DATEI` zeigt eine Datei dieses Datenträgers im [Betrachter](viewer.md), wie `V` es tut, und sonst nichts vom Programm: ein Pager für alles, was der Betrachter liest (Text, Tabellen, Bücher, Bilder, PDF, Berichte).

- **Q oder Esc** kehrt zur Shell zurück. Der Exit-Code ist 0.
- **Kein Rahmen um den Text.** Die Zeilen beginnen in der ersten Spalte des Bildschirms, sodass eine Auswahl mit der Maus des Terminals nur den Text kopiert, ohne `│` an den Seiten. Die Kopfzeile sagt, was nach `V` der Rahmen sagt (`TEXT`, `HEX`, `RENDERED`). Eine Tabelle behält ihr Gitter und ein Bild seinen Rahmen.
- **Mehrere Dateien:** `xy --view a.txt b.txt c.txt` öffnet die erste, und die Kopfzeile sagt `[file 1 of 3]`. **N** geht zur nächsten und **P** zur vorherigen, wie zwischen den markierten Dateien nach Ctrl+V. Eine Suche, die in einer Datei nichts mehr findet, geht in den folgenden weiter (in den vorherigen, wenn rückwärts gesucht wird). Alle Namen werden geprüft, bevor sich der Bildschirm ändert, und `+120` oder `+/text` gilt für die erste Datei. Ein Name, der mit `-` beginnt, bekommt nach dem ersten ein eigenes `--view`: `xy --view a.txt --view -b`.
- **`-s`** zeigt mehrere aufeinanderfolgende Leerzeilen als eine, wie `most -s` und `less -s` es tun. Die Zeilen werden dann ohne die ausgelassenen gezählt, in den Zeilennummern und in `+120`. **`-t4`** setzt alle 4 Spalten einen Tabstopp (1 bis 16; ohne `-t` 8). Beide stehen vor `--view` oder nach dem ersten Namen und gelten für Text: Eine Tabelle, ein gerendert gezeigtes Markdown-Dokument oder ein Buch ändern sich nicht. Auch die Leerzeilen einer Datei über 16 MiB werden nicht zusammengefasst, da sie durch ein Fenster gelesen wird.
- **Leertaste** ist der nächste Bildschirm, bis etwas gesucht wird; nach einer Suche geht sie zum nächsten Treffer, wie nach `V`.
- **`+120`** beginnt bei Zeile 120 und **`+/text`** bei der ersten Zeile mit diesem Text, ohne Beachtung der Groß- und Kleinschreibung; die Leertaste geht dann zum nächsten. Sie stehen vor `--view` oder nach dem Namen: `xy --view notizen.txt +/todo`. Direkt nach `--view` sind sie der Name der Datei.
- **Ctrl+Z** hält das Programm an und gibt das Terminal an die Shell zurück, wie bei jedem Pager; `fg` holt es dorthin zurück, wo es war. Nicht unter Windows. Im Dateimanager ist Ctrl+Z Oops.
- **V und Enter tun nichts.** Im Dateimanager schließen sie den Betrachter, weil sie ihn aus der Liste öffnen; hier hat ihn keine Taste geöffnet.
- **Die Tasten des Betrachters** funktionieren wie nach `V`: Bewegen und GOTO, die Suche, Hex und Text, Zeilenumbruch und Zeilennummern, die Zeichenkodierung, der Filter für Zeilen und für eine Tabelle, die Seiten eines Buchs, eines Comics oder eines PDFs, die Optionen des Lesers, der Git-Diff, die Hilfe (F1).
- **E** öffnet Ihren Editor mit der Datei und kehrt mit dem neuen Inhalt zum Betrachter zurück.
- **Eine Taste, die den Betrachter verlassen würde**, wird abgelehnt, und der Betrachter meldet `Not available with --view`: Heute ist das der Batch der Datensätze (Ctrl+B).
- **Was auf `--view` folgt, ist der Name**, wie auch immer er aussieht: `xy --view -x` zeigt die Datei `-x`.
- **Ein Name, der sich nicht anzeigen lässt**, wird gemeldet, bevor sich der Bildschirm ändert, mit Exit-Code 1: `cannot view FILE` und der Grund, oder `FILE is a directory`. `--view` nimmt eine Datei und verträgt sich weder mit einem Verzeichnis noch mit `--cwd-file`.
- **Eine Datei, deren Lesen danach scheitert** (auf einem langsamen Mount, wo sie im Hintergrund gelesen wird und Esc abbricht), beendet das Programm mit dem Grund und Exit-Code 1.

Die Datei durchläuft dieselben Leser und dieselben getrennten Prozesse wie mit `V`, mit denselben Grenzen ([Sicherheit](security.md)). Auf diesem Weg noch nicht gelesen: eine Datei auf einem anderen Rechner oder in einem Archiv.

### Die Standardeingabe

`BEFEHL | xy --view -` zeigt, was ein Befehl schreibt, wie `less` und `most` es tun: `git log | xy --view -`, `journalctl -b | xy --view -`. Eine Datei namens `-` ist `./-`.

- **Sie wird zuerst bis zum Ende gelesen**, bevor sich der Bildschirm ändert, sodass Ctrl+C einen Befehl, der nie endet, noch anhält. Was während des Lesens hinzukommt, wird nicht verfolgt.
- **Was sie ist**, sagen ihre Bytes, da es keinen Namen gibt: Text, eine Tabelle, ein PDF, ein Bild, der Bericht eines Archivs.
- **Bis zu 512 MiB** werden behalten, und die Kopfzeile sagt `(standard input, cut at 512 MiB)`, wenn es mehr war. Sie liegen in einer Datei von Xylem selbst, in seinem Cache-Ordner, nur für Sie lesbar und entfernt, wenn das Programm endet.
- **E und `y`** werden abgelehnt (`Not available for the standard input`): Es gibt keine Datei von Ihnen zu bearbeiten und keinen Pfad zu kopieren.
- **Eine Handbuchseite:** `MANPAGER="xy --view -" man ls` zeigt sie mit Fettdruck und Unterstreichung, jedes in einer Farbe (siehe [Was ein Programm für ein Terminal geschrieben hat](viewer.md#was-ein-programm-für-ein-terminal-geschrieben-hat)).
- **Ohne Pipe** (`xy --view -` allein eingegeben) sagt es das und endet mit Exit-Code 1.

Die Tasten kommen vom Terminal, während der Text aus der Pipe kommt. Nur unter Linux ausprobiert.

### Die Ausgabe in einer Pipe oder in einer Datei

Geht die Ausgabe woandershin als in ein Terminal (`xy --view notizen.txt | head`, `man ls | xy --view - > ls.txt`, ein `PAGER` mit `xy --view -` in einem Skript), gibt es keinen Bildschirm, auf dem der Betrachter erscheinen könnte, und die Bytes gehen so durch, wie sie sind, wie bei `most`, `less` und `more`:

- **Die Dateien, eine nach der anderen**, oder die Standardeingabe werden in die Ausgabe kopiert, und der Exit-Code ist 0. Ein Leser, der früher geht (`| head`), ist kein Fehler.
- **Nichts vom Betrachter gilt:** `+120`, `-s` und `-t4` werden ignoriert, eine komprimierte Datei kommt komprimiert heraus und ein PDF als seine Bytes, und die Standardeingabe hat keine Größengrenze.
- **Alle Namen werden zuerst geprüft:** Ein falscher wird mit Exit-Code 1 gemeldet, und nichts wird geschrieben.

Mit einem Terminal für die Ausgabe und keinem für die Tasten (ein Cron-Job, dessen Ausgabe ein Terminal ist) sagt es `--view needs a terminal for its keys` und endet mit Exit-Code 1.

## Optionen

| Option | Funktion |
|---|---|
| `--view DATEI...` | Zeigt `DATEI` im Betrachter und sonst nichts; Q oder Esc beendet. Bei mehreren gehen N und P von einer zur anderen. `-` ist die Standardeingabe, allein. Siehe [Eine Datei im Betrachter](#eine-datei-im-betrachter). |
| `+ZEILE`, `+/TEXT` | Mit `--view`: beginnt bei dieser Zeile oder bei der ersten Zeile mit `TEXT`. |
| `-s` | Mit `--view`: mehrere Leerzeilen eines Textes erscheinen als eine. |
| `-tN` | Mit `--view`: ein Tabstopp alle `N` Spalten eines Textes, von 1 bis 16. |
| `--cwd-file DATEI` | Schreibt bei Alt+Q das aktuelle Verzeichnis in `DATEI`. Eine Shell-Funktion liest es aus und wechselt das Verzeichnis. [Beenden und Verzeichnis der Shell wechseln](quit.md) enthält die Funktion. |
| `--chooser-file DATEI` | Enter schreibt die ausgewählten Dateien in `DATEI` und beendet, damit ein anderes Programm sie liest. Siehe [Dateien für ein anderes Programm auswählen](#dateien-für-ein-anderes-programm-auswählen). |
| `--chooser-nul`, `--chooser-one`, `--chooser-dir` | Mit `--chooser-file`: NUL nach jedem Pfad; nur eine Datei; ein Ordner. |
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
