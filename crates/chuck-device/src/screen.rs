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
    Drag(f64, f64, f64, f64),
    Type(String),
    Press(String),
    Scroll(i32),
    Wait(u64),
}

/// The action lines under a ```screen```.
pub fn parse(body: &str) -> Result<Vec<Act>, String> {
    let mut out = Vec::new();
    for l in body.lines().map(str::trim_start).filter(|l| !l.trim().is_empty()) {
        let (verb, rest) = l.split_once(char::is_whitespace).unwrap_or((l, ""));
        let nums: Vec<f64> = rest.split([',', ' ']).filter(|s| !s.is_empty()).filter_map(|s| s.parse().ok()).filter(|n: &f64| n.is_finite()).collect();
        let at = || match nums[..] {
            [x, y] if x >= 0.0 && y >= 0.0 => Ok((x, y)),
            _ => Err(format!("`{l}`: say where on the picture, e.g. `{verb} 640,360`")),
        };
        out.push(match verb.trim_end_matches(':').to_lowercase().as_str() {
            "click" | "tap" => at().map(|(x, y)| Act::Click(x, y))?,
            "double" | "doubleclick" => at().map(|(x, y)| Act::Double(x, y))?,
            "right" | "rightclick" | "hold" => at().map(|(x, y)| Act::Right(x, y))?,
            "move" | "hover" => at().map(|(x, y)| Act::Move(x, y))?,
            "drag" | "swipe" => match nums[..] {
                [a, b, c, d] => Act::Drag(a, b, c, d),
                _ => return Err(format!("`{l}`: say from and to, e.g. `drag 100,200 300,400`")),
            },
            "type" if !rest.is_empty() => Act::Type(rest.to_string()),
            "press" | "key" if !rest.trim().is_empty() => Act::Press(rest.trim().to_string()),
            "scroll" => Act::Scroll(rest.trim().parse::<i32>().ok().filter(|n| n.abs() <= 50).ok_or(format!("`{l}`: how many notches down (negative: up)?"))?),
            "wait" => Act::Wait(rest.trim().trim_end_matches("ms").trim().parse::<u64>().unwrap_or(500).min(20_000)),
            _ => return Err(format!("`{l}`: I know click, double, right, move, drag, type, press, scroll and wait")),
        });
    }
    if out.len() > 25 {
        return Err("at most 25 actions, then look again".into());
    }
    Ok(out)
}

/// A picture of a screen, sized for the model.
#[derive(Clone, Debug)]
pub struct Shot {
    pub path: PathBuf,
    pub width: u32,
    pub height: u32,
    /// Picture points times this are the screen's.
    pub scale: f64,
}

/// Bring a PNG down to size (by averaging). -> (width, height, scale)
pub fn shrink(path: &Path) -> Result<Shot, String> {
    let err = |e: String| format!("the picture couldn't be read: {e}");
    let mut dec = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(path).map_err(|e| err(e.to_string()))?));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = dec.read_info().map_err(|e| err(e.to_string()))?;
    let (w, h) = (r.info().width, r.info().height);
    let max = w.max(h);
    if w == 0 || h == 0 || u64::from(w) * u64::from(h) > 120_000_000 {
        return Err(err(format!("{w}x{h}")));
    }
    if max <= MAX_SIDE {
        return Ok(Shot { path: path.into(), width: w, height: h, scale: 1.0 });
    }
    let mut buf = vec![0; r.output_buffer_size().ok_or_else(|| err("too big".into()))?];
    let info = r.next_frame(&mut buf).map_err(|e| err(e.to_string()))?;
    let ch = info.color_type.samples();
    let scale = f64::from(max) / f64::from(MAX_SIDE);
    let (nw, nh) = (((f64::from(w) / scale).round() as u32).max(1), ((f64::from(h) / scale).round() as u32).max(1));
    let mut out = Vec::with_capacity((nw * nh * 3) as usize);
    for y in 0..nh {
        let (y0, y1) = ((f64::from(y) * scale) as u32, ((f64::from(y + 1) * scale).ceil() as u32).min(h));
        for x in 0..nw {
            let (x0, x1) = ((f64::from(x) * scale) as u32, ((f64::from(x + 1) * scale).ceil() as u32).min(w));
            let (mut sum, mut n) = ([0u32; 3], 0u32);
            for sy in y0..y1.max(y0 + 1).min(h) {
                let row = sy as usize * info.line_size;
                for sx in x0..x1.max(x0 + 1).min(w) {
                    let p = &buf[row + sx as usize * ch..];
                    for (i, s) in sum.iter_mut().enumerate() {
                        *s += u32::from(p[if ch >= 3 { i } else { 0 }]);
                    }
                    n += 1;
                }
            }
            out.extend(sum.map(|s| (s / n.max(1)) as u8));
        }
    }
    let tmp = path.with_extension("small.png");
    {
        let f = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
        let mut e = png::Encoder::new(std::io::BufWriter::new(f), nw, nh);
        e.set_color(png::ColorType::Rgb);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().and_then(|mut w| w.write_image_data(&out)).map_err(|e| e.to_string())?;
    }
    std::fs::rename(&tmp, path).map_err(|e| e.to_string())?;
    Ok(Shot { path: path.into(), width: nw, height: nh, scale })
}

fn here(bin: &str) -> bool {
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
        ("maim", !wayland(), "maim \"$F\""),
        ("scrot", !wayland(), "scrot -o \"$F\""),
        ("import", !wayland(), "import -window root \"$F\""),
        ("spectacle", true, "spectacle -b -n -f -o \"$F\""),
    ];
    ways.iter().find(|(b, fits, _)| *fits && here(b)).map(|w| w.2).ok_or_else(|| format!(
        "no screenshot program for this desktop: install {}", if desk.contains("gnome") { "gnome-screenshot" } else if desk.contains("kde") { "spectacle" }
            else if wayland() { "grim" } else { "maim (or scrot)" }))
}

/// Take a picture of the device's screen into `dir`.
pub fn shot(hands: &Hands, dir: &Path) -> Result<Shot, String> {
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
    shrink(&path)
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

/// The commands that do `acts` on this desktop. `scale`: of the picture the
/// points are on.
fn desktop(acts: &[Act], scale: f64) -> Result<String, String> {
    let p = |x: f64, y: f64| ((x * scale).round() as i64, (y * scale).round() as i64);
    let x11 = !wayland();
    if x11 && !here("xdotool") {
        return Err("to use the mouse and keyboard here, install xdotool".into());
    }
    if !x11 && !here("ydotool") {
        return Err("to use the mouse and keyboard on Wayland, install ydotool and start its service (Arch: `sudo pacman -Syu ydotool`, then \
            `systemctl --user enable --now ydotool`; the user must be in the `input` group and log in again)".into());
    }
    let mut s = String::from("set -e\n");
    if !x11 {
        s.push_str("export YDOTOOL_SOCKET=\"${YDOTOOL_SOCKET:-$XDG_RUNTIME_DIR/.ydotool_socket}\"\n");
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
        });
        s.push_str("\nsleep 0.3\n");
    }
    Ok(s)
}

/// Do them. `seen`: the picture the points are on.
pub fn act(hands: &Hands, acts: &[Act], seen: Option<&Shot>) -> Result<(), String> {
    let pointed = acts.iter().any(|a| matches!(a, Act::Click(..) | Act::Double(..) | Act::Right(..) | Act::Move(..) | Act::Drag(..)));
    if pointed && seen.is_none() {
        return Err("look first (an empty ```screen```), then give points on that picture".into());
    }
    let (scale, size) = seen.map_or((1.0, (1080, 1920)), |s| (s.scale, (s.width, s.height)));
    if let Some(s) = seen {
        for a in acts {
            let far = |x: &f64, y: &f64| *x > f64::from(s.width) || *y > f64::from(s.height);
            if matches!(a, Act::Click(x, y) | Act::Double(x, y) | Act::Right(x, y) | Act::Move(x, y) if far(x, y))
                || matches!(a, Act::Drag(x, y, u, v) if far(x, y) || far(u, v)) {
                return Err(format!("{a:?} is off the picture, which is {}x{}", s.width, s.height));
            }
        }
    }
    let cmd = match (&hands.dev.link, hands.dev.os) {
        (Link::Local, _) => desktop(acts, scale)?,
        (Link::Adb { .. }, Os::Android) => phone(acts, scale, size)?,
        _ => return Err(format!("{}'s screen can't be used from here", hands.dev.name)),
    };
    let r = hands.run(&cmd)?;
    if r.ok() { Ok(()) } else { Err(format!("it didn't all go through: {}", r.output.trim())) }
}

/// What a phone's screen says and where, as text: (words, x, y, can be tapped).
pub fn words(hands: &Hands, seen: &Shot) -> Vec<(String, i64, i64, bool)> {
    if hands.dev.os != Os::Android {
        return Vec::new();
    }
    let Ok(r) = hands.run("uiautomator dump /sdcard/.chuck-ui.xml >/dev/null 2>&1 && cat /sdcard/.chuck-ui.xml; rm -f /sdcard/.chuck-ui.xml") else { return Vec::new() };
    read_ui(&r.output, seen.scale)
}

fn read_ui(xml: &str, scale: f64) -> Vec<(String, i64, i64, bool)> {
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
        let c = |a: i64, b: i64| (((a + b) / 2) as f64 / scale).round() as i64;
        let t = text.replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#10;", " ");
        Some((t.chars().take(80).collect(), c(x0, x1), c(y0, y1), a.get("clickable") == Some(&"true")))
    }).take(80).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actions_are_read_and_nonsense_is_refused() {
        assert_eq!(parse("click 10,20\ntype hello there\npress ctrl+s\nscroll -3\ndrag 1,2 3,4\nwait 300ms").unwrap(),
                   vec![Act::Click(10.0, 20.0), Act::Type("hello there".into()), Act::Press("ctrl+s".into()), Act::Scroll(-3),
                        Act::Drag(1.0, 2.0, 3.0, 4.0), Act::Wait(300)]);
        assert!(parse("click the button").is_err() && parse("explode").is_err() && parse("click -1,5").is_err() && parse("click NaN,5").is_err());
    }

    #[test]
    fn a_big_picture_is_brought_down_and_points_go_back_up() {
        let d = std::env::temp_dir().join(format!("chuck-shot-{}.png", std::process::id()));
        {
            let mut e = png::Encoder::new(std::fs::File::create(&d).unwrap(), 3136, 1764);
            e.set_color(png::ColorType::Rgba);
            e.set_depth(png::BitDepth::Eight);
            e.write_header().unwrap().write_image_data(&[200, 10, 30, 255].repeat(3136 * 1764)).unwrap();
        }
        let s = shrink(&d).unwrap();
        assert_eq!((s.width, s.height, s.scale), (1568, 882, 2.0));
        let again = shrink(&d).unwrap();
        assert_eq!((again.width, again.scale), (1568, 1.0));
        let c = phone(&[Act::Click(100.0, 50.0), Act::Type("a b'c".into()), Act::Press("back".into())], s.scale, (1568, 882)).unwrap();
        assert!(c.contains("input tap 200 100") && c.contains(r"input text 'a%sb'\''c'") && c.contains("keyevent 4"), "{c}");
        assert!(phone(&[Act::Press("x; reboot".into())], 1.0, (1, 1)).is_err());
        let _ = std::fs::remove_file(&d);
    }

    #[test]
    fn a_phones_words_come_with_where_they_are() {
        let ui = r#"<hierarchy><node text="Wi&amp;Fi" clickable="true" bounds="[0,100][200,300]" /><node text="" content-desc="" bounds="[0,0][1,1]"/>
            <node text="secret" password="true" bounds="[0,0][10,10]"/></hierarchy>"#;
        assert_eq!(read_ui(ui, 2.0), vec![("Wi&Fi".into(), 50, 100, true)]);
        assert_eq!((code("a"), code("f5"), code("enter"), xkey("ctrl+enter").as_str()), (Some(30), Some(63), Some(28), "ctrl+Return"));
    }
}
