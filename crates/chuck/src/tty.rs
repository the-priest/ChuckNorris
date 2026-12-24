//! The keyboard: lines typed while Chuck works, answers to its questions,
//! and secrets, which are never shown.

use crate::edit::{width, Bit, Did, Drawn, Editor};
use chuck_runtime::{lead::picked, Choice};
use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

pub fn fail(msg: &str) -> ! {
    echo(true);
    give_back();
    // (what was typed may be in it: nothing in there steers the terminal)
    let msg: String = msg.chars().filter(|c| !c.is_control() || *c == '\n').collect();
    eprintln!("chuck: {}", chuck_runtime::words::unnumbered(&msg));
    std::process::exit(1);
}

pub fn is_tty() -> bool {
    std::io::stdin().is_terminal() && std::io::stderr().is_terminal()
}

/// What typing looks like: shown, or (a secret) not. The terminal is put
/// back as it was found.
pub fn echo(on: bool) {
    static WAS: OnceLock<Option<libc::termios>> = OnceLock::new();
    static HIDDEN: AtomicBool = AtomicBool::new(false);
    if on && !HIDDEN.swap(false, Ordering::SeqCst) {
        return;
    }
    // SAFETY: plain calls on file descriptor 0 with a termios of our own
    unsafe {
        let was = WAS.get_or_init(|| {
            let mut t: libc::termios = std::mem::zeroed();
            (libc::tcgetattr(0, &mut t) == 0).then_some(t)
        });
        let Some(was) = was else { return };
        let mut t = *was;
        if !on {
            t.c_lflag &= !libc::ECHO;
            t.c_lflag |= libc::ECHONL;
            HIDDEN.store(true, Ordering::SeqCst);
        }
        libc::tcsetattr(0, libc::TCSANOW, &t);
    }
}

/// One line. None: the input ended.
pub fn line(prompt: &str) -> Option<String> {
    eprint!("{prompt}");
    let mut l = String::new();
    match std::io::stdin().lock().read_line(&mut l) {
        Ok(n) if n > 0 => Some(l.trim().to_string()),
        _ => None,
    }
}

/// One line nobody sees.
pub fn secret(prompt: &str) -> Option<String> {
    let tty = std::io::stdin().is_terminal();
    if tty {
        echo(false);
    }
    let l = line(if tty { prompt } else { "" });
    echo(true);
    l
}

/// To the terminal. (It may be gone: that is no reason to stop.)
macro_rules! put {
    ($($t:tt)*) => {{
        let _ = $crate::out::To(2).write(format!($($t)*).as_bytes());
    }};
}
macro_rules! err {
    ($($t:tt)*) => { put!("{}\n", format!($($t)*)) };
}

/// How the terminal is while Chuck has it: as it was found, or giving every
/// key as it is pressed (with Ctrl-C ending things as ever, or as a key too).
const FOUND: u8 = 0;
const KEYS: u8 = 1;
const ALL_KEYS: u8 = 2;
static MODE: AtomicU8 = AtomicU8::new(FOUND);
static MODES: OnceLock<[libc::termios; 3]> = OnceLock::new();

/// (Called from signal handlers too: it neither locks nor allocates.)
fn set_mode(m: u8) {
    let Some(all) = MODES.get() else { return };
    if MODE.swap(m, Ordering::SeqCst) == m {
        return;
    }
    // SAFETY: both calls may be made in a signal handler, on descriptors that are open
    unsafe {
        // a terminal says where a paste begins and ends, if it is asked to
        let ask: &[u8] = if m == FOUND { b"\x1b[?2004l" } else { b"\x1b[?2004h" };
        libc::write(2, ask.as_ptr().cast(), ask.len());
        libc::tcsetattr(0, libc::TCSANOW, &all[m as usize]);
    }
}

/// The terminal as it was found: at the end, however it comes.
pub extern "C" fn give_back() {
    set_mode(FOUND);
}

/// Back after Ctrl-Z: the shell had the terminal meanwhile.
extern "C" fn on_continue(_: libc::c_int) {
    // SAFETY: as in set_mode; and not while another program has the terminal
    unsafe {
        if libc::tcgetpgrp(0) == libc::getpgrp() {
            let m = MODE.swap(FOUND, Ordering::SeqCst);
            set_mode(m);
        }
    }
}

/// Can keys be read one by one, and the line drawn?
fn take_terminal() -> bool {
    if !is_tty() || std::env::var("TERM").is_ok_and(|t| t == "dumb") {
        return false;
    }
    // SAFETY: plain calls on file descriptor 0 with termios of our own
    unsafe {
        let mut was: libc::termios = std::mem::zeroed();
        if libc::tcgetattr(0, &mut was) != 0 {
            return false;
        }
        let mut keys = was;
        keys.c_iflag &= !(libc::ICRNL | libc::INLCR | libc::IGNCR | libc::IXON);
        keys.c_lflag &= !(libc::ICANON | libc::ECHO | libc::ECHONL | libc::IEXTEN);
        (keys.c_cc[libc::VMIN], keys.c_cc[libc::VTIME]) = (1, 0);
        let mut all = keys;
        all.c_lflag &= !libc::ISIG;
        if MODES.set([was, keys, all]).is_ok() {
            libc::atexit(give_back);
            libc::signal(libc::SIGCONT, on_continue as *const () as libc::sighandler_t);
        }
    }
    true
}

/// Columns and rows.
pub fn size() -> (usize, usize) {
    // SAFETY: fills a struct of our own
    let w = unsafe {
        let mut w: libc::winsize = std::mem::zeroed();
        (libc::ioctl(2, libc::TIOCGWINSZ, &mut w) == 0).then_some(w)
    };
    w.filter(|w| w.ws_col > 0 && w.ws_row > 0).map_or((80, 24), |w| (w.ws_col as usize, w.ws_row as usize))
}

/// Where the next line typed goes.
#[derive(Clone, Copy, PartialEq)]
enum To {
    /// Nothing runs: the next request.
    Request,
    /// To Chuck while it works.
    Steer,
    /// To the question it waits with.
    Answer,
}

const COMMANDS: [&str; 15] = ["/access", "/cd", "/check", "/continue", "/devices", "/diff", "/effort", "/fix", "/help", "/model", "/new", "/quit", "/skills", "/stop", "/undo"];

/// What goes on while Chuck works, above the line being typed.
struct Live {
    what: String,
    since: Instant,
    /// What a command printed last, and whether that is on the screen yet.
    last: String,
    new: bool,
    turn: usize,
}

impl Live {
    /// (each on one row, whatever it says)
    fn rows(&self, cols: usize, color: bool) -> Vec<String> {
        let st = crate::term::Style { color };
        let turns = if std::env::var("TERM").is_ok_and(|t| t == "linux") { "-\\|/" } else { "⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏" };
        let turn = turns.chars().cycle().nth(self.turn % turns.chars().count()).unwrap_or('·');
        let s = self.since.elapsed().as_secs();
        let time = match s { 0..=1 => String::new(), 2..=59 => format!(" · {s} s"), _ => format!(" · {} min {} s", s / 60, s % 60) };
        let what = clipped(&self.what, cols.saturating_sub(5 + width(&time)));
        let mut o = vec![format!("  {} {}", st.accent(&turn.to_string()), st.dim(&format!("{what}{time}")))];
        if !self.last.is_empty() {
            o.push(format!("    {}", st.dim(&clipped(&self.last, cols.saturating_sub(5)))));
        }
        o
    }
}

/// As much of it as so many columns hold.
fn clipped(s: &str, cols: usize) -> String {
    if width(s) <= cols {
        return s.to_string();
    }
    let mut o = String::new();
    for c in s.chars() {
        if width(&o) + width(&c.to_string()) + 1 > cols {
            break;
        }
        o.push(c);
    }
    o + "…"
}

/// The line being typed, at the bottom of what is printed.
struct Line {
    live: Option<Live>,
    /// Which job runs: the one that keeps the line above moving ends with it.
    job: usize,
    ed: Editor,
    to: To,
    prompt: String,
    /// Somebody waits for a request.
    open: bool,
    /// What is typed isn't shown.
    hidden: bool,
    /// Half typed when a question came: it goes on after the answer.
    aside: Vec<Bit>,
    /// The rows on the screen, by how wide each is, and the one with the cursor.
    drawn: Option<(Vec<usize>, usize)>,
    /// Ctrl-C was pressed with nothing to stop.
    leaving: bool,
    folder: PathBuf,
    /// A conversation, with commands of its own.
    chat: bool,
    answers: Option<Sender<String>>,
    steer: Option<Sender<String>>,
    /// What is asked now, and the ways to go it offers (nothing that is typed hidden).
    question: Option<(String, Vec<Choice>)>,
    /// What the user said while the job worked, each with what it was said to.
    told: Vec<(String, String)>,
    /// Keys one by one, and the line drawn; or lines as the terminal gives them.
    keys: bool,
    color: bool,
}

impl Line {
    fn shown(&self) -> bool {
        self.keys && match self.to {
            To::Request => self.open,
            To::Answer => true,
            To::Steer => self.live.is_some() || !self.ed.is_empty(),
        }
    }

    /// What takes it off the screen, so that something can be printed where it was.
    fn wiped(&mut self) -> String {
        let Some((rows, at)) = self.drawn.take() else { return String::new() };
        // (a window made narrower since has broken its rows into more)
        let cols = size().0;
        let up: usize = rows[..at].iter().map(|w| w.div_ceil(cols).max(1)).sum();
        format!("\r{}\x1b[J", if up > 0 { format!("\x1b[{up}A") } else { String::new() })
    }

    /// What draws it, where the cursor is.
    fn drawing(&mut self) -> String {
        if !self.shown() {
            return String::new();
        }
        let steer = if self.color { "\x1b[2m›\x1b[0m " } else { "› " };
        let prompt = if self.to == To::Steer { steer.to_string() } else { self.prompt.clone() };
        let (cols, rows) = size();
        let live = self.live.as_ref().filter(|_| self.to == To::Steer).map_or(vec![], |l| l.rows(cols, self.color));
        let mut d = if self.hidden { Drawn { col: width(&prompt), rows: vec![prompt], row: 0 } } else { self.ed.draw(&prompt, (cols, rows.saturating_sub(live.len()).max(2)), self.color) };
        d.row += live.len();
        d.rows.splice(0..0, live);
        self.drawn = Some((d.rows.iter().map(|r| width(r)).collect(), d.row));
        let below = d.rows.len() - 1 - d.row;
        format!("{}\r{}{}", d.rows.join("\r\n"), if below > 0 { format!("\x1b[{below}A") } else { String::new() },
                if d.col > 0 { format!("\x1b[{}C", d.col) } else { String::new() })
    }

    /// A moment later: only what moves is drawn again.
    fn turned(&mut self) {
        let Some(live) = &mut self.live else { return };
        live.turn += 1;
        let (Some((rows, at)), To::Steer) = (&self.drawn, self.to) else { return };
        let cols = size().0;
        if std::mem::take(&mut live.new) || *at == 0 || rows.iter().any(|w| *w > cols) {
            return self.draw();
        }
        let row = live.rows(cols, self.color).swap_remove(0);
        put!("\x1b7\x1b[{at}A\r{row}\x1b[K\x1b8");
    }

    fn wipe(&mut self) {
        let s = self.wiped();
        put!("{s}");
    }

    fn draw(&mut self) {
        let s = self.wiped() + &self.drawing();
        put!("{s}");
    }

    /// Leave it on the screen as it is, and go on below it.
    fn leave(&mut self) {
        if !self.shown() {
            return;
        }
        let whole = (size().0, usize::MAX); // (all of it, now that nothing needs to be drawn over)
        self.wipe();
        let steer = "› ".to_string();
        let prompt = if self.to == To::Steer { steer } else { self.prompt.clone() };
        err!("{}", if self.hidden { prompt } else { self.ed.draw(&prompt, whole, self.color).rows.join("\n") });
    }

    fn print(&mut self, text: &str) {
        let mut o = crate::out::To(1);
        if std::io::stdout().is_terminal() {
            // (all at once: nothing is seen to go and come back)
            let s = format!("{}{text}\n{}", self.wiped(), self.drawing());
            let _ = o.write(s.as_bytes());
            return;
        }
        self.wipe();
        let _ = o.write(format!("{text}\n").as_bytes());
        self.draw();
    }

    fn quietly(&mut self, text: &str) {
        let text = crate::term::Style { color: self.color }.dim(text);
        self.print(&text);
    }

    fn mode(&self) {
        if self.keys {
            // (at a request Ctrl-C clears the line; while something runs it stops that)
            set_mode(if self.to == To::Request && self.open { ALL_KEYS } else { KEYS });
        }
    }

    /// Return was pressed on this.
    fn sent(&mut self, t: String, tx: &Sender<Option<String>>) {
        if t.is_empty() && self.to != To::Answer {
            return;
        }
        // (left on the screen as it was typed)
        self.ed.typed(&t);
        self.leave();
        self.ed.take();
        if self.to != To::Answer {
            self.ed.before.retain(|x| *x != t);
            self.ed.before.push(t.clone());
            remember(&t);
        }
        if self.to == To::Request {
            self.open = false;
            crate::job::soon();
            self.mode();
        }
        self.said(t, tx);
    }

    /// A whole line, to whom it is for.
    fn said(&mut self, t: String, tx: &Sender<Option<String>>) {
        match (self.to, &self.answers, &self.steer) {
            (To::Answer, Some(a), _) => {
                if let Some((q, options)) = self.question.take().filter(|_| !t.trim().is_empty() && !self.hidden) {
                    let said = picked(&t, &options).map_or_else(|| t.trim().to_string(), |o| o.label.clone());
                    self.told.push((t.clone(), format!("(you asked: {}) {said}", chuck_core::evidence::clip(&q.split_whitespace().collect::<Vec<_>>().join(" "), 300))));
                }
                let _ = a.send(t);
                self.asked();
            }
            // a command is for the terminal, not for the AI
            (To::Steer, _, Some(_)) if self.chat && matches!(t.as_str(), "/stop" | "/quit" | "/exit" | "/q") => {
                if t != "/stop" {
                    let _ = tx.send(Some(t));
                }
                // SAFETY: as Ctrl-C does
                unsafe { libc::raise(libc::SIGINT) };
            }
            (To::Steer, _, Some(_)) if self.chat && t.split_whitespace().next().is_some_and(|w| COMMANDS.contains(&w)) => {
                let _ = tx.send(Some(t));
                self.quietly("  (that comes when this is done; /stop stops it)");
            }
            (To::Steer, _, Some(s)) if !t.is_empty() => match s.send(t.clone()) {
                Ok(()) => {
                    self.told.push((t.clone(), format!("(while you worked I said:) {}", t.trim())));
                    self.quietly("  (told Chuck: it reads this before its next step)");
                }
                // (the job was over in that moment: it is the next thing to do)
                Err(e) => { let _ = tx.send(Some(e.0)); }
            },
            (To::Steer, _, Some(_)) => {}
            _ => {
                let _ = tx.send(Some(t));
            }
        }
    }

    /// The question is answered, or no longer asked.
    fn asked(&mut self) {
        self.to = To::Steer;
        self.hidden = false;
        self.question = None;
        let mut t = std::mem::take(&mut self.aside);
        t.extend(self.ed.take());
        self.ed.put(t);
    }
}

/// The one reader of the keyboard, for as long as the program runs.
#[derive(Clone)]
pub struct Keys {
    line: Arc<Mutex<Line>>,
    requests: Arc<Mutex<Receiver<Option<String>>>>,
}

static READER: OnceLock<Keys> = OnceLock::new();

/// It ends in the middle of things: what moved goes from the screen.
pub fn clear_up() {
    if let Some(mut l) = READER.get().and_then(|k| k.line.try_lock().ok()) {
        l.live = None;
        l.wipe();
    }
}

fn history() -> PathBuf {
    chuck_store::ledger::data_dir().join("typed.json")
}

const KEPT: usize = 300;

/// The last things asked, for the next time.
fn remember(t: &str) {
    if t.len() > 20_000 {
        return;
    }
    let p = history();
    let _held = chuck_store::hold(&p);
    let mut all = remembered();
    let t = chuck_store::ledger::redact(t);
    all.retain(|x| *x != t);
    all.push(t);
    let from = all.len().saturating_sub(KEPT);
    let _ = chuck_store::write_whole(&p, serde_json::json!(all[from..]).to_string().as_bytes());
}

fn remembered() -> Vec<String> {
    chuck_store::read_json(&history()).and_then(|v| Some(v.as_array()?.iter().filter_map(|t| t.as_str().map(String::from)).collect())).unwrap_or_default()
}

impl Keys {
    pub fn start(folder: &Path, chat: bool) -> Keys {
        let (tx, rx) = std::sync::mpsc::channel();
        let keys = take_terminal();
        let mut ed = Editor::default();
        if keys {
            ed.before = remembered();
        }
        let line = Arc::new(Mutex::new(Line {
            live: None, job: 0, ed, to: To::Request, prompt: String::new(), open: false, hidden: false, aside: vec![], drawn: None, leaving: false,
            folder: folder.to_path_buf(), chat, answers: None, steer: None, question: None, told: vec![], keys, color: crate::look::colours(),
        }));
        let k = Keys { line, requests: Arc::new(Mutex::new(rx)) };
        k.lock().mode();
        let _ = READER.set(k.clone());
        let me = k.clone();
        std::thread::spawn(move || {
            if keys { me.read_keys(&tx) } else { me.read_lines(&tx) }
            let _ = tx.send(None);
        });
        k
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Line> {
        self.line.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn read_lines(&self, tx: &Sender<Option<String>>) {
        for l in std::io::stdin().lock().lines() {
            let Ok(l) = l else { break };
            echo(true);
            self.lock().said(l.trim().to_string(), tx);
        }
    }

    fn read_keys(&self, tx: &Sender<Option<String>>) {
        let mut buf = [0u8; 4096];
        loop {
            let waits = self.lock().ed.waits();
            let mut p = libc::pollfd { fd: 0, events: libc::POLLIN, revents: 0 };
            // SAFETY: one descriptor, and a buffer of our own with its length
            let ready = unsafe { libc::poll(&mut p, 1, if waits { 400 } else { -1 }) };
            let mut l = if ready == 0 {
                let mut l = self.lock();
                l.ed.settle();
                l
            } else {
                let n = if ready < 0 { -1 } else { unsafe { libc::read(0, buf.as_mut_ptr().cast(), buf.len()) } };
                if n < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                if n <= 0 {
                    return; // the terminal is gone
                }
                let mut l = self.lock();
                l.ed.more(&buf[..n as usize]);
                l
            };
            while let Some(d) = l.ed.next() {
                let left = std::mem::take(&mut l.leaving);
                match d {
                    Did::Sent(t) => l.sent(t, tx),
                    Did::End if l.to == To::Request => {
                        l.wipe();
                        return;
                    }
                    // SAFETY: as if the terminal had seen to it
                    // (also when what it stops hasn't quite begun)
                    Did::Stop if l.to != To::Request || !l.open => unsafe {
                        libc::raise(libc::SIGINT);
                    },
                    Did::Stop if !l.ed.is_empty() => {
                        l.leave();
                        l.ed.take();
                    }
                    Did::Stop if left => {
                        l.wipe();
                        return;
                    }
                    Did::Stop => {
                        l.leaving = true;
                        l.wipe();
                        err!("(Ctrl-C again, or Ctrl-D, to leave)");
                    }
                    Did::Suspend => {
                        l.wipe();
                        set_mode(FOUND);
                        // SAFETY: stops this program as the terminal would; it goes on here
                        unsafe { libc::raise(libc::SIGTSTP) };
                        l.mode();
                    }
                    Did::Clear => {
                        l.wipe();
                        put!("\x1b[H\x1b[2J");
                    }
                    Did::Complete if l.to == To::Request => {
                        let folder = l.folder.clone();
                        let shelf = chuck_runtime::skills::Shelf::open(Some(&folder));
                        let skills: Vec<String> = shelf.commands().map(|k| format!("/{}", k.name)).collect();
                        let mut all: Vec<&str> = COMMANDS.iter().copied().chain(skills.iter().map(String::as_str)).collect();
                        all.sort_unstable();
                        all.dedup();
                        let some = l.ed.complete(&folder, &all);
                        if !some.is_empty() {
                            l.wipe();
                            err!("{}{}", some.iter().take(40).cloned().collect::<Vec<_>>().join("  "), if some.len() > 40 { "  …" } else { "" });
                        }
                    }
                    Did::Changed | Did::End | Did::Complete => {}
                }
            }
            l.draw();
        }
    }

    /// A job starts: who gets its answers, and what's said to it meanwhile.
    pub fn job(&self, answers: Sender<String>, steer: Sender<String>) {
        let mut l = self.lock();
        (l.to, l.answers, l.steer) = (To::Steer, Some(answers), Some(steer));
        l.told.clear();
        l.job += 1;
        l.mode();
        l.draw();
        let (me, job) = (self.clone(), l.job);
        if l.keys {
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_millis(150));
                let mut l = me.lock();
                if l.job != job || l.steer.is_none() {
                    return;
                }
                // SAFETY: two plain questions (sent to the background, it leaves the terminal alone)
                if unsafe { libc::tcgetpgrp(0) == libc::getpgrp() } {
                    l.turned();
                }
            });
        }
    }

    /// What goes on now; `fresh`: it has only just begun. None: nothing.
    pub fn now(&self, what: Option<&str>, fresh: bool) {
        let mut l = self.lock();
        if !l.keys {
            return;
        }
        let was = l.live.take();
        l.live = what.map(|w| Live {
            what: w.split_whitespace().collect::<Vec<_>>().join(" "),
            since: was.as_ref().filter(|_| !fresh).map_or_else(Instant::now, |l| l.since),
            last: String::new(), new: false, turn: was.map_or(0, |l| l.turn),
        });
        l.draw();
    }

    /// What it printed last.
    pub fn printed(&self, chunk: &str) {
        let Some(last) = chunk.lines().rev().map(|l| crate::edit::plain(l.rsplit('\r').find(|p| !p.trim().is_empty()).unwrap_or(""))).find(|l| !l.is_empty()) else { return };
        let mut l = self.lock();
        let Some(live) = &mut l.live else { return };
        // (seen with the next turn: a program can print thousands of lines a second)
        (live.last, live.new) = (last, true);
    }

    /// Said too late for a job that then didn't end well: back on the line, to be sent again or not.
    pub fn back(&self, said: &str) {
        let mut l = self.lock();
        if l.keys {
            let half = l.ed.take();
            l.ed.typed(said);
            if !half.is_empty() {
                let mut t = l.ed.take();
                t.push(Bit::Char('\n'));
                t.extend(half);
                l.ed.put(t);
            }
        } else {
            put!("  (Chuck didn't get to read this any more: {said})\n");
        }
    }

    pub fn over(&self) {
        echo(true);
        let mut l = self.lock();
        l.wipe();
        if l.to == To::Answer {
            l.ed.take();
            l.asked();
        }
        (l.to, l.answers, l.steer, l.live) = (To::Request, None, None, None);
    }

    /// What was said to the last job while it worked, as it is told of it later. `again`: what it didn't hear, and hears next.
    pub fn told(&self, again: &str) -> Vec<String> {
        std::mem::take(&mut self.lock().told).into_iter().filter(|(t, _)| !again.contains(t.trim())).map(|(_, line)| line).collect()
    }

    /// The question that is asked next, and the ways to go it offers.
    pub fn about(&self, question: &str, options: &[Choice]) {
        self.lock().question = Some((question.to_string(), options.to_vec()));
    }

    /// Chuck asks something: the next line is the answer.
    pub fn ask(&self, prompt: &str, secret: bool) {
        let mut l = self.lock();
        l.wipe();
        if l.to != To::Answer {
            l.aside = l.ed.take();
        }
        (l.to, l.hidden) = (To::Answer, secret);
        // (a long one has a line of its own)
        let long = l.keys && width(prompt) * 2 > size().0;
        if long || !l.keys {
            put!("{prompt}{}", if long { "\n" } else { " " });
        }
        l.prompt = if long { "> ".into() } else { format!("{prompt} ") };
        if secret && !l.keys {
            echo(false);
        }
        l.draw();
    }

    /// It goes on: nothing is asked any more.
    pub fn goes_on(&self) {
        let mut l = self.lock();
        if l.to == To::Answer {
            l.wipe();
            l.ed.take();
            l.asked();
            l.draw();
        }
    }

    /// Print, above the line being typed.
    pub fn print(&self, text: &str) {
        self.lock().print(text);
    }

    pub fn works_in(&self, folder: &Path) {
        self.lock().folder = folder.to_path_buf();
    }

    /// The next request. None: the input ended (Ctrl-D).
    pub fn request(&self, prompt: &str) -> Option<String> {
        // (typed ahead, while something else was going on)
        let ahead = self.requests.lock().unwrap().try_recv().ok();
        err!("");
        if let Some(t) = ahead {
            if let Some(t) = &t {
                err!("{prompt}{t}");
            }
            return t;
        }
        {
            let mut l = self.lock();
            (l.prompt, l.open) = (prompt.to_string(), true);
            l.mode();
            if !l.keys {
                put!("{prompt}");
            }
            l.draw();
        }
        self.requests.lock().unwrap().recv().ok().flatten()
    }
}

/// Standard output, above the line being typed: whole lines at a time.
pub struct Above {
    keys: Keys,
    line: Vec<u8>,
}

impl Above {
    pub fn new(keys: Keys) -> Above {
        Above { keys, line: vec![] }
    }
}

impl Write for Above {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        self.line.extend_from_slice(b);
        if let Some(n) = self.line.iter().rposition(|c| *c == b'\n') {
            let whole: Vec<u8> = self.line.drain(..=n).take(n).collect();
            self.keys.print(&String::from_utf8_lossy(&whole));
        }
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_line_of_what_goes_on_takes_one_row_each() {
        let l = Live { what: "Running a command that is much longer than the window is wide".into(), since: Instant::now() - Duration::from_secs(75), last: "日本語 and more of what it printed last".into(), new: false, turn: 12 };
        for cols in [12, 24, 40, 200] {
            for r in l.rows(cols, true) {
                assert!(width(&r) < cols.max(24), "{cols}: {r:?}");
            }
        }
        assert!(l.rows(200, false)[0].ends_with("wide · 1 min 15 s"), "{:?}", l.rows(200, false));
        assert_eq!((clipped("abcdef", 6), clipped("abcdef", 5), clipped("日本語", 5)), ("abcdef".into(), "abcd…".into(), "日本…".into()));
        assert_eq!(crate::edit::plain("\x1b[32m ok\x1b[0m\tdone\x07"), "ok done");
    }
}
