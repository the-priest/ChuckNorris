//! When Chuck closes, a command that one of its threads begins at that very moment doesn't outlive it.
//! (Its own test binary: nothing else can run in it after that.)

use chuck_tools::{bash, close, open, session_pids, RunOpts};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::time::Duration;

#[test]
fn nothing_begins_any_more_once_it_closes() {
    let d = std::env::temp_dir();
    for round in 0..12 {
        open();
        let (over, ran) = (AtomicBool::new(false), AtomicUsize::new(0));
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| while !over.load(SeqCst) {
                    // (`timeout` puts itself into a group of its own, as the check of a computer does it)
                    let r = bash("timeout 30 sleep 29.5 & sleep 0.01; timeout 30 sleep 29.5", RunOpts::new(&d));
                    assert_ne!(r.exit, 0);
                    ran.fetch_add(1, SeqCst);
                    std::thread::sleep(Duration::from_millis(3));
                });
            }
            std::thread::sleep(Duration::from_millis(20 + round * 7));
            close();
            // (the threads go on trying, as they would until the program is gone)
            std::thread::sleep(Duration::from_millis(100));
            let left = session_pids().len();
            over.store(true, SeqCst);
            chuck_tools::kill_all();
            assert_eq!(left, 0, "round {round}, after {} commands", ran.load(SeqCst));
        });
    }
    let r = bash("echo hello", RunOpts::new(&d));
    assert!(r.exit == 130 && r.stopped && r.output.contains("closing"), "{r:?}");
    // (and what Chuck starts by himself, a helper of the voice or a browser, neither)
    let begins = || {
        let mut c = std::process::Command::new("true");
        chuck_tools::tag(&mut c);
        c.status().is_ok_and(|s| s.success())
    };
    assert!(!begins(), "a helper began after the end");
    open();
    assert!(begins());
    assert_eq!(bash("echo hello", RunOpts::new(&d)).output.trim(), "hello");
}
