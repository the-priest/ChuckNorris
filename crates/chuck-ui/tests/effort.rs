//! How hard it thinks, chosen in every way there is: at the button, with the keys, with the mouse, with a command and in
//! Settings. Whatever was used, all of them say the same afterwards, and it is what the next job goes by. So is his
//! character, which is switched on beside it. Needs a display (`xvfb-run`).

mod hands;

use adw::prelude::*;
use chuck_model::Scripted;
use chuck_runtime::setup::{self, Thinking};
use gtk::{gdk, glib};
use hands::{complaints, on_screen, press, root, words};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const NONE: gdk::ModifierType = gdk::ModifierType::empty();

fn with(class: &str) -> Vec<gtk::Widget> {
    on_screen().map(|(_, on)| on.into_iter().filter(|w| w.has_css_class(class)).collect()).unwrap_or_default()
}

fn chip() -> gtk::MenuButton {
    with("chip-btn").into_iter().filter_map(|w| w.downcast::<gtk::MenuButton>().ok())
        .find(|b| b.tooltip_text().is_some_and(|t| t.starts_with("How hard it thinks"))).expect("the button is there")
}

/// The choices that can be seen, and which one is on.
fn picks() -> Vec<gtk::ToggleButton> {
    with("pick-one").into_iter().filter_map(|w| w.downcast().ok()).collect()
}

fn on() -> String {
    let on: Vec<String> = picks().iter().filter(|p| p.is_active()).map(|p| words(p.upcast_ref())).collect();
    assert!(on.len() < 2, "two at once: {on:?}");
    on.concat()
}

/// Has the keyboard arrived in the open menu? (With no window manager it is away for a moment now and then.)
fn at_keys() -> bool {
    picks().iter().any(|p| p.has_focus())
}

/// A key where the keyboard is, in the open menu.
fn key(k: gdk::Key) {
    let p = picks().into_iter().find(|p| p.has_focus()).expect("the keyboard is at one of them");
    let all = std::iter::successors(p.parent(), |w| w.parent()).find(|w| w.css_name() == "pick").unwrap();
    press(&all, k, NONE);
}

fn kept() -> Thinking {
    setup::thinking(&chuck_store::Settings::load())
}

/// The button, the settings and what is marked (if a menu or Settings shows it) agree.
fn all_say(name: &str) -> bool {
    kept().name() == name && words(chip().upcast_ref()).contains(name) && (picks().is_empty() || on().contains(name))
}

fn say(what: &str) {
    let input = with("input").into_iter().chain(on_screen().unwrap().1).find_map(|w| w.downcast::<gtk::TextView>().ok()).unwrap();
    input.buffer().set_text(what);
    press(input.upcast_ref(), gdk::Key::Return, NONE);
}

/// The switch for his conservative character.
fn right() -> Option<adw::SwitchRow> {
    on_screen()?.1.into_iter().filter_map(|w| w.downcast::<adw::SwitchRow>().ok()).find(|r| r.title() == "Conservative")
}

fn dialog() -> Option<adw::Dialog> {
    root().and_downcast::<adw::ApplicationWindow>().and_then(|w| w.visible_dialog())
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-effort-{}", std::process::id()));
    std::fs::create_dir_all(home.join(".config/chucknorris")).unwrap();
    std::fs::write(home.join(".config/chucknorris/settings.json"), r#"{"tts": false}"#).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    let now = Arc::new(Mutex::new("the start".to_string()));
    let wrong = complaints(&now);
    let done = Rc::new(Cell::new(false));
    let (mut step, mut waited, d2, n2) = (0, 0, done.clone(), now.clone());
    let mut left: Vec<&str> = setup::LEVELS.iter().map(|l| l.1).collect();
    glib::timeout_add_local(Duration::from_millis(60), move || {
        if root().is_none() || with("chip-btn").is_empty() {
            return glib::ControlFlow::Continue;
        }
        waited += 1;
        assert!(waited < 200, "step {step} never came: kept {:?}, the button says {:?}, marked {:?}, dialog {:?}", kept(), words(chip().upcast_ref()), on(), dialog().map(|d| d.title()));
        *n2.lock().unwrap() = format!("step {step}");
        let go = match step {
            0 => all_say("Auto") && { chip().popup(); true },
            // with the keys, and no further than it goes
            1 => at_keys() && all_say("Auto") && { assert_eq!(picks().len(), 6); key(gdk::Key::Left); key(gdk::Key::Right); true },
            2 => at_keys() && all_say("Off") && { key(gdk::Key::End); key(gdk::Key::Right); true },
            3 => at_keys() && all_say("Max") && { key(gdk::Key::Left); true },
            4 => at_keys() && all_say("High") && { key(gdk::Key::Home); true },
            // with the mouse, each of them, much faster than it moves
            5 => all_say("Auto") && {
                for p in picks() {
                    p.emit_clicked();
                }
                true
            },
            6 => all_say("Max") && match left.pop() {
                Some(l) => {
                    picks().into_iter().find(|p| words(p.upcast_ref()).contains(l)).unwrap().emit_clicked();
                    assert!(on().contains(l), "{l}: {}", on());
                    picks().last().unwrap().emit_clicked();
                    false
                }
                None => { chip().popdown(); true }
            },
            // in words, as people say it
            7 => picks().is_empty() && { say("/effort mid"); true },
            8 => all_say("Medium") && { say("/effort loud"); true },
            9 => on_screen().unwrap().1.iter().any(|w| words(w).contains("There is no effort called")) && all_say("Medium") && { say("/effort"); true },
            10 => !picks().is_empty() && all_say("Medium") && { chip().popdown(); true },
            // in Settings, and the button says so
            11 => picks().is_empty() && { press(root().unwrap().upcast_ref(), gdk::Key::comma, gdk::ModifierType::CONTROL_MASK); true },
            12 => dialog().is_some() && picks().len() == 6 && all_say("Medium") && right().is_some_and(|r| { assert!(!r.is_active(), "it is off until somebody wants it"); r.set_active(true); true }) && { picks()[4].emit_clicked(); true },
            // (Settings keeps what was chosen in it when it is closed)
            13 => on().contains("High") && { dialog().unwrap().close(); true },
            // and it is what the next job goes by
            14 => dialog().is_none() && all_say("High") && {
                let s = chuck_store::Settings::load();
                assert_eq!(s.map.get("reasoning_budget").and_then(|v| v.as_u64()), Some(16384));
                assert!(setup::conservative(&s), "it is kept");
                say("what is 2 + 2?");
                true
            },
            15 => on_screen().unwrap().1.iter().any(|w| words(w).contains("Four, as ever")),
            _ => { d2.set(true); hands::close(&hands::root().unwrap()); return glib::ControlFlow::Break; }
        };
        if go {
            (step, waited) = (step + 1, 0);
        }
        glib::ControlFlow::Continue
    });
    let model = Arc::new(Scripted::new().respond(|_| "Four, as ever.".into()));
    chuck_ui::run(chuck_ui::Options { model: Some(model.clone()), folder: Some(home.clone()), shot: Some((home.join("end.png"), 100_000)), width: 1300, height: 800, ..Default::default() });
    assert!(done.get(), "it closed by itself at {}", now.lock().unwrap());
    // (the job itself asked for no less)
    assert!(model.seen.lock().unwrap().iter().any(|r| r.reasoning.budget == 16_384), "it thought as hard as it was told to");
    assert!(model.seen.lock().unwrap().iter().any(|r| r.messages[0]["content"].as_str().is_some_and(|t| t.contains("You are a conservative"))), "it is told who it is");
    let wrong = wrong.lock().unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let _ = std::fs::remove_dir_all(&home);
    println!("every way to say how hard it thinks says the same");
}
