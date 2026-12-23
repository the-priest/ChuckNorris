//! `\*` in Markdown is a star and not where italics begin. Each mark that is
//! written so stands aside as one character no mark is made of, until the
//! line is drawn.

use std::borrow::Cow;

/// (from here on, in what Unicode leaves to everybody's own use)
const FIRST: u32 = 0xE100;

/// Is `\c` a mark's own character here? `word`: what stands before it in the same word.
fn escaped(c: char, word: &str, next: Option<char>) -> bool {
    // (C:\_new and \\server\_share are places, not marks)
    if !c.is_ascii_punctuation() || word.contains(":\\") || word.starts_with("\\\\") {
        return false;
    }
    let (prev, goes_on) = (word.chars().next_back(), next.is_some_and(char::is_alphanumeric));
    match c {
        '\\' => false,
        // (\.txt is an expression)
        '.' => prev.is_some_and(|p| p.is_ascii_digit() || p.is_alphanumeric() && !goes_on),
        _ => true,
    }
}

/// A line whose escaped marks stand aside. What is in `code` is left alone.
pub fn hold(line: &str) -> Cow<'_, str> {
    if !line.contains('\\') {
        return line.into();
    }
    let ticks = |t: &str| t.bytes().take_while(|b| *b == b'`').count();
    let (mut out, mut i, mut word) = (String::with_capacity(line.len()), 0, 0);
    while let Some(c) = line[i..].chars().next() {
        let next = line[i + c.len_utf8()..].chars().next();
        if c == '`' {
            // (as many ticks end it as began it)
            let n = ticks(&line[i..]);
            let mut from = i + n;
            let end = std::iter::from_fn(|| {
                let at = from + line[from..].find('`')?;
                from = at + ticks(&line[at..]);
                Some((at, from))
            }).find(|(a, b)| b - a == n).map_or(i + n, |(_, b)| b);
            out.push_str(&line[i..end]);
            i = end;
            continue;
        }
        if c == '\\' && next.is_some_and(|n| escaped(n, &line[word..i], line[i + 1 + n.len_utf8()..].chars().next())) {
            let n = next.unwrap();
            out.push(char::from_u32(FIRST + n as u32).unwrap());
            i += 1 + n.len_utf8();
            continue;
        }
        if c.is_whitespace() {
            word = i + c.len_utf8();
        }
        out.push(c);
        i += c.len_utf8();
    }
    out.into()
}

/// The marks' own characters again, each as `drawn` has it.
pub fn put(text: &str, drawn: impl Fn(char) -> String) -> Cow<'_, str> {
    let held = |c: char| (c as u32).checked_sub(FIRST).and_then(char::from_u32).filter(char::is_ascii_punctuation);
    if !text.chars().any(|c| held(c).is_some()) {
        return text.into();
    }
    text.chars().map(|c| held(c).map_or_else(|| c.to_string(), &drawn)).collect::<String>().into()
}

/// Words that are nothing but words in Markdown: a title, a name, whatever someone typed.
pub fn plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        // (not [: \[x\] is a formula)
        if matches!(c, '*' | '_' | '`' | '~' | ']' | '<' | '>' | '#' | '|' | '&' | '$') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// The same as `code`, whatever ticks are in it.
pub fn code(s: &str) -> String {
    let s = s.replace(['\n', '\r'], " ");
    let most = s.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    if most == 0 { format!("`{s}`") } else { let t = "`".repeat(most + 1); format!("{t} {s} {t}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(s: &str) -> String {
        put(&hold(s), |c| c.to_string()).into_owned()
    }

    #[test]
    fn an_escaped_mark_is_its_character() {
        for (written, meant) in [(r"5 \* 3 = 15", "5 * 3 = 15"), (r"snake\_case\_name", "snake_case_name"), (r"\`x\`", "`x`"), (r"1\. no list", "1. no list"), (r"Done\!", "Done!"),
                                 (r"costs \$5", "costs $5"), (r"a \| b", "a | b"), (r"well\-known", "well-known"), (r"the end\.", "the end."), (r"\<b\>", "<b>"), (r"\[1\]", "[1]")] {
            assert_eq!(read(written), meant);
            assert!(!hold(written).contains('\\'));
        }
        // places, expressions and code stay as they are
        for s in [r"C:\Users\_new\.config", r"\\server\_share", r"src\.git", r"\.txt$", r"`a\*b` and ``c\_`d``", r"a \ b", r"one\", r"\d+ \w", "no marks", "ünï\\cödé", r"C:\\Program Files"] {
            assert_eq!(read(s), s);
        }
        assert_eq!(read(r"`a\*b` \* `c` \` `d\_`"), r"`a\*b` * `c` ` `d\_`");
    }

    #[test]
    fn a_title_is_only_words() {
        for s in ["m1m code **bold", "a_b_c", "[x](https://a.org)", "a & b &amp; <b>", "$5 and $6", "# one | two ~~three~~", "C:\\x", "`tick`"] {
            assert_eq!(read(&plain(s)), s);
        }
        assert_eq!((code("a&b").as_str(), code("a`b").as_str(), code("``").as_str()), ("`a&b`", "`` a`b ``", "``` `` ```"));
    }
}
