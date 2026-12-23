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
    if let Some(t) = w.downcast_ref::<T>() {
        return Some(t.clone());
    }
    let mut c = w.first_child();
    while let Some(x) = c {
        if let Some(t) = found::<T>(&x) {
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
            2 if !banner.is_revealed() => {
                let kept: String = std::fs::read_dir(&t2).unwrap().flatten().filter_map(|e| std::fs::read_to_string(e.path()).ok()).collect();
                assert!(kept.contains("The answer is 42."), "it is saved as soon as it can be: {kept}");
                s2.set(3);
                win.close();
                return glib::ControlFlow::Break;
            }
            n => assert!(wait < 200, "it hangs at step {n}: {}", banner.title()),
        }
        glib::ControlFlow::Continue
    });
    chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(model)), folder: Some(proj.clone()), send: Some("what is it?".into()),
                                      shot: Some((home.join("end.png"), 60_000)), width: 1200, height: 860, ..Default::default() });
    assert_eq!(step.get(), 3, "the window closed by itself at the end");
    let _ = std::fs::remove_dir_all(&home);
}
