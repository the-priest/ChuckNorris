//! install.sh as people meet it: piped into whatever `sh` is, with few tools about, over a connection that breaks
//! off, on a disk that is full. The site it downloads from is here, and the Chuck it puts in place is a stand-in.
#![cfg(target_os = "linux")]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

/// What the site does with a file.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Site {
    Well,
    /// It sends half of an archive and is gone.
    Cut,
    /// It sends something else of the same length.
    Other,
    /// It has a bad day.
    Down,
    /// There is no such thing.
    Empty,
}

struct Lab {
    dir: PathBuf,
    site: Arc<Mutex<Site>>,
    asked: Arc<Mutex<Vec<String>>>,
    port: u16,
}

impl Drop for Lab {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn sh(script: &str) -> String {
    let o = Command::new("bash").args(["-c", script]).output().unwrap();
    assert!(o.status.success(), "{script}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).trim().into()
}

/// A stand-in that knows what install.sh asks a Chuck.
fn chuck(dir: &Path, says: &str) {
    std::fs::create_dir_all(dir.join("assets")).unwrap();
    std::fs::write(dir.join("chuck"), format!("#!/bin/sh\ncase \"$1\" in version) echo '{says}' ;; voice) exit 0 ;; esac\n")).unwrap();
    std::fs::set_permissions(dir.join("chuck"), PermissionsExt::from_mode(0o755)).unwrap();
    for s in ["", "-256", "-128", "-64", "-48", "-32"] {
        std::fs::write(dir.join(format!("assets/chucknorris-icon{s}.png")), "png").unwrap();
    }
}

impl Lab {
    fn new(name: &str) -> Lab {
        // (a home with a space, a quote and letters of its own)
        let dir = std::env::temp_dir().join(format!("chuck-install-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for d in ["site", "bin", "ho me's über"] {
            std::fs::create_dir_all(dir.join(d)).unwrap();
        }
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let (site, asked) = (Arc::new(Mutex::new(Site::Well)), Arc::new(Mutex::new(vec![])));
        let (s, a, files) = (site.clone(), asked.clone(), dir.join("site"));
        std::thread::spawn(move || {
            for c in l.incoming().flatten() {
                serve(c, *s.lock().unwrap(), &a, &files);
            }
        });
        let lab = Lab { dir, site, asked, port };
        lab.publish("19.0.0", COMMIT, &["window", "terminal"]);
        lab.tools(&["curl"]);
        lab
    }

    fn home(&self) -> PathBuf {
        self.dir.join("ho me's über")
    }

    /// A new version on the site.
    fn publish(&self, version: &str, commit: &str, kinds: &[&str]) {
        let site = self.dir.join("site");
        let mut latest = format!("commit {commit}\nversion {version}\n");
        for kind in kinds {
            let d = self.dir.join("make").join(kind);
            chuck(&d, &if *kind == "window" { format!("chuck {version}") } else { format!("chuck {version} ({kind})") });
            let name = format!("chuck-{kind}-{}-{}.tar.gz", std::env::consts::ARCH, &commit[..12]);
            latest += &format!("{}  {name}\n", sh(&format!("cd '{}' && tar -czf '{}/{name}' . && sha256sum < '{}/{name}' | cut -d' ' -f1", d.display(), site.display(), site.display())));
        }
        std::fs::write(site.join("latest"), latest).unwrap();
    }

    /// Only these, and what every system has, are found.
    fn tools(&self, more: &[&str]) {
        let bin = self.dir.join("bin");
        let _ = std::fs::remove_dir_all(&bin);
        std::fs::create_dir_all(&bin).unwrap();
        let every = ["sh", "cat", "cp", "mv", "rm", "mkdir", "mktemp", "chmod", "touch", "sed", "grep", "head", "tail", "cut", "tr", "wc", "sort", "id", "uname", "date", "ls", "find", "awk", "sleep",
            "basename", "dirname", "readlink", "tar", "gzip", "sha256sum", "env", "ps", "ln", "id"];
        for t in every.iter().chain(more) {
            if let Some(at) = ["/usr/bin", "/bin", "/usr/local/bin"].iter().map(|d| Path::new(d).join(t)).find(|p| p.exists()) {
                let _ = std::os::unix::fs::symlink(at, bin.join(t));
            }
        }
    }

    /// -> (what it says, whether it says it worked)
    fn install(&self, shell: &[&str], more: &[(&str, &str)]) -> (String, bool) {
        let script = std::fs::File::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../install.sh")).unwrap();
        let mut c = Command::new(shell[0]);
        c.args(&shell[1..]).env_clear().env("HOME", self.home()).env("PATH", self.dir.join("bin")).env("LANG", "C.UTF-8").env("NO_PROXY", "127.0.0.1").env("CHUCK_DEPS", "0")
            .env("CHUCK_VOICE", "0").env("CHUCK_CAMOUFOX", "0").env("CHUCK_WINDOW", "1").env("CHUCK_BUILDS", format!("http://127.0.0.1:{}", self.port)).env("CHUCK_REPO", "nobody/nothing")
            .envs(more.iter().copied()).current_dir(&self.dir).stdin(script);
        let o = c.output().unwrap();
        let said = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
        // whatever happened: it cleans up, and no shell complains about the script itself
        let data = self.home().join(".local/share/chucknorris");
        let left: Vec<_> = std::fs::read_dir(&data).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| n.starts_with(".install")).collect();
        assert!(left.is_empty(), "left behind: {left:?}\n{said}");
        for bad in ["not found\n", "parameter not set", "unbound variable", "yntax error", "Bad substitution", "bad substitution", "nexpected operator", "not permitted in"] {
            assert!(!said.contains(bad), "{shell:?}: {bad}\n{said}");
        }
        (said, o.status.success())
    }

    fn installed(&self) -> String {
        let o = Command::new(self.home().join(".local/bin/chuck")).arg("version").output();
        o.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string()).unwrap_or_default()
    }

    fn set(&self, s: Site) {
        *self.site.lock().unwrap() = s;
        self.asked.lock().unwrap().clear();
    }

    fn asked(&self) -> String {
        self.asked.lock().unwrap().join(" ")
    }
}

fn serve(mut c: std::net::TcpStream, site: Site, asked: &Mutex<Vec<String>>, files: &Path) {
    let mut b = [0; 4096];
    let Ok(n) = c.read(&mut b) else { return };
    let said = String::from_utf8_lossy(&b[..n]).into_owned();
    let path = said.split_whitespace().nth(1).unwrap_or("/").trim_start_matches('/').to_string();
    asked.lock().unwrap().push(path.clone());
    let file = std::fs::read(files.join(&path)).ok().filter(|_| site != Site::Empty);
    let archive = path.ends_with(".gz");
    let answer = |c: &mut std::net::TcpStream, code: &str, len: usize, body: &[u8]| {
        let _ = c.write_all(format!("HTTP/1.1 {code}\r\nContent-Length: {len}\r\nConnection: close\r\n\r\n").as_bytes()).and_then(|()| c.write_all(body));
    };
    match (site, file) {
        (Site::Down, _) => answer(&mut c, "503 Service Unavailable", 0, b""),
        (_, None) => answer(&mut c, "404 Not Found", 0, b""),
        (Site::Cut, Some(f)) if archive => answer(&mut c, "200 OK", f.len(), &f[..f.len() / 2]),
        (Site::Other, Some(f)) if archive => answer(&mut c, "200 OK", f.len(), &vec![b'x'; f.len()]),
        (_, Some(f)) => answer(&mut c, "200 OK", f.len(), &f),
    }
}

fn shells() -> Vec<Vec<&'static str>> {
    let mut v = vec![vec!["/bin/sh"], vec!["/bin/bash"], vec!["/bin/bash", "--posix"]];
    for more in [vec!["/bin/dash"], vec!["/bin/busybox", "sh"], vec!["/bin/zsh", "--emulate", "sh"], vec!["/bin/ksh"]] {
        if Path::new(more[0]).exists() {
            v.push(more);
        }
    }
    v
}

#[test]
fn it_installs_and_updates_with_any_shell_and_either_downloader() {
    for (i, shell) in shells().into_iter().enumerate() {
        let l = Lab::new(&format!("any{i}"));
        l.tools(if i % 2 == 0 { &["curl"] } else { &["wget"] });
        let (said, ok) = l.install(&shell, &[]);
        assert!(ok && l.installed() == "chuck 19.0.0", "{shell:?}\n{said}");
        let home = l.home();
        for f in [".local/bin/chucknorris", ".local/share/applications/org.thepriest.chucknorris.desktop", ".local/share/icons/hicolor/512x512/apps/org.thepriest.chucknorris.png", ".local/share/chucknorris/rust-commit"] {
            assert!(home.join(f).is_file(), "{f} is missing\n{said}");
        }
        // the menu entry opens it, in a home like this one too
        let entry = std::fs::read_to_string(home.join(".local/share/applications/org.thepriest.chucknorris.desktop")).unwrap();
        let exec = entry.lines().find_map(|l| l.strip_prefix("Exec=")).unwrap();
        assert!(exec.starts_with('"') && exec.ends_with("\" %F"), "a home with a space in it, and it takes files: {exec}");
        assert_eq!(sh(&format!("'{}' version", home.join(".local/bin/chucknorris").display().to_string().replace('\'', "'\\''"))), "chuck 19.0.0");

        // once more: nothing is downloaded that is there
        l.set(Site::Well);
        let (said, ok) = l.install(&shell, &[]);
        assert!(ok && !l.asked().contains(".gz") && said.contains("you have the newest"), "{shell:?} {}\n{said}", l.asked());
        // nor when only the project's papers changed: the same number is the same Chuck
        l.publish("19.0.0", "00000000000000000000fedcba98765432100000", &["window", "terminal"]);
        l.set(Site::Well);
        let (said, ok) = l.install(&shell, &[]);
        assert!(ok && !l.asked().contains(".gz") && said.contains("you have the newest"), "{shell:?} {}\n{said}", l.asked());
        // a new version
        l.publish("19.0.1", "fedcba9876543210fedcba9876543210fedcba98", &["window", "terminal"]);
        let (said, ok) = l.install(&shell, &[]);
        assert!(ok && l.installed() == "chuck 19.0.1", "{shell:?}\n{said}");
        assert!(!said.contains("make it executable"), "{said}");
    }
}

/// "Ask Chuck" in the file managers there are and in no others, each a file of its own; what is clicked is what Chuck gets.
#[test]
fn ask_chuck_is_on_the_right_mouse_button() {
    let l = Lab::new("menus");
    let home = l.home();
    let (bin, launch) = (home.join("managers"), home.join(".local/bin/chucknorris"));
    for f in ["nautilus", "dolphin", "pcmanfm-qt"].map(|p| bin.join(p)).iter().chain([&launch]) {
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, "#!/bin/sh\nfor a in \"$@\"; do echo \"[$a]\"; done\n").unwrap();
        std::fs::set_permissions(f, PermissionsExt::from_mode(0o755)).unwrap();
    }
    let put = || {
        let o = Command::new(env!("CARGO_BIN_EXE_chuck")).args(["settle", "menus"]).arg(&launch).env_clear().env("HOME", &home).env("PATH", &bin).output().unwrap();
        assert!(o.status.success() && o.stdout.is_empty() && o.stderr.is_empty(), "{o:?}");
    };
    put();
    let data = home.join(".local/share");
    let (script, kde, action) = (data.join("nautilus/scripts/Ask Chuck"), data.join("kio/servicemenus/chuck.desktop"), data.join("file-manager/actions/chuck.desktop"));
    let when = |p: &Path| std::fs::metadata(p).unwrap().modified().unwrap();
    let first = [&script, &kde, &action].map(|p| when(p));
    // (Chuck looks in the system's own folders, too)
    for (program, at) in [("nemo", data.join("nemo")), ("thunar", data.join("Thunar")), ("caja", home.join(".config/caja"))] {
        assert_eq!(at.exists(), ["/usr/bin", "/usr/local/bin", "/bin"].iter().any(|d| Path::new(d).join(program).exists()), "{program}");
    }
    // (KDE runs only what may be run, too)
    assert_eq!(std::fs::metadata(&kde).unwrap().permissions().mode() & 0o777, 0o755);
    let o = Command::new(&script).args(["one file.txt", "it's.txt"]).current_dir(&home).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&o.stdout), "[open]\n[one file.txt]\n[it's.txt]\n", "{o:?}");
    // the line of a menu file, read as a desktop reads it: what a string means there, then its own quotes
    for f in [&kde, &action] {
        let t = std::fs::read_to_string(f).unwrap();
        let line = t.lines().find_map(|l| l.strip_prefix("Exec=")).unwrap().replace("\\\\", "\\");
        let quoted = line.strip_prefix('"').and_then(|l| l.strip_suffix("\" open %F")).unwrap_or_else(|| panic!("{line}"));
        let mut path = String::new();
        let mut letters = quoted.chars();
        while let Some(c) = letters.next() {
            path.push(if c == '\\' { letters.next().unwrap() } else { c });
        }
        assert_eq!(path.replace("%%", "%"), launch.display().to_string());
    }
    // again: what is right already isn't written again
    std::thread::sleep(std::time::Duration::from_millis(20));
    put();
    assert_eq!([&script, &kde, &action].map(|p| when(p)), first);
}

#[test]
fn when_the_download_goes_wrong_what_was_there_stays() {
    for (site, word) in [(Site::Cut, "broke off"), (Site::Other, "checksum"), (Site::Down, "can't be reached")] {
        for tool in ["curl", "wget"] {
            let l = Lab::new(&format!("bad-{site:?}-{tool}"));
            l.tools(&[tool]);
            // (a first time: nothing is half there)
            l.set(site);
            let (said, ok) = l.install(&["/bin/sh"], &[]);
            assert!(!ok && said.contains(word) && l.installed().is_empty(), "{site:?} {tool}\n{said}");
            assert!(!l.home().join(".local/bin/chucknorris").exists(), "a command that opens nothing");
            assert!(!said.contains("getting Chuck's source"), "nobody asked for ten minutes of building\n{said}");
            // an update: the old one goes on working, and the next try gets it
            l.set(Site::Well);
            assert!(l.install(&["/bin/sh"], &[]).1);
            l.publish("19.0.1", "fedcba9876543210fedcba9876543210fedcba98", &["window", "terminal"]);
            l.set(site);
            let (said, ok) = l.install(&["/bin/sh"], &[]);
            assert!(!ok && l.installed() == "chuck 19.0.0", "{site:?} {tool}\n{said}");
            l.set(Site::Well);
            let (said, ok) = l.install(&["/bin/sh"], &[]);
            assert!(ok && l.installed() == "chuck 19.0.1", "{site:?} {tool}\n{said}");
        }
    }
}

#[test]
fn it_says_what_is_missing() {
    let l = Lab::new("missing");
    l.tools(&[]);
    let (said, ok) = l.install(&["/bin/sh"], &[]);
    assert!(!ok && said.contains("curl or wget"), "{said}");
    l.tools(&["curl"]);
    std::fs::remove_file(l.dir.join("bin/tar")).unwrap();
    let (said, ok) = l.install(&["/bin/sh"], &[]);
    assert!(!ok && said.contains("needs tar and gzip"), "{said}");
    // a home nobody may write to
    l.tools(&["curl"]);
    let (said, ok) = l.install(&["/bin/sh"], &[("HOME", "/proc/1/fdinfo")]);
    assert!(!ok && said.contains("can't write to"), "{said}");
}

/// The window can't start here (no GTK, too old a C library): the terminal one does everything too.
#[test]
fn a_window_that_does_not_start_is_not_put_in_place() {
    let l = Lab::new("nostart");
    let d = l.dir.join("make/window");
    std::fs::write(d.join("chuck"), "#!/bin/sh\necho 'chuck: libgtk-4.so.1: cannot open shared object file' >&2\nexit 127\n").unwrap();
    let site = l.dir.join("site");
    let name = format!("chuck-window-{}-{}.tar.gz", std::env::consts::ARCH, &COMMIT[..12]);
    let sum = sh(&format!("cd '{}' && tar -czf '{}/{name}' . && sha256sum < '{}/{name}' | cut -d' ' -f1", d.display(), site.display(), site.display()));
    let latest = std::fs::read_to_string(site.join("latest")).unwrap();
    let latest: Vec<String> = latest.lines().map(|l| if l.ends_with(&name) { format!("{sum}  {name}") } else { l.into() }).collect();
    std::fs::write(site.join("latest"), latest.join("\n") + "\n").unwrap();
    let (said, ok) = l.install(&["/bin/sh"], &[]);
    assert!(ok && l.installed() == "chuck 19.0.0 (terminal)", "{said}");
    assert!(!l.home().join(".local/share/applications/org.thepriest.chucknorris.desktop").exists(), "no menu entry for what has no window\n{said}");
}

/// An open window of the Chuck it replaces is closed. Every other program is left alone, also one called chuck.
#[test]
fn only_the_window_it_replaces_is_closed() {
    let l = Lab::new("windows");
    let (here, elsewhere) = (l.home().join(".local/bin"), l.dir.join("elsewhere"));
    // (a program called chuck that waits: a plain shell, listening to nobody)
    let start = |dir: &Path, args: &[&str]| {
        std::fs::create_dir_all(dir).unwrap();
        if !dir.join("chuck").exists() {
            std::fs::copy("/bin/sh", dir.join("chuck")).unwrap();
        }
        Command::new(dir.join("chuck")).args(args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap()
    };
    let (mut window, mut job, mut other) = (start(&here, &[]), start(&here, &["-s"]), start(&elsewhere, &[]));
    std::thread::sleep(std::time::Duration::from_millis(100));
    let (said, ok) = l.install(&["/bin/sh"], &[]);
    std::thread::sleep(std::time::Duration::from_millis(200));
    let ends = [&mut window, &mut job, &mut other].map(|c| {
        let gone = c.try_wait().unwrap().is_some();
        let _ = c.kill();
        let _ = c.wait();
        gone
    });
    assert!(ok && l.installed() == "chuck 19.0.0", "{said}");
    assert_eq!(ends, [true, false, false], "closed: the window, a job in a terminal, one from somewhere else\n{said}");
    assert!(said.contains("closed the Chuck window that was open"), "{said}");
}

/// Stopped in the middle, at any moment: what is there works.
#[test]
fn stopped_at_any_moment_there_is_a_whole_chuck_or_none() {
    let l = Lab::new("stopped");
    let mut whole = 0;
    for i in 0..24u64 {
        if i % 2 == 0 {
            let (v, c) = (format!("19.0.{i}"), format!("{i:040x}"));
            l.publish(&v, &c, &["window", "terminal"]);
        }
        let script = std::fs::File::open(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../install.sh")).unwrap();
        let mut c = Command::new("/bin/sh").env_clear().env("HOME", l.home()).env("PATH", l.dir.join("bin")).env("NO_PROXY", "127.0.0.1").env("CHUCK_DEPS", "0").env("CHUCK_VOICE", "0")
            .env("CHUCK_CAMOUFOX", "0").env("CHUCK_WINDOW", "1").env("CHUCK_BUILDS", format!("http://127.0.0.1:{}", l.port)).env("CHUCK_REPO", "nobody/nothing").current_dir(&l.dir)
            .stdin(script).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(12 * i));
        // SAFETY: the process was started here and hasn't been waited for
        unsafe { libc::kill(c.id() as i32, if i % 3 == 0 { libc::SIGTERM } else { libc::SIGKILL }) };
        let _ = c.wait();
        if l.home().join(".local/bin/chuck").exists() {
            whole += 1;
            assert!(l.installed().starts_with("chuck 19.0."), "round {i}: {:?}", l.installed());
        }
    }
    assert!(whole > 0, "never got as far as that");
    // and then it installs, and what the killed ones left is gone some day
    std::fs::remove_dir_all(l.home().join(".local/share/chucknorris")).unwrap();
    assert!(l.install(&["/bin/sh"], &[]).1);
}
