//! Skills as they are used by hand: found on their page, read, switched off, picked from the list that comes up
//! after a `/`, and sent. Needs a display (`xvfb-run`).

mod hands;

use adw::prelude::*;
use chuck_model::Scripted;
use gtk::{gdk, glib};
use hands::{all, complaints, on_screen, press, words};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type On = Vec<gtk::Widget>;

fn of<T: IsA<gtk::Widget>>(on: &On, is: impl Fn(&T) -> bool) -> Option<T> {
    on.iter().filter_map(|w| w.downcast_ref::<T>()).find(|w| is(w)).cloned()
}

/// A row, by its heading.
fn row(on: &On, title: &str) -> Option<adw::PreferencesRow> {
    of(on, |r: &adw::PreferencesRow| r.title() == title)
}

fn rows(on: &On) -> Vec<String> {
    on.iter().filter_map(|w| w.downcast_ref::<adw::ActionRow>()).map(|r| r.title().to_string()).collect()
}

fn setting(home: &std::path::Path) -> serde_json::Value {
    std::fs::read_to_string(home.join(".config/chucknorris/settings.json")).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

/// What is done, and what is to be seen before the next is done: (its name, do it or say what is missing).
type Step = (&'static str, Box<dyn Fn(&gtk::Window, &On) -> Result<(), String>>);

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-skillful-{}", std::process::id()));
    let proj = home.join("code/demo");
    std::fs::create_dir_all(&proj).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    let mine = home.join(".config/chucknorris/skills/water-the-plants");
    std::fs::create_dir_all(&mine).unwrap();
    std::fs::write(mine.join("SKILL.md"), "---\nname: water-the-plants\ndescription: Our plants, and <b>how much</b> water & light they get. Use when someone waters them.\n---\n# Water\nSUNFLOWERS-FIRST\n").unwrap();
    let asked: Arc<Mutex<Vec<String>>> = Arc::default();
    let a = asked.clone();
    let model = Scripted::new().respond(move |r| {
        a.lock().unwrap().push(r.messages.last().and_then(|m| m["content"].as_str()).unwrap_or("").to_string());
        "All right.".into()
    });
    let now = Arc::new(Mutex::new(String::new()));
    let wrong = complaints(&now);

    let want = |c: bool, what: &str| if c { Ok(()) } else { Err(what.to_string()) };
    let need = |o: Option<gtk::Widget>, what: &str| o.ok_or(format!("no {what}"));
    let (h1, h2, h3, a2) = (home.clone(), home.clone(), home.clone(), asked.clone());
    let input = |on: &On| of(on, |t: &gtk::TextView| t.is_editable());
    // (the list is only for a box one is typing in; other tests' windows may have taken the keyboard)
    let type_in = move |w: &gtk::Window, on: &On, t: &str| {
        let i = input(on).ok_or("the box")?;
        if !i.has_focus() {
            w.present();
            i.grab_focus();
            return Err("the keyboard".to_string());
        }
        i.buffer().set_text(t);
        Ok(())
    };
    let list = |on: &On| of(on, |l: &gtk::ListBox| l.has_css_class("suggest"));
    let first: Rc<RefCell<String>> = Rc::default();
    let (f1, f2) = (first.clone(), first.clone());
    let steps: Vec<Step> = vec![
        ("the page is there, its groups folded", Box::new(move |_, on| {
            want(row(on, "Built in").is_none() && row(on, "Code").is_some() && row(on, "Everyday things").is_some(), "the groups")?;
            want(row(on, "Water the plants").is_some(), "the user's own, unfolded")?;
            want(row(on, "Debugging").is_none() && row(on, "Docker and containers").is_none(), "folded groups")?;
            let e = row(on, "The computer").and_downcast::<adw::ExpanderRow>().ok_or("that group")?;
            e.set_expanded(true);
            Ok(())
        })),
        ("unfolded, it lists them", Box::new(move |_, on| {
            want(row(on, "Sound and microphones").is_some() && row(on, "Printing and scanning").is_some(), &format!("Sound among {:?}", rows(on)))?;
            of(on, |s: &gtk::SearchEntry| s.has_css_class("find-skill")).ok_or("the search")?.set_text("dockr container");
            Ok(())
        })),
        ("it finds one", Box::new(move |_, on| {
            want(row(on, "The computer").is_none() && rows(on).iter().any(|r| r == "Docker and containers"), &format!("Docker in {:?}", rows(on)))?;
            of(on, |s: &gtk::SearchEntry| s.has_css_class("find-skill")).ok_or("the search")?.set_text("zzqqxx");
            Ok(())
        })),
        ("or says that there is none", Box::new(move |_, on| {
            want(on.iter().any(|w| w.downcast_ref::<gtk::Label>().is_some_and(|l| l.text() == "None is about that")), "that it found none")?;
            of(on, |s: &gtk::SearchEntry| s.has_css_class("find-skill")).ok_or("the search")?.set_text("water plants");
            Ok(())
        })),
        ("one of one's own is switched off", Box::new(move |_, on| {
            let r = row(on, "Water the plants").ok_or("my own")?;
            want(words(r.upcast_ref()).contains("water & light"), "its text as it was written")?;
            of(on, |s: &gtk::Switch| s.is_ancestor(&r)).ok_or("its switch")?.set_active(false);
            want(setting(&h1)["skills_off"] == serde_json::json!(["water-the-plants"]), "it kept that")?;
            of(on, |s: &gtk::Switch| s.is_ancestor(&r)).ok_or("its switch")?.set_active(true);
            want(setting(&h1)["skills_off"] == serde_json::json!([]), "and that it is on again")?;
            let auto = row(on, "Use the one that fits by itself").and_downcast::<adw::SwitchRow>().ok_or("the switch for all")?;
            want(auto.is_active(), "that it is on to begin with")?;
            auto.set_active(false);
            want(setting(&h2)["skills_auto"] == false, "it kept that it is off")?;
            auto.set_active(true);
            r.downcast_ref::<adw::ActionRow>().ok_or("a row")?.emit_by_name::<()>("activated", &[]);
            Ok(())
        })),
        ("its text opens, and it is used", Box::new(move |_, on| {
            want(on.iter().any(|w| w.downcast_ref::<gtk::TextView>().is_some_and(|t| { let b = t.buffer(); b.text(&b.start_iter(), &b.end_iter(), false).contains("SUNFLOWERS") })
                || w.downcast_ref::<gtk::Label>().is_some_and(|l| l.text().contains("SUNFLOWERS"))), "what it says")?;
            of(on, |b: &gtk::Button| b.label().is_some_and(|l| l == "Use it now")).ok_or("Use it now")?.emit_clicked();
            Ok(())
        })),
        ("Settings is gone, and its name is in the box", Box::new(move |w, on| {
            want(w.clone().downcast::<adw::ApplicationWindow>().unwrap().visible_dialog().is_none(), "Settings closed")?;
            let b = input(on).ok_or("the box")?.buffer();
            want(b.text(&b.start_iter(), &b.end_iter(), false).starts_with("/water-the-plants "), "its name in the box")?;
            type_in(w, on, "/")
        })),
        ("a slash brings up all of them", Box::new(move |w, on| {
            let Some(l) = list(on) else { return type_in(w, on, "/").and(Err("the list".into())) };
            want(l.observe_children().n_items() > 170, &format!("all of them, not {}", l.observe_children().n_items()))?;
            type_in(w, on, "/pri")
        })),
        ("letters narrow it down", Box::new(move |w, on| {
            let Some(l) = list(on) else { return type_in(w, on, "/pri").and(Err("the list".into())) };
            let n = l.observe_children().n_items();
            want((2..12).contains(&n), &format!("a few, not {n}"))?;
            f1.replace(words(l.selected_row().ok_or("the first one marked")?.upcast_ref()));
            let i = input(on).ok_or("the box")?;
            press(i.upcast_ref(), gdk::Key::Down, gdk::ModifierType::empty());
            want(words(l.selected_row().ok_or("one marked")?.upcast_ref()) != *f1.borrow(), "Down goes to the next")?;
            press(i.upcast_ref(), gdk::Key::Up, gdk::ModifierType::empty());
            want(words(l.selected_row().ok_or("one marked")?.upcast_ref()) == *f2.borrow(), "and Up back")?;
            type_in(w, on, "/water")
        })),
        ("Enter takes it", Box::new(move |w, on| {
            if list(on).is_none() {
                return type_in(w, on, "/water").and(Err("the list".into()));
            }
            let i = input(on).ok_or("the box")?;
            press(i.upcast_ref(), gdk::Key::Return, gdk::ModifierType::empty());
            let b = i.buffer();
            want(b.text(&b.start_iter(), &b.end_iter(), false) == "/water-the-plants ", "its whole name")?;
            b.insert(&mut b.end_iter(), "on the balcony");
            press(i.upcast_ref(), gdk::Key::Return, gdk::ModifierType::empty());
            Ok(())
        })),
        ("and sends it", Box::new(move |_, on| {
            want(on.iter().all(|w| !w.has_css_class("suggest")), "the list is gone")?;
            let a = a2.lock().unwrap();
            let said = a.first().ok_or("a request")?;
            want(said.contains("on the balcony") && said.contains("SUNFLOWERS-FIRST") && !said.contains("/water"), &format!("the skill with it: {said}"))?;
            need(on.iter().find(|w| w.downcast_ref::<gtk::Label>().is_some_and(|l| l.text().contains("/water-the-plants on the balcony"))).cloned(), "what was said, as it was said")?;
            want(setting(&h3)["skills_auto"] == true, "the setting is as it was left")
        })),
    ];
    let (count, at) = (steps.len(), Rc::new(Cell::new(0)));
    let (a3, n3, mut since, mut calm) = (at.clone(), now.clone(), Instant::now(), 0);
    glib::timeout_add_local(Duration::from_millis(120), move || {
        let Some((win, on)) = on_screen() else { return glib::ControlFlow::Continue };
        let Some((name, step)) = steps.get(a3.get()) else {
            win.close();
            return glib::ControlFlow::Break;
        };
        // (the first pictures of a page are still sliding in)
        calm += 1;
        if calm < 4 {
            return glib::ControlFlow::Continue;
        }
        *n3.lock().unwrap() = name.to_string();
        match step(&win, &on) {
            Ok(()) => {
                a3.set(a3.get() + 1);
                (since, calm) = (Instant::now(), 0);
            }
            Err(e) if since.elapsed() > Duration::from_secs(12) => {
                let mut on = vec![];
                all(win.upcast_ref(), &mut on);
                eprintln!("“{name}”: missing: {e}");
                std::process::exit(1);
            }
            Err(_) => {}
        }
        glib::ControlFlow::Continue
    });
    chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(model)), folder: Some(proj.clone()), settings: Some("skills".into()),
                                      shot: Some((home.join("end.png"), 90_000)), width: 1200, height: 860, ..Default::default() });
    assert_eq!(at.get(), count, "it stopped half-way");
    let w = wrong.lock().unwrap();
    assert!(w.is_empty(), "the toolkit complained:\n{}", w.join("\n"));
    let _ = std::fs::remove_dir_all(home);
    println!("skills by hand: ok ({count} steps)");
}
