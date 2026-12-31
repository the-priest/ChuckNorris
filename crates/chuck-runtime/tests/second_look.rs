//! What keeps a long job on its feet: an interactive program worked in a
//! terminal, waiting instead of sleeping, earlier conversations found again,
//! a second pair of eyes, a way back, and notes when the context is full.

use chuck_model::Scripted;
use chuck_runtime::{Event, Events, Job, Outcome, Runtime, RuntimeConfig};
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("chuck-second-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn read(r: &chuck_model::ChatRequest) -> String {
    let m = r.messages.iter().rev().find(|m| m["role"] == "user").unwrap();
    m["content"].as_str().map(String::from).unwrap_or_else(|| m["content"].to_string())
}

/// The job's turns as the model read them, and the outcome.
fn run(dir: &Path, cfg: RuntimeConfig, replies: &[&str], ask: &str) -> (Vec<String>, Outcome, Vec<Event>) {
    let model = Arc::new(Scripted::new().replies(replies.iter().map(|s| s.to_string())));
    let (tx, rx) = std::sync::mpsc::channel();
    let r = Runtime::new(model.clone(), RuntimeConfig { store: dir.with_extension("store"), data: dir.with_extension("data"), checkpoints: Some(dir.with_extension("store").join("points")), ..cfg }, Events(Some(tx))).run(Job::new(ask, dir));
    let turns = model.seen.lock().unwrap().iter().map(read).collect();
    (turns, r.outcome, rx.try_iter().collect())
}

// (there chuck.exe makes the terminal: CHUCK_SELF says where it is, see windows.yml)
#[cfg_attr(windows, ignore)]
#[test]
fn a_program_that_asks_is_answered_in_its_terminal() {
    let dir = tmp("tty");
    std::fs::write(dir.join("setup.sh"), "test -t 0 && echo a terminal\nread -p 'Name? ' n\necho \"hello $n\"\nread -s -p 'Password? ' p\necho\necho \"${#p} letters\"\n\
        read -p 'Go on? [y/N] ' y\ntest \"$y\" = y && echo installed\nsleep 60\n").unwrap();
    let (t, _, _) = run(&dir, RuntimeConfig::default(), &[
        "```bg start setup terminal\nbash setup.sh\n```", "```bg send setup Ada```", "```bg send setup s3cretword```\n```bg send setup y```\n```bg log setup```",
        "```bg key setup ctrl-c```\n```bg wait setup```\n```bg send setup more```", "Installed."], "set it up");
    assert!(t[1].contains("a terminal") && t[1].contains("Name?"), "{}", t[1]);
    assert!(t[2].contains("hello Ada") && t[2].contains("Password?") && !t[2].contains("Name?"), "only what's new: {}", t[2]);
    assert!(t[3].contains("10 letters") && t[3].contains("installed"), "{}", t[3]);
    assert_eq!(t[3].matches("s3cretword").count(), 1, "what is typed isn't repeated in the output: {}", t[3]);
    assert!(t[4].contains("ended with 130") && t[4].contains("nothing reads that"), "{}", t[4]);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(dir.with_extension("store"));
    let _ = std::fs::remove_dir_all(dir.with_extension("data"));
}

/// Typed key by key it is the line it makes, and is asked about before Enter sends it. (`cat` only says it back.)
#[test]
fn what_is_typed_key_by_key_is_read_as_the_line_it_makes() {
    let dir = tmp("keys");
    let (t, _, _) = run(&dir, RuntimeConfig::default(), &[
        "```bg start box terminal\ncat\n```", "```bg key box G o o d enter```", "```bg key box g n o m e - s e s s i o n - q u i```\n```bg key box t space x enter```", "```bg key box o k a y enter```\n```bg log box```",
        "```bg key box g n o m e - s e s s i o n -```\n```bg send box quit```", "Done."], "try the box");
    assert!(t[2].contains("Good"), "{}", t[2]);
    assert!(t[3].contains("needs the user's yes") || t[3].contains("didn't approve"), "{}", t[3]);
    assert!(t[4].contains("okay") && !t[4].contains("quit x\r\ngnome") && t[4].matches("gnome-session-quit").count() <= 1, "it was never sent: {}", t[4]);
    assert!(t[5].contains("needs the user's yes") || t[5].contains("didn't approve"), "{}", t[5]);
    for e in ["", "store", "data"] {
        let _ = std::fs::remove_dir_all(if e.is_empty() { dir.clone() } else { dir.with_extension(e) });
    }
}

/// The same tool with something else in it is another step; the same step
/// again and again is a circle.
#[test]
fn only_the_same_step_again_is_a_circle() {
    let dir = tmp("circle");
    for (tool, what, warned) in [("on nowhere", ["ls", "pwd", "id", "date"], false), ("on nowhere", ["ls"; 4], true),
                                 ("bash", ["cd /\nls", "cd /\npwd", "cd /\nid", "cd /\ndate"], false), ("bash", ["cd /\nls"; 4], true)] {
        let mut replies: Vec<String> = what.iter().map(|c| format!("```{tool}\n{c}\n```")).collect();
        replies.push("It says nothing.".into());
        let replies: Vec<&str> = replies.iter().map(String::as_str).collect();
        let (t, _, _) = run(&dir, RuntimeConfig::default(), &replies, "what does the machine called nowhere say?");
        assert_eq!(t.iter().any(|t| t.contains("going in circles")), warned, "{tool} {what:?}: {t:#?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(dir.with_extension("store"));
    let _ = std::fs::remove_dir_all(dir.with_extension("data"));
}

#[test]
fn it_waits_for_what_a_program_says() {
    let dir = tmp("wait");
    let (t, _, _) = run(&dir, RuntimeConfig::default(), &[
        "```bg start srv\necho starting; sleep 3.2; echo listening on 4000; sleep 3; echo bye\n```\n```bg wait srv listening on \\d+ for 20s```\n```bg wait srv never said for 1s```\n```bg wait srv```\n\
         ```bg wait srv goodbye```\n```bg wait nobody```",
        "Up."], "start it");
    for w in ["it said: listening on 4000", "it hasn't said `never said`", "[bg srv: it ended with 0]", "never said `goodbye`", "nothing called nobody"] {
        assert!(t[1].contains(w), "{w}: {}", t[1]);
    }
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(dir.with_extension("store"));
    let _ = std::fs::remove_dir_all(dir.with_extension("data"));
}

#[test]
fn the_user_can_end_a_wait() {
    let dir = tmp("hush");
    let model = Arc::new(Scripted::new().replies(["```bg start slow\nsleep 50\n```\n```bg wait slow for 40s```", "Fine, stopped waiting."]));
    let mut job = Job::new("run it", &dir);
    let (tx, rx) = std::sync::mpsc::channel();
    job.steer = Some(rx);
    let t0 = std::time::Instant::now();
    std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(4));
        let _ = tx.send("don't wait for that".into());
        std::thread::sleep(std::time::Duration::from_secs(20));
    });
    Runtime::new(model.clone(), RuntimeConfig { store: dir.with_extension("store"), data: dir.with_extension("data"), ..RuntimeConfig::default() }, Events::none()).run(job);
    assert!(t0.elapsed().as_secs() < 15, "{:?}", t0.elapsed());
    let t = read(&model.seen.lock().unwrap()[1]);
    assert!(t.contains("still running") && t.contains("don't wait for that"), "{t}");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(dir.with_extension("store"));
    let _ = std::fs::remove_dir_all(dir.with_extension("data"));
}

#[test]
fn earlier_conversations_are_found_again() {
    let dir = tmp("recall");
    let said = |a: &str, b: &str| vec![(true, a.to_string()), (false, b.to_string())];
    chuck_store::chats::keep(&dir.with_extension("data"), Path::new("/srv/print"), "20260101-000000", &said("the printer prints blank", "The black cartridge was empty."), "m");
    chuck_store::chats::keep(&dir.with_extension("data"), Path::new("/srv/x"), "20260102-000000", &said("rename the photos", "Renamed 40."), "m");
    let (t, _, _) = run(&dir, RuntimeConfig::default(), &["```recall printer blank pages```\n```recall```\n```recall submarines```\n```recall #zzzzzz```", "It was the cartridge."], "what was it with the printer?");
    assert!(t[1].contains("cartridge was empty") && t[1].contains("/srv/print") && t[1].contains("rename the photos"), "{}", t[1]);
    assert!(t[1].contains("nothing about \"submarines\"") && t[1].contains("no conversation #zzzzzz"), "{}", t[1]);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(dir.with_extension("store"));
    let _ = std::fs::remove_dir_all(dir.with_extension("data"));
}

#[test]
fn a_second_pair_of_eyes_sees_the_change_and_the_wrong_turn_is_undone() {
    let dir = tmp("review");
    std::fs::write(dir.join("div.py"), "def div(a, b):\n    return a / b\n").unwrap();
    std::fs::write(dir.join("keep.txt"), "mine\n").unwrap();
    let (t, _, ev) = run(&dir, RuntimeConfig::default(), &[
        "```write div.py\ndef div(a, b):\n    return a // b\n```\n```write extra.py\nx = 1\n```\n```review\nthe rounding\n```",
        // the reviewer's: it looks, then reports
        "```read div.py```", "`div.py:2`: 7/2 gives 3, not 3.5: use `/`.",
        // the lead again
        "```undo```", "```undo extra.py```\n```undo div.py```\n```bash\ncat div.py; ls\n```", "```undo```", "```write keep.txt\nbroken\n```\n```undo start```\n```bash\ncat keep.txt\n```",
        "Put back."], "make div faster");
    let review = t.iter().find(|t| t.contains("WHAT THE USER ASKED FOR")).expect("the reviewer's first turn");
    assert!(review.contains("make div faster") && review.contains("the rounding") && review.contains("+    return a // b"), "{review}");
    let back = t.iter().find(|t| t.contains("REVIEW by a second pair of eyes")).unwrap();
    assert!(back.contains("7/2 gives 3, not 3.5") && back.contains("check each finding"), "{back}");
    assert!(ev.iter().any(|e| matches!(e, Event::AgentStarted { name, .. } if name == "reviewer")));
    let list = t.iter().find(|t| t.contains("POINTS OF THIS JOB")).unwrap_or_else(|| panic!("{t:#?}"));
    assert!(list.contains("1. before \"make div faster\""), "{list}");
    let undone = t.iter().find(|t| t.contains("[undo: 1 file put back to gone")).unwrap_or_else(|| panic!("{t:#?}"));
    assert!(undone.contains("return a / b") && !undone.contains("\nextra.py"), "{undone}");
    assert_eq!(std::fs::read_to_string(dir.join("keep.txt")).unwrap(), "mine\n");
    assert!(!dir.join("extra.py").exists());
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(dir.with_extension("store"));
    let _ = std::fs::remove_dir_all(dir.with_extension("data"));
}

#[test]
fn a_full_context_is_handed_over_not_forgotten() {
    let dir = tmp("notes");
    let mut replies: Vec<String> = (0..12).map(|i| format!("Step {i}.\n```bash\nseq {i}000 {i}900\n```")).collect();
    let notes = "Task: count. Done: steps 0 to 5, the magic number found is 48151. Left: say it to the user. Nothing else was decided.";
    // (the model writes them when it's asked to)
    replies.push("The number is 48151.".into());
    let asked = std::sync::atomic::AtomicUsize::new(0);
    let left = std::sync::Mutex::new(replies.into_iter());
    let model = Arc::new(Scripted::new().respond(move |r| {
        if read(r).contains("has outgrown your context") {
            asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            return notes.to_string();
        }
        left.lock().unwrap().next().unwrap_or_else(|| "The number is 48151.".into())
    }));
    let cfg = RuntimeConfig { store: dir.with_extension("store"), data: dir.with_extension("data"), context_chars: 24_000, ..RuntimeConfig::default() };
    let r = Runtime::new(model.clone(), cfg, Events::none()).run(Job::new("find the magic number", &dir));
    assert!(matches!(r.outcome, Outcome::Answered { .. } | Outcome::Done { .. }), "{:?}", r.outcome);
    let seen = model.seen.lock().unwrap();
    let last = &seen.last().unwrap().messages;
    let all: String = last.iter().map(|m| m["content"].to_string()).collect();
    assert!(all.contains("find the magic number") && all.contains("YOUR NOTES") && all.contains("48151"), "{:?}", last.iter().map(|m| m["content"].as_str().map_or(0, str::len)).collect::<Vec<_>>());
    assert!(seen.iter().any(|r| read(r).contains("has outgrown your context")));
    drop(seen);
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(dir.with_extension("store"));
    let _ = std::fs::remove_dir_all(dir.with_extension("data"));
}

/// What Chuck keeps is where the rest of Chuck looks for it: the conversations
/// the window and a terminal save, and a browser no jailed command can read.
#[test]
fn what_is_kept_is_kept_where_it_is_found_and_hidden() {
    let c = RuntimeConfig::default();
    assert_eq!(c.data, chuck_store::ledger::data_dir());
    assert!(chuck_sandbox::jail::secret_path(&c.data.join("browser").join("Default/Cookies")), "the signed-in browser is among the logins");
}
