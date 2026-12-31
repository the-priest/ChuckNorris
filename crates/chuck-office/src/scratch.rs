//! Where things in between go: one folder of this Chuck's own, which nobody
//! else on the computer can read or guess, gone when Chuck ends. What a Chuck
//! that was killed left behind goes the next time.

use std::io::Write;
#[cfg(windows)]
use chuck_win::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Duration;

const BEFORE: &str = "chuck-of-";
/// Those there are now, each with the folder it is in.
static HERE: Mutex<Vec<(PathBuf, PathBuf)>> = Mutex::new(Vec::new());

/// The folder itself (made again, should a cleaner have taken it).
pub fn place() -> Result<PathBuf, String> {
    place_in(&std::env::temp_dir())
}

/// What is to take the place of `of`, written beside it first: from its first letter on nobody may read it who couldn't read that.
pub fn write_as(tmp: &Path, of: &Path, data: &[u8]) -> std::io::Result<()> {
    let _ = std::fs::remove_file(tmp);
    let like = std::fs::metadata(of).ok().map(|m| m.permissions());
    let mut o = std::fs::OpenOptions::new();
    o.write(true).create_new(true).mode(like.as_ref().map_or(0o666, |p| p.mode() & 0o777));
    o.open(tmp)?.write_all(data)?;
    // (all of it: what this user's umask took away, and the bits beyond reading and writing)
    like.map_or(Ok(()), |p| std::fs::set_permissions(tmp, p))
}

/// One whose name leaves so many letters free, for a program that puts a socket into it: the whole name of a socket may
/// be 107 letters long, and a `TMPDIR` can be nearly that by itself.
pub fn short(free: usize) -> Result<PathBuf, String> {
    let d = place()?;
    let fits = |d: &Path| cfg!(windows) || d.as_os_str().len() + free <= 107;
    if fits(&d) {
        return Ok(d);
    }
    let others = [Some(PathBuf::from("/tmp")), std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from), Some(PathBuf::from("/var/tmp"))];
    Ok(others.into_iter().flatten().filter_map(|all| place_in(&all).ok()).find(|d| fits(d)).unwrap_or(d))
}

fn place_in(all: &Path) -> Result<PathBuf, String> {
    let mut here = HERE.lock().unwrap_or_else(|e| e.into_inner());
    let at = here.iter().position(|(a, _)| a == all);
    if let Some((_, d)) = at.map(|i| &here[i]).filter(|(_, d)| d.is_dir()) {
        return Ok(d.clone());
    }
    if here.is_empty() {
        extern "C" fn end() {
            for (_, d) in std::mem::take(&mut *HERE.lock().unwrap_or_else(|e| e.into_inner())) {
                let _ = std::fs::remove_dir_all(d);
            }
        }
        // (safe: it only takes folders away, once, when the program ends)
        unsafe { libc::atexit(end) };
    }
    if at.is_none() {
        sweep(all);
    }
    let own: String = crate::lock::random::<8>()?.iter().map(|b| format!("{b:02x}")).collect();
    let d = all.join(format!("{BEFORE}{}-{own}", std::process::id()));
    // (not "if it isn't there": one that is there already isn't ours)
    std::fs::DirBuilder::new().mode(0o700).create(&d).map_err(|e| format!("couldn't make a folder in {}: {e}", all.display()))?;
    match at {
        Some(i) => here[i].1 = d.clone(),
        None => here.push((all.to_path_buf(), d.clone())),
    }
    Ok(d)
}

/// A name in it that nothing has yet.
pub fn name(ext: &str) -> Result<PathBuf, String> {
    static N: AtomicUsize = AtomicUsize::new(0);
    Ok(place()?.join(format!("{}.{ext}", N.fetch_add(1, Ordering::Relaxed))))
}

/// A folder in it that nothing has yet.
pub fn folder(kind: &str) -> Result<PathBuf, String> {
    let d = name(kind)?;
    std::fs::create_dir(&d).map_err(|e| format!("couldn't make {}: {e}", d.display()))?;
    Ok(d)
}

/// Folders of Chucks that are gone. (Only this user's, and only after a day:
/// a Chuck in a container has a number that says nothing out here.)
fn sweep(all: &Path) {
    #[cfg(unix)]
    let mine = { let Ok(me) = std::fs::metadata("/proc/self").map(|m| m.uid()) else { return }; move |m: &std::fs::Metadata| m.uid() == me };
    // (the folder they are in is only this user's there)
    #[cfg(windows)]
    let mine = |_: &std::fs::Metadata| true;
    for e in std::fs::read_dir(all).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Some(pid) = name.strip_prefix(BEFORE).and_then(|n| n.split('-').next()).and_then(|n| n.parse::<u32>().ok()) else { continue };
        let old = e.path().symlink_metadata().is_ok_and(|m| m.is_dir() && mine(&m) && m.modified().ok().and_then(|t| t.elapsed().ok()).is_some_and(|a| a > Duration::from_secs(86_400)));
        if old && !alive(pid) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

fn alive(pid: u32) -> bool {
    #[cfg(windows)]
    return chuck_win::running::alive(pid);
    #[cfg(unix)]
    Path::new(&format!("/proc/{pid}")).exists()
}

#[cfg(test)]
mod tests {
    use super::*;

    // (who may read a file is decided by its folder on Windows)
    #[cfg(unix)]
    #[test]
    fn what_takes_a_files_place_is_as_private() {
        let d = folder("as").unwrap();
        let (old, tmp) = (d.join("diary"), d.join(".diary"));
        for mode in [0o600, 0o640, 0o755] {
            std::fs::write(&old, "a").unwrap();
            std::fs::set_permissions(&old, std::fs::Permissions::from_mode(mode)).unwrap();
            // (what a Chuck that was killed left there, open to all, is not written into)
            std::fs::write(&tmp, "left").unwrap();
            let held = std::fs::File::open(&tmp).unwrap();
            write_as(&tmp, &old, b"b").unwrap();
            assert_eq!((std::fs::metadata(&tmp).unwrap().mode() & 0o777, std::fs::read(&tmp).unwrap()), (mode, b"b".to_vec()));
            assert_eq!(std::io::read_to_string(held).unwrap(), "left");
        }
        write_as(&tmp, &d.join("new"), b"c").unwrap();
        assert_eq!(std::fs::read(&tmp).unwrap(), b"c");
    }

    #[test]
    fn its_own_and_nobody_elses() {
        let d = place().unwrap();
        #[cfg(unix)]
        assert_eq!(std::fs::metadata(&d).unwrap().mode() & 0o777, 0o700);
        assert_ne!(name("x").unwrap(), name("x").unwrap());
        assert!(folder("dir").unwrap().starts_with(&d));
        // one with room for a socket, however long the usual one's name is
        let deep = std::env::temp_dir().join(format!("chuck-deep-{}-{}", std::process::id(), "a-long-name-".repeat(7)));
        std::fs::create_dir_all(&deep).unwrap();
        let far = place_in(&deep).unwrap();
        assert!(far.starts_with(&deep) && far.is_dir());
        assert_eq!(place_in(&deep).unwrap(), far);
        let near = short(60).unwrap();
        assert!(near.as_os_str().len() + 60 <= 107 && near.is_dir(), "{}", near.display());
        assert_eq!(short(60).unwrap(), near);
        #[cfg(unix)]
        assert_eq!(std::fs::metadata(&near).unwrap().mode() & 0o777, 0o700);
        std::fs::remove_dir_all(&deep).unwrap();
        // what was left by one that is gone goes, what may be in use stays
        let all = folder("all").unwrap();
        let long_ago = std::time::SystemTime::now() - Duration::from_secs(3 * 86_400);
        // (one that is there: the first of all, or on Windows, which has none of that number, this one)
        let there = format!("chuck-of-{}-cc", if cfg!(windows) { std::process::id() } else { 1 });
        for (n, old) in [("chuck-of-4194999-aa", true), ("chuck-of-4194999-bb", false), (&there[..], true), ("chuck-other", true)] {
            std::fs::create_dir(all.join(n)).unwrap();
            if old {
                #[cfg(windows)]
                chuck_win::fs::set_mtime(&all.join(n), long_ago).unwrap();
                #[cfg(unix)]
                std::fs::File::open(all.join(n)).unwrap().set_modified(long_ago).unwrap();
            }
        }
        sweep(&all);
        let mut left: Vec<String> = std::fs::read_dir(&all).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        left.sort();
        let mut stays = [&there[..], "chuck-of-4194999-bb", "chuck-other"];
        stays.sort();
        assert_eq!(left, stays);
    }
}
