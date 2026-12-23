//! The first thing you see: what Chuck is for, and (once) the key it needs.

use super::*;
use chuck_model::PROVIDERS;
use chuck_runtime::account;

pub(super) struct Welcome {
    /// Over the box you type in: who this is.
    pub root: gtk::Box,
    /// Under it: ways to begin.
    pub ideas: gtk::Box,
    /// Hidden once an AI is connected.
    pub connect: gtk::Box,
    /// Where the key goes: the first thing to type.
    pub key: gtk::PasswordEntry,
    /// What a very narrow window does without.
    pub spare: Vec<gtk::Widget>,
    /// Chuck's mark, smaller there.
    pub mark: gtk::Image,
    /// The service, its key and the button: under each other there.
    pub service: gtk::Box,
}

/// (icon, what it says, what it means, what pressing it does)
const IDEAS: &[(&str, &str, &str, Idea)] = &[
    ("pulse", "Check this computer", "What's wrong and what's fine. Free, and it changes nothing", Idea::Run("/check")),
    ("wrench", "Fix a problem", "Say what's wrong. It finds the cause and repairs it", Idea::Type("Fix this: ")),
    ("search", "Find something out", "It reads the web and names its sources", Idea::Type("Find out ")),
    ("page", "Make a document", "Documents, spreadsheets, pictures, PDFs", Idea::Type("Make me ")),
    ("code", "Build software", "Writes it, runs it, and is done when the checks pass", Idea::Type("Build ")),
    ("phone", "Connect a phone or PC", "Plug a phone in, or connect a laptop, and it works on that", Idea::Devices),
];

#[derive(Clone, Copy)]
enum Idea {
    Run(&'static str),
    Type(&'static str),
    Devices,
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
    let mut spare: Vec<gtk::Widget> = Vec::new();
    connect.set_margin_top(24);
    // (as wide as the box below it)
    b.append(&adw::Clamp::builder().maximum_size(760).tightening_threshold(760).child(&connect).build());
    let flow = ways(slot, IDEAS.iter(), 4, &mut spare);
    // (before there is an AI: what needs none)
    let free = ways(slot, IDEAS.iter().filter(|i| !matches!(i.3, Idea::Type(_))), 1, &mut spare);
    free.set_max_children_per_line(2);
    connect.bind_property("visible", &free, "visible").sync_create().build();
    connect.bind_property("visible", &flow, "visible").sync_create().invert_boolean().build();
    let ideas = gtk::Box::new(gtk::Orientation::Vertical, 0);
    ideas.set_valign(gtk::Align::Start);
    ideas.set_margin_top(4);
    ideas.set_margin_bottom(24);
    for f in [flow, free] {
        // as wide as the box above it
        f.set_margin_start(24);
        f.set_margin_end(24);
        ideas.append(&adw::Clamp::builder().maximum_size(808).tightening_threshold(808).child(&f).build());
    }
    Welcome { root: b, ideas, connect, key, spare, mark, service }
}

/// Ways to begin, as buttons beside each other. Into `spare` go those
/// a very narrow window does without: all after the first `keep`.
fn ways(slot: &Rc<RefCell<Option<Shared>>>, which: impl Iterator<Item = &'static (&'static str, &'static str, &'static str, Idea)>, keep: usize, spare: &mut Vec<gtk::Widget>) -> gtk::FlowBox {
    let flow = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).row_spacing(8).column_spacing(8)
        .max_children_per_line(3).min_children_per_line(1).homogeneous(true).build();
    for (at, (icon, title, what, idea)) in which.enumerate() {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 9);
        row.set_halign(gtk::Align::Center);
        let pic = gtk::Image::from_icon_name(&format!("chuck-{icon}-symbolic"));
        row.append(&pic);
        let t = label(title, &[]);
        t.set_wrap(false);
        row.append(&t);
        let btn = gtk::Button::builder().child(&row).build();
        btn.add_css_class("idea");
        btn.set_tooltip_text(Some(what));
        let (slot, idea) = (slot.clone(), *idea);
        btn.connect_clicked(move |_| {
            let Some(sh) = slot.borrow().clone() else { return };
            match idea {
                Idea::Run(cmd) => start(&sh, cmd.into()),
                Idea::Devices => settings_dialog(&sh, "devices"),
                Idea::Type(t) => {
                    let input = sh.borrow().ui.input.clone();
                    input.buffer().set_text(t);
                    input.buffer().place_cursor(&input.buffer().end_iter());
                    input.grab_focus();
                }
            }
        });
        flow.insert(&btn, -1);
        // (the button takes the focus, not the cell around it)
        if let Some(cell) = btn.parent() {
            cell.set_focusable(false);
            if at >= keep {
                spare.push(cell);
            }
        }
    }
    flow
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
    let t = tried.clone();
    go.connect_clicked(move |_| t());
    key.connect_activate(move |_| tried());
    (c, row, key)
}

pub(super) fn capital(s: &str) -> String {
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
