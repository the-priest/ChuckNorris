//! Does a command only look at a device, or change it?

use crate::{Device, Os};
use std::sync::OnceLock;

fn rx(slot: &'static OnceLock<regex::Regex>, p: &str) -> &'static regex::Regex {
    slot.get_or_init(|| regex::Regex::new(p).expect("valid regex"))
}

/// "" when it only looks; else why it might not.
pub fn problem(dev: &Device, cmd: &str) -> String {
    match dev.os {
        Os::Windows => windows(cmd),
        Os::Android => android(cmd),
        _ => chuck_daemon::read_only_problem(cmd, true),
    }
}

/// PowerShell: only commands that get, sort and show, and the classic ones.
fn windows(cmd: &str) -> String {
    static BAD: OnceLock<regex::Regex> = OnceLock::new();
    static VERB: OnceLock<regex::Regex> = OnceLock::new();
    if rx(&BAD, r"(?i)>|`|\.\s*\w+\s*\(|::|\biex\b|\$\(|@\(|&\s*[\w$'\x22(]|-(?:OutFile|FilePath|Wait|EncodedCommand)\b").is_match(cmd) {
        return "it could write a file or run something else".into();
    }
    let verb = rx(&VERB, r"(?i)^(?:(?:get|select|where|sort|measure|format|test|convertto|group|resolve|compare)-[a-z]+|out-(?:string|host)|foreach-object|\?|%|ipconfig(?:\s*/all)?$|systeminfo|tasklist|whoami|hostname|ver|netstat|driverquery|\$[\w.]+|['\x22\d-])");
    for seg in cmd.split(['|', ';', '\n', '{', '}', '(', ')', '=']).map(str::trim).filter(|s| !s.is_empty()) {
        if !verb.is_match(seg) {
            return format!("`{}` may change it", seg.chars().take(40).collect::<String>());
        }
    }
    String::new()
}

/// Android's own tools that show, beside what any Unix has.
fn android(cmd: &str) -> String {
    static SHOW: OnceLock<regex::Regex> = OnceLock::new();
    let show = rx(&SHOW, concat!(r"^\s*(?:dumpsys(?:\s+[a-z._]+)?(?:\s+(?:-a|-h|--list|-l|[a-z][A-Za-z0-9._]*))*|getprop(?:\s+[\w.\-]+)?|",
        r"pm\s+(?:list|path|dump|get-\S+)(?:\s+[\w.\-:]+)*|settings\s+(?:get|list)(?:\s+\w+)+|logcat\s+-d(?:\s+[\w*:.\-]+)*|wm\s+(?:size|density)|",
        r"cmd\s+package\s+(?:list|resolve-activity)(?:\s+[\w.\-:]+)*|am\s+(?:stack\s+list|get-\S+)|service\s+list|ime\s+list(?:\s+-\w)*|",
        r"content\s+query\s+--uri\s+content://settings/\S+|top\s+-(?:b\s+-)?n\s*1(?:\s+-\w+(?:\s+\d+)?)*|ps(?:\s+-\w+)*|df(?:\s+[\w/.\-]+)*)\s*$"));
    if cmd.contains(['>', '`', '\\']) || cmd.contains("$(") {
        return chuck_daemon::read_only_problem(cmd, true);
    }
    // what's left once its own tools are taken out goes to the policy for any shell
    let rest: Vec<String> = cmd.split("&&").flat_map(|s| s.split([';', '\n'])).map(|line| line.split('|').map(|seg|
        if show.is_match(seg) { "echo ok".to_string() } else { seg.to_string() }).collect::<Vec<_>>().join("|"))
        .filter(|l| !l.trim().is_empty()).collect();
    chuck_daemon::read_only_problem(&rest.join("\n"), true)
}

/// Can it destroy what nothing brings back?
pub fn critical(dev: &Device, cmd: &str) -> bool {
    static R: OnceLock<regex::Regex> = OnceLock::new();
    if chuck_sandbox::classify_command(cmd) == chuck_sandbox::Level::Critical {
        return true;
    }
    match dev.os {
        Os::Windows => rx(&R, r"(?i)format-volume|clear-disk|initialize-disk|remove-partition|\bdiskpart\b|\bformat\s+[a-z]:|remove-item\b.*-recurse.*(?:[a-z]:\\(?:\s|$|users|windows)|\$env:|~)|\bcipher\s+/w|bcdedit|vssadmin\s+delete|reset-computermachinepassword").is_match(cmd),
        Os::Android => {
            static A: OnceLock<regex::Regex> = OnceLock::new();
            rx(&A, r"(?i)master_clear|factory.?reset|\bwipe\b|recovery\s+--wipe|rm\s+-\w*r\w*\s+(?:/sdcard|/storage\S*|/data\S*|/)\s*(?:\*|/\*)?\s*$|pm\s+clear\b|\bdd\b|flash|content\s+delete").is_match(cmd)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn looking_is_told_from_changing_on_every_system() {
        let win = Device::ssh("w", "h", None, Os::Windows);
        for ok in ["Get-Process | Sort-Object CPU -Descending | Select-Object -First 5", "ipconfig /all", "systeminfo",
                   "Get-Service | Where-Object { $_.Status -eq 'Stopped' }"] {
            assert_eq!(problem(&win, ok), "", "{ok}");
        }
        for bad in ["Stop-Process -Name x", "Get-Process | Stop-Process", "Get-Item x > y", "rm x", "(Get-Process x).Kill()", "iex $x",
                    "Get-Process | % { Remove-Item $_ }", "& calc.exe", "Get-Content (Remove-Item x)", "ipconfig /release",
                    "$x = Restart-Computer", "Set-Item x"] {
            assert_ne!(problem(&win, bad), "", "{bad}");
        }
        let phone = Device::adb("p", "ABC", "");
        for ok in ["dumpsys battery", "getprop ro.build.version.release", "pm list packages -3 | wc -l", "df -h /data; ps -A",
                   "logcat -d -t 100", "settings get secure enabled_accessibility_services"] {
            assert_eq!(problem(&phone, ok), "", "{ok}");
        }
        for bad in ["pm uninstall com.x", "settings put global x 1", "rm -r /sdcard/x", "input tap 1 2", "pm list packages; reboot",
                    "dumpsys battery set level 5", "am start -a x", "wm size 100x100", "getprop $(reboot)"] {
            assert_ne!(problem(&phone, bad), "", "{bad}");
        }
        assert!(critical(&phone, "rm -rf /sdcard/*") && critical(&phone, "pm clear com.whatsapp") && !critical(&phone, "rm /sdcard/a.jpg"));
        assert!(critical(&win, "Format-Volume -DriveLetter D") && !critical(&win, "Restart-Service x"));
        let pc = Device::ssh("l", "h", None, Os::Linux);
        assert_eq!(problem(&pc, "systemctl --failed; df -h"), "");
        assert_ne!(problem(&pc, "sudo systemctl restart x"), "");
    }
}
