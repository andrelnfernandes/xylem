# Vergleiche

## Ein Dankeschön

Ich benutze seit den 1990er-Jahren die eine oder andere Variante von XTree
und habe seit 2013 eine bezahlte ZTreeWin-Lizenz. Für mich ist ZTreeWin nach
wie vor der beste Dateimanager im Textmodus, den es gibt: schnell,
berechenbar, vollständig über die Tastatur bedienbar und aufgebaut um eine
Arbeitsweise (den Baum einlesen, Dateien in ganzen Zweigen markieren, mit den
Markierungen arbeiten), die kein anderer Dateimanager erreicht hat. Kim Henkel
hält die XTree-Arbeitsweise unter Windows seit Jahrzehnten lebendig, und ohne
diese Arbeit gäbe es Xylem nicht.

Xylem soll ZTreeWin nicht ersetzen. Xylem entstand, weil ich dieselbe
Arbeitsweise unter Linux haben wollte. Es ist quelloffen und zuerst für Linux
gebaut. Es lässt sich auch für Windows übersetzen, weil Rust das leicht macht,
aber das ist kein Ziel von mir: Unter Windows ist ZTreeWin seine Lizenz mehr
als wert: [ztree.com](https://www.ztree.com/), und das
[Forum](https://groups.io/g/ZTreeWin) seiner Benutzer.

Der Betrachter liest Norton Guides, die Hilfedateien von DOS und Clipper,
dank Dave Pearson, der ihr Format in den 1990er-Jahren entschlüsselt hat und
sie seitdem lesbar hält:
[davep.org/norton-guides](https://www.davep.org/norton-guides/).

## Andere Dateimanager für das Terminal

Es gibt viele gute Dateimanager für das Terminal, und die meisten, die Xylem
ausprobieren, nutzen schon einen davon. So unterscheiden sie sich, so fair ich
es darstellen kann. Abgeglichen mit der Dokumentation jedes Projekts im
November 2026; diese Programme ändern sich schnell, also eröffnen Sie bitte ein
Issue, wenn hier etwas veraltet ist.

| Programm | Aufbau | Bekannt für |
|---|---|---|
| ranger | drei Spalten (übergeordnetes, aktuelles Verzeichnis, Vorschau) | vi-Tasten, Vorschau über Skripte, Erweiterung in Python |
| lf | drei Spalten, wie ranger | eine kleine Binärdatei, schnell, Shell-Befehle als Erweiterung |
| yazi | drei Spalten | Geschwindigkeit (alles asynchron), Bildvorschau, Lua-Plugins mit Paketmanager, eingebautes SFTP |
| superfile | mehrere Panels nebeneinander | modernes Aussehen, Bildvorschau, Themes |
| nnn | eine Liste | winzig und schnell, eine Auswahl über Verzeichnisse hinweg, ein Modus für die Speicherbelegung, viele Plugins |
| Midnight Commander (mc) | zwei Panels | der Klassiker: eigener Betrachter und Editor, SFTP und Archive als Ordner, die Ergebnisse von Find file in einem Panel |
| vifm | zwei Panels | vim-Tasten und -Befehle, die Ergebnisse von `:find` als Liste zum Weiterarbeiten, eine Baumansicht |
| broot | ein Baum, der auf den Bildschirm passt | unscharfe Suche im ganzen Baum, Größen, ein Bereitstellungsbereich (Staging), um auf Dateien aus vielen Ordnern zu wirken |
| far2l | zwei Panels | Far Manager für Linux, mit seinen Plugins: SFTP, SMB, NFS, WebDAV und S3 (NetRocks), ein Hex-Editor, Python-Skripte |

**Was Xylem unterscheidet.** Der Baum wird in den Speicher eingelesen, und
eine Taste zeigt die Dateien eines ganzen Zweigs, oder von allem Eingelesenen,
in einer einzigen Liste (Branch, Showall), eingeschränkt nach Name, Datum und
Größe (Filespec) oder durch eine SQL-Bedingung (seeK, `K`), wobei die passenden und
die markierten Bytes laufend gezählt werden. Markieren Sie dort, was Sie
wollen, und kopieren, verschieben, benennen oder löschen Sie alles auf einmal.
Mehrere der Programme oben können ebenfalls Dateien aus vielen Ordnern in eine
Liste bringen (das Panelize von mc, die Custom Views von vifm, die
Suchergebnisse von yazi, der Staging-Bereich von broot) oder eine Auswahl über
Ordner hinweg behalten (nnn, yazi); in Xylem ist diese Liste die ständige
Arbeitsweise, nicht das Ergebnis einer Suche. Darüber hinaus hat keines der
anderen in einem einzigen Programm:

- Tabellen mit SQL-Filter für Tabellenkalkulationen, CSV, SQLite (mit `JOIN`)
  und Parquet, deren Datensätze zu einem Skript, einer Seite oder einer
  Datenbank werden (Batch). Ein yazi-Plugin auf Basis von DuckDB zeigt eine
  Vorschau und eine Zusammenfassung von CSV- und Parquet-Dateien, ohne Filter,
  Abfrage oder Export;
- Berichte über Dateien, denen Sie nicht trauen: die Makros, entfernten
  Vorlagen und versteckten Texte von Office-Dokumenten, die Schutzmechanismen
  und Anzeichen eines Packers in ausführbaren Dateien, die zu prüfenden Namen in
  einem Patch, ohne dass etwas darin ausgeführt wird;
- doppelte Dateien und Ordner, sogar auf Google Drive, ohne sie
  herunterzuladen;
- Comics, Panel für Panel gelesen, und PDFs, in Rust gelesen von einem
  Prozess, den unter Linux der Kernel einsperrt, bevor er ein Byte der Datei
  liest;
- ein integriertes Terminal, dessen Baum dem `cd` der Shell folgt;
- Dateien von außen werden überall als feindlich behandelt, mit einer Grenze
  für alles, was gelesen wird ([Sicherheit](security.md)).

**Wo die anderen voraus sind.** Bildvorschau in mehr Terminals und für mehr Formate (yazi, superfile, ranger):
Xylem zeichnet PNG, JPEG, GIF, WebP und BMP nur in Kitty und Ghostty mit der
Grafik des Terminals, sonst in Halbblöcken. Ein
Plugin-System und die bereits dafür geschriebenen Plugins (yazi, nnn, ranger,
lf, far2l): Xylem hat keines, nur eXecute und Batch. vi-Tasten von Anfang an
(ranger, lf, yazi, vifm), wo Xylem eigene Ein-Buchstaben-Befehle hat. Jahre der
Nutzung durch viele Menschen und getestete Builds für macOS, während Xylem neu
ist und erst auf zwei Macs ausprobiert wurde (einem mit Intel, einem mit Apple
Silicon).

## Namen

Xylem ist ein unabhängiges Projekt, von Grund auf neu geschrieben. Es ist weder
mit Zedtek, Inc. (ZTreeWin), den Inhabern von XTree oder den Autoren der
anderen auf dieser Seite genannten Programme verbunden, noch wird es von ihnen
unterstützt, und es enthält keinen Code von ihnen. Ihre Namen werden nur
genannt, um zu beschreiben, was Xylem inspiriert hat und wie es sich
vergleicht. XTree, ZTree und ZTreeWin sind Marken ihrer jeweiligen Inhaber.
