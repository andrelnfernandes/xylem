# Eine Konfigurationsdatei auf einem Server bearbeiten

Diese Anleitung bearbeitet `/etc/nginx/nginx.conf` auf `root@webserver` von
diesem Rechner aus, in Ihrem eigenen Editor, und prüft das Ergebnis auf dem
Server.

## Schritte

1. Drücken Sie `L`, geben Sie `root@webserver:/etc/nginx` ein und drücken Sie
   Enter. Das Fenster zeigt dieses Verzeichnis des Servers. (Fragt ssh nach
   einem Passwort, erscheint die Frage in der Fußzeile.)
2. Setzen Sie den Cursor auf `nginx.conf` und drücken Sie `E`. Die Fußzeile
   zeigt `Downloading nginx.conf from root@webserver...`.
3. Ihr Editor öffnet sich auf einer Kopie der Datei. Bearbeiten und speichern
   Sie, dann beenden Sie den Editor.
4. Lesen Sie die Fußzeile: `Saved nginx.conf on root@webserver`. Die Datei auf
   dem Server wurde überschrieben und zurückgelesen, und sie enthält genau
   das, was Sie gespeichert haben.
5. Testen Sie die neue Konfiguration auf dem Server: Drücken Sie `X` und geben
   Sie `nginx -t && systemctl reload nginx` ein. Die Zeile läuft auf dem
   Server, im Ordner des Fensters, und das Neuladen erfolgt nur, wenn der Test
   besteht. (Alt+X öffnet stattdessen dort eine Shell, für mehr als eine
   Zeile; ein weiteres Alt+X bringt Sie zurück.)

Xylem lädt oder startet nie etwas neu: Es schreibt nur die Datei.

## Bevor Sie beginnen

- Der Editor muss **warten**, bis Sie die Datei schließen. Terminal-Editoren
  tun das. Für einen grafischen stellen Sie `code --wait`, `subl -w` oder
  `gedit -s` auf Seite 1 von **F12** ein. Wartet er nicht, zeigt die Fußzeile
  `No changes; nothing sent (if the editor did not wait, set it to wait, e.g. code --wait)`.
- Der Login in der Adresse ist der, der schreibt. Verwenden Sie `root@` (oder
  einen Login, der die Datei schreiben darf): Xylem verwendet nie `sudo`.
- Die Datei ist auf 1 MiB begrenzt.

## Wenn es nicht tut, was Sie erwarten

- **`Not saved on root@webserver: ... Your copy stays at <copy>`.** Das
  Schreiben ist fehlgeschlagen (eine Berechtigung, eine volle Platte, eine
  abgebrochene Verbindung), und die Datei auf dem Server wurde nicht geändert
  oder ist womöglich unvollständig, wenn die Meldung sagt, dass das
  Zurücklesen abwich: Sehen Sie sie sich an. Ihre Bearbeitung steckt in der
  Kopie. Beheben Sie die Ursache und drücken Sie `E` auf derselben Datei:
  Xylem fragt `Send it, or download again?`. Wählen Sie **Send it**. Kopien
  werden beim Beenden von Xylem gelöscht, daher fragt das Beenden zuerst
  (`1 edited copy was not sent ... Quit anyway?`): Antworten Sie No und
  kopieren Sie die Datei an einen anderen Ort, oder senden Sie sie, bevor Sie
  beenden.
- **`nginx.conf changed on root@webserver while you edited it. Overwrite it?`**
  Jemand (oder ein Programm) hat die Datei inzwischen geändert. **Do not send**
  behält Ihre Kopie und lässt die Datei des Servers unverändert; sehen Sie sich
  die Datei des Servers mit `V` an und führen Sie die Änderungen von Hand
  zusammen. **Overwrite** ersetzt sie durch Ihre.
- **`Too large to edit ...`.** Die Datei ist größer als 1 MiB. Kopieren Sie
  sie hierher, bearbeiten Sie sie und kopieren Sie sie zurück.
- **`The editor exited with ...; nothing sent`.** Der Editor wurde mit einem
  Fehler beendet (Vims `:cq`), was Xylem als „nicht speichern“ versteht, im
  Rahmen oder nicht.
- **`Sending ...; quit when it is saved`.** Das Beenden wartet auf das Senden.
  Antwortet der Server nicht mehr, beenden Sie erneut: Xylem fragt `The send
  of ... has not finished; quitting now may leave it cut on the server. Quit
  anyway?`, und Yes beendet, wobei die Datei auf dem Server womöglich
  abgeschnitten bleibt: Sehen Sie sie sich an.
- **Die Datei ist ein Link** (`sites-enabled/x` zeigt auf
  `sites-available/x`). Bearbeitet wird das Ziel, und die Fußzeile zeigt
  `Editing <path> on root@webserver`.
- **Die Verbindung ist während der Bearbeitung abgebrochen.** Xylem verbindet
  sich vor dem Senden neu (Esc bricht ab, und die Kopie bleibt).

Siehe auch: [entfernte Rechner](remote.md#eine-datei-auf-dem-entfernten-rechner-bearbeiten),
[Bearbeiten](execute.md), [einen Befehl auf dem Server ausführen](remote.md#einen-befehl-auf-dem-entfernten-rechner-ausführen),
[Dateien per SSH kopieren](howto-ssh-copy.md).
