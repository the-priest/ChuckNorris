//! ```mail``` and ```calendar```: the user's own, as the programs on this
//! computer keep them. Read, searched and answered with a draft that opens in
//! the user's mail program. Nothing is ever sent from here, and nothing that
//! is kept is changed.

use crate::exec::{Grant, Need};
use crate::hands::DATA_MAIL;
use crate::lead::LeadRun;
use chuck_core::evidence::{clip, fit};
use chuck_mail::boxes::{address, Hit, Post, Query};
use chuck_mail::mime::{self, Mail};
use chuck_mail::write::{again, people, reachable, slot, Appointment, Letter};
use chuck_mail::{cal, days, jiff, when};
use chuck_sandbox::Access;
use chuck_web::browser::Want;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The setting that lets every job read mail without asking first.
pub const SETTING: &str = "read_mail";
/// Mail that came in since is seen after this.
const FRESH: Duration = Duration::from_secs(45);
const LOOK: Duration = Duration::from_secs(20);
/// What a mail server takes.
const MOST: usize = 25 << 20;

/// What says which mail it is, also after more came in.
type Key = (String, i64, String);

fn key(m: &Mail) -> Key {
    (m.id.clone(), m.date, m.subject.clone())
}

/// The mail as this job knows it.
#[derive(Default)]
pub struct Open {
    post: Option<(Instant, Post)>,
    /// `#3` is the third one it was shown.
    shown: Vec<Key>,
    read: HashSet<usize>,
    /// What was said about the days in a letter: once.
    days_told: String,
}

impl Open {
    fn number(&mut self, m: &Mail) -> usize {
        let k = key(m);
        self.shown.iter().position(|x| *x == k).unwrap_or_else(|| { self.shown.push(k); self.shown.len() - 1 }) + 1
    }

    /// Where number `n` is now.
    fn at(&self, n: usize) -> Option<usize> {
        let k = self.shown.get(n.checked_sub(1)?)?;
        self.post.as_ref()?.1.all.iter().position(|e| key(&e.head) == *k)
    }
}

type Answer = (bool, String, String);

fn no(text: impl Into<String>) -> Answer {
    let t = text.into();
    (false, clip(t.trim_matches(['[', ']']).lines().next().unwrap_or(""), 160), if t.starts_with('[') { t } else { format!("[{t}]") })
}

pub(crate) fn many(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

fn size(n: usize) -> String {
    if n < 1024 { format!("{n} bytes") } else if n < 1 << 20 { format!("{} KB", n >> 10) } else { format!("{:.1} MB", n as f64 / 1_048_576.0) }
}

/// The numbers of `#3 #5`, if that is all there is.
fn numbers(s: &str) -> Option<Vec<usize>> {
    let w: Vec<&str> = s.split([' ', ',']).filter(|w| !w.is_empty() && *w != "and").collect();
    let all: Option<Vec<usize>> = w.iter().map(|w| w.trim_start_matches('#').parse().ok()).collect();
    all.filter(|v| !v.is_empty() && (s.contains('#') || v.len() == 1 && v[0] < 1900))
}

/// `Name: value` lines, then the rest.
fn fields<'a>(body: &'a str, known: &[&str]) -> (Vec<(String, &'a str)>, &'a str) {
    let (mut out, mut rest): (Vec<(String, &str)>, &str) = (Vec::new(), body.trim_start_matches(['\n', '\r']));
    while !rest.trim().is_empty() {
        let (l, more) = rest.split_once('\n').unwrap_or((rest, ""));
        let Some((k, v)) = l.split_once(':').map(|(k, v)| (k.trim().trim_matches('*').to_lowercase().replace(['-', '_'], " "), v.trim().trim_start_matches("**").trim())).filter(|(k, _)| known.contains(&k.as_str())) else { break };
        out.push((k, v));
        rest = more;
    }
    (out, rest.trim_matches(['\n', '\r']).trim_end())
}

/// What a mail that is a file of its own says, or a database, for ```read```.
pub fn in_file(p: &Path) -> Option<String> {
    use std::io::Read;
    let size = p.metadata().ok()?.len();
    if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("eml")) && size < 100 << 20 {
        return Some(laid_out(&mime::parse(&std::fs::read(p).ok()?), None));
    }
    let mut head = [0u8; 16];
    std::fs::File::open(p).ok()?.read_exact(&mut head).ok()?;
    if &head != b"SQLite format 3\0" || size > 2 << 30 {
        return None;
    }
    let told = chuck_mail::db::Db::open(p)?.told();
    Some(format!("{told}\n(ask it more with SQL in a command: Python has sqlite3 built in. Before changing it, keep a copy of the file, and don't while a program has it open)\n"))
}

fn laid_out(m: &Mail, folder: Option<&str>) -> String {
    let mut l = vec![format!("From: {}", m.from)];
    let apart = !m.reply_to.is_empty() && address(&m.reply_to) != address(&m.from);
    for (k, v) in [("Answers go to", if apart { m.reply_to.as_str() } else { "" }), ("To", &m.to), ("Cc", &m.cc)] {
        if !v.is_empty() { l.push(format!("{k}: {}", clip(v, 600))); }
    }
    l.push(format!("Date: {}", when::stamp(m.date)));
    l.push(format!("Subject: {}", m.subject));
    if let Some(f) = folder { l.push(format!("In: {f}")); }
    if !m.files.is_empty() {
        l.push(format!("Attached: {}", m.files.iter().map(|f| format!("{} ({})", f.name, size(f.bytes.len()))).collect::<Vec<_>>().join(", ")));
    }
    if let Some(e) = m.invitation.as_deref().map(|i| cal::read(i, "")).and_then(|v| v.into_iter().next()) {
        let (a, b) = (when::local(e.start, e.zone.as_ref()), when::local(e.end, e.zone.as_ref()));
        let one = cal::Entry { start: a, end: b, all_day: e.all_day, title: e.title.clone(), place: e.place.clone(), notes: String::new(), calendar: String::new(), again: !e.rules.is_empty() };
        l.push(format!("An invitation{}: {}", if e.cancelled { " that was CANCELLED" } else { "" }, cal::told(&[one], a.date(), b.date()).trim().replace('\n', "; ")));
    }
    l.push(String::new());
    l.push(if m.text.trim().is_empty() { "(no text)".into() } else { m.text.trim().to_string() });
    // a small text that came with it is read along
    for f in m.files.iter().filter(|f| f.kind.starts_with("text/") && f.bytes.len() < 6000) {
        l.push(format!("\n--- {} ---\n{}", f.name, mime::letters(&f.bytes, "").trim()));
    }
    l.join("\n")
}

fn installed(program: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join(program)).find(|f| f.is_file()))
}

/// Thunderbird, however it got here: how a file is opened with it, and where
/// it may read one.
struct Bird {
    name: &'static str,
    open: String,
    drafts: Option<PathBuf>,
}

fn bird(home: &Path, wanted: &str) -> Option<Bird> {
    for (id, name) in [("org.mozilla.Thunderbird", "Thunderbird"), ("org.mozilla.thunderbird", "Thunderbird"), ("net.thunderbird.Thunderbird", "Thunderbird"), ("eu.betterbird.Betterbird", "Betterbird")] {
        let there = ["/var/lib/flatpak/app".into(), home.join(".local/share/flatpak/app")].iter().any(|d: &PathBuf| d.join(id).is_dir());
        if there && installed("flatpak").is_some() && (wanted.is_empty() || wanted.contains(id) || !wanted.contains('.')) {
            return Some(Bird { name, open: format!("flatpak run --file-forwarding {id} @@ '{{}}' @@"), drafts: None });
        }
    }
    if Path::new("/snap/bin/thunderbird").exists() {
        // (it sees no folder whose name begins with a dot)
        return Some(Bird { name: "Thunderbird", open: "/snap/bin/thunderbird '{}'".into(), drafts: Some(home.join("snap/thunderbird/common/chuck")) });
    }
    [("thunderbird", "Thunderbird"), ("betterbird", "Betterbird")].into_iter().find(|(p, _)| installed(p).is_some())
        .map(|(p, name)| Bird { name, open: format!("{p} '{{}}'"), drafts: None })
}

/// A file for another program to open, only the user's to read; the old ones go.
fn put(dir: Option<&PathBuf>, name: &str, bytes: &[u8]) -> Result<PathBuf, String> {
    let dir = dir.cloned().unwrap_or_else(|| chuck_store::ledger::data_dir().join("drafts"));
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let old = |e: &std::fs::DirEntry| e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|t| t > Duration::from_secs(3 * 86_400));
    for e in std::fs::read_dir(&dir).into_iter().flatten().flatten().filter(old) {
        let _ = std::fs::remove_file(e.path());
    }
    let p = crate::make::unused(dir.join(name));
    chuck_store::settings::write_private(&p, bytes).map_err(|e| format!("{}: {e}", p.display()))?;
    Ok(p)
}

/// A name for a file, from what it is about.
fn file_name(about: &str, ending: &str) -> String {
    let s: String = about.chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
    let s = s.split('-').filter(|w| !w.is_empty()).collect::<Vec<_>>().join("-");
    format!("{}.{ending}", if s.is_empty() { "draft".into() } else { s.chars().take(40).collect::<String>() })
}

fn desktop() -> bool {
    ["DISPLAY", "WAYLAND_DISPLAY"].iter().any(|v| std::env::var_os(v).is_some_and(|v| !v.is_empty()))
}

impl LeadRun<'_> {
    /// The user's yes to reading their mail and calendar, once for the job
    /// (or for good, in Settings).
    fn may_read_mail(&mut self, what: &str) -> Result<(), String> {
        let access = self.ctx.cfg.access;
        if matches!(access, Access::Sandbox | Access::SandboxNet) {
            return Err("[refused: this job is kept inside its folder (its access setting)]".into());
        }
        let set = chuck_store::Settings::load().map.get(SETTING).and_then(|v| v.as_bool());
        if set == Some(true) || access == Access::NoLimits || self.grants.lock().unwrap().named.contains("mail") {
            return Ok(());
        }
        let Some(ask) = self.approver() else {
            self.refused.push(what.to_string());
            return Err(format!("[not done: to {what} needs the user's yes, and nobody is here to give it. They can say yes for good: Settings › Jobs › Read my mail and calendar \
                (or `chuck access mail on`). Tell them, and do what can be done without it]"));
        };
        let near = chuck_model::is_near(self.ctx.model.base()) && self.ctx.cfg.second.as_ref().is_none_or(|s| chuck_model::is_near(&s.base));
        let why = if near { "to do this job; it stays on this computer. Yes holds for this job, and Settings can allow it for good" }
                  else { "to do this job; what it reads goes to your AI service like the rest of the job. Yes holds for this job, and Settings can allow it for good" };
        match ask(&Need { what, why, outside: &[], critical: false, always: "" }) {
            Grant::No => {
                self.refused.push(what.to_string());
                Err(format!("[refused: the user doesn't want you to {what}. Don't try it another way; ask them for what you need from it]"))
            }
            _ => {
                self.grants.lock().unwrap().named.insert("mail".into());
                Ok(())
            }
        }
    }

    fn post(&mut self) -> Result<(), String> {
        self.may_read_mail("read your mail and calendar")?;
        if self.held.mail.post.as_ref().is_none_or(|(t, _)| t.elapsed() > FRESH) {
            self.held.mail.post = Some((Instant::now(), Post::open(&chuck_sandbox::jail::home(), LOOK)));
        }
        let (_, p) = self.held.mail.post.as_ref().expect("just looked");
        if p.all.is_empty() {
            let programs = p.programs();
            self.held.mail.post = None;
            return Err(if programs.is_empty() {
                "[no mail program keeps mail on this computer (looked for Thunderbird, Evolution, Geary, KMail, Claws and mail folders). If the user reads it on a website, ```browse <its address> show``` \
                 opens it for them to sign in, and then you can read it there]".into()
            } else {
                format!("[{} is set up here, but keeps no mail on this computer (in Thunderbird: Account Settings › Synchronisation & Storage › keep messages on this computer). It is open or can be opened: ```screen``` shows it]", programs.join(" and "))
            });
        }
        Ok(())
    }

    /// One line for each: its number, when, who, what about, where.
    fn lines(&mut self, hits: &[Hit]) -> String {
        let Some(p) = self.held.mail.post.take() else { return String::new() };
        let post = &p.1;
        let mut out = String::new();
        for h in hits {
            let e = &post.all[h.at];
            let f = &post.folders[e.folder];
            let n = self.held.mail.number(&e.head);
            let who = if f.role == chuck_mail::boxes::Role::Sent { format!("to {}", clip(&e.head.to, 90)) } else { clip(&e.head.from, 90) };
            out.push_str(&format!("#{n} {} · {who} · {} · {}\n", when::stamp(e.head.date), if e.head.subject.is_empty() { "(no subject)".into() } else { clip(&e.head.subject, 140) }, f.name));
            if f.role == chuck_mail::boxes::Role::Drafts { out.push_str("    (a draft: not sent)\n"); }
            if !h.line.is_empty() { out.push_str(&format!("    “{}”\n", h.line)); }
        }
        self.held.mail.post = Some(p);
        out
    }

    pub(crate) fn mail(&mut self, arg: &str, body: &str) -> Answer {
        let (verb, rest) = arg.split_once(char::is_whitespace).unwrap_or((arg, ""));
        let rest = rest.trim();
        let v = verb.to_lowercase();
        if matches!(v.as_str(), "write" | "reply" | "answer" | "compose" | "draft" | "send") && (!body.trim().is_empty() || v == "write") {
            return self.letter(rest, body);
        }
        let whole = if arg.is_empty() { body.trim().replace('\n', " ") } else { arg.to_string() };
        let file = |s: &str| s.to_lowercase().ends_with(".eml").then(|| chuck_sandbox::resolve(s, &self.root).unwrap_or_else(|| self.root.join(s)));
        if v == "save" {
            let (which, to) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            if numbers(which).is_some_and(|_| which.starts_with('#')) || which.to_lowercase().ends_with(".eml") {
                let named = file(which);
                return self.save_from(which, named, to.trim());
            }
        }
        if let Some(p) = file(&whole).filter(|p| p.is_file()) {
            let Some(t) = in_file(&p) else { return no(format!("{} can't be read", p.display())) };
            return (true, "read".into(), format!("MAIL {whole}\n{t}\n{DATA_MAIL}"));
        }
        if let Err(e) = self.post() { return no(e); }
        if let Some(all) = numbers(whole.strip_prefix("open ").unwrap_or(&whole)) {
            return self.open_mail(&all);
        }
        let words = whole.trim();
        let low = words.to_lowercase();
        let latest = low.trim_start_matches("latest").trim_start_matches("inbox").trim_start_matches("new").trim().trim_start_matches("in:inbox");
        let (some, all, about) = if latest.is_empty() || latest.parse::<usize>().is_ok() {
            let n = latest.parse::<usize>().unwrap_or(20).clamp(1, 100);
            let p = &self.held.mail.post.as_ref().expect("looked").1;
            (p.latest(n), !p.cut, String::new())
        } else {
            let q = match Query::parse(words, when::today()) { Ok(q) => q, Err(e) => return no(e) };
            let p = &self.held.mail.post.as_ref().expect("looked").1;
            let (v, all) = p.find(&q, 30, LOOK);
            (v, all && !p.cut, words.to_string())
        };
        let total = self.held.mail.post.as_ref().map_or(0, |p| p.1.all.len());
        if some.is_empty() {
            return (true, "nothing found".into(), format!("MAIL {about}\n[nothing among the {total} mails on this computer{}. All the words must be in it: try fewer, or part of one]",
                                                          if all { "" } else { " that there was time to look at" }));
        }
        let list = self.lines(&some);
        let rest = if all { String::new() } else { "\n[there is more: narrow it down with `from:`, `subject:`, more words, or `| past month`]".into() };
        let tail = if about.is_empty() { " (which ones the user has read isn't known here)" } else { "" };
        (true, many(some.len(), "mail"), format!("MAIL {}\n{list}[```mail #n``` opens one{tail}]{rest}\n{DATA_MAIL}", if about.is_empty() { format!("the latest of {total}") } else { about }))
    }

    fn open_mail(&mut self, all: &[usize]) -> Answer {
        let page = crate::lead::page_size(self.ctx.cfg.context_chars).max(12_000) / all.len().min(6);
        let (mut out, mut names) = (Vec::new(), Vec::new());
        let all = &all[..all.len().min(12)];
        self.held.mail.read.extend(all);
        for &n in all {
            let Some(at) = self.held.mail.at(n) else { return no(format!("there is no mail #{n}: ```mail <words>``` finds some and numbers them")) };
            let post = &self.held.mail.post.as_ref().expect("looked").1;
            let Some(raw) = post.raw(at) else {
                self.held.mail.post = None;
                return no(format!("mail #{n} was moved just now: ask for it again"));
            };
            let m = mime::parse(&raw);
            let talk: Vec<Hit> = post.talk(at).into_iter().map(|at| Hit { at, line: String::new() }).collect();
            let later: Vec<Key> = talk.iter().map(|h| &post.all[h.at].head).filter(|x| x.date > m.date).map(key).collect();
            let mut t = format!("MAIL #{n}\n{}", fit(&laid_out(&m, Some(&post.folders[post.all[at].folder].name)), page));
            if !m.files.is_empty() { t.push_str(&format!("\n[```mail save #{n} [folder]``` saves what is attached]")); }
            if !talk.is_empty() {
                let l = self.lines(&talk[talk.len().saturating_sub(12)..]);
                let later = later.iter().filter(|k| self.held.mail.shown.iter().position(|x| x == *k).is_some_and(|i| !self.held.mail.read.contains(&(i + 1)))).count();
                t.push_str(&format!("\n[The same conversation{}:]\n{}", match later { 0 => String::new(), 1 => ", ONE OF THEM LATER than this: read it before you act on this one".into(), k => format!(", {k} OF THEM LATER than this: read them before you act on this one") }, l.trim_end()));
            }
            names.push(clip(&m.subject, 80));
            out.push(t);
        }
        (true, names.join(" · "), format!("{}\n{DATA_MAIL}", out.join("\n\n")))
    }

    /// What is attached to a mail, put into a folder.
    fn save_from(&mut self, which: &str, file: Option<PathBuf>, to: &str) -> Answer {
        let m = match file {
            Some(f) => match std::fs::read(&f) { Ok(b) => mime::parse(&b), Err(e) => return no(format!("{}: {e}", f.display())) },
            None => {
                if let Err(e) = self.post() { return no(e); }
                let n = numbers(which).map_or(0, |v| v[0]);
                let post = &self.held.mail.post.as_ref().expect("looked").1;
                match self.held.mail.at(n).and_then(|at| post.raw(at)) { Some(r) => mime::parse(&r), None => return no(format!("there is no mail #{n}: ```mail <words>``` finds some and numbers them")) }
            }
        };
        if m.files.is_empty() {
            return no("nothing is attached to it");
        }
        // (the user's home is no place for it)
        let home = chuck_sandbox::jail::home();
        let to = if to.is_empty() && self.root == home { "Downloads".to_string() } else { to.to_string() };
        let mut out = Vec::new();
        for f in &m.files {
            let at = if to.is_empty() { f.name.clone() } else { format!("{}/{}", to.trim_end_matches('/'), f.name) };
            let p = match self.wanted(Want::Write(&at)) { Ok(Some(p)) => p, Ok(None) => return no(format!("{at} can't be written")), Err(e) => return no(e) };
            if let Err(e) = std::fs::write(&p, &f.bytes) { return no(format!("{p}: {e}")); }
            out.push(format!("{p} ({})", size(f.bytes.len())));
        }
        self.made_file();
        (true, m.files.iter().map(|f| f.name.as_str()).collect::<Vec<_>>().join(", "), format!("SAVED\n{}\n[```read``` or ```look``` shows what is in them. A program among them is not to be run unless the user says so]", out.join("\n")))
    }

    /// A mail, written: it opens in the user's mail program, for them to send.
    fn letter(&mut self, arg: &str, body: &str) -> Answer {
        const HOW: &str = "```mail write\nTo: <name <address>>\nSubject: <subject>\nReply to: #<n>   (when it answers a mail: then To and Subject aren't needed)\nAttach: <file>\n\n<the text>\n```";
        if self.ctx.cfg.access == Access::ReadOnly {
            return no("this is set to look only: give the user the text in your answer");
        }
        let (head, text) = fields(body, &["to", "cc", "bcc", "subject", "reply to", "in reply to", "answers", "attach", "attachment", "attachments", "attached", "quote", "from"]);
        let get = |k: &[&str]| head.iter().filter(|(n, _)| k.contains(&n.as_str())).map(|(_, v)| *v).filter(|v| !v.is_empty()).collect::<Vec<_>>();
        if text.trim().is_empty() {
            return no(format!("nothing to write. {HOW}"));
        }
        let mut l = Letter { to: get(&["to"]).iter().flat_map(|v| people(v)).collect(), cc: get(&["cc"]).iter().flat_map(|v| people(v)).collect(), bcc: get(&["bcc"]).iter().flat_map(|v| people(v)).collect(),
                             subject: get(&["subject"]).join(" "), text: text.to_string(), ..Letter::default() };
        let mut notes = Vec::new();
        if let Some(n) = get(&["reply to", "in reply to", "answers"]).first().copied().or(Some(arg).filter(|a| a.starts_with('#'))).and_then(numbers).map(|v| v[0]) {
            if let Err(e) = self.post() { return no(e); }
            let post = &self.held.mail.post.as_ref().expect("looked").1;
            let Some((at, m)) = self.held.mail.at(n).and_then(|at| Some((at, mime::parse(&post.raw(at)?)))) else { return no(format!("there is no mail #{n} to answer")) };
            let own = post.folders[post.all[at].folder].role == chuck_mail::boxes::Role::Sent;
            if l.to.is_empty() {
                l.to = people(if own { &m.to } else if m.reply_to.is_empty() { &m.from } else { &m.reply_to });
            }
            if l.subject.is_empty() {
                let bare = m.subject.trim();
                l.subject = if ["re:", "aw:", "antw:", "sv:"].iter().any(|p| bare.to_lowercase().starts_with(p)) { bare.into() } else { format!("Re: {bare}") };
            }
            l.answers = m.answers.iter().rev().take(9).rev().cloned().chain([m.id.clone()]).collect();
            if !get(&["quote"]).iter().any(|q| matches!(q.to_lowercase().as_str(), "no" | "off" | "none")) {
                l.text = format!("{}\n\n{}, {}:\n{}", l.text.trim_end(), m.from, when::stamp(m.date), clip(m.text.trim(), 20_000).lines().map(|x| if x.starts_with('>') { format!(">{x}") } else { format!("> {x}").trim_end().to_string() }).collect::<Vec<_>>().join("\n"));
            }
            let later: Vec<Hit> = post.talk(at).into_iter().filter(|i| post.all[*i].head.date > m.date).map(|at| Hit { at, line: String::new() }).collect();
            if !later.is_empty() {
                let told = self.lines(&later);
                let unread: Vec<&str> = told.lines().filter(|x| x.split_whitespace().next().and_then(|n| n[1..].parse().ok()).is_some_and(|n: usize| !self.held.mail.read.contains(&n))).collect();
                if !unread.is_empty() {
                    notes.push(format!("LATER in the same conversation, and you haven't read it:\n{}\nRead it; if it changes the answer, write it again.", unread.join("\n")));
                }
            }
        }
        if l.to.is_empty() {
            return no(format!("nobody to send it to. {HOW}"));
        }
        if let Some(x) = l.to.iter().chain(&l.cc).chain(&l.bcc).find(|x| !reachable(x)).cloned() {
            // the address is in the mail there is, more often than not
            let known = if self.post().is_ok() { self.known(&x) } else { Vec::new() };
            return no(format!("`{x}` is no address. {}", if known.is_empty() { "Don't guess one: ask the user".to_string() } else { format!("In their mail there is: {}", known.join(", ")) }));
        }
        // (said once: "you wrote Friday the 9th, that's a Saturday" is a mail too)
        if let Some(w) = crate::facts::weekdays(&format!("{}\n{text}", l.subject), "").filter(|w| self.held.mail.days_told != *w) {
            self.held.mail.days_told = w.clone();
            return no(format!("[the draft wasn't opened: {w}. Then write it again (as it is, if that is what it should say)]"));
        }
        let mut total = 0;
        for f in get(&["attach", "attachment", "attachments", "attached"]) {
            // (a comma can be part of a name)
            let whole = chuck_sandbox::resolve(f, &self.root).unwrap_or_else(|| self.root.join(f)).is_file();
            for f in if whole { vec![f] } else { f.split([',', ';']).map(str::trim).filter(|x| !x.is_empty()).collect() } {
                let p = match self.wanted(Want::Give(f, "your mail program")) { Ok(Some(p)) => PathBuf::from(p), Ok(None) => continue, Err(e) => return no(e) };
                let b = match std::fs::read(&p) { Ok(b) => b, Err(e) => return no(format!("can't attach {}: {e}", p.display())) };
                total += b.len();
                l.files.push((p.file_name().unwrap_or_default().to_string_lossy().into_owned(), b));
            }
        }
        if total > MOST {
            return no(format!("{} is more than mail takes (about 25 MB): make it smaller, or tell the user to share it another way", size(total)));
        }
        let about = format!("To: {}\nSubject: {}{}{}", l.to.iter().chain(&l.cc).cloned().collect::<Vec<_>>().join(", "), l.subject,
                            if l.files.is_empty() { String::new() } else { format!("\nAttached: {}", l.files.iter().map(|f| format!("{} ({})", f.0, size(f.1.len()))).collect::<Vec<_>>().join(", ")) },
                            if l.text.len() > text.len() { "\nUnder it: the mail it answers" } else { "" });
        let notes = if notes.is_empty() { String::new() } else { format!("\n[{}]", notes.join(" ")) };
        match self.open_draft(&l) {
            Ok(program) => {
                self.made_file();
                (true, format!("{}: {}", l.to.iter().map(|x| x.split('<').next().unwrap_or(x).trim().trim_matches('"')).map(|n| if n.is_empty() { address(&l.to[0]) } else { n.into() }).collect::<Vec<_>>().join(", "), clip(&l.subject, 100)),
                 format!("DRAFT open in {program}\n{about}\n[Nothing was sent. The user reads it there and sends it (or changes it): say so, and give them the text in your answer too]{notes}"))
            }
            Err(e) => no(format!("[the draft wasn't opened: {e}. Give the user the whole text in your answer, with who it goes to and the subject]{notes}")),
        }
    }

    /// People in the mail there is whose name or address has this in it.
    fn known(&self, name: &str) -> Vec<String> {
        let w = chuck_mail::boxes::plain(name.split('<').next().unwrap_or(name).trim());
        let Some((_, p)) = &self.held.mail.post else { return vec![] };
        let mut out: Vec<String> = Vec::new();
        if w.len() < 2 { return out; }
        for who in p.all.iter().flat_map(|e| [people(&e.head.from), people(&e.head.to)].concat()) {
            if out.len() < 6 && reachable(&who) && w.split_whitespace().all(|x| chuck_mail::boxes::plain(&who).contains(x)) && !out.iter().any(|o| address(o) == address(&who)) {
                out.push(who);
            }
        }
        out
    }

    /// The letter, opened in the user's mail program. -> its name
    fn open_draft(&self, l: &Letter) -> Result<String, String> {
        if !desktop() {
            return Err("there is no desktop here to open it on".into());
        }
        let home = chuck_sandbox::jail::home();
        let theirs = self.default_for("x-scheme-handler/mailto");
        let low = theirs.to_lowercase();
        let browser = ["firefox", "chrom", "brave", "opera", "vivaldi", "browser", "epiphany", "librewolf"].iter().any(|b| low.contains(b));
        let flies = low.contains("thunderbird") || low.contains("betterbird");
        if flies || low.is_empty() || browser && self.held.mail.post.as_ref().is_some_and(|p| p.1.programs().contains(&"Thunderbird")) {
            if let Some(b) = bird(&home, &theirs) {
                let p = put(b.drafts.as_ref(), &file_name(&l.subject, "eml"), &l.eml())?;
                self.window(&b.open.replace("{}", &p.to_string_lossy().replace('\'', r"'\''")))?;
                return Ok(b.name.into());
            }
        }
        if low.is_empty() {
            return Err("no mail program is set up on this computer".into());
        }
        // (Windows knows whose business a letter is; a link has no room for files, and a very long one isn't taken)
        #[cfg(windows)]
        {
            let link = l.link();
            if link.len() > 1900 {
                return Err("the text is too long to be handed to the mail program here".into());
            }
            return if crate::apps::browse(&link) { Ok("their mail program".into()) } else { Err("the mail program couldn't be opened".into()) };
        }
        // (a link has no room for files: they are named)
        #[cfg(unix)]
        if installed("xdg-email").is_none() {
            return Err("xdg-email isn't installed".into());
        }
        #[cfg(unix)]
        let q = |s: &str| format!("'{}'", s.replace('\'', r"'\''"));
        #[cfg(unix)]
        let mut cmd = format!("setsid -f xdg-email --utf8 {}", q(&l.link()));
        #[cfg(unix)]
        {
            if !l.files.is_empty() {
                let dir = chuck_store::ledger::data_dir().join("drafts");
                let mut args = String::new();
                for (n, b) in &l.files { args.push_str(&format!(" --attach {}", q(&put(Some(&dir), n, b)?.to_string_lossy()))); }
                cmd = format!("setsid -f xdg-email --utf8 --subject {} --body {}{}{args} {}", q(&l.subject), q(&l.text), l.cc.iter().map(|c| format!(" --cc {}", q(&address(c)))).collect::<String>(),
                              l.to.iter().map(|t| q(&address(t))).collect::<Vec<_>>().join(" "));
            }
            let (exit, said) = self.shell(&cmd);
            if exit != 0 { return Err(clip(said.trim(), 300)); }
            Ok(theirs.trim_end_matches(".desktop").rsplit('.').next().unwrap_or("their mail program").to_string())
        }
    }

    fn shell(&self, cmd: &str) -> (i32, String) {
        let mut o = chuck_tools::RunOpts::new(&self.root);
        o.timeout = Duration::from_secs(20);
        o.stop = Some(self.ctx.stop.clone());
        let r = chuck_tools::bash(cmd, o);
        (r.exit, r.output)
    }

    /// The program the user has for a kind of thing (`thunderbird.desktop`; "" if none is said).
    fn default_for(&self, kind: &str) -> String {
        let desktop = |s: &str| s.trim().split(';').next().map(str::trim).filter(|l| l.ends_with(".desktop") && !l.contains(' ')).map(String::from);
        let (exit, said) = self.shell(&format!("xdg-mime query default {kind} 2>/dev/null"));
        if let Some(d) = said.lines().last().and_then(desktop).filter(|_| exit == 0) {
            return d;
        }
        // (xdg-utils aren't here: as they would find it)
        let home = chuck_sandbox::jail::home();
        [home.join(".config/mimeapps.list"), home.join(".local/share/applications/mimeapps.list"), "/etc/xdg/mimeapps.list".into(), "/usr/share/applications/mimeapps.list".into()].iter()
            .filter_map(|p| std::fs::read_to_string(p).ok())
            .find_map(|t| t.lines().find_map(|l| l.strip_prefix(kind)?.trim_start().strip_prefix('=').and_then(desktop))).unwrap_or_default()
    }

    /// Opens a program for the user, which stays.
    fn window(&self, cmd: &str) -> Result<(), String> {
        let (exit, said) = self.shell(&crate::apps::stays(cmd));
        if exit == 0 { Ok(()) } else { Err(clip(said.trim(), 300)) }
    }

    pub(crate) fn calendar(&mut self, arg: &str, body: &str) -> Answer {
        let today = when::today();
        let (verb, rest) = arg.split_once(char::is_whitespace).unwrap_or((arg, ""));
        if matches!(verb.to_lowercase().as_str(), "add" | "new" | "create") && !(rest.trim().is_empty() && body.trim().is_empty()) {
            return self.appointment(rest.trim(), body);
        }
        if let Err(e) = self.may_read_mail("read your mail and calendar") { return no(e); }
        let (all, count) = days::all(&chuck_sandbox::jail::home());
        if count == 0 {
            return no("[no calendar program keeps a calendar on this computer (looked for Thunderbird, GNOME Calendar and Evolution, KOrganizer, khal). If the user keeps it on a website, \
                ```browse <its address> show``` opens it for them to sign in, and then you can read it there]");
        }
        // is there room at these times?
        let asked: Vec<&str> = [arg].into_iter().chain(body.lines()).map(|l| l.trim().trim_start_matches(['-', '*', '•']).trim()).filter(|l| !l.is_empty()).collect();
        let slots: Option<Vec<_>> = asked.iter().map(|l| slot(l, today).filter(|s| !s.2 || asked.len() > 1).map(|s| (*l, s))).collect();
        if let Some(slots) = slots.filter(|s| !s.is_empty()) {
            let mut out = String::new();
            let mut free = 0;
            for (_, (a, b, whole)) in &slots {
                let near = cal::between(&all, a.date(), b.date());
                let hits: Vec<&cal::Entry> = near.iter().filter(|e| e.start < *b && e.end > *a || e.start == e.end && e.start >= *a && e.start < *b).collect();
                let (days, busy): (Vec<&cal::Entry>, Vec<&cal::Entry>) = hits.into_iter().partition(|e| e.all_day);
                let clock = |t: jiff::civil::DateTime| format!("{:02}:{:02}", t.hour(), t.minute());
                let name = |e: &cal::Entry| format!("{} {}-{}", e.title, clock(e.start), clock(e.end));
                let time = if *whole { when::day(a.date()) } else { format!("{} {}-{}", when::day(a.date()), clock(*a), clock(*b)) };
                out.push_str(&format!("{time}: {}", if busy.is_empty() { free += 1; "FREE".to_string() } else { format!("TAKEN by {}", busy.iter().map(|e| name(e)).collect::<Vec<_>>().join(", ")) }));
                let of_day = |e: &&cal::Entry| !e.all_day && e.start.date() == a.date();
                if !*whole {
                    if let Some(e) = near.iter().filter(of_day).filter(|e| e.end <= *a).max_by_key(|e| e.end) { out.push_str(&format!("; before it {}", name(e))); }
                    if let Some(e) = near.iter().filter(of_day).filter(|e| e.start >= *b).min_by_key(|e| e.start) { out.push_str(&format!("; after it {}", name(e))); }
                }
                if !days.is_empty() { out.push_str(&format!("; that day: {}", days.iter().map(|e| e.title.as_str()).collect::<Vec<_>>().join(", "))); }
                out.push('\n');
            }
            return (true, format!("{free} of {} free", slots.len()), format!("CALENDAR\n{out}{DATA_MAIL}"));
        }
        let said = if arg.is_empty() { body.trim() } else { arg };
        let (words, days) = match said.rsplit_once('|') { Some((w, d)) => (w.trim(), d.trim()), None if when::stretch(said, today).is_some() => ("", said), None => (said, "") };
        let (from, to) = if days.is_empty() && !words.is_empty() { (today - jiff::Span::new().days(365), today + jiff::Span::new().days(400)) } else {
            match when::stretch(days, today) { Some(d) => d, None => return no(format!("`{days}` is no stretch of days: say `next week`, `january`, `2027-01-07..2027-01-15`")) }
        };
        let mut found = cal::between(&all, from, to);
        if !words.is_empty() {
            let w = chuck_mail::boxes::plain(words);
            found.retain(|e| { let t = chuck_mail::boxes::plain(&format!("{} {} {}", e.title, e.place, e.notes)); w.split_whitespace().all(|w| t.contains(w)) });
            // what comes again and again: the next few times
            let mut times: std::collections::HashMap<String, usize> = Default::default();
            found.retain(|e| !e.again || e.start.date() >= today && { let n = times.entry(e.title.clone()).or_default(); *n += 1; *n <= 5 });
        }
        let span = format!("{} to {}", when::day(from), when::day(to));
        if found.is_empty() {
            return (true, "nothing".into(), format!("CALENDAR {span}\n[nothing{}]", if words.is_empty() { String::new() } else { format!(" with `{words}`") }));
        }
        let mut told = cal::told(&found, from, to);
        for e in found.iter().filter(|e| !e.notes.trim().is_empty()).take(12) {
            let note = format!("  {}: {}\n", e.title, clip(&e.notes.replace('\n', " "), 300));
            if !told.contains(&note) { told.push_str(&note); }
        }
        (true, many(found.len(), "appointment"), format!("CALENDAR {span} (today is {}; ↻ comes again)\n{}\n{DATA_MAIL}", when::day(today), fit(told.trim_end(), crate::lead::page_size(self.ctx.cfg.context_chars).max(12_000))))
    }

    /// An appointment, opened in the user's calendar for them to keep.
    fn appointment(&mut self, arg: &str, body: &str) -> Answer {
        const HOW: &str = "```calendar add\nTitle: <what>\nWhen: 2027-01-15 09:00-11:00   (or only days)\nPlace: <where>\nRepeat: every week until 2027-06-30\nRemind: 1 hour\nNotes: <more>\n```";
        if self.ctx.cfg.access == Access::ReadOnly {
            return no("this is set to look only: tell the user what you would add");
        }
        let today = when::today();
        let whole = if arg.is_empty() { body.to_string() } else { format!("{arg}\n{body}") };
        let known = ["title", "what", "subject", "when", "date", "time", "place", "where", "location", "repeat", "repeats", "remind", "reminder", "notes", "note", "description"];
        let (mut head, mut rest) = fields(&whole, &known);
        // (its name may stand alone on the first line)
        let mut first = "";
        if head.is_empty() {
            let (a, b) = rest.split_once('\n').unwrap_or((rest, ""));
            first = a.trim();
            (head, rest) = fields(b, &known);
        }
        let get = |k: &[&str]| head.iter().filter(|(n, _)| k.contains(&n.as_str())).map(|(_, v)| *v).filter(|v| !v.is_empty()).collect::<Vec<_>>().join(" ");
        let title = Some(get(&["title", "what", "subject"])).filter(|t| !t.is_empty()).unwrap_or(first.into());
        let said = get(&["when", "date", "time"]);
        if title.is_empty() || said.is_empty() {
            return no(format!("an appointment has a title and a time. {HOW}"));
        }
        let Some((from, to, whole_days)) = slot(&said, today) else { return no(format!("`{said}` is no time I can read. {HOW}")) };
        let rule = match get(&["repeat", "repeats"]) { r if r.is_empty() || matches!(r.to_lowercase().as_str(), "no" | "never" | "none") => None, r => match again(&r, today) {
            Some(x) => Some(x),
            None => return no(format!("`{r}`: say `every week`, `every 2 weeks`, `monthly until 2027-06-30`")),
        } };
        let remind = Some(get(&["remind", "reminder"])).filter(|r| !r.is_empty()).and_then(|r| {
            let n: i64 = r.chars().filter(char::is_ascii_digit).collect::<String>().parse().ok()?;
            Some(n * if r.contains('d') { 1440 } else if r.contains('h') { 60 } else { 1 })
        });
        let a = Appointment { title: title.clone(), from, to, whole_days, place: get(&["place", "where", "location"]), notes: [get(&["notes", "note", "description"]), rest.to_string()].join("\n").trim().to_string(), again: rule, remind };
        let time = if whole_days { let last = to.date().yesterday().unwrap_or(to.date()); if last > from.date() { format!("{} to {}", when::day(from.date()), when::day(last)) } else { format!("{}, all day", when::day(from.date())) } }
                   else { format!("{} {:02}:{:02}-{:02}:{:02}{}", when::day(from.date()), from.hour(), from.minute(), to.hour(), to.minute(), if to.date() > from.date() { format!(" ({})", when::day(to.date())) } else { String::new() }) };
        let past = if to < jiff::ZonedDateTime::now().datetime() { "\n[That time is in the PAST: is it right?]" } else { "" };
        let open = || -> Result<String, String> {
            if !desktop() {
                return Err("there is no desktop here to open it on".into());
            }
            let home = chuck_sandbox::jail::home();
            let theirs = self.default_for("text/calendar");
            let has = chuck_mail::boxes::folders(&home).iter().any(|f| f.program == "Thunderbird");
            let name = file_name(&title, "ics");
            match bird(&home, &theirs).filter(|_| theirs.to_lowercase().contains("bird") || theirs.is_empty() && has) {
                Some(b) => {
                    let p = put(b.drafts.as_ref(), &name, a.ics().as_bytes())?;
                    self.window(&b.open.replace("{}", &p.to_string_lossy().replace('\'', r"'\''")))?;
                    Ok(b.name.into())
                }
                None if theirs.is_empty() => Err("no calendar program is set up on this computer".into()),
                None => {
                    let p = put(None, &name, a.ics().as_bytes())?;
                    self.window(&format!("xdg-open '{}'", p.to_string_lossy().replace('\'', r"'\''")))?;
                    Ok(theirs.trim_end_matches(".desktop").rsplit('.').next().unwrap_or("their calendar").to_string())
                }
            }
        };
        match open() {
            Ok(program) => {
                self.made_file();
                (true, format!("{title}: {time}"), format!("APPOINTMENT open in {program}: {title}, {time}\n[It is in the calendar once the user has gone through the import there (or saved it): say so]{past}"))
            }
            Err(e) => no(format!("[the appointment wasn't opened: {e}. Tell the user what to put in: {title}, {time}]")),
        }
    }
}
