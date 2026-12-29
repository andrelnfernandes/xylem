# Filespec: der Dateifilter

`F` legt fest, welche Dateien im Dateifenster angezeigt werden (jedes Fenster
hat seinen eigenen Filter). Der aktuelle Filespec erscheint im Fenstertitel.
Angaben werden durch Leerzeichen, `;` oder `,` getrennt und gehören zu einer von vier Arten:

- **Name:** ein Glob-Muster (`*.rs`, `a?c*`, `[abc]*`), ohne Beachtung der
  Groß-/Kleinschreibung; in Anführungszeichen darf ein Name Leerzeichen
  enthalten (`"meine datei*"`);
- **regulärer Ausdruck:** zwischen Schrägstrichen, für den Namen
  (`/^report-\d{4}/`); Groß-/Kleinschreibung zählt, außer wenn ein `i` folgt
  (`/\.jpe?g$/i`). Alles bis zum schließenden Schrägstrich ist der Ausdruck,
  Leerzeichen und Kommas eingeschlossen (`/^\d{2,4} /`); ein Schrägstrich darin
  wird `\/` geschrieben. Ausdrücke verbinden sich mit Globs wie ein weiterer
  Name: `*.rs /^Cargo\./` zeigt beides;
- **Datum:** `<`, `=`, `>`, `<=`, `>=` oder `<>` und ein Datum in der
  Reihenfolge des konfigurierten Formats, mit `/`, `.` oder `-` und einer 2-
  oder 4-stelligen Jahreszahl (`>01/05/2026`; `2026-05-01` funktioniert immer),
  oder `TODAY` und `TODAY-n` (`>TODAY-7`: die letzten 7 Tage);
- **Größe:** dasselbe mit einem `s` nach dem Operator (`>=s200000`); `K`, `M`
  und `G` funktionieren ebenfalls (`>s100M`).

Ein vorangestelltes `-` negiert die Angabe (`-*.bak`; `-<s1K` entspricht
`>=s1K`). Innerhalb jeder Art werden positive Angaben mit ODER verknüpft, außer
wenn auf `>a` unmittelbar `<b` folgt, was für den Bereich zwischen beiden steht
(`>=01/05/2026,<=31/05/2026`: Mai); `<>` schließt aus. Zwischen verschiedenen
Arten gilt UND: `*.txt,=TODAY,<s1000` sind alle `.txt`-Dateien von heute, die
kleiner als 1000 Bytes sind.

Ein Ausdruck läuft in einer Zeit proportional zum Namen, wie er auch lautet,
und einer, der zu groß zum Kompilieren ist, wird abgelehnt; ein ungültiger wird
mit der Spalte abgelehnt, an der er fehlschlägt.

Die Eingabezeile öffnet leer, damit Ihre Eingabe nicht an den aktuellen Filespec angehängt wird; **F2** holt den aktuellen in die Zeile, um ihn zu ändern. `*` (oder eine leere Eingabezeile) zeigt alles an. **↑** listet frühere Filespecs
auf ([Verlauf](execute.md#verlauf)). Der Verlauf behält, was Sie eingegeben
haben.

Um Dateien über eine SQL-Bedingung oder über die Wörter in ihrem Namen oder Text zu finden, siehe [seeK](sql.md) (**K**). Alle Wege, Dateien und Ordner zu finden, beschreibt [Dateien und Ordner finden](finding.md).

Siehe auch: [das Dateifenster](files.md), [Markierungen](tagging.md) (Ctrl+T im
Baum markiert alles, was zum Filespec passt).
