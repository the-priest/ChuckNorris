//! Going on from an earlier answer in a conversation of its own: the new one knows what was said up to there and nothing
//! after it, the first one stays as it is, and both go on by themselves. From the menu at an answer, and with /branch
//! while a job is at work. Needs a display (`xvfb-run`).

mod hands;

use adw::prelude::*;
use chuck_model::Scripted;
use gtk::{gdk, glib};
use hands::{complaints, on_screen, press, root};
use serde_json::Value;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn labels() -> Vec<gtk::Label> {
    on_screen().map(|(_, on)| on.into_iter().filter(|w| w.is_mapped()).filter_map(|w| w.downcast().ok()).collect()).unwrap_or_default()
}

/// Words in the conversation (its list on the left says them, too).
fn shown(text: &str) -> Option<gtk::Label> {
    labels().into_iter().find(|l| l.has_css_class("prose") && l.text() == text)
}

fn say(what: &str) {
    let input = on_screen().unwrap().1.into_iter().find_map(|w| w.downcast::<gtk::TextView>().ok()).unwrap();
    input.buffer().set_text(what);
    press(input.upcast_ref(), gdk::Key::Return, gdk::ModifierType::empty());
}

/// The conversation that is called so: (what was said on the screen, what the AI is told).
fn talk(home: &std::path::Path, name: &str) -> Option<(Vec<String>, String)> {
    let all: Vec<Value> = std::fs::read_dir(home.join(".local/share/chucknorris/fleet-chats")).ok()?.flatten().filter_map(|e| serde_json::from_slice(&std::fs::read(e.path()).ok()?).ok()).collect();
    let said = |v: &Value| v["entries"].as_array().unwrap().iter().filter(|e| e["k"] == "user" || e["k"] == "lead").map(|e| e["text"].as_str().unwrap_or("").to_string()).collect::<Vec<_>>();
    let mut it = all.iter().filter(|v| v["name"].as_str().unwrap_or("") == name);
    let one = it.next()?;
    assert!(it.next().is_none(), "two are called {name:?}");
    Some((said(one), one["history"].to_string()))
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-branches-{}", std::process::id()));
    std::fs::create_dir_all(home.join(".config/chucknorris")).unwrap();
    std::fs::write(home.join(".config/chucknorris/settings.json"), r#"{"tts": false}"#).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    let now = Arc::new(Mutex::new("the start".to_string()));
    let wrong = complaints(&now);
    let (done, h2) = (Rc::new(Cell::new(false)), home.clone());
    let (mut step, mut waited, d2, n2) = (0, 0, done.clone(), now.clone());
    glib::timeout_add_local(Duration::from_millis(60), move || {
        if root().is_none() || !on_screen().is_some_and(|(_, on)| on.iter().any(|w| w.has_css_class("chip-btn"))) {
            return glib::ControlFlow::Continue;
        }
        waited += 1;
        assert!(waited < 400, "step {step} never came: {:?}", labels().iter().map(|l| l.text().to_string()).collect::<Vec<_>>());
        *n2.lock().unwrap() = format!("step {step}");
        let go = match step {
            0 => { say("tell me of apples"); true }
            1 => shown("Of apples: said.").is_some() && { say("and of pears"); true },
            2 => shown("Of pears: said.").is_some() && { say("and of plums"); true },
            3 => shown("Of plums: said.").is_some() && {
                // at the second answer, with the keys
                let l = shown("Of pears: said.").unwrap();
                assert!(l.grab_focus());
                let stage = std::iter::successors(l.parent(), |w| w.parent()).find(|w| {
                    let c = w.observe_controllers();
                    (0..c.n_items()).any(|i| c.item(i).and_downcast::<gtk::EventControllerKey>().is_some())
                }).unwrap();
                press(&stage, gdk::Key::Menu, gdk::ModifierType::empty());
                true
            },
            4 => labels().iter().find(|l| l.text() == "Go on from here in a new conversation").is_some_and(|l| { l.ancestor(gtk::Button::static_type()).and_downcast::<gtk::Button>().unwrap().emit_clicked(); true }),
            // what came after it isn't there, and what comes next is told only what is (and it is kept, before anything is said)
            5 => talk(&h2, "tell me of apples (2)").is_some_and(|t| t.0.len() == 4) && shown("Of plums: said.").is_none() && shown("Of pears: said.").is_some() && { say("and of figs"); true },
            6 => shown("Of figs: said.").is_some() && { say("slowly, of nuts"); true },
            // a job is at work: a copy of what is there, and the job goes on in the first
            7 => labels().iter().any(|l| l.text().contains("Running")) && { say("/branch"); true },
            8 => labels().iter().any(|l| l.text().contains("(3)")) && { say("and of dates"); true },
            9 => shown("Of dates: said.").is_some() && talk(&h2, "tell me of apples (2)").is_some_and(|t| t.0.iter().any(|x| x == "Of nuts: said.")),
            _ => { d2.set(true); hands::close(&hands::root().unwrap()); return glib::ControlFlow::Break; }
        };
        if go {
            (step, waited) = (step + 1, 0);
        }
        glib::ControlFlow::Continue
    });
    // (it says which of them it was told of)
    let told = Arc::new(Mutex::new(Vec::new()));
    let t2 = told.clone();
    let model = Arc::new(Scripted::new().respond(move |r| {
        let all = r.messages.iter().map(|m| m["content"].to_string()).collect::<String>();
        let fruits = ["apples", "pears", "plums", "figs", "nuts", "dates"];
        let last = fruits.iter().max_by_key(|f| all.rfind(&format!("of {f}")).map_or(-1, |i| i as i64)).unwrap();
        if *last == "nuts" && !all.contains("cracked") {
            return "```bash\nsleep 4; echo cracked\n```".into();
        }
        t2.lock().unwrap().push((last.to_string(), fruits.iter().filter(|f| all.contains(&format!("of {f}"))).map(|f| f.to_string()).collect::<Vec<_>>()));
        format!("Of {last}: said.")
    }));
    chuck_ui::run(chuck_ui::Options { model: Some(model.clone()), folder: Some(home.clone()), shot: Some((home.join("end.png"), 100_000)), width: 1300, height: 900, ..Default::default() });
    assert!(done.get(), "it closed by itself at {}", now.lock().unwrap());
    let (first, _) = talk(&home, "").expect("the first one has its own words for a name");
    assert_eq!(first, ["tell me of apples", "Of apples: said.", "and of pears", "Of pears: said.", "and of plums", "Of plums: said."]);
    let (second, told_2) = talk(&home, "tell me of apples (2)").unwrap();
    assert_eq!(second, ["tell me of apples", "Of apples: said.", "and of pears", "Of pears: said.", "and of figs", "Of figs: said.", "slowly, of nuts", "Of nuts: said."]);
    assert!(!told_2.contains("plums"), "{told_2}");
    let (third, told_3) = talk(&home, "tell me of apples (3)").unwrap();
    assert_eq!(third, ["tell me of apples", "Of apples: said.", "and of pears", "Of pears: said.", "and of figs", "Of figs: said.", "slowly, of nuts", "and of dates", "Of dates: said."]);
    assert!(told_3.contains("another conversation") && !told_3.contains("Of nuts"), "{told_3}");
    let told = told.lock().unwrap();
    let of = |f: &str| told.iter().find(|(l, _)| l == f).map(|(_, all)| all.join(" ")).unwrap();
    assert_eq!((of("figs").as_str(), of("dates").as_str()), ("apples pears figs", "apples pears figs nuts dates"));
    let wrong = wrong.lock().unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let _ = std::fs::remove_dir_all(&home);
    println!("a conversation goes two ways, and neither knows of the other's");
}
