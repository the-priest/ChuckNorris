//! A call with Chuck, from "hello" to the last word: all of an answer is read out, in the order it was written, what stands
//! under a line across and what is in a small table too; what it says on the way as well, and nothing is cut off by what
//! comes next. Where it is from isn't. Once in Chuck's own voice, and once in the Veteran's, who makes ready what is still
//! being written. With stand-ins for the microphone, the voice and the loudspeaker. Needs a display (`xvfb-run`).

mod hands;

use adw::prelude::*;
use chuck_model::Scripted;
use gtk::glib;
use hands::{complaints, on_screen, root};
use std::cell::Cell;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const FIRST: &str = "Two things were wrong. The first is the clock: it ran nine minutes late, so the bank's page turned you away.\n\n\
    The second is the disk. It is nearly full, and that is why the updates stopped on Sunday. I'll check once more that both are right now.\n\n```bash\ntrue\n```";
const LAST: &str = "Both are right now ([Arch Wiki](https://wiki.archlinux.org/title/Time)).[1]\n\n---\n\nThe clock follows the internet again. Here is what the disk looks like:\n\n\
    | Folder | Size |\n|---|---|\n| Games | 40 GB |\n| Videos | 12 GB |\n\n***\n\nWould you like me to tidy the videos?\n\n**Sources:**\n- [Arch Wiki](https://wiki.archlinux.org)";
/// What has to be heard, in this order.
const HEARD: &[&str] = &["I'll see what is wrong there.", "Two things were wrong.", "it ran nine minutes late", "The second is the disk.", "why the updates stopped on Sunday", "I'll check once more", "Both are right now.",
    "The clock follows the internet again.", "Games: size 40 gigabytes.", "Videos: 12 gigabytes.", "Would you like me to tidy the videos?"];

fn exe(p: &Path, body: &str) {
    std::fs::write(p, body).unwrap();
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let Some(who) = std::env::var("CHUCK_CALL_WHO").ok() else {
        for who in ["kokoro", "veteran"] {
            let s = std::process::Command::new(std::env::current_exe().unwrap()).env("CHUCK_CALL_WHO", who).status().unwrap();
            assert!(s.success(), "{who}: {s}");
        }
        return;
    };
    let home = std::env::temp_dir().join(format!("chuck-call-{}", std::process::id()));
    let data = home.join(".local/share/chucknorris");
    for d in ["voice/bin", "voices/kokoro", "voices/stt/moonshine-base-en"] {
        std::fs::create_dir_all(data.join(d)).unwrap();
    }
    for f in ["kokoro/kokoro-v1.0.onnx", "kokoro/voices-v1.0.bin", "stt/silero_vad.onnx", "stt/moonshine-base-en/preprocess.onnx", "stt/moonshine-base-en/encode.int8.onnx",
              "stt/moonshine-base-en/uncached_decode.int8.onnx", "stt/moonshine-base-en/cached_decode.int8.onnx", "stt/moonshine-base-en/tokens.txt"] {
        std::fs::write(data.join("voices").join(f), "x").unwrap();
    }
    exe(&data.join("voice/bin/python"), &format!("#!/bin/sh\nexec python3 {}/../chuck-voice/tests/fake_voice.py \"$@\"\n", env!("CARGO_MANIFEST_DIR")));
    let bin = home.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    exe(&bin.join("paplay"), "#!/bin/sh\ncat > /dev/null\n");
    exe(&bin.join("arecord"), "#!/bin/sh\nexec sleep 30\n");
    std::fs::create_dir_all(home.join(".config/chucknorris")).unwrap();
    std::fs::write(home.join(".config/chucknorris/settings.json"), format!(r#"{{"tts": false, "fast_v2": true, "smart_v3": true, "access": "full", "kokoro_voice": "{}"}}"#, if who == "veteran" { "veteran" } else { "" })).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    std::env::set_var("PATH", format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default()));
    std::fs::create_dir_all(chuck_voice::veteran::dir()).unwrap();
    for (f, long) in chuck_voice::veteran::files() {
        std::fs::File::create(f).unwrap().set_len(long).unwrap();
    }
    // (each piece takes the voice a while: what comes next has every chance to cut it off)
    for (k, v) in [("FAKE_WAIT", "600"), ("FAKE_ONCE", "1"), ("FAKE_SLOW", "1")] {
        std::env::set_var(k, v);
    }
    let now = Arc::new(Mutex::new("the start".to_string()));
    let wrong = complaints(&now);
    let done = Rc::new(Cell::new(false));
    let (mut step, mut waited, d2, h2) = (0, Instant::now(), done.clone(), home.clone());
    let log = format!("{who}.log");
    let heard = move || std::fs::read_to_string(h2.join(&log)).unwrap_or_default().replace('\n', " ");
    let h3 = heard.clone();
    glib::timeout_add_local(Duration::from_millis(60), move || {
        let Some((_, on)) = on_screen().filter(|_| root().is_some()) else {
            waited = Instant::now();
            return glib::ControlFlow::Continue;
        };
        assert!(waited.elapsed() < Duration::from_secs(60), "step {step} never came; heard:\n{}", h3());
        let button = |tip: &str| on.iter().find(|w| w.is_mapped() && w.tooltip_text().is_some_and(|t| t.starts_with(tip))).and_then(|w| w.clone().downcast::<gtk::Button>().ok());
        let ok = match step {
            0 => button("Talk with Chuck").is_some_and(|b| { b.emit_clicked(); true }),
            // it has said all of it, and listens again
            1 => h3().contains("tidy the videos") && on.iter().any(|w| w.is_mapped() && w.downcast_ref::<gtk::Label>().is_some_and(|l| l.text() == "Go ahead, I'm listening.")),
            _ => {
                d2.set(true);
                if let Some(w) = root() { w.close() }
                return glib::ControlFlow::Break;
            }
        };
        if ok {
            (step, waited) = (step + 1, Instant::now());
        }
        glib::ControlFlow::Continue
    });
    let asked = Arc::new(Mutex::new(String::new()));
    let a2 = asked.clone();
    let model = Arc::new(Scripted::new().respond(move |r| {
        // (who answers the phone)
        if r.messages[0]["content"].as_str().is_some_and(|s| s.contains("The other half of you has their computer")) {
            return "I'll see what is wrong there.\n```pass\nfind out what is wrong\n```".into();
        }
        let n = r.messages.iter().filter(|m| m["role"] == "assistant").count();
        if n == 0 {
            *a2.lock().unwrap() = r.messages.last().unwrap()["content"].to_string();
        }
        if n == 0 { FIRST.to_string() } else { LAST.to_string() }
    }));
    chuck_ui::run(chuck_ui::Options { model: Some(model), folder: Some(home.clone()), shot: Some((home.join("end.png"), 200_000)), width: 1200, height: 800, ..Default::default() });
    assert!(done.get(), "it closed by itself");
    let said = heard();
    let mut from = 0;
    for h in HEARD {
        let at = said[from..].find(h).unwrap_or_else(|| panic!("never heard, or too late: {h}\n{said}"));
        from += at + h.len();
    }
    for h in HEARD {
        assert_eq!(said.matches(h).count(), 1, "said twice: {h}\n{said}");
    }
    assert!(!said.contains("Arch Wiki") && !said.to_lowercase().contains("source") && !said.contains("[1]") && !said.contains('|'), "{said}");
    let asked = asked.lock().unwrap();
    assert!(asked.contains("read out to them, all of it") && asked.contains("“I'll see what is wrong there.”"), "{asked}");
    let wrong = wrong.lock().unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let _ = std::fs::remove_dir_all(&home);
    println!("a call ({who}) says all of it, one thing after the other, and no source");
}
