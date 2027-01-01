# Spreadsheet plugin strings, Deutsch (BE).
#
# Command ids are language-neutral and never come from here: `handle_command`
# matches the raw strings in `CMD_*`. Only their labels translate.

spreadsheet-display-name = Tabelle
spreadsheet-description = Eine Tabellenkalkulation: gehen Sie durch Ihre Ordner zu einer .ff-Datei und bearbeiten Sie sie als Baum, mit Formeln, Kommentaren und einem Raster. Öffnet .ods, .xlsx und .xls schreibgeschützt.
spreadsheet-setting-path = Pfad der Tabellen

spreadsheet-sheet-default = Blatt 1

spreadsheet-ff-meta = Meta
spreadsheet-ff-sha256 = sha256: { $hash }

spreadsheet-folder-missing = der Ordner { $path } kann nicht gelesen werden: { $err }
spreadsheet-error-open = { $file } konnte nicht geöffnet werden: { $err }
spreadsheet-error-save = { $file } konnte nicht gespeichert werden: { $err }
spreadsheet-error-create = { $file } konnte nicht angelegt werden: { $err }
spreadsheet-error-rename = { $old } konnte nicht in { $new } umbenannt werden: { $err }
spreadsheet-error-trash = { $file } konnte nicht gelöscht werden: { $err }
spreadsheet-error-undo = konnte nicht rückgängig gemacht werden: { $err }
spreadsheet-error-add-here = in { $path } kann nichts hinzugefügt werden: { $err }
spreadsheet-error-change-here = { $file } kann nicht geändert werden: { $err }
spreadsheet-error-read-only = { $file } ist schreibgeschützt, nutzen Sie den Befehl als .ff speichern, um eine Kopie zu bearbeiten
spreadsheet-error-no-cell = stellen Sie sich zuerst auf eine Zelle
spreadsheet-error-has-comment = diese Zelle hat schon einen Kommentar, drücken Sie Rechts, um ihn zu lesen
spreadsheet-error-no-comment = diese Zelle hat keinen Kommentar
spreadsheet-error-not-office = als .ff speichern ist für eine .ods-, .xlsx- oder .xls-Datei
spreadsheet-error-exists = { $file } gibt es schon, nichts wurde geschrieben
spreadsheet-left-out = { $file } ist zu groß, um ganz geöffnet zu werden: die { $cells } Zellen von { $sheet } unter Zeile { $row } wurden weggelassen

spreadsheet-say-comment-added = Kommentar hinzugefügt, drücken Sie i, um ihn zu schreiben
spreadsheet-say-comment-removed = Kommentar entfernt
spreadsheet-say-saved-as = gespeichert als { $file }
spreadsheet-say-no-file = stellen Sie sich zuerst auf eine Tabelle
spreadsheet-say-grid = Raster von { $sheet }, { $cell }
spreadsheet-say-cell = { $address }, { $value }
spreadsheet-say-empty = { $address }, leer
spreadsheet-say-formula = Formel { $formula }
spreadsheet-say-comment = Kommentar { $comment }

spreadsheet-cmd-add-comment = Kommentar hinzufügen
spreadsheet-cmd-remove-comment = Kommentar entfernen
spreadsheet-cmd-save-as-ff = als .ff speichern

spreadsheet-grid-comment = Kommentar
spreadsheet-grid-read-only = schreibgeschützt

spreadsheet-unsupported-formula = Formel nicht unterstützt: { $formula }

spreadsheet-op-insert = einfügen
spreadsheet-op-delete = löschen
spreadsheet-op-trash = { $file } löschen
spreadsheet-op-add-comment = Kommentar hinzufügen
spreadsheet-op-remove-comment = Kommentar entfernen

spreadsheet-tutorial = Tabelle, aus dem Store: sie geht durch Ihre Ordner wie der Texteditor, ab der Einstellung Pfad der Tabellen (anfangs Ihr persönlicher Ordner), und listet nur Ordner und Tabellen. Strg+A oder Strg+I und ein Name: eine neue Tabelle, name.ff, mit einem Blatt. Ein Name, der mit einem Doppelpunkt endet, legt einen Ordner an. i benennt um, und Strg+D legt eine Datei in den Papierkorb. Rechts öffnet eine Tabelle als Baum, wie eine .ff-Datei im Texteditor: jede Ebene hat ein Meta, eine erste Zeile, die m zeigt und verbirgt, dann kommen die Blätter, in einem Blatt die Spalten A:, B: und so weiter, und in einer Spalte ihre Zellen von oben nach unten.
spreadsheet-tutorial-2 = i bearbeitet eine Zelle, und eine Formel wird als Text getippt, etwa =SUM(B1:B3). Strg+I und Strg+A fügen vor oder nach der Zeile ein, auf der Sie stehen, und Strg+D löscht sie, auf jeder Ebene, also Zellen, Spalten und Blätter gleich. In der Befehlsliste gibt Kommentar hinzufügen einer Zelle einen Kommentar und setzt Sie hinein, sodass i ihn schreibt. Eine Zelle mit Kommentar öffnet sich mit Rechts, und Kommentar entfernen nimmt ihn weg. Strg+Z macht jede dieser Aktionen rückgängig.
spreadsheet-tutorial-3 = d: das Raster, das Blatt als Zellen mit ihren Werten gezeichnet, geöffnet auf der Zelle, auf der Sie stehen. Die Pfeiltasten, oder h, j, k und l, bewegen und sagen jede Zelle mit Wert, Formel und Kommentar. Pos1 und Ende gehen zur ersten und letzten Spalte, Strg+Pos1 zu A1, Bild auf und Bild ab um einen Bildschirm. Eingabe geht zurück zur Liste auf diese Zelle, bereit für i, und legt leere Zellen bis zu ihr an, wenn sie hinter dem Ende lag. Escape geht auch zurück, zur nächsten Zelle, die es gibt.
spreadsheet-tutorial-4 = Eine Formel beginnt mit =. Sie kennt + - * / ^ und %, die Vergleiche, & zum Verbinden von Text, Bereiche wie A1:B3, und SUM, AVERAGE, MIN, MAX, COUNT, COUNTA, ROUND, ABS und IF. Ein Fehler erscheint als Code wie #DIV/0! oder #NAME?. Dateien in .ods, .xlsx und .xls öffnen sich auch, schreibgeschützt, und der Befehl als .ff speichern schreibt daneben eine Kopie, die Sie bearbeiten können.
