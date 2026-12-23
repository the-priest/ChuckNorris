//! A reply that grows as it is written looks, at every step, as one drawn at
//! once; and stopping it keeps what was written. Needs a display (`xvfb-run`).

use adw::prelude::*;
use chuck_model::{ChatModel, ChatRequest, ModelError, Outcome, Sink};
use gtk::glib;
use std::cell::Cell;
use std::fmt::Write;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

/// All there is to see in `w`, as text.
fn dump(w: &gtk::Widget, depth: usize, out: &mut String) {
    let _ = write!(out, "{}{} {:?} {:?} {}", " ".repeat(depth), w.type_().name(), w.css_classes(), w.direction(), w.margin_top());
    if let Some(l) = w.downcast_ref::<gtk::Label>() {
        let _ = write!(out, " {:?} {} {}", l.label(), l.width_chars(), l.max_width_chars());
    }
    if let Some(g) = w.parent().and_downcast::<gtk::Grid>() {
        let _ = write!(out, " at {:?}", g.query_child(w));
    }
    out.push('\n');
    // (a grid's cells in their places, whatever order they came in)
    let mut children: Vec<gtk::Widget> = std::iter::successors(w.first_child(), |c| c.next_sibling()).collect();
    if let Some(g) = w.downcast_ref::<gtk::Grid>() {
        children.sort_by_key(|c| (g.query_child(c).1, g.query_child(c).0));
    }
    for c in children {
        dump(&c, depth + 1, out);
    }
}

fn seen(grows: &[&str]) -> String {
    let mut s = String::new();
    dump(&chuck_ui::drawn(grows), 0, &mut s);
    s
}

const REPLY: &str = "# Plan\n\nFirst **this**, then `that`:\n\n- one\n- two with `code` and\n  a second line\n  - deeper\n- three\n\n1. a\n2. b\n\n\
> quoted\n> twice\n\n| name | size |\n|---|---:|\n| a.txt | 12 |\n| *b* | 3 \\| 4 |\n| long words that need to be wrapped somewhere | x |\n\n\
```rust\nfn main() {\n    println!(\"hi\");\n}\n```\nafter it\n\n---\n\n| a | b | c | d | e | f | g | h | i | j | k | l | m | n | o | p | q | r | s | t |\n\
|-|-|-|-|-|-|-|-|-|-|-|-|-|-|-|-|-|-|-|-|\n| 1 | 2 | 3 | 4 |\n| 5 | 6 |\n\n- مرحبا\n- [x] done\n\nThe end <b>isn't</b> bold & fine.";

/// Says some words, then goes on for as long as it is let.
struct Endless;
impl ChatModel for Endless {
    fn chat(&self, _: &ChatRequest, sink: &mut dyn Sink) -> Result<Outcome, ModelError> {
        for i in 0..2000 {
            if sink.should_stop() {
                return Err(ModelError::Stopped);
            }
            sink.delta(&format!("Sentence {i} of a long answer. "));
            std::thread::sleep(Duration::from_millis(20));
        }
        Ok(Outcome::default())
    }
}

fn texts(w: &gtk::Widget) -> Vec<String> {
    let mut found: Vec<String> = w.downcast_ref::<gtk::Label>().filter(|l| l.is_mapped()).map(|l| l.text().to_string()).into_iter().collect();
    let mut next = w.first_child();
    while let Some(c) = next {
        next = c.next_sibling();
        found.extend(texts(&c));
    }
    found
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-growing-{}", std::process::id()));
    std::fs::create_dir_all(home.join("demo")).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    adw::init().unwrap();
    // letter by letter, and in bigger pieces: what is there is what would be drawn at once
    let ends: Vec<usize> = REPLY.char_indices().map(|c| c.0).skip(1).chain([REPLY.len()]).collect();
    for step in [1, 7, 40] {
        let mut grows: Vec<&str> = vec![];
        for (i, e) in ends.iter().enumerate() {
            if i % step == 0 || i + 1 == ends.len() {
                grows.push(&REPLY[..*e]);
            }
        }
        for n in (1..=grows.len()).filter(|n| step > 1 || n % 9 == 0 || *n == grows.len()) {
            // (the last few are enough: each was the last of a shorter one)
            let (grown, once) = (seen(&grows[n.saturating_sub(12)..n]), seen(&grows[n - 1..n]));
            assert!(grown == once, "after {:?}\n--- grown\n{grown}\n--- at once\n{once}", grows[n - 1]);
        }
        assert_eq!(seen(&grows), seen(&[REPLY]));
    }
    // it may also become shorter, or another (asked again after it went round in circles)
    assert_eq!(seen(&[REPLY, "Sorry.\n\n- a", "Sorry."]), seen(&["Sorry."]));

    let (done, turns) = (Rc::new(Cell::new(false)), Cell::new(0));
    let d2 = done.clone();
    glib::timeout_add_local(Duration::from_millis(100), move || {
        turns.set(turns.get() + 1);
        assert!(turns.get() < 200, "it never stopped");
        let Some(win) = gtk::Window::list_toplevels().into_iter().filter_map(|w| w.downcast::<adw::ApplicationWindow>().ok()).find(|w| w.is_visible()) else { return glib::ControlFlow::Continue };
        let t = texts(win.upcast_ref());
        if !t.iter().any(|t| t == "You stopped it.") {
            return glib::ControlFlow::Continue;
        }
        let said = t.iter().find(|t| t.starts_with("Sentence 0 of a long answer.")).expect("what was written is still there");
        assert!(said.contains("Sentence 9 of"), "{said}");
        d2.set(true);
        win.close();
        glib::ControlFlow::Break
    });
    chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(Endless)), folder: Some(home.join("demo")), send: Some("tell me everything".into()),
                                      then: vec![(2000, "stop".into())], shot: Some((home.join("end.png"), 60_000)), width: 1200, height: 860, ..Default::default() });
    assert!(done.get(), "it was looked at");
    // and the next message is answered knowing it
    let chats = std::fs::read_dir(home.join(".local/share/chucknorris/fleet-chats")).unwrap().flatten()
        .map(|f| std::fs::read_to_string(f.path()).unwrap()).collect::<String>();
    let v: serde_json::Value = serde_json::from_str(&chats).unwrap();
    let last = v["history"].as_array().unwrap().last().unwrap()[1].as_str().unwrap().to_string();
    assert!(last.starts_with("Sentence 0 of") && last.contains("You stopped it."), "{last}");
    let _ = std::fs::remove_dir_all(home);
    println!("growing: ok");
}
