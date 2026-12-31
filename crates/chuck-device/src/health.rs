//! What's wrong with a device and what's fine, by plain code: a fixed set of
//! questions asked of it, and fixed rules for the answers. No model, no
//! cost, nothing changed, the same answer every time.

use crate::reach::{quote, Hands};
use crate::{Device, Link, Os};
use serde::{Deserialize, Serialize};
use std::time::Duration;

const UNIX: &str = include_str!("probes/unix.sh");
const ANDROID: &str = include_str!("probes/android.sh");
const WINDOWS: [&str; 2] = [include_str!("probes/windows1.ps1"), include_str!("probes/windows2.ps1")];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// Needs doing now.
    Bad,
    /// Worth doing.
    Warn,
    Good,
    /// Neither: a fact.
    Info,
}

impl Level {
    pub fn mark(self) -> &'static str {
        match self { Level::Bad => "✗", Level::Warn => "!", Level::Good => "✓", Level::Info => "·" }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Finding {
    pub level: Level,
    /// What, in a few words.
    pub title: String,
    #[serde(default)]
    pub detail: String,
    /// What to do about it, as a request Chuck can be given.
    #[serde(default)]
    pub fix: String,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Report {
    pub device: String,
    /// What it is ("CachyOS on LENOVO …").
    pub what: String,
    pub when: String,
    pub findings: Vec<Finding>,
}

impl Report {
    pub fn count(&self, l: Level) -> usize {
        self.findings.iter().filter(|f| f.level == l).count()
    }

    /// The verdict in a line.
    pub fn verdict(&self) -> String {
        let (bad, warn, good) = (self.count(Level::Bad), self.count(Level::Warn), self.count(Level::Good));
        let n = |n: usize, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
        let good = if good == 1 { "1 check is fine".to_string() } else { format!("{good} checks are fine") };
        match (bad, warn) {
            (0, 0) => if good.starts_with("1 ") { format!("{good}.") } else { format!("All {good}.") },
            (0, w) => format!("Nothing is broken; {} worth a look. {good}.", n(w, "thing is", "things are")),
            (b, 0) => format!("{} fixing. {good}.", n(b, "thing needs", "things need")),
            (b, w) => format!("{} fixing and {} worth a look. {good}.", n(b, "thing needs", "things need"),
                              n(w, "is", "are")),
        }
    }

    /// For reading: worst first.
    pub fn text(&self) -> String {
        let mut out = vec![format!("{} — {}", self.device, self.what), self.verdict(), String::new()];
        for f in &self.findings {
            out.push(format!("{} {}{}", f.level.mark(), f.title, if f.detail.is_empty() { String::new() } else { format!(": {}", f.detail) }));
            if !f.fix.is_empty() && f.level <= Level::Warn {
                out.push(format!("    → {}", f.fix));
            }
        }
        out.join("\n")
    }

    /// What `fix` hands to the agent: only what's wrong.
    pub fn task(&self) -> String {
        let wrong: Vec<String> = self.findings.iter().filter(|f| f.level <= Level::Warn)
            .map(|f| format!("- {}{}{}", f.title, if f.detail.is_empty() { String::new() } else { format!(": {}", f.detail) },
                             if f.fix.is_empty() { String::new() } else { format!(" (idea: {})", f.fix) })).collect();
        wrong.join("\n")
    }

    /// "Fix it", as the agent hears it. None: nothing is wrong.
    pub fn request(&self, dev: &Device) -> Option<String> {
        let wrong = self.task();
        (!wrong.is_empty()).then(|| dev.ask(&format!("A health check found this. Fix what can be fixed, one thing at a time, checking each \
            after; for what can't be (failing hardware, a choice that is mine), say what I should do:\n{wrong}")))
    }
}

/// So many whole ones: "1 day", "5 days".
fn many(n: f64, what: &str) -> String {
    format!("{n:.0} {what}{}", if n.round() == 1.0 { "" } else { "s" })
}

fn gb(kb: f64) -> String {
    if kb >= 1048576.0 * 1000.0 { format!("{:.1} TB", kb / 1048576.0 / 1024.0) } else if kb >= 1048576.0 { format!("{:.0} GB", kb / 1048576.0) }
    else { format!("{:.0} MB", kb / 1024.0) }
}

/// The rules: a probe's lines to findings. What a device says is data: it is
/// only ever compared and shown.
pub fn judge(name: &str, text: &str) -> Result<Report, String> {
    let clean = |s: &str| s.chars().filter(|c| !c.is_control()).take(200).collect::<String>().trim().to_string();
    let lines: Vec<Vec<String>> = text.lines().map(|l| l.trim_end().split('|').map(clean).collect::<Vec<_>>())
        .filter(|v: &Vec<String>| v.len() > 1).collect();
    if !lines.iter().any(|v| v[0] == "chuck-check") {
        return Err("that isn't a health check's output".into());
    }
    let of = |k: &'static str| lines.iter().filter(move |v| v[0] == k);
    let s = |v: &Vec<String>, i: usize| v.get(i).cloned().unwrap_or_default();
    let n = |v: &Vec<String>, i: usize| v.get(i).and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0);
    let one = |k: &'static str| of(k).next().cloned();
    let mut f: Vec<Finding> = Vec::new();
    let mut say = |level, title: String, detail: String, fix: &str| f.push(Finding { level, title, detail, fix: fix.into() });
    let list = |k: &'static str, at: usize| of(k).map(|v| s(v, at)).filter(|x| !x.is_empty()).collect::<Vec<_>>();
    use Level::*;

    let mut full = false;
    let mut shown = std::collections::HashSet::new();
    for v in of("disk") {
        let (used, free) = (n(v, 3), n(v, 4));
        if used + free < 400_000.0 || !shown.insert(s(v, 5)) {
            continue; // a boot partition, an image, the same disk mounted twice
        }
        let pct = used * 100.0 / (used + free);
        let detail = format!("{pct:.0}% full, {} free", gb(free));
        let level = if pct >= 95.0 || free < 2_000_000.0 { Bad } else if pct >= 88.0 { Warn } else { Good };
        full |= level != Good;
        say(level, format!("Disk {}", s(v, 1)), detail, "find what takes the space and free what's safe to remove");
    }
    for v in of("inodes") {
        say(if n(v, 2) >= 97.0 { Bad } else { Warn }, format!("Disk {} is running out of file slots", s(v, 1)), format!("{}% used", s(v, 2)),
            "find the folder with a huge number of small files");
    }
    for v in of("readonly") {
        say(Bad, format!("{} is mounted read-only", if s(v, 1) == "/" { "The system disk".into() } else { s(v, 1) }),
            "Linux does that when a disk or its file system has errors".into(), "read the kernel log for disk errors, save important files first, then check the file system");
    }
    for v in of("smart") {
        match s(v, 2).as_str() {
            "FAILED" => say(Bad, format!("Drive {} says it is failing", s(v, 1)), "its own self-check failed".into(), "back up everything on it now, then replace it"),
            "ok" => say(Good, format!("Drive {} is healthy", s(v, 1)), String::new(), ""),
            _ => say(Info, format!("Drive {}'s health wasn't readable", s(v, 1)), "that needs administrator rights".into(), ""),
        }
    }
    if one("raid").is_some() {
        say(Bad, "A RAID array is degraded".into(), "a drive dropped out of it".into(), "find which drive dropped out of the RAID array and why");
    }
    if let Some(v) = one("mem") {
        let (total, avail, swap, sfree) = (n(&v, 1), n(&v, 2), n(&v, 3), n(&v, 4));
        if total > 0.0 {
            let pct = avail * 100.0 / total;
            let top = of("topmem").map(|t| format!("{} {}", s(t, 2), gb(n(t, 1)))).collect::<Vec<_>>().join(", ");
            let tight = pct < 8.0 || pct < 15.0 && swap > 0.0 && sfree / swap < 0.2;
            say(if tight { Bad } else if pct < 15.0 { Warn } else { Good }, "Memory".into(),
                format!("{} of {} available{}", gb(avail), gb(total), if top.is_empty() { String::new() } else { format!("; most used by {top}") }),
                "see what uses the memory and whether it should");
        }
    }
    if let Some(v) = one("load") {
        let (l, c) = (n(&v, 1), n(&v, 2).max(1.0));
        let top = of("topcpu").map(|t| format!("{} {}%", s(t, 2), s(t, 1))).collect::<Vec<_>>().join(", ");
        say(if l > c * 2.0 { Warn } else { Good }, "Processor".into(), if l > c * 2.0 { format!("busy: load {l} on {c} cores{}", if top.is_empty() { String::new() } else { format!(" ({top})") }) }
            else { format!("load {l} on {c} cores{}", if top.is_empty() { String::new() } else { format!("; busiest now: {top} (100% is one core)") }) }, "find what keeps the processor busy");
    }
    if let Some(v) = of("temp").max_by(|a, b| n(a, 2).total_cmp(&n(b, 2))) {
        let (t, crit) = (n(v, 2), n(v, 3));
        let hot = if crit > 60.0 { crit - 5.0 } else { 95.0 };
        say(if t >= hot { Bad } else if t >= hot - 8.0 { Warn } else { Good }, "Temperature".into(), format!("{t:.0} °C at the hottest ({})", s(v, 1)),
            "find what heats it (load, fans, dust) and check the fans turn");
    }
    if let Some(v) = one("battery") {
        let (fullc, design) = (n(&v, 3), n(&v, 4));
        let cycles = if s(&v, 5).is_empty() || s(&v, 5) == "0" { String::new() } else { format!(", {} cycles", s(&v, 5)) };
        if fullc > 0.0 && design > 0.0 {
            let h = (fullc * 100.0 / design).min(100.0);
            say(if h < 60.0 { Warn } else { Good }, "Battery".into(), format!("holds {h:.0}% of what it did new{cycles}"), "limit charging to 80%, and plan to replace the battery");
        } else {
            say(Info, "Battery".into(), format!("{}% charged", s(&v, 1)), "");
        }
    }
    if let Some(v) = one("battery-mac") {
        say(if s(&v, 1) == "Normal" { Good } else { Warn }, "Battery".into(), format!("{}, holds {}%, {} cycles", s(&v, 1), s(&v, 2), s(&v, 3)), "have the battery checked");
    }
    for (k, whose) in [("failed", "system"), ("failed-user", "user")] {
        let l = list(k, 1);
        if !l.is_empty() {
            say(Warn, format!("{} {whose} service{} failed", l.len(), if l.len() == 1 { "" } else { "s" }), l.join(", "), "read each failed service's log, find the cause and fix it");
        }
    }
    if of("failed").next().is_none() && one("boot").is_some() {
        say(Good, "Services".into(), "none failed".into(), "");
    }
    if let Some(v) = one("boot") {
        let secs: f64 = s(&v, 1).split_whitespace().filter_map(|w| w.strip_suffix("min").and_then(|m| m.parse::<f64>().ok()).map(|m| m * 60.0)
            .or_else(|| w.strip_suffix("ms").and_then(|m| m.parse::<f64>().ok()).map(|m| m / 1000.0)).or_else(|| w.strip_suffix('s').and_then(|m| m.parse::<f64>().ok()))).sum();
        if secs > 90.0 {
            say(Warn, "Starting up is slow".into(), s(&v, 1), "find what slows the start (systemd-analyze blame and critical-chain)");
        }
    }
    for v in of("device-error") {
        say(Warn, format!("Device problem: {}", s(v, 1)), "Windows reports it isn't working".into(), "find out why this device fails and get the right driver");
    }
    for v in of("kernel-error") {
        let t = s(v, 2);
        let disk = ["I/O error", "fs error", "BTRFS", "ata", "nvme"].iter().any(|k| t.contains(k)) && !t.contains("segfault");
        say(if disk { Bad } else { Warn }, if disk { "Disk errors in the system log".into() } else if t.to_lowercase().contains("out of memory") { "It ran out of memory".into() }
            else { "Errors in the system log".into() }, format!("{}× this week: {t}", s(v, 1)),
            if disk { "back up first, then find which drive and whether it's the drive or its cable" } else { "find the cause of this error" });
    }
    for v in of("crit") {
        say(Warn, "Critical message since start-up".into(), format!("{}×: {}", s(v, 1), s(v, 2)), "find what this message means and fix its cause");
    }
    let crashes: Vec<String> = of("crash").map(|v| format!("{} ({}×)", s(v, 2), s(v, 1))).collect();
    if !crashes.is_empty() {
        say(Warn, "Programs crashed this week".into(), crashes.join(", "), "find why it crashes");
    }
    if let Some(v) = one("updates") {
        let (k, sec) = (n(&v, 1), n(&v, 3));
        let how = if s(&v, 2) == "pacman-stale" { " (as of the last sync; `pacman-contrib` gives an exact count)" } else { "" };
        if k == 0.0 { say(Good, "Updates".into(), format!("nothing waiting{how}"), "") } else {
            say(if sec > 0.0 || k > 150.0 { Warn } else { Info }, "Updates".into(), format!("{k:.0} waiting{}{how}", if sec > 0.0 { format!(", {sec:.0} of them for security") } else { String::new() }), "install the updates");
        }
    }
    if let Some(v) = one("reboot") {
        say(Warn, "It needs a restart".into(), s(&v, 1), "tell the user to restart when it suits them");
    }
    if let Some(v) = one("patched").filter(|v| n(v, 1) > 0.0) {
        let d = n(&v, 1);
        say(if d > 60.0 { Warn } else { Good }, "Windows updates".into(), format!("last one {} ago", many(d, "day")), "run Windows Update");
    }
    if let Some(v) = one("lock") {
        say(Warn, "The package manager is locked".into(), format!("{} was left behind", s(&v, 1)), "make sure no package manager runs, then remove the lock file");
    }
    if one("broken").is_some() {
        say(Bad, "Some packages are half installed".into(), String::new(), "repair them: dpkg --configure -a, then apt -f install");
    }
    let new = list("pacnew", 1);
    if !new.is_empty() {
        say(Warn, "Updated settings files wait to be merged".into(), new.join(", "), "merge each .pacnew into the file in use, keeping the user's changes");
    }
    if let Some(v) = one("orphans").filter(|v| n(v, 1) > 20.0) {
        say(Info, "Packages nothing needs any more".into(), s(&v, 1), "remove the orphaned packages");
    }
    for v in of("big") {
        say(if full { Warn } else { Info }, format!("{} is big", s(v, 1)), gb(n(v, 2)), "clear what's safe to clear in it");
    }
    if let Some(v) = one("dns") {
        let up = one("gateway").is_none_or(|g| !s(&g, 1).is_empty());
        if s(&v, 1) == "ok" { say(Good, "Internet".into(), "reachable".into(), "") } else {
            say(Bad, "No internet".into(), if up { "names don't resolve: the network is up, but DNS or the way out isn't".into() } else { "it isn't connected to any network".into() }, "find where the connection breaks: adapter, router, DNS");
        }
    }
    if let Some(v) = one("clock").filter(|v| s(v, 1) == "no") {
        let _ = v;
        say(Warn, "The clock isn't synced".into(), "a wrong clock breaks logins and secure pages".into(), "turn on time sync (timedatectl set-ntp true)");
    }
    let open: Vec<String> = list("open", 1);
    if let Some(v) = one("firewall") {
        if s(&v, 1) == "none" {
            say(if open.is_empty() { Info } else { Warn }, "No firewall is on".into(), if open.is_empty() { "nothing listens to the network either".into() } else { format!("and these ports answer the network: {}", open.join(", ")) },
                "turn a firewall on, keeping open only what's used");
        } else {
            say(Good, "Firewall".into(), format!("{} is on", s(&v, 1)), "");
        }
    }
    if let Some(v) = one("sshd") {
        let c = s(&v, 1);
        if c.contains("permitrootlogin=yes") {
            say(Bad, "Anyone who guesses root's password gets in over SSH".into(), "PermitRootLogin is on".into(), "set PermitRootLogin no and reload sshd");
        } else if !c.contains("passwordauthentication=no") {
            say(Warn, "SSH takes passwords".into(), "keys can't be guessed; passwords can".into(), "after making sure a key works: PasswordAuthentication no");
        }
    }
    for v in of("root-twin") {
        say(Bad, format!("A second all-powerful account: {}", s(v, 1)), "it has user id 0 like root; a common trick of intruders".into(), "find out where this account came from");
    }
    for v in of("open-path") {
        say(Bad, format!("Anyone can put programs in {}", s(v, 1)), "it's in PATH and writable by every user".into(), "take write permission away from others");
    }
    for v in of("loose-key") {
        say(Warn, "A private key others can read".into(), s(v, 1), "chmod 600 the key");
    }
    match one("encrypted").map(|v| s(&v, 1)).as_deref() {
        Some("On" | "encrypted") => say(Good, "Storage is encrypted".into(), String::new(), ""),
        Some("Off" | "unencrypted") => say(Warn, "Storage isn't encrypted".into(), "whoever takes it can read it".into(), "turn on disk encryption (FileVault, BitLocker)"),
        _ => {}
    }
    if one("sip").is_some_and(|v| s(&v, 1) == "disabled") {
        say(Warn, "System Integrity Protection is off".into(), String::new(), "turn SIP back on from Recovery (csrutil enable)");
    }
    if let Some(v) = one("defender") {
        let on = s(&v, 1).eq_ignore_ascii_case("true");
        say(if !on { Bad } else if n(&v, 2) > 7.0 { Warn } else { Good }, "Antivirus".into(), if on { format!("Defender is on, definitions {} old", many(n(&v, 2), "day")) } else { "Defender's live protection is off".into() },
            "turn on real-time protection and update the definitions");
    }
    for v in of("threat") {
        say(Bad, format!("Malware found: {}", s(v, 1)), "Defender lists it as active".into(), "remove it with a full Defender scan");
    }
    // phones
    if let Some(v) = one("patch") {
        // "2026-01-05": how old, by the month
        let age = months(&s(&v, 1));
        say(match age { Some(a) if a > 12 => Bad, Some(a) if a > 4 => Warn, Some(_) => Good, None => Info }, "Security updates".into(),
            format!("last patched {}{}", s(&v, 1), age.filter(|a| *a > 4).map(|a| format!(", {a} months ago")).unwrap_or_default()), "Settings › System › Software update");
    }
    if let Some(v) = one("phone-health") {
        let (ok, word) = match s(&v, 1).as_str() { "2" => (true, "good"), "3" => (false, "overheating"), "4" => (false, "dead"), "5" => (false, "over voltage"), "7" => (false, "cold"), _ => (true, "unknown") };
        let temp = one("phone-temp").map(|t| format!(", {:.0} °C", n(&t, 1) / 10.0)).unwrap_or_default();
        say(if ok { Good } else { Bad }, "Battery".into(), format!("{word}{temp}, {}% charged", one("phone-level").map(|l| s(&l, 1)).unwrap_or_default()), "find what heats or drains it");
    }
    if let Some(v) = one("ios-battery") {
        say(if n(&v, 1) < 80.0 { Warn } else { Good }, "Battery".into(), format!("holds {}% of what it did new, {} cycles", s(&v, 1), s(&v, 2)), "have the battery replaced");
    }
    let acc = list("accessibility", 1);
    if !acc.is_empty() {
        say(Warn, "Apps that can see and press everything".into(), acc.join(", "), "check each is one the user turned on; spyware uses this permission");
    }
    let side: Vec<String> = list("sideloaded", 1);
    if !side.is_empty() {
        say(if side.len() > 3 { Warn } else { Info }, format!("{} apps from outside a store", side.len()), side.iter().take(12).cloned().collect::<Vec<_>>().join(", "), "check the user knows each of these apps");
    }
    let adm = list("admin", 1);
    if !adm.is_empty() {
        say(Info, "Apps that manage the phone".into(), adm.join(", "), "");
    }
    if one("verity").is_some_and(|v| matches!(s(&v, 1).as_str(), "orange" | "red")) {
        say(Warn, "The bootloader is unlocked".into(), "fine if that was on purpose; otherwise the system may have been changed".into(), "");
    }
    if one("play-protect").is_some_and(|v| s(&v, 1) == "-1") {
        say(Warn, "Play Protect is off".into(), String::new(), "turn it on: Play Store › Play Protect");
    }
    if let Some(v) = one("uptime") {
        let d = n(&v, 1) / 86400.0;
        say(if d > 60.0 { Warn } else { Info }, "Running since".into(), if d < 1.0 { many(n(&v, 1) / 3600.0, "hour") } else { many(d, "day") }, "restart it: updates to the system only take effect then");
    }
    f.sort_by_key(|x| x.level);
    let what = [one("os").map(|v| s(&v, 1)), one("model").map(|v| s(&v, 1))].into_iter().flatten().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" on ");
    Ok(Report { device: name.into(), what, when: chuck_store::ledger::local_stamp("%Y-%m-%d %H:%M"), findings: f })
}

/// Months from a date (`YYYY-MM-…`) to now.
fn months(date: &str) -> Option<i64> {
    let ym = |s: &str| Some((s.get(..4)?.parse::<i64>().ok()?, s.get(5..7)?.parse::<i64>().ok()?));
    let ((y, m), (ny, nm)) = (ym(date)?, ym(&chuck_store::ledger::local_stamp("%Y-%m"))?);
    Some((ny - y) * 12 + nm - m)
}

/// An iPhone says a few things over USB.
fn iphone(udid: &str) -> String {
    let q = quote(udid);
    format!("echo 'chuck-check|ios'; i() {{ ideviceinfo -u {q} \"$@\" 2>/dev/null; }}; \
        echo \"os|iOS $(i -k ProductVersion)|ios|\"; echo \"model|$(i -k ProductType)\"; \
        i -q com.apple.disk_usage | awk '/^TotalDataCapacity/{{t=$2}}/^AmountDataAvailable/{{a=$2}}END{{if(t)print \"disk|/data|\"int(t/1024)\"|\"int((t-a)/1024)\"|\"int(a/1024)\"|data\"}}'; \
        idevicediagnostics -u {q} ioregentry AppleSmartBattery 2>/dev/null | tr -d '\\n\\t' | sed -n 's/.*<key>CycleCount<.key><integer>\\([0-9]*\\).*<key>DesignCapacity<.key><integer>\\([0-9]*\\).*<key>NominalChargeCapacity<.key><integer>\\([0-9]*\\).*/\\1 \\2 \\3/p' | \
        awk '{{print \"ios-battery|\"int($3*100/$2)\"|\"$1}}'; echo 'end|'")
}

/// Check a device: asks it everything, says what's wrong and what's fine.
pub fn check(dev: &Device, stop: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>) -> Result<Report, String> {
    let hands = Hands { dev, stop, timeout: Duration::from_secs(75) };
    let text = match (&dev.link, dev.os) {
        (Link::Ios { udid }, _) => {
            let this = Device::this();
            Hands { dev: &this, stop: hands.stop.clone(), timeout: hands.timeout }.run(&iphone(udid))?.output
        }
        (_, Os::Android) => hands.run(ANDROID)?.output,
        // (commands for this computer are bash's on Windows, too; what is asked here only PowerShell knows)
        _ if dev.os == Os::Windows || cfg!(windows) && dev.link == Link::Local => {
            let r: Vec<Result<chuck_tools::RunResult, String>> = std::thread::scope(|s| {
                let h: Vec<_> = WINDOWS.iter().map(|w| { let hands = &hands; s.spawn(move || if dev.link == Link::Local { hands.run(&crate::reach::windows_line(w)) } else { hands.run(w) }) }).collect();
                h.into_iter().filter_map(|h| h.join().ok()).collect()
            });
            r.into_iter().filter_map(Result::ok).map(|r| r.output).collect::<Vec<_>>().join("\n")
        }
        _ => hands.run(UNIX)?.output,
    };
    let r = judge(&dev.name, &text).map_err(|_| format!("{} didn't answer the check: {}", dev.name,
        text.lines().rfind(|l| !l.trim().is_empty()).unwrap_or("nothing came back")))?;
    let dir = dev.dir();
    if std::fs::create_dir_all(&dir).is_ok() {
        let _ = chuck_store::write_private(&dir.join("check.json"), serde_json::to_string_pretty(&r).unwrap_or_default().as_bytes());
    }
    Ok(r)
}

/// The scripts, for a PC with no network (see `kit`).
pub(crate) fn scripts() -> (&'static str, String) {
    (UNIX, WINDOWS.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn level(r: &Report, title: &str) -> Option<Level> {
        r.findings.iter().find(|f| f.title.contains(title)).map(|f| f.level)
    }

    #[cfg(unix)]
    /// Whoever stops the check stops what it waits for as well (`timeout` would go into a group of its own).
    #[test]
    fn nothing_of_it_goes_on_alone() {
        use std::os::unix::process::CommandExt;
        let own = UNIX.lines().take_while(|l| !l.starts_with("D=")).collect::<Vec<_>>().join("\n");
        let long = format!("37.{}", std::process::id());
        let mut sh = std::process::Command::new("sh").args(["-c", &format!("{own}\nt 40 sleep {long}; echo")]).process_group(0).spawn().unwrap();
        let there = || std::fs::read_dir("/proc").unwrap().flatten().any(|p| std::fs::read(p.path().join("cmdline")).is_ok_and(|c| c == format!("sleep\0{long}\0").as_bytes()));
        let wait = |is: bool| (0..200).any(|_| { std::thread::sleep(std::time::Duration::from_millis(25)); there() == is });
        assert!(wait(true), "it never began");
        // SAFETY: the group of a child of ours that hasn't been waited for
        unsafe { libc::killpg(sh.id() as i32, libc::SIGKILL) };
        let _ = sh.wait();
        assert!(wait(false), "it goes on alone");
    }

    #[test]
    fn a_sick_pc_is_told_from_a_healthy_one() {
        let sick = "chuck-check|unix\nos|CachyOS|cachyos|arch\nmodel|LENOVO X1\ndisk|/|100000000|96000000|1500000|/dev/nvme0n1p2\n\
            disk|/home|100000000|96000000|1500000|/dev/nvme0n1p2\nmem|16000000|900000|8000000|100000\ntopmem|9000000|firefox\nload|0.5|8\n\
            temp|k10temp|97|0\nbattery|80|Discharging|20000|50000|900\nfailed|bluetooth.service\nboot|2min 3.5s\nkernel-error|12|nvme0: I/O error, sector\n\
            updates|30|apt|4\nreboot|updates are waiting for it\ndns|no\ngateway|192.168.1.1\nfirewall|none\nopen|22\nopen|5900\nsshd|permitrootlogin=yes \n\
            root-twin|toor2\nsmart|sda|FAILED\nend|\n";
        let r = judge("this", sick).unwrap();
        for bad in ["Disk /", "Memory", "Temperature", "Disk errors", "No internet", "root's password", "all-powerful", "failing"] {
            assert_eq!(level(&r, bad), Some(Level::Bad), "{bad}: {}", r.text());
        }
        for warn in ["Battery", "service failed", "slow", "Updates", "restart", "No firewall"] {
            assert_eq!(level(&r, warn), Some(Level::Warn), "{warn}: {}", r.text());
        }
        assert_eq!(r.findings.iter().filter(|f| f.title.starts_with("Disk /")).count(), 1, "one disk, said once");
        assert_eq!(r.findings[0].level, Level::Bad, "worst first");
        assert!(r.what.contains("CachyOS on LENOVO X1") && r.task().contains("bluetooth.service") && !r.task().contains("Processor"));

        let fine = "chuck-check|unix\nos|Fedora|fedora|\ndisk|/|500000000|100000000|390000000|/dev/sda1\nmem|32000000|20000000|0|0\nload|0.2|16\n\
            boot|12.1s\nupdates|0|dnf\ndns|ok\nfirewall|firewalld\nclock|yes\nend|\n";
        let r = judge("this", fine).unwrap();
        assert_eq!((r.count(Level::Bad), r.count(Level::Warn)), (0, 0), "{}", r.text());
        assert!(r.verdict().starts_with("All "));
        assert!(judge("x", "ssh: connect to host x port 22: No route to host").is_err());
    }

    #[test]
    fn a_phone_is_judged_too() {
        let r = judge("pixel", "chuck-check|android\nos|Android 14|android|\nmodel|Google Pixel 8\npatch|2023-01-05\ndisk|/data|110000000|50000000|60000000|x\n\
            phone-level|77\nphone-health|2\nphone-temp|312\naccessibility|com.evil/.Svc\nsideloaded|com.evil|null\nverity|green\nend|\n").unwrap();
        assert_eq!(level(&r, "Security updates"), Some(Level::Bad));
        assert_eq!(level(&r, "see and press"), Some(Level::Warn));
        assert!(r.text().contains("good, 31 °C, 77% charged"), "{}", r.text());
    }

    #[cfg(windows)]
    #[test]
    fn this_computer_can_be_checked() {
        let rep = check(&Device::this(), None).unwrap();
        for what in ["Memory", "Processor", "Disk C:"] {
            assert!(rep.findings.iter().any(|f| f.title.starts_with(what)), "{what}: {}", rep.text());
        }
    }

    #[cfg(unix)]
    #[test]
    fn this_computer_can_be_checked_and_nothing_is_left_behind() {
        let r = bash_here();
        assert!(r.contains("chuck-check|unix") && r.contains("\nmem|") && r.contains("\ndisk|/|"), "{r}");
        let rep = judge("this", &r).unwrap();
        assert!(level(&rep, "Memory").is_some() && level(&rep, "Processor").is_some(), "{}", rep.text());
    }

    #[cfg(unix)]
    fn bash_here() -> String {
        chuck_tools::bash(UNIX, chuck_tools::RunOpts::new(std::path::Path::new("/"))).output
    }

    #[test]
    fn a_windows_probe_fits_in_one_command() {
        for w in WINDOWS {
            assert!(w.len() < crate::reach::WINDOWS_MAX, "{}", w.len());
        }
    }
}
