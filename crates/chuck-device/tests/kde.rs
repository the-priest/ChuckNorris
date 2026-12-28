//! A real KDE desktop on Wayland: seen, and used with mouse and keyboard, without a question. Only where there is one to
//! be used: `CHUCK_KDE=1` in a session of its own (tools/kde.sh makes one).

use chuck_device::desk::play::{play, Around};
use chuck_device::desk::{names, pick, Desk};
use chuck_device::screen::{parse, Shot};
use std::process::Command;
use std::time::{Duration, Instant};

#[test]
fn a_kde_desktop_is_seen_and_used() {
    if std::env::var_os("CHUCK_KDE").is_none() {
        eprintln!("skipped: not asked to use this desktop (CHUCK_KDE=1)");
        return;
    }
    let t = Instant::now();
    let mut d = Desk::own().unwrap();
    println!("open after {} ms", t.elapsed().as_millis());
    assert!(d.sees(), "KWin trusts it: no portal");
    let t = Instant::now();
    let (p, v) = d.look(None).unwrap();
    println!("all of it: {}x{} in {} ms, {v:?}", p.w, p.h, t.elapsed().as_millis());
    assert!(p.w >= 800 && p.h >= 600);
    let to = std::env::temp_dir().join(format!("chuck-kde-{}", std::process::id()));
    let _ = std::fs::remove_file(&to);
    // two terminals: one that keeps what is typed, one that is in front of it
    let term = |title: &str, sh: &str| Command::new("foot").args(["-T", title, "-W", "60x12", "sh", "-c", sh]).env("OUT", &to).spawn().unwrap();
    let mut a = term("kde-typed", "cat > $OUT");
    std::thread::sleep(Duration::from_millis(1200));
    let mut b = term("kde-other", "cat > /dev/null");
    std::thread::sleep(Duration::from_millis(1200));
    let t = Instant::now();
    let all = d.windows().unwrap();
    println!("windows in {} ms: {}", t.elapsed().as_millis(), names(&all));
    let w = pick(&all, "kde-typed").expect("it is in the list").clone();
    assert!(!w.active && w.w > 200 && w.pid == a.id(), "{w:?}");
    let t = Instant::now();
    let (p, v) = d.look(Some("kde-typed")).unwrap();
    println!("one window: {}x{} in {} ms, {v:?}", p.w, p.h, t.elapsed().as_millis());
    assert!((f64::from(p.w) * v.k - f64::from(w.w)).abs() < 2.0 && (f64::from(p.h) * v.k - f64::from(w.h)).abs() < 2.0, "the picture is of what is in it: {w:?}");
    let seen = Shot { path: "".into(), width: p.w, height: p.h, scale: 1.0, words: vec![], read: false, view: Default::default() };
    let text = "Hello, World! čćžšđ ČŽ 100% (a@b.hr) [x] {y} ~ | \\ €";
    let r = play(&mut d, &parse(&format!("click 100,60\ntype {text}\npress enter\ntype second\npress enter\nwait 200\npress ctrl+d")).unwrap(),
                 &Around { seen: &seen, view: &v, alive: &|| true, stop: &|| false, read: &|_| String::new(), says: &|_| false });
    assert!(r.stopped.is_none(), "{:?} {:?}", r.stopped, r.did);
    println!("{:?}", r.did.iter().map(|d| (d.act.clone(), d.at, d.change.map(|c| c.share))).collect::<Vec<_>>());
    assert!(r.did[1].change.is_some_and(|c| c.share > 0.0), "what was typed was seen to appear");
    let t = Instant::now();
    for _ in 0..20 { assert_eq!(d.spots(&[(f64::from(w.x + 250), f64::from(w.y + 100)), (f64::from(w.x + 300), f64::from(w.y + 120))]).unwrap()[1], d.spots(&[(f64::from(w.x + 300), f64::from(w.y + 120))]).unwrap()[0]); }
    println!("a spot in {:.1} ms", t.elapsed().as_secs_f64() * 25.0);
    let at = d.pointer().unwrap();
    assert!((at.0 - w.x - 100).abs() <= 2 && (at.1 - w.y - 60).abs() <= 2, "the mouse is where it was sent: {at:?}, {w:?}");
    for _ in 0..40 { if a.try_wait().unwrap().is_some() { break } std::thread::sleep(Duration::from_millis(50)); }
    assert_eq!(std::fs::read_to_string(&to).unwrap_or_default(), format!("{text}\nsecond\n"), "every letter, on the keyboard this user has");
    let _ = (b.kill(), b.wait(), a.kill(), std::fs::remove_file(&to));
}

/// The stage as the user sees it: a window on their desktop, that the program inside knows nothing of.
#[test]
fn a_stage_on_a_kde_desktop() {
    if std::env::var_os("CHUCK_KDE").is_none() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("chuck-kde-stage-{}", std::process::id()));
    let t = Instant::now();
    let s = chuck_device::desk::stage::Stage::open(&dir, (640, 360), false).unwrap();
    println!("a stage after {} ms, seen: {}, on the graphics card: {}", t.elapsed().as_millis(), s.seen, s.fast);
    assert!(s.seen, "the user can watch");
    let py = ["python3", "/usr/bin/python3", "/usr/bin/python3.12"].into_iter().find(|p| Command::new(p).args(["-c", "import tkinter"]).stderr(std::process::Stdio::null()).status().is_ok_and(|s| s.success())).unwrap();
    let mut g = Command::new(py).arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/game.py")).envs(s.env()).spawn().unwrap();
    std::thread::sleep(Duration::from_millis(2500));
    let from = Instant::now();
    let mut desk = s.desk.lock().unwrap();
    let (p, v) = desk.look(None).unwrap();
    let seen = Shot { path: "".into(), width: p.w, height: p.h, scale: 1.0, words: vec![], read: false, view: Default::default() };
    let r = play(&mut desk, &parse("click 540,40\npress space\nwait 900ms").unwrap(), &Around { seen: &seen, view: &v, alive: &|| true, stop: &|| false, read: &|_| String::new(), says: &|_| false });
    println!("{:?} {:?}", r.stopped, r.did.iter().map(|d| (d.act.clone(), d.change.map(|c| c.share))).collect::<Vec<_>>());
    println!("{:?}", s.beat.as_ref().map(|b| b.since(from)));
    assert!(r.did[0].change.is_some_and(|c| c.share > 0.01));
    println!("on the desktop: {}", names(&Desk::own().unwrap().windows().unwrap()));
    let _ = (g.kill(), g.wait(), std::fs::remove_dir_all(&dir));
}
