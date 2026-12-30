//! What is said while Chuck works, and that he never gets to read, goes back into the box (he was stopped), or is the next
//! thing he does (he was done). Chuck is killed at the very moment it leaves the conversation: it has to be on the disk
//! all the same, and once. Needs a display (`xvfb-run`).

mod hands;

use adw::prelude::*;
use chuck_model::{ChatModel, ChatRequest, ModelError, Outcome, Sink};
use gtk::{gdk, glib};
use hands::{on_screen, press};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::time::Duration;

const WORDS: &str = "and paint the gate as well";

/// How often the words are in the conversation as something said to a job at work, as something asked, and as a draft.
fn there(home: &Path) -> Option<[usize; 3]> {
    let all = std::fs::read_dir(home.join(".local/share/chucknorris/fleet-chats")).ok()?.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json"));
    let v: Value = all.filter_map(|p| serde_json::from_slice::<Value>(&std::fs::read(p).ok()?).ok()).find(|v| v["entries"].as_array().is_some_and(|e| !e.is_empty()))?;
    let of = |k: &str| v["entries"].as_array().unwrap().iter().filter(|e| e["k"] == k && e["text"].as_str().is_some_and(|t| t.contains(WORDS))).count();
    let drafts = v["drafts"].as_array().into_iter().flatten().filter(|d| d[1].as_str().is_some_and(|t| t.contains(WORDS))).count();
    Some([of("steer"), of("user"), drafts])
}

/// An AI that is in the middle of its answer for a while. (What is said before it has written a word, it reads at once.)
struct Slow;

impl ChatModel for Slow {
    fn chat(&self, req: &ChatRequest, sink: &mut dyn Sink) -> Result<Outcome, ModelError> {
        let mut text = String::new();
        for w in "The fence is painted, and I will tell you all about it, word by word, for as long as that takes.".split_inclusive(' ') {
            if sink.should_stop() {
                return Err(ModelError::Stopped);
            }
            sink.delta(w);
            text.push_str(w);
            std::thread::sleep(Duration::from_millis(100));
        }
        Ok(Outcome { text, finish: Some("stop".into()), model: req.model.clone(), ..Outcome::default() })
    }
}

/// Somebody at the window, until it is killed. `stop`: they press Stop; else the job comes to its end.
fn window(home: PathBuf, stop: bool) {
    let h = home.clone();
    std::thread::spawn(move || {
        while there(&h).is_none_or(|t| t[0] == 0) {
            std::thread::sleep(Duration::from_millis(5));
        }
        std::fs::write(h.join("said"), "").unwrap();
        // (nothing but this looks on: the first file without it is the last one there is)
        while there(&h).is_none_or(|t| t[0] > 0) {
            std::thread::yield_now();
        }
        // SAFETY: our own process, which is to be gone now
        unsafe { libc::kill(libc::getpid(), libc::SIGKILL) };
    });
    let (h, mut typed, mut stopped) = (home.clone(), false, false);
    glib::timeout_add_local(Duration::from_millis(50), move || {
        let Some((_, on)) = on_screen() else { return glib::ControlFlow::Continue };
        let Some(b) = on.iter().find(|w| w.has_css_class("stopbtn")).cloned().and_downcast::<gtk::Button>() else { return glib::ControlFlow::Continue };
        if !typed {
            if !on.iter().filter_map(|w| w.downcast_ref::<gtk::Label>()).any(|l| l.text().contains("The fence is")) {
                return glib::ControlFlow::Continue;
            }
            if let Some(input) = on.iter().find_map(|w| w.downcast_ref::<gtk::TextView>()) {
                input.buffer().set_text(&if stop { WORDS.to_string() } else { format!("/plan {WORDS}") });
                press(input.upcast_ref(), gdk::Key::Return, gdk::ModifierType::empty());
                typed = true;
            }
        } else if stop && !stopped && h.join("said").exists() {
            stopped = true;
            b.emit_clicked();
        }
        glib::ControlFlow::Continue
    });
    chuck_ui::run(chuck_ui::Options { model: Some(std::sync::Arc::new(Slow)), folder: Some(home.join("proj")), send: Some("paint the fence".into()),
                                      shot: Some((home.join("end.png"), 100_000)), width: 1000, height: 800, ..Default::default() });
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    if let Some(how) = std::env::var_os("CHUCK_UNREAD") {
        return window(PathBuf::from(std::env::var_os("HOME").unwrap()), how == "stop");
    }
    for how in ["stop", "end"] {
        let home = std::env::temp_dir().join(format!("chuck-unread-{how}-{}", std::process::id()));
        std::fs::create_dir_all(home.join("proj")).unwrap();
        let mut c = std::process::Command::new(std::env::current_exe().unwrap()).env("CHUCK_UNREAD", how)
            .env("HOME", &home).env("XDG_CONFIG_HOME", home.join(".config")).env("XDG_DATA_HOME", home.join(".local/share"))
            .env("XDG_CACHE_HOME", home.join(".cache")).env("XDG_RUNTIME_DIR", &home).env("GTK_A11Y", "none").spawn().unwrap();
        // (it is over in a few seconds; a busy computer gets its time)
        let ended = (0..2400).find_map(|_| {
            std::thread::sleep(Duration::from_millis(50));
            c.try_wait().unwrap()
        });
        if ended.is_none() {
            let _ = c.kill();
            let _ = c.wait();
        }
        assert!(ended.is_some_and(|s| !s.success()), "{how}: the words never left the conversation: {:?}", there(&home));
        let [_, asked, box_] = there(&home).unwrap();
        assert_eq!(asked + box_, 1, "{how}: said and never read, and now it is asked {asked} times and in the box {box_} times");
        let _ = std::fs::remove_dir_all(&home);
    }
    println!("unread: ok");
}
