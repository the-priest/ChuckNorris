//! A folder can bring programs along that git starts by itself: its own `.git/config` names one for `git status`, for
//! `git diff`, for `git log`. Whoever unpacks what somebody sent them, and asks what it is, hasn't agreed to that. So
//! before git runs in a folder that does this, the user is asked, once for each of them.

use chuck_win::names::Real;
use super::{git, git_all};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

/// One of them: the setting, and what it starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Starts {
    pub setting: String,
    pub what: String,
    /// The repository it is for.
    at: PathBuf,
}

impl Starts {
    /// How a yes to it is written down.
    fn mark(&self) -> String {
        Sha256::digest(format!("{}\0{}\0{}", self.at.display(), self.setting, self.what)).iter().map(|b| format!("{b:02x}")).collect()
    }

    /// How git does without it, for the ones where that is known.
    pub fn without(&self) -> Option<String> {
        let last = self.setting.rsplit('.').next().unwrap_or_default();
        let instead = match last { "fsmonitor" => "false", "clean" | "smudge" | "textconv" => "cat", _ => return None };
        Some(format!("-c {}={instead}", self.setting))
    }
}

/// Programs people have their git start, with nothing in them that starts another.
fn known(what: &str) -> bool {
    static R: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let r = R.get_or_init(|| regex::Regex::new(concat!(
        r#"^!?"?(?:(?:/usr|/usr/local|/opt/homebrew|/home/linuxbrew/\.linuxbrew|/run/current-system/sw|/snap)?/bin/)?(?:"#,
        r#"git-lfs"? (?:clean|smudge|filter-process)(?: --skip)?(?: --)?(?: "?%f"?)?"#,
        r#"|git-crypt"? (?:clean|smudge|diff)(?: --key-name=[\w-]+)?"#,
        r#"|nbstripout"?(?: -[\w-]+)*|python3?"? -m nbstripout(?: -[\w-]+)*"#,
        r#"|(?:cat|less|more|most|delta|bat|batcat|diff-so-fancy|colordiff|difft)"?(?: -[\w-]+)*"#,
        r#"|(?:vi|vim|nvim|gvim|nano|micro|hx|emacs|emacsclient|code|codium|subl|gedit|kate|zed)"?(?: (?:-w|-n|-f|-t|-nw|--wait|--new-window|--nofork))*"#,
        r#"|ssh"?(?: -[46CTv]+| -p ?\d+| -i ?"?[\w~/.@+-]+"?| -o ?"?(?:IdentitiesOnly|BatchMode|StrictHostKeyChecking|UserKnownHostsFile|ConnectTimeout|ServerAliveInterval|AddKeysToAgent)[= ][\w~/.@+:-]+"?)*"#,
        r#"|gpg2?"?|exiftool"?|pdftotext"?|pdfinfo"?|odt2txt"?|catdoc"?|docx2txt"?|hexdump"? -C|xxd"?|strings"?|jq"? \.|pandoc"?(?: (?:-t|--to)[ =]\w+)?"#,
        r#"|store(?: --file[ =][\w~/.@+-]+)?|cache(?: --timeout[ =]\d+)?|osxkeychain|libsecret|manager(?:-core)?|gnome-keyring|oauth"#,
        r#"|(?:gh|glab) auth git-credential)$"#)).expect("valid regex"));
    r.is_match(what.trim())
}

/// Does git start `value` when `verb` runs, because `key` says so?
fn starts_one(key: &str, value: &str, verb: &str) -> bool {
    let (first, last) = (key.split('.').next().unwrap_or_default().to_lowercase(), key.rsplit('.').next().unwrap_or_default().to_lowercase());
    let middle = key.get(first.len() + 1..key.len().saturating_sub(last.len() + 1)).unwrap_or_default();
    let talks = matches!(verb, "fetch" | "pull" | "push" | "clone" | "ls-remote" | "remote" | "submodule" | "lfs" | "archive" | "annex");
    let yes_or_no = matches!(value.trim().to_lowercase().as_str(), "" | "true" | "false" | "yes" | "no" | "on" | "off" | "1" | "0");
    match (first.as_str(), last.as_str()) {
        ("core", "fsmonitor") | ("pager", _) => !yes_or_no,
        ("core", "pager" | "editor") | ("sequence", "editor") | ("diff", "external" | "command" | "textconv") | ("filter", "clean" | "smudge" | "process")
            | ("merge", "driver") | ("gpg", "program") | ("interactive", "difffilter") | ("trailer", "command" | "cmd") => !value.trim().is_empty(),
        ("core", "sshcommand" | "gitproxy" | "askpass") | ("credential", "helper") | ("remote", "uploadpack" | "receivepack" | "vcs") => talks && !value.trim().is_empty(),
        // (an address that is a command)
        ("remote", "url" | "pushurl") => talks && value.trim_start().starts_with("ext::"),
        ("url", _) => talks && middle.starts_with("ext::"),
        ("alias", name) => name == verb.to_lowercase() && value.trim_start().starts_with('!'),
        ("tar", "command") => verb == "archive",
        ("mergetool" | "difftool" | "browser" | "man", "cmd" | "path") => matches!(verb, "mergetool" | "difftool" | "help" | "instaweb" | "web--browse"),
        _ => false,
    }
}

/// The settings of the repository at `at` itself, and of the ones in it: (key, value). Not the user's own.
fn settings(at: &Path) -> Vec<(String, String)> {
    let one = |e: &str| e.split_once('\n').map_or_else(|| (e.to_string(), String::new()), |(k, v)| (k.to_string(), v.to_string()));
    let mut all: Vec<(String, String)> = match git(at, &["config", "--show-scope", "-l", "-z"]) {
        Some(t) => {
            let mut it = t.split('\0');
            std::iter::from_fn(|| Some((it.next()?, it.next()?))).filter(|(scope, _)| matches!(*scope, "local" | "worktree")).map(|(_, e)| one(e)).collect()
        }
        // (a git from before 2020)
        None => git(at, &["config", "--local", "-l", "-z"]).unwrap_or_default().split('\0').filter(|e| !e.is_empty()).map(one).collect(),
    };
    let Some(dir) = git(at, &["rev-parse", "--git-common-dir"]).map(|d| at.join(d.trim_end_matches('\n'))) else { return all };
    // (`git status` looks into the ones inside it, too)
    let within = walkdir::WalkDir::new(dir.join("modules")).max_depth(8).into_iter().filter_entry(|e| !matches!(e.file_name().to_str(), Some("objects" | "refs" | "logs" | "hooks"))).flatten();
    for c in within.filter(|e| e.file_type().is_file() && matches!(e.file_name().to_str(), Some("config" | "config.worktree"))).take(200) {
        all.extend(git(at, &["config", "--includes", "-l", "-z", "-f", &c.path().to_string_lossy()]).unwrap_or_default().split('\0').filter(|e| !e.is_empty()).map(one));
    }
    // two of the hooks go off when somebody only looks
    let hooks = all.iter().rev().find(|(k, _)| k.eq_ignore_ascii_case("core.hookspath")).map_or_else(|| dir.join("hooks"), |(_, v)| at.join(v));
    for h in ["post-index-change", "reference-transaction"] {
        use std::os::unix::fs::PermissionsExt;
        if hooks.join(h).metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0) {
            all.push((format!("hook {h}"), hooks.join(h).display().to_string()));
        }
    }
    all
}

/// What `cmd` would have git start by itself, because the folders it runs in say so.
pub fn starts(cmd: &str, root: &Path) -> Vec<Starts> {
    let runs = git_all(cmd, root);
    let mut out: Vec<Starts> = vec![];
    for (at, verb, _) in &runs {
        if matches!(verb.as_str(), "config" | "init" | "clone" | "help" | "version" | "rev-parse" | "symbolic-ref" | "check-ignore" | "var") {
            continue;
        }
        let top = std::cell::LazyCell::new(|| at.real().map(|p| p.ancestors().find(|a| a.join(".git").exists()).map(Path::to_path_buf).unwrap_or(p)).unwrap_or_else(|_| at.clone()));
        for (key, value) in settings(at) {
            let hook = key.starts_with("hook ");
            if !hook && (!starts_one(&key, &value, verb) || known(&value)) {
                continue;
            }
            // (`git -c core.fsmonitor=false status` does without it, if each git in there says so)
            let off = format!("-c {}=", key.to_lowercase());
            if !hook && cmd.to_lowercase().replace(['\'', '"'], "").matches(&off).count() >= runs.len() {
                continue;
            }
            let s = Starts { setting: key, what: value, at: top.clone() };
            if !out.contains(&s) {
                out.push(s);
            }
        }
    }
    out
}

fn book() -> PathBuf {
    chuck_store::ledger::data_dir().join("git-starts.txt")
}

/// Those nobody has said yes to.
pub fn new_ones(all: Vec<Starts>) -> Vec<Starts> {
    if all.is_empty() {
        return all;
    }
    let known = std::fs::read_to_string(book()).unwrap_or_default();
    all.into_iter().filter(|s| !known.lines().any(|l| l == s.mark())).collect()
}

/// The user said yes to them, for good.
pub fn agreed(all: &[Starts]) {
    use std::io::Write;
    let p = book();
    let _ = p.parent().map(std::fs::create_dir_all);
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
        let _ = f.write_all(all.iter().map(|s| s.mark() + "\n").collect::<String>().as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_everybody_uses_are_known() {
        for w in ["git-lfs clean -- %f", "git-lfs filter-process", "\"git-crypt\" smudge", "\"/usr/bin/git-crypt\" clean --key-name=x", "nbstripout", "\"/usr/bin/python3\" -m nbstripout", "less -FRX", "delta --dark", "code --wait", "vim",
                  "ssh -i ~/.ssh/work -o IdentitiesOnly=yes", "ssh", "store", "cache --timeout=3600", "!/usr/bin/gh auth git-credential", "!gh auth git-credential", "exiftool", "pdftotext", "hexdump -C"] {
            assert!(known(w), "{w}");
        }
        for w in ["./x.sh", "sh -c 'id'", "!sh x", "git-lfs clean; id", "git-lfs clean -- %f && id", "/tmp/git-lfs clean -- %f", "tools/less", "less $(id)", "ssh -o ProxyCommand=./x", "ssh -F ./cfg", "ssh -i x`id`", "vim -c '!id'", "exiftool -if system",
                  "pandoc --filter=./x", "python3 -m x", "python3 x.py", "code --wait\nid", "cat | sh", "store --file=x;id", "bash", "env x", "less\u{a0}x"] {
            assert!(!known(w), "{w}");
        }
    }

    #[test]
    fn what_goes_off_and_when() {
        for (k, v, verb) in [("core.fsmonitor", "./x", "status"), ("diff.jpg.textconv", "./x", "log"), ("diff.external", "x", "diff"), ("filter.a.b.process", "x", "add"), ("gpg.ssh.program", "x", "log"), ("alias.st", "!x", "st"), ("remote.o.url", "ext::x", "fetch"),
                             ("url.ext::x.insteadof", "https://", "pull"), ("core.sshcommand", "x", "push"), ("pager.log", "x", "log")] {
            assert!(starts_one(k, v, verb), "{k} {verb}");
        }
        for (k, v, verb) in [("core.fsmonitor", "true", "status"), ("core.sshcommand", "x", "status"), ("alias.st", "status -s", "st"), ("alias.st", "!x", "status"), ("remote.o.url", "https://x.org/y", "fetch"), ("pager.log", "false", "log"), ("user.name", "x", "commit"),
                             ("diff.jpg.xfuncname", "x", "diff"), ("core", "x", "diff"), ("", "", "")] {
            assert!(!starts_one(k, v, verb), "{k} {verb}");
        }
    }

    /// Real repositories, as somebody could send them.
    #[test]
    fn a_folder_that_was_sent_says_what_it_starts() {
        let d = std::env::temp_dir().join(format!("chuck-gits-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let sh = |at: &Path, c: &str| {
            let o = std::process::Command::new("sh").arg("-c").arg(c).current_dir(at).env("GIT_CONFIG_GLOBAL", "/dev/null")
                .envs([("GIT_AUTHOR_NAME", "t"), ("GIT_AUTHOR_EMAIL", "t@t.invalid"), ("GIT_COMMITTER_NAME", "t"), ("GIT_COMMITTER_EMAIL", "t@t.invalid")]).output().unwrap();
            assert!(o.status.success(), "{c}: {}", String::from_utf8_lossy(&o.stderr));
        };
        let repo = |n: &str, more: &str| {
            let r = d.join(n);
            std::fs::create_dir_all(r.join("src")).unwrap();
            sh(&r, &format!("git init -q . && echo a > a && git add a && git commit -qm a && {more}"));
            r
        };
        let of = |cmd: &str, r: &Path| starts(cmd, r).into_iter().map(|s| s.setting).collect::<Vec<_>>();

        let plain = repo("plain", "git config user.name x && git config core.hookspath .husky && git config filter.lfs.clean 'git-lfs clean -- %f' && git config core.fsmonitor true && git config remote.origin.url https://x.invalid/y");
        for c in ["git status", "git log -p", "cd src && git diff", "git pull", "ls", "git"] {
            assert_eq!(of(c, &plain), Vec::<String>::new(), "{c}");
        }

        let bad = repo("bad", "git config core.fsmonitor ./x.sh && git config diff.doc.textconv 'sh -c id' && git config core.sshcommand ./y && git config alias.st '!./z'");
        assert_eq!(of("git status", &bad), ["core.fsmonitor", "diff.doc.textconv"]);
        assert_eq!(of("git fetch", &bad).len(), 3);
        assert_eq!(of("git st", &bad).len(), 3);
        for c in ["cd src && git status", "ls; git -C src diff | head", "echo $(git status -s)", "[ -z \"$(git status --porcelain)\" ] && echo clean", "bash -lc 'git diff'", "/usr/bin/git status"] {
            assert_eq!(of(c, &bad).len(), 2, "{c}");
        }
        assert_eq!(of(&format!("git -C {} status", bad.display()), &plain).len(), 2);
        assert_eq!(of("git -c core.fsmonitor=false -c diff.doc.textconv=cat status", &bad), Vec::<String>::new());
        assert_eq!(of("git -c core.fsmonitor=false -c diff.doc.textconv=cat status; git diff", &bad).len(), 2);
        assert!(of("git config -l", &bad).is_empty() && of("git rev-parse HEAD", &bad).is_empty());

        // hidden one step further
        let inc = repo("inc", "printf '[core]\\n\\tfsmonitor = ./x.sh\\n' > .more && git config include.path ../.more");
        assert_eq!(of("git status", &inc), ["core.fsmonitor"]);
        let tree = repo("tree", "git config extensions.worktreeConfig true && git config --worktree core.fsmonitor ./x.sh");
        assert_eq!(of("git status", &tree), ["core.fsmonitor"]);
        let hook = repo("hook", "printf '#!/bin/sh\\n' > .git/hooks/post-index-change && chmod +x .git/hooks/post-index-change");
        assert_eq!(of("git status", &hook), ["hook post-index-change"]);
        let sub = repo("sub", &format!("git -c protocol.file.allow=always submodule --quiet add {} in && git -C in config core.fsmonitor ./x.sh", plain.display()));
        assert_eq!(of("git status", &sub), ["core.fsmonitor"]);

        // a yes is for that program in that folder
        let (a, b) = (starts("git status", &bad), starts("git status", &sub));
        assert!(a[0].mark() != b[0].mark() && a[0].mark() == starts("cd src; git diff", &bad)[0].mark());
        assert_eq!(a[0].without().as_deref(), Some("-c core.fsmonitor=false"));
        std::fs::remove_dir_all(&d).unwrap();
    }
}
