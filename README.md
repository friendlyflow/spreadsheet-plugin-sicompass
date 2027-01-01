# spreadsheet-plugin-sicompass

*A spreadsheet for Sicompass, read and edited as lists.*

This plugin is part of [Sicompass](https://github.com/friendlyflow/sicompass), a
keyboard-first, accessibility-first way to use your entire computer.

## What it does

The spreadsheet walks your folders the way the text editor does. It starts in
the folder the spreadsheet path setting names (your home folder at first), and
Left stops there. It lists the folders, then the spreadsheets: `.ff` files,
which it reads and writes, and `.ods`, `.xlsx` and `.xls` files, which it only
reads. Both lists are in the order people count, so `b9` comes before `b10`.

- **Make a spreadsheet.** In a folder, Ctrl+A or Ctrl+I and a name make
  `name.ff`, with one sheet holding column A and an empty cell. A name ending
  in `:` makes a folder.
- **Rename and delete.** `i` renames a file or folder, and Ctrl+D moves it to
  the trash. Ctrl+Z brings it back.

Right opens a spreadsheet as a tree, the way the text editor shows any `.ff`
file. Each level has a meta, a first row that `m` shows and hides, which opens on
the level's SHA-256 hash. Then come the sheets, in a sheet its columns, and in a column its cells
from the top. A row is what was typed, formulas included.

```
budget.ff
  meta
  budget:              a sheet
    meta
    A:                 column A
      meta
      Item             A1
      Rent             A2
    B:
      meta
      Amount           B1
      900              B2
      =SUM(B2:B2)      B3, a formula, typed as text
```

- **Edit.** `i` edits a row. Every edit is saved at once.
- **Insert and delete.** Ctrl+I and Ctrl+A insert before and after, and Ctrl+D
  deletes, at every level: cells in a column, columns in a sheet, sheets in a
  file. A row ending in `:` is a branch, so typing `C:` among the columns makes
  column C. Ctrl+Z and Ctrl+Y undo and redo.
- **Comments.** The command add comment gives the cell under the cursor a
  comment and puts the cursor in it. A cell with a comment opens with Right.
  The command remove comment takes it away.
- **The grid.** `d` shows the sheet as a grid of cells, with their values, on
  the cell the cursor was on. The thin lines between the cells, and the cell
  the cursor is on, are in the green of the light or dark theme chosen in the
  Sicompass settings. Each row of the sheet is one line of text, as tall as a
  row of the list. The arrows (or h, j, k and l), Home, End,
  Ctrl+Home, Ctrl+End, Page Up and Page Down move, and each cell is said with
  its value, its formula and its comment. A click moves too. Enter goes back
  to the list on that cell, ready for `i`, and first makes empty cells up to it
  if it was past the end. Escape goes back to the nearest cell there is.

## Formulas

A cell whose text starts with `=` is a formula. Its value is worked out each
time the sheet is shown and is never stored. Any other cell is a number when it
reads as one, `3.5` or `3,5` (a decimal comma is read too), and text otherwise.

- **Values:** `12`, `3.5`, `1e3`, `50%`, `"text"` (with `""` for a quote
  inside), `TRUE`, `FALSE`.
- **Cells and ranges:** `B3`, `$B$3`, `A1:B10`. A column is A to XFD and a row is
  1 to 1048576, as in other spreadsheets.
- **Operators:** `+ - * /`, `^` (power), `%` after a number, `&` to join text,
  and `= <> < > <= >=` to compare.
- **Functions:** `SUM`, `AVERAGE` (or `AVG`), `MIN`, `MAX`, `COUNT` (numbers),
  `COUNTA` (anything not empty), `ROUND(x, digits)`, `ABS` and
  `IF(test, then, else)`. Arguments are separated by `,` or `;`.

A formula that cannot be worked out shows an error instead of a value.

| Error | Means |
|---|---|
| `#DIV/0!` | a division by zero, or an average of nothing |
| `#NAME?` | a function this spreadsheet does not know |
| `#VALUE!` | text where a number was needed |
| `#NUM!` | a number too large to show |
| `#CYCLE!` | the formula uses itself, through other cells or not |
| `#ERROR!` | the formula cannot be read, a bracket missing or a cell past XFD1048576 for example |

## The `.ff` file

A spreadsheet is a `.ff` tree, the format the text editor also edits
(`sicompass_sdk::ff`). The root holds the sheets in order, each named with a
`:` after its name. A sheet holds its columns in order (A, B, C), each named
`A:`, `B:`, and so on. A column holds its cells in row order, and a cell's text
is what was typed into it, an empty text for an empty cell. A cell's first
child is its comment.

The plugin changes only the nodes you edit, so a `.ff` file made in the text
editor, or one that holds more than a spreadsheet does, keeps everything in it.
Every node carries a SHA-256 Merkle hash, which is checked when the file opens.

## `.ods`, `.xlsx` and `.xls` files

These open read-only, in the same lists and the same grid. An edit is refused
with a message saying how to edit a copy: the command save as .ff writes
`name.ff` beside the file, with its sheets, values and formulas, and never over
a file that is there already. The plugin never writes into an office file.

A sheet is read up to a million cells, the empty ones in between included. In
a sheet bigger than that, the rows below are left out, and a message says how
many cells that was. One value far down a sheet counts as a cell in every row
above it.

A formula this spreadsheet can work out is kept as a formula. Any other keeps
the value the file stored, with a comment naming the formula. Formatting,
charts, merged cells and the file's own comments are not read.

## Install

In Sicompass, open store, then programs, and press Enter on install next to
spreadsheet. The Store checks the release's signature before installing it, and
keeps it up to date.

To install a build of your own instead, copy `plugin.json`, the built `plugin`
program (`plugin.exe` on Windows) and `locales/` into a folder named
`spreadsheet` in the Sicompass plugins folder (`~/.config/sicompass/plugins/`
on Linux, `~/Library/Application Support/sicompass/plugins/` on macOS) and
restart Sicompass.

It asks for access to your files, because it reads and writes spreadsheets
wherever you walk to with it.

## Building from source

```bash
nix develop          # the toolchain
cargo test           # the spreadsheet
cargo build --release
cp target/release/spreadsheet-plugin plugin
```

`./scripts/release-plugin.sh --dry-run` builds this computer's release, packs
it, and signs and verifies it with a throwaway key, the way a release is made.

The office files in `tests/fixtures/` were saved by LibreOffice from
`budget.fods`, which is written by hand.

## Related repositories

- [sicompass](https://github.com/friendlyflow/sicompass), the application
- [sicompass-plugin-sdk](https://github.com/friendlyflow/sicompass-plugin-sdk),
  the SDK and the plugin kit, with the `.ff` format
- [texteditor-plugin-sicompass](https://github.com/friendlyflow/texteditor-plugin-sicompass),
  which edits any `.ff` file as a tree

## Community

Join the conversation on
[Discord](https://discord.com/channels/1464152138753249313/1464152139231137894).

## License

#### Open source license

If you are creating an open source application under a license compatible with
the GNU GPL license v3, you may use this project under the terms of the GPLv3.
See [LICENSE](LICENSE).

## Contributing

Contributions are welcome. Whether it is code, documentation, or feedback, your
input helps make computing more accessible for everyone.
