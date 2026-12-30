//! Eyes and hands on a Mac's desktop: which windows there are, what the screen shows, the mouse and the keyboard. macOS asks
//! the user twice for that, once for looking and once for the hands, and only they can say yes, in System Settings.

use crate::cf::{self, get, number, words, Own, Ref};
use std::ffi::{c_char, c_void};
use std::path::Path;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point { pub x: f64, pub y: f64 }
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect { pub x: f64, pub y: f64, pub w: f64, pub h: f64 }

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGWindowListCopyWindowInfo(option: u32, of: u32) -> Ref;
    fn CGPreflightScreenCaptureAccess() -> bool;
    fn CGRequestScreenCaptureAccess() -> bool;
    fn CGPreflightPostEventAccess() -> bool;
    fn CGRequestPostEventAccess() -> bool;
    fn CGMainDisplayID() -> u32;
    fn CGDisplayBounds(d: u32) -> Rect;
    fn CGEventCreate(source: Ref) -> Ref;
    fn CGEventGetLocation(e: Ref) -> Point;
    fn CGEventCreateMouseEvent(source: Ref, kind: u32, at: Point, button: u32) -> Ref;
    fn CGEventCreateKeyboardEvent(source: Ref, key: u16, down: bool) -> Ref;
    fn CGEventCreateScrollWheelEvent2(source: Ref, unit: u32, wheels: u32, a: i32, b: i32, c: i32) -> Ref;
    fn CGEventKeyboardSetUnicodeString(e: Ref, n: usize, s: *const u16);
    fn CGEventSetFlags(e: Ref, flags: u64);
    fn CGEventSetIntegerValueField(e: Ref, field: u32, v: i64);
    fn CGEventPost(tap: u32, e: Ref);
}

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrustedWithOptions(o: Ref) -> u8;
    fn AXUIElementCreateApplication(pid: i32) -> Ref;
    fn AXUIElementCopyAttributeValue(e: Ref, name: Ref, value: *mut Ref) -> i32;
    fn AXUIElementPerformAction(e: Ref, action: Ref) -> i32;
}

#[link(name = "AppKit", kind = "framework")]
extern "C" {}

#[link(name = "objc")]
extern "C" {
    fn objc_getClass(n: *const c_char) -> *mut c_void;
    fn sel_registerName(n: *const c_char) -> *mut c_void;
    fn objc_msgSend();
}

/// A window, as macOS tells of it. The first in a list is the one on top.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Window {
    pub id: u32,
    pub pid: i32,
    pub program: String,
    pub title: String,
    pub at: Rect,
    /// It is on the screen (not put away, and not on another desktop).
    pub shown: bool,
}

pub fn windows() -> Vec<Window> {
    // (1: those on the screen, the topmost first; 0: every one there is; 16: without the desktop's own)
    let of = |option: u32| -> Vec<Window> {
        // SAFETY: a list of tables, ours until it is let go; what is taken out of them is copied
        let Some(all) = Own::of(unsafe { CGWindowListCopyWindowInfo(option | 16, 0) }) else { return Vec::new() };
        let n = unsafe { cf::CFArrayGetCount(all.0) };
        (0..n).filter_map(|i| {
            let d = unsafe { cf::CFArrayGetValueAtIndex(all.0, i) };
            let num = |k: &str| number(get(d, k));
            // (0 is where windows are: menus, the dock and the like are on others)
            if num("kCGWindowLayer")? != 0.0 || num("kCGWindowAlpha").is_some_and(|a| a <= 0.01) { return None }
            let b = get(d, "kCGWindowBounds");
            if b.is_null() { return None }
            let at = Rect { x: number(get(b, "X"))?, y: number(get(b, "Y"))?, w: number(get(b, "Width"))?, h: number(get(b, "Height"))? };
            if at.w < 40.0 || at.h < 40.0 { return None }
            Some(Window { id: num("kCGWindowNumber")? as u32, pid: num("kCGWindowOwnerPID")? as i32, program: words(get(d, "kCGWindowOwnerName")).unwrap_or_default(),
                          title: words(get(d, "kCGWindowName")).unwrap_or_default(), at, shown: option == 1 })
        }).collect()
    };
    let mut all = of(1);
    // (of those that aren't on the screen only the ones with a name: programs keep many that nobody ever sees)
    let rest: Vec<Window> = of(0).into_iter().filter(|w| !w.title.is_empty() && !all.iter().any(|a| a.id == w.id)).collect();
    all.extend(rest);
    all
}

/// May the screen be looked at, and may mouse and keyboard be used? Asked for where not: macOS shows its window, once.
pub fn may_look() -> bool {
    unsafe { CGPreflightScreenCaptureAccess() }
}

pub fn may_touch() -> bool {
    unsafe { CGPreflightPostEventAccess() }
}

pub fn ask_to_look() -> bool {
    may_look() || unsafe { CGRequestScreenCaptureAccess() }
}

pub fn ask_to_touch() -> bool {
    if may_touch() { return true }
    let o = cf::yes("AXTrustedCheckOptionPrompt");
    // SAFETY: a table of ours
    unsafe { AXIsProcessTrustedWithOptions(o.0) != 0 || CGRequestPostEventAccess() }
}

pub fn screen() -> Rect {
    unsafe { CGDisplayBounds(CGMainDisplayID()) }
}

/// A picture (PNG): of a window by its number, of a part, or of the main screen. Apple's own program takes it: what the
/// system had for that itself is gone from newer ones.
pub fn picture(window: Option<u32>, part: Option<Rect>, to: &Path) -> Result<(), String> {
    let mut c = std::process::Command::new("/usr/sbin/screencapture");
    c.args(["-x", "-t", "png"]);
    match (window, part) {
        (Some(w), _) => { c.arg("-o").arg(format!("-l{w}")); }
        (_, Some(r)) => { c.arg(format!("-R{},{},{},{}", r.x, r.y, r.w, r.h)); }
        _ => { c.arg("-m"); }
    }
    let _ = std::fs::remove_file(to);
    let o = c.arg(to).output().map_err(|e| format!("screencapture: {e}"))?;
    if to.metadata().is_ok_and(|m| m.len() > 0) { return Ok(()) }
    Err(format!("macOS gave no picture of the screen: {}", String::from_utf8_lossy(&o.stderr).trim()))
}

pub fn pointer() -> Point {
    // SAFETY: an event of our own, only to ask where the mouse is
    Own::of(unsafe { CGEventCreate(std::ptr::null()) }).map_or(Point::default(), |e| unsafe { CGEventGetLocation(e.0) })
}

/// The mouse and the keyboard, and what is held down on them.
#[derive(Default)]
pub struct Hands {
    held: [bool; 4],
    flags: u64,
    last: Option<(std::time::Instant, Point, u8)>,
    clicks: i64,
}

const LEFT: u8 = 1;

/// Shift, control, option, command: what a key that is held does to the others.
fn flag(key: u16) -> u64 {
    match key { 56 | 60 => 1 << 17, 59 | 62 => 1 << 18, 58 | 61 => 1 << 19, 55 | 54 => 1 << 20, 63 => 1 << 23, _ => 0 }
}

impl Hands {
    fn post(&self, e: Ref) -> Result<(), String> {
        let e = Own::of(e).ok_or("macOS made no event")?;
        // SAFETY: an event of our own
        unsafe {
            CGEventSetFlags(e.0, self.flags);
            CGEventPost(0, e.0);
        }
        Ok(())
    }

    pub fn point(&mut self, at: Point) -> Result<(), String> {
        let from = pointer();
        self.moved(at, (at.x - from.x, at.y - from.y))
    }

    /// (with a button held it is dragged)
    fn moved(&mut self, at: Point, by: (f64, f64)) -> Result<(), String> {
        let (kind, button) = if self.held[1] { (6, 0) } else if self.held[3] { (7, 1) } else if self.held[2] { (27, 2) } else { (5, 0) };
        // SAFETY: an event of our own
        let e = unsafe { CGEventCreateMouseEvent(std::ptr::null(), kind, at, button) };
        if !e.is_null() {
            // (a game that looks around goes by how far, not by where)
            unsafe {
                CGEventSetIntegerValueField(e, 4, by.0.round() as i64);
                CGEventSetIntegerValueField(e, 5, by.1.round() as i64);
            }
        }
        self.post(e)
    }

    pub fn nudge(&mut self, dx: f64, dy: f64) -> Result<(), String> {
        let (p, s) = (pointer(), screen());
        self.moved(Point { x: (p.x + dx).clamp(0.0, (s.w - 1.0).max(0.0)), y: (p.y + dy).clamp(0.0, (s.h - 1.0).max(0.0)) }, (dx, dy))
    }

    /// 1 left, 2 middle, 3 right.
    pub fn button(&mut self, n: u8, down: bool) -> Result<(), String> {
        let n = if (1..=3).contains(&n) { n } else { LEFT };
        let at = pointer();
        if down {
            let again = self.last.is_some_and(|(t, p, b)| b == n && t.elapsed().as_millis() < 450 && (p.x - at.x).abs() < 4.0 && (p.y - at.y).abs() < 4.0);
            self.clicks = if again { self.clicks + 1 } else { 1 };
            self.last = Some((std::time::Instant::now(), at, n));
        }
        self.held[n as usize] = down;
        let (kind, button) = match (n, down) { (1, true) => (1, 0), (1, false) => (2, 0), (3, true) => (3, 1), (3, false) => (4, 1), (_, true) => (25, 2), (_, false) => (26, 2) };
        // SAFETY: an event of our own
        let e = unsafe { CGEventCreateMouseEvent(std::ptr::null(), kind, at, button) };
        if !e.is_null() { unsafe { CGEventSetIntegerValueField(e, 1, self.clicks) } }
        self.post(e)
    }

    /// One notch: down, or to the right.
    pub fn wheel(&mut self, side: bool, back: bool) -> Result<(), String> {
        let n = if back { 3 } else { -3 };
        // SAFETY: an event of our own; 1 counts in lines
        self.post(unsafe { CGEventCreateScrollWheelEvent2(std::ptr::null(), 1, 2, if side { 0 } else { n }, if side { n } else { 0 }, 0) })
    }

    pub fn key(&mut self, key: u16, down: bool) -> Result<(), String> {
        let f = flag(key);
        if down { self.flags |= f } else { self.flags &= !f }
        // SAFETY: an event of our own
        self.post(unsafe { CGEventCreateKeyboardEvent(std::ptr::null(), key, down) })
    }

    /// A letter, whatever the keyboard's language has it on.
    pub fn letter(&mut self, c: char, down: bool) -> Result<(), String> {
        let mut b = [0u16; 2];
        let s = c.encode_utf16(&mut b);
        // SAFETY: an event of our own; `s` is copied
        let e = unsafe { CGEventCreateKeyboardEvent(std::ptr::null(), 0, down) };
        if !e.is_null() { unsafe { CGEventKeyboardSetUnicodeString(e, s.len(), s.as_ptr()) } }
        self.post(e)
    }

    pub fn let_go(&mut self) {
        for n in 1..=3 { if self.held[n as usize] { let _ = self.button(n, false); } }
        for k in [56, 59, 58, 55] { if self.flags & flag(k) != 0 { let _ = self.key(k, false); } }
    }
}

impl Drop for Hands {
    fn drop(&mut self) {
        self.let_go();
    }
}

/// This window in front, with the keyboard.
pub fn front(w: &Window) {
    // SAFETY: messages to classes that every Mac has, each called with what it takes; what comes back is only used if there
    unsafe {
        let class = objc_getClass(c"NSRunningApplication".as_ptr());
        let get: extern "C" fn(*mut c_void, *mut c_void, i32) -> *mut c_void = std::mem::transmute(objc_msgSend as *const ());
        let app = get(class, sel_registerName(c"runningApplicationWithProcessIdentifier:".as_ptr()), w.pid);
        if !app.is_null() {
            let go: extern "C" fn(*mut c_void, *mut c_void, usize) -> bool = std::mem::transmute(objc_msgSend as *const ());
            go(app, sel_registerName(c"activateWithOptions:".as_ptr()), 2);
        }
        // (and of several windows of one program the right one)
        let Some(a) = Own::of(AXUIElementCreateApplication(w.pid)) else { return };
        let mut all: Ref = std::ptr::null();
        if AXUIElementCopyAttributeValue(a.0, cf::string("AXWindows").0, &mut all) != 0 { return }
        let Some(all) = Own::of(all) else { return };
        for i in 0..cf::CFArrayGetCount(all.0) {
            let one = cf::CFArrayGetValueAtIndex(all.0, i);
            let mut t: Ref = std::ptr::null();
            if AXUIElementCopyAttributeValue(one, cf::string("AXTitle").0, &mut t) == 0 {
                if let Some(t) = Own::of(t) {
                    if words(t.0).is_some_and(|t| t == w.title) {
                        AXUIElementPerformAction(one, cf::string("AXRaise").0);
                        break;
                    }
                }
            }
        }
    }
}

#[link(name = "CoreText", kind = "framework")]
extern "C" {
    fn CTFontManagerRegisterFontsForURL(url: Ref, scope: u32, error: *mut Ref) -> bool;
}
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFURLCreateFromFileSystemRepresentation(a: Ref, b: *const u8, n: isize, folder: u8) -> Ref;
}

/// A font for this program alone.
pub fn font(p: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let b = p.as_os_str().as_bytes();
    // SAFETY: the path is copied; 1 is for this program only
    unsafe {
        let Some(u) = Own::of(CFURLCreateFromFileSystemRepresentation(std::ptr::null(), b.as_ptr(), b.len() as isize, 0)) else { return false };
        CTFontManagerRegisterFontsForURL(u.0, 1, std::ptr::null_mut())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_sees_the_screen_and_its_windows() {
        let s = screen();
        assert!(s.w > 300.0 && s.h > 200.0, "{s:?}");
        let p = pointer();
        assert!(p.x >= 0.0 && p.y >= 0.0, "{p:?}");
        println!("screen {s:?}, mouse {p:?}, may look {}, may touch {}\nwindows {:#?}", may_look(), may_touch(), windows());
    }
}
