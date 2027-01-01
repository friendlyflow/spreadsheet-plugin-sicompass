# Spreadsheet plugin strings, English (source and fallback).
#
# Command ids are language-neutral and never come from here: `handle_command`
# matches the raw strings in `CMD_*`. Only their labels translate.
# No em dashes and no semicolons, in every language (a test holds that).

spreadsheet-display-name = spreadsheet
spreadsheet-description = A spreadsheet: walk your folders to a .ff file and edit it as a tree, with formulas, comments and a grid. Opens .ods, .xlsx and .xls read-only.
spreadsheet-setting-path = spreadsheet path

# The name of the one sheet a new spreadsheet has.
spreadsheet-sheet-default = sheet 1

# A level inside a file opens with this row, as in the text editor. It must
# match no cell's text, so it is never the bare word of a node.
spreadsheet-ff-meta = meta
spreadsheet-ff-sha256 = sha256: { $hash }

spreadsheet-folder-missing = the folder { $path } cannot be read: { $err }
spreadsheet-error-open = { $file } could not be opened: { $err }
spreadsheet-error-save = { $file } could not be saved: { $err }
spreadsheet-error-create = { $file } could not be made: { $err }
spreadsheet-error-rename = could not rename { $old } to { $new }: { $err }
spreadsheet-error-trash = could not delete { $file }: { $err }
spreadsheet-error-undo = could not undo: { $err }
spreadsheet-error-add-here = cannot add to { $path }: { $err }
spreadsheet-error-change-here = cannot change { $file }: { $err }
spreadsheet-error-read-only = { $file } is read-only, use the command save as .ff to edit a copy
spreadsheet-error-no-cell = stand on a cell first
spreadsheet-error-has-comment = this cell has a comment already, press Right to read it
spreadsheet-error-no-comment = this cell has no comment
spreadsheet-error-not-office = save as .ff is for an .ods, .xlsx or .xls file
spreadsheet-error-exists = { $file } is there already, nothing was written
spreadsheet-left-out = { $file } is too big to open whole: the { $cells } cells of { $sheet } below row { $row } were left out

# Said after an action, and in the grid after each move.
spreadsheet-say-comment-added = comment added, press i to write it
spreadsheet-say-comment-removed = comment removed
spreadsheet-say-saved-as = saved as { $file }
spreadsheet-say-no-file = stand on a spreadsheet first
spreadsheet-say-grid = grid of { $sheet }, { $cell }
spreadsheet-say-cell = { $address }, { $value }
spreadsheet-say-empty = { $address }, empty
spreadsheet-say-formula = formula { $formula }
spreadsheet-say-comment = comment { $comment }

spreadsheet-cmd-add-comment = add comment
spreadsheet-cmd-remove-comment = remove comment
spreadsheet-cmd-save-as-ff = save as .ff

# The grid's status line.
spreadsheet-grid-comment = comment
spreadsheet-grid-read-only = read-only

# The comment on a cell of an office file whose formula cannot be worked out here.
spreadsheet-unsupported-formula = formula not supported: { $formula }

# Undo and redo labels.
spreadsheet-op-insert = insert
spreadsheet-op-delete = delete
spreadsheet-op-trash = delete { $file }
spreadsheet-op-add-comment = add comment
spreadsheet-op-remove-comment = remove comment

# The tutorial's paragraphs about this program, under its programs section:
# <name>-tutorial, then <name>-tutorial-2 and so on, read until one is missing.
spreadsheet-tutorial = Spreadsheet, from the Store: it walks your folders the way the text editor does, from the spreadsheet path setting (your home folder at first), and lists folders and spreadsheets only. Ctrl+A or Ctrl+I and a name: a new spreadsheet, name.ff, with one sheet. A name ending in a colon makes a folder. i renames, and Ctrl+D moves a file to the trash. Right opens a spreadsheet as a tree, like a .ff file in the text editor: each level has a meta, a first row that m shows and hides, then come the sheets, in a sheet the columns A:, B: and so on, and in a column its cells from the top.
spreadsheet-tutorial-2 = i edits a cell, and a formula is typed as text, such as =SUM(B1:B3). Ctrl+I and Ctrl+A insert before or after the row you are on, and Ctrl+D deletes it, on every level, so cells, columns and sheets alike. In the command list, add comment gives a cell a comment and puts you in it, so i writes it. A cell with a comment opens with Right, and remove comment takes it away. Ctrl+Z undoes each of these.
spreadsheet-tutorial-3 = d: the grid, the sheet drawn as cells with their values, opened on the cell you stand on. The arrows, or h, j, k and l, move and say each cell with its value, formula and comment. Home and End go to the first and last column, Ctrl+Home to A1, Page Up and Page Down a screen at a time. Enter goes back to the list on that cell, ready for i, and makes empty cells up to it if it was past the end. Escape goes back too, to the nearest cell there is.
spreadsheet-tutorial-4 = A formula starts with =. It knows + - * / ^ and %, the comparisons, & to join text, ranges such as A1:B3, and SUM, AVERAGE, MIN, MAX, COUNT, COUNTA, ROUND, ABS and IF. A mistake shows as an error such as #DIV/0! or #NAME?. Files in .ods, .xlsx and .xls open too, read-only, and the command save as .ff writes a copy beside them that you can edit.
