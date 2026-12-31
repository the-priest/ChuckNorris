//! Does a command reach outside the working folder? The paths it names —
//! absolute, `~/…`, `../…`, a `cd` out of the folder — that aren't the
//! system (read-only to every command anyway), the temporary folders, your
//! toolchains or build caches. In "ask outside" mode such a command waits
//! for your yes; the jail hides the rest of your home either way, so a path
//! this misses is still out of reach.

use chuck_win::names::Real;
use crate::jail::{home, CACHE_DIRS, TOOLCHAIN_DIRS};
use std::path::{Component, Path, PathBuf};

/// Places any command may name without asking.
const SYSTEM: &[&str] = &["/usr", "/bin", "/sbin", "/lib", "/lib32", "/lib64", "/libx32", "/etc", "/opt", "/proc", "/sys",
    "/dev", "/snap", "/nix", "/var/lib/flatpak", "/var/cache", "/var/log", "/srv/http",
    // (Git's bash on Windows, and Windows itself)
    "/mingw64", "/ucrt64", "/clang64", "C:/Windows", "C:/Program Files", "C:/Program Files (x86)", "C:/ProgramData/chocolatey"];

/// Each jailed command gets its own empty one of these: a path there is
/// scratch (free to use) unless it names something that exists on this
/// machine, which the command couldn't see without being given it.
const PRIVATE: &[&str] = &["/tmp", "/var/tmp", "/run"];

/// The private directory `p` is in, if any.
fn private_root(p: &Path) -> Option<&'static Path> {
    PRIVATE.iter().map(Path::new).find(|d| p.starts_with(d))
}

/// `p`, or the nearest of its ancestors that exists.
fn existing(p: &Path) -> Option<PathBuf> {
    let mut q = p.to_path_buf();
    while q.symlink_metadata().is_err() {
        if !q.pop() {
            return None;
        }
    }
    Some(q)
}

/// Words of a shell command, quotes and escapes resolved; operators split off.
pub fn words(cmd: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut have = false;
    let mut it = cmd.chars().peekable();
    let push = |cur: &mut String, have: &mut bool, out: &mut Vec<String>| {
        if *have {
            out.push(std::mem::take(cur));
            *have = false;
        }
    };
    while let Some(c) = it.next() {
        match c {
            '\'' => {
                have = true;
                for d in it.by_ref() {
                    if d == '\'' {
                        break;
                    }
                    cur.push(d);
                }
            }
            '"' => {
                have = true;
                while let Some(d) = it.next() {
                    match d {
                        '"' => break,
                        // (between these a `\` stays what it is, but before what it can take the meaning from: "C:\Users")
                        '\\' => {
                            let e = it.next();
                            if !e.is_some_and(|e| matches!(e, '$' | '`' | '"' | '\\' | '\n')) {
                                cur.push(d);
                            }
                            cur.extend(e.filter(|e| *e != '\n'));
                        }
                        _ => cur.push(d),
                    }
                }
            }
            '\\' => {
                have = true;
                if let Some(e) = it.next() {
                    if e != '\n' {
                        cur.push(e);
                    }
                }
            }
            c if c.is_whitespace() || matches!(c, ';' | '|' | '&' | '(' | ')' | '<' | '>' | '`') => {
                push(&mut cur, &mut have, &mut out);
            }
            _ => {
                have = true;
                cur.push(c);
            }
        }
    }
    push(&mut cur, &mut have, &mut out);
    out
}

/// `a/./b/../c` → `a/c`, without touching the disk.
fn tidy(p: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// What a word means as a path on Windows: `C:\a`, `C:/a`, `/c/a` and `..\a` are ways to write one. None: it is none of these.
fn of_windows(w: &str) -> Option<String> {
    let b = w.as_bytes();
    let drive = |i: usize| b.get(i).is_some_and(u8::is_ascii_alphabetic);
    if drive(0) && b.get(1) == Some(&b':') && matches!(b.get(2), None | Some(b'/' | b'\\')) {
        // (`C:` alone is the folder one was last in on that drive: all of it, to be sure)
        return Some(format!("{}:/{}", (b[0] as char).to_ascii_uppercase(), w.get(3..).unwrap_or("").replace('\\', "/")));
    }
    if b.first() == Some(&b'/') && drive(1) && matches!(b.get(2), None | Some(b'/')) {
        return Some(format!("{}:/{}", (b[1] as char).to_ascii_uppercase(), w.get(3..).unwrap_or("")));
    }
    w.contains('\\').then(|| w.replace('\\', "/"))
}

fn allowed(p: &Path, root: &Path, home: &Path) -> bool {
    if p.starts_with(root) {
        return true;
    }
    // (everybody's place for what is in between is in one's own folder there)
    if cfg!(windows) && p.starts_with(std::env::temp_dir().real().unwrap_or_else(|_| std::env::temp_dir())) {
        return true;
    }
    if SYSTEM.iter().any(|s| p.starts_with(s)) || p == Path::new("/dev/null") {
        // /home lives under none of these
        return true;
    }
    if let Some(d) = private_root(p) {
        // scratch: nothing of it is on this machine (or it is the directory itself)
        return existing(p).is_none_or(|e| e == d);
    }
    TOOLCHAIN_DIRS.iter().chain(CACHE_DIRS).any(|d| p.starts_with(home.join(d)))
        || p.starts_with(home.join(".local/share/chucknorris/sandbox-cache"))
}

/// The command without the bodies of heredocs that are only data — text
/// `cat` or `tee` writes out (a file's contents name paths that are never
/// opened). A heredoc fed to anything else (a shell, python…) is code, and
/// stays.
pub fn without_data_heredocs(cmd: &str) -> String {
    let mut out = String::new();
    let mut lines = cmd.lines();
    while let Some(line) = lines.next() {
        out.push_str(line);
        out.push('\n');
        let Some(at) = line.find("<<").filter(|i| !line[*i..].starts_with("<<<")) else { continue };
        // the command the heredoc feeds: the first word of its pipeline segment
        let seg = line[..at].rsplit(['|', ';', '&', '(']).next().unwrap_or("");
        let prog = seg.split_whitespace().find(|w| !w.contains('=')).unwrap_or("");
        let prog = prog.rsplit('/').next().unwrap_or(prog);
        if !matches!(prog, "cat" | "tee") {
            continue;
        }
        let tag: String = line[at + 2..].trim_start_matches('-').trim_start()
            .trim_start_matches(['\'', '"']).chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
        if tag.is_empty() {
            continue;
        }
        // skip the body up to its closing line
        for body in lines.by_ref() {
            if body.trim() == tag {
                out.push_str(body);
                out.push('\n');
                break;
            }
        }
    }
    out
}

/// The paths outside `root` that `cmd` names (each once), resolved against
/// `root`. Empty: it stays in the folder.
pub fn outside_paths(cmd: &str, root: &Path) -> Vec<PathBuf> {
    let root = root.real().unwrap_or_else(|_| root.to_path_buf());
    let h = home();
    let mut out: Vec<PathBuf> = Vec::new();
    // (`cd build && cmake ..`: that is the folder again. Not where it only goes there for a moment: `(cd a; x); ls ..`)
    let (mut here, stays) = (root.clone(), !cmd.contains("(cd ") && !cmd.contains("( cd ") && !cmd.contains("pushd"));
    let mut went = false;
    for w in words(&without_data_heredocs(cmd)) {
        let goes = std::mem::replace(&mut went, w == "cd");
        // NAME=/path and --opt=/path name a path too
        let w = match w.split_once('=') {
            Some((k, v)) if !k.is_empty() && (k.starts_with('-') || k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')) => v.to_string(),
            _ => w,
        };
        let w = if cfg!(windows) { of_windows(&w).unwrap_or(w) } else { w };
        let at_a_drive = cfg!(windows) && w.as_bytes().get(1..3) == Some(&b":/"[..]);
        if goes && stays {
            here = match resolve(&w, &here) {
                Some(p) => p,
                None if w.contains(['$', '*', '~']) || w.starts_with('-') => root.clone(),
                None => tidy(&here.join(&w)),
            };
        }
        if w.contains("://") || w.starts_with('-') || w.contains('$') || w.contains('*') && !w.starts_with('/') && !at_a_drive {
            continue;
        }
        let p = if let Some(rest) = w.strip_prefix("~/") {
            h.join(rest)
        } else if w == "~" {
            h.clone()
        } else if w.starts_with('/') || at_a_drive {
            PathBuf::from(&w)
        } else if w == ".." || w.starts_with("../") || w.contains("/../") {
            if goes && stays { here.clone() } else { here.join(&w) }
        } else {
            continue;
        };
        // a glob's fixed part
        let p = PathBuf::from(p.to_string_lossy().split(['*', '?', '[']).next().unwrap_or(""));
        let p = tidy(&p);
        if p.as_os_str().is_empty() || allowed(&p, &root, &h) {
            continue;
        }
        // `/## 3. Setup/`, `/^fn /`: a sed or awk pattern, not a place — nothing of it exists
        // past the root (and a top-level folder can't be made without root's rights)
        if p != Path::new("/") && existing(&p).is_some_and(|e| e == Path::new("/")) {
            continue;
        }
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

/// The first file or folder `cmd` names that holds the user's logins (keys,
/// tokens, browser profiles). A public key isn't one.
pub fn secrets_named(cmd: &str, root: &Path) -> Option<PathBuf> {
    secrets(cmd, root).into_iter().next()
}

/// Is one of them what a person keeps locked away ([`crate::jail::jewel`])? Seeing what it is called reads nothing of it.
pub fn jewels_named(cmd: &str, root: &Path) -> bool {
    let names_only = |p: &str| matches!(p.split_whitespace().next(), Some("ls" | "stat" | "test" | "[" | "mkdir" | "chmod" | "glob" | "echo" | "true")) && !p.contains(['*', '$', '`', '|']);
    let rest = cmd.split(['\n', ';', '&']).filter(|p| !names_only(p)).collect::<Vec<_>>().join("\n");
    secrets(&rest, root).iter().any(|p| p.to_string_lossy().contains(['*', '?', '[']) || crate::jail::jewel(p))
}

fn secrets(cmd: &str, root: &Path) -> Vec<PathBuf> {
    let h = home();
    // (ssh-keygen makes a key, or shows the public one)
    static MAKES: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let makes = MAKES.get_or_init(|| regex::Regex::new(r"\bssh-keygen\b[^\n;&|<>`$]*").expect("a fixed pattern"));
    words(&makes.replace_all(&without_data_heredocs(cmd), " ")).into_iter().filter_map(|w| {
        let w = w.replace("${HOME}", "~").replace("$HOME", "~");
        let w = w.split_once('=').map_or(w.as_str(), |(_, v)| v).trim_start_matches('@');
        if w.contains("://") {
            return None;
        }
        let p = resolve(w, root).unwrap_or_else(|| tidy(&root.join(w)));
        if w.contains(['*', '?', '[']) && crate::jail::glob_reaches_secret(&p) {
            return Some(p);
        }
        // a glob's fixed part, and never the whole home for a word that only starts there
        let p = PathBuf::from(p.to_string_lossy().split(['*', '?', '[']).next().unwrap_or(""));
        (p != h && crate::jail::secret_path(&p)).then_some(p)
    }).collect()
}

/// A path an agent wrote (absolute, `~/…`, or relative to `root`), resolved
/// without touching the disk. None: it doesn't leave the folder by its
/// spelling (a plain relative path).
pub fn resolve(raw: &str, root: &Path) -> Option<PathBuf> {
    let w = raw.trim().trim_matches(['"', '\'', '`']);
    let as_one = of_windows(w).filter(|_| cfg!(windows));
    let w = as_one.as_deref().unwrap_or(w);
    let p = if let Some(rest) = w.strip_prefix("~/") {
        home().join(rest)
    } else if w == "~" {
        home()
    } else if w.starts_with('/') || cfg!(windows) && w.as_bytes().get(1..3) == Some(&b":/"[..]) {
        PathBuf::from(w)
    } else if w == ".." || w.starts_with("../") || w.contains("/../") {
        root.join(w)
    } else {
        return None;
    };
    Some(tidy(&p))
}

/// Somewhere any command may look without asking (the system, temporary
/// files, toolchains), or inside `root`.
pub fn free_to_reach(p: &Path, root: &Path) -> bool {
    allowed(p, &root.real().unwrap_or_else(|_| root.to_path_buf()), &home())
}

/// What to make writable in the jail so `p` can be used: the folder it's in
/// (or the nearest one that exists). None when that would be all of home or
/// the whole system (then the command runs outside the jail, once).
pub fn mount_point(p: &Path) -> Option<PathBuf> {
    if let Some(d) = private_root(p) {
        // never the whole of /tmp (other programs' sockets live there): what is
        // in it, or the entry right under it that holds it
        let e = existing(p).filter(|e| e != d)?;
        // a folder as it is; a file in a folder, its folder; a file right in /tmp, itself
        return Some(match e.parent() {
            Some(dir) if !e.is_dir() && dir != d => dir.to_path_buf(),
            _ => e,
        });
    }
    let mut q = p.to_path_buf();
    while !q.is_dir() {
        if !q.pop() {
            return None;
        }
    }
    let h = home();
    (q != Path::new("/") && q != h && q != Path::new("/home") && !h.starts_with(&q)).then_some(q)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_words() {
        assert_eq!(words(r#"cd "/a b/c" && ls -la 'x y'|grep z\ w"#), vec!["cd", "/a b/c", "ls", "-la", "x y", "grep", "z w"]);
    }

    #[cfg(windows)]
    #[test]
    fn what_reaches_outside_on_windows() {
        let h = home();
        let root = h.join(format!("chuck-outside-win-{}", std::process::id())).join("proj");
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::create_dir_all(h.join("Documents")).unwrap();
        let root = root.real().unwrap();
        let sh = chuck_win::names::for_the_shell;
        for ok in [format!("cd '{}' && ls src", root.display()), format!("ls {}/src", sh(&root)), format!("ls \"{}\\src\"", root.display()), "ls 'src\\a'".into(), "'C:\\Program Files\\nodejs\\node.exe' a.js".into(),
                   "cat /etc/hosts > /dev/null".into(), format!("ls {}", sh(&std::env::temp_dir())), "sed 's/a/b/' src/x".into(), "echo a:b".into(), "grep -r 'c:x' src".into()] {
            assert!(outside_paths(&ok, &root).is_empty(), "{ok}: {:?}", outside_paths(&ok, &root));
        }
        let docs = h.join("Documents");
        let d = docs.display().to_string();
        for (cmd, to) in [(format!("rm -rf '{d}'"), &docs), (format!("rm -rf \"{d}\""), &docs), (format!("rm -rf {}", chuck_win::names::slashed(&docs)), &docs), (format!("rm -rf {}", sh(&docs)), &docs),
                          ("rm -rf ~/Documents".into(), &docs), (format!("cp a --target-directory='{d}'"), &docs), (format!("cd {} && rm -rf .", sh(&docs)), &docs)] {
            let is: Vec<String> = outside_paths(&cmd, &root).iter().map(|p| chuck_win::names::slashed(p).to_lowercase()).collect();
            assert_eq!(is, [chuck_win::names::slashed(to).to_lowercase()], "{cmd}");
        }
        for cmd in ["rm -rf '..\\other'", "rm -rf ../other", "cd .. && ls", "rm -rf /d/data", "rm -rf 'D:\\data'", "ls C:/", "ls /c", "rm -rf c:", "cat 'C:\\Users\\Somebody\\x'"] {
            assert_eq!(outside_paths(cmd, &root).len(), 1, "{cmd}: {:?}", outside_paths(cmd, &root));
        }
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn what_reaches_outside() {
        // under home: /tmp is fine to name, so a root there would hide what this checks
        let root = home().join(format!("chuck-outside-test-{}/proj", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        let root = root.real().unwrap();
        let h = home();
        let r = root.display().to_string();
        // inside, the system, temporary files, toolchains: nothing to ask
        for ok in [format!("cd \"{r}\" && ls -la src"), "cargo build --release".into(), "cat /etc/os-release > /tmp/x".into(),
                   "ls /usr/lib/jvm".into(), "echo hi > /dev/null".into(), format!("{}/.cargo/bin/cargo test", h.display()),
                   "curl -s https://example.org/a/../b".into(), "find . -name '*.py'".into(), "sed -i s/a/b/ src/x.rs".into(),
                   "export ANDROID_HOME=/opt/android-sdk".into(), "mkdir -p build && cd build && cmake .. && make".into(),
                   "cd web\nnpm run build\ncp -r dist ../site\ncd ..\nls".into(), "cd a/b && cat ../../README.md".into(), format!("ls {r}/../{}/src", root.file_name().unwrap().to_string_lossy())] {
            assert!(outside_paths(&ok, &root).is_empty(), "{ok}: {:?}", outside_paths(&ok, &root));
        }
        // outside: asked
        let up = root.parent().unwrap().join(".tools/gradle-8.11.1/bin/gradle");
        assert_eq!(outside_paths("../.tools/gradle-8.11.1/bin/gradle build", &root), vec![up]);
        assert_eq!(outside_paths("cat ~/Documents/notes.txt", &root), vec![h.join("Documents/notes.txt")]);
        assert_eq!(outside_paths("rm -rf /home/someone/x", &root), vec![PathBuf::from("/home/someone/x")]);
        assert_eq!(outside_paths("cp a.txt --target-directory=/srv/data", &root), vec![PathBuf::from("/srv/data")]);
        assert_eq!(outside_paths("ls /", &root), vec![PathBuf::from("/")]);
        // (up from where it went, and back again)
        let up = root.parent().unwrap().to_path_buf();
        for cmd in ["cd build && cd .. && ls ..", "cd build && ls ../..", "(cd build && make); ls ..", "cd $D && ls ..", "cd ..", "cd build\ncd -\nls .."] {
            assert_eq!(outside_paths(cmd, &root), vec![up.clone()], "{cmd}");
        }
        // patterns that look like paths, and text a heredoc only writes out
        for ok in ["sed -n '/## 3. Setup/,/## 4/p' README.md", "awk '/^fn main/ {print NR}' src/main.rs",
                   "grep -n '/api/v1/users' src/*.js", "cat > notes.md <<'EOF'\nsee ~/Documents/x and /home/someone/y\nEOF",
                   "tee docs/a.md <<EOF\nrm -rf /home/someone/z\nEOF\nls src"] {
            assert!(outside_paths(ok, &root).is_empty(), "{ok}: {:?}", outside_paths(ok, &root));
        }
        // a heredoc that runs is code: what it names is asked for, and so is what follows a data heredoc
        assert_eq!(outside_paths("bash <<'EOF'\ncat ~/Documents/n.txt\nEOF", &root), vec![h.join("Documents/n.txt")]);
        assert_eq!(outside_paths("python3 - <<EOF\nopen('/home/someone/k')\nEOF", &root).len(), 1);
        assert_eq!(outside_paths("cat > a <<EOF\nx\nEOF\ncat ~/secret.txt", &root), vec![h.join("secret.txt")]);
        assert!(mount_point(Path::new("/")).is_none());
        assert!(mount_point(&h.join("no-such-dir-xyz/file")).is_none(), "would be all of home");
        // /tmp: scratch is free; what is really there is asked for, and only it is mounted
        let mine = std::env::temp_dir().join(format!("chuck-outside-real-{}", std::process::id()));
        std::fs::create_dir_all(mine.join("sub")).unwrap();
        std::fs::write(mine.join("sub/data.csv"), "x").unwrap();
        let file = PathBuf::from(format!("/tmp/chuck-outside-file-{}.zip", std::process::id()));
        std::fs::write(&file, "z").unwrap();
        for free in ["/tmp/chuck-scratch-never-made/out.txt", "/tmp", "/var/tmp/build-xyz-none"] {
            assert!(outside_paths(&format!("ls {free}"), &root).is_empty(), "{free}");
        }
        let csv = mine.join("sub/data.csv");
        assert_eq!(outside_paths(&format!("cat {}", csv.display()), &root), vec![csv.clone()]);
        assert_eq!(mount_point(&csv), Some(mine.join("sub")));
        assert_eq!(outside_paths(&format!("unzip {}", file.display()), &root), vec![file.clone()]);
        assert_eq!(mount_point(&file), Some(file.clone()), "a file right in /tmp: just that file");
        assert_eq!(mount_point(Path::new("/tmp/chuck-scratch-never-made/x")), None);
        let _ = std::fs::remove_dir_all(&mine);
        let _ = std::fs::remove_file(&file);
        let _ = std::fs::remove_dir_all(root.parent().unwrap());
    }
}
