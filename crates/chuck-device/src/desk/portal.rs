//! Mouse and keyboard on a Wayland desktop that isn't KDE's: through its portal. The desktop asks the user once; what it
//! hands out then is kept, so that it needn't ask again.

use super::bus::{Bus, V};
use super::keys::Key;
use std::path::PathBuf;
use std::time::Duration;

const TO: &str = "org.freedesktop.portal.Desktop";
const AT: &str = "/org/freedesktop/portal/desktop";
const HANDS: &str = "org.freedesktop.portal.RemoteDesktop";
const CAST: &str = "org.freedesktop.portal.ScreenCast";

pub struct Portal {
    bus: Bus,
    session: String,
    /// The screen that points are on.
    stream: Option<u32>,
    n: u32,
}

/// Where the permission is kept.
fn kept() -> PathBuf {
    chuck_store::ledger::data_dir().join("desktop-permission")
}

impl Portal {
    pub fn open() -> Result<Portal, String> {
        let mut bus = Bus::session()?;
        bus.call("org.freedesktop.DBus", "/org/freedesktop/DBus", "org.freedesktop.DBus.AddMatch", "s", &["type='signal',interface='org.freedesktop.portal.Request',member='Response'".into()], None)?;
        let v = bus.call(TO, AT, "org.freedesktop.DBus.Properties.Get", "ss", &[HANDS.into(), "version".into()], None).map_err(|e| format!("this desktop has no portal for mouse and keyboard ({e}): xdg-desktop-portal with the backend of the desktop is needed"))?;
        let lasts = v.first().and_then(V::num).unwrap_or(1.0) >= 2.0;
        let mut p = Portal { bus, session: String::new(), stream: None, n: 0 };
        let r = p.asks(&format!("{HANDS}.CreateSession"), "a{sv}", vec![], vec![("session_handle_token", format!("chuck{}", std::process::id()).as_str().into())], 20)?;
        p.session = r.get("session_handle").map(|s| s.str().to_string()).filter(|s| !s.is_empty()).ok_or("the portal opened no session")?;
        // keyboard and mouse; and to be remembered until the user takes it back
        let mut with = vec![("types", V::U32(3))];
        if lasts {
            with.push(("persist_mode", V::U32(2)));
            if let Some(t) = std::fs::read_to_string(kept()).ok().map(|t| t.trim().to_string()).filter(|t| !t.is_empty()) {
                with.push(("restore_token", V::Str(t)));
            }
        }
        let session = V::Path(p.session.clone());
        p.asks(&format!("{HANDS}.SelectDevices"), "oa{sv}", vec![session.clone()], with, 20)?;
        // (a point is a point on a screen: the session has to know one)
        p.asks(&format!("{CAST}.SelectSources"), "oa{sv}", vec![session.clone()], vec![("types", V::U32(1)), ("multiple", V::Bool(false))], 20)?;
        let r = p.asks(&format!("{HANDS}.Start"), "osa{sv}", vec![session, "".into()], vec![], 120)?;
        if let Some(t) = r.get("restore_token").map(V::str).filter(|t| !t.is_empty()) {
            let at = kept();
            let _ = at.parent().map(std::fs::create_dir_all);
            let _ = std::fs::write(&at, t);
            let _ = std::fs::set_permissions(&at, std::os::unix::fs::PermissionsExt::from_mode(0o600));
        }
        p.stream = r.get("streams").and_then(|s| s.list().first()).and_then(|s| s.list().first()).and_then(V::num).map(|n| n as u32);
        Ok(p)
    }

    /// Ask, and wait for the desktop's (or the user's) answer.
    fn asks(&mut self, method: &str, sig: &str, mut args: Vec<V>, with: Vec<(&str, V)>, secs: u64) -> Result<V, String> {
        self.n += 1;
        let token = format!("chuck{}_{}", std::process::id(), self.n);
        let mut d = vec![("handle_token".to_string(), V::Str(token))];
        d.extend(with.into_iter().map(|(k, v)| (k.to_string(), v)));
        args.push(V::Dict(d));
        let at = self.bus.call(TO, AT, method, sig, &args, None)?.first().map(|p| p.str().to_string()).unwrap_or_default();
        let r = self.bus.signal(&at, "Response", Duration::from_secs(secs), &|| false)?.ok_or("nobody answered the desktop's question whether Chuck may use the mouse and keyboard")?;
        match r.first().and_then(V::num) {
            Some(0.0) => Ok(r.into_iter().nth(1).unwrap_or(V::Dict(vec![]))),
            Some(1.0) => Err("the user said no to the desktop's question whether Chuck may use the mouse and keyboard".into()),
            _ => Err(format!("the desktop didn't allow it ({method})")),
        }
    }

    fn does(&mut self, what: &str, sig: &str, args: Vec<V>) -> Result<(), String> {
        let mut all = vec![V::Path(self.session.clone()), V::Dict(vec![])];
        all.extend(args);
        self.bus.call(TO, AT, &format!("{HANDS}.{what}"), &format!("oa{{sv}}{sig}"), &all, None).map(|_| ())
    }

    pub fn point(&mut self, x: f64, y: f64) -> Result<(), String> {
        let s = self.stream.ok_or("the desktop shared no screen, so points on it mean nothing")?;
        self.does("NotifyPointerMotionAbsolute", "udd", vec![V::U32(s), V::F64(x), V::F64(y)])
    }
    pub fn nudge(&mut self, dx: f64, dy: f64) -> Result<(), String> { self.does("NotifyPointerMotion", "dd", vec![V::F64(dx), V::F64(dy)]) }
    /// `code`: the kernel's number (272: left).
    pub fn button(&mut self, code: u32, down: bool) -> Result<(), String> { self.does("NotifyPointerButton", "iu", vec![V::I32(code as i32), V::U32(u32::from(down))]) }
    pub fn wheel(&mut self, side: bool, by: i32) -> Result<(), String> { self.does("NotifyPointerAxisDiscrete", "ui", vec![V::U32(u32::from(side)), V::I32(by)]) }

    pub fn key(&mut self, k: &Key, down: bool) -> Result<(), String> {
        // (a letter by what it is, wherever this keyboard has it; the rest by its place)
        if k.ch.is_some() || k.code == 0 { self.sym(k.sym, down) } else { self.does("NotifyKeyboardKeycode", "iu", vec![V::I32(i32::from(k.code)), V::U32(u32::from(down))]) }
    }
    fn sym(&mut self, sym: u32, down: bool) -> Result<(), String> { self.does("NotifyKeyboardKeysym", "iu", vec![V::I32(sym as i32), V::U32(u32::from(down))]) }

    pub fn text(&mut self, text: &str, each: Duration) -> Result<(), String> {
        for c in text.chars().filter(|c| *c != '\r') {
            let s = super::keys::sym_of(c);
            self.sym(s, true)?;
            std::thread::sleep(each / 2);
            self.sym(s, false)?;
            std::thread::sleep(each / 2);
        }
        Ok(())
    }
}

impl Drop for Portal {
    fn drop(&mut self) {
        let _ = self.bus.tell(TO, &self.session.clone(), "org.freedesktop.portal.Session.Close", "", &[]);
    }
}
