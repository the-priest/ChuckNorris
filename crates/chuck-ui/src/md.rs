//! Just enough Markdown for what a model writes: paragraphs, headings,
//! lists, quotes, tables, **bold**, *italic*, `code`, links and fenced code
//! blocks.

use chuck_core::escapes;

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
    /// A table: its header and rows, each cell as Pango markup, and which way each column leans.
    Table { head: Vec<String>, rows: Vec<Vec<String>>, lean: Vec<chuck_core::Lean> },
    /// A formula alone on its line.
    Formula(chuck_core::tex::Node),
}

/// What a line quotes: `> so`, `>so`, `>> what they quoted`. None: it is no
/// quote (`>50%`).
fn quoted(line: &str) -> Option<&str> {
    let mut said = None;
    let mut rest = line;
    while let Some(q) = rest.strip_prefix("&gt;") {
        if q.starts_with(|c: char| !c.is_whitespace() && !c.is_alphabetic() && !matches!(c, '&' | '*' | '`' | '"' | '[')) {
            break;
        }
        rest = q.trim_start();
        said = Some(rest);
    }
    said
}

pub fn escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

/// What an escaped text says.
pub fn unescape(s: &str) -> String {
    [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&apos;", "'"), ("&#39;", "'"), ("&amp;", "&")].iter().fold(s.to_string(), |t, (a, b)| t.replace(a, b))
}

/// What a piece of Pango markup says, without its marks.
pub fn plain(m: &str) -> String {
    let mut inside = false;
    let t: String = m.chars().filter(|c| match c { '<' => { inside = true; false } '>' => { let was = inside; inside = false; !was } _ => !inside }).collect();
    unescape(&t)
}

/// What a text begins with, as a line of plain words: no marks, and no `#` of a heading.
pub fn headline(text: &str) -> String {
    let line = text.lines().map(|l| l.trim().trim_start_matches(['#', '>', ' '])).find(|l| l.contains(char::is_alphanumeric)).unwrap_or_default();
    let line = ["- ", "* ", "+ "].iter().find_map(|m| line.strip_prefix(m)).unwrap_or(line);
    plain(&inline(&escape(line))).trim().to_string()
}

/// Inline marks on one escaped line: `code` (nothing inside it is styled),
/// **bold** and *italic* — across code too (`**run `x` now**`) — and links.
pub fn inline(line: &str) -> String {
    beside_code(line, emphasis)
}

/// What Chuck says of itself, in a line: only code is code in it (a command's stars and lines stay what they are).
pub fn coded(line: &str) -> String {
    // (in a line of words, letters all as wide as an m look bigger than they are)
    beside_code(&escape(line), str::to_string).replace("<tt>", "<span font_family=\"JetBrains Mono, monospace\" size=\"92%\">").replace("</tt>", "</span>")
}

/// How many ticks it begins with.
fn ticks(t: &str) -> usize {
    t.bytes().take_while(|b| *b == b'`').count()
}

/// `styled`, but for what stands between two ticks: that is code.
fn beside_code(line: &str, styled: fn(&str) -> String) -> String {
    // code spans step aside (as placeholders no mark or link can match) while the rest is styled
    let mut codes = Vec::new();
    let mut held = String::new();
    // the placeholders' own characters, should a reply contain them, can't pose as one
    let line = line.replace(['\u{E000}', '\u{E001}', '\u{E002}', '\u{E003}'], "\u{FFFD}");
    let mut rest = line.as_str();
    while let Some(a) = rest.find('`') {
        // (as many ticks end it as began it: ``a`b`` has one in it, and ``` alone is three ticks)
        let n = ticks(&rest[a..]);
        let within = &rest[a + n..];
        let mut from = 0;
        let end = std::iter::from_fn(|| {
            let i = from + within[from..].find('`')?;
            from = i + ticks(&within[i..]);
            Some((i, from - i))
        }).find(|(_, m)| *m == n).map(|(i, _)| i);
        let Some(end) = end else {
            held.push_str(&rest[..a + n]);
            rest = within;
            continue;
        };
        let code = &within[..end];
        let code = if n > 1 { code.strip_prefix(' ').and_then(|c| c.strip_suffix(' ')).unwrap_or(code) } else { code };
        held.push_str(&rest[..a]);
        held.push_str(&format!("\u{E000}{}\u{E001}", codes.len()));
        codes.push(format!("<tt>{code}</tt>"));
        rest = &within[end + n..];
    }
    held.push_str(rest);
    let mut out = styled(&held);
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

/// Its tags open and close as they should (what Pango wants, or it shows nothing).
fn balanced(m: &str) -> bool {
    let mut open: Vec<&str> = Vec::new();
    let mut rest = m;
    while let Some(a) = rest.find('<') {
        let Some(b) = rest[a..].find('>') else { return false };
        let tag = &rest[a + 1..a + b];
        match tag.strip_prefix('/') {
            Some(t) => if open.pop() != Some(t) { return false },
            None => open.push(tag.split(' ').next().unwrap_or("")),
        }
        rest = &rest[a + b + 1..];
    }
    open.is_empty()
}

fn emphasis(s: &str) -> String {
    use std::sync::OnceLock;
    static RX: OnceLock<[(regex::Regex, &str); 6]> = OnceLock::new();
    let rx = RX.get_or_init(|| [
        // ***x***, **x** with no space just inside the marks; *x* standing alone, not part of ** or a word; the same with _
        (r"\*\*\*([^*\s](?:[^*]*?[^*\s])?)\*\*\*", "<b><i>$1</i></b>"),
        (r"\*\*([^*\s](?:(?:[^*]|\*[^*])*?[^*\s])?)\*\*", "<b>$1</b>"),
        (r"(^|[^*\w])\*([^*\s](?:[^*]*?[^*\s])?)\*($|[^*\w])", "$1<i>$2</i>$3"),
        (r"(^|[^_\w/])__([^_\s](?:[^_]*?[^_\s])?)__($|[^_\w/])", "$1<b>$2</b>$3"),
        (r"(^|[^_\w/])_([^_\s](?:[^_]*?[^_\s])?)_($|[^_\w/])", "$1<i>$2</i>$3"),
        (r"~~([^~\s](?:[^~]*?[^~\s])?)~~", "<s>$1</s>"),
    ].map(|(p, to)| (regex::Regex::new(p).expect("a fixed pattern"), to)));
    // links step aside first: nothing in an address is a mark
    let mut held = Vec::new();
    let plain = links(s, &mut held);
    let mut m = plain.clone();
    for (r, to) in rx {
        let next = r.replace_all(&m, *to).into_owned();
        // (marks that cross each other stay as they were written)
        if balanced(&next) {
            m = next;
        }
    }
    put_back(m, &held)
}

fn put_back(m: String, held: &[String]) -> String {
    held.iter().enumerate().fold(m, |m, (i, l)| m.replacen(&format!("\u{E002}{i}\u{E003}"), l, 1))
}

/// `[text](https://…)`, `![picture](…)`, `<https://…>` and bare https://
/// addresses, as links you can click, each held back behind a placeholder.
/// (The line is already escaped, so an address's `&` is `&amp;` — as Pango wants it.)
fn links(s: &str, held: &mut Vec<String>) -> String {
    use std::sync::OnceLock;
    static RX: OnceLock<regex::Regex> = OnceLock::new();
    let rx = RX.get_or_init(|| regex::Regex::new(concat!(
        // (a source's number may stand in brackets of its own: [[1]](https://…))
        r#"!?\[((?:[^\[\]]|\[[^\[\]]*\])+)\]\((?:&lt;)?(https?://(?:[^\s()"\x{E000}-\x{E003}]|\([^\s()"\x{E000}-\x{E003}]*\))+?)(?:&gt;)?(?:\s+(?:"[^"]*"|'[^']*'))?\s*\)"#,
        r#"|&lt;(https?://[^\s"\x{E000}-\x{E003}]+?)&gt;"#,
        r#"|(https?://(?:[^\s<>()"\x{E000}-\x{E003}]|\([^\s<>()"\x{E000}-\x{E003}]*\))*(?:[^\s<>()".,;:!?'*_\x{E000}-\x{E003}]|\([^\s<>()"\x{E000}-\x{E003}]*\)))"#)).expect("a fixed pattern"));
    // (an address ends where code begins: the code's placeholder is never part of a link)
    rx.replace_all(s, |c: &regex::Captures| {
        let (url, words) = match (c.get(1), c.get(2), c.get(3).or(c.get(4))) {
            (Some(t), Some(u), _) => (u.as_str(), t.as_str().to_string()),
            (_, _, Some(u)) => (u.as_str(), String::new()),
            _ => return c[0].to_string(),
        };
        // (an escaped character at a bare address's end isn't its own: https://a.org&gt;)
        let cut = if words.is_empty() { ["&gt;", "&lt;", "&quot;"].iter().filter_map(|e| url.find(e)).min().unwrap_or(url.len()) } else { url.len() };
        let (url, after) = url.split_at(cut);
        // (one that is nothing but an address in brackets shows the address)
        held.push(format!("<a href=\"{url}\">{}</a>", if words.trim().is_empty() { url.to_string() } else { marked(&words) }));
        format!("\u{E002}{}\u{E003}{after}", held.len() - 1)
    }).into_owned()
}

/// A link's own words: bold and italic, no links in them.
fn marked(words: &str) -> String {
    let w = words.replace("https://", "https:/\u{200b}/").replace("http://", "http:/\u{200b}/");
    if w.contains(['*', '_', '~']) { emphasis(&w) } else { w }
}

/// What a web page's text brings along: `&nbsp;`, `&#39;`, `<br>`, `<b>…</b>`.
/// A line with `code` in it is left alone.
fn unhtml(line: &str) -> std::borrow::Cow<'_, str> {
    use std::sync::OnceLock;
    if line.contains('`') || !line.contains(['&', '<']) {
        return line.into();
    }
    static RX: OnceLock<(regex::Regex, regex::Regex, Vec<(regex::Regex, &str)>)> = OnceLock::new();
    let (char, br, tags) = RX.get_or_init(|| {
        let re = |p: &str| regex::Regex::new(p).expect("a fixed pattern");
        let mut tags = vec![(re(r"(?i)<(?:/?details|summary)>"), ""), (re(r"(?i)</summary>"), "")];
        for (t, mark) in [("b", "**$1**"), ("strong", "**$1**"), ("i", "*$1*"), ("em", "*$1*"), ("s", "~~$1~~"), ("del", "~~$1~~"), ("u", "$1"), ("sub", "$1"), ("sup", "$1"),
                          ("small", "$1"), ("center", "$1"), ("span", "$1"), ("div", "$1"), ("font", "$1"), ("p", "$1"), ("mark", "$1"), ("kbd", "$1")] {
            tags.push((re(&format!(r"(?i)<{t}(?:\s[^<>]*)?>([^<>]*)</{t}>")), mark));
        }
        (re(r"&(#[0-9]{1,7}|#[xX][0-9a-fA-F]{1,6}|[A-Za-z]{2,8});"), re(r"(?i)\s*<br\s*/?>\s*"), tags)
    });
    let mut t = line.to_string();
    for (r, to) in tags {
        t = r.replace_all(&t, *to).into_owned();
    }
    let t = br.replace_all(&t, "\n");
    char.replace_all(&t, |c: &regex::Captures| {
        let n = &c[1];
        let code = n.strip_prefix('#').and_then(|n| n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok()));
        match (code.and_then(char::from_u32), n) {
            (Some(ch), _) if !ch.is_control() => ch.to_string(),
            (_, "nbsp") => " ".into(), (_, "amp") => "&".into(), (_, "lt") => "<".into(), (_, "gt") => ">".into(), (_, "quot") => "\"".into(), (_, "apos") => "'".into(),
            (_, "ndash") => "–".into(), (_, "mdash") => "—".into(), (_, "hellip") => "…".into(), (_, "lsquo") => "‘".into(), (_, "rsquo") => "’".into(),
            (_, "ldquo") => "“".into(), (_, "rdquo") => "”".into(), (_, "bull") => "•".into(), (_, "middot") => "·".into(), (_, "euro") => "€".into(),
            (_, "pound") => "£".into(), (_, "deg") => "°".into(), (_, "times") => "×".into(), (_, "copy") => "©".into(), (_, "reg") => "®".into(), (_, "trade") => "™".into(),
            _ => c[0].to_string(),
        }
    }).into_owned().into()
}

/// Where a text of several pages can be parted: at the first empty line after
/// a page of it.
fn page(t: &str) -> Option<usize> {
    let from = (2500..t.len()).find(|i| t.is_char_boundary(*i))?;
    t[from..].find("\n\n").map(|i| from + i)
}

/// More letters than this without a blank between them are nothing to read: a key, a picture as text.
const ENDLESS: usize = 3000;

/// (Chinese, Japanese and Thai have no blanks, and are words all the same. Of a link only what it is called is seen.)
fn endless(w: &str, most: usize) -> bool {
    w.len() > most && !w.contains("](") && w.bytes().filter(u8::is_ascii).count() * 10 > w.len() * 9
}

/// An endless word stands in a block of its own, that doesn't wrap and can be copied. Where to break it in a line is
/// tried again for each line of it: one of 40,000 letters stopped the window for thirteen seconds.
fn set_apart(text: &str) -> std::borrow::Cow<'_, str> {
    let is = |w: &str| endless(w, ENDLESS);
    if !text.split(char::is_whitespace).any(is) {
        return text.into();
    }
    let (mut out, mut open) = (String::with_capacity(text.len() + 64), None::<usize>);
    for line in text.split_inclusive('\n') {
        let t = line.trim_start();
        let was = open;
        open = match (open, fence(t.trim_end())) { (None, f) => f, (Some(n), _) if ends(line, n) => None, (o, _) => o };
        // (a table's cells are cut where they are read)
        if was.is_some() || open.is_some() || t.starts_with('|') {
            out.push_str(line);
            continue;
        }
        let mut rest = line;
        while let Some(w) = rest.split(char::is_whitespace).find(|w| is(w)) {
            let at = w.as_ptr() as usize - rest.as_ptr() as usize;
            let (before, word) = (rest[..at].trim_end(), w.trim_matches('`'));
            // (a bullet or a # with nothing behind it says nothing)
            if !before.trim_start().trim_end_matches(['.', ')']).chars().all(|c| "-*+•#>".contains(c) || c.is_ascii_digit()) {
                out.push_str(before);
            }
            out.push_str(&format!("\n````\n{word}\n````\n"));
            rest = rest[at + w.len()..].trim_start_matches([' ', '\t']);
        }
        out.push_str(rest);
    }
    out.into()
}

/// Where there is no room for a block: of an endless word its beginning.
pub fn cut_words(s: &str) -> std::borrow::Cow<'_, str> {
    if !s.split(char::is_whitespace).any(|w| endless(w, 1000)) {
        return s.into();
    }
    s.split_inclusive(char::is_whitespace).map(|w| {
        let word = w.trim_end();
        if !endless(word, 1000) {
            return w.to_string();
        }
        let ticks = if word.starts_with('`') && word.ends_with('`') { "`" } else { "" };
        format!("{}…{ticks}{}", word.chars().take(300).collect::<String>(), &w[word.len()..])
    }).collect::<String>().into()
}

/// How many ticks open a block of code here.
fn fence(t: &str) -> Option<usize> {
    let n = ticks(t);
    (n >= 3 && !t[n..].contains('`')).then_some(n)
}

/// (it ends where a line has nothing but as many ticks: a longer fence holds shorter ones)
fn ends(l: &str, ticks: usize) -> bool {
    l.trim().len() >= ticks && l.trim().chars().all(|c| c == '`')
}

/// The code from the line that opens it to the one that ends it.
fn fenced<'a>(line: &str, ticks: usize, lines: &mut impl Iterator<Item = &'a str>) -> Option<Part> {
    let t = line.trim_start();
    // (a block that belongs to a list's item stands as far in as the item's words)
    let inside = line.len() - t.len();
    let code: Vec<&str> = lines.map(|l| &l[l.bytes().take(inside).take_while(|b| matches!(b, b' ' | b'\t')).count()..]).take_while(|l| !ends(l, ticks)).collect();
    let (from, to) = (code.iter().take_while(|l| l.trim().is_empty()).count(), code.iter().rev().take_while(|l| l.trim().is_empty()).count());
    (from < code.len()).then(|| Part::Code { lang: t[ticks..].trim().to_string(), text: code[from..code.len() - to].join("\n") })
}

/// What someone typed or pasted, as they wrote it: only code and addresses
/// are more than words (`2*3*4`, `# this`, `- that` stay what they are).
pub fn own(text: &str) -> Vec<Part> {
    let text = set_apart(&chuck_tools::close_up(&crate::shown(text))).into_owned();
    let addresses = |s: &str| { let mut held = Vec::new(); let m = links(s, &mut held); put_back(m, &held) };
    let mut parts: Vec<Part> = Vec::new();
    let mut lines = text.lines();
    let mut prose = Vec::new();
    let flush = |prose: &mut Vec<String>, parts: &mut Vec<Part>| {
        let t = prose.join("\n");
        if !t.trim().is_empty() {
            parts.push(Part::Prose(t.trim_matches('\n').to_string()));
        }
        prose.clear();
    };
    while let Some(line) = lines.next() {
        match fence(line.trim_start()).filter(|n| lines.clone().any(|l| ends(l, *n))) {
            Some(ticks) => {
                flush(&mut prose, &mut parts);
                parts.extend(fenced(line, ticks, &mut lines));
            }
            None => prose.push(beside_code(&escape(line), addresses)),
        }
    }
    flush(&mut prose, &mut parts);
    parts
}

/// The beginning of a long text (a log, a whole letter), if it is one.
pub fn beginning(text: &str) -> Option<String> {
    let long = text.lines().count() > 16 || text.chars().count() > 1600;
    let mut t = text.lines().take(10).collect::<Vec<_>>().join("\n");
    if let Some((i, _)) = t.char_indices().nth(1000) {
        t.truncate(t[..i].rfind(char::is_whitespace).filter(|n| *n > i / 2).unwrap_or(i));
    }
    let mut open = None;
    for l in t.lines() {
        open = match (open, fence(l.trim_start())) { (None, f) => f, (Some(n), _) if ends(l, n) => None, (o, _) => o };
    }
    let end = open.map_or(String::new(), |n| format!("\n{}", "`".repeat(n)));
    long.then(|| format!("{}{}…{end}", t.trim_end(), if open.is_some() { "\n" } else { " " }))
}

/// The first `n` characters of a reply that is still coming, as far as they can be shown: up to the end of a word, and
/// not in the middle of what stands between two marks. A `**` whose other half isn't there yet would be seen as two stars.
pub fn so_far(text: &str, n: usize) -> &str {
    let mut at = text.char_indices().nth(n).map_or(text.len(), |(i, _)| i);
    if at < text.len() && !text[at..].starts_with(char::is_whitespace) {
        // (some languages have no spaces)
        at = text[..at].char_indices().rev().take(24).find(|(_, c)| c.is_whitespace()).map_or(at, |(i, _)| i);
    }
    let line = text[..at].rfind('\n').map_or(0, |i| i + 1);
    let end = text[line..].find('\n').map_or(text.len(), |i| line + i);
    let l = text[line..at].trim_start();
    // a row of a table, the line that opens a block, a mark without its words: all of it, or nothing yet
    let row = |l: &str| l.trim_start().starts_with('|');
    let opens = fence(text[line..end].trim_start()).is_some() || !l.is_empty() && l.len() < 3 && l.chars().all(|c| c == '`');
    let whole = at == end && end < text.len() || !(row(l) || opens || l.trim_end().chars().all(|c| "#>-*+.0123456789 \t".contains(c)));
    if !whole || row(l) {
        let t = text[..if whole { at } else { line }].trim_end_matches('\n');
        // (the first row of a table is one once the line below it has come)
        let last = t.rfind('\n').map_or(0, |i| i + 1);
        return if row(&t[last..]) && !row(t[..last].lines().last().unwrap_or("")) { t[..last].trim_end_matches('\n') } else { t };
    }
    // (in a block of code a star is a star)
    let mut open = None;
    for l in text[..line].lines() {
        match open {
            Some(n) => if ends(l, n) { open = None },
            None => open = fence(l.trim_start()),
        }
    }
    if open.is_some() || opens {
        return &text[..at];
    }
    for _ in 0..6 {
        let Some((from, mark)) = half(&text[line..at]) else { break };
        // its other half has come: up to there
        let after = (line + from + mark.len()).max(at.min(end));
        let close = if mark == "[" { ")" } else { mark };
        match text[after..end].find(close) {
            Some(i) if mark != "[" || text[line + from..after + i].contains("](") => at = after + i + close.len(),
            _ => return text[..line + from].trim_end_matches(' '),
        }
    }
    &text[..at]
}

/// The first mark in a line that has no other half: where it is, and which.
fn half(l: &str) -> Option<(usize, &'static str)> {
    let mut open: Vec<(usize, &'static str)> = Vec::new();
    let mut i = 0;
    let mut before = ' ';
    while let Some(c) = l[i..].chars().next() {
        let code = open.last().is_some_and(|o| o.1 == "`");
        let mark = if l[i..].starts_with('`') { Some("`") } else if code { None } else {
            ["**", "~~", "*", "["].into_iter().find(|m| l[i..].starts_with(m))
        };
        match mark {
            Some("[") => {
                let link = l[i..].find(']').map(|e| (e, l[i + e + 1..].starts_with('('), l[i + e + 1..].contains(')')));
                match link {
                    Some((e, true, true)) => {
                        i += e + 1 + l[i + e + 1..].find(')').unwrap_or(0);
                    }
                    Some((_, false, _)) if !l.ends_with(']') => {}
                    _ => return Some(open.first().copied().unwrap_or((i, "["))),
                }
            }
            Some(m) => {
                let word = l[i + m.len()..].chars().next().is_some_and(|c| !c.is_whitespace());
                if let Some(p) = open.iter().rposition(|o| o.1 == m) {
                    open.truncate(p);
                } else if m == "`" || (word || i + m.len() == l.len()) && !before.is_alphanumeric() && before != '\\' {
                    open.push((i, m));
                }
                i += m.len();
                before = '*';
                continue;
            }
            None => {}
        }
        let c = if i < l.len() { l[i..].chars().next().unwrap_or(c) } else { break };
        before = c;
        i += c.len_utf8();
    }
    open.first().copied()
}

/// Parse a reply.
pub fn parse(text: &str) -> Vec<Part> {
    // (no holes: a news page's empty lines, a model's endless ones)
    let (text, formulas) = crate::formula::hold(&set_apart(&chuck_tools::close_up(&crate::shown(text))));
    let text = text.as_str();
    let cell = |c: &String| inline(&escape(&unhtml(&escapes::hold(&cut_words(c)))));
    let mut parts = Vec::new();
    let mut prose: Vec<String> = Vec::new();
    let mut lines = text.lines().peekable();
    let flush = |prose: &mut Vec<String>, parts: &mut Vec<Part>| {
        // blank lines around go, a first bullet keeps its indent
        let joined = prose.join("\n");
        let mut rest = joined.trim_end().trim_start_matches('\n');
        // (pages of it are several texts: the last grows, the others needn't be laid out again)
        while let Some(i) = page(rest) {
            parts.push(Part::Prose(rest[..i].to_string()));
            rest = rest[i..].trim_start_matches('\n');
        }
        if !rest.trim().is_empty() {
            parts.push(Part::Prose(rest.to_string()));
        }
        prose.clear();
    };
    while let Some(line) = lines.next() {
        let t = line.trim_start();
        if let Some(f) = formulas.alone(t) {
            flush(&mut prose, &mut parts);
            parts.push(Part::Formula(f.clone()));
            continue;
        }
        // a table: a row of cells, then its rule line, then rows
        let framed = t.starts_with('|');
        if line.contains('|') && lines.peek().is_some_and(|n| table_rule(n) && (framed || n.contains('|'))) {
            flush(&mut prose, &mut parts);
            let head: Vec<String> = cells(line).iter().map(cell).collect();
            let rule = lines.next().map(cells).unwrap_or_default();
            let (mut rows, mut raw) = (Vec::new(), Vec::new());
            while let Some(n) = lines.peek().filter(|n| if framed { n.trim_start().starts_with('|') } else { n.contains('|') }) {
                let written = cells(n);
                let mut r: Vec<String> = written.iter().map(cell).collect();
                r.resize(head.len().max(r.len()), String::new());
                rows.push(r);
                raw.push(written);
                lines.next();
            }
            parts.push(Part::Table { head, rows, lean: chuck_core::leans(&rule, &raw) });
            continue;
        }
        if let Some(ticks) = fence(t) {
            flush(&mut prose, &mut parts);
            parts.extend(fenced(line, ticks, &mut lines));
            continue;
        }
        let e = escape(&unhtml(&escapes::hold(line)));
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
            // (numbers after bullets, at the edge, are a list of their own)
            let number = |m: &str| m.ends_with('.');
            let same = |l: &[(usize, String, String)]| it.0 > 0 || l.iter().rev().find(|i| i.0 == 0).is_none_or(|i| number(&i.1) == number(&it.1));
            match parts.last_mut() {
                Some(Part::List(l)) if more && same(l) => l.push(it),
                _ => parts.push(Part::List(vec![it])),
            }
        } else if let Some((n, h)) = ["# ", "## ", "### ", "#### ", "##### ", "###### "].iter().find_map(|p| te.strip_prefix(p).map(|h| (p.len() - 1, h))) {
            flush(&mut prose, &mut parts);
            // a heading that is all bold says so twice
            let h = h.trim();
            let h = h.strip_prefix("**").and_then(|x| x.strip_suffix("**")).filter(|x| !x.contains("**")).unwrap_or(h);
            parts.push(Part::Heading { level: n as u8, text: inline(h) });
        } else if let Some(q) = quoted(te) {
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
    let whole = |m: &mut String| {
        if let std::borrow::Cow::Owned(t) = escapes::put(m, |c| escape(&c.to_string())) {
            *m = t;
        }
        formulas.put(m, false);
    };
    for p in &mut parts {
        match p {
            Part::Prose(m) | Part::Quote(m) | Part::Heading { text: m, .. } => whole(m),
            Part::List(l) => l.iter_mut().for_each(|i| whole(&mut i.2)),
            Part::Table { head, rows, .. } => head.iter_mut().chain(rows.iter_mut().flatten()).for_each(whole),
            Part::Code { text, .. } => formulas.put(text, true),
            Part::Rule | Part::Formula(_) => {}
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    /// However much of a reply is shown while it comes, no mark is seen that will be gone in the next moment.
    #[test]
    fn an_endless_word_stands_apart() {
        let key = "Ab3/".repeat(5000);
        let code = |t: &str| Part::Code { lang: String::new(), text: t.into() };
        for t in [format!("the key is {key} and no more"), format!("the key is `{key}` and no more")] {
            assert_eq!(parse(&t), [Part::Prose("the key is".into()), code(&key), Part::Prose("and no more".into())]);
            assert_eq!(own(&t), [Part::Prose("the key is".into()), code(&key), Part::Prose("and no more".into())]);
        }
        assert_eq!(parse(&format!("- {key}\n- two")), [code(&key), Part::List(vec![(0, "•".into(), "two".into())])]);
        assert_eq!(parse(&format!("# {key}")), [code(&key)]);
        // what has its place already, and what are words in a writing without blanks, stay as they are
        for t in [format!("```\n{key}\n```"), "漢字".repeat(4000), format!("[the picture](data:image/png;base64,{key})"), "word ".repeat(9000)] {
            assert_eq!(set_apart(&t), t);
        }
        // a table's cell shows its beginning
        let Part::Table { rows, .. } = &parse(&format!("| a | b |\n|---|---|\n| {key} | x |"))[0] else { panic!("a table") };
        assert!(rows[0][0].len() < 400 && rows[0][0].ends_with('…'), "{}", rows[0][0].len());
        assert_eq!(cut_words(&format!("no such file: {key} ok")), format!("no such file: {}… ok", "Ab3/".repeat(75)));
    }

    #[test]
    fn a_notice_has_code_in_it_and_nothing_else() {
        assert_eq!(coded("Deletes: `rm **/*_old_*` & more"), "Deletes: <span font_family=\"JetBrains Mono, monospace\" size=\"92%\">rm **/*_old_*</span> &amp; more");
        assert!(coded("Deletes: `` rm `cat <x>` ``").contains(">rm `cat &lt;x&gt;`</span>"));
        assert_eq!(coded("**a** _b_ `c"), "**a** _b_ `c");
    }

    #[test]
    fn what_flows_shows_no_half_marks() {
        let t = "Here is **what I found** in `src/a b.rs` and *two* more, see [the docs](https://a.org/x-y).\n\n## The heading **here**\n\n- one `x *y* z`\n- **two** 3 * 4 * 5\n\n\
            | a | b |\n|---|---|\n| **c d** | e |\n\n```python\nx = a ** b\nprint('`')\n```\n\nA list[0] and 2 ** 3, and 漢字漢字漢字漢字漢字漢字漢字漢字漢字漢字。 The end of **it all**.";
        let all = t.chars().count();
        let mut longest = 0;
        for n in 0..=all {
            let s = super::so_far(t, n);
            assert!(t.starts_with(s), "{s:?}");
            for p in super::parse(s) {
                let shown = match p {
                    super::Part::Prose(p) | super::Part::Heading { text: p, .. } => p,
                    super::Part::List(l) => l.into_iter().map(|i| i.2).collect::<Vec<_>>().join("\n"),
                    _ => continue,
                };
                let bare = shown.replace("3 * 4 * 5", "").replace("3 * 4 *", "").replace("3 * 4", "").replace("3 *", "").replace("2 ** 3", "").replace("2 **", "").replace("x *y* z", "");
                assert!(!bare.contains(['*', '`', '#', '|']) && !bare.contains("[the"), "at {n}: {bare:?} of {s:?}");
            }
            longest = longest.max(s.len());
        }
        assert_eq!(super::so_far(t, all), t);
        assert_eq!(super::so_far("Some words here", 7), "Some");
        for n in [9, 99] {
            assert_eq!(super::so_far("a **bold thing", n), "a", "its other half hasn't come");
        }
        assert_eq!(super::so_far("a\n\n``", 99), "a", "a block begins there");
        assert_eq!(super::so_far("a **bold thing** b", 9), "a **bold thing**");
    }

    #[test]
    fn escaped_marks_are_drawn_as_what_they_are() {
        let one = |s: &str| match &super::parse(s)[..] { [super::Part::Prose(p)] => p.clone(), o => panic!("{s}: {o:?}") };
        for (written, drawn) in [
            (r"5 \* 3 \* 2, snake\_case\_name and \*not leaning\*", "5 * 3 * 2, snake_case_name and *not leaning*"),
            (r"**\*bold star\*** and `a\*b`", r"<b>*bold star*</b> and <tt>a\*b</tt>"),
            (r"a \< b \& c", "a &lt; b &amp; c"), (r"1\. no list", "1. no list"), (r"\- no item", "- no item"), (r"\# no heading", "# no heading"),
            (r"C:\Users\_new", r"C:\Users\_new"), (r"see https://a.org/x\_y here", "see <a href=\"https://a.org/x_y\">https://a.org/x_y</a> here"),
            ("There is no folder `a&b`.", "There is no folder <tt>a&amp;b</tt>."),
        ] {
            assert_eq!(one(written), drawn, "{written}");
        }
        // a title in a card: only words, whatever is in it
        for t in ["m1m code **bold", "a_b_c & <b>d</b> &amp;", "[x](a.org) [1] `y` $5 $6"] {
            assert_eq!(one(&format!("One is in **{}**: open it.", chuck_core::escapes::plain(t))), format!("One is in <b>{}</b>: open it.", super::escape(t)));
        }
        let table = super::parse("| a |\n|---|\n| x\\_y\\* |");
        assert!(matches!(&table[..], [super::Part::Table { rows, .. }] if rows[0][0] == "x_y*"), "{table:?}");
    }

    use super::*;
    use chuck_core::Lean;

    fn item(depth: usize, mark: &str, words: &str) -> (usize, String, String) {
        (depth, mark.into(), words.into())
    }

    #[test]
    fn what_you_write_stays_what_you_wrote() {
        let code = |lang: &str, t: &str| Part::Code { lang: lang.into(), text: t.into() };
        assert_eq!(own("# is `a<b>` *fine*?\n- 2*3*4 __x__\n\n```python\nprint(1)\n```\n| a | b |\nsee https://a.org/x_y_z."),
                   vec![Part::Prose("# is <tt>a&lt;b&gt;</tt> *fine*?\n- 2*3*4 __x__".into()), code("python", "print(1)"),
                        Part::Prose("| a | b |\nsee <a href=\"https://a.org/x_y_z\">https://a.org/x_y_z</a>.".into())]);
        // (three ticks that open nothing are three ticks, and two hold one)
        assert_eq!(inline("``a`b`` and `` `c` `` and ` d"), "<tt>a`b</tt> and <tt>`c`</tt> and ` d");
        assert_eq!(own("use ``` for code"), vec![Part::Prose("use ``` for code".into())]);
        assert_eq!(own("```\nnever ended"), vec![Part::Prose("```\nnever ended".into())]);
        assert!(own(" \n\n").is_empty());
        // a long one: its beginning, with the code it is cut in closed again
        assert_eq!(beginning(&"line\n".repeat(16)), None);
        assert_eq!(beginning(&"line\n".repeat(17)).unwrap(), format!("{}line …", "line\n".repeat(9)));
        let cut = beginning(&format!("look:\n```sh\n{}```", "ls\n".repeat(40))).unwrap();
        assert_eq!(own(&cut), vec![Part::Prose("look:".into()), code("sh", &format!("{}…", "ls\n".repeat(8)))]);
        let words = beginning(&"word ".repeat(500)).unwrap();
        assert!(words.ends_with("word …") && words.len() < 1010, "{words}");
        assert!(beginning(&"x".repeat(5000)).unwrap().chars().count() < 1010);
    }

    #[test]
    fn a_text_has_a_line_for_its_name() {
        for (text, line) in [("## Disk / is **41%** full; `bluetooth.service` failed\n\nmore", "Disk / is 41% full; bluetooth.service failed"), ("\n- *one* <b>\n- two", "one <b>"), ("> said & done", "said & done"),
                             ("[the log](https://a.b/c) says", "the log says"), ("---\n\nplain", "plain"), ("2 * 3 * 4", "2 * 3 * 4"), ("", ""), ("```\ncode", "code")] {
            assert_eq!(headline(text), line, "{text}");
        }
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
                       vec!["Ctx".into(), "256K".into(), "".into()]], lean: vec![Lean::Left, Lean::Right, Lean::Middle] });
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
        assert_eq!(parse("1. one\n   - in it\n2. two\n\n- other\n- list").len(), 2);
        assert_eq!(parse("1. so:\n   ```sh\n   a\n     b\n   ```")[1], Part::Code { lang: "sh".into(), text: "a\n  b".into() });
        assert_eq!(parse("> a\n> b"), vec![Part::Quote("a\nb".into())]);
        assert_eq!(parse("> a\n>> b\n>\n> > c\n>d"), vec![Part::Quote("a\nb\n\nc\nd".into())]);
        assert_eq!(parse(">50% of them"), vec![Part::Prose("&gt;50% of them".into())]);
    }

    #[test]
    fn what_a_page_brings_along_is_read_not_shown() {
        for (t, m) in [("AT&amp;T said &quot;no&quot;&nbsp;&#8211; it&#39;s off", "AT&amp;T said \"no\" – it's off"), ("a<br>b<br/>c", "a\nb\nc"), ("<b>Now</b> and <em>then</em>", "<b>Now</b> and <i>then</i>"),
                       ("a **b *c* d** e", "a <b>b <i>c</i> d</b> e"), ("***x***, __y__, _z_, ~~w~~", "<b><i>x</i></b>, <b>y</b>, <i>z</i>, <s>w</s>"), ("snake_case_name and _x", "snake_case_name and _x"),
                       ("use `<br>` or `&nbsp;`", "use <tt>&lt;br&gt;</tt> or <tt>&amp;nbsp;</tt>"), ("a <p> tag, x < y", "a &lt;p&gt; tag, x &lt; y"), ("a &foo; b", "a &amp;foo; b"),
                       ("one\n\n \n\u{200b}\n&nbsp;\n<br>\n\n\ntwo\n\u{feff}\n\n", "one\n\ntwo")] {
            assert_eq!(parse(t), vec![Part::Prose(m.into())], "{t}");
        }
        assert_eq!(parse("Team | Points\n--- | ---\nA | 3<br>of 4\nafter"), vec![Part::Table { head: vec!["Team".into(), "Points".into()], rows: vec![vec!["A".into(), "3\nof 4".into()]], lean: vec![Lean::Left; 2] },
                                                                              Part::Prose("after".into())]);
        assert_eq!(parse("````md\n```\nx\n```\n````\nafter"), vec![Part::Code { lang: "md".into(), text: "```\nx\n```".into() }, Part::Prose("after".into())]);
        assert_eq!(parse("```\n\n\n  x\n\n\n\n```"), vec![Part::Code { lang: "".into(), text: "  x".into() }]);
    }

    #[test]
    fn links_are_clickable() {
        assert_eq!(parse("see [the docs](https://docs.python.org/3/library/functions.html#int)."),
                   vec![Part::Prose("see <a href=\"https://docs.python.org/3/library/functions.html#int\">the docs</a>.".into())]);
        assert_eq!(parse("from https://a.org/x?q=1&r=2, and http://b.org."),
                   vec![Part::Prose("from <a href=\"https://a.org/x?q=1&amp;r=2\">https://a.org/x?q=1&amp;r=2</a>, and \
                                     <a href=\"http://b.org\">http://b.org</a>.".into())]);
        assert_eq!(parse("`https://in.code`"), vec![Part::Prose("<tt>https://in.code</tt>".into())]);
        // the ways a source is given
        let a = |u: &str, t: &str| format!("<a href=\"{u}\">{t}</a>");
        for (t, m) in [("It rained [[1]](https://a.org/x).", format!("It rained {}.", a("https://a.org/x", "[1]"))),
                       ("[Foo](https://en.wikipedia.org/wiki/Foo_(bar)), next", format!("{}, next", a("https://en.wikipedia.org/wiki/Foo_(bar)", "Foo"))),
                       ("see https://en.wikipedia.org/wiki/Foo_(bar).", format!("see {}.", a("https://en.wikipedia.org/wiki/Foo_(bar)", "https://en.wikipedia.org/wiki/Foo_(bar)"))),
                       ("(see https://a.org/b)", format!("(see {})", a("https://a.org/b", "https://a.org/b"))), ("<https://a.org/b>", a("https://a.org/b", "https://a.org/b")),
                       ("[A](https://a.org/b \"The title\")", a("https://a.org/b", "A")), ("![A cat](https://a.org/c.png)", a("https://a.org/c.png", "A cat")),
                       ("[**Bold** one](https://a.org/a_b_c)", a("https://a.org/a_b_c", "<b>Bold</b> one")), ("**[A](https://a.org/_x_)**", format!("<b>{}</b>", a("https://a.org/_x_", "A"))),
                       ("**Source:** https://a.org/x**", format!("<b>Source:</b> {}**", a("https://a.org/x", "https://a.org/x")))] {
            assert_eq!(parse(t), vec![Part::Prose(m)], "{t}");
        }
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
        "word", "Qwen3.5", "9B", ":", "~", "\t", "\r", "~~", "__", "***", "<br>", "&nbsp;", "&#39;", "&#60;", "&#x3c;b&#x3e;", "[[1]](https://c.org/a_(b)_c)", "![x](https://d.org)",
        "<https://e.org>", "\u{E002}0\u{E003}", "````", "<b>x</b>", "</summary>", "\u{200b}", "\u{2028}",
        "\\(", "\\)", "\\[", "\\]", "$", "$$", "$x^2$", "\\frac{a}{b}", "\\(\\sqrt{x<1}\\)", "\\[\\text{a & b}\\]", "^", "{", "}", "\u{E004}0\u{E005}", "\u{E006}1\u{E005}"];

    /// A page pasted in, or an AI that lost the thread: read soon, whatever is in it.
    #[test]
    fn no_text_is_slow_to_read() {
        for unit in ["Some words, **bold** and `code`, in a sentence.\n", "word ", "`", "```\n", "*a **b ", "[", "[a](https://b.org) ", "https://b.org/x ", "| a | b |\n", "|", "> ", "- x\n", "<b>", "&lt;", "_a ", "~~", "`c` ", "&amp; `", "<https://", "[[1]", "((", "\\(x\\) ", "$x$ ", "\\[", "$$", "\\(\\frac{", "$\\sqrt"] {
            for nl in ["", "\n"] {
                let s = format!("{unit}{nl}").repeat(60_000 / (unit.len() + nl.len()));
                let t0 = std::time::Instant::now();
                parse(&s);
                assert!(t0.elapsed().as_secs() < 6, "{unit:?} ×{} took {:?}", 60_000 / unit.len(), t0.elapsed());
            }
        }
    }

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
                let long = s.repeat(9);
                let (own_words, start) = std::panic::catch_unwind(|| (own(&s), beginning(&long).map(|b| own(&b)))).unwrap_or_else(|_| panic!("own panicked on {s:?}"));
                for p in parts.into_iter().chain(own_words).chain(start.into_iter().flatten()) {
                    let marks: Vec<String> = match p {
                        Part::Prose(m) | Part::Quote(m) | Part::Heading { text: m, .. } => vec![m],
                        Part::List(items) => items.into_iter().map(|i| i.2).collect(),
                        Part::Code { .. } | Part::Rule | Part::Formula(_) => vec![],
                        Part::Table { head, rows, .. } => head.into_iter().chain(rows.into_iter().flatten())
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
