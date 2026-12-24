//! What can be done with words in the conversation, where the other mouse
//! button is pressed: copied (what is marked, the paragraph, all of it), read
//! aloud, and with a link opened. (GTK's own menu there offers to cut and
//! paste what nobody can change.)

use super::menus::{line, menu_at};
use super::*;

pub(super) fn wire(shared: &Shared, over: &gtk::Overlay) {
    // (each conversation has rows of its own: this is where they stand)
    let stage = shared.borrow().stage.clone();
    let press = gtk::GestureClick::builder().button(gdk::BUTTON_SECONDARY).propagation_phase(gtk::PropagationPhase::Capture).build();
    let (sh, inside, on) = (shared.clone(), stage.clone(), over.clone());
    press.connect_pressed(move |g, _, x, y| {
        // (between two paragraphs or two cells it's still that answer)
        let Some(w) = inside.pick(x, y, gtk::PickFlags::DEFAULT).filter(|w| words_at(w).is_some() || crate::viewer::about(w).is_some() || sh.try_borrow().is_ok_and(|st| st.entry_of(w).is_some())) else { return };
        let Some(p) = inside.compute_point(&on, &gtk::graphene::Point::new(x as f32, y as f32)) else { return };
        g.set_state(gtk::EventSequenceState::Claimed);
        let at = words_at(&w).and_then(|l| inside.compute_point(&l, &gtk::graphene::Point::new(x as f32, y as f32)).and_then(|p| link_under(&l, p.x(), p.y())));
        show(&sh, &w, at, &on, p.x(), p.y());
    });
    stage.add_controller(press);
    let keys = gtk::EventControllerKey::builder().propagation_phase(gtk::PropagationPhase::Capture).build();
    let (sh, inside, on) = (shared.clone(), stage.clone(), over.clone());
    keys.connect_key_pressed(move |_, key, _, m| {
        if key != gdk::Key::Menu && !(key == gdk::Key::F10 && m.contains(gdk::ModifierType::SHIFT_MASK)) {
            return glib::Propagation::Proceed;
        }
        let Some(l) = inside.root().and_then(|r| r.focus()).and_then(|w| words_at(&w)) else { return glib::Propagation::Proceed };
        let Some(p) = l.compute_point(&on, &gtk::graphene::Point::new(0.0, l.height() as f32)) else { return glib::Propagation::Proceed };
        show(&sh, l.upcast_ref(), l.current_uri().map(Into::into), &on, p.x(), p.y().clamp(0.0, on.height() as f32));
        glib::Propagation::Stop
    });
    stage.add_controller(keys);
}

/// The words `w` is, or is in.
fn words_at(w: &gtk::Widget) -> Option<gtk::Label> {
    let l = w.clone().downcast::<gtk::Label>().ok().or_else(|| w.ancestor(gtk::Label::static_type()).and_downcast())?;
    (l.is_selectable() && !l.text().trim().is_empty()).then_some(l)
}

/// The table `w` is in, or is the frame of.
fn table_at(w: &gtk::Widget) -> Option<gtk::Grid> {
    fn grid_in(w: &gtk::Widget) -> Option<gtk::Grid> {
        w.downcast_ref::<gtk::Grid>().cloned().or_else(|| std::iter::successors(w.first_child(), |c| c.next_sibling()).find_map(|c| grid_in(&c)))
    }
    std::iter::successors(Some(w.clone()), |w| w.parent()).find(|w| w.has_css_class("md-table-frame")).and_then(|f| grid_in(&f))
}

/// What a table says, for a spreadsheet to take apart again: a tab between two cells, a line for each row.
fn as_rows(g: &gtk::Grid) -> String {
    let mut rows = std::collections::BTreeMap::<i32, std::collections::BTreeMap<i32, String>>::new();
    for c in std::iter::successors(g.first_child(), |c| c.next_sibling()) {
        if let Some(l) = c.first_child().and_downcast::<gtk::Label>() {
            let (col, row, ..) = g.query_child(&c);
            rows.entry(row).or_default().insert(col, l.text().split_whitespace().collect::<Vec<_>>().join(" "));
        }
    }
    let wide = rows.values().filter_map(|r| r.keys().last()).max().copied().unwrap_or(0);
    rows.values().map(|r| (0..=wide).map(|c| r.get(&c).map_or("", String::as_str)).collect::<Vec<_>>().join("\t")).collect::<Vec<_>>().join("\n")
}

/// The address of the link at a point of `l`.
fn link_under(l: &gtk::Label, x: f32, y: f32) -> Option<String> {
    let (left, top) = l.layout_offsets();
    let (inside, at, _) = l.layout().xy_to_index((x as i32 - left) * gtk::pango::SCALE, (y as i32 - top) * gtk::pango::SCALE);
    inside.then(|| link_at(&l.label(), at as usize)).flatten()
}

/// The address of the link that byte `at` of what `markup` says is in.
fn link_at(markup: &str, at: usize) -> Option<String> {
    let (mut said, mut link, mut rest) = (0, None, markup);
    while !rest.is_empty() {
        if let Some(tag) = rest.strip_prefix('<') {
            let end = tag.find('>')?;
            if let Some(a) = tag[..end].strip_prefix("a ") {
                link = a.split_once("href=\"").and_then(|(_, u)| u.split_once('"')).map(|(u, _)| md::unescape(u));
            } else if &tag[..end] == "/a" {
                link = None;
            }
            rest = &tag[end + 1..];
            continue;
        }
        let end = rest.find('<').unwrap_or(rest.len());
        said += md::unescape(&rest[..end]).len();
        if at < said {
            return link;
        }
        rest = &rest[end..];
    }
    None
}

/// The card at the end of a job, with what came of it.
fn is_result(e: &Entry) -> bool {
    matches!(e, Entry::Card { class, .. } if class == "done-card" || class == plan::CARD)
}

impl State {
    /// Something you or Chuck said, that `w` is in: which entry.
    fn entry_of(&self, w: &gtk::Widget) -> Option<usize> {
        self.drawn.iter().find(|d| d.0 == *w || w.is_ancestor(&d.0)).map(|d| d.1)
            .filter(|&at| matches!(self.saved.entries.get(at), Some(Entry::Lead { .. } | Entry::User { .. })) || self.saved.entries.get(at).is_some_and(is_result))
    }
}

/// What can be done with what is at `w`: words, or a place between them.
fn show(shared: &Shared, w: &gtk::Widget, link: Option<String>, on: &gtk::Overlay, x: f32, y: f32) {
    let Ok(st) = shared.try_borrow() else { return };
    let (pop, col) = menu_at(on, x, y);
    let l = words_at(w);
    let copy = |t: String| -> Box<dyn Fn()> { let c = on.clipboard(); Box::new(move || c.set_text(&t)) };
    if let Some(uri) = link {
        let (to, win) = (uri.clone(), st.ui.window.clone());
        col.append(&line(&pop, "globe", "Open the link", None, move || crate::media::open_uri(&to, &win)));
        col.append(&line(&pop, "copy", "Copy the link", None, copy(uri)));
    }
    let text = l.as_ref().map(|l| l.text()).unwrap_or_default();
    if let Some((a, b)) = l.as_ref().and_then(|l| l.selection_bounds()) {
        let some: String = text.chars().skip(a as usize).take((b - a) as usize).collect();
        col.append(&line(&pop, "copy", "Copy what's marked", None, copy(some)));
    }
    // (the whole of it, if it's more than these words)
    let (mut read, mut again) = (None, None);
    let whole = st.entry_of(w).and_then(|at| match &st.saved.entries[at] {
        Entry::Lead { text, .. } | Entry::Card { text, .. } => {
            // (as the button under it does, which says so when there's no voice)
            read = Some(super::cards::read_aloud(&st.voice, &st.ui.status, text));
            Some((text.clone(), "Copy the whole answer"))
        }
        Entry::User { text } => {
            again = st.go.clone().map(|go| (go, text.clone()));
            Some((text.clone(), "Copy all of it"))
        }
        _ => None,
    });
    if let Some((b, about)) = crate::viewer::about(w) {
        col.append(&line(&pop, "expand", "See it large", None, { let b = b.clone(); move || crate::viewer::show(&b) }));
        col.append(&line(&pop, "copy", "Copy the picture", None, { let b = b.clone(); move || crate::viewer::copy(&b) }));
        let (path, sh) = (about.path.clone(), shared.clone());
        col.append(&line(&pop, "save", "Save it…", None, move || {
            let (Some(name), win) = (path.file_name().map(|n| n.to_string_lossy().into_owned()), sh.borrow().ui.window.clone()) else { return };
            let sh = sh.clone();
            crate::media::save_as(&path, &name, win.upcast_ref(), move |r| sh.borrow().toast(&match r { Ok(to) => format!("Saved in {}", tilde(to.parent().unwrap_or(&to))), Err(e) => format!("It couldn't be saved: {e}") }));
        }));
        if let (Some(page), win) = (about.page.clone(), st.ui.window.clone()) {
            col.append(&line(&pop, "globe", "Open the page it is from", None, move || crate::media::open_uri(&page, &win)));
        }
        let path = about.path.clone();
        col.append(&line(&pop, "image", "Open in another program", None, move || launch(path.clone())));
    }
    let code = l.as_ref().is_some_and(|l| l.has_css_class("code-body"));
    let table = table_at(w);
    let same = whole.as_ref().is_some_and(|(t, _)| !t.trim().contains('\n') || t.trim() == text.trim());
    if l.is_some() && (!same || code) {
        let what = if code { "Copy the code" } else if table.is_some() { "Copy this cell" } else { "Copy this part" };
        col.append(&line(&pop, if code { "code" } else { "copy" }, what, None, copy(text.trim_end().to_string())));
    }
    if let Some(g) = table {
        col.append(&line(&pop, "table", "Copy the table", None, copy(as_rows(&g))));
    }
    if let Some((t, what)) = whole {
        col.append(&line(&pop, if same { "copy" } else { "page" }, if same { "Copy" } else { what }, None, copy(crate::shown(&t).into_owned())));
    }
    if let Some((go, text)) = again {
        col.append(&line(&pop, "pencil", "Change it and send it again", None, move || go(Do::Again(text.clone()))));
        if let Some(at) = st.entry_of(w).filter(|_| st.running.is_none()) {
            let sh = shared.clone();
            col.append(&line(&pop, "history", "Go back to before this…", None, move || {
                let sh = sh.clone();
                crate::next(move || back::ask(&sh, at));
            }));
        }
    }
    if let Some(read) = read {
        col.append(&line(&pop, "speaker", "Read it aloud", None, move || read.emit_clicked()));
        if let Some(at) = st.entry_of(w) {
            let (sh, id) = (shared.clone(), st.saved.id.clone());
            col.append(&line(&pop, "branch", "Go on from here in a new conversation", None, move || {
                let sh = sh.clone();
                let id = id.clone();
                crate::next(move || {
                    let mut st = sh.borrow_mut();
                    // (another one may have come meanwhile)
                    if st.saved.id == id {
                        st.branch(at, &sh);
                    }
                });
            }));
        }
    }
    pop.popup();
}

#[cfg(test)]
mod tests {
    use super::link_at;

    #[test]
    fn the_link_under_the_pointer() {
        let m = "a &amp; <b>b <a href=\"https://x.y/?a=1&amp;b=2\">é &lt;link&gt;</a></b> then <a href=\"https://z\">z</a>";
        let said = "a & b é <link> then z";
        let at = |w: &str| link_at(m, said.find(w).unwrap());
        assert_eq!((at("a &"), at("b é"), at(" then")), (None, None, None));
        assert_eq!(at("é").as_deref(), Some("https://x.y/?a=1&b=2"));
        assert_eq!(at(">").as_deref(), Some("https://x.y/?a=1&b=2"));
        assert_eq!(at("z").as_deref(), Some("https://z"));
        assert_eq!((link_at(m, 999), link_at("", 0), link_at("<a", 0)), (None, None, None));
    }
}
