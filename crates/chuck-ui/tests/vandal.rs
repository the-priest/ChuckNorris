//! Somebody who does everything wrong, over many starts of the real window:
//! says things twice, switches, deletes and starts over while jobs run, has
//! two windows on the same conversations, kills Chuck in the middle, and
//! breaks, swaps and removes its files while it works. What was on the
//! screen, answered and not deleted has to be there afterwards: once, in its
//! own conversation, in its order. No conversation hears a word of another,
//! no file is unreadable that wasn't broken from outside, the window never
//! hangs, and nothing is left running. Needs a display (`xvfb-run`).
//!
//! CHUCK_VANDAL_ROUNDS (default 8) and CHUCK_VANDAL_SEED (default 1) make
//! more of it, or another one. CHUCK_VANDAL_TELL prints each act and keeps
//! what was left.

mod hands;

use adw::prelude::*;
use gtk::{gdk, glib};
use hands::{complaints, left_running, on_screen, press, words, wordy, Dice, Seen};
use serde_json::Value;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// The marks in a text: `m12x3m` is a message, `a12x3a` the answer to it.
fn marks(text: &str, kind: char) -> Vec<String> {
    let mut out = Vec::new();
    for w in text.split(|c: char| !c.is_ascii_alphanumeric()) {
        let inner = w.strip_prefix(kind).and_then(|w| w.strip_suffix(kind)).unwrap_or("");
        if inner.split_once('x').is_some_and(|(a, b)| !a.is_empty() && !b.is_empty() && (a.to_string() + b).chars().all(|c| c.is_ascii_digit())) {
            out.push(inner.to_string());
        }
    }
    out
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    if let Ok(seed) = std::env::var("CHUCK_VANDAL_WINDOW") {
        return window(seed.parse().unwrap());
    }
    let number = |k: &str, or: u64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(or);
    let (rounds, seed) = (number("CHUCK_VANDAL_ROUNDS", 8), number("CHUCK_VANDAL_SEED", 1));
    let tell = std::env::var_os("CHUCK_VANDAL_TELL").is_some();
    let home = std::env::temp_dir().join(format!("chuck-vandal-{seed}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let chats = home.join(".local/share/chucknorris/fleet-chats");
    let config = home.join(".config/chucknorris");
    for d in [&chats, &config, &home.join("code/one"), &home.join("code/two")] {
        std::fs::create_dir_all(d).unwrap();
    }
    let mut d = Dice(seed * 7_368_787 + 11);
    let mut story = Vec::new();
    let mut log = String::new();
    let began = Instant::now();
    for round in 0..rounds {
        let windows = if d.chance(35) { 2 } else { 1 };
        let end = *d.of(&["close", "close", "close", "kill", "kill", "term"]);
        let mut running: Vec<std::process::Child> = (0..windows).map(|w| {
            let _ = std::fs::create_dir_all(home.join("code/one"));
            let mut c = std::process::Command::new(std::env::current_exe().unwrap());
            c.env("CHUCK_VANDAL_WINDOW", (seed * 1_000_003 + round * 101 + w).to_string()).env("CHUCK_VANDAL_END", end)
                .env("HOME", &home).env("XDG_CONFIG_HOME", home.join(".config")).env("XDG_DATA_HOME", home.join(".local/share"))
                .env("XDG_CACHE_HOME", home.join(".cache")).env("XDG_RUNTIME_DIR", &home).env("GTK_A11Y", "none");
            if !tell {
                c.stderr(std::process::Stdio::piped());
            }
            c.spawn().unwrap()
        }).collect();
        // what happens to its files meanwhile
        let mut broke = Vec::new();
        let life = Duration::from_millis(2500 + d.roll(4500) as u64);
        let t0 = Instant::now();
        // (a slow computer needs that long for the window alone: something has to be on it before it goes)
        let shown = || std::fs::read_to_string(home.join("said.log")).unwrap_or_default().lines().filter(|l| l.starts_with("shown\t")).count();
        let had = shown();
        while t0.elapsed() < life || shown() == had && t0.elapsed() < 6 * life {
            std::thread::sleep(Duration::from_millis(300 + d.roll(900) as u64));
            if d.chance(22) {
                broke.push(sabotage(&mut d, &home, &chats, &config));
            }
        }
        for c in &mut running {
            if end != "close" {
                // SAFETY: a signal to a child of ours that hasn't been waited for.
                unsafe { libc::kill(c.id() as i32, if end == "kill" { libc::SIGKILL } else { libc::SIGTERM }) };
            }
        }
        std::fs::write(home.join("now"), "").unwrap(); // (those that close themselves do it now)
        for c in running {
            let id = c.id();
            let t = Instant::now();
            let out = c.wait_with_output().unwrap();
            assert!(t.elapsed() < Duration::from_secs(25), "seed {seed}, round {round} ({end}): the window took {:?} to go", t.elapsed());
            let said = String::from_utf8_lossy(&out.stderr).into_owned();
            assert!(out.status.success() || end != "close", "seed {seed}, round {round}: window {id} ended with {:?}\n{}", out.status, said.lines().rev().take(40).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n"));
        }
        let _ = std::fs::remove_file(home.join("now"));
        story.push(format!("round {round}: {windows} window(s), {end}; {}", broke.join(", ")));
        for b in broke.iter().filter_map(|b| b.strip_prefix("broke ")) {
            let _ = writeln!(std::fs::File::options().append(true).create(true).open(home.join("said.log")).unwrap(), "broke\t{b}\t");
        }
        log = std::fs::read_to_string(home.join("said.log")).unwrap_or_default();
        if let Err(why) = judge(&log, &chats, &story) {
            let keep = std::env::temp_dir().join(format!("chuck-vandal-kept-{seed}"));
            let _ = std::fs::remove_dir_all(&keep);
            let _ = std::fs::rename(&home, &keep);
            panic!("seed {seed}, after round {round}: {why}\n{}\nkept in {}", story.join("\n"), keep.display());
        }
    }
    // the last one ends what a killed one left behind; then nothing is running any more
    let mut c = std::process::Command::new(std::env::current_exe().unwrap());
    let ok = c.env("CHUCK_VANDAL_WINDOW", "0").env("CHUCK_VANDAL_END", "close").env("HOME", &home).env("XDG_CONFIG_HOME", home.join(".config"))
        .env("XDG_DATA_HOME", home.join(".local/share")).env("XDG_CACHE_HOME", home.join(".cache")).env("XDG_RUNTIME_DIR", &home).env("GTK_A11Y", "none").status().unwrap();
    assert!(ok.success(), "seed {seed}: the last window");
    let end = Instant::now() + Duration::from_secs(5);
    while !left_running(&home).is_empty() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(left_running(&home).is_empty(), "seed {seed}: still running: {:?}", left_running(&home));
    let said = log.lines().filter(|l| l.starts_with("shown\t")).count();
    assert!(said as u64 >= rounds, "it said {said} things");
    if !tell {
        let _ = std::fs::remove_dir_all(&home);
    }
    println!("{rounds} rounds of vandalism (seed {seed}), {said} messages, none lost: ok ({} s)", began.elapsed().as_secs());
}

/// Something bad happens to Chuck's files. -> what.
fn sabotage(d: &mut Dice, home: &Path, chats: &Path, config: &Path) -> String {
    let mut all: Vec<PathBuf> = std::fs::read_dir(chats).map(|r| r.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect()).unwrap_or_default();
    all.sort();
    let settings = config.join("settings.json");
    match d.roll(10) {
        0 => { let _ = std::fs::write(&settings, "{\"look\": \"da"); "half a settings file".into() }
        1 => { let _ = std::fs::write(&settings, r#"{"look":7,"text_scale":"huge","budget_day_usd":"x","voice_speed":[],"fleet_auto_continue":"yes","access":{"a":1},"sidebar":-1}"#); "settings of the wrong kind".into() }
        2 => { let _ = std::fs::write(&settings, [0u8, 159, 146, 150, 255]); "settings that are no text".into() }
        3 => { let _ = std::fs::remove_file(&settings); "no settings".into() }
        4 => { let _ = std::fs::remove_dir_all(home.join("code/one")); "the project folder is gone".into() }
        5 => { let _ = std::fs::remove_dir_all(home.join(".cache")); "the cache is gone".into() }
        6 if !all.is_empty() => {
            // (a backup program touches one: the same words, another date)
            let _ = std::fs::File::options().write(true).open(d.of(&all)).and_then(|f| f.set_modified(std::time::SystemTime::now()));
            "one was touched".into()
        }
        7 | 8 if !all.is_empty() => {
            let p = d.of(&all);
            let t = std::fs::read_to_string(p).unwrap_or_default();
            // (what the AI is told of comes before the conversation itself, and begins further on in it)
            // (and a card may name another one: the first thing said in it, before a job or during one)
            let first = t.split_once("\"entries\":").map_or(&t[..], |x| x.1).split("{\"k\":\"").skip(1).filter(|e| e.starts_with("user\"") || e.starts_with("steer\""))
                .find_map(|e| marks(e, 'm').into_iter().next()).unwrap_or_default();
            let half = t.char_indices().nth(t.chars().count() / 2).map_or(0, |(i, _)| i);
            let _ = std::fs::write(p, &t[..half]);
            format!("broke {first}")
        }
        _ => { let _ = std::fs::create_dir_all(chats.join(format!("{}.json", d.roll(1000)))); let _ = std::fs::write(chats.join("notes.json"), "[]"); let _ = std::fs::write(chats.join("x.json.tmp"), "{"); "things that don't belong there".into() }
    }
}

/// Is everything there that has to be? `log`: what was seen on the screens.
fn judge(log: &str, chats: &Path, story: &[String]) -> Result<(), String> {
    let mut files: BTreeMap<PathBuf, (Vec<String>, Vec<String>)> = BTreeMap::new();
    for e in std::fs::read_dir(chats).map_err(|e| e.to_string())?.flatten().filter(|e| e.path().extension().is_some_and(|x| x == "json") && e.path().is_file()) {
        let text = std::fs::read_to_string(e.path()).map_err(|e| e.to_string())?;
        // (one that was broken and not opened since stays as it is)
        let Ok(v) = serde_json::from_str::<Value>(&text) else { continue };
        let Some(entries) = v["entries"].as_array() else { continue };
        let of = |k: char, kinds: &[&str]| entries.iter().filter(|e| kinds.contains(&e["k"].as_str().unwrap_or(""))).flat_map(|e| marks(e["text"].as_str().unwrap_or(""), k)).collect::<Vec<_>>();
        let mut said = of('m', &["user", "steer"]);
        // (said too late for a job that was stopped: it is back in the box)
        said.extend(v["drafts"].as_array().into_iter().flatten().flat_map(|d| marks(d[1].as_str().unwrap_or(""), 'm')));
        files.insert(e.path(), (said, of('a', &["lead", "card", "paused"])));
    }
    let lines: Vec<Vec<&str>> = log.lines().map(|l| l.split('\t').collect()).filter(|l: &Vec<&str>| l.len() == 3).collect();
    // what was broken from outside, or deleted by hand, owes nothing (with all that was said in it until then)
    let mut home_of: BTreeMap<&str, &str> = BTreeMap::new();
    // (one that was broken is begun anew with what Chuck remembers of it, and is called by another message of it from then on)
    let mut homes: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let mut excused: BTreeSet<&str> = BTreeSet::new();
    let (mut gone, mut taken) = (BTreeSet::<&str>::new(), BTreeSet::<&str>::new());
    for l in &lines {
        match l[0] {
            "shown" | "answered" => { home_of.insert(l[1], l[2]); homes.entry(l[1]).or_default().insert(l[2]); }
            "broke" => { excused.insert(l[1]); excused.extend(homes.get(l[1]).into_iter().flatten()); }
            "deleted" => { gone.insert(l[1]); }
            "withdrawn" => { taken.insert(l[1]); }
            "undeleted" => { gone.remove(l[1]); }
            "froze" => return Err(format!("the window hung for {} ms after: {}", l[1], l[2])),
            // (/continue in a new one goes on with a paused job whose own conversation was deleted)
            "mixed" if gone.contains(l[1]) || gone.contains(l[2]) => {}
            "mixed" => return Err(format!("a conversation heard another: {} and {}", l[1], l[2])),
            "complained" => return Err(format!("the toolkit complains: {}", l[2])),
            _ => {}
        }
    }
    let ok = |t: &str| taken.contains(t) || excused.contains(t) || homes.get(t).is_some_and(|h| h.iter().any(|h| excused.contains(h))) || gone.contains(home_of.get(t).copied().unwrap_or(t));
    for l in &lines {
        let (kind, t) = (l[0], l[1]);
        if !matches!(kind, "shown" | "answered") || ok(t) {
            continue;
        }
        let n: usize = files.values().map(|(m, a)| if kind == "shown" { m } else { a }.iter().filter(|x| *x == t).count()).sum();
        if n == 0 {
            return Err(format!("{} {t} (in the conversation of {}) was on the screen, and is nowhere", if kind == "shown" { "message" } else { "the answer to" }, l[2]));
        }
        if n > 1 && kind == "shown" {
            return Err(format!("message {t} is kept {n} times: {:?}", files.iter().filter(|(_, (m, _))| m.iter().any(|x| x == t)).map(|(p, _)| p.file_name().unwrap()).collect::<Vec<_>>()));
        }
        let with = files.values().find(|(m, _)| m.iter().any(|x| x == t));
        if kind == "answered" && !with.is_some_and(|(_, a)| a.iter().any(|x| x == t)) {
            return Err(format!("the answer to {t} isn't where the question is"));
        }
        // said in the same conversation: kept in the same one
        if kind == "shown" && !with.is_some_and(|(m, _)| m.iter().any(|x| x == l[2])) {
            return Err(format!("{t} was said in the conversation of {}, and is kept in another", l[2]));
        }
    }
    for (p, (m, _)) in &files {
        // in the order they were said (each window counts its own)
        let mut last: BTreeMap<&str, u64> = BTreeMap::new();
        for t in m {
            let (w, n) = t.split_once('x').unwrap();
            let n: u64 = n.parse().unwrap();
            if last.insert(w, n).is_some_and(|l| l > n) {
                return Err(format!("out of order in {}: {m:?}", p.display()));
            }
        }
        if let Some(first) = m.first().filter(|f| gone.contains(f.as_str()) && home_of.get(f.as_str()) == Some(&f.as_str())) {
            // (another window that has it open and says something in it brings it back, rightly)
            if story.iter().all(|s| s.contains("1 window")) {
                return Err(format!("the conversation of {first} was deleted and is back"));
            }
        }
    }
    Ok(())
}

/// One window, and whoever is at it.
fn window(seed: u64) {
    let home = PathBuf::from(std::env::var_os("HOME").unwrap());
    let quiet = seed == 0;
    let me = std::process::id();
    let now = Arc::new(Mutex::new(String::from("the start")));
    let wrong = complaints(&now);
    let book = home.join("said.log");
    let note = move |kind: &str, a: &str, b: &str| {
        let line = format!("{kind}\t{a}\t{}\n", b.replace(['\n', '\t'], " "));
        std::fs::File::options().append(true).create(true).open(&book).unwrap().write_all(line.as_bytes()).unwrap();
    };

    // the AI: it answers the last message, and sees whether it hears another conversation
    let (n3, dice3) = (note.clone(), Mutex::new(Dice(seed * 31 + 7)));
    let model = chuck_model::Scripted::new().chunk(11).respond(move |r| {
        let mut asked = Vec::new();
        for m in r.messages.iter().filter(|m| m["role"] != "system") {
            let text = m["content"].as_str().map(str::to_string).unwrap_or_else(|| m["content"].to_string());
            asked.extend(marks(&text, 'm'));
            // (each message carries the first of its conversation, as far as the hands know it)
        }
        // (what was said lately in others of the same folder stands in the instructions, and is meant to)
        let firsts: BTreeSet<String> = r.messages.iter().filter(|m| m["role"] != "system").map(|m| m["content"].to_string()).flat_map(|t| t.split("first:").skip(1)
            .map(|w| w.chars().take_while(char::is_ascii_alphanumeric).collect::<String>())
            // (the word "first:" may stand anywhere; the mark has something right after it)
            .filter(|w| !w.is_empty()).collect::<Vec<_>>()).collect();
        if firsts.len() > 1 {
            let f: Vec<&String> = firsts.iter().collect();
            n3("mixed", f[0], f[1]);
        }
        let last = asked.last().cloned().unwrap_or_default();
        let turns = r.messages.iter().rev().take_while(|m| !(m["role"] == "user" && marks(&m["content"].to_string(), 'm').contains(&last))).filter(|m| m["role"] == "assistant").count();
        let mut d = dice3.lock().unwrap();
        let (kind, wait) = (d.roll(9), [3u64, 30, 120, 400][d.roll(4)]);
        drop(d);
        std::thread::sleep(Duration::from_millis(wait));
        let end = format!("That is it: a{last}a.");
        match kind {
            0 if turns == 0 => "Looking.\n```bash\nsleep 0.4; echo there\n```".into(),
            1 if turns == 0 => "```bash\nsleep 4\n```".into(),
            2 if turns == 0 => "```ask\nWhich?\n- Blue\n- Red\n```".into(),
            3 if turns == 0 => format!("```write note-{me}.md\nx\n```"),
            4 => format!("{}\n\n{end}", "A long story goes on and on. ".repeat(120)),
            5 => format!("```criteria\n- it is there :: verify: true\n```\n```done\n{end}\n```"),
            6 if turns == 0 => "```bg start web\nsleep 60\n```".into(),
            7 => format!("```remember\nthe number {last} matters\n```\n{end}"),
            _ => end,
        }
    });

    // whether the window still answers: this beats in its loop, and a watcher listens
    let beat = Arc::new(AtomicU64::new(0));
    let t0 = Instant::now();
    let b2 = beat.clone();
    glib::timeout_add_local(Duration::from_millis(15), move || {
        b2.store(t0.elapsed().as_millis() as u64, Ordering::SeqCst);
        glib::ControlFlow::Continue
    });
    let ending = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (n4, now4, e4) = (note.clone(), now.clone(), ending.clone());
    std::thread::spawn(move || {
        // (in time this process had: when the whole computer stands still, the window does too, and when others have all
        // of its processors, the window waits for its turn: how long, the system counts)
        let queued = || std::fs::read_to_string(format!("/proc/self/task/{}/schedstat", std::process::id())).ok()
            .and_then(|t| t.split_whitespace().nth(1)?.parse::<u64>().ok()).unwrap_or(0) / 1_000_000;
        let (mut told, mut own, mut before, mut since) = (0, 0, Instant::now(), (0, 0, 0));
        let most = std::env::var("CHUCK_VANDAL_STILL").ok().and_then(|v| v.parse().ok()).unwrap_or(1500);
        loop {
            std::thread::sleep(Duration::from_millis(50));
            own += before.elapsed().as_millis().min(80) as u64;
            before = Instant::now();
            let last = beat.load(Ordering::SeqCst);
            if last != since.0 {
                since = (last, own, queued());
            }
            let gap = (own - since.1).saturating_sub(queued() - since.2);
            if last > 0 && gap > most && told != last && !e4.load(Ordering::SeqCst) {
                told = last;
                n4("froze", &gap.to_string(), &now4.lock().unwrap());
            }
        }
    });

    let dice = Rc::new(RefCell::new(Dice(seed.max(1) * 104_729 + 5)));
    let (said, seen, done) = (AtomicUsize::new(0), RefCell::new(BTreeSet::<String>::new()), Rc::new(Cell::new(false)));
    let home6 = home.clone();
    let (n5, home5, end_mark, done2, now5) = (note.clone(), home.clone(), home.join("now"), done.clone(), now.clone());
    let tell = std::env::var_os("CHUCK_VANDAL_TELL").is_some();
    let ends_itself = std::env::var("CHUCK_VANDAL_END").is_ok_and(|e| e == "close");
    let (mut left, mut been) = (0, Seen::default());
    glib::timeout_add_local(Duration::from_millis(45), move || {
        let Some((win, on)) = on_screen() else { return glib::ControlFlow::Continue };
        been.look();
        assert_eq!(wordy(&on), None);
        let mut d = dice.borrow_mut();
        // what is on the screen now: to be there for good
        let bubbles: Vec<String> = on.iter().filter(|w| w.has_css_class("user-bubble")).flat_map(|b| marks(&words(b), 'm')).collect();
        // (which conversation this is: the first thing said in it is its name in the list; at first it is in no list)
        let named = on.iter().filter(|w| w.has_css_class("chat-current")).find_map(|r| marks(&words(r), 'm').into_iter().next());
        let first = bubbles.first().map(|b| named.unwrap_or_else(|| b.clone()));
        if let Some(f) = &first {
            for t in &bubbles {
                if seen.borrow_mut().insert(format!("m{t}")) {
                    n5("shown", t, f);
                }
            }
            for w in on.iter().filter_map(|w| w.downcast_ref::<gtk::Label>()) {
                let text = w.text();
                if text.len() < 4000 && text.contains("That is it: a") && w.ancestor(gtk::ScrolledWindow::static_type()).is_some_and(|s| s.has_css_class("chat-scroll")) {
                    for t in marks(&text, 'a') {
                        // (an answer counts once its turn is over: until then it is still being written)
                        if bubbles.contains(&t) && !on.iter().any(|w| w.has_css_class("stopbtn")) && seen.borrow_mut().insert(format!("a{t}")) {
                            n5("answered", &t, f);
                        }
                    }
                }
            }
        }
        if (ends_itself && end_mark.exists()) || quiet {
            left += 1;
            // (it says what it has to say about a job it is stopping)
            if left < if quiet { 30 } else { 2 } {
                return glib::ControlFlow::Continue;
            }
            if let Some(x) = win.downcast_ref::<adw::ApplicationWindow>().and_then(|w| w.visible_dialog()) {
                x.force_close();
                return glib::ControlFlow::Continue;
            }
            // (nothing that was closed is still in memory; what is on its way out has a moment for it)
            let still = been.strays();
            if !still.is_empty() && !ends_itself {
                assert!(left < 300, "in no window any more, and still there:\n   {}", still.join("\n   "));
                return glib::ControlFlow::Continue;
            }
            ending.store(true, Ordering::SeqCst);
            done2.set(true);
            hands::close(&win);
            return glib::ControlFlow::Break;
        }
        let did = |s: String| {
            if tell {
                eprintln!("[{me}] {s}");
            }
            // (what led to it, should something be wrong afterwards)
            let _ = std::fs::File::options().append(true).create(true).open(home6.join("did.log")).and_then(|mut f| writeln!(f, "{:>7} [{me}] {s}", t0.elapsed().as_millis()));
            *now5.lock().unwrap() = s;
        };
        let rows: Vec<(gtk::Button, String)> = on.iter().filter(|w| w.has_css_class("chat-open")).filter_map(|w| w.clone().downcast::<gtk::Button>().ok())
            .map(|b| { let t = marks(&words(b.upcast_ref()), 'm').first().cloned().unwrap_or_default(); (b, t) }).collect();
        let button = |text: &str| on.iter().rev().filter_map(|w| w.downcast_ref::<gtk::Button>()).find(|b| b.label().is_some_and(|l| l == text)).cloned();
        let input = on.iter().find_map(|w| w.downcast_ref::<gtk::TextView>()).cloned();
        // (what came back into the box unread, and is typed over there, is taken back by who said it)
        let n6 = n5.clone();
        let type_in = move |input: &gtk::TextView, text: &str| {
            let b = input.buffer();
            for t in marks(&b.text(&b.start_iter(), &b.end_iter(), false), 'm') {
                n6("withdrawn", &t, "");
            }
            b.set_text(text);
        };
        let act = d.roll(100);
        match act {
            0..=33 => {
                let Some(input) = input else { return glib::ControlFlow::Continue };
                let twice = d.chance(8);
                let many = if d.chance(6) { 6 } else { 1 };
                let pad = d.of(&["", " please", "\n\nand <b>this</b> & that", " 😀 日本語", " `code` **bold", " \u{202e}abc"]).to_string();
                drop(d);
                for _ in 0..many {
                    let t = format!("{me}x{}", said.fetch_add(1, Ordering::SeqCst));
                    did(format!("say m{t}m{}", if twice { ", with Enter pressed twice" } else { "" }));
                    type_in(&input, &format!("m{t}m {}{pad}", first.as_ref().map(|f| format!("first:{f}")).unwrap_or_default()));
                    press(input.upcast_ref(), gdk::Key::Return, gdk::ModifierType::empty());
                    if twice {
                        press(input.upcast_ref(), gdk::Key::Return, gdk::ModifierType::empty());
                    }
                }
            }
            34..=53 if !rows.is_empty() => {
                let (b, t) = d.of(&rows).clone();
                let back = d.chance(20).then(|| d.of(&rows).clone());
                drop(d);
                did(format!("open the conversation of {t}"));
                b.emit_clicked();
                if let Some((b, t)) = back {
                    did(format!("and at once that of {t}"));
                    b.emit_clicked();
                }
            }
            54..=58 if !rows.is_empty() => {
                // delete one (one at work is stopped by the same button)
                let (b, t) = d.of(&rows).clone();
                drop(d);
                let Some(del) = b.parent().and_then(|p| p.last_child()).and_downcast::<gtk::Button>() else { return glib::ControlFlow::Continue };
                if t.is_empty() {
                    return glib::ControlFlow::Continue;
                }
                let stops = del.tooltip_text().is_some_and(|t| t.starts_with("Stop"));
                did(format!("{} the conversation of {t}", if stops { "stop" } else { "delete" }));
                if !stops {
                    n5("deleted", &t, "");
                }
                del.emit_clicked();
            }
            59..=62 => {
                if let Some(b) = button("Undo") {
                    // (the message says which one it brings back)
                    let t = b.parent().map(|p| marks(&words(&p), 'm')).unwrap_or_default().first().cloned().unwrap_or_default();
                    did(format!("bring back the conversation of {t}"));
                    drop(d);
                    b.emit_clicked();
                    // (owed again: it is on the disk when this comes back)
                    if !t.is_empty() {
                        n5("undeleted", &t, "");
                    }
                }
            }
            63..=72 => {
                let n = if d.chance(15) { 12 } else { 1 };
                drop(d);
                did(format!("Ctrl+N, {n} times"));
                for _ in 0..n {
                    press(win.upcast_ref(), gdk::Key::n, gdk::ModifierType::CONTROL_MASK);
                }
            }
            73..=76 => {
                did("Esc".into());
                drop(d);
                press(win.upcast_ref(), gdk::Key::Escape, gdk::ModifierType::empty());
            }
            77..=84 => {
                let Some(input) = input else { return glib::ControlFlow::Continue };
                let cmd = d.of(&["/continue", "/undo", "/diff", "/cost", "/clear", "keep going", "/continue \u{0}x", "/access ask", "/access full", "/export /nowhere/at/all.md", "/model", "/remind in 1s: x", "/nonsense"]).to_string();
                did(format!("say {cmd}"));
                drop(d);
                type_in(&input, cmd.replace('\u{0}', "").as_str());
                press(input.upcast_ref(), gdk::Key::Return, gdk::ModifierType::empty());
            }
            85..=88 => {
                // the project moves under it
                let to = home5.join(d.of(&["code/one", "code/two", "code/none", "."]));
                did(format!("/folder {}", to.display()));
                drop(d);
                if let Some(input) = input {
                    type_in(&input, &format!("/folder {}", to.display()));
                    press(input.upcast_ref(), gdk::Key::Return, gdk::ModifierType::empty());
                }
            }
            89..=92 => {
                // half a sentence is left in the box
                did("type and leave it".into());
                drop(d);
                if let Some(input) = input {
                    type_in(&input, "half a sente");
                }
            }
            93..=95 => {
                let (w, h) = (380 + d.roll(1100) as i32, 380 + d.roll(600) as i32);
                did(format!("make it {w}×{h}"));
                win.set_default_size(w, h);
            }
            _ => {
                // an answer to what it asks
                if let Some(b) = button("Blue").or_else(|| button("Allow")).or_else(|| button("Keep going")) {
                    did(format!("press {}", b.label().unwrap_or_default()));
                    drop(d);
                    b.emit_clicked();
                }
            }
        }
        glib::ControlFlow::Continue
    });
    let folder = home.join("code/one");
    let code = chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(model)), folder: folder.is_dir().then_some(folder), shot: Some((home.join(format!("end-{me}.png")), 600_000)),
                                                 checkpoints: Some(home.join("points")), width: 1100, height: 760, ..Default::default() });
    for w in wrong.lock().unwrap().iter() {
        note("complained", "", w);
    }
    // (a logout ends it from outside)
    assert!((done.get() || std::env::var("CHUCK_VANDAL_END").is_ok_and(|e| e == "term")) && code == 0, "the window went away with {code} after: {}", now.lock().unwrap());
}
