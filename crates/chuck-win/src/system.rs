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

/// A moment, in seconds since 1970, as a clock here shows it: `%Y-%m-%d %H:%M`.
pub fn stamp(secs: i64, how: &str) -> String {
    /// C's own, as Windows has it.
    #[repr(C)]
    #[derive(Default)]
    struct Tm([i32; 9]);
    extern "C" {
        #[link_name = "_localtime64_s"]
        fn local(to: *mut Tm, t: *const i64) -> i32;
        fn strftime(to: *mut u8, room: usize, how: *const std::ffi::c_char, t: *const Tm) -> usize;
    }
    let (mut t, mut b) = (Tm::default(), [0u8; 96]);
    let Ok(how) = std::ffi::CString::new(how) else { return String::new() };
    // SAFETY: both write into values of our own, of the size they are told
    let n = unsafe { if local(&mut t, &secs) != 0 { 0 } else { strftime(b.as_mut_ptr(), b.len(), how.as_ptr(), &t) } };
    String::from_utf8_lossy(&b[..n]).into_owned()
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
    let beside = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("git")));
    let path = std::env::var_os("PATH").unwrap_or_default();
    let on_path = std::env::split_paths(&path).filter(|d| d.join("git.exe").is_file()).filter_map(|d| Some(d.parent()?.to_path_buf()));
    let all = beside.into_iter().chain(on_path).chain([of("ProgramFiles", "Git"), of("LOCALAPPDATA", "Programs/Git"), of("ProgramFiles(x86)", "Git")].into_iter().flatten());
    match all.map(|g| g.join("bin").join("bash.exe")).find(|b| b.is_file()) {
        // (it may come while Chuck runs)
        Some(b) => BASH.get_or_init(|| b.to_string_lossy().into_owned()),
        None => "bash-of-git-for-windows",
    }
}
