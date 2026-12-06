//! The grid: a sheet drawn as cells, for the `d` dashboard.
//!
//! Column letters across the top, row numbers down the side, every cell boxed
//! by lines in the theme's `selected` green, the cell under the cursor filled
//! with that same green (the way the list fills its selected row), and a status
//! line at the bottom with the address, what was typed and the comment. The
//! drawing is pure: what to show comes in a [`View`], the scroll position
//! comes back in [`Layout`].
//!
//! The lines are not characters: [`rules`] names them, and the app draws them
//! 1 px thick along the cell edges. So a row of the sheet is one screen row,
//! as tall as a row of the list, with no row of its own for the line under it.
//!
//! On screen, row 0 holds the letters, and data row `r` of the view is on
//! screen row `1 + r`. Column `c` of the view takes the `CELL` cells from
//! `gutter + c * CELL`, its left line on that edge, and its text the
//! `CELL - 2` cells inside, one cell of air on either side.

use sicompass_sdk::ff::Node;
use sicompass_sdk::plugin::{Frame, Palette, Rule, RuleAxis, blank_frame, write_str};

use crate::formula::{CellRef, Value, column_name};
use crate::sheet::{self, Values};

/// A cell's width on screen, in characters, between its lines.
pub const CELL: usize = 12;

/// The characters of a cell its text may use.
const TEXT_WIDTH: usize = CELL - 2;

/// Rows taken by everything but the cells: the letters and the status line.
const CHROME_ROWS: usize = 2;

/// The app's dark theme, for a frame drawn before the app handed its palette
/// over.
pub fn default_palette() -> Palette {
    let p = sicompass_sdk::DashboardPalette::default();
    Palette {
        background: p.background,
        text: p.text,
        header_sep: p.header_sep,
        selected: p.selected,
        ext_search: p.ext_search,
        scroll_search: p.scroll_search,
        error: p.error,
    }
}

/// Where the grid sits: the first column and row shown, how many fit, and the
/// width of the row numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Layout {
    pub left: usize,
    pub top: usize,
    pub cols: usize,
    pub rows: usize,
    pub gutter: usize,
}

impl Layout {
    /// Fit a grid of `cols` by `rows` character cells, scrolled from `left`
    /// and `top` only as far as it takes to show `cursor`.
    pub fn fit(cols: u16, rows: u16, cursor: CellRef, left: usize, top: usize) -> Layout {
        let (cols, rows) = (cols as usize, rows as usize);
        let visible_rows = rows.saturating_sub(CHROME_ROWS).max(1);
        let mut top = top.min(cursor.row);
        if cursor.row >= top + visible_rows {
            top = cursor.row + 1 - visible_rows;
        }
        let last_row = top + visible_rows;
        let gutter = (last_row.to_string().len() + 2).max(4);
        let visible_cols = (cols.saturating_sub(gutter) / CELL).max(1);
        let mut left = left.min(cursor.col);
        if cursor.col >= left + visible_cols {
            left = cursor.col + 1 - visible_cols;
        }
        Layout {
            left,
            top,
            cols: visible_cols,
            rows: visible_rows,
            gutter,
        }
    }

    /// The screen row of the view's data row `r`.
    pub fn screen_row(&self, r: usize) -> usize {
        1 + r
    }

    /// The first screen column of the view's column `c`, on its left line.
    pub fn screen_col(&self, c: usize) -> usize {
        self.gutter + c * CELL
    }

    /// The cell at screen position `(x, y)`, if one is drawn there.
    pub fn cell_at(&self, x: u16, y: u16) -> Option<CellRef> {
        let (x, y) = (x as usize, y as usize);
        if y < 1 || x < self.gutter {
            return None;
        }
        let row = y - 1;
        let col = (x - self.gutter) / CELL;
        (row < self.rows && col < self.cols).then(|| CellRef::new(self.left + col, self.top + row))
    }
}

/// What to draw.
pub struct View<'a> {
    pub sheet: &'a Node,
    pub values: &'a Values,
    pub cursor: CellRef,
    pub layout: Layout,
    pub palette: Palette,
    /// The status line's words, in the user's language.
    pub comment_label: &'a str,
    pub read_only_label: Option<&'a str>,
}

/// `text` cut to `width` characters, with `…` where it was cut.
fn fit_text(text: &str, width: usize) -> String {
    let count = text.chars().count();
    if count <= width {
        return text.to_owned();
    }
    let mut out: String = text.chars().take(width.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// One line, newlines shown as spaces.
fn one_line(text: &str) -> String {
    text.replace(['\n', '\r'], " ")
}

/// The grid's lines, in the theme's `selected` green: one along every row edge
/// and every column edge of the cells shown, the outer border included. The
/// app draws them over the frame [`render`] made with the same `layout`. The
/// rows that do not fit the window (`rows` high) get none.
pub fn rules(l: &Layout, palette: &Palette, rows: u16) -> Vec<Rule> {
    let shown = l.rows.min((rows as usize).saturating_sub(CHROME_ROWS - 1));
    if shown == 0 {
        return Vec::new();
    }
    let (top, bottom) = (l.screen_row(0) as u16, l.screen_row(shown) as u16);
    let (left, right) = (l.gutter as u16, l.screen_col(l.cols) as u16);
    let line = |axis, at: usize, from, to| Rule {
        axis,
        at: at as u16,
        from,
        to,
        color: palette.selected,
    };
    (0..=shown)
        .map(|r| line(RuleAxis::Horizontal, l.screen_row(r), left, right))
        .chain((0..=l.cols).map(|c| line(RuleAxis::Vertical, l.screen_col(c), top, bottom)))
        .collect()
}

pub fn render(view: &View, cols: u16, rows: u16) -> Frame {
    let mut frame = blank_frame(cols, rows);
    let l = view.layout;
    let p = view.palette;
    let width = TEXT_WIDTH;

    // Column letters, centred over their cells.
    for i in 0..l.cols {
        let letter = column_name(l.left + i);
        let x = l.screen_col(i) + 1 + width.saturating_sub(letter.len()) / 2;
        write_str(&mut frame, x as u16, 0, &letter, p.text);
    }

    for r in 0..l.rows {
        let row = l.top + r;
        let y = l.screen_row(r);
        let number = (row + 1).to_string();
        let x = l.gutter.saturating_sub(number.len() + 1);
        write_str(&mut frame, x as u16, y as u16, &number, p.text);
        for i in 0..l.cols {
            let at = CellRef::new(l.left + i, row);
            let value = view.values.get(at);
            let colour = if value.is_error() { p.error } else { p.text };
            let shown = fit_text(&one_line(&value.to_string()), width);
            let len = shown.chars().count();
            // Numbers line up on the right, as in every spreadsheet.
            let pad = if matches!(value, Value::Number(_)) {
                width - len
            } else {
                0
            };
            write_str(
                &mut frame,
                (l.screen_col(i) + 1 + pad) as u16,
                y as u16,
                &shown,
                colour,
            );
        }
    }

    // The cell under the cursor, filled `selected` between its lines. Square,
    // like the cell: no `frame.selection`, which the app would draw as one
    // rounded block the way it draws the list's selected row.
    let c = view.cursor;
    if c.col >= l.left && c.col < l.left + l.cols && c.row >= l.top && c.row < l.top + l.rows {
        let x = l.screen_col(c.col - l.left);
        let y = l.screen_row(c.row - l.top);
        let width = CELL;
        if y < rows as usize {
            for dx in 0..width {
                if let Some(cell) = frame.cells.get_mut(y * cols as usize + x + dx)
                    && x + dx < cols as usize
                {
                    cell.bg = p.selected;
                }
            }
        }
    }

    // The status line: the sheet, the address, what was typed, the comment.
    let mut status = format!(
        "{}  {}  {}",
        sheet::name(view.sheet),
        c,
        one_line(sheet::raw(view.sheet, c))
    );
    if let Some(comment) = sheet::comment(view.sheet, c) {
        status.push_str(&format!(
            "  ({}: {})",
            view.comment_label,
            one_line(comment)
        ));
    }
    if let Some(ro) = view.read_only_label {
        status.push_str(&format!("  [{ro}]"));
    }
    let y = rows.saturating_sub(1);
    write_str(
        &mut frame,
        1,
        y,
        &fit_text(&status, (cols as usize).saturating_sub(2)),
        p.text,
    );
    frame
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheet::evaluate;

    fn text_of_row(f: &Frame, row: u16) -> String {
        let start = row as usize * f.cols as usize;
        f.cells[start..start + f.cols as usize]
            .iter()
            .map(|c| c.ch)
            .collect::<String>()
            .trim_end()
            .to_owned()
    }

    fn sample() -> Node {
        let mut b = Node::branch(
            "B:",
            vec![Node::new("Amount"), Node::new("900"), Node::new("=B2/0")],
        );
        b.children[1].children.push(Node::new("checked"));
        b.rehash();
        Node::branch(
            "budget:",
            vec![
                Node::branch("A:", vec![Node::new("Item"), Node::new("Rent")]),
                b,
            ],
        )
    }

    fn light() -> Palette {
        Palette {
            background: 0xFFFFFFFF,
            text: 0x000000FF,
            header_sep: 0xE0E0E0FF,
            selected: 0xC0ECB8FF,
            ext_search: 0x333333FF,
            scroll_search: 0xA8C7FAFF,
            error: 0xFF0000FF,
        }
    }

    fn draw_with(cursor: CellRef, cols: u16, rows: u16, palette: Palette) -> Frame {
        let s = sample();
        let values = evaluate(&s);
        let layout = Layout::fit(cols, rows, cursor, 0, 0);
        render(
            &View {
                sheet: &s,
                values: &values,
                cursor,
                layout,
                palette,
                comment_label: "comment",
                read_only_label: None,
            },
            cols,
            rows,
        )
    }

    fn draw(cursor: CellRef, cols: u16, rows: u16) -> Frame {
        draw_with(cursor, cols, rows, default_palette())
    }

    /// A row of the sheet is one screen row: no row of its own for the line
    /// under it, which used to put half a line of air above and below the text.
    #[test]
    fn the_grid_shows_letters_numbers_and_values_one_row_each() {
        let f = draw(CellRef::new(1, 1), 60, 12);
        assert_eq!(f.cells.len(), 60 * 12);
        let header = text_of_row(&f, 0);
        assert!(header.contains('A') && header.contains('B'), "{header}");
        // Data rows 1, 2 and 3 are on screen rows 1, 2 and 3.
        assert!(text_of_row(&f, 1).contains("Item"));
        let row2 = text_of_row(&f, 2);
        assert!(row2.starts_with("  2  Rent"), "{row2}");
        let l = Layout::fit(60, 12, CellRef::new(1, 1), 0, 0);
        let end_of_b = l.screen_col(2) - 1;
        assert_eq!(
            &row2[end_of_b - 3..end_of_b],
            "900",
            "numbers on the right, one cell from the line: {row2}"
        );
        assert!(text_of_row(&f, 3).contains("#DIV/0!"));
    }

    /// The lines are the app's to draw, 1 px on the cell edges: none of them is
    /// a character in the frame.
    #[test]
    fn the_lines_are_rules_in_the_theme_green_along_every_edge() {
        for palette in [default_palette(), light()] {
            let f = draw_with(CellRef::new(0, 0), 60, 12, palette);
            assert!(
                f.cells.iter().all(|c| !"─│┌┬┐├┼┤└┴┘".contains(c.ch)),
                "no box-drawing characters"
            );
            let l = Layout::fit(60, 12, CellRef::new(0, 0), 0, 0);
            let rules = rules(&l, &palette, 12);
            assert!(rules.iter().all(|r| r.color == palette.selected));
            let across: Vec<_> = rules
                .iter()
                .filter(|r| r.axis == RuleAxis::Horizontal)
                .collect();
            let down: Vec<_> = rules
                .iter()
                .filter(|r| r.axis == RuleAxis::Vertical)
                .collect();
            // Above every row and under the last, between every column and at
            // both ends.
            assert_eq!(across.len(), l.rows + 1);
            assert_eq!(down.len(), l.cols + 1);
            assert_eq!(across[0].at, 1, "under the letters");
            assert_eq!(across[l.rows].at as usize, l.screen_row(l.rows));
            assert!(
                across
                    .iter()
                    .all(|r| (r.from as usize, r.to as usize) == (l.gutter, l.screen_col(l.cols)))
            );
            assert_eq!(down[0].at as usize, l.gutter);
            assert!(
                down.iter()
                    .all(|r| (r.from, r.to as usize) == (1, l.screen_row(l.rows)))
            );
        }
    }

    #[test]
    fn the_cursor_cell_is_filled_green_and_the_status_line_describes_it() {
        let palette = light();
        let f = draw_with(CellRef::new(1, 1), 60, 12, palette);
        assert!(
            f.selection.is_none(),
            "no selection region, which the app would round"
        );
        let l = Layout::fit(60, 12, CellRef::new(1, 1), 0, 0);
        let (x, y) = (l.screen_col(1), l.screen_row(1));
        for dx in 0..CELL {
            assert_eq!(
                f.cells[y * 60 + x + dx].bg,
                palette.selected,
                "B2, all of it"
            );
        }
        let filled = f.cells.iter().filter(|c| c.bg == palette.selected).count();
        assert_eq!(filled, CELL, "only the cursor cell, between its lines");
        let status = text_of_row(&f, 11);
        assert!(status.contains("budget  B2  900"), "{status}");
        assert!(status.contains("(comment: checked)"), "{status}");
    }

    #[test]
    fn the_grid_scrolls_to_keep_the_cursor_in_view() {
        let l = Layout::fit(40, 9, CellRef::new(9, 30), 0, 0);
        assert_eq!(l.rows, 7, "all but the letters and the status line");
        assert!(l.top <= 30 && 30 < l.top + l.rows);
        assert!(l.left <= 9 && 9 < l.left + l.cols);
        // Back up again: the view follows only as far as it must.
        let back = Layout::fit(40, 9, CellRef::new(9, 29), l.left, l.top);
        assert_eq!(back.top, l.top);
        let home = Layout::fit(40, 9, CellRef::new(0, 0), l.left, l.top);
        assert_eq!((home.left, home.top), (0, 0));
    }

    #[test]
    fn a_click_finds_the_cell_under_it() {
        let l = Layout::fit(60, 12, CellRef::new(0, 0), 0, 0);
        let at = |c: usize, r: usize| (l.screen_col(c) as u16, l.screen_row(r) as u16);
        let (x, y) = at(0, 0);
        assert_eq!(l.cell_at(x, y), Some(CellRef::new(0, 0)));
        let (x, y) = at(1, 2);
        assert_eq!(l.cell_at(x + 3, y), Some(CellRef::new(1, 2)));
        assert_eq!(l.cell_at(0, y), None, "the row numbers");
        assert_eq!(l.cell_at(x, 0), None, "the letters");
    }

    #[test]
    fn long_text_is_cut_with_an_ellipsis() {
        assert_eq!(fit_text("abcdefghijklmnop", 5), "abcd…");
        assert_eq!(fit_text("abc", 5), "abc");
    }

    #[test]
    fn a_tiny_window_still_draws_a_whole_frame() {
        let f = draw(CellRef::new(3, 3), 5, 1);
        assert_eq!(f.cells.len(), 5);
        let l = Layout::fit(5, 1, CellRef::new(3, 3), 0, 0);
        assert!(rules(&l, &default_palette(), 1).is_empty());
    }
}
