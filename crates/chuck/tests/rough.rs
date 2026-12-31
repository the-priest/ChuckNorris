//! Chuck in a terminal in a rough place: nobody reads what it says, the disk is full, there is no home, its folder is
//! gone, its settings are rubbish, it may open next to nothing. Whatever it can still do it does, right; what it can't
//! it says in plain words. It never panics, never hangs, and leaves nothing running.

use serde_json::json;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Everything that only looks.
const LOOKS: &[&str] = &["version", "help", "help run", "devices", "models", "access", "kept", "mcp", "rewind", "diff", "daemons", "inbox", "ledger", "doctor", "voice", "voice ready", "watch status", "nonsense", "run", "key", ""];

/// An AI that has a file made, looks at it, and is done.
fn ai() -> String {
    let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}/v1", l.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut c in l.incoming().flatten() {
            std::thread::spawn(move || {
                let (mut b, mut buf) = (Vec::new(), [0; 65536]);
                let _ = c.set_read_timeout(Some(Duration::from_secs(5)));
                loop {
                    let n = c.read(&mut buf).unwrap_or(0);
                    b.extend_from_slice(&buf[..n]);
                    let t = String::from_utf8_lossy(&b);
                    let Some((head, body)) = t.split_once("\r\n\r\n") else { if n == 0 { return } else { continue } };
                    let long = head.lines().find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").and_then(|n| n.trim().parse::<usize>().ok())).unwrap_or(0);
                    if n == 0 || body.len() >= long {
                        break;
                    }
                }
                let t = String::from_utf8_lossy(&b).into_owned();
                let answer = if t.starts_with("GET") {
                    let list = r#"{"data":[{"id":"m"}]}"#;
                    format!("HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{list}", list.len())
                } else {
                    let say = if t.contains("bring the service up") { if t.contains("belongs to the user") { "```done\nThe service is up.\n```" } else { "```bash\nsh start.sh\n```" } } else if t.contains("what was the word") { if t.contains("zebra-17") { "It was zebra-17." } else { "I don't know of any." } } else if !t.contains("echo made >") { "````bash\necho made > made.txt; seq 1 3000\n````" } else if !t.contains("cat made.txt") { "````bash\ncat made.txt\n````" } else { "```done\nThe file is made.\n```" };
                    let bit = json!({"choices": [{"index": 0, "delta": {"role": "assistant", "content": say}, "finish_reason": null}]});
                    let end = json!({"choices": [{"index": 0, "delta": {}, "finish_reason": "stop"}], "usage": {"prompt_tokens": 9, "completion_tokens": 9}});
                    format!("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\ndata: {bit}\n\ndata: {end}\n\ndata: [DONE]\n\n")
                };
                let _ = c.write_all(answer.as_bytes());
            });
        }
    });
    base
}

struct Place {
    top: PathBuf,
    base: String,
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = Command::new("chmod").args(["-R", "u+rwX"]).arg(&self.top).status();
        let _ = std::fs::remove_dir_all(&self.top);
    }
}

struct Went {
    code: i32,
    out: String,
    err: String,
}

impl Place {
    fn new(name: &str, base: &str) -> Place {
        let top = std::env::temp_dir().join(format!("chuck-rough-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&top);
        let p = Place { top, base: base.into() };
        std::fs::create_dir_all(p.home().join("proj")).unwrap();
        std::fs::create_dir_all(p.config()).unwrap();
        std::fs::write(p.config().join("settings.json"), p.settings()).unwrap();
        p
    }

    fn settings(&self) -> String {
        json!({"provider": "custom", "providers": {"custom": {"base": self.base, "key": "k", "model": "m"}}, "tts": false, "check_updates": false}).to_string()
    }

    fn home(&self) -> PathBuf {
        self.top.join("home")
    }

    fn config(&self) -> PathBuf {
        self.home().join(".config/chucknorris")
    }

    fn made(&self) -> bool {
        std::fs::read_to_string(self.home().join("proj/made.txt")).is_ok_and(|t| t == "made\n")
    }

    fn chuck(&self, args: &[&str]) -> Command {
        let mut c = Command::new(env!("CARGO_BIN_EXE_chuck"));
        // (whatever it starts has this in its environment: so it is found, should it be left running)
        c.args(args).env_clear().env("HOME", self.home()).env("PATH", "/usr/local/bin:/usr/bin:/bin").env("TERM", "xterm-256color").env("CHUCK_ROUGH", &self.top)
            // (no internet here: `doctor` would ask it dozens of times, and wait for it)
            .env("HTTPS_PROXY", "http://127.0.0.1:9").env("NO_PROXY", "127.0.0.1")
            .current_dir(self.home().join("proj")).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        c
    }

    fn words(line: &str) -> Vec<&str> {
        line.split_whitespace().collect()
    }

    /// It ends, soon, by itself, without a panic, and nothing of it is left.
    fn goes(&self, what: &str, mut c: Command) -> Went {
        let t = Instant::now();
        let mut child = c.spawn().unwrap_or_else(|e| panic!("{what}: {e}"));
        let read = |r: Option<Box<dyn Read + Send>>| std::thread::spawn(move || {
            let mut b = Vec::new();
            if let Some(mut r) = r {
                let _ = r.read_to_end(&mut b);
            }
            String::from_utf8_lossy(&b).into_owned()
        });
        let out = read(child.stdout.take().map(|r| Box::new(r) as _));
        let err = read(child.stderr.take().map(|r| Box::new(r) as _));
        let status = loop {
            if let Some(s) = child.try_wait().unwrap() {
                break s;
            }
            // (`doctor` asks a Mac's own programs, and those of a busy one take their time)
            if t.elapsed() > Duration::from_secs(if cfg!(target_os = "macos") { 100 } else { 40 }) {
                let _ = child.kill();
                panic!("{what}: it hangs\n{}\n{}", out.join().unwrap(), err.join().unwrap());
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        let (out, err) = (out.join().unwrap(), err.join().unwrap());
        let log = std::fs::read_to_string(self.home().join(".local/state/chucknorris/chuck.log")).unwrap_or_default();
        assert!(!err.contains("panicked") && !out.contains("panicked") && !log.contains("panic in"), "{what}: a panic\n{err}\n{log}");
        use std::os::unix::process::ExitStatusExt;
        assert!(status.signal().is_none(), "{what}: ended by signal {:?}\n{out}\n{err}", status.signal());
        // (one that lets go of its children may need a moment to end them)
        let left = || -> Vec<String> {
            let mark = [b"CHUCK_ROUGH=", self.top.as_os_str().as_bytes(), b"\0"].concat();
            chuck_tools::programs().iter().filter(|p| p.env.windows(mark.len()).any(|w| w == mark)).map(|p| p.said()).filter(|c| !c.is_empty()).collect()
        };
        let end = Instant::now() + Duration::from_secs(5);
        while !left().is_empty() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(left().is_empty(), "{what}: still running: {:?}", left());
        Went { code: status.code().unwrap_or(-1), out, err }
    }

    /// The whole job, done right.
    fn does_the_job(&self, what: &str, c: Command) {
        let _ = std::fs::remove_file(self.home().join("proj/made.txt"));
        let w = self.goes(what, c);
        assert!(w.code == 0 && self.made(), "{what}: {}\n{}\n{}", w.code, w.out, w.err);
    }
}

/// A pipe nobody reads.
fn deaf() -> Stdio {
    let mut f = [0; 2];
    // SAFETY: pipe2 fills two descriptors that are ours from here on
    unsafe {
        #[cfg(target_os = "linux")]
        assert_eq!(libc::pipe2(f.as_mut_ptr(), libc::O_CLOEXEC), 0);
        #[cfg(not(target_os = "linux"))]
        {
            assert_eq!(libc::pipe(f.as_mut_ptr()), 0);
            f.iter().for_each(|f| { libc::fcntl(*f, libc::F_SETFD, libc::FD_CLOEXEC); });
        }
        drop(OwnedFd::from_raw_fd(f[0]));
        Stdio::from(OwnedFd::from_raw_fd(f[1]))
    }
}

fn full() -> Stdio {
    // (a Mac has no such thing: there one that takes nothing at all)
    if cfg!(target_os = "macos") {
        return std::fs::File::open("/dev/null").unwrap().into();
    }
    std::fs::File::options().write(true).open("/dev/full").unwrap().into()
}

/// Before it starts, in it.
fn first(c: &mut Command, f: impl Fn() + Send + Sync + 'static) {
    // SAFETY: only calls that may be made between fork and exec
    unsafe {
        c.pre_exec(move || {
            f();
            Ok(())
        });
    }
}

fn may_open(n: u64) -> impl Fn() + Send + Sync + 'static {
    move || unsafe {
        let r = libc::rlimit { rlim_cur: n, rlim_max: n };
        libc::setrlimit(libc::RLIMIT_NOFILE, &r);
    }
}

#[test]
fn nobody_reads_it() {
    let p = Place::new("deaf", &ai());
    for a in LOOKS {
        let args = Place::words(a);
        for how in ["out", "both", "full", "full both", "closed", "slow"] {
            let what = format!("{a:?}, {how}");
            let mut c = p.chuck(&args);
            match how {
                "out" => { c.stdout(deaf()); }
                "both" => { c.stdout(deaf()).stderr(deaf()); }
                "full" => { c.stdout(full()); }
                "full both" => { c.stdout(full()).stderr(full()); }
                "closed" => first(&mut c, || unsafe { (0..3).for_each(|n| { libc::close(n); }) }),
                // (one that was made not to wait by a program that had it before, and is read a little late)
                _ => {
                    let (mut r, w) = std::io::pipe().unwrap();
                    unsafe { libc::fcntl(w.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK | libc::O_WRONLY) };
                    #[cfg(target_os = "linux")]
                    unsafe { libc::fcntl(w.as_raw_fd(), libc::F_SETPIPE_SZ, 4096) };
                    c.stdout(w);
                    let reader = std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_millis(300));
                        let mut s = Vec::new();
                        let _ = r.read_to_end(&mut s);
                        String::from_utf8_lossy(&s).into_owned()
                    });
                    let w = p.goes(&what, c);
                    let plain = p.goes(&what, p.chuck(&args));
                    let got = reader.join().unwrap();
                    assert_eq!((w.code, got.len()), (plain.code, plain.out.len()), "{what}: {got}");
                    continue;
                }
            }
            let w = p.goes(&what, c);
            // what couldn't be said isn't a success, and a full disk is named where there is somewhere to say it
            let plain = p.goes(&what, p.chuck(&args));
            if how == "full" && !plain.out.is_empty() {
                assert!(w.code != 0 && w.err.contains(if cfg!(target_os = "macos") { "not all of it could be written" } else { "the disk is full" }), "{what}: {} {}", w.code, w.err);
            }
        }
    }
    // a job goes to its end, heard or not: the file is there
    for how in ["out", "full", "closed", "slow"] {
        let mut c = p.chuck(&["run", "make the file"]);
        match how {
            "out" => { c.stdout(deaf()); }
            "full" => { c.stdout(full()); }
            "closed" => first(&mut c, || unsafe { (0..3).for_each(|n| { libc::close(n); }) }),
            _ => first(&mut c, || unsafe { libc::fcntl(1, libc::F_SETFL, libc::O_NONBLOCK | libc::O_WRONLY); }),
        }
        let _ = std::fs::remove_file(p.home().join("proj/made.txt"));
        p.goes(&format!("a job, {how}"), c);
        assert!(p.made(), "a job, {how}");
    }
}

/// `chuck diff` shows what the last job did, also after one that did nothing, in a shape `git apply` takes.
#[test]
fn what_a_job_changed() {
    let p = Place::new("diff", &ai());
    let proj = p.home().join("proj");
    std::fs::write(proj.join("kept.txt"), "as it was\n").unwrap();
    let before = p.goes("before any job", p.chuck(&["diff"]));
    assert!(before.code == 0 && before.out.contains("No job has changed anything in"), "{} {}", before.out, before.err);
    let w = p.goes("the job", p.chuck(&["run", "make the file"]));
    assert!(w.code == 0 && p.made() && (w.out.clone() + &w.err).contains("chuck diff -C"), "{}\n{}", w.out, w.err);
    let d = p.goes("diff", p.chuck(&["diff"]));
    assert!(d.code == 0 && d.err.is_empty() && d.out.contains("+++ b/made.txt") && d.out.contains("\n+made\n") && !d.out.contains("kept.txt") && !d.out.contains('\u{1b}'), "{}\n{}", d.out, d.err);
    // (this one finds the file made, and changes nothing)
    let again = p.goes("a job that changes nothing", p.chuck(&["run", "echo made > made.txt, and cat made.txt: is it there?"]));
    assert_eq!(again.code, 0, "{}\n{}", again.out, again.err);
    assert_eq!(p.goes("diff after it", p.chuck(&["diff"])).out, d.out);
    // back again with git's own hands
    let mut git = Command::new("git").args(["apply", "-R"]).current_dir(&proj).env_clear().env("PATH", "/usr/local/bin:/usr/bin:/bin").stdin(Stdio::piped()).spawn().unwrap();
    git.stdin.take().unwrap().write_all(d.out.as_bytes()).unwrap();
    assert!(git.wait().unwrap().success() && !proj.join("made.txt").exists() && proj.join("kept.txt").exists());
    let none = p.goes("a point that isn't there", p.chuck(&["diff", "39"]));
    assert!(none.code == 1 && none.err.contains("no such point"), "{} {}", none.code, none.err);
}

/// `chuck continue` belongs to the conversation before it, though that was another program and had come to its end.
/// What their own script starts is theirs: it goes on when the job is over and Chuck has ended.
#[test]
fn a_service_goes_on_when_chuck_is_closed() {
    let p = Place::new("service", &ai());
    let work = p.top.join("shop");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::write(work.join("start.sh"), "nohup sleep 471.25 > /dev/null 2>&1 &\necho $! > pid\n").unwrap();
    let mut c = p.chuck(&["run", "bring the service up"]);
    c.current_dir(&work);
    let out = c.output().unwrap();
    let pid = std::fs::read_to_string(work.join("pid")).unwrap_or_else(|_| panic!("never started: {}", String::from_utf8_lossy(&out.stdout))).trim().to_string();
    std::thread::sleep(Duration::from_millis(500));
    let there = chuck_tools::programs().iter().any(|p| p.pid.to_string() == pid && p.said().starts_with("sleep"));
    let _ = Command::new("kill").arg(&pid).status();
    assert!(there, "it was ended with Chuck: {}", String::from_utf8_lossy(&out.stdout));
}

#[test]
fn a_conversation_goes_on_from_the_command_line() {
    let p = Place::new("goes-on", &ai());
    let none = p.goes("nothing yet", p.chuck(&["continue", "what was the word"]));
    assert!(none.code != 0 && none.err.contains("nothing to carry on"), "{} {}", none.out, none.err);
    let a = p.goes("the first", p.chuck(&["run", "--full", "make made.txt; and the word is zebra-17"]));
    assert!(a.code == 0 && p.made(), "{} {}", a.out, a.err);
    let b = p.goes("the second", p.chuck(&["continue", "--full", "what was the word"]));
    assert!(b.code == 0 && b.out.contains("It was zebra-17."), "{} {}", b.out, b.err);
    // (a new one in the same folder knows what was said there lately, and one somewhere else doesn't)
    let c = p.goes("a new one", p.chuck(&["run", "--full", "what was the word"]));
    assert!(c.out.contains("It was zebra-17."), "a new day knows what was said yesterday: {} {}", c.out, c.err);
    let away = p.home().join("elsewhere");
    std::fs::create_dir_all(&away).unwrap();
    let c = p.goes("one somewhere else", p.chuck(&["run", "--full", "-C", away.to_str().unwrap(), "what was the word"]));
    assert!(c.out.contains("I don't know of any."), "what was said in one folder stays there: {} {}", c.out, c.err);
    let d = p.goes("without a word", p.chuck(&["continue"]));
    assert!(d.code != 0 && d.err.contains("Say what comes next"), "{} {}", d.out, d.err);
}

#[test]
fn no_home_to_speak_of() {
    let p = Place::new("home", &ai());
    std::fs::write(p.top.join("a file"), "x").unwrap();
    std::fs::create_dir(p.top.join("shut")).unwrap();
    std::fs::set_permissions(p.top.join("shut"), PermissionsExt::from_mode(0o000)).unwrap();
    let homes: Vec<Option<PathBuf>> = vec![None, Some("".into()), Some("/nonexistent/anywhere".into()), Some("relative".into()), Some(p.top.join("a file")), Some(p.top.join("shut")), Some("/proc".into()),
        Some(PathBuf::from(std::ffi::OsStr::from_bytes(b"/tmp/no \xff such"))), Some("/dev/null".into())];
    for h in homes {
        for a in LOOKS {
            let mut c = p.chuck(&Place::words(a));
            match &h {
                Some(h) => { c.env("HOME", h); }
                None => { c.env_remove("HOME"); }
            }
            let w = p.goes(&format!("{a:?}, home {h:?}"), c);
            assert!(!matches!(*a, "version" | "help") || w.code == 0 && w.out.to_lowercase().contains("chuck"), "{a:?}, home {h:?}: {} {} {}", w.code, w.out, w.err);
            assert!(w.code == 0 || !w.err.trim().is_empty() || !w.out.trim().is_empty(), "{a:?}, home {h:?}: it failed without a word");
        }
    }
    // (nothing was made in the folder it stood in)
    assert_eq!(std::fs::read_dir(p.home().join("proj")).unwrap().count(), 0);
}

#[test]
fn hardly_anything_around_it() {
    let p = Place::new("bare", &ai());
    let gone = p.top.join("gone");
    for a in LOOKS {
        let args = Place::words(a);
        // the folder it stands in was deleted
        std::fs::create_dir_all(&gone).unwrap();
        let mut c = p.chuck(&args);
        c.current_dir(&gone);
        let g = std::ffi::CString::new(gone.as_os_str().as_bytes()).unwrap();
        first(&mut c, move || unsafe { libc::rmdir(g.as_ptr()); });
        p.goes(&format!("{a:?}, its folder is gone"), c);
        type Bend = (&'static str, fn(&mut Command));
        let bends: &[Bend] = &[
            ("no PATH", |c| { c.env_remove("PATH"); }),
            ("an empty PATH", |c| { c.env("PATH", ""); }),
            ("a PATH to nowhere", |c| { c.env("PATH", "/nowhere::relative:/dev/null"); }),
            ("no place for temporary files", |c| { c.env("TMPDIR", "/nonexistent/tmp"); }),
            ("no words at all", |c| { let h = c.get_envs().find(|e| e.0 == "HOME").unwrap().1.unwrap().to_owned(); let r = c.get_envs().find(|e| e.0 == "CHUCK_ROUGH").unwrap().1.unwrap().to_owned(); c.env_clear().env("HOME", h).env("CHUCK_ROUGH", r); }),
            ("an odd terminal", |c| { c.env("TERM", "\u{1b}[31m").env("COLUMNS", "0").env("LINES", "-1").env("LANG", "xx_YY.nothing").env("LC_ALL", "tlh"); }),
            ("a very narrow one", |c| { c.env("COLUMNS", "1"); }),
            ("a very wide one", |c| { c.env("COLUMNS", "99999999999999999999"); }),
            ("words that are no text", |c| { c.env("LANG", std::ffi::OsStr::from_bytes(b"\xff\xfe")).env("USER", std::ffi::OsStr::from_bytes(b"\xc3\x28")).env("SHELL", std::ffi::OsStr::from_bytes(b"/bin/\xff")).env("XDG_CONFIG_HOME", "relative").env("XDG_DATA_HOME", "").env("XDG_STATE_HOME", "../.."); }),
            ("40 open files at most", |c| first(c, may_open(40))),
            ("14 open files at most", |c| first(c, may_open(14))),
            ("nothing may grow", |c| first(c, || unsafe { let r = libc::rlimit { rlim_cur: 0, rlim_max: 0 }; libc::setrlimit(libc::RLIMIT_FSIZE, &r); libc::signal(libc::SIGXFSZ, libc::SIG_IGN); })),
            ("a strict umask", |c| first(c, || unsafe { libc::umask(0o777); })),
            ("signals held back", |c| first(c, || unsafe { let mut s: libc::sigset_t = std::mem::zeroed(); libc::sigfillset(&mut s); libc::sigprocmask(libc::SIG_SETMASK, &s, std::ptr::null_mut()); })),
        ];
        for (how, bend) in bends {
            let mut c = p.chuck(&args);
            bend(&mut c);
            let w = p.goes(&format!("{a:?}, {how}"), c);
            assert!(!matches!(*a, "version" | "help") || w.code == 0 && w.out.to_lowercase().contains("chuck"), "{a:?}, {how}: {} {} {}", w.code, w.out, w.err);
        }
    }
    // the job itself is done all the same
    for (how, bend) in [("no place for temporary files", (|c| { c.env("TMPDIR", "/nonexistent/tmp"); }) as fn(&mut Command)), ("no PATH", |c| { c.env_remove("PATH"); }), ("an odd terminal", |c| { c.env("TERM", "nope").env("COLUMNS", "1"); }),
                        ("64 open files at most", |c| first(c, may_open(64))), ("signals held back", |c| first(c, || unsafe { let mut s: libc::sigset_t = std::mem::zeroed(); libc::sigfillset(&mut s); libc::sigprocmask(libc::SIG_SETMASK, &s, std::ptr::null_mut()); }))] {
        let mut c = p.chuck(&["run", "make the file"]);
        bend(&mut c);
        p.does_the_job(how, c);
    }
}

#[test]
fn rubbish_for_settings() {
    let p = Place::new("rubbish", &ai());
    let good = p.settings();
    let deep = "[".repeat(200_000);
    let files: Vec<(&str, Vec<u8>)> = vec![("empty", vec![]), ("one byte", b"{".to_vec()), ("no text", (0..=255).cycle().take(9000).collect()), ("nulls", vec![0; 5000]), ("a list", b"[1,2,3]".to_vec()), ("null", b"null".to_vec()),
        ("deep", deep.into_bytes()), ("half", good.as_bytes()[..good.len() / 2].to_vec()), ("cut in a letter", "{\"provider\": \"ž".as_bytes()[..15].to_vec()),
        ("all of the wrong kind", br#"{"provider": 7, "providers": [], "tts": "x", "check_updates": {}, "access": 3, "theme": [], "model": null, "speed": "fast", "daily": -1, "folder": 5, "voice": {"a": []}}"#.to_vec()),
        ("numbers too big", br#"{"provider": "custom", "speed": 1e999, "daily": 99999999999999999999999999, "tts_speed": -5}"#.to_vec()),
        ("providers of the wrong kind", br#"{"provider": "custom", "providers": {"custom": {"base": 5, "key": [], "model": {}}}}"#.to_vec())];
    let names = ["settings.json", "daemons.json", "inbox.json", "devices.json", "mcp.json", "mcp-logins.json", "rust-update.json", "spend.json"];
    for (kind, bytes) in &files {
        for n in names {
            std::fs::write(p.config().join(n), bytes).unwrap();
        }
        for a in LOOKS {
            let w = p.goes(&format!("{a:?}, settings: {kind}"), p.chuck(&Place::words(a)));
            assert!(!matches!(*a, "version" | "help") || w.code == 0, "{a:?}, {kind}");
        }
        // what was in the settings may be worth a lot to someone: there or beside it, it still is
        let theirs = |e: &std::fs::DirEntry| e.file_name().as_bytes().starts_with(b"settings.json") && std::fs::read(e.path()).is_ok_and(|b| b == *bytes);
        let now = std::fs::read(p.config().join("settings.json")).unwrap();
        match serde_json::from_slice::<serde_json::Map<String, serde_json::Value>>(bytes) {
            Ok(m) => {
                let now: serde_json::Map<String, serde_json::Value> = serde_json::from_slice(&now).unwrap();
                assert!(m.iter().all(|(k, v)| now.get(k) == Some(v)), "settings: {kind}: {now:?}");
            }
            Err(_) => assert!(bytes.iter().all(|b| *b == 0) || std::fs::read_dir(p.config()).unwrap().flatten().any(|e| theirs(&e)), "settings: {kind}: gone"),
        }
    }
    // with good settings among the rubbish, the job is done
    std::fs::write(p.config().join("settings.json"), &good).unwrap();
    p.does_the_job("rubbish beside good settings", p.chuck(&["run", "make the file"]));
    // folders, pipes and links to nowhere where files should be
    for n in names {
        let f = p.config().join(n);
        for how in ["a folder", "a link to itself", "a pipe"] {
            let _ = std::fs::remove_file(&f);
            match how {
                "a folder" => std::fs::create_dir(&f).unwrap(),
                // (it is out of the way after the first)
                "a pipe" => assert!(Command::new("mkfifo").arg(&f).status().unwrap().success()),
                _ => std::os::unix::fs::symlink(&f, &f).unwrap(),
            }
            for a in LOOKS.iter().filter(|a| !matches!(**a, "help" | "help run" | "nonsense" | "voice ready")) {
                p.goes(&format!("{a:?}, {n} is {how}"), p.chuck(&Place::words(a)));
            }
            let _ = std::fs::remove_dir(&f);
        }
        let _ = std::fs::remove_file(&f);
    }
}

#[test]
fn words_nobody_would_type() {
    let p = Place::new("words", &ai());
    let long = "x".repeat(100_000);
    let odd: Vec<Vec<&[u8]>> = vec![vec![b"\xff\xfe"], vec![b"run", b"\xff\xfe"], vec![b"--"], vec![b"-"], vec![b"--help", b"--help"], vec![b"help", b"\xf0\x9f"], vec![b"kept", b"-1"], vec![b"kept", b"99999999999999999999999"], vec![b"kept", b"drop"], vec![b"kept", b"drop", b"0"],
        vec![b"rewind", b"\n"], vec![b"rewind", b"99999999999999999999"], vec![b"ledger", b"-5"], vec![b"ledger", b"18446744073709551615"], vec![b"ledger", b"0"], vec![b"inbox", b"''"], vec![b"daemons", b"off"], vec![b"daemons", b"off", b"0"], vec![b"daemons", b"rm", b"999999999999999999999"],
        vec![b"remind"], vec![b"remind", b""], vec![b"remind", b"in 99999999999999999999 hours x"], vec![b"job", b"every 0 seconds x"], vec![b"access", b"nope"], vec![b"access", b"-C"], vec![b"access", b"-C", b"/nonexistent"], vec![b"devices", b"remove"], vec![b"connect"], vec![b"connect", b"-x"], vec![b"connect", b"@"], vec![b"on"], vec![b"on", b"nobody", b"x"],
        vec![b"fix"], vec![b"fix", b"-9"], vec![b"run", b"--dir"], vec![b"run", b"-C", b"/nonexistent", b"x"], vec![b"run", b"--nonsense", b"x"], vec![b"run", b""], vec![b"run", b"   "], vec![b"ask"], vec![b"voice", b"say"], vec![b"voice", b"nope"], vec![b"models", b"\x1b[2J"], vec![b"watch", b"nope"], vec![b"version", b"x", b"y"],
        vec![b"settle"], vec![b"settle", b"/nonexistent", b"/nonexistent", b"/nonexistent"], vec![long.as_bytes()], vec![b"help", long.as_bytes()], vec![b"\0".split_first().unwrap().1], vec!["ž".as_bytes()], vec!["🥋 ".as_bytes()]];
    for args in odd {
        let what = args.iter().map(|a| String::from_utf8_lossy(&a[..a.len().min(40)]).into_owned()).collect::<Vec<_>>();
        let mut c = p.chuck(&[]);
        c.args(args.iter().map(|a| std::ffi::OsStr::from_bytes(a)));
        let w = p.goes(&format!("{what:?}"), c);
        assert!(!w.out.trim().is_empty() || !w.err.trim().is_empty(), "{what:?}: not a word");
        assert!(!w.out.contains('\u{1b}') && !w.err.contains('\u{1b}'), "{what:?}: colours for no terminal: {} {}", w.out, w.err);
    }
    assert!(Path::new(&p.config().join("settings.json")).is_file());
}
