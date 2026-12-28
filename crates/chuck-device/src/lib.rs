//! chuck-device — the machines Chuck can put its hands on: this computer,
//! any PC over SSH (Linux, macOS, Windows), an Android phone over USB or
//! Wi-Fi (adb), an iPhone over USB (looking only: iOS gives no shell).
//!
//! - [`reach`] runs a command on one, whatever it is.
//! - [`health`] says what's wrong and what's fine, with plain code: no model,
//!   no cost, the same answer every time.
//! - [`look`] tells a command that only looks from one that changes the
//!   device, and refuses what reads credentials.
//! - [`found`] lists what's plugged in now.

pub mod found;
pub mod health;
pub mod kit;
mod letters;
pub mod look;
pub mod reach;
pub mod desk;
pub mod record;
pub mod screen;
pub mod smaller;

pub use reach::{Hands, Root};

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// This computer's name among the devices.
pub const THIS: &str = "this";

/// How a device is reached.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Link {
    Local,
    Ssh {
        /// `user@host`, `host`, or a `Host` from ~/.ssh/config.
        target: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        port: Option<u16>,
        /// More `-o` options (a jump host, a key), as ssh takes them.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        options: Vec<String>,
    },
    Adb { serial: String },
    Ios { udid: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Os {
    Linux,
    Mac,
    Windows,
    Android,
    Ios,
    /// Another Unix (a NAS, a router, a BSD).
    Unix,
}

impl Os {
    pub fn label(self) -> &'static str {
        match self {
            Os::Linux => "Linux",
            Os::Mac => "macOS",
            Os::Windows => "Windows",
            Os::Android => "Android",
            Os::Ios => "iOS",
            Os::Unix => "Unix",
        }
    }
}

/// What Chuck may do on a device without asking.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Trust {
    /// As on this computer, whatever its access is set to.
    #[default]
    Same,
    /// Looks, never changes.
    Look,
    /// Looks freely; every change is shown first and waits for a yes.
    Ask,
    /// Changes freely; only what can't be undone still asks.
    Full,
}

impl Trust {
    pub fn parse(s: &str) -> Option<Trust> {
        match s.trim().to_lowercase().as_str() {
            "look" | "read" | "readonly" | "read-only" => Some(Trust::Look),
            "ask" => Some(Trust::Ask),
            "same" | "default" => Some(Trust::Same),
            "full" | "trust" | "free" => Some(Trust::Full),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Trust::Same => "the same access as here",
            Trust::Look => "looks only",
            Trust::Ask => "asks before each change",
            Trust::Full => "changes freely (asks only for what can't be undone)",
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Trust::Same => "same",
            Trust::Look => "look",
            Trust::Ask => "ask",
            Trust::Full => "full",
        }
    }
}

fn sh() -> String {
    "sh".into()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Device {
    pub name: String,
    pub link: Link,
    pub os: Os,
    #[serde(default)]
    pub trust: Trust,
    /// What it is, for people ("CachyOS", "Pixel 8", "Windows 11 Pro").
    #[serde(default)]
    pub about: String,
    /// The shell its commands run in ("bash" where there is one).
    #[serde(default = "sh")]
    pub shell: String,
    /// Its login shell is fish, which reads quotes its own way.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub fish: bool,
}

impl Device {
    pub fn this() -> Device {
        let os = if cfg!(target_os = "macos") { Os::Mac } else { Os::Linux };
        Device { name: THIS.into(), link: Link::Local, os, trust: Trust::Same, about: "this computer".into(),
                 shell: "bash".into(), fish: false }
    }

    pub fn ssh(name: &str, target: &str, port: Option<u16>, os: Os) -> Device {
        Device { name: name.into(), link: Link::Ssh { target: target.into(), port, options: Vec::new() }, os,
                 trust: Trust::Same, about: String::new(), shell: sh(), fish: false }
    }

    pub fn adb(name: &str, serial: &str, about: &str) -> Device {
        Device { name: name.into(), link: Link::Adb { serial: serial.into() }, os: Os::Android, trust: Trust::Same,
                 about: about.into(), shell: sh(), fish: false }
    }

    /// How it's reached, in a few words.
    pub fn via(&self) -> String {
        match &self.link {
            Link::Local => "here".into(),
            Link::Ssh { target, port: None, .. } => format!("ssh {target}"),
            Link::Ssh { target, port: Some(p), .. } => format!("ssh {target}:{p}"),
            Link::Adb { serial } if serial.contains(':') => format!("adb over Wi-Fi ({serial})"),
            Link::Adb { serial } => format!("USB ({serial})"),
            Link::Ios { .. } => "USB".into(),
        }
    }

    /// What to call it in a sentence.
    pub fn called(&self) -> &str {
        if self.name == THIS { "this computer" } else { &self.name }
    }

    /// One line for a list or a prompt.
    pub fn line(&self) -> String {
        format!("{} — {}{}, {}{}", self.name, self.os.label(),
                if self.about.is_empty() { String::new() } else { format!(" ({})", self.about) }, self.via(),
                if self.name == THIS { String::new() } else { format!("; {}", self.trust.label()) })
    }

    /// A request about it, as the agent hears it.
    pub fn ask(&self, task: &str) -> String {
        if self.name == THIS { task.to_string() } else {
            format!("On my device `{}` ({}, reached with ```on {}```): {task}", self.name, self.os.label(), self.name)
        }
    }

    /// Where what Chuck learns about it is kept (its last check, a job's notes and pulled files).
    pub fn dir(&self) -> PathBuf {
        chuck_store::ledger::data_dir().join("devices").join(&self.name)
    }
}

/// A name a person types: short, no spaces, nothing a shell or a path reads
/// as something else.
pub fn valid_name(n: &str) -> bool {
    !n.is_empty() && n.len() <= 32 && !n.starts_with('-') && n != THIS
        && n.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

/// Any words as a valid name ("Sam's Pixel 8" → "sam-s-pixel-8").
pub fn as_name(words: &str) -> String {
    let mut out = String::new();
    for c in words.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out: String = out.chars().take(32).collect();
    let out = out.trim_matches('-').to_string();
    if out.is_empty() || out == THIS { "device".into() } else { out }
}

/// `user@host[:port]` checked: nothing ssh could read as an option or a
/// command. -> (target, port)
pub fn parse_target(s: &str) -> Result<(String, Option<u16>), String> {
    static RX: OnceLock<regex::Regex> = OnceLock::new();
    let rx = RX.get_or_init(|| regex::Regex::new(
        r"^((?:[A-Za-z0-9._][A-Za-z0-9._\\-]*@)?(?:[A-Za-z0-9][A-Za-z0-9._-]*|\[[0-9A-Fa-f:.]+(?:%[A-Za-z0-9]+)?\]))(?::(\d{1,5}))?$").unwrap());
    let s = s.trim().trim_start_matches("ssh://").trim_end_matches('/');
    let c = rx.captures(s).ok_or_else(|| format!("`{s}` isn't an address I can use: write user@host or user@host:port, \
        e.g. sam@192.168.1.20"))?;
    let port = match c.get(2) {
        Some(p) => Some(p.as_str().parse::<u16>().ok().filter(|p| *p > 0).ok_or(format!("{} isn't a port", p.as_str()))?),
        None => None,
    };
    // ssh takes a bare IPv6 address, not a bracketed one
    Ok((c[1].replace(['[', ']'], ""), port))
}

/// The devices the user connected (~/.config/chucknorris/devices.json).
#[derive(Clone, Debug, Default)]
pub struct Registry {
    pub items: Vec<Device>,
    pub path: PathBuf,
    /// What stands there that this Chuck can't use: a newer one's, or a slip of the hand. It is left as it is.
    others: Vec<serde_json::Value>,
}

impl Registry {
    pub fn default_path() -> PathBuf {
        chuck_store::settings::config_dir().join("devices.json")
    }

    pub fn load() -> Registry {
        Registry::at(&Registry::default_path())
    }

    pub fn at(path: &Path) -> Registry {
        // the file can be edited by hand: what it names is checked as what's typed is
        let good = |d: &Device| valid_name(&d.name) && match &d.link {
            Link::Ssh { target, port, .. } => parse_target(&match port {
                Some(p) if target.matches(':').count() < 2 => format!("{target}:{p}"),
                _ if target.matches(':').count() >= 2 => return true,
                _ => target.clone(),
            }).is_ok(),
            Link::Adb { serial } => found::valid_serial(serial),
            Link::Ios { udid } => found::valid_serial(udid),
            Link::Local => false,
        };
        let mut r = Registry { items: vec![], path: path.to_path_buf(), others: vec![] };
        for v in chuck_store::read_json(path).and_then(|v| v.as_array().cloned()).unwrap_or_default() {
            match serde_json::from_value::<Device>(v.clone()) {
                Ok(d) if good(&d) => r.items.push(d),
                _ => r.others.push(v),
            }
        }
        r
    }

    /// Change what is kept: it is read anew, and written before another Chuck can read it (each would undo what the
    /// other did).
    pub fn change<T>(f: impl FnOnce(&mut Registry) -> T) -> std::io::Result<T> {
        Registry::change_at(&Registry::default_path(), f)
    }

    pub fn change_at<T>(path: &Path, f: impl FnOnce(&mut Registry) -> T) -> std::io::Result<T> {
        let _held = chuck_store::hold(path);
        let mut r = Registry::at(path);
        let was = r.all_there_is();
        let said = f(&mut r);
        let now = r.all_there_is();
        if now != was {
            chuck_store::write_whole(path, serde_json::to_string_pretty(&now).unwrap_or_default().as_bytes())?;
        }
        Ok(said)
    }

    fn all_there_is(&self) -> Vec<serde_json::Value> {
        self.items.iter().filter_map(|d| serde_json::to_value(d).ok()).chain(self.others.iter().cloned()).collect()
    }

    /// Add it, or replace the one with its name.
    pub fn put(&mut self, d: Device) {
        match self.items.iter_mut().find(|x| x.name == d.name) {
            Some(slot) => *slot = d,
            None => self.items.push(d),
        }
    }

    pub fn remove(&mut self, name: &str) -> bool {
        let n = self.items.len();
        self.items.retain(|d| d.name != name);
        self.items.len() != n
    }

    pub fn get(&self, name: &str) -> Option<&Device> {
        self.items.iter().find(|d| d.name == name)
    }

    /// Every device: this computer, the saved ones, and what's plugged in now.
    pub fn all(&self) -> Vec<Device> {
        let mut v = vec![Device::this()];
        v.extend(self.items.iter().cloned());
        for d in found::plugged_in() {
            if !v.iter().any(|x| x.link == d.link) {
                let mut d = d;
                let base = d.name.clone();
                let mut n = 2;
                while v.iter().any(|x| x.name == d.name) {
                    d.name = format!("{base}-{n}");
                    n += 1;
                }
                v.push(d);
            }
        }
        v
    }

    /// The device a person means: its name; `phone` for the one phone there
    /// is; an address never saved (`sam@192.168.1.20`) is not guessed at.
    pub fn find(&self, word: &str) -> Option<Device> {
        let w = word.trim().trim_start_matches('@').to_lowercase();
        if matches!(w.as_str(), THIS | "here" | "local" | "localhost" | "me") {
            return Some(Device::this());
        }
        if let Some(d) = self.get(&w) {
            return Some(d.clone());
        }
        let all = self.all();
        if let Some(d) = all.iter().find(|d| d.name == w) {
            return Some(d.clone());
        }
        if matches!(w.as_str(), "phone" | "android" | "iphone" | "tablet") {
            let phones: Vec<&Device> = all.iter().filter(|d| match w.as_str() {
                "android" => d.os == Os::Android,
                "iphone" => d.os == Os::Ios,
                _ => matches!(d.os, Os::Android | Os::Ios),
            }).collect();
            if let [one] = phones[..] {
                return Some(one.clone());
            }
        }
        None
    }
}

/// How to let Chuck reach each kind of machine: what `connect` says.
pub const HOW: &str = "\
Linux PC     on it: install and start the SSH server
               Arch/CachyOS   sudo pacman -Syu openssh && sudo systemctl enable --now sshd
               Debian/Ubuntu  sudo apt install openssh-server
               Fedora         sudo dnf install openssh-server && sudo systemctl enable --now sshd
               openSUSE       sudo zypper install openssh && sudo systemctl enable --now sshd
               Alpine         sudo apk add openssh && sudo rc-update add sshd && sudo service sshd start
               Void           sudo xbps-install -S openssh && sudo ln -s /etc/sv/sshd /var/service/
             then here:  chuck connect user@its-address --name laptop
Mac          System Settings › General › Sharing › Remote Login: on
             then here:  chuck connect user@its-address --name mac
Windows PC   on it, in PowerShell as administrator:
               Add-WindowsCapability -Online -Name OpenSSH.Server~~~~0.0.1.0
               Start-Service sshd; Set-Service -Name sshd -StartupType Automatic
             then here:  chuck connect user@its-address --name winpc
Android      Settings › About phone: tap Build number 7 times. Developer options: USB debugging on.
             Plug it in and accept the prompt on its screen. It's there at once: chuck check phone
             Over Wi-Fi:  chuck connect phone ADDRESS:PORT CODE   (Developer options › Wireless debugging)
iPhone       Plug it in, unlock it, tap Trust:  chuck check iphone   (it can be checked, not changed)
No network   chuck kit /run/media/you/STICK   writes a checker onto a USB stick: run it on the PC, bring the
             stick back, and `chuck check --read FILE` says what's wrong";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_can_never_be_an_option_or_a_command() {
        assert_eq!(parse_target("sam@192.168.1.20").unwrap(), ("sam@192.168.1.20".into(), None));
        assert_eq!(parse_target("sam@box.lan:2222").unwrap(), ("sam@box.lan".into(), Some(2222)));
        assert_eq!(parse_target("mybox").unwrap(), ("mybox".into(), None));
        assert_eq!(parse_target("root@[fe80::1]:22").unwrap(), ("root@fe80::1".into(), Some(22)));
        assert_eq!(parse_target("CORP\\sam@win").unwrap().0, "CORP\\sam@win");
        for bad in ["-oProxyCommand=id", "sam@-oProxyCommand=id", "a b", "x;id", "$(id)", "sam@", "", "h:0", "h:99999", "a@b@c",
                    "`id`", "h\nrm"] {
            assert!(parse_target(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn names_are_plain_words() {
        assert!(valid_name("laptop") && valid_name("pixel-8"));
        for bad in ["", "this", "-x", "../x", "a b", "Laptop", "a/b"] {
            assert!(!valid_name(bad), "{bad:?}");
        }
        assert_eq!(as_name("Sam's Pixel 8"), "sam-s-pixel-8");
        assert_eq!(as_name("../../etc"), "etc");
        assert_eq!(as_name("***"), "device");
    }

    #[test]
    fn devices_are_kept_and_a_tampered_file_adds_none() {
        let p = std::env::temp_dir().join(format!("chuck-devices-{}.json", std::process::id()));
        let mut d = Device::ssh("laptop", "sam@10.0.0.5", Some(2222), Os::Linux);
        d.trust = Trust::Full;
        Registry::change_at(&p, |r| r.put(d.clone())).unwrap();
        Registry::change_at(&p, |r| r.put(Device::ssh("v6", "root@fe80::1", None, Os::Unix))).unwrap();
        let r = Registry::at(&p);
        assert_eq!(r.items.len(), 2);
        assert_eq!(r.get("laptop"), Some(&d));
        assert_eq!(r.find("here").unwrap().link, Link::Local);
        assert!(Registry::change_at(&p, |r| r.remove("laptop") && !r.remove("laptop")).unwrap());
        assert_eq!(Registry::at(&p).items.len(), 1);
        std::fs::write(&p, r#"[{"name":"x","link":{"ssh":{"target":"-oProxyCommand=id"}},"os":"linux"},
            {"name":"../y","link":{"ssh":{"target":"h"}},"os":"linux"}, {"nonsense":1},
            {"name":"ok","link":{"ssh":{"target":"h"}},"os":"windows"}]"#).unwrap();
        let r = Registry::at(&p);
        assert_eq!(r.items.iter().map(|d| d.name.as_str()).collect::<Vec<_>>(), ["ok"]);
        assert_eq!(r.items[0].trust, Trust::Same, "as on this computer, unless told otherwise");
        // what can't be used isn't, and isn't thrown away either
        Registry::change_at(&p, |r| r.put(d.clone())).unwrap();
        let raw = std::fs::read_to_string(&p).unwrap();
        assert!(raw.contains("nonsense") && raw.contains("../y") && raw.contains("laptop"), "{raw}");
        assert_eq!(Registry::at(&p).items.len(), 2);
        let _ = std::fs::remove_file(&p);
    }

    /// Several Chucks that connect something at the same time: all of it is there.
    #[test]
    fn nobody_undoes_what_another_one_connected() {
        let p = std::env::temp_dir().join(format!("chuck-devices-many-{}.json", std::process::id()));
        std::thread::scope(|s| {
            for a in 0..8 {
                let p = &p;
                s.spawn(move || for b in 0..12 {
                    Registry::change_at(p, |r| r.put(Device::ssh(&format!("d{a}-{b}"), "sam@h", None, Os::Linux))).unwrap();
                    if b % 3 == 0 {
                        assert!(Registry::change_at(p, |r| r.remove(&format!("d{a}-{b}"))).unwrap());
                    }
                });
            }
        });
        assert_eq!(Registry::at(&p).items.len(), 8 * 8);
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_file(p.with_extension("lock"));
    }
}
