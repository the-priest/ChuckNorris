//! What Windows does another way than Linux. Only Chuck on Windows has it: everywhere else this is empty.
//!
//! `fs`, `ffi` and `process` have the names of `std::os::unix`, for what Windows can do as well. What it can't do in the
//! same way (who owns a file, whether two names are one file) isn't there on purpose: whoever needs it has to say how.
#![cfg(windows)]

pub mod ffi;
pub mod fs;
pub mod process;
pub mod running;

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
