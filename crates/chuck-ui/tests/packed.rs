//! Chuck packed into one file and brought in again, by the hands of somebody who uses the window: the keys behind a
//! password, a wrong password, and what is there before and after. Needs a display (`xvfb-run`).

// (the chooser behind GTK's new way of asking for a file has no other name)
#![allow(deprecated)]

mod hands;

use adw::prelude::*;
use chuck_model::Scripted;
use gtk::{gdk, gio, glib};
use hands::{all, complaints, on_screen, press, root};
use serde_json::json;
use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn dialog() -> Option<adw::AlertDialog> {
    root().and_downcast::<adw::ApplicationWindow>()?.visible_dialog().and_downcast()
}

fn labels(w: &gtk::Widget) -> String {
    let mut on = vec![];
    all(w, &mut on);
    on.iter().filter(|w| w.is_mapped()).filter_map(|w| w.downcast_ref::<gtk::Label>()).map(|l| l.text().to_string()).collect::<Vec<_>>().join(" | ")
}

fn click(on: &impl IsA<gtk::Widget>, what: &str) -> bool {
    let mut w = vec![];
    all(on.upcast_ref(), &mut w);
    let b = w.iter().filter(|w| w.is_mapped() && w.is_sensitive()).filter_map(|w| w.downcast_ref::<gtk::Button>()).find(|b| b.label().is_some_and(|l| l == what));
    b.inspect(|b| b.emit_clicked()).is_some()
}

/// The first of its kind that is seen there, and those after it.
fn found<T: IsA<gtk::Widget>>(on: &impl IsA<gtk::Widget>) -> Vec<T> {
    let mut w = vec![];
    all(on.upcast_ref(), &mut w);
    w.into_iter().filter(|w| w.is_mapped()).filter_map(|w| w.downcast::<T>().ok()).collect()
}

/// Ctrl+K, a few letters, Enter.
fn command(typed: &str) -> bool {
    let Some(d) = root().and_downcast::<adw::ApplicationWindow>().and_then(|w| w.visible_dialog()) else {
        press(root().unwrap().upcast_ref(), gdk::Key::k, gdk::ModifierType::CONTROL_MASK);
        return false;
    };
    let Some(e) = found::<gtk::Text>(&d).pop() else { return false };
    if e.text() != typed {
        e.set_text(typed);
        return false;
    }
    e.emit_activate();
    true
}

fn chooser() -> Option<gtk::FileChooserDialog> {
    gtk::Window::list_toplevels().into_iter().filter_map(|w| w.downcast::<gtk::FileChooserDialog>().ok()).find(|w| w.is_visible())
}

/// "Save" or "Open", once the chooser stands at that file and stays there: on a slow computer it goes to the folder it begins
/// with only after it was told where to go, and is told again then.
fn accept(c: gtk::FileChooserDialog, f: PathBuf, at: fn(&gtk::FileChooserDialog, &Path)) {
    at(&c, &f);
    let stood = Cell::new(0);
    glib::timeout_add_local(Duration::from_millis(100), move || {
        let there = c.is_mapped() && c.current_folder().and_then(|d| d.path()).as_deref() == f.parent() && c.file().and_then(|at| at.path()).as_ref() == Some(&f);
        stood.set(if there { stood.get() + 1 } else { 0.min(stood.get()) - 1 });
        if stood.get() >= 8 {
            c.response(gtk::ResponseType::Accept);
            return glib::ControlFlow::Break;
        }
        if stood.get() <= -5 {
            at(&c, &f);
            stood.set(0);
        }
        glib::ControlFlow::Continue
    });
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-packed-{}", std::process::id()));
    let (conf, data) = (home.join(".config/chucknorris"), home.join(".local/share/chucknorris"));
    let talks = data.join("fleet-chats");
    for d in [&conf, &talks] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(conf.join("settings.json"), r#"{"tts": false, "accent": "gold", "provider": "openrouter", "providers": {"openrouter": {"key": "sk-or-SECRET1"}}, "check_updates": false}"#).unwrap();
    let key = chuck_store::checkpoint::sha1_hex(home.display().to_string().as_bytes());
    let talk = talks.join(format!("{}.18f4-2.json", &key[..16]));
    std::fs::write(&talk, json!({"folder": home, "id": "18f4-2", "name": "About the boat", "history": [["user", "hi"], ["assistant", "hello"]], "at_work": "", "entries": [{"k": "user", "text": "the boat leaks"}, {"k": "lead", "text": "Then let us mend it.", "model": ""}]}).to_string()).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    std::env::set_var("GDK_DEBUG", "no-portals");
    chuck_store::memory::Memory::at(&data.join("memory/facts.jsonl")).remember("The boat is called Ida", "fact", 1.0, "");
    let now = Arc::new(Mutex::new("the start".to_string()));
    let wrong = complaints(&now);
    let file: PathBuf = home.join("mine.chuck");
    let (mut step, mut tick, done) = (0, 0, Rc::new(Cell::new(false)));
    let (d2, n2, f2) = (done.clone(), now.clone(), file.clone());
    glib::timeout_add_local(Duration::from_millis(100), move || {
        let Some((win, _)) = on_screen() else { return glib::ControlFlow::Continue };
        tick += 1;
        *n2.lock().unwrap() = format!("step {step}");
        let d = dialog();
        let there = d.as_ref().map(|d| labels(d.upcast_ref())).unwrap_or_default();
        assert!(tick < 500, "it got stuck at step {step}; there: {there:?}, all: {}", labels(win.upcast_ref()));
        // (there, and drawn)
        let heading = |h: &str| !there.is_empty() && d.as_ref().is_some_and(|d| d.heading().is_some_and(|x| x == h));
        let ok = match step {
            0 => command("Take Chuck to another"),
            1 => heading("Take Chuck with you") && found::<adw::SwitchRow>(d.as_ref().unwrap()).first().is_some_and(|keys| {
                assert!(d.as_ref().unwrap().is_response_enabled("yes"));
                keys.set_active(true);
                true
            }),
            2 => {
                let (d, e) = (d.clone().unwrap(), found::<adw::PasswordEntryRow>(d.as_ref().unwrap()));
                e.len() == 2 && {
                    assert!(!d.is_response_enabled("yes"), "a file with keys and no password");
                    e[0].set_text("short");
                    e[1].set_text("short");
                    assert!(!d.is_response_enabled("yes"));
                    e[0].set_text("correct horse");
                    e[1].set_text("correct house");
                    assert!(!d.is_response_enabled("yes"), "two different ones");
                    e[1].set_text("correct horse");
                    assert!(d.is_response_enabled("yes"));
                    true
                }
            },
            3 => click(d.as_ref().unwrap(), "Save it…"),
            4 => chooser().is_some_and(|c| {
                accept(c, f2.clone(), |c, f| {
                    c.set_current_folder(Some(&gio::File::for_path(f.parent().unwrap()))).unwrap();
                    c.set_current_name(&f.file_name().unwrap().to_string_lossy());
                });
                true
            }),
            5 => heading("Chuck is packed") && {
                assert!(there.contains("1 conversation, 1 thing it remembers"), "{there}");
                let b = std::fs::read(&f2).unwrap_or_else(|e| panic!("{e}; there: {there}"));
                assert!(!b.windows(7).any(|w| w == b"SECRET1"), "the key can be read in the file");
                // as on another computer: nothing of it is there
                std::fs::remove_file(&talk).unwrap();
                std::fs::remove_file(data.join("memory/facts.jsonl")).unwrap();
                click(d.as_ref().unwrap(), "Done")
            },
            6 => d.is_none() && command("Bring in a packed"),
            7 => chooser().is_some_and(|c| {
                accept(c, f2.clone(), |c, f| c.set_file(&gio::File::for_path(f)).unwrap());
                true
            }),
            8 | 9 => heading("What is its password?") && there.contains("That wasn't it") == (step == 9) && {
                let d = d.as_ref().unwrap();
                found::<gtk::PasswordEntry>(d).first().is_some_and(|e| {
                    if e.text().is_empty() {
                        assert!(!d.is_response_enabled("yes"));
                        e.set_text(if step == 8 { "correct house" } else { "correct horse" });
                    }
                    click(d, "Open")
                })
            },
            10 => heading("Bring this in?") && {
                assert!(there.contains("1 conversation, 1 thing it remembers") && there.contains("Packed on "), "{there}");
                assert!(!talk.exists());
                click(d.as_ref().unwrap(), "Bring it in")
            },
            11 => heading("Brought in") && {
                assert!(there.contains("1 conversation, 1 thing it remembers"), "{there}");
                assert!(talk.exists());
                assert!(std::fs::read_to_string(data.join("memory/facts.jsonl")).unwrap().contains("Ida"));
                click(d.as_ref().unwrap(), "Later")
            },
            12 => d.is_none() && labels(win.upcast_ref()).contains("About the boat"),
            _ => {
                d2.set(true);
                win.close();
                return glib::ControlFlow::Break;
            }
        };
        if ok {
            step += 1;
            tick = 0;
        }
        glib::ControlFlow::Continue
    });
    chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(Scripted::new().respond(|_| "Fine.".into()))), folder: Some(home.clone()), width: 1200, height: 860, ..Default::default() });
    assert!(done.get());
    let _ = std::fs::remove_dir_all(home);
    // (GTK 4.14's own window for choosing a file stumbles over its row of folders when it is told where to be, and says so then or a moment later: nothing of Chuck is in between)
    let ours: Vec<String> = wrong.lock().unwrap().iter().filter(|w| !(w.contains("gtk_box_remove") && ["step 4:", "step 5:", "step 7:", "step 8:"].iter().any(|s| w.contains(s)))).cloned().collect();
    assert!(ours.is_empty(), "{ours:?}");
    println!("packed, and brought in again: ok");
}
