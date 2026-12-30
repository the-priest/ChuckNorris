//! A Mac's desktop, through what macOS has for that (see `chuck_mac::desk`).

use super::keys::Key;
use super::Win;
use crate::screen::Dots;
use chuck_mac::desk::{self, Hands, Point, Rect};
use std::time::Duration;

const LOOK: &str = "macOS doesn't let Chuck see the screen yet. The user has to allow it once: System Settings › Privacy & Security › Screen & System Audio Recording, switch on Chuck (or the Terminal he runs in), then open him again";
const TOUCH: &str = "macOS doesn't let Chuck use the mouse and keyboard yet. The user has to allow it once: System Settings › Privacy & Security › Accessibility, switch on Chuck (or the Terminal he runs in)";

/// May he look? (macOS asks the user, the first time.)
pub fn eyes() -> Result<(), String> {
    if desk::ask_to_look() { Ok(()) } else { Err(LOOK.into()) }
}

pub fn hands() -> Result<(), String> {
    if desk::ask_to_touch() { Ok(()) } else { Err(TOUCH.into()) }
}

pub fn here() -> bool {
    desk::screen().w > 0.0
}

#[derive(Default)]
pub struct Mac {
    hands: Hands,
}

impl Mac {
    pub fn open() -> Result<Mac, String> {
        if here() { Ok(Mac::default()) } else { Err("nobody is logged in at this Mac's screen".into()) }
    }

    /// The one on top last.
    pub fn windows(&self) -> Vec<Win> {
        let all = desk::windows();
        let top = all.iter().find(|w| w.shown).map(|w| w.id);
        all.iter().rev().map(|w| Win { id: w.id.to_string(), title: if w.title.is_empty() { w.program.clone() } else { w.title.clone() }, class: w.program.clone(), pid: w.pid as u32,
            x: w.at.x as i32, y: w.at.y as i32, w: w.at.w as i32, h: w.at.h as i32, active: Some(w.id) == top, minimized: !w.shown }).collect()
    }

    pub fn focus(&self, id: &str) {
        if let Some(w) = desk::windows().iter().find(|w| w.id.to_string() == id) { desk::front(w) }
    }

    pub fn screen(&self) -> Rect {
        desk::screen()
    }

    fn taken(&self, window: Option<u32>, part: Option<Rect>) -> Result<Dots, String> {
        eyes()?;
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let p = std::env::temp_dir().join(format!("chuck-look-{}-{}.png", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
        let r = desk::picture(window, part, &p).and_then(|()| Dots::open(&p));
        let _ = std::fs::remove_file(&p);
        r
    }

    pub fn window(&self, w: &Win) -> Result<Dots, String> {
        self.taken(Some(w.id.parse().map_err(|_| "no such window")?), None)
    }

    pub fn whole(&self) -> Result<Dots, String> {
        self.taken(None, None)
    }

    pub fn part(&self, x: i32, y: i32, w: u32, h: u32) -> Result<Dots, String> {
        self.taken(None, Some(Rect { x: f64::from(x), y: f64::from(y), w: f64::from(w), h: f64::from(h) }))
    }

    pub fn pointer(&self) -> (i32, i32) {
        let p = desk::pointer();
        (p.x as i32, p.y as i32)
    }

    pub fn point(&mut self, x: f64, y: f64) -> Result<(), String> {
        hands()?;
        self.hands.point(Point { x, y })
    }

    pub fn nudge(&mut self, dx: f64, dy: f64) -> Result<(), String> {
        hands()?;
        self.hands.nudge(dx, dy)
    }

    pub fn button(&mut self, n: u8, down: bool) -> Result<(), String> {
        hands()?;
        self.hands.button(n, down)
    }

    pub fn wheel(&mut self, side: bool, back: bool) -> Result<(), String> {
        hands()?;
        self.hands.wheel(side, back)
    }

    pub fn key(&mut self, k: &Key, down: bool) -> Result<(), String> {
        hands()?;
        match (place(k.code), k.ch) {
            (Some(at), _) => self.hands.key(at, down),
            (None, Some(c)) => self.hands.letter(c, down),
            _ => Err("a Mac's keyboard has no such key".into()),
        }
    }

    pub fn text(&mut self, text: &str, each: Duration) -> Result<(), String> {
        hands()?;
        for c in text.chars().filter(|c| *c != '\r') {
            for down in [true, false] {
                match c { '\n' => self.hands.key(36, down)?, '\t' => self.hands.key(48, down)?, c => self.hands.letter(c, down)? }
                std::thread::sleep(each / 2);
            }
        }
        Ok(())
    }
}

/// Where a key is on a Mac's keyboard, by the number Linux has for it.
fn place(code: u16) -> Option<u16> {
    const AT: &[(u16, u16)] = &[
        (30, 0), (31, 1), (32, 2), (33, 3), (35, 4), (34, 5), (44, 6), (45, 7), (46, 8), (47, 9), (48, 11), (16, 12), (17, 13), (18, 14), (19, 15), (21, 16), (20, 17),
        (2, 18), (3, 19), (4, 20), (5, 21), (7, 22), (6, 23), (13, 24), (10, 25), (8, 26), (12, 27), (9, 28), (11, 29), (27, 30), (24, 31), (22, 32), (26, 33), (23, 34), (25, 35),
        (28, 36), (38, 37), (36, 38), (40, 39), (37, 40), (39, 41), (43, 42), (51, 43), (53, 44), (49, 45), (50, 46), (52, 47), (15, 48), (57, 49), (41, 50), (14, 51), (1, 53),
        (125, 55), (42, 56), (58, 57), (56, 58), (29, 59), (54, 60), (100, 61), (97, 62),
        (59, 122), (60, 120), (61, 99), (62, 118), (63, 96), (64, 97), (65, 98), (66, 100), (67, 101), (68, 109), (87, 103), (88, 111),
        (110, 114), (102, 115), (104, 116), (111, 117), (107, 119), (109, 121), (105, 123), (106, 124), (108, 125), (103, 126),
        (96, 76), (78, 69), (74, 78), (55, 67), (98, 75), (82, 82), (79, 83), (80, 84), (81, 85), (75, 86), (76, 87), (77, 88), (71, 89), (72, 91), (73, 92),
        (113, 74), (114, 73), (115, 72),
    ];
    AT.iter().find(|k| k.0 == code).map(|k| k.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::desk::keys::key;

    #[test]
    fn every_key_has_its_place() {
        for (name, at) in [("a", 0), ("z", 6), ("0", 29), ("enter", 36), ("cmd", 55), ("up", 126), ("f5", 96), ("space", 49), ("/", 44), ("esc", 53), ("backspace", 51)] {
            assert_eq!(place(key(name).unwrap().code), Some(at), "{name}");
        }
        let all: Vec<u16> = (1..=125).filter_map(place).collect();
        let mut one = all.clone();
        one.sort_unstable();
        one.dedup();
        assert_eq!(all.len(), one.len(), "two keys in one place");
    }

    /// As a person does it: a program is opened, a text typed, marked, copied, and looked at. (Takes the desktop: only when asked for.)
    #[test]
    #[ignore]
    fn a_text_is_written() {
        use crate::desk::{keys::combo, with};
        let run = |p: &str, a: &[&str]| String::from_utf8_lossy(&std::process::Command::new(p).args(a).output().unwrap().stdout).into_owned();
        let f = std::env::temp_dir().join("chuck writes.txt");
        std::fs::write(&f, "").unwrap();
        run("/usr/bin/open", &["-a", "TextEdit", &f.display().to_string()]);
        let find = || with(|d| d.windows()).unwrap().into_iter().rev().find(|w| w.class == "TextEdit");
        let t0 = std::time::Instant::now();
        let w = loop {
            if let Some(w) = find() { break w }
            assert!(t0.elapsed().as_secs() < 30, "no window: {:#?}", with(|d| d.windows()));
            std::thread::sleep(Duration::from_millis(300));
        };
        println!("{w:?}");
        let w = with(|d| d.ready(&w)).unwrap();
        let press = |k: &str| with(|d| {
            let all = combo(k)?;
            for k in &all { d.key(k, true)?; std::thread::sleep(Duration::from_millis(20)) }
            for k in all.iter().rev() { d.key(k, false)?; std::thread::sleep(Duration::from_millis(20)) }
            Ok(())
        }).unwrap();
        with(|d| { d.point(f64::from(w.x + w.w / 2), f64::from(w.y + w.h / 2))?; d.button(1, true)?; d.button(1, false) }).unwrap();
        std::thread::sleep(Duration::from_millis(400));
        with(|d| d.text("Čuck was here: 5 > 3, {ok}?\nA ßü 🎮", Duration::from_millis(12))).unwrap();
        std::thread::sleep(Duration::from_millis(600));
        press("cmd+a");
        press("cmd+c");
        std::thread::sleep(Duration::from_millis(500));
        let got = run("/usr/bin/pbpaste", &[]);
        let (d, v) = with(|d| d.look(Some("TextEdit"))).unwrap();
        println!("copied: {got:?}\nseen: {}x{} of a window {}x{}, {:?}", d.w, d.h, w.w, w.h, (v.x, v.y, v.k));
        let (all, _) = with(|d| d.look(None)).unwrap();
        println!("the whole: {}x{}", all.w, all.h);
        run("/usr/bin/pkill", &["-x", "TextEdit"]);
        assert_eq!(got.trim_end(), "Čuck was here: 5 > 3, {ok}?\nA ßü 🎮");
        assert!(d.w >= w.w as u32 && all.w >= 800);
    }
}
