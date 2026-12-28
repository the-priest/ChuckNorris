//! Programs left running (```bg```): a server, a watcher, a shell in a
//! terminal. They belong to the conversation, not to the job that started
//! them: whoever gives [`crate::Job`] a set to keep them in still has them
//! after it, so a page the user was told to open is there when they do.
//! Without one they end with the job.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

/// The most a running command's log keeps.
const LOG: usize = 1_000_000;
/// How many may run at once.
pub(crate) const MOST: usize = 16;

/// What it said, the oldest let go past a limit.
#[derive(Default)]
pub(crate) struct Log {
    pub text: String,
    /// How much was let go: positions count from the start.
    gone: usize,
}

impl Log {
    pub fn end(&self) -> usize {
        self.gone + self.text.len()
    }

    /// What it said from there on.
    pub fn from(&self, at: usize) -> String {
        let mut i = at.saturating_sub(self.gone).min(self.text.len());
        while !self.text.is_char_boundary(i) {
            i -= 1;
        }
        chuck_tools::readable(&self.text[i..])
    }

    pub fn push(&mut self, c: &str) {
        self.text.push_str(c);
        if self.text.len() > LOG {
            let mut cut = self.text.len() - LOG / 2;
            while !self.text.is_char_boundary(cut) {
                cut += 1;
            }
            self.text.drain(..cut);
            self.gone += cut;
        }
    }
}

pub struct Program {
    pub cmd: String,
    pub(crate) stop: Arc<AtomicBool>,
    pub(crate) log: Arc<Mutex<Log>>,
    pub(crate) ended: Arc<Mutex<Option<i32>>>,
    /// What it's typed (an error once it no longer reads).
    pub(crate) keys: Mutex<std::sync::mpsc::Sender<Vec<u8>>>,
    /// What was typed since the last Enter, key by key.
    pub(crate) line: Mutex<String>,
    /// Is it in a terminal (Enter is a return there)?
    pub(crate) terminal: bool,
    /// Where its output was when it was last typed to: what a wait looks from.
    pub(crate) since: AtomicUsize,
    /// It is being tried out (see [`crate::trial`]).
    pub(crate) trial: Option<Arc<crate::trial::Trial>>,
}

impl Program {
    pub fn running(&self) -> bool {
        self.ended.lock().unwrap().is_none()
    }

    /// What one that Chuck tries out calls itself (None: it is no such program).
    pub fn tried(&self) -> Option<String> {
        self.trial.as_ref().map(|t| t.known_as())
    }

    /// How it ended, once it has.
    pub(crate) fn over(&self) -> Option<i32> {
        *self.ended.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub(crate) fn state(&self) -> String {
        self.ended.lock().unwrap().map_or("running".to_string(), |x| format!("ended with {x}"))
    }

    /// The end of what it said.
    pub fn said(&self) -> String {
        self.log.lock().unwrap().from(0)
    }

    /// Where it can be opened, when it said so itself: `http://localhost:8000`.
    pub fn address(&self) -> Option<String> {
        static R: OnceLock<regex::Regex> = OnceLock::new();
        let r = R.get_or_init(|| regex::Regex::new(r"https?://(?:localhost|127\.0\.0\.1|0\.0\.0\.0|\[::1?\])(?::\d+)?(?:/[^\s'\x22<>)\]]*)?").expect("valid regex"));
        let said = self.said();
        let found = r.find(&said)?.as_str().trim_end_matches(['.', ',']);
        Some(["0.0.0.0", "[::]", "[::1]", "127.0.0.1"].iter().fold(found.to_string(), |a, h| a.replacen(h, "localhost", 1)))
    }

    /// Until it has said something new and gone quiet, or ended, or the time is up.
    pub(crate) fn settle(&self, from: usize, quiet: Duration, most: Duration, stop: &AtomicBool) {
        let (t0, mut last, mut at) = (Instant::now(), from, Instant::now());
        while t0.elapsed() < most && !stop.load(Ordering::Relaxed) {
            let end = self.log.lock().unwrap().end();
            if end != last {
                (last, at) = (end, Instant::now());
            }
            if !self.running() || (end > from && at.elapsed() >= quiet) {
                return;
            }
            std::thread::sleep(Duration::from_millis(40));
        }
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// A conversation's programs, by name. Clones are the same set; they end
/// when the last one is let go.
#[derive(Clone, Default)]
pub struct Programs {
    all: Arc<Mutex<BTreeMap<String, Arc<Program>>>>,
    /// Somebody keeps them past the job.
    kept: bool,
}

impl Programs {
    /// A set that outlives the jobs it is given to.
    pub fn kept() -> Programs {
        Programs { kept: true, ..Programs::default() }
    }

    fn map(&self) -> MutexGuard<'_, BTreeMap<String, Arc<Program>>> {
        self.all.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn get(&self, name: &str) -> Option<Arc<Program>> {
        self.map().get(name).cloned()
    }

    pub fn all(&self) -> Vec<(String, Arc<Program>)> {
        self.map().iter().map(|(n, p)| (n.clone(), p.clone())).collect()
    }

    /// Those still running.
    pub fn running(&self) -> Vec<(String, Arc<Program>)> {
        self.all().into_iter().filter(|(_, p)| p.running()).collect()
    }

    pub fn stop(&self, name: &str) -> bool {
        let p = self.map().remove(name);
        if let Some(p) = &p {
            p.stop.store(true, Ordering::Relaxed);
        }
        p.is_some()
    }

    /// Room for one more of that name (what has ended makes some)?
    pub(crate) fn room(&self, name: &str) -> bool {
        let mut m = self.map();
        if m.len() >= MOST && !m.contains_key(name) {
            m.retain(|_, p| p.running());
        }
        m.len() < MOST || m.contains_key(name)
    }

    pub(crate) fn add(&self, name: &str, p: Program) -> Arc<Program> {
        let p = Arc::new(p);
        self.map().insert(name.into(), p.clone());
        p
    }

    pub(crate) fn list(&self) -> String {
        self.all().iter().map(|(n, p)| format!("- {n}: `{}` ({})", chuck_core::evidence::clip(&p.cmd, 100), p.state())).collect::<Vec<_>>().join("\n")
    }

    /// How long one started now is there, for the agent to tell the user the truth.
    pub(crate) fn lasts(&self) -> &'static str {
        if self.kept {
            "It stays up after this job, until the user stops it or closes Chuck"
        } else {
            "It ends with this job: say how the user starts it themselves"
        }
    }

    /// For the first message of a job in a conversation where something still runs.
    pub(crate) fn still(&self) -> String {
        let r = self.running();
        if r.is_empty() { return String::new() }
        format!("\n\n[still running from before, by name (```bg log <name>```, ```bg stop <name>```):\n{}]", r.iter().map(|(n, p)| format!("- {n}: `{}`{}",
            chuck_core::evidence::clip(&p.cmd, 100), p.address().map(|a| format!(" at {a}")).unwrap_or_default())).collect::<Vec<_>>().join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(says: &str) -> Program {
        let p = Program { cmd: "serve".into(), stop: Arc::default(), log: Arc::default(), ended: Arc::default(), keys: Mutex::new(std::sync::mpsc::channel().0), line: Mutex::default(),
                          terminal: false, since: AtomicUsize::new(0), trial: None };
        p.log.lock().unwrap().push(says);
        p
    }

    #[test]
    fn where_a_server_said_it_can_be_opened() {
        for (says, at) in [
            ("Serving HTTP on 0.0.0.0 port 8000 (http://0.0.0.0:8000/) ...", Some("http://localhost:8000/")),
            ("  \x1b[32m➜\x1b[0m  Local:   http://localhost:\x1b[1m5173\x1b[22m/\n", Some("http://localhost:5173/")),
            ("Running on http://127.0.0.1:5000.", Some("http://localhost:5000")),
            ("see https://example.org/docs", None),
        ] {
            assert_eq!(one(says).address().as_deref(), at, "{says}");
        }
    }

    #[test]
    fn they_end_with_the_last_who_keeps_them() {
        let kept = Programs::kept();
        let stop = {
            let job = kept.clone();
            job.add("web", one("http://localhost:1/")).stop.clone()
        };
        assert!(!stop.load(Ordering::Relaxed) && kept.still().contains("web: `serve` at http://localhost:1/"));
        assert!(kept.stop("web") && stop.load(Ordering::Relaxed) && !kept.stop("web") && kept.still().is_empty());
        let stop = kept.add("web", one("")).stop.clone();
        drop(kept);
        assert!(stop.load(Ordering::Relaxed));
    }
}
