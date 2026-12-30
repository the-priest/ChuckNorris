//! "Put it all back", held to its word: every byte, every link, every right
//! and every empty folder, after anything a job (or a person) can do to a
//! folder. What was there is written down before, and compared after.
//!
//! The named cases are things that happen on real computers. The mayhem at
//! the end does whatever comes to its mind, over and over:
//! CHUCK_UNDO_SEEDS (24) and CHUCK_UNDO_SEED (1) make it more of it, or
//! another one.

use chuck_store::Shadow;
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Clone, PartialEq)]
enum Thing {
    Folder(u32),
    File(u32, Vec<u8>),
    Link(PathBuf),
    Other,
}

impl std::fmt::Debug for Thing {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Thing::Folder(m) => write!(f, "folder {m:o}"),
            Thing::File(m, b) => write!(f, "file {m:o}, {} bytes {:?}", b.len(), String::from_utf8_lossy(&b[..b.len().min(24)])),
            Thing::Link(to) => write!(f, "link to {}", to.display()),
            Thing::Other => write!(f, "something else"),
        }
    }
}

type Picture = BTreeMap<PathBuf, Thing>;

/// Everything in a folder but the insides of .git.
fn look(at: &Path) -> Picture {
    fn go(root: &Path, at: &Path, all: &mut Picture) {
        for e in std::fs::read_dir(at).unwrap().flatten() {
            let (p, m) = (e.path(), e.path().symlink_metadata().unwrap());
            let rel = p.strip_prefix(root).unwrap().to_path_buf();
            let mode = m.permissions().mode() & 0o7777;
            let git = e.file_name() == ".git";
            all.insert(rel, if m.is_symlink() { Thing::Link(std::fs::read_link(&p).unwrap()) } else if m.is_dir() { Thing::Folder(if git { 0 } else { mode }) }
                else if m.is_file() { Thing::File(mode, std::fs::read(&p).unwrap()) } else { Thing::Other });
            if m.is_dir() && !git {
                go(root, &p, all);
            }
        }
    }
    let mut all = Picture::new();
    go(at, at, &mut all);
    all
}

/// The first few differences, for a person to read.
fn differ(was: &Picture, is: &Picture) -> Option<String> {
    let mut l: Vec<String> = was.iter().filter(|(p, t)| is.get(*p) != Some(*t))
        .map(|(p, t)| format!("  {p:?}: was {t:?}, is {}", is.get(p).map_or("gone".into(), |t| format!("{t:?}")))).collect();
    l.extend(is.iter().filter(|(p, _)| !was.contains_key(*p)).map(|(p, t)| format!("  {p:?}: wasn't there, is {t:?}")));
    (!l.is_empty()).then(|| format!("{} differences:\n{}", l.len(), l.iter().take(12).cloned().collect::<Vec<_>>().join("\n")))
}

/// A project, the place its snapshots go, and a folder next to it that is none of Chuck's business.
struct Lab {
    dir: PathBuf,
    proj: PathBuf,
    store: PathBuf,
    outside: PathBuf,
}

impl Lab {
    fn new(name: &str) -> Lab {
        static N: AtomicU32 = AtomicU32::new(0);
        // (a home of its own: whoever runs this may have settings for git)
        static HOME: std::sync::Once = std::sync::Once::new();
        HOME.call_once(|| {
            let home = std::env::temp_dir().join(format!("chuck-undo-home-{}", std::process::id()));
            std::fs::create_dir_all(home.join("hooks")).unwrap();
            // the settings of somebody who has tried everything
            std::fs::write(home.join("hooks/pre-commit"), "#!/bin/sh\nexit 1\n").unwrap();
            std::fs::set_permissions(home.join("hooks/pre-commit"), PermissionsExt::from_mode(0o755)).unwrap();
            std::fs::write(home.join(".gitattributes"), "* text=auto eol=crlf ident\n*.bin filter=lfs diff=lfs merge=lfs -text\n").unwrap();
            std::fs::write(home.join(".gitconfig"), format!("[user]\n\tname = A\n\temail = a@b\n[core]\n\tautocrlf = true\n\tsafecrlf = true\n\tfileMode = false\n\tsymlinks = false\n\tfsmonitor = /bin/false\n\
                \thooksPath = {0}/hooks\n\tattributesFile = {0}/.gitattributes\n\tquotePath = true\n[commit]\n\tgpgsign = true\n[diff]\n\tnoprefix = true\n\texternal = /bin/false\n[color]\n\tui = always\n\
                [filter \"lfs\"]\n\tclean = /bin/false\n\tsmudge = /bin/false\n\trequired = true\n[submodule]\n\trecurse = true\n[status]\n\tshowUntrackedFiles = no\n[init]\n\tdefaultBranch = main\n",
                home.display())).unwrap();
            std::env::set_var("HOME", &home);
            std::env::set_var("GIT_DIR", "/nowhere/at/all");
        });
        let dir = std::env::temp_dir().join(format!("chuck-undo-{name}-{}-{}", std::process::id(), N.fetch_add(1, Ordering::SeqCst)));
        let _ = std::fs::remove_dir_all(&dir);
        // (every other one has its snapshots on another disk than the project, where nothing can just be renamed)
        let far = Path::new("/dev/shm").join(dir.file_name().unwrap());
        let _ = std::fs::remove_dir_all(&far);
        let store = if name.ends_with(['1', '3', '5', '7', '9']) && std::fs::create_dir_all(&far).is_ok() { far.join("store") } else { dir.join("store") };
        let l = Lab { proj: dir.join("proj"), store, outside: dir.join("outside"), dir };
        for d in [&l.proj, &l.outside] {
            std::fs::create_dir_all(d).unwrap();
        }
        l.write("../outside/precious.txt", "mine");
        l.write("../outside/x", "also mine");
        l
    }

    fn sh(&self) -> Shadow {
        Shadow::new(&self.proj, &self.store).unwrap()
    }

    fn write(&self, rel: impl AsRef<OsStr>, what: impl AsRef<[u8]>) {
        let p = self.proj.join(Path::new(rel.as_ref()));
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, what).unwrap();
    }

    fn mode(&self, rel: &str, m: u32) {
        std::fs::set_permissions(self.proj.join(rel), PermissionsExt::from_mode(m)).unwrap();
    }

    /// Any git in the project itself, as a person would use it.
    fn git(&self, at: &str, args: &[&str]) {
        let o = Command::new("git").args(["-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null", "-c", "core.attributesFile=/dev/null", "-c", "core.autocrlf=false", "-c", "core.fsmonitor=false"])
            .args(args).current_dir(self.proj.join(at)).env_remove("GIT_DIR").output().unwrap();
        assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    }

    /// The folder is snapshotted, `job` does what it does, it is put back,
    /// and that is undone again: exactly as it was, both times, and nobody
    /// touched the folder next to it.
    fn back_and_forth(&self, job: impl FnOnce(&Lab)) {
        let (was, near) = (look(&self.proj), look(&self.outside));
        let sh = self.sh();
        let first = sh.snapshot("before the job").unwrap();
        job(self);
        let after = look(&self.proj);
        let near_after = look(&self.outside);
        let (before, _) = sh.restore(&first).unwrap_or_else(|e| panic!("put back: {e}"));
        assert_eq!(differ(&was, &look(&self.proj)), None, "put back");
        sh.restore(&before).unwrap_or_else(|e| panic!("and forth: {e}"));
        assert_eq!(differ(&after, &look(&self.proj)), None, "and forth again");
        sh.restore(&first).unwrap_or_else(|e| panic!("back once more: {e}"));
        assert_eq!(differ(&was, &look(&self.proj)), None, "back once more");
        assert_eq!(differ(&near_after, &look(&self.outside)), None, "the folder next to it");
        let _ = near;
    }
}

impl Drop for Lab {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            open_up(&self.dir);
            let _ = std::fs::remove_dir_all(&self.dir);
            if let Some(far) = self.store.parent().filter(|p| p.starts_with("/dev/shm")) {
                let _ = std::fs::remove_dir_all(far);
            }
        }
    }
}

/// Everything in it can be deleted (rights are taken away in here).
fn open_up(d: &Path) {
    for e in std::fs::read_dir(d).into_iter().flatten().flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_dir())) {
        let _ = std::fs::set_permissions(e.path(), PermissionsExt::from_mode(0o755));
        open_up(&e.path());
    }
}

/// A project that came from Windows, with rules for how its text is to be written.
#[test]
fn every_byte_whatever_gitattributes_says() {
    let l = Lab::new("bytes");
    l.write(".gitattributes", "* text=auto\n*.bat text eol=crlf\n*.sh text eol=lf\n*.txt ident\n*.u16 working-tree-encoding=UTF-16LE\n*.psd filter=lfs diff=lfs merge=lfs -text\n");
    l.write("run.bat", "@echo off\r\necho hi\r\n");
    l.write("bad.bat", "one\ntwo\n");
    l.write("build.sh", "#!/bin/sh\r\necho broken but mine\r\n");
    l.write("mixed.c", "a\r\nb\nc\r\n");
    l.write("id.txt", "$Id$ and $Id: 0123 $\n");
    l.write("wide.u16", b"h\0i\0\n\0");
    l.write("odd.u16", b"\xff\xfe\x00");
    l.write("art.psd", [0u8, 13, 10, 255, 26, 10]);
    l.back_and_forth(|l| {
        for f in ["run.bat", "bad.bat", "build.sh", "mixed.c", "id.txt", "wide.u16", "odd.u16", "art.psd"] {
            l.write(f, "gone");
        }
        l.write("new.bat", "x\ny\r\n");
        std::fs::remove_file(l.proj.join("mixed.c")).unwrap();
        l.write(".gitattributes", "* -text\n");
    });
}

/// Projects within a project: with commits, without, one that is cloned, one that loses its .git.
#[test]
fn repositories_in_the_folder() {
    for disk in ["nested", "nested-1"] {
        repositories_on(disk);
    }
}

fn repositories_on(disk: &str) {
    let l = Lab::new(disk);
    l.write("top.txt", "top");
    for r in ["lib", "new", "deep/er/repo"] {
        l.write(format!("{r}/src/a.c"), "a");
        l.write(format!("{r}/keep.txt"), "keep");
        l.write(format!("{r}/.gitignore"), "out/\n.env\n");
        l.write(format!("{r}/.env"), "KEY=1");
        l.git(r, &["init", "-q"]);
    }
    for r in ["lib", "deep/er/repo"] {
        l.git(r, &["add", "-A"]);
        l.git(r, &["commit", "-qm", "one"]);
    }
    l.write("lib/keep.txt", "not committed yet");
    l.write("plain/x", "x");
    l.back_and_forth(|l| {
        l.write("lib/src/a.c", "changed");
        l.write("lib/src/b.c", "added");
        l.write("lib/.env", "KEY=2");
        std::fs::remove_file(l.proj.join("lib/keep.txt")).unwrap();
        std::fs::remove_file(l.proj.join("new/src/a.c")).unwrap();
        l.git("deep/er/repo", &["rm", "-qr", "src"]);
        l.git("deep/er/repo", &["commit", "-qm", "two"]);
        // one is cloned, one is begun in a folder that was there
        l.write("vendor/thing/readme", "hello");
        l.git("vendor/thing", &["init", "-q"]);
        l.git("vendor/thing", &["add", "-A"]);
        l.git("vendor/thing", &["commit", "-qm", "theirs"]);
        l.git("plain", &["init", "-q"]);
        l.write("plain/y", "y");
        l.write("top.txt", "changed");
    });
    // the clone that was put away came back with its history, and went again
    assert!(!l.proj.join("vendor").exists() && !l.proj.join("plain/.git").exists());
    // (also from a later point than the one it was put away for)
    l.write("vendor/thing/readme", "hello");
    l.git("vendor/thing", &["init", "-q"]);
    l.git("vendor/thing", &["add", "-A"]);
    l.git("vendor/thing", &["commit", "-qm", "worth keeping"]);
    let sh = l.sh();
    let older = sh.points(99).last().unwrap().sha.clone();
    let with = sh.snapshot("with the clone").unwrap();
    l.write("top.txt", "a later step");
    sh.restore(&older).unwrap();
    assert!(!l.proj.join("vendor").exists());
    sh.restore(&with).unwrap();
    l.git("vendor/thing", &["show", "-s", ":/worth keeping"]);
    l.git("vendor/thing", &["diff", "--exit-code"]);
    sh.restore(&older).unwrap();
    // several at the same place, one after the other and quickly: each point has the history that was there then
    let sh = l.sh();
    let points: Vec<(String, String)> = (0..4).map(|i| {
        let who = format!("clone {i}");
        // (the second and the third are the same but for their history)
        l.write("vendor/thing/readme", if i == 2 { "clone 1" } else { &who });
        l.git("vendor/thing", &["init", "-q"]);
        l.git("vendor/thing", &["add", "-A"]);
        l.git("vendor/thing", &["commit", "-qm", &who]);
        let p = sh.snapshot(&who).unwrap();
        l.write("top.txt", format!("after {who}"));
        sh.restore(&older).unwrap();
        (who, p)
    }).collect();
    for i in [0, 3, 1, 2, 0, 0, 2, 1, 3, 2, 1, 1, 2, 3, 1, 0, 3, 3, 0] {
        let (who, p) = &points[i];
        sh.restore(p).unwrap();
        l.git("vendor/thing", &["show", "-s", &format!(":/{who}")]);
        l.git("vendor/thing", &["diff", "--exit-code"]);
        // (and from one to the next without going back between them)
        if i % 2 == 0 {
            sh.restore(&older).unwrap();
        }
    }
    sh.restore(&older).unwrap();
    // one that is thrown away whole: its files are back
    let was = look(&l.proj);
    let sh = l.sh();
    let first = sh.snapshot("again").unwrap();
    std::fs::remove_dir_all(l.proj.join("lib")).unwrap();
    std::fs::remove_dir_all(l.proj.join("new/.git")).unwrap();
    l.write("new/keep.txt", "as a plain folder");
    sh.restore(&first).unwrap();
    let mut is = look(&l.proj);
    for r in ["lib", "new"] {
        assert!(is.insert(PathBuf::from(r).join(".git"), Thing::Folder(0)).is_none());
    }
    assert_eq!(differ(&was, &is), None);
    // and one point holds what every repository in it had, however often it changed
    l.write("deep/er/repo/keep.txt", "second");
    let (second, was) = (sh.snapshot("second").unwrap(), look(&l.proj));
    l.write("deep/er/repo/keep.txt", "third");
    assert_eq!(sh.changed_since(&second), ["deep/er/repo/keep.txt"]);
    let d = sh.diff_since(&second, 10_000).unwrap();
    assert!(d.contains("a/deep/er/repo/keep.txt") && d.contains("+third"), "{d}");
    assert!(!sh.is_as_it_was(&second));
    sh.restore(&second).unwrap();
    assert_eq!(differ(&was, &look(&l.proj)), None);
}

/// A link where a folder was, a folder where a link was: nothing behind a link is ever touched.
#[test]
fn links_and_what_is_behind_them() {
    let l = Lab::new("links");
    let out = l.outside.clone();
    symlink(&out, l.proj.join("data")).unwrap();
    symlink("nowhere", l.proj.join("dangling")).unwrap();
    symlink(&l.proj, l.proj.join("loop")).unwrap();
    symlink(out.join("precious.txt"), l.proj.join("file-link")).unwrap();
    l.write("src/x", "x");
    l.write("src/precious.txt", "project's own");
    l.back_and_forth(|l| {
        // the link is replaced by a copy of what it pointed at
        std::fs::remove_file(l.proj.join("data")).unwrap();
        l.write("data/x", "a copy");
        l.write("data/precious.txt", "a copy");
        // the folder is moved out of the project and a link left in its place
        std::fs::remove_dir_all(l.proj.join("src")).unwrap();
        symlink(&l.outside, l.proj.join("src")).unwrap();
        std::fs::remove_file(l.proj.join("dangling")).unwrap();
        l.write("dangling", "a file");
        std::fs::remove_file(l.proj.join("loop")).unwrap();
        std::fs::remove_file(l.proj.join("file-link")).unwrap();
        l.write("file-link", "a file");
    });
    assert_eq!(std::fs::read_to_string(out.join("precious.txt")).unwrap(), "mine");
}

/// Names no person would give, and programs do.
#[test]
fn names() {
    let l = Lab::new("names");
    let odd: Vec<Vec<u8>> = [&b"a\nb"[..], b"tab\there", b"quote\"'`", b"-rf", b"--", b":(top)x", b"*", b"?", b"[id].tsx", b"i.tsx", b"d.tsx", b" lead", b"trail ", b"back\\slash", b"$(touch x)", b"caf\xe9", b"\xff\xfe",
        "cafe\u{301}".as_bytes(), "caf\u{e9}".as_bytes(), "日本語 😀".as_bytes(), b"#hash", b"!bang", b"README", b"readme", b"con", b"nul.txt", b"a:b", b"git~1", b".git ", b".gitmodules", b"HEAD", &[b'n'; 255]]
        .iter().map(|n| n.to_vec())
        // (on a Mac a name is UTF-8, and one that differs only in a capital, or in how its é is written, is the same)
        .filter(|n| !cfg!(target_os = "macos") || std::str::from_utf8(n).is_ok_and(|n| n != "readme" && n != "caf\u{e9}")).collect();
    let at = |n: &[u8]| std::ffi::OsString::from_vec([b"d/", n].concat());
    for n in &odd {
        l.write(at(n), [b"was ", n.as_slice()].concat());
        l.write(OsStr::from_bytes(&[b"folders/", n.as_slice(), b"/in"].concat()), "in");
    }
    l.back_and_forth(|l| {
        for (i, n) in odd.iter().enumerate() {
            match i % 3 {
                0 => l.write(at(n), "changed"),
                1 => std::fs::remove_file(l.proj.join(Path::new(&at(n)))).unwrap(),
                _ => l.write(OsStr::from_bytes(&[b"new/", n.as_slice()].concat()), "new"),
            }
        }
        std::fs::remove_dir_all(l.proj.join("folders")).unwrap();
    });
    // one file of its own, and not those its name would match if it were a pattern
    let sh = l.sh();
    let first = sh.snapshot("one").unwrap();
    for n in ["d/[id].tsx", "d/i.tsx", "d/d.tsx"] {
        l.write(n, "changed");
    }
    assert!(sh.restore_file(&first, "d/[id].tsx").unwrap());
    let has = |n: &str| std::fs::read_to_string(l.proj.join(n)).unwrap();
    assert_eq!((has("d/[id].tsx").as_str(), has("d/i.tsx").as_str(), has("d/d.tsx").as_str()), ("was [id].tsx", "changed", "changed"));
}

/// Who may read what: a private file doesn't become public by being put back.
#[test]
fn rights_and_empty_folders() {
    let l = Lab::new("rights");
    for (f, m) in [("key.pem", 0o600), ("read-only", 0o444), ("mine-only", 0o400), ("run", 0o755), ("run-private", 0o700), ("shared", 0o664), ("plain", 0o644)] {
        l.write(f, f);
        l.mode(f, m);
    }
    l.write("locked/inside", "x");
    for d in ["empty/one/two", "empty/three", "private", "group"] {
        std::fs::create_dir_all(l.proj.join(d)).unwrap();
    }
    l.mode("private", 0o700);
    l.mode("group", 0o2775);
    l.mode("locked", 0o555);
    l.back_and_forth(|l| {
        l.mode("locked", 0o755);
        l.write("locked/inside", "y");
        l.write("locked/new", "z");
        l.mode("locked", 0o500);
        l.mode("read-only", 0o644);
        for f in ["key.pem", "read-only", "run", "shared"] {
            l.write(f, "changed");
        }
        l.mode("mine-only", 0o644);
        l.mode("plain", 0o600);
        l.mode("run", 0o644);
        std::fs::remove_file(l.proj.join("run-private")).unwrap();
        std::fs::remove_dir_all(l.proj.join("empty")).unwrap();
        std::fs::remove_dir(l.proj.join("private")).unwrap();
        l.mode("group", 0o755);
        std::fs::create_dir_all(l.proj.join("made/for/nothing")).unwrap();
    });
    // nobody else on the computer can read the copies
    let m = std::fs::metadata(&l.store).unwrap().permissions().mode() & 0o777;
    assert_eq!(m, 0o700, "{m:o}");
}

/// A file where a folder was and the other way round, with things in it that nothing keeps.
#[test]
fn files_for_folders() {
    for disk in ["swap", "swap-1"] {
        files_for_folders_on(disk);
    }
}

fn files_for_folders_on(disk: &str) {
    let l = Lab::new(disk);
    l.write(".gitignore", "*.log\nnode_modules/\n");
    l.write("a", "a file");
    l.write("b/c/d", "deep");
    l.write("b/e", "e");
    let was = look(&l.proj);
    let sh = l.sh();
    let first = sh.snapshot("one").unwrap();
    std::fs::remove_file(l.proj.join("a")).unwrap();
    l.write("a/x", "in a folder now");
    l.write("a/server.log", "nobody keeps this");
    l.write("a/node_modules/p/index.js", "nor this");
    std::fs::remove_dir_all(l.proj.join("b")).unwrap();
    l.write("b", "a file now");
    let after = look(&l.proj);
    let (before, _) = sh.restore(&first).unwrap();
    assert_eq!(differ(&was, &look(&l.proj)), None);
    sh.restore(&before).unwrap();
    assert_eq!(differ(&after, &look(&l.proj)), None, "what had to make way is back in its place");
}

/// What git is told to ignore: a small file (.env, the test database) is as dear as any other. What is
/// big, or made again by any build, is left as it is.
#[test]
fn ignored_files() {
    let l = Lab::new("ignored");
    l.write(".gitignore", ".env\n*.sqlite3\n*.log\nnode_modules/\ndata/\nsecrets/\n");
    l.write(".env", "SECRET=1\n");
    l.write("db.sqlite3", vec![7u8; 90_000]);
    l.write("secrets/prod.key", "k");
    l.write("server.log", "one line\n");
    l.write("node_modules/p/index.js", "p");
    for i in 0..400 {
        l.write(format!("data/{i}"), "d");
    }
    let was = look(&l.proj);
    let sh = l.sh();
    let first = sh.snapshot("one").unwrap();
    l.write(".env", "SECRET=lost\n");
    std::fs::remove_file(l.proj.join("db.sqlite3")).unwrap();
    std::fs::remove_dir_all(l.proj.join("secrets")).unwrap();
    l.write("server.log", "one line\nand another\n");
    l.write("node_modules/q/index.js", "q");
    l.write("data/7", "changed");
    // (they are changed files, and nobody's business)
    assert!(!sh.is_as_it_was(&first) && sh.changed_since(&first).is_empty() && !sh.diff_since(&first, 10_000).unwrap().contains("SECRET"), "{:?}\n{}", sh.changed_since(&first), sh.diff_since(&first, 10_000).unwrap());
    // no longer ignored: what was there before the job isn't new because of that
    l.write(".gitignore", "nothing\n");
    l.write("mine.txt", "new");
    sh.restore(&first).unwrap();
    let mut is = look(&l.proj);
    let left: Vec<PathBuf> = ["server.log", "data/7", "node_modules/q", "node_modules/q/index.js"].map(PathBuf::from).to_vec();
    for p in &left {
        assert!(is.contains_key(p), "{p:?} was left alone");
        match was.get(p) { Some(t) => { is.insert(p.clone(), t.clone()); } None => { is.remove(p); } }
    }
    assert_eq!(differ(&was, &is), None);
    assert_eq!(std::fs::read_to_string(l.proj.join("server.log")).unwrap().lines().count(), 2);
}

/// The whole project is deleted, and so is the folder it was in.
#[test]
fn the_folder_itself_is_gone() {
    let l = Lab::new("gone");
    l.write("src/main.rs", "fn main() {}\n");
    std::fs::create_dir_all(l.proj.join("empty")).unwrap();
    let was = look(&l.proj);
    let first = l.sh().snapshot("one").unwrap();
    std::fs::remove_dir_all(&l.proj).unwrap();
    let sh = l.sh();
    assert_eq!(sh.points(5).len(), 1);
    sh.restore(&first).unwrap();
    assert_eq!(differ(&was, &look(&l.proj)), None);
    // (a folder that never was isn't made)
    assert!(Shadow::new(&l.dir.join("never"), &l.store).is_err() && !l.dir.join("never").exists());
}

/// Chuck's own folder is in the project (somebody works on their dotfiles).
#[test]
fn the_snapshots_are_in_the_folder() {
    let mut l = Lab::new("inside");
    l.store = l.proj.join(".local/share/chuck/checkpoints");
    l.write(".bashrc", "alias ll='ls -l'\n");
    let sh = l.sh();
    let first = sh.snapshot("one").unwrap();
    assert_eq!(sh.snapshot("nothing changed").unwrap(), first, "a snapshot is no change");
    l.write(".bashrc", "gone");
    l.write("new", "new");
    assert_eq!(sh.changed_since(&first), [".bashrc", "new"]);
    let (before, _) = sh.restore(&first).unwrap();
    assert!(!l.proj.join("new").exists());
    sh.restore(&before).unwrap();
    assert!(l.proj.join("new").exists());
}

/// A file too big to keep a copy of, and one nobody may read: they are never taken for new, and never deleted.
#[test]
fn what_cannot_be_kept_is_left_alone() {
    let l = Lab::new("big");
    l.write("small", "small");
    std::fs::File::create(l.proj.join("film.mkv")).unwrap().set_len(300 << 20).unwrap();
    l.write("sealed", "sealed");
    l.mode("sealed", 0);
    let sealed = std::fs::read(l.proj.join("sealed")).is_err();
    let sh = l.sh();
    let t = std::time::Instant::now();
    let first = sh.snapshot("one").unwrap();
    assert!(t.elapsed().as_secs() < 8, "{:?} for one big file", t.elapsed());
    l.mode("sealed", 0o644);
    l.write("small", "changed");
    // it becomes small enough to keep: it still isn't new
    std::fs::File::options().write(true).open(l.proj.join("film.mkv")).unwrap().set_len(5).unwrap();
    sh.snapshot("two").unwrap();
    sh.restore(&first).unwrap();
    assert!(l.proj.join("film.mkv").exists() && l.proj.join("sealed").exists());
    assert_eq!(std::fs::read_to_string(l.proj.join("small")).unwrap(), "small");
    assert!(!sealed || std::fs::metadata(l.proj.join("sealed")).is_ok());
    // deleted, it can't come back, and that is said
    std::fs::remove_file(l.proj.join("film.mkv")).unwrap();
    assert_eq!(sh.lost(&first), ["film.mkv"]);
}

/// What a power cut or a full disk leaves of Chuck's own files: the next job has its undo again.
#[test]
fn the_snapshots_are_damaged() {
    let l = Lab::new("damaged");
    l.write("a", "one");
    l.write("sub/b", "two");
    let git_dir = {
        l.sh().snapshot("one").unwrap();
        std::fs::read_dir(&l.store).unwrap().flatten().map(|e| e.path()).find(|p| p.join("HEAD").exists()).unwrap()
    };
    let files = |d: &Path| walkdir::WalkDir::new(d).into_iter().flatten().filter(|e| e.file_type().is_file()).map(|e| e.into_path()).collect::<Vec<_>>();
    type Break<'a> = (&'a str, &'a dyn Fn());
    let cut = |p: PathBuf| {
        std::fs::set_permissions(&p, PermissionsExt::from_mode(0o644)).unwrap();
        std::fs::write(p, "").unwrap();
    };
    let breaks: [Break; 8] = [
        ("half an index", &|| { let p = git_dir.join("index"); let t = std::fs::read(&p).unwrap(); std::fs::write(&p, &t[..t.len() / 2]).unwrap() }),
        ("an empty index", &|| cut(git_dir.join("index"))),
        ("an empty HEAD", &|| cut(git_dir.join("HEAD"))),
        ("empty refs", &|| files(&git_dir.join("refs")).into_iter().for_each(cut)),
        ("empty objects", &|| files(&git_dir.join("objects")).into_iter().for_each(cut)),
        ("rubbish for objects", &|| files(&git_dir.join("objects")).into_iter().for_each(|p| { cut(p.clone()); std::fs::write(p, "rubbish").unwrap() })),
        ("no config", &|| std::fs::remove_file(git_dir.join("config")).unwrap()),
        ("locks of a git that was killed", &|| for f in ["index.lock", "HEAD.lock", "config.lock", "refs/heads/main.lock", "refs/heads/master.lock"] { std::fs::write(git_dir.join(f), "").unwrap() }),
    ];
    for (i, (what, damage)) in breaks.iter().enumerate() {
        damage();
        l.write("a", format!("round {i}"));
        let was = look(&l.proj);
        let sh = l.sh();
        let p = sh.snapshot("after it").unwrap_or_else(|e| panic!("{what}: {e}"));
        l.write("a", "lost");
        std::fs::remove_file(l.proj.join("sub/b")).unwrap();
        sh.restore(&p).unwrap_or_else(|e| panic!("{what}: {e}"));
        assert_eq!(differ(&was, &look(&l.proj)), None, "{what}");
        assert!(sh.points(9).iter().any(|x| x.sha == p), "{what}");
    }
}

/// One copy can't be read any more: nothing is touched, and it is said. Never half a folder.
#[test]
fn all_or_nothing() {
    let l = Lab::new("whole");
    for i in 0..40 {
        l.write(format!("f{i}"), format!("content number {i}"));
    }
    let sh = l.sh();
    let first = sh.snapshot("one").unwrap();
    let spoil = l.store.clone();
    for i in 0..40 {
        l.write(format!("f{i}"), format!("changed {i}"));
    }
    l.write("new", "new");
    // the object of f20, by what git calls it
    let mut h = Command::new("git").args(["hash-object", "--stdin"]).env_remove("GIT_DIR").stdin(std::process::Stdio::piped()).stdout(std::process::Stdio::piped()).spawn().unwrap();
    std::io::Write::write_all(&mut h.stdin.take().unwrap(), b"content number 20").unwrap();
    let id = String::from_utf8(h.wait_with_output().unwrap().stdout).unwrap();
    let p = walkdir::WalkDir::new(&spoil).into_iter().flatten().map(|e| e.into_path()).find(|p| p.ends_with(format!("{}/{}", &id[..2], id[2..].trim()))).unwrap();
    std::fs::set_permissions(&p, PermissionsExt::from_mode(0o644)).unwrap();
    std::fs::write(&p, "rotten").unwrap();
    let was = look(&l.proj);
    let e = sh.restore(&first).unwrap_err();
    assert_eq!(differ(&was, &look(&l.proj)), None, "nothing was touched ({e})");
}

/// Killed in the middle of putting things back, again and again: the next time it is all there.
#[test]
fn killed_while_putting_back() {
    if let Ok(at) = std::env::var("CHUCK_UNDO_CHILD") {
        let (dir, sha) = at.split_once('|').unwrap();
        let _ = Shadow::new(&Path::new(dir).join("proj"), &Path::new(dir).join("store")).unwrap().restore(sha);
        return;
    }
    let l = Lab::new("killed");
    for i in 0..300 {
        l.write(format!("d{}/f{i}", i % 17), vec![b'a' + (i % 20) as u8; 3000 + i]);
    }
    let was = look(&l.proj);
    let sh = l.sh();
    let first = sh.snapshot("one").unwrap();
    for i in 0..300 {
        match i % 3 {
            0 => l.write(format!("d{}/f{i}", i % 17), "changed"),
            1 => std::fs::remove_file(l.proj.join(format!("d{}/f{i}", i % 17))).unwrap(),
            _ => l.write(format!("new{}/f{i}", i % 5), "new"),
        }
    }
    let after = look(&l.proj);
    let mine = sh.snapshot("what the job made").unwrap();
    for ms in [10, 25, 40, 60, 80, 110, 150] {
        for to in [&first, &mine] {
            let mut c = Command::new(std::env::current_exe().unwrap()).args(["--exact", "killed_while_putting_back", "-q"])
                .env("CHUCK_UNDO_CHILD", format!("{}|{to}", l.dir.display())).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().unwrap();
            std::thread::sleep(std::time::Duration::from_millis(ms));
            let _ = c.kill();
            let _ = c.wait();
        }
    }
    sh.restore(&first).unwrap();
    assert_eq!(differ(&was, &look(&l.proj)), None);
    sh.restore(&mine).unwrap();
    assert_eq!(differ(&after, &look(&l.proj)), None);
}

/// Things that go on while a snapshot is made: files that grow, come and go.
#[test]
fn while_others_write() {
    let l = Lab::new("busy");
    for i in 0..60 {
        l.write(format!("still/{i}"), format!("{i}"));
    }
    let still = look(&l.proj);
    let stop = std::sync::atomic::AtomicBool::new(false);
    std::thread::scope(|s| {
        for t in 0..3 {
            let (l, stop) = (&l, &stop);
            s.spawn(move || for i in 0.. {
                if stop.load(Ordering::Relaxed) { break }
                let p = l.proj.join(format!("busy-{t}/{}/{}", i % 7, i % 3));
                let _ = std::fs::create_dir_all(p.parent().unwrap());
                let _ = std::fs::write(&p, vec![b'x'; (i * 37) % 5000]);
                if i % 5 == 0 { let _ = std::fs::remove_dir_all(l.proj.join(format!("busy-{t}/{}", (i + 3) % 7))); }
            });
        }
        let sh = l.sh();
        for i in 0..12 {
            let r = sh.snapshot(&format!("step {i}"));
            if r.is_err() { stop.store(true, Ordering::Relaxed); }
            let p = r.unwrap();
            if i % 4 == 3 {
                l.write("still/7", "changed");
                let r = sh.restore(&p);
                if r.is_err() { stop.store(true, Ordering::Relaxed); }
                r.unwrap();
            }
        }
        stop.store(true, Ordering::Relaxed);
    });
    let is: Picture = look(&l.proj).into_iter().filter(|(p, _)| p.starts_with("still")).collect();
    assert_eq!(differ(&still, &is), None);
}

/// Room is made, and what is still there to go back to is whole; a folder nobody worked in for months has no snapshots any more.
#[test]
fn tidied_up() {
    let l = Lab::new("tidy");
    l.write("lib/x", "x");
    l.git("lib", &["init", "-q"]);
    let sh = l.sh();
    let store = std::fs::read_dir(&l.store).ok();
    assert!(store.is_none(), "nothing is there before the first point");
    let mut all = Vec::new();
    for round in 0..6 {
        for i in 0..450 {
            l.write(format!("d{}/{i}", i % 9), format!("{round} {i}"));
        }
        l.write("lib/x", format!("{round}"));
        all.push((sh.snapshot(&format!("round {round}")).unwrap(), look(&l.proj)));
    }
    let git_dir = std::fs::read_dir(&l.store).unwrap().flatten().next().unwrap().path();
    let loose = || walkdir::WalkDir::new(git_dir.join("objects")).min_depth(2).into_iter().flatten().filter(|e| e.path().extension().is_none() && e.file_type().is_file()).count();
    assert!(loose() > 2000, "{}", loose());
    // while somebody else is at it, a job that wants the store gets it at once
    let t = std::thread::scope(|s| {
        s.spawn(|| Shadow::tidy(&l.store, Some(&sh)));
        std::thread::sleep(std::time::Duration::from_millis(60));
        let t = std::time::Instant::now();
        l.write("d1/1", "while it is tidied");
        l.sh().snapshot("in between").unwrap();
        t.elapsed()
    });
    assert!(t.as_secs() < 3, "{t:?}");
    Shadow::tidy(&l.store, Some(&sh));
    let why = || std::process::Command::new("git").arg("--git-dir").arg(&git_dir).args(["repack", "-a", "-d"]).output().map(|o| format!("{} {}{}", o.status, String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)));
    let left = || std::fs::read_dir(&git_dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect::<Vec<_>>();
    assert!(loose() < 100, "{} aren't packed; there: {:?}; by hand: {:?}, then {}", loose(), left(), why(), loose());
    for (p, was) in all.iter().rev() {
        sh.restore(p).unwrap();
        assert_eq!(differ(was, &look(&l.proj)), None);
    }
    // of nobody's concern for a hundred days
    let old = l.store.join("0123456789abcdef");
    std::fs::create_dir_all(old.join("objects")).unwrap();
    for f in ["HEAD", "chuck.lock"] {
        std::fs::write(old.join(f), "").unwrap();
        let long_ago = std::time::SystemTime::now() - std::time::Duration::from_secs(100 * 86_400);
        std::fs::File::options().write(true).open(old.join(f)).unwrap().set_modified(long_ago).unwrap();
    }
    std::fs::write(l.store.join("something else"), "").unwrap();
    Shadow::tidy(&l.store, None);
    assert!(!old.exists() && git_dir.exists() && l.store.join("something else").exists());
}

/// How long it takes in a big project (`--ignored --nocapture`; CHUCK_UNDO_BIG: so many files).
#[test]
#[ignore]
fn how_long() {
    let l = Lab::new("long");
    let n: usize = std::env::var("CHUCK_UNDO_BIG").ok().and_then(|v| v.parse().ok()).unwrap_or(20_000);
    for i in 0..n {
        l.write(format!("src/m{}/p{}/file{i}.rs", i % 40, i % 12), format!("// {i}\n{}", "let x = 1;\n".repeat(i % 200)));
    }
    let time = |what: &str, f: &mut dyn FnMut()| {
        let t = std::time::Instant::now();
        f();
        println!("{what:<28} {:>6} ms", t.elapsed().as_millis());
    };
    let sh = l.sh();
    let mut first = String::new();
    time("the first snapshot", &mut || first = sh.snapshot("one").unwrap());
    time("nothing changed", &mut || assert_eq!(sh.snapshot("two").unwrap(), first));
    l.write("src/m1/p1/file1.rs", "changed");
    time("one file changed", &mut || assert_ne!(sh.snapshot("three").unwrap(), first));
    time("is it as it was?", &mut || assert!(!sh.is_as_it_was(&first)));
    time("a diff", &mut || assert!(sh.diff_since(&first, 10_000).unwrap().contains("+changed")));
    time("one file back", &mut || { sh.restore(&first).unwrap(); });
    std::fs::remove_dir_all(l.proj.join("src")).unwrap();
    time("everything back", &mut || { sh.restore(&first).unwrap(); });
    time("the next job's first", &mut || { l.sh().snapshot("next").unwrap(); });
    time("packed", &mut || Shadow::tidy(&l.store, Some(&sh)));
    time("the next job's first, packed", &mut || { l.sh().snapshot("next").unwrap(); });
}

// ── mayhem ─────────────────────────────────────────────────────────────

struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as usize % n.max(1)
    }
    fn of<'a, T>(&mut self, l: &'a [T]) -> &'a T {
        &l[self.roll(l.len())]
    }
}

const NAMES: &[&[u8]] = &[b"a", b"b", b"src", b"lib", b"README.md", b"readme.md", b"[id].tsx", b"i.tsx", b"-x", b"new\nline", b"caf\xe9", "日本".as_bytes(), b"with space", b"run.bat", b"x.sh", b".env", b"db.sqlite3", b"keep",
                          b":w", b"*", b"trail ", b".hidden", b"conf.local", b"$HOME", b"a.b", b"Makefile", b"data"];

fn text(d: &mut Dice) -> Vec<u8> {
    match d.roll(8) {
        0 => Vec::new(),
        1 => b"one\r\ntwo\r\n".to_vec(),
        2 => b"mixed\r\nends\nhere\r".to_vec(),
        3 => (0..d.roll(3000)).map(|_| d.roll(256) as u8).collect(),
        4 => b"$Id$\n".to_vec(),
        5 => vec![b'z'; d.roll(60_000)],
        _ => format!("line {}\nline {}\n", d.roll(1000), d.roll(5)).into_bytes(),
    }
}

/// Some place in the project: often one that is there, not through a link.
fn place(d: &mut Dice, l: &Lab) -> PathBuf {
    let real = |p: &Path| p.ancestors().skip(1).take_while(|a| a.starts_with(&l.proj)).all(|a| a.symlink_metadata().is_ok_and(|m| m.is_dir()));
    if d.roll(3) > 0 {
        let all: Vec<PathBuf> = look(&l.proj).into_keys().filter(|p| !p.ends_with(".git")).collect();
        if !all.is_empty() {
            return l.proj.join(d.of(&all));
        }
    }
    loop {
        let mut p = l.proj.clone();
        for _ in 0..1 + d.roll(3) {
            p.push(OsStr::from_bytes(d.of(NAMES)));
        }
        // (its folders are made; one that is a file or a link is no place)
        let ok = p.ancestors().skip(1).take_while(|a| a.starts_with(&l.proj)).all(|a| a.symlink_metadata().map_or(true, |m| m.is_dir()));
        if ok {
            let _ = std::fs::create_dir_all(p.parent().unwrap());
            if real(&p) {
                return p;
            }
        }
    }
}

fn away(p: &Path) {
    if p.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        open_up(p);
        let _ = std::fs::set_permissions(p, PermissionsExt::from_mode(0o755));
        let _ = std::fs::remove_dir_all(p);
    } else {
        let _ = std::fs::remove_file(p);
    }
}

/// One thing a job, a person or a program might do. -> it, in words.
fn deed(d: &mut Dice, l: &Lab) -> String {
    let p = place(d, l);
    let is_dir = p.symlink_metadata().is_ok_and(|m| m.is_dir());
    let what = match d.roll(22) {
        0..=5 => {
            if is_dir { away(&p); }
            let _ = std::fs::remove_file(&p);
            std::fs::write(&p, text(d)).map_or("couldn't write", |()| "write")
        }
        6 => { use std::io::Write; if !is_dir { let _ = std::fs::File::options().append(true).open(&p).and_then(|mut f| f.write_all(b"more\n")); } "append" }
        7..=9 => { away(&p); "delete" }
        10 => { let to = place(d, l); if !to.starts_with(&p) && !p.starts_with(&to) { away(&to); let _ = std::fs::rename(&p, &to); } "move" }
        11 | 12 => { let _ = std::fs::create_dir_all(&p); "make a folder" }
        13 => {
            away(&p);
            let to = match d.roll(4) { 0 => l.outside.clone(), 1 => PathBuf::from("nowhere"), 2 => PathBuf::from("."), _ => l.outside.join("precious.txt") };
            let _ = symlink(to, &p);
            "link"
        }
        14 => { let file = p.symlink_metadata().is_ok_and(|m| m.is_file()); if file { let m = *d.of(&[0o600, 0o644, 0o755, 0o444, 0o700, 0o664]); let _ = std::fs::set_permissions(&p, PermissionsExt::from_mode(m)); } "rights of a file" }
        15 => { if is_dir { let m = *d.of(&[0o700, 0o755, 0o555, 0o775]); let _ = std::fs::set_permissions(&p, PermissionsExt::from_mode(m)); } "rights of a folder" }
        16 => { std::fs::write(l.proj.join(".gitignore"), d.of(&["", "*.local\n", ".env\n*.sqlite3\n", "data/\n", "/src\n", "*\n", "*\n!keep\n", "lib/\n.gitignore\n"])).ok(); "what git ignores" }
        17 => { std::fs::write(l.proj.join(".gitattributes"), d.of(&["", "* text=auto\n", "* text eol=crlf\n", "*.bat eol=lf\n* ident\n", "* filter=lfs\n"])).ok(); "how git writes" }
        18 if is_dir && !p.join(".git").exists() && std::fs::metadata(&p).is_ok_and(|m| m.permissions().mode() & 0o200 != 0) => {
            let git = |a: &[&str]| { let _ = Command::new("git").args(["-c", "commit.gpgsign=false", "-c", "core.hooksPath=/dev/null", "-c", "core.attributesFile=/dev/null"]).args(a).current_dir(&p).env_remove("GIT_DIR").output(); };
            git(&["init", "-q"]);
            if d.roll(2) == 0 {
                git(&["add", "-A"]);
                git(&["commit", "-qm", "x", "--allow-empty"]);
            }
            "a repository"
        }
        19 => { let q = place(d, l); let t = l.proj.join("swap-tmp"); if !q.starts_with(&p) && !p.starts_with(&q) { let _ = std::fs::rename(&p, &t).and_then(|()| std::fs::rename(&q, &p)).and_then(|()| std::fs::rename(&t, &q)); if t.symlink_metadata().is_ok() { let _ = std::fs::rename(&t, &p); } } "swap" }
        _ => { if !is_dir { let _ = std::fs::write(&p, text(d)); } "overwrite" }
    };
    format!("{what}: {:?}", p.strip_prefix(&l.proj).unwrap_or(&p))
}

/// A file, and a folder, that got capitals, on a disk that takes both names for the same one.
#[test]
fn capitals() {
    let l = Lab::new("capitals");
    // (a Mac's disk is one; on Linux `ciopfs` makes one, where there is such a program. It is to remember no name for a second,
    // as such a file system does by itself: a folder that is gone would still seem to be there)
    let (under, on) = (l.dir.join("under"), l.dir.join("on"));
    std::fs::create_dir_all(&under).and_then(|()| std::fs::create_dir_all(&on)).unwrap();
    let ignores = |d: &Path| std::fs::write(d.join("probe"), "").is_ok() && d.join("PROBE").exists();
    let mounted = !ignores(&l.dir) && Command::new("ciopfs").args(["-o", "entry_timeout=0,negative_timeout=0,attr_timeout=0"]).arg(&under).arg(&on).status().is_ok_and(|s| s.success());
    if !ignores(&on) {
        eprintln!("skipped: no such disk here");
        return;
    }
    let l = Lab { proj: on.join("proj"), store: l.store.clone(), outside: l.outside.clone(), dir: l.dir.clone() };
    std::fs::create_dir_all(&l.proj).unwrap();
    let words = || look(&l.proj).into_iter().filter_map(|(p, t)| if let Thing::File(_, b) = t { Some((p, String::from_utf8(b).unwrap())) } else { None }).collect::<Vec<_>>();
    let rename = |a: &str, b: &str| std::fs::rename(l.proj.join(a), l.proj.join("in-between")).and_then(|()| std::fs::rename(l.proj.join("in-between"), l.proj.join(b))).unwrap();
    l.write("readme.md", "my words");
    l.write("src/main.rs", "fn main() {}");
    l.write("other", "x");
    let (one, first) = (l.sh().snapshot("one").unwrap(), words());
    rename("readme.md", "README.md");
    rename("src", "Src");
    let (two, second) = (l.sh().snapshot("two").unwrap(), words());
    assert_ne!(first, second);
    for (sha, was) in [(&one, &first), (&two, &second), (&one, &first), (&one, &first), (&two, &second)] {
        l.sh().restore(sha).unwrap();
        assert_eq!(&words(), was);
    }
    if mounted {
        assert!([&["fusermount", "-u"][..], &["fusermount3", "-u"], &["umount"]].iter().any(|c| Command::new(c[0]).args(&c[1..]).arg(&on).status().is_ok_and(|s| s.success())));
    }
    let _ = std::fs::remove_dir_all(&l.dir);
}

/// Anything, in any order; then back to any point, forth, and back to another.
#[test]
fn mayhem() {
    let env = |k: &str, d: u64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let (first, seeds) = (env("CHUCK_UNDO_SEED", 1), env("CHUCK_UNDO_SEEDS", 24));
    let next = std::sync::atomic::AtomicU64::new(first);
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| loop {
                let seed = next.fetch_add(1, Ordering::SeqCst);
                if seed >= first + seeds { break }
                one_mayhem(seed);
            });
        }
    });
}

fn one_mayhem(seed: u64) {
    let mut d = Dice(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1);
    let l = Lab::new(&format!("mayhem{seed}"));
    let sh = l.sh();
    let mut points: Vec<(String, Picture)> = Vec::new();
    let mut story: Vec<String> = Vec::new();
    for _ in 0..20 {
        story.push(deed(&mut d, &l));
    }
    for round in 0..7 {
        for _ in 0..2 {
            for _ in 0..d.roll(14) {
                story.push(deed(&mut d, &l));
            }
            let was = look(&l.proj);
            let p = sh.snapshot(&format!("round {round}")).unwrap_or_else(|e| panic!("seed {seed}, {story:#?}\nsnapshot: {e}"));
            story.push(format!("— point {}", points.len()));
            points.push((p, was));
        }
        for _ in 0..d.roll(10) {
            story.push(deed(&mut d, &l));
        }
        // (a job may write through a link into the folder next to it; an undo never does)
        let (now, near) = (look(&l.proj), look(&l.outside));
        let i = d.roll(points.len());
        story.push(format!("— back to point {i}"));
        let tell = |story: &[String], what: &str, e: String| -> ! { panic!("seed {seed}, {what}: {e}\n{}\nkept in {}", story.iter().rev().take(40).rev().cloned().collect::<Vec<_>>().join("\n"), l.dir.display()) };
        let (before, _) = sh.restore(&points[i].0).unwrap_or_else(|e| tell(&story, "back", e.to_string()));
        // (the .git of a repository isn't Chuck's to bring back: only what was put away for it comes back)
        let plain = |p: &Picture| p.iter().filter(|(p, _)| !p.ends_with(".git")).map(|(p, t)| (p.clone(), t.clone())).collect::<Picture>();
        if let Some(x) = differ(&plain(&points[i].1), &plain(&look(&l.proj))) { tell(&story, "back", x) }
        if d.roll(2) == 0 {
            story.push("— and forth".into());
            sh.restore(&before).unwrap_or_else(|e| tell(&story, "forth", e.to_string()));
            if let Some(x) = differ(&plain(&now), &plain(&look(&l.proj))) { tell(&story, "forth", x) }
        }
        if let Some(x) = differ(&near, &look(&l.outside)) { tell(&story, "next to it", x) }
    }
}
