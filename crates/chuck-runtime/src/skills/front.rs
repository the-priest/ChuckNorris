//! What stands at the top of a SKILL.md: a small piece of YAML between two
//! `---` lines. It is read forgivingly, as people write it: colons without
//! quotes, text folded over lines, Windows line ends.

use std::collections::BTreeMap;

/// Its values by name (`metadata.author` for what is nested), and the text after it.
pub fn split(text: &str) -> (BTreeMap<String, String>, String) {
    let text = text.trim_start_matches('\u{feff}').replace("\r\n", "\n").replace('\r', "\n");
    let mut lines: Vec<&str> = text.lines().collect();
    let first = lines.iter().position(|l| !l.trim().is_empty()).unwrap_or(0);
    lines.drain(..first);
    let end = match lines.first() {
        Some(l) if l.trim_end() == "---" => lines.iter().skip(1).position(|l| matches!(l.trim_end(), "---" | "...")).map(|i| i + 1),
        _ => None,
    };
    let Some(end) = end else { return (BTreeMap::new(), text.trim().to_string()) };
    let mut out = BTreeMap::new();
    pairs(&lines[1..end], "", 0, &mut out);
    (out, lines[end + 1..].join("\n").trim().to_string())
}

/// As much of a text as `split` needs for its values: up to the end of what stands on top, or all of it where nothing
/// does. (There can be hundreds, with books in them.)
pub fn head(text: &str) -> &str {
    if text.contains('\r') && text.replace("\r\n", "").contains('\r') {
        return text; // (lines that end the way they did on old Macs)
    }
    let (mut at, mut inside) = (0, false);
    for l in text.split_inclusive('\n') {
        let line = if at == 0 { l.trim_start_matches('\u{feff}') } else { l };
        at += l.len();
        match line.trim_end() {
            "---" | "..." if inside => return &text[..at],
            "---" => inside = true,
            "" => {}
            _ if inside => {}
            _ => break,
        }
    }
    text
}

fn indent(l: &str) -> usize {
    l.len() - l.trim_start().len()
}

/// `key: value`, where that is what the line is.
fn pair(l: &str) -> Option<(&str, &str)> {
    let (k, v) = l.trim_start().split_once(':')?;
    let k = k.trim_end().trim_matches(['"', '\'']);
    let named = !k.is_empty() && k.len() <= 64 && k.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    (named && (v.is_empty() || v.starts_with([' ', '\t']))).then(|| (k, v.trim()))
}

fn pairs(lines: &[&str], under: &str, depth: usize, out: &mut BTreeMap<String, String>) {
    let mut i = 0;
    while i < lines.len() {
        let l = lines[i];
        i += 1;
        let Some((k, v)) = pair(l).filter(|_| !l.trim_start().starts_with('#')) else { continue };
        // what belongs to it: the lines that stand further in (empty ones between them too)
        let from = i;
        while i < lines.len() && (lines[i].trim().is_empty() || indent(lines[i]) > indent(l)) {
            i += 1;
        }
        let mut rest = &lines[from..i];
        while rest.last().is_some_and(|l| l.trim().is_empty()) {
            rest = &rest[..rest.len() - 1];
        }
        let key = format!("{under}{k}");
        let inner = rest.iter().find(|l| !l.trim().is_empty());
        let mark = v.split(" #").next().unwrap_or("").trim_end();
        let value = if mark.starts_with(['|', '>']) && mark[1..].chars().all(|c| matches!(c, '+' | '-') || c.is_ascii_digit()) {
            block(rest, mark.starts_with('>'))
        } else if v.is_empty() && inner.is_some_and(|l| !l.trim_start().starts_with("- ") && pair(l).is_some()) && depth < 3 {
            pairs(rest, &format!("{key}."), depth + 1, out);
            continue;
        } else if v.is_empty() && inner.is_some_and(|l| l.trim_start().starts_with("- ")) {
            rest.iter().filter_map(|l| l.trim_start().strip_prefix("- ")).map(|l| scalar(l.trim())).collect::<Vec<_>>().join(", ")
        } else {
            let mut whole = v.to_string();
            for l in rest {
                if !whole.is_empty() {
                    whole.push(' ');
                }
                whole.push_str(l.trim());
            }
            scalar(whole.trim())
        };
        out.entry(key).or_insert(value);
    }
}

/// `|` keeps the lines, `>` makes paragraphs of them.
fn block(lines: &[&str], fold: bool) -> String {
    let by = lines.iter().filter(|l| !l.trim().is_empty()).map(|l| indent(l)).min().unwrap_or(0);
    let lines: Vec<&str> = lines.iter().map(|l| l.get(by..).unwrap_or("").trim_end()).collect();
    if !fold {
        return lines.join("\n").trim().to_string();
    }
    lines.split(|l| l.is_empty()).map(|p| p.join(" ")).filter(|p| !p.is_empty()).collect::<Vec<_>>().join("\n")
}

fn scalar(v: &str) -> String {
    let inside = |q: char| v.strip_prefix(q).and_then(|r| r.rfind(q).map(|e| &r[..e]));
    if let Some(t) = inside('"') {
        let mut o = String::with_capacity(t.len());
        let mut cs = t.chars();
        while let Some(c) = cs.next() {
            if c != '\\' {
                o.push(c);
                continue;
            }
            match cs.next() {
                Some('n') => o.push('\n'),
                Some('t') => o.push('\t'),
                Some('u') => {
                    let hex: String = cs.by_ref().take(4).collect();
                    o.extend(u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32));
                }
                Some(c) => o.push(c),
                None => {}
            }
        }
        return o;
    }
    match inside('\'') {
        Some(t) => t.replace("''", "'"),
        None => v.split(" #").next().unwrap_or("").trim_end().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(t: &str, k: &str) -> String {
        split(t).0.get(k).cloned().unwrap_or_else(|| "(nothing)".into())
    }

    #[test]
    fn its_head_says_as_much_as_all_of_it() {
        let lines = ["---", "---  ", "...", "", "  ", "name: a", "description: >", "  more: of it", "\u{feff}", "\u{feff}---", "# Words", "--- not it", " ---", "a: b\r", "---\r", "c: d\re: f"];
        let mut dice = 7u64;
        for _ in 0..20_000 {
            let mut text = String::new();
            for _ in 0..9 {
                dice = dice.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
                text += lines[(dice >> 33) as usize % lines.len()];
                text += if dice >> 60 == 0 { "" } else { "\n" };
            }
            assert_eq!(split(head(&text)).0, split(&text).0, "{text:?}");
        }
        assert_eq!(head("---\nname: a\n---\nand a whole book"), "---\nname: a\n---\n");
    }

    #[test]
    fn what_people_write_at_the_top_is_understood() {
        let t = "\u{feff}\r\n---\r\nname: pdf\r\ndescription: Use when: the user asks about PDFs, \"forms\" or #tags\r\n# a note\r\n\r\nlicense: MIT # as it says\r\n---\r\n\r\n# PDF\r\n\r\nText\r\n";
        assert_eq!((at(t, "name"), at(t, "license")), ("pdf".into(), "MIT".into()));
        assert_eq!(at(t, "description"), "Use when: the user asks about PDFs, \"forms\" or");
        assert_eq!(split(t).1, "# PDF\n\nText");
        let t = "---\nname: \"a\"\ndescription: >-\n  one\n  two\n\n  three\nwhen: |\n  a\n    b\nmetadata:\n  author: vercel\n  version: '1.0''s'\n  deep:\n    er: yes\ntools:\n  - Read\n  - \"Bash\"\nlong:\n  starts below\n  and goes on\nplain: goes on\n  here\n---\nx";
        assert_eq!(at(t, "description"), "one two\nthree");
        assert_eq!(at(t, "when"), "a\n  b");
        assert_eq!((at(t, "metadata.author"), at(t, "metadata.version"), at(t, "metadata.deep.er")), ("vercel".into(), "1.0's".into(), "yes".into()));
        assert_eq!((at(t, "tools"), at(t, "long"), at(t, "plain")), ("Read, Bash".into(), "starts below and goes on".into(), "goes on here".into()));
        assert_eq!(at("---\nd: \"a \\\"b\\\" \\u00e9\\n\\\\\"\n---", "d"), "a \"b\" é\n\\");
        assert_eq!(at("---\nd: 'it''s: fine' # yes\n---", "d"), "it's: fine");
    }

    #[test]
    fn what_is_no_front_matter_is_the_text() {
        for t in ["", "# Hello\n---\nx", "---\nname: x\nno end", "just words", "----\nname: x\n----"] {
            let (m, body) = split(t);
            assert!(m.is_empty() && body == t, "{t:?} -> {m:?} {body:?}");
        }
        assert_eq!(split("---\n---\nx"), (BTreeMap::new(), "x".into()));
        // (nothing in it breaks it)
        for t in ["---\n:\n: x\na:\nb: |\nc: >\n\n  \nd: \"\ne: '\nf: \"\\\n\\u: \"\\u12\"\n---\n", "---\n\u{e9}: \u{e9}\n\u{a0}x: \u{a0}\n   y: \u{1f600}\n \u{3000}z: 1\n---", "---\na: |\n \u{3000}é\n  x\n---\n"] {
            let _ = split(t);
        }
    }
}
