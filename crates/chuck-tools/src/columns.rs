//! What is in a table's columns, looked at to its last row: the days it
//! covers, how big its numbers are, and what doesn't belong. `n/a` in line
//! 102 and a 999999 in line 352 are what makes a sum wrong, and nobody sees
//! them by reading the first page.

use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};

/// Fewer rows than this are seen at a glance.
const FEW: usize = 20;
/// The most rows looked at.
const MOST: usize = 2_000_000;

/// What stands between the fields: what the first line has most of.
pub fn separator(first: &str) -> Option<char> {
    let mut quoted = false;
    let bare: String = first.chars().filter(|c| { quoted ^= *c == '"'; !quoted }).collect();
    [',', ';', '\t', '|'].into_iter().max_by_key(|c| bare.matches(*c).count()).filter(|c| bare.contains(*c))
}

/// Each row's fields, with the line it begins in; a quoted field may hold line breaks.
fn rows(text: &str, sep: char, mut each: impl FnMut(usize, &[String]) -> bool) {
    let mut row: Vec<String> = vec![String::new()];
    let (mut line, mut from, mut quoted, mut chars) = (1, 1, false, text.chars().peekable());
    // (kept from row to row)
    let mut n = 0;
    let mut end = |row: &mut Vec<String>, n: &mut usize, from: usize| -> bool {
        let go = (*n == 0 && row[0].trim().is_empty()) || each(from, &row[..=*n]);
        row.iter_mut().for_each(String::clear);
        *n = 0;
        go
    };
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                chars.next();
                row[n].push('"');
            }
            '"' if quoted || row[n].trim().is_empty() => quoted = !quoted,
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' if !quoted => {
                line += 1;
                if !end(&mut row, &mut n, from) {
                    return;
                }
                from = line;
            }
            c if c == sep && !quoted => {
                n += 1;
                if row.len() <= n {
                    row.push(String::new());
                }
            }
            c => {
                line += usize::from(c == '\n');
                row[n].push(c);
            }
        }
    }
    end(&mut row, &mut n, from);
}

/// `2026-07-20`, `20.7.2026`, `07/20/2026 08:15` as a number that sorts
/// (`us`: the month first).
fn day(s: &str, us: bool) -> Option<u32> {
    let d = s.trim().split([' ', 'T']).next()?;
    let sep = d.chars().find(|c| !c.is_ascii_digit())?;
    if !matches!(sep, '-' | '.' | '/') {
        return None;
    }
    let p: Vec<&str> = d.split(sep).collect();
    let [a, b, c] = p[..] else { return None };
    if p.iter().any(|x| x.is_empty() || !x.bytes().all(|b| b.is_ascii_digit())) {
        return None;
    }
    let (y, m, d) = if a.len() == 4 { (a, b, c) } else if c.len() == 4 { if us { (c, a, b) } else { (c, b, a) } } else { return None };
    let (y, m, d): (u32, u32, u32) = (y.parse().ok()?, m.parse().ok()?, d.parse().ok()?);
    ((1000..3000).contains(&y) && (1..=12).contains(&m) && (1..=31).contains(&d)).then_some(y * 10_000 + m * 100 + d)
}

/// The first and the last day (as a number, as written), their order, and how often each is there.
#[derive(Default)]
struct Days {
    n: usize,
    first: Option<(u32, String)>,
    last: Option<(u32, String)>,
    before: u32,
    back: usize,
    seen: HashMap<u32, u32>,
}

impl Days {
    fn add(&mut self, d: u32, v: &str) {
        self.n += 1;
        if self.first.as_ref().is_none_or(|f| d < f.0) { self.first = Some((d, v.into())) }
        if self.last.as_ref().is_none_or(|f| d > f.0) { self.last = Some((d, v.into())) }
        self.back += usize::from(d < self.before);
        self.before = d;
        *self.seen.entry(d).or_default() += 1;
    }
}

#[derive(Default)]
struct Column {
    full: usize,
    empty: (usize, Vec<usize>),
    /// As a decimal point has it, and as a decimal comma has it.
    numbers: [Vec<(f64, u32)>; 2],
    /// Read as day-month, and as month-day.
    days: [Days; 2],
    /// What is neither, by what it says: how many, the first lines.
    words: HashMap<String, (usize, Vec<usize>)>,
    too_many: bool,
}

const LISTED: usize = 4;

fn places(n: usize, lines: &[usize]) -> String {
    let l: Vec<String> = lines.iter().map(usize::to_string).collect();
    format!("line{} {}{}", if n == 1 { "" } else { "s" }, l.join(", "), if n > lines.len() { ", …" } else { "" })
}

impl Column {
    fn add(&mut self, line: usize, v: &str) {
        let v = v.trim();
        if v.is_empty() {
            self.empty.0 += 1;
            if self.empty.1.len() < LISTED { self.empty.1.push(line) }
            return;
        }
        self.full += 1;
        let mut any = false;
        for (i, days) in self.days.iter_mut().enumerate() {
            if let Some(d) = day(v, i == 1) {
                days.add(d, v);
                any = true;
            }
        }
        if any {
            return;
        }
        for (i, n) in self.numbers.iter_mut().enumerate() {
            if let Some(x) = chuck_office::num::parse(v, i == 1) {
                n.push((x.value, line as u32));
                any = true;
            }
        }
        if !any {
            if self.words.len() < 5000 || self.words.contains_key(v) {
                let w = self.words.entry(v.chars().take(60).collect()).or_default();
                w.0 += 1;
                if w.1.len() < LISTED { w.1.push(line) }
            } else {
                self.too_many = true;
            }
        }
    }

    fn odd(&self, what: &str) -> String {
        let n: usize = self.words.values().map(|w| w.0).sum();
        if n == 0 {
            return String::new();
        }
        let mut w: Vec<_> = self.words.iter().collect();
        w.sort_by_key(|(_, (n, l))| (std::cmp::Reverse(*n), l.first().copied()));
        let each: Vec<String> = w.iter().take(3).map(|(t, (n, l))| format!("\"{t}\" ({})", places(*n, l))).collect();
        format!("; {n} {what}: {}{}", each.join(", "), if w.len() > 3 { ", …" } else { "" })
    }

    fn say(mut self) -> String {
        let numbers = self.numbers[0].len().max(self.numbers[1].len());
        let empty = if self.empty.0 == 0 { String::new() } else { format!("; empty in {} ({})", self.empty.0, places(self.empty.0, &self.empty.1)) };
        let us = self.days[1].n > self.days[0].n;
        let odd_days = self.odd("no day");
        let of = std::mem::take(&mut self.days[usize::from(us)]);
        let days = of.n;
        if self.full == 0 {
            return "empty".into();
        }
        if days * 5 >= self.full * 4 {
            let (Some(a), Some(b)) = (&of.first, &of.last) else { return String::new() };
            let mut twice: Vec<(&u32, &u32)> = of.seen.iter().filter(|(_, n)| **n > 1).collect();
            twice.sort();
            // (a day that comes back only now and then is worth a word; in a list of sales each does)
            let twice = if twice.is_empty() || twice.len() * 20 > of.seen.len() { String::new() } else {
                format!("; more than once: {}{}", twice.iter().take(LISTED).map(|(d, _)| format!("{:04}-{:02}-{:02}", *d / 10_000, *d / 100 % 100, *d % 100)).collect::<Vec<_>>().join(", "), if twice.len() > LISTED { ", …" } else { "" })
            };
            // (one that stands where it doesn't belong)
            let order = if of.back > 0 && of.back * 20 <= days { format!("; {} out of order", of.back) } else { String::new() };
            let us = if us { ", the month first" } else { "" };
            return format!("days {} … {}{us}{twice}{order}{}{empty}", a.1, b.1, odd_days);
        }
        if numbers * 5 >= self.full * 4 {
            let comma = self.numbers[1].len() > self.numbers[0].len();
            let mut v = std::mem::take(&mut self.numbers[usize::from(comma)]);
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            let at = |p: f64| v[((v.len() - 1) as f64 * p) as usize].0;
            let (low, mid, high) = (at(0.25), at(0.5), at(0.75));
            // far off: many times the width of the middle half away from it
            let wide = (high - low).max(mid.abs() * 0.05).max(f64::MIN_POSITIVE) * 25.0;
            let far: Vec<&(f64, u32)> = v.iter().filter(|x| x.0 < low - wide || x.0 > high + wide).collect();
            let show = |x: f64| { let t = format!("{x:.2}"); t.strip_suffix(".00").map(String::from).unwrap_or(t) };
            let far = if far.is_empty() || far.len() * 50 > v.len() { String::new() } else {
                format!("; far off the others: {}{}", far.iter().take(LISTED).map(|x| format!("{} (line {})", show(x.0), x.1)).collect::<Vec<_>>().join(", "), if far.len() > LISTED { ", …" } else { "" })
            };
            // (a number the other way round, like 1.250 among 12,5: read as it is meant?)
            return format!("numbers{} {} … {}, middle {}{far}{}{empty}", if comma { " (decimal comma)" } else { "" }, show(v[0].0), show(v[v.len() - 1].0), show(mid), self.odd("no number"));
        }
        let kinds = self.words.len();
        let mixed = if numbers > 0 && numbers * 20 < self.full { format!("; {numbers} numbers among them") } else { String::new() };
        if !self.too_many && kinds <= 8 && numbers == 0 && days == 0 {
            let mut w: Vec<_> = self.words.into_iter().collect();
            w.sort_by_key(|(t, (n, _))| (std::cmp::Reverse(*n), t.clone()));
            return format!("{}{empty}", w.iter().map(|(t, (n, _))| format!("{t} ×{n}")).collect::<Vec<_>>().join(", "));
        }
        format!("text, {}{} different{mixed}{empty}", if self.too_many { "over " } else { "" }, kinds + numbers.min(self.full))
    }
}

/// The rows of one table as they come, and what they were at the end.
#[derive(Default)]
struct Table {
    names: Option<Vec<String>>,
    cols: Vec<Column>,
    n: usize,
    whole: HashSet<u64>,
    again: (usize, Vec<usize>),
}

impl Table {
    /// (`letters`: a sheet's columns go by their letter as well)
    fn add(&mut self, line: usize, r: &[String], letters: bool) {
        if self.names.is_none() {
            // (names are words; a table without them begins with a row like the others)
            let digits = |c: &str| c.chars().filter(char::is_ascii_digit).count();
            let head = r.iter().all(|c| digits(c) == 0 || digits(c) * 2 < c.chars().filter(|c| c.is_alphanumeric()).count() || c.trim().len() == 4 && digits(c) == 4) && r.iter().any(|c| c.contains(char::is_alphabetic));
            // (a sheet may begin with its title, and an empty row)
            if letters && line < 8 && r.iter().filter(|c| !c.trim().is_empty()).count() * 2 <= r.len() && r.len() > 1 {
                return;
            }
            self.names = Some(r.iter().enumerate().map(|(i, c)| {
                let own = head && !c.trim().is_empty();
                let name = if own { c.trim().trim_start_matches('\u{feff}').chars().take(40).collect::<String>() } else { String::new() };
                match (letters, own) {
                    (true, true) => format!("{} ({name})", letter(i)),
                    (true, false) => letter(i),
                    (false, true) => name,
                    (false, false) => format!("column {}", i + 1),
                }
            }).collect());
            self.cols.resize_with(r.len().min(40), Column::default);
            if head {
                return;
            }
        }
        if r.iter().all(|c| c.trim().is_empty()) {
            return;
        }
        self.n += 1;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        r.hash(&mut h);
        if !self.whole.insert(h.finish()) {
            self.again.0 += 1;
            if self.again.1.len() < LISTED { self.again.1.push(line) }
        }
        for (c, v) in self.cols.iter_mut().zip(r) {
            c.add(line, v);
        }
    }

    fn say(self, of: &str) -> Option<String> {
        if self.n < FEW || self.cols.len() < 2 {
            return None;
        }
        let mut out = format!("[all {} rows{of} looked at, column by column{}:\n", self.n, if self.again.0 > 0 { format!("; {} say exactly what an earlier one says ({})", self.again.0, places(self.again.0, &self.again.1)) } else { String::new() });
        for (c, name) in self.cols.into_iter().zip(self.names.unwrap_or_default()) {
            out += &format!("  {name}: {}\n", c.say());
        }
        out.push_str("]\n");
        Some(out)
    }
}

/// 0 -> A, 27 -> AB
fn letter(i: usize) -> String {
    let own = (b'A' + (i % 26) as u8) as char;
    if i < 26 { own.to_string() } else { letter(i / 26 - 1) + &own.to_string() }
}

/// A line for each column, when the table is long enough to need it.
pub fn of(text: &str) -> Option<String> {
    let sep = separator(text.lines().find(|l| !l.trim().is_empty())?)?;
    let mut t = Table::default();
    rows(text, sep, |line, r| {
        t.add(line, r, false);
        t.n < MOST
    });
    t.say("")
}

/// The same of the sheets of a workbook, as they are read (`# name`, then its
/// rows, each with its number in front).
pub fn of_sheets(text: &str) -> Option<String> {
    let (mut out, mut name, mut t) = (String::new(), String::new(), Table::default());
    let mut end = |t: &mut Table, name: &str| out.push_str(&std::mem::take(t).say(&if name.is_empty() { String::new() } else { format!(" of \"{name}\"") }).unwrap_or_default());
    for l in text.lines() {
        if let Some(h) = l.strip_prefix("# ") {
            end(&mut t, &name);
            name = h.rsplit_once(" (").map_or(h, |x| x.0).to_string();
        } else if let Some(r) = l.strip_prefix("| ").and_then(|l| l.strip_suffix(" |")) {
            let mut c = r.split(" | ");
            let Some(n) = c.next().and_then(|n| n.trim().parse::<usize>().ok()) else { continue };
            let r: Vec<String> = c.map(|c| c.trim().replace("\\|", "|")).collect();
            t.add(n, &r, true);
        }
    }
    end(&mut t, &name);
    (!out.is_empty()).then(|| out.replace("(line ", "(row ").replace("(lines ", "(rows "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_does_not_belong_is_said() {
        let mut t = String::from("date,kwh,room,note\n");
        for i in 0..200 {
            let d = format!("2026-{:02}-{:02}", i / 28 + 1, i % 28 + 1);
            t += &match i {
                100 => format!("{d},n/a,attic,\"a, b\"\n"),
                101 => format!("{d},,attic,\"two\nlines\"\n"),
                _ => format!("{d},{}.5,{},x{i}\n", i % 17, ["attic", "cellar"][i % 2]),
            };
        }
        t += "2026-04-05,999999,cellar,z\n2026-01-01,0.5,attic,x0\n";
        let c = of(&t).unwrap();
        assert!(c.starts_with("[all 202 rows looked at, column by column; 1 say exactly what an earlier one says (line 204):\n"), "{c}");
        assert!(c.contains("  date: days 2026-01-01 … 2026-08-04; more than once: 2026-01-01, 2026-04-05; 2 out of order\n"), "{c}");
        assert!(c.contains("  kwh: numbers 0.50 … 999999, middle 8.50; far off the others: 999999 (line 203); 1 no number: \"n/a\" (line 102); empty in 1 (line 103)\n"), "{c}");
        assert!(c.contains("  room: attic ×") && c.contains("  note: text, 201 different"), "{c}");
    }

    #[test]
    fn a_workbook_is_looked_at_too() {
        let d = std::env::temp_dir().join(format!("chuck-columns-{}.xlsx", std::process::id()));
        let mut t = String::from("# Sales\nDay,Shop,Euro\n");
        for i in 0..60 {
            t += &format!("2026-01-{:02},{},{}\n", i % 30 + 1, ["Split", "Zadar"][i % 2], if i == 40 { "?".into() } else { (i * 3).to_string() });
        }
        chuck_office::write(&d, &format!("{t}\n# Small\nA,B\n1,2\n")).unwrap();
        let read = chuck_office::say(&d).unwrap().unwrap();
        let c = of_sheets(&read).unwrap();
        assert!(c.starts_with("[all 60 rows of \"Sales\" looked at") && c.contains("  B (Shop): Split ×30, Zadar ×30\n") && c.contains("  C (Euro): numbers 0 … 177, middle ") && c.contains("1 no number: \"?\" (row 42)") && !c.contains("Small"), "{read}\n{c}");
        assert_eq!((letter(0), letter(25), letter(26), letter(701)), ("A".into(), "Z".into(), "AA".into(), "ZZ".into()));
        std::fs::remove_file(d).ok();
    }

    #[test]
    fn as_they_are_written_elsewhere() {
        let mut t = String::from("Datum;Zählerstand kWh;Betrag\n");
        for i in 0..40 {
            t += &format!("{:02}.{:02}.2026;18.{:03},{};{} €\n", i % 28 + 1, i / 28 + 1, 100 + i * 7, i % 10, i * 3);
        }
        let c = of(&t).unwrap();
        assert!(c.contains("  Datum: days 01.01.2026 … 12.02.2026\n") && c.contains("  Zählerstand kWh: numbers (decimal comma) 18100 … 18373.90, middle ") && c.contains("  Betrag: numbers 0 … 117, middle"), "{c}");
        // the American way, without names, tabs
        let t: String = (0..30).map(|i| format!("01/{:02}/2026\tA{i}\t{}\n", i + 1, i)).collect();
        let c = of(&t).unwrap();
        assert!(c.contains("  column 1: days 01/01/2026 … 01/30/2026, the month first\n") && c.contains("  column 2: text, 30 different\n"), "{c}");
        // a phone list, a short one, no table
        let t: String = (0..30).map(|i| format!("Ana {i},+385 91 000 {:04}\n", i)).collect();
        assert!(of(&t).unwrap().contains("column 2: text"));
        assert!(of("a,b\n1,2\n").is_none() && of(&"no table here\n".repeat(40)).is_none());
    }
}
