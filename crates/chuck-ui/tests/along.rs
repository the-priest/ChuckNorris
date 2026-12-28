//! "Chuck, start the screen recording and solve the puzzle": a call in which he records the screen, works on it, tells what
//! he is at while he does it, and is spoken to in the middle of that. The film is a real one, of the screen this runs on.
//! With stand-ins for the microphone, the voice and the loudspeaker. Needs a display (`xvfb-run`) and ffmpeg.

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
    "I'm starting the recording, and then I'll look at the puzzle.\n```screen record\n```",
    "It's a five letter word, so I'll begin with crane.\n```bash\nsleep 4\n```",
    "Slate it is, as you say. That one fits.\n```bash\nsleep 1\n```\n```screen record stop\n```",
    "The puzzle is solved, the word was slate. The recording is in your Videos folder.",
];

/// What is said into the microphone: the order, and once he works something more.
const EARS: &str = r#"
import json, os, sys, time
args = [a for a in sys.argv[1:] if a != "-u"]
home = os.environ["HOME"]
print(json.dumps({"event": "ready"}), flush=True)
n = 0
for line in sys.stdin:
    cmd = json.loads(line)
    if cmd["cmd"] == "cancel":
        print(json.dumps({"event": "cancelled"}), flush=True)
        continue
    if cmd["cmd"] != "listen":
        continue
    print(json.dumps({"event": "listening"}), flush=True)
    done = open(os.path.join(home, "said"), "a+")
    done.seek(0)
    had = done.read()
    voice = open(os.path.join(home, "veteran.log")).read() if os.path.exists(os.path.join(home, "veteran.log")) else ""
    say = None
    if "1" not in had:
        say, mark = "Chuck, start the screen recording and solve the puzzle on the screen.", "1"
    elif "2" not in had and "begin with crane" in voice:
        say, mark = "Uh.", "2"
    elif "2" in had and "3" not in had:
        say, mark = "Try slate instead.", "3"
    if say:
        done.write(mark); done.close()
        time.sleep(0.3)
        for e in ({"event": "speech"}, {"event": "partial", "text": say}, {"event": "final", "text": say}):
            print(json.dumps(e), flush=True)
"#;

fn exe(p: &Path, body: &str) {
    std::fs::write(p, body).unwrap();
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn main() {
    let there = |b: &str| std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(b).is_file()));
    if std::env::var_os("DISPLAY").is_none() || std::env::var_os("WAYLAND_DISPLAY").is_some() || !there("ffmpeg") {
        eprintln!("skipped: no X display (run it under xvfb-run), or no ffmpeg");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-along-{}", std::process::id()));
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
    exe(&bin.join("paplay"), "#!/bin/sh\ncat > /dev/null\n");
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
    let now = Arc::new(Mutex::new("the start".to_string()));
    let wrong = complaints(&now);
    let done = Rc::new(Cell::new(false));
    let (d2, h2, t0) = (done.clone(), home.clone(), Instant::now());
    let heard = move || std::fs::read_to_string(h2.join("veteran.log")).unwrap_or_default().replace('\n', " ");
    let (h3, mut begun, mut over) = (heard.clone(), false, None::<Instant>);
    glib::timeout_add_local(Duration::from_millis(60), move || {
        assert!(t0.elapsed() < Duration::from_secs(80), "it never came to an end; heard:\n{}", h3());
        let Some((_, on)) = on_screen().filter(|_| root().is_some()) else { return glib::ControlFlow::Continue };
        if !begun {
            if let Some(b) = on.iter().find(|w| w.is_mapped() && w.tooltip_text().is_some_and(|t| t.starts_with("Talk with Chuck"))).and_then(|w| w.clone().downcast::<gtk::Button>().ok()) {
                b.emit_clicked();
                begun = true;
            }
        }
        if h3().contains("in your Videos folder") {
            over.get_or_insert_with(Instant::now);
        }
        if over.is_some_and(|t| t.elapsed() > Duration::from_secs(1)) {
            d2.set(true);
            if let Some(w) = root() { w.close() }
            return glib::ControlFlow::Break;
        }
        glib::ControlFlow::Continue
    });
    let model = Arc::new(Scripted::new().replies(REPLIES.iter().copied()));
    chuck_ui::run(chuck_ui::Options { model: Some(model.clone()), folder: Some(home.clone()), shot: Some((home.join("end.png"), 200_000)), width: 1200, height: 800, ..Default::default() });
    assert!(done.get(), "it closed by itself");
    // he told what he was at, in the moment he was
    let said = heard();
    let mut from = 0;
    for h in ["I'm starting the recording", "begin with crane.", "Slate it is, as you say.", "The puzzle is solved"] {
        let at = said[from..].find(h).unwrap_or_else(|| panic!("never heard, or too late: {h}\n{said}"));
        from += at + h.len();
        assert_eq!(said.matches(h).count(), 1, "said twice: {h}\n{said}");
    }
    // what was said to him while he worked reached that very job, and a cough didn't
    let seen = model.seen.lock().unwrap();
    let asks: Vec<String> = seen.iter().map(|r| r.messages.iter().filter(|m| m["role"] == "user").map(|m| m["content"].as_str().unwrap_or("").to_string()).collect::<Vec<_>>().join("\n")).collect();
    assert_eq!(asks.len(), REPLIES.len(), "one job, from the first word to the last");
    assert!(!asks[1].contains("Try slate") && asks[2].contains("Try slate instead."), "{}", asks[2]);
    assert!(!asks[3].contains("Uh."), "{}", asks[3]);
    assert!(asks[1].contains("the screen is being recorded now"), "{}", asks[1]);
    // and the film is there, as long as that took
    let films: Vec<_> = std::fs::read_dir(home.join("Videos")).unwrap().flatten().map(|e| e.path()).collect();
    assert!(films.len() == 1 && films[0].extension().is_some_and(|e| e == "mp4"), "{films:?}");
    let long = chuck_device::record::length(&films[0]).expect("it plays");
    assert!(long > 4.0 && long < 60.0, "{long} s");
    let wrong = wrong.lock().unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let _ = std::fs::remove_dir_all(&home);
    println!("a call while he works: recorded {long:.0} s, heard in the middle of it, told as it went: ok");
}
