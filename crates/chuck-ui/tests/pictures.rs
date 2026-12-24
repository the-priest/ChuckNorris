//! Pictures of a conversation: a click shows one as large as the screen, the keys go through all of them, nothing done
//! while one is open or half open leaves anything behind. And what is copied elsewhere and pasted: a screenshot, files,
//! cells of a spreadsheet, more than fits. Needs a display (`xvfb-run`).

mod hands;

use adw::prelude::*;
use chuck_model::Scripted;
use gtk::{gdk, gio, glib};
use hands::{complaints, on_screen, press, root, Seen};
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const CTRL: gdk::ModifierType = gdk::ModifierType::CONTROL_MASK;
const NONE: gdk::ModifierType = gdk::ModifierType::empty();

fn all(class: &str) -> Vec<gtk::Widget> {
    on_screen().map(|(_, on)| on.into_iter().filter(|w| w.has_css_class(class)).collect()).unwrap_or_default()
}

/// Those in the conversation.
fn thumbs() -> Vec<gtk::Button> {
    all("opens-picture").into_iter().filter(|w| w.ancestor(gtk::ScrolledWindow::static_type()).is_some()).map(|w| w.downcast().unwrap()).collect()
}

/// Those above the box.
fn chips() -> Vec<gtk::Button> {
    all("opens-picture").into_iter().filter(|w| w.ancestor(gtk::ScrolledWindow::static_type()).is_none()).map(|w| w.downcast().unwrap()).collect()
}

/// (even while what is behind it can't be touched, and it can't be seen yet)
fn viewer() -> Option<gtk::Widget> {
    fn find(w: &gtk::Widget) -> Option<gtk::Widget> {
        w.has_css_class("viewer").then(|| w.clone()).or_else(|| std::iter::successors(w.first_child(), |c| c.next_sibling()).find_map(|c| find(&c)))
    }
    find(root()?.upcast_ref())
}

fn canvas(what: &str) -> f64 {
    viewer().unwrap().first_child().unwrap().property(what)
}

/// What such words of the viewer say (also while its bars have left the picture alone).
fn is(class: &str) -> String {
    fn find(w: &gtk::Widget, class: &str) -> Option<String> {
        w.downcast_ref::<gtk::Label>().filter(|l| l.has_css_class(class)).map(|l| l.text().to_string())
            .or_else(|| std::iter::successors(w.first_child(), |c| c.next_sibling()).find_map(|c| find(&c, class)))
    }
    viewer().and_then(|v| find(&v, class)).unwrap_or_default()
}

fn key(k: gdk::Key, m: gdk::ModifierType) {
    // (as a hand does it: to the viewer if that is there, else to the window)
    press(&viewer().unwrap_or_else(|| root().unwrap().upcast()), k, m);
}

fn typed() -> gtk::TextView {
    on_screen().unwrap().1.into_iter().find_map(|w| w.downcast::<gtk::TextView>().ok()).unwrap()
}

fn text() -> String {
    let b = typed().buffer();
    b.text(&b.start_iter(), &b.end_iter(), false).into()
}

fn dots(w: i32, h: i32, seed: u8) -> gdk::Texture {
    let bytes: Vec<u8> = (0..h).flat_map(|y| (0..w).flat_map(move |x| [(x * 255 / w) as u8, (y * 255 / h) as u8, seed, 255])).collect();
    gdk::MemoryTexture::new(w, h, gdk::MemoryFormat::R8g8b8a8, &glib::Bytes::from_owned(bytes), w as usize * 4).upcast()
}

fn copied(all: &[gdk::ContentProvider]) {
    gdk::Display::default().unwrap().clipboard().set_content(Some(&gdk::ContentProvider::new_union(all))).unwrap();
}

fn kept(home: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(home.join(".cache/chuck/pasted")).into_iter().flatten().flatten().map(|e| e.path()).collect()
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-pictures-{}", std::process::id()));
    let chats = home.join(".local/share/chucknorris/fleet-chats");
    std::fs::create_dir_all(&chats).unwrap();
    std::fs::create_dir_all(home.join(".config/chucknorris")).unwrap();
    std::fs::write(home.join(".config/chucknorris/settings.json"), r#"{"tts": false}"#).unwrap();
    // wide, high, tiny, a hair's breadth; one that is gone, one that is no picture
    for (name, w, h) in [("wide.png", 1600, 900), ("high.png", 300, 1200), ("tiny.png", 9, 7), ("hair.png", 1500, 2)] {
        dots(w, h, 90).save_to_png(home.join(name)).unwrap();
    }
    std::fs::write(home.join("torn.png"), b"\x89PNG\r\n\x1a\nnothing").unwrap();
    std::fs::write(home.join("notes 1.txt"), "hi").unwrap();
    let at = |n: &str| home.join(n).display().to_string();
    let item = |n: &str| serde_json::json!({"path": at(n), "src": "https://a.example/x.png", "page": "https://a.example/page", "title": n});
    let chat = serde_json::json!({"folder": "", "history": [], "entries": [
        {"k": "user", "text": "show me"}, {"k": "pasted", "paths": [at("wide.png")]},
        {"k": "gallery", "query": "all", "items": [item("high.png"), item("gone.png"), item("tiny.png"), item("torn.png"), item("hair.png")]},
        {"k": "lead", "text": "There they are."}]});
    let file = chats.join("0000000000000001.json");
    std::fs::write(&file, chat.to_string()).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    let now = Arc::new(Mutex::new("the start".to_string()));
    let wrong = complaints(&now);
    let done = Rc::new(Cell::new(false));
    let (mut step, mut waited, mut times, d2, n2, h2) = (0, 0, 0, done.clone(), now.clone(), home.clone());
    // (what is said for a moment only: a slow computer has gone on by the time it is asked for)
    let (mut heard, mut seen) = (std::collections::HashSet::new(), Seen::default());
    glib::timeout_add_local(Duration::from_millis(40), move || {
        let Some(win) = root() else { return glib::ControlFlow::Continue };
        waited += 1;
        seen.look();
        assert!(waited < 300, "step {step} never came: viewer {}, title {:?}, count {:?}, chips {}, typed {:?}, kept {:?}", viewer().is_some(), is("viewer-title"), is("viewer-count"), chips().len(), text(), kept(&h2));
        *n2.lock().unwrap() = format!("step {step}");
        heard.insert(is("viewer-count"));
        heard.extend(on_screen().into_iter().flat_map(|s| s.1).filter_map(|w| w.downcast::<gtk::Label>().ok()).filter(|l| l.ancestor(adw::ToastOverlay::static_type()).is_some()).map(|l| l.text().to_string()));
        let open = || viewer().is_some() && canvas("open") >= 1.0;
        // nothing is left of it: every picture seen, the window under the hand again
        let shut = || viewer().is_none() && thumbs().iter().all(|t| t.opacity() == 1.0) && !all("chats").is_empty() && all("stage").iter().all(|s| s.first_child().unwrap().can_target());
        let went = |what: &str| is("viewer-title") == what;
        let go = match step {
            // only what is there can be opened: four of the six
            0 => all("chat-open").first().is_some_and(|c| { c.downcast_ref::<gtk::Button>().unwrap().emit_clicked(); true }),
            1 => thumbs().len() >= 4 && thumbs()[0].child().and_downcast::<gtk::Picture>().is_some_and(|c| c.width() > 10 && c.paintable().is_some()) && { thumbs()[0].emit_clicked(); true },
            2 => open() && {
                assert_eq!(is("viewer-count"), "1 of 4  ·  1600 × 900");
                key(gdk::Key::Right, NONE);
                true
            },
            3 => went("high.png · a.example") && { key(gdk::Key::Right, NONE); key(gdk::Key::Right, NONE); true },
            4 => went("hair.png · a.example") && { key(gdk::Key::space, NONE); key(gdk::Key::Left, NONE); key(gdk::Key::Left, NONE); true },
            5 => went("tiny.png · a.example") && {
                // near, much too near, and moved about: it stays within reach, and comes back whole
                for _ in 0..60 {
                    key(gdk::Key::plus, NONE);
                }
                true
            },
            6 => canvas("zoom") > 10.0 && waited > 12 && {
                assert!(canvas("zoom") <= 24.0 * 40.0, "{}", canvas("zoom"));
                key(gdk::Key::_0, NONE);
                true
            },
            7 => canvas("zoom") == 1.0 && canvas("x") == 0.0 && {
                key(gdk::Key::Right, NONE); // the hair
                key(gdk::Key::_1, NONE);
                for _ in 0..30 {
                    key(gdk::Key::minus, NONE);
                }
                key(gdk::Key::c, CTRL);
                true
            },
            8 => canvas("zoom") == 1.0 && gdk::Display::default().unwrap().clipboard().formats().contains_type(gdk::Texture::static_type()) && heard.contains("Copied") && {
                // the keys of the window aren't heard under it
                key(gdk::Key::n, CTRL);
                key(gdk::Key::k, CTRL);
                key(gdk::Key::Escape, NONE);
                true
            },
            9 => shut() && {
                assert!(!thumbs().is_empty() && win.downcast_ref::<adw::ApplicationWindow>().unwrap().visible_dialog().is_none(), "the same conversation, and nothing over it");
                true
            },
            // opened and closed in the same breath, thirty times; and closed twice
            10 => shut() && { thumbs()[times % 4].emit_clicked(); key(gdk::Key::Escape, NONE); key(gdk::Key::Escape, NONE); times += 1; false } || times >= 30,
            11 => shut() && {
                // the conversation it is from goes away while it is open
                thumbs()[1].emit_clicked();
                press(win.upcast_ref(), gdk::Key::n, CTRL);
                true
            },
            12 => waited > 12 && viewer().is_some() && { key(gdk::Key::Right, NONE); key(gdk::Key::Escape, NONE); true },
            13 => shut() && thumbs().is_empty() && {
                // a screenshot, pasted while the keyboard is elsewhere; it is seen at once
                copied(&[gdk::ContentProvider::for_value(&dots(1920, 1080, 10).to_value())]);
                all("chat-open")[0].grab_focus();
                key(gdk::Key::v, CTRL);
                true
            },
            14 => chips().len() == 1 && kept(&h2).iter().any(|p| gdk::Texture::from_filename(p).is_ok_and(|t| (t.width(), t.height()) == (1920, 1080))) && {
                chips()[0].emit_clicked();
                true
            },
            15 => open() && { assert_eq!(is("viewer-count"), "1920 × 1080"); key(gdk::Key::Escape, NONE); true },
            16 => shut() && {
                // whoever types means the message, wherever the keyboard was
                all("chat-open")[0].grab_focus();
                key(gdk::Key::h, NONE);
                press(typed().upcast_ref(), gdk::Key::Shift_L, NONE);
                // cells of a spreadsheet: words, and a picture of them
                copied(&[gdk::ContentProvider::for_value(&dots(80, 20, 1).to_value()), gdk::ContentProvider::for_value(&"a\tb\n1\t2".to_value())]);
                key(gdk::Key::v, CTRL);
                true
            },
            17 => text() == "ha\tb\n1\t2" && chips().len() == 1 && {
                // a picture from a web page, which has its address along
                copied(&[gdk::ContentProvider::for_value(&dots(80, 20, 1).to_value()), gdk::ContentProvider::for_value(&"https://a.example/cat.png".to_value())]);
                key(gdk::Key::v, CTRL);
                true
            },
            18 => chips().len() == 2 && text() == "ha\tb\n1\t2" && {
                // files from a file manager: pictures as pictures, the torn one is said, the other by its name
                let files: Vec<gio::File> = ["wide.png", "torn.png", "notes 1.txt", "high.png"].iter().map(|n| gio::File::for_path(h2.join(n))).collect();
                copied(&[gdk::ContentProvider::for_value(&gdk::FileList::from_array(&files).to_value()), gdk::ContentProvider::for_value(&"wide.png and more".to_value())]);
                key(gdk::Key::v, CTRL);
                true
            },
            19 => chips().len() == 4 && text().trim_end() == format!("ha\tb\n1\t2 \"{}\"", h2.join("notes 1.txt").display())
                && heard.iter().any(|t| t.contains("torn.png couldn't be opened")) && {
                // far more than go with one message
                copied(&[gdk::ContentProvider::for_value(&dots(40, 40, 3).to_value())]);
                for _ in 0..12 {
                    key(gdk::Key::v, CTRL);
                }
                true
            },
            20 => chips().len() == 8 && waited > 20 && {
                assert!(heard.iter().any(|t| t.starts_with("No more than 8")), "said, not swallowed");
                all("attach-x")[2].downcast_ref::<gtk::Button>().unwrap().emit_clicked();
                true
            },
            // sent at once after the last one was pasted: all of them go along, whole
            21 => chips().len() == 7 && {
                typed().buffer().set_text("what is on them?");
                copied(&[gdk::ContentProvider::for_value(&dots(3840, 2160, 200).to_value())]);
                key(gdk::Key::v, CTRL);
                true
            },
            22 => chips().len() == 8 && { press(typed().upcast_ref(), gdk::Key::Return, NONE); true },
            23 => chips().is_empty() && text().is_empty() && thumbs().len() == 8 && {
                for p in kept(&h2) {
                    assert!(gdk::Texture::from_filename(&p).is_ok(), "{} was sent before it was written down", p.display());
                }
                assert!(kept(&h2).iter().any(|p| gdk::Texture::from_filename(p).is_ok_and(|t| t.width() == 3840)));
                // with the next message of another conversation, it stays with that one
                copied(&[gdk::ContentProvider::for_value(&dots(50, 50, 7).to_value())]);
                key(gdk::Key::v, CTRL);
                true
            },
            24 => chips().len() == 1 && { key(gdk::Key::n, CTRL); true },
            25 => chips().is_empty() && thumbs().is_empty() && { press(win.upcast_ref(), gdk::Key::Down, gdk::ModifierType::ALT_MASK); true },
            26 => chips().len() == 1 && thumbs().len() == 8 && (seen.strays().is_empty() || waited > 200) && {
                // (every picture that was looked at large is out of memory again)
                assert!(seen.strays().is_empty(), "in no window any more, and still there:\n   {}", seen.strays().join("\n   "));
                d2.set(true);
                key(gdk::Key::q, CTRL);
                return glib::ControlFlow::Break;
            },
            _ => unreachable!(),
        };
        if go {
            (step, waited) = (step + 1, 0);
        }
        glib::ControlFlow::Continue
    });
    let ai = Scripted::new().replies(["They are colours."]);
    chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(ai)), folder: Some(home.clone()), shot: Some((home.join("end.png"), 100_000)), width: 1300, height: 800, ..Default::default() });
    assert!(done.get(), "it was not gone through to the end");
    let wrong = wrong.lock().unwrap();
    assert!(wrong.is_empty(), "{wrong:#?}");
    let _ = std::fs::remove_dir_all(&home);
    println!("pictures open, close and are pasted");
}
