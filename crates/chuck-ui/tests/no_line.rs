//! The internet is away for a moment in the middle of a job. Chuck sees to that himself: it stands beside the clock while it
//! lasts, and nothing of it is left in the conversation. Needs a display (`xvfb-run`).

mod hands;

use adw::prelude::*;
use chuck_model::{ChatModel, ChatRequest, ModelError, Notice, Outcome, Scripted, Sink};
use gtk::glib;
use hands::{complaints, on_screen, root};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// (and what stands on the screen was seen: a busy computer takes its time to show it)
struct Away(Scripted, Arc<AtomicBool>);

impl ChatModel for Away {
    fn chat(&self, r: &ChatRequest, sink: &mut dyn Sink) -> Result<Outcome, ModelError> {
        for attempt in 1..=3 {
            sink.notice(Notice::Retrying { attempt, why: "its address can't be found".into() });
            std::thread::sleep(Duration::from_millis(700));
        }
        let t0 = Instant::now();
        while !self.1.load(Ordering::SeqCst) && t0.elapsed() < Duration::from_secs(20) {
            std::thread::sleep(Duration::from_millis(50));
        }
        self.0.chat(r, sink)
    }
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-noline-{}", std::process::id()));
    std::fs::create_dir_all(home.join("proj")).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")), ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    let now = Arc::new(Mutex::new("the start".to_string()));
    let wrong = complaints(&now);
    let (told, done) = (Arc::new(AtomicBool::new(false)), Rc::new(Cell::new(false)));
    let (t2, d2, t0) = (told.clone(), done.clone(), Instant::now());
    glib::timeout_add_local(Duration::from_millis(60), move || {
        assert!(t0.elapsed() < Duration::from_secs(40), "it never came to an end");
        let Some((_, on)) = on_screen().filter(|_| root().is_some()) else { return glib::ControlFlow::Continue };
        let said: Vec<String> = on.iter().filter(|w| w.is_mapped()).filter_map(|w| w.downcast_ref::<gtk::Label>()).map(|l| l.text().to_string()).collect();
        assert!(!said.iter().any(|t| t.contains("Trying again (") || t.contains("address can't")), "it is in the conversation: {said:#?}");
        if said.iter().any(|t| t.contains("No internet just now, trying again")) { t2.store(true, Ordering::SeqCst) }
        if said.iter().any(|t| t.contains("There it is.")) {
            d2.set(!said.iter().any(|t| t.contains("No internet")));
            if let Some(w) = root() { w.close() }
            return glib::ControlFlow::Break;
        }
        glib::ControlFlow::Continue
    });
    chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(Away(Scripted::new().replies(["There it is."]), told.clone()))), folder: Some(home.join("proj")), send: Some("where is it?".into()), width: 1100, height: 760, ..Default::default() });
    assert!(told.load(Ordering::SeqCst), "it wasn't said while it lasted");
    assert!(done.get(), "it was still said when it was over");
    let wrong = wrong.lock().unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let _ = std::fs::remove_dir_all(&home);
    println!("away for a moment, said beside the clock, and nothing left of it: ok");
}
