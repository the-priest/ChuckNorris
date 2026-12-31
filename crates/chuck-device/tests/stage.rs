//! A program on a stage of its own, played with real keys and a real mouse: what is done arrives, once and in order; what
//! came of it is seen; a reflex is quicker than any AI. Needs Xvfb and Python's Tk.
//! (A stage is a screen of X11.)
#![cfg(unix)]

use chuck_device::desk::play::{play, Around, Played};
use chuck_device::desk::probe::Probe;
use chuck_device::desk::stage::Stage;
use chuck_device::screen::{parse, Shot};
use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Game {
    dir: std::path::PathBuf,
    stage: Stage,
    child: std::process::Child,
    said: Arc<Mutex<Vec<String>>>,
    began: Instant,
}

impl Drop for Game {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// One after the other: how quick they are is part of what is tested.
static ONE: Mutex<()> = Mutex::new(());

fn game(name: &str) -> Option<Game> {
    let there = |b: &str| std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(b).is_file()));
    let py = ["python3", "/usr/bin/python3", "/usr/bin/python3.12"].into_iter().find(|p| Command::new(p).args(["-c", "import tkinter"]).stderr(Stdio::null()).status().is_ok_and(|s| s.success()));
    let Some(py) = py.filter(|_| there("Xvfb")) else {
        eprintln!("skipped: no Xvfb, or no Tk");
        return None;
    };
    let dir = std::env::temp_dir().join(format!("chuck-stage-{}-{name}", std::process::id()));
    let stage = Stage::open(&dir, (640, 360), true).unwrap();
    let mut child = Command::new(py).arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/game.py")).envs(stage.env()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
    let said: Arc<Mutex<Vec<String>>> = Arc::default();
    let (s2, out) = (said.clone(), child.stdout.take().unwrap());
    std::thread::spawn(move || for l in BufReader::new(out).lines().map_while(Result::ok) { s2.lock().unwrap().push(l) });
    let g = Game { dir, stage, child, said, began: Instant::now() };
    let t = Instant::now();
    while !g.said.lock().unwrap().iter().any(|l| l == "ready") {
        assert!(t.elapsed() < Duration::from_secs(20), "the game never came up");
        std::thread::sleep(Duration::from_millis(20));
    }
    std::thread::sleep(Duration::from_millis(400));
    Some(g)
}

impl Game {
    fn does(&mut self, lines: &str) -> Played {
        let mut desk = self.stage.desk.lock().unwrap();
        let (d, view) = desk.look(None).unwrap();
        let seen = Shot { path: "".into(), width: d.w, height: d.h, scale: 1.0, words: vec![], read: false, view: Default::default() };
        let (pid, child, said) = (self.child.id(), Mutex::new(&mut self.child), self.said.clone());
        let from = said.lock().unwrap().len();
        play(&mut desk, &parse(lines).unwrap(), &Around { seen: &seen, view: &view, alive: &|| matches!(child.lock().unwrap().try_wait(), Ok(None)) && !chuck_device::desk::probe::dying(pid), stop: &|| false, read: &|_| String::new(),
            says: &|w| said.lock().unwrap()[from..].iter().any(|l| l.contains(w)), drawn: &|t| self.stage.beat.as_ref().map(|b| b.count(t)), sure: false })
    }
    fn said(&self) -> Vec<String> {
        self.said.lock().unwrap().clone()
    }
}

#[test]
fn what_is_done_arrives_and_what_came_of_it_is_seen() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(mut g) = game("does") else { return };
    let p = g.does("click 540,40\npress space\nwait 700ms\npress z\nclick 300,150");
    assert!(p.stopped.is_none(), "{:?}", p.stopped);
    let said: Vec<String> = g.said().into_iter().filter(|l| !l.starts_with("hit")).collect();
    assert_eq!(said, ["ready", "click 540,40 button 1", "started", "jump", "click 300,150 button 1"], "each once, and in order");
    assert_eq!(p.did.len(), 5);
    let start = p.did[0].change.unwrap();
    assert!(start.share > 0.01 && start.at.0 < 490 && start.at.2 > 590, "the button turned green: {start:?}");
    // held for as long as it says: 4 dots every 16 ms or so
    let x = |g: &mut Game| { let d = g.stage.desk.lock().unwrap().look(None).unwrap().0; (0..640).find(|x| { let i = ((285 * 640 + x) * 3) as usize; d.rgb[i + 2] > 150 && d.rgb[i] < 80 }).unwrap() };
    let a = x(&mut g);
    g.does("hold d 500ms");
    std::thread::sleep(Duration::from_millis(100));
    let far = x(&mut g) - a;
    assert!((60..190).contains(&far), "it walked {far}");
    // and it lets go: it stands still afterwards
    let b = x(&mut g);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(b, x(&mut g));
    // right button, wheel, words with every kind of sign
    let p = g.does("right 50,300\nmiddle 60,300\nuntil says \"button 2\" 3s\nuntil \"nothing there\" 300ms\nuntil change 3s");
    assert!(p.did[2].note.starts_with("came after") && p.did[3].note.contains("DIDN'T come") && p.did[4].note.starts_with("came after"), "{:?}", p.did);
    assert!(g.said().iter().any(|l| l == "click 50,300 button 3"));
}

#[test]
fn a_reflex_jumps_over_what_comes() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(mut g) = game("reflex") else { return };
    // without one, every rock hits
    g.does("click 540,40\nwait 4s");
    let hits = |g: &Game| g.said().iter().filter(|l| l.starts_with("hit")).count();
    let without = hits(&g);
    assert!(without >= 2, "{:?}", g.said());
    // (on a busy computer the game itself is slower, and fewer rocks come: until there were enough of them)
    let jumps = |g: &Game| g.said().iter().filter(|l| *l == "jump").count();
    let mut p = g.does("when 215,285 dark press space for 9s");
    for _ in 0..4 {
        if jumps(&g) >= 4 { break }
        p = g.does("when 215,285 dark press space for 9s");
    }
    let with = hits(&g) - without;
    assert!(jumps(&g) >= 4 && with * 4 <= jumps(&g), "{with} hits; {:?}; {:?}", p.did[0].note, g.said());
    assert!(p.did[0].note.contains("watched live"), "{}", p.did[0].note);
    println!("{}", p.did[0].note);
}

#[test]
fn how_it_runs_and_how_it_ends_is_known() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(mut g) = game("ends") else { return };
    let probe = Probe::on(g.child.id(), g.began);
    let from = Instant::now();
    let p = g.does("press l\nwatch 2s 6");
    let (sheet, how) = p.strip.as_ref().unwrap();
    assert!(sheet.w > 600 && how.contains("6 pictures") && p.did[1].note.contains("nothing on it moved"), "{how} {:?}", p.did);
    g.does("click 540,40\nwait 1500ms");
    let pace = g.stage.beat.as_ref().unwrap().since(from);
    assert!(pace.fps > 20.0 && pace.fps < 75.0, "{pace:?}");
    // (as soon as it is sure of it)
    let (t, mut leak) = (Instant::now(), None);
    while leak.is_none() && t.elapsed() < Duration::from_secs(16) { std::thread::sleep(Duration::from_millis(200)); leak = chuck_device::desk::probe::leak(&probe.moments()); }
    assert!(leak.is_some_and(|r| r > 60.0), "{leak:?} {:?}", probe.moments().iter().map(|m| m.memory as i32).collect::<Vec<_>>());
    let p = g.does("press right\npress c\nclick 5,5");
    assert_eq!((p.stopped.as_deref(), p.did.len()), (Some("the program ended"), 2), "it stops at what ended it");
    assert!(g.said().last().unwrap().starts_with("ERROR"));
}

#[test]
fn played_at_random_it_can_be_played_the_same_way_again() {
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    let Some(mut g) = game("wild") else { return };
    let p = g.does("wild 3s seed=11");
    assert!(p.did[0].note.contains("seed=11") && p.did[0].note.contains("things at random"), "{:?}", p.did);
    let one = g.said();
    let Some(mut g) = game("wild2") else { return };
    g.does("wild 3s seed=11");
    let two = g.said();
    let n = one.len().min(two.len()).min(6);
    assert!(n > 2 && one[..n] == two[..n], "{one:?}\n{two:?}");
}

/// A window that answers its window manager, and then doesn't.
#[test]
fn a_window_is_asked_whether_it_still_answers() {
    use x11rb::connection::Connection;
    use x11rb::protocol::{xproto::*, Event};
    use x11rb::wrapper::ConnectionExt as _;
    let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
    if !std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join("Xvfb").is_file())) { return }
    let stage = Stage::open(&std::env::temp_dir().join(format!("chuck-stage-{}-ping", std::process::id())), (640, 360), true).unwrap();
    let env = |k: &str| stage.env().into_iter().find(|e| e.0 == k).map(|e| e.1);
    let ticket = std::fs::read(env("XAUTHORITY").unwrap()).unwrap();
    let (c, screen) = chuck_device::desk::x11::connect(env("DISPLAY").as_deref(), Some(&ticket[ticket.len() - 16..])).unwrap();
    let root = c.setup().roots[screen].root;
    let atom = |n: &str| c.intern_atom(false, n.as_bytes()).unwrap().reply().unwrap().atom;
    let (protocols, ping) = (atom("WM_PROTOCOLS"), atom("_NET_WM_PING"));
    let w = c.generate_id().unwrap();
    c.create_window(0, w, root, 0, 0, 300, 200, 0, WindowClass::INPUT_OUTPUT, 0, &CreateWindowAux::new()).unwrap();
    c.map_window(w).unwrap();
    c.sync().unwrap();
    let ask = |ms| stage.desk.lock().unwrap().answers(Duration::from_millis(ms));
    assert_eq!(ask(200), None, "it never said that it would");
    c.change_property32(PropMode::REPLACE, w, protocols, AtomEnum::ATOM, &[ping]).unwrap();
    c.sync().unwrap();
    assert_eq!(ask(200), Some(false));
    let stop = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|s| {
        s.spawn(|| while !stop.load(std::sync::atomic::Ordering::Relaxed) {
            while let Ok(Some(e)) = c.poll_for_event() {
                if let Event::ClientMessage(mut m) = e {
                    m.window = root;
                    c.send_event(false, root, EventMask::SUBSTRUCTURE_NOTIFY | EventMask::SUBSTRUCTURE_REDIRECT, m).unwrap();
                    c.flush().unwrap();
                }
            }
            std::thread::sleep(Duration::from_millis(2));
        });
        std::thread::sleep(Duration::from_millis(100)); // (what it was asked before is answered now: too late to count)
        let r = (ask(1000), ask(1000));
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        assert_eq!(r, (Some(true), Some(true)));
    });
}
