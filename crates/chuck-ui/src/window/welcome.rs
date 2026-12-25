//! The first thing you see: what Chuck is for, and (once) the key it needs.

use super::*;
use chuck_model::PROVIDERS;
use chuck_runtime::account;

pub(super) struct Welcome {
    /// Over the box you type in: who this is.
    pub root: gtk::Box,
    /// Hidden once an AI is connected.
    pub connect: gtk::Box,
    /// Where the key goes: the first thing to type.
    pub key: gtk::PasswordEntry,
    /// Chuck's mark, smaller there.
    pub mark: gtk::Image,
    /// What is read there, with nothing behind it.
    pub words: [gtk::Label; 2],
    /// The service, its key and the button: under each other there.
    pub service: gtk::Box,
}

pub(super) fn welcome(slot: &Rc<RefCell<Option<Shared>>>) -> Welcome {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 0);
    b.set_valign(gtk::Align::End);
    b.set_margin_top(16);
    b.set_margin_bottom(10);
    b.set_margin_start(24);
    b.set_margin_end(24);
    let mark = gi(92);
    mark.set_halign(gtk::Align::Center);
    b.append(&mark);
    let hero = label("What needs doing?", &["hero"]);
    hero.set_xalign(0.5);
    hero.set_justify(gtk::Justification::Center);
    hero.set_margin_top(16);
    b.append(&hero);
    let lede = label("Your computer, your phone, the web, documents, code. I keep going until it's done.", &["lede"]);
    lede.set_xalign(0.5);
    lede.set_justify(gtk::Justification::Center);
    lede.set_max_width_chars(90);
    lede.set_margin_top(8);
    b.append(&lede);
    let (connect, service, key) = connect_card(slot);
    connect.set_margin_top(24);
    // (as wide as the box below it)
    b.append(&adw::Clamp::builder().maximum_size(760).tightening_threshold(760).child(&connect).build());
    Welcome { root: b, connect, key, mark, words: [hero, lede], service }
}

/// What to begin with, for whoever is new here: what it says, and what then stands in the box, to be gone on with.
const IDEAS: [(&str, &str); 4] = [
    ("Why is it so slow?", "Why is this computer so slow? Look into it, and fix what you can."),
    ("Tidy my Downloads", "Sort my Downloads into folders that make sense. Tell me your plan first."),
    ("Write a letter", "Write a letter for me: "),
    ("Build a website", "Build me a small website for "),
];
/// So many conversations, and nobody is new any more.
const NEW: usize = 3;

/// Under the box you type in, while there is nothing in it.
pub(super) fn ideas(input: &gtk::TextView, connect: &gtk::Box) -> gtk::Box {
    let row = crate::wrap::Wrap::new(8, false);
    row.set_halign(gtk::Align::Center);
    for (name, ask) in IDEAS {
        let b = gtk::Button::with_label(name);
        b.add_css_class("idea");
        b.set_tooltip_text(Some(ask.trim()));
        let input = input.clone();
        b.connect_clicked(move |_| {
            let buf = input.buffer();
            buf.set_text(ask);
            buf.place_cursor(&buf.end_iter());
            input.grab_focus();
        });
        row.append(&b);
    }
    // (they fade where they stand, and nothing moves for it)
    let r = row.clone();
    input.buffer().connect_changed(move |b| r.set_sensitive(b.char_count() == 0));
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.set_margin_top(2);
    root.set_margin_start(24);
    root.set_margin_end(24);
    root.append(&row);
    // (first things first: an AI)
    connect.bind_property("visible", &row, "visible").invert_boolean().sync_create().build();
    root.set_visible(false);
    root
}

/// There are `n` conversations.
pub(super) fn show_ideas(ideas: &gtk::Box, n: usize) {
    ideas.set_visible(n < NEW);
}

/// From nothing to a first job: which service, its key, does it work.
fn connect_card(slot: &Rc<RefCell<Option<Shared>>>) -> (gtk::Box, gtk::Box, gtk::PasswordEntry) {
    let c = gtk::Box::new(gtk::Orientation::Vertical, 10);
    c.add_css_class("connect");
    c.set_visible(false);
    c.append(&label("First, an AI for Chuck to think with", &["idea-title"]));
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let names: Vec<&str> = PROVIDERS.iter().filter(|p| !p.base.is_empty()).map(|p| p.name).collect();
    let list: Vec<&'static chuck_model::Provider> = PROVIDERS.iter().filter(|p| !p.base.is_empty()).collect();
    let which = gtk::DropDown::from_strings(&names);
    which.set_list_factory(Some(&menus::ticked(&which)));
    menus::roomy(which.upcast_ref(), gtk::Align::Start);
    row.append(&which);
    let key = gtk::PasswordEntry::builder().hexpand(true).show_peek_icon(true).placeholder_text("Paste its API key").build();
    row.append(&key);
    let go = gtk::Button::with_label("Connect");
    go.add_css_class("suggested-action");
    row.append(&go);
    c.append(&row);
    let say = label("", &["menu-sub"]);
    c.append(&say);
    let about = {
        let (say, key, list) = (say.clone(), key.clone(), list.clone());
        move |i: u32| {
            let p = list[(i as usize).min(list.len() - 1)];
            key.set_visible(p.needs_key());
            say.set_markup(&if p.needs_key() {
                format!("{}. <a href=\"{k}\">Make a key here</a>, then paste it. It stays on this computer.",
                        md::escape(&capital(p.about)), k = md::escape(p.keys))
            } else {
                format!("{}. Start it first, then press Connect.", md::escape(&capital(p.about)))
            });
        }
    };
    about(0);
    which.connect_selected_notify(move |w| about(w.selected()));
    // a pasted key often says whose it is
    let (w2, l2) = (which.clone(), list.clone());
    key.connect_changed(move |k| {
        if let Some(i) = chuck_model::provider::by_key(&k.text()).and_then(|p| l2.iter().position(|x| x.id == p.id)) {
            w2.set_selected(i as u32);
        }
    });
    let tried: Rc<dyn Fn()> = {
        let (which, key, go, say, slot) = (which.clone(), key.clone(), go.clone(), say.clone(), slot.clone());
        Rc::new(move || {
            let p = list[which.selected() as usize];
            let k = key.text().trim().to_string();
            if p.needs_key() && k.is_empty() {
                key.grab_focus();
                return;
            }
            go.set_sensitive(false);
            say.set_label(&format!("Asking {}…", p.name));
            let (go, say, key, slot) = (go.clone(), say.clone(), key.clone(), slot.clone());
            try_service(p, k, String::new(), move |r| {
                go.set_sensitive(true);
                match r {
                    Err(e) => say.set_label(&e),
                    Ok(_) => {
                        key.set_text("");
                        if let Some(sh) = slot.borrow().as_ref() {
                            let mut st = sh.borrow_mut();
                            load_models(&mut st);
                            st.refresh_header();
                            st.ui.input.grab_focus();
                        }
                    }
                }
            });
        })
    };
    // (somebody who has a Chuck elsewhere)
    let from = gtk::Button::with_label("I have a packed Chuck from another computer");
    from.add_css_class("flat");
    from.add_css_class("quiet-link");
    from.set_halign(gtk::Align::Start);
    let sl = slot.clone();
    from.connect_clicked(move |_| if let Some(sh) = sl.borrow().clone() { moving::bring(&sh) });
    c.append(&from);
    let t = tried.clone();
    go.connect_clicked(move |_| t());
    key.connect_activate(move |_| tried());
    (c, row, key)
}

pub(super) fn capital(s: &str) -> String {
    // (config.ini, ~/x, my_folder: a name stays as it is)
    if s.split_whitespace().next().is_some_and(|w| w.trim_end_matches(['.', ',', ':', ';']).contains(['.', '/', '_', '(', '='])) {
        return s.into();
    }
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Ask a service whether this key (and address) works, off the main thread;
/// saved and chosen only when it does. -> what it will think with.
pub(super) fn try_service(p: &'static chuck_model::Provider, key: String, base: String, then: impl FnOnce(Result<String, String>) + 'static) {
    let (tx, rx) = channel();
    std::thread::Builder::new().name("connect".into()).spawn(move || {
        let mut s = Settings::load();
        if !key.is_empty() {
            account::put(&mut s, p.id, "key", &key);
        }
        if !base.is_empty() {
            account::put(&mut s, p.id, "base", base.trim_end_matches('/'));
        }
        s.set("provider", p.id.into());
        let r = account::account_of(&s, p).and_then(|a| {
            let live = a.check(&s)?;
            let mut m = setup::models(&s);
            setup::settle(&mut m, &a, &live)?;
            s.save().map_err(|e| e.to_string())?;
            Ok(m.main)
        });
        let _ = tx.send(r);
    }).ok();
    let then = Cell::new(Some(then));
    glib::timeout_add_local(Duration::from_millis(80), move || match rx.try_recv() {
        Ok(r) => {
            if let Some(f) = then.take() {
                f(r);
            }
            glib::ControlFlow::Break
        }
        Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
        Err(_) => glib::ControlFlow::Break,
    });
}
