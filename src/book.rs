//! An open spreadsheet file: its `.ff` tree, and whether it may be written.
//!
//! A `.ff` file is read and written as it is. A `.ods`, `.xlsx` or `.xls`
//! file is read once into the same kind of tree, which the list and the grid
//! show like any other, and is never written: [`Book::read_only`]. Its copy
//! as `.ff` ([`Book::save_as_ff`]) is what the user edits.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use sicompass_sdk::ff::{self, FfDoc, Node};

use crate::files;
use crate::formula::{self, Expr};
use crate::sheet::{self, Values};

pub struct Book {
    pub path: PathBuf,
    pub doc: FfDoc,
    pub read_only: bool,
    /// What an office file held that was not read, see [`SHEET_CELLS`].
    pub left_out: Vec<LeftOut>,
    /// Worked-out values per sheet, dropped by [`Book::changed`].
    values: RefCell<HashMap<usize, Rc<Values>>>,
}

/// Cells of an office sheet that were not read: `cells` of them, all below
/// row `after_row` (counted from 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftOut {
    pub sheet: String,
    pub cells: usize,
    pub after_row: usize,
}

/// The most cells an office sheet is read into, the empty ones included.
///
/// A `.ff` column holds every cell down to its last one, so one value far
/// down a sheet costs an empty cell in every row above it, in every column.
/// A real list of 8,000 rows by 32 columns with three stray rows at row
/// 1,048,425 came to 4.5 million cells, and took 40 seconds to open while the
/// app waited. Rows past what fits are left out, and the user is told.
pub const SHEET_CELLS: usize = 1_000_000;

impl Book {
    pub fn new(path: PathBuf, root: Node, read_only: bool) -> Self {
        Book {
            path,
            doc: FfDoc::new(root),
            read_only,
            left_out: Vec::new(),
            values: RefCell::new(HashMap::new()),
        }
    }

    /// The same file, as a book of its own: what the grid works on.
    pub fn copy(&self) -> Book {
        Book {
            left_out: self.left_out.clone(),
            ..Book::new(self.path.clone(), self.doc.root.clone(), self.read_only)
        }
    }

    /// Open `path`: a `.ff` file as it is, an office file read-only.
    pub fn open(path: &Path) -> Result<Book, String> {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if files::is_office(&name) {
            let (root, left_out) = read_office(path, SHEET_CELLS)?;
            return Ok(Book {
                left_out,
                ..Book::new(path.to_owned(), root, true)
            });
        }
        let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
        let root = ff::decode(&bytes).map_err(|e| format!("{e:?}"))?;
        Ok(Book::new(path.to_owned(), root, false))
    }

    /// The tree of a new spreadsheet: one sheet, with an empty column A
    /// holding one empty cell to type into.
    pub fn new_tree(sheet_name: &str) -> Node {
        Node::branch("", vec![new_sheet(sheet_name)])
    }

    /// Forget the worked-out values: the tree changed.
    pub fn changed(&self) {
        self.values.borrow_mut().clear();
    }

    /// The worked-out values of sheet `index`.
    pub fn values(&self, index: usize) -> Rc<Values> {
        if let Some(v) = self.values.borrow().get(&index) {
            return v.clone();
        }
        let v = Rc::new(
            self.doc
                .root
                .children
                .get(index)
                .map(sheet::evaluate)
                .unwrap_or_default(),
        );
        self.values.borrow_mut().insert(index, v.clone());
        v
    }

    pub fn sheet(&self, index: usize) -> Option<&Node> {
        self.doc.root.children.get(index)
    }

    /// Write the tree to its file, through a file beside it that then
    /// replaces it, so a crash mid-write never leaves half a tree.
    pub fn save(&self) -> std::io::Result<()> {
        if self.read_only {
            return Err(std::io::Error::other("read-only"));
        }
        write_atomic(&self.path, &self.encode()?)
    }

    fn encode(&self) -> std::io::Result<Vec<u8>> {
        ff::encode(&self.doc.root).map_err(|e| std::io::Error::other(format!("{e:?}")))
    }

    /// Where [`Book::save_as_ff`] writes: the same name with `.ff`.
    pub fn ff_path(&self) -> PathBuf {
        self.path.with_extension(files::OWN_EXTENSION)
    }

    /// Write this book as a new `.ff` file beside it. Never over a file that
    /// is there already.
    pub fn save_as_ff(&self) -> std::io::Result<PathBuf> {
        let target = self.ff_path();
        let bytes = self.encode()?;
        let mut file = std::fs::File::create_new(&target)?;
        std::io::Write::write_all(&mut file, &bytes)?;
        Ok(target)
    }
}

/// A new sheet: named, with an empty column A holding one empty cell.
pub fn new_sheet(name: &str) -> Node {
    Node::branch(sheet_content(name), vec![new_column(0, "")])
}

/// A sheet node's content: its name and the `:` that marks it a branch.
pub fn sheet_content(name: &str) -> String {
    format!("{}:", name.trim().trim_end_matches(':').trim_end())
}

/// A new column at position `index`, its first cell holding `first`.
pub fn new_column(index: usize, first: &str) -> Node {
    Node::branch(
        format!("{}:", formula::column_name(index)),
        vec![Node::new(first)],
    )
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut tmp_name = std::ffi::OsString::from(".");
    tmp_name.push(path.file_name().unwrap_or_default());
    tmp_name.push(".tmp");
    let tmp = path.with_file_name(tmp_name);
    if std::fs::write(&tmp, bytes).is_err() {
        return std::fs::write(path, bytes);
    }
    if let Ok(meta) = std::fs::metadata(path) {
        let _ = std::fs::set_permissions(&tmp, meta.permissions());
    }
    std::fs::rename(&tmp, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

// ---------------------------------------------------------------------------
// .ods, .xlsx, .xls
// ---------------------------------------------------------------------------

thread_local! {
    /// What the comment says on a cell whose formula this spreadsheet cannot
    /// work out. Set by the plugin in the user's language, English in the tests.
    static UNSUPPORTED: RefCell<String> = RefCell::new("formula not supported: {}".to_owned());
}

/// The comment for an unsupported formula, `{}` standing for the formula.
pub fn set_unsupported_comment(template: String) {
    UNSUPPORTED.with(|u| *u.borrow_mut() = template);
}

fn unsupported_comment(formula: &str) -> String {
    UNSUPPORTED.with(|u| u.borrow().replacen("{}", formula, 1))
}

/// A formula this spreadsheet can work out: it parses, and every function in
/// it is one it knows.
pub fn supported(formula: &str) -> bool {
    fn known(e: &Expr) -> bool {
        match e {
            Expr::Call(name, args) => {
                formula::FUNCTIONS.contains(&name.as_str()) && args.iter().all(known)
            }
            Expr::Neg(e) | Expr::Percent(e) => known(e),
            Expr::Binary(_, a, b) => known(a) && known(b),
            _ => true,
        }
    }
    formula::parse(formula).is_ok_and(|e| known(&e))
}

fn shown(data: &calamine::Data) -> String {
    use calamine::Data;
    match data {
        Data::Int(i) => i.to_string(),
        Data::Float(f) => formula::format_number(*f),
        Data::Bool(true) => "TRUE".to_owned(),
        Data::Bool(false) => "FALSE".to_owned(),
        other => other.to_string(),
    }
}

/// A formula as an office file stores it, as this spreadsheet writes it: with
/// its `=`, and in A1 style.
///
/// `.xlsx` and `.xls` store `SUM(B2:B3)`. `.ods` stores OpenFormula,
/// `of:=SUM([.B2:.B3])`: references in brackets, each cell after a `.`, and
/// `;` between arguments. A reference to another sheet (`[$Sheet2.A1]`)
/// becomes `Sheet2!A1`, which this spreadsheet does not work out, so such a
/// formula keeps its stored value.
pub fn office_formula(stored: &str) -> String {
    let Some(open) = stored.strip_prefix("of:") else {
        let f = stored.strip_prefix('=').unwrap_or(stored);
        return format!("={f}");
    };
    let open = open.strip_prefix('=').unwrap_or(open);
    let mut out = String::from("=");
    let mut in_text = false;
    let mut in_ref = false;
    let mut at_part_start = false;
    for ch in open.chars() {
        if in_text {
            out.push(ch);
            in_text = ch != '"';
            continue;
        }
        match ch {
            '"' => {
                in_text = true;
                out.push(ch);
            }
            '[' => {
                in_ref = true;
                at_part_start = true;
            }
            ']' if in_ref => in_ref = false,
            '$' if in_ref => {}
            '.' if in_ref && at_part_start => at_part_start = false,
            '.' if in_ref => out.push('!'),
            ':' if in_ref => {
                out.push(':');
                at_part_start = true;
            }
            ';' => out.push(','),
            _ => {
                at_part_start = false;
                out.push(ch);
            }
        }
    }
    out
}

/// A sheet's cells by `(column, row)`: what each holds, and the comment an
/// unsupported formula leaves.
type Cells = HashMap<(usize, usize), (String, Option<String>)>;

/// Put a cell that `stored` this value, and `formula` if it had one.
fn put(cells: &mut Cells, at: (usize, usize), stored: String, formula: Option<&str>) {
    let cell = match formula.filter(|f| !f.is_empty()) {
        None => (stored, None),
        Some(f) => {
            let f = office_formula(f);
            if supported(&f) {
                (f, None)
            } else {
                (stored, Some(unsupported_comment(&f)))
            }
        }
    };
    cells.insert(at, cell);
}

/// An `.xlsx` sheet's cells, read one by one as the file lists them: only the
/// cells that are there. [`range_cells`] would first lay the sheet out from
/// its first cell to its last, a million rows for one stray value at the
/// bottom, which is seconds and a gigabyte.
fn xlsx_cells<RS: std::io::Read + std::io::Seek>(
    xlsx: &mut calamine::Xlsx<RS>,
    name: &str,
) -> Result<Cells, String> {
    let mut reader = xlsx
        .worksheet_cells_reader(name)
        .map_err(|e| e.to_string())?;
    let mut cells = Cells::new();
    while let Some(cell) = reader.next_cell_with_formula().map_err(|e| e.to_string())? {
        let value = calamine::Data::from(cell.value);
        if value == calamine::Data::Empty && cell.formula.as_deref().is_none_or(str::is_empty) {
            continue;
        }
        let (row, col) = cell.pos;
        let stored = if value == calamine::Data::Empty {
            String::new()
        } else {
            shown(&value)
        };
        put(
            &mut cells,
            (col as usize, row as usize),
            stored,
            cell.formula.as_deref(),
        );
    }
    Ok(cells)
}

/// A sheet's cells for a format with no reader of single cells (`.ods`,
/// `.xls`): its values, then its formulas, each as one range.
fn range_cells<RS: std::io::Read + std::io::Seek>(
    book: &mut calamine::Sheets<RS>,
    name: &str,
) -> Result<Cells, String> {
    use calamine::Reader;
    let values = book.worksheet_range(name).map_err(|e| e.to_string())?;
    // Not every format holds formulas: a sheet without them still opens.
    let formulas = book.worksheet_formula(name).ok();

    let mut cells = Cells::new();
    if let Some((r0, c0)) = values.start() {
        for (r, c, data) in values.used_cells() {
            let at = (c0 as usize + c, r0 as usize + r);
            cells.insert(at, (shown(data), None));
        }
    }
    if let Some(formulas) = &formulas
        && let Some((r0, c0)) = formulas.start()
    {
        for (r, c, f) in formulas.used_cells() {
            if f.is_empty() {
                continue;
            }
            let at = (c0 as usize + c, r0 as usize + r);
            let stored = cells.remove(&at).map(|(v, _)| v).unwrap_or_default();
            put(&mut cells, at, stored, Some(f));
        }
    }
    Ok(cells)
}

/// Read an office file into a `.ff` tree: a sheet per worksheet, a column per
/// column up to the last one used, and in each column the cells down to its
/// last one used.
///
/// A sheet takes at most `budget` cells, the empty ones in between included:
/// the rows past that are left out, and said in the [`LeftOut`]s.
///
/// A formula the spreadsheet can work out is kept as a formula. Any other
/// keeps the value the file stored, with a comment saying which formula it
/// was. Formatting, charts and merged cells are not read.
pub fn read_office(path: &Path, budget: usize) -> Result<(Node, Vec<LeftOut>), String> {
    use calamine::Reader;
    let mut book = calamine::open_workbook_auto(path).map_err(|e| e.to_string())?;
    let mut sheets = Vec::new();
    let mut left_out = Vec::new();
    // Every empty cell is the same node, hashed once.
    let empty = Node::new("");
    for name in book.sheet_names() {
        let mut cells = match &mut book {
            calamine::Sheets::Xlsx(xlsx) => xlsx_cells(xlsx, &name)?,
            other => range_cells(other, &name)?,
        };

        let width = cells.keys().map(|(c, _)| c + 1).max().unwrap_or(0);
        let rows = budget.checked_div(width).unwrap_or(0).max(1);
        let before = cells.len();
        cells.retain(|(_, r), _| *r < rows);
        if cells.len() < before {
            left_out.push(LeftOut {
                sheet: name.clone(),
                cells: before - cells.len(),
                after_row: rows,
            });
        }

        let width = cells.keys().map(|(c, _)| c + 1).max().unwrap_or(0);
        let mut heights = vec![0; width];
        for (c, r) in cells.keys() {
            heights[*c] = heights[*c].max(r + 1);
        }
        let mut columns = Vec::with_capacity(width);
        for (col, height) in heights.into_iter().enumerate() {
            let column_cells = (0..height)
                .map(|row| match cells.remove(&(col, row)) {
                    Some((text, Some(comment))) => Node::branch(text, vec![Node::new(comment)]),
                    Some((text, None)) => Node::new(text),
                    None => empty.clone(),
                })
                .collect();
            columns.push(Node::branch(
                format!("{}:", formula::column_name(col)),
                column_cells,
            ));
        }
        sheets.push(Node::branch(sheet_content(&name), columns));
    }
    Ok((Node::branch("", sheets), left_out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_spreadsheet_has_one_sheet_with_a_column_a_and_a_cell() {
        let root = Book::new_tree("sheet 1");
        assert_eq!(root.children.len(), 1);
        let s = &root.children[0];
        assert_eq!(s.content, "sheet 1:");
        assert_eq!(s.children[0].content, "A:");
        assert_eq!(s.children[0].children[0].content, "");
        assert!(root.verify());
    }

    #[test]
    fn a_book_saves_and_opens_again() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("budget.ff");
        let book = Book::new(path.clone(), Book::new_tree("budget"), false);
        book.save().unwrap();
        let again = Book::open(&path).unwrap();
        assert_eq!(again.doc, book.doc);
        assert!(!again.read_only);
        assert!(
            !dir.path().join(".budget.ff.tmp").exists(),
            "the file beside it is gone"
        );
    }

    #[test]
    fn a_read_only_book_is_never_written() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.ff");
        let book = Book::new(path.clone(), Book::new_tree("s"), true);
        assert!(book.save().is_err());
        assert!(!path.exists());
    }

    #[test]
    fn save_as_ff_never_writes_over_a_file() {
        let dir = tempfile::tempdir().unwrap();
        let book = Book::new(dir.path().join("a.xlsx"), Book::new_tree("s"), true);
        let written = book.save_as_ff().unwrap();
        assert_eq!(written, dir.path().join("a.ff"));
        assert!(book.save_as_ff().is_err());
        let back = Book::open(&written).unwrap();
        assert_eq!(back.doc, book.doc);
    }

    #[test]
    fn values_are_worked_out_once_until_the_tree_changes() {
        let mut root = Book::new_tree("s");
        root.children[0].children[0].children[0] = Node::new("=1+1");
        root.rehash();
        let mut book = Book::new("x.ff".into(), root, false);
        let first = book.values(0);
        assert!(Rc::ptr_eq(&first, &book.values(0)));
        book.doc.replace_at(&[0, 0, 0], "=2+2").unwrap();
        book.changed();
        assert_eq!(
            book.values(0).get(formula::CellRef::new(0, 0)).to_string(),
            "4"
        );
    }

    #[test]
    fn only_formulas_of_known_functions_are_kept() {
        assert!(supported("=SUM(A1:A3)*2"));
        assert!(supported("=IF(A1>2,\"y\",\"n\")"));
        assert!(!supported("=VLOOKUP(1,A1:B3,2)"));
        assert!(!supported("=SUM(Sheet2!A1:A3)"));
        assert!(!supported("=SUM(VLOOKUP(1,A1:B3,2))"));
    }

    #[test]
    fn open_formula_becomes_a1_style() {
        assert_eq!(office_formula("of:=SUM([.B2:.B3])"), "=SUM(B2:B3)");
        assert_eq!(office_formula("of:=[.$A$1]*2"), "=A1*2");
        assert_eq!(
            office_formula("of:=IF([.A1]>1;\"a;[.b]\";0)"),
            "=IF(A1>1,\"a;[.b]\",0)",
            "text stays as it is"
        );
        assert_eq!(office_formula("of:=[$Sheet2.A1]+1"), "=Sheet2!A1+1");
        assert!(!supported(&office_formula("of:=[$Sheet2.A1]+1")));
        assert_eq!(office_formula("SUM(B2:B3)"), "=SUM(B2:B3)");
        assert_eq!(office_formula("=A1"), "=A1");
    }

    fn fixture(ext: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/budget.{ext}"))
    }

    /// `tests/fixtures/budget.fods`, saved by LibreOffice as `.ods`, `.xlsx`
    /// and `.xls`: a sheet `budget` with a SUM and a VLOOKUP, and a sheet
    /// `notes` with one cell, C3.
    #[test]
    fn every_office_format_reads_as_the_same_tree() {
        for ext in ["ods", "xlsx", "xls"] {
            let book = Book::open(&fixture(ext)).unwrap();
            assert!(book.read_only, "{ext}");
            let root = &book.doc.root;
            let names: Vec<&str> = root.children.iter().map(sheet::name).collect();
            assert_eq!(names, ["budget", "notes"], "{ext}");

            let budget = &root.children[0];
            let a: Vec<&str> = budget.children[0]
                .children
                .iter()
                .map(|c| c.content.as_str())
                .collect();
            assert_eq!(a, ["Item", "Rent", "Food", "Total", "Lookup"], "{ext}");
            let b = &budget.children[1].children;
            assert_eq!(b[2].content, "250.5", "{ext}");
            assert_eq!(
                b[3].content, "=SUM(B2:B3)",
                "{ext}: a formula it knows is kept"
            );
            assert_eq!(
                b[4].content, "900",
                "{ext}: one it does not keeps its value"
            );
            assert_eq!(
                b[4].children[0].content, "formula not supported: =VLOOKUP(\"Rent\",A2:B3,2,0)",
                "{ext}"
            );
            assert_eq!(
                book.values(0).get(formula::CellRef::new(1, 3)).to_string(),
                "1150.5",
                "{ext}"
            );

            let notes = &root.children[1];
            assert_eq!(notes.children.len(), 3, "{ext}: up to column C");
            assert!(notes.children[0].children.is_empty() && notes.children[1].children.is_empty());
            let c: Vec<&str> = notes.children[2]
                .children
                .iter()
                .map(|c| c.content.as_str())
                .collect();
            assert_eq!(c, ["", "", "far"], "{ext}");
            assert!(root.verify(), "{ext}");
        }
    }

    /// A sheet is read only as far down as its cells fit the budget, and what
    /// was left out is counted.
    #[test]
    fn a_sheet_too_big_is_read_to_the_budget() {
        for ext in ["ods", "xlsx", "xls"] {
            // budget is 2 columns, so 6 cells are its first 3 rows. notes has
            // only C3, so 3 columns and 2 rows, and C3 is left out.
            let (root, left_out) = read_office(&fixture(ext), 6).unwrap();
            let budget = &root.children[0];
            assert_eq!(budget.children.len(), 2, "{ext}");
            let a: Vec<&str> = budget.children[0]
                .children
                .iter()
                .map(|c| c.content.as_str())
                .collect();
            assert_eq!(a, ["Item", "Rent", "Food"], "{ext}");
            assert_eq!(budget.children[1].children.len(), 3, "{ext}");
            assert!(root.children[1].children.is_empty(), "{ext}");
            assert_eq!(
                left_out,
                [
                    LeftOut {
                        sheet: "budget".into(),
                        cells: 4,
                        after_row: 3
                    },
                    LeftOut {
                        sheet: "notes".into(),
                        cells: 1,
                        after_row: 2
                    }
                ],
                "{ext}"
            );
            assert!(root.verify(), "{ext}");
        }
        let book = Book::open(&fixture("xlsx")).unwrap();
        assert!(book.left_out.is_empty(), "a small sheet is read whole");
    }

    #[test]
    fn the_unsupported_comment_names_the_formula() {
        assert_eq!(
            unsupported_comment("=VLOOKUP(1)"),
            "formula not supported: =VLOOKUP(1)"
        );
    }
}
