//! Windows' desktop, through what Windows has for that (see `chuck_win::desk`): the same as the others in `mod.rs`.

use super::keys::Key;
use super::{names, pick, View, Win};
use crate::screen::Dots;
use chuck_win::desk::{self, Rect};
use std::time::{Duration, Instant};

pub struct Desk;

pub fn here() -> bool {
    desk::screen().w > 0
}

fn dots(window: Option<&Win>, part: Rect) -> Result<Dots, String> {
    let (w, h, rgb) = desk::picture(window.and_then(|w| w.id.parse().ok()), part)?;
    Ok(Dots { w, h, rgb })
}

impl Desk {
    /// The user's own.
    pub fn own() -> Result<Desk, String> {
        Desk::own_for(false)
    }

    pub(super) fn own_for(_: bool) -> Result<Desk, String> {
        if here() { Ok(Desk) } else { Err("nobody is signed in at this computer's screen".into()) }
    }

    pub fn sees(&self) -> bool {
        true
    }

    /// The one on top last.
    pub fn windows(&mut self) -> Result<Vec<Win>, String> {
        Ok(desk::windows().into_iter().rev().map(|w| Win { id: w.id.to_string(), title: w.title, class: w.program, pid: w.pid, x: w.at.x, y: w.at.y, w: w.at.w, h: w.at.h, active: w.active, minimized: w.minimized }).collect())
    }

    /// `aim`: only this window's inside.
    pub fn look(&mut self, aim: Option<&str>) -> Result<(Dots, View), String> {
        let Some(a) = aim else {
            let s = desk::screen();
            return Ok((dots(None, s)?, View { x: f64::from(s.x), y: f64::from(s.y), k: 1.0, ..Default::default() }));
        };
        let all = self.windows()?;
        let mut w = pick(&all, a).cloned().ok_or_else(|| format!("there is no window “{a}”. There are: {}", names(&all)))?;
        if w.minimized {
            desk::front(w.id.parse().unwrap_or(0));
            std::thread::sleep(Duration::from_millis(400));
            w = self.windows()?.into_iter().find(|x| x.id == w.id).ok_or_else(|| format!("the window “{}” is gone", w.title))?;
        }
        let d = dots(Some(&w), Rect { x: w.x, y: w.y, w: w.w, h: w.h })?;
        Ok((d, View { x: f64::from(w.x), y: f64::from(w.y), k: 1.0, window: Some(w), there: vec![] }))
    }

    /// The same, and which windows there are at that moment: what a click a while later is held against.
    pub fn look_well(&mut self, aim: Option<&str>) -> Result<(Dots, View), String> {
        let there = self.windows().unwrap_or_default();
        self.look(aim).map(|(d, v)| (d, View { there, ..v }))
    }

    /// The window has the keyboard, and is where it is now. -> as it is now.
    pub fn ready(&mut self, w: &Win) -> Result<Win, String> {
        let find = |d: &mut Desk| d.windows()?.into_iter().find(|x| x.id == w.id).ok_or_else(|| format!("the window “{}” is gone", w.title));
        let now = find(self)?;
        if now.active && !now.minimized {
            return Ok(now);
        }
        let t0 = Instant::now();
        loop {
            desk::front(w.id.parse().unwrap_or(0));
            std::thread::sleep(Duration::from_millis(80));
            let now = find(self)?;
            if now.active && !now.minimized {
                std::thread::sleep(Duration::from_millis(120)); // (it is up, and may still be growing to its size)
                return find(self);
            }
            if t0.elapsed() > Duration::from_millis(1500) {
                return Err(format!("the window “{}” can't be brought to the front", w.title));
            }
        }
    }

    /// The colours at these points of the desktop, now.
    pub fn spots(&mut self, at: &[(f64, f64)]) -> Result<Vec<[u8; 3]>, String> {
        at.iter().map(|(x, y)| Ok(dots(None, Rect { x: x.round() as i32 - 2, y: y.round() as i32 - 2, w: 5, h: 5 })?.mean())).collect()
    }

    /// Why keys do nothing here, and whether that was put right (None: that can't be told here).
    pub fn why_no_keys(&mut self) -> Option<(String, bool)> {
        None
    }

    pub fn arrives(&self) -> (bool, bool) {
        (true, true)
    }

    pub fn straight(&mut self) {}

    /// Does the program on top still answer? (Windows tells: it is what it asks before it says "not responding".)
    pub fn answers(&self, _: Duration) -> Option<bool> {
        desk::answers()
    }

    pub fn tend(&mut self) {}

    pub fn point(&mut self, x: f64, y: f64) -> Result<(), String> {
        desk::point(x, y)
    }

    pub fn nudge(&mut self, dx: f64, dy: f64) -> Result<(), String> {
        desk::nudge(dx, dy)
    }

    pub fn button(&mut self, n: u8, down: bool) -> Result<(), String> {
        desk::button(n, down)
    }

    pub fn wheel(&mut self, side: bool, back: bool) -> Result<(), String> {
        desk::wheel(side, back)
    }

    pub fn key(&mut self, k: &Key, down: bool) -> Result<(), String> {
        // (a letter is where the user's keyboard has it)
        match (k.ch.and_then(desk::place_of).map(|p| (p, false)).or_else(|| place(k.code)), k.ch) {
            (Some((at, far)), _) => desk::key(at, far, down),
            (None, Some(c)) => desk::letter(c, down),
            _ => Err("this keyboard has no such key".into()),
        }
    }

    pub fn text(&mut self, text: &str, each: Duration) -> Result<(), String> {
        for c in text.chars().filter(|c| *c != '\r') {
            for down in [true, false] {
                match c { '\n' => desk::key(0x1c, false, down)?, '\t' => desk::key(0x0f, false, down)?, c => desk::letter(c, down)? }
                std::thread::sleep(each / 2);
            }
        }
        Ok(())
    }

    pub fn pointer(&mut self) -> Option<(i32, i32)> {
        Some(desk::pointer())
    }
}

/// Where a key is, by the number Linux has for it: the same number for all but those that came later. -> and is it one of these?
fn place(code: u16) -> Option<(u16, bool)> {
    const FAR: &[(u16, u16)] = &[(96, 0x1c), (97, 0x1d), (98, 0x35), (99, 0x37), (100, 0x38), (102, 0x47), (103, 0x48), (104, 0x49), (105, 0x4b), (106, 0x4d), (107, 0x4f), (108, 0x50), (109, 0x51),
        (110, 0x52), (111, 0x53), (113, 0x20), (114, 0x2e), (115, 0x30), (125, 0x5b), (126, 0x5c), (127, 0x5d)];
    match code {
        1..=83 | 86..=88 => Some((code, false)),
        c => FAR.iter().find(|f| f.0 == c).map(|f| (f.1, true)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desk::keys::{combo, key};
    use crate::desk::with;

    #[test]
    fn every_key_has_its_place() {
        for (name, at) in [("enter", (0x1c, false)), ("esc", (1, false)), ("up", (0x48, true)), ("delete", (0x53, true)), ("f5", (0x3f, false)), ("f12", (0x58, false)), ("space", (0x39, false)), ("ctrl", (0x1d, false)), ("win", (0x5b, true))] {
            assert_eq!(place(key(name).unwrap().code), Some(at), "{name}");
        }
    }

    /// As a person does it: a program is opened, a text typed, marked, copied, and looked at. (Takes the desktop: only when asked for.)
    #[test]
    #[ignore]
    fn a_text_is_written() {
        let mut pad = std::process::Command::new("notepad.exe").spawn().unwrap();
        let t0 = Instant::now();
        let w = loop {
            if let Some(w) = with(|d| d.windows()).unwrap().into_iter().rev().find(|w| w.class.eq_ignore_ascii_case("notepad")) { break w }
            assert!(t0.elapsed().as_secs() < 40, "no window: {:#?}", with(|d| d.windows()));
            std::thread::sleep(Duration::from_millis(300));
        };
        std::thread::sleep(Duration::from_secs(1));
        let w = with(|d| d.ready(&w)).unwrap();
        println!("{w:?}");
        let press = |k: &str| with(|d| {
            let all = combo(k)?;
            for k in &all { d.key(k, true)?; std::thread::sleep(Duration::from_millis(20)) }
            for k in all.iter().rev() { d.key(k, false)?; std::thread::sleep(Duration::from_millis(20)) }
            Ok(())
        }).unwrap();
        with(|d| { d.point(f64::from(w.x + w.w / 2), f64::from(w.y + w.h / 2))?; d.button(1, true)?; d.button(1, false) }).unwrap();
        std::thread::sleep(Duration::from_millis(400));
        let text = "Čuck was here: 5 > 3, {ok}?\nA ßü 🎮";
        with(|d| d.text(text, Duration::from_millis(12))).unwrap();
        std::thread::sleep(Duration::from_millis(600));
        press("ctrl+a");
        press("ctrl+c");
        std::thread::sleep(Duration::from_millis(500));
        let got = std::process::Command::new("powershell.exe").args(["-NoProfile", "-Command", "[Console]::OutputEncoding = [Text.Encoding]::UTF8; Get-Clipboard -Raw"]).output().unwrap().stdout;
        let got = String::from_utf8_lossy(&got).replace("\r\n", "\n");
        let (d, v) = with(|d| d.look(Some("notepad"))).unwrap();
        println!("copied: {got:?}\nseen: {}x{} of a window {}x{}, {:?}", d.w, d.h, w.w, w.h, (v.x, v.y, v.k));
        let colours = d.rgb.chunks_exact(3).collect::<std::collections::HashSet<_>>().len();
        let _ = pad.kill();
        for w in with(|d| d.windows()).unwrap().iter().filter(|w| w.class.eq_ignore_ascii_case("notepad")) { chuck_win::running::end(w.pid); }
        assert_eq!(got.trim_end(), text);
        assert!(d.w as i32 == w.w && colours > 3, "{colours} colours");
    }
}
