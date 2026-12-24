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

/// A word as the shell reads it. `open`: what it begins with (or, for a variable,
/// what comes out of it) is only known when it runs: `*`, `{-a,-b}`, `$X`. It may be an option.
#[derive(Default)]
struct Word {
    text: String,
    open: bool,
    /// `;`, `&&`, `|`, `>`, `(`…
    mark: bool,
}

/// Variables every session has, and what is in them can't be an option.
const KNOWN: &[&str] = &["HOME", "PWD", "OLDPWD", "USER", "LOGNAME", "UID", "EUID", "HOSTNAME", "SHELL", "PATH", "LANG", "TERM", "DISPLAY", "WAYLAND_DISPLAY",
    "DESKTOP_SESSION", "TMPDIR", "PREFIX", "ANDROID_ROOT", "ANDROID_DATA", "EXTERNAL_STORAGE", "?", "$", "#"];

/// What follows a `$`: a variable's name ("" when it is only a dollar).
fn var_name(rest: &mut dyn Iterator<Item = char>) -> String {
    let mut n = String::new();
    for c in rest {
        if c.is_ascii_alphanumeric() || c == '_' {
            n.push(c);
            if n.len() == 1 && c.is_ascii_digit() { break }
        } else {
            if n.is_empty() && "?$#!@*-".contains(c) { n.push(c) }
            break;
        }
    }
    n
}

/// The words of a command, and whether two shells could read it in two ways.
/// None: unbalanced quotes.
fn words(cmd: &str) -> Option<(Vec<Word>, bool)> {
    let mut out: Vec<Word> = Vec::new();
    let (mut cur, mut have) = (Word::default(), false); // a word is open (it may be empty: "")
    let (mut punct, mut odd, mut brace) = (String::new(), false, false);
    let mut it = cmd.chars().peekable();
    fn done(out: &mut Vec<Word>, cur: &mut Word, have: &mut bool, brace: &mut bool) {
        if std::mem::take(have) {
            cur.open |= *brace && (cur.text.contains(',') || cur.text.contains(".."));
            if matches!(cur.text.as_str(), "[" | "[[") { cur.open = false }
            out.push(std::mem::take(cur));
        }
        *brace = false;
    }
    let mark = |s: String| Word { text: s, open: false, mark: true };
    // (it begins here, or it is an option so far)
    let early = |w: &Word| w.text.is_empty() || w.text.starts_with('-');
    while let Some(c) = it.next() {
        if PUNCT.contains(c) {
            done(&mut out, &mut cur, &mut have, &mut brace);
            punct.push(c);
            continue;
        }
        if !punct.is_empty() {
            out.push(mark(std::mem::take(&mut punct)));
        }
        match c {
            '\n' => {
                done(&mut out, &mut cur, &mut have, &mut brace);
                out.push(mark(";".into()));
            }
            // (to a shell only these two are blanks: `1\u{a0}x` is one word, and a file's name)
            ' ' | '\t' => done(&mut out, &mut cur, &mut have, &mut brace),
            '#' if !have => while it.next_if(|ch| *ch != '\n').is_some() {},
            '\'' => {
                have = true;
                let from = cur.text.len();
                loop {
                    match it.next() {
                        Some('\'') => break,
                        Some(ch) => cur.text.push(ch),
                        None => return None,
                    }
                }
                // (fish takes `\'` for a quote inside; other shells end there)
                odd |= cur.text[from..].chars().rev().take_while(|c| *c == '\\').count() % 2 == 1;
            }
            // $'a\nb': with its escapes read. (sh doesn't know it: there the quote ends at `\'`)
            '$' if it.peek() == Some(&'\'') => {
                have = true;
                it.next();
                loop {
                    match it.next()? {
                        '\'' => break,
                        '\\' => match it.next()? {
                            'n' => cur.text.push('\n'),
                            't' => cur.text.push('\t'),
                            'r' => cur.text.push('\r'),
                            e @ ('\\' | '\'' | '"' | '?') => { odd |= e == '\''; cur.text.push(e) }
                            // (a sign by its number: nobody writes a command so to be read)
                            e => { odd = true; cur.text.push(e) }
                        },
                        ch => cur.text.push(ch),
                    }
                }
            }
            '$' if it.peek() == Some(&'"') => {}
            '"' => {
                have = true;
                loop {
                    match it.next() {
                        Some('"') => break,
                        Some('\\') => match it.next() {
                            Some(e @ ('"' | '\\' | '$' | '`')) => {
                                if matches!(e, '$' | '`') { cur.text.push('\\') }
                                cur.text.push(e);
                            }
                            Some(e) => {
                                cur.text.push('\\');
                                cur.text.push(e);
                            }
                            None => return None,
                        },
                        Some('$') => {
                            let n = var_name(&mut it.clone());
                            cur.open |= early(&cur) && !n.is_empty() && !known(&n);
                            cur.text.push('$');
                        }
                        Some(ch) => cur.text.push(ch),
                        None => return None,
                    }
                }
            }
            '\\' if it.peek() == Some(&'\n') => {
                it.next(); // a continued line
            }
            '\\' => {
                have = true;
                cur.text.push(it.next()?);
            }
            c => {
                have = true;
                match c {
                    '*' | '?' | '[' => cur.open |= early(&cur),
                    '{' => brace |= early(&cur),
                    // (unquoted, it may fall into several words)
                    '$' => { let n = var_name(&mut it.clone()); cur.open |= !n.is_empty() && !known(&n) }
                    _ => {}
                }
                cur.text.push(c);
            }
        }
    }
    done(&mut out, &mut cur, &mut have, &mut brace);
    if !punct.is_empty() {
        out.push(mark(punct));
    }
    Some((out, odd))
}

fn known(var: &str) -> bool {
    KNOWN.contains(&var) || var.starts_with("XDG_")
}

/// Shell words, as POSIX shlex reads them with `;&|<>()` as punctuation
/// (a run of punctuation is one token: `&&`, `2>&1` is `2` `>&` `1`). A new
/// line ends a command, as `;` does; a `#` that starts a word starts a comment.
/// None: unbalanced quotes.
pub fn tokens(cmd: &str) -> Option<Vec<String>> {
    words(cmd).map(|(w, _)| w.into_iter().map(|w| w.text).collect())
}

/// Each simple command's words, or why the command can't be read safely.
fn split(cmd: &str) -> Result<Vec<Vec<Word>>, String> {
    let (toks, odd) = words(cmd).ok_or("unbalanced quotes")?;
    if odd {
        return Err("shells read its quotes in different ways".into());
    }
    let mut segs: Vec<Vec<Word>> = vec![Vec::new()];
    let mut it = toks.into_iter();
    while let Some(w) = it.next() {
        let all = |set: &str| w.mark && w.text.chars().all(|c| set.contains(c));
        if !w.mark {
            segs.last_mut().expect("there is one").push(w);
        } else if all(";&|") {
            segs.push(Vec::new());
        } else if all("<>&") {
            let to = it.next().map(|w| w.text).unwrap_or_default();
            if w.text.contains('>') {
                if !["/dev/null", "1", "2"].contains(&to.as_str()) || (!w.text.contains('&') && (to == "1" || to == "2")) {
                    return Err("no writing to files".into());
                }
                let cur = segs.last_mut().expect("there is one");
                if cur.last().is_some_and(|l| l.text == "1" || l.text == "2") {
                    cur.pop(); // the fd number of 2>/dev/null
                }
            }
        } else if w.text.contains(['(', ')']) {
            return Err("no subshells".into());
        } else {
            return Err("no writing to files".into()); // >|
        }
    }
    segs.retain(|s| !s.is_empty());
    Ok(segs)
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
    // (`-s on` can be written `-son`)
    let options_look = |except: &str| !args.iter().any(|a| a != except && CHANGES.iter().any(|c| if c.starts_with("--") { a == c || a.starts_with(&format!("{c}=")) } else { a.starts_with(c) }));
    let first = args.iter().find(|a| !a.starts_with('-')).map_or("", String::as_str);
    // options that run something, or take what they do from a file somebody gave
    let runs: &[&str] = match prog {
        "rpm" => &["--pipe", "--eval", "-E", "--define", "-D", "--load", "--macros", "--rcfile", "--predefine", "--restore", "--setperms", "--setugids", "--setcaps"],
        "pip" | "pip3" => &["--python"],
        "dnf" | "yum" => &["--setopt", "-c", "--config", "--installroot"],
        "apt" | "nala" => &["-o", "--option", "-c", "--config-file"],
        "guix" => &["-L", "--load-path", "-f", "-e"],
        "brightnessctl" => &["-r", "--restore"],
        _ => &[],
    };
    if args.iter().any(|a| runs.iter().any(|r| a.split('=').next() == Some(r) || !r.starts_with("--") && a.starts_with(r) && !a.starts_with("--"))) {
        return format!("{prog} may only be asked");
    }
    if match prog {
        "xrandr" => args.iter().any(|a| !verbs.contains(&a.as_str())),
        "mount" | "swapon" => args.iter().any(|a| !a.starts_with('-')),
        "sysctl" => args.iter().any(|a| a.contains('=')),
        _ => false,
    } {
        return format!("{prog} may only show");
    }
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

/// Programs that can't write a file or run another, whatever they are given.
const CALM: &[&str] = &["ls", "cat", "head", "tail", "grep", "egrep", "fgrep", "wc", "stat", "du", "df", "echo", "printf", "test", "[", "md5sum", "sha1sum", "sha256sum", "sha512sum",
    "b2sum", "cut", "nl", "paste", "fold", "rev", "tac", "od", "hexdump", "strings", "cmp", "comm", "diff", "readlink", "realpath", "basename", "dirname", "jq", "column", "tr", "seq",
    "expr", "id", "which", "type", "whereis", "ps", "pgrep", "pidof", "lsblk", "findmnt", "zcat", "numfmt", "cd", "sleep", "getent", "groups", "command"];

/// Is one of these long options there? (As much of its name as tells it from others is enough: `--outp=x`.)
fn long(args: &[&str], names: &[&str]) -> bool {
    args.iter().filter_map(|a| a.split('=').next()).any(|a| a.len() > 2 && a.starts_with("--") && names.iter().any(|n| n.starts_with(a)))
}

/// Does this awk program write to a file, or to a program? `$5 > 80` only compares: what writes is `print … > "file"`, with
/// its `print` before it in the same statement. (Where a `/` or a `#` may hide where a statement ends, before it anywhere.)
fn awk_writes(program: &str) -> bool {
    let p = program.replace("||", " or ");
    if p.contains('|') {
        return true;
    }
    let Some(last) = p.rfind('>') else { return false };
    if !p[..last].contains("print") {
        return false;
    }
    // (every second piece between two quotes is a text)
    let parts: Vec<&str> = p.split('"').collect();
    if p.contains(['/', '#', '\\', '\'']) || parts.len().is_multiple_of(2) {
        return true;
    }
    let bare: String = parts.iter().step_by(2).copied().collect::<Vec<_>>().join("_");
    bare.split([';', '{', '}']).any(|s| s.rfind('>').is_some_and(|at| s[..at].contains("print")))
}

/// Is one of these letters among the short options, alone or in a row (`-uo`)? `values`: the letters after which the rest is a value.
fn short(args: &[&str], letters: &str, values: &str) -> bool {
    args.iter().filter(|a| a.starts_with('-') && !a.starts_with("--")).any(|a| a[1..].chars().take_while(|c| !values.contains(*c)).any(|c| letters.contains(c)))
}

/// `X=1 cmd`, `X=1`: what may be set. A program's own ways are set like this, too: where it is
/// looked for, what it loads, what it shows its pages with.
fn setting_problem(name: &str, value: &str, alone: bool) -> String {
    let ways = known(name) || matches!(name, "IFS" | "ENV" | "CDPATH" | "PROMPT_COMMAND") || ["LD_", "GIT_", "BASH", "RIPGREP", "PYTHON", "PERL"].iter().any(|p| name.starts_with(p)) || name.ends_with("PAGER");
    let ok = match name {
        "LANG" | "LANGUAGE" | "TZ" | "COLUMNS" | "LINES" | "NO_COLOR" | "TERM" | "SYSTEMD_COLORS" | "GIT_OPTIONAL_LOCKS" => true,
        n if n.starts_with("LC_") => true,
        n if n.ends_with("PAGER") => matches!(value, "" | "cat"),
        _ => alone && !ways,
    };
    if ok { String::new() } else { format!("{name}=… changes what the command does") }
}

fn argv_problem(argv: &[Word], strict: bool) -> String {
    let assign = regex::Regex::new(r"^([A-Za-z_][A-Za-z0-9_]*)\+?=((?s).*)$").unwrap();
    let set = argv.iter().take_while(|a| assign.is_match(&a.text)).count(); // FOO=1 cmd
    let (sets, argv) = argv.split_at(set);
    if strict {
        if let Some(why) = sets.iter().filter_map(|a| assign.captures(&a.text)).map(|c| setting_problem(&c[1], &c[2], argv.is_empty())).find(|w| !w.is_empty()) {
            return why;
        }
    }
    let Some(first) = argv.first().map(|w| w.text.as_str()) else { return String::new() };
    let prog = first.rsplit('/').next().unwrap_or(first).to_string();
    // `./ls` is a file of that name, and not the ls everybody knows
    const PLACES: &[&str] = &["/usr/", "/bin/", "/sbin/", "/system/bin/", "/system/xbin/", "/nix/store/", "/run/current-system/", "/snap/bin/", "/opt/homebrew/", "/data/data/com.termux/files/usr/bin/"];
    if strict && first.contains('/') && (first.contains("..") || !PLACES.iter().any(|p| first.starts_with(p))) {
        return format!("{first} is a program of its own");
    }
    if strict && !CALM.contains(&prog.as_str()) {
        if let Some(w) = argv[1..].iter().find(|w| w.open) {
            return format!("what {} becomes may be an option for {prog}: write it out, or ./ before it", w.text);
        }
    }
    let argv: Vec<String> = argv.iter().map(|w| w.text.clone()).collect();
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
    let a: Vec<&str> = args.iter().map(String::as_str).collect();
    // (of these it says how the answer is to look)
    let shape = ["df", "lsblk", "findmnt", "journalctl", "systemctl", "lscpu", "lsmem", "lsns", "lslocks", "column", "ps"].contains(&prog.as_str());
    if !shape && (long(&a, &["--output"]) || a.iter().any(|a| a.starts_with("--output"))) {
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
                // (a path in place of a name runs that file)
                ("service" | "rc-service", said) if said.iter().any(|s| s.contains('/')) => false,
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
            if args.iter().any(|a| a.starts_with("--vacuum")) || long(&a, &["--vacuum-size", "--rotate", "--flush", "--relinquish-var", "--sync", "--setup-keys", "--update-catalog", "--cursor-file"]) {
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
            let after = args.iter().position(|x| x == verb).map_or(&a[..0], |i| &a[i + 1..]);
            let lists = |o: &&&str| matches!(**o, "-a" | "-r" | "-v" | "-vv" | "-avv" | "-av" | "-rv" | "-l" | "-i" | "--all" | "--remotes" | "--verbose" | "--list" | "--show-current" | "--no-color" | "--no-column" | "--ignore-case")
                || ["--sort=", "--format=", "--contains=", "--no-contains=", "--merged=", "--no-merged=", "--points-at=", "--color=", "--abbrev=", "--column="].iter().any(|p| o.starts_with(p));
            if verb == "branch" && !(after.iter().all(|o| lists(&o)) || matches!(after, [o, _] if matches!(*o, "--contains" | "--no-contains" | "--merged" | "--no-merged" | "--points-at" | "--list" | "-l"))
                || matches!(after, ["--merged" | "--no-merged"])) {
                return "git branch may only list".into();
            }
            let before = &a[..a.len() - after.len()];
            if has(&["-c"]) || before.iter().any(|o| o.starts_with("--config-env") || o.starts_with("--exec-path=")) {
                return "no git -c (it can run commands)".into();
            }
            if a.iter().any(|o| *o != "--text") && long(&a.iter().copied().filter(|o| *o != "--text").collect::<Vec<_>>(), &["--ext-diff", "--textconv", "--filters"]) {
                return "git may run nothing else".into();
            }
        }
        "ip" => {
            let words = positional(args, &["-f", "-family", "-n", "-netns"]);
            let shows = match words.get(..2.min(words.len())) {
                Some([] | [_]) => true,
                Some([what, does]) => matches!(*does, "show" | "sh" | "sho" | "list" | "ls" | "lst" | "li" | "get" | "help") || *does == "s" && "address".starts_with(what),
                _ => false,
            };
            // (short for something else, or a file full of them)
            if !shows || a.iter().any(|o| o.starts_with("-b") && !matches!(*o, "-br" | "-brief" | "-bri")) || a.iter().any(|o| o.starts_with("-fo")) {
                return "ip may only show".into();
            }
        }
        "hostname" if !positional(args, &[]).is_empty() => return "hostname may only read".into(),
        "ss" if short(&a, "KD", "fANF") || long(&a, &["--kill", "--diag"]) => return "ss may only list".into(),
        "stty" if !a.iter().all(|o| matches!(*o, "-a" | "size" | "speed")) => return "stty may only read".into(),
        "blkid" if short(&a, "g", "csLUot") => return "blkid may only read".into(),
        "ping" if !args.iter().any(|a| a.starts_with("-c") || a.starts_with("-w")) => return "give ping a count: ping -c 3".into(),
        "paccache" if !args.iter().any(|a| a.starts_with("-d") || a == "--dryrun") || short(&a, "rm", "ick") || long(&a, &["--remove", "--move"]) => return "paccache may only count (-d)".into(),
        // (the second file is written)
        "xxd" if args.iter().any(|a| a.starts_with("-r")) || positional(args, &["-l", "-len", "-s", "-seek", "-skip", "-c", "-cols", "-g", "-groupsize", "-n", "-name", "-o", "-R"]).len() > 1 => return "xxd may only read".into(),
        "uniq" if positional(args, &["-f", "-s", "-w"]).len() > 1 => return "no writing to files".into(),
        "edid-decode" if positional(args, &[]).len() > 1 || short(&a, "o", "") => return "no writing to files".into(),
        "pdftotext" if a.last() != Some(&"-") => return "give pdftotext - as the last word: it writes a file otherwise".into(),
        "exiftool" if a.iter().any(|o| o.starts_with('-') && (o.contains(['=', '<', '>', ';']) || ["-if", "-p", "-printformat", "-w", "-w!", "-w+", "-textout", "-tagout", "-o", "-out", "-@", "-config", "-api",
            "-userparam", "-tagsfromfile", "-execute", "-geotag", "-restore_original", "-delete_original", "-delete_original!", "-overwrite_original", "-stay_open"].contains(&o.to_lowercase().trim_end_matches(|c: char| c.is_ascii_digit())))) =>
            return "exiftool may only read".into(),
        "identify" if a.iter().any(|o| matches!(*o, "-write" | "-script") || o.split_once(':').is_some_and(|(p, _)| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') && !p.starts_with('-'))) => return "identify may only read".into(),
        "sort" if short(&a, "o", "ktST") || long(&a, &["--output", "--compress-program"]) => return "no writing to files".into(),
        "tree" if short(&a, "oR", "") => return "no writing to files".into(),
        "file" if short(&a, "C", "emfFP") || long(&a, &["--compile"]) => return "no writing to files".into(),
        "rg" if a.iter().any(|o| *o == "--pre" || o.starts_with("--pre=") || o.starts_with("--hostname-bin")) => return "rg may run nothing else".into(),
        "dmesg" if short(&a, "cCDEn", "Fflrs") || long(&a, &["--clear", "--read-clear", "--console-off", "--console-on", "--console-level"]) => return "dmesg may only read".into(),
        // (`-d '-3 minutes'` is a value, and no `-s`)
        "date" if short(&a.iter().enumerate().filter(|(i, _)| *i == 0 || !matches!(a[i - 1], "-d" | "--date")).map(|(_, o)| *o).collect::<Vec<_>>(), "s", "dfrI") || long(&a, &["--set"]) || positional(args, &["-d", "-f", "-r", "--date", "--file", "--reference"]).iter().any(|w| !w.starts_with('+')) => {
            return "date may only read".into();
        }
        // (its program in a file isn't seen, and gawk has options that write)
        "awk" if a.iter().any(|a| a.contains("system") || awk_writes(a) || ["@load", "@include", "@/"].iter().any(|w| a.contains(w)))
            || a.iter().take_while(|o| o.starts_with('-')).any(|o| !o.starts_with("-F") && !o.starts_with("-v")) => return "awk may only read, and its program has to be written out".into(),
        "printf" if strict && a.first().is_some_and(|o| o.starts_with("-v")) => return "printf may only show".into(),
        "sensors" if short(&a, "s", "c") || long(&a, &["--set"]) => return "sensors may only read".into(),
        "lshw" if a.iter().any(|o| o.starts_with("-dump")) => return "no writing to files".into(),
        "hwinfo" if a.iter().any(|o| o.starts_with("--log") || o.starts_with("--save") || o.starts_with("--dump")) => return "no writing to files".into(),
        "vulkaninfo" if !a.iter().all(|o| matches!(*o, "--summary" | "--show-formats" | "--text")) => return "vulkaninfo may only show: --summary".into(),
        "ffprobe" if a.iter().any(|o| matches!(*o, "-report" | "-o") || o.starts_with("-dump")) => return "no writing to files".into(),
        "mediainfo" if a.iter().any(|o| o.to_lowercase().starts_with("--logfile")) => return "no writing to files".into(),
        "inxi" if a.iter().any(|o| ["-U", "--up", "--deb", "--ftp", "--export"].iter().any(|p| o.starts_with(p))) => return "inxi may only show".into(),
        "apt-cache" if short(&a, "oc", "") || long(&a, &["--option", "--config-file"]) => return "apt-cache may only show".into(),
        // (their options can name a command to run, and a file with more of them)
        "fastfetch" | "neofetch" | "hyfetch" | "screenfetch" if !a.iter().all(|o| matches!(*o, "--stdout" | "--off" | "--pipe" | "--logo" | "-l" | "none" | "-N" | "-n")) => return format!("{prog} without options, please"),
        "nvidia-smi" if a.iter().enumerate().any(|(i, o)| if o.starts_with('-') { !(matches!(*o, "-q" | "-L" | "-x" | "-a" | "-u" | "-B" | "-i" | "-d" | "-l" | "-lms") || matches!(*o, "-c" | "-s" | "-m" | "-o") && matches!(a[0], "dmon" | "pmon" | "topo")
            || ["--id", "--query", "--format", "--display", "--list", "--help"].iter().any(|p| o.starts_with(p))) } else { i == 0 && !matches!(*o, "topo" | "pmon" | "dmon") }) => return "nvidia-smi may only show".into(),
        "top" if !a.iter().any(|o| o.starts_with("-b")) => return "run top as `top -b -n 1`".into(),
        _ => {}
    }
    if strict && !RO_CMDS.contains(&prog.as_str()) {
        return format!("{prog} isn't on the read-only list (where bubblewrap works, a daemon may run more)");
    }
    String::new()
}

/// Why a daemon may NOT run `cmd` ("" when it may). `strict`: there is no
/// sandbox, so only commands on the read-only list run.
pub fn read_only_problem(cmd: &str, strict: bool) -> String {
    // (a hard space or a \r is a letter to a shell: `2>&1\r` is a file)
    let c = cmd.trim_matches([' ', '\t', '\n']);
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
                  "awk 'BEGIN{system(\"id\")}'", "cat 2>&1\u{a0}", "ls 2>&1\r", "\r# in tree ; rm x", "awk '{print > \"x\"}' f", "awk '$5 > 80 {print $1 > \"x\"}' f", "awk '{print \"a;b\" > \"x\"}' f", "awk '/\"/ {print \"x\" > \"f\"}' g", "awk '{print /;/ > $1}' f",
                  "awk '{printf \"%s\", $1 >> \"x\"}' f", "awk '$1 || $2 {print | \"sh\"}' f", "awk '{\"id\" | getline x}' f", "awk '{print $1, \n $2 > \"x\"}' f", "awk '{print 1 # \"\n > \"x\"}' f", "echo x > f", "echo `id`", "cat <(id)", "echo ${HOME}", "FOO=1 rm x",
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

    /// What gets past a reader that isn't one: marks run together, quotes two shells read in two ways,
    /// words that only become options when it runs, and options that write or run something themselves.
    #[test]
    fn nothing_slips_through() {
        for c in ["ls;(rm x);ls", "ls |(rm x);", "ls&&(rm x)&&ls", "ls 2>&1\u{a0}x", "ls 2>&1\rx", "echo x >| f", r"echo $'\''; rm x #'", r"echo '\' '; rm x #'", r"echo $'\x27'; rm x", "sort --compress-program=./x -S 1 big", "sort -uo out in",
                  "sort --outp=out in", "sort --comp=./x in", "rg --pre ./x foo", "rg --pre=./x foo", "awk -f x.awk", "awk -i inplace 1 f", "awk -o 1 f", "awk '@load \"x\"'", "tree -R -H . -L 1", "tree -ao f", "date 010100002030",
                  "date -us x", "ip -b f", "ip -batch f", "ip link se eth0 mtu 9000", "ip l s eth0 down", "ip netns ex foo sh", "ss -tK", "ss -D f", "dmesg -Tc", "dmesg --cl", "lshw -dump f", "journalctl --cursor-file=f",
                  "journalctl --rot", "journalctl --vacuum-s=1", "git branch --unset-upstream", "git branch --set-upstream-to=x", "git branch new", "git branch --edit-description", "git --config-env=core.fsmonitor=X status",
                  "git --exec-path=. status", "git diff --ext-diff", "git log --outp=x", "exiftool -if 'x' f", "exiftool -p '$filename;' f", "exiftool -w txt f", "exiftool -tagsFromFile a b", "identify ephemeral:x", "identify -write o i",
                  "pdftotext a.pdf", "pdftotext a.pdf o.txt", "xxd a b", "uniq -f 1 a b", "file -C -m x", "fastfetch --command-text 'rm x'", "fastfetch -c ./x", "neofetch --config ./x", "screenfetch -o 'rm x'", "nvidia-smi -pl 100",
                  "nvidia-smi --gpu-reset", "nvidia-smi drain", "sensors -s", "rpm -q --pipe 'rm x'", "rpm -qa --eval '%(rm x)'", "rpm -q -E'%(rm x)'", "pip list --python ./evil", "dnf list --setopt=pluginpath=./x", "apt list -oDir::Bin::x=./x",
                  "ffprobe -report x", "edid-decode a b", "inxi -U", "hwinfo --log f", "vulkaninfo --html", "sysctl -n vm.swappiness=1", "mount -l /dev/sdb1 /mnt", "smartctl -a -son /dev/sda", "xrandr --query --newmode x",
                  "service ../../tmp/x status", "stty -a raw", "paccache -d -r"] {
            assert_ne!(read_only_problem(c, false), "", "{c}");
            assert_ne!(read_only_problem(c, true), "", "strict: {c}");
        }
        // with nothing around it these count, too
        for c in ["./ls", "/tmp/x/df", "~/x/cat a", "/usr/../tmp/ls", "./x --version", "PATH=. ls", "PATH=.; ls", "LD_PRELOAD=./x.so ls", "GIT_EXTERNAL_DIFF=./x git diff", "GIT_PAGER=./x git log", "RIPGREP_CONFIG_PATH=x rg y",
                  "X=-delete; find . $X", "X=-delete; find . \"$X\"", "echo -delete; find . $_", "printf -v X -- -delete; find . $X", "find . {-delete,-print}", "find . -{delete,print}", "find . \"\"{-delete,-print}", "sort {-o,out} in",
                  "HOME=-delete; find . $HOME", "rg foo *", "sort *", "find . -name a$X"] {
            assert_ne!(read_only_problem(c, true), "", "strict: {c}");
        }
    }

    #[test]
    fn and_what_people_look_at_still_goes() {
        for c in ["ls *", "du -sh * | sort -h", "wc -l *.rs", "rg foo ./*", "find . -name '*.rs'", "grep 'x$' f", "grep -c \"x$\" f", "ls ~/{a,b}", "ls $HOME/x", "du -sh \"$HOME/x y\"", "LC_ALL=C sort f", "D=~/x; ls $D; du -sh \"$D\"",
                  "du -sh \"$XDG_CONFIG_HOME\"", "echo $?", "docker inspect x --format '{{.State}}'", "journalctl --since '1 hour ago' -o cat | grep -i error | awk '{print $1}' | sort | uniq -c", "top -bn1", "top -b -n 1 | head", "df -P / | awk 'NR==2 && $5+0 > 80'", "awk '$3/1024 > 5 || $2 >= 10 {print $1}' f",
                  "ps aux | awk '{print $1; if ($3 > 50.0) print $11}'", "awk 'NR>1 {print $1, \"is > half\"}' f",
                  "df --output=pcent /", "lsblk --output NAME,SIZE,FSTYPE", "lsblk -o NAME,SIZE", "journalctl --output=json -n 5", "date '+%F %T'", "date -d yesterday +%F", "date -Iseconds", "date -d '-3 minutes'", "date -u", "ip a s eth0",
                  "ip -br a", "ip -s link", "ip route get 1.1.1.1", "ip r", "ip neigh", "ip addr show dev eth0", "ss -tulpn", "dmesg -T --level=err,warn", "git branch", "git branch -a", "git branch --show-current", "git branch --sort=-committerdate",
                  "git branch --contains abc", "git -C ~/x status -sb", "git --no-pager log -3 --stat", "git diff --text", "xxd -l 16 a", "uniq -f 1 a", "pdftotext -layout a.pdf -", "exiftool -GPSLatitude a.jpg", "exiftool a.jpg",
                  "identify a.png", "identify -format '%wx%h' a.png", "nvidia-smi --query-gpu=temperature.gpu --format=csv", "nvidia-smi -q -d TEMPERATURE", "nvidia-smi topo -m", "fastfetch", "neofetch --stdout", "tree -L 2 -a", "sort -t: -k2 -n f",
                  "sort -rn f", "awk -F: '{print $1}' /etc/passwd", "grep ';' f", "grep '(x)' f", "echo \"a > b\"", "file a.bin", "/usr/bin/df -h", "sensors", "inxi -Fxz", r"tr '\\' / < f", r"echo $'a\tb'", "TZ=UTC date", "SYSTEMD_PAGER=cat systemctl status x"] {
            assert_eq!(read_only_problem(c, true), "", "{c}");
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
