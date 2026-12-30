//! Daemons: agents that sleep until something needs them. A loop that polls
//! ("is the disk full yet?") burns tokens on nothing; a daemon costs nothing
//! while it sleeps — its trigger is checked by plain code, and only when it
//! fires is an agent woken, with a quota, to look and report. Reports land
//! in the inbox. Reminders are daemons that wake nobody: they just tell you.
//! A scheduled job (`kind: "job"`) does its whole task, with the access and
//! the budget any job has.
//!
//! They run while the window is open, and with it closed once `chuck watch`
//! is on (see [`always`]).

pub mod always;
pub mod probe;
pub mod shell;
pub mod when;

pub use shell::read_only_problem;
pub use when::{check, describe, detail, parse_when, Probe};
pub use probe::battery;

use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

pub const PROMPT: &str = "\
You are a daemon of Chuck, an engineering agent: woken by a trigger while the user is away, you LOOK and \
REPORT. You change nothing: files, services and packages are read-only to you, and a command that would \
change something is refused.
Tools: put one or several fenced blocks in a reply and you get the results back:
```read <path>[:start-end]``` ```grep <regex> [path]``` ```glob <pattern>``` ```map```
```bash
<read-only command>
``` (journalctl -u <unit>, df, du, git log, pacman -Q, …; services can't be reached, so read their journal)
```search <query>``` ```fetch <url>```
Find out what happened and why, briefly. Then reply with no tool block: your REPORT — the first line a \
one-line headline (\"nothing to do\" when there is nothing to do), then what you found, and the exact \
commands or changes you PROPOSE (the user will decide). Be concrete and brief.";

/// `~/x` as a path.
pub(crate) fn when_expand(p: &str) -> String {
    match (p.strip_prefix('~'), std::env::var("HOME")) {
        (Some(rest), Ok(home)) if rest.is_empty() || rest.starts_with('/') => format!("{home}{rest}"),
        _ => p.to_string(),
    }
}

pub fn now() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

fn write_json(path: &Path, v: &Value) {
    let _ = chuck_store::write_whole(path, &serde_json::to_vec_pretty(v).unwrap_or_default());
}

/// One daemon, as stored (unknown fields the Python app wrote are kept).
#[derive(Clone, Debug, PartialEq)]
pub struct Daemon(pub Map<String, Value>);

impl Daemon {
    pub fn id(&self) -> i64 {
        self.0.get("id").and_then(Value::as_i64).unwrap_or(0)
    }
    pub fn name(&self) -> &str {
        self.0.get("name").and_then(Value::as_str).unwrap_or("")
    }
    pub fn when(&self) -> &Value {
        self.0.get("when").unwrap_or(&Value::Null)
    }
    pub fn brief(&self) -> &str {
        self.0.get("brief").and_then(Value::as_str).unwrap_or("")
    }
    pub fn folder(&self) -> &str {
        self.0.get("folder").and_then(Value::as_str).unwrap_or("")
    }
    /// What sort it is, in a word.
    pub fn sort(&self) -> &'static str {
        match self.kind() { "remind" => "reminder", "job" => "job", _ => "watcher" }
    }

    /// "report" (look and report), "remind" (just tell the user), "act" (the
    /// Python app's: here it looks and proposes, as a report).
    pub fn kind(&self) -> &str {
        self.0.get("kind").and_then(Value::as_str).unwrap_or("report")
    }
    pub fn quota(&self) -> u64 {
        self.0.get("quota").and_then(Value::as_u64).unwrap_or(150_000)
    }
    pub fn enabled(&self) -> bool {
        self.0.get("enabled").and_then(Value::as_bool).unwrap_or(true)
    }
    /// When it last ran. A new one counts from when it was set: "every day
    /// at 9", said at 15:00, is for tomorrow, not for the 9 o'clock it missed.
    pub fn last_run(&self) -> f64 {
        let at = |k: &str| self.0.get(k).and_then(Value::as_f64).unwrap_or(0.0);
        at("last_run").max(at("created"))
    }
    pub fn runs(&self) -> u64 {
        self.0.get("runs").and_then(Value::as_u64).unwrap_or(0)
    }
    pub fn state(&self) -> &Value {
        self.0.get("state").unwrap_or(&Value::Null)
    }
    pub fn set(&mut self, k: &str, v: Value) {
        self.0.insert(k.into(), v);
    }
}

/// A trigger to look at, and what looking at it said.
pub struct Spec {
    pub id: i64,
    pub when: Value,
    pub state: Value,
    pub last: f64,
}

pub struct Look {
    pub id: i64,
    pub due: bool,
    pub why: String,
    pub state: Value,
}

/// Look at every trigger: the clock, a folder, the disk, a command (slow:
/// not on a window's own thread). Nothing is spent.
pub fn look(specs: Vec<Spec>) -> Vec<Look> {
    let now = now();
    specs.into_iter().map(|s| {
        let (due, why, state) = check(&s.when, &s.state, s.last, now, &probe::SystemProbe);
        Look { id: s.id, due, why, state }
    }).collect()
}

/// The daemons, on disk (they outlive restarts).
pub struct Registry {
    pub path: PathBuf,
    pub items: Vec<Daemon>,
    next_id: i64,
}

impl Registry {
    pub fn default_path() -> PathBuf {
        chuck_store::settings::config_dir().join("daemons.json")
    }

    /// A damaged file never stops Chuck: what can't be read is left out.
    pub fn load(path: &Path) -> Registry {
        let data = chuck_store::read_json(path).unwrap_or(json!([]));
        let (mut next_id, list) = match &data {
            Value::Object(o) => (o.get("next_id").and_then(Value::as_i64).unwrap_or(1), o.get("items").cloned().unwrap_or(json!([]))),
            other => (1, other.clone()),
        };
        let items: Vec<Daemon> = list.as_array().into_iter().flatten().filter_map(|d| d.as_object().cloned())
            .filter(|d| d.get("id").is_some_and(Value::is_i64) && d.get("when").is_some_and(Value::is_object)
                    && d.get("brief").is_some_and(Value::is_string))
            .map(Daemon).collect();
        next_id = items.iter().map(|d| d.id() + 1).fold(next_id, i64::max);
        Registry { path: path.to_path_buf(), items, next_id }
    }

    /// As it is on disk now: a terminal or the background service may have changed it.
    pub fn refresh(&mut self) {
        *self = Registry::load(&self.path);
    }

    /// Change one, as it is on disk now. False: it's gone.
    pub fn change(&mut self, id: i64, f: impl FnOnce(&mut Daemon)) -> bool {
        let _held = chuck_store::hold(&self.path);
        self.refresh();
        let Some(d) = self.get_mut(id) else { return false };
        f(d);
        self.save();
        true
    }

    /// Pause or resume one. Resumed, it doesn't fire at once for the time it was paused.
    pub fn enable(&mut self, id: i64, on: bool) -> bool {
        self.change(id, |d| {
            d.set("enabled", on.into());
            if on {
                d.set("last_run", now().into());
            }
        })
    }

    /// One fired: counted, and a one-time reminder is done. -> it (None: it's gone).
    pub fn fired(&mut self, id: i64) -> Option<Daemon> {
        self.change(id, |d| {
            d.set("last_run", now().into());
            d.set("runs", (d.runs() + 1).into());
        });
        let d = self.get(id).cloned()?;
        if d.kind() == "remind" && d.when().get("at").is_some() {
            self.remove(id);
        }
        Some(d)
    }

    /// What to look at now: all that are on, but those in `live`; with
    /// `broke` (over a spending limit) only reminders, which cost nothing.
    pub fn specs(&self, live: &[i64], broke: bool) -> Vec<Spec> {
        self.items.iter().filter(|d| d.enabled() && !live.contains(&d.id()) && (!broke || d.kind() == "remind"))
            .map(|d| Spec { id: d.id(), when: d.when().clone(), state: d.state().clone(), last: d.last_run() }).collect()
    }

    /// What was seen, kept. -> those that are due, and why.
    pub fn seen(&mut self, looks: Vec<Look>) -> Vec<(i64, String)> {
        let _held = chuck_store::hold(&self.path);
        self.refresh();
        let mut changed = false;
        let mut due = Vec::new();
        for l in looks {
            let Some(d) = self.get_mut(l.id).filter(|d| d.enabled()) else { continue };
            if d.state() != &l.state {
                d.set("state", l.state);
                changed = true;
            }
            if l.due {
                due.push((l.id, l.why));
            }
        }
        if changed {
            self.save();
        }
        due
    }

    pub fn save(&self) {
        write_json(&self.path, &json!({"next_id": self.next_id,
                                        "items": self.items.iter().map(|d| Value::Object(d.0.clone())).collect::<Vec<_>>()}));
    }

    /// A new daemon. Ids are never reused: a deleted daemon's run can't
    /// report under a new one's name.
    pub fn add(&mut self, name: &str, when: Value, brief: &str, folder: &str, kind: &str, quota: u64) -> Daemon {
        let _held = chuck_store::hold(&self.path);
        self.refresh();
        let id = self.next_id;
        self.next_id += 1;
        let name = if name.trim().is_empty() { brief.lines().next().unwrap_or("") } else { name };
        let d = Daemon(json!({"id": id, "name": name.chars().take(60).collect::<String>(), "when": when,
            "brief": brief.trim(), "folder": folder, "kind": kind, "quota": quota, "enabled": true, "last_run": 0,
            "runs": 0, "state": {}, "created": now()}).as_object().unwrap().clone());
        self.items.push(d.clone());
        self.save();
        d
    }

    pub fn get(&self, id: i64) -> Option<&Daemon> {
        self.items.iter().find(|d| d.id() == id)
    }

    pub fn get_mut(&mut self, id: i64) -> Option<&mut Daemon> {
        self.items.iter_mut().find(|d| d.id() == id)
    }

    pub fn remove(&mut self, id: i64) -> bool {
        let _held = chuck_store::hold(&self.path);
        self.refresh();
        let n = self.items.len();
        self.items.retain(|d| d.id() != id);
        self.save();
        self.items.len() < n
    }
}

/// "me in 20 minutes to look at the oven", "call mum tomorrow at 9": the time
/// and the thing, as people say it, without a colon. None: no time in it.
fn said_plainly(arg: &str, now: f64) -> Option<(String, String)> {
    const BEGINS: &[&str] = &["in", "at", "on", "every", "each", "tomorrow", "today", "tonight", "next", "this", "daily", "nightly", "hourly", "weekly", "monthly", "yearly", "when", "weekdays", "weekends", "once", "twice", "from", "mon-fri"];
    let words: Vec<&str> = arg.split(' ').filter(|w| !w.is_empty()).collect();
    let words = if words.first().is_some_and(|w| w.eq_ignore_ascii_case("me")) { &words[1..] } else { &words[..] };
    let n = words.len();
    let low = |w: Option<&&str>| w.map(|w| w.to_lowercase().trim_end_matches(',').to_string()).unwrap_or_default();
    // (monday, · first thing tomorrow · the day after tomorrow · 13 january · a week from friday · 2027-01-05T09:30)
    let begins = |w: &[&str]| {
        let (a, b, c) = (low(w.first()), low(w.get(1)), low(w.get(2)));
        BEGINS.contains(&a.as_str()) || when::a_day(&a) || a == "first" && b == "thing" || a == "the" && b == "day" || when::a_date(&a, &b) || matches!(c.as_str(), "from" | "after") && matches!(b.trim_end_matches('s'), "day" | "week")
    };
    let time = |w: &[&str]| begins(w) && !w.join(" ").contains('\n') && parse_when(&w.join(" "), now).is_ok();
    // (a number after the time may belong to what is to be done: "on monday 5 people come")
    let its_own = |i: usize| words[i - 1].parse::<u32>().is_err() || i < 2 || matches!(words[i - 2].to_lowercase().as_str(), "at" | "in") || when::a_month(&words[i - 2].to_lowercase());
    if time(words) {
        return None; // (nothing to do at that time)
    }
    let what = |w: &[&str]| {
        let w = match w.first() { Some(f) if ["to", "that", "about"].contains(&f.to_lowercase().as_str()) && w.len() > 1 => &w[1..], _ => w };
        w.join(" ").trim().trim_end_matches(',').to_string()
    };
    let when_first = n > 1 && words[0].eq_ignore_ascii_case("when");
    let first = (1..n).filter(|i| its_own(*i) && time(&words[..*i]));
    if let Some(mut i) = if when_first { first.min() } else { first.max() } {
        // ("once a week to": the last word is no part of the time)
        while i > 1 && matches!(low(words.get(i - 1)).as_str(), "to" | "that" | "about" | "and") {
            i -= 1;
        }
        return Some((words[..i].join(" "), what(&words[i..])));
    }
    // (food for friday, the letter before monday: that day is no time to be told at)
    let i = (1..n).filter(|i| !matches!(low(words.get(i - 1)).as_str(), "for" | "before" | "until" | "till" | "since" | "than" | "after")).find(|i| time(&words[*i..]))?;
    // (to be done by friday: said on that day, and whole)
    let whole = matches!(low(words.get(i - 1)).as_str(), "by" | "of" | "from");
    Some((words[i..].join(" "), what(if whole { words } else { &words[..i] })))
}

/// A time that doesn't exist, where what is to be done should begin: "tomorrow" and then "at 9:61: call the bank". It was meant
/// as part of the when, and without it that would be another time than they think.
fn no_time(what: &str) -> Option<&str> {
    use std::sync::LazyLock;
    // (written before the colon; or by the clock, and past its end. `at 50 Main Street` is neither)
    static LEFT: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(?i)^(?:at\s+)?(-?\d{1,3}(?::\d{1,2})?\s*(?:am|pm|h|uhr|%)?):(?:\s|$)").unwrap());
    static CLOCK: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(?i)^(?:at\s+)?((\d{1,2}):(\d\d))\b").unwrap());
    let past = |c: &regex::Captures| c[2].parse().is_ok_and(|h: u32| h > 24) || c[3].parse().is_ok_and(|m: u32| m > 59);
    let c = LEFT.captures(what).or_else(|| CLOCK.captures(what).filter(past))?;
    c.get(1).map(|m| m.as_str())
}

/// "<when>: <what>" -> (trigger, what). Err: how to write it.
pub fn split_spec(arg: &str, now: f64) -> Result<(Value, String), String> {
    let digits = |s: &str| s.chars().take_while(char::is_ascii_digit).count();
    let mut quoted = false;
    // the first colon that isn't a time's ("at 17:30: call the bank") or a command's
    let colon = arg.char_indices().find(|(i, c)| {
        quoted ^= *c == '`';
        *c == ':' && !quoted && *i > 0 && !(arg[..*i].ends_with(|c: char| c.is_ascii_digit()) && digits(&arg[i + 1..]) == 2)
    }).map(|(i, _)| i);
    let (first, rest) = arg.split_once('\n').unwrap_or((arg, ""));
    let mut plain = None;
    let (when, what) = match colon {
        // the time on a line of its own needs no colon
        _ if !rest.trim().is_empty() && parse_when(first, now).is_ok() => (first, rest),
        Some(i) if parse_when(&arg[..i], now).is_ok() => (&arg[..i], &arg[i + 1..]),
        _ if { plain = said_plainly(arg.trim(), now); plain.is_some() } => plain.as_ref().map(|(a, b)| (a.as_str(), b.as_str())).expect("it is"),
        Some(i) => (&arg[..i], &arg[i + 1..]),
        None if parse_when(arg, now).is_ok() => return Err("say what, too, e.g. `every day at 9: check the disk`".into()),
        None => return Err(when::two_ways(arg).unwrap_or_else(|| "write it as <when>: <what>, e.g. `every day at 9: check the disk`".into())),
    };
    // ("9: 10:30 meeting" is a meeting; "8:5: x" and what is left over of plain words are a time gone wrong)
    let meant = plain.is_some() || !what.starts_with(char::is_whitespace);
    let what = what.trim();
    if what.is_empty() {
        return Err("say what, after the colon".into());
    }
    if let Some(t) = no_time(what).filter(|_| meant) {
        return Err(format!("there is no time {t}: write it like 9:05, 17:30 or 9am"));
    }
    let trig = parse_when(when, now)?;
    if let Some(c) = when::command(&trig) {
        let why = read_only_problem(c, chuck_sandbox::bwrap().is_none());
        if !why.is_empty() {
            return Err(format!("a trigger's command must only look ({why})"));
        }
    }
    Ok((trig, what.to_string()))
}

/// Does what it waits for only look? (Its command runs again and again, with nobody there.)
pub fn only_looks(when: &Value) -> bool {
    when::command(when).is_none_or(|c| read_only_problem(c, chuck_sandbox::bwrap().is_none()).is_empty())
}

/// A report, filed. Newest last; the oldest go past `keep`.
pub struct Inbox {
    pub path: PathBuf,
    pub items: Vec<Map<String, Value>>,
    keep: usize,
}

impl Inbox {
    pub fn default_path() -> PathBuf {
        chuck_store::settings::config_dir().join("inbox.json")
    }

    pub fn load(path: &Path, keep: usize) -> Inbox {
        let data = chuck_store::read_json(path).unwrap_or(json!([]));
        let items = data.as_array().into_iter().flatten().filter_map(|i| i.as_object().cloned())
            .filter(|i| i.get("id").is_some_and(Value::is_i64)).collect();
        Inbox { path: path.to_path_buf(), items, keep }
    }

    /// As it is on disk now. True: something was new.
    pub fn refresh(&mut self) -> bool {
        let new = Inbox::load(&self.path, self.keep);
        let differs = new.items != self.items;
        self.items = new.items;
        differs
    }

    /// File what a reminder, a watcher or a job said. `quietly`: as read already.
    pub fn file(&mut self, d: &Daemon, why: &str, report: &str, extra: Value, quietly: bool) {
        let mut e = extra.as_object().cloned().unwrap_or_default();
        e.insert("daemon_id".into(), d.id().into());
        if quietly {
            e.insert("unread".into(), false.into());
        }
        let name = if d.kind() == "remind" { "reminder" } else { d.name() };
        self.add(name, why, report, e);
    }

    pub fn add(&mut self, daemon: &str, why: &str, report: &str, extra: Map<String, Value>) -> i64 {
        let _held = chuck_store::hold(&self.path);
        self.refresh();
        let id = self.items.iter().filter_map(|i| i.get("id").and_then(Value::as_i64)).max().unwrap_or(0) + 1;
        let mut it = json!({"id": id, "daemon": daemon, "why": why, "report": report, "pid": null, "time": now(),
                            "unread": true}).as_object().unwrap().clone();
        it.extend(extra);
        self.items.push(it);
        if self.items.len() > self.keep {
            let cut = self.items.len() - self.keep;
            self.items.drain(..cut);
        }
        self.save();
        id
    }

    pub fn unread(&self) -> usize {
        self.items.iter().filter(|i| i.get("unread").and_then(Value::as_bool) == Some(true)).count()
    }

    pub fn mark_read(&mut self) {
        let _held = chuck_store::hold(&self.path);
        self.refresh();
        for i in &mut self.items {
            i.insert("unread".into(), json!(false));
        }
        self.save();
    }

    pub fn save(&self) {
        write_json(&self.path, &Value::Array(self.items.iter().cloned().map(Value::Object).collect()));
    }
}

/// A daemon that found nothing wrong says so in its headline, and is filed
/// without a notification: a daemon that cries wolf gets muted.
pub fn quiet(report: &str) -> bool {
    let head = report.trim().lines().next().unwrap_or("").to_lowercase();
    regex::Regex::new(r"^\W*(?:nothing to do|all (?:good|clear|fine)|no (?:issues|problems|changes|action))").unwrap()
        .is_match(&head)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daemons_and_reports_persist() {
        let d = std::env::temp_dir().join(format!("chuck-daemon-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let p = d.join("dm.json");
        let mut r = Registry::load(&p);
        let a = r.add("", json!({"every": 3600}), "look at things\nmore", "", "report", 150_000);
        assert_eq!(a.name(), "look at things");
        let b = r.add("two", json!({"every": 3600}), "two", "", "report", 1);
        r.remove(b.id());
        let c = r.add("three", json!({"every": 3600}), "three", "", "report", 1);
        assert_eq!(c.id(), b.id() + 1, "a deleted daemon's id is never reused");
        let back = Registry::load(&p);
        assert_eq!(back.get(a.id()).unwrap().brief(), "look at things\nmore");
        assert_eq!(Registry::load(&p).add("", json!({"every": 60}), "four", "", "report", 1).id(), c.id() + 1);
        // the Python app's list form, and junk, are read without complaint
        std::fs::write(&p, r#"[{"id": 7, "when": {"every": 60}, "brief": "old", "extra": 1}, {"id": "x"}, 3]"#).unwrap();
        let old = Registry::load(&p);
        assert_eq!(old.items.len(), 1);
        assert_eq!(old.items[0].0["extra"], 1, "unknown fields are kept");
        std::fs::write(&p, "{ broken").unwrap();
        assert!(Registry::load(&p).items.is_empty());

        let ip = d.join("ib.json");
        let mut ib = Inbox::load(&ip, 3);
        for i in 0..5 {
            ib.add("d", "why", &format!("r{i}"), Map::new());
        }
        let back = Inbox::load(&ip, 3);
        assert_eq!(back.items.iter().map(|i| i["report"].as_str().unwrap()).collect::<Vec<_>>(), ["r2", "r3", "r4"]);
        assert_eq!(back.unread(), 3);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn when_and_what() {
        let now = when::local_at(2026, 2, 10, 10, 0);
        assert_eq!(split_spec("every day at 9: check the disk", now).unwrap(), (json!({"daily": "09:00"}), "check the disk".into()));
        assert_eq!(split_spec("at 17:30: call the bank", now).unwrap().1, "call the bank");
        assert_eq!(describe(&split_spec("at 17:30: call the bank", now).unwrap().0), "at Tue 10 Mar 17:30");
        assert_eq!(split_spec("in 20m: take the pizza out", now).unwrap(), (json!({"at": now + 1200.0}), "take the pizza out".into()));
        assert_eq!(split_spec("every sunday at 19:00: tidy up: Downloads", now).unwrap(), (json!({"daily": "19:00", "on": ["sun"]}), "tidy up: Downloads".into()));
        assert_eq!(split_spec("every sunday at 19:00\ntidy up:\n- Downloads", now).unwrap(), (json!({"daily": "19:00", "on": ["sun"]}), "tidy up:\n- Downloads".into()));
        // as people say it
        for (said, when, what) in [("in 3 hours to water the plants", "in 3 hours", "water the plants"), ("me in 20 minutes to look at the oven", "in 20 minutes", "look at the oven"),
                                   ("me to call mum tomorrow at 9", "tomorrow at 9", "call mum"), ("every day at 9 check the disk", "every day at 9", "check the disk"),
                                   ("tomorrow at 9:30 call the bank: it is open then", "tomorrow at 9:30", "call the bank: it is open then"), ("at 5 pm that the shop closes", "at 5 pm", "the shop closes"),
                                   ("on monday 5 people come", "on monday", "5 people come"), ("when /etc/hosts changes say what changes in it", "when /etc/hosts changes", "say what changes in it"),
                                   ("me to go running monday, wednesday and friday at 18", "monday, wednesday and friday at 18", "go running"), ("me monday, wednesday and friday at 18 to go running", "monday, wednesday and friday at 18", "go running"),
                                   ("send the invoice first thing tomorrow", "tomorrow at 9", "send the invoice"), ("me first thing tomorrow to send the invoice", "tomorrow at 9", "send the invoice"), ("me the day after tomorrow to call the bank", "the day after tomorrow", "call the bank"),
                                   ("me once a week to back up my photos", "every week", "back up my photos"), ("me in 2 weeks at 9 to call Mum", "in 2 weeks at 9", "call Mum"), ("dentist 13 june at 10:15", "13 june at 10:15", "dentist"), ("the dentist june 13 at 10:15", "13 june at 10:15", "the dentist"),
                                   ("me a week from friday to return the books", "a week from friday", "return the books"), ("return the books 3 days after 24 december", "27 december", "return the books"), ("2026-12-31T23:55:00 happy new year", "2026-12-31T23:55", "happy new year"),
                                   ("me to finish the report by friday", "friday", "finish the report by friday"), ("buy food for friday tomorrow", "tomorrow", "buy food for friday"), ("buy a christmas tree on 20 december", "20 december", "buy a christmas tree"), ("water the plants every day from monday to friday at 9", "mon-fri at 9", "water the plants"),
                                   ("water the plants in 3 hours", "in 3 hours", "water the plants"), ("on 5 march call mum", "on 5 march", "call mum")] {
            assert_eq!(split_spec(said, now), parse_when(when, now).map(|t| (t, what.to_string())), "{said}");
        }
        for no in ["read chapter 5", "water the plants", "look at the oven", "", "me", "tomorrow at 9", "buy food for friday", "buy a present for christmas", "meet May", "finish it before monday", "read the first thing on the list"] {
            assert!(split_spec(no, now).is_err(), "{no}: {:?}", split_spec(no, now));
        }
        assert!(split_spec("me on 5/6/2026 to see the dentist", now).unwrap_err().contains("two different days"));
        assert!(split_spec("whenever: x", now).unwrap_err().contains("say when"));
        assert!(split_spec("when `rm -rf ~/x` changes: y", now).unwrap_err().contains("must only look"));
        assert!(split_spec("every 1h", now).is_err());
        assert!(quiet("Nothing to do: all services are fine.") && quiet("All good") && !quiet("nginx failed"));
    }

    /// What was meant as a time and is none is said, and doesn't become a reminder at another time.
    #[test]
    fn a_time_that_does_not_exist_is_refused() {
        let now = when::local_at(2026, 11, 30, 3, 30);
        for bad in ["every day at 25:00: x", "every day at 9:75: x", "friday at 27: x", "tomorrow at 9:61: x", "every day at 8:5: x", "every 31st at 25:99: x", "when the battery is below -3%: x",
                    "tomorrow at 25:30 call the bank", "every monday 9:99: x"] {
            assert!(split_spec(bad, now).is_err(), "{bad}: {:?}", split_spec(bad, now));
        }
        for (good, what) in [("every day at 9: 10:30 meeting", "10:30 meeting"), ("every day at 8: 5 pushups", "5 pushups"), ("tomorrow at 9:05: 3: the third", "3: the third"),
                             ("friday at 15:00: call mum", "call mum"), ("every day at 8 and 20: x", "x"), ("tomorrow: 50 Main Street", "50 Main Street")] {
            assert_eq!(split_spec(good, now).map(|t| t.1), Ok(what.to_string()), "{good}");
        }
    }

    #[test]
    fn two_programs_and_a_damaged_file_lose_no_reminder() {
        let d = std::env::temp_dir().join(format!("chuck-reg-two-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let p = d.join("daemons.json");
        std::thread::scope(|s| {
            for t in 0..4 {
                let p = &p;
                s.spawn(move || {
                    let mut r = Registry::load(p);
                    for i in 0..10 {
                        let id = r.add("", json!({"every": 3600}), &format!("{t}-{i}"), "/", "remind", 0).id();
                        assert!(r.fired(id).is_some());
                    }
                });
            }
        });
        let mut r = Registry::load(&p);
        assert_eq!(r.items.len(), 40);
        assert_eq!(r.items.iter().map(Daemon::id).collect::<std::collections::HashSet<_>>().len(), 40);
        assert!(r.items.iter().all(|d| d.runs() == 1));
        // cut off half way: what was there is kept beside
        let whole = std::fs::read(&p).unwrap();
        std::fs::write(&p, &whole[..whole.len() / 2]).unwrap();
        r.add("", json!({"every": 60}), "new", "/", "remind", 0);
        assert_eq!(Registry::load(&p).items.len(), 1);
        let bad: Vec<_> = std::fs::read_dir(&d).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().contains(".bad-")).collect();
        assert!(bad.len() == 1 && std::fs::read(bad[0].path()).unwrap() == whole[..whole.len() / 2]);
        let _ = std::fs::remove_dir_all(d);
    }
}
