//! `/bench` in the window: each small job is told as it ends, the card says how many came out right and why the others
//! didn't, a second one waits for the first, one can be stopped, and a message can be sent while it goes on. Needs a
//! display (`xvfb-run`).

mod hands;

use adw::prelude::*;
use chuck_model::Scripted;
use gtk::{gdk, glib};
use hands::{complaints, on_screen, press, root, words};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn shown() -> String {
    on_screen().map(|(_, on)| on.iter().filter(|w| w.is_mapped()).filter_map(|w| w.downcast_ref::<gtk::Label>()).map(|l| l.text().to_string()).collect::<Vec<_>>().join("\n")).unwrap_or_default()
}

fn button(said: &str) -> Option<gtk::Button> {
    on_screen()?.1.into_iter().filter(|w| w.is_mapped()).filter_map(|w| w.downcast::<gtk::Button>().ok()).find(|b| b.label().is_some_and(|l| l == said) || words(b.upcast_ref()).trim() == said)
}

fn say(t: &str) {
    let input = on_screen().unwrap().1.into_iter().find_map(|w| w.downcast::<gtk::TextView>().ok()).unwrap();
    input.buffer().set_text(t);
    press(input.upcast_ref(), gdk::Key::Return, gdk::ModifierType::empty());
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-trying-{}", std::process::id()));
    std::fs::create_dir_all(home.join(".config/chucknorris")).unwrap();
    std::fs::write(home.join(".config/chucknorris/settings.json"), r#"{"tts": false}"#).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    let now = Arc::new(Mutex::new("the start".to_string()));
    let wrong = complaints(&now);
    let done = Rc::new(Cell::new(false));
    // (how long the AI takes for a reply: the second time so long that a stop comes in the middle)
    let takes = Arc::new(AtomicU64::new(150));
    let t2 = takes.clone();
    let (mut step, mut waited, d2, n2, h2) = (0, 0, done.clone(), now.clone(), home.clone());
    let kept = move || std::fs::read_dir(h2.join(".local/share/chucknorris/bench")).map(|d| d.count()).unwrap_or(0);
    glib::timeout_add_local(Duration::from_millis(60), move || {
        if root().is_none() || !on_screen().is_some_and(|(_, on)| on.iter().any(|w| w.has_css_class("chip-btn"))) {
            return glib::ControlFlow::Continue;
        }
        waited += 1;
        let t = shown();
        assert!(waited < 700, "step {step} never came:\n{t}");
        *n2.lock().unwrap() = format!("step {step}");
        let go = match step {
            0 => { say("/bench"); true }
            // (it goes on beside a conversation, and only once)
            1 => t.contains("small jobs") && { say("/bench"); true },
            2 => t.contains("being tried out already") && { say("how are you"); true },
            3 => t.contains("I am well.") && t.contains("came out right") && {
                // this AI finds the colour, and nothing else
                assert!(t.contains("How the AI did") && t.contains("1 of 12 came out right."), "{t}");
                assert!(t.contains("What came out right (1)") && t.contains("There is no longest.sh") && t.contains("Writes a small program"), "{t}");
                assert_eq!(kept(), 1);
                assert!(button("Read what was said").is_some());
                t2.store(2000, SeqCst);
                button("Try again").unwrap().emit_clicked();
                true
            },
            4 => t.matches("small jobs, each").count() >= 2 && { say("/bench stop"); true },
            5 => t.contains("trial stops") && kept() == 2 && t.contains("was stopped") && {
                // (four at once: those that had begun may be told, no other one begins)
                assert_eq!(t.matches("Writes a long file without a gap").count(), 2, "the stop came too late:\n{t}");
                say("/bench stop");
                true
            },
            6 => t.contains("Nothing is being tried out."),
            _ => { d2.set(true); hands::close(&hands::root().unwrap()); return glib::ControlFlow::Break; }
        };
        if go {
            (step, waited) = (step + 1, 0);
        }
        glib::ControlFlow::Continue
    });
    let model = Arc::new(Scripted::new().respond(move |r| {
        let all = r.messages.iter().map(|m| m["content"].to_string()).collect::<String>();
        if all.contains("how are you") {
            return "I am well.".into();
        }
        std::thread::sleep(Duration::from_millis(takes.load(SeqCst)));
        if !all.contains("colour is the front door") { "All done.".into() } else if all.contains("teal") { "Teal.".into() } else { "```read notes.txt\n```".into() }
    }));
    chuck_ui::run(chuck_ui::Options { model: Some(model), folder: Some(home.clone()), shot: Some((home.join("end.png"), 100_000)), width: 1100, height: 1400, ..Default::default() });
    assert!(done.get(), "it closed by itself at {}", now.lock().unwrap());
    let wrong = wrong.lock().unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let _ = std::fs::remove_dir_all(&home);
    println!("the AI is tried out, once at a time, and it can be stopped");
}
