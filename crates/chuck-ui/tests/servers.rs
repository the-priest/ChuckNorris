//! Tool servers in Settings, by hand: one put in by its command, looked at, switched off and on, taken out; one on the web
//! that wants a sign-in, which goes through the user's browser. Needs a display (`xvfb-run`) and python3.

mod hands;

use adw::prelude::*;
use chuck_model::Scripted;
use gtk::glib;
use hands::{all, complaints, on_screen, words};
use std::cell::{Cell, RefCell};
use std::io::BufRead;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

type On = Vec<gtk::Widget>;

fn of<T: IsA<gtk::Widget>>(on: &On, is: impl Fn(&T) -> bool) -> Option<T> {
    on.iter().filter_map(|w| w.downcast_ref::<T>()).find(|w| w.is_mapped() && is(w)).cloned()
}

fn row(on: &On, title: &str) -> Option<adw::ActionRow> {
    of(on, |r: &adw::ActionRow| r.title() == title)
}

fn place(on: &On) -> Result<adw::EntryRow, String> {
    of(on, |r: &adw::EntryRow| r.title().starts_with("Add one")).ok_or("the place to add one".into())
}

fn press(on: &On, of_: &gtk::Widget, label: &str) -> Result<(), String> {
    of(on, |b: &gtk::Button| b.is_ancestor(of_) && b.is_sensitive() && (b.label().is_some_and(|l| l == label) || b.tooltip_text().is_some_and(|t| t == label)))
        .map(|b| b.emit_clicked()).ok_or(format!("the button {label}"))
}

fn want(c: bool, what: &str) -> Result<(), String> {
    if c { Ok(()) } else { Err(what.to_string()) }
}

type Step = (&'static str, Box<dyn Fn(&gtk::Window, &On) -> Result<(), String>>);

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    if chuck_mcp::which("python3").is_none() {
        eprintln!("skipped: no python3");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-servers-{}", std::process::id()));
    let apps = home.join(".local/share/applications");
    std::fs::create_dir_all(&apps).unwrap();
    std::fs::create_dir_all(home.join(".config/chucknorris")).unwrap();
    std::fs::create_dir_all(home.join(".cursor")).unwrap();
    std::fs::write(home.join(".config/chucknorris/settings.json"), r#"{"tts": false}"#).unwrap();
    std::fs::write(home.join(".cursor/mcp.json"), r#"{"mcpServers": {"notes": {"command": "no-such-notes-program"}}}"#).unwrap();
    // (the user's browser: it goes where it's sent, and says nothing)
    std::fs::write(home.join("browser.py"), "import sys, urllib.request\nurllib.request.build_opener(urllib.request.ProxyHandler({})).open(sys.argv[1], timeout=20).read()\n").unwrap();
    std::fs::write(apps.join("b.desktop"), format!("[Desktop Entry]\nType=Application\nName=B\nExec=python3 {}/browser.py %u\nMimeType=x-scheme-handler/http;\n", home.display())).unwrap();
    std::fs::write(home.join(".config/mimeapps.list"), "[Default Applications]\nx-scheme-handler/http=b.desktop\n").unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    let mut far = std::process::Command::new("python3").arg(concat!(env!("CARGO_MANIFEST_DIR"), "/../chuck-mcp/tests/fake_web.py")).stdout(std::process::Stdio::piped()).spawn().unwrap();
    let mut port = String::new();
    std::io::BufReader::new(far.stdout.take().unwrap()).read_line(&mut port).unwrap();
    let web = format!("http://127.0.0.1:{}/mcp", port.trim());
    let near = format!("python3 {}/../chuck-mcp/tests/fake_server.py", env!("CARGO_MANIFEST_DIR"));
    let now = Arc::new(Mutex::new(String::new()));
    let wrong = complaints(&now);
    let cfg = home.join(".config/chucknorris/mcp.json");
    let written = move || std::fs::read_to_string(&cfg).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok()).unwrap_or_default()["mcpServers"].clone();
    let (w1, w2, w3, w4) = (written.clone(), written.clone(), written.clone(), written.clone());
    let logins = home.join(".config/chucknorris/mcp-logins.json");
    let shown: Rc<RefCell<Option<adw::ActionRow>>> = Rc::default();

    let steps: Vec<Step> = vec![
        ("nothing is set up, and what another program knows is offered", Box::new(move |_, on| {
            want(row(on, "None yet").is_some(), "that there is none")?;
            let r = row(on, "Known to other programs here").ok_or("the row of those known elsewhere")?;
            want(r.subtitle().is_some_and(|s| s.contains("notes") && s.contains("Cursor")), "which one, and whose")?;
            let p = place(on)?;
            p.set_text(&near);
            want(of(on, |k: &adw::PasswordEntryRow| k.title().starts_with("Its key")).is_none(), "no key asked for a program")?;
            p.emit_by_name::<()>("entry-activated", &[]);
            Ok(())
        })),
        ("a program is put in and tried", Box::new(move |_, on| {
            let r = row(on, "fake").ok_or("its row")?;
            want(r.subtitle().is_some_and(|s| s.starts_with("7 tools")), &format!("its tools, not {:?}", r.subtitle()))?;
            want(row(on, "fake is in, with 7 tools").is_some(), "how it went")?;
            want(w1()["fake"]["command"] == "python3", "it is written down")?;
            want(place(on)?.text().is_empty(), "room for the next")?;
            r.emit_by_name::<()>("activated", &[]);
            Ok(())
        })),
        ("its tools can be looked at", Box::new(move |w, on| {
            let r = row(on, "write_note").ok_or("its tools")?;
            want(words(r.upcast_ref()).contains("may change things"), "what it does")?;
            want(words(row(on, "echo").ok_or("echo")?.upcast_ref()).contains("only reads"), "that echo only reads")?;
            let top = w.clone().downcast::<adw::ApplicationWindow>().unwrap().visible_dialog().ok_or("its window")?;
            top.close();
            Ok(())
        })),
        ("switched off", Box::new(move |_, on| {
            let r = row(on, "fake").ok_or("its row")?;
            want(row(on, "write_note").is_none(), "its window gone")?;
            of(on, |s: &gtk::Switch| s.is_ancestor(&r)).ok_or("its switch")?.set_active(false);
            Ok(())
        })),
        ("it is off, and on again", Box::new(move |_, on| {
            want(w2()["fake"]["disabled"] == true, "that it is off is written down")?;
            let r = row(on, "fake").ok_or("its row")?;
            want(!r.is_activatable() && !r.subtitle().unwrap_or_default().contains("tools"), "that it is off")?;
            of(on, |s: &gtk::Switch| s.is_ancestor(&r)).ok_or("its switch")?.set_active(true);
            Ok(())
        })),
        ("on again, and one on the web", Box::new(move |_, on| {
            want(row(on, "fake").and_then(|r| r.subtitle()).is_some_and(|s| s.starts_with("7 tools")), "it is back")?;
            let p = place(on)?;
            p.set_text(&web);
            of(on, |k: &adw::PasswordEntryRow| k.title().starts_with("Its key")).ok_or("room for a key")?;
            p.emit_by_name::<()>("entry-activated", &[]);
            Ok(())
        })),
        ("the browser signs them in, and it runs", Box::new(move |w, on| {
            let r = on.iter().filter_map(|w| w.downcast_ref::<adw::ActionRow>()).find(|r| r.subtitle().is_some_and(|s| s.starts_with("1 tool "))).ok_or("the one on the web, running")?;
            let top = w.clone().downcast::<adw::ApplicationWindow>().unwrap().visible_dialog().ok_or("Settings")?;
            want(!top.is::<adw::AlertDialog>(), "the question gone by itself")?;
            want(std::fs::read_to_string(&logins).is_ok_and(|t| t.contains("access")), "that it is kept")?;
            shown.replace(Some(r.clone()));
            r.emit_by_name::<()>("activated", &[]);
            Ok(())
        })),
        ("signed out again", Box::new(move |_, on| {
            want(row(on, "who_am_i").is_some(), "its tool")?;
            press(on, row(on, "You are signed in").ok_or("that they are signed in")?.upcast_ref(), "Sign out")
        })),
        ("it wants a sign-in, and is taken out", Box::new(move |_, on| {
            let r = on.iter().filter_map(|w| w.downcast_ref::<adw::ActionRow>()).find(|r| r.subtitle().is_some_and(|s| s.starts_with("You have to sign in"))).ok_or("that it wants one")?;
            press(on, r.upcast_ref(), "Take it out")
        })),
        ("it asks before it does", Box::new(move |w, on| {
            let d = w.clone().downcast::<adw::ApplicationWindow>().unwrap().visible_dialog().and_downcast::<adw::AlertDialog>().ok_or("the question")?;
            press(on, d.upcast_ref(), "Take it out")
        })),
        ("only the other is left, and one is taken over", Box::new(move |_, on| {
            want(w3().as_object().is_some_and(|o| o.len() == 1), &format!("only one written down: {}", w3()))?;
            want(!on.iter().filter_map(|w| w.downcast_ref::<adw::ActionRow>()).any(|r| r.subtitle().is_some_and(|s| s.starts_with("You have to sign in"))), "its row gone")?;
            press(on, row(on, "Known to other programs here").ok_or("those known elsewhere")?.upcast_ref(), "Look")
        })),
        ("taken over", Box::new(move |_, on| press(on, row(on, "notes").ok_or("the one Cursor knows")?.upcast_ref(), "Take over"))),
        ("one that doesn't work says why", Box::new(move |_, on| {
            want(w4()["notes"]["command"] == "no-such-notes-program", "it is written down")?;
            on.iter().filter_map(|w| w.downcast_ref::<adw::ActionRow>()).find(|r| r.title() == "notes" && r.subtitle().is_some_and(|s| s.contains("There is no program no-such-notes-program"))).ok_or("why it isn't there")?;
            of(on, |b: &gtk::Button| b.label().is_some_and(|l| l == "Choose") && b.is_mapped()).ok_or("the well-known ones")?.emit_clicked();
            Ok(())
        })),
        ("the well-known ones can be chosen from", Box::new(move |w, on| {
            for (n, s) in [("Notion", "Notes, pages and databases"), ("DeepWiki", "no sign-in")] {
                let r = row(on, n).ok_or(n)?;
                want(r.subtitle().is_some_and(|t| t.contains(s)), s)?;
                of(on, |b: &gtk::Button| b.is_ancestor(&r) && b.is_sensitive() && b.label().is_some_and(|l| l == "Add")).ok_or("a button to add it")?;
            }
            w.clone().downcast::<adw::ApplicationWindow>().unwrap().visible_dialog().ok_or("its window")?.close();
            Ok(())
        })),
    ];
    let (count, at) = (steps.len(), Rc::new(Cell::new(0)));
    let (a3, n3, mut since, mut calm) = (at.clone(), now.clone(), Instant::now(), 0);
    glib::timeout_add_local(Duration::from_millis(120), move || {
        let Some((win, on)) = on_screen() else { return glib::ControlFlow::Continue };
        let Some((name, step)) = steps.get(a3.get()) else {
            // (with something open in front, that goes first)
            win.close();
            return glib::ControlFlow::Continue;
        };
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
            Err(e) if since.elapsed() > Duration::from_secs(25) => {
                let mut on = vec![];
                all(win.upcast_ref(), &mut on);
                let rows: Vec<String> = on.iter().filter_map(|w| w.downcast_ref::<adw::ActionRow>()).filter(|r| r.is_mapped()).map(|r| format!("{}: {}", r.title(), r.subtitle().unwrap_or_default())).collect();
                eprintln!("“{name}”: missing: {e}\n{}", rows.join("\n"));
                std::process::exit(1);
            }
            Err(_) => {}
        }
        glib::ControlFlow::Continue
    });
    let model = Scripted::new().respond(|_| "All right.".into());
    chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(model)), folder: Some(home.clone()), settings: Some("tools".into()),
                                      shot: Some((home.join("end.png"), 150_000)), width: 1200, height: 860, ..Default::default() });
    let _ = far.kill();
    let _ = far.wait();
    assert_eq!(at.get(), count, "it stopped half-way");
    let w = wrong.lock().unwrap();
    assert!(w.is_empty(), "the toolkit complained:\n{}", w.join("\n"));
    let _ = std::fs::remove_dir_all(home);
    println!("tool servers by hand: ok ({count} steps)");
}
