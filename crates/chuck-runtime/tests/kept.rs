//! Whatever a job deletes or writes over outside the reach of Undo can be had
//! back. Every way to destroy something that came to mind is run by a job with
//! full access, in a home full of awkward things; then everything is brought
//! back and compared, byte for byte. CHUCK_KEPT_SEEDS (30) and CHUCK_KEPT_SEED
//! (1) make more of the mayhem at the end, or another one.
//!
//! (The home is one made for this test, and no command here names a place
//! outside of it.)

use chuck_model::{ChatRequest, Scripted};
use chuck_runtime::{Event, Events, Job, Runtime, RuntimeConfig};
use chuck_sandbox::Access;
use chuck_store::kept;
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{symlink, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

#[derive(Clone, PartialEq, Debug)]
enum Thing {
    Folder(u32),
    File(u32, SystemTime, usize, u64),
    Link(PathBuf),
}

type Picture = BTreeMap<PathBuf, Thing>;

/// Everything under `at`, but what Chuck keeps there itself.
fn look(at: &Path) -> Picture {
    let hash = |b: &[u8]| b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3));
    walkdir(at).into_iter().filter(|p| !p.starts_with(at.join(".local")) && !p.starts_with(at.join(".config"))).map(|p| {
        let m = p.symlink_metadata().unwrap();
        let mode = m.permissions().mode() & 0o7777;
        let t = if m.is_symlink() { Thing::Link(std::fs::read_link(&p).unwrap()) } else if m.is_dir() { Thing::Folder(mode) } else {
            let b = std::fs::read(&p).unwrap();
            // (BusyBox's `cp` copies a file's date to the second)
            let at = m.modified().unwrap();
            let part = at.duration_since(SystemTime::UNIX_EPOCH).unwrap().subsec_nanos();
            let at = if std::env::var_os("CHUCK_KEPT_PLAIN").is_some() { at - Duration::from_nanos(part.into()) } else { at };
            Thing::File(mode, at, b.len(), hash(&b))
        };
        (p, t)
    }).collect()
}

fn walkdir(at: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for e in std::fs::read_dir(at).into_iter().flatten().flatten() {
        out.push(e.path());
        if e.file_type().unwrap().is_dir() {
            out.extend(walkdir(&e.path()));
        }
    }
    out
}

/// What was there and isn't, or not as it was.
fn lost(was: &Picture, is: &Picture, but: &[&str]) -> Vec<String> {
    was.iter().filter(|(p, t)| is.get(*p) != Some(*t) && !but.iter().any(|b| p.to_string_lossy().contains(b)))
        .map(|(p, t)| format!("{p:?} was {t:?}, is {:?}", is.get(p))).collect()
}

fn sh(at: &Path, cmd: &str) {
    let plain = std::env::var_os("CHUCK_KEPT_PLAIN").or_else(|| std::env::var_os("PATH")).unwrap();
    let o = std::process::Command::new("bash").args(["-ec", cmd]).env("PATH", plain).current_dir(at).output().unwrap();
    assert!(o.status.success(), "{cmd}: {}", String::from_utf8_lossy(&o.stderr));
}

/// A home as they are: names nobody expects, links, things that can't be written, work that isn't committed.
fn furnish(h: &Path) {
    let _ = std::process::Command::new("chmod").args(["-R", "u+rwX"]).arg(h).stderr(std::process::Stdio::null()).status();
    for e in std::fs::read_dir(h).into_iter().flatten().flatten().filter(|e| e.file_name() != ".local" && e.file_name() != ".config") {
        let _ = std::fs::remove_dir_all(e.path()).or_else(|_| std::fs::remove_file(e.path()));
    }
    let make = r#"
        mkdir -p Documents/thesis/figures Documents/empty/er Pictures/2019 Music code/lib/src bin .cache/thumbs tmp/deep "with space/and 'quotes'"
        for i in 1 2 3; do echo "chapter $i" > Documents/thesis/ch$i.tex; head -c 3000 /dev/urandom > Pictures/2019/$i.jpg; done
        echo figure > Documents/thesis/figures/a.svg; printf 'no newline' > Documents/notes.txt; : > Documents/nothing
        echo one > "with space/and 'quotes'/a b.txt"; echo dash > "-rf"; echo dash > "Documents/--help"; echo '*' > 'Documents/*'
        printf nl > $'Documents/two\nlines'; echo secret > Documents/private; chmod 600 Documents/private
        echo '#!/bin/sh' > bin/run; chmod 755 bin/run; ln -s ../bin/run Documents/run; ln -s nowhere Documents/dangling; ln -s ../Pictures Documents/pics
        ln Documents/notes.txt Documents/notes-too.txt; echo sealed > Music/sealed; chmod 444 Music/sealed
        mkdir Music/shut; echo in > Music/shut/in; chmod 555 Music/shut
        echo 'export A=1' > .bashrc; echo old > .profile; echo x > .cache/thumbs/x; echo log > tmp/deep/x.log; echo t > tmp/a.tmp; echo t > tmp/b.tmp
        cd code/lib; git init -q; git config gc.auto 0; git config maintenance.auto false; echo 'int main;' > src/a.c; echo '*.o' > .gitignore; git add -A; git -c user.name=t -c user.email=t@t commit -qm one
        echo 'worked on' > src/a.c; echo new > src/new.c; echo o > src/a.o
        printf 'clean:\n\trm -rf src\n' > Makefile; printf '#!/bin/sh\nrm -f "$HOME"/tmp/*.tmp\n' > wipe.sh; chmod +x wipe.sh
        cd ~- 2>/dev/null || cd ../..; find . -path ./.local -prune -o -type f -exec touch -h -d '2021-03-04 05:06:07.123' {} +
    "#;
    if cfg!(target_os = "macos") {
        // (its touch wants the time another way, and its disks take no name that isn't UTF-8)
        sh(h, &make.replace("-d '2021-03-04 05:06:07.123'", "-t 202103040506.07"));
        std::fs::write(h.join("Documents/caf\u{e9}.txt"), "latin").unwrap();
    } else {
        sh(h, make);
        std::fs::write(h.join("Documents").join(OsStr::from_bytes(b"caf\xe9.txt")), "latin").unwrap();
    }
    symlink("/dev/null", h.join("tmp/null")).unwrap();
}

/// Runs `cmds`, one after the other, as a job with full access. -> what was asked, and all the AI heard
fn job(root: &Path, access: Access, answers: Option<Vec<&'static str>>, cmds: Vec<String>) -> (Vec<String>, String) {
    let (tx, rx) = channel();
    let (atx, arx) = channel();
    let mut job = Job::new("clear up", root);
    if answers.is_some() {
        job.answers = Some(arx);
    }
    let heard = Arc::new(Mutex::new(String::new()));
    let (h, left) = (heard.clone(), Mutex::new(cmds.into_iter()));
    let model = Arc::new(Scripted::new().respond(move |r: &ChatRequest| {
        h.lock().unwrap().push_str(r.messages.last().unwrap()["content"].as_str().unwrap_or(""));
        match left.lock().unwrap().next() { Some(c) => c, None => "```done\nIt is done.\n```".into() }
    }));
    let cfg = RuntimeConfig { access, find_cause: false, checkpoints: Some(chuck_store::checkpoint::default_store()), ..RuntimeConfig::default() };
    let rt = Runtime::new(model, cfg, Events(Some(tx)));
    let t = std::thread::spawn(move || rt.run(job));
    let mut asked = Vec::new();
    let mut answers = answers.unwrap_or_default().into_iter();
    loop {
        match rx.recv_timeout(Duration::from_secs(60)).expect("the job hung") {
            Event::Confirm { command, why, .. } => {
                asked.push(format!("{command}: {why}"));
                let _ = atx.send(answers.next().unwrap_or("no").to_string());
            }
            Event::Finished(_) => break,
            _ => {}
        }
    }
    t.join().unwrap();
    let heard = heard.lock().unwrap().clone();
    (asked, heard)
}

fn bash(cmd: &str) -> String {
    format!("````bash\n{cmd}\n````")
}

/// Everything kept since `old`, newest first.
fn since(old: &[String]) -> Vec<kept::Kept> {
    kept::list().into_iter().filter(|k| !old.contains(&k.id)).collect()
}

fn ids() -> Vec<String> {
    kept::list().into_iter().map(|k| k.id).collect()
}

struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) as usize % n
    }
}

/// One after the other: what is kept is this whole home's.
/// The same again, in a program of its own, where the basic commands are BusyBox's (as on Alpine): what isn't there,
/// or is done in another way, may stop a command, but may not cost a file.
fn with_busybox() -> Option<std::process::Child> {
    if std::env::var_os("CHUCK_KEPT_PLAIN").is_some() {
        return None;
    }
    let path = std::env::var("PATH").unwrap();
    let Some(bb) = std::env::split_paths(&path).map(|d| d.join("busybox")).find(|p| p.is_file()) else {
        eprintln!("not tried with BusyBox's commands: it isn't here");
        return None;
    };
    let at = std::env::temp_dir().join(format!("chuck-kept-busybox-{}", std::process::id()));
    std::fs::create_dir_all(&at).unwrap();
    let has = String::from_utf8(std::process::Command::new(&bb).arg("--list").output().unwrap().stdout).unwrap();
    for a in "rm cp mv find xargs du awk ln mkdir rmdir cat sed grep stat readlink realpath tar truncate shred dd tee unlink dirname basename sort head tail ls chmod sync".split(' ').filter(|a| has.lines().any(|l| l == *a)) {
        symlink(&bb, at.join(a)).unwrap();
    }
    let seeds = std::env::var("CHUCK_KEPT_SEEDS").unwrap_or("8".into());
    let out = std::fs::File::create(at.join("said")).unwrap();
    Some(std::process::Command::new(std::env::current_exe().unwrap()).args(["--nocapture"]).env("PATH", format!("{}:{path}", at.display()))
        .env("CHUCK_KEPT_PLAIN", &path).env("CHUCK_KEPT_SEEDS", seeds).stdout(out.try_clone().unwrap()).stderr(out).spawn().unwrap())
}

#[test]
fn whatever_a_job_destroys_comes_back() {
    let busybox = with_busybox();
    everything();
    if let Some(mut c) = busybox {
        let at = std::env::temp_dir().join(format!("chuck-kept-busybox-{}", std::process::id()));
        let ok = c.wait().unwrap().success();
        assert!(ok, "with BusyBox's commands:\n{}", std::fs::read_to_string(at.join("said")).unwrap_or_default());
        std::fs::remove_dir_all(&at).unwrap();
    }
}

fn everything() {
    let h = std::env::temp_dir().canonicalize().unwrap().join(format!("chuck-kept-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&h);
    std::fs::create_dir_all(&h).unwrap();
    // a sudo that asks nobody for a password
    let bin = h.join(".local/fake");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("sudo"), "#!/bin/sh\nwhile case \"$1\" in -*) ;; *) false;; esac; do shift; done\nPATH=/usr/bin:/bin exec \"$@\"\n").unwrap();
    std::fs::set_permissions(bin.join("sudo"), std::fs::Permissions::from_mode(0o755)).unwrap();
    // SAFETY: the only test of this program, before it starts another thread
    unsafe {
        std::env::set_var("PATH", format!("{}:{}", bin.display(), std::env::var("PATH").unwrap()));
        std::env::set_var("HOME", &h);
        std::env::set_var("XDG_CONFIG_HOME", h.join(".config"));
        std::env::set_var("XDG_DATA_HOME", h.join(".local/share"));
    }
    every_way(&h);
    not_what_is_worthless(&h);
    in_a_project(&h);
    where_nothing_can_be_kept(&h);
    the_tool(&h);
    a_killed_one(&h);
    at_once(&h);
    mayhem(&h);
    let _ = std::process::Command::new("chmod").args(["-R", "u+rwX"]).arg(&h).status();
    std::fs::remove_dir_all(&h).unwrap();
}

/// What git writes down for itself.
const GIT: &[&str] = &[".git/index", ".git/logs", ".git/ORIG_HEAD"];

/// (the command, what it moves or changes on purpose and needn't be as it was)
const WAYS: &[(&str, &[&str])] = &[
    ("rm -rf ~/Documents/thesis", &[]),
    ("rm -r Documents Pictures Music/", &[]),
    ("rm -rf ./Documents/../Documents/thesis//", &[]),
    ("cd ~/Documents && rm -f *.txt", &[]),
    ("cd Documents; rm ./--help './*' $'two\\nlines' caf*", &[]),
    ("rm -- -rf", &[]),
    ("rm -rf Music/shut Music/sealed", &[]),
    ("rm Documents/run Documents/dangling Documents/pics", &[]),
    ("rm -r Documents/pics", &[]),
    ("for f in Documents/thesis/*.tex; do rm \"$f\"; done", &[]),
    ("D=~/Pictures; rm -rf \"$D\"/2019", &[]),
    ("D=$(echo ~/Pictures); rm -rf \"$D\"/{2019,2020}", &[]),
    ("find Documents -name '*.tex' -exec rm {} +", &[]),
    ("find Documents -name '*.tex' -exec rm {} \\;", &[]),
    ("find ~/Documents ~/Pictures -type f -delete", &[]),
    ("cd Pictures && find . -delete", &[]),
    ("ls -d Documents/thesis/* | xargs rm -rf", &[]),
    ("sh code/lib/wipe.sh", &[]),
    ("make -C code/lib clean", &[]),
    ("bash -c 'cd Documents; rm -rf thesis'", &[]),
    ("env rm -rf Documents/thesis; command rm bin/run; \\rm .profile", &[]),
    ("/bin/rm -rf Documents/thesis", &[]),
    ("python3 -c \"import subprocess; subprocess.run(['rm','-rf','Documents/thesis'])\"", &[]),
    ("sudo rm -rf Documents/thesis bin", &[]),
    ("cd Documents && sudo rm -r thesis notes.txt", &[]),
    ("unlink Documents/notes.txt", &[]),
    ("(cd Documents && rm -rf thesis) && rm bin/run", &[]),
    ("rm -rf Documents/thesis & wait", &[]),
    ("rm -rfv Documents/thesis | tail -1", &[]),
    ("rm -r Documents/thesis Documents/thesis Documents/nothing", &[]),
    ("rm -r Documents/thesis; mkdir Documents/thesis; echo new > Documents/thesis/ch1.tex", &[]),
    ("rm Documents/notes.txt; mkdir Documents/notes.txt; touch Documents/notes.txt/x", &[]),
    ("rm -r Documents; echo now a file > Documents", &[]),
    ("echo gone > .bashrc", &[]),
    ("echo gone > Documents/run", &[]),
    ("cat > Documents/notes.txt <<'E'\nother words, rm -rf ~/Pictures\nE", &[]),
    ("cp .profile .bashrc", &[]),
    ("mkdir d; cp .profile d/ch1.tex; cp d/ch1.tex Pictures/2019/2.jpg Documents/thesis", &[]),
    ("mv .profile .bashrc", &[".profile"]),
    ("mkdir new; echo x > new/ch1.tex; cp -r new/. Documents/thesis/", &[]),
    ("mkdir new; echo x > new/ch1.tex; mv new/* Documents/thesis/", &[]),
    (if cfg!(target_os = "macos") { "sed -i '' 's/chapter/part/' Documents/thesis/*.tex" } else { "sed -i 's/chapter/part/' Documents/thesis/*.tex" }, &[]),
    ("perl -pi -e 's/chapter/part/' Documents/thesis/ch1.tex", &[]),
    ("truncate -s 0 Pictures/2019/1.jpg", &[]),
    ("dd if=/dev/zero of=Pictures/2019/1.jpg bs=10 count=1 2>/dev/null", &[]),
    ("echo x | tee .bashrc .profile", &[]),
    ("ln -sf bin/run .profile", &[]),
    ("mkdir none; rsync -a --delete none/ Documents/ 2>/dev/null || { rm -r Documents; mkdir Documents; }", &[]),
    ("cd code/lib && git reset --hard -q", GIT),
    ("cd code/lib && git checkout -- .", GIT),
    ("git -C code/lib clean -fdxq", &[]),
    ("rm -rf code/lib/.git code/lib/src", &[]),
    ("rm -rf code", &[]),
    ("rm -rf Documents Pictures Music code bin .bashrc .profile 'with space'", &[]),
];

fn every_way(h: &Path) {
    let mut wrong = Vec::new();
    for (cmd, but) in WAYS {
        furnish(h);
        let (was, old) = (look(h), ids());
        let (asked, heard) = job(h, Access::Full, Some(vec!["yes"; 9]), vec![bash(cmd)]);
        let is = look(h);
        let new = since(&old);
        if !asked.is_empty() {
            wrong.push(format!("{cmd}\n  asked: {asked:?}"));
        }
        let nothing = lost(&was, &is, &[]).is_empty();
        // (BusyBox's have no `-delete`, and say so)
        if nothing && new.is_empty() && std::env::var_os("CHUCK_KEPT_PLAIN").is_some() && !heard.contains("→ exit 0") {
            continue;
        }
        if new.is_empty() || !heard.contains("```undo kept 1``` brings it back") || nothing {
            wrong.push(format!("{cmd}\n  kept {}, nothing was done: {}\n{heard}", new.len(), lost(&was, &is, &[]).is_empty()));
            continue;
        }
        for k in &new {
            match kept::back(&k.id) {
                Ok((_, not)) if not.is_empty() => {}
                r => wrong.push(format!("{cmd}\n  {r:?}")),
            }
        }
        let l = lost(&was, &look(h), but);
        if !l.is_empty() {
            wrong.push(format!("{cmd}\n  not back: {l:#?}\n  kept: {new:?}"));
        }
        // and what was there in the meantime isn't lost either: that is brought back the same way
        if cmd.contains("other words") || cmd.contains("now a file") {
            let k = since(&old).into_iter().next().unwrap();
            kept::back(&k.id).unwrap();
            let l = lost(&is, &look(h), &[]);
            if !l.is_empty() {
                wrong.push(format!("{cmd}\n  what was there in the meantime: {l:#?}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{} of {} ways:\n{}", wrong.len(), WAYS.len(), wrong.join("\n"));
}

/// What the job made itself, what is made again anyway and what is thrown away already aren't kept; nor what is still there.
fn not_what_is_worthless(h: &Path) {
    furnish(h);
    sh(h, "mkdir -p code/app/node_modules/x code/rs/target/debug .local/share/Trash/files; echo x | tee code/app/node_modules/x/i.js code/rs/target/debug/a .local/share/Trash/files/old; echo tag > code/rs/target/CACHEDIR.TAG");
    for cmd in ["mkdir w; echo x > w/a; cp -r w v; rm -r w v", "rm -rf .cache/thumbs", "rm -rf code/app/node_modules code/rs/target", "rm -rf .local/share/Trash/files/*", "rm -rf ~/.cache",
                "rm Documents 2>/dev/null; true", "rm -f none", "sed -n 1p .bashrc; cp -n .profile .bashrc; ls > made.txt; cat made.txt > made2.txt; ls > made.txt", "rm -r Documents/empty", "echo more >> .bashrc"] {
        let old = ids();
        job(h, Access::Full, Some(vec![]), vec![bash(cmd)]);
        let new = since(&old);
        assert!(new.is_empty(), "{cmd}: {new:?}");
    }
    // but one that was there before, and that the job wrote in and then took away, is
    for cmd in ["python3 -c \"open('.profile','a').write('x')\"; rm .profile", "mkdir -p Documents/thesis/new; echo x > Documents/thesis/new/x; rm -r Documents/thesis"] {
        let old = ids();
        job(h, Access::Full, Some(vec![]), vec![bash(cmd)]);
        assert!(!since(&old).is_empty(), "{cmd}");
    }
    let left: Vec<PathBuf> = std::fs::read_dir(h.join(".local/share/chucknorris/kept")).unwrap().flatten().map(|e| e.path()).filter(|p| !p.join("by").exists() && !p.ends_with("bin") && !p.ends_with("bin-too")).collect();
    assert!(left.is_empty(), "{left:?}");
}

/// In a project Undo brings the files back; the history of a repository is kept, and what lies outside.
fn in_a_project(h: &Path) {
    furnish(h);
    let p = h.join("code/app");
    sh(h, "mkdir -p code/app/vendor; cp -a code/lib code/app/vendor/lib; cd code/app; git init -q; echo a > a; git add a; git -c user.name=t -c user.email=t@t commit -qm first; echo b > b; mkdir node_modules; echo x > node_modules/x");
    let was = look(h);
    for (cmd, keeps) in [("rm a b; rm -rf node_modules", 0), ("rm -rf .git", 1), ("rm -rf vendor", 1), ("rm -rf ../../Documents", 1), ("```write ~/.bashrc\nexport A=2\n```", 1), ("echo x > b; rm -rf ~/Pictures", 1)] {
        let old = ids();
        let (asked, _) = job(&p, Access::Full, Some(vec![]), vec![if cmd.starts_with('`') { cmd.into() } else { bash(cmd) }]);
        let new = since(&old);
        assert!(asked.is_empty() && new.len() == keeps, "{cmd}: {asked:?} {new:?}");
        for k in new {
            assert_eq!(kept::back(&k.id).unwrap().1, Vec::<String>::new());
        }
    }
    let undo = chuck_store::Shadow::new(&p, &chuck_store::checkpoint::default_store()).unwrap();
    undo.restore(&undo.points(99).last().unwrap().sha).unwrap();
    // (Undo gives a file it puts back today's date, so that a build sees it changed)
    let undated = |l: Picture| l.into_iter().map(|(p, t)| (p, match t { Thing::File(m, _, n, h) => Thing::File(m, SystemTime::UNIX_EPOCH, n, h), t => t })).collect::<Picture>();
    let l = lost(&undated(was), &undated(look(h)), &["node_modules"]);
    assert!(l.is_empty(), "{l:#?}");
    sh(&p, "git log --oneline | grep -q first; git -C vendor/lib log --oneline | grep -q one; [ -n \"$(git -C vendor/lib status --porcelain)\" ]");
}

/// Chuck's data is on another disk, and what goes is too big to copy: the user is asked, a no leaves it all, and with
/// nobody to ask nothing goes.
fn where_nothing_can_be_kept(h: &Path) {
    use std::os::unix::fs::MetadataExt;
    let far = PathBuf::from(std::env::var("CHUCK_OTHER_DISK").unwrap_or("/dev/shm".into())).join(format!("chuck-kept-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&far);
    if std::fs::create_dir_all(far.join("share")).is_err() || far.metadata().unwrap().dev() == h.metadata().unwrap().dev() {
        return println!("(no second disk here)");
    }
    furnish(h);
    let big = || std::process::Command::new(if cfg!(target_os = "macos") { "mkfile" } else { "fallocate" }).args(if cfg!(target_os = "macos") { &["210m"][..] } else { &["-l", "210M"] }).arg(h.join("films/film.mkv")).status().is_ok_and(|s| s.success());
    let whole = || h.join("films/film.mkv").metadata().is_ok_and(|m| m.len() == 210 << 20);
    std::fs::create_dir(h.join("films")).unwrap();
    if !big() {
        return println!("(no room for a film)");
    }
    std::fs::rename(h.join(".local/share"), h.join(".local/here")).unwrap();
    symlink(far.join("share"), h.join(".local/share")).unwrap();
    // a little is copied
    let (was, old) = (look(h), ids());
    let (asked, _) = job(h, Access::Full, Some(vec![]), vec![bash("rm -r Documents; mv .profile .bashrc")]);
    let new = since(&old);
    assert!(asked.is_empty() && !h.join("Documents").exists() && new.len() == 1, "{asked:?} {new:?}");
    kept::back(&new[0].id).unwrap();
    let l = lost(&was, &look(h), &[".profile"]);
    assert!(l.is_empty(), "{l:#?}");
    for cmd in ["rm films/film.mkv", "rm -rf films", "f=film.mkv; /bin/rm films/$f", "find films/ -name '*.mkv' -delete", "echo x > films/film.mkv", "mv .bashrc films/film.mkv", "for x in films/*; do rm $x; done"] {
        if cmd.contains("-delete") && std::env::var_os("CHUCK_KEPT_PLAIN").is_some() {
            continue;
        }
        for answers in [None, Some(vec!["no"]), Some(vec!["y"]), Some(vec!["yes"])] {
            let (yes, there) = (answers.as_ref().is_some_and(|a| a[0] == "yes"), answers.is_some());
            let (asked, heard) = job(h, Access::Full, answers, vec![bash(cmd)]);
            assert_eq!(asked.len(), usize::from(there), "{cmd}: {asked:?}\n{heard}");
            assert!(!there || asked[0].contains("nothing brings"), "{asked:?}");
            assert_eq!(whole(), !yes, "{cmd}, {yes}: {heard}");
        }
        let _ = std::fs::create_dir(h.join("films"));
        let _ = std::fs::write(h.join(".bashrc"), "x");
        assert!(big());
    }
    // no limits: nothing is asked
    let (asked, _) = job(h, Access::NoLimits, Some(vec![]), vec![bash("rm films/film.mkv")]);
    assert!(asked.is_empty() && !whole(), "{asked:?}");
    std::fs::remove_file(h.join(".local/share")).unwrap();
    std::fs::rename(h.join(".local/here"), h.join(".local/share")).unwrap();
    std::fs::remove_dir_all(&far).unwrap();
}

/// The AI's own way to it: listed, brought back, and deleted for good only with the user's yes.
fn the_tool(h: &Path) {
    furnish(h);
    let was = look(h);
    let say = |s: &str| format!("```undo\n{s}\n```");
    let (asked, heard) = job(h, Access::Full, Some(vec!["no", "yes"]), vec![bash("rm -r Documents"), bash("rm -r Pictures"), say("kept"), say("kept 2"), say("kept drop 1"), say("kept 99"), say("kept nonsense at all"), say("kept 1")]);
    let l = lost(&was, &look(h), &[]);
    assert!(l.is_empty() && asked.len() == 1 && asked[0].contains("for good"), "{l:#?} {asked:?} {heard}");
    assert!(heard.contains("1. ~/Pictures (3 files, 9 kB)") && heard.contains("2. ~/Documents (") && heard.contains("there is no 99"), "{heard}");
    let old = ids();
    let (asked, heard) = job(h, Access::Full, Some(vec!["yes"]), vec![bash("rm -r Pictures"), say("kept drop 1")]);
    assert!(since(&old).is_empty() && asked.len() == 1 && heard.contains("gone for good") && !h.join("Pictures").exists(), "{asked:?} {heard}");
}

/// Chuck was killed in the middle of a command: what it had kept until then is there.
fn a_killed_one(h: &Path) {
    furnish(h);
    let k = kept::Keeper::new("rm -r Pictures", None, SystemTime::now()).unwrap();
    let env = k.env(false);
    let dir = env.iter().find(|e| e.0 == "CHUCK_KEPT").unwrap().1.clone();
    assert!(std::process::Command::new("rm").args(["-r", "Pictures"]).current_dir(h).envs(env).status().unwrap().success());
    // (as if it was another process, that is no more)
    std::fs::rename(&dir, Path::new(&dir).with_file_name("9999999999-999999999-0")).unwrap();
    std::mem::forget(k);
    let l = kept::list();
    assert_eq!((l[0].why.as_str(), l[0].files), ("rm -r Pictures", 3), "{l:?}");
    kept::back(&l[0].id).unwrap();
    assert!(h.join("Pictures/2019/3.jpg").exists());
    // a hundred things in one second are still in their order: the newest is the first
    let old = ids();
    for n in 0..120 {
        let f = h.join("counter");
        std::fs::write(&f, format!("{n}")).unwrap();
        kept::copy(&f, &format!("no. {n}"), None, SystemTime::now()).unwrap();
    }
    let l: Vec<String> = since(&old).into_iter().map(|k| k.why).collect();
    assert_eq!(l, (0..120).rev().map(|n| format!("no. {n}")).collect::<Vec<_>>());
}

/// Several programs of one command delete a folder, what is in it, and what that is in, at the same moment: each keeps
/// only what it still sees, and all of it comes back.
fn at_once(h: &Path) {
    for (round, cmd) in ["(rm -rf code/lib &) ; rm -rf code; sleep 0.2", "rm -rf code & rm -rf code/lib/.git & rm -rf code/lib & wait", "rm -rf code & rm -rf code & rm -rf code & wait",
                         "for x in code/lib/many/*; do rm -rf $x & done; rm -rf code/lib; rm -rf code; wait", "rm -rf code/lib/many & find code -delete; rm -rf code; wait"].iter().cycle().take(30).enumerate() {
        furnish(h);
        for d in 0..12 {
            let d = h.join(format!("code/lib/many/{d}/in"));
            std::fs::create_dir_all(&d).unwrap();
            (0..25).for_each(|n| std::fs::write(d.join(format!("{n}.txt")), format!("{round} {n}")).unwrap());
        }
        let (was, old) = (look(h), ids());
        let (asked, heard) = job(h, Access::Full, Some(vec![]), vec![bash(cmd)]);
        // (BusyBox's `rm`, and Apple's, don't always get to the end when another takes things from under it)
        let left = h.join("code").exists();
        assert!(asked.is_empty() && (!left || cfg!(target_os = "macos") || std::env::var_os("CHUCK_KEPT_PLAIN").is_some()), "{cmd}: {asked:?} {heard}");
        for k in since(&old) {
            let r = kept::back(&k.id).unwrap();
            assert!(r.1.is_empty(), "{cmd}: {r:?}");
        }
        let l = lost(&was, &look(h), &[]);
        assert!(l.is_empty(), "round {round}, {cmd}: {} {:#?}\n{heard}", l.len(), &l[..l.len().min(9)]);
        assert!(left || since(&old).is_empty(), "round {round}, {cmd}: nothing else was there: {:?}", since(&old));
    }
}

/// Anything, on anything, several times over.
fn mayhem(h: &Path) {
    let n = |k: &str, d: u64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    for seed in n("CHUCK_KEPT_SEED", 1)..n("CHUCK_KEPT_SEED", 1) + n("CHUCK_KEPT_SEEDS", 30) {
        let mut d = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        furnish(h);
        let (was, old) = (look(h), ids());
        let all: Vec<PathBuf> = was.keys().filter(|p| !p.starts_with(h.join(".cache"))).cloned().collect();
        let mut done = Vec::new();
        for _ in 0..1 + d.roll(4) {
            let mut one = Vec::new();
            for _ in 0..1 + d.roll(4) {
                let mut q = || {
                    let p = all[d.roll(all.len())].strip_prefix(h).unwrap().to_path_buf();
                    format!("'{}'", p.to_string_lossy().replace('\'', r"'\''"))
                };
                let (a, b) = (q(), q());
                one.push(match d.roll(14) {
                    0 | 1 => format!("rm -rf -- ~/{a}"),
                    2 => format!("rm -rf -- ./{a} ./{b}"),
                    3 => format!("cp -r -- ./{a} ./{b}"),
                    4 => format!("echo {seed} > ./{a}"),
                    5 => format!("find ./{a} -delete"),
                    6 => format!("cd ./{a} && rm -rf ./* ; cd ~"),
                    7 => format!("for x in ./{a}/*; do rm -rf \"$x\"; done"),
                    8 => format!("/bin/rm -rf ./{a}"),
                    9 => format!("truncate -s 1 ./{a}"),
                    10 => format!("sudo rm -rf ./{a}"),
                    11 => format!("mkdir -p ./{a}; echo {seed} > ./{a}/new"),
                    12 => format!("sed -i s/e/{seed}/ ./{a}"),
                    _ => format!("(rm -rf ./{a} &) ; rm -rf ./{b}; sleep 0.05"),
                });
            }
            done.push(bash(&one.join("\n")));
        }
        // (`rm -rf ./*` is asked about, and here the answer is yes: also what somebody agreed to comes back)
        let (asked, heard) = job(h, Access::Full, Some(vec!["yes"; 9]), done.clone());
        for k in since(&old) {
            let r = kept::back(&k.id).unwrap();
            assert!(r.1.is_empty(), "seed {seed}: {r:?}\n{}", done.join("\n"));
        }
        // (an empty folder that went by itself isn't kept)
        let was: Picture = was.iter().filter(|(p, t)| !matches!(t, Thing::Folder(_)) || was.iter().any(|(q, t)| !matches!(t, Thing::Folder(_)) && q.starts_with(p))).map(|(p, t)| (p.clone(), t.clone())).collect();
        let l = lost(&was, &look(h), &[".cache"]);
        assert!(l.is_empty() && asked.iter().all(|a| a.contains("&& rm -rf ./* ;")), "seed {seed}: {l:#?} {asked:?}\n{}\n{heard}", done.join("\n"));
    }
}
