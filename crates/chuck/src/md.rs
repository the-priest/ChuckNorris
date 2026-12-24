//! Markdown as a terminal can show it: bold is bold, a table has columns, a
//! long line breaks between words. It comes in whole lines, as they are
//! written; a table is shown when its last row is there.

use crate::edit::width;
use chuck_core::{escapes, tags};
use regex::Regex;
use std::sync::LazyLock;

pub struct Md {
    /// The marks that end the code it is in.
    fence: Option<String>,
    table: Vec<String>,
    /// A formula of several lines, and the marks that end it.
    formula: Option<(String, &'static str)>,
    wide: usize,
}

/// A formula alone on its lines.
fn alone(tex: &str) -> String {
    chuck_core::tex::lines(&chuck_core::tex::read(tex)).iter().map(|l| format!("    {}", paint(LEAN, l))).collect::<Vec<_>>().join("\n")
}

const BOLD: &str = "1";
const LEAN: &str = "3";
const CODE: &str = "38;5;110";
const HEAD: &str = "1;38;5;141";
const DIM: &str = "38;5;245";
const GONE: &str = "9;38;5;245";

static MARKED: LazyLock<Regex> = LazyLock::new(|| Regex::new(concat!(
    r"``(?P<codes>.+?)``|`(?P<code>[^`]+)`",
    r"|!?\[(?P<name>(?:[^\[\]\n]|\[[^\[\]\n]*\])*)\]\(<?(?P<to>[^)\s>]+)>?(?:\s+[^)]*)?\)|<(?P<link>https?://[^>\s]+)>|(?P<bare>https?://[^\s<>()\x22`]*[^\s<>()\x22.,;:!?'*_`])",
    r"|\*\*\*(?P<both>[^*\s](?:[^*]*?[^*\s])?)\*\*\*|\*\*(?P<bold>\S(?:.*?\S)??)\*\*|__(?P<bold_>\S(?:.*?\S)??)__",
    r"|\*(?P<lean>[^\s*](?:[^*]*[^\s*])?)\*|_(?P<lean_>[^\s_](?:[^_]*[^\s_])?)_|~~(?P<gone>[^\s~](?:[^~]*[^\s~])?)~~")).unwrap());
static ITEM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(\s*)([-*+]|\d{1,3}[.)])\s+(?:\[([ xX])\]\s+)?(.*)$").unwrap());
static RULE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*(?:(?:-\s*){3,}|(?:\*\s*){3,}|(?:_\s*){3,}|={3,}\s*)$").unwrap());
static UNDER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*\|?\s*:?-{1,}:?\s*(?:\|\s*:?-{1,}:?\s*)*\|?\s*$").unwrap());

fn paint(code: &str, s: &str) -> String {
    if code.is_empty() || s.is_empty() { s.to_string() } else { format!("\x1b[{code}m{s}\x1b[0m") }
}

fn both(a: &str, b: &str) -> String {
    [a, b].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(";")
}

/// The marks of a line taken out, and what they stand for: (words, how they look).
fn spans(s: &str, look: &str, out: &mut Vec<(String, String)>) {
    let (mut at, mut from) = (0, 0);
    while let Some(c) = MARKED.captures_at(s, from) {
        let m = c.get(0).unwrap();
        let is = |name: &str| c.name(name).map(|m| m.as_str());
        let within = |edge: Option<char>, of: &[char]| edge.is_some_and(|e| e.is_alphanumeric() || of.contains(&e));
        let alone = |of: &[char]| !within(s[..m.start()].chars().next_back(), of) && !within(s[m.end()..].chars().next(), of);
        let (words, how) = if let Some(code) = is("codes").or(is("code")) {
            (code.trim(), CODE)
        } else if let Some(b) = is("both") {
            (b, "1;3")
        } else if let Some(b) = is("bold") {
            (b, BOLD)
        } else if let Some(b) = is("bold_").filter(|b| alone(&['_', '/']) && !tags::dunder(b)) {
            (b, BOLD)
        // (2*3*4 is a sum, and snake_case_name one word)
        } else if let Some(i) = is("lean").filter(|_| alone(&['*'])).or(is("lean_").filter(|_| alone(&['_', '/']))) {
            (i, LEAN)
        } else if let Some(g) = is("gone") {
            (g, GONE)
        } else if let Some(u) = is("to") {
            let name = is("name").unwrap_or_default();
            out.push((s[at..m.start()].to_string(), look.to_string()));
            if name.is_empty() || name == u || u.trim_end_matches('/').ends_with(name) && name.contains('.') {
                out.push((u.to_string(), both(look, "4")));
            } else {
                spans(name, look, out);
                out.push((format!(" ({u})"), both(look, DIM)));
            }
            (at, from) = (m.end(), m.end());
            continue;
        } else if let Some(u) = is("link").or(is("bare")) {
            (u, "4")
        } else {
            // (no mark: what stands within it may have some)
            from = m.start() + m.as_str().bytes().take_while(|b| Some(b) == m.as_str().as_bytes().first()).count();
            continue;
        };
        out.push((s[at..m.start()].to_string(), look.to_string()));
        if how == CODE || how == "4" {
            out.push((words.to_string(), both(look, how)));
        } else {
            spans(words, &both(look, how), out);
        }
        (at, from) = (m.end(), m.end());
    }
    out.push((s[at..].to_string(), look.to_string()));
}

/// What a line's words are and how they look; `\\*` is a star.
fn looks(s: &str, look: &str) -> Vec<(String, String)> {
    let mut v = Vec::new();
    spans(&escapes::hold(s), look, &mut v);
    for (t, _) in &mut v {
        if let std::borrow::Cow::Owned(o) = escapes::put(t, |c| c.to_string()) { *t = o }
    }
    v
}

/// One line as it looks, not broken.
fn inline(s: &str, look: &str) -> String {
    looks(s, look).iter().map(|(t, l)| paint(l, t)).collect()
}

/// A paragraph's line broken between words; what follows its first line stands under its text.
fn wrapped(first: &str, rest: &str, s: &str, look: &str, wide: usize) -> String {
    let v = looks(s, look);
    let room = wide.saturating_sub(width(rest)).max(20);
    // (each line in pieces that look the same)
    let mut lines: Vec<Vec<(String, String)>> = vec![Vec::new()];
    fn add(line: &mut Vec<(String, String)>, t: &str, look: &str) {
        match line.last_mut() {
            Some(l) if l.1 == look => l.0.push_str(t),
            _ => line.push((t.to_string(), look.to_string())),
        }
    }
    let mut n = 0;
    // (a word can change its look in the middle: **so**.)
    let mut word: Vec<(String, String)> = Vec::new();
    let mut gap = 0;
    let mut put = |word: &mut Vec<(String, String)>, gap: &mut usize| {
        let w: usize = word.iter().map(|x| width(&x.0)).sum();
        if w == 0 { return }
        if n > 0 && n + *gap + w > room {
            lines.push(Vec::new());
            n = 0;
        }
        let line = lines.last_mut().unwrap();
        if n > 0 {
            let same = line.last().is_some_and(|l| l.1 == word[0].1);
            add(line, &" ".repeat(*gap), if same { &word[0].1 } else { "" });
            n += *gap;
        }
        for (t, l) in word.drain(..) { add(line, &t, &l); }
        n += w;
        *gap = 0;
    };
    for (t, l) in &v {
        for (i, w) in t.split(' ').enumerate() {
            if i > 0 {
                put(&mut word, &mut gap);
                gap += 1;
            }
            if !w.is_empty() { word.push((w.to_string(), l.clone())); }
        }
    }
    put(&mut word, &mut gap);
    lines.iter().enumerate().map(|(i, l)| format!("{}{}", if i == 0 { first } else { rest }, l.iter().map(|(t, look)| paint(look, t)).collect::<String>())).collect::<Vec<_>>().join("\n")
}

/// The colours a text leaves on, after those that were on before it.
fn left_on(open: &mut String, w: &str) {
    for part in w.split("\x1b[").skip(1) {
        match part.split_once('m').map(|p| p.0).filter(|p| p.chars().all(|c| c.is_ascii_digit() || c == ';')) {
            Some("" | "0") => open.clear(),
            Some(p) => open.push_str(&format!("\x1b[{p}m")),
            None => {}
        }
    }
}

/// Lines that are too long, broken between words. What is painted stays so,
/// each line by itself; what follows a mark (`✓ `, `• `) stands under its words.
pub fn fold(text: &str, wide: usize) -> String {
    text.split('\n').map(|l| {
        if width(l) <= wide {
            return l.to_string();
        }
        let mark = l.trim_start_matches(' ').split(' ').next().map(crate::edit::plain).is_some_and(|w| width(&w) == 1 && !w.chars().any(char::is_alphanumeric));
        let ahead = " ".repeat((l.len() - l.trim_start_matches(' ').len()).min(12) + if mark { 2 } else { 0 });
        let (mut out, mut n, mut open) = (String::new(), 0, String::new());
        for (i, w) in l.split(' ').enumerate() {
            let size = width(w);
            if i > 0 && n + 1 + size > wide && n > ahead.len() {
                if !open.is_empty() {
                    out.push_str("\x1b[0m");
                }
                out.push('\n');
                out.push_str(&ahead);
                out.push_str(&open);
                n = ahead.len();
            } else if i > 0 {
                out.push(' ');
                n += 1;
            }
            out.push_str(w);
            left_on(&mut open, w);
            n += size;
        }
        out
    }).collect::<Vec<_>>().join("\n")
}

fn cells(row: &str) -> Vec<String> {
    let r = row.trim();
    let r = r.strip_prefix('|').unwrap_or(r);
    let r = if r.ends_with("\\|") { r } else { r.strip_suffix('|').unwrap_or(r) };
    let (mut out, mut cell, mut code, mut it) = (Vec::new(), String::new(), false, r.chars().peekable());
    while let Some(c) = it.next() {
        match c {
            '\\' if it.peek() == Some(&'|') => { it.next(); cell.push('|'); }
            '`' => { code = !code; cell.push(c); }
            '|' if !code => out.push(std::mem::take(&mut cell).trim().to_string()),
            c => cell.push(c),
        }
    }
    out.push(cell.trim().to_string());
    out
}

fn table(rows: &[String], wide: usize) -> String {
    if rows.len() < 2 || !UNDER.is_match(&rows[1]) {
        return rows.iter().map(|r| inline(r, "")).collect::<Vec<_>>().join("\n");
    }
    let lean = chuck_core::leans(&cells(&rows[1]), &rows[2..].iter().map(|r| cells(r)).collect::<Vec<_>>());
    // (a cell can have several lines: a<br>b)
    let deep: Vec<Vec<Vec<String>>> = rows.iter().enumerate().filter(|(i, _)| *i != 1)
        .map(|(i, r)| cells(r).iter().map(|c| tags::read(&escapes::hold(c)).split('\n').map(|l| inline(l, if i == 0 { BOLD } else { "" })).collect()).collect()).collect();
    let flat = |r: &Vec<Vec<String>>| r.iter().map(|c| c.join(" ")).collect::<Vec<String>>();
    let all: Vec<Vec<String>> = deep.iter().flat_map(|r| (0..r.iter().map(Vec::len).max().unwrap_or(1)).map(|n| r.iter().map(|c| c.get(n).cloned().unwrap_or_default()).collect::<Vec<_>>())).collect();
    let heads = deep[0].iter().map(Vec::len).max().unwrap_or(1);
    let n = all.iter().map(Vec::len).max().unwrap_or(0);
    let size: Vec<usize> = (0..n).map(|c| all.iter().filter_map(|r| r.get(c)).map(|x| width(x)).max().unwrap_or(0)).collect();
    if size.iter().sum::<usize>() + 3 * n.saturating_sub(1) + 2 > wide {
        // too wide for columns: each row a small list of its own
        let head = flat(&deep[0]);
        return deep[1..].iter().map(flat).map(|r| r.iter().enumerate().filter(|(_, c)| width(c) > 0).map(|(i, c)| {
            let name = head.get(i).filter(|h| width(h) > 0).map(|h| format!("{h}: ")).unwrap_or_default();
            format!("  {}{name}{c}", if i == 0 { "• " } else { "  " })
        }).collect::<Vec<_>>().join("\n")).collect::<Vec<_>>().join("\n");
    }
    let line = |r: &Vec<String>| {
        let s = (0..n).map(|c| {
            let x = r.get(c).map_or("", String::as_str);
            let pad = size[c] - width(x);
            let before = match lean.get(c) { Some(chuck_core::Lean::Right) => pad, Some(chuck_core::Lean::Middle) => pad / 2, _ => 0 };
            format!("{}{x}{}", " ".repeat(before), " ".repeat(pad - before))
        }).collect::<Vec<_>>().join(&paint(DIM, " │ "));
        format!("  {}", s.trim_end())
    };
    let mut out: Vec<String> = all[..heads].iter().map(line).collect();
    out.push(format!("  {}", paint(DIM, &size.iter().map(|w| "─".repeat(*w)).collect::<Vec<_>>().join("─┼─"))));
    out.extend(all[heads..].iter().map(line));
    out.join("\n")
}

/// A line that is no code and in no table. `bar`: what stands before each of its rows, where it is quoted.
fn line(l: &str, bar: &str, wide: usize) -> String {
    let t = l.trim_start();
    let marks = t.chars().take_while(|c| *c == '#').count();
    if (1..=6).contains(&marks) && t[marks..].starts_with(' ') {
        // (one that is all bold says so twice)
        let h = t[marks..].trim().trim_end_matches('#').trim_end();
        let h = h.strip_prefix("**").and_then(|h| h.strip_suffix("**")).filter(|h| !h.contains("**")).unwrap_or(h);
        wrapped(bar, bar, h, HEAD, wide)
    } else if RULE.is_match(l) {
        format!("{bar}{}", paint(DIM, &"─".repeat(wide.min(60))))
    } else if let Some(c) = ITEM.captures(l) {
        let sign = match (c.get(3).map(|x| x.as_str()), &c[2]) {
            (Some(" "), _) => "☐",
            (Some(_), _) => "☑",
            (None, "-" | "*" | "+") => "•",
            (None, n) => n,
        };
        let first = format!("{}{sign} ", &c[1]);
        wrapped(&format!("{bar}{first}"), &format!("{bar}{}", " ".repeat(width(&first))), &c[4], "", wide)
    // (>> what they quoted; >50% is a figure)
    } else if let Some(q) = t.strip_prefix('>').filter(|q| !q.starts_with(|c: char| !c.is_whitespace() && !c.is_alphabetic() && !matches!(c, '>' | '*' | '`' | '"' | '['))) {
        line(q.trim_start(), &if bar.is_empty() { paint(DIM, "│ ") } else { bar.to_string() }, wide)
    } else {
        let ahead = format!("{bar}{}", &l[..l.len() - t.len()]);
        wrapped(&ahead, &ahead, t, "", wide)
    }
}

impl Md {
    pub fn new(wide: usize) -> Md {
        Md { fence: None, table: Vec::new(), formula: None, wide }
    }

    /// Whole lines, as they look. What waits (a table) comes with a later one.
    pub fn lines(&mut self, text: &str) -> String {
        let mut out: Vec<String> = Vec::new();
        for l in text.split('\n') {
            let l = l.trim_end_matches('\r');
            let t = l.trim_start();
            if let Some(end) = &self.fence {
                if t.starts_with(end.as_str()) && t.trim_end().chars().all(|c| end.starts_with(c)) {
                    self.fence = None;
                } else {
                    out.push(paint(CODE, l));
                }
                continue;
            }
            if let Some((held, end)) = &mut self.formula {
                // (one that never ends was none)
                if !t.contains(*end) && !t.is_empty() && held.len() < 3000 {
                    held.push_str(l);
                    held.push('\n');
                    continue;
                }
                let (held, end) = (std::mem::take(held), *end);
                let begun = if end == "$$" { "$$" } else { "\\[" };
                self.formula = None;
                if let Some((last, _)) = t.split_once(end) {
                    out.push(alone(&format!("{held}{last}")));
                    continue;
                }
                out.push(format!("{begun}{}", held.trim_end()));
            }
            if let Some((tex, end)) = [("\\[", "\\]"), ("$$", "$$")].iter().find_map(|(a, b)| t.strip_prefix(a).filter(|r| !r.contains(b)).map(|r| (r, *b))) {
                self.formula = Some((format!("{tex}\n"), end));
                continue;
            }
            let found = chuck_core::tex::formulas(l);
            if let [f] = &found[..] {
                if f.alone && l[..f.at.start].trim().is_empty() && matches!(l[f.at.end..].trim(), "" | "." | ",") {
                    out.push(alone(&f.tex));
                    continue;
                }
            }
            let told;
            let l = if found.is_empty() { l } else { told = chuck_core::tex::told(l, |_, n| chuck_core::tex::plain(n)); told.as_str() };
            let t = l.trim_start();
            if t.starts_with('|') && t.trim_end().len() > 1 {
                self.table.push(l.to_string());
                continue;
            }
            if !self.table.is_empty() {
                out.push(table(&std::mem::take(&mut self.table), self.wide));
            }
            let ticks: String = t.chars().take_while(|c| *c == '`').collect();
            let ticks = if ticks.is_empty() { t.chars().take_while(|c| *c == '~').collect() } else { ticks };
            if ticks.len() >= 3 && !t[ticks.len()..].contains('`') {
                self.fence = Some(ticks);
                continue;
            }
            let held = escapes::hold(l);
            let read = tags::read(&held);
            // (`</details>` alone is no line)
            if !l.trim().is_empty() && read.trim().is_empty() && !l.contains("br") {
                continue;
            }
            let ahead = &l[..l.len() - t.len()];
            out.extend(read.split('\n').enumerate().map(|(i, l)| if i == 0 { line(l, "", self.wide) } else { line(&format!("{ahead}{l}"), "", self.wide) }));
        }
        out.join("\n")
    }

    /// The end of a text: what still waited.
    pub fn end(&mut self) -> Option<String> {
        self.fence = None;
        if let Some((tex, _)) = self.formula.take() {
            return Some(alone(&tex));
        }
        (!self.table.is_empty()).then(|| table(&std::mem::take(&mut self.table), self.wide))
    }
}

/// A whole text.
pub fn whole(text: &str, wide: usize) -> String {
    let mut m = Md::new(wide);
    let s = m.lines(text);
    match m.end() {
        Some(t) if s.is_empty() => t,
        Some(t) => format!("{s}\n{t}"),
        None => s,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(s: &str) -> String {
        Regex::new("\x1b\\[[0-9;]*m").unwrap().replace_all(s, "").into_owned()
    }

    #[test]
    fn an_escaped_mark_is_only_its_character() {
        assert_eq!(plain(&whole(r"5 \* 3 \* 2 and snake\_case, **\*so\***, `a\*b`, C:\Users\_new", 80)), r"5 * 3 * 2 and snake_case, *so*, a\*b, C:\Users\_new");
        assert_eq!(plain(&whole(r"1\. no list", 80)), "1. no list");
    }

    #[test]
    fn markdown_looks_like_what_it_means() {
        let s = whole("## What I found\n\nThe **disk** is *nearly* full, see `df -h`, 2*3*4 and snake_case_name.\n- one [page](https://a.b/c)\n  - [x] done\n1. first\n> said\n---\n<https://x.y>", 80);
        assert_eq!(plain(&s), format!("What I found\n\nThe disk is nearly full, see df -h, 2*3*4 and snake_case_name.\n• one page (https://a.b/c)\n  ☑ done\n1. first\n│ said\n{}\nhttps://x.y", "─".repeat(60)));
        assert!(s.contains("\x1b[1mdisk\x1b[0m") && s.contains("\x1b[3mnearly\x1b[0m") && s.contains(&paint(CODE, "df -h")) && s.starts_with(&format!("\x1b[{HEAD}m")), "{s:?}");
        // code is left as it is
        assert_eq!(plain(&whole("```bash\necho **a** | wc\n  # b\n```\nafter", 80)), "echo **a** | wc\n  # b\nafter");
        assert_eq!(plain(&whole("a `b` ``c ` d`` **`e`**", 80)), "a b c ` d e");
    }

    #[test]
    fn what_an_ai_writes_is_read_as_it_means() {
        for (from, to) in [
            // a name isn't a mark
            ("Edit __init__.py and run __main__, then src/_a_/b and x_y_z", "Edit __init__.py and run __main__, then src/_a_/b and x_y_z"), ("a snake_case with `code` and other_case", "a snake_case with code and other_case"),
            ("***both***, _lean_, _two words_, __Bold__ and ~~gone~~.", "both, lean, two words, Bold and gone."),
            ("See https://a.org/_x_/y_z_ and [[1]](https://b.org).", "See https://a.org/_x_/y_z_ and [1] (https://b.org)."),
            // what comes from a page
            ("Press <kbd>Ctrl</kbd>+<kbd>C</kbd>&nbsp;twice, `<b>` stays", "Press Ctrl+C twice, <b> stays"), ("one<br>two", "one\ntwo"), ("a\n<details>\n<summary>More</summary>\nb\n</details>\nc", "a\nMore\nb\nc"),
            ("said.[^1]\n[^1]: A book", "said.¹\n¹ A book"), ("Vec<T> and <your-name>", "Vec<T> and <your-name>"),
            // quotes
            ("> - one\n> 1. two\n>> three\n> # four\n>50% of it", "│ • one\n│ 1. two\n│ three\n│ four\n>50% of it"), ("> [!NOTE]\n> so", "│ Note\n│ so"),
            ("Title\n=====\nx", &format!("Title\n{}\nx", "─".repeat(60))), ("## **All bold**", "All bold"),
            ("| a | b |\n|---|---|\n| 1<br>2 | x |\n| 3 | <b>y</b> |", "  a │ b\n  ──┼──\n  1 │ x\n  2 │ \n  3 │ y"),
        ] {
            assert_eq!(plain(&whole(from, 80)), to, "{from}");
        }
        assert!(whole("***both*** and ~~gone~~", 80).contains("\x1b[1;3mboth\x1b[0m") && whole("~~gone~~", 80).contains(&paint(GONE, "gone")));
        // a line full of marks that are none takes no time
        let long = "a_b ".repeat(20_000) + &"x*y ".repeat(20_000) + &"[a](b ".repeat(5_000);
        let t = std::time::Instant::now();
        assert!(whole(&long, 80).len() > 180_000);
        assert!(t.elapsed().as_secs() < 5, "{:?}", t.elapsed());
    }

    #[test]
    fn formulas_in_letters() {
        assert_eq!(plain(&whole("So \\(x^2 = 4\\):\n\n\\[\nx = \\frac{-b}{2a}\n\\]\n$$a \\le b$$\n\\[ \\begin{aligned} a &= b \\\\ c &= d \\end{aligned} \\]\ncosts $5 or $6", 80)),
                   "So x² = 4:\n\n    x = −b/(2a)\n    a ≤ b\n    a = b\n    c = d\ncosts $5 or $6");
        let mut m = Md::new(80);
        assert_eq!(m.lines("\\[\nx ="), "");
        assert_eq!(plain(&m.lines("1 \\]\nso")), "    x = 1\nso");
        assert_eq!(plain(&whole("\\[\nnot one\n\nafter", 80)), "\\[\nnot one\n\nafter");
    }

    #[test]
    fn a_table_has_columns_or_is_a_list_where_there_is_no_room() {
        let t = "| Name | Paid |\n|---|---:|\n| **Ella** Koch | 7,599.92 |\n| Zoë 日本 | 4 |\nend";
        assert_eq!(plain(&whole(t, 80)), "  Name      │     Paid\n  ──────────┼─────────\n  Ella Koch │ 7,599.92\n  Zoë 日本  │        4\nend");
        assert_eq!(plain(&whole(t, 20)), "  • Name: Ella Koch\n    Paid: 7,599.92\n  • Name: Zoë 日本\n    Paid: 4\nend");
        // as it is written: nothing of it before it's whole
        let mut m = Md::new(80);
        assert_eq!(m.lines("| a | b |\n|--|--|"), "");
        assert_eq!(m.lines("| 1 | `x|y` |"), "");
        assert_eq!(plain(&m.end().unwrap()), "  a │ b\n  ──┼────\n  1 │ x|y");
        assert_eq!(m.end(), None);
        assert_eq!(plain(&whole("| just a line", 80)), "| just a line");
    }

    #[test]
    fn a_long_line_breaks_between_words_and_stays_under_its_mark() {
        let s = plain(&whole("- the quick **brown fox** jumps over the lazy dog and runs", 24));
        assert_eq!(s, "• the quick brown fox\n  jumps over the lazy\n  dog and runs");
        assert_eq!(plain(&whole("  indented words that go on for a while", 26)), "  indented words that go\n  on for a while");
        assert_eq!(fold("  ✓ \x1b[1mRan one two three\x1b[0m four\nshort", 14), "  ✓ \x1b[1mRan one\x1b[0m\n    \x1b[1mtwo three\x1b[0m\n    four\nshort");
        // nothing is lost, however long a word is
        let long = "x".repeat(70);
        assert_eq!(plain(&whole(&format!("a {long} b"), 30)), format!("a\n{long}\nb"));
    }
}
