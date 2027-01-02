# Der Betrachter

`V` öffnet die Datei im Betrachter (Autoview, F7, zeigt sie neben der Liste
an). Aus der Shell öffnet `xy --view DATEI` den Betrachter mit einer einzigen Datei und `BEFEHL | xy --view -` mit dem, was ein Befehl schreibt, ohne Rahmen um den Text; beide kehren zur Shell zurück, wenn der Betrachter geschlossen wird (siehe [Die Befehlszeile](cli.md#eine-datei-im-betrachter)). Binärdateien werden im Hex-Modus geöffnet. Eine große Datei auf der Festplatte wird nicht ganz gelesen: Der Betrachter liest, was der Bildschirm zeigt, während er weiterläuft (siehe [Große Dateien](#große-dateien)). Was sich so nicht lesen lässt, zeigt nur seinen Anfang, bis zum Größenlimit.
Auf einem Link zu einem Ordner (unter Windows einer Junction) geht `V` zu diesem Ordner.
Tabellenkalkulationen, CSV, DBF, SQLite und Parquet öffnen sich als Tabelle (siehe [Tabellen](tables.md)).
Ein PNG-, JPEG-, GIF-, WebP- oder BMP-Bild öffnet sich als Bild (siehe [Bilder](#bilder)).
Comics und PDFs öffnen sich Seite für Seite (siehe [Comics](#comics) und [PDF](#pdf)).

| Taste | Funktion |
|---|---|
| ↑ ↓ PgUp PgDn Home End | scrollen |
| ← → | seitlich scrollen |
| `H` | Hex, aus jeder anderen Ansicht; erneutes `H` geht weiter zum Dump, dann, in einer Datei, die kein Text ist, zu ihren Textfolgen (siehe unten), und noch einmal zurück zu der Ansicht, in der sich die Datei geöffnet hat. Die Menüzeile nennt die anderen Ansichten der Datei, jede mit ihrer Taste (in einem Baum: `Hex Dump Text`); eine Ansicht, zu der von hier aus keine Taste direkt führt, steht in Kleinbuchstaben |
| `O` | nächste Kodierung (UTF-8, CP850, 1252, CP437, 1251, KOI8-R, UTF-16) |
| `C` | Syntaxfarben ein oder aus |
| `W` | Zeilenumbruch ein oder aus |
| `#` oder `L` | Zeilennummern ein oder aus (im Textmodus) |
| `2` `4` `8` | in einem Text ein Tabstopp alle so viele Spalten; `0` kehrt zu dem zurück, mit dem Xylem gestartet ist (8 oder das `-tN` von [`xy --view`](cli.md)). Er gilt auch für die nächsten Texte, bis Xylem endet |
| `g` oder `:` | zu einer Zeile springen (Byte-Offset im Hex-Modus, Tabellenzeile im Tabellenmodus) oder zu einem Anteil der Datei: `40%` geht 40 % weit hinein |
| `I` | im Hex-Modus der [Dateninspektor](#der-dateninspektor): die Bytes an einem Cursor als Zahlen und Datumsangaben |
| `&` | zeigt nur passende Zeilen, einfacher Text oder Regex ([Zeilen filtern](filter.md)); im Tabellenmodus der SQL-Filter |
| Ctrl+B | eine Ausgabezeile pro angezeigtem Datensatz oder Zeile ([Batch im Betrachter](execute.md)) |
| `E` | Datei bearbeiten; zurück in Xylem zeigt der Betrachter den neuen Inhalt an derselben Stelle (Binärdateien nur mit einem Editor unter [`[editors]`](execute.md)) |
| `D` | Dump: 64 Bytes pro Zeile, jedes als Zeichen einer Ein-Byte-Codepage (`O` wählt CP437, CP850, 1252, 1251 oder KOI8-R); erneutes `D` kehrt zurück. Auch `H` erreicht den Dump, nach Hex |
| Ctrl+D | bei aktiviertem Git: Änderungen seit dem letzten Commit und zurück ([Git](git.md)) |
| `T` | Tabelle oder Text, bei einer Datei, die sich als Tabelle geöffnet hat; gerendert oder Quelltext, bei einer Markdown-Datei. Aus Hex oder Dump zurück zur Tabelle, zum Baum, zum Dokument oder zum Bild; bei einer Datei ohne diese zum Text |
| `U` | in der Ansicht der markierten Dateien (Ctrl+V): Markierung der Datei aufheben |
| `P` | in einer Audiodatei oder einem Video: es innerhalb des Xylem-Rahmens abspielen ([Audio und Video abspielen](files.md#audio-und-video-abspielen)); in der Ansicht der markierten Dateien (Ctrl+V): die vorherige Datei |
| Alt+P | in einem Video: es mit dem ganzen Terminal abspielen |
| `m` | diese Stelle markieren; `'` geht zur Marke und markiert, wo Sie waren, sodass `'` noch einmal zurückführt: zwei Stellen eines Textes, eine Taste voneinander entfernt. Nicht in einer Tabelle oder einem Bild |
| `y` oder Ctrl+Insert | Dateipfad in die Zwischenablage kopieren |
| Esc oder `Q` | schließen |
| `V` oder Enter | schließen ebenfalls, als die Tasten, die den Betrachter aus der Liste öffnen; mit `xy --view` tun sie nichts |

## Suchen

**F** sucht vom Anfang an, **B** rückwärts vom Ende aus, **/**
(oder `S`) ab der aktuellen Seite und **\\** von dort rückwärts; **Space**
sucht in derselben Richtung weiter, **+** und **-** wählen die Richtung. Der
Treffer wird hervorgehoben. In der Sucheingabezeile schaltet **F2** die
Groß-/Kleinschreibung um (wird sie ignoriert, gilt das auch für Buchstaben mit Akzent: `AÇÃO` findet
`ação`) und **F4** wechselt zwischen Text, regulärem Ausdruck und Hex
(Byte-Paare wie `4d 5a`). Ein `*` in der Mitte des Suchbegriffs steht für
beliebige Zeichen in derselben Zeile (`error*disk`).

**Ein regulärer Ausdruck** findet `INV-\d{6}` oder `ERROR .* timeout`, mit der Syntax
des [Zeilenfilters](filter.md#reguläre-ausdrücke); **F1** in der Eingabezeile zeigt
sie.

- **`^` und `$`** sind der Anfang und das Ende einer Zeile, und ein Treffer bleibt in
  einer Zeile.
- **Groß-/Kleinschreibung** wird ignoriert, solange **F2** nichts anderes sagt;
  Akzente werden hier nicht ignoriert.
- **Ein Treffer von nichts** ist kein Treffer: `x*` findet nur, wo ein `x` steht.
- **In Hex und Dump** durchsucht er die Bytes der Datei. Für genaue Bytes gibt es den
  Hex-Modus: `.` passt nicht auf ein Byte, das kein gültiges UTF-8 ist.
- **Ein fehlerhafter Ausdruck** wird mit dem Grund abgelehnt, und einer, der
  kompiliert mehr als 4 MiB bräuchte, ist `too big`.
- **Ctrl+S** (die markierten Dateien) kennt keinen regulären Ausdruck: dort wird
  derselbe Text als einfache Begriffe gelesen.
- **In einer Datei von mehr als 16 MiB**, die gelesen wird, während der Bildschirm sich
  bewegt, kann ein Treffer von mehr als 64 KiB übersehen werden, wo zwei der gelesenen
  Blöcke aneinanderstoßen.

**F3** kehrt die Richtung der Suche um, sodass F allein auch tut, was B tut: vorwärts vom Anfang oder rückwärts vom Ende.

## Was ein Programm für ein Terminal geschrieben hat

Ein Text mit den Sequenzen, die ein Programm für ein Terminal schreibt (`ls --color`, `git log --color`, eine gespeicherte Sitzung) oder für einen Drucker (eine Handbuchseite), wird so gezeigt, wie das Terminal ihn zeigen würde, und nie so, wie er kam:

- **Farben** (`ESC [31m`) werden als Farben gezeigt, und ihre Sequenzen werden aus dem Text genommen.
- **Fettdruck und Unterstreichung** erscheinen als zwei Farben, da eine Zeile des Betrachters eine Farbe trägt und sonst nichts: das `ESC [1m` und das `ESC [4m` eines Terminals und die mit einem Rückschritt doppelt angeschlagenen Buchstaben einer Handbuchseite (`N←N` ist ein fettes `N`, `_←N` ein unterstrichenes). Text mit eigener Farbe behält sie.
- **Jede andere Sequenz wird verworfen**, da sie den Cursor bewegen oder in die Zwischenablage schreiben könnte (OSC 52), und die Kopfzeile zählt sie, wie in `[ANSI: 3 removed]`.
- **`H`** zeigt weiterhin die Bytes, wie sie sind, und eine Suche betrachtet den Text ohne die Sequenzen.
- **In einer Datei über 16 MiB**, die durch ein Fenster gelesen wird, erscheinen die Sequenzen als `·`, wie in jedem Text.

Die Fußzeile sagt `Terminal`. Ein [Log](#logs) bekommt dies und die Farben seiner Stufen; ein Patch behält seine eigenen Farben.

## Syntaxfarben

Quellcode und Skripte werden in rund 150 Sprachen farbig hervorgehoben (Rust,
Python, Shell, C, JavaScript, SQL, YAML, Markdown...), erkannt anhand der
Erweiterung, des Namens (`Makefile`) oder der ersten Zeile (`#!/bin/bash`). Die
Standardeinstellung ist `syntax_highlight` (Seite 2 der
[Konfiguration](configuration.md)). Die Farben bleiben auf dem Hintergrund des
aktuellen Themas gut lesbar, und es werden nur die ersten 20.000 Zeilen
eingefärbt und keine Zeile mit mehr als 10.000 Zeichen, sodass auch riesige
Dateien den Betrachter niemals ausbremsen.

## Gerendertes Markdown

`.md`- und `.markdown`-Dateien öffnen sich gerendert, auch in Autoview, in Archiven und komprimiert (`x.md.gz`), und der Rahmen zeigt `RENDERED`. `T` zeigt den Quelltext an derselben Stelle und wechselt zurück; `H` geht durch gerendert, Hex und Dump.

Zu sehen sind Überschriften, Fett, Kursiv, Durchgestrichen, Code, Codeblöcke mit Syntaxfarben (`C` schaltet sie aus), verschachtelte und nummerierte Listen, Aufgabenlisten (`[x]`), Zitate, Trennlinien und Tabellen. Nichts wird je heruntergeladen, und ein Link öffnet nichts außer einer anderen Markdown-Datei daneben (siehe unten):

- Ein Link zeigt seine echte Adresse neben dem Text, etwa `sicher <https://example.com>`, damit der Text nicht als andere Adresse durchgeht.
- Ein Bild ist eine Textzeile: `[image] Beschriftung <foto.png>`.
- Ein Mermaid-Diagramm ist ein Codeblock mit der Beschriftung `mermaid`.
- HTML und HTML-Kommentare bleiben als Text sichtbar.
- Der YAML-Block am Anfang einer Datei ist ein Codeblock mit der Beschriftung `yaml`.

Der Text passt immer ins Fenster, daher bewirkt `W` hier nichts; ← → erreichen die Spalten einer zu breiten Tabelle. Die Suche betrachtet den Text auf dem Bildschirm, einschließlich der Adressen, und findet auch einen Satz, der in der nächsten Reihe weitergeht. `g` und `#` zählen die Zeilen des Quelltexts. Ctrl+B arbeitet auf den Zeilen des Quelltexts, auf allen. `&` wechselt in den Textmodus und filtert dort.

Eine Datei über 8 MiB öffnet sich als Quelltext, mit einem Hinweis. Das Rendern stoppt auch am Zeitlimit (3 s, 100 ms in Autoview) oder an seinem Speicherlimit, und die Kopfzeile zeigt dann `(rendered only the start)`. Eine Tabelle zeigt höchstens 256 Spalten. Steuerzeichen erscheinen als `·`, auch solche, die als Entitäten wie `&#27;` geschrieben sind.

**Einem Link folgen.** Mit V lässt sich einem Link zu einer Überschrift derselben Datei (`#install`), zu einer anderen Markdown-Datei über einen relativen Pfad (`setup.md`, `docs/setup.md`) oder zu beidem (`setup.md#install`) folgen. **Tab** und **Shift+Tab** wählen den nächsten oder den vorigen, und **Enter** folgt dem gewählten; ist auf dem Bildschirm kein Link gewählt, schließt Enter den Betrachter, wie bisher. Die andere Datei öffnet sich im selben Betrachter, gerendert, an der Überschrift, die der Link nennt, sonst an ihrem Anfang. Eine Überschrift heißt so, wie GitHub sie nennt: kleingeschrieben, Leerzeichen als `-`, ohne die übrigen Satzzeichen, also ist `## Setup (Linux)` `#setup-linux`, und eine zweite Überschrift mit demselben Namen ist `#setup-linux-1`. **Backspace** geht zurück, wo Sie waren, über bis zu 1.000 Links. Mit eingeschalteter Maus folgt ein Klick auf einen Link ihm, und ein Klick auf `Backspace` in der Fußzeile geht zurück; die Seitentasten der Maus (zurück, vor) kommen bei Xylem nicht an. Die Fußzeile zeigt `Tab link`, wenn es Links gibt, `Enter follow`, wenn einer auf dem Bildschirm gewählt ist, und `Backspace back`, wenn es etwas gibt, wohin es zurückgeht.

Eine Markdown-Datei wird als feindselig behandelt, und ein Link öffnet, startet oder lädt nie etwas anderes. Diesen wird nie gefolgt, und sie erscheinen wie bisher, mit ihrer Adresse neben dem Text:

- ein Link mit einem Schema: `https:`, `http:`, `file:`, `mailto:`, jedes andere;
- ein absoluter Pfad (`/etc/x.md`, `//host/x.md`, `C:/x.md`), ein Pfad mit `\`, `?` oder einem Steuerzeichen;
- eine Datei, deren Name nicht auf `.md` oder `.markdown` endet, auch eine, deren echter Name nicht so endet (ein Link `x.md`, der ein symbolischer Link auf `x.txt` ist);
- ein Pfad, der den Ordner der zuerst geöffneten Datei verlässt: mit `..` darüber hinaus oder über einen symbolischen Link; es zählt der echte Pfad;
- ein Ordner, ein Gerät oder sonst etwas, das keine gewöhnliche Datei ist, und eine Datei über 8 MiB (die Grenze des Renderns) oder eine, die sich nicht rendern lässt;
- in einem Archiv oder auf einem entfernten Rechner ein Link zu einer anderen Datei: Dort wird nur Links zu einer Überschrift derselben Datei gefolgt.

Ein Link, dem nicht gefolgt werden kann, sagt im Hinweis, warum, und die Ansicht bleibt, wo sie ist. Autoview (F7) folgt keinem Link.

Markdown selbst verbirgt einiges: Linkdefinitionen, die nichts verwendet, und Tabellenzellen jenseits der Spalten der Kopfzeile. Um alles zu sehen, zeigt `T` den Quelltext. Kursiv und Durchgestrichen hängen vom Terminal und seiner Schrift ab, daher haben sie auch eine eigene Farbe.

## JSON, YAML und TOML

Eine `.json` (auch `.geojson`, `.har`, `.webmanifest`, sowie `.jsonc` und `.json5` mit Kommentaren und abschließendem Komma), eine `.yaml` oder `.yml` und eine `.toml` (auch `Cargo.lock`) öffnen sich als Baum, der sich auf- und zuklappen lässt, und der Rahmen zeigt `TREE: JSON`. Eine minifizierte Datei in einer einzigen Zeile liest sich so leicht wie jede andere. Ein Baum mit bis zu 2.000 Knoten öffnet sich ganz aufgeklappt; ein größerer zeigt seine erste Ebene.

| Taste | Aktion |
|---|---|
| ↑ ↓ Bild↑ Bild↓ Pos1 Ende | bewegt den Cursor |
| → | klappt den Knoten auf (nochmals: geht hinein) |
| ← | klappt den Knoten zu oder geht zum übergeordneten |
| `Enter` | klappt den Knoten auf oder zu |
| `*` | klappt alles unter dem Knoten auf |
| `k` | kopiert den Pfad des Knotens: `.servers[2].name` in JSON, `servers.2.name` in YAML und TOML. Ein Schlüssel mit einem Zeilenende, einem Steuerzeichen oder einem Zeichen der Textrichtung wird in Anführungszeichen gesetzt, mit diesen Zeichen maskiert (`\n`, `\u202e`), damit das Einfügen des Pfads in eine Shell nie eine Zeile davon ausführt |
| `c` | kopiert den Wert des Knotens. Ein Text, eine Zahl oder ein anderer einzelner Wert wird so kopiert, wie er ist, ein Text ohne seine Anführungszeichen. Ein Objekt oder eine Liste wird als JSON kopiert, gleich in welchem Format die Datei ist: In YAML und TOML wird ein Wert, den JSON nicht schreiben kann (ein Datum, `1_000`, ein Alias), zu einem Text, und Anker und Tags bleiben weg. Ein Text mit einem Zeilenende, einem Steuerzeichen oder einem Zeichen der Textrichtung wird in Anführungszeichen kopiert, mit diesen Zeichen maskiert. Ein langer Text wird ganz kopiert: Der Baum behält seine ersten 4.096 Zeichen, und für den Rest wird die Datei noch einmal gelesen. In einem Objekt oder einer Liste, die als JSON kopiert werden, bleibt ein Text bei 4.096 Zeichen gekürzt, und die Meldung sagt es. Ein Wert oder ein Knoten mit mehr als 1 MiB wird nicht kopiert |

Die Fußzeile zeigt den Pfad des Knotens unter dem Cursor. Eine Suche (`F`, `B`, `/`) durchsucht Schlüssel und Werte, auch in zugeklappten Knoten, und öffnet den Weg zum Fund. Sie findet auch einen Schlüssel mit seinem Wert, so wie die Zeile sie zeigt: `voted: false`, `label: "1"`. `T` zeigt den Text in der Zeile des Knotens und kehrt zurück; `H` wechselt zwischen Baum, Hex und Dump. `&`, `g`, `#` und Strg+B arbeiten mit den Zeilen des Textes.

- Ein zugeklappter Knoten zeigt, was er enthält: `{12 keys}`, `[340 items]`.
- Eine Zahl erscheint so, wie die Datei sie schreibt: `12345678901234567890` bleibt so, und `1_000` in TOML ebenfalls.
- Eine Zeichenkette zeigt einen Zeilenumbruch als `↵`.
- Ein Schlüssel, der in einem Objekt zweimal vorkommt, wird zweimal gezeigt, mit `dup key` markiert, und die Kopfzeile zählt sie. Programme sind sich uneinig, welcher der beiden gilt, was bei einer Prüfung einen Wert verstecken kann.
- Ein YAML-Anker erscheint als `&a1` und ein Alias als `*a1`: Ein Alias wird nie aufgelöst, sodass eine Datei, die sich vervielfachen soll (ein „Billion Laughs“), nicht mehr kostet als ihr Text. Ein Tag (`!Ref`) steht vor seinem Wert. Mehrere Dokumente stehen unter einer Wurzel, als `document 1`, `document 2`...

Eine ungültige Datei oder eine, die tiefer als 512 Ebenen verschachtelt ist, öffnet sich als Text, und der Hinweis sagt, warum und in welcher Zeile. Der Baum wird aus der ganzen Datei gebaut: Eine Datei über dem Leselimit öffnet sich als Text. Der Baum hält außerdem bei 2.000.000 Knoten an (etwa 170 MiB Speicher) oder wenn sein Aufbau zu lange dauert; er enthält dann nur den Anfang der Datei, und die Kopfzeile zeigt `(tree of the start only)`. `T` zeigt weiterhin den ganzen Text.

## Jupyter-Notebooks

Eine `.ipynb` öffnet sich gerendert, Zelle für Zelle, und der Rahmen zeigt `RENDERED`. Oben: der Kernel und wie viele Zellen jeder Art es gibt.

- Eine Markdown-Zelle wird wie eine Markdown-Datei gerendert.
- Eine Code-Zelle zeigt `In [n]:` und ihren Code, in den Farben der Sprache des Notebooks.
- Ihre Ausgaben folgen, markiert mit `Out [n]:`: der Text eines Streams (`stderr:`, wenn es die Fehler sind), der Text eines Ergebnisses (oder sein Markdown, gerendert) und ein Fehler mit seinem Traceback, ohne dessen ANSI-Codes.
- Eine Ausgabe als Bild, HTML, JavaScript, SVG oder LaTeX ist eine Zeile, die sagt, was sie ist und wie groß, etwa `[image/png, 34 KiB: not shown]`. Nichts in einem Notebook wird ausgeführt: weder sein Code noch die Skripte seiner Ausgaben noch seine Widgets.
- Eine Raw-Zelle wird so gezeigt, wie sie ist.

`T` zeigt das JSON des Notebooks und `H` seine Bytes. Eine Datei, die kein Notebook ist, das der Viewer lesen kann (kaputtes JSON, unbekanntes Format), öffnet sich als Quelltext, mit einem Hinweis. Das Format 3 (mit Worksheets) wird ebenfalls gelesen.

## Office-Dokumente

Word- (`.docx`, `.docm`, `.dotx`), OpenDocument-Text- (`.odt`), PowerPoint- (`.pptx`, `.pptm`) und Impress-Dateien (`.odp`) öffnen sich als Dokument: Überschriften, Absätze, Listen, Tabellen, fett, kursiv und Links, mit der echten Adresse jedes Links. Eine Präsentation zeigt jede Folie unter `Slide n`, gefolgt von den Notizen des Vortragenden. Fußnoten und Kommentare stehen mit ihren Autoren am Ende. Ein Bild ist eine Zeile, etwa `[image: media/image1.png]`. Der Text eines Dokuments wird nie als Markdown gelesen.

Vor dem Text sagt ein Block, was das Dokument außer ihm enthält, denn vieles davon zeigt das Programm, das es erstellt hat, nicht an:

- wer es geschrieben hat, wer es zuletzt gespeichert hat, wann und womit;
- `Contains macros`, wenn es welche hat. Sie werden nie gelesen oder ausgeführt;
- `Fetches from outside when it opens`: eine entfernte Vorlage, ein OLE-Objekt oder ein Frame, die aus der Datei hinaus zeigen, mit ihren Adressen. Über eine entfernte Vorlage kamen Angriffe wie Follina (CVE-2022-30190). Hier wird nie etwas geladen;
- die eingebetteten Objekte mit Name und Größe, und die Anzahl weiterer externer Links;
- Änderungsverfolgung: eingefügter Text erscheint als `[inserted: ...]` und gelöschter als `[deleted: ...]`, denn das Gelöschte ist oft das, worauf es ankommt;
- versteckter Text (`[hidden: ...]`), weißer Text und Text in einem Punkt Größe (`[invisible: ...]`), und ausgeblendete Folien.

`H` zeigt die Bytes und kehrt zurück; `T` sagt, dass das Dokument keinen eigenen Text hat. Jeder Teil der Datei wird nur bis zu einem Limit entpackt (64 MiB je Teil, 256 MiB insgesamt; 4 MiB im Autoview), und die Kopfzeile sagt, wenn das Dokument abgeschnitten wurde. Ein XML-Teil mit einer DTD oder einer Verschachtelung tiefer als 256 Ebenen wird abgelehnt. Die alten `.doc` und `.ppt` öffnen sich wie bisher in Hex.

## E-Books

EPUB (`.epub`, Versionen 2 und 3), FictionBook (`.fb2`, und `.fb2.zip` mit einem einzigen Buch darin) und Mobipocket (`.mobi`, `.azw`, `.prc`; siehe [Mobipocket](#mobipocket)) öffnen sich als Buch zum Lesen. In einem Terminal, das Bilder zeichnet, erscheinen die Bilder eines Buchs auf der Seite: ein kleines (eine Formel) in seiner Zeile, ein größeres als Abbildung zwischen den Absätzen. Anderswo ist ein Bild eine Zeile des Texts, etwa `[image: cover.jpg]`. `A` öffnet das Bild der Seite für sich allein (siehe [die Bilder eines Buchs](#die-bilder-eines-buchs)).

**Das Buch.** Es öffnet sich bei einer Titelseite: der Titel, der Autor, wer es wann veröffentlicht hat, wie viele Kapitel und Wörter es hat und wovor der Bericht warnt, falls etwas. Der Text ist eine Spalte in der Mitte des Fensters (standardmäßig 70 Zellen), mit eingerückten Absätzen wie in einem gedruckten Buch und dem Titel jedes Kapitels zentriert unter einem Ornament. Ein Szenenwechsel (`* * *`) wird als solches gezeichnet. Die Fußzeile nennt das Kapitel, in dem Sie sind, wie weit Sie im Buch sind und die verbleibende Zeit im Kapitel und im Buch.

| Taste | Funktion |
|---|---|
| Space, PgDn | die nächste Seite (PgUp die vorige) |
| `]` `[` | das nächste oder das vorige Kapitel |
| Tab | das Inhaltsverzeichnis: ↑↓ wählen, Buchstaben grenzen die Liste ein, Enter springt, Esc schließt; Backspace geht danach zurück, wo Sie waren |
| Enter | die auf der Seite aufgerufenen Anmerkungen, in einem Kasten: ↑↓ scrollen ihn, jede andere Taste schließt ihn |
| `A` | das Bild der Seite, als Bild; Esc kehrt zum Buch zurück |
| `g` | zu einer Zeile springen oder zu einer Stelle im Buch: `40%` |
| `R` | merkt sich, wo das Buch aufgehört hat; `R` erneut vergisst das Buch |
| `I` | der Bericht über die Datei, und zurück zum Buch |
| `Z` | nur der Text, ohne Rahmen und Fußzeile; Esc kehrt zurück |
| `/` `\` | vorwärts oder rückwärts suchen; `+` und `-` gehen zum nächsten oder vorigen Treffer (Space blättert hier um) |
| `J` | Absätze, die eine Konvertierung in zwei geteilt hat, zusammengefügt (beim Öffnen des Buchs an); erneut, so wie das Buch sie hat |
| `T` | das Buch in Seiten, in einem Terminal, das Bilder zeichnet (siehe [Ein Buch in Seiten](#ein-buch-in-seiten)) |
| `H` | die Bytes, und zurück |
| Esc | schließen |

Die Anmerkungen eines Buchs (ein EPUB-`aside` vom Typ footnote, der `notes`-Body eines FB2) stehen nicht im Text: Jeder Aufruf ist eine Hochzahl (`¹`), und Enter zeigt die auf der Seite aufgerufenen Anmerkungen. Ein Mobipocket-Buch hält seine Anmerkungen nicht getrennt: Dort führt ein Aufruf zu einem Absatz des Texts, und Enter zeigt diesen Absatz. Im Bericht stehen sie dort, wo das Buch sie hat.

### Ein Buch in Seiten

In einem Terminal, das Bilder zeichnet, öffnet `V` ein EPUB oder ein Mobipocket-Buch in Seiten, gesetzt wie ein gedrucktes Buch: in seinen eigenen Schriften und mit seinen eigenen Stylesheets (ein Mobipocket-Buch hat beides nicht: es wird in den Schriften von Xylem gesetzt, mit der Ausrichtung, den Einzügen und den Größen, die sein Text verlangt), die Zeilen im Blocksatz, wenn das Buch es verlangt, seine Abbildungen, Tabellen und Listen an ihrem Platz. `T` wechselt zum oben beschriebenen Text und zurück, an derselben Stelle. Ein FictionBook, ein Buch in einer komprimierten Datei oder einem Archiv, und Autoview bleiben Text.

| Taste | Was sie tut |
|---|---|
| Space, PgDn, → | die nächste Seite (PgUp, ← die vorige) |
| Home, End | die erste und die letzte Seite |
| Tab, `]` `[` | das Inhaltsverzeichnis, und das nächste und das vorige Kapitel, wie in einem PDF |
| `/` `\`, `}` `{` | vorwärts und rückwärts suchen ab der Seite auf dem Bildschirm, und der nächste und der vorige Treffer |
| ein Klick auf den Verweis einer Fußnote | die Fußnote, in einem Kasten über der Seite |
| Enter | die Fußnoten, auf die die Seiten auf dem Bildschirm verweisen |
| ein Klick auf einen Link | die Seite, zu der er führt; Backspace kehrt zurück |
| `+` `-` `0` | größere Schrift, kleinere, und zurück zur Größe der Terminalschrift |
| `Y` | die Schriften des Buchs, Noto Serif und die Schriften aus `book_fonts`, der Reihe nach |
| `J` | Absätze, die eine Konvertierung in zwei geteilt hat, zusammengefügt; erneut, so wie das Buch sie hat |
| `N` | Nacht: die Farben umgekehrt |
| `T` | der Text; erneut, die Seiten |
| `R`, `I` | merken, wo das Buch aufgehört hat, und der Bericht, wie im Text |
| Esc | schließen |

**Die Seite.** Die Schrift ist so hoch wie eine Zelle des Terminals, mal den Schritten von `+` und `-` (je 15 %, von 50 % bis 300 %). Die Ränder sind doppelt so groß wie die Schrift, höchstens ein Achtel der Seite. Wenn der Viewer breiter als hoch ist, stehen zwei Seiten nebeneinander (**Two pages side by side in comics**, `reader_spread`); eine einzelne Seite ist nie breiter als vier Fünftel ihrer Höhe. Bei einer anderen Größe des Viewers, einer anderen Schrift, `Y` oder `J` werden die Seiten neu gesetzt, und die Seite auf dem Bildschirm ist dann die mit derselben Stelle im Buch. `R` merkt sich die Stelle wie der Text: ein in Seiten gemerktes Buch öffnet im Text an derselben Stelle, und umgekehrt.

**Was gesetzt wird.** Das CSS des Buchs (die Selektoren von CSS 2.1 und die Eigenschaften der Schrift, der Ausrichtung, der Einzüge, der Ränder, des `padding`, der Seitenumbrüche, der Listenmarken und `float` für Bilder), nach Xylems eigenem Stylesheet für HTML:

- **Schriften:** die aus `@font-face`, TTF, OTF, WOFF und WOFF2, auch verschleierte. Eine Familie, die das Buch nicht mitbringt, ist Noto Serif, in Xylem eingebaut: für ein Buch wird keine Schrift des Systems gelesen, es sieht also auf jedem Rechner und über SSH gleich aus.
- **Bilder:** eine Abbildung steht zentriert zwischen den Absätzen, ein kleines Bild in seiner Zeile, und eines mit `float` an seiner Seite, die Zeilen um es herum. Die Größe kommt aus den Pixeln des Bilds oder aus `width` und `height` des CSS oder des Elements; nie breiter als die Spalte und nie höher als die Seite.
- **Listen:** die Marke hängt links neben der ersten Zeile des Eintrags: `disc`, `circle`, `square`, Ziffern, Buchstaben, römische und griechische Zahlen oder keine, nach `list-style-type` oder dem Attribut `type`; `start` und `value` werden gelesen.
- **Tabellen:** jede Spalte so breit, wie ihr Inhalt verlangt, verteilt wie in einem Browser, wenn die Tabelle breiter als die Seite ist; `colspan`, `rowspan` und `align` werden gelesen. Eine Tabellenzeile wird nie zwischen zwei Seiten geteilt. Eine Zeile mit nur einer Zelle (die Tabellen, mit denen eine Konvertierung die Seite anordnet) wird als Absätze gesetzt. Rahmen und Hintergründe werden nicht gezeichnet.
- **Trennstriche:** eine Zeile, die das Buch innerhalb eines Worts umbrechen lässt (ein bedingter Trennstrich, `&shy;`), endet mit einem Trennstrich, und Platz dafür wird freigehalten. Xylem trennt kein Wort von sich aus.
- **Zusammengefügte Absätze:** ein aus einem PDF konvertiertes Buch teilt einen Absatz oft dort, wo eine Seite des PDF endete. Zwei Absätze desselben Elements und derselben Klasse, zusammen mindestens 150 Zeichen lang, der erste nicht auf `.` `!` `?` `:` oder `…` endend und der zweite mit einem Kleinbuchstaben beginnend, werden zusammengefügt, in Seiten und im Text. `J` schaltet das aus; die Fußzeile sagt, wie viele zusammengefügt wurden.

**`Y`, die Schrift.** Die Option `book_fonts`, nur in der [Konfigurationsdatei](configuration.md#die-konfigurationsdatei), nennt Schriften, in denen das Buch gelesen werden kann: Namen von Familien, gesucht mit `fc-match` (Linux und die BSDs), oder Pfade von `.ttf`-, `.otf`- und `.ttc`-Dateien, höchstens 16 (`book_fonts = ["Literata", "~/fonts/Inter.ttf"]`). `Y` geht durch die Schriften des Buchs, Noto Serif und jede Schrift, die gelesen werden konnte, und die Fußzeile nennt sie. Ein Name, den `fc-match` nicht findet, oder eine Datei, die keine Schrift ist, bleibt draußen, und die Fußzeile sagt `not found`. Über SSH sind es die Schriften des Servers.

**Andere Schriftsysteme.** Noto Serif hat die lateinischen, griechischen und kyrillischen Buchstaben. Hat ein Buch Buchstaben, die weder seine eigenen Schriften noch Noto Serif haben (Devanagari, Arabisch, Hebräisch, Thai, Chinesisch, Japanisch, Koreanisch und so weiter, in einem Buch, das keine Schrift dafür mitbringt, wie es ein Mobipocket-Buch nie tut), fragt Xylem `fc-match` nach einer Schrift des Systems, die den meistgebrauchten davon hat, schickt sie dem Prozess des Buchs und fragt erneut, bis zu 24 Schriften von je 32 MiB und 96 MiB insgesamt. Eine solche Schrift wird nur für die Buchstaben benutzt, die den anderen fehlen: der Rest des Buchs wird gesetzt wie zuvor, und ein Buch mit einer Schrift für jeden Buchstaben liest keine Schrift des Systems. Der Hinweis von `Y` sagt, wie viele genommen wurden. Wo es kein `fc-match` gibt (Windows, macOS) oder keine Schrift für ein Schriftsystem, erscheinen diese Buchstaben als leere Kästchen, und die Fußzeile sagt `Some letters of this book have no font on this system`; `T` zeigt den Text, den das Terminal in seinen eigenen Schriften zeichnet.

**Suche, Fußnoten und Links** sind die eines PDF: der Treffer wird auf der Seite markiert, und die Suche geht nicht um das Buch herum. Die Fußnoten werden nicht in den Seiten gesetzt: ein Klick auf einen Verweis zeigt seine Fußnote, und Enter die Fußnoten, auf die der Bildschirm verweist. Ein Link zu einem anderen Teil des Buchs führt dorthin; eine Adresse im Internet wird nur angezeigt (`Xylem opens no address`).

**Eingesperrt.** Das Buch wird von einem eigenen Prozess gelesen, gesetzt und gezeichnet, unter Linux eingesperrt wie der des PDF (siehe [Was gelesen wird, und die Grenzen](#was-gelesen-wird-und-die-grenzen)): er liest das Buch und die Schriften, die er bekommt, und schickt die Seiten zurück; jeder andere Aufruf hält ihn an. Die Schriften aus `book_fonts` und die des Systems, die für andere Schriftsysteme genommen werden, liest der Viewer als Bytes, ohne hineinzusehen, und nur dieser Prozess interpretiert sie. Die Schriften eines Buchs werden innerhalb von Obergrenzen gelesen: 64 Schriften, je 16 MiB entpackt und 64 MiB insgesamt; der Datenstrom eines WOFF2 wird nur bis zu der Größe gelesen, die er angibt. Hält der Prozess an, startet der Viewer ihn an derselben Seite neu, bis zu dreimal, und kehrt danach zum Text zurück, mit dem Grund in der Fußzeile.

**Noch nicht:** ein FictionBook in Seiten, Silbentrennung nach Wörterbuch, Rahmen und Hintergründe von Tabellen, ein Text mit `float` an einer Seite und ein Link auf einem Bild.

### Die Bilder eines Buchs

**Auf der Seite.** In einem Terminal, das Bilder zeichnet (wo `V` [Bilder](#bilder) mit der Grafik des Terminals zeichnet) zeigt das Buch seine Bilder dort, wo es sie hat, in einem EPUB, einem FictionBook und einem Mobipocket-Buch gleichermaßen:

- **ein kleines Bild** (bis 48 Pixel hoch, wie die Formeln eines Fachbuchs) steht in seiner Zeile, so hoch wie die Zeile, zwischen den Wörtern um es herum. Eines, das dunkle Tinte auf hellem Grund ist, ohne Farbe, wird in der Farbe des Texts gezeichnet, sodass sich eine Formel in jedem Thema wie die Wörter liest;
- **ein größeres Bild** ist eine Abbildung, ein eigener Block zwischen den Absätzen, im Verhältnis zum Text und nie breiter als die Spalte oder höher als der Bildschirm. Beim Scrollen der Seite werden die Zeilen davon gezeigt, die auf dem Bildschirm sind. Eine Abbildung in einer Überschrift, in einem Link oder in Fettschrift kommt als eigener Block danach; eine in einer Tabellenzelle (in einem EPUB) kommt vor der Tabelle. Im Text eines Listeneintrags oder in einer Tabellenzelle eines FictionBook bleibt sie eine Zeile.

Die Größe jedes Bildes kommt aus seinen eigenen ersten Bytes (höchstens 64 KiB davon), nie aus dem, was das Buch sagt: Ein Bild, dessen Größe sich nicht lesen lässt, bleibt eine Zeile. Das Terminal behält höchstens 64 dieser Bilder (32 MiB) zugleich, und die dekodierten im Speicher belegen höchstens 64 MiB; die am längsten nicht gesehenen gehen zuerst. Im Autoview, in tmux, in anderen Terminals und mit ausgeschalteten **Bildern in den Zeilen** (**H** auf Seite 5 von F12, `reader_pictures = false` in der Datei) ist das Buch Text und jedes Bild eine Zeile, wie bisher; `A` öffnet jedes so oder so.

**Für sich allein.** `A` öffnet das erste Bild, dessen Zeile auf der Seite ist. Es nimmt den Platz des Texts ein und wird gezeigt wie jedes [Bild](#bilder): ganz, in einem Terminal, das Bilder zeichnet, vom Terminal gezeichnet und anderswo in Halbblöcken. Die Kopfzeile nennt den Teil des Buchs, der es ist (`book.epub: OEBPS/images/fig1.png`; in einem FictionBook die Kennung der darin eingebetteten Datei, etwa `book.fb2: cover.jpg`; in einem Mobipocket-Buch die Nummer seines Datensatzes, etwa `book.mobi: 214`), und die Fußzeile nennt Format und Größe und welches Bild des Buchs es ist: `PNG 800 x 600, RGBA  ·  3 of 12`.

| Taste | Funktion |
|---|---|
| `]` `[`, Space | das nächste oder das vorige Bild des Buchs, in der Reihenfolge des Texts; eines, das sich nicht zeigen lässt, wird übersprungen |
| `+` `-` `0` `1`, Pfeiltasten, PgUp, PgDn | vergrößern, verkleinern und über das Bild bewegen, wie bei jedem Bild |
| Esc | zurück zum Buch, wo es war |

Im Bericht (`I`) hält Tab auch an der Zeile jedes Bildes, und Enter öffnet es.

- **Nichts wird geladen.** Ein Bild, dessen Adresse im Internet liegt, wird nie angefragt: Der Hinweis sagt `This picture is on the internet: not fetched`, und der Bericht zählt sie (`Images: 12 (2 from outside, not fetched)`). Eine Adresse gilt immer nur als Name eines Teils des Buchs selbst.
- **Woran ein Bild erkannt wird:** an seinen ersten Bytes, nie am Namen oder an dem, was das Buch darüber sagt. Ein Teil, der kein PNG-, JPEG-, GIF-, WebP- oder BMP-Bild ist, wird nicht gezeigt (`Not a picture Xylem reads`): eine SVG-Zeichnung oder ein Bild, das ein Buch mit DRM verschlüsselt hält.
- **Limits:** Ein Teil wird ganz oder gar nicht gelesen, innerhalb des Limits für einen Teil eines Buchs (64 MiB), und innerhalb der Limits von `V` für Bilder dekodiert (64 Millionen Pixel). Es ist jeweils ein Bild im Speicher. Ein FictionBook hält seine Bilder als Text in seiner einen Datei (base64): Die Datei wird für jedes Bild erneut gelesen, und eines jenseits des gelesenen Teils des Buchs wird nicht gezeigt. Ein Mobipocket-Buch hält jedes Bild als Datensatz seiner Datei, die ebenfalls für jedes Bild erneut gelesen wird.
- **Während es gelesen wird,** bleibt das Buch auf dem Bildschirm; Esc bleibt dann im Buch.
- Ein in die Seite selbst geschriebenes Bild (`data:`) bleibt eine Zeile. Ein Buch mit mehr als 10.000 Bildern öffnet nur die ersten 10.000.
- Die Bytes (`H`, `D`) sind die des Buchs, daher werden sie über einem Bild nicht angeboten: zuerst Esc.

**Merken, wo Sie aufgehört haben.** `R` merkt sich das Buch: Wenn Sie es schließen, speichert Xylem das Kapitel und die Zeile, bei der Sie waren, und beim nächsten Mal öffnet sich das Buch dort und sagt `Back at chapter 7 (R forgets this book)`. Die Fußzeile eines gemerkten Buchs beginnt mit `[R]`. Das Buch wird an dem erkannt, was es zu sein angibt (seiner Kennung), und an seiner Größe, nicht an seinem Namen; so wird ein verschobenes oder umbenanntes Buch weiter erkannt, und eine andere Datei mit demselben Namen ist ein anderes Buch. `R` erneut vergisst das Buch und löscht, was davon gespeichert war. Ein Buch, auf dem Sie nie `R` gedrückt haben, hinterlässt nichts.

**Die Lesezeit** wird für die mit `R` gemerkten Bücher gespeichert, wenn Sie sie einschalten (**E** auf Seite 5 der [Konfiguration](configuration.md#lesezeit)). Die Titelseite und der Bericht sagen dann, wie lange Sie das Buch gelesen haben, in wie vielen Sitzungen, wie weit Sie gekommen sind und seit wann; der Bericht listet die Sitzungen auf. Die Fußzeile zeigt die Zeit dieser Sitzung.

**Der Bericht** (`I`) ist das, was die Datei vor dem Text ist: was das Buch über sich sagt (Titel, Autoren, Verlag, Sprache, Datum, Kennung, Themen, Reihe, das Programm, das es erstellt hat) und was es außer seinem Text enthält, denn ein Buch von irgendwoher ist eine Datei von irgendwoher:

- Skripte: `<script>`-Elemente, `onload` und die anderen Ereignisattribute, `javascript:`-Links und die Teile, die ein EPUB als skriptgesteuert angibt. Sie werden nie ausgeführt; ein Reader, der Skripte ausführt, würde es tun;
- was ein Reader beim Öffnen des Buchs von außen laden würde: Bilder, Stylesheets, Schriften und Frames mit einer Adresse im Internet, aufgelistet. Sie zu laden verrät dem, der dort ist, dass das Buch geöffnet wurde, und von wo. Hier wird nichts geladen;
- Formulare, Frames und eingebettete Objekte, gezählt, und die Anzahl der Links nach außen;
- DRM: Ein EPUB mit verschlüsselten Kapiteln sagt, womit (Adobe ADEPT, Readium LCP, Apple FairPlay), und kann nicht gelesen werden. Ein Mobipocket-Buch mit DRM sagt das und zeigt, was es über sich selbst sagt, und nichts von seinem Text. Verschleierte Schriften, üblich in Büchern, die ohne DRM verkauft werden, werden nur gezählt;
- in einem EPUB die Teile, die das Paket auflistet, die die Datei aber nicht hat, die, die sie hat, aber nicht auflistet, und Adressen, die aus dem Paket hinausklettern;
- in einem FB2 die darin eingebetteten Dateien (ihre Anzahl, Typen und Größe), nur dekodiert, wenn `A` eine als Bild öffnet, und eine angegebene Kodierung, die Xylem nicht kennt;
- in einem Mobipocket-Buch die Bilder, die es enthält (ihre Anzahl, Typen und Größe), wie sein Text komprimiert ist, und eine Codepage, die Xylem nicht kennt (der Text wird dann als UTF-8 gelesen).

Danach kommen das Inhaltsverzeichnis als Links (Tab und Enter folgen ihnen) und der ganze Text, mit den Anmerkungen dort, wo das Buch sie hat.

**Einstellungen** (Seite 5 der [Konfiguration](configuration.md)): die Breite der Spalte (oder das ganze Fenster), Absätze eingerückt und aneinander oder getrennt durch eine Leerzeile, Blocksatz, die Lesegeschwindigkeit, mit der die verbleibende Zeit berechnet wird, und die Bilder auf der Seite. Mit eingeschalteten Nerd Fonts (**M** auf Seite 2) sind die Ornamente Blätter, der Fortschrittsbalken wird mit den Symbolen der Schrift gezeichnet, und Fußzeile und Inhaltsverzeichnis bekommen Icons.

**Was gelesen wird.** Ein FB2 wird in der Kodierung gelesen, die es angibt (UTF-8, UTF-16, Windows-1251, KOI8-R und die anderen von `O`), und `T` zeigt sein XML. Ein EPUB ist ein ZIP: Jeder Teil wird nur bis zu einem Limit entpackt (64 MiB je Teil, 256 MiB insgesamt; 4 MiB im Autoview, der `V shows it as a book` sagt, wenn ein Buch größer ist), und ein FB2 wird bis 64 MiB gelesen, und der Bericht sagt, wenn nur der Anfang des Buchs gelesen wurde. Keine DTD wird je gelesen oder geladen, ein XML mit eigenen Entitäten wird abgelehnt, der Text wird nie als Markdown gelesen, und die Adressen in einem Buch gelten nur als Namen seiner eigenen Teile, nie als Pfade auf der Festplatte. Comics und PDFs haben eigene Abschnitte: [Comics](#comics) und [PDF](#pdf).

### Mobipocket

Ein Mobipocket-Buch (`.mobi`, `.azw`, `.prc`: das alte Format des Kindle) öffnet sich wie die anderen Bücher, mit Titelseite, Bericht, Inhaltsverzeichnis, `R` und Lesezeit. Erkannt wird es an seinem Namen und seinen ersten Bytes (eine Palm-Datenbank vom Typ `BOOKMOBI`); eine `.prc`, die ein Palm-Programm ist, bleibt Bytes.

- **Die Kapitel** sind das, was das Buch zwischen seine Seitenumbrüche setzt; ein Seitenumbruch, nach dem nichts kommt, ergibt kein Kapitel. Ein Kapitel heißt nach der Überschrift, mit der es beginnt; sonst nach der Zeile des Inhaltsverzeichnisses, die zu seinem Anfang führt; sonst nach seiner ersten Zeile, wenn sie kurz und hervorgehoben ist (fett, zentriert oder groß), so wie Bücher aus einer Textverarbeitung ihre Titel haben; sonst `Chapter 7`.
- **Das Inhaltsverzeichnis** ist das des Buchs selbst, wenn es sagt, wo es steht: Jede Zeile darin, die ein Link ist, wird ein Eintrag, und eine Liste in einer Liste ist eine Ebene tiefer. Eine Seite mit weniger als drei Links gilt nicht als Inhaltsverzeichnis. Ein Buch ohne solche Seite erhält die Liste seiner Kapitel.
- **Die Links** dieses Formats nennen ein Byte des Texts, keine Stelle mit Namen. Jeder führt zu der Zeile, in der dieses Byte liegt: zur Überschrift, wenn er auf eine zeigt, sonst zu dem Absatz, der dort beginnt.
- **Der Text** wird als Windows-1252 oder UTF-8 gelesen, wie das Buch es angibt, unkomprimiert oder mit PalmDOC-Kompression, bis 64 MiB (4 MiB in Autoview). Es ist HTML alter Art, gelesen wie von einem Browser: Nichts muss geschlossen werden, und nichts darin wird ausgeführt oder geladen.
- **`T`** wechselt zwischen den Seiten und dem Text, wo das Buch in Seiten gezeigt wird; anderswo hat es nichts zu zeigen, da die Datei kein Text ist; `H` zeigt ihre Bytes. `J` (geteilte Absätze verbinden) wird nicht angeboten.

**Nicht gelesen** wird, und das steht auf der Titelseite und im Bericht, zusammen mit dem, was das Buch über sich selbst sagt (Titel, Autor, Verlag):

- ein Buch mit DRM, was auf die meisten gekauften zutrifft;
- ein mit HUFF/CDIC komprimierter Text, den manche für den Verkauf erstellte Bücher verwenden;
- ein Buch, das nur Kindle Format 8 ist (`.azw3`). Eine Datei, die eine alte Kopie und eine in Kindle Format 8 enthält, wird aus der alten Kopie gelesen, und der Bericht sagt das.

**Die Datei ist feindlich**, wie jede andere. Das Format ist nur aus dem bekannt, was Leute beim Zerlegen von Büchern herausgefunden haben, daher wird jede Position und jede Größe, die die Datei angibt, gegen die Datei geprüft, bevor sie verwendet wird: Ein Datensatz, der außerhalb der Datei oder vor der Liste der Datensätze beginnen würde, wird nicht gelesen; was dekomprimiert wird, überschreitet nie die Grenze des Texts, was immer das Buch behauptet; eine Kopie im komprimierten Text reicht nie vor ihren eigenen Datensatz zurück; und das Zeitlimit des Betrachters stoppt ein Buch, das zu lange braucht. Ein Bild ist ein Datensatz nach dem Text und kein anderer, und es wird nur gezeigt, wenn seine ersten Bytes die eines Bilds sind.

## Norton Guides

Ein Norton Guide oder ein Expert-Help-Guide (`.ng`), die Hypertext-Hilfe von DOS und Clipper, öffnet sich Bildschirm für Bildschirm, wie sein Leseprogramm es tat. Eine Datei braucht sowohl den Namen `.ng` als auch die Signatur eines Guides; alles andere öffnet sich wie bisher.

- **Der erste Bildschirm:** der Titel und die Credits des Guides, womit er erstellt wurde, und seine Menüs, jeder Punkt ein Link.
- **Ein Eintrag:** jeweils einer auf dem Bildschirm, unter dem Weg, der zu ihm führt (`Language › Classes › TBrowse`). Ein Listeneintrag zeigt seine Zeilen, jede ein Link; ein Texteintrag zeigt seinen Text im Layout des Guides, dann seine Siehe-auch-Links. Ein Link, der ins Leere zeigt, sagt `(broken link)`.

**Durch den Guide gehen.** Der erste Link eines Bildschirms ist gewählt. **Tab** und **Shift+Tab** wählen den nächsten oder den vorigen; **Enter** geht zu dem Eintrag, zu dem er führt. **]** und **[** gehen zum Eintrag danach und zu dem davor (denen, die der Eintrag nennt, sonst seinen Nachbarn in der Datei). **Backspace** geht zurück, wo Sie waren, über bis zu 1.000 Bildschirme; gibt es nichts, wohin es zurückgehen könnte, geht es nach oben, zu der Liste, unter der der Eintrag steht, und dann zum ersten Bildschirm. Mit eingeschalteter Maus folgt ein Klick auf einen Link ihm, und ein Klick auf `Backspace` in der Fußzeile geht zurück. In einem Guide schließt Enter den Betrachter nie: Das tut Esc. Die Fußzeile sagt, wo Sie sind: `Entry 25 of 59`.

**Suchen.** Eine Suche (`/`) durchsucht den ganzen Guide: Steht auf dem Bildschirm nichts mehr, geht sie der Reihe nach durch die anderen Bildschirme und zeigt den ersten, der es hat. Vom Anfang oder vom Ende aus beginnt sie beim ersten oder beim letzten Bildschirm. Backspace kehrt dorthin zurück, wo die Suche begann.

**Wie er aussieht.** Fett, Unterstrichen und Invers sind die des Terminals. Die DOS-Farben eines Guides werden nicht an das Terminal gesendet: Jede wird zu der Farbe des Themas, die für ihren Farbton steht (Grün, Cyan, Rot, Magenta, Gelb), fett, wenn sie eine helle ist; Text auf farbigem Hintergrund ist invers in dieser Farbe. Die Zeilen eines Menüs und einer Liste sehen so aus, wie der Guide sie schrieb, und die gewählte ist hervorgehoben. Die Zeichen des Guides sind Codepage 437, mit den Symbolen, die DOS für die Bytes 1 bis 31 zeichnete (`☺ ♥ ► ▲`); nichts in einem Guide erreicht das Terminal als Steuerzeichen.

Ein Guide ist ein Geflecht von Offsets, die lügen könnten: Jeder wird gegen die Datei geprüft, jede Anzahl gegen ihren eigenen Datensatz, und die Leerzeichen, zu denen eine Zeile sich ausdehnt, haben ein Limit. Was an einem Guide falsch ist, wird auf seinem ersten Bildschirm unter „Problems in this guide“ aufgelistet, und der Rest wird trotzdem gezeigt. Ein Guide wird ganz gelesen, bis 64 MiB; `H` zeigt die Bytes.

Das Format ist dank Dave Pearson bekannt, der es in den 1990er-Jahren entschlüsselt hat und Norton Guides seitdem lesbar hält: <https://www.davep.org/norton-guides/>. Der Leser von Xylem ist eigener Code, geschrieben nach seiner Beschreibung des Formats; er enthält keinen Code aus seinen Readern.

## Bilder

`V` auf einem PNG-, JPEG-, GIF-, WebP- oder BMP-Bild zeigt das Bild, ganz und in seinen Proportionen, in der Mitte des Bildschirms. Die Kopfzeile nennt das Format, die Größe in Pixeln und die Art der Farbe: `PNG 800 x 600, RGBA`.

In einem Terminal, das Bilder zeichnet, zeichnet das Terminal selbst das Bild, mit den Pixeln des Bildschirms: Ein Diagramm oder ein Bildschirmfoto ist so scharf wie in einem Bildbetrachter, und der Text darin lässt sich lesen. Ein Bild, das größer als der Betrachter ist, wird passend verkleinert; ein kleineres erscheint in seiner eigenen Größe, nie vergrößert. Das funktioniert auch über ssh, denn es zeichnet das Terminal, das vor Ihnen steht.

**Welche Terminals Bilder zeichnen.** Xylem nimmt einen von drei Wegen, den ersten, den das Terminal hat:

| Weg | Terminals | Was er bringt |
|---|---|---|
| Kitty-Protokoll | Kitty, Ghostty, [Noctty](windows.md#bilder-noctty) (Windows) | alle Farben; das Terminal behält das Bild |
| iTerm2-Protokoll | iTerm2, WezTerm, mintty | alle Farben; das Bild wird neu gesendet, wenn es sich ändert |
| Sixel | Windows Terminal ab 1.22, foot, xterm mit `-ti vt340` gestartet, mlterm | 256 Farben je Bild; neu gesendet, wenn es sich ändert |

Das Kitty-Protokoll wird nur in den Terminals seiner Zeile benutzt, erkannt an ihrem `TERM`. Die beiden anderen in jedem Terminal, das auf Xylems Frage sagt, dass es eines hat, gleich wie es heißt: auch ein Terminal, das nicht in der Tabelle steht, kann also Bilder zeichnen. Konsole, Warp und Contour sagen, sie hätten eines, und bleiben bei Halbblöcken: sie hinterlassen Spuren auf dem Bildschirm, wenn das Bild wechselt. In Windows Terminal ist ein Bild bei großer Schrift weniger scharf als in Kitty: das Terminal misst Sixel auf Zellen von 10 mal 20 Pixeln und streckt es auf seine eigenen. `xy --graphics` gibt aus, was das Terminal antwortet und welcher Weg gewählt wurde.

In jedem anderen Terminal, in tmux und im Terminal innerhalb von Xylem wird das Bild mit Halbblockzeichen gezeichnet, zwei Pixel je Zelle. Ein Bildschirm von 200 mal 60 Zellen zeigt dann 200 mal 120 Pixel: genug, um zu erkennen, was das Bild ist, nicht für seine Einzelheiten. Ein Bild, das kleiner als der Bildschirm ist, wächst um ein ganzzahliges Vielfaches, jedes Pixel ein Quadrat.

**Bilder im Betrachter** (**S** auf Seite 2 von F12, `pictures` in der Datei) wählt: `auto` nutzt die Grafik des Terminals, wo es sie hat, `blocks` zeichnet immer Halbblöcke und fragt das Terminal nie, was es kann. Die Informationsseite (`?`) sagt unter Pictures, was in Gebrauch ist und warum. Xylem fragt das Terminal einmal, beim Start, und wartet höchstens eine Sekunde auf die Antwort (ein schnelles Terminal antwortet sofort).

**Den Weg nennen.** In der Datei nimmt `pictures` auch `"kitty"`, `"iterm2"` und `"sixel"`: dieser Weg wird benutzt, was auch immer das Terminal sagt. Das ist für ein Terminal, das einen hat und es nicht sagt: das Terminal von VS Code zeichnet Sixel, sobald `terminal.integrated.enableImages` eingeschaltet ist, und meldet es nicht.

**Feinere Blöcke.** `blocks` in der Datei wählt die Zeichen eines Bildes, das ohne die Grafik des Terminals gezeichnet wird: `"half"` (Vorgabe), `"sextants"` (zwei mal drei Blöckchen je Zelle) oder `"octants"` (zwei mal vier). Die feineren zeigen Formen besser und Farben schlechter, denn eine Zelle hat weiterhin nur zwei Farben: gut für Zeichnungen und Diagramme, nicht für Fotos. Sie brauchen ein Terminal, das diese Zeichen selbst zeichnet (Oktanten: Kitty, Ghostty, foot, GNOME Terminal; Sextanten: auch Alacritty, WezTerm, Windows Terminal 1.25); anderswo kommen sie aus der Schrift, die sie vielleicht nicht hat.

**Komprimiert, wo es sicher ist.** Xylem fragt das Terminal auch nach seinem Namen und seiner Version und richtet sich nach dieser Antwort, nicht nach `TERM`. An Kitty und an Ghostty ab 1.4.0 gehen die Pixel komprimiert (zlib), was über ssh viel weniger wiegt: Ein Bild von 1500 mal 900 Pixeln hat unkomprimiert etwa 7 MiB. Ghostty vor 1.4.0 konnte bei einem komprimierten Bild abstürzen (behoben in 1.4.0), daher bekommt es sie unkomprimiert, ebenso ein Entwicklungs-Build von 1.4.0 oder ein Terminal, das seine Version nicht nennt. Die Informationsseite sagt `compressed`, wenn sie so gehen.

- **Woran ein Bild erkannt wird:** an seinen ersten Bytes, nie am Namen. Ein Bild mit falscher Endung öffnet sich als Bild, und eine `.png`, die keine ist, öffnet sich als das, was sie ist.
- **`+` und `-`** vergrößern und verkleinern das Bild, mit jedem Druck um die Hälfte; `-` hält bei der Größe an, die es ganz zeigt. **`1`** zeigt es in Originalgröße, ein Pixel des Bildes je Pixel des Bildschirms (in Halbblöcken je halbe Zelle); so liest man den Text eines großen Diagramms. **`0`** passt es wieder ganz ein. Die Fußzeile nennt die Größe in Prozent.
- **Die Pfeiltasten** bewegen sich über ein Bild, das nicht hineinpasst, jeweils um ein Viertel dessen, was zu sehen ist, Bild↑ und Bild↓ um fast einen ganzen Bildschirm. An den Rändern halten sie an.
- **Ein großes Bild vergrößert:** Der Betrachter behält von einem Bild, das größer als der Bildschirm ist, eine kleinere Kopie. Beim ersten Vergrößern erscheint die Kopie sofort, währenddessen wird das ganze Bild gelesen und nimmt dann scharf ihren Platz ein. Es bleibt im Speicher, solange der Betrachter offen ist.
- **`H`** zeigt die Bytes, `H` noch einmal den Dump, dann die Textfolgen in der Datei und ein weiteres Mal das Bild. `D` geht zum Dump und zurück. Ein Bild hat keinen Text, daher führt `T` nur von den Bytes zu ihm zurück.
- **Während es gelesen wird:** Das Bild wird im Hintergrund dekodiert, und so lange sind seine Bytes zu sehen (in Autoview ein leerer Rahmen). Alle Tasten funktionieren, und Esc schließt den Betrachter sofort.
- **Animierte GIF und WebP:** nur das erste Einzelbild, und die Kopfzeile sagt es (`frame 1 of 12`).
- **Ein Foto, das mit gedrehter Kamera aufgenommen wurde,** erscheint richtig herum, nach dem, was die Kamera hineingeschrieben hat.
- **Durchsichtige Stellen** zeigen den Bildschirm hinter dem Bild.
- **In einem Archiv oder auf einem entfernten Rechner** funktioniert es genauso.

Das Bild liest Xylem selbst, ohne fremdes Programm. Zum Terminal gehen die Pixel, die Xylem dekodiert hat, nie die Datei oder ihr Pfad. Dekodiert wird es in einem eigenen Prozess (`xy --image-worker`), einem je Bild, mit einer Obergrenze für seinen Speicher; unter Linux ist dieser Prozess eingesperrt wie der des PDFs und öffnet keine Datei, weil ihm die Bytes des Bildes geschickt werden. Was zurückkommt, wird gegen die verlangten Grenzen geprüft. Endet der Prozess schlecht (kein Speicher mehr, angehalten), bleiben die Bytes, und der Hinweis sagt, warum; Esc oder der Cursor auf einer anderen Datei beenden ihn. Zuerst wird die Größe gelesen: Ein Bild mit mehr als 64 Millionen Pixeln oder eine Datei über 256 MiB wird nicht dekodiert, und der Hinweis sagt, warum. Ein Bild, das sich nicht lesen lässt, bleibt bei seinen Bytes. Ein PNG, das wie Text konvertiert wurde (jedes CR LF darin wurde zu LF, wie es ein Git-Checkout oder -Commit mit falschen Attributen tut, oder umgekehrt), wird an seiner Signatur erkannt, die dafür da ist: Der Hinweis sagt es, und der Dateityp in der Liste ebenfalls. Eine solche Datei ist durchgehend beschädigt, und kein Programm liest sie; der Weg zurück ist die Kopie von vor der Konvertierung.

- **Autoview** (F7) zeigt das Bild jeder Bilddatei, über die der Cursor geht, und sein Rahmen nennt Format und Größe. Es dekodiert weniger als `V`: Ein Bild mit mehr als 8 Millionen Pixeln oder eine Datei über 16 MiB zeigt dort ihre Bytes, und der Hinweis sagt, warum; `V` zeigt es.
- **Unter den markierten Dateien** (Ctrl+V) geht die Leertaste zur nächsten Datei, wie `N`, und `P` zur vorigen: In einem Bild gibt es nichts zu suchen, und `+` und `-` sind sein Zoom.

SVG-, HEIC-, AVIF-, TIFF- und Kamera-RAW-Dateien werden nicht gelesen.

## Comics

`V` auf einem Comic (`.cbz`, `.cbr`, `.cb7` oder `.cbt`) liest ihn, wie man einen Comic liest: eine Seite auf einmal oder zwei nebeneinander, Panel für Panel, in Bildschirmbreite, und merkt sich, wo Sie aufgehört haben. In einem Terminal, das Bilder zeichnet, erscheinen die Seiten mit allen Pixeln, in jedem anderen Terminal in Halbblöcken. Was die Datei innen ist, ergibt sich aus ihren ersten Bytes, nicht aus ihrem Namen: Ein `.cbr`, das ein ZIP ist, wird als ZIP gelesen, und ein `.cbz`, das ein RAR ist, als RAR.

| Taste | Funktion |
|---|---|
| Leertaste, Bild↓ | die nächste Seite; auf einer vergrößerten Seite erst nach unten, am Ende zur nächsten; Panel für Panel gelesen, das nächste Panel |
| Bild↑, Rücktaste | die vorige Seite; auf einer vergrößerten Seite erst nach oben; Panel für Panel gelesen, das vorige Panel |
| ← → | die vorige und die nächste Seite, solange die Seite ganz zu sehen ist |
| Pos1, Ende | die erste und die letzte Seite |
| `g` | eine Seite nach ihrer Nummer |
| `]` `[` | das nächste und das vorige Panel, weiter zur nächsten Seite und zurück |
| `2` `4` `6` `8` | die Seite in so viele Teile geteilt, für `]` und `[` |
| `W` | die Seite in Bildschirmbreite |
| `+` `-` `1` | größer, kleiner, ein Pixel der Seite auf ein Pixel des Bildschirms |
| `0` | wieder die ganze Seite |
| Ziehen mit der Maus | dieser Teil der Seite allein, so groß, wie er passt; ein Klick, die ganze Seite |
| `R` | merkt sich, wo die Lektüre endet; noch einmal, vergisst es |
| `I` | der Bericht über den Comic; noch einmal, die Seiten |
| `M` | von rechts nach links lesen (ein Manga); noch einmal, von links nach rechts |
| Esc | schließt |

Die Fußzeile sagt, wo Sie sind: `page 3 of 24`, `pages 4–5 of 24`, `panel 2 of 7`, `part 3 of 6`; die Kopfzeile den Namen der Seite im Comic.

### Die Seiten

- **Die Seiten** sind die Bilder im Comic (JPEG, PNG, GIF, WebP, BMP), in natürlicher Reihenfolge: `seite2` vor `seite10`, Ordner für Ordner, ohne Rücksicht auf Groß- und Kleinschreibung. Versteckte Dateien, `__MACOSX` und `Thumbs.db` bleiben außen vor. Bilder in AVIF, JPEG XL, TIFF oder HEIC werden nicht gelesen, und ein Hinweis sagt, wie viele ausgelassen wurden.
- **Die nächsten drei Seiten werden vorausgelesen**, während Sie die auf dem Bildschirm lesen, und die zwei davor bleiben, sodass eine Seite meist sofort umblättert. Mit der Grafik des Terminals wird eine Seite in voller Größe behalten und im Hintergrund auf Bildschirmgröße gebracht, sodass Umblättern und Vergrößern kein zweites Lesen brauchen; eine Seite mit mehr als 24 Millionen Pixeln wird kleiner behalten. Die behaltenen Seiten belegen höchstens 384 MiB. Esc schließt den Betrachter sofort, was auch gerade gelesen wird.
- **Eine Seite, die nicht gezeigt werden kann** (kein Bild, beschädigt, über 64 MiB), sagt es im Hinweis, und die anderen Seiten werden weiter gelesen.
- **Unter den markierten Dateien** (Ctrl+V) geht die Leertaste nach der letzten Seite zur nächsten Datei.

### In Bildschirmbreite, und der Zoom

Eine ganze Seite in der Höhe eines Terminals hat Buchstaben, die zu klein zum Lesen sind. **`W`** zeigt die Seite in Bildschirmbreite, so wie man einen Comic liest: Die Leertaste geht die Seite hinunter und blättert an ihrem Ende um, und Bild↑ geht hinauf und öffnet die vorige Seite an ihrem Ende. Die Fußzeile sagt `width` und die Größe in Prozent. `W` noch einmal, oder `0`, zeigt die ganze Seite.

**`+`** und **`-`** vergrößern und verkleinern, auch ausgehend von der Breite, und die Pfeile bewegen sich über die Seite. Zoom und Breite bleiben von Seite zu Seite; jede neue Seite öffnet oben.

### Panel für Panel

**`]`** zeigt das nächste Panel allein, so groß, wie es auf den Bildschirm passt, und **`[`** das vorige; nach dem letzten Panel einer Seite kommt das erste der nächsten, und `[` geht ebenso zurück. Die Panels werden an den Stegen zwischen ihnen gefunden, den glatten Papierstreifen, die die Seite durchqueren, und von links nach rechts, von oben nach unten gelesen. Die Fußzeile sagt `panel 2 of 7`. Wenn Sie Panel für Panel lesen, gehen auch **Leertaste** und **Bild↓** zum nächsten Panel, und **Bild↑** und **Rücktaste** zurück, sodass sich der ganze Comic allein mit der Leertaste liest; `0`, `W` oder Ziehen mit der Maus kehren zum Lesen nach Seiten zurück. Ein Klick zeigt die ganze Seite für einen Blick, und `]`, `[` oder die Leertaste machen danach bei dem Panel weiter, bei dem Sie waren.

Eine Seite, deren Zeichnung bis an die Ränder geht oder die keine durchgehenden Stege hat, hat keine gefundenen Panels: Sie erscheint ganz mit einem Hinweis, und das nächste `]` geht weiter. Für solche Seiten gibt es zwei Wege:

- **Ziehen mit der Maus** über die Seite markiert einen Teil, und dieser Teil erscheint allein, ohne etwas von der Seite drumherum, so groß, wie er passt, sofort. Pfeile und Leertaste bewegen sich nur darin. Ein Klick, oder `0`, zeigt wieder die ganze Seite, ebenso das Umblättern. Das geht bei jedem Bild im Betrachter, nicht nur bei Comics.
- **`2`, `4`, `6` und `8`** teilen die Seite in ein Raster aus so vielen gleich großen Teilen: `2` in eine obere und eine untere Hälfte, `4` in 2 mal 2, `6` in 3 Reihen zu 2, `8` in 4 Reihen zu 2. Der erste Teil erscheint sofort, und `]` und `[` gehen Reihe für Reihe, von links nach rechts, durch sie und weiter zur nächsten Seite. Jeder Teil reicht ein wenig in seine Nachbarn, sodass eine am Rand geschnittene Sprechblase im nächsten ganz zu sehen ist. Das Raster bleibt von Seite zu Seite statt der gefundenen Panels, bis `0` die Seite ganz zeigt und die Panels zurückbringt. Die Fußzeile sagt `part 3 of 6`.

Standardmäßig geht `]` direkt vom letzten Panel einer Seite zum ersten der nächsten. **Comics: ] and [ show a new page whole before its panels** (**K** auf Seite 5 von F12, `comic_page_first` in der Datei) zeigt jede neue Seite zuerst ganz, um sie vor dem Lesen zu sehen: Nach dem letzten Panel zeigt `]` die nächste Seite ganz und das nächste `]` ihr erstes Panel, und `[` geht ebenso zurück.

### Zwei Seiten nebeneinander

Wenn der Betrachter breiter als hoch ist, erscheint der Comic wie das aufgeschlagene gedruckte Heft: das Cover allein, dann die Seiten 2 und 3, 4 und 5, die gerade links, denn eine Zeichnung läuft oft über beide. Eine Seite, die breiter als hoch ist (eine Doppelseite), erscheint allein in der Mitte, wie das Cover, und die nächste Seite beginnt wieder ein Paar; ebenso eine Seite, die die `ComicInfo.xml` des Comics als Doppelseite markiert. Die Fußzeile sagt `pages 4–5 of 24`.

- **Leertaste, Bild↑ und die Pfeile** blättern zwei Seiten auf einmal um, und `g` zeigt das Paar mit der Seite.
- **Zoom, `W`, die Maus und das Raster** nehmen die beiden Seiten als ein Bild, und **`]`** geht durch die Panels der linken Seite, dann durch die der rechten. Eine Seite des Paars ohne gefundene Panels zählt als ein Panel, die ganze Seite, sodass `]` sie allein zeigt, bevor es weitergeht; mit einem Raster wird jede Seite geteilt.
- **Ein schmalerer Betrachter** zeigt eine Seite, die, die links war; ein breiterer wieder das Paar, das sie enthält.
- **Welche Seiten zusammengehören**, hängt davon ab, welche Doppelseiten sind: Xylem liest dafür vorab den Anfang jeder Seite. Ein solides 7z erfährt es beim Durchgehen und ein RAR, wenn jede Seite gelesen wird, sodass sich die Paare nach einer Doppelseite ändern können, sobald ihre Größe bekannt ist.

**Two pages side by side in comics** (**J** auf Seite 5 von F12, `reader_spread` in der Datei) schaltet es ab: eine Seite auf einmal, wie groß der Betrachter auch ist.

### Ein Manga, von rechts nach links

Ein Manga wird von rechts nach links gelesen: Die Seiten blättern nach links um, die zuerst gelesene Seite steht im Paar rechts, und die Panels einer Reihe werden von rechts gelesen. Ein Comic, dessen `ComicInfo.xml` das sagt (`Manga` auf `YesAndRightToLeft`), öffnet so; für die vielen, die nichts sagen, liest **`M`** den Comic von rechts nach links, und `M` noch einmal von links nach rechts. Die Fußzeile sagt dann `right to left`.

- **Die Paare** bleiben gleich (das Cover allein, dann 2 und 3), mit der zuerst gelesenen Seite rechts.
- **`]` und `[`, Leertaste und Bild↑** folgen der Leserichtung: von oben nach unten und in einer Reihe von Panels von rechts; bei zwei Seiten zuerst die rechte. Das Raster geht genauso.
- **Die Pfeile kehren sich um:** ← geht zur nächsten Seite und → zur vorigen, denn die Seiten blättern nach links um.
- **Mit `R` behalten:** Bei einem gemerkten Comic wird die mit `M` gewählte Richtung mit seiner Seite behalten und kommt beim nächsten Öffnen zurück. Bei einem nicht gemerkten gilt sie, bis der Comic geschlossen wird.

### Wo Sie aufgehört haben, und der Bericht

**`R`** merkt sich, wo die Lektüre des Comics endet, wie bei einem Buch: Wieder geöffnet, geht er zu dieser Seite zurück (außer Sie haben schon umgeblättert), und `R` vergisst ihn wieder. Mit **Keep the time spent reading** werden auch die Lesezeit und die Sitzungen behalten, und der Comic gilt als zu Ende gelesen, sobald seine letzte Seite erscheint; ein Comic hat keine Wörter, also gibt es keine Geschwindigkeit und keine Restzeit. Ein Comic wird an einem Hash seiner Bytes und seiner Größe erkannt, nie an seinem Namen: verschoben oder umbenannt, ist er derselbe Comic. Sein Name aus seiner `ComicInfo.xml` (die Serie und ihre Nummer, oder der Titel) wird nur mit **Keep the titles of the books** behalten. All das steht in `reading.toml`, bei den Büchern (siehe [E-Books](#e-books)).

**`I`** zeigt statt der Seiten einen Bericht über den Comic, und `I` führt zu ihnen zurück:

- worin der Comic steckt (ZIP, TAR, 7z, solide oder nicht, oder RAR und das Programm, das es liest), wie viele Seiten er hat und was ausgelassen wurde;
- die Seite auf dem Bildschirm, ihr Name im Comic und ihr Format;
- was von der Lektüre behalten wird, und die Lesezeit;
- was seine `ComicInfo.xml` sagt: Titel, Serie und Nummer, Band, Jahr, Autor, Zeichner, Verlag und Seitenzahl. Eine Seitenzahl, die nicht zu den gefundenen Seiten passt, wird angezeigt, ebenso ein Comic, der sagt, dass er von rechts nach links gelesen wird (ein Manga). Der Bericht sagt auch, in welche Richtung der Comic gelesen wird, und warum.

Die Seiten, die `ComicInfo.xml` als Doppelseiten markiert, zählen nur, wenn sie so viele Seiten aufführt, wie der Comic hat, denn ihre Reihenfolge ist die dessen, der sie geschrieben hat. Sie wird wie die Teile eines Buches gelesen: bis 1 MiB, ohne DTD und ohne eigene Entitäten, nur die Felder oben, jedes gekürzt und ohne Steuerzeichen.

### Im Autoview

Autoview zeigt das Cover (die erste Seite), wie es jedes Bild zeigt, innerhalb seiner Grenzen: bis 16 MiB und 8 Millionen Pixel, und nur so weit in die Datei hinein, wie eine Vorschau geht (64 MiB anderer Einträge vor dem Cover, in einem soliden 7z). Ein größeres oder tiefer liegendes Cover sagt `V shows it as a comic`, ebenso ein Comic in RAR: Autoview startet nie das Programm, das ihn liest. Umgeblättert wird nur mit `V`.

### Was gelesen wird, und wie schnell

Ein Comic in ZIP, in TAR oder in einem nicht soliden 7z geht direkt zu jeder Seite. In einem soliden 7z (der Standard von 7-Zip) erreicht man eine Seite nur, indem man die vorigen entpackt, also geht Xylem den Comic einmal vorwärts durch und behält die Seiten, an denen es vorbeikommt, so wie sie in der Datei stehen, bis 256 MiB: Weitergehen ist schnell, ebenso das Zurückgehen zu einer behaltenen Seite, aber ein weiter Sprung nach vorn wartet auf die Seiten davor, und zurück über das Behaltene hinaus liest den Comic noch einmal von vorn. Ein komprimiertes TAR (`.tar.gz` und Ähnliches) wird nicht als Comic gelesen.

Ein Comic wird nur aus einer Datei auf dieser Festplatte gelesen: Einer in einem Archiv oder auf einem entfernten Rechner bittet darum, ihn zuerst hierher zu kopieren, und Autoview zeigt seine Bytes. Wie jede Datei gilt er als feindlich: Nichts wird auf die Festplatte entpackt, die Namen darin sind nur Namen von Einträgen, nie Pfade, jede Seite wird bis 64 MiB gelesen und innerhalb der Grenzen der Bilder des Betrachters dekodiert, und jeder Text, der aus ihm kommt, erreicht den Bildschirm ohne Steuerzeichen.

### Comics in RAR

Viele `.cbz`-Dateien sind innen RAR, und `.cbr`-Dateien fast immer. Xylem liest RAR nicht selbst: Es gibt keinen vertrauenswürdigen RAR-Leser in Rust, und der in C++ wird nicht in Xylem eingebunden. Ein RAR wird nur von einem Programm gelesen, das Sie angeben und das die Befehle von 7-Zip versteht: **Program that reads comics in RAR** (**I** auf Seite 5 von F12, `rar_reader` in der Datei), zum Beispiel `7z`. Standardmäßig ist es leer, und dann läuft kein Programm: Der Betrachter sagt, dass der Comic in RAR ist und wo das Programm anzugeben ist, und zeigt seine Bytes. Das 7-Zip von Debian und Ubuntu liest RAR nur mit dem Paket `7zip-rar` (`sudo apt install 7zip-rar`); ohne es sagt der Hinweis das.

Das Programm läuft in einem eigenen Prozess, ohne Eingabe und mit leerem Passwort, sodass es nie auf Sie wartet. Was es liefert, wird bis zur Grenze einer Seite gelesen, es hat eine Minute für die Antwort, und es wird gestoppt, wenn seine Seite zurückgelassen wird. Die Namen, die es liefert, gelten nur als Namen von Einträgen im Comic.

**Jede Seite startet das Programm erneut**, das das RAR erneut öffnet, und in einem soliden RAR entpackt jede Seite alle vorigen. Die nächsten Seiten werden gelesen, während Sie die auf dem Bildschirm lesen, also wartet das Umblättern der Reihe nach nicht; ein Sprung weit nach vorn schon. Es ist nur hier, weil der Autor Comics sehr mag.

## PDF

`V` auf einem PDF zeigt seine Seiten wie die eines Comics, mit dem, was ein Dokument darüber hinaus braucht: sein Inhaltsverzeichnis, die Bezeichnungen seiner Seiten, seine Links, eine Suche in seinem ganzen Text, den Text allein, und die Seiten gedreht, ohne ihre Ränder oder dunkel. Eine Datei ist ein PDF an ihren ersten Bytes (`%PDF-` in den ersten 1024), welcher Name auch immer. In einem Terminal, das Bilder zeichnet, erscheinen die Seiten mit allen Pixeln; in jedem anderen Terminal ist eine Textseite in Halbblöcken nicht lesbar, also öffnet sich das PDF in seinem Text, und `T` zeigt die Seiten.

| Taste | Was sie tut |
|---|---|
| Space, PgDn | die nächste Seite; auf einer vergrößerten Seite erst nach unten, und an ihrem Ende die nächste |
| PgUp, Backspace | die vorige Seite; auf einer vergrößerten Seite erst nach oben. Direkt nach einem Sprung (das Inhaltsverzeichnis, ein Link, `g`) geht Backspace dorthin zurück, wo Sie waren |
| ← → | die vorige und die nächste Seite, solange die Seite ganz zu sehen ist |
| Home, End | die erste und die letzte Seite |
| `g` | eine Seite nach ihrer Nummer, ihrer Bezeichnung (`iv`, `A-3`) oder einem Anteil des PDFs (`40%`) |
| Tab | das Inhaltsverzeichnis: ↑↓ wählen, Buchstaben filtern die Liste, Enter geht hin, Esc schließt |
| `]` `[` | das nächste und das vorige Kapitel |
| `/` `\` | sucht vorwärts und rückwärts im ganzen PDF |
| `}` `{` | der nächste und der vorige Treffer |
| `T` | der Text des PDFs; noch einmal, die Seiten |
| `W` | die Seite in Bildschirmbreite |
| `+` `-` `1` | größer, kleiner, ein Pixel der Seite auf ein Pixel des Bildschirms |
| `0` | wieder die ganze Seite |
| Ziehen mit der Maus | dieser Teil der Seite allein, so groß, wie er passt; ein Klick, die ganze Seite |
| ein Klick auf einen Link | die Seite, zu der er führt |
| `>` `<` | die Seiten eine Vierteldrehung im Uhrzeigersinn gedreht, und zurück |
| `X` | die weißen Ränder abgeschnitten; noch einmal, die ganze Seite |
| `N` | Nacht: die Farben umgekehrt; noch einmal, wie gedruckt |
| `M` | von rechts nach links lesen; noch einmal, von links nach rechts |
| `R` | merkt sich, wo die Lektüre endet; noch einmal, vergisst es |
| `I` | der Bericht über das PDF; noch einmal, die Seiten |
| Esc | schließt |

Die Fußzeile sagt `page 4 of 320`, oder `page iv (4 of 320)`, wenn die Seite eine andere Bezeichnung als ihre Nummer hat, `pages 4–5 of 320` bei zwei Seiten, und was eingeschaltet ist: `width`, die Größe in Prozent, `turned 90°`, `margins cut`, `night`.

### Die Seiten

- **Jede Seite wird in der Größe gezeichnet, in der sie erscheint**, und die nächsten Seiten werden gezeichnet, während Sie die auf dem Bildschirm lesen, so wie die Seiten eines Comics vorausgelesen werden. Zum Vergrößern wird die Seite ganz mit bis zu 24 Millionen Pixeln gezeichnet, und der Zoom bleibt bis etwa zum Fünffachen der Bildschirmgröße scharf.
- **`>` und `<`** drehen alle Seiten des PDFs um eine Vierteldrehung, zusätzlich zu der Drehung, die die Seite schon hat, für einen Scan, der auf der Seite liegt. Mit `R` wird die Drehung mit der Seite behalten.
- **`X`** schneidet die weißen Ränder jeder Seite ab: Die Seite wird einmal klein gezeichnet, und was nicht weiß ist, mit 2 % drumherum, ist das, was erscheint. Jede Seite wird so geschnitten, wie sie ist, gerade und ungerade Seiten können sich also unterscheiden. Eine leere Seite wird nicht geschnitten.
- **`N`** kehrt die Farben um: Das weiße Papier wird schwarz und die schwarzen Buchstaben hell, und die Bilder kehren sich auch um. Das gilt, bis das PDF geschlossen wird.
- **Zwei Seiten nebeneinander**, `W`, der Zoom und die Maus sind die der Comics (siehe [Zwei Seiten nebeneinander](#zwei-seiten-nebeneinander)). Welche Seiten zusammengehören, sagt das PDF, wenn es das sagt (`/PageLayout`): `TwoPageLeft` und `TwoColumnLeft` paaren sie ab der ersten (1–2, 3–4); die anderen, und ein PDF, das nichts sagt, lassen die erste allein, wie in einem gedruckten Buch. Ein PDF, das sagt, dass es von rechts nach links gelesen wird (`/Direction /R2L`), öffnet sich wie ein Manga, und `M` kehrt es um, wie bei Comics. Ein PDF hat keine Panels und kein Raster: `]` und `[` sind seine Kapitel.

### Inhaltsverzeichnis, Bezeichnungen und Links

- **Tab** zeigt das Inhaltsverzeichnis des PDFs anstelle der Seite, mit dem Eintrag der Seite auf dem Bildschirm markiert. Ein Eintrag, der zu keiner Seite führt, bleibt in der Liste, und Enter darauf tut nichts. Ein PDF ohne Inhaltsverzeichnis sagt `This PDF has no contents`.
- **`]` und `[`** gehen zum nächsten und zum vorigen Eintrag des Inhaltsverzeichnisses, in der Reihenfolge der Seiten, auf jeder Ebene.
- **Die Bezeichnungen** sind die Namen, die ein PDF seinen Seiten gibt: `i`, `ii` für ein Vorwort, `A-1` für einen Anhang. Die Fußzeile zeigt sie, und `g` nimmt sie ohne Rücksicht auf Groß- und Kleinschreibung; von zwei Seiten mit derselben Bezeichnung geht `g` zur ersten.
- **Ein Klick auf einen Link** zu einer Seite des PDFs geht dorthin, und Backspace kommt zurück. Ein Link zu einer Adresse wird nie geöffnet: Die Notiz zeigt die Adresse (`Xylem opens no address`), zum Kopieren vom Bildschirm. Jede andere Aktion (ein Programm starten, JavaScript, ein Formular absenden) wird nie ausgeführt, und die Notiz sagt, was sie ist.

### Die Suche, und der Text

**`/`** und **`\`** durchsuchen das ganze PDF, vorwärts und rückwärts ab der Seite auf dem Bildschirm, mit den Regeln der Suche des Viewers (siehe [Suchen](#suchen)), Zeile für Zeile. Der Text wird von einem eigenen Prozess gelesen, die Seiten blättern also währenddessen weiter; die Notiz sagt `Searching page 120 of 320 (Esc stops)`, und Esc hält an. Ein Treffer wird auf seiner Seite gelb markiert, gedreht und geschnitten wie die Seite, und **`}`** und **`{`** gehen zum nächsten und zum vorigen Treffer. Die Suche endet an der letzten und an der ersten Seite: Sie geht nicht im Kreis. Ein PDF aus gescannten Seiten hat keinen Text und sagt `This PDF has no text (scanned pages?)`.

**`T`** zeigt den Text aller Seiten als ein Dokument, mit einer Zeile `— page iv (4) —` zwischen den Seiten; die Suche und die anderen Texttasten des Viewers funktionieren dort. `T` noch einmal geht zu der Seite zurück, auf der es gedrückt wurde. Der Text kommt aus den Buchstaben, die die Seite zeichnet: Ligaturen werden zu ihren Buchstaben, jeder Leerraum zu einem Leerzeichen, und ein mit Bindestrich am Zeilenende getrenntes Wort bleibt getrennt. Der Text von bis zu 64 MiB Seiten wird behalten; darüber werden die Seiten, die am weitesten von der letzten entfernt sind, bei Bedarf neu gelesen.

### Passwörter

Die meisten sogenannten geschützten PDFs schränken nur Drucken und Kopieren ein und öffnen sich ohne Frage. Eines, das ein Passwort braucht, fragt unten auf dem Bildschirm danach: Was getippt wird, erscheint als Punkte und kommt nicht in den Verlauf der Eingaben. Drei falsche Passwörter, oder Esc, zeigen seine Bytes. Das Passwort wird nur behalten, solange das PDF offen ist, nie auf der Festplatte, auch nicht in `reading.toml`.

### Wo Sie aufgehört haben, und der Bericht

**`R`** merkt sich, wo die Lektüre endet, wie bei einem Comic: die Seite, und die Drehung von `>` und `<`. Ein PDF wird an einem Hash des Anfangs seiner Bytes und seiner Größe erkannt, nie an seinem Namen. Sein Titel, aus dem `/Title` des PDFs selbst, wird nur mit **Keep the titles of the books** behalten.

**`I`** zeigt einen Bericht über das PDF anstelle der Seiten, und `I` noch einmal geht zu ihnen zurück:

- seine Version, seine Seiten, die Größe der ersten in Millimetern und Zoll, die Seite auf dem Bildschirm;
- sein Inhaltsverzeichnis, seine Bezeichnungen, wie seine Seiten zusammengehören und in welcher Richtung es gelesen wird;
- wie viele Seiten keinen Text haben, unter denen, deren Text gelesen wurde (mit `T` oder einer Suche);
- was es über sich sagt: Titel, Autor, Thema, Stichwörter, Ersteller, Produzent, Daten;
- wie es verschlüsselt ist (RC4 oder AES, und wie viele Bits), ob ein Passwort abgefragt wurde, und was sein Eigentümer nicht erlaubt (Drucken, Ändern, Kopieren, Anmerkungen und Formulare);
- was ein PDF tun kann und Xylem nie tut: JavaScript (in seinen Namen, beim Öffnen, in den Aktionen seiner Seiten), zu startende Programme, Dateien darin (mit der Größe, die jede angibt), Formulare (auch XFA), und die Links nach draußen, mit ihren Adressen;
- wie oft die Datei geändert wurde, nachdem sie geschrieben war: Jede Änderung wird ans Ende der Datei angehängt, ein signiertes und danach geändertes PDF zeigt also andere Seiten als die signierten;
- wie der Prozess, der es liest, eingesperrt ist;
- was von der Lektüre behalten wird, und die Lesezeit.

Die Seiten werden für den Bericht höchstens 2 Sekunden lang durchgesehen; danach sagt der Bericht, dass nur die ersten Seiten gesehen wurden.

### Im Autoview

Der Autoview zeigt die erste Seite, klein gezeichnet (höchstens 8 Millionen Pixel), von einem eigenen Prozess, mit 2 Sekunden zum Öffnen des PDFs und 2 weiteren zum Zeichnen. Ein PDF, das ein Passwort braucht, eines, das länger braucht, und eines über 128 MiB zeigen ihre Bytes, mit einer Notiz, die auf `V shows it as a PDF` endet. Die Seiten werden nur mit `V` umgeblättert.

### Was gelesen wird, und die Grenzen

Ein PDF wird von hayro gelesen, einem in Rust geschriebenen Leser, in einem eigenen Prozess (`xy --pdf-worker`), denn ein PDF gilt als feindlich: Seine komprimierten Streams haben keine eigene Grenze, und eine Seite kann zum Zeichnen so lange brauchen, wie sie will.

- **Eingesperrt, unter Linux:** Sobald das PDF geöffnet ist, sperrt sich der Prozess ein, bevor er ein Byte davon liest. Landlock nimmt ihm jedes Recht auf Dateien (und auf neueren Kernels auf das Netz und auf Signale an andere Prozesse), und seccomp lässt nur die Aufrufe durch, die der Leser macht: das PDF und die Anfragen lesen, die Antworten schreiben, Speicher nie ausführbar. Jeder andere Aufruf beendet den Prozess, und die Seite sagt `the reader tried something it may not do, and was stopped`. Der Bericht (`I`) sagt, wie der Leser eingesperrt ist. Hält ein PDF so auf jeder Seite an, lässt `sandbox = false` in der Konfigurationsdatei den Prozess frei (siehe [Konfiguration](configuration.md)).
- **Speicher:** Der Prozess hat 2 GiB. Unter Linux und den BSDs verweigert der Kernel ihm mehr; unter Windows ein Job Object; unter macOS überwacht der Prozess sich selbst und endet darüber.
- **Zeit:** 10 Sekunden zum Öffnen des PDFs und 10 zum Zeichnen einer Seite. Esc schließt den Viewer sofort und hält an, was gerade gezeichnet wird.
- **Wenn der Prozess schlecht endet** (kein Speicher, keine Zeit, ein Fehler), sagt die Seite warum, und die nächste Seite startet ihn neu. Dreimal hintereinander, oder eine Datei, die sich inzwischen geändert hat, und das PDF wird aufgegeben.
- **Die Datei:** bis zu 512 MiB, die der Prozess ganz liest, und bis zu einer Million Seiten. Nur von dieser Festplatte: Ein PDF in einem Archiv oder auf einer entfernten Maschine sagt, es erst hierher zu kopieren, und zeigt seine Bytes.
- **Was vom Prozess zurückkommt**, wird geprüft, bevor es benutzt wird: die Größen der Bilder, die Anzahlen, die Stellen der Links und der Buchstaben. Jeder Text des PDFs (Titel, Bezeichnungen, Adressen, der Text der Seiten) erreicht den Bildschirm ohne Steuerzeichen.
- **Nicht gemacht:** Formulare ausfüllen, Anmerkungen, JavaScript, den Text gescannter Seiten lesen (OCR), und PDFs, die mit einem Verfahren verschlüsselt sind, das hayro nicht liest.

## Ausführbare Dateien

Eine ausführbare Datei, eine Bibliothek oder eine Objektdatei öffnet sich als Bericht, egal wie sie heißt: ELF (Linux, BSD), PE (Windows-`.exe`, `.dll`, `.sys`, auch .NET) und Mach-O (macOS, auch Universal-Binaries mit mehreren Architekturen). Sie wird an ihren ersten Bytes erkannt, nie am Namen. Der Bericht sagt:

- was sie ist (ausführbare Datei, Bibliothek, Objekt, Core-Dump), für welche Maschine, 32 oder 64 Bit, ihren Einsprungpunkt und ihren Interpreter, ihr Subsystem oder ihr Mindestsystem;
- **Schutzmechanismen**, jeweils `yes` oder `no`, mit `⚠`, wo er fehlt: bei ELF PIE, ein Stack, der keinen Code ausführt (NX), RELRO (vollständig oder teilweise), der Stack-Canary, FORTIFY und die Bibliothekspfade (RPATH, RUNPATH: ein relativer oder einer in `/tmp` wird markiert); bei PE ASLR, ASLR mit hoher Entropie, DEP, Control Flow Guard; bei Mach-O PIE und ein ausführbarer Stack;
- **Signatur**: ob es eine gibt und wie groß. Sie wird **nicht geprüft**, und der Bericht sagt das;
- **Anzeichen** für Verstecktes: ein Abschnitt mit hoher Entropie (gepackt oder verschlüsselt), der Name eines Packers (UPX...), Daten nach dem letzten Abschnitt (ein Overlay, in dem Installer und manche Schadsoftware Daten ablegen), ein Abschnitt, der zugleich schreibbar und ausführbar ist, ein Einsprungpunkt außerhalb jedes ausführbaren Abschnitts;
- **Identität**: Build-ID, Debug-Link, UUID, PDB-Pfad, der Compiler, die Go-Version; das Build-Datum einer PE, das der Linker schreibt und das beliebig sein kann;
- die Bibliotheken, die sie braucht, und die Listen der Abschnitte, Segmente, Importe, Exporte und Symbole, mit je bis zu 2.000 Zeilen.

Für den Bericht wird nichts ausgeführt oder geladen: nicht einmal `ldd`, das das Programm in manchen Fällen ausführt. Die Datei liest ein eigener Prozess (`xy --report-worker`), einer je Datei, mit einer Obergrenze für seinen Speicher und unter Linux eingesperrt wie der der Bilder; endet er schlecht, erscheinen die Bytes, und der Hinweis sagt, warum. `H` zeigt die Bytes und kehrt zurück. Eine Datei, die größer als das Leselimit ist, wird nur dort gelesen, wo der Bericht es braucht, höchstens 256 MiB insgesamt; der Autoview berichtet über den gelesenen Anfang und sagt, dass ihm etwas entgehen kann.

## Zertifikate und Schlüssel

Ein Zertifikat, eine Kette oder ein Bündel davon, ein Zertifikatsantrag (CSR), eine Sperrliste (CRL), ein privater oder öffentlicher Schlüssel, ein OpenSSH-Schlüssel, `authorized_keys` und `known_hosts` öffnen sich als Bericht. PEM wird in einer dafür benannten Datei gelesen (`.pem`, `.crt`, `.cer`, `.key`, `.csr`, `.crl`, `.pub`...) oder in einer ohne Endung (`id_ed25519`); DER in einer `.der`, `.cer`, `.crt`, `.crl` oder `.csr`, die ein ganzer DER-Wert ist. Ein PEM-Block in Quellcode oder in einem Dokument lässt diese Datei, wie sie ist.

- **Ein Zertifikat:** Subject und Issuer (und ob es selbstsigniert ist), Seriennummer, Gültigkeit mit den verbleibenden Tagen (abgelaufen, noch nicht gültig oder innerhalb von 30 Tagen ablaufend wird mit `⚠` markiert), öffentlicher Schlüssel (RSA unter 2048 Bit und DSA werden markiert), Signatur (MD5 und SHA-1 werden markiert), Namen (ein Punycode-Name `xn--` wird hervorgehoben), Schlüsselverwendung, erweiterte Schlüsselverwendung, ob es eine CA ist, die Adressen seiner CRL und der Zertifizierungsstellen-Informationen, eine unbekannte kritische Erweiterung (markiert) und sein SHA-256-Fingerabdruck.
- **Mehrere Zertifikate:** Der Bericht sagt, ob sie in der richtigen Reihenfolge sind, jedes vom nächsten ausgestellt, geprüft nur anhand ihrer Namen und Schlüsselkennungen. **Hier wird keine Signatur geprüft**, und der Bericht sagt das.
- **Ein privater Schlüssel:** nur seine Art und Größe (RSA 2048 Bit, EC P-256, PKCS#8 verschlüsselt mit PBES2...) und bei OpenSSH, ob er verschlüsselt ist, und sein Fingerabdruck. Seine Zahlen erscheinen nie im Bericht. Im Autoview zeigt ein privater Schlüssel diesen Bericht, nie seinen Text, damit er nicht auf dem Bildschirm erscheint, nur weil man darüber geht; `T` im Viewer zeigt den Text.
- **Öffentliche Schlüssel, `authorized_keys` und `known_hosts`:** eine Zeile pro Schlüssel, mit Art und Größe, dem SHA-256-Fingerabdruck, wie ihn `ssh-keygen -l` schreibt, und dem Kommentar. Eine Option `command=` wird markiert, da sie ändert, was der Schlüssel erlaubt; ein gehashter Host erscheint als solcher.

Nichts wird geladen: Die Adressen einer CRL oder eines OCSP werden nur gezeigt. Die Blöcke liest ein eigener Prozess (`xy --report-worker`), unter Linux eingesperrt, der die Bytes geschickt bekommt und keine Datei öffnet. Bevor ein Parser einen Block sieht, werden seine Verschachtelung (höchstens 64 Ebenen) und seine Längen geprüft; eine Datei hat höchstens 1.000 Blöcke zu je 64 KiB. PKCS#12 (`.p12`, `.pfx`) und PGP-Schlüssel werden nicht gelesen.

## Torrents

Eine `.torrent`-Datei öffnet sich als Bericht darüber, was sie herunterladen würde: ihr Name, die Gesamtgröße und die Zahl der Dateien, Größe und Zahl ihrer Teile, wann und womit sie erstellt wurde, ihr Kommentar, ihr Info-Hash (der SHA-1 ihres `info`-Teils, der den Torrent gegenüber einem Tracker benennt; bei Version 2 auch der SHA-256), ihre Tracker und Web-Seeds und ihre Dateien mit der Größe jeder einzelnen, bis zu 5.000. **H** zeigt die Bytes.

Nichts wird heruntergeladen, und kein Tracker wird gefragt: die Adressen werden nur gezeigt. Ein Pfad des Torrents, der den Ordner des Downloads verlassen würde (ein Teil, der `..` ist, leer ist oder einen Schrägstrich enthält), wird gezählt, und der Bericht sagt, wie viele es sind, denn ein Programm, das solchen Pfaden vertraut, schreibt anderswohin. Die Datei wird vom Prozess der Berichte gelesen (`xy --report-worker`), unter Linux eingesperrt, ohne Rekursion, mit höchstens 64 Verschachtelungsebenen und Obergrenzen für das, was behalten wird; eine mittendrin abgeschnittene Datei zeigt, was gelesen wurde, und sagt es. Magnet-Links und die Fortsetzungsdateien der einzelnen Programme werden nicht gelesen.

## Linux-Pakete

Ein Debian-Paket (`.deb`, `.udeb`, `.ddeb`), ein RPM (`.rpm`) und ein Arch-Linux-Paket (`.pkg.tar.zst`, `.pkg.tar.xz`, `.pkg.tar.gz`, `.pkg.tar.bz2`) öffnen sich als Bericht, mit **V** und im Autoview. Das Paket wird nur gelesen: Nichts wird installiert, entpackt oder ausgeführt.

- die Zusammenfassung: Name, Version, Architektur, wer es gebaut hat, Größe, Beschreibung, Lizenz und Adresse;
- **Warnings**, oder `Nothing flagged.`, die schweren zuerst: eine Datei mit setuid oder setgid oder die jeder beschreiben kann, ein Name, der mit `..` nach oben ausbricht oder kein UTF-8 ist, ein Link, der das Paket verlässt, eine Gerätedatei, eine Datei an einem Ort, der das Verhalten des Systems ändert (`/etc/sudoers.d`, `/etc/pam.d`, `/etc/ld.so.preload`, die Listen der Paketquellen), Trigger, ein Installationsskript oder eine Metadatendatei, die mehr als einmal vorkommt (es zählt die letzte Kopie, und sie wird gezeigt) oder ein Link ist, und eine Arch-`.INSTALL` außerhalb der Metadaten des Pakets (pacman führt sie aus). Jedes Installationsskript wird ebenfalls aufgeführt. `Nothing flagged.` sagt nur, dass diese Prüfungen nichts gefunden haben: Kein Paket wird als sicher bezeichnet; wurde nur ein Teil des Pakets gelesen, steht dort `Nothing flagged in what was read (see Reading).`;
- **Scripts**: jedes Installationsskript (`postinst`, `%post`, ein `.INSTALL` von Arch...) als Text, bis zu 1 MiB je Skript. Es wird nie ausgeführt;
- **Triggers** und **Relations** (hängt ab von, steht im Konflikt mit, stellt bereit...);
- **Files**: eine Tabelle mit Mode, Owner, Size, Path und Link. `!` markiert eine auffällige Datei und `(config)` eine Konfigurationsdatei;
- die **Signature** (nur RPM): was das Paket darüber sagt. Sie wird **angezeigt und nie geprüft**, und der Bericht sagt das;
- das **Changelog**, wenn das Paket eines hat;
- **Reading**: was gelesen wurde und was nicht.

`H` zeigt die Bytes und kehrt zurück.

**Was V liest.** Der Bericht erscheint sofort. Bei einem `.deb` und einem Arch-Paket werden die Modi und Besitzer der Dateien danach im Hintergrund aus dem Datenteil gelesen, bis zu 60 s und 2 GiB entpackt: Die Kopfzeile sagt, dass gelesen wird, **Esc** bricht ab, und der Bericht sagt, wo es aufgehört hat. Ein RPM hat alles im Header, es gibt also nichts abzuwarten. Der Autoview liest nur den Anfang des Pakets, sagt das und schlägt **V** vor.

Im [Scan](views.md) listet die Kategorie **Packages** ein Paket mit irgendeinem Installationsskript oder einer schweren Warnung. Jeder Schritt des Lesens endet nach 10 s, ein komprimiertes Arch-Paket, das entpackt und dann aufgelistet wird, kann also doppelt so lange brauchen; **Esc** hält es an. Ein Paket in einem Archiv wird in denselben zwei Schritten aus dem Speicher gelesen. Ein Paket, dessen Lesen aufhört, bevor es etwas zeigt, kommt unter **Not analysed**.

## Logs

Ein Log öffnet sich als Text, mit den Farben seiner Stufen, und die Fußzeile zeigt `Log`. Eine Datei ist ein Log nach ihrem Namen (`.log`, `.out`, `.err`, eine rotierte wie `app.log.1` oder `app.log.2.gz`, `syslog`, `messages`, `kern.log`) oder nach ihrem Inhalt: Die meisten ihrer ersten Zeilen beginnen mit Datum und Uhrzeit (`2026-11-16 10:00`, `[2026-11-16 ...` oder syslogs `Nov 16 10:00:00`).

- **Stufen:** Das erste Stufenwort in den ersten 120 Spalten einer Zeile, egal in welcher Schreibung, gibt ihr die Farbe: Fehler (`ERROR`, `ERR`, `FATAL`, `CRIT`, `PANIC`...) in Rot, Warnungen (`WARN`, `WARNING`) in Gelb, `DEBUG` und `TRACE` abgeschwächt. Syslogs `<n>` am Zeilenanfang zählt auch, ebenso die Stufe eines Logs in JSON (`"level":"error"`). Eine Zeile ohne Stufe, etwa ein Stacktrace, übernimmt die der vorigen. `C` schaltet die Farben aus.
- **ANSI-Farben:** Die Farben, die ein Programm in sein Log geschrieben hat (`ESC [31m`), werden als Farben gezeigt, und ihre Sequenzen werden aus dem Text entfernt. Jede andere Sequenz wird verworfen, da sie den Cursor bewegen oder in die Zwischenablage schreiben könnte (OSC 52), und die Kopfzeile zählt sie, etwa `[ANSI: 3 removed]`. `H` zeigt die Bytes weiterhin, wie sie sind, und eine Suche durchsucht den Text ohne die Sequenzen. In einer Datei über 16 MiB, die durch ein Fenster gelesen wird, erscheinen die Sequenzen wie in jedem Text als `·`, und die Farben sind die der Stufen.
- **Verfolgen:** Steht die letzte Zeile auf dem Bildschirm (Ende), kommen neue Zeilen hinzu, sobald das Programm sie schreibt, und der Bildschirm bleibt am Ende; die Kopfzeile zeigt `[FOLLOW]`. Die Datei wird jede halbe Sekunde geprüft, auch auf einer Netzwerkfreigabe. Nach oben gehen oder suchen beendet das Verfolgen; Ende nimmt es wieder auf. Mit einem Filter (`&`) laufen die neuen Zeilen durch ihn. Ist die Datei geschrumpft oder hat sie sich geändert, statt zu wachsen (rotiert oder neu geschrieben), zeigt die Kopfzeile `(the file changed: R reloads)`, und bis R wird nichts gelesen. Ein komprimiertes Log wird nicht verfolgt.

## Patches

Eine `.patch` oder `.diff`, oder jeder Text, der wie eine beginnt (`diff --git`, oder `---`, `+++` und `@@`), öffnet sich als Text mit den Farben eines Patches. Der Git-Diff (Ctrl+D) wird genauso gezeigt. Die Kopfzeile fasst ihn zusammen, etwa `[12 files, +340 −98]`, und die Fußzeile sagt, wo der obere Bildschirmrand steht: `3/12 src/viewer.rs @@ 2/5`.

| Taste | Aktion |
|---|---|
| `]` `[` | nächste oder vorige Datei |
| `}` `{` | nächster oder voriger Hunk |
| `Tab` | die Liste der Dateien, mit `+` und `−` für jede; Buchstaben grenzen sie ein, `Enter` springt zu einer |

Manche Änderungen tun mehr, als Zeilen zu ändern, und gehen beim schnellen Lesen leicht unter. Sie werden rot gezeigt, und die Kopfzeile zählt sie als `to check`:

- eine Datei, die ausführbar wird (`100755`), ein symbolischer Link (`120000`) oder ein Submodul (`160000`);
- ein Pfad, der absolut ist, mit `..` nach oben steigt, in `.git` geht (ein Hook ist Code, den Git ausführt) oder Steuerzeichen, Zeichen der Textrichtung oder unsichtbare Zeichen enthält (ein Name wie `invoice‮fdp.exe` versteckt seine wahre Endung).

Die Kopfzeile zählt außerdem:

- `look unchanged`: eine entfernte und eine hinzugefügte Zeile, die sich nur in Unsichtbarem unterscheiden, etwa Leerzeichen, `\r`, unsichtbaren Zeichen oder ähnlich aussehenden Buchstaben (ein kyrillisches `а` statt eines lateinischen `a`). Das Paar wird gelb gezeigt;
- `hunks with wrong counts`: ein Hunk, dessen `@@`-Zeile nicht zu seinen Zeilen passt. Der Index folgt den Zeilen, die da sind, nie den Zahlen;
- `whitespace`: hinzugefügte Zeilen mit einem Leerzeichen am Ende oder einem Leerzeichen vor einem Tab in der Einrückung, wie `git diff --check` sie meldet.

Eine Serie von `git format-patch` zeigt jede Nachricht mit ihrem Betreff in der Liste. Nichts wird je angewendet. In einer Datei über 16 MiB, die durch ein Fenster gelesen wird, bleiben die Farben, aber es gibt keinen Index: `]`, `}` und Tab sagen das.

## Steuerzeichen für die Schreibrichtung

Manche unsichtbaren Zeichen ändern die Schreibrichtung des Textes und können Code anders aussehen lassen, als er wirklich lautet (Trojan Source, CVE-2021-42574). Der Betrachter versteckt sie nie: Jedes erscheint als rotes `·`, und die Kopfzeile nennt ihre Anzahl.

## Textkodierung

Xylem erkennt die Kodierung selbst, in dieser Reihenfolge: zuerst wird die Datei entpackt, dann wird nach einer BOM gesucht (UTF-8, UTF-16 LE oder BE), dann nach UTF-16 ohne BOM, dann nach UTF-8. Passt nichts davon, ist es alter Text: Xylem rät CP850 (DOS, Westeuropa) oder Windows-1252, indem es die Buchstaben mit Akzent zählt. `.reg`-Dateien von Windows sind UTF-16 und öffnen sich als normaler Text.

**O** zeigt die Datei in der nächsten Kodierung: UTF-8, CP850, Windows-1252, CP437, Windows-1251, KOI8-R, UTF-16 LE, UTF-16 BE und wieder UTF-8. Die Fußzeile sagt, welche, und die Kopfzeile zeigt den Namen, wenn es nicht UTF-8 ist. Wählen Sie UTF-16 bei einer Datei, die in Hex geöffnet wurde, wechselt sie zu Text. Ihre Wahl bleibt, wenn Sie die Datei bearbeiten und zurückkehren.

Um für alte Textdateien immer eine feste Kodierung statt der Vermutung zu nutzen, setzen Sie `legacy_charset` auf `cp850`, `cp1252` oder `cp437` (**K** auf Seite 2 der [Konfiguration](configuration.md)). Standard ist `auto`.

## Der Dateninspektor

Im Hex-Modus schaltet `I` den Dateninspektor ein: ein Kasten, der sagt, was die Bytes an einem Cursor als Zahlen und als Datumsangaben sind, also das, was ein Hex-Dump dem Kopfrechnen überlässt. Noch einmal `I` oder Esc schaltet ihn aus.

Der Cursor beginnt beim ersten Byte auf dem Bildschirm und ist in seinen zwei Ziffern und in seinem Zeichen rechts markiert. Die Pfeiltasten bewegen ihn um ein Byte und um eine Zeile, PgUp und PgDn um einen Bildschirm, Home und End an die Enden der Datei; jede andere Taste tut, was sie im Hex-Modus tut. Bewegt sich die Ansicht ohne ihn (das Mausrad, eine Suche, ein Sprung zu einem Offset), kommt der Cursor mit, in derselben Spalte.

Der Titel des Kastens ist der Offset des Cursors, hexadezimal und dezimal. Jede Zeile ist eine Lesart der Bytes, die dort beginnen, in Little-Endian- und in Big-Endian-Reihenfolge:

| Zeile | Was sie liest |
|---|---|
| `8 bits` | das Byte: dezimal (und mit Vorzeichen, wenn negativ), hexadezimal, binär und sein Zeichen, wenn es druckbares ASCII ist |
| `16 bits`, `32 bits` | eine ganze Zahl, und ihr Wert mit Vorzeichen, wenn er negativ ist |
| `64 bits`, `64 signed` | dieselben acht Bytes, ohne und mit Vorzeichen |
| `Float 32`, `Float 64` | eine Gleitkommazahl |
| `Unix time 32` | Sekunden seit 1970 |
| `Unix time 64` | Sekunden seit 1970, oder Millisekunden (`(ms)`), wenn die Sekunden kein Datum ergeben |
| `FILETIME` | ein Datum von Windows: Abschnitte von 100 ns seit 1601 |

Datumsangaben stehen in UTC und nur von 1601 bis 9999: Jeder andere Wert zeigt `—`, wie auch ein Wert, vor dessen letztem Byte die Datei endet. Der Kasten steht unten über den Bytes und wechselt nach oben, wenn der Cursor unten ist; ein Bildschirm, der zu klein für ihn ist, zeigt ihn nicht.

## Der Text in einer Binärdatei

In einer Datei, die kein Text ist (ein Programm, ein Bild, eine Datenbank, ein Office-Dokument, eine Datei unbekannter Art), zeigt `H` nach dem Dump nur die Textfolgen, die sich zwischen ihren Bytes finden, wie der Befehl `strings`, und der Rahmen sagt `STRINGS`. Dort lassen sich eine Version, ein Pfad, eine Adresse, eine Meldung oder ein Name lesen, die in einem Programm stecken, ohne es auszuführen.

```
000003ab   /lib64/ld-linux-x86-64.so.2
000020c1   __gmon_start__
0004a310 w Could not open the file
```

Jede Zeile ist eine Folge von 4 oder mehr Zeichen und der Offset, hexadezimal, an dem sie in der Datei beginnt. Eine Folge ist Text mit einem Byte pro Zeichen oder UTF-8, Text mit Akzenten erscheint also; ein `w` kennzeichnet eine Folge in UTF-16, zwei Bytes pro Zeichen, wie Windows-Programme ihre Texte ablegen. Eine Folge mit mehr als 100 Zeichen geht in der nächsten Zeile weiter, mit eigenem Offset.

- **`F`, `B`, `/`** durchsuchen die Folgen, und `Space` geht zur nächsten gefundenen.
- **`g`** fragt nach einem Offset und geht zu der Folge, die ihn enthält, oder zur ersten danach.
- **`H`** geht zurück zu der Ansicht, in der sich die Datei geöffnet hat; von dort zeigt `H` Hex am Offset der Folge, die oben stand, um die Bytes um sie herum zu sehen. `D` geht zum Dump.

Eine Textdatei hat diesen Schritt in `H` nicht: ihre Folgen wären der Text selbst.

Nichts in der Datei wird interpretiert: die Bytes werden nur betrachtet. Steuerzeichen und Zeichen, die die Schreibrichtung ändern, beenden eine Folge und werden nie gezeigt. Höchstens die ersten 64 MiB der Datei werden betrachtet, innerhalb der Zeit, die der Betrachter für eine Datei hat, und bis zu 500.000 Folgen werden behalten; wenn es vor dem Ende aufhört, sagt der Hinweis, wie viel betrachtet wurde.

## Große Dateien

Mit **V** wird eine Datei auf der Festplatte, die größer als 16 MiB ist, nicht geladen: Der Betrachter behält die Zeilen in der Nähe des Bildschirms, etwa 2.000, und liest die übrigen aus der Datei, während er weiterläuft, ohne den Bildschirm aufzuhalten. Eine noch nicht gelesene Zeile erscheint kurz als `…`. So hat die Datei keine Größengrenze, und der belegte Speicher wächst nicht mit ihr.

- **Die Zeilen werden im Hintergrund gezählt.** Die Fußzeile zeigt `Line 1 of 1,234,567+ (counting…)` und dann die Gesamtzahl. **End** und **g** gehen zu jeder schon gezählten Zeile. Esc hält die Zählung an, und das Gezählte bleibt.
- **Die Suche** (`F`, `B`, `/`, `\`, Space) läuft im Hintergrund durch die Datei: Die Fußzeile zeigt `Searching... line 1,200,000 (Esc stops)`, und der Bildschirm springt zum Treffer, sobald er gefunden ist.
- **Der Zeilenfilter** (`&`) läuft im Hintergrund durch die ganze Datei, und die Zeilen erscheinen, sobald sie gefunden werden, bis zu 1.000.000. Esc hält ihn an und behält das Gefundene.
- **Hex** (`H`) liest die Bytes dort, wo der Bildschirm steht, und auch seine Suche läuft durch die Datei.
- **Eine andere Kodierung** (`O`) liest die Zeilen neu; bei UTF-16 werden sie neu gezählt, weil eine Zeile an anderer Stelle endet.
- **Keine Syntaxfarben und kein gerendertes Markdown**: Beide lesen einen Text von Anfang an.
- **Eine Zeile über 1 MiB** wird auf dem Bildschirm gekürzt und endet mit `…`; Hex zeigt sie ganz.
- **Ändert sich die Datei**, während sie offen ist, zeigt die Kopfzeile `(the file changed: R reloads)`, und **R** liest sie neu und kehrt zur vorherigen Zeile zurück.
- **Ein Batch** (`Ctrl+B`) über den Text liest die Datei weiterhin in den Speicher, bis zum Größenlimit unten, und sagt es, wenn das nicht die ganze Datei ist.

Um eine Zeile zu erreichen, merkt sich der Betrachter, wo jede 256. Zeile beginnt, etwa 8 Bytes je 256 Zeilen, nur im Speicher. Die Textrichtungszeichen werden zusammen mit den Zeilen über die ganze Datei gezählt (in UTF-8), und die Kopfzeile zeigt, wie viele bisher gefunden wurden.

Eine komprimierte Datei, ein Eintrag eines Archivs, eine Datei auf einem entfernten Rechner und Autoview werden nicht so gelesen: Darin lässt sich nicht springen, daher gilt für sie das Größenlimit unten.

## Größenlimit

In diesen Fällen und bei Dateien bis 16 MiB liest der Betrachter von einer zu großen Datei nur den Anfang, und die Kopfzeile zeigt `(showing first N MiB)`. Wie viel er liest, bestimmt die Option `viewer_max_size` (**L** auf Seite 2 der [Konfiguration](configuration.md)): `auto`, `16`, `64`, `256` oder `1024` (MiB). Bei `auto`, dem Standard, beträgt das Limit 1/32 des Arbeitsspeichers des Rechners, nie weniger als 16 MiB und nie mehr als 256 MiB (16 MiB, wenn sich der Arbeitsspeicher nicht auslesen lässt). Die Konfigurationsseite zeigt den verwendeten Wert, zum Beispiel `auto (256 MiB)`.

Zwei Fälle folgen dieser Regel nicht. Autoview liest immer 1 MiB. Eine Datei auf einem entfernten Rechner (SFTP) wird höchstens bis 16 MiB gelesen, weil Esc dieses Lesen nicht abbrechen kann.

Ein größeres Limit kostet Speicher und Zeit: Mit `1024` belegt ein komprimierter Text, der sich auf diese Größe entpackt, etwa 2 GiB RAM. Sehr kurze Zeilen kosten mehr als ihre Bytes, weil jede Zeile eigene Verwaltungsdaten hat, und dasselbe gilt für Tabulatoren und versteckte Steuerzeichen für die Schreibrichtung: Der Betrachter hält Zeilen bis etwa zum Doppelten des Größenlimits im Speicher, danach steht in der Kopfzeile `(showing first N lines)`. Ein Log mit gewöhnlichen Zeilen (etwa 100 Bytes) wird dadurch nie abgeschnitten.

## Komprimierte Dateien

Dateien mit der Endung `.gz`, `.xz`, `.zst` oder `.bz2` werden entpackt als Text geöffnet. Xylem prüft die ersten Bytes der Datei, nicht den Namen, und öffnet nur eine Ebene: Eine `.gz`-Datei in einer `.gz`-Datei bleibt komprimiert. Die Kopfzeile zeigt `gzip → N bytes` (das Format und die Größe nach dem Entpacken).

Das Entpacken hat Grenzen. Der Betrachter liest bis zum Größenlimit, braucht höchstens 3 s und nutzt höchstens 64 MiB Speicher für das xz-Wörterbuch oder das zstd-Fenster. In Autoview gelten 1 MiB, 100 ms und 16 MiB. Wird die Ausgabe- oder die Zeitgrenze erreicht, steht in der Kopfzeile `(showing first N bytes decompressed)`. Ein Hinweis sagt, was passiert ist:

- `decompression stopped after 3 s` (100 ms in Autoview)
- `compressed data truncated or corrupt` (komprimierte Daten abgeschnitten oder beschädigt)
- `needs more than 64 MiB of memory to decompress` (16 MiB in Autoview, mit ` (V to view)`, wenn die 64 MiB von V reichen können)

Der Hinweis verschwindet beim ersten Tastendruck, die Kopfzeile behält das Problem aber: `(truncated or corrupt)`, `(incomplete: …)`, wenn die Speichergrenze das Entpacken mittendrin gestoppt hat, oder `(not decompressed: …)`, wenn nichts entpackt werden konnte (dann erscheinen die Rohbytes in Hex).

Autoview zeigt den Hinweis in seinem Titel. Im Hex-Modus (`H`) sehen Sie die entpackten Bytes. Die Farben richten sich nach dem Namen ohne die Kompressionsendung: `app.rs.gz` wird wie Rust gefärbt.

Bei einer `.tar.gz` (oder `.tar.xz` ...) lautet der Hinweis `TAR archive: Alt+F5 opens it as a folder` (Alt+F5 öffnet sie als Ordner).

Um die rohen komprimierten Bytes zu sehen, schalten Sie `viewer_decompress` aus (**J** auf Seite 2 der [Konfiguration](configuration.md)).

## Tabellenmodus

Tabellenkalkulationen, CSV, DBF, SQLite und Parquet öffnen sich als Raster, mit einem SQL-Filter: siehe [Tabellen](tables.md).

Siehe auch: [markierte Dateien durchsuchen](search.md).
