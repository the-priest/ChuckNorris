//! An X11 screen: the user's own, or a stage of its own for a program that is tried out. Seen and used straight through the
//! X server, with no program in between.

use super::keys::Key;
use super::{Pace, Win};
use crate::screen::Dots;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use x11rb::connection::Connection;
use x11rb::protocol::damage::{self, ConnectionExt as _};
use x11rb::protocol::xproto::{Atom, AtomEnum, ClientMessageEvent, ConfigureWindowAux, ConnectionExt as _, CreateWindowAux, EventMask, ImageFormat, InputFocus, KeyPressEvent, MapState, StackMode, Window, WindowClass};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

const PRESS: (u8, u8) = (2, 3);
const BUTTON: (u8, u8) = (4, 5);
const MOTION: u8 = 6;

pub struct X11 {
    c: RustConnection,
    root: Window,
    /// The keyboard: the first key's number, how many symbols each has, all of them.
    keys: (u8, usize, Vec<u32>),
    atoms: [Atom; 5],
    red_first: bool,
    /// Keys go to the program itself, past the server's own keyboard (which doesn't reach it).
    pub direct: bool,
}

fn gone(e: impl std::fmt::Display) -> String {
    format!("the X server: {e}")
}

/// `cookie`: what lets one in, of a stage of ours (else as every X program finds it).
pub fn connect(display: Option<&str>, cookie: Option<&[u8]>) -> Result<(RustConnection, usize), String> {
    let Some(cookie) = cookie else { return x11rb::connect(display).map_err(|e| format!("the X display can't be opened: {e}")) };
    let n: u32 = display.and_then(|d| d.trim_start_matches(':').parse().ok()).ok_or("no such display")?;
    let s = std::os::unix::net::UnixStream::connect(format!("/tmp/.X11-unix/X{n}")).map_err(gone)?;
    let (s, _) = x11rb::rust_connection::DefaultStream::from_unix_stream(s).map_err(gone)?;
    let c = RustConnection::connect_to_stream_with_auth_info(s, 0, b"MIT-MAGIC-COOKIE-1".to_vec(), cookie.to_vec()).map_err(gone)?;
    Ok((c, 0))
}

impl X11 {
    pub fn open(display: Option<&str>, cookie: Option<&[u8]>) -> Result<X11, String> {
        let (c, n) = connect(display, cookie)?;
        let (root, red_first) = {
            let s = &c.setup().roots[n];
            let v = s.allowed_depths.iter().flat_map(|d| &d.visuals).find(|v| v.visual_id == s.root_visual).ok_or("this display has no picture to take")?;
            if s.root_depth < 24 {
                return Err(format!("this display has only {} bits of colour", s.root_depth));
            }
            (s.root, v.red_mask == 0xff)
        };
        c.xtest_get_version(2, 2).map_err(gone)?.reply().map_err(|_| "this X server takes no input from programs (XTEST)".to_string())?;
        let atom = |n: &str| Ok::<_, String>(c.intern_atom(false, n.as_bytes()).map_err(gone)?.reply().map_err(gone)?.atom);
        let atoms = [atom("_NET_CLIENT_LIST_STACKING")?, atom("_NET_ACTIVE_WINDOW")?, atom("_NET_WM_NAME")?, atom("_NET_WM_PID")?, atom("_NET_WM_STATE")?];
        let mut x = X11 { c, root, keys: (8, 1, vec![]), atoms, red_first, direct: false };
        x.keys = x.keyboard()?;
        Ok(x)
    }

    fn keyboard(&self) -> Result<(u8, usize, Vec<u32>), String> {
        let (min, max) = (self.c.setup().min_keycode, self.c.setup().max_keycode);
        let r = self.c.get_keyboard_mapping(min, max - min + 1).map_err(gone)?.reply().map_err(gone)?;
        Ok((min, usize::from(r.keysyms_per_keycode).max(1), r.keysyms))
    }

    pub fn size(&self) -> Result<(u32, u32), String> {
        let g = self.c.get_geometry(self.root).map_err(gone)?.reply().map_err(gone)?;
        Ok((u32::from(g.width), u32::from(g.height)))
    }

    /// What is on the screen there, as much of it as is on the screen.
    pub fn picture(&self, part: Option<(i32, i32, i32, i32)>) -> Result<Dots, String> {
        let (sw, sh) = self.size()?;
        let (x, y, w, h) = part.unwrap_or((0, 0, sw as i32, sh as i32));
        let (x0, y0, x1, y1) = (x.clamp(0, sw as i32), y.clamp(0, sh as i32), (x + w).clamp(0, sw as i32), (y + h).clamp(0, sh as i32));
        if x1 - x0 < 1 || y1 - y0 < 1 {
            return Err("that is off the screen".into());
        }
        let (w, h) = ((x1 - x0) as usize, (y1 - y0) as usize);
        let r = self.c.get_image(ImageFormat::Z_PIXMAP, self.root, x0 as i16, y0 as i16, w as u16, h as u16, !0).map_err(gone)?.reply().map_err(gone)?;
        if r.data.len() < w * h * 4 {
            return Err("the X server's picture is in a form that can't be read".into());
        }
        let mut rgb = Vec::with_capacity(w * h * 3);
        for p in r.data[..w * h * 4].chunks_exact(4) {
            rgb.extend(if self.red_first { [p[0], p[1], p[2]] } else { [p[2], p[1], p[0]] });
        }
        Ok(Dots { w: w as u32, h: h as u32, rgb })
    }

    fn numbers(&self, w: Window, what: Atom) -> Vec<u32> {
        self.c.get_property(false, w, what, AtomEnum::ANY, 0, 4096).ok().and_then(|r| r.reply().ok()).and_then(|r| r.value32().map(Iterator::collect)).unwrap_or_default()
    }
    fn words(&self, w: Window, what: Atom) -> String {
        self.c.get_property(false, w, what, AtomEnum::ANY, 0, 1024).ok().and_then(|r| r.reply().ok()).map(|r| String::from_utf8_lossy(&r.value).trim_end_matches('\0').to_string()).unwrap_or_default()
    }

    /// The windows, the one on top last.
    pub fn windows(&self) -> Result<Vec<Win>, String> {
        let mut ids = self.numbers(self.root, self.atoms[0]);
        let managed = !ids.is_empty();
        if !managed {
            // (nobody manages them: all that are there)
            ids = self.c.query_tree(self.root).map_err(gone)?.reply().map_err(gone)?.children;
        }
        let active = self.active();
        let mut out = Vec::new();
        for id in ids {
            let Some(g) = self.c.get_geometry(id).ok().and_then(|r| r.reply().ok()) else { continue };
            let shown = self.c.get_window_attributes(id).ok().and_then(|r| r.reply().ok()).is_some_and(|a| a.map_state == MapState::VIEWABLE);
            if !managed && (!shown || g.width < 8 || g.height < 8) {
                continue;
            }
            let at = self.c.translate_coordinates(id, self.root, 0, 0).ok().and_then(|r| r.reply().ok());
            let title = Some(self.words(id, self.atoms[2])).filter(|t| !t.is_empty()).unwrap_or_else(|| self.words(id, AtomEnum::WM_NAME.into()));
            let class = self.words(id, AtomEnum::WM_CLASS.into());
            out.push(Win { id: id.to_string(), title, class: class.rsplit('\0').next().unwrap_or("").to_string(), pid: self.numbers(id, self.atoms[3]).first().copied().unwrap_or(0),
                           x: at.as_ref().map_or(0, |a| i32::from(a.dst_x)), y: at.as_ref().map_or(0, |a| i32::from(a.dst_y)), w: i32::from(g.width), h: i32::from(g.height), active: active == Some(id), minimized: !shown });
        }
        Ok(out)
    }

    fn active(&self) -> Option<Window> {
        self.numbers(self.root, self.atoms[1]).first().copied().filter(|w| *w != 0).or_else(|| self.c.get_input_focus().ok()?.reply().ok().map(|r| r.focus))
    }

    pub fn focus(&self, id: &str) -> Result<(), String> {
        let w: Window = id.parse().map_err(|_| "no such window")?;
        if self.c.get_geometry(w).map_err(gone)?.reply().is_err() {
            return Err("that window is gone".into());
        }
        if self.numbers(self.root, self.atoms[0]).is_empty() {
            // (a stage without a manager: as one would do it)
            let _ = self.c.configure_window(w, &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE));
            self.c.set_input_focus(InputFocus::PARENT, w, x11rb::CURRENT_TIME).map_err(gone)?;
        } else {
            let m = ClientMessageEvent::new(32, w, self.atoms[1], [2, 0, 0, 0, 0]);
            self.c.send_event(false, self.root, EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY, m).map_err(gone)?;
        }
        self.done()
    }

    /// On a stage nobody hands the keyboard to a new window: the largest one has it.
    pub fn tend(&self) {
        if !self.numbers(self.root, self.atoms[0]).is_empty() {
            return;
        }
        let Ok(all) = self.windows() else { return };
        // (a small one on top of it is a question, and comes first; one that hears no keys only lies there)
        let hears = |w: &&Win| w.id.parse().ok().and_then(|id| self.hears_keys(id, 0)).is_some();
        let large = || all.iter().rev().filter(|w| !w.minimized && w.w * w.h > 100 * 40);
        let Some(top) = large().find(hears).or_else(|| large().next()) else { return };
        // (a part of it may have it: taken away and given back, a game would pause)
        let focus = self.c.get_input_focus().ok().and_then(|r| r.reply().ok()).map_or(0, |r| r.focus);
        if !top.active && !top.id.parse().is_ok_and(|w| self.inside(focus, w)) {
            let _ = self.focus(&top.id);
        }
    }

    /// Does the program behind the window on top still answer? Window managers ask it the same way before they offer to end
    /// it. None: it never said that it would.
    pub fn answers(&self, wait: Duration) -> Option<bool> {
        let atom = |n: &str| Some(self.c.intern_atom(false, n.as_bytes()).ok()?.reply().ok()?.atom);
        let (protocols, ping) = (atom("WM_PROTOCOLS")?, atom("_NET_WM_PING")?);
        let w: Window = self.windows().ok()?.iter().rfind(|w| w.w * w.h > 100 * 40)?.id.parse().ok()?;
        if !self.numbers(w, protocols).contains(&ping) {
            return None;
        }
        let listen = |m: EventMask| self.c.change_window_attributes(self.root, &x11rb::protocol::xproto::ChangeWindowAttributesAux::new().event_mask(m));
        listen(EventMask::SUBSTRUCTURE_NOTIFY).ok()?;
        // (a number of its own: a late answer to an earlier question is not one to this)
        static NTH: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
        let mark = NTH.fetch_add(1, Ordering::Relaxed);
        self.c.send_event(false, w, EventMask::NO_EVENT, ClientMessageEvent::new(32, w, protocols, [ping, mark, w, 0, 0])).ok()?;
        self.c.flush().ok()?;
        let t = Instant::now();
        let mut yes = false;
        while !yes && t.elapsed() < wait {
            while let Ok(Some(e)) = self.c.poll_for_event() {
                yes |= matches!(e, x11rb::protocol::Event::ClientMessage(m) if m.type_ == protocols && m.data.as_data32()[..2] == [ping, mark]);
            }
            std::thread::sleep(Duration::from_millis(3));
        }
        let _ = listen(EventMask::NO_EVENT);
        let _ = self.done();
        while let Ok(Some(_)) = self.c.poll_for_event() {}
        Some(yes)
    }

    fn done(&self) -> Result<(), String> {
        self.c.sync().map_err(gone)
    }

    fn fake(&self, kind: u8, detail: u8, x: i32, y: i32) -> Result<(), String> {
        self.c.xtest_fake_input(kind, detail, 0, x11rb::NONE, x as i16, y as i16, 0).map_err(gone)?;
        self.done()
    }
    pub fn point(&self, x: f64, y: f64) -> Result<(), String> { self.fake(MOTION, 0, x.round() as i32, y.round() as i32) }
    pub fn nudge(&self, dx: f64, dy: f64) -> Result<(), String> { self.fake(MOTION, 1, dx.round() as i32, dy.round() as i32) }
    /// X11's own number: 1 left, 2 middle, 3 right, 4 to 7 the wheel.
    pub fn button(&self, n: u8, down: bool) -> Result<(), String> { self.fake(if down { BUTTON.0 } else { BUTTON.1 }, n, 0, 0) }
    pub fn pointer(&self) -> Option<(i32, i32)> {
        let r = self.c.query_pointer(self.root).ok()?.reply().ok()?;
        Some((i32::from(r.root_x), i32::from(r.root_y)))
    }

    /// The key that makes this symbol, and which of its signs that is (0 plain, 1 with Shift, 2 or 3 with AltGr).
    fn find(&self, sym: u32) -> Option<(u8, usize)> {
        let (min, per, all) = &self.keys;
        let mut best: Option<(u8, usize)> = None;
        for (i, syms) in all.chunks(*per).enumerate() {
            // (the third and fourth are another layout's; AltGr's are the fifth and sixth)
            for (at, level) in [(0, 0), (1, 1), (4, 2), (5, 3)] {
                if syms.get(at) == Some(&sym) && best.is_none_or(|b| level < b.1) {
                    best = Some((min + i as u8, level));
                }
            }
        }
        best
    }

    pub fn key(&self, k: &Key, down: bool) -> Result<(), String> {
        let small = k.ch.filter(char::is_ascii_uppercase).map(|c| super::keys::sym_of(c.to_ascii_lowercase()));
        let code = self.find(small.unwrap_or(k.sym)).map(|f| f.0).or((k.code > 0).then_some((k.code + 8) as u8)).ok_or("this keyboard has no such key")?;
        self.stroke(code, down)
    }

    fn stroke(&self, code: u8, down: bool) -> Result<(), String> {
        if !self.direct {
            return self.fake(if down { PRESS.0 } else { PRESS.1 }, code, 0, 0);
        }
        let Some(to) = self.listener() else { return Err("no window here listens for keys".into()) };
        let state = self.c.query_pointer(self.root).ok().and_then(|r| r.reply().ok()).map(|r| r.mask).unwrap_or_default();
        let e = KeyPressEvent { response_type: if down { 2 } else { 3 }, detail: code, sequence: 0, time: x11rb::CURRENT_TIME, root: self.root, event: to, child: x11rb::NONE,
                                root_x: 1, root_y: 1, event_x: 1, event_y: 1, state, same_screen: true };
        self.c.send_event(false, to, if down { EventMask::KEY_PRESS } else { EventMask::KEY_RELEASE }, e).map_err(gone)?;
        self.done()
    }

    /// Does this window, or one in it, want to hear of keys? -> which
    fn hears_keys(&self, w: Window, deep: usize) -> Option<Window> {
        if self.c.get_window_attributes(w).ok()?.reply().ok()?.all_event_masks.contains(EventMask::KEY_PRESS) {
            return Some(w);
        }
        let inside = self.c.query_tree(w).ok()?.reply().ok()?.children;
        (deep < 4).then(|| inside.iter().rev().take(20).find_map(|c| self.hears_keys(*c, deep + 1))).flatten()
    }

    /// Who hears keys of the windows there are, the one on top first.
    fn listener(&self) -> Option<Window> {
        self.windows().ok()?.iter().rev().filter(|w| !w.minimized && w.w * w.h > 100 * 40).find_map(|w| self.hears_keys(w.id.parse().ok()?, 0))
    }

    /// Why keys do nothing: is the keyboard heard here at all, who has the focus, does it listen? What can be put right is.
    /// -> what was found, and whether something is different now
    pub fn why_no_keys(&mut self) -> (String, bool) {
        let (keys, mouse) = self.arrives();
        let title = |w: Window| self.windows().ok().and_then(|all| all.iter().find(|x| x.id == w.to_string()).map(|x| x.title.clone())).filter(|t| !t.is_empty()).map_or_else(|| format!("window {w}"), |t| format!("“{t}”"));
        let focus = self.c.get_input_focus().ok().and_then(|r| r.reply().ok()).map_or(0, |r| r.focus);
        let Some(to) = self.listener() else { return (format!("keys arrive on this screen: {}; no window here listens for any", if keys { "yes" } else { "no" }), false) };
        if !keys {
            let said = format!("this screen's own keyboard isn't heard{}, so keys go straight to {} from now on", if mouse { ", its mouse is" } else { ", nor its mouse" }, title(to));
            return (said, !std::mem::replace(&mut self.direct, true));
        }
        let heard = focus > 1 && (focus == to || self.inside(focus, to) || self.inside(to, focus));
        if !heard {
            let _ = self.c.set_input_focus(InputFocus::PARENT, to, x11rb::CURRENT_TIME);
            let _ = self.done();
            return (format!("the focus wasn't on the window that listens for keys: it is on {} now", title(to)), true);
        }
        (format!("the keys do arrive: the focus is on {}, and it listens for keys. So the program itself makes nothing of them at the moment", title(to)), false)
    }

    /// Is `w` somewhere inside `of`?
    fn inside(&self, w: Window, of: Window) -> bool {
        let mut at = w;
        for _ in 0..8 {
            match self.c.query_tree(at).ok().and_then(|r| r.reply().ok()) {
                Some(r) if r.parent == of => return true,
                Some(r) if r.parent != 0 && r.parent != self.root => at = r.parent,
                _ => return false,
            }
        }
        false
    }

    /// Do keyboard and mouse work on this screen? Tried with a small window of our own, for a moment. -> (keys, mouse)
    pub fn arrives(&self) -> (bool, bool) {
        let Ok(w) = self.c.generate_id() else { return (true, true) };
        let had = self.c.get_input_focus().ok().and_then(|r| r.reply().ok()).map_or(1, |r| r.focus);
        let at = self.pointer();
        let how = CreateWindowAux::new().override_redirect(1).event_mask(EventMask::KEY_PRESS | EventMask::BUTTON_PRESS);
        let made = self.c.create_window(0, w, self.root, 0, 0, 24, 24, 0, WindowClass::INPUT_ONLY, 0, &how).is_ok() && self.c.map_window(w).is_ok() && self.done().is_ok();
        if !made { return (true, true) }
        let _ = self.c.configure_window(w, &ConfigureWindowAux::new().stack_mode(StackMode::ABOVE));
        let _ = self.c.set_input_focus(InputFocus::POINTER_ROOT, w, x11rb::CURRENT_TIME);
        // (Shift, by itself: whoever hears it by mistake makes nothing of it)
        let code = self.find(0xffe1).map_or(50, |f| f.0);
        let _ = self.fake(MOTION, 0, 8, 8).and_then(|()| self.fake(PRESS.0, code, 0, 0)).and_then(|()| self.fake(PRESS.1, code, 0, 0)).and_then(|()| self.fake(BUTTON.0, 1, 0, 0)).and_then(|()| self.fake(BUTTON.1, 1, 0, 0));
        let (mut keys, mut mouse, t) = (false, false, Instant::now());
        while !(keys && mouse) && t.elapsed() < Duration::from_millis(600) {
            match self.c.poll_for_event() {
                Ok(Some(Event::KeyPress(e))) if e.event == w => keys = true,
                Ok(Some(Event::ButtonPress(e))) if e.event == w => mouse = true,
                Ok(Some(_)) => {}
                _ => std::thread::sleep(Duration::from_millis(4)),
            }
        }
        let _ = self.c.destroy_window(w);
        let _ = self.c.set_input_focus(InputFocus::PARENT, if had == 0 { 1 } else { had }, x11rb::CURRENT_TIME);
        if let Some((x, y)) = at { let _ = self.fake(MOTION, 0, x, y); }
        let _ = self.done();
        while let Ok(Some(_)) = self.c.poll_for_event() {}
        (keys, mouse)
    }

    pub fn text(&mut self, text: &str, each: Duration) -> Result<(), String> {
        let (shift, altgr) = (self.find(0xffe1).map(|f| f.0), self.find(0xfe03).map(|f| f.0));
        let mut lent: Option<u8> = None;
        for c in text.chars() {
            let sym = super::keys::sym_of(c);
            let legacy = |s: u32| self.find(s);
            let (code, level) = match legacy(sym) {
                Some(f) if f.1 < 2 || altgr.is_some() => f,
                // no key makes it: a free one does, for this moment
                _ => {
                    let (min, per, all) = &self.keys;
                    let free = lent.or_else(|| all.chunks(*per).rposition(|s| s.iter().all(|s| *s == 0)).map(|i| min + i as u8)).ok_or("this keyboard has no key to spare")?;
                    lent = Some(free);
                    let syms = vec![sym; *per];
                    self.c.change_keyboard_mapping(1, free, *per as u8, &syms).map_err(gone)?;
                    self.done()?;
                    std::thread::sleep(Duration::from_millis(60)); // (programs read the keyboard anew)
                    (free, 0)
                }
            };
            let held: Vec<u8> = [(level % 2 == 1).then_some(shift).flatten(), (level >= 2).then_some(altgr).flatten()].into_iter().flatten().collect();
            for h in &held { self.stroke(*h, true)? }
            self.stroke(code, true)?;
            std::thread::sleep(each / 2);
            self.stroke(code, false)?;
            for h in held.iter().rev() { self.stroke(*h, false)? }
            std::thread::sleep(each / 2);
        }
        if let Some(free) = lent {
            std::thread::sleep(Duration::from_millis(60));
            let per = self.keys.1;
            self.c.change_keyboard_mapping(1, free, per as u8, &vec![0; per]).map_err(gone)?;
            self.done()?;
        }
        Ok(())
    }
}

/// How often a stage is drawn: every time something on it is, the X server says so.
pub struct Beat {
    at: Arc<Mutex<Vec<Instant>>>,
    stop: Arc<AtomicBool>,
}

impl Beat {
    pub fn of(display: &str, cookie: Option<&[u8]>) -> Result<Beat, String> {
        let (c, n) = connect(Some(display), cookie)?;
        let root = c.setup().roots[n].root;
        c.damage_query_version(1, 1).map_err(gone)?.reply().map_err(|_| "this X server doesn't tell when it draws".to_string())?;
        let id = c.generate_id().map_err(gone)?;
        c.damage_create(id, root, damage::ReportLevel::NON_EMPTY).map_err(gone)?.check().map_err(gone)?;
        let (at, stop) = (Arc::new(Mutex::new(Vec::<Instant>::new())), Arc::new(AtomicBool::new(false)));
        let (a2, s2) = (at.clone(), stop.clone());
        std::thread::Builder::new().name("chuck-beat".into()).spawn(move || {
            while !s2.load(Ordering::Relaxed) {
                match c.poll_for_event() {
                    Ok(Some(Event::DamageNotify(_))) => {
                        let _ = c.damage_subtract(id, x11rb::NONE, x11rb::NONE);
                        let _ = c.flush();
                        let mut a = a2.lock().unwrap_or_else(|e| e.into_inner());
                        let now = Instant::now();
                        // (what is drawn in one go is one picture)
                        if a.last().is_none_or(|l| now.duration_since(*l) > Duration::from_micros(1500)) {
                            a.push(now);
                        }
                        if a.len() > 40_000 {
                            a.drain(..20_000);
                        }
                    }
                    Ok(Some(_)) => {}
                    Ok(None) => std::thread::sleep(Duration::from_micros(700)),
                    Err(_) => return,
                }
            }
        }).map_err(|e| e.to_string())?;
        Ok(Beat { at, stop })
    }

    /// How many pictures there were so far.
    pub fn count(&self, from: Instant) -> usize {
        let a = self.at.lock().unwrap_or_else(|e| e.into_inner());
        a.len() - a.partition_point(|t| *t < from)
    }

    /// How it was drawn since then.
    pub fn since(&self, from: Instant) -> Pace {
        let a = self.at.lock().unwrap_or_else(|e| e.into_inner());
        Pace::of(&a.iter().copied().filter(|t| *t >= from).collect::<Vec<_>>(), from, Instant::now())
    }
}

impl Drop for Beat {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
