//! The first screen of somebody new: a few things to begin with stand under the box. One of them pressed is in the box, to be
//! gone on with, and they are gone as long as something stands there. Whoever has had some conversations doesn't see them.
//! Needs a display (`xvfb-run`).

mod hands;

use adw::prelude::*;
use gtk::glib;
use hands::{complaints, on_screen};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-ideas-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    let now = Arc::new(Mutex::new(String::new()));
    let wrong = complaints(&now);
    let step = Rc::new(Cell::new(0));
    let (s2, mut wait) = (step.clone(), 0);
    glib::timeout_add_local(Duration::from_millis(100), move || {
        let Some((win, on)) = on_screen() else { return glib::ControlFlow::Continue };
        wait += 1;
        let ideas: Vec<gtk::Button> = on.iter().filter(|w| w.has_css_class("idea") && w.is_mapped()).filter_map(|w| w.downcast_ref().cloned()).collect();
        let input = on.iter().find_map(|w| w.downcast_ref::<gtk::TextView>()).cloned();
        let text = || input.as_ref().map(|i| { let b = i.buffer(); b.text(&b.start_iter(), &b.end_iter(), false).to_string() }).unwrap_or_default();
        let send = || on.iter().filter_map(|w| w.downcast_ref::<gtk::Button>()).find(|b| b.has_css_class("send") || b.tooltip_text().is_some_and(|t| t.starts_with("Send"))).cloned();
        let idle = !on.iter().any(|w| w.has_css_class("stopbtn") && w.is_mapped());
        let was = s2.get();
        let next = match was {
            0 if ideas.len() == 4 => {
                assert!(ideas.iter().all(|b| b.is_sensitive()) && text().is_empty());
                ideas[2].emit_clicked();
                true
            }
            1 if !text().is_empty() => {
                assert_eq!(text(), "Write a letter for me: ");
                assert!(ideas.iter().all(|b| !b.is_sensitive()), "nothing to press by mistake while something stands in the box");
                input.as_ref().unwrap().buffer().set_text("");
                true
            }
            2 => {
                assert!(ideas.iter().all(|b| b.is_sensitive()), "and they are back");
                true
            }
            // three conversations later
            3 | 5 | 7 => {
                input.as_ref().unwrap().buffer().set_text(&format!("question {was}"));
                let Some(b) = send() else { panic!("nothing sends") };
                b.emit_clicked();
                true
            }
            4 | 6 | 8 if idle && on.iter().filter_map(|w| w.downcast_ref::<gtk::Label>()).any(|l| l.text().contains("That is all")) => {
                hands::press(win.upcast_ref(), gtk::gdk::Key::n, gtk::gdk::ModifierType::CONTROL_MASK);
                true
            }
            9 if wait > 5 => {
                assert!(on.iter().filter_map(|w| w.downcast_ref::<gtk::Label>()).any(|l| l.text() == "What needs doing?"));
                assert!(ideas.is_empty(), "nobody new any more");
                s2.set(10);
                win.close();
                return glib::ControlFlow::Break;
            }
            _ => {
                assert!(wait < 200, "it hangs at step {was}: {:?}", on.iter().filter_map(|w| w.downcast_ref::<gtk::Label>()).map(|l| l.text()).collect::<Vec<_>>());
                false
            }
        };
        if next {
            s2.set(was + 1);
            wait = 0;
        }
        glib::ControlFlow::Continue
    });
    let model = chuck_model::Scripted::new().respond(|_| "That is all there is to say.".into());
    chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(model)), folder: Some(home.clone()), shot: Some((home.join("end.png"), 100_000)), width: 1000, height: 760, ..Default::default() });
    assert_eq!(step.get(), 10);
    let wrong = wrong.lock().unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let _ = std::fs::remove_dir_all(&home);
    println!("ideas: ok");
}
