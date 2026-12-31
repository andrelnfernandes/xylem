# Die ganze Platte mit einem Katalog durchsuchen

Diese Anleitung erstellt einen Katalog der Platte und findet dann jede
`.mp4`-Datei darauf, auch in Ordnern außerhalb des Baums.

## Schritte

1. Setzen Sie den Cursor im Baum auf `projects` und drücken Sie `K`.
2. Drücken Sie Alt+N, dann `F`. Xylem durchläuft die Platte, auf der
   `projects` liegt, von ihrer Spitze an und behält Name, Größe, Daten und
   Eigentümer jeder Datei. Den Indizes wird eine Zeile hinzugefügt: `Files of
   the disk /home`, mit der Zahl ihrer Dateien und dem Datum.
3. Drücken Sie Esc, dann Tab. Die Zeile `Where` wechselt zu `the whole disk`.
4. Geben Sie `ext = 'mp4'` ein. Die Ergebnisse kommen zuerst aus dem Katalog;
   die Zeile unter `Where` sagt dann, dass die Platte geprüft wurde: `/home ·
   checked the disk since the catalog of …: 33 folders, 0 new files`.
5. Drücken Sie Enter. Die Ergebnisse liegen außerhalb des Baums des Fensters,
   daher fragt das Feld, ob die Spitze der Platte zum Baum wird. Drücken Sie
   erneut Enter: Das Dateifenster listet die Dateien auf.

![Die fünf Schritte: K auf projects, Alt+N und F erstellen den Katalog, Esc und Tab zur ganzen Platte, ext = 'mp4' aus dem Katalog gefunden, und zweimal Enter listet die 2 Dateien auf](../../screenshots/howto-seek-disk.gif)

Wird die Spitze der Platte zum Baum, wird das zuvor Eingelesene verworfen, die
Markierungen eingeschlossen. Esc bei der Frage behält den Baum, wie er war.

## Mit und ohne Katalog

Ohne Katalog durchläuft seeK auf der ganzen Platte bei jeder Suche jeden
Ordner, was etwa so lange dauert wie `find /`. Mit einem kommen die Ergebnisse
des Katalogs in Sekunden, und der Durchlauf läuft dann wie zuvor, um Neues
hinzuzufügen und Gelöschtes zu entfernen. Wenn der Durchlauf endet, ist die
Antwort in beiden Fällen dieselbe.

Der Katalog belegt etwa 60 Bytes pro Datei im Xylem-Cache
(`~/.cache/xylem/catalog`). Auf einer Linux-Platte mit 1,8 Millionen Dateien
brauchte er etwa 20 Sekunden zum Erstellen und 110 MB. Er enthält Namen,
Größen, Daten und Eigentümer, nicht den Text der Dateien: Eine Suche nach
Wörtern auf der ganzen Platte liest die Dateien weiterhin und fragt vorher.

Der Katalog wird nicht von selbst aktualisiert. Enter auf seiner Zeile in den
Indizes (Alt+N) erstellt ihn neu.

## Wenn das Ergebnis unerwartet ist

- **Kein `the whole disk` in der Zeile.** Auf einem anderen Rechner, in einem
  Archiv und in einem Cloud-Mount durchsucht seeK nicht die ganze Platte.
- **Eine gerade erstellte Datei fehlt zunächst.** Der Katalog hat sie nicht;
  der Durchlauf findet sie einen Moment später.
- **Versteckte Dateien fehlen.** Der Durchlauf lässt sie aus, solange
  versteckte Dateien im Baum nicht gezeigt werden.

Siehe auch: [die ganze Platte](sql.md#die-ganze-platte),
[ein Katalog der Platte](sql.md#ein-katalog-der-platte),
[der Platz der Indizes](howto-seek-space.md).
