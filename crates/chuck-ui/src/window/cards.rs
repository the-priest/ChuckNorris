//! What is drawn in the conversation: the words, and the cards — a
//! question, a yes to give, a password, a health check, what the browser
//! saw, how a job ended.

use super::*;
use crate::words::{spaced, Words};

/// A button that reads `text` aloud, and stops it while it reads (whether
/// replies are read aloud by themselves or not: this is asked for).
pub(super) fn read_aloud(voice: &chuck_voice::Voice, status: &gtk::Label, text: &str) -> gtk::Button {
    let b = crate::icons::button("speaker");
    b.set_tooltip_text(Some("Read this aloud"));
    let mine = Rc::new(std::cell::Cell::new(0u64));
    let (voice, status, text) = (voice.clone(), status.clone(), text.to_string());
    b.connect_clicked(move |b| {
        if voice.speaking(mine.get()) {
            voice.stop();
            return;
        }
        let p = chuck_voice::Prefs::from(&Settings::load());
        if voice.engine_for(&p).is_none() {
            status.set_label(&format!("Can't read aloud: {}", voice.status(&p)));
            return;
        }
        mine.set(voice.speak(&text, &p));
        crate::icons::on(b, "stop");
        b.add_css_class("reading");
        b.set_tooltip_text(Some("Stop reading"));
        super::voice::follow(&voice, &status, mine.get());
        // back to "read" when it's done (or another one started)
        let (b2, v2, m2) = (b.clone(), voice.clone(), mine.clone());
        glib::timeout_add_local(Duration::from_millis(300), move || {
            if v2.speaking(m2.get()) {
                return glib::ControlFlow::Continue;
            }
            crate::icons::on(&b2, "speaker");
            b2.remove_css_class("reading");
            b2.set_tooltip_text(Some("Read this aloud"));
            glib::ControlFlow::Break
        });
    });
    b
}

/// A button that copies `text`, and says that it did.
fn copy_button(text: &str) -> gtk::Button {
    let b = crate::icons::button("copy");
    b.set_tooltip_text(Some("Copy"));
    let text = crate::shown(text).into_owned();
    b.connect_clicked(move |b| {
        b.clipboard().set_text(&text);
        crate::icons::on(b, "ok");
        let b = b.clone();
        glib::timeout_add_local_once(Duration::from_millis(1300), move || crate::icons::on(&b, "copy"));
    });
    b
}

/// What can be done with a text.
pub(super) fn tools(st: &State, text: &str) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 2);
    row.add_css_class("row-tools");
    row.set_valign(gtk::Align::Start);
    row.append(&copy_button(text));
    row.append(&read_aloud(&st.voice, &st.ui.status, text));
    row
}

pub(super) fn markup(m: &str, classes: &[&str]) -> gtk::Label {
    let l = label("", classes);
    l.set_markup(&crate::shown(m));
    l
}

/// A reply's words, lists, code and tables, as widgets.
pub(super) fn render(text: &str) -> gtk::Box {
    let mut r = Reply { row: gtk::Grid::new(), root: gtk::Box::new(gtk::Orientation::Vertical, 0), parts: vec![] };
    r.show(text);
    r.root
}

/// A reply on the screen. It may go on: what is there of it stays, and only
/// its end is drawn anew.
pub(super) struct Reply {
    pub row: gtk::Grid,
    root: gtk::Box,
    parts: Vec<(Part, gtk::Widget)>,
}

/// A reply as it is being written. The words come in lots, seven times a second; here they flow.
pub(super) struct Flowing {
    pub reply: Rc<RefCell<Reply>>,
    pub row: gtk::Grid,
    aim: Rc<RefCell<String>>,
    /// How many characters of it are there.
    at: Rc<Cell<f64>>,
    /// Is it still behind?
    runs: Rc<Cell<bool>>,
    clock: RefCell<Option<gtk::TickCallbackId>>,
}

impl Flowing {
    pub fn new() -> Flowing {
        let r = Reply::new();
        Flowing { row: r.row.clone(), reply: Rc::new(RefCell::new(r)), aim: Rc::default(), at: Rc::default(), runs: Rc::default(), clock: RefCell::default() }
    }

    /// What has been written so far.
    pub fn to(&self, text: &str) {
        let before = std::mem::replace(&mut *self.aim.borrow_mut(), text.to_string());
        if !crate::glyphs::animations_on() || !self.row.is_mapped() && !before.is_empty() {
            self.reply.borrow_mut().show(md::so_far(text, usize::MAX));
            self.at.set(text.chars().count() as f64);
            return;
        }
        if self.runs.replace(true) {
            return;
        }
        self.at.set(common(&before, text) as f64);
        let (reply, aim, runs, place) = (self.reply.clone(), self.aim.clone(), self.runs.clone(), self.at.clone());
        // when it was drawn, and when it is worth drawing again
        let (last, next) = (Cell::new(None::<i64>), Cell::new(0i64));
        let id = self.row.add_tick_callback(move |_, clock| {
            let now = clock.frame_time();
            let dt = last.replace(Some(now)).map_or(0.016, |l| (now - l) as f64 / 1e6).min(0.25);
            let Ok(text) = aim.try_borrow() else { return glib::ControlFlow::Continue };
            let all = text.chars().count() as f64;
            // (as fast as it is behind: it neither waits nor jumps)
            let at = place.get().min(all);
            let at = (at + ((all - at) * (1.0 - (-dt / 0.2).exp())).max(40.0 * dt)).min(all);
            place.set(at);
            if now < next.get() && at < all {
                return glib::ControlFlow::Continue;
            }
            let t0 = std::time::Instant::now();
            if let Ok(mut r) = reply.try_borrow_mut() {
                r.show(md::so_far(&text, at as usize));
            }
            // (some thirty times a second; a long one takes a while to lay out: less often then, and the window stays quick)
            next.set(now + (t0.elapsed().as_micros() as i64 * 6).clamp(26_000, 200_000));
            if at < all {
                return glib::ControlFlow::Continue;
            }
            runs.set(false);
            glib::ControlFlow::Break
        });
        self.clock.replace(Some(id));
    }

    /// The reply, for what it becomes.
    pub fn done(self) -> Option<Reply> {
        // (nothing flows into it any more)
        if let Some(id) = self.clock.take().filter(|_| self.runs.get()) {
            id.remove();
        }
        Rc::try_unwrap(self.reply).ok().map(RefCell::into_inner)
    }
}

/// How many characters both begin with.
fn common(a: &str, b: &str) -> usize {
    a.chars().zip(b.chars()).take_while(|(x, y)| x == y).count()
}

impl Reply {
    pub fn new() -> Reply {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.set_hexpand(true);
        let row = gtk::Grid::new();
        row.add_css_class("bot-row");
        row.attach(&root, 0, 0, 1, 1);
        Reply { row, root, parts: vec![] }
    }

    pub fn show(&mut self, text: &str) {
        // (on a busy computer all of a long one is there at once, while its first words still come in)
        if text.len() > 2500 || text.lines().nth(24).is_some() {
            crate::glide::grows(&self.row);
        }
        let mut parts = md::parse(text);
        let mut same = self.parts.iter().zip(&parts).take_while(|((a, _), b)| a == *b).count();
        if same + 1 == self.parts.len() && same < parts.len() && go_on(&self.parts[same].1, &self.parts[same].0, &parts[same]) {
            std::mem::swap(&mut self.parts[same].0, &mut parts[same]);
            same += 1;
        }
        for (_, w) in self.parts.drain(same..) {
            self.root.remove(&w);
        }
        for p in parts.into_iter().skip(same) {
            let w = widget(&p);
            w.set_margin_top(self.parts.last().map_or(0, |(before, _)| gap(before, &p)));
            self.root.append(&w);
            self.parts.push((p, w));
        }
    }
}

/// The room between two parts of a reply: what belongs together stands
/// together, and something new begins with a breath.
fn gap(before: &Part, p: &Part) -> i32 {
    use Part::*;
    match (before, p) {
        (Heading { .. }, Heading { .. }) => 12,
        (Heading { .. }, Code { .. } | Table { .. }) => 10,
        (Heading { .. }, _) => 7,
        (_, Heading { level, .. }) => if *level <= 2 { 26 } else { 20 },
        (Rule, _) | (_, Rule) => 16,
        (Code { .. } | Table { .. }, _) => 16,
        (_, Code { .. } | Table { .. }) => 12,
        (Prose(_), List(_)) => 9,
        _ => 13,
    }
}

pub fn drawn(grows: &[&str]) -> gtk::Widget {
    let mut r = Reply::new();
    grows.iter().for_each(|t| r.show(t));
    r.row.upcast()
}

/// What you said, as you wrote it, with its code as code. Of a long one its
/// beginning is there, and the rest is a click away.
fn yours(text: &str, folder: &Path) -> gtk::Box {
    let files = chuck_tools::named::named(folder, text);
    let col = gtk::Box::new(gtk::Orientation::Vertical, 10);
    let all = gtk::Box::new(gtk::Orientation::Vertical, 0);
    all.append(&col);
    let show = move |text: &str| {
        while let Some(w) = col.first_child() {
            col.remove(&w);
        }
        for mut p in md::own(text) {
            if let md::Part::Prose(m) = &mut p {
                *m = files_open(m, &files);
            }
            let w = widget(&p);
            if let Some(l) = w.downcast_ref::<Words>().map(Words::label) {
                l.set_max_width_chars(70);
            }
            if let Some(sc) = w.downcast_ref::<gtk::Overlay>().and_then(|o| o.child()).and_downcast::<gtk::ScrolledWindow>() {
                // (as wide as its lines, as far as there is room)
                sc.set_propagate_natural_width(true);
                sc.set_max_content_width(620);
            }
            col.append(&w);
        }
    };
    let Some(start) = md::beginning(text) else {
        show(text);
        return all;
    };
    show(&start);
    let n = text.lines().count();
    let whole = if n > 16 { format!("Show all {n} lines") } else { "Show all of it".into() };
    let more = gtk::Button::with_label(&whole);
    more.add_css_class("flat");
    more.add_css_class("yours-more");
    more.set_halign(gtk::Align::Start);
    let (text, open) = (text.to_string(), Cell::new(false));
    more.connect_clicked(move |b| {
        // (what is under your hand stays there: the beginning when it opens, the button when it closes)
        if open.replace(!open.get()) { stay(b) } else if let Some(p) = b.parent() { stay(&p) }
        crate::glide::grows(b);
        show(if open.get() { &text } else { &start });
        b.set_label(if open.get() { "Show less" } else { &whole });
    });
    all.append(&more);
    all
}

/// The files named with an @ open with a press.
fn files_open(m: &str, files: &[chuck_tools::named::Named]) -> String {
    let mut m = m.to_string();
    for f in files {
        let (it, uri) = (md::escape(&f.spec), gtk::gio::File::for_path(&f.path).uri());
        let it = if f.spec.contains(char::is_whitespace) { format!("@{0}{it}{0}", md::escape("\"")) } else { format!("@{it}") };
        let mut from = 0;
        while let Some(i) = m[from..].find(&it).map(|i| i + from) {
            // (`@src` isn't the beginning of `@src/main.rs`, nor is it in an address)
            let before = m[..i].chars().next_back().is_none_or(|c| c.is_whitespace() || "([{\"',;:*>`".contains(c));
            let after = m[i + it.len()..].chars().next().is_none_or(|c| !c.is_alphanumeric() && !"/_-".contains(c));
            let put = if before && after { format!("<a href=\"{}\">{it}</a>", md::escape(&uri)) } else { it.clone() };
            m.replace_range(i..i + it.len(), &put);
            from = i + put.len();
        }
    }
    m
}

fn words(m: &str) -> Words {
    let l = markup(&spaced(m), &["prose"]);
    l.set_selectable(true);
    Words::new(l)
}

/// (An empty line between paragraphs is a breath, not a line.)
fn paragraphs(m: &str) -> String {
    m.replace("\n\n", "\n<span size=\"45%\">\n</span>")
}

fn heading_markup(level: u8, text: &str) -> String {
    format!("<span weight=\"bold\" size=\"{}\">{text}</span>", match level { 1 => "136%", 2 => "120%", 3 => "107%", _ => "100%" })
}

/// The last part of a reply went on: change what stands for it. False: it
/// has to be drawn anew.
fn go_on(w: &gtk::Widget, was: &Part, now: &Part) -> bool {
    let write = |w: Option<Words>, m: &str| w.map(|w| w.label().set_markup(&crate::shown(&spaced(m)))).is_some();
    match (was, now) {
        (Part::Prose(_), Part::Prose(m)) => write(w.downcast_ref().cloned(), &paragraphs(m)),
        (Part::Heading { level: a, .. }, Part::Heading { level: b, text }) if a == b => write(w.downcast_ref().cloned(), &heading_markup(*b, text)),
        (Part::Quote(_), Part::Quote(m)) => write(w.first_child().and_downcast(), m),
        (Part::List(a), Part::List(b)) => {
            let Some(last) = a.len().checked_sub(1).filter(|n| *n < b.len() && a[..*n] == b[..*n]) else { return false };
            let Some(col) = w.downcast_ref::<gtk::Box>() else { return false };
            if let Some(row) = col.last_child().filter(|_| a[last] != b[last]) {
                col.remove(&row);
            }
            for i in &b[if a[last] == b[last] { last + 1 } else { last }..] {
                col.append(&list_row(i));
            }
            true
        }
        (Part::Code { lang: a, text: was_text }, Part::Code { lang: b, text }) if a == b => {
            // (one that has grown a head is drawn anew)
            let Some(frame) = w.downcast_ref::<gtk::Overlay>().filter(|_| headed(a, was_text) == headed(b, text)) else { return false };
            let code = frame.child().and_downcast::<gtk::ScrolledWindow>().and_then(|s| s.child()).and_then(|v| v.first_child()).and_downcast::<Words>();
            let Some(code) = code else { return false };
            code.say(text);
            if let Some(copy) = frame.last_child() {
                frame.remove_overlay(&copy);
            }
            frame.add_overlay(&code_copy(b, text));
            true
        }
        (Part::Table { head: a, rows: x, lean: l }, Part::Table { head: b, rows: y, lean }) => {
            let Some(last) = x.len().checked_sub(1).filter(|n| a == b && l == lean && *n < y.len() && x[..*n] == y[..*n]) else { return false };
            let shape = columns(b, y, lean);
            let grid = w.first_child().and_downcast::<gtk::Grid>();
            let Some(grid) = grid.filter(|_| !shape.wide && !columns(a, x, l).wide && y.iter().all(|r| r.len() <= shape.cols.len().min(b.len()))) else { return false };
            for (r, row) in y.iter().enumerate().skip(last) {
                for (c, v) in row.iter().enumerate() {
                    if let Some(old) = grid.child_at(c as i32, r as i32 + 2) {
                        grid.remove(&old);
                    }
                    grid.attach(&cell(v, c, false, &shape), c as i32, r as i32 + 2, 1, 1);
                }
                if r + 1 < y.len() {
                    under_row(&grid, r, &shape);
                }
            }
            true
        }
        _ => false,
    }
}

fn list_row((depth, mark, m): &(usize, String, String)) -> gtk::Grid {
    // the words hang beside their mark, however long they run
    // (a grid: a box asks what is in it how wide it would be at each height, one box in
    // another again, and a long word took it half a minute)
    let row = gtk::Grid::builder().column_spacing(8).build();
    row.set_margin_start(4 + *depth as i32 * 22);
    let l = words(m);
    if crate::from_right(&l.label().text()) {
        row.set_direction(gtk::TextDirection::Rtl);
    }
    if let Some(done) = match mark.as_str() { "☑" => Some(true), "☐" => Some(false), _ => None } {
        let i = crate::icons::image(if done { "check" } else { "circle" });
        i.add_css_class(if done { "md-done" } else { "md-open" });
        i.set_valign(gtk::Align::Start);
        i.set_tooltip_text(Some(if done { "Done" } else { "Not done" }));
        row.attach(&i, 0, 0, 1, 1);
    } else {
        let k = label(mark, &["prose"]);
        k.set_wrap(false);
        k.set_width_chars(2);
        k.set_xalign(if mark.ends_with('.') { 1.0 } else { 0.5 });
        k.set_valign(gtk::Align::Start);
        row.attach(&k, 0, 0, 1, 1);
    }
    l.set_hexpand(true);
    row.attach(&l, 1, 0, 1, 1);
    row
}

fn code_copy(lang: &str, text: &str) -> gtk::Button {
    let copy = copy_button(text);
    copy.add_css_class("code-copy");
    copy.set_halign(gtk::Align::End);
    // (beside a single line, in the corner of more)
    let one = text.trim_end().lines().count() < 2;
    copy.set_valign(if one { gtk::Align::Center } else { gtk::Align::Start });
    copy.set_margin_top(if one { 0 } else { 5 });
    copy.set_margin_end(5);
    copy.set_tooltip_text(Some(&if lang.is_empty() { "Copy".to_string() } else { format!("Copy ({lang})") }));
    copy
}

struct Columns {
    lean: Vec<chuck_core::Lean>,
    /// How long the longest word of each is.
    cols: Vec<usize>,
    /// More of them than fit side by side: the table is as wide as it is, and moves sideways.
    wide: bool,
    /// So few and short that they always fit.
    slim: bool,
}

/// A hairline under a row of a table: it leads the eye from its name to its last number.
fn under_row(grid: &gtk::Grid, r: usize, shape: &Columns) {
    let line = gtk::Separator::new(gtk::Orientation::Horizontal);
    line.add_css_class("md-row-rule");
    line.set_valign(gtk::Align::End);
    line.set_can_target(false);
    grid.attach(&line, 0, r as i32 + 2, shape.cols.len() as i32, 1);
}

fn columns(head: &[String], rows: &[Vec<String>], lean: &[chuck_core::Lean]) -> Columns {
    let mut cols = vec![1; rows.iter().map(Vec::len).max().unwrap_or(0).max(head.len()).max(1)];
    for r in std::iter::once(head).chain(rows.iter().map(Vec::as_slice)) {
        for (w, m) in cols.iter_mut().zip(r) {
            let m = md::plain(m);
            // (a page in a cell gets a least width: see `steady`)
            let least = if m.len() > 1000 { 12 } else { 0 };
            *w = m.split_whitespace().map(|x| x.chars().count()).max().unwrap_or(0).max(least).clamp(*w, 16);
        }
    }
    let least = cols.iter().map(|c| c + 3).sum::<usize>();
    Columns { lean: lean.to_vec(), cols, wide: least > 72, slim: least < 28 }
}

fn cell(m: &str, c: usize, head: bool, of: &Columns) -> Words {
    let l = markup(&spaced(&if head { format!("<b>{m}</b>") } else { m.to_string() }), &["prose", "md-cell"]);
    // (a short one stays on one line where there's room for it)
    l.set_natural_wrap_mode(gtk::NaturalWrapMode::None);
    l.set_selectable(true);
    l.set_max_width_chars(28);
    l.set_valign(gtk::Align::Start);
    match of.lean.get(c) {
        Some(chuck_core::Lean::Right) => {
            l.set_xalign(1.0);
            l.set_justify(gtk::Justification::Right);
        }
        Some(chuck_core::Lean::Middle) => {
            l.set_xalign(0.5);
            l.set_justify(gtk::Justification::Center);
        }
        _ => {}
    }
    let w = Words::new(l);
    w.keep_whole();
    w
}

/// More than a line or two of code says above it what it is.
fn headed(lang: &str, text: &str) -> bool {
    text.trim_end().lines().count() > 2 && !crate::code::name(lang).is_empty()
}

fn widget(p: &Part) -> gtk::Widget {
    match p {
        Part::Prose(m) => words(&paragraphs(m)).upcast(),
        Part::Heading { level, text } => {
            let l = words(&heading_markup(*level, text));
            l.label().add_css_class("md-h");
            l.upcast()
        }
        Part::List(items) => {
            let col = gtk::Box::new(gtk::Orientation::Vertical, 6);
            for i in items {
                col.append(&list_row(i));
            }
            col.upcast()
        }
        Part::Quote(m) => {
            let q = gtk::Box::new(gtk::Orientation::Vertical, 0);
            q.add_css_class("quote");
            q.append(&words(m));
            q.upcast()
        }
        Part::Formula(f) => crate::formula::draw(f),
        Part::Rule => {
            let r = gtk::Box::new(gtk::Orientation::Vertical, 0);
            r.add_css_class("md-rule");
            r.upcast()
        }
        Part::Code { lang, text } => {
            let code = label(text, &["code-body"]);
            code.set_wrap(false);
            code.set_selectable(true);
            let sc = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Automatic)
                .vscrollbar_policy(gtk::PolicyType::Never).child(&Words::code(code, lang)).build();
            let frame = gtk::Overlay::new();
            frame.add_css_class("code-block");
            frame.set_child(Some(&sc));
            if headed(lang, text) {
                frame.add_css_class("code-headed");
                let l = label(&crate::code::name(lang), &["code-lang"]);
                l.set_halign(gtk::Align::Start);
                l.set_valign(gtk::Align::Start);
                frame.add_overlay(&l);
            }
            frame.add_overlay(&code_copy(lang, text));
            frame.upcast()
        }
        Part::Table { head, rows, lean } => {
            let grid = gtk::Grid::builder().column_spacing(18).row_spacing(0).build();
            grid.add_css_class("md-table");
            let shape = columns(head, rows, lean);
            if rows.iter().chain([head]).flatten().find(|m| md::plain(m).contains(char::is_alphabetic)).is_some_and(|m| crate::from_right(&md::plain(m))) {
                grid.set_direction(gtk::TextDirection::Rtl);
            }
            // (one line under all of the head, however many lines its cells have)
            let line = gtk::Separator::new(gtk::Orientation::Horizontal);
            line.add_css_class("md-rule");
            line.add_css_class("md-head-rule");
            grid.attach(&line, 0, 1, shape.cols.len() as i32, 1);
            for (c, h) in head.iter().enumerate() {
                grid.attach(&cell(h, c, true, &shape), c as i32, 0, 1, 1);
            }
            for (r, row) in rows.iter().enumerate() {
                for (c, v) in row.iter().enumerate() {
                    grid.attach(&cell(v, c, false, &shape), c as i32, r as i32 + 2, 1, 1);
                }
                if r + 1 < rows.len() {
                    under_row(&grid, r, &shape);
                }
            }
            // framed, as wide as it needs up to the chat's width (long cells wrap)
            let frame = gtk::Box::new(gtk::Orientation::Vertical, 0);
            frame.add_css_class("md-table-frame");
            frame.set_halign(gtk::Align::Start);
            frame.set_valign(gtk::Align::Start);
            if shape.slim {
                frame.append(&grid);
            } else {
                frame.append(&crate::sideways::Sideways::new(&grid, shape.wide));
            }
            frame.upcast()
        }
    }
}

/// What a card is about, in a calm voice: its name, and what stands beside it.
/// (Conversations kept by an older Chuck have it in capitals.)
fn heading(kind: &str) -> (String, String) {
    let calm = |s: &str| {
        let loud = s.chars().any(|c| c.is_uppercase()) && !s.chars().any(|c| c.is_lowercase()) && !s.contains('_');
        if loud { capital(&s.to_lowercase()) } else { s.to_string() }
    };
    let (a, b) = kind.trim_start_matches("⏰ ").split_once(" · ").unwrap_or((kind.trim_start_matches("⏰ "), ""));
    // (each has one line at most, and is cut where the card ends)
    (one_line(&calm(a), 200), one_line(&calm(b), 300))
}

/// The picture beside a card's name.
fn card_icon(title: &str, class: &str) -> &'static str {
    let t = title.to_lowercase();
    let named = [("health", "pulse"), ("tried", "computer"), ("picture", "image"), ("video", "video"), ("page", "globe"), ("remind", "bell"), ("schedul", "clock"),
                 ("watcher", "eye"), ("key", "key"), ("password", "key"), ("command", "list"), ("back to", "undo"), ("rewound", "undo"),
                 ("connected", "plug"), ("not finished", "pause"), ("stopped", "pause")];
    named.iter().find(|n| t.contains(n.0)).map(|n| n.1).unwrap_or(match class {
        "done-card" => "ok",
        plan::CARD => "plan",
        "ask-card" => "question",
        "crit-card" | "gap-card" => "warn",
        _ => "info",
    })
}

pub(super) fn card(kind: &str, class: &str) -> (gtk::Box, gtk::Box, gtk::Box) {
    let c = gtk::Box::new(gtk::Orientation::Vertical, 0);
    c.add_css_class("card");
    if !class.is_empty() {
        c.add_css_class(class);
    }
    let (title, meta) = heading(kind);
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    head.add_css_class("card-head");
    let icon = crate::icons::tile(card_icon(&title, class), 14.0 / 26.0);
    icon.add_css_class("card-icon");
    icon.set_valign(gtk::Align::Center);
    head.append(&icon);
    let k = label(&title, &["card-kind"]);
    k.set_wrap(false);
    k.set_ellipsize(pango::EllipsizeMode::End);
    head.append(&k);
    let m = label(&meta, &["card-meta"]);
    m.set_wrap(false);
    m.set_ellipsize(pango::EllipsizeMode::End);
    m.set_hexpand(true);
    head.append(&m);
    let body = gtk::Box::new(gtk::Orientation::Vertical, 8);
    body.add_css_class("card-body");
    let foot = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    foot.add_css_class("card-foot");
    c.append(&head);
    c.append(&body);
    c.append(&foot);
    (c, body, foot)
}

/// What the Lead saw in the browser: errors up top, the page as a picture,
/// what a vision model made of it, and the rest one click away.
pub(super) fn browser_card(b: &chat::Browsed) -> gtk::Box {
    let n = b.errors.len();
    let missed: Vec<&String> = b.steps.iter().filter(|s| s.contains(": FAILED")).collect();
    let (c, body, _foot) = card(&format!("{} · {}×{}, {:.1} s", if b.engine == "tried-out" { "Tried it out" } else { "Looked at the page" }, b.size.0, b.size.1, b.ms as f64 / 1000.0), if n > 0 || !b.failed.is_empty() || !missed.is_empty() { "gap-card" } else { "info-card" });
    let top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let of = |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
    let chip = label(&if n > 0 { of(n, "error") } else if !missed.is_empty() { format!("{} didn't work", of(missed.len(), "step")) } else { "no errors".into() },
                     &["chip", if n > 0 || !missed.is_empty() { "chip-bad" } else { "chip-ok" }]);
    chip.set_wrap(false);
    chip.set_valign(gtk::Align::Center);
    top.append(&chip);
    let what = label(&one_line(if b.title.is_empty() { &b.url } else { &b.title }, 300), &["card-why"]);
    what.set_wrap(false);
    what.set_ellipsize(pango::EllipsizeMode::Middle);
    what.set_tooltip_text(Some(&crate::shown(&format!("{}{}", b.url, if b.engine.is_empty() || b.engine == "tried-out" { String::new() } else { format!("\nin {}", b.engine) }))));
    top.append(&what);
    body.append(&top);
    for e in b.errors.iter().take(5).chain(missed.into_iter().take(3)) {
        body.append(&label(&md::cut_words(e), &["cmd-text", "err-text"]));
    }
    if let Some(p) = b.shot.as_deref().filter(|p| Path::new(p).is_file()) {
        let pic = gtk::Picture::for_filename(p);
        pic.set_content_fit(gtk::ContentFit::Contain);
        pic.set_can_shrink(true);
        // as wide as the card allows, never taller than this
        let h = (b.size.1 as f64 * 620.0 / b.size.0.max(1) as f64).clamp(120.0, 320.0);
        pic.set_size_request(-1, h as i32);
        pic.add_css_class("page-shot");
        let open = gtk::Button::builder().child(&pic).halign(gtk::Align::Start).build();
        open.add_css_class("flat");
        open.add_css_class("thumb-btn");
        let web = b.url.starts_with("http").then(|| b.url.clone());
        crate::viewer::opens(&open, crate::viewer::About { path: p.into(), title: if b.title.is_empty() { b.url.clone() } else { b.title.clone() }, page: web });
        body.append(&open);
    }
    if let Some(l) = &b.look {
        body.append(&label(&chuck_tools::close_up(l), &["card-why"]));
    }
    let more = |title: String, items: &[String]| {
        let inner = gtk::Box::new(gtk::Orientation::Vertical, 2);
        for it in items {
            let l = label(&md::cut_words(it), &["cmd-text"]);
            l.set_selectable(true);
            inner.append(&l);
        }
        let e = Unfold::new(&title);
        e.set_child(&inner);
        e
    };
    for (name, items) in [(if b.engine == "tried-out" { "Trouble" } else { "JS errors" }, &b.errors), ("Failed requests", &b.failed), ("Warnings", &b.warnings),
                          ("Actions", &b.steps), ("Not allowed to reach", &b.refused)] {
        if !items.is_empty() && !(matches!(name, "JS errors" | "Trouble") && items.len() <= 5) {
            body.append(&more(format!("{name} ({})", items.len()), items));
        }
    }
    c
}

/// `+12 −3`: what came in green, what went in red.
fn came_and_went(result: &str) -> String {
    let number = |w: &str| w.len() > 1 && w.chars().skip(1).all(|c| c.is_ascii_digit());
    result.split(' ').map(|w| {
        let long;
        let w = if number(w) && w.len() > 4 { long = format!("{}{}", w.chars().next().unwrap_or('+'), chuck_runtime::words::thousands(&w.chars().skip(1).collect::<String>())); long.as_str() } else { w };
        let number = |w: &str| w.len() > 1 && w.chars().skip(1).all(|c| c.is_ascii_digit() || c == ',');
        let kind = match w.chars().next() { Some('+') if number(w) => crate::code::Kind::Came, Some('−' | '-') if number(w) => crate::code::Kind::Went, _ => return crate::md::escape(&crate::shown(w)) };
        let c = crate::style::code_colour(kind);
        format!("<span foreground=\"#{:02x}{:02x}{:02x}\">{w}</span>", c.0 >> 8, c.1 >> 8, c.2 >> 8)
    }).collect::<Vec<_>>().join(" ")
}

/// One thing Chuck did, as a line: a picture, what it did in words, and how
/// it went. With what a command printed one click away.
fn did_row(tool: &str, arg: &str, ok: bool, summary: &str, out: &str) -> gtk::Box {
    let mut d = chuck_runtime::words::did(tool, arg, ok, summary);
    // (the goals and the steps are at the side, and one click away here)
    let listed = matches!(tool, "criteria" | "plan") && !out.trim().is_empty();
    if listed {
        let n = out.lines().count();
        let (what, s) = (if tool == "criteria" { "goal" } else { "step" }, if n == 1 { "" } else { "s" });
        (d.verb, d.what, d.result) = (format!("{} {n} {what}{s}", if tool == "criteria" { "Set" } else { "Planned" }), String::new(), String::new());
    }
    // a command is told in short: whole, it is one click away
    let runs = matches!(tool, "bash" | "sh" | "pc" | "test" | "on") || tool.starts_with("on ");
    let whole = if runs && (d.what != arg.trim() || arg.chars().count() > 60) { arg.trim() } else { "" };
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let icon = crate::icons::image(d.icon);
    icon.set_margin_end(2);
    row.append(&icon);
    let one = |text: &str, class: &[&str]| {
        let l = label(text, class);
        l.set_wrap(false);
        l
    };
    row.append(&one(&d.verb, &["did-verb"]));
    if !d.what.is_empty() {
        let code = !(tool == "test" && chuck_runtime::words::of_a_goal(summary)) && matches!(tool, "bash" | "sh" | "pc" | "test" | "on" | "write" | "append" | "edit" | "patch" | "read" | "look" | "grep" | "glob" | "def" | "refs" | "rename") || tool.starts_with("on ");
        let w = one(&d.what, if code { &["did-what", "did-code"] } else { &["did-what"] });
        // (of a file's place the end says the most)
        let file = matches!(tool, "read" | "look" | "write" | "append" | "edit" | "patch");
        w.set_ellipsize(if file { pango::EllipsizeMode::Middle } else { pango::EllipsizeMode::End });
        row.append(&w);
    }
    let result = if !ok && d.result.is_empty() && !d.held() && !chuck_runtime::words::of_a_goal(summary) { "didn't work" } else { &d.result };
    if !result.is_empty() {
        let l = one("", &["did-result"]);
        l.set_markup(&came_and_went(result));
        l.set_ellipsize(pango::EllipsizeMode::End);
        row.append(&l);
    }
    let more = if d.icon == "shield" { "It didn't run: nobody said yes to it." } else { summary };
    row.set_tooltip_text(Some(&crate::shown(&format!("{}{}{more}", if arg.is_empty() { &d.verb } else { arg }, if more.is_empty() { "" } else { "\n" }))));
    let col = gtk::Box::new(gtk::Orientation::Vertical, 0);
    if out.trim().is_empty() && whole.is_empty() {
        row.add_css_class("did");
        col.append(&row);
    } else {
        let more = crate::icons::image("right");
        more.set_opacity(0.7);
        row.append(&more);
        let b = gtk::Button::builder().child(&row).halign(gtk::Align::Start).build();
        b.add_css_class("did");
        col.append(&b);
        // (what it printed is drawn the first time it's opened: most never are)
        more.add_css_class("unfold-arrow");
        let r = gtk::Revealer::builder().transition_duration(190).build();
        col.append(&r);
        let (tool, of, out, whole) = (tool.to_string(), arg.to_string(), out.trim_end().to_string(), whole.to_string());
        b.connect_clicked(move |b| {
            stay(b);
            let open = !r.reveals_child();
            if open && r.child().is_none() {
                r.set_child(Some(&if whole.is_empty() { printed(&tool, &of, &out) } else { asked_and_printed(&whole, &out) }));
            }
            r.set_reveal_child(open);
            if open { b.add_css_class("open") } else { b.remove_css_class("open") }
        });
    }
    if !ok && !d.held() {
        col.add_css_class("did-failed");
    } else if d.verb == "Goal reached:" {
        col.add_css_class("did-reached");
    }
    col
}

/// A command as it ran, whole, and what it printed.
fn asked_and_printed(cmd: &str, out: &str) -> gtk::Widget {
    let frame = gtk::Box::new(gtk::Orientation::Vertical, 8);
    frame.add_css_class("did-out");
    let l = label(cmd, &["panel-mono", "did-asked"]);
    l.set_selectable(true);
    frame.append(&Words::code(l, "bash"));
    if !out.trim().is_empty() {
        let l = label(out, &["panel-mono"]);
        l.set_selectable(true);
        frame.append(&l);
    }
    frame.upcast()
}

/// What stands under the answer of a job that changed files. (Kept with its words: an older Chuck had it there.)
pub(super) const GO_BACK: &str = "`/diff` shows every change, `/undo` puts it all back.";

/// The words without that, and whether it was there.
fn back_from(text: &str) -> (&str, bool) {
    match text.trim_end().strip_suffix(GO_BACK) { Some(t) => (t.trim_end(), true), None => (text, false) }
}

/// Did the user begin something new with it?
fn is_work(e: &Entry) -> bool {
    matches!(e, Entry::User { text } if !slash::only_shows(text))
}

/// What it stands for, as buttons. They are about the last job, and go when another one begins.
fn back_buttons(foot: &crate::wrap::Wrap) {
    for (name, cmd, tip) in [("What changed", "/diff", "Every line this job changed (/diff)"), ("Undo", "/undo", "The project as it was before this job (/undo)")] {
        let b = gtk::Button::builder().label(name).action_name("chuck.say").action_target(&cmd.to_variant()).build();
        for c in ["card-btn", "of-last-job"] { b.add_css_class(c) }
        b.set_tooltip_text(Some(tip));
        foot.append(&b);
    }
}

/// The end of a job: read like any other answer, with a word above that it is done, and what can be opened under it.
/// `last`: no other job came after it, so what changed and going back are about this one. `folds`: the line above it says how
/// long it took already.
fn finished(st: &State, kind: &str, text: &str, opens: &[String], last: bool, folds: bool) -> gtk::Box {
    let (title, meta) = heading(kind);
    let meta = if folds { meta.rsplit(" · ").next().unwrap_or("").to_string() } else { meta };
    let (text, back) = back_from(text);
    let col = gtk::Box::new(gtk::Orientation::Vertical, 0);
    col.add_css_class("finished");
    col.add_css_class("done-card");
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 7);
    head.add_css_class("finished-head");
    let mark = crate::icons::image("check");
    mark.add_css_class("finished-mark");
    head.append(&mark);
    for (t, class) in [(&title, "card-kind"), (&meta, "card-meta")] {
        let l = label(t, &[class]);
        l.set_wrap(false);
        l.set_ellipsize(if class == "card-meta" { pango::EllipsizeMode::End } else { pango::EllipsizeMode::None });
        head.append(&l);
    }
    col.append(&head);
    col.append(&render(text));
    // (a narrow window puts them under one another)
    let foot = crate::wrap::Wrap::new(8, false);
    foot.add_css_class("finished-foot");
    open_buttons(&|b| foot.append(b), opens);
    if back && last { back_buttons(&foot) }
    foot.set_visible(foot.first_child().is_some());
    col.append(&foot);
    let under = tools(st, text);
    under.add_css_class("under-answer");
    col.append(&under);
    col
}

/// What is under a line of the lane: what a command printed, or what was changed in a file.
fn printed(tool: &str, of: &str, out: &str) -> gtk::Widget {
    if tool == "thought" {
        let text = label(&md::cut_words(&chuck_tools::close_up(out)), &["thought"]);
        text.set_selectable(true);
        text.set_xalign(0.0);
        let sc = gtk::ScrolledWindow::builder().child(&text).hscrollbar_policy(gtk::PolicyType::Never).propagate_natural_height(true).max_content_height(420).build();
        sc.add_css_class("did-out");
        sc.set_overflow(gtk::Overflow::Hidden);
        return crate::wrap::AsTall::new(&sc).upcast();
    }
    if matches!(tool, "criteria" | "plan") {
        let l = label(&out.trim_end().lines().map(|l| format!("•  {l}")).collect::<Vec<_>>().join("\n"), &["did-list"]);
        l.set_selectable(true);
        return l.upcast();
    }
    if !matches!(tool, "write" | "append" | "edit" | "patch") {
        let text = label(out, &["panel-mono"]);
        text.set_selectable(true);
        let frame = gtk::Box::new(gtk::Orientation::Vertical, 0);
        frame.add_css_class("did-out");
        let diff = out.starts_with("diff --git ");
        frame.append(&if diff { Words::code(text, "diff").upcast::<gtk::Widget>() } else { text.upcast() });
        return frame.upcast();
    }
    let (seen, fresh) = crate::code::seen(out);
    let lang = crate::code::of_file(of.split_whitespace().next().unwrap_or_default());
    let text = label(&seen, &["code-body"]);
    text.set_wrap(false);
    text.set_selectable(true);
    let code = Words::code(text, &if fresh { lang.to_string() } else { format!("diff-{lang}") });
    let sc = gtk::ScrolledWindow::builder().child(&code).propagate_natural_height(true).max_content_height(380).build();
    sc.add_css_class("did-diff");
    sc.set_overflow(gtk::Overflow::Hidden);
    crate::wrap::AsTall::new(&sc).upcast()
}

/// A line of the lane: something done, or a note among the steps.
pub(super) fn step_row(e: &Entry) -> Option<gtk::Box> {
    match e {
        Entry::Did { tool, arg, ok, summary, out } => Some(did_row(tool, arg, *ok, summary, out)),
        Entry::Note { kind, text } => Some(note_row(kind, &markup(&md::coded(&crate::sentence(&md::cut_words(&chuck_tools::close_up(text)))), &[]))),
        Entry::Act { markup: m } => {
            // kept by an older Chuck, in its own colours: the words are what matters
            static COLOUR: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
            let rx = COLOUR.get_or_init(|| regex::Regex::new(r#" foreground="[^"]*""#).expect("a fixed pattern"));
            Some(note_row("dim", &markup(&rx.replace_all(m, ""), &[])))
        }
        _ => None,
    }
}

/// A command at work: what it is, and the last lines it printed.
pub(super) struct AtWork {
    pub row: gtk::Box,
    tail: gtk::Label,
    /// Of a thought: for how long by now, what was shown of it last, and whether you want to read more than its last lines.
    thought: Option<(gtk::Label, Rc<RefCell<String>>, Rc<Cell<bool>>)>,
}

/// Its last lines as they come, the older ones paler. (Measured as they will be drawn: a line that was full stays the line it was, and no word is cut.)
fn show_thought(tail: &gtk::Label, t: &str, big: bool) {
    // (nothing around it was drawn yet: what that stands in was)
    let room = std::iter::successors(tail.parent(), |p| p.parent()).map(|p| p.width() - 30).find(|w| *w > 0).unwrap_or(0);
    let text = chuck_tools::close_up(t).lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join("\n");
    let on = tail.create_pango_layout(Some(&text));
    on.set_width(if room > 150 { room } else { 560 } * pango::SCALE);
    on.set_wrap(pango::WrapMode::WordChar);
    on.set_attributes(Some(&crate::plain_look(&text)));
    let all: Vec<&str> = (0..on.line_count()).filter_map(|i| on.line_readonly(i)).filter_map(|l| {
        let from = l.start_index() as usize;
        text.get(from..from + l.length() as usize).map(str::trim)
    }).filter(|l| !l.is_empty()).collect();
    let most = if big { 14 } else { 3 };
    let lines = &all[all.len().saturating_sub(most)..];
    let shown = lines.join("\n");
    let attrs = crate::plain_look(&shown);
    if all.len() > most {
        let mut at = 0u32;
        for (l, alpha) in lines.iter().zip([24_000, 44_000]) {
            let mut a = pango::AttrInt::new_foreground_alpha(alpha);
            a.set_start_index(at);
            a.set_end_index(at + l.len() as u32);
            attrs.insert(a);
            at += l.len() as u32 + 1;
        }
    }
    tail.set_label(&shown);
    tail.set_attributes(Some(&attrs)); // (after the words: a label takes its plain look again with new ones)
    tail.set_visible(!lines.is_empty());
}

impl AtWork {
    /// It thinks: for how long, and what about.
    fn thinking(big: Rc<Cell<bool>>) -> AtWork {
        let col = gtk::Box::new(gtk::Orientation::Vertical, 0);
        col.add_css_class("did-live");
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let icon = crate::icons::image("spark");
        icon.set_margin_end(2);
        row.append(&icon);
        let v = label("Thinking", &["did-verb"]);
        v.set_wrap(false);
        row.append(&crate::motion::Lit::new(&v));
        let clock = label("", &["did-result"]);
        clock.set_wrap(false);
        row.append(&clock);
        let more = crate::icons::image("right");
        more.set_opacity(0.7);
        more.add_css_class("unfold-arrow");
        row.append(&more);
        let b = gtk::Button::builder().child(&row).halign(gtk::Align::Start).build();
        b.add_css_class("did");
        b.set_tooltip_text(Some("Read along"));
        if big.get() { b.add_css_class("open") }
        col.append(&b);
        let tail = label("", &["thought-tail"]);
        tail.set_wrap(false);
        tail.set_ellipsize(pango::EllipsizeMode::End);
        tail.set_visible(false);
        col.append(&tail);
        let last: Rc<RefCell<String>> = Rc::default();
        let (t, l, g) = (tail.clone(), last.clone(), big.clone());
        b.connect_clicked(move |b| {
            stay(b);
            g.set(!g.get());
            if g.get() { b.add_css_class("open") } else { b.remove_css_class("open") }
            show_thought(&t, &l.borrow(), g.get());
        });
        AtWork { row: col, tail, thought: Some((clock, last, big)) }
    }

    fn thinks(&self, secs: u64, text: &str) {
        let Some((clock, last, big)) = &self.thought else { return };
        clock.set_label(&format!("{}:{:02}", secs / 60, secs % 60));
        show_thought(&self.tail, text, big.get());
        last.replace(text.to_string());
    }

    fn new(tool: &str, cmd: &str) -> AtWork {
        let col = gtk::Box::new(gtk::Orientation::Vertical, 0);
        col.add_css_class("did-live");
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        row.add_css_class("did");
        let icon = crate::icons::image("now");
        icon.set_margin_end(2);
        row.append(&icon);
        let (does, what, code) = chuck_runtime::words::doing(tool, cmd);
        let words = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let v = label(does, &["did-verb"]);
        v.set_wrap(false);
        words.append(&v);
        let w = label(&one_line(&what, 160), if code { &["did-what", "did-code"] } else { &["did-what"] });
        w.set_wrap(false);
        w.set_ellipsize(pango::EllipsizeMode::End);
        words.append(&w);
        row.append(&crate::motion::Lit::new(&words));
        col.append(&row);
        let tail = label("", &["panel-mono", "did-tail"]);
        tail.set_wrap(false);
        tail.set_ellipsize(pango::EllipsizeMode::End);
        tail.set_visible(false);
        col.append(&tail);
        AtWork { row: col, tail, thought: None }
    }

    pub fn printed(&self, all: &str) {
        let last: Vec<&str> = all.lines().rev().map(str::trim_end).filter(|l| !l.is_empty()).take(4).collect();
        let text = last.into_iter().rev().collect::<Vec<_>>().join("\n");
        self.tail.set_label(&crate::shown(&text));
        self.tail.set_visible(!text.is_empty());
    }

    pub fn gone(self) {
        if let Some(p) = self.row.parent().and_downcast::<gtk::Box>() {
            p.remove(&self.row);
            // (steps with nothing among them leave no gap where they would be)
            if let Some(lane) = p.parent().filter(|_| p.first_child().is_none()) {
                let any = std::iter::successors(lane.first_child(), |c| c.next_sibling()).any(|c| if c.is::<Unfold>() { c.is_visible() } else { c.first_child().is_some() });
                lane.set_visible(any);
            }
        }
    }
}

/// The picture beside a turn the job took.
fn turn(words: &str) -> &'static str {
    let named = [("the answer", "book"), ("Checking", "pulse"), ("A look at", "pulse"), ("Working in", "folder"), ("Finding the cause", "search"),
                 ("starting again", "undo"), ("repeating itself", "undo"), ("notes", "list"), ("used up", "clock")];
    if words.ends_with(" · right") {
        return "check";
    }
    named.iter().find(|n| words.contains(n.0)).map_or("info", |n| n.1)
}

/// A line among the steps that isn't one: a warning, a turn the job took.
fn note_row(kind: &str, words: &gtk::Label) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 0);
    // (a grid: see `list_row`)
    let two = gtk::Grid::builder().column_spacing(10).build();
    row.append(&two);
    row.add_css_class("did");
    row.add_css_class(match kind { "warn" => "did-warn", "step" => "did-step", _ => "did-dim" });
    let icon = crate::icons::image(match kind { "warn" => "warn", "step" => turn(&words.text()), _ => "info" });
    icon.set_valign(gtk::Align::Start);
    icon.set_margin_top(2);
    two.attach(&icon, 0, 0, 1, 1);
    words.add_css_class("did-note");
    two.attach(words, 1, 0, 1, 1);
    row
}

/// Does it open by itself (a page, a picture, a document, a film)?
fn opens(f: &Path) -> bool {
    let ext = f.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    ["html", "htm", "svg", "png", "jpg", "jpeg", "gif", "webp", "pdf", "docx", "xlsx", "pptx", "odt", "ods", "odp", "epub",
     "mp4", "webm", "mkv", "mov", "avi", "mp3", "m4a", "ogg", "opus", "flac", "wav"].contains(&ext.as_str())
}

/// What a job made or changed that opens by itself: what it wrote, and what
/// it says it made (a command did) if that is `since` it began. The folder
/// comes last, if anything changed there.
pub(super) fn made(folder: &Path, gate: &chuck_core::DoneGate, said: &str, since: std::time::SystemTime) -> Vec<String> {
    let mut files: Vec<PathBuf> = Vec::new();
    let mut wrote = false;
    let mut add = |p: PathBuf| {
        if opens(&p) && p.is_file() && !files.contains(&p) {
            files.push(p);
        }
    };
    for e in &gate.evidence {
        if let chuck_core::EvidenceKind::Diff { files: f, .. } = &e.kind {
            wrote |= !f.is_empty();
            f.iter().for_each(|x| add(folder.join(x)));
        }
    }
    // (names stand in `…` or **…**, or as a word)
    let marked = said.split("**").flat_map(|t| t.split('`'));
    let words = said.split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric() && !matches!(c, '/' | '~' | '.' | '_')).trim_end_matches('.'));
    for name in marked.chain(words).map(str::trim).filter(|n| n.len() < 300 && opens(Path::new(n))) {
        let p = chuck_sandbox::resolve(name, folder).unwrap_or_else(|| folder.join(name));
        if p.metadata().and_then(|m| m.modified()).is_ok_and(|t| t >= since) {
            add(p);
        }
    }
    files.truncate(4);
    // (of a whole computer the folder is the one the file is in)
    let dir = if chuck_sandbox::whole_computer(folder) { files.first().and_then(|f| f.parent()).map(Path::to_path_buf) } else { (wrote || !files.is_empty()).then(|| folder.to_path_buf()) };
    files.iter().chain(&dir).map(|p| p.display().to_string()).collect()
}

/// Buttons that open what a job made, at the foot of the card that says it is done.
fn open_buttons(add: &dyn Fn(&gtk::Button), what: &[String]) {
    for (i, p) in what.iter().map(PathBuf::from).enumerate().filter(|(_, p)| p.exists()) {
        let dir = p.is_dir();
        let name = if dir { "Open the folder".to_string() } else { format!("Open {}", p.file_name().map(|n| n.to_string_lossy()).unwrap_or_default()) };
        let l = gtk::Label::builder().label(crate::shown(&name)).ellipsize(pango::EllipsizeMode::Middle).max_width_chars(34).build();
        // (it is cut when it is long, and not because it can be)
        l.set_width_chars((name.chars().count() * 6 / 7).min(24) as i32);
        let b = gtk::Button::builder().child(&l).build();
        b.add_css_class("card-btn");
        if i == 0 && !dir {
            b.add_css_class("suggested-action");
        }
        b.set_tooltip_text(Some(&p.display().to_string()));
        b.connect_clicked(move |_| launch(p.clone()));
        add(&b);
    }
}

/// Why a job paused, first and plainly, then what was still open.
pub(super) fn paused_text(gaps: &[String]) -> String {
    let why = gaps.first().map(String::as_str).unwrap_or("it stopped");
    let why = why.trim_start_matches("stopped by the kernel: ").trim_end_matches('.');
    let cause = if why.contains("spending limit") {
        format!("Your spending limit stopped it ({why}). Raise the limit, or set it to 0 for none, then press **Keep going**.")
    } else if why.contains("budget") {
        "This job used up what one job may spend. **Keep going** gives it the same again.".to_string()
    } else if why.contains("stuck") {
        "Chuck was going round in circles. Say what to try differently, or press **Keep going**.".to_string()
    } else if why.contains("stopped by you") || why == "stopped" {
        "You stopped it.".to_string()
    } else if let Some(said) = why.split_once("stopped without finishing: ").map(|w| w.1.trim()) {
        // (what it said is worth reading where it says why)
        if said.split_whitespace().count() < 8 { "The AI said that it was done, but it isn't there yet. **Keep going** sends it back to work.".to_string() } else { format!("The AI stopped before it was done. It said: {said}") }
    } else {
        format!("It had to stop: {why}.")
    };
    let rest = chuck_runtime::words::still_open(gaps.get(1..).unwrap_or(&[]));
    if rest.is_empty() {
        cause
    } else {
        format!("{cause}\n\nStill to do:\n{}", rest.iter().map(|g| format!("- {}", crate::sentence(g))).collect::<Vec<_>>().join("\n"))
    }
}

/// A button for a card's foot.
fn foot_button(text: &str, class: &str, tip: &str) -> gtk::Button {
    let b = gtk::Button::with_label(text);
    b.add_css_class("card-btn");
    b.set_valign(gtk::Align::Center);
    if !class.is_empty() {
        b.add_css_class(class);
    }
    if !tip.is_empty() {
        b.set_tooltip_text(Some(tip));
    }
    b
}

/// A quiet word beside a card's buttons.
fn note(text: &str) -> gtk::Label {
    let l = label(text, &["foot-note"]);
    l.set_hexpand(true);
    l
}

/// A card that has its answer: the buttons go, what was said stays.
pub(super) fn answered(foot: &gtk::Box, text: &str) {
    while let Some(c) = foot.first_child() {
        foot.remove(&c);
    }
    foot.append(&label(text, &["answered"]));
    calm_down(foot);
    // the keyboard was in what went away: what you type next goes into the box below, not nowhere
    let Some(w) = foot.root().and_downcast::<gtk::Window>() else { return };
    let away = gtk::prelude::GtkWindowExt::focus(&w).is_none_or(|f| !f.is::<gtk::Text>() && !f.is::<gtk::TextView>());
    if let Some(i) = INPUT.with(|i| i.borrow().clone()).filter(|i| away && i.is_mapped() && i.root() == foot.root()) {
        i.grab_focus();
    }
}

/// An answered card no longer asks for attention.
fn calm_down(foot: &gtk::Box) {
    if let Some(c) = foot.parent() {
        for class in ["ask-card", "crit-card"] {
            if c.has_css_class(class) {
                c.remove_css_class(class);
                c.add_css_class("info-card");
            }
        }
    }
}

/// Something waits for the user: Chuck pops up, and the desktop says so
/// when they're looking at something else.
pub(super) fn attention(st: &State, title: &str, text: &str) {
    if st.behind {
        // (which one it is: another conversation is open)
        let about = st.saved.entries.iter().find_map(|e| match e { Entry::User { text } => Some(one_line(text, 50)), _ => None }).unwrap_or_default();
        notify(st, &format!("chuck-{}", st.saved.id), &format!("{title}: {about}"), &one_line(text, 160));
    } else if !st.ui.window.is_active() {
        notify(st, "chuck-waiting", title, &one_line(text, 160));
    }
}

/// May it? What it wants to do, why, and what each answer allows.
/// A line of Chuck's own with `code` in it, as code.
fn prose_of(line: &str, class: &str) -> Words {
    let mut out = String::new();
    for (i, part) in line.split('`').enumerate() {
        out.push_str(&if i % 2 == 1 { format!("<tt>{}</tt>", crate::md::escape(part)) } else { crate::md::escape(part) });
    }
    Words::new(markup(&spaced(&out), &[class]))
}

pub(super) fn confirm(st: &mut State, shared: &Shared, command: String, why: String, outside: Vec<String>, critical: bool, always: String) {
    let kind = if critical && why.contains("it runs a program") { "This runs something unchecked. Sure?" } else if critical { "This can't be undone. Sure?" } else if outside.is_empty() { "May I do this?" } else { "This reaches outside the folder. May I?" };
    attention(st, "Chuck needs your yes", &command);
    let (c, body, foot) = card(kind, if critical { "crit-card" } else { "ask-card" });
    let cmd = label(&command, &["cmd-text"]);
    cmd.set_selectable(true);
    let cmd = Words::code(cmd, "sh");
    // a long one scrolls inside the card: all of it can be read, and the buttons stay in sight
    let (lines, chars) = (command.lines().count(), command.chars().count());
    let frame = gtk::Box::new(gtk::Orientation::Vertical, 0);
    frame.add_css_class("cmd-block");
    body.append(&frame);
    if lines > 12 || chars > 900 {
        frame.append(&crate::wrap::AsTall::new(&gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).propagate_natural_height(true)
            .max_content_height(230).child(&cmd).build()));
        body.append(&label(&format!("It's a long one ({}): scroll to see all of it.", if lines > 1 { format!("{lines} lines") } else { format!("{chars} characters") }),
                           &["card-why"]));
    } else {
        frame.append(&cmd);
    }
    let mut first = why.chars();
    let why_line = first.next().map(|c| c.to_uppercase().collect::<String>() + first.as_str()).unwrap_or_default();
    body.append(&prose_of(&format!("{why_line}{}", if why_line.ends_with(['.', '!', '?', '…']) { "" } else { "." }), "card-why"));
    if !outside.is_empty() {
        body.append(&label(&format!("It reaches: {}", outside.iter().map(|p| super::menus::tilde(Path::new(p))).collect::<Vec<_>>().join(", ")), &["card-why"]));
    }
    let mut choices = vec![(foot_button(if critical { "Do it anyway" } else { "Yes, once" },
                                        if critical { "destructive-action" } else { "suggested-action" }, ""), "yes", "yes, once")];
    if !critical && !always.is_empty() {
        choices.push((foot_button("Yes, for this job", "", &format!("Allows {always}, until the job ends")), "always", "yes, for this job"));
    }
    choices.push((foot_button("No", "", "It isn't done, and Chuck finds another way or explains"), "no", "no"));
    let tx = st.running.as_ref().map(|r| r.answers.clone());
    let buttons: Vec<(glib::WeakRef<gtk::Button>, &str)> = choices.iter().map(|(b, w, _)| (b.downgrade(), *w)).collect();
    let say: Rc<dyn Fn(&str) -> bool> = Rc::new(move |text| {
        let grant = typed_grant(text);
        // (what nothing brings back takes the whole word)
        let word = match grant { Some("yes" | "always") if critical && !text.trim().eq_ignore_ascii_case("yes") => "no", g => g.unwrap_or("no") };
        let pick = buttons.iter().find(|b| b.1 == word).or(buttons.first().filter(|_| word == "always"));
        if let Some(b) = pick.and_then(|p| p.0.upgrade()) {
            b.emit_clicked();
        }
        grant.is_some()
    });
    let id = st.saved.id.clone();
    for (b, word, said) in choices {
        let id = id.clone();
        let (tx, f, sh, cmd, kind) = (tx.clone(), foot.downgrade(), shared.clone(), command.clone(), kind.to_string());
        b.connect_clicked(move |_| {
            if let Some(tx) = &tx {
                let _ = tx.send(word.into());
            }
            // after this click is over: the buttons it came from are about to go
            let (f, sh, cmd, kind, id) = (f.upgrade(), sh.clone(), cmd.clone(), kind.clone(), id.clone());
            crate::next(move || {
                if let Some(f) = f {
                    answered(&f, &format!("You said {said}."));
                }
                within(&mut sh.borrow_mut(), &id, |st| st.record(Entry::Card { kind, class: if critical { "crit-card".into() } else { "ask-card".into() },
                                                                               text: format!("```\n{cmd}\n```\n\nYou said **{said}**."), opens: vec![] }));
            });
        });
        foot.append(&b);
    }
    if !critical && setup::access_of(&Settings::load(), &st.folder) == chuck_sandbox::Access::Guarded {
        foot.append(&note("Full access, below, stops the questions."));
    }
    st.append(&c);
    st.waits(Waits { foot, by_hand: critical, hint: "Yes or no, or say what to do instead", say: Some(say) }, None);
    st.lane = None;
    let how = if critical { "Have a look at it, and click." } else if st.aloud() { "What it is, is on the screen. Say yes or no." } else { "What it is, is on the screen." };
    aloud::asks(st, &format!("{kind} {why_line}. {how}"));
}

/// A card that waits for the user, and what a message typed in the box
/// below means to it. (-> it was the answer, and nothing else)
#[derive(Clone)]
pub(super) struct Waits {
    pub foot: gtk::Box,
    /// Words aren't enough for it: it takes a click, or something typed that nobody should hear.
    pub by_hand: bool,
    /// What the box below says meanwhile.
    pub hint: &'static str,
    say: Option<Rc<dyn Fn(&str) -> bool>>,
}

impl State {
    /// Something waits for an answer. Its field gets the keyboard, but only when it is in sight: whoever reads
    /// further up stays there, and the button at the end of the view says what is below.
    fn waits(&mut self, w: Waits, field: Option<gtk::Widget>) {
        self.waiting.retain(Waits::open);
        self.waiting.push(w);
        if self.behind {
            return;
        }
        if self.follow.get() {
            if let Some(f) = field {
                f.grab_focus();
            }
        } else {
            self.ui.asked.replace(field.map(|f| f.downgrade()));
        }
        self.jump_says();
    }

    /// The button back down says when a question waits there.
    pub(super) fn jump_says(&self) {
        let asks = self.waiting.iter().any(Waits::open);
        self.ui.jump.set_label(if asks { "Chuck asks you something" } else { "More below" });
        if asks {
            self.ui.jump.add_css_class("asks");
        } else {
            self.ui.jump.remove_css_class("asks");
            self.ui.asked.take();
        }
    }
}

impl Waits {
    pub fn open(&self) -> bool {
        !self.foot.first_child().is_some_and(|c| c.has_css_class("answered"))
    }
}

/// The last card that waits here hears what was typed. -> it was its answer.
pub(super) fn answer(st: &State, text: &str) -> bool {
    st.waiting.iter().rev().find(|w| w.open()).and_then(|w| w.say.clone()).is_some_and(|say| say(text))
}

/// What a typed reply to "May I?" says: yes, for the whole job, no, or
/// something else (then it is a no, and Chuck hears the words).
fn typed_grant(text: &str) -> Option<&'static str> {
    let t: String = text.to_lowercase().chars().filter(|c| c.is_alphanumeric() || *c == ' ').collect();
    let t = t.split_whitespace().filter(|w| !matches!(*w, "please" | "pls" | "just" | "then" | "chuck")).collect::<Vec<_>>().join(" ");
    match t.as_str() {
        "yes" | "y" | "yep" | "yeah" | "yea" | "ya" | "ok" | "okay" | "sure" | "go" | "ok do it" | "go ahead" | "do it" | "yes do it" | "yes go ahead" | "fine" | "yes once" => Some("yes"),
        "always" | "yes always" | "yes for this job" | "for this job" | "yes to all" => Some("always"),
        "no" | "n" | "nope" | "dont" | "do not" | "stop" | "never" | "no dont" | "nah" => Some("no"),
        _ => None,
    }
}

/// The password sudo wants: hidden, straight to sudo, kept nowhere.
pub(super) fn secret(st: &mut State, prompt: &str, key: Option<&str>) {
    attention(st, if key.is_some() { "Chuck needs a key of yours" } else { "Chuck needs your password" }, prompt);
    let (c, body, foot) = card(&key.map_or("Your password".to_string(), |k| format!("Your key · {k}")), "ask-card");
    body.append(&label(prompt, &["prose"]));
    let entry = gtk::PasswordEntry::builder().hexpand(true).show_peek_icon(true).placeholder_text(if key.is_some() { "Paste it" } else { "Password" }).build();
    let (ok, no) = (foot_button("Continue", "suggested-action", ""), foot_button("Not now", "", if key.is_some() { "It looks for a way without it" } else { "The command isn't run" }));
    foot.append(&entry);
    foot.append(&ok);
    foot.append(&no);
    let tx = st.running.as_ref().map(|r| r.answers.clone());
    let given = if key.is_some() { "Given to this job's commands. It isn't kept after." } else { "Given to sudo for this job. It isn't kept." };
    // (weakly: the field would hold itself, and stay in memory after it was answered)
    let give: Rc<dyn Fn(bool)> = {
        let (entry, foot) = (entry.downgrade(), foot.downgrade());
        Rc::new(move |yes| {
            let Some((entry, foot)) = entry.upgrade().zip(foot.upgrade()) else { return };
            let word = if yes { entry.text().to_string() } else { String::new() };
            if yes && word.is_empty() {
                return;
            }
            entry.set_text("");
            if let Some(tx) = &tx {
                let _ = tx.send(word);
            }
            crate::next(move || answered(&foot, if yes { given } else { "Not given." }));
        })
    };
    let g = give.clone();
    ok.connect_clicked(move |_| g(true));
    let g = give.clone();
    no.connect_clicked(move |_| g(false));
    entry.connect_activate(move |_| give(true));
    st.append(&c);
    let hint = if key.is_some() { "The key goes in the field above, not here" } else { "The password goes in the field above, not here" };
    st.waits(Waits { foot, by_hand: true, hint, say: None }, Some(entry.upcast()));
    st.lane = None;
    aloud::asks(st, if key.is_some() { "I need a key of yours for this. Paste it on the card, or click not now." } else { "I need your password for this. Type it on the card, or click not now." });
}

/// A question, with the ways to go Chuck offers.
pub(super) fn ask(st: &mut State, shared: &Shared, question: String, options: Vec<chuck_runtime::events::Choice>) {
    let ways: Vec<&str> = options.iter().map(|o| o.label.trim_end_matches('.')).collect();
    let heard = match &ways[..] {
        [rest @ .., last] if !rest.is_empty() && st.aloud() => format!("{question}\n\nYou can say: {}, or {last}.", rest.join(", ")),
        _ => question.clone(),
    };
    aloud::asks(st, &heard);
    attention(st, "Chuck has a question", &question);
    let (c, body, foot) = card("A question for you", "ask-card");
    body.append(&render(&question));
    let entry = gtk::Entry::builder().hexpand(true)
        .placeholder_text(if options.is_empty() { "Your answer" } else { "Or say what you want instead" }).build();
    let btn = foot_button("Answer", "suggested-action", "");
    foot.append(&entry);
    foot.append(&btn);
    let tx = st.running.as_ref().map(|r| r.answers.clone());
    let picks = gtk::Box::new(gtk::Orientation::Vertical, 6);
    // (weakly: what stands on the card calls this)
    let (f2, p2, sh, q, id) = (foot.downgrade(), picks.downgrade(), shared.clone(), question.clone(), st.saved.id.clone());
    let send: Rc<dyn Fn(String)> = Rc::new(move |a: String| {
        if a.trim().is_empty() {
            return;
        }
        if let Some(tx) = &tx {
            let _ = tx.send(a.clone());
        }
        if let Some(p) = p2.upgrade() {
            p.set_sensitive(false);
        }
        let (f2, sh, q, id) = (f2.upgrade(), sh.clone(), q.clone(), id.clone());
        crate::next(move || {
            if let Some(f) = f2 {
                answered(&f, &format!("You said: {a}"));
            }
            within(&mut sh.borrow_mut(), &id, |st| st.record(Entry::Card { kind: "A question for you".into(), class: "info-card".into(),
                                                                           text: format!("{q}\n\n**You:** {a}"), opens: vec![] }));
        });
    });
    for o in &options {
        let row = gtk::Box::new(gtk::Orientation::Vertical, 2);
        // (a grid: see `list_row`)
        let top = gtk::Grid::builder().column_spacing(10).build();
        // (short enough for the others to be in sight: what is sent is all of it)
        let name = label(&chuck_core::evidence::clip(&o.label, 300), &["prose"]);
        name.set_hexpand(true);
        top.attach(&name, 0, 0, 1, 1);
        if o.recommended {
            let tag = label("Chuck's pick", &["pick-tag"]);
            tag.set_wrap(false);
            tag.set_valign(gtk::Align::Center);
            top.attach(&tag, 1, 0, 1, 1);
        }
        row.append(&top);
        if !o.why.is_empty() {
            row.append(&label(&chuck_core::evidence::clip(&o.why, 600), &["sub"]));
        }
        let b = gtk::Button::builder().child(&row).hexpand(true).build();
        b.add_css_class("ask-option");
        if o.recommended {
            b.add_css_class("ask-pick");
        }
        b.set_tooltip_text(Some(if o.recommended { "What it does if you don't answer" } else { "Go this way" }));
        let (s2, l) = (send.clone(), o.label.clone());
        b.connect_clicked(move |_| s2(l.clone()));
        picks.append(&b);
    }
    if !options.is_empty() {
        body.append(&picks);
    }
    let (e2, s2) = (entry.clone(), send.clone());
    btn.connect_clicked(move |_| s2(e2.text().to_string()));
    let s3 = send.clone();
    entry.connect_activate(move |e| s3(e.text().to_string()));
    st.append(&c);
    // (what you type in the box below is the answer, too)
    // (nor is the keyboard taken from words you have begun)
    let field = (!st.aloud() && st.ui.input.buffer().char_count() == 0).then(|| entry.upcast());
    st.waits(Waits { foot, by_hand: false, hint: "Type your answer, or pick one above", say: Some(Rc::new(move |t| { send(t.to_string()); true })) }, field);
    st.lane = None;
}

/// A device's health: the verdict, what's wrong first, and what's fine one
/// What a check has besides its warnings: the same count of what is fine as its verdict, and the facts by their own name.
fn rest(fine: &[&chuck_device::health::Finding]) -> String {
    use chuck_device::health::Level;
    match (fine.iter().filter(|f| f.level == Level::Good).count(), fine.len()) {
        (0, _) => "Good to know".into(),
        (good, all) if good == all => format!("What is fine ({good})"),
        (good, all) => format!("What is fine ({good}), and good to know ({})", all - good),
    }
}

/// click away.
fn health_card(r: &chuck_device::health::Report, go: Option<Rc<dyn Fn(Do)>>) -> gtk::Box {
    use chuck_device::health::Level;
    let (bad, warn) = (r.count(Level::Bad), r.count(Level::Warn));
    let here = r.device == chuck_device::THIS;
    let tried = r.device == chuck_runtime::bench::ITSELF;
    let (c, body, foot) = card(&if tried { "How the AI did".to_string() } else { format!("Health of {}", if here { "this computer" } else { &r.device }) },
                               if bad > 0 { "crit-card" } else if warn > 0 { "gap-card" } else { "done-card" });
    body.append(&label(&if tried { chuck_runtime::bench::verdict_of(r) } else { r.verdict() }, &["verdict"]));
    body.append(&label(&format!("{} · {} {}", r.what, if tried { "done" } else { "checked" }, crate::when(&r.when)), &["sub"]));
    let row = |f: &chuck_device::health::Finding| {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        row.add_css_class("finding");
        let m = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        for c in ["finding-mark", match f.level { Level::Bad => "mark-bad", Level::Warn => "mark-warn", Level::Good => "mark-good", Level::Info => "mark-info" }] {
            m.add_css_class(c);
        }
        m.set_valign(gtk::Align::Start);
        row.append(&m);
        let col = gtk::Box::new(gtk::Orientation::Vertical, 1);
        col.set_hexpand(true);
        col.append(&label(&capital(&f.title), &["finding-title"]));
        if !f.detail.is_empty() {
            let d = markup(&md::inline(&md::escape(&capital(&f.detail))), &["finding-detail"]);
            d.set_selectable(true);
            col.append(&d);
        }
        if !f.fix.is_empty() && f.level <= Level::Warn {
            col.append(&markup(&md::inline(&md::escape(&capital(&f.fix))), &["finding-fix"]));
        }
        row.append(&col);
        row
    };
    for f in r.findings.iter().filter(|f| f.level <= Level::Warn) {
        body.append(&row(f));
    }
    let record = r.findings.iter().find(|f| tried && f.title == chuck_runtime::bench::RECORD);
    let fine: Vec<_> = r.findings.iter().filter(|f| f.level > Level::Warn && record.is_none_or(|r| r.title != f.title)).collect();
    if !fine.is_empty() {
        let inner = gtk::Box::new(gtk::Orientation::Vertical, 0);
        for f in &fine {
            inner.append(&row(f));
        }
        let e = Unfold::new(&if bad + warn > 0 && tried { format!("What came out right ({})", fine.len()) } else if bad + warn > 0 { rest(&fine) } else if tried { "What it did".to_string() } else { "What was checked".to_string() });
        e.add_css_class("lane-older");
        e.set_child(&inner);
        e.set_expanded(bad + warn == 0);
        body.append(&e);
    }
    if tried {
        if let Some(p) = record.map(|f| PathBuf::from(&f.detail)).filter(|p| p.is_file()) {
            let open = foot_button("Read what was said", "", "Every word between Chuck and the AI, for whoever wants to know why");
            open.connect_clicked(move |_| attach::launch(p.clone()));
            foot.append(&open);
        }
        if let Some(go) = go {
            let again = foot_button("Try again", "", "After you chose another AI, say");
            again.connect_clicked(move |_| go(Do::Send("/bench".into())));
            foot.append(&again);
        }
    } else if r.device == chuck_runtime::doctor::ITSELF {
        // (what Chuck itself needs is set up by you, on the page for it)
        if let Some(go) = go {
            if let Some(f) = r.findings.iter().find(|f| f.level <= Level::Warn) {
                let at = match f.title.as_str() {
                    "The AI" | "Models" => "ai", "Spending" | "Sandbox" | "This folder" => "jobs", "Web search" | "Browser" | "Blocked pages" => "web",
                    "Voice" | "Voice input" => "voice", "MCP servers" => "tools", _ => "about" };
                let open = foot_button("Open Settings", "suggested-action", "At the page for the first of these");
                let g = go.clone();
                open.connect_clicked(move |_| g(Do::Settings(at)));
                foot.append(&open);
            }
            let again = foot_button("Check again", "", "");
            again.connect_clicked(move |_| go(Do::Send("/doctor".into())));
            foot.append(&again);
        }
    } else if let Some(go) = go {
        if bad + warn > 0 {
            let fix = foot_button("Fix it", "suggested-action", "Chuck goes through what's wrong and repairs it");
            let (g, r2) = (go.clone(), r.clone());
            fix.connect_clicked(move |b| {
                b.set_sensitive(false);
                g(Do::Fix(Box::new(r2.clone())));
            });
            foot.append(&fix);
        }
        let again = foot_button("Check again", "", "");
        let name = r.device.clone();
        again.connect_clicked(move |_| go(Do::Check(name.clone())));
        foot.append(&again);
    }
    c
}

impl State {
    pub(super) fn append(&mut self, w: &impl IsA<gtk::Widget>) {
        self.ui.transcript.append(w);
        let at = self.drawing.unwrap_or(self.saved.entries.len());
        self.drawn.push_back((w.clone().upcast(), at));
        // (words that were being written are there already)
        if self.drawing.is_none() && !self.behind && !w.has_css_class("bot-row") {
            crate::glide::arrives(w);
        }
        if !self.behind {
            self.ui.stack.set_visible_child_name("chat");
        }
    }

    /// Record an entry and draw it.
    pub(super) fn add(&mut self, e: Entry) {
        self.draw(&e);
        self.saved.entries.push(e);
        self.unsaved = true;
        self.shed();
    }

    /// The oldest parts of a long conversation leave the screen (and the
    /// memory they take) while you follow its end: they are kept, a click away.
    fn shed(&mut self) {
        // (never while you're reading further up, or something waits for you)
        if self.drawn.len() <= ON_SCREEN.0 || !(self.follow.get() || self.behind) || self.waiting.iter().any(Waits::open) {
            return;
        }
        while self.drawn.len() > ON_SCREEN.1 {
            if let Some((w, _)) = self.drawn.pop_front() {
                if w.parent().as_ref() == Some(self.ui.transcript.upcast_ref()) {
                    self.ui.transcript.remove(&w);
                }
            }
        }
        let from = self.drawn.front().map_or(0, |d| d.1);
        self.earlier(from);
    }

    /// "Show N earlier", above what is shown.
    fn earlier(&mut self, from: usize) {
        if let Some(b) = self.more.take().filter(|b| b.parent().is_some()) {
            self.ui.transcript.remove(&b);
        }
        if from == 0 {
            return;
        }
        let more = gtk::Button::with_label(&format!("Show {from} earlier"));
        more.add_css_class("pill-sm");
        more.set_halign(gtk::Align::Center);
        more.set_margin_top(12);
        if let Some(go) = self.go.clone() {
            more.connect_clicked(move |_| go(Do::Earlier(from)));
        }
        self.ui.transcript.prepend(&more);
        self.more = Some(more);
    }

    /// More of the earlier parts, above what is shown (which begins with the
    /// entry `to`): what you are reading stays where it is.
    pub(super) fn show_earlier(&mut self, to: usize) {
        let from = super::fold::begin_at(&self.saved.entries, to, 400);
        let view = self.stage.ancestor(gtk::ScrolledWindow::static_type()).and_downcast::<gtk::ScrolledWindow>();
        let first = self.drawn.front().map(|d| d.0.clone());
        let place = view.zip(first).and_then(|(v, f)| height_in(&f, &v).map(|y| (f, y)));
        let (lane, drawn) = (self.lane.take(), std::mem::take(&mut self.drawn));
        // (drawn aside, then put in: nothing that is there is touched)
        let shown = std::mem::replace(&mut self.ui.transcript, super::transcript());
        self.draw_kept(from, to);
        let older = std::mem::replace(&mut self.ui.transcript, shown);
        self.lane = lane;
        self.earlier(from);
        let mut above: Option<gtk::Widget> = self.more.clone().filter(|_| from > 0).and_upcast();
        while let Some(w) = older.first_child() {
            older.remove(&w);
            self.ui.transcript.insert_child_after(&w, above.as_ref());
            above = Some(w);
        }
        self.drawn.extend(drawn);
        self.follow.set(false);
        self.hold.set(place);
    }

    /// What was held back until its line was there: now it is.
    pub(super) fn unhold(&mut self) {
        for e in std::mem::take(&mut self.held) {
            self.add(e);
        }
    }

    /// Record an entry that's already on screen (an answered card).
    pub(super) fn record(&mut self, e: Entry) {
        self.saved.entries.push(e);
        self.unsaved = true;
    }

    /// A line among the steps: `warn`, `step` or `dim`.
    pub(super) fn say(&mut self, kind: &str, text: impl Into<String>) {
        self.add(Entry::Note { kind: kind.into(), text: text.into() });
    }

    /// A command started: its line is there while it runs.
    pub(super) fn running(&mut self, id: AgentId, tool: &str, cmd: &str) {
        self.not_running(id);
        let live = AtWork::new(tool, cmd);
        self.lane();
        if let Some(l) = &self.lane {
            l.now.append(&live.row);
            l.shown();
            crate::glide::arrives(&live.row);
        }
        self.at_work.insert(id, live);
    }

    /// What it is thinking, once it does so for a moment.
    pub(super) fn thinks(&mut self, id: AgentId, secs: u64, text: &str) {
        if !self.at_work.get(&id).is_some_and(|w| w.thought.is_some()) {
            if secs < 2 {
                return;
            }
            self.not_running(id);
            let live = AtWork::thinking(self.reads_along.clone());
            self.lane();
            if let Some(l) = &self.lane {
                l.now.append(&live.row);
                l.shown();
                crate::glide::arrives(&live.row);
            }
            self.at_work.insert(id, live);
        }
        if let Some(w) = self.at_work.get(&id) {
            w.thinks(secs, text);
        }
    }

    /// The thought is over. A long one can be read again.
    pub(super) fn thought(&mut self, id: AgentId, secs: u64, text: &str) {
        self.not_running(id);
        if secs >= 10 {
            self.add(Entry::Did { tool: "thought".into(), arg: chuck_runtime::words::span(secs), ok: true, summary: String::new(),
                                  out: chuck_runtime::musing::gist(text, 12_000) });
        }
    }

    pub(super) fn not_running(&mut self, id: AgentId) {
        if let Some(l) = self.at_work.remove(&id) {
            l.gone();
        }
    }

    /// The lane of steps under the last words, begun when there is none.
    fn lane(&mut self) {
        if self.lane.is_none() {
            let root = gtk::Box::new(gtk::Orientation::Vertical, 1);
            root.add_css_class("lane");
            let older_box = gtk::Box::new(gtk::Orientation::Vertical, 1);
            let older = Unfold::new("");
            older.add_css_class("lane-older");
            older.set_child(&older_box);
            older.set_visible(false);
            let folded: Rc<RefCell<Vec<Entry>>> = Rc::default();
            let (steps, into) = (folded.clone(), older_box.clone());
            older.connect_expanded_notify(move |x| {
                stay(x);
                if x.is_expanded() {
                    crate::panel::clear(&into);
                    steps.borrow().iter().filter_map(step_row).for_each(|w| into.append(&w));
                }
            });
            let into = older_box.clone();
            older.connect_shut(move |_| crate::panel::clear(&into));
            root.append(&older);
            let recent = gtk::Box::new(gtk::Orientation::Vertical, 1);
            root.append(&recent);
            let now = gtk::Box::new(gtk::Orientation::Vertical, 1);
            root.append(&now);
            self.append(&root);
            self.lane = Some(Lane { older, older_box, folded, recent, last: VecDeque::new(), now });
        }
    }

    /// One more line in it, folding the oldest once it's long: still there,
    /// one click away.
    fn step(&mut self, e: &Entry) {
        self.lane();
        let (Some(lane), Some(w)) = (self.lane.as_mut(), step_row(e)) else { return };
        lane.recent.append(&w);
        lane.shown();
        lane.last.push_back(e.clone());
        if lane.last.len() > LANE_KEEP {
            if let (Some(first), Some(was)) = (lane.recent.first_child(), lane.last.pop_front()) {
                lane.recent.remove(&first);
                if lane.older.is_expanded() {
                    lane.older_box.append(&first);
                }
                lane.folded.borrow_mut().push(was);
                let n = lane.folded.borrow().len();
                lane.older.set_label(&format!("{n} earlier step{}", if n == 1 { "" } else { "s" }));
                lane.older.set_visible(true);
            }
        }
    }

    /// A button that does `what` when pressed, once.
    fn does(&self, b: &gtk::Button, what: Do) {
        if let Some(go) = self.go.clone() {
            b.connect_clicked(move |b| {
                b.set_sensitive(false);
                go(what.clone());
            });
        }
    }

    /// What can be done with something you said: copied, or changed and sent again.
    fn with_yours(&self, text: &str) -> gtk::Box {
        let tools = gtk::Box::new(gtk::Orientation::Horizontal, 2);
        tools.add_css_class("row-tools");
        tools.set_valign(gtk::Align::End);
        tools.append(&copy_button(text));
        if let Some(go) = self.go.clone() {
            let b = crate::icons::button("pencil");
            b.set_tooltip_text(Some("Change it and send it again"));
            let text = text.to_string();
            b.connect_clicked(move |_| go(Do::Again(text.clone())));
            tools.append(&b);
        }
        tools
    }

    /// The job that paused went on, or is over: its card doesn't offer to go on any more.
    pub(super) fn settle_paused(&self) {
        let mut row = self.ui.transcript.first_child();
        while let Some(w) = row {
            if let Some(foot) = w.last_child().filter(|f| f.has_css_class("keep-going")) {
                foot.set_visible(false);
            }
            row = w.next_sibling();
        }
    }

    /// What a job changed that didn't come to its end, and the way back from it: under its card, while no other came after it.
    fn back_here(&self, body: &gtk::Box) {
        let at = self.drawing.unwrap_or(self.saved.entries.len());
        if self.saved.entries.get(at + 1..).unwrap_or(&[]).iter().any(is_work) { return }
        let row = crate::wrap::Wrap::new(8, false);
        for c in ["finished-foot", "of-last-job"] { row.add_css_class(c) }
        back_buttons(&row);
        body.append(&row);
    }

    /// The way to a limit that stopped a job, right there.
    fn limits(&self, text: &str, foot: &gtk::Box) {
        if text.contains("spending limit") {
            let raise = foot_button("Spending limits…", "", "");
            if let Some(go) = self.go.clone() {
                raise.connect_clicked(move |_| go(Do::Settings("jobs")));
            }
            foot.append(&raise);
        }
    }

    pub(super) fn draw(&mut self, e: &Entry) {
        match e {
            Entry::Pasted { paths } => self.append(&super::attach::sent(paths)),
            Entry::User { text } if chuck_tools::close_up(text).trim().is_empty() => {}
            Entry::User { text } | Entry::Steer { text } => {
                let steer = matches!(e, Entry::Steer { .. });
                // (at its own height: a newer GTK asks how wide it is in that height else, and complains of the answer)
                let row = gtk::Grid::builder().row_spacing(2).column_spacing(4).halign(gtk::Align::End).valign(gtk::Align::Start).build();
                row.add_css_class("user-row");
                if steer {
                    row.attach(&label("while it worked", &["steer-note"]), 1, 0, 1, 1);
                }
                let bubble = gtk::Box::new(gtk::Orientation::Vertical, 0);
                bubble.add_css_class("user-bubble");
                if steer {
                    bubble.add_css_class("steer-bubble");
                }
                bubble.append(&yours(text, &self.folder));
                row.attach(&bubble, 1, 1, 1, 1);
                row.attach(&self.with_yours(text), 0, 1, 1, 1);
                self.append(&row);
                self.lane = None;
            }
            // (nothing in it to read: nothing to draw)
            Entry::Lead { text, .. } if chuck_tools::close_up(text).is_empty() => {}
            Entry::Lead { text, .. } => {
                // (one that was seen being written stays where it is)
                let new = self.grown.is_none() && self.drawing.is_none() && !self.behind;
                let mut r = self.grown.take().unwrap_or_else(Reply::new);
                r.show(&super::fold::as_words(text));
                if new {
                    crate::glide::arrives(&r.row);
                }
                if self.ui.transcript.last_child().as_ref() != Some(r.row.upcast_ref()) {
                    off_screen(self, r.row.upcast_ref());
                    self.append(&r.row);
                } else {
                    // (there was less when its first words came: it is this entry now, whatever was done meanwhile)
                    let (row, at) = (r.row.clone().upcast::<gtk::Widget>(), self.drawing.unwrap_or(self.saved.entries.len()));
                    self.drawn.retain(|d| d.0 != row);
                    self.drawn.push_back((row, at));
                }
                self.lane = None;
            }
            Entry::Did { .. } | Entry::Note { .. } | Entry::Act { .. } => self.step(e),
            Entry::Worked { .. } | Entry::Before { .. } => {}
            Entry::Card { kind, class, text, opens } if class == "done-card" && kind.get(..4).is_some_and(|k| k.eq_ignore_ascii_case("done")) => {
                let at = self.drawing.unwrap_or(self.saved.entries.len());
                let after = self.saved.entries.get(at + 1..).unwrap_or(&[]);
                let folds = after.iter().position(|e| matches!(e, Entry::Worked { .. })).is_some_and(|i| super::fold::Turn::ended(&self.saved.entries, at + 1 + i).is_some_and(|t| t.folds()));
                let col = finished(self, kind, text, opens, !after.iter().any(is_work), folds);
                if self.drawing.is_none() && !self.behind {
                    crate::glide::arrives(&col);
                }
                self.append(&col);
                self.lane = None;
            }
            Entry::Card { kind, class, text, opens } => {
                // (a question that has its answer doesn't ask any more)
                let (c, body, foot) = card(kind, if class == "ask-card" { "info-card" } else { class });
                let (text, back) = if class == "gap-card" { back_from(text) } else { (text.as_str(), false) };
                body.append(&render(text));
                if back { self.back_here(&body) }
                if let Some(head) = c.first_child().and_downcast::<gtk::Box>() {
                    head.append(&tools(self, text));
                }
                self.limits(text, &foot);
                if kind.eq_ignore_ascii_case("not connected") {
                    let b = foot_button("Connect an AI…", "suggested-action", "");
                    if let Some(go) = self.go.clone() {
                        b.connect_clicked(move |_| go(Do::Settings("ai")));
                    }
                    foot.append(&b);
                }
                // (only while it is the last thing here)
                if class == plan::CARD && (self.drawing.is_none() || self.running.is_none() && self.plan_here().is_some_and(|t| t == text)) {
                    let b = foot_button("Do it", "suggested-action", "All of it, as it says there");
                    self.does(&b, Do::Plan);
                    foot.append(&b);
                    foot.append(&note("Or say below what should be different. Nothing has been changed yet."));
                    foot.add_css_class("plan-goes");
                } else if class == plan::CARD {
                    c.add_css_class("settled");
                }
                open_buttons(&|b| foot.append(b), opens);
                self.append(&c);
                self.lane = None;
            }
            Entry::Paused { head, text } => {
                let (c, body, foot) = card(head, "gap-card");
                let (text, back) = back_from(text);
                body.append(&render(text));
                if back { self.back_here(&body) }
                if let Some(h) = c.first_child().and_downcast::<gtk::Box>() {
                    h.append(&tools(self, text));
                }
                // (only the last one that paused can be carried on, and only until it is)
                self.settle_paused();
                let last = self.drawing.is_none() || self.running.is_none() && self.saved.entries.iter().rfind(|e| matches!(e, Entry::Paused { .. })) == Some(e);
                if last && self.paused_here(false).is_some() {
                    let btn = foot_button("Keep going", "suggested-action", "Carry on exactly where it stopped, with another job budget");
                    self.does(&btn, Do::Continue);
                    foot.append(&btn);
                    self.limits(text, &foot);
                    foot.append(&note("Everything it knows is kept."));
                    foot.add_css_class("keep-going");
                }
                self.append(&c);
                self.lane = None;
            }
            Entry::Gallery { query, items } => {
                let one = items.len() == 1;
                let (c, body, _foot) = card(&if one { "Picture".to_string() } else { format!("Pictures · {}", items.len()) }, "info-card");
                body.append(&label(query, &["panel-dim"]));
                crate::media::gallery(&body, items);
                self.append(&c);
                self.lane = None;
            }
            Entry::Videos { query, items } => {
                let (c, body, _foot) = card(&format!("Videos · {}", items.len()), "info-card");
                body.append(&label(query, &["panel-dim"]));
                let proxy = Settings::load().str("proxy").map(String::from);
                crate::media::videos(&body, items, proxy);
                self.append(&c);
                self.lane = None;
            }
            Entry::Browser(b) => {
                let c = browser_card(b);
                self.append(&c);
                self.lane = None;
            }
            Entry::Handoff { request } => {
                let (c, body, foot) = card("Left for you to send", "info-card");
                body.append(&render(request));
                let btn = foot_button("Do it", "suggested-action", "");
                self.does(&btn, Do::Send(request.clone()));
                foot.append(&btn);
                self.append(&c);
                self.lane = None;
            }
            Entry::Health { report } => {
                let c = health_card(report, self.go.clone());
                self.append(&c);
                self.lane = None;
            }
        }
    }

    /// Draw a whole saved conversation: its end at once, the rest when it's
    /// asked for (a long one has thousands of rows).
    pub(super) fn redraw(&mut self) {
        if !self.behind {
            self.ui.talk_view.gives_way();
        }
        let all = self.saved.entries.len();
        let from = super::fold::begin_at(&self.saved.entries, all, SHOWN_AT_FIRST);
        while let Some(c) = self.ui.transcript.first_child() {
            self.ui.transcript.remove(&c);
        }
        self.lane = None;
        self.typing = None;
        self.at_work.clear();
        self.drawn.clear();
        self.more = None;
        self.earlier(from);
        self.draw_kept(from, all);
        if !self.behind {
            self.glide.rest();
            crate::glide::arrives(&self.ui.transcript);
            self.ui.stack.set_visible_child_name(if self.saved.entries.is_empty() { "welcome" } else { "chat" });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_yes_is_a_yes_and_anything_else_is_heard() {
        assert_eq!(["Yes!", "ok, do it", "go ahead please", "for this job", "Nope.", "don't"].map(typed_grant),
                   [Some("yes"), Some("yes"), Some("yes"), Some("always"), Some("no"), Some("no")]);
        assert_eq!(["use trash instead", "yes but only the logs", ""].map(typed_grant), [None; 3]);
    }

    #[test]
    fn what_a_job_made_is_one_click_away() {
        let d = std::env::temp_dir().join(format!("chuck-made-{}", std::process::id()));
        std::fs::create_dir_all(d.join("Videos")).unwrap();
        for f in ["Videos/my film.mp4", "old.mp4", "a.html", "a.css", "data.sqlite"] {
            std::fs::write(d.join(f), "x").unwrap();
        }
        let now = std::time::SystemTime::now();
        std::fs::File::options().write(true).open(d.join("old.mp4")).unwrap().set_modified(now - Duration::from_secs(9000)).unwrap();
        let since = now - Duration::from_secs(60);
        let mut gate = chuck_core::DoneGate::new("x", chuck_core::Scale::Small);
        let p = |f: &str| d.join(f).display().to_string();
        // made by a command, and named in what it says; not what was there before, and nothing it doesn't have
        let said = "It is in **Videos/my film.mp4**, out of old.mp4 (none.mp4 is gone), see a.html.";
        assert_eq!(made(&d, &gate, said, since), [p("Videos/my film.mp4"), p("a.html"), d.display().to_string()]);
        assert!(made(&d, &gate, "All is well.", since).is_empty());
        let files = vec!["a.css".to_string(), "a.html".to_string()];
        gate.record(chuck_core::AgentId(1), vec![], chuck_core::EvidenceKind::Diff { files, added: 1, removed: 0, patch: String::new() }, true);
        assert_eq!(made(&d, &gate, "`a.html` is ready", since), [p("a.html"), d.display().to_string()]);
        std::fs::remove_dir_all(d).unwrap();
    }
}

#[cfg(test)]
mod why {
    #[test]
    fn why_it_paused_is_said_plainly() {
        let t = |w: &str| super::paused_text(&[w.to_string(), "no evidence".to_string()][..1]);
        assert!(t("Chuck stopped without finishing: Done.").starts_with("The AI said that it was done, but it isn't there yet."));
        assert!(t("Chuck stopped without finishing: I need the password of the database, and nobody has given it to me").contains("I need the password of the database"));
        assert_eq!(t("stopped by you"), "You stopped it.");
    }
}
