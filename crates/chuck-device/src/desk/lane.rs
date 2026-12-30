//! Between a stage and the desktop its window is on. A desktop tells each window when to draw, and stops telling one that
//! can't be seen: put away, on another desktop, behind something. The X server of a stage then lets a game draw once in a
//! second, and a key that is tapped comes and goes between two pictures: nobody can play it. So what the two say to each
//! other goes through here, unchanged, and where the desktop keeps quiet the X server is told in its place to go on.

use std::collections::{HashMap, HashSet, VecDeque};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// What comes along in a message isn't handed on to programs we start.
#[cfg(target_os = "linux")]
pub(super) const CLOEXEC: i32 = libc::MSG_CMSG_CLOEXEC;
#[cfg(not(target_os = "linux"))]
pub(super) const CLOEXEC: i32 = 0;

const DISPLAY: u32 = 1;
/// So long without a word, and the desktop isn't showing the window.
const QUIET: Duration = Duration::from_millis(60);
/// How often it draws from then on.
const PACE: Duration = Duration::from_micros(16_667);

/// Where the desktop's own socket is.
pub fn socket() -> Result<PathBuf, String> {
    let name = std::env::var_os("WAYLAND_DISPLAY").filter(|v| !v.is_empty()).map(PathBuf::from).ok_or("this is no Wayland session")?;
    Ok(if name.is_absolute() { name } else { PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR").ok_or("XDG_RUNTIME_DIR isn't set")?).join(name) })
}

/// A line to the desktop, for one program: this end is handed to it.
pub fn to_the_desktop() -> Result<UnixStream, String> {
    let desktop = UnixStream::connect(socket()?).map_err(|e| format!("the desktop can't be reached: {e}"))?;
    let (ours, theirs) = UnixStream::pair().map_err(|e| e.to_string())?;
    std::thread::Builder::new().name("chuck-lane".into()).spawn(move || run(&ours, &desktop)).map_err(|e| e.to_string())?;
    Ok(theirs)
}

fn run(program: &UnixStream, desktop: &UnixStream) {
    let (mut up, mut down, mut lane) = (Way::default(), Way::default(), Lane::default());
    loop {
        let wait = lane.next(Instant::now()).map_or(-1, |d| d.as_micros().div_ceil(1000) as i32);
        let mut p = [libc::pollfd { fd: program.as_raw_fd(), events: libc::POLLIN, revents: 0 }, libc::pollfd { fd: desktop.as_raw_fd(), events: libc::POLLIN, revents: 0 }];
        // SAFETY: two entries that live until it returns.
        if unsafe { libc::poll(p.as_mut_ptr(), 2, wait) } < 0 && std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
            break;
        }
        let now = Instant::now();
        if p[0].revents != 0 {
            if !up.read(program.as_raw_fd()) { break }
            while let Some(m) = up.message() { lane.asked(m, now, &mut up.out) }
            if !up.send(desktop.as_raw_fd()) { break }
        }
        if p[1].revents != 0 {
            if !down.read(desktop.as_raw_fd()) { break }
            while let Some(m) = down.message() { lane.told(m, &mut down.out) }
        }
        lane.due(Instant::now(), &mut down.out);
        if !down.send(program.as_raw_fd()) { break }
    }
    let _ = (program.shutdown(std::net::Shutdown::Both), desktop.shutdown(std::net::Shutdown::Both));
}

/// One direction: what came, whole messages of it that go on, and the files that go with them.
#[derive(Default)]
struct Way {
    buf: Vec<u8>,
    at: usize,
    fds: VecDeque<OwnedFd>,
    out: Vec<u8>,
}

fn num(b: &[u8], at: usize) -> u32 {
    b.get(at..at + 4).map_or(0, |b| u32::from_ne_bytes([b[0], b[1], b[2], b[3]]))
}

/// As much as one message of a Wayland socket can carry.
const FILES: usize = 28;

impl Way {
    /// false: nobody is there any more.
    fn read(&mut self, from: RawFd) -> bool {
        self.buf.drain(..std::mem::take(&mut self.at));
        let mut b = [0u8; 16384];
        let mut iov = libc::iovec { iov_base: b.as_mut_ptr().cast(), iov_len: b.len() };
        let mut room = [0u64; 32];
        // SAFETY: the message points at buffers that live until recvmsg returns; what files came are ours from then on.
        unsafe {
            let mut msg: libc::msghdr = std::mem::zeroed();
            (msg.msg_iov, msg.msg_iovlen) = (&mut iov, 1);
            msg.msg_control = room.as_mut_ptr().cast();
            msg.msg_controllen = std::mem::size_of_val(&room) as _;
            let n = libc::recvmsg(from, &mut msg, CLOEXEC);
            if n < 0 {
                return std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted;
            }
            let mut c = libc::CMSG_FIRSTHDR(&msg);
            while !c.is_null() {
                if (*c).cmsg_level == libc::SOL_SOCKET && (*c).cmsg_type == libc::SCM_RIGHTS {
                    let many = ((*c).cmsg_len as usize - libc::CMSG_LEN(0) as usize) / 4;
                    let data = libc::CMSG_DATA(c).cast::<RawFd>();
                    self.fds.extend((0..many).map(|i| OwnedFd::from_raw_fd(data.add(i).read_unaligned())));
                }
                c = libc::CMSG_NXTHDR(&msg, c);
            }
            self.buf.extend_from_slice(&b[..n as usize]);
            n > 0
        }
    }

    fn message(&mut self) -> Option<Vec<u8>> {
        let b = &self.buf[self.at..];
        let long = (num(b, 4) >> 16) as usize;
        if b.len() < 8 || b.len() < long {
            return None;
        }
        // (one that says it is shorter than its own head is none: passed on as it is)
        let long = if long < 8 { b.len() } else { long };
        let m = b[..long].to_vec();
        self.at += long;
        Some(m)
    }

    fn send(&mut self, to: RawFd) -> bool {
        let mut b = std::mem::take(&mut self.out);
        let mut from = 0;
        while from < b.len() {
            let files: Vec<OwnedFd> = self.fds.drain(..self.fds.len().min(FILES)).collect();
            let raw: Vec<RawFd> = files.iter().map(AsRawFd::as_raw_fd).collect();
            // (more files than go with one: a little at a time, so that all are there before their words end)
            let end = if self.fds.is_empty() { b.len() } else { from + 1 };
            let mut iov = libc::iovec { iov_base: b[from..end].as_mut_ptr().cast(), iov_len: end - from };
            let mut room = [0u64; 32];
            // SAFETY: the message points at what lives until sendmsg returns; the room is aligned and large enough for FILES.
            let n = unsafe {
                let mut msg: libc::msghdr = std::mem::zeroed();
                (msg.msg_iov, msg.msg_iovlen) = (&mut iov, 1);
                if !raw.is_empty() {
                    let bytes = std::mem::size_of_val(&raw[..]) as u32;
                    msg.msg_control = room.as_mut_ptr().cast();
                    msg.msg_controllen = libc::CMSG_SPACE(bytes) as _;
                    let c = libc::CMSG_FIRSTHDR(&msg);
                    ((*c).cmsg_level, (*c).cmsg_type) = (libc::SOL_SOCKET, libc::SCM_RIGHTS);
                    (*c).cmsg_len = libc::CMSG_LEN(bytes) as _;
                    std::ptr::copy_nonoverlapping(raw.as_ptr(), libc::CMSG_DATA(c).cast::<RawFd>(), raw.len());
                }
                libc::sendmsg(to, &msg, libc::MSG_NOSIGNAL)
            };
            if n < 0 {
                if std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted { return false }
                files.into_iter().rev().for_each(|f| self.fds.push_front(f));
                continue;
            }
            from += n as usize;
        }
        b.clear();
        self.out = b;
        true
    }
}

/// What is known of the talk between the two: who is a surface, and which of them waits for a word to go on.
#[derive(Default)]
struct Lane {
    registries: HashSet<u32>,
    makers: HashSet<u32>,
    surfaces: HashSet<u32>,
    /// A question to the desktop when to draw next that it hasn't answered: -> its surface, since when, told by us meanwhile.
    open: HashMap<u32, (u32, Instant, bool)>,
    /// Questions we answer ourselves, at that time. The desktop only hears of the number (as something it answers at once).
    ours: HashMap<u32, Instant>,
    /// Those of them that the desktop is done with.
    free: HashSet<u32>,
}

fn said(object: u32, what: u32, arg: u32) -> [u8; 12] {
    let mut m = [0; 12];
    m[..4].copy_from_slice(&object.to_ne_bytes());
    m[4..8].copy_from_slice(&(12 << 16 | what).to_ne_bytes());
    m[8..].copy_from_slice(&arg.to_ne_bytes());
    m
}

impl Lane {
    /// What the program asks of the desktop.
    fn asked(&mut self, m: Vec<u8>, now: Instant, out: &mut Vec<u8>) {
        let (who, what, arg) = (num(&m, 0), num(&m, 4) & 0xffff, num(&m, 8));
        if who == DISPLAY && what == 1 {
            self.registries.insert(arg);
        } else if what == 0 && self.registries.contains(&who) {
            // bind: a number, what it is called, its version, the new object's number
            let long = num(&m, 12) as usize;
            if m.get(16..(16 + long).saturating_sub(1)) == Some(b"wl_compositor") { self.makers.insert(num(&m, m.len() - 4)); }
        } else if what == 0 && self.makers.contains(&who) {
            self.surfaces.insert(arg);
        } else if self.surfaces.contains(&who) {
            if what == 0 {
                self.surfaces.remove(&who);
                self.open.retain(|_, o| o.0 != who);
            } else if what == 3 {
                // "tell me when to draw": while an old one of these lies there, the desktop isn't bothered with more
                if self.open.values().any(|o| o.0 == who && o.2) {
                    self.ours.insert(arg, now + PACE);
                    out.extend(said(DISPLAY, 0, arg));
                    return;
                }
                self.open.insert(arg, (who, now, false));
            }
        }
        out.extend(m);
    }

    /// What the desktop tells the program.
    fn told(&mut self, m: Vec<u8>, out: &mut Vec<u8>) {
        let (who, what, arg) = (num(&m, 0), num(&m, 4) & 0xffff, num(&m, 8));
        if who == DISPLAY && what == 1 {
            // a number is free again: not before we have used it ourselves
            if self.ours.contains_key(&arg) {
                self.free.insert(arg);
                return;
            }
            self.surfaces.remove(&arg);
            self.makers.remove(&arg);
            self.open.remove(&arg);
        } else if what == 0 && self.ours.contains_key(&who) {
            return;
        } else if what == 0 && self.open.remove(&who).is_some_and(|o| o.2) {
            return; // (it was told long ago)
        }
        out.extend(m);
    }

    /// Whoever has waited long enough is told by us.
    fn due(&mut self, now: Instant, out: &mut Vec<u8>) {
        let time = clock();
        for (id, o) in self.open.iter_mut().filter(|(_, o)| !o.2 && now >= o.1 + QUIET) {
            o.2 = true;
            out.extend(said(*id, 0, time));
        }
        let ready: Vec<u32> = self.ours.iter().filter(|(id, at)| now >= **at && self.free.contains(id)).map(|(id, _)| *id).collect();
        for id in ready {
            self.ours.remove(&id);
            self.free.remove(&id);
            out.extend(said(id, 0, time));
            out.extend(said(DISPLAY, 1, id));
        }
    }

    /// How long until somebody has to be told.
    fn next(&self, now: Instant) -> Option<Duration> {
        let late = self.open.values().filter(|o| !o.2).map(|o| o.1 + QUIET);
        late.chain(self.ours.iter().filter(|(id, _)| self.free.contains(id)).map(|(_, at)| *at)).min().map(|t| t.saturating_duration_since(now))
    }
}

/// Milliseconds, as the desktop counts them.
fn clock() -> u32 {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    // SAFETY: it fills in what it is given.
    unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut t) };
    (t.tv_sec as u64 * 1000 + t.tv_nsec as u64 / 1_000_000) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(who: u32, what: u32, args: &[u32]) -> Vec<u8> {
        let mut m = [who.to_ne_bytes(), (((8 + args.len() * 4) as u32) << 16 | what).to_ne_bytes()].concat();
        args.iter().for_each(|a| m.extend(a.to_ne_bytes()));
        m
    }

    fn known() -> Lane {
        let mut l = Lane::default();
        let (now, mut out) = (Instant::now(), vec![]);
        l.asked(ask(1, 1, &[2]), now, &mut out);
        let name = b"wl_compositor\0\0\0";
        let words: Vec<u32> = name.chunks(4).map(|c| num(c, 0)).collect();
        l.asked(ask(2, 0, &[&[7, 14][..], &words, &[5, 3]].concat()), now, &mut out);
        l.asked(ask(3, 0, &[4]), now, &mut out);
        assert_eq!((l.surfaces.contains(&4), l.surfaces.len()), (true, 1));
        l
    }

    /// A window that is seen: every word goes through as it was. One that isn't: told by us, and the desktop isn't flooded.
    #[test]
    fn a_window_nobody_sees_is_told_to_go_on() {
        let mut l = known();
        let now = Instant::now();
        let (mut up, mut down) = (vec![], vec![]);
        l.asked(ask(4, 3, &[10]), now, &mut up);
        assert_eq!(up, ask(4, 3, &[10]));
        l.told(ask(10, 0, &[99]), &mut down);
        assert_eq!(down, ask(10, 0, &[99]));
        assert!(l.next(now).is_none(), "nothing is waited for");
        // the desktop keeps quiet now
        (up, down) = (vec![], vec![]);
        l.asked(ask(4, 3, &[11]), now, &mut up);
        l.due(now + QUIET / 2, &mut down);
        assert!(down.is_empty() && l.next(now).is_some());
        l.due(now + QUIET, &mut down);
        assert_eq!((num(&down, 0), num(&down, 4) & 0xffff, down.len()), (11, 0, 12));
        // the next one: the desktop hears of the number only, and gives it back at once; the program hears at its time
        (up, down) = (vec![], vec![]);
        l.asked(ask(4, 3, &[12]), now, &mut up);
        assert_eq!(up, ask(1, 0, &[12]));
        l.told(ask(12, 0, &[1]), &mut down);
        l.told(ask(1, 1, &[12]), &mut down);
        l.due(now, &mut down);
        assert!(down.is_empty());
        l.due(now + PACE, &mut down);
        assert_eq!((num(&down, 0), &down[12..]), (12, &ask(1, 1, &[12])[..]));
        // it is seen again: the old answer has been given already, and from then on it is the desktop's
        (up, down) = (vec![], vec![]);
        l.told(ask(11, 0, &[7]), &mut down);
        assert!(down.is_empty());
        l.asked(ask(4, 3, &[13]), now, &mut up);
        assert_eq!(up, ask(4, 3, &[13]));
        // a surface that goes takes its questions with it
        l.asked(ask(4, 0, &[]), now, &mut up);
        assert!(l.next(now).is_none() && l.surfaces.is_empty());
    }

    /// Words and files come out as they went in, however they were cut.
    #[test]
    fn nothing_is_lost_on_the_way() {
        use std::io::{Read, Seek, Write};
        let (a, mut a2) = UnixStream::pair().unwrap();
        let (b, b2) = UnixStream::pair().unwrap();
        let t = std::thread::spawn(move || run(&a, &b));
        let m = ask(50, 9, &(0..3000).collect::<Vec<u32>>());
        a2.write_all(&m[..5]).unwrap();
        std::thread::sleep(Duration::from_millis(20));
        let file = std::env::temp_dir().join(format!("chuck-lane-{}", std::process::id()));
        let mut f = std::fs::File::options().create(true).truncate(true).read(true).write(true).open(&file).unwrap();
        f.write_all(b"a file").unwrap();
        let mut w = Way { out: m[5..].to_vec(), ..Default::default() };
        w.fds.extend((0..40).map(|_| OwnedFd::from(f.try_clone().unwrap())));
        assert!(w.send(a2.as_raw_fd()));
        let mut r = Way::default();
        while r.buf.len() < m.len() { assert!(r.read(b2.as_raw_fd())); }
        assert!(r.buf == m);
        assert_eq!(r.fds.len(), 40);
        let mut g = std::fs::File::from(r.fds.pop_back().unwrap());
        let mut s = String::new();
        g.rewind().unwrap();
        g.read_to_string(&mut s).unwrap();
        assert_eq!(s, "a file");
        drop(a2);
        t.join().unwrap();
        let _ = std::fs::remove_file(&file);
    }
}
