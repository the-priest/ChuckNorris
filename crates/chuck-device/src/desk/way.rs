//! A Wayland desktop, spoken to directly: which monitors there are and where, the user's keyboard layout, and KDE's way for
//! a program it trusts to move the mouse and press keys (`org_kde_kwin_fake_input`, as KDE Connect does).

use super::keys::{layout, Made};
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom, Write};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// A monitor: its name, and where it is, in the desktop's own points.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Monitor {
    pub name: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

const DISPLAY: u32 = 1;
const REGISTRY: u32 = 2;

pub struct Way {
    s: UnixStream,
    next: u32,
    /// What came and isn't read yet, and the files that came with it.
    buf: Vec<u8>,
    fds: Vec<OwnedFd>,
    globals: Vec<(u32, String, u32)>,
    fake: Option<(u32, u32)>,
    outputs: HashMap<u32, Monitor>,
    /// xdg-output -> output.
    about: HashMap<u32, u32>,
    keyboard: u32,
    pub letters: HashMap<char, Made>,
    keymap: String,
    done: u32,
}

impl Way {
    pub fn open() -> Result<Way, String> {
        let name = std::env::var_os("WAYLAND_DISPLAY").filter(|v| !v.is_empty()).map(PathBuf::from).ok_or("this is no Wayland session")?;
        let at = if name.is_absolute() { name } else { PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").ok_or("XDG_RUNTIME_DIR isn't set")?).join(name) };
        let s = UnixStream::connect(&at).map_err(|e| format!("the desktop can't be reached: {e}"))?;
        let mut w = Way { s, next: 3, buf: vec![], fds: vec![], globals: vec![], fake: None, outputs: HashMap::new(), about: HashMap::new(), keyboard: 0, letters: HashMap::new(), keymap: String::new(), done: 0 };
        w.ask(DISPLAY, 1, &num(REGISTRY))?;
        w.settle()?;
        let has = |w: &Way, i: &str| w.globals.iter().find(|g| g.1 == i).cloned();
        for g in w.globals.clone().into_iter().filter(|g| g.1 == "wl_output") {
            let id = w.bind(&g, 2)?;
            w.outputs.insert(id, Monitor::default());
        }
        if let Some(g) = has(&w, "zxdg_output_manager_v1") {
            let m = w.bind(&g, 2)?;
            for o in w.outputs.keys().copied().collect::<Vec<_>>() {
                let id = w.id();
                w.about.insert(id, o);
                w.ask(m, 1, &[num(id), num(o)].concat())?;
            }
        }
        if let Some(g) = has(&w, "wl_seat") {
            let seat = w.bind(&g, 1)?;
            w.settle()?;
            let id = w.id();
            w.keyboard = id;
            w.ask(seat, 1, &num(id))?;
        }
        if let Some(g) = has(&w, "org_kde_kwin_fake_input") {
            let v = g.2.min(4);
            let id = w.bind(&g, 4)?;
            w.ask(id, 0, &[word("Chuck"), word("uses the mouse and keyboard for you")].concat())?;
            w.fake = Some((id, v));
        }
        w.settle()?;
        Ok(w)
    }

    /// May it use the mouse and the keyboard here?
    pub fn trusted(&self) -> bool {
        self.fake.is_some_and(|f| f.1 >= 4)
    }

    pub fn monitors(&self) -> Vec<Monitor> {
        let mut all: Vec<Monitor> = self.outputs.values().filter(|m| m.w > 0).cloned().collect();
        all.sort_by_key(|m| (m.x, m.y));
        all
    }

    /// The letters, when the user has more than one layout and `group` is the one in use.
    pub fn use_layout(&mut self, group: usize) {
        self.letters = layout(&self.keymap, group);
    }

    fn id(&mut self) -> u32 {
        self.next += 1;
        self.next - 1
    }

    fn bind(&mut self, g: &(u32, String, u32), most: u32) -> Result<u32, String> {
        let id = self.id();
        self.ask(REGISTRY, 0, &[&num(g.0)[..], &word(&g.1), &num(g.2.min(most)), &num(id)].concat())?;
        Ok(id)
    }

    fn ask(&mut self, object: u32, what: u16, args: &[u8]) -> Result<(), String> {
        let long = 8 + args.len() as u32;
        let m = [&num(object)[..], &num(long << 16 | u32::from(what)), args].concat();
        self.s.write_all(&m).map_err(|e| format!("the desktop hung up: {e}"))
    }

    /// Everything asked until now has been done.
    pub fn settle(&mut self) -> Result<(), String> {
        let id = self.id();
        self.ask(DISPLAY, 0, &num(id))?;
        let until = Instant::now() + Duration::from_secs(5);
        while self.done != id {
            self.read(until)?;
            while self.event()? {}
        }
        Ok(())
    }

    fn read(&mut self, until: Instant) -> Result<(), String> {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err("the desktop doesn't answer".into());
        }
        let _ = self.s.set_read_timeout(Some(left));
        let mut b = [0u8; 8192];
        let mut iov = libc::iovec { iov_base: b.as_mut_ptr().cast(), iov_len: b.len() };
        let mut room = [0u64; 32];
        // SAFETY: the message points at buffers that live until recvmsg returns; what files came are ours from then on.
        let n = unsafe {
            let mut msg: libc::msghdr = std::mem::zeroed();
            (msg.msg_iov, msg.msg_iovlen) = (&mut iov, 1);
            msg.msg_control = room.as_mut_ptr().cast();
            msg.msg_controllen = std::mem::size_of_val(&room) as _;
            let n = libc::recvmsg(self.s.as_raw_fd(), &mut msg, libc::MSG_CMSG_CLOEXEC);
            if n >= 0 {
                let mut c = libc::CMSG_FIRSTHDR(&msg);
                while !c.is_null() {
                    if (*c).cmsg_level == libc::SOL_SOCKET && (*c).cmsg_type == libc::SCM_RIGHTS {
                        let many = ((*c).cmsg_len as usize - libc::CMSG_LEN(0) as usize) / 4;
                        for i in 0..many {
                            let mut fd = -1i32;
                            std::ptr::copy_nonoverlapping(libc::CMSG_DATA(c).add(4 * i), (&raw mut fd).cast(), 4);
                            self.fds.push(OwnedFd::from_raw_fd(fd));
                        }
                    }
                    c = libc::CMSG_NXTHDR(&msg, c);
                }
            }
            n
        };
        match n {
            0 => Err("the desktop hung up".into()),
            n if n < 0 => {
                let e = std::io::Error::last_os_error();
                if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut | std::io::ErrorKind::Interrupted) { Ok(()) } else { Err(format!("the desktop hung up: {e}")) }
            }
            n => { self.buf.extend(&b[..n as usize]); Ok(()) }
        }
    }

    /// Take in one event. false: none is there.
    fn event(&mut self) -> Result<bool, String> {
        let at = |b: &[u8], i: usize| b.get(i..i + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().expect("four bytes")));
        if self.buf.len() < 8 {
            return Ok(false);
        }
        let (object, head) = (at(&self.buf, 0), at(&self.buf, 4));
        let (long, what) = ((head >> 16) as usize, head & 0xffff);
        if long < 8 {
            return Err("the desktop sent nonsense".into());
        }
        if self.buf.len() < long {
            return Ok(false);
        }
        let m: Vec<u8> = self.buf.drain(..long).skip(8).collect();
        let text = |i: usize| { let n = at(&m, i) as usize; m.get(i + 4..i + 3 + n).map(|b| String::from_utf8_lossy(b).into_owned()).unwrap_or_default() };
        match (object, what) {
            (DISPLAY, 0) => return Err(format!("the desktop refused: {}", text(8))),
            (REGISTRY, 0) => { let i = text(4); let v = at(&m, 4 + 4 + (i.len() + 1).next_multiple_of(4)); self.globals.push((at(&m, 0), i, v)) }
            (o, 0) if o == self.keyboard && o != 0 => {
                if !self.fds.is_empty() {
                    let mut f = std::fs::File::from(self.fds.remove(0));
                    let mut b = Vec::new();
                    let _ = f.seek(SeekFrom::Start(0));
                    let _ = (&mut f).take(u64::from(at(&m, 4)).min(1 << 24)).read_to_end(&mut b);
                    self.keymap = String::from_utf8_lossy(&b).trim_end_matches('\0').to_string();
                    self.letters = layout(&self.keymap, 0);
                }
            }
            (o, e) if self.outputs.contains_key(&o) => {
                let mon = self.outputs.get_mut(&o).expect("just seen");
                match e {
                    0 => (mon.x, mon.y) = (at(&m, 0) as i32, at(&m, 4) as i32),
                    1 if at(&m, 0) & 1 == 1 && mon.w == 0 => (mon.w, mon.h) = (at(&m, 4) as i32, at(&m, 8) as i32),
                    _ => {}
                }
            }
            (o, e) if self.about.contains_key(&o) => {
                let mon = self.outputs.get_mut(&self.about[&o]).expect("bound with it");
                match e {
                    0 => (mon.x, mon.y) = (at(&m, 0) as i32, at(&m, 4) as i32),
                    1 => (mon.w, mon.h) = (at(&m, 0) as i32, at(&m, 4) as i32),
                    3 => mon.name = text(0),
                    _ => {}
                }
            }
            // (the answer to a `sync`: it has no other event)
            (o, 0) if o >= 3 && m.len() == 4 => self.done = self.done.max(o),
            _ => {}
        }
        Ok(true)
    }

    fn does(&mut self, what: u16, args: &[u8]) -> Result<(), String> {
        let (id, _) = self.fake.ok_or("KDE doesn't let Chuck use the mouse and keyboard yet")?;
        self.ask(id, what, args)
    }
    pub fn nudge(&mut self, dx: f64, dy: f64) -> Result<(), String> { self.does(1, &[fixed(dx), fixed(dy)].concat()) }
    /// `button`: the kernel's number (272: left).
    pub fn button(&mut self, button: u32, down: bool) -> Result<(), String> { self.does(2, &[num(button), num(u32::from(down))].concat()) }
    /// `side`: to the side, not up and down. One notch of a wheel is 15.
    pub fn wheel(&mut self, side: bool, by: f64) -> Result<(), String> { self.does(3, &[num(u32::from(side)), fixed(by)].concat()) }
    pub fn point(&mut self, x: f64, y: f64) -> Result<(), String> { self.does(9, &[fixed(x), fixed(y)].concat()) }
    pub fn key(&mut self, code: u16, down: bool) -> Result<(), String> { self.does(10, &[num(u32::from(code)), num(u32::from(down))].concat()) }
}

fn num(n: u32) -> [u8; 4] {
    n.to_le_bytes()
}
fn fixed(n: f64) -> [u8; 4] {
    ((n * 256.0).round() as i32).to_le_bytes()
}
fn word(s: &str) -> Vec<u8> {
    let mut b = num(s.len() as u32 + 1).to_vec();
    b.extend(s.as_bytes());
    b.push(0);
    while !b.len().is_multiple_of(4) {
        b.push(0);
    }
    b
}
