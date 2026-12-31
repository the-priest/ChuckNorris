//! Programs with a window that are opened for the user: from then on they are
//! the user's. They stay when the job ends and when Chuck is closed (what else
//! Chuck starts ends with it), so nothing typed into one is lost.

use regex::Regex;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::SystemTime;

/// Those that open something else, or go by a name the menu doesn't have.
const KNOWN: &[&str] = &["xdg-open", "gtk-launch", "kioclient", "kstart", "exo-open", "firefox", "chromium", "chromium-browser", "google-chrome", "brave",
    "brave-browser", "vlc", "code", "nautilus", "dolphin", "thunar", "nemo", "caja", "pcmanfm", "libreoffice", "soffice", "lowriter", "localc", "loimpress", "gimp",
    "evince", "okular", "eog", "gedit", "kate", "mousepad"];
/// Mostly a window, when they are put in the background.
const LIKELY: &[&str] = &["wine", "wine64", "umu-run", "proton", "gamescope", "gamemoderun", "mangohud", "zenity", "yad", "kdialog"];
/// In the menu too, and they run other programs.
const RUNS_OTHERS: &[&str] = &["sh", "bash", "zsh", "fish", "env", "java", "perl", "ruby", "node", "wine", "flatpak", "snap", "sudo", "pkexec"];

/// The menu as it was read, and when its folders had last changed then.
type Menu = Option<(Vec<Option<SystemTime>>, HashSet<String>)>;

/// The programs in this computer's menu, by the command that starts each.
/// Read again when something was installed.
fn menu() -> HashSet<String> {
    static M: Mutex<Menu> = Mutex::new(None);
    let home = chuck_sandbox::jail::home();
    let set = |k: &str, or: String| std::env::var(k).ok().filter(|v| !v.is_empty()).unwrap_or(or);
    let mut at = vec![set("XDG_DATA_HOME", home.join(".local/share").display().to_string()), home.join(".local/share/flatpak/exports/share").display().to_string(),
                      "/var/lib/flatpak/exports/share".into(), "/var/lib/snapd/desktop".into()];
    at.extend(set("XDG_DATA_DIRS", "/usr/local/share:/usr/share".into()).split(':').map(String::from));
    let at: Vec<PathBuf> = at.iter().map(|d| Path::new(d).join("applications")).collect();
    let when: Vec<Option<SystemTime>> = at.iter().map(|d| std::fs::metadata(d).and_then(|m| m.modified()).ok()).collect();
    let mut m = M.lock().unwrap_or_else(|e| e.into_inner());
    if m.as_ref().is_none_or(|(w, _)| *w != when) {
        let files = at.iter().filter_map(|d| std::fs::read_dir(d).ok()).flat_map(|d| d.flatten()).map(|f| f.path()).filter(|p| p.extension().is_some_and(|e| e == "desktop"));
        *m = Some((when, files.filter_map(|p| started_by(&std::fs::read_to_string(p).ok()?)).collect()));
    }
    m.as_ref().map(|(_, all)| all.clone()).unwrap_or_default()
}

/// The program a menu entry starts, if it has a window of its own.
fn started_by(entry: &str) -> Option<String> {
    let main = entry.split("\n[").next()?; // (what follows are more ways to start it)
    let get = |k: &str| main.lines().find_map(|l| l.trim().strip_prefix(k)?.trim_start().strip_prefix('=').map(str::trim));
    if get("Terminal").is_some_and(|t| t.eq_ignore_ascii_case("true")) || get("Type").is_some_and(|t| t != "Application") {
        return None;
    }
    let name = name(get("Exec")?)?;
    (!RUNS_OTHERS.contains(&name.as_str()) && !name.starts_with("python")).then_some(name)
}

/// What comes before a program's own name: `env A=b`, `nohup`, `setsid -f`…
fn bare(cmd: &str) -> &str {
    static BEFORE: LazyLock<Regex> = LazyLock::new(|| Regex::new(
        r#"^\s*(?:(?:nohup|exec|command|env|setsid(?:\s+(?:-\w+|--\w+))*|dbus-run-session(?:\s+--)?|\w+=(?:'[^']*'|"[^"]*"|[^\s'"]*))\s+)*"#).expect("valid regex"));
    &cmd[BEFORE.find(cmd).map_or(0, |m| m.end())..]
}

/// `/usr/bin/mousepad ~/a.txt` → `mousepad`
fn name(cmd: &str) -> Option<String> {
    let first = bare(cmd).split_whitespace().next()?.trim_matches(['"', '\'']);
    first.rsplit('/').next().filter(|n| !n.is_empty()).map(String::from)
}

/// Does this one command open a window? `behind`: it is put in the background.
fn window(cmd: &str, behind: bool) -> bool {
    // asked for something else than its window
    static NOT: LazyLock<Regex> = LazyLock::new(|| Regex::new(concat!(r"\s(?:-[abcefhiIlopqsvVwx]|-nw|-pt|--(?:help|version|headless|convert|export|print|screenshot|dump|batch|install|uninstall|",
        r"list|wait|no-?gui|no-?window|quit|shutdown|check|test|query|cli|render|background|script|eval|json|info|create|silent|daemon|gapplication-service|intf|pipe|accept)[\w-]*)(?:[\s=]|$)"))
        .expect("valid regex"));
    let Some(name) = name(cmd) else { return false };
    let rest = &bare(cmd)[bare(cmd).find(char::is_whitespace).unwrap_or(bare(cmd).len())..];
    let next = rest.split_whitespace().next().unwrap_or("");
    let is = match name.as_str() {
        "gio" => matches!(next, "open" | "launch"),
        "flatpak" | "snap" => next == "run",
        n if KNOWN.contains(&n) => true,
        n if behind && (LIKELY.contains(&n) || n.to_lowercase().ends_with(".appimage")) => true,
        n => n.chars().next().is_some_and(char::is_alphanumeric) && menu().contains(n),
    };
    is && !NOT.is_match(rest)
}

/// One command of a line: where it is, and what ends it.
struct Part<'a> {
    at: usize,
    text: &'a str,
    end: &'a str,
}

/// A script cut into its commands. None: it holds something that can't be
/// cut that simply (a text in it, a quote that isn't closed).
fn parts(cmd: &str) -> Option<Vec<Part<'_>>> {
    if cmd.contains("<<") {
        return None;
    }
    let b = cmd.as_bytes();
    let (mut out, mut from, mut i, mut quote) = (Vec::new(), 0, 0, 0u8);
    while i < b.len() {
        let c = b[i];
        if quote != 0 {
            i += if c == b'\\' && quote == b'"' { 1 } else { 0 };
            quote = if c == quote { 0 } else { quote };
        } else if c == b'\\' {
            i += 1;
        } else if matches!(c, b'"' | b'\'') {
            quote = c;
        } else if c == b'#' && (i == 0 || b[i - 1].is_ascii_whitespace()) {
            while i + 1 < b.len() && b[i + 1] != b'\n' { i += 1; }
        } else if matches!(c, b';' | b'\n' | b'|' | b'&') {
            // (`2>&1`, `&>file` and `<&3` are no ends)
            if c == b'&' && (b.get(i + 1) == Some(&b'>') || i > 0 && matches!(b[i - 1], b'>' | b'<')) {
                i += 1;
                continue;
            }
            let n = if matches!(c, b'|' | b'&') && b.get(i + 1) == Some(&c) { 2 } else { 1 };
            out.push(Part { at: from, text: &cmd[from..i], end: &cmd[i..i + n] });
            i += n;
            from = i;
            continue;
        }
        i += 1;
    }
    if quote != 0 {
        return None;
    }
    out.push(Part { at: from, text: &cmd[from..], end: "" });
    Some(out)
}

/// Where it is to write: nowhere, or as the shell says.
fn without_nowhere(cmd: &str) -> String {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s*(?:(?:&|[012])?>{1,2}\s*(?:/dev/null|&\s?\d)|<\s*/dev/null)").expect("valid regex"));
    R.replace_all(cmd, "").trim().to_string()
}

/// Is a window opened here (and not only named)?
pub fn opens(cmd: &str) -> bool {
    kept(cmd, false).is_some()
}

/// The program a command opens for the user, when that is all it does.
pub fn opened(cmd: &str) -> Option<String> {
    let all = parts(cmd)?;
    let mut there = all.iter().filter(|p| !p.text.trim().is_empty() && !before(p.text));
    let one = there.next().filter(|p| window(p.text, p.end == "&"))?;
    there.next().is_none().then(|| without_nowhere(bare(one.text)))
}

/// `cd x`, `export A=b`, `A=b`: goes before a command.
fn before(cmd: &str) -> bool {
    static R: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"^\s*(?:cd(?:\s.*)?|export\s.*|disown.*|(?:\w+=(?:'[^']*'|"[^"]*"|[^\s'"]*)\s*)+)$"#).expect("valid regex"));
    R.is_match(cmd)
}

/// The same script, with each window it opens (as its last command, or in
/// the background) made to stay: in a session of its own, away from Chuck's
/// pipes, watched for the first seconds (one that can't start says so at
/// once). None: it opens none. `behind`: the whole of it is left running.
pub fn kept(cmd: &str, behind: bool) -> Option<String> {
    static VAR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\$\{?([A-Za-z_]\w*)").expect("valid regex"));
    let all = parts(cmd)?;
    let last = all.iter().rposition(|p| !p.text.trim().is_empty() && !before(p.text))?;
    // (`app | cat` wants what it says)
    let piped = |i: usize| all[i].end == "|" || i > 0 && all[i - 1].end == "|";
    let stays = |i: usize| !piped(i) && (all[i].end == "&" || i == last) && window(all[i].text, behind || all[i].end == "&");
    if !(0..all.len()).any(stays) {
        return None;
    }
    let mut out = opener();
    for (i, p) in all.iter().enumerate() {
        if !stays(i) {
            out.push_str(&cmd[p.at..p.at + p.text.len() + p.end.len()]);
            continue;
        }
        let app = without_nowhere(p.text);
        let vars: HashSet<&str> = VAR.captures_iter(&app).filter_map(|c| c.get(1)).map(|m| m.as_str()).collect();
        let vars = if vars.is_empty() { String::new() } else { format!("export {}; ", vars.into_iter().collect::<Vec<_>>().join(" ")) };
        // (`cd x && app`: the export is part of what comes after the &&)
        out.push_str(&format!("{{ {vars}__open '{}'; }}", app.replace('\'', r"'\''")));
        out.push_str(if p.end == "&" { "\n" } else { p.end });
    }
    Some(out)
}

/// Does `cmd` run a script of theirs that puts a service up (`sh start.sh`, `./deploy.sh`, `services/restart.sh stock`)? By what it is
/// called or told to do, and by something in it, or in a script it runs in turn, that goes on in the background.
pub fn puts_a_service_up(cmd: &str, root: &std::path::Path) -> bool {
    static DOES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?:^|[^a-z])(?:re)?(?:start|deploy|up|serve|launch|boot|load|rollback|install|daemon|release)(?:[^a-z]|$)").expect("valid regex"));
    static BEHIND: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)^\s*(?:nohup|setsid|exec setsid)\s|[;&|(]\s*(?:nohup|setsid)\s|\bdisown\b|start_new_session\s*=\s*True|[^&>|<]&\s*(?:\)|$|#|disown|echo)").expect("valid regex"));
    static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"[^\s"'`;&|()<>$=]+"#).expect("valid regex"));
    if !DOES.is_match(cmd) || cmd.len() > 400 {
        return false;
    }
    let mut at = vec![root.to_path_buf()];
    at.extend(cmd.split(['\n', ';', '&']).filter_map(|p| p.trim().strip_prefix("cd ").map(|d| root.join(d.trim().trim_matches(['"', '\''])))));
    fn goes_on(text: &str, at: &[std::path::PathBuf], deep: usize) -> bool {
        WORD.find_iter(text).any(|w| {
            let w = w.as_str();
            let Some(p) = at.iter().map(|d| d.join(w)).find(|p| (w.contains('.') || w.contains('/')) && p.metadata().is_ok_and(|m| m.is_file() && m.len() < 64 << 10)) else { return false };
            let Ok(t) = std::fs::read_to_string(&p) else { return false };
            // (a script, and not a file it is given)
            (t.starts_with("#!") || matches!(p.extension().and_then(|e| e.to_str()), Some("sh" | "bash" | "py"))) && (BEHIND.is_match(&t) || deep > 0 && {
                let mut near = at.to_vec();
                near.extend(p.parent().map(std::path::Path::to_path_buf));
                goes_on(&t, &near, deep - 1)
            })
        })
    }
    goes_on(cmd, &at, 2)
}

/// One program for the user, started so that it stays.
pub fn stays(cmd: &str) -> String {
    let open = opener();
    format!("{open}__open '{}'", cmd.replace('\'', r"'\''"))
}

/// (Git's bash has no `setsid`, and Windows has nothing it would be needed for)
fn opener() -> String {
    if cfg!(windows) { OPEN.replace("setsid ", "nohup ").replace("kill -- -$P", "taskkill //T //F //PID $(cat /proc/$P/winpid)") } else { OPEN.to_string() }
}

/// Starts one: its first lines are read for three seconds, then it is on its own.
const OPEN: &str = r#"__open() {
  local L P i; L=$(mktemp) || return 1
  ( env -u CHUCK_SESSION setsid "${BASH:-sh}" -c 'exec 3>"$2" </dev/null; echo $$ >&3; { eval "$1"; echo "ended with $?"; } 2>&1 | { n=0
    while IFS= read -r l; do n=$((n+1)); [ $n -gt 200 ] || printf "%s\n" "$l" >&3; done; }' _ "$1" "$L" >/dev/null 2>&1 & )
  for i in 1 2 3 4 5 6 7 8 9 10; do sleep 0.3; grep -q '^ended with ' "$L" && break; done
  P=$(head -n 1 "$L"); i=400; grep -q '^ended with [1-9]' "$L" && i=1500
  tail -n +2 "$L" | head -c $i; echo
  if [ $i = 1500 ]; then rm -f "$L"; return 1; fi
  if grep -q '^ended with ' "$L"; then echo '(open)'; else echo "(open, and it stays open for the user after this. To close it: kill -- -$P)"; fi
  rm -f "$L"
}
"#;

/// Open an address in the user's browser. -> whether there is a screen and a browser to do it
pub fn browse(url: &str) -> bool {
    // (over SSH nobody sits in front of that screen. The address is a word of its own there: nothing in it is a command)
    #[cfg(windows)]
    {
        let mut c = std::process::Command::new("rundll32.exe");
        c.args(["url.dll,FileProtocolHandler", url]).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
        return std::env::var_os("SSH_CONNECTION").is_none() && chuck_win::process::CommandExt::start_to_stay(&mut c).is_ok();
    }
    #[cfg(unix)]
    browse_here(url)
}

#[cfg(unix)]
fn browse_here(url: &str) -> bool {
    if ["DISPLAY", "WAYLAND_DISPLAY"].iter().all(|v| std::env::var_os(v).is_none_or(|v| v.is_empty())) {
        return false;
    }
    ["xdg-open", "gio", "sensible-browser", "x-www-browser"].iter().any(|p| {
        use std::os::unix::process::CommandExt;
        let mut c = std::process::Command::new(p);
        if *p == "gio" {
            c.arg("open");
        }
        // (a group of its own: Ctrl-C here isn't meant for it)
        let begun = c.arg(url).process_group(0).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
        begun.map(|mut ch| std::thread::spawn(move || ch.wait())).is_ok()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use chuck_tools::{bash, RunOpts};

    #[test]
    fn a_service_of_theirs_is_known_by_its_script() {
        let d = std::env::temp_dir().join(format!("chuck-service-{}", std::process::id()));
        std::fs::create_dir_all(d.join("services")).unwrap();
        for (n, t) in [("start.sh", "kill $(cat pid)\nnohup python3 app.py > log 2>&1 &\necho $! > pid\n"), ("deploy.sh", "cp app.py live/\nsh start.sh\n"), ("services/restart.sh", "(cd $1 && setsid python3 s.py &)\n"),
                       ("build.sh", "make all\n"), ("test.sh", "python3 app.py &\nsleep 1\ncurl localhost\n"), ("start.txt", "nohup x &\n")] {
            std::fs::write(d.join(n), t).unwrap();
        }
        for c in ["sh start.sh", "sh deploy.sh", "./deploy.sh 1.4.0", "sh services/restart.sh stock", "cd services && sh restart.sh stock"] { assert!(puts_a_service_up(c, &d), "{c}") }
        for c in ["sh build.sh", "sh test.sh", "cat start.txt", "ls", "python3 app.py", "echo restart"] { assert!(!puts_a_service_up(c, &d), "{c}") }
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn a_window_is_told_from_a_program_that_only_answers() {
        for c in ["xdg-open ~/a.pdf", "firefox https://x.org", "setsid -f vlc 'my film; the & end.mkv'", "gio open x.odt", "/usr/bin/gimp a.png", "env LANG=C libreoffice --writer a.odt",
                  "flatpak run org.gimp.GIMP", "DISPLAY=:0 mousepad a.txt", "dbus-run-session -- mousepad a.txt", "code ."] {
            assert!(window(c, false), "{c}");
        }
        for c in ["firefox --version", "libreoffice --headless --convert-to pdf a.odt", "soffice --convert-to pdf a.odt", "gimp -i -b '(gimp-quit 0)'", "chromium --headless --dump-dom x", "code --install-extension x",
                  "gio info x", "flatpak install x", "echo firefox", "codespell x", "wine setup.exe", "python3 a.py", "ls", ""] {
            assert!(!window(c, false), "{c}");
        }
        assert!(window("wine game.exe", true) && window("./Tool-1.2.AppImage", true) && !window("./server", true));
    }

    #[test]
    fn the_menu_says_what_has_a_window() {
        assert_eq!(started_by("[Desktop Entry]\nType=Application\nName=Pad\nExec=env GDK=x11 /usr/bin/pad %U\nTerminal=false\n[Desktop Action new]\nExec=other\n").as_deref(), Some("pad"));
        assert_eq!(started_by("[Desktop Entry]\nExec=vim %F\nTerminal=true\n"), None);
        assert_eq!(started_by("[Desktop Entry]\nExec=/usr/bin/python3.12 %f\n"), None);
        assert_eq!(started_by("[Desktop Entry]\nType=Link\nURL=x\n"), None);
    }

    #[test]
    fn only_the_window_is_taken_out_of_a_script() {
        let k = |c: &str| kept(c, false).map(|s| s.replace(&opener(), ""));
        assert_eq!(k("cd ~/x && mousepad 'a b.txt' >/dev/null 2>&1 &\nsleep 2; echo \"a; vlc &\"").unwrap(), "cd ~/x &&{ __open 'mousepad '\\''a b.txt'\\'''; }\n\nsleep 2; echo \"a; vlc &\"");
        assert_eq!(k("F=a.pdf\nxdg-open \"$F\"").unwrap(), "F=a.pdf\n{ export F; __open 'xdg-open \"$F\"'; }");
        for c in ["cat > run.sh <<'E'\nmousepad x &\nE", "firefox x | cat", "mousepad a.txt; rm a.txt", "echo 'open it with: mousepad &'", "ls # mousepad &", "npm run dev &", "firefox --version"] {
            assert_eq!(k(c), None, "{c}");
        }
        assert!(kept("wine game.exe", true).is_some() && kept("wine game.exe", false).is_none());
        assert_eq!(opened("cd ~/x && mousepad 'a b.txt' >/dev/null 2>&1 &").as_deref(), Some("mousepad 'a b.txt'"));
        assert_eq!(opened("ls; mousepad a"), None);
    }

    /// It outlives what started it, without Chuck's mark, and one that fails says so.
    #[test]
    fn what_is_opened_stays_and_what_fails_says_so() {
        let d = std::env::temp_dir().join(format!("chuck-apps-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let run = |c: &str| {
            let mut o = RunOpts::new(&d);
            o.theirs = true;
            bash(&kept(c, false).unwrap().replace("xdg-open", "bash"), o)
        };
        std::fs::write(d.join("app.sh"), "echo hello there; echo $$ > pid; for i in $(seq 40); do echo tick; sleep 0.5; done").unwrap();
        let r = run("F=app.sh\nxdg-open \"$F\" &");
        assert!(r.exit == 0 && r.output.contains("hello there") && r.output.contains("it stays open"), "{r:?}");
        let pid: i32 = std::fs::read_to_string(d.join("pid")).unwrap().trim().parse().unwrap();
        #[cfg(unix)]
        let there = || std::fs::read(format!("/proc/{pid}/environ")).ok().filter(|e| !e.is_empty());
        // (its number is one of Git's own there, which only Git's programs know)
        #[cfg(windows)]
        let there = || bash(&format!("kill -0 {pid}"), RunOpts::new(&d)).ok().then(Vec::new);
        assert!(!chuck_tools::run::session_pids().contains(&pid));
        std::thread::sleep(std::time::Duration::from_millis(1200));
        let env = there().expect("it goes on");
        assert!(!String::from_utf8_lossy(&env).contains("CHUCK_SESSION"));
        let close = r.output.split("To close it: ").nth(1).unwrap().trim().trim_end_matches(')').to_string();
        bash(&close, RunOpts::new(&d));
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert!(there().is_none(), "{close}");
        let r = run("xdg-open /no/such/file");
        assert!(r.exit == 1 && r.output.contains("No such file") && !r.output.contains("(open"), "{r:?}");
        let _ = std::fs::remove_dir_all(&d);
    }
}
