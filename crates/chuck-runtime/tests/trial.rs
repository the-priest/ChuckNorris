//! Chuck tries a game out: starts it on a stage of its own, plays it, reads what it says, finds the crash, puts it right,
//! and does the very same once more. A real program, a real X server, real keys. Needs Xvfb and Python's Tk.

use chuck_model::Scripted;
use chuck_runtime::{Event, Events, Job, Outcome, Runtime, RuntimeConfig};
use std::process::{Command, Stdio};
use std::sync::Arc;

fn python() -> Option<&'static str> {
    let there = |b: &str| std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(b).is_file()));
    let py = ["python3", "/usr/bin/python3", "/usr/bin/python3.12"].into_iter().find(|p| Command::new(p).args(["-c", "import tkinter"]).stderr(Stdio::null()).status().is_ok_and(|s| s.success()));
    let r = py.filter(|_| there("Xvfb"));
    if r.is_none() { eprintln!("skipped: no Xvfb, or no Tk") }
    r
}

fn play(name: &str, ask: &str, replies: Vec<String>) -> (Outcome, Vec<Event>, Vec<String>) {
    play_in(name, ask, chuck_sandbox::Access::Full, replies)
}

fn play_in(name: &str, ask: &str, access: chuck_sandbox::Access, replies: Vec<String>) -> (Outcome, Vec<Event>, Vec<String>) {
    let base = std::env::temp_dir().join(format!("chuck-trial-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let dir = base.join("work");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/../chuck-device/tests/game.py"), dir.join("game.py")).unwrap();
    let model = Arc::new(Scripted::new().replies(replies));
    let (tx, rx) = std::sync::mpsc::channel();
    let cfg = RuntimeConfig { store: base.join("store"), data: base.join("data"), prove: true, access, ..RuntimeConfig::default() };
    let r = Runtime::new(model.clone(), cfg, Events(Some(tx))).run(Job::new(ask, &dir));
    let heard = model.seen.lock().unwrap().iter().map(|r| r.messages.iter().rev().find(|m| m["role"] == "user").map(|m| match m["content"].as_str() {
        Some(t) => t.to_string(),
        None => m["content"].as_array().into_iter().flatten().filter_map(|p| p["text"].as_str()).collect::<Vec<_>>().join("\n"),
    }).unwrap_or_default()).collect::<Vec<_>>();
    if std::env::var_os("CHUCK_TRIAL_TELL").is_some() { heard.iter().for_each(|h| println!("────────\n{h}")) }
    let _ = std::fs::remove_dir_all(&base);
    (r.outcome, rx.try_iter().collect(), heard)
}

#[test]
fn a_crash_is_found_put_right_and_played_again() {
    let Some(py) = python() else { return };
    let (o, events, heard) = play("crash", "my game crashes sometimes, find out why and fix it", vec![
        format!("```criteria\n- it doesn't crash :: verify: ! grep -q string_at game.py\n```\n```try start {py} game.py 640x360 hidden```"),
        "```try\nclick 540,40\npress space\nhold d 300ms\npress z\npress c\nclick 5,5\n```".into(),
        "It is the key c.\n```edit game.py\n<<<<<<< SEARCH\n import ctypes; ctypes.string_at(0)\n=======\n pass\n>>>>>>> REPLACE\n```\n```try again```\n```try report```\n```try stop```".into(),
        "```done\nThe key c crashed it: it read from address 0. That is gone, and the same keys work now.\n```".into(),
    ]);
    assert!(matches!(&o, Outcome::Done { summary } if !summary.contains("Not tried")), "{o:?}\n{}", heard.last().unwrap());
    let has = |i: usize, all: &[&str]| for w in all { assert!(heard[i].contains(w), "reply {i} lacks {w:?}:\n{}", heard[i]) };
    has(1, &["its window came after", "running for", "pictures a second", "memory", "ready", "HOW IT LOOKS NOW (640x360"]);
    has(2, &["click 540,40  -> ", "of the screen changed", "press z  -> ", "IT ENDED: it crashed (SIGSEGV", "The last things done before that", "press c", "!! ERROR: about to dereference null", "Fatal Python error", "started", "try again"]);
    assert!(!heard[2].contains("click 5,5  ->"), "nothing is done to what is gone");
    // (a slow computer may get the last click in before the program is gone)
    assert!(heard[3].contains("all 5 things done once more") || heard[3].contains("all 6 things done once more"), "{}", heard[3]);
    has(3, &["started anew, and all ", "TRIED OUT", "running for", "you: press c", "[stopped]"]);
    // the user sees each step as a picture
    let cards: Vec<_> = events.iter().filter_map(|e| if let Event::Browsed { engine, errors, shot, .. } = e { Some((engine.clone(), errors.len(), shot.is_some())) } else { None }).collect();
    assert!(cards.len() >= 3 && cards[0] == ("tried-out".into(), 0, true) && cards[1].1 > 0, "{cards:?}");
}

#[test]
fn a_hang_is_seen_for_what_it_is() {
    let Some(py) = python() else { return };
    let (_, _, heard) = play("hang", "why does it hang?", vec![
        format!("```try start {py} game.py 640x360 hidden trace```"),
        "```try\npress h\nclick 540,40\npress space\nclick 100,100\n```".into(),
        "```try inside```\n```try log slow```".into(),
        "It sleeps for a minute in `down` when h is pressed.".into(),
    ]);
    assert!(heard[2].contains("NOTHING changed on the screen") && heard[2].contains("IT SEEMS TO HANG") && heard[2].contains("entering the slow part"), "{}", heard[2]);
    assert!(heard[3].contains("Where each thread is now") && heard[3].contains("Over time") && heard[3].contains("entering the slow part"), "{}", heard[3]);
}

#[test]
fn a_reflex_and_random_play_from_a_job() {
    let Some(py) = python() else { return };
    let (_, _, heard) = play("reflex", "how far does it get?", vec![
        format!("```try start {py} game.py 640x360 hidden```"),
        "```try\nclick 540,40\nwhen 215,285 dark press space for 6s\nwatch 1s 4\n```".into(),
        "```try\nwild 3s seed=5\n```\n```try report```".into(),
        "It gets far.".into(),
    ]);
    assert!(heard[2].contains("watched live") && heard[2].contains("`press space`") && heard[2].contains("WATCHED: 4 pictures"), "{}", heard[2]);
    assert!(heard[3].contains("things at random, seed=5") && heard[3].contains("you: wild 3000ms seed=5"), "{}", heard[3]);
}

/// In a sandbox nothing of the user's screen can be reached, but the stage can. And it outlives the thread that opened it.
#[test]
fn it_is_played_in_a_sandbox_too() {
    let Some(py) = python() else { return };
    if chuck_sandbox::jail_here().is_err() {
        eprintln!("skipped: no jail here");
        return;
    }
    let (_, _, heard) = play_in("jail", "try the game", chuck_sandbox::Access::Sandbox, vec![
        format!("```try start {py} game.py 640x360 hidden```"),
        "```try\nclick 540,40\nuntil says \"started\" 3s\n```\n```try inside```".into(),
        "It works.".into(),
    ]);
    assert!(heard[1].contains("its window came after") && heard[1].contains("processor"), "{}", heard[1]);
    assert!(heard[2].contains("came after") && heard[2].contains("click 540,40 button 1"), "{}", heard[2]);
}

/// What it is told of playing comes with the first program, and once.
#[test]
fn how_to_play_is_told_once() {
    let Some(py) = python() else { return };
    let (_, _, heard) = play("told", "try the game twice", vec![
        format!("```try start {py} game.py 640x360 hidden```"),
        format!("```try start {py} game.py 640x360 hidden```"),
        "```try\npress space\n```\n```try stop```\n```try again```".into(),
        "Both ran.".into(),
    ]);
    assert!(heard[3].contains("[stopped]") && heard[3].contains("started anew, and all 1 things done once more"), "{}", heard[3]);
    let left = || Command::new("pgrep").args(["-f", "chuck-trial-.*-told"]).output().map(|o| String::from_utf8_lossy(&o.stdout).to_string()).unwrap_or_default();
    let t = std::time::Instant::now();
    while !left().is_empty() && t.elapsed().as_secs() < 8 { std::thread::sleep(std::time::Duration::from_millis(100)); }
    assert!(left().is_empty(), "nothing goes on after the job: {}", left());
    assert!(heard[1].contains("HOW TO PLAY IT") && !heard[2].contains("HOW TO PLAY IT") && heard[2].contains("its window came after"), "{}", heard[2]);
}

/// Which windows are open tells what somebody is at: nothing of it goes to the AI before they allowed a look.
#[test]
fn no_window_is_named_before_the_user_allowed_it() {
    let (_, _, heard) = play_in("asks", "which windows are open?", chuck_sandbox::Access::Guarded, vec![
        "```screen windows```".into(),
        "```try window nothing-is-called-that```".into(),
        "```screen window nothing-is-called-that```".into(),
        "I may not look.".into(),
    ]);
    for h in &heard[1..4] {
        assert!((h.contains("[refused") || h.contains("needs the user's yes")) && !h.contains("WINDOWS") && !h.contains("There are"), "{h}");
    }
}

/// The same key again and again is how a game is played, and no circle, as long as the game goes on.
#[test]
fn playing_on_is_no_circle() {
    let Some(py) = python() else { return };
    let mut replies = vec![format!("```try start {py} game.py 640x360 hidden```"), "```try\nclick 540,40\n```".into()];
    replies.extend((0..7).map(|_| "```try\npress space\nwait 300ms\n```".to_string()));
    replies.push("It gets far.".into());
    let (_, _, heard) = play("circle", "how far does it get?", replies);
    assert_eq!(heard.len(), 10);
    assert!(heard.iter().all(|h| !h.contains("going in circles")), "{}", heard.iter().find(|h| h.contains("going in circles")).unwrap());
}

/// Keys that do nothing: why is looked up at once, so that nobody has to guess. And what is meant is understood.
#[test]
fn keys_that_do_nothing_are_explained() {
    let Some(py) = python() else { return };
    let (_, _, heard) = play("dead", "play it", vec![
        format!("```try start {py} game.py 640x360 hidden```"),
        "```try\npress k\npress k\n```".into(),
        "```try look```\n```try\nlook\n```\n```bash\ntry report\n```\n```try window```".into(),
        "It does nothing with k.".into(),
    ]);
    assert!(heard[2].contains("NO KEY CHANGED ANYTHING THAT CAN BE SEEN. Looked into: the keys do arrive"), "{}", heard[2]);
    let h = &heard[3];
    assert!(h.matches("HOW IT LOOKS NOW").count() == 3 && h.contains("TRIED OUT") && !h.contains("command not found") && !h.contains("say how far"), "{h}");
}
