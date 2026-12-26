# Dateien finden: SQL und das Suchfeld

Die [Filespec](filespec.md) wählt Dateien nach Name, Datum und Größe. Xylem findet sie auch über eine in SQL geschriebene Bedingung, über das, was es von jeder Datei weiß, und über ihren Inhalt (**W**), sowie über die Wörter darin (**P**). Um über Teile des Namens zu einer Datei oder einem Ordner zu gehen, siehe [Unscharfe Suche](fuzzy.md); alle Wege, etwas zu finden, beschreibt [Dateien und Ordner finden](finding.md).

## Eine SQL-Bedingung (W)

**W** nimmt eine Bedingung entgegen, die wie der `WHERE`-Teil einer SQL-Abfrage formuliert ist. Die Liste zeigt dann zusätzlich zum Filespec nur noch die Dateien an, die diese Bedingung erfüllen. **Ctrl+W** filtert nur unter den markierten Dateien. Dies funktioniert im Verzeichnis, in Branch und in Showall, und nur über das, was eingelesen (*logged*) ist: Eine Datei, die Xylem nicht anzeigt, wird niemals zurückgegeben.

```sql
ext = 'jpg' AND size > 10000000
ext IN ('md', 'txt') AND age_days < 7
name LIKE 'bericht%' AND depth >= 2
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
| `age_days` | Tage seit der letzten Änderung (`age_days < 7`: die letzte Woche) |
| `mode` | Dateiberechtigungen als Zahl: `mode = 644` |
| `kind` | `file`, `link` oder `other` |
| `tagged` | ob die Datei markiert ist: `NOT tagged` |
| `git` | der zweistellige Git-Status (`' M'`, `'M '`, `'??'`, `'  '` wenn sauber); `NULL` außerhalb eines Repositories oder bei deaktiviertem Git |
| `type` | Dateityp wie in Alt+F (`'PNG image, 800 x 600'`, `'Rust source'`, `'empty'`); wird nur gelesen, wenn die Bedingung dies erfordert |
| `dup` | Gruppennummer der Duplikate (1, 2...), falls Alt+D ausgeführt wurde; `NULL`, wenn kein Duplikat |

Als Operatoren stehen die des [Tabellenfilters](tables.md#der-sql-filter) zur Verfügung: `=`, `<>`, `<`, `<=`, `>`, `>=`, `LIKE`, `ILIKE`, `REGEXP`, `IN`, `IS NULL`, `AND`, `OR`, `NOT` und Klammern. Zahlen werden vollständig in Ziffern geschrieben (`10000000`, nicht `10e6`). Ungültige Spaltennamen werden unter Nennung der gültigen Spalten abgewiesen, und eine Bedingung, die keine Datei erfüllt, ändert die Liste nicht.

Die Titelleiste des Dateifensters zeigt die Bedingung nach dem Filespec an, und die Statusmeldung nennt die Anzahl der Treffer. **Ctrl+T** markiert alle Treffer, sodass sie kopiert, verschoben, gelöscht oder an ein [Batch](execute.md) übergeben werden können. **W** mit leerer Eingabe zeigt wieder die vollständige Liste. Beim ersten Mal zeigt **↑** einige anpassbare Beispiele.

### Im Dateiinhalt: contains()

`contains('text')` ist wahr für jede Datei, die diesen Text enthält (ohne Beachtung von Groß-/Kleinschreibung), genau wie die [Suche](search.md) mit Ctrl+S (`*` innerhalb des Textes steht für beliebige Zeichen auf derselben Zeile):

```sql
ext IN ('md', 'txt') AND contains('rechnung')
contains('TODO') AND NOT contains('DONE')
```

`contains` liest beim Ausführen immer die Dateien, was Zeit beansprucht: Ein Index speichert Wörter, keine Bruchstücke (zum Index siehe `words` unten). Vor dem Lesen fragt Xylem nach und nennt Datei- und Byteanzahl: `No index: read the contents of 1,234 files (2.3 GB)?` (bei Remote-Verbindungen wird ergänzt, dass die Dateien über SSH geladen werden). Es werden nur Dateien gelesen, deren Ergebnis vom Inhalt abhängt: Bei `ext = 'md' AND contains('x')` nur die `.md`-Dateien. Die Fußzeile zeigt den Fortschritt, und **Esc** bricht ab: Die Liste zeigt dann alle bisherigen Treffer.

Manche Dateien werden ausgelassen, und die Abschlussmeldung listet die Anzahl auf: Binärdateien (Nullbyte in den ersten 8 KiB), symbolische Links (werden nicht verfolgt), Dateien über 256 MiB und unlesbare Dateien. Eine ausgelassene Datei ist niemals ein Treffer, auch nicht bei `NOT contains(...)`.

Auf Cloud-Mounts wird `contains` verweigert, da jede Datei heruntergeladen werden müsste. Die Liste behält den Stand des Lesevorgangs bei: Später geänderte oder hinzugefügte Dateien erscheinen erst bei erneuter Ausführung von **W**.

`contains` steht als eigenständige Bedingung verknüpft mit `AND`, `OR` und `NOT` (`contains('a') = 1` ist unzulässig) und nimmt einen Text in Anführungszeichen entgegen.

### Ganze Wörter und ein Index: words()

`words('rechnung marz')` ist wahr für eine Datei, die alle diese Wörter in beliebiger Reihenfolge und an beliebiger Stelle enthält. Ein Wort ist eine Folge von Buchstaben und Ziffern, verglichen ohne Groß-/Kleinschreibung und ohne Umlaute/Akzente: `words('uber')` findet `über`. Anders als `contains` sucht es keine Teilwörter: `words('rechnung')` findet `rechnungen` nicht. Ein `*` direkt am Wortende fungiert als Präfixsuche: `words('rechn*')` findet `rechnung` und `rechnungen`, und `words('andre*')` findet `André` und `Andrea`.

```sql
words('rechnung 2024') AND ext IN ('txt', 'md', 'csv')
words('rechn* 2024')
```

`words` kann über einen **Index** des Zweigs beantwortet werden, wodurch kein direktes Lesen erforderlich ist. **Alt+N** im Baum (oder im Dateifenster für den Ordner der Datei) indiziert nach Bestätigung die eingelesenen Dateien des Zweigs: Er liest sie einmalig im Hintergrund ein, wobei **Esc** abbrechen kann und den bisherigen Stand sichert. Eine erneute Indizierung liest nur geänderte Dateien und entfernt gelöschte. Auf einem bereits indizierten Zweig bietet Alt+N Neuindizierung oder Löschen des Index an.

|  | Ohne Index | Mit Index |
|---|---|---|
| Antwort | jede Datei wird bei W gelesen | sofort |
| Kosten | Zeit bei jeder Abfrage | Zeit und Speicher beim Indizieren |
| Sucht nach | Textfragment (`contains`) oder Wörter und Präfixe (`words`) | Wörter und Präfixe (`words`) |
| Datei danach geändert | aktueller Inhalt | wird neu gelesen, wie ohne Index |
| Wo | überall, wo eingelesen ist | nur in Zweigen mit Alt+N-Index |

Vor dem Lesen nennt die Abfrage beides: `Index: 3,120 files up to date. No index: read the contents of 12 files (1.2 MiB)?`. Wenn der Index für alle Dateien antwortet, entfällt die Abfrage und die Meldung lautet `answered by the index`. Der Index liefert niemals veraltete Ergebnisse: Eine nach der Indizierung geänderte Datei (andere Größe oder Datum) wird sofort neu gelesen.

Vom Index ausgeschlossen sind: Binärdateien, Dateien über 64 MiB (W liest diese bei Bedarf), symbolische Links sowie Ordner und Dateien gemäß `index_ignore` in `config.toml` (oder in F12, Seite 4, Option E; standardmäßig: `.git`, `target`, `node_modules`, `.ssh`, `.gnupg`, `.env`, `*.key`, `*.pem`, `id_rsa`, `id_ed25519`). Das Entfernen von Geheimnismustern übernimmt Passwörter und Schlüssel in den Index. Dateien auf Remote-Maschinen, in Archiven oder Cloud-Mounts werden nicht indiziert.

Der Index ist eine Kopie der Wörter im Xylem-Cache (`~/.cache/xylem/index`, in einem nur für Sie lesbaren Ordner; `%LOCALAPPDATA%\xylem\cache\index` unter Windows), bis er mit Alt+N oder durch Löschen des Ordners entfernt wird. Ein unlesbarer Index wird gemeldet, die Dateien werden direkt gelesen und Alt+N baut ihn neu auf.

### Eine ganze Abfrage: SELECT

Beginnt das, was bei **W** eingegeben wird, mit `SELECT` (oder `WITH`), ist es eine ganze Abfrage und keine Bedingung: die Liste bleibt, wie sie ist, und die Antwort öffnet sich als [Tabelle](tables.md) im Viewer. Die Dateien der Liste sind die Tabelle `files`, mit den Spalten von oben. **Ctrl+W** gibt der Abfrage nur die markierten Dateien.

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
| `contains()`, `words()` | eine Bedingung für sich; fragt vor dem Lesen; eine ausgelassene Datei ist kein Ergebnis | ein Wert, überall in der Abfrage: 1, 0 oder `NULL` für eine ausgelassene Datei; liest ohne Rückfrage, außer auf einem anderen Rechner (siehe unten) |
| `lines()`, `sha256()` | | die Zahl der Zeilen einer Textdatei und der SHA-256 jeder Datei: siehe unten. Jede liest ihre Datei ganz |
| `type` | wird gelesen, wenn die Bedingung es braucht | genauso: jede Datei wird nur geöffnet, wenn die Abfrage die Spalte verwendet. Außerhalb der Platte dieses Rechners (in einem Archiv, auf einem anderen Rechner, in einem Cloud-Laufwerk) wird keine Datei geöffnet, und der Typ ist das, was der Name allein verrät |
| `owner`, `group_name` | | der Benutzer und die Gruppe, denen die Datei gehört, wie `ls -l` sie zeigt: `GROUP BY owner`, `owner <> 'root'`. Für jede Datei bei der Platte erfragt, nur wenn die Abfrage sie verwendet. `NULL` außerhalb der Platte dieses Rechners und unter Windows. Die Gruppe heißt `group_name`, weil `group` ein Wort von SQL ist |
| `tagged` | `NOT tagged` | dasselbe; angezeigt als 1 oder 0 |
| `top` | | der oberste Ordner: der Name des Ordners direkt unter dem Punkt, an dem die Liste beginnt (der Ordner, der Branch oder die Wurzel des Baums in Showall), unter dem die Datei liegt, in beliebiger Tiefe; `.` für eine Datei dieses Startordners selbst. `GROUP BY top` summiert jeden Ordner der ersten Ebene mit all seinen Unterordnern |

[`contains('text')`](#im-dateiinhalt-contains) und [`words('a b')`](#ganze-wörter-und-ein-index-words) sehen in die Dateien wie in einer Bedingung und können überall in einer Abfrage stehen:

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

Eine Prüfsummendatei ist für `file()` eine Tabelle mit den Spalten `hash`, `name` und `algo`, sodass ein ganzer Ordner in einer Abfrage gegen sie geprüft wird:

```sql
SELECT s.name, CASE WHEN f.name IS NULL THEN 'missing' WHEN sha256(f.file_id) = s.hash THEN 'equal' ELSE 'different' END AS state
FROM file('SHA256SUMS') s LEFT JOIN files f ON f.name = s.name
```

`sha256()` ist der einzige Hash, den eine Abfrage berechnet, das dient also einer Datei mit SHA-256. Um eine einzelne Datei gegen einen beliebigen der Hashes zu prüfen, gibt es `H`.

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

Für die Fragen, die fast jeder stellt, muss kein SQL geschrieben werden: **Alt+V**, dann **Q**, listet die fertigen Abfragen nach dem auf, was jede beantwortet. **Enter** oder die Taste daneben führt die Abfrage über die Liste aus. **E** setzt stattdessen ihr SQL in die Eingabe von W, um es vor dem Ausführen zu ändern: `LIMIT 20` in `LIMIT 50`, oder `365` Tage in `90`.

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

Einer Festplatte Fragen in SQL zu stellen, ist eine alte Idee. Anfang der 2000er-Jahre plante Microsoft WinFS, einen relationalen Speicher über NTFS auf der Grundlage der SQL-Server-Engine, für die Windows-Version, die damals Longhorn hieß; 2004 wurde es aus dieser Version herausgenommen und 2006 eingestellt. Das Interesse des Autors an dem Thema kommt von dort. Xylem nimmt den Teil der Idee, der kein neues Dateisystem braucht: die Dateien bleiben, wo sie sind, und eine SQL-Bedingung wählt unter denen aus, die schon gelesen sind.

## Das Suchfeld (P)

**P** öffnet ein Suchfeld über dem Bildschirm, und **Ctrl+P** öffnet es für die
markierten Dateien. Es findet Dateien anhand der enthaltenen Wörter, ohne
SQL-Bedingung.

Eine dort getippte Bedingung wie `ext = 'exe'` sucht diese Wörter in den
Dateien; das Suchfeld sagt das und verweist auf **W**, wo eine Bedingung
hingehört.

Während Sie Wörter eingeben, erscheinen passende Dateien sofort beim Tippen:
- Wörter stimmen als ganze Wörter überein, und das letzte Wort sucht während des Tippens nach Präfixen (`rechnung mar` sucht nach `rechnung mar*`).
- Besitzt ein Zweig einen Index (**Alt+N**), erscheinen die Ergebnisse indizierter Dateien ohne Verzögerung.
- Gibt es nicht indizierte Dateien, nennt die Statuszeile deren Anzahl und Gesamtgröße in Bytes. Sie werden nur nach ausdrücklicher Bestätigung gelesen (drücken Sie **Alt+R** oder **Enter**, wenn noch keine indizierten Ergebnisse vorliegen).
- Jede Ergebniszeile zeigt die Markierung (`*`), den Dateinamen, das Verzeichnis, das Änderungsdatum und einen bereinigten Textausschnitt (~80 Zeichen, frei von Steuerzeichen und bidirektionalen Zeichen) der ersten Zeile mit den Suchwörtern.
- Tasten im Suchfeld:
  - **↑ / ↓**, **PgUp / PgDn**, **Ctrl+Home / Ctrl+End**: navigieren in der Ergebnisliste.
  - **Enter**: springt direkt zur ausgewählten Datei im Dateifenster und schließt das Suchfeld.
  - **Ctrl+V**: öffnet die Datei im Betrachter an der Zeile des Textausschnitts.
  - **Ctrl+T**: schaltet die Markierung (Tag) der Datei direkt im Suchfeld um.
  - **Alt+R**: bestätigt und startet das Einlesen nicht indizierter Dateien.
  - **Esc**: bricht das Einlesen ab oder schließt das Suchfeld.
