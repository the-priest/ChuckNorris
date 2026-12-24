//! "Plan it first": each message is only planned, and the plan stands there as a card, until you say yes to it.
//! (That nothing is changed meanwhile, the runtime sees to: `chuck_runtime::plan`.)

use super::*;
use chuck_runtime::plan;

pub(super) const CARD: &str = "plan-card";

impl State {
    /// The plan that waits for a yes: nothing was asked or done after it. (Looking something up, like `/cost`, is neither.)
    pub(super) fn plan_here(&self) -> Option<&str> {
        for e in self.saved.entries.iter().rev() {
            match e {
                Entry::Card { class, text, .. } if class == CARD => return Some(text),
                Entry::Card { class, .. } if class == "done-card" => return None,
                Entry::User { text } if !slash::known(text) => return None,
                Entry::Lead { .. } | Entry::Paused { .. } => return None,
                _ => {}
            }
        }
        None
    }

    /// From now on: planned first, or done at once.
    pub(super) fn plan_first(&mut self, on: bool) {
        if self.saved.plan_first != on {
            self.saved.plan_first = on;
            self.unsaved |= !self.saved.empty();
        }
        if !on {
            self.saved.planned.clear();
        }
        self.plan_chip();
    }

    /// The button says how it is.
    pub(super) fn plan_chip(&self) {
        if self.behind {
            return;
        }
        let on = self.saved.plan_first;
        self.ui.plan.set_active(on);
        self.ui.plan_word.set_reveal_child(on);
        self.ui.plan.set_tooltip_text(Some(if on { "It plans first, and changes nothing until you say yes. Click to have things done at once (Alt+P)" } else {
            "Plan first: it says how it would do it, and changes nothing until you say yes (Alt+P)" }));
        self.what_to_type();
    }

    /// What the empty box says.
    pub(super) fn what_to_type(&self) {
        if self.behind {
            return;
        }
        self.ui.hint.set_label(match (&self.running, self.plan_here().is_some(), self.saved.plan_first) {
            (Some(_), _, _) => "Add something, or change its mind",
            (None, true, _) => "Say what should be different, or: do it",
            (None, _, true) => "Describe the job: Chuck plans it first",
            _ => "Describe the job, or ask a question",
        });
    }

    /// The job, when `text` is a yes to the plan that is here.
    pub(super) fn said_to_plan(&mut self, text: &str, pictures: bool) -> Option<String> {
        let go = self.plan_here().filter(|_| !pictures && plan::approved(text)).map(|p| plan::go(&self.saved.planned, p, text))?;
        self.plan_first(false);
        Some(go)
    }

    /// This is planned: what the plan is for, all of it.
    pub(super) fn plans_too(&mut self, text: &str) {
        let was = &mut self.saved.planned;
        *was = if was.is_empty() { text.to_string() } else { format!("{was}\n\n{text}") };
    }

    /// Something else came after the plan: its card doesn't ask any more.
    pub(super) fn settle_plan(&self) {
        let mut row = self.ui.transcript.first_child();
        while let Some(w) = row {
            if let Some(foot) = w.last_child().filter(|f| f.has_css_class("plan-goes")) {
                foot.set_visible(false);
                w.add_css_class("settled");
            }
            row = w.next_sibling();
        }
    }
}

/// The button beside the others: a picture, and its word while it is on.
pub(super) fn button() -> (gtk::ToggleButton, gtk::Revealer) {
    let l = label("Plan", &["chip-text"]);
    l.set_wrap(false);
    l.set_margin_start(7);
    let word = gtk::Revealer::builder().child(&l).transition_type(gtk::RevealerTransitionType::SlideRight).transition_duration(180).build();
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    row.append(&crate::icons::image("plan"));
    row.append(&word);
    let b = gtk::ToggleButton::builder().child(&row).valign(gtk::Align::Center).build();
    b.add_css_class("flat");
    b.add_css_class("planbtn");
    b.update_property(&[gtk::accessible::Property::Label("Plan first")]);
    (b, word)
}

/// The other way round than it was: the button, the key and `/plan` alone.
pub(super) fn turn(shared: &Shared) {
    let mut st = shared.borrow_mut();
    let on = !st.saved.plan_first;
    st.plan_first(on);
    st.ui.input.grab_focus();
}
