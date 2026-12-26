# Berechtigungen und Datum

## Berechtigungen (A)

`A` ändert die Berechtigungen der Datei unter dem Cursor (Ctrl+A: der
markierten Dateien) in oktaler Schreibweise (`644`, `755`) oder so, wie
`chmod` sie nimmt (`u+x`, `go-w`, `a=r`), mehrere Änderungen durch Kommas
getrennt: `u=rwx,go=rx`.

- **Wer:** `u` der Eigentümer, `g` die Gruppe, `o` die anderen, `a` alle drei.
- **Was:** `+` fügt hinzu, `-` nimmt weg, `=` setzt genau. `r`, `w` und `x`; `X`
  ist `x` nur für ein Verzeichnis oder für eine Datei, die jemand schon
  ausführen darf; `s` ist das Set-User-ID- oder Set-Group-ID-Bit und `t` das
  Sticky-Bit. `g=u` gibt der Gruppe, was der Eigentümer hat.
- **Niemand genannt** (`+x`) gilt für alle drei, abzüglich dessen, was Ihre
  umask zurückhält, wie bei `chmod`: Mit einer umask von 022 lässt `+w` nur
  den Eigentümer schreiben.
- **Jede Datei geht von ihren eigenen Berechtigungen aus:** `u+x` auf den
  markierten Dateien fügt jeder dieses eine Bit hinzu und lässt den Rest
  jeder Datei, wie er war.
- **Ein falscher Text wird ganz abgelehnt**, bevor sich eine Datei ändert.
  Symbolische Links werden übersprungen.

Die Ergebnisse wurden mit dem `chmod` von GNU unter Linux verglichen. Wie
dort behält `=` bei einem Verzeichnis dessen Set-ID-Bits, sofern sie nicht
genannt werden.

Unter Windows bearbeitet `A` die Attribute R, H, S und A: `RA`
setzt genau diese, `+H -A` schaltet einzelne ein oder aus. In der Dateiliste
werden sie als `r-sa` angezeigt. Siehe [Windows](windows.md).

## Neues Datum (N)

`N` ändert das Änderungsdatum der Datei oder des Verzeichnisses (Ctrl+N: der
markierten Dateien). Die Eingabezeile ist mit dem aktuellen Datum in Ihrem
Format vorausgefüllt; sie akzeptiert auch `now` und `today`. Wird nur das Datum
angegeben (ohne `HH:MM`), behält jede Datei ihre eigene Uhrzeit bei.
Symbolische Links werden übersprungen (das Datum würde sonst das der Zieldatei
ändern).

Das angebotene Datum ist das der Uhr und erscheint markiert: Eine Eingabe
ersetzt es, Backspace löscht es, und eine Pfeiltaste, Pos1 oder Ende lässt es
bearbeiten.

Das Datumsformat wird auf Seite 1 der [Konfiguration](configuration.md)
eingestellt.
