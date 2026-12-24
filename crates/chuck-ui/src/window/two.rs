//! Settings › AI, the second one: whose it is, which model, and what it is for.

use super::settings::{side_button, Save};
use super::*;
use chuck_model::PROVIDERS;
use chuck_runtime::account;

/// A list of models to choose from. "" is the first: left to Chuck.
#[derive(Clone)]
pub(super) struct Pick {
    pub(super) row: adw::ComboRow,
    known: Rc<RefCell<Vec<String>>>,
    /// Whose they are (for the price), and the one Chuck would take.
    of: Rc<RefCell<(Option<account::Account>, String)>>,
}

impl Pick {
    pub(super) fn new(title: &str) -> Pick {
        let row = adw::ComboRow::builder().title(title).enable_search(true).build();
        row.set_expression(Some(gtk::PropertyExpression::new(gtk::StringObject::static_type(), gtk::Expression::NONE, "string")));
        let p = Pick { row, known: Rc::default(), of: Rc::default() };
        let (known, of) = (p.known.clone(), p.of.clone());
        p.row.connect_selected_notify(move |r| {
            let m = known.borrow().get(r.selected() as usize).cloned().unwrap_or_default();
            let of = of.borrow();
            // (the name of the one it comes to stands here in full: the list beside it is narrow)
            let name = if m.is_empty() { of.1.as_str() } else { "" };
            let price = of.0.as_ref().and_then(|a| a.price(if m.is_empty() { &of.1 } else { &m }));
            r.set_subtitle(&md::escape(&[Some(name.to_string()).filter(|n| !n.is_empty()), price].into_iter().flatten().collect::<Vec<_>>().join(" · ")));
        });
        p
    }

    /// `picked`: the one the user wants; `best`: what Chuck would take; `live`: all there are.
    pub(super) fn fill(&self, of: Option<account::Account>, picked: &str, best: &str, live: &[String]) {
        *self.of.borrow_mut() = (of, best.to_string());
        let mut l = vec![String::new()];
        if !picked.is_empty() && !live.iter().any(|m| m == picked) {
            l.push(picked.to_string());
        }
        l.extend(live.iter().cloned());
        let shown: Vec<String> = l.iter().map(|m| if !m.is_empty() { m.clone() } else { "Chuck chooses the best".into() }).collect();
        let at = l.iter().position(|m| m == picked).unwrap_or(0) as u32;
        *self.known.borrow_mut() = l;
        self.row.set_model(Some(&gtk::StringList::new(&shown.iter().map(String::as_str).collect::<Vec<_>>())));
        self.row.set_selected(at);
        self.row.notify("selected");
    }

    pub(super) fn chosen(&self) -> Option<String> {
        self.known.borrow().get(self.row.selected() as usize).cloned()
    }
}

/// `edited`: the keys and addresses as they are being typed, shared with the first one's group. `first`: which service
/// is chosen there. -> the group, what to do with it when Settings closes, and what looks again (the first was changed).
pub(super) fn second_group(s: &Settings, edited: &Rc<RefCell<Settings>>, first: &adw::ComboRow) -> (adw::PreferencesGroup, Save, Rc<dyn Fn()>) {
    let group = adw::PreferencesGroup::builder().title("A second AI")
        .description("If you like. It takes over while the first can't answer, and is asked for advice when the first gets stuck. Before that it is \
            told nothing and costs nothing; then it reads what the job has read.").build();
    let names: Vec<&str> = std::iter::once("None").chain(PROVIDERS.iter().map(|p| p.name)).collect();
    let which = adw::ComboRow::builder().title("Service").model(&gtk::StringList::new(&names)).build();
    which.set_subtitle_lines(2);
    let key = adw::PasswordEntryRow::builder().title("API key").build();
    let base = adw::EntryRow::builder().title("Address (empty: the usual one)").build();
    let state = adw::ActionRow::builder().title("Connection").build();
    state.set_subtitle_lines(4);
    let test = side_button("Connect");
    state.add_suffix(&test);
    let model = Pick::new("Model");
    let on = |k: &str| s.map.get(k).and_then(|v| v.as_bool()) != Some(false);
    let goes = adw::SwitchRow::builder().title("Takes over").subtitle("The first one's service is down, the account is empty or the key no longer good: the job goes on")
        .active(on("second_goes_on")).build();
    let tells = adw::SwitchRow::builder().title("Gives advice").subtitle("The first one gets nowhere, or wants its work checked: this one looks at it with fresh eyes")
        .active(on("second_advises")).build();
    for r in [which.upcast_ref::<gtk::Widget>(), key.upcast_ref(), base.upcast_ref(), state.upcast_ref(), model.row.upcast_ref(), goes.upcast_ref(), tells.upcast_ref()] {
        group.add(r);
    }
    let of = |w: &adw::ComboRow| (w.selected() as usize).checked_sub(1).and_then(|i| PROVIDERS.get(i));
    let filling = Rc::new(Cell::new(false));
    // (an answer for one that is no longer chosen is late)
    let turn = Rc::new(Cell::new(0u32));

    // the settings as they would be with this one
    let with: Rc<dyn Fn() -> Settings> = {
        let (which, edited, first, model) = (which.clone(), edited.clone(), first.clone(), model.clone());
        Rc::new(move || {
            let mut s = edited.borrow().clone();
            s.set("provider", PROVIDERS[first.selected() as usize].id.into());
            s.set("second_service", of(&which).map_or("", |p| p.id).into());
            s.set("second_model", model.chosen().unwrap_or_default().into());
            s
        })
    };
    let ask: Rc<dyn Fn()> = {
        let (which, state, test, model, with, turn) = (which.clone(), state.clone(), test.clone(), model.clone(), with.clone(), turn.clone());
        Rc::new(move || {
            let Some(p) = of(&which) else { return };
            turn.set(turn.get() + 1);
            let mine = turn.get();
            state.set_subtitle(&format!("Asking {}…", md::escape(p.name)));
            test.set_sensitive(false);
            let s = with();
            let (state, test, model, with, turn) = (state.clone(), test.clone(), model.clone(), with.clone(), turn.clone());
            crate::beside(move || account::account_of(&s, p).and_then(|a| {
                let live = a.check(&s)?;
                let mut one = s.clone();
                one.set("provider", p.id.into());
                account::put(&mut one, p.id, "model", "");
                let mut m = setup::models(&one);
                setup::settle(&mut m, &a, &live)?;
                Ok((a, m.main, live))
            }), move |r| {
                if turn.get() != mine {
                    return;
                }
                test.set_sensitive(true);
                match r {
                    Err(e) => state.set_subtitle(&md::escape(&e)),
                    Ok((a, best, live)) => {
                        model.fill(Some(a), &model.chosen().unwrap_or_default(), &best, &live);
                        state.set_subtitle(&md::escape(&setup::second(&with()).map_or_else(|e| capital(&e), |_| format!("Connected · {} models", live.len()))));
                    }
                }
            });
        })
    };
    let show: Rc<dyn Fn()> = {
        let (which, key, base, state, edited, filling, first, ask, test, turn) = (which.clone(), key.clone(), base.clone(), state.clone(), edited.clone(), filling.clone(),
                                                                                      first.clone(), ask.clone(), test.clone(), turn.clone());
        let rest: Vec<gtk::Widget> = vec![state.clone().upcast(), model.row.clone().upcast(), goes.clone().upcast(), tells.clone().upcast()];
        Rc::new(move || {
            turn.set(turn.get() + 1);
            test.set_sensitive(true);
            let p = of(&which);
            rest.iter().for_each(|w| w.set_visible(p.is_some()));
            which.set_subtitle(&p.map_or(String::new(), |p| md::escape(&capital(p.about))));
            let same = p.is_some_and(|p| p.id == PROVIDERS[first.selected() as usize].id);
            key.set_visible(p.is_some_and(|p| !same && (p.needs_key() || p.id == "custom")));
            base.set_visible(p.is_some_and(|p| !same && !p.needs_key()));
            let Some(p) = p else { return };
            let there = {
                let e = edited.borrow();
                filling.set(true);
                key.set_text(&account::get(&e, p.id, "key").unwrap_or_default());
                base.set_text(&account::get(&e, p.id, "base").unwrap_or_default());
                filling.set(false);
                account::account_of(&e, p)
            };
            match there {
                Ok(_) => ask(),
                Err(_) if p.needs_key() => state.set_subtitle(&format!("No key yet. <a href=\"{k}\">Make one here</a>, paste it above and press Connect", k = md::escape(p.keys))),
                Err(e) => state.set_subtitle(&md::escape(&e)),
            }
        })
    };
    for (row, field) in [(key.upcast_ref::<gtk::Editable>().clone(), "key"), (base.upcast_ref::<gtk::Editable>().clone(), "base")] {
        let (w2, e2, f2) = (which.clone(), edited.clone(), filling.clone());
        row.connect_changed(move |k| if let Some(p) = of(&w2).filter(|_| !f2.get()) { account::put(&mut e2.borrow_mut(), p.id, field, &k.text()) });
    }
    let a2 = ask.clone();
    test.connect_clicked(move |_| a2());
    // another model may be the same as the first one's, or no longer
    let (st2, with2) = (state.clone(), with.clone());
    model.row.connect_selected_notify(move |r| {
        if r.model().is_some_and(|m| m.n_items() > 1) {
            if let Err(e) = setup::second(&with2()) {
                st2.set_subtitle(&md::escape(&capital(&e)));
            } else if st2.subtitle().is_some_and(|t| t.starts_with("The second AI is the same")) {
                st2.set_subtitle("Connected");
            }
        }
    });
    let was = s.str("second_service").and_then(|id| PROVIDERS.iter().position(|p| p.id == id)).map_or(0, |i| i + 1);
    model.fill(None, s.str("second_model").unwrap_or(""), "", &[]);
    which.set_selected(was as u32);
    show();
    let (sh2, m2) = (show.clone(), model.clone());
    which.connect_selected_notify(move |_| {
        m2.fill(None, "", "", &[]);
        sh2();
    });
    let save = {
        let (which, model) = (which.clone(), model.clone());
        move |s: &mut Settings| {
            let p = of(&which);
            // looking at a service without a key for it isn't choosing it
            if p.is_some_and(|p| account::account_of(s, p).is_err()) && which.selected() as usize != was {
                return;
            }
            for (k, v) in [("second_service", p.map_or("", |p| p.id).to_string()), ("second_model", p.and_then(|_| model.chosen()).unwrap_or_default())] {
                if v.is_empty() { s.map.remove(k); } else { s.set(k, v.into()); }
            }
            for (k, r) in [("second_goes_on", &goes), ("second_advises", &tells)] {
                if r.is_active() { s.map.remove(k); } else { s.set(k, false.into()); }
            }
        }
    };
    (group, Box::new(save), show)
}
