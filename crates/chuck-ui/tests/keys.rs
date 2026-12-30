//! Chuck without a mouse: every key it says it has does what it says, wherever the keyboard is, and none of them does
//! it over an open dialog. A conversation is found, opened and left with the keys alone. Needs a display (`xvfb-run`).

mod hands;

use adw::prelude::*;
use chuck_model::Scripted;
use gtk::{gdk, glib};
use hands::{complaints, on_screen, press, root, words};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const CTRL: gdk::ModifierType = gdk::ModifierType::CONTROL_MASK;
const ALT: gdk::ModifierType = gdk::ModifierType::ALT_MASK;
const NONE: gdk::ModifierType = gdk::ModifierType::empty();

fn on() -> Vec<gtk::Widget> {
    // (a side that is put away is still there, beside the window)
    let seen = |win: &gtk::Window, w: &gtk::Widget| w.compute_bounds(win).is_some_and(|b| b.x() + b.width() > 0.0 && b.x() < win.width() as f32);
    on_screen().map(|(win, mut on)| { on.retain(|w| seen(&win, w)); on }).unwrap_or_default()
}

fn says(what: &str) -> bool {
    on().iter().filter_map(|w| w.downcast_ref::<gtk::Label>()).any(|l| l.text().contains(what))
}

/// Pressed as if the keyboard were nowhere in particular.
fn key(k: gdk::Key, m: gdk::ModifierType) {
    press(root().unwrap().upcast_ref(), k, m);
}

fn field() -> Option<gtk::SearchEntry> {
    on().into_iter().find(|w| w.has_css_class("search") && w.ancestor(gtk::Box::static_type()).is_some_and(|b| b.has_css_class("chats"))).and_downcast()
}

fn typing_in(w: &impl IsA<gtk::Widget>) -> bool {
    gtk::prelude::GtkWindowExt::focus(&root().unwrap()).is_some_and(|f| &f == w.upcast_ref::<gtk::Widget>() || f.is_ancestor(w))
}

fn in_the_box() -> bool {
    gtk::prelude::GtkWindowExt::focus(&root().unwrap()).is_some_and(|f| f.is::<gtk::TextView>())
}

/// The conversation that is open, by the list.
fn open() -> Option<String> {
    on().iter().find(|w| w.has_css_class("chat-current")).map(words)
}

fn dialog() -> Option<adw::Dialog> {
    root().and_downcast::<adw::ApplicationWindow>().and_then(|w| w.visible_dialog())
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-keys-{}", std::process::id()));
    let chats = home.join(".local/share/chucknorris/fleet-chats");
    std::fs::create_dir_all(&chats).unwrap();
    std::fs::create_dir_all(home.join(".config/chucknorris")).unwrap();
    std::fs::write(home.join(".config/chucknorris/settings.json"), r#"{"tts": false}"#).unwrap();
    // three earlier ones, the newest first in the list
    for (n, what) in ["the bread recipe", "the broken printer", "the holiday photos"].iter().enumerate() {
        let f = chats.join(format!("000000000000000{n}.json"));
        std::fs::write(&f, format!(r#"{{"folder":"","history":[],"entries":[{{"k":"user","text":"{what}"}}]}}"#)).unwrap();
        std::fs::File::options().write(true).open(&f).unwrap().set_modified(std::time::SystemTime::now() - Duration::from_secs(60 * (n as u64 + 1))).unwrap();
    }
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    let now = Arc::new(Mutex::new("the start".to_string()));
    let wrong = complaints(&now);
    let done = Rc::new(Cell::new(false));
    let (mut step, mut waited, d2, n2) = (0, 0, done.clone(), now.clone());
    glib::timeout_add_local(Duration::from_millis(80), move || {
        if root().is_none() {
            return glib::ControlFlow::Continue;
        }
        waited += 1;
        assert!(waited < 250, "step {step} never came: open {:?}, dialog {:?}, focus {:?}", open(), dialog().map(|d| d.title()), root().and_then(|r| gtk::prelude::GtkWindowExt::focus(&r)));
        *n2.lock().unwrap() = format!("step {step}");
        let is_open = |what: &str| open().is_some_and(|o| o.contains(what));
        let go = match step {
            // down the list and up again, and no further than it goes
            0 => says("The bread recipe") && in_the_box() && open().is_none() && {
                key(gdk::Key::Up, ALT); // (nothing is above a new one)
                key(gdk::Key::Down, ALT);
                true
            },
            1 => is_open("The bread recipe") && { key(gdk::Key::Down, ALT); true },
            2 => is_open("The broken printer") && { key(gdk::Key::Down, ALT); true },
            3 => is_open("The holiday photos") && { key(gdk::Key::Down, ALT); true },
            4 => is_open("The holiday photos") && { key(gdk::Key::Up, ALT); true },
            // a new one
            5 => is_open("The broken printer") && { key(gdk::Key::n, CTRL); true },
            // found: a word of it, and Enter
            6 => open().is_none() && { key(gdk::Key::f, CTRL); true },
            7 => field().is_some_and(|f| typing_in(&f)) && { field().unwrap().set_text("holi"); true },
            8 => !says("The bread recipe") && says("The holiday photos") && { field().unwrap().emit_activate(); true },
            9 => is_open("The holiday photos") && in_the_box() && says("The bread recipe") && field().is_some_and(|f| f.text().is_empty()) && {
                // Esc leaves it, and what was looked for with it; the arrow goes into the list
                key(gdk::Key::f, CTRL);
                field().unwrap().set_text("printer");
                true
            },
            10 => !says("The bread recipe") && { field().unwrap().emit_by_name::<()>("stop-search", &[]); true },
            11 => says("The bread recipe") && in_the_box() && { key(gdk::Key::f, CTRL); press(field().unwrap().upcast_ref(), gdk::Key::Down, NONE); true },
            12 => {
                let at = gtk::prelude::GtkWindowExt::focus(&root().unwrap()).unwrap();
                assert!(at.has_css_class("chat-open") && words(&at).contains("The bread recipe"), "{}", words(&at));
                // the sides go and come; looking for something brings the left one back
                key(gdk::Key::F9, NONE);
                true
            }
            13 => field().is_none() && in_the_box() && { key(gdk::Key::f, CTRL); true },
            14 => field().is_some_and(|f| typing_in(&f)) && { key(gdk::Key::F9, NONE); true },
            15 => field().is_none() && !says("Spending") && { key(gdk::Key::F9, NONE); key(gdk::Key::F9, gdk::ModifierType::SHIFT_MASK); true },
            16 => field().is_some() && says("Spending") && { key(gdk::Key::F9, gdk::ModifierType::SHIFT_MASK); true },
            // what opens over it, and closes
            17 => !says("Spending") && { key(gdk::Key::comma, CTRL); true },
            18 => dialog().is_some() && says("Who thinks") && { dialog().unwrap().close(); true },
            19 => dialog().is_none() && {
                // (planned first, or not)
                key(gdk::Key::p, ALT);
                assert!(says("Chuck plans it first"));
                key(gdk::Key::p, ALT);
                assert!(!says("Chuck plans it first"));
                key(gdk::Key::F1, NONE);
                true
            },
            20 => dialog().is_some_and(|d| d.title() == "Commands and keys") && on().iter().any(|w| w.has_css_class("key")) && {
                // whatever stands on that page as a key is one this test presses, or one of the box's own
                let keys: Vec<String> = on().iter().filter(|w| w.has_css_class("key")).filter_map(|w| w.downcast_ref::<gtk::Label>()).map(|l| l.text().to_string()).collect();
                let known = ["Ctrl+K", "Ctrl+N", "Ctrl+F", "Alt+↑", "Alt+↓", "Alt+P", "Ctrl+M", "Ctrl+T", "Enter", "Shift+Enter", "↑", "@", "Ctrl+V", "Ctrl +", "Ctrl −", "Ctrl 0", "Esc", "F9", "Shift+F9", "Ctrl+,", "F1", "Ctrl+Q"]
                    // (as a Mac's keyboard has them)
                    .map(|k| if cfg!(target_os = "macos") { ["Ctrl+", "Ctrl ", "Alt+", "Shift+"].iter().zip(["⌘", "⌘", "⌥", "⇧"]).fold(k.to_string(), |k, (a, b)| k.replacen(a, b, 1)) } else { k.to_string() });
                assert_eq!(keys.iter().filter(|k| !known.contains(k)).count() + known.iter().filter(|k| !keys.iter().any(|x| x == *k)).count(), 0, "{keys:?}");
                dialog().unwrap().close();
                true
            },
            21 => dialog().is_none() && { key(gdk::Key::k, CTRL); true },
            22 => dialog().is_some_and(|d| d.title() == "Commands")
                // (the earlier conversations are found there too)
                && on().iter().filter(|w| w.is::<gtk::ListBoxRow>()).map(words).any(|w| w.contains("The bread recipe")) && {
                // each command has a picture of its own, and the keys it names are real ones
                let bare: Vec<String> = on().iter().filter(|w| w.is::<gtk::ListBoxRow>()).map(words).filter(|w| w.contains("(chuck-right)")).collect();
                assert!(bare.is_empty(), "no picture for {bare:?}");
                // (Esc right away: nothing that works is stopped)
                key(gdk::Key::Escape, NONE);
                true
            },
            // and out: with that key as with the button
            23 => dialog().is_none() && {
                d2.set(true);
                key(gdk::Key::q, CTRL);
                return glib::ControlFlow::Break;
            },
            _ => unreachable!(),
        };
        if go {
            (step, waited) = (step + 1, 0);
        }
        glib::ControlFlow::Continue
    });
    chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(Scripted::new())), folder: Some(home.clone()), shot: Some((home.join("end.png"), 100_000)), width: 1300, height: 800, ..Default::default() });
    assert!(done.get(), "it was not gone through to the end");
    assert!(!home.join("end.png").exists(), "it closed by the key");
    let wrong = wrong.lock().unwrap();
    assert!(wrong.is_empty(), "{wrong:#?}");
    let _ = std::fs::remove_dir_all(&home);
    println!("every key does what it says");
}
