//! Speaking and listening.

use super::*;

pub(super) fn speaker_look(b: &gtk::ToggleButton, on: bool) {
    b.set_icon_name(if on { "chuck-speaker-symbolic" } else { "chuck-speaker-off-symbolic" });
    b.set_tooltip_text(Some(if on { "Replies are read aloud — click to stop (Esc silences one)" } else {
        "Read replies aloud" }));
}

/// Read a reply aloud, if that's on.
pub(super) fn speak(st: &State, text: &str) {
    let s = Settings::load();
    if !st.behind && st.ui.speaker.is_active() && s.map.get("tts").and_then(|v| v.as_bool()).unwrap_or(true) {
        let n = st.voice.speak(text, &chuck_voice::Prefs::from(&s));
        follow(&st.voice, &st.ui.status, n);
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

/// The microphone: start listening, or stop.
pub(super) fn mic_clicked(shared: &Shared) {
    let mut st = shared.borrow_mut();
    if st.heard.is_some() {
        st.ears.cancel();
        return;
    }
    let s = Settings::load();
    if !chuck_voice::listen::ready() {
        st.ui.status.set_label(&format!("Voice input: {}", chuck_voice::listen::status(s.str("mic_command").unwrap_or(""))));
        return;
    }
    st.voice.stop(); // don't transcribe Chuck's own voice
    let (tx, rx) = channel();
    st.ears.listen(tx, s.str("mic_command").unwrap_or(""), s.num("mic_wait", 8.0, 2.0, 60.0), s.num("mic_max", 30.0, 5.0, 120.0));
    st.heard = Some(rx);
    mic_state(&st, "loading", 0.0);
    let sh = shared.clone();
    glib::timeout_add_local(Duration::from_millis(60), move || {
        hear(&sh);
        if sh.borrow().heard.is_some() { glib::ControlFlow::Continue } else { glib::ControlFlow::Break }
    });
}

pub(super) fn mic_state(st: &State, state: &str, level: f32) {
    let b = &st.ui.mic;
    for c in ["mic-on", "mic-speech"] {
        b.remove_css_class(c);
    }
    let tip = match state {
        "loading" => "Getting ready to listen… (click to cancel)",
        "listening" => "Listening — say it, then pause (click to cancel)",
        "speech" => "Hearing you…",
        _ => "Talk to Chuck (Ctrl+M). Heard on this computer, never uploaded",
    };
    if state != "idle" {
        b.add_css_class("mic-on");
    }
    if state == "speech" {
        b.add_css_class("mic-speech");
    }
    b.set_opacity(if state == "speech" { 0.75 + (level * 4.0).min(0.25) as f64 } else { 1.0 });
    b.set_tooltip_text(Some(tip));
}

/// What the microphone heard: into the composer (and sent, if you said so).
pub(super) fn hear(shared: &Shared) {
    let mut st = shared.borrow_mut();
    let Some(rx) = &st.heard else { return };
    let events: Vec<chuck_voice::Heard> = rx.try_iter().collect();
    let mut send = None;
    for ev in events {
        use chuck_voice::Heard;
        match ev {
            Heard::Listening => mic_state(&st, "listening", 0.0),
            Heard::Speech => mic_state(&st, "speech", 0.0),
            Heard::Level(l) => {
                if st.ui.mic.has_css_class("mic-speech") {
                    mic_state(&st, "speech", l);
                }
            }
            Heard::Final(text) => {
                st.heard = None;
                mic_state(&st, "idle", 0.0);
                if text.is_empty() {
                    st.ui.status.set_label("Didn't catch that — try again (Ctrl+M)");
                    break;
                }
                let buf = st.ui.input.buffer();
                let cur = buf.text(&buf.start_iter(), &buf.end_iter(), false).trim_end().to_string();
                let full = if cur.is_empty() { text } else { format!("{cur} {text}") };
                buf.set_text(&full);
                st.ui.input.grab_focus();
                if Settings::load().map.get("voice_autosend").and_then(|v| v.as_bool()) == Some(true) {
                    buf.set_text("");
                    send = Some(full);
                }
                break;
            }
            Heard::Nothing => {
                st.heard = None;
                mic_state(&st, "idle", 0.0);
                st.ui.status.set_label("Didn't hear anything — is the right microphone selected?");
                break;
            }
            Heard::Cancelled => {
                st.heard = None;
                mic_state(&st, "idle", 0.0);
                break;
            }
            Heard::Error(e) => {
                st.heard = None;
                mic_state(&st, "idle", 0.0);
                st.ui.status.set_label(&format!("Voice input: {e}"));
                break;
            }
        }
    }
    drop(st);
    if let Some(text) = send {
        start(shared, text);
    }
}

