# Sicherheit

Xylem behandelt jede Datei, die es nicht selbst erstellt hat, als potenziell
feindlich: heruntergeladene Dateien, geöffnete Archive, von entfernten Servern
gesendete Namen, geklonte Repositorien. Weder Inhalt noch Name einer Datei
dürfen dazu führen, dass Xylem abstürzt, einfriert, Code ausführt, außerhalb des
Zielorts schreibt oder den Arbeitsspeicher erschöpft. Geschieht dies dennoch,
handelt es sich um einen Fehler, der gemeldet werden sollte.

## Was Xylem unternimmt

| Risiko | Maßnahme |
|---|---|
| Manipulierte Datei greift den Parser an | Text, Hexadezimal, Zeichensätze, komprimierte Dateien, Archive, Markdown, Tabellenkalkulationen, CSV, JSON Lines und DBF werden von in Rust geschriebenen Parsern gelesen. SQLite und Parquet werden über C-Bibliotheken eingelesen, in einem eigenen Prozess mit Grenzen für Speicher und Zeit. Unter Linux sperrt der Kernel diesen Prozess ein; wo der Kernel den seccomp-Filter nicht durchsetzt (die anderen Systeme und Linux auf einer anderen Architektur als x86_64 und aarch64), läuft er ausschließlich beim Öffnen mit `V`, niemals in Autoview ([Tabellen](tables.md#der-prozess-der-tabellen-liest)). Auch Bilder werden in einem eigenen Prozess dekodiert, einem je Bild, unter Linux eingesperrt ([Bilder](viewer.md#bilder)). Zertifikate, Schlüssel und ausführbare Dateien werden ebenfalls in einem eigenen Prozess gelesen (`xy --report-worker`), unter Linux eingesperrt ([Ausführbare Dateien](viewer.md#ausführbare-dateien), [Zertifikate und Schlüssel](viewer.md#zertifikate-und-schlüssel)). |
| Datei führt ein Programm aus | Kein externes Programm wird auf einer Datei ausgeführt, es sei denn, Sie fordern dies explizit mit `E`, `O` oder `X` an. |
| Kleine Datei bläht sich auf und füllt Speicher oder Festplatte | Jeder Leser unterliegt Limits für Lesemenge, Dekomprimierung, Laufzeit und Speicherverbrauch des Dekomprimierers. Nur eine Kompressionsstufe wird aufgelöst. Das Anzeigen einer Datei schreibt nichts auf die Festplatte. |
| Dateiname verschleiert seinen tatsächlichen Typ | Steuerzeichen und bidirektionale Steuerzeichen (Trojan Source) werden nicht an das Terminal übertragen. Namen mit verborgenen Richtungszeichen werden rot markiert und `O` verlangt vor dem Öffnen eine Bestätigung. |
| Archiv schreibt außerhalb des Zielorts | Pfade mit `..` und absolute Pfade werden abgewiesen, symbolische Links in Archiven werden nicht extrahiert und Setuid-Bits werden verworfen. Dieselben Prüfungen gelten für Namen, die ein SFTP-Server meldet. |
| Git-Repository führt eigene Skripte aus | Das Betrachten eines Repositories führt keine Hooks, kein `core.fsmonitor`, kein externes Diff und keine Textkonvertierung aus, es sei denn, sein Ordner ist in `git_trusted` eingetragen. |
| Abhängigkeit weist bekannte Schwachstelle auf | Die Abhängigkeiten werden in der Continuous Integration (CI) mit der RustSec-Datenbank abgeglichen. |

## Das Netzwerk

Xylem verbindet sich von selbst nur für eine einzige Sache mit dem Netzwerk:
Wenn Sie beim ersten Start zugestimmt haben, fragt es die Website einmal am
Tag nach der Nummer der neuesten Version ([Neue
Versionen](configuration.md#neue-versionen)). Alles andere, was das Netzwerk
nutzt, haben Sie selbst verlangt: ein entfernter Rechner (`ssh`), die Cloud
(`rclone`), ein Container (`docker`), eine Netzwerkfreigabe und die Programme,
die Sie selbst starten (`X`, das integrierte Terminal).

## Was Sie tun können

- Schalten Sie die Dekomprimierung im Betrachter aus (`viewer_decompress = false`,
  F12 Seite 2), wenn Sie nicht vertrauenswürdige Ordner mit Autoview durchsuchen,
  oder lassen Sie Autoview dort geschlossen.
- Lassen Sie Git deaktiviert (`git = false`, Standard) in Repositorien, die Sie
  nicht selbst erstellt haben.
- Lehnen Sie die Suche nach neuen Versionen ab oder schalten Sie sie auf
  Seite 3 von F12 aus, wenn Xylem sich nie von selbst verbinden soll.
- Führen Sie Xylem nicht als Root-Benutzer aus.
- `O` übergibt die Datei an ein anderes Programm. Die Limits von Xylem gelten
  für dieses Fremdprogramm nicht.

## Was nicht abgedeckt ist

- Programme, die von `E`, `O` und `X` gestartet werden.
- `rclone`, `ssh`, `docker` und `git`, die Xylem so ausführt, wie sie auf dem
  System installiert sind.
- Ein Terminal, das den empfangenen Text fehlerhaft verarbeitet.

## Ein Problem melden

Melden Sie Sicherheitsprobleme vertraulich über GitHub Security Advisories:
`https://github.com/andrelnfernandes/xylem/security/advisories/new`. Eröffnen Sie
dafür kein öffentliches Issue.

Siehe auch: [der Betrachter](viewer.md), [Archive](archives.md), [Git](git.md).
