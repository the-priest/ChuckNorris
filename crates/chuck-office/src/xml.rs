//! Just enough XML: read as a stream of tags and text, and written safely.

/// `&`, `<`, `>`, `"` written so they can't be anything else; characters
/// XML can't hold at all are left out.
pub fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            '\t' | '\n' | '\r' => o.push(c),
            c if (c as u32) < 0x20 || matches!(c, '\u{fffe}' | '\u{ffff}') => {}
            c => o.push(c),
        }
    }
    o
}

pub fn unesc(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        o.push_str(&rest[..i]);
        rest = &rest[i..];
        let end = rest.char_indices().take(12).find(|(_, c)| *c == ';').map(|(i, _)| i);
        let known = end.and_then(|e| {
            let name = &rest[1..e];
            let c = match name {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => '\u{a0}',
                _ => {
                    let n = name.strip_prefix('#')?;
                    let v = match n.strip_prefix(['x', 'X']) { Some(h) => u32::from_str_radix(h, 16).ok()?, None => n.parse().ok()? };
                    char::from_u32(v)?
                }
            };
            Some((c, e + 1))
        });
        match known {
            Some((c, n)) => {
                o.push(c);
                rest = &rest[n..];
            }
            None => {
                o.push('&');
                rest = &rest[1..];
            }
        }
    }
    o.push_str(rest);
    o
}

/// One piece of a document; `at..end` is where it stands in the text.
#[derive(Clone, Debug, PartialEq)]
pub enum Bit<'a> {
    /// A tag opens: its name, what's in it, and whether it closes at once.
    Open { name: &'a str, attrs: &'a str, empty: bool },
    Close(&'a str),
    /// (as written: `unesc` reads it)
    Text(&'a str),
}

pub struct Bits<'a> {
    s: &'a str,
    pos: usize,
    /// Where the piece last given begins and ends.
    pub at: usize,
    pub end: usize,
}

pub fn bits(s: &str) -> Bits<'_> {
    Bits { s, pos: 0, at: 0, end: 0 }
}

impl<'a> Iterator for Bits<'a> {
    type Item = Bit<'a>;
    fn next(&mut self) -> Option<Bit<'a>> {
        loop {
            let rest = &self.s[self.pos..];
            if rest.is_empty() {
                return None;
            }
            self.at = self.pos;
            if !rest.starts_with('<') {
                let n = rest.find('<').unwrap_or(rest.len());
                self.pos += n;
                self.end = self.pos;
                return Some(Bit::Text(&rest[..n]));
            }
            if let Some(r) = rest.strip_prefix("<![CDATA[") {
                let n = r.find("]]>").unwrap_or(r.len());
                self.pos += (9 + n + 3).min(rest.len());
                self.end = self.pos;
                return Some(Bit::Text(&r[..n]));
            }
            let (skip, close) = if rest.starts_with("<!--") { (true, "-->") } else if rest.starts_with("<?") { (true, "?>") }
                else { (rest.starts_with("<!"), ">") };
            // a `>` inside a quoted value doesn't end the tag
            let n = if skip { rest.find(close).map(|i| i + close.len()) } else {
                let mut q = None;
                rest.char_indices().find(|(_, c)| {
                    match (q, c) {
                        (None, '"' | '\'') => q = Some(*c),
                        (Some(x), c) if x == *c => q = None,
                        (None, '>') => return true,
                        _ => {}
                    }
                    false
                }).map(|(i, _)| i + 1)
            }.unwrap_or(rest.len());
            self.pos += n;
            self.end = self.pos;
            if skip {
                continue;
            }
            let inner = rest[1..n].trim_end_matches('>');
            if let Some(name) = inner.strip_prefix('/') {
                return Some(Bit::Close(name.trim()));
            }
            let (inner, empty) = match inner.strip_suffix('/') { Some(i) => (i, true), None => (inner, false) };
            let cut = inner.find(|c: char| c.is_whitespace()).unwrap_or(inner.len());
            return Some(Bit::Open { name: &inner[..cut], attrs: &inner[cut..], empty });
        }
    }
}

/// The value of an attribute.
pub fn attr(attrs: &str, name: &str) -> Option<String> {
    let mut rest = attrs;
    loop {
        rest = rest.trim_start();
        let eq = rest.find('=')?;
        let key = rest[..eq].trim();
        let v = rest[eq + 1..].trim_start();
        let q = v.chars().next().filter(|c| matches!(c, '"' | '\''))?;
        let end = v[1..].find(q)?;
        if key == name {
            return Some(unesc(&v[1..1 + end]));
        }
        rest = &v[end + 2..];
    }
}

/// The name without its prefix: `w:p` → `p`.
pub fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_reads_and_writes() {
        let s = "<?xml version=\"1.0\"?><!-- a > b --><a x=\"1 > 0\" y='q&amp;r'>hi &lt;you&gt; &#x20AC;<b/><![CDATA[<raw>]]></a>";
        let b: Vec<Bit> = bits(s).collect();
        assert!(matches!(&b[0], Bit::Open { name: "a", attrs, empty: false } if attr(attrs, "x").as_deref() == Some("1 > 0") && attr(attrs, "y").as_deref() == Some("q&r")));
        assert!(matches!(&b[1], Bit::Text(t) if unesc(t) == "hi <you> €"));
        assert!(matches!(&b[2], Bit::Open { name: "b", empty: true, .. }));
        assert_eq!((&b[3], &b[4]), (&Bit::Text("<raw>"), &Bit::Close("a")));
        assert_eq!(esc("a<b & \"c\"\u{1}\u{0}"), "a&lt;b &amp; &quot;c&quot;");
        assert_eq!(unesc("AT&T &unknown; &"), "AT&T &unknown; &");
        for bad in ["<", "<a", "<a b", "<a b=", "<a b=\"", "&#xFFFFFFFF;", "<!--", "é<é é=\"é\">"] {
            let _ = bits(bad).map(|b| if let Bit::Open { attrs, .. } = b { attr(attrs, "z") } else { None }).count();
            let _ = unesc(bad);
        }
    }
}
