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

/// Text a GTK widget can take: GTK refuses a NUL (a panic, and the window
/// gone), whatever a model, a command or a file put in it.
pub(crate) fn shown(s: &str) -> std::borrow::Cow<'_, str> {
    if s.contains('\0') { s.replace('\0', "").into() } else { s.into() }
}

use adw::prelude::*;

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
