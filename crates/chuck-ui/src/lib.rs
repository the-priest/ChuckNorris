//! chuck-ui — the GTK4 window: talk to Chuck, watch it work, see its checks
//! pass.

#![allow(clippy::type_complexity)] // callbacks: `Rc<dyn Fn(…)>`

mod chat;
mod glyphs;
mod icons;
mod md;
mod media;
mod palette;
mod panel;
mod style;
mod vitals;
mod window;

pub use window::Options;

use adw::prelude::*;
use gtk::pango;

/// Text a GTK widget can take, whatever a model, a command or a file put in
/// it: GTK refuses a NUL (a panic, and the window gone), what steers a
/// terminal would be little boxes, and marks that turn the writing round
/// could pass one command off as another.
pub(crate) fn shown(s: &str) -> std::borrow::Cow<'_, str> {
    let steers = |c: char| matches!(c, '\0'..='\x08' | '\x0b' | '\x0c' | '\x0e'..='\x1f' | '\x7f'..='\u{9f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    if !s.contains(steers) {
        return s.into();
    }
    static COLOURS: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(||
        regex::Regex::new(r"\x1b(?:\[[0-?]*[ -/]*[@-~]|\][^\x07\x1b]*(?:\x07|\x1b\\)|[@-Z\\^_])").expect("a fixed pattern"));
    COLOURS.replace_all(s, "").replace(steers, "").into()
}

/// Is it written from right to left? Its first letter says.
pub(crate) fn from_right(text: &str) -> bool {
    text.chars().find(|c| c.is_alphabetic()).is_some_and(|c| matches!(c, '\u{590}'..='\u{8ff}' | '\u{fb1d}'..='\u{fdff}' | '\u{fe70}'..='\u{feff}'))
}

/// Words on the screen, as wide as their place lets them be.
pub(crate) fn label(text: &str, classes: &[&str]) -> gtk::Label {
    let l = gtk::Label::builder().label(&*shown(text)).xalign(0.0).wrap(true).wrap_mode(pango::WrapMode::WordChar).build();
    // (a hyphen where a key or an address is broken would look like a part of it)
    let plain = pango::AttrList::new();
    plain.insert(pango::AttrInt::new_insert_hyphens(false));
    l.set_attributes(Some(&plain));
    for c in classes {
        l.add_css_class(c);
    }
    steady(&l);
    l.connect_label_notify(steady);
    // (one line, cut where its place ends, needs none of it)
    l.connect_wrap_notify(|l| if !l.wraps() { l.set_width_chars(-1) });
    l
}

/// How narrow a label with a word of hundreds of letters (a key, a hash, an
/// address) or a page of words could get is worked out letter by letter, for
/// up to a second, again and again: such a one gets a least width.
fn steady(l: &gtk::Label) {
    // (a table's cell stands beside others)
    let least = if l.has_css_class("md-cell") { 12 } else { 24 };
    if l.width_chars() < least && l.wraps() && (l.text().len() > 1000 || l.text().split(char::is_whitespace).any(|w| w.len() > 120 && w.chars().count() > 120)) {
        l.set_width_chars(least);
    }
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

/// Open the window; returns when it's closed — and nothing Chuck started
/// is left running.
pub fn run(opts: Options) -> i32 {
    chuck_store::crashlog::install();
    chuck_runtime::setup::migrate();
    let app = adw::Application::builder().application_id("org.thepriest.chucknorris")
        .flags(gtk::gio::ApplicationFlags::NON_UNIQUE).build();
    app.connect_activate(move |app| window::build(app, opts.clone()));
    let code = app.run_with_args::<&str>(&[]).value();
    chuck_tools::kill_all();
    code
}
