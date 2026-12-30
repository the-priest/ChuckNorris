//! The three choices under your thumb: where Chuck works, what it may do
//! without asking, and which model thinks.

use chuck_win::names::Real;
use super::*;
use chuck_runtime::account;
use chuck_runtime::setup::Thinking;
use chuck_sandbox::Access;

/// What Chuck may do, in words for a list: (the choice, its name, what it means).
pub(super) const ACCESS: &[(Access, &str, &str)] = &[
    (Access::Full, "Full access", "Works without asking. Asks only before something is destroyed for good, or your private keys and passwords are read"),
    (Access::NoLimits, "No limits", "Asks nothing, ever. A mistake can wipe a disk"),
    (Access::Guarded, "Asks first", "Looks freely. Asks before it changes this computer"),
    (Access::ReadOnly, "Look only", "Reads and looks; changes nothing"),
    (Access::SandboxNet, "Inside the folder", "Only the project's own folder can change"),
    (Access::Sandbox, "Inside the folder, offline", "The same, with no network"),
];

pub(super) fn access_name(a: Access) -> &'static str {
    ACCESS.iter().find(|x| x.0 == a).map_or("Asks first", |x| x.1)
}

/// One choice in a menu: a tick, its name, what it means.
fn row(title: &str, sub: &str, on: bool, pop: &gtk::Popover, run: impl Fn() + 'static) -> gtk::Button {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let tick = crate::icons::image("ok");
    tick.add_css_class("menu-tick");
    tick.set_opacity(if on { 1.0 } else { 0.0 });
    line.append(&tick);
    let col = gtk::Box::new(gtk::Orientation::Vertical, 1);
    let t = label(title, &["menu-title"]);
    t.set_max_width_chars(44);
    col.append(&t);
    if !sub.is_empty() {
        let s = label(sub, &["menu-sub"]);
        s.set_max_width_chars(44);
        col.append(&s);
    }
    line.append(&col);
    let b = gtk::Button::builder().child(&line).build();
    b.add_css_class("flat");
    b.add_css_class("menu-row");
    // (weakly: a menu whose lines held it would never go, and it is made anew each time it opens)
    let pop = pop.downgrade();
    b.connect_clicked(move |_| {
        if let Some(p) = pop.upgrade() {
            p.popdown();
        }
        run();
    });
    b
}

/// Something to do, in a menu where something was pressed.
pub(super) fn line(pop: &gtk::Popover, icon: &str, text: &str, class: Option<&str>, run: impl Fn() + 'static) -> gtk::Button {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 11);
    line.append(&crate::icons::image(icon));
    line.append(&label(text, &["menu-plain"]));
    let b = gtk::Button::builder().child(&line).build();
    for c in ["flat", "menu-row"].into_iter().chain(class) {
        b.add_css_class(c);
    }
    let pop = pop.downgrade();
    b.connect_clicked(move |_| {
        if let Some(p) = pop.upgrade() {
            p.popdown();
        }
        run();
    });
    b
}

/// An empty menu that opens at a point of `on`, and is gone when it closes.
pub(super) fn menu_at(on: &impl IsA<gtk::Widget>, x: f32, y: f32) -> (gtk::Popover, gtk::Box) {
    let (pop, col) = menu();
    pop.set_parent(on);
    pop.set_position(gtk::PositionType::Bottom);
    pop.set_halign(gtk::Align::Start);
    pop.set_pointing_to(Some(&gdk::Rectangle::new(x as i32, y as i32, 1, 1)));
    pop.connect_closed(|p| {
        let p = p.clone();
        crate::next(move || crate::away(&p));
    });
    (pop, col)
}

/// The list of a drop-down in the way of the other menus: a tick in front of what is chosen, the names in line.
pub(super) fn ticked(of: &impl IsA<gtk::Widget>) -> gtk::SignalListItemFactory {
    let f = gtk::SignalListItemFactory::new();
    let of = of.clone().upcast::<gtk::Widget>().downgrade();
    let chosen = |of: &gtk::Widget, i: &gtk::ListItem| i.item().is_some() && of.property::<Option<glib::Object>>("selected-item") == i.item();
    let show = move |of: &gtk::Widget, i: &gtk::ListItem| if let Some(tick) = i.child().and_then(|c| c.first_child()) {
        tick.set_opacity(if chosen(of, i) { 1.0 } else { 0.0 });
    };
    let o = of.clone();
    f.connect_setup(move |_, i| {
        let Some((i, of)) = i.downcast_ref::<gtk::ListItem>().zip(o.upgrade()) else { return };
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        let tick = crate::icons::image("ok");
        tick.add_css_class("menu-tick");
        line.append(&tick);
        let name = gtk::Label::builder().xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).max_width_chars(44).build();
        line.append(&name);
        i.set_child(Some(&line));
        let i = i.downgrade();
        of.connect_notify_local(Some("selected-item"), move |of, _| if let Some(i) = i.upgrade() {
            show(of, &i);
        });
    });
    f.connect_bind(move |_, i| {
        let Some((i, of)) = i.downcast_ref::<gtk::ListItem>().zip(of.upgrade()) else { return };
        if let Some(l) = i.child().and_then(|c| c.last_child()).and_downcast::<gtk::Label>() {
            l.set_text(&i.item().and_downcast::<gtk::StringObject>().map(|s| s.string()).unwrap_or_default());
        }
        show(&of, i);
    });
    f
}

/// The list a drop-down opens is as wide as its names need, however narrow the button is (and whatever is left of
/// them while one is searched for), and shows a dozen of them without scrolling.
pub(super) fn roomy(of: &gtk::Widget, at: gtk::Align) {
    let mut c = of.first_child();
    while let Some(w) = c {
        if let Some(p) = w.downcast_ref::<gtk::Popover>() {
            p.set_halign(at);
            if let Some(inside) = p.child() {
                inside.set_width_request(270);
            }
        }
        if let Some(s) = w.downcast_ref::<gtk::ScrolledWindow>() {
            s.set_max_content_height(410);
        }
        roomy(&w, at);
        c = w.next_sibling();
    }
}

pub(super) fn menu() -> (gtk::Popover, gtk::Box) {
    let col = gtk::Box::new(gtk::Orientation::Vertical, 2);
    col.set_margin_top(4);
    col.set_margin_bottom(4);
    let sc = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).propagate_natural_height(true)
        .propagate_natural_width(true).max_content_height(460).child(&col).build();
    let p = gtk::Popover::builder().child(&sc).has_arrow(false).build();
    p.add_css_class("menu");
    (p, col)
}

/// After the menu is gone: change the state and show it.
fn later(shared: &Shared, f: impl FnOnce(&mut State, &Shared) + 'static) {
    let sh = shared.clone();
    crate::next(move || f(&mut sh.borrow_mut(), &sh));
}

/// The menu of a button, made anew: the one it had goes for good (see [`crate::away`], GTK takes it off by itself here).
fn anew(b: &gtk::MenuButton, menu: &gtk::Popover) {
    let was = b.popover();
    // (the keyboard first: GTK 4.14 never lets go of what goes away with the keyboard in it)
    if was.as_ref().zip(b.root().and_then(|r| r.focus())).is_some_and(|(p, at)| at.is_ancestor(p)) {
        b.grab_focus();
    }
    if let Some(p) = &was {
        p.set_sensitive(false);
    }
    b.set_popover(Some(menu));
    if let Some(p) = was {
        p.set_child(gtk::Widget::NONE);
    }
}

pub(super) fn wire(shared: &Shared) {
    let st = shared.borrow();
    let menus: [(&gtk::MenuButton, fn(&Shared) -> gtk::Popover); 4] = [(&st.ui.scope_btn, scope_menu), (&st.ui.access_btn, access_menu),
                                                                        (&st.ui.model_btn, model_menu), (&st.ui.effort_btn, effort_menu)];
    for (b, menu) in menus {
        let sh = shared.clone();
        b.set_create_popup_func(move |b| anew(b, &menu(&sh)));
    }
}

fn scope_menu(shared: &Shared) -> gtk::Popover {
    let (pop, col) = menu();
    let home = chuck_sandbox::jail::home();
    let here = shared.borrow().folder.clone();
    let go = |p: PathBuf| {
        let sh = shared.clone();
        move || {
            let p = p.clone();
            later(&sh, move |st, sh| st.work_in(p, sh));
        }
    };
    col.append(&row("This computer", "Anything: settings, files, apps, questions", here == home, &pop, go(home.clone())));
    let mut recent = Vec::new();
    for l in chat::list(200) {
        let p = PathBuf::from(&l.folder);
        if !l.folder.is_empty() && p != home && !recent.contains(&p) && p.is_dir() {
            recent.push(p);
        }
    }
    if here != home && !recent.contains(&here) {
        recent.insert(0, here.clone());
    }
    if !recent.is_empty() {
        col.append(&label("Projects", &["menu-head"]));
    }
    for p in recent.into_iter().take(10) {
        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string());
        col.append(&row(&name, &tilde(&p), p == here, &pop, go(p.clone())));
    }
    let sh = shared.clone();
    col.append(&row("Choose a folder…", "Chuck stays inside it and can put it back as it was", false, &pop, move || pick_folder(&sh)));
    pop
}

pub(super) fn pick_folder(shared: &Shared) {
    let dialog = gtk::FileDialog::builder().title("Work in this folder").modal(true).build();
    let (sh, win) = (shared.clone(), shared.borrow().ui.window.clone());
    dialog.select_folder(Some(&win), gtk::gio::Cancellable::NONE, move |r| {
        if let Some(p) = r.ok().and_then(|f| f.path()).and_then(|p| p.real().ok()) {
            later(&sh, move |st, sh| st.work_in(p, sh));
        }
    });
}

/// A path as people write it.
pub(super) fn tilde(p: &Path) -> String {
    match p.strip_prefix(chuck_sandbox::jail::home()) {
        Ok(r) if r.as_os_str().is_empty() => "~".into(),
        Ok(r) => format!("~/{}", r.display()),
        Err(_) => p.display().to_string(),
    }
}

fn access_menu(shared: &Shared) -> gtk::Popover {
    let (pop, col) = menu();
    let (folder, whole) = {
        let st = shared.borrow();
        (st.folder.clone(), st.whole())
    };
    let now = setup::access_of(&Settings::load(), &folder);
    col.append(&label(&if whole { "Without asking, Chuck may".to_string() } else {
        format!("In {}, Chuck may", folder.file_name().unwrap_or_default().to_string_lossy()) }, &["menu-head"]));
    for (a, name, what) in ACCESS {
        let boxed = matches!(a, Access::Sandbox | Access::SandboxNet);
        if boxed && (whole || chuck_sandbox::bwrap().is_none()) {
            continue; // never offer a jail that isn't there
        }
        let sh = shared.clone();
        col.append(&row(name, what, now == *a, &pop, move || later(&sh, move |st, _| {
            let mut s = Settings::load();
            // on the computer itself it's the rule for everywhere; a project can have its own
            setup::set_access(&mut s, (!st.whole()).then_some(st.folder.as_path()), *a);
            let kept = s.save();
            st.refresh_header();
            if let Err(e) = kept {
                st.toast(&format!("What Chuck may do is as before: {e}"));
            } else if st.running.is_some() {
                st.ui.status.set_label("From the next job on");
            }
        })));
    }
    pop
}

/// The account's models, for the menu and Settings (asked off the main
/// thread; kept until the account changes).
pub(super) fn load_models(st: &mut State) {
    if st.opts.model.is_some() || st.models_asked.is_some() {
        return;
    }
    let (tx, rx) = channel();
    std::thread::Builder::new().name("models".into()).spawn(move || {
        let s = Settings::load();
        let r = account::account(&s).and_then(|a| {
            let live = a.check(&s)?;
            let mut m = setup::models(&s);
            setup::settle(&mut m, &a, &live)?;
            Ok(Ai { service: a.provider.name.to_string(), model: m.main, models: chuck_core::models::for_chat(&live) })
        });
        let _ = tx.send(r);
    }).ok();
    st.models_asked = Some(rx);
}

/// The menu again, with the models in it.
pub(super) fn models_came(shared: &Shared) {
    let b = shared.borrow().ui.model_btn.clone();
    b.grab_focus();
    anew(&b, &model_menu(shared));
    b.popup();
}

/// Above a long list of models: what is typed leaves only those it fits, and
/// Return takes the first. `rest` is not about models: it is away meanwhile.
fn find_model(pop: &gtk::Popover, col: &gtk::Box, models: Vec<(String, gtk::Button)>, rest: Vec<gtk::Widget>) {
    let find = gtk::SearchEntry::builder().placeholder_text("Find a model").build();
    find.add_css_class("menu-find");
    let none = label("No model is called that", &["menu-sub"]);
    none.set_margin_start(12);
    none.set_margin_top(8);
    none.set_margin_bottom(8);
    none.set_visible(false);
    col.append(&none);
    let models = Rc::new(models);
    let all = models.clone();
    find.connect_search_changed(move |f| {
        // (it stays as wide as it is while the list gets shorter)
        if let Some(all) = f.parent().filter(|w| w.width_request() < 0) {
            all.set_size_request(all.width(), -1);
        }
        let q = f.text().to_lowercase();
        let fits = |name: &str| q.split_whitespace().all(|w| name.contains(w));
        all.iter().for_each(|(name, row)| row.set_visible(fits(name)));
        rest.iter().for_each(|w| w.set_visible(q.trim().is_empty()));
        none.set_visible(!all.iter().any(|(name, _)| fits(name)));
    });
    find.connect_activate(move |_| {
        if let Some((_, row)) = models.iter().find(|(_, row)| row.get_visible()) {
            row.emit_clicked();
        }
    });
    let p = pop.downgrade();
    find.connect_stop_search(move |_| if let Some(p) = p.upgrade() { p.popdown() });
    if let Some(sc) = pop.child() {
        pop.set_child(gtk::Widget::NONE);
        let all = gtk::Box::new(gtk::Orientation::Vertical, 4);
        all.append(&find);
        all.append(&sc);
        pop.set_child(Some(&all));
    }
}

/// How many bars an effort has.
pub(super) fn bars(t: Thinking) -> Option<u8> {
    match t {
        Thinking::Smart => None,
        Thinking::Off => Some(0),
        Thinking::Always(e) => Some(e as u8 + 1),
    }
}

/// The efforts side by side, and under them what the chosen one means, `inset` from the edge: right under the words
/// above it. `chosen` is told of another one.
pub(super) fn effort_pick(now: Thinking, inset: i32, chosen: impl Fn(Thinking) + 'static) -> gtk::Box {
    let col = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let faces = setup::LEVELS.iter().map(|(t, name, _)| {
        let face = gtk::Box::new(gtk::Orientation::Vertical, 5);
        face.append(&crate::pick::Gauge::new(bars(*t)));
        let l = label(name, &["pick-name"]);
        l.set_xalign(0.5);
        l.set_wrap(false);
        l.set_ellipsize(gtk::pango::EllipsizeMode::End);
        face.append(&l);
        (face.upcast(), *name)
    }).collect();
    let at = setup::LEVELS.iter().position(|l| l.0 == now).unwrap_or(0);
    let pick = crate::pick::Pick::new(faces, at);
    // (all of them stand there, one is seen: what is under them never moves)
    let says = gtk::Stack::builder().transition_type(gtk::StackTransitionType::Crossfade).transition_duration(180).build();
    for (i, (_, _, what)) in setup::LEVELS.iter().enumerate() {
        let l = label(what, &["menu-sub"]);
        l.set_max_width_chars(46);
        l.set_valign(gtk::Align::Start);
        l.set_margin_start(inset);
        l.set_margin_end(inset);
        says.add_named(&l, Some(&i.to_string()));
    }
    says.set_visible_child_name(&at.to_string());
    let s = says.clone();
    pick.connect_chosen(move |i| {
        s.set_visible_child_name(&i.to_string());
        chosen(setup::LEVELS[i].0);
    });
    col.append(&pick);
    col.append(&says);
    col
}

/// How hard it thinks: it stays open, to try them, and what is chosen counts at once.
fn effort_menu(shared: &Shared) -> gtk::Popover {
    let (pop, col) = menu();
    let head = label("How hard it thinks", &["menu-head"]);
    col.append(&head);
    let sh = shared.clone();
    let all = effort_pick(setup::thinking(&Settings::load()), 6, move |t| later(&sh, move |st, _| st.set_effort(t)));
    all.set_margin_start(6);
    all.set_margin_end(6);
    all.set_margin_bottom(6);
    all.set_size_request(388.min(shared.borrow().ui.window.width() - 60), -1);
    col.append(&all);
    if shared.borrow().running.is_some() {
        let l = label("What it is doing now goes on as it began: this counts from the next job on.", &["menu-foot"]);
        l.set_max_width_chars(46);
        col.append(&l);
    }
    if let Some(p) = all.first_child().and_downcast::<crate::pick::Pick>() {
        pop.connect_map(move |_| p.focus());
    }
    pop
}

fn model_menu(shared: &Shared) -> gtk::Popover {
    let (pop, col) = menu();
    let mut models = Vec::new();
    let s = Settings::load();
    let sh = shared.clone();
    let settings = move |what: &'static str| {
        let sh = sh.clone();
        move || {
            let sh = sh.clone();
            crate::next(move || settings_dialog(&sh, what));
        }
    };
    let ai = shared.borrow().ai.clone();
    match ai {
        Some(Ok(ai)) => {
            let p = account::chosen(&s).map(|p| p.id).unwrap_or("");
            let picked = setup::models(&s).main;
            let choose = |m: String| {
                let sh = shared.clone();
                move || {
                    let m = m.clone();
                    later(&sh, move |st, _| {
                        let mut s = Settings::load();
                        account::put(&mut s, p, "model", &m);
                        let _ = s.save();
                        load_models(st);
                    });
                }
            };
            col.append(&label(&ai.service, &["menu-head"]));
            col.append(&row("The best one", &if picked.is_empty() { format!("Chuck chooses: {}", short(&ai.model)) } else {
                "Chuck chooses the newest that suits it".into() }, picked.is_empty(), &pop, choose(String::new())));
            // (what an unknown service asks for a model, nobody here knows)
            let known = account::chosen(&s).is_some_and(|p| p.id != "custom");
            for m in &ai.models {
                let price = match chuck_model::price_for(m).filter(|_| known) {
                    Some((i, _, o)) if i + o > 0.0 => format!("${i:.2} in, ${o:.2} out per million tokens"),
                    Some(_) => "free".into(),
                    None => String::new(),
                };
                let b = row(short(m), &price, *m == picked, &pop, choose(m.clone()));
                col.append(&b);
                models.push((m.to_lowercase(), b));
            }
        }
        Some(Err(e)) => col.append(&row("Not connected", &e, false, &pop, settings("ai"))),
        None => {
            let l = label("Asking which models there are…", &["menu-sub"]);
            l.set_margin_start(12);
            l.set_margin_end(12);
            col.append(&l);
        }
    }
    let sh = shared.clone();
    col.append(&row("Another service or key…", "", false, &pop, move || {
        let sh = sh.clone();
        crate::next(move || settings_dialog(&sh, "ai"));
    }));
    if models.len() > 10 {
        let mut rest = Vec::new();
        let mut w = col.first_child();
        while let Some(x) = w {
            w = x.next_sibling();
            if !models.iter().any(|(_, b)| *b == x) {
                rest.push(x);
            }
        }
        find_model(&pop, &col, models, rest);
    }
    pop
}
