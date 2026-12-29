//! What the user says is what is done: that, all of it, and nothing else. "Remember it" isn't "do it", "when I ask" isn't now.

use chuck_model::Scripted;
use chuck_runtime::{Event, Events, Job, Outcome, Runtime, RuntimeConfig};
use std::sync::Arc;

struct Ran {
    outcome: Outcome,
    /// What the AI heard before each of its replies.
    heard: Vec<String>,
    did: Vec<(String, bool)>,
    kept: Vec<String>,
    dir: std::path::PathBuf,
}

fn run(name: &str, ask: &str, replies: &[&str], how: impl Fn(&mut Job)) -> Ran {
    let dir = std::env::temp_dir().join(format!("chuck-orders-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("work")).unwrap();
    let model = Arc::new(Scripted::new().replies(replies.iter().copied()));
    let memory = Arc::new(chuck_store::memory::Memory::at(&dir.join("memory.jsonl")));
    let (tx, rx) = std::sync::mpsc::channel();
    let cfg = RuntimeConfig { store: dir.join("store"), memory: Some(memory.clone()), check_facts: true, prove: true, find_cause: true, skills_auto: true, ..RuntimeConfig::default() };
    let mut job = Job::new(ask, dir.join("work"));
    how(&mut job);
    let r = Runtime::new(model.clone(), cfg, Events(Some(tx))).run(job);
    let heard = model.seen.lock().unwrap().iter().map(|r| r.messages.iter().rev().find(|m| m["role"] == "user").and_then(|m| m["content"].as_str()).unwrap_or("").to_string()).collect();
    let did = rx.try_iter().filter_map(|e| if let Event::Action { tool, ok, .. } = e { Some((tool, ok)) } else { None }).collect();
    let kept = memory.all().iter().map(|f| f.text().to_string()).collect();
    Ran { outcome: r.outcome, heard, did, kept, dir }
}

const WORDLE: &str = "remember what site wordle is on and play it on that site when i ask";

/// The user's own example, word for word. It is kept, said so, and that is the end of it.
#[test]
fn what_is_to_be_remembered_is_not_begun() {
    let r = run("keep", WORDLE, &["```remember Wordle is on https://www.nytimes.com/games/wordle: play it there when the user asks for it```",
        "Got it. I'll play Wordle on the New York Times site when you ask.", "```browse https://www.nytimes.com/games/wordle```", "Played."], |_| {});
    assert_eq!(r.heard.len(), 2, "nobody told it to do anything:\n{}", r.heard.join("\n────\n"));
    assert!(matches!(&r.outcome, Outcome::Answered { text } if text.contains("when you ask")), "{:?}", r.outcome);
    assert_eq!((r.did.len(), r.kept.len()), (1, 1), "{:?} {:?}", r.did, r.kept);
    let _ = std::fs::remove_dir_all(r.dir);
}

/// Whatever the AI says to that, or tries: nobody tells it to begin, and it can't.
#[test]
fn it_cannot_be_talked_into_beginning() {
    for (n, w) in ["Got it. I'll play Wordle on the New York Times site.", "Noted, I'll use that site from now on.", "I'll remember that: Wordle is on the New York Times site.", "Okay, I will keep that in mind."].iter().enumerate() {
        let r = run(&format!("words{n}"), WORDLE, &["```remember Wordle is on https://www.nytimes.com/games/wordle```", w, "Right away.\n```bash\ntouch played\n```", "Played."], |_| {});
        assert!(r.heard.len() == 2 && !r.dir.join("work/played").exists() && matches!(&r.outcome, Outcome::Answered { text } if text == w), "{w}: {:?}\n{}", r.outcome, r.heard.join("\n────\n"));
        let _ = std::fs::remove_dir_all(r.dir);
    }
    // it begins by itself, again and again: nothing runs, and it is kept all the same
    let r = run("eager", WORDLE, &["Sure, let me play it.\n```bash\ntouch played\n```", "Playing!\n```browse https://nytimes.com```", "Once more.\n```write played\nx\n```", "Played."], |_| {});
    assert!(!r.dir.join("work/played").exists() && r.heard[1].contains("[NOT RUN: `bash touch played`. They asked you to REMEMBER this"), "{}", r.heard[1]);
    assert!(matches!(&r.outcome, Outcome::Answered { text } if text == "Noted. I'll do that when you ask, not before.") && r.kept == [WORDLE], "{:?} {:?}", r.outcome, r.kept);
    // (what a small AI really wrote, seen with one of four billion parameters)
    let r = run("ticks", "remember that my server is called frodo", &["```remember ``` The server is called frodo.\n```\nNoted."], |_| {});
    assert!(r.kept.iter().all(|k| !k.contains('`')) && !r.kept.is_empty(), "{:?}", r.kept);
    // it only says that it will: then it is true, too
    let r = run("only-says", "remember that my server is called frodo", &["I'll remember that."], |_| {});
    assert_eq!((r.heard.len(), r.kept.len()), (1, 1), "{:?}", r.kept);
    // and what is work is worked on, with the word "remember" in it or not
    let r = run("work", "remember when we made the list? make it again, as played", &["```bash\ntouch played\n```", "Made it again."], |_| {});
    assert!(r.dir.join("work/played").exists());
}

/// "Remember that" in the middle of a job: it is kept, and the job goes on as it was.
#[test]
fn it_is_kept_while_the_work_goes_on() {
    let (tx, rx) = std::sync::mpsc::channel();
    tx.send(WORDLE.to_string()).unwrap();
    let rx = std::sync::Mutex::new(Some(rx));
    let r = run("midjob", "make a file called a", &["```bash\ntouch a\n```", "```bash\ntest -f a\n```", "The file is there."], |j| j.steer = rx.lock().unwrap().take());
    assert_eq!(r.kept, [WORDLE]);
    let all = r.heard.join("\n");
    assert!(all.contains("asked you to remember something") && all.contains("nothing of it is to be begun now") && !all.contains("takes priority"), "{all}");
    assert!(r.dir.join("work/a").exists());
}

/// What was read out of their words goes with the job, and the result is held against it once.
#[test]
fn a_careful_order_is_read_and_held_against_the_result() {
    let dir = std::env::temp_dir().join(format!("chuck-orders-{}-careful", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let model = Arc::new(Scripted::new().replies(["NOW: make the page blue\nHOW: with plain CSS in a.css\nNOT: touch the menu", "```criteria\n- it is blue :: verify: grep -q blue a.css\n```\n```write a.css\nbody { background: blue }\n```", "```done\nThe page is blue, with plain CSS in a.css.\n```", "OK", "```done\nChecked, nothing needed changing.\n```"]));
    let cfg = RuntimeConfig { store: dir.join("store"), prove: true, read_orders: true, ..RuntimeConfig::default() };
    let r = Runtime::new(model.clone(), cfg, Events(None)).run(Job::new("make the page blue with plain css in a.css but don't touch the menu, and wait with the footer until I say so", &dir));
    let seen = model.seen.lock().unwrap();
    let last = |i: usize| seen[i].messages.last().unwrap()["content"].as_str().unwrap().to_string();
    assert!(seen[0].messages.len() == 2 && last(0).contains("THE MESSAGE:\nmake the page blue"), "{}", last(0));
    assert!(last(1).contains("- what they DON'T want: touch the menu") && last(1).contains("- to do now: make the page blue"), "{}", last(1));
    assert!((2..seen.len()).any(|i| last(i).contains("hold it against what they said, word for word") && last(i).contains("NOT: touch the menu")), "{:?}", r.outcome);
    // (and what they read is what was done, not that it was looked at again)
    assert!(matches!(&r.outcome, chuck_runtime::Outcome::Done { summary } if summary.starts_with("The page is blue, with plain CSS")), "{:?}", r.outcome);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A program that draws a menu and is worked with the arrows: he sees its screen as it stands there, and his keys arrive.
#[test]
fn a_menu_is_worked_as_by_hand() {
    if std::process::Command::new("python3").args(["-c", "import curses"]).status().map_or(true, |s| !s.success()) {
        return eprintln!("skipped: no Python with curses");
    }
    let menu = "import curses, sys\nif not sys.stdin.isatty(): sys.exit('needs a terminal')\ndef main(w):\n    rows, at, n = ['paper', 'colour', 'save'], 0, 0\n    while True:\n        w.erase(); w.addstr(0, 0, 'Printer setup')\n        for i, r in enumerate(rows): w.addstr(2 + i, 2, f'{r} {n}' if r == 'colour' else r, curses.A_REVERSE if i == at else 0)\n        w.refresh(); k = w.getch()\n        if k == curses.KEY_DOWN: at += 1\n        elif k == curses.KEY_RIGHT: n += 1\n        elif k in (10, 13) and rows[at] == 'save':\n            open('saved', 'w').write(str(n)); return\ncurses.wrapper(main)\n";
    let r = run("menu", "set up the printer", &[&format!("```write menu.py\n{menu}```\n```bg start m terminal\npython3 menu.py\n```\n```bg wait m Printer setup for 10s```"), "```bg key m down right x3```", "```bg key m down enter```\n```bash\nsleep 0.5; cat saved\n```", "It is set up."], |_| {});
    let all = r.heard.join("\n");
    assert!(all.contains("«paper»") && all.contains("«colour 3»") && all.contains("Printer setup\n\n  paper"), "{all}");
    assert_eq!(std::fs::read_to_string(r.dir.join("work/saved")).unwrap_or_default(), "3", "{all}");
}

/// A command that runs on and on is thought about: one that never ends is stopped, one that only takes long isn't.
#[test]
fn a_command_that_never_ends_is_not_waited_for() {
    let go = |name: &str, replies: &[&str]| {
        let dir = std::env::temp_dir().join(format!("chuck-orders-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let model = Arc::new(Scripted::new().replies(replies.iter().copied()));
        let cfg = RuntimeConfig { store: dir.join("store"), look_after: Some(std::time::Duration::from_millis(600)), ..RuntimeConfig::default() };
        let t = std::time::Instant::now();
        let r = Runtime::new(model.clone(), cfg, Events(None)).run(Job::new("run it and tell me what it says", &dir));
        let seen: Vec<String> = model.seen.lock().unwrap().iter().map(|r| r.messages.last().unwrap()["content"].as_str().unwrap_or("").to_string()).collect();
        let _ = std::fs::remove_dir_all(&dir);
        (r.outcome, seen, t.elapsed())
    };
    let (_, seen, took) = go("endless", &["```bash\necho KEY one; while :; do echo la; sleep 0.02; done\n```", "STOP it says the same without end", "It says KEY one, and then la for ever."]);
    assert!(seen[1].contains("THE COMMAND, running for") && seen[1].contains("la\nla") && seen[1].contains("run it and tell me"), "{}", seen[1]);
    assert!(seen[2].contains("KEY one") && seen[2].contains("with all it had started: it says the same without end") && took.as_secs() < 20, "{took:?} {}", seen[2]);
    // (one that waits for the end, while letters come in)
    let (_, seen, took) = go("letters", &["```bash\n(sleep 1; mkdir -p inbox; echo hello > inbox/02.txt) >/dev/null 2>&1 &\n```", "```bash\nuntil [ -e OVER ]; do sleep 0.2; done\n```", "A letter came."]);
    assert!(seen.iter().any(|s| s.contains("something came meanwhile") && s.contains("inbox/02.txt")) && took.as_secs() < 20, "{took:?} {seen:?}");
    let (_, seen, _) = go("long", &["```bash\nsleep 1.5; echo the code is 4711\n```", "WAIT 5", "The code is 4711."]);
    assert!(seen[1].contains("(nothing)") && seen[2].contains("the code is 4711") && !seen[2].contains("stopped after"), "{}", seen[2]);
}
