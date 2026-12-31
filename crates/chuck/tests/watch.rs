//! `chuck watch`: what is due is done with no window open, once, and not
//! while a window has the turn.

use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

struct Running(Child);
impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn chuck(home: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_chuck"));
    // (no AI's key, no desktop: the test's own home, and nothing of this computer's)
    c.env_clear().env("HOME", home).env("PATH", "/usr/bin:/bin").env("CHUCK_WATCH_SECONDS", "1").stdin(Stdio::null());
    // (nothing on Windows gets far without knowing where that is)
    #[cfg(windows)]
    c.envs(["SystemRoot", "PATH", "TEMP", "TMP"].iter().filter_map(|k| Some((k, std::env::var_os(k)?))));
    c
}

fn watch(home: &Path) -> Running {
    Running(chuck(home).arg("watch").stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap())
}

fn inbox(home: &Path) -> Vec<Value> {
    std::fs::read_to_string(home.join(".config/chucknorris/inbox.json")).ok()
        .and_then(|t| serde_json::from_str::<Vec<Value>>(&t).ok()).unwrap_or_default()
}

fn wait(what: &str, mut f: impl FnMut() -> bool) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed() < Duration::from_secs(20), "waited for {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn home(name: &str) -> PathBuf {
    let h = std::env::temp_dir().join(format!("chuck-watch-{name}-{}", std::process::id()));
    let cfg = h.join(".config/chucknorris");
    std::fs::create_dir_all(&cfg).unwrap();
    std::fs::write(cfg.join("daemons.json"), json!({"next_id": 3, "items": [
        {"id": 1, "name": "bank", "when": {"at": 1000.0}, "brief": "call the bank", "folder": "", "kind": "remind", "quota": 0,
         "enabled": true, "last_run": 0, "runs": 0, "state": {}},
        {"id": 2, "name": "sort", "when": {"every": 86400}, "brief": "sort my Downloads", "folder": "", "kind": "job", "quota": 0,
         "enabled": true, "last_run": 1000, "runs": 0, "state": {}}]}).to_string()).unwrap();
    h
}

#[test]
fn it_reminds_and_runs_jobs_with_no_window_and_only_once() {
    let h = home("runs");
    let first = watch(&h);
    wait("both reports", || inbox(&h).len() == 2);
    // a second one has nothing to do
    let second = chuck(&h).arg("watch").output().unwrap();
    assert!(!second.status.success() && String::from_utf8_lossy(&second.stderr).contains("running already"), "{second:?}");
    let status = chuck(&h).args(["watch", "status"]).output().unwrap();
    assert!(String::from_utf8_lossy(&status.stdout).contains(&format!("running now ({})", first.0.id())), "{status:?}");
    std::thread::sleep(Duration::from_millis(2500));
    let all = inbox(&h);
    assert_eq!(all.len(), 2, "each fired once: {all:?}");
    assert!(all.iter().any(|i| i["daemon"] == "reminder" && i["report"] == "call the bank"));
    // with no AI connected, the job says so instead of vanishing
    assert!(all.iter().any(|i| i["daemon"] == "sort" && i["report"].as_str().unwrap().contains("couldn't start")), "{all:?}");
    let left: Value = serde_json::from_str(&std::fs::read_to_string(h.join(".config/chucknorris/daemons.json")).unwrap()).unwrap();
    assert_eq!(left["items"].as_array().unwrap().len(), 1, "a one-time reminder is done: {left}");
    assert_eq!(left["items"][0]["runs"], 1);
    drop(first);
    let _ = std::fs::remove_dir_all(&h);
}

#[test]
fn a_window_that_is_open_does_it_instead() {
    let h = home("yields");
    let lock = std::fs::File::create(h.join(".config/chucknorris/turn.lock")).unwrap();
    lock.try_lock().unwrap();
    let w = watch(&h);
    std::thread::sleep(Duration::from_millis(2500));
    assert!(inbox(&h).is_empty(), "the window has them");
    drop(lock);
    wait("its turn", || inbox(&h).len() == 2);
    drop(w);
    let _ = std::fs::remove_dir_all(&h);
}
