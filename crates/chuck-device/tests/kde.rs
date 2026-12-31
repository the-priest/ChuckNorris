//! A real KDE desktop on Wayland: seen, and used with mouse and keyboard, without a question. Only where there is one to
//! be used: `CHUCK_KDE=1` in a session of its own (tools/kde.sh makes one).
//! (KDE is a desktop of Linux.)
#![cfg(unix)]

use chuck_device::desk::play::{play, Around};
use chuck_device::desk::stage::Stage;
use chuck_device::desk::{names, pick, Desk};
use chuck_device::screen::{parse, Shot};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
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
                 &Around { seen: &seen, view: &v, alive: &|| true, stop: &|| false, read: &|_| String::new(), says: &|_| false, drawn: &|_| None, sure: false });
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

/// Between the look and the click a window came over it: nothing is clicked, and nothing typed into whatever that is.
#[test]
fn what_came_over_it_meanwhile_is_not_clicked() {
    if std::env::var_os("CHUCK_KDE").is_none() {
        return;
    }
    let mut d = Desk::own().unwrap();
    let to = std::env::temp_dir().join(format!("chuck-kde-over-{}", std::process::id()));
    let _ = std::fs::remove_file(&to);
    let term = |title: &str, size: &str, sh: &str| Command::new("foot").args(["-T", title, "-W", size, "sh", "-c", sh]).env("OUT", &to).spawn().unwrap();
    let mut below = term("below", "70x20", "for i in $(seq 18); do echo \"line $i of the one that is meant\"; done; cat");
    std::thread::sleep(Duration::from_millis(1300));
    let (p, v) = d.look_well(None).unwrap();
    let shot = std::env::temp_dir().join(format!("chuck-kde-over-{}.png", std::process::id()));
    chuck_device::screen::keep(&p, &shot).unwrap();
    let w = pick(&d.windows().unwrap(), "below").unwrap().clone();
    let at = (w.x + w.w / 2 - 60, w.y + w.h / 2);
    let seen = Shot { path: shot.clone(), width: p.w, height: p.h, scale: 1.0, words: vec![], read: false, view: v.clone() };
    let acts = parse(&format!("click {},{}\ntype rm -rf everything\npress enter", at.0, at.1)).unwrap();
    let go = |d: &mut Desk| play(d, &acts, &Around { seen: &seen, view: &v, alive: &|| true, stop: &|| false, read: &|_| String::new(), says: &|_| false, drawn: &|_| None, sure: true });
    let mut over = term("over", "90x26", "for i in $(seq 24); do echo \"######## $i\"; done; cat > $OUT");
    std::thread::sleep(Duration::from_millis(1300));
    let r = go(&mut d);
    println!("covered: {:?} {:?}", r.stopped, r.did);
    assert!(r.stopped.as_ref().is_some_and(|s| s.contains("“over” lies at")) && r.did.is_empty(), "{:?}", r.stopped);
    let _ = (over.kill(), over.wait());
    assert_eq!(std::fs::read_to_string(&to).unwrap_or_default(), "", "nothing was typed into it");
    std::thread::sleep(Duration::from_millis(600));
    // (gone again: as it was)
    let r = go(&mut d);
    println!("free: {:?} {:?}", r.stopped, r.did.len());
    assert!(r.stopped.is_none() && r.did.len() == 3, "{:?}", r.stopped);
    let _ = (below.kill(), below.wait(), std::fs::remove_file(&shot), std::fs::remove_file(&to));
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
    let mut g = Command::new(py).arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/game.py")).envs(s.env()).env("PYTHONUNBUFFERED", "1").stdout(std::process::Stdio::piped()).spawn().unwrap();
    std::thread::sleep(Duration::from_millis(2500));
    let from = Instant::now();
    let mut desk = s.desk.lock().unwrap();
    let (p, v) = desk.look(None).unwrap();
    let seen = Shot { path: "".into(), width: p.w, height: p.h, scale: 1.0, words: vec![], read: false, view: Default::default() };
    let r = play(&mut desk, &parse("click 540,40\npress space\nwait 900ms").unwrap(), &Around { seen: &seen, view: &v, alive: &|| true, stop: &|| false, read: &|_| String::new(), says: &|_| false, drawn: &|_| None, sure: false });
    println!("{:?} {:?}", r.stopped, r.did.iter().map(|d| (d.act.clone(), d.change.map(|c| c.share))).collect::<Vec<_>>());
    println!("{:?}", s.beat.as_ref().map(|b| b.since(from)));
    assert!(r.did[0].change.is_some_and(|c| c.share > 0.01));
    println!("on the desktop: {}", names(&Desk::own().unwrap().windows().unwrap()));
    assert_eq!(desk.arrives(), (true, true));
    let _ = (g.kill(), std::fs::remove_dir_all(&dir));
    let said = String::from_utf8_lossy(&g.wait_with_output().unwrap().stdout).into_owned();
    assert!(said.contains("jump"), "the key arrived: {said}");
}

/// A game as most are: it waits for the screen with every picture, and looks once for each whether a key is down.
struct Vsync {
    pictures: Arc<AtomicUsize>,
    taps: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
}

impl Vsync {
    fn on(s: &Stage) -> Vsync {
        use x11rb::connection::Connection;
        use x11rb::protocol::present::{self, ConnectionExt as _};
        use x11rb::protocol::xproto::*;
        use x11rb::protocol::Event;
        let ticket = s.env().into_iter().find(|e| e.0 == "XAUTHORITY").unwrap().1;
        let b = std::fs::read(ticket).unwrap();
        let (c, _) = chuck_device::desk::x11::connect(Some(&s.display), Some(&b[b.len() - 16..])).unwrap();
        let v = Vsync { pictures: Default::default(), taps: Default::default(), stop: Default::default() };
        let (pictures, taps, stop) = (v.pictures.clone(), v.taps.clone(), v.stop.clone());
        std::thread::spawn(move || {
            let (root, visual, depth) = { let r = &c.setup().roots[0]; (r.root, r.root_visual, r.root_depth) };
            let (w, gc, eid) = (c.generate_id().unwrap(), c.generate_id().unwrap(), c.generate_id().unwrap());
            c.create_window(depth, w, root, 0, 0, 640, 360, 0, WindowClass::INPUT_OUTPUT, visual, &CreateWindowAux::new().event_mask(EventMask::KEY_PRESS | EventMask::KEY_RELEASE | EventMask::EXPOSURE)).unwrap();
            c.map_window(w).unwrap();
            c.create_gc(gc, w, &CreateGCAux::new()).unwrap();
            c.present_query_version(1, 2).unwrap().reply().unwrap();
            c.present_select_input(eid, w, present::EventMask::COMPLETE_NOTIFY).unwrap();
            let maps: Vec<u32> = (0..3).map(|_| { let p = c.generate_id().unwrap(); c.create_pixmap(depth, p, w, 640, 360).unwrap(); p }).collect();
            let (mut n, mut msc, mut down, mut was) = (0usize, 0u64, false, false);
            while !stop.load(Ordering::Relaxed) {
                // (once for each picture, what is pressed now: what came and went in between is never seen)
                was = down && { if !was { taps.fetch_add(1, Ordering::Relaxed); } true };
                let p = maps[n % 3];
                let colour = 0x102030 + (n as u32 % 200) * 0x100 + taps.load(Ordering::Relaxed) as u32 * 0x300000;
                c.change_gc(gc, &ChangeGCAux::new().foreground(colour)).unwrap();
                c.poly_fill_rectangle(p, gc, &[Rectangle { x: 0, y: 0, width: 640, height: 360 }]).unwrap();
                c.present_pixmap(w, p, n as u32, 0, 0, 0, 0, 0, 0, 0, 0, msc + 1, 0, 0, &[]).unwrap();
                c.flush().unwrap();
                loop {
                    match c.wait_for_event() {
                        Ok(Event::KeyPress(_)) => down = true,
                        Ok(Event::KeyRelease(_)) => down = false,
                        Ok(Event::PresentCompleteNotify(e)) if e.serial == n as u32 => { msc = e.msc; break }
                        Ok(_) => {}
                        Err(_) => return,
                    }
                }
                n += 1;
                pictures.fetch_add(1, Ordering::Relaxed);
            }
        });
        v
    }
    fn a_second(&self) -> usize {
        let was = self.pictures.load(Ordering::Relaxed);
        std::thread::sleep(Duration::from_secs(3));
        (self.pictures.load(Ordering::Relaxed) - was) / 3
    }
}

impl Drop for Vsync {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// The user's own window (Chuck's, most of the time) lies over the game: it is played all the same, at full speed.
#[test]
fn a_game_that_is_covered_is_played_all_the_same() {
    if std::env::var_os("CHUCK_KDE").is_none() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("chuck-kde-covered-{}", std::process::id()));
    let s = Stage::open(&dir, (640, 360), false).unwrap();
    assert!(s.seen);
    let g = Vsync::on(&s);
    std::thread::sleep(Duration::from_millis(800));
    let press = |g: &Vsync| {
        let mut desk = s.desk.lock().unwrap();
        let (p, v) = desk.look(None).unwrap();
        let seen = Shot { path: "".into(), width: p.w, height: p.h, scale: 1.0, words: vec![], read: false, view: Default::default() };
        let (was, from) = (g.taps.load(Ordering::Relaxed), Instant::now());
        let r = play(&mut desk, &parse("press down\npress down\npress enter\npress up").unwrap(), &Around { seen: &seen, view: &v, alive: &|| true, stop: &|| false, read: &|_| String::new(), says: &|_| false, drawn: &|t| s.beat.as_ref().map(|b| b.count(t)), sure: false });
        assert!(r.stopped.is_none(), "{:?}", r.stopped);
        println!("  4 taps in {} ms", from.elapsed().as_millis());
        std::thread::sleep(Duration::from_millis(100));
        g.taps.load(Ordering::Relaxed) - was
    };
    let (free, taps) = (g.a_second(), press(&g));
    println!("in the open: {free} pictures a second, {taps} of 4 taps seen");
    let mut over = Command::new("foot").args(["--fullscreen", "-T", "over it", "sh", "-c", "while true; do date; sleep 0.1; done"]).spawn().unwrap();
    std::thread::sleep(Duration::from_millis(1500));
    println!("on the desktop: {}", names(&Desk::own().unwrap().windows().unwrap()));
    let (covered, seen) = (g.a_second(), press(&g));
    println!("covered: {covered} pictures a second, {seen} of 4 taps seen");
    let _ = (over.kill(), over.wait());
    let js = dir.join("away.js");
    std::fs::write(&js, "workspace.windowList().filter(w => w.resourceClass == 'org.freedesktop.xwayland' || w.caption.includes('Xwayland')).forEach(w => { w.minimized = true })").unwrap();
    let ask = |at: &str, what: &str, args: &[String]| Command::new("dbus-send").args(["--session", "--print-reply", "--dest=org.kde.KWin", at, what]).args(args).status().unwrap();
    ask("/Scripting", "org.kde.kwin.Scripting.loadScript", &[format!("string:{}", js.display())]);
    ask("/Scripting", "org.kde.kwin.Scripting.start", &[]);
    std::thread::sleep(Duration::from_millis(1200));
    let (away, blind) = (g.a_second(), press(&g));
    println!("on the desktop: {}", names(&Desk::own().unwrap().windows().unwrap()));
    println!("put away: {away} pictures a second, {blind} of 4 taps seen");
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!((taps, seen, blind), (4, 4, 4));
    assert!(free >= 30 && covered >= 30 && away >= 30, "{free} {covered} {away}");
}
