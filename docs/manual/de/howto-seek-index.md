# Einen Ordner indizieren, damit Wörter sofort gefunden werden

Diese Anleitung erstellt einen Index der Wörter von `~/projects`, damit seeK
eine Suche nach Wörtern aus dem Index beantwortet, statt die Dateien zu lesen.

## Schritte

1. Setzen Sie den Cursor im Baum auf `projects`, drücken Sie `K` und geben Sie
   `landlock` ein. Die Zeile `Text` sagt, dass die Dateien von der Platte
   gelesen wurden: `○ 93 files read from the disk, no index here`.
2. Drücken Sie Alt+N. Die Indizes öffnen sich; die Fußzeile nennt den Ordner,
   den W indiziert: `W words of ~/projects`.
3. Drücken Sie `W`. Xylem liest die Textdateien des Ordners und seiner
   Unterordner und behält ihre Wörter. Die Fußzeile sagt, was getan wurde:
   `Indexed /home/user/projects: 64 files indexed, 0 already up to date; left
   out: 29 binary`.
4. Drücken Sie Esc. Das Feld sucht erneut, und die Zeile `Text` sagt jetzt
   `● the index of this folder answered for all 93 files`.

![Die vier Schritte: landlock von der Platte gelesen, Alt+N, W indiziert den Ordner, und Esc mit der Antwort aus dem Index](../../screenshots/howto-seek-index.gif)

Alt+W im Feld erledigt die Schritte 2 und 3 mit einer Taste.

## Aktuell halten

Der Index wird nicht von selbst aktualisiert. Eine nach der Indizierung
geänderte Datei (andere Größe oder anderes Datum) liest das Feld neu, daher ist
die Antwort nie falsch, nur langsamer. Um den Index zu aktualisieren, öffnen
Sie die Indizes mit Alt+N und drücken Enter auf seiner Zeile: Nur die
geänderten Dateien werden neu gelesen, und die gelöschten werden entfernt.

Im Home-Verzeichnis des Autors, 949.174 Dateien, dauerte der erste Index 6
Minuten und 21 Sekunden; die Aktualisierung, nachdem sich 27 Dateien geändert
hatten, 12 Sekunden.

## Was es kostet

Der Index ist eine Kopie der Wörter der Textdateien im Xylem-Cache
(`~/.cache/xylem/index`). Seine Größe folgt der Menge an Text, nicht der Größe
des Ordners: Binärdateien werden nur als binär vermerkt. Ein Ordner mit
Quellcode oder Logs kann einen Index von fast der Hälfte seines Textes haben;
ein Ordner mit Fotos und Videos einen kleinen.
[Der Platz eines Index](sql.md#der-platz-eines-index) enthält die Messungen,
und [eine andere Anleitung](howto-seek-space.md) zeigt, wie man Indizes sieht
und löscht.

Vom Index ausgeschlossen sind: Binärdateien, Dateien über 64 MiB, symbolische
Links und die Ordner und Dateien von `index_ignore` (`.git`, `target`,
`node_modules`, `.ssh`, `.gnupg`, `.env`, `*.key`, `*.pem`, `id_rsa`,
`id_ed25519`). Das Feld liest diese selbst, und die Zeile `Text` zeigt dann
`◐` und wo die meisten davon liegen.

## Wann indizieren

- **Lohnt sich:** ein Ordner, den Sie oft nach Wörtern durchsuchen, mit viel
  Text: Code, Notizen, Logs, als Text exportierte Mail.
- **Lohnt sich nicht:** ein Ordner, den Sie einmal durchsuchen, oder einer mit
  Fotos, Videos und Archiven, in dem wenig Text zu behalten ist. Eine Suche
  nach Name, Datum oder Größe braucht nie einen Index.

Siehe auch: [seeK](sql.md#ein-index),
[Dateien nach Wörtern finden](howto-seek-words.md),
[ein Katalog der ganzen Platte](howto-seek-disk.md).
