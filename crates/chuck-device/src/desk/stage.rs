//! A stage of its own for a program that is tried out: a screen, a mouse and a keyboard that are nobody else's. The user
//! goes on working while it is played on; on a Wayland desktop it is a window they can watch, drawn by the graphics card.

use super::x11::Beat;
use super::Desk;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::time::Duration;

pub struct Stage {
    /// `:7`
    pub display: String,
    /// Who may onto it.
    pub ticket: PathBuf,
    pub size: (u32, u32),
    /// Does the user see it?
    pub seen: bool,
    /// Is it drawn by the graphics card?
    pub fast: bool,
    pub desk: Mutex<Desk>,
    /// How often it is drawn, where the server tells.
    pub beat: Option<Beat>,
    server: Mutex<Child>,
}

/// Which server makes one: its program, its arguments, whether the user sees it, whether the graphics card draws it.
fn ways(size: (u32, u32), hidden: bool) -> Vec<(&'static str, Vec<String>, bool, bool)> {
    let set = |k: &str| std::env::var_os(k).is_some_and(|v| !v.is_empty());
    let wh = format!("{}x{}", size.0, size.1);
    let mut all: Vec<(&'static str, Vec<String>, bool, bool)> = Vec::new();
    if !hidden && set("WAYLAND_DISPLAY") {
        let geo = ["-geometry".to_string(), wh.clone()];
        all.push(("Xwayland", [&geo[..], &["-decorate".into()]].concat(), true, true));
        all.push(("Xwayland", geo.to_vec(), true, true));
        // (without a graphics card it falls over, unless it is told so)
        all.push(("Xwayland", [&geo[..], &["-shm".into()]].concat(), true, false));
    } else if !hidden && set("DISPLAY") {
        all.push(("Xephyr", vec!["-screen".into(), wh.clone(), "-title".into(), "Chuck tries it out".into()], true, false));
    }
    all.push(("Xvfb", vec!["-screen".into(), "0".into(), format!("{wh}x24")], false, false));
    all
}

/// Can there be one here? If not, what is missing.
pub fn possible() -> Result<(), String> {
    if ways((800, 600), false).iter().any(|w| crate::screen::here(w.0)) { return Ok(()) }
    Err(format!("to give a program a screen of its own, Xvfb is needed: {}", chuck_tools::packages::how(if crate::screen::here("pacman") { "xorg-server-xvfb" } else if crate::screen::here("apt-get") { "xvfb" } else { "xorg-x11-server-Xvfb" })))
}

/// A cookie as X servers and programs read it, for any display.
fn ticket(at: &Path, cookie: &[u8; 16]) -> std::io::Result<()> {
    let mut b = vec![0xff, 0xff, 0, 0, 0, 0]; // (from anywhere, no address, no number)
    for part in [&b"MIT-MAGIC-COOKIE-1"[..], cookie] {
        b.extend((part.len() as u16).to_be_bytes());
        b.extend(part);
    }
    use std::os::unix::fs::OpenOptionsExt;
    std::fs::File::options().write(true).create(true).truncate(true).mode(0o600).open(at)?.write_all(&b)
}

impl Stage {
    /// `dir`: where its ticket is kept meanwhile.
    pub fn open(dir: &Path, size: (u32, u32), hidden: bool) -> Result<Stage, String> {
        possible()?;
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let mut cookie = [0u8; 16];
        std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut cookie)).map_err(|e| e.to_string())?;
        let name: String = cookie[..6].iter().map(|b| format!("{b:02x}")).collect();
        let at = dir.join(format!("stage-{name}"));
        ticket(&at, &cookie).map_err(|e| e.to_string())?;
        let mut why = String::new();
        let ways: Vec<_> = ways(size, hidden).into_iter().filter(|w| crate::screen::here(w.0)).collect();
        let last = ways.len().saturating_sub(1);
        for (n, (program, args, seen, fast)) in ways.into_iter().enumerate() {
            match start(program, &args, &at) {
                Ok((server, display)) => {
                    let mut s = Kill(Some(server));
                    let desk = match Desk::of_display(&display, Some(&cookie)) { Ok(d) => d, Err(e) => { why = e; continue } };
                    // (a screen where keys or clicks don't arrive is no use to anybody: the next way, and at the last one keys go straight
                    // to the program)
                    let desk = match (desk.arrives(), n < last) {
                        ((true, true), _) => desk,
                        (_, true) => { why = format!("no input arrives on a screen of {program}"); continue }
                        ((keys, _), false) => { let mut d = desk; if !keys { d.straight() } d }
                    };
                    let beat = Beat::of(&display, Some(&cookie)).ok();
                    let server = s.0.take().expect("just put there");
                    return Ok(Stage { display, ticket: at, size, seen, fast, desk: Mutex::new(desk), beat, server: Mutex::new(server) });
                }
                Err(e) => why = e,
            }
        }
        let _ = std::fs::remove_file(&at);
        Err(format!("no screen of its own could be made: {why}"))
    }

    /// What a program has to know to go onto it.
    pub fn env(&self) -> Vec<(String, String)> {
        [("DISPLAY", self.display.as_str()), ("XAUTHORITY", self.ticket.to_str().unwrap_or("")), ("WAYLAND_DISPLAY", ""), ("WAYLAND_SOCKET", ""), ("XDG_SESSION_TYPE", "x11"), ("GDK_BACKEND", "x11"), ("QT_QPA_PLATFORM", "xcb"),
         ("SDL_VIDEODRIVER", "x11"), ("SDL_VIDEO_DRIVER", "x11"), ("ELECTRON_OZONE_PLATFORM_HINT", "x11"), ("GLFW_PLATFORM", "x11"), ("SDL_VIDEO_MINIMIZE_ON_FOCUS_LOSS", "0")]
            .map(|(k, v)| (k.to_string(), v.to_string())).to_vec()
    }

    pub fn up(&self) -> bool {
        matches!(self.server.lock().unwrap_or_else(|e| e.into_inner()).try_wait(), Ok(None))
    }

    /// Nobody plays on it any more: it goes, and no empty window stays with the user.
    pub fn close(&self) {
        let mut s = self.server.lock().unwrap_or_else(|e| e.into_inner());
        if !matches!(s.try_wait(), Ok(None)) {
            return;
        }
        // SAFETY: a signal to a child of ours that hasn't been waited for.
        unsafe { libc::kill(s.id() as i32, libc::SIGTERM) };
        for _ in 0..40 {
            if !matches!(s.try_wait(), Ok(None)) { return }
            std::thread::sleep(Duration::from_millis(25));
        }
        let _ = s.kill();
        let _ = s.wait();
    }
}

struct Kill(Option<Child>);

impl Drop for Kill {
    fn drop(&mut self) {
        if let Some(c) = &mut self.0 {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        self.close();
        let _ = std::fs::remove_file(&self.ticket);
    }
}

/// Started by a thread that stays: a child is told of its parent's end when the thread that made it ends, and a stage is
/// there for longer than the job that opened it.
fn spawn(c: Command) -> std::io::Result<Child> {
    use std::sync::{mpsc, OnceLock};
    type Asked = (Command, mpsc::Sender<std::io::Result<Child>>);
    static BY: OnceLock<Mutex<mpsc::Sender<Asked>>> = OnceLock::new();
    let by = BY.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Asked>();
        std::thread::Builder::new().name("chuck-stages".into()).spawn(move || for (mut c, back) in rx { let _ = back.send(c.spawn()); }).expect("a thread");
        Mutex::new(tx)
    });
    let (tx, rx) = mpsc::channel();
    let gone = || std::io::Error::other("nobody there to start it");
    by.lock().unwrap_or_else(|e| e.into_inner()).send((c, tx)).map_err(|_| gone())?;
    rx.recv().map_err(|_| gone())?
}

fn start(program: &str, args: &[String], ticket: &Path) -> Result<(Child, String), String> {
    use std::os::unix::process::CommandExt;
    let mut c = Command::new(program);
    c.args(args).args(["-displayfd", "1", "-nolisten", "tcp", "-noreset", "-auth"]).arg(ticket).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).process_group(0);
    // (so that a game goes on when its window can't be seen; without it, it is on the desktop all the same)
    let line = if program == "Xwayland" { super::lane::to_the_desktop().ok() } else { None };
    let fd = line.as_ref().map(std::os::fd::AsRawFd::as_raw_fd);
    if let Some(fd) = fd { c.env("WAYLAND_SOCKET", fd.to_string()); }
    // SAFETY: calls that are safe after a fork: it ends when we do, however that comes, and its line stays open.
    unsafe { c.pre_exec(move || { #[cfg(target_os = "linux")] libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM); if let Some(fd) = fd { libc::fcntl(fd, libc::F_SETFD, 0); } Ok(()) }) };
    let mut child = Kill(Some(spawn(c).map_err(|e| format!("{program}: {e}"))?));
    drop(line);
    let mut out = child.0.as_mut().and_then(|c| c.stdout.take()).ok_or("no output")?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let (mut said, mut b) = (String::new(), [0u8; 32]);
        while let Ok(n) = out.read(&mut b) {
            if n == 0 { break }
            said.push_str(&String::from_utf8_lossy(&b[..n]));
            if said.contains('\n') { break }
        }
        let _ = tx.send(said.trim().to_string());
        // (it is read on, or the server would fall over its own words)
        let _ = std::io::copy(&mut out, &mut std::io::sink());
    });
    let n = rx.recv_timeout(Duration::from_secs(12)).map_err(|_| format!("{program} didn't come up"))?;
    if n.parse::<u32>().is_err() {
        return Err(format!("{program} ended at once"));
    }
    Ok((child.0.take().expect("started"), format!(":{n}")))
}
