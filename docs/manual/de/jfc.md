# JFC: zwei Dateien vergleichen

`J` im Dateifenster zeigt zwei Dateien nebeneinander, die ältere Fassung links
und die neuere rechts, und beide rollen gemeinsam. Zeilen, die nur links
stehen, sind rot, Zeilen, die nur rechts stehen, grün, und in einer geänderten
Zeile ist der geänderte Teil hervorgehoben. Es wird nur angezeigt: Nichts wird
zusammengeführt, bearbeitet oder gespeichert. Für Ordner verwenden Sie
[Vergleichen](compare.md) (`C`).

Es ist das kleine `j`. Ein Großbuchstabe springt im Dateifenster zu dem Namen,
der damit beginnt, wie bei jedem anderen Buchstabenbefehl.

## Welche Dateien

`J` wählt die beiden Dateien nach der ersten dieser Regeln, die zutrifft:

1. **Zwei markierte Dateien.** Ist eine oder sind mehr als zwei markiert,
   meldet `J` "Tag two files to compare them, or use J on one" und fährt mit
   den Regeln 2 und 3 für die Datei unter dem Cursor fort. Sind genau zwei
   markiert, werden sie verglichen, die mit dem älteren Änderungsdatum links.
   Sie dürfen in verschiedenen Verzeichnissen liegen (Branch, Showall). Beide
   müssen reguläre Dateien sein (oder, auf dieser Platte, Links auf eine): Ein
   FIFO oder ein Gerät wird mit "NAME is not a file" abgelehnt, ebenso eines
   unter dem Cursor.
2. **Geteilter Bildschirm** ([F8](split.md)). Die Datei unter dem Cursor wird
   mit der gleichnamigen Datei im Verzeichnis des anderen Fensters verglichen,
   die aktuelle links. Zeigt das andere Fenster dasselbe Verzeichnis auf
   derselben Platte, wäre das die Datei selbst, daher wird diese Regel
   übersprungen.
3. **Andernfalls** fragt eine Eingabezeile nach der anderen Datei, vorbelegt
   mit dem aktuellen Verzeichnis. **F2** öffnet die [Auswahl](picker.md), die
   hier Dateien annimmt. Die Eingabezeile nimmt nur einen Pfad auf dieser
   Platte an: Zeigt das Fenster einen entfernten Rechner oder das Innere eines
   Archivs, ist der eingegebene Pfad eine Datei auf dieser Platte, und die
   Eingabezeile sagt das. Ein Pfad, der nicht existiert oder keine Datei ist,
   wird gemeldet, und die Eingabezeile bleibt.

Jede Seite wird so gelesen, wie **V** sie liest: die erkannte Textkodierung,
`.gz`-, `.xz`-, `.zst`- und `.bz2`-Dateien entpackt, Dateien in einem Archiv,
Dateien auf einem entfernten Rechner. Beide Dateien werden vollständig
gelesen, bis zur Größengrenze des Betrachters (siehe unten), bevor sich der
Vergleich öffnet: In einem langsamen Netz dauert das einen Moment, und Esc
kann dieses Lesen nicht abbrechen.

## Der Bildschirm

Eine Kopfzeile für jede Seite mit Name, Größe und Datum (und der Kodierung,
wenn sie nicht UTF-8 ist), die Zeilen mit den Nummern jeder Datei (eine Seite
ohne Zeile an dieser Stelle zeigt einen Füller) und eine Statuszeile: wie
viele Unterschiede und wie viele Zeilen entfernt (`−`), hinzugefügt (`+`) und
geändert (`~`) wurden.

Während der Diff im Hintergrund berechnet wird, erscheinen beide Texte ohne
Ausrichtung, und der Status zeigt `Comparing…`.

Die Maus tut im Vergleich nichts, auch das Mausrad nicht: Rollen Sie mit den
Tasten.

## Tasten

| Taste | Was sie tut |
|---|---|
| Up, Down, PgUp, PgDn, Home, End | rollt beide Seiten gemeinsam |
| Left, Right | verschiebt seitlich (nicht bei Zeilenumbruch) |
| `}` | nächster Unterschied |
| `{` | vorheriger Unterschied |
| Tab | gibt der anderen Seite den Fokus |
| `S` | vertauscht die Seiten |
| `O` | probiert die nächste Textkodierung auf der Seite mit dem Fokus |
| `W` | bricht lange Zeilen um (die Spalten bleiben Zeile für Zeile ausgerichtet; Up, Down, PgUp und PgDn bewegen sich dann um Bildschirmzeilen, sodass eine Zeile, die höher als der Bildschirm ist, ganz gelesen werden kann) |
| `F`, `B` | sucht vorwärts oder rückwärts, in beiden Seiten, ab der Seite mit dem Fokus |
| Space | nächster Treffer, in der Richtung der letzten Suche |
| `+`, `-` | nächster Treffer, vorwärts oder rückwärts |
| Esc | bricht einen noch laufenden Vergleich ab; ein weiteres Esc schließt die Ansicht |

Die Suche funktioniert wie im [Betrachter](viewer.md#suchen) und schaut in
beide Seiten. In der Sucheingabe kehrt F3 die Richtung um, wie dort.

## Was der Status sagt

- **Comparing…**: Der Diff wird noch berechnet.
- **Files are identical (N lines)**: Beide Seiten wurden vollständig gelesen,
  und ihre Bytes stimmen überein: die Bytes wie gelesen, eine `.gz`-Seite wird
  also entpackt verglichen.
- **Same text; the bytes differ (BOM, final newline or encoding)**: Die Zeilen
  stimmen überein, die Dateien aber nicht: Eine hat eine Byte-Order-Mark oder
  einen Zeilenumbruch am Ende, der der anderen fehlt, oder denselben Text in
  einer anderen Kodierung (etwa UTF-8 und CP1252). Nichts wird markiert, da
  jede Zeile gleich ist.
- **Identical except line ends (CRLF/LF)** oder **Identical except trailing
  spaces**: Die einzigen Unterschiede sind diese, und sie werden trotzdem
  markiert. Leerzeichen am Ende einer geänderten Zeile bleiben sichtbar.
- **(approximate: took too long)**: Der Diff hat seine Zeitgrenze erreicht.
  Was er zeigt, ist korrekt, aber die geänderten Blöcke können größer sein als
  nötig. In diesem Fall heißt es nie "identical".
- **(compared up to line N: a side was cut)**: Eine Seite war größer als die
  Grenze (siehe unten), und nur ihr Anfang wurde gelesen. Der Vergleich endet
  an der letzten gelesenen Zeile der abgeschnittenen Seite; der Rest der
  anderen Seite wird nicht als hinzugefügt gezeigt, und die Dateien werden nie
  als identisch bezeichnet. **(compared up to lines N and M: a side was cut)**
  ist dasselbe, wenn die beiden Seiten an verschiedenen Zeilen enden und nicht
  klar ist, welche abgeschnitten wurde (etwa beide). Eine Seite, die genau bis
  zur Grenze gelesen wurde, gilt als abgeschnitten, da die Datei weitergehen
  kann.
- **Binary files are identical (N bytes)** oder **Binary files differ at byte N
  (sizes A and B)**: Öffnet sich eine der Seiten als Hex, werden die Dateien
  Byte für Byte verglichen, ohne Zeilen, so wie sie gespeichert sind: Eine
  komprimierte Datei wird hier nicht entpackt. Esc bricht ab
  (`Comparison stopped (at byte N)`).
- **Comparison stopped**: Esc hat einen Diff abgebrochen, bevor er fertig war;
  ein weiteres Esc schließt die Ansicht.
- **Cannot compare: …**: Eine Seite konnte nicht gelesen werden (der Grund
  folgt).
- **Not found**: Die Suche hat nichts gefunden.
- **Nothing to search in a byte comparison**: `F` und `B` haben dort nichts zu
  durchsuchen.
- **Search stopped (took too long): Space continues**: Eine Suche, die in
  einem Schritt mehr als 300 ms brauchte, hält an, und Space setzt sie von dort
  fort.

Steuerzeichen und Zeichen für die Schreibrichtung werden wie im Betrachter als
`·` angezeigt, sodass eine Änderung, die sich darin verstecken würde, trotzdem
sichtbar ist. Aus demselben Grund werden Logdateien nach ihrem Rohtext
verglichen: Ihre Escape-Sequenzen erscheinen als `·`, und zwei Logs, die sich
nur in den Farben unterscheiden, sind verschieden. Tabellen (CSV, SQLite und
ähnliche) werden als Text verglichen oder als Bytes, wenn sie sich als Hex
öffnen, nie als Tabellen.

## Grenzen

Die Dateien gelten als feindlich, daher ist alles begrenzt.

- **Größe:** Jede Seite wird bis `viewer_max_size` gelesen (**L** auf Seite 2
  der [Konfiguration](configuration.md)); eine entfernte Datei bis zur Grenze
  des Betrachters für solche Dateien. Von einer größeren Datei wird nur der
  Anfang verglichen, und die Kopfzeile sagt das. Das fensterweise Lesen, das
  der Betrachter für große Textdateien verwendet, gilt hier nicht: Der Diff
  braucht alle Zeilen.
- **Zeit:** Der Diff hat 3 Sekunden. Danach endet er mit einem korrekten, aber
  weniger knappen Ergebnis und meldet `approximate`. Esc bricht früher ab.
- **Zeilen:** bis zu 1.000.000 Zeilen je Seite; der Rest wird nicht
  verglichen, und der Status sagt, wo es aufgehört hat.
- **Wörter:** Das Hervorheben des Geänderten innerhalb einer Zeile erfolgt nur
  bei Zeilen bis 10.000 Zeichen; eine längere Zeile wird ganz markiert.
- **Suche:** Jeder Schritt einer Suche hat 300 ms.

## Was es nicht tut

- Zusammenführen, bearbeiten, Änderungen anwenden oder einen Patch speichern.
- Ordner vergleichen: Das ist [Vergleichen](compare.md) (`C`).
- Drei Dateien vergleichen.
- Leerraum als Option ignorieren: Es sagt Ihnen nur, wenn das der einzige
  Unterschied ist.
