//! Around the conversation: the list of them, the devices, the checkpoints,
//! the reminders and daemons.

use super::*;
use chuck_device::{found, Device, Registry};

thread_local! {
    /// Is what can be done with one of them on the screen?
    static MENU_OPEN: Cell<bool> = const { Cell::new(false) };
}

/// The Recent list: every conversation (search narrows it), this one marked.
/// It is made anew only when something in it changed: what the pointer or the keyboard is at stays.
pub(super) fn refresh_chats(st: &State, shared: &Shared) {
    if st.behind {
        return; // (the next tick draws what changed)
    }
    let marks = st.marks();
    let wants = marks.iter().any(|(f, m)| *f != st.file && *m != Mark::Works);
    if wants { st.ui.chats_btn.add_css_class("wants-you") } else { st.ui.chats_btn.remove_css_class("wants-you") }
    let list = &st.ui.chats;
    let q = st.ui.chats_search.text().to_string();
    let here = st.file.clone();
    let home = chuck_sandbox::jail::home();
    let all: Vec<_> = listed(&q).map(|l| {
        let mark = marks.iter().find(|(f, _)| *f == l.path).map(|(_, m)| *m)
            .or_else(|| if l.elsewhere() { Some(Mark::Elsewhere) } else { l.paused().map(|_| Mark::Paused) });
        (l, mark)
    }).collect();
    let now: Vec<String> = std::iter::once(q.trim().is_empty().to_string())
        .chain(all.iter().map(|(l, m)| format!("{:?}", (&l.path, &l.id, &l.title, &l.folder, l.kind, chat::day(l.modified), m, l.path == here)))).collect();
    let was = st.listed.replace(now.clone());
    if was == now {
        *st.marked.borrow_mut() = marks;
        return;
    }
    // (whoever goes through the list with the keyboard goes on where they were)
    let rows = || std::iter::successors(list.first_child(), |w| w.next_sibling()).filter_map(|w| w.first_child().and_downcast::<gtk::Button>());
    let at = list.root().and_then(|r| r.focus()).and_then(|f| rows().position(|b| b == f || f.is_ancestor(&b)).map(|i| (i, f)));
    let at = at.map(|(i, f)| (i, f.widget_name()));
    while let Some(c) = list.first_child() {
        list.remove(&c);
    }
    let mut heading = "";
    for (l, mark) in &all {
        let mark = *mark;
        let day = chat::day(l.modified);
        if day != heading {
            heading = day;
            list.append(&label(day, &["side-head"]));
        }
        let row = gtk::Overlay::new();
        row.add_css_class("chat-row");
        if l.path == here {
            row.add_css_class("chat-current");
        }
        let open = gtk::Button::new();
        open.add_css_class("flat");
        open.add_css_class("chat-open");
        open.set_hexpand(true);
        let col = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let is = match mark {
            Some(Mark::Works) => "\nChuck is at work here",
            Some(Mark::Elsewhere) => "\nChuck is at work here, for another window",
            Some(Mark::Asks) => "\nChuck waits for your answer here",
            Some(Mark::New) => "\nThis is finished",
            Some(Mark::Paused) => "\nNot finished yet. Open it and press Keep going",
            None => "",
        };
        let t = gtk::Label::builder().label(&*crate::shown(&crate::sentence(&l.title))).xalign(0.0).ellipsize(pango::EllipsizeMode::End).hexpand(true).build();
        t.add_css_class("chat-title");
        col.append(&t);
        // (how it stands is on the right: the titles are one straight line)
        if let Some(m) = mark.filter(|m| !matches!(m, Mark::Paused | Mark::Asks)) {
            let dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            dot.set_valign(gtk::Align::Center);
            dot.add_css_class("chat-dot");
            dot.add_css_class(if m == Mark::New { "dot-new" } else { "dot-works" });
            col.append(&dot);
        }
        let place = if l.folder.is_empty() || Path::new(&l.folder) == home { "This computer".to_string() } else {
            Path::new(&l.folder).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| l.folder.clone())
        };
        if mark == Some(Mark::Asks) {
            let m = label("needs you", &["chat-asks"]);
            m.set_wrap(false);
            col.append(&m);
        }
        if mark == Some(Mark::Paused) {
            let m = label("paused", &["chat-paused"]);
            m.set_wrap(false);
            col.append(&m);
        }
        open.set_child(Some(&col));
        let whole = if l.folder.is_empty() || Path::new(&l.folder) == home { place } else { menus::tilde(Path::new(&l.folder)) };
        let from = if l.kind == chat::Kind::Python { " · from the Python app" } else { "" };
        let (title, file, then) = (l.title.clone(), l.path.clone(), l.modified);
        let tip = move || {
            let then = std::fs::metadata(&file).and_then(|m| m.modified()).unwrap_or(then);
            crate::shown(&format!("{title}\n{whole} · {}{from}{is}", chat::ago(then))).into_owned()
        };
        open.set_tooltip_text(Some(&tip()));
        // (how long ago it was goes on while it stands there)
        let over = gtk::EventControllerMotion::new();
        over.connect_enter(move |c, _, _| if let Some(w) = c.widget() {
            w.set_tooltip_text(Some(&tip()));
        });
        open.add_controller(over);
        // (what it is called doesn't come up over its menu)
        open.connect_query_tooltip(|w, _, _, _, _| {
            if MENU_OPEN.get() {
                glib::signal::signal_stop_emission_by_name(w, "query-tooltip");
            }
            false
        });
        open.set_widget_name(&l.path.to_string_lossy());
        let (sh, item) = (shared.clone(), l.clone());
        open.connect_clicked(move |_| open_chat(&sh, &item));
        row.set_child(Some(&open));
        let works = matches!(mark, Some(Mark::Works | Mark::Asks));
        let del = crate::icons::button(if works { "stop" } else { "trash" });
        del.add_css_class("flat");
        del.add_css_class("chat-del");
        del.set_valign(gtk::Align::Center);
        del.set_halign(gtk::Align::End);
        del.set_tooltip_text(Some(if works { "Stop the job in this conversation" } else if l.kind == chat::Kind::Python { "Delete this Python-app chat" }
                                  else { "Delete this conversation" }));
        let (sh, item) = (shared.clone(), l.clone());
        del.connect_clicked(move |_| if works { sh.borrow().stop_in(&item.path) } else { delete(&sh, &item) });
        // the menu key: what else can be done with it (the other button: see [`other_button`])
        // (what listens to a button asks which it is: one that held it would keep it, and the list is made anew all the time)
        let keys = gtk::EventControllerKey::new();
        let (sh, item) = (shared.clone(), l.clone());
        keys.connect_key_pressed(move |k, key, _, m| {
            let menu = || if let Some(over) = k.widget() { row_menu(&sh, &item, &over, 24.0, 30.0) };
            match key {
                gdk::Key::Menu => menu(),
                gdk::Key::F10 if m.contains(gdk::ModifierType::SHIFT_MASK) => menu(),
                gdk::Key::F2 if item.kind != chat::Kind::Python => ask_name(&sh, &item),
                gdk::Key::Delete if !works => delete(&sh, &item),
                _ => return glib::Propagation::Proceed,
            }
            glib::Propagation::Stop
        });
        open.add_controller(keys);
        row.add_overlay(&del);
        list.append(&row);
    }
    *st.marked.borrow_mut() = marks;
    if let Some((i, name)) = at {
        let _ = rows().find(|b| b.widget_name() == name).or_else(|| rows().nth(i.min(all.len().saturating_sub(1)))).is_some_and(|b| b.grab_focus());
    }
    if all.is_empty() {
        let e = label(if q.trim().is_empty() { "No conversations yet." } else { "Nothing matches." }, &["panel-dim"]);
        e.set_margin_start(10);
        e.set_margin_top(6);
        list.append(&e);
    }
}

/// The conversations in the list, as they stand there.
fn listed(words: &str) -> impl Iterator<Item = chat::Listed> + '_ {
    chat::list(400).into_iter().filter(|l| l.matches(words)).take(120)
}

/// All of them but the open one, for what finds anything.
pub(super) fn as_found(shared: &Shared) -> Vec<crate::palette::Item> {
    let (here, home) = (shared.borrow().file.clone(), chuck_sandbox::jail::home());
    listed("").filter(|l| l.path != here).map(|l| {
        let at = Path::new(&l.folder).file_name().filter(|_| Path::new(&l.folder) != home).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let when = if at.is_empty() { chat::ago(l.modified) } else { format!("{} · {}", crate::shown(&at), chat::ago(l.modified)) };
        let sh = shared.clone();
        crate::palette::Item { title: crate::shown(&crate::sentence(&l.title)).into_owned(), group: "Conversations", keywords: at, shortcut: "", when,
                               run: Box::new(move || open_chat(&sh, &l)) }
    }).collect()
}

/// The one above the one that is open, or below it.
pub(super) fn beside(shared: &Shared, down: bool) {
    let next = {
        let Ok(st) = shared.try_borrow() else { return };
        let mut all: Vec<_> = listed(&st.ui.chats_search.text()).collect();
        // (a new one, or one that isn't among those found, stands above them all)
        let to = match (all.iter().position(|l| l.path == st.file), down) {
            (None, true) => 0,
            (Some(i), true) if i + 1 < all.len() => i + 1,
            (Some(i), false) if i > 0 => i - 1,
            _ => return,
        };
        if to >= all.len() {
            return;
        }
        all.swap_remove(to)
    };
    open_chat(shared, &next);
}

/// Look for a conversation: the list is there, and what is typed goes into its field.
pub(super) fn search(shared: &Shared) {
    let Ok(ui) = shared.try_borrow().map(|st| (st.ui.chats_btn.clone(), st.ui.chats_search.clone())) else { return };
    if ui.0.get_visible() {
        ui.0.emit_clicked();
    }
    ui.1.grab_focus();
}

/// The keys in that field: Enter opens the first one found, the arrow down goes into the list, Esc back to what you were writing.
pub(super) fn search_keys(shared: &Shared) {
    let (field, list, input) = { let st = shared.borrow(); (st.ui.chats_search.clone(), st.ui.chats.clone(), st.ui.input.clone()) };
    let first = move || std::iter::successors(list.first_child(), |w| w.next_sibling()).find_map(|w| w.first_child().and_downcast::<gtk::Button>());
    let sh = shared.clone();
    field.connect_activate(move |f| {
        // (typed and sent faster than it is looked for)
        let Some(l) = listed(&f.text()).next().filter(|_| !f.text().trim().is_empty()) else { return };
        open_chat(&sh, &l);
        f.set_text("");
        let to = sh.try_borrow().map(|st| st.ui.input.clone());
        if let Ok(i) = to {
            i.grab_focus();
        }
    });
    field.connect_stop_search(move |f| {
        f.set_text("");
        input.grab_focus();
    });
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    keys.connect_key_pressed(move |_, key, _, _| match first().filter(|_| key == gdk::Key::Down) {
        Some(b) => {
            b.grab_focus();
            glib::Propagation::Stop
        }
        None => glib::Propagation::Proceed,
    });
    field.add_controller(keys);
}

/// The other mouse button on the list. The list itself listens, for its rows are made anew whenever something changes: a click that
/// comes just then finds new ones that have no place yet, and is meant for the one that will stand there in a moment.
pub(super) fn other_button(list: &gtk::Box, slot: &Rc<RefCell<Option<Shared>>>) {
    let press = gtk::GestureClick::builder().button(gdk::BUTTON_SECONDARY).propagation_phase(gtk::PropagationPhase::Capture).build();
    let slot = Rc::downgrade(slot);
    press.connect_pressed(move |g, _, x, y| {
        g.set_state(gtk::EventSequenceState::Claimed);
        let Some((list, shared)) = g.widget().zip(slot.upgrade().and_then(|s| s.borrow().clone())) else { return };
        let mut tries = 20;
        let mut find = move || {
            let rows: Vec<gtk::Button> = std::iter::successors(list.first_child(), |w| w.next_sibling()).filter_map(|w| w.first_child().and_downcast::<gtk::Button>()).collect();
            let placed = rows.iter().all(|r| r.height() > 0);
            if let Some((r, b)) = rows.iter().filter_map(|r| Some((r, r.compute_bounds(&list)?))).find(|(_, b)| placed && b.contains_point(&gtk::graphene::Point::new(x as f32, y as f32))) {
                if let Some(l) = chat::list(400).into_iter().find(|l| l.path.to_string_lossy() == r.widget_name().as_str()) {
                    row_menu(&shared, &l, r, x - f64::from(b.x()), y - f64::from(b.y()));
                }
            }
            tries -= 1;
            placed || tries == 0
        };
        if !find() {
            glib::timeout_add_local(Duration::from_millis(16), move || if find() { glib::ControlFlow::Break } else { glib::ControlFlow::Continue });
        }
    });
    list.add_controller(press);
}

/// What can be done with a conversation in the list, where it was clicked.
pub(super) fn row_menu(shared: &Shared, l: &chat::Listed, over: &impl IsA<gtk::Widget>, x: f64, y: f64) {
    let Ok(st) = shared.try_borrow() else { return };
    // (it hangs on what the list is in: the rows are made anew whenever something changes)
    let Some(at) = st.ui.chats_search.parent() else { return };
    let Some(p) = over.compute_point(&at, &gtk::graphene::Point::new(x as f32, y as f32)) else { return };
    let works = st.marks().iter().any(|(f, m)| *f == l.path && *m != Mark::New);
    let (pop, col) = menus::menu_at(&at, p.x(), p.y());
    let add = |icon: &str, text: &str, class: Option<&str>, run: Box<dyn Fn()>| col.append(&menus::line(&pop, icon, text, class, run));
    let with = |f: fn(&Shared, &chat::Listed)| -> Box<dyn Fn()> { let (sh, l) = (shared.clone(), l.clone()); Box::new(move || f(&sh, &l)) };
    if l.kind != chat::Kind::Python {
        add("pencil", "Rename", None, with(ask_name));
    }
    add("page", "Save as a file", None, with(save_as));
    if works {
        add("stop", "Stop the job", None, with(|sh, l| sh.borrow().stop_in(&l.path)));
    } else {
        add("trash", "Delete", Some("menu-bad"), with(delete));
    }
    MENU_OPEN.set(true);
    pop.connect_closed(|_| MENU_OPEN.set(false));
    pop.popup();
}

/// The one that is open.
pub(super) fn ask_this_name(shared: &Shared) {
    let l = { let st = shared.borrow(); chat::list(400).into_iter().find(|l| l.path == st.file) };
    match l {
        Some(l) => ask_name(shared, &l),
        None => shared.borrow().toast("Nothing has been said here yet: there is nothing to name"),
    }
}

/// Ask what a conversation is to be called.
pub(super) fn ask_name(shared: &Shared, l: &chat::Listed) {
    let d = adw::AlertDialog::new(Some("Rename this conversation"), None);
    let e = gtk::Entry::builder().text(&l.title).activates_default(true).max_length(chat::NAME as i32).width_chars(34).build();
    e.add_css_class("name-entry");
    d.set_extra_child(Some(&e));
    d.add_responses(&[("no", "Cancel"), ("yes", "Rename")]);
    d.set_response_appearance("yes", adw::ResponseAppearance::Suggested);
    d.set_default_response(Some("yes"));
    d.set_close_response("no");
    let (sh, l, typed) = (shared.clone(), l.clone(), e.clone());
    d.connect_response(Some("yes"), move |_, _| rename(&sh, &l, &typed.text()));
    let win = shared.borrow().ui.window.clone();
    d.present(Some(&win));
    e.grab_focus();
    e.select_region(-1, 0); // (from the end: a long one is seen from its beginning)
}

/// Call it that ("": its first words again).
pub(super) fn rename(shared: &Shared, l: &chat::Listed, name: &str) {
    let Ok(mut st) = shared.try_borrow_mut() else { return };
    let name = chat::name_of(name);
    if name == l.title {
        return;
    }
    // (one that is open or at work is written again from here: it has to know its name)
    if st.file == l.path {
        st.save();
        st.saved.name = name.clone();
    } else if let Some(t) = st.away.iter_mut().find(|t| t.file == l.path) {
        if t.unsaved {
            t.unsaved = !chat::save(&t.file, &t.saved, &mut t.kept);
        }
        t.saved.name = name.clone();
    }
    if !chat::rename(l, &name) {
        st.toast("That couldn't be saved");
    }
    refresh_chats(&st, shared);
}

/// Delete it: gone from the disk at once, and back with a click for as long as the message stands.
pub(super) fn delete(shared: &Shared, l: &chat::Listed) {
    let Ok(mut st) = shared.try_borrow_mut() else { return };
    // (a job may have begun in it while the menu was open)
    if st.marks().iter().any(|(f, m)| *f == l.path && matches!(m, Mark::Works | Mark::Asks)) {
        st.toast("Chuck is at work in it. Stop the job first");
        return;
    }
    let open = st.file == l.path;
    if open {
        st.save();
    }
    match chat::delete(l) {
        Ok(d) => {
            st.programs.remove(&l.path); // (what it left running ends with it)
            st.away.retain(|t| t.file != l.path || t.running.is_some());
            if open {
                (st.saved, st.kept) = (Saved::fresh(), chat::Kept::default());
                st.file = chat::file_for(&st.folder, &st.saved);
                st.unsaved = false;
                st.redraw();
                st.panel.reset();
            }
            // (each time has a number of its own: the same one may be deleted again a moment later)
            static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
            let n = N.fetch_add(1, Ordering::Relaxed);
            st.deleted.push((n, d, open, false));
            let sh = shared.clone();
            let t = st.toast_with(&format!("Deleted “{}”", chuck_core::evidence::clip(&crate::shown(&l.title), 40)), "Undo", 10, move || put_back(&sh, n));
            // (nothing keeps it once its message is gone)
            let sh = shared.clone();
            t.connect_dismissed(move |_| {
                let sh = sh.clone();
                // (while it fades it can still be clicked, and a busy computer takes its time over that)
                glib::timeout_add_local(Duration::from_secs(20), move || {
                    let Ok(mut st) = sh.try_borrow_mut() else { return glib::ControlFlow::Continue };
                    st.deleted.retain(|x| x.0 != n || x.3);
                    glib::ControlFlow::Break
                });
            });
        }
        Err(e) => st.toast(&chuck_runtime::words::unnumbered(&format!("Couldn't delete it: {e}"))),
    }
    refresh_chats(&st, shared);
}

/// What was deleted the `n`th time, back where it was.
pub(super) fn put_back(shared: &Shared, n: u64) {
    let Ok(mut st) = shared.try_borrow_mut() else {
        let sh = shared.clone();
        glib::timeout_add_local_once(Duration::from_millis(30), move || put_back(&sh, n));
        return;
    };
    let Some(i) = st.deleted.iter().position(|x| x.0 == n) else { return };
    // (a message that fades can be clicked once more, and the same conversation may be deleted a second time by then,
    // here or in another window: whichever it was, it is there again, with all that was in it)
    let path = st.deleted[i].1.path().to_path_buf();
    let mut back = Ok(());
    for d in st.deleted.iter_mut().filter(|d| d.1.path() == path) {
        let r = d.1.back();
        // (a full disk, say: only the window still has it, and it stays until it is on the disk again)
        d.3 = r.is_err();
        back = back.and(r);
    }
    if let Err(e) = back {
        let sh = shared.clone();
        st.toast_with(&chuck_runtime::words::unnumbered(&format!("Couldn't bring it back: {e}")), "Try again", 0, move || put_back(&sh, n));
        return;
    }
    let mut was_open = false;
    for d in st.deleted.iter_mut().filter(|d| d.1.path() == path) {
        was_open |= std::mem::take(&mut d.2);
    }
    // it was the open one, and nothing has been said since: open it is again
    if was_open && st.running.is_none() && st.saved.entries.is_empty() {
        let folder = st.folder.clone();
        st.open_talk(folder, path, shared);
    } else {
        refresh_chats(&st, shared);
    }
}

/// Save it as a Markdown file, where you say.
fn save_as(shared: &Shared, l: &chat::Listed) {
    let st = shared.borrow();
    let text = if l.path == st.file { Some(chat::markdown(&st.saved)) } else { chat::markdown_of(l) };
    let Some(text) = text else { return st.toast("That conversation couldn't be read") };
    let dialog = gtk::FileDialog::builder().title("Save this conversation").initial_name(chat::file_name(&l.title)).modal(true).build();
    let sh = shared.clone();
    dialog.save(Some(&st.ui.window), gtk::gio::Cancellable::NONE, move |to| {
        let Some(p) = to.ok().and_then(|f| f.path()) else { return };
        let st = sh.borrow();
        match std::fs::write(&p, &text) {
            Ok(()) => {
                let (dir, win) = (p.parent().map(Path::to_path_buf).unwrap_or_default(), st.ui.window.clone());
                st.toast_with(&format!("Saved in {}", tilde(&dir)), "Show", 6, move || crate::media::open_uri(&gtk::gio::File::for_path(&dir).uri(), &win));
            }
            Err(e) => st.toast(&chuck_runtime::words::unnumbered(&format!("Couldn't save it: {e}"))),
        }
    });
}

/// Open a conversation from the list, where it was.
pub(super) fn open_chat(shared: &Shared, l: &chat::Listed) {
    let Ok(mut st) = shared.try_borrow_mut() else { return };
    if l.path == st.file {
        return; // it's the one that's open
    }
    st.save();
    match chat::reopen(l) {
        Ok((folder, file)) => {
            // (what was said can be read all the same, and gone on with elsewhere)
            let gone = !folder.is_dir();
            if gone {
                st.toast(&format!("{} isn't there any more. Here Chuck works on the whole computer now", tilde(&folder)));
            }
            st.open_talk(if gone { chuck_sandbox::jail::home() } else { folder }, file, shared);
        }
        Err(e) => st.ui.status.set_label(&chuck_runtime::words::unnumbered(&format!("Couldn't open that conversation: {e}"))),
    }
}

/// The checkpoints of the project worked in (the whole computer has none), and what jobs deleted elsewhere.
pub(super) fn refresh_checkpoints(st: &State, shared: &Shared) {
    let points = st.project().and_then(|f| chuck_store::Shadow::new(&f, &chuck_store::checkpoint::default_store()).ok())
        .map(|sh| sh.points(15)).unwrap_or_default();
    // (in a project, what has to do with it, or is from today)
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let here = st.project();
    let kept: Vec<_> = chuck_store::kept::list().into_iter().filter(|k| here.as_ref().is_none_or(|f| now - k.at < 86_400 || k.things.iter().any(|t| t.starts_with(f)))).collect();
    let (sh, sh2) = (shared.clone(), shared.clone());
    st.panel.set_checkpoints(&points, &kept, st.running.is_some() || st.putting_back, Rc::new(move |sha: String| rewind(&sh, &sha)), Rc::new(move |id: String| bring_back(&sh2, &id)));
}

/// What a job deleted or wrote over, back to where it was.
fn bring_back(shared: &Shared, id: &str) {
    let mut st = shared.borrow_mut();
    if st.running.is_some() || st.putting_back {
        return;
    }
    let id = id.to_string();
    files_back(&mut st, shared, move || {
        let plain = |l: &[PathBuf]| l.iter().take(8).map(|p| format!("- `{}`", tilde(p))).chain((l.len() > 8).then(|| format!("- and {} more", l.len() - 8))).collect::<Vec<_>>().join("\n");
        match chuck_store::kept::back(&id) {
            Ok((done, not)) if not.is_empty() => ("Brought back", "info-card", plain(&done)),
            Ok((done, not)) => ("Not all of it is back", "gap-card", format!("{}Couldn't be brought back:\n\n{}", if done.is_empty() { String::new() } else { format!("Back where it was:\n\n{}\n\n", plain(&done)) },
                not.iter().map(|n| format!("- {n}")).collect::<Vec<_>>().join("\n"))),
            Err(e) => ("Couldn't bring it back", "gap-card", e),
        }
    });
}

pub(super) fn rewind(shared: &Shared, sha: &str) {
    let mut st = shared.borrow_mut();
    if st.running.is_some() {
        return;
    }
    let Some(folder) = st.project() else { return };
    if st.worked_in(&folder) {
        st.add(Entry::Card { kind: "Not now".into(), class: "gap-card".into(), text: "Another conversation is working in this folder: putting \
            files back would take its changes with it. Stop it first, or wait until it's done.".into(), opens: vec![] });
        return;
    }
    if st.putting_back {
        st.toast("Chuck is putting files back: one moment");
        return;
    }
    let one = [(folder, sha.to_string())];
    files_back(&mut st, shared, move || restored(&one));
}

/// Folders as they were at a point of theirs, and what to say of it: the card's title, kind and words.
pub(super) fn restored(all: &[(PathBuf, String)]) -> (&'static str, &'static str, String) {
    let each: Vec<_> = all.iter().map(|(folder, sha)| {
        let r = chuck_store::Shadow::new(folder, &chuck_store::checkpoint::default_store()).and_then(|s| Ok((s.restore(sha)?.1, s.lost_said(sha))));
        let (kind, class, mut text, lost) = match r {
            Ok((changed, lost)) if changed.is_empty() => ("Nothing to put back", "info-card", format!("`{}` is already as it was then.", tilde(folder)), lost),
            Ok((changed, lost)) => {
                let mut names: Vec<String> = changed.iter().take(8).map(|f| format!("- `{f}`")).collect();
                if changed.len() > 8 {
                    names.push(format!("- and {} more", changed.len() - 8));
                }
                ("Put back", "info-card", format!("{} in `{}`:\n\n{}\n\nWant it back after all? The newest point under **Go back to**, on the right, has \
                    everything as it was a moment ago.", if changed.len() == 1 { "One file".to_string() } else { format!("{} files", changed.len()) },
                    tilde(folder), names.join("\n")), lost)
            }
            Err(e) => ("Couldn't put it back", "gap-card", e.to_string(), None),
        };
        if let Some(l) = lost {
            text = format!("{text}\n\n{l}");
        }
        (kind, class, text)
    }).collect();
    // (the worst of them is the title)
    let (kind, class, _) = *each.iter().map(|(k, c, _)| (*k, *c, match *k { "Nothing to put back" => 2, "Put back" => 1, _ => 0 })).collect::<Vec<_>>().iter().min_by_key(|e| e.2).unwrap_or(&("Nothing to put back", "info-card", 0));
    (kind, class, each.into_iter().map(|e| e.2).collect::<Vec<_>>().join("\n\n"))
}

/// Files being put back, away from the window; then the card that says what came of it (its title, kind and text).
pub(super) fn files_back(st: &mut State, shared: &Shared, f: impl FnOnce() -> (&'static str, &'static str, String) + Send + 'static) {
    st.putting_back = true;
    refresh_checkpoints(st, shared);
    let (tx, rx) = channel();
    std::thread::Builder::new().name("put-back".into()).spawn(move || {
        let (kind, class, text) = f();
        let _ = tx.send(Entry::Card { kind: kind.into(), class: class.into(), text, opens: vec![] });
    }).ok();
    // (it is said in the conversation it was asked in, whichever is open then)
    let (sh, id) = (shared.clone(), st.saved.id.clone());
    glib::timeout_add_local(Duration::from_millis(40), move || {
        use std::sync::mpsc::TryRecvError::Empty;
        let r = rx.try_recv();
        if matches!(r, Err(Empty)) {
            return glib::ControlFlow::Continue;
        }
        let mut st = sh.borrow_mut();
        st.putting_back = false;
        if let Ok(card) = r {
            within(&mut st, &id, |st| {
                st.add(card);
                st.save();
            });
        }
        refresh_checkpoints(&st, &sh);
        refresh_chats(&st, &sh);
        glib::ControlFlow::Break
    });
}

/// What jobs left running, in the panel: this conversation's first.
pub(super) fn refresh_programs(st: &State, shared: &Shared) {
    let mut rows: Vec<crate::panel::Left> = st.programs.iter().flat_map(|(talk, all)| {
        all.running().into_iter().map(|(name, p)| crate::panel::Left { talk: talk.clone(), name, cmd: p.cmd.clone(), tried: p.tried(), address: p.address(), here: *talk == st.file })
    }).collect();
    rows.sort_by(|a, b| b.here.cmp(&a.here).then_with(|| a.name.cmp(&b.name)));
    let w = Rc::downgrade(shared);
    let on_stop: Rc<dyn Fn(&crate::panel::Left)> = Rc::new(move |r| {
        let (Some(sh), r) = (w.upgrade(), r.clone()) else { return };
        crate::next(move || {
            let st = sh.borrow();
            if let Some(p) = st.programs.get(&r.talk) {
                p.stop(&r.name);
            }
            refresh_programs(&st, &sh);
        });
    });
    let win = st.panel.root.clone();
    st.panel.set_programs(rows, Rc::new(move |a| crate::media::open_uri(a, &win)), on_stop);
}

/// The daemons and the inbox, in the panel.
pub(super) fn refresh_daemons(st: &State, shared: &Shared) {
    let (w1, w2, w3, w5) = (Rc::downgrade(shared), Rc::downgrade(shared), Rc::downgrade(shared), Rc::downgrade(shared));
    let on_toggle: Rc<dyn Fn(i64)> = Rc::new(move |id| {
        let Some(sh) = w1.upgrade() else { return };
        let sh2 = sh.clone();
        crate::next(move || {
            let mut st = sh2.borrow_mut();
            let on = st.daemons.get(id).is_some_and(|d| !d.enabled());
            st.daemons.enable(id, on);
            refresh_daemons(&st, &sh2);
        });
    });
    let on_remove: Rc<dyn Fn(i64)> = Rc::new(move |id| {
        let Some(sh) = w2.upgrade() else { return };
        let sh2 = sh.clone();
        crate::next(move || {
            let mut st = sh2.borrow_mut();
            if let Some(l) = st.daemon_live.get(&id) {
                l.stop.store(true, Ordering::SeqCst);
            }
            st.daemons.remove(id);
            refresh_daemons(&st, &sh2);
        });
    });
    let on_read: Rc<dyn Fn()> = Rc::new(move || {
        let Some(sh) = w3.upgrade() else { return };
        let sh2 = sh.clone();
        crate::next(move || {
            let mut st = sh2.borrow_mut();
            st.inbox.mark_read();
            refresh_daemons(&st, &sh2);
        });
    });
    let w4 = Rc::downgrade(shared);
    let on_forget: Rc<dyn Fn(serde_json::Value)> = Rc::new(move |id| {
        let Some(sh) = w4.upgrade() else { return };
        let sh2 = sh.clone();
        crate::next(move || {
            let st = sh2.borrow();
            st.memory.forget_id(&id);
            refresh_daemons(&st, &sh2);
        });
    });
    let folder = st.project().map(|f| f.display().to_string()).unwrap_or_default();
    st.panel.set_memory(&st.memory.all(), &folder, on_forget);
    let live: Vec<i64> = st.daemon_live.keys().copied().collect();
    st.panel.set_daemons(&st.daemons.items, &live, on_toggle, on_remove);
    let on_reply: Rc<dyn Fn(&str, &str)> = Rc::new(move |from, report| {
        let Some(sh) = w5.upgrade() else { return };
        let (from, report) = (from.to_string(), report.to_string());
        crate::next(move || reply(&sh, &from, &report));
    });
    st.panel.set_inbox(&st.inbox.items, &super::cards::render, on_reply, on_read);
    // seen from the button when the panel is closed
    let new = st.inbox.unread();
    if new > 0 { st.ui.side_btn.add_css_class("has-news") } else { st.ui.side_btn.remove_css_class("has-news") }
    st.ui.side_btn.set_tooltip_text(Some(&if new > 0 { format!("Side panel: {new} new in the inbox") } else { "Side panel".to_string() }));
}

/// A report is taken up: quoted in the message box of a fresh conversation, for what you say to it.
pub(super) fn reply(shared: &Shared, from: &str, report: &str) {
    let mut st = shared.borrow_mut();
    st.new_chat(shared);
    let buf = st.ui.input.buffer();
    let typed = buf.text(&buf.start_iter(), &buf.end_iter(), false);
    let quoted = report.trim().lines().take(60).map(|l| format!("> {l}").trim_end().to_string()).collect::<Vec<_>>().join("\n");
    buf.set_text(&format!("Your report \u{201c}{from}\u{201d}:\n{quoted}\n\n{}", typed.trim()));
    buf.place_cursor(&buf.end_iter());
}

pub(super) fn notify(st: &State, id: &str, title: &str, body: &str) {
    let Some(app) = st.ui.window.application() else { return };
    let n = gtk::gio::Notification::new(title);
    n.set_body(Some(body));
    app.send_notification(Some(id), &n);
}

/// Every 30 s: is any daemon due? Checked off the main thread by plain code
/// (the clock, a folder, the disk, a command); nothing is spent unless one fires.
pub(super) fn daemon_tick(shared: &Shared) {
    let mut st = shared.borrow_mut();
    // what a terminal or the background service changed since
    if st.inbox.refresh() {
        refresh_daemons(&st, shared);
    }
    if st.turn.is_none() {
        // `chuck watch` looks while no window is open; from now on this one does
        st.turn = chuck_daemon::always::Turn::take();
        if st.turn.is_none() {
            return;
        }
    }
    let s = Settings::load();
    if st.daemon_check.is_some() || s.map.get("daemons_paused").and_then(|v| v.as_bool()) == Some(true) {
        return;
    }
    let spend = chuck_store::Spend::at(&chuck_store::Spend::default_path());
    let broke = spend.over(s.num("budget_day_usd", 0.0, 0.0, 1e5), s.num("budget_month_usd", 0.0, 0.0, 1e6)).is_some();
    st.daemons.refresh();
    let live: Vec<i64> = st.daemon_live.keys().copied().collect();
    let specs = st.daemons.specs(&live, broke);
    if specs.is_empty() {
        return;
    }
    let (tx, rx) = channel();
    st.daemon_check = Some(rx);
    std::thread::Builder::new().name("daemon-check".into()).spawn(move || { let _ = tx.send(chuck_daemon::look(specs)); }).ok();
}

/// Twice a second: trigger results in, reports in.
pub(super) fn daemon_poll(st: &mut State, shared: &Shared) {
    let mut changed = false;
    if let Some(looks) = st.daemon_check.as_ref().and_then(|rx| rx.try_recv().ok()) {
        st.daemon_check = None;
        for (id, why) in st.daemons.seen(looks) {
            wake(st, id, &why);
            changed = true;
        }
    }
    let done: Vec<(i64, chuck_runtime::daemon::DaemonReport)> = st.daemon_live.iter()
        .filter_map(|(id, l)| l.report.try_recv().ok().map(|r| (*id, r))).collect();
    let mut filed = false;
    for (id, r) in done {
        let Some(l) = st.daemon_live.remove(&id) else { continue };
        if let Some(head) = chuck_runtime::daemon::filed(&mut st.inbox, &l.daemon, &l.why, &r) {
            notify(st, &format!("chuck-daemon-{id}"), &format!("Chuck: {}", l.daemon.name()), &head);
            filed = true;
        }
        changed = true;
    }
    if changed {
        refresh_daemons(st, shared);
    }
    if filed {
        st.show_panel();
    }
}

/// One fired: a reminder tells you; a watcher wakes an agent that looks and
/// reports (as its own kernel process, with its own quota); a scheduled job
/// is done.
pub(super) fn wake(st: &mut State, id: i64, why: &str) {
    let Some(d) = st.daemons.fired(id) else { return };
    if d.kind() == "remind" {
        let text = d.brief().trim().to_string();
        st.inbox.file(&d, &chuck_daemon::describe(d.when()), &text, serde_json::json!({"status": 0}), false);
        st.add(Entry::Card { kind: "Reminder".into(), class: "info-card".into(), text: text.clone(), opens: vec![] });
        speak(st, &format!("Reminder: {text}"));
        st.save();
        notify(st, &format!("chuck-remind-{id}"), "Reminder", &text);
        return;
    }
    let settings = Settings::load();
    let run = chuck_runtime::daemon::DaemonRun::of(&d, why, &settings);
    let made = match &st.opts.model {
        Some(m) => Ok((m.clone(), chuck_runtime::RuntimeConfig { web: st.opts.web.clone(), ..Default::default() })),
        None => setup::from_settings(&settings, &run.folder, None).map(|s| (s.model, s.cfg)),
    };
    let (model, mut cfg) = match made {
        Ok(x) => x,
        Err(e) => return st.inbox.file(&d, why, &format!("(couldn't start: {e})"), serde_json::json!({"status": 1}), false),
    };
    if run.acts && st.mcp.configured() {
        cfg.mcp = Some(st.mcp.clone());
    }
    let (tx, rx) = channel();
    let stop = run.stop.clone();
    std::thread::Builder::new().name(format!("daemon-{id}")).spawn(move || {
        let _ = tx.send(Runtime::new(model, cfg, Events::none()).daemon(run));
    }).ok();
    st.daemon_live.insert(id, Live { stop, report: rx, why: why.to_string(), daemon: d });
}


// ── devices ────────────────────────────────────────────────────────────

/// Something the device watcher saw.
pub(super) enum Seen {
    /// Every device that can be used now, and what others wait for.
    All(Vec<Device>, Vec<String>),
    /// A phone was just plugged in.
    Plugged(found::Usb),
}

/// Watch for phones on USB, off the main thread: what the kernel lists is
/// read every few seconds (no program started); adb is asked only when
/// that changed.
pub(super) fn watch_devices() -> (Receiver<Seen>, Sender<()>) {
    let (tx, rx) = channel();
    let (look, asked) = channel::<()>();
    std::thread::Builder::new().name("devices".into()).spawn(move || {
        let mut before: Option<Vec<found::Usb>> = None;
        let mut said: Option<(Vec<Device>, Vec<String>)> = None;
        // looked at again: asked to, or a phone still has to let this computer in
        let mut again = true;
        loop {
            let now = found::usb();
            if again || before.as_ref() != Some(&now) {
                let reg = Registry::load();
                let ask = now.iter().any(|u| u.ready) || std::env::var_os("CHUCK_ADB").is_some();
                let waiting: Vec<String> = if ask { found::phones().1.into_iter().map(|(_, why)| format!("A phone is plugged in: {why}.")).collect() }
                    else { Vec::new() };
                let all = if ask { reg.all() } else {
                    let mut v = vec![Device::this()];
                    v.extend(reg.items);
                    v
                };
                again = !waiting.is_empty();
                let notes: Vec<String> = waiting.into_iter().chain(now.iter().filter(|u| !u.ready).map(debugging_off)).collect();
                let news = (all, notes);
                if said.as_ref() != Some(&news) && tx.send(Seen::All(news.0.clone(), news.1.clone())).is_err() {
                    return;
                }
                said = Some(news);
                // (one that was there before Chuck opened isn't news)
                for u in now.iter().filter(|u| before.as_ref().is_some_and(|b| !b.contains(u))) {
                    let _ = tx.send(Seen::Plugged(u.clone()));
                }
                before = Some(now);
            }
            match asked.recv_timeout(Duration::from_secs(3)) {
                Ok(()) => again = true,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(_) => return,
            }
        }
    }).ok();
    (rx, look)
}

fn debugging_off(u: &found::Usb) -> String {
    format!("{} is plugged in, but it doesn't let a computer in yet. On the phone: Settings › About phone, tap Build number seven \
        times; then Settings › System › Developer options, turn USB debugging on and accept the question it asks.", u.name)
}

/// What the watcher saw, shown.
pub(super) fn devices_poll(st: &mut State, shared: &Shared) {
    let seen: Vec<Seen> = st.device_news.as_ref().map(|(rx, _)| rx.try_iter().collect()).unwrap_or_default();
    if seen.is_empty() && st.checks.is_empty() {
        return;
    }
    for s in seen {
        match s {
            Seen::All(all, notes) => {
                for d in &all {
                    if !st.health.contains_key(&d.name) {
                        if let Some(r) = last_check(d) {
                            st.health.insert(d.name.clone(), r);
                        }
                    }
                }
                (st.devices, st.device_notes) = (all, notes);
            }
            Seen::Plugged(u) if u.ready => {
                // its name here, once it lets this computer in
                let known = st.devices.iter().find(|d| d.about == u.name || d.name == chuck_device::as_name(&u.name)).map(|d| d.name.clone());
                let text = match known {
                    Some(n) => format!("**{}** is plugged in. Check what's wrong with it: `/check {n}`. Or say what to do on it.", u.name),
                    None => format!("**{}** is plugged in. Unlock it and accept the question on its screen, and Chuck can check it and work \
                        on it.", u.name),
                };
                if st.running.is_none() {
                    st.ui.status.set_label(&text.replace(['*', '`'], ""));
                }
            }
            Seen::Plugged(u) => {
                if st.running.is_none() {
                    st.ui.status.set_label(&format!("{} is plugged in: the Devices section says how to let Chuck in", u.name));
                }
            }
        }
    }
    let mut done = Vec::new();
    st.checks.retain(|(name, id, rx)| match rx.try_recv() {
        Ok(r) => {
            done.push((name.clone(), id.clone(), r));
            false
        }
        Err(std::sync::mpsc::TryRecvError::Empty) => true,
        Err(_) => false,
    });
    let any = !done.is_empty();
    for (name, id, r) in done {
        let e = match r {
            Ok(report) => {
                st.health.insert(name, report.clone());
                Entry::Health { report }
            }
            Err(e) => Entry::Card { kind: format!("Couldn't check {}", if name == chuck_device::THIS { "this computer" } else { &name }), class: "gap-card".into(), text: e, opens: vec![] },
        };
        // where it was asked for (gone since: here)
        let e2 = e.clone();
        if within(st, &id, |st| { st.add(e); st.save() }).is_none() {
            st.add(e2);
        }
    }
    if any {
        st.save();
        refresh_chats(st, shared);
    }
    refresh_devices(st, shared);
}

/// What its last check found (kept by the check itself).
fn last_check(d: &Device) -> Option<chuck_device::health::Report> {
    serde_json::from_slice(&std::fs::read(d.dir().join("check.json")).ok()?).ok()
}

/// What a check found, in few words: there is little room beside the button.
fn found(bad: usize, warn: usize, when: &str) -> String {
    let what = match (bad, warn) {
        (0, 0) => "Nothing wrong".to_string(),
        (0, n) => format!("{n} to look at"),
        (n, 0) => format!("{n} to fix"),
        (n, m) => format!("{n} to fix, {m} to look at"),
    };
    format!("{what}\nChecked {when}")
}

pub(super) fn refresh_devices(st: &State, shared: &Shared) {
    use chuck_device::health::Level;
    let rows: Vec<_> = st.devices.iter().map(|d| {
        let what = if d.name == chuck_device::THIS { "Not checked yet".to_string() } else {
            format!("{} · {}", if d.about.is_empty() { d.os.label().to_string() } else { d.about.clone() }, d.via()) };
        let last = st.health.get(&d.name).map(|r| (match (r.count(Level::Bad), r.count(Level::Warn)) { (0, 0) => "dot-done", (0, _) => "dot-warn", _ => "dot-fail" }, found(r.count(Level::Bad), r.count(Level::Warn), &crate::when(&r.when))));
        (d.name.clone(), what, last)
    }).collect();
    let checking: Vec<String> = st.checks.iter().map(|c| c.0.clone()).collect();
    st.ui.vitals.last(st.health.get(chuck_device::THIS).map(|r| (r.count(Level::Bad), r.count(Level::Warn))),
                      checking.iter().any(|c| c == chuck_device::THIS));
    let (w1, w2) = (Rc::downgrade(shared), Rc::downgrade(shared));
    st.panel.set_devices(&rows, &st.device_notes, &checking,
        Rc::new(move |n| if let Some(sh) = w1.upgrade() {
            crate::next(move || check_device(&mut sh.borrow_mut(), &sh, &n));
        }),
        Rc::new(move || if let Some(sh) = w2.upgrade() {
            crate::next(move || settings_dialog(&sh, "devices"));
        }));
}

/// Check a device's health: plain code, no model, nothing changed.
pub(super) fn check_device(st: &mut State, shared: &Shared, name: &str) {
    let name = if name.trim().is_empty() { chuck_device::THIS } else { name.trim() };
    let found = st.devices.iter().find(|d| d.name == name).cloned().or_else(|| Registry::load().find(name));
    let Some(dev) = found else {
        let have: Vec<String> = st.devices.iter().map(|d| d.name.clone()).collect();
        st.add(Entry::Card { kind: "No such device".into(), class: "gap-card".into(), text: format!("No device is called {name}. There is: {}.\n\n\
            Connect another one in Settings › Devices.", have.join(", ")), opens: vec![] });
        return;
    };
    if st.checks.iter().any(|c| c.0 == dev.name) {
        return;
    }
    let (tx, rx) = channel();
    let d = dev.clone();
    std::thread::Builder::new().name("health".into()).spawn(move || {
        let _ = tx.send(chuck_device::health::check(&d, None));
    }).ok();
    st.say("step", format!("A look at {}. It changes nothing.", if dev.name == chuck_device::THIS { "this computer" } else { &dev.name }));
    st.checks.push((dev.name, st.saved.id.clone(), rx));
    refresh_devices(st, shared);
}
