//! One sheet of a `.ff` tree, and the values of its cells.
//!
//! A sheet is a node whose children are its columns, in order (A, B, C), and
//! a column's children are its cells, in row order. A cell's content is what
//! was typed into it, and its first child, if it has one, is its comment.
//! Positions carry the meaning, so a node's own content is never read to find
//! out where it is.

use std::collections::{HashMap, HashSet};

use sicompass_sdk::ff::Node;

use crate::formula::{self, CellRef, Cells, Value};

/// How long a chain of formulas, each using the next, may be before it is
/// treated as one that never ends.
const MAX_CHAIN: usize = 10_000;

/// The cell at `at`, if the sheet has one there.
pub fn cell(sheet: &Node, at: CellRef) -> Option<&Node> {
    sheet.children.get(at.col)?.children.get(at.row)
}

/// What was typed into the cell at `at`. Empty where there is no cell.
pub fn raw(sheet: &Node, at: CellRef) -> &str {
    cell(sheet, at).map_or("", |c| c.content.as_str())
}

/// The cell's comment: the content of its first child.
pub fn comment(sheet: &Node, at: CellRef) -> Option<&str> {
    cell(sheet, at)?
        .children
        .first()
        .map(|c| c.content.as_str())
}

/// The number of columns, and the length of the longest column.
pub fn size(sheet: &Node) -> (usize, usize) {
    let rows = sheet.children.iter().map(|c| c.children.len()).max();
    (sheet.children.len(), rows.unwrap_or(0))
}

/// A sheet's name: its node's content without the `:` that marks a branch.
pub fn name(sheet: &Node) -> &str {
    sheet.content.trim_end_matches(':')
}

/// The worked-out value of every cell of a sheet.
#[derive(Debug, Default)]
pub struct Values {
    map: HashMap<CellRef, Value>,
}

impl Values {
    pub fn get(&self, at: CellRef) -> Value {
        self.map.get(&at).cloned().unwrap_or(Value::Empty)
    }
}

/// Work out every cell of `sheet`.
///
/// Column by column, top to bottom, so a running total down a column finds
/// the cell above it already worked out. A chain the other way can still be
/// long, so the work runs on a thread with a stack that holds `MAX_CHAIN`
/// levels.
pub fn evaluate(sheet: &Node) -> Values {
    std::thread::scope(|s| {
        std::thread::Builder::new()
            .stack_size(512 << 20)
            .spawn_scoped(s, || evaluate_here(sheet))
            .ok()
            .and_then(|h| h.join().ok())
            .unwrap_or_else(|| evaluate_here_shallow(sheet))
    })
}

fn evaluate_here(sheet: &Node) -> Values {
    let mut eval = Eval::new(sheet, MAX_CHAIN);
    for (col, column) in sheet.children.iter().enumerate() {
        for row in 0..column.children.len() {
            eval.value(CellRef::new(col, row));
        }
    }
    Values { map: eval.memo }
}

/// Where no thread could be started: the same, with a chain short enough for
/// the stack this thread has.
fn evaluate_here_shallow(sheet: &Node) -> Values {
    let mut eval = Eval::new(sheet, 200);
    for (col, column) in sheet.children.iter().enumerate() {
        for row in 0..column.children.len() {
            eval.value(CellRef::new(col, row));
        }
    }
    Values { map: eval.memo }
}

struct Eval<'a> {
    sheet: &'a Node,
    memo: HashMap<CellRef, Value>,
    visiting: HashSet<CellRef>,
    max_chain: usize,
    bounds: (usize, usize),
}

impl<'a> Eval<'a> {
    fn new(sheet: &'a Node, max_chain: usize) -> Self {
        Eval {
            sheet,
            memo: HashMap::new(),
            visiting: HashSet::new(),
            max_chain,
            bounds: size(sheet),
        }
    }
}

impl Cells for Eval<'_> {
    fn value(&mut self, at: CellRef) -> Value {
        if let Some(v) = self.memo.get(&at) {
            return v.clone();
        }
        let text = raw(self.sheet, at);
        let Some(src) = text.strip_prefix('=') else {
            let v = formula::literal(text);
            self.memo.insert(at, v.clone());
            return v;
        };
        if self.visiting.contains(&at) || self.visiting.len() >= self.max_chain {
            return Value::Error(formula::Error::Cycle);
        }
        self.visiting.insert(at);
        let v = match formula::parse(src) {
            Ok(expr) => formula::eval(&expr, self),
            Err(e) => Value::Error(e),
        };
        self.visiting.remove(&at);
        self.memo.insert(at, v.clone());
        v
    }

    fn bounds(&self) -> (usize, usize) {
        self.bounds
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sheet from columns of cell texts.
    fn sheet(columns: &[&[&str]]) -> Node {
        Node::branch(
            "s:",
            columns
                .iter()
                .enumerate()
                .map(|(i, cells)| {
                    Node::branch(
                        format!("{}:", formula::column_name(i)),
                        cells.iter().map(|c| Node::new(*c)).collect(),
                    )
                })
                .collect(),
        )
    }

    fn shown(values: &Values, addr: &str) -> String {
        values.get(formula::parse_ref(addr).unwrap()).to_string()
    }

    #[test]
    fn formulas_use_the_values_of_other_cells_and_other_formulas() {
        let s = sheet(&[
            &["Item", "Rent", "Food", "Total"],
            &["Amount", "900", "250", "=SUM(B2:B3)"],
            &["", "=B2*2", "=C2+B4", "=AVERAGE(B2:B3)"],
        ]);
        let v = evaluate(&s);
        assert_eq!(shown(&v, "B4"), "1150");
        assert_eq!(shown(&v, "C2"), "1800");
        assert_eq!(shown(&v, "C3"), "2950");
        assert_eq!(shown(&v, "C4"), "575");
        assert_eq!(shown(&v, "A1"), "Item");
        assert_eq!(shown(&v, "Z99"), "");
    }

    #[test]
    fn a_formula_that_uses_itself_is_a_cycle_and_so_is_what_uses_it() {
        let s = sheet(&[&["=A2", "=A1", "=A1+1", "5"]]);
        let v = evaluate(&s);
        assert_eq!(shown(&v, "A1"), "#CYCLE!");
        assert_eq!(shown(&v, "A2"), "#CYCLE!");
        assert_eq!(shown(&v, "A3"), "#CYCLE!");
        assert_eq!(shown(&v, "A4"), "5");
    }

    #[test]
    fn a_long_chain_up_a_column_still_works_out() {
        // A1 = A2 + 1, A2 = A3 + 1, ..., the last one 0: every cell waits on
        // the one below it, so the first one walks the whole chain.
        let n = 5_000;
        let mut cells: Vec<String> = (0..n - 1).map(|i| format!("=A{}+1", i + 2)).collect();
        cells.push("0".into());
        let refs: Vec<&str> = cells.iter().map(String::as_str).collect();
        let v = evaluate(&sheet(&[&refs]));
        assert_eq!(shown(&v, "A1"), (n - 1).to_string());
    }

    #[test]
    fn a_cells_comment_is_its_first_child() {
        let mut s = sheet(&[&["1", "2"]]);
        s.children[0].children[1]
            .children
            .push(Node::new("checked by Ann"));
        assert_eq!(comment(&s, CellRef::new(0, 1)), Some("checked by Ann"));
        assert_eq!(comment(&s, CellRef::new(0, 0)), None);
        assert_eq!(size(&s), (1, 2));
        assert_eq!(name(&s), "s");
    }
}
