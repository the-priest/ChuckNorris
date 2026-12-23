//! A spreadsheet from plain rows: comma-separated (or a Markdown table), a
//! `# Name` line for each sheet, formulas as they'd be typed, `chart:` lines.

use crate::chart::{format_of, Chart, Kind};
use crate::formula::{cell_ref, col_name, name_of, text, Book, Cell, Value};
use crate::xml::esc;
use crate::zip::Entry;
use crate::{num, parts};
use std::collections::HashMap;

struct Sheet {
    name: String,
    rows: Vec<Vec<String>>,
    comma: bool,
    /// (kind, title, range, a series is a row)
    charts: Vec<(Kind, String, String, bool)>,
}

/// Rows of a CSV text, quotes minded.
pub(crate) fn csv(src: &str, sep: char) -> Vec<Vec<String>> {
    // a quote that is never closed is a mark like any other (inches, a slip): it mustn't swallow the rows after it
    let mut marks: Vec<usize> = Vec::new();
    let mut rows = loop {
        let (rows, open) = csv_once(src, sep, &marks);
        match open {
            Some(at) if marks.len() < 40 => marks.push(at),
            _ => break rows,
        }
    };
    if rows.last().is_some_and(|r| r.len() == 1 && r[0].is_empty()) {
        rows.pop();
    }
    rows.iter_mut().flatten().for_each(|c| *c = c.trim().to_string());
    rows
}

/// `marks`: the quotes that are only marks. -> the rows, and where a quote
/// that never closed began.
fn csv_once(src: &str, sep: char, marks: &[usize]) -> (Vec<Vec<String>>, Option<usize>) {
    let mut rows = vec![vec![String::new()]];
    let mut quoted = None;
    let mut it = src.char_indices().peekable();
    while let Some((at, c)) = it.next() {
        let cell = rows.last_mut().unwrap().last_mut().unwrap();
        match c {
            '"' if quoted.is_some() && it.peek().is_some_and(|n| n.1 == '"') => {
                it.next();
                cell.push('"');
            }
            '"' if quoted.is_some() => quoted = None,
            '"' if cell.trim().is_empty() && !marks.contains(&at) => {
                cell.clear();
                quoted = Some(at);
            }
            c if c == sep && quoted.is_none() => rows.last_mut().unwrap().push(String::new()),
            '\n' if quoted.is_none() => rows.push(vec![String::new()]),
            c => cell.push(c),
        }
    }
    (rows, quoted)
}

/// What parts the cells of a CSV: a tab, `;`, `|` or `,`, whichever the
/// first lines agree on. A comma inside a formula's brackets is the formula's.
pub(crate) fn separator(src: &str) -> char {
    let head: Vec<&str> = src.lines().filter(|l| !l.trim().is_empty()).take(5).collect();
    ['\t', ';', ','].into_iter().max_by_key(|s| {
        let n: Vec<usize> = head.iter().map(|l| l.matches(*s).count()).collect();
        let least = n.iter().copied().min().unwrap_or(0);
        (least, n.first().copied().unwrap_or(0), *s == ',')
    }).filter(|s| src.contains(*s)).unwrap_or(',')
}

/// `=SUM(A1,B1)` in a comma-separated row, unquoted: its commas aren't cells.
fn keep_formulas(line: &str, sep: char) -> String {
    let mut out = String::new();
    let (mut depth, mut formula, mut start, mut quoted) = (0i32, false, true, false);
    let mut cell = String::new();
    let close = |cell: &mut String, formula: bool, out: &mut String| {
        if formula && cell.contains(sep) { out.push_str(&format!("\"{}\"", cell.replace('"', "\"\""))) } else { out.push_str(cell) }
        cell.clear();
    };
    for c in line.chars() {
        if start && !c.is_whitespace() {
            formula = c == '=';
            quoted = c == '"';
            start = false;
        } else if quoted && c == '"' {
            quoted = false;
        }
        match c {
            '(' if formula => depth += 1,
            ')' if formula => depth -= 1,
            c if c == sep && depth <= 0 && !quoted => {
                close(&mut cell, formula, &mut out);
                out.push(sep);
                (start, formula, depth) = (true, false, 0);
                continue;
            }
            _ => {}
        }
        cell.push(c);
    }
    close(&mut cell, formula, &mut out);
    out
}

fn sheets(src: &str) -> Vec<Sheet> {
    let mut out: Vec<(String, Vec<&str>, Vec<(Kind, String, String, bool)>)> = Vec::new();
    for l in src.lines() {
        let t = l.trim();
        let name = t.strip_prefix("# ").or(t.strip_prefix("## ")).or(t.strip_prefix("### ")).or(t.strip_prefix("sheet: ")).or(t.strip_prefix("Sheet: "));
        if let Some(n) = name {
            out.push((n.trim().trim_start_matches("Sheet: ").to_string(), vec![], vec![]));
            continue;
        }
        if out.is_empty() {
            if t.is_empty() {
                continue;
            }
            out.push((String::new(), vec![], vec![]));
        }
        let s = out.last_mut().unwrap();
        if let Some(r) = t.strip_prefix("chart:") {
            let p: Vec<&str> = r.split('|').map(str::trim).collect();
            if let Some(k) = Kind::parse(p[0]) {
                let (by, p): (Vec<&str>, Vec<&str>) = p.into_iter().partition(|w| crate::chart::by_rows(w));
                s.2.push((k, p.get(1).unwrap_or(&"").to_string(), p.get(2).unwrap_or(&"").to_string(), !by.is_empty()));
                continue;
            }
        }
        // rows are counted from the first line under the name
        if t.is_empty() && s.1.is_empty() || t.starts_with("```") {
            continue;
        }
        s.1.push(l);
    }
    let mut seen: Vec<String> = Vec::new();
    out.into_iter().filter(|s| !s.1.is_empty()).enumerate().map(|(n, (name, mut lines, charts))| {
        while lines.last().is_some_and(|l| l.trim().is_empty()) {
            lines.pop();
        }
        let table = lines[0].trim_start().starts_with('|');
        let (rows, comma) = if table {
            (lines.iter().filter(|l| !l.trim().chars().all(|c| matches!(c, '|' | '-' | ':' | ' ')) || l.trim().is_empty())
                .map(|l| crate::md::cells(l).iter().map(|c| crate::md::plain(&crate::md::inline(c))).collect()).collect(), false)
        } else {
            let sep = separator(&lines.join("\n"));
            let body: Vec<String> = lines.iter().map(|l| keep_formulas(l, sep)).collect();
            (csv(&body.join("\n"), sep), sep != ',')
        };
        // Excel's own rules for a sheet's name
        let mut name: String = name.chars().filter(|c| !matches!(c, ':' | '\\' | '/' | '?' | '*' | '[' | ']')).take(31).collect();
        name = name.trim_matches(['\'', ' ']).to_string();
        if name.is_empty() {
            name = format!("Sheet{}", n + 1);
        }
        // (two of a name, and Excel won't open the file)
        let own = name.clone();
        for k in 2.. {
            if !seen.contains(&name.to_lowercase()) {
                break;
            }
            let end = format!(" ({k})");
            name = own.chars().take(31 - end.len()).collect::<String>().trim_end().to_string() + &end;
        }
        seen.push(name.to_lowercase());
        // a decimal comma only where the numbers are written so
        let comma = comma && rows.iter().flatten().any(|c: &String| num::parse(c, true).is_some_and(|n| n.decimals > 0));
        Sheet { name, rows, comma, charts }
    }).filter(|s| s.rows.iter().any(|r| !r.is_empty())).collect()
}

/// How a cell looks: an index into the book's styles.
#[derive(Clone, Default, PartialEq)]
struct Look {
    format: String,
    bold: bool,
    head: bool,
    total: bool,
    /// Words right after a column of numbers: kept off them.
    air: bool,
    wrap: bool,
    right: bool,
    /// A date: read from the left, as words are.
    left: bool,
}

const TOTAL: &[&str] = &["total", "totals", "grand total", "sum", "subtotal", "ukupno", "suma", "zbir", "gesamt", "summe", "totale", "totaal", "razem", "всего", "итого", "合计", "合計"];

pub(crate) fn total_word(s: &str) -> bool {
    TOTAL.contains(&s.trim().trim_end_matches(':').trim().to_lowercase().as_str())
}

fn is_total(r: &[String]) -> bool {
    r.iter().find(|c| !c.is_empty()).is_some_and(|c| total_word(c))
}

/// `2026-10-02`, `02.10.2026`, `2026-10-02 14:30` → (serial, format)
pub(crate) fn date(s: &str) -> Option<(f64, &'static str)> {
    let (d, t) = match s.split_once([' ', 'T']) { Some((d, t)) => (d, Some(t.trim_end_matches('Z'))), None => (s, None) };
    let part = |x: &str, n: usize| (x.len() == n && x.bytes().all(|b| b.is_ascii_digit())).then(|| x.parse::<i64>().ok()).flatten();
    let iso: Vec<&str> = d.split('-').collect();
    let dot: Vec<&str> = d.trim_end_matches('.').split('.').collect();
    let (y, m, dd, dotted) = if iso.len() == 3 { (part(iso[0], 4)?, part(iso[1], 2)?, part(iso[2], 2)?, false) }
        else if dot.len() == 3 { (part(dot[2], 4)?, part(dot[1], dot[1].len().clamp(1, 2))?, part(dot[0], dot[0].len().clamp(1, 2))?, true) } else { return None };
    if !(1900..=9999).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&dd) || crate::civil(crate::serial(y, m, dd)) != (y, m, dd) {
        return None;
    }
    let mut v = crate::serial(y, m, dd);
    if let Some(t) = t {
        let p: Vec<&str> = t.split(':').collect();
        if !(2..=3).contains(&p.len()) {
            return None;
        }
        let (h, mi, se) = (part(p[0], 2)?, part(p[1], 2)?, p.get(2).map_or(Some(0), |s| part(s.split('.').next()?, 2))?);
        if h > 23 || mi > 59 || se > 59 {
            return None;
        }
        v += (h * 3600 + mi * 60 + se) as f64 / 86400.0;
        return Some((v, if dotted { "dd.mm.yyyy hh:mm" } else { "yyyy-mm-dd hh:mm" }));
    }
    Some((v, if dotted { "dd.mm.yyyy" } else { "yyyy-mm-dd" }))
}

/// A cell as typed: what it is, and how it is shown.
pub(crate) fn typed(s: &str, comma: bool) -> (Cell, String) {
    if s.len() > 1 && s.starts_with('=') {
        return (Cell::Formula(s.to_string()), String::new());
    }
    if let Some(t) = s.strip_prefix('\'') {
        return (Cell::Is(Value::Text(t.into())), String::new());
    }
    if let Some((v, f)) = date(s) {
        return (Cell::Is(Value::Num(v)), f.into());
    }
    if let Some(n) = num::parse(s, comma) {
        let f = if n.percent || n.money.is_some() || n.grouped || n.decimals > 0 { format_of(&n, n.decimals) } else { String::new() };
        return (Cell::Is(Value::Num(n.value)), f);
    }
    match s {
        "TRUE" | "true" => (Cell::Is(Value::Bool(true)), String::new()),
        "FALSE" | "false" => (Cell::Is(Value::Bool(false)), String::new()),
        "" => (Cell::Is(Value::Empty), String::new()),
        _ => (Cell::Is(Value::Text(s.into())), String::new()),
    }
}

/// A formula looks like the numbers it is made of; a share is a percentage.
fn formats(book: &Book, sheets: &[Sheet], shown: &mut [HashMap<(usize, usize), String>]) {
    let mut todo: Vec<(usize, usize, usize, String)> = book.sheets.iter().enumerate().flat_map(|(n, s)| s.1.iter()
        .filter_map(move |(k, v)| if let Cell::Formula(f) = v { Some((n, k.0, k.1, f.clone())) } else { None })).filter(|(n, r, c, _)| !shown[*n].contains_key(&(*r, *c))).collect();
    todo.sort();
    // (a formula may stand on another: a few times round)
    for last in [false, false, false, true] {
        todo.retain(|(n, r, c, f)| {
            let from = refs(f, *n, book);
            let head = sheets[*n].rows.first().and_then(|h| h.get(*c)).map(|h| h.to_lowercase()).unwrap_or_default();
            let share = ["%", "share", "percent", "rate", "margin", "growth", "change", "udeo", "udio", "procenat", "anteil"].iter().any(|w| head.contains(w));
            let v = book.value(*n, *r, *c);
            let made = f.contains('/') || ["COUNT", "LEN(", "YEAR(", "MONTH(", "DAY("].iter().any(|w| f.to_uppercase().contains(w));
            let found = if f.contains('/') && share && matches!(v, Some(Value::Num(x)) if x.abs() <= 10.0) { Some("0.0%".to_string()) }
                // so much a month: still money. One sum by another: a plain number
                else if !made || f.contains('/') && from.len() == 1 { from.iter().find_map(|(s, r, c)| shown[*s].get(&(*r, *c)).cloned()) }
                else { None };
            let up = || (0..*r).rev().take(400).find_map(|k| shown[*n].get(&(k, *c)).cloned()).filter(|_| !made);
            let got = found.or_else(|| if last { up() } else { None }).or_else(|| match v { Some(Value::Num(x)) if last && (x * 100.0).fract().abs() > 1e-6 => Some("0.00".into()), _ => None });
            if let Some(g) = got.filter(|g| !g.contains("yy") || matches!(v, Some(Value::Num(x)) if x > 20_000.0)) {
                shown[*n].insert((*r, *c), g);
                return false;
            }
            true
        });
    }
}

/// The cells a formula speaks of (a range: down to its first with anything in it).
fn refs(f: &str, sheet: usize, book: &Book) -> Vec<(usize, usize, usize)> {
    let mut out = Vec::new();
    let mut text = false;
    let mut at = String::new();
    let mut on = sheet;
    let mut range: Option<(usize, usize)> = None;
    let mut name = false;
    for ch in f.chars().chain([' ']) {
        if ch == '"' {
            text = !text;
        }
        if text {
            continue;
        }
        if ch == '\'' {
            name = !name;
            continue;
        }
        if name || ch.is_alphanumeric() || matches!(ch, '$' | '_' | '.') {
            at.push(ch);
            continue;
        }
        if ch == '!' {
            on = book.sheet(&at).unwrap_or(sheet);
            at.clear();
            continue;
        }
        if let Some(b) = cell_ref(&at).filter(|_| ch != '(') {
            match range.take() {
                Some(a) => out.extend((a.0..=b.0.min(a.0 + 400)).flat_map(|r| (a.1..=b.1.min(a.1 + 40)).map(move |c| (r, c)))
                    .find(|k| matches!(book.sheets[on].1.get(k), Some(Cell::Formula(_) | Cell::Is(Value::Num(_))))).map(|(r, c)| (on, r, c))),
                None if ch == ':' => range = Some(b),
                None => out.push((on, b.0, b.1)),
            }
        }
        if ch != ':' {
            on = sheet;
        }
        at.clear();
    }
    out
}

fn wide(s: &str) -> f64 {
    s.lines().map(|l| l.chars().map(|c| if c > '\u{2e80}' { 2.0 } else { 1.0 }).sum::<f64>()).fold(0.0, f64::max)
}

/// The file, and each sheet as it comes out (for whoever wrote it to check).
pub fn make(src: &str) -> Result<(Vec<u8>, String), String> {
    let doc = crate::md::parse(src);
    // (settings at the top are a document's: taken off the rows)
    let body = match src.trim_start().strip_prefix("---\n") { Some(r) if doc.meta != crate::md::Meta { title: doc.meta.title.clone(), ..Default::default() } || r.contains("\n---\n") && r.lines().next().is_some_and(|l| l.contains(':'))
        => r.split_once("\n---\n").map_or(src, |x| x.1), _ => src };
    let sheets = sheets(body);
    if sheets.is_empty() {
        return Err("there are no rows in it: write them as comma-separated lines, a `# Name` line before each sheet".into());
    }
    let accent = &doc.meta.accent;
    let mut book = Book::default();
    let mut shown: Vec<HashMap<(usize, usize), String>> = Vec::new();
    for s in &sheets {
        let (mut cells, mut formats) = (HashMap::new(), HashMap::new());
        for (r, row) in s.rows.iter().enumerate() {
            for (c, v) in row.iter().enumerate() {
                // `=B2/B5 {0.0%}`: how it is to look
                let (v, own) = match v.strip_suffix('}').and_then(|r| r.rsplit_once('{')) { Some((r, f)) if v.starts_with('=') && !f.contains([',', ';']) || f.contains(['0', '#']) => (r.trim(), f), _ => (v.as_str(), "") };
                let (cell, mut f) = typed(v, s.comma);
                if !own.is_empty() {
                    f = own.to_string();
                }
                if cell != Cell::Is(Value::Empty) {
                    cells.insert((r, c), cell);
                }
                if !f.is_empty() {
                    formats.insert((r, c), f);
                }
            }
        }
        // one column, one way of writing its numbers
        for c in 0..s.rows.iter().map(Vec::len).max().unwrap_or(0) {
            let own: Vec<(usize, usize)> = formats.iter().filter(|(k, f)| k.1 == c && f.chars().all(|c| "#,0.".contains(c))).map(|(k, _)| *k).collect();
            if let Some(best) = own.iter().map(|k| formats[k].clone()).max_by_key(|f: &String| (f.starts_with('#'), f.len())).filter(|f| f.starts_with('#')) {
                own.iter().for_each(|k| { formats.insert(*k, best.clone()); });
            }
        }
        book.sheets.push((s.name.clone(), cells));
        shown.push(formats);
    }
    formats(&book, &sheets, &mut shown);
    let mut looks: Vec<Look> = vec![Look::default()];
    let mut strings: Vec<String> = Vec::new();
    let mut known: HashMap<String, usize> = HashMap::new();
    let mut spilling = false;
    let mut out: Vec<Entry> = Vec::new();
    let mut types = String::new();
    let (mut said, mut n_chart) = (Vec::new(), 0);
    for (n, s) in sheets.iter().enumerate() {
        let cols = s.rows.iter().map(Vec::len).max().unwrap_or(1);
        let is_text = |c: &String| matches!(typed(c, s.comma).0, Cell::Is(Value::Text(_)));
        let head = s.rows.len() > 1 && s.rows[0].iter().any(|c| !c.is_empty()) && s.rows[0].iter().all(|c| c.is_empty() || is_text(c));
        let last_total = s.rows.last().is_some_and(|r| is_total(r));
        let numeric: Vec<bool> = (0..cols).map(|c| (1..s.rows.len()).any(|r| matches!(book.value(n, r, c), Some(Value::Num(_))) && !shown[n].get(&(r, c)).is_some_and(|f| f.contains("yy")))).collect();
        let mut widths = vec![6.0f64; cols];
        let (mut data, mut view) = (String::new(), String::new());
        let mut told = crate::formula::Told::default();
        for (r, row) in s.rows.iter().enumerate() {
            data.push_str(&format!("<row r=\"{}\">", r + 1));
            let total = is_total(row);
            let mut line = Vec::new();
            for (c, raw) in row.iter().enumerate() {
                let Some(cell) = book.sheets[n].1.get(&(r, c)) else {
                    if total || r == 0 && head {
                        let look = Look { bold: true, head: r == 0 && head, total, ..Look::default() };
                        data.push_str(&format!("<c r=\"{}\" s=\"{}\"/>", name_of(r, c), style(&mut looks, look)));
                    }
                    line.push(String::new());
                    continue;
                };
                let v = book.value(n, r, c);
                let format = shown[n].get(&(r, c)).cloned().unwrap_or_default();
                let seen = match &v {
                    Some(Value::Num(x)) if format.contains("yy") => crate::day(*x, &format),
                    Some(Value::Num(x)) if !format.is_empty() => crate::chart::written(*x, &format),
                    Some(v) => text(v),
                    None => raw.clone(),
                };
                widths[c] = widths[c].max(wide(&seen) + if r == 0 && head { 4.0 } else { 1.5 });
                let left = format.contains("yy") && !total;
                let look = Look { left, format, bold: total || r == 0 && head, head: r == 0 && head, total, wrap: seen.contains('\n') || wide(&seen) > 58.0,
                                  right: r == 0 && head && numeric[c], air: c > 0 && numeric[c - 1] && !numeric[c] };
                widths[c] = widths[c].max(6.0) + if look.air && widths[c] < wide(&seen) + 3.0 { 1.5 } else { 0.0 };
                let st = style(&mut looks, look);
                let at = name_of(r, c);
                let mut cm = "";
                let f = match cell {
                    // its answer runs on into other cells: said, or Excel keeps to the first
                    Cell::Formula(f) if v.is_none() && crate::functions::spills(f) => {
                        (spilling, cm) = (true, " cm=\"1\"");
                        format!("<f t=\"array\" ref=\"{at}\">{}</f>", esc(&crate::functions::stored(f)))
                    }
                    Cell::Formula(f) => format!("<f>{}</f>", esc(&crate::functions::stored(f))),
                    Cell::Is(_) => String::new(),
                };
                data.push_str(&match &v {
                    Some(Value::Num(x)) => format!("<c r=\"{at}\" s=\"{st}\">{f}<v>{}</v></c>", if *x == 0.0 { "0".into() } else { format!("{x}") }),
                    Some(Value::Bool(b)) => format!("<c r=\"{at}\" s=\"{st}\" t=\"b\">{f}<v>{}</v></c>", *b as u8),
                    Some(Value::Err(e)) => format!("<c r=\"{at}\" s=\"{st}\" t=\"e\">{f}<v>{e}</v></c>"),
                    Some(Value::Text(t)) if !f.is_empty() => format!("<c r=\"{at}\" s=\"{st}\" t=\"str\">{f}<v>{}</v></c>", esc(t)),
                    Some(Value::Text(t)) => {
                        let i = *known.entry(t.clone()).or_insert_with(|| {
                            strings.push(t.clone());
                            strings.len() - 1
                        });
                        format!("<c r=\"{at}\" s=\"{st}\" t=\"s\"><v>{i}</v></c>")
                    }
                    _ => format!("<c r=\"{at}\" s=\"{st}\"{cm}>{f}</c>"),
                });
                line.push(if f.is_empty() { seen } else { format!("{} {}", if v.is_none() { LATER } else { &seen }, told.say(raw, r, c)) });
            }
            data.push_str("</row>");
            if r < 40 || r + 3 > s.rows.len() {
                view.push_str(&format!("{:>4}  {}\n", r + 1, line.join(" | ")));
            } else if r == 40 {
                view.push_str("   …\n");
            }
        }
        if told.repeats {
            view.push_str(&format!("{}\n", crate::formula::REPEATS));
        }
        said.push(format!("{} (A1:{})\n{view}", s.name, name_of(s.rows.len() - 1, cols - 1)));
        let w: String = widths.iter().enumerate().map(|(i, w)| format!("<col min=\"{0}\" max=\"{0}\" width=\"{1:.1}\" customWidth=\"1\"/>", i + 1, w.min(60.0) + 1.0)).collect();
        let rows = s.rows.len() - last_total as usize;
        let filter = if head && rows > 3 && cols > 1 { format!("<autoFilter ref=\"A1:{}\"/>", name_of(rows - 1, cols - 1)) } else { String::new() };
        // charts, one under the other, right of the rows
        let mut frames = String::new();
        let mut links = String::new();
        for (k, (kind, title, range, by_rows)) in s.charts.iter().enumerate() {
            let (a, b) = range.split_once(':').and_then(|(a, b)| Some((cell_ref(a)?, cell_ref(b)?))).unwrap_or(((0, 0), (rows - 1, cols - 1)));
            let ((r0, c0), (r1, c1)) = ((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0).min(s.rows.len() - 1), a.1.max(b.1).min(cols.max(1) - 1)));
            // a series is a column, its points one under the other; or, `| rows`, it is a row. (point, series) -> the cell
            let cell = |i: usize, j: usize| if *by_rows { (j, i) } else { (i, j) };
            let ((i0, j0), (i1, j1)) = (cell(r0, c0), cell(r1, c1));
            let is_date = |at: (usize, usize)| shown[n].get(&at).is_some_and(|f| f.contains("yy"));
            let num = |i: usize, j: usize| match book.value(n, cell(i, j).0, cell(i, j).1) { Some(Value::Num(x)) if !is_date(cell(i, j)) => Some(x), _ => None };
            let seen = |i: usize, j: usize| {
                let (r, c) = cell(i, j);
                match (book.value(n, r, c), shown[n].get(&(r, c))) {
                    (Some(Value::Num(x)), Some(f)) if f.contains("yy") => crate::day(x, f),
                    (Some(Value::Num(x)), Some(f)) => crate::chart::written(x, f),
                    (Some(v), _) => text(&v),
                    _ => String::new(),
                }
            };
            let series: Vec<usize> = (j0 + 1..=j1).filter(|j| (i0 + 1..=i1).any(|i| num(i, *j).is_some())).collect();
            if i1 <= i0 || series.is_empty() {
                return Err(format!("the chart \"{title}\" finds no numbers in {}: give it the rows, `chart: column | {title} | A1:B{}`", if range.is_empty() { "the sheet" } else { range }, rows));
            }
            let head: Vec<String> = [j0].iter().chain(&series).map(|j| seen(i0, *j)).collect();
            let body: Vec<Vec<String>> = (i0 + 1..=i1).map(|i| [j0].iter().chain(&series).map(|j| seen(i, *j)).collect()).collect();
            let Some(mut ch) = Chart::from_rows(*kind, title, &head, &body, false) else { continue };
            let most = if *kind == Kind::Pie { 1 } else { crate::chart::COLORS.len() };
            if series.len() > most {
                said.push(format!("[the chart \"{title}\" shows the first {most} of {} {}: {}]", series.len(), if *by_rows { "rows" } else { "columns" },
                    if *kind == Kind::Pie { "a pie has one series" } else if *by_rows { "more colours can't be told apart. Put the small ones together as Other, or leave out `| rows`" }
                    else { "more colours can't be told apart. Put the small ones together as Other, or turn it round with `| rows` at the end of its line" }));
            }
            ch.series = series.iter().zip(&head[1..]).take(most).map(|(j, h)| (h.clone(), (i0 + 1..=i1).map(|i| num(i, *j)).collect())).collect();
            ch.cats = body.iter().map(|r| r[0].clone()).collect();
            let q = format!("'{}'!", s.name.replace('\'', "''"));
            let one = |i: usize, j: usize| format!("${}${}", col_name(cell(i, j).1), cell(i, j).0 + 1);
            let spot = |j: usize| format!("{q}{}:{}", one(i0 + 1, j), one(i1, j));
            let refs: Vec<(String, String)> = series.iter().map(|j| (format!("{q}{}", one(i0, *j)), spot(*j))).collect();
            n_chart += 1;
            out.push(Entry { name: format!("xl/charts/chart{n_chart}.xml"), data: ch.office(Some((&spot(j0), &refs)), "Calibri").into_bytes() });
            types.push_str(&format!("<Override PartName=\"/xl/charts/chart{n_chart}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.drawingml.chart+xml\"/>"));
            links.push_str(&format!("<Relationship Id=\"rId{}\" Type=\"{}/chart\" Target=\"../charts/chart{n_chart}.xml\"/>", k + 1, parts::REL));
            let (c, r) = (cols + 1, 1 + k * 18);
            frames.push_str(&format!("<xdr:twoCellAnchor><xdr:from><xdr:col>{c}</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>{r}</xdr:row><xdr:rowOff>0</xdr:rowOff></xdr:from>\
                <xdr:to><xdr:col>{}</xdr:col><xdr:colOff>0</xdr:colOff><xdr:row>{}</xdr:row><xdr:rowOff>0</xdr:rowOff></xdr:to><xdr:graphicFrame macro=\"\"><xdr:nvGraphicFramePr>\
                <xdr:cNvPr id=\"{}\" name=\"Chart {}\" descr=\"{}\"/><xdr:cNvGraphicFramePr/></xdr:nvGraphicFramePr><xdr:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"0\" cy=\"0\"/></xdr:xfrm><a:graphic>\
                <a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/chart\"><c:chart xmlns:c=\"http://schemas.openxmlformats.org/drawingml/2006/chart\" r:id=\"rId{}\"/></a:graphicData></a:graphic>\
                </xdr:graphicFrame><xdr:clientData/></xdr:twoCellAnchor>", c + 8, r + 16, k + 2, k + 1, esc(title), k + 1));
        }
        let drawing = if frames.is_empty() { "" } else { "<drawing r:id=\"rId1\"/>" };
        if !frames.is_empty() {
            out.push(Entry { name: format!("xl/drawings/drawing{}.xml", n + 1), data: format!("{}<xdr:wsDr xmlns:xdr=\"http://schemas.openxmlformats.org/drawingml/2006/spreadsheetDrawing\" \
                xmlns:a=\"http://schemas.openxmlformats.org/drawingml/2006/main\" xmlns:r=\"{}\">{frames}</xdr:wsDr>", parts::XML, parts::REL).into_bytes() });
            out.push(Entry { name: format!("xl/drawings/_rels/drawing{}.xml.rels", n + 1), data: parts::rels(&links).into_bytes() });
            out.push(Entry { name: format!("xl/worksheets/_rels/sheet{}.xml.rels", n + 1),
                data: parts::rels(&format!("<Relationship Id=\"rId1\" Type=\"{}/drawing\" Target=\"../drawings/drawing{}.xml\"/>", parts::REL, n + 1)).into_bytes() });
            types.push_str(&format!("<Override PartName=\"/xl/drawings/drawing{}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.drawing+xml\"/>", n + 1));
        }
        let pane = if head { "<pane ySplit=\"1\" topLeftCell=\"A2\" activePane=\"bottomLeft\" state=\"frozen\"/><selection pane=\"bottomLeft\" activeCell=\"A2\" sqref=\"A2\"/>" } else { "" };
        out.push(Entry { name: format!("xl/worksheets/sheet{}.xml", n + 1), data: format!("{}<worksheet xmlns=\"{}\" xmlns:r=\"{}\"><sheetPr><pageSetUpPr fitToPage=\"1\"/></sheetPr>\
            <dimension ref=\"A1:{}\"/><sheetViews><sheetView {}workbookViewId=\"0\">{pane}</sheetView></sheetViews><sheetFormatPr defaultRowHeight=\"15\"/><cols>{w}</cols><sheetData>{data}</sheetData>{filter}\
            <pageMargins left=\"0.5\" right=\"0.5\" top=\"0.6\" bottom=\"0.6\" header=\"0.3\" footer=\"0.3\"/><pageSetup paperSize=\"{}\" orientation=\"{}\" fitToHeight=\"0\"/>{drawing}</worksheet>",
            parts::XML, parts::SHEET, parts::REL, name_of(s.rows.len() - 1, cols - 1), if n == 0 { "tabSelected=\"1\" " } else { "" }, if doc.meta.letter { 1 } else { 9 },
            if widths.iter().map(|w| w.min(60.0)).sum::<f64>() > 95.0 || doc.meta.landscape { "landscape" } else { "portrait" }).into_bytes() });
        types.push_str(&format!("<Override PartName=\"/xl/worksheets/sheet{}.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/>", n + 1));
    }
    let names: String = sheets.iter().enumerate().map(|(i, s)| format!("<sheet name=\"{}\" sheetId=\"{}\" r:id=\"rId{}\"/>", esc(&s.name), i + 1, i + 1)).collect();
    let n = sheets.len();
    let mut links: String = (1..=n).map(|i| format!("<Relationship Id=\"rId{i}\" Type=\"{}/worksheet\" Target=\"worksheets/sheet{i}.xml\"/>", parts::REL)).collect::<String>()
        + &format!("<Relationship Id=\"rId{}\" Type=\"{2}/styles\" Target=\"styles.xml\"/><Relationship Id=\"rId{}\" Type=\"{2}/sharedStrings\" Target=\"sharedStrings.xml\"/>", n + 1, n + 2, parts::REL);
    types.push_str("<Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/>\
        <Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/>\
        <Override PartName=\"/xl/sharedStrings.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml\"/>");
    if spilling {
        types.push_str("<Override PartName=\"/xl/metadata.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheetMetadata+xml\"/>");
        links.push_str(&format!("<Relationship Id=\"rId{}\" Type=\"{}/sheetMetadata\" Target=\"metadata.xml\"/>", n + 3, parts::REL));
        out.push(Entry { name: "xl/metadata.xml".into(), data: format!("{}{SPILLS}", parts::XML).into_bytes() });
    }
    let mut all = parts::frame(&types, "xl/workbook.xml", &doc.meta);
    all.push(Entry { name: "xl/workbook.xml".into(), data: format!("{}<workbook xmlns=\"{}\" xmlns:r=\"{}\"><bookViews><workbookView/></bookViews><sheets>{names}</sheets><calcPr calcId=\"191029\" fullCalcOnLoad=\"1\"/></workbook>",
        parts::XML, parts::SHEET, parts::REL).into_bytes() });
    all.push(Entry { name: "xl/_rels/workbook.xml.rels".into(), data: parts::rels(&links).into_bytes() });
    all.push(Entry { name: "xl/styles.xml".into(), data: styles(&looks, accent).into_bytes() });
    all.push(Entry { name: "xl/sharedStrings.xml".into(), data: format!("{}<sst xmlns=\"{}\" uniqueCount=\"{}\">{}</sst>", parts::XML, parts::SHEET, strings.len(),
        strings.iter().map(|s| format!("<si><t xml:space=\"preserve\">{}</t></si>", esc(s))).collect::<String>()).into_bytes() });
    all.extend(out);
    Ok((crate::zip::pack(&all), said.join("\n")))
}

/// A formula Chuck can't work out itself.
const LATER: &str = "(known once it is opened)";

/// What `cm="1"` on a cell points to: its formula may fill several.
const SPILLS: &str = "<metadata xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:xda=\"http://schemas.microsoft.com/office/spreadsheetml/2017/dynamicarray\">\
    <metadataTypes count=\"1\"><metadataType name=\"XLDAPR\" minSupportedVersion=\"120000\" copy=\"1\" pasteAll=\"1\" pasteValues=\"1\" merge=\"1\" splitFirst=\"1\" rowColShift=\"1\" \
    clearFormats=\"1\" clearComments=\"1\" assign=\"1\" coerce=\"1\" cellMeta=\"1\"/></metadataTypes><futureMetadata name=\"XLDAPR\" count=\"1\"><bk><extLst>\
    <ext uri=\"{bdbb8cdc-fa1e-496e-a857-3c3f30c029c3}\"><xda:dynamicArrayProperties fDynamic=\"1\" fCollapsed=\"0\"/></ext></extLst></bk></futureMetadata>\
    <cellMetadata count=\"1\"><bk><rc t=\"1\" v=\"0\"/></bk></cellMetadata></metadata>";

fn style(looks: &mut Vec<Look>, l: Look) -> usize {
    looks.iter().position(|x| *x == l).unwrap_or_else(|| {
        looks.push(l);
        looks.len() - 1
    })
}

fn styles(looks: &[Look], accent: &str) -> String {
    let mut formats: Vec<&str> = Vec::new();
    let xfs: String = looks.iter().map(|l| {
        let id = if l.format.is_empty() { 0 } else {
            164 + formats.iter().position(|f| *f == l.format).unwrap_or_else(|| {
                formats.push(&l.format);
                formats.len() - 1
            })
        };
        let align = format!("<alignment vertical=\"{}\"{}{}/>", if l.wrap { "top" } else { "center" }, if l.wrap { " wrapText=\"1\"" } else { "" }, if l.right { " horizontal=\"right\"" } else if l.air { " horizontal=\"left\" indent=\"1\"" } else if l.left { " horizontal=\"left\"" } else { "" });
        format!("<xf numFmtId=\"{id}\" fontId=\"{}\" fillId=\"{}\" borderId=\"{}\" xfId=\"0\" applyNumberFormat=\"1\" applyFont=\"1\" applyFill=\"1\" applyBorder=\"1\" applyAlignment=\"1\">{align}</xf>",
            if l.head { 2 } else if l.bold { 1 } else { 0 }, if l.head { 2 } else { 0 }, if l.total { 1 } else { 0 })
    }).collect();
    let nf: String = formats.iter().enumerate().map(|(i, f)| format!("<numFmt numFmtId=\"{}\" formatCode=\"{}\"/>", 164 + i, esc(f))).collect();
    let font = |b: bool, c: &str| format!("<font>{}<sz val=\"11\"/><color rgb=\"FF{c}\"/><name val=\"Calibri\"/><family val=\"2\"/></font>", if b { "<b/>" } else { "" });
    format!("{}<styleSheet xmlns=\"{}\">{}<fonts count=\"3\">{}{}{}</fonts><fills count=\"3\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill>\
        <fill><patternFill patternType=\"solid\"><fgColor rgb=\"FF{accent}\"/><bgColor indexed=\"64\"/></patternFill></fill></fills>\
        <borders count=\"2\"><border><left/><right/><top/><bottom/><diagonal/></border><border><left/><right/><top style=\"thin\"><color rgb=\"FF{accent}\"/></top><bottom/><diagonal/></border></borders>\
        <cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs><cellXfs count=\"{}\">{xfs}</cellXfs>\
        <cellStyles count=\"1\"><cellStyle name=\"Normal\" xfId=\"0\" builtinId=\"0\"/></cellStyles></styleSheet>", parts::XML, parts::SHEET,
        if nf.is_empty() { String::new() } else { format!("<numFmts count=\"{}\">{nf}</numFmts>", formats.len()) },
        font(false, "000000"), font(true, "000000"), font(true, crate::ink_on(accent)), looks.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_charts_series_can_be_the_rows() {
        let (b, said) = make("# S\ncat,Sep,Oct\nRent,850,850\nFood,120,300\nTotal,=SUM(B2:B3),=SUM(C2:C3)\nchart: stacked | Per month | A1:C3 | rows\n").unwrap();
        let f = crate::zip::unpack(&b).unwrap();
        let x = String::from_utf8(f.iter().find(|e| e.name == "xl/charts/chart1.xml").unwrap().data.clone()).unwrap();
        assert!(x.contains("<c:f>'S'!$A$2</c:f>") && x.contains("<c:f>'S'!$B$2:$C$2</c:f>") && x.contains("<c:f>'S'!$B$1:$C$1</c:f>"), "{x}");
        assert!(x.matches("<c:ser>").count() == 2 && said.contains("Total"), "{said}");
        // more series than colours that can be told apart: said, not silently dropped
        let many = "# S\ncat,A\n".to_string() + &(0..11).map(|i| format!("c{i},{}\n", i + 10)).collect::<String>() + "chart: stacked | Many | A1:B12 | rows\n";
        let said = make(&many).unwrap().1;
        assert!(said.contains("shows the first 8 of 11 rows"), "{said}");
    }

    #[test]
    fn rows_become_a_workbook_that_adds_up() {
        let (b, said) = make("# Spend\ndate,item,amount\n2026-11-02,Hosting,€49.00\n2026-11-20,\"Support, extra\",\"€1,150.00\"\nTotal,,=SUM(C2:C3)\nShare,,=ROUND(C2/C4,3)\nchart: column | Spend | B1:C3\n\n# Phones\nname;no\nAna;+381 64\n").unwrap();
        assert!(said.contains("   4  Total |  | €1,199.00 [=SUM(C2:C3)]") && said.contains("Support, extra | €1,150.00") && said.contains("Phones (A1:B2)"), "{said}");
        let e = crate::zip::unpack(&b).unwrap();
        let get = |n: &str| String::from_utf8(e.iter().find(|x| x.name == n).unwrap_or_else(|| panic!("{n}")).data.clone()).unwrap();
        let s = get("xl/worksheets/sheet1.xml");
        assert!(s.contains("<f>SUM(C2:C3)</f><v>1199</v>") && s.contains("<drawing r:id"), "{s}");
        assert!(get("xl/charts/chart1.xml").contains("<c:f>'Spend'!$C$2:$C$3</c:f>"));
        assert!(get("xl/worksheets/sheet2.xml").contains("t=\"s\""), "a phone number stays words");
        // formulas with commas, unquoted; a decimal comma; a Markdown table
        let (_, said) = make("a,b\n1,=IF(A2>0,\"yes, it is\",0)\n").unwrap();
        assert!(said.contains("yes, it is"), "{said}");
        let (_, said) = make("dan;iznos\n03.11.2026;84,20\n09.11.2026;1.023,90\nUkupno;=SUM(B2:B3)\n").unwrap();
        assert!(said.contains("03.11.2026 | 84.20") && said.contains("1,108.10 [=SUM(B2:B3)]"), "{said}");
        let (_, said) = make("| k | v |\n|---|---|\n| **a** | 5% |\n").unwrap();
        assert!(said.contains("   2  a | 5%"), "{said}");
        let (_, said) = make("# P\nd,a\n1,€10.00\n2,€30.00\nTotal,=SUM(B2:B3)\n# S\nk,amount,share,each,n\nx,=P!B2,=B2/P!B4,=P!B4/12,=COUNT(P!B2:B3)\ny,=P!B3,=P!B3/P!B4,=B3/3 {0.000},=B3*2\n").unwrap();
        assert!(said.contains("x | €10.00 [=P!B2] | 25.0% [=B2/P!B4] | €3.33 [=P!B4/12] | 2 [=COUNT(P!B2:B3)]") && said.contains("| 10.000 [=B3/3 {0.000}] | €60.00 [=B3*2]"), "{said}");
        assert!(make("").is_err() && make("chart: bar").is_err());
    }
}
