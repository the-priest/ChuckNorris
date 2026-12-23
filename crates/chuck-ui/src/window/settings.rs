//! Settings, a page for each thing: the AI, jobs, devices, the web, the
//! voice, more tools.

use chuck_runtime::setup::Thinking;
use super::*;
use chuck_device::{as_name, kit, reach, Registry, Trust, HOW};
use chuck_model::PROVIDERS;
use chuck_runtime::account;

fn page(title: &str, name: &str, icon: &str) -> adw::PreferencesPage {
    adw::PreferencesPage::builder().title(title).name(name).icon_name(format!("chuck-{icon}-symbolic")).build()
}

fn side_button(text: &str) -> gtk::Button {
    let b = gtk::Button::with_label(text);
    b.add_css_class("pill-sm");
    b.set_valign(gtk::Align::Center);
    b
}

/// Puts a page's values into the settings when the dialog closes.
type Save = Box<dyn Fn(&mut Settings)>;
/// Fills the list of models: the one chosen, and those there are.
type Fill = Rc<dyn Fn(&str, &[String])>;

/// The AI page. Returns what to do with it when Settings closes.
fn ai_page(shared: &Shared, s: &Settings) -> (adw::PreferencesPage, Save) {
    let page = page("AI", "ai", "spark");
    let service = adw::PreferencesGroup::builder().title("Who thinks")
        .description("Your own account with one of these, or a model on this computer. What Chuck reads for a job goes to the \
            service that does the thinking, and nowhere else.").build();
    let names: Vec<&str> = PROVIDERS.iter().map(|p| p.name).collect();
    let which = adw::ComboRow::builder().title("Service").model(&gtk::StringList::new(&names)).build();
    which.set_subtitle_lines(2);
    let key = adw::PasswordEntryRow::builder().title("API key").build();
    let base = adw::EntryRow::builder().title("Address (empty: the usual one)").build();
    let state = adw::ActionRow::builder().title("Connection").build();
    state.set_subtitle_lines(4);
    let test = side_button("Connect");
    state.add_suffix(&test);
    for r in [which.upcast_ref::<gtk::Widget>(), key.upcast_ref(), base.upcast_ref(), state.upcast_ref()] {
        service.add(r);
    }
    page.add(&service);

    // what is typed is kept per service while you look around, and saved when Settings closes
    let edited: Rc<RefCell<Settings>> = Rc::new(RefCell::new(s.clone()));
    let filling = Rc::new(Cell::new(false));
    let show: Rc<dyn Fn()> = {
        let (which, key, base, state, edited, filling) = (which.clone(), key.clone(), base.clone(), state.clone(), edited.clone(), filling.clone());
        Rc::new(move || {
            let p = &PROVIDERS[which.selected() as usize];
            filling.set(true);
            let e = edited.borrow();
            key.set_text(&account::get(&e, p.id, "key").unwrap_or_default());
            base.set_text(&account::get(&e, p.id, "base").unwrap_or_default());
            filling.set(false);
            key.set_visible(p.needs_key() || p.id == "custom");
            base.set_visible(!p.needs_key());
            which.set_subtitle(&md::escape(&capital(p.about)));
            state.set_subtitle(&match account::account_of(&e, p) {
                Ok(a) => md::escape(&a.from_env.map_or("Press Connect to try it".to_string(), |v| format!("The key is from {v}. Press Connect to try it"))),
                Err(_) if p.needs_key() => format!("Make a key at {}", md::escape(p.keys)),
                Err(err) => md::escape(&err),
            });
        })
    };
    let chosen = account::chosen(s).and_then(|p| PROVIDERS.iter().position(|x| x.id == p.id)).unwrap_or(0);
    which.set_selected(chosen as u32);
    show();
    let sh2 = show.clone();
    which.connect_selected_notify(move |_| sh2());
    let (w2, e2, f2) = (which.clone(), edited.clone(), filling.clone());
    key.connect_changed(move |k| if !f2.get() { account::put(&mut e2.borrow_mut(), PROVIDERS[w2.selected() as usize].id, "key", &k.text()) });
    let (w2, e2, f2) = (which.clone(), edited.clone(), filling.clone());
    base.connect_changed(move |k| if !f2.get() { account::put(&mut e2.borrow_mut(), PROVIDERS[w2.selected() as usize].id, "base", &k.text()) });

    let model_group = adw::PreferencesGroup::builder().title("Model").build();
    let model = adw::ComboRow::builder().title("Does the work").enable_search(true).build();
    model.set_expression(Some(gtk::PropertyExpression::new(gtk::StringObject::static_type(), gtk::Expression::NONE, "string")));
    let known: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(Vec::new()));
    let fill: Fill = {
        let (model, known, edited, which) = (model.clone(), known.clone(), edited.clone(), which.clone());
        Rc::new(move |best: &str, live: &[String]| {
            let picked = account::get(&edited.borrow(), PROVIDERS[which.selected() as usize].id, "model").unwrap_or_default();
            let mut l = vec![String::new()];
            if !picked.is_empty() && !live.contains(&picked) {
                l.push(picked.clone());
            }
            l.extend(live.iter().cloned());
            let shown: Vec<String> = l.iter().map(|m| if !m.is_empty() { m.clone() } else if best.is_empty() { "Chuck chooses the best".into() }
                                                  else { format!("Chuck chooses ({})", short(best)) }).collect();
            model.set_model(Some(&gtk::StringList::new(&shown.iter().map(String::as_str).collect::<Vec<_>>())));
            model.set_selected(l.iter().position(|m| *m == picked).unwrap_or(0) as u32);
            *known.borrow_mut() = l;
        })
    };
    match shared.borrow().ai.clone() {
        Some(Ok(ai)) => {
            state.set_subtitle(&md::escape(&format!("Connected · {} models", ai.models.len())));
            fill(&ai.model, &ai.models);
        }
        _ => fill("", &[]),
    }
    model_group.add(&model);
    let levels = [("When it helps", Thinking::Smart), ("Never", Thinking::Off), ("Every job, briefly", Thinking::Always(2048)),
                  ("Every job", Thinking::Always(8192)), ("Every job, deeply", Thinking::Always(32768))];
    let names: Vec<&str> = levels.iter().map(|(n, _)| *n).collect();
    let rz = adw::ComboRow::builder().title("Thinks before working")
        .subtitle("When it helps: plans real work, and quick things stay quick").model(&gtk::StringList::new(&names)).build();
    let cur = chuck_runtime::setup::thinking(s);
    let at = levels.iter().position(|(_, l)| match (l, cur) {
        (Thinking::Always(l), Thinking::Always(c)) => *l >= c,
        (l, c) => *l == c,
    });
    rz.set_selected(at.unwrap_or(0) as u32);
    model_group.add(&rz);
    let stuck = adw::SwitchRow::builder().title("Think when something goes wrong")
        .subtitle("A failed step is thought through before the next one, even with thinking off")
        .active(s.map.get("think_when_stuck").and_then(|v| v.as_bool()) != Some(false)).build();
    model_group.add(&stuck);
    let facts = adw::SwitchRow::builder().title("Check answers before you see them")
        .subtitle("What it researched is held against the pages it read; dead links, made-up numbers and work nobody did go back to the AI")
        .active(s.map.get("check_facts").and_then(|v| v.as_bool()) != Some(false)).build();
    model_group.add(&facts);
    let cause = adw::SwitchRow::builder().title("Find the cause before fixing")
        .subtitle("When two changes didn't help, the next one waits until the AI has looked up why")
        .active(s.map.get("find_cause").and_then(|v| v.as_bool()) != Some(false)).build();
    model_group.add(&cause);
    page.add(&model_group);

    let fine = adw::PreferencesGroup::builder().title("Fine tuning").build();
    let more = adw::ExpanderRow::builder().title("For the curious").subtitle("Good as they are for DeepSeek V4.1 on SiliconFlow").build();
    let think = adw::SpinRow::with_range(0.0, 1800.0, 10.0);
    think.set_title("Longest one thought may take (seconds)");
    think.set_value(s.num("max_think_seconds", 90.0, 0.0, 1800.0));
    let stall = adw::SpinRow::with_range(0.0, 1800.0, 10.0);
    stall.set_title("Give up on a silent connection after (seconds)");
    stall.set_subtitle("0: what suits the service");
    stall.set_value(s.num("stall_seconds", 0.0, 0.0, 1800.0));
    let native = adw::SwitchRow::builder().title("Tool calls as API functions")
        .subtitle("Off: Chuck writes them as text, so a file goes out as itself. Faster, and what works best on SiliconFlow")
        .active(s.map.get("native_tools").and_then(|v| v.as_bool()) == Some(true)).build();
    more.add_row(&think);
    more.add_row(&stall);
    more.add_row(&native);
    fine.add(&more);
    page.add(&fine);

    {
        let (which, state, edited, fill, sh) = (which.clone(), state.clone(), edited.clone(), fill.clone(), shared.clone());
        test.connect_clicked(move |b| {
            let p = &PROVIDERS[which.selected() as usize];
            let (k, a) = {
                let e = edited.borrow();
                (account::get(&e, p.id, "key").unwrap_or_default(), account::get(&e, p.id, "base").unwrap_or_default())
            };
            b.set_sensitive(false);
            state.set_subtitle(&format!("Asking {}…", md::escape(p.name)));
            let (b, state, fill, sh) = (b.clone(), state.clone(), fill.clone(), sh.clone());
            try_service(p, k, a, move |r| {
                b.set_sensitive(true);
                match r {
                    Err(e) => state.set_subtitle(&md::escape(&e)),
                    Ok(m) => {
                        state.set_subtitle(&md::escape(&format!("Connected. Chuck will think with {m}")));
                        let mut st = sh.borrow_mut();
                        load_models(&mut st);
                        drop(st);
                        // the list for the box above, once it's here
                        let (sh, fill) = (sh.clone(), fill.clone());
                        glib::timeout_add_local(Duration::from_millis(200), move || {
                            let ai = sh.borrow().ai.clone();
                            match ai {
                                None => glib::ControlFlow::Continue,
                                Some(Ok(ai)) => {
                                    fill(&ai.model, &ai.models);
                                    glib::ControlFlow::Break
                                }
                                Some(Err(_)) => glib::ControlFlow::Break,
                            }
                        });
                    }
                }
            });
        });
    }
    let apply = move |s: &mut Settings| {
        let e = edited.borrow();
        for p in PROVIDERS {
            for f in ["key", "base"] {
                account::put(s, p.id, f, &account::get(&e, p.id, f).unwrap_or_default());
            }
        }
        let p = &PROVIDERS[which.selected() as usize];
        // looking at a service without a key for it isn't choosing it
        if which.selected() as usize != chosen && account::account_of(s, p).is_ok() {
            s.set("provider", p.id.into());
        }
        if account::chosen(s).is_some_and(|c| c.id == p.id) {
            if let Some(m) = known.borrow().get(model.selected() as usize) {
                account::put(s, p.id, "model", m);
            }
        }
        chuck_runtime::setup::set_thinking(s, levels[rz.selected() as usize].1);
        s.set("think_when_stuck", stuck.is_active().into());
        s.set("check_facts", facts.is_active().into());
        s.set("find_cause", cause.is_active().into());
        s.set("max_think_seconds", (think.value() as i64).into());
        if stall.value() > 0.0 {
            s.set("stall_seconds", (stall.value().max(20.0) as i64).into());
        } else {
            s.map.remove("stall_seconds");
        }
        s.set("native_tools", native.is_active().into());
    };
    (page, Box::new(apply))
}

/// What a job may do and spend.
fn jobs_page(shared: &Shared, s: &Settings) -> (adw::PreferencesPage, Save) {
    let page = page("Jobs", "jobs", "shield");
    let (folder, whole) = { let st = shared.borrow(); (st.folder.clone(), st.whole()) };
    let may = adw::PreferencesGroup::builder().title("Without asking, Chuck may")
        .description("Full access works without asking, except before what nothing could bring back. No limits asks nothing at all: a mistake can wipe a disk.").build();
    let combo = |title: &str, sub: &str, now: chuck_sandbox::Access| {
        let list: Vec<&(chuck_sandbox::Access, &str, &str)> = ACCESS.iter()
            .filter(|a| a.0 == now || !matches!(a.0, chuck_sandbox::Access::Sandbox | chuck_sandbox::Access::SandboxNet)
                || (title != "Everywhere" && chuck_sandbox::bwrap().is_some())).collect();
        let c = adw::ComboRow::builder().title(title).subtitle(md::escape(sub))
            .model(&gtk::StringList::new(&list.iter().map(|a| a.1).collect::<Vec<_>>())).build();
        c.set_selected(list.iter().position(|a| a.0 == now).unwrap_or(0) as u32);
        (c, list.into_iter().map(|a| a.0).collect::<Vec<_>>())
    };
    let everywhere = s.str("access").map_or(chuck_sandbox::Access::DEFAULT, chuck_sandbox::Access::parse);
    let (all, all_list) = combo("Everywhere", "This computer, and every project without its own setting", everywhere);
    may.add(&all);
    let (own, own_list) = combo("In this project", &tilde(&folder), setup::access_of(s, &folder));
    own.set_visible(!whole);
    may.add(&own);
    let mail = adw::SwitchRow::builder().title("Read my mail and calendar")
        .subtitle("Off: it asks in each job. On: scheduled jobs can too. It only reads; a reply opens as a draft that you send")
        .active(s.map.get(chuck_runtime::mail::SETTING).and_then(|v| v.as_bool()) == Some(true)).build();
    may.add(&mail);
    page.add(&may);

    let on = adw::PreferencesGroup::builder().title("Until it's done").build();
    let persist = adw::SwitchRow::builder().title("Don't give up")
        .subtitle("Stuck, it starts over from what it knows and tries another way, instead of stopping to tell you")
        .active(s.map.get("keep_going").and_then(|v| v.as_bool()) != Some(false)).build();
    on.add(&persist);
    let auto = adw::SwitchRow::builder().title("Go on when a job's budget runs out")
        .subtitle("With another one, as often as it takes. Needs a daily limit, which it never passes")
        .active(s.map.get("fleet_auto_continue").and_then(|v| v.as_bool()) == Some(true)).build();
    on.add(&auto);
    let always = adw::SwitchRow::builder().title("Keep working in the background")
        .subtitle("Reminders, watchers and scheduled jobs run from login on, with the window closed")
        .active(chuck_daemon::always::is_on()).build();
    always.connect_active_notify(|r| {
        // (systemd can take a second: not on the window's own thread)
        let (tx, rx) = channel();
        let on = r.is_active();
        std::thread::spawn(move || { let _ = tx.send(if on { chuck_daemon::always::on().map(|_| ()) } else { chuck_daemon::always::off() }); });
        let r = r.clone();
        glib::timeout_add_local(Duration::from_millis(100), move || match rx.try_recv() {
            Ok(Ok(())) => glib::ControlFlow::Break,
            Ok(Err(e)) => {
                r.set_subtitle(&md::escape(&format!("That didn't work: {e}")));
                glib::ControlFlow::Break
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
            Err(_) => glib::ControlFlow::Break,
        });
    });
    on.add(&always);
    let cmd_min = adw::SpinRow::with_range(1.0, 1440.0, 5.0);
    cmd_min.set_title("Longest one command may run (minutes)");
    cmd_min.set_value((s.num("command_timeout", 1800.0, 30.0, 86_400.0) / 60.0).round());
    on.add(&cmd_min);
    page.add(&on);

    let budget = adw::PreferencesGroup::builder().title("Spending").description("0 means no limit. Only you can raise them.").build();
    let cap = adw::SpinRow::with_range(0.05, 1000.0, 0.25);
    cap.set_title("One job ($)");
    cap.set_digits(2);
    cap.set_value(s.num("fleet_job_usd", 2.0, 0.01, 1000.0));
    let day = adw::SpinRow::with_range(0.0, 10_000.0, 0.5);
    day.set_title("A day ($)");
    day.set_digits(2);
    day.set_value(s.num("budget_day_usd", 0.0, 0.0, 100_000.0));
    let month = adw::SpinRow::with_range(0.0, 100_000.0, 5.0);
    month.set_title("A month ($)");
    month.set_digits(2);
    month.set_value(s.num("budget_month_usd", 0.0, 0.0, 1_000_000.0));
    for r in [&cap, &day, &month] {
        budget.add(r);
    }
    page.add(&budget);
    let apply = move |s: &mut Settings| {
        setup::set_access(s, None, all_list[all.selected() as usize]);
        if !whole {
            setup::set_access(s, Some(&folder), own_list[own.selected() as usize]);
        }
        s.set(chuck_runtime::mail::SETTING, mail.is_active().into());
        s.set("keep_going", persist.is_active().into());
        s.set("fleet_auto_continue", auto.is_active().into());
        s.set("command_timeout", ((cmd_min.value() * 60.0) as i64).into());
        s.set("fleet_job_usd", cap.value().into());
        s.set("budget_day_usd", day.value().into());
        s.set("budget_month_usd", month.value().into());
    };
    (page, Box::new(apply))
}

/// Phones and other computers: what's connected, and how to connect more.
fn devices_page(shared: &Shared) -> adw::PreferencesPage {
    let page = page("Devices", "devices", "phone");
    let list = adw::PreferencesGroup::builder().title("Connected")
        .description("Chuck can check these and work on them: ask for it by name, or type /check NAME.").build();
    page.add(&list);
    let rows: Rc<RefCell<Vec<adw::ActionRow>>> = Rc::new(RefCell::new(Vec::new()));
    let fill: Rc<RefCell<Option<Rc<dyn Fn()>>>> = Rc::new(RefCell::new(None));
    let f: Rc<dyn Fn()> = {
        let (list, rows, shared, fill) = (list.clone(), rows.clone(), shared.clone(), Rc::downgrade(&fill));
        Rc::new(move || {
            for r in rows.borrow_mut().drain(..) {
                list.remove(&r);
            }
            let saved = Registry::load();
            let mut all = shared.borrow().devices.clone();
            all.extend(saved.items.iter().filter(|d| !all.iter().any(|x| x.name == d.name)).cloned().collect::<Vec<_>>());
            for d in all.into_iter().filter(|d| d.link == chuck_device::Link::Local || saved.get(&d.name).is_some() || matches!(d.link,
                chuck_device::Link::Adb { .. } | chuck_device::Link::Ios { .. })) {
                let here = d.name == chuck_device::THIS;
                let row = adw::ActionRow::builder().title(if here { "This computer" } else { &d.name })
                    .subtitle(md::escape(&if here { "What it may do here is under Jobs".to_string() } else {
                        format!("{} · {}", if d.about.is_empty() { d.os.label() } else { &d.about }, d.via()) })).build();
                if !here {
                    let trust = gtk::DropDown::from_strings(&["As this computer", "Only looks", "Asks first", "Full access"]);
                    trust.set_valign(gtk::Align::Center);
                    trust.set_selected(match d.trust { Trust::Same => 0, Trust::Look => 1, Trust::Ask => 2, Trust::Full => 3 });
                    let dev = d.clone();
                    let sh = shared.clone();
                    trust.connect_selected_notify(move |t| {
                        let mut d = dev.clone();
                        d.trust = [Trust::Same, Trust::Look, Trust::Ask, Trust::Full][(t.selected() as usize).min(3)];
                        let mut reg = Registry::load();
                        reg.put(d);
                        let _ = reg.save();
                        sh.borrow().look_again();
                    });
                    row.add_suffix(&trust);
                    if saved.get(&d.name).is_some() {
                        let x = gtk::Button::from_icon_name("chuck-trash-symbolic");
                        x.add_css_class("flat");
                        x.set_valign(gtk::Align::Center);
                        x.set_tooltip_text(Some("Forget it (nothing on it changes)"));
                        let (name, fill, sh) = (d.name.clone(), fill.clone(), shared.clone());
                        x.connect_clicked(move |_| {
                            let mut reg = Registry::load();
                            reg.remove(&name);
                            let _ = reg.save();
                            sh.borrow_mut().devices.retain(|d| d.name != name);
                            sh.borrow().look_again();
                            if let Some(f) = fill.upgrade().and_then(|f| f.borrow().clone()) {
                                crate::next(move || f());
                            }
                        });
                        row.add_suffix(&x);
                    }
                }
                list.add(&row);
                rows.borrow_mut().push(row);
            }
        })
    };
    *fill.borrow_mut() = Some(f.clone());
    f();

    let add = adw::PreferencesGroup::builder().title("Connect another computer")
        .description("Linux, Mac or Windows, over SSH on your network.").build();
    let addr = adw::EntryRow::builder().title("Address, like sam@192.168.1.20").build();
    let name = adw::EntryRow::builder().title("What to call it (laptop, dads-pc…)").build();
    let state = adw::ActionRow::builder().title("Connect").subtitle("Its SSH server has to be on, and this computer's key known to it").build();
    state.set_subtitle_lines(0);
    state.set_subtitle_selectable(true);
    let go = side_button("Connect");
    state.add_suffix(&go);
    add.add(&addr);
    add.add(&name);
    add.add(&state);
    let how = adw::ExpanderRow::builder().title("How to turn SSH on").build();
    let steps = label(HOW, &["how-text"]);
    steps.set_selectable(true);
    how.add_row(&steps);
    add.add(&how);
    page.add(&add);
    {
        let (addr, name, state, shared) = (addr.clone(), name.clone(), state.clone(), shared.clone());
        go.connect_clicked(move |b| {
            let target = addr.text().trim().to_string();
            if target.is_empty() {
                addr.grab_focus();
                return;
            }
            let host = target.rsplit('@').next().unwrap_or("").split(':').next().unwrap_or("").to_string();
            let n = if name.text().trim().is_empty() { as_name(&host) } else { as_name(&name.text()) };
            b.set_sensitive(false);
            state.set_subtitle(&md::escape(&format!("Reaching {target}…")));
            let (tx, rx) = channel();
            std::thread::spawn(move || {
                let _ = tx.send(reach::meet(&n, &target));
            });
            let (b, state, addr, name, shared, f) = (b.clone(), state.clone(), addr.clone(), name.clone(), shared.clone(), f.clone());
            glib::timeout_add_local(Duration::from_millis(150), move || {
                let Ok(r) = rx.try_recv() else { return glib::ControlFlow::Continue };
                b.set_sensitive(true);
                match r {
                    Err(e) => state.set_subtitle(&md::escape(&e)),
                    Ok(d) => {
                        state.set_subtitle(&md::escape(&format!("Connected: {}", d.line())));
                        let mut reg = Registry::load();
                        reg.put(d);
                        let _ = reg.save();
                        addr.set_text("");
                        name.set_text("");
                        shared.borrow().look_again();
                        f();
                    }
                }
                glib::ControlFlow::Break
            });
        });
    }

    let phones = adw::PreferencesGroup::builder().title("Phones").description("Plug it in. An Android phone needs USB debugging on; an iPhone \
        shows its health only.").build();
    let notes = shared.borrow().device_notes.clone();
    for n in &notes {
        let r = adw::ActionRow::builder().title(md::escape(n)).build();
        r.set_title_lines(0);
        phones.add(&r);
    }
    page.add(&phones);
    let stick = adw::PreferencesGroup::builder().title("A PC you can't connect").build();
    let row = adw::ActionRow::builder().title("Put the checker on a USB stick")
        .subtitle("It runs there by itself, changes nothing and writes a report that Chuck reads").build();
    row.set_subtitle_lines(0);
    let put = side_button("Choose the stick…");
    row.add_suffix(&put);
    stick.add(&row);
    page.add(&stick);
    let win = shared.borrow().ui.window.clone();
    put.connect_clicked(move |_| {
        let row = row.clone();
        gtk::FileDialog::builder().title("The USB stick").modal(true).build()
            .select_folder(Some(&win), gtk::gio::Cancellable::NONE, move |r| {
                let Some(p) = r.ok().and_then(|f| f.path()) else { return };
                row.set_subtitle(&md::escape(&match kit::write(&p) {
                    Ok(f) => format!("Ready in {}. On the other PC run check.bat (Windows) or check.sh, then: chuck check --read result-NAME.txt",
                                     f.first().and_then(|f| f.parent()).unwrap_or(&p).display()),
                    Err(e) => format!("Couldn't write there: {e}"),
                }));
            });
    });
    page
}

/// Dark or light, and which colour: seen at once.
fn look_page(s: &Settings) -> adw::PreferencesPage {
    use crate::style::{ACCENTS, LOOKS};
    let page = page("Look", "look", "palette");
    let g = adw::PreferencesGroup::builder().title("Look").build();
    let set = |key: &'static str, v: &str| {
        let mut s = Settings::load();
        s.set(key, v.into());
        let _ = s.save();
        crate::style::apply();
    };
    let now = s.str("look").unwrap_or("dark").to_string();
    let ground = adw::ComboRow::builder().title("Dark or light")
        .model(&gtk::StringList::new(&LOOKS.iter().map(|l| l.1).collect::<Vec<_>>())).build();
    ground.set_selected(LOOKS.iter().position(|l| l.0 == now).unwrap_or(0) as u32);
    ground.connect_selected_notify(move |r| set("look", LOOKS[(r.selected() as usize).min(LOOKS.len() - 1)].0));
    g.add(&ground);
    let colour = adw::ActionRow::builder().title("Colour").build();
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    row.set_valign(gtk::Align::Center);
    let have = s.str("accent").unwrap_or("gold").to_string();
    let mut first: Option<gtk::ToggleButton> = None;
    for a in ACCENTS {
        let b = gtk::ToggleButton::new();
        b.add_css_class("look-swatch");
        b.add_css_class(&format!("swatch-{}", a.0));
        b.set_tooltip_text(Some(a.1));
        b.set_group(first.as_ref());
        b.set_active(a.0 == have || (a.0 == "gold" && !ACCENTS.iter().any(|x| x.0 == have)));
        let name = a.0;
        b.connect_toggled(move |b| {
            if b.is_active() {
                set("accent", name);
            }
        });
        row.append(&b);
        first.get_or_insert(b);
    }
    colour.add_suffix(&row);
    g.add(&colour);
    page.add(&g);
    page
}

/// Settings, open at a page.
pub(super) fn settings_dialog(shared: &Shared, at: &str) {
    let s = Settings::load();
    let (ai, save_ai) = ai_page(shared, &s);
    let (jobs, save_jobs) = jobs_page(shared, &s);
    let devices = devices_page(shared);

    let web = page("Web", "web", "search");
    let research = adw::PreferencesGroup::builder().title("Research")
        .description("Where Chuck searches the web, and how it reads pages.").build();
    let searx = adw::EntryRow::builder().title("Your own SearXNG (asked first; optional)")
        .text(s.str("searx_url").unwrap_or("")).build();
    let proxy = adw::EntryRow::builder().title("Proxy for web reads (optional, e.g. socks5://127.0.0.1:9050)")
        .text(s.str("proxy").unwrap_or("")).build();
    let sources = adw::SpinRow::with_range(1.0, 10.0, 1.0);
    sources.set_title("Results per search");
    sources.set_value(s.num("research_sources", 6.0, 1.0, 10.0));
    let browsers = [("auto", "Automatic (Camoufox reads, Chromium checks)"), ("camoufox", "Camoufox"), ("brave", "Brave"),
                    ("chromium", "Chromium"), ("chrome", "Chrome")];
    let pref = chuck_runtime::setup::browser_pref(&s);
    use chuck_web::browser::{pick, Purpose};
    let browser = adw::ComboRow::builder().title("Browser")
        .subtitle(md::escape(&match (pick(&pref, Purpose::Read), pick(&pref, Purpose::Check)) {
            (Ok(r), Ok(c)) if r == c => format!("{} — reads pages that need JavaScript or turn bots away, and checks \
                Chuck's pages", r.describe()),
            (Ok(r), Ok(c)) => format!("Reads blocked pages: {} · checks Chuck's pages: {}", r.describe(), c.describe()),
            (Err(e), _) | (_, Err(e)) => e,
        }))
        .model(&gtk::StringList::new(&browsers.iter().map(|b| b.1).collect::<Vec<_>>())).build();
    // a path typed into settings.json stays as it is unless a choice here is made
    let custom = !browsers.iter().any(|b| b.0 == pref);
    browser.set_selected(browsers.iter().position(|b| b.0 == pref).unwrap_or(0) as u32);
    let stealth = adw::SwitchRow::builder().title("Read blocked and script-only pages in the browser")
        .subtitle("When a plain read sees only a bot check or an empty page, the page is loaded in the browser \
            (public addresses only)")
        .active(s.map.get("stealth_fetch").and_then(|v| v.as_bool()) != Some(false)).build();
    research.add(&searx);
    research.add(&proxy);
    research.add(&sources);
    research.add(&browser);
    research.add(&stealth);
    web.add(&research);
    let kept = chuck_store::ledger::data_dir().join("browser");
    let signed = adw::PreferencesGroup::builder().title("Signed in on websites").build();
    let row = adw::ActionRow::builder().title("Sites stay signed in between jobs")
        .subtitle("In a browser profile only Chuck uses. You're asked before it types a password or a key").build();
    let out = side_button("Sign out everywhere");
    out.set_sensitive(kept.is_dir() && !shared.borrow().any_running());
    let sure = Cell::new(false);
    out.connect_clicked(move |b| {
        if !sure.replace(true) {
            b.set_label("Sure? Every site");
            return;
        }
        let gone = std::fs::remove_dir_all(&kept);
        b.set_label(if gone.is_ok() { "Signed out" } else { "Couldn't: is it open?" });
        b.set_sensitive(false);
    });
    row.add_suffix(&out);
    signed.add(&row);
    web.add(&signed);

    let talk = page("Voice", "voice", "mic");
    let vp = chuck_voice::Prefs::from(&s);
    let voice = shared.borrow().voice.clone();
    let voice_group = adw::PreferencesGroup::builder().title("Voice")
        .description("Spoken and heard on this computer: nothing is uploaded.").build();
    let tts = adw::SwitchRow::builder().title("Read replies aloud")
        .active(s.map.get("tts").and_then(|v| v.as_bool()).unwrap_or(true)).build();
    let engines = [("auto", "The most natural"), ("kokoro", "Kokoro — natural"),
                   ("piper", "Piper"), ("espeak", "espeak-ng — robotic")];
    let engine = adw::ComboRow::builder().title("Engine")
        .model(&gtk::StringList::new(&engines.iter().map(|e| e.1).collect::<Vec<_>>())).build();
    engine.set_selected(engines.iter().position(|e| e.0 == vp.engine).unwrap_or(0) as u32);
    let voices = chuck_voice::speak::KOKORO_VOICES;
    let kvoice = adw::ComboRow::builder().title("Kokoro voice")
        .model(&gtk::StringList::new(&voices.iter().map(|v| v.1).collect::<Vec<_>>())).build();
    kvoice.set_selected(voices.iter().position(|v| v.0 == vp.kokoro_voice).unwrap_or(0) as u32);
    let speed = adw::SpinRow::with_range(0.5, 2.0, 0.05);
    speed.set_title("Speed");
    speed.set_digits(2);
    speed.set_value(vp.speed);
    let autosend = adw::SwitchRow::builder().title("Send what I say right away")
        .subtitle("Off: what you say lands in the box to check first")
        .active(s.map.get("voice_autosend").and_then(|v| v.as_bool()) == Some(true)).build();
    let vstatus = adw::ActionRow::builder().title("Speaking").subtitle(md::escape(&voice.status(&vp))).build();
    vstatus.set_subtitle_lines(3);
    let test = gtk::Button::with_label("Test");
    test.add_css_class("pill-sm");
    test.set_valign(gtk::Align::Center);
    {
        let (voice, engine, kvoice, speed) = (voice.clone(), engine.clone(), kvoice.clone(), speed.clone());
        test.connect_clicked(move |_| {
            let mut p = chuck_voice::Prefs::from(&Settings::load());
            p.engine = engines[engine.selected() as usize].0.to_string();
            p.kokoro_voice = voices[kvoice.selected() as usize].0.to_string();
            p.speed = speed.value();
            voice.speak("This is how I sound. I pause where a sentence ends, and I don't where it doesn't. How is the speed?", &p);
        });
    }
    vstatus.add_suffix(&test);
    let lstatus = adw::ActionRow::builder().title("Listening")
        .subtitle(md::escape(&chuck_voice::listen::status(s.str("mic_command").unwrap_or("")))).build();
    lstatus.set_subtitle_lines(2);
    // set up (or repair) the natural voice and voice input, here and now
    let setup = adw::ActionRow::builder().title("Natural voice and voice input")
        .subtitle("Kokoro and Moonshine, about 600 MB, all on this machine. Texts in other languages are read by voices of their own, \
            fetched the first time (about 65 MB each).").build();
    setup.set_subtitle_lines(3);
    let get = gtk::Button::with_label(if chuck_voice::speak::kokoro_ready() && chuck_voice::listen::ready() { "Repair" }
                                      else { "Set up" });
    get.add_css_class("pill-sm");
    get.set_valign(gtk::Align::Center);
    {
        let (setup, vstatus, lstatus, voice) = (setup.clone(), vstatus.clone(), lstatus.clone(), voice.clone());
        get.connect_clicked(move |b| {
            b.set_sensitive(false);
            let (tx, rx) = std::sync::mpsc::channel::<Result<String, Vec<Result<String, String>>>>();
            std::thread::spawn(move || {
                let ptx = tx.clone();
                let said = chuck_voice::install::all(&|m| { let _ = ptx.send(Ok(m.chars().take(140).collect())); });
                let _ = tx.send(Err(said));
            });
            let (b, setup, vstatus, lstatus, voice) = (b.clone(), setup.clone(), vstatus.clone(), lstatus.clone(), voice.clone());
            glib::timeout_add_local(Duration::from_millis(200), move || {
                while let Ok(m) = rx.try_recv() {
                    match m {
                        Ok(line) => setup.set_subtitle(&md::escape(&line)),
                        Err(said) => {
                            let ok = said.iter().all(|r| r.is_ok());
                            setup.set_subtitle(&md::escape(&said.into_iter().map(|r| match r {
                                Ok(m) => format!("✓ {m}"),
                                Err(e) => format!("✗ {e}"),
                            }).collect::<Vec<_>>().join("\n")));
                            let s = Settings::load();
                            vstatus.set_subtitle(&md::escape(&voice.status(&chuck_voice::Prefs::from(&s))));
                            lstatus.set_subtitle(&md::escape(&chuck_voice::listen::status(s.str("mic_command").unwrap_or(""))));
                            b.set_label(if ok { "Repair" } else { "Try again" });
                            b.set_sensitive(true);
                            return glib::ControlFlow::Break;
                        }
                    }
                }
                glib::ControlFlow::Continue
            });
        });
    }
    setup.add_suffix(&get);
    for r in [tts.upcast_ref::<gtk::Widget>(), engine.upcast_ref(), kvoice.upcast_ref(), speed.upcast_ref(),
              vstatus.upcast_ref(), autosend.upcast_ref(), lstatus.upcast_ref(), setup.upcast_ref()] {
        voice_group.add(r);
    }
    talk.add(&voice_group);

    let tools = page("Tools", "tools", "plug");
    let mcp = shared.borrow().mcp.clone();
    let mcp_group = adw::PreferencesGroup::builder().title("MCP servers")
        .description(format!("More tools for Chuck (mail, calendars, databases…) from Model Context Protocol servers, set up in {} (the \
            format Claude Desktop uses). With Full access you're asked only before a tool that says it destroys something; \
            with Asks first, before any that may change things. A server with \"trust\": true never asks.",
            tilde(&chuck_mcp::config_path()))).build();
    let status_box = gtk::ListBox::new();
    status_box.add_css_class("boxed-list");
    status_box.set_selection_mode(gtk::SelectionMode::None);
    let fill = {
        let (status_box, mcp) = (status_box.clone(), mcp.clone());
        move || {
            while let Some(c) = status_box.first_child() {
                status_box.remove(&c);
            }
            let st = mcp.status();
            if st.is_empty() {
                status_box.append(&adw::ActionRow::builder().title("No servers set up")
                    .subtitle("Add one to mcp.json, then Reload").build());
            }
            for x in st {
                let row = adw::ActionRow::builder().title(&x.name)
                    .subtitle(md::escape(&if x.detail.is_empty() { x.state.clone() } else { format!("{} — {}", x.state, x.detail) }))
                    .build();
                row.set_subtitle_lines(2);
                status_box.append(&row);
            }
        }
    };
    fill();
    let reload = gtk::Button::with_label("Reload");
    reload.add_css_class("pill-sm");
    let busy = shared.borrow().any_running();
    reload.set_sensitive(!busy);
    reload.set_tooltip_text(Some(if busy { "Not while a job runs" } else { "Restart every server and re-read mcp.json" }));
    {
        let (mcp, fill) = (mcp.clone(), fill.clone());
        reload.connect_clicked(move |b| {
            b.set_sensitive(false);
            let (tx, rx) = std::sync::mpsc::channel();
            let m = mcp.clone();
            std::thread::spawn(move || {
                m.start_all();
                let _ = tx.send(());
            });
            let (b, fill) = (b.clone(), fill.clone());
            glib::timeout_add_local(Duration::from_millis(200), move || {
                if rx.try_recv().is_ok() {
                    fill();
                    b.set_sensitive(true);
                    return glib::ControlFlow::Break;
                }
                glib::ControlFlow::Continue
            });
        });
    }
    let open = gtk::Button::with_label("Open mcp.json");
    open.add_css_class("pill-sm");
    open.connect_clicked(|_| {
        let p = chuck_mcp::config_path();
        if !p.exists() {
            if let Some(d) = p.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            let _ = chuck_store::settings::write_private(&p, b"{\n  \"mcpServers\": {\n  }\n}\n");
        }
        let f = gtk::gio::File::for_path(&p);
        gtk::FileLauncher::new(Some(&f)).launch(None::<&gtk::Window>, gtk::gio::Cancellable::NONE, |_| {});
    });
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.set_margin_top(8);
    buttons.append(&reload);
    buttons.append(&open);
    let mcp_box = gtk::Box::new(gtk::Orientation::Vertical, 0);
    mcp_box.append(&status_box);
    mcp_box.append(&buttons);
    mcp_group.add(&mcp_box);
    tools.add(&mcp_group);
    let skills = adw::PreferencesGroup::builder().title("Skills")
        .description("How-tos Chuck reads when a job needs one, and writes when it worked something out. Plain text: change them as you like.").build();
    let have = chuck_runtime::skills::list(&chuck_runtime::skills::dir());
    for (n, what) in have.iter().take(40) {
        skills.add(&adw::ActionRow::builder().title(md::escape(n)).subtitle(md::escape(what)).build());
    }
    let where_ = adw::ActionRow::builder().title(if have.is_empty() { "None yet" } else { "Where they are" })
        .subtitle(md::escape(&tilde(&chuck_runtime::skills::dir()))).build();
    let open_dir = side_button("Open");
    open_dir.connect_clicked(|_| {
        let d = chuck_runtime::skills::dir();
        let _ = std::fs::create_dir_all(&d);
        launch(d);
    });
    where_.add_suffix(&open_dir);
    skills.add(&where_);
    tools.add(&skills);

    let look = look_page(&s);

    let about_page = page("About", "about", "info");
    let updates = adw::SwitchRow::builder().title("Check for a new version once a day")
        .subtitle(match chuck_runtime::update::installed() {
            Some(h) => format!("This is {} from the {} branch ({}) · /update installs the newest", env!("CARGO_PKG_VERSION"),
                               chuck_runtime::update::BRANCH, &h[..10.min(h.len())]),
            None => format!("This is {} built from source", env!("CARGO_PKG_VERSION")),
        })
        .active(s.map.get("check_updates").and_then(|v| v.as_bool()) != Some(false)).build();
    let about = adw::PreferencesGroup::builder().title("Chuck").build();
    about.add(&updates);
    let debug_row = adw::SwitchRow::builder().title("Debug mode")
        .subtitle("Chuck notes whatever slows it down or goes wrong (/snags), for it to be fixed")
        .active(s.map.get("debug").and_then(|v| v.as_bool()) == Some(true)).build();
    about.add(&debug_row);
    let doctor = adw::ActionRow::builder().title("Does everything work?").subtitle("Checks the AI, the web, the sandbox, the voice").build();
    let run = side_button("Check Chuck");
    doctor.add_suffix(&run);
    about.add(&doctor);
    about_page.add(&about);

    let dialog = adw::PreferencesDialog::new();
    dialog.set_title("Settings");
    dialog.set_content_width(940);
    dialog.set_content_height(680);
    for p in [&ai, &jobs, &devices, &web, &talk, &tools, &look, &about_page] {
        dialog.add(p);
    }
    dialog.set_visible_page_name(at);
    let (d2, sh2) = (dialog.clone(), shared.clone());
    run.connect_clicked(move |_| {
        d2.close();
        let sh = sh2.clone();
        crate::next(move || start(&sh, "/doctor".into()));
    });
    let sh = shared.clone();
    dialog.connect_closed(move |_| {
        let before = account::account(&Settings::load()).ok();
        let mut s = Settings::load();
        save_ai(&mut s);
        save_jobs(&mut s);
        s.set("searx_url", searx.text().trim().into());
        s.set("proxy", proxy.text().trim().into());
        s.set("research_sources", (sources.value() as i64).into());
        if !custom || browser.selected() != 0 {
            s.set("browser", browsers[browser.selected() as usize].0.into());
        }
        s.set("stealth_fetch", stealth.is_active().into());
        s.set("tts", tts.is_active().into());
        s.set("debug", debug_row.is_active().into());
        s.set("check_updates", updates.is_active().into());
        s.set("voice_engine", engines[engine.selected() as usize].0.into());
        s.set("kokoro_voice", voices[kvoice.selected() as usize].0.into());
        s.set("voice_speed", speed.value().into());
        s.set("voice_autosend", autosend.is_active().into());
        let saved = s.save();
        let mut st = sh.borrow_mut();
        if let Err(e) = saved {
            st.ui.status.set_label(&format!("Settings weren't saved: {e}"));
        }
        let changed = account::account(&s).ok() != before;
        if changed || !matches!(&st.ai, Some(Ok(ai)) if setup::models(&s).main.is_empty() || ai.model == setup::models(&s).main) {
            load_models(&mut st);
        }
        st.refresh_header();
        let on = tts.is_active();
        let speaker = st.ui.speaker.clone();
        drop(st);
        speaker.set_active(on);
    });
    let win = shared.borrow().ui.window.clone();
    dialog.present(Some(&win));
}
