# Die Befehlszeile

```
xy [--cwd-file DATEI] [ORT]
xy --chooser-file DATEI [--chooser-nul] [--chooser-one] [--chooser-dir] [ORT]
xy [-F] [-s] [-tN] --view DATEI... [+ZEILE | +/TEXT]
BEFEHL | xy [-F] [-s] [-tN] --view - [+ZEILE | +/TEXT]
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

Unter Windows fügt `explorer-menu.ps1` aus dem Zip der Version dem
Rechtsklickmenü des Explorers **Open with Xylem** hinzu, für Ordner, Laufwerke
und Dateien: siehe [Windows](windows.md#das-explorer-menü).

## Dateien für ein anderes Programm auswählen

`xy --chooser-file DATEI` lässt ein anderes Programm Sie nach Dateien fragen:
ein Editor, ein Skript oder der „Datei öffnen“-Dialog eines grafischen
Programms. Xylem öffnet sich wie gewohnt, mit `CHOOSING` in der Kopfzeile, und
alles funktioniert wie immer: Branch, Showall, Filespec, seeK (`K`) und die unscharfe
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

**Was es nicht ist.** Es ist kein Pager, der geschrieben wurde, um `less` zu ersetzen. Es ist der Betrachter, den Xylem schon hatte, von der Shell aus erreicht, und was er einem Pager hinzufügt, ist das, was ein Pager nicht liest: eine Tabelle mit ihrem Filter, ein PDF, ein Buch, ein Bild, ein Archiv, die Bytes in Hex. Für reinen Text ist `less` in drei Dingen weiterhin das bessere Werkzeug, gemessen an einem Text von 188 MB:

- **Es zeigt, während es liest.** Xylem liest die Standardeingabe bis zum Ende, bevor der erste Bildschirm erscheint; ein Befehl, der nach und nach schreibt, zeigt also nichts, bis er endet. `less` zeigt die erste Zeile sofort.
- **Es folgt.** Das `F` von `less` und `tail -f` zeigen weiter, was hinzukommt. Xylem folgt einer wachsenden Datei auf dem Datenträger, nicht einer Pipe.
- **Es braucht weniger Speicher:** etwa 3 MiB gegenüber 16 bis 18 MiB.

Um ein Protokoll zu beobachten, während es geschrieben wird, oder als Pager jedes Befehls auf einer kleinen Maschine, bleiben Sie bei `less`. Siehe auch [Was Xylem anderen Programmen überlässt](comparison.md#was-xylem-anderen-programmen-überlässt).

- **Q oder Esc** kehrt zur Shell zurück. Der Exit-Code ist 0.
- **Kein Rahmen um den Text.** Die Zeilen beginnen in der ersten Spalte des Bildschirms, sodass eine Auswahl mit der Maus des Terminals nur den Text kopiert, ohne `│` an den Seiten. Die Kopfzeile sagt, was nach `V` der Rahmen sagt (`TEXT`, `HEX`, `RENDERED`). Eine Tabelle behält ihr Gitter und ein Bild seinen Rahmen.
- **Mehrere Dateien:** `xy --view a.txt b.txt c.txt` öffnet die erste, und die Kopfzeile sagt `[file 1 of 3]`. **N** geht zur nächsten und **P** zur vorherigen, wie zwischen den markierten Dateien nach Ctrl+V. Eine Suche, die in einer Datei nichts mehr findet, geht in den folgenden weiter (in den vorherigen, wenn rückwärts gesucht wird). Alle Namen werden geprüft, bevor sich der Bildschirm ändert, und `+120` oder `+/text` gilt für die erste Datei. Ein Name, der mit `-` beginnt, bekommt nach dem ersten ein eigenes `--view`: `xy --view a.txt --view -b`.
- **`-s`** zeigt mehrere aufeinanderfolgende Leerzeilen als eine, wie `most -s` und `less -s` es tun. Die Zeilen werden dann ohne die ausgelassenen gezählt, in den Zeilennummern und in `+120`. **`-t4`** setzt alle 4 Spalten einen Tabstopp (1 bis 16; ohne `-t` 8). Beide stehen vor `--view` oder nach dem ersten Namen und gelten für Text: Eine Tabelle, ein gerendert gezeigtes Markdown-Dokument oder ein Buch ändern sich nicht. Auch die Leerzeilen einer Datei über 16 MiB werden nicht zusammengefasst, da sie durch ein Fenster gelesen wird.
- **`-F`** schreibt einen Text, der auf den Bildschirm passt, ins Terminal und endet, ohne Betrachter und ohne Tastendruck, wie `less -F`: das, was Git von seinem Pager will, bei einem `git log -1` von einer Zeile. Ohne `-F` öffnet sich der Betrachter immer. Es gilt für eine Datei oder die Standardeingabe und für reinen Text in UTF-8 bis 1 MiB: eine Tabelle, ein PDF, ein Bild, ein Text in einer anderen Kodierung, mehrere Dateien und ein Text, der länger ist als der Bildschirm (eine Zeile bleibt für die Eingabeaufforderung, und eine Zeile, die breiter ist als der Bildschirm, zählt so viele Zeilen, wie sie einnimmt), öffnen den Betrachter wie immer. Was geschrieben wird, ging durch dasselbe wie die Zeilen des Betrachters: nur die Farben erreichen das Terminal, Fett und Unterstrichen als die zwei Farben des Betrachters, jede andere Escape-Sequenz wird entfernt, und ein Steuerzeichen erscheint als `·`. Es steht vor `--view` oder nach dem ersten Namen, wie `-s`.
- **Leertaste** ist der nächste Bildschirm, bis etwas gesucht wird; nach einer Suche geht sie zum nächsten Treffer, wie nach `V`.
- **`+120`** beginnt bei Zeile 120 und **`+/text`** bei der ersten Zeile mit diesem Text, ohne Beachtung der Groß- und Kleinschreibung; die Leertaste geht dann zum nächsten. Sie stehen vor `--view` oder nach dem Namen: `xy --view notizen.txt +/todo`. Direkt nach `--view` sind sie der Name der Datei.
- **Ctrl+Z** hält das Programm an und gibt das Terminal an die Shell zurück, wie bei jedem Pager; `fg` holt es dorthin zurück, wo es war. Nicht unter Windows. Im Dateimanager ist Ctrl+Z Oops.
- **V und Enter tun nichts.** Im Dateimanager schließen sie den Betrachter, weil sie ihn aus der Liste öffnen; hier hat ihn keine Taste geöffnet.
- **Die Tasten des Betrachters** funktionieren wie nach `V`: Bewegen und GOTO, die Suche, Hex und Text, Zeilenumbruch und Zeilennummern, die Zeichenkodierung, der Filter für Zeilen und für eine Tabelle, die Seiten eines Buchs, eines Comics oder eines PDFs, die Optionen des Lesers, der Git-Diff, die Hilfe (F1).
- **E** öffnet Ihren Editor mit der Datei und kehrt mit dem neuen Inhalt zum Betrachter zurück.
- **Eine Taste, die den Betrachter verlassen würde**, wird abgelehnt, und der Betrachter meldet `Not available with --view`: Heute ist das der Batch der Datensätze (Ctrl+B).
- **Was auf `--view` folgt, ist der Name**, wie auch immer er aussieht: `xy --view -x` zeigt die Datei `-x`.
- **Ein Name, der sich nicht anzeigen lässt**, wird gemeldet, bevor sich der Bildschirm ändert, mit Exit-Code 1: `cannot view FILE` und der Grund, oder `FILE is a directory`. `--view` verträgt sich weder mit einem Verzeichnis noch mit der Adresse einer anderen Maschine noch mit `--cwd-file`: `--view takes files and nothing else`.
- **Eine Datei, deren Lesen danach scheitert** (auf einem langsamen Mount, wo sie im Hintergrund gelesen wird und Esc abbricht), beendet das Programm mit dem Grund und Exit-Code 1.

Die Datei durchläuft dieselben Leser und dieselben getrennten Prozesse wie mit `V`, mit denselben Grenzen ([Sicherheit](security.md)). Auf diesem Weg noch nicht gelesen: eine Datei auf einem anderen Rechner oder in einem Archiv.

### Die Standardeingabe

`BEFEHL | xy --view -` zeigt, was ein Befehl schreibt, wie `less` und `most` es tun: `git log | xy --view -`, `journalctl -b | xy --view -`. Eine Datei namens `-` ist `./-`.

- **Sie wird zuerst bis zum Ende gelesen**, bevor sich der Bildschirm ändert, sodass Ctrl+C einen Befehl, der nie endet, noch anhält. Was während des Lesens hinzukommt, wird nicht verfolgt. Es tut also nicht, was `tail -f` oder das `F` von `less` tun: bei einem Befehl, der weiterschreibt (`journalctl -f`), erscheint nichts, bis er endet.
- **Was sie ist**, sagen ihre Bytes, da es keinen Namen gibt: Text, eine Tabelle, ein PDF, ein Bild, der Bericht eines Archivs. Welche Tabellen, steht in [Beispiele in einer Pipe](#beispiele-in-einer-pipe).
- **Bis zu 512 MiB** werden behalten, und die Kopfzeile sagt `(standard input, cut at 512 MiB)`, wenn es mehr war. Sie liegen in einer Datei von Xylem selbst, in seinem Cache-Ordner, nur für Sie lesbar und entfernt, wenn das Programm endet. Wird das Programm vorher abgebrochen, bleibt die Datei, bis Xylem wieder startet: dann entfernt es, was ein Lauf, den es nicht mehr gibt, hinterlassen hat (nicht unter Windows).
- **E und `y`** werden abgelehnt (`Not available for the standard input`): Es gibt keine Datei von Ihnen zu bearbeiten und keinen Pfad zu kopieren.
- **Eine Handbuchseite:** `MANPAGER="xy --view -" man ls` zeigt sie mit Fettdruck und Unterstreichung, jedes in einer Farbe (siehe [Was ein Programm für ein Terminal geschrieben hat](viewer.md#was-ein-programm-für-ein-terminal-geschrieben-hat)).
- **Ohne Pipe** (`xy --view -` allein eingegeben) sagt es das und endet mit Exit-Code 1.

Die Tasten kommen vom Terminal, während der Text aus der Pipe kommt. Unter Linux, macOS und FreeBSD ausprobiert.

### Die Ausgabe in einer Pipe oder in einer Datei

Geht die Ausgabe woandershin als in ein Terminal (`xy --view notizen.txt | head`, `man ls | xy --view - > ls.txt`, ein `PAGER` mit `xy --view -` in einem Skript), gibt es keinen Bildschirm, auf dem der Betrachter erscheinen könnte, und die Bytes gehen so durch, wie sie sind, wie bei `most`, `less` und `more`:

- **Die Dateien, eine nach der anderen**, oder die Standardeingabe werden in die Ausgabe kopiert, und der Exit-Code ist 0. Ein Leser, der früher geht (`| head`), ist kein Fehler.
- **Nichts vom Betrachter gilt:** `+120`, `-s` und `-t4` werden ignoriert, eine komprimierte Datei kommt komprimiert heraus und ein PDF als seine Bytes, und die Standardeingabe hat keine Größengrenze.
- **Alle Namen werden zuerst geprüft:** Ein falscher wird mit Exit-Code 1 gemeldet, und nichts wird geschrieben.

Mit einem Terminal für die Ausgabe und keinem für die Tasten (ein Cron-Job, dessen Ausgabe ein Terminal ist) sagt es `--view needs a terminal for its keys` und endet mit Exit-Code 1.

### Beispiele in einer Pipe

Am Ende einer Pipe, mit dem Bildschirm als Ausgabe, öffnet sich der Betrachter auf dem, was der Befehl geschrieben hat:

```bash
git log --stat | xy --view -            # der Verlauf, mit den Farben von git, wenn verlangt (--color)
git diff | xy --view -                  # die Kopfzeile zählt die Dateien und die geänderten Zeilen
journalctl -b | xy --view - +/error     # beginnt bei der ersten Zeile mit "error"; Leertaste ist die nächste
ps aux | xy --view - +/ssh
make 2>&1 | xy -s --view -              # mehrere Leerzeilen hintereinander erscheinen als eine
```

Als Pager eines anderen Programms:

```bash
PAGER="xy -F --view -" git log          # -F: eine kurze Ausgabe wird geschrieben, und xy endet
git config --global core.pager "xy -F --view -"
MANPAGER="xy --view -" man ls
```

Mitten in einer Pipe, oder mit der Ausgabe in einer Datei, kopiert es die Bytes, wie `cat`:

```bash
xy --view notizen.txt todo.txt | grep -n todo
man ls | xy --view - > ls.txt
```

Auch durch die Pipe öffnet sich eine Tabelle als Tabelle, erkannt an ihren Bytes:

```bash
curl -s https://example.org/data.csv | xy --view -
sqlite3 -csv -header app.db 'select * from users' | xy --view -
cat report.xlsx | xy --view -
```

- **SQLite, Parquet, XLSX, XLSB und ODS** werden an ihrer Signatur erkannt, oder an der Arbeitsmappe, die im ZIP genannt ist.
- **JSON Lines**, wenn jede Zeile ein Objekt zwischen `{` und `}` ist.
- **CSV und TSV**, wenn jede Zeile gleich viele Kommas, Semikolons oder Tabulatoren hat und die erste Zeile Namen und keine Zahl enthält. So bleibt `du`, das eine Größe, einen Tabulator und einen Pfad schreibt, ein Text, ebenso ein Text mit einer Leerzeile, mit Terminalfarben oder mit einem Komma vor einem Leerzeichen.
- **Nicht erkannt:** XLS und DBF, und ein CSV ohne Namenszeile. Geben Sie diese mit dem Namen der Datei an (`xy --view data.xls`).

Angesehen werden nur die ersten 200 Zeilen, innerhalb der ersten 64 KiB.

## Optionen

| Option | Funktion |
|---|---|
| `--view DATEI...` | Zeigt `DATEI` im Betrachter und sonst nichts; Q oder Esc beendet. Bei mehreren gehen N und P von einer zur anderen. `-` ist die Standardeingabe, allein. Siehe [Eine Datei im Betrachter](#eine-datei-im-betrachter). |
| `+ZEILE`, `+/TEXT` | Mit `--view`: beginnt bei dieser Zeile oder bei der ersten Zeile mit `TEXT`. |
| `-F` | Mit `--view`: ein Text, der auf den Bildschirm passt, wird ins Terminal geschrieben, und `xy` endet, ohne Betrachter. |
| `-s` | Mit `--view`: mehrere Leerzeilen eines Textes erscheinen als eine. |
| `-tN` | Mit `--view`: ein Tabstopp alle `N` Spalten eines Textes, von 1 bis 16. Im Betrachter ändern ihn `2`, `4` und `8`, und `0` stellt ihn wieder her. |
| `--cwd-file DATEI` | Schreibt bei Alt+Q das aktuelle Verzeichnis in `DATEI`. Eine Shell-Funktion liest es aus und wechselt das Verzeichnis. [Beenden und Verzeichnis der Shell wechseln](quit.md) enthält die Funktion. |
| `--chooser-file DATEI` | Enter schreibt die ausgewählten Dateien in `DATEI` und beendet, damit ein anderes Programm sie liest. Siehe [Dateien für ein anderes Programm auswählen](#dateien-für-ein-anderes-programm-auswählen). |
| `--chooser-nul`, `--chooser-one`, `--chooser-dir` | Mit `--chooser-file`: NUL nach jedem Pfad; nur eine Datei; ein Ordner. |
| `--default-config` | Gibt eine kommentierte Konfigurationsdatei mit allen Optionen und Standardwerten aus. |
| `--man` | Zeigt die Handbuchseite an, in der Sprache der Hilfe. Bei umgeleiteter Ausgabe wird deren roff-Quelltext ausgegeben. Siehe [Die Handbuchseite](#die-handbuchseite). |
| `--graphics` | Gibt aus, was das Terminal auf die Frage nach seiner Grafik antwortet und wie Bilder darin gezeichnet werden: um ein Terminal zu melden, in dem sie falsch erscheinen. Siehe [Bilder](viewer.md#bilder). |
| `-h`, `--help` | Zeigt die Optionen und den Pfad der Konfigurationsdatei an. |
| `-V`, `--version` | Zeigt die Version an. |

## Die Handbuchseite

`xy --man` zeigt die Handbuchseite, die dieses Handbuch auf einer Seite ist.

- **Die Sprache** ist die der Hilfe: die Option `help_language` der [Konfigurationsdatei](configuration.md#die-konfigurationsdatei), `"auto"` (aus `LC_ALL`, `LC_MESSAGES` und `LANG`) oder ein Code wie `"en"` oder `"de"`. Was eine Sprache noch nicht hat, kommt auf Englisch.
- **In einem Terminal** geht sie durch `man -l -`. Wo das scheitert, durch `groff -man -Tutf8` und das Programm aus `PAGER`, oder `less -R` ohne `PAGER`.
- **Bei umgeleiteter Ausgabe**, oder ohne `man` und ohne `groff` (Windows), wird der Quelltext der Seite ausgegeben, in roff.

Die `.deb`- und `.rpm`-Pakete installieren die Seite, sodass `man xy` sie zeigt. Aus einer Binärdatei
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
| `PAGER` | Der Pager von `xy --man`, wo `man` die Seite nicht zeigen kann. |
| `LC_ALL`, `LC_MESSAGES`, `LANG` | Die Sprache der Hilfe und von `xy --man`, mit `help_language = "auto"`. |
| `XY_DOCKER` | Das Programm für `docker://`-Adressen. `XY_DOCKER=podman` verwendet Podman. |

Innerhalb des integrierten Terminals setzt Xylem `XY_TERMINAL=1` sowie in bash,
zsh und fish `XY_TAGGED` mit den markierten Dateien. Siehe
[das integrierte Terminal](terminal.md).

Siehe auch: [Konfiguration](configuration.md).
