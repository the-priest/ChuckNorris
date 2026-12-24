//! What a web page, a README or an AI brings along into a line of Markdown that isn't Markdown: `&nbsp;`, `<br>`,
//! `<b>…</b>`, a footnote's `[^1]`. The window and the terminal read a line the same way here.

use regex::Regex;
use std::borrow::Cow;
use std::ops::Range;
use std::sync::OnceLock;

/// (where a piece of code stood in the line)
const CODE: (char, char) = ('\u{E010}', '\u{E011}');

/// Where the code in a line is, its ticks with it: as many of them end it as began it.
pub fn codes(line: &str) -> Vec<Range<usize>> {
    let ticks = |at: usize| line[at..].bytes().take_while(|b| *b == b'`').count();
    let (mut out, mut i) = (Vec::new(), 0);
    while let Some(a) = line[i..].find('`').map(|a| i + a) {
        let n = ticks(a);
        let mut from = a + n;
        let end = std::iter::from_fn(|| {
            let at = from + line[from..].find('`')?;
            from = at + ticks(at);
            Some((at, from))
        }).find(|(b, e)| e - b == n).map(|(_, e)| e);
        i = end.unwrap_or(a + n);
        if end.is_some() {
            out.push(a..i);
        }
    }
    out
}

/// The line as Markdown alone. A `<br>` in it is a line's end, and what is in `code` stays.
pub fn read(line: &str) -> Cow<'_, str> {
    if !line.contains(['&', '<']) && !["[^", "[!", "==", "~", "^"].iter().any(|m| line.contains(m)) {
        return line.into();
    }
    let code = codes(line);
    let (mut held, mut at) = (String::with_capacity(line.len()), 0);
    for (i, c) in code.iter().enumerate() {
        held.push_str(&line[at..c.start]);
        held.push_str(&format!("{}{i}{}", CODE.0, CODE.1));
        at = c.end;
    }
    held.push_str(&line[at..]);
    let mut t = words(held);
    for (i, c) in code.iter().enumerate() {
        t = t.replacen(&format!("{}{i}{}", CODE.0, CODE.1), &line[c.clone()], 1);
    }
    t.into()
}

struct Rx {
    char: Regex,
    br: Regex,
    note: Regex,
    mark: Regex,
    tags: Vec<(Regex, &'static str)>,
    /// Letters that stand higher or lower.
    high: Regex,
    low: Regex,
    lit: Regex,
}

/// Letters above the line, or below it: x², H₂O, and where there are none such, x^(so) and 21st.
fn off_the_line(s: &str, high: bool) -> String {
    let s = s.trim();
    let small: Option<String> = s.chars().map(|c| if high { crate::tex::raised(c) } else { crate::tex::lowered(c) }).collect();
    match small {
        // (1st, Mme, a trade mark: words)
        _ if high && s.chars().all(char::is_alphabetic) && s.len() > 1 => s.to_string(),
        Some(t) => t,
        None if high && s.chars().count() > 1 => format!("^({s})"),
        None if high => format!("^{s}"),
        None => s.to_string(),
    }
}

fn words(mut t: String) -> String {
    static RX: OnceLock<Rx> = OnceLock::new();
    let rx = RX.get_or_init(|| {
        let re = |p: &str| Regex::new(p).expect("a fixed pattern");
        let mut tags = vec![(re(r"<!--.*?-->"), ""), (re(r"(?i)</?details(?:\s[^<>]*)?>|</?summary>"), ""),
                            (re(r#"(?i)<a\s[^<>]*?href="(https?://[^"<>\s]+)"[^<>]*>([^<>]+)</a>"#), "[$2]($1)")];
        for (t, mark) in [("b", "**$1**"), ("strong", "**$1**"), ("i", "*$1*"), ("em", "*$1*"), ("s", "~~$1~~"), ("del", "~~$1~~"), ("code", "`$1`"), ("samp", "`$1`"), ("u", "$1"),
                          ("ins", "$1"), ("small", "$1"), ("big", "$1"), ("center", "$1"), ("span", "$1"), ("div", "$1"), ("font", "$1"), ("p", "$1"),
                          ("mark", "$1"), ("kbd", "$1")] {
            tags.push((re(&format!(r"(?i)<{t}(?:\s[^<>]*)?>([^<>]*)</{t}>")), mark));
        }
        Rx {
            char: re(r"&(#[0-9]{1,7}|#[xX][0-9a-fA-F]{1,6}|[A-Za-z]{2,8});"),
            br: re(r"(?i)\s*<br\s*/?>\s*"),
            // (Rust's `[^1]` stands in code, and a set of letters in an expression has more after it)
            note: re(r"(^\s*)?\[\^([0-9]{1,3})\](:\s+)?"),
            mark: re(r"^(\s*>\s*)\[!(NOTE|TIP|IMPORTANT|WARNING|CAUTION)\]\s*$"),
            tags,
            high: re(r"(?i)<sup(?:\s[^<>]*)?>([^<>]*)</sup>|([\pL\d)])\^([\d+−-]{1,4}|[\pL]{1,2})\^($|[^\pL\d(^])"),
            low: re(r"(?i)<sub(?:\s[^<>]*)?>([^<>]*)</sub>|(\pL)~(\d{1,3})~"),
            lit: re(r"(^|[\s(])==([^\s=](?:[^=]*[^\s=])?)==($|[\s).,;:!?])"),
        }
    });
    if t.contains(['<', '^', '~']) {
        let set = |high: bool| move |c: &regex::Captures| match (c.get(1), c.get(2), c.get(3)) {
            (None, Some(of), Some(s)) => format!("{}{}{}", of.as_str(), off_the_line(s.as_str(), high), c.get(4).map_or("", |m| m.as_str())),
            (s, ..) => off_the_line(s.map_or("", |s| s.as_str()), high),
        };
        if let Cow::Owned(o) = rx.high.replace_all(&t, set(true)) { t = o }
        if let Cow::Owned(o) = rx.low.replace_all(&t, set(false)) { t = o }
    }
    if t.contains("==") {
        if let Cow::Owned(o) = rx.lit.replace_all(&t, "$1**$2**$3") { t = o }
    }
    if t.contains('<') {
        for (r, to) in &rx.tags {
            if let Cow::Owned(o) = r.replace_all(&t, *to) { t = o }
        }
        if let Cow::Owned(o) = rx.br.replace_all(&t, "\n") { t = o }
    }
    if t.contains("[!") {
        // (> [!NOTE], as GitHub writes a remark)
        if let Cow::Owned(o) = rx.mark.replace(&t, |c: &regex::Captures| format!("{}**{}{}**", &c[1], &c[2][..1], c[2][1..].to_lowercase())) { t = o }
    }
    if t.contains("[^") {
        if let Cow::Owned(o) = rx.note.replace_all(&t, |c: &regex::Captures| {
            let n: String = c[2].chars().map(|d| ['⁰', '¹', '²', '³', '⁴', '⁵', '⁶', '⁷', '⁸', '⁹'][d.to_digit(10).unwrap_or(0) as usize]).collect();
            match (c.get(1), c.get(3)) { (Some(s), Some(_)) => format!("{}{n} ", s.as_str()), (s, colon) => format!("{}{n}{}", s.map_or("", |s| s.as_str()), colon.map_or("", |c| c.as_str())) }
        }) { t = o }
    }
    if t.contains('&') {
        if let Cow::Owned(o) = rx.char.replace_all(&t, |c: &regex::Captures| {
            let n = &c[1];
            let code = n.strip_prefix('#').and_then(|n| n.strip_prefix(['x', 'X']).map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok()));
            match (code.and_then(char::from_u32), n) {
                (Some(ch), _) if !ch.is_control() => ch.to_string(),
                (_, "nbsp") => " ".into(), (_, "amp") => "&".into(), (_, "lt") => "<".into(), (_, "gt") => ">".into(), (_, "quot") => "\"".into(), (_, "apos") => "'".into(),
                (_, "ndash") => "–".into(), (_, "mdash") => "—".into(), (_, "hellip") => "…".into(), (_, "lsquo") => "‘".into(), (_, "rsquo") => "’".into(),
                (_, "ldquo") => "“".into(), (_, "rdquo") => "”".into(), (_, "laquo") => "«".into(), (_, "raquo") => "»".into(), (_, "bull") => "•".into(), (_, "middot") => "·".into(),
                (_, "euro") => "€".into(), (_, "pound") => "£".into(), (_, "deg") => "°".into(), (_, "times") => "×".into(), (_, "rarr") => "→".into(), (_, "larr") => "←".into(),
                (_, "check") => "✓".into(), (_, "copy") => "©".into(), (_, "reg") => "®".into(), (_, "trade") => "™".into(),
                _ => c[0].to_string(),
            }
        }) { t = o }
    }
    t
}

/// A name with two underscores on each side, as Python's `__init__.py` and `__main__`: no bold word. (`it`: what stands
/// between them.)
pub fn dunder(it: &str) -> bool {
    it.len() > 2 && it.starts_with(|c: char| c.is_ascii_lowercase()) && it.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_page_brings_along() {
        for (from, to) in [
            ("a <b>bold</b> <em>word</em> &amp; <kbd>Ctrl</kbd>+<kbd>C</kbd>", "a **bold** *word* & Ctrl+C"),
            ("one<br>two<BR />three", "one\ntwo\nthree"), ("5 &lt; 6 &#8212; &#x41;&nbsp;b &unknown;", "5 < 6 — A b &unknown;"),
            ("<details><summary>More</summary>", "More"), ("x <!-- not seen --> y", "x  y"),
            ("see <a class=\"x\" href=\"https://a.org/b\">this</a>", "see [this](https://a.org/b)"),
            // code stays, and what is around it is read all the same
            ("press <kbd>q</kbd> in `<b>&amp;</b>` or ``a ` <br>``", "press q in `<b>&amp;</b>` or ``a ` <br>``"),
            ("<b>run `ls`</b>", "**run `ls`**"), ("<code>a_b</code>", "`a_b`"),
            ("x<sup>2</sup> and 10<sup>6</sup>, H<sub>2</sub>O, the 21<sup>st</sup>, x<sup>n+1</sup>, e<sup>a b</sup>", "x² and 10⁶, H₂O, the 21st, xⁿ⁺¹, e^(a b)"),
            ("H~2~O is x^2^ and ==so==, `x^2^`", "H₂O is x² and **so**, `x^2^`"),
            // what only looks like it
            ("if a == b and c == d", "if a == b and c == d"), ("a==b==c, 2^3^4 and ~/a~/b, about ~2~3", "a==b==c, 2^3^4 and ~/a~/b, about ~2~3"), ("~~gone~~ and ~50%", "~~gone~~ and ~50%"),
            ("if a < b && c > d", "if a < b && c > d"), ("Vec<T> and <your-name>", "Vec<T> and <your-name>"), ("[^abc] and `[^1]`", "[^abc] and `[^1]`"),
            ("As he said.[^1] And[^12].", "As he said.¹ And¹²."), ("[^1]: The book, page 3", "¹ The book, page 3"),
            ("> [!WARNING]", "> **Warning**"), ("> [!NOTE] x", "> [!NOTE] x"),
        ] {
            assert_eq!(read(from), to, "{from}");
        }
        assert!(["init", "main", "pycache", "name", "getitem", "a_b2"].iter().all(|w| dunder(w)) && ["Important", "two words", "", "2", "a", "über"].iter().all(|w| !dunder(w)));
    }
}
