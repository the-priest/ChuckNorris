//! A small table, read out as somebody would: "Heat pump: cost 15,000 euros; saves per year, 600 euros." One that is too
//! big for an ear stays on the screen.

/// More than this many cells beside their row's name, or letters, and nobody can follow.
const CELLS: usize = 14;
const LETTERS: usize = 700;

/// The cells of a line, or None if it is no line of a table.
fn cells(l: &str) -> Option<Vec<String>> {
    let l = l.trim();
    if !l.contains('|') {
        return None;
    }
    let l = l.strip_prefix('|').unwrap_or(l);
    let l = if l.ends_with("\\|") { l } else { l.strip_suffix('|').unwrap_or(l) };
    let (mut out, mut now, mut code, mut last) = (Vec::new(), String::new(), false, ' ');
    for c in l.chars() {
        match c {
            '`' => { code = !code; now.push(c) }
            '|' if last == '\\' => { now.pop(); now.push('/') }
            '|' if !code => out.push(std::mem::take(&mut now)),
            _ => now.push(c),
        }
        last = c;
    }
    out.push(now);
    Some(out.iter().map(|c| c.trim().to_string()).collect())
}

fn is_rule(l: &str) -> bool {
    l.contains('-') && l.contains('|') && l.chars().all(|c| matches!(c, '|' | '-' | ':' | ' ' | '\t')) && l.contains("--")
}

/// What a cell says: nothing (None), a sign as its word, or itself.
fn worth(c: &str, en: bool) -> Option<String> {
    let bare = c.trim_matches(|c: char| matches!(c, '*' | '_' | ' ' | '\u{FE0F}'));
    if en {
        match bare {
            "✅" | "✓" | "✔" | "☑" | "🟢" => return Some("yes".into()),
            "❌" | "✗" | "✘" | "✖" | "🔴" | "🚫" => return Some("no".into()),
            _ => {}
        }
    }
    bare.chars().any(char::is_alphanumeric).then(|| c.to_string())
}

/// A column's name in the middle of a sentence.
fn lower(h: &str) -> String {
    let mut c = h.chars();
    match (c.next(), c.clone().next()) {
        (Some(a), Some(b)) if a.is_uppercase() && b.is_lowercase() => a.to_lowercase().collect::<String>() + c.as_str(),
        _ => h.to_string(),
    }
}

/// The table as sentences, a line for each row. None: it is too big.
fn read(head: &[String], rows: &[Vec<String>], en: bool) -> Option<String> {
    let beside: usize = rows.iter().map(|r| r.iter().skip(1).filter(|c| worth(c, en).is_some()).count()).sum();
    let letters: usize = rows.iter().flatten().map(|c| c.chars().count()).sum();
    if head.len() > 5 || head.len() < 2 || beside > CELLS || letters > LETTERS {
        return None;
    }
    let plain = |h: &str| h.trim_matches(|c: char| matches!(c, '*' | '_' | '`' | ':' | ' ')).to_string();
    let mut out = String::new();
    for (n, r) in rows.iter().enumerate() {
        let mut said: Vec<String> = Vec::new();
        for (i, c) in r.iter().enumerate().skip(1) {
            let Some(c) = worth(c, en) else { continue };
            let h = head.get(i).map(|h| lower(&plain(h))).unwrap_or_default();
            // (two columns: what the second one is needs to be said once)
            let known = head.len() == 2 && n > 0 || h.is_empty() || matches!(h.as_str(), "value" | "details" | "detail" | "info" | "description" | "result" | "wert" | "beschreibung" | "opis" | "valor" | "what it does" | "what it is" | "meaning" | "notes" | "note" | "status");
            let number = c.trim_start_matches(['*', '_', '$', '€', '£', '~', '<', '>', '+', '-', '−', '≈', ' ', '`']).starts_with(|c: char| c.is_ascii_digit());
            said.push(if known { c } else if number { format!("{h} {c}") } else { format!("{h}, {c}") });
        }
        let name = r.first().and_then(|c| worth(c, en)).unwrap_or_default();
        let rest = said.join("; ");
        let line = match (name.is_empty(), rest.is_empty()) { (true, true) => continue, (true, _) => rest, (_, true) => name, _ => format!("{name}: {rest}") };
        out.push_str("- ");
        out.push_str(&line);
        out.push_str(if line.ends_with(['.', '!', '?']) { "\n" } else { ".\n" });
    }
    Some(out)
}

/// `text` with its small tables written as sentences. (Those in blocks of code are code.)
pub(crate) fn read_out(text: &str, lang: &str) -> String {
    if !text.contains("|") || !text.contains("--") {
        return text.to_string();
    }
    let lines: Vec<&str> = text.split('\n').collect();
    let (mut out, mut i, mut fence): (Vec<String>, usize, Option<&str>) = (Vec::new(), 0, None);
    while i < lines.len() {
        let l = lines[i].trim();
        match fence {
            Some(f) if l.starts_with(f) && l.trim_start_matches(&f[..1]).is_empty() => fence = None,
            None if l.starts_with("```") || l.starts_with("~~~") => fence = Some(&l[..l.len() - l.trim_start_matches(&l[..1]).len()]),
            _ => {}
        }
        let head = if fence.is_none() && lines.get(i + 1).is_some_and(|n| is_rule(n)) { cells(l) } else { None };
        let Some(head) = head else {
            out.push(lines[i].to_string());
            i += 1;
            continue;
        };
        let end = (i + 2..lines.len()).find(|n| cells(lines[*n]).is_none()).unwrap_or(lines.len());
        let rows: Vec<Vec<String>> = lines[i + 2..end].iter().filter_map(|l| cells(l)).collect();
        match read(&head, &rows, lang == "en") {
            Some(s) => {
                // (it is a paragraph of its own)
                if out.last().is_some_and(|l| !l.trim().is_empty() && !l.trim().ends_with(':')) {
                    out.push(String::new());
                }
                out.push(s);
            }
            None => {
                if lang == "en" && !out.iter().rev().find(|l| !l.trim().is_empty()).is_some_and(|l| l.trim_end_matches(['*', '_', ' ']).ends_with(':')) {
                    out.push("\nThe table is on the screen.\n".into());
                }
                out.extend(lines[i..end].iter().map(|l| l.to_string()));
            }
        }
        i = end;
    }
    out.join("\n")
}
