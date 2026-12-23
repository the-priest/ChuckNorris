//! Which commands only look: what a daemon may run, and what the agent may
//! run anywhere on the computer without asking. Either way it runs with the
//! whole system read-only; this check is the second wall, and the only one
//! when there is no bubblewrap. It reads the command as a shell would (quotes,
//! escapes, pipes), refuses anything that would run another command for it
//! (sh -c, xargs, env, nice, timeout…), and checks each command against
//! what it may do.

const RO_CMDS: &[&str] = &["df", "du", "ls", "cat", "head", "tail", "grep", "egrep", "fgrep", "rg", "wc", "stat",
    "file", "find", "uname", "uptime", "free", "ps", "journalctl", "systemctl", "pacman", "checkupdates", "git", "ip",
    "ss", "lsblk", "findmnt", "sensors", "date", "who", "w", "last", "id", "whoami", "hostname", "sort", "uniq", "cut",
    "tr", "echo", "printf", "nproc", "lscpu", "lspci", "lsusb", "which", "test", "true", "false", "column", "jq", "diff",
    "md5sum", "sha256sum", "tree", "readlink", "realpath", "basename", "dirname", "nvidia-smi", "paccache", "pactree",
    "expac", "zcat", "printenv", "locale", "lsmod", "dmesg", "inxi", "fastfetch", "pgrep", "vmstat", "iostat", "top",
    "pwd", "seq", "awk", "cd", "[", "cmp", "comm", "nl", "paste", "fold", "rev", "tac", "od", "xxd", "hexdump", "strings",
    "sha1sum", "sha512sum", "b2sum", "groups", "getent", "arch", "lsof", "lshw", "hwinfo", "blkid", "mpstat", "pidof",
    "pstree", "sleep", "type", "whereis", "xdg-user-dir", "systemd-detect-virt", "netstat", "ping", "traceroute",
    "tracepath", "nslookup", "dig", "host", "glxinfo", "vulkaninfo", "vainfo", "clinfo", "edid-decode", "acpi", "numfmt",
    "tlp-stat", "lsmem", "lsns", "lslocks", "users", "tty", "stty", "exiftool", "ffprobe", "mediainfo", "pdfinfo",
    "pdftotext", "identify", "bc", "expr", "neofetch", "hyfetch", "screenfetch", "apt-cache", "dpkg-query", "ldd",
    "xbps-query", "rc-status", "rc-service", "service", "sv", "equery", "qlist", "eix", "urpmq", "urpmf"];
/// Programs that both look and change: the first words after the program
/// that only look ("" : it may run with nothing but options).
const LOOKS: &[(&str, &[&str])] = &[
    ("apt", &["list", "show", "search", "policy", "depends", "rdepends"]),
    ("dpkg", &["-l", "-L", "-s", "-S", "-V", "-C", "--list", "--listfiles", "--status", "--search", "--audit", "--verify",
        "--get-selections", "--print-architecture", "-I", "-c"]),
    ("dnf", &["list", "info", "search", "repolist", "check-update", "repoquery", "history", "provides", "updateinfo"]),
    ("yum", &["list", "info", "search", "repolist", "check-update", "provides"]),
    ("zypper", &["search", "se", "info", "if", "list-updates", "lu", "repos", "lr", "packages", "pa"]),
    ("rpm", &["-q", "-qa", "-qi", "-ql", "-qf", "-qc", "-qd", "-qR", "-V", "-Va", "--query", "--verify"]),
    ("apk", &["list", "info", "search", "policy", "version", "stats"]),
    ("eopkg", &["list-installed", "li", "list-available", "la", "list-upgrades", "lu", "list-repo", "lr", "info", "search", "sr"]),
    ("emerge", &["--info", "--search", "--pretend", "-p", "-pv", "-s"]),
    ("nix-env", &["-q", "-qa", "-qaP", "--query"]),
    ("guix", &["search", "show", "describe", "size"]),
    ("rpm-ostree", &["status", "db"]),
    ("swupd", &["bundle-list", "bundle-info", "info", "search"]),
    ("opkg", &["list", "list-installed", "list-upgradable", "info", "status", "files", "search"]),
    ("snapper", &["list", "ls", "status", "diff", "list-configs", "get-config"]),
    ("nala", &["list", "show", "search"]),
    ("rc-update", &["show"]),
    ("dinitctl", &["list", "status", "is-started", "is-failed"]),
    ("mokutil", &["--sb-state", "--list-enrolled"]),
    ("flatpak", &["list", "info", "search", "remotes", "remote-ls", "history", "ps"]),
    ("snap", &["list", "info", "find", "version", "changes", "services", "connections"]),
    ("brew", &["list", "info", "search", "outdated", "doctor", "config"]),
    ("fwupdmgr", &["get-devices", "get-updates", "get-upgrades", "get-history"]),
    ("docker", &["ps", "images", "logs", "info", "version", "inspect", "port", "top", "diff", "history"]),
    ("podman", &["ps", "images", "logs", "info", "version", "inspect", "port", "top", "diff", "history"]),
    ("timedatectl", &["", "status", "show", "list-timezones", "timesync-status"]),
    ("hostnamectl", &["", "status"]),
    ("localectl", &["", "status", "list-locales", "list-keymaps", "list-x11-keymap-layouts"]),
    ("loginctl", &["", "session-status", "user-status", "show-session", "show-user"]),
    ("resolvectl", &["", "status", "query", "statistics", "dns", "domain"]),
    ("coredumpctl", &["", "list", "info"]),
    ("systemd-analyze", &["", "time", "blame", "critical-chain", "security", "cat-config"]),
    ("bluetoothctl", &["devices", "show", "info", "list"]),
    ("upower", &["-i", "-e", "-d", "--enumerate", "--dump", "--show-info"]),
    ("powerprofilesctl", &["", "get", "list"]),
    ("wpctl", &["status", "inspect", "get-volume"]),
    ("pactl", &["info", "list", "get-default-sink", "get-default-source", "get-sink-volume", "get-sink-mute", "stat"]),
    ("amixer", &["", "get", "sget", "scontrols", "contents", "info", "controls"]),
    ("brightnessctl", &["", "get", "info", "max", "g", "i", "m", "-l"]),
    ("gsettings", &["get", "list-schemas", "list-keys", "list-recursively", "range", "describe", "writable"]),
    ("dconf", &["read", "list", "dump"]),
    ("kreadconfig5", &["*"]),
    ("kreadconfig6", &["*"]),
    ("xdg-mime", &["query"]),
    ("xdg-settings", &["get", "check"]),
    ("gnome-extensions", &["list", "info", "show"]),
    ("xrandr", &["", "--query", "--listmonitors", "--listactivemonitors", "-q", "--props", "--verbose"]),
    ("crontab", &["-l"]),
    ("mount", &["", "-l"]),
    ("swapon", &["", "--show", "-s"]),
    ("sysctl", &["-a", "-n"]),
    ("lpstat", &["*"]),
    ("lpinfo", &["*"]),
    ("adb", &["devices", "version", "get-state"]),
    ("tailscale", &["status", "ip", "version", "netcheck"]),
    ("pip", &["list", "show", "freeze", "check", "--version"]),
    ("pip3", &["list", "show", "freeze", "check", "--version"]),
    ("npm", &["ls", "list", "outdated", "view", "-v", "root", "prefix"]),
    ("ufw", &["status", "version"]),
    ("btrfs", &["--version"]),
    ("smartctl", &["-a", "-H", "-i", "-A", "-x", "--all", "--health", "--info", "--scan", "--attributes", "-l", "--xall"]),
    ("nvme", &["list", "smart-log", "version"]),
    ("ubuntu-drivers", &["list", "devices", "debug"]),
    ("gh", &["--version", "auth"]),
];
const ROOT: &[&str] = &["sudo", "doas", "pkexec", "su", "run0"];
const RUNS_OTHERS: &[&str] = &["sh", "bash", "zsh", "dash", "ksh", "fish", "xargs", "env", "nice", "ionice", "timeout",
    "time", "command", "exec", "stdbuf", "setsid", "nohup", "chrt", "taskset", "flock", "watch", "busybox", "unbuffer",
    "eval", "source", ".", "parallel", "script", "runuser", "systemd-run", "strace", "gdb", "python", "python3", "perl",
    "ruby", "node", "less", "more", "vi", "vim", "nano"];
const NEVER: &[&str] = &["busctl", "dbus-send", "gdbus", "qdbus", "shutdown", "reboot", "poweroff", "halt",
    "kill", "pkill", "killall", "rm", "rmdir", "dd", "chmod", "chown", "chgrp", "mv", "cp", "tee", "truncate", "ln",
    "install", "rsync", "shred", "mount", "umount", "swapoff", "swapon", "wipefs", "fdisk", "parted", "sed", "crontab",
    "at", "curl", "wget", "hostnamectl", "timedatectl", "localectl", "nmcli", "rfkill", "udisksctl"];
const SYSTEMCTL_RO: &[&str] = &["status", "list-units", "list-timers", "list-unit-files", "list-sockets",
    "list-dependencies", "list-jobs", "list-machines", "is-active", "is-failed", "is-enabled", "is-system-running",
    "show", "cat", "help", "get-default"];
const SYSTEMCTL_ARGOPTS: &[&str] = &["-p", "-t", "-H", "-M", "-n", "-o", "-s", "--property", "--type", "--host",
    "--machine", "--lines", "--output", "--state", "--signal", "--kill-whom", "--root", "--what", "--timestamp"];
const GIT_RO: &[&str] = &["status", "log", "diff", "show", "rev-parse", "ls-files", "describe", "blame", "shortlog",
    "rev-list", "cat-file", "ls-tree", "branch"];

const PUNCT: &str = ";&|<>()";

/// Shell words, as POSIX shlex reads them with `;&|<>()` as punctuation
/// (a run of punctuation is one token: `&&`, `2>&1` is `2` `>&` `1`). A new
/// line ends a command, as `;` does; a `#` that starts a word starts a comment.
/// None: unbalanced quotes.
pub fn tokens(cmd: &str) -> Option<Vec<String>> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut have = false; // a word is open (it may be empty: "")
    let mut punct = String::new();
    let mut it = cmd.chars().peekable();
    let flush_word = |out: &mut Vec<String>, cur: &mut String, have: &mut bool| {
        if *have {
            out.push(std::mem::take(cur));
            *have = false;
        }
    };
    while let Some(c) = it.next() {
        if PUNCT.contains(c) {
            flush_word(&mut out, &mut cur, &mut have);
            punct.push(c);
            continue;
        }
        if !punct.is_empty() {
            out.push(std::mem::take(&mut punct));
        }
        match c {
            '\n' => {
                flush_word(&mut out, &mut cur, &mut have);
                out.push(";".into());
            }
            c if c.is_whitespace() => flush_word(&mut out, &mut cur, &mut have),
            '#' if !have => while it.next_if(|ch| *ch != '\n').is_some() {},
            '\'' => {
                have = true;
                loop {
                    match it.next() {
                        Some('\'') => break,
                        Some(ch) => cur.push(ch),
                        None => return None,
                    }
                }
            }
            '"' => {
                have = true;
                loop {
                    match it.next() {
                        Some('"') => break,
                        Some('\\') => match it.next() {
                            Some(e @ ('"' | '\\')) => cur.push(e),
                            Some(e) => {
                                cur.push('\\');
                                cur.push(e);
                            }
                            None => return None,
                        },
                        Some(ch) => cur.push(ch),
                        None => return None,
                    }
                }
            }
            '\\' if it.peek() == Some(&'\n') => {
                it.next(); // a continued line
            }
            '\\' => {
                have = true;
                cur.push(it.next()?);
            }
            c => {
                have = true;
                cur.push(c);
            }
        }
    }
    flush_word(&mut out, &mut cur, &mut have);
    if !punct.is_empty() {
        out.push(punct);
    }
    Some(out)
}

/// Each simple command's argv, or why the command can't be read safely.
fn split(cmd: &str) -> Result<Vec<Vec<String>>, String> {
    let toks = tokens(cmd).ok_or("unbalanced quotes")?;
    let mut segs: Vec<Vec<String>> = Vec::new();
    let mut cur: Vec<String> = Vec::new();
    let mut i = 0;
    while i < toks.len() {
        let t = &toks[i];
        let all = |set: &str| !t.is_empty() && t.chars().all(|c| set.contains(c));
        if all(";&|") {
            segs.push(std::mem::take(&mut cur));
        } else if all("()") {
            return Err("no subshells".into());
        } else if all("<>&") {
            if t.contains('>') {
                let tgt = toks.get(i + 1).map(String::as_str).unwrap_or("");
                if !["/dev/null", "1", "2"].contains(&tgt) || (!t.contains('&') && (tgt == "1" || tgt == "2")) {
                    return Err("no writing to files".into());
                }
                if cur.last().is_some_and(|l| l == "1" || l == "2") {
                    cur.pop(); // the fd number of 2>/dev/null
                }
            }
            i += 2;
            continue;
        } else {
            cur.push(t.clone());
        }
        i += 1;
    }
    segs.push(cur);
    Ok(segs.into_iter().filter(|s| !s.is_empty()).collect())
}

fn positional<'a>(args: &'a [String], takes_value: &[&str]) -> Vec<&'a str> {
    let mut out = Vec::new();
    let mut skip = false;
    for a in args {
        if skip {
            skip = false;
            continue;
        }
        if takes_value.contains(&a.as_str()) {
            skip = true;
            continue;
        }
        if !a.starts_with('-') {
            out.push(a.as_str());
        }
    }
    out
}

/// A program that both looks and changes (`LOOKS`): "" when it's called to look.
fn looks(prog: &str, args: &[String], verbs: &[&str]) -> String {
    if verbs == ["*"] {
        return String::new();
    }
    // options that change things, whatever else is said
    const CHANGES: &[&str] = &["--set", "--clear", "--rotate", "--off", "--output", "--mode", "--gamma", "--brightness", "--auto", "-w",
        "--write", "--load", "--sync", "--unmerge", "--depclean", "-p", "--system", "-s", "-o", "-t", "-S", "-X", "--purge", "--fix"];
    let options_look = |except: &str| !args.iter().any(|a| a != except && (CHANGES.contains(&a.as_str())
        || CHANGES.iter().any(|c| c.starts_with("--") && a.starts_with(&format!("{c}=")))));
    let first = args.iter().find(|a| !a.starts_with('-')).map_or("", String::as_str);
    let ok = match prog {
        // `docker`, `podman`: the options of a listing (`--format`, `-a`) are harmless
        "docker" | "podman" | "dpkg" | "rpm" | "snap" | "flatpak" | "apt" | "dnf" | "yum" | "zypper" | "pip" | "pip3" | "npm" | "brew" =>
            args.first().is_some_and(|a| verbs.contains(&a.as_str())) || verbs.contains(&first) && !first.is_empty(),
        "gh" => args.first().is_some_and(|a| a == "--version") || args.iter().map(String::as_str).eq(["auth", "status"]),
        _ if first.is_empty() || args.first().is_some_and(|a| a.starts_with('-')) => match args.first() {
            None => verbs.contains(&""),
            Some(a) => (verbs.contains(&a.as_str()) || verbs.contains(&first) && !first.is_empty() || first.is_empty() && verbs.contains(&""))
                && options_look(a),
        },
        _ => verbs.contains(&first) && options_look(first),
    };
    // `systemctl`-like tools that take a value after the verb set it: `resolvectl dns eth0 1.1.1.1`
    let sets = prog == "resolvectl" && matches!(first, "dns" | "domain") && args.iter().filter(|a| !a.starts_with('-')).count() > 2
        || prog == "dnf" && first == "history" && args.iter().any(|a| matches!(a.as_str(), "undo" | "redo" | "rollback"));
    if ok && !sets { String::new() } else { format!("{} changes things", format!("{prog} {first}").trim()) }
}

fn argv_problem(argv: &[String], strict: bool) -> String {
    let assign = regex::Regex::new(r"^[A-Za-z_][A-Za-z0-9_]*=").unwrap();
    let argv: Vec<String> = argv.iter().skip_while(|a| assign.is_match(a)).cloned().collect(); // FOO=1 cmd
    let Some(first) = argv.first() else { return String::new() };
    let prog = first.rsplit('/').next().unwrap_or(first).to_string();
    let args = &argv[1..];
    let has = |opts: &[&str]| args.iter().any(|a| opts.contains(&a.as_str()));
    if ROOT.contains(&prog.as_str()) {
        return "no root for a daemon".into();
    }
    // asking a program its version changes nothing (`rm version` and `bash version` aren't that)
    if let [only] = args {
        let known = RUNS_OTHERS.contains(&prog.as_str()) || NEVER.contains(&prog.as_str());
        if only == "--version" || !known && ["-V", "-version", "version"].contains(&only.as_str()) {
            return String::new();
        }
    }
    // (`command -v x` only says where x is)
    if prog == "command" && matches!(args.first().map(String::as_str), Some("-v" | "-V")) {
        return String::new();
    }
    if RUNS_OTHERS.contains(&prog.as_str()) {
        return format!("{prog} runs other commands; run the command itself");
    }
    if let Some((_, verbs)) = LOOKS.iter().find(|(p, _)| *p == prog) {
        return looks(&prog, args, verbs);
    }
    if NEVER.contains(&prog.as_str()) || prog.starts_with("mkfs") {
        return format!("{prog} isn't read-only");
    }
    if args.iter().any(|a| a.starts_with("--output")) {
        return "no writing to files".into();
    }
    match prog.as_str() {
        "systemctl" => {
            if let Some(bad) = args.iter().find(|a| SYSTEMCTL_ARGOPTS.contains(&a.as_str())) {
                return format!("write it as {bad}=<value>");
            }
            let pos = positional(args, &[]);
            if let Some(verb) = pos.first() {
                if !SYSTEMCTL_RO.contains(verb) {
                    return format!("systemctl {verb} changes the system");
                }
            }
        }
        // OpenRC, runit and the old scripts: one word says what to do with a service
        "rc-service" | "service" | "sv" => {
            let said: Vec<&str> = args.iter().map(String::as_str).filter(|a| !matches!(*a, "-q" | "--quiet" | "-v")).collect();
            let ok = match (prog.as_str(), said.as_slice()) {
                ("sv", [what, ..]) => matches!(*what, "status" | "s"),
                (_, [_, "status"]) | ("rc-service", ["-l" | "--list"]) | ("service", ["--status-all"]) => true,
                ("rc-service", ["-e" | "--exists" | "-r" | "--resolve", _]) => true,
                _ => false,
            };
            if !ok {
                return format!("{prog} may only ask how a service is");
            }
        }
        "journalctl" => {
            if args.iter().any(|a| ["--vacuum", "--rotate", "--flush", "--relinquish", "--sync", "--setup-keys",
                                    "--update-catalog"].iter().any(|p| a.starts_with(p))) {
                return "journalctl maintenance changes the journal".into();
            }
        }
        "find" => {
            let bad = regex::Regex::new(r"^-(?:delete|exec|execdir|ok|okdir|fprint\w*|fls)$").unwrap();
            if args.iter().any(|a| bad.is_match(a)) {
                return "find may only list".into();
            }
        }
        "pacman" => {
            let first = args.iter().find(|a| a.starts_with('-')).map(String::as_str).unwrap_or("");
            let ok = regex::Regex::new(r"^(?:-Q\w*|--query|-S[silg]+|-F[slx]*)$").unwrap();
            if !ok.is_match(first) {
                return "pacman may only query".into();
            }
        }
        "git" => {
            let pos = positional(args, &["-C", "-c"]);
            let verb = pos.first().copied().unwrap_or("");
            if !verb.is_empty() && !GIT_RO.contains(&verb) {
                return format!("git {verb} changes the repository");
            }
            if verb == "branch" && (pos.len() > 1 || has(&["-d", "-D", "-m", "-M", "-c", "-C", "-f"])) {
                return "git branch may only list".into();
            }
            if has(&["-c"]) {
                return "no git -c (it can run commands)".into();
            }
        }
        "ip" => {
            let words = positional(args, &["-f", "-family", "-n", "-netns"]);
            if words.iter().skip(1).any(|w| ["add", "del", "delete", "set", "change", "replace", "flush", "append", "exec", "up", "down"]
                .contains(w)) {
                return "ip may only show".into();
            }
        }
        "hostname" if !positional(args, &[]).is_empty() => return "hostname may only read".into(),
        "ss" if has(&["-K", "--kill"]) => return "ss may only list".into(),
        "stty" if !args.is_empty() && !has(&["-a", "size"]) => return "stty may only read".into(),
        "blkid" if has(&["-g"]) => return "blkid may only read".into(),
        "ping" if !args.iter().any(|a| a.starts_with("-c") || a.starts_with("-w")) => return "give ping a count: ping -c 3".into(),
        "paccache" if !args.iter().any(|a| a.starts_with("-d") || a == "--dryrun") => return "paccache may only count (-d)".into(),
        "xxd" if args.iter().any(|a| a.starts_with("-r")) => return "xxd may only read".into(),
        "exiftool" if args.iter().any(|a| a.starts_with('-') && a.contains('=')) => return "exiftool may only read".into(),
        "sort" if args.iter().any(|a| a.starts_with("-o")) => return "no writing to files".into(),
        "tree" if has(&["-o"]) => return "no writing to files".into(),
        "uniq" if positional(args, &[]).len() > 1 => return "no writing to files".into(),
        "dmesg" if has(&["-c", "-C", "-D", "-E", "-n", "--clear", "--read-clear", "--console-off", "--console-on",
                         "--console-level"]) => return "dmesg may only read".into(),
        "date" if args.iter().any(|a| a == "-s" || a == "--set" || a.starts_with("--set=")) => {
            return "date may only read".into();
        }
        "awk" if args.iter().any(|a| a.contains("system") || a.contains('|') || a.contains('>')) => {
            return "awk may only read".into();
        }
        "top" if !has(&["-b"]) => return "run top as `top -b -n 1`".into(),
        _ => {}
    }
    if strict && !RO_CMDS.contains(&prog.as_str()) {
        return format!("{prog} isn't on the read-only list (install bubblewrap and a daemon may run more)");
    }
    String::new()
}

/// Why a daemon may NOT run `cmd` ("" when it may). `strict`: there is no
/// sandbox, so only commands on the read-only list run.
pub fn read_only_problem(cmd: &str, strict: bool) -> String {
    let c = cmd.trim();
    if c.is_empty() {
        return "an empty command".into();
    }
    let without_arith = c.replace("$((", "");
    if ["`", "$(", "<(", ">(", "${"].iter().any(|p| without_arith.contains(p)) {
        return "no command substitution".into();
    }
    let arith = regex::Regex::new(r"\$\(\([^()]*\)\)").unwrap();
    let c = arith.replace_all(c, "0");
    match split(&c) {
        Err(why) => why,
        Ok(segs) => segs.iter().map(|a| argv_problem(a, strict)).find(|w| !w.is_empty()).unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_as_a_shell_reads_them() {
        assert_eq!(tokens(r#"echo "a b" 'c d' e\ f 2>&1 | sort && x;y"#).unwrap(),
                   ["echo", "a b", "c d", "e f", "2", ">&", "1", "|", "sort", "&&", "x", ";", "y"]);
        assert_eq!(tokens(r#""" x"#).unwrap(), ["", "x"]);
        assert!(tokens("echo 'open").is_none());
        assert_eq!(tokens(r#""a\"b\$c""#).unwrap(), [r#"a"b\$c"#]);
    }

    #[test]
    fn looking_is_allowed() {
        for c in ["journalctl -u nginx -n 50 --no-pager", "systemctl status nginx", "df -h; du -sh ~/x | sort -h",
                  "git log -5", "pacman -Qu", "echo looked-$((1+1))"] {
            assert_eq!(read_only_problem(c, false), "", "{c}");
        }
        for c in ["systemctl status nginx", "systemctl list-units --state=failed",
                  "journalctl -p 3 -b --no-pager 2>&1 | tail -50", "git log -5 --oneline", "du -sh ~/x | sort -h",
                  "ip -s link", "command -v gio trash-put; df -h ~ | tail -1"] {
            assert_eq!(read_only_problem(c, true), "", "strict: {c}");
        }
    }

    #[test]
    fn changing_anything_is_not() {
        for c in ["systemctl restart nginx", "sudo journalctl", "git push", "pacman -Syu", "find . -delete",
                  "busctl call org.freedesktop.login1 / x PowerOff", "rm x", "xargs rm", "loginctl poweroff",
                  "dbus-send --system x", "curl x", "echo suspend | xargs systemctl", "systemctl -p status suspend",
                  "nice systemctl suspend", "sh -c 'systemctl suspend'", "\"systemctl\" suspend", "s\\ystemctl suspend",
                  "(systemctl suspend)", "$(printf systemctl) suspend", "git log --output=/tmp/x",
                  "sort -o ~/.bashrc /dev/null", "git stash", "git reflog expire --all", "loginctl list-users",
                  "awk 'BEGIN{system(\"id\")}'", "echo x > f", "echo `id`", "cat <(id)", "echo ${HOME}", "FOO=1 rm x",
                  "apk add x", "apk del x", "apk", "eopkg it x", "emerge x", "emerge --sync", "emerge -p --sync", "nix-env -i x", "nix-env",
                  "rc-service x stop", "rc-service x", "service x restart", "sv", "sv down x", "sv once x", "rc-update del x", "snapper undochange 1",
                  "mokutil --disable-validation", "rpm-ostree upgrade", "guix pull",
                  "top", "git -c core.pager=x log", "git branch -D main", "", "echo 'open"] {
            assert_ne!(read_only_problem(c, false), "", "a daemon may not run: {c}");
            assert_ne!(read_only_problem(c, true), "", "strict: {c}");
        }
        assert_ne!(read_only_problem("vmtouch x", true), "");
        assert_eq!(read_only_problem("vmtouch x", false), "", "with a sandbox the list is not the only wall");
        assert_eq!(read_only_problem("ls 2>/dev/null", true), "");
    }

    #[test]
    fn a_computer_can_be_checked_without_a_question() {
        for c in ["flatpak list --app", "apt list --upgradable 2>/dev/null | head", "dpkg -l | grep vlc", "docker ps -a", "timedatectl",
                  "nvidia-smi", "smartctl -H /dev/sda", "ping -c 3 1.1.1.1", "ip a", "ip route show", "resolvectl status", "crontab -l",
                  "xrandr --query", "gsettings get org.gnome.desktop.interface color-scheme", "systemd-analyze blame", "node --version",
                  "cd ~/x && ls", "which vlc", "[ -f ~/x ] && echo yes", "vlc --version", "mount", "loginctl", "coredumpctl list",
                  "sysctl -a", "gh auth status", "lsof -i", "snap list", "rpm -qa", "dnf check-update", "bluetoothctl devices",
                  "swapon --show", "hostname", "test -d /opt", "upower -i /org/x", "wpctl status",
                  "apk list -I", "apk info -a musl", "xbps-query -l", "xbps-query -Rs vim", "rc-status", "rc-status --all", "rc-service nginx status",
                  "rc-service --list", "service --status-all", "service ssh status", "sv status /var/service/sshd", "rc-update show", "emerge -pv vim",
                  "eix vim", "equery files bash", "nix-env -q", "eopkg li", "opkg list-installed", "rpm-ostree status", "snapper list", "mokutil --sb-state"] {
            assert_eq!(read_only_problem(c, true), "", "{c}");
        }
        for c in ["flatpak install x", "apt install vlc", "apt", "dpkg -i x.deb", "dpkg --configure -a", "docker rm x", "docker run x",
                  "timedatectl set-ntp true", "hostnamectl set-hostname x", "hostname newname", "mount /dev/sda1 /mnt", "swapon /swap",
                  "sysctl -w a=1", "sysctl -p", "crontab -r", "crontab x", "gsettings set a b c", "xrandr --output HDMI-1 --off",
                  "ip link set eth0 down", "ip addr flush dev eth0", "loginctl terminate-user x", "ping 1.1.1.1", "gh auth token",
                  "gh pr create", "resolvectl dns eth0 1.1.1.1", "dnf history undo 3", "smartctl -t long /dev/sda", "smartctl -s off /dev/sda",
                  "ss -K dst 1.1.1.1", "paccache -r", "exiftool -a=b x.jpg", "snap remove x", "bluetoothctl connect x", "npm install",
                  "pip install x", "coredumpctl debug", "brightnessctl set 50%", "powerprofilesctl set performance",
                  "xxd -r a b", "rm version", "bash version", ". version", "amixer set Master 50%", "wpctl set-volume 1 1", "adb shell id", "adb reboot"] {
            assert_ne!(read_only_problem(c, true), "", "{c}");
        }
    }

    #[test]
    fn a_new_line_starts_a_new_command() {
        // read as one long `ls`, everything after the first line would go unchecked
        for c in ["ls\nrm -rf ~", "df -h\nsystemctl suspend", "ls # a note\nrm x", "ls \\\n; rm x"] {
            assert_ne!(read_only_problem(c, true), "", "strict: {c:?}");
            assert_ne!(read_only_problem(c, false), "", "{c:?}");
        }
        assert_eq!(read_only_problem("# what's full\ndf -h\n\ndu -sh ~/x | sort -h", true), "");
        assert_eq!(read_only_problem("df \\\n  -h", true), "", "a continued line is one command");
    }
}
