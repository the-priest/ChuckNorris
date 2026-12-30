//! He works faster than anybody can tell of it: on a call he says one sentence when he begins, is silent while he works, and
//! tells the result when it is there. With a loudspeaker that takes as long as a real one, and stand-ins for the
//! microphone and the voice. Needs a display (`xvfb-run`).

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

const REPLIES: &[&str] = &[
    "I'll solve the puzzle that is on the screen now. The first guess is crane, since it has the letters that come up most often, and after that I look at which of them turned green or yellow and go on from there.\n```bash\nsleep 0.3\n```",
    "Crane shows two letters in the right place already.\n```bash\nsleep 0.3\n```",
    "The next guess is slate, which keeps both of them.\n```bash\nsleep 0.3\n```",
    "Now there is only one word left that fits.\n```bash\nsleep 0.3\n```",
    "Solved: the word was slate.",
];

const EARS: &str = r#"
import json, os, sys, time
home = os.environ["HOME"]
print(json.dumps({"event": "ready"}), flush=True)
for line in sys.stdin:
    cmd = json.loads(line)
    if cmd["cmd"] == "cancel":
        print(json.dumps({"event": "cancelled"}), flush=True)
    if cmd["cmd"] != "listen":
        continue
    print(json.dumps({"event": "listening"}), flush=True)
    if not os.path.exists(os.path.join(home, "said")):
        open(os.path.join(home, "said"), "w").close()
        for e in ({"event": "speech"}, {"event": "final", "text": "Solve the puzzle on the screen."}):
            print(json.dumps(e), flush=True)
"#;

/// As long as the sound is, it takes; when each second of it began is written down.
const PLAYER: &str = r#"#!/usr/bin/env python3
import os, sys, time
at = time.time()
while True:
    b = sys.stdin.buffer.read1(9600)
    if not b: break
    at = max(at, time.time()) + len(b) / 48000
    time.sleep(max(0, at - time.time()))
"#;

fn exe(p: &Path, body: &str) {
    std::fs::write(p, body).unwrap();
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() || std::env::var_os("WAYLAND_DISPLAY").is_some() {
        eprintln!("skipped: no X display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-keeps-{}", std::process::id()));
    let data = home.join(".local/share/chucknorris");
    for d in ["voice/bin", "voices/kokoro", "voices/stt/moonshine-base-en"] {
        std::fs::create_dir_all(data.join(d)).unwrap();
    }
    for f in ["kokoro/kokoro-v1.0.onnx", "kokoro/voices-v1.0.bin", "stt/silero_vad.onnx", "stt/moonshine-base-en/preprocess.onnx", "stt/moonshine-base-en/encode.int8.onnx",
              "stt/moonshine-base-en/uncached_decode.int8.onnx", "stt/moonshine-base-en/cached_decode.int8.onnx", "stt/moonshine-base-en/tokens.txt"] {
        std::fs::write(data.join("voices").join(f), "x").unwrap();
    }
    std::fs::write(home.join("ears.py"), EARS).unwrap();
    exe(&data.join("voice/bin/python"), &format!("#!/bin/sh\ncase \"$*\" in *stt_server*) exec python3 \"$HOME/ears.py\" \"$@\";; esac\nexec python3 {}/../chuck-voice/tests/fake_voice.py \"$@\"\n", env!("CARGO_MANIFEST_DIR")));
    let bin = home.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    exe(&bin.join("paplay"), PLAYER);
    exe(&bin.join("arecord"), "#!/bin/sh\nexec sleep 30\n");
    std::fs::create_dir_all(home.join(".config/chucknorris")).unwrap();
    std::fs::write(home.join(".config/chucknorris/settings.json"), r#"{"tts": false, "access": "full", "kokoro_voice": "veteran", "skills_auto": false}"#).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    std::env::set_var("PATH", format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default()));
    std::fs::create_dir_all(chuck_voice::veteran::dir()).unwrap();
    for (f, long) in chuck_voice::veteran::files() {
        std::fs::File::create(f).unwrap().set_len(long).unwrap();
    }
    std::env::set_var("FAKE_REAL", "1");
    let now = Arc::new(Mutex::new("the start".to_string()));
    let wrong = complaints(&now);
    let (done, over) = (Rc::new(Cell::new(false)), Arc::new(Mutex::new(None::<Instant>)));
    let (d2, h2, t0, o2) = (done.clone(), home.clone(), Instant::now(), over.clone());
    let heard = move || std::fs::read_to_string(h2.join("veteran.log")).unwrap_or_default();
    let (h3, mut begun, late) = (heard.clone(), false, Rc::new(Cell::new(None::<Duration>)));
    let l2 = late.clone();
    glib::timeout_add_local(Duration::from_millis(40), move || {
        assert!(t0.elapsed() < Duration::from_secs(60), "it never came to an end; heard:\n{}", h3());
        let Some((_, on)) = on_screen().filter(|_| root().is_some()) else { return glib::ControlFlow::Continue };
        if !begun {
            if let Some(b) = on.iter().find(|w| w.is_mapped() && w.tooltip_text().is_some_and(|t| t.starts_with("Talk with Chuck"))).and_then(|w| w.clone().downcast::<gtk::Button>().ok()) {
                b.emit_clicked();
                begun = true;
            }
        }
        // it has said all of it, and listens again
        let listens = on.iter().any(|w| w.is_mapped() && w.downcast_ref::<gtk::Label>().is_some_and(|l| l.text() == "Go ahead, I'm listening."));
        if let Some(t) = o2.lock().unwrap().filter(|_| listens && h3().contains("Solved")) {
            l2.set(Some(t.elapsed()));
            d2.set(true);
            if let Some(w) = root() { w.close() }
            return glib::ControlFlow::Break;
        }
        glib::ControlFlow::Continue
    });
    let model = Arc::new(Scripted::new().respond(move |r| {
        // (nobody answers the phone: then it is a job like any other)
        if r.messages[0]["content"].as_str().is_some_and(|s| s.contains("The other half of you has their computer")) { return String::new() }
        let n = r.messages.iter().filter(|m| m["role"] == "assistant").count();
        if n + 1 >= REPLIES.len() { over.lock().unwrap().get_or_insert_with(Instant::now); }
        REPLIES[n.min(REPLIES.len() - 1)].to_string()
    }));
    chuck_ui::run(chuck_ui::Options { model: Some(model), folder: Some(home.clone()), shot: Some((home.join("end.png"), 200_000)), width: 1200, height: 800, ..Default::default() });
    assert!(done.get(), "it closed by itself");
    let said = heard();
    assert!(said.contains("Solved: the word was slate.") || said.contains("Solved"), "{said}");
    assert!(said.contains("I'll solve the puzzle that is on the screen now.") && !said.contains("since it has the letters"), "one sentence, to its end:\n{said}");
    assert!(!["two letters in the right place", "The next guess", "only one word left"].iter().any(|t| said.contains(t)), "he talks at work:\n{said}");
    // (the one it is saying is said to its end, and what is no longer true by then isn't begun)
    let late = late.get().unwrap();
    assert!(late < Duration::from_secs(20), "the result was told {late:?} after it was there, its own two seconds in it:\n{said}");
    let wrong = wrong.lock().unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let _ = std::fs::remove_dir_all(&home);
    println!("solved, and told {:.1} s later, all of that said; on the way: {:?}", late.as_secs_f64(), said.lines().collect::<Vec<_>>());
}
