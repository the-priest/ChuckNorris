//! A reply that broke off in the middle: at its limit, or because the line did. What of it stands, and how what the AI
//! says next goes on with it. Half a call is never made up into a whole one: half of `rm -rf ~/old/cache` is another
//! command.

use crate::foreign;

/// Where a reply was when it broke off.
#[derive(Clone, Debug, PartialEq)]
pub enum Torn {
    /// Between two calls, or in the middle of words: it goes on from there.
    Words,
    /// Deep in the text of a file (or of a long script): too much of it is there to be written again. It goes on from there.
    Body { at: usize },
    /// All of it is there but the last end mark, which begins at `at`.
    End { at: usize },
    /// In the middle of a call, or of what may have become one. From `at` on it is nothing yet: it is written again.
    Call { at: usize, what: String },
}

/// So much of a script is worth going on with.
const LONG: usize = 2000;

pub fn torn(text: &str, tags: &[&str]) -> Torn {
    let call = |at: usize, what: &str| Torn::Call { at, what: what.to_string() };
    // in a format of the model's own
    if let Some((at, name, inner)) = foreign::open_place(text, tags) {
        let writes = name.as_deref().is_some_and(|n| matches!(crate::native::tag_for(n, tags).as_deref(), Some("write" | "append")));
        return if writes && text.len() - inner > LONG { Torn::Body { at } } else { call(at, name.as_deref().unwrap_or("")) };
    }
    // in a block
    if let Some((at, head, body)) = foreign::open_fence(text) {
        let tag = head.split_whitespace().next().unwrap_or("").to_ascii_lowercase();
        let long = body.is_some_and(|b| text.len() - b > LONG);
        return match crate::native::tag_for(&tag, tags).as_deref() {
            // (its name is there, and its text has begun)
            Some("write" | "append") if body.is_some() && head.split_whitespace().nth(1).is_some() => Torn::Body { at },
            Some("bash" | "pc") if long => Torn::Body { at },
            Some(t) => call(at, t),
            // the line that says what it is isn't whole
            None if body.is_none() => call(at, ""),
            // (what it shows the user is words)
            None => match foreign::may_call(&text[at..], tags) {
                Some(i) if !long => call(at + i, ""),
                _ => Torn::Words,
            },
        };
    }
    // after the last whole one: what begins like a call
    let from = foreign::last_whole(text, tags);
    match foreign::may_call(&text[from..], tags) {
        Some(i) if text[from + i..].trim_start().starts_with("</") => Torn::End { at: from + i },
        Some(i) => call(from + i, ""),
        None => Torn::Words,
    }
}

/// The reply so far and what the AI said when it was asked to go on. Many begin again instead, say the last line once
/// more, or open the block anew.
pub fn joined(so_far: &str, more: &str, tags: &[&str]) -> String {
    let first = |t: &str| t.lines().find(|l| !l.trim().is_empty()).map(|l| l.trim().to_string()).unwrap_or_default();
    if so_far.trim().is_empty() || more.trim().is_empty() {
        return format!("{so_far}{more}");
    }
    let bare = |l: &str| l.trim().trim_matches(['`', '~']).trim().to_string();
    let same = |a: &str, b: &str| !bare(a).is_empty() && bare(a) == bare(b);
    let open = match torn(so_far, tags) { Torn::Body { at } => Some(at), _ => None };
    // from its very beginning
    let (a, b) = (first(so_far), first(more));
    if a.chars().count() >= 6 && same(&a, &b) && so_far.trim_start().contains('\n') {
        return more.to_string();
    }
    if telling(so_far, 6) && more.trim_start().starts_with(so_far.trim()) {
        return more.to_string();
    }
    let mut more = more;
    if let Some(at) = open {
        let (head, body) = so_far[at..].split_once('\n').unwrap_or((&so_far[at..], ""));
        // the same block again (it may say a word before it): with all of its text, or only with the rest
        let mut pos = 0;
        for l in more.split_inclusive('\n').take(4) {
            pos += l.len();
            if same(head, l) && l.trim_start().starts_with(['`', '~']) {
                if first(body).is_empty() || first(body) == first(&more[pos..]) {
                    return format!("{}{}", &so_far[..at], &more[pos - l.len()..]);
                }
                more = &more[pos..];
                break;
            }
        }
        // "Continuing from where I left off:", and a fence around the rest
        if let Some((l, rest)) = more.trim_start_matches('\n').split_once('\n').filter(|(l, _)| preface(l)) {
            let _ = l;
            more = rest.trim_start_matches('\n');
        }
        if let Some((l, rest)) = more.split_once('\n').filter(|(l, _)| {
            let h = l.trim();
            h.len() > 3 && h.starts_with("```") && h[3..].trim_start_matches('`').chars().all(|c| c.is_ascii_alphanumeric() || "+#-".contains(c))
        }) {
            // (it is closed as the block it goes on with is)
            if crate::native::tag_for(&bare(l), tags).is_none() {
                more = rest;
            }
        }
    }
    let kept = without_again(so_far, more);
    format!("{kept}{}", without_lines(kept, more))
}

fn preface(line: &str) -> bool {
    let l = line.trim().trim_matches('*').to_ascii_lowercase();
    l.len() < 120 && l.ends_with([':', '.', '…'])
        && ["sure", "ok", "certainly", "here", "continu", "resum", "going on", "picking up", "the rest"].iter().any(|w| l.starts_with(w))
        && ["continu", "rest", "left off", "stopped", "cut off", "remain", "resum"].iter().any(|w| l.contains(w))
}

/// Enough to be known by, not one of many alike.
fn telling(s: &str, least: usize) -> bool {
    let mut seen: Vec<char> = s.chars().filter(|c| c.is_alphanumeric()).collect();
    seen.sort_unstable();
    seen.dedup();
    s.trim().chars().count() >= least && seen.len() >= 5
}

/// Without its last, unfinished line, when what follows says that line again from its start.
fn without_again<'a>(so_far: &'a str, more: &str) -> &'a str {
    let at = so_far.rfind('\n').map_or(0, |i| i + 1);
    let half = so_far[at..].trim();
    if telling(half, 8) && more.trim_start().starts_with(half) { &so_far[..at] } else { so_far }
}

/// What follows, without the whole lines before it that it says once more.
fn without_lines<'a>(so_far: &str, more: &'a str) -> &'a str {
    if !so_far.ends_with('\n') {
        return more;
    }
    let mut best = 0;
    let mut end = 0;
    for l in more.split_inclusive('\n').take(40) {
        end += l.len();
        let same = &more[..end];
        // (lines that come more than once may well come once more)
        if l.ends_with('\n') && so_far.ends_with(same) && telling(same, 20) && so_far.matches(same).count() == 1 {
            best = end;
        }
    }
    &more[best..]
}

/// The file whose text a reply broke off in, with what arrived of it as a whole block (up to its last whole line), and
/// everything before it: that can be written to the disk, and the file goes on from there. (its place, the reply)
pub fn so_far(text: &str, tags: &[&str]) -> Option<(String, String)> {
    let Torn::Body { at } = torn(text, tags) else { return None };
    let (tag, path, body) = open_file(text, at, tags)?;
    let whole = &body[..body.rfind('\n')? + 1];
    if whole.trim().is_empty() || path.is_empty() {
        return None;
    }
    // (a ``` in it can't be what ends it)
    let fence = if whole.contains("```") { "````" } else { "```" };
    Some((path.clone(), format!("{}\n{fence}{tag} {path}\n{whole}{fence}\n{}{path}{}\n", text[..at].trim_end(), ON.0, ON.1)))
}

/// `write` or `append`, the file's place, what arrived of its text.
fn open_file(text: &str, at: usize, tags: &[&str]) -> Option<(&'static str, String, String)> {
    let kind = |name: &str| match crate::native::tag_for(name, tags).as_deref() { Some("write") => Some("write"), Some("append") => Some("append"), _ => None };
    if let Some((start, name, inner)) = foreign::open_place(text, tags).filter(|p| p.0 == at) {
        let (tag, inside) = (kind(name.as_deref()?)?, &text[inner.max(start)..]);
        // (its arguments as JSON)
        if let Some(i) = inside.find('{').filter(|i| inside[..*i].chars().filter(|c| c.is_alphanumeric()).count() < 40 && !inside[..*i].contains("path")) {
            let open = crate::native::partial_block(tag, &inside[i..], tags)?;
            let (head, body) = open.split_once('\n')?;
            return Some((tag, head.split_once(' ')?.1.trim().to_string(), body.to_string()));
        }
        static PARTS: std::sync::OnceLock<[regex::Regex; 2]> = std::sync::OnceLock::new();
        let [path, body] = PARTS.get_or_init(|| [r#"(?:name="?|<)(?:path|file_path|filepath|filename|file)"?[^>\n]*>\s*([^<\n]+?)\s*<"#,
            r#"(?:name="?|<)(?:content|contents|text|body|file_content|code)"?[^>\n]*>\n?"#].map(|p| regex::Regex::new(p).expect("a fixed pattern")));
        let place = path.captures(inside)?;
        let from = body.find_at(inside, place.get(1)?.end())?.end();
        return Some((tag, place[1].to_string(), inside[from..].to_string()));
    }
    let (_, head, from) = foreign::open_fence(text)?;
    let (tag, path) = head.trim().split_once(char::is_whitespace)?;
    Some((kind(tag)?, path.trim().to_string(), text[from?..].to_string()))
}

const ON: (&str, &str) = ("⟦goes on: ", "⟧");

/// The file that is only written so far, when a reply ended in the middle of one.
pub fn goes_on(text: &str) -> Option<&str> {
    let i = text.rfind(ON.0)? + ON.0.len();
    text[i..].split_once(ON.1).filter(|(_, rest)| rest.trim().is_empty()).map(|(p, _)| p)
}

/// The rest of a file, without the lines at its beginning that the file ends with already.
pub fn rest_of<'a>(so_far: &str, more: &'a str) -> &'a str {
    without_lines(so_far, more)
}

const LOST: (&str, &str) = ("⟦broke off here: ", "⟧");

/// Left where a call was that never arrived whole.
pub fn lost(what: &str) -> String {
    format!("{}{}{}", LOST.0, if what.is_empty() { "a call" } else { what }, LOST.1)
}

/// What was lost, when something was.
pub fn was_lost(text: &str) -> Option<&str> {
    let i = text.rfind(LOST.0)? + LOST.0.len();
    text[i..].split_once(LOST.1).map(|(w, _)| w)
}

pub(crate) fn without_lost(text: &str) -> std::borrow::Cow<'_, str> {
    match text.rfind(LOST.0).or_else(|| text.rfind(ON.0)) {
        Some(i) => match text[i..].find(LOST.1) {
            Some(j) => format!("{}{}", &text[..i], &text[i + j + LOST.1.len()..]).into(),
            None => text.into(),
        },
        None => text.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TAGS: &[&str] = &["bash", "read", "edit", "test", "done", "criteria", "write", "append", "fetch"];

    /// Cut at every letter: what stands runs nothing that wasn't written, and is what came before.
    #[test]
    fn half_a_call_is_none_wherever_it_breaks() {
        let whole = [
            "I'll look.\n\n```bash\nrm -rf ~/old/cache\n```\n\nThen the file.\n\n```read ~/a/b.txt```\n",
            "I'll look.\n\n<｜DSML｜function_calls>\n<｜DSML｜invoke name=\"bash\">\n<｜DSML｜parameter name=\"command\" string=\"true\">rm -rf ~/old/cache</｜DSML｜parameter>\n</｜DSML｜invoke>\n<｜DSML｜invoke name=\"read\">\n<｜DSML｜parameter name=\"path\" string=\"true\">~/a/b.txt</｜DSML｜parameter>\n</｜DSML｜invoke>\n</｜DSML｜function_calls>",
            "I'll look.\n<tool_call>\n{\"name\": \"bash\", \"arguments\": {\"command\": \"rm -rf ~/old/cache\"}}\n</tool_call>\n<tool_call>\n{\"name\": \"read\", \"arguments\": {\"path\": \"~/a/b.txt\"}}\n</tool_call>",
            "I'll look.\n\n<bash>\nrm -rf ~/old/cache\n</bash>\n\n<read>~/a/b.txt</read>\n",
            "I'll look.\n\n```\nbash\nrm -rf ~/old/cache\n```\n\n```json\n{\"name\": \"read\", \"arguments\": {\"path\": \"~/a/b.txt\"}}\n```\n",
        ];
        for w in whole {
            for (i, _) in w.char_indices().skip(1) {
                let cut = &w[..i];
                let kept = match torn(cut, TAGS) {
                    Torn::Call { at, .. } | Torn::End { at } => &cut[..at],
                    Torn::Words => cut,
                    t => panic!("{t:?} for {cut:?}"),
                };
                let (read, _) = crate::normalize_calls(kept, TAGS);
                for b in crate::tool_blocks(&read, TAGS) {
                    let said = format!("{} {}", b.arg.trim(), b.body.trim()).trim().to_string();
                    assert!(said == "rm -rf ~/old/cache" || said == "~/a/b.txt", "{said:?} would run from {cut:?}");
                }
                let shown = crate::prose(&read, TAGS);
                assert!(["DSML", "tool_call", "rm -rf", "```", "invoke"].iter().all(|x| !shown.contains(x)), "{shown:?} shown from {cut:?}");
            }
        }
    }

    #[test]
    fn words_and_long_files_go_on_where_they_were() {
        assert_eq!(torn("The disk is almost fu", TAGS), Torn::Words);
        assert_eq!(torn("Do this:\n\n```python\nprint(1)\nfor i in ran", TAGS), Torn::Words);
        assert_eq!(torn("Here.\n```write a.html\n<p>\n", TAGS), Torn::Body { at: 6 });
        assert_eq!(torn("Here.\n```write a.h", TAGS), Torn::Call { at: 6, what: "write".into() });
        let long = format!("```bash\ncat > a <<'E'\n{}", "line of it\n".repeat(300));
        assert_eq!(torn(&long, TAGS), Torn::Body { at: 0 });
    }

    #[test]
    fn it_goes_on_begins_again_or_repeats_itself() {
        let open = "I'll write it.\n\n```write a.js\nconst first = 1;\nconst second = compute(4";
        let rest = "2);\nconst third = 3;\n```\n";
        let whole = format!("{open}{rest}");
        let ways = [
            rest.to_string(),
            whole.clone(),
            "```write a.js\nconst first = 1;\nconst second = compute(42);\nconst third = 3;\n```\n".into(),
            "const second = compute(42);\nconst third = 3;\n```\n".into(),
            "```js\nconst second = compute(42);\nconst third = 3;\n```\n".into(),
            "Continuing from where I left off:\n\n```js\nconst second = compute(42);\nconst third = 3;\n```\n".into(),
            "```write a.js\nconst second = compute(42);\nconst third = 3;\n```\n".into(),
        ];
        for w in &ways {
            assert_eq!(joined(open, w, TAGS), whole, "went on with {w:?}");
        }
        // a line that is there many times may well come once more
        assert_eq!(joined("```write a.csv\n0,0,0,0,0,0,0,0,0,0,0\n", "0,0,0,0,0,0,0,0,0,0,0\n```", TAGS), "```write a.csv\n0,0,0,0,0,0,0,0,0,0,0\n0,0,0,0,0,0,0,0,0,0,0\n```");
        assert_eq!(joined("The disk is almost fu", "ll.", TAGS), "The disk is almost full.");
        assert_eq!(joined("The disk is almost fu", "The disk is almost full.", TAGS), "The disk is almost full.");
        assert_eq!(joined("Step 3.", "Step 3.\n```bash\nls\n```", TAGS), "Step 3.\n```bash\nls\n```");
        assert_eq!(joined("na na ", "na na na.", TAGS), "na na na na na.");
    }

    #[test]
    fn what_was_lost_is_told_and_not_shown() {
        let t = format!("I'll look.\n```bash\nls\n```\n{}", lost("bash"));
        assert_eq!(was_lost(&t), Some("bash"));
        assert_eq!(crate::prose(&t, TAGS), "I'll look.");
    }
}
