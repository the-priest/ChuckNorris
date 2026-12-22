//! Where programs are. Started from the menu, by a schedule or over SSH, a
//! process doesn't get what the user's shell adds to PATH in a terminal: the
//! `node` of nvm, `cargo`, whatever `pip install --user` put in place. Those
//! folders are the same for everybody, so they are looked for by name.

use std::path::{Path, PathBuf};

/// Of a version manager: before the system's own, as in a terminal.
const FIRST: &[&str] = &[".volta/bin", ".local/share/fnm/aliases/default/bin", ".local/share/mise/shims", ".asdf/shims", ".pyenv/shims", ".rbenv/shims",
    ".sdkman/candidates/java/current/bin"];
/// The rest: behind the system's own.
const LAST: &[&str] = &[".local/bin", "bin", ".cargo/bin", "go/bin", ".bun/bin", ".deno/bin", ".npm-global/bin", ".local/share/pnpm", ".yarn/bin",
    ".poetry/bin", ".dotnet", ".dotnet/tools", ".composer/vendor/bin", ".config/composer/vendor/bin", "miniconda3/bin", "anaconda3/bin", "miniforge3/bin"];
const SYSTEM: &[&str] = &["/usr/local/bin", "/usr/bin", "/bin", "/usr/local/sbin", "/usr/sbin", "/sbin", "/snap/bin", "/usr/local/go/bin",
    "/home/linuxbrew/.linuxbrew/bin", "/opt/homebrew/bin", "/var/lib/flatpak/exports/bin"];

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

/// `path` with the folders it lacks and this home has.
pub fn full(path: &str, home: &Path) -> String {
    let has: Vec<PathBuf> = std::env::split_paths(path).filter(|p| !p.as_os_str().is_empty()).collect();
    let new = |p: &PathBuf| !has.contains(p) && p.is_dir();
    // (one that is there already was chosen: no other version before it)
    let first: Vec<PathBuf> = if has.iter().any(|p| p.starts_with(home.join(".nvm"))) { vec![] } else { nvm(home).into_iter().collect() }
        .into_iter().chain(FIRST.iter().map(|d| home.join(d))).filter(|p| new(p)).collect();
    let last: Vec<PathBuf> = SYSTEM.iter().map(PathBuf::from).chain(LAST.iter().map(|d| home.join(d))).chain([home.join(".local/share/flatpak/exports/bin")]).filter(|p| new(p)).collect();
    std::env::join_paths(first.into_iter().chain(has.iter().cloned()).chain(last)).ok().and_then(|p| p.into_string().ok()).unwrap_or_else(|| path.to_string())
}

/// The same for this process and all it starts. (First thing in `main`: no
/// other thread may be running.)
pub fn complete() {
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
