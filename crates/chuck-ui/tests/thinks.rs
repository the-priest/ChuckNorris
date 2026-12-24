//! What the AI thinks can be followed while it thinks it, for as long as that takes: the newest lines of it, which stay
//! the lines they were. A long thought can be read again. What you say in the middle of one is heard there and then, and
//! Stop ends it. Needs a display (`xvfb-run`).

mod hands;

use adw::prelude::*;
use chuck_model::Scripted;
use gtk::{gdk, glib};
use hands::{complaints, on_screen, press, root, words};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const LAKE: &str = "The user wants a fishing game in the browser: first person, sitting in a boat, the mouse is the rod.\n\n\
    So what makes it feel real? The water, first of all. One big plane, its colour from how deep it is there: I need the height of the ground under \
    every point, so the shader can mix from the shore to the deep. At Lake Tahoe you see ten metres down, so the fish have to be drawn below the \
    surface, and dimmed by the water between.\n\nThe rod is a chain of twelve joints, the line hangs from its tip and pulls on the last of them. \
    When a fish bites, the pull goes up in jerks, and the player has to give line or it snaps.\n\nThat is settled, then.";

fn labels(class: &str) -> Vec<gtk::Label> {
    on_screen().map(|(_, on)| on.into_iter().filter(|w| w.is_mapped() && w.has_css_class(class)).filter_map(|w| w.downcast::<gtk::Label>().ok()).collect()).unwrap_or_default()
}

fn shown() -> String {
    on_screen().map(|(_, on)| on.iter().filter(|w| w.is_mapped()).filter_map(|w| w.downcast_ref::<gtk::Label>()).map(|l| l.text().to_string()).collect::<Vec<_>>().join("\n")).unwrap_or_default()
}

/// The line that says `what`, to be pressed.
fn row(what: &str) -> Option<gtk::Button> {
    on_screen()?.1.into_iter().filter(|w| w.is_mapped() && w.has_css_class("did")).filter_map(|w| w.downcast::<gtk::Button>().ok()).rfind(|b| words(b.upcast_ref()).contains(what))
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
    let home = std::env::temp_dir().join(format!("chuck-thinks-{}", std::process::id()));
    std::fs::create_dir_all(home.join(".config/chucknorris")).unwrap();
    // (a limit an older Chuck kept there counts for nothing any more)
    std::fs::write(home.join(".config/chucknorris/settings.json"), r#"{"tts": false, "fast_v2": true, "smart_v3": true, "reasoning_budget": 32768, "max_think_seconds": 1}"#).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    let now = Arc::new(Mutex::new("the start".to_string()));
    let wrong = complaints(&now);
    let done = Rc::new(Cell::new(false));
    let (mut step, mut waited, d2, n2) = (0, Instant::now(), done.clone(), now.clone());
    let mut seen: Vec<String> = Vec::new();
    glib::timeout_add_local(Duration::from_millis(60), move || {
        if root().is_none() || !on_screen().is_some_and(|(_, on)| on.iter().any(|w| w.has_css_class("chip-btn"))) {
            waited = Instant::now();
            return glib::ControlFlow::Continue;
        }
        let t = shown();
        assert!(waited.elapsed() < Duration::from_secs(70), "step {step} never came:\n{t}");
        *n2.lock().unwrap() = format!("step {step}");
        let tail = labels("thought-tail").first().map(|l| l.text().to_string()).unwrap_or_default();
        // no word is cut, and a line that was full once stays as it was
        assert!(!labels("thought-tail").iter().any(|l| l.width() > 0 && l.layout().is_ellipsized()), "{tail}");
        let lines: Vec<String> = tail.lines().map(String::from).collect();
        if step <= 2 {
            for (i, l) in lines.iter().enumerate() {
                let begins: String = l.chars().take(24).collect();
                if let Some(was) = seen.iter().find(|w| begins.len() > 20 && w.starts_with(&begins)) {
                    assert!(l.starts_with(was.as_str()), "{was:?} became {l:?}");
                }
                if i + 1 < lines.len() {
                    seen.push(l.clone());
                }
            }
        }
        let go = match step {
            0 => { say("make me a fishing game"); true }
            1 => tail.contains("twelve") && {
                assert_eq!(lines.len(), 3, "{tail}");
                assert!(t.contains("Thinking") && !t.contains("asked again"), "{t}");
                row("Thinking").unwrap().emit_clicked();
                assert!(labels("thought-tail")[0].text().lines().count() > 3, "more of it is there when you ask for it");
                true
            },
            2 => t.contains("Here it is.") && {
                assert!(labels("thought-tail").is_empty() && row("Thinking").is_none(), "{t}");
                let r = row("Thought").unwrap_or_else(|| panic!("a long thought leaves a line: {t}"));
                assert!(words(r.upcast_ref()).contains("for 1"), "{}", words(r.upcast_ref()));
                r.emit_clicked();
                true
            },
            3 => labels("thought").first().is_some_and(|l| l.text().starts_with("The user wants") && l.text().ends_with("That is settled, then.")) && { say("and the second one"); true },
            // (this one would take ten minutes)
            4 => !lines.is_empty() && { say("make it blue"); true },
            5 => t.contains("Blue it is.") && {
                assert!(waited.elapsed() < Duration::from_secs(20) && t.contains("make it blue") && !t.contains("thoughts_so_far"), "{t}");
                say("the third one");
                true
            },
            6 => !lines.is_empty() && { say("/stop"); true },
            7 => labels("thought-tail").is_empty() && row("Thinking").is_none(),
            _ => { d2.set(true); hands::close(&hands::root().unwrap()); return glib::ControlFlow::Break; }
        };
        if go {
            (step, waited) = (step + 1, Instant::now());
        }
        glib::ControlFlow::Continue
    });
    let model = Arc::new(Scripted::new().respond(move |r| {
        assert!(r.reasoning.budget == 32_768, "it is asked to think at every step");
        let last = r.messages.last().unwrap()["content"].as_str().unwrap().to_string();
        if last.contains("make it blue") {
            assert!(last.contains("<thoughts_so_far>\nThe user wants a fishing"), "{last}");
            return "Blue it is.".into();
        }
        if last.contains("the second one") || last.contains("the third one") {
            return format!("@thinks 600000\n{}\n@says\nToo late.", (0..60).map(|i| format!("{LAKE} ({i})")).collect::<Vec<_>>().join("\n\n"));
        }
        format!("@thinks 12500\n{LAKE}\n@says\nHere it is.")
    }));
    chuck_ui::run(chuck_ui::Options { model: Some(model), folder: Some(home.clone()), shot: Some((home.join("end.png"), 200_000)), width: 1100, height: 900, ..Default::default() });
    let wrong = wrong.lock().unwrap();
    assert!(wrong.is_empty(), "GTK complained: {wrong:#?}");
    assert!(done.get(), "it closed by itself at {}", now.lock().unwrap());
    let _ = std::fs::remove_dir_all(&home);
    println!("what it thinks can be followed, read again, and spoken into");
}
