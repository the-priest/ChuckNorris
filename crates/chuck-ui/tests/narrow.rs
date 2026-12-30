//! The window at every width, with as much in the row below the message box as there can be (the longest words, a plan
//! wanted, a job at work with its Stop, something typed): it always fits, to the pixel, at any width it is given. Needs a
//! display (`xvfb-run`).

mod hands;

use adw::prelude::*;
use chuck_model::Scripted;
use gtk::{gdk, glib};
use hands::{complaints, on_screen, press};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-narrow-{}", std::process::id()));
    std::fs::create_dir_all(home.join(".config/chucknorris")).unwrap();
    std::fs::write(home.join(".config/chucknorris/settings.json"), r#"{"tts": false, "access": "guarded", "provider": "siliconflow", "providers": {"siliconflow": {"key": "sk-x", "model": "deepseek-ai/DeepSeek-V4.1-Flash-1017-with-a-long-name"}}, "native_tools": false, "fast_v2": true, "smart_v3": true, "reasoning_budget": 8192}"#).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    let now = Arc::new(Mutex::new("the start".to_string()));
    let wrong = complaints(&now);
    let done = Rc::new(Cell::new(false));
    // wide, to the narrowest, and back; most often around where something changes
    let widths: Vec<i32> = [1300, 1121, 1119, 900, 821, 819, 760, 700].into_iter().chain((420..=680).rev().step_by(4)).chain((420..=1200).step_by(37)).chain([500, 1200, 420, 640, 430, 603, 1000, 599, 1250, 561, 900, 574]).collect();
    let (mut at, mut waited, mut asked, d2, n2) = (0, 0, false, done.clone(), now.clone());
    glib::timeout_add_local(Duration::from_millis(45), move || {
        let Some((win, on)) = on_screen().filter(|(_, on)| on.iter().any(|w| w.has_css_class("chip-btn"))) else { return glib::ControlFlow::Continue };
        let input = on.iter().find_map(|w| w.downcast_ref::<gtk::TextView>()).unwrap().clone();
        if !asked {
            asked = true;
            input.buffer().set_text("work on it");
            press(input.upcast_ref(), gdk::Key::Return, gdk::ModifierType::empty());
            return glib::ControlFlow::Continue;
        }
        waited += 1;
        // (what is to be there is there: Stop, the word of the plan)
        if at == 0 {
            let stop = on.iter().any(|w| w.has_css_class("stopbtn") && w.is_mapped() && w.width() > 20);
            let plan = on.iter().find(|w| w.has_css_class("planbtn")).unwrap().clone().downcast::<gtk::ToggleButton>().unwrap();
            if stop && !plan.is_active() && waited > 5 {
                plan.emit_clicked();
                input.buffer().set_text("and something else, that is not sent yet");
            }
            assert!(waited < 200, "it never got to work");
            if !stop || !plan.is_active() || waited < 30 {
                return glib::ControlFlow::Continue;
            }
        // (as long as a busy computer takes for it. One that a small screen won't let grow is seen at once)
        } else if !(0..=10).contains(&(widths[at - 1] - win.width())) && waited < if widths[at - 1] > 1200 { 40 } else { 600 } {
            // (GTK forgets what it was asked for when the screen's word of the size before comes late: a program that asks for
            // one size after the other meets that, a hand at the window's edge doesn't)
            if waited % 20 == 0 && win.default_size().0 != widths[at - 1] {
                win.set_default_size(widths[at - 1], 700);
            }
            return glib::ControlFlow::Continue;
        }
        // (without a window manager GTK takes the room of the shadow off; and a screen can be smaller than that)
        assert!(at == 0 || (0..=10).contains(&(widths[at - 1] - win.width())) || widths[at - 1] > 1200, "it was to be {} wide and is {}", widths[at - 1], win.width());
        // (what gives way has given way: Send is all there, and nothing before it is squeezed)
        let send = on.iter().find(|w| w.has_css_class("sendbtn") && !w.has_css_class("stopbtn")).unwrap();
        let b = send.compute_bounds(&win).unwrap();
        assert!(b.x() + b.width() <= win.width() as f32 && b.width() >= 30.0, "{} wide: Send is at {} and {} wide", win.width(), b.x(), b.width());
        let row = send.parent().and_then(|p| p.parent()).unwrap();
        let (needs, has) = (row.measure(gtk::Orientation::Horizontal, -1).0, row.parent().unwrap().width());
        assert!(needs <= has, "{} wide: the row needs {needs} and has {has}", win.width());
        if at == widths.len() {
            d2.set(true);
            hands::close(&hands::root().unwrap());
            return glib::ControlFlow::Break;
        }
        *n2.lock().unwrap() = format!("{} wide, from {}", widths[at], win.width());
        win.clone().downcast::<gtk::Window>().unwrap().set_default_size(widths[at], 700);
        (at, waited) = (at + 1, 0);
        glib::ControlFlow::Continue
    });
    let model = Arc::new(Scripted::new().respond(|r| if r.messages.len() > 6 { "Done.".into() } else { "```bash\nsleep 60\n```".into() }));
    chuck_ui::run(chuck_ui::Options { model: Some(model), folder: Some(home.clone()), shot: Some((home.join("end.png"), 100_000)), width: 1200, height: 700, ..Default::default() });
    assert!(done.get(), "it closed by itself at {}", now.lock().unwrap());
    let wrong = wrong.lock().unwrap();
    assert!(wrong.is_empty(), "{} times:\n{}", wrong.len(), wrong.join("\n"));
    let _ = std::fs::remove_dir_all(&home);
    println!("everything fits at every width");
}
