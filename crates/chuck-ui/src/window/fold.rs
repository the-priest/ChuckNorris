//! Work that is over folds away: the answer stands right under the question,
//! and everything said and done for it is one click away, between the two.

use super::cards::{browser_card, render, step_row};
use super::*;

/// Fewer lines than this stay as they are.
const WORTH: usize = 4;

/// Was it said or done on the way (not asked, answered or shown to you)?
fn on_the_way(e: &Entry) -> bool {
    matches!(e, Entry::Lead { .. } | Entry::Did { .. } | Entry::Note { .. } | Entry::Act { .. } | Entry::Browser(_))
}

/// What you said, and what came of it.
#[derive(Debug, PartialEq)]
pub(super) struct Turn {
    /// Which entry is the answer.
    pub answer: usize,
    /// The ones that led to it.
    pub way: Vec<usize>,
    pub secs: u64,
    pub usd: f64,
}

impl Turn {
    /// The one that ends with the mark at `end`.
    pub fn ended(entries: &[Entry], end: usize) -> Option<Turn> {
        let Some(Entry::Worked { secs, usd }) = entries.get(end) else { return None };
        let from = entries[..end].iter().rposition(|e| matches!(e, Entry::User { .. } | Entry::Worked { .. })).map_or(0, |i| i + 1);
        let answer = from + entries[from..end].iter().rposition(|e| matches!(e, Entry::Lead { .. } | Entry::Card { .. }))?;
        Some(Turn { answer, way: (from..answer).filter(|i| on_the_way(&entries[*i])).collect(), secs: *secs, usd: *usd })
    }

    pub fn folds(&self) -> bool {
        self.way.len() >= WORTH
    }
}

/// The work that is folded in this conversation: (its first entry, its answer).
fn folded(entries: &[Entry]) -> Vec<Turn> {
    (0..entries.len()).filter_map(|i| Turn::ended(entries, i)).filter(Turn::folds).collect()
}

/// Where to begin so that about `n` parts are seen before the entry `to`,
/// and no folded work is cut in two.
pub(super) fn begin_at(entries: &[Entry], to: usize, n: usize) -> usize {
    let turns = folded(entries);
    let (mut at, mut seen) = (to, 0);
    while at > 0 && seen < n {
        at -= 1;
        if let Some(t) = turns.iter().find(|t| t.way.first().is_some_and(|f| *f <= at) && at < t.answer) {
            at = t.way[0];
        }
        seen += 1;
    }
    at
}

/// Is this reply the last word on what was asked? -> what it took, where that's known.
fn last_word(entries: &[Entry], at: usize, running: bool) -> Option<Option<(u64, f64)>> {
    if !matches!(entries.get(at), Some(Entry::Lead { .. })) {
        return None;
    }
    for e in &entries[at + 1..] {
        match e {
            Entry::Worked { secs, usd } => return Some(Some((*secs, *usd))),
            Entry::Note { .. } => {}
            Entry::User { .. } => return Some(None),
            _ => return None,
        }
    }
    (!running).then_some(None)
}

/// "39 s", "2 min", "1 h 5 min".
pub(super) fn time(secs: u64) -> String {
    match secs {
        0..60 => format!("{} s", secs.max(1)),
        60..3600 => format!("{} min", secs / 60),
        _ => format!("{} h {} min", secs / 3600, secs % 3600 / 60),
    }
}

/// An answer as it is shown. One from before 19.9 may still hold commands nobody could read: they are no words.
pub(super) fn as_words(text: &str) -> std::borrow::Cow<'_, str> {
    if chuck_tools::native_tool_markup(text) { chuck_runtime::agent::without_dead_calls(text).into() } else { text.into() }
}

/// One part of folded work, as it is seen when that is opened.
pub(super) fn part(e: &Entry) -> Option<gtk::Widget> {
    match e {
        Entry::Lead { text, .. } if chuck_tools::close_up(text).is_empty() => None,
        Entry::Lead { text, .. } => {
            let b = render(&as_words(text));
            b.add_css_class("work-said");
            Some(b.upcast())
        }
        Entry::Browser(b) => Some(browser_card(b).upcast()),
        _ => step_row(e).map(|w| w.upcast()),
    }
}

impl State {
    /// What was asked has its answer: what led to it folds away.
    pub(super) fn turn_over(&mut self, secs: u64, usd: f64) {
        self.record(Entry::Worked { secs, usd });
        let Some(t) = Turn::ended(&self.saved.entries, self.saved.entries.len() - 1) else { return };
        self.last_words(t.answer, Some((secs, usd)));
        // (not while you're reading it)
        if !t.folds() || !(self.follow.get() || self.behind) {
            return;
        }
        // (its question may have left the screen while it worked: it comes back)
        if self.drawn.front().is_some_and(|d| d.1 >= t.way[0]) {
            self.redraw();
            return;
        }
        let of_it = |(w, at): &(gtk::Widget, usize)| t.way.contains(at) || (w.has_css_class("lane") && (t.way[0]..t.answer).contains(at));
        let Some(first) = self.drawn.iter().position(of_it) else { return };
        // (how long it took stands in the line above it now)
        if let Some(meta) = self.drawn.iter().find(|d| d.1 == t.answer && d.0.has_css_class("finished")).and_then(|d| d.0.first_child()?.last_child()).and_downcast::<gtk::Label>() {
            meta.set_label(&fmt_usd(usd));
        }
        let above = self.drawn[first].0.prev_sibling();
        for (w, _) in self.drawn.iter().filter(|d| of_it(d)) {
            if w.parent().as_ref() == Some(self.ui.transcript.upcast_ref()) {
                self.ui.transcript.remove(w);
            }
        }
        self.drawn.retain(|d| !of_it(d));
        let row = self.work(&t);
        self.ui.transcript.insert_child_after(&row, above.as_ref());
        self.drawn.insert(first, (row.upcast(), t.way[0]));
    }

    /// The line that stands for it, and opens it.
    fn work(&self, t: &Turn) -> gtk::Box {
        let col = gtk::Box::new(gtk::Orientation::Vertical, 0);
        col.add_css_class("lane");
        let steps = t.way.iter().filter(|i| matches!(self.saved.entries.get(**i), Some(Entry::Did { tool, .. }) if tool != "thought")).count();
        let what = match steps { 0 => String::new(), 1 => " · 1 step".into(), n => format!(" · {n} steps") };
        let e = Unfold::new(&format!("Worked for {}{what}", time(t.secs)));
        e.add_css_class("lane-older");
        let inner = gtk::Box::new(gtk::Orientation::Vertical, 1);
        inner.add_css_class("work-in");
        e.set_child(&inner);
        if let Some(go) = self.go.clone() {
            let way = Rc::new(t.way.clone());
            // (drawn when it's opened: most never are)
            let i2 = inner.clone();
            e.connect_expanded_notify(move |x| {
                stay(x);
                if x.is_expanded() && i2.first_child().is_none() {
                    go(Do::Open(i2.clone(), way.clone()));
                }
            });
            e.connect_shut(move |_| crate::panel::clear(&inner));
        }
        col.append(&e);
        // what you were to know stays in sight
        for i in &t.way {
            if let Some(n @ Entry::Note { kind, .. }) = self.saved.entries.get(*i) {
                if kind == "warn" {
                    step_row(n).iter().for_each(|w| col.append(w));
                }
            }
        }
        col
    }

    /// What can be done with an answer, under it, and what it took.
    fn last_words(&mut self, at: usize, took: Option<(u64, f64)>) {
        let Some(Entry::Lead { text, model }) = self.saved.entries.get(at) else { return };
        let Some(row) = self.drawn.iter().rev().find(|d| d.1 == at).and_then(|d| d.0.downcast_ref::<gtk::Grid>()) else { return };
        if row.child_at(0, 1).is_some() {
            return;
        }
        let foot = super::cards::tools(self, text);
        foot.add_css_class("under-answer");
        if let Some((secs, usd)) = took {
            // (folded work says itself how long it took)
            let folds = self.saved.entries.iter().enumerate().skip(at).find_map(|(i, _)| Turn::ended(&self.saved.entries, i)).is_some_and(|t| t.folds());
            let l = label(&if folds { fmt_usd(usd) } else { format!("{} · {}", time(secs), fmt_usd(usd)) }, &["foot-took"]);
            l.set_wrap(false);
            l.set_tooltip_text(Some(&format!("What it took{}", if model.is_empty() { String::new() } else { format!(" with {model}") })));
            foot.append(&l);
        }
        row.attach(&foot, 0, 1, 1, 1);
    }

    /// Draw what is kept, from one entry up to another.
    pub(super) fn draw_kept(&mut self, from: usize, to: usize) {
        let turns = folded(&self.saved.entries);
        for i in from..to {
            self.drawing = Some(i);
            match turns.iter().find(|t| t.way.contains(&i)) {
                Some(t) if t.way[0] == i || i == from => {
                    let row = self.work(t);
                    self.append(&row);
                    self.lane = None;
                }
                Some(_) => {}
                None => {
                    let e = self.saved.entries[i].clone();
                    self.draw(&e);
                    if let Some(took) = last_word(&self.saved.entries, i, self.running.is_some()) {
                        self.last_words(i, took);
                    }
                }
            }
        }
        self.drawing = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(t: &str) -> Entry {
        Entry::Lead { text: t.into(), model: String::new() }
    }
    fn did() -> Entry {
        Entry::Did { tool: "bash".into(), arg: "ls".into(), ok: true, summary: "exit 0".into(), out: String::new() }
    }
    fn asked() -> Entry {
        Entry::User { text: "do it".into() }
    }
    fn done() -> Entry {
        Entry::Card { kind: "Done".into(), class: "done-card".into(), text: "ok".into(), opens: vec![] }
    }
    const WORKED: Entry = Entry::Worked { secs: 75, usd: 0.01 };

    #[test]
    fn what_led_to_an_answer_folds_and_what_was_asked_and_answered_doesnt() {
        let steer = Entry::Steer { text: "faster".into() };
        let e = vec![asked(), said("a"), did(), steer, did(), said("b"), done(), WORKED, asked(), did(), said("short"), WORKED, asked(), did(), did(), did(), said("so"), did()];
        let t = Turn::ended(&e, 7).unwrap();
        assert_eq!((t.answer, t.way.as_slice(), t.secs), (6, &[1, 2, 4, 5][..], 75));
        assert!(t.folds());
        let short = Turn::ended(&e, 11).unwrap();
        assert_eq!((short.answer, short.folds()), (10, false));
        assert_eq!(Turn::ended(&e, 3), None);
        // the last words of each turn; not those of one that is still at work
        assert_eq!((0..e.len()).filter(|i| last_word(&e, *i, true).is_some()).collect::<Vec<_>>(), [10]);
        assert_eq!(last_word(&e, 10, false), Some(Some((75, 0.01))));
        assert_eq!((last_word(&e[..11], 10, true), last_word(&e[..11], 10, false)), (None, Some(None)));
        // folded work counts as one, and is never cut in two
        assert_eq!(begin_at(&e, 7, 2), 1);
        assert_eq!(begin_at(&e, 8, 3), 1);
        assert_eq!(begin_at(&e, 8, 4), 0);
        assert_eq!((begin_at(&e, 5, 1), begin_at(&e, 0, 5)), (1, 0));
    }

    #[test]
    fn how_long_it_took() {
        assert_eq!([0, 59, 60, 3599, 3960].map(time), ["1 s", "59 s", "1 min", "59 min", "1 h 6 min"]);
    }
}
