//! Around the conversation: the list of them, the devices, the checkpoints,
//! the reminders and daemons.

use super::*;
use chuck_device::{found, Device, Registry};

/// The Recent list: every conversation (search narrows it), this one marked.
pub(super) fn refresh_chats(st: &State, shared: &Shared) {
    let list = &st.ui.chats;
    while let Some(c) = list.first_child() {
        list.remove(&c);
    }
    let q = st.ui.chats_search.text().to_string();
    let here = chat::path_for(&st.folder);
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
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        row.add_css_class("chat-row");
        if l.path == here {
            row.add_css_class("chat-current");
        }
        let open = gtk::Button::new();
        open.add_css_class("flat");
        open.add_css_class("chat-open");
        open.set_hexpand(true);
        let col = gtk::Box::new(gtk::Orientation::Vertical, 1);
        let t = gtk::Label::builder().label(&l.title).xalign(0.0).ellipsize(pango::EllipsizeMode::End)
            .max_width_chars(26).build();
        t.add_css_class("chat-title");
        col.append(&t);
        let place = if l.folder.is_empty() || Path::new(&l.folder) == home { "This computer".to_string() } else {
            Path::new(&l.folder).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| l.folder.clone())
        };
        let meta = format!("{place} · {}{}", chat::ago(l.modified), if l.kind == chat::Kind::Python { " · Python app" } else { "" });
        let m = gtk::Label::builder().label(&meta).xalign(0.0).ellipsize(pango::EllipsizeMode::End).max_width_chars(30).build();
        m.add_css_class("chat-meta");
        col.append(&m);
        open.set_child(Some(&col));
        open.set_tooltip_text(Some(&if l.folder.is_empty() { l.title.clone() } else { format!("{}\n{}", l.title, l.folder) }));
        let (sh, item) = (shared.clone(), l.clone());
        open.connect_clicked(move |_| open_chat(&sh, &item));
        row.append(&open);
        let del = gtk::Button::from_icon_name("chuck-trash-symbolic");
        del.add_css_class("flat");
        del.add_css_class("chat-del");
        del.set_valign(gtk::Align::Center);
        del.set_tooltip_text(Some(if l.kind == chat::Kind::Python { "Delete this Python-app chat" } else { "Delete this conversation" }));
        let (sh, item) = (shared.clone(), l.clone());
        del.connect_clicked(move |_| {
            let Ok(mut st) = sh.try_borrow_mut() else { return };
            let open = chat::path_for(&st.folder) == item.path;
            if st.running.is_some() && open {
                return; // not the one a job is writing to
            }
            if chat::delete(&item).is_ok() && open {
                st.saved = Saved::default();
                st.unsaved = false;
                st.redraw();
                st.panel.reset();
            }
            refresh_chats(&st, &sh);
        });
        row.append(&del);
        list.append(&row);
    }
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
    if st.running.is_some() {
        st.ui.status.set_label("A job is running: stop it before opening another conversation");
        return;
    }
    if l.path == chat::path_for(&st.folder) {
        return; // it's the one that's open
    }
    st.save();
    if !l.folder.is_empty() && !Path::new(&l.folder).is_dir() {
        st.ui.status.set_label(&format!("{} no longer exists", l.folder));
        return;
    }
    match chat::reopen(l) {
        Ok(folder) => st.open_folder(folder, shared),
        Err(e) => st.ui.status.set_label(&format!("Couldn't open that conversation: {e}")),
    }
    st.set_running(false);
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
    let r = chuck_store::Shadow::new(&folder, &chuck_store::checkpoint::default_store()).and_then(|s| s.restore(sha));
    let text = match r {
        Ok((undo, changed)) => format!("{} is back to checkpoint `{}`: {} file(s) put back. This rewind is itself a \
            checkpoint (`{}`), so it can be undone from the list.", folder.display(), &sha[..10.min(sha.len())], changed.len(),
            &undo[..10.min(undo.len())]),
        Err(e) => format!("Couldn't rewind: {e}"),
    };
    st.add(Entry::Card { kind: "REWOUND".into(), class: "ask-card".into(), text });
    st.save();
    refresh_checkpoints(&st, shared);
    refresh_chats(&st, shared);
}

/// The daemons and the inbox, in the panel.
pub(super) fn refresh_daemons(st: &State, shared: &Shared) {
    let (w1, w2, w3) = (Rc::downgrade(shared), Rc::downgrade(shared), Rc::downgrade(shared));
    let on_toggle: Rc<dyn Fn(i64)> = Rc::new(move |id| {
        let Some(sh) = w1.upgrade() else { return };
        let sh2 = sh.clone();
        glib::idle_add_local_once(move || {
            let mut st = sh2.borrow_mut();
            if let Some(d) = st.daemons.get_mut(id) {
                let on = !d.enabled();
                d.set("enabled", on.into());
                if on {
                    // resuming doesn't fire it at once for the time it was paused
                    d.set("last_run", chuck_daemon::now().into());
                }
            }
            st.daemons.save();
            refresh_daemons(&st, &sh2);
        });
    });
    let on_remove: Rc<dyn Fn(i64)> = Rc::new(move |id| {
        let Some(sh) = w2.upgrade() else { return };
        let sh2 = sh.clone();
        glib::idle_add_local_once(move || {
            let mut st = sh2.borrow_mut();
            if let Some((stop, _, _)) = st.daemon_live.get(&id) {
                stop.store(true, Ordering::SeqCst);
            }
            st.daemons.remove(id);
            refresh_daemons(&st, &sh2);
        });
    });
    let on_read: Rc<dyn Fn()> = Rc::new(move || {
        let Some(sh) = w3.upgrade() else { return };
        let sh2 = sh.clone();
        glib::idle_add_local_once(move || {
            let mut st = sh2.borrow_mut();
            st.inbox.mark_read();
            refresh_daemons(&st, &sh2);
        });
    });
    let w4 = Rc::downgrade(shared);
    let on_forget: Rc<dyn Fn(serde_json::Value)> = Rc::new(move |id| {
        let Some(sh) = w4.upgrade() else { return };
        let sh2 = sh.clone();
        glib::idle_add_local_once(move || {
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
    let s = Settings::load();
    if st.daemon_check.is_some() || s.map.get("daemons_paused").and_then(|v| v.as_bool()) == Some(true) {
        return;
    }
    let spend = chuck_store::Spend::at(&chuck_store::Spend::default_path());
    // over a spending limit: only reminders (they cost nothing)
    let broke = spend.over(s.num("budget_day_usd", 0.0, 0.0, 1e5), s.num("budget_month_usd", 0.0, 0.0, 1e6)).is_some();
    let specs: Vec<(i64, serde_json::Value, serde_json::Value, f64)> = st.daemons.items.iter()
        .filter(|d| d.enabled() && !st.daemon_live.contains_key(&d.id()) && (!broke || d.kind() == "remind"))
        .map(|d| (d.id(), d.when().clone(), d.state().clone(), d.last_run())).collect();
    if specs.is_empty() {
        return;
    }
    let (tx, rx) = channel();
    st.daemon_check = Some(rx);
    std::thread::Builder::new().name("daemon-check".into()).spawn(move || {
        let now = chuck_daemon::now();
        let probe = chuck_daemon::probe::SystemProbe;
        let out = specs.into_iter().map(|(id, when, state, last)| {
            let (due, why, st) = chuck_daemon::check(&when, &state, last, now, &probe);
            (id, due, why, st)
        }).collect();
        let _ = tx.send(out);
    }).ok();
}

/// Twice a second: trigger results in, reports in.
pub(super) fn daemon_poll(st: &mut State, shared: &Shared) {
    let mut changed = false;
    if let Some(results) = st.daemon_check.as_ref().and_then(|rx| rx.try_recv().ok()) {
        st.daemon_check = None;
        let now = chuck_daemon::now();
        let mut due = Vec::new();
        for (id, fire, why, state) in results {
            let Some(d) = st.daemons.get_mut(id) else { continue };
            if !d.enabled() {
                continue;
            }
            if d.state() != &state {
                d.set("state", state);
                changed = true;
            }
            if fire {
                due.push((id, why));
            }
        }
        for (id, why) in due {
            wake(st, id, &why, now);
            changed = true;
        }
        if changed {
            st.daemons.save();
        }
    }
    let arrived: Vec<(i64, chuck_runtime::daemon::DaemonReport)> = st.daemon_live.iter()
        .filter_map(|(id, (_, rx, _))| rx.try_recv().ok().map(|r| (*id, r))).collect();
    let done: Vec<i64> = arrived.into_iter()
        .map(|(id, r)| {
            let why = st.daemon_live.get(&id).map(|x| x.2.clone()).unwrap_or_default();
            let name = st.daemons.get(id).map(|d| d.name().to_string()).unwrap_or_else(|| format!("daemon {id}"));
            let mut extra = serde_json::Map::new();
            extra.insert("daemon_id".into(), id.into());
            extra.insert("status".into(), r.status.into());
            extra.insert("tokens".into(), r.tokens.into());
            extra.insert("usd".into(), r.usd.into());
            let quiet = r.status == 0 && chuck_daemon::quiet(&r.report);
            st.inbox.add(&name, &why, &r.report, extra);
            if quiet {
                // nothing wrong: filed, not announced
                if let Some(last) = st.inbox.items.last_mut() {
                    last.insert("unread".into(), false.into());
                }
                st.inbox.save();
            } else {
                let head = r.report.trim().lines().next().unwrap_or("(no report)").chars().take(160).collect::<String>();
                notify(st, &format!("chuck-daemon-{id}"), &format!("Chuck daemon: {name}"), &head);
            }
            id
        }).collect();
    for id in &done {
        st.daemon_live.remove(id);
    }
    if changed || !done.is_empty() {
        refresh_daemons(st, shared);
    }
}

/// A daemon fired: a reminder tells you; a daemon wakes an agent that looks
/// and reports (as its own kernel process, with its own quota).
pub(super) fn wake(st: &mut State, id: i64, why: &str, now: f64) {
    let Some(d) = st.daemons.get_mut(id) else { return };
    d.set("last_run", now.into());
    let runs = d.runs() + 1;
    d.set("runs", runs.into());
    let d = d.clone();
    if d.kind() == "remind" {
        let text = d.brief().trim().to_string();
        let mut extra = serde_json::Map::new();
        extra.insert("daemon_id".into(), id.into());
        extra.insert("status".into(), 0.into());
        st.inbox.add("reminder", &chuck_daemon::describe(d.when()), &text, extra);
        st.add(Entry::Card { kind: "⏰ REMINDER".into(), class: "ask-card".into(), text: text.clone() });
        speak(st, &format!("Reminder: {text}"));
        st.save();
        notify(st, &format!("chuck-remind-{id}"), "Reminder", &text);
        if d.when().get("at").is_some() {
            st.daemons.remove(id); // a one-time reminder is done
        }
        return;
    }
    let folder = PathBuf::from(d.folder());
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("/"));
    let root = if folder.is_dir() { folder } else { home };
    let settings = Settings::load();
    let made = match &st.opts.model {
        Some(m) => Ok((m.clone(), chuck_runtime::RuntimeConfig { web: st.opts.web.clone(), ..Default::default() })),
        None => setup::from_settings(&settings, &root, None).map(|s| (s.model, s.cfg)),
    };
    let (model, cfg) = match made {
        Ok(x) => x,
        Err(e) => {
            let mut extra = serde_json::Map::new();
            extra.insert("daemon_id".into(), id.into());
            extra.insert("status".into(), 1.into());
            st.inbox.add(d.name(), why, &format!("(couldn't start: {e})"), extra);
            return;
        }
    };
    let stop = Arc::new(AtomicBool::new(false));
    let (tx, rx) = channel();
    let run = chuck_runtime::daemon::DaemonRun {
        name: d.name().to_string(), brief: d.brief().to_string(), why: why.to_string(),
        detail: chuck_daemon::detail(d.when(), d.state()), folder: root, tokens: d.quota(),
        minutes: settings.num("daemon_minutes", 15.0, 1.0, 240.0) as u64,
        steps: settings.num("daemon_steps", 20.0, 3.0, 100.0) as usize, stop: stop.clone(),
    };
    std::thread::Builder::new().name(format!("daemon-{id}")).spawn(move || {
        let rt = Runtime::new(model, cfg, Events::none());
        let _ = tx.send(rt.daemon(run));
    }).ok();
    st.daemon_live.insert(id, (stop, rx, why.to_string()));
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
    st.checks.retain(|(name, rx)| match rx.try_recv() {
        Ok(r) => {
            done.push((name.clone(), r));
            false
        }
        Err(std::sync::mpsc::TryRecvError::Empty) => true,
        Err(_) => false,
    });
    let any = !done.is_empty();
    for (name, r) in done {
        match r {
            Ok(report) => {
                st.health.insert(name, report.clone());
                st.add(Entry::Health { report });
            }
            Err(e) => st.add(Entry::Card { kind: format!("COULDN'T CHECK {}", name.to_uppercase()), class: "gap-card".into(), text: e }),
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
        let what = if d.name == chuck_device::THIS { "not checked yet".to_string() } else {
            format!("{} · {}", if d.about.is_empty() { d.os.label().to_string() } else { d.about.clone() }, d.via()) };
        let last = st.health.get(&d.name).map(|r| (r.count(chuck_device::health::Level::Bad) == 0,
                                                   format!("{} ({})", r.verdict(), r.when)));
        (d.name.clone(), what, last)
    }).collect();
    let checking: Vec<String> = st.checks.iter().map(|c| c.0.clone()).collect();
    let (w1, w2) = (Rc::downgrade(shared), Rc::downgrade(shared));
    st.panel.set_devices(&rows, &st.device_notes, &checking,
        Rc::new(move |n| if let Some(sh) = w1.upgrade() {
            glib::idle_add_local_once(move || check_device(&mut sh.borrow_mut(), &sh, &n));
        }),
        Rc::new(move || if let Some(sh) = w2.upgrade() {
            glib::idle_add_local_once(move || settings_dialog(&sh, "devices"));
        }));
}

/// Check a device's health: plain code, no model, nothing changed.
pub(super) fn check_device(st: &mut State, shared: &Shared, name: &str) {
    let name = if name.trim().is_empty() { chuck_device::THIS } else { name.trim() };
    let found = st.devices.iter().find(|d| d.name == name).cloned().or_else(|| Registry::load().find(name));
    let Some(dev) = found else {
        let have: Vec<String> = st.devices.iter().map(|d| d.name.clone()).collect();
        st.add(Entry::Card { kind: "NO SUCH DEVICE".into(), class: "gap-card".into(), text: format!("No device is called {name}. There is: {}.\n\n\
            Connect another one in Settings › Devices.", have.join(", ")) });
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
    st.act(format!("<span foreground=\"#A78BFA\">checking {}: it changes nothing…</span>",
                   if dev.name == chuck_device::THIS { "this computer".into() } else { md::escape(&dev.name) }));
    st.checks.push((dev.name, rx));
    refresh_devices(st, shared);
}
