//! Where programs are. Started from the menu, by a schedule or over SSH, a
//! process doesn't get what the user's shell adds to PATH in a terminal: the
//! `node` of nvm, `cargo`, whatever `pip install --user` put in place. Those
//! folders are the same for everybody, so they are looked for by name.

#[cfg(unix)]
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

/// Of a version manager: before the system's own, as in a terminal.
const FIRST: &[&str] = &[".volta/bin", ".local/share/fnm/aliases/default/bin", ".local/share/mise/shims", ".asdf/shims", ".pyenv/shims", ".rbenv/shims",
    ".sdkman/candidates/java/current/bin"];
/// The rest: behind the system's own.
const LAST: &[&str] = &[".local/bin", "bin", ".cargo/bin", "go/bin", ".bun/bin", ".deno/bin", ".npm-global/bin", ".local/share/pnpm", ".yarn/bin",
    ".poetry/bin", ".dotnet", ".dotnet/tools", ".composer/vendor/bin", ".config/composer/vendor/bin", "miniconda3/bin", "anaconda3/bin", "miniforge3/bin"];
const SYSTEM: &[&str] = &["/usr/local/bin", "/usr/bin", "/bin", "/usr/local/sbin", "/usr/sbin", "/sbin", "/snap/bin", "/usr/local/go/bin",
    "/home/linuxbrew/.linuxbrew/bin", "/opt/homebrew/bin", "/var/lib/flatpak/exports/bin"];

#[cfg(windows)]
pub fn room(p: &Path) -> Option<u64> {
    chuck_win::fs::room(p).map(|r| r.0)
}

/// The bytes free for this user where `p` is, or would be.
#[cfg(unix)]
pub fn room(p: &Path) -> Option<u64> {
    let there = p.ancestors().find(|a| a.exists())?;
    let c = std::ffi::CString::new(there.as_os_str().as_bytes()).ok()?;
    // SAFETY: a path that ends in nothing, and a place for the answer
    unsafe {
        let mut s: libc::statvfs = std::mem::zeroed();
        (libc::statvfs(c.as_ptr(), &mut s) == 0).then(|| s.f_bavail as u64 * s.f_frsize as u64)
    }
}

/// nvm's node: the version its `default` names, else the newest.
fn nvm(home: &Path) -> Option<PathBuf> {
    let dir = home.join(".nvm");
    let mut all: Vec<(Vec<u32>, PathBuf)> = std::fs::read_dir(dir.join("versions/node")).ok()?.flatten()
        .map(|e| (e.file_name().to_string_lossy().trim_start_matches('v').split('.').map(|n| n.parse().unwrap_or(0)).collect(), e.path().join("bin")))
        .filter(|(_, p)| p.join("node").exists()).collect();
    all.sort();
    let want: Vec<u32> = std::fs::read_to_string(dir.join("alias/default")).unwrap_or_default().trim().trim_start_matches('v').split('.').map_while(|n| n.parse().ok()).collect();
    let i = all.iter().rposition(|(v, _)| !want.is_empty() && v.starts_with(&want)).unwrap_or(all.len().checked_sub(1)?);
    Some(all.swap_remove(i).1)
}

/// Where installers put programs on Windows. (What is installed while Chuck runs changes the PATH of others, not his.)
fn windows() -> Vec<PathBuf> {
    [("LOCALAPPDATA", "Microsoft/WinGet/Links"), ("APPDATA", "npm"), ("ProgramFiles", "nodejs"), ("ProgramFiles", "GitHub CLI"), ("LOCALAPPDATA", "Programs/Python/Python313"), ("LOCALAPPDATA", "Programs/Python/Python312"), ("ProgramFiles", "ffmpeg/bin")]
        .iter().filter(|_| cfg!(windows)).filter_map(|(v, d)| Some(Path::new(&std::env::var_os(v)?).join(d).components().collect())).collect()
}

/// `path` with the folders it lacks and this home has.
pub fn full(path: &str, home: &Path) -> String {
    let has: Vec<PathBuf> = std::env::split_paths(path).filter(|p| !p.as_os_str().is_empty()).collect();
    let new = |p: &PathBuf| !has.contains(p) && p.is_dir();
    // (one that is there already was chosen: no other version before it)
    let first: Vec<PathBuf> = if has.iter().any(|p| p.starts_with(home.join(".nvm"))) { vec![] } else { nvm(home).into_iter().collect() }
        .into_iter().chain(FIRST.iter().map(|d| home.join(d))).filter(|p| new(p)).collect();
    let last: Vec<PathBuf> = SYSTEM.iter().map(PathBuf::from).chain(LAST.iter().map(|d| home.join(d))).chain([home.join(".local/share/flatpak/exports/bin")]).chain(windows()).filter(|p| new(p)).collect();
    std::env::join_paths(first.into_iter().chain(has.iter().cloned()).chain(last)).ok().and_then(|p| p.into_string().ok()).unwrap_or_else(|| path.to_string())
}

/// A service, a container or a script may start Chuck without a home, or with one that is no place at all: it is the
/// one the system has for this user then. What is said about places that way counts for nothing, as the rules for it have it.
fn at_home() {
    if !std::env::var_os("HOME").is_some_and(|h| Path::new(&h).is_absolute()) {
        #[cfg(windows)]
        let known = std::env::var_os("USERPROFILE").map(PathBuf::from);
        // SAFETY: nothing else runs yet that could ask the same
        #[cfg(unix)]
        let known = unsafe {
            let u = libc::getpwuid(libc::geteuid());
            (!u.is_null() && !(*u).pw_dir.is_null()).then(|| PathBuf::from(std::ffi::OsStr::from_bytes(std::ffi::CStr::from_ptr((*u).pw_dir).to_bytes())))
        };
        std::env::set_var("HOME", known.filter(|h| h.is_absolute()).unwrap_or_else(|| "/".into()));
    }
    for v in ["XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_STATE_HOME", "XDG_CACHE_HOME", "XDG_RUNTIME_DIR"] {
        if std::env::var_os(v).is_some_and(|d| !Path::new(&d).is_absolute()) {
            std::env::remove_var(v);
        }
    }
}

/// The same for this process and all it starts. (First thing in `main`: no
/// other thread may be running.)
pub fn complete() {
    at_home();
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from).filter(|h| h.is_absolute()) {
        std::env::set_var("PATH", full(&std::env::var("PATH").unwrap_or_default(), &home));
    }
}

/// The same as a line for the start of a command on another machine.
pub fn remote() -> &'static str {
    "for d in /usr/local/bin /usr/sbin /sbin /snap/bin /opt/homebrew/bin \"$HOME/.local/bin\" \"$HOME/.cargo/bin\" \"$HOME/go/bin\" \"$HOME/.bun/bin\" \
$(ls -d \"$HOME\"/.nvm/versions/node/*/bin 2>/dev/null | sort -V | tail -1); do case \":$PATH:\" in *\":$d:\"*) ;; *) [ -d \"$d\" ] && PATH=\"$PATH:$d\" ;; esac; done"
}

#[cfg(test)]
mod tests {
    use super::*;

    // (nvm for Windows and the like put themselves into the PATH, which has other signs there)
    #[cfg(unix)]
    #[test]
    fn what_a_terminal_would_find_is_found() {
        let h = std::env::temp_dir().join(format!("chuck-path-{}", std::process::id()));
        for (v, d) in [("v18.2.0", ""), ("v20.11.1", ""), ("v22.3.0", ""), ("", ".cargo/bin"), ("", ".pyenv/shims")] {
            let d = if v.is_empty() { h.join(d) } else { h.join(format!(".nvm/versions/node/{v}/bin")) };
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("node"), "").unwrap();
        }
        let at = |d: &str| h.join(d).display().to_string();
        let p = full("/usr/bin:/bin", &h);
        assert!(p.starts_with(&format!("{}:{}:/usr/bin:/bin:", at(".nvm/versions/node/v22.3.0/bin"), at(".pyenv/shims"))), "{p}");
        assert!(p.contains(&at(".cargo/bin")) && !p.contains(".deno") && p.matches("/usr/bin").count() == 1, "{p}");
        std::fs::create_dir_all(h.join(".nvm/alias")).unwrap();
        std::fs::write(h.join(".nvm/alias/default"), "20\n").unwrap();
        assert!(full("/usr/bin", &h).contains("v20.11.1"));
        // in a terminal nothing changes that is there already
        let own = format!("{}:/usr/bin", at(".nvm/versions/node/v18.2.0/bin"));
        let p = full(&own, &h);
        assert!(p.contains("v18.2.0") && !p.contains("v20") && full(&p, &h) == p, "{p}");
        let _ = std::fs::remove_dir_all(&h);
        let r = std::process::Command::new("sh").args(["-c", &format!("PATH=/bin:/usr/bin; {}; echo \"$PATH\"", remote())]).output().unwrap();
        let r = String::from_utf8_lossy(&r.stdout).to_string();
        assert!(r.starts_with("/bin:/usr/bin:/usr/local/bin:/usr/sbin"), "{r}");
    }
}
