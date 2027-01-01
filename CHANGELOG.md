# Changelog

## Unreleased

- The first row of every level inside a spreadsheet is its meta now (it was called header). It is hidden until you press `m`, and `m` hides it again, also from inside it.

## 0.1.0

- A spreadsheet for sicompass. It walks your folders like the text editor, from the spreadsheet path setting (your home folder at first), and lists folders and spreadsheets: `.ff`, `.ods`, `.xlsx` and `.xls`.
- Ctrl+A or Ctrl+I and a name make `name.ff` with one sheet. A name ending in a colon makes a folder. `i` renames, Ctrl+D moves to the trash, and Ctrl+Z brings it back.
- Right opens a spreadsheet as a tree, shown the way the text editor shows a `.ff`: sheets, columns, cells, and a comment under a cell. Edit it with the same keys. A formula is typed as text, such as `=SUM(B1:B3)`.
- The `d` grid draws a sheet as cells with their values, with thin lines and the cursor in the green of the light or dark theme. The arrows move and say each cell. Enter and Escape go back to the cell in the list.
- Office files open read-only, up to a million cells a sheet, and the command save as .ff writes a copy beside them.
- Needs sicompass 0.2.12.
