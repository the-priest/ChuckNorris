//! Just enough Markdown for what a model writes: paragraphs, headings,
//! lists, quotes, tables, **bold**, *italic*, `code`, links and fenced code
//! blocks.

/// A reply split into prose (as Pango markup) and code blocks.
#[derive(Debug, PartialEq)]
pub enum Part {
    Prose(String),
    Heading { level: u8, text: String },
    /// Items that follow each other: how deep, the mark before it, the words.
    List(Vec<(usize, String, String)>),
    Quote(String),
    Rule,
    Code { lang: String, text: String },
    /// A table: its header and rows, each cell as Pango markup.
    Table { head: Vec<String>, rows: Vec<Vec<String>> },
}

pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// Inline marks on one escaped line: `code` (nothing inside it is styled),
/// **bold** and *italic* — across code too (`**run `x` now**`) — and links.
fn inline(line: &str) -> String {
    // code spans step aside (as placeholders no mark or link can match) while the rest is styled
    let mut codes = Vec::new();
    let mut held = String::new();
    // the placeholders' own characters, should a reply contain them, can't pose as one
    let line = line.replace(['\u{E000}', '\u{E001}'], "\u{FFFD}");
    let mut rest = line.as_str();
    while let Some(a) = rest.find('`') {
        let Some(b) = rest[a + 1..].find('`') else { break };
        held.push_str(&rest[..a]);
        held.push_str(&format!("\u{E000}{}\u{E001}", codes.len()));
        codes.push(format!("<tt>{}</tt>", &rest[a + 1..a + 1 + b]));
        rest = &rest[a + 2 + b..];
    }
    held.push_str(rest);
    let mut out = emphasis(&held);
    for (i, c) in codes.iter().enumerate() {
        out = out.replacen(&format!("\u{E000}{i}\u{E001}"), c, 1);
    }
    out
}

/// A table row's cells (`| a | b |`): pipes inside `code` or escaped (`\|`) stay in their cell.
fn cells(line: &str) -> Vec<String> {
    let t = line.trim();
    let t = t.strip_prefix('|').unwrap_or(t);
    let t = t.strip_suffix('|').filter(|r| !r.ends_with('\\')).unwrap_or(t);
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut code = false;
    let mut chars = t.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                cur.push('|');
                chars.next();
            }
            '`' => {
                code = !code;
                cur.push(c);
            }
            '|' if !code => out.push(std::mem::take(&mut cur).trim().to_string()),
            _ => cur.push(c),
        }
    }
    out.push(cur.trim().to_string());
    out
}

/// `|---|:---:|` — the line under a table's header.
fn table_rule(line: &str) -> bool {
    let c = cells(line);
    line.contains('-') && !c.is_empty() && c.iter().all(|x| {
        let x = x.trim_matches(':');
        !x.is_empty() && x.chars().all(|ch| ch == '-')
    })
}

fn emphasis(s: &str) -> String {
    use std::sync::OnceLock;
    static RX: OnceLock<(regex::Regex, regex::Regex)> = OnceLock::new();
    let (bold, italic) = RX.get_or_init(|| (
        // **x** with no space just inside the marks; *x* standing alone, not part of ** or a word
        regex::Regex::new(r"\*\*([^*\s](?:[^*]*?[^*\s])?)\*\*").unwrap(),
        regex::Regex::new(r"(^|[^*\w])\*([^*\s](?:[^*]*?[^*\s])?)\*($|[^*\w])").unwrap(),
    ));
    let b = bold.replace_all(s, "<b>$1</b>");
    links(&italic.replace_all(&b, "$1<i>$2</i>$3"))
}

/// `[text](https://…)` and bare https:// addresses, as links you can click.
/// (The line is already escaped, so an address's `&` is `&amp;` — as Pango wants it.)
fn links(s: &str) -> String {
    use std::sync::OnceLock;
    static RX: OnceLock<regex::Regex> = OnceLock::new();
    let rx = RX.get_or_init(|| regex::Regex::new(
        r#"\[([^\]]+)\]\((https?://[^\s)"\x{E000}\x{E001}]+)\)|(https?://[^\s<>()"\x{E000}\x{E001}]*[^\s<>()".,;:!?'\x{E000}\x{E001}])"#)
        .unwrap()); // (an address ends where code begins: the code's placeholder is never part of a link)
    rx.replace_all(s, |c: &regex::Captures| match (c.get(1), c.get(2), c.get(3)) {
        (Some(t), Some(u), _) => format!("<a href=\"{}\">{}</a>", u.as_str(), t.as_str()),
        (_, _, Some(u)) => format!("<a href=\"{0}\">{0}</a>", u.as_str()),
        _ => c[0].to_string(),
    }).into_owned()
}

/// Parse a reply.
pub fn parse(text: &str) -> Vec<Part> {
    let text = &*crate::shown(text);
    let mut parts = Vec::new();
    let mut prose: Vec<String> = Vec::new();
    let mut lines = text.lines().peekable();
    let flush = |prose: &mut Vec<String>, parts: &mut Vec<Part>| {
        // blank lines around go, a first bullet keeps its indent
        let joined = prose.join("\n").trim_end().trim_start_matches('\n').to_string();
        if !joined.trim().is_empty() {
            parts.push(Part::Prose(joined));
        }
        prose.clear();
    };
    while let Some(line) = lines.next() {
        let t = line.trim_start();
        // a table: a row of cells, then its rule line, then rows
        if t.starts_with('|') && lines.peek().is_some_and(|n| table_rule(n)) {
            flush(&mut prose, &mut parts);
            let head: Vec<String> = cells(line).iter().map(|c| inline(&escape(c))).collect();
            lines.next();
            let mut rows = Vec::new();
            while let Some(n) = lines.peek().filter(|n| n.trim_start().starts_with('|')) {
                let mut r: Vec<String> = cells(n).iter().map(|c| inline(&escape(c))).collect();
                r.resize(head.len().max(r.len()), String::new());
                rows.push(r);
                lines.next();
            }
            parts.push(Part::Table { head, rows });
            continue;
        }
        if let Some(lang) = t.strip_prefix("```") {
            flush(&mut prose, &mut parts);
            let mut code = Vec::new();
            for l in lines.by_ref() {
                if l.trim_start().starts_with("```") {
                    break;
                }
                code.push(l);
            }
            parts.push(Part::Code { lang: lang.trim().to_string(), text: code.join("\n") });
            continue;
        }
        let e = escape(line);
        let te = e.trim_start();
        let depth = ((e.len() - te.len()) / 2).min(4);
        let numbered = te.split_once(['.', ')']).filter(|(n, r)| !n.is_empty() && n.len() <= 3
            && n.chars().all(|c| c.is_ascii_digit()) && r.starts_with(' '));
        let rule = te.len() >= 3 && ['-', '*', '_'].iter().any(|m| te.chars().all(|c| c == *m));
        let item = if let Some(i) = ["- ", "* ", "+ ", "• "].iter().find_map(|m| te.strip_prefix(m)) {
            let (mark, words) = if let Some(r) = i.strip_prefix("[ ] ") { ("☐", r) }
                else if let Some(r) = i.strip_prefix("[x] ").or_else(|| i.strip_prefix("[X] ")) { ("☑", r) } else { ("•", i) };
            Some((mark.to_string(), words))
        } else {
            numbered.map(|(n, r)| (format!("{n}."), r.trim_start()))
        };
        if let Some((mark, words)) = item {
            // one a blank line away is still the same list
            let more = prose.iter().all(|l| l.trim().is_empty());
            flush(&mut prose, &mut parts);
            let it = (depth, mark, inline(words));
            match parts.last_mut() {
                Some(Part::List(l)) if more => l.push(it),
                _ => parts.push(Part::List(vec![it])),
            }
        } else if let Some((n, h)) = ["# ", "## ", "### ", "#### ", "##### "].iter().find_map(|p| te.strip_prefix(p).map(|h| (p.len() - 1, h))) {
            flush(&mut prose, &mut parts);
            // a heading that is all bold says so twice
            let h = h.trim();
            let h = h.strip_prefix("**").and_then(|x| x.strip_suffix("**")).filter(|x| !x.contains("**")).unwrap_or(h);
            parts.push(Part::Heading { level: n as u8, text: inline(h) });
        } else if let Some(q) = te.strip_prefix("&gt; ").or_else(|| (te == "&gt;").then_some("")) {
            let more = prose.iter().all(|l| l.trim().is_empty());
            flush(&mut prose, &mut parts);
            match parts.last_mut() {
                Some(Part::Quote(w)) if more => {
                    w.push('\n');
                    w.push_str(&inline(q));
                }
                _ => parts.push(Part::Quote(inline(q))),
            }
        } else if rule {
            flush(&mut prose, &mut parts);
            parts.push(Part::Rule);
        } else if let (Some(Part::List(l)), true) = (parts.last_mut(), prose.is_empty() && e.starts_with("  ") && !te.is_empty()) {
            // the words of an item that go on, indented under it
            if let Some(last) = l.last_mut() {
                last.2.push('\n');
                last.2.push_str(&inline(te));
            }
        } else {
            prose.push(inline(&e));
        }
    }
    flush(&mut prose, &mut parts);
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(depth: usize, mark: &str, words: &str) -> (usize, String, String) {
        (depth, mark.into(), words.into())
    }

    #[test]
    fn prose_and_code() {
        let p = parse("# Plan\nUse **bold** and `a<b>` here.\n- one\n\n```rust\nfn main() {}\n```\nafter");
        assert_eq!(p, vec![
            Part::Heading { level: 1, text: "Plan".into() },
            Part::Prose("Use <b>bold</b> and <tt>a&lt;b&gt;</tt> here.".into()),
            Part::List(vec![item(0, "•", "one")]),
            Part::Code { lang: "rust".into(), text: "fn main() {}".into() },
            Part::Prose("after".into()),
        ]);
    }

    #[test]
    fn unbalanced_marks_stay_literal() {
        assert_eq!(parse("2 * 3 = 6"), vec![Part::Prose("2 * 3 = 6".into())]);
        assert_eq!(parse("a **b"), vec![Part::Prose("a **b".into())]);
        assert_eq!(parse("x <y> & z"), vec![Part::Prose("x &lt;y&gt; &amp; z".into())]);
        assert_eq!(parse("a *b* c **d** e"), vec![Part::Prose("a <i>b</i> c <b>d</b> e".into())]);
        assert_eq!(parse("glob *.rs and 3*4*5"), vec![Part::Prose("glob *.rs and 3*4*5".into())]);
    }

    #[test]
    fn bold_around_code_and_tables_render() {
        assert_eq!(parse("**If on 8GB, drop to `qwen3.5:4b`** (3.3GB)"),
                   vec![Part::Prose("<b>If on 8GB, drop to <tt>qwen3.5:4b</tt></b> (3.3GB)".into())]);
        assert_eq!(parse("- **`gemma4:e4b`** — April"), vec![Part::List(vec![item(0, "•", "<b><tt>gemma4:e4b</tt></b> — April")])]);
        assert_eq!(parse("`**not bold**`"), vec![Part::Prose("<tt>**not bold**</tt>".into())]);
        let p = parse("Why it wins\n| | Qwen 9B | Gemma |\n|---|---|:---:|\n| Size | **9B** | `a|b` |\n| Ctx | 256K |\nafter");
        assert_eq!(p[0], Part::Prose("Why it wins".into()));
        assert_eq!(p[1], Part::Table { head: vec!["".into(), "Qwen 9B".into(), "Gemma".into()],
            rows: vec![vec!["Size".into(), "<b>9B</b>".into(), "<tt>a|b</tt>".into()],
                       vec!["Ctx".into(), "256K".into(), "".into()]] });
        assert_eq!(p[2], Part::Prose("after".into()));
        // a line with pipes but no rule under it is prose
        assert_eq!(parse("a | b"), vec![Part::Prose("a | b".into())]);
        assert_eq!(parse("1. one\n2) two\n> said\n---"), vec![
            Part::List(vec![item(0, "1.", "one"), item(0, "2.", "two")]), Part::Quote("said".into()), Part::Rule]);
        assert_eq!(parse("## **The fix**"), vec![Part::Heading { level: 2, text: "The fix".into() }]);
    }

    #[test]
    fn a_list_is_one_list_with_what_belongs_to_its_items() {
        assert_eq!(parse("\n- one\n  - deeper\n    and on\n\n- [x] two\n"),
                   vec![Part::List(vec![item(0, "•", "one"), item(1, "•", "deeper\nand on"), item(0, "☑", "two")])]);
        assert_eq!(parse("- one\nthen\n- two").len(), 3);
        assert_eq!(parse("> a\n> b"), vec![Part::Quote("a\nb".into())]);
    }

    #[test]
    fn links_are_clickable() {
        assert_eq!(parse("see [the docs](https://docs.python.org/3/library/functions.html#int)."),
                   vec![Part::Prose("see <a href=\"https://docs.python.org/3/library/functions.html#int\">the docs</a>.".into())]);
        assert_eq!(parse("from https://a.org/x?q=1&r=2, and http://b.org."),
                   vec![Part::Prose("from <a href=\"https://a.org/x?q=1&amp;r=2\">https://a.org/x?q=1&amp;r=2</a>, and \
                                     <a href=\"http://b.org\">http://b.org</a>.".into())]);
        assert_eq!(parse("`https://in.code`"), vec![Part::Prose("<tt>https://in.code</tt>".into())]);
        assert_eq!(parse("[not a link](javascript:alert(1))"), vec![Part::Prose("[not a link](javascript:alert(1))".into())]);
    }
}

#[cfg(test)]
mod fuzz {
    use super::*;

    struct Rng(u64);
    impl Rng {
        fn below(&mut self, n: usize) -> usize {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 % n as u64) as usize
        }
    }

    const PIECES: &[&str] = &["**", "*", "_", "`", "``", "```", "```py\n", "\n", "\n\n", " ", "  ", "|", "| a | b |\n",
        "|---|---|\n", "|:--|--:|\n", "\\|", "# ", "## ", "#### ", "- ", "  - ", "* ", "+ ", "1. ", "2) ", "> ", "&gt; ", "---",
        "[x] ", "[ ] ", "<", ">", "&", "&amp;", "<b>", "</i>", "<span>", "\"", "'", "[", "](", ")", "(", "https://a.org/x?q=1&r=2",
        "[t](https://b.org)", "[t](javascript:x)", "é", "😀", "中", "\u{0}", "\u{E000}", "\u{E001}", "\u{E000}0\u{E001}",
        "word", "Qwen3.5", "9B", ":", "~", "\t", "\r"];

    /// Whatever a model writes, every piece of markup handed to a label is
    /// markup Pango accepts (else the label shows nothing, or raw tags).
    #[test]
    fn any_markdown_renders_to_valid_markup() {
        let a_tags = regex::Regex::new(r#"<a href="[^"]*">|</a>"#).unwrap();
        for seed in [1u64, 2, 3, 4, 5] {
            let mut r = Rng(seed);
            for i in 0..4000 {
                let n = r.below(30) + 1;
                let s: String = (0..n).map(|_| PIECES[r.below(PIECES.len())]).collect();
                let parts = std::panic::catch_unwind(|| parse(&s)).unwrap_or_else(|_| panic!("parse panicked on {s:?}"));
                for p in parts {
                    let marks: Vec<String> = match p {
                        Part::Prose(m) | Part::Quote(m) | Part::Heading { text: m, .. } => vec![m],
                        Part::List(items) => items.into_iter().map(|i| i.2).collect(),
                        Part::Code { .. } | Part::Rule => vec![],
                        Part::Table { head, rows } => head.into_iter().chain(rows.into_iter().flatten())
                            .chain(std::iter::once(String::new())).collect(),
                    };
                    for m in marks {
                        let bolded = format!("<b>{m}</b>"); // table headers are wrapped so
                        for x in [&m, &bolded] {
                            // links are the label's own markup (Pango alone doesn't know <a>)
                            let x = &a_tags.replace_all(x, "").into_owned();
                            assert!(gtk::pango::parse_markup(x, '\0').is_ok(),
                                    "#{i} (seed {seed}): {s:?}\n  gave markup Pango refuses: {x:?}");
                        }
                    }
                }
            }
        }
    }
}
