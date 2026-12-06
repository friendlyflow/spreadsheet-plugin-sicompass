# Project Instructions

spreadsheet-plugin-sicompass is the spreadsheet for
[sicompass](https://github.com/friendlyflow/sicompass). Work on it is usually
driven from a sicompass checkout next to this one (`../sicompass`), whose
`/commit-and-push`, `/release`, `/sync` and `/update-cargo` take this repo's
name as their first argument and then follow the skills in this repo's
`.claude/skills/`.

It is a sicompass **plugin process**: a program (`src/main.rs`) built with the
SDK's `plugin` feature, which sicompass starts and talks to over its stdin and
stdout. The Store installs it from this repo's GitHub releases, one build per
platform. It declares `filesystem ["/"]`, because it reads and writes
spreadsheets anywhere below the `spreadsheetPath` setting. That is a
declaration the user approves, never a sandbox. The plugin platform is
described in `../sicompass/docs/plugin-platform.md` and
`../sicompass/docs/process-plugins.md`.

- `plugin.json` is the manifest. Its `name` (`spreadsheet`) is also the install
  folder, and its `version` must equal the release tag.
- `locales/<lang>.ftl`, every id prefixed `spreadsheet-`, in all four languages,
  with no em dashes and no semicolons (a test holds that, and that every id the
  code asks for exists). `spreadsheet-tutorial` to `-4` are the paragraphs the
  sicompass tutorial shows for it. Keep them true in the same change as a key,
  a command or what is said.

## Architecture

- **The text editor's way of working.** The folder view and the file view
  match `../texteditor-plugin-sicompass`, which is the reference when in doubt.
  - Folders: `<dir>`/`<file>` Obj rows, an empty folder with no rows (so the
    app offers its `i`), Left stopping at the start folder, `commit_edit("",
    name)` creating (`name:` a folder), `commit_edit(old, new)` renaming, and
    `delete_item` trashing through `desktop::Desktop` with an `fs_snapshot`
    undo.
  - A file: a header row, then `doc.level_to_ffon(inner)`, the rows the text
    editor shows for a `.ff`, and the same `.ff` editing (`<src=N>` replaces,
    `<srcins=M>` inserts, an empty `old` appends). Nothing in the list knows
    about sheets, columns or cells, and no row shows a value.
  - **One level per fetch**, unlike the text editor's `to_ffon`: a branch is
    an Obj with no children, which the app asks for when it is opened. An
    office sheet can hold a column of a million cells, and sending every row
    under a level at every fetch held the app up (the app waits for every
    call). `SelectPath` still works, because the app opens each level of the
    path with Right, which fetches it.
- **One tree, two views.** A spreadsheet is a `.ff` tree (`sicompass_sdk::ff`):
  root, then sheets (`name:`), then columns (`A:`, in order), then cells (row
  order), and a cell's first child is its comment (`src/sheet.rs`). Positions
  carry the meaning, never content. The list shows the tree, the `d` grid
  (`src/render.rs`) shows a sheet as cells with their values and only reads it.
  Only the comment commands and the grid know the levels.
- **The tree is edited in place.** Every edit goes through `FfDoc`
  (`replace`, `insert`, `delete`) on the node the user touched, then the whole
  file is written atomically (`book::write_atomic`). Never rebuild a file from
  a model of the plugin's own, and never normalise content the user did not
  edit: a `.ff` from the text editor must keep everything it holds. A test
  holds that. Inserts and deletes are `ProviderOp`s whose payload names the
  file, so an undo reaches it after the list has left it.
- **Values are never stored.** `sheet::evaluate` works out a sheet on a thread
  with a large stack (a long chain of formulas recurses), cached per sheet in
  `Book` until `Book::changed`.
- **The round trip.** `set_dashboard_entry` gives the cursor's indices from the
  plugin's top (folders, the file, then sheet, column, cell). Inside a file
  every level starts with its header row, so a node's row is its position
  plus one, both ways. Enter in the grid
  first adds empty columns and cells up to the cursor (not in an office file),
  then queues `NavigationRequest::SelectPath` with the same kind of indices and
  `DashboardRequest::Leave`, and sets `needs_refresh`. The app refreshes the
  list before it moves the cursor, so the new cells are there to land on.
- **Office files are read-only.** `book::read_office` (calamine) reads `.ods`,
  `.xlsx` and `.xls` into the same tree, shown the same way, translating OpenFormula
  (`of:=SUM([.B2:.B3])`) to A1 style. A formula the engine cannot work out
  keeps its stored value with a comment. Nothing ever writes an office file.
  `save as .ff` writes a copy beside it, never over a file (`File::create_new`).
- **Office files are read within bounds.** A `.ff` column holds every cell down
  to its last, so one stray value at row 1,048,575 costs an empty cell in every
  row above it, in every column. A real `.xlsx` came to 4.5 million cells that
  way and froze the app for 40 seconds. So a sheet is read to at most
  `book::SHEET_CELLS` cells, the rows past that are left out and the user is
  told (`spreadsheet-left-out`), an `.xlsx` is read cell by cell
  (`worksheet_cells_reader`), never as a range from its first cell to its
  last, and the debug build optimises the dependencies (`[profile.dev.package."*"]`),
  since unoptimised calamine and sha2 are ten times slower. The grid works on
  a copy of the open book (`Book::copy`), never a second read.
- **The grid's lines are the app's.** `render::rules` names them as
  `Rule`s along the cell edges (`Plugin::dashboard_rules`, protocol 1.7), and
  the app draws them 1 px thick. They are not box-drawing characters, which
  took a screen row of their own under every row and looked padded and heavy.
  A sheet row is one screen row. An app older than 1.7 draws the grid without
  its lines.

## Environment (Nix)

The toolchain comes from the flake dev shell in [flake.nix](flake.nix): Rust
from rust-overlay with this computer's plugin target (static musl on Linux,
which nixpkgs' rustc has no `std` for) and `jq`. Nothing is installed
system-wide.

- **Check once per session**, then stick with the answer: `command -v cargo`.
  - Non-empty: the shell is inside `nix develop`, so run `cargo ...` directly.
  - Empty: prefix every toolchain command with `nix develop -c`.
- `nix develop -c <cmd>` prints a `warning: Git tree ... is dirty` line on
  stderr first. That warning is noise, not a failure.
- Evaluate the flake through `git+file://$PWD`, never a plain path (a plain path
  copies `target/` into the store and hangs), and always under `timeout`.
- The version lives in `plugin.json` and in `[package] version` in `Cargo.toml`.
  Bump both together.

## Generated files that are committed

- `tests/fixtures/budget.{ods,xlsx,xls}`: saved by LibreOffice from the
  hand-written `budget.fods` (`soffice --headless --convert-to <ext>`, run as
  `env -u LD_LIBRARY_PATH soffice ...` inside the dev shell, with
  `-env:UserInstallation=file://<scratch>` so a running LibreOffice is left
  alone). Regenerate them only when the `.fods` changes.
- `THIRD-PARTY-LICENSES.html`: `cargo about generate about.hbs -o
  THIRD-PARTY-LICENSES.html` (cargo-about 0.9.2, the version the `licenses.yml`
  workflow pins). Regenerate and commit it with any dependency change. The
  workflow fails if it drifts.

## Code Style

Follow standard Rust idioms. Use `#[allow(...)]` sparingly and only when
justified. In `README.md`, do not use em dashes or semicolons. Use commas
instead, or split into separate sentences.

## Testing

- After implementing changes, always run the tests before finishing:
  `cargo test`, `cargo clippy --all-targets`, and `./scripts/release-plugin.sh --dry-run`, which also builds
  this computer's release and verifies it the way the Store will.
- When adding new code, write or update tests.
- If tests fail, fix the code. Never leave a task with failing tests.

## Test Integrity

- Never remove or weaken test assertions to make a failing test pass. Fix the
  code instead.
- If a test itself is genuinely wrong and needs changing, **ask the user
  first** before modifying it.

## Releasing

A release is a `vX.Y.Z` tag on `main`, equal to `plugin.json`'s version. See
`.claude/skills/release/SKILL.md`. Before tagging, run
`nix develop -c ./scripts/release-plugin.sh --dry-run` (needs the
`sicompass-plugin` tool: `cargo install --git
https://github.com/friendlyflow/sicompass-plugin-sdk sicompass-plugin`). The
release workflow signs with the `PLUGIN_SIGNING_KEY` secret and checks it
against the `PLUGIN_PUBLIC_KEY` variable, the key the sicompass store list
names. The secret key file is `~/.config/sicompass/plugin-keys/spreadsheet.key`
on the maintainer's machine. Never print, copy or commit it.

`minAppVersion` in `plugin.json` names the first sicompass release whose SDK
reads `.ff` format 2 (`sicompass_sdk::ff`). Raise it to that release when this
plugin is first released.

The SDK comes from crates.io (the source is `../sicompass-plugin-sdk`). The
`[patch]` in `Cargo.toml` is for working on them together, and is commented
out on main.

A release has one archive per platform. The release workflow builds them on
five runners (Linux x86_64 and arm64 as static musl, macOS arm64 and x86_64,
Windows x86_64), then packs, signs and verifies them in one job.
