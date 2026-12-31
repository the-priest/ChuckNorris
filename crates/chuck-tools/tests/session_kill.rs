//! Quitting ends everything an agent started, even what it left running in
//! the background or what detached itself (nohup, setsid, a daemon).

use chuck_tools::{bash, kill_all, session_pids, RunOpts};
use std::time::Duration;

#[cfg(windows)]
fn alive(_: &str) -> usize {
    // (Git's own programs hand each other their words in a way of their own, not on the line Windows sees)
    let ours = session_pids();
    chuck_win::running::all().iter().filter(|p| ours.contains(&(p.pid as i32)) && p.name == "sleep.exe").count()
}

#[cfg(unix)]
fn alive(marker: &str) -> usize {
    std::fs::read_dir("/proc").unwrap().flatten().filter(|e| {
        std::fs::read(e.path().join("cmdline")).is_ok_and(|c| String::from_utf8_lossy(&c).replace('\0', " ").contains(marker))
    }).count()
}

#[test]
fn nothing_survives_the_quit() {
    let d = std::env::temp_dir();
    let m = format!("{}", 7_000 + std::process::id() % 1000);
    // three ways to outlive the command that started them
    for cmd in [format!("nohup sleep {m}1 >/dev/null 2>&1 &"),
                format!("{} sleep {m}2 >/dev/null 2>&1 < /dev/null &", if cfg!(windows) { "nohup" } else { "setsid" }),
                format!("(sleep {m}3 >/dev/null 2>&1 &) ; disown 2>/dev/null; true")] {
        let r = bash(&cmd, RunOpts::new(&d));
        assert_eq!(r.exit, 0, "{cmd}: {}", r.output);
    }
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(alive(&format!("sleep {m}")), 3, "they outlived their commands");
    assert!(session_pids().len() >= 3);
    kill_all();
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(alive(&format!("sleep {m}")), 0, "and are gone after the quit");
    // something not started by Chuck is untouched
    let mut outside = std::process::Command::new("sleep");
    outside.arg(format!("{m}9"));
    // (all that a program starts belongs to it there, but what is said to stay; and where nothing may, there is nothing to see)
    #[cfg(windows)]
    let mut outside = {
        let one = chuck_win::process::CommandExt::start_to_stay(&mut outside).unwrap();
        if session_pids().contains(&(one.id() as i32)) {
            return eprintln!("skipped: nothing gets away from who started this");
        }
        one
    };
    #[cfg(unix)]
    let mut outside = outside.spawn().unwrap();
    kill_all();
    assert!(outside.try_wait().unwrap().is_none(), "not Chuck's: still running");
    let _ = outside.kill();
    let _ = outside.wait();
}

// (on Windows it is over the moment its Chuck is: see `chuck_win::running::session`)
#[cfg(unix)]
#[test]
fn what_a_chuck_that_was_killed_left_running_is_ended_by_the_next() {
    use chuck_tools::{end_leftovers, SESSION_VAR};
    let start = |owner: u32, n: u32| {
        let mut c = std::process::Command::new("sleep");
        c.arg(format!("{}", 80_000 + n)).env(SESSION_VAR, format!("{owner}-1f")).spawn().unwrap()
    };
    let mut gone = std::process::Command::new("true").spawn().unwrap();
    let dead = gone.id();
    gone.wait().unwrap();
    // (one that is told whose it is once that number is taken by a younger program)
    let mut reused = std::process::Command::new("sh").args(["-c", "read o; CHUCK_SESSION=$o-1f exec sleep 80002"]).stdin(std::process::Stdio::piped()).spawn().unwrap();
    std::thread::sleep(Duration::from_millis(60));
    let mut other = std::process::Command::new("sleep").arg("80009").env_remove(SESSION_VAR).spawn().unwrap();
    std::io::Write::write_all(&mut reused.stdin.take().unwrap(), format!("{}\n", other.id()).as_bytes()).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    // (one whose Chuck runs under another name)
    let (mut left, mut mine, mut named) = (start(dead, 1), start(std::process::id(), 3), start(other.id(), 4));
    // (another Chuck that starts right now may have ended them first: what counts is who is left)
    end_leftovers();
    std::thread::sleep(Duration::from_millis(200));
    assert!(left.try_wait().unwrap().is_some(), "its Chuck is gone");
    assert!(reused.try_wait().unwrap().is_some(), "its Chuck's number is another program's now");
    assert!(mine.try_wait().unwrap().is_none(), "its Chuck runs");
    assert!(named.try_wait().unwrap().is_none(), "whoever started it runs, whatever it is called");
    assert!(other.try_wait().unwrap().is_none(), "not Chuck's");
    for c in [&mut mine, &mut other, &mut named] {
        let _ = c.kill();
        let _ = c.wait();
    }
}
