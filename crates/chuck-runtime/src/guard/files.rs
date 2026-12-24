//! The files the AI knows, as it knows them. Somebody else works on them,
//! too: the user in their editor, another conversation, a program. What they
//! change meanwhile it hears, and it never writes over it unread.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Files longer than this aren't watched, and no more of them at once.
const LONG: u64 = 300_000;
const MANY: usize = 300;
/// A file that changes this often by itself is a log, whatever it's called.
const RESTLESS: u8 = 3;

struct Known {
    at: (SystemTime, u64),
    text: String,
    print: String,
    by_itself: u8,
    /// It changed while a command ran that says nothing of it: the command's doing, or the user's. No news
    /// (a formatter does it to fifty), but nothing to write over unread.
    maybe: bool,
}

#[derive(Default)]
pub struct Files {
    known: HashMap<PathBuf, Known>,
    /// What others changed before a command ran, and hasn't been told.
    news: Vec<(PathBuf, Theirs)>,
    /// It knew them once, and they aren't like that any more.
    pub stale: HashSet<PathBuf>,
}

/// What somebody else did to a file.
#[derive(Debug, PartialEq)]
pub enum Theirs {
    Changed(String),
    Gone,
}

fn stands(p: &Path) -> Option<(SystemTime, u64)> {
    let m = p.metadata().ok().filter(|m| m.is_file())?;
    Some((m.modified().ok()?, m.len()))
}

fn text(p: &Path) -> Option<String> {
    let b = std::fs::read(p).ok()?;
    (!b.contains(&0)).then(|| String::from_utf8_lossy(&b).into_owned())
}

/// Grows by itself.
fn grows(p: &Path) -> bool {
    matches!(p.extension().and_then(|e| e.to_str()), Some("log" | "out" | "pid" | "lock" | "db" | "sqlite" | "sqlite3" | "tmp" | "part" | "swp"))
}

impl Files {
    /// It has read this one, or written it: that is how it knows it now.
    pub fn saw(&mut self, p: &Path) {
        let Ok(p) = p.canonicalize() else { return };
        if grows(&p) || self.known.len() >= MANY && !self.known.contains_key(&p) {
            return;
        }
        if let Some((at, text)) = stands(&p).filter(|a| a.1 <= LONG).and_then(|at| Some((at, text(&p)?))) {
            let by_itself = self.known.get(&p).map_or(0, |k| k.by_itself);
            self.known.insert(p, Known { at, print: print(&text), text, by_itself, maybe: false });
        } else {
            self.known.remove(&p);
        }
    }

    pub fn knows(&self, p: &Path) -> bool {
        p.canonicalize().is_ok_and(|p| self.known.contains_key(&p))
    }

    /// It turned to this one itself: news about it matters again.
    pub fn turned_to(&mut self, p: &Path) {
        self.saw(p);
        let Ok(p) = p.canonicalize() else { return };
        self.news.retain(|(n, _)| *n != p);
        if let Some(k) = self.known.get_mut(&p) {
            k.by_itself = 0;
        }
    }

    /// Just before a command of its own: what is different by now was somebody else.
    pub fn before(&mut self) {
        let v = self.changed();
        self.news.extend(v);
    }

    /// Just after it: what it names it changed itself (None: a tool of its own, and all of it is its doing).
    pub fn own(&mut self, cmd: Option<&str>) {
        let now: Vec<(PathBuf, Option<(SystemTime, u64)>)> = self.known.iter().map(|(p, k)| (p, k, stands(p))).filter(|(_, k, now)| *now != Some(k.at)).map(|(p, _, now)| (p.clone(), now)).collect();
        for (p, at) in now {
            let named = cmd.is_none_or(|c| p.file_name().is_some_and(|n| c.contains(n.to_string_lossy().as_ref())));
            match at {
                None => _ = self.known.remove(&p),
                Some(_) if named => self.saw(&p),
                Some(at) => if let Some(k) = self.known.get_mut(&p) {
                    (k.at, k.maybe) = (at, true);
                },
            }
        }
    }

    fn since(&mut self, p: &Path) -> Option<Theirs> {
        let k = self.known.get_mut(p)?;
        let Some(now) = stands(p) else {
            self.known.remove(p);
            return Some(Theirs::Gone);
        };
        if now == k.at && !k.maybe {
            return None;
        }
        k.maybe = false;
        let new = text(p).filter(|_| now.1 <= LONG);
        let Some(new) = new else {
            self.known.remove(p);
            return None;
        };
        k.at = now;
        if new == k.text {
            return None;
        }
        k.print = print(&new);
        let was = std::mem::replace(&mut k.text, new.clone());
        Some(Theirs::Changed(chuck_tools::fs::unified(&p.file_name().unwrap_or_default().to_string_lossy(), Some(&was), Some(&new)).0))
    }

    /// Everything somebody else changed since it last knew them.
    pub fn theirs(&mut self) -> Vec<(PathBuf, Theirs)> {
        let mut v = std::mem::take(&mut self.news);
        v.extend(self.changed());
        v
    }

    fn changed(&mut self) -> Vec<(PathBuf, Theirs)> {
        // (one that never rests is no news any more; written over unread it isn't all the same)
        let mut all: Vec<PathBuf> = self.known.iter().filter(|(p, k)| k.by_itself < RESTLESS && (!k.maybe || stands(p) != Some(k.at))).map(|(p, _)| p.clone()).collect();
        all.sort();
        all.into_iter().filter_map(|p| {
            let t = self.since(&p)?;
            if let Some(k) = self.known.get_mut(&p) {
                k.by_itself += 1;
            }
            Some((p, t))
        }).collect()
    }

    /// Did somebody else change this one since?
    pub fn of(&mut self, p: &Path) -> Option<Theirs> {
        let p = p.canonicalize().ok()?;
        let told = self.news.iter().position(|(n, _)| *n == p).map(|i| self.news.remove(i).1);
        self.since(&p).or(told)
    }

    /// For a job that goes on later: which there are, and how they stood.
    pub fn kept(&self) -> Vec<(String, String)> {
        let mut v: Vec<_> = self.known.iter().map(|(p, k)| (p.display().to_string(), k.print.clone())).collect();
        v.sort();
        v
    }

    /// Those that aren't as they stood then; the others are known again.
    pub fn since_then(&mut self, kept: &[(String, String)]) -> Vec<PathBuf> {
        let mut other = vec![];
        for (p, was) in kept {
            let p = PathBuf::from(p);
            match text(&p) {
                Some(t) if print(&t) == *was => self.saw(&p),
                _ => {
                    self.stale.insert(p.clone());
                    other.push(p);
                }
            }
        }
        other
    }
}

fn print(t: &str) -> String {
    use std::hash::{Hash, Hasher};
    // (the same in every run: `new()` has fixed keys)
    #[allow(deprecated)]
    let mut h = std::hash::SipHasher::new();
    t.hash(&mut h);
    format!("{:x}", h.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("chuck-files-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn what_others_change_is_told_once_and_its_own_never() {
        let d = place("told");
        let (a, b) = (d.join("a.py"), d.join("b.py"));
        std::fs::write(&a, "one\ntwo\n").unwrap();
        std::fs::write(&b, "x\n").unwrap();
        let mut f = Files::default();
        f.saw(&a);
        f.saw(&b);
        assert!(f.theirs().is_empty());
        std::fs::write(&a, "one\ntwo\nthree\n").unwrap();
        let t = f.theirs();
        assert_eq!(t.len(), 1);
        assert!(matches!(&t[0].1, Theirs::Changed(d) if d.contains("+three") && !d.contains("-two")), "{t:?}");
        assert!(f.theirs().is_empty(), "once");
        // touched, not changed
        std::fs::write(&b, "x\n").unwrap();
        assert!(f.theirs().is_empty());
        // its own command
        f.before();
        std::fs::write(&b, "formatted\n").unwrap();
        f.own(Some("fmt b.py"));
        assert!(f.theirs().is_empty() && f.of(&b).is_none());
        // and theirs from just before it stays theirs
        std::fs::write(&a, "mine\n").unwrap();
        f.before();
        f.own(Some("fmt b.py"));
        assert_eq!(f.theirs().len(), 1);
        // what changes while a command runs that doesn't name it may be either's: no news, but not written over unread
        f.before();
        std::fs::write(&a, "saved while the tests ran\n").unwrap();
        f.own(Some("cargo test"));
        assert!(f.theirs().is_empty());
        assert!(matches!(f.of(&a), Some(Theirs::Changed(d)) if d.contains("+saved while")));
        assert!(f.of(&a).is_none(), "told once");
        std::fs::remove_file(&a).unwrap();
        assert_eq!(f.theirs(), [(a.canonicalize().unwrap_or(d.canonicalize().unwrap().join("a.py")), Theirs::Gone)]);
        assert!(f.theirs().is_empty());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_log_isnt_news_for_ever() {
        let d = place("log");
        let p = d.join("status.txt");
        std::fs::write(&p, "0").unwrap();
        std::fs::write(d.join("app.log"), "0").unwrap();
        let mut f = Files::default();
        f.saw(&p);
        f.saw(&d.join("app.log"));
        let mut told = 0;
        for n in 1..20 {
            std::fs::write(&p, "x".repeat(n + 1)).unwrap();
            std::fs::write(d.join("app.log"), "x".repeat(n + 1)).unwrap();
            told += f.theirs().len();
        }
        assert_eq!(told, usize::from(RESTLESS));
        assert!(matches!(f.of(&p), Some(Theirs::Changed(_))), "but it isn't written over unread");
        f.turned_to(&p);
        std::fs::write(&p, "and once more").unwrap();
        assert_eq!(f.theirs().len(), 1, "read again, it is news again");
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_job_that_goes_on_later_knows_what_isnt_as_it_was() {
        let d = place("later");
        for n in ["a", "b", "c"] {
            std::fs::write(d.join(n), n).unwrap();
        }
        let mut f = Files::default();
        ["a", "b", "c"].iter().for_each(|n| f.saw(&d.join(n)));
        let kept = f.kept();
        std::fs::write(d.join("b"), "other").unwrap();
        std::fs::remove_file(d.join("c")).unwrap();
        let mut f = Files::default();
        let names: Vec<String> = f.since_then(&kept).iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["b", "c"]);
        std::fs::write(d.join("a"), "later still").unwrap();
        assert_eq!(f.theirs().len(), 1);
        std::fs::remove_dir_all(&d).unwrap();
    }
}
