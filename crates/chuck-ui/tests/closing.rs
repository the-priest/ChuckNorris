//! Closing the window with a dialog open closes the dialog: the jobs go on.
//! Closing it again closes the window, and nothing is left running. Needs a
//! display (`xvfb-run`).

use adw::prelude::*;
use gtk::glib;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-closing-{}", std::process::id()));
    let proj = home.join("code/demo");
    std::fs::create_dir_all(&proj).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    let model = chuck_model::Scripted::new().respond(|r| {
        if r.messages.iter().any(|m| m["role"] == "assistant") { "That's it.".into() } else { "```bash\nfor i in $(seq 1200); do echo $i >> ticks; sleep 0.1; done\n```".into() }
    });
    let ticks = proj.join("ticks");
    let count = move || std::fs::read_to_string(&ticks).map_or(0, |t| t.lines().count());
    let step = Rc::new(Cell::new(0));
    let (s2, mut wait, mut had, mut rest, was) = (step.clone(), 0, 0, 0, Cell::new(None));
    glib::timeout_add_local(Duration::from_millis(100), move || {
        let win = gtk::Window::list_toplevels().into_iter().filter_map(|w| w.downcast::<adw::ApplicationWindow>().ok()).find(|w| w.is_visible());
        let Some(win) = win else { return glib::ControlFlow::Continue };
        wait += 1;
        // (libadwaita 1.5 doesn't hear a close while the dialog is still sliding in: nobody is that quick)
        let at = win.visible_dialog().and_then(|d| d.child()).and_then(|c| c.compute_bounds(&win)).map(|b| (b.x(), b.y(), b.width()));
        let still = at.is_some() && at == was.replace(at);
        rest = if still { rest + 1 } else { 0 };
        match s2.get() {
            // the job is under way, with Settings open over it
            0 if rest > 3 && count() > 3 => {
                win.close();
                (wait, had) = (0, count());
                s2.set(1);
            }
            1 if wait > 15 && (win.visible_dialog().is_none() || wait > 60) => {
                assert!(win.visible_dialog().is_none(), "Settings is closed");
                assert!(count() > had + 5, "the job goes on: {} then, {} now", had, count());
                s2.set(2);
                win.close();
                return glib::ControlFlow::Break;
            }
            _ => assert!(wait < 200, "it hangs at step {}", s2.get()),
        }
        glib::ControlFlow::Continue
    });
    chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(model)), folder: Some(proj.clone()), send: Some("count".into()), settings: Some("look".into()),
                                      shot: Some((home.join("end.png"), 60_000)), width: 1200, height: 860, ..Default::default() });
    assert_eq!(step.get(), 2, "the window closed at the second go");
    let n = std::fs::read_to_string(proj.join("ticks")).unwrap().lines().count();
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(std::fs::read_to_string(proj.join("ticks")).unwrap().lines().count(), n, "its command ended with the window");
    let _ = std::fs::remove_dir_all(home);
    println!("closing the window: ok");
}
