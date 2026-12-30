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

/// What is cut to one line on the screen, and has a whole page behind it: all of that is laid out each time, for nothing.
pub fn wordy(on: &[gtk::Widget]) -> Option<String> {
    on.iter().filter_map(|w| w.downcast_ref::<gtk::Label>()).filter(|l| l.ellipsize() != gtk::pango::EllipsizeMode::None && !l.wraps())
        .find(|l| l.text().len() > 4000).map(|l| format!("{} letters in one line of .{}", l.text().len(), l.css_classes().join(".")))
}

/// Is there such a thing in it?
pub fn within(w: &gtk::Widget, such: &dyn Fn(&gtk::Widget) -> bool) -> bool {
    such(w) || std::iter::successors(w.first_child(), |c| c.next_sibling()).any(|c| within(&c, such))
}

/// Everything that was ever on the screen, to ask at the end what of it is in no window any more and still there.
#[derive(Default)]
pub struct Seen(std::collections::HashMap<usize, glib::WeakRef<gtk::Widget>>);

impl Seen {
    pub fn look(&mut self) {
        for w in on_screen().map(|s| s.1).unwrap_or_default() {
            let at = w.as_ptr() as usize;
            // (the same place in memory may have been another one's)
            if self.0.get(&at).is_none_or(|s| s.upgrade().is_none()) {
                self.0.insert(at, w.downgrade());
            }
        }
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// The strays, by what each hangs on at the top. Conversations that are kept as they were left (six of them, and those at
    /// work), with their right sides, are none.
    pub fn strays(&self) -> Vec<String> {
        let mut kinds: std::collections::BTreeMap<String, usize> = Default::default();
        let mut talks = std::collections::HashSet::new();
        static TOLD: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        for w in self.0.values().filter_map(|w| w.upgrade()).filter(|w| w.root().is_none()) {
            let top = std::iter::successors(Some(w.clone()), |w| w.parent()).last().unwrap();
            if top.has_css_class("a-talk") {
                talks.insert(top);
            } else if w == top && w.first_child().is_none() && ["ChuckSoft", "AdwNavigationPage"].contains(&w.type_().name())
                || w.downcast_ref::<adw::Dialog>().is_some_and(|d| d.child().is_none()) {
                // (nor an empty frame, which GTK forgets when a dialog gets narrow: see `emptied`)
            } else if top.type_().name() == "AdwPreferencesPage" && !within(&top, &|w| w.type_().name() == "AdwPreferencesGroup") {
                // (nor an empty page of Settings, for the same reason)
            } else if within(&top, &|w| w.type_().name() == "AdwBackButton") {
                // (nor libadwaita's own button back, which it forgets then, too)
            } else if within(&top, &|w| w.has_css_class("message-area")) {
                // (nor what it asks: it is a part of itself)
            } else if !["GtkTooltipWindow", "AdwGizmo", "AdwBreakpointBin", "AdwFloatingSheet", "AdwBottomSheet", "GtkWindowHandle"].contains(&w.type_().name()) {
                // (those are GTK's one tooltip, and the bare frame of a dialog: libadwaita 1.5 keeps some of itself, with nothing in it)
                // (whom something holds beside what it stands in: that is where to look)
                if w == top && std::env::var_os("CHUCK_WHO").is_some() && TOLD.fetch_add(1, std::sync::atomic::Ordering::Relaxed) < 40 {
                    eprintln!("{} is held by:\n   {}", top.type_().name(), holders(&top).join("\n   "));
                }
                let held = w.ref_count().saturating_sub(1 + w.parent().is_some() as u32 + (w == top) as u32);
                *kinds.entry(format!("in {} .{}: {} .{}{}", top.type_().name(), top.css_classes().join("."), w.type_().name(), w.css_classes().join("."),
                                     if held > 0 { format!(", held {held} times") } else { String::new() })).or_default() += 1;
            }
        }
        let many = (talks.len() > 18).then(|| format!("{} conversations and right sides", talks.len()));
        kinds.into_iter().map(|(k, n)| format!("{n} × {k}")).chain(many).collect()
    }
}

/// Who has the address of it in memory: every place, with what stands around it (`CHUCK_WHO=1`, to find what keeps a stray).
#[cfg(target_pointer_width = "64")]
pub fn holders(w: &gtk::Widget) -> Vec<String> {
    use std::os::unix::fs::FileExt;
    let Ok(mem) = std::fs::File::open("/proc/self/mem") else { return vec![] };
    let word = |at: usize| { let mut b = [0u8; 8]; mem.read_exact_at(&mut b, at as u64).ok().map(|_| usize::from_ne_bytes(b)) };
    fn kinds(t: glib::Type, out: &mut std::collections::HashMap<usize, String>) {
        out.insert(t.into_glib(), t.name().to_string());
        t.children().iter().for_each(|c| kinds(*c, out));
    }
    let mut known = Default::default();
    kinds(glib::Type::OBJECT, &mut known);
    kinds(gtk::EventController::static_type(), &mut known);
    // an object begins with its class, a class with its type
    let kind = |at: usize| (at > 4096 && at.is_multiple_of(8)).then(|| word(at)).flatten().filter(|c| *c > 4096 && c.is_multiple_of(8)).and_then(word).and_then(|t| known.get(&t)).cloned();
    let me = w.as_ptr() as usize;
    let mut found = Vec::new();
    for l in std::fs::read_to_string("/proc/self/maps").unwrap_or_default().lines().filter(|l| l.contains(" rw") && !l.contains("[stack")) {
        let Some((a, b)) = l.split(' ').next().and_then(|r| r.split_once('-')).and_then(|(a, b)| Some((usize::from_str_radix(a, 16).ok()?, usize::from_str_radix(b, 16).ok()?))) else { continue };
        let mut all = vec![0u8; b - a];
        if mem.read_exact_at(&mut all, a as u64).is_err() {
            continue;
        }
        for (i, c) in all.chunks_exact(8).enumerate().filter(|(_, c)| usize::from_ne_bytes((*c).try_into().unwrap()) == me) {
            let (_, at) = (c, a + i * 8);
            // (the object it stands in, if it is one)
            let of = (0..160).find_map(|n| kind(at - n * 8).map(|k| format!("in {k} +{}", n * 8)));
            let around: Vec<String> = (-4i64..=4).map(|n| (at as i64 + n * 8) as usize).filter_map(word)
                .map(|v| kind(v).unwrap_or_else(|| if v < 1 << 20 { v.to_string() } else { "…".into() })).collect();
            found.push(format!("{at:x} {} [{}]", of.unwrap_or_default(), around.join(", ")));
        }
    }
    found
}

/// Chuck's window (not one of its dialogs).
pub fn root() -> Option<gtk::Window> {
    gtk::Window::list_toplevels().into_iter().filter_map(|w| w.downcast::<gtk::Window>().ok()).find(|w| w.is_visible() && w.has_css_class("main-window"))
}

/// The window's ✕, and "Stop and close" once that is asked, should a job still be at work.
#[allow(dead_code)]
pub fn close(win: &gtk::Window) {
    win.close();
    stop_and_close();
}

#[allow(dead_code)]
pub fn stop_and_close() {
    glib::timeout_add_local(std::time::Duration::from_millis(50), || {
        let Some((_, on)) = on_screen() else { return glib::ControlFlow::Continue };
        if let Some(b) = on.iter().filter_map(|w| w.downcast_ref::<gtk::Button>()).find(|b| b.label().is_some_and(|l| l == "Stop and close")) {
            b.emit_clicked();
            return glib::ControlFlow::Break;
        }
        glib::ControlFlow::Continue
    });
}

pub fn press(w: &gtk::Widget, key: gdk::Key, mut mods: gdk::ModifierType) {
    // (what is Ctrl elsewhere is ⌘ on a Mac)
    if cfg!(target_os = "macos") && mods.contains(gdk::ModifierType::CONTROL_MASK) {
        mods = (mods - gdk::ModifierType::CONTROL_MASK) | gdk::ModifierType::META_MASK;
    }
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

/// Rows that a newer GTK makes hundreds of pixels too tall: there a horizontal box is at least as tall as the tallest of
/// its children would be when nobody says how wide it is, and a grid with words in it takes that for "as narrow as you
/// can be". (GTK 4.14, which this may run on, doesn't yet.)
pub fn too_tall(on: &[gtk::Widget]) -> Vec<String> {
    on.iter().filter_map(|w| w.downcast_ref::<gtk::Box>()).filter(|b| b.is_mapped() && b.width() > 0 && b.orientation() == gtk::Orientation::Horizontal && !b.is_homogeneous()).filter_map(|b| {
        let way = gtk::Orientation::Vertical;
        let tall = b.measure(way, b.width().max(b.measure(gtk::Orientation::Horizontal, -1).0)).1;
        let child = std::iter::successors(b.first_child(), |c| c.next_sibling()).filter(|c| c.should_layout()).max_by_key(|c| c.measure(way, -1).0)?;
        let least = child.measure(way, -1).0;
        (least > tall + 6).then(|| {
            let within: Vec<String> = std::iter::successors(Some(b.clone().upcast::<gtk::Widget>()), |w| w.parent()).take(5).map(|w| format!("{}.{}", w.type_().name(), w.css_classes().join("."))).collect();
            format!("a row of {tall} px would be {least} px with a newer GTK: {} in {} «{}»", child.type_().name(), within.join(" < "), words(b.upcast_ref()))
        })
    }).collect()
}

/// What the toolkit complains about, each with what was done last (`now`).
pub fn complaints(now: &Arc<Mutex<String>>) -> Arc<Mutex<Vec<String>>> {
    let wrong: Arc<Mutex<Vec<String>>> = Arc::default();
    let (n1, w1, mut told) = (now.clone(), wrong.clone(), std::collections::HashSet::new());
    glib::timeout_add_local(std::time::Duration::from_millis(700), move || {
        for t in on_screen().map(|(_, on)| too_tall(&on)).unwrap_or_default() {
            let kind = t.split(": ").nth(1).and_then(|t| t.split(" «").next()).unwrap_or("").to_string();
            if told.insert(kind) {
                let at = n1.lock().unwrap().clone();
                eprintln!("after {at}: {t}");
                w1.lock().unwrap().push(format!("after {at}: {t}"));
            }
        }
        glib::ControlFlow::Continue
    });
    let (n2, w2) = (now.clone(), wrong.clone());
    glib::log_set_writer_func(move |level, fields| {
        if matches!(level, glib::LogLevel::Critical | glib::LogLevel::Warning | glib::LogLevel::Error) {
            let said = fields.iter().find(|f| f.key() == "MESSAGE").and_then(|f| f.value_str()).unwrap_or("").to_string();
            // (GTK's own, about how it gets its pictures onto a Mac's screen: nothing of it is the window's doing)
            if cfg!(target_os = "macos") && ["gdk_frame_timings_presented", "gdk_macos_monitor", "GDK_IS_MACOS_", "gdk_surface_thaw_updates"].iter().any(|t| said.contains(t)) {
                return glib::LogWriterOutput::Handled;
            }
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
            let machine = ["dconf", "GSettings", "portal", "theme", "Vulkan", "EGL", "GLX", "accessibility", "a11y", "ibus", "Locale not supported", "session bus", "D-Bus", "DBus", "dbus", "DBUS", "settings schema", "Failed to launch handler"];
            // GTK's own: a menu whose place is beside the screen, what it draws again before it's laid out, its cursor, and a window
            // that is dragged with nobody to manage it (GTK does that itself then, and loses count of what is pressed). And a tooltip
            // that asks one of GTK's own menus, as text fields have, for its place when it's closed (`mouse` looks after Chuck's).
            // And its file chooser: a home without bookmarks, and a drive that doesn't say how much room it has
            let gtks = ["gdk_monitor_get_geometry", "GDK_IS_SURFACE (surface)' failed", "without a current allocation", "unexpected blinking", "Broken accounting of active state", "gdk_frame_timings_submitted", "gtk-3.0/bookmarks", "Failed to measure available space"].iter().any(|m| said.contains(m));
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
    // (what the desktop's own bus started for anybody, a portal say, is the bus's)
    let ours = |pid: u32| std::fs::read(format!("/proc/{pid}/environ")).is_ok_and(|e| {
        let e = String::from_utf8_lossy(&e);
        e.split('\0').any(|v| v == format!("HOME={}", home.display())) && !e.split('\0').any(|v| v.starts_with("DBUS_STARTER_"))
    });
    std::fs::read_dir("/proc").into_iter().flatten().flatten().filter_map(|p| p.file_name().to_str()?.parse::<u32>().ok())
        .filter(|p| *p != std::process::id() && ours(*p)).map(|p| std::fs::read_to_string(format!("/proc/{p}/cmdline")).unwrap_or_default().replace('\0', " ")).filter(|c| !c.trim().is_empty() && !c.contains("dbus") && !c.contains("dconf-service")).collect()
}
