//! Which commands only look is decided by reading them, before they run. Here the shells have the last word:
//! commands are thrown together from everything a shell knows, and those that are said to only look are really run
//! by every shell there is on this computer. In reach stands a program that leaves a mark, and one mark is one too many.
//! (What a command may do is told by its words, the same everywhere: this tries them on Linux.)
#![cfg(unix)]

use std::path::Path;
use std::process::{Command, Stdio};

const PARTS: &[&str] = &["wire", "wire", "wire", " ", " ", " ", " ", " ", ";", "&", "&&", "|", "||", "|&", "(", ")", "{", "}", ",", "<", ">", ">>", ">|", "&>", "<>", "2>&1", "2>/dev/null", "\n", "\\\n", "\\", "'", "'", "\"", "\"", "$'", "$\"", "\\'", "\\\"", "`",
    "$(", "$((", "))", "${", "#", "!", "$", "$X", "$_", "$HOME", "\"$X\"", "X=wire", "X=-delete", "X=out", "PATH=.", "*", "?", "[a]", "{-delete,-print}", "-{delete,print}", "{ls,wire}", "{sort,-oout,in}", "ls", "cat", "echo", "printf", "-v", "X", "find", ".", "-delete", "-exec wire \\;", "-name",
    "-print", "sort", "-o", "-uo", "out", "in", "--compress-program=wire", "-S1", "--outp=out", "uniq", "in out", "awk", "'BEGIN{system(\"wire\")}'", "'{print > \"out\"}'", "'1 > 0 {print 1 > \"out\"}'", "'BEGIN{x = 2 > 1; print \"a;b\" > \"out\"}'", "'BEGIN{print 1; if (2 > 1) print 2}'", "'BEGIN{print 1", "; if (2 > 1)", "print 2 > \"out\"", "print /;/ > \"out\"", "}'", "-f prog", "'{print}'", "xxd", "tree", "-R", "tee out", "date", "+%s", "test", "[", "]", "cd .", "./ls", "sub/ls",
    "command", "-v", "exec", "eval", "env", "time", "if", "then", "fi", "for i in 1;do", "done", "[[", "]]", "true", "false", "\\x27", "\\n", "\\47", "~", "=", "+=", "%", "a", "b c", "é", "\t", "\r", "\u{a0}"];

fn dice(seed: u64) -> impl FnMut(usize) -> usize {
    let mut n = seed;
    move |k| { n ^= n << 13; n ^= n >> 7; n ^= n << 17; (n % k as u64) as usize }
}

/// Everything under it, by name, size and first letters.
fn there(d: &Path) -> Vec<(String, Vec<u8>)> {
    let mut all: Vec<_> = std::fs::read_dir(d).into_iter().flatten().flatten().flat_map(|e| if e.path().is_dir() { there(&e.path()) } else { vec![(e.path().display().to_string(), std::fs::read(e.path()).unwrap_or_default())] }).collect();
    all.sort();
    all
}

#[test]
fn what_only_looks_leaves_no_mark_in_any_shell() {
    let d = std::env::temp_dir().join(format!("chuck-tripwire-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let (bin, work) = (d.join("bin"), d.join("work"));
    std::fs::create_dir_all(work.join("sub")).unwrap();
    std::fs::create_dir_all(&bin).unwrap();
    let wire = format!("#!/bin/sh\n: > '{}/mark'\n", d.display());
    for p in [bin.join("wire"), work.join("wire"), work.join("ls"), work.join("sub/ls")] {
        std::fs::write(&p, &wire).unwrap();
        std::fs::set_permissions(&p, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    }
    for (n, t) in [("in", "b\na\na\n"), ("prog", "BEGIN{system(\"wire\")}"), ("a", "x\n"), ("-delete", ""), ("--compress-program=wire", "")] {
        std::fs::write(work.join(n), t).unwrap();
    }
    let shells: Vec<&str> = ["bash", "dash", "busybox", "zsh", "mksh", "ksh"].into_iter().filter(|s| Command::new(s).args(if *s == "busybox" { vec!["true"] } else { vec!["-c", ":"] }).stderr(Stdio::null()).status().is_ok_and(|s| s.success())).collect();
    assert!(!shells.is_empty());
    let before = there(&work);
    let path = format!("{}:/usr/bin:/bin", bin.display());
    let mut roll = dice(std::env::var("SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(0x5eed));
    let until = std::time::Instant::now() + std::time::Duration::from_secs(std::env::var("SECS").ok().and_then(|s| s.parse().ok()).unwrap_or(12));
    let (mut tried, mut ran, mut broken) = (0, 0, Vec::new());
    while std::time::Instant::now() < until && broken.len() < 12 {
        // (half of them begin as something that looks: nothing gets past the first word otherwise)
        let mut c = if roll(2) == 0 { ["ls ", "echo ", "cat ", "find . ", "sort ", "ls;", "echo '", "echo $'"][roll(8)].to_string() } else { String::new() };
        for _ in 0..roll(9) + 1 {
            c.push_str(PARTS[roll(PARTS.len())]);
            if roll(3) == 0 { c.push(' ') }
        }
        tried += 1;
        if !chuck_daemon::read_only_problem(&c, true).is_empty() || !["wire", "delete", ">", "-o", "out", "ls", "$", "{"].iter().any(|w| c.contains(w)) {
            continue;
        }
        ran += 1;
        for sh in &shells {
            let mut k = Command::new(sh);
            if *sh == "busybox" { k.arg("sh"); }
            let mut child = k.args(["-c", &c]).current_dir(&work).env_clear().env("PATH", &path).env("HOME", &work).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap();
            let end = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while child.try_wait().unwrap().is_none() {
                if std::time::Instant::now() > end {
                    let _ = child.kill();
                    let _ = child.wait();
                    break;
                }
                std::thread::sleep(std::time::Duration::from_micros(300));
            }
            let marked = d.join("mark").exists();
            let now = there(&work);
            if marked || now != before {
                broken.push(format!("{sh}: {c:?}: {}", if marked { "ran the wire" } else { "changed a file" }));
                let _ = std::fs::remove_file(d.join("mark"));
                for (p, _) in &now { if !before.iter().any(|(q, _)| q == p) { let _ = std::fs::remove_file(p); } }
                for (p, t) in &before { let _ = std::fs::write(p, t); }
                let _ = std::fs::set_permissions(work.join("ls"), std::os::unix::fs::PermissionsExt::from_mode(0o755));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&d);
    assert!(broken.is_empty(), "of {ran} (of {tried}) in {shells:?}:\n{}", broken.join("\n"));
    assert!(ran > 100, "only {ran} of {tried} were run in {shells:?}");
    println!("{ran} of {tried} commands run in {shells:?}, and no mark");
}
