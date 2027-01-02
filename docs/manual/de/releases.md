# Versionshinweise

Die neueste Version steht oben. Jeder Abschnitt listet auf, was neu ist, was
sich für bisherige Nutzer geändert hat und welche Tasten umbelegt wurden. Die
vollständigen Versionshinweise finden sich unter
`https://github.com/andrelnfernandes/xylem/releases`.

## Nächste Version

**Neu.**

- Bilder in mehr Terminals. Außer über das Kitty-Protokoll (Kitty, Ghostty)
  werden Bilder, PDF-Seiten, Comics und Bücher in Seiten mit den Pixeln des
  Bildschirms in jedem Terminal gezeichnet, das sagt, es habe das
  Bildprotokoll von iTerm2 (iTerm2, WezTerm, mintty) oder Sixel (Windows
  Terminal ab 1.22, foot, xterm mit `-ti vt340`). Xylem fragt das Terminal
  und richtet sich nach der Antwort, nicht nach dem Namen.
  [Bilder](viewer.md#bilder)
- `pictures` in der Konfigurationsdatei nimmt auch `"kitty"`, `"iterm2"` und
  `"sixel"`, für ein Terminal, das eines davon hat und es nicht sagt.
- `blocks = "sextants"` oder `"octants"` zeichnet ein Bild in feineren
  Zeichen, wo das Terminal keine Grafik hat.
- **Alt+P** spielt ein Video mit `mpv --vo=sixel` in einem Terminal mit Sixel.
- `xy --graphics` gibt aus, was das Terminal zu seiner Grafik antwortet.

**Geändert.**

- Ein Bild in Halbblöcken nimmt das Mittel des Lichts seiner Pixel, nicht
  ihrer Stufen: eine dünne Linie behält ihr Gewicht, wenn das Bild
  verkleinert wird.
- Xylem fragt beim Start jedes Terminal, was es zeichnet (bisher nur Kitty
  und Ghostty), und wartet höchstens eine Sekunde auf die Antwort.
  `pictures = "blocks"` fragt nichts.

## 0.12.0

**Neu.**

- **K** (seeK) tritt an die Stelle von `W` und `P`: ein Feld für Wörter, die
  im Namen oder im Text der Dateien gefunden werden, eine SQL-Bedingung, mit
  dem Text als Spalte `content` (`content LIKE '%invoice%'`), oder eine ganze
  Abfrage. Die Ergebnisse erscheinen beim Tippen, und Enter macht sie zur
  Dateiliste. Es sucht im Ordner und seinen Unterordnern, und Tab ändert das
  (dieser Ordner, die Liste, die markierten Dateien mit Ctrl+K oder die ganze
  Platte, von ihrer Spitze an gelesen, ohne sie einzulesen). Es liest den Text
  von selbst und fragt nur über 2 GiB, über SSH und auf der ganzen Platte, und
  wenn es nichts findet, sagt es warum: den Teil der Bedingung, den keine Datei erfüllt, die
  vorhandenen Endungen, die nicht gelesenen Dateien, die versteckten Dateien
  und die Filespec. [seeK](sql.md)
- Ein Katalog der Platte (F in den Indizes, Alt+N in seeK): Name, Größe,
  Daten, Modus und Eigentümer jeder Datei, im Cache behalten. seeK auf der ganzen Platte
  prüft zuerst die Dateien des Katalogs, mit Ergebnissen in Sekunden, und
  durchläuft dann die Platte, um die Antwort auf den neuesten Stand zu
  bringen. [Ein Katalog der Platte](sql.md#ein-katalog-der-platte)
- Alt+N ist in das seeK-Feld gewandert, wo es die Indizes öffnet: eine Zeile
  für jeden Wortindex und jeden Katalog, mit seiner Größe oder seinen Dateien
  und seinem Datum. W indiziert den Ordner, in dem das Feld begonnen hat, F
  katalogisiert seine Platte, F2 wählt einen anderen Ordner, Enter
  aktualisiert eine Zeile und Del löscht sie nach Rückfrage. Die Fußzeile
  nennt, worauf W und F wirken. Der Wortindex durchläuft den Zweig auf der
  Platte, eingelesen oder nicht. Im Baum und im Dateifenster sagt Alt+N,
  wohin es gewandert ist. [Ein Index](sql.md#ein-index)
- Eine ganze Abfrage (`SELECT` in seeK) läuft auf dem Ort, den Tab gewählt
  hat: außer der Liste und ihren markierten Dateien auch dieser Ordner,
  Ordner und Unterordner und die ganze Platte, von der Platte gelesen, wenn
  Enter sie ausführt, ohne sie einzulesen.
  `SELECT ext, count(*) FROM files GROUP BY ext` auf einer Platte mit
  1,8 Millionen Dateien dauerte etwa eine halbe Minute.
  [Eine ganze Abfrage](sql.md#eine-ganze-abfrage-select)
- ↑ in seeK öffnet auf dem ersten Ergebnis die Suchen von vorher als Liste,
  wie in den Feldern von Copy, Move und Log. [Tasten im Feld](sql.md#tasten-im-feld)
- Das Tippen in seeK wartet nicht mehr auf einen Index einer ganzen Platte:
  Der Index wird im Hintergrund abgefragt, und nur für die Dateien unter dem
  durchsuchten Zweig. [Ein Index](sql.md#ein-index)
- Das seeK-Feld gibt jeder Sache eine eigene Zeile: **Where** zeigt die fünf
  Orte nebeneinander, mit F2 für einen anderen Ordner; **Text** sagt, wer für
  den Text antwortet (● der Index für jede Datei, ◐ für einige, mit dem Ort,
  an dem die meisten anderen liegen, ○ kein Index, mit Alt+W, um einen zu
  erstellen); die getippte Zeile beginnt mit der Art, wie sie gelesen wird
  (`Words ▸`, `SQL ▸`, `SELECT ▸`), mit der Lesart in einfachen Worten
  darunter, und die Tasten bleiben dieselben. [Das Feld](sql.md#das-feld)
- **Ctrl+F** in seeK öffnet ein Formular (Wörter, Name, Text, Typ, Größe,
  Datum und jede Bedingung), das die Bedingung des Feldes beim Ausfüllen
  schreibt und aus dem Getippten zu seinen Eingabefeldern zurückfindet.
  [Das Formular](sql.md#das-formular-ctrlf)
- Was seeK gefunden hat, sagt das Dateifenster: Der Titel beginnt mit
  `seeK:`, dem Getippten und dem Ort der Suche, eine Spalte gibt den Ordner
  jeder Datei an, **Esc** kehrt zum Ordner zurück, und **K** öffnet dieselbe
  Suche, wie ausgewählt. [Das Feld](sql.md#das-feld)
- **P** spielt eine Audiodatei oder ein Video innerhalb des Xylem-Rahmens
  ab, mit mpv oder dem Player, den `[players]` für die Datei nennt, ausgeführt
  ohne Shell: ein Lied mit `--no-video`, ein Video in farbigen Halbblöcken
  (`--vo=tct`). **Alt+P** spielt ein Video mit dem ganzen Terminal ab, in
  Bildern, wo das Terminal sie mit dem Kitty-Protokoll zeichnet. Im Betrachter
  öffnet sich eine Audiodatei oder ein Video als Seite der Tags, der Länge,
  der Bildgröße und der Größe, wo `P` sie abspielt.
  **Ctrl+P** spielt die markierten Lieder und Videos nacheinander ab.
  [Audio und Video abspielen](files.md#audio-und-video-abspielen)
- Bedingungen und Abfragen haben die Spalten `created`, `owner` und
  `group_name`, die nur bei der Platte erfragt werden, wenn sie verwendet
  werden. Unter Windows kommen der Eigentümer und die Gruppe aus dem
  Sicherheitsdeskriptor der Datei, in seeK, in einer Abfrage und im
  Anzeigemodus für Eigentümer (Alt+F).
  [Eine SQL-Bedingung](sql.md#eine-sql-bedingung)
- Bedingungen und Abfragen lesen, was Dateien über sich sagen: `title`,
  `author` und `pages` von PDF, Office, EPUB, MOBI, FB2 und Comics; `width`
  und `height` von Bildern und Videos; `camera` und `taken` aus dem EXIF
  von Fotos; `artist`, `album`, `year` und `duration` von MP3, FLAC, Ogg und
  M4A. Nur Dateien der passenden Art werden geöffnet, und nur wenn die
  Bedingung es braucht. [Was Dateien über sich sagen](sql.md#was-dateien-über-sich-sagen)
- seeK nimmt eine ganze Abfrage an, die SQLite über die Liste ausführt:
  `SELECT ext, sum(size) FROM files GROUP BY ext`. Das Ergebnis öffnet sich
  als Tabelle, in der `s` nach der Spalte des Cursors sortiert, Ctrl+T die
  Dateien des Ergebnisses im Baum markiert und Ctrl+S die Abfrage unter einem
  Titel aufbewahrt. Eine Abfrage kennt den obersten Ordner (`top`), den Typ,
  den Besitzer und die Gruppe jeder Datei, sieht mit `contains()`, `words()`,
  `lines()` und `sha256()` in die Dateien (auch in einem Archiv und über SSH,
  wo sie vorher fragt) und verknüpft die Liste mit einer Tabelle, die in
  einer Datei liegt: `file('owners.csv')`. Alt+V, `Q` listet 14 fertige
  Abfragen und bis zu 20 eigene.
  [Eine ganze Abfrage](sql.md#eine-ganze-abfrage-select)
- Eine Bedingung von seeK, des Tabellenfilters und des Batch nimmt einen
  regulären Ausdruck an: `name REGEXP '^log-[0-9]{4}'`. Ebenso die Suche des
  Betrachters, wo F4 an der Eingabe zwischen Text, Regex und Hex wechselt.
  [SQL](sql.md#eine-sql-bedingung), [Suchen](viewer.md#suchen)
- `xy --view DATEI` zeigt eine Datei im Betrachter und kehrt zur Shell
  zurück, wie ein Pager: ohne Rahmen, sodass die Maus des Terminals den Text
  auswählt; aus der Standardeingabe (`cmd | xy --view -`); ab einer Zeile
  oder einem Text (`+120`, `+/error`); mehrere Dateien mit `N` und `P`; `-s`
  und `-tN`; die Farben von `git log --color` und der Fettdruck einer
  `man`-Seite; Ctrl+Z. Geht die Ausgabe in eine Pipe oder in eine Datei,
  kopiert es die Bytes, wie `cat`.
  Eine Tabelle, die durch die Pipe kommt (CSV, TSV, JSON Lines, SQLite,
  Parquet, XLSX, ODS), öffnet sich als Tabelle.
  `-F` schreibt einen Text, der auf den Bildschirm passt, und endet, wie
  `less -F`. In einem Text setzen `2`, `4` und `8` den Tabstopp und `0` stellt
  ihn wieder her, auch mit V.
  [Eine Datei im Betrachter](cli.md#eine-datei-im-betrachter)
- Im Baum pfropft Alt+G einen Zweig in einen anderen Ordner: auf demselben
  Datenträger ein Rename; auf einen anderen Datenträger wird der Zweig
  kopiert, jede Datei geprüft und erst dann das Original gelöscht.
  [Graft](tree.md#graft)
- Copy und Move sagen, wie schnell sie sind und wie lange es noch dauert
  (`12.0 MiB/s  1:25 left`).
  [Wie lange es noch dauert](copy-move.md#wie-lange-es-noch-dauert)
- In Kitty und Ghostty öffnet sich ein EPUB in Seiten, gesetzt wie ein
  gedrucktes Buch: in den Schriften und Stylesheets des Buches, im Blocksatz,
  mit seinen Abbildungen, Tabellen und Listen, auf einem breiten Bildschirm
  zwei Seiten nebeneinander. `T` wechselt zum Text und zurück, und `Y`
  wechselt die Schrift des Textes (`book_fonts`). Buchstaben, die weder
  die Schriften des Buches noch Noto Serif haben (Devanagari, Arabisch,
  Chinesisch, Japanisch...), bekommen eine Schrift des Systems, gesucht mit
  `fc-match`.
  [Ein Buch in Seiten](viewer.md#ein-buch-in-seiten)
- Mobipocket-Bücher (`.mobi`, `.azw`, `.prc`) öffnen sich als Buch, im Text
  und in Seiten. [Mobipocket](viewer.md#mobipocket)
- In einer gerenderten Markdown-Datei folgt V Links zu einer Überschrift
  der Datei (`#install`) und zu einer anderen Markdown-Datei daneben
  (`setup.md#install`): Tab und Shift+Tab wählen einen, Enter oder ein
  Klick folgt ihm, und Rücktaste oder ein Klick auf `Backspace` in der
  Fußzeile geht zurück. Ein Link mit Schema, mit absolutem Pfad oder mit
  einem Pfad aus dem Ordner der zuerst geöffneten Datei hinaus wird nie
  verfolgt. [Gerendertes Markdown](viewer.md#gerendertes-markdown)
- `H` auf einer Datei prüft sie gegen einen Hash, der eingefügt oder in einer
  Prüfsummendatei daneben gefunden wird (SHA-256, SHA-512, SHA-384, SHA-224,
  SHA-1); ohne beides zeigt es den SHA-256 und kopiert ihn.
  [Einen Hash prüfen](files.md#einen-hash-prüfen)
- Alt+Y kopiert den Pfad in anderen Formen: den Namen, den Ordner, ab dem
  aktuellen Ordner, in Anführungszeichen für eine Shell, als
  `file://`-Adresse. [Die Zwischenablage](files.md#die-zwischenablage)
- In Hex schaltet `I` einen Dateninspektor ein: was die Bytes an einem Cursor
  als Ganzzahlen, Gleitkommazahlen und Datumswerte sind, in beiden
  Byte-Reihenfolgen. In einer Binärdatei zeigt `H` nach dem Dump die
  Textfolgen zwischen ihren Bytes mit ihren Offsets, wie `strings`.
  [Der Dateninspektor](viewer.md#der-dateninspektor),
  [Der Text in einer Binärdatei](viewer.md#der-text-in-einer-binärdatei)
- `g` im Betrachter nimmt neben einer Zeile oder einem Offset auch einen
  Anteil der Datei: `40%` geht 40 % weit hinein, in einem Text, einem Baum,
  in Hex, im Dump und in den Textfolgen, wie schon in einem Buch.
  [Der Betrachter](viewer.md)
- Info (Alt+I) zählt die Zeilen, Wörter und Zeichen einer Textdatei und
  listet die erweiterten Attribute einer Datei, und eine `.torrent`-Datei
  öffnet sich als Bericht darüber, was sie herunterladen würde.
  [Informationen](info.md), [Torrents](viewer.md#torrents)
- **Berechtigungen** (`A`) nimmt neben den oktalen die symbolischen Modi von
  `chmod` an (`u+x,go-w`, `a+rX`), auch auf einem entfernten Rechner.
  [Berechtigungen](attributes.md#berechtigungen-a)
- Tab im Rename einer Datei oder eines Verzeichnisses ändert die
  Groß-/Kleinschreibung des Namens: klein, GROSS, Große Anfangsbuchstaben;
  im Teil, in dem der Cursor steht: im Namen oder nach dem Punkt in der
  Erweiterung. [Rename](rename.md)
- `xy --chooser-file DATEI` lässt ein anderes Programm Sie nach Dateien
  fragen: ein Editor, ein Skript oder der „Datei öffnen“-Dialog grafischer
  Programme, über xdg-desktop-portal-termfilechooser und das Skript, das die
  Pakete dafür installieren, `xylem-wrapper.sh`. Enter schreibt die
  markierten Dateien oder die unter dem Cursor, einen Pfad pro Zeile;
  `--chooser-nul`, `--chooser-one` und `--chooser-dir` geben NUL nach jedem
  Pfad, eine einzige Datei, einen Ordner.
  [Dateien für ein anderes Programm auswählen](cli.md#dateien-für-ein-anderes-programm-auswählen),
  [Dateien für einen Editor, ein Skript oder einen Dialog auswählen](howto-chooser.md)
- `xy DATEI` öffnet den Ordner der Datei mit dem Cursor auf ihr, und der
  Menüeintrag bietet Xylem im „Öffnen mit“ eines Dateimanagers für einen
  Ordner an. [Was geöffnet wird](cli.md#was-geöffnet-wird)
- Unter Windows fügt `explorer-menu.ps1` aus dem Zip dem Rechtsklickmenü
  des Explorers **Open with Xylem** hinzu, für Ordner, Laufwerke und Dateien.
  [Das Explorer-Menü](windows.md#das-explorer-menü)
- Drei Themes: `tropical` (viele warme Farben auf dunklem Petrol), `forest`
  (Grüntöne) und `ocean` (Blautöne von Nachtblau bis Azur, keiner davon das
  Blau von XTree). [Konfiguration](configuration.md)
- Unter Windows zeigt das Halten von Ctrl oder Alt das CTRL- bzw. ALT-Menü,
  im Windows Terminal und in der klassischen Konsole, wie in kitty und
  Ghostty. [Die Menüs](menus.md)
- Archiv erstellen (F5) auf eine vorhandene Datei fragt, ob sie ergänzt oder
  ersetzt werden soll. Add schreibt ein neues Archiv mit den neuen Dateien und
  den alten Einträgen, unverändert kopiert, ohne sie zu entpacken; die alte
  Datei bleibt, bis das neue Archiv geprüft ist.
  [Zu einem Archiv hinzufügen](archives.md#zu-einem-archiv-hinzufügen)
- F4 in Archiv erstellen (F5) verschiebt die Dateien ins Archiv: Sobald es
  zurückgelesen und geprüft ist, werden die Originale gelöscht (mit der Option
  in den Papierkorb), außer denen, die sich seit dem Lesen geändert haben.
  [Dateien in ein Archiv verschieben](archives.md#dateien-in-ein-archiv-verschieben-f4)
- Alt+F5 öffnet eine Datei, deren Name kein Archiv angibt, anhand ihrer
  ersten Bytes: Eine `.xlsx`, `.docx`, `.odt`, `.epub`, `.cbz` oder `.whl`
  ist ein ZIP, und ein umbenanntes 7z oder unkomprimiertes TAR öffnet sich
  auch. Enter zeigt eine Tabellenkalkulation weiterhin als Tabelle.
  [Ein Archiv öffnen](archives.md#ein-archiv-öffnen-altf5)
- In einem Archiv (Alt+F5) entpacken `E`, `Ctrl+E` und `Alt+E` die Datei,
  die markierten Dateien und die markierten Dateien mit ihren Pfaden, wie in
  XTreeGold und ZTreeWin. [Archive](archives.md)

**Sicherer.**

- Bilder, Zertifikate, ausführbare Dateien und jede Tabelle
  (Tabellenkalkulationen, SQLite, Parquet) liest ein eigener Prozess, wie
  es bei PDFs schon war; unter Linux sperrt er sich mit Landlock und seccomp
  ein, bevor er die Datei liest. Autoview zeigt SQLite, Parquet, `.ods` und
  `.xls` nur dort, wo dieser Prozess eingesperrt ist.
  [Sicherheit](security.md)
- Eine im Betrachter geöffnete SQLite-Datenbank wird nur gelesen: kein
  `ATTACH`, kein Schreiben, keine Erweiterung. Die Version wird mit
  Überlaufprüfungen gebaut, und die Leser werden zweimal pro Woche gefuzzt.

**Geändert.**

- `W` (Where), `Ctrl+W`, `P` (Phrase) und `Ctrl+P` gibt es nicht mehr: seeK (`K`,
  `Ctrl+K`) tut, was sie taten. Eine Konfiguration, die `where` oder
  `search_box` belegt, bekommt seeK. [seeK](sql.md)
- seeK liest UTF-16-Textdateien, wie sie der Editor speichert, statt sie als
  binär auszulassen, und der Wortindex (Alt+N) bekommt ihre Wörter: Ein
  früher erstellter Index wird beim nächsten Alt+N neu erstellt. Die
  Eingabezeile von Ctrl+S sagt, dass es den Rest entmarkiert.
  [Ctrl+S oder seeK?](search.md)
- Auf einem rclone-Mount oder einer SMB-Freigabe halten F3, der Sprung zu
  einem Pfad, `V`, Autoview und Prune die Tasten nicht mehr an, während das
  Netz antwortet. [Was dort anders ist](cloud.md#was-dort-anders-ist)
- Enter auf einem noch nicht eingelesenen Verzeichnis des Baums liest es ein
  und geht zu seinen Dateien; bisher ging es zu einem Fenster, das
  `Not logged` anzeigte. [Navigation](tree.md#navigation)
- Ein Norton Guide öffnet sich Eintrag für Eintrag, in seinen Farben, statt
  als ein langes Dokument. [Norton Guides](viewer.md#norton-guides)
- In einer Binärdatei braucht `H` einen Druck mehr, um zu der Ansicht
  zurückzukehren, in der die Datei geöffnet wurde, da die Textfolgen nach dem
  Dump kommen.
- `E` auf einer Binärdatei öffnet einen Hex-Editor erst, nachdem Sie ihn
  eingeschaltet haben: `edit_binary` ist jetzt von Haus aus `false`, da ein
  Hex-Editor die Bytes ohne Weg zurück überschreibt. Taste `I` auf Seite 1
  von F12 bringt es zurück, und eine schon gespeicherte Konfiguration behält,
  was sie hatte. [Bearbeiten](execute.md)
- Die Option `pdf_sandbox` heißt jetzt `sandbox`, da sie alle diese Prozesse
  einsperrt; der alte Name wird weiterhin gelesen.
  [Konfiguration](configuration.md)
- Der Menüeintrag (`xylem.desktop`) meldet sich für Ordner an, daher kann
  ein Desktop Xylem zum Öffnen eines Ordners anbieten oder zum Standard
  machen; `xdg-mime default` stellt ein anderes Programm zurück.
- Treespec (`\` oder `/`) öffnet leer, damit Ihre Eingabe nicht an einen Pfad
  angehängt wird, den Sie nicht verlangt haben: Sie gilt ab dem aktuellen
  Verzeichnis, F2 setzt den aktuellen Pfad in die Zeile und ↑ die früheren.
  Backspace bei leerer Zeile oder direkt nach einem `/` geht einen Ordner nach
  oben. [Treespec](treespec.md)
- Auch der Filespec (`F`) öffnet leer, sodass `*.txt` nicht mehr `**.txt`
  ergibt; F2 holt den aktuellen. [Filespec](filespec.md)
- Eingabezeilen, die im Weg waren: New date bietet Datum und Uhrzeit der Uhr
  an, die eine Eingabe ersetzt und Backspace löscht; Rename setzt den Cursor
  vor die Erweiterung; Trash in der Löschfrage verschiebt sofort in den
  Papierkorb; Tab vervollständigt den Ordner in Copy, Move und Log, und F2
  öffnet den Baum beim getippten Ordner; Archiv erstellen (F5) öffnet leer,
  mit F2 für den angebotenen Namen; V auf einem Link zu einem Ordner geht zum
  Ordner.
- Archiv erstellen (F5) liest das neue Archiv zurück, bevor es ihm seinen
  Namen gibt, und behält es nur, wenn jeder Eintrag den Namen, die Größe, den
  SHA-256 und das Linkziel hat, die hineingingen. Eine Datei, die wuchs,
  während sie in ein TAR ging, machte das Archiv unlesbar; jetzt kommt genau
  die Größe aus ihrem Header hinein, und die Meldung nennt die Dateien, die
  sich während des Lesens geändert haben. Ein FIFO in einem ZIP wartet nicht
  mehr ewig. [Ein Archiv erstellen](archives.md#ein-archiv-erstellen-f5--ctrlf5)
- Unter Windows zeigten das eingebaute Terminal (Alt+X) und ein Editor im
  Rahmen von Xylem nichts an: ConPTY fragt vor dem Schreiben nach der
  Cursorposition und bekommt jetzt eine Antwort. Oops stellt unter Windows
  aus dem Papierkorb wieder her (die Datei wurde nicht gefunden, wenn der
  Explorer Erweiterungen ausblendet, wie standardmäßig).
- Ein Name mit Emoji oder mit chinesischen, japanischen oder koreanischen
  Zeichen schob Größe, Datum und Attribute seiner Zeile eine Spalte nach
  rechts. In einer Tabelle (CSV, Tabellenkalkulationen, SQLite, das Ergebnis
  einer Abfrage) und in der Liste von seeK schob ein solcher Name die Striche
  zwischen den Spalten nach rechts.
- In der klassischen Windows-Konsole, deren Schrift keine Achtelblöcke hat,
  gehen die Balken in Hälften, statt ein Kästchen zu zeigen. In einer
  Batch-Datei (`.bat`) wird ein `%` aus einem Dateinamen als `%%`
  geschrieben, damit `cmd` es nicht expandiert.
- Unter Windows warnt die Papierkorb-Frage, wenn ein Pfad 260 oder mehr
  Zeichen hat: Der Papierkorb behält ein solches Element, kann es aber nicht
  zurücklegen, und der Explorer sagt es nicht. [Löschen](delete.md)
- Ein Ordner, der über einen Pfad mit 260 oder mehr Zeichen geöffnet wurde,
  zeigte `\\?\` davor.
- Unter Windows änderte `A` die Attribute einer Datei nicht, deren Pfad 260
  Zeichen oder mehr hat, und eine solche Datei ließ sich nicht löschen, wenn
  sie schreibgeschützt war.
- Ist `sort` in der Konfiguration gesetzt, startet Xylem mit dem Cursor auf
  der ersten Datei dieser Reihenfolge.
- Ein EPUB mit mehr als 10.000 Dateien öffnet sich; die Grenze liegt jetzt
  bei 100.000, und darüber sagt es der Betrachter.
- Ein Start entfernt aus dem Cache die temporären Ordner von Läufen, die
  endeten, ohne ihren zu entfernen (nicht unter Windows).
- Esc hielt ein Einlesen (`*` im Baum) nicht an, obwohl die Fußzeile
  `Esc cancel` sagt, und was in einem Feld getippt wurde, erschien erst am
  Ende der Arbeit. Jedes Unix-Terminal hatte das.

Dank an zoomosis, der den Pager und fünf dieser Änderungen angeregt, dessen
Hänger unter macOS gefunden und behoben, den PDF-Leser unter FreeBSD zum
Bauen gebracht und die Anteile (`40%`) von `g` im Betrachter geschrieben hat.

## 0.11.0

**Neu.**

- `V` auf einem PNG-, JPEG-, GIF-, WebP- oder BMP-Bild zeigt das Bild. In
  Kitty und Ghostty zeichnet das Terminal es selbst mit allen Pixeln
  (komprimiert für Kitty, und für Ghostty ab 1.4.0); anderswo in Halbblöcken.
  `+` und `-` vergrößern und verkleinern, die Pfeile bewegen sich über das
  Bild, und Ziehen mit der Maus zeigt diesen Teil allein. Der Autoview zeigt
  auch Bilder (bis 8 Millionen Pixel und 16 MiB), und die Leertaste geht
  durch die markierten Bilder. **Pictures in the viewer** (F12, `pictures`)
  auf `blocks` fragt das Terminal nie und nimmt immer Halbblöcke.
  [Der Viewer](viewer.md#bilder)
- E-Books zeigen ihre Bilder, in Kitty und Ghostty: die kleinen eines EPUB
  oder FictionBook in ihren Zeilen, eine Formel in der Farbe des Textes, die
  anderen als Abbildungen zwischen den Absätzen. `A` öffnet das Bild der
  Seite, und `]` `[` gehen durch die Bilder des Buchs. **Pictures inside the
  lines and between the paragraphs** (F12, `reader_pictures`) schaltet sie
  ab. [Die Bilder eines Buchs](viewer.md#die-bilder-eines-buchs)
- Comics (`.cbz`, `.cb7`, `.cbt`, solid oder nicht, und `.cbr` über ein
  Programm, das Sie angeben, etwa 7-Zip) werden gelesen, wie man einen Comic
  liest: eine Seite nach der anderen oder zwei nebeneinander wie das
  aufgeschlagene Heft, `W` in Bildschirmbreite, `]` `[` Panel für Panel (an
  den Zwischenräumen erkannt), ein mit der Maus gewählter Teil, ein Raster aus
  2, 4, 6 oder 8 Teilen für Seiten ohne erkannte Panels, und die Leertaste
  folgt den Panels, sobald Sie sie lesen. `M` liest einen Manga von rechts
  nach links, wie es seine `ComicInfo.xml` sagen kann; `R` merkt sich die
  Seite, `I` zeigt den Bericht, und der Autoview zeigt das Cover.
  [Comics](viewer.md#comics)
- PDFs werden im Viewer gelesen, in Rust (hayro), ohne C-Bibliothek: die
  Seiten wie die eines Comics, gedreht (`>` `<`), ohne ihre Ränder (`X`), bei
  Nacht (`N`), zwei nebeneinander, wie das PDF es verlangt; das
  Inhaltsverzeichnis (Tab, `]` `[`), die Bezeichnungen der Seiten in `g`,
  Links zu seinen Seiten mit einem Klick verfolgt und nie zu einer Adresse;
  `/` in seinem ganzen Text, der Treffer auf der Seite markiert, und `T` der
  Text allein; Passwörter; `R`; ein Bericht (`I`) mit dem, was das PDF tun
  könnte und Xylem nie tut (JavaScript, Programme, Dateien darin, Formulare);
  die erste Seite im Autoview. Ohne die Grafik des Terminals öffnet sich ein
  PDF in seinem Text. [PDF](viewer.md#pdf)
- Das PDF liest ein eigener Prozess, mit 2 GiB Speicher und 10 Sekunden pro
  Seite, und unter Linux sperrt er sich ein, bevor er ein Byte der Datei
  liest: Landlock nimmt ihm jedes Recht auf Dateien, und seccomp lässt nur die
  Aufrufe durch, die der Leser macht. `pdf_sandbox = false` in der
  Konfigurationsdatei schaltet das ab.
  [PDF](viewer.md#was-gelesen-wird-und-die-grenzen)
- Im Baum einer JSON-, YAML- oder TOML-Datei kopiert `c` den Wert des Knotens
  unter dem Cursor (ein Objekt oder eine Liste als JSON), wie `k` seinen Pfad
  kopiert, und einen langen Text ganz. Die Suche findet eine Zeile so, wie der
  Bildschirm sie zeigt, etwa `voted: false`.
  [JSON, YAML und TOML](viewer.md#json-yaml-und-toml)

- Unter Arch Linux hat das AUR `xylem-bin`, die statische Binärdatei des
  Releases, gepflegt von Amir Husayn Panahifar seit 0.8.0: `yay -S xylem-bin`.
  Danke an ihn. [Installation](start.md)

**Geändert.**

- `H` im Viewer geht von jeder anderen Ansicht zu Hex; in Hex weiter zum
  Dump, und im Dump zurück zur Ansicht, in der die Datei geöffnet wurde. Die
  Menüzeile nennt die anderen Ansichten der Datei, jede mit ihrer Taste.
  [Der Viewer](viewer.md)
- Die Leertaste auf einem Bild öffnet nicht mehr die Suche: ein Bild hat
  nichts zu durchsuchen. Unter den markierten Dateien (Ctrl+V) gehen
  Leertaste und `+` zur nächsten Datei und `-` zur vorigen.

## 0.10.0

**Neu.**

- `E` bearbeitet eine Datei auf einem entfernten Rechner (SSH oder
  `docker://`): Xylem lädt eine Kopie herunter, öffnet Ihren Editor und
  überschreibt nach dessen Schließen die Datei auf dem Server selbst
  (Eigentümer, Modus, SELinux-Label und harte Links bleiben erhalten), dann
  liest es sie zur Prüfung zurück. Dateien bis 1 MiB. Hat sich die Datei auf
  dem Server inzwischen geändert, fragt es vor dem Überschreiben; schlägt das
  Senden fehl, bleibt die Kopie erhalten, und `E` bietet an, sie erneut zu
  senden. `O` auf einem entfernten Rechner sagt jetzt, dass es eine Kopie
  geöffnet hat und Änderungen hier bleiben.
  [Entfernte Rechner](remote.md#eine-datei-auf-dem-entfernten-rechner-bearbeiten),
  [Anleitung](howto-ssh-edit.md)
- `X` in einem entfernten Fenster (ssh oder `docker://`) führt die Zeile auf
  diesem Rechner aus, im Ordner des Fensters, mit `%f`, `%t` und `%d` als
  Pfaden des Rechners. Danach lesen die Fenster auf diesem Rechner ihre Ordner
  neu ein.
  [Entfernte Rechner](remote.md#einen-befehl-auf-dem-entfernten-rechner-ausführen)
- `J` vergleicht den Inhalt zweier Dateien nebeneinander, mit dem
  Geänderten innerhalb jeder Zeile hervorgehoben: die beiden markierten
  Dateien, die Datei und die gleichnamige im anderen Fenster oder die, die Sie
  eingeben (F2 öffnet eine Auswahl). `}` und `{` springen von einem
  Unterschied zum nächsten, und `S`, `Tab`, `O`, `W` und die Suchtasten
  funktionieren wie im Betrachter. Binärdateien werden Byte für Byte
  verglichen. Alles ist begrenzt: die Größe, die der Betrachter liest,
  3 Sekunden für den Diff, 1.000.000 Zeilen je Seite. [JFC](jfc.md)
- Linux-Pakete (`.deb`, `.rpm` und Arch-`.pkg.tar.*`) öffnen sich im Viewer
  als Bericht: wovor sie warnen, ihre Installationsskripte, die Dateien mit
  Modus und Besitzer und was gelesen wurde und was nicht. Nichts wird
  installiert, entpackt oder ausgeführt. Der Scan (Alt+V) hat eine neue
  Kategorie, Packages, für Pakete mit Installationsskripten oder schweren
  Warnungen. [Der Viewer](viewer.md#linux-pakete)
- `D` im Betrachter zeigt die Datei als Dump: 64 Bytes pro Zeile, jedes als
  Zeichen, nach seinem Offset. `O` wählt die Codepage (CP437, CP850, 1252,
  1251, KOI8-R), Suche und `g` gehen nach Bytes, und `H` und `D` behalten die
  Stelle beim Wechsel mit Hex. Danke an zoomosis. [Der Betrachter](viewer.md)
- Xylem zeigt an, wenn es als root läuft (`ROOT`; `ADMIN` unter Windows, als
  Administrator) oder in einer SSH-Sitzung (`SSH machine`): Abzeichen am
  linken Ende der Kopfzeile, rote Fensterrahmen als root und das
  Root-Abzeichen an den Fragen, die Dateien auf diesem Rechner ändern.
  [Der Bildschirm](screen.md)
- Der Filespec nimmt reguläre Ausdrücke zwischen Schrägstrichen an, gemischt
  mit Globs, Datumsangaben und Größen: `/^report-\d{4}/`, `/\.jpe?g$/i`.
  [Filespec](filespec.md)
- Die Stapelumbenennung (Ctrl+R) nimmt reguläre Ausdrücke mit dem Flag `r` an:
  `s/(\d+)-(\w+)/$2-$1/r`, mit `${name}`-Gruppen und `\U`, `\L`, `\u`, `\l`
  für die Groß-/Kleinschreibung. Ohne `r` bleibt `s/from/to/` wörtlich. Zwei
  Dateien, die am Ende denselben Namen hätten, werden in der Meldung genannt.
  [Umbenennen](rename.md)
- Ctrl+S sucht jeden Begriff zugleich in UTF-8, UTF-16 und Windows-1252 (F4:
  text+Unicode, text, hex) und nimmt `AND`, `OR`, `NOT`, Klammern,
  Anführungszeichen und `x'4D5A'` an, wie `contains()` von W:
  `invoice AND NOT draft`. [Suche](search.md)

**Geändert.**

- Der Git-Diff im Betrachter liegt jetzt auf Ctrl+D statt `D`, denn `D` ist
  nun der Dump. [Git](git.md)
- F4 zeigt die Ctrl- und Alt-Menüs, wie in ZTreeWin, und die Fußzeile sagt
  es; F9 tut weiterhin dasselbe, bis es einen eigenen Befehl bekommt. Danke an
  zoomosis, der darauf hingewiesen hat. [Die Menüs](menus.md)

**Behoben.**

- Unter macOS öffnet O eine Datei mit `open`, wenn kein `opener` eingestellt
  ist. Zuvor wurde `xdg-open` aufgerufen, das macOS nicht hat, und nichts
  geschah. Danke an zoomosis, der Xylem auf einem Mac getestet hat.
  [Das Dateifenster](files.md)
- Unter macOS und FreeBSD zeigen die Statistiken (`?`) System, Kernel, CPU,
  Laufzeit, Last und Speicher, gelesen aus `sysctl`; zuvor zeigten sie kaum
  mehr als die Anzahl der Threads. [Informationen](info.md)
- Showall (und Branch) eines Baums mit Millionen von Dateien ließ den
  Bildschirm sekundenlang stehen, während die Liste sortiert wurde: etwa 5 s
  bei 2.000.000 Dateien. Jetzt dauert es deutlich unter einer Sekunde (0,66 s
  auf demselben Rechner), in jeder Sortierung, und die Reihenfolge der Dateien
  ist dieselbe wie zuvor.
- Die Bibliothek, die Tabellen liest (calamine 0.39), ist wegen einer
  Sicherheitsmeldung aktualisiert: eine präparierte `.xls`, `.xlsb` oder `.ods`
  konnte Xylem abstürzen lassen oder unbegrenzt Speicher belegen lassen
  ([RUSTSEC-2026-0628](https://rustsec.org/advisories/RUSTSEC-2026-0628)).

## 0.9.0

**Neu.**

- Norton Guides (`.ng`), die Hilfedateien von DOS und Clipper, öffnen sich
  im Betrachter als Dokument: die Menüs, dann jeder Eintrag nummeriert
  (`§12`), mit seinen Links und seinem Siehe-auch, die auf diese Nummern
  zeigen. Tab wählt einen Link, Enter oder ein Klick folgt ihm, Backspace
  geht zurück. [Der Betrachter](viewer.md)
- Unscharfe Suche (`|`): Teile eines Namens tippen (`cfgxy` findet
  `config/xylem`), und der Cursor geht zum besten Ordner, im Baum, oder zur
  besten Datei der Liste, im Dateifenster. Die Ergebnisse erscheinen beim
  Tippen, die besten zuerst, auch in einem Baum mit Millionen Ordnern.
  Ctrl+T markiert das gewählte Ergebnis und Alt+T die Liste. [Unscharfe
  Suche](fuzzy.md)
- [Dateien und Ordner finden](finding.md): eine Seite, die sagt, welche
  Suche welche Frage beantwortet.
- E-Books: EPUB und FictionBook (`.fb2`, `.fb2.zip`) öffnen sich als Buch
  zum Lesen, in einer Spalte mit den Absätzen eines gedruckten Buchs: eine
  Titelseite, Space für die nächste Seite, `]` `[` für Kapitel, Tab für das
  Inhaltsverzeichnis, Enter für die auf der Seite aufgerufenen Anmerkungen,
  `g 40%` für eine Stelle im Buch, und wie viel vom Kapitel und vom Buch
  bleibt. `I` zeigt den Bericht über die Datei: was das Buch über sich sagt
  und ob es Skripte, von außen Geladenes oder DRM enthält. [Der
  Betrachter](viewer.md#e-books)
- `R` in einem Buch merkt sich, wo Sie aufgehört haben, und das Buch öffnet
  sich beim nächsten Mal dort. Wenn Sie es einschalten (Seite 5 von F12),
  speichert Xylem auch die Zeit, die Sie mit jedem gemerkten Buch verbracht
  haben, Ihre Sitzungen und Ihre Lesegeschwindigkeit, nur auf Ihrem Rechner.
  [Lesezeit](configuration.md#lesezeit)
- F1 öffnet die Hilfe beim Abschnitt dessen, was Sie gerade tun: im Batch
  des Betrachters (Ctrl+B) bei „Batch im Betrachter“, nicht am Anfang der
  Seite. Links auf einen Abschnitt einer Hilfeseite führen jetzt dorthin.
- Xylem kann erkennen, dass eine neue Version erschienen ist. Beim ersten
  Start fragt es, ob es einmal am Tag nachsehen darf; bei Ja lädt es von der
  Website nur die Nummer der neuesten Version, und die oberste Zeile sagt,
  wenn eine neuere erschienen ist. Nichts wird heruntergeladen oder
  installiert. [Neue Versionen](configuration.md#neue-versionen)
- Ansichten (Alt+V): andere Arten, die Liste anzusehen. Der Scan (`S`) zeigt,
  was in einem Ordner einen Blick verdient, bevor Sie ihn öffnen: Namen mit
  versteckten Zeichen oder doppelter Endung (`fatura.pdf.exe`),
  Setuid-Dateien und was jeder schreiben kann, Links, die den Ordner
  verlassen oder ins Leere zeigen, und, gelesen mit den eigenen Lesern und
  Limits des Betrachters, ausführbare Dateien ohne PIE oder NX oder gepackt,
  Office-Dokumente mit Makros oder einer entfernten Vorlage, Patches, die mit
  `..` hinausklettern. Enter auf einer Kategorie bringt ihre Dateien zurück
  in die Liste, für Ctrl+T und den Rest. Die Zeitleiste (`T`) zeigt die
  Dateien der Liste in einem Histogramm nach Datum, nach Stunden, Tagen,
  Wochen, Monaten oder Jahren; Enter auf einem Balken oder einem Bereich
  behält nur dessen Dateien, als `W`-Bedingung. Die Tabelle (`L`), mit `s` nach jeder Spalte sortierbar, öffnet die
  Liste im Tabellenbetrachter, eine Datei pro Zeile mit den Spalten von `W`,
  auch eine Liste mit Millionen Dateien; `W` dort bringt ihren SQL-Filter
  zurück in die Liste. [Ansichten](views.md)

**Geändert.**

- `O` im Betrachter geht vor UTF-16 durch zwei weitere Kodierungen,
  Windows-1251 und KOI8-R (Kyrillisch).
- Die Typanzeige (Alt+F) sagt `EPUB ebook (ZIP)`, `FB2 ebook` und
  `FB2 ebook (ZIP)`.

**Behoben.**

- Mit eingeschaltetem Git fror ein großes Repository auf einem langsamen
  Dateisystem (`/mnt/c` aus WSL, eine Netzwerkfreigabe) den Bildschirm ein,
  solange `git status` lief, minutenlang. Der Status wird jetzt im
  Hintergrund gelesen, und ein langsames Repository wird seltener neu
  gelesen. [Git](git.md)
- Die Bibliothek, die Xylem für Systemaufrufe verwendet (rustix 1.1.6), ist
  wegen eines Sicherheitshinweises zu erweiterten Attributen aktualisiert
  ([RUSTSEC-2026-0486](https://rustsec.org/advisories/RUSTSEC-2026-0486)).

## 0.8.0

**Geändert: einige Alt-Tasten.** Alt wiederholt Ctrl nicht mehr. Es ist die
andere Fassung eines Befehls.

| Taste | Bis 0.7 | Ab 0.8 |
|---|---|---|
| Alt+A | Attributes der markierten Dateien | nichts (Ctrl+A) |
| Alt+D | löscht die markierten Dateien | Duplicates (Ctrl+D löscht sie) |
| Alt+R | benennt die markierten Dateien um | Release des Zweigs, wie `-` (Ctrl+R benennt sie um) |
| Alt+T | alles markieren | nichts (Ctrl+T) |
| Alt+U | alle Markierungen aufheben | Usage (Ctrl+U hebt Markierungen auf) |
| Alt+W | Usage | nichts (Alt+U) |
| Alt+Y | Duplicates | nichts (Alt+D) |

Um die alten Tasten beizubehalten, tragen Sie sie in `config.toml` ein, einzeln
oder alle:

```toml
[keys.any]
"alt+a" = "attributes_tagged"
"alt+d" = "delete_tagged"
"alt+r" = "rename_tagged"
"alt+t" = "tag_all"
"alt+u" = "untag_all"
"alt+w" = "usage"
"alt+y" = "duplicates"
```

**Geändert: die Fußzeile.** Jeder Befehl gehört nun zu einem Menü und die
Fußzeile hat drei Zeilen bzw. zwei auf Bildschirmen, die breit genug sind, um
jedes Menü auf einer Zeile darzustellen. Auf schmalen Bildschirmen werden Wörter
gekürzt, bevor Befehle entfallen. In Archiven und auf entfernten Rechnern führen
die Menüs nur auf, was dort ausgeführt werden kann. [Die Menüs](menus.md)

**Geändert: Eingaben.** ↑ öffnet den Verlauf einer Eingabezeile als Liste; ↓
blättert Einträge nicht mehr einzeln durch. `B` in einem Branch oder Showall
kehrt zur Liste des Verzeichnisses selbst zurück. Das verkleinerte Dateifenster
belegt ein Viertel der Bildschirmhöhe.

**Neu.**

- `W` behält die Dateien in der Liste, die einer SQL-Bedingung entsprechen;
  Ctrl+W filtert unter den markierten Dateien. `contains('text')` liest die
  Dateiinhalte, und `words('text')` nutzt den mit Alt+N erstellten Index.
  [Eine SQL-Bedingung](sql.md#eine-sql-bedingung)
- `P` öffnet ein Suchfeld, das Dateien nach den eingetippten Wörtern auflistet.
  [Das Suchfeld](sql.md)
- CSV-, TSV-, JSON-Lines-, DBF- und SQLite-Tabellen haben im Betrachter kein
  Zeilenlimit mehr. Tabellenkalkulationen behalten das Limit von 50.000 Zeilen.
  [Tabellen](tables.md)
- In einer Tabelle zeigt Enter den Datensatz als Formular, und `c` kopiert ihn;
  `c` kopiert auch die mit `i` gezeigte Struktur. [Tabellen](tables.md)
- Ein Text über 16 MiB wird durch ein Fenster gelesen, ohne Größenlimit.
  [Große Dateien](viewer.md#große-dateien)
- Neue Betrachter: JSON, YAML und TOML als faltbarer Baum; Logs in den Farben
  ihrer Stufen, und Mitverfolgen; Patches mit einem Index der Dateien und Hunks
  und dem, was zu prüfen ist; Jupyter-Notebooks; Office-Dokumente, mit ihren
  Makros, entfernten Vorlagen und verborgenem Text; ausführbare Dateien (ELF,
  PE, Mach-O) sowie Zertifikate und Schlüssel als Berichte. [Der Betrachter](viewer.md)
- Es lässt sich auf macOS bauen (noch nicht auf einem Mac getestet).
- Alt+L macht das Verzeichnis unter dem Cursor zur Wurzel des Baums.
- In Treespec entfernt Ctrl+← den letzten Ordner aus dem Pfad und Ctrl+→ stellt
  ihn wieder her.
- `clock_seconds` blendet Sekunden in der Uhr der Kopfzeile ein.
- Die Maus, standardmäßig aus (F12, Seite 2, R): das Mausrad, Klicks und
  Doppelklicks auf den Baum, die Listen und die Tasten der Fußzeile, Markieren
  mit der mittleren Taste, ein Menü auf der rechten Taste (auch die Menü-Taste
  und Shift+F10), und die Maus an die Programme des integrierten Terminals und
  des Editors im Rahmen weitergereicht.
  [Die Maus](mouse.md)
- Dieses Handbuch: Seiten zu Bildschirm, Menüs, Befehlen jedes Menüs,
  Vokabular und Schritt-für-Schritt-Anleitungen.

## 0.7.0

**Geändert: Einlesen (Logging).** Ein Verzeichnis wird nur noch auf ausdrückliche
Anforderung eingelesen. Wird der Cursor auf ein nicht eingelesenes Verzeichnis
bewegt, erscheint `Not logged`; `+` oder → liest es ein. Zuvor las das
Überfahren ein Verzeichnis automatisch ein. [Das Baumfenster](tree.md)

**Geändert: Eingaben.** Log sowie Copy und Move ohne geteilten Bildschirm öffnen
sich leer. ↑ listet die zuvor genutzten Orte auf.

**Neu.**

- Entfernte Rechner sind nicht mehr schreibgeschützt: Copy dorthin, Move, Rename,
  Makedir, Delete, Prune, Attributes, New date und Duplicates funktionieren dort.
  [Entfernte Rechner (SSH)](remote.md)
- `docker://container/pfad` öffnet einen Container über `docker exec`.
- Lesezeichen können Namen tragen und ein Lesezeichen auf einem entfernten
  Rechner speichert die Verbindungsadresse. F11 in den Log-, Copy- und
  Move-Eingaben fügt ein Lesezeichen in die Eingabezeile ein.
  [Lesezeichen](bookmarks.md)
- Von rclone eingehängte Ordner und Netzwerkfreigaben werden im Hintergrund
  gelesen; der Baum erscheint sofort.
  [Cloud-Speicher (rclone)](cloud.md)
- Die Belegungsansicht erlaubt das Markieren, Löschen, Beschneiden (Prune) und
  Anzeigen direkt aus ihrer Ansicht heraus.
- Startbildschirm, Name und Version in der Kopfzeile, nach Typ gefärbte
  Dateinamen und abgerundete Rahmen. [Konfiguration](configuration.md)

## 0.6.1

Aktualisiert den Tabellenkalkulationsleser (calamine 0.38) wegen der
Sicherheitsmeldung RUSTSEC-2026-0436.

## 0.6.0

**Neu.**

- Der Betrachter stellt Tabellenkalkulationen, CSV, JSON Lines, DBF, SQLite und
  Parquet als Tabellen mit SQL-Filter dar. Eine SQLite-Datenbank akzeptiert
  zudem eine vollständige Leseabfrage. [Der Betrachter](viewer.md)
- Ctrl+B im Betrachter schreibt eine Datei aus Tabellendatensätzen oder
  Textzeilen: JSON, CSV, XML, HTML, Vorlage oder SQLite-Tabelle.
  [Batch](execute.md)
- Duplicates findet gleiche Dateien und Ordner auf lokalen Festplatten und über
  von rclone gemeldete Hashes. Die Taste war Alt+Y; ab 0.8 ist es Alt+D.
  [Duplikate](duplicates.md)
- Markdown-Dateien öffnen sich formatiert im Betrachter. `T` zeigt den
  Quelltext.
- Der Betrachter filtert Zeilen mit regulären Ausdrücken (`&`).
  [Zeilen filtern](filter.md)
- `*` auf einem von rclone eingehängten Ordner fragt den gesamten Zweig in einer
  einzigen Anfrage ab.
- Das Betrachten eines Git-Repositories führt keine repository-eigenen Befehle
  aus, es sei denn, sein Ordner steht in `git_trusted`. [Git](git.md)

## 0.5.0

**Geändert.** `-` im Baum gibt den Zweig aus dem Speicher frei; ← klappt ihn
weiterhin nur zu. `E` öffnet den Editor im Rahmen von Xylem.

**Neu.**

- Sicherheitsmaßnahmen für potenziell feindliche Dateien: Limits für
  Dekomprimierung, Pfadprüfungen beim Entpacken, Abfangen von Steuerzeichen vor
  dem Terminal. [Sicherheit](security.md)
- Der Betrachter bricht Zeilen um (`W`), nummeriert sie (`#`), springt zu
  Zeilen (`g`), zeigt `.gz`-, `.xz`-, `.zst`- und `.bz2`-Dateien dekomprimiert an
  und erkennt CP437, CP850, Windows-1252 und UTF-16.
- Hilfe in sechs Sprachen; `L` in der Hilfe wechselt die Sprache.
- Ctrl+S im Baum listet nur die markierten Dateien von allem Eingelesenen auf.
- Option Graph im Git-Menü.
- Nerd-Fonts-Symbole, standardmäßig deaktiviert.
- `.deb`- und `.rpm`-Pakete.

## 0.4.0

**Neu.**

- Belegungsansicht: Ordner und Dateien eines Zweigs sortiert nach belegtem
  Platz. Die Taste war Alt+W; ab 0.8 ist es Alt+U.
  [Speicherplatzbelegung](usage.md)
- Alt+K Percent zeigt den prozentualen Anteil jedes Verzeichnisses am
  übergeordneten an.
- Entfernte Rechner über SSH, in dieser Version schreibgeschützt.
  [Entfernte Rechner (SSH)](remote.md)
- Google Drive, S3 und weitere Speicher über rclone.
  [Cloud-Speicher (rclone)](cloud.md)
- Themen slate, graphite, daylight und vivid.
- `[editors]` in `config.toml` wählt den Editor nach Dateiname und `E` weist
  Binärdateien ohne konfigurierten Editor ab.
- `xy --man` zeigt die Handbuchseite an.

## 0.3.0 und früher

- 0.3.0: Hilfe über F1 und Manpage; 7z-, tar.xz-, tar.bz2- und tar.zst-Archive;
  Anzeigemodi für Besitzer und Typ (Alt+F); Gegenüberstellung beider Dateien bei
  Kopierkonflikten.
- 0.2.0: Umbenennung des Programms von xt in Xylem und des Befehls in `xy`.
  Löschen in den Papierkorb und Oops, Stapelumbenennung mit Maske und
  Zwischenablage.
- 0.1.0: Erste Version unter dem Namen xt.
