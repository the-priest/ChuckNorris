//! chuck-ui — the GTK4 window: talk to Chuck, watch it work, see its checks
//! pass.

#![allow(clippy::type_complexity)] // callbacks: `Rc<dyn Fn(…)>`

mod bars;
mod carried;
mod chat;
mod code;
mod fonts;
mod formula;
mod glide;
mod glyphs;
mod icons;
mod md;
mod media;
mod motion;
mod outlines;
mod palette;
mod pick;
mod panel;
mod sideways;
mod unfold;
mod style;
mod viewer;
mod vitals;
mod window;
mod words;
mod wrap;

pub use carried::lib as own_gtk;
#[doc(hidden)]
pub use unfold::Unfold;
pub use window::Options;

use adw::prelude::*;
use gtk::pango;

/// The key that shortcuts go with: Ctrl, and on a Mac the one with the ⌘.
pub(crate) const CMD: gtk::gdk::ModifierType = if cfg!(target_os = "macos") { gtk::gdk::ModifierType::META_MASK } else { gtk::gdk::ModifierType::CONTROL_MASK };

/// "Ctrl+N", as this computer's keyboard has it: "⌘N" on a Mac.
pub(crate) fn keys(said: &str) -> std::borrow::Cow<'_, str> {
    if cfg!(target_os = "macos") { on_a_mac(said).into() } else { said.into() }
}

fn on_a_mac(said: &str) -> String {
    said.replace("Ctrl+Plus", "⌘+").replace("Ctrl+Minus", "⌘−").replace("Ctrl and + or −", "⌘ and + or −").replace("Ctrl +", "⌘+").replace("Ctrl −", "⌘−").replace("Ctrl 0", "⌘0")
        .replace("Ctrl+", "⌘").replace("Alt+", "⌥").replace("Shift+", "⇧")
}

/// Text a GTK widget can take, whatever a model, a command or a file put in
/// it: GTK refuses a NUL (a panic, and the window gone), what steers a
/// terminal would be little boxes, and marks that turn the writing round
/// could pass one command off as another. And a joiner with nothing before it to join to (half of an emoji that was cut)
/// goes: after Arabic, Hebrew or Thai Pango 1.52 ends the whole program of it.
pub(crate) fn shown(s: &str) -> std::borrow::Cow<'_, str> {
    let steers = |c: char| matches!(c, '\0'..='\x08' | '\x0b' | '\x0c' | '\x0e'..='\x1f' | '\x7f'..='\u{9f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    let s = joined(s);
    if !s.contains(steers) {
        return s;
    }
    static COLOURS: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(||
        regex::Regex::new(r"\x1b(?:\[[0-?]*[ -/]*[@-~]|\][^\x07\x1b]*(?:\x07|\x1b\\)|[@-Z\\^_])").expect("a fixed pattern"));
    COLOURS.replace_all(&s, "").replace(steers, "").into()
}

fn joined(s: &str) -> std::borrow::Cow<'_, str> {
    const JOINER: char = '\u{200d}';
    if !s.contains(JOINER) {
        return s.into();
    }
    let mut before = ' ';
    s.chars().filter(|c| {
        let stays = *c != JOINER || !(before.is_whitespace() || before == JOINER);
        if stays { before = *c }
        stays
    }).collect::<String>().into()
}

/// Is it written from right to left? Its first letter says.
pub(crate) fn from_right(text: &str) -> bool {
    text.chars().find(|c| c.is_alphabetic()).is_some_and(|c| matches!(c, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}'))
}

/// It begins with a capital, unless it begins with a name: `parse('') returns []`, `src/a.rs is there`, `npm test passes`.
pub(crate) fn sentence(s: &str) -> String {
    const NAMES: &[&str] = &["git", "npm", "npx", "pip", "pytest", "cargo", "docker", "curl", "ssh", "node", "python", "apt", "sudo", "systemctl", "ffmpeg", "nginx", "bash", "chuck"];
    let word = s.split_whitespace().next().unwrap_or_default().trim_end_matches([',', ':', '.', ';', '!', '?']);
    let mut c = s.chars();
    match c.next() {
        Some(f) if !NAMES.contains(&word) && word.chars().all(|c| c.is_lowercase() || "'’-".contains(c)) => f.to_uppercase().collect::<String>() + c.as_str(),
        _ => s.to_string(),
    }
}

/// `2026-12-23 11:38` as people say it: today at 11:38, yesterday at 9:05, 3 Dec at 17:20.
pub(crate) fn when(stamp: &str) -> String {
    let today = chuck_store::ledger::local_stamp("%Y-%m-%d");
    let before = chuck_store::ledger::stamp_at(std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) - 86_400, "%Y-%m-%d");
    said_when(stamp, &today, &before)
}

fn said_when(stamp: &str, today: &str, yesterday: &str) -> String {
    let Some((day, time)) = stamp.split_once(' ') else { return stamp.into() };
    let time = time.strip_prefix('0').filter(|t| !t.starts_with(':')).unwrap_or(time);
    let parts: Vec<&str> = day.split('-').collect();
    let day = match (day, &parts[..]) {
        (d, _) if d == today => "today".into(),
        (d, _) if d == yesterday => "yesterday".into(),
        (_, [y, m, d]) => {
            let month = m.parse::<usize>().ok().and_then(|m| ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"].get(m.wrapping_sub(1)).copied());
            let Some(month) = month else { return stamp.into() };
            format!("{} {month}{}", d.trim_start_matches('0'), if today.starts_with(y) { String::new() } else { format!(" {y}") })
        }
        _ => return stamp.into(),
    };
    format!("{day} at {time}")
}

/// Words on the screen, as wide as their place lets them be.
pub(crate) fn label(text: &str, classes: &[&str]) -> gtk::Label {
    // (a command is shown to its last letter: you say yes to it)
    let text = if classes.contains(&"cmd-text") { text.into() } else { md::cut_words(text) };
    let l = gtk::Label::builder().label(&*shown(&text)).xalign(0.0).wrap(true).wrap_mode(pango::WrapMode::WordChar).build();
    l.set_attributes(Some(&plain_look(&l.text())));
    for c in classes {
        l.add_css_class(c);
    }
    steady(&l);
    l.connect_label_notify(steady);
    // (one line, cut where its place ends, needs none of it)
    l.connect_wrap_notify(|l| if !l.wraps() { l.set_width_chars(-1) });
    l
}

/// Texts longer than this are laid out in stretches.
const LONG: usize = 400;

/// What every label of these words looks like.
pub(crate) fn plain_look(text: &str) -> pango::AttrList {
    let list = pango::AttrList::new();
    // (a hyphen where a key or an address is broken would look like a part of it)
    list.insert(pango::AttrInt::new_insert_hyphens(false));
    for r in stretches(text).into_iter().step_by(2) {
        let mut a = pango::AttrInt::new_fallback(true);
        a.set_start_index(r.start as u32);
        a.set_end_index(r.end as u32);
        list.insert(a);
    }
    list
}

/// For each line of a word without an end (a key, a picture as text) Pango shapes all the rest of it anew: one of
/// 6,000 letters took seven seconds. What has an attribute of its own is shaped by itself, so every second stretch
/// gets one that changes nothing (take another font where a letter is missing). Every second: GTK makes one of
/// neighbours that are the same.
fn stretches(text: &str) -> Vec<std::ops::Range<usize>> {
    // (never between letters that belong together: an accent, joined writing)
    let own = |c: char| c.is_ascii() || matches!(c, '\u{3000}'..='\u{9fff}' | '\u{ac00}'..='\u{d7a3}' | '\u{ff01}'..='\u{ff60}');
    let (mut all, mut from, mut was) = (vec![], 0, ' ');
    if text.len() > LONG {
        for (i, c) in text.char_indices() {
            if i - from >= 100 && was == ' ' || i - from >= 160 && own(was) && own(c) {
                all.push(from..i);
                from = i;
            }
            was = c;
        }
        all.push(from..text.len());
    }
    all
}

/// The same for a field somebody types in or pastes a key into. (Here only one attribute divides the words: no other
/// font. So it is for letters that every font has.)
pub(crate) fn in_stretches(v: &gtk::TextView) {
    let tag = gtk::TextTag::builder().fallback(false).build();
    v.buffer().tag_table().add(&tag);
    v.buffer().connect_changed(move |b| {
        let (from, to) = b.bounds();
        b.remove_tag(&tag, &from, &to);
        let t = b.text(&from, &to, true);
        if t.len() <= LONG || !t.split(char::is_whitespace).any(|w| w.len() > LONG) {
            return;
        }
        let mut at = 0;
        for (n, r) in stretches(&t).into_iter().enumerate() {
            let end = at + t[r.clone()].chars().count() as i32;
            if n % 2 == 0 && t[r].is_ascii() {
                b.apply_tag(&tag, &b.iter_at_offset(at), &b.iter_at_offset(end));
            }
            at = end;
        }
    });
}

/// How narrow a label with a word of hundreds of letters (a key, a hash, an
/// address) or a page of words could get is worked out letter by letter, for
/// up to a second, again and again: such a one gets a least width.
fn steady(l: &gtk::Label) {
    let t = l.text();
    if t.len() > LONG {
        l.set_attributes(Some(&plain_look(&t)));
    }
    // (a table's cell stands beside others)
    let least = if l.has_css_class("md-cell") { 12 } else { 24 };
    if l.width_chars() < least && l.wraps() && (l.text().len() > 1000 || l.text().split(char::is_whitespace).any(|w| w.len() > 120 && w.chars().count() > 120)) {
        l.set_width_chars(least);
    }
}

/// Work that may take a while (a program is asked, the disk is gone through) beside the window, which goes on
/// meanwhile; `then` has what came of it.
pub(crate) fn beside<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static, then: impl FnOnce(T) + 'static) {
    gtk::glib::spawn_future_local(async move {
        if let Ok(v) = gtk::gio::spawn_blocking(work).await {
            then(v);
        }
    });
}

/// A bar on top with the window's buttons where the desktop has them. Some want the program's picture and its menu
/// there, too: Chuck says itself who it is, and once is enough.
pub(crate) fn head() -> adw::HeaderBar {
    let h = adw::HeaderBar::new();
    if let Some(s) = gtk::Settings::default() {
        s.bind_property("gtk-decoration-layout", &h, "decoration-layout").transform_to(|_, l: Option<String>| Some(l.map(|l| buttons_only(&l)))).sync_create().build();
    }
    h
}

fn buttons_only(layout: &str) -> String {
    layout.split(':').map(|side| side.split(',').filter(|b| matches!(b.trim(), "minimize" | "maximize" | "close")).collect::<Vec<_>>().join(",")).collect::<Vec<_>>().join(":")
}

/// Close a dialog, also one that is only just opening.
pub(crate) fn shut(d: &adw::Dialog) {
    use adw::prelude::*;
    d.close();
    // (one that only just began to open goes on opening)
    let (d, tries) = (d.downgrade(), std::cell::Cell::new(0));
    gtk::glib::timeout_add_local(std::time::Duration::from_millis(30), move || {
        let there = d.upgrade().filter(|d| d.root().and_downcast::<adw::ApplicationWindow>().is_some_and(|w| w.visible_dialog().as_ref() == Some(d)));
        tries.set(tries.get() + 1);
        match there.filter(|_| tries.get() <= 20) {
            Some(d) => { d.close(); gtk::glib::ControlFlow::Continue }
            None => gtk::glib::ControlFlow::Break,
        }
    });
}

/// A menu that was opened by hand (`set_parent`) goes. GTK may still take it for what is under the pointer: a movement that was on
/// its way when it closed says so afterwards. It asks a menu that is gone for its place then, and the window crashes. One
/// that can't be used any more is let go of first. And what is in it goes at once: its lines know the menu they close, and would
/// keep each other for as long as the window is open.
pub(crate) fn away(p: &gtk::Popover) {
    use gtk::prelude::*;
    if p.parent().is_some() {
        p.set_sensitive(false);
        p.unparent();
        p.set_child(gtk::Widget::NONE);
    }
}

/// A dialog that has closed goes for good, with everything in it. Its buttons know the fields they read and those the buttons,
/// and such a ring never lets go of itself: Settings, with every page looked at, are two thousand widgets each time. Nobody can
/// press any of it now, so nothing in it has to listen any more.
pub(crate) fn over_with(w: &gtk::Widget) {
    use gtk::glib::{self, gobject_ffi, translate::ToGlibPtr};
    use gtk::prelude::*;
    use std::ffi::CStr;
    const HEARD: &[&CStr] = &[c"clicked", c"toggled", c"activate", c"activated", c"changed", c"search-changed", c"stop-search", c"entry-activated", c"apply", c"row-selected", c"row-activated",
        c"key-pressed", c"pressed", c"released", c"map", c"response", c"closed"];
    const TOLD: &[&CStr] = &[c"selected", c"active", c"value", c"expanded", c"text"];
    fn deaf(o: &glib::Object) {
        let me: *mut gobject_ffi::GObject = o.to_glib_none().0;
        let of = |signal: u32, detail: u32, how: u32| if signal != 0 {
            // (only looks for handlers of that signal at `o`, which is there: it is held here)
            unsafe { gobject_ffi::g_signal_handlers_disconnect_matched(me, how, signal, detail, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut()) };
        };
        let kind = glib::translate::IntoGlib::into_glib(o.type_());
        for s in HEARD {
            of(unsafe { gobject_ffi::g_signal_lookup(s.as_ptr(), kind) }, 0, gobject_ffi::G_SIGNAL_MATCH_ID);
        }
        let notify = unsafe { gobject_ffi::g_signal_lookup(c"notify".as_ptr(), kind) };
        for p in TOLD {
            of(notify, unsafe { glib::ffi::g_quark_from_string(p.as_ptr()) }, gobject_ffi::G_SIGNAL_MATCH_ID | gobject_ffi::G_SIGNAL_MATCH_DETAIL);
        }
    }
    let mut next = w.first_child();
    while let Some(c) = next {
        next = c.next_sibling();
        over_with(&c);
    }
    for c in w.observe_controllers().iter::<glib::Object>().flatten().collect::<Vec<_>>() {
        deaf(&c);
    }
    deaf(w.upcast_ref());
}

/// What is hidden with the keyboard in it lets go of the keyboard at once. GTK 4.14 finds another place for it at the end of
/// the picture (it still does), but until then every further step of the same thing going away, a menu that closes and is
/// taken off its button, takes hold of it once more and forgets the hold before: it would stay in memory for good.
fn hidden_lets_go() {
    use gtk::glib::{self, ffi, gobject_ffi, translate::*};
    use gtk::prelude::*;
    unsafe extern "C" fn hidden(_: *mut gobject_ffi::GSignalInvocationHint, n: u32, v: *const gobject_ffi::GValue, _: ffi::gpointer) -> ffi::gboolean {
        // SAFETY: the first value of a signal is what it came from, and it lives until the signal is through
        let of = (n > 0).then(|| unsafe { &*(v as *const glib::Value) }.get::<gtk::Widget>().ok()).flatten();
        if let Some((w, r)) = of.and_then(|w| w.root().filter(|r| r.upcast_ref::<gtk::Widget>() != &w).map(|r| (w, r))) {
            if r.focus().is_some_and(|f| f == w || f.is_ancestor(&w)) {
                r.set_focus(gtk::Widget::NONE);
            }
        }
        true.into_glib()
    }
    // (its signals are known once there was one)
    let _ = gtk::Label::new(None);
    // SAFETY: "hide" is a signal of every widget, and the hook is a plain function
    unsafe {
        let hide = gobject_ffi::g_signal_lookup(c"hide".as_ptr(), gtk::Widget::static_type().into_glib());
        gobject_ffi::g_signal_add_emission_hook(hide, 0, Some(hidden), std::ptr::null_mut(), None);
    }
}

/// The frames of a closed dialog, taken out of each other. GTK 4.14 forgets to let go of what has the keyboard when it is
/// hidden twice in a moment, and that happens to all of an open dialog when the window gets narrow: then a bare frame stays
/// in memory, and not the whole page.
pub(crate) fn emptied(w: &gtk::Widget) {
    use adw::prelude::*;
    let nothing = gtk::Widget::NONE;
    let inside: Vec<gtk::Widget> = if let Some(s) = w.downcast_ref::<motion::Soft>() {
        s.leave().into_iter().collect()
    } else if let Some(b) = w.downcast_ref::<gtk::Box>() {
        std::iter::from_fn(|| b.first_child().inspect(|c| b.remove(c))).collect()
    } else if let Some(s) = w.downcast_ref::<adw::NavigationSplitView>() {
        let two = [s.sidebar(), s.content()];
        s.set_sidebar(None::<&adw::NavigationPage>);
        s.set_content(None::<&adw::NavigationPage>);
        two.into_iter().flatten().map(|p| p.upcast()).collect()
    } else if let Some(p) = w.downcast_ref::<adw::NavigationPage>() {
        p.child().inspect(|_| p.set_child(nothing)).into_iter().collect()
    } else if let Some(s) = w.downcast_ref::<gtk::Stack>() {
        std::iter::from_fn(|| s.first_child().inspect(|c| s.remove(c))).collect()
    } else if let Some(p) = w.downcast_ref::<adw::PreferencesPage>() {
        // (what stands in it are its groups, somewhere inside)
        fn groups(w: &gtk::Widget, out: &mut Vec<adw::PreferencesGroup>) {
            if let Some(g) = w.downcast_ref::<adw::PreferencesGroup>() { return out.push(g.clone()) }
            std::iter::successors(w.first_child(), |c| c.next_sibling()).for_each(|c| groups(&c, out));
        }
        let mut all = Vec::new();
        groups(p.upcast_ref(), &mut all);
        all.iter().for_each(|g| p.remove(g));
        return;
    } else if let Some(v) = w.downcast_ref::<adw::ToolbarView>() {
        v.content().inspect(|_| v.set_content(nothing)).into_iter().collect()
    } else {
        return;
    };
    inside.iter().for_each(emptied);
}

/// Right after what is happening now (a click, a key), before anything is drawn. Not when the window has nothing
/// else to do: while a lot is drawn that comes late, and what was to be written down then would be out of order.
pub(crate) fn next(f: impl FnOnce() + 'static) {
    let mut f = Some(f);
    gtk::glib::source::idle_add_local_full(gtk::glib::Priority::DEFAULT, move || {
        if let Some(f) = f.take() {
            f();
        }
        gtk::glib::ControlFlow::Break
    });
}

/// A reply as it is on the screen after being shown each of these, one after
/// the other (for the tests).
#[doc(hidden)]
pub fn drawn(grows: &[&str]) -> gtk::Widget {
    window::drawn(grows)
}

/// The conversation a restarted Chuck opens with.
pub(crate) const BACK: &str = "CHUCK_BACK";

/// Open the window; returns when it's closed — and nothing Chuck started
/// is left running.
pub fn run(mut opts: Options) -> i32 {
    // (for this window alone, not for what is started from it)
    if let Some(f) = std::env::var_os(BACK) {
        opts.back = Some(f.into());
        std::env::remove_var(BACK);
    }
    chuck_tools::open();
    chuck_store::crashlog::install();
    chuck_runtime::setup::migrate();
    let before = std::cell::Cell::new(Some(carried::begin()));
    fonts::bring();
    let app = adw::Application::builder().application_id("org.thepriest.chucknorris")
        .flags(gtk::gio::ApplicationFlags::NON_UNIQUE).build();
    app.connect_activate(move |app| {
        if let Some(b) = before.take() {
            carried::end(b);
        }
        window::build(app, opts.clone());
    });
    let code = app.run_with_args::<&str>(&[]).value();
    chuck_tools::close();
    code
}

#[cfg(test)]
mod tests {
    #[test]
    fn keys_are_called_what_stands_on_them() {
        for (said, mac) in [("Ctrl+N", "⌘N"), ("Ctrl+Plus", "⌘+"), ("Ctrl 0", "⌘0"), ("Copy it (Ctrl+C)", "Copy it (⌘C)"), ("F1", "F1"), ("Alt+Up", "⌥Up")] { assert_eq!(crate::on_a_mac(said), mac); }
        if !cfg!(target_os = "macos") { assert_eq!(crate::keys("Ctrl+N"), "Ctrl+N"); }
    }

    #[test]
    fn a_long_text_is_laid_out_in_stretches_that_keep_together_what_belongs_together() {
        let key = "aB3/".repeat(2000);
        for t in [key.clone(), "a word and one more ".repeat(300), "漢字".repeat(900), "مرحبا بك في ".repeat(200), format!("e\u{301}{key}é"), "é".repeat(3000), "😀".repeat(600)] {
            let all = super::stretches(&t);
            assert_eq!(all.iter().map(|r| &t[r.clone()]).collect::<String>(), t, "nothing is left out");
            for r in &all[1..] {
                let (a, b) = (t[..r.start].chars().next_back().unwrap(), t[r.start..].chars().next().unwrap());
                assert!(a == ' ' || a.is_ascii() && b.is_ascii() || a > '\u{3000}' && b > '\u{3000}' && a < '\u{ff61}', "{a:?} and {b:?} are apart");
            }
        }
        assert!(super::stretches(&key).iter().all(|r| r.len() <= 161));
        assert!(super::stretches("short").is_empty());
        // (joined writing without a blank stays one)
        assert_eq!(super::stretches(&"ب".repeat(900)).len(), 1);
    }

    #[test]
    fn of_what_a_desktop_wants_on_top_the_buttons_stay() {
        for (is, was) in [(":minimize,maximize,close", "icon:minimize,maximize,close"), (":close", "appmenu:close"), ("close,maximize:", "close,maximize:icon,menu"),
                          ("close:", " icon,close:"), ("", ""), (":", "icon:menu"), ("minimize", "minimize")] {
            assert_eq!(super::buttons_only(was), is, "{was}");
        }
    }

    #[test]
    fn a_line_begins_with_a_capital_and_a_name_stays() {
        for (s, is) in [("the disk has room: yes", "The disk has room: yes"), ("it's there", "It's there"), ("éteindre", "Éteindre"), ("", ""), ("parse('') returns []", "parse('') returns []"),
                        ("src/a.rs is there", "src/a.rs is there"), ("npm test passes", "npm test passes"), ("iPhone is found", "iPhone is found"), ("3 left", "3 left"), ("done.", "Done.")] {
            assert_eq!(super::sentence(s), is);
        }
    }

    #[test]
    fn a_moment_as_people_say_it() {
        for (t, is) in [("2026-12-23 11:38", "today at 11:38"), ("2026-12-22 09:05", "yesterday at 9:05"), ("2026-12-03 00:20", "3 Dec at 0:20"), ("2025-01-10 17:00", "10 Jan 2025 at 17:00"), ("soon", "soon"), ("2026-13-01 10:00", "2026-13-01 10:00")] {
            assert_eq!(super::said_when(t, "2026-12-23", "2026-12-22"), is);
        }
    }
}
