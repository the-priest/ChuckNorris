//! Running commands: one process group per command, so a timeout or a Stop
//! kills the whole tree; output streamed live and capped.

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Output kept per command: head and tail, the middle elided (errors live at
/// the end; what ran lives at the start).
pub const MAX_OUTPUT: usize = 24_000;

#[derive(Clone, Debug, PartialEq)]
pub struct RunResult {
    pub exit: i32,
    pub output: String,
    pub timed_out: bool,
    pub stopped: bool,
    pub ms: u64,
    /// What it wrote in, when that wasn't UTF-8 (`output` is right all the same).
    pub letters: Option<&'static str>,
}

impl RunResult {
    pub fn ok(&self) -> bool {
        self.exit == 0 && !self.timed_out && !self.stopped
    }
}

/// Turns an argv into the argv that actually runs (the sandbox), or None
/// when it must not run (sandboxed folder, no bubblewrap).
pub type Wrap = Arc<dyn Fn(Vec<String>) -> Option<Vec<String>> + Send + Sync>;

pub struct RunOpts<'a> {
    pub cwd: &'a Path,
    pub timeout: Duration,
    pub env: Vec<(String, String)>,
    pub wrap: Option<Wrap>,
    pub stop: Option<Arc<AtomicBool>>,
    pub on_chunk: Option<&'a mut dyn FnMut(&str)>,
    /// What the command reads from its input (None: nothing, at once).
    pub stdin: Option<String>,
    /// What is typed into it while it runs; its input stays open until the sender is gone.
    pub input: Option<mpsc::Receiver<Vec<u8>>>,
    /// In a terminal of its own, for a program that wants one (a prompt, a REPL, an installer's questions).
    pub terminal: bool,
    /// It runs something as root: it gets a terminal beside its input and output (beside.rs).
    pub root: bool,
    /// What `sudo`, `su` or `doas` ask for there: typed when one of them asks, and only then.
    pub password: Option<String>,
    /// What it leaves running is the user's (an app it opened for them):
    /// quitting Chuck doesn't end it.
    pub theirs: bool,
    /// How long it gets to put its things in order when it is stopped, before it is killed.
    pub grace: Duration,
}

impl<'a> RunOpts<'a> {
    pub fn new(cwd: &'a Path) -> RunOpts<'a> {
        RunOpts { cwd, timeout: Duration::from_secs(300), env: Vec::new(), wrap: None, stop: None, on_chunk: None,
                  stdin: None, input: None, terminal: false, root: false, password: None, theirs: false, grace: Duration::from_secs(1) }
    }
}

/// (There the program that makes one stands before it, see `chuck_win::pty`: what goes in and out are plain pipes.)
#[cfg(windows)]
fn terminal(c: &mut Command) -> Option<std::fs::File> {
    for quiet in QUIET {
        c.env_remove(quiet); // its questions are wanted here
    }
    c.env("TERM", "xterm-256color");
    None
}

/// What says to a program that nobody is there to answer.
const QUIET: [&str; 5] = ["CI", "npm_config_yes", "PIP_NO_INPUT", "GIT_TERMINAL_PROMPT", "DEBIAN_FRONTEND"];

/// Gives the command a terminal of its own for input and output. -> our side of it.
#[cfg(unix)]
fn terminal(c: &mut Command) -> Option<std::fs::File> {
    use std::os::fd::{FromRawFd, OwnedFd};
    let (mut ours, mut theirs) = (0, 0);
    let size = libc::winsize { ws_row: crate::vt::ROWS as u16, ws_col: crate::vt::COLS as u16, ws_xpixel: 0, ws_ypixel: 0 };
    let (ours, theirs) = unsafe {
        if libc::openpty(&mut ours, &mut theirs, std::ptr::null_mut(), std::ptr::null(), &size) != 0 {
            return None;
        }
        libc::fcntl(ours, libc::F_SETFD, libc::FD_CLOEXEC);
        libc::fcntl(theirs, libc::F_SETFD, libc::FD_CLOEXEC);
        // what is typed isn't repeated in what it says (a password would be, too)
        let mut t: libc::termios = std::mem::zeroed();
        if libc::tcgetattr(theirs, &mut t) == 0 {
            t.c_lflag &= !(libc::ECHO | libc::ECHONL);
            t.c_oflag &= !libc::ONLCR;
            libc::tcsetattr(theirs, libc::TCSANOW, &t);
        }
        (std::fs::File::from_raw_fd(ours), OwnedFd::from_raw_fd(theirs))
    };
    c.stdin(Stdio::from(theirs.try_clone().ok()?)).stdout(Stdio::from(theirs.try_clone().ok()?)).stderr(Stdio::from(theirs));
    for quiet in QUIET {
        c.env_remove(quiet); // its questions are wanted here
    }
    // (one with arrow keys and a screen to draw on; these are the keys that ```bg key``` presses)
    c.env("TERM", "linux");
    Some(ours)
}

/// Is there a program of that name for a command here? (The shell of Git for Windows brings its own along.)
pub fn has(program: &str) -> bool {
    let own = cfg!(windows).then(|| Path::new(shell()).parent()?.parent().map(|g| g.join("usr").join("bin"))).flatten();
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).chain(own).any(|d| chuck_win::names::programs(&d, program).into_iter().any(|p| p.is_file()))
}

/// Is that bash (and not the plain one)?
pub fn is_bash() -> bool {
    shell() == "bash" || shell().ends_with("bash.exe")
}

#[cfg(windows)]
pub fn shell() -> &'static str {
    chuck_win::shell()
}

/// The shell commands run in: bash, or where there is none (Alpine, Void, a router) the one every system has.
#[cfg(unix)]
pub fn shell() -> &'static str {
    use std::sync::OnceLock;
    static BASH: OnceLock<()> = OnceLock::new();
    // (it may come while Chuck runs)
    if BASH.get().is_none() && std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).any(|d| d.join("bash").is_file()) {
        let _ = BASH.set(());
    }
    if BASH.get().is_some() { "bash" } else { "sh" }
}

#[cfg(unix)]
const UNSAID: &str = r#"eval "unset CHUCK_RUN; $CHUCK_RUN""#;
/// (Git's bash puts its own programs before all others as it starts: what is to be found first is named to it apart.)
#[cfg(windows)]
const UNSAID: &str = r#"[ -z "$CHUCK_FIRST" ] || PATH="$CHUCK_FIRST:$PATH"; eval "unset CHUCK_RUN CHUCK_FIRST; $CHUCK_RUN""#;

/// (Windows shows it to this user's programs only, and nothing ends by a word in it.)
#[cfg(windows)]
pub fn call_myself(_: &str) {}

/// This program's own command line in the list of processes becomes `line`:
/// what was asked of it is nobody else's business, and a command it runs
/// that ends "everything about X" doesn't end it.
#[cfg(unix)]
pub fn call_myself(line: &str) {
    let done = || -> Option<()> {
        let stat = std::fs::read_to_string("/proc/self/stat").ok()?;
        // (fields 48 and 49, counted after the name, which may have spaces)
        let f: Vec<&str> = stat[stat.rfind(')')? + 2..].split(' ').collect();
        let (from, to) = (f.get(45)?.parse::<u64>().ok()?, f.get(46)?.parse::<u64>().ok()?);
        let room = usize::try_from(to.checked_sub(from)?).ok().filter(|n| (1..4 << 20).contains(n))?;
        let mut b = vec![0u8; room];
        let n = line.len().min(room - 1);
        b[..n].copy_from_slice(&line.as_bytes()[..n]);
        use std::os::unix::fs::FileExt;
        std::fs::OpenOptions::new().write(true).open("/proc/self/mem").ok()?.write_all_at(&b, from).ok()
    };
    let _ = done();
}

/// Did only the sandbox not come up, because something it was to cover went away in that very moment? (Then nothing of the
/// command has run.)
fn never_began(cmd: &str, r: &RunResult) -> bool {
    r.exit == 1 && !cmd.contains("bwrap") && r.output.trim().lines().count() == 1
        && r.output.trim().strip_prefix("bwrap: Can't ").is_some_and(|w| w.starts_with("create file at ") || w.starts_with("find source path ") || w.starts_with("mkdir ") || w.starts_with("mount "))
}

pub fn bash(cmd: &str, mut o: RunOpts<'_>) -> RunResult {
    // (what is typed into it can't be given twice)
    if o.wrap.is_none() || o.stdin.is_some() || o.input.is_some() || o.password.is_some() {
        return once(cmd, o);
    }
    let mut told = o.on_chunk.take();
    let first = RunOpts { cwd: o.cwd, timeout: o.timeout, wrap: o.wrap.clone(), stop: o.stop.clone(), on_chunk: told.as_mut().map(|f| &mut **f as &mut dyn FnMut(&str)), env: o.env.clone(),
                          stdin: None, input: None, terminal: o.terminal, root: o.root, password: None, theirs: o.theirs, grace: o.grace };
    let r = once(cmd, first);
    if !never_began(cmd, &r) {
        return r;
    }
    // (what there is to cover is looked up anew each time)
    o.on_chunk = told;
    once(cmd, o)
}

fn once(cmd: &str, mut o: RunOpts<'_>) -> RunResult {
    let t0 = Instant::now();
    let too_late = || RunResult { exit: 130, output: "(not run: Chuck is closing)".into(), timed_out: false, stopped: true, ms: 0, letters: None };
    if CLOSING.load(Ordering::SeqCst) {
        return too_late();
    }
    let argv = vec![shell().to_string(), "-c".to_string(), cmd.to_string()];
    let argv = match &o.wrap {
        Some(w) => match w(argv) {
            Some(a) => a,
            None => return RunResult { exit: 126, output: "(not run: this folder is sandboxed, but bubblewrap \
                isn't there or can't work here: `chuck doctor` says why. Or give the folder full access)".into(),
                timed_out: false, stopped: false, ms: 0, letters: None },
        },
        None => argv,
    };
    // the words of a command are no part of its shell's own line in the list of processes:
    // `pkill -f server.py; python3 server.py &` would end the shell that runs it at the first step
    let (argv, script) = match argv.iter().rposition(|a| a == cmd).filter(|i| *i > 0 && argv[i - 1] == "-c") {
        Some(i) => (argv.iter().enumerate().map(|(k, a)| if k == i { UNSAID.to_string() } else { a.clone() }).collect(), Some(cmd)),
        None => (argv, None),
    };
    #[cfg(windows)]
    let argv: Vec<String> = match chuck_win::pty::who().filter(|_| o.terminal) {
        Some(me) => [me.display().to_string(), "win-terminal".into(), format!("{}x{}", crate::vt::COLS, crate::vt::ROWS)].into_iter().chain(argv).collect(),
        None => argv,
    };
    let mut c = Command::new(&argv[0]);
    // (Windows takes no variable of more than 32767 letters: a longer command is read from a file)
    #[cfg(windows)]
    let script = &match script.filter(|s| s.len() > 30_000) {
        Some(long) => crate::scratch::name("sh").and_then(|f| std::fs::write(&f, long).map(|()| f).map_err(|e| e.to_string())).ok().map(|f| format!(". '{}'", f.display().to_string().replace('\\', "/"))),
        None => script.map(String::from),
    };
    if let Some(s) = script {
        c.env("CHUCK_RUN", s);
    }
    if !o.theirs {
        tag(&mut c);
    }
    let fed = o.stdin.is_some() || o.input.is_some();
    c.args(&argv[1..]).current_dir(o.cwd).stdin(if fed { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped())
        .env("CI", "1").env("PAGER", "cat").env("GIT_PAGER", "cat").env("TERM", "dumb")
        .env("DEBIAN_FRONTEND", "noninteractive")
        // nothing may wait for a person who isn't there: no editor (`git commit` without -m), no password or
        // "Ok to proceed?" prompt, no colour codes in what the agent reads, output as it happens
        .env("GIT_EDITOR", "true").env("EDITOR", "true").env("VISUAL", "true").env("GIT_TERMINAL_PROMPT", "0")
        .env("npm_config_yes", "true").env("PIP_NO_INPUT", "1").env("NO_COLOR", "1").env("FORCE_COLOR", "0")
        .env("CARGO_TERM_COLOR", "never").env("PYTHONUNBUFFERED", "1");
    // (trying something out leaves no __pycache__ in somebody's folder, unless they want it)
    if std::env::var_os("PYTHONDONTWRITEBYTECODE").is_none() {
        c.env("PYTHONDONTWRITEBYTECODE", "1");
    }
    for (k, v) in &o.env {
        c.env(k, v);
    }
    let tty = if o.terminal { terminal(&mut c) } else { None };
    let own_tty = tty.is_some();
    let mut beside = if o.root && !own_tty { crate::beside::Beside::new() } else { None };
    #[cfg(windows)]
    {
        use chuck_win::process::CommandExt;
        c.unseen();
    }
    #[cfg(unix)]
    let beside_fd = beside.as_ref().map(|b| b.fd());
    #[cfg(unix)]
    use std::os::unix::process::CommandExt;
    // if Chuck itself dies (even SIGKILL), the command's shell dies with it
    #[cfg(unix)]
    unsafe {
        c.pre_exec(move || {
            // a session of its own: its own process group (so it can be stopped whole), and no terminal —
            // a password prompt (sudo's, ssh's) fails at once instead of waiting on the user's terminal
            libc::setsid();
            if own_tty {
                libc::ioctl(0, libc::TIOCSCTTY, 0);
            } else if let Some(fd) = beside_fd {
                libc::ioctl(fd, libc::TIOCSCTTY, 0);
            }
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            Ok(())
        });
    }
    // (from here until it is among those that are ended: `close` waits for that)
    let beginning = BEGINNING.read().unwrap_or_else(|e| e.into_inner());
    if CLOSING.load(Ordering::SeqCst) {
        return too_late();
    }
    #[cfg(windows)]
    let begun = if o.theirs { chuck_win::process::CommandExt::start_to_stay(&mut c) } else { c.spawn() };
    #[cfg(unix)]
    let begun = c.spawn();
    let mut child = match begun {
        Ok(ch) => ch,
        Err(e) => return RunResult { exit: 127, output: format!("couldn't start: {e}"), timed_out: false,
                                     stopped: false, ms: 0, letters: None },
    };
    drop(c); // (it holds the program's side of its terminal open)
    let pgid = child.id() as i32;
    if let Some(b) = beside.as_mut() {
        b.watch(pgid, o.password.take());
    }
    let live = Live::register(pgid);
    // (everything is being ended meanwhile: before it starts anything of its own. What it did start is ended right after)
    if CLOSING.load(Ordering::SeqCst) {
        live.0.signal(KILL);
        let _ = child.wait();
        return too_late();
    }
    drop(beginning);
    let to: Option<Box<dyn std::io::Write + Send>> = match &tty {
        Some(t) => t.try_clone().ok().map(|f| Box::new(f) as _),
        None => child.stdin.take().map(|p| Box::new(p) as _),
    };
    if let Some(mut to) = to.filter(|_| fed) {
        let (first, more) = (o.stdin.take(), o.input.take());
        // (a command that ends without reading it: the write fails, which is fine)
        std::thread::spawn(move || {
            if first.is_some_and(|t| to.write_all(t.as_bytes()).is_err()) {
                return;
            }
            for b in more.into_iter().flatten() {
                if to.write_all(&b).and_then(|()| to.flush()).is_err() {
                    return;
                }
            }
        });
    }
    let (tx, rx) = mpsc::channel::<Vec<u8>>();
    let mut readers = Vec::new();
    for pipe in [child.stdout.take().map(|p| Box::new(p) as Box<dyn Read + Send>),
                 child.stderr.take().map(|p| Box::new(p) as Box<dyn Read + Send>), tty.map(|t| Box::new(t) as Box<dyn Read + Send>)].into_iter().flatten() {
        let tx = tx.clone();
        readers.push(std::thread::spawn(move || {
            let mut pipe = pipe;
            let mut buf = [0u8; 8192];
            while let Ok(n) = pipe.read(&mut buf) {
                if n == 0 || tx.send(buf[..n].to_vec()).is_err() {
                    break;
                }
            }
        }));
    }
    drop(tx);
    let mut cap = Capped::default();
    let (mut timed_out, mut stopped, mut lingered) = (false, false, false);
    let deadline = t0 + o.timeout;
    let mut exited: Option<(Instant, std::process::ExitStatus)> = None;
    // (`server > log 2>&1` closes both pipes and runs on: it can be stopped, and has its time limit, like any other)
    let mut silent: Option<Instant> = None;
    loop {
        if let Some(at) = silent {
            // (most just ended: then it is a matter of a millisecond)
            std::thread::sleep(Duration::from_millis(if at.elapsed() < Duration::from_millis(50) { 1 } else { 25 }));
        }
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(chunk) => {
                if let Some(f) = o.on_chunk.as_mut() {
                    // a NUL can't be shown (GTK refuses it): live output leaves it out
                    f(&String::from_utf8_lossy(&chunk).replace('\0', ""));
                }
                cap.push(&chunk);
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => { silent.get_or_insert_with(Instant::now); }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        if exited.is_none() {
            if let Ok(Some(st)) = child.try_wait() {
                exited = Some((Instant::now(), st));
            }
        }
        if silent.is_some() && exited.is_some() {
            break;
        }
        if o.stop.as_ref().is_some_and(|s| s.load(Ordering::Relaxed)) {
            stopped = true;
        } else if Instant::now() > deadline {
            timed_out = true;
        } else if exited.is_some_and(|(at, _)| at.elapsed() > LINGER) {
            // the command is over but something it started in the background
            // still holds its output open: it would hang the agent until the timeout
            lingered = true;
        }
        if lingered && o.theirs {
            break; // the user's now: it carries on
        }
        if stopped || timed_out || lingered {
            if let Some(b) = beside.as_ref() {
                b.stop(pgid);
            }
            end_group(live.0, &mut child, o.grace);
            break;
        }
    }
    let status = match exited {
        Some((_, st)) => Ok(st),
        None => child.wait(),
    };
    // the group is dead or done: the pipes close and the readers end — but for something running as root,
    // which can't be stopped from here: it is left to finish, not waited for
    let give_up = Instant::now() + if lingered && o.theirs { Duration::ZERO } else { Duration::from_secs(3) };
    let mut left = false;
    for r in readers {
        while !r.is_finished() && (Instant::now() < give_up || !(stopped || timed_out || lingered)) {
            std::thread::sleep(Duration::from_millis(5));
        }
        if r.is_finished() {
            let _ = r.join();
        } else {
            left = true;
        }
    }
    while let Ok(chunk) = rx.try_recv() {
        cap.push(&chunk);
    }
    let (said, letters) = cap.text();
    let mut output = readable(&said);
    if left && !(lingered && o.theirs) {
        output.push_str("\n(something it started as root is still running: it can't be stopped from here)");
    }
    if let Some(q) = beside.as_ref().and_then(|b| b.unanswered()) {
        output.push_str(&format!("\n(it asked in the terminal, where nobody answers: {q})"));
    }
    if timed_out {
        output.push_str(&format!("\n(timed out after {} s — the whole process tree was stopped. A server or a watcher \
            doesn't stop by itself: start it in the background and check it in the same command, e.g. `npm run dev > \
            /tmp/dev.log 2>&1 & sleep 3; curl -s localhost:5173`)", o.timeout.as_secs()));
    }
    if lingered && o.theirs {
        output.push_str("\n(it left something running in the background)");
    } else if lingered {
        output.push_str("\n(the command finished, but processes it started in the background kept running and were \
            stopped — to try a server, start it and test it in ONE command, e.g. `./serve & sleep 2; curl -s localhost:8000`)");
    }
    #[cfg(windows)]
    use chuck_win::process::ExitStatusExt;
    #[cfg(unix)]
    use std::os::unix::process::ExitStatusExt;
    let exit = match status {
        // (Git's bash tells it as the number of the signal, 256 times)
        #[cfg(windows)]
        Ok(s) if s.code().is_some_and(|c| c & 0xff == 0 && (1..=64).contains(&(c >> 8))) => 128 + (s.code().unwrap_or(0) >> 8),
        Ok(s) => s.code().or_else(|| s.signal().map(|n| 128 + n)).unwrap_or(128),
        Err(_) => 128,
    };
    let exit = if (timed_out || stopped) && exit == 0 { 124 } else { exit };
    RunResult { exit, output, timed_out, stopped, ms: t0.elapsed().as_millis() as u64, letters }
}

/// How long a command that starts a server or a watcher in the foreground
/// may hold its agent: it never ends by itself, so waiting for the command's
/// whole limit (half an hour) would stall the job for nothing.
pub const SERVER_WAIT: Duration = Duration::from_secs(25);

/// Does `cmd` run a server or a watcher in the foreground (one that never
/// ends by itself)? Started in the background (`… &`) or under `timeout` it
/// doesn't hold anyone up.
pub fn serves(cmd: &str) -> bool {
    use std::sync::OnceLock;
    static SEP: OnceLock<regex::Regex> = OnceLock::new();
    static SRV: OnceLock<regex::Regex> = OnceLock::new();
    let sep = SEP.get_or_init(|| regex::Regex::new(r"&&|\|\||;|\n|\||&").unwrap());
    let srv = SRV.get_or_init(|| regex::Regex::new(concat!(
        r"^(?:(?:sudo|exec|env(?:\s+\w+=\S+)*|\w+=\S+)\s+)*(?:npx\s+(?:-y\s+|--yes\s+)?)?(?:",
        r"(?:npm|pnpm|yarn|bun)\s+(?:run\s+)?(?:dev|start|serve|watch|preview)\b",
        r"|vite(?:\s+(?:dev|serve|preview))?(?:\s+--?\w[\w-]*(?:[= ]\S+)?)*\s*$",
        r"|next\s+(?:dev|start)\b|nodemon\b|live-server\b|http-server\b|serve(?:\s+[\w./-]+)?\s*$",
        r"|python3?\s+-m\s+http\.server\b|php\s+-S\b|flask\s+run\b|uvicorn\b|gunicorn\b",
        r"|(?:bundle\s+exec\s+)?rails\s+s(?:erver)?\b|jekyll\s+serve\b|hugo\s+server\b|cargo\s+watch\b",
        r"|webpack(?:-dev-server|\s+serve|\s+.*--watch)\b|tsc\s+.*(?:-w|--watch)\b|tail\s+-[fF]\b|watch\s+\S",
        r")")).unwrap());
    // `docker compose up` stays in front unless detached
    let compose = |t: &str| (t.starts_with("docker compose up") || t.starts_with("docker-compose up"))
        && !t.split_whitespace().any(|w| w == "-d" || w == "--detach");
    let mut from = 0;
    let mut segs: Vec<(&str, bool)> = Vec::new();
    for m in sep.find_iter(cmd) {
        segs.push((&cmd[from..m.start()], m.as_str() == "&"));
        from = m.end();
    }
    segs.push((&cmd[from..], false));
    segs.iter().any(|(seg, background)| {
        let t = seg.trim();
        !background && !t.starts_with("timeout ") && (srv.is_match(t) || compose(t))
    })
}

/// Output as a person (and a model) reads it: colour and cursor codes out,
/// a progress bar redrawn with `\r` down to what it showed last, other
/// control characters gone.
pub fn readable(s: &str) -> String {
    static ESC: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let esc = ESC.get_or_init(|| regex::Regex::new(r"\x1b\[[0-9;?]*[ -/]*[@-~]|\x1b\][^\x07\x1b]*(?:\x07|\x1b\\)|\x1b[()][A-Z0-9]|\x1b[=>78]")
        .expect("valid regex"));
    let s = esc.replace_all(s, "");
    s.split('\n').map(|line| {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let last = line.rsplit('\r').find(|p| !p.trim().is_empty()).unwrap_or("");
        last.chars().filter(|c| !c.is_control() || *c == '\t').collect::<String>()
    }).collect::<Vec<_>>().join("\n")
}

/// How long background stragglers may keep the output open after the
/// command itself has exited.
const LINGER: Duration = Duration::from_millis(1500);

/// Output kept as head + tail, the middle counted and elided.
#[derive(Default)]
struct Capped {
    head: Vec<u8>,
    tail: std::collections::VecDeque<u8>,
    total: usize,
}

impl Capped {
    fn push(&mut self, chunk: &[u8]) {
        self.total += chunk.len();
        for &b in chunk {
            if self.head.len() < MAX_OUTPUT / 2 {
                self.head.push(b);
            } else {
                self.tail.push_back(b);
                if self.tail.len() > MAX_OUTPUT / 2 {
                    self.tail.pop_front();
                }
            }
        }
    }

    /// (what it said, and what it wrote in when that isn't UTF-8)
    fn text(self) -> (String, Option<&'static str>) {
        use crate::letters::{letters_of, Letters};
        let mut old = None;
        let mut say = |b: &[u8]| match letters_of(b) {
            Some(l @ (Letters::Old(_) | Letters::Dos(_))) => { old = l.name(); l.text(b) }
            _ => String::from_utf8_lossy(b).into_owned(),
        };
        let mut out = say(&self.head);
        if !self.tail.is_empty() {
            let elided = self.total.saturating_sub(self.head.len() + self.tail.len());
            if elided > 0 {
                out.push_str(&format!("\n… {elided} bytes elided …\n"));
            }
            // (it can begin in the middle of a letter)
            let tail: Vec<u8> = self.tail.into_iter().collect();
            let cut = tail.iter().take(3).take_while(|b| (0x80..0xc0).contains(*b)).count();
            out.push_str(&say(if elided > 0 { &tail[cut..] } else { &tail }));
        }
        (out, old)
    }
}

#[cfg(unix)]
use libc::{SIGKILL as KILL, SIGTERM as TERM};
/// (Windows has no signals. These end it, and 0 asks whether it is there.)
#[cfg(windows)]
const TERM: i32 = 15;
#[cfg(windows)]
const KILL: i32 = 9;

#[cfg(windows)]
fn began(pid: i32) -> Option<u64> {
    chuck_win::running::alive(pid as u32).then(|| chuck_win::running::began(pid as u32)).flatten()
}

/// When a process began, in ticks since the computer did. (None: there is none with that number.)
#[cfg(unix)]
fn began(pid: i32) -> Option<u64> {
    std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?.rsplit_once(") ")?.1.split(' ').nth(19)?.parse().ok()
}

/// A process group this program made. Its number is only its own as long as it is there: once all of it has ended, the
/// system hands the number to some other program, and a signal meant for this one would end that.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Group {
    id: i32,
    began: Option<u64>,
}

/// What belongs to each group on Windows, by the number of its first program.
#[cfg(windows)]
fn jobs() -> &'static std::sync::Mutex<std::collections::HashMap<i32, chuck_win::running::Together>> {
    static JOBS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<i32, chuck_win::running::Together>>> = std::sync::OnceLock::new();
    JOBS.get_or_init(Default::default)
}

impl Group {
    #[cfg(windows)]
    fn of(id: i32) -> Group {
        // (what it started in the first thousandth of a second isn't in there, but among all that this Chuck started)
        if let Ok(j) = chuck_win::running::Together::new(false) {
            j.take_pid(id as u32);
            jobs().lock().unwrap_or_else(|e| e.into_inner()).insert(id, j);
        }
        Group { id, began: began(id) }
    }

    /// Is one there? Any signal but 0 ends all of them.
    #[cfg(windows)]
    fn signal(self, sig: i32) -> bool {
        let jobs = jobs().lock().unwrap_or_else(|e| e.into_inner());
        let Some(j) = jobs.get(&self.id).filter(|j| j.many() > 0) else { return false };
        if sig != 0 {
            j.end();
        }
        true
    }

    /// Nobody asks for it any more.
    fn over(self) {
        #[cfg(windows)]
        jobs().lock().unwrap_or_else(|e| e.into_inner()).remove(&self.id);
    }

    #[cfg(unix)]
    fn of(id: i32) -> Group {
        Group { id, began: began(id) }
    }

    /// Is one there, and still this one? (While any of a group lives, nobody else gets its number.)
    #[cfg(unix)]
    fn signal(self, sig: i32) -> bool {
        if self.id <= 1 || began(self.id).is_some_and(|b| Some(b) != self.began) {
            return false;
        }
        // SAFETY: a signal to a process group this program made
        unsafe { libc::killpg(self.id, sig) == 0 }
    }
}

/// Every command's process group while it runs, so Chuck can end them all
/// when it quits (nothing an agent started may outlive the app).
fn live() -> &'static std::sync::Mutex<std::collections::HashSet<Group>> {
    static LIVE: std::sync::OnceLock<std::sync::Mutex<std::collections::HashSet<Group>>> = std::sync::OnceLock::new();
    LIVE.get_or_init(Default::default)
}

struct Live(Group);

impl Live {
    fn register(pgid: i32) -> Live {
        let g = Group::of(pgid);
        live().lock().unwrap_or_else(|e| e.into_inner()).insert(g);
        Live(g)
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        live().lock().unwrap_or_else(|e| e.into_inner()).remove(&self.0);
        self.0.over();
    }
}

/// Long-lived helpers Chuck starts (MCP servers): not commands, so not
/// counted as running ones, but ended with everything else on quit.
fn services() -> &'static std::sync::Mutex<std::collections::HashSet<Group>> {
    static S: std::sync::OnceLock<std::sync::Mutex<std::collections::HashSet<Group>>> = std::sync::OnceLock::new();
    S.get_or_init(Default::default)
}

/// A helper's process group, registered while the guard lives.
pub struct Service(Group);

impl Service {
    pub fn register(pgid: i32) -> Service {
        let g = Group::of(pgid);
        services().lock().unwrap_or_else(|e| e.into_inner()).insert(g);
        Service(g)
    }

    /// A signal to all of it; to nobody, if it has ended long ago and another program has its number.
    pub fn signal(&self, sig: i32) -> bool {
        self.0.signal(sig)
    }

    /// All of it ends, at once.
    pub fn end(&self) -> bool {
        self.0.signal(KILL)
    }
}

impl Drop for Service {
    fn drop(&mut self) {
        services().lock().unwrap_or_else(|e| e.into_inner()).remove(&self.0);
        self.0.over();
    }
}

/// How many commands are running right now (any agent, any thread).
pub fn running() -> usize {
    live().lock().unwrap_or_else(|e| e.into_inner()).len()
}

/// Every process Chuck starts carries this in its environment, and so does
/// everything those start in turn — through `nohup … &`, setsid and
/// daemons that detach (an emulator, an adb server) — so quitting can end
/// all of it, wherever it went. What Chuck opens for you (a link in your
/// browser, a restarted Chuck) is never tagged.
pub const SESSION_VAR: &str = "CHUCK_SESSION";

/// This run's tag.
pub fn session() -> &'static str {
    static S: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    S.get_or_init(|| {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        format!("{}-{t:x}", std::process::id())
    })
}

/// A helper that Chuck keeps at his side (a browser, a language server, a voice): a group of its own, with no terminal, that
/// ends when Chuck does.
pub fn helper(c: &mut Command) {
    #[cfg(windows)]
    chuck_win::process::CommandExt::unseen(c);
    #[cfg(unix)]
    use std::os::unix::process::CommandExt;
    // SAFETY: two calls that may be made between fork and exec
    #[cfg(unix)]
    unsafe {
        c.pre_exec(|| {
            libc::setsid();
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            Ok(())
        });
    }
}

/// All of a group ends, at once.
pub fn end_all_of(group: u32) {
    // SAFETY: a signal to a group this program made
    #[cfg(unix)]
    unsafe {
        libc::killpg(group as i32, libc::SIGKILL);
    }
    #[cfg(windows)]
    for p in chuck_win::running::children(group).into_iter().chain([group]) {
        chuck_win::running::end(p);
    }
}

/// Tag a command Chuck is about to start. Once Chuck closes, it doesn't start any more: nobody would end it.
pub fn tag(c: &mut Command) {
    c.env(SESSION_VAR, session());
    #[cfg(windows)]
    {
        // (else a Python there reads and writes in Windows' old signs, and ends at the first one those don't have)
        if std::env::var_os("PYTHONUTF8").is_none() {
            c.env("PYTHONUTF8", "1");
        }
        chuck_win::running::session();
        // (nothing can be asked between the look and the start there: a folder that isn't is where nothing starts)
        if CLOSING.load(Ordering::SeqCst) {
            c.current_dir("Z:\\closing\\closing");
        }
    }
    #[cfg(unix)]
    use std::os::unix::process::CommandExt;
    // SAFETY: only looks at a number, between fork and exec
    #[cfg(unix)]
    unsafe {
        c.pre_exec(|| if CLOSING.load(Ordering::SeqCst) { Err(std::io::Error::from_raw_os_error(libc::ECANCELED)) } else { Ok(()) });
    }
}

#[cfg(windows)]
pub fn session_pids() -> Vec<i32> {
    chuck_win::running::session().map(|s| s.pids()).unwrap_or_default().into_iter().filter(|p| *p != std::process::id()).map(|p| p as i32).collect()
}

/// Processes carrying this run's tag (never Chuck itself).
#[cfg(unix)]
pub fn session_pids() -> Vec<i32> {
    pids_with_env(&format!("{SESSION_VAR}={}", session()))
}

#[cfg(windows)]
pub fn pids_with_env(kv: &str) -> Vec<i32> {
    chuck_win::running::all().into_iter().map(|p| p.pid).filter(|p| *p != std::process::id())
        .filter(|p| chuck_win::running::environ(*p).is_some_and(|e| e.iter().any(|v| v == kv))).map(|p| p as i32).collect()
}

/// Processes whose environment holds exactly `kv` ("NAME=value"), never
/// Chuck itself: what a program started, wherever it went (its own
/// process group, a new session) still carries what it was given.
#[cfg(unix)]
pub fn pids_with_env(kv: &str) -> Vec<i32> {
    let me = std::process::id() as i32;
    let Ok(rd) = std::fs::read_dir("/proc") else { return Vec::new() };
    rd.flatten().filter_map(|e| e.file_name().to_str().and_then(|n| n.parse::<i32>().ok()))
        .filter(|&pid| pid != me)
        .filter(|pid| std::fs::read(format!("/proc/{pid}/environ"))
            .is_ok_and(|env| env.split(|b| *b == 0).any(|x| x == kv.as_bytes())))
        .collect()
}

/// A signal to one process. On Windows: its end.
fn send(pid: i32, sig: i32) {
    #[cfg(windows)]
    if sig != 0 {
        chuck_win::running::end(pid as u32);
    }
    // SAFETY: a signal to a process this program or one before it has started
    #[cfg(unix)]
    unsafe {
        libc::kill(pid, sig);
    }
}

/// KILL every process whose environment holds `kv` (see [`pids_with_env`]).
pub fn kill_env(kv: &str) {
    for _ in 0..2 {
        let pids = pids_with_env(kv);
        if pids.is_empty() {
            return;
        }
        for p in pids {
            send(p, KILL);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// End everything this run started that is still alive, TERM then KILL;
/// twice, for what was being started meanwhile.
pub fn kill_session() {
    for _ in 0..2 {
        let pids = session_pids();
        if pids.is_empty() {
            return;
        }
        for p in &pids {
            send(*p, TERM);
        }
        std::thread::sleep(Duration::from_millis(300));
        for p in session_pids() {
            send(p, KILL);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// (On Windows what a Chuck started ends with it, however that ended: see `chuck_win::running::session`.)
#[cfg(windows)]
pub fn end_leftovers() -> usize {
    0
}

/// End what a Chuck that couldn't end it left running: one that was killed, or
/// whose screen went away under it. Looked at when Chuck starts; how many there were.
#[cfg(unix)]
pub fn end_leftovers() -> usize {
    let at = |pid: &str, what: &str| std::fs::read_link(format!("/proc/{pid}/{what}")).ok();
    let began = |pid: &str| began(pid.parse().ok()?);
    // who started a process began before it; one that has the number and is younger is another program
    let there = |owner: &str, pid: &str| match (began(owner), began(pid)) {
        (Some(o), Some(p)) => o <= p,
        _ => std::path::Path::new(&format!("/proc/{owner}")).exists(),
    };
    let prefix = format!("{SESSION_VAR}=");
    let left = || -> Vec<i32> { std::fs::read_dir("/proc").into_iter().flatten().flatten()
        .filter_map(|e| e.file_name().to_str().map(String::from)).filter(|pid| pid.bytes().all(|b| b.is_ascii_digit()))
        .filter(|pid| {
            let Ok(env) = std::fs::read(format!("/proc/{pid}/environ")) else { return false };
            let Some(owner) = env.split(|b| *b == 0).filter_map(|v| std::str::from_utf8(v).ok()).find_map(|v| v.strip_prefix(&prefix)?.split_once('-').map(|x| x.0.to_string())) else { return false };
            // (in a container of its own, a number means another process)
            owner.parse::<i32>().is_ok() && at(pid, "ns/pid") == at("self", "ns/pid") && !there(&owner, pid)
        })
        .filter_map(|pid| pid.parse().ok()).filter(|pid| *pid != std::process::id() as i32).collect() };
    let first = left();
    for sig in [libc::SIGTERM, libc::SIGKILL] {
        let now = if sig == libc::SIGTERM { first.clone() } else { left() };
        for p in &now {
            // SAFETY: signals to processes this program's tag names as its own
            unsafe { libc::kill(*p, sig) };
        }
        if now.is_empty() { break }
        std::thread::sleep(Duration::from_millis(if sig == libc::SIGTERM { 1500 } else { 0 }));
    }
    first.len()
}

/// Chuck is on its way out: what a thread of its would begin now, nobody would end.
static CLOSING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Held by each command from the look at that until it is known here.
static BEGINNING: std::sync::RwLock<()> = std::sync::RwLock::new(());

/// The last thing before Chuck ends: nothing runs any more, and nothing begins (see [`kill_all`]).
pub fn close() {
    CLOSING.store(true, Ordering::SeqCst);
    // (one that is beginning right now would come too late to be ended, and what it starts in a group of its own would live on.
    // Not for ever: a folder on a drive that is gone holds a command up, and must not hold up the end)
    let t0 = Instant::now();
    while matches!(BEGINNING.try_write(), Err(std::sync::TryLockError::WouldBlock)) && t0.elapsed() < Duration::from_secs(2) {
        std::thread::sleep(Duration::from_millis(2));
    }
    kill_all();
}

/// Commands may run (a window that opens in a program where one has closed before).
pub fn open() {
    CLOSING.store(false, Ordering::SeqCst);
}

/// End every command still running — the whole process group of each,
/// TERM then KILL — and everything they left behind. Called when the app quits.
pub fn kill_all() {
    let mut groups: Vec<Group> = live().lock().unwrap_or_else(|e| e.into_inner()).iter().copied().collect();
    groups.extend(services().lock().unwrap_or_else(|e| e.into_inner()).iter().copied());
    for g in &groups {
        g.signal(TERM);
    }
    if !groups.is_empty() {
        std::thread::sleep(Duration::from_millis(200));
    }
    for g in &groups {
        g.signal(KILL);
    }
    kill_session();
}

/// TERM to the whole group, KILL to what is still there after `grace` (a
/// database or a game server saves what it has first).
fn end_group(group: Group, child: &mut std::process::Child, grace: Duration) {
    let send = |sig: i32| group.signal(sig);
    send(TERM);
    let t0 = Instant::now();
    while t0.elapsed() < grace {
        // (the shell counts as there until it is waited for)
        let _ = child.try_wait();
        if !send(0) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    send(KILL);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What it started has ended, and the system gave its number to somebody else's program: that one lives on.
    /// (On Windows what belongs to it isn't known by its number.)
    #[cfg(unix)]
    #[test]
    fn a_number_that_is_somebody_elses_now_is_left_alone() {
        use std::os::unix::process::CommandExt;
        let mut theirs = Command::new("sleep").arg("60").process_group(0).spawn().unwrap();
        let ours = Group::of(theirs.id() as i32);
        assert!(ours.began.is_some() && ours.signal(0));
        for began in [None, ours.began.map(|b| b - 1)] {
            let old = Service(Group { began, ..ours });
            services().lock().unwrap().insert(old.0);
            assert!(!old.signal(libc::SIGKILL));
        }
        assert!(theirs.try_wait().unwrap().is_none(), "ended somebody else's program");
        assert!(!Group { id: 0, began: None }.signal(0) && !Group { id: 1, began: began(1) }.signal(0), "never its own group, never all there are");
        assert!(ours.signal(libc::SIGKILL));
        assert!(!theirs.wait().unwrap().success() && !ours.signal(0));
    }

    #[test]
    fn a_server_in_front_is_told_apart_from_one_in_the_background() {
        for c in ["npm run dev", "npm start", "yarn dev", "pnpm run preview", "npx vite", "vite", "vite --port 3000",
                  "python3 -m http.server 8000", "python -m http.server", "cd web && npm run dev", "php -S localhost:8000",
                  "flask run", "uvicorn app:app --reload", "nodemon server.js", "tail -f log.txt", "npx serve .",
                  "docker compose up", "next dev", "tsc -p . --watch", "PORT=3000 npm start", "serve dist"] {
            assert!(serves(c), "{c} serves");
        }
        for c in ["npm run dev > /tmp/dev.log 2>&1 & sleep 3; curl -s localhost:5173", "npm test", "npm run build",
                  "vite build", "npx vite build", "python3 -m pytest", "timeout 5 npm run dev", "docker compose up -d",
                  "grep -q serve index.html", "cat watch.js", "node server.js --help | head", "echo npm start",
                  "python3 -m http.server 8000 & sleep 1; curl -s localhost:8000", "tsc", "ls serve"] {
            assert!(!serves(c), "{c} doesn't hold anyone up");
        }
    }

    #[test]
    fn nothing_waits_for_a_person_and_output_reads_clean() {
        let d = std::env::temp_dir().join(format!("chuck-run-prompt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        // `git commit` without -m opens an editor: here it can't wait for one
        let mut o = RunOpts::new(&d);
        o.timeout = Duration::from_secs(20);
        let r = bash("git init -q && git -c user.email=a@b -c user.name=a commit -q --allow-empty; echo exit=$?", o);
        assert!(!r.timed_out && r.ms < 15_000, "{r:?}");
        let _ = std::fs::remove_dir_all(&d);
        // colours, cursor moves and a progress bar redrawn with \r: what it last showed, plainly
        let raw = "\x1b[1;32mok\x1b[0m done\nDownloading  10%\rDownloading  55%\rDownloading 100%\r\n\x1b[2Kerror: \x1b[31mboom\x1b[39m\x07";
        assert_eq!(readable(raw), "ok done\nDownloading 100%\nerror: boom");
    }

    #[test]
    fn runs_with_exit_code_and_output() {
        let d = std::env::temp_dir();
        let r = bash("echo out; echo err >&2; exit 3", RunOpts::new(&d));
        assert_eq!(r.exit, 3);
        assert!(r.output.contains("out") && r.output.contains("err"));
    }

    #[test]
    fn a_timeout_kills_the_whole_tree() {
        let d = std::env::temp_dir();
        let mut o = RunOpts::new(&d);
        o.timeout = Duration::from_millis(400);
        let t0 = Instant::now();
        let r = bash("sleep 30 & sleep 30; echo never", o);
        assert!(r.timed_out && t0.elapsed() < Duration::from_secs(5));
        assert!(!r.output.contains("never"));
    }

    #[test]
    fn huge_output_is_capped_head_and_tail() {
        let d = std::env::temp_dir();
        let r = bash("seq 1 200000", RunOpts::new(&d));
        assert!(r.output.len() < MAX_OUTPUT + 200);
        assert!(r.output.starts_with("1\n") && r.output.trim_end().ends_with("200000"));
        assert!(r.output.contains("elided"));
    }

    #[test]
    fn stop_ends_it() {
        let d = std::env::temp_dir();
        let stop = Arc::new(AtomicBool::new(false));
        let s2 = stop.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            s2.store(true, Ordering::Relaxed);
        });
        let mut o = RunOpts::new(&d);
        o.stop = Some(stop);
        let r = bash("sleep 20", o);
        assert!(r.stopped && !r.ok());
    }

    /// What the sandbox was to cover went away in the moment it was put up: the command never ran, and gets its turn. Any
    /// other failure is the command's own, and isn't done twice.
    #[test]
    fn a_sandbox_that_did_not_come_up_is_put_up_again() {
        let d = std::env::temp_dir().join(format!("chuck-again-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let go = |says: &'static str, cmd: &str| {
            let n = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            let m = n.clone();
            let mut o = RunOpts::new(&d);
            o.wrap = Some(Arc::new(move |argv| Some(if m.fetch_add(1, Ordering::SeqCst) == 0 && !says.is_empty() { vec!["sh".into(), "-c".into(), format!("echo \"{says}\" >&2; exit 1")] } else { argv })));
            let mut heard = String::new();
            let mut on = |c: &str| heard.push_str(c);
            o.on_chunk = Some(&mut on);
            let r = bash(cmd, o);
            (n.load(Ordering::SeqCst), r.exit, r.output, heard)
        };
        let (n, exit, out, heard) = go("bwrap: Can't create file at /home/x/.npmrc: Read-only file system", "echo ran >> once; echo it ran");
        assert!(n == 2 && exit == 0 && out.trim() == "it ran" && heard.contains("it ran"), "{n} {exit} {out} {heard}");
        assert_eq!(std::fs::read_to_string(d.join("once")).unwrap(), "ran\n");
        assert_eq!(go("bwrap: No permissions to create new namespace", "echo ran").0, 1);
        assert_eq!(go("", "echo ran >> twice; exit 1").0, 1);
        assert_eq!(std::fs::read_to_string(d.join("twice")).unwrap(), "ran\n");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn what_writes_only_to_a_file_can_be_stopped_and_timed_out() {
        // bash runs a lone command in its own place, so both pipes close at once and the program goes on
        let d = std::env::temp_dir();
        let log = d.join(format!("chuck-silent-{}.log", std::process::id()));
        let cmd = format!("exec sleep 30 > {} 2>&1", log.display());
        let t0 = Instant::now();
        let mut o = RunOpts::new(&d);
        o.timeout = Duration::from_millis(300);
        assert!(bash(&cmd, o).timed_out);
        let stop = Arc::new(AtomicBool::new(false));
        let s2 = stop.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(200));
            s2.store(true, Ordering::Relaxed);
        });
        let mut o = RunOpts::new(&d);
        o.stop = Some(stop);
        assert!(bash(&cmd, o).stopped);
        assert!(t0.elapsed() < Duration::from_secs(5), "{:?}", t0.elapsed());
        let _ = std::fs::remove_file(log);
    }

    // (Windows ends a program without a word to it)
    #[cfg(unix)]
    #[test]
    fn what_is_stopped_may_put_its_things_in_order() {
        let d = std::env::temp_dir().join(format!("chuck-grace-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let s2 = stop.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            s2.store(true, Ordering::Relaxed);
        });
        let mut o = RunOpts::new(&d);
        o.stop = Some(stop);
        let t0 = Instant::now();
        assert!(bash("trap 'sleep 0.4; echo saved > world; exit' TERM; while :; do sleep 0.05; done", o).stopped);
        assert_eq!(std::fs::read_to_string(d.join("world")).unwrap(), "saved\n");
        assert!(t0.elapsed() < Duration::from_secs(3), "{:?}", t0.elapsed());
        // and what won't end is ended
        let mut o = RunOpts::new(&d);
        (o.timeout, o.grace) = (Duration::from_millis(200), Duration::from_millis(200));
        let t0 = Instant::now();
        assert!(bash("trap '' TERM; while :; do sleep 0.05; done", o).timed_out && t0.elapsed() < Duration::from_secs(3));
        let _ = std::fs::remove_dir_all(&d);
    }

    // (Git's bash has no `pkill`)
    #[cfg(unix)]
    #[test]
    fn a_command_can_end_everything_with_a_name_in_it_but_itself() {
        let d = std::env::temp_dir();
        let name = format!("chuck_srv_{}", std::process::id());
        let r = bash(&format!("bash -c 'sleep 60; : {name}' & sleep 0.2\npkill -f {name}; echo \"ended $?\"\necho 'it goes on'; no_such_thing"), RunOpts::new(&d));
        assert_eq!(r.exit, 127, "{}", r.output);
        assert!(r.output.contains("ended 0") && r.output.contains("it goes on") && r.output.contains("bash: line 3: no_such_thing"), "{}", r.output);
        // nothing of it is left in what the command sees
        assert_eq!(bash("# a remark\nenv | grep -c CHUCK_RUN; cat <<'E'\n$x \"q\"\nE", RunOpts::new(&d)).output.trim(), "0\n$x \"q\"");
        assert!(bash("if true; then", RunOpts::new(&d)).output.contains("syntax error"));
    }

    #[test]
    fn a_background_straggler_doesnt_hang_the_agent() {
        let d = std::env::temp_dir();
        let t0 = Instant::now();
        let r = bash("sleep 60 & echo started", RunOpts::new(&d));
        assert!(t0.elapsed() < Duration::from_secs(5), "{:?}", t0.elapsed());
        assert_eq!(r.exit, 0);
        assert!(!r.timed_out);
        assert!(r.output.starts_with("started") && r.output.contains("background"));
    }

    #[test]
    fn a_signal_death_is_reported_as_128_plus_the_signal() {
        let d = std::env::temp_dir();
        let r = bash("kill -9 $$", RunOpts::new(&d));
        assert_eq!(r.exit, 137);
    }

    #[test]
    fn live_chunks_arrive() {
        let d = std::env::temp_dir();
        let mut got = String::new();
        let mut f = |c: &str| got.push_str(c);
        let mut o = RunOpts::new(&d);
        o.on_chunk = Some(&mut f);
        bash("echo a; sleep 0.1; echo b", o);
        assert_eq!(got, "a\nb\n");
    }
}
