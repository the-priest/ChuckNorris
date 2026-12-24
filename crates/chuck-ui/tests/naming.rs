//! Files are named by hand: an @ brings up what is in the folder, letters narrow it down, Enter and Tab take one, and
//! what is in it goes along with the words. Needs a display (`xvfb-run`).

mod hands;

use adw::prelude::*;
use chuck_model::Scripted;
use gtk::{gdk, glib};
use hands::{all, complaints, on_screen, press, words};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type On = Vec<gtk::Widget>;

fn of<T: IsA<gtk::Widget>>(on: &On, is: impl Fn(&T) -> bool) -> Option<T> {
    on.iter().filter_map(|w| w.downcast_ref::<T>()).find(|w| is(w)).cloned()
}

/// What is done, and what is to be seen before the next is done: (its name, do it or say what is missing).
type Step = (&'static str, Box<dyn Fn(&gtk::Window, &On) -> Result<(), String>>);

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-naming-{}", std::process::id()));
    let proj = home.join("code/demo");
    std::fs::create_dir_all(&proj).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    for (f, t) in [("src/main.rs", "fn main() { sail(); }\n"), ("src/lib.rs", ""), ("src/deep/lemma.rs", ""), ("domain.txt", ""), ("node_modules/x/index.js", ""), ("notes for me.md", "")] {
        std::fs::create_dir_all(proj.join(f).parent().unwrap()).unwrap();
        std::fs::write(proj.join(f), t).unwrap();
        if !f.starts_with("notes") {
            std::fs::File::options().write(true).open(proj.join(f)).unwrap().set_modified(std::time::SystemTime::now() - Duration::from_secs(900)).unwrap();
        }
    }
    let asked: Arc<Mutex<Vec<String>>> = Arc::default();
    let a = asked.clone();
    let model = Scripted::new().respond(move |r| {
        a.lock().unwrap().push(r.messages.last().and_then(|m| m["content"].as_str()).unwrap_or("").to_string());
        "All right.".into()
    });
    let now = Arc::new(Mutex::new(String::new()));
    let wrong = complaints(&now);

    let want = |c: bool, what: &str| if c { Ok(()) } else { Err(what.to_string()) };
    let a2 = asked.clone();
    let input = |on: &On| of(on, |t: &gtk::TextView| t.is_editable());
    // (the list is only for a box one is typing in; other tests' windows may have taken the keyboard)
    let type_in = move |w: &gtk::Window, on: &On, t: &str| {
        let i = input(on).ok_or("the box")?;
        if !i.has_focus() {
            w.present();
            i.grab_focus();
            return Err("the keyboard".to_string());
        }
        i.buffer().set_text(t);
        Ok(())
    };
    let list = |on: &On| of(on, |l: &gtk::ListBox| l.has_css_class("suggest"));
    let text = move |on: &On| input(on).map(|i| { let b = i.buffer(); b.text(&b.start_iter(), &b.end_iter(), false).to_string() }).unwrap_or_default();
    // (what the list shows, row by row)
    let shown = move |on: &On| list(on).map(|l| std::iter::successors(l.first_child(), |c| c.next_sibling()).map(|r| words(&r)).collect::<Vec<_>>()).unwrap_or_default();
    let key = move |on: &On, k: gdk::Key| input(on).map(|i| press(i.upcast_ref(), k, gdk::ModifierType::empty())).ok_or("the box".to_string());
    let steps: Vec<Step> = vec![
        // (`chuck src "notes for me.md"`, or "Ask Chuck" on them in a file manager)
        ("the files it was opened with stand in the box", Box::new(move |_, on| want(text(on) == "@src/ @\"notes for me.md\" ", &text(on)))),
        ("an @ brings up the newest files", Box::new(move |w, on| {
            let l = shown(on);
            if l.is_empty() { return type_in(w, on, "look at @").and(Err("the list".into())) }
            want(l.len() == 5 && l[0].contains("notes for me.md") && !l.iter().any(|r| r.contains("index.js")), &format!("the files, the newest first: {l:?}"))?;
            type_in(w, on, "look at @ma")
        })),
        ("letters narrow it down, and Enter takes one", Box::new(move |_, on| {
            let l = shown(on);
            want(l.len() == 3 && l[0].contains("main.rs") && l[0].contains("src"), &format!("main.rs and where it is: {l:?}"))?;
            key(on, gdk::Key::Return)?;
            want(text(on) == "look at @src/main.rs ", &format!("its name in the box: {:?}", text(on)))
        })),
        ("it is gone, and a mail address doesn't bring it back", Box::new(move |w, on| {
            want(list(on).is_none(), "the list gone")?;
            type_in(w, on, "write to me@ma")
        })),
        ("nor does it come where a name isn't being typed", Box::new(move |w, on| {
            want(list(on).is_none(), "no list")?;
            type_in(w, on, "is  right?")?;
            let b = input(on).ok_or("the box")?.buffer();
            b.insert(&mut b.iter_at_offset(3), "@note");
            b.place_cursor(&b.iter_at_offset(8));
            Ok(())
        })),
        ("in the middle of a sentence", Box::new(move |_, on| {
            // (the place of the cursor is told after the letters)
            let l = shown(on);
            if l.is_empty() { let b = input(on).ok_or("the box")?.buffer(); b.insert(&mut b.iter_at_offset(8), "s"); return Err("the list".into()); }
            key(on, gdk::Key::Tab)?;
            want(text(on) == "is @\"notes for me.md\" right?", &format!("a name with spaces, once: {:?}", text(on)))?;
            let b = input(on).ok_or("the box")?.buffer();
            want(b.cursor_position() == 22, &format!("the cursor behind it: {}", b.cursor_position()))
        })),
        ("a folder", Box::new(move |w, on| {
            if shown(on).is_empty() { return type_in(w, on, "what is in @sr").and(Err("the list".into())) }
            want(shown(on)[0].contains("src"), &format!("src: {:?}", shown(on)))?;
            key(on, gdk::Key::Tab)?;
            want(text(on) == "what is in @src/", &format!("on into it: {:?}", text(on)))
        })),
        ("shows what is in it", Box::new(move |_, on| {
            let l = shown(on);
            want(l.len() == 4 && l.iter().all(|r| r.contains("src")), &format!("four in there: {l:?}"))?;
            key(on, gdk::Key::Down)?;
            key(on, gdk::Key::Escape)
        })),
        ("Esc sends the list away, and only for this name", Box::new(move |w, on| {
            want(list(on).is_none() && text(on) == "what is in @src/", "the list gone, the words kept")?;
            let b = input(on).ok_or("the box")?.buffer();
            b.insert(&mut b.end_iter(), "m");
            want(list(on).is_none(), "still gone")?;
            type_in(w, on, "@deep")
        })),
        ("a name of its own again", Box::new(move |w, on| {
            if shown(on).is_empty() { return type_in(w, on, "and @src/deep/le").and(Err("the list".into())) }
            type_in(w, on, "read @src/main.rs")
        })),
        ("typed whole, Enter sends it", Box::new(move |_, on| {
            key(on, gdk::Key::Return)?;
            want(text(on).is_empty(), &format!("sent: {:?}", text(on)))
        })),
        ("and what is in it goes along", Box::new(move |_, on| {
            want(list(on).is_none(), "the list is gone")?;
            let a = a2.lock().unwrap();
            let said = a.first().ok_or("a request")?;
            want(said.starts_with("read @src/main.rs") && said.contains("fn main() { sail(); }"), said)?;
            want(on.iter().any(|w| w.downcast_ref::<gtk::Label>().is_some_and(|l| l.text() == "read @src/main.rs"
                && l.label().contains("/code/demo/src/main.rs\">@src/main.rs</a>"))), "what was said, and the file opens from there")
        })),
    ];
    let (count, at) = (steps.len(), Rc::new(Cell::new(0)));
    let (a3, n3, mut since, mut calm) = (at.clone(), now.clone(), Instant::now(), 0);
    glib::timeout_add_local(Duration::from_millis(120), move || {
        let Some((win, on)) = on_screen() else { return glib::ControlFlow::Continue };
        let Some((name, step)) = steps.get(a3.get()) else {
            win.close();
            return glib::ControlFlow::Break;
        };
        // (the first pictures of a page are still sliding in)
        calm += 1;
        if calm < 4 {
            return glib::ControlFlow::Continue;
        }
        *n3.lock().unwrap() = name.to_string();
        match step(&win, &on) {
            Ok(()) => {
                a3.set(a3.get() + 1);
                (since, calm) = (Instant::now(), 0);
            }
            Err(e) if since.elapsed() > Duration::from_secs(12) => {
                let mut on = vec![];
                all(win.upcast_ref(), &mut on);
                eprintln!("“{name}”: missing: {e}");
                std::process::exit(1);
            }
            Err(_) => {}
        }
        glib::ControlFlow::Continue
    });
    chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(model)), folder: Some(proj.clone()), files: vec![proj.join("src"), proj.join("notes for me.md")], shot: Some((home.join("end.png"), 90_000)), width: 1200, height: 860, ..Default::default() });
    assert_eq!(at.get(), count, "it stopped half-way");
    let w = wrong.lock().unwrap();
    assert!(w.is_empty(), "the toolkit complained:\n{}", w.join("\n"));
    let _ = std::fs::remove_dir_all(home);
    println!("files by hand: ok ({count} steps)");
}
