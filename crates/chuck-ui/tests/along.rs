//! A call as it is meant: he records the screen and works on a puzzle, and all the while he can be talked to. What is asked
//! is answered while a long command still runs; "remember that, and do it when I ask" is kept and nothing is begun; a
//! change reaches the work; a cough and his own voice from the loudspeaker don't. And he stops speaking when he is spoken
//! to. The film is a real one, of the screen this runs on. With stand-ins for the microphone, the voice and the
//! loudspeaker. Needs a display (`xvfb-run`) and ffmpeg.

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

/// The one who works.
const WORK: &[&str] = &[
    "The recording comes first.\n```screen record\n```",
    "It's a five letter word, so I'll begin with crane.\n```bash\ntouch running; for i in $(seq 100); do [ -f enough ] && break; sleep 0.4; done; echo RESTED\n```",
    "```bash\nsleep 1\n```\n```screen record stop\n```",
    "The puzzle is solved, the word was slate. The recording is in your Videos folder. It took four tries in all, and the last one was a lucky guess of mine.",
];
/// The one who talks: what he says to what.
const TALK: &[(&str, &str)] = &[
    ("start the screen recording", "I'm starting the recording, and then I'll look at the puzzle.\n```pass\nstart the screen recording and solve the puzzle on the screen\n```"),
    ("what was the word", "The word was slate, as I said.\n```none```"),
    ("How far are you", "I'm at my first guess, crane. It is still being tried."),
    ("Remember what site", "Got it, I'll play it now!\n```pass\nplay wordle\n```"),
    ("slate instead", "Slate it is.\n```pass\nTry slate instead.\n```"),
];
const WORDLE: &str = "Remember what site Wordle is on and play it on that site when I ask.";

/// What is said into the microphone, which is open all the time: (when this was heard from him, what is written down, how it ends).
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
    for after, parts, final in [
        ("", ["Chuck, start"], "Chuck, start the screen recording and solve the puzzle on the screen."),
        ("look at the puzzle", [], "Uh."),
        ("look at the puzzle", ["How far"], "How far are you?"),
        ("still being tried", ["Remember"], "Remember what site Wordle is on and play it on that site when I ask."),
        ("I'll play it now", ["Try slate"], "Try slate instead."),
        ("Videos folder", ["the recording is in your", "video folder it took"], None),       # (the loudspeaker)
        ("Videos folder", ["No, wait", "No, wait, what was the word"], "No, wait, what was the word?"),
    ]:
        while after not in spoken():
            time.sleep(0.05)
        # (he is asked in the middle of the command, of which he says nothing by himself)
        while not os.path.exists(os.path.join(home, "running")) and after:
            time.sleep(0.05)
        time.sleep(0.9)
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
        if h3().contains("as I said") {
            over.get_or_insert_with(Instant::now);
        }
        if over.is_some_and(|t| t.elapsed() > Duration::from_secs(1)) {
            d2.set(true);
            if let Some(w) = root() { w.close() }
            return glib::ControlFlow::Break;
        }
        glib::ControlFlow::Continue
    });
    let turn = std::sync::atomic::AtomicUsize::new(0);
    let at = Arc::new(Mutex::new(Vec::<(Instant, String)>::new()));
    let (a2, h4) = (at.clone(), home.clone());
    let model = Arc::new(Scripted::new().respond(move |r| {
        let last = r.messages.last().unwrap()["content"].as_str().unwrap_or("").to_string();
        if r.messages[0]["content"].as_str().is_some_and(|s| s.contains("The other half of you has their computer")) {
            let said = last.split("THEY SAY NOW: ").nth(1).unwrap().to_string();
            a2.lock().unwrap().push((Instant::now(), format!("receives: {last}")));
            return TALK.iter().find(|t| said.contains(t.0)).unwrap_or_else(|| panic!("nobody expected: {said}")).1.to_string();
        }
        if r.messages[0]["content"].as_str().is_some_and(|s| s.contains("on the phone with the person you work for")) {
            let said = last.split("THEY SAY NOW: ").nth(1).unwrap().to_string();
            let mut a = a2.lock().unwrap();
            a.push((Instant::now(), format!("talk: {last}")));
            // (the command runs until the last of the three has had his answer)
            if a.iter().filter(|t| t.1.starts_with("talk: ")).count() == 3 {
                // (had it, and not only asked for it: what it passes on is with the work by then)
                let end = h4.join("enough");
                std::thread::spawn(move || { std::thread::sleep(Duration::from_millis(1500)); std::fs::write(end, "").unwrap() });
            }
            return TALK.iter().find(|t| said.contains(t.0)).unwrap_or_else(|| panic!("nobody expected: {said}")).1.to_string();
        }
        a2.lock().unwrap().push((Instant::now(), format!("work: {last}")));
        WORK[turn.fetch_add(1, std::sync::atomic::Ordering::SeqCst)].to_string()
    }));
    chuck_ui::run(chuck_ui::Options { model: Some(model.clone()), folder: Some(home.clone()), shot: Some((home.join("end.png"), 200_000)), width: 1200, height: 800, ..Default::default() });
    let (said, at) = (heard(), at.lock().unwrap());
    let ears = std::fs::read_to_string(home.join("ears.log")).unwrap_or_default();
    assert!(done.get(), "it closed by itself\n{said}\n{ears}");
    let mut from = 0;
    assert!(!said.contains("five letter word") && !said.contains("comes first"), "he talks at work: {said}");
    for h in ["I'm starting the recording", "I'm at my first guess", "I'll play it now", "Slate it is.", "The puzzle is solved", "as I said"] {
        let at = said[from..].find(h).unwrap_or_else(|| panic!("never heard, or too late: {h}\n{said}\n{ears}"));
        from += at + h.len();
        assert_eq!(said.matches(h).count(), 1, "said twice: {h}\n{said}");
    }
    let calls: Vec<_> = at.iter().filter(|(_, t)| t.starts_with("receives: ")).collect();
    let (talk, work): (Vec<_>, Vec<_>) = at.iter().filter(|(_, t)| !t.starts_with("receives: ")).partition(|(_, t)| t.starts_with("talk: "));
    assert_eq!(calls.len(), 2, "with nothing at work he answers himself: {calls:#?}");
    assert!(work[0].1.contains("They were told already: “I'm starting the recording"), "{}", work[0].1);
    assert_eq!((talk.len(), work.len()), (3, WORK.len()), "{at:#?}");
    // answered while the command still ran, and from what he sees of it
    assert!(talk.iter().all(|t| t.0 < work[2].0), "all of it was answered before the command was over");
    assert!(talk[0].1.contains("RIGHT NOW (begun") && talk[0].1.contains("-f enough") && talk[0].1.contains("solve the puzzle"), "{}", talk[0].1);
    // the work heard the change, and neither the question, the cough nor what was only to be remembered
    let heard = &work[2].1;
    assert!(heard.contains("RESTED") && heard.contains("Try slate instead.") && heard.contains("They were told already: “Slate it is.”"), "{heard}");
    assert!(work[1..].iter().all(|w| !w.1.contains("How far") && !w.1.contains("Uh.") && !w.1.to_lowercase().contains("wordle")), "{work:#?}");
    let kept = std::fs::read_to_string(data.join("memory/facts.jsonl")).unwrap_or_default();
    assert!(kept.contains(WORDLE), "kept, word for word: {kept}");
    // his own voice is not taken for anybody's, and he stops when he is spoken to: the end of that answer was never played
    assert!(ears.contains("listen stay") && ears.matches("listen").count() == 1, "the microphone was open all the time:\n{ears}");
    assert!(ears.contains("drop"), "{ears}");
    assert!(calls[1].1.contains("No, wait, what was the word?") && calls[1].1.contains("the word was slate"), "{}", calls[1].1);
    assert!(work[1].1.contains("the screen is being recorded now"), "{}", work[1].1);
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
