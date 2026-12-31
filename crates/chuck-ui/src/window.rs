//! The Chuck window: the conversation in the middle, with what Chuck did as
//! plain lines between its words; your conversations and this computer's
//! vital signs on the left; the steps, the checks, the commands and the
//! devices on the right, in sections you open when you want them. One
//! Chuck, whatever you ask of it.

use chuck_win::names::Real;
mod attach;
mod aloud;
mod back;
mod cards;
mod fold;
mod fresh;
mod help;
mod menus;
mod moving;
mod plan;
mod settings;
mod side;
mod servers;
mod skills;
mod slash;
mod talks;
mod two;
mod voice;
mod welcome;
mod words_menu;

use crate::chat::{self, Entry, Saved};
use crate::label;
use crate::md::{self, Part};
use crate::panel::Panel;
use crate::unfold::Unfold;
use adw::prelude::*;
use attach::*;
pub(crate) use attach::launch;
pub(crate) use cards::drawn;
use cards::*;
use chuck_core::{AgentId, Kernel, ProcInfo, Role};
use chuck_model::{fmt_tokens, fmt_usd, ChatModel};
use chuck_runtime::{setup, Event, Events, Job, JobReport, Outcome, Runtime};
use chuck_store::Settings;
use gtk::{gdk, glib, pango};
use menus::*;
use settings::*;
use side::*;
use slash::*;
use talks::*;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use voice::*;
use welcome::*;

/// A lane shows this many of its latest actions; the rest fold into a
/// "N earlier steps" row you can open (drawn when you do).
const LANE_KEEP: usize = 10;
/// How much of what a command printed is kept with its line.
const PRINTED: usize = 1800;
/// A long conversation opens at its end; the rest is a click away.
const SHOWN_AT_FIRST: usize = 80;
/// While you follow the end of a long one, so many of its parts are on the
/// screen at most, and so many stay when the oldest go behind "Show earlier".
const ON_SCREEN: (usize, usize) = (140, 90);

/// How the window is started: normally from the settings; a test or a
/// screenshot can hand it a model and a scripted session.
#[derive(Default, Clone)]
pub struct Options {
    pub model: Option<Arc<dyn ChatModel>>,
    /// Work here (None: the whole computer, or where you were last).
    pub folder: Option<PathBuf>,
    /// Send this as soon as the window is up.
    pub send: Option<String>,
    /// The conversation to open with (None: a new one).
    pub back: Option<PathBuf>,
    /// Save a render of the window here after this many ms, then quit.
    pub shot: Option<(PathBuf, u64)>,
    pub width: i32,
    pub height: i32,
    /// Open Settings at this page once the window is up.
    pub settings: Option<String>,
    /// Sections of the right panel to open (else: what the user had open).
    pub open: Option<Vec<String>>,
    /// The web for a scripted session (a real one gets it from the settings).
    pub web: Option<Arc<chuck_web::Web>>,
    /// Start listening once the window is up (as if the mic was clicked).
    pub listen: bool,
    /// Open the command palette once the window is up, with this typed.
    pub palette: Option<String>,
    /// Strike the welcome screen's code net here (renders of the window).
    pub poke: Option<(f64, f64)>,
    /// Pictures to attach before anything is sent (as if pasted).
    pub attach: Vec<PathBuf>,
    /// Files it is opened with: they stand in the message box (as if dropped there).
    pub files: Vec<PathBuf>,
    /// What the user does after so many ms, for a scripted session: `new`,
    /// `say <text>`, `open <words of its title>`, `rename <words> as <name>`, `delete <words>`, `back`, `menu <words>`,
    /// `unfold`, `talk`, `mic`, `stop`; `idle` waits until no job runs, `till <words>` until they are on the screen (or in the conversation's file).
    pub then: Vec<(u64, String)>,
    /// A scripted session keeps checkpoints here, as a real one does (None: none).
    pub checkpoints: Option<PathBuf>,
}

/// What a button in the conversation asks for.
#[derive(Clone)]
enum Do {
    /// A new message, as if typed.
    Send(String),
    /// Words said before, back in the box.
    Again(String),
    /// Carry on the paused job.
    Continue,
    /// Yes to the plan.
    Plan,
    /// Settings, at a page.
    Settings(&'static str),
    /// Check a device's health.
    Check(String),
    /// Fix what a check found.
    Fix(Box<chuck_device::health::Report>),
    /// Draw this many earlier entries too.
    Earlier(usize),
    /// Put these entries (work that was folded away) into this box.
    Open(gtk::Box, Rc<Vec<usize>>),
}

/// The AI in use: the service, the model that does the work, and the ones
/// to choose from.
#[derive(Clone)]
struct Ai {
    service: String,
    model: String,
    models: Vec<String>,
}

/// A job got under way: its kernel, and what the user should hear first.
type Begun = Result<(Arc<Kernel>, Vec<String>, chuck_runtime::front::Front), String>;

struct Running {
    stop: Arc<AtomicBool>,
    answers: Sender<String>,
    steer: Sender<String>,
    /// Said when it had just ended.
    late: Vec<String>,
    events: Receiver<Event>,
    /// Its setup (asking the service which models there are) is done on the
    /// job's own thread: the window never waits for the network.
    begun: Receiver<Begun>,
    kernel: Option<Arc<Kernel>>,
    /// The one who talks with you while it works, and what he sees of the work.
    front: Option<chuck_runtime::front::Front>,
    live: chuck_runtime::front::Live,
    done: Receiver<JobReport>,
    started: Instant,
    /// It only plans.
    plans: bool,
}

struct Ui {
    window: adw::ApplicationWindow,
    /// Said across the top while Chuck can't keep anything (the disk is full).
    trouble: adw::Banner,
    stack: gtk::Stack,
    transcript: gtk::Box,
    input: gtk::TextView,
    hint: gtk::Label,
    send: gtk::Button,
    stop: gtk::Button,
    /// What it stands in: it slides in with a job, and away.
    stop_room: gtk::Revealer,
    /// The conversation on the screen: one melts into the next.
    talk_view: crate::motion::Soft,
    status: gtk::Label,
    meter: gtk::Label,
    /// Back down to the end of the conversation, and the field of a card that came while you were further up.
    jump: gtk::Button,
    asked: Asked,
    /// The line of colour that moves while Chuck works.
    belt: gtk::Box,
    vitals: crate::vitals::Vitals,
    /// A newer Chuck is out.
    fresh: fresh::Fresh,
    /// What is said over the window for a moment, with something to click.
    toasts: adw::ToastOverlay,
    /// The same over the conversation alone: what you type in stays free.
    toasts_here: adw::ToastOverlay,
    /// Where Chuck works, what it may do, which model thinks.
    scope_btn: gtk::MenuButton,
    scope: gtk::Label,
    access_btn: gtk::MenuButton,
    plan: gtk::ToggleButton,
    plan_word: gtk::Revealer,
    access: gtk::Label,
    model_btn: gtk::MenuButton,
    effort_btn: gtk::MenuButton,
    effort: gtk::Label,
    gauge: crate::pick::Gauge,
    model: gtk::Label,
    /// Shows the conversations when they are hidden: a dot says one wants you.
    chats_btn: gtk::ToggleButton,
    hide_btn: gtk::Button,
    mic: gtk::Button,
    /// The box you type in, and the bar that is there instead while you talk with it.
    composer: gtk::Box,
    talk: aloud::Bar,
    speaker: gtk::ToggleButton,
    side_btn: gtk::ToggleButton,
    split: adw::OverlaySplitView,
    /// The first-run card: no AI is connected yet.
    connect: gtk::Box,
    /// The conversations on the left, and their search.
    chats: gtk::Box,
    chats_search: gtk::SearchEntry,
    /// The screenshots waiting to go with the next message, above the box you type in.
    attach: crate::wrap::Wrap,
}

struct Lane {
    older: Unfold,
    older_box: gtk::Box,
    /// The steps behind it: what they were, not what drew them.
    folded: Rc<RefCell<Vec<Entry>>>,
    recent: gtk::Box,
    last: VecDeque<Entry>,
    /// The commands at work, under what was done.
    now: gtk::Box,
}

impl Lane {
    /// There is something in it.
    fn shown(&self) {
        if let Some(all) = self.now.parent() {
            all.set_visible(true);
        }
    }
}

/// A part of the conversation, and how far down in the view it is.
type Hold = Rc<Cell<Option<(gtk::Widget, f64)>>>;

/// The field of a card that waits out of sight.
type Asked = Rc<RefCell<Option<glib::WeakRef<gtk::Widget>>>>;

/// How far down in `view` a part is.
/// The last things of a conversation and how high up each is on the screen, the lowest first, when the view begins at `from`.
fn lowest(of: &gtk::Widget, all: &crate::glide::Glide, from: f64) -> Vec<(glib::WeakRef<gtk::Widget>, f64)> {
    std::iter::successors(of.last_child(), |c| c.prev_sibling()).filter(|c| c.is_visible() && c.height() > 0).take(8)
        .filter_map(|c| c.compute_point(all, &gtk::graphene::Point::zero()).map(|p| (c.downgrade(), p.y() as f64 - from))).collect()
}

fn height_in(part: &gtk::Widget, view: &gtk::ScrolledWindow) -> Option<f64> {
    part.compute_point(view, &gtk::graphene::Point::zero()).map(|p| p.y() as f64)
}

thread_local! {
    /// Whether the conversation's view follows its end, and what has to stay where it is.
    static VIEW: RefCell<Option<(Rc<Cell<bool>>, Hold)>> = const { RefCell::new(None) };
    /// The box you type in.
    static INPUT: RefCell<Option<gtk::TextView>> = const { RefCell::new(None) };
}

/// Something in the conversation opens or closes under your hand: it stays
/// where it is, also when the view was following the end.
fn stay(w: &impl IsA<gtk::Widget>) {
    let w = w.upcast_ref::<gtk::Widget>();
    let Some(view) = w.ancestor(gtk::ScrolledWindow::static_type()).and_downcast::<gtk::ScrolledWindow>().filter(|v| v.has_css_class("chat-scroll")) else { return };
    let Some((stick, hold)) = VIEW.with(|v| v.borrow().clone()) else { return };
    let Some(y) = height_in(w, &view) else { return };
    let followed = stick.replace(false);
    hold.set(Some((w.clone(), y)));
    if !followed {
        return;
    }
    // (it all still fits, or it closed again: then the end is followed as before. Pictures are counted too: a slow computer
    // hasn't drawn any of it after half a second, and the view flew to the end)
    let begun = Cell::new(None);
    let pictures = Cell::new(0);
    view.add_tick_callback(move |view, clock| {
        let t = clock.frame_time();
        pictures.set(pictures.get() + 1);
        if pictures.get() < 5 || t - begun.get().unwrap_or_else(|| { begun.set(Some(t)); t }) < 500_000 {
            return glib::ControlFlow::Continue;
        }
        let a = view.vadjustment();
        if a.upper() - a.page_size() - a.value() <= 1.0 {
            stick.set(true);
        }
        glib::ControlFlow::Break
    });
}

/// Who moves through the conversation with the keyboard sees where they are. GTK would do that for whatever has the
/// keyboard, but a card that was just added has no place yet: it took it for the top, and the view flew there. It also
/// went to the beginning of a long text one clicked into.
fn show_where_the_keys_are(window: &adw::ApplicationWindow, chat: &gtk::ScrolledWindow) {
    if let Some(v) = chat.child().and_downcast::<gtk::Viewport>() {
        v.set_scroll_to_focus(false);
    }
    let went = Rc::new(Cell::new(None::<std::time::Instant>));
    let keys = gtk::EventControllerKey::builder().propagation_phase(gtk::PropagationPhase::Capture).build();
    let w = went.clone();
    keys.connect_key_pressed(move |_, k, _, _| {
        use gtk::gdk::Key;
        w.set(matches!(k, Key::Tab | Key::ISO_Left_Tab | Key::KP_Tab | Key::Up | Key::Down | Key::Left | Key::Right).then(std::time::Instant::now));
        glib::Propagation::Proceed
    });
    window.add_controller(keys);
    let chat = chat.downgrade();
    window.connect_focus_widget_notify(move |win| {
        let by_key = went.take().is_some_and(|t| t.elapsed() < Duration::from_millis(300));
        let (Some(f), Some(chat)) = (gtk::prelude::GtkWindowExt::focus(win).filter(|_| by_key), chat.upgrade()) else { return };
        let Some(b) = chat.child().filter(|c| f.is_ancestor(c)).and_then(|_| f.compute_bounds(&chat)) else { return };
        let a = chat.vadjustment();
        let top = a.value() + b.y() as f64;
        a.clamp_page(top - 12.0, top + b.height() as f64 + 12.0);
    });
}

struct State {
    ui: Ui,
    panel: Panel,
    opts: Options,
    /// Where Chuck works: home is the whole computer.
    folder: PathBuf,
    /// The conversation that is open, and the file it is kept in.
    saved: Saved,
    file: PathBuf,
    /// The other conversations something goes on in, or that were open a moment ago.
    away: Vec<Talk>,
    /// One of those is swapped in: what happens to it isn't on the screen.
    behind: bool,
    /// Its job ended while another conversation was open.
    unseen: bool,
    /// What the list of conversations shows of them.
    marked: RefCell<Vec<(PathBuf, Mark)>>,
    /// What is in that list.
    listed: RefCell<Vec<String>>,
    /// Where the open conversation is shown, and whether the view follows its end.
    stage: adw::Clamp,
    glide: crate::glide::Glide,
    follow: Rc<Cell<bool>>,
    /// What has to stay where it is while something comes above it.
    hold: Hold,
    new_panel: Rc<dyn Fn() -> Panel>,
    running: Option<Running>,
    names: HashMap<AgentId, (String, Role)>,
    models: HashMap<AgentId, String>,
    lane: Option<Lane>,
    /// The parts of the conversation on the screen, oldest first, each with the entry it shows.
    drawn: VecDeque<(gtk::Widget, usize)>,
    /// The entry being drawn, when it isn't a new one.
    drawing: Option<usize>,
    /// "Show N earlier", above them.
    more: Option<gtk::Button>,
    /// The file being written live: (who, its path, the card's head, its newest lines).
    writing: Option<(AgentId, String, gtk::Label, crate::words::Words)>,
    /// The cards of files being written this reply: gone once the reply is in (its action lines say what was
    /// written), so the conversation keeps only what was said and done.
    live_cards: Vec<gtk::Box>,
    /// The reply being written, as it comes.
    typing: Option<Flowing>,
    /// The same, for the reply that is about to be added: it is on the screen, whole.
    grown: Option<Reply>,
    /// What was found or seen, until the line that says how it was looked for is there: it goes under that.
    held: Vec<Entry>,
    /// What each running command printed so far (its end), for its line in the lane.
    printed: HashMap<AgentId, String>,
    /// What each agent just changed in a file, for the line that says so.
    changed: HashMap<AgentId, String>,
    at_work: HashMap<AgentId, AtWork>,
    /// More than its last lines are shown of what it thinks.
    reads_along: Rc<Cell<bool>>,
    /// The cards that wait for an answer.
    waiting: Vec<Waits>,
    /// Screenshots pasted for the next message.
    pasted: Vec<PathBuf>,
    /// How many of them are still being read or written down.
    coming: Rc<Cell<usize>>,
    /// Those of the conversations that aren't open.
    unsent_pics: HashMap<String, Vec<PathBuf>>,
    last_ps: Vec<ProcInfo>,
    /// What the buttons in the conversation do.
    go: Option<Rc<dyn Fn(Do)>>,
    /// Stop pressed: an automatic "keep going" that was about to start doesn't.
    auto_cancel: Rc<Cell<bool>>,
    /// MCP servers: started with the window, shared by every job, ended with it.
    mcp: Arc<chuck_mcp::Manager>,
    /// Language servers: started on first use, ended with the window.
    lsp: Arc<chuck_code::Manager>,
    /// What jobs left running (a server), by conversation: up until it is stopped or the window closes.
    programs: HashMap<PathBuf, chuck_runtime::programs::Programs>,
    /// Daemons and reminders, and the reports they filed.
    daemons: chuck_daemon::Registry,
    inbox: chuck_daemon::Inbox,
    /// Daemons looking right now: their Stop, where their report arrives, why they woke.
    daemon_live: HashMap<i64, Live>,
    /// It's this window that looks at what is due (else `chuck watch` does).
    turn: Option<chuck_daemon::always::Turn>,
    /// A trigger check in flight (it runs off the main thread).
    daemon_check: Option<Receiver<Vec<chuck_daemon::Look>>>,
    /// This computer, and the phones and PCs it can reach now.
    devices: Vec<chuck_device::Device>,
    device_notes: Vec<String>,
    device_news: Option<(Receiver<Seen>, Sender<()>)>,
    /// Each device's last health check, and the ones being checked (its name, the conversation that asked).
    health: HashMap<String, chuck_device::health::Report>,
    checks: Vec<(String, String, Receiver<Result<chuck_device::health::Report, String>>)>,
    /// The AI in use (None: being asked).
    ai: Option<Result<Ai, String>>,
    models_asked: Option<Receiver<Result<Ai, String>>>,
    /// Replies read aloud, and the microphone.
    voice: chuck_voice::Voice,
    ears: chuck_voice::Ears,
    /// What the microphone hears, while it listens.
    heard: Option<Receiver<chuck_voice::Heard>>,
    dictated: Dictated,
    /// A hands-free talk goes on.
    aloud: Option<aloud::Aloud>,
    /// The voice is being fetched.
    setting_up: Rc<Cell<bool>>,
    /// The conversations that were just deleted, each for as long as its
    /// message stands, whether it was the open one, and whether it is wanted
    /// back and couldn't be written (nothing but this has it then).
    deleted: Vec<(u64, chat::Deleted, bool, bool)>,
    /// Long-term memory (shared with every job).
    memory: Arc<chuck_store::memory::Memory>,
    /// Stops the trial of the AI (`/bench`); its thread holds the other end while it goes on.
    trying: Option<Arc<AtomicBool>>,
    /// Cards still being worked out off the main thread (/doctor, /update).
    later: Vec<Receiver<Entry>>,
    /// Files are being put back (/undo): no job starts in the middle of that.
    putting_back: bool,
    /// A line for the status bar from a background check (an update is out).
    ticks: u64,
    tokens: u64,
    spent: f64,
    /// Prompt tokens sent, and how many of them the API's cache served.
    prompt: u64,
    cached: u64,
    unsaved: bool,
    kept: chat::Kept,
    unsent: chat::Unsent,
    /// So much of the answer that is being written was given to the voice.
    read_ahead: usize,
    /// What he said last and nobody has heard yet: it may be the answer itself, which is read at the end.
    unread: Option<String>,
    /// The AI can't be reached: since when, why, and whether the conversation has a line about it.
    no_line: Option<(Instant, String, bool)>,
    /// What he found out on the way, longer than a word, and how much was done since: nobody has heard it.
    found: Option<(String, u32)>,
    /// He has said his first word to this job, on a call.
    begun_aloud: bool,
    /// What he said on a call to the job that begins now, and what the job hears of that.
    told: Option<(String, String)>,
}

type Shared = Rc<RefCell<State>>;
/// A watcher or a scheduled job at work.
struct Live {
    stop: Arc<AtomicBool>,
    report: Receiver<chuck_runtime::daemon::DaemonReport>,
    why: String,
    daemon: chuck_daemon::Daemon,
}

fn short(model: &str) -> &str {
    model.rsplit('/').next().unwrap_or(model)
}

fn one_line(s: &str, n: usize) -> String {
    let flat: String = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= n { flat } else { format!("{}…", flat.chars().take(n - 1).collect::<String>()) }
}

impl State {
    /// Is it the whole computer Chuck works on (not one project)?
    fn whole(&self) -> bool {
        chuck_sandbox::whole_computer(&self.folder)
    }

    /// Is a job of another conversation working in this folder?
    fn worked_in(&self, folder: &Path) -> bool {
        self.away.iter().any(|t| t.running.is_some() && (t.folder == folder || t.saved.progress.work.as_deref() == folder.to_str()))
    }

    /// The project the last job worked in: the folder chosen, or the one the
    /// job opened itself. None: the computer at large.
    fn project(&self) -> Option<PathBuf> {
        self.saved.progress.work.as_ref().map(PathBuf::from).or_else(|| (!self.whole()).then(|| self.folder.clone()))
    }

    fn save(&mut self) {
        if self.unsaved && self.saved.empty() {
            self.unsaved = false; // nothing was asked: nothing to keep
        }
        if self.unsaved {
            self.saved.folder = self.folder.display().to_string();
            self.unsaved = !chat::save(&self.file, &self.saved, &mut self.kept);
        }
    }

    /// Say it over the window for a moment.
    fn toast(&self, text: &str) {
        // (what was said before it is old news: it makes room, instead of all of them standing in line)
        thread_local!(static LAST: RefCell<Option<adw::Toast>> = const { RefCell::new(None) });
        let title = glib::markup_escape_text(text);
        if LAST.with_borrow(|l| l.as_ref().is_some_and(|l| l.title().is_some_and(|l| l == title))) {
            return;
        }
        let t = adw::Toast::builder().title(&*title).timeout(4).build();
        t.connect_dismissed(|t| LAST.with_borrow_mut(|l| if l.as_ref() == Some(t) { *l = None }));
        if let Some(old) = LAST.with_borrow_mut(|l| l.replace(t.clone())) {
            old.dismiss();
        }
        self.toasts().add_toast(t);
    }

    /// Where it is said: above the message box, in the middle of the conversation; on the first screen, and over a
    /// picture that fills the window, at the foot of it.
    fn toasts(&self) -> &adw::ToastOverlay {
        let large = self.ui.toasts.child().is_some_and(|c| crate::viewer::is_open(&c));
        if large || self.ui.stack.visible_child_name().as_deref() == Some("welcome") { &self.ui.toasts } else { &self.ui.toasts_here }
    }

    /// The same, with something to click: `run`.
    fn toast_with(&self, text: &str, button: &str, secs: u32, run: impl Fn() + 'static) -> adw::Toast {
        let t = adw::Toast::builder().title(&*glib::markup_escape_text(text)).button_label(button).timeout(secs).build();
        t.connect_button_clicked(move |_| run());
        self.toasts().add_toast(t.clone());
        t
    }

    /// Every conversation that isn't on the disk yet. -> now all are.
    fn save_all(&mut self) -> bool {
        self.save();
        for t in self.away.iter_mut().filter(|t| t.unsaved && !t.saved.empty()) {
            t.unsaved = !chat::save(&t.file, &t.saved, &mut t.kept);
        }
        self.deleted.retain(|d| !d.3 || d.1.back().is_err());
        !self.unsaved && !self.away.iter().any(|t| t.unsaved && !t.saved.empty()) && !self.deleted.iter().any(|d| d.3)
    }

    /// What is in the box is kept: with its conversation, or by itself while nothing was said yet.
    fn keep_box(&mut self) {
        self.keep_draft();
        let new = if self.saved.empty() { self.saved.draft().to_string() } else { String::new() };
        self.unsent.keep(&new);
    }

    /// One entry leaves the conversation, and its file.
    fn take_out(&mut self, i: usize) {
        let e = self.saved.entries.remove(i);
        self.kept.without(i, e);
        self.unsaved = true;
    }

    /// What was said while the job worked and never read by it leaves the
    /// conversation: it is said again. -> its words and pictures.
    fn take_back(&mut self, late: &str) -> (String, Vec<PathBuf>) {
        let (mut said, mut pics) = (Vec::new(), Vec::new());
        let from = self.saved.entries.iter().rposition(|e| matches!(e, Entry::User { .. })).map_or(0, |i| i + 1);
        for i in (from..self.saved.entries.len()).rev() {
            let Entry::Steer { text } = &self.saved.entries[i] else { continue };
            if slash::known(text) || slash::mistyped(text) {
                continue; // (never meant for it)
            }
            if !late.contains(text.trim()) {
                break;
            }
            said.insert(0, text.clone());
            let with = matches!(self.saved.entries.get(i + 1), Some(Entry::Pasted { .. }));
            if let Some(Entry::Pasted { paths }) = self.saved.entries.get(i + 1) {
                pics.splice(0..0, paths.iter().map(PathBuf::from));
            }
            let gone = i..i + 1 + usize::from(with);
            for w in self.drawn.iter().filter(|d| gone.contains(&d.1)).map(|d| d.0.clone()).collect::<Vec<_>>() {
                off_screen(self, &w);
            }
            for d in self.drawn.iter_mut().filter(|d| d.1 >= gone.end) {
                d.1 -= gone.len();
            }
            for at in gone.rev() {
                self.take_out(at);
            }
        }
        (if said.is_empty() { late.to_string() } else { said.join("\n\n") }, pics)
    }

    /// The next job knows what was said while this one worked, and what was
    /// answered: "no, the blue one" belongs to what was asked.
    fn tell_history(&mut self) {
        let from = self.saved.entries.iter().rposition(|e| matches!(e, Entry::User { .. })).map_or(0, |i| i + 1);
        let said: Vec<String> = self.saved.entries[from..].iter().filter_map(|e| match e {
            Entry::Steer { text } if !slash::known(text) && !slash::mistyped(text) => Some(format!("(while you worked I said:) {}", text.trim())),
            Entry::Card { text, .. } => text.split_once("\n\n**You:** ").map(|(q, a)| format!("(you asked: {}) {}", one_line(q, 300), a.trim())),
            _ => None,
        }).collect();
        if let Some((_, asked)) = self.saved.history.last_mut().filter(|(who, _)| who == "user" && !said.is_empty()) {
            *asked = format!("{asked}\n\n{}", said.join("\n"));
        }
    }

    fn who(&self, id: AgentId) -> String {
        self.names.get(&id).map(|(n, _)| n.clone()).unwrap_or_else(|| format!("#{id}"))
    }

    fn is_lead(&self, id: AgentId) -> bool {
        self.names.get(&id).is_some_and(|(n, r)| *r == Role::Lead && (n == "lead" || n == "chuck"))
    }

    fn set_running(&mut self, on: bool) {
        if self.behind {
            return;
        }
        self.ui.stop_room.set_reveal_child(on);
        self.ui.belt.set_visible(on);
        self.ui.send.set_tooltip_text(Some(if on { "Tell Chuck (it reads it at its next step)" } else {
            "Send (Enter). New line: Shift+Enter" }));
        self.what_to_type();
        if !on {
            self.ui.status.set_label("");
        }
    }

    /// The chips and the meter, from what's true now.
    fn refresh_header(&self) {
        if self.behind {
            return;
        }
        skills::here(&self.folder);
        let s = Settings::load();
        let scope = if self.whole() { "This computer".to_string() } else {
            self.folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| self.folder.display().to_string()) };
        self.ui.scope.set_label(&scope);
        self.ui.scope_btn.set_tooltip_text(Some(&if self.whole() { "Chuck works on the whole computer. Click to give it one project instead".to_string() }
            else { format!("Chuck works in {}. Click to change", tilde(&self.folder)) }));
        let access = setup::access_of(&s, &self.folder);
        self.ui.access.set_label(access_name(access));
        self.ui.access_btn.set_tooltip_text(Some("What Chuck may do without asking you"));
        self.ui.access_btn.remove_css_class("chip-full");
        if access.no_limits() {
            self.ui.access_btn.add_css_class("chip-full");
        }
        self.plan_chip();
        let thinks = setup::thinking(&s);
        self.ui.effort.set_label(thinks.name());
        self.ui.gauge.set(menus::bars(thinks));
        if matches!(thinks, setup::Thinking::Always(_)) { self.ui.effort_btn.add_css_class("chip-set") } else { self.ui.effort_btn.remove_css_class("chip-set") }
        self.ui.effort_btn.set_tooltip_text(Some(&format!("How hard it thinks: {}. {}", thinks.name(), thinks.what())));
        let (model, tip) = match &self.ai {
            _ if self.opts.model.is_some() => ("DeepSeek-V4.1-Flash".to_string(), String::new()),
            Some(Ok(ai)) => (short(&ai.model).to_string(), format!("{} on {}", ai.model, ai.service)),
            Some(Err(e)) => ("Not connected".into(), e.clone()),
            None => ("Connecting…".into(), String::new()),
        };
        self.ui.model.set_label(&model);
        self.ui.model_btn.set_tooltip_text(Some(&format!("The AI that thinks. {tip}")));
        // (one that's there but didn't answer is a problem to read about, not a first run)
        self.ui.connect.set_visible(self.opts.model.is_none() && chuck_runtime::account::account(&s).is_err());
        self.refresh_meter();
    }

    /// This hard it thinks from the next job on.
    fn set_effort(&mut self, t: setup::Thinking) {
        let mut s = Settings::load();
        if setup::thinking(&s) != t {
            setup::set_thinking(&mut s, t);
            let _ = s.save();
        }
        self.refresh_header();
    }

    fn refresh_meter(&self) {
        self.ui.meter.set_visible(self.tokens > 0);
        self.ui.meter.set_label(&fmt_usd(self.spent));
        self.ui.meter.set_tooltip_text(Some(&format!("Spent since this window opened: {} ({} tokens)", fmt_usd(self.spent), fmt_tokens(self.tokens))));
    }

    /// Work there from now on: it opens there next time too.
    fn work_in(&mut self, folder: PathBuf, shared: &Shared) {
        if folder == self.folder {
            return;
        }
        let mut s = Settings::load();
        s.set("fleet_last_folder", folder.display().to_string().into());
        let _ = s.save();
        // (what you typed was meant for there)
        let buf = self.ui.input.buffer();
        let typed = buf.text(&buf.start_iter(), &buf.end_iter(), false);
        self.begin_in(folder, shared);
        if buf.char_count() == 0 {
            buf.set_text(&typed);
        }
        self.ui.input.grab_focus();
    }

    /// Look which devices there are now, not at the next change.
    fn look_again(&self) {
        if let Some((_, look)) = &self.device_news {
            let _ = look.send(());
        }
    }

    /// What the side panel came for is gone: its room goes back to the
    /// conversation (unless you opened it yourself).
    fn leave_panel(&self) {
        if !self.behind && self.ui.side_btn.is_active() && !self.ui.split.is_collapsed() && self.opts.open.is_none() && !self.panel.worth_a_look() && !self.panel.being_read()
            && !Settings::load().map.contains_key("side_panel") {
            self.ui.side_btn.set_active(false);
        }
    }

    /// The side panel is there while there's something in it to see, unless
    /// you closed it (and always, if you opened it).
    fn show_panel(&self) {
        // (in a narrow window it would lie over the conversation)
        if self.behind || self.ui.split.is_collapsed() || self.ui.side_btn.is_active() {
            return;
        }
        let wanted = Settings::load().map.get("side_panel").and_then(|v| v.as_bool());
        if self.opts.open.is_some() || wanted.unwrap_or_else(|| self.panel.worth_a_look()) {
            // (libadwaita slides it in by its width: before the window's first layout that is 0,
            // and 0/0 tears the whole window for as long as the slide lasts)
            if self.ui.split.width() == 0 {
                let (split, b) = (self.ui.split.clone(), self.ui.side_btn.clone());
                split.add_tick_callback(move |s, _| {
                    if s.width() == 0 {
                        return glib::ControlFlow::Continue;
                    }
                    // (how wide the window is, is known only now)
                    if !s.is_collapsed() {
                        b.set_active(true);
                    }
                    glib::ControlFlow::Break
                });
            } else {
                self.ui.side_btn.set_active(true);
            }
        }
    }
}

/// Take one part of the conversation off the screen (it may be gone already).
fn off_screen(st: &mut State, w: &gtk::Widget) {
    st.drawn.retain(|d| d.0 != *w);
    if w.parent().as_ref() == Some(st.ui.transcript.upcast_ref()) {
        st.ui.transcript.remove(w);
    }
}

/// Another job begins: what changed and going back are offered under that one, and no more under this.
fn no_longer_the_last(w: &gtk::Widget) {
    let mut c = w.first_child();
    while let Some(x) = c {
        c = x.next_sibling();
        if x.has_css_class("of-last-job") { x.set_visible(false) } else if ["finished", "finished-foot", "card"].iter().any(|c| w.has_css_class(c)) || x.has_css_class("finished-foot") { no_longer_the_last(&x) }
    }
}

/// The cards of files written this reply, and the words as they came, leave
/// the conversation: what was said and done takes their place.
fn clear_live(st: &mut State) {
    for c in std::mem::take(&mut st.live_cards).into_iter().map(|c| c.upcast::<gtk::Widget>()).chain(st.typing.take().map(|r| r.row.upcast())) {
        off_screen(st, &c);
    }
    st.writing = None;
}

/// So long it is down before that is worth a line.
const LONG_DOWN: Duration = Duration::from_secs(60);

fn on_event(st: &mut State, e: Event, shared: &Shared) {
    // (something came: the line is there again)
    if !matches!(e, Event::Notice { .. } | Event::Usage { .. } | Event::Health { .. }) { st.no_line = None }
    match e {
        Event::AgentStarted { id, role, name, model, task } => {
            st.names.insert(id, (name.clone(), role));
            st.models.insert(id, short(&model).to_string());
            let _ = task;
        }
        Event::Said { id, text } => {
            let who = st.who(id);
            if st.is_lead(id) {
                st.unhold();
                let model = st.models.get(&id).cloned().unwrap_or_default();
                st.grown = st.typing.take().and_then(Flowing::done);
                clear_live(st);
                // (said again word for word, with nothing done between: once is enough)
                if !matches!(st.saved.entries.last(), Some(Entry::Lead { text: t, .. }) if t.trim() == text.trim()) {
                    st.add(Entry::Lead { text: text.clone(), model });
                }
                aloud::on_the_way(st, Some(&text), None);
                // (what isn't the entry's now has no place here)
                if let Some(r) = st.grown.take() {
                    off_screen(st, r.row.upcast_ref());
                }
                st.save(); // a reply is never lost, even if the app is killed
            } else {
                st.say("dim", format!("{who}: {}", one_line(&text, 200)));
            }
        }
        // (what was written doesn't count)
        Event::Typing { id, text } if text.is_empty() && st.is_lead(id) => {
            if let Some(r) = st.typing.take() {
                off_screen(st, r.row.upcast_ref());
            }
        }
        Event::Typing { id, text } if st.is_lead(id) && !st.behind => {
            voice::ahead(st, &text, false, false);
            match &mut st.typing {
                Some(r) => r.to(&text),
                None => {
                    let r = Flowing::new();
                    r.to(&text);
                    crate::glide::arrives(&r.row);
                    st.append(&r.row);
                    st.typing = Some(r);
                }
            }
        }
        Event::Typing { .. } => {}
        // (how it means to end: said only once that is true, but by then the voice is ready)
        Event::Closing { id, text, whole } => if st.is_lead(id) && !st.behind {
            voice::ahead(st, &text, true, whole);
        },
        Event::Thinking { id, secs, text, done } if st.is_lead(id) => {
            if done { st.thought(id, secs, &text) } else { st.thinks(id, secs, &text) }
        }
        Event::Thinking { .. } => {}
        Event::Folder { path } => {
            // a job on the computer that opened a project of its own: its checkpoints and changes are there
            st.say("step", format!("Working in {}", tilde(&path)));
            st.saved.progress.work = (!chuck_sandbox::whole_computer(&path)).then(|| path.display().to_string());
            refresh_checkpoints(st, shared);
        }
        Event::Plan { steps } => {
            st.panel.set_plan(&steps);
            st.show_panel();
            st.saved.progress.plan = steps;
            st.unsaved = true;
        }
        Event::Health { report } => {
            st.health.insert(report.device.clone(), report.clone());
            st.held.push(Entry::Health { report });
            refresh_devices(st, shared);
        }
        Event::Running { id, tool, cmd } => {
            aloud::on_the_way(st, None, None);
            st.panel.command_started(id, &tool, &cmd);
            st.printed.remove(&id);
            st.running(id, &tool, &cmd);
        }
        Event::Output { id, chunk } => {
            st.panel.output(id, &chunk);
            let kept = st.printed.entry(id).or_default();
            kept.push_str(&chunk);
            if kept.len() > 2 * PRINTED {
                *kept = crate::panel::tail(kept, PRINTED);
            }
            if let Some(l) = st.at_work.get(&id) {
                l.printed(kept);
            }
        }
        Event::Changed { id, diff } => {
            st.changed.insert(id, diff);
        }
        Event::Action { id, tool, arg, ok, summary } => {
            aloud::on_the_way(st, None, None);
            let mut out = String::new();
            st.not_running(id);
            st.panel.command_finished(id, ok, &summary);
            if matches!(tool.as_str(), "bash" | "pc" | "test" | "mcp" | "browse") || tool.starts_with("on") {
                out = st.printed.remove(&id).unwrap_or_default();
            } else if matches!(tool.as_str(), "write" | "append" | "edit" | "patch") {
                out = st.changed.remove(&id).unwrap_or_default();
            } else if ok && tool == "criteria" {
                out = st.saved.progress.board.iter().map(|g| format!("{}\n", one_line(&crate::sentence(&g.1), 300))).collect();
            } else if ok && tool == "plan" && !arg.starts_with("done") {
                out = st.saved.progress.plan.iter().map(|s| format!("{}\n", one_line(&crate::sentence(&s.0), 300))).collect();
            }
            if matches!(tool.as_str(), "search" | "fetch" | "images" | "videos") {
                st.panel.research(&tool, &arg, ok, &summary);
            }
            st.add(Entry::Did { tool, arg, ok, summary, out });
            st.unhold();
        }
        // (the line is down for a moment, and he sees to that himself: it stands beside the clock for as long, and nothing of
        // it stays. Only when it takes long there is a line that says so, one)
        Event::Notice { text, .. } if text.starts_with("Trying again (") || text.starts_with("The AI's service isn't answering") => {
            let why = text.split_once(": ").map_or("", |x| x.1).split([',', ';']).next().unwrap_or("").split(". Trying").next().unwrap_or("").to_string();
            let since = st.no_line.as_ref().map_or_else(Instant::now, |l| l.0);
            if since.elapsed() > LONG_DOWN && !st.no_line.as_ref().is_some_and(|l| l.2) {
                st.say("warn", format!("No connection to the AI for {} now: {why}. Chuck keeps trying, and goes on by himself", chuck_runtime::words::span(since.elapsed().as_secs())));
                st.no_line = Some((since, why, true));
            } else {
                let told = st.no_line.as_ref().is_some_and(|l| l.2);
                st.no_line = Some((since, why, told));
            }
        }
        Event::Notice { id, text } => {
            let _ = id;
            st.say("warn", text);
        }
        Event::Step { id, text } => {
            if st.is_lead(id) {
                clear_live(st);
            }
            st.say("step", text);
        }
        Event::Usage { id, tokens, usd, prompt, cached } => {
            let _ = id;
            st.tokens += tokens;
            st.spent += usd;
            st.prompt += prompt;
            st.cached += cached;
            st.refresh_meter();
        }
        Event::Gate { id, task: None, phase, unmet } if st.is_lead(id) => {
            st.panel.set_gate(&phase, &unmet);
            st.saved.progress.phase = phase;
            st.saved.progress.unmet = unmet;
        }
        Event::Board { criteria } => {
            st.panel.set_board(&criteria);
            st.show_panel();
            st.saved.progress.board = criteria;
        }
        Event::Browsed { id, url, title, size, ms, engine, errors, failed, warnings, steps, refused, shot, look } => {
            let _ = id;
            st.held.push(Entry::Browser(Box::new(chat::Browsed { url, title, size, ms, engine, errors, failed, warnings, steps, refused,
                                                           shot: shot.map(|p| p.display().to_string()), look })));
            // (what is being tried out has a name by now)
            refresh_programs(st, shared);
        }
        Event::Gallery { query, items } => {
            st.held.push(Entry::Gallery { query, items: items.into_iter().map(|p| chat::Picture {
                path: p.path.display().to_string(), src: p.src, page: p.page, title: p.title }).collect() });
        }
        Event::Videos { query, items } => {
            st.held.push(Entry::Videos { query, items: items.into_iter().map(|v| chat::Video {
                title: v.title, url: v.url, thumb: v.thumb.map(|t| t.display().to_string()), length: v.length }).collect() });
        }
        Event::Ask { question, options, .. } => ask(st, shared, question, options),
        Event::Confirm { command, why, outside, critical, always, .. } => confirm(st, shared, command, why, outside, critical, always),
        Event::Secret { prompt, key, .. } => secret(st, &prompt, key.as_deref()),
        Event::Schedule { kind, when, what, waits } => {
            let folder = if kind == "remind" { String::new() } else { st.folder.display().to_string() };
            let d = st.daemons.add("", when, &what, &folder, &kind, 150_000);
            if waits {
                st.daemons.enable(d.id(), false);
            }
            let title = match d.sort() { _ if waits => "Paused until you resume it", "reminder" => "Reminder set", "job" => "Job scheduled", _ => "Watcher set" };
            st.add(Entry::Card { kind: title.into(), class: "info-card".into(),
                                 text: format!("{}: {what}{}", chuck_daemon::describe(d.when()), slash::only_open()), opens: vec![] });
            refresh_daemons(st, shared);
        }
        // written down for Chuck to be improved (chuck_store::snags), not shown
        Event::Snag { .. } => {}
        Event::Writing { id, path, lines, tail, done } => {
            // the file as the model writes it: one card per file, its newest lines rolling in
            let head_text = format!("{} {path} · {} line{}", if done { "Wrote" } else { "Writing" },
                                    chuck_runtime::words::thousands(&lines.to_string()), if lines == 1 { "" } else { "s" });
            // (the words before it stay above it, as they came)
            let same = st.writing.as_ref().is_some_and(|(w, p, _, _)| *w == id && *p == path);
            if !same {
                let c = gtk::Box::new(gtk::Orientation::Vertical, 0);
                c.add_css_class("code-block");
                c.add_css_class("live-write");
                c.set_margin_top(12);
                let head = label(&head_text, &["live-head"]);
                head.set_margin_start(14);
                head.set_margin_top(10);
                let code = label(&tail, &["code-body", "live-code"]);
                code.set_wrap(false);
                code.set_ellipsize(pango::EllipsizeMode::End);
                let code = crate::words::Words::code(code, crate::code::of_file(&path));
                c.append(&head);
                c.append(&code);
                st.append(&c);
                st.live_cards.push(c.clone());
                st.writing = Some((id, path, head, code));
            } else if let Some((_, _, head, code)) = &st.writing {
                head.set_label(&head_text);
                code.say(&tail);
            }
            if done {
                st.writing = None;
            }
        }
        Event::AgentEnded { .. } | Event::Finished(_) | Event::Gate { .. } => {}
    }
}

fn finished(st: &mut State, mut report: JobReport, shared: &Shared) {
    // what the job used is over: what it leaves unused goes back to the system
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    glib::timeout_add_seconds_local_once(3, || {
        // SAFETY: may be called at any time, from any thread
        unsafe { libc::malloc_trim(0) };
    });
    st.unhold();
    clear_live(st);
    for (_, l) in st.at_work.drain() {
        l.gone();
    }
    // what was said too late for it to be read: the next thing to do, or (it was stopped, or failed) back in the box
    let over = matches!(report.outcome, Outcome::Done { .. } | Outcome::Answered { .. });
    let late: Vec<String> = report.unheard.take().into_iter().chain(st.running.as_mut().map(|r| std::mem::take(&mut r.late)).unwrap_or_default()).collect();
    let late = (!late.is_empty()).then(|| late.join("\n\n"));
    let back = late.as_ref().filter(|_| over || !st.behind).map(|l| st.take_back(l));
    st.tell_history();
    // the job's final state, read before it is let go
    if let Some(k) = st.running.as_ref().and_then(|r| r.kernel.as_ref()) {
        st.last_ps = k.ps(true);
    }
    for w in std::mem::take(&mut st.waiting) {
        if w.open() {
            answered(&w.foot, "The job ended before this was answered.");
        }
    }
    if let Outcome::Failed { error } = &report.outcome {
        chuck_store::crashlog::record("job failed", error);
    }
    let (kind, class) = match &report.outcome {
        Outcome::Done { .. } => ("Done", "done-card"),
        Outcome::Answered { text } if st.running.as_ref().is_some_and(|r| r.plans) && chuck_runtime::plan::is_one(text) => ("The plan", plan::CARD),
        Outcome::Answered { .. } => ("", ""),
        Outcome::Paused { .. } => ("Not finished yet", "gap-card"),
        Outcome::Failed { .. } => ("It couldn't go on", "gap-card"),
    };
    let reply = match &report.outcome {
        Outcome::Done { summary } => summary.clone(),
        Outcome::Answered { text } => text.clone(),
        Outcome::Paused { gaps } => paused_text(gaps),
        Outcome::Failed { error } => error.clone(),
    };
    let worked = (!chuck_sandbox::whole_computer(&report.folder)).then(|| report.folder.clone());
    st.saved.progress.work = worked.as_ref().filter(|w| **w != st.folder).map(|w| w.display().to_string());
    let took = st.running.as_ref().map_or(0, |r| r.started.elapsed().as_secs());
    let mut before = report.checkpoint.clone().and_then(|sha| st.project().map(|p| Entry::Before { folder: p.display().to_string(), sha }));
    if !kind.is_empty() {
        let head = format!("{kind} · {} · {}", fold::time(took), fmt_usd(report.usd));
        // the summary is on the card: the same words right above it would be there twice
        if matches!(st.saved.entries.last(), Some(Entry::Lead { text, .. }) if text.trim() == reply.trim()) {
            let at = st.saved.entries.len() - 1;
            st.take_out(at);
            if let Some(w) = st.drawn.iter().find(|d| d.1 == at).map(|d| d.0.clone()) {
                off_screen(st, &w);
            }
        }
        let mut text = reply.clone();
        if report.checkpoint.is_some() {
            text.push_str(&format!("\n\n{}", cards::GO_BACK));
        }
        // (the card stays the last word)
        if let Some(b) = before.take() {
            st.record(b);
        }
        if report.resume.is_some() {
            st.add(Entry::Paused { head, text });
        } else {
            let since = std::time::SystemTime::now() - std::time::Duration::from_secs(took + 3);
            let opens = if matches!(report.outcome, Outcome::Done { .. }) { made(&report.folder, &report.gate, &reply, since) } else { vec![] };
            st.add(Entry::Card { kind: head, class: class.into(), text, opens });
        }
    }
    if matches!(report.outcome, Outcome::Done { .. } | Outcome::Answered { .. }) {
        st.turn_over(took, report.usd);
    }
    if let Some(b) = before {
        st.record(b);
    }
    if st.paused_here(false).is_none() {
        st.settle_paused();
    }
    // keep going on its own when only the job's budget ran out, if the user turned that on (never past the daily limit)
    if let Some(r) = report.resume.as_ref().filter(|r| r.out_of_budget()) {
        let s = Settings::load();
        let day = s.num("budget_day_usd", 0.0, 0.0, 1e5);
        if s.map.get("fleet_auto_continue").and_then(|v| v.as_bool()) == Some(true) && day > 0.0 && r.runs < 200 {
            st.say("step", format!("This job used up what one job may spend. It carries on in 5 seconds with the same again (the daily limit \
                of {} still holds). Esc keeps it paused.", fmt_usd(day)));
            let (sh, id) = (shared.clone(), st.saved.id.clone());
            let cancelled = st.auto_cancel.clone();
            cancelled.set(false);
            glib::timeout_add_local_once(Duration::from_secs(5), move || {
                if !cancelled.get() {
                    within(&mut sh.borrow_mut(), &id, |st| if st.running.is_none() {
                        begin(st, &sh, "/continue".into(), Vec::new());
                    });
                }
            });
        }
    }
    let gate = &report.gate;
    if !gate.criteria.is_empty() || gate.is_done() {
        let unmet: Vec<String> = if gate.is_done() { Vec::new() } else { gate.check().iter().map(|u| u.describe()).collect() };
        let board: Vec<_> = gate.board().into_iter().map(|(c, ev)| (c.id.to_string(), c.text, c.verify, ev)).collect();
        st.panel.set_gate(gate.phase.label(), &unmet);
        st.panel.set_board(&board);
        st.saved.progress.phase = gate.phase.label().to_string();
        st.saved.progress.unmet = unmet;
        st.saved.progress.board = board;
    }
    aloud::on_the_way(st, None, Some(&reply));
    if matches!(report.outcome, Outcome::Done { .. }) {
        speak(st, &reply);
        attention(st, "Chuck is done", &reply);
    } else if class == plan::CARD {
        speak(st, &format!("{reply}\n\nShall I do it?"));
        attention(st, "Chuck has a plan, and waits for your yes", &crate::md::headline(&reply));
    } else if matches!(report.outcome, Outcome::Answered { .. }) {
        speak(st, &reply);
    } else {
        speak(st, &format!("{kind}.\n\n{reply}"));
        if matches!(report.outcome, Outcome::Paused { .. }) {
            attention(st, "Chuck had to stop", &reply.replace("**", ""));
        }
    }
    if report.checkpoint.is_some() {
        st.saved.progress.checkpoint = report.checkpoint.clone();
    }
    let done = matches!(report.outcome, Outcome::Done { .. });
    st.panel.job_finished();
    st.panel.tick();
    refresh_programs(st, shared);
    st.leave_panel();
    st.show_panel(); // (a server it left up has its buttons there)
    refresh_daemons(st, shared);
    st.saved.progress.finished = done;
    // (stopped in the middle of its words: it knows later what it had said)
    let said = st.saved.entries.iter().rev().take_while(|e| !matches!(e, Entry::User { .. })).find_map(|e| match e {
        Entry::Lead { text, .. } if matches!(report.outcome, Outcome::Paused { .. } | Outcome::Failed { .. }) => Some(text),
        _ => None,
    });
    let known = said.map_or_else(|| reply.clone(), |t| format!("{t}\n\n[{reply}]"));
    st.saved.history.push(("lead".into(), known));
    st.lane = None;
    st.running = None;
    st.saved.works(false);
    st.unsaved = true;
    st.ticks = 0; // (what it cost is shown now, not at the next look)
    st.unseen = st.behind;
    st.set_running(false);
    // (what he didn't read is no longer among what was said: in the same breath it is kept as unsent, or it would be nowhere
    // if Chuck was killed now)
    if !st.behind {
        st.keep_draft();
    }
    let half = st.saved.draft().to_string();
    if let Some((text, _)) = &back {
        st.saved.set_draft(&if half.trim().is_empty() { text.clone() } else { format!("{text}\n{half}") });
    }
    st.save();
    if back.is_some() && over {
        st.saved.set_draft(&half); // (asked in a moment)
        st.unsaved = true;
    }
    refresh_checkpoints(st, shared);
    refresh_chats(st, shared);
    if !st.behind {
        st.catch_up();
    }
    match back {
        Some((text, images)) if over => begin(st, shared, text, images),
        Some((_, images)) => {
            st.fill_box();
            let sh = shared.clone();
            crate::next(move || images.into_iter().for_each(|p| attach_file(&sh, p)));
        }
        None => if let Some(late) = late {
            st.say("warn", format!("Chuck didn't get to read this any more: {late}"));
        },
    }
}

/// Something was typed and sent.
fn start(shared: &Shared, text: String) {
    let mut st = shared.borrow_mut();
    let images = std::mem::take(&mut st.pasted);
    clear_attach(&st);
    begin(&mut st, shared, text, images);
}

/// It is said in the conversation `st` is at: a job starts, or the one at
/// work there hears it.
fn begin(st: &mut State, shared: &Shared, text: String, images: Vec<PathBuf>) {
    let mut text = text.trim().to_string();
    if text.is_empty() && !images.is_empty() {
        text = "Look at this picture.".into();
    }
    if text.is_empty() {
        return;
    }
    if st.putting_back {
        // (what is asked now is about the files as they will be in a moment)
        let (sh, id) = (shared.clone(), st.saved.id.clone());
        glib::timeout_add_local_once(Duration::from_millis(60), move || {
            within(&mut sh.borrow_mut(), &id, |st| begin(st, &sh, text, images));
        });
        return;
    }
    // "/plan add a login": that, planned first
    let to_plan = text.strip_prefix("/plan").filter(|r| r.starts_with(char::is_whitespace)).map(|r| r.trim().to_string()).filter(|r| !r.is_empty());
    if let Some(job) = to_plan {
        text = job;
        st.plan_first(true);
        if let Some(r) = &mut st.running {
            r.late.push(text.clone()); // (what works now goes on: this is next)
            st.add(Entry::Steer { text });
            return st.save();
        }
    }
    if let Some(open) = slash::opener(&text).filter(|_| images.is_empty() && !st.behind) {
        let sh = shared.clone();
        crate::next(move || open(&sh));
        return;
    }
    if !st.behind {
        st.keep_draft();
        st.catch_up();
    }
    // what you send is seen, also when you were reading further up (going on by itself doesn't take you away)
    if !st.behind && text != "/continue" {
        st.follow.set(true);
    }
    let shown: Vec<String> = images.iter().map(|p| p.display().to_string()).collect();
    if st.running.is_some() {
        // a command is one while a job runs, too
        let (mut words, mut there) = (text.clone(), false);
        // ("stop" is no news for the AI. Said to a question, it is the answer)
        if images.is_empty() && chuck_runtime::words::stop(&text) && (text.starts_with('/') || !st.waiting.iter().any(Waits::open)) {
            st.add(Entry::Steer { text });
            st.auto_cancel.set(true);
            st.voice.stop();
            if let Some(r) = &st.running {
                r.stop.store(true, Ordering::SeqCst);
            }
            return st.save();
        }
        if images.is_empty() && !st.behind && (slash::known(&text) || slash::mistyped(&text)) {
            if let Some(more) = text.strip_prefix("/continue") {
                if more.trim().is_empty() {
                    return st.toast("Chuck is at work on it already");
                }
                (text, words) = (more.trim().into(), more.trim().into());
            } else {
                st.add(Entry::Steer { text: text.clone() });
                there = true;
                match slash(st, shared, &text) {
                    Slash::Job(ask) => words = ask,
                    _ => return st.save(),
                }
            }
        }
        // (yes to a plan that is being made: done as soon as it is there)
        if shown.is_empty() && !st.waiting.iter().any(Waits::open) && chuck_runtime::plan::approved(&words) {
            if let Some(r) = st.running.as_mut().filter(|r| r.plans) {
                r.late.push(words);
                if !there {
                    st.add(Entry::Steer { text });
                }
                return st.save();
            }
        }
        // mid-job: it steers Chuck (a picture as its file, which it can look at)
        let said = if shown.is_empty() { words } else {
            format!("{text}\n(picture{} pasted: {} — ```read <that file>``` shows it to you)",
                    if shown.len() == 1 { "" } else { "s" }, shown.join(", "))
        };
        // (while it waits for an answer, that is what this is)
        if answer(st, &said) {
            if !shown.is_empty() {
                st.add(Entry::Pasted { paths: shown });
            }
            return st.save();
        }
        // (on a call he answers while he works, and passes on what the work has to know)
        if shown.is_empty() && !there && aloud::while_it_works(st, shared, &said) {
            st.add(Entry::Steer { text });
            return st.save();
        }
        if let Some(r) = &mut st.running {
            if let Err(e) = r.steer.send(said) {
                r.late.push(e.0); // (it was over in that moment: the next thing to do)
            }
        }
        if !there {
            st.add(Entry::Steer { text });
        }
        if !shown.is_empty() {
            st.add(Entry::Pasted { paths: shown });
        }
        return st.save();
    }
    // a project that isn't there any more can't be worked in
    if !st.folder.is_dir() && !slash::known(&text) {
        st.add(Entry::User { text });
        st.add(Entry::Card { kind: "Its folder is gone".into(), class: "gap-card".into(), text: format!("`{}` isn't there any more. Put it back and say it again, \
            or choose another place at the top.", tilde(&st.folder)), opens: vec![] });
        return st.save();
    }
    // "/continue" in a new conversation: the one that was paused last opens, and goes on
    if text.split_whitespace().next() == Some("/continue") && !st.behind {
        if let Some(l) = st.paused_elsewhere() {
            let sh = shared.clone();
            crate::next(move || {
                side::open_chat(&sh, &l);
                if sh.borrow().saved.id == l.id {
                    start(&sh, text);
                }
            });
            return;
        }
    }
    let approved = st.said_to_plan(&text, !shown.is_empty());
    // (from now on "Undo" is about the job that begins)
    if !slash::only_shows(&text) {
        for (w, _) in &st.drawn {
            no_longer_the_last(w);
        }
    }
    st.add(Entry::User { text: text.clone() });
    if !shown.is_empty() {
        st.add(Entry::Pasted { paths: shown });
    }
    if !st.behind {
        // (on a call he has just said that he does it)
        if st.told.is_none() { st.voice.stop() }
        (st.unread, st.found, st.begun_aloud) = (None, None, st.told.is_some());
    }
    // "/continue", or "keep going" after a job that paused: that job, not a new one
    let resume = match text.strip_prefix("/continue").filter(|r| r.is_empty() || r.starts_with(char::is_whitespace)) {
        Some(rest) => match st.paused_here(true) {
            Some(r) => Some((r, rest.trim().to_string())),
            None => {
                let other = chuck_runtime::resume::load(&st.folder).and_then(|r| chat::known_by(&r.thread)).filter(|l| l.id != st.saved.id && !l.elsewhere());
                st.add(Entry::Card { kind: "Nothing to continue".into(), class: "gap-card".into(), text: match other {
                    Some(l) => format!("No job is paused in this conversation. One is in **{}**: open it in the list on the left.", chuck_core::escapes::plain(&l.title)),
                    None => "No job is paused here. Say what you'd like done.".into(),
                }, opens: vec![] });
                st.save();
                return;
            }
        },
        None if approved.is_none() && chuck_runtime::resume::go_on(&text) => st.paused_here(false).map(|r| (r, String::new())),
        None => None,
    };
    let approves = approved.is_some();
    let mut ask = approved.unwrap_or_else(|| text.clone());
    if resume.is_none() && !approves && text.starts_with('/') {
        match slash(st, shared, &text) {
            Slash::No => {}
            Slash::Job(a) => ask = a,
            Slash::Done => {
                st.save();
                return;
            }
        }
    }
    if let Some((say, note)) = st.told.take() {
        st.add(Entry::Lead { text: say, model: String::new() });
        ask = format!("{ask}\n{note}");
    }
    let settings = Settings::load();
    voice::get_ready(st, &settings);
    let folder = st.folder.clone();
    let shared_with = (st.mcp.clone(), st.lsp.clone(), st.memory.clone());
    let scripted = stands_in(st, &settings, &folder);
    if scripted.is_none() {
        if let Err(e) = chuck_runtime::account::account(&settings) {
            st.add(Entry::Card { kind: "Not connected".into(), class: "gap-card".into(), text: e, opens: vec![] });
            st.save();
            return;
        }
    }
    st.panel.reset();
    refresh_devices(st, shared);
    st.saved.progress = chat::Progress::default();
    st.names.clear();
    st.models.clear();
    let (tx, rx) = channel();
    let mut job = Job::new(ask, &folder);
    job.history = st.saved.history.clone();
    job.thread = st.saved.id.clone();
    job.programs = st.programs.entry(st.file.clone()).or_insert_with(chuck_runtime::programs::Programs::kept).clone();
    job.images = images;
    job.spoken = st.aloud();
    let plans = resume.as_ref().map_or(st.saved.plan_first, |(r, _)| r.planning);
    job.planning = plans && resume.is_none();
    if job.planning {
        st.plans_too(&text);
    }
    st.settle_plan();
    if let Some((r, extra)) = resume {
        st.settle_paused();
        job.ask = extra;
        job.resume = Some(r);
    }
    let (atx, arx) = channel();
    job.answers = Some(arx);
    let (stx, srx) = channel();
    job.steer = Some(srx);
    let stop = job.stop.clone();
    let (dtx, drx) = channel();
    let (btx, brx) = channel::<Begun>();
    std::thread::Builder::new().name("chuck-job".into()).spawn(move || {
        let (mcp, lsp, memory) = shared_with;
        let (model, cfg, notes) = match scripted {
            Some((m, c)) => (m, c, Vec::new()),
            None => match setup::from_settings(&settings, &folder, None) {
                Ok(s) => (s.model, s.cfg, s.notes),
                Err(e) => {
                    let _ = btx.send(Err(e));
                    return;
                }
            },
        };
        let cfg = chuck_runtime::RuntimeConfig { mcp: Some(mcp), lsp: Some(lsp), memory: Some(memory), ..cfg };
        let rt = Runtime::new(model, cfg, Events(Some(tx)));
        let front = chuck_runtime::front::Front::new(rt.kernel.clone(), rt.model.clone(), rt.cfg.clone());
        let _ = btx.send(Ok((rt.kernel.clone(), notes, front)));
        let _ = dtx.send(rt.run(job));
    }).expect("start the job thread");
    st.saved.history.push(("user".into(), text));
    st.saved.works(true);
    st.unsaved = true;
    st.running = Some(Running { stop, answers: atx, steer: stx, late: Vec::new(), events: rx, begun: brx, kernel: None, front: None, live: Default::default(), done: drx, started: Instant::now(), plans });
    st.set_running(true);
    st.show_panel();
    st.save();
    refresh_checkpoints(st, shared);
    refresh_chats(st, shared);
    // the job's events into the window, for as long as it runs
    let (sh, id) = (shared.clone(), st.saved.id.clone());
    glib::timeout_add_local(Duration::from_millis(50), move || {
        if within(&mut sh.borrow_mut(), &id, |st| pump(st, &sh)) == Some(true) { glib::ControlFlow::Continue } else { glib::ControlFlow::Break }
    });
}

/// A scripted session brings its own model and web; the rest is as set.
fn stands_in(st: &State, settings: &Settings, folder: &Path) -> Option<(Arc<dyn chuck_model::ChatModel>, chuck_runtime::RuntimeConfig)> {
    st.opts.model.clone().map(|m| {
        let mut models = setup::models(settings);
        if models.main.is_empty() {
            models = chuck_core::Models::default();
        }
        let mut cfg = chuck_runtime::RuntimeConfig { access: setup::access_of(settings, folder), models, web: st.opts.web.clone(), check_facts: true, prove: true, find_cause: true, conservative: setup::conservative(settings), skills_auto: settings.map.get("skills_auto").and_then(|v| v.as_bool()) != Some(false),
                                           browser: Some(setup::browser_pref(settings)),
                                           resume_dir: Some(chuck_runtime::resume::default_dir()), checkpoints: st.opts.checkpoints.clone(), ..Default::default() };
        setup::think_as(settings, &mut cfg);
        (m, cfg)
    })
}

/// Drain the job's events into the window. False: no job runs any more.
fn pump(st: &mut State, shared: &Shared) -> bool {
    let Some(run) = &mut st.running else { return false };
    match run.begun.try_recv() {
        Ok(Ok((kernel, notes, front))) => {
            (run.kernel, run.front) = (Some(kernel), Some(front));
            for n in notes {
                st.say("warn", n);
            }
        }
        Ok(Err(e)) => {
            st.running = None;
            st.saved.works(false);
            st.set_running(false);
            // it was never answered: the next message doesn't build on it
            st.saved.history.pop();
            st.add(Entry::Card { kind: "Can't start".into(), class: "gap-card".into(), text: e, opens: vec![] });
            st.save();
            return false;
        }
        Err(_) => {}
    }
    let Some(run) = &st.running else { return false };
    let mut events: Vec<Event> = run.events.try_iter().take(500).collect();
    let report = run.done.try_recv().ok();
    if report.is_some() {
        events.extend(run.events.try_iter());
    }
    if let Some(r) = &mut st.running { events.iter().for_each(|e| r.live.hears(e)) }
    // words that were already overtaken needn't be drawn (that they went away has to be seen to)
    let last = events.iter().rposition(|e| matches!(e, Event::Typing { .. }));
    for (i, e) in events.into_iter().enumerate() {
        if !matches!(&e, Event::Typing { text, .. } if !text.is_empty()) || Some(i) == last {
            on_event(st, e, shared);
        }
    }
    if let Some(r) = report {
        finished(st, r, shared);
        return false; // (one that starts right after it has a watch of its own)
    }
    true
}

/// Twice a second: the job as the kernel sees it, spend, the status line.
fn tick(shared: &Shared) {
    let mut st = shared.borrow_mut();
    st.ticks += 1;
    daemon_poll(&mut st, shared);
    devices_poll(&mut st, shared);
    if let Some(r) = st.models_asked.as_ref().and_then(|rx| rx.try_recv().ok()) {
        st.models_asked = None;
        st.ai = Some(r);
        st.refresh_header();
        // (the menu that is open says "Asking…": it has the answer now)
        if st.ui.model_btn.is_active() {
            let sh = shared.clone();
            crate::next(move || menus::models_came(&sh));
        }
    }
    let asked: Vec<String> = std::iter::once((&st.saved, &st.later)).chain(st.away.iter().map(|t| (&t.saved, &t.later)))
        .filter(|(_, l)| !l.is_empty()).map(|(s, _)| s.id.clone()).collect();
    for id in asked {
        within(&mut st, &id, |st| {
            let mut arrived = Vec::new();
            st.later.retain(|rx| match rx.try_recv() {
                Ok(e) => {
                    arrived.push(e);
                    false
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => true,
                Err(_) => false,
            });
            for e in arrived {
                st.add(e);
                st.save();
            }
        });
    }
    if *st.marked.borrow() != st.marks() {
        refresh_chats(&st, shared);
    }
    // (a long job is on the disk as it goes on; and what a full disk didn't take is tried again)
    if st.ticks.is_multiple_of(if st.ui.trouble.is_revealed() { 10 } else { 20 }) {
        st.save_all();
    }
    if st.ticks.is_multiple_of(4) {
        st.keep_box();
    }
    match chuck_store::whole::trouble() {
        Some(why) => {
            let talk = st.unsaved || st.away.iter().any(|t| t.unsaved);
            st.ui.trouble.set_title(&unkept(&why, talk));
            st.ui.trouble.set_revealed(true);
        }
        None if st.ui.trouble.is_revealed() => {
            st.ui.trouble.set_revealed(false);
            refresh_chats(&st, shared); // (what couldn't be kept until now is in the list from here on)
        }
        None => {}
    }
    if let Some(run) = &st.running {
        let ps = run.kernel.as_ref().map(|k| k.ps(true)).unwrap_or_default();
        let elapsed = run.started.elapsed().as_secs();
        let lead = ps.iter().find(|p| p.ppid.is_none());
        let doing = lead.map(|p| match p.state {
            chuck_core::ProcState::Running if p.activity.starts_with("writing") => "writing".to_string(),
            chuck_core::ProcState::Running => "thinking".to_string(),
            _ if !p.activity.is_empty() => p.activity.clone(),
            _ => "working".to_string(),
        }).unwrap_or_else(|| "starting".into());
        let cmds = st.panel.busy();
        let doing = match st.panel.now() {
            Some(now) if !doing.starts_with("waiting") => now,
            _ if doing == "acting" => "Working".into(),
            _ if doing == "thinking" && st.running.as_ref().is_some_and(|r| r.plans) => "Planning".into(),
            _ => capital(&doing),
        };
        let doing = match &st.no_line {
            Some((_, why, _)) if ["address", "connect", "network", "unreachable"].iter().any(|w| why.contains(w)) => "No internet just now, trying again".into(),
            Some(_) => "The AI isn't answering just now, trying again".into(),
            None => doing,
        };
        let mut s = format!("{}:{:02}  {doing}", elapsed / 60, elapsed % 60);
        if cmds > 1 {
            s.push_str(&format!(" and {} more", cmds - 1));
        }
        st.ui.status.set_label(&s);
        let asks = st.waiting.iter().rev().find(|w| w.open()).map(|w| w.hint);
        st.ui.hint.set_label(asks.unwrap_or("Add something, or change its mind"));
        st.jump_says();
        st.last_ps = ps;
    }
    // the vital signs, every five seconds while they can be seen
    if st.ticks.is_multiple_of(10) && st.ui.vitals.root.is_mapped() {
        st.ui.vitals.show(&crate::vitals::read());
    }
    if st.ticks.is_multiple_of(2) {
        refresh_programs(&st, shared);
    }
    if st.running.is_none() && st.ticks % 20 != 1 {
        return; // nothing is being spent
    }
    show_numbers(&mut st);
}

/// The commands and the spending, in the panel.
fn show_numbers(st: &mut State) {
    let spend = chuck_store::Spend::at(&chuck_store::Spend::default_path());
    let s = Settings::load();
    let ps = st.last_ps.clone();
    let cache = (st.prompt > 0).then(|| st.cached as f64 / st.prompt as f64);
    st.panel.set_spend(&ps, &spend, s.num("budget_day_usd", 0.0, 0.0, 1e5), s.num("budget_month_usd", 0.0, 0.0, 1e6), cache);
    st.panel.tick();
}

/// Stop every job and everything it started, and wait until they have stopped.
fn shut_down(shared: &Shared) {
    let mut st = shared.borrow_mut();
    let working: Vec<String> = std::iter::once((&st.saved, &st.running)).chain(st.away.iter().map(|t| (&t.saved, &t.running)))
        .filter_map(|(s, r)| r.as_ref().map(|r| { r.stop.store(true, Ordering::SeqCst); s.id.clone() })).collect();
    let t0 = Instant::now();
    for id in working {
        within(&mut st, &id, |st| {
            chuck_tools::kill_all();
            while t0.elapsed() < Duration::from_secs(6) {
                let r = st.running.as_ref().map(|run| run.done.recv_timeout(Duration::from_millis(100)));
                match r {
                    Some(Ok(r)) => {
                        finished(st, r, shared);
                        break;
                    }
                    Some(Err(std::sync::mpsc::RecvTimeoutError::Timeout)) => chuck_tools::kill_all(),
                    _ => break,
                }
            }
            st.save();
        });
    }
    if let Some(s) = &st.trying {
        s.store(true, Ordering::SeqCst);
    }
    st.keep_box();
    st.save();
    for l in st.daemon_live.values() {
        l.stop.store(true, Ordering::SeqCst);
    }
    st.mcp.stop_all();
    st.lsp.stop_all();
    st.voice.shutdown();
    st.ears.shutdown();
    st.memory.flush();
}

/// Said while something can't be kept.
fn unkept(why: &str, talk: bool) -> String {
    format!("Can't save{}: {why}{}", if talk { " this conversation" } else { "" }, if talk { ". It stays here as long as the window is open" } else { "" })
}

/// Closing would lose what couldn't be saved: the user says whether it may.
fn lose(w: &adw::ApplicationWindow, shared: &Shared, why: &str) {
    let d = adw::AlertDialog::new(Some("This conversation isn't saved"), Some(&format!("It couldn't be: {why}. Make some room, and Chuck saves it by itself.")));
    d.add_responses(&[("stay", "Keep it open"), ("go", "Close and lose it")]);
    d.set_response_appearance("go", adw::ResponseAppearance::Destructive);
    d.set_default_response(Some("stay"));
    d.set_close_response("stay");
    let (win, sh) = (w.clone(), shared.clone());
    d.connect_response(Some("go"), move |_, _| ended(&win, &sh));
    d.present(Some(w));
}

/// Everything is stopped, and Chuck is gone. (`close` would only close the dialog that was answered.)
fn ended(w: &adw::ApplicationWindow, shared: &Shared) {
    vanish(w, shared);
    shut_down(shared);
    if let Some(app) = w.application() {
        app.quit();
    }
}

/// What can't be kept? Then it is asked whether it may be lost.
fn lost(w: &adw::ApplicationWindow, shared: &Shared) -> bool {
    let kept = shared.borrow_mut().save_all();
    chuck_store::whole::trouble().filter(|_| !kept).inspect(|why| {
        w.present();
        lose(w, shared, why);
    }).is_some()
}

/// Closing would stop `n` jobs: that is no click by mistake.
fn stop_and_close(w: &adw::ApplicationWindow, shared: &Shared, n: usize) {
    let (what, them) = if n > 1 { (format!("Chuck is still working on {n} things"), "them") } else { ("Chuck is still working".to_string(), "it") };
    let d = adw::AlertDialog::new(Some(&what), Some(&format!("Closing stops {them}. What is done so far stays, and next time you can have {them} carry on from there.")));
    d.add_responses(&[("stay", "Keep working"), ("go", "Stop and close")]);
    d.set_response_appearance("stay", adw::ResponseAppearance::Suggested);
    d.set_default_response(Some("stay"));
    d.set_close_response("stay");
    let (win, sh) = (w.clone(), shared.clone());
    d.connect_response(Some("go"), move |_, _| {
        vanish(&win, &sh);
        shut_down(&sh);
        if !lost(&win, &sh) {
            ended(&win, &sh);
        }
    });
    d.present(Some(w));
}

/// Out of sight at once: stopping jobs takes a moment, and a window that
/// stands there meanwhile looks as if it hung.
fn vanish(w: &adw::ApplicationWindow, shared: &Shared) {
    let st = shared.borrow();
    if st.running.is_some() || st.away.iter().any(|t| t.running.is_some()) {
        w.set_visible(false);
        gtk::prelude::WidgetExt::display(w).flush();
    }
}

/// Quit for good — a signal, a logout: everything is stopped and saved
/// first, and an open dialog can't hold the app open (libadwaita takes a
/// window close with Settings open as "close Settings").
fn quit(w: &adw::ApplicationWindow, shared: &Shared) {
    vanish(w, shared);
    shut_down(shared);
    if let Some(d) = w.visible_dialog() {
        d.force_close();
    }
    w.close();
    if let Some(app) = w.application() {
        app.quit();
    }
}

fn save_shot(window: &adw::ApplicationWindow, path: &std::path::Path) -> Result<(), String> {
    let paintable = gtk::WidgetPaintable::new(Some(window));
    let (w, h) = (window.width() as f64, window.height() as f64);
    let snap = gtk::Snapshot::new();
    // CHUCK_SHOT_SCALE=2: for pictures people look at
    let scale = std::env::var("CHUCK_SHOT_SCALE").ok().and_then(|s| s.parse::<f32>().ok()).unwrap_or(1.0);
    snap.scale(scale, scale);
    paintable.snapshot(snap.upcast_ref::<gdk::Snapshot>(), w, h);
    let node = snap.to_node().ok_or("nothing to render")?;
    let renderer = window.native().and_then(|n| n.renderer()).ok_or("no renderer")?;
    let tex = renderer.render_texture(node, None);
    tex.save_to_png(path).map_err(|e| e.to_string())
}

/// The panel's sections that were left open.
fn panel_open_from_settings() -> Vec<String> {
    Settings::load().map.get("fleet_panel_open").and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
        .unwrap_or_else(|| vec!["plan".into(), "gate".into(), "commands".into()])
}

/// Every action there is, found by typing.
fn open_palette(shared: &Shared, query: &str) {
    use crate::palette::Item;
    type Run = Box<dyn Fn()>;
    let sh = shared;
    let run = |cmd: &'static str| -> Run { let sh = sh.clone(); Box::new(move || start(&sh, cmd.into())) };
    let with = |f: fn(&Shared)| -> Run { let sh = sh.clone(); Box::new(move || f(&sh)) };
    let type_in = |text: &'static str| -> Run { let sh = sh.clone(); Box::new(move || help::type_in(&sh, text)) };
    let it = |title: &str, group: &'static str, keywords: &'static str, shortcut: &'static str, run: Run| Item {
        title: title.into(), group, keywords: keywords.into(), shortcut, when: String::new(), run };
    let mut items = vec![
        it("New conversation", "Chat", "clear fresh reset", "Ctrl+N", with(|sh| sh.borrow_mut().new_chat(sh))),
        it("Find a conversation", "Chat", "search history earlier old", "Ctrl+F", with(side::search)),
        it("Stop everything", "Chat", "cancel halt kill agents commands", "Esc", with(|sh| { let b = sh.borrow().ui.stop.clone(); b.emit_clicked(); })),
        it("Plan first, or do things at once", "Chat", "plan mode propose steps approve think before", "Alt+P", with(plan::turn)),
        it("Keep going: carry on the paused job", "Chat", "continue resume unfinished", "", run("/continue")),
        it("Give this conversation a name", "Chat", "rename title call", "", run("/rename")),
        it("Go on in a copy of this conversation", "Chat", "branch fork duplicate try another way", "", run("/branch")),
        it("Save this conversation as Markdown", "Chat", "export markdown file", "", run("/export")),
        it("Check this computer", "Computer", "health diagnose wrong problems slow doctor", "", run("/check")),
        it("Fix what's wrong with this computer", "Computer", "repair health", "", run("/fix")),
        it("Connect a phone or another PC", "Computer", "device android iphone laptop ssh usb adb", "", with(|sh| settings_dialog(sh, "devices"))),
        it("What Chuck may do without asking", "Computer", "access permission full sandbox yes confirm", "", run("/access")),
        it("Remind me of something", "Computer", "alarm timer later reminder", "", type_in("/remind in 20m: ")),
        it("Watch something and report", "Computer", "daemon monitor trigger", "", type_in("/daemon every 2h: ")),
        it("Schedule a job", "Computer", "cron routine every day automatic later", "", type_in("/job every day at 8: ")),
        it("Work in a folder", "Project", "folder open directory code", "", with(pick_folder)),
        it("Work on the whole computer", "Project", "home leave folder", "", with(|sh| sh.borrow_mut().work_in(chuck_sandbox::jail::home(), sh))),
        it("Undo the last job", "Project", "rewind revert checkpoint", "", run("/undo")),
        it("See every change the last job made", "Project", "diff review", "", run("/diff")),
        it("Talk with Chuck, hands free", "Voice", "conversation voice speak listen call", "Ctrl+T", with(aloud::talk_clicked)),
        it("Say it instead of typing it", "Voice", "microphone listen speak dictate", "Ctrl+M", with(mic_clicked)),
        it("Read replies aloud, on or off", "Voice", "speaker speech tts mute", "", with(|sh| { let b = sh.borrow().ui.speaker.clone(); b.set_active(!b.is_active()); })),
        it("Show or hide the side panel", "View", "plan checks commands right sidebar", "Shift+F9", with(|sh| { let b = sh.borrow().ui.side_btn.clone(); b.emit_clicked(); })),
        it("Bigger text", "View", "zoom size font larger", "Ctrl+Plus", with(|_| { crate::style::resize_text(Some(10)); })),
        it("Smaller text", "View", "zoom size font", "Ctrl+Minus", with(|_| { crate::style::resize_text(Some(-10)); })),
        it("Dark, light and colours", "View", "theme look appearance night accent", "", with(|sh| settings_dialog(sh, "look"))),
        it("All settings", "Settings", "preferences options configure", "Ctrl+,", with(|sh| settings_dialog(sh, "ai"))),
        it("Choose the AI", "Settings", "model deepseek claude", "", run("/model")),
        it("How hard it thinks", "Settings", "effort thinking reasoning auto off low mid medium high max deep", "", run("/effort")),
        it("His personality: conservative, or none", "Settings", "character politics right wing opinions values", "", with(|sh| settings_dialog(sh, "ai"))),
        it("Connect an AI: its key", "Settings", "api key provider siliconflow account", "", with(|sh| settings_dialog(sh, "ai"))),
        it("A second AI: takes over, gives advice", "Settings", "fallback backup stronger other model stand in", "", with(|sh| settings_dialog(sh, "ai"))),
        it("Limits and permissions", "Settings", "budget money spend jobs", "", with(|sh| settings_dialog(sh, "jobs"))),
        it("Voice", "Settings", "kokoro speech microphone", "", with(|sh| settings_dialog(sh, "voice"))),
        it("Skills: which there are, and more of them", "Settings", "how-to add github", "", with(|sh| settings_dialog(sh, "skills"))),
        it("More tools (MCP)", "Settings", "servers mail calendar", "", with(|sh| settings_dialog(sh, "tools"))),
        it("What was spent", "Settings", "cost money budget tokens", "", run("/cost")),
        it("Does everything Chuck needs work?", "Settings", "doctor diagnose", "", run("/doctor")),
        it("Try the AI out: twelve small jobs", "Settings", "bench benchmark test score model", "", run("/bench")),
        it("Take Chuck to another computer", "Settings", "export backup pack move copy save everything", "", with(moving::pack)),
        it("Bring in a packed Chuck", "Settings", "import restore move from another computer", "", with(moving::bring)),
        it("Update Chuck", "Settings", "upgrade version newest", "", run("/update")),
        it("Every command and key", "Settings", "help keys slash shortcuts", "F1", run("/help")),
    ];
    for k in skills::commands().iter() {
        let (sh, typed) = (sh.clone(), format!("/{} ", k.name));
        items.push(Item { title: k.title.clone(), group: "Skills", keywords: format!("skill {} {}", k.name, k.about), shortcut: "", when: String::new(), run: Box::new(move || help::type_in(&sh, &typed)) });
    }
    items.extend(side::as_found(sh));
    let win = sh.borrow().ui.window.clone();
    let sh = sh.clone();
    crate::palette::show(&win, items, query, move |said| start(&sh, said.into()));
}

/// What was copied goes into the box, wherever the keyboard was.
fn paste_here(sh: &Shared) {
    let input = sh.borrow().ui.input.clone();
    input.grab_focus();
    input.emit_paste_clipboard();
}

/// Close what stands over the window, if anything does.
fn close_dialog(sh: &Shared) -> bool {
    let d = sh.try_borrow().ok().and_then(|st| st.ui.window.visible_dialog());
    d.inspect(crate::shut).is_some()
}

/// A key by itself, wherever in the window it is pressed: only while somebody talks with Chuck.
fn plain_key(sh: &Shared, key: gdk::Key) -> glib::Propagation {
    if key == gdk::Key::Escape && close_dialog(sh) {
        return glib::Propagation::Stop;
    }
    if key == gdk::Key::Escape && aloud::escape(sh) {
        return glib::Propagation::Stop;
    }
    if key == gdk::Key::space && sh.borrow().aloud.is_some() {
        aloud::next_turn(sh);
        return glib::Propagation::Stop;
    }
    glib::Propagation::Proceed
}

/// A chip under your thumb: what it says, and the menu it opens.
fn chip(icon: &str, up: bool) -> (gtk::MenuButton, gtk::Label) {
    let l = label("", &["chip-text"]);
    l.set_wrap(false);
    l.set_ellipsize(pango::EllipsizeMode::End);
    l.set_max_width_chars(26);
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 7);
    row.append(&crate::icons::image(icon));
    row.append(&l);
    let b = gtk::MenuButton::builder().child(&row).always_show_arrow(true)
        .direction(if up { gtk::ArrowType::Up } else { gtk::ArrowType::Down }).build();
    b.add_css_class("chip-btn");
    b.add_css_class("flat");
    b.set_valign(gtk::Align::Center);
    // (what it is for is not said over the menu it opened)
    b.connect_active_notify(|b| b.set_has_tooltip(!b.is_active()));
    (b, l)
}

/// The words of a row are left out, the first of `words` first, for as long as it is too narrow for them: its
/// pictures stay. (Looked at before anything of it is painted.)
fn words_that_fit(row: &gtk::Box, words: Vec<gtk::Label>) {
    row.connect_realize(move |row| {
        let Some(clock) = row.frame_clock() else { return };
        let (row, words) = (row.downgrade(), words.clone());
        let was = Cell::new((0, 0));
        clock.connect_layout(move |_| {
            // (in a very narrow window none of them are there, whatever fits)
            let Some(row) = row.upgrade().filter(|r| r.is_mapped() && r.root().is_some_and(|w| w.width() > 560)) else { return };
            const GAP: i32 = 7;
            let long = |l: &gtk::Label| (l.create_pango_layout(Some(&l.text())).pixel_size().0 + 2).min(230) + GAP;
            let all: i32 = words.iter().map(&long).sum();
            let shown: i32 = words.iter().filter(|l| l.get_visible()).map(&long).sum();
            let mut need = row.measure(gtk::Orientation::Horizontal, -1).1 - shown + all;
            // (the button that stops a job takes its room, too)
            if was.replace((row.width(), need)) == (row.width(), need) {
                return;
            }
            for l in &words {
                // (the last one, a long name, is cut before it goes)
                let last = Some(l) == words.last();
                let fits = need <= row.width() || last && need - row.width() < long(l) - 90;
                l.set_visible(fits);
                if !fits {
                    need -= long(l);
                }
            }
        });
    });
}

fn head_button(icon: &str, tip: &str) -> gtk::Button {
    let b = crate::icons::tile_button(icon, 16.0 / 34.0);
    b.add_css_class("headerbtn");
    b.set_valign(gtk::Align::Center);
    b.set_tooltip_text(Some(tip));
    b
}

/// The way into a hands-free talk: with its word on it, or nobody would look for it.
fn talk_button() -> gtk::Button {
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 7);
    line.append(&crate::icons::image("talk"));
    let l = label("Talk", &["chip-text"]);
    l.set_wrap(false);
    line.append(&l);
    let b = gtk::Button::builder().child(&line).valign(gtk::Align::Center).build();
    b.add_css_class("talkbtn");
    b.set_tooltip_text(Some("Talk with Chuck, hands free, like a call: it answers aloud, then listens again (Ctrl+T)"));
    b
}

fn head_toggle(icon: &str, tip: &str) -> gtk::ToggleButton {
    let b = gtk::ToggleButton::builder().child(&crate::icons::tile(icon, 16.0 / 34.0)).build();
    b.add_css_class("image-button");
    b.add_css_class("tile");
    b.add_css_class("headerbtn");
    b.set_valign(gtk::Align::Center);
    b.set_tooltip_text(Some(tip));
    b
}

/// A line of the left side you can press.
fn side_row(icon: &str, text: &str, key: &str, tip: &str) -> gtk::Button {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    row.append(&crate::icons::image(icon));
    let l = label(text, &[]);
    l.set_wrap(false);
    l.set_hexpand(true);
    row.append(&l);
    if !key.is_empty() {
        let k = label(key, &["side-key"]);
        k.set_wrap(false);
        row.append(&k);
    }
    let b = gtk::Button::builder().child(&row).build();
    b.add_css_class("side-row");
    if !tip.is_empty() {
        b.set_tooltip_text(Some(tip));
    }
    b
}

/// Chuck's mark: the white gi with its black belt, on its squircle.
fn gi(size: i32) -> gtk::Image {
    thread_local!(static MARK: [Option<gdk::Texture>; 2] = [&include_bytes!("../../../assets/chucknorris-icon-64.png")[..],
        &include_bytes!("../../../assets/chucknorris-icon-256.png")[..]].map(|b| gdk::Texture::from_bytes(&glib::Bytes::from_static(b)).ok()));
    let im = gtk::Image::from_paintable(MARK.with(|m| m[usize::from(size > 32)].clone()).as_ref());
    im.set_pixel_size(size);
    im
}

pub fn build(app: &adw::Application, opts: Options) {
    crate::style::apply();
    crate::icons::install();
    crate::hidden_lets_go();
    let settings = Settings::load();

    let window = adw::ApplicationWindow::builder().application(app).title("Chuck").width_request(420).height_request(420)
        .default_width(if opts.width > 0 { opts.width } else { 1280 })
        .default_height(if opts.height > 0 { opts.height } else { 840 }).build();
    window.add_css_class("main-window");
    let slot: Rc<RefCell<Option<Shared>>> = Rc::new(RefCell::new(None));

    // over the conversation: where Chuck works; what it cost, its voice, the right side
    let header = crate::head();
    header.set_title_widget(Some(&gtk::Box::new(gtk::Orientation::Horizontal, 0)));
    let chats_btn = head_toggle("chats", "Show your conversations (F9)");
    header.pack_start(&chats_btn);
    let (scope_btn, scope) = chip("computer", false);
    scope_btn.add_css_class("scope-chip");
    header.pack_start(&scope_btn);
    let side_btn = head_toggle("panel", "The steps, the checks, the commands, the devices (Shift+F9)");
    header.pack_end(&side_btn);
    let speaker = head_toggle("speaker", "Read replies aloud");
    speaker.add_css_class("speaking-on");
    header.pack_end(&speaker);
    let meter = label("", &["meter"]);
    meter.set_wrap(false);
    meter.set_valign(gtk::Align::Center);
    // (in a box of its own: a narrow window hides that)
    let meter_box = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    meter_box.append(&meter);
    header.pack_end(&meter_box);

    // the conversation
    let transcript = transcript();
    let clamp = adw::Clamp::builder().maximum_size(808).tightening_threshold(808).child(&transcript).build();
    let glide = crate::glide::Glide::new(&clamp);
    let scroller = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&glide).vexpand(true).build();
    scroller.add_css_class("chat-scroll");
    // follow the conversation while you're at the bottom; stay where you are when you scrolled up
    // to read, with a button back down
    let jump = gtk::Button::with_label("More below");
    jump.add_css_class("jump-btn");
    jump.set_halign(gtk::Align::Center);
    jump.set_valign(gtk::Align::End);
    jump.set_margin_bottom(12);
    jump.set_visible(false);
    let stick = Rc::new(Cell::new(true));
    let hold: Hold = Rc::default();
    VIEW.with(|v| v.replace(Some((stick.clone(), hold.clone()))));
    let adj = scroller.vadjustment();
    let (s1, j1, was) = (stick.clone(), jump.clone(), Cell::new(0.0));
    adj.connect_value_changed(move |a| {
        // (a little way up is up, too: whoever moves away from the end wants to read)
        let (below, up) = (a.upper() - a.page_size() - a.value(), a.value() < was.replace(a.value()));
        let at_bottom = below <= if up { 1.0 } else { 48.0 };
        s1.set(at_bottom);
        if at_bottom {
            j1.set_visible(false);
        }
    });
    let (s2, j2) = (stick.clone(), jump.clone());
    adj.connect_upper_notify(move |a| {
        if !s2.get() && a.upper() > a.page_size() {
            j2.set_visible(true);
        }
    });
    // (between working out where things go and painting them: the end is never seen to slip away and
    // come back, whatever grew: the talk, the message box, the window)
    let (s3, h3, g3, t3) = (stick.clone(), hold.clone(), glide.clone(), clamp.downgrade());
    scroller.connect_realize(move |w| {
        let Some(clock) = w.frame_clock() else { return };
        let (w, s, h, g, t) = (w.downgrade(), s3.clone(), h3.clone(), g3.clone(), t3.clone());
        // where the last things of the conversation were on the screen, and how large the window was
        let was = RefCell::new((Vec::new(), (0, 0)));
        clock.connect_layout(move |_| {
            let (Some(w), Some(t)) = (w.upgrade().filter(|w| w.is_mapped()), t.upgrade().and_then(|c| c.child())) else { return };
            let a = w.vadjustment();
            if let Some((part, y)) = h.take() {
                if let Some(now) = height_in(&part, &w) {
                    a.set_value(a.value() + now - y);
                }
            } else if s.get() {
                let (end, page) = ((a.upper() - a.page_size()).max(0.0), a.page_size());
                if end - a.value() > 0.5 {
                    a.set_value(end);
                }
                let now = lowest(&t, &g, end);
                let whole = w.root().map_or((0, 0), |r| (r.width(), r.height()));
                let (before, size) = was.replace((now.clone(), whole));
                // (the last thing that is still there tells: what goes away above it doesn't move it)
                let last = |calm: bool| now.iter().filter(|(r, _)| !calm || r.upgrade().is_some_and(|r| !crate::glide::arriving(&r)))
                    .find_map(|(r, y)| before.iter().find(|b| b.0 == *r).map(|b| b.1 - y));
                // (one on its way in moves by itself, a little: then the last that doesn't tells it exactly)
                let moved = match (last(false), last(true)) {
                    (Some(a), Some(b)) if (a - b).abs() <= crate::glide::RISE => Some(b),
                    (Some(a), None) if a.abs() <= crate::glide::RISE => None,
                    (a, _) => a,
                };
                // (a window that is being made larger or smaller has what is in it follow at once)
                if let Some(by) = moved.filter(|_| whole == size) {
                    g.moved(by, page);
                }
                return;
            }
            was.replace((vec![], (0, 0)));
        });
    });
    let asked = Asked::default();
    let (a3, s3, h4, field) = (adj.clone(), stick.clone(), hold.clone(), asked.clone());
    jump.connect_clicked(move |b| {
        s3.set(true);
        // (whatever was to stay where it was: you want to be down there)
        h4.take();
        a3.set_value(a3.upper() - a3.page_size());
        b.set_visible(false);
        // (what waits down there can be answered at once)
        if let Some(f) = field.take().and_then(|f| f.upgrade()) {
            f.grab_focus();
        }
    });
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&scroller));
    overlay.add_overlay(&jump);
    let stack = gtk::Stack::builder().transition_type(gtk::StackTransitionType::Crossfade).transition_duration(160).build();
    let first = welcome(&slot);
    // behind the first screen: the net of code glyphs that ripples where you click
    let field = crate::glyphs::GlyphField::new();
    field.keep_clear_of(&first.words);
    let first_scroll = |w: &gtk::Box| {
        let s = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).propagate_natural_height(true).vexpand(true).child(w).build();
        s.add_css_class("clear-scroll");
        s
    };
    if let Some((x, y)) = opts.poke {
        let f = field.clone();
        glib::timeout_add_local_once(Duration::from_millis(250), move || {
            f.hover(Some((x + 260.0, y + 120.0)));
            f.summon(x, y);
        });
    }
    let first_part = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let first_way = crate::motion::Soft::new(&first.root);
    first_way.set_vexpand(true);
    first_part.append(&first_way);
    stack.add_named(&first_scroll(&first_part), Some("welcome"));
    let talk_view = crate::motion::Soft::new(&overlay);
    stack.add_named(&talk_view, Some("chat"));
    stack.set_vexpand(true);
    // (as much room under what you type as over who this is)
    let below = gtk::Box::builder().orientation(gtk::Orientation::Vertical).vexpand(true).height_request(48).build();

    // the composer: what you type, and under it what goes with it
    let input = gtk::TextView::builder().wrap_mode(gtk::WrapMode::WordChar).accepts_tab(false).hexpand(true)
        .top_margin(6).bottom_margin(6).left_margin(4).right_margin(4).build();
    let hint = label("", &["composer-hint"]);
    hint.set_wrap(false);
    hint.set_ellipsize(gtk::pango::EllipsizeMode::End);
    hint.set_can_target(false);
    hint.set_valign(gtk::Align::Start);
    hint.set_margin_top(6);
    hint.set_margin_start(6);
    let in_overlay = gtk::Overlay::new();
    in_overlay.set_child(Some(&input));
    in_overlay.add_overlay(&hint);
    let h2 = hint.clone();
    input.buffer().connect_changed(move |b| h2.set_visible(b.char_count() == 0));
    crate::in_stretches(&input);
    let comp = gtk::Box::new(gtk::Orientation::Vertical, 4);
    comp.add_css_class("composer");
    let attach = crate::wrap::Wrap::new(8, false);
    attach.add_css_class("attach-row");
    attach.set_visible(false);
    comp.append(&attach);
    let insc = gtk::ScrolledWindow::builder().child(&in_overlay).hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true).min_content_height(36).max_content_height(220).hexpand(true).build();
    comp.append(&insc);
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    let clip = head_button("clip", "Add pictures or files (or paste with Ctrl+V, or drop them here)");
    row.append(&clip);
    let (access_btn, access) = chip("shield", true);
    row.append(&access_btn);
    let (model_btn, model) = chip("spark", true);
    row.append(&model_btn);
    let (effort_btn, effort) = chip("spark", true);
    let gauge = crate::pick::Gauge::new(None);
    if let Some(line) = effort.parent().and_downcast::<gtk::Box>() {
        if let Some(icon) = line.first_child() {
            line.remove(&icon);
        }
        line.prepend(&gauge);
    }
    row.append(&effort_btn);
    let (plan_btn, plan_word) = plan::button();
    row.append(&plan_btn);
    let gap = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    gap.set_hexpand(true);
    row.append(&gap);
    let mic = head_button("mic", "Say it instead of typing it (Ctrl+M). Heard on this computer, never uploaded");
    mic.add_css_class("micbtn");
    row.append(&mic);
    let talk_btn = talk_button();
    row.append(&talk_btn);
    let stop = crate::icons::tile_button("stop", 16.0 / 36.0);
    stop.add_css_class("sendbtn");
    stop.add_css_class("stopbtn");
    stop.set_valign(gtk::Align::Center);
    stop.set_tooltip_text(Some("Stop Chuck and every command it runs (Esc)"));
    let stop_room = gtk::Revealer::builder().child(&stop).transition_type(gtk::RevealerTransitionType::SlideLeft).transition_duration(200).build();
    // (the two of them stand closer: nothing is left of its room when it's gone)
    let ends = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    ends.append(&stop_room);
    row.append(&ends);
    let send = crate::icons::tile_button("send", 17.0 / 36.0);
    send.add_css_class("sendbtn");
    send.set_valign(gtk::Align::Center);
    ends.append(&send);
    // (gold when there is something to send)
    let lights_up = {
        let (send, text, attach) = (send.downgrade(), input.buffer(), attach.clone());
        move || if let Some(s) = send.upgrade() {
            let nothing = !attach.get_visible() && text.text(&text.start_iter(), &text.end_iter(), false).trim().is_empty();
            if nothing { s.add_css_class("idle") } else { s.remove_css_class("idle") }
        }
    };
    lights_up();
    let l2 = lights_up.clone();
    input.buffer().connect_changed(move |_| l2());
    attach.connect_visible_notify(move |_| lights_up());
    comp.append(&crate::wrap::Gives::new(&row));
    // (what is said least of first: the model's name is the last to go)
    let talk_word = talk_btn.child().and_then(|l| l.last_child()).and_downcast::<gtk::Label>().expect("it has its word");
    words_that_fit(&row, vec![talk_word, access.clone(), effort.clone(), model.clone()]);
    let status = label("", &["statusbar"]);
    status.set_wrap(false);
    status.set_ellipsize(pango::EllipsizeMode::End);
    let belt = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    belt.add_css_class("at-work");
    belt.set_margin_start(16);
    belt.set_margin_end(16);
    belt.set_visible(false);
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    // (its first letter over the first one of what you type)
    line.set_margin_start(16);
    line.set_margin_end(16);
    line.set_height_request(22);
    line.append(&status);
    let bottom = gtk::Box::new(gtk::Orientation::Vertical, 4);
    bottom.set_margin_start(24);
    bottom.set_margin_end(24);
    bottom.set_margin_bottom(16);
    bottom.append(&line);
    bottom.append(&belt);
    bottom.append(&comp);
    let talk = aloud::Bar::new();
    bottom.append(&talk.root);
    let bclamp = adw::Clamp::builder().maximum_size(808).tightening_threshold(808).child(&bottom).build();
    let column = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let toasts_here = adw::ToastOverlay::new();
    toasts_here.set_child(Some(&stack));
    column.append(&toasts_here);
    let foot = crate::motion::Soft::new(&bclamp);
    column.append(&foot);
    // on the first screen what you type is in the middle; in a conversation it's at the foot
    column.append(&below);
    let main = gtk::Overlay::new();
    main.set_child(Some(&field.area));
    main.add_overlay(&column);
    main.set_measure_overlay(&column, true);
    field.listen(&main);
    field.stage(&[comp.clone().upcast(), first.connect.clone().upcast()], &first_part);
    let area = field.area.clone();
    let [hero, lede] = first.words.clone();
    let rises: [gtk::Widget; 3] = [first.mark.clone().upcast(), hero.upcast(), lede.upcast()];
    crate::motion::rise(&[&rises[..], &[comp.clone().upcast()]].concat());
    let first_look = move |s: &gtk::Stack| {
        let first = s.visible_child_name().as_deref() == Some("welcome");
        if first && s.is_mapped() {
            crate::motion::rise(&rises);
        }
        // (what you type in goes there, and what stood over it goes along while it fades)
        foot.moves();
        first_way.moves();
        below.set_visible(first);
        crate::motion::fades(&area, first);
    };
    first_look(&stack);
    stack.connect_visible_child_name_notify(first_look);

    // the right side: what Chuck is doing, in sections you open
    let open = Rc::new(RefCell::new(opts.open.clone().unwrap_or_else(panel_open_from_settings)));
    let o2 = open.clone();
    let remember = opts.open.is_none();
    let of = Rc::downgrade(&slot);
    let on_toggle: Rc<dyn Fn(&'static str, bool)> = Rc::new(move |name, is_open| {
        // (what is only drawn while it can be seen is drawn at once, not when it is looked at next)
        if let Some(sh) = of.upgrade().filter(|_| is_open).and_then(|s| s.borrow().clone()) {
            crate::next(move || show_numbers(&mut sh.borrow_mut()));
        }
        let mut o = o2.borrow_mut();
        o.retain(|x| x != name);
        if is_open {
            o.push(name.to_string());
        }
        if remember {
            let mut s = Settings::load();
            s.set("fleet_panel_open", serde_json::Value::Array(o.iter().map(|x| x.clone().into()).collect()));
            let _ = s.save();
        }
    });
    // (each conversation has its own, with its own steps and commands)
    let new_panel: Rc<dyn Fn() -> Panel> = Rc::new(move || Panel::new(&open.borrow(), on_toggle.clone()));
    let panel = new_panel();
    let side_on = settings.map.get("side_panel").and_then(|v| v.as_bool()) == Some(true);
    let split = adw::OverlaySplitView::builder().sidebar_position(gtk::PackType::End).sidebar(&panel.root)
        .content(&main).show_sidebar(side_on).min_sidebar_width(300.0).max_sidebar_width(350.0)
        .sidebar_width_fraction(0.27).build();
    side_btn.set_active(side_on);
    side_btn.bind_property("active", &split, "show-sidebar").bidirectional().build();
    side_btn.connect_clicked(|b| {
        let mut s = Settings::load();
        s.set("side_panel", b.is_active().into());
        let _ = s.save();
    });

    // the left side: who this is, a new conversation, every one you had, and how this computer is doing
    let chats_box = gtk::Box::new(gtk::Orientation::Vertical, 2);
    chats_box.add_css_class("chats");
    chats_box.set_margin_start(8);
    chats_box.set_margin_end(8);
    let new_btn = side_row("new", "New conversation", "Ctrl+N", "The one that's open is kept");
    chats_box.append(&new_btn);
    let find_btn = side_row("all", "Find anything", "Ctrl+K", "A conversation, a command, a setting or a skill: type a word of it");
    chats_box.append(&find_btn);
    let chats_search = gtk::SearchEntry::builder().placeholder_text("Search conversations").build();
    chats_search.set_margin_top(8);
    chats_box.append(&chats_search);
    let chats_list = gtk::Box::new(gtk::Orientation::Vertical, 1);
    chats_list.set_margin_bottom(8);
    other_button(&chats_list, &slot);
    let marked = crate::motion::Marked::new(&chats_list, 10.0, |l| std::iter::successors(l.first_child(), |c| c.next_sibling()).find(|c| c.has_css_class("chat-current")));
    let chats_scroll = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vexpand(true)
        .child(&marked).build();
    chats_scroll.add_css_class("fades-side");
    chats_box.append(&chats_scroll);
    let vitals = crate::vitals::Vitals::new();
    vitals.root.set_margin_top(6);
    let fresh = fresh::Fresh::new();
    fresh.root.set_margin_top(6);
    chats_box.append(&fresh.root);
    chats_box.append(&vitals.root);
    let gear = side_row("settings", "Settings", "Ctrl+,", "");
    gear.set_margin_top(4);
    gear.set_margin_bottom(8);
    chats_box.append(&gear);
    let brand = crate::head();
    brand.set_title_widget(Some(&gtk::Box::new(gtk::Orientation::Horizontal, 0)));
    let who = gtk::Box::new(gtk::Orientation::Horizontal, 9);
    who.set_margin_start(4);
    who.append(&gi(28));
    let name = label("Chuck", &["app-name"]);
    name.set_wrap(false);
    who.append(&name);
    brand.pack_start(&who);
    let hide_btn = head_button("chats", "Hide this side (F9)");
    brand.pack_end(&hide_btn);
    let pane = adw::ToolbarView::new();
    pane.add_css_class("sidebar-pane");
    pane.add_top_bar(&brand);
    pane.set_content(Some(&chats_box));
    let show_chats = settings.map.get("chats_sidebar").and_then(|v| v.as_bool()).unwrap_or(true);
    let content = adw::ToolbarView::new();
    content.add_top_bar(&header);
    let trouble = adw::Banner::builder().button_label("Try again").build();
    content.add_top_bar(&trouble);
    let sh = slot.clone();
    trouble.connect_button_clicked(move |t| {
        let Some(sh) = sh.borrow().clone() else { return };
        if let Ok(mut st) = sh.try_borrow_mut() {
            t.set_revealed(!st.save_all());
            refresh_chats(&st, &sh);
        };
    });
    content.set_content(Some(&split));
    let outer = adw::OverlaySplitView::builder().sidebar_position(gtk::PackType::Start).sidebar(&crate::wrap::AsWide::new(&pane))
        .content(&content).show_sidebar(show_chats).min_sidebar_width(240.0).max_sidebar_width(280.0)
        .sidebar_width_fraction(0.21).build();
    // (one button at a time: the one that hides it is on it)
    outer.bind_property("show-sidebar", &chats_btn, "visible").invert_boolean().sync_create().build();
    // (a side that is put away stays where nobody sees it, the keyboard with it: that goes back to where one writes)
    for split in [&outer, &split] {
        // (the side on the right is another one in every conversation)
        fn in_side(s: &adw::OverlaySplitView) -> bool {
            let at = s.root().and_downcast::<gtk::Window>().and_then(|w| gtk::prelude::GtkWindowExt::focus(&w));
            s.sidebar().zip(at).is_some_and(|(side, a)| a.is_ancestor(&side))
        }
        // (a newer libadwaita has put it on some button already when it says that the side is gone: what counts is where it was before)
        let was = Rc::new(Cell::new(false));
        let w2 = was.clone();
        split.connect_root_notify(move |s| {
            let (Some(win), s, was) = (s.root().and_downcast::<gtk::Window>(), s.downgrade(), w2.clone()) else { return };
            win.connect_focus_widget_notify(move |_| {
                let (s, was) = (s.clone(), was.clone());
                crate::next(move || if let Some(s) = s.upgrade() { was.set(in_side(&s)) });
            });
        });
        let input = input.clone();
        split.connect_show_sidebar_notify(move |s| if !s.shows_sidebar() && (in_side(s) || was.take()) {
            input.grab_focus();
        });
    }
    let keep = |on: bool| {
        let mut s = Settings::load();
        s.set("chats_sidebar", on.into());
        let _ = s.save();
    };
    let o = outer.clone();
    chats_btn.connect_clicked(move |b| {
        b.set_active(false);
        o.set_show_sidebar(true);
        keep(true);
    });
    let o = outer.clone();
    hide_btn.connect_clicked(move |_| {
        o.set_show_sidebar(false);
        if !o.is_collapsed() {
            keep(false);
        }
    });
    // a narrow window: the sides slide over the conversation instead of squeezing it
    // (a very narrow one keeps the pictures of the chips, not their words)
    for (width, splits) in [(1120.0, vec![&split]), (820.0, vec![&split, &outer]), (560.0, vec![&split, &outer])] {
        let b = adw::Breakpoint::new(adw::BreakpointCondition::new_length(adw::BreakpointConditionLengthType::MaxWidth, width,
                                                                          adw::LengthUnit::Px));
        for s in splits {
            b.add_setter(s, "collapsed", Some(&true.to_value()));
        }
        if width == 560.0 {
            for w in [access.upcast_ref::<gtk::Widget>(), model.upcast_ref(), effort.upcast_ref(), plan_word.upcast_ref(), meter_box.upcast_ref()] {
                b.add_setter(w, "visible", Some(&false.to_value()));
            }
            for w in [&access_btn, &model_btn, &effort_btn] {
                b.add_setter(w, "always-show-arrow", Some(&false.to_value()));
            }
            if let Some(word) = talk_btn.child().and_then(|l| l.last_child()) {
                b.add_setter(&word, "visible", Some(&false.to_value()));
            }
            // (as many buttons as there are fit only side by side)
            b.add_setter(&row, "spacing", Some(&0i32.to_value()));
            // (its name has the room its picture took)
            if let Some(pic) = scope.prev_sibling() {
                b.add_setter(&pic, "visible", Some(&false.to_value()));
            }
            b.add_setter(&first.mark, "pixel-size", Some(&64i32.to_value()));
            b.add_setter(&first.service, "orientation", Some(&gtk::Orientation::Vertical.to_value()));
        }
        window.add_breakpoint(b);
    }

    let toasts = adw::ToastOverlay::new();
    let above = gtk::Overlay::builder().child(&outer).build();
    above.add_css_class(crate::viewer::STAGE);
    toasts.set_child(Some(&above));
    // (one that was said on the first screen makes room for the message box when that comes down)
    let lifts = |s: &gtk::Stack, t: &adw::ToastOverlay| if s.visible_child_name().as_deref() == Some("chat") { t.add_css_class("over-talk") } else { t.remove_css_class("over-talk") };
    lifts(&stack, &toasts);
    stack.connect_visible_child_name_notify(glib::clone!(#[weak] toasts, move |s| lifts(s, &toasts)));
    let whole = crate::motion::Soft::new(&toasts);
    whole.add_css_class("melts");
    window.set_content(Some(&whole));

    // where: asked for, else the project this was started in, else where you were last, else the whole computer
    let home = chuck_sandbox::jail::home();
    let folder = opts.folder.clone()
        .or_else(|| std::env::current_dir().ok().filter(|d| *d != home && !home.starts_with(d) && d != Path::new("/")))
        .or_else(|| settings.str("fleet_last_folder").map(PathBuf::from))
        .and_then(|f| f.real().ok()).filter(|f| f.is_dir()).unwrap_or(home);
    INPUT.with(|i| i.replace(Some(input.clone())));
    show_where_the_keys_are(&window, &scroller);
    let ui = Ui { jump, asked, window: window.clone(), trouble: trouble.clone(), stack, transcript, input: input.clone(), hint, send: send.clone(), stop: stop.clone(), stop_room, talk_view,
                  status, meter, belt, vitals, fresh, toasts, toasts_here, scope_btn, scope, access_btn, access, plan: plan_btn.clone(), plan_word, model_btn, model, effort_btn, effort, gauge, chats_btn: chats_btn.clone(), hide_btn: hide_btn.clone(), mic: mic.clone(), composer: comp.clone(), talk,
                  speaker: speaker.clone(), side_btn: side_btn.clone(), split: split.clone(), connect: first.connect, chats: chats_list,
                  chats_search, attach };
    // MCP servers start in the background: the window doesn't wait for them
    let mcp = Arc::new(chuck_mcp::Manager::new(chuck_mcp::config_path()));
    if mcp.configured() {
        let m = mcp.clone();
        std::thread::Builder::new().name("mcp-start".into()).spawn(move || m.sync()).ok();
    }
    let shared: Shared = Rc::new(RefCell::new(State {
        ui, panel, opts: opts.clone(), folder: folder.clone(), saved: Saved::fresh(), file: PathBuf::new(), away: Vec::new(), behind: false, unseen: false,
        marked: RefCell::new(Vec::new()), listed: RefCell::new(Vec::new()), stage: clamp, glide, follow: stick, hold, new_panel, running: None, names: HashMap::new(),
        reads_along: Rc::default(), models: HashMap::new(), lane: None, drawn: VecDeque::new(), drawing: None, more: None, writing: None, live_cards: Vec::new(), typing: None, grown: None, held: Vec::new(), printed: HashMap::new(), changed: HashMap::new(), at_work: HashMap::new(), waiting: Vec::new(),
        pasted: Vec::new(), coming: Rc::default(), unsent_pics: HashMap::new(), last_ps: Vec::new(), go: None, auto_cancel: Rc::new(Cell::new(false)), mcp,
        lsp: Arc::new(setup::lsp(&settings)),
        programs: HashMap::new(),
        daemons: chuck_daemon::Registry::load(&chuck_daemon::Registry::default_path()),
        inbox: chuck_daemon::Inbox::load(&chuck_daemon::Inbox::default_path(), 200), daemon_live: HashMap::new(), turn: None,
        daemon_check: None, devices: vec![chuck_device::Device::this()], device_notes: Vec::new(), device_news: None,
        health: HashMap::new(), checks: Vec::new(), ai: None, models_asked: None,
        voice: chuck_voice::Voice::new(), ears: chuck_voice::Ears::new(), heard: None, dictated: Dictated::default(), aloud: None, setting_up: Rc::new(Cell::new(false)), deleted: Vec::new(),
        memory: Arc::new(chuck_store::memory::Memory::at(&chuck_store::memory::Memory::default_path())),
        trying: None, later: Vec::new(), putting_back: false, unread: None, no_line: None, found: None, begun_aloud: false, told: None, ticks: 0, tokens: 0, spent: 0.0, prompt: 0, cached: 0, unsaved: false, kept: chat::Kept::default(), unsent: chat::Unsent::default(), read_ahead: 0,
    }));
    *slot.borrow_mut() = Some(shared.clone());
    // what a button in the conversation says for you ("/diff")
    let say = gtk::gio::SimpleAction::new("say", Some(glib::VariantTy::STRING));
    let sh = shared.clone();
    say.connect_activate(move |_, what| if let Some(t) = what.and_then(|w| w.str()) { start(&sh, t.to_string()) });
    let says = gtk::gio::SimpleActionGroup::new();
    says.add_action(&say);
    window.insert_action_group("chuck", Some(&says));
    // what the conversation's own buttons do (after the click is over: they may redraw what was clicked)
    let weak = Rc::downgrade(&shared);
    shared.borrow_mut().go = Some(Rc::new(move |what: Do| {
        let Some(sh) = weak.upgrade() else { return };
        crate::next(move || {
            let busy = sh.borrow().running.is_some();
            match what {
                Do::Settings(at) => settings_dialog(&sh, at),
                Do::Check(name) => check_device(&mut sh.borrow_mut(), &sh, &name),
                Do::Again(text) => help::type_in(&sh, &text),
                Do::Earlier(to) => sh.borrow_mut().show_earlier(to),
                Do::Open(into, way) => {
                    let st = sh.borrow();
                    way.iter().filter_map(|i| fold::part(st.saved.entries.get(*i)?)).for_each(|w| into.append(&w));
                }
                Do::Send(text) if !busy => start(&sh, text),
                Do::Continue if !busy => start(&sh, "Keep going".into()),
                Do::Plan if !busy => start(&sh, "Do it".into()),
                Do::Fix(r) if !busy => start(&sh, if r.device == chuck_device::THIS { "/fix".into() } else { format!("/fix {}", r.device) }),
                _ => {}
            }
        });
    }));
    menus::wire(&shared);
    words_menu::wire(&shared, &overlay);
    {
        let mut st = shared.borrow_mut();
        load_models(&mut st);
        // always a fresh one: the others are in the list (after an update, the one you were in)
        let back = opts.back.as_ref().and_then(|f| Some((PathBuf::from(chat::load(f)?.0.folder), f.clone())));
        if !back.is_some_and(|(at, file)| st.open_talk(if at.is_dir() { at } else { folder.clone() }, file, &shared)) {
            st.begin_in(folder, &shared);
            // (typed the last time, and the window closed before it was sent)
            if let Some(text) = chat::Unsent::left() {
                st.ui.input.buffer().set_text(&text);
            }
        }
        std::thread::spawn(chat::tidy);
        st.device_news = Some(watch_devices());
        if !st.saved.entries.is_empty() {
            st.show_panel();
        }
    }

    let submit = {
        let (sh, send, waits) = (shared.clone(), send.downgrade(), Rc::new(Cell::new(false)));
        move || {
            if send_said(&sh) {
                return;
            }
            let (back, coming) = { let st = sh.borrow(); (st.putting_back, st.coming.get() > 0) };
            if back || coming {
                // (it is about the files as they will be in a moment, or a picture is on its way: it stays in the box,
                // and goes by itself then)
                if waits.replace(true) {
                    return;
                }
                if back {
                    sh.borrow().toast("Chuck is putting files back. This is sent as soon as they are there");
                }
                let (sh, send, waits, id) = (sh.clone(), send.clone(), waits.clone(), sh.borrow().saved.id.clone());
                glib::timeout_add_local(Duration::from_millis(40), move || {
                    let (busy, here) = sh.try_borrow().map_or((true, true), |st| (st.putting_back || st.coming.get() > 0, st.saved.id == id));
                    if busy && here {
                        return glib::ControlFlow::Continue;
                    }
                    waits.set(false);
                    if let Some(b) = send.upgrade().filter(|_| here) {
                        b.emit_clicked();
                    }
                    glib::ControlFlow::Break
                });
                return;
            }
            let buf = sh.borrow().ui.input.buffer();
            let text = buf.text(&buf.start_iter(), &buf.end_iter(), false).to_string();
            if text.trim().is_empty() && sh.borrow().pasted.is_empty() {
                return;
            }
            buf.set_text("");
            start(&sh, text);
        }
    };
    let s1 = submit.clone();
    send.connect_clicked(move |_| s1());
    let sh = shared.clone();
    let stop_job = move || {
        let st = sh.borrow();
        st.auto_cancel.set(true);
        st.voice.stop();
        if let Some(r) = &st.running {
            r.stop.store(true, Ordering::SeqCst);
        }
    };
    let sj = stop_job.clone();
    stop.connect_clicked(move |_| sj());
    aloud::connect(&shared, stop_job.clone());
    let sh = shared.clone();
    talk_btn.connect_clicked(move |_| aloud::talk_clicked(&sh));
    let keys = gtk::EventControllerKey::new();
    let s2 = submit.clone();
    let sh = shared.clone();
    let suggest = skills::Suggest::on(&input, &comp);
    keys.connect_key_pressed(move |_, key, _, mods| {
        if !mods.intersects(gdk::ModifierType::SHIFT_MASK | gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK) && suggest.key(key) {
            return glib::Propagation::Stop;
        }
        if (key == gdk::Key::Return || key == gdk::Key::KP_Enter) && !mods.contains(gdk::ModifierType::SHIFT_MASK) {
            s2();
            return glib::Propagation::Stop;
        }
        if key == gdk::Key::Escape {
            // (what is opening takes the keys only a moment later: it is meant all the same)
            if close_dialog(&sh) {
                return glib::Propagation::Stop;
            }
            if !unsay(&sh) {
                stop_job();
            }
            return glib::Propagation::Stop;
        }
        // ↑ in an empty box: what you said last, to say it again or better
        if key == gdk::Key::Up {
            let st = sh.borrow();
            let buf = st.ui.input.buffer();
            if buf.char_count() == 0 {
                if let Some(t) = st.saved.entries.iter().rev().find_map(|e| match e { Entry::User { text } | Entry::Steer { text } => Some(text.clone()), _ => None }) {
                    buf.set_text(&t);
                    return glib::Propagation::Stop;
                }
            }
        }
        glib::Propagation::Proceed
    });
    input.add_controller(keys);
    // Ctrl+V of a picture (a screenshot tool's copy): it goes with the next message; text pastes as ever
    let sh = shared.clone();
    input.connect_paste_clipboard(move |tv| {
        let cb = tv.clipboard();
        if more_than_words(&cb) {
            tv.stop_signal_emission_by_name("paste-clipboard");
            paste(&sh, &cb);
        }
    });
    // (GTK's own menu there offers to paste words only)
    let menu = gtk::gio::Menu::new();
    let item = gtk::gio::MenuItem::new(Some("Paste the picture"), Some("chuck.paste-picture"));
    item.set_attribute_value("hidden-when", Some(&"action-disabled".to_variant()));
    menu.append_item(&item);
    input.set_extra_menu(Some(&menu));
    let act = gtk::gio::SimpleAction::new("paste-picture", None);
    let sh = shared.clone();
    act.connect_activate(move |_, _| { let cb = sh.borrow().ui.input.clipboard(); paste(&sh, &cb); });
    let only_picture = |cb: &gdk::Clipboard| more_than_words(cb) && !cb.formats().contains_type(String::static_type());
    act.set_enabled(only_picture(&input.clipboard()));
    let a2 = act.clone();
    input.clipboard().connect_changed(move |cb| a2.set_enabled(only_picture(cb)));
    let acts = gtk::gio::SimpleActionGroup::new();
    acts.add_action(&act);
    input.insert_action_group("chuck", Some(&acts));
    // files and pictures dropped anywhere on the conversation: the same
    let drop = gtk::DropTarget::new(glib::Type::INVALID, gdk::DragAction::COPY);
    drop.set_types(&[gdk::FileList::static_type(), gdk::Texture::static_type()]);
    let sh = shared.clone();
    drop.connect_drop(move |_, v, _, _| {
        if let Ok(files) = v.get::<gdk::FileList>() {
            return add_files(&sh, &files.files().iter().filter_map(|f| f.path()).collect::<Vec<_>>());
        }
        v.get::<gdk::Texture>().map(|t| attach_texture(&sh, &t)).is_ok()
    });
    outer.content().unwrap_or_else(|| comp.clone().upcast()).add_controller(drop);
    let sh = shared.clone();
    clip.connect_clicked(move |_| {
        let (sh, win) = (sh.clone(), sh.borrow().ui.window.clone());
        gtk::FileDialog::builder().title("Add to your message").modal(true).build()
            .open_multiple(Some(&win), gtk::gio::Cancellable::NONE, move |r| {
                let Ok(files) = r else { return };
                let paths: Vec<PathBuf> = (0..files.n_items()).filter_map(|i| files.item(i)?.downcast::<gtk::gio::File>().ok()?.path()).collect();
                add_files(&sh, &paths);
            });
    });
    // anywhere in the window: Ctrl+M dictates, Ctrl+T talks, Ctrl+N starts afresh, Ctrl+P (or Ctrl+K) finds any command;
    // and what other programs have their keys for: Ctrl+comma, Ctrl+F, Ctrl+Q, F1, F9
    let sh = shared.clone();
    let win_keys = gtk::EventControllerKey::new();
    side::search_keys(&shared);
    win_keys.connect_key_pressed(move |_, key, _, mods| {
        if !mods.contains(gdk::ModifierType::CONTROL_MASK) {
            match key {
                gdk::Key::F1 => help::help(&sh),
                gdk::Key::F9 => {
                    let (show, hide, side) = { let st = sh.borrow(); (st.ui.chats_btn.clone(), st.ui.hide_btn.clone(), st.ui.side_btn.clone()) };
                    match (mods.contains(gdk::ModifierType::SHIFT_MASK), show.get_visible()) {
                        (true, _) => side.emit_clicked(),
                        (_, true) => show.emit_clicked(),
                        _ => hide.emit_clicked(),
                    }
                }
                gdk::Key::Up | gdk::Key::Down if mods.contains(gdk::ModifierType::ALT_MASK) => side::beside(&sh, key == gdk::Key::Down),
                gdk::Key::p | gdk::Key::P if mods.contains(gdk::ModifierType::ALT_MASK) => plan::turn(&sh),
                gdk::Key::Insert if mods.contains(gdk::ModifierType::SHIFT_MASK) => paste_here(&sh),
                _ if plain_key(&sh, key) == glib::Propagation::Stop => {}
                // (whoever begins to type means the message, wherever the keyboard was)
                _ => match key.to_unicode().filter(|c| !c.is_control() && *c != ' ' && !mods.contains(gdk::ModifierType::ALT_MASK) && !mods.contains(gdk::ModifierType::SUPER_MASK)) {
                    Some(c) => {
                        let input = sh.borrow().ui.input.clone();
                        input.grab_focus();
                        input.buffer().insert_interactive_at_cursor(c.encode_utf8(&mut [0; 4]), true);
                    }
                    None => return glib::Propagation::Proceed,
                },
            }
            return glib::Propagation::Stop;
        }
        match key.to_lower() {
            gdk::Key::comma => settings_dialog(&sh, "ai"),
            gdk::Key::f => side::search(&sh),
            // (pressed while the keyboard is elsewhere: what was copied is meant for the message)
            gdk::Key::v => paste_here(&sh),
            gdk::Key::q => { let w = sh.borrow().ui.window.clone(); w.close(); }
            gdk::Key::m => mic_clicked(&sh),
            gdk::Key::t => aloud::talk_clicked(&sh),
            gdk::Key::n => sh.borrow_mut().new_chat(&sh),
            gdk::Key::p | gdk::Key::k => open_palette(&sh, ""),
            gdk::Key::plus | gdk::Key::equal | gdk::Key::KP_Add => { crate::style::resize_text(Some(10)); }
            gdk::Key::minus | gdk::Key::underscore | gdk::Key::KP_Subtract => { crate::style::resize_text(Some(-10)); }
            gdk::Key::_0 | gdk::Key::KP_0 => { crate::style::resize_text(None); }
            _ => return glib::Propagation::Proceed,
        }
        glib::Propagation::Stop
    });
    window.add_controller(win_keys);
    if let Some(q) = opts.palette.clone() {
        let sh = shared.clone();
        glib::timeout_add_local_once(Duration::from_millis(300), move || open_palette(&sh, &q));
    }
    let sh = shared.clone();
    mic.connect_clicked(move |_| mic_clicked(&sh));
    let sh = shared.clone();
    plan_btn.connect_clicked(move |_| plan::turn(&sh));
    let on = settings.map.get("tts").and_then(|v| v.as_bool()).unwrap_or(true);
    speaker.set_active(on);
    speaker_look(&speaker, on);
    if on {
        shared.borrow().voice.warm(&chuck_voice::Prefs::from(&settings));
    }
    let sh = shared.clone();
    speaker.connect_toggled(move |b| {
        let on = b.is_active();
        speaker_look(b, on);
        let mut s = Settings::load();
        s.set("tts", on.into());
        let _ = s.save();
        let st = sh.borrow();
        if on {
            st.voice.warm(&chuck_voice::Prefs::from(&s));
        } else {
            st.voice.stop();
        }
    });
    let sh = shared.clone();
    gear.connect_clicked(move |_| settings_dialog(&sh, "ai"));
    let sh = shared.clone();
    find_btn.connect_clicked(move |_| open_palette(&sh, ""));
    let sh = shared.clone();
    shared.borrow().ui.vitals.root.connect_clicked(move |_| {
        let busy = sh.borrow().running.is_some();
        let mut st = sh.borrow_mut();
        if busy {
            st.ui.status.set_label("Checked once this job is done");
        } else {
            check_device(&mut st, &sh, chuck_device::THIS);
        }
    });
    let sh = shared.clone();
    new_btn.connect_clicked(move |_| sh.borrow_mut().new_chat(&sh));
    let sh = shared.clone();
    shared.borrow().ui.chats_search.connect_search_changed(move |_| {
        if let Ok(st) = sh.try_borrow() {
            refresh_chats(&st, &sh);
        }
    });
    let sh = shared.clone();
    glib::timeout_add_local(Duration::from_millis(500), move || {
        tick(&sh);
        glib::ControlFlow::Continue
    });
    // daemons: checked every 30 s while the window is open (and never after it closes)
    let sh = shared.clone();
    glib::timeout_add_seconds_local(30, move || {
        daemon_tick(&sh);
        glib::ControlFlow::Continue
    });
    let sh = shared.clone();
    glib::timeout_add_local_once(Duration::from_secs(3), move || daemon_tick(&sh));
    // is there a newer Chuck? (Settings can turn this off; scripted runs never ask)
    if opts.model.is_none() {
        fresh::watch(&shared);
    }
    let sh = shared.clone();
    shared.borrow().ui.fresh.root.connect_clicked(move |_| fresh::clicked(&sh));

    // back at it: what another window did meanwhile is here too
    let sh = shared.clone();
    // (using the screen, he mustn't type to himself)
    window.connect_is_active_notify(|w| chuck_device::screen::OWN_WINDOW.store(w.is_active(), std::sync::atomic::Ordering::Relaxed));
    window.connect_is_active_notify(move |w| if w.is_active() {
        let sh = sh.clone();
        crate::next(move || if let Ok(mut st) = sh.try_borrow_mut() {
            st.keep_draft();
            st.catch_up();
            refresh_chats(&st, &sh);
        });
    });
    // what is closed doesn't stay (it says so as it begins to fade: it is over once it has left the window)
    window.connect_visible_dialog_notify(|w| if let Some(d) = w.visible_dialog() {
        d.connect_parent_notify(|d| if d.parent().is_none() {
            let d = d.clone();
            crate::next(move || if d.parent().is_none() {
                crate::over_with(d.upcast_ref());
                // (libadwaita 1.5 keeps the bare frame of one now and then: not what was in it. A question's is its own)
                if let Some(c) = d.child().filter(|_| !d.is::<adw::AlertDialog>()) {
                    d.set_child(gtk::Widget::NONE);
                    crate::emptied(&c);
                }
            });
        });
    });
    // closing (the window, Ctrl-C, a logout's SIGTERM or SIGHUP) stops the job and every command first
    let sh = shared.clone();
    window.connect_close_request(move |w| {
        // what isn't kept anywhere is gone with the window: that is asked before anything is stopped
        // (and again when stopping has left something more to keep)
        if lost(w, &sh) {
            return glib::Propagation::Stop;
        }
        let n = { let st = sh.borrow(); st.running.iter().count() + st.away.iter().filter(|t| t.running.is_some()).count() };
        if n > 0 {
            w.present();
            stop_and_close(w, &sh, n);
            return glib::Propagation::Stop;
        }
        shut_down(&sh);
        if lost(w, &sh) { glib::Propagation::Stop } else { glib::Propagation::Proceed }
    });
    // (one that was killed couldn't)
    std::thread::spawn(chuck_tools::end_leftovers);
    // (Windows tells a window when the user signs out, and GTK closes it then)
    #[cfg(unix)]
    for sig in [libc::SIGTERM, libc::SIGHUP, libc::SIGINT] {
        let (w, sh) = (window.clone(), shared.clone());
        glib::unix_signal_add_local(sig, move || {
            quit(&w, &sh);
            glib::ControlFlow::Break
        });
    }

    // CHUCK_BENCH_FRAME=$(date +%s.%N): report the first painted frame (against the shell's clock) and memory, then quit
    if let Ok(t0) = std::env::var("CHUCK_BENCH_FRAME") {
        let app = app.clone();
        window.connect_map(move |w| {
            let (app, t0) = (app.clone(), t0.clone());
            if let Some(clock) = w.frame_clock() {
                let fired = Rc::new(Cell::new(false));
                clock.connect_after_paint(move |_| {
                    if fired.replace(true) {
                        return;
                    }
                    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_secs_f64()).unwrap_or(0.0);
                    let start: f64 = t0.parse().unwrap_or(now);
                    let rss = std::fs::read_to_string("/proc/self/status").ok().and_then(|s| s.lines()
                        .find(|l| l.starts_with("VmRSS:")).map(|l| l.split_whitespace().nth(1).unwrap_or("0").to_string()))
                        .unwrap_or_default();
                    println!("first-frame {:.3} rss-kb {rss}", now - start);
                    app.quit();
                });
            }
        });
    }
    // (without a graphics card the processor draws all of it: a wide soft shadow around a dialog takes it longer than the rest of the picture)
    window.connect_map(|w| if w.native().and_then(|n| n.renderer()).is_some_and(|r| r.type_().name() == "GskCairoRenderer") {
        w.add_css_class("drawn-by-hand");
    });
    // (before it is there: the first words of a reopened conversation would be selected else)
    let first_word: gtk::Widget = if shared.borrow().ui.connect.get_visible() { first.key.clone().upcast() } else { input.clone().upcast() };
    gtk::prelude::GtkWindowExt::set_focus(&window, Some(&first_word));
    window.present();
    first_word.grab_focus();
    // a damaged settings file: where what was in it went, or "not connected" would be all there is to read
    if let Some(p) = Settings::load().problem {
        let d = adw::AlertDialog::new(Some("Your settings couldn't be read"), Some(&format!("{}.\n\nConnect your AI again, or put the file right and restart Chuck.",
            p.split_once("so ").map_or(p.as_str(), |(_, rest)| rest))));
        d.add_response("ok", "OK");
        d.present(Some(&window));
    }
    if let Some(at) = opts.settings.clone() {
        let sh = shared.clone();
        glib::timeout_add_local_once(Duration::from_millis(100), move || settings_dialog(&sh, &at));
    }
    if opts.listen {
        let sh = shared.clone();
        glib::timeout_add_local_once(Duration::from_millis(400), move || mic_clicked(&sh));
    }
    // the connection to the service and the account's model list, ready before the first message is sent
    if opts.model.is_none() {
        crate::next(|| setup::warm_up(&Settings::load()));
    }
    for p in &opts.attach {
        attach_file(&shared, p.clone());
    }
    if !opts.files.is_empty() {
        add_files(&shared, &opts.files);
    }
    let sent = Rc::new(Cell::new(opts.send.is_none()));
    if let Some(text) = opts.send.clone() {
        let (sh, sent) = (shared.clone(), sent.clone());
        glib::timeout_add_local_once(Duration::from_millis(150), move || {
            start(&sh, text);
            sent.set(true);
        });
    }
    if !opts.then.is_empty() || opts.shot.is_some() {
        scripted(&shared, &window, sent, opts.then.clone(), opts.shot.clone());
    }
}

/// What happens in a scripted session, each in its time. That time stands still while the computer is too busy to
/// keep up, and while something is waited for: a slow computer does the same as a fast one, only later.
fn scripted(shared: &Shared, window: &adw::ApplicationWindow, sent: Rc<Cell<bool>>, mut acts: Vec<(u64, String)>, mut shot: Option<(PathBuf, u64)>) {
    acts.sort_by_key(|a| a.0);
    let mut acts = std::collections::VecDeque::from(acts);
    let (sh, w) = (shared.clone(), window.clone());
    let (mut clock, mut last, mut waits) = (Duration::ZERO, std::time::Instant::now(), Duration::ZERO);
    glib::timeout_add_local(Duration::from_millis(10), move || {
        let gone = last.elapsed();
        last = std::time::Instant::now();
        while let Some((ms, what)) = acts.front().filter(|a| u128::from(a.0) <= clock.as_millis()).cloned() {
            let there = match what.split_once(' ').unwrap_or((&what, "")) {
                // (not before the first ask has gone out)
                ("idle", _) => sent.get() && sh.try_borrow().is_ok_and(|st| !st.any_running() && !st.behind),
                ("till", words) => sh.try_borrow().is_ok_and(|st| std::fs::read_to_string(&st.file).is_ok_and(|t| t.contains(words))) || shows(w.upcast_ref(), words),
                // (another window, or a program that a job started, says so)
                ("after", what) => chuck_sandbox::jail::home().join(what).exists(),
                _ => true,
            };
            if !there && waits < Duration::from_secs(60) {
                waits += gone;
                return glib::ControlFlow::Continue;
            }
            if !there {
                eprintln!("scripted: waited a minute for `{what}` ({ms})");
            }
            waits = Duration::ZERO;
            acts.pop_front();
            act(&sh, &what);
        }
        if let Some((path, _)) = shot.take_if(|s| u128::from(s.1) <= clock.as_millis()) {
            tick(&sh);
            let (w, sh) = (w.clone(), sh.clone());
            // (between a change and its layout there is nothing to draw: tried again a moment later)
            let mut tries = 20;
            glib::timeout_add_local(Duration::from_millis(250), move || {
                tries -= 1;
                match save_shot(&w, &path) {
                    Ok(()) => eprintln!("saved {}", path.display()),
                    Err(_) if tries > 0 => return glib::ControlFlow::Continue,
                    Err(e) => eprintln!("screenshot failed: {e}"),
                }
                quit(&w, &sh);
                glib::ControlFlow::Break
            });
        }
        clock += gone.min(Duration::from_millis(40));
        if acts.is_empty() && shot.is_none() { glib::ControlFlow::Break } else { glib::ControlFlow::Continue }
    });
}

/// Are these words on the screen?
fn shows(w: &gtk::Widget, words: &str) -> bool {
    let mut next = w.first_child();
    while let Some(c) = next {
        if c.is_mapped() && (c.downcast_ref::<gtk::Label>().is_some_and(|l| l.text().contains(words)) || shows(&c, words)) {
            return true;
        }
        next = c.next_sibling();
    }
    false
}

/// One thing the user of a scripted session does.
fn act(sh: &Shared, what: &str) {
    match what.split_once(' ').unwrap_or((what, "")) {
        ("idle" | "till" | "after", _) => {}
        ("undone", what) => drop(std::fs::remove_file(chuck_sandbox::jail::home().join(what))),
        ("done", what) => drop(std::fs::write(chuck_sandbox::jail::home().join(what), "")),
        ("new", _) => sh.borrow_mut().new_chat(sh),
        ("say", text) => start(sh, text.into()),
        ("type", text) => sh.borrow().ui.input.buffer().set_text(text),
        ("talk", _) => aloud::talk_clicked(sh),
        ("mic", _) => mic_clicked(sh),
        ("rename", to) => if let Some((l, name)) = to.split_once(" as ").and_then(|(t, n)| Some((chat::list(400).into_iter().find(|l| l.title.contains(t))?, n))) {
            rename(sh, &l, name);
        },
        ("delete", title) => if let Some(l) = chat::list(400).iter().find(|l| l.title.contains(title)) {
            delete(sh, l);
        },
        // the first button with these words on it, if it can be pressed
        ("press", words) => {
            fn find(w: &gtk::Widget, words: &str) -> Option<gtk::Button> {
                let mut next = w.first_child();
                while let Some(c) = next {
                    if let Some(b) = c.downcast_ref::<gtk::Button>().filter(|b| b.is_sensitive() && b.label().is_some_and(|l| l == words)).cloned().or_else(|| find(&c, words)) {
                        return Some(b);
                    }
                    next = c.next_sibling();
                }
                None
            }
            let all = sh.borrow().ui.window.clone();
            match find(all.upcast_ref(), words) { Some(b) => b.emit_clicked(), None => eprintln!("scripted: no button `{words}`") }
        }
        ("menu", title) => if let Some(l) = chat::list(400).iter().find(|l| l.title.contains(title)) {
            let near = sh.borrow().ui.chats.clone();
            row_menu(sh, l, &near, 40.0, 60.0);
        },
        ("back", _) => {
            let last = sh.borrow().deleted.last().map(|d| d.0);
            if let Some(n) = last {
                put_back(sh, n);
            }
        }
        ("unfold", what) => {
            fn all(w: &gtk::Widget) {
                if let Some(e) = w.downcast_ref::<Unfold>() {
                    e.set_expanded(true);
                } else if let Some(b) = w.downcast_ref::<gtk::Button>().filter(|b| b.has_css_class("did")) {
                    b.emit_clicked();
                }
                let mut next = w.first_child();
                while let Some(c) = next {
                    next = c.next_sibling();
                    all(&c);
                }
            }
            // (`unfold side`: what is on the right)
            let of: gtk::Widget = if what == "side" { sh.borrow().panel.root.clone().upcast() } else { sh.borrow().ui.transcript.clone().upcast() };
            all(&of);
        }
        ("close", _) => { let w = sh.borrow().ui.window.clone(); w.close(); }
        ("open", title) => if let Some(l) = chat::list(400).iter().find(|l| l.title.contains(title)) {
            open_chat(sh, l);
        },
        _ => {
            let b = sh.borrow().ui.stop.clone();
            b.emit_clicked();
        }
    }
}
