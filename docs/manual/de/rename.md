# Umbenennen und Stapelumbenennung

`R` benennt die Datei (im Baum das Verzeichnis) unter dem Cursor um: Geben Sie
den neuen Namen ein. Ein bereits vergebener Name wird abgelehnt.
Der Cursor steht vor der Erweiterung, sodass eine Eingabe den Namen ändert und
`.txt` behält; Ende springt dahinter.

**Tab** setzt an dieser Eingabe den bisher getippten Namen in die nächste
Schreibweise: Kleinbuchstaben, GROSSBUCHSTABEN, Title Case, und wieder von
vorn (`my file.txt`, `MY FILE.txt`, `My File.txt`). Es ändert den Teil, in dem der
Cursor steht: im Namen den Namen, und die Erweiterung bleibt, wie sie ist;
nach dem Punkt nur die Erweiterung (`photo.jpg`, `photo.JPG`). Die Erweiterung
ist, was nach dem letzten Punkt kommt; ein Verzeichnis ändert sich ganz. Eine Schreibweise, die den Namen
unverändert ließe, wird übersprungen. Ein neuer Name, der sich vom alten nur
in der Groß- und Kleinschreibung unterscheidet, wird auf einem Datenträger
angenommen, der die beiden nicht unterscheidet (macOS, Windows): Dort ist er
der eigene Name der Datei.

## Stapelumbenennung (Ctrl+R)

Benennt alle markierten Dateien anhand einer Maske um, nummeriert in der
Reihenfolge der Liste:

- **Platzhalter:** `*.jpg` (ändert die Erweiterung), `neu_*.*`, `*_alt.*`,
  `???.*` (behält genauso viele Zeichen bei). `*.*` lässt die Namen
  unverändert; `*.` entfernt die Erweiterung.
- **Suchen und Ersetzen:** `s/foo/bar/` ersetzt jedes `foo` durch `bar`;
  `s/foo/bar/i` ignoriert die Groß-/Kleinschreibung. Ohne das Flag `r` ist
  der Text wörtlich: `s/./_/` ersetzt Punkte.
- **Reguläre Ausdrücke:** Das Flag `r` macht den ersten Teil zu einem
  regulären Ausdruck und ersetzt jeden Treffer: `s/(\d+)-(\w+)/$2-$1/r` macht
  aus `2026-report.txt` `report-2026.txt`. In der Ersetzung ist `$1` oder
  `${1}` eine Gruppe, `$0` der ganze Treffer, `${name}` eine benannte Gruppe
  (`(?<name>...)`) und `$$` ein Dollarzeichen. `\U` und `\L` setzen das
  Folgende bis `\E` in Groß- bzw. Kleinbuchstaben; `\u` und `\l` nur das
  nächste Zeichen: `s/^(\w+)/\U$1/r` ergibt `PHOTO.jpg`. `ri` ignoriert
  zusätzlich die Groß-/Kleinschreibung. Die Schrägstriche trennen die Teile,
  daher kann keiner der Teile ein `/` enthalten. Ein ungültiger Ausdruck oder
  eine Gruppe, die er nicht hat, wird abgelehnt, bevor etwas umbenannt wird,
  mit der Spalte, an der der Ausdruck fehlschlägt.
- **Zähler:** `%d`, `%02d`, `%03d`, `%04d`, `<#>`, `<01>`, `<001>`, `<0001>`
  nummerieren die Dateien (1, 01, 001...): `foto_<001>.*` ergibt
  `foto_001.jpg`, `foto_002.jpg`...
- **Groß-/Kleinschreibung:** `<lower>`, `<upper>`, `<title>` (auch für den
  Namen- oder Erweiterungsteil: `*.<lower>`), oder **F2** in der Eingabezeile,
  um zwischen Kleinbuchstaben, GROSSBUCHSTABEN und Titel-Schreibweise für das
  Ergebnis zu wechseln.

Würde die Maske zwei Dateien denselben Namen geben (oder einer Datei den Namen
einer anderen markierten Datei, die ihren eigenen behält), wird nichts
umbenannt, und die Meldung nennt beide Dateien. Ein Ergebnis, das leer oder
kein gültiger Name ist, wird ebenfalls abgelehnt. Gehört ein neuer Name zu einer Datei, die selbst noch umbenannt werden soll,
fragt Xylem vor dem Überschreiben nach, genau wie bei [Kopieren und
Verschieben](copy-move.md).

Siehe auch: [Markierungen](tagging.md).
