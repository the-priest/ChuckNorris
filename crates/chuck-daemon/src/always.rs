//! Reminders, watchers and scheduled jobs with the window closed: `chuck
//! watch` runs them, started at login by systemd (or by the desktop, where
//! there is none). The window and it share the same files, so only one of
//! them looks at a time: whoever holds the [`Turn`].

use std::fs::File;
#[cfg(unix)]
use std::os::fd::AsRawFd;
use std::path::PathBuf;
use std::process::{Command, Stdio};

const UNIT: &str = "chuck-watch.service";

fn dir() -> PathBuf {
    chuck_store::settings::config_dir()
}

/// A lock file held (dropped, or its program gone: free again).
pub struct Turn(File);

impl Turn {
    fn at(name: &str) -> Option<Turn> {
        let d = dir();
        std::fs::create_dir_all(&d).ok()?;
        let f = File::options().create(true).truncate(false).read(true).write(true).open(d.join(name)).ok()?;
        #[cfg(windows)]
        return chuck_win::fs::hold(&f).then_some(Turn(f));
        // SAFETY: a file that is open
        #[cfg(unix)]
        (unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0).then_some(Turn(f))
    }

    /// The turn to look at what is due, unless another Chuck has it. (Not
    /// `daemons.lock`: that one is held for a moment to change `daemons.json`,
    /// also by the Chuck whose turn it is.)
    pub fn take() -> Option<Turn> {
        Turn::at("turn.lock")
    }

    /// To be the one `chuck watch` that runs. Its number is left in the file.
    pub fn watcher() -> Option<Turn> {
        use std::io::{Seek, Write};
        let mut t = Turn::at("watch.lock")?;
        let _ = t.0.set_len(0).and_then(|()| t.0.rewind()).and_then(|()| write!(t.0, "{}", std::process::id()));
        // (Windows lets nobody read a file that somebody else holds)
        if cfg!(windows) {
            let _ = std::fs::write(dir().join("watch.pid"), std::process::id().to_string());
        }
        Some(t)
    }
}

/// The `chuck watch` that runs now, if one does.
pub fn running() -> Option<i32> {
    if Turn::at("watch.lock").is_some() {
        return None;
    }
    std::fs::read_to_string(dir().join(if cfg!(windows) { "watch.pid" } else { "watch.lock" })).ok()?.trim().parse().ok().filter(|p| *p > 1)
}

fn config(sub: &str) -> PathBuf {
    // beside Chuck's own folder: ~/.config
    dir().parent().map(|p| p.join(sub)).unwrap_or_else(|| PathBuf::from(sub))
}

fn unit() -> PathBuf {
    config("systemd/user").join(UNIT)
}

fn autostart() -> PathBuf {
    config("autostart").join("chuck-watch.desktop")
}

/// Is it set to run from login on?
pub fn is_on() -> bool {
    #[cfg(windows)]
    return at_login(&["query"]).is_ok();
    #[cfg(unix)]
    return unit().is_file() || autostart().is_file();
}

fn systemctl(args: &[&str]) -> Result<(), String> {
    let o = Command::new("systemctl").arg("--user").args(args).stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
    if o.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_string()) }
}

/// What Windows starts when this user signs in: `reg`, with the place where that stands.
#[cfg(windows)]
fn at_login(args: &[&str]) -> Result<(), String> {
    let mut c = Command::new("reg");
    c.arg(args[0]).arg(r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run").args(["/v", "Chuck"]).args(&args[1..]).stdin(Stdio::null());
    let o = chuck_win::process::CommandExt::unseen(&mut c).output().map_err(|e| e.to_string())?;
    if o.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_string()) }
}

/// The program's path, as a systemd unit has to have it written.
fn for_systemd(exe: &str) -> String {
    format!("\"{}\"", exe.replace('\\', "\\\\").replace('"', "\\\"").replace('%', "%%").replace('$', "$$"))
}

/// Run from now on, and at every login. -> how, for the user.
pub fn on() -> Result<&'static str, String> {
    #[cfg(windows)]
    let exe = chuck_win::for_the_terminal().map_err(|e| e.to_string())?;
    #[cfg(unix)]
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    // (an update replaced the running program: its path is the new one's)
    let exe = exe.display().to_string().trim_end_matches(" (deleted)").to_string();
    #[cfg(unix)]
    let put = |p: PathBuf, text: String| {
        p.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&p, text)).map_err(|e| format!("{}: {e}", p.display()))
    };
    #[cfg(windows)]
    {
        // (`conhost --headless`: a program for the terminal, without one that stands there all day)
        at_login(&["add", "/t", "REG_SZ", "/f", "/d", &format!("conhost.exe --headless \"{exe}\" watch")])?;
        if running().is_none() {
            let mut c = Command::new(&exe);
            c.arg("watch").env_remove("CHUCK_SESSION").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
            chuck_win::process::CommandExt::to_stay(&mut c).spawn().map_err(|e| e.to_string())?;
        }
        return Ok("started whenever you sign in to Windows");
    }
    #[cfg(unix)]
    let mut why = String::new();
    #[cfg(unix)]
    if systemctl(&["show-environment"]).is_ok() {
        put(unit(), format!("[Unit]\nDescription=Chuck: reminders, watchers and scheduled jobs\n\n[Service]\nExecStart={} watch\n\
            Restart=on-failure\nRestartSec=30\nNice=5\n\n[Install]\nWantedBy=default.target\n", for_systemd(&exe)))?;
        match systemctl(&["daemon-reload"]).and_then(|()| systemctl(&["enable", "--now", UNIT])) {
            Ok(()) => return Ok("a background service, started at every login"),
            Err(e) => {
                let _ = std::fs::remove_file(unit());
                why = e;
            }
        }
    }
    // no systemd for the user: the desktop starts it at login, and it's started now
    #[cfg(unix)]
    put(autostart(), format!("[Desktop Entry]\nType=Application\nName=Chuck in the background\nExec=\"{}\" watch\nNoDisplay=true\n\
        X-GNOME-Autostart-enabled=true\n", exe.replace('\\', "\\\\\\\\").replace('"', "\\\\\"").replace('$', "\\\\$").replace('`', "\\\\`").replace('%', "%%")))
        .map_err(|e| if why.is_empty() { e } else { format!("{why}; {e}") })?;
    #[cfg(unix)]
    if running().is_none() {
        use std::os::unix::process::CommandExt;
        let mut c = Command::new(&exe);
        c.arg("watch").env_remove("CHUCK_SESSION").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        unsafe {
            c.pre_exec(|| { libc::setsid(); Ok(()) });
        }
        c.spawn().map_err(|e| e.to_string())?;
    }
    #[cfg(unix)]
    Ok("started at every login")
}

/// No longer: it stops, and doesn't start again.
pub fn off() -> Result<(), String> {
    #[cfg(windows)]
    if is_on() {
        at_login(&["delete", "/f"])?;
    }
    if unit().is_file() {
        let _ = systemctl(&["disable", "--now", UNIT]);
        std::fs::remove_file(unit()).map_err(|e| format!("{}: {e}", unit().display()))?;
        let _ = systemctl(&["daemon-reload"]);
    }
    if autostart().is_file() {
        std::fs::remove_file(autostart()).map_err(|e| format!("{}: {e}", autostart().display()))?;
    }
    if let Some(p) = running() {
        #[cfg(windows)]
        chuck_win::running::end(p as u32);
        // SAFETY: a signal to the one that holds the lock
        #[cfg(unix)]
        unsafe { libc::kill(p, libc::SIGTERM) };
    }
    Ok(())
}

/// A desktop notification from a program without a window. False: nobody shows any here.
pub fn notify(title: &str, body: &str) -> bool {
    // (Windows shows them only of programs it knows: PowerShell is one. The words come beside the script, so that nothing in them can be one)
    #[cfg(windows)]
    {
        const SHOWS: &str = r#"$m = [Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime]
$x = $m::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02); $t = $x.GetElementsByTagName('text')
$t.Item(0).AppendChild($x.CreateTextNode($env:CHUCK_TITLE)) > $null; $t.Item(1).AppendChild($x.CreateTextNode($env:CHUCK_BODY)) > $null
$m::CreateToastNotifier('{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe').Show([Windows.UI.Notifications.ToastNotification]::new($x))"#;
        let mut c = Command::new("powershell.exe");
        c.args(["-NoProfile", "-NonInteractive", "-Command", SHOWS]).env("CHUCK_TITLE", title).env("CHUCK_BODY", body).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        return chuck_win::process::CommandExt::unseen(&mut c).status().is_ok_and(|s| s.success());
    }
    #[cfg(unix)]
    {
    let quiet = |c: &mut Command| c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
    quiet(Command::new("notify-send").args(["-a", "Chuck", "-i", "org.thepriest.chucknorris", "--", title, body]))
        || quiet(Command::new("busctl").args(["--user", "call", "org.freedesktop.Notifications", "/org/freedesktop/Notifications",
            "org.freedesktop.Notifications", "Notify", "susssasa{sv}i", "Chuck", "0", "org.thepriest.chucknorris", title, body, "0", "0", "-1"]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_written_as_systemd_reads_it() {
        assert_eq!(for_systemd("/home/a b/100%/chuck"), "\"/home/a b/100%%/chuck\"");
        assert_eq!(for_systemd("/x/$y\"z"), "\"/x/$$y\\\"z\"");
    }
}
