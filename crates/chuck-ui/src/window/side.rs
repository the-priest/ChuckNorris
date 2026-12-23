//! Around the conversation: the list of them, the devices, the checkpoints,
//! the reminders and daemons.

use super::*;
use chuck_device::{found, Device, Registry};

/// The Recent list: every conversation (search narrows it), this one marked.
pub(super) fn refresh_chats(st: &State, shared: &Shared) {
    if st.behind {
        return; // (the next tick draws what changed)
    }
    let marks = st.marks();
    let wants = marks.iter().any(|(f, m)| *f != st.file && *m != Mark::Works);
    if wants { st.ui.chats_btn.add_css_class("wants-you") } else { st.ui.chats_btn.remove_css_class("wants-you") }
    let list = &st.ui.chats;
    while let Some(c) = list.first_child() {
        list.remove(&c);
    }
    let q = st.ui.chats_search.text().to_string();
    let here = st.file.clone();
    let home = chuck_sandbox::jail::home();
    let all = chat::list(400);
    let mut shown = 0;
    let mut heading = "";
    for l in all.iter().filter(|l| l.matches(&q)).take(120) {
        shown += 1;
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
        let mark = marks.iter().find(|(f, _)| *f == l.path).map(|(_, m)| *m);
        if let Some(m) = mark {
            let dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            dot.set_valign(gtk::Align::Center);
            dot.add_css_class("chat-dot");
            dot.add_css_class(match m { Mark::Works => "dot-works", Mark::Asks => "dot-asks", Mark::New => "dot-new" });
            dot.set_tooltip_text(Some(match m { Mark::Works => "Chuck is at work here", Mark::Asks => "Chuck waits for your answer here",
                                                Mark::New => "This is finished" }));
            col.append(&dot);
        }
        let t = gtk::Label::builder().label(&*crate::shown(&l.title)).xalign(0.0).ellipsize(pango::EllipsizeMode::End).hexpand(true).build();
        t.add_css_class("chat-title");
        col.append(&t);
        let place = if l.folder.is_empty() || Path::new(&l.folder) == home { "This computer".to_string() } else {
            Path::new(&l.folder).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| l.folder.clone())
        };
        if mark == Some(Mark::Asks) {
            let m = label("needs you", &["chat-asks"]);
            m.set_wrap(false);
            col.append(&m);
        }
        // (where it was only says something when it was a project)
        if place != "This computer" && mark != Some(Mark::Asks) {
            let m = gtk::Image::from_icon_name("chuck-folder-symbolic");
            m.add_css_class("chat-meta");
            m.set_tooltip_text(Some(&crate::shown(&place)));
            col.append(&m);
        }
        open.set_child(Some(&col));
        open.set_tooltip_text(Some(&crate::shown(&format!("{}\n{} · {}{}", l.title, if l.folder.is_empty() { &place } else { &l.folder }, chat::ago(l.modified),
                                                           if l.kind == chat::Kind::Python { " · from the Python app" } else { "" }))));
        let (sh, item) = (shared.clone(), l.clone());
        open.connect_clicked(move |_| open_chat(&sh, &item));
        row.set_child(Some(&open));
        let works = matches!(mark, Some(Mark::Works | Mark::Asks));
        let del = gtk::Button::from_icon_name(if works { "chuck-stop-symbolic" } else { "chuck-trash-symbolic" });
        del.add_css_class("flat");
        del.add_css_class("chat-del");
        del.set_valign(gtk::Align::Center);
        del.set_halign(gtk::Align::End);
        del.set_tooltip_text(Some(if works { "Stop the job in this conversation" } else if l.kind == chat::Kind::Python { "Delete this Python-app chat" }
                                  else { "Delete this conversation" }));
        let (sh, item) = (shared.clone(), l.clone());
        del.connect_clicked(move |_| {
            let Ok(mut st) = sh.try_borrow_mut() else { return };
            if works {
                st.stop_in(&item.path);
                return;
            }
            let open = st.file == item.path;
            if chat::delete(&item).is_ok() {
                st.programs.remove(&item.path); // (what it left running ends with it)
                st.away.retain(|t| t.file != item.path || t.running.is_some());
                if open {
                    st.saved = Saved::fresh();
                    st.unsaved = false;
                    st.redraw();
                    st.panel.reset();
                }
            }
            refresh_chats(&st, &sh);
        });
        row.add_overlay(&del);
        list.append(&row);
    }
    *st.marked.borrow_mut() = marks;
    if shown == 0 {
        let e = label(if q.trim().is_empty() { "No conversations yet." } else { "Nothing matches." }, &["panel-dim"]);
        e.set_margin_start(8);
        e.set_margin_top(6);
        list.append(&e);
    }
}

/// Open a conversation from the list, where it was.
pub(super) fn open_chat(shared: &Shared, l: &chat::Listed) {
    let Ok(mut st) = shared.try_borrow_mut() else { return };
    if l.path == st.file {
        return; // it's the one that's open
    }
    st.save();
    if !l.folder.is_empty() && !Path::new(&l.folder).is_dir() {
        st.ui.status.set_label(&format!("{} no longer exists", l.folder));
        return;
    }
    match chat::reopen(l) {
        Ok((folder, was)) => {
            let at = chat::path_for(&folder);
            if l.path != at {
                st.moved(&at, was);
                st.moved(&l.path, Some(at));
            }
            st.open_folder(folder, shared);
        }
        Err(e) => st.ui.status.set_label(&format!("Couldn't open that conversation: {e}")),
    }
}

/// The checkpoints of the project worked in (the whole computer has none).
pub(super) fn refresh_checkpoints(st: &State, shared: &Shared) {
    let points = st.project().and_then(|f| chuck_store::Shadow::new(&f, &chuck_store::checkpoint::default_store()).ok())
        .map(|sh| sh.points(15)).unwrap_or_default();
    let sh = shared.clone();
    st.panel.set_checkpoints(&points, st.running.is_some(), Rc::new(move |sha: String| rewind(&sh, &sha)));
}

pub(super) fn rewind(shared: &Shared, sha: &str) {
    let mut st = shared.borrow_mut();
    if st.running.is_some() {
        return;
    }
    let Some(folder) = st.project() else { return };
    if st.away.iter().any(|t| t.running.is_some() && (t.folder == folder || t.saved.progress.work.as_deref() == folder.to_str())) {
        st.add(Entry::Card { kind: "Not now".into(), class: "gap-card".into(), text: "Another conversation is working in this folder: putting \
            files back would take its changes with it. Stop it first, or wait until it's done.".into(), opens: vec![] });
        return;
    }
    let r = chuck_store::Shadow::new(&folder, &chuck_store::checkpoint::default_store()).and_then(|s| s.restore(sha));
    let (kind, class, text) = match r {
        Ok((_, changed)) if changed.is_empty() => ("Nothing to put back", "info-card", format!("`{}` is already as it was then.", tilde(&folder))),
        Ok((_, changed)) => {
            let mut names: Vec<String> = changed.iter().take(8).map(|f| format!("- `{f}`")).collect();
            if changed.len() > 8 {
                names.push(format!("- and {} more", changed.len() - 8));
            }
            ("Put back", "info-card", format!("{} in `{}`:\n\n{}\n\nWant it back after all? The newest point under **Go back to**, on the right, has \
                everything as it was a moment ago.", if changed.len() == 1 { "One file".to_string() } else { format!("{} files", changed.len()) },
                tilde(&folder), names.join("\n")))
        }
        Err(e) => ("Couldn't put it back", "gap-card", e.to_string()),
    };
    st.add(Entry::Card { kind: kind.into(), class: class.into(), text, opens: vec![] });
    st.save();
    refresh_checkpoints(&st, shared);
    refresh_chats(&st, shared);
}

/// What jobs left running, in the panel: this conversation's first.
pub(super) fn refresh_programs(st: &State, shared: &Shared) {
    let mut rows: Vec<crate::panel::Left> = st.programs.iter().flat_map(|(talk, all)| {
        all.running().into_iter().map(|(name, p)| crate::panel::Left { talk: talk.clone(), name, cmd: p.cmd.clone(), address: p.address(), here: *talk == st.file })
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
    let (w1, w2, w3) = (Rc::downgrade(shared), Rc::downgrade(shared), Rc::downgrade(shared));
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
    st.panel.set_inbox(&st.inbox.items, on_read);
    // seen from the button when the panel is closed
    let new = st.inbox.unread();
    if new > 0 { st.ui.side_btn.add_css_class("has-news") } else { st.ui.side_btn.remove_css_class("has-news") }
    st.ui.side_btn.set_tooltip_text(Some(&if new > 0 { format!("Side panel: {new} new in the inbox") } else { "Side panel".to_string() }));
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

pub(super) fn refresh_devices(st: &State, shared: &Shared) {
    let rows: Vec<_> = st.devices.iter().map(|d| {
        let what = if d.name == chuck_device::THIS { "Not checked yet".to_string() } else {
            format!("{} · {}", if d.about.is_empty() { d.os.label().to_string() } else { d.about.clone() }, d.via()) };
        let last = st.health.get(&d.name).map(|r| (r.count(chuck_device::health::Level::Bad) == 0,
                                                   format!("{} Checked {}.", r.verdict(), crate::when(&r.when))));
        (d.name.clone(), what, last)
    }).collect();
    let checking: Vec<String> = st.checks.iter().map(|c| c.0.clone()).collect();
    use chuck_device::health::Level;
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
    st.say("step", format!("Checking {}. This changes nothing.", if dev.name == chuck_device::THIS { "this computer" } else { &dev.name }));
    st.checks.push((dev.name, st.saved.id.clone(), rx));
    refresh_devices(st, shared);
}
