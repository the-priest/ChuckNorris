//! What you opened on the right to read stays open while the job goes on: what a command prints as it prints it, the
//! same command when it is over, a goal. (Its rows were made anew every second, and what was open was shut.)
//! Needs a display (`xvfb-run`).

mod hands;

use adw::prelude::*;
use chuck_model::Scripted;
use gtk::glib;
use hands::{complaints, on_screen, words};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The rows on the right that can be opened, with `what` on them.
fn rows(what: &str) -> Vec<chuck_ui::Unfold> {
    on_screen().map(|(_, on)| on).unwrap_or_default().into_iter().filter_map(|w| w.downcast::<chuck_ui::Unfold>().ok())
        .filter(|e| e.has_css_class("panel-row") && words(e.upcast_ref()).contains(what)).collect()
}

fn printed(e: &chuck_ui::Unfold) -> gtk::Label {
    let mut inside = Vec::new();
    hands::all(&e.child().expect("it has something in it"), &mut inside);
    if let Some(l) = e.child().and_downcast::<gtk::Label>() {
        return l;
    }
    inside.into_iter().filter_map(|w| w.downcast::<gtk::Label>().ok()).last().expect("words")
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-read-{}", std::process::id()));
    std::fs::create_dir_all(home.join("demo")).unwrap();
    std::fs::create_dir_all(home.join(".config/chucknorris")).unwrap();
    std::fs::write(home.join(".config/chucknorris/settings.json"), r#"{"tts": false, "side_panel": true, "panel_open": ["commands", "gate"]}"#).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    let now = Arc::new(Mutex::new("the start".to_string()));
    let wrong = complaints(&now);
    let done = Rc::new(Cell::new(false));
    let (mut step, mut waited, d2, n2, stop) = (0, 0, done.clone(), now.clone(), home.join("demo/stop"));
    // (the row that was opened, what stood in it, how often it was looked at since)
    let read: Rc<RefCell<Option<(chuck_ui::Unfold, String, usize)>>> = Rc::default();
    glib::timeout_add_local(Duration::from_millis(100), move || {
        waited += 1;
        *n2.lock().unwrap() = format!("step {step}");
        if waited > 250 {
            let on: Vec<String> = on_screen().map(|(_, on)| on).unwrap_or_default().iter().filter(|w| w.has_css_class("panel-row") || w.has_css_class("sec-head")).map(words).collect();
            panic!("step {step} never came: {on:#?}");
        }
        let mut next = false;
        match step {
            // the section with the commands may be shut
            0 => if let Some(head) = on_screen().and_then(|(_, on)| on.into_iter().find(|w| w.has_css_class("sec-head") && words(w).contains("Commands"))) {
                if rows("line").is_empty() && rows("seq").is_empty() {
                    if waited % 12 == 0 {
                        head.downcast::<gtk::Button>().unwrap().emit_clicked();
                    }
                } else {
                    next = true;
                }
            },
            1 => {
                let r = rows("seq").remove(0);
                r.set_expanded(true);
                *read.borrow_mut() = Some((r, String::new(), 0));
                next = true;
            }
            // three times something new is there, and it is the same row and open; what is marked in it stays marked
            2 => {
                let mut read = read.borrow_mut();
                let (r, was, n) = read.as_mut().unwrap();
                assert!(r.is_mapped() && r.is_expanded(), "it was shut, or is another one, after {n} looks");
                let l = printed(r);
                let is = l.text().to_string();
                if is != *was && is.contains("line") {
                    (*was, *n) = (is, *n + 1);
                    next = *n == 3;
                }
            }
            // over: the same command stands among those that ran, and is still open
            3 => { std::fs::write(&stop, "").unwrap(); next = true; }
            4 => if let Some(r) = rows("seq").into_iter().find(|r| words(r.upcast_ref()).contains("chuck-check")) {
                assert!(r.is_expanded(), "it shut when the command ended");
                let l = printed(&r);
                assert!(l.text().contains("line 3"), "{}", l.text());
                l.select_region(0, 4);
                *read.borrow_mut() = Some((r, String::new(), 0));
                next = true;
            },
            // another one ran after it: it is the same row, open, and what was marked in it still is
            5 => if rows("second").first().is_some_and(|s| s.parent() == rows("seq")[0].parent()) {
                let r = rows("seq").remove(0);
                assert!(r.is_expanded() && !rows("second")[0].is_expanded());
                assert!(read.borrow().as_ref().is_some_and(|w| w.0 == r), "another row stands there now");
                assert_eq!(printed(&r).selection_bounds(), Some((0, 4)));
                assert!(r.next_sibling().is_none() && r.prev_sibling().is_some_and(|w| words(&w).contains("second")), "the newest stands first");
                next = true;
            },
            _ => {
                d2.set(true);
                hands::close(&hands::root().unwrap());
                return glib::ControlFlow::Break;
            }
        }
        if next {
            (step, waited) = (step + 1, 0);
        }
        glib::ControlFlow::Continue
    });
    let model = Scripted::new().replies(["```bash\nfor i in $(seq 1 400); do echo line $i; [ -e stop ] && break; sleep 0.4; done\n```", "```bash\nsleep 2; echo second\n```", "Both ran."]);
    chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(model)), folder: Some(home.join("demo")), send: Some("run the two".into()),
                                      shot: Some((home.join("end.png"), 100_000)), width: 1300, height: 800, ..Default::default() });
    assert!(done.get(), "it was not gone through to the end");
    let wrong = wrong.lock().unwrap();
    assert!(wrong.is_empty(), "{wrong:#?}");
    let _ = std::fs::remove_dir_all(&home);
    println!("what was opened stays open");
}
