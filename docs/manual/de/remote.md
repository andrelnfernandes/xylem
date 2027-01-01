# Entfernte Rechner (SSH)

Xylem kann die Dateien eines anderen, über SSH erreichbaren Rechners als Baum
anzeigen: entweder allein oder neben dem lokalen Rechner bei [geteiltem
Bildschirm](split.md).

## Verbindung öffnen

Geben Sie die Adresse unter `L` ([Log](treespec.md)) ein oder übergeben Sie sie
beim Start auf der Befehlszeile an `xy`:

- `user@host:` — das Home-Verzeichnis; `user@host:/srv/www` — dieses
  Verzeichnis;
- `ssh://[user@]host[:port][/pfad]` — mit Portangabe oder ohne Benutzernamen
  (wie in Ihrer `~/.ssh/config`).

Xylem startet Ihr eigenes `ssh`-Programm, sodass alles, was Sie im Terminal
nutzen, genauso funktioniert: `~/.ssh/config` (Host-Aliase, Ports, ProxyJump),
Schlüssel, der SSH-Agent und `known_hosts`. Auf dem entfernten Rechner muss
nichts installiert werden: Xylem spricht SFTP, was jeder SSH-Server beherrscht
(Linux, BSD, macOS, Windows).

Um zurückzukehren, ohne die Adresse erneut einzutippen, speichern Sie den Ordner
als [Lesezeichen](bookmarks.md) (Ctrl+F11) und geben ihm einen Namen.

## Passwörter und Rückfragen

Wenn ssh etwas abfragt, erscheint die Frage in der Fußzeile:

- ein **Passwort** oder die **Passphrase** eines Schlüssels: wird verdeckt
  eingegeben; Enter sendet die Eingabe, Esc bricht die Verbindung ab. Xylem
  reicht sie an ssh weiter und speichert nichts.
- ein **unbekannter Host**: der Host und der Fingerabdruck seines Schlüssels,
  zur Prüfung vor der Antwort `yes` (ssh merkt ihn sich anschließend wie
  gewohnt in `known_hosts`).

`Esc` während des Verbindungsaufbaus bricht ab. Mit Schlüssel und Agent erfolgt
keine Rückfrage.

![ssh fragt in der Fußzeile von Xylem nach dem Passwort für deploy@webserver](../../screenshots/remote-password.png)

## Was funktioniert

Der Baum, das Dateifenster, [Filespec](filespec.md), Branch, Showall,
Markierungen, [der Betrachter](viewer.md), [Ctrl+S und Ctrl+V](search.md),
Autoview, Info (Alt+I), die Anzeigemodi (owner zeigt Benutzer- und Gruppen-IDs
an, da SFTP diese überträgt), [Vergleichen](compare.md) und Öffnen (`O` lädt
eine Kopie herunter und öffnet sie lokal; Änderungen an dieser Kopie bleiben
hier).

**Kopieren** holt Dateien auf diesen Rechner, mitsamt ihren Berechtigungen und
Zeitstempeln (sekundengenau, wie SFTP sie liefert), doch niemand sonst kann sie
hier schreiben: Gruppe und andere verlieren das Schreibrecht. Ein
Windows-Server denkt sich seine Modi aus (`-rw----rwx`), daher kommen seine
Dateien als `644` an. Bei geteiltem Bildschirm
wird das Fenster dieses Rechners als Ziel vorgeschlagen. Alt+C (mit Pfaden)
funktioniert ebenfalls, wobei die Pfade an der Wurzel des entfernten Fensters
beginnen.

![Geteilter Bildschirm: links drei markierte Backups auf dem entfernten Rechner, gleich in einen Ordner dieses Rechners, rechts, kopiert](../../screenshots/remote.png)

**Umbenennen** (eine Datei, ein Verzeichnis oder die markierten Dateien mit
einer Maske) und **Verzeichnis erstellen** funktionieren auf dem entfernten
Rechner wie hier. Eine Umbenennung ersetzt nie eine Datei, ohne zu fragen;
nach einem Ja ersetzt der Server sie in einem Schritt, wenn er es kann
(OpenSSH kann es), sonst sagt Xylem das und lässt beide stehen.

**Kopieren auf den entfernten Rechner** funktioniert ebenfalls: aus dem
Fenster dieses Rechners; bei geteiltem Bildschirm wird das entfernte Fenster
als Ziel vorgeschlagen; oder Sie geben einen Pfad des entfernten Fensters oder
seine Adresse ein (`benutzer@host:/srv/www`, innerhalb des Ordners, mit dem das
Fenster geöffnet wurde). Jede Datei wird in eine temporäre Datei neben dem Ziel
geschrieben, auf ihre Größe geprüft, erhält ihre Berechtigungen (ohne setuid
und setgid) und ihr Datum und wird erst dann an ihren Platz gesetzt; Esc
entfernt die temporäre Datei. Kopieren innerhalb des entfernten Rechners
funktioniert genauso. Symbolische Links werden dort nicht neu angelegt, und
das wird gemeldet.

**Verschieben** funktioniert in alle Richtungen: von hier auf den entfernten
Rechner und zurück (das Original wird erst entfernt, wenn die Kopie an ihrem
Platz und geprüft ist) und innerhalb des entfernten Rechners (dort eine
Umbenennung). **Löschen**, **Prune** und dieselben Aktionen in Usage
funktionieren ebenfalls. Auf einem entfernten Rechner gibt es **keinen
Papierkorb**: Die Rückfrage sagt das, und Oops hat nichts wiederherzustellen.
Nichts wird über einen symbolischen Link entfernt: Ein Link wird als er selbst
entfernt. Prune lässt andere Datenträger aus, die im Zweig eingehängt sind;
sie werden über die `statvfs`-Erweiterung von OpenSSH unterschieden, und auf
einem Server ohne sie wird Prune abgelehnt.

**Berechtigungen** nehmen oktale Werte (`644`) an oder die Form von `chmod`
(`u+x`), wie ein Unix-Rechner, auch von Windows aus. Die umask jenes Rechners
ist nicht bekannt, deshalb muss eine Änderung dort jemanden nennen (`a+x`,
nie `+x`); **Datum ändern** setzt das Datum auf die Sekunde genau. Keins
von beiden wirkt über einen symbolischen Link. [Duplikate](duplicates.md)
funktioniert dort ebenfalls.

**Bearbeiten** (`E`) funktioniert ebenfalls: siehe [Eine Datei auf dem
entfernten Rechner bearbeiten](#eine-datei-auf-dem-entfernten-rechner-bearbeiten).
Ebenso **eXecute**: siehe [Einen Befehl auf dem entfernten Rechner
ausführen](#einen-befehl-auf-dem-entfernten-rechner-ausführen).
F3 liest ein Verzeichnis neu ein; eine automatische Aktualisierung gibt es
nicht.

**F8** in einem entfernten Fenster öffnet ein zweites Fenster auf dem lokalen
Rechner (in dem Ordner, in dem Xylem gestartet wurde), sodass Sie beide Seiten
nebeneinander haben.

## Eine Datei auf dem entfernten Rechner bearbeiten

`E` auf einer Datei eines entfernten Fensters öffnet sie in Ihrem Editor, und
wenn der Editor geschlossen wird, wird die Datei auf dem Server mit dem
überschrieben, was Sie gespeichert haben. Die
[Schritt-für-Schritt-Anleitung](howto-ssh-edit.md) zeigt es an der
Konfigurationsdatei eines Servers.

### Was passiert

1. Xylem lädt die Datei herunter. Die Fußzeile zeigt `Downloading <name> from <dest>...`
   (`<dest>` ist `user@host` oder `docker:container` bei einem Container).
   **Esc** bricht den Download ab, und nichts bleibt zurück:
   `Download of <name> cancelled`.
2. Die Datei öffnet sich in Ihrem Editor, aus einer Kopie auf diesem Rechner,
   genau wie `E` es hier tut: [derselbe Editor, Rahmen und dasselbe
   Thema](execute.md). Eine Binärdatei braucht wie hier einen Hex-Editor.
3. Sie bearbeiten und speichern im Editor und beenden ihn dann. (Ein Editor im
   Rahmen, `editor_in_frame`, funktioniert genauso. Endet der Download einer
   anderen Datei, während ein Editor im Rahmen offen ist, wartet dieser, bis
   jener Editor geschlossen wird.)
4. Xylem liest die Kopie zurück. Wenn sie sich geändert hat, zeigt die
   Fußzeile `Sending <name> to <dest>...`, und die Datei auf dem Server wird
   überschrieben.
5. Xylem liest die Datei vom Server zurück und prüft, dass sie genau die
   gesendeten Bytes enthält. Erst dann zeigt die Fußzeile
   `Saved <name> on <dest>`, die Kopie wird gelöscht, und das Fenster zeigt die
   neue Größe und das neue Datum. Zeigte der Betrachter (`V`) diese Datei an,
   zeigt er den neuen Text.

Der Editor muss **warten**, bis Sie die Datei schließen. Terminal-Editoren
(`vim`, `nano`, `nvim`, `micro`) tun das. Grafische kehren sofort zurück,
sofern man es ihnen nicht anders sagt: `code --wait`, `subl -w`, `gedit -s`.
Stellen Sie das auf Seite 1 von **F12** ein (oder in `$VISUAL`). Wartet der
Editor nicht, findet Xylem die Kopie unverändert und meldet `No changes;
nothing sent (if the editor did not wait, set it to wait, e.g. code --wait)`.
Nichts geht verloren: Die Kopie wurde gelöscht, also drücken Sie erneut `E`,
nun mit einem Editor, der wartet.

### Die Datei selbst wird überschrieben

Xylem öffnet die vorhandene Datei auf dem Server zum Schreiben, leert sie und
schreibt den neuen Inhalt. Es schreibt nie eine temporäre Datei, die dann über
das Original umbenannt wird, wie es Kopieren tut. So behält die Datei, was sie
zu dieser Datei macht: Eigentümer, Gruppe, Berechtigungen, SELinux-Label und
ihre harten Links. Deshalb bleibt `/etc/nginx/nginx.conf`, eine Datei, die nur
root lesen kann, nach einer Bearbeitung für dieselben Benutzer lesbar.

Der Preis: Das Schreiben ist nicht atomar. Für einen Moment ist die Datei leer
oder halb geschrieben. Ein Programm, das sie genau dann liest, sieht das.
Deshalb **lässt sich das Senden nicht mit Esc abbrechen** (ein Abbruch ließe
die Datei abgeschnitten zurück), und deshalb wird das Beenden von Xylem
währenddessen abgelehnt: `Sending <name> to <dest>; quit when it is saved`.
Eine Datei bis 1 MiB ist in deutlich unter einer Sekunde übertragen. Ein
Senden, das nicht endet (ein Server, der nicht mehr antwortet), darf Xylem
nicht offen halten; ein erneutes Beenden während desselben Sendens fragt
daher: `The send of <name> to <dest> has not finished; quitting now may leave
it cut on the server. Quit anyway?` **Yes** beendet (Alt+Q in dessen
Verzeichnis), und die Datei auf dem Server kann abgeschnitten zurückbleiben;
**No** bleibt.

### Die Grenze von 1 MiB

Sowohl die Datei auf dem Server als auch die bearbeitete Kopie sind auf
**1 MiB** (1.048.576 Bytes) begrenzt. Das ist für Konfigurationsdateien,
Skripte und Notizen gedacht und begrenzt die Zeit, in der eine Datei zum
Überschreiben geöffnet ist. Die Grenze ist fest: Es gibt keine Option dafür.

- Eine größere Datei auf dem Server wird nicht heruntergeladen:
  `Too large to edit on the remote machine (over 1 MiB): Copy it here, edit, Copy it back`.
- Eine Kopie, die im Editor über 1 MiB gewachsen ist, wird nicht gesendet:
  `The copy is over 1 MiB; not sent. It stays at <copy>`.

### Symbolische Links und andere Dateien

Einem symbolischen Link wird gefolgt: Bearbeitet wird die Datei, auf die er
zeigt, und die Fußzeile sagt, welche: `Editing <path> on <dest>`. Andere Namen
derselben Datei (ein Link in `sites-enabled` auf eine Datei in
`sites-available`) landen am selben Ort. Der Link selbst wird nicht verändert.

Ein Link, der ins Leere zeigt, ein Verzeichnis und jede Datei, die keine
reguläre Datei ist (ein Gerät, ein Socket), werden abgelehnt:
`Cannot edit on <dest>: <reason>`, wobei der Grund `not a regular file` sein
kann.

### Wann nichts gesendet wird

Xylem sendet nichts und sagt, warum, wenn:

- **die Kopie unverändert ist** oder Sie nicht gespeichert haben:
  `No changes; nothing sent ...` wie oben.
- **die Kopie gelöscht wurde**, während Sie bearbeitet haben: `The copy was
  deleted; nothing sent to <dest>`.
- **die Kopie größer als 1 MiB ist**, wie oben.
- **der Editor mit einem Fehler beendet wurde**, etwa mit Vims `:cq`, was
  „nicht speichern“ bedeutet, im Rahmen oder nicht: `The editor exited with
  <status>; nothing sent. Your copy stays at <copy>`.
- **die Kopie leer ist.** Eine leere Datei kann gewollt oder ein Versehen sein,
  daher fragt Xylem: `The copy of <name> is empty. Empty it on <dest>?` Ein
  Nein (oder Esc) meldet `Nothing sent to <dest>. Your copy stays at <copy>`.

### Auf dem Server geändert, während Sie bearbeitet haben

Vor dem Schreiben vergleicht Xylem, was der Server hat, mit dem, was es
heruntergeladen hat (nach den Bytes, nicht nach dem Datum, das ein Server
womöglich nicht aktualisiert). Unterscheiden sie sich, hat jemand oder etwas
die Datei inzwischen geändert, und das Schreiben würde diese Änderung
verlieren. Die Frage lautet `<name> changed on <dest> while you edited it.
Overwrite it?`, mit zwei Möglichkeiten:

| Auswahl | Was sie tut |
|---|---|
| Overwrite | schreibt Ihre Kopie über das, was der Server jetzt hat |
| Do not send | sendet nichts: `Not sent. Your copy stays at <copy>` |

Esc entspricht Do not send. Es gibt keinen Diff. Wenn Sie nicht wissen, was
sich geändert hat, wählen Sie Do not send, sehen Sie sich die Datei auf dem
Server an (öffnen Sie sie mit `V`) und entscheiden Sie dann.

### Wenn das Senden fehlschlägt: die aufbewahrte Kopie

Wird das Senden nicht abgeschlossen, zeigt die Fußzeile
`Not saved on <dest>: <reason>. Your copy stays at <copy>`, und die Kopie wird
mit Ihren Änderungen aufbewahrt. Der Grund ist das, was der Server oder die
Verbindung gemeldet hat: `Permission denied`, `No such file`, eine
abgebrochene Verbindung. Er kann auch `the server has other bytes than those
sent` lauten, wenn das Zurücklesen nicht übereinstimmt; die Datei auf dem
Server ist dann in einem unbekannten Zustand, sehen Sie sie sich also vor allem
anderen an.

Drücken Sie erneut `E` auf derselben Datei. Xylem fragt
`<name> has a copy not sent to <dest>. Send it, or download again?`:

| Auswahl | Was sie tut |
|---|---|
| Send it | sendet die Kopie erneut, ohne den Editor zu öffnen |
| Download again | löscht die Kopie und lädt die Datei neu herunter |
| Cancel (oder Esc) | lässt alles, wie es ist |

Bei „Send it“ wird mit dem **ersten** Download verglichen, sodass eine
Änderung auf dem Server seitdem erkannt wird: Die Frage wird zu
`<name> changed on <dest> since you opened it (a send that failed, or someone
else). Overwrite it?`, mit denselben zwei Möglichkeiten. Solange die Kopie im
Editor offen ist, meldet `E` `<name> is open in the editor`. Solange ein
anderer Download oder ein anderes Senden läuft, meldet es
`Wait for the remote edit in progress`.

Aufbewahrte Kopien werden beim Beenden von Xylem gelöscht, daher warnt das
Beenden zuerst: `1 edited copy was not sent to the remote machine and will be
lost. Quit anyway?` (`<n> edited copies were ...` bei mehreren). **No** bleibt;
kopieren Sie die benötigte Kopie von ihrem Pfad oder senden Sie sie mit `E`,
und beenden Sie dann. Dieselbe Frage ersetzt `Quit?` (auch bei Alt+Q). Nach
einem laufenden Senden wird nicht gefragt: Xylem beendet sich nicht, bevor es
endet, es sei denn, Sie beenden zweimal (siehe „Die Datei selbst wird
überschrieben“ oben).

### Eine abgebrochene Verbindung

Ist die Verbindung abgebrochen, während der Editor offen war (ein Laptop im
Ruhezustand, ein VPN, das sich neu verbunden hat), öffnet Xylem vor dem Senden
eine neue zur selben Adresse: `Connecting to <dest> to send <name>... (Esc
cancels)`. Fragt ssh nach einem Passwort, erscheint die Frage wie gewohnt.
**Esc** bricht die Verbindung ab: Die Fußzeile zeigt `Not saved on <dest>:
cancelled. Your copy stays at <copy>`, und `E` auf der Datei bietet an, sie zu
senden.

### Berechtigungen

Geschrieben wird mit dem Login, mit dem Sie sich verbunden haben, wie es mit
`ssh` auch wäre. Xylem verwendet nie `sudo` und fragt nie danach. Als **root**
funktioniert alles. Mit einem anderen Login wird eine Datei, die Sie nicht
schreiben dürfen, trotzdem heruntergeladen und bearbeitet, und die Ablehnung
zeigt sich beim Senden, wobei die Kopie aufbewahrt wird:
`Not saved on <dest>: Permission denied. Your copy stays at <copy>`. Um
Systemdateien zu bearbeiten, verbinden Sie sich mit einem Login, das sie
schreiben darf (`root@host:/etc`).

### Die Kopie und Geheimnisse

Die Kopie liegt in einem privaten Ordner dieses Laufs von Xylem (`edit-<n>` in
seinem Laufzeitverzeichnis, Modus `0700`), und die Datei der Kopie hat den
Modus `0600`, sodass andere Benutzer dieses Rechners sie nicht lesen können,
auch wenn die Datei auf dem Server eine `.env` oder ein Schlüssel ist. Sie wird
gelöscht, sobald das Senden geprüft ist oder wenn es nichts zu senden gibt, und
jede aufbewahrte Kopie wird beim Beenden von Xylem gelöscht. Die Kopie trägt
den echten Namen der Datei, sodass der Editor die richtige Syntax wählt; der
Server entscheidet nie, wo auf diesem Rechner die Kopie landet.

### Öffnen (`O`) ist nicht Bearbeiten

`O` auf einem entfernten Rechner öffnet eine **Kopie** in dem Programm, das
Ihr System für diesen Dateityp verwendet. Nichts geht zurück, wie auch immer
Sie speichern: Die Meldung sagt es, `Opened a copy; changes stay here (use E
to edit on <dest>)` (`Opened <n> copies; ...` bei mehreren Dateien). Verwenden
Sie `E`, um die Datei auf dem Server zu ändern.

### Container

`E` in einem `docker://`-Fenster funktioniert genauso, über den `sftp-server`
des Containers. Eine Datei in einem eingebundenen Ordner dieses Rechners
(`-v`) wird dort überschrieben und ist eine Datei dieses Rechners.

### Die Meldungen

| Meldung | Was sie sagt |
|---|---|
| `Downloading <name> from <dest>...` | die Datei wird geholt; Esc bricht ab |
| `Download of <name> cancelled` | Sie haben Esc gedrückt; nichts wurde behalten |
| `Wait for the remote edit in progress` | immer nur ein Download oder Senden |
| `<name> is open in the editor` | erneut `E` auf einer Datei, die bearbeitet wird |
| `Editing <path> on <dest>` | die Datei war ein Link: das ist der echte Pfad |
| `Cannot edit on <dest>: <reason>` | die Datei konnte nicht geholt oder die Kopie nicht angelegt werden |
| `Too large to edit on the remote machine (over 1 MiB): ...` | die Datei auf dem Server ist größer als 1 MiB |
| `No changes; nothing sent (...)` | die Kopie ist wie heruntergeladen |
| `The copy was deleted; nothing sent to <dest>` | die Kopie ist weg |
| `The copy is over 1 MiB; not sent. It stays at <copy>` | die Bearbeitung ist zu groß geworden |
| `The editor exited with <status>; nothing sent. Your copy stays at <copy>` | der Editor wurde mit einem Fehler beendet |
| `The copy of <name> is empty. Empty it on <dest>?` | bei einer leeren Kopie wird nachgefragt |
| `Nothing sent to <dest>. Your copy stays at <copy>` | Sie haben das Leeren abgelehnt |
| `Connecting to <dest> to send <name>... (Esc cancels)` | die Verbindung ist abgebrochen und wird neu aufgebaut |
| `Sending <name> to <dest>...` | die Datei wird überschrieben; kein Esc |
| `Sending <name> to <dest>; quit when it is saved` | Xylem beendet sich nicht während eines Sendens |
| `The send of <name> to <dest> has not finished; quitting now may leave it cut on the server. Quit anyway?` | Sie beenden erneut während desselben Sendens |
| `Saved <name> on <dest>` | überschrieben und zurückgelesen: es ist, was Sie gespeichert haben |
| `Not saved on <dest>: <reason>. Your copy stays at <copy>` | das Senden ist fehlgeschlagen; die Kopie wird aufbewahrt |
| `<name> changed on <dest> while you edited it. Overwrite it?` | die Datei auf dem Server ist nicht die heruntergeladene |
| `<name> changed on <dest> since you opened it (...). Overwrite it?` | dasselbe, bei einem erneuten Senden |
| `Not sent. Your copy stays at <copy>` | Sie haben Do not send gewählt |
| `<name> has a copy not sent to <dest>. Send it, or download again?` | `E` auf einer Datei mit aufbewahrter Kopie |
| `Opened a copy; changes stay here (use E to edit on <dest>)` | `O` auf einem entfernten Rechner |

## Einen Befehl auf dem entfernten Rechner ausführen

**X** in einem entfernten Fenster fragt wie hier nach einer Zeile und führt sie
**auf dem entfernten Rechner** aus, im Ordner des Fensters, als der Benutzer,
mit dem Sie sich angemeldet haben (root, wenn Sie sich als root angemeldet
haben). Zum Beispiel:

```
nginx -t && systemctl reload nginx
sshd -t
systemctl restart %f        (mit dem Cursor auf einer .service-Datei)
chmod 640 %t
```

`%f`, `%t` und `%d` werden zu den Pfaden des Rechners, jeweils in einfachen
Anführungszeichen, und `%%` zu einem `%`. Die Zeile läuft mit `sh`, nicht mit
der Login-Shell. Ein Name mit einem NUL-Byte lässt den Befehl ablehnen: "A name
with a NUL byte cannot go into a command". Gibt es den Ordner des Fensters
nicht mehr, läuft nichts, und der Exit-Status ist 1.

Am Ende zeigt Xylem "Press Enter to return to Xylem", wie bei einem lokalen
`X`. Eine Zeile, die mit `@` beginnt, bleibt aus dem Verlauf, und der Verlauf
funktioniert wie zuvor. Der Exit-Status 255 über ssh zeigt "Command finished
with exit status: 255 (also ssh's own code: the connection may have failed)".
Danach lesen die Fenster auf diesem Rechner ihre Ordner neu ein.

Eine sehr lange Zeile (zum Beispiel `%t` mit vielen Hunderten markierter
Dateien) kann vom System mit "Argument list too long" abgelehnt werden;
markieren Sie weniger Dateien oder verwenden Sie ein Muster auf dem Server.

Unter Linux und macOS nutzt der Befehl die bereits offene Verbindung mit,
sodass das Passwort nicht erneut abgefragt wird; unter Windows fragt ssh im
Terminal danach. In einem `docker://`-Fenster läuft die Zeile im Container,
als der `exec`-Benutzer (der in der Adresse, falls angegeben).

Ein Windows-Server wird abgelehnt: "eXecute needs a Unix shell on the remote
machine". Batch, Alt+O und die Archive gibt es dort noch nicht: "Not yet on a
remote machine: archives and Batch come later".

## Das Terminal auf dem entfernten Rechner

**Alt+X** in einem entfernten Fenster öffnet eine Shell auf diesem Rechner
(`ssh -t`), beginnend im Verzeichnis des Fensters; in einem lokalen Fenster wie
gewohnt die lokale Shell (jede läuft weiter, während die andere sichtbar ist).
Unter Linux und macOS nutzt die entfernte Shell die bereits bestehende
Verbindung mit, sodass das Passwort nicht erneut abgefragt wird; unter Windows
fragt ssh im Terminal danach.

![Die Shell des entfernten Rechners unter seinem Verzeichnisbaum, nach cd logs: der Baum ist ihr nach logs gefolgt](../../screenshots/remote-terminal.png)

Der Baum folgt dem `cd` der entfernten Shell, wenn diese ihr Verzeichnis über
die Sequenz OSC 7 meldet. Viele Systeme tun dies bereits; für bash fügen Sie
Folgendes in die `~/.bashrc` **auf dem entfernten Rechner** ein:

```bash
PROMPT_COMMAND='printf "\033]7;file://%s%s\007" "$HOSTNAME" "$PWD"'
```

Xylem tippt niemals automatisch Befehle in eine entfernte Shell (es kann nicht
erkennen, ob dort gerade ein Programm läuft), und Alt+O sowie `$XY_TAGGED`
stehen nur für lokale Terminals zur Verfügung. Beim Beenden mit geöffnetem
entfernten Terminal fragt Xylem zuerst nach.

## Beim Login gestartetes tmux oder screen

Manche Benutzer starten beim Einloggen per SSH automatisch tmux (oder screen)
aus der `~/.bashrc` auf dem entfernten Rechner, damit eine abgebrochene
Verbindung (instabiles WLAN, sich neu verbindendes VPN) laufende Programme
nicht beendet: Ein erneutes Einloggen nimmt dieselbe Sitzung wieder auf. Zum
Beispiel:

```bash
if [ -n "$SSH_CONNECTION" ] && [ -z "$TMUX" ]; then
    tmux attach-session -t remote 2>/dev/null || tmux new-session -s remote
fi
```

Dann öffnet sich auch das entfernte Terminal von Xylem innerhalb von tmux.
Alles funktioniert, außer dass **der Baum dem `cd` der Shell nicht folgt**:
tmux sitzt zwischen der Shell und Xylem, behält die Sequenz OSC 7 für sich und
reicht sie nicht weiter.

Die entfernte Shell von Xylem startet genau wie die lokale mit gesetztem
`XY_TERMINAL=1`, sodass das Login-Skript beide Fälle unterscheiden kann. Wenn
Sie diese Prüfung zur Bedingung hinzufügen, bleibt tmux für Ihr normales `ssh`
erhalten und wird ausgelassen, wenn Xylem sich verbindet:

```bash
if [ -n "$SSH_CONNECTION" ] && [ -z "$TMUX" ] && [ -z "$XY_TERMINAL" ]; then
    tmux attach-session -t remote 2>/dev/null || tmux new-session -s remote
fi
```

Innerhalb von Xylem benötigt die Shell kein tmux, um weiterzulaufen: Sie bleibt
aktiv, solange Xylem geöffnet ist, und falls die Verbindung abbricht, schließt
sich ohnehin auch das entfernte Fenster.

## Container (Docker, Podman)

Ein Container auf diesem Rechner öffnet sich genauso, ohne `sshd` darin:

- `docker://container` — sein Arbeitsverzeichnis; `docker://container/app` —
  dieses Verzeichnis; `docker://benutzer@container/app` — als dieser Benutzer
  (`docker exec -u`).

Xylem ruft `docker exec` auf und startet im Container dessen eigenen
`sftp-server`, dasselbe Programm, das ein SSH-Server verwendet. Die meisten
Images haben ihn nicht: Installieren Sie ihn im Container (`apk add
openssh-sftp-server` unter Alpine, `apt install openssh-sftp-server` unter
Debian und Ubuntu, `dnf install openssh-server` unter Fedora), sonst meldet
Xylem, dass er fehlt. Das Image braucht `sh`; Distroless-Images fallen daher weg.

Alles oben Beschriebene funktioniert dort wie auf einem entfernten Rechner, und
**Alt+X** öffnet eine Shell im Container, im Ordner des Fensters. Mit
**Podman** starten Sie Xylem mit `XY_DOCKER=podman`. `DOCKER_HOST` und
Docker-Kontexte gelten wie gewohnt.

Xylem ruft immer nur `docker exec` auf: Es startet, ändert oder lädt keinen
Container. Was Sie schreiben, landet im Container, außer in Ordnern, die von
diesem Rechner eingebunden sind (`-v`): Das sind Dateien dieses Rechners.

Für Google Drive, S3 und andere Cloud-Dienste siehe [Cloud-Speicher](cloud.md).
