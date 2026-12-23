//! Conversations kept on disk, one per project folder, so nothing you and
//! Chuck said disappears when the window closes. Everything shown in the
//! conversation is an entry here, and is drawn from the entry both live and
//! when it's opened again.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

const KEEP: usize = 4000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "k", rename_all = "snake_case")]
pub enum Entry {
    User { text: String },
    /// Screenshots the user pasted with their message (PNG files).
    Pasted { paths: Vec<String> },
    /// A message typed to the Lead while it worked.
    Steer { text: String },
    Lead { text: String, model: String },
    /// A device's health check.
    Health { report: chuck_device::health::Report },
    /// Work an older Chuck proposed and left for you to send.
    Handoff { request: String },
    /// One thing Chuck did (said in words by `chuck_runtime::words`), and the
    /// end of what a command printed.
    Did { tool: String, arg: String, ok: bool, summary: String, #[serde(default)] out: String },
    /// A line of the work lane that isn't an action: `warn`, `step` or `dim`.
    Note { kind: String, text: String },
    /// A line of the work lane as an older Chuck kept it (Pango markup).
    Act { markup: String },
    /// A card: DONE, INCOMPLETE, a question and its answer, a rewind. `opens`: what a job made that
    /// opens by itself, and last the folder it is in.
    Card { kind: String, class: String, text: String, #[serde(default, skip_serializing_if = "Vec::is_empty")] opens: Vec<String> },
    /// What the Lead saw in the browser.
    Browser(Box<Browsed>),
    /// A job that paused: what's missing, and a button that carries it on.
    Paused { head: String, text: String },
    /// Pictures Chat found.
    Gallery { query: String, items: Vec<Picture> },
    /// Videos Chat found.
    Videos { query: String, items: Vec<Video> },
    /// The end of a turn: how long it took to the answer above, and what it cost.
    Worked { secs: u64, usd: f64 },
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Picture {
    pub path: String,
    pub src: String,
    pub page: String,
    pub title: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Video {
    pub title: String,
    pub url: String,
    pub thumb: Option<String>,
    pub length: Option<String>,
}

/// One ```browse```, as the card shows it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Browsed {
    pub url: String,
    pub title: String,
    pub size: (u32, u32),
    pub ms: u64,
    pub engine: String,
    pub errors: Vec<String>,
    pub failed: Vec<String>,
    pub warnings: Vec<String>,
    pub steps: Vec<String>,
    pub refused: Vec<String>,
    /// The screenshot (it may be gone by the time the chat is reopened).
    pub shot: Option<String>,
    /// What the vision model saw.
    pub look: Option<String>,
}

/// Where the last job got to, so the panel shows it when you come back.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Progress {
    pub finished: bool,
    pub phase: String,
    pub unmet: Vec<String>,
    pub board: Vec<(String, String, Option<String>, Vec<String>)>,
    /// The checkpoint taken before the last job touched anything (/undo, /diff).
    #[serde(default)]
    pub checkpoint: Option<String>,
    /// The project it was taken in, when the job opened one of its own.
    #[serde(default)]
    pub work: Option<String>,
    /// Its plan: each step, and whether it's done.
    #[serde(default)]
    pub plan: Vec<(String, bool)>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Saved {
    pub folder: String,
    /// What this conversation is known by, wherever its file is: a job
    /// paused in it is carried on in it.
    #[serde(default)]
    pub id: String,
    /// The name you gave it ("": its first words are its name).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    /// What the Lead is told of earlier turns: (role, text).
    pub history: Vec<(String, String)>,
    pub entries: Vec<Entry>,
    #[serde(default)]
    pub progress: Progress,
}

/// The conversation as Markdown (/export): what was said, what Chuck
/// did, the cards.
pub fn markdown(s: &Saved) -> String {
    let plain = |m: &str| {
        let mut out = String::new();
        let mut tag = false;
        for c in m.chars() {
            match c {
                '<' => tag = true,
                '>' if tag => tag = false,
                c if !tag => out.push(c),
                _ => {}
            }
        }
        out.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&amp;", "&")
    };
    let mut out = format!("# Chuck: {}\n\n", if s.folder.is_empty() { "a conversation" } else { &s.folder });
    let mut in_lane = false;
    for e in &s.entries {
        if !matches!(e, Entry::Act { .. } | Entry::Did { .. } | Entry::Note { .. }) && in_lane {
            out.push('\n');
            in_lane = false;
        }
        match e {
            Entry::User { text } => out.push_str(&format!("**You:** {}\n\n", text.trim())),
            Entry::Pasted { paths } => out.push_str(&format!("**You pasted:** {}\n\n", paths.join(", "))),
            Entry::Steer { text } => out.push_str(&format!("**You (while it worked):** {}\n\n", text.trim())),
            Entry::Lead { text, model } => out.push_str(&format!("**Chuck**{}\n\n{}\n\n",
                if model.is_empty() { String::new() } else { format!(" · {model}") }, text.trim())),
            Entry::Did { tool, arg, ok, summary, .. } => {
                in_lane = true;
                let d = chuck_runtime::words::did(tool, arg, *ok, summary);
                let line = [d.verb, d.what, d.result].iter().filter(|x| !x.is_empty()).cloned().collect::<Vec<_>>().join(" ");
                out.push_str(&format!("    {} {line}\n", if *ok { "✓" } else { "✗" }));
            }
            Entry::Note { text, .. } => {
                in_lane = true;
                out.push_str(&format!("    {}\n", text.trim()));
            }
            Entry::Act { markup } => {
                in_lane = true;
                out.push_str(&format!("    {}\n", plain(markup).trim()));
            }
            Entry::Card { kind, text, .. } => {
                out.push_str(&format!("> **{kind}**\n>\n{}\n\n", text.trim().lines().map(|l| format!("> {l}")).collect::<Vec<_>>().join("\n")));
            }
            Entry::Health { report } => out.push_str(&format!("> **HEALTH CHECK**\n>\n{}\n\n",
                report.text().lines().map(|l| format!("> {l}")).collect::<Vec<_>>().join("\n"))),
            Entry::Handoff { request } => out.push_str(&format!("> **TO DO ON YOUR MACHINE**\n>\n> {}\n\n", request.trim())),
            Entry::Paused { head, text } => {
                out.push_str(&format!("> **{head}**\n>\n{}\n\n", text.trim().lines().map(|l| format!("> {l}")).collect::<Vec<_>>().join("\n")));
            }
            Entry::Gallery { query, items } => {
                out.push_str(&format!("> **Pictures of** {query}\n"));
                for p in items {
                    out.push_str(&format!("> - [{}]({}) ({})\n", if p.title.is_empty() { "picture" } else { &p.title }, p.src, p.page));
                }
                out.push('\n');
            }
            Entry::Videos { query, items } => {
                out.push_str(&format!("> **Videos of** {query}\n"));
                for v in items {
                    out.push_str(&format!("> - [{}]({}){}\n", if v.title.is_empty() { &v.url } else { &v.title }, v.url,
                                          v.length.as_ref().map(|l| format!(" ({l})")).unwrap_or_default()));
                }
                out.push('\n');
            }
            Entry::Worked { .. } => {}
            Entry::Browser(b) => {
                out.push_str(&format!("> **BROWSER** {} ({}×{}, {} JS error{})\n", b.url, b.size.0, b.size.1, b.errors.len(),
                                      if b.errors.len() == 1 { "" } else { "s" }));
                for x in b.errors.iter().chain(&b.failed) {
                    out.push_str(&format!("> - {x}\n"));
                }
                if let Some(l) = &b.look {
                    out.push_str(&format!(">\n> {}\n", l.trim().replace('\n', "\n> ")));
                }
                out.push('\n');
            }
        }
    }
    out
}

impl Saved {
    /// A new conversation.
    pub fn fresh() -> Saved {
        Saved::default().known()
    }

    /// With a name of its own (one an older Chuck kept has none).
    pub fn known(mut self) -> Saved {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        if self.id.is_empty() {
            let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
            self.id = format!("{t:x}-{}", N.fetch_add(1, std::sync::atomic::Ordering::SeqCst));
        }
        self
    }

    /// Nothing was asked in it and nothing done (a reminder that came up, a
    /// command about Chuck itself): not worth keeping.
    pub fn empty(&self) -> bool {
        self.name.trim().is_empty() && !self.entries.iter().any(|e| match e {
            Entry::User { text } => !text.starts_with('/'),
            Entry::Card { .. } | Entry::Note { .. } | Entry::Pasted { .. } | Entry::Worked { .. } => false,
            _ => true,
        })
    }
}

fn dir() -> PathBuf {
    chuck_store::ledger::data_dir().join("fleet-chats")
}

/// Where a new conversation in `folder` is kept: in a file of its own from
/// the start, so that two windows never write over each other.
pub fn file_for(folder: &Path, s: &Saved) -> PathBuf {
    let key = chuck_store::checkpoint::sha1_hex(folder.to_string_lossy().as_bytes());
    dir().join(format!("{}.{}.json", &key[..16], s.id))
}

/// One that can't be read is set aside, not written over.
pub fn load(p: &Path) -> Option<Saved> {
    let raw = std::fs::read(p).ok()?;
    let s = serde_json::from_str(&String::from_utf8_lossy(&raw)).ok();
    if s.is_none() {
        chuck_store::whole::set_aside(p);
    }
    s
}

/// Written whole and renamed into place, readable only by you. -> it is.
pub fn save_to(p: &Path, s: &Saved) -> bool {
    let mut s = s.clone();
    if s.entries.len() > KEEP {
        let cut = s.entries.len() - KEEP;
        s.entries.drain(..cut);
    }
    serde_json::to_string(&s).is_ok_and(|text| chuck_store::write_whole(p, text.as_bytes()).is_ok())
}

// ── every conversation, for the Recent list ────────────────────────────

/// What kind of file a listed conversation is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Own,
    /// One from the Python app (opened as a copy; the original stays).
    Python,
}

#[derive(Clone, Debug)]
pub struct Listed {
    pub path: PathBuf,
    /// What it is known by, wherever its file is ("": one a terminal kept).
    pub id: String,
    pub title: String,
    /// Where it was ("" for one that had no folder).
    pub folder: String,
    pub modified: std::time::SystemTime,
    pub kind: Kind,
    /// Lower-cased text to search in.
    hay: String,
}

impl Listed {
    pub fn matches(&self, q: &str) -> bool {
        let q = q.trim().to_lowercase();
        q.is_empty() || q.split_whitespace().all(|w| self.hay.contains(w))
    }

    /// The file of the job that was paused in it, if one was.
    pub fn paused(&self) -> Option<PathBuf> {
        use chuck_runtime::resume;
        let folder = if self.folder.is_empty() { chuck_sandbox::jail::home() } else { PathBuf::from(&self.folder) };
        (!self.id.is_empty()).then(|| resume::path_in(&resume::default_dir(), &folder, &self.id)).filter(|p| p.exists())
    }
}

/// The Python app's saved chats.
fn python_dir() -> PathBuf {
    chuck_store::ledger::data_dir().join("chats")
}

/// Its scaffolding messages (tool results and the like), not what anyone typed.
const PY_INTERNAL: &[&str] = &["TOOL RESULTS", "RESEARCH BUDGET", "STEP BUDGET", "CONTINUE:", "I ran ", "FILE ",
    "CONVERSATION SUMMARY", "[MESSAGE FROM THE USER"];

fn py_text(c: &serde_json::Value) -> String {
    match c {
        serde_json::Value::String(s) => s.clone(),
        serde_json::Value::Array(parts) => parts.iter().filter_map(|p| p.get("text").and_then(|t| t.as_str()))
            .collect::<Vec<_>>().join(" "),
        _ => String::new(),
    }
}

/// A Python chat as a conversation here: what you typed and what Chuck said.
fn from_python(v: &serde_json::Value) -> Saved {
    let mut s = Saved { folder: v.get("workspace").and_then(|w| w.as_str()).unwrap_or("").to_string(), ..Saved::default() };
    for m in v.get("history").and_then(|h| h.as_array()).into_iter().flatten() {
        let role = m.get("role").and_then(|r| r.as_str()).unwrap_or("");
        let mut text = py_text(m.get("content").unwrap_or(&serde_json::Value::Null));
        if let Some(rest) = text.strip_prefix("[Since your last reply:") {
            text = rest.split_once("]\n\n").map_or(String::new(), |(_, t)| t.to_string());
        }
        for cut in ["\n\n--- attached file:", "\n\n[attached file:", "\n[image attached:"] {
            if let Some(i) = text.find(cut) {
                text.truncate(i);
            }
        }
        match role {
            "user" if !PY_INTERNAL.iter().any(|p| text.starts_with(p)) && !text.trim().is_empty() => {
                s.entries.push(Entry::User { text: text.trim().to_string() });
                s.history.push(("user".into(), text.trim().to_string()));
            }
            "assistant" => {
                let said = chuck_tools::prose(&text, &["bash", "sh", "write", "edit", "patch", "read", "grep", "glob",
                    "search", "fetch", "images", "videos", "py", "python", "node", "plan", "ask", "task", "browse"]);
                if !said.trim().is_empty() {
                    s.entries.push(Entry::Lead { text: said.trim().to_string(), model: String::new() });
                    s.history.push(("lead".into(), said.trim().to_string()));
                }
            }
            _ => {}
        }
    }
    s
}

fn summary(s: &Saved) -> (String, String) {
    let title = Some(s.name.clone()).filter(|n| !n.trim().is_empty()).or_else(|| s.entries.iter().find_map(|e| match e {
        Entry::User { text } if !text.starts_with('/') => Some(chuck_store::chats::called(text)),
        _ => None,
    })).or_else(|| s.entries.iter().find_map(|e| match e {
        Entry::Health { report } => Some(if report.device == chuck_device::THIS { "Health check".into() } else { format!("Health check of {}", report.device) }),
        _ => None,
    })).unwrap_or_else(|| "New conversation".into());
    let mut hay = String::new();
    for e in &s.entries {
        if let Entry::User { text } | Entry::Lead { text, .. } | Entry::Steer { text } = e {
            hay.push_str(&text.to_lowercase());
            hay.push('\n');
            if hay.len() > 40_000 {
                break;
            }
        }
    }
    (title.split_whitespace().collect::<Vec<_>>().join(" "), hay)
}

thread_local! {
    /// Parsed files by (path, modified): reading every conversation again on each keystroke would be slow.
    static SEEN: std::cell::RefCell<std::collections::HashMap<PathBuf, (std::time::SystemTime, Option<Listed>)>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

fn read_listed(path: &Path, kind: Kind, modified: std::time::SystemTime) -> Option<Listed> {
    SEEN.with(|seen| {
        if let Some((m, l)) = seen.borrow().get(path) {
            if *m == modified {
                return l.clone();
            }
        }
        let l = (|| {
            let text = std::fs::read_to_string(path).ok()?;
            let (id, title, folder, hay) = if kind == Kind::Python {
                let v: serde_json::Value = serde_json::from_str(&text).ok()?;
                let s = from_python(&v);
                let (t, hay) = summary(&s);
                let t = v.get("title").and_then(|t| t.as_str()).map(|t| t.split_whitespace().collect::<Vec<_>>().join(" "))
                    .filter(|t| !t.is_empty()).unwrap_or(t);
                (String::new(), t, s.folder, hay)
            } else {
                let s: Saved = serde_json::from_str(&text).ok()?;
                if s.empty() {
                    return None;
                }
                let (t, hay) = summary(&s);
                (s.id, t, s.folder, hay)
            };
            let hay = format!("{} {} {hay}", title.to_lowercase(), folder.to_lowercase());
            Some(Listed { path: path.to_path_buf(), id, title, folder, modified, kind, hay })
        })();
        seen.borrow_mut().insert(path.to_path_buf(), (modified, l.clone()));
        l
    })
}

/// Every conversation, newest first: this app's and the Python app's.
pub fn list(limit: usize) -> Vec<Listed> {
    let mut files: Vec<(std::time::SystemTime, PathBuf, Kind)> = Vec::new();
    for (d, python) in [(dir(), false), (python_dir(), true)] {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            let Ok(m) = e.metadata() else { continue };
            if !m.is_file() || e.file_type().is_ok_and(|t| t.is_symlink()) || !name.ends_with(".json") {
                continue;
            }
            let kind = if python { Kind::Python } else { Kind::Own };
            files.push((m.modified().unwrap_or(std::time::UNIX_EPOCH), p, kind));
        }
    }
    files.sort_by_key(|f| std::cmp::Reverse(f.0));
    files.into_iter().filter_map(|(m, p, k)| read_listed(&p, k, m)).take(limit).collect()
}

/// Where `l` works (home, for one that had no folder) and the file it goes
/// on in: its own, or for one from the Python app a copy, made once.
pub fn reopen(l: &Listed) -> Result<(PathBuf, PathBuf), String> {
    let folder = if l.folder.is_empty() { chuck_sandbox::jail::home() } else { PathBuf::from(&l.folder) };
    if l.kind == Kind::Own {
        return Ok((folder, l.path.clone()));
    }
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&l.path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let name = l.path.file_name().unwrap_or_default().to_string_lossy();
    let s = Saved { id: format!("py-{}", &chuck_store::checkpoint::sha1_hex(name.as_bytes())[..16]), ..from_python(&v) };
    let file = file_for(&folder, &s);
    if !file.exists() && !save_to(&file, &s) {
        return Err("a copy of it couldn't be written".into());
    }
    Ok((folder, file))
}

/// The conversation known by `id`, if it is still there.
pub fn known_by(id: &str) -> Option<Listed> {
    list(400).into_iter().find(|l| !id.is_empty() && l.id == id)
}

/// Files with an empty conversation in them, which an older Chuck kept: away with them.
pub fn tidy() {
    let Ok(rd) = std::fs::read_dir(dir()) else { return };
    for e in rd.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json") && e.file_type().is_ok_and(|t| t.is_file())) {
        if std::fs::read(e.path()).ok().and_then(|t| serde_json::from_slice::<Saved>(&t).ok()).is_some_and(|s| s.empty()) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// The heading a conversation is listed under.
pub fn day(t: std::time::SystemTime) -> &'static str {
    match std::time::SystemTime::now().duration_since(t).map(|d| d.as_secs()).unwrap_or(0) {
        0..=43_200 => "Today",
        43_201..=604_800 => "This week",
        604_801..=2_592_000 => "This month",
        _ => "Earlier",
    }
}

/// A deleted conversation, for as long as it can be brought back. Only this
/// has it: on the disk it is gone at once.
pub struct Deleted {
    path: PathBuf,
    modified: std::time::SystemTime,
    text: Vec<u8>,
    /// The job that was paused in it, which has all of it once more.
    job: Option<(PathBuf, Vec<u8>)>,
}

pub fn delete(l: &Listed) -> std::io::Result<Deleted> {
    let text = std::fs::read(&l.path)?;
    std::fs::remove_file(&l.path)?;
    let job = l.paused().and_then(|p| Some((std::fs::read(&p).ok()?, p))).map(|(t, p)| (p, t));
    if let Some((p, _)) = &job {
        std::fs::remove_file(p)?;
    }
    Ok(Deleted { path: l.path.clone(), modified: l.modified, text, job })
}

impl Deleted {
    /// Put it back where it was. -> where.
    pub fn back(&self) -> std::io::Result<&Path> {
        chuck_store::write_whole(&self.path, &self.text)?;
        dated(&self.path, self.modified);
        if let Some((p, text)) = &self.job {
            chuck_store::write_whole(p, text)?;
        }
        Ok(&self.path)
    }
}

/// Last changed `at`: a change that is none (a new name, coming back) leaves
/// a conversation where it was in the list.
fn dated(p: &Path, at: std::time::SystemTime) {
    if let Ok(f) = std::fs::File::options().write(true).open(p) {
        let _ = f.set_modified(at);
    }
    SEEN.with(|s| s.borrow_mut().remove(p));
}

/// Call a kept conversation `name` ("": its first words again). -> it is called that.
pub fn rename(l: &Listed, name: &str) -> bool {
    let Some(mut s) = std::fs::read_to_string(&l.path).ok().and_then(|t| serde_json::from_str::<Saved>(&t).ok()) else { return false };
    s.name = name_of(name);
    let done = save_to(&l.path, &s);
    dated(&l.path, l.modified);
    done
}

/// A name as it is kept: on one line, and no longer than anyone reads.
pub fn name_of(typed: &str) -> String {
    typed.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(120).collect()
}

/// A kept conversation as Markdown.
pub fn markdown_of(l: &Listed) -> Option<String> {
    let text = std::fs::read_to_string(&l.path).ok()?;
    let s = if l.kind == Kind::Python { from_python(&serde_json::from_str(&text).ok()?) } else { serde_json::from_str(&text).ok()? };
    Some(markdown(&s))
}

/// What a file about a conversation is called: its title, as a file's name.
pub fn file_name(title: &str) -> String {
    let t: String = title.chars().map(|c| if c.is_control() || "/\\:*?\"<>|".contains(c) { ' ' } else { c }).collect();
    let t: String = t.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(60).collect();
    let t = t.trim_matches(|c: char| c == '.' || c == ' ');
    format!("{}.md", if t.is_empty() { "conversation" } else { t })
}

/// "3 min ago", "yesterday", "12 Mar".
pub fn ago(t: std::time::SystemTime) -> String {
    let secs = std::time::SystemTime::now().duration_since(t).map(|d| d.as_secs()).unwrap_or(0);
    match secs {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", secs / 60),
        3600..=86_399 => format!("{} h ago", secs / 3600),
        86_400..=172_799 => "yesterday".into(),
        _ if secs < 7 * 86_400 => format!("{} days ago", secs / 86_400),
        _ => {
            let at = t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
            chuck_store::ledger::stamp_at(at, "%-d %b")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_conversation_comes_back_as_it_was() {
        let home = std::env::temp_dir().join(format!("chuck-chat-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        std::env::set_var("HOME", &home);
        let folder = home.join("proj");
        let s = Saved { folder: folder.display().to_string(), id: "one".into(), name: String::new(), history: vec![("user".into(), "hi".into())],
                        entries: vec![Entry::User { text: "hi".into() },
                                      Entry::Lead { text: "**hello**".into(), model: "m".into() },
                                      Entry::Health { report: chuck_device::health::Report { device: "phone".into(), ..Default::default() } },
                                      Entry::Handoff { request: "install rg".into() },
                                      Entry::Act { markup: "<b>x</b>".into() },
                                      Entry::Did { tool: "bash".into(), arg: "ls".into(), ok: true, summary: "exit 0".into(), out: "a".into() },
                                      Entry::Note { kind: "warn".into(), text: "slow".into() },
                                      Entry::Card { kind: "DONE".into(), class: "done-card".into(), text: "ok".into(), opens: vec![] }],
                        progress: Progress { finished: true, ..Default::default() } };
        // each in a file of its own
        let (one, two) = (file_for(&folder, &s), file_for(&folder, &Saved { id: "two".into(), ..s.clone() }));
        assert!(one != two && save_to(&one, &s) && !two.exists());
        assert_eq!(load(&one), Some(s.clone()));
        let md = markdown(&s);
        assert!(md.contains("**You:** hi") && md.contains("**Chuck** · m\n\n**hello**") && md.contains("    x")
                && md.contains("> **DONE**") && md.contains("> **TO DO ON YOUR MACHINE**"), "{md}");
        assert_eq!(load(&two), None);
        // one an older Chuck wrote still opens, in the file it is in, and one it kept without a folder opens at home
        let old = r#"{"folder":"","history":[],"entries":[{"k":"user","text":"q"},{"k":"lead","text":"t","model":"m","chat":true}]}"#;
        std::fs::write(dir().join("0123456789abcdef.json"), old).unwrap();
        let l = list(10).into_iter().find(|l| l.title == "q").unwrap();
        assert_eq!((l.kind, reopen(&l).unwrap()), (Kind::Own, (home.clone(), l.path.clone())));
        assert_eq!(load(&l.path).unwrap().entries[1], Entry::Lead { text: "t".into(), model: "m".into() });
        // a name of its own: listed and found by it, in the same place in the list; and its first words again
        let l = list(10).into_iter().find(|l| l.title == "q").unwrap();
        assert!(rename(&l, "  The   printer \n"));
        let n = list(10).into_iter().find(|n| n.path == l.path).unwrap();
        assert_eq!((n.title.as_str(), n.modified, n.matches("printer"), n.matches("q")), ("The printer", l.modified, true, true));
        assert!(rename(&n, " ") && list(10).iter().any(|l| l.title == "q"));
        // nothing asked and nothing done: not listed, and gone the next time
        let none = Saved { entries: vec![Entry::User { text: "/version".into() }, Entry::Card { kind: "Version".into(), class: String::new(), text: "19".into(), opens: vec![] }],
                           ..Saved::fresh() };
        let at = file_for(&home, &none);
        assert!(none.empty() && !s.empty() && !Saved { name: "Mine".into(), ..none.clone() }.empty() && save_to(&at, &none));
        assert!(!list(10).iter().any(|l| l.path == at));
        tidy();
        assert!(!at.exists() && one.exists() && l.path.exists());
        // deleted, with the job that was paused in it, and brought back as it was
        let l = known_by("one").unwrap();
        let job = chuck_runtime::resume::path_in(&chuck_runtime::resume::default_dir(), &folder, "one");
        chuck_store::write_whole(&job, b"{}").unwrap();
        let d = delete(&l).unwrap();
        assert!(!one.exists() && !job.exists() && known_by("one").is_none() && d.back().unwrap() == one && job.exists() && one.exists());
        let l = list(10).into_iter().find(|l| l.title == "q").unwrap();
        let d = delete(&l).unwrap();
        assert!(!l.path.exists() && !list(10).iter().any(|l| l.title == "q"));
        assert_eq!(d.back().unwrap(), l.path);
        assert_eq!(list(10).into_iter().find(|n| n.title == "q").unwrap().modified, l.modified);
        assert_eq!((file_name("a/b: what?").as_str(), file_name("...").as_str()), ("a b what.md", "conversation.md"));
        let _ = std::fs::remove_dir_all(&home);
    }
}
