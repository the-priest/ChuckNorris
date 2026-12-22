//! What is drawn in the conversation: the words, and the cards — a
//! question, a yes to give, a password, a health check, what the browser
//! saw, how a job ended.

use super::*;

/// A button that reads `text` aloud, and stops it while it reads (whether
/// replies are read aloud by themselves or not: this is asked for).
pub(super) fn read_aloud(voice: &chuck_voice::Voice, status: &gtk::Label, text: &str) -> gtk::Button {
    let b = gtk::Button::from_icon_name("chuck-speaker-symbolic");
    b.add_css_class("flat");
    b.add_css_class("read-aloud");
    b.set_valign(gtk::Align::Center);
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
        b.set_icon_name("chuck-stop-symbolic");
        b.set_tooltip_text(Some("Stop reading"));
        // back to "read" when it's done (or another one started)
        let (b2, v2, m2) = (b.clone(), voice.clone(), mine.clone());
        glib::timeout_add_local(Duration::from_millis(300), move || {
            if v2.speaking(m2.get()) {
                return glib::ControlFlow::Continue;
            }
            b2.set_icon_name("chuck-speaker-symbolic");
            b2.set_tooltip_text(Some("Read this aloud"));
            glib::ControlFlow::Break
        });
    });
    b
}

pub(super) fn markup(m: &str, classes: &[&str]) -> gtk::Label {
    let l = label("", classes);
    l.set_markup(&crate::shown(m));
    l
}

/// A reply's prose and code, as widgets.
pub(super) fn render(text: &str) -> gtk::Box {
    let b = gtk::Box::new(gtk::Orientation::Vertical, 8);
    for p in md::parse(text) {
        match p {
            Part::Prose(m) => {
                let l = markup(&m, &["prose"]);
                l.set_selectable(true);
                b.append(&l);
            }
            Part::Code { lang, text } => {
                let frame = gtk::Box::new(gtk::Orientation::Vertical, 0);
                frame.add_css_class("code-block");
                if !lang.is_empty() {
                    let k = label(&lang.to_uppercase(), &["card-kind"]);
                    k.set_margin_start(12);
                    k.set_margin_top(6);
                    frame.append(&k);
                }
                let code = label(&text, &["code-body"]);
                code.set_wrap(false);
                code.set_selectable(true);
                let sc = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Automatic)
                    .vscrollbar_policy(gtk::PolicyType::Never).child(&code).build();
                frame.append(&sc);
                b.append(&frame);
            }
            Part::Table { head, rows } => {
                let grid = gtk::Grid::builder().column_spacing(18).row_spacing(0).build();
                grid.add_css_class("md-table");
                let cell = |m: &str, head: bool, row: usize| {
                    let l = markup(&if head { format!("<b>{m}</b>") } else { m.to_string() }, &["prose", "md-cell"]);
                    l.set_selectable(true);
                    l.set_max_width_chars(28);
                    l.set_valign(gtk::Align::Start);
                    if head {
                        l.add_css_class("md-head");
                    } else if row % 2 == 1 {
                        l.add_css_class("md-alt");
                    }
                    l
                };
                for (c, h) in head.iter().enumerate() {
                    grid.attach(&cell(h, true, 0), c as i32, 0, 1, 1);
                }
                for (r, row) in rows.iter().enumerate() {
                    for (c, v) in row.iter().enumerate() {
                        grid.attach(&cell(v, false, r), c as i32, r as i32 + 1, 1, 1);
                    }
                }
                // framed, as wide as it needs up to the chat's width (long cells wrap)
                let frame = gtk::Box::new(gtk::Orientation::Vertical, 0);
                frame.add_css_class("md-table-frame");
                frame.set_halign(gtk::Align::Start);
                frame.append(&grid);
                b.append(&frame);
            }
        }
    }
    b
}

pub(super) fn card(kind: &str, class: &str) -> (gtk::Box, gtk::Box, gtk::Box) {
    let c = gtk::Box::new(gtk::Orientation::Vertical, 0);
    c.add_css_class("card");
    if !class.is_empty() {
        c.add_css_class(class);
    }
    c.set_margin_top(10);
    let head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    head.add_css_class("card-head");
    let k = label(kind, &["card-kind"]);
    k.set_wrap(false);
    k.set_hexpand(true);
    head.append(&k);
    let body = gtk::Box::new(gtk::Orientation::Vertical, 6);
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
    let (c, body, _foot) = card("BROWSER", if n > 0 || !b.failed.is_empty() { "gap-card" } else { "ask-card" });
    let top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let chip = label(&if n > 0 { format!("{n} JS error{}", if n == 1 { "" } else { "s" }) } else { "no JS errors".into() },
                     &["chip", if n > 0 { "chip-bad" } else { "chip-ok" }]);
    chip.set_wrap(false);
    chip.set_valign(gtk::Align::Center);
    top.append(&chip);
    let what = label(&format!("{} · {}×{} · {:.1}s{}{}", b.url, b.size.0, b.size.1, b.ms as f64 / 1000.0,
                              if b.engine.is_empty() { String::new() } else { format!(" · {}", b.engine) },
                              if b.title.is_empty() { String::new() } else { format!(" · {}", b.title) }), &["cmd-text"]);
    what.set_hexpand(true);
    what.set_selectable(true);
    top.append(&what);
    body.append(&top);
    for e in b.errors.iter().take(5) {
        body.append(&markup(&format!("<span foreground=\"#F87171\">✗</span> {}", md::escape(e)), &["cmd-text"]));
    }
    if let Some(p) = b.shot.as_deref().filter(|p| Path::new(p).is_file()) {
        let pic = gtk::Picture::for_filename(p);
        pic.set_content_fit(gtk::ContentFit::Contain);
        pic.set_can_shrink(true);
        pic.set_halign(gtk::Align::Start);
        // as wide as the card allows, never taller than this
        let h = (b.size.1 as f64 * 620.0 / b.size.0.max(1) as f64).clamp(120.0, 320.0);
        pic.set_size_request(-1, h as i32);
        pic.set_tooltip_text(Some(p));
        body.append(&pic);
    }
    if let Some(l) = &b.look {
        body.append(&markup(&format!("<span foreground=\"#8E8E9E\">What it looks like:</span> {}", md::escape(l.trim())),
                            &["prose"]));
    }
    let more = |title: String, items: &[String]| {
        let inner = gtk::Box::new(gtk::Orientation::Vertical, 2);
        for it in items {
            let l = label(it, &["cmd-text"]);
            l.set_selectable(true);
            inner.append(&l);
        }
        let e = gtk::Expander::new(Some(&title));
        e.set_child(Some(&inner));
        e.set_expanded(false);
        e
    };
    for (name, items) in [("JS errors", &b.errors), ("Failed requests", &b.failed), ("Warnings", &b.warnings),
                          ("Actions", &b.steps), ("Not allowed to reach", &b.refused)] {
        if !items.is_empty() && !(name == "JS errors" && items.len() <= 5) {
            body.append(&more(format!("{name} ({})", items.len()), items));
        }
    }
    c
}

pub(super) fn mark(ok: bool) -> &'static str {
    if ok { "<span foreground=\"#4ADE9A\">✓</span>" } else { "<span foreground=\"#F87171\">✗</span>" }
}

/// The files a job made or changed that open by themselves (a page, a
/// picture, a document): buttons that open them, and the folder.
pub(super) fn result_row(folder: &Path, gate: &chuck_core::DoneGate) -> Option<gtk::Box> {
    let mut files: Vec<String> = Vec::new();
    for e in &gate.evidence {
        if let chuck_core::EvidenceKind::Diff { files: f, .. } = &e.kind {
            for x in f {
                if !files.contains(x) {
                    files.push(x.clone());
                }
            }
        }
    }
    let opens = |f: &str| {
        let ext = Path::new(f).extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        ["html", "htm", "svg", "png", "jpg", "jpeg", "gif", "webp", "pdf"].contains(&ext.as_str())
    };
    let shown: Vec<&String> = files.iter().filter(|f| opens(f) && folder.join(f).is_file()).take(4).collect();
    if files.is_empty() {
        return None;
    }
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.add_css_class("result-row");
    row.set_margin_top(6);
    for f in shown {
        let b = gtk::Button::with_label(&format!("▶  Open {}", Path::new(f).file_name().map(|n| n.to_string_lossy())
            .unwrap_or_default()));
        b.add_css_class("suggested-action");
        b.add_css_class("pill-sm");
        b.set_tooltip_text(Some(&folder.join(f).display().to_string()));
        let p = folder.join(f);
        b.connect_clicked(move |_| launch(p.clone()));
        row.append(&b);
    }
    let dir = gtk::Button::with_label("Open folder");
    dir.add_css_class("pill-sm");
    let p = folder.to_path_buf();
    dir.connect_clicked(move |_| launch(p.clone()));
    row.append(&dir);
    Some(row)
}

/// Why a job paused, first and plainly, then what was still open.
pub(super) fn paused_text(gaps: &[String]) -> String {
    let why = gaps.first().map(String::as_str).unwrap_or("it stopped");
    let why = why.trim_start_matches("stopped by the kernel: ");
    let cause = if why.contains("spending limit") {
        format!("**Paused: {why}.** The work itself wasn't finished — your limit stopped it. Raise the limit in \
            Settings › Spending limits (or set 0 for none), then press **Keep going**: it carries on exactly where it \
            stopped.")
    } else if why.contains("budget") {
        format!("**Paused: {why}.** This job's own budget was used up. **Keep going** gives it another one and carries on \
            where it stopped (Settings › Jobs can do that on its own).")
    } else if why.contains("stuck") {
        format!("**Paused: {why}.** Chuck kept repeating itself after being told to replan. Say what to try differently \
            and press **Keep going**, or type `/continue <your hint>`.")
    } else if why.contains("stopped by you") || why == "stopped" {
        "**Stopped by you.** **Keep going** carries on where it stopped.".to_string()
    } else {
        format!("**Paused: {why}.** **Keep going** carries on where it stopped.")
    };
    // what's still open, without what only the model needs to hear about it
    let rest: Vec<String> = gaps.iter().skip(1).filter(|g| !g.contains("reviewed and accepted"))
        .map(|g| g.split(" (run exactly").next().unwrap_or(g).to_string()).collect();
    if rest.is_empty() {
        cause
    } else {
        format!("{cause}\n\nStill open when it paused:\n{}", rest.iter().map(|g| format!("- {g}")).collect::<Vec<_>>().join("\n"))
    }
}

/// A button for a card's foot.
fn foot_button(text: &str, class: &str, tip: &str) -> gtk::Button {
    let b = gtk::Button::with_label(text);
    b.add_css_class("card-btn");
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
}

/// Something waits for the user: Chuck pops up, and the desktop says so
/// when they're looking at something else.
pub(super) fn attention(st: &State, title: &str, text: &str) {
    if !st.ui.window.is_active() {
        notify(st, "chuck-waiting", title, &one_line(text, 160));
    }
}

/// May it? What it wants to do, why, and what each answer allows.
pub(super) fn confirm(st: &mut State, shared: &Shared, command: String, why: String, outside: Vec<String>, critical: bool, always: String) {
    let kind = if critical { "THIS CAN'T BE UNDONE. SURE?" } else if outside.is_empty() { "NEEDS YOUR YES" } else { "OUTSIDE THE FOLDER. MAY IT?" };
    attention(st, "Chuck needs your yes", &command);
    let (c, body, foot) = card(kind, if critical { "crit-card" } else { "ask-card" });
    let cmd = label(&command, &["cmd-text", "cmd-block"]);
    cmd.set_selectable(true);
    body.append(&cmd);
    let mut first = why.chars();
    let why_line = first.next().map(|c| c.to_uppercase().collect::<String>() + first.as_str()).unwrap_or_default();
    body.append(&label(&format!("{why_line}{}", if why_line.ends_with(['.', '!', '?']) { "" } else { "." }), &["card-why"]));
    if !outside.is_empty() {
        body.append(&label(&format!("It reaches: {}", outside.join(", ")), &["card-why"]));
    }
    let mut choices = vec![(foot_button(if critical { "Do it anyway" } else { "Yes, once" },
                                        if critical { "destructive-action" } else { "suggested-action" }, ""), "yes", "yes, once")];
    if !critical && !always.is_empty() {
        choices.push((foot_button("Yes, for this job", "", &format!("Allows {always}, until the job ends")), "always", "yes, for this job"));
    }
    choices.push((foot_button("No", "", "It isn't done, and Chuck finds another way or explains"), "no", "no"));
    let tx = st.running.as_ref().map(|r| r.answers.clone());
    for (b, word, said) in choices {
        let (tx, f, sh, cmd, kind) = (tx.clone(), foot.clone(), shared.clone(), command.clone(), kind.to_string());
        b.connect_clicked(move |_| {
            if let Some(tx) = &tx {
                let _ = tx.send(word.into());
            }
            // after this click is over: the buttons it came from are about to go
            let (f, sh, cmd, kind) = (f.clone(), sh.clone(), cmd.clone(), kind.clone());
            glib::idle_add_local_once(move || {
                answered(&f, &format!("You said {said}."));
                sh.borrow_mut().record(Entry::Card { kind, class: if critical { "crit-card".into() } else { "ask-card".into() },
                                                     text: format!("```\n{cmd}\n```\n\nYou said **{said}**.") });
            });
        });
        foot.append(&b);
    }
    if !critical && setup::access_of(&Settings::load(), &st.folder) == chuck_sandbox::Access::Guarded {
        foot.append(&note("Full access, below, stops the questions."));
    }
    st.append(&c);
    st.waiting.push(foot);
    st.lane = None;
}

/// The password sudo wants: hidden, straight to sudo, kept nowhere.
pub(super) fn secret(st: &mut State, prompt: &str, key: Option<&str>) {
    attention(st, if key.is_some() { "Chuck needs a key of yours" } else { "Chuck needs your password" }, prompt);
    let (c, body, foot) = card(&key.map_or("YOUR PASSWORD".to_string(), |k| format!("YOUR KEY · {k}")), "ask-card");
    body.append(&label(prompt, &["prose"]));
    let entry = gtk::PasswordEntry::builder().hexpand(true).show_peek_icon(true).placeholder_text(if key.is_some() { "Paste it here" } else { "Password" }).build();
    let (ok, no) = (foot_button("Continue", "suggested-action", ""), foot_button("Not now", "", if key.is_some() { "It looks for a way without it" } else { "The command isn't run" }));
    foot.append(&entry);
    foot.append(&ok);
    foot.append(&no);
    let tx = st.running.as_ref().map(|r| r.answers.clone());
    let given = if key.is_some() { "Given to this job's commands. It isn't kept after." } else { "Given to sudo for this job. It isn't kept." };
    let give: Rc<dyn Fn(bool)> = {
        let (entry, foot) = (entry.clone(), foot.clone());
        Rc::new(move |yes| {
            let word = if yes { entry.text().to_string() } else { String::new() };
            if yes && word.is_empty() {
                return;
            }
            entry.set_text("");
            if let Some(tx) = &tx {
                let _ = tx.send(word);
            }
            let f = foot.clone();
            glib::idle_add_local_once(move || answered(&f, if yes { given } else { "Not given." }));
        })
    };
    let g = give.clone();
    ok.connect_clicked(move |_| g(true));
    let g = give.clone();
    no.connect_clicked(move |_| g(false));
    entry.connect_activate(move |_| give(true));
    st.append(&c);
    st.waiting.push(foot);
    st.lane = None;
    entry.grab_focus();
}

/// A question, with the ways to go Chuck offers.
pub(super) fn ask(st: &mut State, shared: &Shared, question: String, options: Vec<chuck_runtime::events::Choice>) {
    speak(st, &question);
    attention(st, "Chuck has a question", &question);
    let (c, body, foot) = card("CHUCK ASKS", "ask-card");
    body.append(&render(&question));
    let entry = gtk::Entry::builder().hexpand(true)
        .placeholder_text(if options.is_empty() { "Your answer" } else { "Or say what you want instead" }).build();
    let btn = foot_button("Answer", "suggested-action", "");
    foot.append(&entry);
    foot.append(&btn);
    let tx = st.running.as_ref().map(|r| r.answers.clone());
    let picks = gtk::Box::new(gtk::Orientation::Vertical, 6);
    let (f2, p2, sh, q) = (foot.clone(), picks.clone(), shared.clone(), question.clone());
    let send: Rc<dyn Fn(String)> = Rc::new(move |a: String| {
        if a.trim().is_empty() {
            return;
        }
        if let Some(tx) = &tx {
            let _ = tx.send(a.clone());
        }
        p2.set_sensitive(false);
        let (f2, sh, q) = (f2.clone(), sh.clone(), q.clone());
        glib::idle_add_local_once(move || {
            answered(&f2, &format!("You said: {a}"));
            sh.borrow_mut().record(Entry::Card { kind: "CHUCK ASKED".into(), class: "ask-card".into(), text: format!("{q}\n\n**You:** {a}") });
        });
    });
    for (i, o) in options.iter().enumerate() {
        let row = gtk::Box::new(gtk::Orientation::Vertical, 2);
        row.append(&label(&format!("{}. {}{}", i + 1, o.label, if o.recommended { "  · recommended" } else { "" }), &["prose"]));
        if !o.why.is_empty() {
            row.append(&label(&o.why, &["sub"]));
        }
        let b = gtk::Button::builder().child(&row).hexpand(true).build();
        b.add_css_class("ask-option");
        if o.recommended {
            b.add_css_class("suggested-action");
        }
        b.set_tooltip_text(Some(if o.recommended { "Chuck's pick: what it does if you don't answer" } else { "Go this way" }));
        let (s2, l) = (send.clone(), o.label.clone());
        b.connect_clicked(move |_| s2(l.clone()));
        picks.append(&b);
    }
    if !options.is_empty() {
        body.append(&picks);
    }
    let (e2, s2) = (entry.clone(), send.clone());
    btn.connect_clicked(move |_| s2(e2.text().to_string()));
    let e3 = entry.clone();
    entry.connect_activate(move |_| send(e3.text().to_string()));
    st.append(&c);
    st.waiting.push(foot);
    st.lane = None;
    entry.grab_focus();
}

/// A device's health: the verdict, what's wrong first, and what's fine one
/// click away.
fn health_card(r: &chuck_device::health::Report, go: Option<Rc<dyn Fn(Do)>>) -> gtk::Box {
    use chuck_device::health::Level;
    let (bad, warn) = (r.count(Level::Bad), r.count(Level::Warn));
    let here = r.device == chuck_device::THIS;
    let (c, body, foot) = card(&format!("HEALTH CHECK · {}", if here { "THIS COMPUTER".to_string() } else { r.device.to_uppercase() }),
                               if bad > 0 { "crit-card" } else if warn > 0 { "gap-card" } else { "done-card" });
    body.append(&label(&r.verdict(), &["verdict"]));
    body.append(&label(&format!("{} · {}", r.what, r.when), &["sub"]));
    let row = |f: &chuck_device::health::Finding| {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        row.add_css_class("finding");
        let m = label(f.level.mark(), &["finding-mark", match f.level { Level::Bad => "act-bad", Level::Warn => "act-warn",
                                                                        Level::Good => "act-ok", Level::Info => "act-who" }]);
        m.set_valign(gtk::Align::Start);
        m.set_wrap(false);
        row.append(&m);
        let col = gtk::Box::new(gtk::Orientation::Vertical, 1);
        col.set_hexpand(true);
        col.append(&label(&f.title, &["finding-title"]));
        if !f.detail.is_empty() {
            let d = label(&f.detail, &["finding-detail"]);
            d.set_selectable(true);
            col.append(&d);
        }
        if !f.fix.is_empty() && f.level <= Level::Warn {
            col.append(&label(&format!("→ {}", f.fix), &["finding-fix"]));
        }
        row.append(&col);
        row
    };
    for f in r.findings.iter().filter(|f| f.level <= Level::Warn) {
        body.append(&row(f));
    }
    let fine: Vec<_> = r.findings.iter().filter(|f| f.level > Level::Warn).collect();
    if !fine.is_empty() {
        let inner = gtk::Box::new(gtk::Orientation::Vertical, 0);
        for f in &fine {
            inner.append(&row(f));
        }
        let e = gtk::Expander::new(Some(&format!("What's fine ({})", fine.len())));
        e.add_css_class("lane-older");
        e.set_child(Some(&inner));
        e.set_expanded(bad + warn == 0);
        body.append(&e);
    }
    if let Some(go) = go {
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
        self.ui.stack.set_visible_child_name("chat");
    }

    /// Record an entry and draw it.
    pub(super) fn add(&mut self, e: Entry) {
        self.draw(&e);
        self.saved.entries.push(e);
        self.unsaved = true;
    }

    /// Record an entry that's already on screen (an answered card).
    pub(super) fn record(&mut self, e: Entry) {
        self.saved.entries.push(e);
        self.unsaved = true;
    }

    pub(super) fn act(&mut self, m: String) {
        self.add(Entry::Act { markup: m });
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
            Entry::Pasted { paths } => {
                let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
                row.add_css_class("user-row");
                row.set_halign(gtk::Align::End);
                for p in paths {
                    let pic = gtk::Picture::for_filename(p);
                    pic.set_content_fit(gtk::ContentFit::Cover);
                    pic.set_size_request(180, 112);
                    pic.add_css_class("pasted-shot");
                    pic.set_tooltip_text(Some(p));
                    let b = gtk::Button::builder().child(&pic).build();
                    b.add_css_class("flat");
                    b.add_css_class("pasted-btn");
                    let path = PathBuf::from(p);
                    b.connect_clicked(move |_| launch(path.clone()));
                    row.append(&b);
                }
                self.append(&row);
            }
            Entry::User { text } | Entry::Steer { text } => {
                let steer = matches!(e, Entry::Steer { .. });
                let row = gtk::Box::new(gtk::Orientation::Vertical, 2);
                row.add_css_class("user-row");
                row.set_halign(gtk::Align::End);
                if steer {
                    row.append(&label("to Chuck, while it works", &["steer-note"]));
                }
                let bubble = gtk::Box::new(gtk::Orientation::Vertical, 0);
                bubble.add_css_class("user-bubble");
                if steer {
                    bubble.add_css_class("steer-bubble");
                }
                let l = label(text, &[]);
                l.set_selectable(true);
                l.set_max_width_chars(70);
                bubble.append(&l);
                row.append(&bubble);
                self.append(&row);
                self.lane = None;
            }
            Entry::Lead { text, model } => {
                let col = gtk::Box::new(gtk::Orientation::Vertical, 6);
                col.add_css_class("bot-row");
                let by = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                let av = label("C", &["avatar"]);
                av.set_xalign(0.5);
                by.append(&av);
                by.append(&label("Chuck", &["byline"]));
                let meta = label(model, &["byline-meta"]);
                meta.set_hexpand(true);
                by.append(&meta);
                by.append(&read_aloud(&self.voice, &self.ui.status, text));
                col.append(&by);
                let body = render(text);
                body.set_margin_start(28);
                col.append(&body);
                self.append(&col);
                self.lane = None;
            }
            Entry::Act { markup: m } => {
                if self.lane.is_none() {
                    let root = gtk::Box::new(gtk::Orientation::Vertical, 3);
                    root.add_css_class("lane");
                    root.set_margin_top(8);
                    let older_box = gtk::Box::new(gtk::Orientation::Vertical, 3);
                    let older = gtk::Expander::new(Some(""));
                    older.add_css_class("lane-older");
                    older.set_child(Some(&older_box));
                    older.set_visible(false);
                    root.append(&older);
                    let recent = gtk::Box::new(gtk::Orientation::Vertical, 3);
                    root.append(&recent);
                    self.append(&root);
                    self.lane = Some(Lane { older, older_box, recent, folded: 0 });
                }
                let lane = self.lane.as_mut().unwrap();
                let l = markup(m, &["act"]);
                lane.recent.append(&l);
                // fold the oldest visible line once the lane is long: still there, one click away
                let mut n = 0;
                let mut c = lane.recent.first_child();
                while let Some(w) = c {
                    n += 1;
                    c = w.next_sibling();
                }
                if n > LANE_KEEP {
                    if let Some(first) = lane.recent.first_child() {
                        lane.recent.remove(&first);
                        lane.older_box.append(&first);
                        lane.folded += 1;
                        lane.older.set_label(Some(&format!("{} earlier actions", lane.folded)));
                        lane.older.set_visible(true);
                    }
                }
            }
            Entry::Card { kind, class, text } => {
                let (c, body, foot) = card(kind, class);
                body.append(&render(text));
                if let Some(head) = c.first_child().and_downcast::<gtk::Box>() {
                    head.append(&read_aloud(&self.voice, &self.ui.status, text));
                }
                self.limits(text, &foot);
                if kind == "NOT CONNECTED" {
                    let b = foot_button("Connect an AI…", "suggested-action", "");
                    if let Some(go) = self.go.clone() {
                        b.connect_clicked(move |_| go(Do::Settings("ai")));
                    }
                    foot.append(&b);
                }
                self.append(&c);
                self.lane = None;
            }
            Entry::Paused { head, text } => {
                let (c, body, foot) = card(head, "gap-card");
                body.append(&render(text));
                if let Some(h) = c.first_child().and_downcast::<gtk::Box>() {
                    h.append(&read_aloud(&self.voice, &self.ui.status, text));
                }
                let btn = foot_button("Keep going", "suggested-action", "Carry on exactly where it stopped, with another job budget");
                let can = chuck_runtime::resume::load(&self.folder).is_some();
                self.does(&btn, Do::Continue);
                btn.set_sensitive(can);
                foot.append(&btn);
                self.limits(text, &foot);
                foot.append(&note(if can { "Everything it knows is kept." } else { "Nothing left to carry on here." }));
                self.append(&c);
                self.lane = None;
            }
            Entry::Gallery { query, items } => {
                let (c, body, _foot) = card(&format!("PICTURES · {}", items.len()), "ask-card");
                body.append(&label(query, &["panel-dim"]));
                crate::media::gallery(&body, items);
                self.append(&c);
                self.lane = None;
            }
            Entry::Videos { query, items } => {
                let (c, body, _foot) = card(&format!("VIDEOS · {}", items.len()), "ask-card");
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
                let (c, body, foot) = card("LEFT FOR YOU TO SEND", "ask-card");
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
        self.redraw_from(self.saved.entries.len().saturating_sub(SHOWN_AT_FIRST));
    }

    pub(super) fn redraw_from(&mut self, from: usize) {
        while let Some(c) = self.ui.transcript.first_child() {
            self.ui.transcript.remove(&c);
        }
        self.lane = None;
        self.typing = None;
        if from > 0 {
            let more = gtk::Button::with_label(&format!("Show {from} earlier"));
            more.add_css_class("pill-sm");
            more.set_halign(gtk::Align::Center);
            more.set_margin_top(12);
            if let Some(go) = self.go.clone() {
                more.connect_clicked(move |_| go(Do::Earlier(from)));
            }
            self.ui.transcript.append(&more);
        }
        let entries = std::mem::take(&mut self.saved.entries);
        for e in &entries[from.min(entries.len())..] {
            self.draw(e);
        }
        self.saved.entries = entries;
        self.ui.stack.set_visible_child_name(if self.saved.entries.is_empty() { "welcome" } else { "chat" });
    }
}
