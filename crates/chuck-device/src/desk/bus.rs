//! The desktop's session bus (D-Bus), as much of it as a desktop is asked through: a call with its answer, a file handed
//! along, a signal waited for. Calls go out one at a time.

use std::io::{Read, Write};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

/// A value, as the bus knows them.
#[derive(Clone, Debug, PartialEq)]
pub enum V {
    Bool(bool),
    I32(i32),
    U32(u32),
    I64(i64),
    U64(u64),
    F64(f64),
    Str(String),
    Path(String),
    /// The number of a file handed along.
    Fd(u32),
    /// In a list of anything: what it is, inside.
    Var(Box<V>),
    /// `a{sv}`.
    Dict(Vec<(String, V)>),
    /// A list, or a tuple.
    List(Vec<V>),
}

impl V {
    pub fn str(&self) -> &str {
        match self { V::Str(s) | V::Path(s) => s, V::Var(v) => v.str(), _ => "" }
    }
    pub fn num(&self) -> Option<f64> {
        Some(match self { V::I32(n) => f64::from(*n), V::U32(n) | V::Fd(n) => f64::from(*n), V::I64(n) => *n as f64, V::U64(n) => *n as f64, V::F64(n) => *n, V::Var(v) => return v.num(), _ => return None })
    }
    pub fn yes(&self) -> bool {
        match self { V::Bool(b) => *b, V::Var(v) => v.yes(), _ => false }
    }
    /// One entry of a dictionary.
    pub fn get(&self, key: &str) -> Option<&V> {
        match self {
            V::Dict(d) => d.iter().find(|(k, _)| k == key).map(|(_, v)| match v { V::Var(v) => &**v, v => v }),
            V::Var(v) => v.get(key),
            _ => None,
        }
    }
    pub fn list(&self) -> &[V] {
        match self { V::List(l) => l, V::Var(v) => v.list(), _ => &[] }
    }

    fn sig(&self) -> &'static str {
        match self {
            V::Bool(_) => "b", V::I32(_) => "i", V::U32(_) => "u", V::I64(_) => "x", V::U64(_) => "t", V::F64(_) => "d", V::Str(_) => "s", V::Path(_) => "o", V::Fd(_) => "h",
            V::Var(_) => "v", V::Dict(_) => "a{sv}", V::List(_) => "as",
        }
    }

    fn put(&self, b: &mut Vec<u8>) {
        match self {
            V::Bool(x) => word(b, u32::from(*x)),
            V::I32(x) => word(b, *x as u32),
            V::U32(x) | V::Fd(x) => word(b, *x),
            V::I64(x) => { pad(b, 8); b.extend(x.to_le_bytes()) }
            V::U64(x) => { pad(b, 8); b.extend(x.to_le_bytes()) }
            V::F64(x) => { pad(b, 8); b.extend(x.to_le_bytes()) }
            V::Str(s) | V::Path(s) => text(b, s),
            V::Var(v) => { sign(b, v.sig()); v.put(b) }
            V::Dict(d) => array(b, 8, |b| for (k, v) in d {
                pad(b, 8);
                text(b, k);
                match v { V::Var(_) => v.put(b), v => { sign(b, v.sig()); v.put(b) } }
            }),
            V::List(l) => array(b, 4, |b| l.iter().for_each(|v| v.put(b))),
        }
    }
}

impl From<&str> for V {
    fn from(s: &str) -> V { V::Str(s.into()) }
}

fn pad(b: &mut Vec<u8>, to: usize) {
    while !b.len().is_multiple_of(to) {
        b.push(0);
    }
}
fn word(b: &mut Vec<u8>, n: u32) {
    pad(b, 4);
    b.extend(n.to_le_bytes());
}
fn text(b: &mut Vec<u8>, s: &str) {
    word(b, s.len() as u32);
    b.extend(s.as_bytes());
    b.push(0);
}
fn sign(b: &mut Vec<u8>, s: &str) {
    b.push(s.len() as u8);
    b.extend(s.as_bytes());
    b.push(0);
}
fn array(b: &mut Vec<u8>, each: usize, fill: impl FnOnce(&mut Vec<u8>)) {
    word(b, 0);
    let at = b.len() - 4;
    pad(b, each);
    let from = b.len();
    fill(b);
    let n = (b.len() - from) as u32;
    b[at..at + 4].copy_from_slice(&n.to_le_bytes());
}

/// What came, read by its signature.
struct Reader<'a> {
    b: &'a [u8],
    at: usize,
    big: bool,
}

impl Reader<'_> {
    fn pad(&mut self, to: usize) {
        self.at = self.at.next_multiple_of(to);
    }
    fn take(&mut self, n: usize) -> Option<&[u8]> {
        let r = self.b.get(self.at..self.at.checked_add(n)?)?;
        self.at += n;
        Some(r)
    }
    fn word(&mut self) -> Option<u32> {
        self.pad(4);
        let big = self.big;
        let b: [u8; 4] = self.take(4)?.try_into().ok()?;
        Some(if big { u32::from_be_bytes(b) } else { u32::from_le_bytes(b) })
    }
    fn long(&mut self) -> Option<u64> {
        self.pad(8);
        let big = self.big;
        let b: [u8; 8] = self.take(8)?.try_into().ok()?;
        Some(if big { u64::from_be_bytes(b) } else { u64::from_le_bytes(b) })
    }
    fn text(&mut self) -> Option<String> {
        let n = self.word()? as usize;
        let s = String::from_utf8_lossy(self.take(n)?).into_owned();
        self.take(1)?;
        Some(s)
    }
    fn sig(&mut self) -> Option<String> {
        let n = self.take(1)?[0] as usize;
        let s = String::from_utf8_lossy(self.take(n)?).into_owned();
        self.take(1)?;
        Some(s)
    }

    fn value(&mut self, sig: &str, deep: u8) -> Option<V> {
        if deep > 24 {
            return None;
        }
        Some(match sig.as_bytes().first()? {
            b'y' => V::U32(u32::from(self.take(1)?[0])),
            b'b' => V::Bool(self.word()? != 0),
            b'n' | b'q' => { self.pad(2); let big = self.big; let b: [u8; 2] = self.take(2)?.try_into().ok()?; let n = if big { u16::from_be_bytes(b) } else { u16::from_le_bytes(b) }; if sig.starts_with('n') { V::I32(i32::from(n as i16)) } else { V::U32(u32::from(n)) } }
            b'i' => V::I32(self.word()? as i32),
            b'u' => V::U32(self.word()?),
            b'h' => V::Fd(self.word()?),
            b'x' => V::I64(self.long()? as i64),
            b't' => V::U64(self.long()?),
            b'd' => V::F64(f64::from_bits(self.long()?)),
            b's' => V::Str(self.text()?),
            b'o' => V::Path(self.text()?),
            b'g' => V::Str(self.sig()?),
            b'v' => { let s = self.sig()?; V::Var(Box::new(self.value(&s, deep + 1)?)) }
            b'(' => { self.pad(8); V::List(self.all(&sig[1..sig.len() - 1], deep + 1)?) }
            b'a' => {
                let of = &sig[1..];
                let n = self.word()? as usize;
                self.pad(match of.as_bytes().first()? { b'(' | b'{' | b'x' | b't' | b'd' => 8, b'n' | b'q' => 2, b'y' | b'g' | b'v' => 1, _ => 4 });
                let end = self.at.checked_add(n).filter(|e| *e <= self.b.len())?;
                if let Some(kv) = of.strip_prefix('{').and_then(|o| o.strip_suffix('}')) {
                    let mut d = Vec::new();
                    while self.at < end {
                        self.pad(8);
                        let mut l = self.all(kv, deep + 1)?.into_iter();
                        let (k, v) = (l.next()?, l.next()?);
                        d.push((match k { V::Str(s) | V::Path(s) => s, k => k.num().map(|n| n.to_string()).unwrap_or_default() }, v));
                    }
                    V::Dict(d)
                } else {
                    let mut l = Vec::new();
                    while self.at < end {
                        l.push(self.value(of, deep + 1)?);
                    }
                    V::List(l)
                }
            }
            _ => return None,
        })
    }

    fn all(&mut self, sig: &str, deep: u8) -> Option<Vec<V>> {
        let (mut out, mut rest) = (Vec::new(), sig);
        while !rest.is_empty() {
            let n = one(rest)?;
            out.push(self.value(&rest[..n], deep)?);
            rest = &rest[n..];
        }
        Some(out)
    }
}

/// How long the first type of a signature is.
fn one(sig: &str) -> Option<usize> {
    let b = sig.as_bytes();
    Some(match b.first()? {
        b'a' => 1 + one(&sig[1..])?,
        b'(' | b'{' => {
            let mut open = 0;
            1 + b.iter().position(|c| { open += match c { b'(' | b'{' => 1, b')' | b'}' => -1, _ => 0 }; open == 0 })?
        }
        _ => 1,
    })
}

/// A message that came in.
#[derive(Debug, Default)]
struct Came {
    kind: u8,
    answers: u32,
    path: String,
    member: String,
    error: String,
    body: Vec<V>,
}

/// A line to the session bus.
pub struct Bus {
    s: UnixStream,
    n: u32,
    /// Its own name there (`:1.42`).
    pub name: String,
    /// Signals that came while something else was waited for: (path, member, what they say).
    signals: Vec<(String, String, Vec<V>)>,
}

impl Bus {
    pub fn session() -> Result<Bus, String> {
        let at = std::env::var("DBUS_SESSION_BUS_ADDRESS").ok().filter(|a| !a.is_empty())
            .or_else(|| std::env::var("XDG_RUNTIME_DIR").ok().map(|d| format!("unix:path={d}/bus"))).ok_or("this session has no bus")?;
        let mut why = "its address can't be read".to_string();
        for a in at.split(';').filter_map(|a| a.strip_prefix("unix:")) {
            let part = |k: &str| a.split(',').find_map(|p| p.strip_prefix(k)).map(unescaped);
            let s = if let Some(p) = part("path=") {
                UnixStream::connect(p)
            } else if let Some(p) = part("abstract=") {
                #[cfg(target_os = "linux")]
                use std::os::linux::net::SocketAddrExt;
                #[cfg(target_os = "linux")]
                let s = std::os::unix::net::SocketAddr::from_abstract_name(p).and_then(|a| UnixStream::connect_addr(&a));
                #[cfg(not(target_os = "linux"))]
                let s = { let _ = p; Err(std::io::ErrorKind::Unsupported.into()) };
                s
            } else {
                continue;
            };
            match s.map_err(|e| e.to_string()).and_then(Bus::greet) {
                Ok(b) => return Ok(b),
                Err(e) => why = e,
            }
        }
        Err(format!("the session bus can't be reached: {why}"))
    }

    fn greet(mut s: UnixStream) -> Result<Bus, String> {
        s.set_read_timeout(Some(Duration::from_secs(5))).map_err(|e| e.to_string())?;
        // SAFETY: asks who this is, and can't fail.
        let uid = unsafe { libc::getuid() }.to_string();
        let hex: String = uid.bytes().map(|b| format!("{b:02x}")).collect();
        s.write_all(format!("\0AUTH EXTERNAL {hex}\r\n").as_bytes()).map_err(|e| e.to_string())?;
        let mut line = || -> Result<String, String> {
            let (mut l, mut c) = (Vec::new(), [0u8]);
            while !l.ends_with(b"\r\n") && l.len() < 4096 {
                s.read_exact(&mut c).map_err(|e| e.to_string())?;
                l.push(c[0]);
            }
            Ok(String::from_utf8_lossy(&l).trim().to_string())
        };
        let ok = line()?;
        if !ok.starts_with("OK") {
            return Err(format!("it said {ok}"));
        }
        s.write_all(b"NEGOTIATE_UNIX_FD\r\n").map_err(|e| e.to_string())?;
        let mut c = [0u8];
        let mut l = Vec::new();
        while !l.ends_with(b"\r\n") {
            s.read_exact(&mut c).map_err(|e| e.to_string())?;
            l.push(c[0]);
        }
        s.write_all(b"BEGIN\r\n").map_err(|e| e.to_string())?;
        let mut b = Bus { s, n: 0, name: String::new(), signals: Vec::new() };
        b.name = b.call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus.Hello", "", &[], None)?.first().map(|v| v.str().to_string()).unwrap_or_default();
        Ok(b)
    }

    /// Ask `method` (`org.kde.KWin.ScreenShot2.CaptureWindow`) of who is called `to`; `fd` goes along as file 0.
    pub fn call(&mut self, to: &str, path: &str, method: &str, sig: &str, args: &[V], fd: Option<RawFd>) -> Result<Vec<V>, String> {
        self.call_within(Duration::from_secs(5), to, path, method, sig, args, fd)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn call_within(&mut self, most: Duration, to: &str, path: &str, method: &str, sig: &str, args: &[V], fd: Option<RawFd>) -> Result<Vec<V>, String> {
        let n = self.send(to, path, method, sig, args, fd)?;
        let until = Instant::now() + most;
        loop {
            let m = self.next(until)?.ok_or_else(|| format!("{method}: no answer"))?;
            match m.kind {
                2 if m.answers == n => return Ok(m.body),
                3 if m.answers == n => return Err(match m.body.first().map(V::str) { Some(t) if !t.is_empty() => t.to_string(), _ => m.error }),
                // (somebody may call us, too: a script inside KWin tells what it found that way)
                1 | 4 => self.keep(m),
                _ => {}
            }
        }
    }

    /// The same, without waiting for what it says to it.
    pub fn tell(&mut self, to: &str, path: &str, method: &str, sig: &str, args: &[V]) -> Result<(), String> {
        self.send(to, path, method, sig, args, None).map(|_| ())
    }

    fn keep(&mut self, m: Came) {
        self.signals.push((m.path, m.member, m.body));
        if self.signals.len() > 200 {
            self.signals.remove(0);
        }
    }

    /// The signal `member` from `path`.
    pub fn signal(&mut self, path: &str, member: &str, most: Duration, stop: &dyn Fn() -> bool) -> Result<Option<Vec<V>>, String> {
        let until = Instant::now() + most;
        loop {
            if let Some(i) = self.signals.iter().position(|s| s.0 == path && s.1 == member) {
                return Ok(Some(self.signals.remove(i).2));
            }
            if stop() || Instant::now() >= until {
                return Ok(None);
            }
            if let Some(m) = self.next(until.min(Instant::now() + Duration::from_millis(200)))?.filter(|m| m.kind == 4 || m.kind == 1) {
                self.keep(m);
            }
        }
    }

    fn send(&mut self, to: &str, path: &str, method: &str, sig: &str, args: &[V], fd: Option<RawFd>) -> Result<u32, String> {
        let (iface, member) = method.rsplit_once('.').ok_or("a method needs its interface")?;
        self.n += 1;
        let mut body = Vec::new();
        args.iter().for_each(|a| a.put(&mut body));
        let mut m = vec![b'l', 1, 0, 1];
        word(&mut m, body.len() as u32);
        word(&mut m, self.n);
        array(&mut m, 8, |b| {
            let mut field = |code: u8, sig: &str, put: &dyn Fn(&mut Vec<u8>)| { pad(b, 8); b.push(code); sign(b, sig); put(b) };
            field(1, "o", &|b| text(b, path));
            field(2, "s", &|b| text(b, iface));
            field(3, "s", &|b| text(b, member));
            field(6, "s", &|b| text(b, to));
            if !sig.is_empty() { field(8, "g", &|b| sign(b, sig)) }
            if fd.is_some() { field(9, "u", &|b| word(b, 1)) }
        });
        pad(&mut m, 8);
        m.extend(body);
        let gone = |e: std::io::Error| format!("the session bus is gone: {e}");
        match fd {
            None => self.s.write_all(&m).map_err(gone)?,
            Some(fd) => {
                let sent = with_fd(self.s.as_raw_fd(), &m, fd).map_err(gone)?;
                self.s.write_all(&m[sent..]).map_err(gone)?;
            }
        }
        Ok(self.n)
    }

    /// The next message, or None when `until` has come.
    fn next(&mut self, until: Instant) -> Result<Option<Came>, String> {
        let mut head = [0u8; 16];
        if !self.fill(&mut head, until, true)? {
            return Ok(None);
        }
        let big = head[0] == b'B';
        let at = |i: usize| { let b: [u8; 4] = head[i..i + 4].try_into().expect("four bytes"); (if big { u32::from_be_bytes(b) } else { u32::from_le_bytes(b) }) as usize };
        let (body, fields) = (at(4), at(12));
        if body > 1 << 27 || fields > 1 << 26 {
            return Err("the session bus sent nonsense".into());
        }
        let mut rest = vec![0u8; fields.next_multiple_of(8) + body];
        self.fill(&mut rest, Instant::now() + Duration::from_secs(5), false)?;
        let mut all = head.to_vec();
        all.extend(rest);
        let mut m = Came { kind: head[1], ..Default::default() };
        let mut sig = String::new();
        let mut r = Reader { b: &all, at: 12, big };
        for f in r.value("a(yv)", 0).unwrap_or(V::List(vec![])).list() {
            let [code, v] = f.list() else { continue };
            match code.num().unwrap_or(0.0) as u8 {
                1 => m.path = v.str().into(),
                3 => m.member = v.str().into(),
                4 => m.error = v.str().into(),
                5 => m.answers = v.num().unwrap_or(0.0) as u32,
                8 => sig = v.str().into(),
                _ => {}
            }
        }
        let mut r = Reader { b: &all[16 + fields.next_multiple_of(8)..], at: 0, big };
        m.body = r.all(&sig, 0).unwrap_or_default();
        Ok(Some(m))
    }

    /// Read all of `b`. false: nothing had come by `until`.
    fn fill(&mut self, b: &mut [u8], until: Instant, may_wait: bool) -> Result<bool, String> {
        let mut had = 0;
        while had < b.len() {
            let left = until.saturating_duration_since(Instant::now()).max(Duration::from_millis(1));
            let _ = self.s.set_read_timeout(Some(left));
            match self.s.read(&mut b[had..]) {
                Ok(0) => return Err("the session bus hung up".into()),
                Ok(n) => had += n,
                Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut | std::io::ErrorKind::Interrupted) => {
                    if had == 0 && may_wait && Instant::now() >= until {
                        return Ok(false);
                    }
                    if Instant::now() >= until + Duration::from_secs(5) {
                        return Err("the session bus went silent in the middle of a word".into());
                    }
                }
                Err(e) => return Err(format!("the session bus is gone: {e}")),
            }
        }
        Ok(true)
    }
}

/// `%20` in an address.
fn unescaped(s: &str) -> String {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < b.len() {
        match (b[i], s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(c)) => { out.push(c); i += 3 }
            (c, _) => { out.push(c); i += 1 }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Send, with an open file.
fn with_fd(socket: RawFd, data: &[u8], fd: RawFd) -> std::io::Result<usize> {
    let mut iov = libc::iovec { iov_base: data.as_ptr() as *mut _, iov_len: data.len() };
    let mut room = [0u64; 8];
    // SAFETY: the message points at what lives until sendmsg returns; the room is aligned and large enough for one file.
    unsafe {
        let mut msg: libc::msghdr = std::mem::zeroed();
        (msg.msg_iov, msg.msg_iovlen) = (&mut iov, 1);
        msg.msg_control = room.as_mut_ptr().cast();
        msg.msg_controllen = libc::CMSG_SPACE(4) as _;
        let c = libc::CMSG_FIRSTHDR(&msg);
        (*c).cmsg_level = libc::SOL_SOCKET;
        (*c).cmsg_type = libc::SCM_RIGHTS;
        (*c).cmsg_len = libc::CMSG_LEN(4) as _;
        std::ptr::copy_nonoverlapping((&raw const fd).cast::<u8>(), libc::CMSG_DATA(c), 4);
        let n = libc::sendmsg(socket, &msg, libc::MSG_NOSIGNAL);
        if n < 0 { Err(std::io::Error::last_os_error()) } else { Ok(n as usize) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_put_down_is_read_again() {
        let d = V::Dict(vec![("a".into(), V::Bool(true)), ("long".into(), V::F64(1.5)), ("text".into(), "čž".into()), ("n".into(), V::U32(7))]);
        let args = [V::Str("x".into()), d.clone(), V::Fd(0), V::I32(-4), V::F64(-2.25), V::U64(1 << 40)];
        let mut b = Vec::new();
        args.iter().for_each(|a| a.put(&mut b));
        let mut r = Reader { b: &b, at: 0, big: false };
        let back = r.all("sa{sv}hidt", 0).unwrap();
        assert_eq!((back[0].str(), back[3].num(), back[4].num(), back[5].num()), ("x", Some(-4.0), Some(-2.25), Some((1u64 << 40) as f64)));
        assert_eq!((back[1].get("a").unwrap().yes(), back[1].get("long").unwrap().num(), back[1].get("text").unwrap().str()), (true, Some(1.5), "čž"));
        // cut off or nonsense: nothing, and no crash
        for n in 0..b.len() {
            let _ = Reader { b: &b[..n], at: 0, big: false }.all("sa{sv}hidt", 0);
            let _ = Reader { b: &b[n..], at: 0, big: true }.all("a(sssida{sv})a{sv}vv", 0);
        }
        assert_eq!((one("a(yv)s"), one("a{sa{sv}}u"), one("s"), one("")), (Some(5), Some(9), Some(1), None));
        assert_eq!(unescaped("/run/a%20b%zz"), "/run/a b%zz");
    }
}
