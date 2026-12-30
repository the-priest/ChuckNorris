//! What he says on the phone he does. The one who talks is an AI, and now and then it says "I'll look into it" and forgets the
//! line that tells the one who works: nothing began, and asked about it he said that it was being looked into. Now whoever
//! promises has to have told somebody, and with nothing at work he knows that nothing is.
//! With stand-ins for the microphone, the voice and the loudspeaker. Needs a display (`xvfb-run`).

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

/// The one who talks: as it should be once, then forgotten, nothing to do, and forgotten with a claim on top of it.
const TALK: &[(&str, &str)] = &[
    ("What's in the news", "I'll have a look at the news.\n```pass\nlook up the news of today\n```"),
    ("caster thing", "About the Castro grandson: I'll see what's been reported on him."),
    ("Very good", "You're welcome."),
    ("for a living", "It's being looked into right now.\n```none```"),
];
/// Asked whether he promised something.
const CHECK: &[(&str, &str)] = &[
    ("caster thing", "Find out what has been reported on Raúl Castro's grandson and his part in the talks."),
    ("Very good", "-"),
    ("for a living", "Find out what Raúl Castro's grandson does for a living."),
];
/// The one who works: (what he has to have been told, what he finds).
const WORK: &[(&str, &str)] = &[
    ("look up the news of today", "Raúl Castro's grandson was seen at the talks."),
    ("Find out what has been reported on Raúl Castro's grandson", "He is forty one, and he led the talks himself."),
    ("Find out what Raúl Castro's grandson does for a living", "He runs his own bodyguards."),
];

/// What is said into the microphone: (when this was heard from him, what is written down).
const EARS: &str = r#"
import json, os, sys, threading, time
home = os.environ["HOME"]
def out(**e):
    print(json.dumps(e), flush=True)
def log(what):
    open(os.path.join(home, "ears.log"), "a").write(f"{time.time():.2f} {what}\n")
def spoken():
    p = os.path.join(home, "veteran.log")
    return open(p).read() if os.path.exists(p) else ""
def call():
    out(event="listening")
    for after, final in [
        ("", "What's in the news?"),
        ("at the talks", "That's very interesting bro. Can you tell me more about that caster thing?"),
        ("led the talks himself", "Very good very good"),
        ("You're welcome", "And what does he do for a living?"),
        ("looked into right now", None),
    ]:
        parts = []
        while after not in spoken():
            time.sleep(0.05)
        time.sleep(6 if after else 0.9)      # (he has ended)
        out(event="speech")
        for p in parts:
            out(event="partial", text=p)
            time.sleep(0.25)
        if final:
            log("said " + final)
            out(event="final", text=final)
        out(event="listening")
out(event="ready")
begun = 0
for line in sys.stdin:
    cmd = json.loads(line)
    log(cmd["cmd"] + (" stay" if cmd.get("stay") else ""))
    if cmd["cmd"] == "cancel":
        out(event="cancelled")
    if cmd["cmd"] == "listen":
        begun += 1
        if begun == 1:
            threading.Thread(target=call, daemon=True).start()
        else:
            out(event="listening")
"#;

fn exe(p: &Path, body: &str) {
    std::fs::write(p, body).unwrap();
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-promises-{}", std::process::id()));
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
    exe(&bin.join("paplay"), "#!/usr/bin/env python3\nimport sys, time\nn = len(sys.stdin.buffer.read())\ntime.sleep(min(n / 48000, 6))\n");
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
    let done = Rc::new(Cell::new(false));
    let (d2, h2, t0) = (done.clone(), home.clone(), Instant::now());
    let heard = move || std::fs::read_to_string(h2.join("veteran.log")).unwrap_or_default().replace('\n', " ");
    let (h3, mut begun) = (heard.clone(), false);
    glib::timeout_add_local(Duration::from_millis(60), move || {
        assert!(t0.elapsed() < Duration::from_secs(90), "it never came to an end; heard:\n{}", h3());
        let Some((_, on)) = on_screen().filter(|_| root().is_some()) else { return glib::ControlFlow::Continue };
        if !begun {
            if let Some(b) = on.iter().find(|w| w.is_mapped() && w.tooltip_text().is_some_and(|t| t.starts_with("Talk with Chuck"))).and_then(|w| w.clone().downcast::<gtk::Button>().ok()) {
                b.emit_clicked();
                begun = true;
            }
        }
        if h3().contains("his own bodyguards") {
            d2.set(true);
            if let Some(w) = root() { w.close() }
            return glib::ControlFlow::Break;
        }
        glib::ControlFlow::Continue
    });
    let work = Arc::new(Mutex::new(Vec::<String>::new()));
    let (w2, asked) = (work.clone(), Arc::new(Mutex::new(Vec::<String>::new())));
    let a2 = asked.clone();
    let model = Arc::new(Scripted::new().respond(move |r| {
        let (first, last) = (r.messages[0]["content"].as_str().unwrap_or("").to_string(), r.messages.last().unwrap()["content"].as_str().unwrap_or("").to_string());
        let answers = |all: &[(&str, &str)], to: &str| all.iter().find(|t| to.contains(t.0)).unwrap_or_else(|| panic!("nobody expected: {to}")).1.to_string();
        let said = last.split("THEY SAY NOW: ").nth(1).unwrap_or("").to_string();
        if first.contains("The other half of you has their computer") {
            a2.lock().unwrap().push(last.clone());
            return answers(TALK, &said);
        }
        if first.starts_with("You check one thing about a phone call") {
            assert!(said.contains("CHUCK ANSWERED: "), "{said}");
            return answers(CHECK, &said);
        }
        let mut w = w2.lock().unwrap();
        w.push(last.clone());
        answers(&WORK[w.len() - 1..w.len()], &last)
    }));
    chuck_ui::run(chuck_ui::Options { model: Some(model), folder: Some(home.clone()), shot: Some((home.join("end.png"), 200_000)), width: 1200, height: 800, ..Default::default() });
    assert!(done.get(), "it closed by itself\n{}", heard());
    assert_eq!(work.lock().unwrap().len(), 3, "praise is no job, and each promise is one");
    let asked = asked.lock().unwrap();
    assert!(asked.len() == 4 && asked.iter().all(|a| a.contains("NOTHING IS AT WORK AT THIS MOMENT")), "{asked:#?}");
    let wrong = wrong.lock().unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let _ = std::fs::remove_dir_all(&home);
    println!("what he says on the phone, he does: ok");
}
