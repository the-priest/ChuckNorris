//! The other mouse button: over words what can be done with them (and nothing that can't), in the list what can be
//! done with a conversation. And the list stays what it is, widget for widget, for as long as nothing in it changed:
//! its rows were made anew each time the window got the focus, under the pointer and under the keyboard.
//! Needs a display (`xvfb-run`).

mod hands;

use adw::prelude::*;
use chuck_model::Scripted;
use gtk::{gdk, glib};
use hands::{all, complaints, on_screen, words};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// The last line for any answer.
const GO_ON: &str = "Go on from here in a new conversation";
const ANSWER: &str = "The [city council](https://example.org/a?b=1&c=2) voted, *61 to 48*.\n\n- Under 18: free <b>\n\n```python\nprint(\"free\")\n```\n\n| Line | Every |\n|---|---|\n| **6** | 10 min |\n| 11 |  |\n\nThat is all of it.";

fn on(what: &str) -> Vec<gtk::Widget> {
    on_screen().map(|(_, on)| on).unwrap_or_default().into_iter().filter(|w| words(w).contains(what)).collect()
}

/// The page has glided to where it stays, and the whole answer can be seen.
fn at_rest(lay: &mut Option<f32>) -> bool {
    let Some((root, _)) = on_screen() else { return false };
    let top = |w: &gtk::Widget| w.compute_point(&root, &gtk::graphene::Point::zero()).map(|p| p.y());
    let now = on("city council").last().and_then(top);
    let still = now.is_some() && *lay == now && now.is_some_and(|y| y > 60.0);
    *lay = now;
    still
}

/// The words that say `what`.
fn said(what: &str) -> gtk::Label {
    on(what).into_iter().filter_map(|w| w.downcast::<gtk::Label>().ok()).find(|l| l.is_selectable()).unwrap_or_else(|| panic!("no words `{what}`"))
}

/// The other button, pressed at a point of `w`: whoever stands above it and waits for that has it.
fn press(w: &gtk::Widget, x: f64, y: f64) {
    for up in std::iter::successors(Some(w.clone()), |w| w.parent()) {
        let c = up.observe_controllers();
        for i in 0..c.n_items() {
            let Some(g) = c.item(i).and_downcast::<gtk::GestureClick>().filter(|g| g.button() == gdk::BUTTON_SECONDARY) else { continue };
            let p = w.compute_point(&up, &gtk::graphene::Point::new(x as f32, y as f32)).unwrap();
            // (a text has one of its own, for GTK's menu)
            if !up.is::<gtk::Label>() {
                g.emit_by_name::<()>("pressed", &[&1i32, &(p.x() as f64), &(p.y() as f64)]);
                return;
            }
        }
    }
    panic!("nobody waits for the other button over `{}`", words(w));
}

/// What the open menu offers.
fn offered() -> Vec<(String, gtk::Button)> {
    let mut rows = Vec::new();
    let mut every = Vec::new();
    for w in gtk::Window::list_toplevels() {
        all(&w, &mut every);
    }
    for w in every {
        if let Some(b) = w.downcast_ref::<gtk::Button>().filter(|b| b.has_css_class("menu-row")) {
            let mut inside = Vec::new();
            all(b.upcast_ref(), &mut inside);
            rows.push((inside.iter().filter_map(|w| w.downcast_ref::<gtk::Label>()).map(|l| l.text().to_string()).collect(), b.clone()));
        }
    }
    rows
}

fn names() -> Vec<String> {
    offered().into_iter().map(|r| r.0).collect()
}

fn pick(what: &str) {
    offered().into_iter().find(|r| r.0 == what).unwrap_or_else(|| panic!("no `{what}` in {:?}", names())).1.emit_clicked();
}

fn rows() -> Vec<gtk::Button> {
    on_screen().map(|(_, on)| on).unwrap_or_default().into_iter().filter(|w| w.has_css_class("chat-open")).filter_map(|w| w.downcast().ok()).collect()
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-press-{}", std::process::id()));
    let chats = home.join(".local/share/chucknorris/fleet-chats");
    std::fs::create_dir_all(home.join("demo")).unwrap();
    std::fs::create_dir_all(home.join(".config/chucknorris")).unwrap();
    std::fs::write(home.join(".config/chucknorris/settings.json"), r#"{"tts": false}"#).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    let now = Arc::new(Mutex::new("the start".to_string()));
    let wrong = complaints(&now);
    let copied: Rc<RefCell<Option<String>>> = Rc::default();
    let done = Rc::new(Cell::new(false));
    // each step waits for its moment; the menus come and go in between
    let mut lay = None;
    let (mut step, mut waited, d2, c2, n2, dir) = (0, 0, done.clone(), copied.clone(), now.clone(), chats.clone());
    let kept: Rc<RefCell<Vec<gtk::Button>>> = Rc::default();
    let paste = move |c: &Rc<RefCell<Option<String>>>| {
        let c = c.clone();
        gdk::Display::default().unwrap().clipboard().read_text_async(gtk::gio::Cancellable::NONE, move |t| *c.borrow_mut() = t.ok().flatten().map(Into::into));
    };
    glib::timeout_add_local(Duration::from_millis(80), move || {
        waited += 1;
        assert!(waited < 250, "step {step} never came: offered {:?}, copied {:?}", names(), c2.borrow());
        *n2.lock().unwrap() = format!("step {step}");
        let has = |what: &str| c2.borrow().as_deref() == Some(what);
        let go = match step {
            // over the link
            0 => !on("That is all of it").is_empty() && !on("Copy").is_empty() && at_rest(&mut lay) && {
                let l = said("city council");
                let at = l.layout().index_to_pos("The ci".len() as i32);
                let (left, top) = l.layout_offsets();
                press(l.upcast_ref(), f64::from(at.x() / gtk::pango::SCALE + left + 2), f64::from(at.y() / gtk::pango::SCALE + top + 4));
                true
            },
            1 => !offered().is_empty() && {
                assert_eq!(names(), ["Open the link", "Copy the link", "Copy this part", "Copy the whole answer", "Read it aloud", GO_ON]);
                pick("Copy the link");
                true
            },
            2 => { paste(&c2); has("https://example.org/a?b=1&c=2") && offered().is_empty() }
            // beside it there is no link
            3 => { press(said("city council").upcast_ref(), 2.0, 4.0); true }
            4 => !offered().is_empty() && {
                assert_eq!(names(), ["Copy this part", "Copy the whole answer", "Read it aloud", GO_ON]);
                pick("Copy the whole answer");
                true
            },
            5 => { paste(&c2); has(ANSWER) && offered().is_empty() }
            // something is marked: that is what is copied
            6 => {
                let l = said("Under 18");
                l.select_region(6, 8);
                press(l.upcast_ref(), 30.0, 4.0);
                true
            }
            7 => !offered().is_empty() && {
                assert_eq!(names()[0], "Copy what's marked");
                pick("Copy what's marked");
                true
            },
            8 => { paste(&c2); has("18") && offered().is_empty() }
            // code
            9 => { press(said("print(").upcast_ref(), 5.0, 5.0); true }
            10 => !offered().is_empty() && {
                assert_eq!(names()[0], "Copy the code");
                pick("Copy the code");
                true
            },
            11 => { paste(&c2); has("print(\"free\")") && offered().is_empty() }
            // a table: a cell of it, or all of it, for a spreadsheet
            12 => { press(said("10 min").upcast_ref(), 5.0, 5.0); true }
            13 => !offered().is_empty() && {
                assert_eq!(names(), ["Copy this cell", "Copy the table", "Copy the whole answer", "Read it aloud", GO_ON]);
                pick("Copy the table");
                true
            },
            14 => { paste(&c2); has("Line\tEvery\n6\t10 min\n11\t") && offered().is_empty() }
            // between two of its cells, and between two paragraphs, it is still that answer
            15 => { press(on("10 min").iter().find(|w| w.has_css_class("md-table-frame")).unwrap(), -6.0, 3.0); true }
            16 => !offered().is_empty() && {
                assert_eq!(names(), ["Copy the table", "Copy the whole answer", "Read it aloud", GO_ON]);
                pick("Copy the whole answer");
                true
            },
            17 => offered().is_empty() && {
                let (l, all) = (said("city council"), on("10 min").into_iter().find(|w| w.has_css_class("md-table-frame")).and_then(|w| w.parent()).unwrap());
                let under = l.compute_point(&all, &gtk::graphene::Point::new(3.0, l.height() as f32 + 5.0)).unwrap();
                press(&all, under.x().into(), under.y().into());
                true
            },
            18 => !offered().is_empty() && {
                assert_eq!(names(), ["Copy the whole answer", "Read it aloud", GO_ON]);
                pick("Copy the whole answer");
                true
            },
            // what you said yourself comes back into the box
            19 => offered().is_empty() && { press(said("what about the buses").upcast_ref(), 5.0, 5.0); true },
            20 => !offered().is_empty() && {
                assert_eq!(names(), ["Copy", "Change it and send it again", "Go back to before this…"]);
                pick("Change it and send it again");
                true
            },
            21 => offered().is_empty() && on_screen().is_some_and(|(_, on)| on.iter().filter_map(|w| w.downcast_ref::<gtk::TextView>()).any(|t| {
                let b = t.buffer();
                b.text(&b.start_iter(), &b.end_iter(), false) == "what about the buses?"
            })),
            // the list: looked at again and again, it is the same one
            22 => rows().len() == 1 && {
                *kept.borrow_mut() = rows();
                kept.borrow()[0].grab_focus();
                true
            },
            23..=25 => {
                let search = on_screen().unwrap().1.into_iter().find_map(|w| w.downcast::<gtk::SearchEntry>().ok()).expect("the field over the list");
                search.emit_by_name::<()>("search-changed", &[]);
                assert_eq!(rows(), *kept.borrow(), "nothing changed, and its rows were made anew");
                assert!(kept.borrow()[0].is_focus(), "the keyboard was at it");
                true
            }
            // a conversation of another window comes in: the keyboard stays at the one it was at
            26 => {
                let mine = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "json")).unwrap();
                let mut v: serde_json::Value = serde_json::from_slice(&std::fs::read(&mine).unwrap()).unwrap();
                v["id"] = "another".into();
                v["entries"][0]["text"] = "something else".into();
                std::fs::write(mine.with_file_name("another.json"), v.to_string()).unwrap();
                on_screen().unwrap().1.into_iter().find_map(|w| w.downcast::<gtk::SearchEntry>().ok()).unwrap().emit_by_name::<()>("search-changed", &[]);
                true
            }
            27 => rows().len() == 2 && {
                let at = rows().into_iter().find(|r| r.is_focus()).unwrap_or_else(|| panic!("the keyboard lost its place"));
                assert!(words(at.upcast_ref()).contains("what about the buses"), "it is at {}", words(at.upcast_ref()));
                // its menu; and what it is called doesn't come up over it
                assert!(at.tooltip_text().is_some_and(|t| t.contains("~/demo") && t.contains("just now")), "{:?}", at.tooltip_text());
                let tip = || at.emit_by_name::<bool>("query-tooltip", &[&5i32, &5i32, &false, &glib::Object::new::<gtk::Tooltip>()]);
                assert!(tip(), "it says what it is called");
                press(at.upcast_ref(), 20.0, 10.0);
                assert!(!tip(), "and not over its own menu");
                *kept.borrow_mut() = vec![at.clone()];
                true
            },
            28 => !offered().is_empty() && {
                assert_eq!(names(), ["Rename", "Save as a file", "Delete"]);
                pick("Delete");
                true
            },
            29 => rows().len() == 1 && offered().is_empty() && {
                let at = rows().remove(0);
                assert!(words(at.upcast_ref()).contains("something else"));
                assert!(at.emit_by_name::<bool>("query-tooltip", &[&5i32, &5i32, &false, &glib::Object::new::<gtk::Tooltip>()]), "the menu is gone");
                true
            },
            _ => {
                d2.set(true);
                hands::close(&hands::root().unwrap());
                return glib::ControlFlow::Break;
            }
        };
        if go {
            (step, waited) = (step + 1, 0);
        }
        glib::ControlFlow::Continue
    });
    let model = Scripted::new().replies([ANSWER]);
    chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(model)), folder: Some(home.join("demo")), send: Some("what about the buses?".into()),
                                      shot: Some((home.join("end.png"), 100_000)), width: 1200, height: 800, ..Default::default() });
    assert!(done.get(), "it was not gone through to the end");
    let wrong = wrong.lock().unwrap();
    assert!(wrong.is_empty(), "{wrong:#?}");
    let _ = std::fs::remove_dir_all(&home);
    println!("the other button does what it says");
}
