//! The whole voice pipeline with stand-ins for the engines and the sound
//! server (a private HOME and PATH): Kokoro streamed gaplessly in order, a
//! broken Kokoro handing over to another voice, Stop, and listening.
//! (Its stand-ins are scripts, which Windows starts no program from.)
#![cfg(unix)]

use chuck_voice::{Ear, Ears, Heard, Prefs, Voice};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

fn exe(p: &Path, body: &str) {
    std::fs::write(p, body).unwrap();
    std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o755)).unwrap();
}

/// A private HOME with a "voice environment" and fake players, once.
fn home() -> &'static PathBuf {
    static H: OnceLock<PathBuf> = OnceLock::new();
    H.get_or_init(|| {
        let h = std::env::temp_dir().join(format!("chuck-voice-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&h);
        let data = h.join(".local/share/chucknorris");
        std::fs::create_dir_all(data.join("voice/bin")).unwrap();
        std::fs::create_dir_all(data.join("voices/kokoro")).unwrap();
        std::fs::create_dir_all(data.join("voices/stt/moonshine-base-en")).unwrap();
        for f in ["voices/kokoro/kokoro-v1.0.onnx", "voices/kokoro/voices-v1.0.bin", "voices/stt/silero_vad.onnx"] {
            std::fs::write(data.join(f), "x").unwrap();
        }
        for f in ["preprocess.onnx", "encode.int8.onnx", "uncached_decode.int8.onnx", "cached_decode.int8.onnx", "tokens.txt"] {
            std::fs::write(data.join("voices/stt/moonshine-base-en").join(f), "x").unwrap();
        }
        exe(&data.join("voice/bin/python"), &format!("#!/bin/sh\nexec python3 {}/tests/fake_voice.py \"$@\"\n",
                                                     env!("CARGO_MANIFEST_DIR")));
        let bin = h.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        // a raw player that keeps what it's given; a wav player that notes the file
        exe(&bin.join("paplay"), "#!/bin/sh\nif [ \"$1\" = --raw ]; then cat >> \"$HOME/played.raw\"; \
            else echo \"$1\" >> \"$HOME/played.wav.log\"; fi\n");
        exe(&bin.join("espeak-ng"), "#!/bin/sh\nwhile [ $# -gt 1 ]; do [ \"$1\" = -w ] && out=\"$2\"; [ \"$1\" = -v ] && lang=\"$2\"; shift; done\n\
            cat > /dev/null; head -c 200 /dev/zero > \"$out\"; echo spoken $lang >> \"$HOME/espeak.log\"\n");
        // (the listener is a stand-in too: it only wants to be told of one)
        exe(&bin.join("arecord"), "#!/bin/sh\nexec sleep 30\n");
        std::env::set_var("HOME", &h);
        std::env::set_var("PATH", format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default()));
        h
    })
}

fn wait_for(cond: impl Fn() -> bool, secs: u64) -> bool {
    let t0 = Instant::now();
    while t0.elapsed() < Duration::from_secs(secs) {
        if cond() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    cond()
}

#[test]
fn speaking_listening_and_stopping() {
    if chuck_voice::speak::which("python3").is_none() {
        return;
    }
    let h = home();
    let voice = Voice::new();
    let p = Prefs::default();
    assert_eq!(voice.engine_for(&p), Some("kokoro"));

    // Kokoro: every piece, in order, into one player stream, each with the silence that belongs after it
    let text = "Hello there.\n\n".to_string() + &"This is a longer sentence that keeps the voice busy for a while. ".repeat(12);
    let want = chuck_voice::clean::pieces(&chuck_voice::clean::clean(&text), 0);
    assert_eq!(want.len(), 13);
    voice.speak(&text, &p);
    let raw = h.join("played.raw");
    // (he reads faster than a voice speaks by itself, and pauses for as much less)
    let quiet = |s: f64| (24_000.0 * (s / 1.35)) as usize * 2;
    let probe = 2400 * 2; // 0.1 s of silence first: does the player work?
    let whole = probe + want.iter().map(|w| 4800 + quiet(w.pause)).sum::<usize>();
    assert!(wait_for(|| std::fs::metadata(&raw).is_ok_and(|m| m.len() as usize >= whole), 20), "every piece played");
    std::thread::sleep(Duration::from_millis(300));
    let pcm = std::fs::read(&raw).unwrap();
    let mut at = probe;
    for (i, w) in want.iter().enumerate() {
        assert_eq!(pcm[at], i as u8 + 1, "in order, none lost");
        assert!(pcm[at + 4800..at + 4800 + quiet(w.pause)].iter().all(|b| *b == 0), "then its pause");
        at += 4800 + quiet(w.pause);
    }
    assert_eq!(pcm.len(), at);
    assert!(want[0].pause > want[1].pause && want[1].pause > 0.3, "a paragraph's is the longer one: {want:?}");
    let log = std::fs::read_to_string(h.join("kokoro.log")).unwrap();
    assert_eq!(log.lines().next(), Some("Hello there."), "a short first piece: speech starts sooner");
    let speeds = || std::fs::read_to_string(h.join("kokoro.speed")).unwrap().lines().map(String::from).collect::<Vec<_>>();
    assert!(speeds().iter().all(|s| s == "1.35"), "{:?}", speeds());
    // what is made to be kept is said as people narrate
    let part = chuck_voice::record::Part { text: "Once upon a time there was a recording.".into(), ..Default::default() };
    let had = speeds().len();
    assert!(voice.record(&[part], &p, "en", &mut |_| Ok(()), &|| false, &mut |_| ()).is_ok());
    assert!(speeds().len() > had && speeds()[had..].iter().all(|s| s == "1.00"), "{:?}", speeds());
    // a second reply uses the same warm Kokoro (loading the model costs seconds)
    voice.speak("And one more thing.", &p);
    assert!(wait_for(|| std::fs::read_to_string(h.join("kokoro.log")).unwrap_or_default().contains("And one more thing."), 20));
    assert_eq!(std::fs::read_to_string(h.join("kokoro.starts")).unwrap().lines().count(), 1, "Kokoro stays warm");
    std::thread::sleep(Duration::from_millis(500));

    // what comes while something is said waits for its turn, and all of it is said; Stop ends that, too
    let read = || std::fs::read_to_string(h.join("kokoro.log")).unwrap_or_default();
    voice.then("The first thing takes a moment to say.", &p);
    voice.then("```\n```", &p);
    voice.then("The second thing comes after it.", &p);
    voice.then("The third thing is the last.", &p);
    assert!(wait_for(|| read().contains("The third thing is the last."), 20), "{}", read());
    let at = |t: &str| read().find(t).unwrap_or_else(|| panic!("never said: {t}"));
    assert!(at("The first thing") < at("The second thing") && at("The second thing") < at("The third thing") && voice.waiting() == 0);
    std::thread::sleep(Duration::from_millis(500));
    voice.then("The fourth thing takes a moment to say.", &p);
    voice.then("Nobody hears the fifth thing.", &p);
    voice.stop();
    std::thread::sleep(Duration::from_millis(700));
    assert!(!read().contains("the fifth thing") && voice.waiting() == 0);
    voice.speak("Something else is asked for now.", &p);
    assert!(wait_for(|| read().contains("Something else is asked for now."), 20));
    std::thread::sleep(Duration::from_millis(500));

    // Stop silences it before the end
    std::fs::remove_file(&raw).unwrap();
    std::env::set_var("FAKE_SLOW", "1");
    let voice2 = Voice::new();
    voice2.speak(&text, &p);
    assert!(wait_for(|| std::fs::metadata(&raw).is_ok_and(|m| m.len() > 0), 20));
    voice2.stop();
    std::thread::sleep(Duration::from_millis(1500));
    let played = std::fs::metadata(&raw).map(|m| m.len() as usize).unwrap_or(0);
    assert!(played < whole / 2, "stopped early: {played}");
    std::env::remove_var("FAKE_SLOW");

    // a Kokoro that breaks mid-reply: another voice reads the rest
    let voice3 = Voice::new();
    voice3.speak("First part is fine. BREAK here, and the rest must still be heard.", &Prefs::default());
    assert!(wait_for(|| h.join("espeak.log").exists(), 20), "espeak-ng took over");
    assert_eq!(voice3.engine_for(&p), Some("espeak"), "Kokoro rests for a while after breaking");

    // another language: by Kokoro's own speaker of it, by a voice of its own, else by espeak-ng, never with English sounds
    let who = || std::fs::read_to_string(h.join("kokoro.who")).unwrap_or_default().lines().last().unwrap_or_default().to_string();
    let voice4 = Voice::new();
    let n = voice4.speak("El informe está listo y no hay errores en la lista.", &p);
    assert!(wait_for(|| !voice4.speaking(n), 20) && voice4.trouble(n).is_none());
    assert_eq!(who(), "em_alex es -");
    let own = h.join(".local/share/chucknorris/voices/languages/de");
    std::fs::create_dir_all(&own).unwrap();
    for f in ["de_DE-thorsten-medium.onnx", "de_DE-thorsten-medium.onnx.json"] {
        std::fs::write(own.join(f), "x").unwrap();
    }
    for t in ["Der Bericht ist fertig, und es sind keine Fehler mehr in der Liste.", "Fertig."] {
        let n = voice4.speak(t, &p);
        assert!(wait_for(|| !voice4.speaking(n), 20));
        assert!(who().ends_with("de_DE-thorsten-medium.onnx"), "a word that doesn't tell goes with the last: {}", who());
    }
    let n = voice4.speak("レポートの準備ができました。リストにエラーはありません。", &p);
    assert!(wait_for(|| !voice4.speaking(n), 20) && voice4.trouble(n).is_none());
    assert_eq!(std::fs::read_to_string(h.join("espeak.log")).unwrap().lines().last(), Some("spoken ja"));
    let n = voice4.speak("The report is ready, and there are no errors in the list.", &p);
    assert!(wait_for(|| !voice4.speaking(n), 20));
    assert!(who().starts_with("am_michael") && who().ends_with("en-us -"), "{}", who());
    voice4.shutdown();

    // the Veteran, chosen but not set up: Chuck's own voice reads, and says so
    let old = Prefs { kokoro_voice: chuck_voice::veteran::VETERAN.into(), ..Prefs::default() };
    let voice5 = Voice::new();
    let say = |t: &str, p: &Prefs| {
        let n = voice5.speak(t, p);
        assert!(wait_for(|| !voice5.speaking(n), 20) && voice5.trouble(n).is_none(), "{t}: {:?}", voice5.trouble(n));
    };
    assert_eq!(voice5.engine_for(&old), Some("kokoro"));
    assert!(voice5.status(&old).contains("until the Veteran is set up"), "{}", voice5.status(&old));
    say("The report is ready, and there is nothing left to do.", &old);
    assert!(who().starts_with("am_michael") && !h.join("veteran.starts").exists(), "{}", who());
    // set up: he reads what is English, and stays warm; another language has its own voice, a man's
    std::fs::create_dir_all(chuck_voice::veteran::dir()).unwrap();
    for (f, long) in chuck_voice::veteran::files() {
        std::fs::File::create(f).unwrap().set_len(long).unwrap();
    }
    let his = |f: &str| std::fs::read_to_string(h.join(f)).unwrap_or_default();
    assert_eq!(voice5.engine_for(&old), Some("veteran"));
    assert_eq!(voice5.engine_for(&Prefs { engine: "piper".into(), ..old.clone() }), Some("espeak"), "an engine that has no such voice");
    for t in ["The disk is full again, and I have made some room.", "There is nothing left to do here."] { say(t, &old) }
    assert_eq!((his("veteran.starts").lines().count(), his("veteran.who").lines().last()), (1, Some("veteran en-us -")));
    say("El informe está listo y no hay errores en la lista.", &old);
    assert_eq!(who(), "em_alex es -");
    // a recording has both of them, each kept warm
    let part = |voice: &str, text: &str| chuck_voice::record::Part { voice: voice.into(), text: text.into(), ..Default::default() };
    let mut long = 0;
    let r = voice5.record(&[part("veteran", "Good evening."), part("af_heart", "Good evening to you."), part("veteran", "It is cold.")], &p, "en",
                          &mut |b| { long += b.len(); Ok(()) }, &|| false, &mut |_| {});
    assert!(r.is_ok_and(|m| m.engine.is_none()) && long > 3 * 4800);
    assert_eq!((his("veteran.starts").lines().count(), who().split(' ').next().unwrap()), (1, "af_heart"));
    // an answer that is still being written: its beginning is made meanwhile, and not once more when all of it is read
    let answer = "The first thing I looked at was the log of the service, which was full of the same line. The disk had no room left for it. \
        So I made some room by removing what nobody needs any more. Then I started the service again, and it runs. It should stay that way for the next few years.";
    voice5.prepare(&answer[..240], &old);
    assert!(wait_for(|| his("veteran.log").contains("The first thing I looked at"), 20));
    std::thread::sleep(Duration::from_millis(400));
    say(answer, &old);
    let want = chuck_voice::clean::pieces(&chuck_voice::clean::clean(answer), 220);
    for q in &want {
        assert_eq!(his("veteran.log").lines().filter(|l| *l == q.text).count(), 1, "{}: {}", q.text, his("veteran.log"));
    }
    voice5.prepare("The report is short.", &p); // (nobody asked for him)
    // something else is read while he makes a sentence ready that takes him twenty seconds: it doesn't wait for that one
    voice5.prepare("SLOWLY he makes ready what nobody will ever want to hear. It is a long story about a computer that was never switched off, and about the man who looked after it for thirty years. \
        There is a second part to it, which is longer than the first one and has no end at all that anybody can remember. And there is a third one, too, of which nothing is known.", &old);
    assert!(wait_for(|| his("veteran.log").contains("SLOWLY he makes"), 20));
    let t0 = Instant::now();
    say("Here is something else altogether.", &old);
    assert!(t0.elapsed() < Duration::from_secs(8) && his("veteran.log").contains("something else altogether"), "{:?}", t0.elapsed());
    assert_eq!((voice5.engine_for(&old), his("veteran.starts").lines().count()), (Some("veteran"), 1));
    // interrupted in a sentence that takes him twenty seconds: the next one doesn't wait for it, and nothing is wrong with him
    voice5.speak("SLOWLY and with a lot of pauses he begins to tell what happened.", &old);
    assert!(wait_for(|| his("veteran.log").contains("SLOWLY and with"), 20));
    let t0 = Instant::now();
    say("There is something newer to say.", &old);
    assert!(t0.elapsed() < Duration::from_secs(8) && his("veteran.log").contains("something newer"), "{:?}", t0.elapsed());
    assert_eq!((voice5.engine_for(&old), his("veteran.starts").lines().count()), (Some("veteran"), 1));
    // and at whatever moment that comes: as he is asked, before he has heard it, as he begins
    for n in 0..12u64 {
        voice5.speak(&format!("SLOWLY again he begins story number {n} of many."), &old);
        std::thread::sleep(Duration::from_micros(n * n * 400));
        let t0 = Instant::now();
        say(&format!("Something newer, {n}."), &old);
        assert!(t0.elapsed() < Duration::from_secs(8), "{n}: {:?}", t0.elapsed());
    }
    assert_eq!((voice5.engine_for(&old), his("veteran.starts").lines().count()), (Some("veteran"), 1));
    // he breaks in the middle: Chuck reads the rest
    say("The first part is fine as it is. CRACK goes something here, and the rest must still be heard.", &old);
    assert!(his("veteran.log").contains("The first part is fine") && his("kokoro.log").lines().last().unwrap().contains("the rest must still be heard"));
    assert_eq!(voice5.engine_for(&old), Some("kokoro"));
    assert!(voice5.status(&old).contains("model exploded"), "{}", voice5.status(&old));
    // somebody else is chosen: he doesn't stay in the memory
    let voice6 = Voice::new();
    let gone = || !std::fs::read_dir("/proc").unwrap().flatten().any(|e| {
        let c = String::from_utf8_lossy(&std::fs::read(e.path().join("cmdline")).unwrap_or_default()).into_owned();
        c.contains("veteran_server.py") && c.contains(&*h.display().to_string())
    });
    for (p, there) in [(&old, true), (&p, false)] {
        let n = voice6.speak("There is nothing left to do here.", p);
        assert!(wait_for(|| !voice6.speaking(n) && gone() != there, 20), "{there}");
    }
    voice5.shutdown();
    voice6.shutdown();

    // listening: the words as they come, then what was said, trimmed
    let ears = Ears::new();
    let hear = |ear: &Ear, then: &dyn Fn(&Heard)| {
        let (tx, rx) = std::sync::mpsc::channel();
        ears.listen(tx, ear, "", 8.0, 30.0);
        let mut got = Vec::new();
        while let Ok(ev) = rx.recv_timeout(Duration::from_secs(20)) {
            then(&ev);
            let end = matches!(ev, Heard::Final(_) | Heard::Error(_) | Heard::Nothing | Heard::Cancelled);
            got.push(ev);
            if end {
                break;
            }
        }
        assert!(!ears.busy());
        got
    };
    let english = Ear::of("en");
    assert!(english.ready() && !Ear::of("de").ready());
    let start = [Heard::Listening, Heard::Speech, Heard::Level(0.25), Heard::Partial("hello".into())];
    let whole = || start.iter().cloned().chain([Heard::Final("hello chuck".into())]).collect::<Vec<_>>();
    assert_eq!(hear(&english, &|_| {}), whole());
    // said to be done, or never mind: the next listen is a fresh one, by the same listener
    let on = |e: &Heard, f: &dyn Fn()| if matches!(e, Heard::Partial(_)) { f() };
    std::env::set_var("FAKE_WAITS", "1"); // (a listener that ends only when it is told)
    let german = h.join(".local/share/chucknorris/voices/stt/parakeet-v3");
    std::fs::create_dir_all(&german).unwrap();
    for f in ["encoder.int8.onnx", "decoder.int8.onnx", "joiner.int8.onnx", "tokens.txt"] {
        std::fs::write(german.join(f), "x").unwrap();
    }
    let german = Ear::of("de");
    assert_eq!(hear(&german, &|e| on(e, &|| ears.finish())), whole(), "another language: another listener");
    assert_eq!(hear(&german, &|e| on(e, &|| ears.cancel())).last(), Some(&Heard::Cancelled));
    assert_eq!(std::fs::read_to_string(h.join("stt.starts")).unwrap(), "moonshine en\nparakeet de\n");

    // nothing outlives the app
    voice.shutdown();
    voice2.shutdown();
    voice3.shutdown();
    ears.shutdown();
    chuck_tools::kill_all();
    std::thread::sleep(Duration::from_millis(300));
    let left = std::fs::read_dir("/proc").unwrap().flatten().filter(|e| {
        let cmd = String::from_utf8_lossy(&std::fs::read(e.path().join("cmdline")).unwrap_or_default()).into_owned();
        cmd.contains("fake_voice.py") && cmd.contains(&*h.display().to_string())
    }).count();
    assert_eq!(left, 0);
}
