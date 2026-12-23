//! Three things an agent needs and a shell doesn't give: a picture made
//! from words (```draw```), a key of the user's it can use and never sees
//! (```secret```), and time to think (```think```).

use crate::agent::Ctx;
use crate::events::Event;
use crate::lead::LeadRun;
use chuck_core::evidence::clip;
use chuck_model::Drawn;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// What a picture is booked at: services say nothing about its price in the
/// reply, and most charge less than this.
pub const PICTURE_USD: f64 = 0.04;
/// Pictures one job may make.
const PICTURES: u32 = 60;
/// Thinking for a turn the agent asked to think, at least.
const THINK: u32 = 8192;

/// Names a key can't have: they'd change what every command does.
fn reserved(name: &str) -> bool {
    name.starts_with("LD_") || name.starts_with("CHUCK_") || matches!(name, "PATH" | "HOME" | "SHELL" | "USER" | "IFS" | "ENV" | "BASH_ENV"
        | "PWD" | "TMPDIR" | "TERM" | "DISPLAY" | "PYTHONPATH" | "PYTHONSTARTUP" | "NODE_OPTIONS" | "GIT_SSH_COMMAND" | "PROMPT_COMMAND")
}

/// `p`, or `p-2`, `p-3`… when there is one: what's there is never drawn over.
pub(crate) fn unused(p: PathBuf) -> PathBuf {
    let (stem, ext) = (p.file_stem().unwrap_or_default().to_string_lossy().into_owned(), p.extension().unwrap_or_default().to_string_lossy().into_owned());
    std::iter::once(p.clone()).chain((2..).map(|n| p.with_file_name(format!("{stem}-{n}.{ext}")))).find(|q| q.symlink_metadata().is_err()).unwrap_or(p)
}

fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// The size asked for ("1024x768"), kept to what services make.
fn size(word: &str) -> Option<(u32, u32)> {
    let (w, h) = word.split_once(['x', 'X', '×'])?;
    let side = |s: &str| s.parse::<u32>().ok().map(|n| n.clamp(256, 2048) / 16 * 16);
    Some((side(w)?, side(h)?))
}

/// Keys the user typed for this job, by name: in memory only, and there for
/// the next command of the same reply.
pub type Keys = Arc<Mutex<Vec<(String, String)>>>;

/// Tokens and passwords Chuck itself was started with (`GITHUB_TOKEN`, …): the
/// commands it runs have them, and the AI service never needs to.
fn inherited() -> &'static [(String, String)] {
    static OURS: std::sync::OnceLock<Vec<(String, String)>> = std::sync::OnceLock::new();
    OURS.get_or_init(|| std::env::vars().filter(|(n, v)| secret_var(n, v)).collect())
}

/// Is this variable a secret by its name, and by its look one that can be told
/// from ordinary text?
fn secret_var(name: &str, value: &str) -> bool {
    static RX: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let rx = RX.get_or_init(|| regex::Regex::new(r"(?i)(^|_)(TOKEN|SECRET|PASSW(OR)?D|PASSPHRASE|API_?KEY|ACCESS_KEY|PRIVATE_KEY|AUTH_?KEY|CREDENTIALS?)(_|$)|(APIKEY|TOKEN|SECRET)$").expect("valid regex"));
    rx.is_match(name) && value.len() >= 12 && !value.contains(char::is_whitespace)
        && !value.starts_with(['/', '~', '.']) && !value.contains("://") && value.chars().any(|c| c.is_ascii_digit() || c.is_ascii_uppercase())
}

/// What is never shown: the user's keys of this job, and the inherited ones.
/// (The longest first: one may hold another.)
fn hidden(keys: &Keys) -> Vec<(String, String)> {
    let mut all: Vec<(String, String)> = keys.lock().unwrap_or_else(|e| e.into_inner()).iter().filter(|(_, v)| v.len() >= 4).cloned().collect();
    all.extend(inherited().iter().cloned());
    all.sort_by_key(|(_, v)| std::cmp::Reverse(v.len()));
    all
}

/// Text with each secret replaced by its name.
pub fn hide(keys: &Keys, text: String) -> String {
    hide_these(&hidden(keys), text)
}

fn hide_these(all: &[(String, String)], text: String) -> String {
    all.iter().fold(text, |t, (n, v)| if t.contains(v.as_str()) { t.replace(v.as_str(), &format!("‹{n}›")) } else { t })
}

/// The other way, for what is written to a file: a file read with `‹NAME›` in
/// it and written again keeps the secret it had.
pub fn unhide(keys: &Keys, text: &str) -> String {
    if !text.contains('‹') {
        return text.to_string();
    }
    hidden(keys).iter().fold(text.to_string(), |t, (n, v)| t.replace(&format!("‹{n}›"), v))
}

/// The same for text that comes a piece at a time: what could be the start of
/// a key waits for the next piece.
pub struct Veil<'a> {
    keys: &'a Keys,
    held: String,
}

impl Veil<'_> {
    pub fn new(keys: &Keys) -> Veil<'_> {
        Veil { keys, held: String::new() }
    }

    /// What can be shown now.
    pub fn next(&mut self, chunk: &str) -> String {
        self.held.push_str(chunk);
        let all = hidden(self.keys);
        let text = hide_these(&all, std::mem::take(&mut self.held));
        let from = {
            all.iter().filter_map(|(_, v)| {
                // the longest end of the text that a key begins with
                v.char_indices().map(|(i, _)| i).rev().find(|n| *n > 0 && text.ends_with(&v[..*n]))
            }).max().map_or(text.len(), |n| text.len() - n)
        };
        self.held = text[from..].to_string();
        text[..from].to_string()
    }

    /// The end of it.
    pub fn rest(self) -> String {
        self.held
    }
}

/// Fetch or keep what was drawn, as a picture file in `dir`.
fn keep(ctx: &Ctx, d: Drawn, dir: &std::path::Path) -> Result<PathBuf, String> {
    match d {
        Drawn::Url(u) => ctx.cfg.web.as_deref().ok_or("the web isn't available in this run, so the picture can't be downloaded")?
            .download_image(&u, dir),
        Drawn::Bytes(b) => {
            let kind = chuck_web::media::image_kind(&b).ok_or("what came back isn't a picture")?;
            std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            let path = dir.join(format!("drawn-{}-{:x}.{kind}", std::process::id(),
                std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0)));
            std::fs::write(&path, b).map_err(|e| e.to_string())?;
            Ok(path)
        }
    }
}

impl LeadRun<'_> {
    /// ```draw <file> [WxH]``` + what's in the picture.
    pub(crate) fn draw(&mut self, arg: &str, body: &str) -> (bool, String, String) {
        let bad = |t: String| (false, clip(&t, 160), format!("[draw: {t}]"));
        let mut words: Vec<&str> = arg.split_whitespace().collect();
        let wanted = words.last().and_then(|w| size(w));
        if wanted.is_some() {
            words.pop();
        }
        let file = words.join(" ");
        if file.is_empty() || body.is_empty() {
            return bad("say where and what: ```draw logo.png 1024x1024``` + a full description of the picture + ```".into());
        }
        let ctx = self.ctx;
        if ctx.cfg.access == chuck_sandbox::Access::ReadOnly {
            return bad("this is set to look only: no files are made".into());
        }
        if self.drawn >= PICTURES {
            return bad(format!("this job made {PICTURES} pictures already: that's the most one makes"));
        }
        let Some(to) = chuck_sandbox::resolve(&file, &self.root).or_else(|| Some(self.root.join(&file)))
            .filter(|p| p.starts_with(&self.root) || ctx.cfg.access.full()) else {
            return bad(format!("{file} is outside the folder: name a file in it"));
        };
        if chuck_sandbox::secret_path(&to) {
            return bad(format!("{file}: not among saved logins"));
        }
        // within the money: the day's and the month's limits, and the job's
        if let Err(over) = crate::agent::within_limits(ctx, self.id) {
            return bad(over);
        }
        let (model, drawn) = match ctx.model.draw(ctx.cfg.image_model.as_deref(), body, wanted.unwrap_or((1024, 1024))) {
            Ok(x) => x,
            Err(e) => return bad(e.to_string()),
        };
        self.drawn += 1;
        crate::agent::book(ctx, self.id, &chuck_model::Usage::default(), PICTURE_USD);
        let made = keep(ctx, drawn, &ctx.cfg.store.join("media")).and_then(|p| {
            // named as what it is: a .png that holds a JPEG opens nowhere
            let to = match (p.extension(), to.extension()) {
                (Some(real), Some(said)) if real != said && !(real == "jpg" && said == "jpeg") => to.with_extension(real),
                (Some(real), None) => to.with_extension(real),
                _ => to.clone(),
            };
            let to = unused(to);
            if let Some(d) = to.parent() {
                std::fs::create_dir_all(d).map_err(|e| e.to_string())?;
            }
            std::fs::copy(&p, &to).map_err(|e| format!("{}: {e}", to.display()))?;
            Ok((p, to))
        });
        let (shown, to) = match made { Ok(x) => x, Err(e) => return bad(format!("it was drawn, but couldn't be kept: {e}")) };
        ctx.events.emit(Event::Gallery { query: clip(body.lines().next().unwrap_or(""), 80), items: vec![crate::Picture {
            path: shown, src: String::new(), page: to.display().to_string(), title: clip(body.lines().next().unwrap_or(""), 120) }] });
        self.made_file();
        let short = to.strip_prefix(&self.root).unwrap_or(&to).display().to_string();
        (true, format!("made {short}"), format!("[drew {} with {model}; the user sees it. ```read {}``` shows it to you]",
                                                          to.display(), to.display()))
    }

    /// ```secret NAME``` + why: the user types a key; commands have it as
    /// `$NAME`, and whatever they print has its name in place of it.
    pub(crate) fn key(&mut self, arg: &str, body: &str) -> (bool, String, String) {
        let bad = |t: &str| (false, clip(t, 160), format!("[secret: {t}]"));
        let (name, rest) = arg.split_once(char::is_whitespace).unwrap_or((arg, ""));
        let why = if body.is_empty() { rest.trim() } else { body };
        let good = name.len() <= 60 && name.starts_with(|c: char| c.is_ascii_uppercase())
            && name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_') && !reserved(name);
        if !good {
            return bad("name it like an environment variable, e.g. ```secret GITHUB_TOKEN``` + what it's for + ```");
        }
        if self.keys.lock().unwrap().iter().any(|(n, _)| n == name) {
            return (true, format!("${name} is there"), format!("[secret: ${name} is already there for your commands]"));
        }
        let Some(ask) = self.secret_asker(Some(name)) else {
            return bad("nobody is here to type it: do what can be done without it, and say what is needed");
        };
        let typed = ask(&format!("{}It's kept for this job only, for its commands. The AI never sees it.", match clip(why, 300) {
            w if w.is_empty() => w,
            w if w.ends_with(['.', '!', '?']) => format!("{} ", capital(&w)),
            w => format!("{}. ", capital(&w)),
        }));
        match typed.map(|t| t.trim().to_string()).filter(|t| !t.is_empty()) {
            Some(v) => {
                self.keys.lock().unwrap().push((name.into(), v));
                (true, format!("${name} given"), format!("[secret: your commands now have it as ${name}. You never see it; don't print it or \
                    write it into a file that is shared]"))
            }
            None => {
                self.refused.push(format!("the key {name}"));
                bad("the user didn't give it: find a way without it, or explain why it's needed")
            }
        }
    }

    /// ```think``` + what about: the next turn is thought through.
    pub(crate) fn ponder(&mut self, what: &str) -> (bool, String, String) {
        self.think_hard = THINK.max(self.ctx.cfg.reasoning.budget);
        (true, clip(what.lines().next().unwrap_or("before going on"), 120), format!("[think it through now, then act: {}]", clip(what, 2000)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_named_safely_and_never_come_back() {
        for bad in ["PATH", "LD_PRELOAD", "BASH_ENV", "CHUCK_X"] {
            assert!(reserved(bad), "{bad}");
        }
        assert!(!reserved("GITHUB_TOKEN"));
        let keys: Keys = Arc::new(Mutex::new(vec![("API_KEY".to_string(), "s3cr3t-value".to_string()), ("X".into(), "ab".into())]));
        assert_eq!(hide(&keys, "auth: s3cr3t-value, about".into()), "auth: ‹API_KEY›, about");
    }

    #[test]
    fn a_key_printed_in_pieces_is_hidden_and_nothing_else_is_lost() {
        let keys: Keys = Arc::new(Mutex::new(vec![("API_KEY".into(), "s3cr3t-välue".to_string())]));
        let text = "a s3cr s3cr3t-välue b s3cr3t-välues3cr3t-välue\nends in s3cr3t";
        let want = "a s3cr ‹API_KEY› b ‹API_KEY›‹API_KEY›\nends in s3cr3t";
        for n in 1..text.chars().count() {
            let c: Vec<char> = text.chars().collect();
            let mut v = Veil::new(&keys);
            let mut out: String = c.chunks(n).map(|p| v.next(&p.iter().collect::<String>())).collect();
            assert!(!out.contains("s3cr3t-v"), "{n}: {out}");
            out.push_str(&v.rest());
            assert_eq!(out, want, "in pieces of {n}");
        }
        // with no key, text goes straight through
        let mut v = Keys::default();
        let _ = &mut v;
        assert_eq!(Veil::new(&v).next("as it is"), "as it is");
    }

    #[test]
    fn a_new_picture_never_replaces_one() {
        let d = std::env::temp_dir().join(format!("chuck-unused-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(unused(d.join("a.png")), d.join("a.png"));
        std::fs::write(d.join("a.png"), "x").unwrap();
        std::fs::write(d.join("a-2.png"), "x").unwrap();
        assert_eq!(unused(d.join("a.png")), d.join("a-3.png"));
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_size_is_read_and_kept_within_reason() {
        assert_eq!(size("1024x768"), Some((1024, 768)));
        assert_eq!(size("99999x10"), Some((2048, 256)));
        assert_eq!((size("logo.png"), size("x")), (None, None));
    }
}
