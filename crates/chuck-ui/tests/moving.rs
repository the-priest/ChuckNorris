//! What moves gets there. The box you type in goes from the middle to the foot and back, one conversation gives way to
//! the next, the marks in the lists follow, the colours melt: however fast one is asked for after the other, in the
//! middle of it, or with the desktop's animations switched off, nothing is left half way, and where things are is right
//! at once for whoever clicks meanwhile. Needs a display (`xvfb-run`).

mod hands;

use adw::prelude::*;
use chuck_model::Scripted;
use gtk::{gdk, glib};
use hands::{all, complaints, press, root, words};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const CTRL: gdk::ModifierType = gdk::ModifierType::CONTROL_MASK;
const ALT: gdk::ModifierType = gdk::ModifierType::ALT_MASK;

/// Everything in the window, seen or not.
fn everything() -> Vec<gtk::Widget> {
    let mut out = Vec::new();
    all(root().unwrap().upcast_ref(), &mut out);
    out
}

fn of(kind: &str) -> Vec<gtk::Widget> {
    everything().into_iter().filter(|w| w.type_().name() == kind).collect()
}

/// How far anything is from its place, and how much of an old look is still there.
fn on_the_way() -> f64 {
    of("ChuckSoft").iter().map(|w| w.property::<f64>("off").abs() + w.property::<f64>("old")).sum()
}

fn with(class: &str) -> Option<gtk::Widget> {
    everything().into_iter().find(|w| w.has_css_class(class) && w.is_mapped())
}

fn top(w: &gtk::Widget) -> f64 {
    w.compute_point(&root().unwrap(), &gtk::graphene::Point::zero()).map_or(-1.0, |p| p.y() as f64)
}

fn key(k: gdk::Key, m: gdk::ModifierType) {
    press(root().unwrap().upcast_ref(), k, m);
}

/// How much of the conversation is further down.
fn below() -> f64 {
    let a = with("chat-scroll").and_downcast::<gtk::ScrolledWindow>().unwrap().vadjustment();
    a.upper() - a.page_size() - a.value()
}

fn button(says: &str) -> Option<gtk::Button> {
    everything().into_iter().filter_map(|w| w.downcast::<gtk::Button>().ok()).find(|b| b.label().is_some_and(|l| l.contains(says)))
}

/// One that is there, seen or not.
fn with_class(class: &str) -> Option<gtk::Widget> {
    fn inside(w: gtk::Widget, class: &str) -> Option<gtk::Widget> {
        if w.has_css_class(class) {
            return Some(w);
        }
        std::iter::successors(w.first_child(), |c| c.next_sibling()).find_map(|c| inside(c, class))
    }
    inside(root()?.upcast(), class)
}

/// Is the mark behind the conversation that is open (or gone, when none of the list is)?
fn mark_is_right() -> bool {
    let row = with("chat-current");
    let Some(m) = of("ChuckMarked").into_iter().find(|m| m.is_mapped() && row.as_ref().is_none_or(|r| r.is_ancestor(m))) else { return row.is_none() };
    let seen = m.property::<f64>("seen");
    match row.and_then(|r| r.compute_bounds(&m)) {
        Some(b) => seen == 1.0 && (m.property::<f64>("top") - b.y() as f64).abs() < 0.6 && (m.property::<f64>("end") - (b.y() + b.height()) as f64).abs() < 0.6,
        None => seen == 0.0,
    }
}

fn say(text: &str) {
    let b = everything().into_iter().find(|w| w.is::<gtk::TextView>() && w.is_mapped()).and_downcast::<gtk::TextView>().unwrap();
    b.buffer().set_text(text);
    press(b.upcast_ref(), gdk::Key::Return, gdk::ModifierType::empty());
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-moving-{}", std::process::id()));
    let chats = home.join(".local/share/chucknorris/fleet-chats");
    std::fs::create_dir_all(&chats).unwrap();
    std::fs::create_dir_all(home.join(".config/chucknorris")).unwrap();
    std::fs::write(home.join(".config/chucknorris/settings.json"), r#"{"tts": false}"#).unwrap();
    for (n, what) in ["the bread recipe", "the broken printer", "the holiday photos", "the garden"].iter().enumerate() {
        let f = chats.join(format!("000000000000000{n}.json"));
        // (the last is a long one)
        let more: String = (0..if n == 3 { 300 } else { 0 }).map(|i| format!(r#",{{"k":"{}","text":"part {i}"}}"#, ["lead", "user"][i % 2])).collect();
        std::fs::write(&f, format!(r#"{{"folder":"","history":[],"entries":[{{"k":"user","text":"{what}"}}{more}]}}"#)).unwrap();
        std::fs::File::options().write(true).open(&f).unwrap().set_modified(std::time::SystemTime::now() - Duration::from_secs(60 * (n as u64 + 1))).unwrap();
    }
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    let now = Arc::new(Mutex::new("the start".to_string()));
    let wrong = complaints(&now);
    let done = Rc::new(Cell::new(false));
    let (mut step, mut since, d2, n2) = (0, Instant::now(), done.clone(), now.clone());
    // where the box stood on the first screen, and the furthest anything was seen from its place
    let (first, far) = (Cell::new(0.0), Rc::new(RefCell::new(0.0f64)));
    let (looks, jumped) = (Cell::new(false), Rc::new(Cell::new(None::<Instant>)));
    glib::timeout_add_local(Duration::from_millis(8), move || {
        if root().is_none_or(|r| r.width() == 0) {
            since = Instant::now();
            return glib::ControlFlow::Continue;
        }
        let way = on_the_way();
        // (in every single picture, however few a slow computer has)
        if !looks.replace(true) {
            let far = far.clone();
            root().unwrap().frame_clock().unwrap().connect_after_paint(move |_| {
                let now = root().map_or(0.0, |_| on_the_way());
                let mut f = far.borrow_mut();
                *f = f.max(now);
            });
        }
        let t = since.elapsed();
        assert!(t < Duration::from_secs(25), "step {step} never came: {way} on the way, at most {}, mark {}, box at {:?} (first {}), at work {}, it says {:?}", far.borrow(), mark_is_right(), with("composer").map(|c| top(&c)), first.get(),
            with("stopbtn").is_some(), everything().iter().filter_map(|w| w.downcast_ref::<gtk::Label>()).filter(|l| l.is_mapped()).map(|l| l.text()).collect::<Vec<_>>());
        *n2.lock().unwrap() = format!("step {step}");
        let quiet = way == 0.0 && mark_is_right() && with("composer").is_some();
        let at = || with("composer").map_or(-1.0, |c| top(&c));
        let far_and_back = |least: f64| quiet && *far.borrow() >= least && { far.replace(0.0); true };
        let animations = |on: bool| gtk::Settings::default().unwrap().set_gtk_enable_animations(on);
        let go = match step {
            // (the first screen has risen, and is itself again)
            0 => quiet && t > Duration::from_millis(1700) && everything().iter().all(|w| !w.css_classes().iter().any(|c| c.starts_with("rise-"))) && {
                first.set(at());
                far.replace(0.0);
                say("hello");
                true
            },
            // it is at the foot at once for whoever clicks: only what is painted comes after
            1 => at() > first.get() + 100.0 && with("stopbtn").is_none() && far_and_back(100.0) && { key(gdk::Key::n, CTRL); true },
            2 => (at() - first.get()).abs() < 30.0 && far_and_back(100.0) && { key(gdk::Key::Down, ALT); true },
            // from one to the next before the last has come, up and down
            3 => { key(gdk::Key::Down, ALT); true },
            4 => { key(gdk::Key::Down, ALT); key(gdk::Key::Up, ALT); true },
            5 => { key(gdk::Key::n, CTRL); true },
            6 => t > Duration::from_millis(60) && { key(gdk::Key::Down, ALT); true },
            7 => t > Duration::from_millis(60) && { key(gdk::Key::n, CTRL); true },
            8 => (at() - first.get()).abs() < 30.0 && far_and_back(1.0) && { key(gdk::Key::Down, ALT); true },
            // the side is put away and comes back in the middle of it
            9 => { key(gdk::Key::F9, gdk::ModifierType::empty()); key(gdk::Key::Down, ALT); true },
            10 => t > Duration::from_millis(400) && { key(gdk::Key::F9, gdk::ModifierType::empty()); true },
            11 => with("chat-current").is_some() && far_and_back(0.0) && t > Duration::from_millis(500) && { key(gdk::Key::comma, CTRL); true },
            // the colours, one after the other faster than they melt
            12 => t > Duration::from_millis(700) && with("set-pages").is_some() && {
                let list = everything().into_iter().find(|w| w.has_css_class("set-pages")).and_downcast::<gtk::ListBox>().unwrap();
                list.select_row(list.row_at_index(7).as_ref());
                true
            },
            13 => t > Duration::from_millis(400) && with("look-pick").is_some() && {
                for w in everything().into_iter().filter(|w| w.has_css_class("look-pick") || w.has_css_class("look-swatch")) {
                    w.downcast_ref::<gtk::ToggleButton>().unwrap().set_active(true);
                }
                assert!(on_the_way() >= 1.0, "it melts");
                true
            },
            14 => t > Duration::from_millis(100) && { root().and_downcast::<adw::ApplicationWindow>().unwrap().visible_dialog().unwrap().close(); true },
            15 => t > Duration::from_millis(600) && far_and_back(1.0) && {
                // switched off, everything is there in the very next picture
                animations(false);
                key(gdk::Key::n, CTRL);
                true
            },
            16 => { assert_eq!(way, 0.0, "nothing moves when nothing is to"); t > Duration::from_millis(200) && (at() - first.get()).abs() < 30.0 && mark_is_right() && { say("and this"); true } },
            17 => { assert_eq!(way, 0.0, "nothing moves when nothing is to"); at() > first.get() + 100.0 && mark_is_right() && with("chat-current").is_some() && { key(gdk::Key::Down, ALT); true } },
            18 => {
                assert_eq!(way, 0.0, "nothing moves when nothing is to");
                t > Duration::from_millis(200) && mark_is_right() && {
                    everything().into_iter().find(|w| w.has_css_class("chat-open") && words(w).contains("the garden")).and_downcast::<gtk::Button>().unwrap().emit_clicked();
                    true
                }
            }
            // "show earlier" and "to the end" in one go: the end is what one wants last
            19 => button("earlier").is_some() && below() < 1.0 && {
                let b = button("earlier").unwrap();
                b.emit_clicked();
                let jumped = jumped.clone();
                // (as soon as it is done, mostly before any of it is painted)
                glib::idle_add_local(move || {
                    if b.parent().is_some() {
                        return glib::ControlFlow::Continue;
                    }
                    with_class("jump-btn").and_downcast::<gtk::Button>().unwrap().emit_clicked();
                    jumped.set(Some(Instant::now()));
                    glib::ControlFlow::Break
                });
                true
            },
            20 => jumped.get().is_some_and(|j| j.elapsed() > Duration::from_millis(300)) && everything().iter().filter_map(|w| w.downcast_ref::<gtk::Label>()).any(|l| l.text() == "part 1") && {
                assert!(below() < 1.0, "it stands {} px above the end", below());
                true
            },
            _ => {
                d2.set(true);
                hands::close(&hands::root().unwrap());
                return glib::ControlFlow::Break;
            }
        };
        if go {
            step += 1;
            since = Instant::now();
        }
        glib::ControlFlow::Continue
    });
    let model = Scripted::new().respond(|_| "Hello.".into());
    let code = chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(model)), folder: Some(home.clone()), width: 1200, height: 800, ..Default::default() });
    assert_eq!(code, 0);
    assert!(done.get(), "it ended at {}", now.lock().unwrap());
    let wrong = wrong.lock().unwrap();
    assert!(wrong.is_empty(), "complaints: {wrong:#?}");
    let _ = std::fs::remove_dir_all(home);
    println!("what moves gets there: ok");
}
