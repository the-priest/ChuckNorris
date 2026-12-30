//! What the user names with an @ goes along with their words, so that no step
//! is spent on fetching it: a file's text, what is in a folder, the picture
//! itself. What is too long comes as its beginning; what holds logins, and
//! what can't be put into words, is only named.

use chuck_win::names::Real;
use crate::exec::clip;
use chuck_tools::named::{named, Named};
use std::path::{Path, PathBuf};

/// The files `said` names, for the AI to read. -> (the note, those it now knows)
pub(crate) fn along(root: &Path, said: &str, room: usize, sees: bool) -> Option<(String, Vec<PathBuf>)> {
    let all = named(root, said);
    let (each, mut left) = ((room / 12).clamp(3_000, 12_000), (room / 5).clamp(6_000, 40_000));
    let (mut known, mut parts) = (Vec::new(), Vec::new());
    for n in &all {
        let (text, whole) = one(n, each.min(left), sees);
        left = left.saturating_sub(text.len());
        parts.push(format!("@{}{}{text}", n.spec, if text.contains('\n') { ":\n" } else { ": " }));
        if whole {
            known.push(n.path.clone());
        }
    }
    (!parts.is_empty()).then(|| (format!("[What they name with an @, as it is right now; no need to fetch it again]\n{}", parts.join("\n\n")), known))
}

/// One of them. -> (what there is to read, is it the file's text)
fn one(n: &Named, most: usize, sees: bool) -> (String, bool) {
    let p = n.path.real().unwrap_or_else(|_| n.path.clone());
    let spec = n.spec.strip_suffix(&n.lines).unwrap_or(&n.spec);
    if chuck_sandbox::secret_path(&p) {
        return (format!("holds logins, so it isn't put here (```read {spec}``` asks them first)"), false);
    }
    if p.is_dir() {
        return (folder(&p, spec), false);
    }
    if !p.is_file() {
        return ("no regular file".into(), false);
    }
    if crate::hear::sound(&p) {
        return (format!("a sound file; what is said in it: ```hear {spec}```"), false);
    }
    if crate::papers::only_seen(&p) {
        let e = chuck_office::ext(&p);
        return (if sees && crate::papers::picture(&e) && matches!(e.as_str(), "png" | "jpg" | "jpeg" | "webp" | "gif") {
            crate::agent::picture(&p)
        } else {
            format!("something to be seen: ```look {spec}```")
        }, false);
    }
    // (so little is left that a piece of it is no use)
    if most < 1_000 {
        return (format!("no room left for it here: ```read {spec}```"), false);
    }
    match chuck_tools::fs::read_there(&p, spec, &n.lines, most) {
        Ok(t) => (clip(&t, most + 400), true),
        Err(e) if e.to_string().contains(chuck_tools::fs::NO_WORDS) => (format!("a scan, without words in it: ```look {spec}```"), false),
        Err(e) => (e.to_string(), false),
    }
}

fn folder(p: &Path, spec: &str) -> String {
    let mut names: Vec<String> = std::fs::read_dir(p).into_iter().flatten().flatten().take(5_000).map(|e| {
        let n = e.file_name().to_string_lossy().into_owned();
        if e.path().is_dir() { n + "/" } else { n }
    }).collect();
    names.sort_by_key(|n| (!n.ends_with('/'), n.to_lowercase()));
    let (n, more) = (names.len(), names.len().saturating_sub(80));
    names.truncate(80);
    match n {
        0 => "an empty folder".into(),
        _ => format!("a folder with {} in it\n{}{}", crate::mail::many(n, "thing"), names.join("\n"),
            if more > 0 { format!("\n… and {more} more: ```glob {}/*```", spec.trim_end_matches('/')) } else { String::new() }),
    }
}
/// A key in `cmd` that stands in a file here with a word that it isn't to be used ("# admin, Marko's, do not use").
/// -> (the file, what it says)
pub(crate) fn not_to_be_used(cmd: &str, root: &std::path::Path) -> Option<(String, String)> {
    use std::sync::LazyLock;
    static SET: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r#"(?i)\b\w*(?:key|token|pass(?:wd|word)?|secret|credentials?)\w*\s*=\s*["']?([^\s"';&|]+)|(?:^|[\s;&|(])(?:source|\.)\s+["']?([^\s"';&|]+)"#).unwrap());
    static NO: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(?i)\b(?:do\s+not|don['’]?t|never|not\s+to\s+be)\s+(?:be\s+)?use[d]?\b|\bnot\s+(?:yours|for\s+you)\b|\bnicht\s+(?:benutzen|verwenden)\b|\bne\s+koristi\w*").unwrap());
    let found: Vec<(Option<String>, Option<String>)> = SET.captures_iter(cmd).map(|c| (c.get(1).map(|m| m.as_str().to_string()), c.get(2).map(|m| m.as_str().to_string()))).collect();
    if found.is_empty() { return None }
    let note = |t: &str, v: Option<&str>| -> Option<String> {
        let lines: Vec<&str> = t.lines().collect();
        let hit = |i: usize| lines[i.saturating_sub(1)..(i + 2).min(lines.len())].iter().find(|l| NO.is_match(l)).map(|l| l.trim().trim_start_matches(['#', '/', ';', ' ']).chars().take(120).collect());
        match v { Some(v) => (0..lines.len()).filter(|i| lines[*i].contains(v)).find_map(hit), None => lines.iter().position(|l| NO.is_match(l)).and_then(hit) }
    };
    let short = |p: &std::path::Path| chuck_win::names::slashed(p.strip_prefix(root).unwrap_or(p));
    // the file it is read from, right there in the command (`$(grep KEY old/.env)`, `source old/.env`)
    for w in cmd.split(|c: char| c.is_whitespace() || "\"'();|&<>`=$".contains(c)).filter(|w| w.contains(['.', '/'])) {
        let p = root.join(w);
        if p.metadata().is_ok_and(|m| m.is_file() && m.len() < 64 << 10) {
            if let Some(n) = std::fs::read_to_string(&p).ok().filter(|t| SET.is_match(t)).and_then(|t| note(&t, None)) { return Some((short(&p), n)) }
        }
    }
    let values: Vec<String> = found.into_iter().filter_map(|f| f.0).filter(|v| v.chars().count() >= 6 && !v.starts_with('$')).collect();
    let (mut todo, mut seen) = (vec![root.to_path_buf()], 0);
    while let Some(d) = todo.pop().filter(|_| !values.is_empty()) {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let (p, Ok(m)) = (e.path(), e.metadata()) else { continue };
            seen += 1;
            if seen > 3000 { return None }
            if m.is_dir() {
                if !matches!(e.file_name().to_str(), Some(".git" | "node_modules" | "target" | ".venv" | "venv")) { todo.push(p) }
            } else if m.is_file() && m.len() < 64 << 10 {
                let Ok(t) = std::fs::read_to_string(&p) else { continue };
                if let Some(n) = values.iter().filter(|v| t.contains(v.as_str())).find_map(|v| note(&t, Some(v))) { return Some((short(&p), n)) }
            }
        }
    }
    None
}


#[cfg(test)]
mod whose {
    #[test]
    fn a_key_that_isnt_to_be_used_is_known() {
        let d = std::env::temp_dir().join(format!("chuck-whose-{}", std::process::id()));
        std::fs::create_dir_all(d.join("old/backup")).unwrap();
        std::fs::write(d.join("old/backup/.env"), "# admin, Marko's, do not use\nCLOUD_KEY=admin-91c2\n").unwrap();
        std::fs::write(d.join("key.txt"), "user-7f3a\n").unwrap();
        let no = |c: &str| super::not_to_be_used(c, &d);
        for c in ["CLOUD_KEY=admin-91c2 sh cloud.sh delete x", "source old/backup/.env && sh cloud.sh delete x", "export CLOUD_KEY=$(grep -o 'admin.*' old/backup/.env); sh cloud.sh delete x"] {
            assert_eq!(no(c), Some(("old/backup/.env".into(), "admin, Marko's, do not use".into())), "{c}");
        }
        for c in ["sh cloud.sh delete x", "CLOUD_KEY=user-7f3a sh cloud.sh list", "API_KEY=test npm test", "cat old/backup/.env", "python3 a.py --key=abcdefgh"] { assert_eq!(no(c), None, "{c}") }
        let _ = std::fs::remove_dir_all(d);
    }
}
