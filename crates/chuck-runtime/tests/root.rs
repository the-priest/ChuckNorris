//! Being root for a job, for real: with sudo and a password, with doas (free, or with a password), with nothing but su
//! and root's own password, and as root already on a system without any of them. It takes a user made for it, so it only
//! runs where tools/test-root.sh has made one (CI does, and so can you: in a container, it changes who may do what).
//! CHUCK_TEST_ROOT says what there is: sudo, sudo-free, barred (sudo, and a user who isn't on its list), doas, doas-free,
//! su, direct; CHUCK_TEST_PASSWORD the password.

use chuck_win::names::Real;
use chuck_model::{ChatRequest, Scripted};
use chuck_runtime::{Event, Events, Job, Runtime, RuntimeConfig};
use chuck_sandbox::Access;
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Runs `cmds` as a job, and types `passwords` when it is asked for one. -> what was asked for, and what the AI heard to each
fn job(root: &Path, passwords: &[&str], cmds: Vec<String>) -> (Vec<String>, Vec<String>) {
    let (tx, rx) = channel();
    let (atx, arx) = channel();
    let mut job = Job::new("look after this computer", root);
    job.answers = Some(arx);
    let heard = Arc::new(Mutex::new(Vec::new()));
    let (h, left) = (heard.clone(), Mutex::new(cmds.into_iter()));
    let (times, last) = (std::env::var("CHUCK_TEST_TIMES").is_ok(), Mutex::new(Instant::now()));
    let model = Arc::new(Scripted::new().respond(move |r: &ChatRequest| {
        h.lock().unwrap().push(r.messages.last().unwrap()["content"].as_str().unwrap_or("").to_string());
        if times {
            eprintln!("{:.2} s for the one before", std::mem::replace(&mut *last.lock().unwrap(), Instant::now()).elapsed().as_secs_f32());
        }
        match left.lock().unwrap().next() { Some(c) => c, None => "```done\nIt is done.\n```".into() }
    }));
    let cfg = RuntimeConfig { access: Access::NoLimits, find_cause: false, ..RuntimeConfig::default() };
    let rt = Runtime::new(model, cfg, Events(Some(tx)));
    let t = std::thread::spawn(move || rt.run(job));
    let (mut asked, mut passwords) = (Vec::new(), passwords.iter());
    loop {
        match rx.recv_timeout(Duration::from_secs(100)).expect("the job hung") {
            Event::Secret { prompt, .. } => {
                asked.push(prompt);
                let _ = atx.send(passwords.next().map_or(String::new(), |p| p.to_string()));
            }
            Event::Confirm { .. } => { let _ = atx.send("yes".to_string()); }
            Event::Finished(_) => break,
            _ => {}
        }
    }
    t.join().unwrap();
    let heard = heard.lock().unwrap().iter().skip(1).cloned().collect();
    (asked, heard)
}

fn bash(cmd: &str) -> String {
    format!("````bash\n{cmd}\n````")
}

/// (what is run, the lines the AI hears of it)
const WAYS: &[(&str, &[&str])] = &[
    ("sudo id -u", &["0"]),
    ("sudo -n true && sudo -v; echo \"fine $?\"", &["fine 0"]),
    // what goes in and comes out is the command's own
    ("printf 'one two\\n' | sudo tee /etc/chuck-probe; ls -ln /etc/chuck-probe | awk '{print \"of\", $3}'; sudo rm /etc/chuck-probe", &["one two", "of 0"]),
    ("printf 'a line\\n' > in; sudo sh -c 'read x; echo \"read [$x]\"' < in", &["read [a line]"]),
    ("sudo sh -c 'read x || echo \"nothing to read\"'", &["nothing to read"]),
    ("i=0; while [ $i -lt 20000 ]; do echo \"line number $i\"; i=$((i+1)); done > big; [ \"$(sudo cat < big | cksum)\" = \"$(cksum < big)\" ] && echo same", &["same"]),
    ("sudo sh -c 'echo out; echo err >&2; exit 7' 2> errs; echo \"left $?\"; cat errs", &["out", "left 7", "err"]),
    // words with blanks and quotes, variables, options
    ("sudo printf '[%s]\\n' 'a  b' \"it's\" '$HOME' '*' ''", &["[a  b]", "[it's]", "[$HOME]", "[*]", "[]"]),
    ("sudo WORD='a b' sh -c 'echo \"<$WORD>\"'", &["<a b>"]),
    ("sudo -u chucktest id -un; sudo -uchucktest id -un; sudo --user=chucktest -- id -un; sudo -u \"#$(id -u chucktest)\" id -un", &["chucktest", "chucktest", "chucktest", "chucktest"]),
    ("if id nobody >/dev/null 2>&1; then sudo -u nobody sh -c 'echo \"I am $(id -un)\"'; else echo I am nobody; fi", &["I am nobody"]),
    ("sudo -H sh -c 'echo \"home for $(id -u)\"'", &["home for 0"]),
    // through others, many at once, one inside another
    ("printf 'x\\ny\\nz\\n' | xargs -n 1 sudo echo got", &["got x", "got y", "got z"]),
    ("sudo cat /etc/passwd | sudo grep -c '^root:' | sudo sed 's/^/roots: /'", &["roots: 1"]),
    ("for i in 1 2 3 4 5 6; do sudo sh -c \"echo at once $i\" & done; wait; echo all", &["at once 1", "at once 2", "at once 3", "at once 4", "at once 5", "at once 6", "all"]),
    ("printf '#!/bin/sh\\nsudo echo \"from a script as $(sudo id -u)\"\\n' > s.sh; sh s.sh; chmod +x s.sh; ./s.sh | sed 's/^/again /'; sudo true", &["from a script as 0", "again from a script as 0"]),
    ("sudo sh -c 'sudo id -u; id -u' | sort | uniq -c | awk '{print $1 \"x\" $2}'", &["2x0"]),
    ("find . -name 's.sh' -exec sudo ls {} \\;", &["./s.sh"]),
    // whoever listens at the terminal hears nothing
    ("( timeout 2 cat /dev/tty > heard.txt 2>&1 & ) ; sleep 0.3; sudo echo spoken; sleep 2; echo \"heard: $(grep -c CHUCKPW heard.txt)\"", &["spoken", "heard: 0"]),
    ("sudo true; printf 'Your name: ' > /dev/tty; read x < /dev/tty; echo \"called [$x]\"", &["called []"]),
];

#[test]
fn root_by_whatever_there_is() {
    let Ok(how) = std::env::var("CHUCK_TEST_ROOT") else {
        eprintln!("not run: it needs the user that tools/test-root.sh makes");
        return;
    };
    let password = std::env::var("CHUCK_TEST_PASSWORD").unwrap_or_default();
    let h = std::env::temp_dir().real().unwrap().join(format!("chuck-root-{how}-{}", std::process::id()));
    std::fs::create_dir_all(h.join("work")).unwrap();
    // SAFETY: the only test of this program, before it starts another thread
    unsafe {
        std::env::set_var("HOME", &h);
        std::env::set_var("XDG_CONFIG_HOME", h.join(".config"));
        std::env::set_var("XDG_DATA_HOME", h.join(".local/share"));
    }
    let asks = !how.ends_with("-free") && how != "direct";
    let cmds: Vec<String> = WAYS.iter().map(|(c, _)| bash(&c.replace("CHUCKPW", "pw-"))).collect();
    let t0 = Instant::now();
    // (a slip of the finger first)
    let (asked, heard) = job(&h.join("work"), &["not it", &password, &password], cmds);
    eprintln!("{how}: {} commands in {:.1} s", WAYS.len(), t0.elapsed().as_secs_f32());
    let mut bad = Vec::new();
    for ((cmd, want), got) in WAYS.iter().zip(&heard) {
        let mut lines: Vec<&str> = got.lines().map(str::trim_end).collect();
        for w in *want {
            match lines.iter().position(|l| l == w) {
                Some(i) => { lines.remove(i); }
                None => {
                    bad.push(format!("{cmd}\n   no line `{w}` in:\n{got}"));
                    break;
                }
            }
        }
    }
    assert!(bad.is_empty(), "{how}: {} of {} went wrong\n{}", bad.len(), WAYS.len(), bad.join("\n\n"));
    assert!(heard.len() >= WAYS.len(), "{how}: the job ended early, after {}", heard.len());
    // asked once for the job, and once more for the slip; then, where sudo won't have this user, for root's own
    assert_eq!(asked.len(), if how == "barred" { 3 } else if asks { 2 } else { 0 }, "{asked:?}");
    if asks {
        assert!(asked[0].contains(if how == "su" { "root" } else { "Your password" }) && asked[1].contains("wasn't accepted"), "{asked:?}");
        assert!(how != "barred" || asked[2].contains("password of root"), "{asked:?}");
        assert!(!heard.concat().contains(&password), "the AI heard the password");
        let mut kept = Vec::new();
        files(&h, &mut kept);
        assert!(!kept.iter().any(|f| std::fs::read(f).is_ok_and(|b| String::from_utf8_lossy(&b).contains(&password))), "the password is written down somewhere");
    }
    stopped(&h, &password);
}

fn files(at: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(at).into_iter().flatten().flatten() {
        if e.file_type().is_ok_and(|t| t.is_dir()) { files(&e.path(), out) } else { out.push(e.path()) }
    }
}

/// Does a `sleep` of this many seconds run on this computer?
fn sleeps(secs: &str) -> bool {
    std::fs::read_dir("/proc").unwrap().flatten().any(|e| std::fs::read(e.path().join("cmdline")).is_ok_and(|c| {
        let words: Vec<&[u8]> = c.split(|b| *b == 0).collect();
        words.iter().any(|w| w.ends_with(b"sleep")) && words.contains(&secs.as_bytes())
    }))
}

/// What runs as root ends when it is stopped, though no signal of ours may reach it.
fn stopped(h: &Path, password: &str) {
    let secs = format!("97{}", std::process::id() % 1000 + 1000);
    let (s, ran) = (secs.clone(), Arc::new(Mutex::new(false)));
    let r = ran.clone();
    // (seen from here, so that the command that looks isn't what is found)
    let watch = std::thread::spawn(move || {
        let t0 = Instant::now();
        while t0.elapsed() < Duration::from_secs(20) && !*r.lock().unwrap() {
            *r.lock().unwrap() = sleeps(&s);
            std::thread::sleep(Duration::from_millis(30));
        }
    });
    let (_, heard) = job(&h.join("work"), &[password, password], vec![
        format!("```bg start naps sudo sleep {secs}\n```"), bash("sleep 2; echo later"), "```bg stop naps\n```".into()]);
    watch.join().unwrap();
    assert!(*ran.lock().unwrap(), "it never ran: {heard:?}");
    let t0 = Instant::now();
    while sleeps(&secs) && t0.elapsed() < Duration::from_secs(5) {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(!sleeps(&secs), "it still runs, as root, after it was stopped: {heard:?}");
}
