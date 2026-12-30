//! A real mouse and a real keyboard: they go through the screen's server, as a person's do, so the window's own menus,
//! grabs and edges take part. (The other tests press what they find from the inside.) First what once crashed it: a menu
//! left by pressing beside it and letting go outside the window. Then a window made narrow in one go, with both sides
//! open. Then hundreds of clicks, drags, turns of the wheel and keys at random.
//!
//! It brings a screen of its own (`xvfb-run`) and never touches yours. Needs `xdotool`.
//! CHUCK_MOUSE_DEEDS=2000 CHUCK_MOUSE_SEED=7 for more, or for others; CHUCK_MOUSE_TELL=1 says each before it is done.

mod hands;

use adw::prelude::*;
use chuck_model::Scripted;
use gtk::glib;
use hands::{complaints, on_screen, root, words, Dice};
use serde_json::json;
use std::cell::Cell;
use std::process::Command;
use std::rc::Rc;
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

const W: i32 = 1200;
const H: i32 = 760;

/// Its place on the screen: the window stands in the corner of it, with nobody to move it.
fn place(w: &gtk::Widget) -> (i32, i32) {
    let win = root().unwrap();
    let b = w.compute_bounds(&win).unwrap();
    ((b.x() + b.width() / 2.0) as i32, (b.y() + b.height() / 2.0) as i32)
}

fn with(class: &str) -> Option<gtk::Widget> {
    on_screen()?.1.into_iter().find(|w| w.has_css_class(class))
}

fn menus() -> usize {
    on_screen().map_or(0, |(_, on)| on.iter().filter(|w| w.is::<gtk::Popover>() && w.is_mapped()).count())
}

fn main() {
    if cfg!(target_os = "macos") {
        // (xdotool and Xvfb are X11's own. A Mac's mouse is tried out in chuck-device: `a_text_is_written`)
        return eprintln!("skipped: this is about the mouse of X11");
    }
    if std::env::var_os("CHUCK_MOUSE_INSIDE").is_none() {
        let there = |p: &str| Command::new("sh").args(["-c", &format!("command -v {p}")]).output().is_ok_and(|o| o.status.success());
        if !there("xvfb-run") || !there("xdotool") {
            assert!(std::env::var_os("CI").is_none(), "xvfb-run and xdotool belong on this machine");
            eprintln!("skipped: needs xvfb-run and xdotool");
            return;
        }
        let s = Command::new("xvfb-run").args(["-a", "-s", "-screen 0 1600x1000x24"]).arg(std::env::current_exe().unwrap()).args(std::env::args_os().skip(1))
            .env("CHUCK_MOUSE_INSIDE", "1").env_remove("WAYLAND_DISPLAY").env("GDK_BACKEND", "x11").status().unwrap();
        assert!(s.success(), "it ended with {s}");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-mouse-{}", std::process::id()));
    let chats = home.join(".local/share/chucknorris/fleet-chats");
    std::fs::create_dir_all(&chats).unwrap();
    std::fs::create_dir_all(home.join(".config/chucknorris")).unwrap();
    std::fs::create_dir_all(home.join("proj")).unwrap();
    std::fs::write(home.join(".config/chucknorris/settings.json"), r#"{"tts": false, "side_panel": true}"#).unwrap();
    for n in 0..12 {
        let entries: Vec<_> = (0..6).flat_map(|i| [json!({"k": "user", "text": format!("question {i} of {n}")}),
            json!({"k": "lead", "text": format!("Answer {i}, with a [link](https://example.invalid/{i}), a list\n\n- one\n- two\n\n```sh\necho {i}\n```\n\nand `code`."), "model": "m"})]).collect();
        std::fs::write(chats.join(format!("00000000000000{n:02}.json")), json!({"folder": "", "history": [], "entries": entries}).to_string()).unwrap();
    }
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    // (whatever is clicked: nothing is fetched)
    std::env::set_var("HTTPS_PROXY", "http://127.0.0.1:9");
    let number = |v: &str, or: u64| std::env::var(v).ok().and_then(|n| n.parse().ok()).unwrap_or(or);
    let (deeds, seed) = (number("CHUCK_MOUSE_DEEDS", 260), number("CHUCK_MOUSE_SEED", 1));

    // one hand: what it is told, one after the other, while the window goes on
    let (tell, told) = mpsc::channel::<Vec<String>>();
    let (did, done) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        for args in told {
            let _ = Command::new("xdotool").args(&args).env("LC_ALL", "C.UTF-8").status();
            let _ = did.send(());
        }
    });
    let now = Arc::new(Mutex::new("the start".to_string()));
    let wrong = complaints(&now);
    let (over, over2) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(false)));
    let (mut dice, mut step, mut waited, mut busy, mut left) = (Dice(seed | 1 << 40), 0, 0, false, deeds);
    let (o2, n2, mut story) = (over.clone(), now.clone(), Vec::<String>::new());
    let (mut last, mut still) = ((0, 0), 0);
    // Chuck's own menus, those opened where something was pressed: each that was seen
    let mut seen: Vec<glib::WeakRef<gtk::Popover>> = Vec::new();
    let tells = std::env::var_os("CHUCK_MOUSE_TELL").is_some();
    glib::timeout_add_local(Duration::from_millis(30), move || {
        let Some(win) = root().filter(|w| w.width() > 0) else { return glib::ControlFlow::Continue };
        if busy && done.try_recv().is_err() {
            waited += 1;
            assert!(waited < 1000, "the screen's server doesn't answer after {:?}", story.last());
            return glib::ControlFlow::Continue;
        }
        busy = false;
        waited += 1;
        assert!(waited < 400, "step {step} never came, {} menus open, {} wide, list {:?}, after {:?}", menus(), win.width(), with("chat-open").map(|w| words(&w)), &story[story.len().saturating_sub(6)..]);
        let mut hand = |what: String| {
            *n2.lock().unwrap() = format!("step {step}: {what}");
            if tells {
                eprintln!("{what}");
            }
            story.push(what.clone());
            tell.send(what.split(' ').map(String::from).collect()).unwrap();
            busy = true;
        };
        for p in on_screen().unwrap().1.into_iter().filter(|w| w.type_() == gtk::Popover::static_type() && w.has_css_class("menu") && !w.parent().is_some_and(|p| p.is::<gtk::MenuButton>())) {
            let p = p.downcast::<gtk::Popover>().unwrap();
            if !seen.iter().any(|s| s.upgrade().as_ref() == Some(&p)) {
                seen.push(p.downgrade());
            }
        }
        // (nobody aims at what is still on its way)
        let mut aim = |w: gtk::Widget| {
            let at = place(&w);
            still = if at == last { still + 1 } else { 0 };
            last = at;
            (still > 4).then_some(w)
        };
        // (outside the window: beside it and below it)
        let far = |i: usize| [(W + 200, 500), (300, H + 120), (W + 300, H + 150)][i % 3];
        let click = |w: &gtk::Widget, b: u8| { let (x, y) = place(w); format!("mousemove {x} {y} click {b}") };
        // (in one leap: a movement over the window in between puts right what is wrong)
        let beside = |i: usize| { let (x, y) = far(i); format!("mousemove 620 90 mousedown 1 mousemove {x} {y} mouseup 1") };
        let go = match step {
            0 if !win.is_active() => {
                // (nobody manages the windows here: the keys go to this one because it is told to take them)
                hand("search --onlyvisible --name Chuck windowfocus".into());
                false
            }
            0 => with("chat-open").and_then(&mut aim).map(|w| hand(click(&w, 1))).is_some(),
            // a menu of the list, and one over an answer: left by pressing beside it, let go of far away
            1 | 5 | 9 => with("chat-open").and_then(&mut aim).map(|w| hand(click(&w, 3))).is_some(),
            3 | 7 | 11 => on_screen().and_then(|(_, on)| on.into_iter().find(|w| w.is::<gtk::Label>() && words(w).starts_with("Answer") && (100.0..600.0).contains(&w.compute_bounds(&win).unwrap().y())))
                .and_then(&mut aim).map(|w| hand(click(&w, 3))).is_some(),
            2 | 4 | 6 | 8 | 10 | 12 => (menus() > 0).then(|| hand(beside(step / 2))).is_some(),
            // (whatever is laid out again after that asked the menu that was gone)
            13..=16 => menus() == 0 && { hand("key F9".into()); true },
            // both sides open, and narrow at once; and back
            17 | 27 => { hand("mousemove 200 300 key shift+F9".into()); true }
            18..=25 => waited > 6 && {
                win.set_default_size(if step % 2 == 0 { [430, 560, 830, 1000][(step - 18) / 2] } else { W }, H - (step % 5) as i32 * 40);
                hand("mousemove 200 300".into());
                true
            },
            // with one side and big letters: narrow enough that next to nothing is left over for it
            26 => { hand("key --delay 40 ctrl+plus ctrl+plus ctrl+plus ctrl+plus".into()); true }
            28..=35 => waited > 6 && {
                let sides = on_screen().unwrap().1.into_iter().find_map(|w| w.downcast::<adw::OverlaySplitView>().ok()).unwrap();
                let middle = sides.content().unwrap().measure(gtk::Orientation::Horizontal, -1).0;
                win.set_default_size(if step % 2 == 0 { middle + 10 + [12, 25, 40, 2][(step - 28) / 2] } else { W }, H);
                hand("mousemove 200 300".into());
                true
            },
            36 => { hand("key ctrl+0".into()); true }
            37 => { win.set_default_size(W, H); hand("key Escape".into()); true }
            // and now anything
            38 if left > 0 => {
                left -= 1;
                // (not the bar on top nor the very edge: a window nobody manages would be closed, or dragged by GTK itself, there)
                let at = |d: &mut Dice| (12 + d.roll(W as usize - 40), 60 + d.roll(H as usize - 90));
                let (x, y) = at(&mut dice);
                let what = match dice.roll(100) {
                    0..=41 => format!("mousemove {x} {y} click {}", dice.of(&[1, 1, 1, 1, 3, 3, 2])),
                    42..=49 => format!("mousemove {x} {y} click --repeat {} --delay {} 1", 2 + dice.roll(2), dice.of(&[10, 60])),
                    50..=60 => format!("mousemove {x} {y} click --repeat {} --delay 8 {}", 1 + dice.roll(10), dice.of(&[4, 5])),
                    61..=68 => {
                        let to = if dice.chance(30) { let (x, y) = far(dice.roll(3)); (x as usize, y as usize) } else { at(&mut dice) };
                        format!("mousemove {x} {y} mousedown 1 mousemove {} {} mouseup 1", to.0, to.1)
                    }
                    69..=89 => {
                        const KEYS: &[&str] = &["Return", "Escape", "Escape", "Tab", "shift+Tab", "Up", "Down", "Left", "Right", "Page_Up", "Page_Down", "Home", "End", "BackSpace", "Delete", "ctrl+a", "ctrl+c", "ctrl+v",
                            "ctrl+x", "ctrl+z", "ctrl+k", "ctrl+n", "ctrl+f", "ctrl+comma", "ctrl+plus", "ctrl+minus", "ctrl+0", "F1", "F9", "shift+F9", "F10", "alt+Up", "alt+Down", "space", "shift+Return", "Menu", "shift+F10"];
                        format!("key --delay 12 {} {}", dice.of(KEYS), dice.of(KEYS))
                    }
                    _ => format!("type --delay 4 {}", dice.of(&["/", "/di", "/effort", "hello", "日本語", "**b**", "\\", "@", "/undo", "/skills", "<b>x</b>"])),
                };
                hand(what);
                false
            }
            38 => { hand("key --delay 40 Escape Escape Escape".into()); true }
            // a menu that was closed is gone, and what was in it
            39 => waited > 20 && {
                let left = seen.iter().filter_map(|s| s.upgrade()).count();
                assert!(seen.len() >= 6 && left == 0, "{left} of {} closed menus are still there", seen.len());
                true
            },
            _ => {
                o2.set(true);
                win.close();
                return glib::ControlFlow::Break;
            }
        };
        if go {
            step += 1;
        }
        if go || busy {
            waited = 0;
        }
        glib::ControlFlow::Continue
    });
    let ai = Scripted::new().respond(|_| "Yes.".into());
    chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(ai)), folder: Some(home.join("proj")), shot: Some((home.join("end.png"), 400_000)), width: W, height: H, ..Default::default() });
    over2.set(over.get());
    assert!(over2.get(), "it was not gone through to the end");
    let wrong = wrong.lock().unwrap();
    assert!(wrong.is_empty(), "{wrong:#?}");
    let _ = std::fs::remove_dir_all(&home);
    println!("a real hand, {deeds} times at random, and it stands");
}
