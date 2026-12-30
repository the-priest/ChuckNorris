//! Eyes and hands on a desktop, kept open from one look to the next: what is on it, which windows there are, the mouse and
//! the keyboard as a person uses them. On KDE through KWin itself, on X11 through the X server, on other Wayland desktops
//! through the portal that asks the user once. And a stage of its own for a program that is tried out.

pub mod bus;
pub mod keys;
pub mod kwin;
pub mod lane;
#[cfg(target_os = "macos")]
pub mod mac;
pub mod play;
pub mod portal;
pub mod probe;
pub mod stage;
pub mod way;
pub mod x11;

use crate::screen::Dots;
use keys::Key;
use std::time::{Duration, Instant};

/// A window. Its place is that of what is in it, without the frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Win {
    pub id: String,
    pub title: String,
    pub class: String,
    pub pid: u32,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub active: bool,
    pub minimized: bool,
}

/// Which one is meant: by a part of its title or its program's name, or by its process.
pub fn pick<'a>(all: &'a [Win], what: &str) -> Option<&'a Win> {
    let low = what.trim().trim_matches(['"', '\'']).to_lowercase();
    if low.is_empty() {
        return None;
    }
    let pid = low.parse::<u32>().ok();
    // (the whole title before a part of it, one that is up before one that is minimised, the one on top first)
    all.iter().rev().filter(|w| w.w > 0).filter_map(|w| {
        let (t, c) = (w.title.to_lowercase(), w.class.to_lowercase());
        let fit = if w.id.to_lowercase() == low || pid.is_some_and(|p| p == w.pid && p > 0) || t == low { 0 } else if c == low { 1 } else if t.contains(&low) { 2 } else if c.contains(&low) { 3 } else { return None };
        Some((fit + if w.minimized { 10 } else { 0 }, w))
    }).min_by_key(|x| x.0).map(|x| x.1)
}

/// How a program draws: how many pictures there were in a stretch of time, and how even they came.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pace {
    pub pictures: usize,
    /// A second, while it drew.
    pub fps: f64,
    /// The usual time from one to the next, and the longest, in milliseconds.
    pub usual: f64,
    pub worst: f64,
    /// How often it stood still for more than twice the usual time (and longer than a 60th).
    pub hitches: usize,
    /// So long nothing was drawn, up to now.
    pub still: f64,
}

impl Pace {
    pub fn of(at: &[Instant], from: Instant, now: Instant) -> Pace {
        let ms = |a: Instant, b: Instant| b.duration_since(a).as_secs_f64() * 1000.0;
        let still = ms(at.last().copied().unwrap_or(from), now);
        if at.len() < 2 {
            return Pace { pictures: at.len(), still, ..Default::default() };
        }
        let mut gaps: Vec<f64> = at.windows(2).map(|w| ms(w[0], w[1])).collect();
        let worst = gaps.iter().copied().fold(0.0, f64::max);
        let whole = ms(at[0], at[at.len() - 1]);
        gaps.sort_by(f64::total_cmp);
        let usual = gaps[gaps.len() / 2];
        Pace { pictures: at.len(), fps: (at.len() - 1) as f64 / (whole / 1000.0).max(0.001), usual, worst, hitches: gaps.iter().filter(|g| **g > (2.0 * usual).max(25.0)).count(), still }
    }
}

/// What a picture shows: where its top left is on the desktop, how much of the desktop one of its dots is, and whose inside it is.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct View {
    pub x: f64,
    pub y: f64,
    pub k: f64,
    pub window: Option<Win>,
    /// Which windows there were, the one on top last.
    pub there: Vec<Win>,
}

/// Whose is this point of the desktop? (`all`: the one on top last.)
pub fn whose(all: &[Win], (x, y): (f64, f64)) -> Option<&Win> {
    all.iter().rev().find(|w| !w.minimized && x >= f64::from(w.x) && y >= f64::from(w.y) && x < f64::from(w.x + w.w) && y < f64::from(w.y + w.h))
}

pub const BLIND: &str = "this desktop shows its pictures only through another program";

/// The user's desktop, opened once and kept: a look takes a few milliseconds then. (One that hung up is opened anew.)
pub fn with<T>(f: impl Fn(&mut Desk) -> Result<T, String>) -> Result<T, String> {
    open_for(false, f)
}

/// The same, only to look: where that would ask the user for more than a look, it isn't opened for it.
pub fn see<T>(f: impl Fn(&mut Desk) -> Result<T, String>) -> Result<T, String> {
    open_for(true, |d| if d.sees() { f(d) } else { Err(BLIND.into()) })
}

fn open_for<T>(look: bool, f: impl Fn(&mut Desk) -> Result<T, String>) -> Result<T, String> {
    use std::sync::Mutex;
    static OWN: Mutex<Option<Desk>> = Mutex::new(None);
    /// Why it couldn't be opened, and when: it isn't tried at every step.
    static NOT: Mutex<Option<(Instant, String)>> = Mutex::new(None);
    let mut own = OWN.lock().unwrap_or_else(|e| e.into_inner());
    for again in [false, true] {
        if own.is_none() {
            if let Some((_, why)) = NOT.lock().unwrap_or_else(|e| e.into_inner()).as_ref().filter(|n| n.0.elapsed() < Duration::from_secs(20)) {
                return Err(why.clone());
            }
            match Desk::own_for(look) {
                Err(e) if e == BLIND => return Err(e),
                Ok(d) => *own = Some(d),
                Err(e) => { *NOT.lock().unwrap_or_else(|e| e.into_inner()) = Some((Instant::now(), e.clone())); return Err(e) }
            }
        }
        let r = f(own.as_mut().expect("just opened"));
        match r {
            Err(e) if !again && ["hung up", "is gone:", "the X server:", "doesn't answer", "went silent"].iter().any(|w| e.contains(w)) => *own = None,
            r => return r,
        }
    }
    Err("the desktop can't be reached".into())
}

#[allow(clippy::large_enum_variant)]
#[cfg_attr(target_os = "macos", allow(dead_code))]
enum Kind {
    X11(x11::X11),
    Kwin(kwin::Kwin),
    Portal(portal::Portal),
    #[cfg(target_os = "macos")]
    Mac(mac::Mac),
}

pub struct Desk {
    kind: Kind,
}

impl Desk {
    /// The user's own.
    pub fn own() -> Result<Desk, String> {
        Desk::own_for(false)
    }

    #[cfg(target_os = "macos")]
    fn own_for(_: bool) -> Result<Desk, String> {
        Ok(Desk { kind: Kind::Mac(mac::Mac::open()?) })
    }

    #[cfg(not(target_os = "macos"))]
    fn own_for(look: bool) -> Result<Desk, String> {
        let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty());
        if kwin::here() {
            let k = kwin::Kwin::open()?;
            if k.way.trusted() {
                return Ok(Desk { kind: Kind::Kwin(k) });
            }
        }
        if wayland && look {
            return Err(BLIND.into());
        }
        if wayland {
            return Ok(Desk { kind: Kind::Portal(portal::Portal::open()?) });
        }
        Ok(Desk { kind: Kind::X11(x11::X11::open(None, None)?) })
    }

    pub fn of_display(display: &str, cookie: Option<&[u8]>) -> Result<Desk, String> {
        Ok(Desk { kind: Kind::X11(x11::X11::open(Some(display), cookie)?) })
    }

    /// Can it see by itself? (Through the portal another program takes the pictures.)
    pub fn sees(&self) -> bool {
        !matches!(self.kind, Kind::Portal(_))
    }

    pub fn windows(&mut self) -> Result<Vec<Win>, String> {
        match &mut self.kind {
            Kind::X11(x) => x.windows(),
            Kind::Kwin(k) => k.windows(),
            Kind::Portal(_) => Err("this desktop doesn't tell which windows there are".into()),
            #[cfg(target_os = "macos")]
            Kind::Mac(m) => Ok(m.windows()),
        }
    }

    /// `aim`: only this window's inside.
    pub fn look(&mut self, aim: Option<&str>) -> Result<(Dots, View), String> {
        self.look_at(aim)
    }

    /// The same, and which windows there are at that moment: what a click a while later is held against.
    pub fn look_well(&mut self, aim: Option<&str>) -> Result<(Dots, View), String> {
        let there = self.windows().unwrap_or_default();
        self.look_at(aim).map(|(d, v)| (d, View { there, ..v }))
    }

    fn look_at(&mut self, aim: Option<&str>) -> Result<(Dots, View), String> {
        let window = match aim {
            Some(a) => {
                let all = self.windows()?;
                Some(pick(&all, a).cloned().ok_or_else(|| format!("there is no window “{a}”. There are: {}", names(&all)))?)
            }
            None => None,
        };
        match &mut self.kind {
            Kind::X11(x) => {
                let w = window.as_ref();
                if w.is_some_and(|w| w.minimized) {
                    x.focus(&w.map(|w| w.id.clone()).unwrap_or_default())?;
                    std::thread::sleep(Duration::from_millis(300));
                }
                let d = x.picture(w.map(|w| (w.x, w.y, w.w, w.h)))?;
                Ok((d, View { x: w.map_or(0.0, |w| f64::from(w.x.max(0))), y: w.map_or(0.0, |w| f64::from(w.y.max(0))), k: 1.0, window, there: vec![] }))
            }
            Kind::Kwin(k) => match window {
                Some(w) => {
                    let (d, _) = k.picture(Some(&w.id), None)?;
                    // (of a screen drawn larger, a dot of the picture is less than one of the desktop's points)
                    let s = f64::from(w.w) / f64::from(d.w.max(1));
                    Ok((d, View { x: f64::from(w.x), y: f64::from(w.y), k: s, window: Some(w), there: vec![] }))
                }
                None => {
                    let (d, screen) = k.picture(None, None)?;
                    let m = k.monitor(&screen).unwrap_or(way::Monitor { w: d.w as i32, h: d.h as i32, ..Default::default() });
                    let s = f64::from(m.w) / f64::from(d.w.max(1));
                    Ok((d, View { x: f64::from(m.x), y: f64::from(m.y), k: s, window: None, there: vec![] }))
                }
            },
            Kind::Portal(_) => Err("this desktop shows its pictures through another program".into()),
            #[cfg(target_os = "macos")]
            Kind::Mac(m) => match window {
                Some(w) => {
                    if w.minimized { m.focus(&w.id); std::thread::sleep(Duration::from_millis(500)); }
                    let d = m.window(&w)?;
                    let k = f64::from(w.w) / f64::from(d.w.max(1));
                    Ok((d, View { x: f64::from(w.x), y: f64::from(w.y), k, window: Some(w), there: vec![] }))
                }
                None => {
                    let (d, s) = (m.whole()?, m.screen());
                    let k = s.w / f64::from(d.w.max(1));
                    Ok((d, View { x: s.x, y: s.y, k, window: None, there: vec![] }))
                }
            },
        }
    }

    /// The window has the keyboard, and is where it is now. -> as it is now.
    pub fn ready(&mut self, w: &Win) -> Result<Win, String> {
        let now = self.windows()?.into_iter().find(|x| x.id == w.id).ok_or_else(|| format!("the window “{}” is gone", w.title))?;
        // (a Mac's windows grow to their size as they open: a point is on it only when it has that)
        #[cfg(target_os = "macos")]
        let now = {
            let mut now = now;
            for _ in 0..12 {
                std::thread::sleep(Duration::from_millis(60));
                let next = self.windows()?.into_iter().find(|x| x.id == w.id).ok_or_else(|| format!("the window “{}” is gone", w.title))?;
                if (next.x, next.y, next.w, next.h) == (now.x, now.y, now.w, now.h) { break }
                now = next;
            }
            now
        };
        if now.active && !now.minimized {
            return Ok(now);
        }
        match &mut self.kind {
            Kind::X11(x) => x.focus(&w.id)?,
            Kind::Kwin(k) => k.focus(&w.id)?,
            Kind::Portal(_) => {}
            #[cfg(target_os = "macos")]
            Kind::Mac(m) => m.focus(&w.id),
        }
        let t0 = Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(40));
            let now = self.windows()?.into_iter().find(|x| x.id == w.id).ok_or_else(|| format!("the window “{}” is gone", w.title))?;
            if now.active {
                std::thread::sleep(Duration::from_millis(60)); // (it is up, and may still be moving in)
                return Ok(now);
            }
            if t0.elapsed() > Duration::from_millis(1500) {
                return Err(format!("the window “{}” can't be brought to the front", w.title));
            }
        }
    }

    /// (on a stage: a new window has the keyboard)
    /// The colours at these points of the desktop, now: a millisecond, where a whole picture takes many.
    pub fn spots(&mut self, at: &[(f64, f64)]) -> Result<Vec<[u8; 3]>, String> {
        #[cfg(target_os = "macos")]
        if let (Kind::Mac(m), Some(_)) = (&mut self.kind, at.get(1)) {
            let of = |f: fn(f64, f64) -> f64, p: fn(&(f64, f64)) -> f64| at.iter().map(p).reduce(f).unwrap_or(0.0).round() as i32;
            let (x0, y0, x1, y1) = (of(f64::min, |p| p.0) - 2, of(f64::min, |p| p.1) - 2, of(f64::max, |p| p.0) + 3, of(f64::max, |p| p.1) + 3);
            let d = m.part(x0, y0, (x1 - x0) as u32, (y1 - y0) as u32)?;
            let s = f64::from(d.w) / f64::from(x1 - x0);
            return Ok(at.iter().map(|p| d.around((p.0 - f64::from(x0)) * s, (p.1 - f64::from(y0)) * s)).collect());
        }
        // (KWin takes its time for each picture, however small: one that holds them all)
        if let (Kind::Kwin(k), Some(_)) = (&mut self.kind, at.get(1)) {
            let of = |f: fn(f64, f64) -> f64, p: fn(&(f64, f64)) -> f64| at.iter().map(p).reduce(f).unwrap_or(0.0).round() as i32;
            let (x0, y0, x1, y1) = (of(f64::min, |p| p.0) - 2, of(f64::min, |p| p.1) - 2, of(f64::max, |p| p.0) + 3, of(f64::max, |p| p.1) + 3);
            let d = k.part(x0, y0, (x1 - x0) as u32, (y1 - y0) as u32)?;
            let s = f64::from(d.w) / f64::from(x1 - x0);
            return Ok(at.iter().map(|p| d.around((p.0 - f64::from(x0)) * s, (p.1 - f64::from(y0)) * s)).collect());
        }
        at.iter().map(|(x, y)| {
            let (x, y) = (x.round() as i32 - 2, y.round() as i32 - 2);
            Ok(match &mut self.kind { Kind::X11(d) => d.picture(Some((x, y, 5, 5)))?, Kind::Kwin(k) => k.part(x, y, 5, 5)?, Kind::Portal(_) => return Err(BLIND.into()),
                #[cfg(target_os = "macos")]
                Kind::Mac(m) => m.part(x, y, 5, 5)? }.mean())
        }).collect()
    }

    /// Why keys do nothing here, and whether that was put right (None: that can't be told here).
    pub fn why_no_keys(&mut self) -> Option<(String, bool)> {
        if let Kind::X11(x) = &mut self.kind { Some(x.why_no_keys()) } else { None }
    }

    /// Do keyboard and mouse work here? -> (keys, mouse)
    pub fn arrives(&self) -> (bool, bool) {
        if let Kind::X11(x) = &self.kind { x.arrives() } else { (true, true) }
    }

    /// Hand keys to the program itself from now on.
    pub fn straight(&mut self) {
        if let Kind::X11(x) = &mut self.kind { x.direct = true }
    }

    /// Does the program on top still answer? (None: that can't be asked here.)
    pub fn answers(&self, wait: Duration) -> Option<bool> {
        if let Kind::X11(x) = &self.kind { x.answers(wait) } else { None }
    }

    pub fn tend(&mut self) {
        if let Kind::X11(x) = &self.kind { x.tend() }
    }

    pub fn point(&mut self, x: f64, y: f64) -> Result<(), String> {
        match &mut self.kind { Kind::X11(d) => d.point(x, y), Kind::Kwin(k) => k.way.point(x, y).and_then(|()| k.way.settle()), Kind::Portal(p) => p.point(x, y),
            #[cfg(target_os = "macos")]
            Kind::Mac(m) => m.point(x, y) }
    }

    /// The mouse is moved by so much, wherever it is: what a game that looks around goes by.
    pub fn nudge(&mut self, dx: f64, dy: f64) -> Result<(), String> {
        match &mut self.kind { Kind::X11(d) => d.nudge(dx, dy), Kind::Kwin(k) => k.way.nudge(dx, dy).and_then(|()| k.way.settle()), Kind::Portal(p) => p.nudge(dx, dy),
            #[cfg(target_os = "macos")]
            Kind::Mac(m) => m.nudge(dx, dy) }
    }

    /// 1 left, 2 middle, 3 right.
    pub fn button(&mut self, n: u8, down: bool) -> Result<(), String> {
        let code = match n { 2 => 274, 3 => 273, _ => 272 };
        match &mut self.kind { Kind::X11(d) => d.button(n, down), Kind::Kwin(k) => k.way.button(code, down).and_then(|()| k.way.settle()), Kind::Portal(p) => p.button(code, down),
            #[cfg(target_os = "macos")]
            Kind::Mac(m) => m.button(n, down) }
    }

    /// One notch: down, or to the right with `side`.
    pub fn wheel(&mut self, side: bool, back: bool) -> Result<(), String> {
        match &mut self.kind {
            Kind::X11(d) => { let n = match (side, back) { (false, false) => 5, (false, true) => 4, (true, false) => 7, (true, true) => 6 }; d.button(n, true)?; d.button(n, false) }
            Kind::Kwin(k) => k.way.wheel(side, if back { -15.0 } else { 15.0 }).and_then(|()| k.way.settle()),
            Kind::Portal(p) => p.wheel(side, if back { -1 } else { 1 }),
            #[cfg(target_os = "macos")]
            Kind::Mac(m) => m.wheel(side, back),
        }
    }

    pub fn key(&mut self, k: &Key, down: bool) -> Result<(), String> {
        match &mut self.kind {
            Kind::X11(d) => d.key(k, down),
            Kind::Kwin(w) => {
                // (a letter is where the user's keyboard has it)
                let code = k.ch.and_then(|c| w.way.letters.get(&c).or_else(|| w.way.letters.get(&c.to_ascii_lowercase()))).map_or(k.code, |m| m.code);
                if code == 0 {
                    return Err("this keyboard has no such key".into());
                }
                w.way.key(code, down).and_then(|()| w.way.settle())
            }
            Kind::Portal(p) => p.key(k, down),
            #[cfg(target_os = "macos")]
            Kind::Mac(m) => m.key(k, down),
        }
    }

    pub fn text(&mut self, text: &str, each: Duration) -> Result<(), String> {
        match &mut self.kind {
            Kind::X11(d) => d.text(text, each),
            Kind::Kwin(k) => {
                let not: String = text.chars().filter(|c| *c != '\r' && !k.way.letters.contains_key(c)).take(12).collect();
                if !not.is_empty() {
                    return Err(format!("the user's keyboard can't write “{not}”: nothing was typed. Put the text on the clipboard (`wl-copy`), then press ctrl+v"));
                }
                for c in text.chars().filter(|c| *c != '\r') {
                    let m = k.way.letters[&c];
                    if m.altgr { k.way.key(100, true)? }
                    if m.shift { k.way.key(42, true)? }
                    k.way.key(m.code, true)?;
                    k.way.settle()?;
                    std::thread::sleep(each / 2);
                    k.way.key(m.code, false)?;
                    if m.shift { k.way.key(42, false)? }
                    if m.altgr { k.way.key(100, false)? }
                    k.way.settle()?;
                    std::thread::sleep(each / 2);
                }
                Ok(())
            }
            Kind::Portal(p) => p.text(text, each),
            #[cfg(target_os = "macos")]
            Kind::Mac(m) => m.text(text, each),
        }
    }

    pub fn pointer(&mut self) -> Option<(i32, i32)> {
        match &mut self.kind { Kind::X11(x) => x.pointer(), Kind::Kwin(k) => k.pointer(), Kind::Portal(_) => None,
            #[cfg(target_os = "macos")]
            Kind::Mac(m) => Some(m.pointer()) }
    }
}

/// The windows by name, for whoever has to choose one.
pub fn names(all: &[Win]) -> String {
    if all.is_empty() {
        return "none".into();
    }
    all.iter().rev().take(20).map(|w| format!("“{}”{}{}", w.title.chars().take(70).collect::<String>(), if w.class.is_empty() || w.title.to_lowercase().contains(&w.class.to_lowercase()) { String::new() } else { format!(" ({})", w.class) },
        if w.active { ", in front" } else if w.minimized { ", minimised" } else { "" })).collect::<Vec<_>>().join("; ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_that_is_meant() {
        let w = |id: &str, title: &str, class: &str, minimized| Win { id: id.into(), title: title.into(), class: class.into(), pid: 7, w: 10, h: 10, minimized, ..Default::default() };
        let all = [w("1", "Wordle - Firefox", "firefox", false), w("2", "Forty Two (DEBUG)", "Forty Two", false), w("3", "Forty Two", "x", true), w("4", "notes about forty two", "kate", false)];
        let id = |s: &str| pick(&all, s).map(|w| w.id.as_str());
        assert_eq!([id("wordle"), id("forty two"), id("kate"), id("4"), id("nothing"), id("")], [Some("1"), Some("2"), Some("4"), Some("4"), None, None]);
        assert!(names(&all).starts_with("“notes about forty two” (kate); “Forty Two” (x), minimised"), "{}", names(&all));
    }

    #[test]
    fn how_even_a_game_runs() {
        let t = Instant::now();
        let at: Vec<Instant> = (0..61u64).map(|i| t + Duration::from_micros(i * 16_667 + if i > 30 { 100_000 } else { 0 })).collect();
        let p = Pace::of(&at, t, t + Duration::from_millis(1600));
        assert!(p.pictures == 61 && (p.fps - 54.5).abs() < 0.3 && (p.usual - 16.7).abs() < 0.1 && (p.worst - 116.7).abs() < 0.2 && p.hitches == 1 && p.still > 490.0, "{p:?}");
        let none = Pace::of(&[], t, t + Duration::from_secs(2));
        assert!(none.fps == 0.0 && none.still > 1999.0);
    }
}
