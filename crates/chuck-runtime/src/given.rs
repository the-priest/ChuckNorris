//! What the user names with an @ goes along with their words, so that no step
//! is spent on fetching it: a file's text, what is in a folder, the picture
//! itself. What is too long comes as its beginning; what holds logins, and
//! what can't be put into words, is only named.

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
    let p = n.path.canonicalize().unwrap_or_else(|_| n.path.clone());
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
