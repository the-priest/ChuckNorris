//! Earlier conversations as something to look in: "what did we do about the
//! printer last month?". The window keeps one file per folder and one per
//! conversation closed (`fleet-chats/`), a terminal keeps its own beside
//! them, and the Python Chuck's are still there (`chats/`).

use crate::memory::stems;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// How many conversations are looked in, the newest first.
const FILES: usize = 500;
/// A file larger than this isn't read (pictures don't go in them, so none is).
const SIZE: u64 = 40_000_000;

/// One conversation: who said what.
#[derive(Clone, Debug)]
pub struct Talk {
    /// What it is asked for by.
    pub id: String,
    pub folder: String,
    /// The name the user gave it.
    pub name: String,
    pub at: SystemTime,
    /// (the user?, what was said)
    pub turns: Vec<(bool, String)>,
}

/// A place in a conversation that fits what was looked for.
#[derive(Clone, Debug)]
pub struct Hit {
    pub id: String,
    pub folder: String,
    pub at: SystemTime,
    /// What the user had asked, and the words around the best match.
    pub asked: String,
    pub said: String,
}

impl Talk {
    /// What it is called, or its first words.
    pub fn title(&self) -> String {
        if !self.name.is_empty() {
            return cut(&self.name, 100);
        }
        let t = self.turns.iter().find(|(u, t)| *u && !t.starts_with('/')).map_or("", |(_, t)| t);
        cut(&called(t), 100)
    }
}

/// What a conversation is called by the first thing said in it: the words,
/// without the marks of code.
pub fn called(said: &str) -> String {
    let words = said.lines().filter(|l| !l.trim_start().starts_with("```")).flat_map(str::split_whitespace).collect::<Vec<_>>().join(" ").replace('`', "");
    if words.trim().is_empty() { said.split_whitespace().collect::<Vec<_>>().join(" ") } else { words }
}

fn cut(s: &str, n: usize) -> String {
    let mut c = s.chars();
    let t: String = c.by_ref().take(n).collect();
    if c.next().is_some() { format!("{t}…") } else { t }
}

fn text(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Array(parts) => parts.iter().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join(" "),
        _ => String::new(),
    }
}

fn read(p: &Path, at: SystemTime) -> Option<Talk> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok()?;
    let mut turns = Vec::new();
    if let Some(e) = v["entries"].as_array() {
        for e in e {
            let t = e["text"].as_str().unwrap_or("");
            match e["k"].as_str().unwrap_or("") {
                "user" | "steer" => turns.push((true, t.to_string())),
                "lead" => turns.push((false, t.to_string())),
                // how a job ended is part of what was said
                "card" if e["kind"].as_str() == Some("DONE") => turns.push((false, t.to_string())),
                _ => {}
            }
        }
    } else {
        // the Python Chuck's: tool results went in as the user's, and aren't
        let inner = ["TOOL RESULTS", "RESEARCH BUDGET", "STEP BUDGET", "CONTINUE:", "I ran ", "FILE ", "CONVERSATION SUMMARY"];
        for m in v["history"].as_array()? {
            let t = text(&m["content"]);
            match m["role"].as_str() {
                Some("user") if !inner.iter().any(|i| t.starts_with(i)) => turns.push((true, t)),
                Some("assistant") => turns.push((false, t)),
                _ => {}
            }
        }
    }
    turns.retain(|(_, t)| !t.trim().is_empty());
    let name = p.file_name()?.to_string_lossy().into_owned();
    let folder = v["folder"].as_str().or(v["workspace"].as_str()).unwrap_or("").to_string();
    let called = v["name"].as_str().or(v["title"].as_str()).unwrap_or("").to_string();
    (!turns.is_empty()).then(|| Talk { id: crate::checkpoint::sha1_hex(name.as_bytes())[..6].to_string(), folder, name: called, at, turns })
}

/// Every conversation kept under `data`, newest first.
pub fn all(data: &Path) -> Vec<Talk> {
    let mut files: Vec<(SystemTime, PathBuf)> = ["fleet-chats", "chats"].iter().filter_map(|d| std::fs::read_dir(data.join(d)).ok()).flatten().flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json")).filter_map(|e| {
            let m = std::fs::symlink_metadata(e.path()).ok()?;
            (m.is_file() && m.len() < SIZE).then(|| (m.modified().unwrap_or(UNIX_EPOCH), e.path()))
        }).collect();
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    files.truncate(FILES);
    files.into_iter().filter_map(|(at, p)| read(&p, at)).collect()
}

/// The words around the first of `want` in `t`.
fn around(t: &str, want: &HashSet<String>, chars: usize) -> String {
    let words: Vec<&str> = t.split_whitespace().collect();
    let at = words.iter().position(|w| stems(w).iter().any(|s| want.contains(s))).unwrap_or(0);
    let from = at.saturating_sub(25);
    format!("{}{}", if from > 0 { "… " } else { "" }, cut(&words[from..].join(" "), chars))
}

/// The places that fit `words` best: rarer words count for more, and of two
/// that fit alike the newer comes first.
pub fn search(talks: &[Talk], words: &str, most: usize) -> Vec<Hit> {
    let want: HashSet<String> = stems(words).into_iter().collect();
    // an exchange: what was asked, and all that was said to it
    let mut places: Vec<(usize, String, String, HashSet<String>)> = Vec::new();
    for (i, t) in talks.iter().enumerate() {
        let mut asked = String::new();
        let mut said = String::new();
        // (its name leads to where it begins)
        let mut name = t.name.as_str();
        let mut close = |asked: &mut String, said: &mut String| {
            if !asked.is_empty() || !said.is_empty() {
                let s = stems(&format!("{} {asked} {said}", std::mem::take(&mut name))).into_iter().collect();
                places.push((i, std::mem::take(asked), std::mem::take(said), s));
            }
        };
        for (user, text) in &t.turns {
            if *user {
                close(&mut asked, &mut said);
                asked = text.clone();
            } else {
                said.push_str(text);
                said.push('\n');
            }
        }
        close(&mut asked, &mut said);
    }
    let n = places.len() as f64;
    let mut found: HashMap<&String, usize> = HashMap::new();
    for w in &want {
        found.insert(w, places.iter().filter(|p| p.3.contains(w)).count());
    }
    let mut hits: Vec<(f64, usize)> = places.iter().enumerate().filter_map(|(k, p)| {
        let score: f64 = want.iter().filter(|w| p.3.contains(*w)).map(|w| (1.0 + n / found[w].max(1) as f64).ln()).sum();
        // (the newest conversation gets a tenth more than the oldest)
        (score > 0.0).then(|| (score * (1.1 - 0.1 * p.0 as f64 / talks.len().max(1) as f64), k))
    }).collect();
    hits.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let best = hits.first().map_or(0.0, |h| h.0);
    hits.into_iter().take_while(|h| h.0 > best * 0.4).take(most).map(|(_, k)| {
        let (i, asked, said, _) = &places[k];
        let t = &talks[*i];
        Hit { id: t.id.clone(), folder: t.folder.clone(), at: t.at, asked: around(asked, &want, 300), said: around(said, &want, 900) }
    }).collect()
}

/// A terminal's conversation, kept beside the window's: Recent shows it and
/// it's found again. `begun`: what tells it from others of the folder.
pub fn keep(data: &Path, folder: &Path, begun: &str, turns: &[(bool, String)], model: &str) {
    let key = crate::checkpoint::sha1_hex(folder.to_string_lossy().as_bytes());
    let p = data.join("fleet-chats").join(format!("{}.{begun}.json", &key[..16]));
    let entries: Vec<Value> = turns.iter().map(|(u, t)| if *u { serde_json::json!({"k": "user", "text": t}) } else {
        serde_json::json!({"k": "lead", "text": t, "model": model}) }).collect();
    let history: Vec<Value> = turns.iter().map(|(u, t)| serde_json::json!([if *u { "user" } else { "lead" }, t])).collect();
    let mut v = serde_json::json!({"folder": folder.to_string_lossy(), "history": history, "entries": entries});
    // (a name the window gave it meanwhile stays)
    if let Some(name) = std::fs::read_to_string(&p).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).and_then(|v| v["name"].as_str().map(String::from)) {
        v["name"] = name.into();
    }
    let _ = crate::write_whole(&p, v.to_string().as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_said_is_found_again() {
        let d = std::env::temp_dir().join(format!("chuck-chats-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let say = |t: &[(&str, &str)]| t.iter().flat_map(|(a, b)| [(true, a.to_string()), (false, b.to_string())]).collect::<Vec<_>>();
        keep(&d, Path::new("/home/x"), "20260101-000000", &say(&[("the printer prints blank pages", "The black cartridge was empty: `lpstat` said so. Replaced."),
                                                                  ("thanks, and the weather?", "Sunny.")]), "m");
        keep(&d, Path::new("/home/x/shop"), "20260102-000000", &say(&[("add a cart to the shop", "Added in cart.js; tests pass.")]), "m");
        std::fs::create_dir_all(d.join("chats")).unwrap();
        std::fs::write(d.join("chats/old.json"), r#"{"workspace":"/w","history":[{"role":"user","content":"set up wireguard"},{"role":"user","content":"TOOL RESULTS wireguard"},{"role":"assistant","content":"The tunnel is up."}]}"#).unwrap();
        std::fs::write(d.join("chats/bad.json"), "{").unwrap();
        let t = all(&d);
        assert_eq!(t.len(), 3);
        let h = search(&t, "that printer problem", 5);
        assert_eq!(h.len(), 1, "{h:?}");
        assert!(h[0].said.contains("cartridge was empty") && h[0].asked.contains("blank pages") && h[0].folder == "/home/x", "{h:?}");
        assert!(search(&t, "wireguard", 5)[0].said.contains("tunnel is up"));
        assert!(search(&t, "submarine", 5).is_empty());
        // at the end of a sentence, inside a file's name, with an accent
        keep(&d, Path::new("/home/y"), "20260103-000000", &say(&[("wo ist die Übersicht?", "In overview.py, beside the ledger.")]), "m");
        let t = all(&d);
        for w in ["ledger", "overview", "übersicht"] {
            assert_eq!(search(&t, w, 5).first().map(|h| h.folder.clone()), Some("/home/y".to_string()), "{w}");
        }
        let open = t.iter().find(|t| t.id == h[0].id).unwrap();
        assert_eq!((open.turns.len(), open.title().as_str()), (4, "the printer prints blank pages"));
        // a name of its own: it is called that, found by it, and keeps it when its terminal goes on
        let p = std::fs::read_dir(d.join("fleet-chats")).unwrap().flatten().find(|e| e.file_name().to_string_lossy().contains("20260102")).unwrap().path();
        let named = std::fs::read_to_string(&p).unwrap().replacen('{', r#"{"name":"Checkout rework","#, 1);
        std::fs::write(&p, named).unwrap();
        keep(&d, Path::new("/home/x/shop"), "20260102-000000", &say(&[("add a cart to the shop", "Added in cart.js; tests pass."), ("and a button", "Done.")]), "m");
        let t = all(&d);
        let h = search(&t, "the checkout thing", 5);
        assert_eq!((h.len(), h[0].folder.as_str()), (1, "/home/x/shop"), "{h:?}");
        assert_eq!(t.iter().find(|t| t.id == h[0].id).map(|t| (t.title(), t.turns.len())), Some(("Checkout rework".to_string(), 4)));
        use std::os::unix::fs::PermissionsExt;
        for e in std::fs::read_dir(d.join("fleet-chats")).unwrap().flatten() {
            assert_eq!(e.metadata().unwrap().permissions().mode() & 0o777, 0o600);
        }
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(called("why does `x` fail?\n```py\nx()\n```"), "why does x fail? x()");
        assert_eq!(called("```"), "```");
    }
}
