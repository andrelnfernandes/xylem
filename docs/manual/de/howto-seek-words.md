# Dateien nach den Wörtern darin finden

Diese Anleitung findet die Dateien unter `~/projects`, die `landlock` erwähnen,
im Namen oder im Text, und behält dann mit einer Bedingung nur die großen.

## Schritte

1. Setzen Sie den Cursor im Baum auf `projects` und drücken Sie `K`. Das
   seeK-Feld öffnet sich und sucht im Ordner und seinen Unterordnern.
2. Geben Sie `landlock` ein. Die Dateien mit einem Wort, das damit beginnt,
   erscheinen beim Tippen, jede mit der ersten Zeile, in der es gefunden wurde.
3. Drücken Sie Ctrl+U und geben Sie `words('landlock*') AND size > 50000` ein.
   Dieselbe Suche, jetzt als SQL-Bedingung, mit einer Größe dazu.
4. Drücken Sie Enter. Das Dateifenster listet die gefundenen Dateien auf.

![Die vier Schritte: K auf projects, das eingegebene landlock mit den 2 gefundenen Dateien, die Bedingung mit words() und einer Größe, und Enter listet die 2 Dateien auf](../../screenshots/howto-seek-words.gif)

Der Titel des Dateifensters zeigt die Suche an: `seeK: words('landlock*') AND
size > 50000 · in ~/projects and subfolders (2)`. Esc kehrt zum Ordner zurück,
ohne die Suche. `K` öffnet das Feld wieder mit demselben Text, um ihn zu ändern.

## Wörter oder eine Bedingung

Das Eingegebene wird als Wörter gelesen, außer es enthält `=`, `<`, `>`, `!`,
eine Klammer oder einen Text in Anführungszeichen. Die Zeile im Feld beginnt
mit `Words ▸` oder `SQL ▸`, und die Zeile `↳` darunter sagt, wie es gelesen
wurde.

| Eingegeben | Findet |
|---|---|
| `landlock` | Dateien mit `landlock` im Namen oder einem Wort des Textes, das damit beginnt |
| `landlock seccomp` | Dateien mit beiden Wörtern, jedes im Namen oder im Text, in beliebiger Reihenfolge |
| `words('landlock*')` | dasselbe wie `landlock` für den Text, innerhalb einer Bedingung |
| `content LIKE '%Landlock::new%'` | Dateien, deren Text dieses Stück enthält, an beliebiger Stelle eines Wortes |

Groß- und Kleinschreibung und Akzente zählen nicht: `acao` findet `Ação`.

## Was gelesen wird

Ohne [Index](howto-seek-index.md) liest das Feld den Text jeder Datei, die der
Rest der Bedingung offen lässt, sobald Sie aufhören zu tippen. Die Zeile
`Text` zählt sie: `○ 93 files read from the disk, no index here`. Esc hält das
Lesen an und behält, was gefunden wurde.

Binärdateien werden nicht gelesen und daher nicht über ihren Text gefunden: Ein
Null-Byte in den ersten 8 KiB macht eine Datei binär. PDF- und Office-Dateien
sind hier binär: Die Bedingung erreicht sie über ihre Metadaten (`title`,
`author`, `pages`), nicht über ihren Text. Dateien über 256 MiB und symbolische
Links werden ebenfalls nicht gelesen.

## Wenn das Ergebnis unerwartet ist

- **`No column "landlock"`.** Ein Wort wurde ohne `words()` in eine Bedingung
  gesetzt: `landlock AND size > 50000` liest `landlock` als Spalte.
- **Eine Datei, von der Sie wissen, dass sie das Wort enthält, fehlt.** Sie
  ist vielleicht binär, ein PDF oder außerhalb des Orts in der Zeile `Where`.
  Wird nichts gefunden, sagt das Feld, wie viele Dateien nicht gelesen wurden
  und warum.
- **Das Feld fragt vor dem Lesen nach.** Es fragt, wenn die zu lesenden
  Dateien zusammen mehr als 2 GiB ausmachen, auf einem anderen Rechner liegen
  oder auf der ganzen Platte.

Siehe auch: [seeK](sql.md), [ein Index der Wörter](howto-seek-index.md),
[mit dem arbeiten, was seeK gefunden hat](howto-seek-use.md).
