//! Chuck as you made it, in one file: packed here, and taken in on another computer.

use super::*;
use chuck_runtime::moving::{self, Inside, No, Opened, Places};

const PACK: &str = "Your settings, conversations, memory, how\u{2011}tos, devices and schedules, all in one file. For another computer, or if this one breaks.";

fn window(shared: &Shared) -> adw::ApplicationWindow {
    shared.borrow().ui.window.clone()
}

fn says(over: &adw::ApplicationWindow, what: &str, why: &str) {
    let d = adw::AlertDialog::new(Some(what), Some(why));
    d.add_response("ok", "OK");
    d.present(Some(over));
}

/// What is in it, a line each.
fn list(i: &Inside) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 6);
    b.add_css_class("packed");
    for l in i.lines() {
        let l = label(&capital(&l), &[]);
        l.set_max_width_chars(46);
        b.append(&l);
    }
    for n in &i.notes {
        let l = label(n, &["dim-label", "caption"]);
        l.set_max_width_chars(52);
        l.set_margin_top(4);
        b.append(&l);
    }
    b
}

/// Ask whether the keys go along (then with a password), where the file goes, and write it.
pub(super) fn pack(shared: &Shared) {
    let d = adw::AlertDialog::new(Some("Take Chuck with you"), Some(PACK));
    let keys = adw::SwitchRow::builder().title("My API keys, too").subtitle("Then nobody opens the file without its password").build();
    let one = adw::PasswordEntryRow::builder().title("A password for the file").visible(false).build();
    let two = adw::PasswordEntryRow::builder().title("Once more").visible(false).build();
    let rows = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).css_classes(["boxed-list"]).build();
    rows.append(&keys);
    rows.append(&one);
    rows.append(&two);
    let hint = label("", &["dim-label", "caption"]);
    hint.set_margin_start(4);
    let b = gtk::Box::new(gtk::Orientation::Vertical, 8);
    b.append(&rows);
    b.append(&hint);
    d.set_extra_child(Some(&b));
    d.add_responses(&[("no", "Cancel"), ("yes", "Save it…")]);
    d.set_response_appearance("yes", adw::ResponseAppearance::Suggested);
    d.set_default_response(Some("yes"));
    d.set_close_response("no");
    let look: Rc<dyn Fn()> = {
        let (d, keys, one, two, hint) = (d.downgrade(), keys.downgrade(), one.downgrade(), two.downgrade(), hint.downgrade());
        Rc::new(move || {
            let (Some(d), Some(keys), Some(one), Some(two), Some(hint)) = (d.upgrade(), keys.upgrade(), one.upgrade(), two.upgrade(), hint.upgrade()) else { return };
            let on = keys.is_active();
            one.set_visible(on);
            two.set_visible(on);
            let (a, z) = (one.text(), two.text());
            let wrong = if !on {
                "Your conversations are in it: keep it to yourself. Keys and passwords aren't.".to_string()
            } else if a.is_empty() {
                "Keep the password somewhere safe: without it, not even you can open the file.".into()
            } else if let Err(e) = moving::password_ok(&a) {
                e
            } else if !z.is_empty() && a != z && !a.starts_with(z.as_str()) {
                "Those are two different ones.".into()
            } else {
                String::new()
            };
            hint.set_label(&wrong);
            hint.set_visible(!wrong.is_empty());
            d.set_response_enabled("yes", !on || moving::password_ok(&a).is_ok() && a == z);
        })
    };
    look();
    let l = look.clone();
    keys.connect_active_notify(move |k| {
        l();
        if let (true, Some(r)) = (k.is_active(), k.parent().and_downcast::<gtk::ListBox>().and_then(|l| l.row_at_index(1))) {
            r.grab_focus();
        }
    });
    for e in [&one, &two] {
        let l = look.clone();
        e.connect_changed(move |_| l());
    }
    let sh = shared.clone();
    d.connect_response(Some("yes"), move |_, _| save(&sh, keys.is_active().then(|| one.text().to_string())));
    d.present(Some(&window(shared)));
}

fn save(shared: &Shared, password: Option<String>) {
    let ask = gtk::FileDialog::builder().title("Where the packed Chuck goes").initial_name(moving::file_name()).modal(true).build();
    let sh = shared.clone();
    ask.save(Some(&window(shared)), gtk::gio::Cancellable::NONE, move |to| {
        let Some(p) = to.ok().and_then(|f| f.path()) else { return };
        // (what is open here is part of it)
        sh.borrow_mut().save_all();
        let to = p.clone();
        let there = Rc::new(Cell::new(false));
        // (it says so only when there is something to wait for)
        let (sh2, there2) = (sh.clone(), there.clone());
        glib::timeout_add_local_once(Duration::from_millis(1200), move || if !there2.get() { sh2.borrow().toast("Packing …") });
        crate::beside(move || moving::pack(&Places::here(), password.as_deref()).and_then(|(b, held)| {
            if held.is_empty() {
                return Err("There is nothing to take along yet".into());
            }
            moving::write(&to, &b).map(|()| (b.len() as u64, held))
        }), move |r| { there.set(true); match r {
            Ok((size, held)) => {
                let d = adw::AlertDialog::new(Some("Chuck is packed"), Some(&format!("{}, {}", tilde(&p), chuck_store::kept::room(size))));
                let b = gtk::Box::new(gtk::Orientation::Vertical, 12);
                b.append(&list(&held));
                let how = label("On the other computer: the first screen, or Settings › About › Bring in", &["dim-label", "caption"]);
                how.set_max_width_chars(46);
                b.append(&how);
                d.set_extra_child(Some(&b));
                d.add_responses(&[("show", "Show it"), ("ok", "Done")]);
                d.set_default_response(Some("ok"));
                d.set_close_response("ok");
                let win = window(&sh);
                let (w, dir) = (win.clone(), p.parent().map(Path::to_path_buf).unwrap_or_default());
                d.connect_response(Some("show"), move |_, _| crate::media::open_uri(&gtk::gio::File::for_path(&dir).uri(), &w));
                d.present(Some(&win));
            }
            Err(e) => says(&window(&sh), "It couldn't be packed", &capital(&chuck_runtime::words::unnumbered(&e))),
        } });
    });
}

/// Ask for a packed Chuck, show what is in it, and take it in after a yes.
pub(super) fn bring(shared: &Shared) {
    let only = gtk::FileFilter::new();
    only.set_name(Some("A packed Chuck"));
    only.add_pattern(&format!("*.{}", moving::ENDING));
    let all = gtk::FileFilter::new();
    all.set_name(Some("All files"));
    all.add_pattern("*");
    let kinds = gtk::gio::ListStore::new::<gtk::FileFilter>();
    kinds.append(&only);
    kinds.append(&all);
    let ask = gtk::FileDialog::builder().title("The packed Chuck").modal(true).filters(&kinds).default_filter(&only).build();
    let sh = shared.clone();
    ask.open(Some(&window(shared)), gtk::gio::Cancellable::NONE, move |f| {
        if let Some(p) = f.ok().and_then(|f| f.path()) {
            open(&sh, p);
        }
    });
}

pub(super) fn open(shared: &Shared, file: PathBuf) {
    let sh = shared.clone();
    crate::beside(move || moving::read(&file), move |r| match r {
        Ok(b) => unlock(&sh, std::sync::Arc::new(b), None),
        Err(e) => says(&window(&sh), "It couldn't be opened", &capital(&chuck_runtime::words::unnumbered(&e))),
    });
}

fn unlock(shared: &Shared, b: std::sync::Arc<Vec<u8>>, password: Option<String>) {
    let (sh, again) = (shared.clone(), b.clone());
    crate::beside(move || moving::open(&b, password.as_deref()), move |r| match r {
        Ok(o) => shown(&sh, o),
        Err(e @ (No::Locked | No::Wrong)) => ask_password(&sh, again, matches!(e, No::Wrong)),
        Err(e) => says(&window(&sh), "It couldn't be opened", &capital(&e.to_string())),
    });
}

fn ask_password(shared: &Shared, b: std::sync::Arc<Vec<u8>>, wrong: bool) {
    let d = adw::AlertDialog::new(Some("What is its password?"), Some(if wrong { "That wasn't it. It is the one that was chosen when it was packed." } else { "There are API keys in it, so it was closed with a password when it was packed." }));
    let e = gtk::PasswordEntry::builder().show_peek_icon(true).activates_default(true).width_chars(30).build();
    d.set_extra_child(Some(&e));
    d.add_responses(&[("no", "Cancel"), ("yes", "Open")]);
    d.set_response_appearance("yes", adw::ResponseAppearance::Suggested);
    d.set_default_response(Some("yes"));
    d.set_close_response("no");
    d.set_response_enabled("yes", false);
    let dw = d.downgrade();
    e.connect_changed(move |e| if let Some(d) = dw.upgrade() { d.set_response_enabled("yes", !e.text().is_empty()) });
    let (sh, typed) = (shared.clone(), e.downgrade());
    d.connect_response(Some("yes"), move |_, _| if let Some(e) = typed.upgrade() { unlock(&sh, b.clone(), Some(e.text().to_string())) });
    d.present(Some(&window(shared)));
    e.grab_focus();
}

fn shown(shared: &Shared, o: Opened) {
    if o.inside.is_empty() {
        return says(&window(shared), "There is nothing in it", &format!("{}.", o.inside.origin()));
    }
    let d = adw::AlertDialog::new(Some("Bring this in?"), Some(&format!("{}.", o.inside.origin())));
    let b = gtk::Box::new(gtk::Orientation::Vertical, 14);
    b.append(&list(&o.inside));
    let what = label(moving::WHAT_HAPPENS, &["dim-label", "caption"]);
    what.set_max_width_chars(52);
    b.append(&what);
    d.set_extra_child(Some(&b));
    d.add_responses(&[("no", "Cancel"), ("yes", "Bring it in")]);
    d.set_response_appearance("yes", adw::ResponseAppearance::Suggested);
    d.set_close_response("no");
    let (sh, o) = (shared.clone(), std::sync::Arc::new(o));
    d.connect_response(Some("yes"), move |_, _| {
        let (sh, o) = (sh.clone(), o.clone());
        sh.borrow_mut().save_all();
        crate::beside(move || moving::take(&Places::here(), &o), move |r| match r {
            Ok(came) => came_in(&sh, &came),
            Err(e) => says(&window(&sh), "It couldn't be brought in", &capital(&chuck_runtime::words::unnumbered(&e))),
        });
    });
    d.present(Some(&window(shared)));
}

/// What of it is new here. Chuck starts anew to look and work like it, unless it is busy.
fn came_in(shared: &Shared, came: &Inside) {
    if let Ok(mut st) = shared.try_borrow_mut() {
        load_models(&mut st);
        st.refresh_header();
        refresh_chats(&st, shared);
        refresh_devices(&st, shared);
        refresh_daemons(&st, shared);
    }
    if came.is_empty() {
        return says(&window(shared), "All of it was here already", "Nothing had to be changed.");
    }
    let busy = fresh::busy(&shared.borrow());
    let d = adw::AlertDialog::new(Some("Brought in"), Some(if busy { "Something is still at work here. From the next start on, Chuck looks and sounds like it did there, too." } else { "Restart Chuck, and it looks and sounds like it did there, too." }));
    d.set_extra_child(Some(&list(came)));
    if busy {
        d.add_response("no", "OK");
    } else {
        d.add_responses(&[("no", "Later"), ("yes", "Restart Chuck")]);
        d.set_response_appearance("yes", adw::ResponseAppearance::Suggested);
        d.set_default_response(Some("yes"));
        let sh = shared.clone();
        d.connect_response(Some("yes"), move |_, _| fresh::restart(&sh));
    }
    d.set_close_response("no");
    d.present(Some(&window(shared)));
}
