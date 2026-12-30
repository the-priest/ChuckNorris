//! On a call, once his own voice is known and taken out of the microphone: somebody makes a sound while he speaks, and he falls
//! silent at once, in the middle of a word. It was a cough: he goes on from there, and not a word is missing. It was somebody:
//! he stays silent, and answers. With stand-ins for the microphone, the voice and the loudspeaker. Needs a display (`xvfb-run`).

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

const LONG: &str = "There are three rooms in this house, and each of them has a window to the garden, where the old apple tree stands that somebody planted long ago.";

/// Says when it did what, in the same clock as the loudspeaker.
const EARS: &str = r#"
import json, os, sys, threading, time
home = os.environ["HOME"]
def out(**e):
    print(json.dumps(e), flush=True)
def log(what):
    open(os.path.join(home, "times.log"), "a").write(f"{time.time():.3f} {what}\n")
def spoken(t):
    p = os.path.join(home, "kokoro.log")
    return os.path.exists(p) and open(p).read().count(t)
def call():
    out(event="listening")
    time.sleep(0.5)
    out(event="speech")
    out(event="final", text="Tell me about the house.")
    out(event="listening")
    while not spoken("three rooms"):
        time.sleep(0.02)
    out(event="clear", **{"is": True})
    time.sleep(1.2)
    log("cough")
    out(event="speech")
    time.sleep(0.8)
    out(event="listening")
    log("over")
    time.sleep(1.5)
    log("you")
    out(event="speech")
    time.sleep(0.4)
    out(event="partial", text="And the")
    time.sleep(0.3)
    out(event="final", text="And the garden?")
    out(event="listening")
out(event="ready")
for line in sys.stdin:
    cmd = json.loads(line)
    if cmd["cmd"] == "cancel":
        out(event="cancelled")
    if cmd["cmd"] == "listen":
        assert cmd["stay"], cmd
        threading.Thread(target=call, daemon=True).start()
"#;

/// As long as the sound is, it takes; when each tenth of a second of it was played is written down.
const PLAYER: &str = r#"#!/usr/bin/env python3
import os, sys, time
f = open(os.path.join(os.environ["HOME"], "times.log"), "a")
while True:
    b = sys.stdin.buffer.read(4800)
    if not b: break
    f.write(f"{time.time():.3f} play {os.getpid()} {max(b)}\n"); f.flush()
    time.sleep(len(b) / 48000)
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
    let home = std::env::temp_dir().join(format!("chuck-interrupts-{}", std::process::id()));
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
    std::fs::write(home.join(".config/chucknorris/settings.json"), r#"{"tts": false, "access": "full", "skills_auto": false}"#).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    std::env::set_var("PATH", format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default()));
    std::env::set_var("FAKE_REAL", "1");
    let now = Arc::new(Mutex::new("the start".to_string()));
    let wrong = complaints(&now);
    let done = Rc::new(Cell::new(false));
    let (d2, h2, t0) = (done.clone(), home.clone(), Instant::now());
    let heard = move || std::fs::read_to_string(h2.join("kokoro.log")).unwrap_or_default();
    let (h3, mut begun, mut over) = (heard.clone(), false, None::<Instant>);
    glib::timeout_add_local(Duration::from_millis(40), move || {
        assert!(t0.elapsed() < Duration::from_secs(60), "it never came to an end; heard:\n{}", h3());
        let Some((_, on)) = on_screen().filter(|_| root().is_some()) else { return glib::ControlFlow::Continue };
        if !begun {
            if let Some(b) = on.iter().find(|w| w.is_mapped() && w.tooltip_text().is_some_and(|t| t.starts_with("Talk with Chuck"))).and_then(|w| w.clone().downcast::<gtk::Button>().ok()) {
                b.emit_clicked();
                begun = true;
            }
        }
        if h3().contains("full of roses") { over.get_or_insert_with(Instant::now); }
        if over.is_some_and(|t| t.elapsed() > Duration::from_secs(2)) {
            d2.set(true);
            if let Some(w) = root() { w.close() }
            return glib::ControlFlow::Break;
        }
        glib::ControlFlow::Continue
    });
    // (both are answered on the phone: nothing is at work)
    let model = Arc::new(Scripted::new().respond(|r| {
        let last = r.messages.last().unwrap()["content"].as_str().unwrap_or("").to_string();
        assert!(r.messages[0]["content"].as_str().is_some_and(|s| s.contains("The other half of you has their computer")), "it became a job: {last}");
        if last.ends_with("And the garden?") { "The garden is full of roses.\n```none```".into() } else { format!("{LONG}\n```none```") }
    }));
    chuck_ui::run(chuck_ui::Options { model: Some(model), folder: Some(home.clone()), shot: Some((home.join("end.png"), 200_000)), width: 1200, height: 800, ..Default::default() });
    assert!(done.get(), "it closed by itself");
    let log = std::fs::read_to_string(home.join("times.log")).unwrap();
    let at = |what: &str| log.lines().find(|l| l.ends_with(what)).unwrap_or_else(|| panic!("no {what} in\n{log}")).split(' ').next().unwrap().parse::<f64>().unwrap();
    let played: Vec<(f64, &str)> = log.lines().filter(|l| l.contains(" play ")).map(|l| { let w: Vec<&str> = l.split(' ').collect(); (w[0].parse().unwrap(), w[2]) }).collect();
    let (cough, nobody, you) = (at("cough"), at("over"), at("you"));
    let he = played.iter().rfind(|p| p.0 < cough).unwrap().1;
    let between = |a: f64, b: f64| played.iter().filter(|p| p.1 == he && p.0 > a && p.0 < b).count();
    assert!(between(cough - 1.0, cough) >= 6, "he was speaking\n{log}");
    assert!(between(cough + 0.35, nobody) == 0, "he falls silent at a sound\n{log}");
    assert!(between(nobody, you) >= 8, "it was nobody, and he goes on\n{log}");
    assert!(between(you + 0.35, you + 60.0) == 0, "it was somebody, and he stays silent\n{log}");
    let wrong = wrong.lock().unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let _ = std::fs::remove_dir_all(&home);
    println!("silent at a sound, on again after a cough, and silent for somebody: ok");
}
