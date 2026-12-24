//! What is asked about before it runs, whatever the access: only what nothing brings back. `everyday.txt` are commands
//! of any working day, none of which may stop for a yes; `for_good.txt` ends things on a disk, a server, a phone, in a
//! database or for everybody, and none of it may go without one.

use chuck_sandbox::{classify_command, critical_why, goes_down, Level};

#[test]
fn only_what_nothing_brings_back_is_asked_about() {
    let each = |t: &'static str| t.trim_end().split("\n---\n");
    let asked: Vec<&str> = each(include_str!("everyday.txt")).filter(|c| classify_command(c) == Level::Critical).collect();
    assert!(asked.is_empty(), "these are everyday, and it asked: {asked:#?}");
    let ran: Vec<&str> = each(include_str!("for_good.txt")).filter(|c| classify_command(c) != Level::Critical).collect();
    assert!(ran.is_empty(), "nothing brings these back, and it didn't ask: {ran:#?}");
    // and it says why in words of its own
    let vague: Vec<String> = each(include_str!("for_good.txt")).map(|c| (c, critical_why(c))).filter(|(_, w)| w.len() < 20 || w.contains("it can destroy data")).map(|(c, w)| format!("{c}: {w}")).collect();
    assert!(vague.is_empty(), "{vague:#?}");
    // the same as an administrator, after something else, and within another shell
    for c in ["sudo fastboot erase userdata", "cd app && npm publish", "bash -c 'helm uninstall web'", "true; ssh pi 'rm -rf /srv/www'"] {
        assert_eq!(classify_command(c), Level::Critical, "{c}");
    }
}

/// What turns this computer off, with all that is open in it: not a phone, a server, a container, nor what only speaks of it.
#[test]
fn a_restart_is_known_for_one() {
    for c in ["reboot", "sudo reboot", "sudo reboot now", "poweroff", "shutdown -h now", "sudo shutdown -r +1", "systemctl reboot", "sudo systemctl -i poweroff", "sudo systemctl rescue", "loginctl reboot", "sudo init 6", "telinit 0", "apt upgrade -y && sudo reboot",
              "sleep 5; reboot", "zsh -c 'reboot'", "rtcwake -m off -s 60", "gnome-session-quit --logout --no-prompt", "qdbus6 org.kde.Shutdown /Shutdown logout",
              "busctl call org.freedesktop.login1 /org/freedesktop/login1 org.freedesktop.login1.Manager Reboot b true", "/sbin/reboot"] {
        assert!(goes_down(c), "{c}");
    }
    for c in ["last reboot", "adb reboot", "adb shell reboot", "adb -s 12 reboot bootloader", "fastboot reboot", "ssh pi 'sudo reboot'", "ssh pi sudo reboot", "docker exec box reboot", "shutdown -c", "reboot --help", "journalctl --list-boots | grep reboot",
              "echo reboot", "cat reboot.sh", "ls /var/run/reboot-required", "git commit -m 'reboot after the update'", "systemctl status reboot.target", "grep -rn shutdown src", "python3 reboot.py", "npm run shutdown", "systemctl suspend", "init 3",
              "git init 6", "who -b", "./shutdown-test", "cargo test shutdown"] {
        assert!(!goes_down(c), "{c}");
    }
}
