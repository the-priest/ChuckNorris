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

thread_local! {
    /// A command of the chat's is at work: when it fails, that is over, and not the chat.
    static IN_CHAT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

struct Failed;

/// A command, from within the chat. None: it failed, and has said why.
pub fn within<T>(command: impl FnOnce() -> T) -> Option<T> {
    IN_CHAT.set(true);
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(command));
    IN_CHAT.set(false);
    match r {
        Ok(v) => Some(v),
        Err(e) if e.is::<Failed>() => None,
        Err(e) => std::panic::resume_unwind(e),
    }
}

pub fn fail(msg: &str) -> ! {
    echo(true);
    if !IN_CHAT.get() {
        give_back();
    }
    // (what was typed may be in it: nothing in there steers the terminal)
    let msg: String = msg.chars().filter(|c| !c.is_control() || *c == '\n').collect();
    eprintln!("chuck: {}", chuck_runtime::words::unnumbered(&msg));
    if IN_CHAT.get() {
        // (no panic: nothing is said of it, and nothing is broken)
        std::panic::resume_unwind(Box::new(Failed));
    }
    std::process::exit(1);
}

pub fn is_tty() -> bool {
    std::io::stdin().is_terminal() && std::io::stderr().is_terminal()
}

/// What typing looks like: shown, or (a secret) not. The terminal is put
/// back as it was found.
pub fn echo(on: bool) {
    static HIDDEN: AtomicBool = AtomicBool::new(false);
    if on && !HIDDEN.swap(false, Ordering::SeqCst) {
        return;
    }
    if !on {
        HIDDEN.store(true, Ordering::SeqCst);
    }
    shows(on);
}

#[cfg(windows)]
fn shows(on: bool) {
    static WAS: OnceLock<Option<u32>> = OnceLock::new();
    if let Some(was) = *WAS.get_or_init(chuck_win::term::mode) {
        chuck_win::term::set(if on { was } else { chuck_win::term::unseen(was) });
    }
}

#[cfg(unix)]
fn shows(on: bool) {
    static WAS: OnceLock<Option<libc::termios>> = OnceLock::new();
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
#[cfg(windows)]
type AsItIs = u32;
#[cfg(unix)]
type AsItIs = libc::termios;
static MODES: OnceLock<[AsItIs; 3]> = OnceLock::new();

/// (Called from signal handlers too: it neither locks nor allocates.)
fn set_mode(m: u8) {
    let Some(all) = MODES.get() else { return };
    if MODE.swap(m, Ordering::SeqCst) == m {
        return;
    }
    // a terminal says where a paste begins and ends, if it is asked to (and its cursor is seen again)
    let ask: &[u8] = if m == FOUND { b"\x1b[?2004l\x1b[?25h" } else { b"\x1b[?2004h" };
    #[cfg(windows)]
    {
        let _ = std::io::stderr().write_all(ask);
        chuck_win::term::set(all[m as usize]);
    }
    // SAFETY: both calls may be made in a signal handler, on descriptors that are open
    #[cfg(unix)]
    unsafe {
        libc::write(2, ask.as_ptr().cast(), ask.len());
        libc::tcsetattr(0, libc::TCSANOW, &all[m as usize]);
    }
}

/// The terminal as it was found: at the end, however it comes.
pub extern "C" fn give_back() {
    set_mode(FOUND);
}

/// Is it this program that has the terminal (and not one it was sent to the background for)?
fn has_it() -> bool {
    #[cfg(windows)]
    return true;
    // SAFETY: two plain questions
    #[cfg(unix)]
    unsafe {
        libc::tcgetpgrp(0) == libc::getpgrp()
    }
}

/// Back after Ctrl-Z: the shell had the terminal meanwhile.
#[cfg(unix)]
extern "C" fn on_continue(_: libc::c_int) {
    // SAFETY: as in set_mode; and not while another program has the terminal
    unsafe {
        if libc::tcgetpgrp(0) == libc::getpgrp() {
            let m = MODE.swap(FOUND, Ordering::SeqCst);
            set_mode(m);
        }
    }
}

/// The window has another size: said through here to the one that waits for keys.
#[cfg(unix)]
static RESIZED: OnceLock<[libc::c_int; 2]> = OnceLock::new();

#[cfg(unix)]
extern "C" fn on_resize(_: libc::c_int) {
    look_up(b"r");
}

/// The one that waits for keys looks again.
#[cfg(windows)]
fn look_up(_: &[u8; 1]) {}

/// The one that waits for keys looks again.
#[cfg(unix)]
fn look_up(why: &[u8; 1]) {
    if let Some(p) = RESIZED.get() {
        // SAFETY: one byte into a pipe of our own, which never waits
        unsafe {
            let was = *libc::__errno_location();
            libc::write(p[1], why.as_ptr().cast(), 1);
            *libc::__errno_location() = was;
        }
    }
}

/// Can keys be read one by one, and the line drawn?
fn take_terminal() -> bool {
    if !is_tty() || std::env::var("TERM").is_ok_and(|t| t == "dumb") {
        return false;
    }
    #[cfg(windows)]
    {
        let Some(was) = chuck_win::term::mode() else { return false };
        chuck_win::term::colours();
        if MODES.set([was, chuck_win::term::each_key(was, false), chuck_win::term::each_key(was, true)]).is_ok() {
            // SAFETY: a function that only puts the terminal back
            unsafe { libc::atexit(give_back) };
        }
    }
    // SAFETY: plain calls on file descriptor 0 with termios of our own
    #[cfg(unix)]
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
            let mut p = [0; 2];
            if libc::pipe2(p.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) == 0 && RESIZED.set(p).is_ok() {
                libc::signal(libc::SIGWINCH, on_resize as *const () as libc::sighandler_t);
            }
        }
    }
    true
}

/// Columns and rows.
pub fn size() -> (usize, usize) {
    #[cfg(windows)]
    return chuck_win::term::size().unwrap_or((80, 24));
    // SAFETY: fills a struct of our own
    #[cfg(unix)]
    let w = unsafe {
        let mut w: libc::winsize = std::mem::zeroed();
        (libc::ioctl(2, libc::TIOCGWINSZ, &mut w) == 0).then_some(w)
    };
    #[cfg(unix)]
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

const COMMANDS: [&str; 18] = ["/access", "/cd", "/check", "/continue", "/cost", "/devices", "/diff", "/effort", "/fix", "/help", "/model", "/new", "/personality", "/plan", "/quit", "/skills", "/stop", "/undo"];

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

/// What is on the screen of the line being typed.
struct Shown {
    /// Its rows, without colours.
    rows: Vec<String>,
    /// Where the cursor is: the row, and the column in it.
    at: (usize, usize),
    /// While Chuck works something is drawn all the time, also while somebody makes the window narrower, and then the
    /// terminal breaks the rows into more, or doesn't. So nothing has to be counted: its cursor waits, unseen, at the
    /// beginning of the first row, and the one that is seen is drawn.
    held: bool,
    /// Drawn for a window of this size.
    size: (usize, usize),
}

/// Does this terminal break long rows into more when its window gets narrower? (Most do. The others cut them off.)
fn rewraps() -> bool {
    let var = |k: &str| std::env::var(k).unwrap_or_default();
    let (term, tmux) = (var("TERM"), !var("TMUX").is_empty());
    tmux || var("XTERM_VERSION").is_empty() && var("STY").is_empty() && !["linux", "rxvt", "st-", "vt"].iter().any(|t| term.starts_with(t)) && term != "st"
}

/// Does this terminal say where a paste begins and ends, as nearly all do now? (If not, more than one line at once is
/// taken for a paste. That must not be guessed without need: on a busy computer what somebody types comes at once, too.)
fn says_pastes(term: &str, tmux: bool) -> bool {
    tmux || ["xterm", "tmux", "vte", "gnome", "konsole", "alacritty", "foot", "kitty", "wezterm", "ghostty", "contour", "rxvt", "st-", "mintty", "iterm"].iter().any(|t| term.starts_with(t))
}

/// How long this terminal takes to say that its window has another size. (tmux waits a quarter of a second. What is drawn
/// meanwhile is drawn for the old one, and would be counted wrong: it is held.)
fn late() -> std::time::Duration {
    std::time::Duration::from_millis(if std::env::var_os("TMUX").is_some() { 600 } else { 0 })
}

/// How many rows are above the cursor, once a window of `cols` columns has broken these into more.
fn above(rows: &[String], (at, col): (usize, usize), cols: usize) -> usize {
    let cols = cols.max(1);
    // (as a terminal does it: letter by letter, and one that is two wide goes to the next row whole)
    let broken = |r: &str, upto: usize| {
        let (mut n, mut here, mut all) = (0, 0, 0);
        for c in r.chars() {
            let w = width(c.encode_utf8(&mut [0; 4]));
            if all >= upto {
                break;
            }
            if here + w > cols {
                (n, here) = (n + 1, 0);
            }
            (here, all) = (here + w, all + w);
        }
        // (behind the last letter of a full row it is on the next)
        if upto != usize::MAX && here >= cols { n + 1 } else { n }
    };
    rows.iter().take(at).map(|r| broken(r, usize::MAX) + 1).sum::<usize>() + rows.get(at).map_or(0, |r| broken(r, col))
}

/// Clears this row and all below it. (Not from the row's first column on: when that is the first of the window, tmux and
/// others take it for clearing the screen, and keep a copy of what was there among what was printed before.)
const CLEAR: &str = "\r\x1b[C\x1b[J\r\x1b[K";

/// A row without its colours.
fn bare(row: &str) -> String {
    let (mut o, mut it) = (String::new(), row.chars());
    while let Some(c) = it.next() {
        if c == '\x1b' { it.by_ref().find(char::is_ascii_alphabetic); } else { o.push(c) }
    }
    o
}

/// This row, with a cursor drawn at column `col`.
fn with_cursor(row: &str, col: usize) -> String {
    let (mut o, mut at, mut on, mut seen) = (String::new(), 0, false, false);
    let mut it = row.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\x1b' {
            o.push(c);
            // (up to its last letter)
            for c in it.by_ref() {
                o.push(c);
                if c.is_ascii_alphabetic() {
                    break;
                }
            }
            // (colours that end here end the cursor's too)
            if on {
                o += "\x1b[7m";
            }
            continue;
        }
        let w = width(c.encode_utf8(&mut [0; 4]));
        if on && w > 0 {
            o += "\x1b[27m";
            on = false;
        }
        if at == col && w > 0 && !seen {
            o += "\x1b[7m";
            (on, seen) = (true, true);
        }
        o.push(c);
        at += w;
    }
    if on {
        o += "\x1b[27m";
    }
    if !seen {
        o += "\x1b[7m \x1b[27m";
    }
    o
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
    drawn: Option<Shown>,
    /// Until then a new size may still be on its way (see `late`).
    unsure: std::time::Instant,
    /// Ctrl-C was pressed with nothing to stop.
    leaving: bool,
    /// Ctrl-D was pressed while a job worked: the chat ends after it.
    goes: bool,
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
        let Some(d) = self.drawn.take() else { return String::new() };
        if d.held {
            return format!("{CLEAR}\x1b[?25h");
        }
        // (a window made narrower since has broken its rows into more)
        let cols = size().0;
        let up = if cols < d.size.0 && rewraps() { above(&d.rows, d.at, cols) } else { d.at.0 };
        format!("\r{}{CLEAR}", if up > 0 { format!("\x1b[{up}A") } else { String::new() })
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
        let held = self.to == To::Steer || self.unsure > std::time::Instant::now();
        self.drawn = Some(Shown { rows: d.rows.iter().map(|r| bare(r)).collect(), at: (d.row, d.col), held, size: (cols, rows) });
        let up = |n: usize| if n > 0 { format!("\x1b[{n}A") } else { String::new() };
        if held {
            d.rows[d.row] = with_cursor(&d.rows[d.row], d.col);
            // (a row that is too long all the same, because the window has just changed, is cut off: each stays one)
            return format!("\x1b[?25l\x1b[?7l{}\r{}\x1b[?7h", d.rows.join("\r\n"), up(d.rows.len() - 1));
        }
        format!("{}\r{}{}", d.rows.join("\r\n"), up(d.rows.len() - 1 - d.row), if d.col > 0 { format!("\x1b[{}C", d.col) } else { String::new() })
    }

    /// Something that was moving stands now: a new size may be on its way still.
    fn careful(&mut self) {
        self.unsure = std::time::Instant::now() + late();
        if self.keys && !late().is_zero() {
            look_up(b"l");
        }
    }

    /// A moment later: only what moves is drawn again.
    fn turned(&mut self) {
        let Some(live) = &mut self.live else { return };
        live.turn += 1;
        let (Some(d), To::Steer) = (&self.drawn, self.to) else { return };
        let now = size();
        if std::mem::take(&mut live.new) || d.size != now || !d.held {
            return self.draw();
        }
        // (its row is the one the cursor waits in)
        let row = live.rows(now.0, self.color).swap_remove(0);
        put!("\x1b[?7l\r{row}\x1b[K\r\x1b[?7h");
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
            (To::Steer, _, Some(_)) if self.chat && matches!(t.as_str(), "/quit" | "/exit" | "/q") || chuck_runtime::words::stop(&t) => {
                if !chuck_runtime::words::stop(&t) {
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
        ed.says_paste = says_pastes(&std::env::var("TERM").unwrap_or_default(), std::env::var_os("TMUX").is_some());
        if keys {
            ed.before = remembered();
        }
        let line = Arc::new(Mutex::new(Line {
            live: None, job: 0, ed, to: To::Request, prompt: String::new(), open: false, hidden: false, aside: vec![], drawn: None, unsure: std::time::Instant::now(), leaving: false, goes: false,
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
        #[cfg(unix)]
        let mut buf = [0u8; 4096];
        loop {
            let (waits, held) = { let l = self.lock(); (l.ed.waits(), l.to != To::Steer && l.drawn.as_ref().is_some_and(|d| d.held)) };
            // (looked at anew now and then: what is said from another thread may have changed how long it is to wait)
            #[cfg(windows)]
            let mut l = {
                use chuck_win::term::{wait, Came};
                match wait(Some(if waits { 400 } else if held { 200 } else { 1000 })) {
                    Came::Gone => return,
                    Came::Resized => {
                        std::thread::sleep(Duration::from_millis(120));
                        let mut l = self.lock();
                        if l.drawn.as_ref().is_some_and(|d| d.size != size()) {
                            l.draw();
                        }
                        continue;
                    }
                    Came::Nothing => {
                        let mut l = self.lock();
                        if waits {
                            l.ed.settle();
                        }
                        if held && l.unsure <= std::time::Instant::now() {
                            l.draw();
                        }
                        if !waits && !held {
                            continue;
                        }
                        l
                    }
                    Came::Keys(k) => {
                        let mut l = self.lock();
                        l.ed.more(k.as_bytes());
                        l
                    }
                }
            };
            // (a descriptor below 0 is left out)
            #[cfg(unix)]
            let mut p = [0, RESIZED.get().map_or(-1, |p| p[0])].map(|fd| libc::pollfd { fd, events: libc::POLLIN, revents: 0 });
            // SAFETY: two descriptors, and a buffer of our own with its length
            #[cfg(unix)]
            let ready = unsafe { libc::poll(p.as_mut_ptr(), 2, if waits { 400 } else if held { 200 } else { -1 }) };
            #[cfg(unix)]
            if ready > 0 && p[1].revents != 0 {
                // (once the hand that drags its edge rests a moment)
                let mut moved = false;
                loop {
                    loop {
                        let n = unsafe { libc::read(p[1].fd, buf.as_mut_ptr().cast(), buf.len()) };
                        if n <= 0 {
                            break;
                        }
                        moved |= buf[..n as usize].contains(&b'r');
                    }
                    p[1].revents = 0;
                    if !moved || unsafe { libc::poll(&mut p[1], 1, 120) } <= 0 {
                        break;
                    }
                }
                let mut l = self.lock();
                if l.drawn.as_ref().is_some_and(|d| d.size != size()) {
                    l.draw();
                }
                continue;
            }
            #[cfg(unix)]
            let mut l = if ready == 0 {
                let mut l = self.lock();
                if waits {
                    l.ed.settle();
                }
                if held && l.unsure <= std::time::Instant::now() {
                    l.draw();
                }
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
                    Did::End if l.to == To::Steer && l.chat => {
                        l.goes = !l.goes;
                        let says = if l.goes { "  (Chuck leaves when this is done; Ctrl-D again: it stays; Ctrl-C stops the job)" } else { "  (Chuck stays)" };
                        l.quietly(says);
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
                        #[cfg(unix)]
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
                // (sent to the background, it leaves the terminal alone)
                if has_it() {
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
        l.careful();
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
            if std::mem::take(&mut l.goes) {
                return None;
            }
            // (sent in this very moment: nothing is sent while the line is held)
            if let Ok(t) = self.requests.lock().unwrap().try_recv() {
                if let Some(t) = &t {
                    err!("{prompt}{t}");
                }
                return t;
            }
            crate::job::over();
            (l.prompt, l.open) = (prompt.to_string(), true);
            l.mode();
            l.careful();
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

    #[test]
    fn the_cursor_is_drawn_where_it_is() {
        let c = |r: &str, col| with_cursor(r, col).replace("\x1b[7m", "[").replace("\x1b[27m", "]");
        assert_eq!((c("› abc", 2), c("› abc", 4), c("› abc", 5), c("  ", 2)), ("› [a]bc".into(), "› ab[c]".into(), "› abc[ ]".into(), "  [ ]".into()));
        // letters of two columns, an accent of its own, and colours before, after and around it
        assert_eq!((c("漢字x", 2), c("e\u{301}f", 0)), ("漢[字]x".into(), "[e\u{301}]f".into()));
        assert_eq!(c("\x1b[2m›\x1b[0m ab", 2), "\x1b[2m›\x1b[0m [a]b");
        assert_eq!(bare(&with_cursor("\x1b[2m›\x1b[0m a\x1b[2m[pasted]\x1b[0m", 3)), "› a[pasted]");
    }

    #[test]
    fn a_narrower_window_breaks_rows_into_more() {
        let rows = vec!["a".repeat(100), "  漢字漢字漢字".into(), "› ".to_string() + &"b".repeat(50)];
        assert_eq!(above(&rows, (2, 0), 200), 2);
        assert_eq!(above(&rows, (2, 0), 40), 3 + 1);
        // (13 columns of the second hold two blanks and five letters: one column stays empty)
        assert_eq!(above(&rows, (2, 0), 13), 8 + 2);
        assert_eq!((above(&rows, (2, 39), 40), above(&rows, (2, 40), 40), above(&rows, (2, 52), 40)), (4, 5, 5));
        assert_eq!((above(&rows, (0, 100), 50), above(&[], (0, 0), 0)), (2, 0));
    }
}
