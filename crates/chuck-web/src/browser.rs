//! A real browser, headless, driven over the DevTools protocol.
//!
//! Two uses:
//! - reading a page a plain fetch can't: one that is empty until its
//!   JavaScript runs, or behind a bot check that clears itself in a real
//!   browser after a few seconds ([`read_page`]);
//! - checking a page Chuck built ([`browse`]): load a URL or a local file
//!   at a window size, act on it (click, type, press keys, scroll, wait,
//!   evaluate), and report what breaks web apps — uncaught exceptions,
//!   console errors, failed requests and HTTP errors, with file and line —
//!   plus the visible text and a screenshot.
//!
//! The user's own Chromium-family browser is used (Brave, Chromium, Chrome,
//! Edge, Vivaldi: they all speak the protocol), started with a throwaway
//! profile and nothing that phones home, in its own process group, and
//! killed with that group when the call ends (or Chuck does). Or Camoufox,
//! a Firefox build sites can't tell from a person (see [`crate::camoufox`]).
//! Every request the page makes can be judged first, the same way for both:
//! a page read for research reaches only the public internet, however it
//! redirects or what it loads; a job in an offline folder reaches no
//! network at all.

use crate::{html, public_address, Proxy};
use base64::Engine as _;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

const BRAVE: &[&str] = &["brave", "brave-browser", "brave-browser-stable", "brave-browser-beta", "/opt/brave-bin/brave",
    "/opt/brave.com/brave/brave", "/usr/lib/brave-bin/brave", "/snap/bin/brave",
    "/var/lib/flatpak/exports/bin/com.brave.Browser", "~/.local/share/flatpak/exports/bin/com.brave.Browser"];
const CHROMIUM: &[&str] = &["chromium", "chromium-browser", "/usr/lib/chromium/chromium", "/snap/bin/chromium",
    "/var/lib/flatpak/exports/bin/org.chromium.Chromium", "~/.local/share/flatpak/exports/bin/org.chromium.Chromium",
    "/opt/pw-browsers/chromium"];
const CHROME: &[&str] = &["google-chrome", "google-chrome-stable", "/opt/google/chrome/chrome", "chrome",
    "microsoft-edge", "microsoft-edge-stable", "vivaldi", "vivaldi-stable"];
/// What Settings offers.
pub const ENGINES: &[&str] = &["auto", "camoufox", "brave", "chromium", "chrome"];

fn expand(p: &str) -> PathBuf {
    match p.strip_prefix("~/") {
        Some(rest) => std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default().join(rest),
        None => PathBuf::from(p),
    }
}

fn executable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    p.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

fn first(names: &[&str]) -> Option<PathBuf> {
    names.iter().find_map(|n| {
        let p = expand(n);
        if n.contains('/') {
            return executable(&p).then_some(p);
        }
        std::env::split_paths(&std::env::var_os("PATH")?).map(|d| d.join(n)).find(|p| executable(p))
    })
}

/// The browser to drive: CHROME_BIN / CHUCK_CHROME win, then the preferred
/// one ("auto", "brave", "chromium", "chrome", or a path), then Brave,
/// Chromium, Chrome. Err says what to install.
pub fn find(pref: &str) -> Result<PathBuf, String> {
    for var in ["CHROME_BIN", "CHUCK_CHROME"] {
        if let Some(p) = std::env::var_os(var).map(PathBuf::from).filter(|p| executable(p)) {
            return Ok(p);
        }
    }
    let pref = pref.trim();
    let low = pref.to_ascii_lowercase();
    if pref.contains('/') {
        let p = expand(pref);
        return if executable(&p) { Ok(p) } else { Err(format!("browser not found or not executable: {pref}")) };
    }
    let group = match low.as_str() {
        "brave" => Some(BRAVE),
        "chromium" => Some(CHROMIUM),
        "chrome" => Some(CHROME),
        _ => None,
    };
    if let Some(g) = group {
        return first(g).ok_or_else(|| format!("{} isn't installed (or isn't on PATH): install it, or pick \
            Automatic in Settings › Web", pref[..1].to_uppercase() + &pref[1..]));
    }
    [BRAVE, CHROMIUM, CHROME].iter().find_map(|g| first(g))
        .ok_or_else(|| "no browser found: install Brave or Chromium (pacman -Syu chromium / apt install chromium)".into())
}

/// What a browser is wanted for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Purpose {
    /// Checking a page Chuck built: exact errors with their file and line
    /// (Chromium's DevTools are best at that).
    Check,
    /// Reading a page that a plain fetch couldn't: script-only pages and bot
    /// walls (Camoufox is best at not being taken for a bot).
    Read,
}

/// The browser that runs a page.
#[derive(Clone, Debug, PartialEq)]
pub enum Engine {
    /// Brave, Chromium, Chrome… over the DevTools protocol.
    Chromium(PathBuf),
    Camoufox(crate::camoufox::Install),
}

impl Engine {
    /// "Brave", "Camoufox"…
    pub fn name(&self) -> String {
        match self {
            Engine::Chromium(p) => engine_name(p),
            Engine::Camoufox(_) => "Camoufox".into(),
        }
    }

    /// The name and where it is, for Settings and the doctor.
    pub fn describe(&self) -> String {
        match self {
            Engine::Chromium(p) => format!("{} · {}", engine_name(p), p.display()),
            Engine::Camoufox(i) => format!("Camoufox · {}", i.exe.as_ref().map_or_else(|| format!("via {}", i.python.display()),
                                                                                    |e| e.display().to_string())),
        }
    }
}

/// The browser for `purpose` as the user set it ("auto", "camoufox",
/// "brave", "chromium", "chrome", or a path). "auto" reads blocked pages
/// with Camoufox when it is installed and checks pages with Brave, Chromium
/// or Chrome, each falling back to the other. Err says what to install.
pub fn pick(pref: &str, purpose: Purpose) -> Result<Engine, String> {
    let pref = pref.trim();
    let low = pref.to_ascii_lowercase();
    let named = Path::new(pref).file_name().is_some_and(|n| n.to_string_lossy().to_ascii_lowercase().contains("camoufox"));
    if low == "camoufox" || (pref.contains('/') && named) {
        let exe = pref.contains('/').then(|| expand(pref));
        return crate::camoufox::find(exe).map(Engine::Camoufox);
    }
    if low != "auto" && !low.is_empty() {
        return find(pref).map(Engine::Chromium);
    }
    let fox = || crate::camoufox::find(None).map(Engine::Camoufox);
    let chrome = || find("auto").map(Engine::Chromium);
    match purpose {
        Purpose::Read => fox().or_else(|_| chrome()),
        Purpose::Check => chrome().or_else(|e| fox().map_err(|_| e)),
    }
}

/// "Brave", "Chromium", "Chrome"… from the executable.
pub fn engine_name(exe: &Path) -> String {
    let real = std::fs::canonicalize(exe).unwrap_or_else(|_| exe.to_path_buf());
    let s = format!("{} {}", exe.display(), real.display()).to_ascii_lowercase();
    for (k, v) in [("brave", "Brave"), ("chromium", "Chromium"), ("edge", "Edge"), ("vivaldi", "Vivaldi"),
                   ("chrome", "Chrome")] {
        if s.contains(k) {
            return v.into();
        }
    }
    exe.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "browser".into())
}

// ── a minimal WebSocket client (RFC 6455): enough for the DevTools protocol ──

fn random_u64() -> u64 {
    use std::hash::{BuildHasher, Hasher};
    let mut h = std::collections::hash_map::RandomState::new().build_hasher();
    h.write_u128(Instant::now().elapsed().as_nanos() ^ std::process::id() as u128);
    h.finish()
}

struct Ws {
    sock: TcpStream,
    buf: Vec<u8>,
}

#[derive(Debug)]
enum WsErr {
    Timeout,
    Closed(String),
}

impl Ws {
    fn connect(url: &str, timeout: Duration) -> Result<Ws, String> {
        let rest = url.strip_prefix("ws://").ok_or("only ws:// is spoken to the browser")?;
        let (auth, path) = rest.split_once('/').map(|(a, p)| (a, format!("/{p}"))).unwrap_or((rest, "/".into()));
        let addr = auth.to_socket_addrs_one().ok_or_else(|| format!("bad address {auth}"))?;
        let mut sock = TcpStream::connect_timeout(&addr, timeout).map_err(|e| e.to_string())?;
        sock.set_nodelay(true).ok();
        sock.set_read_timeout(Some(timeout)).ok();
        let key = base64::engine::general_purpose::STANDARD.encode(random_u64().to_le_bytes().repeat(2));
        write!(sock, "GET {path} HTTP/1.1\r\nHost: {auth}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n\
            Sec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n").map_err(|e| e.to_string())?;
        let mut head = Vec::new();
        let mut chunk = [0u8; 4096];
        let at = loop {
            let n = sock.read(&mut chunk).map_err(|e| format!("websocket handshake: {e}"))?;
            if n == 0 {
                return Err("websocket handshake: the browser closed the connection".into());
            }
            head.extend_from_slice(&chunk[..n]);
            if let Some(i) = head.windows(4).position(|w| w == b"\r\n\r\n") {
                break i;
            }
            if head.len() > 65536 {
                return Err("websocket handshake: no end to the answer".into());
            }
        };
        let status = String::from_utf8_lossy(&head[..head.iter().position(|&b| b == b'\r').unwrap_or(at)]).to_string();
        if !status.contains(" 101") {
            return Err(format!("websocket handshake refused: {status}"));
        }
        Ok(Ws { sock, buf: head[at + 4..].to_vec() })
    }

    fn send(&mut self, text: &str) -> Result<(), String> {
        let data = text.as_bytes();
        let n = data.len();
        let mut frame = Vec::with_capacity(n + 14);
        frame.push(0x81); // FIN + text
        if n < 126 {
            frame.push(0x80 | n as u8);
        } else if n < 65536 {
            frame.push(0x80 | 126);
            frame.extend_from_slice(&(n as u16).to_be_bytes());
        } else {
            frame.push(0x80 | 127);
            frame.extend_from_slice(&(n as u64).to_be_bytes());
        }
        let mask = (random_u64() as u32).to_le_bytes();
        frame.extend_from_slice(&mask);
        frame.extend(data.iter().enumerate().map(|(i, b)| b ^ mask[i % 4]));
        self.sock.write_all(&frame).map_err(|e| e.to_string())
    }

    /// `n` bytes, waiting at most until `end`.
    fn take(&mut self, n: usize, end: Instant) -> Result<Vec<u8>, WsErr> {
        let mut chunk = vec![0u8; 65536];
        while self.buf.len() < n {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Err(WsErr::Timeout);
            }
            self.sock.set_read_timeout(Some(left.max(Duration::from_millis(1)))).ok();
            match self.sock.read(&mut chunk) {
                Ok(0) => return Err(WsErr::Closed("the browser closed the connection".into())),
                Ok(k) => self.buf.extend_from_slice(&chunk[..k]),
                Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {
                    return Err(WsErr::Timeout);
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => return Err(WsErr::Closed(e.to_string())),
            }
        }
        Ok(self.buf.drain(..n).collect())
    }

    /// The next whole text message, or Timeout at `end`. A frame half read
    /// when time runs out stays buffered for the next call.
    fn recv(&mut self, end: Instant) -> Result<String, WsErr> {
        let mut parts: Vec<u8> = Vec::new();
        loop {
            // peek the whole frame before consuming any of it
            let need_head = self.frame_len(end)?;
            let frame = self.take(need_head, end)?;
            let (b1, b2) = (frame[0], frame[1]);
            let (fin, op) = (b1 & 0x80 != 0, b1 & 0x0f);
            let mut i = 2;
            let mut n = (b2 & 0x7f) as usize;
            if n == 126 {
                n = u16::from_be_bytes([frame[2], frame[3]]) as usize;
                i = 4;
            } else if n == 127 {
                n = u64::from_be_bytes(frame[2..10].try_into().unwrap()) as usize;
                i = 10;
            }
            let mask = (b2 & 0x80 != 0).then(|| [frame[i], frame[i + 1], frame[i + 2], frame[i + 3]]);
            if mask.is_some() {
                i += 4;
            }
            let mut payload = frame[i..i + n].to_vec();
            if let Some(m) = mask {
                payload.iter_mut().enumerate().for_each(|(k, b)| *b ^= m[k % 4]);
            }
            match op {
                0x8 => return Err(WsErr::Closed("the browser closed the connection".into())),
                0x9 => {
                    let mut pong = vec![0x8a, 0x80 | payload.len().min(125) as u8];
                    let mask = (random_u64() as u32).to_le_bytes();
                    pong.extend_from_slice(&mask);
                    pong.extend(payload.iter().take(125).enumerate().map(|(k, b)| b ^ mask[k % 4]));
                    let _ = self.sock.write_all(&pong);
                }
                0x0..=0x2 => {
                    parts.extend_from_slice(&payload);
                    if fin {
                        return Ok(String::from_utf8_lossy(&parts).into_owned());
                    }
                }
                _ => {}
            }
        }
    }

    /// How many bytes the next frame is, header included (reading only
    /// what that takes, without consuming it).
    fn frame_len(&mut self, end: Instant) -> Result<usize, WsErr> {
        self.fill(2, end)?;
        let (b2, mut head) = (self.buf[1], 2usize);
        let len7 = (b2 & 0x7f) as usize;
        head += match len7 {
            126 => 2,
            127 => 8,
            _ => 0,
        };
        if b2 & 0x80 != 0 {
            head += 4;
        }
        self.fill(head, end)?;
        let n = match len7 {
            126 => u16::from_be_bytes([self.buf[2], self.buf[3]]) as usize,
            127 => u64::from_be_bytes(self.buf[2..10].try_into().unwrap()) as usize,
            n => n,
        };
        if n > 256 << 20 {
            return Err(WsErr::Closed("a message bigger than 256 MB".into()));
        }
        Ok(head + n)
    }

    fn fill(&mut self, n: usize, end: Instant) -> Result<(), WsErr> {
        if self.buf.len() >= n {
            return Ok(());
        }
        let got = self.take(n, end)?;
        // put it back: fill only makes sure it's there
        let mut back = got;
        back.extend_from_slice(&self.buf);
        self.buf = back;
        Ok(())
    }
}

trait OneAddr {
    fn to_socket_addrs_one(&self) -> Option<std::net::SocketAddr>;
}

impl OneAddr for &str {
    fn to_socket_addrs_one(&self) -> Option<std::net::SocketAddr> {
        use std::net::ToSocketAddrs;
        self.to_socket_addrs().ok()?.next()
    }
}

// ── what the page may reach ──────────────────────────────────────────────

/// Which requests a page may make.
#[derive(Clone, Debug, PartialEq)]
pub enum Net {
    /// Anything (checking a page Chuck built, which may talk to a local server).
    Any,
    /// The public internet only (research: a page must not reach the router
    /// or a local service, whatever it redirects to or loads).
    Public(Proxy),
    /// No network at all (a job in a folder sandboxed offline).
    Offline,
}

/// Local files the browser may open (None: any).
#[derive(Clone, Debug, Default)]
pub struct Files {
    pub root: Option<PathBuf>,
    /// Never these, even inside the root (credential folders).
    pub hidden: Vec<PathBuf>,
}

impl Files {
    pub(crate) fn allowed(&self, p: &Path) -> bool {
        let Some(root) = &self.root else { return true };
        let real = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        let root = std::fs::canonicalize(root).unwrap_or_else(|_| root.clone());
        real.starts_with(&root) && !self.hidden.iter().any(|h| real.starts_with(h))
    }
}

/// Decides, request by request, what a page may reach, and keeps what it
/// refused. Both engines ask it.
pub(crate) struct Judge {
    pub net: Net,
    pub files: Files,
    /// An address always allowed: the folder's own file server (Camoufox).
    pub own: Option<String>,
    /// Hosts judged already (name:port → allowed).
    judged: HashMap<String, bool>,
    pub refused: Vec<String>,
}

impl Judge {
    pub fn new(net: Net, files: Files) -> Judge {
        Judge { net, files, own: None, judged: HashMap::new(), refused: Vec::new() }
    }

    /// May the page load `url`? A no is remembered for the report.
    pub fn allow(&mut self, url: &str) -> bool {
        let ok = self.may_reach(url);
        if !ok {
            self.refused.push(html::cut(url, 200).to_string());
        }
        ok
    }

    fn may_reach(&mut self, url: &str) -> bool {
        let lower = url.to_ascii_lowercase();
        if self.own.as_deref().is_some_and(|o| lower.starts_with(o)) {
            return true;
        }
        if lower.starts_with("data:") || lower.starts_with("blob:") || lower.starts_with("about:") {
            return true;
        }
        if lower.starts_with("file://") {
            let path = unpercent(&url[7..]);
            return self.files.allowed(Path::new(path.split(['?', '#']).next().unwrap_or("")));
        }
        let web = ["http://", "https://", "ws://", "wss://"].iter().any(|s| lower.starts_with(s));
        match &self.net {
            Net::Any => true,
            Net::Offline => false,
            Net::Public(proxy) => {
                if !web {
                    return false;
                }
                let host = crate::host_port(url).map(|(h, p)| format!("{h}:{p}")).unwrap_or_default();
                if let Some(v) = self.judged.get(&host) {
                    return *v;
                }
                let http = url.replacen("ws", "http", 1);
                let v = public_address(if lower.starts_with("ws") { &http } else { url }, proxy).is_ok();
                self.judged.insert(host, v);
                v
            }
        }
    }

    /// Why a refused address couldn't be loaded.
    pub fn why(&self) -> &'static str {
        match self.net {
            Net::Offline => "this folder is sandboxed offline",
            Net::Public(_) => "web reads stay on the public internet",
            Net::Any => "it is outside this folder",
        }
    }
}

/// A URL from what the agent wrote: http(s), file:, about: and data: pass
/// through, a bare localhost:port gets http://, anything else is a file
/// (relative to `base`; a folder means its index.html).
pub fn to_url(target: &str, base: Option<&Path>, files: &Files) -> Result<String, String> {
    let t = target.trim().trim_matches(['\'', '"', '`']);
    let lower = t.to_ascii_lowercase();
    if lower.starts_with("file:") {
        let path = unpercent(t.trim_start_matches("file://").trim_start_matches("file:"));
        let path = path.split(['?', '#']).next().unwrap_or("").to_string();
        if !files.allowed(Path::new(&path)) {
            return Err(format!("{path} is outside this folder (its access is restricted)"));
        }
        return Ok(t.to_string());
    }
    static SCHEME: OnceLock<regex::Regex> = OnceLock::new();
    static LOCAL: OnceLock<regex::Regex> = OnceLock::new();
    if SCHEME.get_or_init(|| regex::Regex::new(r"(?i)^[a-z][a-z0-9+.-]*://").unwrap()).is_match(t)
        || lower.starts_with("about:") || lower.starts_with("data:")
    {
        return Ok(t.to_string());
    }
    if LOCAL.get_or_init(|| regex::Regex::new(r"^(localhost|127\.0\.0\.1|0\.0\.0\.0|\[::1\])(:\d+)?(/.*)?$").unwrap()).is_match(t) {
        return Ok(format!("http://{t}"));
    }
    if t.is_empty() {
        return Err("give a URL or a file path".into());
    }
    let mut p = expand(t);
    if p.is_relative() {
        if let Some(b) = base {
            p = b.join(p);
        }
    }
    if p.is_dir() {
        p = p.join("index.html");
    }
    if !p.is_file() {
        return Err(format!("no such file: {t}"));
    }
    if !files.allowed(&p) {
        return Err(format!("{t} is outside this folder (its access is restricted)"));
    }
    let abs = std::fs::canonicalize(&p).unwrap_or(p);
    Ok(format!("file://{}", abs.display().to_string().split('/').map(crate::enc).collect::<Vec<_>>().join("/")))
}

/// %XX decoded (a path: `+` stays a plus).
pub(crate) fn unpercent(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() && s.is_char_boundary(i + 1) && s.is_char_boundary(i + 3) {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

// ── the browser process and one page in it ──────────────────────────────

struct Browser {
    child: Child,
    profile: PathBuf,
    /// The profile stays (its sign-ins with it), and this holds it for this browser.
    kept: Option<std::fs::File>,
    _guard: chuck_tools::Service,
}

impl Drop for Browser {
    fn drop(&mut self) {
        unsafe {
            libc::killpg(self.child.id() as i32, libc::SIGKILL);
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
        if self.kept.is_none() {
            let _ = std::fs::remove_dir_all(&self.profile);
        }
    }
}

/// The kept profile, for one browser at a time (None: another job has it).
fn hold(dir: &Path) -> Option<std::fs::File> {
    use std::os::fd::AsRawFd;
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(dir).ok()?;
    let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    let f = std::fs::File::options().create(true).truncate(false).write(true).open(dir.join("chuck.lock")).ok()?;
    if unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        return None;
    }
    // a browser that was killed leaves its own lock behind
    for l in ["SingletonLock", "SingletonSocket", "SingletonCookie"] {
        let _ = std::fs::remove_file(dir.join(l));
    }
    Some(f)
}

fn launch(exe: &Path, proxy: Option<&Proxy>, file_access: bool, startup: Duration, keep: Option<&Path>, show: bool) -> Result<(Browser, String), String> {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let kept = keep.and_then(|d| hold(d).map(|f| (d.to_path_buf(), f)));
    let (profile, kept) = match kept {
        Some((d, f)) => (d, Some(f)),
        None => (std::env::temp_dir().join(format!("chuck-browse-{}-{}-{:x}", std::process::id(), N.fetch_add(1, Ordering::SeqCst),
                                                   random_u64() as u32)), None),
    };
    std::fs::create_dir_all(&profile).map_err(|e| e.to_string())?;
    let mut args: Vec<String> = if show { vec!["--window-size=1280,900"] } else { vec!["--headless=new", "--disable-gpu", "--hide-scrollbars", "--mute-audio"] }
        .into_iter().map(String::from).collect();
    args.extend(["--remote-debugging-port=0", "--no-first-run", "--no-default-browser-check", "--disable-background-timer-throttling",
        "--disable-renderer-backgrounding", "--disable-backgrounding-occluded-windows",
        // no phoning home: component updates, metrics, safe-browsing pings
        "--disable-background-networking", "--disable-component-update", "--disable-sync", "--disable-default-apps",
        "--disable-domain-reliability", "--disable-client-side-phishing-detection", "--metrics-recording-only",
        "--no-pings", "--disable-breakpad", "--password-store=basic", "--use-mock-keychain",
        "--disable-features=Translate,MediaRouter,OptimizationHints"]
        .iter().map(|s| s.to_string()));
    args.push(format!("--user-data-dir={}", profile.display()));
    if file_access {
        args.push("--allow-file-access-from-files".into()); // a local page's own assets
    }
    match proxy {
        Some(Proxy::None) => args.push("--no-proxy-server".into()),
        Some(Proxy::Url(u)) => args.push(format!("--proxy-server={u}")),
        _ => {}
    }
    if unsafe { libc::geteuid() } == 0 {
        args.push("--no-sandbox".into()); // Chromium refuses to run as root otherwise
    }
    args.push("about:blank".into());
    let mut c = Command::new(exe);
    chuck_tools::tag(&mut c);
    c.args(&args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped());
    unsafe {
        c.pre_exec(|| {
            libc::setsid();
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            Ok(())
        });
    }
    let mut child = c.spawn().map_err(|e| {
        if kept.is_none() {
            let _ = std::fs::remove_dir_all(&profile);
        }
        format!("couldn't start {}: {e}", exe.display())
    })?;
    let guard = chuck_tools::Service::register(child.id() as i32);
    let err = child.stderr.take();
    let browser = Browser { child, profile, kept, _guard: guard };
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::Builder::new().name("browser-log".into()).spawn(move || {
        let Some(err) = err else { return };
        let mut tx = Some(tx);
        // keep reading its log to the end: a full stderr pipe would freeze the browser
        for line in BufReader::new(err).lines() {
            let Ok(line) = line else { break };
            if let Some(i) = line.find("DevTools listening on ") {
                if let Some(t) = tx.take() {
                    let _ = t.send(line[i + 22..].trim().to_string());
                }
            }
        }
    }).map_err(|e| e.to_string())?;
    match rx.recv_timeout(startup) {
        Ok(ws) if ws.starts_with("ws://") => Ok((browser, ws)),
        Ok(other) => Err(format!("the browser answered with an odd address: {other}")),
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Err("the browser exited at start".into()),
        Err(_) => Err(format!("the browser didn't start within {}s", startup.as_secs())),
    }
}

/// One page target. `call` returns a result; events pile up in `events`.
struct Page {
    ws: Ws,
    next: u64,
    events: Vec<Value>,
    judge: Judge,
    stop: Option<Arc<AtomicBool>>,
    /// Nothing runs past this.
    deadline: Instant,
    /// The top frame (from the first navigation).
    frame: Option<String>,
    /// What the page's own questions ("Leave this page?") are answered, and those it asked.
    answer: (bool, String),
    asked: Vec<String>,
}

fn stopped(stop: &Option<Arc<AtomicBool>>) -> bool {
    stop.as_ref().is_some_and(|s| s.load(Ordering::SeqCst))
}

impl Page {
    /// Handle one message: an answer to `want` comes back; events are kept
    /// (and paused requests decided at once).
    fn handle(&mut self, msg: Value, want: Option<u64>) -> Result<Option<Value>, String> {
        if let (Some(w), Some(id)) = (want, msg.get("id").and_then(Value::as_u64)) {
            if id == w {
                if let Some(e) = msg.get("error") {
                    return Err(e.get("message").and_then(Value::as_str).unwrap_or("error").to_string());
                }
                return Ok(Some(msg.get("result").cloned().unwrap_or(json!({}))));
            }
            return Ok(None);
        }
        match msg.get("method").and_then(Value::as_str) {
            Some("Fetch.requestPaused") => self.decide(&msg["params"])?,
            // unanswered, a dialog stops the page for good
            Some("Page.javascriptDialogOpening") => {
                let p = &msg["params"];
                let what = p.get("type").and_then(Value::as_str).unwrap_or("alert");
                let (yes, text) = if what == "alert" { (true, String::new()) } else { self.answer.clone() };
                self.asked.push(format!("{what} \"{}\" → {}", html::cut(p.get("message").and_then(Value::as_str).unwrap_or(""), 200),
                                        if !yes { "Cancel" } else { "OK" }));
                let n = self.next_id();
                self.ws.send(&json!({"id": n, "method": "Page.handleJavaScriptDialog", "params": {"accept": yes, "promptText": text}}).to_string())?;
            }
            Some(_) => self.events.push(msg),
            None => {}
        }
        Ok(None)
    }

    fn decide(&mut self, p: &Value) -> Result<(), String> {
        let id = p.get("requestId").and_then(Value::as_str).unwrap_or("").to_string();
        let url = p.pointer("/request/url").and_then(Value::as_str).unwrap_or("").to_string();
        let ok = self.judge.allow(&url);
        let n = self.next_id();
        let msg = if ok {
            json!({"id": n, "method": "Fetch.continueRequest", "params": {"requestId": id}})
        } else {
            json!({"id": n, "method": "Fetch.failRequest", "params": {"requestId": id, "errorReason": "AccessDenied"}})
        };
        self.ws.send(&msg.to_string())
    }

    fn next_id(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    fn call(&mut self, method: &str, params: Value, timeout: Duration) -> Result<Value, String> {
        let id = self.next_id();
        self.ws.send(&json!({"id": id, "method": method, "params": params}).to_string())?;
        let end = (Instant::now() + timeout).min(self.deadline);
        loop {
            if stopped(&self.stop) {
                return Err("stopped".into());
            }
            let slice = (Instant::now() + Duration::from_millis(250)).min(end);
            match self.ws.recv(slice) {
                Ok(text) => {
                    let Ok(msg) = serde_json::from_str::<Value>(&text) else { continue };
                    if let Some(r) = self.handle(msg, Some(id)).map_err(|e| format!("{method}: {e}"))? {
                        return Ok(r);
                    }
                }
                Err(WsErr::Timeout) if Instant::now() < end => {}
                Err(WsErr::Timeout) => return Err(format!("{method} timed out")),
                Err(WsErr::Closed(e)) => return Err(e),
            }
        }
    }

    /// Collect events for a while (the page settling, timers firing).
    fn pump(&mut self, d: Duration) -> Result<(), String> {
        let end = (Instant::now() + d).min(self.deadline);
        while Instant::now() < end {
            if stopped(&self.stop) {
                return Err("stopped".into());
            }
            let slice = (Instant::now() + Duration::from_millis(250)).min(end);
            match self.ws.recv(slice) {
                Ok(text) => {
                    if let Ok(msg) = serde_json::from_str::<Value>(&text) {
                        self.handle(msg, None)?;
                    }
                }
                Err(WsErr::Timeout) => {}
                Err(WsErr::Closed(e)) => return Err(e),
            }
        }
        Ok(())
    }

    fn wait_for(&mut self, method: &str, d: Duration) -> Result<bool, String> {
        let start = self.events.len();
        let end = Instant::now() + d;
        loop {
            if self.events[start..].iter().any(|e| e.get("method").and_then(Value::as_str) == Some(method)) {
                return Ok(true);
            }
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() || Instant::now() >= self.deadline {
                return Ok(false);
            }
            self.pump(left.min(Duration::from_millis(200)))?;
        }
    }

    fn evaluate(&mut self, expr: &str) -> Result<Value, String> {
        let r = self.call("Runtime.evaluate", json!({"expression": expr, "returnByValue": true, "awaitPromise": true,
                                                       "userGesture": true}), Duration::from_secs(15))?;
        if let Some(d) = r.get("exceptionDetails") {
            let msg = d.pointer("/exception/description").and_then(Value::as_str)
                .or_else(|| d.pointer("/exception/value").and_then(Value::as_str)).or_else(|| d.get("text").and_then(Value::as_str)).unwrap_or("error");
            return Err(msg.lines().next().unwrap_or("error").to_string());
        }
        Ok(r.pointer("/result/value").cloned().unwrap_or(Value::Null))
    }

    fn navigate(&mut self, url: &str) -> Result<(), String> {
        let r = self.call("Page.navigate", json!({"url": url}), Duration::from_secs(30))?;
        if self.frame.is_none() {
            self.frame = r.get("frameId").and_then(Value::as_str).map(String::from);
        }
        if let Some(e) = r.get("errorText").and_then(Value::as_str) {
            if e == "net::ERR_ACCESS_DENIED" || e == "net::ERR_BLOCKED_BY_CLIENT" {
                return Err(format!("{url} may not be reached from here ({})", self.judge.why()));
            }
            return Err(format!("couldn't load {url}: {e}"));
        }
        self.wait_for("Page.loadEventFired", Duration::from_secs(20))?;
        Ok(())
    }
}

/// The page target of a freshly started browser.
fn open_page(browser_ws: &str) -> Result<String, String> {
    let rest = browser_ws.strip_prefix("ws://").ok_or("bad browser address")?;
    let auth = rest.split('/').next().unwrap_or("");
    let mut ws = Ws::connect(browser_ws, Duration::from_secs(10))?;
    for i in 0..50u64 {
        ws.send(&json!({"id": i + 1, "method": "Target.getTargets"}).to_string())?;
        let end = Instant::now() + Duration::from_secs(5);
        loop {
            let text = match ws.recv(end) {
                Ok(t) => t,
                Err(WsErr::Timeout) => break,
                Err(WsErr::Closed(e)) => return Err(e),
            };
            let Ok(v) = serde_json::from_str::<Value>(&text) else { continue };
            if v.get("id").and_then(Value::as_u64) != Some(i + 1) {
                continue;
            }
            if let Some(t) = v.pointer("/result/targetInfos").and_then(Value::as_array)
                .and_then(|ts| ts.iter().find(|t| t.get("type").and_then(Value::as_str) == Some("page")))
            {
                let id = t.get("targetId").and_then(Value::as_str).unwrap_or("");
                return Ok(format!("ws://{auth}/devtools/page/{id}"));
            }
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err("no page in the browser".into())
}

// ── keys and clicks ──────────────────────────────────────────────────────

fn key_of(name: &str) -> Result<(String, String, u32), String> {
    let k = match name.to_ascii_lowercase().as_str() {
        "enter" | "return" => ("Enter", "Enter", 13),
        "tab" => ("Tab", "Tab", 9),
        "escape" | "esc" => ("Escape", "Escape", 27),
        "space" => (" ", "Space", 32),
        "backspace" => ("Backspace", "Backspace", 8),
        "delete" | "del" => ("Delete", "Delete", 46),
        "arrowleft" | "left" => ("ArrowLeft", "ArrowLeft", 37),
        "arrowup" | "up" => ("ArrowUp", "ArrowUp", 38),
        "arrowright" | "right" => ("ArrowRight", "ArrowRight", 39),
        "arrowdown" | "down" => ("ArrowDown", "ArrowDown", 40),
        "home" => ("Home", "Home", 36),
        "end" => ("End", "End", 35),
        "pageup" => ("PageUp", "PageUp", 33),
        "pagedown" => ("PageDown", "PageDown", 34),
        _ => {
            let mut cs = name.chars();
            let (Some(ch), None) = (cs.next(), cs.next()) else {
                return Err(format!("unknown key `{name}` (Enter, Tab, Escape, Space, Backspace, Delete, arrows, \
                    Home, End, PageUp, PageDown, or one character)"));
            };
            let code = if ch.is_ascii_alphabetic() { format!("Key{}", ch.to_ascii_uppercase()) } else if ch.is_ascii_digit() {
                format!("Digit{ch}") } else { String::new() };
            return Ok((ch.to_string(), code, ch.to_ascii_uppercase() as u32));
        }
    };
    Ok((k.0.to_string(), k.1.to_string(), k.2))
}

fn press(page: &mut Page, name: &str) -> Result<(), String> {
    let (key, code, vk) = key_of(name)?;
    let base = json!({"key": key, "code": code, "windowsVirtualKeyCode": vk, "nativeVirtualKeyCode": vk});
    let text = if key.chars().count() == 1 { key.clone() } else if key == "Enter" { "\r".into() } else { String::new() };
    let mut down = base.clone();
    if text.is_empty() {
        down["type"] = json!("rawKeyDown");
    } else {
        down["type"] = json!("keyDown");
        down["text"] = json!(text);
    }
    page.call("Input.dispatchKeyEvent", down, Duration::from_secs(10))?;
    let mut up = base;
    up["type"] = json!("keyUp");
    page.call("Input.dispatchKeyEvent", up, Duration::from_secs(10))?;
    Ok(())
}

/// A call of `page.js`: what it returns, or why it can't.
fn js(page: &mut Page, call: &str) -> Result<Value, String> {
    page.evaluate(&format!("{}.{call}", include_str!("page.js").trim())).map_err(|e| e.trim_start_matches("Uncaught ").to_string())
}

fn lit(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_default()
}

/// "5 some text", "#id some text", "Email address = some text" -> (which, the text)
fn which(arg: &str) -> Result<(&str, &str), String> {
    arg.split_once(" = ").filter(|(w, _)| !w.starts_with(|c: char| c.is_ascii_digit()) || w.trim().parse::<u32>().is_ok())
        .or_else(|| arg.split_once(char::is_whitespace)).map(|(w, t)| (w.trim(), t.trim())).filter(|(w, _)| !w.is_empty())
        .ok_or_else(|| "say which field and what goes in it: `fill 5 some text`".to_string())
}

fn click(page: &mut Page, target: &str) -> Result<(), String> {
    static XY: OnceLock<regex::Regex> = OnceLock::new();
    let point = XY.get_or_init(|| regex::Regex::new(r"^\s*(\d+)\s*[, ]\s*(\d+)\s*$").unwrap()).captures(target);
    let named = point.is_none();
    let (x, y) = if let Some(c) = point {
        (c[1].parse::<f64>().unwrap_or(0.0), c[2].parse::<f64>().unwrap_or(0.0))
    } else {
        let b = js(page, &format!("place({})", lit(target)))?;
        // something lies over it (a cookie banner): pressed all the same
        if b.get(2).and_then(Value::as_bool) == Some(false) {
            return js(page, &format!("press({})", lit(target))).map(|_| ());
        }
        (b[0].as_f64().unwrap_or(0.0), b[1].as_f64().unwrap_or(0.0))
    };
    for t in ["mouseMoved", "mousePressed", "mouseReleased"] {
        page.call("Input.dispatchMouseEvent", json!({"type": t, "x": x, "y": y, "button": "left", "clickCount": 1}),
                  Duration::from_secs(10))?;
    }
    if named {
        // (a page that has gone somewhere since got it)
        let _ = js(page, &format!("missed({})", lit(target)));
    }
    Ok(())
}

// ── what the page said ──────────────────────────────────────────────────

fn src(d: &Value) -> String {
    let url = d.get("url").and_then(Value::as_str).unwrap_or("");
    let path = url.split(['?', '#']).next().unwrap_or("");
    // a script inline in the page is reported at the page's own address
    let name = match path.rsplit('/').next().unwrap_or("") {
        "" if !path.is_empty() => "the page",
        n => n,
    };
    match (name.is_empty(), d.get("lineNumber").and_then(Value::as_i64)) {
        (true, _) => String::new(),
        (false, Some(l)) => format!(" ({name}:{})", l + 1),
        (false, None) => format!(" ({name})"),
    }
}

fn arg_text(a: &Value) -> String {
    match a.get("value") {
        Some(Value::String(s)) => s.clone(),
        Some(v) => v.to_string(),
        None => a.get("description").and_then(Value::as_str).map(String::from)
            .unwrap_or_else(|| a.get("type").and_then(Value::as_str).unwrap_or("").to_string()),
    }
}

pub(crate) fn dedup(v: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    v.into_iter().filter(|x| seen.insert(x.clone())).collect()
}

/// (errors, warnings, logs, failed requests) from the page's events.
fn collect(events: &[Value]) -> (Vec<String>, Vec<String>, Vec<String>, Vec<String>) {
    let (mut errors, mut warnings, mut logs, mut failed) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut urls: HashMap<String, String> = HashMap::new();
    for e in events {
        let p = &e["params"];
        match e.get("method").and_then(Value::as_str).unwrap_or("") {
            "Runtime.consoleAPICalled" => {
                let text = p.get("args").and_then(Value::as_array).map(|a| a.iter().map(arg_text).collect::<Vec<_>>().join(" "))
                    .unwrap_or_default();
                let at = p.pointer("/stackTrace/callFrames/0").map(src).unwrap_or_default();
                match p.get("type").and_then(Value::as_str).unwrap_or("") {
                    "error" | "assert" => errors.push(format!("console.error: {text}{at}")),
                    "warning" => warnings.push(format!("console.warn: {text}{at}")),
                    _ => logs.push(text),
                }
            }
            "Runtime.exceptionThrown" => {
                let d = &p["exceptionDetails"];
                let desc = d.pointer("/exception/description").and_then(Value::as_str)
                    .or_else(|| d.get("text").and_then(Value::as_str)).unwrap_or("");
                errors.push(format!("Uncaught {}{}", desc.lines().next().unwrap_or("").replace("Uncaught ", ""), src(d)));
            }
            "Log.entryAdded" => {
                let en = &p["entry"];
                let source = en.get("source").and_then(Value::as_str).unwrap_or("browser");
                // network errors are reported once, under failed requests
                if en.get("level").and_then(Value::as_str) == Some("error") && !matches!(source, "javascript" | "network") {
                    let url = en.get("url").and_then(Value::as_str).map(|u| format!(" ({u})")).unwrap_or_default();
                    errors.push(format!("{source}: {}{url}", en.get("text").and_then(Value::as_str).unwrap_or("")));
                }
            }
            "Network.requestWillBeSent" => {
                if let (Some(id), Some(u)) = (p.get("requestId").and_then(Value::as_str), p.pointer("/request/url").and_then(Value::as_str)) {
                    urls.insert(id.into(), u.into());
                }
            }
            "Network.loadingFailed" if p.get("canceled").and_then(Value::as_bool) != Some(true) => {
                let id = p.get("requestId").and_then(Value::as_str).unwrap_or("");
                failed.push(format!("{}: {}", urls.get(id).map(String::as_str).unwrap_or("?"),
                                    p.get("errorText").and_then(Value::as_str).unwrap_or("failed")));
            }
            "Network.responseReceived" => {
                let r = &p["response"];
                let st = r.get("status").and_then(Value::as_i64).unwrap_or(0);
                let url = r.get("url").and_then(Value::as_str).unwrap_or("?");
                // the browser asks for a favicon by itself: not the page's failure
                if st >= 400 && !url.split(['?', '#']).next().unwrap_or("").ends_with("/favicon.ico") {
                    failed.push(format!("{url}: HTTP {st}"));
                }
            }
            _ => {}
        }
    }
    (dedup(errors), dedup(warnings), logs, dedup(failed))
}

// ── bot walls ────────────────────────────────────────────────────────────

/// A bot check's words ("Just a moment…", "Checking your browser"); the same
/// pattern is handed to the Camoufox bridge (Python reads it alike).
pub(crate) const CHALLENGE: &str = "(?i)just a moment\\.\\.\\.|checking (?:if the site connection is secure|your browser)\
    |attention required! \\| cloudflare|cf-browser-verification|challenge-platform\
    |enable javascript and cookies to continue|please enable js and disable any ad blocker|captcha-delivery|px-captcha\
    |verify (?:that )?you(?: a|')re (?:a )?human|are you a (?:robot|human)|robot or human|client challenge|a required part of this site couldn.t load\
    |pardon our interruption|human verification|access to this page has been denied|vercel security checkpoint|making sure you're not a bot\
    |performing security verification|unusual traffic from your computer|ddos-guard|enter the characters you see below|bot verification";

/// Longer than this, a page that says such words is one about them.
const WALL_MOST: usize = 2500;

pub fn challenged(text: &str) -> bool {
    static RX: OnceLock<regex::Regex> = OnceLock::new();
    RX.get_or_init(|| regex::Regex::new(CHALLENGE).unwrap()).is_match(text)
}

pub(crate) const CHALLENGE_PROBE: &str = "(t => t.length > 2500 ? '' : document.title + '\\n' + t)(document.body ? document.body.innerText : '')";
/// The readable part: an <article> or <main> when the page has one.
pub const READER_JS: &str = r#"(() => {
    const at = document.querySelector('article') || document.querySelector('main') || document.querySelector('[role=main]') || document.body;
    if (!at) return '';
    const more = {dates: [], links: []};
    for (const m of document.querySelectorAll('meta[content]')) {
        const name = m.getAttribute('property') || m.getAttribute('name') || m.getAttribute('itemprop') || '';
        if (/date|time|publi|modif|revis|created|issued/i.test(name)) more.dates.push([name, m.content.slice(0, 60)]);
    }
    for (const s of document.querySelectorAll('script[type="application/ld+json"]'))
        for (const m of s.textContent.matchAll(/"(datePublished|dateModified)"\s*:\s*"([^"]{4,40})"/g)) more.dates.push([m[1], m[2]]);
    const times = [...document.querySelectorAll('time[datetime]')].map(t => t.getAttribute('datetime'));
    // (a list of things has a day for each: none of them is the page's own)
    if (!more.dates.length && times.length && (times.length < 3 || new Set(times.map(t => t.slice(0, 10))).size < 2)) more.dates.push(['date', times[0]]);
    for (const a of at.querySelectorAll('a[href]')) {
        if (more.links.length >= 120) break;
        if (!a.closest('nav, footer')) more.links.push([a.innerText.replace(/\s+/g, ' ').trim().slice(0, 200), a.href.slice(0, 500)]);
    }
    return '\u0002' + JSON.stringify(more).replace(/\u0002/g, '') + '\u0002' + at.innerText;
})()"#;

/// A page as [`READER_JS`] read it.
pub struct Reading {
    pub report: Report,
    /// Still behind a bot check.
    pub blocked: bool,
    /// `written 2026-12-18, 4 days ago`, if it says.
    pub when: Option<String>,
    pub links: Vec<(String, String)>,
}

// ── the calls ────────────────────────────────────────────────────────────

/// How to run one browse.
#[derive(Clone, Debug)]
pub struct Options {
    /// The browser (from [`pick`]).
    pub engine: Engine,
    pub size: (u32, u32),
    /// Relative file paths are read from here.
    pub base: Option<PathBuf>,
    pub files: Files,
    pub net: Net,
    /// The browser's proxy (None: the system's).
    pub proxy: Option<Proxy>,
    pub screenshot: bool,
    /// After load, before the actions.
    pub settle: Duration,
    /// The whole call, start to report.
    pub timeout: Duration,
    /// What "the text" is (default: the whole body).
    pub text_js: Option<String>,
    pub stop: Option<Arc<AtomicBool>>,
    /// A profile that stays: what was signed in to is still, next time.
    pub keep: Option<PathBuf>,
    /// On the desktop, where the user sees it.
    pub show: bool,
    /// Where what the page downloads goes (None: nothing downloads).
    pub downloads: Option<PathBuf>,
    /// How much can be clicked, listed (0: not).
    pub elements: usize,
}

/// What an action needs that isn't the browser's to decide.
pub enum Want<'a> {
    /// A file here, to give to the page at this address.
    Give(&'a str, &'a str),
    /// A file here, to write.
    Write(&'a str),
    /// The key of this name, to type into the page at this address (None: there's no such key, it's just text).
    Key(&'a str, &'a str),
}

/// Answers a [`Want`]: the path or the key, nothing, or why not.
pub type Asked<'a> = &'a mut dyn FnMut(Want) -> Result<Option<String>, String>;

impl Options {
    pub fn new(engine: Engine) -> Options {
        Options { engine, size: (1280, 800), base: None, files: Files::default(), net: Net::Any, proxy: None, screenshot: true,
                  settle: Duration::from_millis(600), timeout: Duration::from_secs(60), text_js: None, stop: None,
                  keep: None, show: false, downloads: None, elements: 0 }
    }
}

/// What the browser saw.
#[derive(Clone, Debug, Default)]
pub struct Report {
    pub url: String,
    /// Where it ended up (after redirects and goto).
    pub final_url: String,
    pub title: String,
    pub text: String,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub logs: Vec<String>,
    pub failed: Vec<String>,
    /// Requests the page wasn't allowed to make.
    pub refused: Vec<String>,
    /// Each action, and how it went.
    pub steps: Vec<String>,
    /// PNG.
    pub shot: Option<Vec<u8>>,
    /// The page at each `look` among the actions.
    pub looks: Vec<Vec<u8>>,
    /// The HTTP status the page itself last came with (None: a file, or no answer).
    pub status: Option<u16>,
    pub ms: u64,
    pub size: (u32, u32),
    pub engine: String,
    /// What can be clicked or typed into, numbered ("[3] button "Sign in""), and how many there are in all.
    pub elements: Vec<String>,
    pub all_elements: usize,
    /// Files the page downloaded, and files written of it.
    pub downloaded: Vec<PathBuf>,
    pub wrote: Vec<PathBuf>,
    /// It has the sign-ins of before.
    pub kept: bool,
}

/// Looks taken in the middle of one call's actions.
const MAX_LOOKS: usize = 4;

/// The largest side a screenshot is taken at (a model reads no more).
pub(crate) const SHOT_MAX: f64 = 1568.0;

/// "1024x768" as a window size, within reason.
pub(crate) fn window_size(arg: &str) -> Option<(u32, u32)> {
    static WH: OnceLock<regex::Regex> = OnceLock::new();
    let c = WH.get_or_init(|| regex::Regex::new(r"^(\d{2,5})\s*[x×]\s*(\d{2,5})$").unwrap()).captures(arg.trim())?;
    Some((c[1].parse::<u32>().ok()?.clamp(200, 3840), c[2].parse::<u32>().ok()?.clamp(200, 2400)))
}

/// Load `target`, run `actions`, report. Err: no browser, it didn't start,
/// or the target can't be opened at all; an action failing is part of the
/// report.
pub fn browse(target: &str, actions: &[String], o: &Options) -> Result<Report, String> {
    match &o.engine {
        Engine::Chromium(_) => Session::start(o)?.turn(Some(target), actions, o, &mut |_| Err("files can't be used here".into())),
        Engine::Camoufox(install) => crate::camoufox::browse(target, actions, o, install),
    }
}

/// A page of this computer as a PDF.
pub fn print(html: &Path, pdf: &Path, files: Files, offline: bool) -> Result<(), String> {
    let mut o = Options::new(Engine::Chromium(find("auto")?));
    o.files = files;
    o.net = if offline { Net::Offline } else { Net::Any };
    o.settle = Duration::from_millis(150);
    o.screenshot = false;
    let r = Session::start(&o)?.turn(html.to_str(), &["pdf".to_string()], &o, &mut |w| match w {
        Want::Write(_) => Ok(Some(pdf.display().to_string())),
        _ => Err("only a PDF is made here".into()),
    })?;
    if r.wrote.is_empty() { Err(r.steps.join("; ")) } else { Ok(()) }
}

/// A browser that stays open, and the page it's on.
pub struct Session {
    page: Page,
    size: (u32, u32),
    exe: PathBuf,
    /// What a new page is told once: how to behave in here.
    shown: bool,
    kept: bool,
    downloads: Option<PathBuf>,
    // (last: the page's connection closes before the browser is ended)
    browser: Browser,
}

impl Drop for Session {
    fn drop(&mut self) {
        if self.kept {
            // told to close, it writes its sign-ins down; killed, it might not
            self.page.deadline = Instant::now() + Duration::from_secs(3);
            self.page.stop = None;
            let _ = self.page.call("Browser.close", json!({}), Duration::from_secs(1));
            let end = Instant::now() + Duration::from_secs(3);
            while Instant::now() < end && matches!(self.browser.child.try_wait(), Ok(None)) {
                std::thread::sleep(Duration::from_millis(30));
            }
        }
    }
}

const SHORT: Duration = Duration::from_secs(10);

/// Links and scripts that open a new tab open it here: there is one page.
const ONE_TAB: &str = "(show => { document.addEventListener('click', e => { const a = e.composedPath().find(x => x.tagName === 'A' || x.tagName === 'AREA'); \
    if (a && a.target && a.target !== '_self') a.target = '_self'; }, true); \
    document.addEventListener('submit', e => { if (e.target && e.target.target) e.target.target = '_self'; }, true); \
    if (!show) window.open = u => { if (u) location.href = u; return window; }; })";

fn metrics(w: u32, h: u32, scale: f64) -> Value {
    json!({"width": w, "height": h, "deviceScaleFactor": scale, "mobile": false})
}

impl Session {
    /// The browser, started, on an empty page.
    pub fn start(o: &Options) -> Result<Session, String> {
        let Engine::Chromium(exe) = &o.engine else { return Err("only Chrome, Chromium or Brave can stay open".into()) };
        if o.show && std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
            return Err("there is no desktop here to show it on".into());
        }
        let (browser, bws) = launch(exe, o.proxy.as_ref(), o.files.root.is_none(), Duration::from_secs(20), o.keep.as_deref(), o.show)?;
        let ws = Ws::connect(&open_page(&bws)?, Duration::from_secs(10))?;
        let mut page = Page { ws, next: 0, events: Vec::new(), judge: Judge::new(o.net.clone(), o.files.clone()),
                              stop: o.stop.clone(), deadline: Instant::now() + Duration::from_secs(60), frame: None,
                              answer: (true, String::new()), asked: Vec::new() };
        for d in ["Runtime", "Log", "Page", "Network"] {
            page.call(&format!("{d}.enable"), json!({}), SHORT)?;
        }
        if o.net != Net::Any || o.files.root.is_some() {
            page.call("Fetch.enable", json!({"patterns": [{"urlPattern": "*"}]}), SHORT)?;
        }
        // downloads go where they're wanted, or nowhere: never to the user's disk behind their back
        let down = match &o.downloads {
            Some(d) => json!({"behavior": "allow", "downloadPath": d.display().to_string()}),
            None => json!({"behavior": "deny"}),
        };
        if let Some(d) = &o.downloads {
            let _ = std::fs::create_dir_all(d);
        }
        let _ = page.call("Browser.setDownloadBehavior", down, SHORT);
        // headless Chrome announces itself as "HeadlessChrome" and some sites refuse that outright
        if let Ok(v) = page.call("Browser.getVersion", json!({}), SHORT) {
            if let Some(ua) = v.get("userAgent").and_then(Value::as_str).filter(|u| u.contains("Headless")) {
                let _ = page.call("Network.setUserAgentOverride", json!({"userAgent": ua.replace("HeadlessChrome", "Chrome"),
                                                                         "acceptLanguage": "en-US,en;q=0.9"}), SHORT);
            }
        }
        if o.elements > 0 {
            let _ = page.call("Page.addScriptToEvaluateOnNewDocument", json!({"source": format!("{ONE_TAB}({})", o.show)}), SHORT);
        }
        if !o.show {
            page.call("Emulation.setDeviceMetricsOverride", metrics(o.size.0, o.size.1, 1.0), SHORT)?;
        }
        let kept = browser.kept.is_some();
        Ok(Session { page, size: o.size, exe: exe.clone(), shown: o.show, kept, downloads: o.downloads.clone(), browser })
    }

    pub fn shown(&self) -> bool {
        self.shown
    }

    /// Has the browser ended (crashed, or the user closed it)?
    pub fn gone(&mut self) -> bool {
        !matches!(self.browser.child.try_wait(), Ok(None)) || self.address().is_none()
    }

    /// Where the page is now.
    pub fn address(&mut self) -> Option<String> {
        self.page.deadline = Instant::now() + Duration::from_secs(3);
        self.page.stop = None;
        self.page.evaluate("location.href").ok().and_then(|v| v.as_str().map(String::from))
    }

    /// Was it started to keep its sign-ins?
    pub fn kept(&self) -> bool {
        self.kept
    }

    /// Go to `target` (None: stay on the page it's on), run `actions`, report.
    pub fn turn(&mut self, target: Option<&str>, actions: &[String], o: &Options, asked: Asked) -> Result<Report, String> {
        let t0 = Instant::now();
        let url = target.map(|t| to_url(t, o.base.as_deref(), &o.files)).transpose()?;
        let deadline = t0 + o.timeout;
        let page = &mut self.page;
        (page.deadline, page.stop) = (deadline + Duration::from_secs(20), o.stop.clone());
        // what happened while nobody looked is the last turn's story
        let end = Instant::now() + Duration::from_secs(3);
        while Instant::now() < end {
            let n = page.events.len();
            page.pump(Duration::from_millis(5))?;
            if page.events.len() == n {
                break;
            }
        }
        page.events.clear();
        page.asked.clear();
        page.judge.refused.clear();
        page.answer = (true, String::new());
        let before = files_in(self.downloads.as_deref());
        if target.is_some() && o.size != self.size && !self.shown {
            self.size = o.size;
            page.call("Emulation.setDeviceMetricsOverride", metrics(o.size.0, o.size.1, 1.0), SHORT)?;
        }
        if let Some(u) = &url {
            // a page being worked on is never shown from yesterday's cache
            let own = json!(local(u));
            let _ = page.call("Network.setCacheDisabled", json!({"cacheDisabled": own}), SHORT);
            let _ = page.call("Network.setBypassServiceWorker", json!({"bypass": own}), SHORT);
            page.navigate(u)?;
        }
        page.pump(if url.is_some() { o.settle } else { Duration::from_millis(100) })?;
        let (mut steps, mut wrote, mut looks) = (Vec::new(), Vec::new(), Vec::new());
        for raw in actions.iter().map(|a| a.trim()).filter(|a| !a.is_empty()) {
            if Instant::now() >= deadline {
                steps.push(format!("{raw}: skipped (time limit)"));
                continue;
            }
            if raw.eq_ignore_ascii_case("look") {
                // (as it is at this moment: a game goes on, a menu closes)
                let png = if o.screenshot && looks.len() < MAX_LOOKS { picture(&mut self.page, self.size, self.shown) } else { None };
                steps.push(match png {
                    Some(p) => { looks.push(p); format!("look: picture {}", looks.len()) }
                    None if looks.len() >= MAX_LOOKS => format!("look: skipped (at most {MAX_LOOKS} at once)"),
                    None => "look: ok".into(),
                });
                continue;
            }
            let from = self.page.events.len();
            let r = self.act(raw, o, &mut wrote, asked);
            if r.as_ref().is_err_and(|e| e == "stopped") {
                return Err("stopped".into());
            }
            self.arrive(from)?;
            steps.push(format!("{raw}: {}", r.unwrap_or_else(|e| format!("FAILED: {e}"))));
        }
        let size = self.size;
        let page = &mut self.page;
        page.pump(Duration::from_millis(200))?;
        let title = page.evaluate("document.title").ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
        let final_url = page.evaluate("location.href").ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
        let url = url.unwrap_or_else(|| final_url.clone());
        let text = page.evaluate(o.text_js.as_deref().unwrap_or("document.body ? document.body.innerText : ''")).ok()
            .and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
        // (a look as the last thing is the look at how it ended)
        let ended = !looks.is_empty() && steps.last().is_some_and(|s| s.starts_with("look: picture"));
        let shot = if ended {
            looks.pop()
        } else if o.screenshot {
            picture(page, size, self.shown)
        } else {
            None
        };
        let list = if o.elements == 0 { Value::Null } else { js(page, &format!("list({})", o.elements)).unwrap_or(Value::Null) };
        let elements = list["lines"].as_array().map(|a| a.iter().filter_map(|l| l.as_str().map(String::from)).collect()).unwrap_or_default();
        steps.extend(page.asked.drain(..).map(|a| format!("the page asked: {a}")));
        // a download that's still coming is waited for a while
        let mut downloaded = new_files(self.downloads.as_deref(), &before);
        let end = Instant::now() + Duration::from_secs(20);
        while downloaded.iter().any(|p| partial(p)) && Instant::now() < end {
            page.pump(Duration::from_millis(200))?;
            downloaded = new_files(self.downloads.as_deref(), &before);
        }
        let (errors, warnings, logs, failed) = collect(&page.events);
        let status = page.events.iter().rev().find(|e| e.get("method").and_then(Value::as_str) == Some("Network.responseReceived")
            && e.pointer("/params/type").and_then(Value::as_str) == Some("Document")
            && page.frame.as_deref().is_none_or(|f| e.pointer("/params/frameId").and_then(Value::as_str) == Some(f)))
            .and_then(|e| e.pointer("/params/response/status").and_then(Value::as_u64)).map(|s| s as u16);
        Ok(Report { url, final_url, title, text, errors, warnings, logs, failed, refused: dedup(page.judge.refused.clone()), steps, shot, looks,
                    status, ms: t0.elapsed().as_millis() as u64, size, engine: engine_name(&self.exe), elements,
                    all_elements: list["n"].as_u64().unwrap_or(0) as usize, downloaded, wrote, kept: self.kept })
    }

    /// After an action: a moment, and if it led to another page, that page loaded.
    fn arrive(&mut self, from: usize) -> Result<(), String> {
        let _ = self.page.pump(Duration::from_millis(150));
        let is = |e: &Value, m: &str| e.get("method").and_then(Value::as_str) == Some(m);
        let frame = self.page.frame.clone();
        let leaves = self.page.events[from.min(self.page.events.len())..].iter().any(|e| {
            (is(e, "Page.frameStartedLoading") || is(e, "Page.frameStartedNavigating") || is(e, "Page.frameRequestedNavigation"))
                && frame.as_deref().is_none_or(|f| e.pointer("/params/frameId").and_then(Value::as_str) == Some(f))
        });
        if leaves {
            let end = Instant::now() + Duration::from_secs(15);
            while Instant::now() < end && !self.page.events[from..].iter().any(|e| is(e, "Page.loadEventFired")
                || (is(e, "Page.frameStoppedLoading") && frame.as_deref().is_none_or(|f| e.pointer("/params/frameId").and_then(Value::as_str) == Some(f))))
            {
                self.page.pump(Duration::from_millis(100))?;
            }
            self.page.pump(Duration::from_millis(300))?;
        }
        Ok(())
    }

    /// One action line.
    fn act(&mut self, raw: &str, o: &Options, wrote: &mut Vec<PathBuf>, asked: Asked) -> Result<String, String> {
        let page = &mut self.page;
        let (verb, arg) = raw.split_once(char::is_whitespace).map(|(v, a)| (v, a.trim())).unwrap_or((raw, ""));
        let num = |d: f64| -> Result<f64, String> {
            if arg.is_empty() { Ok(d) } else { arg.parse::<f64>().map_err(|_| format!("`{arg}` isn't a number")) }
        };
        match verb.to_ascii_lowercase().as_str() {
            "look" => Ok("ok".into()),
            "click" => click(page, arg).map(ok),
            "fill" => {
                let (w, text) = which(arg)?;
                let mut text = text.to_string();
                let mut key = false;
                if let Some(name) = text.strip_prefix('$').filter(|n| is_name(n)) {
                    let at = page.evaluate("location.href")?;
                    if let Some(k) = asked(Want::Key(name, at.as_str().unwrap_or("")))? {
                        (text, key) = (k, true);
                    }
                }
                if js(page, &format!("ready({}, {}, {key})", lit(w), lit(&text)))?.as_bool() == Some(true) {
                    if text.is_empty() {
                        press(page, "Backspace")?;
                    } else {
                        page.call("Input.insertText", json!({"text": text}), SHORT)?;
                    }
                }
                Ok("ok".into())
            }
            "select" => {
                let (w, option) = which(arg)?;
                js(page, &format!("select({}, {})", lit(w), lit(option))).map(|v| format!("chose \"{}\"", v.as_str().unwrap_or("")))
            }
            "hover" => {
                let b = js(page, &format!("place({})", lit(arg)))?;
                page.call("Input.dispatchMouseEvent", json!({"type": "mouseMoved", "x": b[0], "y": b[1]}), SHORT).map(ok)
            }
            "upload" => {
                let (w, f) = which(arg)?;
                let at = page.evaluate("location.href")?;
                let p = PathBuf::from(asked(Want::Give(f, at.as_str().unwrap_or("")))?.ok_or("no such file")?);
                if !p.is_file() {
                    return Err(format!("no such file: {}", p.display()));
                }
                let r = page.call("Runtime.evaluate", json!({"expression": format!("{}.file({})", include_str!("page.js").trim(), lit(w))}), SHORT)?;
                let id = r.pointer("/result/objectId").and_then(Value::as_str).filter(|_| r.get("exceptionDetails").is_none())
                    .ok_or_else(|| format!("`{w}` doesn't take files"))?;
                page.call("DOM.setFileInputFiles", json!({"files": [p.display().to_string()], "objectId": id}), SHORT).map(ok)
            }
            "pdf" => {
                let p = PathBuf::from(asked(Want::Write(if arg.is_empty() { "page.pdf" } else { arg }))?.ok_or("nowhere to write it")?);
                let r = page.call("Page.printToPDF", json!({"printBackground": true, "preferCSSPageSize": true}), Duration::from_secs(60))?;
                let b = base64::engine::general_purpose::STANDARD.decode(r.get("data").and_then(Value::as_str).unwrap_or("")).map_err(|e| e.to_string())?;
                std::fs::write(&p, &b).map_err(|e| format!("{}: {e}", p.display()))?;
                wrote.push(p.clone());
                Ok(format!("wrote {} ({} KB)", p.display(), b.len().div_ceil(1024)))
            }
            "dialog" => {
                page.answer = match arg.split_whitespace().next().unwrap_or("ok").to_ascii_lowercase().as_str() {
                    "cancel" | "no" | "dismiss" => (false, String::new()),
                    "ok" | "yes" | "accept" => (true, String::new()),
                    _ => (true, arg.to_string()),
                };
                Ok("the next question of the page is answered so".into())
            }
            // this site as if never visited: its cookies and what it stored, gone
            "fresh" => {
                let origin = page.evaluate("location.origin")?;
                page.evaluate("try { sessionStorage.clear(); localStorage.clear() } catch (_) {}")?;
                page.call("Storage.clearDataForOrigin", json!({"origin": origin, "storageTypes": "all"}), SHORT)?;
                page.call("Page.reload", json!({}), SHORT).map(ok)
            }
            "back" => page.evaluate("history.back()").map(ok),
            "reload" => page.call("Page.reload", json!({}), SHORT).map(ok),
            "type" => page.call("Input.insertText", json!({"text": arg}), SHORT).map(ok),
            "press" | "key" => {
                for k in arg.split_whitespace() {
                    press(page, k)?;
                }
                Ok("ok".into())
            }
            "wait" => match arg.parse::<f64>() {
                Err(_) if !arg.is_empty() => {
                    // for something to be there
                    let end = Instant::now() + Duration::from_secs(20);
                    loop {
                        match js(page, &format!("place({})", lit(arg))) {
                            Ok(_) => return Ok("it's there".into()),
                            Err(e) if Instant::now() >= end => return Err(format!("{e} after 20 s")),
                            Err(_) => page.pump(Duration::from_millis(250))?,
                        }
                    }
                }
                n => page.pump(Duration::from_secs_f64((n.unwrap_or(500.0) / 1000.0).clamp(0.0, 30.0))).map(ok),
            },
            "unblock" => {
                let end = Instant::now() + Duration::from_secs_f64((num(10000.0)? / 1000.0).clamp(0.0, 20.0));
                while Instant::now() < end && challenged(page.evaluate(CHALLENGE_PROBE)?.as_str().unwrap_or("")) {
                    page.pump(Duration::from_millis(500))?;
                }
                Ok("ok".into())
            }
            "scroll" => match arg.to_ascii_lowercase().as_str() {
                "bottom" | "end" => page.evaluate("window.scrollTo(0, document.documentElement.scrollHeight)").map(ok),
                "top" => page.evaluate("window.scrollTo(0, 0)").map(ok),
                _ => page.evaluate(&format!("window.scrollBy(0, {})", num(600.0)? as i64)).map(ok),
            },
            "eval" | "js" => page.evaluate(arg).map(|v| match v {
                Value::Null => "→ undefined".into(),
                v => format!("→ {}", html::cut(&v.to_string(), if o.elements > 0 { 12_000 } else { 1500 })),
            }),
            "goto" | "open" => {
                let u = to_url(arg, o.base.as_deref(), &o.files)?;
                page.navigate(&u).map(ok)
            }
            "size" => {
                self.size = window_size(arg).ok_or("size wants WIDTHxHEIGHT")?;
                page.call("Emulation.setDeviceMetricsOverride", metrics(self.size.0, self.size.1, 1.0), SHORT).map(ok)
            }
            other => Err(format!("unknown action `{other}` (click, fill, select, type, press, hover, wait, scroll, back, reload, fresh, \
                upload, pdf, dialog, eval, goto, size)")),
        }
    }
}

fn ok<T>(_: T) -> String {
    "ok".into()
}

/// A page on this computer: one being worked on, not a site someone has an account at.
pub fn local(url: &str) -> bool {
    let u = url.trim().to_ascii_lowercase();
    let host = u.split("://").nth(1).unwrap_or(&u).split(['/', '?', '#']).next().unwrap_or("");
    let host = if host.starts_with('[') { host.split(']').next().unwrap_or("").trim_start_matches('[') } else { host.split(':').next().unwrap_or("") };
    u.starts_with("file:") || host == "localhost" || host.ends_with(".localhost") || host == "::1" || host == "0.0.0.0" || host.starts_with("127.")
}

/// The page as it looks right now, no larger than a model reads (PNG).
fn picture(page: &mut Page, size: (u32, u32), shown: bool) -> Option<Vec<u8>> {
    let scale = (SHOT_MAX / size.0.max(size.1) as f64).min(1.0);
    let fit = scale < 1.0 && !shown;
    if fit {
        let _ = page.call("Emulation.setDeviceMetricsOverride", metrics(size.0, size.1, scale), SHORT);
    }
    let png = page.call("Page.captureScreenshot", json!({"format": "png"}), Duration::from_secs(30)).ok()
        .and_then(|r| r.get("data").and_then(Value::as_str).map(String::from))
        .and_then(|d| base64::engine::general_purpose::STANDARD.decode(d).ok());
    if fit {
        let _ = page.call("Emulation.setDeviceMetricsOverride", metrics(size.0, size.1, 1.0), SHORT);
    }
    png
}

/// A key's name: `API_TOKEN`.
fn is_name(n: &str) -> bool {
    !n.is_empty() && !n.starts_with(|c: char| c.is_ascii_digit()) && n.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
}

/// Is this line something to do on a page (not a page to open)?
pub fn is_action(line: &str) -> bool {
    let (verb, rest) = line.trim().split_once(char::is_whitespace).unwrap_or((line.trim(), ""));
    let bare = ["back", "reload", "fresh", "wait", "scroll", "pdf", "dialog", "look"];
    let with = ["click", "fill", "select", "type", "press", "key", "hover", "upload", "eval", "js", "goto", "open", "size", "unblock"];
    let v = verb.to_ascii_lowercase();
    bare.contains(&v.as_str()) || (with.contains(&v.as_str()) && !rest.trim().is_empty())
}

/// A download on its way.
fn partial(p: &Path) -> bool {
    p.extension().is_some_and(|e| e == "crdownload" || e == "tmp")
}

fn files_in(d: Option<&Path>) -> std::collections::HashSet<PathBuf> {
    d.and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_file()).collect()
}

fn new_files(d: Option<&Path>, before: &std::collections::HashSet<PathBuf>) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = files_in(d).into_iter().filter(|p| !before.contains(p)).collect();
    v.sort();
    v
}

/// A page read in a real browser: its scripts run and a bot check is waited
/// out.
pub fn read_page(url: &str, o: &Options) -> Result<Reading, String> {
    let mut o = o.clone();
    o.settle = Duration::from_millis(1200);
    o.screenshot = false;
    o.text_js = Some(READER_JS.into());
    let mut r = browse(url, &["unblock 10000".into()], &o)?;
    let (mut when, mut links) = (None, Vec::new());
    if let Some((more, text)) = r.text.strip_prefix('\u{2}').and_then(|t| t.split_once('\u{2}')) {
        let more: serde_json::Value = serde_json::from_str(more).unwrap_or_default();
        let pairs = |k: &str| more[k].as_array().into_iter().flatten().filter_map(|p| Some((p[0].as_str()?.to_string(), p[1].as_str()?.to_string()))).collect::<Vec<_>>();
        let (mut made, mut changed) = (None, None);
        for (name, value) in pairs("dates") {
            crate::dates::kept(&name, &value, &mut made, &mut changed);
        }
        when = crate::dates::told(made, changed, crate::dates::today());
        for (words, href) in pairs("links") {
            html::keep_link(&mut links, &words, &href, &r.final_url, crate::MAX_LINKS);
        }
        r.text = text.to_string();
    }
    static SP: OnceLock<regex::Regex> = OnceLock::new();
    static NL: OnceLock<regex::Regex> = OnceLock::new();
    // (what begins a line is how code is laid out: it stays)
    let t = SP.get_or_init(|| regex::Regex::new(r"(\S)[ \t\u{a0}]+").unwrap()).replace_all(&r.text, "$1 ");
    r.text = NL.get_or_init(|| regex::Regex::new(r"\n\s*\n+").unwrap()).replace_all(&t, "\n\n").trim().to_string();
    let blocked = r.text.chars().count() <= WALL_MOST && challenged(&format!("{}\n{}", r.title, r.text));
    Ok(Reading { report: r, blocked, when, links })
}

/// The report as the model reads it.
pub fn report(r: &Report, text_cap: usize) -> String {
    let mut out = vec![format!("BROWSE {} ({}x{}, {} ms, {}) — title: {}", r.url, r.size.0, r.size.1, r.ms, r.engine,
                               if r.title.is_empty() { "(none)" } else { &r.title })];
    if r.final_url != r.url && !r.final_url.is_empty() {
        out.push(format!("Ended at: {}", r.final_url));
    }
    let list = |v: &[String], cap: usize| v.iter().take(cap).map(|x| format!("\n  {}", html::cut(x, 400))).collect::<String>();
    out.push(format!("JS errors ({}):{}", r.errors.len(), if r.errors.is_empty() { " none".into() } else { list(&r.errors, 20) }));
    if !r.failed.is_empty() {
        out.push(format!("Failed requests ({}):{}", r.failed.len(), list(&r.failed, 15)));
    }
    if !r.refused.is_empty() {
        out.push(format!("Not allowed to reach ({}):{}", r.refused.len(), list(&r.refused, 10)));
    }
    if !r.warnings.is_empty() {
        out.push(format!("Warnings ({}):{}", r.warnings.len(), list(&r.warnings, 10)));
    }
    if !r.logs.is_empty() {
        let skip = r.logs.len().saturating_sub(10);
        out.push(format!("Console log (last {}):{}", r.logs.len() - skip, r.logs[skip..].iter()
            .map(|x| format!("\n  {}", html::cut(x, 300))).collect::<String>()));
    }
    if !r.steps.is_empty() {
        out.push(format!("Actions:{}", r.steps.iter().map(|s| format!("\n  {s}")).collect::<String>()));
    }
    for p in &r.downloaded {
        out.push(format!("Downloaded: {} ({} KB{})", p.display(), p.metadata().map_or(0, |m| m.len().div_ceil(1024)),
                         if partial(p) { ", still coming" } else { "" }));
    }
    if !r.elements.is_empty() {
        out.push(format!("On the page to click or fill (by number):\n  {}{}", r.elements.join("\n  "), if r.all_elements > r.elements.len() {
            format!("\n  … {} more (click <its words> works too)", r.all_elements - r.elements.len()) } else { String::new() }));
    }
    let t = r.text.trim();
    out.push(format!("Visible text: {}", if t.is_empty() { "(none — a canvas page, or nothing rendered)".to_string() } else {
        let c = html::cut(t, text_cap);
        format!("{c}{}", if c.len() < t.len() { " …" } else { "" })
    }));
    out.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys() {
        assert_eq!(key_of("Enter").unwrap().2, 13);
        assert_eq!(key_of("a").unwrap(), ("a".into(), "KeyA".into(), 'A' as u32));
        assert_eq!(key_of("7").unwrap().1, "Digit7");
        assert!(key_of("Hyper").is_err());
    }

    #[test]
    fn urls_from_what_the_agent_wrote() {
        let any = Files::default();
        assert_eq!(to_url("https://x.org/a", None, &any).unwrap(), "https://x.org/a");
        assert_eq!(to_url("localhost:8000/x", None, &any).unwrap(), "http://localhost:8000/x");
        let d = std::env::temp_dir().join(format!("chuck-tourl-{}", std::process::id()));
        std::fs::create_dir_all(d.join("site dir")).unwrap();
        std::fs::write(d.join("site dir/index.html"), "<p>x</p>").unwrap();
        let u = to_url("site dir", Some(&d), &any).unwrap();
        assert!(u.starts_with("file:///") && u.ends_with("site%20dir/index.html"), "{u}");
        assert!(to_url("nope.html", Some(&d), &any).is_err());
        let fenced = Files { root: Some(d.join("site dir")), hidden: vec![] };
        assert!(to_url("site dir/index.html", Some(&d), &fenced).is_ok());
        std::fs::write(d.join("outside.html"), "x").unwrap();
        assert!(to_url("outside.html", Some(&d), &fenced).unwrap_err().contains("outside this folder"));
        assert!(to_url(&format!("file://{}/outside.html", d.display()), None, &fenced).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn walls() {
        assert!(challenged("Just a moment...\nChecking your browser"));
        assert!(challenged("Attention Required! | Cloudflare"));
        assert!(challenged("please verify you are a human"));
        // these three sat after a raw string's line break and never matched before
        assert!(challenged("<div class=\"cf-browser-verification\">"));
        assert!(challenged("Please enable JS and disable any ad blocker"));
        assert!(challenged("Are you a robot?"));
        for w in ["Client Challenge", "Making sure you're not a bot!", "Pardon Our Interruption...", "Verify you are human by completing the action below.", "Verify you're human"] {
            assert!(challenged(w), "{w}");
        }
        assert!(!challenged("An article about moments"));
        assert!(!challenged("just a moment, please"), "the three dots are literal");
    }

    #[test]
    fn events_become_a_report() {
        let ev = vec![
            json!({"method": "Runtime.exceptionThrown", "params": {"exceptionDetails": {"text": "Uncaught",
                "exception": {"description": "TypeError: x is undefined\n    at f (app.js:3)"}, "url": "file:///s/app.js", "lineNumber": 2}}}),
            json!({"method": "Runtime.consoleAPICalled", "params": {"type": "error", "args": [{"type": "string", "value": "bad"}, {"type": "number", "value": 2}]}}),
            json!({"method": "Runtime.consoleAPICalled", "params": {"type": "log", "args": [{"type": "undefined"}]}}),
            json!({"method": "Network.requestWillBeSent", "params": {"requestId": "1", "request": {"url": "http://x/a.js"}}}),
            json!({"method": "Network.loadingFailed", "params": {"requestId": "1", "errorText": "net::ERR_FILE_NOT_FOUND"}}),
            json!({"method": "Network.responseReceived", "params": {"response": {"url": "http://x/b", "status": 404}}}),
        ];
        let (e, _w, l, f) = collect(&ev);
        assert_eq!(e, vec!["Uncaught TypeError: x is undefined (app.js:3)", "console.error: bad 2"]);
        assert_eq!(l, vec!["undefined"]);
        assert_eq!(f, vec!["http://x/a.js: net::ERR_FILE_NOT_FOUND", "http://x/b: HTTP 404"]);
    }
}
