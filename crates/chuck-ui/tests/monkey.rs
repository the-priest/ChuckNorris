//! Somebody who presses everything: the real window, used at random for some
//! hundred steps while jobs run in it. Whatever is pressed, typed, resized or
//! switched, the window stands, the toolkit has nothing to complain about,
//! and in the end nothing is left running. Needs a display (`xvfb-run`).
//!
//! CHUCK_MONKEY_STEPS (default 200) and CHUCK_MONKEY_SEED (default 1) make a
//! longer walk, or another one; the same seed presses the same things as far
//! as the jobs' timing allows. CHUCK_MONKEY_TELL prints each step.

use adw::prelude::*;
use gtk::glib::translate::IntoGlib;
use gtk::{gdk, glib};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// What reaches outside the window's own little world: other programs, the
/// network, the services of whoever runs the tests. Not pressed.
const NOT: &[&str] = &["open", "download", "connect", "install", "set up", "update", "restart", "repair", "test", "reload", "sign out", "usb", "put the checker",
    "background", "pictures or files", "talk to chuck", "listen", "close", "minimi", "maximi", "check for a new", "folder…", "another folder", "choose", "read replies", "voice", "browse", "keep working",
    "everything work", "does everything", "quit", "save this conversation", "find the update"];

struct Dice(u64);

impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }

    fn of<'a, T>(&mut self, all: &'a [T]) -> &'a T {
        &all[self.roll(all.len())]
    }
}

/// Every widget on the screen, depth first (dialogs and open menus too).
fn all(w: &gtk::Widget, out: &mut Vec<gtk::Widget>) {
    if !w.is_mapped() || !w.is_sensitive() {
        return;
    }
    out.push(w.clone());
    let mut c = w.first_child();
    while let Some(x) = c {
        all(&x, out);
        c = x.next_sibling();
    }
}

/// The words on and about a widget.
fn words(w: &gtk::Widget) -> String {
    // (a switch in a row does what the row says)
    if let Some(row) = w.downcast_ref::<gtk::Switch>().and_then(|s| s.ancestor(gtk::ListBoxRow::static_type())) {
        return words(&row);
    }
    let mut out = w.tooltip_text().map(|t| t.to_string()).unwrap_or_default();
    let mut inside = Vec::new();
    all(w, &mut inside);
    for x in inside {
        if let Some(l) = x.downcast_ref::<gtk::Label>() {
            out += " ";
            out += &l.text();
        }
        if let Some(i) = x.downcast_ref::<gtk::Image>().and_then(|i| i.icon_name()) {
            out += &format!(" ({i})");
        }
    }
    out.trim().chars().take(90).collect()
}

fn root() -> Option<gtk::Window> {
    gtk::Window::list_toplevels().into_iter().filter_map(|w| w.downcast::<gtk::Window>().ok()).find(|w| w.is_visible() && w.has_css_class("main-window"))
}

fn press(w: &gtk::Widget, key: gdk::Key, mods: gdk::ModifierType) {
    let all = w.observe_controllers();
    for i in 0..all.n_items() {
        if let Some(k) = all.item(i).and_downcast::<gtk::EventControllerKey>() {
            let _: bool = k.emit_by_name("key-pressed", &[&key.into_glib(), &0u32, &mods]);
        }
    }
}

const SAID: &[&str] = &["fix it", "what's <b>new</b> & odd?", "", "   \n\n ", "make a thing with 'quotes' \"and\" `ticks`", "😀 日本語 مرحبا \u{202e}abc", "/help", "/cost", "/snags", "/diff", "/undo", "/access",
    "/model", "/folder", "/clear", "/nonsense", "/remind", "/remind in 3h: stretch", "/daemon every 2h: look at the disk", "/job every day at 8: tidy", "/settings", "/continue", "/continue and hurry", "/export",
    "a b c\nd e f\n```rust\nfn main() {}\n```", "stop", "yes", "1", "no"];

fn talk(n: usize, dice: &Mutex<Dice>) -> String {
    let mut d = dice.lock().unwrap();
    std::thread::sleep(Duration::from_millis([5, 40, 150, 600][d.roll(4)]));
    let many = "| a | b <c> & d |\n|---|---|\n| 1 | `x|y` |\n| 2 | **bold |\n";
    match d.roll(16) {
        0 => format!("Looking.\n```bash\necho {n}; sleep 0.{}\n```", d.roll(9)),
        1 => "```bash\nsleep 3\n```\n```bash\nfalse\n```".into(),
        2 => format!("```write notes-{n}.md\n# Notes & <things>\n{}```", "a line\n".repeat(1 + d.roll(80))),
        3 => "```ask\nWhich <one> & why?\n- Blue :: it is \"calm\"\n- Red :: it isn't\n```".into(),
        4 => "```plan\n- look\n- do\n- see\n```\n```plan done 1```\n```bash\nls\n```".into(),
        5 => format!("```criteria\n- it is there :: verify: true\n```\n```done\nAll **done**, no {n}.\n{many}```"),
        6 => "```criteria\n- never :: verify: false\n```\n```done\nDone.\n```".into(),
        7 => format!("Here.\n\n{many}\n\n- one\n  - two <i>\n\n> said\n\n[a page](https://a.b/c?d=1&e=2) and ![pic](x.png)"),
        8 => format!("{}\n\n```python\nprint({n})", "A sentence with *stars and _lines and [brackets. ".repeat(1 + d.roll(40))),
        9 => "```bg start web\nsleep 30\n```\n```bg log web```".into(),
        10 => "```secret SITE_KEY\nto put it online\n```".into(),
        11 => "```bash\nsudo -n true; rmdir ./nowhere\n```\n```think\nwhy\n```".into(),
        12 => "<｜DSML｜tool_calls>\n<｜DSML｜invoke name=\"bash\">\n<｜DSML｜parameter name=\"command\" string=\"true\">echo hi</｜DSML｜parameter>\n</｜DSML｜invoke>\n</｜DSML｜tool_calls>".into(),
        13 => "```remember the user likes tea```\n```recall tea```\n```check```".into(),
        14 => "\n\n\n".into(),
        _ => format!("That's it: {n}."),
    }
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let number = |k: &str, or: u64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(or);
    let (steps, seed) = (number("CHUCK_MONKEY_STEPS", 200) as usize, number("CHUCK_MONKEY_SEED", 1));
    let tell = std::env::var_os("CHUCK_MONKEY_TELL").is_some();
    let home = std::env::temp_dir().join(format!("chuck-monkey-{}", std::process::id()));
    let proj = home.join("code/demo");
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::write(proj.join("a.py"), "print(1)\n").unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    // what the toolkit complains about, and the step it did
    let now = Arc::new(Mutex::new(String::from("the start")));
    let wrong: Arc<Mutex<Vec<String>>> = Arc::default();
    let (n2, w2) = (now.clone(), wrong.clone());
    glib::log_set_writer_func(move |level, fields| {
        if matches!(level, glib::LogLevel::Critical | glib::LogLevel::Warning | glib::LogLevel::Error) {
            let said = fields.iter().find(|f| f.key() == "MESSAGE").and_then(|f| f.value_str()).unwrap_or("").to_string();
            // (about the machine the test runs on, not about the window)
            if std::env::var_os("CHUCK_MONKEY_TRAP").is_some_and(|t| said.contains(&*t.to_string_lossy())) {
                std::process::abort(); // (for a debugger to look from here)
            }
            // whose size went wrong, for the one who has to find out why
            if let Some(at) = said.split(" 0x").nth(1).and_then(|t| t.split(' ').next()).filter(|_| said.contains("attempt to allocate")) {
                let mut on = Vec::new();
                for w in gtk::Window::list_toplevels() {
                    all(&w, &mut on);
                }
                let mut w = on.into_iter().find(|w| format!("{:p}", w.as_ptr()) == format!("0x{at}"));
                while let Some(x) = w {
                    eprint!(" < {}{:?}", x.type_().name(), x.css_classes());
                    w = x.parent();
                }
                eprintln!();
            }
            let machine = ["dconf", "GSettings", "portal", "theme", "Vulkan", "EGL", "GLX", "accessibility", "a11y", "session bus", "D-Bus", "DBus", "dbus", "DBUS", "settings schema"];
            // GTK's own, with menus opened by code and no window manager; and the one frame in which
            // libadwaita has the new width of a window and still the old arrangement of its sides
            let gtks = ["GDK_IS_SURFACE (surface)' failed", "gdk_monitor_get_geometry", "'for_size >= -1' failed", "without a current allocation", "unexpected blinking"].iter().any(|m| said.contains(m))
                || said.contains("attempt to allocate") && said.split(['-', ' ']).filter_map(|n| n.parse::<i64>().ok()).all(|n| n < 5000);
            if !gtks && !machine.iter().any(|m| said.contains(m)) {
                let at = n2.lock().unwrap().clone();
                eprintln!("{level:?} after {at}: {said}");
                w2.lock().unwrap().push(format!("{level:?} after {at}: {said}"));
            }
        }
        glib::LogWriterOutput::Handled
    });

    let model_dice = Mutex::new(Dice(seed * 7919 + 3));
    let count = std::sync::atomic::AtomicUsize::new(0);
    let model = chuck_model::Scripted::new().chunk(9).respond(move |_| talk(count.fetch_add(1, std::sync::atomic::Ordering::SeqCst), &model_dice));
    let (dice, at, over) = (Rc::new(RefCell::new(Dice(seed * 104_729 + 1))), Rc::new(Cell::new(0usize)), Rc::new(Cell::new(false)));
    let (at2, over2, now2) = (at.clone(), over.clone(), now.clone());
    let mut quiet = 0;
    glib::timeout_add_local(Duration::from_millis(35), move || {
        // (nobody can press anything before there is anything to see)
        let Some(win) = root().filter(|w| w.width() > 0) else { return glib::ControlFlow::Continue };
        let mut d = dice.borrow_mut();
        let mut on = Vec::new();
        all(win.upcast_ref(), &mut on);
        // the end: every job is stopped, one conversation after the other, and the window closes by itself
        if at2.get() >= steps {
            quiet += 1;
            if let Some(b) = on.iter().find(|w| w.has_css_class("stopbtn")).and_then(|w| w.downcast_ref::<gtk::Button>()) {
                b.emit_clicked();
            }
            // (closing the window with a dialog open closes the dialog)
            if let Some(x) = win.downcast_ref::<adw::ApplicationWindow>().and_then(|w| w.visible_dialog()) {
                x.force_close();
                return glib::ControlFlow::Continue;
            }
            if quiet > 60 {
                over2.set(true);
                win.close();
                return glib::ControlFlow::Break;
            }
            return glib::ControlFlow::Continue;
        }
        at2.set(at2.get() + 1);
        let told = |s: String| {
            if tell {
                eprintln!("{}: {s}", at2.get());
            }
            *now2.lock().unwrap() = format!("step {} ({s})", at2.get());
        };
        match d.roll(20) {
            0..=8 => {
                // something that can be pressed; what is on top of everything twice as often
                let can: Vec<&gtk::Widget> = on.iter().filter(|w| w.is::<gtk::Button>() || w.is::<gtk::MenuButton>() || w.is::<gtk::ListBoxRow>() || w.is::<gtk::Switch>() || w.is::<gtk::Expander>())
                    .filter(|w| !w.is::<gtk::LinkButton>() && { let t = words(w).to_lowercase(); !NOT.iter().any(|n| t.contains(n)) }).collect();
                if can.is_empty() {
                    return glib::ControlFlow::Continue;
                }
                let w = (*d.of(&can)).clone();
                told(format!("press {} «{}»", w.type_().name(), words(&w)));
                drop(d);
                if let Some(b) = w.downcast_ref::<gtk::Button>() {
                    b.emit_clicked();
                } else if let Some(m) = w.downcast_ref::<gtk::MenuButton>() {
                    m.popup();
                } else if let Some(e) = w.downcast_ref::<gtk::Expander>() {
                    e.set_expanded(!e.is_expanded());
                } else {
                    w.activate();
                }
            }
            9..=12 => {
                let Some(input) = on.iter().find_map(|w| w.downcast_ref::<gtk::TextView>()) else { return glib::ControlFlow::Continue };
                let text = match d.roll(30) {
                    0 => "a very long message ".repeat(3000),
                    _ => d.of(SAID).to_string(),
                };
                told(format!("say «{}»", text.chars().take(40).collect::<String>()));
                input.buffer().set_text(&text);
                let input = input.clone();
                drop(d);
                press(input.upcast_ref(), gdk::Key::Return, gdk::ModifierType::empty());
            }
            13 => {
                let fields: Vec<&gtk::Text> = on.iter().filter_map(|w| w.downcast_ref::<gtk::Text>()).collect();
                if !fields.is_empty() {
                    let f = (*d.of(&fields)).clone();
                    let t = d.of(&["", "a", "fix", "<b>", "zzzz", "10"]).to_string();
                    told(format!("type «{t}» into a field"));
                    drop(d);
                    f.set_text(&t);
                }
            }
            14 => {
                let (w, h) = (420 + d.roll(1100) as i32, 420 + d.roll(600) as i32);
                told(format!("make it {w}×{h}"));
                win.set_default_size(w, h);
            }
            15 | 16 => {
                let k = *d.of(&[gdk::Key::n, gdk::Key::k, gdk::Key::f, gdk::Key::l, gdk::Key::comma, gdk::Key::b, gdk::Key::Escape, gdk::Key::Up, gdk::Key::Down]);
                let ctrl = !matches!(k, gdk::Key::Escape | gdk::Key::Up | gdk::Key::Down);
                told(format!("key {}{}", if ctrl { "Ctrl+" } else { "" }, k.name().unwrap_or_default()));
                drop(d);
                let mods = if ctrl { gdk::ModifierType::CONTROL_MASK } else { gdk::ModifierType::empty() };
                press(win.upcast_ref(), k, mods);
            }
            17 => {
                let bars: Vec<&gtk::ScrolledWindow> = on.iter().filter_map(|w| w.downcast_ref::<gtk::ScrolledWindow>()).collect();
                if !bars.is_empty() {
                    let a = (*d.of(&bars)).vadjustment();
                    let to = a.lower() + (a.upper() - a.lower()) * d.roll(11) as f64 / 10.0;
                    told(format!("scroll to {to:.0}"));
                    drop(d);
                    a.set_value(to);
                }
            }
            18 => {
                // (a dialog in the way is closed now and then, as people do)
                if let Some(x) = on.iter().find_map(|w| w.clone().downcast::<adw::Dialog>().ok()) {
                    told("close the dialog".into());
                    drop(d);
                    x.close();
                }
            }
            _ => told("wait".into()),
        }
        glib::ControlFlow::Continue
    });
    let began = std::time::Instant::now();
    chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(model)), folder: Some(proj), send: Some("start with something".into()),
                                      shot: Some((home.join("end.png"), 600_000)), width: 1200, height: 860, ..Default::default() });
    let wrong = wrong.lock().unwrap();
    assert!(over.get(), "the window went away at {}", now.lock().unwrap());
    assert!(wrong.is_empty(), "seed {seed}, {} complaints:\n{}", wrong.len(), wrong.iter().take(20).cloned().collect::<Vec<_>>().join("\n"));
    // nothing that was started in there is still running
    let ours = |pid: u32| std::fs::read(format!("/proc/{pid}/environ")).is_ok_and(|e| String::from_utf8_lossy(&e).split('\0').any(|v| v == format!("HOME={}", home.display())));
    let left = || std::fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|p| p.file_name().to_str()?.parse::<u32>().ok())
        .filter(|p| *p != std::process::id() && ours(*p)).map(|p| std::fs::read_to_string(format!("/proc/{p}/cmdline")).unwrap_or_default().replace('\0', " ")).filter(|c| !c.trim().is_empty() && !c.contains("dbus") && !c.contains("dconf-service")
            // (setting the voice up ends with the program, and this one goes on after its window)
            && !["/voices/", "bzip2 -d", "/voice/bin/python -c import ", "/voice/bin/pip ", " -m venv ", " -m ensurepip"].iter().any(|h| c.contains(h))).collect::<Vec<_>>();
    let end = std::time::Instant::now() + Duration::from_secs(5);
    while !left().is_empty() && std::time::Instant::now() < end {
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(left().is_empty(), "seed {seed}: still running: {:?}", left());
    let _ = std::fs::remove_dir_all(&home);
    println!("{} random steps (seed {seed}), and the window stands: ok ({} s)", at.get(), began.elapsed().as_secs());
}
