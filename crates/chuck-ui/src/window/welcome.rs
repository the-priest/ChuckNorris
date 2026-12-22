//! The first thing you see: what Chuck is for, and (once) the key it needs.

use super::*;
use chuck_model::PROVIDERS;
use chuck_runtime::account;

pub(super) struct Welcome {
    pub root: gtk::Box,
    /// Hidden once an AI is connected.
    pub connect: gtk::Box,
}

/// (icon, title, what it means, what pressing it does)
const IDEAS: &[(&str, &str, &str, Idea)] = &[
    ("pulse", "Check this computer", "What's wrong and what's fine. Free, and it changes nothing.", Idea::Run("/check")),
    ("phone", "Phones and other PCs", "Plug a phone in, or connect a laptop, and it works on that.", Idea::Devices),
    ("wrench", "Fix a problem", "Say what's wrong. It finds the cause and repairs it.", Idea::Type("Fix this: ")),
    ("search", "Find something out", "It reads the web and names its sources.", Idea::Type("Find out ")),
    ("page", "Get desk work done", "Documents, spreadsheets, files, pictures, PDFs.", Idea::Type("Make me ")),
    ("code", "Build or fix software", "Writes it, runs it, and is done when the checks pass.", Idea::Type("Build ")),
];

#[derive(Clone, Copy)]
enum Idea {
    Run(&'static str),
    Type(&'static str),
    Devices,
}

pub(super) fn welcome(slot: &Rc<RefCell<Option<Shared>>>) -> Welcome {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 0);
    b.add_css_class("welcome");
    b.set_valign(gtk::Align::Center);
    b.set_halign(gtk::Align::Center);
    let mark = label("C", &["mark", "mark-lg"]);
    mark.set_xalign(0.5);
    mark.set_halign(gtk::Align::Center);
    b.append(&mark);
    let hero = label("What do you need done?", &["hero"]);
    hero.set_xalign(0.5);
    b.append(&hero);
    let lede = label("Your computer, your phone, the web, documents, code. It keeps going until the job is finished, and shows you \
        what it did.", &["lede"]);
    lede.set_xalign(0.5);
    lede.set_justify(gtk::Justification::Center);
    lede.set_max_width_chars(64);
    b.append(&lede);
    let connect = connect_card(slot);
    b.append(&connect);
    let grid = gtk::Grid::builder().column_spacing(10).row_spacing(10).column_homogeneous(true).build();
    grid.add_css_class("ideas");
    for (i, (icon, title, what, idea)) in IDEAS.iter().enumerate() {
        let col = gtk::Box::new(gtk::Orientation::Vertical, 5);
        let im = gtk::Image::from_icon_name(&format!("chuck-{icon}-symbolic"));
        im.add_css_class("idea-icon");
        im.set_halign(gtk::Align::Start);
        col.append(&im);
        col.append(&label(title, &["idea-title"]));
        let w = label(what, &["idea-what"]);
        w.set_max_width_chars(26);
        w.set_width_chars(22);
        col.append(&w);
        let btn = gtk::Button::builder().child(&col).build();
        btn.add_css_class("idea");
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
        grid.attach(&btn, (i % 3) as i32, (i / 3) as i32, 1, 1);
    }
    b.append(&grid);
    Welcome { root: b, connect }
}

/// From nothing to a first job: which service, its key, does it work.
fn connect_card(slot: &Rc<RefCell<Option<Shared>>>) -> gtk::Box {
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
    say.set_max_width_chars(70);
    c.append(&say);
    let about = {
        let (say, key, list) = (say.clone(), key.clone(), list.clone());
        move |i: u32| {
            let p = list[(i as usize).min(list.len() - 1)];
            key.set_visible(p.needs_key());
            say.set_markup(&if p.needs_key() {
                format!("{}. <a href=\"{k}\">Make a key here</a>, then paste it. It's kept on this computer, readable only by you.",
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
    c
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
