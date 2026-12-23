//! Hands for the tests that use the real window: what is on the screen, what
//! it says, pressing it, and what the toolkit complains about.
#![allow(dead_code)]

use adw::prelude::*;
use gtk::glib::translate::IntoGlib;
use gtk::{gdk, glib};
use std::sync::{Arc, Mutex};

pub struct Dice(pub u64);

impl Dice {
    pub fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n.max(1) as u64) as usize
    }

    pub fn of<'a, T>(&mut self, all: &'a [T]) -> &'a T {
        &all[self.roll(all.len())]
    }

    /// `n` times in a hundred.
    pub fn chance(&mut self, n: usize) -> bool {
        self.roll(100) < n
    }
}

/// Every widget on the screen, depth first (dialogs and open menus too).
pub fn all(w: &gtk::Widget, out: &mut Vec<gtk::Widget>) {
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

pub fn on_screen() -> Option<(gtk::Window, Vec<gtk::Widget>)> {
    let win = root().filter(|w| w.width() > 0)?;
    let mut on = Vec::new();
    all(win.upcast_ref(), &mut on);
    Some((win, on))
}

/// The words on and about a widget.
pub fn words(w: &gtk::Widget) -> String {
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
        if let Some(i) = x.downcast_ref::<gtk::Image>().and_then(|i| Some(i.widget_name()).filter(|n| n.starts_with("chuck-")).or(i.icon_name())) {
            out += &format!(" ({i})");
        }
    }
    out.trim().chars().take(90).collect()
}

/// Chuck's window (not one of its dialogs).
pub fn root() -> Option<gtk::Window> {
    gtk::Window::list_toplevels().into_iter().filter_map(|w| w.downcast::<gtk::Window>().ok()).find(|w| w.is_visible() && w.has_css_class("main-window"))
}

pub fn press(w: &gtk::Widget, key: gdk::Key, mods: gdk::ModifierType) {
    let all = w.observe_controllers();
    for i in 0..all.n_items() {
        if let Some(k) = all.item(i).and_downcast::<gtk::EventControllerKey>() {
            // (as in GTK: who takes a key keeps it from the others)
            if k.emit_by_name::<bool>("key-pressed", &[&key.into_glib(), &0u32, &mods]) {
                break;
            }
        }
    }
}

/// What the toolkit complains about, each with what was done last (`now`).
pub fn complaints(now: &Arc<Mutex<String>>) -> Arc<Mutex<Vec<String>>> {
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
    wrong
}

/// Programs that still run with this home.
pub fn left_running(home: &std::path::Path) -> Vec<String> {
    let ours = |pid: u32| std::fs::read(format!("/proc/{pid}/environ")).is_ok_and(|e| String::from_utf8_lossy(&e).split('\0').any(|v| v == format!("HOME={}", home.display())));
    std::fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|p| p.file_name().to_str()?.parse::<u32>().ok())
        .filter(|p| *p != std::process::id() && ours(*p)).map(|p| std::fs::read_to_string(format!("/proc/{p}/cmdline")).unwrap_or_default().replace('\0', " ")).filter(|c| !c.trim().is_empty() && !c.contains("dbus") && !c.contains("dconf-service")
            // (setting the voice up ends with the program, and this one goes on after its window)
            && !["/voices/", "bzip2 -d", "/voice/bin/python -c import ", "/voice/bin/pip ", " -m venv ", " -m ensurepip"].iter().any(|h| c.contains(h))).collect()
}
