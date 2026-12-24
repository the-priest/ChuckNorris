//! The real window: a conversation gets a name of its own and keeps it, a
//! deleted one is gone from the disk and comes back with everything in it.
//! Needs a display (`xvfb-run`); without one it says so and passes.

use chuck_model::Scripted;
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-names-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let proj = home.join("code/demo");
    std::fs::create_dir_all(&proj).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    let chats = home.join(".local/share/chucknorris/fleet-chats");
    let kept = move || -> Vec<Value> {
        std::fs::read_dir(&chats).into_iter().flatten().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json"))
            .filter_map(|e| serde_json::from_slice(&std::fs::read(e.path()).ok()?).ok()).collect()
    };
    // looked at from outside the window: is there a moment when only the other one is on the disk?
    let look = kept.clone();
    // (as long as the window is there: a slow computer takes its time to open one)
    let (over, seen) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let (o, s) = (over.clone(), seen.clone());
    let watch = std::thread::spawn(move || while !o.load(Ordering::SeqCst) && !s.load(Ordering::SeqCst) {
        std::thread::sleep(std::time::Duration::from_millis(5));
        let all = look();
        s.store(all.len() == 1 && all[0].to_string().contains("a third thing"), Ordering::SeqCst);
    });
    let model = Scripted::new().respond(|r| {
        let last = r.messages.last().map(|m| m["content"].to_string()).unwrap_or_default();
        format!("Heard: {}.", if last.contains("second thing") { "two" } else if last.contains("third thing") { "three" } else { "one" })
    });
    let then = [(900, "till Heard: one."), (1000, "idle"), (1500, "rename first thing as The  printer"), (1800, "say and the second thing"),
                (1900, "till Heard: two."), (2000, "idle"), (3000, "new"), (3200, "say a third thing"), (3300, "till Heard: three."), (3400, "idle"),
                (4300, "delete printer"), (4900, "back"), (5300, "open printer"), (5600, "delete third thing"), (5900, "rename printer as Printer, solved")]
        .map(|(ms, s)| (ms, s.to_string())).to_vec();
    let code = chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(model)), folder: Some(proj), send: Some("the first thing".into()),
                                                 shot: Some((home.join("end.png"), 6300)), width: 1280, height: 860, then, ..Default::default() });
    assert_eq!(code, 0);
    over.store(true, Ordering::SeqCst);
    watch.join().unwrap();
    assert!(seen.load(Ordering::SeqCst), "deleted, it is gone from the disk");
    let all = kept();
    assert_eq!(all.len(), 1, "one came back, one stays deleted: {all:#?}");
    let c = &all[0];
    assert_eq!(c["name"], "Printer, solved");
    for said in ["the first thing", "Heard: one.", "and the second thing", "Heard: two."] {
        assert!(c["entries"].to_string().contains(said), "{said}: {c:#?}");
    }
    let _ = std::fs::remove_dir_all(home);
    println!("names, and undo: ok");
}
