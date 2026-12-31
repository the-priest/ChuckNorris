//! Chuck as you made it, in one file: to take to another computer, or to have when this one breaks. Settings, what it
//! remembers, conversations and the pictures in them, how-tos, rules, devices, tool servers and what is scheduled.
//!
//! What such a file may do where it is taken in is little, whoever made it: nothing that is there already is replaced,
//! nothing gets more access than it was given there, and what could do something by itself comes switched off.

pub mod lock;

use crate::skills::get;
use chuck_mcp as config;
use chuck_office::zip::{self, Entry};
use chuck_sandbox::Access;
use chuck_store::memory::Memory;
use chuck_store::Settings;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

/// The most that goes into one file, and of one picture.
const MOST: u64 = if cfg!(test) { 3 << 20 } else { 300 << 20 };
const PICTURE: u64 = 20 << 20;

/// How things are done, look and sound: these come along.
const LIKES: &[&str] = &["accent", "look", "text_size", "side_panel", "chats_sidebar", "fleet_panel_open", "keep_going", "effort", "think_when_stuck", "reasoning_budget", "find_cause", "conservative",
    "check_facts", "fleet_auto_continue", "fleet_job_usd", "budget_day_usd", "budget_month_usd", "command_timeout", "research_sources", "stealth_fetch", "browser", "skills_auto", "skills_off",
    "tts", "voice_engine", "kokoro_voice", "voice_speed", "voice_pitch", "voice_autosend", "voice_language", "voice_max_chars", "mic_wait", "mic_max", "check_updates", "debug", "fast_v2", "smart_v3"];
/// Which AI answers, and what it is asked with.
const MIND: &[&str] = &["provider", "providers", "siliconflow_api_key", "siliconflow_base_url", "fleet_deepseek_model", "fleet_glm_model", "image_model", "native_tools", "local_context", "second_service",
    "second_model", "second_goes_on", "second_advises"];
/// This computer's own, or a yes that was given here: they stay.
#[cfg(test)]
const STAYS: &[&str] = &["access", "checkpoints", "folder_access", crate::mail::SETTING, "fleet_last_folder", "lsp_servers", "mic_command", "proxy", "searx_url", "daemons_paused", "daemon_minutes", "daemon_steps", "fetch_timeout",
    "stall_seconds", "max_think_seconds"];

/// Where Chuck keeps things.
#[derive(Clone, Debug)]
pub struct Places {
    pub home: PathBuf,
    pub config: PathBuf,
    pub data: PathBuf,
    /// Where pasted pictures are.
    pub pasted: PathBuf,
}

impl Places {
    pub fn here() -> Places {
        Places { home: chuck_sandbox::jail::home(), config: chuck_store::settings::config_dir(), data: chuck_store::ledger::data_dir(), pasted: crate::default_store().with_file_name("pasted") }
    }
    fn talks(&self) -> PathBuf {
        self.data.join("fleet-chats")
    }
    /// Those of the Python app.
    fn old_talks(&self) -> PathBuf {
        self.data.join("chats")
    }
    fn settings(&self) -> Settings {
        Settings::load_from(&self.config.join("settings.json"), Path::new("/nonexistent"))
    }
}

/// What a file holds, for whoever has to say yes to it; or what of it came in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Inside {
    /// The computer it was made on, by which Chuck, and when.
    pub from: String,
    pub version: String,
    pub at: i64,
    pub talks: usize,
    pub facts: usize,
    pub skills: Vec<String>,
    /// Your rules (CHUCK.md).
    pub rules: bool,
    pub devices: Vec<String>,
    /// Tool servers: their names, and what each starts or where it is.
    pub servers: Vec<(String, String)>,
    pub jobs: Vec<String>,
    pub reminders: Vec<String>,
    /// Settings, and the AI it is connected to.
    pub settings: usize,
    pub mind: Option<String>,
    /// There are keys in it.
    pub keys: bool,
    /// What isn't as one might think.
    pub notes: Vec<String>,
}

fn many(n: usize, one: &str, more: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { more })
}

impl Inside {
    /// Line by line, for a person.
    pub fn lines(&self) -> Vec<String> {
        let mut o = Vec::new();
        let first: Vec<String> = [(self.talks, "conversation", "conversations"), (self.facts, "thing it remembers", "things it remembers"), (self.skills.len(), "how-to of yours", "how-tos of yours")]
            .into_iter().filter(|x| x.0 > 0).map(|(n, a, b)| many(n, a, b)).collect();
        if !first.is_empty() {
            o.push(first.join(", "));
        }
        let some = |l: &[String]| if l.len() > 6 { format!("{} and {} more", l[..6].join(", "), l.len() - 6) } else { l.join(", ") };
        if self.rules {
            o.push("your rules for it (CHUCK.md)".into());
        }
        if self.settings > 0 {
            o.push("how it looks, sounds and works".into());
        }
        if let Some(m) = &self.mind {
            o.push(format!("the AI it is connected to: {m}"));
        }
        for (l, one, more) in [(&self.devices, "device", "devices"), (&self.reminders, "reminder", "reminders"), (&self.jobs, "scheduled job", "scheduled jobs")] {
            if !l.is_empty() {
                o.push(format!("{}: {}", many(l.len(), one, more), some(l)));
            }
        }
        if !self.servers.is_empty() {
            let l: Vec<String> = self.servers.iter().map(|(n, w)| format!("{n} ({w})")).collect();
            o.push(format!("{}: {}", many(l.len(), "tool server", "tool servers"), some(&l)));
        }
        o
    }

    pub fn is_empty(&self) -> bool {
        self.lines().is_empty()
    }

    /// "Packed on laptop, Thu 24 Dec 2026, by Chuck 19.22.0"
    pub fn origin(&self) -> String {
        let when = if self.at > 0 { format!(", {} {}", chuck_store::ledger::day(self.at), chuck_store::ledger::stamp_at(self.at, "%Y")) } else { String::new() };
        format!("Packed on {}{when}, by Chuck {}", if self.from.is_empty() { "a computer" } else { &self.from }, self.version)
    }
}

/// Does a setting of this name hold something to be let in with?
fn secret_name(k: &str) -> bool {
    let k = k.to_lowercase();
    ["key", "token", "secret", "password", "passwd", "authorization", "cookie", "auth"].iter().any(|w| k.contains(w))
}

/// The service these settings name.
fn connected(s: &Settings) -> Option<&'static chuck_model::Provider> {
    if !s.map.keys().any(|k| MIND[..5].contains(&k.as_str())) {
        return None;
    }
    s.str("provider").and_then(chuck_model::provider).or_else(|| chuck_model::PROVIDERS.iter().find(|p| crate::account::get(s, p.id, "key").is_some()))
}

/// Without what lets somebody in. -> was there any
fn keyless(v: &mut Value) -> bool {
    match v {
        Value::Object(m) => {
            let was = m.len();
            m.retain(|k, v| !(secret_name(k) && v.as_str().is_some_and(|s| !s.is_empty())));
            let some = m.len() < was;
            m.values_mut().fold(some, |s, v| keyless(v) | s)
        }
        Value::Array(a) => a.iter_mut().fold(false, |s, v| keyless(v) | s),
        _ => false,
    }
}

/// A tool server without its keys: what it is started with may hold them under any name. -> was there any
fn server_without(s: &mut Value) -> bool {
    let mut some = keyless(s);
    for k in ["env", "environment", "headers", "http_headers"] {
        let Some(m) = s.get_mut(k).and_then(Value::as_object_mut) else { continue };
        // (`${NAME}` only says where it is)
        for v in m.values_mut().filter(|v| v.as_str().is_some_and(|t| !t.is_empty() && !t.contains("${"))) {
            *v = json!("");
            some = true;
        }
    }
    if let Some(u) = s.get("url").and_then(Value::as_str).and_then(|u| u.split_once('?')).map(|(u, _)| u.to_string()) {
        s["url"] = json!(u);
        some = true;
    }
    for k in ["args", "command"] {
        let Some(a) = s.get_mut(k).and_then(Value::as_array_mut) else { continue };
        let mut next = false;
        for w in a.iter_mut() {
            let Some(t) = w.as_str().map(String::from) else { continue };
            let named = t.split_once('=').filter(|(k, v)| secret_name(k) && !v.is_empty());
            if std::mem::take(&mut next) && !t.starts_with('-') || t.starts_with("Bearer ") || chuck_store::redact(&t) != t {
                *w = json!("");
                some = true;
            } else if let Some((k, _)) = named {
                *w = json!(format!("{k}="));
                some = true;
            } else {
                next = t.starts_with('-') && secret_name(&t);
            }
        }
    }
    some
}

fn read_json(p: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(p).ok()?).ok()
}

/// A file of its own, not a link that leads elsewhere.
fn own_file(p: &Path) -> Option<std::fs::Metadata> {
    p.symlink_metadata().ok().filter(|m| m.is_file())
}

fn secs(m: &std::fs::Metadata) -> i64 {
    m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs() as i64)
}

fn machine() -> String {
    #[cfg(windows)]
    return std::env::var("COMPUTERNAME").ok().filter(|h| !h.is_empty()).unwrap_or_else(|| "a computer".into());
    #[cfg(unix)]
    std::fs::read_to_string("/proc/sys/kernel/hostname").map(|h| h.trim().to_string()).ok().filter(|h| !h.is_empty()).unwrap_or_else(|| "a computer".into())
}

/// All of it, as one file's contents. With a password the keys go along, and nobody reads it without that.
pub fn pack(p: &Places, password: Option<&str>) -> Result<(Vec<u8>, Inside), String> {
    let keys = password.is_some();
    let mut all: Vec<Entry> = Vec::new();
    let mut held = Inside { from: machine(), version: env!("CARGO_PKG_VERSION").into(), at: chuck_sandbox::now_secs() as i64, ..Inside::default() };
    let mut put = |name: &str, v: &Value| all.push(Entry { name: name.into(), data: serde_json::to_vec_pretty(v).unwrap_or_default() });

    let s = p.settings();
    let mut kept: Map<String, Value> = s.map.iter().filter(|(k, _)| LIKES.contains(&k.as_str()) || MIND.contains(&k.as_str()) || k.as_str() == "access").map(|(k, v)| (k.clone(), v.clone())).collect();
    held.settings = kept.keys().filter(|k| LIKES.contains(&k.as_str())).count();
    held.mind = connected(&s).map(|p| if p.needs_key() { format!("{}, {} its key", p.name, if keys { "with" } else { "without" }) } else { p.name.to_string() });
    if !keys {
        let mut v = Value::Object(std::mem::take(&mut kept));
        keyless(&mut v);
        kept = v.as_object_mut().map(std::mem::take).unwrap_or_default();
    }
    put("settings.json", &Value::Object(kept));

    if let Some(mut v) = read_json(&p.config.join("mcp.json")) {
        let there = config::all(&p.config.join("mcp.json")).unwrap_or_default();
        let mut without = Vec::new();
        if !keys {
            for (n, s) in config::each_mut(&mut v) {
                if server_without(s) {
                    without.push(n);
                }
            }
        }
        if !without.is_empty() {
            held.notes.push(format!("The keys of these tool servers stay here: {}.", without.join(", ")));
        }
        held.servers = there.into_iter().map(|(n, (s, _))| (n, s.what())).collect();
        if !held.servers.is_empty() {
            put("tools.json", &v);
        }
    }
    let devices: Vec<Value> = read_json(&p.config.join("devices.json")).and_then(|v| v.as_array().cloned()).unwrap_or_default();
    held.devices = devices.iter().filter_map(|d| d["name"].as_str().map(String::from)).collect();
    if !devices.is_empty() {
        put("devices.json", &Value::Array(devices));
    }
    let later = chuck_daemon::Registry::load(&p.config.join("daemons.json")).items;
    for d in &later {
        if d.kind() == "remind" { held.reminders.push(d.name().into()) } else { held.jobs.push(d.name().into()) }
    }
    if !later.is_empty() {
        put("schedule.json", &Value::Array(later.into_iter().map(|d| Value::Object(d.0)).collect()));
    }

    let facts = Memory::at(&p.data.join("memory").join("facts.jsonl")).all();
    held.facts = facts.len();
    if !facts.is_empty() {
        let t: Vec<String> = facts.into_iter().map(|f| Value::Object(f.0).to_string()).collect();
        all.push(Entry { name: "memory.jsonl".into(), data: t.join("\n").into_bytes() });
    }
    if let Ok(b) = std::fs::read(p.config.join("CHUCK.md")) {
        held.rules = !b.trim_ascii().is_empty();
        if held.rules {
            all.push(Entry { name: "CHUCK.md".into(), data: b });
        }
    }
    for f in get::look(&get::Source::Folder(p.config.join("skills"))).unwrap_or_default() {
        held.skills.push(f.name.clone());
        all.extend(f.files.into_iter().map(|(at, data)| Entry { name: format!("skills/{}/{at}", f.name), data }));
    }

    // the newest conversations first, as many as there is room for
    let mut room = MOST.saturating_sub(all.iter().map(|e| e.data.len() as u64).sum());
    let mut times = Map::new();
    let mut talks: Vec<(i64, PathBuf, &str)> = Vec::new();
    for (d, under) in [(p.talks(), "conversations"), (p.old_talks(), "older")] {
        talks.extend(std::fs::read_dir(d).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json")).filter_map(|e| Some((secs(&own_file(&e.path())?), e.path(), under))));
    }
    talks.sort_by(|a, b| b.cmp(a));
    let (mut left, mut unread) = (0, 0);
    for (at, f, under) in talks {
        let name = format!("{under}/{}", f.file_name().unwrap_or_default().to_string_lossy());
        let Some(data) = std::fs::read(&f).ok() else { unread += 1; continue };
        let Ok(v) = serde_json::from_slice::<Value>(&data) else { unread += 1; continue };
        if data.len() as u64 > room {
            left += 1;
            continue;
        }
        room -= data.len() as u64;
        let mut shown = Vec::new();
        pasted_in(&v, &p.pasted, &mut shown);
        for f in shown {
            let name = format!("pictures/{}", f.file_name().unwrap_or_default().to_string_lossy());
            let Some(size) = own_file(&f).map(|m| m.len()).filter(|n| *n <= room.min(PICTURE)) else { continue };
            if all.iter().any(|e| e.name == name) {
                continue;
            }
            if let Ok(data) = std::fs::read(&f) {
                room -= size;
                all.push(Entry { name, data });
            }
        }
        times.insert(name.clone(), at.into());
        held.talks += 1;
        all.push(Entry { name, data });
    }
    if left > 0 {
        held.notes.push(format!("{} didn't fit in any more: the oldest, or very long ones.", many(left, "conversation", "conversations")));
    }
    if unread > 0 {
        held.notes.push(format!("{} couldn't be read.", many(unread, "conversation", "conversations")));
    }
    held.keys = keys;
    let about = json!({"chuck": held.version, "on": held.from, "at": held.at, "home": p.home, "pasted": p.pasted, "keys": keys, "times": times});
    all.insert(0, Entry { name: "chuck.json".into(), data: serde_json::to_vec_pretty(&about).unwrap_or_default() });
    if all.len() > 65_000 {
        return Err("there are more than 65,000 files in it: too many for one".into());
    }
    let b = zip::pack(&all);
    Ok((match password { Some(w) => lock::lock(b, w)?, None => b }, held))
}

/// The pasted pictures a conversation shows.
fn pasted_in(v: &Value, dir: &Path, out: &mut Vec<PathBuf>) {
    match v {
        Value::Object(m) => {
            for p in m.get("paths").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_str) {
                if Path::new(p).parent() == Some(dir) {
                    out.push(p.into());
                }
            }
            m.values().for_each(|v| pasted_in(v, dir, out));
        }
        Value::Array(a) => a.iter().for_each(|v| pasted_in(v, dir, out)),
        _ => {}
    }
}

/// Why a file can't be opened.
#[derive(Clone, Debug, PartialEq)]
pub enum No {
    /// It has a password, and that isn't known yet; or it was another one.
    Locked,
    Wrong,
    Not(String),
}

impl std::fmt::Display for No {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            No::Locked => "it is closed with a password",
            No::Wrong => "that isn't its password (or the file is damaged)",
            No::Not(w) => w,
        })
    }
}

/// A file that was opened: nothing of it has come in yet.
pub struct Opened {
    files: BTreeMap<String, Vec<u8>>,
    about: Value,
    pub inside: Inside,
}

pub fn open(b: &[u8], password: Option<&str>) -> Result<Opened, No> {
    let plain;
    let b = match (lock::is_locked(b), password) {
        (true, None) => return Err(No::Locked),
        (true, Some(w)) => {
            plain = lock::unlock(b, w).ok_or(No::Wrong)?;
            &plain[..]
        }
        (false, _) => b,
    };
    let not = || No::Not("this isn't a file that Chuck packed (`chuck export` makes one)".into());
    let files: BTreeMap<String, Vec<u8>> = zip::unpack(b).map_err(|e| if b.starts_with(b"PK") { No::Not(e) } else { not() })?.into_iter().map(|e| (e.name, e.data)).collect();
    let json = |n: &str| files.get(n).and_then(|b| serde_json::from_slice::<Value>(b).ok());
    let about = json("chuck.json").filter(|v| v["chuck"].is_string() && v["home"].is_string()).ok_or_else(not)?;
    // (what is shown comes from a file: one line of it, and nothing that moves the cursor)
    let line = |t: &str| t.chars().filter(|c| !c.is_control()).take(120).collect::<String>();
    let names = |v: &Option<Value>, which: &dyn Fn(&Value) -> bool| -> Vec<String> { v.iter().filter_map(Value::as_array).flatten().filter(|d| which(d)).filter_map(|d| d["name"].as_str().map(line)).collect() };
    let (mut settings, later, devices) = (json("settings.json").unwrap_or(json!({})), json("schedule.json"), json("devices.json"));
    let s = Settings::of(settings.as_object().cloned().unwrap_or_default());
    let service = connected(&s);
    // (one that isn't at its usual address is told with it)
    let at = service.and_then(|p| crate::account::get(&s, p.id, "base"));
    let inside = Inside {
        from: about["on"].as_str().map(line).unwrap_or_default(),
        version: about["chuck"].as_str().map(line).unwrap_or_default(),
        at: about["at"].as_i64().unwrap_or(0),
        talks: files.keys().filter(|n| talk_name(n).is_some()).count(),
        facts: files.get("memory.jsonl").map_or(0, |b| String::from_utf8_lossy(b).lines().filter(|l| !l.trim().is_empty()).count()),
        skills: skills_of(&files).into_iter().map(|f| f.name).collect(),
        rules: files.contains_key("CHUCK.md"),
        devices: names(&devices, &|_| true),
        servers: servers_of(&files).into_iter().map(|(n, s)| (n, line(&s.what()))).collect(),
        jobs: names(&later, &|d| d["kind"] != "remind"),
        reminders: names(&later, &|d| d["kind"] == "remind"),
        settings: s.map.keys().filter(|k| LIKES.contains(&k.as_str())).count(),
        mind: service.map(|p| {
            let key = if !p.needs_key() { "" } else if crate::account::get(&s, p.id, "key").is_some() { ", with its key" } else { ", without its key" };
            format!("{}{}{key}", p.name, at.map(|a| format!(" at {}", line(&a))).unwrap_or_default())
        }),
        keys: about["keys"] == true && keyless(&mut settings),
        notes: Vec::new(),
    };
    Ok(Opened { files, about, inside })
}

/// What a conversation's file is called, if it is one: "0123456789abcdef.18f43abc126db6f8-2.json".
fn talk_name(n: &str) -> Option<(&str, &str, bool)> {
    let (name, own) = match n.strip_prefix("conversations/") { Some(r) => (r, true), None => (n.strip_prefix("older/")?, false) };
    let safe = |t: &str| !t.is_empty() && t.len() <= 120 && !t.starts_with('.') && t.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    let bare = name.strip_suffix(".json").filter(|b| safe(b))?;
    if !own {
        return Some(("", bare, false));
    }
    let (key, id) = bare.split_once('.')?;
    (key.len() == 16 && key.chars().all(|c| c.is_ascii_hexdigit()) && safe(id)).then_some((key, id, true))
}

fn skills_of(files: &BTreeMap<String, Vec<u8>>) -> Vec<get::Found> {
    get::among(&files.iter().filter_map(|(n, b)| Some((n.strip_prefix("skills/")?.to_string(), b.clone()))).collect(), "what you packed")
}

fn servers_of(files: &BTreeMap<String, Vec<u8>>) -> Vec<(String, chuck_mcp::Spec)> {
    let mut v = files.get("tools.json").and_then(|b| serde_json::from_slice::<Value>(b).ok()).unwrap_or(json!({}));
    config::each_mut(&mut v).into_iter().filter(|(n, _)| config::name_ok(n)).filter_map(|(n, s)| Some((n, config::spec(s)?))).collect()
}

/// Paths of the other computer, as they are on this one.
struct Ways(Vec<(String, String)>);

/// A whole path, of whichever system it is.
fn whole(p: &str) -> bool {
    p.starts_with('/') || p.as_bytes().get(1) == Some(&b':')
}

impl Ways {
    fn new(about: &Value, p: &Places) -> Ways {
        let way = |k: &str, to: &Path| about[k].as_str().map(|f| (f.trim_end_matches(['/', '\\']).to_string(), to.display().to_string())).filter(|(f, t)| f.len() > 1 && whole(f) && f != t);
        Ways([way("pasted", &p.pasted), way("home", &p.home)].into_iter().flatten().collect())
    }

    fn of(&self, path: &str) -> String {
        self.0.iter().find_map(|(from, to)| path.strip_prefix(from.as_str()).filter(|r| r.is_empty() || r.starts_with(['/', '\\'])).map(|r| {
            // (written as it is here: Windows has other strokes)
            let there = !from.starts_with('/');
            format!("{to}{}", if cfg!(windows) { r.replace('/', "\\") } else if there { r.replace('\\', "/") } else { r.to_string() })
        })).unwrap_or_else(|| path.to_string())
    }

    /// In a conversation: its folder, its pictures, what it made. What was said stays as it was said.
    fn through(&self, v: &mut Value) {
        fn text(w: &Ways, v: &mut Value) {
            match v {
                Value::String(s) => *s = w.of(s),
                Value::Array(a) => a.iter_mut().for_each(|v| text(w, v)),
                _ => {}
            }
        }
        match v {
            Value::Object(m) => {
                for (k, v) in m.iter_mut() {
                    if matches!(k.as_str(), "folder" | "paths" | "opens" | "shot" | "path" | "workspace" | "thumb") { text(self, v) } else { self.through(v) }
                }
            }
            Value::Array(a) => a.iter_mut().for_each(|v| self.through(v)),
            _ => {}
        }
    }
}

fn entries(v: &Value) -> &[Value] {
    v["entries"].as_array().map_or(&[], Vec::as_slice)
}

/// Let it in. What is here already stays as it is. -> what came
pub fn take(p: &Places, o: &Opened) -> Result<Inside, String> {
    let ways = Ways::new(&o.about, p);
    let json = |n: &str| o.files.get(n).and_then(|b| serde_json::from_slice::<Value>(b).ok());
    let mut came = Inside { from: o.inside.from.clone(), version: o.inside.version.clone(), at: o.inside.at, ..Inside::default() };
    let (mut had, mut failed) = (0, None);

    // conversations, each in the file that belongs to its folder here
    for (n, b) in &o.files {
        let Some((_, id, own)) = talk_name(n) else { continue };
        let Ok(mut v) = serde_json::from_slice::<Value>(b) else { continue };
        if !v.is_object() {
            continue;
        }
        ways.through(&mut v);
        // (a job that was at work over there isn't here)
        if let Some(m) = v.as_object_mut() {
            m.remove("at_work");
        }
        let to = if own {
            let folder = v["folder"].as_str().unwrap_or("").to_string();
            let key = chuck_store::checkpoint::sha1_hex(if folder.is_empty() { p.home.to_string_lossy() } else { folder.as_str().into() }.as_bytes());
            p.talks().join(format!("{}.{id}.json", &key[..16]))
        } else {
            p.old_talks().join(format!("{id}.json"))
        };
        if let Some(here) = to.exists().then(|| read_json(&to)).flatten() {
            // (one that went on over there after it was brought here is taken as it is now)
            let on = own && entries(&v).len() > entries(&here).len() && entries(&v).starts_with(entries(&here));
            if !on {
                had += 1;
                continue;
            }
        } else if to.exists() {
            had += 1;
            continue;
        }
        let done = chuck_store::write_whole(&to, v.to_string().as_bytes()).and_then(|()| {
            let at = o.about["times"][n.as_str()].as_i64().filter(|t| *t > 0).map(|t| (t as u64).min(chuck_sandbox::now_secs() as u64)).unwrap_or(0);
            if at > 0 { std::fs::File::options().write(true).open(&to)?.set_modified(UNIX_EPOCH + Duration::from_secs(at)) } else { Ok(()) }
        });
        match done {
            Ok(()) => came.talks += 1,
            Err(e) => failed = Some(format!("{}: {}", to.display(), chuck_store::whole::plain(&e))),
        }
    }
    for (n, b) in &o.files {
        let Some(name) = n.strip_prefix("pictures/").filter(|n| !n.starts_with('.') && !n.contains(['/', '\\']) && n.to_lowercase().ends_with(".png")) else { continue };
        let to = p.pasted.join(name);
        if b.starts_with(b"\x89PNG") && to.symlink_metadata().is_err() {
            if let Err(e) = chuck_store::write_whole(&to, b) {
                failed = Some(format!("{}: {}", to.display(), chuck_store::whole::plain(&e)));
            }
        }
    }
    if let Some(e) = failed {
        return Err(format!("not all of it could be written: {e}. Make room and take it in again: what is here already is passed over"));
    }

    if let Some(b) = o.files.get("memory.jsonl") {
        let facts = String::from_utf8_lossy(b).lines().filter_map(|l| serde_json::from_str::<Map<String, Value>>(l).ok()).map(|mut f| {
            if let Some(Value::String(s)) = f.get_mut("scope") {
                *s = ways.of(s);
            }
            f
        }).collect();
        came.facts = Memory::at(&p.data.join("memory").join("facts.jsonl")).take_in(facts);
    }
    if let Some(b) = o.files.get("CHUCK.md") {
        let to = p.config.join("CHUCK.md");
        match std::fs::read(&to) {
            Ok(here) if here.trim_ascii() == b.trim_ascii() => {}
            Ok(here) if !here.trim_ascii().is_empty() => {
                let beside = p.config.join("CHUCK-brought.md");
                chuck_store::write_whole(&beside, b).map_err(|e| format!("{}: {}", beside.display(), chuck_store::whole::plain(&e)))?;
                came.notes.push(format!("You have rules of your own here, and they hold. Those that came are beside them: {}", beside.display()));
            }
            _ => {
                chuck_store::write_whole(&to, b).map_err(|e| format!("{}: {}", to.display(), chuck_store::whole::plain(&e)))?;
                came.rules = true;
            }
        }
    }

    // how-tos: one that says something it shouldn't is let in, but doesn't speak up before the user has looked at it
    let dir = p.config.join("skills");
    let mut quiet = Vec::new();
    for f in skills_of(&o.files) {
        if dir.join(&f.name).exists() || dir.join(format!("{}.md", f.name)).exists() {
            continue;
        }
        if !f.risks.is_empty() {
            quiet.push(f.name.clone());
        }
        get::put(&dir, &f)?;
        came.skills.push(f.name);
    }
    if !quiet.is_empty() {
        came.notes.push(format!("Switched off, because of something in what they say: {}. Look at them first (chuck skills {}, chuck skills on {})", quiet.join(", "), quiet[0], quiet[0]));
    }

    settings(p, json("settings.json").unwrap_or_default(), &quiet, &mut came)?;

    let there = config::all(&p.config.join("mcp.json"))?;
    let mut from = json("tools.json").unwrap_or(json!({}));
    for (n, v) in config::each_mut(&mut from) {
        let Some(mut s) = config::spec(v).filter(|_| config::name_ok(&n) && !there.contains_key(&n)) else { continue };
        s.trust = false;
        s.cwd = s.cwd.map(|c| PathBuf::from(ways.of(&c.to_string_lossy())));
        s.command = ways.of(&s.command);
        s.args.iter_mut().for_each(|a| *a = ways.of(a));
        config::put_off(&p.config.join("mcp.json"), &n, &s)?;
        came.servers.push((n, s.what()));
    }
    if !came.servers.is_empty() {
        came.notes.push("The tool servers are switched off until you switch them on: Settings › Tools, or chuck mcp on NAME. Those you sign in to want that done here, too.".into());
    }

    let devices: Vec<chuck_device::Device> = json("devices.json").and_then(|v| v.as_array().cloned()).unwrap_or_default().into_iter().filter_map(|d| serde_json::from_value(d).ok()).collect();
    if !devices.is_empty() {
        came.devices = chuck_device::Registry::change_at(&p.config.join("devices.json"), |r| devices.into_iter().filter_map(|mut d| {
            if r.items.iter().any(|x| x.name == d.name) || !chuck_device::valid_name(&d.name) {
                return None;
            }
            if d.trust == chuck_device::Trust::Full {
                d.trust = chuck_device::Trust::Same;
            }
            if let chuck_device::Link::Ssh { options, .. } = &mut d.link {
                // (some of ssh's options run a program)
                options.retain(|o| ["identityfile", "proxyjump", "user", "hostname", "port", "identitiesonly"].contains(&o.split(['=', ' ']).next().unwrap_or("").to_lowercase().as_str()));
                for o in options.iter_mut() {
                    if let Some((k, v)) = o.split_once('=') {
                        *o = format!("{k}={}", ways.of(v));
                    }
                }
            }
            let name = d.name.clone();
            r.put(d);
            Some(name)
        }).collect()).map_err(|e| format!("devices.json: {}", chuck_store::whole::plain(&e)))?;
        if !came.devices.is_empty() {
            came.notes.push("The devices let this computer in once they know its key: chuck connect says how, for each that says no.".into());
        }
    }

    let mut reg = chuck_daemon::Registry::load(&p.config.join("daemons.json"));
    for d in json("schedule.json").and_then(|v| v.as_array().cloned()).unwrap_or_default().into_iter().filter_map(|d| d.as_object().cloned()).map(chuck_daemon::Daemon) {
        let same = |x: &chuck_daemon::Daemon| x.when() == d.when() && x.brief() == d.brief();
        if d.brief().trim().is_empty() || !d.when().is_object() || reg.items.iter().any(same) || !chuck_daemon::only_looks(d.when()) {
            continue;
        }
        let kind = match d.kind() { k @ ("remind" | "job") => k, _ => "report" };
        let mut when = d.when().clone();
        ways.through(&mut when);
        let new = reg.add(d.name(), when, d.brief(), &ways.of(d.folder()), kind, d.quota());
        if kind == "remind" {
            came.reminders.push(d.name().into());
            if !d.enabled() {
                reg.enable(new.id(), false);
            }
        } else {
            reg.enable(new.id(), false);
            came.jobs.push(d.name().into());
        }
    }
    if !came.jobs.is_empty() {
        came.notes.push("The scheduled jobs are paused, so that they don't run on both computers: chuck daemons resume N, or Resume in the window.".into());
    }
    if had > 0 {
        came.notes.push(format!("{} here already.", many(had, "conversation was", "conversations were")));
    }
    Ok(came)
}

fn settings(p: &Places, from: Value, quiet: &[String], came: &mut Inside) -> Result<(), String> {
    let mut s = p.settings();
    let from = from.as_object().cloned().unwrap_or_default();
    for (k, v) in from.iter().filter(|(k, _)| LIKES.contains(&k.as_str())) {
        // (a program of the other computer's: not one to start here)
        if k == "browser" && v.as_str().is_some_and(|b| b.contains('/')) {
            continue;
        }
        if s.map.get(k) != Some(v) {
            came.settings += 1;
            s.set(k, v.clone());
        }
    }
    let theirs = Settings::of(from.clone());
    match (connected(&s), connected(&theirs)) {
        (Some(here), Some(there)) if here.id != there.id => came.notes.push(format!("Chuck is connected to {} here, and that stays (there it was {}).", here.name, there.name)),
        (None, Some(there)) => {
            for (k, v) in from.iter().filter(|(k, _)| MIND.contains(&k.as_str())) {
                s.set(k, v.clone());
            }
            came.mind = Some(there.name.into());
            came.keys = there.needs_key() && crate::account::get(&s, there.id, "key").is_some();
            if there.needs_key() && !came.keys {
                came.notes.push(format!("{} wants its key once more, as it isn't in the file: chuck setup, or Settings › AI.", there.name));
            }
        }
        _ => {}
    }
    // less than what holds here is taken over, more isn't
    if let Some(a) = theirs.str("access").map(Access::parse) {
        let here = s.str("access").map_or(Access::DEFAULT, Access::parse);
        if s.str("access").is_none() && !a.full() {
            crate::setup::set_access(&mut s, None, a);
            came.settings += 1;
        } else if a.no_limits() && !here.no_limits() {
            came.notes.push("\"No limits\" isn't brought along: here Chuck asks before what nothing brings back. chuck access no-limits, if you want it here, too.".into());
        }
    }
    if !quiet.is_empty() {
        let mut off: Vec<Value> = s.map.get("skills_off").and_then(Value::as_array).cloned().unwrap_or_default();
        off.extend(quiet.iter().map(|q| json!(q)).filter(|q| !off.contains(q)).collect::<Vec<_>>());
        s.set("skills_off", Value::Array(off));
    }
    s.save().map_err(|e| e.to_string())
}

/// What is said before the user says yes.
pub const WHAT_HAPPENS: &str = "Chuck will look, sound and work as it did there. What is here already stays, and nothing gets more access than it has now. \
    Only bring in a file you packed yourself: what is in it tells Chuck how to work.";

/// Is that enough of a password? What it closes can be tried out at home, as often as somebody likes.
pub fn password_ok(w: &str) -> Result<(), String> {
    if w.chars().count() < 8 { Err("At least eight letters, please: whoever finds the file can try as often as they like.".into()) } else { Ok(()) }
}

pub fn write(to: &Path, b: &[u8]) -> Result<(), String> {
    chuck_store::write_whole(to, b).map_err(|e| format!("{} couldn't be written: {}", to.display(), chuck_store::whole::plain(&e)))
}

pub fn read(from: &Path) -> Result<Vec<u8>, String> {
    let m = from.metadata().map_err(|e| format!("{}: {}", from.display(), chuck_store::whole::plain(&e)))?;
    if !m.is_file() {
        return Err(format!("{} isn't a file", from.display()));
    }
    if m.len() > 1 << 30 {
        return Err(format!("{} is too big to be one that Chuck packed", from.display()));
    }
    std::fs::read(from).map_err(|e| format!("{}: {}", from.display(), chuck_store::whole::plain(&e)))
}

/// `p`, or if there is a file of that name one like it: "chuck-laptop-2026-12-24-2.chuck".
pub fn free(p: &Path) -> PathBuf {
    let stem = p.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    std::iter::once(p.to_path_buf()).chain((2..).map(|n| p.with_file_name(format!("{stem}-{n}.{ENDING}")))).find(|p| p.symlink_metadata().is_err()).unwrap_or_else(|| p.to_path_buf())
}

pub const ENDING: &str = "chuck";

/// A name for the file: "chuck-laptop-2026-12-24.chuck".
pub fn file_name() -> String {
    let on: String = machine().chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).take(30).collect();
    format!("chuck-{}-{}.{ENDING}", on.trim_matches('-'), chuck_store::ledger::local_stamp("%Y-%m-%d"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A setting that is new has to be put somewhere: it comes along, or it is this computer's own.
    #[test]
    fn every_setting_has_its_place() {
        let r = regex::Regex::new(r#"\bs(?:ettings)?\.(?:set|str|num)\(\s*"([a-z_0-9]+)""#).unwrap();
        let mut seen = 0;
        for d in ["chuck-ui/src/window", "chuck-ui/src", "chuck/src", "chuck-runtime/src"] {
            for f in std::fs::read_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(d)).unwrap().flatten().filter(|f| f.path().extension().is_some_and(|x| x == "rs")) {
                let t = std::fs::read_to_string(f.path()).unwrap();
                for c in r.captures_iter(t.split("#[cfg(test)]").next().unwrap()) {
                    seen += 1;
                    let n = [LIKES, MIND, STAYS].iter().filter(|l| l.contains(&&c[1])).count();
                    assert_eq!(n, 1, "{} in {}: into LIKES, MIND or STAYS", &c[1], f.path().display());
                }
            }
        }
        assert!(seen > 40, "{seen}");
    }
}
