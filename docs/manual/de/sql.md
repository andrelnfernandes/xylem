# Dateien finden: seeK

**K** (seeK) findet Dateien über das, was Xylem von jeder einzelnen weiß (Name, Endung, Größe, Daten, Berechtigungen, Typ), und über den Text darin und zeigt sie im Dateifenster, wo jeder Befehl auf sie wirkt: kopieren, verschieben, löschen, umbenennen, Batch. **Ctrl+K** sucht unter den markierten Dateien. Die [Filespec](filespec.md) (**F**) bleibt der schnelle Filter nach Name, Datum und Größe. Um über Teile des Namens zu einer Datei oder einem Ordner zu gehen, siehe [Unscharfe Suche](fuzzy.md); alle Wege, etwas zu finden, beschreibt [Dateien und Ordner finden](finding.md).

## Das Feld

**K** öffnet ein Feld über dem Bildschirm. Von oben nach unten hat jede Zeile eine Aufgabe:

| Zeile | Was sie sagt |
|---|---|
| Where | die fünf Orte zum Suchen, der durchsuchte markiert, und darunter der Ordner und wie viele Dateien er hat |
| Text | wer für den Text der Dateien antwortet: der Index, die von der Platte gelesenen Dateien oder niemand, wenn die Bedingung keinen Text braucht |
| (die Mitte) | die Ergebnisse beim Tippen; ohne Eingabe Beispiele; mit Ctrl+F [das Formular](#das-formular-ctrlf) |
| die Zeile | das Getippte, nach der Art, wie es gelesen wird: `Words ▸`, `SQL ▸` oder `SELECT ▸` |
| ↳ | wie die Zeile gelesen wird, in einfachen Worten, oder was daran falsch ist |
| die Tasten | jedes Mal dieselben Tasten, für das Getippte |

Was getippt wird, wird auf eine von drei Arten gelesen:

| Getippt | Gelesen als | Was es findet |
|---|---|---|
| `rechnung märz` | Wörter | die Dateien, die jedes Wort in ihrem Namen oder am Anfang eines Wortes ihres Textes haben |
| `ext = 'pdf' AND size > 1000000` | eine SQL-Bedingung | die Dateien, die sie erfüllen: siehe [die Spalten](#eine-sql-bedingung) |
| `SELECT ext, count(*) FROM files GROUP BY ext` | eine ganze Abfrage | eine Tabelle im Betrachter: siehe [unten](#eine-ganze-abfrage-select) |

Ein Text ist eine Bedingung, wenn er `=`, `<`, `>`, `!`, eine Klammer oder einen Text in Anführungszeichen enthält oder nur aus Spaltennamen und Wörtern von SQL besteht (`NOT tagged`). Alles andere sind Wörter, also sind `o'brien` und `name` Wörter.

Die Ergebnisse erscheinen beim Tippen, mit ihrem Ordner (vom durchsuchten Ordner aus), dem Datum und, wenn der Text gelesen wurde, der ersten Zeile, in der die Wörter stehen. **Enter** zeigt sie im Dateifenster, in der Ansicht des durchsuchten Ortes (siehe unten), mit dem Cursor auf dem gewählten Ergebnis; nichts wird markiert. **Ctrl+T** in der Liste markiert dann alle.

Der Titel des Dateifensters beginnt dann mit `seeK:`, dem Getippten und dem Ort der Suche (`seeK: invoice · in ~/docs and subfolders (12)`), und eine Spalte gibt den Ordner jeder Datei an. Sein unterer Rand sagt, was als Nächstes kommt: **Esc** kehrt zum Ordner zurück, ohne die Suche, mit dem Baum auf dem Ordner der Datei, auf der der Cursor stand; **K** öffnet das Feld wieder mit derselben Suche, wie ausgewählt: Ein getippter Buchstabe tritt an ihre Stelle, ein Pfeil behält sie, um sie zu ändern, Backspace löscht sie (und **Enter** ohne Eingabe zeigt wieder die ganze Liste).

### Wo gesucht wird

Die Zeile **Where** zeigt die fünf Orte nebeneinander, den durchsuchten markiert, und darunter den Ordner und wie viele Dateien er hat. **Tab** geht zum nächsten Ort, Shift+Tab zum vorigen; auf einem schmalen Bildschirm zeigt die Zeile nur den durchsuchten Ort und wohin Tab geht. **F2** wählt einen anderen Ordner in einem Baum, wie bei den Indizes: Das Feld sucht dann in ihm und seinen Unterordnern (oder nur in ihm, wenn es auf „this folder“ stand). Ein Ordner außerhalb des Baums des Fensters muss zuerst eingelesen werden.

| Ort | Die betrachteten Dateien | Enter zeigt sie in |
|---|---|---|
| tagged | die markierten Dateien von allem Eingelesenen (der Ort von **Ctrl+K**) | Showall |
| the list | die Dateien der Liste, wie das Fenster sie zeigt: Ordner, Branch oder Showall | derselben Ansicht |
| this folder | die Dateien des Ordners, ohne seine Unterordner | dem Ordner |
| folder and subfolders | der Ordner und jeder Unterordner darunter (der Ort von **K**) | Branch |
| the whole disk | jeder Ordner der Platte, auf der der Ordner liegt, von ihrer Spitze an, eingelesen oder nicht | Showall |

Der Ordner ist der unter dem Baum-Cursor oder, wenn das Fenster einen zeigt, die Spitze des Branch. Unterordner, die noch nicht eingelesen sind, werden von der Platte gelesen, wenn das Feld zum ersten Mal in ihnen sucht, wie **B** sie liest. Versteckte Dateien und die Filespec zählen wie in der Liste: Eine Datei, die die Liste nicht zeigen würde, wird nicht betrachtet.

### Die ganze Platte

Die Spitze ist `C:\` unter Windows und sonst der Ordner, in dem das Dateisystem des Ordners eingehängt ist (`/` oder `/home`, wenn es eine eigene Platte ist). Das Feld liest von dort aus jeden Ordner im Hintergrund, ohne sie im Baum einzulesen, und geht weder in eine andere Platte, die darin eingehängt ist, noch in versteckte Ordner, solange versteckte Dateien nicht gezeigt werden; es folgt keinem symbolischen Link. Die Zeile unten zählt die gelesenen Ordner und Dateien, und **Esc** hält es an und behält, was gefunden wurde. Ordner, die nicht gelesen werden können (keine Berechtigung), werden gezählt und genannt, wenn nichts gefunden wird.

Eine Bedingung über den Text und Wörter lesen die Dateien der ganzen Platte: Das Feld fragt vorher. **Enter** mit den Ergebnissen liest nur die Ordner ein, in denen sie liegen, und zeigt sie in Showall. Liegen einige außerhalb des Baums des Fensters, fragt es vorher, und die Spitze der Platte wird zum Baum des Fensters, wie bei **L** mit einem Pfad außerhalb des Baums: Das Eingelesene wird verworfen, die Markierungen eingeschlossen.

Die ganze Platte gilt nur für Ordner dieses Rechners: nicht auf einem anderen Rechner, in einem Archiv oder auf einem Cloud-Mount.

Mit einem [Katalog der Platte](#ein-katalog-der-platte), mit Alt+N im Feld erstellt, sucht das Feld zuerst im Katalog, und seine Ergebnisse kommen in Sekunden; danach durchläuft es die Platte wie oben und bringt die Antwort auf den neuesten Stand. Die Zeile unten sagt, welches der beiden es gerade tut.

### Wörter

Jedes Wort muss im Namen der Datei stehen, an beliebiger Stelle, oder am Anfang eines Wortes ihres Textes: `rechnung` findet `Rechnung-03.pdf` und eine Datei, in der `Rechnungen` steht, aber keine, in der nur `Abrechnung` steht. Groß- und Kleinschreibung und Akzente zählen nicht: `acao` findet `Ação`. Alle Wörter müssen gefunden werden, jedes im Namen oder im Text, in beliebiger Reihenfolge.

### Die Dateien lesen

Das Feld liest den Text der Dateien von selbst, wenn das Getippte es braucht, sobald das Tippen aufhört: Die Zeile **Text** zeigt, wie viele Dateien es gelesen hat, und **Esc** hält es an und behält, was gefunden wurde. **Enter** während des Lesens zeigt die Ergebnisse im Dateifenster, wenn es endet. Gelesen werden nur die Dateien, die der Rest der Bedingung offen lässt: bei `ext = 'md' AND content LIKE '%x%'` nur die `.md`-Dateien. Ein Zweig mit einem [Index](#ein-index) antwortet für Wörter, ohne zu lesen.

Die Zeile **Text** sagt, wer antwortet, mit einem Zeichen davor:

| Zeichen | |
|---|---|
| ● | der Index hat für jede Datei geantwortet, oder nichts musste gelesen werden |
| ◐ | der Index hat für einige Dateien geantwortet; die anderen wurden gelesen, und die Zeile sagt, wo die meisten von ihnen liegen (`most in target/`, ein Ordner, den der Index auslässt) |
| ○ | hier gibt es keinen Index: jede Datei wurde gelesen; **Alt+W** indiziert den Ordner |
| ◷ | der Index wird abgefragt; das Tippen geht weiter |
| ■ | das Lesen wurde mit Esc angehalten; Enter liest den Rest |

Ohne Eingabe sagt sie, welcher Index für Wörter antworten würde, oder dass es keinen gibt und Alt+W einen erstellt; bei einer Bedingung, die keinen Text braucht, dass Namen, Daten und Größen sofort antworten.

Es fragt vorher, in derselben Zeile (`Enter reads the text of 1,234 files (2.3 GiB); Esc does not`), wenn die zu lesenden Dateien zusammen mehr als 2 GiB ausmachen, auf einem anderen Rechner, wo sie über SSH heruntergeladen werden, und auf der ganzen Platte. Das Tippen geht weiter, während es fragt. Auf einem Cloud-Mount wird der Text nicht gelesen: Jede Datei müsste heruntergeladen werden.

Manche Dateien werden nicht gelesen: Binärdateien (ein Nullbyte in den ersten 8 KiB, außer die Datei ist UTF-16-Text), symbolische Links (sie werden nicht verfolgt), Dateien über 256 MiB und solche, die nicht gelesen werden konnten. Eine nicht gelesene Datei ist nie ein Ergebnis, auch nicht von `NOT`.

### Wenn nichts gefunden wird

Das Feld bleibt offen und sagt, was die Dateien ferngehalten haben kann:

- welchen Teil einer Bedingung keine Datei erfüllt (`No file here meets: ext = 'exe'`), und bei einer auf `ext` die vorhandenen Endungen, die häufigste zuerst;
- wie viele Dateien nicht gelesen wurden und warum (binär, über 256 MiB, Links, unlesbar);
- bei Wörtern, wie sie gesucht werden;
- die versteckten Dateien und die, die die Filespec aus der Liste ausschließt;
- dass nur in diesem Ordner, in der Liste oder unter den markierten Dateien gesucht wurde, wenn **Tab** weiter suchen würde;
- eine Bedingung, die es nicht lesen kann, mit dem, was falsch ist, oder den vorhandenen Spalten.

### Tasten im Feld

| Taste | |
|---|---|
| Enter | zeigt die Ergebnisse im Dateifenster; ohne Eingabe wieder die ganze Liste; ein `SELECT` öffnet seine Tabelle |
| Tab, Shift+Tab | der nächste Ort zum Suchen oder der davor |
| F2 | ein anderer Ordner zum Suchen, in einem Baum gewählt |
| Ctrl+F | [das Formular](#das-formular-ctrlf), das die Bedingung schreibt; Ctrl+F noch einmal kehrt zur Zeile zurück |
| ↑ ↓ PgUp PgDn, Ctrl+Home, Ctrl+End | bewegen sich unter den Ergebnissen |
| ↑ auf dem ersten Ergebnis | die Suchen von vorher als Liste: ↑ ↓ wählen, Tippen filtert, Enter setzt eine in die Zeile, Del vergisst sie, Esc schließt die Liste |
| Ctrl+V | öffnet das Ergebnis im Betrachter, an der gefundenen Zeile |
| Ctrl+T | markiert das Ergebnis oder hebt die Markierung auf |
| Alt+N | die [Indizes](#ein-index): erstellen, aktualisieren oder löschen |
| Alt+W | indiziert die Wörter des Ordners, auf dem Bildschirm der Indizes; Esc kehrt zum Feld zurück |
| Esc | hält das Lesen an; sonst schließt es das Feld |
| F1 | diese Seite |

### Das Formular (Ctrl+F)

**Ctrl+F** im Feld zeigt in seiner Mitte ein Formular, ein Eingabefeld pro Zeile, daneben, was jedes nimmt. Was ausgefüllt wird, wird sofort zur Zeile des Feldes, sodass das Feld sucht wie beim Tippen, und die Zeile zeigt, ganz, die geschriebene Bedingung: Das Formular ist auch ein Weg zu lernen, wie jedes Ding in SQL gesagt wird.

| Eingabefeld | Nimmt | Schreibt |
|---|---|---|
| Words | Wörter, wie im Feld getippt | `(name ILIKE '%invoice%' OR words('invoice*'))` für jedes Wort |
| Name has | einen Teil des Namens oder ein Muster mit `*` und `?` | `name ILIKE '%report%'`, `name ILIKE 'report%.pdf'` |
| Text has | Wörter des Textes, jedes über seinen Anfang | `words('contract* 2026*')` |
| Type | Endungen, mit oder ohne Punkt | `ext = 'pdf'`, `ext IN ('pdf', 'docx')` |
| Size | eine Größe, nach `>`, `<`, `>=`, `<=` (`>=`, wenn keins davor steht), oder einen Bereich `1M..5M`; k, M, G und T zählen mit 1024 | `size > 1048576`, `(size >= 1048576 AND size <= 5242880)` |
| Modified | `today`, `yesterday`, `week`, `month`, `year`, eine Zahl von Tagen, ein Jahr, einen Monat oder einen Tag (`2026`, `2026-03`, `2026-03-31`: dieser Zeitraum), nach `>=` oder `<` (seit, vor), oder einen Bereich `2026-01-01..2026-03-31` | `age_days <= 7`, `(modified >= '2026-03-01' AND modified < '2026-04-01')` |
| More (SQL) | jede Bedingung, wie im Feld | sie selbst, in Klammern, wenn sie ein OR hat |

Ist nur Words ausgefüllt, ist die Zeile diese Wörter, als Wörter gelesen. **↑ ↓** wechseln zwischen den Eingabefeldern; **Enter** zeigt die Ergebnisse im Dateifenster; **Tab** ändert weiterhin den Ort; **Esc** oder **Ctrl+F** kehrt zur Zeile zurück, mit dem, was das Formular geschrieben hat. Ein Eingabefeld, das nicht gelesen werden kann (eine Größe `big`), wird rot gemeldet, und die Zeile behält, was sie hatte.

Das Formular öffnet sich mit dem Getippten: Wörter kommen in Words, und jeder Teil einer Bedingung, den das Formular hätte schreiben können, kommt in sein Eingabefeld zurück; jeder andere Teil kommt in More, sodass nichts verloren geht. Eine ganze Abfrage (`SELECT`) hat kein Formular.

## Eine SQL-Bedingung

Eine Bedingung wird wie der `WHERE`-Teil einer SQL-Abfrage geschrieben. Einige zum Ändern:

```sql
ext = 'jpg' AND size > 10000000
ext IN ('md', 'txt') AND age_days < 7
name LIKE 'bericht%' AND depth >= 2
ext IN ('md', 'txt') AND content LIKE '%rechnung%'
```

Jede Datei entspricht einer Zeile mit folgenden Spalten:

| Spalte | Bedeutung |
|---|---|
| `name` | der Dateiname mit Erweiterung |
| `ext` | die Dateiendung in Kleinbuchstaben ohne Punkt (`''`, wenn keine vorhanden) |
| `path`, `dir` | der vollständige Pfad der Datei bzw. ihres Verzeichnisses |
| `depth` | wie viele Verzeichnisebenen unterhalb der Baumwurzel sich die Datei befindet |
| `size`, `disk` | die Dateigröße in Bytes und der belegte Speicherplatz auf dem Datenträger |
| `modified` | Datum der letzten Änderung, Ortszeit, im Format `2026-11-15 09:30:00`: `modified >= '2026-01-01'` |
| `created` | Datum, an dem die Datei angelegt wurde, im Format von `modified`: `created >= '2026-12-01'`. `NULL`, wo das Dateisystem es nicht festhält, auf einem anderen Rechner und in einem Archiv |
| `age_days` | Tage seit der letzten Änderung (`age_days < 7`: die letzte Woche) |
| `mode` | Dateiberechtigungen als Zahl: `mode = 644` |
| `kind` | `file`, `link` oder `other` |
| `tagged` | ob die Datei markiert ist: `NOT tagged` |
| `owner`, `group_name` | der Benutzer und die Gruppe, denen die Datei gehört, wie `ls -l` sie zeigt: `owner <> 'root'`. Unter Windows der Eigentümer und die Primärgruppe aus dem Sicherheitsdeskriptor der Datei (`Administrators`), oder die SID eines seither gelöschten Kontos (`S-1-5-21-…-1001`). Auf einem anderen Rechner die Zahlen, die SFTP sendet (`1000`); `NULL` in einem Archiv. Die Gruppe heißt `group_name`, weil `group` ein Wort von SQL ist |
| `git` | der zweistellige Git-Status (`' M'`, `'M '`, `'??'`, `'  '` wenn sauber); `NULL` außerhalb eines Repositories oder bei deaktiviertem Git |
| `type` | Dateityp wie in Alt+F (`'PNG image, 800 x 600'`, `'Rust source'`, `'empty'`); wird nur gelesen, wenn die Bedingung dies erfordert |
| `dup` | Gruppennummer der Duplikate (1, 2...), falls Alt+D ausgeführt wurde; `NULL`, wenn kein Duplikat |
| `content` | der Text in der Datei, nur mit `LIKE` oder `ILIKE`: siehe [unten](#der-text-darin-content) |
| `title`, `author`, `pages` | was ein Dokument über sich sagt: siehe [Was Dateien über sich sagen](#was-dateien-über-sich-sagen) |
| `width`, `height`, `camera`, `taken` | die Größe eines Bildes sowie Kamera und Datum aus dem EXIF eines Fotos |
| `artist`, `album`, `year`, `duration` | die Tags eines Titels und seine Länge in Sekunden |

Als Operatoren stehen die des [Tabellenfilters](tables.md#der-sql-filter) zur Verfügung: `=`, `<>`, `<`, `<=`, `>`, `>=`, `LIKE`, `ILIKE`, `REGEXP`, `IN`, `IS NULL`, `AND`, `OR`, `NOT` und Klammern. Zahlen werden vollständig in Ziffern geschrieben (`10000000`, nicht `10e6`). Ein Name einer Spalte, die es nicht gibt, wird unter Nennung der vorhandenen abgewiesen.

### Der Text darin: content

`content LIKE '%rechnung%'` ist wahr für eine Datei, die `rechnung` in ihrem Text hat, in beliebiger Schreibung: `ILIKE` und `LIKE` sind hier gleich. Das `%` an den Enden kann entfallen, da immer nach einem Stück des Textes gesucht wird; ein `%` innen steht für beliebige Zeichen auf derselben Zeile (`content LIKE 'error%disk'`), und `_` ist ein gewöhnliches Zeichen. `content NOT LIKE '%entwurf%'` nimmt die Dateien, die ihn nicht haben.

```sql
ext IN ('md', 'txt') AND content LIKE '%rechnung%'
content LIKE '%TODO%' AND content NOT LIKE '%DONE%'
```

Jeder Text wird gleichzeitig in UTF-8, UTF-16 und Windows-1252 gesucht, wie **Ctrl+S** ihn sucht ([Markierte Dateien durchsuchen](search.md)). Eine UTF-16-Datei, etwa eine mit dem Editor gespeicherte `.txt`, wird als Text gelesen und nicht als binär ausgelassen: Sie wird an ihrer Byte-Order-Markierung erkannt oder, ohne diese, an den Nullbytes, die lateinischer Text in UTF-16 auf einer Seite jedes Paars hat. Auch `words` und der Index finden ihre Wörter. `content` nimmt nur `LIKE` und `ILIKE` und einen Text in Anführungszeichen.

Die Funktionen früherer Versionen gelten weiter: `contains('rechnung')` ist `content LIKE '%rechnung%'`, und `words('rechnung märz')` ist wahr für eine Datei, die alle diese Wörter ganz und in beliebiger Reihenfolge hat (`words('rechnung*')` nimmt die Wörter, die so beginnen).

### Was Dateien über sich sagen

Manche Dateien tragen Angaben über sich selbst, und diese Spalten lesen sie:

```sql
author LIKE '%Machado%' AND ext IN ('epub', 'pdf')
camera LIKE 'Canon%' AND taken >= '2024-01-01'
width >= 3000 AND height >= 2000
artist = 'Tom Jobim' AND duration > 300
```

| Spalte | Gelesen aus |
|---|---|
| `title`, `author` | PDF (das Info-Dictionary), Word, PowerPoint, Excel und OpenDocument (`core.xml`, `meta.xml`), EPUB (das OPF), MOBI und AZW, FB2 und Comics mit einer `ComicInfo.xml` (der Titel, sonst die Serie und die Nummer; der Autor). `title` ist auch das Titel-Tag eines Musikstücks oder eines Videos |
| `pages` | PDF, Word und Writer (die Seiten, die das speichernde Programm gezählt hat), PowerPoint und Impress (die Folien), Comics |
| `width`, `height` | PNG, JPEG, GIF, WebP und BMP, aus dem Header; MP4- und MOV-Videos |
| `camera` | Hersteller und Modell im EXIF eines JPEG, TIFF, PNG, WebP oder einer Raw-Datei auf TIFF-Basis (`.dng`, `.nef`, `.cr2`...): `Canon EOS 80D` |
| `taken` | das Datum, an dem das Foto aufgenommen wurde (`DateTimeOriginal`), geschrieben wie `modified`: `taken >= '2024-06-01'` |
| `artist`, `album`, `year` | die Tags von MP3 (ID3), FLAC, Ogg Vorbis und Opus sowie M4A |
| `duration` | die Länge dieser Dateien und der MP4- und MOV-Videos in Sekunden: `duration > 600` |

Der Leser wird nach der Endung gewählt, daher kostet eine Spalte bei einer Datei anderer Art nichts und ist dort `NULL`. Jeder liest nur, was er braucht (den Header eines Bildes, die Metadatenteile eines Dokuments, die Tags eines Musikstücks), mit Grenzen für Bytes und Zeit, und nur wenn die Bedingung die Spalte erreicht: bei `ext = 'pdf' AND author = 'x'` werden nur die PDFs geöffnet. Ein PDF wird von demselben abgeschotteten Prozess geöffnet, den der Viewer benutzt. Gelesen wird nur auf der Platte dieses Rechners: `NULL` auf einem anderen Rechner und in einem Archiv. Ein Comic als RAR bleibt außen vor, weil das Lesen das externe Programm erfordert.

### Ein Index

**Alt+W** im seeK-Feld indiziert die Wörter des Ordners, in dem es sucht, auf diesem Bildschirm, und Esc kehrt zum Feld zurück, das dann aus dem Index antwortet. **Alt+N** im seeK-Feld öffnet die **Indizes**: eine Zeile für jeden Wortindex und jeden Katalog einer Platte, den es gibt, mit seiner Größe oder der Zahl seiner Dateien und seinem Datum. Esc kehrt zum Feld zurück, wie es war, und sucht erneut.

| Taste | |
|---|---|
| W | indiziert die Wörter des Ordners, in dem das Feld begonnen hat (dieser Abschnitt) |
| F | erstellt den [Katalog der Platte](#ein-katalog-der-platte), auf der dieser Ordner liegt |
| F2 | wählt in einem Baum einen anderen Ordner und indiziert seine Wörter |
| Enter, U | aktualisiert den Index der Zeile: bei Wörtern nur die geänderten Dateien; ein Katalog wird neu erstellt |
| Del, D | löscht den Index der Zeile, nach Rückfrage |
| Esc | hält an, was gerade erstellt wird; sonst zurück zum Feld |

Die Fußzeile nennt den Ordner, auf den W wirkt, und die Platte, auf die F wirkt, bevor eine der beiden Tasten gedrückt wird. Seit 0.12.0 sagt Alt+N im Baum und im Dateifenster nur, dass die Indizes in seeK sind.

Wörter und `words()` können von einem **Index** des Zweigs beantwortet werden, und dann wird nichts gelesen. Der Index durchläuft den Zweig einmal auf der Platte, eingelesen oder nicht, im Hintergrund, wobei **Esc** abbricht und das Bisherige behält: auch versteckte Ordner, ohne symbolischen Links zu folgen, nicht in ein anderes darin eingehängtes Dateisystem und nicht in Xylems eigenen Cache. Eine erneute Indizierung liest nur die geänderten Dateien und entfernt die gelöschten.

|  | Ohne Index | Mit Index |
|---|---|---|
| Antwort | jede Datei wird gelesen, wenn seeK läuft | sofort |
| Kosten | Zeit bei jeder Bedingung | Zeit beim Indizieren und [Platz im Cache](#der-platz-eines-index) |
| Sucht nach | Wörtern und Textstücken (`content LIKE`) | Wörtern und Wortanfängen |
| Datei danach geändert | ihr jetziger Inhalt | wird neu gelesen, wie ohne Index |
| Wo | überall, wo eingelesen ist | nur in Zweigen mit Alt+N-Index |

Das Feld liest von selbst nur die Dateien, für die der Index nicht antwortet. Der Index wird im Hintergrund abgefragt, und das Tippen geht währenddessen weiter: Bei einem Index einer ganzen Platte dauert die erste Suche einige Sekunden, die folgenden weniger, und nur die Dateien unter dem durchsuchten Zweig zählen. Der Index macht eine Bedingung nie falsch: Eine nach der Indizierung geänderte Datei (andere Größe oder anderes Datum) wird neu gelesen. Ein unlesbarer Index wird im Feld gemeldet.

Vom Index ausgeschlossen sind: Binärdateien, Dateien über 64 MiB (seeK liest sie), symbolische Links sowie diese Ordner und Dateien, die groß sind und sich ständig ändern oder Geheimnisse enthalten: `.git`, `target`, `node_modules`, `.ssh`, `.gnupg`, `.env`, `*.key`, `*.pem`, `id_rsa`, `id_ed25519`. Die Liste der ignorierten Muster lässt sich mit `index_ignore` in `config.toml` oder auf dem Einrichtungsbildschirm (F12, Seite 4, E) ändern. Das Entfernen von Geheimnismustern übernimmt sie in den Index. Dateien auf Remote-Maschinen, in Archiven oder Cloud-Mounts werden nicht indiziert.

Der Index ist eine Kopie der Wörter der Dateien im Xylem-Cache (`~/.cache/xylem/index`, in einem nur für Sie lesbaren Ordner; `%LOCALAPPDATA%\xylem\cache\index` unter Windows), bis Sie ihn in den Indizes oder durch Löschen dieses Ordners entfernen. Ein unlesbarer Index (beschädigt oder von einer anderen Xylem-Version) wird im Feld gemeldet, seine Dateien werden stattdessen gelesen, und Enter auf seiner Zeile in den Indizes erstellt ihn neu.

### Der Platz eines Index

Ein Index behält die Wörter der Textdateien des Zweigs: Binärdateien (darunter PDF- und Office-Dateien) werden nur als binär vermerkt und belegen fast nichts. Seine Größe folgt der Menge an Text, nicht der Größe des Zweigs. Gemessen unter Linux, mit dem voreingestellten `index_ignore`:

| Zweig | Dateien | Index | Erstellt in | Neu erstellt, nichts geändert |
|---|---|---|---|---|
| der Quellcode von Xylem (148 MB, davon etwa 9,3 MB Text) | 19.810, davon 3.505 Text | 3,9 MB | 1,1 s | 0,3 s |
| ein Home-Verzeichnis | 949.174, davon 447.112 Text | etwa 1 GB | 6 min 21 s | 12 s (27 Dateien hatten sich geändert) |

Bei diesen beiden belegte der Index etwa 40 % des indizierten Textes, oder etwa 2,4 KB pro Textdatei. Ein Zweig mit Code, Notizen oder Logs bekommt einen großen Index; einer mit Fotos, Videos und Archiven einen kleinen. Die Indizes (Alt+N) zeigen die Größe jedes einzelnen, und Del löscht einen: siehe [wie](howto-seek-space.md).

### Ein Katalog der Platte

seeK auf [der ganzen Platte](#die-ganze-platte) durchläuft bei jeder Suche jeden Ordner der Platte, was etwa so lange dauert wie `find /`. Ein **Katalog** behält, was dieser Durchlauf liest, damit die nächsten Suchen zuerst aus ihm antworten. **F** in den Indizes (Alt+N im Feld) erstellt ihn: Es durchläuft die Platte von ihrer Spitze an wie seeK, versteckte Ordner eingeschlossen, und behält Name, Größe, Daten, Modus, Eigentümer und Gruppe jeder Datei. Die Fußzeile zählt die Ordner und Dateien, und **Esc** hält es an und behält den bisherigen Katalog.

Mit einem Katalog arbeitet seeK auf der ganzen Platte in zwei Teilen:

1. Es prüft die Dateien des Katalogs und zeigt, was sie finden. Eine dort gefundene Datei wird zuerst auf der Platte geprüft (noch da, gleiche Größe und gleiches Datum); eine seitdem gelöschte oder geänderte wird nicht gezeigt.
2. Es durchläuft die Platte wie ohne Katalog und prüft nur die Dateien, die der Katalog nicht so hatte, wie sie jetzt sind: neue, geänderte oder mit anderem Modus. Eine im Katalog gefundene Datei, die der Durchlauf nicht mehr sieht, verlässt die Ergebnisse, wenn der Durchlauf endet.

Wenn der Durchlauf endet, ist die Antwort dieselbe wie ohne Katalog. Eine Bedingung über `owner`, `group_name` oder `created` prüft im Durchlauf alle Dateien erneut, da ein Wechsel des Eigentümers weder Größe noch Datum ändert. Der Text der Dateien (`content`, Wörter) wird einmal gelesen, im ersten Teil, für die Dateien, die der Katalog hatte.

**Enter** wartet auf den Durchlauf, wie ohne Katalog. **Esc** während des Durchlaufs hält ihn an und behält, was gefunden wurde; Enter zeigt dann das.

|  | Ohne Katalog | Mit Katalog |
|---|---|---|
| Erste Ergebnisse | wie der Durchlauf sie findet | in Sekunden |
| Ganze Antwort | wenn der Durchlauf endet | wenn der Durchlauf endet, etwas später |
| Kosten | der Durchlauf, bei jeder Suche | der Katalog: ein Durchlauf und etwa 60 Bytes pro Datei im Cache |
| Aktuell gehalten | (nichts behalten) | von Ihnen, mit Enter in den Indizes; seeK prüft die Platte trotzdem |

Gemessen auf einer Linux-Platte mit 1,8 Millionen Dateien: Der Katalog brauchte etwa 20 Sekunden zum Erstellen und 110 MB, und seeK prüfte alle seine Dateien in unter 3 Sekunden.

Die Metadatenspalten (`title`, `camera`, `artist`...) sind nicht im Katalog: Sie werden aus den Dateien gelesen, wenn eine Bedingung sie verwendet. Der Katalog ist eine Liste der Namen aller Dateien der Platte im Xylem-Cache (`~/.cache/xylem/catalog`, in einem nur für Sie lesbaren Ordner; `%LOCALAPPDATA%\xylem\cache\catalog` unter Windows), bis Sie ihn in den Indizes oder durch Löschen dieses Ordners entfernen. Ein unlesbarer Katalog (beschädigt oder von einer anderen Xylem-Version) wird im Feld gemeldet, und die Platte wird wie ohne Katalog durchlaufen.

### Eine ganze Abfrage: SELECT

Beginnt das, was bei **K** eingegeben wird, mit `SELECT` (oder `WITH`), ist es eine ganze Abfrage und keine Bedingung: die Liste bleibt, wie sie ist, und die Antwort öffnet sich als [Tabelle](tables.md) im Viewer. Die Tabelle `files`, mit den Spalten von oben, hat die Dateien des Orts, den Tab gewählt hat:

| Ort | Die Tabelle `files` |
|---|---|
| tagged | die markierten Dateien der Liste |
| the list | die Dateien der Liste, wie das Dateifenster sie zeigt |
| this folder | die Dateien des Ordners, in dem seeK begonnen hat, von der Platte gelesen |
| folder and subfolders | dieser Ordner und jeder Ordner darunter, von der Platte gelesen |
| the whole disk | jeder Ordner ab der Spitze der Platte, von der Platte gelesen |

Die letzten drei werden gelesen, wenn **Enter** die Abfrage ausführt, so wie seeK [die ganze Platte](#die-ganze-platte) liest: ohne einem symbolischen Link zu folgen, nicht in eine andere darin eingehängte Platte und ohne die versteckten Dateien und Ordner, solange diese nicht gezeigt werden. Der Baum ändert sich nicht, und kein Ordner wird eingelesen. Die Fußzeile zählt die gelesenen Ordner und Dateien, dann die Sekunden der Abfrage; **Esc** hält beides an. Der Katalog der Platte wird nicht verwendet: Eine Abfrage braucht eine Antwort, und der Durchlauf liefert sie. Eine Abfrage liest bis zu 5.000.000 Dateien (jede belegt etwa 130 Bytes Speicher, solange sie läuft); bei mehr sagt sie es. Auf einem anderen Rechner, in einem Archiv und auf einem Cloud-Mount läuft eine Abfrage nur auf der Liste oder ihren markierten Dateien. Die Spalten `git` und `dup` sind bei von der Platte gelesenen Dateien leer. Gemessen auf einer Linux-Platte mit 1,8 Millionen Dateien: `SELECT ext, count(*) FROM files GROUP BY ext` auf der ganzen Platte dauerte etwa eine halbe Minute.

**Esc** in der Tabelle bringt das Feld mit der Abfrage und ihrem Ort zurück, um sie zu berichtigen; eine Abfrage mit einem Fehler oder ohne Zeilen bringt es ebenfalls zurück.

```sql
SELECT ext, count(*) AS quantity, sum(size) AS total_size, avg(size) AS average
FROM files GROUP BY ext ORDER BY total_size DESC

SELECT dir, sum(size) AS bytes FROM files GROUP BY dir HAVING sum(size) > 1000000000

SELECT a.path FROM files a LEFT JOIN files b
  ON b.dir = a.dir AND b.name = a.name || '.sig'
WHERE a.ext = 'iso' AND b.name IS NULL
```

Die erste sagt, welche Erweiterungen den meisten Platz belegen; die zweite nennt die Ordner mit mehr als 1 GB; die dritte die `.iso`-Dateien, neben denen keine Signatur liegt.

`human(n)` schreibt eine Anzahl Bytes so, wie die Panels es tun: `human(sum(size))` ergibt `1.4 GiB`. Es ist Text, sortiert wird also nach den Bytes selbst: `ORDER BY sum(size) DESC`.

Die Abfrage wird von SQLite ausgeführt, die Sprache ist also die von SQLite: `GROUP BY`, `HAVING`, `ORDER BY`, `LIMIT`, `JOIN`, Unterabfragen, `CASE` und seine Funktionen (`count`, `sum`, `avg`, `min`, `max`, `group_concat`, `lower`, `substr`, `strftime`...). Was sich von einer Bedingung unterscheidet:

| | Bedingung (`ext = 'jpg'`) | Ganze Abfrage (`SELECT ...`) |
|---|---|---|
| `LIKE` | Groß- und Kleinschreibung zählen; `ILIKE` ignoriert den Unterschied | ignoriert die Groß- und Kleinschreibung der Buchstaben A bis Z; es gibt kein `ILIKE` |
| `REGEXP` | ebenso | `name REGEXP '^log-[0-9]{4}'`: ein regulärer Ausdruck, der irgendwo im Text gefunden wird; Groß- und Kleinschreibung zählen, `(?i)` am Anfang ignoriert sie |
| `contains()`, `words()` | eine Bedingung für sich (`content LIKE`); vom Feld gelesen; eine ausgelassene Datei ist kein Ergebnis | ein Wert, überall in der Abfrage: 1, 0 oder `NULL` für eine ausgelassene Datei; liest ohne Rückfrage, außer auf einem anderen Rechner (siehe unten) |
| `lines()`, `sha256()` | | die Zahl der Zeilen einer Textdatei und der SHA-256 jeder Datei: siehe [unten](#eine-ganze-abfrage-select). Jede liest ihre Datei ganz |
| `type` | wird gelesen, wenn die Bedingung es braucht | genauso: jede Datei wird nur geöffnet, wenn die Abfrage die Spalte verwendet. Außerhalb der Platte dieses Rechners (in einem Archiv, auf einem anderen Rechner, in einem Cloud-Laufwerk) wird keine Datei geöffnet, und der Typ ist das, was der Name allein verrät |
| `owner`, `group_name`, `created` und die aus [was Dateien über sich sagen](#was-dateien-über-sich-sagen) | dasselbe, nur bei der Platte erfragt, wenn die Bedingung sie braucht | dasselbe, nur erfragt, wenn die Abfrage sie verwendet: `GROUP BY owner`, `GROUP BY camera`. `NULL` außerhalb der Platte dieses Rechners |
| `tagged` | `NOT tagged` | dasselbe; angezeigt als 1 oder 0 |
| `top` | | der oberste Ordner: der Name des Ordners direkt unter dem Punkt, an dem die Liste beginnt (der Ordner, der Branch oder die Wurzel des Baums in Showall), unter dem die Datei liegt, in beliebiger Tiefe; `.` für eine Datei dieses Startordners selbst. `GROUP BY top` summiert jeden Ordner der ersten Ebene mit all seinen Unterordnern |

[`contains('text')`](#der-text-darin-content) und [`words('a b')`](#der-text-darin-content) sehen in die Dateien wie in einer Bedingung und können überall in einer Abfrage stehen:

```sql
SELECT ext, count(*) AS files FROM files WHERE contains('TODO') GROUP BY ext
SELECT top, sum(words('invoice 2024')) AS with_it, count(*) AS files FROM files GROUP BY top
```

Jede ergibt 1 oder 0 für ihre Datei und `NULL` für eine ausgelassene Datei (binär, ein symbolischer Link, über 256 MiB oder nicht lesbar). Eine solche Datei ist also weder ein Ergebnis von `contains(...)` noch von `NOT contains(...)`; `WHERE contains('x') IS NULL` listet sie auf. `words` wird vom Index des Zweigs beantwortet, wo es einen gibt; `contains` liest immer. Vor dem Lesen gibt es keine Rückfrage: Gelesen werden nur die Dateien der Zeilen, die den Aufruf erreichen (bei `WHERE ext = 'md' AND contains('x')` nur die `.md`-Dateien), die Fußzeile zeigt die laufende Abfrage, und **Esc** bricht sie ab. In einem Archiv lesen sie dessen Einträge. Auf einem anderen Rechner werden die Dateien beim Lesen über SSH heruntergeladen, und dort fragt die Abfrage vorher: `The query reads the contents of files through SSH: up to 1,234 files (2.3 GiB) may be downloaded. Run it?`. Die Zahl ist die ganze Liste, das Höchste, was es sein kann: Eine Abfrage weiß vor dem Lauf nicht, welche Dateien sie lesen wird, also eingrenzen (`WHERE ext = 'log' AND contains('x')`), um weniger herunterzuladen. Den Index von `words` gibt es nur für die Platte dieses Rechners. In einem Cloud-Laufwerk werden sie abgelehnt, wie in einer Bedingung.

In einer Abfrage, die `files` zweimal nennt, sagt die versteckte Spalte `file_id`, welche gemeint ist: `contains(a.file_id, 'x')`.

#### Zeilen und Hashes: lines() und sha256()

Zwei weitere Funktionen lesen die Dateien und nehmen nichts zwischen ihren Klammern:

```sql
SELECT ext, count(*) AS files, sum(lines()) AS lines FROM files GROUP BY ext ORDER BY lines DESC
SELECT path FROM files WHERE sha256() = 'e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855'
SELECT sha256() AS hash, count(*) AS copies, group_concat(name, ' | ') AS names FROM files GROUP BY hash HAVING copies > 1
```

Die erste zählt die Codezeilen jeder Erweiterung; die zweite findet die Datei mit einem Hash, den jemand veröffentlicht hat; die dritte die Dateien mit gleichem Inhalt unter denen der Liste.

| | |
|---|---|
| `lines()` | die Zeilen einer Textdatei: jedes Zeilenende, und eine mehr für eine letzte Zeile ohne Ende. Eine leere Datei hat 0. `NULL` für die Dateien, die `contains()` auslässt: binär, ein symbolischer Link, über 256 MiB oder nicht lesbar. `sum(lines())` zählt die übrigen zusammen |
| `sha256()` | der SHA-256 der Datei, in den 64 Ziffern, die `sha256sum` schreibt, in Kleinbuchstaben. Von jeder Datei, Text oder nicht, jeder Größe. `NULL` für einen symbolischen Link und für eine Datei, die nicht gelesen werden konnte |

Jeder Aufruf liest seine Datei von Anfang bis Ende, also grenzen Sie die Abfrage davor ein: mit `WHERE size > 1000000 AND sha256() = '...'` werden nur die Dateien über dieser Größe gelesen. Eine Datei wird einmal gelesen, wie oft die Abfrage den Aufruf auch nennt. Wie bei `contains()` wird vorher nicht gefragt, **Esc** hält die Abfrage an, in einem Archiv werden die Einträge gelesen, auf einem anderen Rechner fragt die Abfrage vor dem Herunterladen, und auf einem Cloud-Mount werden sie abgelehnt. Mit `files` zweimal in der Abfrage: `lines(a.file_id)`.

Eine Prüfsummendatei ist für [`file()`](#eine-ganze-abfrage-select) eine Tabelle mit den Spalten `hash`, `name` und `algo`, sodass ein ganzer Ordner in einer Abfrage gegen sie geprüft wird:

```sql
SELECT s.name, CASE WHEN f.name IS NULL THEN 'missing' WHEN sha256(f.file_id) = s.hash THEN 'equal' ELSE 'different' END AS state
FROM file('SHA256SUMS') s LEFT JOIN files f ON f.name = s.name
```

`sha256()` ist der einzige Hash, den eine Abfrage berechnet, das dient also einer Datei mit SHA-256. Um eine einzelne Datei gegen einen beliebigen der Hashes zu prüfen, gibt es [`H`](files.md#einen-hash-prüfen).

In der Tabelle des Ergebnisses filtert `\` die Zeilen, und **Ctrl+B** schreibt sie mit [Batch](execute.md) in eine Datei, wie in jeder Tabelle. Die Notiz darunter sagt, wie viele Zeilen aus wie vielen Dateien kamen und wie lange es gedauert hat.

**s** sortiert die Zeilen nach der Spalte unter dem Cursor, und **s** noch einmal auf derselben Spalte sortiert sie andersherum; die Abfrage läuft nicht erneut. Die Reihenfolge ist die von `ORDER BY`: leere Zellen (`NULL`) zuerst, dann Zahlen nach ihrem Wert, dann Texte, ohne Unterschied zwischen Groß- und Kleinschreibung. Eine mit `human()` erzeugte Spalte ist Text und wird als Text sortiert: Um nach Größe zu sortieren, auch die Bytes in eine Spalte nehmen (`sum(size) AS bytes`) und nach dieser sortieren. Das Sortieren löscht die Markierungen der Zeilen.

**Ctrl+T** markiert im Baum die Dateien der Zeilen, und von da an lassen sie sich kopieren, verschieben oder löschen wie alle markierten Dateien. Dafür muss die Abfrage sagen, welche Datei jede Zeile ist, mit der Spalte `path` oder mit `dir` und `name`:

```sql
SELECT path, size FROM files WHERE size > 100000000 ORDER BY size DESC
```

Sind Zeilen markiert (`m`), werden nur deren Dateien markiert; ist ein Filter aktiv, nur die der Zeilen, die er behält. Eine Datei, die in mehreren Zeilen steht, wird einmal markiert. Die Notiz sagt, wie viele markiert wurden, wie viele es schon waren und wie viele nicht mehr im Baum sind (gelöscht oder umbenannt, seit die Abfrage lief). Ein Ergebnis aus Gruppen (`GROUP BY ext`) hat keine Datei in seinen Zeilen, und Ctrl+T sagt, was fehlt.

#### Eine Tabelle aus einer Datei: file()

`file('Pfad')` in einer Abfrage ist eine Tabelle, die in einer Datei liegt, zum Verknüpfen mit der Liste: eine Tabellenkalkulation mit dem Eigentümer jedes Projekts, eine Liste von Namen, die es geben sollte, ein Export aus einem anderen Programm.

```sql
SELECT f.path, o.owner FROM files f JOIN file('owners.csv') o ON o.name = f.name
SELECT o.name FROM file('~/expected.csv') o LEFT JOIN files f ON f.name = o.name WHERE f.name IS NULL
SELECT name FROM files WHERE name NOT IN (SELECT name FROM file('book.xlsx', 2))
```

Die erste gibt jeder Datei den Eigentümer, den eine CSV-Datei ihr zuordnet; die zweite die Namen, die die CSV-Datei erwartet und die die Liste nicht hat; die dritte die Dateien, die das zweite Blatt einer Tabellenkalkulation nicht aufführt.

| | |
|---|---|
| Formate | die, die der Betrachter als [Tabelle](tables.md) zeigt: `csv`, `tsv`, `jsonl`, `xlsx`, `ods`, `xls`, `xlsb`, `dbf`, `sqlite`, `parquet`. Und eine Prüfsummendatei, gleich wie sie heißt (`SHA256SUMS`, `name.sha256`, die Zeilen von `sha256sum` oder von BSD): `hash` in Kleinbuchstaben, `name` wie die Datei ihn schreibt, `algo`; alles Text, bis zu 4 MiB davon und 100.000 Zeilen |
| Pfad | ein Text in Anführungszeichen, in der Abfrage geschrieben; relativ zu dem Ordner, in dem die Liste beginnt, oder vollständig (`/data/x.csv`, `~/x.csv`). Immer eine Datei auf der Platte dieses Rechners |
| Ein Blatt | nach seiner Nummer, ab 1: `file('book.xlsx', 2)`. Ohne Angabe das erste |
| Eine Tabelle einer Datenbank | nach ihrem Namen: `file('data.sqlite', 'people')`. Ohne Angabe die erste |
| Spalten | die Namen, die die Datei angibt. Ein leerer Name wird zu `col3` (nach seiner Stelle), ein wiederholter zu `name_2`; ein Name mit Leerzeichen steht in doppelten Anführungszeichen: `o."Full name"` |
| Werte | eine Zelle, die eine Zahl ist, ist eine Zahl, auch in einer CSV-Datei: `quota > 9` vergleicht Zahlen, und `007` ist 7 |
| Grenzen | 4 Dateien in einer Abfrage, jede mit bis zu 64 MiB an Zellen. Eine größere wird abgelehnt, nicht abgeschnitten: eine Verknüpfung mit einer halben Tabelle gäbe eine falsche Antwort |

Die Datei wird vor dem Start der Abfrage vollständig gelesen, von den Lesern des Betrachters, und in den Speicher kopiert; sie wird nicht geändert, und SQLite öffnet sie nicht. `ATTACH` bleibt abgelehnt.

Eine Abfrage liest nur. SQLite arbeitet im Speicher, über einer Kopie der Liste, die beim Start der Abfrage gemacht wird, und öffnet selbst keine Datei: nichts wird angelegt, geändert oder angehängt, und `PRAGMA` wird abgelehnt. Eine Anweisung auf einmal. Während sie läuft, zeigt die Fußzeile die Abfrage und die Sekunden, und **Esc** hält sie an. Ein Ergebnis über 256 MiB wird dort abgeschnitten, und die Notiz sagt es; eine Abfrage, die zum Sortieren oder Verknüpfen mehr als 1 GiB braucht, wird abgelehnt.

### Fertige Abfragen

Für die Fragen, die fast jeder stellt, muss kein SQL geschrieben werden: **Alt+V**, dann **Q**, listet die fertigen Abfragen nach dem auf, was jede beantwortet. **Enter** oder die Taste daneben führt die Abfrage über die Liste aus. **E** setzt stattdessen ihr SQL in das seeK-Feld, um es vor dem Ausführen zu ändern: `LIMIT 20` in `LIMIT 50`, oder `365` Tage in `90`.

| | Abfrage | Was sie zeigt |
|---|---|---|
| 1 | Space by top folder, with all that is under it | für jeden Ordner der ersten Ebene der Liste: Gesamtgröße und Anzahl der Dateien, Unterordner eingeschlossen; `.` sind die Dateien des Startordners selbst. In Branch oder Showall verwenden: in einem einzelnen Ordner gibt es nur `.` |
| 2 | Space by extension | für jede Erweiterung: Gesamtgröße, Anzahl der Dateien, Durchschnittsgröße |
| 3 | The 20 largest files | Pfad, Größe und Datum |
| 4 | The folders with the most bytes in them | die 20 Ordner, deren eigene Dateien (nicht die ihrer Unterordner) am meisten ausmachen |
| 5 | Large files not changed for over a year | über 100 MiB und älter als 365 Tage |
| 6 | How much is kept from each year | Dateien und Gesamtgröße nach dem Jahr der letzten Änderung |
| 7 | Files by range of size | unter 1 KiB, unter 1 MiB, unter 1 GiB, 1 GiB und mehr |
| 8 | What the duplicates waste | für jede Gruppe von Duplikaten: Kopien, Größe jeder einzelnen und was die überzähligen Kopien belegen. Vorher [Alt+D](duplicates.md) ausführen: ohne das gibt es keine Gruppen, und die Abfrage liefert keine Zeilen |
| 9 | The same name in more than one folder | Namen, die sich wiederholen, und an wie vielen Orten |
| 0 | Empty files, by folder | wie viele Dateien der Größe 0 jeder Ordner hat |
| A | What changed in the last 30 days, day by day | Dateien und Gesamtgröße für jeden Tag |
| B | Names that differ only in upper and lower case | in jedem Ordner die Namen, die auf einem Datenträger, der `Readme` nicht von `README` unterscheidet (Windows, macOS), eine einzige Datei wären: wie viele, und wie jeder geschrieben ist. Verglichen werden nur die Buchstaben A bis Z |
| C | Names that Windows does not take | die Dateien, deren Name ein Zeichen hat, das Windows verbietet (`< > : " \ | ? *` oder ein Steuerzeichen), mit einem Punkt oder Leerzeichen endet oder einer ist, den Windows für sich behält (`CON`, `PRN`, `AUX`, `NUL`, `COM1` bis `COM9`, `LPT1` bis `LPT9`, mit beliebiger Erweiterung), und welcher der drei Fälle |
| D | Paths too long for Windows (260 characters and over) | die Pfade mit 260 Zeichen und mehr, die längsten zuerst. Gezählt wird der Pfad auf diesem Rechner: auf einem anderen Datenträger beginnt er anders |

Die Abfragen 3, 5, C und D geben den Pfad jeder Datei, sodass **Ctrl+T** in ihrem Ergebnis diese Dateien markiert: etwa um sie umzubenennen, bevor sie auf ein anderes System kopiert werden. Die Ordner der Liste werden nicht betrachtet, nur ihre Dateien.

Eine eigene Abfrage kommt in dieselbe Liste. In der Tabelle ihres Ergebnisses fragt **Ctrl+S** nach einem Titel und behält die Abfrage darunter; von da an führt **Alt+V**, **Q** sie nach den fertigen auf, unter `Yours`, mit der nächsten Taste (`F`, `G`...; `E` bearbeitet). **Enter** führt sie aus, und **E** bearbeitet ihr SQL, wie bei den anderen. Um eine behaltene Abfrage zu ändern: mit **E** bearbeiten, ausführen und mit **Ctrl+S** erneut behalten. Der Prompt bietet ihren Titel an, und derselbe Titel ersetzt die alte Abfrage. **Del** auf einer eigenen Abfrage vergisst sie, nach Rückfrage.

Bis zu 20 Abfragen werden behalten, mit Titeln von bis zu 60 Zeichen, in `~/.local/state/xylem/history.toml`, neben dem Verlauf der Prompts. Eine behaltene Abfrage kann nur lesen, wie jede andere.

### Woher die Idee kommt

Einer Festplatte Fragen in SQL zu stellen, ist eine alte Idee. Anfang der 2000er-Jahre plante Microsoft WinFS, einen relationalen Speicher über NTFS auf der Grundlage der SQL-Server-Engine, für die Windows-Version, die damals Longhorn hieß; 2004 wurde es aus dieser Version herausgenommen und 2006 eingestellt. Das Interesse des Autors an dem Thema kommt von dort. Xylem nimmt den Teil der Idee, der kein neues Dateisystem braucht: die Dateien bleiben, wo sie sind, und eine SQL-Bedingung wählt unter ihnen aus.
