# Das Baumfenster

Der Baum zeigt die Verzeichnisse an, die eingelesen (in den Speicher geladen)
wurden. Das Dateifenster darunter listet die Dateien des Verzeichnisses unter
dem Cursor auf.

## Navigation

| Taste | Funktion |
|---|---|
| ↑ ↓ PgUp PgDn Home End | Cursor bewegen |
| → oder `+` | Verzeichnis einlesen, falls noch nicht geschehen, und aufklappen: seine Dateien erscheinen, und seine Unterverzeichnisse werden aufgelistet, noch nicht eingelesen |
| ← | Verzeichnis zuklappen (oder zum übergeordneten Verzeichnis) |
| `-` | Zweig aus dem Speicher freigeben: alles darin Eingelesene wird verworfen, samt Markierungen, und das Verzeichnis bleibt nicht eingelesen |
| Backspace | zum übergeordneten Verzeichnis wechseln |
| Space | eine Zeile nach unten |
| Shift+Buchstabe, 0–9 | nächstes Verzeichnis mit diesem Anfangsbuchstaben |
| `\` oder `/` | [Treespec](treespec.md): Verzeichnis durch Eingabe des Pfads anspringen |
| Enter oder Tab | zum Dateifenster wechseln; ein noch nicht eingelesenes Verzeichnis wird zuerst eingelesen, wie mit → (Tab wechselt das Fenster bei [geteiltem Bildschirm](split.md)) |

Im Baum kennzeichnet ein `+` an der Verbindungslinie (`├─+`) ein zugeklapptes
Verzeichnis, das Unterverzeichnisse enthält, und ein `?` (`├─?`) ein noch nicht
eingelesenes, bei dem unbekannt ist, ob es Unterverzeichnisse hat.

## Einlesen (Logging)

Ein Verzeichnis wird nur eingelesen, wenn Sie es verlangen. Steht der Cursor auf
einem nicht eingelesenen, zeigt das Dateifenster `Not logged`, und →, `+` oder Enter
liest es ein. Beim Start und mit `L` wird das Stammverzeichnis eingelesen und
aufgeklappt, seine Unterverzeichnisse nicht. Das Springen zu einem Verzeichnis
über seinen Pfad ([Treespec](treespec.md)) liest es ebenfalls ein.

`*` liest den gesamten Zweig unter dem Cursor ein und klappt ihn auf; bei einem
längeren Einlesevorgang wird der Fortschritt in der Fußzeile angezeigt und `Esc`
bricht ab. **F3** (oder F2) liest das Verzeichnis neu von der Festplatte ein.
Xylem überwacht außerdem das aktuelle Verzeichnis jedes Fensters und liest es
automatisch neu ein, wenn ein anderes Programm es ändert (höchstens einmal pro
halbe Sekunde, nach Abschluss laufender Operationen); andere Verzeichnisse
benötigen weiterhin F3.

`L` ([Log](treespec.md)) öffnet ein anderes Verzeichnis im Fenster.

## Dateilisten

- `B` (Branch): die Dateien des gesamten Zweigs, nachdem dieser eingelesen wurde.
- `S` (Showall): die Dateien aller eingelesenen Verzeichnisse.
- Ctrl+S: Showall nur der markierten Dateien. Dort entmarkierte Dateien bleiben in der Liste, bis sie neu
  eingelesen wird (F3); ohne Markierungen erscheinen wieder alle Dateien.
- `F` ([Filespec](filespec.md)): welche Dateien nach Name, Datum und Größe angezeigt werden.
- `W` ([eine SQL-Bedingung](sql.md#eine-sql-bedingung-w)): welche Dateien angezeigt werden, nach einer Bedingung auf Name, Größe, Datum und Ort; `Ctrl+W` für die markierten Dateien.
- `P` ([Suchfeld](sql.md#das-suchfeld-p)): findet eingelesene Dateien nach Wörtern während des Tippens, mit Textausschnitten; `Ctrl+P` für die markierten Dateien.
- `Alt+N` ([Index](sql.md#ganze-wörter-und-ein-index-words)): indiziert die Wörter der eingelesenen Dateien des Zweigs, damit `words()` in W sofort antwortet.

In Branch und Showall springt `\` zum Verzeichnis der ausgewählten Datei. Ein erneutes `B`
führt zurück zur Liste des Verzeichnisses selbst.

## Befehle im Baum

| Taste | Funktion |
|---|---|
| `T` / `U` / `I` | Dateien des Verzeichnisses markieren / Markierung aufheben / umkehren ([Markierungen](tagging.md)) |
| `M` | Unterverzeichnis erstellen |
| `R` | Verzeichnis umbenennen |
| `D` oder Del | Verzeichnis löschen, falls leer ([Löschen](delete.md)) |
| Alt+L | Log hier: dieses Verzeichnis zur Wurzel des Baums machen |
| Alt+G | [Graft](#graft): Verzeichnis samt gesamtem Inhalt in einen anderen Ordner verschieben |
| Alt+P | Prune: Verzeichnis samt gesamtem Inhalt löschen |
| `O` oder Ctrl+Z | Oops: zuletzt in den Papierkorb verschobenes Element wiederherstellen |
| `N` | Datum des Verzeichnisses ändern ([Datum](attributes.md)) |
| `C` / Alt+C | [Vergleichen](compare.md) mit dem anderen Fenster / dem gesamten Zweig |
| `A` | Avail: eingehängte Dateisysteme ([Informationen](info.md)) |
| Alt+I | Info: Details zum Verzeichnis |
| Alt+K | Größen, Dateianzahl oder Prozentsätze neben jedem Verzeichnis |
| `Y` | Pfad des Verzeichnisses in die Zwischenablage kopieren |
| `X` | Shell-Befehl [ausführen](execute.md) |
| Alt+X | das [integrierte Terminal](terminal.md) |
| F8 | [geteilter Bildschirm](split.md) |
| F11 / Alt+B | [Lesezeichen](bookmarks.md); Ctrl+B speichert eines |

## Graft

Alt+G verschiebt das Verzeichnis unter dem Cursor samt Inhalt an einen anderen Ort: Der Zweig wird dort abgeschnitten, wo er ist, und dort aufgepfropft, wo Sie es sagen. Xylem fragt nach dem Ziel, das F2 in einem Baum auswählt und ↑ aus den schon benutzten Orten zurückholt, und liest es so, wie `mv` ein Ziel liest:

- ein Ordner, den es gibt, nimmt den Zweig in sich auf, unter demselben Namen: `core`, nach `~/projects/harbour` verschoben, wird zu `~/projects/harbour/core`;
- ein Name, den noch nichts trägt, in einem Ordner, den es gibt, ist der neue Name des Zweigs: `~/projects/harbour/base` verschiebt `core` dorthin und benennt es in `base` um.

Ein relativer Pfad beginnt neben dem Verzeichnis, `..` ist also eine Ebene höher. Bevor etwas verschoben wird, zeigt Xylem den Pfad, den der Zweig haben wird, und wartet auf `Y`. Danach steht der Cursor auf dem Zweig an seinem neuen Ort, wenn dieser Ort im Baum liegt.

Innerhalb eines Laufwerks ist Graft ein einziges Umbenennen: Es dauert für zehn Dateien so lange wie für eine Million, und entweder zieht der ganze Zweig um oder nichts davon.

Abgelehnt wird es, wenn das Ziel im Zweig selbst liegt (auch über einen Link), wenn der Name dort schon vergeben ist (nichts wird jemals ersetzt, und zwei Ordner werden nie zusammengeführt), bei der Wurzel des Baums, auf einem entfernten Rechner und in einem Archiv. Die Markierungen der Dateien im Zweig gehen verloren, wie beim Umbenennen.

### Auf ein anderes Laufwerk

Ein Umbenennen reicht nicht bis auf ein anderes Laufwerk, daher kopiert Graft dort den Zweig und löscht dann das Original. Die Frage sagt das, bevor etwas beginnt:

```
Another disk: copy 1,204 files (3.1 GiB) to /mnt/data/core and delete the original?
```

Mit `Y` sind es diese Schritte, und die Fortschrittszeile nennt den laufenden:

1. Der Zweig wird in einen versteckten Ordner neben dem Ziel kopiert (`.core.xy-<Nummer>.tmp`), mit den Rechten und dem Datum jeder Datei; Links werden als Links kopiert. Esc bricht ab.
2. Ist alles kopiert, wird jede Datei geprüft und das Original noch einmal gelesen: Hat sich darin inzwischen etwas geändert, hält der Graft an. Dann erhält der versteckte Ordner den Namen des Zweigs.
3. Erst dann wird das Original gelöscht.

Scheitert die Kopie oder wird sie abgebrochen (Schritte 1 und 2), wird das Kopierte gelöscht, und der Zweig bleibt ganz, wo er war: `Graft stopped, nothing was moved`, und der Grund. Ab Schritt 3 ist die Kopie am Ziel vollständig; ein Fehler oder ein Esc dort lässt einen Teil des Originals an seinem Platz, und die Meldung sagt, wo.

Vor der Frage lehnt Graft einen Zweig ab, den es nicht ganz kopieren könnte: einen mit einer Pipe, einem Socket oder einem Gerät darin, mit einem anderen darin eingehängten Laufwerk, mit einem Ordner, der sich nicht lesen lässt, einen, der größer ist als der freie Platz am Ziel, oder einen auf einem Cloud-Laufwerk (rclone), wo die Dateien besser mit Alt+M verschoben werden.

Eine Kopie ist in dem, was sie bewahrt, kein Umbenennen. Besitzer und Gruppe der Dateien werden zu Ihren, erweiterte Attribute und ACLs werden nicht kopiert, und Dateien, die Hardlinks voneinander waren, werden zu getrennten Dateien. Wird Xylem während der Kopie beendet, bleibt der versteckte Ordner am Ziel, und das Original ist ganz.

### Graft oder Move

[Move](copy-move.md) nimmt Dateien, nie ein Verzeichnis: Ein Ordner gelangt entweder als Ganzes an einen anderen Ort, durch Graft, oder Datei für Datei, durch ein Move der Dateien darin.

| | Graft (Alt+G) | Move mit Pfaden (Alt+M) |
|---|---|---|
| Was umzieht | das Verzeichnis selbst, samt Inhalt | die markierten Dateien; ihre Ordner werden am Ziel neu angelegt |
| Anderes Laufwerk | kopiert den ganzen Zweig, prüft ihn und löscht dann das Original | kopiert jede Datei und löscht sie sofort |
| Auf halbem Weg angehalten, auf ein anderes Laufwerk | nichts ist umgezogen: die Kopie wird rückgängig gemacht | die fertigen Dateien sind am Ziel, der Rest, wo er war |
| Ein am Ziel vergebener Name | abgelehnt: nichts wird zusammengeführt | fragt, Datei für Datei, was zu tun ist |
| Was zurückbleibt | nichts | die Ordner, nun leer |
| Nicht eingelesene Dateien, leere Ordner | ziehen mit | bleiben: nur markierte Dateien ziehen um |

Graft genügt immer dann, wenn der Zweig als ein Stück an einen Ort geht, an dem nichts seinen Namen trägt, auf demselben Laufwerk oder auf einem anderen. Move ist nötig, um den Zweig mit einem Ordner zusammenzuführen, den es schon gibt, oder um nur einige seiner Dateien mitzunehmen: Markieren Sie sie (Ctrl+F7 markiert den Zweig, nachdem `*` ihn ganz eingelesen hat), verschieben Sie sie mit ihren Pfaden (Alt+M), und entfernen Sie dann die leer gebliebenen Ordner mit Prune (Alt+P), das auch jede Datei löscht, die nicht umgezogen ist: Sehen Sie sich den Zweig vorher an.

Siehe auch: [das Dateifenster](files.md), [die aktiven Tasten](keys.md).
