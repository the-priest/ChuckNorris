//! Skills in the window: the names a slash starts, the list that comes up
//! while one is typed, and their page in Settings.

use super::*;
use chuck_runtime::skills::{self, get, From, Shelf, Skill};
use chuck_tools::named::{self, Name};
use std::sync::mpsc;
use std::time::Instant;

thread_local! {
    /// Where the user works, and what there is there: (folder, looked up when, the skills).
    static KNOWN: RefCell<(PathBuf, Option<Instant>, Rc<Vec<Skill>>)> = RefCell::default();
}

/// The skills of the folder the user works in count from now on.
pub(super) fn here(folder: &Path) {
    KNOWN.with_borrow_mut(|k| if k.0 != folder { *k = (folder.into(), None, Rc::default()) });
}

/// Something was added, taken away or switched.
fn changed() {
    KNOWN.with_borrow_mut(|k| k.1 = None);
}

/// Those that a slash and their name start.
pub(super) fn commands() -> Rc<Vec<Skill>> {
    KNOWN.with_borrow_mut(|(at, when, what)| {
        if when.is_none_or(|t| t.elapsed() > Duration::from_secs(10)) {
            *what = Rc::new(Shelf::open(Some(at.as_path()).filter(|p| !p.as_os_str().is_empty())).commands().cloned().collect());
            *when = Some(Instant::now());
        }
        what.clone()
    })
}

/// Is `/debugging` a skill?
pub(super) fn is_one(cmd: &str) -> bool {
    cmd.strip_prefix('/').is_some_and(|n| skills::valid(n) && commands().iter().any(|k| k.name == n))
}

// ------------------------------------------------------------------ while a command is typed

/// The commands and skills that begin (or go on) with what is typed after the slash.
fn matching(typed: &str) -> Vec<(String, String)> {
    let Some(q) = typed.strip_prefix('/').filter(|q| !q.contains(|c: char| c.is_whitespace() || c == '/')) else { return vec![] };
    let q = q.to_lowercase();
    let all: Vec<(String, String)> = help::commands().chain(commands().iter().map(|k| (format!("/{}", k.name), k.purpose().to_string()))).collect();
    let rank = |c: &str| {
        let n = &c[1..];
        if n.starts_with(&q) { 0 } else if n.split('-').any(|p| p.starts_with(&q)) { 1 } else if q.len() > 2 && n.contains(&q) { 2 } else { 9 }
    };
    let mut v: Vec<(u8, usize, &(String, String))> = all.iter().enumerate().map(|(i, x)| (rank(&x.0), i, x)).filter(|x| x.0 < 9).collect();
    v.sort_by_key(|x| (x.0, x.1));
    let mut seen = std::collections::HashSet::new();
    v.into_iter().filter(|x| seen.insert(x.2.0.clone())).map(|x| x.2.clone()).collect()
}

/// The icon a file goes by.
fn picture_of(name: &str) -> &'static str {
    match name.rsplit_once('.').map_or("", |n| n.1).to_lowercase().as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "heic" | "avif" | "ico" | "tiff" => "image",
        "mp4" | "mkv" | "webm" | "mov" | "avi" => "video",
        "mp3" | "ogg" | "opus" | "wav" | "flac" | "m4a" => "speaker",
        "csv" | "tsv" | "xlsx" | "xls" | "ods" => "table",
        "md" | "txt" | "pdf" | "docx" | "doc" | "odt" | "rtf" | "pptx" | "odp" | "log" | "tex" | "" => "page",
        "json" | "toml" | "yaml" | "yml" | "ini" | "conf" | "cfg" | "lock" | "xml" | "env" => "settings",
        "zip" | "gz" | "xz" | "zst" | "7z" | "tar" | "iso" | "deb" | "rpm" => "save",
        _ => "code",
    }
}

/// What is in the folder the user works in, looked through beside the window: (which folder, when, what there is).
#[derive(Default)]
struct There {
    folder: PathBuf,
    when: Option<Instant>,
    all: Rc<Vec<Name>>,
    /// It is being looked through right now.
    busy: bool,
}

/// What comes up over the box while a command, or a file's name after an @, is typed.
pub(super) struct Suggest {
    pop: gtk::Popover,
    list: gtk::ListBox,
    scroll: gtk::ScrolledWindow,
    names: RefCell<Vec<String>>,
    input: gtk::TextView,
    /// Sent away with Esc: it stays away for this word.
    away: Cell<bool>,
    there: RefCell<There>,
    /// Where the @ of the name being typed stands (in characters); none: a command is.
    at: Cell<Option<i32>>,
}

impl Suggest {
    pub fn on(input: &gtk::TextView, over: &impl IsA<gtk::Widget>) -> Rc<Suggest> {
        let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Browse).build();
        list.add_css_class("suggest");
        let scroll = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).propagate_natural_height(true).max_content_height(300)
            .child(&crate::motion::Marked::list(&list, 9.0)).build();
        list.set_adjustment(Some(&scroll.vadjustment()));
        let pop = gtk::Popover::builder().autohide(false).has_arrow(false).position(gtk::PositionType::Top).child(&scroll).build();
        pop.add_css_class("suggest-pop");
        // (it never takes the keys away from the box)
        pop.set_can_focus(false);
        pop.set_offset(0, -6);
        pop.set_parent(over);
        let s = Rc::new(Suggest { pop, list, scroll, names: RefCell::default(), input: input.clone(), away: Cell::new(false),
            there: RefCell::default(), at: Cell::new(None) });
        let w = Rc::downgrade(&s);
        input.buffer().connect_changed(move |_| if let Some(s) = w.upgrade() { s.look() });
        // (the cursor is moved into a name, or out of one)
        let w = Rc::downgrade(&s);
        input.buffer().connect_cursor_position_notify(move |_| if let Some(s) = w.upgrade() { if s.pop.is_visible() && s.at.get().is_some() { s.look() } });
        let w = Rc::downgrade(&s);
        s.list.connect_row_activated(move |_, r| if let Some(s) = w.upgrade() { s.take(r.index(), false) });
        let focus = gtk::EventControllerFocus::new();
        let w = Rc::downgrade(&s);
        focus.connect_leave(move |_| if let Some(s) = w.upgrade() { s.pop.popdown() });
        input.add_controller(focus);
        let p = s.pop.clone();
        over.connect_destroy(move |_| crate::away(&p));
        s
    }

    fn typed(&self) -> String {
        let b = self.input.buffer();
        b.text(&b.start_iter(), &b.end_iter(), false).to_string()
    }

    /// The name after an @ that is being typed where the cursor is. -> (where its @ stands, what there is of it)
    fn naming(&self) -> Option<(i32, String)> {
        let b = self.input.buffer();
        if b.has_selection() {
            return None;
        }
        // (a name is on one line; a long text isn't gone through at each letter)
        let to = b.iter_at_offset(b.cursor_position());
        let mut from = to;
        from.set_line_offset(0);
        let line = b.text(&from, &to, false).to_string();
        let (at, typed) = named::typing(&line, line.len())?;
        Some((from.offset() + line[..at].chars().count() as i32, typed.to_string()))
    }

    /// The files there are, as far as they are known; what is old or not known yet is looked up, and comes then.
    fn files(self: &Rc<Self>) -> Rc<Vec<Name>> {
        let folder = KNOWN.with_borrow(|k| k.0.clone());
        let mut t = self.there.borrow_mut();
        if t.folder != folder {
            *t = There { folder: folder.clone(), ..There::default() };
        }
        if !t.busy && t.when.is_none_or(|w| w.elapsed() > Duration::from_secs(8)) {
            t.busy = true;
            let (w, of) = (Rc::downgrade(self), folder.clone());
            crate::beside(move || named::names(&folder, Duration::from_millis(2500)), move |all| {
                let Some(s) = w.upgrade() else { return };
                {
                    let mut t = s.there.borrow_mut();
                    if t.folder != of { return }
                    (t.all, t.when, t.busy) = (Rc::new(all), Some(Instant::now()), false);
                }
                // (under the hand that is choosing: what is marked stays marked)
                let marked = s.list.selected_row().and_then(|r| s.names.borrow().get(r.index() as usize).cloned());
                s.look();
                if let Some(i) = marked.and_then(|m| s.names.borrow().iter().position(|n| *n == m)).filter(|_| s.at.get().is_some()) {
                    s.list.select_row(s.list.row_at_index(i as i32).as_ref());
                }
            });
        }
        t.all.clone()
    }

    fn look(self: &Rc<Self>) {
        if let Some((at, typed)) = self.naming() {
            return self.look_for_files(at, &typed);
        }
        if self.at.take().is_some() {
            self.names.borrow_mut().clear();
        }
        let t = self.typed();
        if !t.starts_with('/') || t.contains(char::is_whitespace) {
            self.away.set(false);
            return self.pop.popdown();
        }
        let found = matching(&t);
        // (nothing to choose: it is all there)
        if self.away.get() || found.is_empty() || found.len() == 1 && found[0].0 == t || !self.input.has_focus() {
            return self.pop.popdown();
        }
        let names: Vec<String> = found.iter().map(|f| f.0.clone()).collect();
        if *self.names.borrow() != names {
            while let Some(c) = self.list.first_child() {
                self.list.remove(&c);
            }
            // (the names stand in a column of their own)
            let same = gtk::SizeGroup::new(gtk::SizeGroupMode::Horizontal);
            for (name, what) in &found {
                let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
                row.add_css_class("suggest-row");
                let n = label(name, &["cmd"]);
                n.set_wrap(false);
                n.set_valign(gtk::Align::Center);
                let held = gtk::Box::new(gtk::Orientation::Horizontal, 0);
                held.append(&n);
                same.add_widget(&held);
                let w = label(what, &["suggest-what"]);
                w.set_wrap(false);
                w.set_ellipsize(pango::EllipsizeMode::End);
                w.set_hexpand(true);
                row.append(&held);
                row.append(&w);
                self.list.append(&row);
            }
            *self.names.borrow_mut() = names;
        }
        self.come_up();
    }

    /// The files and folders that fit what is typed after an @.
    fn look_for_files(self: &Rc<Self>, at: i32, typed: &str) {
        if self.at.replace(Some(at)) != Some(at) {
            self.away.set(false);
            self.names.borrow_mut().clear();
        }
        if self.away.get() || !self.input.has_focus() {
            return self.pop.popdown();
        }
        let all = self.files();
        let folder = self.there.borrow().folder.clone();
        let found = named::matching(&all, &folder, typed, 40);
        // (nothing to choose: it is all there)
        if found.is_empty() || found.len() == 1 && found[0] == typed {
            return self.pop.popdown();
        }
        if *self.names.borrow() == found && self.pop.is_visible() {
            return;
        }
        if *self.names.borrow() != found {
            while let Some(c) = self.list.first_child() {
                self.list.remove(&c);
            }
            for path in &found {
                let dir = path.ends_with('/');
                let (place, name) = path.trim_end_matches('/').rsplit_once('/').unwrap_or(("", path.trim_end_matches('/')));
                let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
                row.add_css_class("suggest-row");
                let i = crate::icons::image(if dir { "folder" } else { picture_of(name) });
                i.add_css_class("suggest-icon");
                let n = label(name, &["suggest-file"]);
                n.set_wrap(false);
                n.set_ellipsize(pango::EllipsizeMode::Middle);
                let w = label(place, &["suggest-what"]);
                w.set_wrap(false);
                // (the end of a long place says more than its beginning)
                w.set_ellipsize(pango::EllipsizeMode::Start);
                w.set_hexpand(true);
                row.append(&i);
                row.append(&n);
                row.append(&w);
                self.list.append(&row);
            }
            *self.names.borrow_mut() = found;
        }
        self.come_up();
    }

    fn come_up(&self) {
        self.list.select_row(self.list.row_at_index(0).as_ref());
        self.scroll.vadjustment().set_value(0.0);
        if let Some(over) = self.pop.parent() {
            self.pop.set_size_request((over.width() - 24).clamp(280, 640), -1);
        }
        self.pop.popup();
    }

    /// Row `i` goes into the box. `into`: of a folder, on to what is in it.
    fn take(&self, i: i32, into: bool) {
        let Some(name) = self.names.borrow().get(i.max(0) as usize).cloned() else { return };
        self.pop.popdown();
        let b = self.input.buffer();
        if let Some(at) = self.at.get() {
            let into = into && name.ends_with('/');
            let put = named::written(&name);
            b.begin_user_action();
            let mut to = b.iter_at_offset(b.cursor_position());
            b.delete(&mut b.iter_at_offset(at), &mut to);
            // (in the middle of a sentence the space after it is there)
            let spaced = to.char().is_whitespace() && !to.ends_line();
            b.insert(&mut to, &if into { put.trim_end_matches('"').to_string() } else if spaced { put } else { put + " " });
            if spaced && !into {
                to.forward_char();
                b.place_cursor(&to);
            }
            b.end_user_action();
            self.input.grab_focus();
            return;
        }
        b.begin_user_action();
        b.delete(&mut b.start_iter(), &mut b.end_iter());
        b.insert(&mut b.start_iter(), &format!("{name} "));
        b.end_user_action();
        b.place_cursor(&b.end_iter());
        self.input.grab_focus();
    }

    /// A key pressed in the box. -> it was for the list
    pub fn key(&self, key: gdk::Key) -> bool {
        if !self.pop.is_visible() {
            return false;
        }
        let at = self.list.selected_row().map_or(0, |r| r.index());
        let n = self.names.borrow().len() as i32;
        let go = |to: i32| {
            if let Some(r) = self.list.row_at_index(to.rem_euclid(n.max(1))) {
                self.list.select_row(Some(&r));
                // (seen, also when it is further down)
                if let Some(b) = r.compute_bounds(&self.list) {
                    self.scroll.vadjustment().clamp_page(b.y() as f64, (b.y() + b.height()) as f64);
                }
            }
        };
        match key {
            gdk::Key::Down => go(at + 1),
            gdk::Key::Up => go(at - 1),
            gdk::Key::Tab => self.take(at, true),
            gdk::Key::Return | gdk::Key::KP_Enter => {
                // (typed whole, it is sent as it stands)
                let whole = self.naming().map_or_else(|| self.typed(), |n| n.1);
                if self.names.borrow().contains(&whole) {
                    self.pop.popdown();
                    return false;
                }
                self.take(at, false);
            }
            gdk::Key::Escape => {
                self.away.set(true);
                self.pop.popdown();
            }
            _ => return false,
        }
        true
    }
}

// ------------------------------------------------------------------ Settings

pub(super) fn small(text: &str) -> gtk::Button {
    let b = gtk::Button::with_label(text);
    b.add_css_class("pill-sm");
    b.set_valign(gtk::Align::Center);
    b
}

/// A window over Settings, with its text.
pub(super) fn sheet(title: &str, child: &impl IsA<gtk::Widget>, w: i32, h: i32) -> adw::Dialog {
    let view = adw::ToolbarView::new();
    let head = crate::head();
    head.add_css_class("set-head");
    view.add_top_bar(&head);
    view.set_content(Some(child));
    let d = adw::Dialog::builder().title(title).content_width(w).content_height(h).child(&view).build();
    // (a dialog that may get narrow says how narrow)
    d.set_width_request(360);
    d.set_height_request(300);
    d
}

/// What a skill says, as it reads.
fn text_sheet(title: &str, about: &str, small_print: &str, body: &str) -> (adw::Dialog, gtk::Box) {
    let col = gtk::Box::new(gtk::Orientation::Vertical, 14);
    col.add_css_class("skill-sheet");
    col.append(&label(about, &["skill-about"]));
    if !small_print.is_empty() {
        col.append(&label(small_print, &["skill-from"]));
    }
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    col.append(&buttons);
    col.append(&cards::render(body));
    let clamp = adw::Clamp::builder().maximum_size(720).child(&col).build();
    let scroll = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&clamp).focusable(true).build();
    scroll.add_css_class("fades-dialog");
    let d = sheet(title, &scroll, 700, 720);
    // (or its first words would be marked)
    d.set_focus(Some(&scroll));
    (d, buttons)
}

fn view(k: &Skill, shared: &Shared, over: &impl IsA<gtk::Widget>) {
    let Some(text) = k.text() else { return };
    let (_, body) = skills::front::split(&text);
    let from = k.home().and_then(get::origin);
    let said: Vec<String> = [Some(match k.from { From::Chuck => "Built in".to_string(), f => f.says()[..1].to_uppercase() + &f.says()[1..] }),
        from.map(|f| format!("from {f}")), (!k.by.is_empty() && k.by != "Chuck").then(|| format!("{} {}", if k.from == From::Chuck { "after" } else { "by" }, k.by)),
        (!k.license.is_empty()).then(|| k.license.clone())].into_iter().flatten().collect();
    let (d, buttons) = text_sheet(&k.title, k.purpose(), &said.join(" · "), &chuck_core::evidence::clip(body.trim(), 60_000));
    if !k.no_command {
        let go = small("Use it now");
        go.add_css_class("suggested-action");
        let (sh, d2, typed, top) = (shared.clone(), d.clone(), format!("/{} ", k.name), over.clone().upcast::<gtk::Widget>());
        go.connect_clicked(move |_| {
            d2.close();
            if let Some(s) = top.ancestor(adw::Dialog::static_type()).and_downcast::<adw::Dialog>() {
                s.close();
            }
            let (sh, typed) = (sh.clone(), typed.clone());
            crate::next(move || help::type_in(&sh, &typed));
        });
        buttons.append(&go);
    }
    if let Some(at) = k.home().map(Path::to_path_buf).or_else(|| k.file.clone()) {
        let b = small(if at.is_dir() { "Open its folder" } else { "Open its file" });
        b.connect_clicked(move |_| attach::launch(at.clone()));
        buttons.append(&b);
    }
    d.present(Some(over));
}

/// What was found somewhere, to be let in one by one.
fn found_sheet(found: Vec<get::Found>, done: Rc<dyn Fn()>, over: &impl IsA<gtk::Widget>) {
    let page = adw::PreferencesPage::new();
    let have = Shelf::open(None);
    let warned = found.iter().filter(|f| f.risks.iter().any(|r| r.grave)).count();
    let group = adw::PreferencesGroup::builder().title(if found.len() == 1 { "One skill".to_string() } else { format!("{} skills", found.len()) })
        .description(md::escape(&format!("Chuck follows what a skill says in every job it fits. Look at one before you let it in: click it.{}",
            match warned { 0 => String::new(), 1 => " One of them has something in it that isn't as it should be.".into(), n => format!(" {n} of them have something in them that isn't as it should be.") }))).build();
    page.add(&group);
    let d = sheet("Add skills", &page, 640, 640);
    for f in found {
        let grave = f.risks.iter().any(|r| r.grave);
        let row = adw::ExpanderRow::builder().title(md::escape(&f.title)).subtitle(md::escape(&f.about)).build();
        row.set_subtitle_lines(3);
        let add = small(match have.get(&f.name) { Some(k) if k.from == From::Yours => "Replace yours", _ => "Add" });
        if grave {
            let warn = crate::icons::image("warn");
            warn.add_css_class("risk-grave");
            row.add_prefix(&warn);
        }
        row.add_suffix(&add);
        for r in &f.risks {
            let l = adw::ActionRow::builder().title(md::escape(&(r.what[..1].to_uppercase() + &r.what[1..]))).build();
            l.set_title_lines(0);
            let i = crate::icons::image(if r.grave { "warn" } else { "info" });
            if r.grave {
                i.add_css_class("risk-grave");
            }
            l.add_prefix(&i);
            row.add_row(&l);
        }
        let read = adw::ActionRow::builder().title("What it says").subtitle(md::escape(&format!("{}{}", if f.license.is_empty() { "No licence named" } else { &f.license },
            match f.files.len() { 0 | 1 => String::new(), 2 => ", a file with it".into(), n => format!(", {} files with it", n - 1) }))).activatable(true).build();
        read.add_suffix(&crate::icons::image("right"));
        let (f2, d2) = (f.clone(), d.clone());
        read.connect_activated(move |_| {
            let text = String::from_utf8_lossy(f2.files.get("SKILL.md").map_or(&[][..], |b| b)).into_owned();
            let (w, _) = text_sheet(&f2.title, &f2.about, &f2.from, &chuck_core::evidence::clip(skills::front::split(&text).1.trim(), 60_000));
            w.present(Some(&d2));
        });
        row.add_row(&read);
        let (sure, done, line) = (Cell::new(!grave), done.clone(), row.clone());
        add.connect_clicked(move |b| {
            // (the warnings are read first)
            if !sure.replace(true) {
                line.set_expanded(true);
                b.set_label("Add it all the same");
                b.add_css_class("destructive-action");
                return;
            }
            b.set_sensitive(false);
            match get::put(&skills::dir(), &f) {
                Ok(_) => {
                    b.set_label("Added");
                    b.remove_css_class("destructive-action");
                    done();
                }
                Err(e) => {
                    b.set_label("Couldn't");
                    line.set_subtitle(&md::escape(&e));
                }
            }
        });
        group.add(&row);
    }
    d.present(Some(over));
}

/// One of them in the list: what it is for, whether it is used, and its text at a click.
fn row(k: &Skill, shared: &Shared, again: impl Fn() + 'static) -> adw::ActionRow {
    let row = adw::ActionRow::builder().title(md::escape(&k.title)).subtitle(md::escape(k.purpose())).activatable(true).build();
    row.set_subtitle_lines(2);
    if k.from == From::Yours {
        let x = crate::icons::button("trash");
        x.add_css_class("flat");
        x.set_valign(gtk::Align::Center);
        x.set_tooltip_text(Some("Remove it (kept for a month: chuck kept brings it back)"));
        let (k, r2) = (k.clone(), row.downgrade());
        x.connect_clicked(move |_| match get::remove(&k) {
            Ok(()) => again(),
            Err(e) => if let Some(r) = r2.upgrade() { r.set_subtitle(&md::escape(&e)) },
        });
        row.add_suffix(&x);
    }
    let on = gtk::Switch::builder().active(!k.off).valign(gtk::Align::Center).tooltip_text("May Chuck use it?").build();
    let name = k.name.clone();
    on.connect_active_notify(move |s| {
        let _ = skills::switch(&name, s.is_active());
        changed();
    });
    row.add_suffix(&on);
    let (k, sh) = (k.clone(), shared.clone());
    row.connect_activated(move |r| view(&k, &sh, r));
    row
}

/// Their page in Settings.
pub(super) fn page(shared: &Shared) -> adw::PreferencesPage {
    let page = adw::PreferencesPage::builder().title("Skills").name("skills").icon_name("book").build();
    let top = adw::PreferencesGroup::builder()
        .description("How-tos by people who know the matter. The one that fits is used by itself, and you can start one: type / and its name.").build();
    let auto = adw::SwitchRow::builder().title("Use the one that fits by itself")
        .subtitle("Off: the AI only knows that there are some, and reads one when it thinks of it")
        .active(chuck_store::Settings::load().map.get("skills_auto").and_then(|v| v.as_bool()) != Some(false)).build();
    auto.connect_active_notify(|a| {
        let mut s = chuck_store::Settings::load();
        s.set("skills_auto", a.is_active().into());
        let _ = s.save();
    });
    let place = adw::EntryRow::builder().title("Add some: owner/project on GitHub, an address, a folder").show_apply_button(false).build();
    let look = small("Look");
    place.add_suffix(&look);
    let state = adw::ActionRow::builder().title("Or say it to Chuck: “find me a skill for …”")
        .subtitle(md::escape("Good collections: anthropics/\u{2060}skills · obra/\u{2060}superpowers · mattpocock/\u{2060}skills · vercel-labs/\u{2060}agent-skills")).build();
    state.set_subtitle_lines(0);
    state.set_title_lines(0);
    state.set_subtitle_selectable(true);
    let open = small("Your folder");
    open.set_tooltip_text(Some("Where your own are kept: text files, change them as you like"));
    open.connect_clicked(|_| {
        let d = skills::dir();
        let _ = std::fs::create_dir_all(&d);
        attach::launch(d);
    });
    state.add_suffix(&open);
    top.add(&auto);
    top.add(&place);
    top.add(&state);
    page.add(&top);
    let search = gtk::SearchEntry::builder().placeholder_text("Find one").hexpand(true).build();
    search.add_css_class("find-skill");
    let seek = adw::PreferencesGroup::new();
    seek.add(&search);
    page.add(&seek);

    let groups: Rc<RefCell<Vec<adw::PreferencesGroup>>> = Rc::default();
    let fill: Rc<RefCell<Option<Rc<dyn Fn()>>>> = Rc::default();
    let f: Rc<dyn Fn()> = {
        // (weakly: a page that held itself would never go)
        let (page, groups, shared, fill, search) = (page.downgrade(), groups.clone(), shared.clone(), Rc::downgrade(&fill), search.downgrade());
        Rc::new(move || {
            let (Some(page), Some(search)) = (page.upgrade(), search.upgrade()) else { return };
            changed();
            for g in groups.borrow_mut().drain(..) {
                page.remove(&g);
            }
            let folder = shared.borrow().folder.clone();
            let shelf = Shelf::open(Some(&folder));
            search.set_placeholder_text(Some(&format!("Find one of {}", shelf.skills.len())));
            let again = { let fill = fill.clone(); move || if let Some(f) = fill.upgrade().and_then(|f| f.borrow().clone()) { crate::next(move || f()) } };
            let shared = shared.clone();
            let row = move |k: &Skill| row(k, &shared, again.clone());
            let put = |g: adw::PreferencesGroup| {
                page.add(&g);
                groups.borrow_mut().push(g);
            };
            let said = search.text();
            if !said.trim().is_empty() {
                let found = shelf.find(said.trim());
                let g = adw::PreferencesGroup::builder().title(if found.is_empty() { "None is about that" } else { "Found" }).build();
                for k in found.iter().take(25) {
                    g.add(&row(k));
                }
                return put(g);
            }
            for (from, title, about) in [(From::Project, "This project's", "They came with the folder you work in. They advise; they allow nothing."),
                                         (From::Yours, "Yours", "Those you added, and those Chuck wrote when it had worked something out."),
                                         (From::Others, "From your other AI tools", "Kept in ~/.agents and ~/.claude, and used here, too.")] {
                let of: Vec<&Skill> = shelf.skills.iter().filter(|k| k.from == from).collect();
                if !of.is_empty() {
                    let g = adw::PreferencesGroup::builder().title(title).description(about).build();
                    for k in of {
                        g.add(&row(k));
                    }
                    put(g);
                }
            }
            // (Chuck's own are many: a line for each kind, which opens)
            let g = adw::PreferencesGroup::builder().title("Built in").build();
            for (group, title) in skills::GROUPS {
                let mut of: Vec<Skill> = shelf.skills.iter().filter(|k| k.from == From::Chuck && k.group == *group).cloned().collect();
                // ("A slow computer" stands under S)
                of.sort_by_key(|k| { let t = k.title.to_lowercase(); ["a ", "an ", "the "].iter().find_map(|a| t.strip_prefix(a)).unwrap_or(&t).to_string() });
                if of.is_empty() {
                    continue;
                }
                let some: Vec<&str> = of.iter().take(6).map(|k| k.title.as_str()).collect();
                let kind = adw::ExpanderRow::builder().title(*title).subtitle(md::escape(&format!("{} …", some.join(", ")))).build();
                kind.set_subtitle_lines(1);
                let n = label(&of.len().to_string(), &["dim-label", "numeric"]);
                n.set_wrap(false);
                n.set_valign(gtk::Align::Center);
                kind.add_suffix(&n);
                let (row, made) = (row.clone(), Cell::new(false));
                kind.connect_expanded_notify(move |e| if e.is_expanded() && !made.replace(true) {
                    for k in &of {
                        e.add_row(&row(k));
                    }
                });
                g.add(&kind);
            }
            put(g);
            if !shelf.broken.is_empty() {
                let g = adw::PreferencesGroup::builder().title("Can't be used").build();
                for b in shelf.broken.iter().take(20) {
                    let row = adw::ActionRow::builder().title(md::escape(&menus::tilde(&b.file))).subtitle(md::escape(&b.why)).build();
                    row.set_title_lines(0);
                    g.add(&row);
                }
                page.add(&g);
                groups.borrow_mut().push(g);
            }
        })
    };
    *fill.borrow_mut() = Some(f.clone());
    // (dozens of rows: made when they are looked at, not each time Settings opens)
    let (keep, first) = (fill, Cell::new(true));
    page.connect_map(move |_| if first.replace(false) {
        if let Some(f) = keep.borrow().clone() {
            f();
        }
    });

    let f2 = f.clone();
    search.connect_search_changed(move |_| f2());
    // (Esc empties it first, and closes Settings only then)
    search.connect_stop_search(|s| s.set_text(""));

    let go = {
        let (place, look, state) = (place.clone(), look.clone(), state.clone());
        move || {
            let said = place.text().trim().to_string();
            if said.is_empty() || !look.is_sensitive() {
                return;
            }
            let src = match get::source(&said) {
                Ok(s) => s,
                Err(e) => return state.set_title(&md::escape(&(e[..e.chars().next().map_or(0, char::len_utf8)].to_uppercase() + &e[e.chars().next().map_or(0, char::len_utf8)..]))),
            };
            look.set_sensitive(false);
            state.set_title("Looking what is there …");
            let (tx, rx) = mpsc::channel();
            let _ = std::thread::Builder::new().name("skills-look".into()).spawn(move || {
                let _ = tx.send(get::look(&src));
            });
            let (look, state, place, f) = (look.clone(), state.clone(), place.clone(), f.clone());
            glib::timeout_add_local(Duration::from_millis(100), move || {
                let r = match rx.try_recv() {
                    Ok(r) => r,
                    Err(mpsc::TryRecvError::Empty) => return glib::ControlFlow::Continue,
                    Err(_) => Err("that didn't work".into()),
                };
                look.set_sensitive(true);
                match r {
                    Ok(v) => {
                        state.set_title(&format!("{} found", if v.len() == 1 { "One".to_string() } else { v.len().to_string() }));
                        if place.is_mapped() {
                            found_sheet(v, f.clone(), &place);
                        }
                    }
                    Err(e) => state.set_title(&md::escape(&e)),
                }
                glib::ControlFlow::Break
            });
        }
    };
    let g2 = go.clone();
    place.connect_entry_activated(move |_| g2());
    look.connect_clicked(move |_| go());
    page
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_typed_finds_its_command() {
        let first = |t: &str| matching(t).first().map(|x| x.0.clone()).unwrap_or_default();
        assert_eq!((first("/deb"), first("/che"), first("/won"), first("/und")), ("/debugging".into(), "/check".into(), "/wont-boot".into(), "/undo".into()));
        // a word from the middle of a name does, too
        assert_eq!(matching("/boot").into_iter().map(|x| x.0).collect::<Vec<_>>(), ["/dual-boot", "/wont-boot"]);
        assert!(matching("/").len() > 170, "all of them");
        for none in ["", "check", "/check it", "/etc/fstab", "/zzzz", "/home/"] {
            assert!(matching(none).is_empty(), "{none}");
        }
        assert!(is_one("/debugging") && !is_one("/check") && !is_one("debugging") && !is_one("/") && !is_one("/nope"));
    }
}
