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
            out.push(Program { pid: e.th32ProcessID, parent: e.th32ParentProcessID, name: String::from_utf16_lossy(&e.szExeFile[..n]) });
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
        // SAFETY: what it gives is ours to close; the value it reads is our own, and as long as we say
        unsafe {
            let h = JobObjects::CreateJobObjectW(std::ptr::null(), std::ptr::null());
            if h.is_null() {
                return Err(std::io::Error::last_os_error());
            }
            let me = Together(OwnedHandle::from_raw_handle(h));
            if with_us {
                let mut l: JobObjects::JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
                l.BasicLimitInformation.LimitFlags = JobObjects::JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
                if JobObjects::SetInformationJobObject(h, JobObjects::JobObjectExtendedLimitInformation, (&raw const l).cast(), size_of_val(&l) as u32) == 0 {
                    return Err(std::io::Error::last_os_error());
                }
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
        let mut c = Command::new("cmd").args(["/c", "start /b ping -n 60 127.0.0.1 > nul & ping -n 60 127.0.0.1 > nul"]).stdin(Stdio::null()).stdout(Stdio::null()).unseen().spawn().unwrap();
        here.take(&c).unwrap();
        std::thread::sleep(Duration::from_secs(2));
        let started = children(c.id());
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
    }
}
