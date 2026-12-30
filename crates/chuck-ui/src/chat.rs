//! Conversations kept on disk, each in a file of its own, so nothing you and
//! Chuck said disappears when the window closes. Everything shown in the
//! conversation is an entry here, and is drawn from the entry both live and
//! when it's opened again. Two windows may have the same one open: what each
//! of them adds is kept.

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
    /// What was asked changed this folder: the point that has it as it was before.
    Before { folder: String, sha: String },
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
    /// What you ask is planned first, and nothing is changed until you say yes to the plan.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub plan_first: bool,
    /// What was asked for, while there is only a plan for it.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub planned: String,
    /// What the Lead is told of earlier turns: (role, text).
    pub history: Vec<(String, String)>,
    pub entries: Vec<Entry>,
    #[serde(default)]
    pub progress: Progress,
    /// What was typed and not sent yet, each with the window in whose box
    /// it is: two may have the same conversation open.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub drafts: Vec<(String, String)>,
    /// The window a job is at work for in it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at_work: Option<String>,
}

/// A window, by the process it is: its number, and when it began (the number
/// is another's some day). None: there is no such process.
#[cfg(target_os = "macos")]
fn window_of(pid: u32) -> Option<String> {
    Some(format!("{pid}-{}", chuck_mac::began(pid as i32)?))
}

#[cfg(not(target_os = "macos"))]
fn window_of(pid: u32) -> Option<String> {
    let stat = std::fs::read(format!("/proc/{pid}/stat")).ok()?;
    let stat = String::from_utf8_lossy(&stat);
    Some(format!("{pid}-{}", stat.rsplit_once(") ")?.1.split(' ').nth(19)?))
}

fn me() -> &'static str {
    static ME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    ME.get_or_init(|| window_of(std::process::id()).unwrap_or_else(|| std::process::id().to_string()))
}

/// It was closed, or killed, or its computer went off.
fn gone(w: &str) -> bool {
    w != me() && w.split('-').next().and_then(|p| p.parse().ok()).and_then(window_of).as_deref() != Some(w)
}

fn elsewhere(w: Option<&str>) -> bool {
    w.is_some_and(|w| w != me() && !gone(w))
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
            Entry::Worked { .. } | Entry::Before { .. } => {}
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

    /// As far as entry `at`: what was said and done up to there, for a conversation of its own.
    pub fn until(&self, at: usize) -> Saved {
        // (with what belongs to that answer: how long it took, and what was there before)
        let more = self.entries.iter().skip(at + 1).take_while(|e| matches!(e, Entry::Worked { .. } | Entry::Before { .. })).count();
        let entries = &self.entries[..(at + 1 + more).min(self.entries.len())];
        let turn = |before: usize, text: &str| self.history[..before].iter().rposition(|(who, t)| who == "user" && !text.trim().is_empty() && t.trim_start().starts_with(text.trim()));
        let said = |e: &Entry| if let Entry::User { text } = e { Some(text.clone()) } else { None };
        // what the AI is told of: less what was asked after it (the last time those words were said is the last time they are there)
        let mut end = self.history.len();
        for text in self.entries[entries.len()..].iter().rev().filter_map(said) {
            end = turn(end, &text).unwrap_or(end);
        }
        if let Some(last) = entries.iter().rev().find_map(said).and_then(|t| turn(end, &t)) {
            end = self.history[..end].iter().enumerate().skip(last + 1).find(|(_, h)| h.0 == "user").map_or(end, |(i, _)| i);
        }
        let mut history = self.history[..end].to_vec();
        if history.last().is_some_and(|h| h.0 == "user") {
            history.push(("lead".into(), "[This is being done in another conversation, which this one is a copy of.]".into()));
        }
        // (a plan that waits for a yes waits for it there, too)
        let planned = if entries.len() == self.entries.len() { self.planned.clone() } else { String::new() };
        Saved { folder: self.folder.clone(), plan_first: self.plan_first, planned, history, entries: entries.to_vec(), ..Saved::fresh() }
    }

    /// What it is called in the list.
    pub fn title(&self) -> String {
        summary(self).0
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

    /// What stands in this window's box, unsent.
    pub fn draft(&self) -> &str {
        self.drafts.iter().find(|d| d.0 == me()).map_or("", |d| &d.1)
    }

    pub fn set_draft(&mut self, text: &str) {
        self.drafts.retain(|d| d.0 != me());
        if !text.trim().is_empty() {
            self.drafts.push((me().into(), text.into()));
        }
    }

    /// What a window that is gone left unsent is in this one's box from now
    /// on. -> the windows it was in.
    fn adopt(&mut self) -> Vec<String> {
        let (ours, theirs): (Vec<_>, Vec<_>) = std::mem::take(&mut self.drafts).into_iter().partition(|d| d.0 == me() || gone(&d.0));
        self.drafts = theirs;
        self.set_draft(&ours.iter().map(|d| d.1.trim_end()).collect::<Vec<_>>().join("\n\n"));
        ours.into_iter().map(|d| d.0).filter(|w| w != me()).collect()
    }

    /// A job of this window begins in it, or is over.
    pub fn works(&mut self, on: bool) {
        self.at_work = on.then(|| me().into());
    }

    /// Another window is at work in it.
    pub fn elsewhere(&self) -> bool {
        elsewhere(self.at_work.as_deref())
    }

    /// A job was at work in it, and nobody is any more: it never came to write how it ended. True once.
    /// (To be asked where this window has none in it either.)
    pub fn was_cut_off(&mut self) -> bool {
        !self.elsewhere() && self.at_work.take().is_some()
    }

    /// Nothing was asked in it and nothing done (a reminder that came up, a
    /// command about Chuck itself): not worth keeping.
    pub fn empty(&self) -> bool {
        self.name.trim().is_empty() && !self.entries.iter().any(|e| match e {
            Entry::User { text } => !text.starts_with('/'),
            Entry::Card { .. } | Entry::Note { .. } | Entry::Pasted { .. } | Entry::Worked { .. } | Entry::Before { .. } => false,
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

/// A conversation's file as this window last read or wrote it, and how much
/// of the conversation is in it: another window may go on in the same one.
#[derive(Clone, Default)]
pub struct Kept {
    stamp: Option<(std::time::SystemTime, u64, u64)>,
    entries: usize,
    history: usize,
    name: String,
    /// The file has more in it than this window knows of.
    apart: bool,
    /// What is in the file, and was taken out of the conversation since.
    gone: Vec<Entry>,
    /// The windows whose unsent text is in this one's box now.
    adopted: Vec<String>,
}

fn stamp(p: &Path) -> Option<(std::time::SystemTime, u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::metadata(p).ok()?;
    Some((m.modified().ok()?, m.len(), m.ino()))
}

impl Kept {
    fn now(p: &Path, s: &Saved) -> Kept {
        Kept { stamp: stamp(p), entries: s.entries.len(), history: s.history.len(), name: s.name.clone(), apart: false, gone: Vec::new(), adopted: Vec::new() }
    }

    /// The entry that was at `i` is taken out.
    pub fn without(&mut self, i: usize, e: Entry) {
        if i < self.entries {
            self.entries -= 1;
            self.gone.push(e);
        }
    }

    /// Something is in the file that this window didn't write and hasn't read.
    pub fn more_in(&self, p: &Path) -> bool {
        let now = stamp(p);
        now.is_some() && (self.apart || now != self.stamp)
    }
}

/// What a conversation's file holds. One that is damaged (cut off, written
/// by a newer Chuck): all of it that can be read.
fn read(raw: &[u8]) -> (Option<Saved>, bool) {
    let text = String::from_utf8_lossy(raw);
    match serde_json::from_str(&text) {
        Ok(s) => (Some(s), true),
        Err(_) => (salvage(&text), false),
    }
}

/// The whole pieces of a conversation of which not all can be read.
fn salvage(text: &str) -> Option<Saved> {
    fn items<T: serde::de::DeserializeOwned>(text: &str, key: &str) -> Vec<T> {
        let mut out = Vec::new();
        // (inside a string its quotes would be written \")
        let Some(mut rest) = text.find(&format!("\"{key}\":[")).map(|i| &text[i + key.len() + 4..]) else { return out };
        loop {
            let mut one = serde_json::Deserializer::from_str(rest).into_iter::<serde_json::Value>();
            let Some(Ok(v)) = one.next() else { return out };
            rest = rest[one.byte_offset()..].trim_start();
            out.extend(serde_json::from_value(v).ok());
            let Some(more) = rest.strip_prefix(',') else { return out };
            rest = more;
        }
    }
    let one_in = |text: &str, key: &str| {
        let i = text.find(&format!("\"{key}\":\""))? + key.len() + 3;
        serde_json::Deserializer::from_str(&text[i..]).into_iter::<String>().next()?.ok()
    };
    let one = |key: &str| one_in(text, key);
    // Its own name, and not one of something in it: what stands on the outermost level, as far as the file is in one piece.
    let own = {
        let (mut level, mut at, b) = (0usize, 0, text.as_bytes());
        loop {
            match b.get(at) {
                None => break None,
                Some(b'"') if level == 1 && text[at..].starts_with("\"name\":\"") => break one_in(&text[at..], "name"),
                Some(b'"') => {
                    at += 1;
                    while b.get(at).is_some_and(|c| *c != b'"') {
                        at += 1 + usize::from(b[at] == b'\\');
                    }
                }
                Some(b'{' | b'[') => level += 1,
                Some(b'}' | b']') => level = level.saturating_sub(1),
                _ => {}
            }
            at += 1;
        }
    };
    // (where it isn't: before all that was said, or after it, as a terminal and an import write it)
    let head = &text[..text.find("\"history\":[").unwrap_or(0)];
    let tail = &text[text.rfind("],\"id\":\"").or_else(|| text.rfind("],\"name\":\"")).unwrap_or(text.len())..];
    let mut s = Saved { folder: one("folder").unwrap_or_default(), id: one("id").unwrap_or_default(), name: own.or_else(|| one_in(head, "name")).or_else(|| one_in(tail, "name")).unwrap_or_default(), plan_first: head.contains("\"plan_first\":true"), planned: one_in(head, "planned").unwrap_or_default(), history: items(text, "history"), entries: items(text, "entries"), drafts: items(text, "drafts"), at_work: one("at_work"), ..Saved::default() };
    remembered(&mut s);
    (!s.entries.is_empty()).then_some(s)
}

/// What was said comes twice in a file: as it was on the screen, and as the AI is told of it. What the first
/// has lost at its end is put there from the second.
fn remembered(s: &mut Saved) {
    let of = |text: &str| s.history.iter().rposition(|(who, t)| who == "user" && !text.trim().is_empty() && t.trim_start().starts_with(text.trim()));
    let known = s.entries.iter().enumerate().rev().find_map(|(i, e)| match e {
        Entry::User { text } => of(text).map(|h| (i, h)),
        _ => None,
    });
    let from = match known {
        // (its answer is there already, or the beginning of it)
        Some((i, h)) => h + 1 + usize::from(s.entries[i..].iter().any(|e| matches!(e, Entry::Lead { text, .. } if s.history.get(h + 1).is_some_and(|(_, t)| t.contains(text.trim()))))),
        // (nothing but commands is left of the screen's)
        None if s.entries.iter().all(|e| !matches!(e, Entry::User { text } if !text.starts_with('/'))) => 0,
        None => return,
    };
    let more: Vec<Entry> = s.history.iter().skip(from).map(|(who, t)| if who == "user" { Entry::User { text: t.clone() } } else { Entry::Lead { text: t.clone(), model: String::new() } }).collect();
    s.entries.extend(more);
}

/// One that can't be read is set aside, not written over; what can be read of
/// it is there.
fn get(p: &Path) -> Option<Saved> {
    let (s, whole) = read(&std::fs::read(p).ok()?);
    if !whole {
        chuck_store::whole::set_aside(p);
        if let Some(s) = &s {
            // (from here on it is whole again, whatever comes next, and stands where it was in the list)
            let at = std::fs::metadata(p).and_then(|m| m.modified());
            if save_to(p, s) {
                at.into_iter().for_each(|at| dated(p, at));
            }
        }
    }
    s
}

/// The same, to go on in it in this window.
pub fn load(p: &Path) -> Option<(Saved, Kept)> {
    let mut s = get(p)?;
    let kept = Kept { adopted: s.adopt(), ..Kept::now(p, &s) };
    Some((s, kept))
}

/// Written whole and renamed into place, readable only by you. What another
/// window put in it meanwhile stays, and what is new here comes after it.
/// -> it is.
pub fn save(p: &Path, s: &Saved, kept: &mut Kept) -> bool {
    let _alone = chuck_store::whole::hold(&dir().join("chats"));
    // (one that was damaged meanwhile: what this window has is more than what is left of it)
    let theirs = kept.more_in(p).then(|| std::fs::read(p).ok()).flatten().and_then(|raw| match read(&raw) {
        (Some(t), true) => Some(t),
        _ => {
            chuck_store::whole::set_aside(p);
            None
        }
    });
    let apart = theirs.is_some();
    let done = match theirs {
        Some(mut t) => {
            let ours = |n: usize, len: usize| n.min(len)..;
            let more = s.entries.len() > kept.entries;
            for g in &kept.gone {
                if let Some(i) = t.entries.iter().rposition(|e| e == g) {
                    t.entries.remove(i);
                }
            }
            t.entries.extend_from_slice(&s.entries[ours(kept.entries, s.entries.len())]);
            t.history.extend_from_slice(&s.history[ours(kept.history, s.history.len())]);
            if s.name != kept.name {
                t.name = s.name.clone();
            }
            if more {
                t.progress = s.progress.clone();
            }
            t.folder = s.folder.clone();
            t.drafts.retain(|d| !kept.adopted.contains(&d.0));
            t.set_draft(s.draft());
            // (what another window does in it, that one says)
            if !elsewhere(t.at_work.as_deref()) {
                t.at_work = s.at_work.clone().filter(|w| w == me());
            }
            if t.id.is_empty() {
                t.id = s.id.clone();
            }
            save_to(p, &t)
        }
        None => save_to(p, s),
    };
    if done {
        *kept = Kept { apart, ..Kept::now(p, s) };
    }
    done
}

/// What was typed into a new conversation and never sent: it is in no
/// conversation's file, and in the box again the next time.
#[derive(Default)]
pub struct Unsent {
    /// (held for as long as this window lives: the text is nobody's then)
    file: Option<(PathBuf, std::fs::File)>,
    text: String,
}

impl Unsent {
    fn dir() -> PathBuf {
        chuck_store::ledger::data_dir().join("fleet-drafts")
    }

    /// What the last window that is gone left in its box.
    pub fn left() -> Option<String> {
        let mut all: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(Self::dir()).ok()?.flatten()
            .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path()))).collect();
        all.sort();
        let mut text = None;
        for (_, p) in all {
            let Ok(f) = std::fs::File::open(&p) else { continue };
            if chuck_store::wait_lock(&f, std::time::Duration::ZERO) {
                text = std::fs::read(&p).ok().map(|t| String::from_utf8_lossy(&t).into_owned()).filter(|t| !t.trim().is_empty()).or(text);
                let _ = std::fs::remove_file(&p);
            }
        }
        text
    }

    /// This is in the box now ("": nothing that has to be kept).
    pub fn keep(&mut self, text: &str) {
        use std::io::{Seek, Write};
        if text == self.text {
            return;
        }
        if text.trim().is_empty() {
            if let Some((p, _)) = self.file.take() {
                let _ = std::fs::remove_file(p);
            }
            self.text.clear();
            return;
        }
        if self.file.is_none() {
            let p = Self::dir().join(format!("{}-{:x}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_nanos())));
            let made = std::fs::create_dir_all(Self::dir()).and_then(|()| chuck_store::write_private(&p, b"")).and_then(|()| std::fs::File::options().write(true).open(&p));
            self.file = made.ok().filter(|f| chuck_store::wait_lock(f, std::time::Duration::ZERO)).map(|f| (p, f));
        }
        if let Some((_, f)) = &mut self.file {
            if f.rewind().and_then(|()| f.set_len(0)).and_then(|()| f.write_all(text.as_bytes())).is_ok() {
                self.text = text.into();
            }
        }
    }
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
    /// The window a job was at work for in it.
    at_work: Option<String>,
    /// Lower-cased text to search in.
    hay: String,
}

impl Listed {
    pub fn matches(&self, q: &str) -> bool {
        let q = q.trim().to_lowercase();
        q.is_empty() || q.split_whitespace().all(|w| self.hay.contains(w))
    }

    /// Another window is at work in it.
    pub fn elsewhere(&self) -> bool {
        elsewhere(self.at_work.as_deref())
    }

    /// The file of the job that was paused in it, if one was.
    pub fn paused(&self) -> Option<PathBuf> {
        use chuck_runtime::resume;
        (!self.id.is_empty()).then(|| resume::path_in(&resume::default_dir(), &self.at(), &self.id)).filter(|p| p.exists())
    }

    fn at(&self) -> PathBuf {
        if self.folder.is_empty() { chuck_sandbox::jail::home() } else { PathBuf::from(&self.folder) }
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
        Entry::Health { report } => Some(if report.device == chuck_device::THIS { "Health check".into() } else if report.device == chuck_runtime::bench::ITSELF { "How the AI did".into() } else { format!("Health check of {}", report.device) }),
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
    (as_title(&title), hay)
}

/// One line, and no longer than a name can be: a whole log that was pasted is no title. (All of it was laid out, again and
/// again, to show its first three words in the list.)
fn as_title(t: &str) -> String {
    let mut out = String::new();
    for w in t.split_whitespace() {
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(w);
        if out.len() > 4 * NAME {
            break;
        }
    }
    if out.chars().count() > NAME {
        out = out.chars().take(NAME - 1).collect::<String>().trim_end().to_string() + "…";
    }
    out
}

/// How many letters a conversation's name may have.
pub const NAME: usize = 120;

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
            let raw = std::fs::read(path).ok()?;
            let (id, title, folder, hay, at_work) = if kind == Kind::Python {
                let v: serde_json::Value = serde_json::from_slice(&raw).ok()?;
                let s = from_python(&v);
                let (t, hay) = summary(&s);
                let t = v.get("title").and_then(|t| t.as_str()).map(as_title)
                    .filter(|t| !t.is_empty()).unwrap_or(t);
                (String::new(), t, s.folder, hay, None)
            } else {
                let s = read(&raw).0?;
                if s.empty() {
                    return None;
                }
                let (t, hay) = summary(&s);
                (s.id, t, s.folder, hay, s.at_work)
            };
            let hay = format!("{} {} {hay}", title.to_lowercase(), folder.to_lowercase());
            Some(Listed { path: path.to_path_buf(), id, title, folder, modified, kind, at_work, hay })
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
    // (which files it knew: nobody asks again)
    let _ = std::fs::remove_file(chuck_runtime::resume::known_in(&chuck_runtime::resume::default_dir(), &l.at(), &l.id));
    Ok(Deleted { path: l.path.clone(), modified: l.modified, text, job })
}

/// `a`, and after it what is in `b` and not in `a` (as often as it is).
fn both(mut a: Saved, b: &Saved) -> Saved {
    fn add<T: Clone + PartialEq>(a: &mut Vec<T>, b: &[T]) {
        let mut there: Vec<&T> = a.iter().collect();
        let more: Vec<T> = b.iter().filter(|x| match there.iter().position(|t| t == x) {
            Some(i) => { there.remove(i); false }
            None => true,
        }).cloned().collect();
        a.extend(more);
    }
    // (said to a job that was over before it heard it, and said again since: once is enough)
    let again: Vec<&str> = b.entries.iter().filter(|e| !a.entries.contains(e)).filter_map(|e| match e {
        Entry::User { text } => Some(text.as_str()),
        _ => None,
    }).collect();
    a.entries.retain(|e| !matches!(e, Entry::Steer { text } if again.iter().any(|t| t.contains(text.trim())) && !b.entries.contains(e)));
    add(&mut a.entries, &b.entries);
    add(&mut a.history, &b.history);
    add(&mut a.drafts, &b.drafts);
    a
}

impl Deleted {
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Put it back where it was.
    pub fn back(&self) -> std::io::Result<()> {
        let _alone = chuck_store::whole::hold(&dir().join("chats"));
        // (another window that had it open may have gone on in it, and written what it had: all of both)
        match (read(&self.text).0, std::fs::read(&self.path).ok().and_then(|raw| read(&raw).0)) {
            (Some(mine), Some(theirs)) => {
                save_to(&self.path, &both(mine, &theirs));
            }
            _ => {
                chuck_store::write_whole(&self.path, &self.text)?;
                dated(&self.path, self.modified);
            }
        }
        if let Some((p, text)) = &self.job {
            chuck_store::write_whole(p, text)?;
        }
        Ok(())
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
    let _alone = chuck_store::whole::hold(&dir().join("chats"));
    let Some(mut s) = get(&l.path) else { return false };
    s.name = name_of(name);
    let done = save_to(&l.path, &s);
    dated(&l.path, l.modified);
    done
}

/// A name as it is kept: on one line, and no longer than anyone reads.
pub fn name_of(typed: &str) -> String {
    typed.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(NAME).collect()
}

/// The next name after `name` that isn't taken: "Shop (2)".
pub fn another(name: &str, taken: &[String]) -> String {
    let bare = name.strip_suffix(')').and_then(|n| n.rsplit_once(" (")).filter(|(_, n)| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())).map_or(name, |(b, _)| b);
    let bare: String = bare.chars().take(NAME - 6).collect();
    (2..).map(|n| format!("{} ({n})", bare.trim_end())).find(|n| !taken.contains(n)).expect("numbers don't end")
}

/// A kept conversation as Markdown.
pub fn markdown_of(l: &Listed) -> Option<String> {
    let raw = std::fs::read(&l.path).ok()?;
    let s = if l.kind == Kind::Python { from_python(&serde_json::from_slice(&raw).ok()?) } else { read(&raw).0? };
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
    fn a_damaged_one_keeps_its_name_wherever_it_stands() {
        for whole in [r#"{"folder":"/x","id":"18f4","name":"The boat","history":[["user","it leaks"]],"entries":[{"k":"user","text":"it leaks"}],"no":1x}"#,
                      r#"{"entries":[{"k":"user","text":"my \"name\":\"Bob\""},{"k":"of tomorrow","name":"no"}],"folder":"/x","history":[["user","it leaks"]],"id":"18f4","name":"The boat"}"#,
                      // (broken in the middle of what was said, the name behind it)
                      r#"{"entries":[{"k":"user","text":"it leaks"},{"k":"lead","te],"folder":"/x","history":[["user","it leaks"]],"id":"18f4","name":"The boat"}"#,
                      r#"{"entries":[{"k":"user","text":"it leaks"},{"k":"of tomorrow"}],"folder":"/x","history":[["user","it leaks"]],"name":"The boat"}"#] {
            let (s, good) = read(whole.as_bytes());
            let s = s.unwrap();
            assert_eq!((s.name.as_str(), s.folder.as_str(), good, s.entries.is_empty()), ("The boat", "/x", false, false), "{whole}");
        }
    }

    #[test]
    fn a_title_is_a_line_and_not_a_page() {
        for (said, title) in [("fix  the\nprinter ", "fix the printer".to_string()), ("ž".repeat(120).as_str(), "ž".repeat(120)),
                              ("ž".repeat(60_000).as_str(), "ž".repeat(119) + "…"), ("a log ".repeat(20_000).as_str(), "a log ".repeat(20).trim_end().to_string() + "…")] {
            assert_eq!(as_title(said), title);
        }
    }

    #[test]
    fn a_copy_up_to_somewhere() {
        let user = |t: &str| Entry::User { text: t.into() };
        let lead = |t: &str| Entry::Lead { text: t.into(), model: String::new() };
        let of = |all: &[(&str, &str)]| all.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect::<Vec<_>>();
        // (the same words twice, a command that is told in others, and what was said while it worked)
        let s = Saved { folder: "/a".into(), id: "one".into(), name: "Shop".into(),
                        entries: vec![user("go"), lead("1"), user("/fix"), lead("2"), user("go"), lead("3a"), Entry::Steer { text: "red".into() }, lead("3b"), user("bye"), lead("4")],
                        history: of(&[("user", "go"), ("lead", "1"), ("user", "Check its health, then fix it."), ("lead", "2"), ("user", "go\n\n(while you worked I said:) red"), ("lead", "3"), ("user", "bye"), ("lead", "4")]),
                        drafts: vec![("w".into(), "half".into())], at_work: Some("w".into()), ..Saved::default() };
        for (at, turns) in [(1, 2), (5, 6), (7, 6), (9, 8), (99, 8)] {
            let c = s.until(at);
            assert_eq!((c.entries.len(), &c.history[..]), ((at + 1).min(10), &s.history[..turns]), "up to {at}");
            assert!(c.id != s.id && c.drafts.is_empty() && c.at_work.is_none() && c.folder == s.folder);
        }
        // (at a command: nothing of what came after)
        assert_eq!(s.until(3).history, s.history[..4]);
        // one that is being done now is somebody else's
        let mut now = s.clone();
        now.entries.pop();
        now.history.pop();
        assert!(now.until(99).history.last().is_some_and(|h| h.0 == "lead" && h.1.contains("another conversation")));
        assert!(Saved::default().until(0).empty());
        let taken = ["Shop (2)".to_string(), "Shop (3)".into()];
        assert_eq!((another("Shop", &taken), another("Shop (2)", &taken), another("Shop", &[]), another("f(x)", &[])), ("Shop (4)".into(), "Shop (4)".into(), "Shop (2)".into(), "f(x) (2)".into()));
        assert!(another(&"x".repeat(500), &[]).ends_with(" (2)"));
    }

    #[test]
    fn a_conversation_comes_back_as_it_was() {
        let home = std::env::temp_dir().join(format!("chuck-chat-{}", std::process::id()));
        std::fs::create_dir_all(&home).unwrap();
        std::env::set_var("HOME", &home);
        let folder = home.join("proj");
        let s = Saved { folder: folder.display().to_string(), id: "one".into(), name: String::new(), plan_first: true, planned: "hi".into(), history: vec![("user".into(), "hi".into())],
                        entries: vec![Entry::User { text: "hi".into() },
                                      Entry::Lead { text: "**hello**".into(), model: "m".into() },
                                      Entry::Health { report: chuck_device::health::Report { device: "phone".into(), ..Default::default() } },
                                      Entry::Handoff { request: "install rg".into() },
                                      Entry::Act { markup: "<b>x</b>".into() },
                                      Entry::Did { tool: "bash".into(), arg: "ls".into(), ok: true, summary: "exit 0".into(), out: "a".into() },
                                      Entry::Note { kind: "warn".into(), text: "slow".into() },
                                      Entry::Card { kind: "DONE".into(), class: "done-card".into(), text: "ok".into(), opens: vec![] }],
                        progress: Progress { finished: true, ..Default::default() }, drafts: vec![(me().into(), "and a wor".into())], at_work: None };
        // each in a file of its own
        let (one, two) = (file_for(&folder, &s), file_for(&folder, &Saved { id: "two".into(), ..s.clone() }));
        assert!(one != two && save_to(&one, &s) && !two.exists());
        let had = |p: &Path| load(p).map(|(s, _)| s);
        assert_eq!(had(&one), Some(s.clone()));
        let md = markdown(&s);
        assert!(md.contains("**You:** hi") && md.contains("**Chuck** · m\n\n**hello**") && md.contains("    x")
                && md.contains("> **DONE**") && md.contains("> **TO DO ON YOUR MACHINE**"), "{md}");
        assert_eq!(had(&two), None);
        // one an older Chuck wrote still opens, in the file it is in, and one it kept without a folder opens at home
        let old = r#"{"folder":"","history":[],"entries":[{"k":"user","text":"q"},{"k":"lead","text":"t","model":"m","chat":true}]}"#;
        std::fs::write(dir().join("0123456789abcdef.json"), old).unwrap();
        let l = list(10).into_iter().find(|l| l.title == "q").unwrap();
        assert_eq!((l.kind, reopen(&l).unwrap()), (Kind::Own, (home.clone(), l.path.clone())));
        assert_eq!(had(&l.path).unwrap().entries[1], Entry::Lead { text: "t".into(), model: "m".into() });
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
        let known = chuck_runtime::resume::known_in(&chuck_runtime::resume::default_dir(), &folder, "one");
        chuck_store::write_whole(&known, b"{}").unwrap();
        let l = known_by("one").unwrap();
        let job = chuck_runtime::resume::path_in(&chuck_runtime::resume::default_dir(), &folder, "one");
        chuck_store::write_whole(&job, b"{}").unwrap();
        let d = delete(&l).unwrap();
        assert!(!known.exists(), "which files it knew goes with it");
        assert!(!one.exists() && !job.exists() && known_by("one").is_none() && d.back().is_ok() && job.exists() && one.exists());
        let l = list(10).into_iter().find(|l| l.title == "q").unwrap();
        let d = delete(&l).unwrap();
        assert!(!l.path.exists() && !list(10).iter().any(|l| l.title == "q"));
        d.back().unwrap();
        assert_eq!(list(10).into_iter().find(|n| n.title == "q").unwrap().modified, l.modified);
        assert_eq!((file_name("a/b: what?").as_str(), file_name("...").as_str()), ("a b what.md", "conversation.md"));
        // two windows go on in the same one, one after the other and again: all of it is kept, once
        let said = |n: &str| Entry::User { text: n.into() };
        let ((mut a, mut ka), (mut b, mut kb)) = (load(&one).unwrap(), load(&one).unwrap());
        let was = a.entries.len();
        for (n, who) in ["a1", "b1", "b2", "a2", "a3", "b3"].iter().enumerate() {
            let (s, k) = if who.starts_with('a') { (&mut a, &mut ka) } else { (&mut b, &mut kb) };
            assert_eq!(k.more_in(&one), n > 0 && *who != "x", "{who}");
            s.entries.push(said(who));
            s.history.push(("user".into(), who.to_string()));
            assert!(save(&one, s, k));
        }
        let all = had(&one).unwrap();
        assert_eq!(all.entries[was..], ["a1", "b1", "b2", "a2", "a3", "b3"].map(said));
        assert_eq!(all.history.iter().skip(1).map(|h| h.1.as_str()).collect::<Vec<_>>(), ["a1", "b1", "b2", "a2", "a3", "b3"]);
        // each window has a box of its own: neither's text takes the place of the other's, and what one that is gone left is taken over once
        // (a Mac says nothing about its first program: who started this one will do as well)
        let init = window_of(if cfg!(target_os = "macos") { std::os::unix::process::parent_id() } else { 1 }).unwrap();
        let mut t = had(&one).unwrap();
        t.drafts = vec![(init.clone(), "theirs".into()), ("4194999-7".into(), "left behind".into())];
        assert!(save_to(&one, &t));
        a.set_draft("mine");
        assert!(save(&one, &a, &mut ka));
        assert_eq!(get(&one).unwrap().drafts, [(init.clone(), "theirs".into()), ("4194999-7".into(), "left behind".into()), (me().to_string(), "mine".into())]);
        (a, ka) = load(&one).unwrap();
        assert_eq!((a.draft(), a.drafts.len()), ("left behind\n\nmine", 2));
        assert!(rename(&known_by("one").unwrap(), "") && get(&one).unwrap().drafts.len() == 3 && ka.more_in(&one) && save(&one, &a, &mut ka));
        assert_eq!(get(&one).unwrap().drafts, [(init, "theirs".into()), (me().to_string(), "left behind\n\nmine".into())]);
        a.set_draft(" ");
        assert!(save(&one, &a, &mut ka) && get(&one).unwrap().drafts.len() == 1);
        // touched by something else, or named elsewhere: nothing doubles, and the name stays
        let (mut c, mut kc) = load(&one).unwrap();
        assert!(!kc.more_in(&one) && rename(&known_by("one").unwrap(), "Mine") && kc.more_in(&one));
        c.entries.push(said("c1"));
        assert!(save(&one, &c, &mut kc) && had(&one).unwrap().name == "Mine" && had(&one).unwrap().entries.len() == was + 7);
        // and one that is taken out again (it was said too late, and is said anew) is there once
        assert!(kc.more_in(&one) || rename(&known_by("one").unwrap(), "Mine too"));
        let out = c.entries.pop().unwrap();
        kc.without(c.entries.len(), out);
        c.entries.push(said("c1"));
        c.entries.push(said("c2"));
        assert!(save(&one, &c, &mut kc));
        assert_eq!(had(&one).unwrap().entries[was + 5..], ["b3", "c1", "c2"].map(said));
        assert!(rename(&known_by("one").unwrap(), "Mine"));
        c.entries.pop();
        save_to(&one, &Saved { name: "Mine".into(), entries: had(&one).unwrap().entries[..was + 7].to_vec(), ..had(&one).unwrap() });
        // cut off in the middle, or with something in it nobody knows: what can be read is there, and the rest set aside
        let whole = std::fs::read_to_string(&one).unwrap();
        let cut = whole.find("\"b2\"}").unwrap();
        std::fs::write(&one, &whole[..cut]).unwrap();
        let some = had(&one).unwrap();
        assert_eq!((some.id.as_str(), some.name.as_str(), some.plan_first, &some.entries[was..]), ("one", "Mine", true, &["a1", "b1", "b2", "a2", "a3", "b3"].map(said)[..]));
        assert!(std::fs::read_dir(dir()).unwrap().flatten().any(|e| e.file_name().to_string_lossy().contains(".bad-")));
        assert!(list(10).iter().any(|l| l.path == one));
        std::fs::write(&one, whole.replace(r#"{"k":"user","text":"b1"}"#, r#"{"k":"hologram","of":[1,2,{"x":"\\"}]}"#)).unwrap();
        assert_eq!(had(&one).unwrap().entries.len(), was + 6);
        // deleted here, gone on with in another window, and brought back here: what was said there stays
        std::fs::write(&one, &whole).unwrap();
        let (mut o, mut ko) = load(&one).unwrap();
        let d = delete(&known_by("one").unwrap()).unwrap();
        o.entries.push(said("o1"));
        assert!(save(&one, &o, &mut ko) && d.back().is_ok() && had(&one).unwrap().entries == o.entries);
        // (and what only this one had read)
        let d = delete(&known_by("one").unwrap()).unwrap();
        save_to(&one, &Saved { entries: vec![said("a1"), said("o9"), said("a1")], ..o.clone() });
        assert!(d.back().is_ok());
        assert_eq!(had(&one).unwrap().entries[was..], [said("a1"), said("b1"), said("b2"), said("a2"), said("a3"), said("b3"), said("c1"), said("o1"), said("o9"), said("a1")][..]);
        std::fs::write(&one, &whole).unwrap();
        (o, ko) = load(&one).unwrap();
        // damaged under an open window: it has all of it, and writes all of it
        std::fs::write(&one, &whole[..cut]).unwrap();
        o.entries.push(said("o2"));
        assert!(save(&one, &o, &mut ko) && had(&one).unwrap().entries == o.entries);
        // what the screen's part of it has lost, the AI's still has
        let lead = |t: &str| Entry::Lead { text: t.into(), model: String::new() };
        let turns = |n: usize| (0..n).flat_map(|i| [("user".to_string(), format!("q{i}\n\n(while you worked I said:) x")), ("lead".to_string(), format!("r{i}"))]).collect::<Vec<_>>();
        let full = Saved { history: turns(3), entries: vec![said("/undo"), said("q0"), lead("r0"), said("q1"), lead("r1"), said("q2"), lead("r2")], id: "one".into(), ..Saved::default() };
        let text = serde_json::to_string(&full).unwrap();
        for (cut, has) in [("\"r1\",\"model", vec!["/undo", "q0", "r0", "q1", "r1", "q2\n\n(while you worked I said:) x", "r2"]), ("\"/undo\"}", vec!["q0\n\n(while you worked I said:) x", "r0", "q1\n\n(while you worked I said:) x", "r1", "q2\n\n(while you worked I said:) x", "r2"]),
                           ("\"r1\"]", vec!["q0\n\n(while you worked I said:) x", "r0", "q1\n\n(while you worked I said:) x"])] {
            std::fs::write(&one, &text[..text.find(cut).unwrap()]).unwrap();
            let s = had(&one).unwrap();
            assert_eq!(s.entries.iter().map(|e| match e { Entry::User { text } | Entry::Lead { text, .. } => text.as_str(), _ => "" }).collect::<Vec<_>>(), has, "cut before {cut}");
        }
        // told to a job too late and said again in another window, while this one had deleted it: it comes back with it once
        std::fs::write(&one, &whole).unwrap();
        let steer = |t: &str| Entry::Steer { text: t.into() };
        (o, ko) = load(&one).unwrap();
        o.entries.extend([steer("wait"), steer("the blue one")]);
        assert!(save(&one, &o, &mut ko));
        let d = delete(&known_by("one").unwrap()).unwrap();
        for _ in 0..2 {
            let e = o.entries.pop().unwrap();
            ko.without(o.entries.len(), e);
        }
        o.entries.push(said("wait\n\nthe blue one"));
        assert!(save(&one, &o, &mut ko) && d.back().is_ok());
        assert_eq!(had(&one).unwrap().entries, o.entries);
        for junk in ["", "{", "[]", "null", "\"entries\":[", r#"{"entries":[{"k":"user"#, r#"{"entries":[{"k":"user","text":"x"},"#, "\0\0\0"] {
            std::fs::write(&one, junk).unwrap();
            assert_eq!(had(&one).map_or(0, |s| s.entries.len()), usize::from(junk.ends_with("},")), "{junk:?}");
        }
        let _ = std::fs::remove_dir_all(&home);
    }
}
