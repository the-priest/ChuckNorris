//! What watchers report, read and answered in the window: a report looks like an answer and not like its marks, its
//! reply begins a conversation of its own and loses nothing that was typed or is at work, and what comes in meanwhile
//! closes nothing that is being read. Needs a display (`xvfb-run`).

mod hands;

use adw::prelude::*;
use chuck_daemon::Inbox;
use chuck_model::Scripted;
use gtk::{gdk, glib};
use hands::{complaints, on_screen, press, root, words};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const REPORT: &str = "## Disk / is **97%** full; `apt` keeps 41 GB\n\nIts [cache](https://example.org/apt) grew:\n\n| folder | size |\n|---|---|\n| archives | 41 GB |\n\nPropose:\n- `sudo apt clean`";

fn with(class: &str) -> Vec<gtk::Widget> {
    on_screen().map(|(_, on)| on.into_iter().filter(|w| w.has_css_class(class)).collect()).unwrap_or_default()
}

fn rows() -> Vec<gtk::Widget> {
    with("panel-row").into_iter().filter(|r| r.is_mapped() && std::iter::successors(r.parent(), |w| w.parent()).any(|w| w.has_css_class("sec") && words(&w).contains("Inbox"))).collect()
}

fn button(said: &str) -> Option<gtk::Button> {
    on_screen()?.1.into_iter().filter(|w| w.is_mapped()).filter_map(|w| w.downcast::<gtk::Button>().ok()).find(|b| b.label().is_some_and(|l| l == said))
}

fn the_box() -> gtk::TextView {
    with("input").into_iter().chain(on_screen().unwrap().1).find_map(|w| w.downcast::<gtk::TextView>().ok()).unwrap()
}

fn typed() -> String {
    let b = the_box().buffer();
    b.text(&b.start_iter(), &b.end_iter(), false).into()
}

fn all_words(w: &gtk::Widget) -> String {
    let mut inside = Vec::new();
    hands::all(w, &mut inside);
    inside.iter().filter_map(|w| w.downcast_ref::<gtk::Label>()).map(|l| l.text().to_string()).collect::<Vec<_>>().join("\n")
}

/// The conversations, as they are kept.
fn talks(home: &std::path::Path) -> Vec<String> {
    std::fs::read_dir(home.join(".local/share/chucknorris/fleet-chats")).unwrap().flatten().filter_map(|e| std::fs::read_to_string(e.path()).ok()).collect()
}

/// The report in the side has been read as an answer is.
fn open_report() -> Option<String> {
    with("report").iter().find(|r| r.is_mapped() && r.height() > 40).map(all_words)
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-inbox-{}", std::process::id()));
    std::fs::create_dir_all(home.join(".config/chucknorris")).unwrap();
    std::fs::write(home.join(".config/chucknorris/settings.json"), r#"{"tts": false}"#).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    let inbox = || Inbox::load(&Inbox::default_path(), 200);
    inbox().add("reminder", "", "Stand-up in 5 minutes", Default::default());
    inbox().add("disk", "every hour", REPORT, Default::default());
    let now = Arc::new(Mutex::new("the start".to_string()));
    let wrong = complaints(&now);
    let (done, h2) = (Rc::new(Cell::new(false)), home.clone());
    let (mut step, mut waited, d2, n2) = (0, 0, done.clone(), now.clone());
    glib::timeout_add_local(Duration::from_millis(60), move || {
        if root().is_none() || with("chip-btn").is_empty() {
            return glib::ControlFlow::Continue;
        }
        waited += 1;
        assert!(waited < 700, "step {step} never came: {} rows, typed {:?}, open {:?}", rows().len(), typed(), open_report());
        *n2.lock().unwrap() = format!("step {step}");
        let go = match step {
            // a job is at work when it is answered
            0 => { the_box().buffer().set_text("work on it"); press(the_box().upcast_ref(), gdk::Key::Return, gdk::ModifierType::empty()); true }
            1 => typed().is_empty() && rows().len() == 2 && {
                let line = words(&rows()[0]);
                assert!(line.contains("Disk / is 97% full; apt keeps 41 GB") && line.contains("disk · every hour"), "{line}");
                the_box().buffer().set_text("and while you work");
                rows()[0].first_child().unwrap().downcast::<gtk::Button>().unwrap().emit_clicked();
                true
            },
            2 => open_report().is_some_and(|r| {
                assert!(["97%", "sudo apt clean", "archives", "cache"].iter().all(|w| r.contains(w)), "{r}");
                assert!(["**", "##", "`", "|--", "](", "- "].iter().all(|m| !r.contains(m)), "marks are left in it: {r}");
                // another program files one meanwhile
                inbox().add("backup", "at 3:00", "OK: 120 files", Default::default());
                true
            }),
            // (looked for every thirty seconds) what is being read stays open
            3 => rows().len() == 3 && open_report().is_some_and(|r| r.contains("archives")) && { button("Reply").unwrap().emit_clicked(); true },
            4 => typed().contains("Your report") && {
                let t = typed();
                assert!(t.starts_with("Your report \u{201c}disk\u{201d}:\n> ## Disk") && t.contains("> - `sudo apt clean`") && t.ends_with("\n\n"), "{t}");
                let b = the_box().buffer();
                assert_eq!(b.cursor_position(), b.end_iter().offset(), "ready to be typed after it");
                b.insert_at_cursor("Do that.");
                press(the_box().upcast_ref(), gdk::Key::Return, gdk::ModifierType::empty());
                true
            },
            5 => on_screen().unwrap().1.iter().any(|w| words(w).contains("Cleaned, 41 GB are free")) && { button("Mark all read").unwrap().emit_clicked(); true },
            6 => button("Mark all read").is_none() && with("badge-new").is_empty() && { assert_eq!(rows().len(), 3); true },
            // (what was at work ends where it began)
            7 => talks(&h2).iter().any(|t| t.contains("The work is done.")),
            _ => { d2.set(true); hands::close(&hands::root().unwrap()); return glib::ControlFlow::Break; }
        };
        if go {
            (step, waited) = (step + 1, 0);
        }
        glib::ControlFlow::Continue
    });
    let model = Arc::new(Scripted::new().respond(|r| {
        let all = r.messages.iter().map(|m| m["content"].to_string()).collect::<String>();
        if all.contains("apt keeps") || all.contains("Do that.") { "Cleaned, 41 GB are free.".into() } else if all.contains("slept") { "The work is done.".into() } else { "```bash\nsleep 3; echo slept\n```".into() }
    }));
    chuck_ui::run(chuck_ui::Options { model: Some(model.clone()), folder: Some(home.clone()), shot: Some((home.join("end.png"), 100_000)), width: 1300, height: 900,
                                      open: Some(vec!["inbox".into()]), ..Default::default() });
    assert!(done.get(), "it closed by itself at {}", now.lock().unwrap());
    // the job that was at work went on by itself, what was typed there waits there, and the answer went to the AI with its report
    let talks = talks(&home);
    let of = |w: &str| talks.iter().find(|t| t.contains(w)).unwrap_or_else(|| panic!("nothing with {w} in {talks:#?}"));
    assert!(of("work on it").contains("The work is done") && of("work on it").contains("and while you work") && !of("work on it").contains("Cleaned"));
    assert!(of("Do that.").contains("Cleaned") && !of("Do that.").contains("while you work"));
    let wrong = wrong.lock().unwrap();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let _ = std::fs::remove_dir_all(&home);
    println!("a report is read and answered, and nothing else is lost by it");
}
