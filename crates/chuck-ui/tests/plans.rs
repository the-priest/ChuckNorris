//! "Plan it first": nothing is changed until the yes, whatever the AI tries and whatever is said in between; the yes may be
//! a button, a word, said while it still plans, or said after the conversation was closed and opened again. Then the plan
//! is what is done, once. Needs a display (`xvfb-run`).

mod hands;

use adw::prelude::*;
use chuck_model::Scripted;
use gtk::{gdk, glib};
use hands::{complaints, on_screen, press, root};
use serde_json::Value;
use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn all() -> Vec<gtk::Widget> {
    on_screen().map(|(_, on)| on.into_iter().filter(|w| w.is_mapped()).collect()).unwrap_or_default()
}

fn labels() -> Vec<String> {
    all().into_iter().filter_map(|w| w.downcast::<gtk::Label>().ok()).map(|l| l.text().to_string()).collect()
}

fn there(text: &str) -> bool {
    labels().iter().any(|l| l.contains(text))
}

fn input() -> gtk::TextView {
    all().into_iter().find_map(|w| w.downcast::<gtk::TextView>().ok()).unwrap()
}

fn say(what: &str) {
    input().buffer().set_text(what);
    press(input().upcast_ref(), gdk::Key::Return, gdk::ModifierType::empty());
}

/// The buttons that say yes to a plan.
fn yes() -> Vec<gtk::Button> {
    all().into_iter().filter_map(|w| w.downcast::<gtk::Button>().ok()).filter(|b| b.label().is_some_and(|l| l == "Do it")).collect()
}

fn plans_first() -> bool {
    all().into_iter().find(|w| w.has_css_class("planbtn")).and_downcast::<gtk::ToggleButton>().unwrap().is_active()
}

fn kept(home: &Path, with: &str) -> Value {
    std::fs::read_dir(home.join(".local/share/chucknorris/fleet-chats")).unwrap().flatten().filter_map(|e| std::fs::read_to_string(e.path()).ok()).find(|t| t.contains(with))
        .and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null)
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-plans-{}", std::process::id()));
    std::fs::create_dir_all(home.join(".config/chucknorris")).unwrap();
    std::fs::write(home.join(".config/chucknorris/settings.json"), r#"{"tts": false, "side_panel": true}"#).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    let work = home.join("shop");
    std::fs::create_dir_all(&work).unwrap();
    let now = Arc::new(Mutex::new("the start".to_string()));
    let wrong = complaints(&now);
    let (done, h2, w2) = (Rc::new(Cell::new(false)), home.clone(), work.clone());
    let (mut step, mut waited, d2, n2) = (0, 0, done.clone(), now.clone());
    glib::timeout_add_local(Duration::from_millis(60), move || {
        if root().is_none() || !on_screen().is_some_and(|(_, on)| on.iter().any(|w| w.has_css_class("chip-btn"))) {
            return glib::ControlFlow::Continue;
        }
        waited += 1;
        assert!(waited < 400, "step {step} never came: {:?}", labels());
        *n2.lock().unwrap() = format!("step {step}");
        let made = |f: &str| std::fs::read_to_string(w2.join(f)).ok();
        let go = match step {
            // the key turns it on, and off, and on
            0 => {
                for on in [true, false, true] {
                    press(root().unwrap().upcast_ref(), gdk::Key::p, gdk::ModifierType::ALT_MASK);
                    assert_eq!(plans_first(), on);
                }
                assert!(there("Chuck plans it first"));
                say("make a red list");
                true
            }
            // the plan, and not the file it tried to write; and what is looked up in between is nothing against it
            1 => yes().len() == 1 && there("Say what should be different") && {
                assert_eq!(made("list.txt"), None);
                say("/cost");
                true
            },
            2 => there("today") && { say("blue, not red"); true },
            // the new plan asks, the old one doesn't any more
            3 => there("blue plan") && yes().len() == 1 && {
                assert!(plans_first() && made("list.txt").is_none());
                yes()[0].emit_clicked();
                true
            },
            4 => made("list.txt").as_deref() == Some("blue\n") && there("Say what you'd like") | there("Describe the job, or ask") && {
                assert!(yes().is_empty() && !plans_first());
                assert_eq!(kept(&h2, "blue, not red")["planned"], Value::Null);
                // yes, before it is there
                say("/plan a slow hat");
                true
            },
            5 => there("Running") && { assert!(plans_first()); say("go ahead"); true },
            6 => made("hat.txt").as_deref() == Some("hat\n") && there("Describe the job, or ask") && {
                say("/plan make a coat");
                true
            },
            // another conversation in between, where nothing is planned
            7 => there("coat plan") && yes().len() == 1 && { press(root().unwrap().upcast_ref(), gdk::Key::n, gdk::ModifierType::CONTROL_MASK); true },
            8 => yes().is_empty() && { assert!(!plans_first()); say("make a sock"); true },
            9 => made("sock.txt").is_some() && there("Describe the job, or ask") && { press(root().unwrap().upcast_ref(), gdk::Key::Down, gdk::ModifierType::ALT_MASK); true },
            10 => yes().len() == 1 && { assert!(plans_first() && made("coat.txt").is_none()); say("Yes, do it please!"); true },
            11 => made("coat.txt").as_deref() == Some("coat\n") && there("Describe the job, or ask") && {
                assert!(yes().is_empty() && !plans_first());
                true
            },
            _ => { d2.set(true); hands::close(&hands::root().unwrap()); return glib::ControlFlow::Break; }
        };
        if go {
            (step, waited) = (step + 1, 0);
        }
        glib::ControlFlow::Continue
    });
    let model = Arc::new(Scripted::new().respond(move |r| {
        let last = r.messages.last().unwrap()["content"].to_string();
        // (which thing it is about: the last one that was asked for)
        let asks: String = r.messages.iter().filter(|m| m["role"] == "user").map(|m| m["content"].to_string()).collect();
        let what = ["list", "hat", "coat", "sock"].into_iter().max_by_key(|w| asks.rfind(&format!(" {w}")).map_or(-1, |i| i as i64)).unwrap();
        let colour = if asks.contains("blue, not red") { "blue" } else { "red" };
        let words = if what == "list" { colour } else { what };
        let planning = r.messages.iter().rfind(|m| m["role"] == "user" && !m["content"].as_str().unwrap_or("").starts_with('[')).is_some_and(|m| m["content"].as_str().unwrap_or("").contains("Only the plan for now"));
        let write = format!("```write {what}.txt\n{words}\n```\n```bash\ncat {what}.txt\n```");
        if last.starts_with("\"<tool_result") && (last.contains("look only") || last.contains("slept")) {
            return format!("I'd make the {words} plan so.\n\n1. `{what}.txt`: {words}\n2. look at it");
        }
        if planning {
            // it can't wait
            return if what == "hat" { "```bash\nsleep 3; echo slept\n```".into() } else { write };
        }
        if last.starts_with("\"<tool_result") {
            return format!("```done\nThe {words} is made.\n```");
        }
        if what != "sock" {
            assert!(last.contains("This was planned first") && last.contains(&format!("1. `{what}.txt`: {words}")), "{last}");
            assert!(what != "list" || last.contains("make a red list") && last.contains("blue, not red") && !last.contains("/cost"), "{last}");
        }
        write
    }));
    chuck_ui::run(chuck_ui::Options { model: Some(model.clone()), folder: Some(work.clone()), shot: Some((home.join("end.png"), 100_000)), width: 1300, height: 900, ..Default::default() });
    assert!(done.get(), "it closed by itself at {}", now.lock().unwrap());
    // each was made once: what was planned is what was done
    let one = kept(&home, "make a coat");
    let said: Vec<&str> = one["entries"].as_array().unwrap().iter().filter(|e| e["k"] == "user").filter_map(|e| e["text"].as_str()).collect();
    assert_eq!(said, ["make a red list", "/cost", "blue, not red", "Do it", "a slow hat", "go ahead", "make a coat", "Yes, do it please!"]);
    let cards = one["entries"].as_array().unwrap().iter().filter(|e| e["class"] == "plan-card").count();
    assert_eq!(cards, 4);
    let wrong = wrong.lock().unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let _ = std::fs::remove_dir_all(&home);
    println!("what is planned changes nothing until the yes, and is done then");
}
