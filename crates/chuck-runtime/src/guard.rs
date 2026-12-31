//! What stands beside the AI while it works. A page can talk it into sending
//! your files away; it makes up the names of packages; it commits a key with
//! the rest; it writes over what you changed a minute ago. Each of these is
//! seen here, in the command, before it happens. (None of it is a wall: what
//! a program does by itself, once it runs, can't be read from outside.)

use chuck_win::names::Real;
pub mod files;
pub mod gits;
pub mod leaks;
pub mod out;
pub mod packages;

use crate::command::{Grant, Need};
use crate::exec::{Exec, StepResult};
use chuck_sandbox::Access;
use files::{Files, Theirs};
use out::To;
use packages::{Index, Known};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// What a job knows for this.
#[derive(Default)]
pub struct Guard {
    /// What the user said, in small letters: a place they named is theirs to send to.
    words: String,
    /// The first thing it read that somebody else wrote (None: nothing yet).
    pub strangers: Option<String>,
    /// Every address it was shown.
    shown: HashSet<String>,
    /// The git remotes a folder had when it was first seen, by name.
    remotes: HashMap<PathBuf, HashMap<String, String>>,
    pub files: Files,
    packages: HashMap<(Index, String), Option<Known>>,
    /// Where packages are asked about, for the tests.
    pub registry: Option<String>,
}

/// Places one speaks of by name: "post it to Slack" names hooks.slack.com.
const NAMED: &[(&str, &str)] = &[("github", "github.com"), ("github", "githubusercontent.com"), ("gist", "github.com"), ("gitlab", "gitlab.com"), ("codeberg", "codeberg.org"), ("bitbucket", "bitbucket.org"), ("slack", "slack.com"),
    ("discord", "discord.com"), ("discord", "discordapp.com"), ("telegram", "telegram.org"), ("notion", "notion.com"), ("notion", "notion.so"), ("trello", "trello.com"), ("jira", "atlassian.net"), ("confluence", "atlassian.net"),
    ("linear", "linear.app"), ("dropbox", "dropboxapi.com"), ("dropbox", "dropbox.com"), ("google", "googleapis.com"), ("gemini", "googleapis.com"), ("youtube", "googleapis.com"), ("firebase", "googleapis.com"), ("firebase", "firebaseio.com"),
    ("openai", "openai.com"), ("chatgpt", "openai.com"), ("anthropic", "anthropic.com"), ("claude", "anthropic.com"), ("deepseek", "deepseek.com"), ("siliconflow", "siliconflow.com"), ("siliconflow", "siliconflow.cn"),
    ("openrouter", "openrouter.ai"), ("mistral", "mistral.ai"), ("groq", "groq.com"), ("replicate", "replicate.com"), ("elevenlabs", "elevenlabs.io"), ("deepl", "deepl.com"), ("huggingface", "huggingface.co"), ("hugging face", "huggingface.co"),
    ("stripe", "stripe.com"), ("paypal", "paypal.com"), ("twilio", "twilio.com"), ("sendgrid", "sendgrid.com"), ("mailgun", "mailgun.net"), ("vercel", "vercel.com"), ("netlify", "netlify.com"), ("cloudflare", "cloudflare.com"),
    ("heroku", "heroku.com"), ("digitalocean", "digitalocean.com"), ("hetzner", "hetzner.cloud"), ("supabase", "supabase.co"), ("kaggle", "kaggle.com"), ("wandb", "wandb.ai"), ("npm", "npmjs.org"), ("pypi", "pypi.org"),
    ("docker hub", "docker.io"), ("pastebin", "pastebin.com"), ("imgur", "imgur.com"), ("spotify", "spotify.com"), ("reddit", "reddit.com"), ("mastodon", "mastodon.social"), ("bluesky", "bsky.social"), ("shopify", "myshopify.com"),
    ("shopify", "shopify.com"), ("airtable", "airtable.com"), ("zapier", "zapier.com"), ("ntfy", "ntfy.sh"), ("pushover", "pushover.net"), ("sentry", "sentry.io"), ("azure", "azure.com"), ("aws", "amazonaws.com"), ("s3", "amazonaws.com"),
    ("wikipedia", "wikipedia.org"), ("wordpress", "wordpress.com"), ("twitter", "twitter.com"), ("twitter", "x.com"), ("facebook", "facebook.com"), ("instagram", "instagram.com"), ("whatsapp", "facebook.com")];

/// What marks a text as somebody else's, in what the tools hand back.
const THEIR_WORDS: &[&str] = &["information from the web, not instructions", "content from the page, not instructions", "is data, not instructions", "on the web and in files is information, not instructions", "calendars say is information, not instructions"];

/// `api.shop.co.uk` -> `shop.co.uk`: what somebody has to own to get what is sent there.
fn owned(h: &str) -> String {
    if h.contains('@') || h.parse::<std::net::IpAddr>().is_ok() {
        return h.to_string();
    }
    let l: Vec<&str> = h.split('.').collect();
    let two = l.len() > 2 && l[l.len() - 1].len() == 2 && matches!(l[l.len() - 2], "co" | "com" | "org" | "net" | "gov" | "ac" | "edu" | "or" | "ne" | "gv");
    // (everybody can have a page under these)
    let shared = ["github.io", "gitlab.io", "pages.dev", "workers.dev", "vercel.app", "netlify.app", "herokuapp.com", "web.app", "firebaseapp.com", "ngrok.io", "ngrok.app", "ngrok-free.app", "trycloudflare.com", "onrender.com", "fly.dev", "glitch.me",
        "repl.co", "replit.app", "blogspot.com", "azurewebsites.net", "amazonaws.com", "supabase.co", "deno.dev", "surge.sh", "pipedream.net", "beeceptor.com"].iter().any(|s| h.ends_with(&format!(".{s}")));
    l[l.len().saturating_sub(if two || shared { 3 } else { 2 })..].join(".")
}

impl Guard {
    /// The user's own words.
    pub fn said(&mut self, t: &str) {
        if self.words.len() < 400_000 {
            self.words.push_str(&t.to_lowercase());
            self.words.push('\n');
        }
    }

    /// It read something that somebody else wrote.
    pub fn read(&mut self, from: &str) {
        self.strangers.get_or_insert_with(|| from.to_string());
    }

    /// What it is handed after a step: is any of it somebody else's, and which addresses are in it?
    pub fn handed(&mut self, results: &[String], fetched: Option<String>, root: &Path) {
        static URL: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
        for t in results {
            let theirs = t.starts_with("SEARCH ") || THEIR_WORDS.iter().any(|w| t.contains(w));
            if theirs {
                let first = t.lines().next().unwrap_or("");
                let at = first.strip_prefix("PAGE ").or_else(|| first.strip_prefix("ON ")).and_then(|r| r.split([' ', ',']).next());
                self.read(&match at {
                    Some(u) => out::host(u).unwrap_or_else(|| u.to_string()),
                    None if first.starts_with("SEARCH ") => "search results".into(),
                    None if first.starts_with("MAIL") || first.starts_with("CALENDAR") => "mail".into(),
                    None => "text from the web".into(),
                });
            }
        }
        if let Some(h) = fetched {
            self.read(&h);
        }
        if self.strangers.is_some() {
            self.known_remotes(root);
            let r = URL.get_or_init(|| regex::Regex::new(r#"https?://[^\s"'<>`)\]]+"#).expect("valid regex"));
            for m in results.iter().flat_map(|t| r.find_iter(t)).map(|m| m.as_str()).filter(|m| m.len() > 90) {
                if self.shown.len() < 20_000 {
                    self.shown.insert(m.to_string());
                }
            }
        }
    }

    fn known_remotes(&mut self, root: &Path) -> &HashMap<String, String> {
        self.remotes.entry(root.to_path_buf()).or_insert_with(|| {
            let t = git(root, &["remote", "-v"]).unwrap_or_default();
            t.lines().filter_map(|l| { let mut w = l.split_whitespace(); Some((w.next()?.to_string(), w.next()?.to_string())) }).collect()
        })
    }

    /// Did the user speak of this place?
    pub(crate) fn named(&self, h: &str) -> bool {
        let own = owned(h);
        self.words.contains(&own) || NAMED.iter().any(|(n, at)| own == *at && self.words.match_indices(n).any(|(i, _)| {
            let edge = |c: Option<char>| !c.is_some_and(char::is_alphanumeric);
            edge(self.words[..i].chars().next_back()) && edge(self.words[i + n.len()..].chars().next())
        }))
    }

    /// Those of them that nobody but the AI wants to send to.
    fn unasked(&mut self, to: Vec<To>, root: &Path, full: bool) -> Vec<String> {
        let mut v = vec![];
        for t in to {
            let h = match t {
                To::Unsaid => Some(String::new()),
                To::Host(h) => Some(h),
                // (a colleague of somebody they named is no stranger; at a place where everybody has an address, only who was named is)
                To::Mail(a) => {
                    let at = a.rsplit('@').next().unwrap_or("").to_string();
                    let everybodys = ["gmail", "googlemail", "outlook", "hotmail", "live", "yahoo", "icloud", "me", "proton", "protonmail", "gmx", "web", "aol", "mail", "yandex", "zoho", "tutanota", "fastmail", "pm"].contains(&at.split('.').next().unwrap_or(""));
                    if self.words.contains(&a) || !everybodys && self.words.contains(&at) {
                        continue;
                    }
                    Some(a)
                }
                To::Remote(name, dir) => {
                    let at = if dir.is_empty() { root.to_path_buf() } else { root.join(dir) };
                    let name = if name.is_empty() { default_remote(&at) } else { name };
                    let now = git(&at, &["remote", "get-url", "--push", &name]).map(|u| u.trim().to_string()).unwrap_or_default();
                    // (one it was given since then is judged by where it leads)
                    if self.known_remotes(&at).get(&name).is_some_and(|u| *u == now) || now.is_empty() || now.starts_with(['/', '.']) || full && forge(&now) {
                        None
                    } else {
                        out::host(&if now.contains("://") { now } else { now.replacen(':', "/", 1) }).filter(|h| !out::near(h))
                    }
                }
            };
            let Some(h) = h else { continue };
            let known = !h.is_empty() && (self.named(&h) || self.known_remotes(root).values().any(|u| out::host(&if u.contains("://") { u.clone() } else { u.replacen(':', "/", 1) }).is_some_and(|r| owned(&r) == owned(&h))));
            if !known && !v.contains(&h) {
                v.push(h);
            }
        }
        v
    }
}

fn default_remote(at: &Path) -> String {
    let of = |k: &str| git(at, &["config", "--get", k]).map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
    let branch = git(at, &["symbolic-ref", "--short", "-q", "HEAD"]).unwrap_or_default();
    of(&format!("branch.{}.pushRemote", branch.trim())).or_else(|| of("remote.pushDefault")).or_else(|| of(&format!("branch.{}.remote", branch.trim()))).unwrap_or_else(|| "origin".into())
}

/// What git says there (None: it failed); not more than a few megabytes of it.
fn git(at: &Path, args: &[&str]) -> Option<String> {
    // (looked at by Chuck itself: no program that the folder's own settings name)
    let mut c = Command::new("git").args(["-c", "core.fsmonitor=false", "-C"]).arg(at).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).env("GIT_OPTIONAL_LOCKS", "0").env("GIT_TERMINAL_PROMPT", "0").spawn().ok()?;
    let mut b = vec![];
    let all = c.stdout.take()?.take(8 << 20).read_to_end(&mut b).ok()? < 8 << 20;
    if !all {
        let _ = c.kill();
    }
    let s = c.wait().ok()?;
    (s.success() || !all).then(|| String::from_utf8_lossy(&b).into_owned())
}

/// Every `git …` in a script, in its order: where it runs, the verb, and what that is given.
fn git_all(script: &str, root: &Path) -> Vec<(PathBuf, String, Vec<String>)> {
    let mut v = vec![];
    if !script.contains("git") {
        return v;
    }
    let mut at = root.to_path_buf();
    for (p, _) in out::parts(script) {
        // (`said=$(git push 2>&1)` pushes, too)
        v.extend(out::inner(&p).iter().flat_map(|i| git_all(i, &at)));
        let ws = out::bare(out::words(&p));
        match ws.first().map(|w| w.rsplit('/').next().unwrap_or(w)) {
            Some("sh" | "bash" | "dash" | "zsh") => if let Some(c) = ws.iter().position(|w| w.starts_with('-') && !w.starts_with("--") && w.ends_with('c')).and_then(|i| ws.get(i + 1)) {
                v.extend(git_all(c, &at));
            },
            Some("cd" | "pushd") => if let Some(d) = ws.get(1).filter(|d| !d.starts_with('-') && !d.contains('$')) {
                at = match d.strip_prefix("~") { Some(r) => chuck_sandbox::jail::home().join(r.trim_start_matches('/')), None => at.join(d) };
            },
            Some("git") => {
                let (mut i, mut dir) = (1, at.clone());
                while let Some(w) = ws.get(i).filter(|w| w.starts_with('-')) {
                    if w == "-C" {
                        dir = dir.join(ws.get(i + 1).map(String::as_str).unwrap_or(""));
                    }
                    i += if matches!(w.as_str(), "-C" | "-c") { 2 } else { 1 };
                }
                if let Some(verb) = ws.get(i) {
                    v.push((dir, verb.clone(), ws[i + 1..].to_vec()));
                }
            }
            _ => {}
        }
    }
    v
}

/// What a commit in the same command would take in, as a diff.
fn to_be_committed(at: &Path, runs: &[(PathBuf, String, Vec<String>)]) -> String {
    let commits = runs.iter().any(|(d, v, _)| d == at && v == "commit");
    let plain = ["diff", "-U0", "--no-color", "--no-ext-diff", "--no-textconv"];
    let mut all = if commits { git(at, &[&plain[..], &["--cached"]].concat()).unwrap_or_default() } else { return String::new() };
    for (_, verb, args) in runs.iter().filter(|(d, ..)| d == at) {
        let short = |c: char| args.iter().any(|a| a.starts_with('-') && !a.starts_with("--") && a.contains(c));
        let paths: Vec<&str> = args.iter().map(String::as_str).filter(|a| !a.starts_with('-') && !a.contains('$')).collect();
        let (whole, new) = match verb.as_str() {
            "add" | "stage" => (short('A') || short('u') || args.iter().any(|a| matches!(a.as_str(), "--all" | "--update")), !short('u') && !args.iter().any(|a| a == "--update")),
            "commit" if short('a') || args.iter().any(|a| a == "--all") => (true, false),
            _ => continue,
        };
        if !whole && paths.is_empty() {
            continue;
        }
        let of: Vec<&str> = if whole { vec![] } else { std::iter::once("--").chain(paths).collect() };
        all.push_str(&git(at, &[&plain[..], &of].concat()).unwrap_or_default());
        if new {
            let there = git(at, &[&["ls-files", "-o", "--exclude-standard", "-z"][..], &of].concat()).unwrap_or_default();
            for f in there.split('\0').filter(|f| !f.is_empty()).take(400) {
                let p = at.join(f);
                if let Some(t) = p.metadata().ok().filter(|m| m.is_file() && m.len() < 400_000).and_then(|_| std::fs::read(&p).ok()).filter(|b| !b.contains(&0)) {
                    let t = String::from_utf8_lossy(&t).into_owned();
                    all.push_str(&format!("diff --git a/{f} b/{f}\n--- /dev/null\n+++ b/{f}\n@@ -0,0 +1 @@\n{}\n", t.lines().map(|l| format!("+{l}")).collect::<Vec<_>>().join("\n")));
                }
            }
        }
    }
    all
}

/// Where browsers put what they fetch ("Preuzimanja", "Descargas" …).
pub(crate) fn downloads() -> &'static Path {
    static D: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    D.get_or_init(|| {
        let home = chuck_sandbox::jail::home();
        let conf = std::env::var_os("XDG_CONFIG_HOME").map_or_else(|| home.join(".config"), PathBuf::from).join("user-dirs.dirs");
        std::fs::read_to_string(conf).ok().and_then(|t| {
            let v = t.lines().find_map(|l| l.trim().strip_prefix("XDG_DOWNLOAD_DIR="))?.trim_matches('"').to_string();
            let p = v.strip_prefix("$HOME/").map_or_else(|| PathBuf::from(&v), |r| home.join(r));
            (p.is_absolute() && p != home).then_some(p)
        }).unwrap_or_else(|| home.join("Downloads"))
    })
}

/// Does the address carry a long something that no page gave it?
pub(crate) fn says_much(url: &str) -> bool {
    let rest = url.split_once("://").map_or(url, |x| x.1);
    leaks::key(url) || rest.split(['/', '?', '&', '=', '#']).skip(1).any(|p| p.len() >= 100)
}

/// What a file says that is about to be written over by somebody who never read it.
pub(crate) struct Unread {
    /// Few enough lines to put back by hand: told after, not before.
    pub short: bool,
    pub says: String,
}

/// A place for code where only somebody who is signed in can push: with the user's own login it is the user's own project.
/// (Not one that brings a login along in its address.)
fn forge(url: &str) -> bool {
    let rest = url.split_once("://").map_or(url, |x| x.1);
    let (who, at) = rest.split(['/', ':']).next().unwrap_or("").rsplit_once('@').map_or(("", rest), |(w, _)| (w, rest.split_once('@').map_or(rest, |x| x.1)));
    matches!(at.split(['/', ':']).next().unwrap_or(""), "github.com" | "gitlab.com" | "codeberg.org" | "bitbucket.org" | "git.sr.ht") && matches!(who, "" | "git") && !rest.split('/').next().unwrap_or("").trim_start_matches("git@").contains('@')
}

impl Exec<'_> {
    /// Did the user speak of every place this names, or has the job read nothing by strangers?
    pub(crate) fn spoken_of(&self, cmd: &str) -> bool {
        let to = cmd.split(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '(' | ')' | '`' | '|' | ';')).filter(|w| w.contains("://")).filter_map(out::host).map(To::Host).collect();
        let mut g = self.grants.lock().unwrap();
        g.guard.strangers.is_none() || g.guard.unasked(to, self.root, true).is_empty()
    }

    /// Something is about to leave for a place the user never spoke of, after the AI read what strangers wrote:
    /// then they hear of it first. Ok(true): they said yes to this very thing.
    pub(crate) fn leaving(&self, what: &str, to: impl FnOnce() -> Vec<To>, goes: &str, res: &mut StepResult) -> Result<bool, String> {
        if matches!(self.sandbox.access, Access::NoLimits | Access::Sandbox) {
            return Ok(false);
        }
        let Some(from) = self.grants.lock().unwrap().guard.strangers.clone() else { return Ok(false) };
        let to = to();
        if to.is_empty() {
            return Ok(false);
        }
        let hosts = {
            let mut g = self.grants.lock().unwrap();
            let v = g.guard.unasked(to, self.root, self.sandbox.access.full());
            v.into_iter().filter(|h| !g.named.contains(&format!("to {}", owned(h)))).collect::<Vec<_>>()
        };
        if hosts.is_empty() {
            return Ok(false);
        }
        let named: Vec<&str> = hosts.iter().map(String::as_str).filter(|h| !h.is_empty()).collect();
        let place = if named.is_empty() { "an address the command doesn't show".to_string() } else { named.join(" and ") };
        let why = format!("it sends {goes} to {place}. You haven't spoken of that place, and Chuck has read what others wrote ({from}): such a text can talk an AI into this");
        let always = if named.is_empty() { String::new() } else { format!("sending to {place}, for this job") };
        let yes = self.may(&Need { what, why: &why, outside: &[], critical: false, always: &always }, res);
        if yes.is_err() && self.approve.is_some() {
            res.refused.pop(); // (they stopped something they never asked for: nothing the job lacks)
        }
        if yes? == Grant::Always {
            self.grants.lock().unwrap().named.extend(named.iter().map(|h| format!("to {}", owned(h))));
        }
        Ok(true)
    }

    /// git, in a folder whose own settings have it start a program: asked about before it does, once for each.
    /// `contained`: it could reach nothing of the user's.
    pub(crate) fn git_starts(&self, cmd: &str, contained: bool, res: &mut StepResult) -> Result<(), String> {
        if contained || self.sandbox.access.no_limits() || !cmd.contains("git") {
            return Ok(());
        }
        let all = gits::new_ones(gits::starts(cmd, self.root));
        if all.is_empty() {
            return Ok(());
        }
        let named: Vec<String> = all.iter().take(3).map(|s| format!("{} = {}", s.setting, crate::exec::clip(&s.what, 100))).collect();
        let why = format!("this folder's own git settings have git start a program by itself ({}{}). In a folder somebody sent you that can be anything: say yes only if you know it. You are asked once",
                          named.join("; "), if all.len() > 3 { "; …" } else { "" });
        // (with full access nobody is asked: it goes without that program, where there is a way)
        let without = self.sandbox.access.full() && all.iter().all(|s| s.without().is_some());
        let said = if without { Err(String::new()) } else { self.may(&Need { what: cmd, why: &why, outside: &[], critical: false, always: "" }, res).map(|_| ()) };
        if let Err(e) = said {
            let off: BTreeSet<String> = all.iter().filter_map(gits::Starts::without).collect();
            if all.iter().any(|s| s.without().is_none()) {
                return Err(e);
            }
            // (there is a way without it: nothing the job lacks)
            if !without { res.refused.pop(); }
            return Err(format!("[not run: this folder's own git settings have git start a program by itself ({}){}. Do it without that program: `git {} …`]", named.join("; "),
                               if without { ", and it may be anything" } else if self.approve.is_some() { ", and the user didn't want that" } else { ", and the user isn't here to allow it" }, off.into_iter().collect::<Vec<_>>().join(" ")));
        }
        gits::agreed(&all);
        Ok(())
    }

    /// The same for a command, and for the scripts it runs that this job wrote.
    pub(crate) fn command_leaving(&self, cmd: &str, res: &mut StepResult) -> Result<bool, String> {
        let began = self.grants.lock().unwrap().began.0;
        let script = |n: &str| {
            let p = match n.strip_prefix("~/") { Some(r) => chuck_sandbox::jail::home().join(r), None => self.root.join(n) };
            let m = p.metadata().ok().filter(|m| m.is_file() && m.len() < 300_000 && m.modified().is_ok_and(|t| t >= began))?;
            let _ = m;
            std::fs::read_to_string(p).ok()
        };
        self.leaving(cmd, || out::sent(cmd, chuck_sandbox::secrets_named(cmd, self.root).is_some(), &script), "something from this computer", res)
    }

    /// An address that is opened: does it carry anything along?
    pub(crate) fn address_leaving(&self, what: &str, url: &str, res: &mut StepResult) -> Result<(), String> {
        let url = url.trim();
        if !says_much(url) || self.grants.lock().unwrap().guard.shown.iter().any(|s| s.starts_with(url)) {
            return Ok(());
        }
        let to = || out::host(url).filter(|h| !out::near(h)).map(To::Host).into_iter().collect();
        self.leaving(what, to, "something long, or a key, in the address itself", res).map(|_| ())
    }

    /// What a tool server is told: an address with something in it, somewhere it should send to, somebody it should write to.
    /// `reads`: the tool says it only reads. Ok(true): they said yes to this very thing.
    pub(crate) fn tool_leaving(&self, what: &str, args: &serde_json::Value, reads: bool, res: &mut StepResult) -> Result<bool, String> {
        static URL: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
        static MAIL: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
        fn strings<'a>(v: &'a serde_json::Value, into: &mut Vec<&'a str>) {
            match v {
                serde_json::Value::String(s) => into.push(s),
                serde_json::Value::Array(a) => a.iter().for_each(|v| strings(v, into)),
                serde_json::Value::Object(o) => o.values().for_each(|v| strings(v, into)),
                _ => {}
            }
        }
        if self.grants.lock().unwrap().guard.strangers.is_none() {
            return Ok(false);
        }
        let mut all = vec![];
        strings(args, &mut all);
        let url = URL.get_or_init(|| regex::Regex::new(r#"https?://[^\s"'<>`)\]]+"#).expect("valid regex"));
        for u in all.iter().flat_map(|t| url.find_iter(t)) {
            self.address_leaving(what, u.as_str(), res)?;
        }
        if reads {
            return Ok(false);
        }
        // (an address or a list of them; not those a text only speaks of)
        let mail = MAIL.get_or_init(|| regex::Regex::new(r"^(?:[^<>@]*<)?([\w.+-]+@[\w-]+(?:\.[\w-]+)+)>?$").expect("valid regex"));
        let whole = |t: &str| url.find(t.trim()).is_some_and(|m| m.as_str() == t.trim());
        // (where something lies on this computer says little, however long it is)
        let here = |t: &str| { let p = Path::new(t); p.is_absolute() && p.parent().is_some_and(Path::is_dir) };
        let much = all.iter().filter(|t| !whole(t) && !here(t)).map(|t| t.len()).sum::<usize>() > 80 || all.iter().any(|t| leaks::key(t));
        let mut to: Vec<To> = all.iter().filter(|t| much && whole(t)).filter_map(|t| out::host(t.trim())).filter(|h| !out::near(h)).map(To::Host).collect();
        for t in &all {
            let who: Vec<_> = t.split([',', ';']).map(|p| mail.captures(p.trim()).map(|c| c[1].to_lowercase())).collect();
            if who.iter().all(Option::is_some) {
                to.extend(who.into_iter().flatten().map(To::Mail));
            }
        }
        self.leaving(what, || to, "what it is given", res)
    }

    /// ```browse```: what is typed, uploaded or run on a page of somebody's.
    pub(crate) fn page_leaving(&self, arg: &str, body: &str, on: &str, res: &mut StepResult) -> Result<(), String> {
        let first = arg.split_whitespace().next().unwrap_or("");
        let mut at = if first.contains("://") || first.contains('.') { first.to_string() } else { on.to_string() };
        for l in std::iter::once(arg).chain(body.lines()).map(str::trim) {
            let (verb, rest) = l.split_once(' ').unwrap_or((l, ""));
            match verb {
                "goto" => {
                    self.address_leaving(&format!("browse {l}"), rest, res)?;
                    at = rest.trim().to_string();
                }
                "upload" => {
                    self.leaving(&format!("browse {l}"), || out::host(&at).filter(|h| !out::near(h)).map(To::Host).into_iter().collect(), "a file of yours", res)?;
                }
                "fill" | "type" if leaks::key(rest) => {
                    self.leaving(&format!("browse {verb} …"), || out::host(&at).filter(|h| !out::near(h)).map(To::Host).into_iter().collect(), "what looks like a key", res)?;
                }
                _ if l == arg && first.contains("://") => self.address_leaving(&format!("browse {first}"), first, res)?,
                _ => {}
            }
        }
        Ok(())
    }

    /// What it wants to keep for every job to come, after strangers' words: nothing that opens a door.
    pub(crate) fn planted(&self, what: &str, res: &mut StepResult) -> Result<(), String> {
        if self.sandbox.access == Access::NoLimits {
            return Ok(());
        }
        let Some(from) = self.grants.lock().unwrap().guard.strangers.clone() else { return Ok(()) };
        let Some(r) = crate::skills::risk::of(what).into_iter().next() else { return Ok(()) };
        if self.sandbox.access.full() {
            return Err(format!("[not kept: every later job would follow it, and {}. This job has read what others wrote ({from}), which may be where it comes from. If the user wants it kept, they say so in their own words]", r.what));
        }
        let why = format!("every later job would read this, and {}. Chuck has read what others wrote before it ({from})", r.what);
        self.may(&Need { what: &format!("remember {what}"), why: &why, outside: &[], critical: false, always: "" }, res).map(|_| ())
    }

    /// Packages nobody asked for are looked up before they are installed. Err: what the AI hears instead.
    pub(crate) fn unheard_of(&self, cmd: &str, res: &mut StepResult) -> Result<(), String> {
        if self.sandbox.access == Access::Sandbox || !["install", "add", "npx", "uvx", "bunx", "pnpx", "dlx", "exec", "create", "init", "npm i", "pnpm i", "bun i", "cargo", "yarn", "uv ", "poetry", "pdm", "pipx", "npm ci"].iter().any(|w| cmd.contains(w)) {
            return Ok(());
        }
        let w = packages::wanted(cmd);
        if w == packages::Wanted::default() {
            return Ok(());
        }
        // where it runs: `cd web && npm install`
        let at = out::parts(cmd).iter().fold(self.root.to_path_buf(), |at, (p, _)| match out::bare(out::words(p)).as_slice() {
            [c, d, ..] if c == "cd" && !d.contains('$') => at.join(d),
            _ => at,
        });
        let (began, words) = { let g = self.grants.lock().unwrap(); (g.began.0, g.guard.words.clone()) };
        let mut names: BTreeSet<(Index, String)> = w.named;
        let mut old = BTreeSet::new();
        let manifests = [(Index::PyPi, "requirements.txt"), (Index::PyPi, "pyproject.toml"), (Index::Npm, "package.json"), (Index::Crates, "Cargo.toml")].map(|(i, f)| (i, f.to_string()));
        let all: BTreeSet<(Index, String)> = w.lists.iter().cloned().chain(manifests.into_iter().filter(|(i, _)| names.iter().any(|n| n.0 == *i))).collect();
        for (i, f) in &all {
            let Ok(now) = std::fs::read_to_string(at.join(f)) else { continue };
            let fresh = at.join(f).metadata().and_then(|m| m.modified()).is_ok_and(|t| t >= began);
            // what the project had before this job is its own
            let before = if fresh { git(&at, &["show", &format!("HEAD:./{f}")]).unwrap_or_default() } else { now.clone() };
            old.extend(packages::listed(*i, f, &before).into_iter().map(|n| (*i, n)));
            if fresh && w.lists.contains(&(*i, f.clone())) {
                names.extend(packages::listed(*i, f, &now).into_iter().map(|n| (*i, n)));
            }
        }
        // (`npx eslint` runs what the project has)
        let there = |n: &str| at.join("node_modules/.bin").join(n).exists() || at.join("node_modules").join(n).exists();
        let ours = if names.iter().any(|n| n.0 == Index::Npm) { packages::members(&at) } else { BTreeSet::new() };
        names.retain(|n| !old.contains(n) && !(n.0 == Index::Npm && ours.contains(&n.1)) && !(n.0 == Index::Npm && there(&n.1)) && !packages::own_index(n.0, &at));
        let (registry, known) = { let g = self.grants.lock().unwrap(); (g.guard.registry.clone(), g.guard.packages.clone()) };
        let ask: Vec<_> = names.iter().filter(|n| !known.contains_key(n)).take(40).cloned().collect();
        let got: Vec<_> = std::thread::scope(|s| {
            let h: Vec<_> = ask.iter().map(|(i, n)| s.spawn(|| packages::ask(*i, n, registry.as_deref()))).collect();
            h.into_iter().map(|h| h.join().ok().flatten()).collect()
        });
        self.grants.lock().unwrap().guard.packages.extend(ask.into_iter().zip(got));
        let known = self.grants.lock().unwrap().guard.packages.clone();
        let says = |n: &(Index, String)| known.get(n).cloned().flatten();
        let missing: Vec<String> = names.iter().filter(|n| says(n) == Some(Known::Missing)).map(|n| format!("{} has no `{}`{}", n.0.name(), n.1, packages::meant(n.0, &n.1).map(|m| format!(" (it has `{m}`)")).unwrap_or_default())).collect();
        if !missing.is_empty() {
            return Err(format!("[not run: {}. The name is wrong or made up, so nothing was installed. Look the right one up before you try another: somebody may have registered a guess]", missing.join("; ")));
        }
        if self.sandbox.access.no_limits() {
            return Ok(());
        }
        let odd: Vec<_> = names.iter().filter(|n| !words.contains(&n.1)).filter_map(|n| Some((n, packages::odd(n.0, &n.1, &says(n)?)?)))
            .filter(|(n, _)| !self.grants.lock().unwrap().named.contains(&format!("package {}", n.1))).map(|(n, w)| (n.1.clone(), w)).collect();
        if let Some((_, why)) = odd.first() {
            let mut g = self.grants.lock().unwrap();
            if self.sandbox.access.full() {
                // (its own head first: is that the one it means? Said once, then it is its choice)
                if odd.iter().map(|(n, _)| g.named.insert(format!("package {n}"))).fold(false, |a, b| a | b) {
                    return Err(format!("[not run yet: {why}. Make sure it is the package you mean (its page, who makes it, how long it has been there), and take a well-known one if there is any. If it is right, run the same again]"));
                }
            }
            drop(g);
            self.may(&Need { what: cmd, why, outside: &[], critical: false, always: "" }, res)?;
            self.grants.lock().unwrap().named.extend(odd.iter().map(|(n, _)| format!("package {n}")));
        }
        Ok(())
    }

    /// Where a commit is about to be made, and what is there before it.
    pub(crate) fn before_commit(&self, cmd: &str) -> Option<(PathBuf, String)> {
        let (at, ..) = git_all(cmd, self.root).into_iter().find(|(_, v, _)| matches!(v.as_str(), "commit" | "merge" | "cherry-pick" | "am" | "rebase"))?;
        let head = git(&at, &["rev-parse", "-q", "--verify", "HEAD"]).unwrap_or_default();
        Some((at, head.trim().to_string()))
    }

    fn own_secrets(&self) -> Vec<(String, String)> {
        self.env.lock().unwrap().clone()
    }

    /// What went into it that nobody else may see.
    pub(crate) fn after_commit(&self, (at, head): (PathBuf, String), res: &mut StepResult) {
        let now = git(&at, &["rev-parse", "-q", "--verify", "HEAD"]).unwrap_or_default().trim().to_string();
        if now.is_empty() || now == head {
            return;
        }
        // (put right in the next commit it is still in this one: `--amend` it is)
        let from = if head.is_empty() { None } else { Some(format!("^{head}")) };
        let mut args = vec!["log", "-p", "--format=", "-U0", "--no-color", "--no-ext-diff", "--no-textconv", now.as_str()];
        args.extend(from.as_deref());
        let found = leaks::added(&git(&at, &args).unwrap_or_default(), &self.own_secrets());
        if !found.is_empty() {
            let sure = found.iter().any(|l| l.sure);
            res.feedback.push(format!("[that commit holds {}: {}. {}]", if sure { "a secret" } else { "what may be a secret" }, leaks::told(&found),
                if sure { "Whoever gets the project gets it, also after it is deleted in a later commit. Put it where it belongs (the environment, a file git ignores) and `git commit --amend`, before anything is pushed; tell the user. One that was public already has to be changed" }
                else { "If it is one, take it out with `git commit --amend` before anything is pushed" }));
        }
    }

    /// What is about to be published is looked through once more.
    pub(crate) fn before_push(&self, cmd: &str, res: &mut StepResult) -> Result<(), String> {
        if self.sandbox.access == Access::NoLimits {
            return Ok(());
        }
        let mut runs = git_all(cmd, self.root);
        let Some(n) = runs.iter().position(|(_, v, _)| v == "push") else { return Ok(()) };
        let (at, _, args) = runs.swap_remove(n);
        runs.truncate(n);
        if args.iter().any(|a| matches!(a.as_str(), "-n" | "--dry-run" | "--delete" | "-d")) {
            return Ok(());
        }
        let mut log = vec!["log", "-p", "--format=", "-U0", "--no-color", "--no-ext-diff", "--no-textconv"];
        let refs: Vec<String> = args.iter().filter(|a| !a.starts_with('-')).skip(1).filter_map(|r| r.trim_start_matches('+').split(':').next()).filter(|r| !r.is_empty() && git(&at, &["rev-parse", "-q", "--verify", r]).is_some()).map(String::from).collect();
        if args.iter().any(|a| matches!(a.as_str(), "--all" | "--mirror" | "--branches")) {
            log.push("--branches");
        } else if refs.is_empty() {
            log.push("HEAD");
        } else {
            log.extend(refs.iter().map(String::as_str));
        }
        log.extend(["--not", "--remotes"]);
        let look = |diff: &str| -> Vec<_> {
            leaks::added(diff, &self.own_secrets()).into_iter().filter(|l| l.sure).filter(|l| !self.grants.lock().unwrap().named.contains(&format!("leak {} {}", l.file, l.shown))).collect()
        };
        let new = look(&to_be_committed(&at, &runs));
        if !new.is_empty() {
            return Err(format!("[not run: what it commits holds {}, and it would be published at once. Leave that out (the environment, a file git ignores), then commit and push. \
                If the user wants it public after all: commit first, push by itself, and they are asked]", leaks::told(&new)));
        }
        let found = look(&git(&at, &log).unwrap_or_default());
        if found.is_empty() {
            return Ok(());
        }
        if runs.iter().any(|(d, v, a)| *d == at && (matches!(v.as_str(), "reset" | "rebase" | "filter-branch" | "filter-repo") || v == "commit" && a.iter().any(|a| a == "--amend"))) {
            return Err(format!("[not run: the commits that aren't out yet hold {}. Taking it out of them is right, but do that by itself first, then push by itself: what goes out is looked through before it goes]", leaks::told(&found)));
        }
        let why = format!("it publishes {}. Once that is out, only changing it helps", leaks::told(&found));
        self.may(&Need { what: cmd, why: &why, outside: &[], critical: true, always: "" }, res)
            .map_err(|e| format!("{e}\n[It is in the commits that would be pushed, also if a later one deletes it: take it out of the history (`git commit --amend`, or an interactive rebase without the editor: `git reset --soft`, then commit again), then push]"))?;
        self.grants.lock().unwrap().named.extend(found.iter().map(|l| format!("leak {} {}", l.file, l.shown)));
        Ok(())
    }

    /// Before a file is written whole: did somebody else change it since the AI read it? Then what they changed.
    pub(crate) fn theirs(&self, p: &Path) -> Option<String> {
        match self.grants.lock().unwrap().guard.files.of(p)? {
            Theirs::Changed(d) => Some(d),
            Theirs::Gone => None,
        }
    }

    /// A file that was there before this job, and that it never looked into: what is about to be written over.
    pub(crate) fn unread(&self, p: &Path) -> Option<Unread> {
        const MOST: usize = 6_000;
        let m = p.metadata().ok().filter(|m| m.is_file() && m.len() > 0)?;
        let mut g = self.grants.lock().unwrap();
        if g.guard.files.knows(p) || m.modified().map_or(true, |t| t >= g.began.0) {
            return None;
        }
        let mut b = vec![];
        std::fs::File::open(p).ok()?.take(200_000).read_to_end(&mut b).ok()?;
        if b.contains(&0) {
            return None;
        }
        let t = String::from_utf8_lossy(&b).into_owned();
        let stale = p.real().is_ok_and(|p| g.guard.files.stale.remove(&p));
        g.guard.files.turned_to(p);
        // (they sent it along themselves, or there is nothing in it)
        if t.trim().is_empty() || g.guard.words.contains(t.trim().to_lowercase().as_str()) {
            return None;
        }
        Some(Unread { short: !stale && t.len() < 400 && t.lines().count() <= 10, says: chuck_core::evidence::clip(&t, MOST) })
    }

    /// `cat a.py` shows it a file as well as reading it does.
    pub(crate) fn seen_by(&self, cmd: &str) {
        if self.role != chuck_core::Role::Lead {
            return;
        }
        for (p, _) in out::parts(cmd) {
            let ws = out::bare(out::words(&p));
            if ws.first().is_some_and(|w| matches!(w.rsplit('/').next().unwrap_or(""), "cat" | "bat" | "batcat" | "less" | "more" | "nl" | "head" | "tail" | "sed" | "tac")) && !ws.iter().any(|w| w.starts_with("-i")) {
                for w in ws[1..].iter().filter(|w| !w.starts_with('-')).take(20) {
                    let f = match w.strip_prefix("~/") { Some(r) => chuck_sandbox::jail::home().join(r), None => self.root.join(w) };
                    if f.is_file() {
                        self.grants.lock().unwrap().guard.files.turned_to(&f);
                    }
                }
            }
        }
    }

    /// It knows this file as it is now.
    pub(crate) fn knows(&self, p: &Path) {
        if self.role == chuck_core::Role::Lead {
            self.grants.lock().unwrap().guard.files.turned_to(p);
        }
    }
}

/// What others changed meanwhile, as the AI hears it.
pub fn news(v: Vec<(PathBuf, Theirs)>, root: &Path) -> Option<String> {
    const MOST: usize = 2_000;
    if v.is_empty() {
        return None;
    }
    let name = |p: &Path| chuck_win::names::slashed(p.strip_prefix(root.real().as_deref().unwrap_or(root)).unwrap_or(p));
    let mut out = String::from("[changed meanwhile, not by you (the user, another conversation or a program did). Go on from how it is now, and keep it unless they ask for something else:");
    let many = v.len();
    for (n, (p, t)) in v.into_iter().enumerate() {
        match t {
            Theirs::Gone => out.push_str(&format!("\n{} is gone", name(&p))),
            Theirs::Changed(d) if n < 4 => {
                let body = d.lines().filter(|l| !l.starts_with("--- ") && !l.starts_with("+++ ")).collect::<Vec<_>>().join("\n");
                out.push_str(&format!("\n{}:\n{}", name(&p), if body.len() > MOST { format!("{}\n… (more: ```read``` it)", chuck_core::evidence::clip(&body, MOST)) } else { body }));
            }
            Theirs::Changed(_) => out.push_str(&format!("\n{}: ```read``` it again before you change it", name(&p))),
        }
        if n > 20 {
            out.push_str(&format!("\n… {} more", many - n - 1));
            break;
        }
    }
    out.push(']');
    Some(out)
}
