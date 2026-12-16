# Cloud-Speicher (rclone)

Xylem besitzt keinen eigenen Client für Google Drive oder S3, braucht aber auch
keinen: [rclone](https://rclone.org) hängt diese Dienste (und rund 70 weitere:
OneDrive, Dropbox, Backblaze B2, Cloudflare R2, MinIO...) als Ordner in das
Dateisystem ein, und Xylem arbeitet mit diesem Ordner wie mit jedem anderen.
Dort funktioniert alles: Einlesen, Branch, Markierungen, Betrachter, Kopieren
und Verschieben in beide Richtungen, Umbenennen, Verzeichnis erstellen und
Löschen.

## Warum rclone

Xylem greift über rclone auf Google Drive und Amazon S3 zu und enthält keinen
eigenen Code für diese Dienste, aus zwei Gründen:

- Eine Anwendung, die alle Google-Drive-Dateien eines Nutzers liest, benötigt
  eine Verifizierung durch Google und eine jährliche Sicherheitsprüfung. Ohne
  diese zeigt sie eine Warnung vor einer „nicht überprüften App" und bleibt auf
  wenige Nutzer beschränkt.
- Die offizielle S3-Bibliothek wäre eine umfangreiche Abhängigkeit für einen
  einzelnen Dienst. rclone unterstützt S3 und rund 70 weitere Dienste bereits.

## Einrichtung (einmalig)

Installieren Sie rclone (`apt install rclone`, `dnf install rclone`,
`brew install rclone` oder von [rclone.org](https://rclone.org/downloads/)) und
richten Sie mit `rclone config` eine Gegenstelle (Remote) ein. Sie vergeben
einen Namen, der in den folgenden Befehlen vor dem Doppelpunkt steht.

- **Google Drive:** Speichertyp `drive`; die Standardwerte genügen. rclone
  öffnet den Browser, damit Sie sich bei Google anmelden und den Zugriff
  erlauben können. Auf einem Rechner ohne Browser (etwa über SSH) antworten Sie
  auf die Browser-Frage mit *no*: rclone zeigt dann einen Befehl mit
  `rclone authorize` an, den Sie auf einem Rechner mit Browser ausführen.
- **Amazon S3:** Speichertyp `s3`, Anbieter `AWS`, anschließend entweder
  Access-Key und Secret eingeben oder *env_auth* wählen, um die vorhandenen
  Zugangsdaten der AWS-Werkzeuge zu nutzen (`~/.aws/credentials`,
  Umgebungsvariablen, IAM-Rolle der Instanz). Weitere S3-kompatible Dienste
  (R2, MinIO, Wasabi...) finden sich als eigene Anbieter in derselben Liste.

`rclone lsd gdrive:` (oder `rclone lsd s3:`) listet die obersten Ordner auf (in
S3 die Buckets): Wenn das klappt, ist der Remote einsatzbereit.

## Einhängen und Öffnen

Unter Linux, mit einem Remote namens `gdrive`:

```bash
mkdir -p ~/gdrive
rclone mount gdrive: ~/gdrive --vfs-cache-mode writes --daemon
xy ~/gdrive
```

Für S3 gilt dasselbe mit `s3:` (alle Buckets) oder `s3:mein-bucket` (ein
einzelner Bucket). `fusermount -u ~/gdrive` hängt den Ordner wieder aus.

- `--vfs-cache-mode writes` hält beim Schreiben eine lokale Kopie der Dateien
  vor, was Editoren (`E`) und manche Programme benötigen.
- `--dir-cache-time 1h` behält Verzeichnislisten länger im Zwischenspeicher als
  die voreingestellten 5 Minuten: Ein erneutes Einlesen (F3) geht dadurch
  schneller, aber an anderer Stelle vorgenommene Änderungen werden erst später
  sichtbar.

Unter **macOS** benötigt `rclone mount` [macFUSE](https://osxfuse.github.io);
`rclone nfsmount gdrive: ~/gdrive` kommt ohne Zusatzsoftware aus. Unter
**Windows** wird [WinFsp](https://winfsp.dev) benötigt und als
Laufwerksbuchstabe eingehängt: `rclone mount gdrive: X:` und anschließend
`xy X:\`.

Um den Ordner jederzeit griffbereit zu haben, speichern Sie ihn als
[Lesezeichen](bookmarks.md) (Alt+B).

Unter Linux erkennt Xylem von rclone eingehängte Ordner: Im Feld DISK wird der
Dienst angezeigt (Google Drive, Amazon S3, OneDrive...) und darunter der Remote
(`rclone gdrive:`). Info (Alt+I) und Avail (`A`) zeigen diese Angaben ebenfalls
an. Der Dienst wird aus der rclone-Konfigurationsdatei ermittelt
(`~/.config/rclone/rclone.conf` oder `$RCLONE_CONFIG`); ist diese
verschlüsselt, steht im Feld lediglich rclone.

## Was dort anders ist

**Es ist langsamer als eine lokale Festplatte.** Jeder Lesevorgang läuft über
rclone und das Netzwerk des Dienstes. Eine Datei anzuzeigen, ein Archiv zu öffnen
oder einen großen Ordner einzulesen kann Sekunden oder Minuten dauern, und der
Bildschirm reagiert möglicherweise erst nach Antwort des Dienstes. Bei Google
Drive verschafft eine eigene `client_id` ein eigenes Kontingent an Anfragen:
siehe den Abschnitt zu Fehler 403 unten.

- **Alles läuft über das Netzwerk.** Jedes gelesene Verzeichnis ist eine
  Netzwerkanfrage, und ein Dienst wie Google Drive lehnt sie ab, wenn es zu viele
  werden. Daher fragen `*`, Branch (`B`), die Usage-Ansicht, Compare auf einem Zweig und Prune (Alt+P) in einem
  eingehängten Ordner rclone nach dem gesamten Zweig in einer einzigen, viel
  schnelleren Liste, sofern er nicht schon ganz gelesen ist; Esc lässt den Baum
  unverändert. Schlägt rclone fehl oder zeigt es andere Ordner als die Einhängung,
  lesen sie Ordner für Ordner. Nur `*` klappt den Baum auf.
- **Der Bildschirm wartet nicht.** Der Baum erscheint sofort und füllt sich, sobald
  die Ordner eintreffen, auch beim Öffnen (→ oder `+`); das Dateifenster zeigt so
  lange `reading...`. F3 liest den Ordner im Hintergrund neu ein, und die
  bisherige Liste bleibt, bis die Antwort eintrifft. Beim Springen zu einem Pfad
  (Log, ein Lesezeichen) wandert der Cursor nach unten, sobald jeder Ordner
  eintrifft; eine Cursorbewegung oder Esc bricht das ab.
- **Auch der Betrachter wartet nicht.** V und Autoview (F7) lesen die Datei im
  Hintergrund. V zeigt `Reading <Name> (Esc cancels)` und öffnet sich, sobald die
  Datei eintrifft; Autoview zeigt `Reading...` und gibt das Lesen auf, wenn der
  Cursor zu einer anderen Datei geht. Eine Datei, die zu groß ist, um ganz gelesen
  zu werden, wird beim Blättern stückweise gelesen, und jedes Stück wartet noch
  auf das Netzwerk.
- **Anderswo vorgenommene Änderungen** (im Browser, auf dem Smartphone)
  erscheinen erst nach F3 und nachdem der Verzeichnis-Cache abgelaufen ist
  (`--dir-cache-time`).
- **Löschen:** Antworten Sie mit `P` (endgültig) statt mit `T`: Unter Linux ist
  der Papierkorb eines eingehängten Ordners ein `.Trash-`-Verzeichnis (mit
  Ihrer Benutzer-ID) auf dessen oberster Ebene, sodass die Datei im
  Cloud-Speicher verbleiben und weiter Platz belegen würde. Google Drive
  bewahrt von rclone gelöschte Dateien ohnehin im eigenen Drive-Papierkorb auf;
  auf S3 ist eine gelöschte Datei endgültig weg, sofern der Bucket keine
  Versionierung nutzt.
- **Berechtigungen und Eigentümer** werden nicht gespeichert: Das eingehängte
  Dateisystem zeigt für jede Datei dieselben Werte an, und `A` kann sie nicht
  ändern. Zeitstempel bleiben erhalten.
- **Git:** Die Dateiliste zeigt in einem eingehängten Ordner keine Statusbuchstaben, weil
  `git status` das ganze Repository über das Netzwerk liest. Ctrl+G funktioniert dort weiterhin.
- **Google Docs, Sheets und Slides** sind keine normalen Dateien: rclone zeigt
  sie als exportierte Dokumente (`.docx`, `.xlsx`, `.pptx`) mit der Größe 0 an.
  `--drive-skip-gdocs` blendet sie aus.
- **S3 kennt keine echten Verzeichnisse**, sondern nur Dateinamen mit `/`: Ein
  leeres Verzeichnis kann nach dem Aushängen verschwinden, und beim Umbenennen
  oder Verschieben eines Verzeichnisses wird jede enthaltene Datei einzeln
  kopiert und gelöscht.

## Netzwerkfreigaben (SMB, WSL)

Der Baum wird auch in einem über das Netzwerk freigegebenen Ordner im Hintergrund
eingelesen: SMB (`cifs`), SSHFS, WebDAV (`davfs`) und, unter WSL, eine
Windows-Freigabe, die über ihren UNC-Pfad eingehängt ist:

```
sudo mount -t drvfs '\\server\freigabe$' /mnt/freigabe
```

Dort zeigt die Dateiliste, wie in einem rclone-Mount, keine Git-Buchstaben (Ctrl+G
funktioniert weiterhin), anderswo gemachte Änderungen erscheinen nach F3, und der
Treespec wartet nicht auf einen Ordner, der gerade eingelesen wird: Der Cursor folgt
Ihrer Eingabe, sobald die Ordner ankommen. `/`, Tab und Enter warten weiterhin auf
ihr Einlesen. `*`, Branch, Usage und Prune lesen Ordner für Ordner, mit Fortschritt und Esc.
Auch F3, das Springen zu einem Pfad, V und Autoview warten dort nicht.

Nicht erkannt: Eine Freigabe, die in Windows einem Laufwerksbuchstaben zugeordnet ist
(`mount -t drvfs Z: /mnt/z`), sieht von Linux aus wie eine lokale Platte; hängen Sie
sie über ihren UNC-Pfad ein. NFS wird wie eine lokale Platte gelesen.

## Wenn der Dienst ablehnt: Fehler 403

Google Drive begrenzt, wie viele Anfragen es pro Minute annimmt. Auf einem Drive
voller kleiner Dateien und Ordner (Projekt-Backups, `node_modules`,
Editor-Erweiterungen) sind **403-Fehler häufig**: `Quota exceeded`,
`rateLimitExceeded`. rclone wartet und versucht es erneut, also wird alles langsam,
und am Ende kann es aufgeben. Jeder Dateimanager, der über die Einhängung Ordner für
Ordner liest, stößt an dieselbe Grenze.

Was Xylem tut: `*` zeigt, wie viele Anfragen abgelehnt wurden, und fragt nach 100, ob
es weiter versuchen oder aufhören soll; Aufhören lässt den Baum unverändert. Gibt
rclone auf, meldet Xylem das und liest nicht von sich aus Ordner für Ordner, denn das
würde nur noch mehr abgelehnt.

Was hilft, beginnend mit dem ersten Punkt:

- **Nach Ordnern einlesen.** Statt `*` im Stammverzeichnis verwenden Sie `*` auf
  kleineren Ordnern oder öffnen sie mit → oder `+`. Auf einem vollen Drive ist das oft
  der bessere Weg.
- **Eine eigene `client_id`.** Ohne eigene nutzt rclone einen Client, den es mit seinen
  anderen Nutzern teilt, und damit auch das Kontingent. Eine eigene ist kostenlos: Die
  [Anleitung von rclone](https://rclone.org/drive/#making-your-own-client-id) erklärt
  es. Danach autorisieren Sie erneut mit `rclone config`. Die Grenzen Ihres Kontos
  bleiben, aber die Nutzung anderer zählt nicht mehr gegen Sie.
- **Listen länger behalten:** `--dir-cache-time 1h` bei `rclone mount`.
- **Entfernen, was sich neu erstellen lässt.** Weniger Ordner bedeuten weniger
  Anfragen, in jedem Programm.

## Herausfinden, was Ihr Google Drive füllt

Wenn Google Drive ständig nach einem größeren Speicherplan fragt, kann Xylem
Ihnen zeigen, wohin der Platz geht, bevor Sie für mehr Speicher bezahlen.
Hängen Sie das Drive ein, wechseln Sie in sein Wurzelverzeichnis, lesen Sie mit
`*` alles ein (auf einem großen Drive dauert das etwas) und wählen Sie Alt+K →
**Percent** ([Verzeichnisgrößen](info.md)): Jeder Ordner zeigt nun an, welchen
Anteil des übergeordneten Ordners er belegt, samt Balken im Vergleich zum
größten Geschwisterordner. Folgen Sie den längsten Balken hinab zu alten
Backups, Videos und Duplikaten.

Die [Speicherplatzbelegung](usage.md) (Alt+U an der Wurzel des Drives) geht
noch weiter: Sie listet Dateien und Ordner gemeinsam auf, die größten zuerst,
sodass eine einzelne riesige Datei genauso sofort ins Auge fällt wie ein voller
Ordner. Und Branch (`B`) listet alle Dateien eines gesamten Ordners auf:
[Sortiert](sort.md) nach Größe, die größten zuerst (Alt+S, dann `O` für
absteigend und `S` für Größe), stehen die größten Dateien ganz oben.

Einige Dinge zählen zum Speicherplan hinzu, ohne im eingehängten Ordner
aufzutauchen:

- **Der Papierkorb von Google Drive** belegt Platz, bis er geleert wird (oder
  30 Tage vergangen sind). `rclone about gdrive:` zeigt Gesamtplatz, belegten
  Platz und den Umfang des Papierkorbs an; ein Einhängen mit
  `--drive-trashed-only` zeigt ausschließlich den Inhalt des Papierkorbs.
- **Gmail und Google Fotos** teilen sich denselben Speicherplatz, während im
  eingehängten Ordner nur die Dateien aus Google Drive erscheinen. Wenn
  `rclone about` deutlich mehr belegten Platz meldet als die Summe im
  eingehängten Ordner, steckt der Rest wahrscheinlich dort.
- **Google Docs, Sheets und Slides** werden mit der Größe 0 angezeigt, neuere
  Dokumente zählen jedoch trotzdem zum Speicherverbrauch.
- **Für Sie freigegebene Dateien** zählen nicht zu Ihrem Kontingent: Sie liegen
  im Speicher ihres jeweiligen Eigentümers.
