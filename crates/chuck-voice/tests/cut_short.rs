//! A window that closes while the voice is being set up leaves nothing working: not the program it started, and not
//! what that one started in turn (Python makes its environment by starting pip, inside another Python). Nor does it
//! leave anything in the place for temporary files. In a program of its own: it ends everything this one started.

use std::time::{Duration, Instant};

#[test]
fn a_set_up_cut_short_leaves_nothing() {
    if std::process::Command::new("python3").args(["-c", "import ensurepip"]).stderr(std::process::Stdio::null()).status().map_or(true, |s| !s.success()) {
        eprintln!("skipped: no Python that can make an environment here");
        return;
    }
    let d = std::env::temp_dir().join(format!("chuck-cut-{}", std::process::id()));
    std::fs::create_dir_all(d.join("tmp")).unwrap();
    // SAFETY: nothing else runs in this program yet
    unsafe { std::env::set_var("TMPDIR", d.join("tmp")) };
    #[cfg(windows)]
    unsafe { std::env::set_var("TMP", d.join("tmp")); std::env::set_var("TEMP", d.join("tmp")) };
    #[cfg(windows)]
    let running = || -> Vec<String> {
        chuck_win::running::all().iter().filter(|p| p.pid != std::process::id()).filter_map(|p| chuck_win::running::cmdline(p.pid)).filter(|c| c.contains(&*d.to_string_lossy())).collect()
    };
    #[cfg(unix)]
    let running = || -> Vec<String> {
        std::fs::read_dir("/proc").unwrap().flatten().filter_map(|p| p.file_name().to_str()?.parse::<u32>().ok()).filter(|p| *p != std::process::id())
            .filter_map(|p| Some(std::fs::read_to_string(format!("/proc/{p}/cmdline")).ok()?.replace('\0', " "))).filter(|c| c.contains(&*d.to_string_lossy())).collect()
    };
    let venv = d.join("voice");
    // cut at different moments: as it begins, and when pip is already at it
    for moment in ["-m venv", "runpy"] {
        // (each from the beginning: `json` is in every Python, so that one made half would pass for whole)
        let _ = std::fs::remove_dir_all(&venv);
        let v = venv.clone();
        let set_up = std::thread::spawn(move || chuck_voice::install::ensure_venv(&v, &[], "json", &|_| {}));
        let end = Instant::now() + Duration::from_secs(60);
        while !running().iter().any(|c| c.contains(moment)) {
            assert!(Instant::now() < end && !set_up.is_finished(), "{moment} never came: {:?}", running());
            std::thread::sleep(Duration::from_millis(5));
        }
        chuck_tools::kill_session();
        assert!(set_up.join().unwrap().is_err(), "it says that it didn't work");
        assert_eq!(running(), Vec::<String>::new(), "after {moment}");
    }
    // the next one starts over, and works
    let wheel = d.join("nothing_much-1.0-py3-none-any.whl");
    let made = std::process::Command::new("python3").args(["-I", "-c", r#"
import sys, zipfile
z = zipfile.ZipFile(sys.argv[1], "w")
z.writestr("nothing_much.py", "answer = 42\n")
i = "nothing_much-1.0.dist-info/"
z.writestr(i + "METADATA", "Metadata-Version: 2.1\nName: nothing-much\nVersion: 1.0\n")
z.writestr(i + "WHEEL", "Wheel-Version: 1.0\nGenerator: hand\nRoot-Is-Purelib: true\nTag: py3-none-any\n")
z.writestr(i + "RECORD", "".join(f"{n},,\n" for n in ["nothing_much.py", i + "METADATA", i + "WHEEL", i + "RECORD"]))
z.close()
"#]).arg(&wheel).status().unwrap();
    assert!(made.success());
    let set_up = || chuck_voice::install::ensure_venv(&venv, &[wheel.to_str().unwrap()], "nothing_much", &|_| {});
    set_up().unwrap();
    // what was half on the disk when the power went is made whole: a package, and pip itself
    let site = if cfg!(windows) { venv.join("Lib").join("site-packages") } else { std::fs::read_dir(venv.join("lib")).unwrap().flatten().next().unwrap().path().join("site-packages") };
    let whole = || std::fs::read_to_string(site.join("nothing_much.py")).unwrap();
    std::fs::write(site.join("nothing_much.py"), "\0\0\0\0").unwrap();
    set_up().unwrap();
    assert_eq!(whole(), "answer = 42\n");
    std::fs::write(site.join("nothing_much.py"), "answer = (").unwrap();
    std::fs::write(site.join("pip/__init__.py"), "\0").unwrap();
    set_up().unwrap();
    assert_eq!(whole(), "answer = 42\n");
    // (what a cut one had there lies in Chuck's own folder, which goes with it)
    assert_eq!(std::fs::read_dir(d.join("tmp")).unwrap().flatten().map(|e| e.path()).collect::<Vec<_>>(), [chuck_tools::scratch::place().unwrap()]);
    std::fs::remove_dir_all(&d).unwrap();
}
