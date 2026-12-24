//! A job with an AI that knows no measure: steps, goals, questions, choices, commands, printed lines and answers of
//! tens of thousands of letters, most of them without a single blank. The window goes on, whatever is cut to a line has
//! no more behind it than a line, and what has to be pressed can be seen. Needs a display (`xvfb-run`).

mod hands;

use adw::prelude::*;
use gtk::glib;
use hands::{complaints, on_screen, words, wordy, Dice};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Letters without a blank between them, never the same ones.
fn key(d: &mut Dice, n: usize) -> String {
    (0..n).map(|_| b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789"[d.roll(57)] as char).collect()
}

fn page(d: &mut Dice, n: usize) -> String {
    (0..n).map(|_| *d.of(&["a", "word", "and", "one", "more", "than", "anybody", "wants", "to", "read", "about", "something", "as", "small", "is"])).collect::<Vec<_>>().join(" ")
}

fn talk(n: usize) -> String {
    let mut d = Dice(n as u64 * 7919 + 11);
    let d = &mut d;
    match n {
        0 => {
            let steps: String = (0..12).map(|i| format!("- step {i} {}\n", if i % 2 == 0 { key(d, 20_000) } else { page(d, 4000) })).collect();
            format!("First {} and then {}.\n```plan\n{steps}```\n```criteria\n- it is there {} :: verify: test -s notes.md # {}\n- it says so {} :: verify: grep -q anybody notes.md\n```\n\
                     ```bash\necho '{}' | wc -c; head -c 3000000 /dev/urandom | base64 -w0; echo; seq 1 200000; echo '{}'\n```",
                key(d, 30_000), page(d, 5000), key(d, 30_000), key(d, 9000), page(d, 5000), key(d, 30_000), page(d, 5000))
        }
        1 => format!("```ask\nWhich one {}, or {}?\n- Red {} :: it is loud {}\n- Blue :: it is calm {}\n- Green {} :: it grows\n```",
            key(d, 30_000), page(d, 5000), key(d, 9000), page(d, 5000), key(d, 30_000), page(d, 5000)),
        2 => format!("```bash\ngit push --force origin main # {} {}\n```", key(d, 30_000), page(d, 5000)),
        3 => format!("```write notes.md\n{}\n{}\n```", key(d, 1_000_000), page(d, 5000)),
        4 => format!("```secret SITE_KEY\nto put it online {} {}\n```", key(d, 30_000), page(d, 5000)),
        _ => format!("```done\nAll of it: {}\n\n- {}\n- {}\n\n| a | b |\n|---|---|\n| {} | {} |\n\n# {}\n\n````sh\n{}\n````\n```\n",
            key(d, 30_000), key(d, 30_000), page(d, 5000), key(d, 30_000), page(d, 5000), page(d, 500), key(d, 30_000)),
    }
}

/// What this process has worked since it began.
fn worked() -> Duration {
    let mut t = libc::timespec { tv_sec: 0, tv_nsec: 0 };
    unsafe { libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, &mut t) };
    Duration::new(t.tv_sec as u64, t.tv_nsec as u32)
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-much-{}", std::process::id()));
    let proj = home.join("code/demo");
    std::fs::create_dir_all(&proj).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    let now = Arc::new(Mutex::new(String::from("the start")));
    let wrong = complaints(&now);
    let count = AtomicUsize::new(0);
    let model = chuck_model::Scripted::new().chunk(4000).respond(move |_| talk(count.fetch_add(1, Ordering::SeqCst)));
    let (over, since) = (Rc::new(Cell::new(false)), Instant::now());
    let o2 = over.clone();
    // what waits for an answer, and what is pressed
    let asked = [("Which one", "Blue"), ("git push", "No"), ("SITE_KEY", "Not now")];
    let before = RefCell::new(Duration::ZERO);
    let (at, seen, last) = (Cell::new(0usize), Cell::new(0u32), RefCell::new((Instant::now(), worked(), Duration::ZERO, String::new())));
    glib::timeout_add_local(Duration::from_millis(40), move || {
        let Some((win, on)) = on_screen() else { return glib::ControlFlow::Continue };
        // (the longest it was busy with one thing: counted in work, as the computer may be busy with others)
        {
            let mut l = last.borrow_mut();
            let (wall, work) = (l.0.elapsed(), worked().saturating_sub(l.1));
            if wall.min(work) > l.2 {
                l.2 = wall.min(work);
                l.3 = now.lock().unwrap().clone();
            }
        }
        assert_eq!(wordy(&on), None, "after {:?}", now.lock().unwrap());
        if at.get() < asked.len() {
            let (says, answer) = asked[at.get()];
            let card = on.iter().rfind(|w| (w.has_css_class("ask-card") || w.has_css_class("crit-card")) && !w.has_css_class("answered"));
            let there = card.filter(|c| { let mut l = vec![]; hands::all(c, &mut l); l.iter().any(|l| l.downcast_ref::<gtk::Label>().is_some_and(|l| l.text().contains(says))) });
            if let Some(c) = there {
                let mut inside = vec![];
                hands::all(c, &mut inside);
                seen.set(seen.get() + 1);
                if seen.get() > 15 {
                    let b = inside.iter().find(|b| b.is::<gtk::Button>() && words(b).contains(answer)).unwrap_or_else(|| panic!("no {answer} to press")).clone();
                    let place = b.compute_bounds(&win).unwrap();
                    assert!(place.y() >= 0.0 && place.y() + place.height() <= win.height() as f32, "{answer} is out of sight: {place:?} in {}", win.height());
                    now.lock().unwrap().clone_from(&format!("{says} was answered"));
                    b.downcast_ref::<gtk::Button>().unwrap().emit_clicked();
                    at.set(at.get() + 1);
                    seen.set(0);
                }
            }
        } else if on.iter().any(|w| w.has_css_class("done-card")) && !on.iter().any(|w| w.has_css_class("stopbtn")) {
            seen.set(seen.get() + 1);
            // a key pasted into the message box, and a letter typed after it
            let input = on.iter().filter_map(|w| w.downcast_ref::<gtk::TextView>()).next_back().expect("the message box");
            if seen.get() == 10 || seen.get() == 15 {
                *before.borrow_mut() = worked();
                if seen.get() == 10 { input.buffer().set_text(&key(&mut Dice(5), 30_000)) } else { input.buffer().insert_at_cursor("x") }
            }
            if seen.get() == 14 || seen.get() == 19 {
                let took = worked() - *before.borrow();
                eprintln!("in the message box: {took:?}");
                assert!(took < Duration::from_secs(3), "{took:?} for a key in the message box");
            }
            if seen.get() > 30 {
                let l = last.borrow();
                eprintln!("{:?} of work in {:?}; the longest at a stretch {:?} ({})", worked(), since.elapsed(), l.2, l.3);
                // (it took minutes once; this is work, not time, so a busy computer changes little)
                assert!(worked() < Duration::from_secs(100), "{:?} of work", worked());
                assert!(l.2 < Duration::from_secs(12), "the window stood still for {:?} of work after: {}", l.2, l.3);
                o2.set(true);
                win.close();
                return glib::ControlFlow::Break;
            }
        }
        *last.borrow_mut() = { let l = last.borrow(); (Instant::now(), worked(), l.2, l.3.clone()) };
        glib::ControlFlow::Continue
    });
    chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(model)), folder: Some(proj.clone()), send: Some("do too much".into()),
                                      shot: Some((home.join("end.png"), 100_000)), width: 1200, height: 860, ..Default::default() });
    let wrong = wrong.lock().unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    assert!(over.get(), "it came to an end");
    let _ = std::fs::remove_dir_all(home);
    println!("too much: ok");
}
