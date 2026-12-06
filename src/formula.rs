//! Formulas: a small parser and evaluator, with no dependency.
//!
//! A cell whose text starts with `=` is a formula. What it may hold:
//!
//! - numbers (`1`, `2.5`, `1e3`), text in double quotes (`"total"`, with `""`
//!   for a quote inside), `TRUE` and `FALSE`;
//! - cell references (`B3`, `$B$3`) and ranges (`B2:B9`), on the same sheet;
//! - `+ - * / ^`, `&` (joins text), `%` after a number, comparisons
//!   (`= <> < > <= >=`) and parentheses;
//! - the functions in [`FUNCTIONS`]. Arguments are separated by `,` or `;`.
//!
//! A formula that cannot be worked out gives an error value instead of a
//! number, shown as the spreadsheets the user knows show it: [`Error`].
//!
//! The evaluator does not know where cells live. It asks a [`Cells`] for the
//! value of a reference, which is how [`crate::sheet`] adds the memo and the
//! cycle check.

use std::fmt;

/// The functions a formula may call, in the order the README lists them.
pub const FUNCTIONS: [&str; 10] = [
    "SUM", "AVERAGE", "AVG", "MIN", "MAX", "COUNT", "COUNTA", "ROUND", "ABS", "IF",
];

/// The largest column and row a reference may name, the same as the
/// spreadsheets the user may import from (column XFD, row 1048576).
pub const MAX_COLS: usize = 16_384;
pub const MAX_ROWS: usize = 1_048_576;

/// An error value. Displayed the way other spreadsheets display it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// A division by zero, or an average of nothing.
    Div0,
    /// A reference outside the sheet.
    Ref,
    /// An unknown function or name.
    Name,
    /// A value of the wrong kind, such as text where a number is needed.
    Value,
    /// A number too large to hold.
    Num,
    /// The formula depends on itself.
    Cycle,
    /// The formula cannot be read.
    Syntax,
}

impl Error {
    pub fn code(self) -> &'static str {
        match self {
            Error::Div0 => "#DIV/0!",
            Error::Ref => "#REF!",
            Error::Name => "#NAME?",
            Error::Value => "#VALUE!",
            Error::Num => "#NUM!",
            Error::Cycle => "#CYCLE!",
            Error::Syntax => "#ERROR!",
        }
    }
}

/// What a cell holds once its formula is worked out.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Empty,
    Number(f64),
    Text(String),
    Bool(bool),
    Error(Error),
}

impl Value {
    pub fn is_error(&self) -> bool {
        matches!(self, Value::Error(_))
    }

    pub fn is_number(&self) -> bool {
        matches!(self, Value::Number(_))
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Value::Empty => Ok(()),
            Value::Number(n) => f.write_str(&format_number(*n)),
            Value::Text(s) => f.write_str(s),
            Value::Bool(true) => f.write_str("TRUE"),
            Value::Bool(false) => f.write_str("FALSE"),
            Value::Error(e) => f.write_str(e.code()),
        }
    }
}

/// A number as a cell shows it: whole numbers without a decimal point, others
/// with at most ten decimals and no trailing zeros, very large or very small
/// ones in exponent form.
pub fn format_number(n: f64) -> String {
    if n == 0.0 {
        return "0".to_owned();
    }
    let abs = n.abs();
    if !(1e-9..1e15).contains(&abs) {
        return format!("{n:e}");
    }
    if n.fract() == 0.0 {
        return format!("{n:.0}");
    }
    let s = format!("{n:.10}");
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// A cell's address, counted from zero: column 0 is `A`, row 0 is `1`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CellRef {
    pub col: usize,
    pub row: usize,
}

impl CellRef {
    pub fn new(col: usize, row: usize) -> Self {
        CellRef { col, row }
    }
}

impl fmt::Display for CellRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", column_name(self.col), self.row + 1)
    }
}

/// `0` is `A`, `25` is `Z`, `26` is `AA`.
pub fn column_name(mut col: usize) -> String {
    let mut out = Vec::new();
    loop {
        out.push(b'A' + (col % 26) as u8);
        if col < 26 {
            break;
        }
        col = col / 26 - 1;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

/// Read an address such as `B3` or `$AA$10`, case ignored.
pub fn parse_ref(text: &str) -> Option<CellRef> {
    let s = text.as_bytes();
    let mut i = 0;
    if s.get(i) == Some(&b'$') {
        i += 1;
    }
    let letters_start = i;
    while i < s.len() && s[i].is_ascii_alphabetic() {
        i += 1;
    }
    let letters = &text[letters_start..i];
    if letters.is_empty() || letters.len() > 3 {
        return None;
    }
    if s.get(i) == Some(&b'$') {
        i += 1;
    }
    let digits = &text[i..];
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let mut col = 0usize;
    for b in letters.bytes() {
        col = col * 26 + (b.to_ascii_uppercase() - b'A') as usize + 1;
    }
    let row: usize = digits.parse().ok()?;
    if row == 0 || row > MAX_ROWS || col > MAX_COLS {
        return None;
    }
    Some(CellRef::new(col - 1, row - 1))
}

/// Where the evaluator gets the value of a referenced cell.
pub trait Cells {
    fn value(&mut self, at: CellRef) -> Value;
    /// The used part of the sheet, so a range such as `A1:A1000000` visits only
    /// the cells that exist: (columns, rows).
    fn bounds(&self) -> (usize, usize);
}

// ---------------------------------------------------------------------------
// Parsing
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Number(f64),
    Text(String),
    Bool(bool),
    Ref(CellRef),
    Range(CellRef, CellRef),
    Neg(Box<Expr>),
    Percent(Box<Expr>),
    Binary(Op, Box<Expr>, Box<Expr>),
    Call(String, Vec<Expr>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Add,
    Sub,
    Mul,
    Div,
    Pow,
    Concat,
    Eq,
    Ne,
    Lt,
    Gt,
    Le,
    Ge,
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(f64),
    Text(String),
    Word(String),
    Op(Op),
    Percent,
    Open,
    Close,
    Sep,
    Colon,
}

fn tokenize(src: &str) -> Result<Vec<Token>, Error> {
    let chars: Vec<char> = src.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        match c {
            ' ' | '\t' | '\n' | '\r' => i += 1,
            '0'..='9' | '.' => {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                    i += 1;
                }
                if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
                    let mut j = i + 1;
                    if j < chars.len() && (chars[j] == '+' || chars[j] == '-') {
                        j += 1;
                    }
                    if j < chars.len() && chars[j].is_ascii_digit() {
                        i = j;
                        while i < chars.len() && chars[i].is_ascii_digit() {
                            i += 1;
                        }
                    }
                }
                let text: String = chars[start..i].iter().collect();
                out.push(Token::Number(text.parse().map_err(|_| Error::Syntax)?));
            }
            '"' => {
                i += 1;
                let mut text = String::new();
                loop {
                    match chars.get(i) {
                        None => return Err(Error::Syntax),
                        Some('"') if chars.get(i + 1) == Some(&'"') => {
                            text.push('"');
                            i += 2;
                        }
                        Some('"') => {
                            i += 1;
                            break;
                        }
                        Some(&ch) => {
                            text.push(ch);
                            i += 1;
                        }
                    }
                }
                out.push(Token::Text(text));
            }
            c if c.is_alphabetic() || c == '$' || c == '_' => {
                let start = i;
                while i < chars.len()
                    && (chars[i].is_alphanumeric() || chars[i] == '$' || chars[i] == '_')
                {
                    i += 1;
                }
                out.push(Token::Word(chars[start..i].iter().collect()));
            }
            '+' => {
                out.push(Token::Op(Op::Add));
                i += 1;
            }
            '-' => {
                out.push(Token::Op(Op::Sub));
                i += 1;
            }
            '*' => {
                out.push(Token::Op(Op::Mul));
                i += 1;
            }
            '/' => {
                out.push(Token::Op(Op::Div));
                i += 1;
            }
            '^' => {
                out.push(Token::Op(Op::Pow));
                i += 1;
            }
            '&' => {
                out.push(Token::Op(Op::Concat));
                i += 1;
            }
            '%' => {
                out.push(Token::Percent);
                i += 1;
            }
            '=' => {
                out.push(Token::Op(Op::Eq));
                i += 1;
            }
            '<' => match chars.get(i + 1) {
                Some('=') => {
                    out.push(Token::Op(Op::Le));
                    i += 2;
                }
                Some('>') => {
                    out.push(Token::Op(Op::Ne));
                    i += 2;
                }
                _ => {
                    out.push(Token::Op(Op::Lt));
                    i += 1;
                }
            },
            '>' => {
                if chars.get(i + 1) == Some(&'=') {
                    out.push(Token::Op(Op::Ge));
                    i += 2;
                } else {
                    out.push(Token::Op(Op::Gt));
                    i += 1;
                }
            }
            '(' => {
                out.push(Token::Open);
                i += 1;
            }
            ')' => {
                out.push(Token::Close);
                i += 1;
            }
            ',' | ';' => {
                out.push(Token::Sep);
                i += 1;
            }
            ':' => {
                out.push(Token::Colon);
                i += 1;
            }
            _ => return Err(Error::Syntax),
        }
    }
    Ok(out)
}

/// Parse a formula, with or without its leading `=`.
pub fn parse(src: &str) -> Result<Expr, Error> {
    let body = src.trim_start().strip_prefix('=').unwrap_or(src);
    let tokens = tokenize(body)?;
    let mut p = Parser { tokens, pos: 0 };
    let expr = p.comparison()?;
    if p.pos != p.tokens.len() {
        return Err(Error::Syntax);
    }
    Ok(expr)
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<Token> {
        let t = self.tokens.get(self.pos).cloned();
        self.pos += 1;
        t
    }

    fn binary(
        &mut self,
        ops: &[Op],
        mut operand: impl FnMut(&mut Self) -> Result<Expr, Error>,
    ) -> Result<Expr, Error> {
        let mut left = operand(self)?;
        while let Some(Token::Op(op)) = self.peek().cloned() {
            if !ops.contains(&op) {
                break;
            }
            self.pos += 1;
            let right = operand(self)?;
            left = Expr::Binary(op, Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn comparison(&mut self) -> Result<Expr, Error> {
        self.binary(
            &[Op::Eq, Op::Ne, Op::Lt, Op::Gt, Op::Le, Op::Ge],
            Self::concat,
        )
    }

    fn concat(&mut self) -> Result<Expr, Error> {
        self.binary(&[Op::Concat], Self::additive)
    }

    fn additive(&mut self) -> Result<Expr, Error> {
        self.binary(&[Op::Add, Op::Sub], Self::multiplicative)
    }

    fn multiplicative(&mut self) -> Result<Expr, Error> {
        self.binary(&[Op::Mul, Op::Div], Self::unary)
    }

    fn unary(&mut self) -> Result<Expr, Error> {
        match self.peek() {
            Some(Token::Op(Op::Sub)) => {
                self.pos += 1;
                Ok(Expr::Neg(Box::new(self.unary()?)))
            }
            Some(Token::Op(Op::Add)) => {
                self.pos += 1;
                self.unary()
            }
            _ => self.power(),
        }
    }

    /// `^` binds tighter than a sign in front of it, and from the right.
    fn power(&mut self) -> Result<Expr, Error> {
        let base = self.postfix()?;
        if let Some(Token::Op(Op::Pow)) = self.peek() {
            self.pos += 1;
            let exponent = self.unary()?;
            return Ok(Expr::Binary(Op::Pow, Box::new(base), Box::new(exponent)));
        }
        Ok(base)
    }

    fn postfix(&mut self) -> Result<Expr, Error> {
        let mut e = self.primary()?;
        while let Some(Token::Percent) = self.peek() {
            self.pos += 1;
            e = Expr::Percent(Box::new(e));
        }
        Ok(e)
    }

    fn primary(&mut self) -> Result<Expr, Error> {
        match self.next() {
            Some(Token::Number(n)) => Ok(Expr::Number(n)),
            Some(Token::Text(s)) => Ok(Expr::Text(s)),
            Some(Token::Open) => {
                let e = self.comparison()?;
                match self.next() {
                    Some(Token::Close) => Ok(e),
                    _ => Err(Error::Syntax),
                }
            }
            Some(Token::Word(w)) => {
                if let Some(Token::Open) = self.peek() {
                    self.pos += 1;
                    return self.call(w.to_ascii_uppercase());
                }
                if let Some(start) = parse_ref(&w) {
                    if let Some(Token::Colon) = self.peek() {
                        self.pos += 1;
                        let Some(Token::Word(end)) = self.next() else {
                            return Err(Error::Syntax);
                        };
                        let end = parse_ref(&end).ok_or(Error::Syntax)?;
                        return Ok(Expr::Range(start, end));
                    }
                    return Ok(Expr::Ref(start));
                }
                match w.to_ascii_uppercase().as_str() {
                    "TRUE" => Ok(Expr::Bool(true)),
                    "FALSE" => Ok(Expr::Bool(false)),
                    _ => Ok(Expr::Call(format!("?{w}"), Vec::new())),
                }
            }
            _ => Err(Error::Syntax),
        }
    }

    fn call(&mut self, name: String) -> Result<Expr, Error> {
        let mut args = Vec::new();
        if let Some(Token::Close) = self.peek() {
            self.pos += 1;
            return Ok(Expr::Call(name, args));
        }
        loop {
            args.push(self.comparison()?);
            match self.next() {
                Some(Token::Sep) => continue,
                Some(Token::Close) => break,
                _ => return Err(Error::Syntax),
            }
        }
        Ok(Expr::Call(name, args))
    }
}

// ---------------------------------------------------------------------------
// Evaluation
// ---------------------------------------------------------------------------

/// What a cell's text means when it is not a formula: empty, a number (a
/// decimal comma is read too, as typed in Belgium), `TRUE` or `FALSE`, or text.
pub fn literal(raw: &str) -> Value {
    let t = raw.trim();
    if t.is_empty() {
        return Value::Empty;
    }
    if let Some(n) = parse_number(t) {
        return Value::Number(n);
    }
    match t.to_ascii_uppercase().as_str() {
        "TRUE" => Value::Bool(true),
        "FALSE" => Value::Bool(false),
        _ => Value::Text(raw.to_owned()),
    }
}

fn parse_number(t: &str) -> Option<f64> {
    let looks_numeric = t
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '.' | ',' | '-' | '+' | 'e' | 'E'))
        && t.chars().any(|c| c.is_ascii_digit());
    if !looks_numeric {
        return None;
    }
    if let Ok(n) = t.parse::<f64>() {
        return n.is_finite().then_some(n);
    }
    // One comma and no point: a decimal comma.
    if t.matches(',').count() == 1 && !t.contains('.') {
        return t
            .replace(',', ".")
            .parse()
            .ok()
            .filter(|n: &f64| n.is_finite());
    }
    None
}

fn to_number(v: &Value) -> Result<f64, Error> {
    match v {
        Value::Empty => Ok(0.0),
        Value::Number(n) => Ok(*n),
        Value::Bool(b) => Ok(if *b { 1.0 } else { 0.0 }),
        Value::Text(s) => parse_number(s.trim()).ok_or(Error::Value),
        Value::Error(e) => Err(*e),
    }
}

fn to_text(v: &Value) -> Result<String, Error> {
    match v {
        Value::Error(e) => Err(*e),
        other => Ok(other.to_string()),
    }
}

fn to_bool(v: &Value) -> Result<bool, Error> {
    match v {
        Value::Bool(b) => Ok(*b),
        Value::Text(s) => match s.trim().to_ascii_uppercase().as_str() {
            "TRUE" => Ok(true),
            "FALSE" => Ok(false),
            _ => Err(Error::Value),
        },
        other => to_number(other).map(|n| n != 0.0),
    }
}

fn number(n: f64) -> Value {
    if n.is_finite() {
        Value::Number(n)
    } else {
        Value::Error(Error::Num)
    }
}

/// Work out a parsed formula.
pub fn eval(expr: &Expr, cells: &mut dyn Cells) -> Value {
    match expr {
        Expr::Number(n) => Value::Number(*n),
        Expr::Text(s) => Value::Text(s.clone()),
        Expr::Bool(b) => Value::Bool(*b),
        Expr::Ref(at) => match cells.value(*at) {
            // A reference to an empty cell is 0 where a number is wanted, and
            // shows as 0 too, as other spreadsheets do.
            Value::Empty => Value::Number(0.0),
            v => v,
        },
        // A range is only meaningful inside a function such as SUM.
        Expr::Range(..) => Value::Error(Error::Value),
        Expr::Neg(e) => match to_number(&eval(e, cells)) {
            Ok(n) => number(-n),
            Err(err) => Value::Error(err),
        },
        Expr::Percent(e) => match to_number(&eval(e, cells)) {
            Ok(n) => number(n / 100.0),
            Err(err) => Value::Error(err),
        },
        Expr::Binary(op, a, b) => {
            let a = eval(a, cells);
            let b = eval(b, cells);
            binary(*op, &a, &b)
        }
        Expr::Call(name, args) => call(name, args, cells),
    }
}

fn binary(op: Op, a: &Value, b: &Value) -> Value {
    let arith = |f: fn(f64, f64) -> Result<f64, Error>| match (to_number(a), to_number(b)) {
        (Ok(x), Ok(y)) => match f(x, y) {
            Ok(n) => number(n),
            Err(e) => Value::Error(e),
        },
        (Err(e), _) | (_, Err(e)) => Value::Error(e),
    };
    match op {
        Op::Add => arith(|x, y| Ok(x + y)),
        Op::Sub => arith(|x, y| Ok(x - y)),
        Op::Mul => arith(|x, y| Ok(x * y)),
        Op::Div => arith(|x, y| {
            if y == 0.0 {
                Err(Error::Div0)
            } else {
                Ok(x / y)
            }
        }),
        Op::Pow => arith(|x, y| Ok(x.powf(y))),
        Op::Concat => match (to_text(a), to_text(b)) {
            (Ok(x), Ok(y)) => Value::Text(x + &y),
            (Err(e), _) | (_, Err(e)) => Value::Error(e),
        },
        Op::Eq | Op::Ne | Op::Lt | Op::Gt | Op::Le | Op::Ge => {
            if let Value::Error(e) = a {
                return Value::Error(*e);
            }
            if let Value::Error(e) = b {
                return Value::Error(*e);
            }
            let ord = compare(a, b);
            Value::Bool(match op {
                Op::Eq => ord.is_eq(),
                Op::Ne => ord.is_ne(),
                Op::Lt => ord.is_lt(),
                Op::Gt => ord.is_gt(),
                Op::Le => ord.is_le(),
                _ => ord.is_ge(),
            })
        }
    }
}

/// Numbers by value, text by letters with case ignored. A number against text
/// compares as text, so `"10" = 10` holds.
fn compare(a: &Value, b: &Value) -> std::cmp::Ordering {
    let numeric = |v: &Value| match v {
        Value::Empty => Some(0.0),
        Value::Number(n) => Some(*n),
        Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        _ => None,
    };
    if let (Some(x), Some(y)) = (numeric(a), numeric(b)) {
        return x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal);
    }
    let text = |v: &Value| v.to_string().to_lowercase();
    text(a).cmp(&text(b))
}

/// The values a function's arguments stand for: every cell of a range, or the
/// one value of anything else. `from_range` tells which, because SUM skips the
/// text in a range but refuses text typed as an argument.
fn arg_values(args: &[Expr], cells: &mut dyn Cells) -> Vec<(Value, bool)> {
    let mut out = Vec::new();
    for arg in args {
        match arg {
            Expr::Range(a, b) => {
                let (cols, rows) = cells.bounds();
                let c1 = a.col.min(b.col);
                let c2 = a.col.max(b.col).min(cols.saturating_sub(1));
                let r1 = a.row.min(b.row);
                let r2 = a.row.max(b.row).min(rows.saturating_sub(1));
                if cols == 0 || rows == 0 || c1 > c2 || r1 > r2 {
                    continue;
                }
                for col in c1..=c2 {
                    for row in r1..=r2 {
                        out.push((cells.value(CellRef::new(col, row)), true));
                    }
                }
            }
            // A single reference behaves like a range of one cell.
            Expr::Ref(at) => out.push((cells.value(*at), true)),
            other => out.push((eval(other, cells), false)),
        }
    }
    out
}

/// The numbers among the arguments, for SUM, AVERAGE, MIN, MAX and COUNT.
fn numbers(args: &[Expr], cells: &mut dyn Cells) -> Result<Vec<f64>, Error> {
    let mut out = Vec::new();
    for (v, from_range) in arg_values(args, cells) {
        match v {
            Value::Error(e) => return Err(e),
            Value::Number(n) => out.push(n),
            _ if from_range => {}
            other => out.push(to_number(&other)?),
        }
    }
    Ok(out)
}

fn call(name: &str, args: &[Expr], cells: &mut dyn Cells) -> Value {
    let result =
        match name {
            "SUM" => numbers(args, cells).map(|n| number(n.iter().sum())),
            "AVERAGE" | "AVG" => numbers(args, cells).map(|n| {
                if n.is_empty() {
                    Value::Error(Error::Div0)
                } else {
                    number(n.iter().sum::<f64>() / n.len() as f64)
                }
            }),
            "MIN" => numbers(args, cells)
                .map(|n| number(n.iter().copied().reduce(f64::min).unwrap_or(0.0))),
            "MAX" => numbers(args, cells)
                .map(|n| number(n.iter().copied().reduce(f64::max).unwrap_or(0.0))),
            "COUNT" => Ok(Value::Number(
                arg_values(args, cells)
                    .iter()
                    .filter(|(v, from_range)| {
                        v.is_number() || (!from_range && to_number(v).is_ok() && !v.is_error())
                    })
                    .count() as f64,
            )),
            "COUNTA" => Ok(Value::Number(
                arg_values(args, cells)
                    .iter()
                    .filter(|(v, _)| *v != Value::Empty)
                    .count() as f64,
            )),
            "ABS" => match args {
                [x] => to_number(&eval(x, cells)).map(|n| number(n.abs())),
                _ => Err(Error::Value),
            },
            "ROUND" => match args {
                [x] => to_number(&eval(x, cells)).map(|n| number(round(n, 0))),
                [x, d] => match (to_number(&eval(x, cells)), to_number(&eval(d, cells))) {
                    (Ok(n), Ok(d)) => Ok(number(round(n, d.trunc() as i32))),
                    (Err(e), _) | (_, Err(e)) => Err(e),
                },
                _ => Err(Error::Value),
            },
            "IF" => match args {
                [c, rest @ ..] if rest.len() <= 2 => match to_bool(&eval(c, cells)) {
                    Ok(true) => Ok(rest.first().map_or(Value::Bool(true), |e| eval(e, cells))),
                    Ok(false) => Ok(rest.get(1).map_or(Value::Bool(false), |e| eval(e, cells))),
                    Err(e) => Err(e),
                },
                _ => Err(Error::Value),
            },
            _ => Err(Error::Name),
        };
    match result {
        Ok(Value::Empty) => Value::Number(0.0),
        Ok(v) => v,
        Err(e) => Value::Error(e),
    }
}

/// Round half away from zero, to `digits` decimals (negative rounds to tens,
/// hundreds and so on).
fn round(n: f64, digits: i32) -> f64 {
    let factor = 10f64.powi(digits);
    let scaled = n * factor;
    // A tiny nudge so 2.675 (stored as 2.67499...) rounds the way it reads.
    let nudged = scaled + scaled.signum() * 1e-9 * scaled.abs().max(1.0);
    nudged.round() / factor
}

/// The cells a formula reads, for the tests and for anyone who wants to know.
pub fn references(expr: &Expr, out: &mut Vec<CellRef>) {
    match expr {
        Expr::Ref(r) => out.push(*r),
        Expr::Range(a, b) => {
            out.push(*a);
            out.push(*b);
        }
        Expr::Neg(e) | Expr::Percent(e) => references(e, out),
        Expr::Binary(_, a, b) => {
            references(a, out);
            references(b, out);
        }
        Expr::Call(_, args) => args.iter().for_each(|a| references(a, out)),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    /// A sheet as a map of address to text, evaluated without memo: enough
    /// for formulas that do not refer to other formulas.
    struct Map(HashMap<CellRef, Value>);

    impl Cells for Map {
        fn value(&mut self, at: CellRef) -> Value {
            self.0.get(&at).cloned().unwrap_or(Value::Empty)
        }
        fn bounds(&self) -> (usize, usize) {
            let cols = self.0.keys().map(|r| r.col + 1).max().unwrap_or(0);
            let rows = self.0.keys().map(|r| r.row + 1).max().unwrap_or(0);
            (cols, rows)
        }
    }

    fn sheet(cells: &[(&str, &str)]) -> Map {
        Map(cells
            .iter()
            .map(|(a, v)| (parse_ref(a).unwrap(), literal(v)))
            .collect())
    }

    fn run(src: &str, cells: &mut Map) -> String {
        match parse(src) {
            Ok(e) => eval(&e, cells).to_string(),
            Err(e) => e.code().to_owned(),
        }
    }

    fn calc(src: &str) -> String {
        run(src, &mut sheet(&[]))
    }

    #[test]
    fn column_names_run_from_a_to_z_then_aa() {
        assert_eq!(column_name(0), "A");
        assert_eq!(column_name(25), "Z");
        assert_eq!(column_name(26), "AA");
        assert_eq!(column_name(27), "AB");
        assert_eq!(column_name(701), "ZZ");
        assert_eq!(column_name(702), "AAA");
    }

    #[test]
    fn an_address_reads_back_to_the_same_cell() {
        for col in [0, 1, 25, 26, 701, 702, 16_383] {
            let r = CellRef::new(col, 41);
            assert_eq!(parse_ref(&r.to_string()), Some(r));
        }
        assert_eq!(parse_ref("$b$3"), Some(CellRef::new(1, 2)));
        assert_eq!(parse_ref("A0"), None);
        assert_eq!(parse_ref("A"), None);
        assert_eq!(parse_ref("12"), None);
        assert_eq!(parse_ref("ABCD1"), None);
    }

    #[test]
    fn arithmetic_follows_the_usual_order() {
        assert_eq!(calc("=1+2*3"), "7");
        assert_eq!(calc("=(1+2)*3"), "9");
        assert_eq!(calc("=2^3^2"), "512");
        assert_eq!(calc("=-2^2"), "-4");
        assert_eq!(calc("=10/4"), "2.5");
        assert_eq!(calc("=50%"), "0.5");
        assert_eq!(calc("=1e3+1"), "1001");
    }

    #[test]
    fn text_joins_and_compares() {
        assert_eq!(calc("=\"a\"&\"b\"&1"), "ab1");
        assert_eq!(calc("=\"say \"\"hi\"\"\""), "say \"hi\"");
        assert_eq!(calc("=\"Abc\"=\"abc\""), "TRUE");
        assert_eq!(calc("=2<10"), "TRUE");
        assert_eq!(calc("=1<>1"), "FALSE");
    }

    #[test]
    fn errors_are_the_codes_other_spreadsheets_show() {
        assert_eq!(calc("=1/0"), "#DIV/0!");
        assert_eq!(calc("=NOPE(1)"), "#NAME?");
        assert_eq!(calc("=nope"), "#NAME?");
        assert_eq!(calc("=1+\"x\""), "#VALUE!");
        assert_eq!(calc("=(1+2"), "#ERROR!");
        assert_eq!(calc("=1+"), "#ERROR!");
        assert_eq!(calc("=10^400"), "#NUM!");
        assert_eq!(calc("=A1:A2"), "#VALUE!");
    }

    #[test]
    fn an_error_spreads_to_whatever_uses_it() {
        assert_eq!(calc("=1+1/0"), "#DIV/0!");
        assert_eq!(calc("=SUM(1,1/0)"), "#DIV/0!");
        let mut s = sheet(&[("A1", "1")]);
        s.0.insert(CellRef::new(0, 1), Value::Error(Error::Ref));
        assert_eq!(run("=SUM(A1:A2)", &mut s), "#REF!");
    }

    #[test]
    fn sum_average_min_max_over_a_range_skip_text_and_empty_cells() {
        let mut s = sheet(&[("B1", "Amount"), ("B2", "900"), ("B3", "100"), ("B5", "2")]);
        assert_eq!(run("=SUM(B1:B5)", &mut s), "1002");
        assert_eq!(run("=AVERAGE(B1:B5)", &mut s), "334");
        assert_eq!(run("=AVG(B2:B3)", &mut s), "500");
        assert_eq!(run("=MIN(B1:B5)", &mut s), "2");
        assert_eq!(run("=MAX(B1:B5)", &mut s), "900");
        assert_eq!(run("=COUNT(B1:B5)", &mut s), "3");
        assert_eq!(run("=COUNTA(B1:B5)", &mut s), "4");
        assert_eq!(run("=sum(b2;b3)", &mut s), "1000");
    }

    #[test]
    fn a_range_may_be_written_backwards_and_past_the_used_cells() {
        let mut s = sheet(&[("A1", "1"), ("A2", "2"), ("B1", "3")]);
        assert_eq!(run("=SUM(B2:A1)", &mut s), "6");
        assert_eq!(run("=SUM(A1:Z1000000)", &mut s), "6");
        assert_eq!(run("=SUM(C5:D9)", &mut s), "0");
    }

    #[test]
    fn an_average_of_nothing_is_a_division_by_zero() {
        let mut s = sheet(&[("A1", "x")]);
        assert_eq!(run("=AVERAGE(A1:A3)", &mut s), "#DIV/0!");
    }

    #[test]
    fn a_reference_to_an_empty_cell_is_zero() {
        let mut s = sheet(&[]);
        assert_eq!(run("=A1", &mut s), "0");
        assert_eq!(run("=A1+5", &mut s), "5");
    }

    #[test]
    fn round_abs_and_if() {
        assert_eq!(calc("=ROUND(2.675,2)"), "2.68");
        assert_eq!(calc("=ROUND(-2.5)"), "-3");
        assert_eq!(calc("=ROUND(1234,-2)"), "1200");
        assert_eq!(calc("=ABS(-3)"), "3");
        assert_eq!(calc("=IF(1>2,\"yes\",\"no\")"), "no");
        assert_eq!(calc("=IF(TRUE,1)"), "1");
        assert_eq!(calc("=IF(FALSE,1)"), "FALSE");
        // Only the branch taken is worked out.
        assert_eq!(calc("=IF(TRUE,1,1/0)"), "1");
        assert_eq!(calc("=ABS(1,2)"), "#VALUE!");
    }

    #[test]
    fn a_plain_value_is_a_number_text_or_a_truth_value() {
        assert_eq!(literal(""), Value::Empty);
        assert_eq!(literal("  "), Value::Empty);
        assert_eq!(literal("42"), Value::Number(42.0));
        assert_eq!(literal("-1.5"), Value::Number(-1.5));
        assert_eq!(literal("1,5"), Value::Number(1.5));
        assert_eq!(literal("true"), Value::Bool(true));
        assert_eq!(literal("1,000,000"), Value::Text("1,000,000".into()));
        assert_eq!(literal("Rent"), Value::Text("Rent".into()));
        assert_eq!(literal("inf"), Value::Text("inf".into()));
    }

    #[test]
    fn numbers_show_without_needless_decimals() {
        assert_eq!(format_number(3.0), "3");
        assert_eq!(format_number(0.1 + 0.2), "0.3");
        assert_eq!(format_number(-2.5), "-2.5");
        assert_eq!(format_number(1e20), "1e20");
        assert_eq!(format_number(0.0), "0");
    }

    #[test]
    fn references_lists_every_cell_a_formula_reads() {
        let e = parse("=SUM(A1:B2)+C3*2").unwrap();
        let mut refs = Vec::new();
        references(&e, &mut refs);
        assert_eq!(
            refs,
            vec![CellRef::new(0, 0), CellRef::new(1, 1), CellRef::new(2, 2)]
        );
    }

    #[test]
    fn every_listed_function_is_known() {
        for f in FUNCTIONS {
            assert_ne!(calc(&format!("={f}(1)")), "#NAME?", "{f}");
        }
    }
}
