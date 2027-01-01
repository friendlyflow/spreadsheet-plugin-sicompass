# Spreadsheet plugin strings, Nederlands (BE).
#
# Command ids are language-neutral and never come from here: `handle_command`
# matches the raw strings in `CMD_*`. Only their labels translate.

spreadsheet-display-name = rekenblad
spreadsheet-description = Een rekenblad: loop door je mappen naar een .ff-bestand en bewerk het als boom, met formules, opmerkingen en een raster. Opent .ods, .xlsx en .xls alleen-lezen.
spreadsheet-setting-path = pad van de rekenbladen

spreadsheet-sheet-default = blad 1

spreadsheet-ff-meta = meta
spreadsheet-ff-sha256 = sha256: { $hash }

spreadsheet-folder-missing = de map { $path } kan niet gelezen worden: { $err }
spreadsheet-error-open = { $file } kon niet geopend worden: { $err }
spreadsheet-error-save = { $file } kon niet bewaard worden: { $err }
spreadsheet-error-create = { $file } kon niet gemaakt worden: { $err }
spreadsheet-error-rename = kon { $old } niet hernoemen naar { $new }: { $err }
spreadsheet-error-trash = kon { $file } niet verwijderen: { $err }
spreadsheet-error-undo = kon niet ongedaan maken: { $err }
spreadsheet-error-add-here = kan niets toevoegen aan { $path }: { $err }
spreadsheet-error-change-here = kan { $file } niet wijzigen: { $err }
spreadsheet-error-read-only = { $file } is alleen-lezen, gebruik het commando bewaar als .ff om een kopie te bewerken
spreadsheet-error-no-cell = ga eerst op een cel staan
spreadsheet-error-has-comment = deze cel heeft al een opmerking, druk Rechts om ze te lezen
spreadsheet-error-no-comment = deze cel heeft geen opmerking
spreadsheet-error-not-office = bewaar als .ff is voor een .ods-, .xlsx- of .xls-bestand
spreadsheet-error-exists = { $file } bestaat al, er is niets geschreven
spreadsheet-left-out = { $file } is te groot om helemaal te openen: de { $cells } cellen van { $sheet } onder rij { $row } zijn weggelaten

spreadsheet-say-comment-added = opmerking toegevoegd, druk i om ze te schrijven
spreadsheet-say-comment-removed = opmerking verwijderd
spreadsheet-say-saved-as = bewaard als { $file }
spreadsheet-say-no-file = ga eerst op een rekenblad staan
spreadsheet-say-grid = raster van { $sheet }, { $cell }
spreadsheet-say-cell = { $address }, { $value }
spreadsheet-say-empty = { $address }, leeg
spreadsheet-say-formula = formule { $formula }
spreadsheet-say-comment = opmerking { $comment }

spreadsheet-cmd-add-comment = opmerking toevoegen
spreadsheet-cmd-remove-comment = opmerking verwijderen
spreadsheet-cmd-save-as-ff = bewaar als .ff

spreadsheet-grid-comment = opmerking
spreadsheet-grid-read-only = alleen-lezen

spreadsheet-unsupported-formula = formule niet ondersteund: { $formula }

spreadsheet-op-insert = invoegen
spreadsheet-op-delete = verwijderen
spreadsheet-op-trash = { $file } verwijderen
spreadsheet-op-add-comment = opmerking toevoegen
spreadsheet-op-remove-comment = opmerking verwijderen

spreadsheet-tutorial = Rekenblad, uit de Store: het loopt door je mappen zoals de teksteditor, vanaf de instelling pad van de rekenbladen (eerst je thuismap), en toont alleen mappen en rekenbladen. Ctrl+A of Ctrl+I en een naam: een nieuw rekenblad, naam.ff, met één blad. Een naam die eindigt op een dubbelpunt maakt een map. i hernoemt, en Ctrl+D verplaatst een bestand naar de prullenbak. Rechts opent een rekenblad als boom, zoals een .ff-bestand in de teksteditor: elk niveau heeft een meta, een eerste rij die m toont en verbergt, dan komen de bladen, in een blad de kolommen A:, B: enzovoort, en in een kolom zijn cellen van boven naar onder.
spreadsheet-tutorial-2 = i bewerkt een cel, en een formule typ je als tekst, zoals =SUM(B1:B3). Ctrl+I en Ctrl+A voegen in voor of na de rij waar je op staat, en Ctrl+D verwijdert ze, op elk niveau, dus cellen, kolommen en bladen gelijk. In de lijst met commando's geeft opmerking toevoegen een cel een opmerking en zet je erin, zodat i ze schrijft. Een cel met een opmerking open je met Rechts, en opmerking verwijderen haalt ze weg. Ctrl+Z maakt elk hiervan ongedaan.
spreadsheet-tutorial-3 = d: het raster, het blad getekend als cellen met hun waarden, geopend op de cel waar je op staat. De pijltjes, of h, j, k en l, bewegen en zeggen elke cel met haar waarde, formule en opmerking. Home en End gaan naar de eerste en laatste kolom, Ctrl+Home naar A1, Page Up en Page Down een scherm tegelijk. Enter gaat terug naar de lijst op die cel, klaar voor i, en maakt lege cellen tot daar als ze voorbij het einde lag. Escape gaat ook terug, naar de dichtste cel die er is.
spreadsheet-tutorial-4 = Een formule begint met =. Ze kent + - * / ^ en %, de vergelijkingen, & om tekst samen te voegen, bereiken zoals A1:B3, en SUM, AVERAGE, MIN, MAX, COUNT, COUNTA, ROUND, ABS en IF. Een fout toont als een foutcode zoals #DIV/0! of #NAME?. Bestanden in .ods, .xlsx en .xls openen ook, alleen-lezen, en het commando bewaar als .ff schrijft er een kopie naast die je kan bewerken.
