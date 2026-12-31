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
Eine bereits vorhandene Datei wird nicht überschrieben.
