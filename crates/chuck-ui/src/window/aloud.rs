//! Talking with Chuck, hands free: you speak, it does what you said and
//! answers aloud. The microphone is open from the first moment to the last, also
//! while he speaks and while he works: you can say something at any time, and he
//! stops speaking when you do. What you say while he works is answered at once by
//! the one who talks ([`chuck_runtime::front`]), and the work goes on meanwhile.
//! The box you type in becomes a bar that shows whose turn it is and what was heard.

use super::*;
use chuck_voice::Heard;
use gtk::cairo;

/// What begins so soon after his last word may still be the loudspeaker (it takes a moment until a sound is noticed).
const ECHO: Duration = Duration::from_millis(650);
/// With nothing said for so long, he stops listening.
const QUIET: Duration = Duration::from_secs(300);
/// So long a word on the way is still true: work goes faster than telling of it, and in a game it is about the move before.
const STALE: Duration = Duration::from_secs(8);
/// He falls silent as soon as somebody seems to speak, and goes on when that is heard to have been nobody. Should nothing be
/// heard of it at all, after so long.
const HELD: Duration = Duration::from_secs(8);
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
    /// What it has to say when you are done speaking, or when it has said what it is saying: nothing is cut off, and
    /// nothing left out.
    later: VecDeque<(String, Kind, Instant)>,
    /// The one it is saying is no more than a word on the way.
    word: Option<u64>,
    /// You said something while it worked: what it says next answers that, and is read in full.
    answers: bool,
    /// How many of the cards that wait were read out.
    asked: usize,
    /// The microphone can't be opened (it failed): Space tries again.
    deaf: bool,
    /// What he is saying, or has just said, and when that ended: so that he doesn't take it for you.
    saying: String,
    quiet: Option<Instant>,
    /// What is heard now began while he spoke: his own words may be in it.
    mixed: bool,
    /// And he was in the middle of it.
    amid: bool,
    /// That sounded like you, the last time something was heard while he spoke.
    maybe: bool,
    /// You cut him short: "stop" was said to his words, not to his work.
    cut: bool,
    /// And what he was saying then has more to it.
    broke_off: bool,
    /// A single word of yours as it was first understood ("Stop."): at its end it is often heard as something else.
    first: String,
    /// Since when nobody has said anything.
    since: Instant,
    /// The last thing he said was a question.
    asked_you: bool,
    /// His own voice is taken out of what is heard: whatever is heard is you.
    clear: bool,
    /// He fell silent in the middle of a word then, as somebody seemed to speak.
    held: Option<Instant>,
    /// Who answers while nothing is at work, once he is there.
    front: Option<chuck_runtime::front::Front>,
    comes: Option<Receiver<chuck_runtime::front::Front>>,
    /// He is at an answer; and what you said since then.
    receives: bool,
    more: Vec<String>,
    /// When the call began, and whether that was heard.
    began: Instant,
    open: bool,
}

/// What comes back from the one who talks.
enum Reply {
    /// A sentence, as soon as it is there.
    Sentence(String),
    /// That was all, and what it means for the work. None: he couldn't be reached.
    Over(Option<chuck_runtime::front::Turn>),
}

/// The bar, in the place of the box you type in.
#[derive(Clone)]
pub(super) struct Bar {
    pub root: gtk::Box,
    words: gtk::Label,
    state: gtk::Label,
    /// How long you have been talking.
    clock: gtk::Label,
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

/// The line is open; and it is closed.
const OPENS: &[(f64, f64)] = &[(523.3, 0.11), (784.0, 0.24)];
const CLOSES: &[(f64, f64)] = &[(523.3, 0.11), (392.0, 0.26)];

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
        let clock = label("0:00", &["talk-clock", "numeric", "dim-label"]);
        clock.set_wrap(false);
        row.append(&clock);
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
        Bar { root, words, state, clock, face, stop, pause, end, wave, look, levels }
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
    // ("okay, that's all, goodbye", "bye, see you later": nothing in it but a farewell)
    let parting = ["thats", "that", "is", "was", "all", "it", "for", "today", "now", "good", "goodbye", "bye", "byebye", "see", "ya", "later", "soon", "talk", "to", "have", "a", "nice", "great", "day", "night", "evening", "one", "ciao", "then", "so", "well"];
    let farewell = ["goodbye", "bye", "byebye", "ciao"];
    let words: Vec<&str> = t.split_whitespace().collect();
    words.iter().all(|w| parting.contains(w)) && (words.iter().any(|w| farewell.contains(w)) || t.contains("see ya") || t.contains("talk to later") || t == "see later")
        || matches!(t.as_str(), "goodbye" | "good bye" | "bye" | "bye bye" | "thats all" | "that is all" | "that was all" | "thatll be all" | "thats it" | "stop listening" | "stop talking"
        | "end the talk" | "end the conversation" | "tschüss" | "auf wiedersehen" | "das wars" | "doviđenja" | "to je sve" | "adiós" | "eso es todo" | "au revoir" | "cest tout"
        | "arrivederci" | "tchau" | "tot ziens")
}

/// Said to his words, and not to his work: he is to be quiet, and to listen.
fn only_quiet(text: &str) -> bool {
    let t: String = text.to_lowercase().chars().filter(|c| c.is_alphanumeric() || *c == ' ').collect();
    let t = t.split_whitespace().filter(|w| !matches!(*w, "chuck" | "ok" | "okay" | "please" | "no" | "hey" | "just" | "now" | "bro" | "man")).collect::<Vec<_>>().join(" ");
    chuck_runtime::words::stop(text) || matches!(t.as_str(), "wait" | "wait wait" | "wait a second" | "wait a minute" | "wait a moment" | "hold on" | "hold on a second" | "hold on a minute" | "hang on" | "hang on a second"
        | "one second" | "one moment" | "a second" | "quiet" | "be quiet" | "shut up" | "shush" | "enough" | "thats enough" | "pause" | "silence" | "warte" | "moment" | "ruhe" | "sei still" | "čekaj" | "samo malo"
        | "tiho" | "espera" | "silencio" | "attends" | "tais toi" | "aspetta" | "zitto")
}

/// A sound that was taken for a word, and is none one would say to somebody at work ("Uh.", "Thank you.").
fn a_stray_sound(text: &str) -> bool {
    let t: String = text.to_lowercase().chars().map(|c| if c.is_alphanumeric() || c == '\'' { c } else { ' ' }).collect();
    let t = t.split_whitespace().collect::<Vec<_>>().join(" ");
    t.chars().filter(|c| c.is_alphanumeric()).count() < 2 || matches!(t.as_str(), "uh" | "um" | "hm" | "hmm" | "mm" | "mhm" | "mm hmm" | "huh" | "oh" | "ah" | "eh" | "er" | "the" | "a" | "and" | "so" | "you"
        | "thank you" | "thanks" | "thanks for watching" | "thank you for watching" | "yeah" | "okay" | "ok" | "right" | "cool" | "nice" | "wow")
}

/// Something said on the way that is no more than that ("I'll look at the logs."), and not what it found.
pub(super) fn a_word_on_the_way(text: &str) -> bool {
    !text.trim().contains('\n') && text.trim().chars().count() <= 160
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

    /// You are speaking, or it is, or something waits to be said: this (`text`) is said after that.
    pub(super) fn says_it_later(&mut self, text: &str) -> bool {
        let Some(a) = self.aloud.as_mut().filter(|a| matches!(a.turn, Turn::Heard | Turn::Speaking(_)) || !a.later.is_empty()) else { return false };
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

    /// It reads this `text` out in the talk. (It was given to the voice already: `n`.) You are heard all the same.
    pub(super) fn speaks(&mut self, n: u64, text: &str) {
        let Some(a) = self.aloud.as_mut().filter(|_| n > 0) else { return };
        // (what he said before may still be in the room)
        let before = if a.quiet.is_none_or(|t| t.elapsed() < 3 * ECHO) { std::mem::take(&mut a.saying) } else { String::new() };
        let from = before.char_indices().rev().nth(1500).map_or(0, |x| x.0);
        a.saying = format!("{} {}", &before[from..], chuck_voice::clean::clean(text) + " " + text);
        (a.quiet, a.maybe, a.since, a.broke_off) = (None, false, Instant::now(), false);
        a.asked_you = text.trim_end().ends_with('?');
        self.turn(Turn::Speaking(n));
    }

    /// He speaks, or has only just stopped: what is heard may be himself.
    fn may_be_him(&self) -> bool {
        self.aloud.as_ref().is_some_and(|a| matches!(a.turn, Turn::Speaking(_)) || a.quiet.is_some_and(|t| t.elapsed() < ECHO))
    }

    /// It stops speaking, and what it was going to say next isn't said either.
    fn hush(&mut self) {
        self.voice.stop();
        if let Some(a) = &mut self.aloud {
            a.held = None;
            a.broke_off = matches!(a.turn, Turn::Speaking(_));
            if matches!(a.turn, Turn::Speaking(_)) { a.quiet = Some(Instant::now()) }
            a.later.clear();
        }
    }

    /// That was nobody: he goes on in the middle of the word he was at.
    fn goes_on(&mut self) {
        if self.aloud.as_mut().and_then(|a| a.held.take()).is_some() {
            self.voice.go_on();
            self.show_turn();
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
            Turn::Speaking(_) => "Say something, and it stops speaking (or press Space)",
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
            Turn::Speaking(_) => b.say("Just talk: I stop when you say something.", true),
            _ => {}
        }
        b.wave.queue_draw();
    }

    /// The microphone is open, whoever's turn it is.
    fn keep_listening(&mut self) {
        if self.heard.is_some() || self.ears.busy() || self.aloud.as_ref().is_none_or(|a| a.deaf || matches!(a.turn, Turn::Paused(_))) {
            return;
        }
        let s = Settings::load();
        let (tx, rx) = channel();
        self.ears.stay(tx, &chuck_voice::Ear::from(&s), s.str("mic_command").unwrap_or(""), super::voice::longest(&s));
        self.heard = Some(rx);
    }

    /// It is your turn.
    fn listen_aloud(&mut self) {
        if let Some(a) = &mut self.aloud {
            (a.deaf, a.since) = (false, Instant::now());
        }
        let open = self.heard.is_some();
        if !open { self.ui.talk.levels.borrow_mut().clear() }
        self.turn(if open { Turn::Yours } else { Turn::Opening });
        self.keep_listening();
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
    st.aloud = Some(Aloud { turn: Turn::Opening, later: VecDeque::new(), asked: 0, deaf: false, word: None, answers: false, saying: String::new(), quiet: None, mixed: false, amid: false, maybe: false, cut: false, broke_off: false, first: String::new(), since: Instant::now(), asked_you: false, clear: false, held: None, front: None, comes: Some(who_answers(&st)), receives: false, more: Vec::new(), began: Instant::now(), open: false });
    st.ui.talk.clock.set_label("0:00");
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

/// He is there before the first word is said to him.
fn who_answers(st: &State) -> Receiver<chuck_runtime::front::Front> {
    let (tx, rx) = channel();
    let (settings, folder) = (Settings::load(), st.folder.clone());
    let (scripted, memory) = (stands_in(st, &settings, &folder), st.memory.clone());
    std::thread::Builder::new().name("chuck-receives".into()).spawn(move || {
        let Some((model, cfg)) = scripted.or_else(|| setup::from_settings(&settings, &folder, None).ok().map(|s| (s.model, s.cfg))) else { return };
        let rt = Runtime::new(model, chuck_runtime::RuntimeConfig { memory: Some(memory), ..cfg }, Events(None));
        let _ = tx.send(chuck_runtime::front::Front::new(rt.kernel.clone(), rt.model.clone(), rt.cfg.clone()));
    }).ok();
    rx
}

/// Nothing is at work, and somebody says something: he answers at once, and what there is to do begins behind that. -> he does
fn receives(shared: &Shared, said: &str) -> bool {
    let mut st = shared.borrow_mut();
    if !st.aloud() || st.running.is_some() || said.starts_with('/') || !st.folder.is_dir() || st.waiting.iter().any(Waits::open)
        || st.saved.plan_first || st.plan_here().is_some() || chuck_runtime::resume::go_on(said) && st.paused_here(false).is_some() {
        return false;
    }
    let mut before = st.saved.history.clone();
    let Some(a) = &mut st.aloud else { return false };
    if let Some(l) = before.last_mut().filter(|_| a.broke_off) { l.1.push_str("\n(They interrupted you while you were saying this.)") }
    if a.receives {
        a.more.push(said.to_string());
        return true;
    }
    if let Some(f) = a.comes.as_ref().and_then(|c| c.try_recv().ok()) { (a.front, a.comes) = (Some(f), None) }
    let Some(front) = a.front.clone() else { return false };
    let (tx, rx) = channel();
    let words = said.to_string();
    if std::thread::Builder::new().name("chuck-front".into()).spawn(move || {
        let t = front.receives(&words, &before, &mut |s| { let _ = tx.send(Reply::Sentence(s.to_string())); });
        let _ = tx.send(Reply::Over(t));
    }).is_err() {
        return false;
    }
    a.receives = true;
    let (sh, id, said) = (shared.clone(), st.saved.id.clone(), said.to_string());
    glib::timeout_add_local(Duration::from_millis(30), move || {
        let mut more = Vec::new();
        let over = within(&mut sh.borrow_mut(), &id, |st| {
            for r in rx.try_iter() {
                match r {
                    Reply::Sentence(s) => replies(st, &s),
                    Reply::Over(t) => {
                        if let Some(a) = &mut st.aloud {
                            a.receives = false;
                            more = std::mem::take(&mut a.more);
                        }
                        received(st, &sh, &said, t);
                        return true;
                    }
                }
            }
            false
        });
        // (said while he was still answering: now it is its turn)
        for m in more {
            if !receives(&sh, &m) { start(&sh, m) }
        }
        if over == Some(false) { glib::ControlFlow::Continue } else { glib::ControlFlow::Break }
    });
    true
}

/// What it comes to: that was all, or it is worked on now.
fn received(st: &mut State, shared: &Shared, said: &str, t: Option<chuck_runtime::front::Turn>) {
    // (nobody answered: it is a job like any other)
    let Some(t) = t else { return begin(st, shared, said.to_string(), Vec::new()) };
    if !t.pass.is_empty() {
        st.told = Some((t.say.clone(), format!("(Said aloud, on the phone. They were told already: “{}”. For the work it means: {})", t.say, t.pass.join(" / ")))).filter(|t| !t.0.is_empty());
        begin(st, shared, said.to_string(), Vec::new());
        st.told = None;
    } else if !t.say.is_empty() {
        st.add(Entry::User { text: said.to_string() });
        st.add(Entry::Lead { text: t.say.clone(), model: String::new() });
        st.saved.history.push(("user".into(), said.to_string()));
        st.saved.history.push(("lead".into(), t.say.clone()));
    }
    let folder = st.folder.display().to_string();
    for k in &t.keep {
        let Some((ok, msg)) = st.aloud.as_ref().and_then(|a| a.front.as_ref()).map(|f| f.keeps(k, &folder)) else { continue };
        st.say(if ok { "step" } else { "warn" }, if ok { format!("Remembered: {}", one_line(k, 160)) } else { format!("Couldn't remember that: {msg}") });
    }
    st.save();
}

/// One word, said while he speaks, that was heard as nothing one would say then: it was "stop". (The ear knows sentences; of half
/// a second it makes "Starbed", "So?" or "Stuff".)
fn nearly_stop(text: &str) -> bool {
    let w: Vec<String> = text.to_lowercase().split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()).map(String::from).collect();
    let [w] = &w[..] else { return false };
    matches!(w.as_str(), "so" | "sob" | "sub" | "dab" | "top" | "stub" | "stab" | "stuff" | "stock" | "stomach" | "starbed" | "starbeam" | "starman" | "starve" | "stopped" | "stopping" | "stops")
}

/// Back to typing.
fn end(shared: &Shared, why: &str) {
    let mut st = shared.borrow_mut();
    let Some(a) = st.aloud.take() else { return };
    if a.open { st.voice.notes(CLOSES, &chuck_voice::Prefs::from(&Settings::load())) }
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
        // ("stop", said to his words: he has stopped. The work goes on, and a second one ends that)
        let cut = shared.borrow_mut().aloud.as_mut().is_some_and(|a| std::mem::take(&mut a.cut));
        if cut && only_quiet(&text) && !shared.borrow().waiting.iter().any(Waits::open) {
            let mut st = shared.borrow_mut();
            st.turn(Turn::Between(Instant::now()));
            if st.running.is_some() { st.ui.talk.say("Quiet now, and still at work. Say stop to stop the work.", true) }
            return;
        }
        if !receives(shared, &text) { start(shared, text) }
    }
    let mut st = shared.borrow_mut();
    st.keep_listening();
    let Some(a) = &st.aloud else { return };
    let (running, cards) = (st.running.is_some() || a.receives, st.waiting.iter().filter(|w| w.open()).count());
    let by_hand = st.waiting.iter().rev().find(|w| w.open()).is_some_and(|w| w.by_hand);
    let (asked, more) = (a.asked, !a.later.is_empty());
    match a.turn.clone() {
        Turn::Speaking(_) if a.held.is_some_and(|t| t.elapsed() > HELD) => st.goes_on(),
        Turn::Speaking(n) if !st.voice.speaking(n) => {
            if let Some(a) = &mut st.aloud { (a.quiet, a.since) = (Some(Instant::now()), Instant::now()) }
            if let Some(why) = st.voice.trouble(n) {
                st.ui.status.set_label(&format!("Can't read aloud: {why}"));
            }
            st.turn(Turn::Between(Instant::now()));
        }
        Turn::Between(since) if since.elapsed() >= BREATH => {
            if let Some((t, k)) = st.says_next() {
                if k == Kind::Word { says_a_word(&mut st, &t) } else { super::voice::speak_now(&mut st, &t) }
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
        Turn::Working if !running || cards > asked || more => st.turn(Turn::Between(Instant::now())),
        Turn::Yours if a.since.elapsed() > QUIET => pause(&mut st, "I stopped listening after some minutes of quiet. Click, or press Space, to go on."),
        Turn::Yours | Turn::Heard if st.heard.is_none() => st.turn(Turn::Between(Instant::now())),
        Turn::Click if !by_hand => st.turn(Turn::Between(Instant::now())),
        _ => {}
    }
    if cards < asked {
        if let Some(a) = &mut st.aloud {
            a.asked = cards;
        }
    }
    let running = st.running.is_some();
    let b = &st.ui.talk;
    let long = st.aloud.as_ref().map_or(0, |a| a.began.elapsed().as_secs());
    let long = if long < 3600 { format!("{}:{:02}", long / 60, long % 60) } else { format!("{}:{:02}:{:02}", long / 3600, long / 60 % 60, long % 60) };
    if b.clock.label() != long { b.clock.set_label(&long) }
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
    use chuck_voice::echo::{self, Who};
    let mut st = shared.borrow_mut();
    let events: Vec<Heard> = st.heard.as_ref()?.try_iter().collect();
    for e in events {
        let speaks = matches!(st.aloud.as_ref()?.turn, Turn::Speaking(_));
        let asked = st.waiting.iter().any(Waits::open);
        if e == Heard::Speech {
            let him = st.may_be_him();
            let a = st.aloud.as_mut()?;
            (a.mixed, a.amid) = (him, speaks);
        }
        let clear = st.aloud.as_ref()?.clear;
        let him = speaks || st.aloud.as_ref()?.mixed;
        let saying = if him { st.aloud.as_ref()?.saying.clone() } else { String::new() };
        // whose turn it is when that was nobody
        let back = |st: &mut State| {
            let t = if st.running.is_some() && !st.waiting.iter().any(Waits::open) { Turn::Working } else { Turn::Yours };
            st.turn(t);
        };
        match e {
            Heard::Listening => match st.aloud.as_ref()?.turn {
                Turn::Opening => {
                    if !std::mem::replace(&mut st.aloud.as_mut()?.open, true) {
                        st.voice.notes(OPENS, &chuck_voice::Prefs::from(&Settings::load()));
                    }
                    st.turn(Turn::Yours);
                }
                // (that was a cough, or a door)
                Turn::Heard => back(&mut st),
                _ => st.goes_on(),
            },
            Heard::Clear(is) => st.aloud.as_mut()?.clear = is,
            // (that is no loudspeaker: he falls silent at once, as people do, and hears what it is)
            Heard::Speech if speaks && clear => {
                if st.voice.hold() {
                    st.aloud.as_mut()?.held = Some(Instant::now());
                    st.ui.talk.say("I'm listening.", true);
                }
            }
            // (while he speaks, a sound is him until there are words)
            Heard::Speech if him => {}
            Heard::Speech => {
                st.ui.talk.say("I'm listening.", true);
                st.turn(Turn::Heard);
            }
            Heard::Level(l) => if !speaks { st.ui.talk.level(l) },
            Heard::Partial(t) => {
                if him && st.aloud.as_ref()?.turn != Turn::Heard {
                    let who = echo::who(&t, &saying);
                    let left = echo::without(&t, &saying);
                    // (twice in a row more yours than his, or a word that is only said to somebody: that is you)
                    let likely = who == Who::You || who == Who::Unsure && left.split_whitespace().count() >= 2;
                    let you = echo::calls(&t, &saying) || who == Who::You && (clear || st.aloud.as_ref()?.maybe) || clear && who == Who::Unsure && !a_stray_sound(&t);
                    st.aloud.as_mut()?.maybe = likely;
                    // (it sounds like you: he waits with the rest until that is certain)
                    if !you && likely && speaks && st.voice.hold() {
                        st.aloud.as_mut()?.held.get_or_insert_with(Instant::now);
                    }
                    if !you {
                        if who == Who::Himself {
                            st.ears.forget();
                            st.goes_on();
                        }
                        continue;
                    }
                    // he is cut short, and listens
                    if speaks {
                        st.hush();
                        st.aloud.as_mut()?.cut = true;
                    }
                    st.turn(Turn::Heard);
                }
                let t = if saying.is_empty() || clear { t } else { echo::without(&t, &saying) };
                if let Some(a) = &mut st.aloud {
                    if t.split_whitespace().count() == 1 && a.first.is_empty() { a.first = t.clone() }
                }
                if !t.is_empty() { st.ui.talk.say(&t, false) }
            }
            Heard::Loading => if !speaks { st.ui.talk.state.set_label("Writing it down") },
            Heard::Final(t) => {
                let first = std::mem::take(&mut st.aloud.as_mut()?.first);
                st.aloud.as_mut()?.since = Instant::now();
                // ("Stop." is "Dab." by the time the breath after it is heard, too)
                let t = if t.split_whitespace().count() <= 1 && chuck_runtime::words::stop(&first) { first } else { t };
                let t = if speaks && nearly_stop(&t) { "Stop.".to_string() } else { t };
                let mine = st.aloud.as_ref()?.turn == Turn::Heard;
                let t = if saying.is_empty() || clear { t } else { echo::without(&t, &saying) };
                let (likely, asked_you) = { let a = st.aloud.as_mut()?; (std::mem::take(&mut a.maybe), a.asked_you) };
                if him && !mine {
                    let (who, n) = (echo::who(&t, &saying), t.split_whitespace().count());
                    // (in the middle of his words it takes more than a scrap; when he has ended, a "yes" to what he asked is one)
                    let you = echo::calls(&t, &saying) || who == Who::You && (likely || clear || n > 3 || !speaks) || clear && n > 0 && !a_stray_sound(&t) && who != Who::Himself || who == Who::Unsure && !speaks && n > 0 && (asked_you || n > 1)
                            // (begun while he spoke, and heard as something odd: "And tap passport", for his own "half past four")
                            && (clear || !st.aloud.as_ref()?.amid);
                    if !you {
                        st.goes_on();
                        continue;
                    }
                }
                // (a single sound while he works is no order: somebody else's word, a cough, the film it plays)
                let quiet = st.running.is_some() && !asked && !st.aloud.as_ref()?.asked_you;
                if t.is_empty() || quiet && a_stray_sound(&t) {
                    st.aloud.as_mut()?.cut = false;
                    st.turn(Turn::Between(Instant::now()));
                    continue;
                }
                if speaks {
                    st.hush();
                    st.aloud.as_mut()?.cut = true;
                }
                st.ui.talk.say(&t, false);
                return Some(t);
            }
            Heard::Nothing | Heard::Cancelled => {
                st.heard = None;
                return None;
            }
            Heard::Error(e) => {
                st.heard = None;
                if let Some(a) = &mut st.aloud { a.deaf = true }
                if st.running.is_some() || speaks {
                    // (the work goes on; that you can't be heard is said, once)
                    st.ui.talk.say(&format!("I can't hear you: {}. Press Space to try again.", e.trim_end_matches('.')), true);
                } else {
                    st.turn(Turn::Paused(format!("{}.", capital(e.trim_end_matches('.')))));
                }
                return None;
            }
        }
    }
    None
}

/// Said while he works: the one who talks answers at once, and the work hears of it what it has to. -> he does
pub(super) fn while_it_works(st: &mut State, shared: &Shared, said: &str) -> bool {
    if !st.aloud() { return false }
    let Some(r) = st.running.as_ref() else { return false };
    let Some(front) = r.front.clone() else { return false };
    let (live, began) = (r.live.clone(), r.started);
    let ask = st.saved.entries.iter().rev().find_map(|e| if let Entry::User { text } = e { Some(text.clone()) } else { None }).unwrap_or_default();
    // (the request itself is the last of it)
    let mut before = st.saved.history.clone();
    before.pop();
    let (tx, rx) = channel();
    let words = said.to_string();
    if std::thread::Builder::new().name("chuck-front".into()).spawn(move || {
        let t = front.answers(&words, &ask, &before, &live, &mut |s| { let _ = tx.send(Reply::Sentence(s.to_string())); });
        let _ = tx.send(Reply::Over(t));
    }).is_err() {
        return false;
    }
    let (sh, id, said) = (shared.clone(), st.saved.id.clone(), said.to_string());
    glib::timeout_add_local(Duration::from_millis(30), move || {
        let over = within(&mut sh.borrow_mut(), &id, |st| {
            for r in rx.try_iter() {
                match r {
                    Reply::Sentence(s) => replies(st, &s),
                    Reply::Over(t) => {
                        // (the job it was said to; what came after its end is for the next one)
                        let there = st.running.as_ref().is_some_and(|r| r.started == began);
                        takes(st, &sh, &said, t, there);
                        return true;
                    }
                }
            }
            false
        });
        if over == Some(false) { glib::ControlFlow::Continue } else { glib::ControlFlow::Break }
    });
    true
}

/// A sentence of an answer to you: before all that he had yet to say about his work.
fn replies(st: &mut State, text: &str) {
    if !st.aloud() { return }
    let Some(a) = &mut st.aloud else { return };
    a.later.retain(|l| l.1 != Kind::Word);
    if let (Turn::Speaking(n), Some(w)) = (&a.turn, a.word) {
        if *n == w { st.voice.enough(w) }
    }
    if matches!(a.turn, Turn::Speaking(_) | Turn::Heard) || !a.later.is_empty() {
        a.later.push_back((text.to_string(), Kind::Answer, Instant::now()));
    } else {
        speak(st, text);
    }
}

/// What the answer means: kept, passed on to the work, for later, or the end of it. `there`: that job still goes on.
fn takes(st: &mut State, shared: &Shared, said: &str, t: Option<chuck_runtime::front::Turn>, there: bool) {
    let Some(t) = t else {
        // nobody answered: the work itself hears it
        if let Some(r) = &mut st.running {
            if let Err(e) = r.steer.send(said.to_string()) { r.late.push(e.0) }
        } else {
            begin(st, shared, said.to_string(), Vec::new());
        }
        return;
    };
    st.saved.history.push(("user".into(), said.to_string()));
    if !t.say.is_empty() {
        st.saved.history.push(("lead".into(), t.say.clone()));
        st.add(Entry::Lead { text: t.say.clone(), model: String::new() });
    }
    let folder = st.folder.display().to_string();
    for k in &t.keep {
        let Some((ok, msg)) = st.running.as_ref().and_then(|r| r.front.as_ref()).map(|f| f.keeps(k, &folder)) else { continue };
        st.say(if ok { "step" } else { "warn" }, if ok { format!("Remembered: {}", one_line(k, 160)) } else { format!("Couldn't remember that: {msg}") });
    }
    if let Some(a) = &mut st.aloud {
        // (what he looks up for you is told in full when it is there)
        a.answers = !t.pass.is_empty();
    }
    if t.stop && there {
        st.auto_cancel.set(true);
        if let Some(r) = &st.running { r.stop.store(true, Ordering::SeqCst) }
    }
    let mut next: Vec<String> = t.next.clone();
    if !t.pass.is_empty() {
        let went = there && !t.stop && st.running.as_ref().is_some_and(|r| chuck_runtime::front::passed_on(said, &t, &r.steer));
        if !went { next.push(said.to_string()) }
    }
    for n in next {
        match &mut st.running {
            Some(r) => r.late.push(n),
            None => { begin(st, shared, n, Vec::new()); }
        }
    }
    st.save();
}

/// Said in passing: it gives way to what is newer.
fn says_a_word(st: &mut State, text: &str) {
    super::voice::speak_now(st, text);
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

/// It said something on the way (`text`), or it does something now (None): then what it said was no answer. Nobody wants to
/// be told by somebody at work what he is doing, all the time: that stands on the screen. Aloud there is, on a call, the first
/// word ("I'll look at the logs."), so that you know you were heard, and what answers something you said meanwhile. `end`: the
/// job is over, with this answer, which is read next. What he had found out just before is read with it where the answer only
/// refers to it ("Both are right now.").
pub(super) fn on_the_way(st: &mut State, text: Option<&str>, end: Option<&str>) {
    if st.behind {
        return;
    }
    let said = match text {
        Some(t) => st.unread.replace(t.to_string()),
        None => st.unread.take(),
    };
    let said = said.filter(|t| end.is_none_or(|e| !same_words(t, e)) && text.is_none_or(|n| !same_words(t, n)));
    let talk = st.aloud();
    if let Some(f) = &mut st.found { f.1 += 1 }
    let mut now = None;
    if let Some(t) = said {
        let answers = talk && st.aloud.as_mut().is_some_and(|a| std::mem::take(&mut a.answers));
        let short = a_word_on_the_way(&t);
        let first = talk && !std::mem::replace(&mut st.begun_aloud, true);
        if answers {
            now = Some((t, Kind::Answer));
        } else if first && end.is_none() {
            // (its first sentence says that you were heard, and what he makes of it)
            let word = if short { t.clone() } else { chuck_voice::clean::brief(&t, false) };
            // (should the rest of it be told at the end, then without what was heard already)
            if !short { st.found = Some((t.trim_start().strip_prefix(word.as_str()).unwrap_or(&t).trim_start().to_string(), 0)) }
            now = Some((word, Kind::Word)).filter(|w| !w.0.trim().is_empty());
        } else if !short {
            st.found = Some((t, 0));
        }
    }
    if let Some(e) = end {
        // (what you said to that job isn't answered by the next one)
        if let Some(a) = st.aloud.as_mut().filter(|_| talk) { a.answers = false }
        // (on a call nobody sees what stands on the screen)
        let whole = |t: &str| chuck_voice::clean::clean(t).chars().count() as f64;
        now = now.or_else(|| st.found.take().filter(|(t, ago)| *ago <= 3 && !same_words(t, e) && whole(e) < whole(t) * if talk { 1.2 } else { 0.6 }).map(|f| (f.0, Kind::Answer)));
    }
    let Some((t, k)) = now else { return };
    if !talk {
        return speak(st, &t);
    }
    let Some(a) = &mut st.aloud else { return };
    if matches!(a.turn, Turn::Speaking(_) | Turn::Heard | Turn::Between(_)) || !a.later.is_empty() {
        a.later.push_back((t, k, Instant::now()));
    } else if k == Kind::Answer {
        speak(st, &t);
    } else if a.turn == Turn::Working {
        says_a_word(st, &t);
    }
}

/// Is what he said (`a`) all there in `b`, whatever the marks around it?
fn same_words(a: &str, b: &str) -> bool {
    let words = |t: &str| t.to_lowercase().split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" ");
    format!(" {} ", words(b)).contains(&format!(" {} ", words(a)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_goodbye_ends_it_and_a_sentence_with_one_in_it_doesnt() {
        assert!(["Goodbye.", "Okay, that's all, thanks.", "Bye, Chuck!", "Das war's."].iter().all(|t| goodbye(t)));
        assert!(["Okay, that's all goodbye.", "Bye, see you later!", "That's it for today, thanks, bye.", "Good night, bye"].iter().all(|t| goodbye(t)));
        assert!(["Wait", "Hold on a second.", "Chuck, be quiet please", "Stop."].iter().all(|t| only_quiet(t)) && !["Wait for the build", "Hold on to that file", "What?"].iter().any(|t| only_quiet(t)));
        assert!(!["Say goodbye to Ana in the letter.", "That is all for today, now close the window", "Is that all?", "That's it, the second one.", "Stop", "Thank you."].iter().any(|t| goodbye(t)));
    }

    #[test]
    fn a_cough_is_no_order_and_a_word_is() {
        assert!(["Uh.", "Mm-hmm.", "", "...", "Thank you.", "Okay."].iter().all(|t| a_stray_sound(t)));
        assert!(!["Stop.", "Wait!", "Faster.", "No, the second one.", "Try crane.", "Thank you, and now stop the recording."].iter().any(|t| a_stray_sound(t)));
    }

    #[test]
    fn a_stop_that_was_misheard_is_one() {
        assert!(["Starbed", "So?", "Stomach.", "Stuff"].iter().all(|t| nearly_stop(t)));
        assert!(!["Start", "So what", "Yes", "Stop", "", "Sure."].iter().any(|t| nearly_stop(t)));
    }

    #[test]
    fn the_same_words_are_read_once() {
        assert!(same_words("**All of it** works now.", "All of it works now.\n\n- one\n- two") && !same_words("I looked at the logs.", "All of it works now."));
        assert!(!same_words("It works", "It worksheets") && same_words("Done", "done"));
    }

    #[test]
    fn a_word_on_the_way_is_no_answer() {
        assert!(a_word_on_the_way("The disk is nearly full. I'll see what takes the space, starting with the largest folders."));
        assert!(!a_word_on_the_way("The disk is nearly full.\n\nThe largest folders are Games and Videos. I'll check once more."));
    }
}
