//! What is see-through is painted into a picture of its own first, and of something very tall that takes more room than
//! many a graphics card has: GTK ends the program then. So whatever comes in, opens or melts, however long it is, only
//! what is near the window is painted that way. Needs a display (`xvfb-run`).

mod hands;

use chuck_model::Scripted;
use gtk::{glib, gsk, prelude::*};
use hands::{on_screen, words};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

/// Every see-through picture in it, by how tall it is.
fn pictures(n: &gsk::RenderNode, out: &mut Vec<f32>) {
    if let Some(o) = n.downcast_ref::<gsk::OpacityNode>() {
        out.push(o.bounds().height());
        return pictures(&o.child(), out);
    }
    if let Some(c) = n.downcast_ref::<gsk::ContainerNode>() {
        return (0..c.n_children()).for_each(|i| pictures(&c.child(i), out));
    }
    let child = n.downcast_ref::<gsk::ClipNode>().map(|c| c.child()).or_else(|| n.downcast_ref::<gsk::TransformNode>().map(|c| c.child()))
        .or_else(|| n.downcast_ref::<gsk::RoundedClipNode>().map(|c| c.child())).or_else(|| n.downcast_ref::<gsk::DebugNode>().map(|c| c.child()));
    if let Some(c) = child {
        pictures(&c, out);
    }
}

fn button(what: &str) -> Option<gtk::Button> {
    on_screen()?.1.into_iter().filter(|w| w.is_mapped()).filter_map(|w| w.downcast::<gtk::Button>().ok()).find(|b| words(b.upcast_ref()).contains(what))
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-seethrough-{}", std::process::id()));
    std::fs::create_dir_all(home.join("demo")).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    let long = |what: &str| (0..900).map(|i| format!("{what} {i}\n\n")).collect::<String>();
    let session = |send: Option<String>, back: Option<std::path::PathBuf>, busy: u64| {
        let (tallest, looked, done, was) = (Rc::new(Cell::new(0f32)), Rc::new(Cell::new(0)), Rc::new(Cell::new(false)), Rc::new(RefCell::new("the start")));
        let (t2, l2, d2, w2, first) = (tallest.clone(), looked.clone(), done.clone(), was.clone(), send.is_some());
        let (mut step, mut waited, mut beat, mut hung) = (0, 0, 0u32, false);
        glib::timeout_add_local(Duration::from_millis(15), move || {
            // (a computer with too much to do: what is written comes in one go then, while its first words still come in)
            beat += 1;
            if beat % 8 == 0 {
                std::thread::sleep(Duration::from_millis(busy));
            }
            let Some((win, on)) = on_screen() else { return glib::ControlFlow::Continue };
            // (each picture of the window, as it is painted)
            if !std::mem::replace(&mut hung, true) {
                let (t, l, w, win) = (t2.clone(), l2.clone(), w2.clone(), win.clone());
                win.clone().frame_clock().unwrap().connect_after_paint(move |_| {
                    let p = gtk::WidgetPaintable::new(Some(&win));
                    let s = gtk::Snapshot::new();
                    p.current_image().snapshot(&s, win.width() as f64, win.height() as f64);
                    let mut all = Vec::new();
                    if let Some(n) = s.to_node() {
                        pictures(&n, &mut all);
                    }
                    l.set(l.get() + all.len());
                    let tall = all.iter().copied().fold(0.0, f32::max);
                    if tall > t.get() {
                        t.set(tall);
                        println!("{}: one {tall} px tall", w.borrow());
                    }
                });
            }
            waited += 1;
            assert!(waited < 2500, "step {step} never came: {:?}", on.iter().filter(|w| w.is::<gtk::Label>() && w.is_mapped()).map(words).map(|w| w.chars().take(60).collect::<String>()).collect::<Vec<_>>());
            let (go, what) = match (first, step) {
                // (at once, while it still comes in)
                (true, 0) => (button("Show all").map(|b| b.emit_clicked()).is_some(), "a long message, all of it shown as it comes in"),
                (true, 1) => (button("seq 1 4000").filter(|_| on.iter().any(|w| w.is::<gtk::Label>() && words(w).contains("There you are"))).map(|b| b.emit_clicked()).is_some(), "what a command said, opened"),
                (true, 2) => (waited > 40 && button("seq 1 4000").map(|b| b.emit_clicked()).is_some(), "and closed"),
                (false, 0) => (button("Show all").is_some(), "a long conversation, opened again"),
                _ => {
                    if waited > 60 {
                        d2.set(true);
                        hands::close(&win);
                        return glib::ControlFlow::Break;
                    }
                    (false, "")
                }
            };
            if go {
                w2.replace(what);
                (step, waited) = (step + 1, 0);
            }
            glib::ControlFlow::Continue
        });
        let model = Scripted::new().replies([format!("{}\n```bash\nseq 1 4000\n```\n```bash\necho second\n```", (0..300).map(|i| format!("I look at number {i}.\n\n")).collect::<String>()), format!("There you are.\n\n{}", (0..150).map(|i| format!("Number {i} is right.\n\n")).collect::<String>())]);
        chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(model)), folder: Some(home.join("demo")), send, back, shot: Some((home.join("end.png"), 200_000)), width: 1200, height: 700, ..Default::default() });
        assert!(done.get(), "it stopped half-way");
        println!("{} see-through pictures, the tallest {} px", looked.get(), tallest.get());
        assert!(looked.get() > 0, "nothing was seen that comes in softly");
        assert!(tallest.get() <= 3.0 * 700.0 + 60.0, "a picture of {} px, for a window of 700", tallest.get());
    };
    for busy in [0, 70, 160] {
        session(Some(long("line")), None, busy);
    }
    let kept = std::fs::read_dir(home.join(".local/share/chucknorris/fleet-chats")).unwrap().flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "json")).unwrap();
    session(None, Some(kept), 0);
    let _ = std::fs::remove_dir_all(home);
    println!("nothing see-through is much taller than the window: ok");
}
