//! Talking with Chuck, hands free: you speak, it does what you said and
//! answers aloud, then it is your turn again. The box you type in becomes a
//! bar that shows whose turn it is and what was heard.

use super::*;
use chuck_voice::Heard;
use gtk::cairo;

/// How long the microphone stays open while you say nothing.
const WAIT: f64 = 60.0;
/// So long a word on the way is still true: work goes faster than telling of it.
const STALE: Duration = Duration::from_secs(4);
/// From the last word it says to its listening: the loudspeaker is quiet by then.
const BREATH: Duration = Duration::from_millis(180);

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

/// What it has yet to say.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Answer,
    /// A word on the way: of two that wait, the newer one is true.
    Word,
    /// A question on a card: nobody asks it once it was answered.
    Asks,
}

/// The talk that is going on.
pub(super) struct Aloud {
    turn: Turn,
    /// What it said on the way, until it does something: then it is read out.
    remark: Option<String>,
    /// What it has to say when you are done speaking, or when it has said what it is saying: nothing is cut off, and
    /// nothing left out.
    later: VecDeque<(String, Kind, Instant)>,
    /// The one it is saying is no more than a word on the way.
    word: Option<u64>,
    /// You said something while it worked: what it says next answers that, and is read in full.
    answers: bool,
    /// How many of the cards that wait were read out.
    asked: usize,
    /// The microphone can't be opened while it works (it failed): Space opens it.
    deaf: bool,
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
        let face = crate::icons::tile_button("mic", 18.0 / 40.0);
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

/// A sound that was taken for a word, and is none one would say to somebody at work ("Uh.", "Thank you.").
fn a_stray_sound(text: &str) -> bool {
    let t: String = text.to_lowercase().chars().map(|c| if c.is_alphanumeric() || c == '\'' { c } else { ' ' }).collect();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    t.chars().filter(|c| c.is_alphanumeric()).count() < 2 || matches!(t.as_str(), "uh" | "um" | "hm" | "hmm" | "mm" | "mhm" | "mm hmm" | "huh" | "oh" | "ah" | "eh" | "er" | "the" | "a" | "and" | "so" | "you"
        | "thank you" | "thanks" | "thanks for watching" | "thank you for watching" | "yeah" | "okay" | "ok" | "right" | "cool" | "nice" | "wow")
}

/// Something said on the way that is no more than that ("I'll look at the logs."), and not what it found, in paragraphs.
pub(super) fn a_word_on_the_way(text: &str) -> bool {
    !text.trim().contains("\n\n")
}

impl State {
    /// It is said aloud: this is a talk.
    pub(super) fn aloud(&self) -> bool {
        self.aloud.is_some() && !self.behind
    }

    /// What it says next answers something you said while it worked.
    pub(super) fn answers_you(&self) -> bool {
        self.aloud.as_ref().is_some_and(|a| a.answers)
    }

    fn turn(&mut self, turn: Turn) {
        let Some(a) = &mut self.aloud else { return };
        let was = std::mem::replace(&mut a.turn, turn);
        if was != a.turn {
            let quiet = a.turn == Turn::Working && matches!(was, Turn::Between(_) | Turn::Speaking(_)) && !a.deaf;
            self.show_turn();
            // (what stands there is about the turn before)
            if quiet {
                self.ui.talk.say("Just talk: I hear you while I work.", true);
            }
        }
    }

    /// You are speaking, or it is: this (`text`) is said after that.
    pub(super) fn says_it_later(&mut self, text: &str) -> bool {
        let Some(a) = self.aloud.as_mut().filter(|a| matches!(a.turn, Turn::Heard | Turn::Speaking(_))) else { return false };
        a.later.push_back((text.to_string(), Kind::Answer, Instant::now()));
        true
    }

    /// What it says next, if it still is to be said.
    fn says_next(&mut self) -> Option<(String, Kind)> {
        let open = self.waiting.iter().any(Waits::open);
        let a = self.aloud.as_mut()?;
        while let Some((t, k, since)) = a.later.pop_front() {
            // (what it was about to do when it wrote that is done by now)
            if k != Kind::Asks && (k != Kind::Word || since.elapsed() < STALE) || k == Kind::Asks && open {
                return Some((t, k));
            }
        }
        None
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

    /// It stops speaking, and what it was going to say next isn't said either.
    fn hush(&mut self) {
        self.voice.stop();
        if let Some(a) = &mut self.aloud {
            a.later.clear();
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
        crate::icons::on(&b.face, icon);
        for c in ["talk-yours", "talk-works", "talk-speaks"] {
            if c == class { b.root.add_css_class(c) } else { b.root.remove_css_class(c) }
        }
        b.look.set(look);
        b.face.set_tooltip_text(Some(match &a.turn {
            Turn::Heard => "That was all (Space)",
            Turn::Yours => "Pause (Space)",
            Turn::Working => "Just talk, or press Space",
            Turn::Speaking(_) => "Say something: it stops speaking (Space)",
            Turn::Paused(_) => "Go on (Space)",
            _ => "",
        }).filter(|t| !t.is_empty()));
        let paused = matches!(a.turn, Turn::Paused(_));
        crate::icons::on(&b.pause, if paused { "play" } else { "pause" });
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

    /// It works, and hears what you say meanwhile: the microphone is open, and nothing else changes until you speak.
    fn listen_along(&mut self) {
        if self.ears.busy() {
            return;
        }
        let s = Settings::load();
        let (tx, rx) = channel();
        self.ears.listen(tx, &chuck_voice::Ear::from(&s), s.str("mic_command").unwrap_or(""), WAIT, super::voice::longest(&s));
        self.heard = Some(rx);
    }

    /// Open the microphone.
    fn listen_aloud(&mut self) {
        // (it is open already, as it was while it worked)
        if self.heard.is_some() {
            return self.turn(Turn::Yours);
        }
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
    st.aloud = Some(Aloud { turn: Turn::Opening, remark: None, later: VecDeque::new(), asked: 0, deaf: false, word: None, answers: false });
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
        st.hush();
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
        Turn::Working | Turn::Speaking(_) | Turn::Paused(_) => {
            st.hush();
            st.listen_aloud();
        }
        Turn::Click => {}
    }
}

fn pause(st: &mut State, why: &str) {
    if st.heard.take().is_some() {
        st.ears.cancel();
    }
    st.hush();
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
            let running = st.running.is_some();
            st.turn(Turn::Working);
            if let Some(a) = &mut st.aloud {
                // (an answer that came while you spoke is still told)
                a.later.retain(|l| l.1 == Kind::Answer);
                a.answers = running;
            }
        }
        start(shared, text);
    }
    let mut st = shared.borrow_mut();
    let Some(a) = &st.aloud else { return };
    let (running, cards) = (st.running.is_some(), st.waiting.iter().filter(|w| w.open()).count());
    let by_hand = st.waiting.iter().rev().find(|w| w.open()).is_some_and(|w| w.by_hand);
    let (asked, more) = (a.asked, !a.later.is_empty());
    match a.turn.clone() {
        Turn::Speaking(n) if !st.voice.speaking(n) => {
            if let Some(why) = st.voice.trouble(n) {
                st.ui.status.set_label(&format!("Can't read aloud: {why}"));
            }
            st.turn(Turn::Between(Instant::now()));
        }
        Turn::Between(since) if since.elapsed() >= BREATH => {
            if let Some((t, k)) = st.says_next() {
                if k == Kind::Word { says_a_word(&mut st, &t) } else { speak(&mut st, &t) }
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
        // (you can say something at any time, not only when it is done)
        Turn::Working if running && !more && cards <= asked && st.heard.is_none() && st.aloud.as_ref().is_some_and(|a| !a.deaf) => st.listen_along(),
        // (a question whose words could not be read out is there to be answered all the same)
        Turn::Working if !running || cards > asked || more => st.turn(Turn::Between(Instant::now())),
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
        // while it works, the microphone is open beside that
        let along = st.running.is_some() && matches!(st.aloud.as_ref().map(|a| &a.turn), Some(Turn::Working));
        match e {
            Heard::Listening if along => {}
            // (that was a cough, or a door)
            Heard::Listening if st.running.is_some() && matches!(st.aloud.as_ref().map(|a| &a.turn), Some(Turn::Heard)) => st.turn(Turn::Working),
            Heard::Listening => st.turn(Turn::Yours),
            Heard::Speech => {
                st.ui.talk.say("I'm listening.", true);
                st.turn(Turn::Heard);
            }
            Heard::Level(l) => st.ui.talk.level(l),
            Heard::Partial(t) => st.ui.talk.say(&t, false),
            Heard::Loading if along => {}
            Heard::Loading => st.ui.talk.state.set_label("Writing it down"),
            Heard::Final(t) => {
                st.heard = None;
                // (a single sound while it works is no order: somebody else's word, a cough, the film it plays)
                if t.is_empty() || st.running.is_some() && !st.waiting.iter().any(Waits::open) && a_stray_sound(&t) {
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
                if along {
                    // (the work goes on; that you can't be heard is said, once)
                    st.ui.talk.say(&format!("I can't hear you while I work: {}.", e.trim_end_matches('.')), true);
                    if let Some(a) = &mut st.aloud {
                        a.deaf = true;
                    }
                    return None;
                }
                st.turn(Turn::Paused(format!("{}.", capital(e.trim_end_matches('.')))));
                return None;
            }
        }
    }
    None
}

/// Said in passing: it gives way to what is newer.
fn says_a_word(st: &mut State, text: &str) {
    speak(st, text);
    if let Some(a) = &mut st.aloud {
        a.word = if let Turn::Speaking(n) = a.turn { Some(n) } else { None };
    }
}

/// Read out what a card asks.
pub(super) fn asks(st: &mut State, text: &str) {
    let before = st.aloud.as_ref().map_or(0, |a| a.later.len());
    speak(st, text);
    if let Some(l) = st.aloud.as_mut().filter(|a| a.later.len() > before).and_then(|a| a.later.back_mut()) {
        l.1 = Kind::Asks;
    }
}

/// It said something on the way (`text`), or it does something now (None):
/// then what it said was no answer, and is read out while it works. `over`:
/// the answer itself is there, and nothing before it needs to be read.
pub(super) fn on_the_way(st: &mut State, text: Option<&str>, over: bool) {
    if !st.aloud() {
        return;
    }
    let Some(a) = &mut st.aloud else { return };
    let Some(t) = text else {
        let remark = a.remark.take().filter(|_| !over);
        if remark.is_none() && !over {
            return;
        }
        // something newer is there: what it was saying before ends with its sentence, and what waited isn't true any more
        a.later.retain(|l| l.1 != Kind::Word);
        // (what you said to that job isn't answered by the next one)
        a.answers &= !over;
        if let (Turn::Speaking(n), Some(w)) = (&a.turn, a.word) {
            if *n == w { st.voice.enough(w) }
        }
        let Some(t) = remark else { return };
        // (an answer to what you said on the way is told in full; what it tells of its work, in a sentence)
        let small = !std::mem::take(&mut a.answers) && a_word_on_the_way(&t);
        let (t, k) = if small { (chuck_voice::clean::brief(&t, true), Kind::Word) } else { (t, Kind::Answer) };
        if t.is_empty() {
            return;
        }
        if matches!(a.turn, Turn::Speaking(_) | Turn::Heard | Turn::Between(_)) {
            a.later.push_back((t, k, Instant::now()));
        } else if k == Kind::Answer {
            speak(st, &t);
        } else if a.turn == Turn::Working {
            says_a_word(st, &t);
        }
        return;
    };
    a.remark = Some(t.to_string());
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
    fn a_cough_is_no_order_and_a_word_is() {
        assert!(["Uh.", "Mm-hmm.", "", "...", "Thank you.", "Okay."].iter().all(|t| a_stray_sound(t)));
        assert!(!["Stop.", "Wait!", "Faster.", "No, the second one.", "Try crane.", "Thank you, and now stop the recording."].iter().any(|t| a_stray_sound(t)));
    }

    #[test]
    fn a_word_on_the_way_is_no_answer() {
        assert!(a_word_on_the_way("The disk is nearly full. I'll see what takes the space, starting with the largest folders."));
        assert!(!a_word_on_the_way("The disk is nearly full.\n\nThe largest folders are Games and Videos. I'll check once more."));
    }
}
