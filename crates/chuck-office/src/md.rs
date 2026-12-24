//! What a document is written from: Markdown, as an AI writes it, plus a few
//! lines of its own (settings at the top, page breaks, charts).

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Span {
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub strike: bool,
    pub under: bool,
    pub code: bool,
    pub link: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Align {
    #[default]
    None,
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub level: usize,
    /// A numbered one, with the number it was given.
    pub number: Option<u32>,
    /// A task: done or not.
    pub task: Option<bool>,
    pub text: Vec<Span>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub align: Vec<Align>,
    /// The first is the heading.
    pub rows: Vec<Vec<Vec<Span>>>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Heading(u8, Vec<Span>),
    Para(Vec<Span>, Align),
    List(Vec<Item>),
    Table(Table),
    Chart(crate::chart::Chart),
    /// The few numbers that matter, large: each with what it is.
    Figures(Vec<(String, String)>),
    Code(String),
    Quote(Vec<Block>),
    Image { path: String, alt: String },
    Rule,
    PageBreak,
}

/// Settings a document may begin with, between two lines of `---`.
#[derive(Clone, Debug, PartialEq)]
pub struct Meta {
    pub title: String,
    pub subtitle: String,
    pub author: String,
    pub date: String,
    pub font: String,
    /// Points.
    pub size: f64,
    pub landscape: bool,
    pub letter: bool,
    /// RRGGBB
    pub accent: String,
    pub dark: bool,
    pub header: String,
    pub footer: String,
    /// Page numbers at the foot.
    pub numbers: bool,
    /// A table of contents after the title.
    pub toc: bool,
}

impl Default for Meta {
    fn default() -> Meta {
        Meta { title: String::new(), subtitle: String::new(), author: String::new(), date: String::new(), font: "Calibri".into(), size: 11.0,
               landscape: false, letter: american(), accent: "1F4E79".into(), dark: false, header: String::new(), footer: String::new(),
               numbers: true, toc: false }
    }
}

/// Paper is Letter in North America, A4 everywhere else.
fn american() -> bool {
    let l = ["LC_ALL", "LC_PAPER", "LANG"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty())).unwrap_or_default();
    l.contains("_US") || l.contains("_CA")
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Doc {
    pub meta: Meta,
    pub blocks: Vec<Block>,
}

pub fn plain(spans: &[Span]) -> String {
    spans.iter().map(|s| s.text.as_str()).collect()
}

pub fn parse(src: &str) -> Doc {
    let src = src.replace("\r\n", "\n").replace('\t', "    ");
    let mut lines: Vec<&str> = src.lines().collect();
    let mut meta = Meta::default();
    while lines.first().is_some_and(|l| l.trim().is_empty()) {
        lines.remove(0);
    }
    if lines.first().is_some_and(|l| l.trim() == "---") {
        if let Some(end) = lines.iter().skip(1).position(|l| l.trim() == "---").map(|i| i + 1) {
            let own = |l: &&str| l.trim().is_empty() || l.trim_start().starts_with('#') || l.split_once(':').is_some_and(|(k, _)| !k.trim().contains(' '));
            if end > 1 && lines[1..end].iter().all(own) {
                settings(&lines[1..end], &mut meta);
                lines.drain(..=end);
            }
        }
    }
    let blocks = blocks(&lines, 0);
    if meta.title.is_empty() {
        meta.title = blocks.iter().find_map(|b| if let Block::Heading(1, t) = b { Some(plain(t)) } else { None }).unwrap_or_default();
    }
    Doc { meta, blocks }
}

fn settings(lines: &[&str], m: &mut Meta) {
    for l in lines {
        let Some((k, v)) = l.split_once(':') else { continue };
        let v = v.trim().trim_matches(['"', '\'']).trim();
        let yes = !matches!(v.to_lowercase().as_str(), "no" | "false" | "off" | "none" | "0");
        match k.trim().to_lowercase().as_str() {
            "title" => m.title = v.into(),
            "subtitle" => m.subtitle = v.into(),
            "author" => m.author = v.into(),
            "date" => m.date = v.into(),
            "font" => m.font = v.into(),
            "size" | "fontsize" => m.size = v.trim_end_matches("pt").trim().parse::<f64>().unwrap_or(m.size).clamp(6.0, 40.0),
            "landscape" => m.landscape = yes,
            "orientation" => m.landscape = v.eq_ignore_ascii_case("landscape"),
            "paper" | "papersize" => m.letter = v.to_lowercase().contains("letter"),
            "accent" | "color" | "colour" => {
                let c = v.trim_start_matches('#');
                if c.len() == 6 && c.chars().all(|c| c.is_ascii_hexdigit()) {
                    m.accent = c.to_uppercase();
                }
            }
            "theme" => m.dark = v.eq_ignore_ascii_case("dark"),
            "header" => m.header = v.into(),
            "footer" => m.footer = v.into(),
            "numbers" | "pagenumbers" => m.numbers = yes,
            "toc" | "contents" => m.toc = yes,
            _ => {}
        }
    }
}

/// `- x`, `* x`, `1. x` → (indent, number, the rest)
fn bullet(l: &str) -> Option<(usize, Option<u32>, &str)> {
    let ind = l.len() - l.trim_start().len();
    let t = &l[ind..];
    for m in ["- ", "* ", "+ ", "• "] {
        if let Some(r) = t.strip_prefix(m) {
            return Some((ind, None, r.trim()));
        }
    }
    let n = t.chars().take_while(|c| c.is_ascii_digit()).count();
    if (1..=4).contains(&n) && (t[n..].starts_with(". ") || t[n..].starts_with(") ")) {
        return Some((ind, t[..n].parse().ok(), t[n + 2..].trim()));
    }
    None
}

fn heading(l: &str) -> Option<(u8, &str)> {
    let t = l.trim_start();
    let n = t.chars().take_while(|c| *c == '#').count();
    ((1..=6).contains(&n) && l.len() - t.len() < 4 && (t.len() == n || t[n..].starts_with(' '))).then(|| (n as u8, t[n..].trim().trim_end_matches('#').trim_end()))
}

fn rule(l: &str) -> bool {
    let t: String = l.chars().filter(|c| !c.is_whitespace()).collect();
    t.len() >= 3 && ["-", "*", "_"].iter().any(|c| t.chars().all(|x| c.starts_with(x)))
}

fn fence(l: &str) -> Option<(char, usize)> {
    let t = l.trim_start();
    let c = t.chars().next().filter(|c| matches!(c, '`' | '~'))?;
    let n = t.chars().take_while(|x| *x == c).count();
    (n >= 3 && !t[n..].contains('`')).then_some((c, n))
}

fn page_break(l: &str) -> bool {
    let t = l.trim().to_lowercase();
    matches!(t.as_str(), "\\newpage" | "\\pagebreak" | "<!-- pagebreak -->" | "<!-- page break -->" | "[pagebreak]" | "[page break]" | "<pagebreak>") ||
        t.starts_with("<div") && t.contains("page-break")
}

/// The line under a table's heading: `|---|:--:|`
fn dashes(l: &str) -> Option<Vec<Align>> {
    let t = l.trim();
    if !t.contains('-') || !t.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ')) {
        return None;
    }
    let cells = cells(t);
    cells.iter().map(|c| {
        let c = c.trim();
        let mid = c.trim_matches(':');
        (!mid.is_empty() && mid.chars().all(|c| c == '-')).then_some(match (c.starts_with(':'), c.ends_with(':')) {
            (true, true) => Align::Center,
            (true, false) => Align::Left,
            (false, true) => Align::Right,
            _ => Align::None,
        })
    }).collect()
}

/// A table's row in its cells (`\|` and a bar inside `code` don't split).
pub(crate) fn cells(l: &str) -> Vec<String> {
    let t = l.trim();
    let t = t.strip_prefix('|').unwrap_or(t);
    let mut out = vec![String::new()];
    let (mut code, mut it) = (false, t.chars().peekable());
    while let Some(c) = it.next() {
        match c {
            '\\' if it.peek() == Some(&'|') => {
                it.next();
                out.last_mut().unwrap().push('|');
            }
            '`' => {
                code = !code;
                out.last_mut().unwrap().push(c);
            }
            '|' if !code || !it.clone().any(|c| c == '`') => out.push(String::new()),
            c => out.last_mut().unwrap().push(c),
        }
    }
    if t.ends_with('|') && out.last().is_some_and(|c| c.trim().is_empty()) {
        out.pop();
    }
    out.into_iter().map(|c| c.trim().to_string()).collect()
}

/// `chart: column | Sales by month` (`| rows`: each row is a series)
fn chart_line(l: &str) -> Option<(crate::chart::Kind, String, bool)> {
    let t = l.trim().trim_start_matches(['[', '<', '!', '-', ' ']).trim_end_matches([']', '>', '-', ' ']);
    let r = t.strip_prefix("chart:").or_else(|| t.strip_prefix("Chart:"))?;
    let (kind, title) = r.split_once('|').unwrap_or((r, ""));
    let turned = title.rsplit_once('|').filter(|(_, w)| crate::chart::by_rows(w));
    Some((crate::chart::Kind::parse(kind.trim())?, turned.map_or(title, |t| t.0).trim().to_string(), turned.is_some()))
}

/// The table with its rows as columns.
fn turn(t: &Table) -> Table {
    let cols = t.rows.iter().map(Vec::len).max().unwrap_or(0);
    Table { rows: (0..cols).map(|c| t.rows.iter().map(|r| r.get(c).cloned().unwrap_or_default()).collect()).collect(), ..t.clone() }
}

fn starts_block(l: &str) -> bool {
    heading(l).is_some() || fence(l).is_some() || rule(l) || bullet(l).is_some() || l.trim_start().starts_with('>') || page_break(l) || chart_line(l).is_some()
}

/// `figures: €1.84M revenue in 2026 | 38% left after costs | 2.7× = online since June`
fn figures(l: &str) -> Option<Vec<(String, String)>> {
    let (k, rest) = l.trim().split_once(':')?;
    if !matches!(k.trim_matches('*').to_lowercase().as_str(), "figures" | "numbers" | "key figures" | "key numbers" | "stats" | "kpi" | "kpis") || !rest.contains(['|', '=']) {
        return None;
    }
    let clean = |t: &str| plain(&inline(t.trim().trim_matches('|').trim()));
    let digit = |w: &str| w.chars().any(|c| c.is_ascii_digit());
    let v: Vec<(String, String)> = rest.trim_start_matches('*').trim().trim_matches('|').split('|').map(clean).filter(|t| !t.is_empty()).map(|t| {
        if let Some((a, b)) = t.split_once(" = ").or_else(|| t.split_once(": ")) {
            return (a.trim().to_string(), b.trim().to_string());
        }
        // the number is what comes first: `€1.84 million revenue`, `4 of 5 customers`, `€ 25,000 campaign`
        const WITH: [&str; 12] = ["million", "billion", "thousand", "mio", "mio.", "mrd.", "m", "k", "%", "×", "x", "percent"];
        let words: Vec<&str> = t.split_whitespace().collect();
        let mut n = words.iter().position(|w| digit(w)).filter(|i| *i < 2).map_or(1, |i| i + 1).min(words.len());
        while words.get(n).is_some_and(|w| WITH.contains(&w.to_lowercase().as_str()) || w.chars().all(|c| !c.is_alphanumeric())) {
            n += 1;
        }
        (words[..n].join(" "), words[n..].join(" "))
    }).collect();
    (!v.is_empty() && v.len() <= 8).then_some(v)
}

/// (`deep`: how many quotes it is in; past a dozen they are one)
fn blocks(lines: &[&str], deep: usize) -> Vec<Block> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i];
        if l.trim().is_empty() {
            i += 1;
        } else if page_break(l) {
            out.push(Block::PageBreak);
            i += 1;
        } else if l.trim_start().starts_with("<!--") {
            // a note to oneself
            while i < lines.len() && !lines[i].contains("-->") {
                i += 1;
            }
            i += 1;
        } else if let Some((c, n)) = fence(l) {
            let mut j = i + 1;
            while j < lines.len() && !fence(lines[j]).is_some_and(|(d, m)| d == c && m >= n && lines[j].trim().chars().all(|x| x == c)) {
                j += 1;
            }
            let ind = l.len() - l.trim_start().len();
            let body: Vec<&str> = lines[i + 1..j].iter().map(|x| x.get(ind..).filter(|_| x[..ind.min(x.len())].trim().is_empty()).unwrap_or(x.trim_start())).collect();
            out.push(Block::Code(body.join("\n")));
            i = j + 1;
        } else if let Some((n, t)) = heading(l) {
            out.push(Block::Heading(n, inline(t)));
            i += 1;
        } else if let Some((kind, title, turned)) = chart_line(l) {
            let mut j = i + 1;
            while j < lines.len() && lines[j].trim().is_empty() {
                j += 1;
            }
            i += 1;
            if let Some((t, next)) = table(lines, j) {
                let c = if turned { crate::chart::Chart::from_table(kind, &title, &turn(&t)) } else { crate::chart::Chart::from_table(kind, &title, &t) };
                match c {
                    Some(c) => out.push(Block::Chart(c)),
                    None => out.push(Block::Table(t)),
                }
                i = next;
            }
        } else if let Some(f) = figures(l) {
            out.push(Block::Figures(f));
            i += 1;
        } else if let Some((t, next)) = table(lines, i) {
            out.push(Block::Table(t));
            i = next;
        } else if rule(l) {
            out.push(Block::Rule);
            i += 1;
        } else if l.trim_start().starts_with('>') {
            let mut q = Vec::new();
            while i < lines.len() && !lines[i].trim().is_empty() && (lines[i].trim_start().starts_with('>') || !starts_block(lines[i])) {
                let t = lines[i].trim_start();
                q.push(if deep >= 12 { t.trim_start_matches(['>', ' ']) } else { t.strip_prefix('>').map(|t| t.strip_prefix(' ').unwrap_or(t)).unwrap_or(t) });
                i += 1;
            }
            out.push(Block::Quote(blocks(&q, deep + 1)));
        } else if bullet(l).is_some() {
            let (b, next) = list(lines, i);
            out.push(b);
            i = next;
        } else {
            let mut p = vec![l];
            i += 1;
            while i < lines.len() && !lines[i].trim().is_empty() && !starts_block(lines[i]) && table(lines, i).is_none() {
                p.push(lines[i]);
                i += 1;
            }
            out.push(paragraph(&p));
        }
    }
    out
}

fn table(lines: &[&str], i: usize) -> Option<(Table, usize)> {
    if !lines.get(i)?.contains('|') {
        return None;
    }
    let align = dashes(lines.get(i + 1)?)?;
    let head = cells(lines[i]);
    if head.len() != align.len() {
        return None;
    }
    let mut rows = vec![head];
    let mut j = i + 2;
    while j < lines.len() && lines[j].contains('|') && !lines[j].trim().is_empty() {
        let mut r = cells(lines[j]);
        r.resize(align.len(), String::new());
        rows.push(r);
        j += 1;
    }
    Some((Table { align, rows: rows.into_iter().map(|r| r.iter().map(|c| inline(c)).collect()).collect() }, j))
}

fn list(lines: &[&str], mut i: usize) -> (Block, usize) {
    let mut items: Vec<Item> = Vec::new();
    let mut texts: Vec<String> = Vec::new();
    let mut depth: Vec<usize> = Vec::new();
    while i < lines.len() {
        let l = lines[i];
        if l.trim().is_empty() {
            // a gap: the list goes on if what follows is one more, or belongs to the last
            let next = lines[i..].iter().find(|l| !l.trim().is_empty());
            if next.is_some_and(|n| bullet(n).is_some() || n.starts_with("  ") && fence(n).is_none()) {
                i += 1;
                continue;
            }
            break;
        }
        if rule(l) && bullet(l).is_none_or(|b| b.2.chars().all(|c| "-*_ ".contains(c))) {
            break;
        }
        if let Some((ind, number, rest)) = bullet(l) {
            while depth.last().is_some_and(|d| ind < *d) {
                depth.pop();
            }
            if depth.last().is_none_or(|d| ind > d + 1) {
                depth.push(ind);
            }
            let (task, rest) = match rest.get(..4).map(str::to_lowercase).as_deref() {
                Some("[ ] ") => (Some(false), &rest[4..]),
                Some("[x] ") => (Some(true), &rest[4..]),
                _ => (None, rest),
            };
            items.push(Item { level: depth.len().max(1) - 1, number, task, text: Vec::new() });
            texts.push(rest.to_string());
        } else if fence(l).is_some() || heading(l).is_some() || page_break(l) || l.trim_start().starts_with('>') {
            break;
        } else if let Some(t) = texts.last_mut() {
            // more of the same item
            t.push(if t.ends_with("  ") { '\n' } else { ' ' });
            t.push_str(l.trim_start());
        }
        i += 1;
    }
    for (it, t) in items.iter_mut().zip(&texts) {
        it.text = inline(t.trim_end());
    }
    (Block::List(items), i)
}

/// Are these lines meant as lines (an address, a signature, a verse), or is
/// it one text that was wrapped? Markdown makes one line of both; nobody wraps
/// where the next word had ample room.
fn meant_as_lines(lines: &[&str]) -> bool {
    let len = |s: &str| s.trim().chars().filter(|c| !matches!(c, '*' | '_' | '`')).count();
    let room = lines.windows(2).filter(|w| len(w[0]) + 1 + w[1].split_whitespace().next().map_or(0, len) <= 50).count();
    lines.len() > 1 && room * 2 >= lines.len() - 1
}

fn paragraph(lines: &[&str]) -> Block {
    let mut t = String::new();
    let own = meant_as_lines(lines);
    for (n, l) in lines.iter().enumerate() {
        let hard = own || l.ends_with("  ") || l.ends_with('\\');
        t.push_str(l.trim().trim_end_matches('\\'));
        if n + 1 < lines.len() {
            t.push(if hard { '\n' } else { ' ' });
        }
    }
    let mut align = Align::None;
    for (open, close, a) in [("<center>", "</center>", Align::Center), ("->", "<-", Align::Center), ("<right>", "</right>", Align::Right)] {
        if let Some(r) = t.strip_prefix(open).and_then(|r| r.strip_suffix(close)) {
            align = a;
            t = r.trim().to_string();
            break;
        }
    }
    // a picture alone is a picture; in the middle of words it's its description
    if let Some(r) = t.strip_prefix("![") {
        if let Some((alt, rest)) = r.split_once("](") {
            if let Some(path) = rest.strip_suffix(')').filter(|p| !p.contains(')') || p.contains('(')) {
                let path = path.split(" \"").next().unwrap_or(path).trim();
                return Block::Image { path: path.trim_matches(['<', '>']).into(), alt: alt.into() };
            }
        }
    }
    Block::Para(inline(&t), align)
}

/// The words of a line, each with how it is set.
pub fn inline(s: &str) -> Vec<Span> {
    let mut out: Vec<Span> = Vec::new();
    walk(s, &Span::default(), &mut out);
    out
}

fn put(out: &mut Vec<Span>, style: &Span, text: &str) {
    if text.is_empty() {
        return;
    }
    let like = |a: &Span| (a.bold, a.italic, a.strike, a.under, a.code, &a.link) == (style.bold, style.italic, style.strike, style.under, style.code, &style.link);
    match out.last_mut().filter(|l| like(l)) {
        Some(l) => l.text.push_str(text),
        None => out.push(Span { text: text.into(), ..style.clone() }),
    }
}

fn walk(s: &str, style: &Span, out: &mut Vec<Span>) {
    let mut i = 0;
    let mut marks = Marks::default();
    let mut plain = String::new();
    macro_rules! flush { () => { put(out, style, &std::mem::take(&mut plain)) }; }
    while i < s.len() {
        let rest = &s[i..];
        let c = rest.chars().next().unwrap_or(' ');
        match c {
            '\\' if rest[1..].starts_with(|c: char| c.is_ascii_punctuation()) => {
                plain.push_str(&rest[1..2]);
                i += 2;
                continue;
            }
            '`' => {
                let n = rest.chars().take_while(|c| *c == '`').count();
                let mark = &rest[..n];
                if let Some(e) = rest[n..].find(mark).filter(|e| *e > 0) {
                    flush!();
                    put(out, &Span { code: true, ..style.clone() }, rest[n..n + e].trim_matches(' '));
                    i += 2 * n + e;
                    continue;
                }
            }
            '!' if rest.starts_with("![") => {
                if let Some((alt, _, n)) = marks.link(s, i + 1) {
                    plain.push_str(alt);
                    i += 1 + n;
                    continue;
                }
            }
            '[' => {
                if let Some((text, url, n)) = marks.link(s, i) {
                    flush!();
                    walk(text, &Span { link: Some(url.into()), ..style.clone() }, out);
                    i += n;
                    continue;
                }
            }
            '<' => {
                let low = rest.get(..rest.len().min(8)).unwrap_or(rest).to_lowercase();
                if let Some(b) = ["<br>", "<br/>", "<br />"].iter().find(|b| low.starts_with(**b)) {
                    plain.push('\n');
                    i += b.len();
                    continue;
                }
                if low.starts_with("<u>") {
                    if let Some(e) = rest.find("</u>") {
                        flush!();
                        walk(&rest[3..e], &Span { under: true, ..style.clone() }, out);
                        i += e + 4;
                        continue;
                    }
                }
                if low.starts_with("<http") || low.starts_with("<mailto:") {
                    if let Some(e) = rest.find('>') {
                        flush!();
                        put(out, &Span { link: Some(rest[1..e].into()), ..style.clone() }, rest[1..e].trim_start_matches("mailto:"));
                        i += e + 1;
                        continue;
                    }
                }
            }
            'h' if style.link.is_none() && (rest.starts_with("https://") || rest.starts_with("http://")) && !s[..i].ends_with(char::is_alphanumeric) => {
                let n = rest.find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '|')).unwrap_or(rest.len());
                let mut u = rest[..n].trim_end_matches(['.', ',', ';', ':', '!', '?', '*', '\'']);
                if u.ends_with(')') && !u.contains('(') {
                    u = u.trim_end_matches(')');
                }
                flush!();
                put(out, &Span { link: Some(u.into()), ..style.clone() }, u);
                i += u.len();
                continue;
            }
            '*' | '_' | '~' => {
                let n = rest.chars().take_while(|x| *x == c).count();
                // (a line to sign on is one)
                if n > 3 {
                    plain.push_str(&rest[..n]);
                    i += n;
                    continue;
                }
                let ok = match c { '~' => n == 2, '_' => !s[..i].ends_with(char::is_alphanumeric), _ => true };
                let inner = &rest[n..];
                if ok && inner.chars().next().is_some_and(|c| !c.is_whitespace()) {
                    if let Some(e) = marks.closing(s, i + n, c, n) {
                        flush!();
                        let mut st = style.clone();
                        match (c, n) {
                            ('~', _) => st.strike = true,
                            (_, 1) => st.italic = true,
                            (_, 2) => st.bold = true,
                            _ => (st.bold, st.italic) = (true, true),
                        }
                        walk(&inner[..e], &st, out);
                        i += 2 * n + e;
                        continue;
                    }
                }
                plain.push_str(&rest[..n]);
                i += n;
                continue;
            }
            _ => {}
        }
        plain.push(c);
        i += c.len_utf8();
    }
    flush!();
}

/// How long a link or an emphasis can be: one in the other goes no deeper than that.
const FAR: usize = 6000;

/// Which mark of a line belongs to which. It is gone through once, when the first is met: a line of thousands that
/// belong to nothing takes no longer than any other.
#[derive(Default)]
struct Marks {
    /// Where each `[` and `(` that is closed is, and where it is closed.
    pairs: Option<Vec<(usize, usize)>>,
    /// The runs of `*`, `_`, `~` in their order, and for each kind of beginning the first that could still end it.
    runs: Option<Vec<Run>>,
    next: [usize; 18],
}

struct Run {
    at: usize,
    c: char,
    n: usize,
    /// Within an odd number of backticks: what begins outside of code ends outside of it.
    code: bool,
    ends: bool,
}

impl Marks {
    fn closed(&mut self, s: &str, open: usize) -> Option<usize> {
        let pairs = self.pairs.get_or_insert_with(|| {
            let (mut square, mut round, mut all) = (Vec::new(), Vec::new(), Vec::new());
            for (i, c) in s.bytes().enumerate() {
                match c {
                    b'[' => square.push(i),
                    b'(' => round.push(i),
                    b']' => all.extend(square.pop().map(|o| (o, i))),
                    b')' => all.extend(round.pop().map(|o| (o, i))),
                    _ => {}
                }
            }
            all.sort_unstable();
            all
        });
        let k = pairs.binary_search_by_key(&open, |p| p.0).ok()?;
        Some(pairs[k].1).filter(|e| e - open < FAR)
    }

    /// `[text](url)` at `at` → (text, url, its length)
    fn link<'a>(&mut self, s: &'a str, at: usize) -> Option<(&'a str, &'a str, usize)> {
        let end = self.closed(s, at)?;
        if !s[end + 1..].starts_with('(') {
            return None;
        }
        let close = self.closed(s, end + 1)?;
        let url = s[end + 2..close].split(" \"").next().unwrap_or("").trim().trim_matches(['<', '>']);
        Some((&s[at + 1..end], url, close + 1 - at))
    }

    /// Where the run of `n` marks that ends an emphasis begins, counted from its first word at `from`.
    fn closing(&mut self, s: &str, from: usize, c: char, n: usize) -> Option<usize> {
        let runs = self.runs.get_or_insert_with(|| {
            let (mut all, mut code, mut i) = (Vec::new(), false, 0);
            while let Some(x) = s[i..].chars().next() {
                match x {
                    '`' => code = !code,
                    '\\' => i += s[i + 1..].chars().next().map_or(0, char::len_utf8),
                    '*' | '_' | '~' => {
                        let n = s[i..].bytes().take_while(|y| *y == x as u8).count();
                        let inside_word = x == '_' && s[i + n..].chars().next().is_some_and(char::is_alphanumeric);
                        let ends = i > 0 && !s[..i].ends_with(char::is_whitespace) && !inside_word;
                        all.push(Run { at: i, c: x, n, code, ends });
                        i += n;
                        continue;
                    }
                    _ => {}
                }
                i += x.len_utf8();
            }
            all
        });
        let begun = runs.partition_point(|r| r.at < from).checked_sub(1).map(|k| &runs[k])?;
        let code = begun.code;
        // (beginnings come one after the other, so what couldn't end an earlier one of a kind can't end this one)
        let next = &mut self.next[(match c { '*' => 0, '_' => 6, _ => 12 }) + (n - 1) * 2 + usize::from(code)];
        while let Some(r) = runs.get(*next) {
            if r.at > from && r.c == c && r.code == code && r.ends && r.n >= n && (r.n == n || r.n >= 3 || n == 3) {
                return Some(r.at + r.n - n - from).filter(|e| *e < FAR);
            }
            *next += 1;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(s: &str) -> Vec<String> {
        inline(s).iter().map(|x| format!("{}{}{}{}{}{}{}", if x.bold { "b" } else { "" }, if x.italic { "i" } else { "" }, if x.strike { "s" } else { "" },
            if x.code { "c" } else { "" }, if x.under { "u" } else { "" }, if x.link.is_some() { "l" } else { "" }, format_args!(":{}", x.text))).collect()
    }

    #[test]
    fn words_are_set_as_written() {
        assert_eq!(set("a **b** *c* ***d*** ~~e~~ `f*g*` <u>h</u>"), [":a ", "b:b", ": ", "i:c", ": ", "bi:d", ": ", "s:e", ": ", "c:f*g*", ": ", "u:h"]);
        assert_eq!(set("**bold *both* more**"), ["b:bold ", "bi:both", "b: more"]);
        assert_eq!(set("snake_case_name and 2 * 3 * 4 = 24, 5 ** 2"), [":snake_case_name and 2 * 3 * 4 = 24, 5 ** 2"]);
        assert_eq!(set("see [the *site*](https://a.b/c_(d)) or https://x.y/z."), [":see ", "l:the ", "il:site", ": or ", "l:https://x.y/z", ":."]);
        assert_eq!(set(r"\*not\* 1\. a|b"), [":*not* 1. a|b"]);
        assert_eq!(set("**unclosed and _this too"), [":**unclosed and _this too"]);
        assert_eq!(set("*a `b* c` d* and **e *f* g** [h [i](j) k](l) (m) [n] *o"), ["i:a ", "ic:b* c", "i: d", ": and ", "b:e ", "bi:f", "b: g", ": ", "l:h ", "l:i", "l: k", ": (m) [n] *o"]);
        assert_eq!(set("**Größe:** 5 €"), ["b:Größe:", ": 5 €"]);
        assert_eq!(inline("one<br>two")[0].text, "one\ntwo");
    }

    #[test]
    fn an_address_stays_in_its_lines() {
        let text = |s: &str| match &parse(s).blocks[0] { Block::Para(t, _) => plain(t), b => panic!("{b:?}") };
        assert_eq!(text("Ana Kovač\nUlica 12\n21000 Split\n"), "Ana Kovač\nUlica 12\n21000 Split");
        assert_eq!(text("**Von:** Ana\n**Betreff:** Heizung ausgefallen in der Wohnung im dritten Stock seit Montag\nMit Grüßen\n"), "Von: Ana\nBetreff: Heizung ausgefallen in der Wohnung im dritten Stock seit Montag\nMit Grüßen");
        let wrapped = "The heating in my flat has been out of order since Monday, 21 December, and\nI could not reach you by telephone since then. Please have it repaired at\nonce.\n";
        assert_eq!(text(wrapped), wrapped.trim().replace('\n', " "));
    }

    #[test]
    fn a_document_in_its_parts() {
        let d = parse("---\ntitle: Plan\naccent: #aa3300\nlandscape: yes\n---\n# Plan\n\nFirst line\nsame paragraph.\n\n- one\n  goes on\n  - deeper\n- [x] done\n\n3. three\n4. four\n\n\
            | A | B |\n|---|--:|\n| x \\| y | 1 |\n| `a|b` |\n\n> said\n> twice\n\n```py\nprint(1)\n```\n---\n\\newpage\n![A cat](cat (1).png)\nchart: pie | Shares\n\n| k | v |\n|---|---|\n| a | 40% |\n| b | 60% |\n");
        assert_eq!((d.meta.title.as_str(), d.meta.accent.as_str(), d.meta.landscape), ("Plan", "AA3300", true));
        let k: Vec<&str> = d.blocks.iter().map(|b| match b {
            Block::Heading(..) => "h", Block::Para(..) => "p", Block::List(_) => "l", Block::Table(_) => "t", Block::Chart(_) => "chart", Block::Figures(_) => "fig", Block::Code(_) => "code",
            Block::Quote(_) => "q", Block::Image { .. } => "img", Block::Rule => "hr", Block::PageBreak => "pb" }).collect();
        assert_eq!(k, ["h", "p", "l", "t", "q", "code", "hr", "pb", "img", "chart"], "{:#?}", d.blocks);
        let Block::List(l) = &d.blocks[2] else { panic!() };
        assert_eq!(l.iter().map(|i| (i.level, i.number, i.task, plain(&i.text))).collect::<Vec<_>>(),
            [(0, None, None, "one goes on".to_string()), (1, None, None, "deeper".into()), (0, None, Some(true), "done".into()), (0, Some(3), None, "three".into()), (0, Some(4), None, "four".into())]);
        let Block::Table(t) = &d.blocks[3] else { panic!() };
        assert_eq!((plain(&t.rows[1][0]), plain(&t.rows[2][0]), t.rows[2].len(), t.align[1]), ("x | y".into(), "a|b".into(), 2, Align::Right));
        assert!(matches!(&d.blocks[8], Block::Image { path, .. } if path == "cat (1).png"));
    }

    #[test]
    fn anything_at_all_can_be_thrown_at_it() {
        for s in ["", "---", "---\n", "|", "|\n|-", "```", "- ", "> > >", "*", "**", "***", "[](", "![", "![](", "<", "`", "1.", "#", "#######", "é\\", "- a\n\n\n  b", "|a|\n|-|\n|", "chart: bar", "\\", "é_é_é"] {
            let _ = parse(s);
        }
    }

    #[test]
    fn figures_are_a_number_and_what_it_is() {
        let f = |l: &str| figures(l).unwrap().into_iter().map(|(a, b)| format!("{a}/{b}")).collect::<Vec<_>>().join(" ");
        assert_eq!(f("figures: €1.84M revenue in 2026 | 38% left after costs | 2.7× = online since June"), "€1.84M/revenue in 2026 38%/left after costs 2.7×/online since June");
        assert_eq!(f("**Numbers:** € 25,000 campaign | €1.8 million sales | about 3 people: hired"), "€ 25,000/campaign €1.8 million/sales about 3 people/hired");
        assert!(figures("Numbers: 3 and 4").is_none() && figures("the figures: a | b").is_none());
        let d = parse("## A\nfigures: 1 a | 2 b\n- x\n");
        assert!(matches!(&d.blocks[1], Block::Figures(v) if v.len() == 2) && matches!(d.blocks[2], Block::List(_)));
    }
}
