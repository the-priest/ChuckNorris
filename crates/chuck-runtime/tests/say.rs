//! What Chuck says into a file: a book with its chapters, a talk between two,
//! a film's lines at their times, what is stopped on the way, and aloud. The
//! voice is a stand-in that says a second of sound for every twenty letters.
//! (A process of its own: it has a home of its own.)
//! (Its stand-ins are scripts, which Windows starts no program from.)
#![cfg(unix)]

use chuck_model::Scripted;
use chuck_runtime::{Events, Job, Runtime, RuntimeConfig};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const VOICE: &str = r#"#!/usr/bin/env python3
import json, os, sys, time
print(json.dumps({"ready": True, "pauses": True}), flush=True)
for line in sys.stdin:
    r = json.loads(line)
    if "endless" in r["text"]: time.sleep(0.1)
    if "BREAK" in r["text"]:
        print(json.dumps({"id": r["id"], "ok": False, "error": "the engine broke"}), flush=True); continue
    open(os.path.join(os.environ["HOME"], "said"), "a").write("%s %.2f %s\n" % (r["voice"], r["speed"], r["text"]))
    open(r["out"], "wb").write(b"\x10\x00" * int(24000 * len(r["text"]) / 20 / r["speed"]))
    print(json.dumps({"id": r["id"], "ok": True}), flush=True)
"#;

/// Asks nothing, writes what it's given beside its name: the metadata pass keeps the first pass's sound.
const FFMPEG: &str = r#"#!/usr/bin/env python3
import sys, os, shutil
a = sys.argv[1:]; out = a[-1]; inp = [a[i + 1] for i, x in enumerate(a) if x == "-i"]
open(os.path.join(os.environ["HOME"], "ffmpeg"), "a").write(" ".join(a) + "\n")
if out == "/dev/null": sys.exit(1 if "libmp3lame" in a and os.path.exists(os.path.join(os.environ["HOME"], "nolame")) else 0)
if inp[0] == "pipe:0": open(out, "wb").write(sys.stdin.buffer.read())
else:
    open(os.path.join(os.environ["HOME"], "marks"), "a").write(open(inp[1]).read())
    shutil.copy(inp[0], out)
"#;

fn exe(p: &Path, what: &str) {
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(p, what).unwrap();
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn home() -> PathBuf {
    let h = std::env::temp_dir().join(format!("chuck-sayjob-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&h);
    let d = h.join(".local/share/chucknorris");
    std::fs::create_dir_all(h.join("work")).unwrap();
    std::fs::create_dir_all(d.join("voices/kokoro")).unwrap();
    for f in ["kokoro-v1.0.onnx", "voices-v1.0.bin"] {
        std::fs::write(d.join("voices/kokoro").join(f), "x").unwrap();
    }
    exe(&d.join("voice/bin/python"), VOICE);
    exe(&h.join("bin/ffmpeg"), FFMPEG);
    exe(&h.join("bin/paplay"), "#!/bin/sh\ncat > \"$HOME/played\"\n");
    std::env::set_var("HOME", &h);
    std::env::set_var("PATH", format!("{}:{}", h.join("bin").display(), std::env::var("PATH").unwrap_or_default()));
    h
}

fn run(h: &Path, replies: &[&str], stop_after: Option<usize>) -> Vec<String> {
    let model = Arc::new(Scripted::new().replies(replies.iter().map(|s| s.to_string())));
    let job = Job::new("read it to me", h.join("work"));
    if let Some(n) = stop_after {
        // (once so many sentences are said, however long this computer takes to get there)
        let (stop, said) = (job.stop.clone(), h.join("said"));
        std::thread::spawn(move || {
            while std::fs::read_to_string(&said).unwrap_or_default().matches("endless").count() < n {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            stop.store(true, std::sync::atomic::Ordering::Relaxed);
        });
    }
    let r = Runtime::new(model.clone(), RuntimeConfig { store: h.join("store"), data: h.join("data"), ..RuntimeConfig::default() }, Events::none());
    r.run(job);
    drop(r);
    let turns = model.seen.lock().unwrap().iter().map(|r| {
        let m = r.messages.iter().rev().find(|m| m["role"] == "user").unwrap();
        m["content"].as_str().map(String::from).unwrap_or_else(|| m["content"].to_string())
    }).collect();
    turns
}

/// How long a .wav is, in seconds.
fn secs(p: &Path) -> f64 {
    let b = std::fs::read(p).unwrap();
    let said = u32::from_le_bytes(b[40..44].try_into().unwrap()) as usize;
    assert_eq!((&b[..4], said), (&b"RIFF"[..], b.len() - 44), "its head says how long it is");
    said as f64 / 48_000.0
}

#[test]
fn what_it_says_is_in_the_file() {
    let h = home();
    let w = h.join("work");
    let said = || std::fs::read_to_string(h.join("said")).unwrap_or_default();
    std::fs::write(w.join("book.md"), "# One\n\nIt was a dark night and nothing moved.\n\n# Two\n\nThen it was light.\n\n# Three\n\nAnd over.\n").unwrap();
    std::fs::write(w.join("film.srt"), "1\n00:00:02,000 --> 00:00:03,000\nHello there.\n\n2\n00:00:05,000 --> 00:00:06,000\nThis is by far too long a line for the time there is.\n\n3\n00:00:07,000 --> 00:00:09,000\nBye now.\n").unwrap();
    std::fs::write(w.join("sums.xlsx"), "x").unwrap();
    let t = run(&h, &["```say hello.wav\nHello there, my friend.\n```",
        "```say book.m4b from book.md\ntitle: The Night\n```\n```say late.wav from book.md 2-3```\n```say dub.wav from film.srt```",
        "```say talk.wav\nvoices: Ann = heart\nAnn: How are you?\nBen: Fine, and you?\nAnn: Good.\nBen: Bye.\n```\n```say hello.wav\nMade anew, my friend.\n```",
        "```say x.wav\nvoice: Darth Vader\nHi\n```\n```say x.aac\nHi there\n```\n```say x.wav from sums.xlsx```\n```say x.wav from gone.txt```\n```say x.wav\nBREAK it\n```\n```say x.wav from book.md 9```\n```say ~/.ssh/x.wav\nHi\n```",
        "```say\nSupper is ready.\n```", "All of it is made."], None);
    let has = |n: usize, s: &str| assert!(t[n].contains(s), "turn {n} has no {s:?}:\n{}", t[n]);
    has(1, "[made hello.wav: 0:02, English");
    let one = secs(&w.join("hello.wav"));
    assert!((1.2..2.6).contains(&one), "{one}");

    has(2, "[made book.m4b: 0:1");
    has(2, "3 chapters to jump to");
    let marks = std::fs::read_to_string(h.join("marks")).unwrap();
    for m in ["title=The Night\n", "genre=Audiobook\n", "START=0\n", "title=One\n", "title=Two\n", "title=Three\n"] { assert!(marks.contains(m), "{marks}") }
    assert!(!w.read_dir().unwrap().flatten().any(|e| e.file_name().to_string_lossy().contains("part")), "nothing is left lying about");
    has(2, "[made late.wav");
    assert_eq!(said().matches("Then it was light").count(), 2);
    assert_eq!(said().matches("dark night").count(), 1, "only the chapters asked for");
    // a film's lines are at their times: silence up to the first, the long one faster, the last where it belongs or right after
    has(2, "[made dub.wav: 0:0");
    let dub = std::fs::read(w.join("dub.wav")).unwrap();
    let loud = |s: f64| dub[44 + (s * 48_000.0) as usize / 2 * 2] != 0;
    assert!(!loud(1.9) && loud(2.1) && !loud(4.9) && loud(5.1), "at their times");
    assert!(said().contains("1.36 This is by far too long"), "{}", said());

    // whoever has no voice gets one of their own; what it made itself is made again under its name
    has(3, "Ann: Heart, Ben: Michael");
    assert!(said().contains("af_heart 1.00 How are you?") && said().contains("am_michael 1.00 Fine, and you?"), "{}", said());
    has(3, "[made hello.wav");
    assert!(!w.join("hello-2.wav").exists());

    has(4, "there is no voice called \"Darth Vader\": Chuck");
    has(4, "a .aac isn't made here: .mp3");
    has(4, "nobody can follow one by ear");
    has(4, "no such file: gone.txt");
    has(4, "the engine broke");
    has(4, "there is no chapter 9: it has 3 chapters: 1. One; 2. Two");
    has(4, "not among saved logins");
    assert!(!w.join("x.wav").exists() && !h.join(".ssh/x.wav").exists());

    has(5, "[said aloud on this computer's speakers, 0:0");
    assert!(std::fs::metadata(h.join("played")).unwrap().len() > 48_000 / 2);

    // stopped on the way: what is there is kept, whole
    let long = (0..400).map(|i| format!("This is sentence number {i} of an endless story that goes on for a long while.")).collect::<Vec<_>>().join(" ");
    std::fs::write(w.join("long.txt"), long).unwrap();
    run(&h, &["```say long.wav from long.txt```", "x"], Some(40));
    assert!(!w.join("long.wav").exists());
    let part = w.join("long (unfinished).wav");
    assert!(secs(&part) > 60.0);
    let _ = std::fs::remove_dir_all(&h);
}
