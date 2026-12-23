//! What a log is made of. A million lines of one are a dozen kinds of lines:
//! each is shown once, with how many there are and from when to when. The one
//! line that says why is as easy to see as the half million that followed it.

use std::collections::HashMap;
use std::sync::OnceLock;

/// So many lines say whether this is a log.
const FIRST: usize = 400;
/// Fewer lines than this are read as they are.
const FEW: usize = 300;
/// Lines that differ in more than their numbers, before they are put together.
const SHAPES: usize = 3000;
const KINDS: usize = 300;

/// Lines that are the same but for their numbers.
struct Shape {
    n: usize,
    answer: u8,
    /// (the line's number, the line): the first and the last there was.
    first: (usize, String),
    last: (usize, String),
    /// Its numbers in order: what each always is, or None once it wasn't.
    fixed: Vec<Option<String>>,
    /// The places of those that never changed yet: the only ones to look at.
    left: Vec<usize>,
}

struct Kind {
    n: usize,
    answer: u8,
    first: (usize, String),
    last: (usize, String),
    words: Vec<String>,
}

/// Lines are given one after the other; what they were is asked at the end.
#[derive(Default)]
pub struct Kinds {
    lines: usize,
    dated: usize,
    shapes: HashMap<u64, Shape>,
    kinds: Vec<Kind>,
    /// Of too many kinds to tell.
    others: usize,
    /// (kept from line to line)
    runs: Vec<(usize, usize)>,
}

fn when(line: &str) -> Option<&str> {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    let r = R.get_or_init(|| regex::Regex::new(concat!(r"\d{4}[-/]\d\d[-/]\d\d[T _]\d\d:\d\d(?::\d\d)?(?:[.,]\d+)?(?:Z|[+-]\d\d:?\d\d\b)?",
        r"|\b(?:Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)[a-z]* +\d{1,2},?(?: \d{4})? \d\d:\d\d:\d\d(?:\.\d+)?",
        r"|\b\d{1,2}[/ ](?:Jan|Feb|Mar|Apr|May|Jun|Jul|Aug|Sep|Oct|Nov|Dec)[a-z]*[/ ]\d{4}[: ]\d\d:\d\d(?::\d\d)?(?: [+-]\d{4})?|\b\d\d:\d\d:\d\d(?:[.,]\d+)?|^\[ *\d+\.\d{3,}\]")).expect("a fixed pattern"));
    // (it stands near the beginning, or it is no more than a time somewhere)
    let mut end = line.len().min(120);
    while !line.is_char_boundary(end) {
        end -= 1;
    }
    r.find(&line[..end]).map(|m| m.as_str())
}

/// A line cut where words end; what ends one stays with it.
fn words(line: &str) -> Vec<String> {
    let line: String = line.trim().chars().take(600).collect();
    line.split_inclusive([' ', '\t', ',', ';', '=', '"', '|', '(', ')', '{', '}', '[', ']']).map(String::from).collect()
}

/// Words that tell trouble from the rest.
fn level(w: &str) -> Option<u8> {
    let w = w.trim_matches(|c: char| !c.is_ascii_alphabetic());
    Some(match w.to_ascii_lowercase().as_str() {
        "debug" | "trace" | "verbose" | "finest" => 1,
        "info" | "notice" | "log" => 2,
        "warn" | "warning" => 3,
        "error" | "err" | "severe" => 4,
        "fatal" | "critical" | "crit" | "panic" | "emerg" | "alert" => 5,
        _ => return None,
    })
}

/// One of the same kind? Then what both have in common.
fn both(a: &[String], b: &[String]) -> Option<Vec<String>> {
    if a.len() != b.len() || a.is_empty() {
        return None;
    }
    let (mut same, mut out) = (0, Vec::with_capacity(a.len()));
    for (x, y) in a.iter().zip(b) {
        if x == y {
            same += 1;
            out.push(x.clone());
            continue;
        }
        if level(x) != level(y) {
            return None;
        }
        let end = |w: &str| w.chars().last().filter(|c| !c.is_alphanumeric() && *c != '*' && *c != '#');
        if end(x) != end(y) {
            return None;
        }
        out.push(match end(x) { Some(c) => format!("*{c}"), None => "*".into() });
    }
    (same * 5 >= a.len() * 3).then_some(out)
}

impl Shape {
    /// Its line, with `#` for what wasn't always the same number, and
    /// without the time it was written.
    fn text(&self) -> String {
        let line = &self.first.1;
        let (mut out, mut at) = (String::new(), 0);
        let mut put = |a: usize, b: usize, as_is: bool| {
            // (the time goes, with the brackets it stood in)
            let (from, to) = when(line).map_or((0, 0), |t| { let i = line.find(t).unwrap_or(0); (i, i + t.len()) });
            if a >= from && b <= to && to > 0 {
                return;
            }
            if !as_is {
                out.push('#');
                return;
            }
            let (b1, a1) = (b.min(from).max(a), a.max(to).min(b));
            if to == 0 || b <= from || a >= to { out.push_str(&line[a..b]) } else {
                out.push_str(line[a..b1].trim_end_matches(['[', '(', '<']));
                out.push_str(line[a1..b].trim_start_matches([']', ')', '>', ':', ',']));
            }
        };
        let mut runs = Vec::new();
        walk(line, &mut runs);
        for ((a, b), f) in runs.into_iter().zip(&self.fixed) {
            put(at, a, true);
            put(a, b, f.is_some());
            at = b;
        }
        put(at, line.len(), true);
        out
    }
}

/// Where the words with a number in them are; what the rest is, and what a
/// web server answered (`2` of 200, `5` of 503: not alike).
fn walk(line: &str, runs: &mut Vec<(usize, usize)>) -> (u64, u8) {
    runs.clear();
    let b = line.as_bytes();
    let (mut h, mut i, mut asked, mut answer) = (0xcbf2_9ce4_8422_2325u64, 0, false, 0u8);
    let mut add = |c: u8| h = (h ^ u64::from(c)).wrapping_mul(0x100_0000_01b3);
    while i < b.len() {
        if b[i].is_ascii_alphanumeric() {
            let from = i;
            let mut number = false;
            while i < b.len() && b[i].is_ascii_alphanumeric() {
                number |= b[i].is_ascii_digit();
                i += 1;
            }
            let w = &b[from..i];
            if number {
                runs.push((from, i));
                add(0);
                if asked && answer == 0 && w.len() == 3 && w.iter().all(u8::is_ascii_digit) && (b'1'..=b'5').contains(&w[0]) && matches!(b[from - 1], b' ' | b'=' | b':' | b'"') {
                    answer = w[0];
                    add(answer);
                }
            } else {
                w.iter().for_each(|c| add(*c));
                asked |= matches!(w, b"GET" | b"POST" | b"PUT" | b"PATCH" | b"DELETE" | b"HEAD" | b"OPTIONS" | b"HTTP" | b"status" | b"code");
            }
        } else {
            add(b[i]);
            i += 1;
        }
    }
    (h, answer)
}

impl Kinds {
    /// (`n`: the line's number)
    pub fn add(&mut self, n: usize, line: &str) {
        let line = line.trim_end();
        if line.is_empty() {
            return;
        }
        self.lines += 1;
        if self.lines <= FIRST {
            self.dated += usize::from(when(line).is_some());
        } else if !self.log() {
            return; // (a book, a program: nobody asks)
        }
        // (a line can be a megabyte)
        let mut end = line.len().min(2000);
        while !line.is_char_boundary(end) {
            end -= 1;
        }
        let line = &line[..end];
        let mut at = std::mem::take(&mut self.runs);
        let (key, answer) = walk(line, &mut at);
        match self.shapes.get_mut(&key) {
            Some(s) => {
                s.n += 1;
                s.last.0 = n;
                s.last.1.clear();
                s.last.1.push_str(line);
                let fixed = &mut s.fixed;
                s.left.retain(|k| {
                    let same = at.get(*k).is_some_and(|(a, b)| fixed[*k].as_deref() == Some(&line[*a..*b]));
                    if !same {
                        fixed[*k] = None;
                    }
                    same
                });
            }
            None => {
                self.shapes.insert(key, Shape {
                    n: 1, answer, first: (n, line.into()), last: (n, line.into()),
                    fixed: at.iter().map(|(a, b)| Some(line[*a..*b].to_string())).collect(), left: (0..at.len()).collect(),
                });
                if self.shapes.len() >= SHAPES {
                    self.fold();
                }
            }
        }
        self.runs = at;
    }

    /// Is this a log at all? Most of its first lines say when.
    fn log(&self) -> bool {
        self.dated * 5 >= self.lines.min(FIRST) * 2
    }

    /// What was seen, put together: lines that differ in a name or two are one kind.
    fn fold(&mut self) {
        let mut all: Vec<Shape> = std::mem::take(&mut self.shapes).into_values().collect();
        all.sort_by_key(|s| (std::cmp::Reverse(s.n), s.first.0));
        for s in all {
            let w = words(&s.text());
            match self.kinds.iter().enumerate().filter(|(_, k)| k.answer == s.answer).find_map(|(i, k)| both(&k.words, &w).map(|b| (i, b))) {
                Some((i, b)) => {
                    let k = &mut self.kinds[i];
                    k.n += s.n;
                    k.words = b;
                    if s.first.0 < k.first.0 { k.first = s.first }
                    if s.last.0 > k.last.0 { k.last = s.last }
                }
                None if self.kinds.len() < KINDS => self.kinds.push(Kind { n: s.n, answer: s.answer, first: s.first, last: s.last, words: w }),
                None => self.others += s.n,
            }
        }
    }

    /// What it is made of, the oldest kind first. None: it is no log, or too
    /// short or too motley for this to say more than its lines do.
    pub fn say(mut self) -> Option<String> {
        if self.lines < FEW || !self.log() {
            return None;
        }
        self.fold();
        if self.others * 4 > self.lines || self.kinds.len() * 4 > self.lines {
            return None;
        }
        static BAD: OnceLock<regex::Regex> = OnceLock::new();
        let bad = BAD.get_or_init(|| regex::Regex::new(r"(?i)\b(?:warn\w*|err(?:ors?)?|\w*error|\w*exception|fatal|crit\w*|panic\w*|severe|emerg|fail\w*|denied|refused|time[ds]?[ -]?out|killed|abort\w*|segfault|crash\w*|unreachable|corrupt\w*|out of memory|no space left|traceback|not found)\b").expect("a fixed pattern"));
        let total = self.kinds.len();
        let (mut worse, mut rest): (Vec<Kind>, Vec<Kind>) = self.kinds.drain(..).partition(|k| {
            k.answer == b'5' || bad.is_match(&k.words.concat())
        });
        worse.sort_by_key(|k| std::cmp::Reverse(k.n));
        rest.sort_by_key(|k| std::cmp::Reverse(k.n));
        // of trouble the most frequent and the rare; of the rest a few of each: one line can say why
        let pick = |v: Vec<Kind>, most: usize, rare: usize| -> Vec<Kind> {
            let n = v.len();
            v.into_iter().enumerate().filter(|(i, _)| *i < most || *i + rare >= n).map(|x| x.1).collect()
        };
        let mut show = pick(worse, 10, 5);
        show.extend(pick(rest, 5, 5));
        show.sort_by_key(|k| k.first.0);
        let told: usize = show.iter().map(|k| k.n).sum();
        let mut out = format!("[its {} lines are of {total} kind{} (`#`: a number, `*`: something that differs), in the order they began:\n", self.lines, if total == 1 { "" } else { "s" });
        for k in &show {
            let text = k.words.concat();
            let mut short: String = text.trim().chars().take(230).collect();
            if short.len() < text.trim().len() { short.push('…') }
            let (a, b) = (when(&k.first.1), when(&k.last.1));
            let time = match (a, b) { (Some(a), Some(b)) if a != b => format!(", {a} … {b}"), (Some(a), _) => format!(", {a}"), _ => String::new() };
            let lines = if k.n == 1 { format!("line {}", k.first.0) } else { format!("lines {}–{}", k.first.0, k.last.0) };
            out += &format!("{:>8} × {short}  ({lines}{time})\n", k.n);
        }
        if total > show.len() || self.others > 0 {
            let n = total - show.len();
            out += &format!("         … and {} lines of {}\n", self.lines.saturating_sub(told), if n == 0 { "other kinds".into() } else { format!("{n} more kinds") });
        }
        out.push(']');
        Some(out)
    }
}

/// The same of a text.
pub fn of(text: &str) -> Option<String> {
    let mut k = Kinds::default();
    text.lines().enumerate().for_each(|(i, l)| k.add(i + 1, l));
    k.say()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_log_says_what_it_is_made_of() {
        let mut t = String::new();
        for i in 0..5000 {
            let at = format!("2026-12-22T{:02}:{:02}:{:02}.{:03}Z", i / 3600, i / 60 % 60, i % 60, i * 7 % 1000);
            t += &match i {
                40 => format!("{at} INFO  process started, version 4.2.0\n"),
                3000..=3049 if i % 5 == 0 => format!("{at} WARN  db.pool connection not returned (in use {}/50) at ReportJob.run(report.js:88)\n", i - 2999),
                3100.. => format!("{at} ERROR http GET /{} 500 30001ms Error: timeout acquiring a connection\n", ["login", "cart", "items"][i % 3]),
                _ => format!("{at} INFO  http GET /{} 200 {}ms user={}\n", ["login", "cart", "items"][i % 3], i % 90, i * 31 % 977),
            };
        }
        let k = of(&t).unwrap();
        assert!(k.contains("3089 × INFO  http GET * 200 # user=#  (lines 1–3100, 2026-12-22T00:00:00.000Z … 2026-12-22T00:51:39"), "{k}");
        assert!(k.contains("       1 × INFO  process started, version 4.2.0  (line 41, "), "{k}");
        assert!(k.contains("      10 × WARN  db.pool connection not returned (in use #/50) at ReportJob.run(report.js:88)"), "{k}");
        assert!(k.contains("    1900 × ERROR http GET * 500 30001ms Error: timeout acquiring a connection  (lines 3101–5000"), "{k}");
        assert!(k.contains("of 4 kinds") && k.lines().count() == 6, "{k}");
    }

    #[test]
    fn other_logs_and_what_is_none() {
        // a web server's, the system's, one in JSON
        let web: String = (0..900).map(|i| format!("10.0.{}.{} - - [23/Dec/2026:10:{:02}:{:02} +0000] \"GET /p/{} HTTP/1.1\" {} {}\n", i % 7, i % 250, i / 60, i % 60, i, if i > 850 { 502 } else { 200 }, i * 13)).collect();
        let k = of(&web).unwrap();
        assert!(k.contains("of 2 kinds") && k.contains("      49 × ") && k.contains("23/Dec/2026:10:14:11 +0000"), "{k}");
        let sys: String = (0..600).map(|i| if i == 300 { "Dec 23 10:05:00 box kernel: Out of memory: Killed process 812 (java)\n".into() } else { format!("Dec 23 10:{:02}:{:02} box systemd[1]: Started Session {} of user anna.\n", i / 60, i % 60, i) }).collect();
        let k = of(&sys).unwrap();
        assert!(k.contains("1 × box kernel: Out of memory: Killed process 812 (java)  (line 301, Dec 23 10:05:00)"), "{k}");
        let json: String = (0..600).map(|i| format!("{{\"time\":\"2026-12-23T10:{:02}:{:02}Z\",\"level\":\"{}\",\"msg\":\"job {} done\"}}\n", i / 60, i % 60, if i % 200 == 7 { "error" } else { "info" }, i)).collect();
        let k = of(&json).unwrap();
        assert!(k.contains("       3 × ") && k.contains("     597 × "), "{k}");
        // a table, a program, a short one
        let table: String = (0..900).map(|i| format!("{i};Name {i};{}\n", i * 3)).collect();
        assert!(of(&table).is_none() && of(&"let x = 1;\nfoo(bar);\n".repeat(400)).is_none() && of(&web.lines().take(100).collect::<Vec<_>>().join("\n")).is_none());
        // names without end: still one kind, and all of its lines are counted
        let names: String = (0..9000).map(|i| format!("2026-12-23 10:00:00 INFO user {} logged in from the web\n", (0..6).map(|k| (b'a' + ((i >> (k * 2)) % 4 + k * 4) as u8) as char).collect::<String>())).collect();
        let k = of(&names).unwrap();
        assert!(k.contains("9000 × INFO user * logged in from the web"), "{k}");
    }
}
