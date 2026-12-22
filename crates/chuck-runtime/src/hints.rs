//! What the computer knows about a command that failed, said along with the
//! failure: who holds the port, where the program is after all, who has
//! committed here so far. Facts only; what to do is the agent's to decide.

use regex::Regex;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::OnceLock;

fn rx(at: &'static OnceLock<Regex>, r: &str) -> &'static Regex {
    at.get_or_init(|| Regex::new(r).expect("valid regex"))
}

fn out(cmd: &str, args: &[&str], dir: &Path) -> Option<String> {
    let o = Command::new(cmd).args(args).current_dir(dir).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    Some(String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|s| !s.is_empty())
}

pub fn hint(cmd: &str, said: &str, dir: &Path) -> Option<String> {
    let end = &said[(said.len().saturating_sub(4000)..=said.len()).find(|i| said.is_char_boundary(*i)).unwrap_or(0)..];
    git_name(end, dir).or_else(|| port(cmd, end, dir)).or_else(|| missing(end, dir)).or_else(|| disk(end, dir)).or_else(|| lock(end))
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
    let p = ports(said).last().or(ports(cmd).last()).copied()?;
    let l = out("ss", &["-Hltnp", &format!("sport = :{p}")], dir)?;
    static WHO: OnceLock<Regex> = OnceLock::new();
    let Some(c) = rx(&WHO, r#"\("([^"]+)",pid=(\d+)"#).captures(&l) else {
        return Some(format!("port {p} is held by another user's program (root sees which: `sudo ss -ltnp 'sport = :{p}'`)"));
    };
    let line = std::fs::read(format!("/proc/{}/cmdline", &c[2])).map(|b| String::from_utf8_lossy(&b).replace('\0', " ").trim().to_string()).unwrap_or_default();
    let place = std::fs::read_link(format!("/proc/{}/cwd", &c[2])).map(|d| format!(", in {}", d.display())).unwrap_or_default();
    Some(format!("port {p} is held by {} (process {}{place}): {}", &c[1], &c[2], crate::exec::clip(&line, 160)))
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

fn on_path(bin: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(bin).is_file()))
}

fn disk(said: &str, dir: &Path) -> Option<String> {
    if !said.contains("No space left on device") && !said.contains("ENOSPC") {
        return None;
    }
    let t = std::env::temp_dir();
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
        git(&["commit", "-q", "--allow-empty", "-m", "x"]);
        assert!(hint("git commit", no, &d).unwrap().contains("every commit so far is by Kim <kim@localhost>"));
        // a port that is taken, by this very process
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let p = l.local_addr().unwrap().port();
        if on_path("ss") {
            let h = hint(&format!("python3 -m http.server {p}"), "OSError: [Errno 98] Address already in use", &d).unwrap();
            assert!(h.contains(&format!("port {p} is held by")) && h.contains(&std::process::id().to_string()), "{h}");
            let h = hint("npm start", &format!("Error: listen EADDRINUSE: address already in use :::{p}"), &d).unwrap();
            assert!(h.contains(&format!("port {p}")), "{h}");
        }
        assert!(hint("make", "cc: error: x.c: No such file or directory\nmake: *** [all] Error 1", &d).is_none());
        assert!(hint("cp big x", "cp: error writing 'x': No space left on device", &d).unwrap().contains("free now"));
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
