//! Speaking and listening.

use super::*;

pub(super) fn speaker_look(b: &gtk::ToggleButton, on: bool) {
    crate::icons::on(b, if on { "speaker" } else { "speaker-off" });
    b.set_tooltip_text(Some(if on { "Replies are read aloud. Click to stop that; Esc silences one" } else {
        "Read replies aloud" }));
}

/// Read a reply aloud, if that's on (in a talk it always is). What is being read is read to its end first.
pub(super) fn speak(st: &mut State, text: &str) {
    let s = Settings::load();
    if !will_speak(st, &s) || st.says_it_later(text) {
        return;
    }
    if st.aloud() {
        return speak_now(st, text);
    }
    let before = st.voice.waiting();
    let n = st.voice.then(text, &chuck_voice::Prefs::from(&s));
    if st.voice.waiting() == before {
        follow(&st.voice, &st.ui.status, n);
    }
}

/// The same, with nothing before it that waits to be said.
pub(super) fn speak_now(st: &mut State, text: &str) {
    let s = Settings::load();
    if !will_speak(st, &s) {
        return;
    }
    let n = st.voice.speak(text, &chuck_voice::Prefs::from(&s));
    follow(&st.voice, &st.ui.status, n);
    st.speaks(n, text);
}

/// Is what Chuck says here read aloud?
fn will_speak(st: &State, s: &Settings) -> bool {
    let on = st.ui.speaker.is_active() && s.map.get("tts").and_then(|v| v.as_bool()).unwrap_or(true);
    !st.behind && (on || st.aloud())
}

/// A job begins: the voice is there by the time there is something to read.
pub(super) fn get_ready(st: &State, s: &Settings) {
    if will_speak(st, s) {
        st.voice.warm(&chuck_voice::Prefs::from(s));
    }
}

/// An answer is being written, so far this: a voice that takes its time makes the beginning ready.
/// (`closing`: it is what the job ends with; `whole`: and all of it.)
pub(super) fn ahead(st: &mut State, text: &str, closing: bool, whole: bool) {
    // (looked at now and then, and only at the beginning: that is all it takes)
    if text.len() < st.read_ahead {
        st.read_ahead = 0;
    }
    if text.len() > 2500 || !closing && text.len() < st.read_ahead + if st.aloud() { 30 } else { 80 } {
        return;
    }
    st.read_ahead = text.len();
    let s = Settings::load();
    // (in a talk it is short what is said on the way, and it is said soon)
    if st.aloud() && !st.answers_you() && st.running.is_some() && !closing && aloud::a_word_on_the_way(text) {
        let brief = chuck_voice::clean::brief(text, false);
        if !brief.is_empty() {
            st.voice.prepare_all(&brief, &chuck_voice::Prefs::from(&s));
        }
        // (one that gets longer may well be the answer)
        if text.len() < 220 {
            return;
        }
    }
    if will_speak(st, &s) {
        let p = chuck_voice::Prefs::from(&s);
        if whole { st.voice.prepare_all(text, &p) } else { st.voice.prepare(text, &p) }
    }
}

/// While speech `n` has yet to begin or can't: say so (a language's voice is
/// being fetched, or there is none).
pub(super) fn follow(voice: &chuck_voice::Voice, status: &gtk::Label, n: u64) {
    if n == 0 {
        return;
    }
    let (voice, status) = (voice.clone(), status.clone());
    let mut said = String::new();
    glib::timeout_add_local(Duration::from_millis(300), move || {
        let on = voice.speaking(n);
        let now = match voice.trouble(n) {
            Some(why) => format!("Can't read aloud: {why}"),
            None => voice.doing().filter(|_| on).unwrap_or_default(),
        };
        if now != said {
            // (only over its own words)
            if !now.is_empty() || status.label() == said {
                status.set_label(&now);
            }
            said = now;
        }
        if on { glib::ControlFlow::Continue } else { glib::ControlFlow::Break }
    });
}

/// The longest that is listened to at once, in seconds.
pub(super) fn longest(s: &Settings) -> f64 {
    s.num("mic_max", 180.0, 5.0, 1800.0)
}

/// What you dictate, while you do.
#[derive(Default)]
pub(super) struct Dictated {
    /// What was in the box before.
    before: String,
    /// It is sent when you are done (you pressed Enter).
    send: bool,
}

/// Can you be heard (and, for a talk, answered aloud)? If not, setting that up is offered.
pub(super) fn can(shared: &Shared, talk: bool) -> bool {
    let s = Settings::load();
    let ear = chuck_voice::Ear::from(&s);
    let voice = shared.borrow().voice.clone();
    let dumb = talk && voice.engine_for(&chuck_voice::Prefs::from(&s)).is_none();
    if ear.ready() && !dumb {
        return true;
    }
    let st = shared.borrow();
    if st.setting_up.get() {
        st.ui.status.set_label("The voice is still being set up");
        return false;
    }
    let natural = chuck_voice::speak::kokoro_ready();
    let mb = if ear.ready() { 0 } else { ear.size() } + if natural { 0 } else { 350 };
    let d = adw::AlertDialog::new(Some("Talk to Chuck"), Some(&format!("Chuck can listen to you ({}){}. It all happens on this computer: nothing you say is uploaded.\n\n\
        That takes a download of about {mb} MB, once. You can go on typing meanwhile.", ear.hears(), if natural { "" } else { " and answer in a natural voice" })));
    d.add_responses(&[("no", "Not now"), ("yes", "Set it up")]);
    d.set_response_appearance("yes", adw::ResponseAppearance::Suggested);
    d.set_default_response(Some("yes"));
    d.set_close_response("no");
    let sh = shared.clone();
    d.connect_response(Some("yes"), move |_, _| set_up(&sh, ear.clone(), talk));
    let win = st.ui.window.clone();
    drop(st);
    d.present(Some(&win));
    false
}

/// Fetch the voice and the ear, say how far that is, and offer what they were fetched for.
fn set_up(shared: &Shared, ear: chuck_voice::Ear, talk: bool) {
    let busy = shared.borrow().setting_up.clone();
    if busy.replace(true) {
        return;
    }
    let (tx, rx) = channel::<Result<String, Vec<String>>>();
    std::thread::Builder::new().name("voice-setup".into()).spawn(move || {
        let said = chuck_voice::install::all(&ear, &|m| { let _ = tx.send(Ok(m.to_string())); });
        let _ = tx.send(Err(said.into_iter().filter_map(Result::err).collect()));
    }).ok();
    let sh = shared.clone();
    glib::timeout_add_local(Duration::from_millis(200), move || {
        let st = sh.borrow();
        for m in rx.try_iter() {
            match m {
                Ok(line) if st.running.is_none() => st.ui.status.set_label(&format!("Setting up the voice: {}", one_line(&line, 120))),
                Ok(_) => {}
                Err(wrong) => {
                    busy.set(false);
                    if wrong.is_empty() {
                        st.voice.warm(&chuck_voice::Prefs::from(&Settings::load()));
                        if st.running.is_none() {
                            st.ui.status.set_label("");
                        }
                        // (what you pressed the button for, minutes ago: it waits until you want it)
                        let sh2 = sh.clone();
                        let (say, go) = if talk { ("The voice is ready", "Start talking") } else { ("Chuck can hear you now", "Say something") };
                        st.toast_with(say, go, 0, move || {
                            let sh = sh2.clone();
                            crate::next(move || if sh.borrow().aloud.is_none() {
                                if talk { super::aloud::talk_clicked(&sh) } else { mic_clicked(&sh) }
                            });
                        });
                        if !st.ui.window.is_active() {
                            notify(&st, "chuck-voice", "Chuck: the voice is ready", &crate::keys("You can talk with Chuck now: press Talk, or Ctrl+T"));
                        }
                    } else {
                        st.ui.status.set_label("");
                        let d = adw::AlertDialog::new(Some("The voice couldn't be set up"), Some(&wrong.join("\n\n")));
                        d.add_response("ok", "OK");
                        d.present(Some(&st.ui.window));
                    }
                    return glib::ControlFlow::Break;
                }
            }
        }
        glib::ControlFlow::Continue
    });
}

/// The microphone: start listening; while you speak, that was all; before
/// you do, never mind.
pub(super) fn mic_clicked(shared: &Shared) {
    if shared.borrow().aloud.is_some() {
        return super::aloud::next_turn(shared);
    }
    if shared.borrow().heard.is_some() {
        let st = shared.borrow();
        if st.ui.mic.has_css_class("mic-speech") { st.ears.finish() } else { st.ears.cancel() }
        return;
    }
    if !can(shared, false) {
        return;
    }
    let mut st = shared.borrow_mut();
    let s = Settings::load();
    st.voice.stop(); // don't transcribe Chuck's own voice
    let (tx, rx) = channel();
    st.ears.listen(tx, &chuck_voice::Ear::from(&s), s.str("mic_command").unwrap_or(""), s.num("mic_wait", 8.0, 2.0, 60.0), longest(&s));
    st.heard = Some(rx);
    let buf = st.ui.input.buffer();
    st.dictated = Dictated { before: buf.text(&buf.start_iter(), &buf.end_iter(), false).trim_end().to_string(), send: false };
    st.ui.input.set_editable(false); // (the words come in there)
    mic_state(&st, "loading", 0.0);
    let sh = shared.clone();
    glib::timeout_add_local(Duration::from_millis(60), move || {
        hear(&sh);
        if sh.borrow().heard.is_some() { glib::ControlFlow::Continue } else { glib::ControlFlow::Break }
    });
}

/// Enter while you dictate: that was all, and it is sent. -> you were dictating.
pub(super) fn send_said(shared: &Shared) -> bool {
    let mut st = shared.borrow_mut();
    if st.heard.is_none() || st.aloud.is_some() {
        return false;
    }
    st.dictated.send = true;
    st.ears.finish();
    true
}

/// Esc while you dictate: never mind. -> you were.
pub(super) fn unsay(shared: &Shared) -> bool {
    let st = shared.borrow();
    if st.heard.is_none() || st.aloud.is_some() {
        return false;
    }
    st.ears.cancel();
    true
}

pub(super) fn mic_state(st: &State, state: &str, level: f32) {
    let b = &st.ui.mic;
    for c in ["mic-on", "mic-speech"] {
        b.remove_css_class(c);
    }
    let tip = match state {
        "loading" => "Getting ready to listen… (click to cancel)",
        "listening" => "Listening: say it, then pause (click to cancel)",
        "speech" => "Hearing you: pause when you're done, or click",
        _ => "Say it instead of typing it (Ctrl+M). Heard on this computer, never uploaded",
    };
    if state != "idle" {
        b.add_css_class("mic-on");
    }
    if state == "speech" {
        b.add_css_class("mic-speech");
    }
    b.set_opacity(if state == "speech" { 0.75 + (level * 4.0).min(0.25) as f64 } else { 1.0 });
    b.set_tooltip_text(Some(&crate::keys(tip)));
}

/// What the microphone heard: into the box as you say it (and sent, if you said so).
pub(super) fn hear(shared: &Shared) {
    use chuck_voice::Heard;
    let mut st = shared.borrow_mut();
    let Some(rx) = &st.heard else { return };
    let events: Vec<Heard> = rx.try_iter().collect();
    let buf = st.ui.input.buffer();
    let put = |st: &State, said: &str| {
        let before = &st.dictated.before;
        buf.set_text(&if before.is_empty() || said.is_empty() { format!("{before}{said}") } else { format!("{before} {said}") });
        buf.place_cursor(&buf.end_iter());
    };
    let mut send = None;
    for ev in events {
        let (what, over) = match ev {
            Heard::Listening => {
                mic_state(&st, "listening", 0.0);
                ("Listening: say it, then pause".into(), false)
            }
            Heard::Speech => {
                mic_state(&st, "speech", 0.0);
                ("Hearing you".into(), false)
            }
            Heard::Level(l) => {
                if st.ui.mic.has_css_class("mic-speech") {
                    mic_state(&st, "speech", l);
                }
                continue;
            }
            Heard::Partial(t) => {
                put(&st, &t);
                continue;
            }
            Heard::Clear(_) => continue,
            Heard::Loading => ("Writing down what you said".into(), false),
            Heard::Final(text) if text.is_empty() => (crate::keys("Didn't catch that. Try again (Ctrl+M)").into(), true),
            Heard::Final(text) => {
                put(&st, &text);
                if st.dictated.send || Settings::load().map.get("voice_autosend").and_then(|v| v.as_bool()) == Some(true) {
                    send = Some(buf.text(&buf.start_iter(), &buf.end_iter(), false).to_string());
                    buf.set_text("");
                }
                (String::new(), true)
            }
            Heard::Nothing => {
                put(&st, "");
                ("Didn't hear anything. Is the right microphone selected?".into(), true)
            }
            Heard::Cancelled => {
                put(&st, "");
                (String::new(), true)
            }
            Heard::Error(e) => {
                put(&st, "");
                (format!("Voice input: {e}"), true)
            }
        };
        if st.running.is_none() || (over && !what.is_empty()) {
            st.ui.status.set_label(&what);
        }
        if over {
            st.heard = None;
            st.dictated = Dictated::default();
            st.ui.input.set_editable(true);
            mic_state(&st, "idle", 0.0);
            st.ui.input.grab_focus();
            break;
        }
    }
    drop(st);
    if let Some(text) = send {
        start(shared, text);
    }
}
