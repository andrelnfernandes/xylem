# Markierte Dateien durchsuchen

## Ctrl+S

Durchsucht alle markierten Dateien der Liste und **hebt die Markierung bei
jenen auf, die nicht passen**, mit Fortschrittsanzeige und `Esc` zum
Abbrechen. Dies funktioniert auch innerhalb von [Archiven](archives.md).

**Ctrl+S oder seeK?** Ctrl+K (seeK auf den markierten Dateien) mit
`content LIKE '%text%'` findet dieselben Dateien, macht sie aber zur Liste
und lässt die Markierungen, wie sie waren. Ctrl+S behält die Liste und
verengt die Markierungen, sodass das nächste Ctrl+C oder Ctrl+M nur auf die
Dateien mit dem Text wirkt, und Ctrl+V geht dann ihre Treffer durch. Es sucht
auch nach Bytes (Hex), was seeK nicht tut.

In der Eingabezeile schaltet **F2** die Beachtung der Groß-/Kleinschreibung um
(wird sie ignoriert, gilt das auch für Buchstaben mit Akzent: `AÇÃO` findet
`ação`), und **F4** wechselt reihum zwischen drei Modi:

- **text+Unicode** (Standard): Jeder Begriff wird zugleich in UTF-8, UTF-16
  (Little und Big Endian, mit oder ohne BOM) und Windows-1252 gesucht, in einem
  einzigen Durchgang durch jede Datei. Eine von Notepad in UTF-16
  gespeicherte Datei wird gefunden, indem man das Wort wie gewohnt eingibt.
- **text**: nur UTF-8, Zeile für Zeile, so wie `contains()` von seeK liest.
- **hex**: Byte-Paare wie `4d 5a`.

### Begriffe, AND, OR und NOT

Mehrere Begriffe lassen sich verknüpfen, wie in `contains()` von [seeK](sql.md):

| Eingabe | Behält die Dateien, die enthalten |
|---|---|
| `invoice AND 2026` | beide |
| `jpg OR png` | einen von beiden |
| `invoice AND NOT draft` | den ersten und nicht den zweiten |
| `(jpg OR png) AND NOT thumb` | Klammern gruppieren |
| `"tax invoice"` | den Text in Anführungszeichen, mitsamt Leerzeichen |
| `x'4D5A' AND x'504B'` | diese Bytes, wie die Binärliterale von SQL |

`invoice AND 2026` behält hier dieselben Dateien wie
`contains('invoice') AND contains('2026')` in seeK. NOT bindet vor AND und AND
vor OR. Die Operatoren werden großgeschrieben: `salt and pepper` ist ein
einziger Begriff, die drei Wörter wie eingegeben, sodass eine frühere Suche
ihre Bedeutung behält. Wörter ohne etwas dazwischen sind ein Begriff; ein
Begriff mit Klammern oder einem `"` kommt in Anführungszeichen (`""` innerhalb
von Anführungszeichen ist ein Anführungszeichen). Bis zu 16 Begriffe. Die
Suche hört auf, eine Datei zu lesen, sobald das Ergebnis feststeht: ein AND,
das gescheitert ist, ein OR, das seinen Begriff gefunden hat.

### Was text+Unicode dem Modus text überlässt

- Ein `*` in der Mitte eines Begriffs passt auf beliebigen Text in derselben
  Zeile (`error*disk`), und ein solcher Begriff erstreckt sich nie über einen
  Zeilenumbruch hinweg. In text+Unicode wird ein Begriff mit `*` nur als Text
  (UTF-8) gesucht, und die Meldung am Ende sagt das.
- Wird die Groß-/Kleinschreibung ignoriert, werden Buchstaben mit je einer
  Groß- und einer Kleinform in jeder Kodierung in beiden Schreibweisen
  gefunden (lateinisch, griechisch, kyrillisch). Ein Buchstabe wie `ß`, dessen
  Großform aus zwei Buchstaben besteht, wird wie eingegeben gesucht, und die
  Meldung sagt das.
- Ein UTF-16-Treffer zählt nur an einer geraden Position der Datei und ein
  Windows-1252-Treffer nur, wenn er nicht Teil eines UTF-8-Buchstabens ist
  (`Ã` ist das erste Byte von `é` in UTF-8), damit ein Begriff nicht zufällig
  gefunden wird. Ein Begriff in einer Schrift, deren UTF-16-Bytes wie ASCII
  aussehen (etwa Chinesisch), kann trotzdem auf reinen ASCII-Text passen:
  dann mit **F4** auf text, für nur UTF-8.

## Ctrl+V

Öffnet die markierten Dateien nacheinander im [Betrachter](viewer.md): **N**ext
und **P**rev wechseln die Datei (Alt+Home und Alt+End: erste und letzte) und
**U** hebt die Markierung der aktuellen Datei auf. Der Suchbegriff wird mit
Ctrl+S geteilt: Nach einem Ctrl+S springt **Space** in Ctrl+V direkt zum
nächsten Treffer und wechselt am Dateiende automatisch zur nächsten markierten
Datei.

Ein typischer Ablauf: Dateien markieren (`T` oder Ctrl+T in einer
Branch-Ansicht), mit Ctrl+S nach einem Begriff filtern, Ctrl+V öffnen und mit
Space durch die Treffer über alle Dateien hinweg springen.
