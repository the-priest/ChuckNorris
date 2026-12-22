//! The keyboard: lines typed while Chuck works, answers to its questions,
//! and secrets, which are never shown.

use std::io::{BufRead, IsTerminal, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Mutex, OnceLock};

pub fn fail(msg: &str) -> ! {
    echo(true);
    eprintln!("chuck: {msg}");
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
    let _ = std::io::stderr().flush();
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

/// Where the next line typed goes.
#[derive(Clone, Copy, PartialEq)]
pub enum To {
    /// Nothing runs: the next request.
    Request,
    /// To Chuck while it works.
    Steer,
    /// To the question it waits with.
    Answer,
}

type Line = Option<String>;

/// The one reader of the keyboard, for as long as the program runs.
#[derive(Clone)]
pub struct Keys {
    to: Arc<Mutex<(To, Option<Sender<String>>, Option<Sender<String>>)>>,
    requests: Arc<Mutex<Receiver<Line>>>,
}

impl Keys {
    pub fn start() -> Keys {
        let (tx, rx) = std::sync::mpsc::channel();
        let k = Keys { to: Arc::new(Mutex::new((To::Request, None, None))), requests: Arc::new(Mutex::new(rx)) };
        let to = k.to.clone();
        std::thread::spawn(move || {
            for l in std::io::stdin().lock().lines() {
                let Ok(l) = l else { break };
                echo(true);
                let mut t = to.lock().unwrap();
                match (t.0, &t.1, &t.2) {
                    (To::Answer, Some(a), _) => {
                        let _ = a.send(l);
                        t.0 = To::Steer;
                    }
                    (To::Steer, _, Some(s)) if !l.trim().is_empty() => {
                        let _ = s.send(l.trim().to_string());
                        eprintln!("  (told Chuck: it reads this before its next step)");
                    }
                    (To::Steer, _, Some(_)) => {}
                    _ => {
                        let _ = tx.send(Some(l.trim().to_string()));
                    }
                }
            }
            let _ = tx.send(None);
        });
        k
    }

    /// A job starts: who gets its answers, and what's said to it meanwhile.
    pub fn job(&self, answers: Sender<String>, steer: Sender<String>) {
        *self.to.lock().unwrap() = (To::Steer, Some(answers), Some(steer));
    }

    pub fn over(&self) {
        echo(true);
        *self.to.lock().unwrap() = (To::Request, None, None);
    }

    pub fn next_is(&self, to: To) {
        self.to.lock().unwrap().0 = to;
    }

    /// The next request. None: the input ended (Ctrl-D).
    pub fn request(&self, prompt: &str) -> Option<String> {
        eprint!("{prompt}");
        let _ = std::io::stderr().flush();
        self.requests.lock().unwrap().recv().ok().flatten()
    }
}
