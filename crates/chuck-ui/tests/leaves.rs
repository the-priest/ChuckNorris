//! What is closed is gone: Settings with every page looked at, the commands, the help page, the menus under the
//! buttons, and a conversation that was left long ago (`mouse` looks after the menus where something was pressed). Whatever stays behind is kept for as long as the window is open, and a window may be open
//! for weeks. Needs a display (`xvfb-run`).

mod hands;

use adw::prelude::*;
use chuck_model::Scripted;
use gtk::{gdk, glib};
use hands::{complaints, on_screen, press, root, words, Seen};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn dialog() -> Option<adw::Dialog> {
    root().and_downcast::<adw::ApplicationWindow>().and_then(|w| w.visible_dialog())
}

/// Everything in it, seen or not (but for the one tooltip GTK has, which visits every window).
fn inside(w: &gtk::Widget, out: &mut Vec<glib::WeakRef<gtk::Widget>>) {
    if w.type_().name() == "GtkTooltipWindow" {
        return;
    }
    out.push(w.downgrade());
    let mut c = w.first_child();
    while let Some(x) = c {
        inside(&x, out);
        c = x.next_sibling();
    }
}

/// What is still there of it, by kind.
fn left(of: &[glib::WeakRef<gtk::Widget>]) -> Vec<String> {
    let mut kinds: std::collections::BTreeMap<String, usize> = Default::default();
    for w in of.iter().filter_map(|w| w.upgrade()) {
        *kinds.entry(format!("{} .{}", w.type_().name(), w.css_classes().join("."))).or_default() += 1;
    }
    kinds.into_iter().map(|(k, n)| format!("{n} × {k}")).collect()
}

fn with(class: &str) -> Option<gtk::Widget> {
    on_screen()?.1.into_iter().find(|w| w.has_css_class(class))
}

fn click(says: &str) -> bool {
    let b = on_screen().and_then(|(_, on)| on.into_iter().find(|w| w.is::<gtk::Button>() && words(w).contains(says))).and_downcast::<gtk::Button>();
    b.map(|b| b.emit_clicked()).is_some()
}

/// The buttons that open a menu: the folder, what it may do, the model, how hard it thinks.
fn chips() -> Vec<gtk::MenuButton> {
    on_screen().map(|(_, on)| on.into_iter().filter_map(|w| w.downcast::<gtk::MenuButton>().ok()).collect()).unwrap_or_default()
}

/// What opens each.
const WAYS: &[(&str, gdk::Key, gdk::ModifierType)] = &[
    ("Settings", gdk::Key::comma, gdk::ModifierType::CONTROL_MASK),
    ("the commands", gdk::Key::k, gdk::ModifierType::CONTROL_MASK),
    ("the help page", gdk::Key::F1, gdk::ModifierType::empty()),
];

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-leaves-{}", std::process::id()));
    let chats = home.join(".local/share/chucknorris/fleet-chats");
    std::fs::create_dir_all(&chats).unwrap();
    std::fs::create_dir_all(home.join(".config/chucknorris")).unwrap();
    std::fs::write(home.join(".config/chucknorris/settings.json"), r#"{"tts": false}"#).unwrap();
    let answer = "Two things:\\n\\n| a | b |\\n|---|---|\\n| 1 | 2 |\\n\\n```python\\nprint(1)\\n```\\n\\nAnd [a page](https://example.com/), and $x^2$.";
    for n in 0..=8 {
        let what = format!("question {n} of 8");
        let f = chats.join(format!("000000000000000{n}.json"));
        std::fs::write(&f, format!(r#"{{"folder":"","history":[],"entries":[{{"k":"user","text":"{what}"}},{{"k":"did","tool":"bash","arg":"ls","ok":true,"secs":0.1,"out":"a\\nb"}},{{"k":"lead","text":"{answer}","model":"m"}},{{"k":"card","kind":"Done · 12 s","class":"done-card","text":"It is done."}}]}}"#)).unwrap();
        std::fs::File::options().write(true).open(&f).unwrap().set_modified(std::time::SystemTime::now() - Duration::from_secs(60 * (n as u64 + 1))).unwrap();
    }
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    let now = Arc::new(Mutex::new("the start".to_string()));
    let wrong = complaints(&now);
    let done = Rc::new(Cell::new(false));
    let (mut step, mut waited, mut page, d2, n2) = (0, 0, 0, done.clone(), now.clone());
    let mut was: Vec<glib::WeakRef<gtk::Widget>> = Vec::new();
    let (mut seen, mut rushed, mut hurry, mut dice) = (Seen::default(), 0, 0, std::env::var("CHUCK_LEAVES_SEED").ok().and_then(|s| s.parse().ok()).unwrap_or(1u64));
    glib::timeout_add_local(Duration::from_millis(80), move || {
        if root().is_none() {
            return glib::ControlFlow::Continue;
        }
        waited += 1;
        seen.look();
        // the menus in a hurry: something is chosen, or it is closed, or another one opened, while they still open and close
        if hurry > 0 {
            let mut roll = |n: usize| { dice = dice.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (dice >> 33) as usize % n };
            let c = chips();
            if hurry <= 120 {
                hurry += 1;
                let (one, what, which, soon) = (c[roll(c.len())].clone(), roll(5), roll(12), Duration::from_millis(roll(140) as u64));
                *n2.lock().unwrap() = format!("a menu in a hurry, {hurry}: {what}, {which}, after {soon:?}");
                one.popup();
                let act = move || {
                    let Some(p) = one.popover() else { return };
                    let mut rows = Vec::new();
                    hands::all(p.upcast_ref(), &mut rows);
                    let rows: Vec<gtk::Button> = rows.into_iter().filter(|w| w.has_css_class("menu-row") && !words(w).contains(['…', '!']) && !words(w).contains("onnected")).filter_map(|w| w.downcast().ok()).collect();
                    match (what, rows.get(which % rows.len().max(1))) {
                        (0, Some(r)) => { r.grab_focus(); r.emit_clicked() }
                        (1, Some(r)) => r.emit_clicked(),
                        (2, Some(r)) => { r.grab_focus(); }
                        // (closed with the keyboard in it and opened anew before anything of that is drawn)
                        (3, Some(r)) => { r.grab_focus(); p.popdown(); one.popup() }
                        _ => p.popdown(),
                    }
                };
                if soon.as_millis() < 20 { act() } else { glib::timeout_add_local_once(soon, act); }
                return glib::ControlFlow::Continue;
            }
            // (each opens once more, so that the one before is over)
            hurry += 1;
            match hurry {
                130 => c.iter().for_each(|c| c.popup()),
                140 => c.iter().for_each(|c| c.popdown()),
                // (and one of any kind that is closed and taken away in the same moment, with the keyboard in it: GTK 4.14 keeps it, if nobody helps)
                150 => {
                    let p = gtk::Popover::builder().child(&gtk::Button::with_label("here")).css_classes(["menu"]).build();
                    p.set_parent(&c[0]);
                    p.popup();
                    was.clear();
                    inside(p.upcast_ref(), &mut was);
                }
                158 => {
                    let p = was[0].upgrade().and_downcast::<gtk::Popover>().unwrap();
                    assert!(p.is_mapped() && p.child().unwrap().grab_focus());
                    p.popdown();
                    p.unparent();
                }
                175.. => {
                    let mut l = seen.strays();
                    l.extend(left(&was));
                    assert!(l.is_empty() || hurry < 400, "the menus in a hurry: in no window any more and still there:\n   {}", l.join("\n   "));
                    if l.is_empty() {
                        d2.set(true);
                        hands::close(&hands::root().unwrap());
                        return glib::ControlFlow::Break;
                    }
                }
                _ => {}
            }
            return glib::ControlFlow::Continue;
        }
        let (which, part) = (step / 4, step % 4);
        let name = WAYS.get(which).map_or("a conversation", |w| w.0);
        assert!(waited < 250, "{name}, part {part} never came: dialog {:?}", dialog().map(|d| d.title()));
        *n2.lock().unwrap() = format!("{name}, part {part}");
        let go = if let Some((name, k, m)) = WAYS.get(which) {
            match part {
                0 => waited > 6 && dialog().is_none() && { press(root().unwrap().upcast_ref(), *k, *m); true },
                // (Settings: every page is built when it's looked at)
                1 => dialog().is_some() && waited > 6 && {
                    let rows: Vec<gtk::ListBoxRow> = on_screen().unwrap().1.into_iter().filter(|_| *name == "Settings").filter_map(|w| w.downcast::<gtk::ListBoxRow>().ok())
                        .filter(|r| r.parent().is_some_and(|p| p.has_css_class("navigation-sidebar"))).collect();
                    match rows.get(page) {
                        Some(r) => { r.parent().and_downcast::<gtk::ListBox>().unwrap().select_row(Some(r)); page += 1; waited = 0; false }
                        None => { let d = dialog().unwrap(); was.clear(); inside(d.upcast_ref(), &mut was); d.close(); true }
                    }
                },
                // (and again, closed as soon as it is there, several times)
                // (libadwaita goes on opening one that only just began to: it is closed again then)
                2 if waited % 20 == 0 && dialog().is_some() => { dialog().unwrap().close(); false }
                2 => dialog().is_none() && {
                    let rounds = if *name == "Settings" { 10 } else { 6 };
                    if waited > 2 && rushed < rounds {
                        rushed += 1;
                        press(root().unwrap().upcast_ref(), *k, *m);
                        let after = |ms: u64, f: fn()| { glib::timeout_add_local_once(Duration::from_millis(ms), f); };
                        let size = |ms: u64, w: i32| { glib::timeout_add_local_once(Duration::from_millis(ms), move || root().unwrap().set_default_size(w, 800)); };
                        match rushed {
                            // (narrow, it is another kind of dialog, and Settings show one half at a time)
                            7 | 8 => size(400, 440),
                            9 => { size(300, 1300); size(900, 440) }
                            10 => size(500, 1300),
                            // (with one of its lists just opened, the keyboard in it)
                            2 | 4 | 6 if *name == "Settings" => after(rushed as u64 * 60, || {
                                if let Some(r) = with("combo") { r.activate(); }
                                if let Some(d) = dialog() { d.close(); }
                            }),
                            n => after(n as u64 * 12, || if let Some(d) = dialog() { d.close(); }),
                        }
                        waited = 0;
                    }
                    rushed == rounds && waited > 10
                },
                _ => waited > 25 && {
                    let l = left(&was);
                    rushed = 0;
                    let s = seen.strays();
                    assert!(s.is_empty(), "{name}, closed as it opened: in no window any more and still there:\n   {}", s.join("\n   "));
                    assert!(was.len() > 100 && l.is_empty(), "{name}: still there after it was closed, of {}:\n   {}", was.len(), l.join("\n   "));
                    true
                },
            }
        } else if which < WAYS.len() + 3 {
            // (a menu is made anew when it opens, and stays under its button until the next one: looked at the third time)
            let round = step - WAYS.len() * 4;
            match round % 3 {
                0 => waited > 4 && { chips().iter().for_each(|c| c.popup()); true },
                1 => waited > 4 && {
                    let open: Vec<gtk::Popover> = chips().iter().filter_map(|c| c.popover()).collect();
                    assert_eq!(open.len(), 4, "the menus under the buttons");
                    if round < 3 { was.clear(); open.iter().for_each(|p| inside(p.upcast_ref(), &mut was)) }
                    open.iter().for_each(|p| p.popdown());
                    true
                },
                _ => waited > 8 && {
                    if round > 6 {
                        let l = left(&was);
                        assert!(was.len() > 100 && l.is_empty(), "the menus: still there when they had opened anew, of {}:\n   {}", was.len(), l.join("\n   "));
                    }
                    true
                },
            }
        } else {
            // (six are kept as they were left, by design: the ninth is one too many for the first)
            match step - WAYS.len() * 4 - 12 {
                0 => click("question 0"),
                1 => waited > 12 && with("md-table-frame").is_some() && { was.clear(); inside(&with("md-table-frame").unwrap().parent().unwrap().parent().unwrap(), &mut was); true },
                n @ 2..=9 => waited > 8 && click(&format!("question {}", n - 1)),
                _ => waited > 40 && {
                    let l = left(&was);
                    assert!(was.len() > 20 && l.is_empty(), "a conversation: still there after it was left, of {}:\n   {}", was.len(), l.join("\n   "));
                    // and nothing else: not a line of the list, which is drawn anew each time something in it changes
                    let l = seen.strays();
                    assert!(seen.len() > 3000 && l.is_empty(), "in no window any more and still there, of {}:\n   {}", seen.len(), l.join("\n   "));
                    hurry = 1;
                    true
                },
            }
        };
        if go {
            step += 1;
            waited = 0;
        }
        glib::ControlFlow::Continue
    });
    chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(Scripted::new())), folder: Some(home.clone()), shot: Some((home.join("end.png"), 100_000)), width: 1300, height: 800, ..Default::default() });
    assert!(done.get(), "it closed before the end");
    let wrong = wrong.lock().unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let _ = std::fs::remove_dir_all(&home);
    println!("what is closed is gone");
}
