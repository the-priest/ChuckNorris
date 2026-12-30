//! A command that only waits ("until OVER is there, sleep") sees nothing but what it waits for. What else comes into the folder
//! meanwhile, a message or a file, is noticed here, so that nobody sits out the end while the work piles up.

use regex::Regex;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant, SystemTime};

const MOST: usize = 4000;

/// Does it do nothing but wait and look?
pub fn only_waits(cmd: &str) -> bool {
    static QUIET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?:\d|&)?>\s*(?:/dev/null|&\d)|'[^']*'|"[^"]*"|\$\([^()]*\)|#.*"#).unwrap());
    static CUT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"&&|\|\||[;|&(){}\n]|\b(?:do|then|else|elif|if|while|until)\b").unwrap());
    const LOOKS: &[&str] = &["for", "done", "fi", "[", "[[", "test", "sleep", "ls", "cat", "echo", "break", "seq", "true", "false", "grep", "wc", "head", "tail", "stat", "date", "exit", "printf", "find", "sort", "!", ":", "continue"];
    if !cmd.contains("sleep") && !cmd.contains("inotifywait") { return false }
    // (what stands in $( ) is looked at by itself)
    static INNER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\$\(([^()]*)\)").unwrap());
    if INNER.captures_iter(cmd).any(|c| !c[1].contains("sleep") && !all_look(&c[1], LOOKS, &CUT)) { return false }
    let plain = QUIET.replace_all(cmd, "");
    !plain.contains('>') && !plain.contains('`') && all_look(&plain, LOOKS, &CUT)
}

fn all_look(t: &str, looks: &[&str], cut: &Regex) -> bool {
    cut.split(t).filter_map(|p| p.split_whitespace().find(|w| !w.contains('=') || w.starts_with('['))).all(|w| looks.contains(&w) || w == "inotifywait")
}

/// The files of a folder, as far as they are told apart by size and time.
fn files(root: &Path) -> HashMap<PathBuf, (u64, Option<SystemTime>)> {
    let (mut out, mut todo) = (HashMap::new(), vec![(root.to_path_buf(), 0)]);
    while let Some((d, deep)) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            if out.len() >= MOST { return out }
            let (Ok(m), name) = (e.metadata(), e.file_name()) else { continue };
            if m.is_dir() {
                if deep < 5 && !matches!(name.to_str(), Some(".git" | "node_modules" | "target" | "__pycache__" | ".venv")) { todo.push((e.path(), deep + 1)); }
            } else {
                out.insert(e.path(), (m.len(), m.modified().ok()));
            }
        }
    }
    out
}

type Files = HashMap<PathBuf, (u64, Option<SystemTime>)>;
/// (what was there, and the folders things came into)
type Then = (Files, HashSet<PathBuf>);
/// What was there when something had come last, and the folders it came into: what comes there while he works on it is news, too,
/// the next time he waits.
static LAST: LazyLock<Mutex<HashMap<PathBuf, Then>>> = LazyLock::new(Default::default);

/// What comes while a command waits.
pub struct Door<'a> {
    root: &'a Path,
    cmd: &'a str,
    before: HashMap<PathBuf, (u64, Option<SystemTime>)>,
    came: Vec<String>,
    last: Instant,
    seen: Instant,
    patience: Duration,
}

impl<'a> Door<'a> {
    /// None: the command does something itself, or there are too many files to look after.
    pub fn of(cmd: &'a str, root: &'a Path) -> Option<Door<'a>> {
        static NAP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"sleep\s+(\d+(?:\.\d+)?)").unwrap());
        if !only_waits(cmd) { return None }
        let mut before = files(root);
        if before.len() >= MOST { return None }
        if let Some((then, doors)) = LAST.lock().unwrap_or_else(|e| e.into_inner()).get(root) {
            before.retain(|p, _| then.contains_key(p) || !p.parent().is_some_and(|d| doors.contains(d)));
        }
        // (it gets the time to notice it by itself)
        let nap = NAP.captures_iter(cmd).filter_map(|c| c[1].parse::<f64>().ok()).fold(0.0, f64::max).min(20.0);
        Some(Door { root, cmd, before, came: vec![], last: Instant::now(), seen: Instant::now(), patience: Duration::from_secs_f64(nap + 1.5) })
    }

    /// Something came that the command doesn't look for, and has been lying there for a while: what?
    pub fn news(&mut self) -> Option<String> {
        if self.last.elapsed() < Duration::from_millis(400) { return None }
        self.last = Instant::now();
        let there = files(self.root);
        let mut now: Vec<String> = there.clone().into_iter().filter(|(p, _)| !self.before.contains_key(p))
            .map(|(p, _)| chuck_win::names::slashed(p.strip_prefix(self.root).unwrap_or(&p)))
            // (what it names is what it waits for; a log beginning with a dot is nobody's letter)
            .filter(|n| !self.cmd.contains(n.as_str()) && !n.split('/').any(|x| x.starts_with('.'))).collect();
        now.sort();
        if now.is_empty() { return None }
        if self.came.is_empty() { self.seen = Instant::now(); }
        self.came = now;
        (self.seen.elapsed() > self.patience).then(|| {
            let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
            let doors = &mut last.entry(self.root.to_path_buf()).or_default().1;
            doors.extend(self.came.iter().filter_map(|n| self.root.join(n).parent().map(Path::to_path_buf)).filter(|d| d != self.root));
            if let Some(l) = last.get_mut(self.root) { l.0 = there; }
            let n = self.came.len();
            format!("{}{}", self.came.iter().take(8).cloned().collect::<Vec<_>>().join(", "), if n > 8 { format!(" and {} more", n - 8) } else { String::new() })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_only_waits_is_told_from_what_works() {
        for w in ["for i in $(seq 1 60); do [ -e OVER ] || [ -e inbox/OVER ] && break; sleep 5; done; ls -la inbox/; ls -la OVER 2>/dev/null", "sleep 60", "until [ -f done.txt ]; do sleep 2; done; cat done.txt",
                  "while ! grep -q END in/x.txt; do sleep 1; done", "sleep 30 && ls inbox", "n=$(ls in | wc -l); while [ $(ls in | wc -l) -eq $n ]; do sleep 1; done; ls -t in | head -1"] {
            assert!(only_waits(w), "{w}");
        }
        for w in ["sleep 1; echo hi > a.txt", "python3 server.py & sleep 3; curl localhost", "while true; do sh take.sh; sleep 1; done", "ls", "until [ -f a ]; do sleep 1; done; rm a", "sleep 2; `rm x`", "sleep 1; x=$(rm a)"] {
            assert!(!only_waits(w), "{w}");
        }
    }

    #[test]
    fn what_comes_meanwhile_is_noticed_and_what_is_waited_for_isnt() {
        let d = std::env::temp_dir().join(format!("chuck-door-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("inbox")).unwrap();
        std::fs::write(d.join("inbox/01.txt"), "a").unwrap();
        let mut door = Door::of("until [ -e OVER ]; do sleep 0.1; done", &d).unwrap();
        let look = |door: &mut Door, ms: u64| { let t = Instant::now(); while t.elapsed() < Duration::from_millis(ms) { if let Some(n) = door.news() { return Some(n) } std::thread::sleep(Duration::from_millis(30)); } None };
        std::fs::write(d.join("OVER"), "").unwrap();
        std::fs::write(d.join(".log"), "").unwrap();
        assert_eq!(look(&mut door, 2600), None);
        std::fs::write(d.join("inbox/02.txt"), "b").unwrap();
        assert_eq!(look(&mut door, 900), None, "not at once: it may be what it waits for");
        assert_eq!(look(&mut door, 3000).as_deref(), Some("inbox/02.txt"));
        // (while he works on that one, the next comes; and he writes something himself)
        std::fs::write(d.join("inbox/03.txt"), "c").unwrap();
        std::fs::write(d.join("report.txt"), "mine").unwrap();
        let mut door = Door::of("until [ -e OVER ]; do sleep 0.1; done", &d).unwrap();
        assert_eq!(look(&mut door, 3000).as_deref(), Some("inbox/03.txt"));
        let mut door = Door::of("until [ -e OVER ]; do sleep 0.1; done", &d).unwrap();
        assert_eq!(look(&mut door, 2200), None, "each is said once");
        let _ = std::fs::remove_dir_all(&d);
    }
}
