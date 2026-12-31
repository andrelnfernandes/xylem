# Dateien mit einer SQL-Bedingung auswählen

Diese Anleitung listet alle JPG-Dateien über 1 MB unterhalb von `~/projects` auf
und markiert sie, bereit zum Kopieren, Verschieben oder Löschen.

## Schritte

1. Setzen Sie den Cursor im Baum auf `projects` und drücken Sie `K`. Das
   seeK-Feld öffnet sich und sucht im Ordner und seinen Unterordnern.
2. Geben Sie `ext = 'jpg' AND size > 1000000` ein. Die Dateien, die die
   Bedingung erfüllen, erscheinen beim Tippen.
3. Drücken Sie Enter. Das Dateifenster listet sie auf, in Branch.
4. Drücken Sie Ctrl+T. Die Dateien der Liste werden markiert.

![Die vier Schritte: K auf projects, die eingegebene Bedingung mit den 12 gefundenen Dateien, Enter und die 12 mit Ctrl+T markierten Dateien](../../screenshots/howto-sql-filter.gif)

Der Titel des Dateifensters zeigt die Suche an: `seeK: ext = 'jpg' AND
size > 1000000 · in ~/projects and subfolders (12)`. Esc kehrt zum Ordner
zurück, ohne die Suche; die Markierungen bleiben erhalten. `K` öffnet das Feld
wieder mit derselben Bedingung, um sie zu ändern.

## Die Bedingung formulieren

Die Bedingung entspricht dem, was in einer SQL-Abfrage nach `WHERE` steht. Text
steht in einfachen Anführungszeichen, Zahlen werden als Ganzes geschrieben.

| Zum Behalten von | Bedingung |
|---|---|
| in der letzten Woche geänderten Dateien | `age_days < 7` |
| Markdown- und Textdateien | `ext IN ('md', 'txt')` |
| Namen, die mit `report` beginnen | `name LIKE 'report%'` |
| Namen wie `log-2026.txt`, über einen regulären Ausdruck | `name REGEXP '^log-[0-9]{4}'` |
| noch nicht markierten Dateien | `NOT tagged` |
| Dateien, die einen Text enthalten | `content LIKE '%invoice%'` |

[Eine SQL-Bedingung](sql.md#eine-sql-bedingung) listet alle Spalten auf.

## Wenn das Ergebnis unerwartet ist

- **`No column "jpg"`.** Der Text wurde ohne Anführungszeichen eingetippt.
  `ext = jpg` vergleicht zwei Spalten; `ext = 'jpg'` vergleicht mit dem Text.
- **Nichts wird gefunden.** Das Feld sagt, welchen Teil der Bedingung keine
  Datei erfüllt und was die Liste ausschließt (versteckte Dateien, die
  Filespec).
- **Erwartete Dateien fehlen.** Sehen Sie auf die Zeile `Where`: Mit Tab ändert
  sich, wo das Feld sucht (tagged, the list, this folder, folder and
  subfolders, the whole disk), und F2 wählt einen anderen Ordner.
- **`content` fragt vor Ausführung nach.** Es fragt nur, wenn die zu lesenden
  Dateien zusammen mehr als 2 GiB ausmachen oder auf einem anderen Rechner
  liegen.

Siehe auch: [Filespec](filespec.md),
[Markierungen und Gruppenoperationen](tagging.md),
[Dateien mit Pfaden kopieren](howto-copy-with-paths.md),
[Dateien nach Wörtern finden](howto-seek-words.md),
[mit dem arbeiten, was seeK gefunden hat](howto-seek-use.md).
