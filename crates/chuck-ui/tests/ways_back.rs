//! What a job changed can be looked at and taken back with buttons under its end, whether it came to it or not: "What changed"
//! leaves "Undo" where it is, "Undo" does it, and the next job takes both away. Needs a display (`xvfb-run`).

mod hands;

use adw::prelude::*;
use chuck_model::Scripted;
use gtk::glib;
use hands::{complaints, on_screen, root};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn button(name: &str) -> Option<gtk::Button> {
    on_screen()?.1.into_iter().filter_map(|w| w.downcast::<gtk::Button>().ok()).find(|b| b.label().is_some_and(|l| l == name))
}

fn says(what: &str) -> bool {
    on_screen().is_some_and(|(_, on)| on.iter().filter_map(|w| w.downcast_ref::<gtk::Label>()).any(|l| l.text().contains(what)))
}

fn say(what: &str) {
    root().unwrap().activate_action("chuck.say", Some(&what.to_variant())).unwrap();
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-back-{}", std::process::id()));
    let proj = home.join("code/greeter");
    for d in [proj.clone(), home.join(".config/chucknorris")] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(proj.join("a.txt"), "one\n").unwrap();
    std::fs::write(home.join(".config/chucknorris/settings.json"), r#"{"tts": false, "access": "full", "keep_going": false}"#).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    let now = Arc::new(Mutex::new("the start".to_string()));
    let wrong = complaints(&now);
    let done = Rc::new(Cell::new(false));
    let (mut step, mut waited, d2, n2, file) = (0, 0, done.clone(), now.clone(), proj.join("a.txt"));
    let holds = move |t: &str| std::fs::read_to_string(&file).is_ok_and(|x| x == t);
    glib::timeout_add_local(Duration::from_millis(60), move || {
        if root().is_none() {
            return glib::ControlFlow::Continue;
        }
        waited += 1;
        assert!(waited < 400, "step {step} never came");
        *n2.lock().unwrap() = format!("step {step}");
        let both = || button("What changed").is_some() && button("Undo").is_some();
        let go = match step {
            // one that was done: a look at it, a setting, and it can still be taken back
            0 => both() && holds("two\n") && { button("What changed").unwrap().emit_clicked(); true },
            1 => says("Changes since the last job started") && { assert!(both(), "a look at it takes nothing away"); say("/personality off"); true },
            2 => says("Personality: Off") && { assert!(both(), "nor does a setting"); button("Undo").unwrap().emit_clicked(); true },
            3 => holds("one\n") && !both() && { say("make it three"); true },
            // one that isn't finished: the same, and in no other words
            4 => says("Not finished yet") && both() && holds("three\n") && {
                assert!(!says("/undo puts") && !says("shows every change"), "buttons, no commands to type");
                assert!(button("Keep going").is_some());
                button("What changed").unwrap().emit_clicked();
                true
            },
            5 => on_screen().unwrap().1.iter().filter_map(|w| w.downcast_ref::<gtk::Label>()).filter(|l| l.text() == "Changes since the last job started").count() == 2
                && { assert!(both()); say("thanks"); true },
            // and something new: that one is what they would be about now
            6 => says("You're welcome.") && { assert!(!both(), "they were about the job before"); true },
            _ => { d2.set(true); hands::close(&root().unwrap()); return glib::ControlFlow::Break; }
        };
        if go {
            (step, waited) = (step + 1, 0);
        }
        glib::ControlFlow::Continue
    });
    let model = Arc::new(Scripted::new().respond(|r| {
        let said = r.messages.iter().rfind(|m| m["role"] == "user" && ["make it two", "make it three", "thanks"].iter().any(|t| m["content"].as_str().is_some_and(|c| c.contains(t))));
        let said = said.and_then(|m| m["content"].as_str()).unwrap_or("");
        let last = ["make it two", "make it three", "thanks"].into_iter().max_by_key(|t| said.rfind(t).map_or(0, |i| i + 1)).unwrap();
        match last {
            "make it two" => "```criteria\n- it is two :: verify: grep -qx two a.txt\n```\n```write a.txt\ntwo\n```\n```test grep -qx two a.txt```\n```done\nIt is two now.\n```",
            // (it never gets there, and says the same again and again)
            "make it three" => "```criteria\n- it is four :: verify: grep -qx four a.txt\n```\n```write a.txt\nthree\n```",
            _ => "You're welcome.",
        }.into()
    }));
    chuck_ui::run(chuck_ui::Options { model: Some(model), folder: Some(proj), send: Some("make it two".into()), checkpoints: Some(chuck_store::checkpoint::default_store()), width: 1280, height: 860, ..Default::default() });
    assert!(done.get(), "it was not gone through to the end: {}", now.lock().unwrap());
    let wrong = wrong.lock().unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let _ = std::fs::remove_dir_all(&home);
    println!("looked at, taken back, and gone with the next one: ok");
}
