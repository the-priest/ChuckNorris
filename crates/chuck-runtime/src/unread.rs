//! Files this job broke: right after an edit each is read by its own language's
//! reader (see `chuck_code::broken`), and what the edit brought is told at
//! once, with the line it is in. A job doesn't end while one of them still
//! can't be read, unless it says twice that it is meant to be so.

use chuck_code::broken::{broken, newly, Broken};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// A file that was written: where, its name in the project, and what it was before.
pub type Wrote = (PathBuf, String, Option<String>);

/// So many files of one reply are looked at, for so long.
const FILES: usize = 60;
const TIME: Duration = Duration::from_secs(8);

#[derive(Default)]
pub struct Unread {
    /// As they were before this job broke them.
    files: BTreeMap<PathBuf, (String, Option<String>)>,
    /// It was told at its end.
    told: bool,
}

/// The lines around the one it is about.
fn around(text: &str, line: usize) -> String {
    if line == 0 {
        return String::new();
    }
    text.lines().enumerate().skip(line.saturating_sub(3)).take(if line > 2 { 4 } else { line + 1 })
        .map(|(i, l)| format!("\n{}{:>5}| {}", if i + 1 == line { ">" } else { " " }, i + 1, crate::exec::clip(l, 160))).collect()
}

fn say(rel: &str, text: &str, found: &[Broken], new: bool) -> String {
    if let Some(b) = found.iter().find(|b| b.unreadable) {
        return format!("[{rel} can't be read {}. {b}{}\nThat comes first: mend it before anything that uses it.{}]", if new { "as it is" } else { "any more" },
            around(text, b.line), if new { " (If the rest of it is still to come, go on writing.)" } else { "" });
    }
    let all: Vec<String> = found.iter().take(6).map(ToString::to_string).collect();
    format!("[{rel} would fail there: {}{}]", all.join("; "), if found.len() > 6 { format!("; and {} more", found.len() - 6) } else { String::new() })
}

impl Unread {
    /// What the edits of a reply broke. (`half`: a file that isn't written to its end yet)
    pub fn after(&mut self, wrote: Vec<Wrote>, half: Option<&Path>) -> Vec<String> {
        let mut files: Vec<Wrote> = Vec::new();
        for w in wrote.into_iter().filter(|w| Some(w.0.as_path()) != half && !crate::papers::is(&w.1)) {
            if !files.iter().any(|f| f.0 == w.0) {
                let before = self.files.get(&w.0).map_or(w.2, |was| was.1.clone());
                files.push((w.0, w.1, before));
            }
        }
        files.truncate(FILES);
        let (next, found, t0) = (AtomicUsize::new(0), Mutex::new(Vec::new()), Instant::now());
        std::thread::scope(|s| for _ in 0..files.len().min(4) {
            s.spawn(|| while let Some((path, _, before)) = files.get(next.fetch_add(1, Ordering::SeqCst)).filter(|_| t0.elapsed() < TIME) {
                // (as it is now: a command may have come after)
                let Ok(text) = chuck_tools::read_keep(path) else { continue };
                let bad = newly(path, before.as_deref(), &text);
                found.lock().unwrap().push((path, text, bad));
            });
        });
        let mut found = found.into_inner().unwrap();
        found.sort_by(|a, b| a.0.cmp(b.0));
        let mut out = Vec::new();
        for (path, text, bad) in found {
            let Some((_, rel, before)) = files.iter().find(|f| f.0 == *path) else { continue };
            if bad.iter().any(|b| b.unreadable) {
                self.files.insert(path.clone(), (rel.clone(), before.clone()));
                self.told = false;
            } else {
                self.files.remove(path);
            }
            if !bad.is_empty() {
                out.push(say(rel, &text, &bad, before.is_none()));
            }
        }
        out
    }

    /// Before it is done: what still can't be read. Said once; a second "done" means that it is meant to be so.
    pub fn at_the_end(&mut self) -> Option<String> {
        self.files.retain(|p, _| chuck_tools::read_keep(p).is_ok_and(|t| broken(p, &t).iter().any(|b| b.unreadable)));
        if self.files.is_empty() || std::mem::replace(&mut self.told, true) {
            return None;
        }
        let all: Vec<String> = self.files.iter().take(5).filter_map(|(p, (rel, before))| {
            let t = chuck_tools::read_keep(p).ok()?;
            Some(say(rel, &t, &broken(p, &t), before.is_none()))
        }).collect();
        Some(format!("[done REFUSED: a file you changed can't be read]\n{}\n[If it is meant to be that way (an example of a broken file, say): ```done``` once more]", all.join("\n")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_an_edit_broke_is_told_until_it_is_mended() {
        let d = std::env::temp_dir().join(format!("chuck-unread-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (a, b) = (d.join("a.json"), d.join("b.css"));
        let mut u = Unread::default();
        let mut write = |p: &Path, was: Option<&str>, now: &str| {
            std::fs::write(p, now).unwrap();
            u.after(vec![(p.to_path_buf(), p.file_name().unwrap().to_string_lossy().into(), was.map(String::from))], None)
        };
        let said = write(&a, Some("{\"a\": 1}"), "{\n  \"a\": 1,\n  \"b\"\n}");
        assert!(said.len() == 1 && said[0].starts_with("[a.json can't be read any more. line 4:") && said[0].contains("\n>    4| }"), "{said:?}");
        // still broken, elsewhere: it isn't taken for having been so before
        let said = write(&a, Some("{\n  \"a\": 1,\n  \"b\"\n}"), "{\n  \"a\": ,\n  \"b\": 2\n}");
        assert!(said.len() == 1 && said[0].contains("line 2"), "{said:?}");
        // one that was broken before the job came is none of its doing
        assert!(write(&b, Some("a {"), "a { color: red;").is_empty());
        let said = u.at_the_end().unwrap();
        assert!(said.contains("a.json can't be read") && !said.contains("b.css"), "{said}");
        assert!(u.at_the_end().is_none(), "said once");
        // broken again after that: said again
        let mut write = |p: &Path, now: &str| {
            std::fs::write(p, now).unwrap();
            u.after(vec![(p.to_path_buf(), "a.json".into(), Some(String::new()))], None)
        };
        assert_eq!(write(&a, "{").len(), 1);
        assert!(write(&a, "{}").is_empty());
        assert!(u.at_the_end().is_none());
        // (a file that isn't whole yet)
        std::fs::write(&a, "{").unwrap();
        assert!(u.after(vec![(a.clone(), "a.json".into(), None)], Some(&a)).is_empty());
        std::fs::remove_dir_all(&d).unwrap();
    }
}
