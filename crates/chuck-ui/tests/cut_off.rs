//! Chuck is killed in the middle of a job, while it waits for an answer to something it asked, or before it had done
//! anything; and another window looks at the conversation meanwhile, and afterwards. What was done stays, it says what
//! happened, once, and goes on from there. Needs a display (`xvfb-run`).

mod hands;

use adw::prelude::*;
use gtk::glib;
use hands::{complaints, on_screen, words};
use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn model(quiet: bool) -> Arc<chuck_model::Scripted> {
    Arc::new(chuck_model::Scripted::new().respond(move |r| {
        let said: String = r.messages.iter().filter_map(|m| m["content"].as_str()).collect::<Vec<_>>().join("\n");
        if quiet {
            std::thread::sleep(Duration::from_secs(120));
        }
        match () {
            () if said.contains("Teal it is") => "It is painted.".into(),
            () if said.contains("Cut off, and on again") || std::env::var_os("CHUCK_CUT_CHILD").is_none() => "```bash\necho two >> steps.txt; echo Teal it is\n```".into(),
            () if said.contains("one-is-done") => "```ask\nWhich colour shall it be?\n- Teal\n- Red\n```".into(),
            () => "I look first.\n```bash\necho one >> steps.txt; echo one-is-done\n```".to_string(),
        }
    }))
}

fn chat_of(home: &Path, word: &str) -> Option<PathBuf> {
    std::fs::read_dir(home.join(".local/share/chucknorris/fleet-chats")).ok()?.flatten().map(|e| e.path())
        .find(|p| p.extension().is_some_and(|x| x == "json") && std::fs::read_to_string(p).is_ok_and(|t| t.contains(word)))
}

/// The other Chuck: it works until it is killed.
fn child(home: &Path) {
    let quiet = std::env::var_os("CHUCK_CUT_QUIET").is_some();
    let ask = if quiet { "say something quickly" } else { "paint the fence" };
    let up = home.join(if quiet { "up-quiet" } else { "up" });
    glib::timeout_add_local(Duration::from_millis(50), move || {
        let there = on_screen().is_some_and(|(_, on)| on.iter().any(|w| if quiet { w.has_css_class("stopbtn") } else { w.has_css_class("ask-card") }));
        // (and all of it is on the disk, as it is a few seconds later)
        if there && (quiet || chat_of(&home_dir(), "one-is-done").is_some()) {
            std::fs::write(&up, "").unwrap();
            return glib::ControlFlow::Break;
        }
        glib::ControlFlow::Continue
    });
    chuck_ui::run(chuck_ui::Options { model: Some(model(quiet)), folder: Some(home.join("proj")), send: Some(ask.into()),
                                      shot: Some((home.join("end.png"), 100_000)), width: 1000, height: 800, ..Default::default() });
}

fn home_dir() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap())
}

fn start(home: &Path, quiet: bool) -> Child {
    let mut c = Command::new(std::env::current_exe().unwrap());
    c.env("CHUCK_CUT_CHILD", "1");
    if quiet {
        c.env("CHUCK_CUT_QUIET", "1");
    }
    let mut c = c.spawn().unwrap();
    let up = home.join(if quiet { "up-quiet" } else { "up" });
    for _ in 0..1200 {
        if up.exists() {
            return c;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = c.kill();
    let _ = c.wait();
    panic!("the other Chuck never got there");
}

fn killed(c: &RefCell<Child>) {
    c.borrow_mut().kill().unwrap();
    c.borrow_mut().wait().unwrap();
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    if std::env::var_os("CHUCK_CUT_CHILD").is_some() {
        return child(&home_dir());
    }
    let home = std::env::temp_dir().join(format!("chuck-cut-{}", std::process::id()));
    let proj = home.join("proj");
    std::fs::create_dir_all(&proj).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    let now = Arc::new(Mutex::new(String::new()));
    let wrong = complaints(&now);
    let (paints, quiet) = (Rc::new(RefCell::new(start(&home, false))), Rc::new(RefCell::new(start(&home, true))));
    let steps = proj.join("steps.txt");
    let (step, mut wait) = (Rc::new(Cell::new(0)), 0);
    let (s2, p2, q2) = (step.clone(), paints.clone(), quiet.clone());
    let kept = home.clone();
    glib::timeout_add_local(Duration::from_millis(100), move || {
        let Some((win, on)) = on_screen() else { return glib::ControlFlow::Continue };
        wait += 1;
        let row = |of: &str| on.iter().find(|w| w.has_css_class("chat-open") && words(w).contains(of)).cloned().and_downcast::<gtk::Button>();
        let tip = |of: &str| row(of).and_then(|r| r.tooltip_text()).unwrap_or_default().to_string();
        let says = |what: &str| on.iter().filter_map(|w| w.downcast_ref::<gtk::Label>()).filter(|l| l.text().contains(what)).count();
        let button = |what: &str| on.iter().filter_map(|w| w.downcast_ref::<gtk::Button>()).find(|b| b.label().is_some_and(|l| l == what)).cloned();
        let on_to = |n: i32| s2.set(n);
        let was = s2.get();
        match was {
            // both are at work, for somebody else: neither looks paused, and there is nothing to carry on
            0 if row("paint the fence").is_some() && row("say something").is_some() => {
                for of in ["paint the fence", "say something"] {
                    assert!(tip(of).contains("at work here, for another window"), "{of}: {}", tip(of));
                }
                assert_eq!(says("paused"), 0);
                row("paint the fence").unwrap().emit_clicked();
                on_to(1);
            }
            1 if says("I look first.") > 0 && wait > 8 => {
                assert_eq!(says("Cut off"), 0, "it isn't");
                assert!(button("Keep going").is_none());
                killed(&p2);
                // (you go somewhere else and come back)
                row("say something").unwrap().emit_clicked();
                on_to(2);
            }
            2 if says("I look first.") == 0 && wait > 8 => {
                assert_eq!(says("Cut off"), 0, "the other one goes on");
                killed(&q2);
                row("paint the fence").unwrap().emit_clicked();
                on_to(3);
            }
            3 if says("Cut off") > 0 => {
                assert_eq!((says("Cut off"), says("Chuck was closed in the middle of this")), (1, 1));
                assert_eq!(std::fs::read_to_string(&steps).unwrap(), "one\n");
                row("say something").unwrap().emit_clicked();
                on_to(4);
            }
            // nothing was done in this one: there is nothing to keep going with
            4 if says("Send your message again") > 0 => {
                assert!(button("Keep going").is_none());
                row("paint the fence").unwrap().emit_clicked();
                on_to(5);
            }
            5 if button("Keep going").is_some() => {
                assert_eq!(says("Cut off"), 1, "said once");
                assert!(tip("paint the fence").contains("press Keep going"), "{}", tip("paint the fence"));
                button("Keep going").unwrap().emit_clicked();
                on_to(6);
            }
            6 if says("It is painted.") > 0 && !on.iter().any(|w| w.has_css_class("stopbtn")) => {
                assert_eq!(std::fs::read_to_string(&steps).unwrap(), "one\ntwo\n", "it went on from there, and did nothing twice");
                assert!(button("Keep going").is_none() && !tip("paint the fence").contains("Keep going"));
                let file = std::fs::read_to_string(chat_of(&kept, "paint the fence").unwrap()).unwrap();
                assert!(!file.contains("at_work") && file.matches("\"Cut off\"").count() == 1, "{file}");
                on_to(7);
                win.close();
                return glib::ControlFlow::Break;
            }
            _ => assert!(wait < 300, "it hangs at step {was}: {:?}", on.iter().filter_map(|w| w.downcast_ref::<gtk::Label>()).map(|l| l.text()).collect::<Vec<_>>()),
        }
        if s2.get() != was {
            wait = 0;
        }
        glib::ControlFlow::Continue
    });
    chuck_ui::run(chuck_ui::Options { model: Some(model(false)), folder: Some(proj), shot: Some((home.join("end.png"), 100_000)), width: 1300, height: 860, ..Default::default() });
    for c in [&paints, &quiet] {
        let _ = c.borrow_mut().kill();
        let _ = c.borrow_mut().wait();
    }
    assert_eq!(step.get(), 7);
    let wrong = wrong.lock().unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let _ = std::fs::remove_dir_all(&home);
    println!("cut_off: ok");
}
