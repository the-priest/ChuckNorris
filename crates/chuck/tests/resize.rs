//! The terminal window changes its size all the time while a job prints and somebody types: every word of the AI is there
//! once, nothing of what moves is left behind, and what is typed stands at the end, once, as it was typed.
//! In tmux, which breaks rows anew as the windows of today do. `CHUCK_RESIZE_ROUNDS=200` goes on for longer.

use serde_json::json;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

/// A home with an AI that gives these replies, one after the other.
fn home(seed: u64, replies: Vec<String>) -> PathBuf {
    let h = std::env::temp_dir().join(format!("chuck-resize-{seed}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&h);
    std::fs::create_dir_all(h.join(".config/chucknorris")).unwrap();
    std::fs::create_dir_all(h.join("proj")).unwrap();
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1", l.local_addr().unwrap());
    let s = json!({"provider": "custom", "providers": {"custom": {"base": base, "key": "k", "model": "m"}}, "tts": false, "access": "full"});
    std::fs::write(h.join(".config/chucknorris/settings.json"), s.to_string()).unwrap();
    std::thread::spawn(move || {
        let n = AtomicUsize::new(0);
        for mut c in l.incoming().flatten() {
            let mut r = BufReader::new(c.try_clone().unwrap());
            let (mut first, mut long) = (String::new(), 0);
            let _ = r.read_line(&mut first);
            loop {
                let mut line = String::new();
                if r.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                    break;
                }
                if let Some(l) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    long = l.trim().parse().unwrap_or(0);
                }
            }
            let _ = r.read_exact(&mut vec![0; long]);
            if !first.starts_with("POST") {
                let list = r#"{"data":[{"id":"m"}]}"#;
                let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{list}", list.len());
                continue;
            }
            let text = &replies[n.fetch_add(1, Ordering::SeqCst).min(replies.len() - 1)];
            let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n");
            for part in text.chars().collect::<Vec<_>>().chunks(20) {
                let _ = write!(c, "data: {}\n\n", json!({"choices": [{"delta": {"content": part.iter().collect::<String>()}}]}));
                let _ = c.flush();
                std::thread::sleep(Duration::from_millis(10));
            }
            let _ = write!(c, "data: {}\n\ndata: [DONE]\n\n", json!({"choices": [{"delta": {}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 9, "completion_tokens": 9}}));
        }
    });
    h
}

struct Tmux(String);

impl Tmux {
    fn run(&self, args: &[&str]) -> String {
        let o = Command::new("tmux").args(["-L", &self.0, "-f", "/dev/null"]).args(args).env_remove("TMUX").env("LANG", "C.UTF-8").output().unwrap();
        String::from_utf8_lossy(&o.stdout).into_owned()
    }

    /// All that was ever printed, rows that belong together as one.
    fn all(&self) -> String {
        self.run(&["capture-pane", "-p", "-S", "-", "-J"])
    }

    fn wait(&self, what: &str) {
        let t = Instant::now();
        while !self.all().contains(what) {
            assert!(t.elapsed() < Duration::from_secs(40), "waited for {what:?}:\n{}", self.all());
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for Tmux {
    fn drop(&mut self) {
        self.run(&["kill-server"]);
    }
}

/// What somebody types, and what it comes to.
struct Hand {
    held: Vec<char>,
    at: usize,
}

impl Hand {
    fn types(&mut self, t: &Tmux, d: &mut Dice) {
        match d.roll(10) {
            0 if self.at > 0 => {
                self.at -= 1;
                self.held.remove(self.at);
                t.run(&["send-keys", "BSpace"]);
            }
            1 if self.at > 0 => {
                self.at -= 1;
                t.run(&["send-keys", "Left"]);
            }
            2 if self.at < self.held.len() => {
                self.at += 1;
                t.run(&["send-keys", "Right"]);
            }
            _ => {
                let c = "abcdefg hij漢字é".chars().nth(d.roll(14)).unwrap();
                self.held.insert(self.at, c);
                self.at += 1;
                t.run(&["send-keys", "-l", "--", &c.to_string()]);
            }
        }
    }
}

/// (Never squeezed so much at once that what moves has no room in it: see `a_window_squeezed_small_leaves_no_copies`.)
fn resized(t: &Tmux, d: &mut Dice) {
    let (wide, high) = (24 + d.roll(96), 8 + d.roll(32));
    let now: usize = t.run(&["display-message", "-p", "#{pane_width}"]).trim().parse().unwrap_or(0);
    t.run(&["resize-window", "-x", &wide.to_string(), "-y", &(if wide < now { high.max(24) } else { high }).to_string()]);
}

fn round(seed: u64) {
    let mut d = Dice(seed * 7919 + 88_172_645_463_325_252);
    let said: Vec<Vec<String>> = (0..2 + d.roll(2)).map(|n| (0..5 + d.roll(50)).map(|i| format!("w{n}x{i}")).collect()).collect();
    let mut replies: Vec<String> = said.iter().enumerate().map(|(n, w)| format!("{}\n\n```bash\nfor i in $(seq 1 {}); do echo out{n}-$i-end; sleep 0.03; done; echo L{n}-{}\n```",
        w.join(" "), 5 + d.roll(30), "abcdefghij".repeat(1 + d.roll(30)))).collect();
    replies.push("All of it was printed, as FINALWORD says.\n\n```done\nEverything was printed: FINALWORD.\n```".into());
    let home = home(seed, replies);
    let t = Tmux(format!("chuck-resize-{seed}-{}", std::process::id()));
    let run = |p: &Path| format!("cd '{0}/proj'; export HOME='{0}' XDG_RUNTIME_DIR='{0}' LANG=C.UTF-8; '{1}' chat; echo left; sleep 100", p.display(), env!("CARGO_BIN_EXE_chuck"));
    t.run(&["new-session", "-d", "-x", "100", "-y", "30", &run(&home)]);
    t.run(&["set-option", "-g", "history-limit", "50000"]);
    t.wait("to leave");
    t.run(&["send-keys", "-l", "please print a lot"]);
    t.run(&["send-keys", "Enter"]);
    let (mut hand, since) = (Hand { held: vec![], at: 0 }, Instant::now());
    let mut tries = 0;
    loop {
        std::thread::sleep(Duration::from_millis(d.roll(70) as u64));
        assert!(since.elapsed() < Duration::from_secs(90), "seed {seed}: the job never ended:\n{}", t.all());
        tries += 1;
        if tries % 4 != 0 {
            hand.types(&t, &mut d);
        } else if t.all().contains("FINALWORD") {
            break;
        } else {
            resized(&t, &mut d);
        }
    }
    // the same with nothing running (tmux says a new size a quarter of a second late, and later when much goes on: nobody
    // types that soon after)
    let told = || {
        let since = Instant::now();
        loop {
            let at = t.run(&["display-message", "-p", "#{pane_tty} #{pane_height} #{pane_width}"]);
            let (tty, size) = at.trim().split_once(' ').unwrap();
            let has = Command::new("stty").args(["-F", tty, "size"]).output().unwrap();
            if String::from_utf8_lossy(&has.stdout).trim() == size {
                break;
            }
            assert!(since.elapsed() < Duration::from_secs(20), "seed {seed}: tmux never told the size");
            std::thread::sleep(Duration::from_millis(30));
        }
        std::thread::sleep(Duration::from_millis(400));
    };
    told();
    let none = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    // (nor changes the window before what was typed is on the screen, however busy the computer is)
    let stands = |hand: &Hand| {
        let (typed, since) = (none(&hand.held.iter().collect::<String>()), Instant::now());
        while !none(&t.all()).ends_with(&format!("›{typed}")) && since.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(30));
        }
    };
    for _ in 0..5 {
        for _ in 0..4 {
            hand.types(&t, &mut d);
        }
        stands(&hand);
        std::thread::sleep(Duration::from_millis(100));
        resized(&t, &mut d);
        told();
        stands(&hand);
    }
    let all = t.all();
    assert!(!all.contains(|c| "⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏".contains(c)), "seed {seed}: something of what moved was left behind:\n{all}");
    let words: Vec<&str> = all.split(|c: char| !c.is_ascii_alphanumeric()).collect();
    for w in said.iter().flatten() {
        assert_eq!(words.iter().filter(|x| *x == w).count(), 1, "seed {seed}: {w} is not there once:\n{all}");
    }
    let (typed, seen) = (none(&hand.held.iter().collect::<String>()), none(&all));
    assert!(seen.ends_with(&format!("›{typed}")), "seed {seed}: {typed:?} was typed:\n{all}");
    let begins: String = typed.chars().take(12).collect();
    assert!(typed.chars().count() < 12 || seen.matches(&begins).count() == 1, "seed {seed}: what was typed is there twice:\n{all}");
    // the cursor is seen again, here and after it
    assert_eq!(t.run(&["display-message", "-p", "#{cursor_flag}"]).trim(), "1", "seed {seed}");
    t.run(&["send-keys", "C-c"]);
    t.run(&["send-keys", "C-d"]);
    t.wait("left");
    assert_eq!(t.run(&["display-message", "-p", "#{cursor_flag}"]).trim(), "1", "seed {seed}");
    drop(t);
    let _ = std::fs::remove_dir_all(home);
}

#[test]
fn a_window_that_changes_its_size_leaves_nothing_behind() {
    if !Command::new("tmux").arg("-V").output().is_ok_and(|o| o.status.success()) {
        eprintln!("skipped: no tmux");
        return;
    }
    let rounds: u64 = std::env::var("CHUCK_RESIZE_ROUNDS").ok().and_then(|r| r.parse().ok()).unwrap_or(4);
    let next = std::sync::atomic::AtomicU64::new(1);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| loop {
                let seed = next.fetch_add(1, Ordering::SeqCst);
                if seed > rounds {
                    break;
                }
                round(seed);
            });
        }
    });
}

/// A question stands there once, whole, with what is typed under it, whatever the window does meanwhile, and the answer
/// that arrives is the one that was typed.
#[test]
fn a_question_stays_whole_while_the_window_changes() {
    if !Command::new("tmux").arg("-V").output().is_ok_and(|o| o.status.success()) {
        eprintln!("skipped: no tmux");
        return;
    }
    let seed = 7_000_001;
    let mut d = Dice(seed);
    let home = home(seed, vec![
        "First this.\n\n```ask\nWhich colour should the front page have, given that the old one was thought to be a little too dark by nearly everybody?\n- Blue, like the logo\n- Green\n- Something else entirely\n```".into(),
        "```write colour.txt\nasked\n```".into(),
        "```done\nThe page is as you said: FINALWORD.\n```".into(),
    ]);
    let t = Tmux(format!("chuck-resize-{seed}-{}", std::process::id()));
    t.run(&["new-session", "-d", "-x", "100", "-y", "30", &format!("cd '{0}/proj'; export HOME='{0}' XDG_RUNTIME_DIR='{0}' LANG=C.UTF-8; '{1}' chat; echo left; sleep 100", home.display(), env!("CARGO_BIN_EXE_chuck"))]);
    t.wait("to leave");
    t.run(&["send-keys", "-l", "make the page"]);
    t.run(&["send-keys", "Enter"]);
    t.wait("your own answer");
    for part in ["Gre", "en with a", " little gold ", "at the edges"] {
        for _ in 0..4 {
            resized(&t, &mut d);
            std::thread::sleep(Duration::from_millis(60));
        }
        t.run(&["send-keys", "-l", part]);
    }
    let none = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    let since = Instant::now();
    while !none(&t.all()).ends_with(">Greenwithalittlegoldattheedges") {
        assert!(since.elapsed() < Duration::from_secs(20), "the answer isn't there as it was typed:\n{}", t.all());
        std::thread::sleep(Duration::from_millis(50));
    }
    let all = none(&t.all());
    for once in ["Whichcolourshould", "darkbynearlyeverybody?", "1.Blue,likethelogo", "2.Green", "3.Somethingelseentirely", "typeanumber,oryourownanswer", "Greenwithalittlegoldattheedges"] {
        assert_eq!(all.matches(once).count(), 1, "{once} is not there once:\n{}", t.all());
    }
    t.run(&["send-keys", "Enter"]);
    t.wait("FINALWORD");
    drop(t);
    let kept = Command::new("grep").args(["-rlF", "Green with a little gold at the edges"]).arg(home.join(".local/share/chucknorris")).output().unwrap();
    assert!(!kept.stdout.is_empty(), "the answer that was typed isn't the one that arrived");
    let _ = std::fs::remove_dir_all(home);
}

/// A window squeezed until what moves, broken into more rows, has no room in it: its first rows are among what was printed
/// before then, where nothing takes them away. But that is once. (Its cursor is in the first corner then, and clearing the
/// screen from there tmux keeps a copy of all of it: every letter and every turn left one.)
#[test]
fn a_window_squeezed_small_leaves_no_copies() {
    if !Command::new("tmux").arg("-V").output().is_ok_and(|o| o.status.success()) {
        eprintln!("skipped: no tmux");
        return;
    }
    let seed = 7_000_002;
    let home = home(seed, vec![format!("```bash\nfor i in $(seq 1 40); do echo out-$i-end; sleep 0.1; done; echo {}\n```", "abcdefghij".repeat(12)), "```done\nIt counted: FINALWORD.\n```".into()]);
    let t = Tmux(format!("chuck-resize-{seed}-{}", std::process::id()));
    t.run(&["new-session", "-d", "-x", "110", "-y", "14", &format!("cd '{0}/proj'; export HOME='{0}' XDG_RUNTIME_DIR='{0}' LANG=C.UTF-8; '{1}' chat; echo left; sleep 100", home.display(), env!("CARGO_BIN_EXE_chuck"))]);
    t.wait("to leave");
    t.run(&["send-keys", "-l", "count for me"]);
    t.run(&["send-keys", "Enter"]);
    t.wait("Running");
    let long: Vec<String> = (0..36).map(|n| format!("word{n}")).collect();
    t.run(&["send-keys", "-l", "--", &long.join(" ")]);
    t.wait("word35");
    t.run(&["resize-window", "-x", "24", "-y", "8"]);
    std::thread::sleep(Duration::from_millis(700));
    for _ in 0..8 {
        t.run(&["send-keys", "-l", "x"]);
        std::thread::sleep(Duration::from_millis(60));
    }
    t.wait("FINALWORD");
    std::thread::sleep(Duration::from_millis(400));
    let all = t.all();
    let turning = all.chars().filter(|c| "⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏".contains(*c)).count();
    assert!(turning <= 1, "{turning} copies of what moved were left behind:\n{all}");
    drop(t);
    let _ = std::fs::remove_dir_all(home);
}
