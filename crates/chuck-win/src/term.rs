//! The terminal on Windows: how it hands over what is typed, how large it is, and what it says when it goes.

use windows_sys::Win32::Foundation::{HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows_sys::Win32::System::Console as C;
use windows_sys::Win32::System::Threading::{WaitForSingleObject, INFINITE};

fn typed_into() -> HANDLE {
    // SAFETY: only asks
    unsafe { C::GetStdHandle(C::STD_INPUT_HANDLE) }
}

/// How the keyboard's side is set. None: it is no terminal.
pub fn mode() -> Option<u32> {
    let mut m = 0;
    // SAFETY: fills a value of our own
    (unsafe { C::GetConsoleMode(typed_into(), &mut m) } != 0).then_some(m)
}

pub fn set(m: u32) {
    // SAFETY: a number, for a handle of this program's own
    unsafe { C::SetConsoleMode(typed_into(), m) };
}

/// The same, but what is typed isn't shown.
pub fn unseen(m: u32) -> u32 {
    m & !C::ENABLE_ECHO_INPUT
}

/// Every key as it is pressed, with the signs terminals have for the arrows and the like. `all`: Ctrl-C too, as a key.
pub fn each_key(m: u32, all: bool) -> u32 {
    let m = m & !(C::ENABLE_LINE_INPUT | C::ENABLE_ECHO_INPUT | C::ENABLE_MOUSE_INPUT | C::ENABLE_QUICK_EDIT_MODE) | C::ENABLE_VIRTUAL_TERMINAL_INPUT | C::ENABLE_WINDOW_INPUT | C::ENABLE_EXTENDED_FLAGS;
    if all { m & !C::ENABLE_PROCESSED_INPUT } else { m | C::ENABLE_PROCESSED_INPUT }
}

/// Colours, and the cursor where it is told to go. (Windows' own terminal does that only when it is asked to.)
pub fn colours() {
    for h in [C::STD_OUTPUT_HANDLE, C::STD_ERROR_HANDLE] {
        // SAFETY: as above
        unsafe {
            let (h, mut m) = (C::GetStdHandle(h), 0);
            if C::GetConsoleMode(h, &mut m) != 0 {
                C::SetConsoleMode(h, m | C::ENABLE_VIRTUAL_TERMINAL_PROCESSING | C::ENABLE_PROCESSED_OUTPUT);
            }
        }
    }
}

/// Columns and rows.
pub fn size() -> Option<(usize, usize)> {
    [C::STD_ERROR_HANDLE, C::STD_OUTPUT_HANDLE].into_iter().find_map(|h| {
        // SAFETY: fills a value of our own
        let i = unsafe {
            let mut i: C::CONSOLE_SCREEN_BUFFER_INFO = std::mem::zeroed();
            (C::GetConsoleScreenBufferInfo(C::GetStdHandle(h), &mut i) != 0).then_some(i)?
        };
        let (w, h) = (i.srWindow.Right - i.srWindow.Left + 1, i.srWindow.Bottom - i.srWindow.Top + 1);
        (w > 0 && h > 0).then_some((w as usize, h as usize))
    })
}

/// What came from the terminal.
pub enum Came {
    Keys(String),
    /// The window has another size.
    Resized,
    Nothing,
    /// There is no terminal any more.
    Gone,
}

/// Waits so many milliseconds for something (None: for as long as it takes).
pub fn wait(ms: Option<u32>) -> Came {
    // (half of a sign that has two: the other one comes with the next)
    static HALF: std::sync::Mutex<Option<u16>> = std::sync::Mutex::new(None);
    let h = typed_into();
    // SAFETY: a handle of this program's own; what comes is put into a list of our own, of the size we say
    let all = unsafe {
        match WaitForSingleObject(h, ms.unwrap_or(INFINITE)) {
            WAIT_OBJECT_0 => {}
            WAIT_TIMEOUT => return Came::Nothing,
            _ => return Came::Gone,
        }
        let mut all: Vec<C::INPUT_RECORD> = vec![std::mem::zeroed(); 512];
        let mut n = 0;
        if C::ReadConsoleInputW(h, all.as_mut_ptr(), all.len() as u32, &mut n) == 0 {
            return Came::Gone;
        }
        all.truncate(n as usize);
        all
    };
    let mut half = HALF.lock().unwrap_or_else(|e| e.into_inner());
    let (mut units, mut resized): (Vec<u16>, bool) = (half.take().into_iter().collect(), false);
    for r in &all {
        match u32::from(r.EventType) {
            // SAFETY: which of them it is stands beside it
            C::KEY_EVENT => unsafe {
                let k = &r.Event.KeyEvent;
                let c = k.uChar.UnicodeChar;
                // (18: Alt let go of, after a sign was written with it by its number)
                if c != 0 && (k.bKeyDown != 0 || k.wVirtualKeyCode == 18) {
                    units.extend(std::iter::repeat_n(c, usize::from(k.wRepeatCount.max(1))));
                }
            },
            C::WINDOW_BUFFER_SIZE_EVENT => resized = true,
            _ => {}
        }
    }
    if units.last().is_some_and(|u| (0xd800..0xdc00).contains(u)) {
        *half = units.pop();
    }
    if !units.is_empty() { Came::Keys(String::from_utf16_lossy(&units)) } else if resized { Came::Resized } else { Came::Nothing }
}

static ENDS: std::sync::OnceLock<fn(bool)> = std::sync::OnceLock::new();

/// Called when Ctrl-C is pressed (true), the terminal is closed or the user signs out (false). (From a thread of Windows' own.)
pub fn when_it_ends(f: fn(bool)) {
    unsafe extern "system" fn told(why: u32) -> i32 {
        if let Some(f) = ENDS.get() {
            f(why == C::CTRL_C_EVENT || why == C::CTRL_BREAK_EVENT);
        }
        // (dealt with: Windows needn't end this program. For one that is closed it gives a few seconds)
        1
    }
    if ENDS.set(f).is_ok() {
        // SAFETY: a function that is always there
        unsafe { C::SetConsoleCtrlHandler(Some(told), 1) };
    }
}
