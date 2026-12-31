//! Snapshots of the whole working folder, so anything can be undone — the
//! window's shadow-git checkpoints, same store and same keys
//! (~/.local/share/chucknorris/checkpoints/<sha1(folder)[:16]>).
//!
//! Before a step that acts, the folder is committed into a private git
//! repository in Chuck's data folder, with the folder as its work tree. Your
//! own .git is never read or written; a folder that isn't a repo works the
//! same. `restore` puts everything back as it was (changed files restored,
//! new ones removed, deleted ones back) after first snapshotting the
//! present, so a rewind can itself be undone.
//!
//! Every byte: no line endings, filters or other rules of git are applied.
//! What git doesn't know of (rights, empty folders) is written down beside
//! the commit. A repository in the folder has a snapshot of its own, which
//! the folder's points at. Small ignored files (a .env, a test database) are
//! kept like any other; dependency and build folders, logs, big ignored
//! folders and very big files are left out, and never touched.
//!
//! What is put back is written out in full next to the snapshots first and
//! moved into place then: a full disk or a damaged copy leaves the folder as
//! it is. What has to make way and isn't in a snapshot is moved aside, and
//! comes back when that is undone.

use chuck_win::names::Real;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::io::Write;
#[cfg(windows)]
use chuck_win::ffi::{OsStrExt, OsStringExt};
#[cfg(unix)]
use std::os::unix::ffi::{OsStrExt, OsStringExt};
#[cfg(windows)]
use chuck_win::fs::{DirBuilderExt, PermissionsExt};
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Made again by any install or build, or by any program that runs.
const EXCLUDE: &str = "node_modules/\n.venv/\nvenv/\n__pycache__/\n*.pyc\n.mypy_cache/\n.pytest_cache/\n.ruff_cache/\n\
.cache/\ntarget/\n.next/\n.nuxt/\n.gradle/\n*.iso\n*.img\n*.qcow2\n";
/// Ignored, and of no worth by itself.
const PASSING: &[&str] = &["log", "pid", "pyc", "pyo", "o", "swp", "swo", "tmp", "lock", "sock", "class", "obj"];
/// As it is, byte for byte: whatever the project's own rules say.
const ATTRIBUTES: &str = "* -text -eol -ident -filter -working-tree-encoding\n";
/// An ignored file, and an ignored folder, up to this much are kept.
const SMALL_FILE: u64 = 10 << 20;
const SMALL_FOLDER: (usize, u64) = (300, 20 << 20);
/// The biggest file that is kept: this, or less where there is very much of it.
const BIGGEST: [u64; 4] = [100 << 20, 20 << 20, 5 << 20, 1 << 20];
const VERY_MUCH: u64 = 2 << 30;
/// Snapshots of one folder that take more of the disk than this lose their oldest points.
const MOST: u64 = 1 << 30;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("{0}")]
pub struct CheckpointError(pub String);

fn no(e: impl std::fmt::Display) -> CheckpointError {
    CheckpointError(e.to_string())
}

/// SHA-1, for the store's folder keys (the window's: sha1 of the path).
pub fn sha1_hex(data: &[u8]) -> String {
    let mut h: [u32; 5] = [0x67452301, 0xEFCDAB89, 0x98BADCFE, 0x10325476, 0xC3D2E1F0];
    let mut msg = data.to_vec();
    let bits = (data.len() as u64).wrapping_mul(8);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bits.to_be_bytes());
    for chunk in msg.chunks(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([chunk[4 * i], chunk[4 * i + 1], chunk[4 * i + 2], chunk[4 * i + 3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for (i, wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5A827999),
                20..=39 => (b ^ c ^ d, 0x6ED9EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1BBCDC),
                _ => (b ^ c ^ d, 0xCA62C1D6),
            };
            let t = a.rotate_left(5).wrapping_add(f).wrapping_add(e).wrapping_add(k).wrapping_add(*wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = t;
        }
        for (x, y) in h.iter_mut().zip([a, b, c, d, e]) {
            *x = x.wrapping_add(y);
        }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

pub fn default_store() -> PathBuf {
    crate::ledger::data_dir().join("checkpoints")
}

/// One checkpoint: its commit, when, and what it was taken before.
#[derive(Clone, Debug, PartialEq)]
pub struct Point {
    pub sha: String,
    pub at: i64,
    pub label: String,
}

impl Point {
    /// What it is, for a person: "Before \"fix the parser\"".
    pub fn said(&self) -> String {
        match self.label.trim_start_matches("chuck: ") {
            "before rewind" => "Before files were put back".into(),
            l => match l.strip_prefix("before ") { Some(what) => format!("Before {what}"), None => l.into() },
        }
    }

    /// Taken before a job did anything.
    pub fn is_before_a_job(&self) -> bool {
        self.label.starts_with("chuck: before \"")
    }
}

/// A path in the folder, as the system has it: any bytes.
type Name = Vec<u8>;

fn path_of(n: &[u8]) -> &Path {
    Path::new(OsStr::from_bytes(n))
}

fn shown(n: &[u8]) -> String {
    String::from_utf8_lossy(n).into_owned()
}

/// The folder a path is in ("": the folder itself).
fn parent(n: &[u8]) -> &[u8] {
    n.iter().rposition(|b| *b == b'/').map_or(&[], |i| &n[..i])
}

/// Every folder above a path, the nearest first.
fn above(n: &[u8]) -> impl Iterator<Item = &[u8]> {
    std::iter::successors(Some(parent(n)), |p| Some(parent(p))).take_while(|p| !p.is_empty())
}

fn under(n: &[u8], dir: &[u8]) -> bool {
    n.len() > dir.len() && n.starts_with(dir) && n[dir.len()] == b'/'
}

/// Paths in JSON: as they are, or in hex where they are no text.
mod names {
    use super::Name;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    pub fn put(n: &[u8]) -> String {
        match std::str::from_utf8(n) {
            Ok(t) if !t.starts_with('\u{1}') => t.into(),
            _ => format!("\u{1}{}", hex::encode(n)),
        }
    }
    pub fn get(t: String) -> Name {
        t.strip_prefix('\u{1}').and_then(|h| hex::decode(h).ok()).unwrap_or_else(|| t.into_bytes())
    }
    pub fn serialize<S: Serializer>(l: &super::BTreeSet<Name>, s: S) -> Result<S::Ok, S::Error> {
        l.iter().map(|n| put(n)).collect::<Vec<_>>().serialize(s)
    }
    pub fn deserialize<'d, D: Deserializer<'d>>(d: D) -> Result<super::BTreeSet<Name>, D::Error> {
        Ok(Vec::<String>::deserialize(d)?.into_iter().map(get).collect())
    }
}

mod by_name {
    use super::{names, Name};
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::collections::BTreeMap;
    pub fn serialize<T: Serialize, S: Serializer>(l: &BTreeMap<Name, T>, s: S) -> Result<S::Ok, S::Error> {
        l.iter().map(|(n, m)| (names::put(n), m)).collect::<Vec<_>>().serialize(s)
    }
    pub fn deserialize<'d, T: Deserialize<'d>, D: Deserializer<'d>>(d: D) -> Result<BTreeMap<Name, T>, D::Error> {
        Ok(Vec::<(String, T)>::deserialize(d)?.into_iter().map(|(n, m)| (names::get(n), m)).collect())
    }
}

/// Which repository this `.git` is, wherever on its disk it is put (on another disk it is a new one: see [`Shadow::which`]).
fn repo_id(git: &Path) -> Option<String> {
    let m = git.symlink_metadata().ok()?;
    let born = m.created().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |t| t.as_nanos());
    Some(format!("{}.{born}", chuck_win::names::id_of(git)?.1))
}

/// What a commit can't hold.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Rest {
    /// There, and not in the snapshot (a folder ends in "/"): never touched.
    #[serde(default, with = "names")]
    ignored: BTreeSet<Name>,
    /// Folders with nothing in them that is in the snapshot.
    #[serde(default, with = "names")]
    empty: BTreeSet<Name>,
    /// The rights most files, programs and folders have, and what has others.
    /// None: written by an older Chuck, which didn't look.
    #[serde(default)]
    usual: Option<[u32; 3]>,
    #[serde(default, with = "by_name")]
    modes: BTreeMap<Name, u32>,
    /// The repositories in it, and which ones they were (see [`repo_id`]).
    #[serde(default, with = "by_name")]
    repos: BTreeMap<Name, String>,
}

impl Rest {
    /// It was there, and isn't in the snapshot.
    fn has(&self, n: &[u8]) -> bool {
        self.ignored.contains(n) || {
            let mut dir = n.to_vec();
            dir.push(b'/');
            self.ignored.contains(&dir) || above(&dir[..n.len()]).any(|a| self.ignored.contains(&[a, b"/"].concat()))
        }
    }

    /// The same but for what is left out.
    fn like(&self, o: &Rest) -> bool {
        (&self.empty, &self.modes) == (&o.empty, &o.modes) && (self.usual == o.usual || self.usual.is_none())
            && self.repos.iter().all(|(n, id)| o.repos.get(n).is_none_or(|i| i == id))
    }
}

/// The folder, looked through.
#[derive(Default)]
struct Walk {
    rest: Rest,
    /// Repositories in it.
    nested: BTreeSet<Name>,
    /// Left out though git would take it: too big, or somebody else's.
    left: BTreeSet<Name>,
    /// Ignored and kept all the same.
    dear: Vec<Name>,
    all: Vec<(Name, u32, Kind)>,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    File,
    Program,
    Folder,
}

/// One path that is different between two snapshots.
struct Change {
    path: Name,
    was: Option<Entry>,
    is: Option<Entry>,
}

#[derive(Clone, PartialEq)]
struct Entry {
    mode: String,
    sha: String,
}

impl Entry {
    /// A repository of its own (the commit is one of its snapshots).
    fn nested(&self) -> bool {
        self.mode == "160000"
    }
}

#[derive(Clone, Debug)]
pub struct Shadow {
    pub work: PathBuf,
    pub git_dir: PathBuf,
    timeout: Duration,
    /// Everything in the last snapshot can be read (looked at once per job).
    checked: Arc<AtomicBool>,
    /// The snapshots of a repository in the folder of another.
    inner: bool,
}

/// What is written out before it is put in place, where the store is on another disk.
const OUT: &str = ".chuck-putting-back";

/// A snapshot may take so long, and putting one back (never cut short: that
/// would be half a folder) this long.
const SNAPSHOT: Duration = Duration::from_secs(40);
const PUT_BACK: Duration = Duration::from_secs(30 * 60);

thread_local!(static HELD: std::cell::RefCell<HashSet<PathBuf>> = std::cell::RefCell::default());

/// `Shadow::hold`'s guard.
struct Hold {
    dir: Option<PathBuf>,
    _file: Option<std::fs::File>,
}

impl Drop for Hold {
    fn drop(&mut self) {
        if let Some(d) = &self.dir {
            HELD.with(|h| h.borrow_mut().remove(d));
        }
    }
}

fn private_dir(d: &Path) -> std::io::Result<()> {
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(d)
}

/// The same place, whether or not the last part of it is there.
fn real(p: &Path) -> std::io::Result<PathBuf> {
    p.real().or_else(|e| match (p.parent(), p.file_name()) {
        (Some(d), Some(n)) if !d.as_os_str().is_empty() => Ok(real(d)?.join(n)),
        (Some(_), Some(n)) => Ok(std::env::current_dir()?.join(n)),
        _ => Err(e),
    })
}

/// Which start of the computer this is.
fn boot() -> String {
    #[cfg(windows)]
    return chuck_win::boot();
    #[cfg(unix)]
    std::fs::read_to_string("/proc/sys/kernel/random/boot_id").unwrap_or_default()
}

impl Shadow {
    pub fn new(work: &Path, store: &Path) -> Result<Shadow, CheckpointError> {
        let there = real(work).map_err(|e| CheckpointError(format!("{}: {e}", work.display())))?;
        let home = std::env::var_os("HOME").map(PathBuf::from).and_then(|h| h.real().ok());
        if there == Path::new("/") || Some(&there) == home.as_ref() {
            return Err(CheckpointError("checkpoints need a project folder, not / or your home".into()));
        }
        let key = sha1_hex(there.to_string_lossy().as_bytes())[..16].to_string();
        let sh = Shadow { git_dir: real(store).unwrap_or_else(|_| store.to_path_buf()).join(key), work: there, timeout: SNAPSHOT, checked: Arc::default(), inner: false };
        // (one that was deleted can be put back)
        if !sh.work.is_dir() && !sh.git_dir.join("HEAD").exists() {
            return Err(CheckpointError(format!("{}: there is no such folder", work.display())));
        }
        Ok(sh)
    }

    // ── git ────────────────────────────────────────────────────────────

    /// git, with none of anybody's settings. `input` is what it reads.
    fn run<S: AsRef<OsStr>>(&self, args: &[S], input: Option<Vec<u8>>, env: &[(&str, &Path)]) -> Result<std::process::Output, CheckpointError> {
        let input = input.map(Arc::new);
        for t in 0.. {
            let o = self.run_once(args, input.clone(), env)?;
            if t > 8 || o.status.success() || !String::from_utf8_lossy(&o.stderr).contains(".lock': File exists") {
                return Ok(o);
            }
            // (the git of a Chuck that was killed a moment ago)
            self.stop_git();
            self.unlock();
            std::thread::sleep(Duration::from_millis(10 << t));
        }
        unreachable!()
    }

    /// Locks a git that was killed left behind: only Chuck uses this repository, one at a time, so they are stale.
    fn unlock(&self) {
        let here = ["", "refs/heads"].into_iter().flat_map(|d| std::fs::read_dir(self.git_dir.join(d)).into_iter().flatten().flatten());
        for e in here.filter(|e| e.path().extension().is_some_and(|x| x == "lock") && e.file_name() != "chuck.lock") {
            let _ = std::fs::remove_file(e.path());
        }
    }

    fn run_once<S: AsRef<OsStr>>(&self, args: &[S], input: Option<Arc<Vec<u8>>>, env: &[(&str, &Path)]) -> Result<std::process::Output, CheckpointError> {
        let mut c = Command::new("git");
        for (k, _) in std::env::vars_os() {
            if k.to_string_lossy().starts_with("GIT_") {
                c.env_remove(k);
            }
        }
        // (what is asked of the store when the folder is gone needs some folder)
        let at = if self.work.is_dir() { &self.work } else { &self.git_dir };
        c.env("GIT_DIR", &self.git_dir).env("GIT_WORK_TREE", at)
            .env("GIT_AUTHOR_NAME", "Chuck").env("GIT_AUTHOR_EMAIL", "chuck@localhost")
            .env("GIT_COMMITTER_NAME", "Chuck").env("GIT_COMMITTER_EMAIL", "chuck@localhost")
            .env("GIT_CONFIG_NOSYSTEM", "1").env("GIT_CONFIG_GLOBAL", "/dev/null").env("GIT_ATTR_NOSYSTEM", "1").env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_NO_REPLACE_OBJECTS", "1").env("LC_ALL", "C").envs(env.iter().map(|(k, v)| (k, v)));
        for o in ["core.autocrlf=false", "core.quotepath=off", "core.attributesFile=/dev/null", "core.hooksPath=/dev/null", "core.fsmonitor=false", "core.untrackedCache=false", "core.symlinks=true",
                  if cfg!(windows) { "core.fileMode=false" } else { "core.fileMode=true" }, "core.protectNTFS=false", "core.protectHFS=false", "core.ignoreCase=false", "core.longPaths=true", "core.looseCompression=1", "advice.addEmbeddedRepo=false", "commit.gpgsign=false",
                  "gc.auto=0", "submodule.recurse=false", "diff.noprefix=false", "diff.mnemonicPrefix=false", "color.ui=false"] {
            c.args(["-c", o]);
        }
        // (a power cut takes no point away. The very first, of thousands of files, is made sure of afterwards)
        if self.git_dir.join("chuck-folder").exists() {
            c.args(["-c", "core.fsync=committed,loose-object", "-c", "core.fsyncMethod=batch"]);
        }
        c.args(args).current_dir(at).stdin(if input.is_some() { Stdio::piped() } else { Stdio::null() }).stdout(Stdio::piped()).stderr(Stdio::piped());
        // (a git that goes on after Chuck was closed would be in the way of the next one)
        #[cfg(windows)]
        {
            chuck_win::running::session();
            chuck_win::process::CommandExt::unseen(&mut c);
        }
        #[cfg(unix)]
        let me = std::process::id() as i32;
        // SAFETY: only calls that may be made between fork and exec
        #[cfg(unix)]
        unsafe {
            std::os::unix::process::CommandExt::pre_exec(&mut c, move || {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                if libc::getppid() != me {
                    libc::_exit(1);
                }
                Ok(())
            });
        }
        let mut child = c.spawn().map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { CheckpointError("git isn't installed".into()) } else { no(e) })?;
        let pid = child.id();
        if let (Some(t), Some(mut to)) = (input, child.stdin.take()) {
            std::thread::spawn(move || to.write_all(&t));
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || tx.send(child.wait_with_output()));
        match rx.recv_timeout(self.timeout) {
            Ok(o) => o.map_err(no),
            Err(_) => {
                stop(pid);
                let _ = rx.recv_timeout(Duration::from_secs(5));
                self.sweep(false);
                Err(CheckpointError(format!("the folder is too big to snapshot in {}s", self.timeout.as_secs())))
            }
        }
    }

    /// What went wrong, in git's words (or plainer ones).
    fn wrong(what: &OsStr, o: &std::process::Output) -> CheckpointError {
        let msg = String::from_utf8_lossy(if o.stderr.is_empty() { &o.stdout } else { &o.stderr });
        if msg.contains("No space left on device") || msg.contains("Disk quota exceeded") {
            return CheckpointError("the disk is full".into());
        }
        let msg = msg.trim();
        let tail: String = msg.chars().rev().take(300).collect::<Vec<_>>().into_iter().rev().collect();
        CheckpointError(if tail.is_empty() { format!("git {} failed", what.to_string_lossy()) } else { tail })
    }

    fn out<S: AsRef<OsStr>>(&self, args: &[S], input: Option<Vec<u8>>) -> Result<Vec<u8>, CheckpointError> {
        let o = self.run(args, input, &[])?;
        if o.status.success() { Ok(o.stdout) } else { Err(Self::wrong(args[0].as_ref(), &o)) }
    }

    fn git(&self, args: &[&str]) -> Result<String, CheckpointError> {
        self.out(args, None).map(|b| String::from_utf8_lossy(&b).trim().to_string())
    }

    fn names(&self, args: &[&str]) -> Vec<Name> {
        self.out(args, None).map(|o| o.split(|b| *b == 0).filter(|p| !p.is_empty()).map(<[u8]>::to_vec).collect()).unwrap_or_default()
    }

    fn list(names: impl IntoIterator<Item = Name>) -> Vec<u8> {
        names.into_iter().flat_map(|mut n| { n.push(0); n }).collect()
    }

    // ── the store ──────────────────────────────────────────────────────

    /// One at a time: another conversation, or Chuck in a terminal, may be
    /// at work in the same folder. Held until the guard goes; asked for
    /// again on the same thread (a rewind takes a snapshot first) it is
    /// already ours.
    fn hold(&self) -> Result<Hold, CheckpointError> {
        if HELD.with(|h| h.borrow().contains(&self.git_dir)) {
            return Ok(Hold { dir: None, _file: None });
        }
        private_dir(&self.git_dir).map_err(|e| no(crate::whole::plain(&e)))?;
        let file = std::fs::File::options().create(true).truncate(false).write(true).open(self.git_dir.join("chuck.lock")).ok();
        let got = file.as_ref().is_none_or(|f| crate::wait_lock(f, Duration::ZERO) || {
            // (whoever tidies up in there makes room)
            let _ = std::fs::write(self.git_dir.join("chuck-wanted"), "");
            crate::wait_lock(f, self.timeout + Duration::from_secs(5))
        });
        let _ = std::fs::remove_file(self.git_dir.join("chuck-wanted"));
        if !got {
            return Err(CheckpointError("another Chuck is at work on this folder's checkpoints: try again in a moment".into()));
        }
        HELD.with(|h| h.borrow_mut().insert(self.git_dir.clone()));
        self.unlock();
        let _ = std::fs::remove_dir_all(self.work.join(OUT));
        Ok(Hold { dir: Some(self.git_dir.clone()), _file: file })
    }

    fn ensure(&self) -> Result<(), CheckpointError> {
        private_dir(&self.git_dir).map_err(|e| no(crate::whole::plain(&e)))?;
        // (copies of what only you may read: nobody else looks in here)
        if let Some(store) = self.git_dir.parent() {
            let _ = std::fs::set_permissions(store, PermissionsExt::from_mode(0o700));
        }
        let at = |n: &str| self.git_dir.join(n);
        if !at("HEAD").exists() || !at("config").exists() {
            self.git(&["init", "--quiet"])?;
        }
        let _ = std::fs::create_dir_all(at("info"));
        let mut leave = EXCLUDE.to_string();
        if let Some(own) = self.git_dir.parent().and_then(|s| s.strip_prefix(&self.work).ok()) {
            leave.push_str(&format!("/{}/\n", own.to_string_lossy()));
        }
        if std::fs::read_to_string(at("info/exclude")).ok().as_deref() != Some(&leave) {
            std::fs::write(at("info/exclude"), leave).map_err(|e| no(crate::whole::plain(&e)))?;
        }
        if std::fs::read_to_string(at("info/attributes")).ok().as_deref() != Some(ATTRIBUTES) {
            std::fs::write(at("info/attributes"), ATTRIBUTES).map_err(|e| no(crate::whole::plain(&e)))?;
            // (what was put in under other rules is read again)
            let _ = std::fs::remove_file(at("index"));
        }
        // a power cut can leave empty files where git had written: they are made again
        let now = boot();
        if std::fs::read_to_string(at("chuck-boot")).ok().as_ref() != Some(&now) {
            self.sweep(true);
            let _ = std::fs::write(at("chuck-boot"), now);
        }
        Ok(())
    }

    /// What a git that was cut short left in the store goes, and with `empty` files that a power cut emptied.
    fn sweep(&self, empty: bool) {
        let mut hollow = false;
        for e in walkdir::WalkDir::new(self.git_dir.join("objects")).max_depth(2).into_iter().flatten().filter(|e| e.file_type().is_file()) {
            let half = [&b"tmp_"[..], b".tmp-"].iter().any(|t| e.file_name().as_bytes().starts_with(t));
            let none = empty && e.metadata().is_ok_and(|m| m.len() == 0);
            if half || none {
                hollow |= none;
                let _ = std::fs::remove_file(e.path());
            }
        }
        if empty {
            for e in walkdir::WalkDir::new(self.git_dir.join("refs")).into_iter().flatten().filter(|e| e.file_type().is_file() && e.metadata().is_ok_and(|m| m.len() == 0)) {
                hollow = true;
                let _ = std::fs::remove_file(e.path());
            }
        }
        if hollow {
            let _ = std::fs::remove_file(self.git_dir.join("index"));
        }
    }

    fn manifest_path(&self, sha: &str) -> PathBuf {
        self.git_dir.join("chuck-manifest").join(format!("{sha}.json"))
    }

    fn rest(&self, sha: &str) -> Rest {
        std::fs::read(self.manifest_path(sha)).ok().and_then(|t| serde_json::from_slice(&t).ok()).unwrap_or_default()
    }

    fn write_rest(&self, sha: &str, r: &Rest) -> Result<(), CheckpointError> {
        crate::write_whole(&self.manifest_path(sha), serde_json::to_string(r).map_err(no)?.as_bytes()).map_err(|e| no(crate::whole::plain(&e)))
    }

    /// The repositories in the folder that the index knows of.
    fn nested_known(&self) -> BTreeSet<Name> {
        std::fs::read(self.git_dir.join("chuck-nested")).unwrap_or_default().split(|b| *b == 0).filter(|n| !n.is_empty()).map(<[u8]>::to_vec).collect()
    }

    /// The snapshots of a repository in the folder.
    fn nested(&self, at: &[u8]) -> Shadow {
        Shadow { work: self.work.join(path_of(at)), git_dir: self.git_dir.join("nested").join(&sha1_hex(at)[..16]), timeout: self.timeout, checked: self.checked.clone(), inner: true }
    }

    // ── what is there ──────────────────────────────────────────────────

    /// Is an ignored folder small enough to be kept?
    fn small(dir: &Path) -> bool {
        let (mut files, mut size) = (0, 0);
        for e in walkdir::WalkDir::new(dir).follow_links(false).into_iter().filter_entry(|e| e.file_name() != ".git") {
            let Ok(e) = e else { return false };
            files += 1;
            size += if e.file_type().is_file() { e.metadata().map_or(0, |m| m.len()) } else { 0 };
            if files > SMALL_FOLDER.0 || size > SMALL_FOLDER.1 {
                return false;
            }
        }
        true
    }

    /// The folder looked through: what is in it that git doesn't see, or shouldn't.
    fn walk(&self) -> Result<Walk, CheckpointError> {
        // (as if none of it was in a snapshot yet: what is, git doesn't call ignored)
        let ignored: HashSet<Name> = self.run(&["ls-files", "-o", "-i", "--exclude-standard", "--directory", "-z"], None, &[("GIT_INDEX_FILE", &self.git_dir.join("chuck-none"))])
            .map(|o| o.stdout.split(|b| *b == 0).filter(|p| !p.is_empty()).map(<[u8]>::to_vec).collect()).unwrap_or_default();
        let passing = |n: &[u8]| path_of(n).extension().is_some_and(|x| PASSING.iter().any(|p| *p == x));
        let again: HashSet<&str> = EXCLUDE.lines().filter_map(|l| l.strip_suffix('/')).collect();
        let (mut w, mut sizes) = (Walk::default(), Vec::new());
        let until = Instant::now() + self.timeout;
        // (a folder still to look in, and whether it is an ignored one that is kept)
        let mut todo: Vec<(Name, bool)> = vec![(Name::new(), false)];
        while let Some((dir, dear)) = todo.pop() {
            if Instant::now() > until {
                return Err(CheckpointError(format!("the folder is too big to look through in {}s", self.timeout.as_secs())));
            }
            let at = self.work.join(path_of(&dir));
            let rd = match std::fs::read_dir(&at) {
                Ok(r) => r,
                Err(e) if dir.is_empty() => return Err(CheckpointError(format!("{}: {}", at.display(), crate::whole::plain(&e)))),
                Err(e) => {
                    if e.kind() != std::io::ErrorKind::NotFound {
                        w.left.insert([&dir[..], b"/"].concat());
                    }
                    continue;
                }
            };
            let mut nothing = true;
            for e in rd.flatten() {
                let name = e.file_name();
                if name == ".git" && dir.is_empty() {
                    continue;
                }
                let Ok(m) = e.path().symlink_metadata() else { continue };
                let mut n = dir.clone();
                if !n.is_empty() {
                    n.push(b'/');
                }
                n.extend_from_slice(name.as_bytes());
                if m.is_dir() {
                    let slash = [&n[..], b"/"].concat();
                    let left = ignored.contains(&slash);
                    let repo = self.which(&e.path().join(".git"));
                    if self.git_dir.parent() == Some(&e.path()) || name.as_bytes().eq_ignore_ascii_case(b".git") {
                        w.left.insert(slash);
                        continue;
                    }
                    if name.to_str().is_some_and(|x| again.contains(x)) || (left && !Self::small(&e.path())) {
                        w.rest.ignored.insert(slash);
                        continue;
                    }
                    nothing = false;
                    if let Some(id) = repo {
                        w.nested.insert(n.clone());
                        w.rest.repos.insert(n.clone(), id);
                    } else {
                        todo.push((n.clone(), dear || left));
                    }
                    w.all.push((n, if cfg!(windows) { 0o755 } else { m.permissions().mode() & 0o7777 }, Kind::Folder));
                } else if m.is_file() || m.is_symlink() {
                    let left = ignored.contains(&n) || dear;
                    if left && (m.len() > SMALL_FILE || passing(&n)) {
                        w.rest.ignored.insert(n);
                        continue;
                    }
                    nothing = false;
                    if left {
                        w.dear.push(n.clone());
                    }
                    if m.is_file() {
                        sizes.push((m.len(), n.clone()));
                        let mode = m.permissions().mode() & 0o7777;
                        w.all.push((n, mode, if mode & 0o100 != 0 { Kind::Program } else { Kind::File }));
                    }
                }
            }
            if nothing && !dir.is_empty() {
                w.rest.empty.insert(dir);
            }
        }
        // files that are too big to keep a copy of
        let kept = self.git_dir.join("chuck-biggest");
        let sum = |most: u64| sizes.iter().filter(|s| s.0 <= most).map(|s| s.0).sum::<u64>();
        let biggest = std::fs::read_to_string(&kept).ok().and_then(|t| t.trim().parse().ok()).filter(|b| sum(*b) <= VERY_MUCH + VERY_MUCH / 2)
            .or_else(|| BIGGEST.into_iter().find(|b| sum(*b) <= VERY_MUCH));
        let Some(biggest) = biggest else {
            return Err(CheckpointError(format!("the folder is too big to keep copies of ({} files, {} GB)", sizes.len(), sum(u64::MAX) >> 30)));
        };
        let _ = std::fs::write(kept, biggest.to_string());
        w.left.extend(sizes.into_iter().filter(|s| s.0 > biggest).map(|s| s.1));
        w.rest.ignored.extend(w.left.iter().cloned());
        w.dear.retain(|n| !w.rest.ignored.contains(n));
        // rights: what most have, and the others by name
        let mut usual = [0o644, 0o755, 0o755];
        for (i, k) in [Kind::File, Kind::Program, Kind::Folder].into_iter().enumerate() {
            let mut many: HashMap<u32, usize> = HashMap::new();
            w.all.iter().filter(|a| a.2 == k).for_each(|a| *many.entry(a.1).or_default() += 1);
            if let Some((m, _)) = many.into_iter().max_by_key(|(m, n)| (*n, *m)) {
                usual[i] = m;
            }
        }
        w.rest.modes = w.all.iter().filter(|a| a.1 != usual[a.2 as usize] && !w.rest.ignored.contains(&a.0)).map(|a| (a.0.clone(), a.1)).collect();
        w.rest.usual = Some(usual);
        Ok(w)
    }

    /// These, and everything in them, are no longer in the index.
    fn forget(&self, these: &HashSet<Name>) -> Result<(), CheckpointError> {
        if these.is_empty() || !self.git_dir.join("index").exists() {
            return Ok(());
        }
        let old: Vec<Name> = self.out(&["ls-files", "-z"], None)?.split(|b| *b == 0)
            .filter(|n| !n.is_empty() && (these.contains(*n) || above(n).any(|a| these.contains(a)))).map(<[u8]>::to_vec).collect();
        if old.is_empty() { Ok(()) } else { self.out(&["update-index", "-z", "--force-remove", "--stdin"], Some(Self::list(old))).map(|_| ()) }
    }

    /// A disk that takes `readme.md` and `README.md` for the same file (a USB stick, a Windows drive, a Mac's) says of a file
    /// that got capitals that the old name is still there, too. A snapshot with both would take the file away when it goes back
    /// to one of them: only the name it really has stays.
    fn one_name_each(&self, w: &Walk) -> Result<(), CheckpointError> {
        let really = |n: &[u8]| std::iter::once(n).chain(above(n)).all(|n| {
            let name = n.rsplit(|b| *b == b'/').next().unwrap_or(n);
            std::fs::read_dir(self.work.join(path_of(parent(n)))).is_ok_and(|d| d.flatten().any(|e| e.file_name().as_bytes() == name))
        });
        // (one file, by a name in other letters, says what kind of disk it is)
        let ignores_case = w.all.iter().find(|(n, ..)| n.iter().any(u8::is_ascii_alphabetic)).is_some_and(|(n, ..)| {
            let other: Name = n.iter().map(|b| if b.is_ascii_lowercase() { b.to_ascii_uppercase() } else { b.to_ascii_lowercase() }).collect();
            self.work.join(path_of(&other)).symlink_metadata().is_ok() && !really(&other)
        });
        if !ignores_case {
            return Ok(());
        }
        let mut same: HashMap<String, Vec<Name>> = HashMap::new();
        for n in self.names(&["ls-files", "-z"]) {
            same.entry(String::from_utf8_lossy(&n).to_lowercase()).or_default().push(n);
        }
        let gone: HashSet<Name> = same.into_values().filter(|l| l.len() > 1).flatten().filter(|n| !really(n)).collect();
        self.forget(&gone)
    }

    /// The folder as it is now, in the index. `label`: and the repositories
    /// in it in snapshots of their own.
    fn stage(&self, label: &str) -> Result<Rest, CheckpointError> {
        if !self.work.is_dir() {
            return Err(CheckpointError(format!("{} isn't there any more", self.work.display())));
        }
        let mut w = self.walk()?;
        let known = self.nested_known();
        // what is none of the index's business goes from it: what is left out, and repositories (which come in below)
        let bare = |n: &Name| n.strip_suffix(b"/").unwrap_or(n).to_vec();
        let mut gone: HashSet<Name> = w.rest.ignored.iter().map(bare).chain(w.nested.symmetric_difference(&known).cloned()).collect();
        self.forget(&gone)?;
        let mut left: BTreeSet<Name> = w.left.iter().map(bare).chain(w.nested.iter().cloned()).collect();
        let mut again = 0;
        let o = loop {
            let mut spec = vec![b":/".to_vec()];
            spec.extend(left.iter().map(|n| [b":(exclude,literal)", &n[..]].concat()));
            let o = self.run(&["add", "-A", "--ignore-errors", "--pathspec-from-file=-", "--pathspec-file-nul"], Some(Self::list(spec)), &[])?;
            if o.status.success() {
                break o;
            }
            let said = String::from_utf8_lossy(&o.stderr).into_owned();
            // something is written in here at this moment, and a file was gone before git had read it
            if again < 60 && (said.contains("No such file or directory") || cfg!(windows) && said.contains("Permission denied")) && said.contains("fatal: ") {
                again += 1;
                if again > 3 {
                    // (a folder where that goes on and on is left out)
                    if let Some(n) = said.split("unable to stat '").nth(1).and_then(|t| t.split('\'').next()).map(|t| t.as_bytes().to_vec()) {
                        let n = if parent(&n).is_empty() { n } else { parent(&n).to_vec() };
                        gone = HashSet::from([n.clone()]);
                        self.forget(&gone)?;
                        w.rest.ignored.insert([&n[..], b"/"].concat());
                        w.rest.ignored.insert(n.clone());
                        left.insert(n);
                    }
                }
                continue;
            }
            break o;
        };
        let mut odd = false;
        if !o.status.success() {
            let e = Self::wrong(OsStr::new("add"), &o);
            let said = String::from_utf8_lossy(&o.stderr);
            if e.0 == "the disk is full" || Self::damaged(&e) || ["fatal: ", "insufficient permission", "unable to create temporary file", "unable to write"].iter().any(|w| said.contains(w)) {
                return Err(e);
            }
            odd = true;
        }
        let dear: Vec<Name> = w.dear.iter().filter(|n| !left.contains(*n) && !above(n).any(|a| left.contains(a))).cloned().collect();
        let put = |l: Vec<Name>| self.run(&["update-index", "--add", "--remove", "-z", "--stdin"], Some(Self::list(l)), &[]);
        if !dear.is_empty() && !put(dear.clone())?.status.success() {
            for n in dear {
                let o = put(vec![n.clone()])?;
                if !o.status.success() {
                    let e = Self::wrong(OsStr::new("add"), &o);
                    if e.0 == "the disk is full" || Self::damaged(&e) {
                        return Err(e);
                    }
                    w.rest.ignored.insert(n);
                }
            }
        }
        if odd {
            // what couldn't be read: not in the snapshot, neither as it is nor as it was before
            let unread: HashSet<Name> = self.names(&["ls-files", "-o", "-m", "--exclude-standard", "-z"]).into_iter()
                .filter(|n| !left.contains(&bare(n)) && !above(&bare(n)).any(|a| left.contains(a)) && self.work.join(path_of(n)).symlink_metadata().is_ok()).collect();
            self.forget(&unread)?;
            w.rest.ignored.extend(unread);
        }
        self.one_name_each(&w)?;
        // repositories: each a snapshot of its own
        let mut lines = Vec::new();
        for n in w.nested.clone() {
            match self.nested(&n).snapshot(label) {
                Ok(sha) => lines.push([format!("160000 {sha}\t").as_bytes(), &n[..]].concat()),
                Err(e) if e.0 == "the disk is full" => return Err(e),
                Err(_) => {
                    self.forget(&HashSet::from([n.clone()]))?;
                    w.nested.remove(&n);
                    w.rest.ignored.insert([&n[..], b"/"].concat());
                }
            }
        }
        if !lines.is_empty() {
            self.out(&["update-index", "-z", "--index-info"], Some(Self::list(lines)))?;
        }
        if w.nested != known {
            std::fs::write(self.git_dir.join("chuck-nested"), Self::list(w.nested.iter().cloned())).map_err(|e| no(crate::whole::plain(&e)))?;
        }
        Ok(w.rest)
    }

    /// Commit the folder as it is now → the commit id. Nothing changed since
    /// the last one: that one (no new point to scroll past). Committed with
    /// git's plumbing (`write-tree`, `commit-tree`, `update-ref`): `commit`
    /// does the same at five times the cost on every step that acts.
    pub fn snapshot(&self, label: &str) -> Result<String, CheckpointError> {
        let _mine = self.hold()?;
        for t in 0.. {
            let r = self.take(label).and_then(|sha| if self.checked.load(SeqCst) || self.readable(&sha) { Ok(sha) } else { Err(CheckpointError("missing".into())) });
            match r {
                // (Chuck's own copy is damaged, by a power cut or a disk that was full: without what is broken, and if that doesn't help, anew)
                Err(e) if t < 2 && Self::damaged(&e) => if t == 0 { self.mend() } else { self.start_anew().map_err(|_| e)? },
                r => {
                    if r.is_ok() && !self.inner {
                        self.checked.store(true, SeqCst);
                    }
                    return r;
                }
            }
        }
        unreachable!()
    }

    /// Can everything in a snapshot be read?
    fn readable(&self, sha: &str) -> bool {
        let Ok(o) = self.out(&["rev-list", "--objects", "--no-walk", sha], None) else { return false };
        let ids: Vec<u8> = o.split(|b| *b == b'\n').filter(|l| !l.is_empty()).flat_map(|l| [&l[..l.len().min(40)], b"\n"].concat()).collect();
        self.unreadable(ids).is_some_and(|l| l.is_empty())
    }

    /// Those of these objects that git has no use for.
    fn unreadable(&self, ids: Vec<u8>) -> Option<Vec<String>> {
        let o = self.run(&["cat-file", "--batch-check"], Some(ids), &[]).ok()?;
        o.status.success().then(|| String::from_utf8_lossy(&o.stdout).lines().filter_map(|l| l.strip_suffix(" missing")).map(String::from).collect())
    }

    /// What is broken in the store goes, so that it is written again.
    fn mend(&self) {
        self.sweep(true);
        let at = |n: &str| self.git_dir.join(n);
        let _ = std::fs::remove_file(at("index"));
        let _ = std::fs::remove_file(at("chuck-nested"));
        let ids = walkdir::WalkDir::new(at("objects")).min_depth(2).max_depth(2).into_iter().flatten()
            .filter_map(|e| Some(format!("{}{}\n", e.path().parent()?.file_name()?.to_str()?, e.file_name().to_str()?))).filter(|i| i.len() == 41).collect::<String>();
        for b in self.unreadable(ids.into_bytes()).unwrap_or_default().iter().filter(|b| b.len() == 40) {
            let _ = std::fs::remove_file(at("objects").join(&b[..2]).join(&b[2..]));
        }
        // (a history whose newest point is broken begins anew; those before it can still be had by name)
        if self.git(&["rev-parse", "-q", "--verify", "HEAD^{tree}"]).is_err() {
            for e in walkdir::WalkDir::new(at("refs")).into_iter().flatten().filter(|e| e.file_type().is_file()) {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }

    fn damaged(e: &CheckpointError) -> bool {
        ["corrupt", "object file", "not a git repository", "bad object", "bad signature", "unable to read", "index file corrupt", "index file smaller", "index uses", "invalid object", "bad tree", "bad index", "unknown index", "is empty", "not a valid object",
         "sha1 information", "sha1 file", "inflate", "loose object", "bad config", "missing", "unable to resolve", "malformed"].iter().any(|w| e.0.contains(w))
    }

    /// The damaged store is put next to itself (only the last such one is kept), and a new one begun.
    fn start_anew(&self) -> std::io::Result<()> {
        let old = self.git_dir.with_extension("damaged");
        let _ = std::fs::remove_dir_all(&old);
        private_dir(&old)?;
        for e in std::fs::read_dir(&self.git_dir)?.flatten().filter(|e| e.file_name() != "chuck.lock") {
            std::fs::rename(e.path(), old.join(e.file_name()))?;
        }
        Ok(())
    }

    fn take(&self, label: &str) -> Result<String, CheckpointError> {
        self.ensure()?;
        let rest = self.stage(label)?;
        let tree = self.git(&["write-tree"])?;
        // the last point and its tree, when there is one
        let head: Vec<String> = self.git(&["rev-parse", "-q", "--verify", "HEAD^{tree}"]).and_then(|t| Ok(vec![self.git(&["rev-parse", "-q", "--verify", "HEAD"])?, t])).unwrap_or_default();
        if let [sha, last_tree] = head.as_slice() {
            let last = self.rest(sha);
            if *last_tree == tree && rest.like(&last) {
                // (what is left out now and wasn't there then isn't new later either)
                if !rest.ignored.is_subset(&last.ignored) || last.usual.is_none() || rest.repos != last.repos {
                    self.write_rest(sha, &Rest { ignored: rest.ignored.union(&last.ignored).cloned().collect(), ..rest })?;
                }
                return Ok(sha.clone());
            }
        }
        let label: String = label.chars().take(200).collect();
        let label = if label.trim().is_empty() { "step".to_string() } else { label };
        let mut args = vec!["commit-tree", tree.as_str(), "-m", label.as_str()];
        if let Some(parent) = head.first() {
            args.extend(["-p", parent.as_str()]);
        }
        let sha = self.git(&args)?;
        self.write_rest(&sha, &rest)?;
        self.git(&["update-ref", "-m", &format!("commit: {label}"), "HEAD", &sha])?;
        if !self.git_dir.join("chuck-folder").exists() {
            if let Ok(d) = std::fs::File::open(&self.git_dir) {
                // (Windows lets only an administrator do that)
                #[cfg(windows)]
                drop(d);
                #[cfg(unix)]
                std::thread::spawn(move || unsafe { libc::syncfs(std::os::fd::AsRawFd::as_raw_fd(&d)) });
            }
        }
        let _ = std::fs::write(self.git_dir.join("chuck-folder"), format!("{}\n", self.work.display())); // last used
        Ok(sha)
    }

    // ── what is different ──────────────────────────────────────────────

    /// What is different between two snapshots (or a snapshot and the index).
    fn changes(&self, from: &str, to: Option<&str>) -> Result<Vec<Change>, CheckpointError> {
        let mut args = match to { Some(_) => vec!["diff-tree", "-r"], None => vec!["diff-index", "--cached"] };
        args.extend(["--raw", "-z", "--no-renames", "--no-abbrev", from]);
        args.extend(to);
        let o = self.out(&args, None)?;
        let mut parts = o.split(|b| *b == 0);
        let mut all = Vec::new();
        while let (Some(head), Some(path)) = (parts.next(), parts.next()) {
            let head = String::from_utf8_lossy(head);
            let f: Vec<&str> = head.trim_start_matches(':').split(' ').collect();
            let [m1, m2, s1, s2, _] = f[..] else { continue };
            let entry = |m: &str, s: &str| (m != "000000").then(|| Entry { mode: m.into(), sha: s.into() });
            all.push(Change { path: path.to_vec(), was: entry(m1, s1), is: entry(m2, s2) });
        }
        Ok(all)
    }

    fn check(&self, sha: &str) -> Result<(), CheckpointError> {
        self.git(&["cat-file", "-e", &format!("{sha}^{{commit}}")]).map(|_| ()).map_err(|_| CheckpointError(format!("no checkpoint {sha}")))
    }

    /// Is nothing in the folder different from a snapshot? (Not if that can't be told.)
    pub fn is_as_it_was(&self, sha: &str) -> bool {
        let Ok(_mine) = self.hold() else { return false };
        self.check(sha).is_ok() && self.stage("look").is_ok_and(|r| self.changes(sha, None).is_ok_and(|c| c.is_empty()) && r.like(&self.rest(sha)))
    }

    /// Paths that differ between a snapshot and the folder now, but for those git is told to ignore.
    pub fn changed_since(&self, sha: &str) -> Vec<String> {
        let Ok(_mine) = self.hold() else { return Vec::new() };
        if self.stage("look").is_err() {
            return Vec::new();
        }
        let mut all = Vec::new();
        let mine: Vec<Change> = self.changes(sha, None).unwrap_or_default();
        let quiet = self.ignored_now(mine.iter().map(|c| c.path.clone()).collect());
        for c in mine.into_iter().filter(|c| !quiet.contains(&c.path)) {
            match (&c.was, &c.is) {
                (was, Some(e)) if e.nested() => {
                    let before = was.as_ref().filter(|w| w.nested()).map(|w| w.sha.as_str());
                    all.extend(self.nested(&c.path).between(before, &e.sha).into_iter().map(|p| format!("{}/{p}", shown(&c.path))));
                }
                _ => all.push(shown(&c.path)),
            }
        }
        all
    }

    /// The paths that differ between two snapshots of a repository in the folder.
    fn between(&self, from: Option<&str>, to: &str) -> Vec<String> {
        let l = match from.filter(|f| self.check(f).is_ok()) {
            Some(f) => self.changes(f, Some(to)).unwrap_or_default().into_iter().map(|c| c.path).collect(),
            None => self.names(&["ls-tree", "-r", "-z", "--name-only", to]),
        };
        let quiet = self.ignored_now(l.clone());
        l.into_iter().filter(|p| !quiet.contains(p)).map(|p| shown(&p)).collect()
    }

    /// Which of these git is told to ignore: a password in a .env is in the snapshot, and nobody's business.
    fn ignored_now(&self, l: Vec<Name>) -> HashSet<Name> {
        if l.is_empty() {
            return HashSet::new();
        }
        self.run(&["check-ignore", "--no-index", "-z", "--stdin"], Some(Self::list(l)), &[])
            .map(|o| o.stdout.split(|b| *b == 0).filter(|p| !p.is_empty()).map(<[u8]>::to_vec).collect()).unwrap_or_default()
    }

    /// What changed since a snapshot, as a unified diff (at most `max`
    /// bytes; binary files are named, not shown).
    pub fn diff_since(&self, sha: &str, max: usize) -> Result<String, CheckpointError> {
        let _mine = self.hold()?;
        self.check(sha)?;
        self.stage("look")?;
        let text = self.diff(sha, None, "");
        if text.len() <= max {
            return Ok(text);
        }
        let mut cut = max;
        while !text.is_char_boundary(cut) {
            cut -= 1;
        }
        Ok(format!("{}\n… ({} more bytes of diff)", &text[..cut], text.len() - cut))
    }

    fn diff(&self, from: &str, to: Option<&str>, at: &str) -> String {
        let all = self.changes(from, to).unwrap_or_default();
        let quiet = self.ignored_now(all.iter().map(|c| c.path.clone()).collect());
        let (a, b) = (format!("--src-prefix=a/{at}"), format!("--dst-prefix=b/{at}"));
        let mut args: Vec<OsString> = ["diff", "--no-renames", "--no-color", "--no-ext-diff", "--ignore-submodules=all", &a, &b].map(OsString::from).to_vec();
        if to.is_none() {
            args.push("--cached".into());
        }
        args.push(from.into());
        args.extend(to.map(OsString::from));
        args.extend(["--".into(), ":/".into()]);
        args.extend(quiet.iter().map(|q| OsString::from_vec([b":(exclude,literal)", &q[..]].concat())));
        let mut text = String::from_utf8_lossy(&self.out(&args, None).unwrap_or_default()).into_owned();
        for c in &all {
            if let (Some(w), Some(i)) = (&c.was, &c.is) {
                if w.nested() && i.nested() {
                    text.push_str(&self.nested(&c.path).diff(&w.sha, Some(&i.sha), &format!("{at}{}/", shown(&c.path))));
                }
            }
        }
        text
    }

    /// The checkpoints, newest first.
    pub fn points(&self, n: usize) -> Vec<Point> {
        if !self.git_dir.join("HEAD").exists() {
            return Vec::new();
        }
        let n = n.to_string();
        self.git(&["log", "-n", &n, "--format=%H%x09%ct%x09%s"]).unwrap_or_default().lines()
            .filter_map(|l| {
                let mut p = l.splitn(3, '\t');
                Some(Point { sha: p.next()?.to_string(), at: p.next()?.parse().ok()?, label: p.next().unwrap_or("").into() })
            }).collect()
    }

    /// Room is made: snapshots of folders nobody worked in for three months go, and what `only` (this folder's; None:
    /// all but those in use) has is packed, its oldest points dropped when they take too much of the disk. To be called
    /// where nothing waits for it: it stops as soon as somebody wants to work there.
    pub fn tidy(store: &Path, only: Option<&Shadow>) {
        let days = |p: &Path| p.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map_or(0, |d| d.as_secs() / 86_400);
        let used = |d: &Path| ["index", "HEAD", "chuck-folder", "chuck.lock"].iter().map(|n| d.join(n)).filter(|p| p.exists()).map(|p| days(&p)).min().unwrap_or(u64::MAX);
        for d in std::fs::read_dir(store).into_iter().flatten().flatten().map(|e| e.path()) {
            let name = d.file_name().and_then(OsStr::to_str).unwrap_or("").to_string();
            let mine = name.len() >= 16 && name.as_bytes()[..16].iter().all(u8::is_ascii_hexdigit) && d.symlink_metadata().is_ok_and(|m| m.is_dir());
            if !mine || only.is_some_and(|o| o.git_dir != d) {
                continue;
            }
            if name.ends_with(".damaged") {
                if days(&d) > 14 {
                    let _ = std::fs::remove_dir_all(&d);
                }
                continue;
            }
            // (one that is in use is left alone)
            let Ok(lock) = std::fs::File::options().write(true).open(d.join("chuck.lock")) else { continue };
            if !crate::wait_lock(&lock, Duration::from_millis(300)) {
                continue;
            }
            if used(&d) > 90 {
                let _ = std::fs::remove_dir_all(&d);
                continue;
            }
            let sh = Shadow { work: d.clone(), git_dir: d.clone(), timeout: PUT_BACK, checked: Arc::default(), inner: false };
            sh.pack(MOST);
        }
    }

    fn pack(&self, most: u64) {
        for n in std::fs::read_dir(self.git_dir.join("nested")).into_iter().flatten().flatten().filter(|e| e.path().join("HEAD").exists()) {
            Shadow { work: n.path(), git_dir: n.path(), ..self.clone() }.pack(most);
        }
        // (loose ones, packs, bytes)
        let count = || {
            let (mut loose, mut packs, mut size) = (0, 0, 0);
            for e in walkdir::WalkDir::new(self.git_dir.join("objects")).min_depth(2).max_depth(2).into_iter().flatten() {
                let pack = e.path().extension().is_some();
                (loose, packs) = (loose + usize::from(!pack), packs + usize::from(e.path().extension().is_some_and(|x| x == "pack")));
                size += e.metadata().map_or(0, |m| m.len());
            }
            (loose, packs, size)
        };
        let (loose, packs, size) = count();
        if loose < 2000 && packs < 10 && size < most {
            return;
        }
        let tight = || self.yielding(&["repack", "-a", "-d", "-q"]) && self.yielding(&["prune", "--expire=now"]);
        if (loose >= 2000 || packs >= 10) && !tight() {
            return;
        }
        for keep in [14, 3, 1] {
            if count().2 < most {
                break;
            }
            let at = self.git(&["log", "--format=%H %ct"]).unwrap_or_default();
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
            let all: Vec<(&str, i64)> = at.lines().filter_map(|l| l.split_once(' ')).filter_map(|(s, t)| Some((s, t.parse().ok()?))).collect();
            // (the last one before that time stays: it is what the folder was then)
            let Some(i) = all.iter().position(|(_, t)| *t < now - keep * 86_400).filter(|i| i + 1 < all.len()) else { continue };
            if std::fs::write(self.git_dir.join("shallow"), format!("{}\n", all[i].0)).is_err() {
                break;
            }
            for (sha, _) in &all[i + 1..] {
                let _ = std::fs::remove_file(self.manifest_path(sha));
                let _ = std::fs::remove_dir_all(self.git_dir.join("chuck-aside").join(sha));
            }
            if !(self.yielding(&["reflog", "expire", "--expire=now", "--expire-unreachable=now", "--all"]) && tight()) {
                break;
            }
        }
    }

    /// A git that gives way as soon as somebody wants the store. -> it came to its end
    fn yielding(&self, args: &[&str]) -> bool {
        let (done, wanted) = (AtomicBool::new(false), self.git_dir.join("chuck-wanted"));
        let top = self.git_dir.ancestors().map(|a| a.join("chuck-wanted")).take(3).collect::<Vec<_>>();
        let is_wanted = || wanted.exists() || top.iter().any(|w| w.exists());
        if is_wanted() {
            return false;
        }
        std::thread::scope(|s| {
            let at_work = s.spawn(|| {
                let r = self.run(args, None, &[]).is_ok_and(|o| o.status.success());
                done.store(true, SeqCst);
                r
            });
            while !done.load(SeqCst) {
                if is_wanted() {
                    self.stop_git();
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            at_work.join().unwrap_or(false)
        })
    }

    /// Whatever git is at work in this store for this Chuck is stopped.
    fn stop_git(&self) {
        let here = format!("GIT_DIR={}", self.git_dir.display());
        #[cfg(windows)]
        for p in chuck_win::running::all().iter().filter(|p| p.name.starts_with("git")) {
            if chuck_win::running::environ(p.pid).is_some_and(|e| e.contains(&here)) {
                stop(p.pid);
            }
        }
        #[cfg(unix)]
        for p in std::fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|e| e.file_name().to_str()?.parse::<i32>().ok()) {
            let ours = std::fs::read(format!("/proc/{p}/environ")).is_ok_and(|e| e.split(|b| *b == 0).any(|v| v == here.as_bytes()));
            if ours && std::fs::read_to_string(format!("/proc/{p}/comm")).is_ok_and(|c| c.starts_with("git")) {
                stop(p as u32);
            }
        }
        self.sweep(false);
    }

    /// What was there at `sha`, was too big (or not readable) to keep a copy
    /// of, and is gone now: it can't be brought back.
    pub fn lost(&self, sha: &str) -> Vec<String> {
        let again: HashSet<&str> = EXCLUDE.lines().filter_map(|l| l.strip_suffix('/')).collect();
        self.rest(sha).ignored.iter().filter(|n| {
            let n = n.strip_suffix(b"/").unwrap_or(n);
            let p = path_of(n);
            !p.file_name().and_then(OsStr::to_str).is_some_and(|x| again.contains(x)) && !p.extension().is_some_and(|x| PASSING.iter().any(|p| *p == x))
                && self.work.join(p).symlink_metadata().is_err()
        }).map(|n| shown(n)).collect()
    }

    /// The same, said to the one whose files they were.
    pub fn lost_said(&self, sha: &str) -> Option<String> {
        let l = self.lost(sha);
        let more = l.len().saturating_sub(3);
        (!l.is_empty()).then(|| format!("{}{} {} there then and {} gone now. Chuck had no copy (too big, or it couldn't be read), so {} can't come back.",
            l.iter().take(3).map(|n| format!("`{n}`")).collect::<Vec<_>>().join(", "), if more > 0 { format!(" and {more} more") } else { String::new() },
            if l.len() == 1 { "was" } else { "were" }, if l.len() == 1 { "is" } else { "are" }, if l.len() == 1 { "it" } else { "they" }))
    }

    // ── putting back ───────────────────────────────────────────────────

    /// One file as it was at `sha`. -> was it there then?
    pub fn restore_file(&self, sha: &str, rel: &str) -> Result<bool, CheckpointError> {
        let _mine = self.hold()?;
        self.check(sha)?;
        let rel = rel.trim_end_matches('/').as_bytes();
        // (in a repository in the folder: it has the copy)
        for a in above(rel) {
            if let Some(e) = self.entry(sha, a).filter(Entry::nested) {
                return self.nested(a).restore_file(&e.sha, &shown(&rel[a.len() + 1..]));
            }
        }
        let before = self.snapshot("before rewind")?;
        let changes: Vec<Change> = self.changes(&before, Some(sha))?.into_iter().filter(|c| c.path == rel || under(&c.path, rel)).collect();
        let then = self.rest(sha);
        if changes.is_empty() {
            if self.entry(sha, rel).is_some() {
                return Ok(true);
            }
            return Err(CheckpointError(if then.has(rel) {
                format!("{} was there and not kept (too big, or ignored by the project and made again by any build), so no checkpoint has it", shown(rel))
            } else {
                format!("{} is in no checkpoint of this job", shown(rel))
            }));
        }
        if changes.iter().any(|c| c.was.is_some() && c.is.is_none() && then.has(&c.path)) {
            return Err(CheckpointError(format!("{} is ignored by the project (.gitignore) and wasn't kept, so no checkpoint has it", shown(rel))));
        }
        let there = changes.iter().any(|c| c.is.is_some());
        self.put(sha, &before, changes, Some(rel))?;
        Ok(there)
    }

    fn entry(&self, sha: &str, n: &[u8]) -> Option<Entry> {
        let o = self.out(&[OsStr::new("ls-tree"), OsStr::new("-z"), OsStr::new(sha), OsStr::new("--"), OsStr::from_bytes(n)], None).ok()?;
        let line = String::from_utf8_lossy(o.split(|b| *b == 0).next()?).into_owned();
        let mut f = line.split('\t').next()?.split(' ');
        Some(Entry { mode: f.next()?.into(), sha: f.nth(1)?.into() })
    }

    /// Make the folder what it was at `sha` → (the snapshot taken just
    /// before, so the rewind can be undone; the paths it changed). What was
    /// there then and is in no snapshot is never deleted.
    pub fn restore(&self, sha: &str) -> Result<(String, Vec<String>), CheckpointError> {
        let _mine = self.hold()?;
        self.check(sha)?;
        std::fs::create_dir_all(&self.work).map_err(|e| CheckpointError(format!("{}: {}", self.work.display(), crate::whole::plain(&e))))?;
        let before = self.snapshot("before rewind")?;
        self.check(sha)?;
        let changes = self.changes(&before, Some(sha))?;
        let changed = self.put(sha, &before, changes, None)?;
        Ok((before, changed))
    }

    /// The folder goes from what it is (`before`, just taken) to `sha`: these
    /// changes. `only`: nothing but this path is looked at.
    fn put(&self, sha: &str, before: &str, changes: Vec<Change>, only: Option<&[u8]>) -> Result<Vec<String>, CheckpointError> {
        let slow = Shadow { timeout: PUT_BACK, ..self.clone() };
        let (then, now) = (self.rest(sha), self.rest(before));
        // everything that was there then, and every folder
        let was: HashMap<Name, Kind> = self.names(&["ls-tree", "-r", "-z", sha]).into_iter().filter_map(|l| {
            let tab = l.iter().position(|b| *b == b'\t')?;
            Some((l[tab + 1..].to_vec(), match &l[..6] { b"100755" => Kind::Program, b"160000" => Kind::Folder, _ => Kind::File }))
        }).collect();
        let mut folders: HashSet<Name> = HashSet::new();
        for n in was.keys().chain(&then.empty).chain(&then.ignored) {
            for a in above(n.strip_suffix(b"/").unwrap_or(n)) {
                if !folders.insert(a.to_vec()) {
                    break;
                }
            }
        }
        folders.extend(then.empty.iter().cloned());
        let nested: BTreeMap<Name, String> = changes.iter().filter_map(|c| c.is.as_ref().filter(|e| e.nested()).map(|e| (c.path.clone(), e.sha.clone()))).collect();

        // 1. what comes back is written out next to the snapshots: if that fails, nothing here was touched
        let back: Vec<&Change> = changes.iter().filter(|c| c.is.as_ref().is_some_and(|e| !e.nested())).collect();
        let near = chuck_win::names::id_of(&self.work).map(|i| i.0) == chuck_win::names::id_of(&self.git_dir).map(|i| i.0);
        let out = if near { self.git_dir.join("chuck-out") } else { self.work.join(OUT) };
        let _ = std::fs::remove_dir_all(&out);
        let mut opened: BTreeMap<PathBuf, u32> = BTreeMap::new();
        if !back.is_empty() {
            if !near {
                self.open(&[], &mut opened);
            }
            private_dir(&out).map_err(|e| no(crate::whole::plain(&e)))?;
            let index = self.git_dir.join("chuck-out.index");
            let _ = std::fs::remove_file(&index);
            let env: [(&str, &Path); 1] = [("GIT_INDEX_FILE", &index)];
            let mut prefix = OsString::from("--prefix=");
            prefix.push(&out);
            prefix.push("/");
            let read = slow.run(&["read-tree", sha], None, &env)?;
            if !read.status.success() {
                return Err(Self::wrong(OsStr::new("read-tree"), &read));
            }
            let wrote = slow.run(&[OsStr::new("checkout-index"), &prefix, OsStr::new("-f"), OsStr::new("-z"), OsStr::new("--stdin")], Some(Self::list(back.iter().map(|c| c.path.clone()))), &env)?;
            let _ = std::fs::remove_file(&index);
            // (from here on it is opened again where that is needed)
            for (p, m) in std::mem::take(&mut opened) {
                let _ = std::fs::set_permissions(p, PermissionsExt::from_mode(m));
            }
            let missing = back.iter().filter(|c| out.join(path_of(&c.path)).symlink_metadata().is_err()).count();
            if !wrote.status.success() || missing > 0 {
                let _ = std::fs::remove_dir_all(&out);
                let why = Self::wrong(OsStr::new("checkout-index"), &wrote).0;
                return Err(CheckpointError(if why == "the disk is full" { "the disk is full: nothing was changed. Free some space, and put it back then".into() }
                    else { format!("Chuck's copy of {} is damaged: nothing was changed ({why})", if missing == 1 { "one file".into() } else { format!("{} files", missing.max(1)) }) }));
            }
        }
        let (mut trouble, mut mended): (Vec<String>, Vec<Name>) = Default::default();

        // 2. what is new since then goes
        let mut emptied: BTreeSet<Name> = BTreeSet::new();
        let mut kept: HashSet<Name> = HashSet::new();
        for c in changes.iter().filter(|c| c.was.is_some()) {
            let (n, p) = (&c.path, self.work.join(path_of(&c.path)));
            if c.is.is_none() && then.has(n) {
                kept.insert(n.clone());
                continue;
            }
            if !self.plain_way(n) {
                continue;
            }
            self.open(parent(n), &mut opened);
            let e = c.was.as_ref().unwrap();
            if e.nested() {
                if c.is.as_ref().is_some_and(Entry::nested) {
                    continue;
                }
                // a repository begun in a folder that was there loses its .git, and what is new in it; a new one goes whole
                let mut todo = vec![(n.clone(), self.nested(n), e.sha.clone())];
                while let Some((n, sub, at)) = todo.pop() {
                    if !folders.contains(&n) {
                        self.open(parent(&n), &mut opened);
                        self.aside(before, &n, &mut trouble);
                        emptied.insert(parent(&n).to_vec());
                        continue;
                    }
                    self.open(&n, &mut opened);
                    self.aside(before, &[&n[..], b"/.git"].concat(), &mut trouble);
                    for l in sub.names(&["ls-tree", "-r", "-z", &at]) {
                        let Some(tab) = l.iter().position(|b| *b == b'\t') else { continue };
                        let (head, whole) = (String::from_utf8_lossy(&l[..tab]).into_owned(), [&n[..], b"/", &l[tab + 1..]].concat());
                        if !self.plain_way(&whole) {
                            continue;
                        }
                        if head.starts_with("160000") {
                            todo.push((whole, sub.nested(&l[tab + 1..]), head.rsplit(' ').next().unwrap_or("").into()));
                        } else if was.get(&whole).is_none_or(|k| *k == Kind::Folder) && !then.has(&whole) {
                            self.open(parent(&whole), &mut opened);
                            let _ = chuck_win::names::unlink(&self.work.join(path_of(&whole)));
                            emptied.insert(parent(&whole).to_vec());
                        }
                    }
                    emptied.extend(sub.rest(&at).empty.into_iter().map(|d| [&n[..], b"/", &d[..]].concat()));
                }
                continue;
            }
            // (a file that only changes stays until the other takes its place)
            if c.is.as_ref().is_some_and(|e| !e.nested()) {
                continue;
            }
            match p.symlink_metadata() {
                Ok(m) if !m.is_dir() => if let Err(e) = chuck_win::names::unlink(&p) { trouble.push(format!("{}: {}", shown(n), crate::whole::plain(&e))) },
                _ => {}
            }
            emptied.insert(parent(n).to_vec());
        }
        emptied.extend(now.empty.iter().filter(|d| !then.empty.contains(*d) && only.is_none_or(|o| **d == *o || under(d, o))).cloned());
        for d in emptied.iter().rev() {
            for a in std::iter::once(&d[..]).chain(above(d)) {
                if a.is_empty() || folders.contains(a) || was.contains_key(a) && !nested.contains_key(a) && self.work.join(path_of(a)).is_symlink() || !self.plain_way(a) {
                    break;
                }
                self.open(parent(a), &mut opened);
                if chuck_win::names::rmdir(&self.work.join(path_of(a))).is_err() {
                    break;
                }
            }
        }

        // 3. what had to make way when this was left is there again
        self.bring_back(sha, only);

        // 4. what comes back takes its place
        for c in &back {
            let (n, p) = (&c.path, self.work.join(path_of(&c.path)));
            // (more than once: somebody may be making and deleting folders here at this moment)
            let mut put = || self.way(n, before, &mut opened, &mut trouble).and_then(|()| {
                if p.symlink_metadata().is_ok_and(|m| m.is_dir()) && chuck_win::names::rmdir(&p).is_err() {
                    self.aside(before, n, &mut trouble);
                }
                place(&out.join(path_of(n)), &p)
            });
            if let Err(e) = over_again(&mut put) {
                trouble.push(format!("{}: {}", shown(n), crate::whole::plain(&e)));
            }
        }
        if !back.is_empty() {
            self.open(&[], &mut opened);
            let _ = std::fs::remove_dir_all(&out);
        }

        // 5. repositories, each from its own snapshots
        let mut changed: Vec<String> = Vec::new();
        for (n, to) in &nested {
            let sub = Shadow { timeout: PUT_BACK, ..self.nested(n) };
            let dir = self.work.join(path_of(n));
            if sub.check(to).is_err() {
                continue; // (an older Chuck kept only its number)
            }
            let r = self.way(n, before, &mut opened, &mut trouble).and_then(|()| match dir.symlink_metadata() {
                Ok(m) if m.is_dir() => Ok(()),
                _ => {
                    self.aside(before, n, &mut trouble);
                    folder(&dir)
                }
            });
            if r.is_ok() {
                self.repo_back(n, then.repos.get(n), before, &mut trouble);
            }
            match r.map_err(|e| no(crate::whole::plain(&e))).and_then(|()| sub.restore(to)) {
                Ok((_, c)) => changed.extend(c.into_iter().map(|p| format!("{}/{p}", shown(n)))),
                Err(e) => trouble.push(format!("{}: {e}", shown(n))),
            }
        }

        // (one that is the same but for its history)
        for (n, id) in then.repos.iter().filter(|(n, id)| !nested.contains_key(*n) && now.repos.get(*n).is_some_and(|i| i != *id) && only.is_none_or(|o| **n == *o || under(n, o))) {
            self.repo_back(n, Some(id), before, &mut trouble);
        }

        // 6. the empty folders, and the rights
        for d in then.empty.iter().filter(|d| only.is_none_or(|o| **d == *o || under(d, o))) {
            let p = self.work.join(path_of(d));
            if p.symlink_metadata().is_err() {
                match over_again(&mut || self.way(d, before, &mut opened, &mut trouble).and_then(|()| folder(&p))) {
                    Ok(()) => mended.push(d.clone()),
                    Err(e) => trouble.push(format!("{}: {}", shown(d), crate::whole::plain(&e))),
                }
            }
        }
        for (p, m) in opened.iter().rev() {
            if p.symlink_metadata().is_ok_and(|m| m.is_dir()) {
                let _ = std::fs::set_permissions(p, PermissionsExt::from_mode(*m));
            }
        }
        if let Some(usual) = then.usual {
            let ours = |n: &[u8]| only.is_none_or(|o| n == o || under(n, o));
            for n in was.keys().chain(&folders).filter(|n| ours(n) && !then.has(n)) {
                let p = self.work.join(path_of(n));
                let Ok(m) = p.symlink_metadata() else { continue };
                if m.is_symlink() || !(m.is_dir() || m.is_file()) {
                    continue;
                }
                let kind = if m.is_dir() { 2 } else { usize::from(was.get(n) == Some(&Kind::Program)) };
                let mode = then.modes.get(n).copied().unwrap_or(usual[kind]);
                if differs(m.permissions().mode() & 0o7777, mode) && std::fs::set_permissions(&p, PermissionsExt::from_mode(mode)).is_ok() {
                    mended.push(n.clone());
                }
            }
        }
        let mut mine: BTreeSet<Name> = changes.iter().map(|c| c.path.clone()).filter(|c| !kept.contains(c) && !nested.contains_key(c)).collect();
        // (a folder is only named where nothing in it is)
        mended.retain(|n| !mine.contains(n) && !mine.range([&n[..], b"/"].concat()..).next().is_some_and(|m| under(m, n)));
        mine.extend(mended);
        changed.splice(0..0, mine.iter().map(|n| shown(n)));
        if trouble.is_empty() {
            return Ok(changed);
        }
        let more = trouble.len().saturating_sub(5);
        trouble.truncate(5);
        Err(CheckpointError(format!("not everything could be put back: {}{} (rewind to {} to return to how it was)", trouble.join("; "),
                                    if more > 0 { format!("; and {more} more") } else { String::new() }, &before[..before.len().min(10)])))
    }

    /// Does the way to it lead through folders only (not through a link out of here)?
    fn plain_way(&self, n: &[u8]) -> bool {
        above(n).all(|a| self.work.join(path_of(a)).symlink_metadata().is_ok_and(|m| m.is_dir()))
    }

    /// The folder can be written in from here on (its rights are put right at the end).
    fn open(&self, d: &[u8], opened: &mut BTreeMap<PathBuf, u32>) {
        let p = self.work.join(path_of(d));
        if let Ok(m) = p.symlink_metadata().map(|m| (m.is_dir(), m.permissions().mode() & 0o7777)) {
            if m.0 && m.1 & 0o300 != 0o300 && std::fs::set_permissions(&p, PermissionsExt::from_mode(m.1 | 0o700)).is_ok() {
                opened.insert(p, m.1);
            }
        }
    }

    /// The folders it is in are there; what stands in their place makes way.
    fn way(&self, n: &[u8], before: &str, opened: &mut BTreeMap<PathBuf, u32>, trouble: &mut Vec<String>) -> std::io::Result<()> {
        let mut up: Vec<&[u8]> = above(n).collect();
        up.reverse();
        self.open(&[], opened);
        for a in up {
            let p = self.work.join(path_of(a));
            match p.symlink_metadata() {
                Ok(m) if m.is_dir() => {}
                Ok(_) => {
                    self.aside(before, a, trouble);
                    folder(&p)?;
                }
                Err(_) => folder(&p)?,
            }
            self.open(a, opened);
        }
        Ok(())
    }

    /// What is in no snapshot and has to make way: kept with the snapshot it belongs to.
    fn aside(&self, before: &str, n: &[u8], trouble: &mut Vec<String>) {
        let (p, dir) = (self.work.join(path_of(n)), self.git_dir.join("chuck-aside").join(before));
        if p.symlink_metadata().is_err() {
            return;
        }
        let r = private_dir(&dir).and_then(|()| {
            let to = (0..).map(|i| dir.join(i.to_string())).find(|t| t.symlink_metadata().is_err()).unwrap_or_else(|| dir.join("x"));
            std::fs::write(to.with_extension("name"), n)?;
            if let Some(id) = self.which(&if n.ends_with(b"/.git") { p.clone() } else { p.join(".git") }) {
                std::fs::write(to.with_extension("repo"), id)?;
            }
            moved(&p, &to)
        });
        if let Err(e) = r {
            trouble.push(format!("{} stands in the way, and couldn't be moved: {}", shown(n), crate::whole::plain(&e)));
        }
    }

    /// What had made way at `sha` is where it was again.
    fn bring_back(&self, sha: &str, only: Option<&[u8]>) {
        for (n, at) in self.put_aside(&self.git_dir.join("chuck-aside").join(sha)) {
            if only.is_some_and(|o| n != o && !under(&n, o)) {
                continue;
            }
            let to = self.work.join(path_of(&n));
            let free = above(&n).all(|a| self.work.join(path_of(a)).symlink_metadata().map_or(true, |m| m.is_dir()));
            if free && to.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok()) && join(&at, &to).is_ok() && at.symlink_metadata().is_err() {
                self.back_from(&at, &if n.ends_with(b"/.git") { to } else { to.join(".git") });
            }
        }
    }

    /// The history a repository had at a point is there again, if it was put aside. Another one that is there now makes way
    /// for it only where it is known which one it was, and that one is still there.
    fn repo_back(&self, n: &[u8], id: Option<&String>, before: &str, trouble: &mut Vec<String>) {
        let git = [n, b"/.git"].concat();
        let to = self.work.join(path_of(&git));
        let is = self.which(&to);
        if is.is_some() && (id.is_none() || is.as_ref() == id) {
            return;
        }
        if let Some((at, put, _)) = self.repo_aside(n, id).filter(|(_, _, sure)| is.is_none() || *sure) {
            if is.is_some() {
                self.aside(before, &git, trouble);
            }
            if moved(&at, &to).is_ok() {
                self.back_from(&put, &to);
            }
        }
    }

    /// Which repository it is, also when it has been on another disk in between.
    fn which(&self, git: &Path) -> Option<String> {
        let id = repo_id(git)?;
        Some(std::fs::read_to_string(self.git_dir.join("chuck-same").join(&id)).unwrap_or(id))
    }

    /// What was put aside at `put` is back, a repository's history at `git`: it is still known which one it is.
    fn back_from(&self, put: &Path, git: &Path) {
        if let (Ok(id), Some(is)) = (std::fs::read_to_string(put.with_extension("repo")), repo_id(git)) {
            let dir = self.git_dir.join("chuck-same");
            if self.which(git).as_ref() != Some(&id) && private_dir(&dir).is_ok() {
                let _ = std::fs::write(dir.join(is), id);
            }
        }
        if put.symlink_metadata().is_err() {
            let _ = std::fs::remove_file(put.with_extension("name"));
            let _ = std::fs::remove_file(put.with_extension("repo"));
        }
    }

    /// Where the history of a repository is that was put aside, whenever that was: the one that was there then (several can
    /// have been at the same place, one after the other), or else the one that was put aside last.
    /// -> it, what was put aside with it in it, and is it surely that one?
    fn repo_aside(&self, n: &[u8], id: Option<&String>) -> Option<(PathBuf, PathBuf, bool)> {
        let git = [n, b"/.git"].concat();
        let all = std::fs::read_dir(self.git_dir.join("chuck-aside")).into_iter().flatten().flatten().flat_map(|d| self.put_aside(&d.path()));
        all.filter_map(|(m, at)| if m == git { Some((at.clone(), at)) } else if m == n { Some((at.join(".git"), at)) } else { None })
            .filter_map(|(at, put)| {
                let is = std::fs::read_to_string(put.with_extension("repo")).ok().or_else(|| repo_id(&at));
                at.symlink_metadata().ok()?;
                let m = put.symlink_metadata().ok()?;
                Some(((id.is_some() && id == is.as_ref(), changed(&m)), at, put))
            })
            .max_by_key(|(k, ..)| *k).map(|((sure, ..), at, put)| (at, put, sure))
    }

    /// What was put aside there: where it was, and where it is.
    fn put_aside(&self, dir: &Path) -> Vec<(Name, PathBuf)> {
        std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "name"))
            .filter_map(|p| Some((std::fs::read(&p).ok()?, p.with_extension("")))).collect()
    }
}

/// A new folder, unless somebody has just made it.
fn folder(p: &Path) -> std::io::Result<()> {
    chuck_win::names::patiently(|| std::fs::create_dir(p)).or_else(|e| if p.symlink_metadata().is_ok_and(|m| m.is_dir()) { Ok(()) } else { Err(e) })
}

/// Done once more when somebody else was at it in the same moment.
fn over_again(f: &mut dyn FnMut() -> std::io::Result<()>) -> std::io::Result<()> {
    // (not there, or not the way to it; no access, which is also what one gets that is about to go; in use; there already; not empty; no folder)
    #[cfg(windows)]
    let others = |e: &std::io::Error| matches!(e.raw_os_error(), Some(2 | 3 | 5 | 32 | 80 | 145 | 183 | 267));
    #[cfg(unix)]
    let others = |e: &std::io::Error| matches!(e.raw_os_error(), Some(libc::ENOENT | libc::EEXIST | libc::ENOTEMPTY | libc::EISDIR));
    // (each try there waits a while by itself, see `patiently`)
    for _ in 0..if cfg!(windows) { 8 } else { 20 } {
        match f() {
            Err(e) if others(&e) => {}
            r => return r,
        }
    }
    f()
}

/// Are these other rights? (Windows knows only "may not be written".)
fn differs(a: u32, b: u32) -> bool {
    (a ^ b) & if cfg!(windows) { 0o200 } else { 0o7777 } != 0
}

/// It ends, at once.
fn stop(pid: u32) {
    #[cfg(windows)]
    chuck_win::running::end(pid);
    // SAFETY: a signal to a git this program started
    #[cfg(unix)]
    unsafe {
        libc::kill(pid as i32, libc::SIGKILL)
    };
}

/// When something about it changed last. (Windows tells only when it was written and when it was made.)
fn changed(m: &std::fs::Metadata) -> std::time::SystemTime {
    #[cfg(unix)]
    return std::time::UNIX_EPOCH + Duration::new(m.ctime().max(0) as u64, m.ctime_nsec().clamp(0, 999_999_999) as u32);
    #[cfg(not(unix))]
    [m.modified(), m.created()].into_iter().flatten().max().unwrap_or(std::time::UNIX_EPOCH)
}

/// From one place to another, on another disk too (rights, dates, links and all).
pub(crate) fn moved(from: &Path, to: &Path) -> std::io::Result<()> {
    // (a folder that can't be written in can't be moved either)
    let shut = from.symlink_metadata()?.permissions().mode() & 0o7777;
    let shut = Some(shut).filter(|m| m & 0o200 == 0 && from.symlink_metadata().is_ok_and(|m| m.is_dir()));
    if let Some(m) = shut {
        std::fs::set_permissions(from, PermissionsExt::from_mode(m | 0o700))?;
    }
    let r = moved_open(from, to);
    if let Some(m) = shut {
        let _ = std::fs::set_permissions(if r.is_ok() { to } else { from }, PermissionsExt::from_mode(m));
    }
    r
}

fn moved_open(from: &Path, to: &Path) -> std::io::Result<()> {
    match std::fs::rename(from, to) {
        Err(e) if e.kind() == std::io::ErrorKind::CrossesDevices => {
            #[cfg(windows)]
            chuck_win::fs::twice(from, to, false).inspect_err(|_| {
                let _ = std::fs::remove_dir_all(to).or_else(|_| std::fs::remove_file(to));
            })?;
            #[cfg(unix)]
            let o = Command::new("cp").args(["-a", "--reflink=auto", "--"]).arg(from).arg(to).env("LC_ALL", "C").output()?;
            #[cfg(unix)]
            if !o.status.success() {
                let _ = std::fs::remove_dir_all(to).or_else(|_| std::fs::remove_file(to));
                return Err(if String::from_utf8_lossy(&o.stderr).contains("No space left") { std::io::Error::from_raw_os_error(libc::ENOSPC) } else { e });
            }
            if !from.symlink_metadata()?.is_dir() {
                return std::fs::remove_file(from);
            }
            for e in walkdir::WalkDir::new(from).into_iter().flatten().filter(|e| e.file_type().is_dir()) {
                let _ = std::fs::set_permissions(e.path(), PermissionsExt::from_mode(0o700));
            }
            std::fs::remove_dir_all(from)
        }
        r => r,
    }
}

/// A folder into what is there of it by now: nothing there is replaced.
fn join(from: &Path, to: &Path) -> std::io::Result<()> {
    let is_dir = |p: &Path| p.symlink_metadata().is_ok_and(|m| m.is_dir());
    if to.symlink_metadata().is_err() {
        return moved(from, to);
    }
    if is_dir(from) && is_dir(to) {
        for e in std::fs::read_dir(from)?.flatten() {
            join(&e.path(), &to.join(e.file_name()))?;
        }
        let _ = chuck_win::names::rmdir(from);
    }
    Ok(())
}

#[cfg(windows)]
use chuck_win::fs::symlink;
#[cfg(unix)]
use std::os::unix::fs::symlink;

/// A file (or a link) from the store to where it belongs, in one step; copied where the two are on different disks.
fn place(from: &Path, to: &Path) -> std::io::Result<()> {
    // (root puts files back as whoever they belonged to)
    #[cfg(unix)]
    if unsafe { libc::geteuid() } == 0 {
        if let Some(m) = to.symlink_metadata().ok().or_else(|| to.parent()?.metadata().ok()).filter(|m| m.uid() != 0) {
            let _ = std::os::unix::fs::lchown(from, Some(m.uid()), Some(m.gid()));
        }
    }
    match chuck_win::names::put(from, to) {
        Err(e) if e.kind() == std::io::ErrorKind::CrossesDevices => {
            let near = to.with_file_name(format!(".chuck-{}-{}", std::process::id(), chuck_win::names::id_of(from).map_or(0, |i| i.1)));
            let r = if from.is_symlink() { std::fs::read_link(from).and_then(|l| symlink(l, &near)) } else { std::fs::copy(from, &near).map(|_| ()) };
            r.and_then(|()| chuck_win::names::put(&near, to)).inspect_err(|_| {
                let _ = std::fs::remove_file(&near);
            })?;
            let _ = std::fs::remove_file(from);
            Ok(())
        }
        r => r,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha1_is_sha1_and_keys_match_the_window() {
        assert_eq!(sha1_hex(b"abc"), "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(sha1_hex(b""), "da39a3ee5e6b4b0d3255bfef95601890afd80709");
        assert_eq!(&sha1_hex(b"/home/x")[..16], "3c4d7c3751574d3e"); // hashlib.sha1('/home/x')
        assert_eq!(sha1_hex(&[b'a'; 1000]).len(), 40);
    }

    #[test]
    fn two_jobs_in_one_folder_take_turns() {
        if Command::new("git").arg("--version").output().is_err() {
            return;
        }
        let d = std::env::temp_dir().join(format!("chuck-ckpt-two-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (proj, store) = (d.join("proj"), d.join("store"));
        std::fs::create_dir_all(&proj).unwrap();
        Shadow::new(&proj, &store).unwrap().snapshot("start").unwrap();
        std::thread::scope(|s| {
            for j in 0..3 {
                let (proj, store) = (&proj, &store);
                s.spawn(move || for i in 0..4 {
                    let sh = Shadow::new(proj, store).unwrap();
                    std::fs::write(proj.join(format!("{j}-{i}.txt")), format!("{j} {i}")).unwrap();
                    let sha = sh.snapshot("step").expect("a snapshot while another job takes one");
                    std::fs::write(proj.join(format!("{j}-{i}.txt")), "changed").unwrap();
                    assert!(sh.changed_since(&sha).contains(&format!("{j}-{i}.txt")));
                });
            }
        });
        assert!(Shadow::new(&proj, &store).unwrap().points(50).len() >= 8);
        let _ = std::fs::remove_dir_all(d);
    }

    #[test]
    fn rewind_puts_everything_back_and_is_itself_undoable() {
        if Command::new("git").arg("--version").output().is_err() {
            return;
        }
        let d = std::env::temp_dir().join(format!("chuck-ckpt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (proj, store) = (d.join("proj"), d.join("store"));
        std::fs::create_dir_all(proj.join("src")).unwrap();
        std::fs::create_dir_all(proj.join("keep-empty")).unwrap();
        std::fs::write(proj.join("src/a.rs"), "one\n").unwrap();
        std::fs::write(proj.join("del.txt"), "bye\n").unwrap();
        std::fs::write(proj.join(".gitignore"), ".env\n").unwrap();
        std::fs::write(proj.join(".env"), "SECRET=1\n").unwrap();
        let sh = Shadow::new(&proj, &store).unwrap();
        let cp = sh.snapshot("before the job").unwrap();
        // the job: an edit, a deletion, new files in a new folder, a changed .env
        std::fs::write(proj.join("src/a.rs"), "two\n").unwrap();
        std::fs::remove_file(proj.join("del.txt")).unwrap();
        std::fs::create_dir_all(proj.join("gen/deep")).unwrap();
        std::fs::write(proj.join("gen/deep/x.rs"), "new\n").unwrap();
        std::fs::write(proj.join(".env"), "SECRET=2\n").unwrap();
        assert_eq!((sh.changed_since(&cp).len(), sh.is_as_it_was(&cp), sh.is_as_it_was("no-such-point")), (3, false, false));
        let (undo, changed) = sh.restore(&cp).unwrap();
        assert!(sh.is_as_it_was(&cp) && !sh.is_as_it_was(&undo));
        assert_eq!(std::fs::read_to_string(proj.join("src/a.rs")).unwrap(), "one\n");
        assert_eq!(std::fs::read_to_string(proj.join("del.txt")).unwrap(), "bye\n");
        assert!(!proj.join("gen").exists(), "new files and the folders they made are gone");
        assert!(proj.join("keep-empty").is_dir(), "a folder that existed then is kept");
        assert_eq!(std::fs::read_to_string(proj.join(".env")).unwrap(), "SECRET=1\n", "a small ignored file is as dear as any other");
        assert!(changed.contains(&"src/a.rs".to_string()));
        // and the rewind itself can be undone
        sh.restore(&undo).unwrap();
        assert_eq!(std::fs::read_to_string(proj.join("src/a.rs")).unwrap(), "two\n");
        assert!(proj.join("gen/deep/x.rs").exists());
        let pts = sh.points(10);
        assert!(pts.iter().any(|p| p.label == "before the job"));
        assert!(!proj.join(".git").exists(), "your own folder never gets a .git from this");
        let _ = std::fs::remove_dir_all(&d);
    }
}
