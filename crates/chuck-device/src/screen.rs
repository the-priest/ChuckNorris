//! Seeing and using a screen: this computer's desktop (Wayland or X11) and
//! an Android phone's. A picture is made no larger than what a model sees
//! well, and points given on it are turned back into the screen's own.

use crate::found::adb;
use crate::reach::{quote, Hands};
use crate::{Device, Link, Os};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// The longest side of a picture for the model.
const MAX_SIDE: u32 = 1568;

/// One thing done on a screen. Points are on the picture last seen.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Click(f64, f64),
    Double(f64, f64),
    Right(f64, f64),
    Move(f64, f64),
    /// One of the four above, on words read there.
    On(On, String),
    Drag(f64, f64, f64, f64),
    Type(String),
    Press(String),
    Scroll(i32),
    Wait(u64),
    /// Not done, but looked at afterwards: this part from near.
    Zoom(f64, f64, f64, f64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum On {
    Click,
    Double,
    Right,
    Move,
}

impl On {
    fn at(self, (x, y): (f64, f64)) -> Act {
        match self {
            On::Click => Act::Click(x, y),
            On::Double => Act::Double(x, y),
            On::Right => Act::Right(x, y),
            On::Move => Act::Move(x, y),
        }
    }
}

/// The action lines under a ```screen```.
pub fn parse(body: &str) -> Result<Vec<Act>, String> {
    let mut out = Vec::new();
    for l in body.lines().map(str::trim_start).filter(|l| !l.trim().is_empty()) {
        let (verb, rest) = l.split_once(char::is_whitespace).unwrap_or((l, ""));
        let verb = verb.trim_end_matches(':').to_lowercase();
        let nums: Vec<f64> = rest.split([',', ' ']).filter(|s| !s.is_empty()).filter_map(|s| s.parse().ok()).filter(|n: &f64| n.is_finite()).collect();
        let on = |how: On| match nums[..] {
            [x, y] if x >= 0.0 && y >= 0.0 => Ok(how.at((x, y))),
            // (words to be clicked: in quotes, or not a number among them)
            _ => match rest.trim().trim_matches(['"', '\'', '`', '“', '”']) {
                w if w.len() < rest.trim().len() && !w.trim().is_empty() || !w.is_empty() && nums.is_empty() && !w.contains(',') => Ok(Act::On(how, w.trim().to_string())),
                _ => Err(format!("`{l}`: say where on the picture, e.g. `{verb} 640,360`, or which words, e.g. `{verb} \"Save\"`")),
            },
        };
        let two = |what: &str| match nums[..] {
            [a, b, c, d] if nums.iter().all(|n| *n >= 0.0) => Ok((a, b, c, d)),
            _ => Err(format!("`{l}`: say {what}, e.g. `{verb} 100,200 300,400`")),
        };
        out.push(match verb.as_str() {
            "click" | "tap" => on(On::Click)?,
            "double" | "doubleclick" => on(On::Double)?,
            "right" | "rightclick" | "hold" => on(On::Right)?,
            "move" | "hover" => on(On::Move)?,
            "drag" | "swipe" => two("from and to").map(|(a, b, c, d)| Act::Drag(a, b, c, d))?,
            "zoom" => two("which part, from its top left to its bottom right").map(|(a, b, c, d)| Act::Zoom(a.min(c), b.min(d), a.max(c), b.max(d)))?,
            "type" if !rest.is_empty() => Act::Type(rest.to_string()),
            "press" | "key" if !rest.trim().is_empty() => Act::Press(rest.trim().to_string()),
            "scroll" => Act::Scroll(rest.trim().parse::<i32>().ok().filter(|n| n.abs() <= 50).ok_or(format!("`{l}`: how many notches down (negative: up)?"))?),
            "wait" => Act::Wait(rest.trim().trim_end_matches("ms").trim().parse::<u64>().unwrap_or(500).min(20_000)),
            _ => return Err(format!("`{l}`: I know click, double, right, move, drag, type, press, scroll, wait and zoom")),
        });
    }
    if out.len() > 25 {
        return Err("at most 25 actions, then look again".into());
    }
    Ok(out)
}

/// What was done, for the user: "clicked “Save”, typed “hello”, 3 clicks".
pub fn told(acts: &[Act]) -> String {
    let mut out: Vec<(String, usize)> = Vec::new();
    for a in acts {
        let t = match a {
            Act::On(On::Click, w) => format!("clicked “{w}”"),
            Act::On(On::Double, w) => format!("double-clicked “{w}”"),
            Act::On(On::Right, w) => format!("right-clicked “{w}”"),
            Act::Click(..) => "click".into(),
            Act::Double(..) => "double click".into(),
            Act::Right(..) => "right click".into(),
            Act::Drag(..) => "drag".into(),
            Act::Type(t) => format!("typed “{}”", t.chars().take(40).collect::<String>()),
            Act::Press(k) => format!("pressed {k}"),
            Act::Scroll(_) => "scrolled".into(),
            Act::Move(..) | Act::On(On::Move, _) | Act::Wait(_) | Act::Zoom(..) => continue,
        };
        match out.last_mut() {
            Some((l, n)) if *l == t => *n += 1,
            _ => out.push((t, 1)),
        }
    }
    out.into_iter().map(|(t, n)| match (n, t.ends_with("click") || t == "drag") {
        (1, _) => t,
        (n, true) => format!("{n} {t}s"),
        (n, false) => format!("{t} {n} times"),
    }).collect::<Vec<_>>().join(", ")
}

impl Shot {
    /// Two pictures of the same: the same words on it, or (without any) the same dots.
    pub fn looks_like(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        if self.words.is_empty() {
            std::fs::read(&self.path).unwrap_or_default().hash(&mut h);
        }
        self.words.iter().for_each(|w| w.text.hash(&mut h));
        h.finish()
    }
}

/// What a screen says somewhere: in the middle of it is (x, y).
#[derive(Clone, Debug, PartialEq)]
pub struct Said {
    pub text: String,
    pub x: f64,
    pub y: f64,
    /// It can be tapped (a phone tells).
    pub tap: bool,
    /// Each word, from where to where.
    parts: Vec<(String, f64, f64)>,
}

/// A picture of a screen, sized for the model.
#[derive(Clone, Debug)]
pub struct Shot {
    pub path: PathBuf,
    pub width: u32,
    pub height: u32,
    /// Picture points times this are the screen's.
    pub scale: f64,
    pub words: Vec<Said>,
    /// The words were looked for (a phone tells them, or a reader of pictures is here).
    pub read: bool,
}

/// Where on the picture `what` stands.
pub(crate) fn find(what: &str, seen: &Shot) -> Result<(f64, f64), String> {
    // (letters and digits only: a reader takes a sign for another, and leaves out spaces)
    let flat = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<Vec<char>>();
    let want = flat(&what.replace(['×', '✕'], "x"));
    if !seen.read {
        return Err(format!("the words on this screen can't be read here (tesseract isn't installed): give the point of “{what}” on the picture"));
    }
    if want.is_empty() {
        return Err(format!("“{what}” has no letters to look for: give its point"));
    }
    // how well it fits (all of it, whole words, within one), and where
    let mut at: Vec<(u8, f64, f64)> = Vec::new();
    for s in &seen.words {
        let mut all: Vec<(char, f64, bool, bool)> = Vec::new();
        for (w, x0, x1) in &s.parts {
            let cs = flat(&w.replace('×', "x"));
            let n = cs.len();
            all.extend(cs.into_iter().enumerate().map(|(i, c)| (c, x0 + (x1 - x0) * (i as f64 + 0.5) / n as f64, i == 0, i + 1 == n)));
        }
        for i in 0..(all.len() + 1).saturating_sub(want.len()) {
            let hit = &all[i..i + want.len()];
            if hit.iter().map(|h| h.0).eq(want.iter().copied()) {
                let fit = if hit.len() == all.len() { 0 } else if hit[0].2 && hit[hit.len() - 1].3 { 1 } else { 2 };
                at.push((fit + if s.tap { 0 } else { 3 }, (hit[0].1 + hit[hit.len() - 1].1) / 2.0, s.y));
            }
        }
    }
    let best = at.iter().map(|a| a.0).min();
    at.retain(|a| Some(a.0) == best);
    match at[..] {
        [(_, x, y)] => Ok((x, y)),
        [] => Err(format!("“{what}” wasn't on the last picture: look again (an empty ```screen```), or give its point")),
        _ => Err(format!("“{what}” is there {} times ({}): give the point of the one you mean", at.len(),
                         at.iter().take(8).map(|(_, x, y)| format!("{x:.0},{y:.0}")).collect::<Vec<_>>().join("; "))),
    }
}

/// A part of a picture: left, top, right, bottom.
pub type Corners = (f64, f64, f64, f64);

/// The dots of a picture: red, green, blue.
pub(crate) struct Dots {
    pub w: u32,
    pub h: u32,
    pub rgb: Vec<u8>,
}

impl Dots {
    pub(crate) fn open(path: &Path) -> Result<Dots, String> {
        let err = |e: String| format!("the picture couldn't be read: {e}");
        let mut dec = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).map_err(|e| err(e.to_string()))?));
        dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
        let mut r = dec.read_info().map_err(|e| err(e.to_string()))?;
        let (w, h) = (r.info().width, r.info().height);
        if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 120_000_000 {
            return Err(err(format!("{w}x{h}")));
        }
        let mut buf = vec![0; r.output_buffer_size().ok_or_else(|| err("too big".into()))?];
        let info = r.next_frame(&mut buf).map_err(|e| err(e.to_string()))?;
        let ch = info.color_type.samples();
        let mut rgb = Vec::with_capacity(w as usize * h as usize * 3);
        for row in buf.chunks(info.line_size).take(h as usize) {
            for p in row[..w as usize * ch].chunks(ch) {
                rgb.extend(if ch >= 3 { [p[0], p[1], p[2]] } else { [p[0]; 3] });
            }
        }
        Ok(Dots { w, h, rgb })
    }

    /// The part from (x0, y0) to (x1, y1).
    fn part(&self, x0: u32, y0: u32, x1: u32, y1: u32) -> Dots {
        let mut rgb = Vec::with_capacity(((x1 - x0) * (y1 - y0) * 3) as usize);
        for y in y0..y1 {
            let at = |x: u32| (y as usize * self.w as usize + x as usize) * 3;
            rgb.extend_from_slice(&self.rgb[at(x0)..at(x1)]);
        }
        Dots { w: x1 - x0, h: y1 - y0, rgb }
    }

    /// `k` times as large: smaller by averaging, larger by going from dot to dot.
    fn sized(&self, k: f64) -> Dots {
        let (w, h) = (((f64::from(self.w) * k).round() as u32).max(1), ((f64::from(self.h) * k).round() as u32).max(1));
        let mut rgb = Vec::with_capacity((w as usize * h as usize) * 3);
        let dot = |x: u32, y: u32| { let i = (y as usize * self.w as usize + x as usize) * 3; &self.rgb[i..i + 3] };
        // of each new column: the old ones it is made of
        let (sx, sy) = (f64::from(self.w) / f64::from(w), f64::from(self.h) / f64::from(h));
        for y in 0..h {
            if k < 1.0 {
                let (y0, y1) = ((f64::from(y) * sy) as u32, ((f64::from(y + 1) * sy).ceil() as u32).min(self.h));
                for x in 0..w {
                    let (x0, x1) = ((f64::from(x) * sx) as u32, ((f64::from(x + 1) * sx).ceil() as u32).min(self.w));
                    let (mut sum, mut n) = ([0u32; 3], 0u32);
                    for yy in y0..y1 {
                        for xx in x0..x1 {
                            dot(xx, yy).iter().zip(&mut sum).for_each(|(p, s)| *s += u32::from(*p));
                            n += 1;
                        }
                    }
                    rgb.extend(sum.map(|s| (s / n.max(1)) as u8));
                }
            } else {
                let fy = ((f64::from(y) + 0.5) * sy - 0.5).max(0.0);
                let (y0, y1) = (fy as u32, (fy as u32 + 1).min(self.h - 1));
                for x in 0..w {
                    let fx = ((f64::from(x) + 0.5) * sx - 0.5).max(0.0);
                    let (x0, x1) = (fx as u32, (fx as u32 + 1).min(self.w - 1));
                    let (a, b, c, d) = (dot(x0, y0), dot(x1, y0), dot(x0, y1), dot(x1, y1));
                    let (tx, ty) = (fx.fract(), fy.fract());
                    for i in 0..3 {
                        let up = f64::from(a[i]) * (1.0 - tx) + f64::from(b[i]) * tx;
                        let low = f64::from(c[i]) * (1.0 - tx) + f64::from(d[i]) * tx;
                        rgb.push((up * (1.0 - ty) + low * ty).round() as u8);
                    }
                }
            }
        }
        Dots { w, h, rgb }
    }

    fn save(&self, path: &Path) -> Result<(), String> {
        let tmp = path.with_extension("small.png");
        {
            let f = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
            let mut e = png::Encoder::new(std::io::BufWriter::new(f), self.w, self.h);
            e.set_color(png::ColorType::Rgb);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().and_then(|mut w| w.write_image_data(&self.rgb)).map_err(|e| e.to_string())?;
        }
        std::fs::rename(&tmp, path).map_err(|e| e.to_string())
    }
}

/// Bring a PNG down to what a model sees well, its words read before.
fn shrink(path: &Path, read: bool) -> Result<Shot, String> {
    let all = Dots::open(path)?;
    let words = if read { crate::letters::read(&all, path) } else { None };
    let scale = (f64::from(all.w.max(all.h)) / f64::from(MAX_SIDE)).max(1.0);
    let (mut width, mut height) = (all.w, all.h);
    if scale > 1.0 {
        let d = all.sized(1.0 / scale);
        d.save(path)?;
        (width, height) = (d.w, d.h);
    }
    let read = words.is_some();
    let mut words = words.unwrap_or_default();
    words.iter_mut().for_each(|w| w.moved(1.0 / scale, 0.0, 0.0));
    crate::letters::in_order(&mut words);
    Ok(Shot { path: path.into(), width, height, scale, words, read })
}

impl Said {
    pub(crate) fn new(parts: Vec<(String, f64, f64)>, x: f64, y: f64) -> Said {
        Said { text: parts.iter().map(|p| p.0.as_str()).collect::<Vec<_>>().join(" "), x, y, tap: false, parts }
    }

    fn moved(&mut self, k: f64, dx: f64, dy: f64) {
        (self.x, self.y) = (self.x * k + dx, self.y * k + dy);
        self.parts.iter_mut().for_each(|p| (p.1, p.2) = (p.1 * k + dx, p.2 * k + dx));
    }
}

/// One part of what `seen` was a picture of, from near. Its words stand where they are on `seen`.
fn near(path: &Path, seen: &Shot, (x0, y0, x1, y1): Corners, read: bool) -> Result<Shot, String> {
    let all = Dots::open(path)?;
    let on = |v: f64, most: u32| ((v * seen.scale).round() as u32).min(most);
    let (a, b, c, d) = (on(x0, all.w), on(y0, all.h), on(x1, all.w), on(y1, all.h));
    if c < a + 8 || d < b + 8 {
        return Err(format!("that part is too small, or off the picture, which is {}x{}", seen.width, seen.height));
    }
    let part = all.part(a, b, c, d);
    let words = if read { crate::letters::read(&part, path) } else { None };
    let most = f64::from(part.w.max(part.h));
    let k = (f64::from(MAX_SIDE) / most).clamp(0.05, if most < 800.0 { 2.0 } else { 1.0 });
    let small;
    let p = if (k - 1.0).abs() > 0.01 { small = part.sized(k); &small } else { &part };
    p.save(path)?;
    let read = words.is_some();
    let mut words = words.unwrap_or_default();
    words.iter_mut().for_each(|w| w.moved(1.0 / seen.scale, f64::from(a) / seen.scale, f64::from(b) / seen.scale));
    Ok(Shot { path: path.into(), width: p.w, height: p.h, scale: seen.scale, words, read })
}

pub(crate) fn here(bin: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(bin).is_file()))
}

fn wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty())
}

/// This computer's session: is there a screen at all?
pub fn has_display() -> bool {
    wayland() || std::env::var_os("DISPLAY").is_some_and(|v| !v.is_empty())
}

/// The command that takes a picture of this desktop into `$F`.
fn taker() -> Result<&'static str, String> {
    if !has_display() {
        return Err("there is no desktop here (no graphical session)".into());
    }
    let desk = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default().to_lowercase();
    let ways: [(&str, bool, &str); 7] = [
        ("spectacle", desk.contains("kde"), "spectacle -b -n -f -o \"$F\" && for i in 1 2 3 4 5 6 7 8 9 10; do [ -s \"$F\" ] && break; sleep 0.2; done"),
        ("grim", wayland() && !desk.contains("gnome") && !desk.contains("kde"), "grim \"$F\""),
        ("gnome-screenshot", true, "gnome-screenshot -f \"$F\""),
        ("maim", !wayland(), "maim -u \"$F\""), // (without the pointer: it covers letters)
        ("scrot", !wayland(), "scrot -o \"$F\""),
        ("import", !wayland(), "import -window root \"$F\""),
        ("spectacle", true, "spectacle -b -n -f -o \"$F\""),
    ];
    ways.iter().find(|(b, fits, _)| *fits && here(b)).map(|w| w.2).ok_or_else(|| format!(
        "no screenshot program for this desktop: install {}", if desk.contains("gnome") { "gnome-screenshot" } else if desk.contains("kde") { "spectacle" }
            else if wayland() { "grim" } else { "maim (or scrot)" }))
}

/// Take a picture of the device's screen into `dir`, and read what is on it.
/// `part`: of what was seen, only this, from near.
pub fn shot(hands: &Hands, dir: &Path, part: Option<(&Shot, Corners)>) -> Result<Shot, String> {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("screen-{}-{}-{}.png", std::process::id(), chuck_sandbox::now_secs() as u64,
                                N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)));
    let f = quote(&path.display().to_string());
    let line = match &hands.dev.link {
        Link::Local => format!("umask 077; F={f}; {}", taker()?),
        Link::Adb { serial } => format!("umask 077; {} -s {} exec-out screencap -p > {f}", quote(&adb()), quote(serial)),
        _ => return Err(format!("{}'s screen can't be seen from here", hands.dev.name)),
    };
    let this = Device::this();
    let r = Hands { dev: &this, stop: hands.stop.clone(), timeout: Duration::from_secs(20) }.run(&line)?;
    if !std::fs::metadata(&path).is_ok_and(|m| m.len() > 100) {
        let _ = std::fs::remove_file(&path);
        return Err(format!("no picture came: {}", r.output.lines().last().unwrap_or("the program said nothing")));
    }
    if let Some((seen, corners)) = part {
        return near(&path, seen, corners, true);
    }
    // (a phone tells itself what is on its screen, but not inside a game or a page)
    let phone = hands.dev.os == Os::Android;
    let told = if phone { said(hands) } else { Vec::new() };
    let mut s = shrink(&path, told.is_empty())?;
    if !told.is_empty() {
        (s.words, s.read) = (told, true);
        let k = 1.0 / s.scale;
        s.words.iter_mut().for_each(|w| w.moved(k, 0.0, 0.0));
        crate::letters::in_order(&mut s.words);
    }
    Ok(s)
}

/// After a closer look: what was read there takes the place of what was read from afar.
pub fn better(whole: &mut Shot, near: &Shot, (x0, y0, x1, y1): Corners) {
    if near.read && !near.words.is_empty() {
        whole.words.retain(|w| w.x < x0 || w.x > x1 || w.y < y0 || w.y > y1);
        whole.words.extend(near.words.iter().cloned());
        crate::letters::in_order(&mut whole.words);
        whole.read = true;
    }
}

/// Key names people and models write, as X11 calls them.
fn xkey(k: &str) -> String {
    k.split('+').map(|p| match p.trim().to_lowercase().as_str() {
        "enter" | "return" => "Return".into(), "esc" | "escape" => "Escape".into(), "tab" => "Tab".into(), "space" => "space".into(),
        "backspace" => "BackSpace".into(), "delete" | "del" => "Delete".into(), "up" => "Up".into(), "down" => "Down".into(),
        "left" => "Left".into(), "right" => "Right".into(), "home" => "Home".into(), "end" => "End".into(),
        "pageup" | "pgup" => "Prior".into(), "pagedown" | "pgdn" => "Next".into(), "ctrl" | "control" => "ctrl".into(),
        "alt" => "alt".into(), "shift" => "shift".into(), "super" | "win" | "meta" | "cmd" => "super".into(),
        f if f.len() <= 3 && f.starts_with('f') && f[1..].parse::<u8>().is_ok() => f.to_uppercase(),
        _ => p.trim().to_string(),
    }).collect::<Vec<String>>().join("+")
}

/// Linux input codes, for ydotool.
fn code(k: &str) -> Option<u16> {
    const ROWS: [(&str, u16); 4] = [("1234567890-=", 2), ("qwertyuiop[]", 16), ("asdfghjkl;'`", 30), ("\\zxcvbnm,./", 43)];
    Some(match k.trim().to_lowercase().as_str() {
        "enter" | "return" => 28, "esc" | "escape" => 1, "tab" => 15, "space" => 57, "backspace" => 14, "delete" | "del" => 111,
        "up" => 103, "down" => 108, "left" => 105, "right" => 106, "home" => 102, "end" => 107, "pageup" | "pgup" => 104,
        "pagedown" | "pgdn" => 109, "ctrl" | "control" => 29, "alt" => 56, "shift" => 42, "super" | "win" | "meta" | "cmd" => 125,
        "f11" => 87, "f12" => 88,
        f if f.starts_with('f') && f.len() == 2 => 58 + f[1..].parse::<u16>().ok().filter(|n| *n > 0)?,
        c if c.chars().count() == 1 => ROWS.iter().find_map(|(r, base)| r.find(c).map(|i| base + i as u16))?,
        _ => return None,
    })
}

/// Where the service that moves the mouse on Wayland listens: said, or one of its two usual places.
fn ydotool_socket() -> Option<PathBuf> {
    let usual = [std::env::var_os("XDG_RUNTIME_DIR").map(|d| PathBuf::from(d).join(".ydotool_socket")), Some("/tmp/.ydotool_socket".into())];
    std::env::var_os("YDOTOOL_SOCKET").filter(|v| !v.is_empty()).map(PathBuf::from).into_iter().chain(usual.into_iter().flatten()).find(|p| p.exists())
}

/// Can the mouse and keyboard be used here? If not, what is missing.
pub fn hands() -> Result<(), String> {
    const HOW: &str = "`systemctl --user enable --now ydotool`; the user must be in the `input` group and log in again";
    match (wayland(), here("xdotool"), here("ydotool")) {
        (false, true, _) => Ok(()),
        (false, false, _) => Err(format!("to use the mouse and keyboard here, xdotool is needed: {}", chuck_tools::packages::how("xdotool"))),
        (true, _, false) => Err(format!("to use the mouse and keyboard on Wayland, ydotool is needed: {}, then start its service ({HOW})", chuck_tools::packages::how("ydotool"))),
        (true, _, true) if ydotool_socket().is_none() => Err(format!("to use the mouse and keyboard on Wayland, ydotool's service has to run ({HOW})")),
        _ => Ok(()),
    }
}

/// Can the words on it be read?
pub fn reads() -> bool {
    here("tesseract")
}

/// Can a picture of this desktop be taken? If not, what is missing.
pub fn eyes() -> Result<(), String> {
    taker().map(|_| ())
}

/// The commands that do `acts` on this desktop. `scale`: of the picture the
/// points are on.
fn desktop(acts: &[Act], scale: f64) -> Result<String, String> {
    let p = |x: f64, y: f64| ((x * scale).round() as i64, (y * scale).round() as i64);
    let x11 = !wayland();
    hands()?;
    let mut s = String::from("set -e\n");
    if let Some(at) = ydotool_socket().filter(|_| !x11) {
        s.push_str(&format!("export YDOTOOL_SOCKET={}\n", quote(&at.display().to_string())));
    }
    for a in acts {
        let go = |x: f64, y: f64| {
            let (x, y) = p(x, y);
            if x11 { format!("xdotool mousemove --sync {x} {y}") } else { format!("ydotool mousemove --absolute -x {x} -y {y}") }
        };
        s.push_str(&match a {
            Act::Click(x, y) => format!("{}; {}", go(*x, *y), if x11 { "xdotool click 1" } else { "ydotool click 0xC0" }),
            Act::Double(x, y) => format!("{}; {}", go(*x, *y), if x11 { "xdotool click --repeat 2 --delay 80 1" } else { "ydotool click --repeat 2 --next-delay 80 0xC0" }),
            Act::Right(x, y) => format!("{}; {}", go(*x, *y), if x11 { "xdotool click 3" } else { "ydotool click 0xC1" }),
            Act::Move(x, y) => go(*x, *y),
            Act::Drag(a, b, c, d) => if x11 { format!("{}; xdotool mousedown 1; {}; sleep 0.1; xdotool mouseup 1", go(*a, *b), go(*c, *d)) }
                else { format!("{}; ydotool click 0x40; {}; sleep 0.1; ydotool click 0x80", go(*a, *b), go(*c, *d)) },
            Act::Type(t) => if x11 { format!("xdotool type --delay 12 -- {}", quote(t)) } else if here("wtype") { format!("wtype -- {}", quote(t)) }
                else { format!("ydotool type -- {}", quote(t)) },
            Act::Press(k) => if x11 { format!("xdotool key -- {}", quote(&xkey(k))) } else {
                let codes: Vec<u16> = k.split('+').map(|x| code(x).ok_or(format!("I don't know the key `{x}`"))).collect::<Result<_, _>>()?;
                let down = codes.iter().map(|c| format!("{c}:1"));
                format!("ydotool key {}", down.chain(codes.iter().rev().map(|c| format!("{c}:0"))).collect::<Vec<_>>().join(" "))
            },
            Act::Scroll(n) => if x11 { format!("xdotool click --repeat {} --delay 30 {}", n.abs().max(1), if *n >= 0 { 5 } else { 4 }) }
                else { format!("ydotool mousemove --wheel -x 0 -y {}", -n) },
            Act::Wait(ms) => format!("sleep {:.2}", *ms as f64 / 1000.0),
            Act::On(..) | Act::Zoom(..) => continue,
        });
        s.push_str("\nsleep 0.12\n");
    }
    Ok(s)
}

/// The commands that do `acts` on an Android phone (run there).
fn phone(acts: &[Act], scale: f64, size: (u32, u32)) -> Result<String, String> {
    let p = |x: f64, y: f64| format!("{} {}", (x * scale).round() as i64, (y * scale).round() as i64);
    let (w, h) = (f64::from(size.0), f64::from(size.1));
    let mut s = String::new();
    for a in acts {
        s.push_str(&match a {
            Act::Click(x, y) | Act::Move(x, y) => format!("input tap {}", p(*x, *y)),
            Act::Double(x, y) => format!("input tap {0}; input tap {0}", p(*x, *y)),
            Act::Right(x, y) => format!("input swipe {0} {0} 700", p(*x, *y)),
            Act::Drag(a, b, c, d) => format!("input swipe {} {} 350", p(*a, *b), p(*c, *d)),
            Act::Type(t) => {
                if !t.is_ascii() {
                    return Err("Android's `input` types plain letters only (no accents or emoji)".into());
                }
                format!("input text {}", quote(&t.replace('%', "%%").replace(' ', "%s")))
            }
            Act::Press(k) => format!("input keyevent {}", match k.to_lowercase().as_str() {
                "back" | "esc" | "escape" => "4".to_string(), "home" => "3".into(), "enter" | "return" => "66".into(), "recent" | "recents" => "187".into(),
                "power" => "26".into(), "wake" => "224".into(), "volumeup" => "24".into(), "volumedown" => "25".into(), "tab" => "61".into(),
                "backspace" | "delete" => "67".into(), "up" => "19".into(), "down" => "20".into(), "left" => "21".into(), "right" => "22".into(),
                o if o.starts_with("keycode_") && o.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') => o.to_uppercase(),
                o => return Err(format!("I don't know the key `{o}` on a phone (back, home, enter, recents, power, wake, volumeup…)")),
            }),
            Act::Scroll(n) => {
                let d = (f64::from(*n) * h * 0.08).clamp(-h * 0.6, h * 0.6) / 2.0;
                format!("input swipe {} {} 300", p(w / 2.0, h / 2.0 + d), p(w / 2.0, h / 2.0 - d))
            }
            Act::Wait(ms) => format!("sleep {:.2}", *ms as f64 / 1000.0),
            Act::On(..) | Act::Zoom(..) => continue,
        });
        s.push_str("\nsleep 0.3\n");
    }
    Ok(s)
}

/// Chuck's own window has the keyboard now (the window says so): what is typed blindly would be said to Chuck himself.
pub static OWN_WINDOW: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Would the first thing typed go into Chuck's own window?
fn to_itself(acts: &[Act]) -> bool {
    OWN_WINDOW.load(std::sync::atomic::Ordering::Relaxed)
        && acts.iter().find(|a| !matches!(a, Act::Wait(_) | Act::Move(..) | Act::Zoom(..) | Act::Scroll(_) | Act::On(On::Move, _))).is_some_and(|a| match a {
            Act::Type(_) => true,
            // (going to another window, or opening something, is fine from here)
            Act::Press(k) => { let k = k.to_lowercase(); !["alt", "super", "win", "meta", "cmd"].iter().any(|m| k.contains(m)) }
            _ => false,
        })
}

/// Do them. `seen`: the picture the points are on.
pub fn act(hands: &Hands, acts: &[Act], seen: Option<&Shot>) -> Result<(), String> {
    let pointed = acts.iter().any(|a| matches!(a, Act::Click(..) | Act::Double(..) | Act::Right(..) | Act::Move(..) | Act::Drag(..) | Act::On(..)));
    if pointed && seen.is_none() {
        return Err("look first (an empty ```screen```), then give points on that picture".into());
    }
    let (scale, size) = seen.map_or((1.0, (1080, 1920)), |s| (s.scale, (s.width, s.height)));
    let mut found: Vec<Act> = Vec::new();
    if let Some(s) = seen {
        for a in acts {
            found.push(match a {
                Act::On(how, what) => how.at(find(what, s)?),
                a => a.clone(),
            });
            let far = |x: &f64, y: &f64| *x > f64::from(s.width) || *y > f64::from(s.height);
            if matches!(a, Act::Click(x, y) | Act::Double(x, y) | Act::Right(x, y) | Act::Move(x, y) if far(x, y))
                || matches!(a, Act::Drag(x, y, u, v) if far(x, y) || far(u, v)) {
                return Err(format!("{a:?} is off the picture, which is {}x{}", s.width, s.height));
            }
        }
    }
    let acts = if seen.is_some() { &found[..] } else { acts };
    if hands.dev.link == Link::Local && to_itself(acts) {
        return Err("Chuck's own window has the keyboard now, so that would be typed to Chuck. Click into the window it is for first, in the same block, then type".into());
    }
    let cmd = match (&hands.dev.link, hands.dev.os) {
        (Link::Local, _) => desktop(acts, scale)?,
        (Link::Adb { .. }, Os::Android) => phone(acts, scale, size)?,
        _ => return Err(format!("{}'s screen can't be used from here", hands.dev.name)),
    };
    let r = hands.run(&cmd)?;
    if r.ok() { Ok(()) } else { Err(format!("it didn't all go through: {}", r.output.trim())) }
}

/// What a phone's screen says and where, in its own points.
fn said(hands: &Hands) -> Vec<Said> {
    let Ok(r) = hands.run("uiautomator dump /sdcard/.chuck-ui.xml >/dev/null 2>&1 && cat /sdcard/.chuck-ui.xml; rm -f /sdcard/.chuck-ui.xml") else { return Vec::new() };
    read_ui(&r.output)
}

fn read_ui(xml: &str) -> Vec<Said> {
    static NODE: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    static ATTR: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let node = NODE.get_or_init(|| regex::Regex::new(r"<node [^>]*>").unwrap());
    let attr = ATTR.get_or_init(|| regex::Regex::new(r#"([\w-]+)="([^"]*)""#).unwrap());
    node.find_iter(xml).filter_map(|n| {
        let a: std::collections::HashMap<&str, &str> = attr.captures_iter(n.as_str()).map(|c| (c.get(1).unwrap().as_str(), c.get(2).unwrap().as_str())).collect();
        if a.get("password") == Some(&"true") {
            return None;
        }
        let text = [a.get("text"), a.get("content-desc")].into_iter().flatten().find(|t| !t.trim().is_empty())?;
        let b: Vec<i64> = a.get("bounds")?.split(['[', ']', ',']).filter_map(|x| x.parse().ok()).collect();
        let [x0, y0, x1, y1] = b[..] else { return None };
        let c = |a: i64, b: i64| (a + b) as f64 / 2.0;
        let t = text.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#10;", " ");
        // (its place is all of it: where in it the letters are isn't told)
        let mid = c(x0, x1);
        Some(Said { text: t.chars().take(80).collect(), x: mid, y: c(y0, y1), tap: a.get("clickable") == Some(&"true"), parts: vec![(t, mid, mid)] })
    }).take(80).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions_are_read_and_nonsense_is_refused() {
        assert_eq!(parse("click 10,20\ntype hello there\npress ctrl+s\nscroll -3\ndrag 1,2 3,4\nwait 300ms\nclick \"Save as…\"\ndouble My Files\nzoom 30,40 10,20").unwrap(),
                   vec![Act::Click(10.0, 20.0), Act::Type("hello there".into()), Act::Press("ctrl+s".into()), Act::Scroll(-3),
                        Act::Drag(1.0, 2.0, 3.0, 4.0), Act::Wait(300), Act::On(On::Click, "Save as…".into()), Act::On(On::Double, "My Files".into()),
                        Act::Zoom(10.0, 20.0, 30.0, 40.0)]);
        for bad in ["explode", "click -1,5", "click NaN,5", "click", "click \"\"", "zoom 1,2", "drag 1,2", "scroll far"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
        assert_eq!(told(&parse("click 1,1\nclick 2,2\nwait 9\nclick \"OK\"\ntype hi\npress enter\npress enter").unwrap()),
                   "2 clicks, clicked “OK”, typed “hi”, pressed enter 2 times");
    }

    #[test]
    fn it_doesnt_type_to_itself() {
        let at = |b: &str| to_itself(&parse(b).unwrap());
        assert!(!at("type crane"), "another window has the keyboard");
        OWN_WINDOW.store(true, std::sync::atomic::Ordering::Relaxed);
        assert!(at("type crane\npress enter") && at("wait 200\npress enter"));
        assert!(!at("click 400,300\ntype crane") && !at("press alt+tab\ntype crane") && !at("scroll 3"));
        OWN_WINDOW.store(false, std::sync::atomic::Ordering::Relaxed);
    }

    fn png(name: &str, w: u32, h: u32, dot: &dyn Fn(u32, u32) -> [u8; 3]) -> PathBuf {
        let p = std::env::temp_dir().join(format!("chuck-shot-{name}-{}.png", std::process::id()));
        let rgb = (0..h).flat_map(|y| (0..w).flat_map(move |x| dot(x, y))).collect();
        Dots { w, h, rgb }.save(&p).unwrap();
        p
    }

    #[test]
    fn a_big_picture_is_brought_down_and_points_go_back_up() {
        let d = png("big", 3136, 1764, &|_, _| [200, 10, 30]);
        let s = shrink(&d, false).unwrap();
        assert_eq!((s.width, s.height, s.scale), (1568, 882, 2.0));
        let again = shrink(&d, false).unwrap();
        assert_eq!((again.width, again.scale), (1568, 1.0));
        assert_eq!(Dots::open(&d).unwrap().rgb[..3], [200, 10, 30]);
        let c = phone(&[Act::Click(100.0, 50.0), Act::Type("a b'c".into()), Act::Press("back".into())], s.scale, (1568, 882)).unwrap();
        assert!(c.contains("input tap 200 100") && c.contains(r"input text 'a%sb'\''c'") && c.contains("keyevent 4"), "{c}");
        assert!(phone(&[Act::Press("x; reboot".into())], 1.0, (1, 1)).is_err());
        let _ = std::fs::remove_file(&d);
    }

    #[test]
    fn a_part_comes_in_all_its_detail() {
        // (one green dot in 3136 by 1764: gone from afar, there from near)
        let dot = |x: u32, y: u32| if (x, y) == (2001, 1001) { [0, 255, 0] } else { [9, 9, 9] };
        let (whole, part) = (png("whole", 3136, 1764, &dot), png("part", 3136, 1764, &dot));
        let seen = shrink(&whole, false).unwrap();
        let n = near(&part, &seen, (900.0, 400.0, 1100.0, 600.0), false).unwrap();
        assert_eq!((n.width, n.height, n.scale), (800, 800, 2.0)); // (400 of its own dots, drawn twice as large)
        assert!(Dots::open(&part).unwrap().rgb.chunks(3).any(|p| p[1] > 120));
        for out in [(2000.0, 0.0, 2100.0, 90.0), (5.0, 5.0, 6.0, 6.0)] {
            let again = png("out", 3136, 1764, &dot);
            assert!(near(&again, &seen, out, false).is_err());
            let _ = std::fs::remove_file(again);
        }
        let _ = (std::fs::remove_file(whole), std::fs::remove_file(part));
    }

    #[test]
    fn words_are_clicked_where_they_stand() {
        let said = |y: f64, parts: &[(&str, f64, f64)]| Said { text: String::new(), x: 0.0, y, tap: false, parts: parts.iter().map(|(t, a, b)| (t.to_string(), *a, *b)).collect() };
        let s = Shot { path: "".into(), width: 900, height: 900, scale: 1.0, read: true, words: vec![
            said(10.0, &[("File", 0.0, 40.0), ("Edit", 60.0, 100.0), ("View", 120.0, 160.0)]), said(50.0, &[("Save", 0.0, 40.0)]),
            said(70.0, &[("Save", 0.0, 40.0), ("as...", 50.0, 90.0)]), said(90.0, &[("Fullaccess", 0.0, 100.0)]), said(110.0, &[("8x8", 200.0, 230.0)]),
            said(130.0, &[("Open", 0.0, 40.0)]), said(150.0, &[("Open", 10.0, 50.0)])] };
        let at = |w: &str| find(w, &s).map(|(x, y)| (x.round() as i64, y as i64));
        assert_eq!([at("Edit"), at("save"), at("Save as…"), at("Full access"), at("8 × 8")],
                   [Ok((80, 10)), Ok((20, 50)), Ok((43, 70)), Ok((50, 90)), Ok((215, 110))]);
        assert!(at("Open").unwrap_err().contains("2 times (20,130; 30,150)") && at("Quit").is_err() && at("…").is_err());
        assert!(find("Save", &Shot { read: false, ..s }).unwrap_err().contains("tesseract"));
    }

    #[test]
    fn a_phones_words_come_with_where_they_are() {
        let ui = r#"<hierarchy><node text="Wi&amp;Fi" clickable="true" bounds="[0,100][200,300]" /><node text="" content-desc="" bounds="[0,0][1,1]"/>
            <node text="secret" password="true" bounds="[0,0][10,10]"/></hierarchy>"#;
        let w = read_ui(ui);
        assert_eq!((w.len(), w[0].text.as_str(), w[0].x, w[0].y, w[0].tap), (1, "Wi&Fi", 100.0, 200.0, true));
        assert_eq!((code("a"), code("f5"), code("enter"), xkey("ctrl+enter").as_str()), (Some(30), Some(63), Some(28), "ctrl+Return"));
    }
}
