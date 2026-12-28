//! The right side: what Chuck is doing, in plain words, in sections you open
//! when you want them. Each shows a one-line summary while closed; a section with nothing
//! in it yet stays out of sight. What you opened is remembered.

use crate::label;
use crate::md::escape;
use crate::unfold::Unfold;
use chuck_core::{AgentId, ProcInfo};
use chuck_model::{fmt_tokens, fmt_usd};
use gtk::prelude::*;
use gtk::{glib, pango};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;
use std::time::Instant;

const RECENT_KEEP: usize = 60;
const TAIL_BYTES: usize = 6_000;

fn mono(text: &str) -> gtk::Label {
    let l = label(text, &["panel-mono"]);
    l.set_selectable(true);
    l
}

fn one_line(s: &str, n: usize) -> String {
    let flat: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= n { flat } else { format!("{}…", flat.chars().take(n.saturating_sub(1)).collect::<String>()) }
}

pub fn tail(s: &str, n: usize) -> String {
    if s.len() <= n {
        return s.to_string();
    }
    let mut at = s.len() - n;
    while !s.is_char_boundary(at) {
        at += 1;
    }
    format!("…{}", &s[at..])
}

pub(crate) fn clear(b: &gtk::Box) {
    while let Some(c) = b.first_child() {
        b.remove(&c);
    }
}

/// The rows of a list that open.
fn rows(b: &gtk::Box) -> impl Iterator<Item = Unfold> {
    std::iter::successors(b.first_child(), |w| w.next_sibling()).filter_map(|w| w.downcast::<Unfold>().ok())
}

/// What is in `b` made anew. What was opened in it to be read stays open.
fn anew(b: &gtk::Box, make: impl FnOnce()) {
    let open: Vec<_> = rows(b).filter(|e| e.is_expanded()).map(|e| e.widget_name()).collect();
    clear(b);
    make();
    for e in rows(b).filter(|e| open.contains(&e.widget_name())) {
        e.be(true);
    }
}

/// (its number, what it is, what checks it, what showed it)
type Goal = (String, String, Option<String>, Vec<String>);

/// How a goal stands.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Stands {
    NotYet,
    Reached,
    /// It was reached, and then something changed.
    Again,
}

fn icon(name: &str, classes: &[&str]) -> gtk::Image {
    let i = crate::icons::image(name);
    i.set_valign(gtk::Align::Start);
    for c in classes {
        i.add_css_class(c);
    }
    i
}

/// A device: its name, what it is, and its last check (broken?, the verdict).
pub type DeviceRow = (String, String, Option<(&'static str, String)>);

fn money(x: f64) -> String {
    fmt_usd(if x < 0.00005 { 0.0 } else { x })
}

fn plural(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

fn ago(t: Instant) -> String {
    let s = t.elapsed().as_secs();
    if s < 60 { format!("{s}s") } else { format!("{}m{:02}s", s / 60, s % 60) }
}

/// A collapsible section: a header you click, a summary that's always
/// there, and the detail.
pub struct Section {
    pub root: gtk::Box,
    pub summary: gtk::Label,
    pub body: gtk::Box,
    revealer: gtk::Revealer,
}

impl Section {
    pub fn new(name: &'static str, title: &str, open: bool, on_toggle: Rc<dyn Fn(&'static str, bool)>) -> Section {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
        root.add_css_class("sec");
        let head = gtk::Button::new();
        head.add_css_class("sec-head");
        head.add_css_class("flat");
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let chevron = crate::icons::image("right");
        chevron.add_css_class("sec-chevron");
        if open {
            root.add_css_class("open");
        }
        let t = label(title, &["sec-title"]);
        t.set_wrap(false);
        row.append(&t);
        let summary = label("", &["sec-summary"]);
        summary.set_wrap(false);
        summary.set_hexpand(true);
        summary.set_xalign(1.0);
        summary.set_ellipsize(pango::EllipsizeMode::End);
        row.append(&summary);
        row.append(&chevron);
        head.set_child(Some(&row));
        root.append(&head);
        let body = gtk::Box::new(gtk::Orientation::Vertical, 2);
        body.add_css_class("sec-body");
        let revealer = gtk::Revealer::builder().transition_type(gtk::RevealerTransitionType::SlideDown)
            .transition_duration(190).reveal_child(open).child(&body).build();
        root.append(&revealer);
        let (r, all) = (revealer.clone(), root.downgrade());
        head.connect_clicked(move |_| {
            let open = !r.reveals_child();
            r.set_reveal_child(open);
            if let Some(all) = all.upgrade() {
                if open { all.add_css_class("open") } else { all.remove_css_class("open") }
            }
            on_toggle(name, open);
        });
        Section { root, summary, body, revealer }
    }

    pub fn open(&self) -> bool {
        self.revealer.reveals_child()
    }
}

#[derive(Clone)]
struct Cmd {
    tool: String,
    cmd: String,
    started: Instant,
    out: String,
    result: Option<(bool, String)>,
}

impl Cmd {
    /// Something that prints. (A search or a picture being drawn is said while it lasts, and isn't listed.)
    fn prints(&self) -> bool {
        matches!(self.tool.as_str(), "bash" | "sh" | "pc" | "test" | "mcp" | "browse") || self.tool.starts_with("on ")
    }
}

/// A goal, how it stands, and behind it how that is known.
fn goal((id, text, verify, ev): &Goal, stands: Stands, news: bool) -> Unfold {
    let head = gtk::Grid::builder().column_spacing(8).build();
    let (pic, how) = match stands { Stands::Reached => ("check", "ok"), Stands::Again => ("check", "again"), Stands::NotYet => ("circle", "todo") };
    let i = icon(pic, &["step-icon", how]);
    if news {
        i.add_css_class("just-now");
    }
    head.attach(&i, 0, 0, 1, 1);
    let words = gtk::Box::new(gtk::Orientation::Vertical, 0);
    words.append(&label(&crate::sentence(&chuck_core::evidence::clip(text, 600)), &["step-text"]));
    // (said to who points at it: a row that grew and shrank with every change would never stand still)
    if stands == Stands::Again {
        head.set_tooltip_text(Some("Reached. Something changed since, so it is checked once more before it's done"));
    }
    words.set_hexpand(true);
    head.attach(&words, 1, 0, 1, 1);
    let body = gtk::Box::new(gtk::Orientation::Vertical, 4);
    body.add_css_class("panel-detail");
    if let Some(v) = verify {
        body.append(&label("Checked with", &["panel-meta"]));
        body.append(&mono(v));
    }
    if ev.is_empty() {
        body.append(&label("Not checked yet", &["panel-dim"]));
    } else {
        body.append(&label("What showed it", &["panel-meta"]));
    }
    for e in ev.iter().rev().take(12) {
        body.append(&mono(e));
    }
    expander(id, head.upcast_ref(), body.upcast_ref())
}

/// A date or a time: a line is broken before or after it, not inside.
fn whole(s: &str) -> String {
    if s.chars().count() < 28 { s.replace(' ', "\u{a0}") } else { s.to_string() }
}

/// One row of a list that expands to show more. `of`: what tells it from the others.
fn expander(of: &str, head: &gtk::Widget, child: &gtk::Widget) -> Unfold {
    let e = Unfold::with(head, true);
    e.set_widget_name(of);
    e.set_child(child);
    e.add_css_class("panel-row");
    e
}

/// A program a job left running, and what to do about it.
#[derive(Clone, PartialEq, Debug)]
pub struct Left {
    /// The conversation it belongs to.
    pub talk: std::path::PathBuf,
    pub name: String,
    pub cmd: String,
    /// Chuck is trying it out: what it calls itself.
    pub tried: Option<String>,
    pub address: Option<String>,
    /// It belongs to the conversation on the screen.
    pub here: bool,
}

pub struct Panel {
    pub root: crate::wrap::AsWide,
    plan: Section,
    pub devices: Section,
    commands: Section,
    running_box: gtk::Box,
    /// What is in there: whose command, since when, its row, how long it runs, what it printed.
    running_rows: RefCell<Vec<(AgentId, Instant, Unfold, gtk::Label, gtk::Label)>>,
    /// The inbox as it is on the screen: when each came, and what it is.
    inbox_shown: RefCell<Option<Vec<(String, serde_json::Map<String, serde_json::Value>)>>>,
    read_on: RefCell<Vec<glib::GString>>,
    recent_box: gtk::Box,
    research: Section,
    searches: usize,
    pages: usize,
    gate: Section,
    /// How far it is with them.
    gate_bar: gtk::ProgressBar,
    gate_unmet: gtk::Box,
    gate_criteria: gtk::Box,
    goals: RefCell<Vec<Goal>>,
    lacks: RefCell<Vec<chuck_runtime::words::Left>>,
    /// What it shows of them now.
    goals_shown: RefCell<Vec<(Goal, Stands)>>,
    spend: Section,
    /// The bars of the last days, and what they show.
    spend_days: (gtk::Box, RefCell<Vec<(i64, f64)>>),
    pub checkpoints: Section,
    inbox: Section,
    daemons: Section,
    memory: Section,
    programs: Section,
    /// What it shows now (it is looked at every second, and drawn when it changed).
    programs_shown: RefCell<Vec<Left>>,
    // what's shown
    running: HashMap<AgentId, Cmd>,
    recent: VecDeque<Cmd>,
    recent_dirty: bool,
}

impl Panel {
    pub fn new(open: &[String], on_toggle: Rc<dyn Fn(&'static str, bool)>) -> Panel {
        let is = |n: &str| open.iter().any(|o| o == n);
        let side = gtk::Box::new(gtk::Orientation::Vertical, 0);
        side.add_css_class("side");
        let mk = |n: &'static str, t: &str| Section::new(n, t, is(n), on_toggle.clone());

        let plan = mk("plan", "Steps");
        let devices = mk("devices", "Devices");
        let commands = mk("commands", "Commands");
        let running_box = gtk::Box::new(gtk::Orientation::Vertical, 2);
        let recent_box = gtk::Box::new(gtk::Orientation::Vertical, 2);
        commands.body.append(&running_box);
        commands.body.append(&recent_box);

        let research = mk("research", "From the web");
        research.body.append(&label("Searches and the pages agents read appear here, with links.", &["panel-dim"]));

        let gate = mk("gate", "Goals");
        let gate_unmet = gtk::Box::new(gtk::Orientation::Vertical, 1);
        let gate_criteria = gtk::Box::new(gtk::Orientation::Vertical, 4);
        let gate_bar = gtk::ProgressBar::builder().margin_bottom(6).visible(false).build();
        gate_bar.add_css_class("belt");
        gate_bar.add_css_class("gold");
        gate.body.append(&gate_bar);
        gate.body.append(&gate_criteria);
        gate.body.append(&gate_unmet);

        let spend = mk("spend", "Spending");
        let checkpoints = mk("checkpoints", "Go back to");
        let inbox = mk("inbox", "Inbox");
        let daemons = mk("daemons", "Reminders and jobs");
        let memory = mk("memory", "What it remembers");

        // (always open: it is about something that goes on now)
        let programs = Section::new("programs", "Still running", true, Rc::new(|_, _| {}));
        for s in [&plan, &programs, &gate, &commands, &research, &devices, &inbox, &daemons, &spend, &checkpoints, &memory] {
            side.append(&s.root);
        }
        // nothing to show yet: out of sight (each appears with its first content)
        for s in [&plan, &programs, &gate, &commands, &research, &checkpoints, &inbox, &daemons, &memory] {
            s.root.set_visible(false);
        }
        let root = gtk::ScrolledWindow::builder().child(&side).hscrollbar_policy(gtk::PolicyType::Never).build();
        root.add_css_class("fades");
        root.add_css_class("side-pane");
        let root = crate::wrap::AsWide::new(&root);
        root.add_css_class("a-talk");
        Panel { root, plan, devices, commands, running_box, recent_box, research, searches: 0, pages: 0, gate,
                        gate_bar, gate_unmet, gate_criteria, goals: Default::default(), lacks: Default::default(), goals_shown: Default::default(), spend, spend_days: (gtk::Box::builder().margin_top(8).build(), Default::default()), checkpoints, inbox, daemons, memory, programs, programs_shown: Default::default(), running_rows: Default::default(), inbox_shown: Default::default(), read_on: Default::default(),
                        running: HashMap::new(), recent: VecDeque::new(), recent_dirty: false }
    }

    /// A new job: what belonged to the last one goes.
    pub fn reset(&mut self) {
        self.running.clear();
        self.recent.clear();
        self.recent_dirty = true;
        self.set_plan(&[]);
        self.commands.root.set_visible(false);
        self.research.root.set_visible(false);
        self.gate.root.set_visible(false);
        clear(&self.research.body);
        (self.searches, self.pages) = (0, 0);
        clear(&self.gate_unmet);
        clear(&self.gate_criteria);
        self.goals.take();
        self.lacks.take();
        self.goals_shown.take();
    }

    /// Show where a job got to (a conversation opened again).
    pub fn restore(&mut self, p: &crate::chat::Progress) {
        if !p.phase.is_empty() {
            self.set_gate(&p.phase, &p.unmet);
        }
        self.set_board(&p.board);
        self.set_plan(&p.plan);
    }

    /// The steps it means to take: done, the one it's on, and what's left.
    pub fn set_plan(&self, steps: &[(String, bool)]) {
        clear(&self.plan.body);
        self.plan.root.set_visible(!steps.is_empty());
        if steps.is_empty() {
            return;
        }
        let done = steps.iter().filter(|s| s.1).count();
        self.plan.summary.set_label(&format!("{done} of {}", steps.len()));
        let bar = gtk::ProgressBar::builder().fraction(done as f64 / steps.len() as f64).build();
        bar.add_css_class("belt");
        bar.add_css_class("gold");
        bar.set_margin_bottom(8);
        self.plan.body.append(&bar);
        let now = steps.iter().position(|s| !s.1);
        for (i, (text, ok)) in steps.iter().enumerate() {
            let (mark, look, class) = if *ok { ("check", "ok", "step-done") } else if Some(i) == now { ("now", "now", "step-now") }
                else { ("circle", "todo", "step-todo") };
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            row.append(&icon(mark, &["step-icon", look]));
            row.append(&label(&crate::sentence(text), &["step-text", class]));
            row.set_margin_top(5);
            self.plan.body.append(&row);
        }
    }

    /// Does it say something a glance at the conversation doesn't: a plan, goals, a server that is up,
    /// a report you haven't read?
    pub fn worth_a_look(&self) -> bool {
        [&self.plan, &self.gate, &self.programs].iter().any(|s| s.root.get_visible()) || self.inbox.summary.has_css_class("badge-new")
    }

    /// Are the reports open, to be read now?
    pub fn being_read(&self) -> bool {
        self.inbox.root.get_visible() && self.inbox.revealer.reveals_child()
    }

    // ── devices ──

    /// This computer and what else Chuck can reach: (name, what it is, its
    /// last check: (nothing broken, what it found)).
    pub fn set_devices(&self, rows: &[DeviceRow], notes: &[String], checking: &[String],
                       on_check: Rc<dyn Fn(String)>, on_add: Rc<dyn Fn()>) {
        clear(&self.devices.body);
        self.devices.summary.set_label(&match rows.len() { 0 | 1 => "This computer".to_string(), n => format!("{} connected", n - 1) });
        for (name, what, last) in rows {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            row.add_css_class("panel-row");
            let dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            dot.add_css_class("dot");
            dot.add_css_class(last.as_ref().map_or("dot-idle", |l| l.0));
            dot.set_valign(gtk::Align::Center);
            row.append(&dot);
            let col = gtk::Box::new(gtk::Orientation::Vertical, 0);
            col.set_hexpand(true);
            col.append(&label(if name == chuck_device::THIS { "This computer" } else { name }, &["agent-name"]));
            let sub = label(&last.as_ref().map_or(what.clone(), |l| l.1.clone()), &["panel-dim-in"]);
            sub.set_tooltip_text(Some(what));
            col.append(&sub);
            row.append(&col);
            let busy = checking.contains(name);
            let b = gtk::Button::with_label(if busy { "Checking…" } else { "Check" });
            b.add_css_class("pill-sm");
            b.set_valign(gtk::Align::Center);
            b.set_sensitive(!busy);
            b.set_tooltip_text(Some("What's wrong with it and what's fine: free, and it changes nothing"));
            let (n, cb) = (name.clone(), on_check.clone());
            b.connect_clicked(move |_| cb(n.clone()));
            row.append(&b);
            self.devices.body.append(&row);
        }
        for n in notes {
            self.devices.body.append(&label(n, &["panel-warn"]));
        }
        let add = gtk::Button::with_label("Connect a phone or PC…");
        add.add_css_class("pill-sm");
        add.set_halign(gtk::Align::Start);
        add.set_margin_top(6);
        add.connect_clicked(move |_| on_add());
        self.devices.body.append(&add);
    }

    /// The command that has run the longest, if one runs now.
    pub fn now(&self) -> Option<String> {
        self.running.values().min_by_key(|c| c.started).map(|c| {
            let (does, what, _) = chuck_runtime::words::doing(&c.tool, &c.cmd);
            format!("{does} {}", one_line(&what, 90)).trim_end().to_string()
        })
    }

    /// How many commands of this conversation run.
    pub fn busy(&self) -> usize {
        self.running.len()
    }

    pub fn job_finished(&mut self) {
        self.running.clear();
        self.draw_running();
    }

    // ── research ──

    /// A search or a page read: what, how it went. Pages link out.
    pub fn research(&mut self, tool: &str, what: &str, ok: bool, summary: &str) {
        if self.searches + self.pages == 0 {
            clear(&self.research.body);
            self.research.root.set_visible(true);
        }
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        row.add_css_class("panel-row");
        let mark = icon(match tool { "search" => "search", "images" => "image", "videos" => "video", _ => "page" },
                        &[if ok { "research-ok" } else { "research-fail" }]);
        mark.set_margin_top(2);
        row.append(&mark);
        let text = gtk::Box::new(gtk::Orientation::Vertical, 1);
        text.set_hexpand(true);
        let url = what.split_whitespace().next().unwrap_or("");
        let head = if tool != "fetch" {
            self.searches += 1;
            // (`news: x | past week` as a person says it)
            let what = if tool == "search" { chuck_runtime::words::did(tool, what, ok, "").what } else { what.to_string() };
            format!("<b>{}</b>{}", escape(&what), if tool == "search" { String::new() } else { format!(" · {tool}") })
        } else {
            self.pages += 1;
            let shown = if summary.is_empty() || !ok { url.to_string() } else { summary.to_string() };
            if ok && (url.starts_with("http://") || url.starts_with("https://")) {
                format!("<a href=\"{}\">{}</a>", escape(url), escape(&shown))
            } else {
                escape(&shown)
            }
        };
        let h = label("", &["research-head"]);
        h.set_markup(&head);
        h.set_ellipsize(pango::EllipsizeMode::End);
        h.set_wrap(false);
        h.set_tooltip_text(Some(url));
        text.append(&h);
        let sub = if tool == "fetch" && ok { chuck_web::domain(url) } else { summary.to_string() };
        let d = label(&sub, &["panel-dim"]);
        d.set_ellipsize(pango::EllipsizeMode::End);
        d.set_wrap(false);
        text.append(&d);
        row.append(&text);
        self.research.body.append(&row);
        while self.research.body.observe_children().n_items() > 80 {
            if let Some(first) = self.research.body.first_child() {
                self.research.body.remove(&first);
            }
        }
        let (s, p) = (self.searches, self.pages);
        self.research.summary.set_label(&match (s, p) {
            (0, p) => plural(p, "page"),
            (s, 0) => format!("{s} search{}", if s == 1 { "" } else { "es" }),
            (s, p) => format!("{s} search{}, {}", if s == 1 { "" } else { "es" }, plural(p, "page")),
        });
    }

    // ── commands ──

    pub fn command_started(&mut self, id: AgentId, tool: &str, cmd: &str) {
        let c = Cmd { tool: tool.into(), cmd: cmd.into(), started: Instant::now(), out: String::new(), result: None };
        if c.prints() {
            self.commands.root.set_visible(true);
        }
        self.running.insert(id, c);
        self.draw_running();
    }

    pub fn output(&mut self, id: AgentId, chunk: &str) {
        if let Some(c) = self.running.get_mut(&id) {
            c.out.push_str(chunk);
            if c.out.len() > TAIL_BYTES * 2 {
                c.out = tail(&c.out, TAIL_BYTES);
            }
        }
    }

    pub fn command_finished(&mut self, id: AgentId, ok: bool, summary: &str) {
        let Some(mut c) = self.running.remove(&id) else { return };
        if c.prints() {
            c.result = Some((ok, format!("{summary} · {}", ago(c.started))));
            self.recent.push_front(c);
            while self.recent.len() > RECENT_KEEP {
                self.recent.pop_back();
            }
            self.recent_dirty = true;
        }
        self.draw_running();
    }

    /// (A row stays the same one for as long as its command runs: it can be opened, read and copied from.)
    fn draw_running(&self) {
        let mut rows = self.running_rows.borrow_mut();
        rows.retain(|(id, since, row, ..)| {
            let runs = self.running.get(id).is_some_and(|c| c.started == *since);
            if !runs {
                // (somebody reads it: it is still open where it goes now)
                if row.is_expanded() {
                    self.read_on.borrow_mut().push(row.widget_name());
                }
                self.running_box.remove(row);
            }
            runs
        });
        let mut cmds: Vec<(&AgentId, &Cmd)> = self.running.iter().filter(|c| c.1.prints()).collect();
        cmds.sort_by_key(|c| c.1.started);
        for (id, c) in cmds {
            let printed = if c.out.trim().is_empty() { "(nothing printed yet)" } else { c.out.trim_end() };
            if let Some((_, _, _, time, body)) = rows.iter().find(|r| r.0 == *id) {
                time.set_label(&ago(c.started));
                let printed = crate::shown(printed);
                if body.label() != *printed {
                    body.set_label(&printed);
                }
                continue;
            }
            let head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            head.append(&icon("now", &["step-icon", "now"]));
            let (does, what, code) = chuck_runtime::words::doing(&c.tool, &c.cmd);
            let what = label(&one_line(&if code { what } else { format!("{does} {what}") }, 90), &["cmd-line"]);
            what.set_wrap(false);
            what.set_ellipsize(pango::EllipsizeMode::End);
            what.set_hexpand(true);
            head.append(&what);
            let t = label(&ago(c.started), &["panel-meta"]);
            t.set_wrap(false);
            head.append(&t);
            let body = mono(printed);
            let row = expander(&format!("{:?}", c.started), head.upcast_ref(), body.upcast_ref());
            self.running_box.append(&row);
            rows.push((*id, c.started, row, t, body));
        }
    }

    /// Once a second: elapsed times, the running list, the summary.
    pub fn tick(&mut self) {
        let running = self.running.values().filter(|c| c.prints()).count();
        self.commands.summary.set_label(&match (running, self.recent.len() + running) {
            (_, 0) => String::new(),
            (0, t) => format!("{t} run"),
            (r, _) => format!("{r} running now"),
        });
        if !self.commands.open() {
            return;
        }
        if running > 0 {
            self.draw_running();
        }
        if self.recent_dirty {
            self.recent_dirty = false;
            // (what is over doesn't change: a row that is there stays, and with it what is marked in it)
            let there: Vec<_> = rows(&self.recent_box).collect();
            let (mut still, mut last) = (Vec::new(), None::<Unfold>);
            let open = self.read_on.take();
            for c in self.recent.iter().take(30) {
                let name = format!("{:?}", c.started);
                if let Some(e) = there.iter().find(|e| e.widget_name() == name) {
                    still.push(e.clone());
                    last = Some(e.clone());
                    continue;
                }
                let (ok, sum) = c.result.clone().unwrap_or((true, String::new()));
                let head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
                head.append(&icon(if ok { "check" } else { "warn" }, &["step-icon", if ok { "ok" } else { "no" }]));
                let what = label(&one_line(&chuck_runtime::words::doing(&c.tool, &c.cmd).1, 90), &["cmd-line"]);
                what.set_wrap(false);
                what.set_ellipsize(pango::EllipsizeMode::End);
                head.append(&what);
                head.set_tooltip_text(Some(&c.tool));
                let body = gtk::Box::new(gtk::Orientation::Vertical, 2);
                body.add_css_class("panel-detail");
                body.append(&mono(&c.cmd));
                body.append(&label(&sum, &["panel-meta"]));
                body.append(&mono(if c.out.trim().is_empty() { "(it printed nothing)" } else { c.out.trim_end() }));
                let e = expander(&name, head.upcast_ref(), body.upcast_ref());
                e.set_expanded(open.iter().any(|o| *o == name));
                self.recent_box.insert_child_after(&e, last.as_ref());
                last = Some(e);
            }
            for e in there.iter().filter(|e| !still.contains(e)) {
                self.recent_box.remove(e);
            }
        }
    }

    // ── the goals ──

    /// Where the job stands: what still keeps it from being done.
    /// (Shown once there are criteria: a plain question has nothing to check.)
    pub fn set_gate(&self, phase: &str, unmet: &[String]) {
        self.lacks.replace(if phase == "done" { Vec::new() } else { chuck_runtime::words::left(unmet) });
        self.draw_goals();
    }

    pub fn set_board(&self, criteria: &[Goal]) {
        self.gate.root.set_visible(!criteria.is_empty());
        self.goals.replace(criteria.to_vec());
        self.draw_goals();
    }

    fn draw_goals(&self) {
        use chuck_runtime::words::Left;
        let (goals, lacks) = (self.goals.borrow(), self.lacks.borrow());
        let stands = |g: &Goal| {
            let shown = g.3.iter().any(|e| chuck_runtime::words::shows(e));
            let again = lacks.iter().any(|l| matches!(l, Left::Again(id, _) if *id == g.0));
            if !shown { Stands::NotYet } else if again || lacks.contains(&Left::Unchecked) { Stands::Again } else { Stands::Reached }
        };
        let now: Vec<(Goal, Stands)> = goals.iter().map(|g| (g.clone(), stands(g))).collect();
        let n = |s: Stands| now.iter().filter(|g| g.1 == s).count();
        let (reached, again) = (n(Stands::Reached), n(Stands::Again));
        self.gate.summary.set_label(&if reached == now.len() { "All reached".to_string() } else if reached + again == now.len() { "One more check".into() }
                                     else { format!("{} of {} reached", reached + again, now.len()) });
        self.gate_bar.set_visible(now.len() > 1);
        self.gate_bar.set_fraction((reached + again) as f64 / now.len().max(1) as f64);
        let before = self.goals_shown.replace(now.clone());
        if before != now {
            anew(&self.gate_criteria, || for (g, s) in &now {
                // (one that has just been reached says so)
                let news = before.iter().find(|b| b.0.0 == g.0).is_some_and(|b| b.1 != *s) && *s == Stands::Reached;
                self.gate_criteria.append(&goal(g, *s, news));
            });
        }
        // what else there is to do, in a word each
        clear(&self.gate_unmet);
        let line = |pic: &str, how: &str, text: &str, more: Option<&str>| {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            row.append(&icon(pic, &["step-icon", how]));
            let l = label("", &["goal-left"]);
            l.set_markup(&crate::md::coded(text));
            l.set_hexpand(true);
            row.append(&l);
            row.set_tooltip_text(more);
            self.gate_unmet.append(&row);
        };
        for l in lacks.iter().filter(|l| matches!(l, Left::Fails(_) | Left::Other(_))).take(4) {
            match l {
                Left::Fails(cmd) => line("warn", "no", &format!("`{}` fails", one_line(cmd, 44)), Some(cmd)),
                Left::Other(why) => line("pencil", "todo", &crate::sentence(why), None),
                _ => {}
            }
        }
        self.gate_unmet.set_visible(self.gate_unmet.first_child().is_some());
    }

    // ── spend ──

    pub fn set_spend(&self, ps: &[ProcInfo], of: &chuck_store::Spend, day_limit: f64, month_limit: f64, cache: Option<f64>) {
        let now = chuck_sandbox::now_secs();
        let (today, month) = (of.today(now), of.month(now));
        let job_usd: f64 = ps.iter().filter(|p| p.ppid.is_none()).map(|p| p.usd).sum::<f64>().max(0.0);
        let job_tok: u64 = ps.iter().filter(|p| p.ppid.is_none()).map(|p| p.tokens).sum();
        let lim = |x: f64, l: f64| if l > 0.0 { format!("{} of {}", money(x), money(l)) } else { money(x) };
        self.spend.summary.set_label(&format!("{} today", money(today)));
        if !self.spend.open() {
            return;
        }
        clear(&self.spend.body);
        self.spend.body.append(&label(&format!("This job: {} ({} tokens)", money(job_usd), fmt_tokens(job_tok)), &["panel-text"]));
        self.spend.body.append(&label(&format!("Today: {}", lim(today, day_limit)), &["panel-text"]));
        self.spend.body.append(&label(&format!("This month: {}", lim(month, month_limit)), &["panel-text"]));
        if let Some(c) = cache.filter(|c| *c >= 0.01) {
            self.spend.body.append(&label(&format!("{:.0}% of what was sent cost the lower, cached price.", c * 100.0), &["panel-meta"]));
        }
        // (they stay while the pointer is in them)
        let (at, shown) = &self.spend_days;
        let days = of.last(14, now);
        if *shown.borrow() != days && !at.state_flags().contains(gtk::StateFlags::PRELIGHT) {
            clear(at);
            at.append(&crate::bars::bars(days.clone(), 44));
            shown.replace(days);
        }
        self.spend.body.append(at);
    }

    // ── inbox, reminders, memory, checkpoints ──

    /// Daemon reports, newest first; unread ones marked. `draw` makes a report
    /// what an answer looks like, `on_reply` takes one up in the message box, and `on_read` marks
    /// them all read.
    pub fn set_inbox(&self, items: &[serde_json::Map<String, serde_json::Value>], draw: &dyn Fn(&str) -> gtk::Box, on_reply: Rc<dyn Fn(&str, &str)>, on_read: Rc<dyn Fn()>) {
        let now = chuck_daemon::now();
        let came = |it: &serde_json::Map<String, serde_json::Value>| {
            let ago = (now - it.get("time").and_then(|v| v.as_f64()).unwrap_or(now)).max(0.0) as u64;
            if ago < 60 { "just now".into() } else if ago < 3600 { format!("{} min ago", ago / 60) } else if ago < 86400 { format!("{} h ago", ago / 3600) } else { format!("{} d ago", ago / 86400) }
        };
        // (nothing new: what is there stays, and what is marked in it to be copied)
        let shown = items.iter().map(|it| (came(it), it.clone())).collect();
        if self.inbox_shown.replace(Some(shown)) == *self.inbox_shown.borrow() {
            return;
        }
        self.inbox.root.set_visible(!items.is_empty());
        let unread = items.iter().filter(|i| i.get("unread").and_then(|v| v.as_bool()) == Some(true)).count();
        self.inbox.summary.set_label(&match (items.len(), unread) {
            (0, _) => String::new(),
            (n, 0) => format!("{n} report{}", if n == 1 { "" } else { "s" }),
            (_, u) => format!("{u} new"),
        });
        if unread > 0 {
            self.inbox.summary.add_css_class("badge-new");
        } else {
            self.inbox.summary.remove_css_class("badge-new");
        }
        if items.is_empty() {
            clear(&self.inbox.body);
            self.inbox.body.append(&label("What watchers and scheduled jobs report, and your reminders, land here.", &["panel-dim"]));
            return;
        }
        anew(&self.inbox.body, || for it in items.iter().rev().take(40) {
            let s = |k: &str| it.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
            let report = s("report");
            let head_line = Some(crate::md::headline(&report)).filter(|h| !h.is_empty()).unwrap_or_else(|| "(no report)".into());
            let new = it.get("unread").and_then(|v| v.as_bool()) == Some(true);
            let head = gtk::Box::new(gtk::Orientation::Vertical, 0);
            let h = label(&head_line, &[if new { "inbox-new" } else { "panel-text" }]);
            h.set_ellipsize(pango::EllipsizeMode::End);
            h.set_wrap(false);
            h.set_hexpand(true);
            let top = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            top.append(&h);
            let at = label(&came(it), &["panel-meta"]);
            at.set_wrap(false);
            at.set_valign(gtk::Align::Center);
            top.append(&at);
            head.append(&top);
            // (when a reminder was for says no more than when it came)
            let (who, why) = (s("daemon"), s("why"));
            let from = label(&if why.is_empty() || why.starts_with("at ") { who } else { format!("{who} · {why}") }, &["panel-meta"]);
            from.set_wrap(false);
            from.set_ellipsize(pango::EllipsizeMode::End);
            from.set_tooltip_text(Some(&from.text()));
            head.append(&from);
            let body = gtk::Box::new(gtk::Orientation::Vertical, 8);
            body.add_css_class("report");
            // (a heading at its beginning is the line above already, and needn't shout)
            body.append(&draw(report.trim().trim_start_matches(['#', ' '])));
            // (there is nothing to answer to one's own reminder)
            if s("daemon") != "reminder" {
                let reply = gtk::Button::with_label("Reply");
                reply.add_css_class("pill-sm");
                reply.set_halign(gtk::Align::Start);
                reply.set_tooltip_text(Some("Take it up in the message box: ask about it, or have it done"));
                let (cb, name) = (on_reply.clone(), s("daemon"));
                reply.connect_clicked(move |_| cb(&name, &report));
                body.append(&reply);
            }
            self.inbox.body.append(&expander(&format!("{} {}", s("daemon"), it.get("time").map(|t| t.to_string()).unwrap_or_default()), head.upcast_ref(), body.upcast_ref()));
        });
        if unread > 0 {
            let b = gtk::Button::with_label("Mark all read");
            b.add_css_class("pill-sm");
            b.set_halign(gtk::Align::Start);
            b.set_margin_top(6);
            b.connect_clicked(move |_| on_read());
            self.inbox.body.append(&b);
        }
    }

    /// Programs that jobs left running: open them, stop them.
    pub fn set_programs(&self, rows: Vec<Left>, on_open: Rc<dyn Fn(&str)>, on_stop: Rc<dyn Fn(&Left)>) {
        if *self.programs_shown.borrow() == rows {
            return;
        }
        clear(&self.programs.body);
        self.programs.root.set_visible(!rows.is_empty());
        self.programs.summary.set_label(&if rows.len() > 1 { rows.len().to_string() } else { String::new() });
        for r in &rows {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            row.add_css_class("panel-row");
            let col = gtk::Box::new(gtk::Orientation::Vertical, 0);
            col.set_hexpand(true);
            // (one that Chuck tries out has no name that he gave it)
            let name = label(r.tried.as_ref().unwrap_or(&r.name), &["panel-text"]);
            name.set_tooltip_text(Some(&r.cmd));
            col.append(&name);
            let what = r.address.as_deref().map(|a| a.split_once("://").map_or(a, |x| x.1).trim_end_matches('/')).unwrap_or(if r.tried.is_some() { "Chuck is trying it out" } else { &r.cmd });
            let meta = label(&format!("{}{}", one_line(what, 60), if r.here { "" } else { " · another conversation" }), &["panel-meta"]);
            meta.set_wrap(false);
            meta.set_ellipsize(pango::EllipsizeMode::End);
            col.append(&meta);
            row.append(&col);
            let button = |text: &str, tip: &str| {
                let b = gtk::Button::with_label(text);
                b.add_css_class("pill-sm");
                b.set_valign(gtk::Align::Center);
                b.set_tooltip_text(Some(tip));
                row.append(&b);
                b
            };
            if let Some(a) = r.address.clone() {
                let cb = on_open.clone();
                button("Open", &a.clone()).connect_clicked(move |_| cb(&a));
            }
            let (r2, cb) = (r.clone(), on_stop.clone());
            button("Stop", "End this program").connect_clicked(move |_| cb(&r2));
            self.programs.body.append(&row);
        }
        *self.programs_shown.borrow_mut() = rows;
    }

    /// The daemons and reminders: what wakes each, how often it has, and
    /// buttons to pause or remove it.
    pub fn set_daemons(&self, items: &[chuck_daemon::Daemon], live: &[i64], on_toggle: Rc<dyn Fn(i64)>,
                       on_remove: Rc<dyn Fn(i64)>) {
        clear(&self.daemons.body);
        self.daemons.root.set_visible(!items.is_empty());
        let on = items.iter().filter(|d| d.enabled()).count();
        self.daemons.summary.set_label(&match (items.len(), live.len()) {
            (0, _) => String::new(),
            (n, 0) => format!("{on} of {n} on"),
            (_, l) => format!("{l} at it now"),
        });
        if items.is_empty() {
            self.daemons.body.append(&label("Ask for one: remind me in 20 minutes to check the oven; \
                every morning at 8, sort my Downloads.", &["panel-dim"]));
            return;
        }
        for d in items {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            row.add_css_class("panel-row");
            let col = gtk::Box::new(gtk::Orientation::Vertical, 0);
            col.set_hexpand(true);
            let name = label(d.name(), &[if d.enabled() { "panel-text" } else { "panel-dim" }]);
            name.set_ellipsize(pango::EllipsizeMode::End);
            name.set_wrap(false);
            name.set_tooltip_text(Some(d.brief()));
            col.append(&name);
            let state = if live.contains(&d.id()) { " · at it now".to_string() } else if !d.enabled() { " · paused".into() }
                else if d.runs() > 0 { format!(" · ran {}×", d.runs()) } else { String::new() };
            col.append(&label(&format!("{} · {}{}", d.sort(), whole(&chuck_daemon::describe(d.when())), state.replace("ran ", "ran\u{a0}")), &["panel-meta"]));
            row.append(&col);
            let t = crate::icons::button(if d.enabled() { "pause" } else { "play" });
            t.add_css_class("flat");
            t.set_valign(gtk::Align::Center);
            t.set_tooltip_text(Some(if d.enabled() { "Pause it" } else { "Resume it" }));
            let (id, cb) = (d.id(), on_toggle.clone());
            t.connect_clicked(move |_| cb(id));
            row.append(&t);
            let x = crate::icons::button("trash");
            x.add_css_class("flat");
            x.set_valign(gtk::Align::Center);
            x.set_tooltip_text(Some("Remove it"));
            let (id, cb) = (d.id(), on_remove.clone());
            x.connect_clicked(move |_| cb(id));
            row.append(&x);
            self.daemons.body.append(&row);
        }
    }

    /// What Chuck remembers, newest first, each with a button to forget it.
    /// `folder`: the open project (its own facts are marked).
    pub fn set_memory(&self, facts: &[chuck_store::memory::Fact], folder: &str, on_forget: Rc<dyn Fn(serde_json::Value)>) {
        clear(&self.memory.body);
        self.memory.root.set_visible(!facts.is_empty());
        let here = facts.iter().filter(|f| f.scope().is_empty() || f.scope() == folder).count();
        self.memory.summary.set_label(&match facts.len() {
            0 => String::new(),
            n if here == n => format!("{n} fact{}", if n == 1 { "" } else { "s" }),
            n => format!("{here} here · {n} in all"),
        });
        if facts.is_empty() {
            self.memory.body.append(&label("Facts Chuck keeps for later chats appear here (it says when it \
                remembers something). Remove any you don't want kept.", &["panel-dim"]));
            return;
        }
        for f in facts.iter().take(200) {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            row.add_css_class("panel-row");
            let col = gtk::Box::new(gtk::Orientation::Vertical, 0);
            col.set_hexpand(true);
            col.append(&label(f.text(), &["panel-text"]));
            let scope = if f.scope().is_empty() { "about you".to_string() } else {
                format!("project · {}", std::path::Path::new(f.scope()).file_name().map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| f.scope().to_string()))
            };
            col.append(&label(&format!("{}{scope}", if f.kind() == "core" { "always · " } else { "" }), &["panel-meta"]));
            row.append(&col);
            let x = crate::icons::button("trash");
            x.add_css_class("flat");
            x.set_valign(gtk::Align::Center);
            x.set_tooltip_text(Some("Forget this"));
            let (id, cb) = (f.id(), on_forget.clone());
            x.connect_clicked(move |_| cb(id.clone()));
            row.append(&x);
            self.memory.body.append(&row);
        }
    }

    /// `kept`: what jobs deleted or wrote over where no point reaches.
    pub fn set_checkpoints(&self, points: &[chuck_store::Point], kept: &[chuck_store::kept::Kept], busy: bool, on_rewind: Rc<dyn Fn(String)>, on_kept: Rc<dyn Fn(String)>) {
        clear(&self.checkpoints.body);
        self.checkpoints.root.set_visible(!points.is_empty() || !kept.is_empty());
        self.checkpoints.summary.set_label(&match (points.len(), kept.len()) {
            (0, 0) => String::new(),
            (0, k) => format!("{k} kept"),
            (n, 0) => plural(n, "point"),
            (n, k) => format!("{}, {k} kept", plural(n, "point")),
        });
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
        let ago = |at: i64| {
            let s = (now - at).max(0);
            if s < 60 { "Just now".into() } else if s < 3600 { format!("{} min ago", s / 60) } else if s < 172_800 { format!("{} h ago", s / 3600) } else { format!("{} days ago", s / 86_400) }
        };
        for k in kept.iter().take(if points.is_empty() { 15 } else { 6 }) {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            row.add_css_class("panel-row");
            let col = gtk::Box::new(gtk::Orientation::Vertical, 0);
            col.set_hexpand(true);
            let first = k.things.first().cloned().unwrap_or_default();
            let name = crate::shown(&first.file_name().unwrap_or_default().to_string_lossy()).into_owned();
            let one_line = |t: &str, class: &str, cut| {
                let l = label(t, &[class]);
                l.set_wrap(false);
                l.set_ellipsize(cut);
                l
            };
            col.append(&one_line(&match k.things.len() { 0 | 1 => name, n => format!("{name} and {} more", n - 1) }, "panel-text", pango::EllipsizeMode::Middle));
            col.append(&one_line(&chuck_store::kept::short(first.parent().unwrap_or(&first)), "panel-meta", pango::EllipsizeMode::Middle));
            col.append(&one_line(&format!("{} · until {}", ago(k.at), k.until()), "panel-meta", pango::EllipsizeMode::End));
            let all: Vec<String> = k.things.iter().take(12).map(|t| chuck_store::kept::short(t)).chain((k.things.len() > 12).then(|| format!("and {} more", k.things.len() - 12))).collect();
            col.set_tooltip_text(Some(&format!("{}\n\n{}, {}\nBefore: {}", all.join("\n"), plural(k.files as usize, "file"), chuck_store::kept::room(k.bytes), k.why.chars().take(300).collect::<String>())));
            row.append(&col);
            let b = gtk::Button::with_label("Bring back");
            b.add_css_class("pill-sm");
            b.set_valign(gtk::Align::Center);
            b.set_sensitive(!busy);
            b.set_tooltip_text(Some("Put it back where it was (what is there now is kept instead)"));
            let (id, cb) = (k.id.clone(), on_kept.clone());
            b.connect_clicked(move |_| cb(id.clone()));
            row.append(&b);
            self.checkpoints.body.append(&row);
        }
        for p in points.iter().take(15) {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            row.add_css_class("panel-row");
            let col = gtk::Box::new(gtk::Orientation::Vertical, 0);
            col.set_hexpand(true);
            let l = label(&p.said(), &["panel-text"]);
            l.set_lines(2);
            l.set_ellipsize(pango::EllipsizeMode::End);
            l.set_tooltip_text(Some(&p.said()));
            col.append(&l);
            let w = label(&ago(p.at), &["panel-meta"]);
            w.set_tooltip_text(Some(&p.sha[..10.min(p.sha.len())]));
            col.append(&w);
            row.append(&col);
            let b = gtk::Button::with_label("Go back");
            b.add_css_class("pill-sm");
            b.set_valign(gtk::Align::Center);
            b.set_sensitive(!busy);
            b.set_tooltip_text(Some("Put the folder back to this point (undoable)"));
            let (sha, cb) = (p.sha.clone(), on_rewind.clone());
            b.connect_clicked(move |_| cb(sha.clone()));
            row.append(&b);
            self.checkpoints.body.append(&row);
        }
    }
}
