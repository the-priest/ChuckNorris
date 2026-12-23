//! Whose turn it is to look, and who changes the file, are two questions.

use chuck_daemon::{always::Turn, look, now, Inbox, Registry};
use std::time::{Duration, Instant};

/// Once they shared a lock: every look at a reminder stood still for three
/// seconds, and the window with it. (A program of its own: it sets HOME.)
#[test]
fn the_one_whose_turn_it_is_waits_for_nobody() {
    let d = std::env::temp_dir().join(format!("chuck-turn-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::env::set_var("HOME", &d);
    let _mine = Turn::take().expect("nobody else has it");
    assert!(Turn::take().is_none(), "one at a time");
    let mut r = Registry::load(&Registry::default_path());
    let t0 = Instant::now();
    let id = r.add("tea", serde_json::json!({"at": now() + 0.2}), "tea", "", "remind", 0).id();
    std::thread::sleep(Duration::from_millis(300));
    let due = r.seen(look(r.specs(&[], false)));
    assert_eq!(due.iter().map(|(i, _)| *i).collect::<Vec<_>>(), [id]);
    assert!(r.fired(id).is_some() && r.items.is_empty());
    Inbox::load(&Inbox::default_path(), 5).add("tea", "", "tea", Default::default());
    assert!(t0.elapsed() < Duration::from_secs(2), "{:?}", t0.elapsed());
    let _ = std::fs::remove_dir_all(d);
}
