//! Running a command on a device, whatever it is, and copying files to and
//! from it. Every command travels encoded, so no quoting between here and
//! there (a login shell that is fish, cmd.exe) can change what it says.

use crate::{Device, Link, Os};
use chuck_tools::{bash, RunOpts, RunResult};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

/// How a command becomes root there.
#[derive(Clone, Debug, PartialEq)]
pub enum Root {
    /// It is, or sudo asks nothing.
    Free,
    /// sudo wants this password.
    Password(String),
}

/// A device in hand: commands and files.
pub struct Hands<'a> {
    pub dev: &'a Device,
    pub stop: Option<Arc<AtomicBool>>,
    pub timeout: Duration,
}

/// One word for a shell, whatever is in it.
pub fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

pub fn base64(b: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            o.push(if i <= c.len() { T[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    o
}

/// The command as the far side's login shell gets it: no backslash, no quote
/// inside the quotes, so sh, bash, zsh and fish all read it the same.
fn unix_line(shell: &str, script: &str) -> String {
    let shell = if shell == "bash" { "bash" } else { "sh" };
    format!("{shell} -c 'eval \"$(printf %s {} | base64 -d)\"'", base64(script.as_bytes()))
}

fn windows_line(script: &str) -> String {
    let script = format!("$ProgressPreference='SilentlyContinue'; [Console]::OutputEncoding=[Text.Encoding]::UTF8; {script}");
    let wide: Vec<u8> = script.encode_utf16().flat_map(u16::to_le_bytes).collect();
    format!("powershell -NoProfile -NonInteractive -EncodedCommand {}", base64(&wide))
}

/// Longest PowerShell command one call carries (cmd.exe takes 8191 characters).
pub const WINDOWS_MAX: usize = 2900;

/// The folder for ssh's shared connections: the first of these that is there and short enough. A socket's whole name may
/// be 107 letters long, and ssh wants 40 for the connection's own and 17 more while it opens it. With a longer one it
/// doesn't connect at all, and a user's name of fifteen letters was enough for that.
fn shared_at(dirs: impl Iterator<Item = PathBuf>) -> Option<PathBuf> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    dirs.filter(|d| d.is_absolute() && d.as_os_str().len() + 1 + 40 + 17 <= if cfg!(target_os = "macos") { 103 } else { 107 }).find(|d| {
        let _ = std::fs::DirBuilder::new().recursive(true).mode(0o700).create(d);
        std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o700)).is_ok()
    })
}

impl<'a> Hands<'a> {
    pub fn new(dev: &'a Device) -> Hands<'a> {
        Hands { dev, stop: None, timeout: Duration::from_secs(300) }
    }

    /// ssh with what every call needs: never a hanging question, one
    /// connection shared by the calls that follow, and a host seen before
    /// must still be the same host.
    fn ssh(&self, prog: &str) -> Vec<String> {
        let Link::Ssh { port, options, .. } = &self.dev.link else { return Vec::new() };
        let mut v: Vec<String> = vec![prog.into()];
        for o in ["BatchMode=yes", "ConnectTimeout=10", "StrictHostKeyChecking=accept-new", "ServerAliveInterval=15",
                  "ServerAliveCountMax=4", "ForwardAgent=no", "ForwardX11=no", "ControlMaster=auto", "ControlPersist=120"] {
            v.extend(["-o".into(), o.into()]);
        }
        let runs = std::env::var_os("XDG_RUNTIME_DIR").map(|d| Path::new(&d).join("chuck-ssh"));
        // SAFETY: asks who this program runs as (the name is short; the folder is only used when it is this user's own)
        #[cfg(target_os = "macos")]
        let runs = runs.or_else(|| Some(PathBuf::from(format!("/tmp/chuck-ssh-{}", unsafe { libc::geteuid() }))));
        match shared_at([Some(chuck_store::ledger::data_dir().join("ssh")), runs].into_iter().flatten()) {
            Some(d) => v.extend(["-o".into(), format!("ControlPath={}/%C", d.display())]),
            None => v.extend(["-o".into(), "ControlPath=none".into()]),
        }
        for o in options {
            v.extend(["-o".into(), o.clone()]);
        }
        if let Some(p) = port {
            v.extend([if prog == "scp" { "-P" } else { "-p" }.into(), p.to_string()]);
        }
        v
    }

    /// The local command line that runs `cmd` there. Err: it can't.
    pub fn line(&self, cmd: &str) -> Result<String, String> {
        let words = match &self.dev.link {
            Link::Local => return Ok(cmd.to_string()),
            Link::Ssh { target, .. } => {
                if self.dev.os == Os::Windows && cmd.len() > WINDOWS_MAX {
                    return Err(format!("[too long for one command on Windows (at most {WINDOWS_MAX} characters): split it, or push a .ps1 \
                        file and run that]"));
                }
                let mut w = self.ssh("ssh");
                w.extend(["-T".into(), "--".into(), target.clone(),
                          if self.dev.os == Os::Windows { windows_line(cmd) } else { unix_line(&self.dev.shell, &format!("{}\n{cmd}", chuck_tools::path::remote())) }]);
                w
            }
            Link::Adb { serial } => vec![crate::found::adb(), "-s".into(), serial.clone(), "shell".into(), cmd.to_string()],
            Link::Ios { .. } => return Err("[an iPhone gives no shell: it can be checked (```check iphone```), not commanded]".into()),
        };
        Ok(words.iter().map(|w| quote(w)).collect::<Vec<_>>().join(" "))
    }

    fn opts(&self) -> RunOpts<'static> {
        let mut o = RunOpts::new(Path::new("/"));
        o.timeout = self.timeout;
        o.stop = self.stop.clone();
        o.theirs = self.dev.link == Link::Local;
        o
    }

    /// Run it there.
    pub fn run(&self, cmd: &str) -> Result<RunResult, String> {
        Ok(bash(&self.line(cmd)?, self.opts()))
    }

    /// Run it there, its sudo answered.
    pub fn run_as(&self, cmd: &str, root: &Root) -> Result<RunResult, String> {
        let Root::Password(p) = root else { return self.run(cmd) };
        let script = format!("sudo -S -p '' -v 2>/dev/null || {{ echo 'sudo did not accept the password'; exit 1; }}\nexec </dev/null\n{cmd}");
        let mut o = self.opts();
        o.stdin = Some(format!("{p}\n"));
        Ok(bash(&self.line(&script)?, o))
    }

    /// What sudo needs there. Ok(None): a password.
    pub fn root(&self) -> Result<Option<Root>, String> {
        if self.dev.os == Os::Android || self.dev.os == Os::Windows {
            return Ok(Some(Root::Free));
        }
        let r = self.run("[ \"$(id -u)\" = 0 ] || sudo -n true")?;
        Ok(r.ok().then_some(Root::Free))
    }

    /// Copy a file or folder there / from there.
    pub fn copy(&self, push: bool, here: &Path, there: &str) -> Result<RunResult, String> {
        if there.trim().is_empty() || there.starts_with('-') {
            return Err(format!("[`{there}` isn't a path on it]"));
        }
        let here_s = here.display().to_string();
        let words = match &self.dev.link {
            Link::Local => vec!["cp".into(), "-r".into(), "--".into(), if push { here_s.clone() } else { there.to_string() },
                                if push { there.to_string() } else { here_s }],
            Link::Ssh { target, .. } => {
                let mut w = self.ssh("scp");
                let host = if target.matches(':').count() > 1 {
                    match target.split_once('@') { Some((u, h)) => format!("{u}@[{h}]"), None => format!("[{target}]") }
                } else { target.clone() };
                let far = format!("{host}:{there}");
                w.extend(["-r".into(), "--".into()]);
                w.extend(if push { [here_s, far] } else { [far, here_s] });
                w
            }
            Link::Adb { serial } => {
                let mut w = vec![crate::found::adb(), "-s".into(), serial.clone(), if push { "push" } else { "pull" }.into()];
                w.extend(if push { [here_s, there.to_string()] } else { [there.to_string(), here_s] });
                w
            }
            Link::Ios { .. } => return Err("[an iPhone gives no files over USB here]".into()),
        };
        Ok(bash(&words.iter().map(|w| quote(w)).collect::<Vec<_>>().join(" "), self.opts()))
    }

    /// Where `there` would land here, when pulled into `dir`.
    pub fn landing(dir: &Path, there: &str) -> PathBuf {
        let name = there.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().filter(|n| !n.is_empty() && *n != "..").unwrap_or("file");
        dir.join(name)
    }
}

/// Reach a new machine and say what it is. Err: why not, and what to do.
pub fn meet(name: &str, target: &str) -> Result<Device, String> {
    let (host, port) = crate::parse_target(target)?;
    let mut d = Device::ssh(name, &host, port, Os::Unix);
    let ask = |d: &Device, cmd: &str| Hands { timeout: Duration::from_secs(25), ..Hands::new(d) }.run(cmd);
    // the same words for sh and for PowerShell's cmd.exe door: whoever answers says what it is
    let r = ask(&d, "echo unix; uname -s; . /etc/os-release 2>/dev/null; echo \"$PRETTY_NAME\"; sw_vers 2>/dev/null; \
        command -v bash >/dev/null && echo has-bash; echo end")?;
    if r.ok() && r.output.contains("unix") {
        let l: Vec<&str> = r.output.lines().map(str::trim).skip_while(|l| *l != "unix").collect();
        let kernel = l.get(1).copied().unwrap_or("");
        d.os = match kernel { "Linux" => Os::Linux, "Darwin" => Os::Mac, _ => Os::Unix };
        d.about = match d.os {
            Os::Mac => format!("macOS {}", r.output.lines().find_map(|l| l.strip_prefix("ProductVersion:")).unwrap_or("").trim()),
            _ => l.get(2).copied().filter(|s| !s.is_empty()).unwrap_or(kernel).to_string(),
        };
        if r.output.contains("has-bash") {
            d.shell = "bash".into();
        }
        return Ok(d);
    }
    let why = r.output.trim().to_string();
    if ["Permission denied", "Connection refused", "timed out", "No route", "Could not resolve", "Host key verification", "command not found"]
        .iter().all(|m| !why.contains(m) || *m == "command not found")
    {
        d.os = Os::Windows;
        let r = ask(&d, "'win'; (Get-CimInstance Win32_OperatingSystem).Caption")?;
        if r.ok() && r.output.contains("win") {
            d.about = r.output.lines().nth(1).unwrap_or("Windows").trim().to_string();
            return Ok(d);
        }
    }
    Err(explain(&why, &host, port))
}

/// Why ssh didn't get in, and what to do about it.
fn explain(why: &str, host: &str, port: Option<u16>) -> String {
    let at = port.map(|p| format!(" -p {p}")).unwrap_or_default();
    let last = why.lines().last().unwrap_or("it didn't answer");
    if why.contains("Permission denied") {
        format!("it answers, but it doesn't know this computer yet. Let it in once with its password, in a terminal:\n  \
            ssh-copy-id{at} {host}\n(no key yet: `ssh-keygen -t ed25519` first), then connect again")
    } else if why.contains("Connection refused") {
        format!("{host} is there but takes no SSH connections: turn its SSH server on\n\n{}", crate::HOW)
    } else if why.contains("Host key verification") || why.contains("IDENTIFICATION HAS CHANGED") {
        format!("{host} is not the machine it was last time (its key changed). If you reinstalled it: `ssh-keygen -R {host}`, then again. \
            If not, someone may be between you and it: don't connect")
    } else if why.contains("Could not resolve") {
        format!("no machine is called {host} here: use its address (on it: `ip a`, or `ipconfig` on Windows)")
    } else {
        format!("couldn't reach {host}: {last}. Is it on, and on this network?")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_travels_whole() {
        assert_eq!(base64(b"foob"), "Zm9vYg==");
        let tricky = "printf '%s\\n' \"it's $((1+1)) \\\\ `echo ok`\"; false || exit 3";
        // what the far login shell would run, run here
        let r = bash(&unix_line("sh", tricky), RunOpts::new(Path::new("/")));
        assert_eq!((r.exit, r.output.trim()), (3, "it's 2 \\ ok"));
        assert!(!unix_line("sh", tricky).contains('\\'), "no backslash: fish reads it the same");
        let d = Device::ssh("x", "sam@h", Some(2222), Os::Linux);
        let l = Hands::new(&d).line("id").unwrap();
        assert!(l.contains("'-p' '2222'") && l.contains("'BatchMode=yes'") && l.contains("'--' 'sam@h'"), "{l}");
        let phone = Device::adb("p", "ABC123", "");
        assert!(Hands::new(&phone).line("a 'b'").unwrap().ends_with(r"'shell' 'a '\''b'\'''"));
        assert_eq!(Hands::landing(Path::new("/x"), "/sdcard/DCIM/a.jpg"), Path::new("/x/a.jpg"));
        assert_eq!(Hands::landing(Path::new("/x"), ".."), Path::new("/x/file"));
    }
}
