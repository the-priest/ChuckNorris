//! Chuck asks something in the middle of a long conversation: for a choice, a key, a yes. The view stays where it
//! is, in every single picture: at the end, or where you are reading. Needs a display (`xvfb-run`).

mod hands;

use adw::prelude::*;
use chuck_model::{ChatModel, ChatRequest, ModelError, Outcome, Sink};
use gtk::glib;
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// Asks one thing after the other, twice over: once while you follow the end, once while you read further up.
struct Asks(AtomicUsize);
/// The conversation was looked at: now it may ask.
static READY: AtomicBool = AtomicBool::new(false);
impl ChatModel for Asks {
    fn chat(&self, _: &ChatRequest, sink: &mut dyn Sink) -> Result<Outcome, ModelError> {
        // (what it says before it asks comes in pieces, as from a real one)
        let n = self.0.fetch_add(1, Ordering::SeqCst);
        while !READY.load(Ordering::SeqCst) && !sink.should_stop() {
            std::thread::sleep(Duration::from_millis(20));
        }
        let said = match n % 3 {
            0 => format!("Some words before question {n}.\n```ask\nWhich colour for {n}?\n- Red (recommended) :: it is loud, and there is a reason for that which takes a line or two to tell, so the card is tall\n- Blue :: it is calm\n- Green :: it grows\n- Grey :: it is there\n```"),
            1 => format!("It goes online now.\n```secret SITE_KEY_{n}\nto put it online\n```"),
            _ if n < 6 => "And the last step.\n```bash\ngit push --force origin main\n```".to_string(),
            _ => "All of it is said.".to_string(),
        };
        for piece in said.as_bytes().chunks(9) {
            if sink.should_stop() {
                return Err(ModelError::Stopped);
            }
            sink.delta(&String::from_utf8_lossy(piece));
            std::thread::sleep(Duration::from_millis(4));
        }
        Ok(Outcome { text: said, ..Default::default() })
    }
}

fn find(w: &gtk::Widget, is: &dyn Fn(&gtk::Widget) -> bool) -> Option<gtk::Widget> {
    if is(w) {
        return Some(w.clone());
    }
    std::iter::successors(w.first_child(), |c| c.next_sibling()).find_map(|c| find(&c, is))
}

fn all(w: &gtk::Widget, is: &dyn Fn(&gtk::Widget) -> bool, out: &mut Vec<gtk::Widget>) {
    if is(w) {
        out.push(w.clone());
    }
    std::iter::successors(w.first_child(), |c| c.next_sibling()).for_each(|c| all(&c, is, out));
}

/// What was painted: how far down the view was, and how much was below it.
type Frames = Rc<RefCell<Vec<(f64, f64)>>>;

#[derive(Default)]
struct Walk {
    step: usize,
    here: u32,
    at: f64,
    frames: Frames,
}

impl Walk {
    fn look(&mut self, win: &adw::ApplicationWindow) -> bool {
        let root: &gtk::Widget = win.upcast_ref();
        let chat = find(root, &|w| w.has_css_class("chat-scroll")).and_downcast::<gtk::ScrolledWindow>().unwrap();
        let bar = chat.vadjustment();
        let below = bar.upper() - bar.page_size() - bar.value();
        // the card that waits: its foot has something to press
        let open = |class: &str, words: &str| {
            let mut cards = vec![];
            all(chat.upcast_ref(), &|w| w.has_css_class(class), &mut cards);
            cards.into_iter().find(|c| find(c, &|w| w.downcast_ref::<gtk::Label>().is_some_and(|l| l.text().contains(words))).is_some()
                && find(c, &|w| w.has_css_class("answered")).is_none())
        };
        let press = |card: &gtk::Widget, words: &str| find(card, &|w| w.is::<gtk::Button>() && w.is_sensitive() && find(w, &|l| l.downcast_ref::<gtk::Label>()
            .is_some_and(|l| l.text() == words)).is_some()).and_downcast::<gtk::Button>().unwrap_or_else(|| panic!("no {words} to press")).emit_clicked();
        let focus_in = |w: &gtk::Widget| gtk::prelude::RootExt::focus(win).is_some_and(|f| f == *w || f.is_ancestor(w));
        let input = find(root, &|w| w.is::<gtk::TextView>() && w.is_mapped()).expect("the message box");
        let frames = |clear: bool| if clear { self.frames.take() } else { self.frames.borrow().clone() };
        let end = |what: &str| {
            let odd: Vec<_> = frames(true).into_iter().filter(|f| f.1 > 1.5).collect();
            assert!(odd.is_empty(), "{what}: the end was out of sight in {} pictures: (at, below) {:?}", odd.len(), &odd[..odd.len().min(6)]);
        };
        let still = |what: &str, at: f64| {
            let odd: Vec<_> = frames(true).into_iter().filter(|f| (f.0 - at).abs() > 0.5).collect();
            assert!(odd.is_empty(), "{what}: it moved from {at} in {} pictures: (at, below) {:?}", odd.len(), &odd[..odd.len().min(6)]);
        };
        let jump = || find(root, &|w| w.has_css_class("jump-btn")).and_downcast::<gtk::Button>().filter(|b| b.is_visible()).and_then(|b| b.label()).unwrap_or_default();
        self.here += 1;
        let on = match self.step {
            // it follows the end. All of a long conversation was looked at before: its oldest parts leave the screen just now
            0 if self.here < 4 || bar.upper() < 20_000.0 => {
                if let Some(b) = find(root, &|w| w.downcast_ref::<gtk::Button>().is_some_and(|b| b.label().is_some_and(|l| l == "Show 320 earlier"))).filter(|_| self.here > 2) {
                    b.downcast_ref::<gtk::Button>().unwrap().emit_clicked();
                    let (chat, jump) = (chat.clone(), find(root, &|w| w.has_css_class("jump-btn")).unwrap());
                    let since = std::time::Instant::now();
                    glib::timeout_add_local(Duration::from_millis(100), move || {
                        let a = chat.vadjustment();
                        if a.upper() < 20_000.0 || since.elapsed() < Duration::from_millis(1500) {
                            return glib::ControlFlow::Continue;
                        }
                        assert!(a.value() > 5000.0);
                        jump.downcast_ref::<gtk::Button>().unwrap().emit_clicked();
                        glib::ControlFlow::Break
                    });
                }
                false
            }
            0 => below < 1.0 && {
                assert!(find(root, &|w| w.downcast_ref::<gtk::Label>().is_some_and(|l| l.text() == "message 2 from you")).is_some(), "all of it is there");
                READY.store(true, Ordering::SeqCst);
                self.frames.take();
                let f = self.frames.clone();
                win.frame_clock().unwrap().connect_after_paint(move |_| f.borrow_mut().push((bar.value(), bar.upper() - bar.page_size() - bar.value())));
                true
            },
            1 => open("ask-card", "Which colour for 0?").filter(|_| self.here > 12).is_some_and(|c| {
                end("a question came");
                assert!(focus_in(&c), "its field has the keyboard");
                press(&c, "Blue");
                true
            }),
            2 => self.here > 6 && {
                end("it was answered");
                assert!(find(root, &|w| w.downcast_ref::<gtk::Label>().is_some_and(|l| l.text() == "message 2 from you")).is_none(), "the oldest left the screen");
                assert!(!find(root, &|w| w.has_css_class("answered")).is_some_and(|w| focus_in(&w)));
                true
            },
            3 => open("ask-card", "SITE_KEY_1").filter(|_| self.here > 12).is_some_and(|c| {
                end("a key was asked for");
                assert!(focus_in(&c), "the field for the key has the keyboard");
                press(&c, "Not now");
                true
            }),
            4 => open("crit-card", "git push").filter(|_| self.here > 12).is_some_and(|c| {
                end("a yes was asked for, and the keyboard was in what went away");
                assert!(focus_in(&input), "after an answer you can type on");
                // now somebody reads further up
                let bar = chat.vadjustment();
                bar.set_value(bar.upper() - bar.page_size() - 1500.0);
                self.at = bar.value();
                press(&c, "No");
                self.frames.take();
                true
            }),
            5 => open("ask-card", "Which colour for 3?").filter(|_| self.here > 12).is_some_and(|c| {
                still("a question came while you read further up", self.at);
                assert!(!focus_in(&c), "what you type now isn't an answer to something you don't see");
                assert_eq!(jump(), "Chuck asks you something", "you're told");
                press(&c, "Red");
                true
            }),
            6 => open("ask-card", "SITE_KEY_4").filter(|_| self.here > 12).is_some_and(|c| {
                still("a key was asked for while you read further up", self.at);
                assert_eq!(jump(), "Chuck asks you something");
                press(&c, "Not now");
                true
            }),
            7 => open("crit-card", "git push").filter(|_| self.here > 12).is_some_and(|_| {
                still("a yes was asked for while you read further up", self.at);
                find(root, &|w| w.has_css_class("jump-btn")).and_downcast::<gtk::Button>().unwrap().emit_clicked();
                self.frames.take();
                true
            }),
            8 => self.here > 3 && {
                assert!(below < 1.0 && jump().is_empty(), "you're there");
                let c = open("crit-card", "git push").unwrap();
                press(&c, "No");
                true
            },
            9 => open("ask-card", "Which colour for 6?").filter(|_| self.here > 8).is_some_and(|c| {
                // a click into a long text that is half out of sight takes the keyboard there, and moves nothing
                bar_to(&chat, 700.0);
                self.at = chat.vadjustment().value();
                self.frames.take();
                let mut long = vec![];
                all(chat.upcast_ref(), &|w| w.is::<gtk::Label>() && w.is_mapped() && w.height() > if cfg!(target_os = "macos") { 500 } else { 900 }, &mut long);
                let l = long.last().expect("a long text").downcast_ref::<gtk::Label>().unwrap().clone();
                assert!(l.grab_focus(), "it takes the keyboard");
                drop(c);
                true
            }),
            10 => self.here > 6 && {
                still("the keyboard went to a long text", self.at);
                press(&open("ask-card", "Which colour for 6?").unwrap(), "Grey");
                true
            },
            11 => self.here > 10 && {
                still("an answer was given from there", self.at);
                true
            },
            _ => return true,
        };
        if on {
            (self.step, self.here) = (self.step + 1, 0);
        }
        if self.here == 300 {
            let mut l = vec![];
            all(chat.upcast_ref(), &|w| w.is::<gtk::Label>() && w.is_mapped(), &mut l);
            let said: Vec<String> = l.iter().rev().take(14).map(|l| format!("{:.70}", l.downcast_ref::<gtk::Label>().unwrap().text())).collect();
            panic!("it hangs at step {}: {below} px below, {said:#?}", self.step);
        }
        false
    }
}

fn bar_to(chat: &gtk::ScrolledWindow, from_the_end: f64) {
    let a = chat.vadjustment();
    a.set_value(a.upper() - a.page_size() - from_the_end);
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-asking-{}", std::process::id()));
    std::fs::create_dir_all(home.join("demo")).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    adw::init().unwrap();
    let long = "A sentence that goes on for a while, so that this becomes a text of many lines. ".repeat(60);
    let entries: Vec<_> = (0..400).map(|i| match i % 2 {
        0 => json!({"k": "user", "text": format!("message {i} from you")}),
        _ => json!({"k": "lead", "text": if i == 399 { long.clone() } else { format!("message {i} from me\n\n- a\n- b\n- c") }, "model": "m"}),
    }).collect();
    let data = home.join(".local/share/chucknorris/fleet-chats");
    std::fs::create_dir_all(&data).unwrap();
    let back = data.join(format!("{}.json", &chuck_store::checkpoint::sha1_hex(home.join("demo").to_string_lossy().as_bytes())[..16]));
    std::fs::write(&back, json!({"folder": home.join("demo"), "history": [], "entries": entries}).to_string()).unwrap();
    let done = Rc::new(Cell::new(false));
    let (d2, mut walk) = (done.clone(), Walk::default());
    glib::timeout_add_local(Duration::from_millis(50), move || {
        let win = gtk::Window::list_toplevels().into_iter().filter_map(|w| w.downcast::<adw::ApplicationWindow>().ok()).find(|w| w.is_visible());
        let Some(win) = win else { return glib::ControlFlow::Continue };
        if !walk.look(&win) {
            return glib::ControlFlow::Continue;
        }
        d2.set(true);
        hands::close(win.upcast_ref());
        glib::ControlFlow::Break
    });
    chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(Asks(AtomicUsize::new(0)))), folder: Some(home.join("demo")), send: Some("paint it".into()),
                                      shot: Some((home.join("end.png"), 120_000)), width: 1100, height: 760, back: Some(back), ..Default::default() });
    assert!(done.get(), "it was looked at");
    let _ = std::fs::remove_dir_all(home);
    println!("asking: ok");
}
