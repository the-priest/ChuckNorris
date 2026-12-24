//! Work that is over folds away under the question: opened, it is all there
//! and stays under the hand that opened it; a conversation opened again
//! looks the same. Needs a display (`xvfb-run`).

use adw::prelude::*;
use chuck_model::Scripted;
use gtk::glib;
use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

fn find(w: &gtk::Widget, is: &dyn Fn(&gtk::Widget) -> bool) -> Option<gtk::Widget> {
    if is(w) {
        return Some(w.clone());
    }
    std::iter::successors(w.first_child(), |c| c.next_sibling()).find_map(|c| find(&c, is))
}

fn all(w: &gtk::Widget, out: &mut Vec<String>) {
    if let Some(l) = w.downcast_ref::<gtk::Label>().filter(|l| l.is_mapped()) {
        out.push(l.text().to_string());
    }
    std::iter::successors(w.first_child(), |c| c.next_sibling()).for_each(|c| all(&c, out));
}

/// Look at the window, step by step, until all of it was seen.
fn session(home: &std::path::Path, send: Option<&str>, mut look: impl FnMut(usize, &gtk::Widget, &[String]) -> Option<bool> + 'static) {
    let model = Scripted::new().replies(["Let me look at it first.\n```bash\nfor i in $(seq 1 40); do echo line $i; done\n```",
        "So that is there. Now the other two.\n```bash\necho second\n```\n```bash\necho third; false\n```", "Nothing is wrong with it: **all three** answer."]);
    // (the second time: the conversation of the first)
    let back = send.is_none().then(|| std::fs::read_dir(home.join(".local/share/chucknorris/fleet-chats")).unwrap().flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "json")).unwrap());
    let done = Rc::new(Cell::new(false));
    let (d2, mut step, mut waited) = (done.clone(), 0, 0);
    glib::timeout_add_local(Duration::from_millis(100), move || {
        let win = gtk::Window::list_toplevels().into_iter().filter_map(|w| w.downcast::<adw::ApplicationWindow>().ok()).find(|w| w.is_visible());
        let Some(chat) = win.as_ref().and_then(|w| find(w.upcast_ref(), &|w| w.has_css_class("chat-scroll"))) else { return glib::ControlFlow::Continue };
        let mut seen = Vec::new();
        all(&chat, &mut seen);
        waited += 1;
        assert!(waited < 300, "step {step} never came: {seen:#?}");
        match look(step, &chat, &seen) {
            None => glib::ControlFlow::Continue,
            Some(false) => {
                (step, waited) = (step + 1, 0);
                glib::ControlFlow::Continue
            }
            Some(true) => {
                d2.set(true);
                win.unwrap().close();
                glib::ControlFlow::Break
            }
        }
    });
    chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(model)), folder: Some(home.join("demo")), send: send.map(String::from),
                                      shot: Some((home.join("end.png"), 100_000)), width: 1200, height: 620, back, ..Default::default() });
    assert!(done.get(), "it was looked at");
}

fn has(seen: &[String], what: &str) -> bool {
    seen.iter().any(|t| t.contains(what))
}

fn fold(chat: &gtk::Widget) -> Option<chuck_ui::Unfold> {
    find(chat, &|w| w.downcast_ref::<chuck_ui::Unfold>().is_some_and(|e| e.label().is_some_and(|l| l.starts_with("Worked for")))).and_downcast()
}

fn top(w: &chuck_ui::Unfold, chat: &gtk::Widget) -> f64 {
    w.compute_point(chat, &gtk::graphene::Point::zero()).unwrap().y() as f64
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-fold-{}", std::process::id()));
    std::fs::create_dir_all(home.join("demo")).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }

    let at = Rc::new(Cell::new(0.0));
    session(&home, Some("is it all right?"), move |step, chat, seen| match step {
        0 if has(seen, "Nothing is wrong") && has(seen, "Worked for") => {
            assert!(!has(seen, "Let me look") && !has(seen, "Ran"), "{seen:#?}");
            assert!(seen.iter().any(|t| t.starts_with("Worked for") && t.ends_with("· 3 steps")), "{seen:#?}");
            // nothing beside a plain question needs the right side
            let split = chat.ancestor(adw::OverlaySplitView::static_type()).and_downcast::<adw::OverlaySplitView>().unwrap();
            assert!(!split.shows_sidebar());
            // (once it has its place)
            let f = fold(chat)?;
            if f.height() == 0 || top(&f, chat) <= 0.0 {
                return None;
            }
            at.set(top(&f, chat));
            f.set_expanded(true);
            Some(false)
        }
        1 if has(seen, "Let me look") => {
            assert!(has(seen, "So that is there") && has(seen, "echo third") && has(seen, "Nothing is wrong"), "{seen:#?}");
            // what the first command printed is a click away, inside it
            let ran = find(chat, &|w| w.is::<gtk::Button>() && w.has_css_class("did")).and_downcast::<gtk::Button>()?;
            ran.emit_clicked();
            Some(false)
        }
        2 if has(seen, "line 40") => Some(false),
        // (it had time to settle)
        3 => {
            let f = fold(chat)?;
            assert!((top(&f, chat) - at.get()).abs() < 2.0, "it moved from {} to {}", at.get(), top(&f, chat));
            f.set_expanded(false);
            Some(false)
        }
        4 if !has(seen, "Let me look") => Some(true),
        _ => None,
    });
    // opened again another day: the same
    session(&home, None, |step, chat, seen| match step {
        0 if has(seen, "Nothing is wrong") => {
            assert!(has(seen, "is it all right?") && !has(seen, "Let me look"), "{seen:#?}");
            fold(chat)?.set_expanded(true);
            Some(false)
        }
        1 if has(seen, "So that is there") => Some(true),
        _ => None,
    });
    let _ = std::fs::remove_dir_all(home);
    println!("folding: ok");
}
