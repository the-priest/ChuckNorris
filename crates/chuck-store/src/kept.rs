//! What a job takes away outside the reach of Undo is kept for a month, so a
//! mistake there can be taken back as well: a folder it deleted, a file it
//! wrote over, the history of a repository.
//!
//! What is deleted gets a second name in Chuck's data folder first (a hard
//! link): that costs no time and no room, and the data is there until that
//! name goes too. On another disk, and of what is written over in place, a
//! small copy is made. Where neither can be, nobody deletes it unasked.
//!
//! Programs of a job find `rm.sh` as `rm`, so loops, scripts and `find -exec`
//! are covered like a command that says what it deletes; what never calls `rm`
//! (`find -delete`, `mv` over something, `>`) is kept by who runs the command,
//! with [`Keeper::take`].
//!
//! ~/.local/share/chucknorris/kept/<when>-<pid>-<n>/ holds what one command
//! took: `why`, then `<slot>/path` (the folder it was in) and `<slot>/is/`
//! (what was in it), and `by` once the command is over.

use serde::{Deserialize, Serialize};
use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// So long it is kept, if the disk has room.
pub const DAYS: u64 = 30;
/// What can't be linked is copied, up to this much.
const COPY: u64 = 200 << 20;
/// This part of the disk stays free, or the oldest of it goes.
const FREE: f64 = 0.05;
const RM: &str = include_str!("rm.sh");
const NAMES: &str = include_str!("names.sh");
/// Of no worth without what is running.
const PASSING: &[&str] = &["pid", "lock", "swp", "swo", "sock", "pyc", "pyo"];

/// What happens to something: it goes (its name does), or it is written over in place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum How {
    Gone,
    Changed,
}

/// No copy of it can be kept. Its size, as far as it was counted.
#[derive(Clone, Debug, PartialEq)]
pub struct CannotKeep(pub PathBuf, pub u64);

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Note {
    /// The command, or what was done.
    why: String,
    at: i64,
    #[serde(default)]
    files: u64,
    #[serde(default)]
    bytes: u64,
}

/// One thing that was done, and what it took.
#[derive(Clone, Debug)]
pub struct Kept {
    pub id: String,
    pub why: String,
    pub at: i64,
    /// What was there, by where it was.
    pub things: Vec<PathBuf>,
    pub files: u64,
    pub bytes: u64,
}

/// What a `rm` didn't do, because nothing of it could be kept: its words, and where it was called.
#[derive(Clone, Debug, PartialEq)]
pub struct Refused {
    pub args: Vec<OsString>,
    pub at: PathBuf,
}

impl Refused {
    /// Done after all, now that the user said yes. -> what `rm` said, if it couldn't
    pub fn delete(&self) -> Result<(), String> {
        let o = Command::new(real_rm()).args(&self.args).current_dir(&self.at).stdin(Stdio::null()).output().map_err(|e| e.to_string())?;
        if o.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&o.stderr).trim().to_string()) }
    }

    pub fn said(&self) -> String {
        let named: Vec<String> = self.args.iter().map(|a| a.to_string_lossy()).filter(|a| !a.starts_with('-')).map(|a| a.into_owned()).collect();
        named.join(", ")
    }
}

/// Keeps what one command takes away.
#[derive(Debug)]
pub struct Keeper {
    dir: PathBuf,
    project: Option<PathBuf>,
    /// What was made after this is the job's own.
    since: SystemTime,
    slots: AtomicU32,
}

fn base() -> PathBuf {
    let d = crate::ledger::data_dir();
    d.canonicalize().unwrap_or_else(|_| real(&d)).join("kept")
}

fn real(p: &Path) -> PathBuf {
    match (p.canonicalize(), p.parent(), p.file_name()) {
        (Ok(r), ..) if p.symlink_metadata().is_ok_and(|m| !m.file_type().is_symlink()) => r,
        (_, Some(d), Some(n)) if d != Path::new("") => real(d).join(n),
        _ => p.to_path_buf(),
    }
}

fn real_rm() -> PathBuf {
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).filter(|d| d.is_absolute() && !d.starts_with(base()))
        .map(|d| d.join("rm")).find(|p| p.is_file()).unwrap_or_else(|| "/bin/rm".into())
}

fn there(p: &Path) -> bool {
    p.symlink_metadata().is_ok()
}

/// (files, bytes) of it. A second name for the same data counts too.
fn size(p: &Path) -> (u64, u64) {
    walk(p).flatten().filter(|e| !e.file_type().is_dir())
        .fold((0, 0), |(n, b), e| (n + 1, b + e.metadata().map_or(0, |m| m.len())))
}

/// Made again by itself, thrown away already, or the system's own to clear.
fn worthless(p: &Path) -> bool {
    let home = real(Path::new(&std::env::var_os("HOME").unwrap_or_default()));
    let named = |n: &str| p.components().any(|c| c.as_os_str() == n);
    let trash = p.components().any(|c| c.as_os_str() == "Trash" || c.as_os_str() == ".Trash" || c.as_os_str().as_bytes().starts_with(b".Trash-"));
    named(".cache") || cfg!(target_os = "macos") && p.starts_with(home.join("Library/Caches")) || named("node_modules") || named("__pycache__") || trash || p.starts_with(base())
        || p.extension().is_some_and(|x| PASSING.iter().any(|n| x == *n)) && !p.is_dir()
        || ["CACHEDIR.TAG", "pyvenv.cfg", ".rustc_info.json"].iter().any(|n| p.join(n).exists())
        || !p.starts_with(&home) && ["/tmp", "/var/tmp", "/dev", "/proc", "/sys", "/run", "/var/cache", "/var/log", "/var/lib/apt/lists",
                                      "/private/tmp", "/private/var/tmp", "/private/var/folders", "/private/var/log"].iter().any(|d| p.starts_with(d))
}

/// Everything in `args` with these options, into the folder `to`. -> done, whole
#[cfg(target_os = "macos")]
fn cp(how: &[&str], from: &Path, to: &Path) -> bool {
    // (`-c` lets both share what is in them; where that can't be, it copies)
    // (without its data a second time, as links are: on the same disk only)
    let near = || from.symlink_metadata().ok().zip(to.metadata().ok()).is_some_and(|(a, b)| a.dev() == b.dev());
    if how == ["-al"] || how != ["-a"] && !near() {
        return false;
    }
    let ok = Command::new("/bin/cp").args([if near() { "-ac" } else { "-a" }, "--"]).arg(from).arg(to.join(from.file_name().unwrap_or_default())).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .status().is_ok_and(|s| s.success());
    if !ok {
        gone(&to.join(from.file_name().unwrap_or_default()));
    }
    ok
}

/// Everything in `args` with these options, into the folder `to`. -> done, whole
#[cfg(not(target_os = "macos"))]
fn cp(how: &[&str], from: &Path, to: &Path) -> bool {
    let ok = Command::new("cp").args(how).arg("-t").arg(to).arg("--").arg(from).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())
        .status().is_ok_and(|s| s.success());
    if !ok {
        gone(&to.join(from.file_name().unwrap_or_default()));
    }
    ok
}

/// Taken away whole, also where folders in it can't be written in.
fn gone(p: &Path) {
    let r = if p.symlink_metadata().is_ok_and(|m| m.is_dir()) { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) };
    if r.is_err() && there(p) {
        // (folders only: a file here may be a second name of one that is in use)
        for e in walk(p).flatten().filter(|e| e.file_type().is_dir()) {
            let _ = std::fs::set_permissions(e.path(), PermissionsExt::from_mode(0o700));
        }
        let _ = std::fs::remove_dir_all(p);
    }
}

/// A small file copied without another program, if there is nothing about it that needs one.
fn small(p: &Path, m: &std::fs::Metadata, to: &Path) -> std::io::Result<()> {
    let name = std::ffi::CString::new(p.as_os_str().as_bytes())?;
    #[cfg(target_os = "macos")]
    let more = unsafe { libc::listxattr(name.as_ptr(), std::ptr::null_mut(), 0, libc::XATTR_NOFOLLOW) };
    #[cfg(not(target_os = "macos"))]
    let more = unsafe { libc::llistxattr(name.as_ptr(), std::ptr::null_mut(), 0) };
    if more > 0 {
        return Err(std::io::ErrorKind::Unsupported.into());
    }
    std::fs::copy(p, to)?;
    std::fs::File::options().write(true).open(to).or_else(|_| std::fs::File::open(to))?.set_times(std::fs::FileTimes::new().set_modified(m.modified()?).set_accessed(m.accessed()?))
}

/// Everything in it and itself (what a link leads to is none of it).
fn walk(p: impl AsRef<Path>) -> walkdir::IntoIter {
    walkdir::WalkDir::new(p).follow_root_links(false).into_iter()
}

/// Later than anything is made.
fn never() -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(u32::MAX.into())
}

fn secs(t: SystemTime) -> i64 {
    t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

impl Keeper {
    /// For what `why` is about to do. `project`: the folder Undo looks after. What was made after `since` is
    /// the job's own, and may go. None: there is nowhere to keep anything.
    pub fn new(why: &str, project: Option<&Path>, since: SystemTime) -> Option<Keeper> {
        static N: AtomicU32 = AtomicU32::new(0);
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default();
        let at = now.as_secs() as i64;
        let dir = base().join(format!("{at:010}-{}-{:09}-{}", std::process::id(), now.subsec_nanos(), N.fetch_add(1, Relaxed)));
        std::fs::DirBuilder::new().recursive(true).mode(0o700).create(&dir).ok()?;
        let note = Note { why: why.chars().take(2000).collect(), at, ..Note::default() };
        std::fs::write(dir.join("why"), serde_json::to_vec(&note).ok()?).ok()?;
        Some(Keeper { dir, project: project.map(real), since, slots: AtomicU32::new(0) })
    }

    /// What the command's environment needs for its `rm` to be ours. `or_not`: it deletes also what can't be kept.
    pub fn env(&self, or_not: bool) -> Vec<(String, String)> {
        let has = |n: &str| std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).any(|d| d.join(n).is_file());
        let Some(bin) = ours().filter(|_| ["cp", "xargs", "du", "awk", "find"].into_iter().all(has)) else { return Vec::new() };
        let s = |p: &Path| p.to_string_lossy().into_owned();
        let home = real(Path::new(&std::env::var_os("HOME").unwrap_or_default()));
        let mut e = vec![("PATH".into(), format!("{}:{}", s(&bin), std::env::var("PATH").unwrap_or_default())), ("CHUCK_KEPT".into(), s(&self.dir)),
                         ("CHUCK_RM".into(), s(&real_rm())), ("CHUCK_HOME".into(), s(&home)), ("CHUCK_COPY".into(), (COPY >> 10).to_string()),
                         ("CHUCK_PROJECT".into(), self.project.as_deref().map(s).unwrap_or_default())];
        if cfg!(target_os = "macos") {
            let t = self.since.duration_since(UNIX_EPOCH).unwrap_or_default();
            e.push(("CHUCK_SINCE".into(), format!("{}.{:09}", t.as_secs(), t.subsec_nanos())));
        }
        if or_not {
            e.push(("CHUCK_KEPT_OR_NOT".into(), "1".into()));
        }
        e
    }

    /// `p` is about to go, or to be written over. -> it is kept (or needn't be)
    pub fn take(&self, p: &Path, how: How) -> Result<(), CannotKeep> {
        // (what is written over is what a link leads to; what goes is the link)
        let p = if how == How::Changed { p.canonicalize().unwrap_or_else(|_| real(p)) } else { real(p) };
        let Ok(m) = p.symlink_metadata() else { return Ok(()) };
        let (Some(at), Some(name)) = (p.parent(), p.file_name()) else { return Err(CannotKeep(p, 0)) };
        if self.dir.starts_with(&p) {
            return Err(CannotKeep(p, 0));
        }
        let repo = || name == ".git" || m.is_dir() && walk(&p).flatten().any(|e| e.file_name() == ".git");
        let undo = self.project.as_ref().is_some_and(|r| p.starts_with(r)) && !(how == How::Gone && repo());
        if undo || worthless(&p) || !m.is_dir() && !m.is_file() && !m.file_type().is_symlink() {
            return Ok(());
        }
        if how == How::Changed && !m.is_file() {
            return Ok(());
        }
        // (what this job made itself may go)
        if !m.is_dir() && m.created().is_ok_and(|t| t >= self.since) {
            return Ok(());
        }
        let slot = self.dir.join(format!("a.{}", self.slots.fetch_add(1, Relaxed)));
        let is = slot.join("is");
        if std::fs::create_dir_all(&is).is_err() || std::fs::write(slot.join("path"), at.as_os_str().as_bytes()).is_err() {
            return Err(CannotKeep(p, m.len()));
        }
        if how == How::Gone && cp(&["-al"], &p, &is) {
            return Ok(());
        }
        // (a copy's own date of birth says nothing about what it is a copy of)
        let _ = std::fs::write(slot.join("copied"), format!("{} {}", m.dev(), m.ino()));
        // (where folders are never linked, that is asked now)
        if cfg!(target_os = "macos") && m.is_dir() && walk(&p).flatten().filter(|e| e.file_type().is_file()).all(|e| e.metadata().is_ok_and(|m| m.created().is_ok_and(|t| t >= self.since))) {
            let _ = std::fs::write(slot.join("own"), "");
        }
        if how == How::Changed && m.len() < 1 << 20 && small(&p, &m, &is.join(name)).is_ok() {
            return Ok(());
        }
        if cp(&["-a", "--reflink=always"], &p, &is) {
            return Ok(());
        }
        let bytes = size(&p).1;
        if bytes <= COPY && cp(&["-a"], &p, &is) {
            return Ok(());
        }
        gone(&slot);
        Err(CannotKeep(p, bytes))
    }

    /// The same for many. -> what can't be kept
    pub fn take_all(&self, all: &[(PathBuf, How)]) -> Vec<CannotKeep> {
        let (gone, rest): (Vec<_>, Vec<_>) = all.iter().partition(|(_, h)| *h == How::Gone && all.len() > 20);
        let mut not: Vec<CannotKeep> = rest.into_iter().filter_map(|(p, h)| self.take(p, *h).err()).collect();
        // (one program for hundreds of files, not one each)
        for some in gone.chunks(2000) {
            let c = Command::new("sh").arg(ours().unwrap_or_else(|| base().join("bin")).join("rm")).arg("--").args(some.iter().map(|(p, _)| p)).envs(self.env(false)).env("CHUCK_ONLY_KEEP", "1").stdin(Stdio::null()).output();
            if !c.is_ok_and(|o| o.status.success()) {
                not.extend(some.first().map(|(p, _)| CannotKeep(p.parent().unwrap_or(p).to_path_buf(), some.iter().map(|(p, _)| size(p).1).sum())));
                for e in std::fs::read_dir(&self.dir).into_iter().flatten().flatten().filter(|e| e.file_name().as_bytes().starts_with(b"no.")) {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
        not
    }

    /// The command is over: what is still there, or is of no worth, isn't kept. -> what is, and what `rm` left undone
    pub fn settle(self) -> (Option<Kept>, Vec<Refused>) {
        let mut refused = Vec::new();
        for e in std::fs::read_dir(&self.dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "at")) {
            if let (Ok(at), Ok(args)) = (std::fs::read(&e), std::fs::read(e.with_extension(""))) {
                let args = args.split(|b| *b == 0).filter(|a| !a.is_empty()).map(|a| OsStr::from_bytes(a).to_owned()).collect();
                refused.push(Refused { args, at: PathBuf::from(OsString::from_vec(at.strip_suffix(b"\n").unwrap_or(&at).to_vec())) });
            }
            let _ = std::fs::remove_file(e.with_extension(""));
            let _ = std::fs::remove_file(e);
        }
        (settled(&self.dir, self.since, true), refused)
    }
}

/// A copy of `p`, which is about to be written over. None: it needs none, or none can be made.
pub fn copy(p: &Path, why: &str, project: Option<&Path>, since: SystemTime) -> Option<Kept> {
    let k = Keeper::new(why, project, since)?;
    let _ = k.take(p, How::Changed);
    settled(&k.dir, since, false)
}

/// The folder with our `rm`, made where it isn't; with our `find` and `xargs` too, where theirs would use an `rm` of their own.
fn ours() -> Option<PathBuf> {
    let inside = |n: &str| {
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).map(|d| d.join(n)).find(|p| p.is_file()).and_then(|p| p.canonicalize().ok())
            .and_then(|p| Some(p.file_name()?.to_string_lossy().into_owned())).is_some_and(|n| n.contains("busybox") || n.contains("toybox"))
    };
    let own = inside("find") || inside("xargs");
    let bin = base().join(if own { "bin-too" } else { "bin" });
    let mut all = vec![("rm", RM)];
    if own {
        all.extend([("find", NAMES), ("xargs", NAMES)]);
    }
    for (name, text) in all {
        let at = bin.join(name);
        if std::fs::read(&at).is_ok_and(|t| t == text.as_bytes()) && at.metadata().is_ok_and(|m| m.mode() & 0o100 != 0) {
            continue;
        }
        std::fs::create_dir_all(&bin).ok()?;
        let new = bin.join(format!(".{name}.{}", std::process::id()));
        std::fs::File::create(&new).and_then(|mut f| f.write_all(text.as_bytes())).ok()?;
        std::fs::set_permissions(&new, PermissionsExt::from_mode(0o755)).ok()?;
        std::fs::rename(&new, &at).ok()?;
    }
    Some(bin)
}

/// (slot, where it was, the kept thing) of an entry.
fn slots(dir: &Path) -> Vec<(PathBuf, PathBuf, PathBuf)> {
    let mut v: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path())
        .filter_map(|slot| Some((PathBuf::from(OsString::from_vec(std::fs::read(slot.join("path")).ok()?)), slot)))
        .flat_map(|(at, slot)| std::fs::read_dir(slot.join("is")).into_iter().flatten().flatten().map(move |e| (slot.clone(), at.join(e.file_name()), e.path())))
        .collect();
    v.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| a.0.cmp(&b.0)));
    v
}

/// `over`: what is still there as it was needn't be kept.
fn settled(dir: &Path, since: SystemTime, over: bool) -> Option<Kept> {
    let mut anything = false;
    for (slot, was, is) in slots(dir) {
        let same = |a: &Path, b: &Path| match (a.symlink_metadata(), b.symlink_metadata()) {
            (Ok(a), Ok(b)) if a.is_dir() && b.is_dir() => true,
            (Ok(l), Ok(m)) if l.is_symlink() && m.is_symlink() => a.read_link().ok() == b.read_link().ok(),
            (Ok(a), Ok(b)) => a.ino() == b.ino() && a.dev() == b.dev() || a.is_file() && b.is_file() && a.len() == b.len() && a.modified().ok() == b.modified().ok(),
            _ => false,
        };
        // it is still there as it was; everything in it was made by this job; there is nothing in it
        let mine = |m: &std::fs::Metadata| m.created().is_ok_and(|t| t >= since);
        // (a link may have been made anew here: when it was made says nothing)
        let (mut any, mut files, mut own, mut all) = (false, false, !slot.join("copied").exists(), true);
        for e in walk(&is).flatten() {
            let now = e.path().strip_prefix(&is).ok().filter(|r| !r.as_os_str().is_empty()).map_or_else(|| was.clone(), |r| was.join(r));
            all &= same(e.path(), &now);
            if e.file_type().is_file() {
                (any, files) = (true, true);
                own &= e.metadata().is_ok_and(|m| mine(&m));
            } else if !e.file_type().is_dir() {
                any = true;
            }
        }
        own |= slot.join("own").exists();
        if over && all || files && own || worthless(&was) {
            gone(&is);
        } else {
            anything |= any;
        }
    }
    // (empty folders are of worth only beside something else)
    let left = if anything { slots(dir) } else { Vec::new() };
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.is_dir()) {
        let _ = std::fs::remove_file(e.join("all"));
        if !left.iter().any(|(s, ..)| *s == e) {
            gone(&e);
        }
    }
    if left.is_empty() {
        gone(dir);
        return None;
    }
    let mut note: Note = std::fs::read(dir.join("why")).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default();
    (note.files, note.bytes) = left.iter().map(|(.., is)| size(is)).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    if note.at == 0 {
        note.at = secs(dir.metadata().and_then(|m| m.modified()).unwrap_or(UNIX_EPOCH));
    }
    let _ = std::fs::write(dir.join("by"), serde_json::to_vec(&note).unwrap_or_default());
    read(dir)
}

fn read(dir: &Path) -> Option<Kept> {
    let note: Note = serde_json::from_slice(&std::fs::read(dir.join("by")).ok()?).ok()?;
    let mut things: Vec<PathBuf> = slots(dir).into_iter().map(|(_, was, _)| was).collect();
    things.dedup();
    (!things.is_empty()).then(|| Kept { id: dir.file_name().unwrap_or_default().to_string_lossy().into_owned(), why: note.why, at: note.at, things, files: note.files, bytes: note.bytes })
}

/// The folders of what was done, newest first; what a Chuck that was killed left is settled first.
#[cfg(not(target_os = "macos"))]
fn running(p: u32) -> bool {
    Path::new(&format!("/proc/{p}")).exists()
}

#[cfg(target_os = "macos")]
fn running(p: u32) -> bool {
    chuck_mac::alive(p as i32)
}

fn entries() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(base()).into_iter().flatten().flatten().map(|e| e.path())
        .filter(|p| p.file_name().and_then(OsStr::to_str).is_some_and(|n| n.as_bytes().first().is_some_and(u8::is_ascii_digit))).collect();
    // (by the second, then by the part of it: the program's own number is between them)
    v.sort_by_cached_key(|p| {
        let n: Vec<u64> = p.file_name().and_then(OsStr::to_str).unwrap_or_default().split('-').map(|n| n.parse().unwrap_or(0)).collect();
        let n = |i: usize| n.get(i).copied().unwrap_or(0);
        std::cmp::Reverse((n(0), n(2), n(3), n(1)))
    });
    v.retain(|d| {
        let by = d.file_name().and_then(OsStr::to_str).and_then(|n| n.split('-').nth(1)?.parse::<u32>().ok());
        d.join("by").exists() || by.is_some_and(|p| p != std::process::id() && !running(p)) && settled(d, never(), true).is_some()
    });
    v
}

/// What can be had back, newest first.
pub fn list() -> Vec<Kept> {
    entries().iter().filter_map(|d| read(d)).collect()
}

fn entry(id: &str) -> Result<PathBuf, String> {
    let d = base().join(id);
    if id.is_empty() || id.contains('/') || id.starts_with('.') || !d.join("by").exists() {
        return Err("that isn't kept any more".into());
    }
    Ok(d)
}

/// `f` with the right to change things in `dir`, even one that was made read-only.
fn into<T>(dir: Option<&Path>, f: impl FnOnce() -> std::io::Result<T>) -> std::io::Result<T> {
    let shut = dir.and_then(|d| Some((d, d.metadata().ok()?.permissions().mode() & 0o7777))).filter(|(_, m)| m & 0o300 != 0o300);
    if let Some((d, m)) = shut {
        std::fs::set_permissions(d, PermissionsExt::from_mode(m | 0o700))?;
    }
    let r = f();
    if let Some((d, m)) = shut {
        let _ = std::fs::set_permissions(d, PermissionsExt::from_mode(m));
    }
    r
}

/// `was`, or what stands in for it at `from`, out of the way: kept itself, among what was there before something was brought back.
fn aside(now: &mut Option<Keeper>, was: &Path, from: &Path) -> std::io::Result<()> {
    if now.is_none() {
        *now = Keeper::new("what was there before something was brought back", None, never());
    }
    let k = now.as_ref().ok_or_else(|| std::io::Error::other("there is no room to keep what is there now"))?;
    let slot = k.dir.join(format!("a.{}", k.slots.fetch_add(1, Relaxed)));
    std::fs::create_dir_all(slot.join("is"))?;
    std::fs::write(slot.join("path"), was.parent().unwrap_or(was).as_os_str().as_bytes())?;
    into(from.parent(), || crate::checkpoint::moved(from, &slot.join("is").join(was.file_name().unwrap_or_default())))
}

/// What is in `from` goes into `to`, two copies of the folder `was`. Of what both have in different versions the one
/// that is more to be trusted stays, `better`: the one from `from`? The other one is put aside.
fn fold(from: &Path, to: &Path, was: &Path, better: bool, now: &mut Option<Keeper>) -> std::io::Result<()> {
    let when = to.metadata()?.modified()?;
    for e in std::fs::read_dir(from)? {
        let (a, b, was) = { let e = e?; (e.path(), to.join(e.file_name()), was.join(e.file_name())) };
        if let (Ok(x), Ok(y)) = (a.symlink_metadata(), b.symlink_metadata()) {
            if x.is_dir() && y.is_dir() {
                fold(&a, &b, &was, better, now)?;
                continue;
            }
            if x.ino() == y.ino() && x.dev() == y.dev() {
                continue;
            }
            aside(now, &was, if better { &b } else { &a })?;
            if !better {
                continue;
            }
        }
        into(a.parent(), || into(b.parent(), || crate::checkpoint::moved(&a, &b)))?;
    }
    let _ = std::fs::File::open(to).and_then(|d| d.set_modified(when));
    Ok(())
}

/// Two programs of one command that deleted a folder, and one in it (or the same), at the same moment have each kept
/// what they still saw of it: together they have all of it. -> what is left to be brought back
fn together(mut all: Vec<(PathBuf, PathBuf, PathBuf)>, now: &mut Option<Keeper>) -> std::io::Result<Vec<(PathBuf, PathBuf, PathBuf)>> {
    let folder = |p: &Path| p.symlink_metadata().is_ok_and(|m| m.is_dir());
    // (what Chuck itself kept, before the command, is the oldest)
    let age = |slot: &Path| (slot.file_name().is_none_or(|n| !n.as_bytes().starts_with(b"a.")), slot.join("path").metadata().and_then(|m| m.modified()).ok());
    let mut i = 0;
    while i < all.len() {
        let (slot, was, is) = all[i].clone();
        i += 1;
        if !folder(&is) {
            continue;
        }
        // (they are in the order of their paths: what is in a folder comes after it)
        let mut others: Vec<_> = all[i..].iter().filter(|(_, w, a)| w.starts_with(&was) && folder(a)).map(|x| (age(&x.0), x.clone())).collect();
        others.sort_by_key(|x| x.0);
        let (older, younger): (Vec<_>, Vec<_>) = others.into_iter().partition(|x| x.0 < age(&slot));
        // (the oldest has the last word, so it comes last of the older ones, and nothing younger overrules anything)
        for (better, (_, it)) in older.into_iter().rev().map(|x| (true, x)).chain(younger.into_iter().map(|x| (false, x))) {
            let rel = it.1.strip_prefix(&was).map(Path::to_path_buf).unwrap_or_default();
            let mut to = is.clone();
            let mut way = true;
            for c in rel.components() {
                to.push(c);
                match to.symlink_metadata() {
                    Ok(m) => way &= m.is_dir(),
                    Err(_) if way => into(to.parent(), || std::fs::create_dir(&to))?,
                    Err(_) => {}
                }
            }
            // (something else is in its place there: it comes back by itself, after this one)
            if way {
                fold(&it.2, &to, &it.1, better, now)?;
                if let (true, Ok(m)) = (better, it.2.metadata()) {
                    std::fs::set_permissions(&to, m.permissions())?;
                }
                all.retain(|x| x.2 != it.2);
            }
        }
    }
    Ok(all)
}

/// Everything of it to where it was. What is there now makes way, and is kept itself. -> (what is back, what couldn't be and why)
pub fn back(id: &str) -> Result<(Vec<PathBuf>, Vec<String>), String> {
    let d = entry(id)?;
    let (mut done, mut not) = (Vec::new(), Vec::new());
    let mut now: Option<Keeper> = None;
    let all = together(slots(&d), &mut now).map_err(|e| format!("{} (all of it is still in {})", crate::whole::plain(&e), d.display()))?;
    for (slot, was, is) in all {
        // written over in place, and it has another name somewhere: both get back what was in it
        let ino = std::fs::read_to_string(slot.join("copied")).unwrap_or_default();
        let r = if was.symlink_metadata().is_ok_and(|m| m.is_file() && m.nlink() > 1 && ino == format!("{} {}", m.dev(), m.ino())) {
            if now.is_none() {
                now = Keeper::new("what was there before something was brought back", None, never());
            }
            now.as_ref().and_then(|k| k.take(&was, How::Changed).ok()).ok_or_else(|| std::io::Error::other("no copy could be made of what is there now")).and_then(|()| {
                let of = is.metadata()?;
                std::fs::set_permissions(&was, PermissionsExt::from_mode(0o600))?;
                std::io::copy(&mut std::fs::File::open(&is)?, &mut std::fs::File::options().write(true).truncate(true).open(&was)?)?;
                std::fs::File::options().write(true).open(&was)?.set_modified(of.modified()?)?;
                std::fs::set_permissions(&was, of.permissions())
            })
        } else {
            if there(&was) { aside(&mut now, &was, &was) } else { was.parent().map_or(Ok(()), std::fs::create_dir_all) }
                .and_then(|()| into(was.parent(), || crate::checkpoint::moved(&is, &was)))
        };
        match r {
            Ok(()) => done.push(was),
            Err(e) => not.push(format!("{}: {} (the copy is {})", was.display(), crate::whole::plain(&e), is.display())),
        }
    }
    if let Some(k) = now {
        settled(&k.dir, never(), true);
    }
    if not.is_empty() {
        gone(&d);
    }
    done.dedup();
    Ok((done, not))
}

/// Not kept any longer: now it is gone, and the disk has its room back. -> so much
pub fn let_go(id: &str) -> Result<u64, String> {
    let d = entry(id)?;
    let bytes = read(&d).map_or(0, |k| k.bytes);
    gone(&d);
    if d.exists() { Err(format!("{} couldn't be deleted", d.display())) } else { Ok(bytes) }
}

/// What is older than a month goes, and the oldest where the disk is almost full.
pub fn tidy() {
    let full = || {
        let mut s: libc::statvfs = unsafe { std::mem::zeroed() };
        std::ffi::CString::new(base().as_os_str().as_bytes()).is_ok_and(|p| unsafe { libc::statvfs(p.as_ptr(), &mut s) } == 0 && (s.f_bavail as f64) < s.f_blocks as f64 * FREE)
    };
    let now = secs(SystemTime::now());
    // (where an earlier Chuck kept the files it wrote over)
    for e in std::fs::read_dir(crate::ledger::data_dir().join("backups")).into_iter().flatten().flatten() {
        if e.metadata().and_then(|m| m.modified()).is_ok_and(|t| now - secs(t) > DAYS as i64 * 86_400) {
            gone(&e.path());
        }
    }
    for d in entries().into_iter().rev() {
        let at = d.file_name().and_then(OsStr::to_str).and_then(|n| n.split('-').next()?.parse::<i64>().ok()).unwrap_or(0);
        // (what went in the last day stays, whatever the disk is like)
        if now - at > DAYS as i64 * 86_400 || now - at > 86_400 && full() {
            gone(&d);
        }
    }
}

impl Kept {
    /// "~/Documents/thesis (12 files, 3.4 MB)"
    pub fn said(&self) -> String {
        let more = self.things.len().saturating_sub(3);
        let named: Vec<String> = self.things.iter().take(3).map(|p| short(p)).collect();
        format!("{}{} ({}, {})", named.join(", "), if more > 0 { format!(" and {more} more") } else { String::new() },
                if self.files == 1 { "1 file".into() } else { format!("{} files", self.files) }, room(self.bytes))
    }

    /// Where the copy of one thing is.
    pub fn copy_of(&self, was: &Path) -> Option<PathBuf> {
        slots(&base().join(&self.id)).into_iter().find(|(_, w, _)| w == was || Some(w) == was.canonicalize().ok().as_ref()).map(|(.., is)| is)
    }

    pub fn until(&self) -> String {
        crate::ledger::stamp_at(self.at + DAYS as i64 * 86_400, "%-d %B")
    }
}

/// "~/Documents/a.txt"; a name with a line break in it stays in one line.
pub fn short(p: &Path) -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    match p.strip_prefix(&home) { Ok(r) if !home.is_empty() => if r.as_os_str().is_empty() { "~".into() } else { format!("~/{}", r.display()) }, _ => p.display().to_string() }.replace(|c: char| c.is_control(), " ")
}

/// "3.4 MB"
pub fn room(bytes: u64) -> String {
    let b = bytes as f64;
    match b {
        b if b < 1e3 => format!("{bytes} bytes"),
        b if b < 1e6 => format!("{:.0} kB", b / 1e3),
        b if b < 1e9 => format!("{:.1} MB", b / 1e6),
        b => format!("{:.1} GB", b / 1e9),
    }
}
