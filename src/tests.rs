//! The plugin as the app drives it: rows, paths, edits, undo, commands and
//! the grid, on spreadsheets in a temporary folder.

use std::cell::RefCell;
use std::path::PathBuf;

use super::*;
use sicompass_sdk::plugin::{Key, Keysym};

/// A trash that keeps each item in a folder of its own, so no test ever puts
/// a fixture in the developer's real trash.
#[derive(Default)]
struct FakeDesktop(RefCell<Vec<(PathBuf, PathBuf, tempfile::TempDir)>>);

impl Desktop for FakeDesktop {
    fn trash(&self, path: &Path) -> Result<(), String> {
        std::fs::symlink_metadata(path).map_err(|e| e.to_string())?;
        let dir = tempfile::tempdir().unwrap();
        let kept = dir.path().join("item");
        std::fs::rename(path, &kept).map_err(|e| e.to_string())?;
        self.0.borrow_mut().push((path.to_path_buf(), kept, dir));
        Ok(())
    }

    fn restore(&self, path: &Path) -> Result<(), String> {
        let mut items = self.0.borrow_mut();
        let at = items
            .iter()
            .rposition(|(orig, _, _)| orig == path)
            .ok_or("not in the trash")?;
        let (orig, kept, _dir) = items.remove(at);
        std::fs::rename(kept, orig).map_err(|e| e.to_string())
    }
}

fn open_at(root: &Path) -> Spreadsheet {
    Spreadsheet::new_at(root.to_owned(), Box::new(FakeDesktop::default()))
}

fn key_of(e: &FfonElement) -> String {
    match e {
        FfonElement::Str(s) => s.clone(),
        FfonElement::Obj(o) => o.key.clone(),
    }
}

fn rows(s: &mut Spreadsheet) -> Vec<String> {
    s.fetch().iter().map(key_of).collect()
}

/// The rows as they read, tags left out.
fn shown(s: &mut Spreadsheet) -> Vec<String> {
    rows(s).iter().map(|r| tags::strip_display(r)).collect()
}

/// The row whose text (tags left out) is `text`.
fn row(s: &mut Spreadsheet, text: &str) -> String {
    rows(s)
        .into_iter()
        .find(|r| tags::strip_display(r) == text)
        .unwrap_or_else(|| panic!("no row {text:?} in {:?}", shown(s)))
}

/// Right on the row reading `text`: the app pushes the inside of its input.
fn right(s: &mut Spreadsheet, text: &str) {
    let r = row(s, text);
    s.push_path(&tags::extract_input(&r).unwrap_or_else(|| tags::strip_display(&r)));
}

/// The `<input>` of a row, as the app hands it to `commit_edit`.
fn input_of(row: &str) -> String {
    tags::format_input(&tags::extract_input(row).expect("an input"))
}

fn press(s: &mut Spreadsheet, sym: Keysym) {
    s.dashboard_key(Key {
        sym,
        ctrl: false,
        shift: false,
        alt: false,
    });
}

/// A sheet `budget` with columns A (Item, Rent, Food) and B (Amount, 900,
/// 250, =SUM(B2:B3)), and a comment on B2. In pre-order: budget 0, A 1,
/// Item 2, Rent 3, Food 4, B 5, Amount 6, 900 7, its comment 8, 250 9,
/// the SUM 10.
fn budget() -> Node {
    let mut b = Node::branch(
        "B:",
        vec![
            Node::new("Amount"),
            Node::new("900"),
            Node::new("250"),
            Node::new("=SUM(B2:B3)"),
        ],
    );
    b.children[1].children.push(Node::new("checked"));
    b.rehash();
    Node::branch(
        "",
        vec![Node::branch(
            "budget:",
            vec![
                Node::branch(
                    "A:",
                    vec![Node::new("Item"), Node::new("Rent"), Node::new("Food")],
                ),
                b,
            ],
        )],
    )
}

/// A folder with `a.ff` (the budget), a folder `sub`, and a text file the
/// plugin leaves out. The spreadsheet opens on it.
fn setup() -> (tempfile::TempDir, Spreadsheet) {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.ff"), ff::encode(&budget()).unwrap()).unwrap();
    std::fs::write(dir.path().join("notes.txt"), b"x").unwrap();
    std::fs::create_dir(dir.path().join("sub")).unwrap();
    let s = open_at(dir.path());
    (dir, s)
}

fn reopen(dir: &tempfile::TempDir, name: &str) -> Node {
    ff::decode(&std::fs::read(dir.path().join(name)).unwrap()).unwrap()
}

/// The texts of column `col` of the budget sheet, as saved.
fn column(dir: &tempfile::TempDir, col: usize) -> Vec<String> {
    reopen(dir, "a.ff").children[0].children[col]
        .children
        .iter()
        .map(|c| c.content.clone())
        .collect()
}

/// Into `a.ff`, its sheet, and the column whose row reads `col` (`A:`, `B:`).
fn into_column(s: &mut Spreadsheet, col: &str) {
    right(s, "a.ff");
    right(s, "budget:");
    right(s, col);
}

// ---- The folder: the text editor's ----------------------------------------------

#[test]
fn a_folder_lists_its_folders_then_its_spreadsheets_as_the_text_editor_does() {
    let (dir, mut s) = setup();
    assert_eq!(
        rows(&mut s),
        ["<dir><input>sub</input>", "<file><input>a.ff</input>"]
    );
    assert!(s.fetch().iter().all(|e| matches!(e, FfonElement::Obj(_))));
    assert!(s.poll().at_root);
    assert_eq!(s.current_path(), dir.path().to_string_lossy());
}

#[test]
fn an_empty_folder_has_no_rows_so_the_app_offers_its_i() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open_at(dir.path());
    assert!(rows(&mut s).is_empty());
    assert!(s.poll().error.is_none());
}

#[test]
fn a_folder_that_cannot_be_read_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let mut s = open_at(&dir.path().join("gone"));
    assert!(rows(&mut s).is_empty());
    assert!(s.poll().error.unwrap().contains("gone"));
}

#[test]
fn ctrl_a_and_a_name_make_a_spreadsheet_with_one_sheet_and_a_colon_a_folder() {
    let (dir, mut s) = setup();
    assert!(s.commit_edit("", "costs"));
    let root = reopen(&dir, "costs.ff");
    assert_eq!(root.children.len(), 1);
    assert_eq!(root.children[0].content, "sheet 1:");
    assert_eq!(root.children[0].children[0].content, "A:");
    assert_eq!(root.children[0].children[0].children[0].content, "");
    assert!(s.poll().needs_refresh);
    assert!(s.commit_edit("", "archive:"));
    assert!(dir.path().join("archive").is_dir());
    // The create command's way in, too.
    assert!(s.create_file("plan"));
    assert!(dir.path().join("plan.ff").is_file());
    assert!(s.create_directory("old"));
    assert!(dir.path().join("old").is_dir());
}

#[test]
fn a_new_spreadsheet_is_never_written_over_a_file() {
    let (dir, mut s) = setup();
    let before = std::fs::read(dir.path().join("a.ff")).unwrap();
    assert!(!s.commit_edit("", "a"));
    assert!(s.poll().error.is_some());
    assert_eq!(std::fs::read(dir.path().join("a.ff")).unwrap(), before);
}

#[test]
fn i_on_a_file_renames_it() {
    let (dir, mut s) = setup();
    let file = row(&mut s, "a.ff");
    assert!(s.commit_edit(&tags::extract_input(&file).unwrap(), "b.ff"));
    assert!(dir.path().join("b.ff").is_file());
    assert!(!dir.path().join("a.ff").exists());
}

#[test]
fn ctrl_d_moves_a_file_to_the_trash_and_undo_brings_it_back() {
    let (dir, mut s) = setup();
    let file = row(&mut s, "a.ff");
    assert!(s.delete_item(&file));
    assert!(!dir.path().join("a.ff").exists());
    let ops = s.take_timeline_entries();
    assert_eq!(ops.len(), 1);
    s.undo(&ops[0]).unwrap();
    assert!(dir.path().join("a.ff").is_file());
    s.redo(&ops[0]).unwrap();
    assert!(!dir.path().join("a.ff").exists());
}

#[test]
fn right_and_left_walk_folders_and_left_stops_at_the_start() {
    let (dir, mut s) = setup();
    let top = dir.path().to_owned();
    let at = |p: &Path| p.to_string_lossy().into_owned();
    right(&mut s, "sub");
    assert_eq!(s.current_path(), at(&top.join("sub")));
    assert!(!s.poll().at_root);
    s.pop_path();
    right(&mut s, "a.ff");
    assert_eq!(s.current_path(), at(&top.join("a.ff")));
    s.pop_path();
    assert_eq!(s.current_path(), at(&top));
    s.pop_path();
    assert_eq!(
        s.current_path(),
        at(&top),
        "the start is as far as Left goes"
    );
}

#[test]
fn nothing_can_be_added_where_the_user_may_not_write() {
    let (_dir, mut s) = setup();
    assert_eq!(s.cannot_add_here(), None);
}

// ---- Inside a file: the .ff tree, as the text editor shows it ------------------

#[test]
fn a_file_shows_its_tree_as_the_text_editor_does() {
    let (_dir, mut s) = setup();
    right(&mut s, "a.ff");
    let doc = ff::FfDoc::new(budget());
    // One level: the header, then the rows the text editor shows, each branch
    // closed until it is opened.
    let mut expected = vec![FfonElement::new_obj("header")];
    expected.extend(doc.level_to_ffon(&[]));
    assert_eq!(s.fetch(), expected);
    assert_eq!(rows(&mut s), ["header", "<input><src=0>budget:</input>"]);
    let FfonElement::Obj(sheet) = &s.fetch()[1] else {
        panic!("a sheet is a branch");
    };
    assert!(sheet.children.is_empty(), "fetched when opened, not before");

    right(&mut s, "budget:");
    assert_eq!(shown(&mut s), ["header", "A:", "B:"]);
    right(&mut s, "B:");
    assert_eq!(
        shown(&mut s),
        ["header", "Amount", "900", "250", "=SUM(B2:B3)"],
        "what was typed, no values"
    );
    let elems = s.fetch();
    assert!(matches!(elems[1], FfonElement::Str(_)));
    assert!(matches!(elems[2], FfonElement::Obj(_)), "900 has a comment");
    assert_eq!(
        s.current_path(),
        s.root.join("a.ff").join("@0").join("@1").to_string_lossy()
    );
    right(&mut s, "900");
    assert_eq!(shown(&mut s), ["header", "checked"]);
}

#[test]
fn the_header_opens_on_the_level_hash() {
    let (_dir, mut s) = setup();
    right(&mut s, "a.ff");
    s.push_path("header");
    let r = rows(&mut s);
    assert_eq!(r.len(), 1);
    let hash = ff::FfDoc::new(budget()).hash_hex(&[]).unwrap();
    assert_eq!(r[0], format!("sha256: {hash}"));
    s.pop_path();
    assert_eq!(shown(&mut s), ["header", "budget:"]);
}

#[test]
fn the_path_comes_back_from_current_path() {
    let (_dir, mut s) = setup();
    into_column(&mut s, "B:");
    let path = s.current_path().to_owned();
    let mut other = open_at(&s.root.clone());
    other.set_current_path(&path);
    assert_eq!(other.current_path(), path);
    assert_eq!(rows(&mut other), rows(&mut s));
}

/// A restored tab: the app sets each prefix of the saved path in turn and
/// asks which row of the level above it came through.
#[test]
fn a_restored_tab_finds_every_row_of_its_path() {
    let (_dir, mut s) = setup();
    let mut expected = vec![row(&mut s, "a.ff")];
    right(&mut s, "a.ff");
    expected.push(row(&mut s, "budget:"));
    right(&mut s, "budget:");
    expected.push(row(&mut s, "B:"));
    right(&mut s, "B:");

    let full = PathBuf::from(s.current_path());
    let mut prefix = s.root.clone();
    let mut restored = open_at(&s.root.clone());
    for (part, want) in full
        .strip_prefix(&s.root)
        .unwrap()
        .components()
        .zip(&expected)
    {
        prefix.push(part);
        restored.set_current_path(&prefix.to_string_lossy());
        assert_eq!(restored.fetch_subtree_parent_key().as_ref(), Some(want));
    }
    assert_eq!(rows(&mut restored), rows(&mut s));
    restored.set_current_path("/");
    assert!(
        restored.poll().at_root,
        "outside the start folder is the top"
    );
    assert_eq!(restored.fetch_subtree_parent_key(), None);
}

#[test]
fn a_restored_folder_finds_its_row() {
    let (_dir, mut s) = setup();
    s.set_current_path(&s.root.join("sub").to_string_lossy());
    assert_eq!(
        s.fetch_subtree_parent_key().as_deref(),
        Some("<dir><input>sub</input>")
    );
}

// ---- Editing a file: the text editor's .ff editing ----------------------------

#[test]
fn editing_a_cell_saves_the_file_and_keeps_its_comment() {
    let (dir, mut s) = setup();
    into_column(&mut s, "B:");
    let b2 = row(&mut s, "900");
    assert!(s.commit_edit(&input_of(&b2), "1000"));
    assert!(s.poll().needs_refresh);
    assert_eq!(shown(&mut s)[2], "1000");
    let saved = reopen(&dir, "a.ff");
    let cell = &saved.children[0].children[1].children[1];
    assert_eq!(cell.content, "1000");
    assert_eq!(cell.children[0].content, "checked");
    assert!(saved.verify());
}

#[test]
fn a_formula_is_typed_as_text() {
    let (dir, mut s) = setup();
    into_column(&mut s, "A:");
    let a3 = row(&mut s, "Food");
    assert!(s.commit_edit(&input_of(&a3), "=1+2"));
    assert_eq!(column(&dir, 0), ["Item", "Rent", "=1+2"]);
    assert_eq!(shown(&mut s)[3], "=1+2");
}

#[test]
fn ctrl_i_and_ctrl_a_insert_and_undo_and_redo_replay_it() {
    let (dir, mut s) = setup();
    into_column(&mut s, "A:");
    // Ctrl+I on Rent (node 3): the app asks for `<srcins=3>`.
    assert!(s.commit_edit("<input><srcins=3></input>", "Water"));
    assert_eq!(column(&dir, 0), ["Item", "Water", "Rent", "Food"]);
    let ops = s.take_timeline_entries();
    assert_eq!(ops.len(), 1);
    s.undo(&ops[0]).unwrap();
    assert_eq!(column(&dir, 0), ["Item", "Rent", "Food"]);
    s.redo(&ops[0]).unwrap();
    assert_eq!(column(&dir, 0), ["Item", "Water", "Rent", "Food"]);
}

#[test]
fn ctrl_a_after_the_last_column_with_a_colon_makes_a_new_column() {
    let (dir, mut s) = setup();
    right(&mut s, "a.ff");
    right(&mut s, "budget:");
    // Ctrl+A on B (node 5): `<srcins=6>`, after it and its cells.
    assert!(s.commit_edit("<input><srcins=6></input>", "C:"));
    let saved = reopen(&dir, "a.ff");
    assert_eq!(saved.children[0].children[2].content, "C:");
    assert_eq!(shown(&mut s), ["header", "A:", "B:", "C:"]);
    assert!(matches!(s.fetch()[3], FfonElement::Obj(_)), "a branch");
}

#[test]
fn the_i_of_an_empty_level_appends() {
    let (dir, mut s) = setup();
    into_column(&mut s, "A:");
    assert!(s.commit_edit("", "Total"));
    assert_eq!(column(&dir, 0), ["Item", "Rent", "Food", "Total"]);
}

#[test]
fn ctrl_d_deletes_a_node_and_undo_puts_it_back() {
    let (dir, mut s) = setup();
    into_column(&mut s, "A:");
    let rent = row(&mut s, "Rent");
    assert!(s.delete_item(&rent));
    assert_eq!(column(&dir, 0), ["Item", "Food"]);
    let ops = s.take_timeline_entries();
    s.undo(&ops[0]).unwrap();
    assert_eq!(column(&dir, 0), ["Item", "Rent", "Food"]);
}

#[test]
fn an_undo_reaches_the_file_after_the_list_left_it() {
    let (dir, mut s) = setup();
    into_column(&mut s, "A:");
    let food = row(&mut s, "Food");
    assert!(s.delete_item(&food));
    let ops = s.take_timeline_entries();
    for _ in 0..3 {
        s.pop_path();
    }
    assert!(s.file.is_none());
    s.undo(&ops[0]).unwrap();
    assert_eq!(column(&dir, 0), ["Item", "Rent", "Food"]);
}

#[test]
fn an_undo_replay_of_a_typed_row_edits_it_back() {
    let (dir, mut s) = setup();
    into_column(&mut s, "A:");
    let before = input_of(&row(&mut s, "Rent"));
    assert!(s.commit_edit(&before, "Lease"));
    // The app's undo: the row as it is now, then the row as it was.
    let after = input_of(&row(&mut s, "Lease"));
    assert!(s.commit_edit(&after, &before));
    assert_eq!(column(&dir, 0), ["Item", "Rent", "Food"]);
}

#[test]
fn what_a_spreadsheet_does_not_know_survives_an_edit() {
    let dir = tempfile::tempdir().unwrap();
    let mut root = budget();
    let a1 = &mut root.children[0].children[0].children[0];
    a1.children
        .push(Node::branch("note", vec![Node::new("deeper")]));
    a1.children.push(Node::new("second"));
    root.rehash();
    std::fs::write(dir.path().join("a.ff"), ff::encode(&root).unwrap()).unwrap();
    let mut s = open_at(dir.path());
    into_column(&mut s, "B:");
    let b3 = row(&mut s, "250");
    assert!(s.commit_edit(&input_of(&b3), "300"));
    let saved = reopen(&dir, "a.ff");
    let a1 = &saved.children[0].children[0].children[0];
    assert_eq!(a1.children.len(), 2);
    assert_eq!(a1.children[0].children[0].content, "deeper");
    assert_eq!(a1.children[1].content, "second");
}

#[test]
fn the_header_is_neither_edited_nor_added_to() {
    let (dir, mut s) = setup();
    let before = std::fs::read(dir.path().join("a.ff")).unwrap();
    right(&mut s, "a.ff");
    s.push_path("header");
    assert!(!s.commit_edit("", "x"));
    assert_eq!(std::fs::read(dir.path().join("a.ff")).unwrap(), before);
}

// ---- Comments ----------------------------------------------------------------------

#[test]
fn add_comment_puts_the_cursor_in_a_new_comment() {
    let (dir, mut s) = setup();
    into_column(&mut s, "A:");
    let food = row(&mut s, "Food");
    assert!(s.commands().contains(&CMD_ADD_COMMENT.to_owned()));
    s.handle_command(CMD_ADD_COMMENT, &food, 0).unwrap();
    let saved = reopen(&dir, "a.ff");
    assert_eq!(saved.children[0].children[0].children[2].children.len(), 1);
    let p = s.poll();
    // sub is row 0, a.ff row 1. Inside the file every level starts with its
    // header: sheet 0 is row 1, column A row 1, Food row 3, the comment row 1.
    assert_eq!(
        p.navigation_request,
        Some(NavigationRequest::SelectPath(vec![1, 1, 1, 3, 1]))
    );
    assert!(p.announcement.is_some());
    assert_eq!(s.take_timeline_entries().len(), 1);
}

#[test]
fn a_second_comment_is_refused_and_remove_comment_takes_it_away() {
    let (dir, mut s) = setup();
    into_column(&mut s, "B:");
    let b2 = row(&mut s, "900");
    s.handle_command(CMD_ADD_COMMENT, &b2, 0).unwrap();
    assert!(s.poll().error.is_some());
    s.handle_command(CMD_REMOVE_COMMENT, &b2, 0).unwrap();
    assert!(
        reopen(&dir, "a.ff").children[0].children[1].children[1]
            .children
            .is_empty()
    );
    let ops = s.take_timeline_entries();
    s.undo(&ops[0]).unwrap();
    assert_eq!(
        reopen(&dir, "a.ff").children[0].children[1].children[1].children[0].content,
        "checked"
    );
}

#[test]
fn comment_commands_need_a_cell() {
    let (_dir, mut s) = setup();
    right(&mut s, "a.ff");
    let sheet = row(&mut s, "budget:");
    s.handle_command(CMD_ADD_COMMENT, &sheet, 0).unwrap();
    assert!(s.poll().error.is_some());
}

// ---- The grid -------------------------------------------------------------------------

#[test]
fn the_grid_opens_on_the_list_cell_and_enter_comes_back_to_it() {
    let (_dir, mut s) = setup();
    into_column(&mut s, "B:");
    // The cursor on 250 (B3): a.ff row 1, budget row 1, B row 2, 250 row 3.
    s.set_dashboard_entry(&[1, 1, 2, 3]);
    s.enter_dashboard();
    let said = s.poll().announcement.unwrap();
    assert!(
        said.contains("budget") && said.contains("B3, 250"),
        "{said}"
    );
    assert!(s.commands().is_empty(), "no list commands in the grid");

    press(&mut s, Keysym::Down);
    let said = s.poll().announcement.unwrap();
    assert!(
        said.contains("B4, 1150") && said.contains("=SUM(B2:B3)"),
        "{said}"
    );
    press(&mut s, Keysym::Ch('k'));
    press(&mut s, Keysym::Up);
    let said = s.poll().announcement.unwrap();
    assert!(said.contains("comment checked"), "{said}");

    let frame = s.dashboard_render(60, 10);
    let green = render::default_palette().selected;
    assert_eq!(
        frame.cells.iter().filter(|c| c.bg == green).count(),
        render::CELL,
        "the cursor cell, filled"
    );

    press(&mut s, Keysym::Enter);
    let p = s.poll();
    assert_eq!(p.dashboard_request, Some(DashboardRequest::Leave));
    assert_eq!(
        p.navigation_request,
        Some(NavigationRequest::SelectPath(vec![1, 1, 2, 2])),
        "900, row 2 under the header"
    );
    assert!(p.needs_refresh);
    s.leave_dashboard();
    assert!(s.grid.is_none());
}

#[test]
fn a_header_under_the_cursor_counts_as_the_first() {
    let (_dir, mut s) = setup();
    into_column(&mut s, "A:");
    s.set_dashboard_entry(&[1, 1, 1, 0]);
    s.enter_dashboard();
    assert!(s.poll().announcement.unwrap().contains("A1, Item"));
}

#[test]
fn enter_past_the_end_makes_the_cells_up_to_it() {
    let (dir, mut s) = setup();
    s.set_dashboard_entry(&[1]);
    s.enter_dashboard();
    // From A1 to D6.
    for _ in 0..3 {
        press(&mut s, Keysym::Right);
    }
    for _ in 0..5 {
        press(&mut s, Keysym::Down);
    }
    press(&mut s, Keysym::Enter);
    assert_eq!(
        s.poll().navigation_request,
        Some(NavigationRequest::SelectPath(vec![1, 1, 4, 6]))
    );
    let saved = reopen(&dir, "a.ff");
    let sheet = &saved.children[0];
    assert_eq!(sheet.children.len(), 4);
    assert_eq!(sheet.children[2].content, "C:");
    assert_eq!(sheet.children[3].content, "D:");
    assert_eq!(sheet.children[3].children.len(), 6);
    assert!(saved.verify());
}

#[test]
fn escape_past_the_end_lands_on_the_nearest_cell_and_writes_nothing() {
    let (dir, mut s) = setup();
    let before = std::fs::read(dir.path().join("a.ff")).unwrap();
    s.set_dashboard_entry(&[1]);
    s.enter_dashboard();
    for _ in 0..5 {
        press(&mut s, Keysym::Right);
        press(&mut s, Keysym::Down);
    }
    press(&mut s, Keysym::Escape);
    assert_eq!(
        s.poll().navigation_request,
        Some(NavigationRequest::SelectPath(vec![1, 1, 2, 4]))
    );
    assert_eq!(std::fs::read(dir.path().join("a.ff")).unwrap(), before);
}

#[test]
fn the_grid_on_a_folder_row_says_to_stand_on_a_spreadsheet() {
    let (_dir, mut s) = setup();
    s.set_dashboard_entry(&[0]);
    s.enter_dashboard();
    let p = s.poll();
    assert_eq!(p.dashboard_request, Some(DashboardRequest::Leave));
    assert!(p.announcement.is_some());
}

#[test]
fn enter_in_the_grid_shows_in_the_list_the_cells_it_made() {
    let (_dir, mut s) = setup();
    into_column(&mut s, "A:");
    s.set_dashboard_entry(&[1, 1, 1, 1]);
    s.enter_dashboard();
    for _ in 0..4 {
        press(&mut s, Keysym::Down);
    }
    press(&mut s, Keysym::Enter);
    s.leave_dashboard();
    assert_eq!(rows(&mut s).len(), 6, "the header and A1 to A5");
}

#[test]
fn a_click_moves_the_grid_cursor() {
    let (_dir, mut s) = setup();
    s.set_dashboard_entry(&[1]);
    s.enter_dashboard();
    s.dashboard_render(60, 10);
    let l = s.grid.as_ref().unwrap().layout;
    s.dashboard_mouse(Mouse {
        kind: MouseKind::Press,
        button: Some(MouseButton::Left),
        col: l.screen_col(1) as u16 + 2,
        row: l.screen_row(1) as u16,
        ctrl: false,
        shift: false,
        alt: false,
    });
    assert_eq!(s.grid.as_ref().unwrap().cursor, CellRef::new(1, 1));
}

// ---- Office files -----------------------------------------------------------------------

/// A folder holding the `.xlsx` fixture.
fn office() -> (tempfile::TempDir, Spreadsheet) {
    let dir = tempfile::tempdir().unwrap();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/budget.xlsx");
    std::fs::copy(fixture, dir.path().join("budget.xlsx")).unwrap();
    let s = open_at(dir.path());
    (dir, s)
}

#[test]
fn an_office_file_shows_as_a_tree_and_every_edit_is_refused() {
    let (dir, mut s) = office();
    let before = std::fs::read(dir.path().join("budget.xlsx")).unwrap();
    right(&mut s, "budget.xlsx");
    assert_eq!(shown(&mut s), ["header", "budget:", "notes:"]);
    right(&mut s, "budget:");
    right(&mut s, "B:");
    assert_eq!(
        shown(&mut s),
        ["header", "Amount", "900", "250.5", "=SUM(B2:B3)", "900"]
    );

    let b2 = row(&mut s, "Amount");
    assert!(!s.commit_edit(&input_of(&b2), "1"));
    let said = s.poll().error.unwrap();
    assert!(said.contains("save as .ff"), "{said}");
    assert!(!s.delete_item(&b2));
    assert!(s.cannot_add_here().unwrap().contains("budget.xlsx"));
    s.handle_command(CMD_ADD_COMMENT, &b2, 0).unwrap();
    assert!(s.poll().error.is_some());
    assert_eq!(
        std::fs::read(dir.path().join("budget.xlsx")).unwrap(),
        before
    );
}

#[test]
fn save_as_ff_from_inside_the_file_writes_an_editable_copy_once() {
    let (dir, mut s) = office();
    right(&mut s, "budget.xlsx");
    s.handle_command(CMD_SAVE_AS_FF, "", 0).unwrap();
    let p = s.poll();
    assert!(p.announcement.unwrap().contains("budget.ff"));
    assert!(p.needs_refresh);
    let copy = reopen(&dir, "budget.ff");
    assert_eq!(
        copy.children[0].children[1].children[3].content,
        "=SUM(B2:B3)"
    );
    s.handle_command(CMD_SAVE_AS_FF, "", 0).unwrap();
    assert!(
        s.poll().error.unwrap().contains("budget.ff"),
        "never over a file"
    );
}

#[test]
fn save_as_ff_works_from_the_folder_row_too_and_only_for_office_files() {
    let (dir, mut s) = office();
    let file = row(&mut s, "budget.xlsx");
    s.handle_command(CMD_SAVE_AS_FF, &file, 0).unwrap();
    assert!(dir.path().join("budget.ff").is_file());
    s.poll();
    let own = row(&mut s, "budget.ff");
    s.handle_command(CMD_SAVE_AS_FF, &own, 0).unwrap();
    assert!(s.poll().error.is_some());
}

#[test]
fn the_grid_opens_on_an_office_file_and_enter_adds_nothing() {
    let (dir, mut s) = office();
    let before = std::fs::read(dir.path().join("budget.xlsx")).unwrap();
    s.set_dashboard_entry(&[0]);
    s.enter_dashboard();
    for _ in 0..9 {
        press(&mut s, Keysym::Down);
    }
    let frame = s.dashboard_render(60, 12);
    let status: String = frame.cells[11 * 60..].iter().map(|c| c.ch).collect();
    assert!(status.contains("read-only"), "{status}");
    press(&mut s, Keysym::Enter);
    assert_eq!(
        s.poll().navigation_request,
        Some(NavigationRequest::SelectPath(vec![0, 1, 1, 5])),
        "A5, the last cell there is, under the header"
    );
    assert_eq!(
        std::fs::read(dir.path().join("budget.xlsx")).unwrap(),
        before
    );
}

// ---- Strings ------------------------------------------------------------------------------

const LOCALES: [(&str, &str); 4] = [
    ("en-US", include_str!("../locales/en-US.ftl")),
    ("nl-BE", include_str!("../locales/nl-BE.ftl")),
    ("fr-BE", include_str!("../locales/fr-BE.ftl")),
    ("de-BE", include_str!("../locales/de-BE.ftl")),
];

fn ids(ftl: &str) -> Vec<&str> {
    ftl.lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| l.split_once(" = ").map(|(id, _)| id.trim()))
        .collect()
}

#[test]
fn every_language_has_the_same_strings() {
    let en = ids(LOCALES[0].1);
    for (locale, ftl) in &LOCALES[1..] {
        assert_eq!(ids(ftl), en, "{locale} has drifted from en-US");
    }
    for id in &en {
        assert!(id.starts_with("spreadsheet-"), "{id}");
    }
}

#[test]
fn the_tutorial_has_four_paragraphs_in_every_language() {
    for (locale, ftl) in &LOCALES {
        let tutorial: Vec<&str> = ids(ftl)
            .into_iter()
            .filter(|id| id.starts_with("spreadsheet-tutorial"))
            .collect();
        assert_eq!(
            tutorial,
            [
                "spreadsheet-tutorial",
                "spreadsheet-tutorial-2",
                "spreadsheet-tutorial-3",
                "spreadsheet-tutorial-4"
            ],
            "{locale}"
        );
    }
}

#[test]
fn no_string_has_an_em_dash_or_a_semicolon() {
    for (locale, ftl) in &LOCALES {
        for line in ftl.lines().filter(|l| !l.starts_with('#')) {
            if let Some((id, text)) = line.split_once(" = ") {
                assert!(
                    !text.contains('—') && !text.contains(';'),
                    "{locale} {id}: {text}"
                );
            }
        }
    }
}

#[test]
fn every_string_the_code_asks_for_is_there() {
    let source = include_str!("lib.rs");
    let en = ids(LOCALES[0].1);
    let mut rest = source;
    while let Some(at) = rest.find("\"spreadsheet-") {
        let tail = &rest[at + 1..];
        let end = tail.find('"').unwrap();
        let id = &tail[..end];
        assert!(en.contains(&id), "{id} is missing from en-US.ftl");
        rest = &tail[end..];
    }
}
