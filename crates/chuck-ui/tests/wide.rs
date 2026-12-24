//! A conversation with every sort of thing that could be too wide for the
//! window, opened again: nothing pushes the window apart, nothing takes long
//! to draw, and nothing is selected. And the same once more with twenty times
//! as much of each: words, cells and titles of up to 80,000 letters.
//! Needs a display (`xvfb-run`).

mod hands;

use adw::prelude::*;
use gtk::glib;
use serde_json::json;
use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

/// How much of the window's width a conversation may insist on.
const MOST: i32 = 420;

fn all(w: &gtk::Widget, class: &str) -> Vec<gtk::Widget> {
    let mut found = if w.has_css_class(class) { vec![w.clone()] } else { vec![] };
    let mut next = w.first_child();
    while let Some(c) = next {
        next = c.next_sibling();
        found.extend(all(&c, class));
    }
    found
}

fn labels(w: &gtk::Widget) -> Vec<gtk::Label> {
    let mut found: Vec<gtk::Label> = w.downcast_ref::<gtk::Label>().cloned().into_iter().collect();
    let mut next = w.first_child();
    while let Some(c) = next {
        next = c.next_sibling();
        found.extend(labels(&c));
    }
    found
}

/// The widest thing in there, down to what it is made of.
fn culprit(w: &gtk::Widget) -> String {
    let mut next = w.first_child();
    while let Some(c) = next {
        if c.is_visible() && c.measure(gtk::Orientation::Horizontal, -1).0 > MOST {
            return format!("{} > {}", w.type_().name(), culprit(&c));
        }
        next = c.next_sibling();
    }
    let mut least: Vec<(i32, String)> = std::iter::successors(w.first_child(), |c| c.next_sibling()).filter(|c| c.is_visible())
        .map(|c| (c.measure(gtk::Orientation::Horizontal, -1).0, format!("{:?}", c.css_classes()))).collect();
    least.sort();
    let says = labels(w).first().map(|l| l.text().chars().take(60).collect::<String>()).unwrap_or_default();
    format!("{} {:?} ({}): {says:?}", w.type_().name(), w.css_classes(), w.measure(gtk::Orientation::Horizontal, -1).0) + &format!(" made of {:?}", least.iter().rev().take(3).collect::<Vec<_>>())
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let twenty = std::env::args().any(|a| a == "twenty");
    // (both at the same time)
    let more = (!twenty).then(|| std::process::Command::new(std::env::current_exe().unwrap()).arg("twenty").spawn().unwrap());
    let home = std::env::temp_dir().join(format!("chuck-wide-{}", std::process::id()));
    let proj = home.join("code/demo");
    std::fs::create_dir_all(&proj).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    let long = |s: &str, n: usize| s.repeat(if twenty && n > 30 { n * 20 } else { n });
    let table = |cols: usize, cell: &str| format!("|{}\n|{}\n{}", long(" name |", cols), long("---|", cols), long(&format!("|{}\n", long(&format!(" {cell} |"), cols)), 5));
    let replies = [
        table(30, "x"), table(12, "a few words here"), table(2, &long("c", 700)), table(3, &long("two words ", 60)),
        format!("```python\nx = '{}'\n```", long("y", 4000)), format!("and {}", long("z", 2000)), format!("# {}\n\n## {}", long("H", 700), long("word ", 200)),
        format!("- {}\n  - {}\n1. {}", long("l", 900), long("m", 900), long("n", 900)), format!("> {}\n>> two\n> back", long("q", 900)),
        format!("`{}` or https://example.org/{} or [a link](https://example.org/{})", long("k", 900), long("u", 900), long("v", 900)), format!("$${}$$", long("x_{1}+", 300)),
        "مرحبا بك\n\n- أولا\n- ثانيا".into(), "\n\n \n".into(),
    ];
    let mut entries = vec![json!({"k": "user", "text": long("W", 3000)})];
    for r in &replies {
        entries.push(json!({"k": "user", "text": "and now?"}));
        entries.push(json!({"k": "lead", "text": r, "model": "m"}));
    }
    let w = long("w", 900);
    entries.extend([
        json!({"k": "did", "tool": "bash", "arg": long("cd /path/", 100), "ok": false, "summary": long("boom ", 200), "out": w}),
        json!({"k": "note", "kind": "warn", "text": w}), json!({"k": "card", "kind": w, "class": "done-card", "text": w}),
        json!({"k": "paused", "head": w, "text": w}), json!({"k": "handoff", "request": w}),
        json!({"k": "browser", "url": w, "title": w, "size": [1280, 800], "ms": 3, "engine": "Chrome", "errors": [w], "failed": [w], "warnings": [w], "steps": [w], "refused": [w], "shot": null, "look": w}),
        json!({"k": "videos", "query": w, "items": [{"title": w, "url": "https://example.org/v", "thumb": null, "length": w}]}),
        json!({"k": "gallery", "query": w, "items": [{"path": "/none", "src": "s", "page": w, "title": w}]}),
        json!({"k": "user", "text": " \n\n "}), json!({"k": "user", "text": "a\u{202e}b \u{1b}[31mred\u{1b}[0m \u{7}bell"}),
    ]);
    let n = entries.len();
    let key = chuck_store::checkpoint::sha1_hex(proj.to_string_lossy().as_bytes());
    let data = chuck_store::ledger::data_dir().join("fleet-chats");
    std::fs::create_dir_all(&data).unwrap();
    let back = data.join(format!("{}.json", &key[..16]));
    std::fs::write(&back, json!({"folder": proj, "history": [], "entries": entries}).to_string()).unwrap();

    let (done, turn, t0) = (Rc::new(Cell::new(false)), Cell::new(0), Instant::now());
    let d2 = done.clone();
    glib::timeout_add_local(Duration::from_millis(100), move || {
        let Some(win) = gtk::Window::list_toplevels().into_iter().filter_map(|w| w.downcast::<adw::ApplicationWindow>().ok()).find(|w| w.is_visible()) else { return glib::ControlFlow::Continue };
        turn.set(turn.get() + 1);
        if turn.get() < 8 {
            return glib::ControlFlow::Continue;
        }
        // (what it cost, not what else the computer was at)
        let mut cost = libc::timespec { tv_sec: 0, tv_nsec: 0 };
        unsafe { libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, &mut cost) };
        let took = Duration::from_secs(cost.tv_sec as u64).min(t0.elapsed());
        assert!(took < Duration::from_secs(if twenty { 45 } else { 15 }), "{n} things took {took:?} to draw");
        let chat = all(win.upcast_ref(), "chat-scroll").remove(0);
        let shown = labels(&chat);
        assert!(shown.len() > 40, "the conversation is there: {}", shown.len());
        // (GtkScrolledWindow: the conversation is as wide as it insists on)
        // (420 is as narrow as the window itself gets)
        let min = chat.measure(gtk::Orientation::Horizontal, -1).0;
        assert!(min <= MOST, "the conversation can't be narrower than {min}: {}", culprit(&chat));
        let every: Vec<gtk::Widget> = shown.iter().map(|l| l.clone().upcast()).collect();
        assert_eq!(hands::wordy(&every), None, "a line has no more in it than can be seen of it");
        for l in &shown {
            assert!(l.selection_bounds().is_none(), "nothing is selected: {:?}", l.text().chars().take(40).collect::<String>());
            assert!(!l.text().contains(['\u{202e}', '\u{1b}', '\u{7}']), "{:?}", l.text());
        }
        assert!(shown.iter().any(|l| l.text() == "ab red bell"));
        assert!(all(&chat, "user-bubble").iter().all(|b| labels(b).iter().any(|l| !l.text().trim().is_empty())), "no empty bubble");
        d2.set(true);
        win.close();
        glib::ControlFlow::Break
    });
    chuck_ui::run(chuck_ui::Options { model: Some(std::sync::Arc::new(chuck_model::Scripted::new())), folder: Some(proj.clone()),
                                      shot: Some((home.join("end.png"), if twenty { 240_000 } else { 60_000 })), width: 1200, height: 860, back: Some(back), ..Default::default() });
    assert!(done.get(), "it was looked at");
    let _ = std::fs::remove_dir_all(home);
    if let Some(mut m) = more {
        assert!(m.wait().unwrap().success(), "with twenty times as much of each");
    }
    println!("wide things{}: ok", if twenty { ", twenty times" } else { "" });
}
