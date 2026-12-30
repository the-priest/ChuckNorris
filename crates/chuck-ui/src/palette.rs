//! The command palette (Ctrl+P): every action Chuck has, found by typing.
//! A title that starts with what you typed beats one that contains it,
//! which beats one whose words you typed out of order, which beats one
//! whose letters merely appear in order ("nwc" finds "New conversation").
//! The matching is a port of the Python app's palette.py.

use adw::prelude::*;
use gtk::{gdk, glib};

/// One action.
pub struct Item {
    pub title: String,
    pub group: &'static str,
    pub keywords: String,
    pub shortcut: &'static str,
    /// A conversation: how long ago it was ("": something else).
    pub when: String,
    pub run: Box<dyn Fn()>,
}

pub const GROUPS: &[&str] = &["Conversations", "Chat", "Computer", "Project", "Voice", "View", "Settings", "Skills"];

/// How well `query` matches: 0 (not at all) to about 1000.
pub fn score(query: &str, title: &str, group: &str, keywords: &str) -> i64 {
    let q = query.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    if q.is_empty() {
        return 1;
    }
    let title = title.to_lowercase();
    let hay = format!("{title} {} {}", group.to_lowercase(), keywords.to_lowercase());
    let tl = title.chars().count() as i64;
    if title.starts_with(&q) {
        return 1000 - tl;
    }
    let words: Vec<&str> = title.split(|c: char| !(c.is_ascii_alphanumeric() || c == '/')).filter(|w| !w.is_empty()).collect();
    if words.iter().any(|w| w.starts_with(&q)) {
        return 900 - tl;
    }
    if let Some(i) = title.find(&q) {
        return 800 - title[..i].chars().count() as i64 - tl / 4;
    }
    let hl = hay.chars().count() as i64;
    if hay.contains(&q) {
        return 700 - hl / 8;
    }
    let parts: Vec<&str> = q.split(' ').collect();
    if parts.len() > 1 && parts.iter().all(|p| hay.contains(p)) {
        return 600 - hl / 8;
    }
    // the letters in order, in the title (a few gaps are fine)
    let tc: Vec<char> = title.chars().collect();
    let (mut pos, mut gaps) = (0usize, 0i64);
    for ch in q.chars().filter(|c| *c != ' ') {
        let Some(j) = tc[pos..].iter().position(|c| *c == ch) else { return 0 };
        gaps += j as i64;
        pos += j + 1;
    }
    (400 - gaps * 8 - tl / 4).max(1)
}

/// Indexes of the matching items, best first; with no query, all in group order.
pub fn rank<K: AsRef<str>>(items: &[(String, &str, K)], query: &str) -> Vec<usize> {
    if query.trim().is_empty() {
        let mut all: Vec<usize> = (0..items.len()).collect();
        // (the last ones, to go back and forth: the others are found by typing)
        let mut talks = 0;
        all.retain(|&i| items[i].1 != "Conversations" || { talks += 1; talks <= 5 });
        all.sort_by_key(|&i| (GROUPS.iter().position(|g| *g == items[i].1).unwrap_or(GROUPS.len()), i));
        return all;
    }
    let mut hits: Vec<(i64, usize)> = items.iter().enumerate()
        .map(|(i, (t, g, k))| (score(query, t, g, k.as_ref()), i)).filter(|(s, _)| *s > 0).collect();
    // (letters that merely appear in order are a guess: only where nothing has the word)
    if hits.iter().any(|h| h.0 > 400) {
        hits.retain(|h| h.0 > 400);
    }
    // (of two that fit as well: a command, then a conversation, then a skill)
    hits.iter_mut().for_each(|h| h.0 -= match items[h.1].1 { "Skills" => 250, "Conversations" => 100, _ => 0 });
    hits.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    hits.into_iter().map(|(_, i)| i).collect()
}

/// The picture beside a command.
fn icon(i: &Item) -> &'static str {
    let named = [("New conv", "new"), ("Find a conv", "search"), ("Give this", "pencil"), ("All settings", "settings"), ("Stop", "stop"), ("Keep going", "play"), ("Save", "page"), ("Check this", "pulse"), ("Fix", "wrench"), ("Connect a phone", "phone"), ("What Chuck may", "shield"),
                 ("Remind", "bell"), ("Watch", "eye"), ("Schedule", "clock"), ("Work in", "folder"), ("Work on", "computer"), ("Undo", "undo"), ("See every", "code"), ("Talk", "talk"), ("Say it", "mic"),
                 ("Read replies", "speaker"), ("Show or hide", "panel"), ("Bigger", "plus"), ("Smaller", "minus"), ("Dark, light", "palette"), ("Choose the AI", "spark"), ("Connect an AI", "key"), ("Limits", "shield"), ("Voice", "mic"), ("More tools", "plug"),
                 ("What was spent", "list"), ("Does everything", "check"), ("Try the AI", "pulse"), ("Update", "history"), ("Every command", "question"), ("Ask Chuck", "send"),
                 ("Plan first", "plan"), ("Go on in a copy", "branch"), ("How hard", "flag"), ("His pers", "chat"), ("A second AI", "people"), ("Skills", "book"), ("Take Chuck", "expand"), ("Bring in", "save")];
    if i.group == "Skills" {
        return "book";
    }
    if i.group == "Conversations" {
        return "chat";
    }
    named.iter().find(|n| i.title.starts_with(n.0)).map_or("right", |n| n.1)
}

/// Show the palette over `parent`. What is no command can be asked: `ask`.
pub fn show(parent: &impl IsA<gtk::Widget>, items: Vec<Item>, query: &str, ask: impl Fn(&str) + 'static) {
    let dialog = adw::Dialog::builder().title("Commands").content_width(600).content_height(480).build();
    let col = gtk::Box::new(gtk::Orientation::Vertical, 0);
    col.add_css_class("palette");
    let entry = gtk::SearchEntry::builder().placeholder_text("A conversation, a command, a setting").hexpand(true).build();
    entry.add_css_class("palette-entry");
    col.append(&entry);
    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Browse).build();
    list.add_css_class("palette-list");
    // (the mark is behind the command, not behind the heading over it)
    let marked = crate::motion::Marked::new(&list, 10.0, |l| std::iter::successors(l.downcast_ref::<gtk::ListBox>()?.selected_row()?.child(), |c| c.last_child()).find(|c| c.has_css_class("palette-row")));
    let scroll = gtk::ScrolledWindow::builder().vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).child(&marked).build();
    scroll.add_css_class("fades-dialog");
    list.set_adjustment(Some(&scroll.vadjustment()));
    col.append(&scroll);
    dialog.set_child(Some(&col));
    let items = std::rc::Rc::new(items);
    let ask = std::rc::Rc::new(ask);
    let keys: Vec<(String, &str, String)> = items.iter().map(|i| (i.title.clone(), i.group, i.keywords.clone())).collect();
    // (None: ask Chuck what was typed)
    let shown = std::rc::Rc::new(std::cell::RefCell::new(Vec::<Option<usize>>::new()));
    let fill = {
        let (list, items, shown, scroll) = (list.clone(), items.clone(), shown.clone(), scroll.clone());
        move |q: &str| {
            while let Some(c) = list.first_child() {
                list.remove(&c);
            }
            let words = |t: &str, class: &str| {
                let l = gtk::Label::builder().label(t).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).build();
                l.add_css_class(class);
                l
            };
            let mut order: Vec<Option<usize>> = rank(&keys, q).into_iter().map(Some).collect();
            if order.is_empty() {
                order.push(None);
            }
            let mut group = "";
            for i in &order {
                let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
                let (pic, title, key, of, when) = match i.map(|i| &items[i]) {
                    Some(it) => (icon(it), it.title.clone(), it.shortcut, it.group, it.when.as_str()),
                    None => ("send", format!("Ask Chuck: {}", crate::shown(q.trim())), "", "", ""),
                };
                row.append(&crate::icons::image(pic));
                let t = words(&title, "palette-title");
                t.set_hexpand(true);
                row.append(&t);
                if !key.is_empty() {
                    row.append(&words(&crate::keys(key), "key"));
                } else if !when.is_empty() {
                    row.append(&words(when, "palette-group"));
                } else if !q.trim().is_empty() {
                    row.append(&words(of, "palette-group"));
                }
                let r = gtk::ListBoxRow::builder().child(&row).build();
                // (everything there is stands under its headings)
                if q.trim().is_empty() && of != group {
                    group = of;
                    let with_head = gtk::Box::new(gtk::Orientation::Vertical, 0);
                    with_head.append(&words(of, "palette-head"));
                    r.set_child(None::<&gtk::Widget>);
                    with_head.append(&row);
                    r.set_child(Some(&with_head));
                    r.add_css_class("first-of-group");
                }
                row.add_css_class("palette-row");
                list.append(&r);
            }
            if let Some(first) = list.row_at_index(0) {
                list.select_row(Some(&first));
            }
            scroll.vadjustment().set_value(0.0);
            *shown.borrow_mut() = order;
        }
    };
    fill("");
    let go = {
        let (items, shown, dialog, entry) = (items.clone(), shown.clone(), dialog.clone(), entry.clone());
        move |idx: usize| {
            let Some(&i) = shown.borrow().get(idx) else { return };
            let typed = entry.text().trim().to_string();
            if i.is_none() && typed.is_empty() {
                return;
            }
            dialog.close();
            let (items, ask) = (items.clone(), ask.clone());
            // after the dialog is gone: an action may open another one
            crate::next(move || match i { Some(i) => (items[i].run)(), None => ask(&typed) });
        }
    };
    let f2 = fill.clone();
    entry.connect_search_changed(move |e| f2(&e.text()));
    let (g1, l1) = (go.clone(), list.clone());
    entry.connect_activate(move |e| {
        // (typed and sent faster than it is looked for)
        fill(&e.text());
        g1(l1.selected_row().map_or(0, |r| r.index().max(0) as usize));
    });
    let g2 = go.clone();
    list.connect_row_activated(move |_, r| g2(r.index().max(0) as usize));
    // arrows move through the list while typing goes on
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let l2 = list.clone();
    keys.connect_key_pressed(move |_, key, _, _| {
        let step = match key {
            gdk::Key::Down => 1,
            gdk::Key::Up => -1,
            gdk::Key::Page_Down => 8,
            gdk::Key::Page_Up => -8,
            _ => return glib::Propagation::Proceed,
        };
        let last = std::iter::successors(l2.first_child(), |c| c.next_sibling()).count() as i32 - 1;
        let cur = l2.selected_row().map_or(-1, |r| r.index());
        if let Some(r) = l2.row_at_index((cur + step).clamp(0, last.max(0))) {
            l2.select_row(Some(&r));
            if let Some(b) = r.compute_bounds(&l2) {
                scroll.vadjustment().clamp_page(b.y() as f64 - 8.0, (b.y() + b.height()) as f64 + 8.0);
            }
        }
        glib::Propagation::Stop
    });
    entry.add_controller(keys);
    // (Esc closes it, whatever was typed)
    let d = dialog.clone();
    entry.connect_stop_search(move |_| crate::shut(d.upcast_ref()));
    dialog.present(Some(parent));
    entry.set_text(query);
    entry.grab_focus();
    entry.set_position(-1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranking_like_the_python_app() {
        let items: Vec<(String, &str, &str)> = vec![
            ("New conversation".into(), "Chat", "clear fresh"),
            ("Settings".into(), "Settings", "preferences key budget"),
            ("/doctor: check everything".into(), "Computer", "health diagnose"),
            ("Switch to Chat".into(), "Chat", "mode answer"),
            ("Undo the last job".into(), "Project", "rewind revert"),
        ];
        assert_eq!(rank(&items, "set")[0], 1, "a title that starts with it");
        assert_eq!(rank(&items, "doc")[0], 2, "a word that starts with it");
        assert_eq!(rank(&items, "rewind")[0], 4, "keywords count");
        assert_eq!(rank(&items, "nwc")[0], 0, "letters in order");
        assert!(rank(&items, "zzz").is_empty());
        assert_eq!(rank(&items, "").len(), 5);
        let both: Vec<(String, &str, &str)> = vec![("Docker and containers".into(), "Skills", ""), ("Does everything Chuck needs work?".into(), "Settings", ""), ("Letters that matter".into(), "Skills", "")];
        assert_eq!((rank(&both, "do"), rank(&both, "docker")), (vec![1, 0], vec![0]), "commands before skills, and a skill is found by its name");
        let mut talks: Vec<(String, &str, &str)> = (0..8).map(|i| (format!("Tax papers {i}"), "Conversations", "")).collect();
        talks.push(("New conversation".into(), "Chat", ""));
        assert_eq!(rank(&talks, ""), [0, 1, 2, 3, 4, 8], "the last five come first");
        assert_eq!((rank(&talks, "papers 7"), rank(&talks, "tax").len()), (vec![7], 8));
        assert_eq!(score("new conversation", "New conversation", "Chat", ""), 1000 - 16);
    }
}
