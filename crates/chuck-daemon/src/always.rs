//! Reminders, watchers and scheduled jobs with the window closed: `chuck
//! watch` runs them, started at login by systemd (or by the desktop, where
//! there is none). The window and it share the same files, so only one of
//! them looks at a time: whoever holds the [`Turn`].

use std::fs::File;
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
        Some(t)
    }
}

/// The `chuck watch` that runs now, if one does.
pub fn running() -> Option<i32> {
    if Turn::at("watch.lock").is_some() {
        return None;
    }
    std::fs::read_to_string(dir().join("watch.lock")).ok()?.trim().parse().ok().filter(|p| *p > 1)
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

/// A Mac's way of it: a page in the user's own LaunchAgents.
const AGENT: &str = "org.thepriest.chucknorris.watch";

fn agent() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default().join("Library/LaunchAgents").join(format!("{AGENT}.plist"))
}

fn agent_says(exe: &str) -> String {
    let exe = exe.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
    format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n<plist version=\"1.0\"><dict>\n\
        <key>Label</key><string>{AGENT}</string>\n<key>ProgramArguments</key><array><string>{exe}</string><string>watch</string></array>\n<key>RunAtLoad</key><true/>\n\
        <key>KeepAlive</key><dict><key>SuccessfulExit</key><false/></dict>\n<key>ThrottleInterval</key><integer>30</integer>\n<key>ProcessType</key><string>Background</string>\n</dict></plist>\n")
}

fn launchctl(args: &[&str]) -> Result<(), String> {
    let o = Command::new("/bin/launchctl").args(args).stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
    if o.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_string()) }
}

/// (whose agents they are)
fn at_my_screen() -> String {
    // SAFETY: only asks
    format!("gui/{}", unsafe { libc::getuid() })
}

/// Is it set to run from login on?
pub fn is_on() -> bool {
    if cfg!(target_os = "macos") { return agent().is_file() }
    unit().is_file() || autostart().is_file()
}

fn systemctl(args: &[&str]) -> Result<(), String> {
    let o = Command::new("systemctl").arg("--user").args(args).stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
    if o.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_string()) }
}

/// The program's path, as a systemd unit has to have it written.
fn for_systemd(exe: &str) -> String {
    format!("\"{}\"", exe.replace('\\', "\\\\").replace('"', "\\\"").replace('%', "%%").replace('$', "$$"))
}

/// Run from now on, and at every login. -> how, for the user.
pub fn on() -> Result<&'static str, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    // (an update replaced the running program: its path is the new one's)
    let exe = exe.display().to_string().trim_end_matches(" (deleted)").to_string();
    let put = |p: PathBuf, text: String| {
        p.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&p, text)).map_err(|e| format!("{}: {e}", p.display()))
    };
    if cfg!(target_os = "macos") {
        put(agent(), agent_says(&exe))?;
        let _ = launchctl(&["bootout", &format!("{}/{AGENT}", at_my_screen())]); // (one from before, with another path)
        return launchctl(&["bootstrap", &at_my_screen(), &agent().display().to_string()]).map(|()| "a background service, started at every login").map_err(|e| {
            let _ = std::fs::remove_file(agent());
            format!("macOS didn't take it: {e}")
        });
    }
    let mut why = String::new();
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
    put(autostart(), format!("[Desktop Entry]\nType=Application\nName=Chuck in the background\nExec=\"{}\" watch\nNoDisplay=true\n\
        X-GNOME-Autostart-enabled=true\n", exe.replace('\\', "\\\\\\\\").replace('"', "\\\\\"").replace('$', "\\\\$").replace('`', "\\\\`").replace('%', "%%")))
        .map_err(|e| if why.is_empty() { e } else { format!("{why}; {e}") })?;
    if running().is_none() {
        use std::os::unix::process::CommandExt;
        let mut c = Command::new(&exe);
        c.arg("watch").env_remove("CHUCK_SESSION").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        unsafe {
            c.pre_exec(|| { libc::setsid(); Ok(()) });
        }
        c.spawn().map_err(|e| e.to_string())?;
    }
    Ok("started at every login")
}

/// No longer: it stops, and doesn't start again.
pub fn off() -> Result<(), String> {
    if cfg!(target_os = "macos") && agent().is_file() {
        let _ = launchctl(&["bootout", &format!("{}/{AGENT}", at_my_screen())]);
        std::fs::remove_file(agent()).map_err(|e| format!("{}: {e}", agent().display()))?;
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
        unsafe { libc::kill(p, libc::SIGTERM) };
    }
    Ok(())
}

/// A desktop notification from a program without a window. False: nobody shows any here.
pub fn notify(title: &str, body: &str) -> bool {
    let quiet = |c: &mut Command| c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
    if cfg!(target_os = "macos") {
        // (the words are handed over beside the script, so that nothing in them can be one)
        return quiet(Command::new("/usr/bin/osascript").args(["-e", "on run a", "-e", "display notification (item 2 of a) with title (item 1 of a)", "-e", "end run", "--", title, body]));
    }
    quiet(Command::new("notify-send").args(["-a", "Chuck", "-i", "org.thepriest.chucknorris", "--", title, body]))
        || quiet(Command::new("busctl").args(["--user", "call", "org.freedesktop.Notifications", "/org/freedesktop/Notifications",
            "org.freedesktop.Notifications", "Notify", "susssasa{sv}i", "Chuck", "0", "org.thepriest.chucknorris", title, body, "0", "0", "-1"]))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_is_written_as_a_mac_reads_it() {
        let p = agent_says("/Applications/A & B <1>.app/Contents/MacOS/chuck");
        assert!(p.contains("<string>/Applications/A &amp; B &lt;1&gt;.app/Contents/MacOS/chuck</string><string>watch</string>") && p.matches("<key>").count() == 7, "{p}");
    }

    #[test]
    fn a_path_is_written_as_systemd_reads_it() {
        assert_eq!(for_systemd("/home/a b/100%/chuck"), "\"/home/a b/100%%/chuck\"");
        assert_eq!(for_systemd("/x/$y\"z"), "\"/x/$$y\\\"z\"");
    }
}
