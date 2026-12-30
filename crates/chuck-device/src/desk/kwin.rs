//! A KDE desktop on Wayland. KWin shows its screen to, and takes mouse and keyboard from, a program whose entry in the
//! menu says that it needs that: then nobody has to be asked each time, and it is there at once.

use super::bus::{Bus, V};
use super::way::{Monitor, Way};
use super::Win;
use crate::screen::Dots;
use std::io::Read;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const KWIN: &str = "org.kde.KWin";
const SHOTS: &str = "/org/kde/KWin/ScreenShot2";

pub struct Kwin {
    bus: Bus,
    pub way: Way,
    script: u32,
}

pub fn here() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.to_lowercase().contains("kde")) && std::env::var_os("WAYLAND_DISPLAY").is_some_and(|v| !v.is_empty())
}

/// The entry that tells KWin so. (Hidden: it is no program of its own in the menu.)
fn entry() -> Option<PathBuf> {
    let data = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| chuck_sandbox::jail::home().join(".local/share"));
    Some(data.join("applications/org.thepriest.chucknorris.hands.desktop"))
}

fn entry_for(exe: &Path) -> String {
    format!("[Desktop Entry]\nType=Application\nName=Chuck (seeing and using the screen)\nComment=Lets Chuck see the screen and use the mouse and keyboard when you ask for it. Delete this file to take that back\nExec={}\nIcon=org.thepriest.chucknorris\n\
        NoDisplay=true\nTerminal=false\nX-KDE-DBUS-Restricted-Interfaces=org.kde.KWin.ScreenShot2\nX-KDE-Wayland-Interfaces=org_kde_kwin_fake_input\n", exe.display())
}

/// Say that this very program may. -> it was said just now.
pub fn declare() -> bool {
    let (Some(at), Ok(exe)) = (entry(), std::env::current_exe()) else { return false };
    let text = entry_for(&exe);
    if std::fs::read_to_string(&at).is_ok_and(|t| t == text) {
        return false;
    }
    if at.parent().is_some_and(|d| std::fs::create_dir_all(d).is_err()) || std::fs::write(&at, text).is_err() {
        return false;
    }
    for b in ["kbuildsycoca6", "kbuildsycoca5"] {
        if crate::screen::here(b) {
            let _ = std::process::Command::new(b).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status();
            break;
        }
    }
    true
}

impl Kwin {
    pub fn open() -> Result<Kwin, String> {
        let mut bus = Bus::session()?;
        // (an answer at all: KWin is there)
        bus.call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus.GetNameOwner", "s", &[KWIN.into()], None).map_err(|_| "KWin isn't running here".to_string())?;
        let new = declare();
        let until = Instant::now() + Duration::from_secs(if new { 4 } else { 1 });
        // (KWin reads the entry anew within a moment)
        let mut way = Way::open()?;
        while !way.trusted() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(250));
            way = Way::open()?;
        }
        let mut k = Kwin { bus, way, script: 0 };
        if let Some(n) = k.bus.call("org.kde.keyboard", "/Layouts", "org.kde.KeyboardLayouts.getLayout", "", &[], None).ok().and_then(|v| v.first()?.num()).filter(|n| *n > 0.0) {
            k.way.use_layout(n as usize);
        }
        Ok(k)
    }

    /// A picture: of a window's inside, else of `screen`, else of the screen in use. -> it, and which screen that was.
    pub fn picture(&mut self, window: Option<&str>, screen: Option<&str>) -> Result<(Dots, String), String> {
        self.capture(window, screen, None)
    }

    /// A small part of the desktop: much quicker than all of it.
    pub fn part(&mut self, x: i32, y: i32, w: u32, h: u32) -> Result<Dots, String> {
        Ok(self.capture(None, None, Some((x, y, w, h)))?.0)
    }

    fn capture(&mut self, window: Option<&str>, screen: Option<&str>, part: Option<(i32, i32, u32, u32)>) -> Result<(Dots, String), String> {
        let mut ends = [0i32; 2];
        // SAFETY: two fresh files, owned right after.
        let (from, to) = unsafe {
            #[cfg(target_os = "linux")]
            let r = libc::pipe2(ends.as_mut_ptr(), libc::O_CLOEXEC);
            #[cfg(not(target_os = "linux"))]
            let r = libc::pipe(ends.as_mut_ptr());
            if r != 0 {
                return Err(std::io::Error::last_os_error().to_string());
            }
            (OwnedFd::from_raw_fd(ends[0]), OwnedFd::from_raw_fd(ends[1]))
        };
        let how = V::Dict(vec![("include-cursor".into(), V::Bool(window.is_none() && part.is_none())), ("native-resolution".into(), V::Bool(true))]);
        let (method, sig, args) = match (window, screen) {
            _ if part.is_some() => { let (x, y, w, h) = part.unwrap_or_default(); ("CaptureArea", "iiuua{sv}h", vec![V::I32(x), V::I32(y), V::U32(w), V::U32(h), how, V::Fd(0)]) }
            (Some(w), _) => ("CaptureWindow", "sa{sv}h", vec![w.into(), how, V::Fd(0)]),
            (_, Some(s)) => ("CaptureScreen", "sa{sv}h", vec![s.into(), how, V::Fd(0)]),
            _ => ("CaptureActiveScreen", "a{sv}h", vec![how, V::Fd(0)]),
        };
        // (it may be written before the answer comes: read beside that)
        let reader = std::thread::spawn(move || { let mut b = Vec::new(); let _ = std::fs::File::from(from).take(1 << 30).read_to_end(&mut b); b });
        let r = self.bus.call(KWIN, SHOTS, &format!("org.kde.KWin.ScreenShot2.{method}"), sig, &args, Some(to.as_raw_fd()));
        drop(to);
        let raw = reader.join().unwrap_or_default();
        let r = r?;
        let about = r.first().ok_or("KWin said nothing about its picture")?;
        let n = |k: &str| about.get(k).and_then(V::num).unwrap_or(0.0) as usize;
        let (w, h, stride, format) = (n("width"), n("height"), n("stride"), n("format"));
        if w == 0 || h == 0 || stride < w * 4 || raw.len() < stride * h {
            return Err(format!("KWin's picture is not whole ({w}x{h}, {} bytes)", raw.len()));
        }
        // (Qt's names: 4 to 6 are written blue first, 16 to 18 red first)
        let red_first = (16..=18).contains(&format);
        let mut rgb = Vec::with_capacity(w * h * 3);
        for row in raw.chunks(stride).take(h) {
            for p in row[..w * 4].chunks_exact(4) {
                rgb.extend(if red_first { [p[0], p[1], p[2]] } else { [p[2], p[1], p[0]] });
            }
        }
        Ok((Dots { w: w as u32, h: h as u32, rgb }, about.get("screen").map(|s| s.str().to_string()).unwrap_or_default()))
    }

    pub fn monitor(&self, name: &str) -> Option<Monitor> {
        let all = self.way.monitors();
        all.iter().find(|m| m.name == name).or(all.first()).cloned()
    }

    /// Run a few lines inside KWin; what they hand to `told` comes back.
    fn inside(&mut self, js: &str) -> Result<String, String> {
        self.script += 1;
        let name = format!("chuck-{}-{}", std::process::id(), self.script);
        let at = std::env::temp_dir().join(format!("{name}.js"));
        let _ = std::fs::remove_file(&at);
        std::fs::write(&at, format!("var told = function(t) {{ callDBus('{}', '/chuck', 'org.thepriest.Chuck', 'told', t); }};\ntry {{ {js} }} catch (e) {{ told('failed: ' + e); }}\n", self.bus.name)).map_err(|e| e.to_string())?;
        let r = (|| {
            let id = self.bus.call(KWIN, "/Scripting", "org.kde.kwin.Scripting.loadScript", "ss", &[V::Str(at.display().to_string()), name.as_str().into()], None)?.first().and_then(V::num).unwrap_or(-1.0) as i64;
            if id < 0 {
                return Err("KWin took no script".to_string());
            }
            // (where a script is called differs from one KWin to the next)
            let ran = [format!("/Scripting/Script{id}"), format!("/{id}")].iter().any(|p| self.bus.call(KWIN, p, "org.kde.kwin.Script.run", "", &[], None).is_ok());
            if !ran {
                self.bus.call(KWIN, "/Scripting", "org.kde.kwin.Scripting.start", "", &[], None)?;
            }
            self.bus.signal("/chuck", "told", Duration::from_secs(2), &|| false)?.and_then(|v| v.first().map(|t| t.str().to_string())).ok_or("KWin's script said nothing".to_string())
        })();
        let _ = self.bus.call(KWIN, "/Scripting", "org.kde.kwin.Scripting.unloadScript", "s", &[name.as_str().into()], None);
        let _ = std::fs::remove_file(at);
        r.and_then(|t| if t.starts_with("failed: ") { Err(t) } else { Ok(t) })
    }

    /// The windows, the one on top last.
    pub fn windows(&mut self) -> Result<Vec<Win>, String> {
        let t = self.inside("var a = workspace.activeWindow || workspace.activeClient; var all = workspace.stackingOrder || (workspace.windowList ? workspace.windowList() : workspace.clientList()); var out = [];\
            for (var i = 0; i < all.length; i++) { var w = all[i]; if (!w.normalWindow && !w.dialog) continue; var g = w.clientGeometry || w.frameGeometry || w.geometry;\
            out.push({ id: '' + w.internalId, title: '' + w.caption, class: '' + w.resourceClass, pid: w.pid, x: g.x, y: g.y, w: g.width, h: g.height, active: a == w, minimized: !!w.minimized }); } told(JSON.stringify(out));")?;
        let v: serde_json::Value = serde_json::from_str(&t).map_err(|e| format!("KWin's list of windows can't be read: {e}"))?;
        Ok(v.as_array().into_iter().flatten().map(|w| {
            let n = |k: &str| w[k].as_f64().unwrap_or(0.0).round() as i32;
            let s = |k: &str| w[k].as_str().unwrap_or("").to_string();
            Win { id: s("id"), title: s("title"), class: s("class"), pid: n("pid") as u32, x: n("x"), y: n("y"), w: n("w"), h: n("h"), active: w["active"].as_bool() == Some(true), minimized: w["minimized"].as_bool() == Some(true) }
        }).collect())
    }

    pub fn focus(&mut self, id: &str) -> Result<(), String> {
        let id: String = id.chars().filter(|c| c.is_ascii_alphanumeric() || "{}-".contains(*c)).collect();
        let t = self.inside(&format!("var all = workspace.windowList ? workspace.windowList() : workspace.clientList(); var ok = false; for (var i = 0; i < all.length; i++) {{ if ('' + all[i].internalId == '{id}') {{\
            all[i].minimized = false; if ('activeWindow' in workspace) workspace.activeWindow = all[i]; else workspace.activeClient = all[i]; if (workspace.raiseWindow) workspace.raiseWindow(all[i]); ok = true; }} }} told(ok ? 'yes' : 'no');"))?;
        if t == "yes" { Ok(()) } else { Err("that window is gone".into()) }
    }

    /// Where the pointer is.
    pub fn pointer(&mut self) -> Option<(i32, i32)> {
        let t = self.inside("told(workspace.cursorPos.x + ' ' + workspace.cursorPos.y);").ok()?;
        let (x, y) = t.split_once(' ')?;
        Some((x.parse::<f64>().ok()? as i32, y.parse::<f64>().ok()? as i32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_entry_names_this_very_program() {
        let e = entry_for(Path::new("/home/a/.local/bin/chuck"));
        assert!(e.contains("\nExec=/home/a/.local/bin/chuck\n") && e.contains("NoDisplay=true") && e.contains("org_kde_kwin_fake_input") && e.contains("ScreenShot2"));
    }
}
