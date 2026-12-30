//! Files that are never half written, never lost to another Chuck writing at
//! the same moment, and never thrown away because they couldn't be read.

use chuck_win::names::Real;
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// What couldn't be written, and why.
static TROUBLE: Mutex<BTreeMap<PathBuf, String>> = Mutex::new(BTreeMap::new());

/// Why something of Chuck's own can't be kept just now, if so. What is
/// written after all is no trouble any more.
pub fn trouble() -> Option<String> {
    TROUBLE.lock().ok()?.values().next().cloned()
}

/// What the system says when a file can't be written, in plain words.
pub fn plain(e: &std::io::Error) -> String {
    match e.kind() {
        ErrorKind::StorageFull => "the disk is full".into(),
        ErrorKind::QuotaExceeded => "your share of the disk is used up".into(),
        ErrorKind::ReadOnlyFilesystem => "the disk can be read but not written to".into(),
        ErrorKind::PermissionDenied => "the folder doesn't let it be written".into(),
        _ => e.to_string(),
    }
}

/// Write all of `path` or nothing of it, readable only by its owner. A link
/// stays a link: what it points at is replaced.
pub fn write_whole(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let r = whole(path, data);
    if let Ok(mut t) = TROUBLE.lock() {
        match &r {
            Ok(()) => { t.remove(path); }
            Err(e) => { t.insert(path.to_path_buf(), plain(e)); }
        }
    }
    r
}

fn whole(path: &Path, data: &[u8]) -> std::io::Result<()> {
    static N: AtomicU64 = AtomicU64::new(0);
    let real = if path.is_symlink() { path.real().unwrap_or_else(|_| path.to_path_buf()) } else { path.to_path_buf() };
    if let Some(d) = real.parent() {
        std::fs::create_dir_all(d)?;
    }
    // (a name of its own: the window and a terminal may both be writing)
    let name = real.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let tmp = real.with_file_name(format!(".{name}.{}-{}.tmp", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
    crate::write_private(&tmp, data).and_then(|()| std::fs::rename(&tmp, &real)).inspect_err(|_| {
        let _ = std::fs::remove_file(&tmp);
    })
}

/// Keep a copy of a file that can't be read, before something is written in
/// its place. -> where it is (the same damage is kept once).
pub fn set_aside(path: &Path) -> Option<PathBuf> {
    let raw = std::fs::read(path).ok()?;
    if raw.iter().all(|b| b.is_ascii_whitespace() || *b == 0) {
        return None;
    }
    let name = path.file_name()?.to_string_lossy().into_owned();
    let begins = format!("{name}.bad-");
    let kept = std::fs::read_dir(path.parent()?).ok()?.flatten()
        .find(|e| e.file_name().to_string_lossy().starts_with(&begins) && std::fs::read(e.path()).is_ok_and(|b| b == raw));
    if let Some(k) = kept {
        return Some(k.path());
    }
    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let bad = (0..).map(|n| path.with_file_name(if n == 0 { format!("{begins}{ts}") } else { format!("{begins}{ts}-{n}") })).find(|p| !p.exists())?;
    crate::write_private(&bad, &raw).ok().map(|()| bad)
}

/// Something in Chuck's own folder that isn't a file, but a pipe or the like, would have it wait for ever: out of the way.
/// (First thing in `main`.) Windows has no such things in folders.
#[cfg(windows)]
pub fn only_files() {}

/// Something in Chuck's own folder that isn't a file is moved out of the way.
#[cfg(unix)]
pub fn only_files() {
    use std::os::unix::fs::FileTypeExt;
    for e in std::fs::read_dir(crate::settings::config_dir()).into_iter().flatten().flatten() {
        if e.path().metadata().is_ok_and(|m| m.file_type().is_fifo() || m.file_type().is_socket() || m.file_type().is_char_device()) {
            let _ = std::fs::rename(e.path(), e.path().with_file_name(format!("{}.bad-{}", e.file_name().to_string_lossy(), std::process::id())));
        }
    }
}

/// What a JSON file holds. None: it isn't there, or can't be read (then a
/// copy of it is set aside).
pub fn read_json(path: &Path) -> Option<Value> {
    let raw = std::fs::read(path).ok()?;
    let v = serde_json::from_slice(&raw).ok();
    if v.is_none() {
        set_aside(path);
    }
    v
}

/// A file held for a change; let go when it is dropped.
pub struct Held {
    _lock: std::fs::File,
    path: PathBuf,
}

thread_local! {
    /// What this thread let go of last, and when.
    static LET_GO: std::cell::RefCell<Option<(PathBuf, Instant)>> = const { std::cell::RefCell::new(None) };
}

impl Drop for Held {
    fn drop(&mut self) {
        let path = std::mem::take(&mut self.path);
        let _ = LET_GO.try_with(|l| *l.borrow_mut() = Some((path, Instant::now())));
    }
}

/// Longer than `wait_lock` sleeps between two looks.
const A_TURN: Duration = Duration::from_millis(8);

/// Hold `path` for a change (read, change, write) that no other Chuck may
/// come between; let go when it is dropped. None: whoever has it has been
/// stuck for a quarter of a minute (a change takes a moment, on a slow disk
/// a second), or nothing can be written there.
pub fn hold(path: &Path) -> Option<Held> {
    // (who has just had it lets those who wait go first: they'd never get it from one that takes it again and again)
    let just = LET_GO.with(|l| l.borrow().as_ref().filter(|l| l.0 == path).map(|l| l.1.elapsed()));
    if let Some(rest) = just.and_then(|t| A_TURN.checked_sub(t)) {
        std::thread::sleep(rest);
    }
    if let Some(d) = path.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let f = std::fs::File::options().create(true).truncate(false).write(true).open(path.with_extension("lock")).ok()?;
    crate::wait_lock(&f, Duration::from_secs(15)).then(|| Held { _lock: f, path: path.to_path_buf() })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On a slow disk every change takes long, and one that has much to change takes the file again at once.
    #[test]
    fn everybody_gets_a_turn() {
        use std::sync::atomic::AtomicBool;
        let d = std::env::temp_dir().join(format!("chuck-turns-{}", std::process::id()));
        let (p, done) = (d.join("x.json"), AtomicBool::new(false));
        let slow = || std::thread::sleep(Duration::from_millis(40));
        let longest = std::thread::scope(|s| {
            for _ in 0..2 {
                s.spawn(|| while !done.load(Ordering::Relaxed) {
                    let _held = hold(&p).expect("a turn");
                    slow();
                });
            }
            slow();
            let waits: Vec<Duration> = (0..12).map(|_| {
                let t = Instant::now();
                let got = hold(&p).is_some();
                assert!(got || done.swap(true, Ordering::Relaxed));
                t.elapsed()
            }).collect();
            done.store(true, Ordering::Relaxed);
            waits.into_iter().max().unwrap()
        });
        // (two before it, 40 ms each; the rest is for a busy computer)
        assert!(longest < Duration::from_secs(3), "waited {longest:?}");
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn whole_or_not_at_all_and_nothing_thrown_away() {
        let d = std::env::temp_dir().join(format!("chuck-whole-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let p = d.join("a/x.json");
        write_whole(&p, b"{\"a\": 1}").unwrap();
        assert_eq!(read_json(&p).unwrap()["a"], 1);
        // many at once: always one of them, whole
        std::thread::scope(|s| {
            for t in 0..4 {
                let p = &p;
                s.spawn(move || (0..15).for_each(|_| {
                    write_whole(p, format!("[{}]", vec![t.to_string(); 3000].join(",")).as_bytes()).unwrap();
                    assert_eq!(read_json(p).unwrap().as_array().unwrap().len(), 3000);
                }));
            }
        });
        let left = || std::fs::read_dir(d.join("a")).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect::<Vec<_>>();
        assert_eq!(left(), ["x.json"]);
        // damaged: a copy is kept, once, whatever is in it
        std::fs::write(&p, b"{\"a\": \xff\xfe").unwrap();
        assert!(read_json(&p).is_none() && read_json(&p).is_none());
        let bad: Vec<String> = left().into_iter().filter(|n| n.contains(".bad-")).collect();
        assert_eq!(bad.len(), 1, "{bad:?}");
        assert_eq!(std::fs::read(d.join("a").join(&bad[0])).unwrap(), b"{\"a\": \xff\xfe");
        // an empty file has nothing worth keeping
        std::fs::write(&p, "").unwrap();
        assert!(read_json(&p).is_none() && left().len() == 2, "{:?}", left());
        // a link into somebody's dotfiles stays one
        std::fs::create_dir_all(d.join("dots")).unwrap();
        std::fs::write(d.join("dots/s.json"), "{}").unwrap();
        chuck_win::names::symlink(d.join("dots/s.json"), d.join("s.json")).unwrap();
        write_whole(&d.join("s.json"), b"[7]").unwrap();
        assert!(d.join("s.json").is_symlink() && std::fs::read(d.join("dots/s.json")).unwrap() == b"[7]");
        let _ = std::fs::remove_dir_all(d);
    }
}
