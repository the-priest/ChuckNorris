//! `chuck chat` in a terminal of its own: a paste is one message, Ctrl-C
//! stops the job and not the chat, and the terminal is given back as it was.

use serde_json::json;
use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

struct Chat {
    child: Child,
    term: File,
    theirs: OwnedFd,
    seen: Arc<Mutex<Vec<u8>>>,
}

impl Drop for Chat {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Chat {
    fn start(home: &Path, term: &str) -> Chat {
        let chat = Chat::start_as(home, term, &["chat"]);
        chat.wait("to leave", 1);
        chat.open_after("to leave");
        chat
    }

    fn start_as(home: &Path, term: &str, args: &[&str]) -> Chat {
        let (mut ours, mut theirs) = (0, 0);
        let mut size = libc::winsize { ws_row: 24, ws_col: 80, ws_xpixel: 0, ws_ypixel: 0 };
        // SAFETY: openpty fills two descriptors that are ours from here on
        let (ours, theirs) = unsafe {
            assert_eq!(libc::openpty(&mut ours, &mut theirs, std::ptr::null_mut(), std::ptr::null_mut(), &raw mut size), 0);
            libc::fcntl(ours, libc::F_SETFD, libc::FD_CLOEXEC);
            (File::from_raw_fd(ours), OwnedFd::from_raw_fd(theirs))
        };
        let end = || Stdio::from(theirs.try_clone().unwrap());
        let mut c = Command::new(env!("CARGO_BIN_EXE_chuck"));
        if args[0] == "open" {
            c.args(args).current_dir(home.join("proj"));
        } else {
            c.arg(args[0]).arg("-C").arg(home.join("proj")).args(&args[1..]);
        }
        c.env_clear().env("HOME", home).env("PATH", "/usr/bin:/bin").env("TERM", term)
            .stdin(end()).stdout(end()).stderr(end());
        // SAFETY: only calls that may be made between fork and exec
        unsafe {
            c.pre_exec(|| {
                libc::setsid();
                libc::ioctl(0, libc::TIOCSCTTY as _, 0);
                Ok(())
            });
        }
        let child = c.spawn().unwrap();
        let seen = Arc::new(Mutex::new(vec![]));
        let (s, mut r) = (seen.clone(), ours.try_clone().unwrap());
        std::thread::spawn(move || {
            let mut b = [0; 4096];
            while let Ok(n @ 1..) = r.read(&mut b) {
                s.lock().unwrap().extend_from_slice(&b[..n]);
            }
        });
        Chat { child, term: ours, theirs, seen }
    }

    fn text(&self) -> String {
        String::from_utf8_lossy(&self.seen.lock().unwrap()).into_owned()
    }

    fn key(&mut self, k: &str) {
        self.term.write_all(k.as_bytes()).unwrap();
    }

    fn wait(&self, what: &str, times: usize) {
        let t = Instant::now();
        while self.text().matches(what).count() < times {
            assert!(t.elapsed() < Duration::from_secs(20), "waited for {what:?} ({times}):\n{}", self.text());
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// The AI was asked something again.
    fn wait_asked(&self, home: &Path, before: u64) {
        let t = Instant::now();
        while asked(home) == before {
            assert!(t.elapsed() < Duration::from_secs(20), "it was never asked:\n{}", self.text());
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// It waits for a request again, after the last `what`.
    fn open_after(&self, what: &str) {
        let t = Instant::now();
        while !self.text().rsplit(what).next().unwrap_or("").contains('›') {
            assert!(t.elapsed() < Duration::from_secs(20), "no prompt after {what:?}:\n{}", self.text());
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Typing shows, and Return ends a line: a terminal as a shell wants it.
    fn as_found(&self) -> bool {
        // SAFETY: fills a termios of our own
        unsafe {
            let mut t: libc::termios = std::mem::zeroed();
            // (when who it belonged to has ended, a Mac takes it away from everybody but the side that made it)
            assert_eq!(libc::tcgetattr(if cfg!(target_os = "macos") { self.term.as_raw_fd() } else { self.theirs.as_raw_fd() }, &mut t), 0);
            t.c_lflag & (libc::ECHO | libc::ICANON | libc::ISIG) == libc::ECHO | libc::ICANON | libc::ISIG && t.c_iflag & libc::ICRNL != 0
        }
    }

    fn ends(&mut self) -> i32 {
        let t = Instant::now();
        loop {
            if let Some(s) = self.child.try_wait().unwrap() {
                return s.code().unwrap_or(-1);
            }
            assert!(t.elapsed() < Duration::from_secs(20), "it goes on:\n{}", self.text());
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

/// A home with an AI that never answers; which models it has, it says only
/// the second time. (Each time it is asked, `asked` in that home grows.)
fn home(name: &str) -> PathBuf {
    let h = std::env::temp_dir().join(format!("chuck-typing-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&h);
    std::fs::create_dir_all(h.join(".config/chucknorris")).unwrap();
    std::fs::create_dir_all(h.join("proj")).unwrap();
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1", l.local_addr().unwrap());
    let s = json!({"provider": "custom", "providers": {"custom": {"base": base, "key": "k", "model": "m"}}, "tts": false});
    std::fs::write(h.join(".config/chucknorris/settings.json"), s.to_string()).unwrap();
    let asked = h.join("asked");
    std::thread::spawn(move || {
        let mut open = vec![];
        let mut lists = 0;
        for mut c in l.incoming().flatten() {
            let mut b = [0; 4096];
            let n = c.read(&mut b).unwrap_or(0);
            if b[..n].starts_with(b"GET /v1/models") {
                lists += 1;
                if lists > 1 {
                    let list = r#"{"data":[{"id":"m"}]}"#;
                    let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{list}", list.len());
                    continue;
                }
            }
            if b[..n].starts_with(b"POST ") {
                let _ = File::options().create(true).append(true).open(&asked).and_then(|mut f| f.write_all(b"."));
            }
            open.push(c);
        }
    });
    h
}

fn asked(home: &Path) -> u64 {
    std::fs::metadata(home.join("asked")).map_or(0, |m| m.len())
}

#[test]
fn a_paste_is_one_message_and_the_terminal_is_given_back() {
    let h = home("paste");
    let mut c = Chat::start(&h, "xterm-256color");
    c.wait("›", 1);
    assert!(!c.as_found());
    c.key("\x1b[200~/nope one\ntwo\n/nope three\n\x1b[201~");
    c.key("\x1b[D\x1b[Dx\r");
    c.wait("There is no /nope:", 1);
    c.wait("›", 2);
    c.key("\x1b[A\r"); // (once more)
    c.wait("There is no /nope:", 2);
    c.key("half a line\x03\x04"); // Ctrl-C takes the line back; Ctrl-D on an empty one leaves
    assert_eq!(c.ends(), 0);
    assert!(c.as_found(), "the terminal is as it was");
    assert_eq!(c.text().matches("There is no /nope:").count(), 2, "{}", c.text());
    assert!(!c.text().contains("^["), "{}", c.text());
    let kept = std::fs::read_to_string(h.join(".local/share/chucknorris/typed.json")).unwrap();
    assert_eq!(kept, json!(["/nope one\ntwo\n/nope thrxee"]).to_string());
    std::fs::remove_dir_all(&h).unwrap();
}

/// On a busy computer what somebody typed in a second comes all at once. That is no paste.
#[test]
fn what_is_typed_faster_than_it_is_read_is_sent() {
    let h = home("fast");
    let mut c = Chat::start(&h, "xterm-256color");
    c.key("/nope one\r/nope two\r/no");
    c.wait("There is no /nope:", 2);
    c.open_after("There is no /nope:");
    c.key("pe three\r");
    c.wait("There is no /nope:", 3);
    c.key("\x04");
    assert_eq!(c.ends(), 0);
    let kept = |h: &Path| std::fs::read_to_string(h.join(".local/share/chucknorris/typed.json")).unwrap();
    assert_eq!(kept(&h), json!(["/nope one", "/nope two", "/nope three"]).to_string());
    std::fs::remove_dir_all(&h).unwrap();
    // where nobody says what is pasted, it has to be guessed
    let h = home("guess");
    let mut c = Chat::start(&h, "vt220");
    c.key("/nope one\rtwo\rthree");
    c.wait("three", 1);
    c.key("\r");
    c.wait("There is no /nope:", 1);
    c.key("\x04");
    assert_eq!(c.ends(), 0);
    assert_eq!(kept(&h), json!(["/nope one\ntwo\nthree"]).to_string());
    std::fs::remove_dir_all(&h).unwrap();
}

#[test]
fn ctrl_c_stops_the_job_and_not_the_chat() {
    let h = home("stop");
    let mut c = Chat::start(&h, "xterm-256color");
    c.key("do something\r");
    std::thread::sleep(Duration::from_millis(300));
    c.key("\x03"); // (before it has even begun)
    c.wait("stopped by you", 1);
    c.open_after("stopped by you");
    c.key("do something\r\x03"); // (in the same breath)
    c.wait("stopped by you", 2);
    c.open_after("stopped by you");
    let before = asked(&h);
    c.key("do something long\r");
    c.wait_asked(&h, before);
    c.wait("Thinking", 3); // (what goes on is said, once for each job at least)
    c.key("and then"); // (typed while it works: it is still there after)
    std::thread::sleep(Duration::from_millis(300));
    c.key("\x03");
    c.wait("stopped by you", 3);
    c.open_after("stopped by you");
    c.key("\x15/nope\r");
    c.wait("There is no /nope:", 1);
    // a command typed meanwhile is the terminal's: it comes after, and isn't said to the AI
    let before = asked(&h);
    c.key("again\r");
    c.wait_asked(&h, before); // (what is said before the AI is asked goes along with that)
    assert_eq!(c.text().matches("up to $").count(), 1, "the AI, the folder and the limit are the same: said once\n{}", c.text());
    let before = asked(&h);
    c.key("/nope\r"); // (not a command: said)
    c.wait("told Chuck", 1);
    c.wait_asked(&h, before);
    c.key("/help\r");
    c.wait("when this is done", 1);
    c.key("/stop\r");
    c.wait("stopped by you", 4);
    c.wait("what is wrong with a machine", 1);
    // (that it heard at once: it isn't put back on the line)
    assert!(!c.text().rsplit("/quit").next().unwrap_or("").contains("/nope"), "{}", c.text());
    c.key("half a word");
    c.wait("half a word", 1);
    leaves(c);
    std::fs::remove_dir_all(&h).unwrap();
}

/// The first Ctrl-C empties the line, the second asks, the third goes.
fn leaves(mut c: Chat) {
    let n = c.text().matches("Ctrl-C again").count();
    c.key("\x03");
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(c.text().matches("Ctrl-C again").count(), n);
    c.key("\x03");
    c.wait("Ctrl-C again", 1);
    c.key("\x03");
    assert_eq!(c.ends(), 0);
    assert!(c.as_found());
}

/// However long what was asked for takes to begin, Ctrl-C is meant for that.
#[test]
fn ctrl_c_on_something_slow_is_not_the_end_of_the_chat() {
    let h = home("slow");
    let mut c = Chat::start(&h, "xterm-256color");
    c.wait("›", 1);
    c.key("/models\r"); // (its AI doesn't answer that the first time)
    std::thread::sleep(Duration::from_millis(3500));
    c.key("\x03");
    c.wait("it stops as soon as it can", 1);
    assert!(c.child.try_wait().unwrap().is_none(), "the chat is over:\n{}", c.text());
    c.open_after("it stops as soon as it can");
    c.key("/nope\r");
    c.wait("There is no /nope:", 1);
    // (that one was heard: it isn't left over for what comes next)
    c.key("do something\r");
    c.wait("Thinking", 1);
    c.key("\x03");
    c.wait("stopped by you", 1);
    c.open_after("stopped by you");
    c.key("half a word");
    c.wait("half a word", 1);
    leaves(c);
    std::fs::remove_dir_all(&h).unwrap();
}

/// A command that comes to nothing (a name with a mistake in it, a server that is off) says so, and the chat goes on.
#[test]
fn a_command_that_fails_is_not_the_end_of_the_chat() {
    let h = home("wrong");
    let mut c = Chat::start(&h, "xterm-256color");
    c.wait("›", 1);
    for (typed, says) in [("/check nobody", "no device called nobody"), ("/devices remove nobody", "no saved device called nobody"), ("/devices what", "chuck devices [remove NAME"), ("/check a b c", "chuck check [NAME"),
                          ("/skills remove nobody", "nobody"), ("/cost what", "chuck"), ("/personality what", "chuck: "), ("/model nobody", "nothing answers at"), ("/nope", "There is no /nope:")] {
        let before = c.text().len();
        c.key(&format!("{typed}\r"));
        let t = Instant::now();
        // (what it said, and then the line to type in again)
        while !c.text()[before..].splitn(2, &format!("{typed}\r\n")).nth(1).is_some_and(|s| s.contains(says) && s.rsplit(says).next().unwrap().contains('›')) {
            assert!(c.child.try_wait().unwrap().is_none(), "{typed} ended the chat:\n{}", c.text());
            assert!(t.elapsed() < Duration::from_secs(20), "{typed}: waited for {says:?}:\n{}", c.text());
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    c.key("half a word");
    c.wait("half a word", 1);
    leaves(c);
    std::fs::remove_dir_all(&h).unwrap();
}

#[test]
fn what_it_never_got_to_read_is_heard_when_it_goes_on() {
    let h = home_where("back", |n, _| if n == 1 { "```bash\ntouch began; sleep 30\n```" } else { "The blue ones have water." }.into());
    let mut c = Chat::start(&h, "xterm-256color");
    c.key("water the garden\r");
    let t = Instant::now();
    while !h.join("proj/began").exists() {
        assert!(t.elapsed() < Duration::from_secs(20), "{}", c.text());
        std::thread::sleep(Duration::from_millis(50));
    }
    c.key("the blue ones first\r"); // (a command is running: the AI hears nothing until it's over)
    c.wait("told Chuck", 1);
    c.key("\x03");
    c.wait("stopped by you", 1);
    c.open_after("stopped by you");
    c.key("keep going\r");
    c.wait("The blue ones have water.", 1);
    assert!(std::fs::read_to_string(h.join("sent")).unwrap().contains("the blue ones first"), "it was told that");
    c.key("stop\r"); // (it goes on until that is proven, or somebody says so)
    c.wait("stopped by you", 3); // (once it is why it went on)
    c.open_after("stopped by you");
    c.key("\x04");
    assert_eq!(c.ends(), 0);
    std::fs::remove_dir_all(&h).unwrap();
}

#[test]
fn a_terminal_that_can_do_nothing_still_works() {
    let h = home("dumb");
    let mut c = Chat::start(&h, "dumb");
    c.key("/nope\n");
    c.wait("There is no /nope:", 1);
    assert!(c.as_found() && !c.text().contains("\x1b[J"), "{:?}", c.text());
    c.key("\x04");
    assert_eq!(c.ends(), 0);
    std::fs::remove_dir_all(&h).unwrap();
}

/// A home with an AI that asks for a colour, runs something, and is done.
fn home_that_asks(name: &str) -> PathBuf {
    home_where(name, |n, t| if t.contains("and now the gate") { "The gate is done too." } else {
        ["```ask\nWhich colour shall it be?\n- Blue :: like the sky\n- Red\n```", "```bash\nsleep 3; echo wet\n```", "It is painted."][n.min(3) - 1]
    }.into())
}

/// A home with an AI that answers its `n`th request, which was so, with this; all it is sent is kept in `sent`.
fn home_where(name: &str, says: impl Fn(usize, &str) -> String + Send + 'static) -> PathBuf {
    let h = home(name);
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1", l.local_addr().unwrap());
    let s = json!({"provider": "custom", "providers": {"custom": {"base": base, "key": "k", "model": "m"}}, "tts": false, "access": "full"});
    std::fs::write(h.join(".config/chucknorris/settings.json"), s.to_string()).unwrap();
    let (sent, mut n) = (h.join("sent"), 0);
    std::thread::spawn(move || for mut c in l.incoming().flatten() {
        let (mut b, mut buf) = (Vec::new(), [0; 65536]);
        let _ = c.set_read_timeout(Some(Duration::from_secs(5)));
        let t = loop {
            let got = c.read(&mut buf).unwrap_or(0);
            b.extend_from_slice(&buf[..got]);
            let t = String::from_utf8_lossy(&b).into_owned();
            let long = t.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|n| n.trim().parse::<usize>().ok())).unwrap_or(0);
            if got == 0 || t.split_once("\r\n\r\n").is_some_and(|(_, body)| body.len() >= long) {
                break t;
            }
        };
        if t.starts_with("GET") {
            let list = r#"{"data":[{"id":"m"}]}"#;
            let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{list}", list.len());
            continue;
        }
        n += 1;
        let _ = File::options().create(true).append(true).open(&sent).and_then(|mut f| writeln!(f, "{}", t.split_once("\r\n\r\n").map_or("", |t| t.1)));
        let say = says(n, &t);
        let bit = json!({"choices": [{"index": 0, "delta": {"role": "assistant", "content": say}, "finish_reason": null}]});
        let end = json!({"choices": [{"index": 0, "delta": {}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 9, "completion_tokens": 9}});
        let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\ndata: {bit}\n\ndata: {end}\n\ndata: [DONE]\n\n");
    });
    h
}

/// What was answered and said while a job worked is known in the jobs after it, as in the window.
#[test]
fn what_you_said_meanwhile_is_known_later() {
    let h = home_that_asks("meanwhile");
    let mut c = Chat::start(&h, "xterm-256color");
    c.key("paint the fence\r");
    c.wait("Which colour shall it be?", 1);
    c.wait("Red", 1);
    std::thread::sleep(Duration::from_millis(300));
    c.key("1\r");
    c.wait("sleep 3", 1);
    c.key("be quick about it\r");
    c.wait("told Chuck", 1);
    c.wait("It is painted.", 1);
    c.wait(" tokens · ", 1); // (it is over)
    c.open_after(" tokens · ");
    c.key("and now the gate\r");
    c.wait("The gate is done too.", 1);
    c.wait(" tokens · ", 2);
    c.open_after(" tokens · ");
    let sent = std::fs::read_to_string(h.join("sent")).unwrap();
    let last = sent.lines().find(|l| l.contains("and now the gate")).unwrap();
    for said in ["paint the fence", "(you asked: Which colour shall it be?) Blue", "(while you worked I said:) be quick about it", "It is painted."] {
        assert_eq!(last.matches(said).count(), 1, "{said}: {last}");
    }
    c.key("\x04");
    assert_eq!(c.ends(), 0);
    std::fs::remove_dir_all(&h).unwrap();
}

/// Ctrl-D while it works: it leaves after the job. Pressed again, it stays.
#[test]
fn ctrl_d_in_the_middle_of_a_job_leaves_after_it() {
    let h = home_where("leaves", |n, _| if n % 2 == 1 { "```bash\nsleep 1.5; echo wet\n```" } else { "It is painted." }.into());
    let mut c = Chat::start(&h, "xterm-256color");
    c.key("paint the fence\r");
    c.wait("sleep 1.5", 1);
    c.key("\x04");
    c.wait("Chuck leaves when this is done", 1);
    c.key("\x04");
    c.wait("Chuck stays", 1);
    c.wait(" tokens · ", 1);
    c.open_after(" tokens · ");
    c.key("once more\r");
    c.wait("sleep 1.5", 2);
    c.key("\x04");
    assert_eq!(c.ends(), 0);
    assert_eq!(c.text().matches("It is painted.").count(), 2, "the job is finished first\n{}", c.text());
    assert!(c.as_found());
    std::fs::remove_dir_all(&h).unwrap();
}

/// `chuck open` with files, where there is no window: they stand in the line, and what is in them goes along.
#[test]
fn opened_with_files_it_is_about_them() {
    let h = home_where("opened", |_, t| if t.contains("the tide is at nine") { "At nine." } else { "I see no file." }.into());
    std::fs::write(h.join("proj/Makefile"), "all:\n").unwrap();
    std::fs::create_dir_all(h.join("proj/log")).unwrap();
    std::fs::write(h.join("proj/log/two words.txt"), "the tide is at nine\n").unwrap();
    let mut c = Chat::start_as(&h, "xterm-256color", &["open", "log/two words.txt"]);
    c.wait("to leave", 1);
    c.wait("two words.txt", 1);
    std::thread::sleep(Duration::from_millis(300));
    c.key("when is it?\r");
    c.wait("At nine.", 1);
    let sent = std::fs::read_to_string(h.join("sent")).unwrap();
    assert!(sent.contains(r#"@\"log/two words.txt\" when is it?"#), "it works in the project they are in, with their names in the message: {sent}");
    c.wait(" tokens · ", 1);
    c.open_after(" tokens · ");
    c.key("\x04");
    assert_eq!(c.ends(), 0);
    // what isn't there is said, and nothing opens
    let mut c = Chat::start_as(&h, "xterm-256color", &["open", "nowhere.txt"]);
    c.wait("there is no nowhere.txt", 1);
    assert_ne!(c.ends(), 0);
    std::fs::remove_dir_all(&h).unwrap();
}

/// "Plan it first": the file is there after the yes and not before it, in a chat and as a single job, however the yes comes about.
#[test]
fn a_plan_waits_for_its_yes() {
    let says = |_: usize, t: &str| {
        let sent: serde_json::Value = serde_json::from_str(t.split_once("\r\n\r\n").unwrap().1).unwrap();
        let last = sent["messages"].as_array().unwrap().last().unwrap()["content"].to_string();
        let blue = t.contains("in blue, please");
        if last.contains("The plan:") || last.contains("Only the plan for now") {
            // (while it plans, too)
            return format!("```write fence.txt\n{}\n```\n```bash\ncat fence.txt\n```", if blue { "blue" } else { "red" });
        }
        if last.contains("look only") {
            return format!("The fence is bare.\n\n1. `fence.txt`: {}\n2. look at it", if blue { "blue" } else { "red" });
        }
        "```done\nIt is painted.\n```".into()
    };
    let h = home_where("plan", says);
    let made = |h: &Path| std::fs::read_to_string(h.join("proj/fence.txt")).ok();
    let mut c = Chat::start(&h, "xterm-256color");
    c.key("/plan paint the fence\r");
    c.wait("carries the plan out", 1);
    c.open_after("carries the plan out");
    assert_eq!(made(&h), None);
    c.key("in blue, please\r");
    c.wait("carries the plan out", 2);
    c.open_after("carries the plan out");
    assert_eq!(made(&h), None);
    // (a command in between is nothing against it)
    c.key("/diff\r");
    c.wait("nothing to show", 1);
    c.key("ok, do it\r");
    c.wait("It is painted.", 1);
    assert_eq!(made(&h).as_deref(), Some("blue\n"));
    c.key("\x04");
    assert_eq!(c.ends(), 0);
    let sent = std::fs::read_to_string(h.join("sent")).unwrap();
    let go = sent.lines().find(|l| l.contains("This was planned first")).unwrap();
    assert!(go.contains("paint the fence\\n\\nin blue, please\\n\\n[This was planned first") && !go.contains("Only the plan for now"), "{go}");
    std::fs::remove_dir_all(&h).unwrap();

    // one job: it stays for the yes, and leaves it at the plan when there is none
    for (name, says_so, yes) in [("plan-yes", "yes\r", true), ("plan-no", "no\r", false), ("plan-gone", "\x04", false)] {
        let h = home_where(name, says);
        let mut c = Chat::start_as(&h, "xterm-256color", &["run", "--plan", "paint the fence"]);
        c.wait("Do it? Say yes", 1);
        c.open_after("Do it? Say yes");
        assert_eq!(made(&h), None);
        c.key(says_so);
        assert_eq!(c.ends(), 0);
        assert_eq!(made(&h).as_deref(), yes.then_some("red\n"));
        std::fs::remove_dir_all(&h).unwrap();
    }
}
