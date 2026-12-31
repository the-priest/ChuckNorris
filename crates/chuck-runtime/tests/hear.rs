//! What is said in a recording: heard once, switched to another model for a
//! language the first doesn't know, with names, and saved as subtitles. The
//! model is a script that says what `hear.py` would. (A process of its own:
//! it has a home of its own.)
//! (Its stand-ins are scripts, which Windows starts no program from.)
#![cfg(unix)]

use chuck_model::Scripted;
use chuck_runtime::{Events, Job, Runtime, RuntimeConfig};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const EARS: &str = r#"#!/bin/sh
# python -I hear.py '{"file":…}'
echo x >> "$HOME/runs"
case "$3" in
  *broken*) echo '{"event":"ready"}'; echo '{"event":"error","error":"there is no sound in it"}'; exit 1;;
  *endless*) echo '{"event":"ready"}'; exec sleep 60;;
  *killed*) echo '{"event":"ready"}'; echo 'out of memory' >&2; exit 137;;
  *message*parakeet*|*parakeet*message*) echo '{"event":"said","from":0,"to":3,"text":"Uchino chuga","words":[],"sure":-0.9}'; echo '{"event":"foreign"}';;
  *message*) echo '{"event":"said","from":0.3,"to":3.1,"text":"お弁当です。","words":[],"sure":null,"lang":"ja"}'; echo '{"event":"done","s":3.4}';;
  *) echo '{"event":"said","from":0,"to":4,"text":"We open on Friday, 9 January 2027. Fine with me.","words":[[0.1,"We"],[0.4,"open"],[0.8,"on"],[1.0,"Friday,"],[1.4,"9"],[1.7,"January"],[2.0,"2027."],[2.8,"Fine"],[3.1,"with"],[3.4,"me."]],"sure":-0.02}'
     echo '{"event":"said","from":5,"to":8,"text":"","words":[],"sure":null}'
     echo '{"event":"who","turns":[[0,2.4,3],[2.6,4,1],[5,8,3]]}'
     echo '{"event":"done","s":65.2}';;
esac
"#;

fn home() -> PathBuf {
    let h = std::env::temp_dir().join(format!("chuck-hearjob-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&h);
    let d = h.join(".local/share/chucknorris");
    std::fs::create_dir_all(h.join("work")).unwrap();
    std::fs::create_dir_all(d.join("voice/bin")).unwrap();
    let stt = d.join("voices/stt");
    for f in ["silero_vad.onnx", "voices.onnx", "parakeet-v3/encoder.int8.onnx", "parakeet-v3/decoder.int8.onnx", "parakeet-v3/joiner.int8.onnx", "parakeet-v3/tokens.txt",
              "whisper-turbo/turbo-encoder.int8.onnx", "whisper-turbo/turbo-decoder.int8.onnx", "whisper-turbo/turbo-tokens.txt"] {
        std::fs::create_dir_all(stt.join(f).parent().unwrap()).unwrap();
        std::fs::write(stt.join(f), "").unwrap();
    }
    std::fs::write(d.join("voice/bin/python"), EARS).unwrap();
    std::fs::set_permissions(d.join("voice/bin/python"), std::fs::Permissions::from_mode(0o755)).unwrap();
    for f in ["My meeting.m4a", "message.opus", "broken.mp4", "endless.wav", "killed.wav"] {
        std::fs::write(h.join("work").join(f), f).unwrap();
    }
    std::env::set_var("HOME", &h);
    h
}

fn run(h: &Path, replies: &[&str], stop_after: Option<u64>) -> Vec<String> {
    let model = Arc::new(Scripted::new().replies(replies.iter().map(|s| s.to_string())));
    let job = Job::new("what do they say?", h.join("work"));
    if let Some(ms) = stop_after {
        let stop = job.stop.clone();
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(ms));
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

#[test]
fn what_is_said_is_written_down() {
    let h = home();
    let runs = || std::fs::read_to_string(h.join("runs")).unwrap_or_default().lines().count();
    let t = run(&h, &["```hear My meeting.m4a\nspeakers: yes\n```", "```hear My meeting.m4a\nspeakers: Anna, Ben\nsave: sub/talk.srt, talk.txt\n```\n```hear message.opus```",
        "```hear broken.mp4```\n```hear killed.wav```\n```hear gone.wav```\n```hear message.opus loudly```\n```read message.opus```\n```hear message.opus\nsave: x.docx\n```",
        "```write plan.md\nWe open on Friday, 9 January 2027.\n```", "They open on 9 January."], None);
    let has = |i: usize, s: &str| assert!(t[i].contains(s), "{i}: {s}\n{}", t[i]);
    has(1, "HEARD My meeting.m4a (1:05, 2 speakers):\n[0:00] Speaker 1: We open on Friday, 9 January 2027.\n[0:02] Speaker 2: Fine with me.\n[0:05] Speaker 1: (someone speaks: not made out)\n");
    has(1, "speakers: Anna, Ben");
    // with the names, and as subtitles: not heard again
    has(2, "[0:02] Ben: Fine with me.");
    has(2, "saved: sub/talk.srt. saved: talk.txt");
    let srt = std::fs::read_to_string(h.join("work/sub/talk.srt")).unwrap();
    assert!(srt.starts_with("1\n00:00:00,100 --> 00:00:0") && srt.contains("Fine with me.") && !srt.contains("made out"), "{srt}");
    assert!(std::fs::read_to_string(h.join("work/talk.txt")).unwrap().contains("Anna: We open"));
    // the first model didn't know the language: what it made of it is never told
    has(2, "HEARD message.opus (0:03, Japanese):\n[0:00] お弁当です。");
    assert!(!t[2].contains("Uchino"), "{}", t[2]);
    has(2, "Whisper");
    has(3, "[hear: there is no sound in it]");
    has(3, "[hear: out of memory]");
    has(3, "/work/gone.wav]");
    has(3, "\"loudly\" isn't understood");
    has(3, "What is said in it: ```hear message.opus```");
    has(3, "x.docx: it can be saved as .srt");
    assert_eq!(runs(), 5, "once each, and the message twice");
    // whoever said it got the day wrong: the AI hears of it before the user relies on it
    has(4, "2027-01-09 is a Saturday");
    // stopped in the middle of it
    let t0 = std::time::Instant::now();
    run(&h, &["```hear endless.wav```", "x"], Some(1500));
    assert!(t0.elapsed().as_secs() < 20, "{:?}", t0.elapsed());
    std::fs::remove_dir_all(&h).unwrap();
}
