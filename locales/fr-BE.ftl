# Spreadsheet plugin strings, Français (BE).
#
# Command ids are language-neutral and never come from here: `handle_command`
# matches the raw strings in `CMD_*`. Only their labels translate.

spreadsheet-display-name = tableur
spreadsheet-description = Un tableur : parcourez vos dossiers jusqu'à un fichier .ff et modifiez-le comme un arbre, avec des formules, des commentaires et une grille. Ouvre les .ods, .xlsx et .xls en lecture seule.
spreadsheet-setting-path = chemin des tableurs

spreadsheet-sheet-default = feuille 1

spreadsheet-ff-meta = méta
spreadsheet-ff-sha256 = sha256 : { $hash }

spreadsheet-folder-missing = le dossier { $path } ne peut pas être lu : { $err }
spreadsheet-error-open = { $file } n'a pas pu être ouvert : { $err }
spreadsheet-error-save = { $file } n'a pas pu être enregistré : { $err }
spreadsheet-error-create = { $file } n'a pas pu être créé : { $err }
spreadsheet-error-rename = impossible de renommer { $old } en { $new } : { $err }
spreadsheet-error-trash = impossible de supprimer { $file } : { $err }
spreadsheet-error-undo = impossible d'annuler : { $err }
spreadsheet-error-add-here = impossible d'ajouter dans { $path } : { $err }
spreadsheet-error-change-here = impossible de modifier { $file } : { $err }
spreadsheet-error-read-only = { $file } est en lecture seule, utilisez la commande enregistrer en .ff pour modifier une copie
spreadsheet-error-no-cell = placez-vous d'abord sur une cellule
spreadsheet-error-has-comment = cette cellule a déjà un commentaire, appuyez sur Droite pour le lire
spreadsheet-error-no-comment = cette cellule n'a pas de commentaire
spreadsheet-error-not-office = enregistrer en .ff est pour un fichier .ods, .xlsx ou .xls
spreadsheet-error-exists = { $file } existe déjà, rien n'a été écrit
spreadsheet-left-out = { $file } est trop grand pour s'ouvrir en entier : les { $cells } cellules de { $sheet } sous la ligne { $row } ont été laissées de côté

spreadsheet-say-comment-added = commentaire ajouté, appuyez sur i pour l'écrire
spreadsheet-say-comment-removed = commentaire supprimé
spreadsheet-say-saved-as = enregistré sous { $file }
spreadsheet-say-no-file = placez-vous d'abord sur un tableur
spreadsheet-say-grid = grille de { $sheet }, { $cell }
spreadsheet-say-cell = { $address }, { $value }
spreadsheet-say-empty = { $address }, vide
spreadsheet-say-formula = formule { $formula }
spreadsheet-say-comment = commentaire { $comment }

spreadsheet-cmd-add-comment = ajouter un commentaire
spreadsheet-cmd-remove-comment = supprimer le commentaire
spreadsheet-cmd-save-as-ff = enregistrer en .ff

spreadsheet-grid-comment = commentaire
spreadsheet-grid-read-only = lecture seule

spreadsheet-unsupported-formula = formule non prise en charge : { $formula }

spreadsheet-op-insert = insérer
spreadsheet-op-delete = supprimer
spreadsheet-op-trash = supprimer { $file }
spreadsheet-op-add-comment = ajouter un commentaire
spreadsheet-op-remove-comment = supprimer le commentaire

spreadsheet-tutorial = Tableur, depuis le Store : il parcourt vos dossiers comme l'éditeur de texte, à partir du réglage chemin des tableurs (votre dossier personnel au départ), et ne liste que les dossiers et les tableurs. Ctrl+A ou Ctrl+I et un nom : un nouveau tableur, nom.ff, avec une feuille. Un nom qui se termine par deux-points crée un dossier. i renomme, et Ctrl+D met un fichier à la corbeille. Droite ouvre un tableur comme un arbre, comme un fichier .ff dans l'éditeur de texte : chaque niveau a un méta, une première ligne que m affiche et masque, puis viennent les feuilles, dans une feuille les colonnes A:, B: et ainsi de suite, et dans une colonne ses cellules de haut en bas.
spreadsheet-tutorial-2 = i modifie une cellule, et une formule se tape comme du texte, par exemple =SUM(B1:B3). Ctrl+I et Ctrl+A insèrent avant ou après la ligne où vous êtes, et Ctrl+D la supprime, à chaque niveau, donc cellules, colonnes et feuilles de la même façon. Dans la liste des commandes, ajouter un commentaire donne un commentaire à une cellule et vous place dedans, pour que i l'écrive. Une cellule avec un commentaire s'ouvre avec Droite, et supprimer le commentaire l'enlève. Ctrl+Z annule chacune de ces actions.
spreadsheet-tutorial-3 = d : la grille, la feuille dessinée en cellules avec leurs valeurs, ouverte sur la cellule où vous êtes. Les flèches, ou h, j, k et l, déplacent et disent chaque cellule avec sa valeur, sa formule et son commentaire. Début et Fin vont à la première et à la dernière colonne, Ctrl+Début à A1, Page précédente et Page suivante d'un écran à la fois. Entrée revient à la liste sur cette cellule, prête pour i, et crée des cellules vides jusqu'à elle si elle était après la fin. Échap revient aussi, à la cellule la plus proche qui existe.
spreadsheet-tutorial-4 = Une formule commence par =. Elle connaît + - * / ^ et %, les comparaisons, & pour joindre du texte, les plages comme A1:B3, et SUM, AVERAGE, MIN, MAX, COUNT, COUNTA, ROUND, ABS et IF. Une erreur s'affiche comme un code tel que #DIV/0! ou #NAME?. Les fichiers .ods, .xlsx et .xls s'ouvrent aussi, en lecture seule, et la commande enregistrer en .ff écrit à côté une copie que vous pouvez modifier.
