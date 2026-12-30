//! What people do and nobody plans for, each thing by itself in the real
//! window: commands while a job runs or asks, words sent as it is stopped, a
//! half-written message when Chuck is killed, one conversation open in two
//! windows, one deleted while Chuck works in it, one whose folder is gone.
//! (`vandal` does it all at random.) Needs a display (`xvfb-run`); without
//! one it says so and passes.

mod hands;

use adw::prelude::*;
use chuck_model::Scripted;
use hands::{complaints, left_running, on_screen, words};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Its name, and what is done and expected.
type Case = (&'static str, fn(&Home));

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    if let Ok(acts) = std::env::var("CHUCK_TEST_ACTS") {
        return window(&acts);
    }
    let cases: &[Case] = &[("commands", commands), ("asked", asked), ("stopped", stopped), ("killed", killed), ("twice", twice), ("gone", gone),
                                        ("deleted", deleted), ("choices", choices), ("brought_back", brought_back)];
    let only = std::env::args().nth(1).filter(|a| !a.starts_with('-')).unwrap_or_default();
    // (each has a home of its own: side by side)
    let failed: Vec<&str> = std::thread::scope(|s| {
        let mut at_work = Vec::new();
        let mut failed = Vec::new();
        for (name, run) in cases.iter().filter(|c| c.0.contains(&only)) {
            if at_work.len() == 3 {
                let (n, t): (&str, std::thread::ScopedJoinHandle<()>) = at_work.remove(0);
                failed.extend(t.join().is_err().then_some(n));
            }
            at_work.push((*name, s.spawn(move || {
                let h = Home::new(name);
                run(&h);
                assert_eq!(left_running(&h.0), Vec::<String>::new(), "{name}: still running");
                let _ = std::fs::remove_dir_all(&h.0);
            })));
        }
        failed.extend(at_work.into_iter().filter_map(|(n, t)| t.join().is_err().then_some(n)));
        failed
    });
    assert!(failed.is_empty(), "{failed:?}");
    println!("used in ways nobody planned: ok");
}

struct Home(PathBuf);

impl Home {
    fn new(name: &str) -> Home {
        let h = std::env::temp_dir().join(format!("chuck-misuse-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&h);
        for d in ["code/demo", "code/other", ".local/share/chucknorris/fleet-chats"] {
            std::fs::create_dir_all(h.join(d)).unwrap();
        }
        Home(h)
    }

    /// A window in which `acts` happen ("300 say hello; 900 stop"), closed at `end`.
    fn start(&self, acts: &str, end: u64) -> Child {
        let h = &self.0;
        Command::new(std::env::current_exe().unwrap()).env("CHUCK_TEST_ACTS", acts).env("CHUCK_TEST_END", end.to_string()).env("HOME", h)
            .env("XDG_CONFIG_HOME", h.join(".config")).env("XDG_DATA_HOME", h.join(".local/share")).env("XDG_CACHE_HOME", h.join(".cache")).env("XDG_RUNTIME_DIR", h)
            .env("GTK_A11Y", "none").spawn().unwrap()
    }

    /// The same, waited for. -> (what stood in the box at its end, what was on the screen)
    fn window(&self, acts: &str, end: u64) -> (String, String) {
        let mut c = self.start(acts, end);
        let pid = c.id();
        assert!(c.wait().unwrap().success(), "the window: {acts}");
        self.seen(pid)
    }

    fn seen(&self, pid: u32) -> (String, String) {
        let read = |n: &str| std::fs::read_to_string(self.0.join(format!("{n}.{pid}"))).unwrap_or_else(|e| panic!("{n}: {e}"));
        (read("box"), read("screen"))
    }

    /// The conversations with `with` in them, whole.
    fn chats(&self, with: &str) -> Vec<(PathBuf, Value)> {
        std::fs::read_dir(self.0.join(".local/share/chucknorris/fleet-chats")).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json"))
            .map(|p| { let v = serde_json::from_slice(&std::fs::read(&p).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", p.display())); (p, v) })
            .filter(|(_, v): &(_, Value)| v["entries"].to_string().contains(with)).collect()
    }

    fn chat(&self, with: &str) -> Value {
        let mut all = self.chats(with);
        assert_eq!(all.len(), 1, "{with}: {all:#?}");
        all.remove(0).1
    }

    /// Everything the AI was ever told, one line each time it was asked.
    fn told(&self) -> String {
        std::fs::read_to_string(self.0.join("told")).unwrap_or_default()
    }
}

/// What stands unsent in the boxes of a conversation.
fn draft(v: &Value) -> String {
    v["drafts"].as_array().into_iter().flatten().filter_map(|d| d[1].as_str()).collect::<Vec<_>>().join(" + ")
}

/// How often `what` stands in the entries of a conversation, of this kind.
fn times(v: &Value, kind: &str, what: &str) -> usize {
    v["entries"].as_array().unwrap().iter().filter(|e| e["k"] == kind && e["text"].as_str().is_some_and(|t| t.contains(what))).count()
}

/// Commands typed while a job runs are commands: carried out, and nothing the AI hears about.
fn commands(h: &Home) {
    let other = h.0.join("code/other");
    h.window(&format!("300 say job slow: go; 800 say /cost; 900 say /halp; 1000 say /remind in 3 hours to water the plants; 1100 say /continue; 1200 say and be brief; 1400 done slow; \
                       2000 idle; 2200 say what did I say while you worked?; 2400 idle; 2500 undone slow; 2600 say job slow: again; 3200 say /folder {}; 3500 say job quick: there; 3600 done slow; 3700 idle", other.display()), 4400);
    let told = h.told();
    for cmd in ["/folder", "/cost", "/halp", "water the plants", "/continue"] {
        assert!(!told.contains(cmd), "{cmd} went to the AI: {told}");
    }
    let slow = h.chat("job slow: go");
    // (it is said as an answer, or on the card of a job that was checked)
    let done = |v: &Value| times(v, "lead", "Slow is done") + times(v, "card", "Slow is done");
    assert_eq!((done(&slow), times(&slow, "lead", "You said to be brief"), times(&slow, "card", "isn't one"), times(&slow, "steer", "be brief")), (2, 1, 1, 1), "{slow:#}");
    let set = std::fs::read_to_string(h.0.join(".config/chucknorris/daemons.json")).unwrap_or_default();
    assert!(set.contains("water the plants"), "{set} {slow:#}");
    // another folder while a job runs: that one goes on where it was, and what is said next is said there
    let quick = h.chat("job quick");
    assert_eq!((quick["folder"].as_str(), times(&quick, "lead", "Quick is done")), (other.canonicalize().unwrap().to_str(), 1), "{quick:#}");
}

/// The same while it waits for an answer: only an answer is one. And what was answered is known in the next job.
fn asked(h: &Home) {
    let (_, screen) = h.window("300 say job ask: paint it; 1100 say /cost; 1200 say /halp; 1500 say the blue one; 1700 idle; 1900 say what colour was it?; 2100 idle", 2800);
    let v = h.chat("job ask");
    let all = v["entries"].to_string();
    assert!(times(&v, "card", "**You:** the blue one") == 1 && times(&v, "lead", "Painted blue") == 1 && !h.told().contains("/cost") && !h.told().contains("/halp"), "{all}");
    assert!(times(&v, "lead", "It was blue, you said so") == 1 && screen.contains("It was blue, you said so"), "{all}");
}

/// Said in the moment the job is stopped: it is heard when the job goes on, or (nothing was done yet to go on with) back in the
/// box; never both, never neither. And what stands in the box stays with its conversation.
fn stopped(h: &Home) {
    h.window("300 say job slow: go; 900 say make it green; 901 stop", 2600);
    let v = h.chat("job slow");
    let back = draft(&v) == "make it green";
    assert_eq!((times(&v, "steer", "make it green"), h.told().contains("make it green")), (usize::from(!back), false), "{v:#}");
    let (left, _) = h.window("500 open job slow; 900 type and blue; 1100 new; 1200 type another thing; 1400 open job slow", 1900);
    assert_eq!(left, "and blue");
    let (left, _) = h.window("400 open job slow; 800 say /continue; 1000 done slow; 1100 idle", 1500);
    assert_eq!((left.as_str(), draft(&h.chat("job slow")).as_str()), ("and blue", "and blue"), "what is typed stays while a job goes on");
    assert!(back || h.told().contains("make it green"), "{}", h.told());
}

/// Killed with a message half written: it is in the box the next time, in a conversation that was begun and in one that wasn't.
fn killed(h: &Home) {
    // (once `with` is on the disk, and a moment later)
    let kill = |acts: &str, with: &str| {
        let mut c = h.start(acts, 100_000);
        let of = |d: &str| std::fs::read_dir(h.0.join(".local/share/chucknorris").join(d)).into_iter().flatten().flatten();
        let kept = || of("fleet-chats").chain(of("fleet-drafts")).any(|e| std::fs::read_to_string(e.path()).is_ok_and(|t| t.contains(with)));
        assert!((0..600).any(|_| { std::thread::sleep(Duration::from_millis(100)); kept() }), "{with} was never kept");
        std::thread::sleep(Duration::from_millis(100));
        let _ = c.kill();
        let _ = c.wait();
    };
    kill("500 type a thought half wri", "a thought half wri");
    assert!(h.chats("").is_empty(), "nothing was said yet");
    let (left, _) = h.window("", 1500);
    assert_eq!(left, "a thought half wri");
    // (it is one thought: a second window has a box of its own)
    let mut one = h.start("", 100_000);
    let on = || std::fs::read_to_string(h.0.join(format!("box.{}", one.id()))).is_ok_and(|t| t.contains("a thought"));
    assert!((0..600).any(|_| { std::thread::sleep(Duration::from_millis(100)); on() }), "it isn't in the first window's box");
    let two = h.window("", 1200);
    // (asked while it lives: what a killed one was just writing down is half a file)
    assert!((0..50).any(|_| on() || { std::thread::sleep(Duration::from_millis(40)); false }), "it is gone from the first window's box");
    let _ = one.kill();
    let _ = one.wait();
    assert_eq!(two.0, "");
    kill("300 say job slow: go; 700 say a word in between; 1000 type and then", "and then");
    // (what a killed one left running, the next one ends)
    h.window("", 1200);
    let v = h.chat("job slow");
    assert!(times(&v, "steer", "a word in between") == 1 && draft(&v) == "and then", "what was said is there before the job is over: {v:#}");
}

/// One conversation in two windows, and something said in both: all of it is there, and each has it when it is looked at.
fn twice(h: &Home) {
    h.window("300 say job quick: one; 500 idle", 900);
    let mut a = h.start("400 open job quick; 1500 say job quick: from the first; 1600 till from the second; 1700 idle; 2300 say job quick: from the first again; 2500 till from the second again; 2600 idle", 3000);
    let mut b = h.start("400 open job quick; 1500 till from the first; 2200 say job quick: from the second; 2300 till from the first again; 2400 idle; 3000 say job quick: from the second again; 3200 idle", 4000);
    assert!(a.wait().unwrap().success() && b.wait().unwrap().success());
    let v = h.chat("job quick: one");
    let said: Vec<&str> = v["entries"].as_array().unwrap().iter().filter(|e| e["k"] == "user").filter_map(|e| e["text"].as_str()).collect();
    assert_eq!(said, ["job quick: one", "job quick: from the first", "job quick: from the second", "job quick: from the first again", "job quick: from the second again"], "{v:#}");
    assert!(h.seen(b.id()).1.contains("from the first again"), "the second window shows it too: {}", h.seen(b.id()).1);
}

/// Its folder was deleted since: it can be read, and gone on with.
fn gone(h: &Home) {
    h.window(&format!("200 say /folder {}; 500 say job quick: in there; 700 idle", h.0.join("code/other").display()), 1200);
    std::fs::remove_dir_all(h.0.join("code/other")).unwrap();
    let (_, screen) = h.window("400 open in there; 1000 say job quick: once more; 1200 idle", 1900);
    assert!(screen.contains("job quick: in there") && screen.contains("job quick: once more"), "{screen}");
    let v = h.chat("in there");
    assert_eq!((times(&v, "user", "once more"), times(&v, "lead", "Quick is done")), (1, 2), "{v:#}");
}

/// Deleted while Chuck works in it: not until it is stopped. Deleted, and gone on with in another window: nothing said is lost.
fn deleted(h: &Home) {
    let (_, screen) = h.window("300 say job slow: go; 900 delete job slow; 1100 new; 1300 delete job slow; 1400 done slow; 1500 idle; 1800 open job slow", 2600);
    assert!(screen.contains("Slow is done"), "{screen}");
    let v = h.chat("job slow");
    assert_eq!(times(&v, "lead", "Slow is done") + times(&v, "card", "Slow is done"), 1, "{v:#}");
    let mut a = h.start("400 open job slow; 500 till Slow is done; 600 done open; 700 after deleted; 800 say job quick: still here; 900 till Quick is done; 1000 idle; 1300 done said", 1500);
    let mut b = h.start("400 after open; 500 delete job slow; 700 done deleted; 800 after said; 900 back", 1500);
    assert!(a.wait().unwrap().success() && b.wait().unwrap().success());
    let v = h.chat("job slow");
    assert_eq!((times(&v, "user", "job slow"), times(&v, "user", "still here"), times(&v, "lead", "Quick is done")), (1, 1, 1), "{v:#}");
    // and really gone when it is deleted for good
    h.window("400 open job slow; 900 delete job slow", 1700);
    assert_eq!(h.chats("").len(), 0, "{:#?}", h.chats(""));
}

/// What a job deleted outside its project: listed on the right, and back at a click, with what stands there now not lost either.
fn brought_back(h: &Home) {
    let photos = h.0.join("Photos");
    std::fs::create_dir(&photos).unwrap();
    std::fs::write(photos.join("anna.jpg"), "a face").unwrap();
    let (_, screen) = h.window("300 say job rid: ~/Photos; 500 idle", 1200);
    assert!(!photos.exists() && screen.contains("~/Photos (1 file, 6 bytes)") && screen.contains("Kept until"), "{screen}");
    std::fs::create_dir(&photos).unwrap();
    std::fs::write(photos.join("new.jpg"), "another").unwrap();
    let (_, screen) = h.window("600 press Bring back; 900 till Brought back; 1000 done back; 1100 press Bring back; 1500 press Bring back", 2400);
    assert!(screen.contains("Brought back") && screen.contains("~/Photos"), "{screen}");
    // (three times: the old one, the one that made way for it, and the old one again)
    let there: Vec<_> = std::fs::read_dir(&photos).unwrap().flatten().map(|e| e.file_name()).collect();
    assert!(there == ["anna.jpg"] && std::fs::read_to_string(photos.join("anna.jpg")).unwrap() == "a face", "{there:?}\n{screen}");
}

/// Choices made in words, right and wrong ones.
fn choices(h: &Home) {
    let (_, screen) = h.window("200 say /access look; 400 say /access everything; 600 say /folder /none/such; 800 say /model none; 1000 say /access ask; 1200 say job quick: go; 1400 idle; 1600 say /new; 1800 say /clear", 2400);
    let s: Value = serde_json::from_str(&std::fs::read_to_string(h.0.join(".config/chucknorris/settings.json")).unwrap()).unwrap();
    assert!(s.to_string().contains("guarded") || s.to_string().contains("ask"), "{s:#}");
    let v = h.chat("/none/such");
    for (n, what) in [(1, "There is no folder"), (1, "Say `/access` and one of these")] {
        assert_eq!(times(&v, "card", what), n, "{what}: {v:#}");
    }
    assert!(h.chats("").len() == 1 && times(&v, "user", "/new") == 0 && !screen.contains("There is no folder"), "{v:#}");
}

fn window(acts: &str) {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap());
    let end: u64 = std::env::var("CHUCK_TEST_END").unwrap().parse().unwrap();
    let now = Arc::new(Mutex::new(String::from("the start")));
    let wrong = complaints(&now);
    let h2 = home.clone();
    // (looked at all the time: the last look is what it ended with)
    gtk::glib::timeout_add_local(Duration::from_millis(120), move || {
        let Some((_, on)) = on_screen() else { return gtk::glib::ControlFlow::Continue };
        let input = on.iter().find_map(|w| w.downcast_ref::<gtk::TextView>()).expect("the box");
        let b = input.buffer();
        std::fs::write(h2.join(format!("box.{}", std::process::id())), b.text(&b.start_iter(), &b.end_iter(), false)).unwrap();
        let said: Vec<String> = on.iter().filter(|w| w.is::<gtk::Label>()).map(words).collect();
        std::fs::write(h2.join(format!("screen.{}", std::process::id())), said.join("\n")).unwrap();
        gtk::glib::ControlFlow::Continue
    });
    let h3 = home.clone();
    let model = Scripted::new().respond(move |r| {
        let of = |m: &Value| m["content"].as_str().map_or_else(|| m["content"].to_string(), str::to_string);
        let mine: Vec<String> = r.messages.iter().filter(|m| m["role"] == "user").map(of).collect();
        told(&h3, &mine);
        let last = mine.iter().rev().find(|m| m.contains("job ") || m.contains("what ")).cloned().unwrap_or_default();
        let done = mine.iter().rev().take_while(|m| !m.contains("job ")).any(|m| m.contains("exit 0") || m.contains("slept"));
        let all = mine.join("\n");
        match () {
            _ if last.contains("what did I say while") => if all.contains("and be brief") { "You said to be brief.".into() } else { "I don't know.".into() },
            _ if last.contains("what colour was it") => if all.contains("the blue one") { "It was blue, you said so.".into() } else { "No idea.".into() },
            _ if last.contains("job rid") => if mine.iter().any(|m| m.contains("kept until")) { "Rid of it.".into() } else { "```bash\nrm -r ~/Photos\n```".into() },
            _ if last.contains("job quick") => "Quick is done.".into(),
            _ if last.contains("job ask") => if all.contains("the blue one") { "Painted blue.".into() } else { "```ask\nWhich colour?\n```".into() },
            _ if done => "Slow is done.".into(),
            // (until the one at the window says so)
            _ => "```bash\nfor i in $(seq 1500); do [ -e ~/slow ] && break; sleep 0.04; done; echo slept\n```".into(),
        }
    });
    let then = acts.split("; ").filter_map(|a| { let (ms, what) = a.trim().split_once(' ')?; Some((ms.parse().unwrap(), what.to_string())) }).collect();
    let code = chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(model)), folder: Some(home.join("code/demo")), shot: Some((home.join("end.png"), end)),
                                                 width: 1200, height: 800, then, ..Default::default() });
    let wrong = wrong.lock().unwrap().clone();
    assert!(code == 0 && wrong.is_empty(), "{code}: {wrong:#?}");
}

fn told(home: &Path, mine: &[String]) {
    use std::io::Write;
    let mut f = std::fs::File::options().append(true).create(true).open(home.join("told")).unwrap();
    writeln!(f, "{}", mine.join(" | ").replace('\n', " ")).unwrap();
}
