//! The real system, as triggers see it: a folder's fingerprint, the failed
//! units, how full a disk is, what a (read-only) command prints.

use crate::shell::read_only_problem;
use crate::when::Probe;
use std::path::Path;
use std::time::Duration;

pub struct SystemProbe;

/// The newest mtime, file count, size and names in a file or folder: cheap, and it
/// changes when anything in it does, also when a file is only renamed.
pub fn tree_signature(path: &str, limit: usize) -> String {
    let p = crate::when_expand(path);
    let p = Path::new(&p);
    let Ok(meta) = p.metadata() else { return "missing".into() };
    let ns = |m: &std::fs::Metadata| m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_nanos());
    if meta.is_file() {
        return format!("{}:{}", ns(&meta), meta.len());
    }
    let (mut newest, mut n, mut size, mut names) = (0u128, 0usize, 0u64, 0u64);
    let walk = walkdir::WalkDir::new(p).follow_links(false).into_iter().filter_entry(|e| e.depth() == 0
        || !(e.file_type().is_dir() && {
            let name = e.file_name().to_string_lossy();
            name.starts_with('.') || ["node_modules", "__pycache__", "target", ".venv"].contains(&name.as_ref())
        }));
    for e in walk.flatten().filter(|e| e.file_type().is_file()) {
        if let Ok(m) = e.metadata() {
            // (added up, as a folder may list them in another order next time)
            let name = e.path().strip_prefix(p).unwrap_or(e.path()).as_os_str().as_encoded_bytes();
            names = names.wrapping_add(name.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)));
            newest = newest.max(ns(&m));
            n += 1;
            size += m.len();
        }
        if n >= limit {
            break;
        }
    }
    format!("{newest}:{n}:{size}:{names:x}")
}

/// The computer's own battery under `dir`: how full (0 to 100), on the charger?
pub fn battery(dir: &Path) -> Option<(f64, bool)> {
    let read = |p: &Path, f: &str| std::fs::read_to_string(p.join(f)).ok().map(|s| s.trim().to_string());
    for e in std::fs::read_dir(dir).ok()?.flatten() {
        let p = e.path();
        // (a mouse or a headset has a battery too: `scope` says so)
        if read(&p, "type").as_deref() == Some("Battery") && read(&p, "scope").as_deref() != Some("Device") {
            let full = read(&p, "capacity")?.parse::<f64>().ok()?;
            return Some((full.clamp(0.0, 100.0), read(&p, "status").is_some_and(|s| s != "Discharging")));
        }
    }
    None
}

impl Probe for SystemProbe {
    fn signature(&self, path: &str) -> String {
        tree_signature(path, 20_000)
    }

    fn failed_units(&self) -> Vec<String> {
        let mut out = Vec::new();
        for scope in [&["--failed"][..], &["--user", "--failed"][..]] {
            if let Ok(o) = std::process::Command::new("systemctl").args(scope).args(["--plain", "--no-legend", "--no-pager"])
                .stdin(std::process::Stdio::null()).stderr(std::process::Stdio::null()).output()
            {
                out.extend(String::from_utf8_lossy(&o.stdout).lines().filter_map(|l| l.split_whitespace().next())
                    .map(String::from));
            }
        }
        out
    }

    fn disk_percent(&self, path: &str) -> Option<f64> {
        // (`/` is the disk Windows is on)
        #[cfg(windows)]
        return chuck_win::fs::room(Path::new(&crate::when_expand(path))).map(|(free, all)| 100.0 * (1.0 - free as f64 / all.max(1) as f64));
        #[cfg(unix)]
        let p = std::ffi::CString::new(crate::when_expand(path)).ok()?;
        #[cfg(unix)]
        let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
        #[cfg(unix)]
        if unsafe { libc::statvfs(p.as_ptr(), &mut s) } != 0 {
            return None;
        }
        // as df counts it: used / (used + available to users)
        #[cfg(unix)]
        let (used, avail) = ((s.f_blocks - s.f_bfree) as f64, s.f_bavail as f64);
        #[cfg(unix)]
        (used + avail > 0.0).then(|| 100.0 * used / (used + avail))
    }

    fn battery(&self) -> Option<(f64, bool)> {
        #[cfg(windows)]
        return chuck_win::battery().map(|(full, plugged)| (full * 100.0, plugged));
        #[cfg(unix)]
        battery(Path::new("/sys/class/power_supply"))
    }

    fn boot(&self) -> String {
        #[cfg(windows)]
        return chuck_win::boot();
        #[cfg(unix)]
        std::fs::read_to_string("/proc/sys/kernel/random/boot_id").unwrap_or_default().trim().to_string()
    }

    fn run(&self, cmd: &str) -> String {
        let jail = chuck_sandbox::bwrap().is_some();
        let why = read_only_problem(cmd, !jail);
        if !why.is_empty() {
            return format!("(not run: {why})");
        }
        let home = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_else(|| "/".into());
        let mut o = chuck_tools::RunOpts::new(&home);
        o.timeout = Duration::from_secs(60);
        // the whole system read-only; the network stays (checkupdates asks the mirrors)
        o.wrap = jail.then(|| chuck_sandbox::Jail::new(&home).read_only().wrap());
        chuck_tools::bash(cmd, o).output
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folders_mark_changes_with_all_that_is_in_it() {
        let d = std::env::temp_dir().join(format!("chuck-mark-{}", std::process::id()));
        std::fs::create_dir_all(d.join("sub")).unwrap();
        for f in ["a.txt", "b.txt", "sub/c.txt"] {
            std::fs::write(d.join(f), "same").unwrap();
        }
        let mark = || tree_signature(d.to_str().unwrap(), 1000);
        let mut seen = vec![mark()];
        assert_eq!(mark(), seen[0]);
        std::fs::rename(d.join("a.txt"), d.join("z.txt")).unwrap();
        seen.push(mark());
        std::fs::rename(d.join("z.txt"), d.join("sub/z.txt")).unwrap();
        seen.push(mark());
        std::fs::remove_file(d.join("b.txt")).unwrap();
        seen.push(mark());
        std::fs::write(d.join("sub/c.txt"), "other").unwrap();
        seen.push(mark());
        assert!((0..seen.len()).all(|i| !seen[..i].contains(&seen[i])), "{seen:?}");
        // (what is hidden, and what a build makes, isn't looked at)
        std::fs::create_dir_all(d.join("target")).unwrap();
        std::fs::write(d.join("target/x"), "x").unwrap();
        assert_eq!(Some(&mark()), seen.last());
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(mark(), "missing");
    }
}
