//! What Linux says in `/proc`, asked of macOS. Only the Mac's Chuck has this in it: nothing of it is compiled for Linux.
#![cfg(target_os = "macos")]

mod cf;
pub mod audio;
pub mod desk;

pub use desk::font;

use std::ffi::CStr;
use std::path::PathBuf;

/// The number of every program there is.
pub fn pids() -> Vec<i32> {
    // SAFETY: asked first how many there are, then for as many (and some more, should there be new ones)
    unsafe {
        let n = libc::proc_listallpids(std::ptr::null_mut(), 0);
        let mut all = vec![0i32; n.max(0) as usize + 64];
        let n = libc::proc_listallpids(all.as_mut_ptr().cast(), (all.len() * size_of::<i32>()) as i32);
        all.truncate(n.max(0) as usize);
        all.retain(|p| *p > 0);
        all
    }
}

fn about(pid: i32) -> Option<libc::proc_bsdinfo> {
    // SAFETY: a struct of our own is filled in, and only used when all of it was
    unsafe {
        let mut i: libc::proc_bsdinfo = std::mem::zeroed();
        let size = size_of::<libc::proc_bsdinfo>() as i32;
        (libc::proc_pidinfo(pid, libc::PROC_PIDTBSDINFO, 0, (&raw mut i).cast(), size) == size).then_some(i)
    }
}

/// When it began: another program that gets the same number later has another one.
pub fn began(pid: i32) -> Option<u64> {
    about(pid).map(|i| i.pbi_start_tvsec * 1_000_000 + i.pbi_start_tvusec)
}

/// What a program has taken: of the processors (nanoseconds), of the memory (bytes), and how many threads and open files it has.
#[allow(deprecated)]
pub fn taken(pid: i32) -> Option<(u64, u64, u32, u32)> {
    // SAFETY: as in `about`; the clock's fraction is asked for once more each time, which costs nothing
    unsafe {
        let mut i: libc::proc_taskinfo = std::mem::zeroed();
        let size = size_of::<libc::proc_taskinfo>() as i32;
        if libc::proc_pidinfo(pid, libc::PROC_PIDTASKINFO, 0, (&raw mut i).cast(), size) != size { return None }
        let mut t = libc::mach_timebase_info { numer: 1, denom: 1 };
        libc::mach_timebase_info(&mut t);
        let files = about(pid).map_or(0, |b| b.pbi_nfiles);
        Some(((i.pti_total_user + i.pti_total_system) * u64::from(t.numer) / u64::from(t.denom.max(1)), i.pti_resident_size, i.pti_threadnum.max(0) as u32, files))
    }
}

/// Is there such a program, whoever's it is?
pub fn alive(pid: i32) -> bool {
    // SAFETY: signal 0 only asks
    pid > 0 && (unsafe { libc::kill(pid, 0) } == 0 || std::io::Error::last_os_error().raw_os_error() == Some(libc::EPERM))
}

pub struct Proc {
    pub parent: i32,
    pub session: i32,
    pub name: String,
    pub root: bool,
    /// Over, and not yet fetched by who started it.
    pub over: bool,
}

pub fn proc(pid: i32) -> Option<Proc> {
    let i = about(pid)?;
    // SAFETY: the name ends with a 0, or the struct has zeroes behind it
    let name = unsafe { CStr::from_ptr(i.pbi_comm.as_ptr()) }.to_string_lossy().into_owned();
    // SAFETY: only asks
    Some(Proc { parent: i.pbi_ppid as i32, session: unsafe { libc::getsid(pid) }, name, root: i.pbi_uid == 0, over: i.pbi_status == 5 })
}

/// What it was started with: its words, and its environment (`A=b`, each ended by a 0). macOS keeps the environment of its
/// own programs to itself.
fn started_with(pid: i32) -> Option<(Vec<u8>, Vec<u8>)> {
    let mut b = vec![0u8; 1 << 20];
    let mut n = b.len();
    let mut what = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid];
    // SAFETY: `n` says how much room there is, and then how much was written
    if unsafe { libc::sysctl(what.as_mut_ptr(), 3, b.as_mut_ptr().cast(), &mut n, std::ptr::null_mut(), 0) } != 0 || n < 4 {
        return None;
    }
    b.truncate(n);
    // (how many words, the program's file, zeroes, the words, the environment)
    let words = i32::from_ne_bytes(b[..4].try_into().ok()?).max(0) as usize;
    let rest = &b[4..];
    let mut at = rest.iter().position(|c| *c == 0)?;
    at += rest[at..].iter().position(|c| *c != 0)?;
    let from = at;
    for _ in 0..words {
        at += rest[at..].iter().position(|c| *c == 0)? + 1;
    }
    Some((rest[from..at].to_vec(), rest[at..].to_vec()))
}

pub fn environ(pid: i32) -> Option<Vec<u8>> {
    started_with(pid).map(|w| w.1)
}

pub fn cmdline(pid: i32) -> Option<Vec<u8>> {
    started_with(pid).map(|w| w.0)
}

/// The folder it is in.
pub fn cwd(pid: i32) -> Option<PathBuf> {
    // SAFETY: as in `about`; the path in it ends with a 0
    unsafe {
        let mut i: libc::proc_vnodepathinfo = std::mem::zeroed();
        let size = size_of::<libc::proc_vnodepathinfo>() as i32;
        (libc::proc_pidinfo(pid, libc::PROC_PIDVNODEPATHINFO, 0, (&raw mut i).cast(), size) == size)
            .then(|| CStr::from_ptr(i.pvi_cdir.vip_path.as_ptr().cast()).to_string_lossy().into_owned())
    }.filter(|p| !p.is_empty()).map(PathBuf::from)
}

fn asked(name: &CStr) -> Option<Vec<u8>> {
    let (mut b, mut n) = (vec![0u8; 1024], 1024);
    // SAFETY: as in `started_with`
    (unsafe { libc::sysctlbyname(name.as_ptr(), b.as_mut_ptr().cast(), &mut n, std::ptr::null_mut(), 0) } == 0).then(|| { b.truncate(n); b })
}

fn words(name: &CStr) -> String {
    asked(name).map(|b| String::from_utf8_lossy(&b).trim_end_matches('\0').to_string()).unwrap_or_default()
}

/// How full the memory is (0 to 1), and how much of it is free.
pub fn memory() -> Option<(f64, u64)> {
    let b = asked(c"hw.memsize")?;
    let all = u64::from_ne_bytes(b.get(..8)?.try_into().ok()?);
    // SAFETY: a struct of our own is filled in; `n` says how long it is
    #[allow(deprecated)]
    let v = unsafe {
        let mut v: libc::vm_statistics64 = std::mem::zeroed();
        let mut n = (size_of::<libc::vm_statistics64>() / size_of::<libc::integer_t>()) as u32;
        if libc::host_statistics64(libc::mach_host_self(), libc::HOST_VM_INFO64, (&raw mut v).cast(), &mut n) != 0 { return None }
        v
    };
    // (as Activity Monitor counts it: what programs hold, what the system can't give away, and what is squeezed together)
    let page = unsafe { libc::sysconf(libc::_SC_PAGESIZE) } as u64;
    let used = (u64::from(v.internal_page_count).saturating_sub(u64::from(v.purgeable_count)) + u64::from(v.wire_count) + u64::from(v.compressor_page_count)) * page;
    (all > 0).then(|| ((used as f64 / all as f64).min(1.0), all.saturating_sub(used)))
}

/// How charged (0 to 1), and whether it is plugged in. (Asked once a minute.)
pub fn battery() -> Option<(f64, bool)> {
    type Known = Option<(std::time::Instant, Option<(f64, bool)>)>;
    static KNOWN: std::sync::Mutex<Known> = std::sync::Mutex::new(None);
    let mut k = KNOWN.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((t, b)) = *k { if t.elapsed().as_secs() < 60 { return b } }
    let said = std::process::Command::new("/usr/bin/pmset").args(["-g", "batt"]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    let b = charged(&said);
    *k = Some((std::time::Instant::now(), b));
    b
}

fn charged(said: &str) -> Option<(f64, bool)> {
    let at = said.find('%')?;
    let from = said[..at].rfind(|c: char| !c.is_ascii_digit()).map_or(0, |i| i + 1);
    Some((said[from..at].parse::<f64>().ok()? / 100.0, said.contains("'AC Power'")))
}

/// Another one after each start of the computer.
pub fn boot() -> String {
    words(c"kern.bootsessionuuid")
}

pub fn hostname() -> String {
    words(c"kern.hostname")
}

/// "15.3"
pub fn version() -> String {
    words(c"kern.osproductversion")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_signs() {
        let (full, free) = memory().unwrap();
        assert!(full > 0.02 && full <= 1.0 && free > 0, "{full} {free}");
        assert_eq!(charged("Now drawing from 'Battery Power'\n -InternalBattery-0 (id=1)\t87%; discharging; 4:12 remaining"), Some((0.87, false)));
        assert_eq!(charged("Now drawing from 'AC Power'\n"), None);
    }

    #[test]
    fn it_knows_a_program_it_started() {
        let me = std::process::id() as i32;
        let mut c = std::process::Command::new(std::env::current_exe().unwrap()).env("CHUCK_MAC", "yes").current_dir("/usr").args(["--ignored", "--exact", "tests::sleeps"]).stdout(std::process::Stdio::null()).spawn().unwrap();
        let pid = c.id() as i32;
        std::thread::sleep(std::time::Duration::from_millis(500));
        assert!(pids().contains(&pid) && alive(pid) && alive(1) && began(pid) >= began(me));
        let p = proc(pid).unwrap();
        assert!(p.parent == me && !p.over && !p.name.is_empty(), "{}", p.name);
        assert!(environ(pid).unwrap().split(|b| *b == 0).any(|v| v == b"CHUCK_MAC=yes"));
        assert!(String::from_utf8_lossy(&cmdline(pid).unwrap()).contains("tests::sleeps"));
        assert_eq!(cwd(pid).unwrap(), std::path::Path::new("/usr"));
        c.kill().unwrap();
        c.wait().unwrap();
        assert!(!alive(pid) && began(pid).is_none());
        assert!(boot().len() > 8 && !hostname().is_empty() && version().contains('.'), "{} {} {}", boot(), hostname(), version());
    }

    #[test]
    #[ignore]
    fn sleeps() {
        std::thread::sleep(std::time::Duration::from_secs(20));
    }
}
