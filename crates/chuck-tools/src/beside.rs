//! A terminal beside a command's input and output, for what runs as root. `sudo`, `su` and `doas` ask for the password
//! there, it is what lets a `sudo` inside a script or a build count as already allowed, and Ctrl+C on it stops programs
//! that no signal of ours may reach.

use std::io::{Read, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Those that ask for a password to run something as root.
const ASKERS: &[&str] = &["sudo", "su", "doas"];
/// How long a question of anything else stands there before it is told that nobody answers.
const NOBODY: Duration = Duration::from_secs(3);

pub(crate) struct Beside {
    ours: Arc<std::fs::File>,
    theirs: Arc<OwnedFd>,
    name: PathBuf,
    done: Arc<AtomicBool>,
    typist: Option<std::thread::JoinHandle<()>>,
    /// What was asked there and got no answer.
    unanswered: Arc<Mutex<String>>,
}

/// A program, from /proc.
struct Proc {
    pid: i32,
    parent: i32,
    session: i32,
    name: String,
    root: bool,
}

fn programs() -> Vec<Proc> {
    std::fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|e| {
        use std::os::unix::fs::MetadataExt;
        let pid = e.file_name().to_str()?.parse().ok()?;
        let stat = std::fs::read_to_string(e.path().join("stat")).ok()?;
        let (a, b) = (stat.find('(')?, stat.rfind(')')?);
        // (after the name: its state, parent, group and session)
        let mut rest = stat[b + 1..].split_whitespace();
        let state = rest.next()?;
        let (parent, session) = (rest.next()?.parse().ok()?, rest.nth(1)?.parse().ok()?);
        (state != "Z").then(|| Proc { pid, parent, session, name: stat[a + 1..b].to_string(), root: e.metadata().is_ok_and(|m| m.uid() == 0) })
    }).collect()
}

impl Beside {
    pub(crate) fn new() -> Option<Beside> {
        // (who else reads along there can't be told on a Mac, so no password is typed there: `sudo` says it has no terminal)
        if cfg!(target_os = "macos") { return None }
        let (mut ours, mut theirs) = (0, 0);
        // SAFETY: both are new, and each gets one owner
        let (ours, theirs) = unsafe {
            if libc::openpty(&mut ours, &mut theirs, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) != 0 {
                return None;
            }
            for fd in [ours, theirs] {
                libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC);
            }
            libc::fcntl(ours, libc::F_SETFL, libc::O_NONBLOCK);
            (std::fs::File::from_raw_fd(ours), OwnedFd::from_raw_fd(theirs))
        };
        let name = std::fs::read_link(format!("/proc/self/fd/{}", theirs.as_raw_fd())).ok()?;
        Some(Beside { ours: Arc::new(ours), theirs: Arc::new(theirs), name, done: Arc::default(), typist: None, unanswered: Arc::default() })
    }

    /// The command's side of it, which it takes as its terminal.
    pub(crate) fn fd(&self) -> i32 {
        self.theirs.as_raw_fd()
    }

    /// Watches it for as long as the command runs. The password is typed for a program that runs as root by one of the
    /// three names, waits for it, and has turned the echo off; what else asks there is told that nobody answers.
    pub(crate) fn watch(&mut self, session: i32, password: Option<String>) {
        let (ours, theirs, name, done, unanswered) = (self.ours.clone(), self.theirs.clone(), self.name.clone(), self.done.clone(), self.unanswered.clone());
        self.typist = std::thread::Builder::new().name("chuck-password".into()).spawn(move || {
            let mut to = &*ours;
            // who was seen waiting while the echo was off, and who was typed for: when, how often
            let (mut waits, mut typed) = (Vec::<i32>::new(), Vec::<(i32, Instant, u32)>::new());
            let (mut said, mut since) = (String::new(), None::<Instant>);
            let mut buf = [0u8; 1024];
            while !done.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_millis(15));
                while let Ok(n) = (&*ours).read(&mut buf) {
                    if n == 0 {
                        break;
                    }
                    said.push_str(&String::from_utf8_lossy(&buf[..n]));
                    since = Some(Instant::now());
                }
                let (hidden, lines, unread) = state(theirs.as_raw_fd());
                // (`sudo` itself takes a terminal byte by byte while what it started runs: that is no question)
                if hidden && lines && since.is_none() {
                    since = Some(Instant::now());
                }
                if !hidden && waits.is_empty() && typed.is_empty() && since.is_none() {
                    continue;
                }
                let all = programs();
                let asking: Vec<i32> = all.iter().filter(|p| p.session == session && p.root && ASKERS.contains(&p.name.as_str()) && !all.iter().any(|c| c.parent == p.pid)).map(|p| p.pid).collect();
                waits.retain(|p| asking.contains(p));
                typed.retain(|(p, ..)| asking.contains(p));
                if asking.is_empty() {
                    // (nobody else gets to read a password that is still there)
                    if unread {
                        flush(theirs.as_raw_fd());
                    }
                    if since.is_some_and(|t| t.elapsed() > NOBODY) {
                        since = None;
                        let q = said.trim();
                        if lines && (hidden || !q.is_empty() && !said.ends_with(['\n', '\r'])) {
                            let _ = to.write_all(b"\x04");
                            let mut u = unanswered.lock().unwrap();
                            if !q.is_empty() && u.len() < 600 && !u.contains(q) {
                                u.push_str(&format!("{q}\n"));
                            }
                        }
                        said.clear();
                    }
                    continue;
                }
                said.clear();
                since = None;
                let Some(password) = &password else { continue };
                if hidden {
                    waits.extend(asking.iter().filter(|p| !waits.contains(p) && !typed.iter().any(|t| t.0 == **p)).copied().collect::<Vec<_>>());
                }
                // (two at once: the first to have its answer turns the echo on again while the second still waits, and
                // one that comes later throws away what was typed for the one before)
                let last = typed.iter().map(|t| t.1).max();
                if unread || last.is_some_and(|t| t.elapsed() < Duration::from_millis(100)) {
                    continue;
                }
                let next = waits.first().copied().or_else(|| typed.iter().find(|t| t.1.elapsed() > Duration::from_millis(2500) && t.2 < 3).map(|t| t.0));
                let Some(pid) = next.filter(|_| !overheard(&all, session, &name)) else { continue };
                if to.write_all(format!("{password}\n").as_bytes()).is_err() {
                    continue;
                }
                waits.retain(|p| *p != pid);
                match typed.iter_mut().find(|t| t.0 == pid) {
                    Some(t) => (t.1, t.2) = (Instant::now(), t.2 + 1),
                    None => typed.push((pid, Instant::now(), 1)),
                }
            }
        }).ok();
    }

    /// Ctrl+C, and if that isn't enough Ctrl+\, for what no signal of ours may reach.
    pub(crate) fn stop(&self, session: i32) {
        let theirs = || {
            let all = programs();
            all.iter().any(|p| p.session == session && p.root)
        };
        // SAFETY: asks who this program runs as
        if unsafe { libc::geteuid() } == 0 {
            return;
        }
        for (key, wait) in [(b"\x03", 2500), (b"\x1c", 1500)] {
            if !theirs() {
                return;
            }
            let _ = (&*self.ours).write_all(key);
            let t0 = Instant::now();
            while t0.elapsed() < Duration::from_millis(wait) && theirs() {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }

    /// What was asked there while nobody could answer, for whoever reads the command's output.
    pub(crate) fn unanswered(&self) -> Option<String> {
        let u = self.unanswered.lock().unwrap();
        (!u.trim().is_empty()).then(|| u.trim().replace('\r', ""))
    }
}

/// Is the echo off, is it read line by line, and does something typed wait to be read?
fn state(fd: i32) -> (bool, bool, bool) {
    // SAFETY: values of our own are filled in
    unsafe {
        let (mut t, mut n): (libc::termios, libc::c_int) = (std::mem::zeroed(), 0);
        let known = libc::tcgetattr(fd, &mut t) == 0;
        (known && t.c_lflag & libc::ECHO == 0, known && t.c_lflag & libc::ICANON != 0, libc::ioctl(fd, libc::FIONREAD, &mut n) == 0 && n > 0)
    }
}

fn flush(fd: i32) {
    // SAFETY: a terminal of our own
    unsafe { libc::tcflush(fd, libc::TCIFLUSH) };
}

/// Does a program that isn't root have this terminal open, and could read what is typed there?
fn overheard(all: &[Proc], session: i32, name: &std::path::Path) -> bool {
    let me = std::process::id() as i32;
    all.iter().filter(|p| !p.root && p.pid != me).any(|p| {
        std::fs::read_dir(format!("/proc/{}/fd", p.pid)).into_iter().flatten().flatten().filter_map(|f| std::fs::read_link(f.path()).ok())
            .any(|to| to == name || p.session == session && to == std::path::Path::new("/dev/tty"))
    })
}

impl Drop for Beside {
    fn drop(&mut self) {
        self.done.store(true, Ordering::Relaxed);
        if let Some(t) = self.typist.take() {
            let _ = t.join();
        }
    }
}
