//! What the computer knows about a command that failed, said along with the
//! failure: who holds the port, where the program is after all, who has
//! committed here so far. Facts only; what to do is the agent's to decide.

use regex::Regex;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime};

fn rx(at: &'static OnceLock<Regex>, r: &str) -> &'static Regex {
    at.get_or_init(|| Regex::new(r).expect("valid regex"))
}

fn out(cmd: &str, args: &[&str], dir: &Path) -> Option<String> {
    let o = Command::new(cmd).args(args).current_dir(dir).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    Some(String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|s| !s.is_empty())
}

pub fn hint(cmd: &str, said: &str, dir: &Path) -> Option<String> {
    let end = &said[(said.len().saturating_sub(4000)..=said.len()).find(|i| said.is_char_boundary(*i)).unwrap_or(0)..];
    git_name(end, dir).or_else(|| port(cmd, end, dir)).or_else(|| missing(end, dir)).or_else(|| disk(end, dir)).or_else(|| lock(end)).or_else(|| asks_itself(cmd, end))
}

/// A program that failed almost without a word, and wrote why into a file:
/// the end of what it wrote there since it was started.
pub fn logged(cmd: &str, said: &str, dir: &Path, since: SystemTime) -> Option<String> {
    static TO: OnceLock<Regex> = OnceLock::new();
    static READ: OnceLock<Regex> = OnceLock::new();
    if said.trim().len() > 300 {
        return None;
    }
    let is_log = |p: &Path| p.file_name().is_some_and(|n| n == "nohup.out") || p.extension().is_some_and(|e| e == "log" || e == "err");
    let here = |d: &Path| std::fs::read_dir(d).into_iter().flatten().take(400).flatten().map(|e| e.path()).filter(|p| is_log(p)).collect::<Vec<_>>();
    let mut all: Vec<PathBuf> = rx(&TO, r#">{1,2}\s*["']?([\w./~-]+)"#).captures_iter(cmd).map(|c| dir.join(&c[1])).filter(|p| !p.starts_with("/dev")).collect();
    all.extend([dir.to_path_buf(), dir.join("log"), dir.join("logs")].iter().flat_map(|d| here(d)));
    // (a file's clock is a little behind)
    let since = since.checked_sub(Duration::from_millis(50))?;
    let written = |p: &PathBuf| std::fs::metadata(p).ok().filter(|m| m.is_file() && m.len() > 0)?.modified().ok().filter(|t| *t >= since);
    let (_, log) = all.into_iter().filter_map(|p| Some((written(&p)?, p))).max()?;
    let name = log.strip_prefix(dir).unwrap_or(&log).display().to_string();
    // it was read by the same command
    if rx(&READ, r"\b(?:cat|tail|less|head|grep|sed)\b").is_match(cmd) && log.file_name().is_some_and(|n| cmd.contains(&*n.to_string_lossy())) {
        return None;
    }
    let mut f = std::fs::File::open(&log).ok()?;
    let from = f.metadata().ok()?.len().saturating_sub(4000);
    f.seek(SeekFrom::Start(from)).ok()?;
    let mut b = Vec::new();
    f.take(4000).read_to_end(&mut b).ok()?;
    let text = String::from_utf8_lossy(&b);
    let lines: Vec<&str> = text.trim_end().lines().collect();
    let last = lines[lines.len().saturating_sub(12)..].iter().map(|l| crate::exec::clip(l, 300)).collect::<Vec<_>>().join("\n");
    (!last.trim().is_empty()).then(|| format!("it wrote to {name}, which ends:\n{last}"))
}

/// A script or a build that calls `sudo` by itself, where nobody was asked for the password beforehand.
fn asks_itself(cmd: &str, said: &str) -> Option<String> {
    static R: OnceLock<Regex> = OnceLock::new();
    let r = rx(&R, r"(?i)a terminal is required to (?:read the password|authenticate)|no tty present and no askpass|sudo: a password is required|\bsudo\b[^\n]*(?:command not found|: not found)");
    (r.is_match(said) && chuck_sandbox::root_word(cmd).is_none())
        .then(|| "it calls sudo by itself, and nobody was asked: put `sudo true && ` in front of the command, and the user is asked once for all of it".into())
}

fn git_name(said: &str, dir: &Path) -> Option<String> {
    if !said.contains("Please tell me who you are") && !said.contains("empty ident name") {
        return None;
    }
    let who = out("git", &["log", "--all", "-200", "--format=%an <%ae>"], dir).unwrap_or_default();
    let mut all: Vec<(&str, usize)> = Vec::new();
    for w in who.lines() {
        match all.iter_mut().find(|a| a.0 == w) { Some(a) => a.1 += 1, None => all.push((w, 1)) }
    }
    Some(match all.as_slice() {
        [] => "git doesn't know the user's name and e-mail, and nobody has committed here yet: ask for them, or commit with `git -c user.name=… -c user.email=… commit`, and say so".into(),
        [(w, _)] => format!("git doesn't know the user's name here; every commit so far is by {w}. If that is them, use it for this repository (`git config user.name …`, `git config user.email …`, no --global) and say so"),
        all => format!("git doesn't know the user's name here; the commits so far are by {}", all.iter().take(4).map(|(w, n)| format!("{w} ({n})")).collect::<Vec<_>>().join(", ")),
    })
}

fn port(cmd: &str, said: &str, dir: &Path) -> Option<String> {
    static USED: OnceLock<Regex> = OnceLock::new();
    static PORT: OnceLock<Regex> = OnceLock::new();
    if !rx(&USED, r"(?i)address already in use|EADDRINUSE|port \d+ is (already )?(in use|used|allocated)|only one usage of each socket").is_match(said) {
        return None;
    }
    let ports = |t: &str| rx(&PORT, r"(?i)(?:port[ =:]+|:|-p[ =]?|\bhttp\.server )(\d{2,5})\b").captures_iter(t).filter_map(|c| c[1].parse::<u32>().ok()).filter(|p| (80..65536).contains(p)).collect::<Vec<_>>();
    let all = listening();
    let who = |port: u32, pid: u32| {
        let (name, words) = named(pid);
        let place = place(pid).map(|d| format!(", in {}", d.display())).unwrap_or_default();
        format!("port {port} is held by {name} (process {pid}{place}): {}", crate::exec::clip(&words, 160))
    };
    let Some(p) = ports(said).last().or(ports(cmd).last()).copied() else {
        // it doesn't say which: those started from here before are the likely ones (the browser Chuck looks with
        // isn't, nor is adb's own server)
        let here = dir.canonicalize().ok()?;
        let browser = |pid: u32| { let n = named(pid).0; n.to_lowercase().contains("chrom") || n == "adb" };
        let held: Vec<String> = all.into_iter().filter_map(|(port, pid)| Some((port, pid?)))
            .filter(|(_, pid)| place(*pid).is_some_and(|d| d == here) && !browser(*pid))
            .take(4).map(|(port, pid)| who(port, pid)).collect();
        return (!held.is_empty()).then(|| held.join("\n"));
    };
    Some(match all.iter().find(|l| l.0 == p)?.1 {
        Some(pid) => who(p, pid),
        None => format!("port {p} is held by another user's program (root sees which: `{}`)", if cfg!(target_os = "macos") { format!("sudo lsof -nP -iTCP:{p} -sTCP:LISTEN") } else { format!("sudo ss -ltnp 'sport = :{p}'") }),
    })
}

/// What a program is called, and what it was started with.
#[cfg(not(target_os = "macos"))]
fn named(pid: u32) -> (String, String) {
    let read = |f: &str| std::fs::read(format!("/proc/{pid}/{f}")).map(|b| String::from_utf8_lossy(&b).replace('\0', " ").trim().to_string()).unwrap_or_default();
    (read("comm"), read("cmdline"))
}

#[cfg(target_os = "macos")]
fn named(pid: u32) -> (String, String) {
    (chuck_mac::proc(pid as i32).map(|p| p.name).unwrap_or_default(), String::from_utf8_lossy(&chuck_mac::cmdline(pid as i32).unwrap_or_default()).replace('\0', " ").trim().to_string())
}

/// The folder it is in.
fn place(pid: u32) -> Option<std::path::PathBuf> {
    #[cfg(target_os = "macos")]
    return chuck_mac::cwd(pid as i32);
    #[cfg(not(target_os = "macos"))]
    std::fs::read_link(format!("/proc/{pid}/cwd")).ok()
}

/// Every port something of this user listens on, and the process that does.
#[cfg(target_os = "macos")]
fn listening() -> Vec<(u32, Option<u32>)> {
    let said = Command::new("/usr/sbin/lsof").args(["-nP", "-iTCP", "-sTCP:LISTEN", "-Fpn"]).stdin(Stdio::null()).stderr(Stdio::null()).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default();
    // (a line for the process, "p123", and then one for each place it listens at: "n127.0.0.1:8000", "n*:8000")
    let (mut out, mut pid): (Vec<(u32, Option<u32>)>, _) = (Vec::new(), None);
    for l in said.lines() {
        match (l.strip_prefix('p'), l.strip_prefix('n').and_then(|n| n.rsplit(':').next()?.parse().ok())) {
            (Some(p), _) => pid = p.parse().ok(),
            (_, Some(port)) => match out.iter_mut().find(|o| o.0 == port) {
                Some(o) => o.1 = o.1.min(pid),
                None => out.push((port, pid)),
            },
            _ => {}
        }
    }
    out
}

/// Every port something listens on, and the process that does (one of
/// another user can't be seen), from the kernel itself.
#[cfg(not(target_os = "macos"))]
fn listening() -> Vec<(u32, Option<u32>)> {
    let mut sockets: Vec<(u32, String)> = Vec::new();
    for f in ["/proc/net/tcp", "/proc/net/tcp6"] {
        for l in std::fs::read_to_string(f).unwrap_or_default().lines().skip(1) {
            let w: Vec<&str> = l.split_whitespace().collect();
            // (0A: listening)
            if let (Some(at), Some(&"0A"), Some(inode)) = (w.get(1), w.get(3), w.get(9)) {
                if let Some(port) = at.rsplit(':').next().and_then(|h| u32::from_str_radix(h, 16).ok()) {
                    sockets.push((port, format!("socket:[{inode}]")));
                }
            }
        }
    }
    let mut out: Vec<(u32, Option<u32>)> = sockets.iter().map(|s| (s.0, None)).collect();
    for p in std::fs::read_dir("/proc").into_iter().flatten().flatten() {
        let Some(pid) = p.file_name().to_str().and_then(|n| n.parse::<u32>().ok()) else { continue };
        for fd in std::fs::read_dir(p.path().join("fd")).into_iter().flatten().flatten() {
            if let Ok(to) = std::fs::read_link(fd.path()) {
                if let Some(i) = sockets.iter().position(|s| to.as_os_str() == s.1.as_str()) {
                    // (a server's workers share its socket: the one that started them is the one to stop)
                    out[i].1 = Some(out[i].1.map_or(pid, |first| first.min(pid)));
                }
            }
        }
    }
    out
}

fn missing(said: &str, dir: &Path) -> Option<String> {
    static R: OnceLock<Regex> = OnceLock::new();
    let name = rx(&R, r"(?m)^(?:/?[\w/]*(?:bash|sh|env|sudo|timeout|nohup|xargs)): (?:line \d+: |\d+: )?(?:failed to run command )?[‘'“]?([\w.+-]+)[’'”]?: (?:command not found|not found|No such file or directory)").captures(said)?[1].to_string();
    // (Debian's and Ubuntu's own list of what is in which package)
    let helper = ["/usr/lib/command-not-found", "/usr/share/command-not-found/command-not-found"].iter().find(|p| Path::new(p).exists());
    let told = helper.and_then(|h| {
        let o = Command::new(h).args(["--no-failure-msg", "--", &name]).stdin(Stdio::null()).output().ok()?;
        let t = format!("{}{}", String::from_utf8_lossy(&o.stderr), String::from_utf8_lossy(&o.stdout));
        let l: Vec<&str> = t.lines().map(str::trim).filter(|l| l.contains(" install ")).take(4).collect();
        (!l.is_empty()).then(|| format!("{name} comes with: {}", l.join(" · ")))
    });
    let other = |have: &'static str| on_path(have).then_some(have);
    told.or_else(|| match name.as_str() {
        "python" => other("python3").map(|_| "the command here is python3".to_string()),
        "pip" | "pip3" => other("python3").map(|_| if out("python3", &["-m", "pip", "--version"], dir).is_some() { "the way to it here is `python3 -m pip`".to_string() }
            else { "python3 is here without pip: `python3 -m venv .venv` makes a place with it (Debian and Ubuntu need the package python3-venv for that)".to_string() }),
        "docker" => other("podman").map(|_| "podman is here, and takes the same commands".to_string()),
        "node" | "nodejs" => other("bun").or(other("deno")).map(|b| format!("{b} is here, which runs JavaScript too")),
        _ => None,
    })
}

pub(crate) fn on_path(bin: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(bin).is_file()))
}

fn disk(said: &str, dir: &Path) -> Option<String> {
    if !said.contains("No space left on device") && !said.contains("ENOSPC") {
        return None;
    }
    let t = std::env::temp_dir();
    // (a Mac's `df` has columns of its own: disk, size, used, free, %, files, free files, %, place)
    #[cfg(target_os = "macos")]
    let df = out("/bin/df", &["-h", "-i", &dir.display().to_string(), &t.display().to_string()], dir)?.lines().map(|l| {
        let w: Vec<&str> = l.split_whitespace().collect();
        let at = |i: usize| w.get(i).copied().unwrap_or("");
        format!("{} {} {} {}", w.get(8..).unwrap_or_default().join(" "), at(3), at(4), at(6))
    }).collect::<Vec<_>>().join("\n");
    #[cfg(not(target_os = "macos"))]
    let df = out("df", &["-h", "--output=target,avail,pcent,iavail", &dir.display().to_string(), &t.display().to_string()], dir)?;
    let mut l: Vec<&str> = df.lines().skip(1).map(str::trim).collect();
    l.dedup();
    Some(format!("free now (place, free, used, files that still fit): {}", l.iter().map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join("; ")))
}

fn lock(said: &str) -> Option<String> {
    (said.contains("Could not get lock /var/lib/dpkg") || said.contains("Could not get lock /var/lib/apt") || said.contains("Unable to acquire the dpkg frontend lock"))
        .then(|| "another installer is at work, usually the system's own updates: `sudo apt-get -o DPkg::Lock::Timeout=300 …` waits until it is done; ending it can leave packages half installed".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_comes_with_what_is_known_about_it() {
        let d = std::env::temp_dir().join(format!("chuck-hints-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let git = |a: &[&str]| assert!(Command::new("git").args(["-c", "user.name=Kim", "-c", "user.email=kim@localhost"]).args(a).current_dir(&d).output().unwrap().status.success());
        git(&["init", "-q"]);
        let no = "Author identity unknown\n\n*** Please tell me who you are.\n\nRun\n";
        assert!(hint("git commit", no, &d).unwrap().contains("nobody has committed here"));
        for said in ["sudo: a terminal is required to read the password; either use the -S option", "sudo: no tty present and no askpass program specified", "./i.sh: 3: sudo: not found", "sudo-rs: A terminal is required to authenticate"] {
            assert!(hint("sh i.sh", said, &d).unwrap().contains("`sudo true && `"), "{said}");
            assert!(hint("sudo sh i.sh", said, &d).is_none_or(|h| !h.contains("sudo true")), "{said}");
        }
        git(&["commit", "-q", "--allow-empty", "-m", "x"]);
        assert!(hint("git commit", no, &d).unwrap().contains("every commit so far is by Kim <kim@localhost>"));
        // a port that is taken, by this very process
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let p = l.local_addr().unwrap().port();
        let taken = "OSError: [Errno 98] Address already in use";
        let h = hint(&format!("python3 -m http.server {p}"), taken, &d).unwrap();
        assert!(h.contains(&format!("port {p} is held by")) && h.contains(&std::process::id().to_string()), "{h}");
        let h = hint("npm start", &format!("Error: listen EADDRINUSE: address already in use :::{p}"), &d).unwrap();
        assert!(h.contains(&format!("port {p}")), "{h}");
        // it doesn't say which port: the one held by what was started from the same folder
        assert!(hint("./start.sh", taken, &d).is_none());
        let mut server = std::process::Command::new("python3").args(["-c", "import socket\ns = socket.create_server(('127.0.0.1', 0))\nprint(s.getsockname()[1], flush=True)\ninput()"])
            .current_dir(&d).stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
        let mut its = String::new();
        std::io::BufRead::read_line(&mut std::io::BufReader::new(server.stdout.take().unwrap()), &mut its).unwrap();
        let h = hint("./start.sh", taken, &d);
        let _ = server.kill();
        let _ = server.wait();
        assert!(h.as_ref().is_some_and(|h| h.contains(&format!("port {} is held by", its.trim())) && h.contains(&format!("process {}", server.id()))), "{h:?}");
        assert!(hint("make", "cc: error: x.c: No such file or directory\nmake: *** [all] Error 1", &d).is_none());
        assert!(hint("cp big x", "cp: error writing 'x': No space left on device", &d).unwrap().contains("free now"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_silent_failure_brings_its_log() {
        let d = std::env::temp_dir().join(format!("chuck-logged-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("old.log"), "yesterday\n").unwrap();
        std::thread::sleep(Duration::from_millis(120));
        let t = SystemTime::now();
        assert!(logged("./start.sh", "", &d, t).is_none(), "nothing was written");
        std::fs::write(d.join("app.log"), "starting\nno such column: message\n").unwrap();
        assert_eq!(logged("./start.sh", "exit 1", &d, t).unwrap(), "it wrote to app.log, which ends:\nstarting\nno such column: message");
        assert!(logged("make; tail -5 app.log", "", &d, t).is_none(), "it was read already");
        assert!(logged("./start.sh", &"x".repeat(400), &d, t).is_none(), "it said enough itself");
        std::fs::write(d.join("out.txt"), "boom\n").unwrap();
        assert!(logged("./run > out.txt 2>&1", "", &d, t).unwrap().contains("boom"));
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn the_name_of_what_is_missing() {
        for (s, there) in [("bash: line 1: python: command not found", true), ("sh: 1: python: not found", true), ("sudo: python: command not found", true),
            ("env: ‘python’: No such file or directory", true), ("ls: cannot access 'python': No such file or directory", false)] {
            let h = missing(s, Path::new("/"));
            assert!(h.is_some() == there || !on_path("python3"), "{s}: {h:?}");
        }
    }
}
