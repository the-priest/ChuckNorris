//! What Chuck says in a terminal. Rust's own `println!` ends the program when it can't: when whoever reads it has left
//! (`chuck help | head -3`), when the log's disk is full, when the terminal was closed. A job goes on then, and is done;
//! what was only to be looked at says at the end that it couldn't be written.

use std::fmt::Arguments;
use std::io::{Error, ErrorKind, Write};
use std::sync::Mutex;

static OUT: Mutex<Option<String>> = Mutex::new(None);
static ERR: Mutex<Option<String>> = Mutex::new(None);

/// All of it, or why not. (One who asked not to be waited for is waited for: what it was given lies in a pipe that is
/// full, and it will come for it.)
#[cfg(windows)]
fn all(fd: i32, b: &[u8]) -> Result<(), Error> {
    // (Rust knows how to say more than Latin letters to a terminal there)
    if fd == 1 {
        let mut o = std::io::stdout().lock();
        o.write_all(b).and_then(|()| o.flush())
    } else {
        std::io::stderr().lock().write_all(b)
    }
}

/// All of it, or why not. (One who asked not to be waited for is waited for: what it was given lies in a pipe that is
/// full, and it will come for it.)
#[cfg(unix)]
fn all(fd: i32, mut b: &[u8]) -> Result<(), Error> {
    while !b.is_empty() {
        // SAFETY: what is written is ours, and as long as it says
        let n = unsafe { libc::write(fd, b.as_ptr().cast(), b.len()) };
        if n > 0 {
            b = &b[n as usize..];
            continue;
        }
        let e = Error::last_os_error();
        match e.kind() {
            _ if n == 0 => return Err(ErrorKind::WriteZero.into()),
            ErrorKind::Interrupted => {}
            ErrorKind::WouldBlock => {
                let mut p = libc::pollfd { fd, events: libc::POLLOUT, revents: 0 };
                // SAFETY: one descriptor, described above
                if unsafe { libc::poll(&mut p, 1, 60_000) } == 0 {
                    return Err(e);
                }
            }
            _ => return Err(e),
        }
    }
    Ok(())
}

/// To what `fd` is: 1, what was asked for; 2, what is said besides.
pub struct To(pub i32);

impl Write for To {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        let mut lost = if self.0 == 1 { &OUT } else { &ERR }.lock().unwrap_or_else(|e| e.into_inner());
        // (after that nothing more of it: half a line, and the rest of it later, is worse than none)
        if lost.is_none() {
            *lost = all(self.0, b).err().map(|e| if e.kind() == ErrorKind::BrokenPipe { String::new() } else { chuck_store::whole::plain(&e) });
        }
        Ok(b.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

pub fn put(fd: i32, a: Arguments, line: bool) {
    let s = format!("{a}{}", if line { "\n" } else { "" });
    let _ = To(fd).write(s.as_bytes());
}

/// How it ends: `code`, unless that says all is well and nothing of it arrived.
pub fn end(code: i32) -> ! {
    let lost = OUT.lock().unwrap_or_else(|e| e.into_inner()).clone().filter(|w| !w.is_empty());
    if let Some(why) = &lost {
        put(2, format_args!("chuck: not all of it could be written: {why}"), true);
    }
    std::process::exit(if code == 0 && lost.is_some() { 1 } else { code })
}

macro_rules! print {
    ($($t:tt)*) => { $crate::out::put(1, format_args!($($t)*), false) };
}
macro_rules! println {
    () => { $crate::out::put(1, format_args!(""), true) };
    ($($t:tt)*) => { $crate::out::put(1, format_args!($($t)*), true) };
}
macro_rules! eprint {
    ($($t:tt)*) => { $crate::out::put(2, format_args!($($t)*), false) };
}
macro_rules! eprintln {
    () => { $crate::out::put(2, format_args!(""), true) };
    ($($t:tt)*) => { $crate::out::put(2, format_args!($($t)*), true) };
}
