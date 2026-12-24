//! A disk that can't be written to loses no conversation: the window says it,
//! tries again, and saves as soon as it can. Needs a display (`xvfb-run`).

use adw::prelude::*;
use gtk::glib;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

/// Where the conversations are kept.
const TALKS: &str = ".local/share/chucknorris/fleet-chats";

fn found<T: IsA<gtk::Widget>>(w: &gtk::Widget) -> Option<T> {
    found_with(w, &|_| true)
}

fn found_with<T: IsA<gtk::Widget>>(w: &gtk::Widget, is: &dyn Fn(&T) -> bool) -> Option<T> {
    if let Some(t) = w.downcast_ref::<T>().filter(|t| is(t)) {
        return Some(t.clone());
    }
    let mut c = w.first_child();
    while let Some(x) = c {
        if let Some(t) = found_with::<T>(&x, is) {
            return Some(t);
        }
        c = x.next_sibling();
    }
    None
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-full-{}", std::process::id()));
    let proj = home.join("code/demo");
    std::fs::create_dir_all(&proj).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    // (what stands in for a full disk, for root as well: the folder of the conversations is a file)
    let talks = home.join(TALKS);
    std::fs::create_dir_all(talks.parent().unwrap()).unwrap();
    std::fs::write(&talks, "in the way").unwrap();
    let model = chuck_model::Scripted::new().respond(|_| "The answer is 42.".into());
    let step = Rc::new(Cell::new(0));
    let (t3, conf) = (talks.clone(), home.join(".config/chucknorris"));
    let kept = move || std::fs::read_dir(&t3).into_iter().flatten().flatten().filter_map(|e| std::fs::read_to_string(e.path()).ok()).collect::<String>();
    let (s2, t2, mut wait) = (step.clone(), talks.clone(), 0);
    glib::timeout_add_local(Duration::from_millis(100), move || {
        let win = gtk::Window::list_toplevels().into_iter().filter_map(|w| w.downcast::<adw::ApplicationWindow>().ok()).find(|w| w.is_visible());
        let Some(win) = win else { return glib::ControlFlow::Continue };
        let banner = found::<adw::Banner>(win.upcast_ref()).expect("there is a banner");
        wait += 1;
        match s2.get() {
            0 if banner.is_revealed() && banner.title().contains("this conversation") => {
                win.close();
                (wait, _) = (0, s2.set(1));
            }
            // closing would lose it: that is asked, not done
            1 if win.visible_dialog().is_some() && wait > 10 => {
                win.visible_dialog().unwrap().force_close();
                std::fs::remove_file(&t2).unwrap();
                (wait, _) = (0, s2.set(2));
            }
            // (and what was at work when closing was asked about went on)
            2 if !banner.is_revealed() && kept().contains("The answer is 42.") => {
                assert!(!kept().contains("You stopped it"), "{}", kept());
                (wait, _) = (0, s2.set(20));
            }
            20 if found_with(win.upcast_ref(), &|b: &gtk::Button| b.has_css_class("chat-open")).is_some() => {
                // deleted, and brought back when the disk is full
                let row = found_with(win.upcast_ref(), &|b: &gtk::Button| b.has_css_class("chat-open")).expect("it is in the list");
                row.parent().and_then(|p| p.last_child()).and_downcast::<gtk::Button>().unwrap().emit_clicked();
                assert_eq!(kept(), "", "deleted is deleted");
                let _ = std::fs::remove_file(t2.join("chats.lock"));
                std::fs::remove_dir(&t2).unwrap();
                std::fs::write(&t2, "in the way").unwrap();
                found_with(win.upcast_ref(), &|b: &gtk::Button| b.label().is_some_and(|l| l == "Undo")).expect("Undo is offered").emit_clicked();
                (wait, _) = (0, s2.set(3));
            }
            // it didn't work, and what was in it isn't lost: closing would be
            3 if wait == 8 => win.close(),
            3 if wait > 18 => {
                win.visible_dialog().expect("closing would lose it: that is asked").force_close();
                std::fs::remove_file(&t2).unwrap();
                (wait, _) = (0, s2.set(4));
            }
            3 => {}
            4 if wait > 8 => {
                found_with(win.upcast_ref(), &|b: &gtk::Button| b.label().is_some_and(|l| l == "Try again") && b.ancestor(adw::Banner::static_type()).is_none()).expect("it can be tried again").emit_clicked();
                assert!(kept().contains("The answer is 42."), "it is back: {}", kept());
                // what it may do can't be written down: it isn't said that it was
                let _ = std::fs::remove_dir_all(&conf);
                std::fs::write(&conf, "in the way").unwrap();
                let typed = found::<gtk::TextView>(win.upcast_ref()).expect("there is a message box");
                typed.buffer().set_text("/access ask");
                found_with(win.upcast_ref(), &|b: &gtk::Button| b.has_css_class("sendbtn") && !b.has_css_class("stopbtn")).expect("there is Send").emit_clicked();
                (wait, _) = (0, s2.set(40));
            }
            40 if found_with(win.upcast_ref(), &|l: &gtk::Label| l.text().contains("couldn't be changed")).is_some() => {
                assert!(found_with(win.upcast_ref(), &|l: &gtk::Label| l.text() == "Asks first" && l.is_mapped()).is_none(), "it says it asks first, and doesn't");
                std::fs::remove_file(&conf).unwrap();
                s2.set(5);
                win.close();
                return glib::ControlFlow::Break;
            }
            n => assert!(wait < 200, "it hangs at step {n}: {}", banner.title()),
        }
        glib::ControlFlow::Continue
    });
    chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(model)), folder: Some(proj.clone()), send: Some("what is it?".into()),
                                      shot: Some((home.join("end.png"), 60_000)), width: 1200, height: 860, ..Default::default() });
    assert_eq!(step.get(), 5, "the window closed by itself at the end");
    let _ = std::fs::remove_dir_all(&home);
}
