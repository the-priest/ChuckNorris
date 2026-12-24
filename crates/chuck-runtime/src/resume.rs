//! A job that paused (out of budget, stuck, stopped, an outage too long)
//! can carry on exactly where it stopped: the Lead's conversation, the
//! criteria and every piece of evidence, and the checkpoint the
//! whole job started from. Kept on disk per folder and conversation, so
//! "Keep going" works after Chuck was closed, too, and two jobs in one
//! folder never pick up each other's work; a job that finishes clears it.

use chuck_core::DoneGate;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Resume {
    /// The request, as first asked.
    pub ask: String,
    pub folder: String,
    /// The conversation it belongs to (empty: the folder's own, as `chuck run` keeps it).
    #[serde(default)]
    pub thread: String,
    /// The project it had opened, when it was started somewhere else.
    #[serde(default)]
    pub work: Option<String>,
    /// Its plan: each step, and whether it's done.
    #[serde(default)]
    pub plan: Vec<(String, bool)>,
    /// It was only planning the job, and changes nothing.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub planning: bool,
    /// The how-tos it works by, by name.
    #[serde(default)]
    pub skills: Vec<String>,
    /// The first thing it read that somebody else wrote.
    #[serde(default)]
    pub strangers: Option<String>,
    /// The files it knows, and how they stood.
    #[serde(default)]
    pub files: Vec<(String, String)>,
    /// The Lead's conversation so far.
    pub convo: Vec<Value>,
    /// Where the task is in it (after any earlier turns of the chat).
    #[serde(default = "one")]
    pub head: usize,
    pub gate: DoneGate,
    /// The job had changed the folder.
    pub mutated: bool,
    /// The checkpoint taken before the job touched anything.
    pub checkpoint: Option<String>,
    /// Why it paused, and what was missing then.
    pub why: String,
    pub gaps: Vec<String>,
    /// Spent on this job across every run of it.
    pub spent_usd: f64,
    /// How many times it has been continued.
    pub runs: u32,
    pub saved_at: f64,
}

fn one() -> usize {
    1
}

impl Resume {
    /// Paused only because its money ran out (not stuck, not stopped).
    pub fn out_of_budget(&self) -> bool {
        self.why.contains("budget")
    }

    /// Something for it to read first when it goes on.
    pub(crate) fn hears(&mut self, said: &str) {
        match self.convo.last_mut().filter(|m| m["role"] == "user") {
            Some(m) => m["content"] = format!("{}\n\n{said}", m["content"].as_str().unwrap_or("")).into(),
            None => self.convo.push(serde_json::json!({"role": "user", "content": said})),
        }
    }
}

/// Where paused jobs are kept (the window's and `chuck`'s).
pub fn default_dir() -> PathBuf {
    chuck_store::ledger::data_dir().join("resume")
}

fn key(folder: &Path) -> String {
    let f = folder.canonicalize().unwrap_or_else(|_| folder.to_path_buf());
    chuck_store::checkpoint::sha1_hex(f.to_string_lossy().as_bytes())[..16].to_string()
}

pub fn path_in(dir: &Path, folder: &Path, thread: &str) -> PathBuf {
    let t: String = thread.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').collect();
    dir.join(if t.is_empty() { format!("{}.json", key(folder)) } else { format!("{}.{t}.json", key(folder)) })
}

pub fn save_in(dir: &Path, r: &Resume) {
    let p = path_in(dir, Path::new(&r.folder), &r.thread);
    if let Ok(t) = serde_json::to_vec(r) {
        let _ = chuck_store::write_whole(&p, &t);
    }
}

/// A conversation's paused job in `folder`.
pub fn load_in(dir: &Path, folder: &Path, thread: &str) -> Option<Resume> {
    serde_json::from_slice(&std::fs::read(path_in(dir, folder, thread)).ok()?).ok()
}

/// The job paused last in `folder`, whichever conversation it was in.
pub fn latest_in(dir: &Path, folder: &Path) -> Option<Resume> {
    let k = key(folder);
    std::fs::read_dir(dir).ok()?.flatten()
        .filter(|e| { let n = e.file_name().to_string_lossy().into_owned(); n.starts_with(&k) && n.ends_with(".json") })
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .max_by_key(|(t, _)| *t).and_then(|(_, p)| serde_json::from_slice(&std::fs::read(p).ok()?).ok())
}

pub fn clear_in(dir: &Path, folder: &Path, thread: &str) {
    let _ = std::fs::remove_file(path_in(dir, folder, thread));
}

/// What a conversation still knows when a job of it is over: the files it read or wrote, and how they stood.
#[derive(Debug, Default, Clone, serde::Serialize, serde::Deserialize)]
pub struct Known {
    #[serde(default)]
    pub strangers: Option<String>,
    #[serde(default)]
    pub files: Vec<(String, String)>,
}

/// Where that is. (A conversation in the terminal has no name: it ends with its program.)
pub fn known_in(dir: &Path, folder: &Path, thread: &str) -> PathBuf {
    let t = if thread.is_empty() { format!("p{}", std::process::id()) } else { thread.to_string() };
    let name = dir.file_name().unwrap_or_default().to_string_lossy().into_owned();
    path_in(&dir.with_file_name(format!("{name}-known")), folder, &t)
}

pub(crate) fn keep_known(p: &Path, k: &Known) {
    const MANY: usize = 200;
    if let Ok(t) = serde_json::to_vec(k) {
        let _ = chuck_store::write_whole(p, &t);
    }
    // (the oldest go)
    let mut all: Vec<_> = p.parent().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten().filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
    if all.len() > MANY {
        all.sort();
        all[..all.len() - MANY].iter().for_each(|(_, p)| _ = std::fs::remove_file(p));
    }
}

/// The paused job in `folder`, if there is one.
pub fn load(folder: &Path) -> Option<Resume> {
    latest_in(&default_dir(), folder)
}

/// The paused job of one conversation.
pub fn load_of(folder: &Path, thread: &str) -> Option<Resume> {
    load_in(&default_dir(), folder, thread)
}

/// "Keep going" and its like, said after a job paused: the user means that
/// job, not a new one.
pub fn go_on(text: &str) -> bool {
    let t: String = text.to_lowercase().chars().filter(|c| c.is_alphanumeric() || *c == ' ').collect();
    let t = t.split_whitespace().filter(|w| !matches!(*w, "please" | "pls" | "just" | "now" | "then" | "ok" | "okay" | "yes" | "and" | "chuck"))
        .collect::<Vec<_>>().join(" ");
    matches!(t.as_str(), "" | "continue" | "go on" | "go" | "keep going" | "carry on" | "resume" | "finish" | "finish it" | "finish the job"
        | "try again" | "continue it" | "continue the job" | "do it" | "dont stop" | "proceed") && text.chars().any(char::is_alphanumeric)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_conversation_keeps_its_own_paused_job() {
        let d = std::env::temp_dir().join(format!("chuck-resume-{}", std::process::id()));
        let r = |ask: &str, thread: &str| Resume { planning: false, strangers: None, files: Default::default(), ask: ask.into(), folder: "/".into(), thread: thread.into(), work: None, plan: vec![], skills: vec![], convo: vec![],
            head: 1, gate: DoneGate::new(ask, chuck_core::Scale::Small), mutated: false, checkpoint: None, why: String::new(), gaps: vec![],
            spent_usd: 0.0, runs: 0, saved_at: 0.0 };
        save_in(&d, &r("one", "a1"));
        save_in(&d, &r("two", "b2"));
        let ask = |t: &str| load_in(&d, Path::new("/"), t).map(|r| r.ask);
        assert_eq!((ask("a1"), ask("b2"), ask("")), (Some("one".into()), Some("two".into()), None));
        clear_in(&d, Path::new("/"), "b2");
        assert_eq!((ask("b2"), latest_in(&d, Path::new("/")).map(|r| r.ask)), (None, Some("one".into())));
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn keep_going_means_the_paused_job() {
        for t in ["keep going", "Continue, please!", "ok go on then", "yes", "don't stop"] {
            assert!(super::go_on(t), "{t}");
        }
        for t in ["", "?", "continue the refactor in b.rs", "what is left?", "stop", "no"] {
            assert!(!super::go_on(t), "{t}");
        }
    }
}
