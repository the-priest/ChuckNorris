//! What a program is doing, from the outside: its processes, what they take, and whether that grows. Looked at twice a
//! second while it runs; and, when it hangs or has crashed, where it was.

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How it was at one moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Moment {
    /// Seconds since it was started.
    pub t: f64,
    /// Of one processor, in percent.
    pub cpu: f64,
    /// Megabytes of its own.
    pub memory: f64,
    pub threads: u32,
    pub files: u32,
    /// Of the graphics card's memory, megabytes; and of its time, percent (where the driver tells).
    pub card_memory: f64,
    pub card: f64,
}

#[derive(Default)]
struct Seen {
    all: Vec<Moment>,
    pids: Vec<u32>,
    ticks: HashMap<u32, u64>,
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    card_ns: HashMap<u32, u64>,
}

pub struct Probe {
    seen: Arc<Mutex<Seen>>,
    stop: Arc<AtomicBool>,
}

/// A process and all it started.
pub fn family(root: u32) -> Vec<u32> {
    let mut of: HashMap<u32, Vec<u32>> = HashMap::new();
    #[cfg(target_os = "macos")]
    for pid in chuck_mac::pids() {
        if let Some(p) = chuck_mac::proc(pid) { of.entry(p.parent as u32).or_default().push(pid as u32) }
    }
    #[cfg(not(target_os = "macos"))]
    for e in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Some(pid) = e.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else { continue };
        if let Some(p) = stat(pid).and_then(|s| s.get(1)?.parse::<u32>().ok()) {
            of.entry(p).or_default().push(pid);
        }
    }
    let (mut out, mut i) = (vec![root], 0);
    while i < out.len() && out.len() < 400 {
        out.extend(of.get(&out[i]).into_iter().flatten().copied().collect::<Vec<_>>());
        i += 1;
    }
    #[cfg(target_os = "macos")]
    out.retain(|p| chuck_mac::alive(*p as i32));
    #[cfg(not(target_os = "macos"))]
    out.retain(|p| std::path::Path::new(&format!("/proc/{p}")).exists());
    out
}

/// The fields of /proc/pid/stat after the name: state, parent, …
#[cfg(not(target_os = "macos"))]
fn stat(pid: u32) -> Option<Vec<String>> {
    let s = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    Some(s.rsplit_once(") ")?.1.split(' ').map(String::from).collect())
}

#[cfg(target_os = "macos")]
pub fn name(pid: u32) -> String {
    chuck_mac::proc(pid as i32).map(|p| p.name).unwrap_or_default()
}

#[cfg(not(target_os = "macos"))]
pub fn name(pid: u32) -> String {
    std::fs::read_to_string(format!("/proc/{pid}/comm")).unwrap_or_default().trim().to_string()
}

/// (a shell that only started it is not it)
fn a_shell(pid: u32) -> bool {
    matches!(name(pid).as_str(), "sh" | "bash" | "dash" | "zsh" | "timeout" | "env" | "strace" | "bwrap" | "sudo")
}

/// Has it crashed, and is only there until that is written down?
pub fn dying(pid: u32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/status")).is_ok_and(|s| on_its_way_out(&s))
}

/// Its memory is being written down.
fn on_its_way_out(status: &str) -> bool {
    status.lines().any(|l| l.strip_prefix("CoreDumping:").is_some_and(|v| v.trim() == "1"))
}

/// Every process whose surroundings hold this mark, whoever started it by now.
#[cfg(target_os = "macos")]
pub fn marked(mark: &str) -> Vec<u32> {
    let want = format!("CHUCK_TRY={mark}").into_bytes();
    chuck_mac::pids().into_iter().filter(|p| chuck_mac::environ(*p).is_some_and(|b| b.split(|c| *c == 0).any(|v| v == want))).map(|p| p as u32).collect()
}

/// Every process whose surroundings hold this mark, whoever started it by now.
#[cfg(not(target_os = "macos"))]
pub fn marked(mark: &str) -> Vec<u32> {
    let want = format!("CHUCK_TRY={mark}").into_bytes();
    std::fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|e| e.file_name().to_str()?.parse::<u32>().ok())
        .filter(|p| std::fs::read(format!("/proc/{p}/environ")).is_ok_and(|b| b.split(|c| *c == 0).any(|v| v == want))).collect()
}

impl Probe {
    /// A process and all it started.
    pub fn on(root: u32, began: Instant) -> Probe {
        Probe::with(move || family(root), began)
    }

    /// All that carry this mark (`CHUCK_TRY` in their surroundings).
    pub fn marked(mark: String, began: Instant) -> Probe {
        Probe::with(move || marked(&mark), began)
    }

    fn with(who: impl Fn() -> Vec<u32> + Send + 'static, began: Instant) -> Probe {
        let (seen, stop) = (Arc::new(Mutex::new(Seen::default())), Arc::new(AtomicBool::new(false)));
        let (s2, e2) = (seen.clone(), stop.clone());
        let _ = std::thread::Builder::new().name("chuck-probe".into()).spawn(move || {
            let mut last = Instant::now();
            while !e2.load(Ordering::Relaxed) {
                let pids: Vec<u32> = who().into_iter().filter(|p| !a_shell(*p)).collect();
                let secs = last.elapsed().as_secs_f64().max(0.001);
                last = Instant::now();
                let mut s = s2.lock().unwrap_or_else(|e| e.into_inner());
                let m = look(&pids, &mut s, secs, began);
                if !pids.is_empty() {
                    s.pids = pids;
                    s.all.push(m);
                    if s.all.len() > 20_000 {
                        s.all = s.all.iter().step_by(2).copied().collect();
                    }
                }
                drop(s);
                for _ in 0..10 {
                    if e2.load(Ordering::Relaxed) { return }
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
        });
        Probe { seen, stop }
    }

    pub fn moments(&self) -> Vec<Moment> {
        self.seen.lock().unwrap_or_else(|e| e.into_inner()).all.clone()
    }

    pub fn pids(&self) -> Vec<u32> {
        self.seen.lock().unwrap_or_else(|e| e.into_inner()).pids.clone()
    }

    /// It has crashed and is on its way out: the system writes down what was in its memory, which takes seconds for a large
    /// one. Whatever is done to it now reaches nobody.
    pub fn dying(&self) -> bool {
        self.pids().iter().any(|p| dying(*p))
    }

    /// The one of them that does the work.
    #[cfg(target_os = "macos")]
    pub fn main(&self) -> Option<u32> {
        self.pids().into_iter().filter(|p| chuck_mac::proc(*p as i32).is_some_and(|p| !p.over)).max_by_key(|p| chuck_mac::taken(*p as i32).map_or(0, |t| t.1))
    }

    /// The one of them that does the work.
    #[cfg(not(target_os = "macos"))]
    pub fn main(&self) -> Option<u32> {
        self.pids().into_iter().filter(|p| stat(*p).is_some_and(|s| s.first().is_none_or(|s| s != "Z"))).max_by_key(|p| stat(*p).and_then(|s| s.get(21)?.parse::<u64>().ok()).unwrap_or(0))
    }
}

impl Drop for Probe {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

#[cfg(target_os = "macos")]
fn look(pids: &[u32], s: &mut Seen, secs: f64, began: Instant) -> Moment {
    let mut m = Moment { t: began.elapsed().as_secs_f64(), ..Default::default() };
    let first = s.ticks.is_empty();
    for p in pids {
        let Some((ns, memory, threads, files)) = chuck_mac::taken(*p as i32) else { continue };
        let had = s.ticks.insert(*p, ns);
        if !first { m.cpu += ns.saturating_sub(had.unwrap_or(0)) as f64 / 1e9 / secs * 100.0 }
        m.memory += memory as f64 / 1_048_576.0;
        m.threads += threads;
        m.files += files;
    }
    m
}

#[cfg(not(target_os = "macos"))]
fn look(pids: &[u32], s: &mut Seen, secs: f64, began: Instant) -> Moment {
    // SAFETY: asks for two constants.
    let (tick, page) = unsafe { (libc::sysconf(libc::_SC_CLK_TCK).max(1) as f64, libc::sysconf(libc::_SC_PAGESIZE).max(1) as f64) };
    let mut m = Moment { t: began.elapsed().as_secs_f64(), ..Default::default() };
    let first = s.ticks.is_empty();
    for p in pids {
        let Some(f) = stat(*p) else { continue };
        let n = |i: usize| f.get(i).and_then(|x| x.parse::<u64>().ok()).unwrap_or(0);
        let ticks = n(11) + n(12);
        let had = s.ticks.insert(*p, ticks);
        if !first {
            m.cpu += ticks.saturating_sub(had.unwrap_or(0)) as f64 / tick / secs * 100.0;
        }
        // (its own: what it shares with others isn't taken by it)
        let statm = std::fs::read_to_string(format!("/proc/{p}/statm")).unwrap_or_default();
        let v: Vec<f64> = statm.split(' ').filter_map(|x| x.trim().parse().ok()).collect();
        m.memory += (v.get(1).unwrap_or(&0.0) - v.get(2).unwrap_or(&0.0)).max(0.0) * page / 1_048_576.0;
        m.threads += n(17) as u32;
        let mut cards = std::collections::HashSet::new();
        for fd in std::fs::read_dir(format!("/proc/{p}/fd")).into_iter().flatten().flatten() {
            m.files += 1;
            if std::fs::read_link(fd.path()).is_ok_and(|l| l.starts_with("/dev/dri")) {
                let i = std::fs::read_to_string(format!("/proc/{p}/fdinfo/{}", fd.file_name().to_string_lossy())).unwrap_or_default();
                let val = |k: &str| i.lines().find_map(|l| l.strip_prefix(k)).and_then(|v| v.trim_start_matches(':').split_whitespace().next()?.parse::<u64>().ok());
                // (the same client through two files is one)
                if cards.insert(val("drm-client-id")) {
                    m.card_memory += val("drm-memory-vram").or(val("drm-total-vram0")).or(val("drm-resident-vram")).unwrap_or(0) as f64 / 1024.0;
                    let ns = val("drm-engine-gfx").or(val("drm-engine-render")).unwrap_or(0);
                    let had = s.card_ns.insert(*p, ns);
                    if let Some(had) = had { m.card += ns.saturating_sub(had) as f64 / 1e9 / secs * 100.0 }
                }
            }
        }
    }
    m
}

/// Does it take more and more? Megabytes a minute, when it climbs all the way (what a program takes as it starts isn't meant).
pub fn leak(all: &[Moment]) -> Option<f64> {
    let end = all.last()?.t;
    // (the last two minutes at most, and nothing of the first seconds)
    let v: Vec<&Moment> = all.iter().filter(|m| m.t > 5.0 && m.t > end - 120.0).collect();
    if v.len() < 18 || end - v[0].t < 8.0 {
        return None;
    }
    let part = v.len() / 6;
    let least: Vec<f64> = v.chunks(part.max(1)).take(6).map(|c| c.iter().map(|m| m.memory).fold(f64::MAX, f64::min)).collect();
    let climbs = least.windows(2).all(|w| w[1] > w[0] + 0.05);
    let rate = (least[least.len() - 1] - least[0]) / ((end - v[0].t) * (least.len() - 1) as f64 / least.len() as f64) * 60.0;
    (climbs && rate > 3.0).then_some(rate)
}

fn said(program: &str, args: &[&str], secs: u64) -> Option<String> {
    let t = secs.to_string();
    let mut all = vec!["-k", "1", t.as_str(), program];
    all.extend(args);
    let o = Command::new("timeout").args(all).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    Some(String::from_utf8_lossy(&o.stdout).into_owned()).filter(|s| !s.trim().is_empty())
}

/// What gdb says of many threads: those that do something first, then the first one of all; those that only wait, by name.
fn busy_first(gdb: &str) -> String {
    let mut all: Vec<Vec<String>> = Vec::new();
    for l in gdb.lines() {
        if l.starts_with("Thread ") {
            all.push(vec![l.trim_end_matches(':').to_string()]);
        } else if let Some(t) = all.last_mut().filter(|_| l.starts_with('#')) {
            // (what was handed over is long, and seldom says anything)
            let short = match (l.find(" ("), l.rfind(") ")) { (Some(a), Some(b)) if b > a + 60 => format!("{} (…{}", &l[..a], &l[b..]), _ => l.to_string() };
            t.push(short.replace("0x0000", "0x"));
        }
    }
    const WAITS: &[&str] = &["futex", "pthread_cond", "poll", "epoll", "nanosleep", "select", "accept", "sigwait", "sem_wait", "recvmsg", "__read", "clock_nanosleep", "io_getevents"];
    let waits = |t: &[String]| t.iter().skip(1).take(4).any(|l| WAITS.iter().any(|w| l.contains(w)));
    let name = |t: &[String]| t[0].split('"').nth(1).unwrap_or("?").to_string();
    let first = |t: &[String]| t[0].starts_with("Thread 1 ");
    let (busy, idle): (Vec<_>, Vec<_>) = all.into_iter().partition(|t| !waits(t));
    let (main, rest): (Vec<_>, Vec<_>) = idle.into_iter().partition(|t| first(t));
    let mut out: Vec<String> = busy.iter().take(6).map(|t| format!("WORKS: {}", t.join("\n"))).collect();
    out.extend(main.iter().map(|t| format!("WAITS (the main one): {}", t.join("\n"))));
    if !rest.is_empty() {
        let mut names: Vec<(String, usize)> = Vec::new();
        for t in &rest {
            let n = name(t).trim_end_matches(|c: char| c.is_ascii_digit() || c == '-').to_string();
            match names.iter_mut().find(|x| x.0 == n) { Some(x) => x.1 += 1, None => names.push((n, 1)) }
        }
        out.push(format!("{} more only wait: {}", rest.len(), names.iter().map(|(n, c)| if *c > 1 { format!("{n} ×{c}") } else { n.clone() }).collect::<Vec<_>>().join(", ")));
    }
    out.join("\n")
}

/// Where every thread of it is now. For a program that hangs: why.
pub fn stacks(pid: u32) -> String {
    let p = pid.to_string();
    #[cfg(target_os = "macos")]
    if let Some(t) = Command::new("/usr/bin/sample").args([p.as_str(), "1", "-mayDie"]).stdin(Stdio::null()).stderr(Stdio::null()).output().ok().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).filter(|t| t.contains("Call graph")) {
        return t.split("Call graph:").nth(1).unwrap_or(&t).lines().take(70).collect::<Vec<_>>().join("\n");
    }
    let exe = std::fs::read_link(format!("/proc/{pid}/exe")).unwrap_or_default().display().to_string();
    let mut out = Vec::new();
    if exe.contains("python") {
        if let Some(t) = said("py-spy", &["dump", "--pid", &p], 8) { return t }
    }
    if let Some(t) = said("gdb", &["-p", &p, "-batch", "-nx", "-ex", "set pagination off", "-ex", "thread apply all bt 14"], 20) {
        let t = busy_first(&t);
        if !t.is_empty() { return t }
    }
    if let Some(t) = said("eu-stack", &["-p", &p], 10) { return t }
    // what the system itself knows: what each thread waits for
    for t in std::fs::read_dir(format!("/proc/{pid}/task")).into_iter().flatten().flatten().take(40) {
        let read = |f: &str| std::fs::read_to_string(t.path().join(f)).unwrap_or_default().trim().to_string();
        let state = read("status").lines().find_map(|l| l.strip_prefix("State:")).unwrap_or("").trim().to_string();
        let (w, call) = (read("wchan"), read("syscall"));
        out.push(format!("{} {}: {state}{}{}", t.file_name().to_string_lossy(), read("comm"), if w.is_empty() || w == "0" { String::new() } else { format!(", waits in {w}") }, if call.starts_with("running") { ", computing" } else { "" }));
    }
    out.push("(with gdb installed, the functions would be named)".into());
    out.join("\n")
}

/// The record the system kept of a crash: where it happened.
pub fn crash(pid: u32) -> Option<String> {
    if !crate::screen::here("coredumpctl") {
        return None;
    }
    // (it is written a moment after the program is gone)
    for _ in 0..12 {
        if let Some(t) = said("coredumpctl", &["info", "--no-pager", &pid.to_string()], 8) {
            if let Some(i) = t.find("Stack trace of thread") {
                return Some(t[i..].lines().take(26).map(str::trim_end).collect::<Vec<_>>().join("\n"));
            }
        }
        std::thread::sleep(Duration::from_millis(400));
    }
    None
}

/// Files it is writing to that tell something, and where it listens.
pub fn logs(pids: &[u32]) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = pids.iter().flat_map(|p| std::fs::read_dir(format!("/proc/{p}/fd")).into_iter().flatten().flatten().filter_map(|f| {
        let to = std::fs::read_link(f.path()).ok()?;
        let n = to.file_name()?.to_string_lossy().to_lowercase();
        let writes = std::fs::read_to_string(f.path().to_string_lossy().replace("/fd/", "/fdinfo/")).ok()?.lines().find_map(|l| l.strip_prefix("flags:")).and_then(|v| u32::from_str_radix(v.trim(), 8).ok()).is_some_and(|f| f & 3 != 0);
        (writes && to.is_file() && (n.ends_with(".log") || n.contains("log") && n.ends_with(".txt") || n == "output_log.txt")).then_some(to)
    })).collect();
    out.sort();
    out.dedup();
    out
}

/// Is anything heard of it? (By the sound server; None: nobody to ask.)
pub fn heard(pids: &[u32]) -> Option<bool> {
    let t = said("pactl", &["list", "sink-inputs"], 3)?;
    Some(t.split("Sink Input #").skip(1).any(|s| pids.iter().any(|p| s.contains(&format!("application.process.id = \"{p}\""))) && s.contains("Corked: no")))
}

/// "SIGSEGV: it reached into memory that isn't its own"
pub fn ended(exit: i32) -> String {
    let sig = if exit > 128 && exit < 160 { exit - 128 } else if exit < 0 { -exit } else { 0 };
    match sig {
        0 if exit == 0 => "it ended by itself, without an error".into(),
        0 => format!("it ended with {exit}"),
        4 => "it crashed (SIGILL: an instruction this processor doesn't have)".into(),
        5 => "it crashed (SIGTRAP)".into(),
        6 => "it crashed (SIGABRT: it gave up itself: a failed assertion, an uncaught exception, damaged memory)".into(),
        7 => "it crashed (SIGBUS)".into(),
        8 => "it crashed (SIGFPE: a division by zero, most often)".into(),
        9 => "it was killed (SIGKILL: out of memory, or somebody did it)".into(),
        11 => "it crashed (SIGSEGV: it reached into memory that isn't its own)".into(),
        15 => "it was ended (SIGTERM)".into(),
        n => format!("it was ended by signal {n}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_thread_that_works_stands_first() {
        let t = "Thread 3 (Thread 0x7f (LWP 9) \"pool-1\"):\n#0  __futex_abstimed_wait_common64 (private=0) at x.c:57\n#1  start_thread ()\n\nThread 2 (LWP 8) \"pool-2\"):\n#0  0x1 in poll () from libc\n\n\
            Thread 1 (LWP 7) \"game\"):\n#0  0x00000000031f8e8f in step (a_very_long_argument_list=0x26163ab8, another_one=0x26163ab8, and_more=12) at main.c:40\n#1  main () at main.c:9\n";
        assert_eq!(busy_first(t), "WORKS: Thread 1 (LWP 7) \"game\")\n#0  0x0000031f8e8f in step (…) at main.c:40\n#1  main () at main.c:9\n2 more only wait: pool ×2");
        assert_eq!(busy_first("nothing"), "");
    }

    #[test]
    fn one_that_is_written_down_is_as_good_as_gone() {
        assert!(on_its_way_out("Name:\tgame\nState:\tD (disk sleep)\nCoreDumping:\t1\n") && !on_its_way_out("Name:\tgame\nState:\tS (sleeping)\nCoreDumping:\t0\n"));
    }

    #[test]
    fn what_a_program_takes_is_seen() {
        let mut c = Command::new("sh").args(["-c", "python3 -c 'import time\nt=time.time()+25\na=[]\nwhile time.time()<t:\n a.append(bytes([120])*200000+bytes([len(a)%256])); sum(range(9000)); time.sleep(0.002)' ; true"]).spawn().unwrap();
        let p = Probe::on(c.id(), Instant::now());
        let t0 = Instant::now();
        while t0.elapsed() < Duration::from_secs(20) && (p.moments().len() < 4 || p.moments().last().is_none_or(|m| m.memory < 40.0)) { std::thread::sleep(Duration::from_millis(50)); }
        let (all, main) = (p.moments(), p.main());
        assert!(all.len() >= 3 && all.last().unwrap().memory > 30.0 && all.iter().any(|m| m.cpu > 0.5) && all.last().unwrap().threads >= 1, "{all:?}");
        assert!(main.is_some_and(|m| name(m).to_lowercase().starts_with("python")), "{main:?} {:?}", main.map(name));
        assert!(!stacks(main.unwrap()).is_empty());
        let _ = c.kill();
        let _ = c.wait();
    }

    #[test]
    fn a_leak_climbs_all_the_way() {
        let at = |f: &dyn Fn(f64) -> f64| (0..120).map(|i| Moment { t: f64::from(i) / 2.0, memory: f(f64::from(i) / 2.0), ..Default::default() }).collect::<Vec<_>>();
        assert!(leak(&at(&|t| 100.0 + t)).is_some_and(|r| (r - 60.0).abs() < 8.0), "{:?}", leak(&at(&|t| 100.0 + t)));
        assert_eq!(leak(&at(&|_| 300.0)), None);
        assert_eq!(leak(&at(&|t| if t < 8.0 { t * 40.0 } else { 320.0 + (t * 3.0).sin() * 5.0 })), None, "it started, and goes up and down since");
        assert_eq!(leak(&at(&|t| 100.0 + t)[..10]), None);
    }

    #[test]
    fn an_end_is_told_in_words() {
        assert!(ended(139).contains("SIGSEGV") && ended(134).contains("assertion") && ended(0).contains("without an error") && ended(3).contains("with 3") && ended(-11).contains("SIGSEGV"));
    }
}
