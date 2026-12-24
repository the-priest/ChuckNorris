//! Tool servers (MCP) in Settings › Tools: put in by their address or their command, tried at once, signed in to in the
//! browser, switched off and taken out. mcp.json is what they are written down in; nobody has to open it.

use super::skills::{sheet, small};
use super::*;
use chuck_mcp::{Hands, Manager, Spec, Status};
use std::sync::{mpsc, Mutex};

type Again = Rc<dyn Fn()>;

fn capital(t: &str) -> String {
    let n = t.chars().next().map_or(0, char::len_utf8);
    t[..n].to_uppercase() + &t[n..]
}

/// Do something that takes a while, and then what follows from it (not when what it belongs to is gone).
fn aside<T: Send + 'static>(of: &impl IsA<gtk::Widget>, work: impl FnOnce() -> T + Send + 'static, then: impl FnOnce(T) + 'static) {
    let (tx, rx) = mpsc::channel();
    let _ = std::thread::Builder::new().name("mcp".into()).spawn(move || {
        let _ = tx.send(work());
    });
    let (of, mut then) = (of.clone().upcast::<gtk::Widget>().downgrade(), Some(then));
    glib::timeout_add_local(Duration::from_millis(60), move || match rx.try_recv() {
        Ok(r) => {
            if let (Some(_), Some(then)) = (of.upgrade(), then.take()) {
                then(r);
            }
            glib::ControlFlow::Break
        }
        Err(mpsc::TryRecvError::Empty) if of.upgrade().is_some() => glib::ControlFlow::Continue,
        Err(_) => glib::ControlFlow::Break,
    });
}

/// Sign in to one: the browser opens, and what is in front here goes when it's done there.
fn sign_in(mcp: &Arc<Manager>, name: &str, over: &impl IsA<gtk::Widget>, again: Again) {
    let d = adw::AlertDialog::new(Some(&format!("Sign in to {name}")), Some("Asking it where …"));
    d.add_response("no", "Cancel");
    d.set_close_response("no");
    // (for a browser on another computer: it ends at a page that can't be shown, and its address says all there is to know)
    let end = gtk::Entry::builder().placeholder_text("Or paste the address it ended at").tooltip_text("Signed in on another computer? It ends there at a page that can't be shown. Its address is all Chuck needs.").build();
    let (once_more, copy) = (small("Open it again"), small("Copy the address"));
    let two = gtk::Box::builder().spacing(8).halign(gtk::Align::Center).build();
    two.append(&once_more);
    two.append(&copy);
    let ways = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(12).visible(false).build();
    ways.append(&two);
    ways.append(&end);
    d.set_extra_child(Some(&ways));
    let stop = Arc::new(AtomicBool::new(false));
    let typed: Arc<Mutex<Option<String>>> = Arc::default();
    let at = Rc::new(RefCell::new(String::new()));
    let (utx, urx) = mpsc::channel::<String>();
    let (t2, s2, m2, n2) = (typed.clone(), stop.clone(), mcp.clone(), name.to_string());
    let (dw, ww, a2) = (d.downgrade(), ways.downgrade(), at.clone());
    glib::timeout_add_local(Duration::from_millis(80), move || {
        let (Some(d), Some(ways)) = (dw.upgrade(), ww.upgrade()) else { return glib::ControlFlow::Break };
        match urx.try_recv() {
            Ok(url) => {
                d.set_body("Your browser opens. When you are done there, this goes by itself.");
                ways.set_visible(true);
                crate::media::open_uri(&url, &ways);
                *a2.borrow_mut() = url;
                glib::ControlFlow::Break
            }
            Err(mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
            Err(_) => glib::ControlFlow::Break,
        }
    });
    let done = Rc::new(Cell::new(false));
    let (dw, over_) = (d.downgrade(), over.clone().upcast::<gtk::Widget>().downgrade());
    let (again2, done2, name2) = (again.clone(), done.clone(), name.to_string());
    aside(over, move || {
        let hands = Hands { show: &|u| { let _ = utx.send(u.to_string()); }, typed: &|| t2.lock().unwrap().take(), stop: &|| s2.load(Ordering::Relaxed) };
        m2.sign_in(&n2, &hands).map(|_| ())
    }, move |r| {
        again2();
        if done2.replace(true) {
            return;
        }
        if let Some(d) = dw.upgrade() {
            d.force_close();
        }
        if let (Err(e), Some(over)) = (r, over_.upgrade()) {
            let d = adw::AlertDialog::new(Some(&format!("You aren't signed in to {name2}")), Some(&capital(&e)));
            d.add_response("ok", "Close");
            d.present(Some(&over));
        }
    });
    let t3 = typed.clone();
    end.connect_changed(move |e| if e.text().contains("code=") || e.text().contains("error=") {
        *t3.lock().unwrap() = Some(e.text().to_string());
    });
    let at2 = at.clone();
    once_more.connect_clicked(move |b| crate::media::open_uri(&at2.borrow(), b));
    copy.connect_clicked(move |b| {
        b.clipboard().set_text(&at.borrow());
        b.set_label("Copied");
    });
    d.connect_response(None, move |_, _| {
        done.set(true);
        stop.store(true, Ordering::Relaxed);
    });
    d.present(Some(over));
}

/// Its tools, and what it may do.
fn view(mcp: &Arc<Manager>, name: &str, over: &impl IsA<gtk::Widget>, again: Again) {
    let Some(s) = mcp.status().into_iter().find(|s| s.name == name) else { return };
    let page = adw::PreferencesPage::new();
    let d = sheet(name, &page, 640, 640);
    let top = adw::PreferencesGroup::new();
    let what = adw::ActionRow::builder().title(if s.what.starts_with("http") { "Its address" } else { "Its command" }).subtitle(md::escape(&s.what)).css_classes(["property"]).build();
    what.set_subtitle_selectable(true);
    what.set_subtitle_lines(0);
    top.add(&what);
    let trusted = chuck_mcp::all(mcp.path()).ok().and_then(|a| a.get(name).map(|x| x.0.trust)).unwrap_or(false);
    let trust = adw::SwitchRow::builder().title("Trust it").subtitle("You're never asked about what it does, whatever your access setting says").active(trusted).build();
    let (m, n, a) = (mcp.clone(), name.to_string(), again.clone());
    trust.connect_active_notify(move |r| {
        if let Err(e) = chuck_mcp::trust(m.path(), &n, r.is_active()) {
            r.set_subtitle(&md::escape(&e));
        }
        m.sync();
        a();
    });
    top.add(&trust);
    if s.can_sign_in && !s.signed_in {
        let row = adw::ActionRow::builder().title("You aren't signed in").subtitle("Many show their tools to everybody, and want to know who it is when one is used").build();
        row.set_subtitle_lines(0);
        let b = small("Sign in");
        let (m, n, a, dw) = (mcp.clone(), name.to_string(), again.clone(), d.downgrade());
        let over = over.clone().upcast::<gtk::Widget>().downgrade();
        b.connect_clicked(move |_| {
            if let Some(d) = dw.upgrade() {
                d.close();
            }
            if let Some(over) = over.upgrade() {
                sign_in(&m, &n, &over.ancestor(adw::PreferencesPage::static_type()).unwrap_or(over.clone()), a.clone());
            }
        });
        row.add_suffix(&b);
        top.add(&row);
    }
    if s.signed_in {
        let row = adw::ActionRow::builder().title("You are signed in").build();
        let b = small("Sign out");
        let (m, n, a, dw) = (mcp.clone(), name.to_string(), again.clone(), d.downgrade());
        b.connect_clicked(move |b| {
            b.set_sensitive(false);
            let (m, n, a, dw) = (m.clone(), n.clone(), a.clone(), dw.clone());
            aside(b, move || m.sign_out(&n), move |_| {
                a();
                if let Some(d) = dw.upgrade() {
                    d.close();
                }
            });
        });
        row.add_suffix(&b);
        top.add(&row);
    }
    page.add(&top);
    let tools = mcp.tools_of(name);
    let g = adw::PreferencesGroup::builder().title(match tools.len() { 0 => "It has no tools".to_string(), 1 => "Its tool".into(), n => format!("Its {n} tools") }).build();
    if tools.is_empty() && s.state != chuck_mcp::State::Running {
        g.set_title("Its tools aren't known yet");
        g.set_description(Some(&md::escape(&capital(&s.detail))));
    }
    for t in &tools {
        let row = adw::ActionRow::builder().title(md::escape(&t.name)).subtitle(md::escape(&t.short())).build();
        row.set_subtitle_lines(4);
        let does = label(t.does(), &["dim-label", "caption"]);
        does.set_wrap(false);
        row.add_suffix(&does);
        g.add(&row);
    }
    page.add(&g);
    d.present(Some(over));
}

fn row(mcp: &Arc<Manager>, s: &Status, again: &Again) -> adw::ActionRow {
    use chuck_mcp::State as S;
    // (where it is; of a program only what it is called)
    let host = match s.what.split_once("://") {
        Some((_, r)) => r.split('/').next().unwrap_or(r).to_string(),
        None => s.what.split(' ').map(|w| w.rsplit('/').find(|p| !p.is_empty()).filter(|_| w.starts_with('/')).unwrap_or(w)).collect::<Vec<_>>().join(" "),
    };
    let sub = match s.state {
        S::Running => format!("{} · {host}", s.detail),
        S::Starting => "Starting …".into(),
        S::Off => host,
        S::Stopped => "Starts with the next job".into(),
        S::SignIn if s.signed_in => format!("{} · {host}", capital(&s.detail)),
        S::SignIn => format!("You have to sign in to it once · {host}"),
        S::Failed => capital(&s.detail),
    };
    let row = adw::ActionRow::builder().title(md::escape(&s.name)).subtitle(md::escape(&sub)).build();
    row.set_subtitle_lines(3);
    let mark = crate::icons::image(match s.state { S::Failed => "warn", S::SignIn => "key", _ => "plug" });
    mark.add_css_class(match s.state { S::Running => "runs", S::Failed => "risk-grave", _ => "dim-label" });
    row.add_prefix(&mark);
    // (mcp.json itself can't be read: there is nothing to switch)
    if s.name == "mcp.json" {
        return row;
    }
    let name = s.name.clone();
    let busy = |b: &gtk::Button, work: Box<dyn FnOnce() + Send>, again: Again| {
        b.set_sensitive(false);
        aside(b, work, move |_| again());
    };
    if s.state == S::SignIn {
        let b = small("Sign in");
        b.add_css_class("suggested-action");
        let (m, n, a) = (mcp.clone(), name.clone(), again.clone());
        b.connect_clicked(move |b| sign_in(&m, &n, &b.ancestor(adw::PreferencesPage::static_type()).unwrap_or(b.clone().upcast()), a.clone()));
        row.add_suffix(&b);
    }
    if s.state == S::Failed {
        let b = small("Try again");
        let (m, n, a) = (mcp.clone(), name.clone(), again.clone());
        b.connect_clicked(move |b| {
            let (m, n) = (m.clone(), n.clone());
            busy(b, Box::new(move || drop(m.start_one(&n))), a.clone());
        });
        row.add_suffix(&b);
    }
    let x = crate::icons::button("trash");
    x.add_css_class("flat");
    x.set_valign(gtk::Align::Center);
    x.set_tooltip_text(Some("Take it out"));
    let (m, n, a, rw) = (mcp.clone(), name.clone(), again.clone(), row.downgrade());
    x.connect_clicked(move |x| {
        let d = adw::AlertDialog::new(Some(&format!("Take out {n}?")), Some("Chuck can't use its tools any more, and its key or sign-in is forgotten. The server itself stays as it is."));
        d.add_responses(&[("no", "Keep it"), ("yes", "Take it out")]);
        d.set_response_appearance("yes", adw::ResponseAppearance::Destructive);
        d.set_close_response("no");
        let (m, n, a, rw) = (m.clone(), n.clone(), a.clone(), rw.clone());
        d.connect_response(Some("yes"), move |_, _| {
            // (its sign-in goes with it: that needs the entry)
            m.forget(&n);
            match chuck_mcp::remove(m.path(), &n) {
                Ok(()) => m.sync(),
                Err(e) => if let Some(r) = rw.upgrade() { return r.set_subtitle(&md::escape(&e)) },
            }
            a();
        });
        d.present(Some(x));
    });
    row.add_suffix(&x);
    let on = gtk::Switch::builder().active(s.state != S::Off).valign(gtk::Align::Center).tooltip_text("May Chuck use it?").build();
    let (m, n, a, rw) = (mcp.clone(), name.clone(), again.clone(), row.downgrade());
    on.connect_active_notify(move |b| {
        if let (Err(e), Some(r)) = (chuck_mcp::switch(m.path(), &n, b.is_active()), rw.upgrade()) {
            r.set_subtitle(&md::escape(&e));
        }
        m.sync();
        a();
    });
    row.add_suffix(&on);
    if s.state != S::Off {
        row.set_activatable(true);
        let (m, a) = (mcp.clone(), again.clone());
        row.connect_activated(move |r| view(&m, &name, r, a.clone()));
    }
    row
}

/// The services many people have, to choose one from: `take` is given its address.
fn choice(mcp: &Arc<Manager>, over: &impl IsA<gtk::Widget>, take: impl Fn(&str) + Clone + 'static) {
    let page = adw::PreferencesPage::new();
    let g = adw::PreferencesGroup::builder().title("Well-known ones").description("You sign in with your browser, at the service itself: Chuck never sees your password.").build();
    page.add(&g);
    let d = sheet("Tool servers", &page, 640, 640);
    let have: Vec<String> = chuck_mcp::all(mcp.path()).unwrap_or_default().into_values().map(|(s, _)| s.url).collect();
    for k in chuck_mcp::SERVICES {
        let row = adw::ActionRow::builder().title(k.title).subtitle(md::escape(&if k.open { format!("{} · no sign-in", k.what) } else { k.what.to_string() })).build();
        let there = have.iter().any(|u| u == k.url);
        let b = small(if there { "Added" } else { "Add" });
        b.set_sensitive(!there);
        let (take, dw) = (take.clone(), d.downgrade());
        b.connect_clicked(move |_| {
            if let Some(d) = dw.upgrade() {
                d.close();
            }
            take(k.url);
        });
        row.add_suffix(&b);
        g.add(&row);
    }
    d.present(Some(over));
}

/// Those other programs on this computer know, to be taken over one by one.
fn known_sheet(mcp: &Arc<Manager>, known: Vec<chuck_mcp::Known>, over: &impl IsA<gtk::Widget>, again: Again) {
    let page = adw::PreferencesPage::new();
    let g = adw::PreferencesGroup::builder().title("Known to other programs here")
        .description("Take over those you use: a server that is a program runs on this computer with your rights.").build();
    for k in known {
        let row = adw::ActionRow::builder().title(md::escape(&k.name)).subtitle(md::escape(&format!("{} · {}", k.from, k.spec.what()))).build();
        row.set_subtitle_lines(2);
        let b = small("Take over");
        let (m, a, rw) = (mcp.clone(), again.clone(), row.downgrade());
        b.connect_clicked(move |b| {
            b.set_sensitive(false);
            match chuck_mcp::put(m.path(), &k.name, &Spec { trust: false, ..k.spec.clone() }) {
                Ok(()) => {
                    b.set_label("Taken over");
                    m.sync();
                    a();
                }
                Err(e) => if let Some(r) = rw.upgrade() { r.set_subtitle(&md::escape(&e)) },
            }
        });
        row.add_suffix(&b);
        g.add(&row);
    }
    page.add(&g);
    sheet("Tool servers", &page, 640, 560).present(Some(over));
}

/// The part of the page that is about them.
pub(super) fn groups(shared: &Shared) -> Vec<adw::PreferencesGroup> {
    let (mcp, folder) = { let st = shared.borrow(); (st.mcp.clone(), st.folder.clone()) };
    let list = adw::PreferencesGroup::builder().title("Tool servers (MCP)")
        .description("They give Chuck more tools: your calendar, issues, databases, and whatever else has one. With Full access you're asked only before a tool that says it destroys something; with Asks first, before any that may change things.").build();
    let add = adw::PreferencesGroup::new();
    let place = adw::EntryRow::builder().title("Add one: its address, or its command").build();
    let key = adw::PasswordEntryRow::builder().title("Its key, if it has one (else you sign in with your browser)").visible(false).build();
    let go = small("Add");
    place.add_suffix(&go);
    let state = adw::ActionRow::builder().title(md::escape("For example https://mcp.linear.app/mcp\nor npx -y @playwright/mcp"))
        .subtitle("What a server's maker gives for Claude or Cursor can be pasted, too").build();
    state.set_title_lines(0);
    state.set_subtitle_lines(0);
    let file = small("mcp.json");
    file.set_tooltip_text(Some("The file they are written down in"));
    file.connect_clicked(|_| {
        let p = chuck_mcp::config_path();
        if !p.exists() {
            let _ = chuck_store::settings::write_private(&p, b"{\n  \"mcpServers\": {\n  }\n}\n");
        }
        attach::launch(p);
    });
    state.add_suffix(&file);
    let many = adw::ActionRow::builder().title("Well-known ones").subtitle(md::escape(&format!("{} and others", chuck_mcp::SERVICES.iter().take(4).map(|k| k.title).collect::<Vec<_>>().join(", ")))).build();
    let choose = small("Choose");
    many.add_suffix(&choose);
    for r in [many.upcast_ref::<gtk::Widget>(), place.upcast_ref(), key.upcast_ref(), state.upcast_ref()] {
        add.add(r);
    }
    let others = adw::ActionRow::builder().title("Known to other programs here").visible(false).build();
    others.set_subtitle_lines(2);
    let take = small("Look");
    others.add_suffix(&take);
    add.add(&others);

    // what is on the page now, and the rows it is shown in
    let shown: Rc<RefCell<Vec<Status>>> = Rc::default();
    let rows: Rc<RefCell<Vec<adw::ActionRow>>> = Rc::default();
    let known: Rc<RefCell<Vec<chuck_mcp::Known>>> = Rc::default();
    let me: Rc<RefCell<std::rc::Weak<dyn Fn()>>> = Rc::new(RefCell::new(std::rc::Weak::<fn()>::new()));
    let again: Again = {
        let (mcp, list, shown, rows, me) = (mcp.clone(), list.downgrade(), shown.clone(), rows.clone(), me.clone());
        let (known, others) = (known.clone(), others.downgrade());
        Rc::new(move || {
            let (Some(list), Some(others)) = (list.upgrade(), others.upgrade()) else { return };
            let now = mcp.status();
            if *shown.borrow() == now && !rows.borrow().is_empty() {
                return;
            }
            // (the row under the keyboard is under it afterwards, too)
            let at = rows.borrow().iter().position(|r| r.focus_child().is_some() || r.has_focus());
            for r in rows.borrow_mut().drain(..) {
                list.remove(&r);
            }
            let Some(again) = me.borrow().upgrade() else { return };
            let mut made: Vec<adw::ActionRow> = now.iter().map(|s| row(&mcp, s, &again)).collect();
            if made.is_empty() {
                made.push(adw::ActionRow::builder().title("None yet").build());
            }
            made.iter().for_each(|r| list.add(r));
            if let Some(r) = at.and_then(|i| made.get(i)) {
                r.child_focus(gtk::DirectionType::TabForward);
            }
            let k: Vec<chuck_mcp::Known> = known.borrow().iter().filter(|k| !now.iter().any(|s| s.name == k.name)).cloned().collect();
            others.set_visible(!k.is_empty());
            let mut from: Vec<&str> = Vec::new();
            k.iter().for_each(|k| if !from.contains(&k.from) { from.push(k.from) });
            others.set_subtitle(&md::escape(&format!("{} in {}", k.iter().take(6).map(|k| k.name.as_str()).collect::<Vec<_>>().join(", "), from.join(", "))));
            *shown.borrow_mut() = now;
            *rows.borrow_mut() = made;
        })
    };
    *me.borrow_mut() = Rc::downgrade(&again);
    // (looked at while it is to be seen: a server that is starting, or has ended, says so here)
    let ticking = Rc::new(Cell::new(false));
    let (a, m) = (again.clone(), mcp.clone());
    list.connect_map(move |l| {
        if known.borrow().is_empty() {
            let home = glib::home_dir();
            *known.borrow_mut() = chuck_mcp::elsewhere(m.path(), &home, Some(&folder));
            shown.borrow_mut().clear();
            rows.borrow().iter().for_each(|r| l.remove(r));
            rows.borrow_mut().clear();
        }
        m.sync();
        a();
        if ticking.replace(true) {
            return;
        }
        let (l, a, ticking) = (l.downgrade(), a.clone(), ticking.clone());
        glib::timeout_add_local(Duration::from_millis(400), move || {
            if l.upgrade().is_none_or(|l| !l.is_mapped()) {
                ticking.set(false);
                return glib::ControlFlow::Break;
            }
            a();
            glib::ControlFlow::Continue
        });
    });
    let (m, a) = (mcp.clone(), again.clone());
    let f2 = shared.borrow().folder.clone();
    take.connect_clicked(move |b| {
        let have = chuck_mcp::elsewhere(m.path(), &glib::home_dir(), Some(&f2));
        known_sheet(&m, have, b, a.clone());
    });

    // (a key is asked for only where it can go)
    let k2 = key.clone();
    place.connect_changed(move |p| k2.set_visible(p.text().trim().starts_with("http")));
    let put = {
        let (place, key, go, state) = (place.clone(), key.clone(), go.clone(), state.clone());
        move || {
            let said = place.text().trim().to_string();
            if said.is_empty() || !go.is_sensitive() {
                return;
            }
            let say = |t: &str| {
                state.set_title(&md::escape(&capital(t)));
                state.set_subtitle("");
            };
            let mut spec = match chuck_mcp::typed(&said) {
                Ok(s) => s,
                Err(e) => return say(&e),
            };
            let k = key.text().trim().to_string();
            if !k.is_empty() && !spec.url.is_empty() {
                spec.headers.insert("Authorization".into(), if k.contains(' ') { k } else { format!("Bearer {k}") });
            }
            let have = chuck_mcp::all(mcp.path()).unwrap_or_default();
            let base = chuck_mcp::name_of(&spec);
            let name = (1..).map(|n| if n == 1 { base.clone() } else { format!("{base}-{n}") }).find(|n| !have.contains_key(n)).unwrap_or(base);
            if let Err(e) = chuck_mcp::put(mcp.path(), &name, &spec) {
                return say(&e);
            }
            go.set_sensitive(false);
            say(&format!("Trying {name} …"));
            let (m, n) = (mcp.clone(), name.clone());
            let (place, key, go, state, again, m2) = (place.clone(), key.clone(), go.clone(), state.clone(), again.clone(), mcp.clone());
            aside(&go.clone(), move || m.start_one(&n).map(|s| s.tools().len()), move |r| {
                go.set_sensitive(true);
                again();
                let (title, sub) = match &r {
                    Ok(n) => (format!("{name} is in, with {}", match n { 1 => "one tool".to_string(), n => format!("{n} tools") }), "Chuck uses them from the next message on".to_string()),
                    Err(chuck_mcp::Fail::SignIn(_)) => (format!("{name} is in"), "It wants you to sign in once".into()),
                    Err(e) => (format!("{name} is in, but it doesn't work yet"), capital(&e.to_string())),
                };
                state.set_title(&md::escape(&title));
                state.set_subtitle(&md::escape(&sub));
                if !matches!(&r, Err(e) if !matches!(e, chuck_mcp::Fail::SignIn(_))) {
                    place.set_text("");
                    key.set_text("");
                }
                if let (Err(chuck_mcp::Fail::SignIn(_)), true) = (&r, place.is_mapped()) {
                    sign_in(&m2, &name, &place, again);
                }
            });
        }
    };
    let (p2, pl, k2, m) = (put.clone(), place.downgrade(), key.downgrade(), shared.borrow().mcp.clone());
    choose.connect_clicked(move |b| {
        let (p2, pl, k2) = (p2.clone(), pl.clone(), k2.clone());
        choice(&m, b, move |url| if let (Some(p), Some(k)) = (pl.upgrade(), k2.upgrade()) {
            p.set_text(url);
            k.set_text("");
            p2();
        });
    });
    let p2 = put.clone();
    place.connect_entry_activated(move |_| p2());
    let p2 = put.clone();
    key.connect_entry_activated(move |_| p2());
    go.connect_clicked(move |_| put());
    vec![list, add]
}
