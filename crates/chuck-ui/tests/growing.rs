//! A reply that grows as it is written looks, at every step, as one drawn at
//! once; and stopping it keeps what was written. Needs a display (`xvfb-run`).

use adw::prelude::*;
use chuck_model::{ChatModel, ChatRequest, ModelError, Outcome, Sink};
use gtk::glib;
use serde_json::json;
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
            sink.delta(&format!("Sentence {i} of a long answer. {}", if i % 5 == 4 { "\n\n" } else { "" }));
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

fn find(w: &gtk::Widget, is: &dyn Fn(&gtk::Widget) -> bool) -> Option<gtk::Widget> {
    if is(w) {
        return Some(w.clone());
    }
    std::iter::successors(w.first_child(), |c| c.next_sibling()).find_map(|c| find(&c, is))
}

fn top_of(win: &adw::ApplicationWindow, text: &str) -> Option<f64> {
    let l = find(win.upcast_ref(), &|w| w.downcast_ref::<gtk::Label>().is_some_and(|l| l.text().starts_with(text)))?;
    l.compute_point(win, &gtk::graphene::Point::zero()).map(|p| p.y() as f64)
}

fn bar(win: &adw::ApplicationWindow) -> gtk::Adjustment {
    find(win.upcast_ref(), &|w| w.has_css_class("chat-scroll")).and_downcast::<gtk::ScrolledWindow>().unwrap().vadjustment()
}

/// Reading further up while it writes on, with a slow finger on the touchpad.
fn scrolling(win: &adw::ApplicationWindow, turn: u32, off: &Rc<Cell<Option<f64>>>) {
    let bar = bar(win);
    let below = bar.upper() - bar.page_size() - bar.value();
    match turn {
        60 => {
            assert!(bar.upper() > bar.page_size() + 300.0, "long enough to scroll");
            assert!(below < 40.0, "it follows: {below} px below");
        }
        // 4 px at a time: slower than it writes
        70 => {
            let (n, bar) = (Cell::new(0), bar.clone());
            glib::timeout_add_local(Duration::from_millis(16), move || {
                bar.set_value(bar.value() - 4.0);
                n.set(n.get() + 1);
                if n.get() < 60 { glib::ControlFlow::Continue } else { glib::ControlFlow::Break }
            });
        }
        85 => {
            assert!(below > 200.0, "it was pulled back down: {below} px below");
            off.set(Some(bar.value()));
        }
        95 => {
            assert_eq!(off.get(), Some(bar.value()), "what you read stays where it is");
            let b = find(win.upcast_ref(), &|w| w.has_css_class("jump-btn")).and_downcast::<gtk::Button>().unwrap();
            assert!(b.is_visible(), "a way back down");
            b.emit_clicked();
        }
        100 => {
            assert!(below < 40.0, "and it follows again: {below} px below");
            bar.set_value(0.0);
        }
        // the earlier parts come above, and nothing moves
        105 => {
            off.set(Some(top_of(win, "message 520 ").expect("the first one shown")));
            let more = |w: &gtk::Widget| w.downcast_ref::<gtk::Button>().is_some_and(|b| b.label().is_some_and(|l| l == "Show 520 earlier"));
            find(win.upcast_ref(), &more).and_downcast::<gtk::Button>().expect("a way to the earlier ones").emit_clicked();
        }
        110 => {
            assert!(bar.value() > 2000.0, "400 more above: {}", bar.value());
            let now = top_of(win, "message 520 ").unwrap();
            assert!((off.get().unwrap() - now).abs() < 2.0, "it moved from {:?} to {now}", off.get());
            let chat = find(win.upcast_ref(), &|w| w.has_css_class("chat-scroll")).unwrap();
            let shown: Vec<usize> = texts(&chat).iter().filter_map(|t| t.strip_prefix("message ")?.split(' ').next()?.parse().ok()).collect();
            let odd = shown.iter().zip(120..600).position(|(a, b)| *a != b);
            assert!(shown.len() == 480 && odd.is_none(), "{} shown, not each once in order: {:?}", shown.len(), odd.map(|i| &shown[i..(i + 6).min(shown.len())]));
            assert!(texts(win.upcast_ref()).iter().any(|t| t.starts_with("Show 120 earlier")));
            assert!(texts(win.upcast_ref()).iter().any(|t| t.contains("Sentence 400 of")), "the answer goes on");
        }
        _ => {}
    }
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

    // (a long talk is there already)
    let entries: Vec<_> = (0..600).map(|i| match i % 2 {
        0 => json!({"k": "user", "text": format!("message {i} from you")}),
        _ => json!({"k": "lead", "text": format!("message {i} from me"), "model": "m"}),
    }).collect();
    let key = chuck_store::checkpoint::sha1_hex(home.join("demo").to_string_lossy().as_bytes());
    let data = home.join(".local/share/chucknorris/fleet-chats");
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join(format!("{}.json", &key[..16])), json!({"folder": home.join("demo"), "history": [], "entries": entries}).to_string()).unwrap();

    let (done, turns, off) = (Rc::new(Cell::new(false)), Cell::new(0), Rc::new(Cell::new(None)));
    let (ended, page) = (std::cell::OnceCell::new(), Cell::new(0.0));
    let d2 = done.clone();
    glib::timeout_add_local(Duration::from_millis(100), move || {
        turns.set(turns.get() + 1);
        assert!(turns.get() < 400, "it never stopped");
        let Some(win) = gtk::Window::list_toplevels().into_iter().filter_map(|w| w.downcast::<adw::ApplicationWindow>().ok()).find(|w| w.is_visible()) else { return glib::ControlFlow::Continue };
        scrolling(&win, turns.get(), &off);
        let t = texts(win.upcast_ref());
        if !t.iter().any(|t| t == "You stopped it.") {
            return glib::ControlFlow::Continue;
        }
        for n in [0, 90] {
            assert!(t.iter().any(|t| t.contains(&format!("Sentence {n} of a long answer."))), "what was written is still there");
        }
        // (what was sent while reading further up brought the end back in sight)
        assert!(t.iter().any(|t| t == "shorter, please"));
        // it stays in sight when the message box takes more room
        let since = turns.get() - *ended.get_or_init(|| turns.get());
        let bar = bar(&win);
        let below = bar.upper() - bar.page_size() - bar.value();
        match since {
            0..5 => return glib::ControlFlow::Continue,
            5 => {
                assert!(below < 2.0, "the end is in sight: {below} px below");
                page.set(bar.page_size());
                let input = find(win.upcast_ref(), &|w| w.is::<gtk::TextView>() && w.is_mapped()).and_downcast::<gtk::TextView>().expect("the message box");
                input.buffer().set_text("one\ntwo\nthree\nfour\nfive");
                return glib::ControlFlow::Continue;
            }
            6..12 => return glib::ControlFlow::Continue,
            _ => {
                assert!(bar.page_size() < page.get() - 20.0, "the box grew");
                assert!(below < 2.0, "the end is still in sight: {below} px below");
            }
        }
        d2.set(true);
        win.close();
        glib::ControlFlow::Break
    });
    chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(Endless)), folder: Some(home.join("demo")), send: Some("tell me everything".into()),
                                      then: vec![(12_500, "say shorter, please".into()), (14_000, "stop".into())], shot: Some((home.join("end.png"), 60_000)), width: 1200, height: 860, ..Default::default() });
    assert!(done.get(), "it was looked at");
    // and the next message is answered knowing it
    let chats = std::fs::read_dir(&data).unwrap().flatten()
        .map(|f| std::fs::read_to_string(f.path()).unwrap()).collect::<String>();
    let v: serde_json::Value = serde_json::from_str(&chats).unwrap();
    let last = v["history"].as_array().unwrap().last().unwrap()[1].as_str().unwrap().to_string();
    assert!(last.starts_with("Sentence 0 of") && last.contains("You stopped it."), "{last}");
    let _ = std::fs::remove_dir_all(home);
    println!("growing: ok");
}
