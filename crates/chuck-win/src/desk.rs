//! Eyes and hands on Windows' desktop: which windows there are, what the screen shows, the mouse and the keyboard. All of it
//! in the screen's own dots, however large the user has it drawn.

use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows_sys::Win32::Graphics::{Dwm, Gdi};
use windows_sys::Win32::UI::Input::KeyboardAndMouse as Keys;
use windows_sys::Win32::UI::WindowsAndMessaging as Ui;
use windows_sys::Win32::UI::HiDpi;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

/// A window. Its place is that of what is in it, without the frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Window {
    pub id: isize,
    pub pid: u32,
    /// The program, without its `.exe`.
    pub program: String,
    pub title: String,
    pub at: Rect,
    pub minimized: bool,
    pub active: bool,
}

/// (A program that doesn't say it knows of screens drawn larger is told smaller numbers by Windows, and sees a blurred picture.)
fn aware() {
    // SAFETY: only for the thread that asks
    unsafe { HiDpi::SetThreadDpiAwarenessContext(HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
}

/// The first screen. (Nothing: nobody is signed in here.)
pub fn screen() -> Rect {
    aware();
    // SAFETY: only asks
    unsafe { Rect { x: 0, y: 0, w: Ui::GetSystemMetrics(Ui::SM_CXSCREEN), h: Ui::GetSystemMetrics(Ui::SM_CYSCREEN) } }
}

/// Every window somebody can see, the one on top first.
pub fn windows() -> Vec<Window> {
    aware();
    unsafe extern "system" fn one(w: HWND, all: LPARAM) -> i32 {
        // SAFETY: `all` is the list below, which outlives the call
        unsafe { (*(all as *mut Vec<HWND>)).push(w) };
        1
    }
    let mut all: Vec<HWND> = Vec::new();
    // SAFETY: as above
    unsafe { Ui::EnumWindows(Some(one), &raw mut all as LPARAM) };
    let names: std::collections::HashMap<u32, String> = crate::running::all().into_iter().map(|p| (p.pid, p.name)).collect();
    // SAFETY: only asks
    let top = unsafe { Ui::GetForegroundWindow() };
    all.into_iter().filter_map(|w| {
        // SAFETY: each only asks, and fills values of our own of the size it is told; a window that is gone meanwhile says so
        unsafe {
            if Ui::IsWindowVisible(w) == 0 || Ui::GetWindowLongPtrW(w, Ui::GWL_EXSTYLE) as u32 & Ui::WS_EX_TOOLWINDOW != 0 {
                return None;
            }
            // (one that Windows keeps out of sight: a program from the Store that sleeps, another desktop)
            let mut hidden = 0u32;
            Dwm::DwmGetWindowAttribute(w, Dwm::DWMWA_CLOAKED as u32, (&raw mut hidden).cast(), 4);
            let mut t = [0u16; 512];
            let n = Ui::GetWindowTextW(w, t.as_mut_ptr(), 512).max(0) as usize;
            if hidden != 0 || n == 0 {
                return None;
            }
            let mut pid = 0;
            Ui::GetWindowThreadProcessId(w, &mut pid);
            let program = names.get(&pid).map(|n| n.trim_end_matches(".exe").trim_end_matches(".EXE").to_string()).unwrap_or_default();
            let title = String::from_utf16_lossy(&t[..n]);
            if program.eq_ignore_ascii_case("explorer") && title == "Program Manager" {
                return None;
            }
            let minimized = Ui::IsIconic(w) != 0;
            let mut r: RECT = std::mem::zeroed();
            if minimized {
                let mut p: Ui::WINDOWPLACEMENT = std::mem::zeroed();
                p.length = size_of::<Ui::WINDOWPLACEMENT>() as u32;
                Ui::GetWindowPlacement(w, &mut p);
                r = p.rcNormalPosition;
            } else {
                Ui::GetClientRect(w, &mut r);
                let mut at = POINT { x: 0, y: 0 };
                Gdi::ClientToScreen(w, &mut at);
                (r.left, r.top, r.right, r.bottom) = (at.x, at.y, at.x + r.right, at.y + r.bottom);
            }
            let at = Rect { x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top };
            (at.w >= 8 && at.h >= 8).then(|| Window { id: w as isize, pid, program, title, at, minimized, active: w == top })
        }
    }).collect()
}

/// This window in front, with the keyboard.
pub fn front(id: isize) {
    aware();
    let w = id as HWND;
    // SAFETY: a window that is gone is no harm to ask for
    unsafe {
        if Ui::IsIconic(w) != 0 {
            Ui::ShowWindow(w, Ui::SW_RESTORE);
        }
        if Ui::SetForegroundWindow(w) != 0 && Ui::GetForegroundWindow() == w {
            return;
        }
        // (Windows lets only who had the last key put another window in front: one that does nothing by itself)
        let _ = send(&[stroke(0, 0xe8, 0), stroke(0, 0xe8, Keys::KEYEVENTF_KEYUP)]);
        Ui::BringWindowToTop(w);
        Ui::SetForegroundWindow(w);
    }
}

/// Does the window on top still answer? (None: there is none.)
pub fn answers() -> Option<bool> {
    // SAFETY: only asks
    unsafe {
        let w = Ui::GetForegroundWindow();
        (!w.is_null()).then(|| Ui::IsHungAppWindow(w) == 0)
    }
}

/// A picture: how wide, how high, and red, green, blue of each dot. `window`: of what is in this one, also where others lie
/// over it; else of this part of the desktop.
pub fn picture(window: Option<isize>, part: Rect) -> Result<(u32, u32, Vec<u8>), String> {
    aware();
    let (w, h) = (part.w, part.h);
    if w <= 0 || h <= 0 || i64::from(w) * i64::from(h) > 200_000_000 {
        return Err("there is nothing to see of it".into());
    }
    // SAFETY: what is made here is given back here, in the order it takes; the dots go into a place of that size
    unsafe {
        let desk = Gdi::GetDC(null_mut());
        if desk.is_null() {
            return Err("Windows gives no picture of this desktop (is it locked?)".into());
        }
        let (mem, map) = (Gdi::CreateCompatibleDC(desk), Gdi::CreateCompatibleBitmap(desk, w, h));
        let was = Gdi::SelectObject(mem, map);
        // (3: only what is in it, and also what the graphics card has drawn)
        let of_it = window.is_some_and(|id| windows_sys::Win32::Storage::Xps::PrintWindow(id as HWND, mem, 3) != 0);
        let ok = of_it || Gdi::BitBlt(mem, 0, 0, w, h, desk, part.x, part.y, Gdi::SRCCOPY | Gdi::CAPTUREBLT) != 0;
        Gdi::SelectObject(mem, was);
        let mut i: Gdi::BITMAPINFO = std::mem::zeroed();
        i.bmiHeader = Gdi::BITMAPINFOHEADER { biSize: size_of::<Gdi::BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: Gdi::BI_RGB, ..std::mem::zeroed() };
        let mut b = vec![0u8; w as usize * h as usize * 4];
        let got = Gdi::GetDIBits(mem, map, 0, h as u32, b.as_mut_ptr().cast(), &mut i, Gdi::DIB_RGB_COLORS);
        Gdi::DeleteObject(map);
        Gdi::DeleteDC(mem);
        Gdi::ReleaseDC(null_mut(), desk);
        if !ok || got == 0 {
            return Err("Windows gives no picture of this desktop (is it locked?)".into());
        }
        Ok((w as u32, h as u32, b.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect()))
    }
}

pub fn pointer() -> (i32, i32) {
    aware();
    let mut p = POINT { x: 0, y: 0 };
    // SAFETY: fills a value of our own
    unsafe { Ui::GetCursorPos(&mut p) };
    (p.x, p.y)
}

fn send(all: &[Keys::INPUT]) -> Result<(), String> {
    // SAFETY: a list of our own, as long as it says
    let n = unsafe { Keys::SendInput(all.len() as u32, all.as_ptr(), size_of::<Keys::INPUT>() as i32) };
    if n as usize == all.len() { Ok(()) } else { Err("Windows took no key and no click: its own question (or the lock screen) is on top, and only the user can answer that".into()) }
}

fn mouse(dx: i32, dy: i32, data: i32, flags: u32) -> Keys::INPUT {
    Keys::INPUT { r#type: Keys::INPUT_MOUSE, Anonymous: Keys::INPUT_0 { mi: Keys::MOUSEINPUT { dx, dy, mouseData: data as u32, dwFlags: flags, time: 0, dwExtraInfo: 0 } } }
}

fn stroke(scan: u16, vk: u16, flags: u32) -> Keys::INPUT {
    Keys::INPUT { r#type: Keys::INPUT_KEYBOARD, Anonymous: Keys::INPUT_0 { ki: Keys::KEYBDINPUT { wVk: vk, wScan: scan, dwFlags: flags, time: 0, dwExtraInfo: 0 } } }
}

pub fn point(x: f64, y: f64) -> Result<(), String> {
    aware();
    // (all of the screens together are 65536 wide and high to it)
    // SAFETY: only asks
    let (x0, y0, w, h) = unsafe { (Ui::GetSystemMetrics(Ui::SM_XVIRTUALSCREEN), Ui::GetSystemMetrics(Ui::SM_YVIRTUALSCREEN), Ui::GetSystemMetrics(Ui::SM_CXVIRTUALSCREEN), Ui::GetSystemMetrics(Ui::SM_CYVIRTUALSCREEN)) };
    let of = |v: f64, from: i32, long: i32| (((v - f64::from(from) + 0.5) * 65536.0 / f64::from(long.max(1))).floor() as i32).clamp(0, 65535);
    send(&[mouse(of(x.round(), x0, w), of(y.round(), y0, h), 0, Keys::MOUSEEVENTF_MOVE | Keys::MOUSEEVENTF_ABSOLUTE | Keys::MOUSEEVENTF_VIRTUALDESK)])
}

/// By so much, wherever it is: what a game that looks around goes by.
pub fn nudge(dx: f64, dy: f64) -> Result<(), String> {
    send(&[mouse(dx.round() as i32, dy.round() as i32, 0, Keys::MOUSEEVENTF_MOVE)])
}

/// 1 left, 2 middle, 3 right.
pub fn button(n: u8, down: bool) -> Result<(), String> {
    // SAFETY: only asks. (Who has them changed over means the other one with "left")
    let other = unsafe { Ui::GetSystemMetrics(Ui::SM_SWAPBUTTON) } != 0;
    let n = match n { 1 if other => 3, 3 if other => 1, n => n };
    send(&[mouse(0, 0, 0, match (n, down) {
        (2, true) => Keys::MOUSEEVENTF_MIDDLEDOWN, (2, false) => Keys::MOUSEEVENTF_MIDDLEUP,
        (3, true) => Keys::MOUSEEVENTF_RIGHTDOWN, (3, false) => Keys::MOUSEEVENTF_RIGHTUP,
        (_, true) => Keys::MOUSEEVENTF_LEFTDOWN, (_, false) => Keys::MOUSEEVENTF_LEFTUP,
    })])
}

/// One notch: down, or to the right with `side`.
pub fn wheel(side: bool, back: bool) -> Result<(), String> {
    send(&[mouse(0, 0, if back == side { -120 } else { 120 }, if side { Keys::MOUSEEVENTF_HWHEEL } else { Keys::MOUSEEVENTF_WHEEL })])
}

/// Where a letter is on this user's keyboard, by its place there. (None: no key has it.)
pub fn place_of(c: char) -> Option<u16> {
    let mut b = [0u16; 2];
    let [one] = c.encode_utf16(&mut b) else { return None };
    // SAFETY: only asks, for the keyboard of the window on top
    unsafe {
        let of = Keys::GetKeyboardLayout(Ui::GetWindowThreadProcessId(Ui::GetForegroundWindow(), null_mut()));
        let k = Keys::VkKeyScanExW(*one, of);
        (k != -1).then(|| Keys::MapVirtualKeyExW(k as u32 & 0xff, Keys::MAPVK_VK_TO_VSC, of) as u16).filter(|s| *s != 0)
    }
}

/// A key by its place on the keyboard; `far`: one of those beside the letters (the arrows, the Windows key).
pub fn key(place: u16, far: bool, down: bool) -> Result<(), String> {
    send(&[stroke(place, 0, Keys::KEYEVENTF_SCANCODE | if far { Keys::KEYEVENTF_EXTENDEDKEY } else { 0 } | if down { 0 } else { Keys::KEYEVENTF_KEYUP })])
}

/// A sign, whether the keyboard has it or not.
pub fn letter(c: char, down: bool) -> Result<(), String> {
    let mut b = [0u16; 2];
    let all: Vec<_> = c.encode_utf16(&mut b).iter().map(|u| stroke(*u, 0, Keys::KEYEVENTF_UNICODE | if down { 0 } else { Keys::KEYEVENTF_KEYUP })).collect();
    send(&all)
}

/// A font for this program alone.
pub fn font(p: &std::path::Path) -> bool {
    // SAFETY: the name ends with a 0; 16: for nobody else
    unsafe { Gdi::AddFontResourceExW(crate::ffi::wide(p).as_ptr(), 16, std::ptr::null()) > 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_sees_the_screen_and_moves_the_mouse() {
        let s = screen();
        assert!(s.w > 300 && s.h > 200, "{s:?}");
        let (w, h, rgb) = picture(None, s).unwrap();
        assert_eq!((w as i32, h as i32, rgb.len()), (s.w, s.h, (w * h * 3) as usize));
        for at in [(200.0, 150.0), (10.0, 90.0)] {
            point(at.0, at.1).unwrap();
            std::thread::sleep(std::time::Duration::from_millis(60));
            let p = pointer();
            assert!((f64::from(p.0) - at.0).abs() <= 1.0 && (f64::from(p.1) - at.1).abs() <= 1.0, "{p:?} for {at:?}");
        }
        assert_eq!((place_of('a'), place_of('1')), (Some(0x1e), Some(2)));
        println!("{:#?}", windows());
    }
}
