//! What a spreadsheet's formulas come to, so a file shows its totals
//! wherever it is opened and whoever wrote it can check them. A function it
//! doesn't know is left for the spreadsheet to work out.

use std::cell::RefCell;
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Num(f64),
    Text(String),
    Bool(bool),
    /// `#DIV/0!`, `#REF!` …
    Err(&'static str),
    Empty,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    Is(Value),
    Formula(String),
}

/// Sheets by name, cells by (row, column) from 0.
#[derive(Default)]
pub struct Book {
    pub sheets: Vec<(String, HashMap<(usize, usize), Cell>)>,
    done: RefCell<HashMap<(usize, usize, usize), Option<Value>>>,
    depth: RefCell<usize>,
}

/// `B7`, `$B$7` → (row, column)
pub fn cell_ref(s: &str) -> Option<(usize, usize)> {
    let s = s.replace('$', "");
    let n = s.chars().take_while(|c| c.is_ascii_alphabetic()).count();
    if !(1..=3).contains(&n) || s.len() == n || !s[n..].chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let col = s[..n].bytes().fold(0usize, |a, b| a * 26 + (b.to_ascii_uppercase() - b'A') as usize + 1);
    let row: usize = s[n..].parse().ok()?;
    (row > 0 && row <= 1_048_576 && col <= 16_384).then(|| (row - 1, col - 1))
}

pub fn col_name(mut c: usize) -> String {
    let mut s = String::new();
    loop {
        s.insert(0, (b'A' + (c % 26) as u8) as char);
        if c < 26 {
            return s;
        }
        c = c / 26 - 1;
    }
}

pub fn name_of(row: usize, col: usize) -> String {
    format!("{}{}", col_name(col), row + 1)
}

/// A formula by where its cells are from this one (`=B2*C2` in D2 is the same
/// as `=B3*C3` in D3): what a spreadsheet's "fill down" keeps the same.
fn from_here(f: &str, row: usize, col: usize) -> String {
    let mut out = String::new();
    let mut rest = f;
    while let Some(c) = rest.chars().next() {
        if c == '"' || c == '\'' {
            // a text, or a sheet's name
            let n = rest[1..].find(c).map_or(rest.len(), |n| n + 2);
            out.push_str(&rest[..n]);
            rest = &rest[n..];
            continue;
        }
        let n = rest.find(|c: char| !(c.is_alphanumeric() || matches!(c, '$' | '_' | '.'))).unwrap_or(rest.len());
        if n == 0 {
            out.push(c);
            rest = &rest[c.len_utf8()..];
            continue;
        }
        let word = &rest[..n];
        rest = &rest[n..];
        // (`LOG10(` is a function, `Q1!` a sheet)
        match cell_ref(word).filter(|_| !rest.starts_with(['(', '!'])) {
            Some((r, k)) => {
                let part = |fixed: bool, at: usize, own: usize| if fixed { format!("${at}") } else { format!("{:+}", at as i64 - own as i64) };
                out.push_str(&format!("[{},{}]", part(word.starts_with('$'), k, col), part(word[1..].contains('$'), r, row)));
            }
            None => out.push_str(word),
        }
    }
    out
}

/// The formula as it is `down` and `across` from where it stands: what a
/// spreadsheet's "fill" writes there.
pub fn moved(f: &str, down: i64, across: i64) -> String {
    let (mut out, mut rest) = (String::new(), f);
    while let Some(c) = rest.chars().next() {
        let n = if c == '"' || c == '\'' {
            rest[1..].find(c).map_or(rest.len(), |n| n + 2)
        } else {
            rest.find(|c: char| !(c.is_alphanumeric() || matches!(c, '$' | '_' | '.'))).unwrap_or(rest.len())
        };
        let (word, then) = rest.split_at(if n == 0 { c.len_utf8() } else { n });
        rest = then;
        if n == 0 || c == '"' || c == '\'' || then.starts_with(['(', '!']) {
            out.push_str(word);
            continue;
        }
        let k = word.trim_start_matches('$').chars().take_while(|c| c.is_ascii_alphabetic()).count() + word.starts_with('$') as usize;
        let (col, row) = if word.trim_start_matches('$').starts_with(|c: char| c.is_ascii_digit()) { ("", word) } else { word.split_at(k.min(word.len())) };
        // `B7`, or half of `B:B` or `7:7`
        let line = then.starts_with(':') || out.ends_with(':');
        let is = cell_ref(word).is_some() || line && (row.is_empty() && cell_ref(&format!("{col}1")).is_some() || col.is_empty() && cell_ref(&format!("A{row}")).is_some());
        if !is {
            out.push_str(word);
            continue;
        }
        if col.starts_with('$') || col.is_empty() {
            out.push_str(col);
        } else {
            let at = cell_ref(&format!("{col}1")).map_or(0, |c| c.1) as i64 + across;
            out.push_str(&usize::try_from(at).map(col_name).unwrap_or("#REF!".into()));
        }
        match row.parse::<i64>() {
            Ok(r) if r + down > 0 => out.push_str(&(r + down).to_string()),
            Ok(_) => out.push_str("#REF!"),
            Err(_) => out.push_str(row),
        }
    }
    out
}

/// Formulas as a sheet is read out: one that only repeats the cell above or
/// the one to the left says that, instead of the same thing forty times.
#[derive(Default)]
pub struct Told {
    last: HashMap<(usize, usize), String>,
    pub repeats: bool,
}

pub const REPEATS: &str = "([=↑]: the formula of the cell above, one down; [=←]: the one to the left, one across)";

impl Told {
    /// `[=SUM(B2:B9)]`, `[=↑]` or `[=←]`. (`f` with or without its `=`.)
    pub fn say(&mut self, f: &str, row: usize, col: usize) -> String {
        let f = f.trim_start_matches('=');
        let here = from_here(f, row, col);
        let same = |r: Option<usize>, c: Option<usize>| r.zip(c).is_some_and(|at| self.last.get(&at) == Some(&here));
        let t = if f.chars().count() < 8 { format!("[={f}]") }
            else if same(row.checked_sub(1), Some(col)) { "[=↑]".into() }
            else if same(Some(row), col.checked_sub(1)) { "[=←]".into() }
            else { format!("[={f}]") };
        self.repeats |= t.len() < f.len() && t.ends_with("↑]") || t.ends_with("←]");
        self.last.insert((row, col), here);
        t
    }
}

pub(crate) enum Arg {
    One(Value),
    /// A range: its values, and how many in a row.
    Many(Vec<Value>, usize),
}

impl Arg {
    pub(crate) fn all(&self) -> Vec<Value> {
        match self { Arg::One(v) => vec![v.clone()], Arg::Many(v, _) => v.clone() }
    }
    fn one(self) -> Value {
        match self { Arg::One(v) => v, Arg::Many(v, _) => v.into_iter().next().unwrap_or(Value::Empty) }
    }
}

/// The sum can't be worked out here.
struct Unknown;
type R<T> = Result<T, Unknown>;

struct P<'a> {
    b: &'a Book,
    sheet: usize,
    s: Vec<char>,
    i: usize,
}

impl Book {
    pub fn sheet(&self, name: &str) -> Option<usize> {
        self.sheets.iter().position(|s| s.0.to_lowercase() == name.to_lowercase())
    }

    /// What a cell shows; None when only a spreadsheet can say.
    pub fn value(&self, sheet: usize, row: usize, col: usize) -> Option<Value> {
        let Some(c) = self.sheets.get(sheet).and_then(|s| s.1.get(&(row, col))) else { return Some(Value::Empty) };
        let f = match c { Cell::Is(v) => return Some(v.clone()), Cell::Formula(f) => f };
        if let Some(v) = self.done.borrow().get(&(sheet, row, col)) {
            return v.clone();
        }
        if *self.depth.borrow() > 200 {
            return None;
        }
        // (one that leads back to itself finds this)
        self.done.borrow_mut().insert((sheet, row, col), Some(Value::Err("#REF!")));
        *self.depth.borrow_mut() += 1;
        let v = self.eval(sheet, f);
        *self.depth.borrow_mut() -= 1;
        self.done.borrow_mut().insert((sheet, row, col), v.clone());
        v
    }

    fn eval(&self, sheet: usize, f: &str) -> Option<Value> {
        let mut p = P { b: self, sheet, s: f.trim().trim_start_matches('=').chars().collect(), i: 0 };
        let v = p.compare().ok()?.one();
        p.space();
        (p.i == p.s.len()).then_some(if v == Value::Empty { Value::Num(0.0) } else { v })
    }
}

pub(crate) fn num(v: &Value) -> Result<f64, Value> {
    match v {
        Value::Num(n) => Ok(*n),
        Value::Bool(b) => Ok(*b as u8 as f64),
        Value::Empty => Ok(0.0),
        Value::Text(t) => t.trim().parse().map_err(|_| Value::Err("#VALUE!")),
        Value::Err(_) => Err(v.clone()),
    }
}

pub fn text(v: &Value) -> String {
    match v {
        Value::Num(n) => crate::num::show(*n),
        Value::Text(t) => t.clone(),
        Value::Bool(b) => if *b { "TRUE" } else { "FALSE" }.into(),
        Value::Err(e) => e.to_string(),
        Value::Empty => String::new(),
    }
}

fn two(a: Value, b: Value, f: impl Fn(f64, f64) -> Value) -> Value {
    match (num(&a), num(&b)) {
        (Ok(a), Ok(b)) => f(a, b),
        (Err(e), _) | (_, Err(e)) => e,
    }
}

pub(crate) fn order(a: &Value, b: &Value) -> std::cmp::Ordering {
    match (a, b) {
        (Value::Text(x), Value::Text(y)) => x.to_lowercase().cmp(&y.to_lowercase()),
        (Value::Text(x), Value::Empty) => x.as_str().cmp(""),
        (Value::Empty, Value::Text(y)) => "".cmp(y.as_str()),
        (Value::Text(_), _) => std::cmp::Ordering::Greater,
        (_, Value::Text(_)) => std::cmp::Ordering::Less,
        _ => num(a).unwrap_or(0.0).total_cmp(&num(b).unwrap_or(0.0)),
    }
}

/// `">5"`, `"food"`, `"f*"`: does a cell meet it?
pub(crate) fn meets(v: &Value, want: &Value) -> bool {
    let w = text(want);
    for op in [">=", "<=", "<>", ">", "<", "="] {
        if let Some(r) = w.strip_prefix(op) {
            let r = r.trim().parse().map(Value::Num).unwrap_or(Value::Text(r.trim().into()));
            if matches!(v, Value::Empty) && op != "<>" && op != "=" {
                return false;
            }
            let o = order(v, &r);
            return match op { ">=" => o.is_ge(), "<=" => o.is_le(), "<>" => o.is_ne(), ">" => o.is_gt(), "<" => o.is_lt(), _ => o.is_eq() };
        }
    }
    if let Some(r) = w.strip_suffix('*').filter(|r| !r.contains(['*', '?'])) {
        return matches!(v, Value::Text(t) if t.to_lowercase().starts_with(&r.to_lowercase()));
    }
    match w.trim().parse::<f64>() {
        Ok(n) => num(v) == Ok(n) && !matches!(v, Value::Empty),
        Err(_) => order(v, &Value::Text(w)).is_eq(),
    }
}

pub(crate) fn round(v: f64, d: f64, how: char) -> f64 {
    let p = 10f64.powi(d as i32);
    let x = v * p;
    // (2.675 is kept as 2.67499999…: rounded as it is written)
    let near = (x * 1e6).round() / 1e6;
    (match how { 'u' => near.abs().ceil() * x.signum(), 'd' => near.abs().floor() * x.signum(), _ => near.abs().round() * x.signum() }) / p
}

impl P<'_> {
    fn space(&mut self) {
        while self.s.get(self.i).is_some_and(|c| c.is_whitespace()) {
            self.i += 1;
        }
    }
    fn eat(&mut self, t: &str) -> bool {
        self.space();
        let n = t.chars().count();
        if self.s.len() >= self.i + n && t.chars().enumerate().all(|(k, c)| self.s[self.i + k] == c) {
            self.i += n;
            return true;
        }
        false
    }

    fn compare(&mut self) -> R<Arg> {
        let mut a = self.concat()?;
        loop {
            let Some(op) = ["<=", ">=", "<>", "=", "<", ">"].iter().find(|o| self.eat(o)) else { return Ok(a) };
            let (x, y) = (a.one(), self.concat()?.one());
            if let Some(e) = [&x, &y].into_iter().find(|v| matches!(v, Value::Err(_))) {
                a = Arg::One(e.clone());
                continue;
            }
            let o = order(&x, &y);
            a = Arg::One(Value::Bool(match *op { "<=" => o.is_le(), ">=" => o.is_ge(), "<>" => o.is_ne(), "=" => o.is_eq(), "<" => o.is_lt(), _ => o.is_gt() }));
        }
    }
    fn concat(&mut self) -> R<Arg> {
        let mut a = self.sum()?;
        while self.eat("&") {
            let b = self.sum()?.one();
            a = Arg::One(Value::Text(text(&a.one()) + &text(&b)));
        }
        Ok(a)
    }
    fn sum(&mut self) -> R<Arg> {
        let mut a = self.product()?;
        loop {
            a = if self.eat("+") { Arg::One(two(a.one(), self.product()?.one(), |x, y| Value::Num(x + y))) }
                else if self.eat("-") { Arg::One(two(a.one(), self.product()?.one(), |x, y| Value::Num(x - y))) }
                else { return Ok(a) };
        }
    }
    fn product(&mut self) -> R<Arg> {
        let mut a = self.power()?;
        loop {
            a = if self.eat("*") { Arg::One(two(a.one(), self.power()?.one(), |x, y| Value::Num(x * y))) }
                else if self.eat("/") { Arg::One(two(a.one(), self.power()?.one(), |x, y| if y == 0.0 { Value::Err("#DIV/0!") } else { Value::Num(x / y) })) }
                else { return Ok(a) };
        }
    }
    fn power(&mut self) -> R<Arg> {
        let mut a = self.unary()?;
        while self.eat("^") {
            a = Arg::One(two(a.one(), self.unary()?.one(), |x, y| Value::Num(x.powf(y))));
        }
        Ok(a)
    }
    fn unary(&mut self) -> R<Arg> {
        if self.eat("-") {
            return Ok(Arg::One(two(Value::Num(0.0), self.unary()?.one(), |x, y| Value::Num(x - y))));
        }
        if self.eat("+") {
            return self.unary();
        }
        let mut a = self.atom()?;
        while self.eat("%") {
            a = Arg::One(two(a.one(), Value::Num(100.0), |x, y| Value::Num(x / y)));
        }
        Ok(a)
    }
    fn atom(&mut self) -> R<Arg> {
        self.space();
        let c = *self.s.get(self.i).ok_or(Unknown)?;
        if c == '(' {
            self.i += 1;
            let v = self.compare()?;
            return if self.eat(")") { Ok(v) } else { Err(Unknown) };
        }
        if c == '"' {
            let mut t = String::new();
            self.i += 1;
            loop {
                match (self.s.get(self.i), self.s.get(self.i + 1)) {
                    (Some('"'), Some('"')) => {
                        t.push('"');
                        self.i += 2;
                    }
                    (Some('"'), _) => {
                        self.i += 1;
                        return Ok(Arg::One(Value::Text(t)));
                    }
                    (Some(c), _) => {
                        t.push(*c);
                        self.i += 1;
                    }
                    (None, _) => return Err(Unknown),
                }
            }
        }
        if c.is_ascii_digit() || c == '.' {
            let from = self.i;
            while self.s.get(self.i).is_some_and(|c| c.is_ascii_digit() || *c == '.') {
                self.i += 1;
            }
            let t: String = self.s[from..self.i].iter().collect();
            return t.parse().map(|n| Arg::One(Value::Num(n))).map_err(|_| Unknown);
        }
        let mut sheet = self.sheet;
        if c == '\'' {
            let end = (self.i + 1..self.s.len()).find(|k| self.s[*k] == '\'').ok_or(Unknown)?;
            let name: String = self.s[self.i + 1..end].iter().collect();
            self.i = end + 1;
            if !self.eat("!") {
                return Err(Unknown);
            }
            sheet = self.b.sheet(&name).unwrap_or(usize::MAX);
        }
        let word = |p: &mut Self| {
            let from = p.i;
            while p.s.get(p.i).is_some_and(|c| c.is_alphanumeric() || matches!(c, '$' | '_' | '.')) {
                p.i += 1;
            }
            p.s[from..p.i].iter().collect::<String>()
        };
        let mut w = word(self);
        if w.is_empty() {
            return Err(Unknown);
        }
        if self.s.get(self.i) == Some(&'!') {
            self.i += 1;
            sheet = self.b.sheet(&w).unwrap_or(usize::MAX);
            w = word(self);
        }
        if self.s.get(self.i) == Some(&'(') {
            self.i += 1;
            let mut args = Vec::new();
            if !self.eat(")") {
                loop {
                    self.space();
                    // an argument left empty
                    if matches!(self.s.get(self.i), Some(',' | ';' | ')')) { args.push(Arg::One(Value::Empty)); } else { args.push(self.compare()?); }
                    if self.eat(")") {
                        break;
                    }
                    if !self.eat(",") && !self.eat(";") {
                        return Err(Unknown);
                    }
                }
            }
            return call(&w.to_uppercase(), args).map(Arg::One);
        }
        match w.to_uppercase().as_str() {
            "TRUE" => return Ok(Arg::One(Value::Bool(true))),
            "FALSE" => return Ok(Arg::One(Value::Bool(false))),
            _ => {}
        }
        if self.s.get(self.i) == Some(&':') {
            self.i += 1;
            let end = word(self);
            let whole = |w: &str| (!w.is_empty() && w.replace('$', "").chars().all(|c| c.is_ascii_alphabetic())).then(|| cell_ref(&format!("{w}1")).map(|c| c.1)).flatten();
            let Some(cells) = self.b.sheets.get(sheet) else { return Ok(Arg::One(Value::Err("#REF!"))) };
            let far = cells.1.keys().map(|k| k.0).max().unwrap_or(0);
            let (a, b) = match (cell_ref(&w), cell_ref(&end), whole(&w), whole(&end)) {
                (Some(a), Some(b), ..) => (a, b),
                (_, _, Some(a), Some(b)) => ((0, a), (far, b)),
                _ => return Err(Unknown),
            };
            let (r0, r1, c0, c1) = (a.0.min(b.0), a.0.max(b.0), a.1.min(b.1), a.1.max(b.1));
            // (`B2:B100000`: only as far as there is something)
            let r1 = if r1 - r0 > 2000 { r1.min(far) } else { r1 };
            if (c1 - c0 + 1) * (r1.saturating_sub(r0) + 1) > 400_000 {
                return Err(Unknown);
            }
            let mut v = Vec::new();
            for r in r0..=r1 {
                for c in c0..=c1 {
                    v.push(self.b.value(sheet, r, c).ok_or(Unknown)?);
                }
            }
            return Ok(Arg::Many(v, c1 - c0 + 1));
        }
        let (r, c) = cell_ref(&w).ok_or(Unknown)?;
        if sheet == usize::MAX {
            return Ok(Arg::One(Value::Err("#REF!")));
        }
        self.b.value(sheet, r, c).map(Arg::One).ok_or(Unknown)
    }
}

fn call(name: &str, args: Vec<Arg>) -> R<Value> {
    if !matches!(name, "IFERROR" | "ISERROR" | "ISBLANK" | "IF" | "COUNT" | "COUNTA" | "IFNA" | "ISNA" | "ISERR" | "ISNUMBER" | "ISTEXT" | "IFS" | "SWITCH" | "CHOOSE") {
        if let Some(e) = args.iter().flat_map(Arg::all).find(|v| matches!(v, Value::Err(_))) {
            return Ok(e);
        }
    }
    // numbers among the arguments: in a range words are passed over, on their own they count
    let nums = || -> Vec<f64> {
        args.iter().flat_map(|a| match a {
            Arg::One(v) => num(v).into_iter().filter(|_| *v != Value::Empty).collect::<Vec<_>>(),
            Arg::Many(v, _) => v.iter().filter_map(|v| if let Value::Num(n) = v { Some(*n) } else { None }).collect(),
        }).collect()
    };
    let n = |i: usize, or: f64| args.get(i).map(|a| num(&a.all().into_iter().next().unwrap_or(Value::Empty)).unwrap_or(or)).unwrap_or(or);
    let one = |i: usize| args.get(i).and_then(|a| a.all().into_iter().next()).unwrap_or(Value::Empty);
    let truth = |v: &Value| num(v).map(|n| n != 0.0);
    let list = |i: usize| args.get(i).map(Arg::all).unwrap_or_default();
    let div = |a: f64, b: f64| if b == 0.0 { Value::Err("#DIV/0!") } else { Value::Num(a / b) };
    Ok(match name {
        "SUM" => Value::Num(nums().iter().sum()),
        "AVERAGE" => { let v = nums(); div(v.iter().sum(), v.len() as f64) }
        "MIN" => Value::Num(nums().into_iter().reduce(f64::min).unwrap_or(0.0)),
        "MAX" => Value::Num(nums().into_iter().reduce(f64::max).unwrap_or(0.0)),
        "MEDIAN" => {
            let mut v = nums();
            v.sort_by(f64::total_cmp);
            match v.len() { 0 => Value::Err("#NUM!"), l if l % 2 == 1 => Value::Num(v[l / 2]), l => Value::Num((v[l / 2 - 1] + v[l / 2]) / 2.0) }
        }
        "PRODUCT" => Value::Num(nums().iter().product()),
        "COUNT" => Value::Num(nums().len() as f64),
        "COUNTA" => Value::Num(args.iter().flat_map(Arg::all).filter(|v| *v != Value::Empty).count() as f64),
        "COUNTBLANK" => Value::Num(args.iter().flat_map(Arg::all).filter(|v| *v == Value::Empty).count() as f64),
        "ABS" => Value::Num(n(0, 0.0).abs()),
        "INT" => Value::Num(n(0, 0.0).floor()),
        "SQRT" => Value::Num(n(0, 0.0).sqrt()),
        "MOD" => if n(1, 0.0) == 0.0 { Value::Err("#DIV/0!") } else { Value::Num(n(0, 0.0).rem_euclid(n(1, 1.0))) },
        "ROUND" => Value::Num(round(n(0, 0.0), n(1, 0.0), 'n')),
        "ROUNDUP" => Value::Num(round(n(0, 0.0), n(1, 0.0), 'u')),
        "ROUNDDOWN" | "TRUNC" => Value::Num(round(n(0, 0.0), n(1, 0.0), 'd')),
        "IF" => match truth(&one(0)) {
            Err(e) => e,
            Ok(true) => one(1),
            Ok(false) => if args.len() > 2 { one(2) } else { Value::Bool(false) },
        },
        "IFERROR" => if matches!(one(0), Value::Err(_)) { one(1) } else { one(0) },
        "ISERROR" => Value::Bool(matches!(one(0), Value::Err(_))),
        "ISBLANK" => Value::Bool(one(0) == Value::Empty),
        "AND" => Value::Bool(args.iter().flat_map(Arg::all).filter(|v| *v != Value::Empty).all(|v| truth(&v).unwrap_or(false))),
        "OR" => Value::Bool(args.iter().flat_map(Arg::all).any(|v| truth(&v).unwrap_or(false))),
        "NOT" => truth(&one(0)).map(|b| Value::Bool(!b)).unwrap_or_else(|e| e),
        "SUMPRODUCT" => {
            let v: Vec<Vec<Value>> = args.iter().map(Arg::all).collect();
            let len = v.first().map_or(0, Vec::len);
            if v.iter().any(|x| x.len() != len) {
                return Ok(Value::Err("#VALUE!"));
            }
            Value::Num((0..len).map(|i| v.iter().map(|x| if let Value::Num(n) = x[i] { n } else { 0.0 }).product::<f64>()).sum())
        }
        "SUMIF" | "AVERAGEIF" | "COUNTIF" => {
            let (test, want, from) = (list(0), one(1), if args.len() > 2 { list(2) } else { list(0) });
            let hit: Vec<Value> = test.iter().enumerate().filter(|(_, v)| meets(v, &want)).filter_map(|(i, _)| from.get(i).cloned()).collect();
            let s: Vec<f64> = hit.iter().filter_map(|v| if let Value::Num(n) = v { Some(*n) } else { None }).collect();
            match name { "COUNTIF" => Value::Num(hit.len() as f64), "SUMIF" => Value::Num(s.iter().sum()), _ => div(s.iter().sum(), s.len() as f64) }
        }
        "SUMIFS" | "COUNTIFS" => {
            let first = (name == "SUMIFS") as usize;
            let pairs: Vec<(Vec<Value>, Value)> = (first..args.len()).step_by(2).map(|i| (list(i), one(i + 1))).collect();
            let len = pairs.first().map_or(0, |p| p.0.len());
            let hits: Vec<usize> = (0..len).filter(|i| pairs.iter().all(|(v, w)| v.get(*i).is_some_and(|v| meets(v, w)))).collect();
            let from = list(0);
            Value::Num(if first == 0 { hits.len() as f64 } else { hits.iter().filter_map(|i| if let Some(Value::Num(n)) = from.get(*i) { Some(*n) } else { None }).sum() })
        }
        "VLOOKUP" if args.len() > 3 && !truth(&one(3)).unwrap_or(true) => {
            let Some(Arg::Many(v, w)) = args.get(1) else { return Err(Unknown) };
            let (want, col) = (one(0), n(2, 1.0) as usize);
            if col == 0 || col > *w {
                return Ok(Value::Err("#REF!"));
            }
            v.chunks(*w).find(|r| order(&r[0], &want).is_eq()).map(|r| r[col - 1].clone()).unwrap_or(Value::Err("#N/A"))
        }
        "CONCAT" | "CONCATENATE" => Value::Text(args.iter().flat_map(Arg::all).map(|v| text(&v)).collect()),
        "LEN" => Value::Num(text(&one(0)).chars().count() as f64),
        "UPPER" => Value::Text(text(&one(0)).to_uppercase()),
        "LOWER" => Value::Text(text(&one(0)).to_lowercase()),
        "TRIM" => Value::Text(text(&one(0)).split_whitespace().collect::<Vec<_>>().join(" ")),
        "LEFT" => Value::Text(text(&one(0)).chars().take(n(1, 1.0) as usize).collect()),
        "RIGHT" => { let t = text(&one(0)); let k = t.chars().count().saturating_sub(n(1, 1.0) as usize); Value::Text(t.chars().skip(k).collect()) }
        // (a year below 1900 is counted from there, as Excel does; and nothing is after 9999)
        "DATE" => {
            let y = crate::whole(n(0, 1900.0));
            let day = crate::serial(if (0..1900).contains(&y) { y + 1900 } else { y }, crate::whole(n(1, 1.0)), crate::whole(n(2, 1.0)));
            if (0.0..2_958_466.0).contains(&day) { Value::Num(day) } else { Value::Err("#NUM!") }
        }
        "YEAR" => Value::Num(crate::civil(n(0, 0.0)).0 as f64),
        "MONTH" => Value::Num(crate::civil(n(0, 0.0)).1 as f64),
        "DAY" => Value::Num(crate::civil(n(0, 0.0)).2 as f64),
        _ => return crate::functions::call(name, &args).ok_or(Unknown),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_formula_filled_down_or_across_is_said_once() {
        let mut t = Told::default();
        assert_eq!(t.say("=SUMIFS(X!$E$2:$E$9,X!$D$2:$D$9,$A2)", 1, 1), "[=SUMIFS(X!$E$2:$E$9,X!$D$2:$D$9,$A2)]");
        assert_eq!(t.say("SUMIFS(X!$E$2:$E$9,X!$D$2:$D$9,$A2)", 1, 2), "[=←]");
        assert_eq!(t.say("SUMIFS(X!$E$2:$E$9,X!$D$2:$D$9,$A3)", 2, 1), "[=↑]");
        assert_eq!(t.say("SUMIFS(X!$E$2:$E$9,X!$D$2:$D$9,$A3)", 3, 1), "[=SUMIFS(X!$E$2:$E$9,X!$D$2:$D$9,$A3)]", "it still points at row 3: a slip worth seeing");
        assert!(t.repeats);
        assert_eq!(from_here("LOG10(B2)&\"A1\"+Q1!B$2+'A 1'!$C3", 1, 1), "LOG10([+0,+0])&\"A1\"+Q1![+0,$1]+'A 1'![$2,+1]");
        assert_eq!(moved("SUM(B2:$C$9)*D$1+LOG10(A1)&\"B2\"+'B2'!A1+Q1!A1+C:C+$2:3+TRUE", 2, 1), "SUM(C4:$C$9)*E$1+LOG10(B3)&\"B2\"+'B2'!B3+Q1!B3+D:D+$2:5+TRUE");
        assert_eq!(moved("A1+B2", -1, 0), "A#REF!+B1");
        assert_eq!(t.say("B2*C2", 1, 3), "[=B2*C2]", "a short one is quicker read than explained");
    }

    #[test]
    fn sums_come_out_right() {
        let mut b = Book::default();
        let mut a = HashMap::new();
        for (i, (k, v)) in [("food", 10.5), ("travel", 20.0), ("food", 30.0)].iter().enumerate() {
            a.insert((i + 1, 0), Cell::Is(Value::Text(k.to_string())));
            a.insert((i + 1, 1), Cell::Is(Value::Num(*v)));
        }
        a.insert((0, 0), Cell::Is(Value::Text("kind".into())));
        a.insert((4, 1), Cell::Formula("=SUM(B2:B4)".into()));
        a.insert((5, 1), Cell::Formula("=B6+1".into())); // itself
        b.sheets = vec![("Data".into(), a), ("My sheet".into(), HashMap::from([((0, 0), Cell::Is(Value::Num(2.0)))]))];
        let v = |f: &str| b.eval(0, f).map(|v| text(&v)).unwrap_or("?".into());
        for (f, want) in [("=B5", "60.5"), ("=SUM(B:B)-B6", "#REF!"), ("=AVERAGE(B2:B4)", "20.1666666667"), ("=SUMIF(A2:A4,\"food\",B2:B4)", "40.5"), ("=COUNTIF(B2:B4,\">15\")", "2"),
            ("=ROUND(B5*0.2,2)", "12.1"), ("=IF(B2>10,\"big\",\"small\")", "big"), ("=1/0", "#DIV/0!"), ("=IFERROR(1/0,\"-\")", "-"), ("='My sheet'!A1*3", "6"), ("=Nope!A1", "#REF!"),
            ("=-2^2+10%", "4.1"), ("=(1+2)*3-4/2", "7"), ("=\"a\"&1+1&\"\"\"\"", "a2\""), ("=VLOOKUP(\"travel\",A2:B4,2,FALSE)", "20"), ("=SUMPRODUCT(B2:B3,B2:B3)", "510.25"), ("=ROUND(2.675,2)", "2.68"),
            ("=SUMIFS(B2:B4,A2:A4,\"food\",B2:B4,\">20\")", "30"), ("=MAX(B2:B4)-MIN(B2:B4)", "19.5"), ("=XIRR(A1)", "?"), ("=SUM(", "?"), ("=", "?"), ("=MONTH(DATE(2026,3,31))", "3"), ("=COUNTA(A1:A9)", "4"),
            ("=NOT(TRUE)", "FALSE"), ("=B2=10.5", "TRUE"), ("=$B$2+A9", "10.5")] {
            assert_eq!(v(f), want, "{f}");
        }
        assert_eq!((cell_ref("AA10"), col_name(26), col_name(701), name_of(9, 26)), (Some((9, 26)), "AA".into(), "ZZ".into(), "AA10".into()));
        assert_eq!((cell_ref("A0"), cell_ref("SUM"), cell_ref("1A")), (None, None, None));
        // beyond sums
        for (f, want) in [("=IF(AND(B2>0,DATE(2026,1,1)<TODAY()),\"overdue\",\"\")", "overdue"), ("=XLOOKUP(\"travel\",A2:A4,B2:B4)", "20"), ("=XLOOKUP(\"x\",A2:A4,B2:B4,\"none\")", "none"),
            ("=INDEX(B2:B4,MATCH(\"travel\",A2:A4,0))", "20"), ("=INDEX(A1:B4,3,2)", "20"), ("=IFS(B2>100,\"big\",B2>5,\"mid\",TRUE,1/0)", "mid"), ("=SWITCH(A2,\"food\",1,\"travel\",2,0)", "1"),
            ("=TEXTJOIN(\", \",TRUE,A2:A5)", "food, travel, food"), ("=MAXIFS(B2:B4,A2:A4,\"food\")", "30"), ("=AVERAGEIFS(B2:B4,A2:A4,\"food\")", "20.25"), ("=LARGE(B2:B4,2)", "20"),
            ("=RANK(B3,B2:B4)", "2"), ("=ROUND(STDEV(B2:B4),4)", "9.7511"), ("=MID(\"abcdef\",2,3)", "bcd"), ("=FIND(\"d\",\"abcdef\")", "4"), ("=SUBSTITUTE(\"a-b-c\",\"-\",\"+\")", "a+b+c"),
            ("=EOMONTH(DATE(2026,1,31),1)-DATE(2026,2,28)", "0"), ("=EDATE(DATE(2026,1,31),1)-DATE(2026,2,28)", "0"), ("=DATEDIF(DATE(1990,5,20),DATE(2026,5,19),\"Y\")", "35"),
            ("=WEEKDAY(DATE(2026,12,22),2)", "2"), ("=NETWORKDAYS(DATE(2026,12,21),DATE(2026,12,31))", "9"), ("=ISOWEEKNUM(DATE(2027,1,1))", "53"), ("=WORKDAY(DATE(2026,12,24),1)-DATE(2026,12,25)", "0"),
            ("=ROUND(PMT(0.05/12,360,200000),2)", "-1073.64"), ("=ROUND(NPV(0.1,-100,60,70),2)", "11.27"), ("=TEXT(B4,\"0.00\")&\"!\"", "30.00!"), ("=IFNA(MATCH(\"q\",A2:A4,0),-1)", "-1"),
            ("=EDATE(\"soon\",1)", "#VALUE!"), ("=CEILING(7.2,5)", "10"), ("=COUNTBLANK(A2:A9)", "5"), ("=MATCH(25,B2:B4,1)", "2"), ("=MATCH(99,B2:B3,1)", "2"), ("=MATCH(99,C1:C9,1)", "#N/A"), ("=PERCENTILE(B2:B4,0.5)", "20"), ("=ROUND(FV(0.05,10,-100),2)", "1257.79")] {
            assert_eq!(v(f), want, "{f}");
        }
    }
}
