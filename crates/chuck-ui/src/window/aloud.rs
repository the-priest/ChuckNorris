//! Talking with Chuck, hands free: you speak, it does what you said and
//! answers aloud, then it is your turn again. The box you type in becomes a
//! bar that shows whose turn it is and what was heard.

use super::*;
use chuck_voice::Heard;
use gtk::cairo;

/// How long the microphone stays open while you say nothing.
const WAIT: f64 = 60.0;
/// From the last word it says to its listening: the loudspeaker is quiet by then.
const BREATH: Duration = Duration::from_millis(250);

#[derive(Clone, Debug, PartialEq)]
enum Turn {
    /// A moment between two turns.
    Between(Instant),
    /// The microphone is about to open.
    Opening,
    /// Yours: nothing said yet.
    Yours,
    /// You are speaking.
    Heard,
    /// It works on what you said.
    Working,
    /// It speaks.
    Speaking(u64),
    /// A card that a click has to answer.
    Click,
    Paused(String),
}

/// The talk that is going on.
pub(super) struct Aloud {
    turn: Turn,
    /// What it said on the way, until it does something: then it is read out.
    remark: Option<String>,
    /// What it has to say when you are done speaking.
    later: Option<String>,
    /// How many of the cards that wait were read out.
    asked: usize,
}

/// The bar, in the place of the box you type in.
#[derive(Clone)]
pub(super) struct Bar {
    pub root: gtk::Box,
    words: gtk::Label,
    state: gtk::Label,
    face: gtk::Button,
    stop: gtk::Button,
    pause: gtk::Button,
    end: gtk::Button,
    wave: gtk::DrawingArea,
    look: Rc<Cell<Look>>,
    /// How loud it was, the newest last.
    levels: Rc<RefCell<VecDeque<f32>>>,
}

/// What the wave does.
#[derive(Clone, Copy, PartialEq)]
enum Look {
    Flat,
    Hears,
    Works,
    Speaks,
}

const BARS: usize = 160;

/// The bars, for the last `BARS` levels or for the time `t`.
fn draw(cr: &cairo::Context, (w, h): (f64, f64), c: gdk::RGBA, look: Look, levels: &VecDeque<f32>, t: f64) {
    let (wide, step) = (3.0, 6.0);
    let n = ((w / step) as usize).min(BARS);
    let left = (w - n as f64 * step + step - wide) / 2.0;
    for i in 0..n {
        let x = i as f64 / n.max(2) as f64;
        let edge = (x.min(1.0 - x) * 6.0).min(1.0);
        let up = match look {
            Look::Flat => 0.0,
            // what you say comes in at the right and goes out at the left
            Look::Hears => (levels.len() + i).checked_sub(n).and_then(|k| levels.get(k)).map_or(0.0, |l| (*l as f64 * 7.0).min(1.0).sqrt()),
            // a soft swell from side to side
            Look::Works => 0.34 * (-((x - 0.5 - 0.42 * (t * 1.9).sin()) * 7.0).powi(2)).exp(),
            Look::Speaks => edge * (0.32 + 0.3 * (t * 6.1 + x * 9.0).sin() * (t * 2.3 + x * 23.0).sin() + 0.26 * (t * 9.7 - x * 31.0).sin().abs()).max(0.0),
        };
        let tall = (up * h).max(wide);
        let a = if look == Look::Hears { 0.35 + 0.65 * (x * 3.0).min(1.0) } else { 0.4 + 0.6 * edge };
        cr.set_source_rgba(c.red() as f64, c.green() as f64, c.blue() as f64, a * c.alpha() as f64);
        let (px, r) = (left + i as f64 * step, wide / 2.0);
        cr.new_sub_path();
        cr.arc(px + r, (h - tall) / 2.0 + r, r, std::f64::consts::PI, 0.0);
        cr.arc(px + r, (h + tall) / 2.0 - r, r, 0.0, std::f64::consts::PI);
        cr.close_path();
        let _ = cr.fill();
    }
}

impl Bar {
    pub fn new() -> Bar {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
        root.add_css_class("composer");
        root.add_css_class("talk");
        root.set_visible(false);
        let words = label("", &["talk-words"]);
        words.set_lines(4);
        words.set_ellipsize(pango::EllipsizeMode::Start);
        words.set_margin_end(6);
        root.append(&words);
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        let face = gtk::Button::from_icon_name("chuck-mic-symbolic");
        face.add_css_class("talk-face");
        face.set_valign(gtk::Align::Center);
        row.append(&face);
        let state = label("", &["talk-state"]);
        state.set_wrap(false);
        state.set_width_chars(13);
        row.append(&state);
        let wave = gtk::DrawingArea::builder().hexpand(true).content_height(34).valign(gtk::Align::Center).build();
        wave.add_css_class("talk-wave");
        row.append(&wave);
        let stop = head_button("stop", "Stop what Chuck is doing (Esc)");
        stop.set_sensitive(false);
        stop.set_opacity(0.0);
        let pause = head_button("pause", "");
        let end = head_button("close", "Back to typing (Esc)");
        for b in [&stop, &pause, &end] {
            row.append(b);
        }
        root.append(&row);
        let (look, levels) = (Rc::new(Cell::new(Look::Flat)), Rc::new(RefCell::new(VecDeque::with_capacity(BARS))));
        let (l2, v2, t0) = (look.clone(), levels.clone(), Instant::now());
        wave.set_draw_func(move |a, cr, w, h| {
            let t = if crate::glyphs::animations_on() { t0.elapsed().as_secs_f64() } else { 0.4 };
            draw(cr, (w as f64, h as f64), a.color(), l2.get(), &v2.borrow(), t);
        });
        Bar { root, words, state, face, stop, pause, end, wave, look, levels }
    }

    fn level(&self, l: f32) {
        let mut v = self.levels.borrow_mut();
        if v.len() >= BARS {
            v.pop_front();
        }
        v.push_back(l);
    }

    fn say(&self, words: &str, faint: bool) {
        self.words.set_label(words);
        if faint { self.words.add_css_class("talk-hint") } else { self.words.remove_css_class("talk-hint") }
    }
}

/// Does this end the talk?
fn goodbye(text: &str) -> bool {
    let t: String = text.to_lowercase().chars().filter(|c| c.is_alphanumeric() || *c == ' ').collect();
    let t = t.split_whitespace().filter(|w| !matches!(*w, "chuck" | "ok" | "okay" | "thanks" | "thank" | "you")).collect::<Vec<_>>().join(" ");
    matches!(t.as_str(), "goodbye" | "good bye" | "bye" | "bye bye" | "thats all" | "that is all" | "that was all" | "thatll be all" | "thats it" | "stop listening" | "stop talking"
        | "end the talk" | "end the conversation" | "tschüss" | "auf wiedersehen" | "das wars" | "doviđenja" | "to je sve" | "adiós" | "eso es todo" | "au revoir" | "cest tout"
        | "arrivederci" | "tchau" | "tot ziens")
}

/// The first sentence or two of something said on the way.
fn in_short(text: &str) -> String {
    let flat = chuck_voice::clean::clean(text);
    let mut out = String::new();
    for p in chuck_voice::clean::pieces(&flat, 0) {
        if !out.is_empty() && out.chars().count() + p.text.chars().count() > 180 {
            break;
        }
        out.push_str(if out.is_empty() { "" } else { " " });
        out.push_str(&p.text);
    }
    out
}

impl State {
    /// It is said aloud: this is a talk.
    pub(super) fn aloud(&self) -> bool {
        self.aloud.is_some() && !self.behind
    }

    fn turn(&mut self, turn: Turn) {
        let Some(a) = &mut self.aloud else { return };
        let was = std::mem::replace(&mut a.turn, turn);
        if was != a.turn {
            self.show_turn();
        }
    }

    /// You are speaking: it says this (`text`) after you.
    pub(super) fn holds_its_tongue(&mut self, text: &str) -> bool {
        let hears = self.aloud.as_ref().is_some_and(|a| a.turn == Turn::Heard);
        if let Some(a) = self.aloud.as_mut().filter(|_| hears) {
            a.later = Some(text.to_string());
        }
        hears
    }

    /// It reads this out in the talk. (It was given to the voice already: `n`.)
    pub(super) fn speaks(&mut self, n: u64) {
        if n > 0 {
            if self.heard.take().is_some() {
                self.ears.cancel();
            }
            self.turn(Turn::Speaking(n));
        }
    }

    /// The bar says whose turn it is.
    fn show_turn(&self) {
        let (Some(a), b) = (&self.aloud, &self.ui.talk) else { return };
        let (state, icon, class, look) = match &a.turn {
            Turn::Between(_) | Turn::Opening => ("One moment", "mic", "", Look::Flat),
            Turn::Yours => ("Listening", "mic", "talk-yours", Look::Hears),
            Turn::Heard => ("Hearing you", "mic", "talk-yours", Look::Hears),
            Turn::Working => ("Working", "spark", "talk-works", Look::Works),
            Turn::Speaking(_) => ("Speaking", "speaker", "talk-speaks", Look::Speaks),
            Turn::Click => ("Your click", "eye", "talk-works", Look::Flat),
            Turn::Paused(_) => ("Paused", "mic", "", Look::Flat),
        };
        b.state.set_label(state);
        b.face.set_icon_name(&format!("chuck-{icon}-symbolic"));
        for c in ["talk-yours", "talk-works", "talk-speaks"] {
            if c == class { b.root.add_css_class(c) } else { b.root.remove_css_class(c) }
        }
        b.look.set(look);
        b.face.set_tooltip_text(Some(match &a.turn {
            Turn::Heard => "That was all (Space)",
            Turn::Yours => "Pause (Space)",
            Turn::Working => "Say something more (Space)",
            Turn::Speaking(_) => "Say something: it stops speaking (Space)",
            Turn::Paused(_) => "Go on (Space)",
            _ => "",
        }).filter(|t| !t.is_empty()));
        let paused = matches!(a.turn, Turn::Paused(_));
        b.pause.set_icon_name(if paused { "chuck-play-symbolic" } else { "chuck-pause-symbolic" });
        b.pause.set_tooltip_text(Some(if paused { "Go on" } else { "Stop listening for now" }));
        match &a.turn {
            Turn::Yours => b.say(if self.waiting.iter().any(Waits::open) { "Say your answer." } else { "Go ahead, I'm listening." }, true),
            Turn::Click => b.say("This one needs your hand: look at the card above, and click.", true),
            Turn::Paused(why) => b.say(why, true),
            Turn::Speaking(_) => b.say("Press Space to say something in between.", true),
            _ => {}
        }
        b.wave.queue_draw();
    }

    /// Open the microphone.
    fn listen_aloud(&mut self) {
        if self.ears.busy() {
            // (the last one hasn't quite stopped)
            return self.turn(Turn::Between(Instant::now()));
        }
        let s = Settings::load();
        let (tx, rx) = channel();
        self.voice.stop();
        self.ui.talk.levels.borrow_mut().clear();
        self.ears.listen(tx, &chuck_voice::Ear::from(&s), s.str("mic_command").unwrap_or(""), WAIT, super::voice::longest(&s));
        self.heard = Some(rx);
        self.turn(Turn::Opening);
    }
}

/// Start talking, or stop.
pub(super) fn talk_clicked(shared: &Shared) {
    if shared.borrow().aloud.is_some() {
        return end(shared, "");
    }
    if !super::voice::can(shared, true) {
        return;
    }
    let mut st = shared.borrow_mut();
    if st.heard.take().is_some() {
        st.ears.cancel();
        super::voice::mic_state(&st, "idle", 0.0);
    }
    let busy = st.running.is_some();
    st.aloud = Some(Aloud { turn: Turn::Opening, remark: None, later: None, asked: 0 });
    st.ui.composer.set_visible(false);
    st.ui.talk.root.set_visible(true);
    st.ui.talk.say("", true);
    st.voice.warm(&chuck_voice::Prefs::from(&Settings::load()));
    st.show_turn();
    if busy { st.turn(Turn::Working) } else { st.listen_aloud() }
    let face = st.ui.talk.face.clone();
    drop(st);
    face.grab_focus();
    let sh = shared.clone();
    glib::timeout_add_local(Duration::from_millis(40), move || {
        step(&sh);
        if sh.borrow().aloud.is_some() { glib::ControlFlow::Continue } else { glib::ControlFlow::Break }
    });
}

/// Back to typing.
fn end(shared: &Shared, why: &str) {
    let mut st = shared.borrow_mut();
    if st.aloud.take().is_none() {
        return;
    }
    if st.heard.take().is_some() {
        st.ears.cancel();
    }
    st.voice.stop();
    st.ui.talk.root.set_visible(false);
    st.ui.composer.set_visible(true);
    if !why.is_empty() {
        st.ui.status.set_label(why);
    }
    st.ui.input.grab_focus();
}

/// Esc in a talk: what goes on stops; with nothing going on, the talk ends. -> it was one.
pub(super) fn escape(shared: &Shared) -> bool {
    let mut st = shared.borrow_mut();
    let Some(a) = &st.aloud else { return false };
    if matches!(a.turn, Turn::Speaking(_)) {
        st.voice.stop();
    } else if st.running.is_some() {
        let stop = st.ui.stop.clone();
        drop(st);
        stop.emit_clicked();
    } else if matches!(a.turn, Turn::Heard) {
        st.ears.cancel();
        st.heard = None;
        st.turn(Turn::Between(Instant::now()));
    } else {
        drop(st);
        end(shared, "");
    }
    true
}

/// The round button, or Space: what is next, now.
pub(super) fn next_turn(shared: &Shared) {
    let mut st = shared.borrow_mut();
    let Some(a) = &st.aloud else { return };
    match a.turn.clone() {
        Turn::Heard => st.ears.finish(),
        Turn::Yours | Turn::Opening | Turn::Between(_) => pause(&mut st, "Click, or press Space, when you want to go on."),
        Turn::Working | Turn::Speaking(_) | Turn::Paused(_) => st.listen_aloud(),
        Turn::Click => {}
    }
}

fn pause(st: &mut State, why: &str) {
    if st.heard.take().is_some() {
        st.ears.cancel();
    }
    st.voice.stop();
    st.turn(Turn::Paused(why.into()));
}

/// What the buttons of the bar do.
pub(super) fn connect(shared: &Shared, stop_job: impl Fn() + 'static) {
    let b = shared.borrow().ui.talk.clone();
    let sh = shared.clone();
    b.face.connect_clicked(move |_| next_turn(&sh));
    let sh = shared.clone();
    b.end.connect_clicked(move |_| end(&sh, ""));
    let sh = shared.clone();
    b.pause.connect_clicked(move |_| {
        let mut st = sh.borrow_mut();
        if matches!(st.aloud.as_ref().map(|a| &a.turn), Some(Turn::Paused(_))) {
            st.listen_aloud();
        } else {
            pause(&mut st, "Click, or press Space, when you want to go on.");
        }
    });
    b.stop.connect_clicked(move |_| stop_job());
}

/// Every 40 ms of a talk: the wave moves, and a turn that is over gives way to the next.
fn step(shared: &Shared) {
    let said = hear(shared);
    if let Some(text) = said {
        if !shared.borrow().waiting.iter().any(Waits::open) && goodbye(&text) {
            let mut st = shared.borrow_mut();
            let busy = st.running.is_some();
            drop(std::mem::take(&mut st.heard));
            drop(st);
            return end(shared, if busy { "Chuck goes on with it" } else { "Bye" });
        }
        {
            let mut st = shared.borrow_mut();
            st.turn(Turn::Working);
            if let Some(a) = &mut st.aloud {
                a.later = None;
            }
        }
        start(shared, text);
    }
    let mut st = shared.borrow_mut();
    let Some(a) = &st.aloud else { return };
    let (running, cards) = (st.running.is_some(), st.waiting.iter().filter(|w| w.open()).count());
    let by_hand = st.waiting.iter().rev().find(|w| w.open()).is_some_and(|w| w.by_hand);
    let asked = a.asked;
    match a.turn.clone() {
        Turn::Speaking(n) if !st.voice.speaking(n) => {
            if let Some(why) = st.voice.trouble(n) {
                st.ui.status.set_label(&format!("Can't read aloud: {why}"));
            }
            st.turn(Turn::Between(Instant::now()));
        }
        Turn::Between(since) if since.elapsed() >= BREATH => {
            if let Some(t) = st.aloud.as_mut().and_then(|a| a.later.take()) {
                speak(&mut st, &t);
            } else if by_hand {
                st.turn(Turn::Click);
            } else if cards > 0 {
                if let Some(a) = &mut st.aloud {
                    a.asked = cards;
                }
                st.listen_aloud();
            } else if running {
                st.turn(Turn::Working);
            } else {
                st.listen_aloud();
            }
        }
        // (a question whose words could not be read out is there to be answered all the same)
        Turn::Working if !running || cards > asked => st.turn(Turn::Between(Instant::now())),
        Turn::Opening | Turn::Yours | Turn::Heard if st.heard.is_none() => st.turn(Turn::Between(Instant::now())),
        Turn::Click if !by_hand => st.turn(Turn::Between(Instant::now())),
        _ => {}
    }
    if cards < asked {
        if let Some(a) = &mut st.aloud {
            a.asked = cards;
        }
    }
    let b = &st.ui.talk;
    if b.stop.is_sensitive() != running {
        // (its place is kept: the wave doesn't jump)
        b.stop.set_sensitive(running);
        b.stop.set_opacity(if running { 1.0 } else { 0.0 });
    }
    if b.look.get() != Look::Flat && (b.look.get() == Look::Hears || crate::glyphs::animations_on()) {
        b.wave.queue_draw();
    }
}

/// What the microphone heard. -> what you said, when you are done.
fn hear(shared: &Shared) -> Option<String> {
    let mut st = shared.borrow_mut();
    let events: Vec<Heard> = st.heard.as_ref()?.try_iter().collect();
    for e in events {
        match e {
            Heard::Listening => st.turn(Turn::Yours),
            Heard::Speech => {
                st.ui.talk.say("I'm listening.", true);
                st.turn(Turn::Heard);
            }
            Heard::Level(l) => st.ui.talk.level(l),
            Heard::Partial(t) => st.ui.talk.say(&t, false),
            Heard::Loading => st.ui.talk.state.set_label("Writing it down"),
            Heard::Final(t) => {
                st.heard = None;
                if t.is_empty() {
                    st.turn(Turn::Between(Instant::now()));
                    return None;
                }
                st.ui.talk.say(&t, false);
                return Some(t);
            }
            Heard::Nothing => {
                st.heard = None;
                if st.running.is_some() && !st.waiting.iter().any(Waits::open) {
                    st.turn(Turn::Working);
                } else {
                    st.turn(Turn::Paused("I stopped listening after a minute of quiet. Click, or press Space, to go on.".into()));
                }
                return None;
            }
            Heard::Cancelled => {}
            Heard::Error(e) => {
                st.heard = None;
                st.turn(Turn::Paused(format!("{}.", capital(e.trim_end_matches('.')))));
                return None;
            }
        }
    }
    None
}

/// It said something on the way (`text`), or it does something now (None):
/// then what it said was no answer, and is read out while it works. `over`:
/// the answer itself is there, and nothing before it needs to be read.
pub(super) fn on_the_way(st: &mut State, text: Option<&str>, over: bool) {
    if !st.aloud() {
        return;
    }
    let Some(a) = &mut st.aloud else { return };
    match text {
        Some(t) => a.remark = Some(t.to_string()),
        None => {
            if let Some(t) = a.remark.take().filter(|_| a.turn == Turn::Working && !over) {
                speak(st, &in_short(&t));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_goodbye_ends_it_and_a_sentence_with_one_in_it_doesnt() {
        assert!(["Goodbye.", "Okay, that's all, thanks.", "Bye, Chuck!", "Das war's."].iter().all(|t| goodbye(t)));
        assert!(!["Say goodbye to Ana in the letter.", "That's it, the second one.", "Stop", "Thank you."].iter().any(|t| goodbye(t)));
    }

    #[test]
    fn a_remark_is_short() {
        let t = in_short("The disk is nearly full. I'll see what takes the space, starting with the largest folders in your home directory, then the package caches and \
                          the old kernels. After that I will look at the logs, and at everything else that grew lately on this computer.");
        assert!(t.starts_with("The disk is nearly full. I'll see") && t.ends_with("old kernels."), "{t}");
    }
}
