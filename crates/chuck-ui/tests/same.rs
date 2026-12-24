//! What stands on the screen when the work is over is what stands there when the conversation is opened again, and the
//! answer is always in it: whatever the AI said on the way, twice, half, or not at all. Jobs made up at random, each one
//! drawn while it happens and once more from what was kept. In every other round somebody talks to it while it works, and
//! stops it in the middle. Needs a display (`xvfb-run`).
//! `CHUCK_SAME_SEED=7 CHUCK_SAME_ROUNDS=1` does one of them again.

mod hands;

use adw::prelude::*;
use chuck_model::{ChatModel, ChatRequest, ModelError, Outcome, Sink};
use gtk::glib;
use hands::{complaints, Dice};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const ASKS: usize = 5;

/// An AI that says all sorts of things on the way, and in the end an answer with a number in it.
struct Chatty {
    dice: Mutex<Dice>,
    /// How many replies of this job are still to come before its answer, and which job it is.
    left: Mutex<(usize, String, usize)>,
    /// What it said last on the way: AIs say the same thing before one command after the other.
    before: Mutex<String>,
    /// The last words to each ask that had nothing to do in them.
    answers: Arc<Mutex<Vec<(String, String)>>>,
}

impl Chatty {
    fn reply(&self, r: &ChatRequest) -> String {
        let ask = r.messages.iter().rev().filter(|m| m["role"] == "user").filter_map(|m| m["content"].as_str()).find_map(|t| t.split("job number ").nth(1))
            .map(|t| t.chars().take_while(char::is_ascii_digit).collect::<String>()).unwrap_or_default();
        let (mut d, mut left) = (self.dice.lock().unwrap(), self.left.lock().unwrap());
        if left.1 != ask {
            *left = (d.roll(10), ask.clone(), left.2);
        }
        left.2 += 1;
        let n = left.2;
        if left.0 == 0 {
            // (now and then the same words as on the way, or the ones of the job before)
            let said = match d.roll(5) {
                0 => "Let me check that for you.\n\nIt is as it should be.".to_string(),
                1 => "All of it is as it should be.".into(),
                2 => format!("**Answer {n}.** It is done, and this is what came of it:\n\n- one\n- two\n\n| a | b |\n|---|---|\n| {n} | 2 |"),
                _ => format!("Answer {n}: it is as it should be."),
            };
            self.said(ask, &said);
            return said;
        }
        left.0 -= 1;
        let mut before = self.before.lock().unwrap();
        let say = match d.roll(12) {
            8.. => before.clone(),
            0 | 1 => "Let me check that for you.\n\nIt is as it should be.".to_string(),
            2 => "All of it is as it should be.".into(),
            3 => format!("Step {n}: **looking** at `it`.\n\n- first this\n- then that"),
            4 => "\u{200b}\n\n\u{200b}".into(),
            5 => format!("I found {n} of them, and they are all\n\nfar apart from one another."),
            _ => String::new(),
        };
        before.clone_from(&say);
        let run = match d.roll(9) {
            0 => format!("```bash\necho {n}\n```\n\n```bash\necho {n} again; false\n```"),
            1 => format!("```write note-{n}.txt\nthe note number {n}\n```"),
            2 => "```bash\nfor i in 1 2 3; do echo $i; sleep 0.05; done\n```".into(),
            3 => String::new(),
            4 => "```read nothing-here.txt\n```".into(),
            5 => format!("```bash\necho {n}\n```\n\nAnd then there are words after it, number {n}."),
            _ => format!("```bash\necho {n}\n```"),
        };
        // (one with nothing to do in it may be taken for the answer)
        if run.is_empty() {
            self.said(ask, &say);
        }
        format!("{say}\n\n{run}")
    }

    fn said(&self, ask: String, words: &str) {
        let Some(line) = words.lines().next().filter(|l| l.contains(char::is_alphabetic)) else { return };
        let mut all = self.answers.lock().unwrap();
        all.retain(|a| a.0 != ask);
        all.push((ask, line.replace(['*', '`'], "")));
    }
}

impl ChatModel for Chatty {
    fn chat(&self, r: &ChatRequest, sink: &mut dyn Sink) -> Result<Outcome, ModelError> {
        let said = self.reply(r);
        let (size, wait) = { let mut d = self.dice.lock().unwrap(); (5 + d.roll(60), 5 + d.roll(70) as u64) };
        for piece in said.chars().collect::<Vec<_>>().chunks(size) {
            if sink.should_stop() {
                return Err(ModelError::Stopped);
            }
            sink.delta(&piece.iter().collect::<String>());
            std::thread::sleep(Duration::from_millis(wait));
        }
        Ok(Outcome { text: said, ..Default::default() })
    }
}

fn one(w: &gtk::Widget, is: &dyn Fn(&gtk::Widget) -> bool) -> Option<gtk::Widget> {
    if is(w) {
        return Some(w.clone());
    }
    std::iter::successors(w.first_child(), |c| c.next_sibling()).find_map(|c| one(&c, is))
}

/// The parts of the conversation that are on the screen, in words.
fn parts(chat: &gtk::Widget) -> Vec<String> {
    fn words(w: &gtk::Widget, out: &mut Vec<String>) {
        if !w.is_mapped() {
            return;
        }
        if let Some(l) = w.downcast_ref::<gtk::Label>() {
            out.push(l.text().to_string());
        }
        if let Some(b) = w.downcast_ref::<gtk::Button>().filter(|b| b.label().is_none()) {
            out.push(format!("[{}]", b.tooltip_text().unwrap_or_default()));
        }
        std::iter::successors(w.first_child(), |c| c.next_sibling()).for_each(|c| words(&c, out));
    }
    let Some(all) = one(chat, &|w| w.has_css_class("user-row")).and_then(|r| r.parent()) else { return vec![] };
    std::iter::successors(all.first_child(), |c| c.next_sibling()).filter(|c| c.is_mapped()).map(|c| {
        let mut out = vec![c.css_classes().iter().map(|s| s.to_string()).filter(|s| !s.starts_with("arrives")).collect::<Vec<_>>().join(".")];
        words(&c, &mut out);
        out.join(" · ")
    }).collect()
}

fn yours(part: &str) -> bool {
    part.split(" · ").next().is_some_and(|class| class.contains("user-row"))
}

fn chat() -> Option<(adw::ApplicationWindow, gtk::Widget)> {
    let win = gtk::Window::list_toplevels().into_iter().filter_map(|w| w.downcast::<adw::ApplicationWindow>().ok()).find(|w| w.is_visible())?;
    let chat = one(win.upcast_ref(), &|w| w.has_css_class("chat-scroll"))?;
    Some((win, chat))
}

/// The conversation on the screen, once nothing has happened in it for a while and `over` says it is over.
fn settled(over: impl Fn(&[String]) -> bool + 'static) -> Rc<RefCell<Vec<String>>> {
    let out: Rc<RefCell<Vec<String>>> = Rc::default();
    let (to, was, same, waited) = (out.clone(), RefCell::new(vec![]), Cell::new(0), Cell::new(0));
    glib::timeout_add_local(Duration::from_millis(100), move || {
        waited.set(waited.get() + 1);
        assert!(waited.get() < 900, "it is never over: {:#?}", was.borrow());
        let Some((win, chat)) = chat() else { return glib::ControlFlow::Continue };
        let now = parts(&chat);
        same.set(if now == *was.borrow() && !now.is_empty() && over(&now) && one(win.upcast_ref(), &|w| w.has_css_class("stopbtn") && w.is_mapped()).is_none() { same.get() + 1 } else { 0 });
        was.replace(now);
        if same.get() < 6 {
            return glib::ControlFlow::Continue;
        }
        to.replace(was.take());
        win.close();
        glib::ControlFlow::Break
    });
    out
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-same-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    let now = Arc::new(Mutex::new(String::new()));
    let wrong = complaints(&now);
    let of = |k: &str, or: u64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(or);
    let (first, rounds) = (of("CHUCK_SAME_SEED", 1), of("CHUCK_SAME_ROUNDS", 4));
    let mut bad = vec![];
    for seed in first..first + rounds {
        *now.lock().unwrap() = format!("round {seed}");
        let folder = home.join(format!("demo{seed}"));
        std::fs::create_dir_all(&folder).unwrap();
        let answers: Arc<Mutex<Vec<(String, String)>>> = Arc::default();
        let model = Arc::new(Chatty { dice: Mutex::new(Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)), left: Mutex::default(), before: Mutex::default(), answers: answers.clone() });
        let ask = |n: usize| format!("say what comes of job number {n}");
        let rude = seed % 2 == 0;
        let mut d = Dice(seed.wrapping_mul(0xD1B5_4A32_D192_ED03) | 1);
        let (mut acts, mut at) = (vec![], 0);
        for n in 2..=ASKS {
            at += if rude { 250 + d.roll(1400) as u64 } else { 100 };
            if !rude {
                acts.push((at, "idle".to_string()));
            }
            acts.push((at + 50, format!("say {}", ask(n))));
        }
        let mut stops: Vec<u64> = if rude { (0..d.roll(4)).map(|_| 300 + d.roll(at as usize) as u64).collect() } else { vec![] };
        stops.sort_unstable_by(|a, b| b.cmp(a));
        let began = std::time::Instant::now();
        if rude {
            glib::timeout_add_local(Duration::from_millis(20), move || {
                let Some(next) = stops.last() else { return glib::ControlFlow::Break };
                if began.elapsed().as_millis() >= u128::from(*next) {
                    stops.pop();
                    if let Some(b) = hands::on_screen().and_then(|(_, on)| on.into_iter().find(|w| w.has_css_class("stopbtn"))).and_downcast::<gtk::Button>() {
                        b.emit_clicked();
                    }
                }
                glib::ControlFlow::Continue
            });
        }
        // (on a slow computer the last of them is said much later than it was meant to be)
        let seen = settled(move |p| p.iter().any(|p| p.contains(&format!("job number {ASKS}"))) && (!rude || began.elapsed().as_millis() > u128::from(at) + 700));
        chuck_ui::run(chuck_ui::Options { model: Some(model.clone()), folder: Some(folder.clone()), send: Some(ask(1)), then: acts,
                                          shot: Some((home.join("end.png"), 100_000)), width: 1000, height: 800, ..Default::default() });
        let back = std::fs::read_dir(home.join(".local/share/chucknorris/fleet-chats")).unwrap().flatten().map(|e| e.path())
            .find(|p| p.extension().is_some_and(|x| x == "json") && std::fs::read_to_string(p).is_ok_and(|t| t.contains(&format!("demo{seed}\"")))).expect("the conversation was kept");
        let again = settled(|_| true);
        chuck_ui::run(chuck_ui::Options { model: Some(model), folder: Some(folder), shot: Some((home.join("end.png"), 100_000)), width: 1000, height: 800, back: Some(back.clone()), ..Default::default() });
        let (seen, again) = (seen.take(), again.take());
        let mut say = |what: String| bad.push(format!("round {seed}: {what}"));
        for (ask, said) in answers.lock().unwrap().iter().filter(|_| !rude) {
            let from = seen.iter().position(|p| yours(p) && p.contains(&format!("job number {ask}")));
            let there = from.is_some_and(|f| seen[f + 1..].iter().take_while(|p| !yours(p)).any(|p| p.contains(said.as_str())));
            if !there {
                say(format!("the answer to {ask} isn't there: «{said}»"));
            }
        }
        if seen != again {
            let at = seen.iter().zip(&again).position(|(a, b)| a != b).unwrap_or(seen.len().min(again.len()));
            say(format!("part {at} was\n      {:?}\n    and is\n      {:?}", seen.get(at), again.get(at)));
        }
        if std::env::var_os("CHUCK_SAME_TELL").is_some() {
            eprintln!("BEFORE {seen:#?}\nAFTER {again:#?}");
            let _ = std::fs::copy(&back, std::env::temp_dir().join("chuck-same.json"));
        }
    }
    let _ = std::fs::remove_dir_all(&home);
    let wrong = wrong.lock().unwrap();
    assert!(bad.is_empty() && wrong.is_empty(), "{} are not the same:\n{}\n{}", bad.len(), bad.join("\n"), wrong.join("\n"));
    println!("same: ok, {rounds} conversations of {ASKS} jobs each");
}
