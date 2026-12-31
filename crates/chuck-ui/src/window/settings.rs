//! Settings, a page for each thing: the AI, jobs, devices, the web, the
//! voice, more tools.

use super::*;
use chuck_device::{as_name, kit, reach, Registry, Trust, HOW};
use chuck_model::PROVIDERS;
use chuck_runtime::account;

fn page(title: &str, name: &str, icon: &str) -> adw::PreferencesPage {
    adw::PreferencesPage::builder().title(title).name(name).icon_name(icon).build()
}

pub(super) fn side_button(text: &str) -> gtk::Button {
    let b = gtk::Button::with_label(text);
    b.add_css_class("pill-sm");
    b.set_valign(gtk::Align::Center);
    b
}

/// The row that says how it stands with a service, at a glance and in words.
#[derive(Clone)]
pub(super) struct Link {
    pub row: adw::ActionRow,
    pub button: gtk::Button,
    mark: gtk::Stack,
}

impl Link {
    pub fn new() -> Link {
        let row = adw::ActionRow::builder().title("Connection").build();
        row.set_subtitle_lines(4);
        let mark = gtk::Stack::builder().transition_type(gtk::StackTransitionType::Crossfade).transition_duration(160).valign(gtk::Align::Center).visible(false).build();
        let (yes, no) = (crate::icons::image("check"), crate::icons::image("warn"));
        yes.add_css_class("link-on");
        no.add_css_class("link-off");
        mark.add_named(&gtk::Spinner::builder().spinning(true).build(), Some("asking"));
        mark.add_named(&yes, Some("on"));
        mark.add_named(&no, Some("off"));
        let button = side_button("Connect");
        row.add_suffix(&mark);
        row.add_suffix(&button);
        Link { row, button, mark }
    }

    fn say(&self, mark: &str, words: &str) {
        self.mark.set_visible(!mark.is_empty());
        if !mark.is_empty() {
            self.mark.set_visible_child_name(mark);
        }
        self.row.set_subtitle(words);
        self.button.set_sensitive(mark != "asking");
        self.button.set_label(if mark == "on" { "Check again" } else { "Connect" });
    }

    /// Nothing is known yet (`words` may have a link in them).
    pub fn open(&self, words: &str) { self.say("", words) }

    pub fn asking(&self, who: &str) { self.say("asking", &md::escape(&format!("Asking {who}…"))) }

    pub fn on(&self, words: &str) { self.say("on", &md::escape(words)) }

    pub fn reached(&self, models: usize) { self.on(&format!("Connected · {models} model{}", if models == 1 { "" } else { "s" })) }

    pub fn off(&self, words: &str) { self.say("off", &md::escape(words)) }

    /// Enter in `row` is a click on the button.
    pub fn enter(&self, row: &impl IsA<adw::EntryRow>) {
        let b = self.button.clone();
        row.upcast_ref::<adw::EntryRow>().connect_entry_activated(move |_| b.emit_clicked());
    }
}

/// Puts a page's values into the settings when the dialog closes.
pub(super) type Save = Box<dyn Fn(&mut Settings)>;
/// Fills the list of models: the one chosen, and those there are.
type Fill = Rc<dyn Fn(&str, &[String])>;

/// The AI page. Returns what to do with it when Settings closes.
fn ai_page(shared: &Shared, s: &Settings) -> (adw::PreferencesPage, Save) {
    let page = page("AI", "ai", "spark");
    let service = adw::PreferencesGroup::builder().title("Who thinks")
        .description("Your own account with one of these, or a model on this computer. What Chuck reads for a job goes to the \
            service you choose, and nowhere else.").build();
    let names: Vec<&str> = PROVIDERS.iter().map(|p| p.name).collect();
    let which = adw::ComboRow::builder().title("Service").model(&gtk::StringList::new(&names)).build();
    which.set_subtitle_lines(2);
    let key = adw::PasswordEntryRow::builder().title("API key").build();
    let base = adw::EntryRow::builder().title("Address (empty: the usual one)").build();
    let state = Link::new();
    state.enter(&key);
    state.enter(&base);
    for r in [which.upcast_ref::<gtk::Widget>(), key.upcast_ref(), base.upcast_ref(), state.row.upcast_ref()] {
        service.add(r);
    }
    page.add(&service);

    // what is typed is kept per service while you look around, and saved when Settings closes
    let edited: Rc<RefCell<Settings>> = Rc::new(RefCell::new(s.clone()));
    let filling = Rc::new(Cell::new(false));
    let (mine, sh) = (account::chosen(s).map(|p| p.id), shared.clone());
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
            which.set_subtitle(&md::escape(&if p.id == "openrouter" { format!("{}. {}", capital(p.about), chuck_model::FREE_MEANS) } else { capital(p.about) }));
            // (looking at another one and coming back: it is as connected as before)
            if mine == Some(p.id) {
                if let Some(Ok(ai)) = &sh.borrow().ai {
                    state.reached(ai.models.len());
                    return;
                }
            }
            state.open(&match account::account_of(&e, p) {
                Ok(a) => md::escape(&a.from_env.map_or("Press Connect to try it".to_string(), |v| format!("The key is from {v}. Press Connect to try it"))),
                Err(_) if p.needs_key() => format!("No key yet. <a href=\"{k}\">Make one here</a>, paste it above and press Connect", k = md::escape(p.keys)),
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
    let model = two::Pick::new("Does the work");
    let fill: Fill = {
        let (model, edited, which) = (model.clone(), edited.clone(), which.clone());
        Rc::new(move |best: &str, live: &[String]| {
            let (e, p) = (edited.borrow(), &PROVIDERS[which.selected() as usize]);
            model.fill(account::account_of(&e, p).ok(), &account::get(&e, p.id, "model").unwrap_or_default(), best, live);
        })
    };
    fill("", &[]);
    // what Chuck has reached is here at once, or as soon as it has (`words`: also said in the row above)
    let follow = {
        let (state, fill, which, shared) = (state.clone(), fill.clone(), which.clone(), shared.clone());
        move |words: bool| {
            let (state, fill, which, shared) = (state.clone(), fill.clone(), which.clone(), shared.clone());
            let of = which.selected();
            let look = move || {
                let ai = { let st = shared.borrow(); st.ai.clone().filter(|_| st.models_asked.is_none()) };
                let Some(ai) = ai else { return state.row.parent().is_some() };
                // (they look at another service by now)
                if which.selected() != of {
                    return false;
                }
                match ai {
                    Ok(ai) => {
                        fill(&ai.model, &ai.models);
                        if words {
                            state.reached(ai.models.len());
                        }
                    }
                    Err(e) if words && account::account_of(&Settings::load(), &PROVIDERS[of as usize]).is_ok() => state.off(&e),
                    Err(_) => {}
                }
                false
            };
            if look() {
                glib::timeout_add_local(Duration::from_millis(200), move || if look() { glib::ControlFlow::Continue } else { glib::ControlFlow::Break });
            }
        }
    };
    if account::account_of(s, &PROVIDERS[chosen]).is_ok() {
        let asked = {
            let mut st = shared.borrow_mut();
            if st.ai.is_none() {
                load_models(&mut st);
            }
            st.models_asked.is_some()
        };
        if asked {
            state.asking(PROVIDERS[chosen].name);
        }
        if asked || shared.borrow().ai.is_some() {
            follow(true);
        }
    }
    model_group.add(&model.row);
    // how hard it thinks, as under the message box
    let effort = Rc::new(Cell::new(chuck_runtime::setup::thinking(s)));
    let e2 = effort.clone();
    let choice = gtk::Box::new(gtk::Orientation::Vertical, 10);
    choice.add_css_class("effort-row");
    choice.append(&label("How hard it thinks", &["title"]));
    choice.append(&menus::effort_pick(effort.get(), 1, move |t| e2.set(t)));
    model_group.add(&adw::PreferencesRow::builder().title("How hard it thinks: effort, thinking, reasoning").activatable(false).selectable(false).child(&choice).build());
    let stuck = adw::SwitchRow::builder().title("Think when something goes wrong")
        .subtitle("A failed step is thought through before the next one, even with thinking off")
        .active(s.map.get("think_when_stuck").and_then(|v| v.as_bool()) != Some(false)).build();
    model_group.add(&stuck);
    let facts = adw::SwitchRow::builder().title("Check answers before you see them")
        .subtitle("What it researched is held against the pages it read; dead links, made-up numbers and work nobody did go back to the AI")
        .active(s.map.get("check_facts").and_then(|v| v.as_bool()) != Some(false)).build();
    model_group.add(&facts);
    let cause = adw::SwitchRow::builder().title("Find the cause before fixing")
        .subtitle("After two changes that didn't help, it has to look up why first")
        .active(s.map.get("find_cause").and_then(|v| v.as_bool()) != Some(false)).build();
    model_group.add(&cause);
    page.add(&model_group);
    let who = adw::PreferencesGroup::builder().title("Personality").build();
    let right = adw::SwitchRow::builder().title("Conservative")
        .subtitle(format!("{}. Counts from the next message on", chuck_runtime::setup::CHARACTERS[1].2))
        .active(chuck_runtime::setup::conservative(s)).build();
    who.add(&right);
    page.add(&who);
    let (second, keep_second, look_again) = two::second_group(s, &edited, &which);
    page.add(&second);
    which.connect_selected_notify(move |_| look_again());

    let fine = adw::PreferencesGroup::builder().title("Fine tuning").build();
    let more = adw::ExpanderRow::builder().title("For the curious").subtitle("Good as they are").build();
    let stall = adw::SpinRow::with_range(0.0, 1800.0, 10.0);
    stall.set_title("Give up on a silent connection after (seconds)");
    stall.set_subtitle("0: what suits the service");
    stall.set_value(s.num("stall_seconds", 0.0, 0.0, 1800.0));
    let native = adw::SwitchRow::builder().title("Tool calls as API functions")
        .subtitle("Off: Chuck writes them as text, so a file goes out as itself. Faster, and what works best on SiliconFlow")
        .active(s.map.get("native_tools").and_then(|v| v.as_bool()) == Some(true)).build();
    more.add_row(&stall);
    more.add_row(&native);
    fine.add(&more);
    page.add(&fine);

    {
        let (which, state, edited, sh) = (which.clone(), state.clone(), edited.clone(), shared.clone());
        state.button.clone().connect_clicked(move |_| {
            let p = &PROVIDERS[which.selected() as usize];
            let (k, a) = {
                let e = edited.borrow();
                (account::get(&e, p.id, "key").unwrap_or_default(), account::get(&e, p.id, "base").unwrap_or_default())
            };
            state.asking(p.name);
            let (state, sh, follow) = (state.clone(), sh.clone(), follow.clone());
            try_service(p, k, a, move |r| {
                match r {
                    Err(e) => state.off(&e),
                    Ok(m) => {
                        state.on(&format!("Connected. Chuck will think with {m}"));
                        let mut st = sh.borrow_mut();
                        st.models_asked = None; // (what is on its way was asked with the key of before)
                        load_models(&mut st);
                        drop(st);
                        // the list for the box above, once it's here
                        follow(false);
                    }
                }
            });
        });
    }
    let apply = move |s: &mut Settings| {
        let e = edited.borrow();
        for p in PROVIDERS {
            account::connecting(s, p, &account::get(&e, p.id, "key").unwrap_or_default());
            account::put(s, p.id, "base", &account::get(&e, p.id, "base").unwrap_or_default());
        }
        let p = &PROVIDERS[which.selected() as usize];
        // looking at a service without a key for it isn't choosing it
        if which.selected() as usize != chosen && account::account_of(s, p).is_ok() {
            s.set("provider", p.id.into());
        }
        if account::chosen(s).is_some_and(|c| c.id == p.id) {
            if let Some(m) = model.chosen() {
                account::put(s, p.id, "model", &m);
            }
        }
        keep_second(s);
        chuck_runtime::setup::set_thinking(s, effort.get());
        s.set("think_when_stuck", stuck.is_active().into());
        s.set("check_facts", facts.is_active().into());
        s.set("find_cause", cause.is_active().into());
        s.set("conservative", right.is_active().into());
        s.map.remove("max_think_seconds"); // (an older Chuck stopped a thought by the clock)
        if stall.value() > 0.0 {
            s.set("stall_seconds", (stall.value().max(20.0) as i64).into());
        } else {
            s.map.remove("stall_seconds");
        }
        s.set("native_tools", native.is_active().into());
    };
    (page, Box::new(apply))
}

/// Why a project's commands can't be kept inside its folder here, and what makes that possible.
/// (Not in the letters of code: with a line of taller ones in it, GTK 4.14 makes a row wider than its list.)
fn not_yet(why: &str, fix: &str) -> adw::ActionRow {
    let row = adw::ActionRow::builder().title("“Inside the folder” can't be chosen yet")
        .subtitle(md::escape(&format!("{}. {}", capital(why), fix.replace('`', "")))).build();
    row.set_subtitle_lines(0);
    row.set_subtitle_selectable(true);
    if let Some(cmd) = fix.split('`').nth(1).filter(|c| c.contains(' ')).map(String::from) {
        let b = side_button("Copy");
        b.set_tooltip_text(Some("Copy the command, for a terminal"));
        b.connect_clicked(move |b| {
            b.clipboard().set_text(&cmd);
            b.set_label("Copied");
            let b = b.clone();
            glib::timeout_add_local_once(std::time::Duration::from_millis(1300), move || b.set_label("Copy"));
        });
        row.add_suffix(&b);
    }
    row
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
    let (all, all_list) = combo("Everywhere", "Except projects with a setting of their own", everywhere);
    may.add(&all);
    let (own, own_list) = combo("In this project", &tilde(&folder), setup::access_of(s, &folder));
    own.set_visible(!whole);
    may.add(&own);
    if let (false, Err(n)) = (whole, chuck_sandbox::jail_here()) {
        may.add(&not_yet(n.why(), &n.fix()));
    }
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
        .subtitle("Reminders and scheduled jobs run from login on, without the window")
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

    let budget = adw::PreferencesGroup::builder().title("Spending").description("A limit of 0 means none. Only you can raise them.").build();
    let days = chuck_store::Spend::at(&chuck_store::Spend::default_path()).last(30, chuck_sandbox::now_secs());
    if days.iter().any(|d| d.1 > 0.0) {
        let b = crate::bars::bars(days, 64);
        b.set_margin_top(14);
        b.set_margin_bottom(12);
        b.set_margin_start(14);
        b.set_margin_end(14);
        budget.add(&adw::PreferencesRow::builder().child(&b).activatable(false).focusable(false).build());
    }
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
        .description("Chuck can check these and work on them: ask for it by name, or type /\u{2060}check and its name.").build();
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
                    let (dev, sh, r, was) = (d.clone(), shared.clone(), row.downgrade(), Cell::new(trust.selected()));
                    trust.connect_selected_notify(move |t| {
                        // (put back, below: nothing was chosen)
                        if t.selected() == was.get() {
                            return;
                        }
                        let mut d = dev.clone();
                        d.trust = [Trust::Same, Trust::Look, Trust::Ask, Trust::Full][(t.selected() as usize).min(3)];
                        match (Registry::change(|r| r.put(d)), r.upgrade()) {
                            (Err(e), Some(r)) => {
                                r.set_subtitle(&md::escape(&format!("What it may do there couldn't be kept, it is as before: {e}")));
                                t.set_selected(was.get());
                            }
                            _ => was.set(t.selected()),
                        }
                        sh.borrow().look_again();
                    });
                    row.add_suffix(&trust);
                    if saved.get(&d.name).is_some() {
                        let x = crate::icons::button("trash");
                        x.add_css_class("flat");
                        x.set_valign(gtk::Align::Center);
                        x.set_tooltip_text(Some("Forget it (nothing on it changes)"));
                        let (name, fill, sh) = (d.name.clone(), fill.clone(), shared.clone());
                        let r = row.downgrade();
                        x.connect_clicked(move |_| {
                            if let Err(e) = Registry::change(|r| r.remove(&name)) {
                                if let Some(r) = r.upgrade() {
                                    r.set_subtitle(&md::escape(&format!("It couldn't be forgotten: {e}")));
                                }
                                return;
                            }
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
    let state = adw::ActionRow::builder().title("Over SSH").subtitle("Its SSH server has to be on, and this computer's key known to it").build();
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
                        let line = d.line();
                        state.set_subtitle(&md::escape(&match Registry::change(|r| r.put(d)) {
                            Ok(()) => format!("Connected: {line}"),
                            Err(e) => format!("It answers, but it couldn't be kept: {e}"),
                        }));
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
    let g = adw::PreferencesGroup::builder().title("Colours").build();
    let set = |key: &'static str, v: &str| {
        let mut s = Settings::load();
        s.set(key, v.into());
        let _ = s.save();
        crate::style::apply();
    };
    let now = s.str("look").filter(|n| LOOKS.iter().any(|l| l.0 == *n)).unwrap_or("dark").to_string();
    let looks = gtk::Box::builder().spacing(14).homogeneous(true).build();
    looks.add_css_class("looks");
    let mut samples: Vec<gtk::DrawingArea> = Vec::new();
    let mut one: Option<gtk::ToggleButton> = None;
    for (name, said) in LOOKS {
        let sample = crate::style::sample(name);
        let col = gtk::Box::new(gtk::Orientation::Vertical, 8);
        col.append(&sample);
        let l = label(said, &["look-name"]);
        l.set_xalign(0.5);
        l.set_justify(gtk::Justification::Center);
        col.append(&l);
        let b = gtk::ToggleButton::builder().child(&col).active(*name == now).build();
        b.set_group(one.as_ref());
        b.add_css_class("look-pick");
        b.update_property(&[gtk::accessible::Property::Label(said)]);
        b.connect_toggled(move |b| if b.is_active() { set("look", name) });
        looks.append(&b);
        one.get_or_insert(b);
        samples.push(sample);
    }
    let pick = adw::PreferencesRow::builder().title("Dark or light").activatable(false).selectable(false).child(&adw::Clamp::builder().maximum_size(496).tightening_threshold(496).child(&looks).build()).build();
    g.add(&pick);
    let colour = adw::ActionRow::builder().title("Accent").build();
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
        let (name, samples) = (a.0, samples.clone());
        b.connect_toggled(move |b| {
            if b.is_active() {
                set("accent", name);
                samples.iter().for_each(|s| s.queue_draw());
            }
        });
        row.append(&b);
        first.get_or_insert(b);
    }
    colour.add_suffix(&row);
    g.add(&colour);
    page.add(&g);
    let text = adw::PreferencesGroup::builder().title("Text").build();
    let size = adw::SpinRow::with_range(crate::style::SIZES.0 as f64, crate::style::SIZES.1 as f64, 5.0);
    size.set_title("Size (%)");
    size.set_subtitle(&crate::keys("Anywhere: Ctrl and + or −, and Ctrl+0 for the usual size"));
    size.set_value(crate::style::text_size(s) as f64);
    size.connect_value_notify(|r| {
        let by = r.value() as i64 - crate::style::text_size(&Settings::load());
        if by != 0 {
            crate::style::resize_text(Some(by));
        }
    });
    text.add(&size);
    page.add(&text);
    page
}

/// The pages, named down the side. In a narrow window the names come first, and a page over them.
fn each(w: &gtk::Widget, f: &mut dyn FnMut(&gtk::Widget)) {
    f(w);
    let mut next = w.first_child();
    while let Some(c) = next {
        next = c.next_sibling();
        each(&c, f);
    }
}

/// What is chosen in a row can be read whole, however narrow the window is: it is the words beside it that wrap.
/// (In the way of libadwaita it is cut down to three dots so that those stay on one line.)
fn read_whole(r: &adw::ComboRow) {
    let r = r.clone();
    crate::next(move || each(r.upcast_ref(), &mut |w| if let Some(l) = w.downcast_ref::<gtk::Label>().filter(|l| l.has_css_class("title")) {
        // (what the row is called isn't broken for it: "Mod-el")
        l.set_width_chars(r.title().split(' ').map(|w| w.chars().count()).max().unwrap_or(0).min(14) as i32);
    } else if w.is::<gtk::ListView>() && w.has_css_class("inline") {
        each(w, &mut |w| if let Some(l) = w.downcast_ref::<gtk::Label>() {
            l.set_size_request(-1, -1);
            // (where there is room for more than two dozen letters it takes it; `maker/a-model-7B` ends in what tells it apart)
            l.set_max_width_chars(48);
            l.set_ellipsize(if l.text().contains('/') { pango::EllipsizeMode::Middle } else { pango::EllipsizeMode::End });
            l.set_size_request(l.measure(gtk::Orientation::Horizontal, -1).1.min(200), -1);
        });
    }));
}

fn paged(pages: &[&adw::PreferencesPage], at: &str) -> adw::Dialog {
    let stack = gtk::Stack::new();
    let names = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Browse).build();
    names.add_css_class("navigation-sidebar");
    names.add_css_class("set-pages");
    for p in pages {
        each(p.upcast_ref(), &mut |w| if let Some(r) = w.downcast_ref::<adw::ComboRow>() {
            r.set_list_factory(Some(&super::menus::ticked(r)));
            // (its list ends where the row does: it doesn't stick out of the page)
            super::menus::roomy(w, gtk::Align::End);
            r.connect_map(read_whole);
            r.connect_selected_notify(read_whole);
        });
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        row.append(&crate::icons::image(p.icon_name().as_deref().unwrap_or("info")));
        let l = label(&p.title(), &[]);
        l.set_wrap(false);
        row.append(&l);
        names.append(&row);
    }
    let bar = |title: &str| {
        let v = adw::ToolbarView::new();
        let h = crate::head();
        h.add_css_class("set-head");
        v.add_top_bar(&h);
        let p = adw::NavigationPage::builder().title(title).child(&v).build();
        (p, v, h)
    };
    let (side, side_view, _) = bar("Settings");
    let down = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&crate::motion::Marked::list(&names, 10.0)).build();
    down.add_css_class("fades-side");
    names.set_adjustment(Some(&down.vadjustment()));
    side_view.set_content(Some(&down));
    side.add_css_class("set-side");
    let (page, page_view, _) = bar("");
    page_view.set_content(Some(&stack));
    page.add_css_class("set-page");
    let split = adw::NavigationSplitView::builder().sidebar(&side).content(&page)
        .min_sidebar_width(200.0).max_sidebar_width(220.0).sidebar_width_fraction(0.24).build();
    let show = {
        let (stack, page) = (stack.clone(), page.clone());
        let pages: Vec<adw::PreferencesPage> = pages.iter().map(|p| (*p).clone()).collect();
        move |i: usize| if let Some(p) = pages.get(i) {
            // (a page is put in when it is looked at first: all nine at once took a third of a second to open)
            if p.parent().is_none() {
                stack.add_named(p, p.name().as_deref());
            }
            stack.set_visible_child(p);
            page.set_title(&p.title());
        }
    };
    let s2 = show.clone();
    names.connect_row_selected(move |_, r| if let Some(r) = r { s2(r.index().max(0) as usize) });
    let sp = split.downgrade();
    names.connect_row_activated(move |_, _| if let Some(s) = sp.upgrade() { s.set_show_content(true) });
    let first = pages.iter().position(|p| p.name().as_deref() == Some(at)).unwrap_or(0);
    names.select_row(names.row_at_index(first as i32).as_ref());
    show(first);
    split.set_show_content(true);
    let whole = crate::motion::Soft::new(&split);
    whole.add_css_class("melts");
    let dialog = adw::Dialog::builder().title("Settings").content_width(880).content_height(660).child(&whole).build();
    let narrow = adw::Breakpoint::new(adw::BreakpointCondition::new_length(adw::BreakpointConditionLengthType::MaxWidth, 640.0, adw::LengthUnit::Px));
    narrow.add_setter(&split, "collapsed", Some(&true.to_value()));
    dialog.add_breakpoint(narrow);
    // (a dialog that may get narrow says how narrow)
    dialog.set_width_request(360);
    dialog.set_height_request(300);
    // (a page nobody looked at is in no window, so it has to be told that it is over)
    let unseen: Vec<adw::PreferencesPage> = pages.iter().map(|p| (*p).clone()).collect();
    dialog.connect_closed(move |_| for p in unseen.iter().filter(|p| p.parent().is_none()) {
        let p = p.clone();
        crate::next(move || crate::over_with(p.upcast_ref()));
    });
    dialog
}

/// Settings, open at a page.
/// The Veteran has a model of his own: there while he is the one chosen, and says how far he is. What is in use follows what is chosen.
fn veteran_row(voice: &chuck_voice::Voice, speaking: &Rc<dyn Fn() -> chuck_voice::Prefs>, status: &adw::ActionRow, voices: &adw::ComboRow, engine: &adw::ComboRow) -> adw::ActionRow {
    use chuck_voice::veteran;
    let row = adw::ActionRow::builder().title("The Veteran's voice").build();
    row.set_subtitle_lines(3);
    let get = side_button("");
    row.add_suffix(&get);
    let show: Rc<dyn Fn()> = {
        let (voice, speaking, status, row, get) = (voice.clone(), speaking.clone(), status.clone(), row.clone(), get.clone());
        Rc::new(move || {
            let p = speaking();
            status.set_subtitle(&md::escape(&voice.status(&p)));
            row.set_visible(p.veteran());
            if get.is_sensitive() {
                let there = veteran::ready();
                get.set_label(if there { "Repair" } else { "Set up" });
                row.set_subtitle(&md::escape(&if there { "Set up. He speaks English; Chuck's own voice reads the rest".to_string() } else {
                    format!("A download of about {}, once, all on this computer. Until then Chuck's own voice reads", veteran::SIZE) }));
            }
        })
    };
    show();
    for c in [voices, engine] {
        let show = show.clone();
        c.connect_selected_notify(move |_| show());
    }
    let (r, voice, speaking) = (row.clone(), voice.clone(), speaking.clone());
    get.connect_clicked(move |b| {
        b.set_sensitive(false);
        let (tx, rx) = std::sync::mpsc::channel::<Result<String, Result<String, String>>>();
        std::thread::spawn(move || {
            let ptx = tx.clone();
            let said = chuck_voice::install::veteran(&|m| { let _ = ptx.send(Ok(m.chars().take(140).collect())); });
            let _ = tx.send(Err(said));
        });
        let (b, row, show, voice, speaking) = (b.clone(), r.clone(), show.clone(), voice.clone(), speaking.clone());
        glib::timeout_add_local(Duration::from_millis(200), move || {
            while let Ok(m) = rx.try_recv() {
                match m {
                    Ok(line) => row.set_subtitle(&md::escape(&line)),
                    Err(said) => {
                        b.set_sensitive(true);
                        show();
                        match said {
                            Ok(_) => voice.warm(&speaking()),
                            Err(e) => {
                                row.set_subtitle(&md::escape(&format!("✗ {e}")));
                                b.set_label("Try again");
                            }
                        }
                        return glib::ControlFlow::Break;
                    }
                }
            }
            glib::ControlFlow::Continue
        });
    });
    row
}

pub(super) fn settings_dialog(shared: &Shared, at: &str) {
    let s = Settings::load();
    let (ai, save_ai) = ai_page(shared, &s);
    let (jobs, save_jobs) = jobs_page(shared, &s);
    let devices = devices_page(shared);
    let skills = skills::page(shared);

    let web = page("Web", "web", "globe");
    let research = adw::PreferencesGroup::builder().title("Research")
        .description("Where Chuck searches the web, and how it reads pages.").build();
    let searx = adw::EntryRow::builder().title("Address of your own SearXNG, if you have one")
        .text(s.str("searx_url").unwrap_or("")).build();
    let proxy = adw::EntryRow::builder().title("Proxy, if you use one (socks5://127.0.0.1:9050)")
        .text(s.str("proxy").unwrap_or("")).build();
    let sources = adw::SpinRow::with_range(1.0, 10.0, 1.0);
    sources.set_title("Results per search");
    sources.set_value(s.num("research_sources", 6.0, 1.0, 10.0));
    let browsers = [("auto", "Automatic"), ("camoufox", "Camoufox"), ("brave", "Brave"),
                    ("chromium", "Chromium"), ("chrome", "Chrome")];
    let pref = chuck_runtime::setup::browser_pref(&s);
    use chuck_web::browser::{pick, Purpose};
    let browser = adw::ComboRow::builder().title("Browser").subtitle("Reads pages that need JavaScript, and checks the pages Chuck builds")
        .model(&gtk::StringList::new(&browsers.iter().map(|b| b.1).collect::<Vec<_>>())).build();
    // (which one it is: a Python is asked for its Camoufox, and that can take seconds)
    let (say, pref2) = (browser.clone(), pref.clone());
    crate::beside(move || match (pick(&pref2, Purpose::Read), pick(&pref2, Purpose::Check)) {
        (Ok(r), Ok(c)) if r == c => format!("{}) reads pages that need JavaScript or turn bots away, and checks \
            the pages Chuck builds", r.describe().replacen(" · ", " (", 1)),
        (Ok(r), Ok(c)) => format!("Reads blocked pages: {}. Checks the pages Chuck builds: {}", r.describe(), c.describe()),
        (Err(e), _) | (_, Err(e)) => e,
    }, move |t| say.set_subtitle(&md::escape(&t)));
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
    let voice_group = adw::PreferencesGroup::builder().title("Speaking")
        .description("Spoken and heard on this computer: nothing is uploaded.").build();
    let ear_group = adw::PreferencesGroup::builder().title("Listening")
        .description(&*crate::keys("Ctrl+M writes down what you say. Ctrl+T calls Chuck: talk whenever you like, also while he speaks or works.")).build();
    let get_group = adw::PreferencesGroup::new();
    let tts = adw::SwitchRow::builder().title("Read replies aloud")
        .active(s.map.get("tts").and_then(|v| v.as_bool()).unwrap_or(true)).build();
    let engines = [("auto", "The most natural"), ("kokoro", "Kokoro, natural"),
                   ("piper", "Piper"), ("espeak", "espeak-ng, robotic")];
    let engine = adw::ComboRow::builder().title("Engine")
        .model(&gtk::StringList::new(&engines.iter().map(|e| e.1).collect::<Vec<_>>())).build();
    engine.set_selected(engines.iter().position(|e| e.0 == vp.engine).unwrap_or(0) as u32);
    let voices = chuck_voice::speak::KOKORO_VOICES;
    let kvoice = adw::ComboRow::builder().title("Voice")
        .model(&gtk::StringList::new(&voices.iter().map(|v| v.1).collect::<Vec<_>>())).build();
    kvoice.set_selected(voices.iter().position(|v| v.0 == vp.kokoro_voice).unwrap_or(0) as u32);
    let speed = adw::SpinRow::with_range(0.5, 2.0, 0.05);
    speed.set_title("Speed");
    speed.set_subtitle("1 is quick and clear, 0.75 is unhurried");
    speed.set_digits(2);
    speed.set_value(vp.speed);
    let autosend = adw::SwitchRow::builder().title("Send what I say right away")
        .subtitle("Off: what you say lands in the box to check first")
        .active(s.map.get("voice_autosend").and_then(|v| v.as_bool()) == Some(true)).build();
    // how it would speak as this page has it
    let speaking: Rc<dyn Fn() -> chuck_voice::Prefs> = {
        let (engine, kvoice, speed) = (engine.clone(), kvoice.clone(), speed.clone());
        Rc::new(move || chuck_voice::Prefs {
            engine: engines[engine.selected() as usize].0.to_string(),
            kokoro_voice: voices[kvoice.selected() as usize].0.to_string(),
            speed: speed.value(),
            ..chuck_voice::Prefs::from(&Settings::load())
        })
    };
    let vstatus = adw::ActionRow::builder().title("In use").subtitle(md::escape(&voice.status(&vp))).build();
    vstatus.set_subtitle_lines(3);
    let test = gtk::Button::with_label("Test");
    test.add_css_class("pill-sm");
    test.set_valign(gtk::Align::Center);
    {
        let (voice, now, row) = (voice.clone(), speaking.clone(), vstatus.downgrade());
        test.connect_clicked(move |_| {
            let p = now();
            let n = voice.speak("This is how I sound. I pause where a sentence ends, and I don't where it doesn't. How is the speed?", &p);
            // (while nothing is heard yet it says what is going on, and in the end what went wrong)
            let (voice, row) = (voice.clone(), row.clone());
            glib::timeout_add_local(Duration::from_millis(150), move || {
                let Some(row) = row.upgrade() else { return glib::ControlFlow::Break };
                let on = voice.speaking(n);
                row.set_subtitle(&md::escape(&voice.doing().filter(|_| on).or_else(|| voice.trouble(n)).unwrap_or_else(|| voice.status(&p))));
                if on { glib::ControlFlow::Continue } else { glib::ControlFlow::Break }
            });
        });
    }
    vstatus.add_suffix(&test);
    // (the computer's own language first, then any European one, then each by name)
    let tongues: Rc<Vec<(String, String)>> = Rc::new({
        let own = chuck_voice::Ear::of(chuck_voice::listen::of_this_computer()).hears();
        let first = [(String::new(), format!("This computer's ({own})")), ("any".to_string(), "Any European language".to_string())];
        first.into_iter().chain(chuck_voice::listen::languages().into_iter().map(|(c, n)| (c.to_string(), n))).collect()
    });
    let tongue = adw::ComboRow::builder().title("Language you speak").enable_search(true)
        .expression(gtk::PropertyExpression::new(gtk::StringObject::static_type(), gtk::Expression::NONE, "string"))
        .model(&gtk::StringList::new(&tongues.iter().map(|t| t.1.as_str()).collect::<Vec<_>>())).build();
    let set = s.str("voice_language").unwrap_or("");
    tongue.set_selected(tongues.iter().position(|t| t.0 == set).unwrap_or(0) as u32);
    // the settings as this page has them
    let with_tongue: Rc<dyn Fn() -> Settings> = {
        let (tongue, tongues) = (tongue.clone(), tongues.clone());
        Rc::new(move || {
            let mut s = Settings::load();
            s.set("voice_language", tongues[tongue.selected() as usize].0.clone().into());
            s
        })
    };
    let lstatus = adw::ActionRow::builder().title("Microphone")
        .subtitle(md::escape(&chuck_voice::Ear::from(&s).status(s.str("mic_command").unwrap_or("")))).build();
    lstatus.set_subtitle_lines(2);
    // set up (or repair) the natural voice and voice input, here and now
    let setup = adw::ActionRow::builder().title("Natural voice and voice input")
        .subtitle("About 600 MB, once (more for some languages), all on this computer. Texts in other languages are read by voices of their own, \
            fetched the first time (about 65 MB each).").build();
    setup.set_subtitle_lines(3);
    let there = |s: &Settings| if chuck_voice::speak::kokoro_ready() && chuck_voice::Ear::from(s).ready() { "Repair" } else { "Set up" };
    let get = gtk::Button::with_label(there(&s));
    get.add_css_class("pill-sm");
    get.set_valign(gtk::Align::Center);
    {
        let (lstatus, get, now) = (lstatus.clone(), get.clone(), with_tongue.clone());
        tongue.connect_selected_notify(move |_| {
            let s = now();
            lstatus.set_subtitle(&md::escape(&chuck_voice::Ear::from(&s).status(s.str("mic_command").unwrap_or(""))));
            if get.is_sensitive() {
                get.set_label(there(&s));
            }
        });
    }
    {
        let (setup, vstatus, lstatus, voice) = (setup.clone(), vstatus.clone(), lstatus.clone(), voice.clone());
        get.connect_clicked(move |b| {
            b.set_sensitive(false);
            let ear = chuck_voice::Ear::from(&with_tongue());
            let with_tongue = with_tongue.clone();
            let (tx, rx) = std::sync::mpsc::channel::<Result<String, Vec<Result<String, String>>>>();
            std::thread::spawn(move || {
                let ptx = tx.clone();
                let said = chuck_voice::install::all(&ear, &|m| { let _ = ptx.send(Ok(m.chars().take(140).collect())); });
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
                            let s = with_tongue();
                            vstatus.set_subtitle(&md::escape(&voice.status(&chuck_voice::Prefs::from(&s))));
                            lstatus.set_subtitle(&md::escape(&chuck_voice::Ear::from(&s).status(s.str("mic_command").unwrap_or(""))));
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
    let veteran = veteran_row(&voice, &speaking, &vstatus, &kvoice, &engine);
    for r in [tts.upcast_ref::<gtk::Widget>(), kvoice.upcast_ref(), veteran.upcast_ref(), speed.upcast_ref(), engine.upcast_ref(), vstatus.upcast_ref()] {
        voice_group.add(r);
    }
    for r in [tongue.upcast_ref::<gtk::Widget>(), autosend.upcast_ref(), lstatus.upcast_ref()] {
        ear_group.add(r);
    }
    get_group.add(&setup);
    for g in [&voice_group, &ear_group, &get_group] {
        talk.add(g);
    }

    let tools = page("Tools", "tools", "plug");
    for g in servers::groups(shared) {
        tools.add(&g);
    }

    let look = look_page(&s);

    let about_page = page("About", "about", "info");
    let updates = adw::SwitchRow::builder().title("Look for new versions")
        .subtitle("A row on the left says when there is one, and a click puts it in")
        .active(s.map.get("check_updates").and_then(|v| v.as_bool()) != Some(false)).build();
    let about = adw::PreferencesGroup::new();
    let head = gtk::Box::new(gtk::Orientation::Vertical, 0);
    head.set_margin_bottom(6);
    let mark = gi(84);
    mark.set_halign(gtk::Align::Center);
    head.append(&mark);
    let version = match chuck_runtime::update::installed() {
        Some(h) => format!("Version {} ({})", env!("CARGO_PKG_VERSION"), &h[..8.min(h.len())]),
        None => format!("Version {}, built from source", env!("CARGO_PKG_VERSION")),
    };
    for (text, class, room) in [("Chuck", "about-name", 12), (version.as_str(), "about-line", 2), ("Free and open. Set in Inter and JetBrains Mono.", "about-line", 2)] {
        let l = label(text, &[class]);
        l.set_xalign(0.5);
        l.set_margin_top(room);
        head.append(&l);
    }
    let known = adw::PreferencesGroup::new();
    known.add(&head);
    about_page.add(&known);
    about.add(&updates);
    let debug_row = adw::SwitchRow::builder().title("Debug mode")
        .subtitle("Chuck notes whatever slows it down or goes wrong (/\u{2060}snags), for it to be fixed")
        .active(s.map.get("debug").and_then(|v| v.as_bool()) == Some(true)).build();
    about.add(&debug_row);
    let doctor = adw::ActionRow::builder().title("Does everything work?").subtitle("Checks the AI, the web, the sandbox, the voice").build();
    let run = side_button("Check Chuck");
    doctor.add_suffix(&run);
    about.add(&doctor);
    let trial = adw::ActionRow::builder().title("Is the AI good enough?").subtitle("It does twelve small jobs, and each is checked. Costs a few cents").build();
    let try_it = side_button("Try it out");
    trial.add_suffix(&try_it);
    about.add(&trial);
    let newest = adw::ActionRow::builder().title("Is this the newest Chuck?").subtitle("If not, the newest is put in").build();
    let look_now = side_button("Look now");
    newest.add_suffix(&look_now);
    about.add(&newest);
    about_page.add(&about);
    let along = adw::PreferencesGroup::builder().title("Another computer").build();
    let out = adw::ActionRow::builder().title("Take Chuck with you").subtitle("Settings, memory, conversations and all else you made of it, in one file").build();
    let pack = side_button("Pack it");
    out.add_suffix(&pack);
    along.add(&out);
    let back_in = adw::ActionRow::builder().title("Bring in a packed Chuck").subtitle("What is here already stays as it is").build();
    let bring = side_button("Bring in");
    back_in.add_suffix(&bring);
    along.add(&back_in);
    about_page.add(&along);

    let dialog = paged(&[&ai, &jobs, &skills, &devices, &web, &talk, &tools, &look, &about_page], at);
    for (b, cmd) in [(&run, "/doctor"), (&try_it, "/bench"), (&look_now, "/update")] {
        let (d2, sh2) = (dialog.clone(), shared.clone());
        b.connect_clicked(move |_| {
            d2.close();
            let sh = sh2.clone();
            crate::next(move || start(&sh, cmd.into()));
        });
    }
    for (b, f) in [(&pack, moving::pack as fn(&Shared)), (&bring, moving::bring)] {
        let (d2, sh2) = (dialog.clone(), shared.clone());
        b.connect_clicked(move |_| {
            // (what was changed here is saved as this closes, before anything is packed or comes in)
            d2.close();
            let sh = sh2.clone();
            crate::next(move || f(&sh));
        });
    }
    let sh = shared.clone();
    // (as it was when this was opened: what isn't touched here isn't written, whatever a terminal did to it since)
    let opened = s.clone();
    dialog.connect_closed(move |_| {
        let before = account::account(&Settings::load()).ok();
        let mut s = opened.clone();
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
        s.set("voice_language", tongues[tongue.selected() as usize].0.clone().into());
        let saved = s.save();
        if saved.is_ok() {
            s = Settings::load();
        }
        let mut st = sh.borrow_mut();
        if let Err(e) = saved {
            st.ui.status.set_label(&chuck_runtime::words::unnumbered(&format!("Settings weren't saved: {e}")));
        }
        let changed = account::account(&s).ok() != before;
        if changed || !matches!(&st.ai, Some(Ok(ai)) if setup::models(&s).main.is_empty() || ai.model == setup::models(&s).main) {
            load_models(&mut st);
        }
        st.refresh_header();
        let on = s.map.get("tts").and_then(|v| v.as_bool()).unwrap_or(tts.is_active());
        let speaker = st.ui.speaker.clone();
        drop(st);
        speaker.set_active(on);
    });
    let win = shared.borrow().ui.window.clone();
    dialog.present(Some(&win));
}
