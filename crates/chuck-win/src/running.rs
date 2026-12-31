//! What runs: its number, who started it, what it is called and was started with; and the end of it and of all it started.

use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use windows_sys::Win32::Foundation::{FILETIME, STILL_ACTIVE};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
use windows_sys::Win32::System::{JobObjects, Threading};

#[derive(Clone, Debug)]
pub struct Program {
    pub pid: u32,
    /// Who started it. (That one may be gone, and its number may be somebody else's by now: see [`children`].)
    pub parent: u32,
    pub threads: u32,
    pub name: String,
}

/// All that run now.
pub fn all() -> Vec<Program> {
    let mut out = Vec::new();
    // SAFETY: the list is ours until it is dropped, and it fills a value of ours that says how long it is
    unsafe {
        let list = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if list.is_null() || list as isize == -1 {
            return out;
        }
        let list = OwnedHandle::from_raw_handle(list);
        let mut e: PROCESSENTRY32W = std::mem::zeroed();
        e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(list.as_raw_handle(), &mut e);
        while more != 0 {
            let n = e.szExeFile.iter().position(|c| *c == 0).unwrap_or(e.szExeFile.len());
            out.push(Program { pid: e.th32ProcessID, parent: e.th32ParentProcessID, threads: e.cntThreads, name: String::from_utf16_lossy(&e.szExeFile[..n]) });
            more = Process32NextW(list.as_raw_handle(), &mut e);
        }
    }
    out
}

fn open(pid: u32, may: u32) -> Option<OwnedHandle> {
    // SAFETY: what it gives is ours to close
    let h = unsafe { Threading::OpenProcess(may, 0, pid) };
    (!h.is_null()).then(|| unsafe { OwnedHandle::from_raw_handle(h) })
}

/// When it was started, in tenths of millionths of a second: with it a number means one program, though numbers are given anew.
pub fn began(pid: u32) -> Option<u64> {
    let h = open(pid, Threading::PROCESS_QUERY_LIMITED_INFORMATION)?;
    // SAFETY: it fills four values of our own
    unsafe {
        let mut t: [FILETIME; 4] = std::mem::zeroed();
        let [a, b, c, d] = &mut t;
        (Threading::GetProcessTimes(h.as_raw_handle(), a, b, c, d) != 0).then(|| u64::from(t[0].dwHighDateTime) << 32 | u64::from(t[0].dwLowDateTime))
    }
}

pub fn alive(pid: u32) -> bool {
    let Some(h) = open(pid, Threading::PROCESS_QUERY_LIMITED_INFORMATION) else { return false };
    let mut code = 0;
    // SAFETY: as above
    unsafe { Threading::GetExitCodeProcess(h.as_raw_handle(), &mut code) != 0 && code == STILL_ACTIVE as u32 }
}

/// What it has taken: the processor's time in billionths of a second, bytes of memory of its own, and how many things (files,
/// windows …) it holds.
pub fn taken(pid: u32) -> Option<(u64, u64, u32)> {
    use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
    let h = open(pid, Threading::PROCESS_QUERY_LIMITED_INFORMATION)?;
    // SAFETY: each fills values of our own, as long as we say
    unsafe {
        let mut t: [FILETIME; 4] = std::mem::zeroed();
        let [a, b, c, d] = &mut t;
        if Threading::GetProcessTimes(h.as_raw_handle(), a, b, c, d) == 0 {
            return None;
        }
        let of = |f: FILETIME| u64::from(f.dwHighDateTime) << 32 | u64::from(f.dwLowDateTime);
        let mut m: PROCESS_MEMORY_COUNTERS_EX = std::mem::zeroed();
        m.cb = size_of_val(&m) as u32;
        K32GetProcessMemoryInfo(h.as_raw_handle(), (&raw mut m).cast::<PROCESS_MEMORY_COUNTERS>(), m.cb);
        let mut n = 0;
        Threading::GetProcessHandleCount(h.as_raw_handle(), &mut n);
        Some(((of(t[2]) + of(t[3])) * 100, m.PrivateUsage as u64, n))
    }
}

/// All that `pid` started, and what those started, the nearest first. (One that is older than who it names as its parent
/// wasn't started by it: the number was given anew.)
pub fn children(pid: u32) -> Vec<u32> {
    let all = all();
    let (mut out, mut at) = (vec![pid], 0);
    while at < out.len() {
        let (p, since) = (out[at], began(out[at]));
        let new: Vec<u32> = all.iter().filter(|c| c.parent == p && c.pid != p && c.pid != 0 && !out.contains(&c.pid)).map(|c| c.pid)
            .filter(|c| since.is_none() || began(*c).is_none_or(|b| b >= since.unwrap_or(0))).collect();
        out.extend(new);
        at += 1;
    }
    out.remove(0);
    out
}

/// It stands still, or goes on. (All of its threads: what it plays falls silent as soon as what it has handed over is over.)
pub fn hold(pid: u32, still: bool) -> bool {
    #[link(name = "ntdll")]
    extern "system" {
        fn NtSuspendProcess(p: *mut std::ffi::c_void) -> i32;
        fn NtResumeProcess(p: *mut std::ffi::c_void) -> i32;
    }
    // SAFETY: the handle is ours
    open(pid, Threading::PROCESS_SUSPEND_RESUME).is_some_and(|h| unsafe { if still { NtSuspendProcess(h.as_raw_handle()) } else { NtResumeProcess(h.as_raw_handle()) } } == 0)
}

/// It ends at once, with nothing said to it.
pub fn end(pid: u32) -> bool {
    // SAFETY: the handle is ours
    open(pid, Threading::PROCESS_TERMINATE).is_some_and(|h| unsafe { Threading::TerminateProcess(h.as_raw_handle(), 1) } != 0)
}

/// A place for programs that belong together: what one of them starts is in it as well, wherever it goes, and all of them
/// end with it. (What a session of processes and their environment tell on Linux.)
#[derive(Debug)]
pub struct Together(OwnedHandle);

impl Together {
    /// `with_us`: they end when this value is dropped, or this program ends, however it does.
    pub fn new(with_us: bool) -> std::io::Result<Together> {
        Together::with(if with_us { JobObjects::JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE } else { 0 })
    }

    fn with(limits: JobObjects::JOB_OBJECT_LIMIT) -> std::io::Result<Together> {
        // SAFETY: what it gives is ours to close; the value it reads is our own, and as long as we say
        unsafe {
            let h = JobObjects::CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if h.is_null() {
                return Err(std::io::Error::last_os_error());
            }
            let me = Together(OwnedHandle::from_raw_handle(h));
            let mut l: JobObjects::JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            l.BasicLimitInformation.LimitFlags = limits;
            if limits != 0 && JobObjects::SetInformationJobObject(h, JobObjects::JobObjectExtendedLimitInformation, (&raw const l).cast(), size_of_val(&l) as u32) == 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(me)
        }
    }

    pub fn take(&self, c: &std::process::Child) -> std::io::Result<()> {
        // SAFETY: both are open
        if unsafe { JobObjects::AssignProcessToJobObject(self.0.as_raw_handle(), c.as_raw_handle()) } == 0 { Err(std::io::Error::last_os_error()) } else { Ok(()) }
    }

    /// How many of them run.
    pub fn many(&self) -> usize {
        // SAFETY: fills a value of our own, as long as we say
        unsafe {
            let mut i: JobObjects::JOBOBJECT_BASIC_ACCOUNTING_INFORMATION = std::mem::zeroed();
            let n = size_of_val(&i) as u32;
            JobObjects::QueryInformationJobObject(self.0.as_raw_handle(), JobObjects::JobObjectBasicAccountingInformation, (&raw mut i).cast(), n, std::ptr::null_mut());
            i.ActiveProcesses as usize
        }
    }

    pub fn end(&self) {
        // SAFETY: it is open
        unsafe { JobObjects::TerminateJobObject(self.0.as_raw_handle(), 1) };
    }
}

impl Together {
    /// Which they are.
    pub fn pids(&self) -> Vec<u32> {
        // SAFETY: fills a list of our own, as long as we say; how many of it are filled stands before them
        unsafe {
            let mut b = vec![0usize; 1 << 16];
            let n = size_of_val(&b[..]) as u32;
            if JobObjects::QueryInformationJobObject(self.0.as_raw_handle(), JobObjects::JobObjectBasicProcessIdList, b.as_mut_ptr().cast(), n, std::ptr::null_mut()) == 0 {
                return Vec::new();
            }
            let many = (b[0] >> 32) as u32 as usize;
            b[1..].iter().take(many).map(|p| *p as u32).collect()
        }
    }

    /// One that runs already, by its number.
    pub fn take_pid(&self, pid: u32) -> bool {
        // SAFETY: both are open
        open(pid, Threading::PROCESS_SET_QUOTA | Threading::PROCESS_TERMINATE).is_some_and(|h| unsafe { JobObjects::AssignProcessToJobObject(self.0.as_raw_handle(), h.as_raw_handle()) } != 0)
    }
}

/// This program and all it starts from now on, but what is started to stay (see `CommandExt::to_stay`). Whatever is left of
/// them ends when this program does, even if it is killed.
pub fn session() -> Option<&'static Together> {
    static ALL: std::sync::OnceLock<Option<Together>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| {
        let t = Together::with(JobObjects::JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JobObjects::JOB_OBJECT_LIMIT_BREAKAWAY_OK).ok()?;
        // SAFETY: this very program, and a job that is open
        (unsafe { JobObjects::AssignProcessToJobObject(t.0.as_raw_handle(), Threading::GetCurrentProcess()) } != 0).then_some(t)
    }).as_ref()
}

/// Where a program keeps what it was started with: read from its memory, as every task manager does. (64-bit programs only,
/// of this user only.)
struct Within(OwnedHandle, usize);

impl Within {
    fn of(pid: u32) -> Option<Within> {
        use windows_sys::Wdk::System::Threading::{NtQueryInformationProcess, ProcessBasicInformation};
        let h = open(pid, Threading::PROCESS_QUERY_INFORMATION | Threading::PROCESS_VM_READ)?;
        // SAFETY: fills a value of our own, as long as we say
        let peb = unsafe {
            let mut i: Threading::PROCESS_BASIC_INFORMATION = std::mem::zeroed();
            (NtQueryInformationProcess(h.as_raw_handle(), ProcessBasicInformation, (&raw mut i).cast(), size_of_val(&i) as u32, std::ptr::null_mut()) == 0).then_some(i.PebBaseAddress as usize)?
        };
        let mut w = Within(h, 0);
        w.1 = w.number(peb + 0x20)?;
        Some(w)
    }

    fn bytes(&self, at: usize, n: usize) -> Option<Vec<u8>> {
        let (mut b, mut got) = (vec![0u8; n], 0);
        // SAFETY: writes no more than `n` bytes into a place of that size, wherever it reads from
        (unsafe { windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory(self.0.as_raw_handle(), at as _, b.as_mut_ptr().cast(), n, &mut got) } != 0 && got == n).then_some(b)
    }

    fn number(&self, at: usize) -> Option<usize> {
        self.bytes(at, 8).map(|b| usize::from_le_bytes(b.try_into().unwrap_or_default()))
    }

    /// A text of Windows' own kind: how long it is, and where.
    fn text(&self, at: usize) -> Option<String> {
        let long = self.number(at)? & 0xffff;
        Some(utf16(&self.bytes(self.number(at + 8)?, long)?))
    }
}

fn utf16(b: &[u8]) -> String {
    String::from_utf16_lossy(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>())
}

/// What it was started with, as one line.
pub fn cmdline(pid: u32) -> Option<String> {
    let w = Within::of(pid)?;
    w.text(w.1 + 0x70)
}

/// The folder it is in.
pub fn cwd(pid: u32) -> Option<std::path::PathBuf> {
    let w = Within::of(pid)?;
    w.text(w.1 + 0x38).map(|d| if d.len() > 3 { d.trim_end_matches('\\').into() } else { d.into() })
}

/// Its environment: `NAME=value`, one after the other.
pub fn environ(pid: u32) -> Option<Vec<String>> {
    let w = Within::of(pid)?;
    let long = w.number(w.1 + 0x3f0)?.min(1 << 20);
    Some(utf16(&w.bytes(w.number(w.1 + 0x80)?, long)?).split('\0').filter(|v| !v.is_empty()).map(String::from).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::process::CommandExt;
    use std::process::{Command, Stdio};
    use std::time::Duration;

    #[test]
    fn all_of_it_ends() {
        let here = Together::new(true).unwrap();
        // (one that starts another, and that one goes on by itself)
        let mut c = Command::new("cmd").args(["/c", "start /b ping -n 60 127.0.0.1 > nul & ping -n 60 127.0.0.1 > nul"]).env("CHUCK_WIN", "it is").stdin(Stdio::null()).stdout(Stdio::null()).unseen().spawn().unwrap();
        here.take(&c).unwrap();
        std::thread::sleep(Duration::from_secs(2));
        let started = children(c.id());
        assert_eq!(here.pids().len(), here.many());
        assert!(cmdline(c.id()).unwrap().contains("ping -n 60") && cwd(c.id()).unwrap() == std::env::current_dir().unwrap());
        assert!(environ(c.id()).unwrap().contains(&"CHUCK_WIN=it is".to_string()));
        assert!(here.many() >= 3 && started.len() >= 2 && started.iter().all(|p| alive(*p)), "{} {started:?}", here.many());
        assert!(all().iter().any(|p| started.contains(&p.pid) && p.name.eq_ignore_ascii_case("ping.exe")));
        assert!(began(c.id()).unwrap() > began(std::process::id()).unwrap());
        here.end();
        let _ = c.wait();
        std::thread::sleep(Duration::from_millis(300));
        assert!(here.many() == 0 && !started.iter().any(|p| alive(*p)));
    }

    #[test]
    fn a_file_is_known_by_all_of_its_names() {
        let d = std::env::temp_dir().join(format!("chuck-win-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("a"), "a").unwrap();
        std::fs::write(d.join("b"), "a").unwrap();
        std::fs::hard_link(d.join("a"), d.join("c")).unwrap();
        let id = |n: &str| crate::fs::id_of(&d.join(n)).unwrap();
        assert!(id("a") == id("c") && id("a") != id("b") && crate::fs::id_of(&d).is_some());
        let (free, all) = crate::fs::room(&d.join("not/there")).unwrap();
        assert!(free > 0 && free < all);
        std::fs::remove_dir_all(&d).unwrap();
        assert!(crate::memory().is_some_and(|(p, left)| p > 0.0 && p < 1.0 && left > 0) && crate::ahead().abs() <= 14 * 3600 && crate::boot() == crate::boot());
        let s = crate::stamp(1_798_672_358, "%Y-%m-%d %-d %H:%M %a %B %z %q%");
        assert!(s.starts_with("2026-12-30 30 ") || s.starts_with("2026-12-31 31 "), "{s}");
        assert!(s.contains("December ") && s.ends_with(" %q%") && s.contains(['+', '-']), "{s}");
    }
}
