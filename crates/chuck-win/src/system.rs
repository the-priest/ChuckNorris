//! The computer itself: its clock, its memory, its battery, its chance.

use windows_sys::Win32::System::{Power, SystemInformation, Threading, Time};

/// How far this computer's clock is from the world's, now, in seconds: 3600 is an hour ahead.
pub fn ahead() -> i64 {
    // SAFETY: fills a value of our own
    unsafe {
        let mut z: Time::TIME_ZONE_INFORMATION = std::mem::zeroed();
        let (kind, extra) = (Time::GetTimeZoneInformation(&mut z), z.StandardBias);
        let extra = if kind == 2 { z.DaylightBias } else { extra };
        -i64::from(z.Bias + extra) * 60
    }
}

/// How much of the memory is taken (0 to 1), and how many bytes are left.
pub fn memory() -> Option<(f64, u64)> {
    // SAFETY: fills a value of our own that says how long it is
    unsafe {
        let mut m: SystemInformation::MEMORYSTATUSEX = std::mem::zeroed();
        m.dwLength = size_of::<SystemInformation::MEMORYSTATUSEX>() as u32;
        (SystemInformation::GlobalMemoryStatusEx(&mut m) != 0 && m.ullTotalPhys > 0).then(|| (1.0 - m.ullAvailPhys as f64 / m.ullTotalPhys as f64, m.ullAvailPhys))
    }
}

/// How full the battery is (0 to 1), and whether it is plugged in. None: there is none.
pub fn battery() -> Option<(f64, bool)> {
    // SAFETY: fills a value of our own
    unsafe {
        let mut p: Power::SYSTEM_POWER_STATUS = std::mem::zeroed();
        (Power::GetSystemPowerStatus(&mut p) != 0 && p.BatteryFlag & 128 == 0 && p.BatteryLifePercent <= 100).then(|| (f64::from(p.BatteryLifePercent) / 100.0, p.ACLineStatus == 1))
    }
}

/// When this computer was started, as a name for that: another one after each start.
pub fn boot() -> String {
    // SAFETY: only asks
    let up = unsafe { SystemInformation::GetTickCount64() } / 1000;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    // (the two clocks aren't read in the same moment: to the nearest ten seconds)
    ((now.saturating_sub(up) + 5) / 10).to_string()
}

/// How long this thread has been at work, without what it waited for.
pub fn worked() -> std::time::Duration {
    // SAFETY: fills four values of our own, for the thread that asks
    let t = unsafe {
        let mut t: [windows_sys::Win32::Foundation::FILETIME; 4] = std::mem::zeroed();
        let [a, b, c, d] = &mut t;
        Threading::GetThreadTimes(Threading::GetCurrentThread(), a, b, c, d);
        t
    };
    let of = |f: windows_sys::Win32::Foundation::FILETIME| u64::from(f.dwHighDateTime) << 32 | u64::from(f.dwLowDateTime);
    std::time::Duration::from_nanos((of(t[2]) + of(t[3])) * 100)
}

/// Bytes nobody can guess.
pub fn random(b: &mut [u8]) -> std::io::Result<()> {
    use windows_sys::Win32::Security::Cryptography::{BCryptGenRandom, BCRYPT_USE_SYSTEM_PREFERRED_RNG};
    // SAFETY: fills a place of our own, as long as we say
    match unsafe { BCryptGenRandom(std::ptr::null_mut(), b.as_mut_ptr(), b.len() as u32, BCRYPT_USE_SYSTEM_PREFERRED_RNG) } {
        0 => Ok(()),
        e => Err(std::io::Error::other(format!("Windows gives no random numbers ({e:#x})"))),
    }
}

/// A moment, in seconds since 1970, as a clock here shows it: `%Y-%m-%d %H:%M`. (By hand: C's own way knows no `%-d` on
/// Windows, and ends the program over it.)
pub fn stamp(secs: i64, how: &str) -> String {
    let t = crate::clock::localtime(secs);
    let ahead = t.tm_gmtoff;
    const DAYS: [&str; 7] = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"];
    const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    let (day, month) = (DAYS[t.tm_wday.clamp(0, 6) as usize], MONTHS[t.tm_mon.clamp(0, 11) as usize]);
    let (mut out, mut it) = (String::new(), how.chars());
    while let Some(c) = it.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        let mut c = it.next().unwrap_or('%');
        let bare = c == '-';
        if bare {
            c = it.next().unwrap_or('-');
        }
        let two = |n: i32| if bare { n.to_string() } else { format!("{n:02}") };
        out += &match c {
            'Y' => (t.tm_year + 1900).to_string(), 'y' => two(t.tm_year % 100), 'm' => two(t.tm_mon + 1), 'd' => two(t.tm_mday), 'e' => format!("{:2}", t.tm_mday),
            'H' => two(t.tm_hour), 'I' => two((t.tm_hour + 11) % 12 + 1), 'M' => two(t.tm_min), 'S' => two(t.tm_sec), 'w' => t.tm_wday.to_string(), 'j' => format!("{:03}", t.tm_yday + 1),
            'A' => day.into(), 'a' => day[..3].into(), 'B' => month.into(), 'b' | 'h' => month[..3].into(), 'p' => if t.tm_hour < 12 { "AM" } else { "PM" }.into(),
            'F' => format!("{}-{:02}-{:02}", t.tm_year + 1900, t.tm_mon + 1, t.tm_mday), 'T' => format!("{:02}:{:02}:{:02}", t.tm_hour, t.tm_min, t.tm_sec), 's' => secs.to_string(),
            'z' => format!("{}{:02}{:02}", if ahead < 0 { '-' } else { '+' }, ahead.abs() / 3600, ahead.abs() / 60 % 60), '%' => "%".into(), c => format!("%{c}"),
        };
    }
    out
}

/// Where Chuck is, wherever an update has put him: `app` leads to the newest one's folder (see install-windows.ps1), and
/// that is what lasts, not the folder itself.
fn place() -> Option<std::path::PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let d = exe.parent()?;
    let d = if d.ends_with("bin") { d.parent()? } else { d };
    match d.parent().filter(|v| v.ends_with("versions")).and_then(|v| v.parent()).map(|c| c.join("app")).filter(|a| a.is_dir()) {
        Some(app) => Some(app),
        None => Some(d.to_path_buf()),
    }
}

/// The program for the terminal. (There are two: one that belongs to a terminal, and one with a window that opens none.)
pub fn for_the_terminal() -> std::io::Result<std::path::PathBuf> {
    place().map(|d| d.join("chuck.exe")).filter(|p| p.is_file()).map_or_else(std::env::current_exe, Ok)
}

/// The one with the window, where there is one.
pub fn with_a_window() -> Option<std::path::PathBuf> {
    place().map(|d| d.join("bin").join("chuckw.exe")).filter(|p| p.is_file())
}

/// The shell commands run in: the `bash` of Git for Windows, which brings `grep`, `sed` and the like along. The one Chuck has
/// beside himself comes first, then one that is installed. (Never Windows' own `bash`: that one is WSL's, another computer.)
pub fn shell() -> &'static str {
    use std::sync::OnceLock;
    static BASH: OnceLock<String> = OnceLock::new();
    if let Some(b) = BASH.get() {
        return b;
    }
    let of = |v: &str, more: &str| std::env::var_os(v).map(|d| std::path::Path::new(&d).join(more));
    let exe = std::env::current_exe().unwrap_or_default();
    let beside: Vec<_> = exe.ancestors().skip(1).take(4).map(|d| d.join("git")).collect();
    let path = std::env::var_os("PATH").unwrap_or_default();
    let on_path = std::env::split_paths(&path).filter(|d| d.join("git.exe").is_file()).filter_map(|d| Some(d.parent()?.to_path_buf()));
    let all = beside.into_iter().chain(on_path).chain([of("ProgramFiles", "Git"), of("LOCALAPPDATA", "Programs/Git"), of("ProgramFiles(x86)", "Git")].into_iter().flatten());
    match all.map(|g| g.join("bin").join("bash.exe")).find(|b| b.is_file()) {
        // (it may come while Chuck runs)
        Some(b) => BASH.get_or_init(|| b.to_string_lossy().into_owned()),
        None => "bash-of-git-for-windows",
    }
}

/// Which Windows it is: "11 (26100)".
pub fn version() -> String {
    use windows_sys::Win32::System::SystemInformation::OSVERSIONINFOW;
    #[link(name = "ntdll")]
    extern "system" {
        fn RtlGetVersion(v: *mut OSVERSIONINFOW) -> i32;
    }
    // SAFETY: fills a value of our own that says how long it is
    let v = unsafe {
        let mut v: OSVERSIONINFOW = std::mem::zeroed();
        v.dwOSVersionInfoSize = size_of::<OSVERSIONINFOW>() as u32;
        RtlGetVersion(&mut v);
        v
    };
    // (Windows 11 still calls itself 10)
    format!("{} ({})", if v.dwMajorVersion == 10 && v.dwBuildNumber >= 22_000 { 11 } else { v.dwMajorVersion }, v.dwBuildNumber)
}
