//! Is a command about the computer rather than the folder? Software, services,
//! the desktop, other machines, root: a jail hides all of it, so such a
//! command runs on the real computer — looking freely, changing only after
//! the user's yes.

use fancy_regex::{Captures, Regex};
use std::path::Path;
use std::sync::OnceLock;

/// Where a command starts, behind the prefixes that run what follows them
/// (not anywhere: `grep -rn su .` and a commit message about sudo are not root).
const START: &str = concat!(r#"(?:^|[;&|(`\n]|\$\(|\b(?:do|then|else)\s|sh\s+(?:-\w+\s+)*-\w*c\s+["'])\s*"#,
    r"(?:(?:env(?:\s+-\S+)*(?:\s+\w+=\S*)*|nohup|exec|time|nice(?:\s+-n\s*-?\d+)?|command|builtin|setsid(?:\s+-\w+)*|",
    r"timeout(?:\s+-\S+)*\s+[\d.]+[smhd]?|xargs(?:\s+-\S+)*|sudo(?:\s+-(?:u\s+)?\S+)*(?:\s+\w+=\S*)*|\w+=\S*)\s+)*(?:/usr)?(?:/s?bin/)?");

/// Programs that work on the computer itself, and what asking about them says.
const KINDS: &[(&str, &str)] = &[
    ("it installs, updates or removes software",
     "apt|apt-get|apt-cache|apt-mark|apt-key|add-apt-repository|aptitude|nala|dpkg|dpkg-reconfigure|dnf|dnf5|yum|zypper|rpm|rpm-ostree|\
      pacman|pacman-key|pacman-mirrors|paru|yay|pamac|checkupdates|paccache|flatpak|snap|brew|apk|xbps-\\w+|emerge|equo|eopkg|urpm\\w+|\
      swupd|slackpkg|installpkg|removepkg|transactional-update|nix-env|nix-channel|nixos-rebuild|home-manager|nix\\s+profile|guix|fwupdmgr|ubuntu-drivers|mhwd|chwd"),
    ("it changes services or system settings",
     "systemctl|service|rc-\\w+|sv|s6-\\w+|dinitctl|initctl|chkconfig|journalctl|loginctl|timedatectl|hostnamectl|localectl|resolvectl|coredumpctl|systemd-analyze|busctl|\
      crontab|at|modprobe|rmmod|insmod|sysctl|dkms|mkinitcpio|dracut|update-initramfs|update-grub|grub-install|\
      grub-mkconfig|bootctl|efibootmgr|useradd|usermod|userdel|groupadd|gpasswd|passwd|chsh|visudo|locale-gen|update-alternatives|\
      ufw|firewall-cmd|iptables|nft|setenforce|aa-status|tlp|tlp-stat|powertop|cpupower|powerprofilesctl|smartctl|nvme|hdparm|\
      sensors|sensors-detect|dmesg|lsblk|blkid|findmnt|df|swapon|swapoff|zramctl"),
    ("it changes disks or drives", "mount|umount|udisksctl|fdisk|sfdisk|parted|gparted|btrfs|fsck|e2fsck|fstrim|eject|tune2fs"),
    ("it changes the network or devices",
     "nmcli|nmtui|iwctl|iw|rfkill|ip|ss|ping|traceroute|tracepath|mtr|bluetoothctl|wg|wg-quick|tailscale|cups|lpadmin|lpstat|lp|lpr|\
      lpinfo|avahi-browse|upower|brightnessctl|ddcutil"),
    ("it changes your desktop or opens something on it",
     "gsettings|dconf|kwriteconfig5|kwriteconfig6|kreadconfig5|kreadconfig6|plasma-apply-\\w+|gnome-extensions|xdg-open|xdg-settings|xdg-mime|gio|gtk-launch|\
      kioclient|kstart|notify-send|xrandr|kscreen-doctor|wlr-randr|hyprctl|swaymsg|i3-msg|wmctrl|xdotool|wtype|ydotool|xset|setxkbmap|\
      wpctl|pactl|pw-\\w+|amixer|alsamixer|playerctl|scrot|grim|gnome-screenshot|spectacle|xclip|xsel|wl-copy|wl-paste|\
      firefox|chromium|google-chrome\\S*|brave|brave-browser|vlc|code|nautilus|dolphin|thunar"),
    ("it stops or restarts things that are running", "kill|pkill|killall|reboot|poweroff|shutdown|halt"),
    ("it works with containers or virtual machines", "docker|podman|docker-compose|distrobox|toolbox|virsh|lxc|incus"),
    ("it talks to another device or machine, with your logins", "adb|fastboot|scrcpy|idevice\\w+|ideviceinfo|ssh|scp|sftp|ssh-copy-id|ssh-add|rclone|mosh"),
    ("it makes or changes a key you log in with", "ssh-keygen"),
    ("it uses your logins", "gh|glab|git\\s+(?:-C\\s+\\S+\\s+)?push|aws|gcloud|az|kubectl|docker\\s+push|npm\\s+publish|cargo\\s+publish|twine"),
];

fn compile(p: &str) -> Regex {
    Regex::new(p).unwrap_or_else(|e| panic!("system pattern doesn't compile: {e}\n{p}"))
}

fn kinds() -> &'static Vec<(&'static str, Regex)> {
    static R: OnceLock<Vec<(&'static str, Regex)>> = OnceLock::new();
    R.get_or_init(|| KINDS.iter().map(|(why, progs)| (*why, compile(&format!(r"{START}(?:{progs})(?![\w./=-])")))).collect())
}

/// What `cmd` does to the computer itself (as the user is asked), or None
/// when it is ordinary work in the folder.
pub fn about_the_computer(cmd: &str) -> Option<&'static str> {
    let cmd = crate::outside::without_data_heredocs(cmd);
    // a command too tangled to check is treated as one that isn't just the folder's
    kinds().iter().find(|(_, r)| r.is_match(&cmd).unwrap_or(true)).map(|(why, _)| *why)
}

/// The tool `cmd` uses to become root (`sudo`, `su`, `pkexec`…), when it does.
pub fn root_word(cmd: &str) -> Option<&'static str> {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    let rx = R.get_or_init(|| regex::Regex::new(concat!(
        r#"(?i)(?:^|[;&|(`\n"']|\$\()\s*"#,
        r"(?:(?:env(?:\s+-\S+)*(?:\s+\w+=\S*)*|nohup|exec|time|nice(?:\s+-n\s*-?\d+)?|command|builtin|setsid(?:\s+-\w+)*|",
        r"timeout(?:\s+-\S+)*\s+[\d.]+[smhd]?|xargs(?:\s+-[a-zA-Z](?:\s+[\d{}%]+)?|\s+-\S+)*|\w+=\S*|do|then|else|elif|if|while|until|!|\{|",
        r"find\b[^\n;&|]*\s-(?:exec|execdir|ok))\s+)*",
        r"(sudo|doas|pkexec|su|run0)(?:\s|$)")).expect("valid regex"));
    let m = rx.captures(cmd)?.get(1)?.as_str().to_lowercase();
    ["sudo", "doas", "pkexec", "run0", "su"].into_iter().find(|w| *w == m)
}

/// The package tools that stop and ask, answered: nobody is at their prompt
/// (the user said yes to the command already). pacman's are `safety`'s.
pub fn add_yes(cmd: &str) -> String {
    static R: OnceLock<Regex> = OnceLock::new();
    let r = R.get_or_init(|| compile(concat!(r"(?P<pre>(?:^|(?<=[\n;&|(`]))[ \t]*(?:(?:sudo|doas)(?:[ \t]+-\S+)*(?:[ \t]+\w+=\S*)*[ \t]+)?",
        r"(?:env[ \t]+(?:\S+=\S*[ \t]+)*)?)(?P<tool>apt-get|apt|aptitude|nala|dnf5|dnf|microdnf|tdnf|yum|flatpak|zypper|eopkg|pkcon)(?P<opts>(?:[ \t]+-\S+)*)[ \t]+",
        r"(?P<verb>install|reinstall|remove|purge|erase|autoremove|upgrade|full-upgrade|dist-upgrade|update|uninstall|in|it|rm|up|ur|dup|patch)",
        r"(?![\w-])(?P<args>[^\n;&|)`]*)")));
    let fix = |m: &Captures<'_, str>| -> String {
        let g = |n: &str| m.name(n).map_or("", |x| x.as_str());
        let whole = m.get(0).map_or("", |x| x.as_str()).to_string();
        let said = format!("{} {}", g("opts"), g("args"));
        if said.split_whitespace().any(|w| matches!(w, "-y" | "--yes" | "--assumeyes" | "--non-interactive" | "-n" | "--noninteractive")) {
            return whole;
        }
        match (g("tool"), g("verb")) {
            // apt's `update` only refreshes the lists: nothing to answer
            ("apt" | "apt-get" | "aptitude" | "nala", "update") => whole,
            ("zypper", v) => format!("{}zypper --non-interactive{} {v}{}", g("pre"), g("opts"), g("args")),
            (t, v) => format!("{}{t}{} {v} -y{}", g("pre"), g("opts"), g("args")),
        }
    };
    let cmd = r.try_replacen(cmd, 0, fix).map(|c| c.into_owned()).unwrap_or_else(|_| cmd.to_string());
    // (these have a program for each thing they do, and a word of their own for yes)
    static OWN: OnceLock<Regex> = OnceLock::new();
    let own = OWN.get_or_init(|| compile(concat!(r"(?P<pre>(?:^|(?<=[\n;&|(`]))[ \t]*(?:(?:sudo|doas)(?:[ \t]+-\S+)*[ \t]+)?)",
        r"(?P<tool>xbps-install|xbps-remove|urpmi|urpme|transactional-update)(?![\w-])(?P<args>[^\n;&|)`]*)")));
    let fix = |m: &Captures<'_, str>| -> String {
        let g = |n: &str| m.name(n).map_or("", |x| x.as_str());
        let (yes, short) = match g("tool") { "urpmi" | "urpme" => ("--auto", ' '), "transactional-update" => ("-n", 'n'), _ => ("-y", 'y') };
        let said = g("args").split_whitespace().any(|w| w == yes || matches!(w, "--yes" | "--non-interactive")
            || w.starts_with('-') && !w.starts_with("--") && w.contains(short));
        format!("{}{}{}{}", g("pre"), g("tool"), if said { String::new() } else { format!(" {yes}") }, g("args"))
    };
    own.try_replacen(&cmd, 0, fix).map(|c| c.into_owned()).unwrap_or(cmd)
}

/// A settings file somebody changed, and the new version brings another: `dpkg` asks which one it shall be, and with
/// nobody at its prompt it gives up and leaves the package half installed. Then theirs stays, which is also its default.
pub fn keeps_settings(cmd: &str) -> String {
    static R: OnceLock<Regex> = OnceLock::new();
    let r = R.get_or_init(|| compile(concat!(r"(?P<pre>(?:^|(?<=[\n;&|(`]))[ \t]*(?:(?:sudo|doas)(?:[ \t]+-\S+)*(?:[ \t]+\w+=\S*)*[ \t]+)?(?:env[ \t]+(?:\S+=\S*[ \t]+)*)?(?:\w+=\S*[ \t]+)*)",
        r"(?P<tool>(?:/usr/bin/)?(?:apt-get|apt|aptitude|nala|dpkg))(?P<args>[ \t][^\n;&|)`]*)")));
    r.try_replacen(cmd, 0, |m: &Captures<'_, str>| {
        let g = |n: &str| m.name(n).map_or("", |x| x.as_str());
        let (tool, args) = (g("tool"), g("args"));
        let does = |w: &str| if tool.ends_with("dpkg") { matches!(w, "-i" | "--install" | "--unpack" | "--configure") } else {
            matches!(w, "install" | "reinstall" | "upgrade" | "full-upgrade" | "dist-upgrade" | "safe-upgrade" | "dselect-upgrade" | "build-dep") };
        let verb = args.split_whitespace().find(|w| does(w)).filter(|_| !args.contains("force-conf"));
        match verb.and_then(|v| Some((v, args.find(&format!(" {v}"))?))) {
            None => m.get(0).map_or("", |x| x.as_str()).to_string(),
            Some(_) if tool.ends_with("dpkg") => format!("{}{tool} --force-confold{args}", g("pre")),
            Some((v, at)) => { let (a, b) = args.split_at(at + 1 + v.len()); format!("{}{tool}{a} -o Dpkg::Options::=--force-confold{b}", g("pre")) }
        }
    }).map(|c| c.into_owned()).unwrap_or_else(|_| cmd.to_string())
}

/// Is `root` the computer rather than a project: the home folder, something
/// above it, or a system folder? A job there has no snapshot and no jail.
pub fn whole_computer(root: &Path) -> bool {
    let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let (r, h) = (real(root), real(&crate::jail::home()));
    // (what is `/etc` and `/var` elsewhere are links into /private there; temporary folders are under /private/var, too)
    if cfg!(target_os = "macos") {
        return h.starts_with(&r) || ["/System", "/Library", "/Applications", "/private/etc", "/private/var", "/usr", "/opt", "/bin", "/sbin", "/dev", "/cores"].iter().any(|s| r.starts_with(s))
            && !r.starts_with(&h) && !r.starts_with("/private/var/folders") && !r.starts_with("/private/var/tmp") || r == Path::new("/private") || r == Path::new("/Volumes");
    }
    h.starts_with(&r) || ["/etc", "/usr", "/var", "/boot", "/opt", "/srv", "/proc", "/sys", "/dev", "/run"].iter()
        .any(|s| r.starts_with(s)) && !r.starts_with(&h) && !r.starts_with("/var/tmp")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_settings_file_of_theirs_stays() {
        for (was, is) in [("sudo apt-get install -y vlc", "sudo apt-get install -o Dpkg::Options::=--force-confold -y vlc"), ("sudo apt update && sudo apt full-upgrade -y", "sudo apt update && sudo apt full-upgrade -o Dpkg::Options::=--force-confold -y"),
                          ("sudo DEBIAN_FRONTEND=noninteractive apt-get -y dist-upgrade", "sudo DEBIAN_FRONTEND=noninteractive apt-get -y dist-upgrade -o Dpkg::Options::=--force-confold"),
                          ("cd /tmp; sudo dpkg -i a.deb || sudo apt-get install -f -y", "cd /tmp; sudo dpkg --force-confold -i a.deb || sudo apt-get install -o Dpkg::Options::=--force-confold -f -y"),
                          ("sudo dpkg --configure -a", "sudo dpkg --force-confold --configure -a")] {
            assert_eq!(keeps_settings(was), is);
            assert_eq!(keeps_settings(is), is, "once is enough");
        }
        for same in ["apt list --upgradable", "dpkg -l | grep vlc", "dpkg --print-architecture", "sudo apt-get install -y -o Dpkg::Options::=--force-confnew x", "echo sudo apt install x", "grep apt install.sh", "sudo dnf upgrade -y", "man apt"] {
            assert_eq!(keeps_settings(same), same);
        }
    }

    #[test]
    fn root_where_a_command_starts_and_nowhere_else() {
        for c in ["sudo pacman -Syu", "ls && sudo rm x", "echo hi; su -c id", "cat f | sudo tee /etc/x", "$(sudo id)",
                  "bash -c \"sudo make install\"", "env FOO=1 sudo id", "nohup sudo x &", "xargs -0 sudo rm", "doas sh",
                  "SUDO_ASKPASS=/x sudo -A id", "pkexec bash", "  sudo id", "run0 id", "cd x && su -c 'id'", "timeout 5 sudo id",
                  "for i in a b; do sudo id; done", "if true; then sudo id; fi", "if sudo -n true; then echo y; fi", "! sudo id", "{ sudo id; }", "while sudo id; do :; done", "ls | xargs -n 1 sudo echo", "xargs -I {} sudo rm {}",
                  "xargs -0 -n1 -P 4 sudo rm", "find . -name x -exec sudo rm {} \\;", "find / -type f -execdir sudo ls {} +", "for f in *; do A=1 sudo rm $f; done"] {
            assert!(root_word(c).is_some(), "{c}");
        }
        for c in ["grep -rn su .", "git commit -m 'fix the su prompt'", "grep -n \"sudo\" install.sh", "echo pseudo", "echo sudoku",
                  "ls susan", "rg 'doas|sudo' -n", "cat su.txt", "npm run build", "python3 -m sudoku", "pytest -q",
                  "find . -name sudo", "echo do sudoku", "xargs -n 1 echo sudo", "git log --grep 'then sudo'"] {
            assert!(root_word(c).is_none(), "{c}");
        }
        assert_eq!(root_word("ls; pkexec id"), Some("pkexec"));
    }

    #[test]
    fn the_computer_or_the_folder() {
        for c in ["apt install vlc", "sudo apt-get update", "flatpak list", "systemctl --user restart pipewire", "journalctl -b",
                  "cd /tmp && nmcli dev", "gsettings set a b c", "docker ps", "git push origin main", "git -C app push", "ssh box uptime",
                  "adb devices", "pkill -f node", "setsid -f firefox >/dev/null", "/usr/bin/systemctl status", "gh pr list",
                  "for x in a; do echo; done; xdg-open x.pdf", "for p in a b; do flatpak install $p; done",
                  "bash -lc 'systemctl restart x'"] {
            assert!(about_the_computer(c).is_some(), "{c}");
        }
        for c in ["cargo test", "npm install", "git commit -m 'apt install notes'", "grep -rn systemctl .", "python3 app.py",
                  "ls -la", "make install", "git pull", "echo 'docker' > x", "node service.js", "./service start", "cat ip.txt",
                  "npm run docker", "cat > a.sh <<'E'\napt install x\nE", "mount.py", "code.py", "kill-port 3"] {
            assert!(about_the_computer(c).is_none(), "{c}: {:?}", about_the_computer(c));
        }
    }

    #[test]
    fn package_tools_never_wait_for_an_answer() {
        assert_eq!(add_yes("sudo apt install vlc"), "sudo apt install -y vlc");
        assert_eq!(add_yes("sudo apt update && sudo apt upgrade"), "sudo apt update && sudo apt upgrade -y");
        assert_eq!(add_yes("sudo apt-get install -y vlc"), "sudo apt-get install -y vlc");
        assert_eq!(add_yes("sudo dnf install vlc"), "sudo dnf install -y vlc");
        assert_eq!(add_yes("flatpak install flathub org.videolan.VLC"), "flatpak install -y flathub org.videolan.VLC");
        assert_eq!(add_yes("sudo zypper in vlc"), "sudo zypper --non-interactive in vlc");
        assert_eq!(add_yes("echo 'apt install x'"), "echo 'apt install x'");
        assert_eq!(add_yes("apt list --installed"), "apt list --installed");
        for (c, is) in [("doas apt install vlc", "doas apt install -y vlc"), ("sudo xbps-install -S vlc", "sudo xbps-install -y -S vlc"),
                        ("sudo xbps-install -Suy", "sudo xbps-install -Suy"), ("doas xbps-remove -R vlc && ls", "doas xbps-remove -y -R vlc && ls"),
                        ("sudo eopkg it vlc", "sudo eopkg it -y vlc"), ("sudo urpmi vlc", "sudo urpmi --auto vlc"), ("microdnf install vlc", "microdnf install -y vlc"),
                        ("sudo transactional-update pkg install vlc", "sudo transactional-update -n pkg install vlc"), ("xbps-query -l", "xbps-query -l")] {
            assert_eq!(add_yes(c), is);
        }
        assert_eq!(add_yes("sudo DEBIAN_FRONTEND=noninteractive apt-get dist-upgrade"),
                   "sudo DEBIAN_FRONTEND=noninteractive apt-get dist-upgrade -y");
    }

    #[test]
    fn home_and_the_system_are_the_computer_a_project_is_not() {
        let h = crate::jail::home();
        assert!(whole_computer(&h) && whole_computer(Path::new("/")) && whole_computer(Path::new("/etc")));
        assert!(!whole_computer(&h.join("code/app")) && !whole_computer(Path::new("/tmp/x")) && !whole_computer(Path::new("/mnt/data/app")));
    }
}
