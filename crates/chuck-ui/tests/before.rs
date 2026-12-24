//! Back to before a message, from the menu at it: a new conversation that ends there, the words in the box to be said
//! differently, the files as they were then (or not, as the user likes), and the old conversation as it was. Then the
//! same with a message no job changed anything after. Needs a display (`xvfb-run`) and git.

mod hands;

use adw::prelude::*;
use chuck_model::Scripted;
use gtk::{gdk, glib};
use hands::{complaints, on_screen, press, root};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn labels() -> Vec<gtk::Label> {
    on_screen().map(|(_, on)| on.into_iter().filter(|w| w.is_mapped()).filter_map(|w| w.downcast().ok()).collect()).unwrap_or_default()
}

fn says(text: &str) -> bool {
    labels().iter().any(|l| l.text().contains(text))
}

fn input() -> gtk::TextView {
    on_screen().unwrap().1.into_iter().find_map(|w| w.downcast::<gtk::TextView>().ok()).unwrap()
}

/// (its words are there a moment before it is through)
fn at_work() -> bool {
    on_screen().unwrap().1.iter().any(|w| w.is_mapped() && w.tooltip_text().is_some_and(|t| t.starts_with("Stop")))
}

fn typed() -> String {
    let b = input().buffer();
    b.text(&b.start_iter(), &b.end_iter(), false).to_string()
}

fn say(what: &str) {
    input().buffer().set_text(what);
    press(input().upcast_ref(), gdk::Key::Return, gdk::ModifierType::empty());
}

/// The menu at one's own message.
fn menu_at(text: &str) -> bool {
    let Some(l) = labels().into_iter().find(|l| l.text() == text && l.ancestor(gtk::ScrolledWindow::static_type()).is_some() && std::iter::successors(l.parent(), |w| w.parent()).any(|w| w.has_css_class("user-bubble") || w.has_css_class("bubble"))) else { return false };
    if !l.grab_focus() {
        return false;
    }
    let stage = std::iter::successors(l.parent(), |w| w.parent()).find(|w| {
        let c = w.observe_controllers();
        (0..c.n_items()).any(|i| c.item(i).and_downcast::<gtk::EventControllerKey>().is_some())
    }).unwrap();
    press(&stage, gdk::Key::Menu, gdk::ModifierType::empty());
    true
}

fn choose(entry: &str) -> bool {
    labels().iter().find(|l| l.text() == entry).and_then(|l| l.ancestor(gtk::Button::static_type())).and_downcast::<gtk::Button>().map(|b| b.emit_clicked()).is_some()
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().canonicalize().unwrap().join(format!("chuck-before-{}", std::process::id()));
    let shop = home.join("shop");
    std::fs::create_dir_all(home.join(".config/chucknorris")).unwrap();
    std::fs::create_dir_all(&shop).unwrap();
    std::fs::write(shop.join("price.txt"), "10\n").unwrap();
    std::fs::write(home.join(".config/chucknorris/settings.json"), r#"{"tts": false}"#).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    let now = Arc::new(Mutex::new("the start".to_string()));
    let wrong = complaints(&now);
    let (done, s2) = (Rc::new(Cell::new(false)), shop.clone());
    let price = move || std::fs::read_to_string(s2.join("price.txt")).unwrap_or_default().trim().to_string();
    let (mut step, mut waited, d2, n2) = (0, 0, done.clone(), now.clone());
    glib::timeout_add_local(Duration::from_millis(60), move || {
        if root().is_none() || !on_screen().is_some_and(|(_, on)| on.iter().any(|w| w.has_css_class("chip-btn"))) {
            return glib::ControlFlow::Continue;
        }
        waited += 1;
        if waited > 500 {
            eprintln!("step {step} never came: the price is {}, in the box {:?}, on the screen {:#?}", price(), typed(), labels().iter().map(|l| l.text().to_string()).collect::<Vec<_>>());
            std::process::exit(1);
        }
        *n2.lock().unwrap() = format!("step {step}");
        let go = match step {
            0 => { say("make the price 20"); true }
            1 => says("It is 20 now.") && price() == "20" && { say("make the price 30"); true },
            2 => says("It is 30 now.") && price() == "30" && { say("make the price 40"); true },
            3 => says("It is 40 now.") && price() == "40" && !at_work() && menu_at("make the price 30"),
            4 => choose("Go back to before this…"),
            // it asks, and says what goes with it
            5 => says("After that message Chuck worked in ~/shop.") && choose("The files, too"),
            6 => typed() == "make the price 30" && price() == "20" && says("It is 20 now.") && !says("It is 30 now.") && says("price.txt") && { say("make the price 35"); true },
            7 => says("It is 35 now.") && price() == "35" && !at_work() && menu_at("make the price 20"),
            // before the very first, and the files stay
            8 => choose("Go back to before this…"),
            9 => choose("Only the conversation"),
            10 => typed() == "make the price 20" && !says("It is 20 now.") && price() == "35" && { say("what is it?"); true },
            11 => says("It is what it is.") && !at_work() && menu_at("what is it?"),
            // nothing was changed after this one: nothing is asked
            12 => choose("Go back to before this…"),
            13 => typed() == "what is it?" && !says("It is what it is.") && !says("Put the files back"),
            _ => { d2.set(true); hands::close(&hands::root().unwrap()); return glib::ControlFlow::Break; }
        };
        if go {
            (step, waited) = (step + 1, 0);
        }
        glib::ControlFlow::Continue
    });
    let told = Arc::new(Mutex::new(Vec::new()));
    let t2 = told.clone();
    let model = Arc::new(Scripted::new().respond(move |r| {
        let all = r.messages.iter().skip(1).map(|m| m["content"].as_str().unwrap_or("").to_string()).collect::<Vec<_>>().join("\n");
        let last = r.messages.last().unwrap()["content"].as_str().unwrap_or("").to_string();
        if all.contains("what is it?") && !last.contains("tool_result") {
            return "It is what it is.".into();
        }
        let at = all.rfind("make the price ").unwrap() + "make the price ".len();
        let n = &all[at..at + 2];
        t2.lock().unwrap().push((n.to_string(), all.clone()));
        format!("```criteria\n- the price is {n} :: verify: grep -qx {n} price.txt\n```\n```write price.txt\n{n}\n```\n```test grep -qx {n} price.txt```\n```done\nIt is {n} now.\n```")
    }));
    chuck_ui::run(chuck_ui::Options { model: Some(model), folder: Some(shop.clone()), checkpoints: Some(chuck_store::checkpoint::default_store()), shot: Some((home.join("end.png"), 200_000)), width: 1300, height: 900, ..Default::default() });
    assert!(done.get(), "it closed by itself at {}", now.lock().unwrap());
    // what the AI was told: only what comes before
    let told = told.lock().unwrap();
    let of = |n: &str| told.iter().find(|(l, _)| l == n).unwrap().1.clone();
    assert!(of("35").contains("It is 20 now.") && !of("35").contains("price 30") && !of("35").contains("price 40"), "{}", of("35"));
    // and the first conversation is whole
    let kept: Vec<String> = std::fs::read_dir(home.join(".local/share/chucknorris/fleet-chats")).unwrap().flatten().filter_map(|e| std::fs::read_to_string(e.path()).ok()).collect();
    assert!(kept.iter().any(|t| ["It is 20 now.", "It is 30 now.", "It is 40 now."].iter().all(|w| t.contains(w))));
    let wrong = wrong.lock().unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let _ = std::fs::remove_dir_all(&home);
    println!("back to before a message: ok");
}
