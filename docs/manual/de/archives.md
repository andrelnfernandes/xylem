# Archive

## Ein Archiv öffnen (Alt+F5)

Alt+F5 im Dateifenster öffnet als Baum und schreibgeschützt:

- `.zip`, sowie `.jar`, `.war` und `.apk`;
- `.7z` (verschlüsselte 7z-Archive werden nicht unterstützt);
- `.tar`, unkomprimiert oder komprimiert mit gzip (`.tar.gz`, `.tgz`), xz
  (`.tar.xz`, `.txz`), bzip2 (`.tar.bz2`, `.tbz2`) oder zstd (`.tar.zst`).

Wenn der Name keines davon angibt, entscheiden die ersten 512 Bytes: Eine
Datei, die wie ein ZIP beginnt, öffnet sich als ZIP, gleich welche Endung sie
hat. Office- und OpenDocument-Dateien (`.xlsx`, `.docx`, `.pptx`, `.odt`,
`.ods`), `.epub`, `.cbz`, `.whl`, `.nupkg`, `.vsix`, `.ipa` und `.kmz` sind
ZIPs: Alt+F5 zeigt das XML und die Bilder darin, und Copy holt sie heraus.
Ein umbenanntes 7z und ein unkomprimiertes TAR (`ustar` bei Byte 257) öffnen
sich genauso. Ein komprimiertes TAR wird nicht erraten (ein `.gz` kann alles
enthalten), und eine selbstentpackende `.exe` wird abgelehnt: Ihr ZIP folgt
nach dem Programm. Enter und View öffnen eine `.xlsx` weiterhin als Tabelle
und ein `.epub` als Buch.

Navigation, [Filespec](filespec.md), Branch, Showall, Markierungen,
[Betrachter](viewer.md), [Ctrl+S](search.md) und [Vergleichen](compare.md)
funktionieren darin wie gewohnt, und [Kopieren](copy-move.md) (auch Ctrl+C und
Alt+C mit Pfaden) entpackt die Dateien. Wie in XTreeGold und ZTreeWin
entpackt `E` die Datei, `Ctrl+E` die markierten Dateien und `Alt+E` die
markierten Dateien mit ihren Pfaden: Sie entsprechen C, Ctrl+C und Alt+C, und
das Menü zeigt Extract statt Edit. Außerhalb eines Archivs ist `E` Edit. `Esc`
im Baum schließt das Archiv und kehrt zum Ausgangspunkt zurück.

Aus Sicherheitsgründen werden Einträge mit `..` oder einem absoluten Pfad
ignoriert, und symbolische Links innerhalb von Archiven werden niemals
entpackt.

Ein komprimiertes TAR hat keinen Index, deshalb wird beim Öffnen alles entpackt.
Das geschieht im Hintergrund: Die Fußzeile zeigt den Fortschritt, `Esc` bricht ab,
und der Rest von Xylem reagiert weiter; das Fenster wechselt, sobald es fertig ist.
Ein Archiv mit mehr als 1.000.000 Einträgen wird abgelehnt.

## Ein Archiv erstellen (F5 / Ctrl+F5)

Erstellt eine `.zip`-, `.tar`-, `.tar.gz`- oder `.tgz`-Datei (je nach dem von
Ihnen eingegebenen Namen) mit der aktuellen Datei oder den markierten Dateien;
Die Eingabezeile öffnet leer: F2 setzt den angebotenen
Namen ein (die Datei oder der Ordner mit `.tar.gz`), und bei einem getippten
Namen [wählt F2 den Ordner aus](picker.md). Die Pfade im Archiv sind relativ zur
Wurzel der Liste, genau wie bei Alt+C: In einer Branch-Ansicht bleiben
Unterordner erhalten. Der Fortschritt wird angezeigt und `Esc` bricht ab; das
Archiv wird zunächst in eine temporäre Datei geschrieben und erhält erst am
Ende seinen endgültigen Namen. Symbolische Links werden als Links gespeichert.

Wenn eine Datei mit diesem Namen existiert, fragt Xylem, ob sie ergänzt oder
ersetzt werden soll (`Add` / `Replace` / `No`; siehe
[Zu einem Archiv hinzufügen](#zu-einem-archiv-hinzufügen)).
Bei Replace bleibt die alte Datei, bis das neue Archiv geprüft ist, und wird
dann in einem Schritt ersetzt, unter Beibehaltung ihrer Berechtigungen.
Ändert sich die alte Datei, während die neue geschrieben wird, bleibt sie,
und die neue wird verworfen. Ein Ordner, ein symbolischer Link oder eine Datei
mit weiteren Hardlinks wird nicht ersetzt: Der Link würde zu einer
gewöhnlichen Datei, und die anderen Namen behielten den alten Inhalt.
Dieselbe Prüfung schützt einen freien Namen: Taucht dort inzwischen eine
Datei auf, wird sie nicht überschrieben.

Bevor das Archiv seinen Namen erhält, liest Xylem es von der Festplatte zurück
und vergleicht jeden Eintrag mit dem, was hineinging: dieselben Namen in
derselben Reihenfolge, dieselben Größen, derselbe SHA-256 des Inhalts
(berechnet, während jede Datei gelesen wurde) und dieselben Linkziele. Weicht
etwas ab, wird das Archiv gelöscht, und die Meldung nennt den Eintrag, der
nicht übereinstimmte. Die Fußzeile zeigt das als „Checking the archive“;
auch hier bricht `Esc` ab. Bei 760 MB dauerte es etwa 1 Sekunde, gegenüber
etwa 20 Sekunden für das Schreiben einer `.zip`- oder `.tar.gz`-Datei.

Eine Datei, die sich während des Lesens ändert, kommt so hinein, wie sie
gelesen wurde, und die Meldung zählt sie („changed while being read“). In
einem TAR, dessen Header die Größe vor den Daten angibt, kommen genau so viele
Bytes hinein: Eine gewachsene Datei wird bei ihrer früheren Größe
abgeschnitten, eine geschrumpfte mit Nullen aufgefüllt, damit das Archiv
lesbar bleibt. Ein FIFO oder eine andere Spezialdatei wird mit einer
Fehlermeldung aus einem ZIP weggelassen, statt auf einen Schreiber zu warten.

### Zu einem Archiv hinzufügen

`Add` schreibt neben dem alten ein neues Archiv, zuerst mit den neuen Dateien
und dann mit jedem Eintrag des alten Archivs, und setzt es nach der Prüfung an
die Stelle des alten. In das alte Archiv wird nie geschrieben: `Esc`, ein
Fehler oder eine fehlgeschlagene Prüfung lassen es Byte für Byte, wie es war.
Ein alter Eintrag mit dem Namen einer neuen Datei wird weggelassen, und die
Meldung zählt ihn („replaced by a new file of the same name“); lässt sich die
neue Datei nicht lesen, ersetzt ihn nichts, und er wird kopiert.

- **ZIP**: Die alten Einträge werden kopiert, ohne sie zu entpacken, sodass
  ihre Kompression, Datumsangaben und Berechtigungen bleiben, ebenso Einträge,
  die Xylem nicht lesen kann (verschlüsselt oder mit BZip2 komprimiert). Der
  Kommentar des Archivs bleibt.
- **TAR**: Jeder alte Eintrag wird als Bytes kopiert, mit seinen Datensätzen
  für lange Namen, PAX und Sparse-Dateien. Eine `.tar.gz` wird entpackt und
  neu komprimiert.
- **Die Prüfung** vergleicht die neuen Dateien wie oben. Ein kopierter
  ZIP-Eintrag muss Namen, Größe, CRC-32 und komprimierte Größe behalten, und
  seine komprimierten Bytes werden bis zum Ende gelesen. Ein kopierter
  TAR-Eintrag muss sich mit denselben Bytes zurücklesen lassen.

Das alte Archiv kann von überall stammen, daher lehnt Xylem das Hinzufügen
ab, wenn:

- sein Inhalt nicht dem entspricht, was sein Name sagt (ein TAR namens
  `.zip`);
- ein ZIP zwei Einträge desselben Namens enthält: Einer davon ginge verloren;
- ein TAR-Eintrag ein Hardlink auf einen Namen ist, den eine neue Datei
  ersetzt: Der Link zeigte dann auf den neuen Inhalt;
- es mehr als 1.000.000 Einträge enthält oder ein TAR-Header eine falsche
  Prüfsumme oder einen langen Namen oder PAX-Datensatz über 1 MiB hat;
- auf der Festplatte weniger Platz frei ist als altes Archiv plus neue
  Dateien zusammen.

Einträge mit einem Namen, den Xylem nicht auflistet (`..` oder ein absoluter
Pfad), werden unverändert kopiert, und die Meldung zählt sie. Das neue Archiv
erhält die Berechtigungen des alten; sein Besitzer ist, wer Xylem ausführt, da
nur root eine Datei einem anderen Benutzer geben kann. Ein in Alt+F5 offenes
Archiv wird nach einem Add nicht neu gelesen: Verlassen Sie es und öffnen Sie
es erneut.

### Dateien in ein Archiv verschieben (F4)

`F4` in der Eingabezeile wechselt zwischen Kopieren der Dateien ins Archiv und
Verschieben: Die Eingabezeile zeigt dann `ARCHIVE and DELETE`. Die Wahl wird
nicht behalten, jedes F5 beginnt also mit Kopieren. Enter fragt zuerst nach,
mit der Anzahl der Dateien und ihrer Größe.

Die Originale werden erst gelöscht, wenn das Archiv die Prüfung oben bestanden
und seinen Namen erhalten hat. Jede Datei wird dann noch einmal angesehen und
nur gelöscht, wenn sie noch die Größe, Änderungszeit und Art (unter Unix auch
den Inode) hat, die sie vor dem Lesen hatte. Eine Datei, die sich geändert
hat, inzwischen oder seitdem, bleibt, und die Meldung zählt sie („kept,
changed while archiving“). Eine Datei, die nicht gelesen werden konnte, ist
nicht im Archiv und wird daher auch nicht gelöscht. Ein symbolischer Link wird
als Link gelöscht; sein Ziel bleibt. Leer gewordene Ordner bleiben; Prune
entfernt sie.

Die Dateien kommen in den Papierkorb, wenn die Option „in den Papierkorb
löschen“ (F12) an ist, wie beim Löschen, und Oops holt sie zurück. Bis die
Prüfung endet, lassen `Esc` oder eine fehlgeschlagene Prüfung jedes Original
an seinem Platz und kein Archiv zurück; hat das Löschen begonnen, hält `Esc`
es an, und das Archiv ist vollständig. Nichts hindert ein anderes Programm
daran, zwischen diesem letzten Blick und dem Löschen in eine Datei zu
schreiben.
