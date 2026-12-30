//! Several conversations at once. The window shows one of them; the others
//! keep their transcript, their side panel and the job that works in them,
//! and are swapped back in, as they are, when you open them. Everything
//! that happens to one happens to the state while it is swapped in, so the
//! code that draws a job doesn't know whether anyone is looking.

use super::*;

/// What belongs to one conversation, and not to the window.
pub(super) struct Talk {
    transcript: gtk::Box,
    panel: Panel,
    pub folder: PathBuf,
    pub file: PathBuf,
    pub saved: Saved,
    pub running: Option<Running>,
    names: HashMap<AgentId, (String, Role)>,
    models: HashMap<AgentId, String>,
    lane: Option<Lane>,
    drawn: VecDeque<(gtk::Widget, usize)>,
    more: Option<gtk::Button>,
    writing: Option<(AgentId, String, gtk::Label, crate::words::Words)>,
    live_cards: Vec<gtk::Box>,
    typing: Option<Flowing>,
    held: Vec<Entry>,
    printed: HashMap<AgentId, String>,
    changed: HashMap<AgentId, String>,
    at_work: HashMap<AgentId, AtWork>,
    waiting: Vec<Waits>,
    auto_cancel: Rc<Cell<bool>>,
    last_ps: Vec<ProcInfo>,
    pub later: Vec<Receiver<Entry>>,
    pub(super) unsaved: bool,
    pub(super) kept: chat::Kept,
    unseen: bool,
}

/// How a conversation in the list stands.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum Mark {
    /// A job works in it.
    Works,
    /// It waits for your answer.
    Asks,
    /// A job of another window works in it.
    Elsewhere,
    /// Its job ended while you were elsewhere.
    New,
    /// Its job isn't finished, and nobody is at it.
    Paused,
}

/// This many conversations with nothing going on stay as they were left;
/// the rest are read from the disk again when opened.
const IDLE: usize = 6;

pub(super) fn transcript() -> gtk::Box {
    let t = gtk::Box::new(gtk::Orientation::Vertical, 0);
    // (only a mark, for the tests: it has no look)
    t.add_css_class("a-talk");
    t.set_margin_start(24);
    t.set_margin_end(24);
    t.set_margin_bottom(28);
    t
}

fn mark(running: bool, waiting: &[Waits], unseen: bool) -> Option<Mark> {
    match running {
        true if waiting.iter().any(Waits::open) => Some(Mark::Asks),
        true => Some(Mark::Works),
        false => unseen.then_some(Mark::New),
    }
}

impl State {
    fn swap(&mut self, t: &mut Talk) {
        use std::mem::swap;
        swap(&mut self.ui.transcript, &mut t.transcript);
        swap(&mut self.panel, &mut t.panel);
        swap(&mut self.folder, &mut t.folder);
        swap(&mut self.file, &mut t.file);
        swap(&mut self.saved, &mut t.saved);
        swap(&mut self.running, &mut t.running);
        swap(&mut self.names, &mut t.names);
        swap(&mut self.models, &mut t.models);
        swap(&mut self.lane, &mut t.lane);
        swap(&mut self.drawn, &mut t.drawn);
        swap(&mut self.more, &mut t.more);
        swap(&mut self.writing, &mut t.writing);
        swap(&mut self.live_cards, &mut t.live_cards);
        swap(&mut self.typing, &mut t.typing);
        swap(&mut self.held, &mut t.held);
        swap(&mut self.printed, &mut t.printed);
        swap(&mut self.changed, &mut t.changed);
        swap(&mut self.at_work, &mut t.at_work);
        swap(&mut self.waiting, &mut t.waiting);
        swap(&mut self.auto_cancel, &mut t.auto_cancel);
        swap(&mut self.last_ps, &mut t.last_ps);
        swap(&mut self.later, &mut t.later);
        swap(&mut self.unsaved, &mut t.unsaved);
        swap(&mut self.kept, &mut t.kept);
        swap(&mut self.unseen, &mut t.unseen);
        (self.unread, self.found, self.begun_aloud) = (None, None, false);
    }

    /// The conversation that is open steps aside, as it is; an empty one is
    /// in its place.
    fn step_aside(&mut self) {
        self.keep_draft();
        self.save();
        let mut t = Talk {
            transcript: transcript(), panel: (self.new_panel)(), folder: self.folder.clone(), file: PathBuf::new(), saved: Saved::fresh(),
            running: None, names: HashMap::new(), models: HashMap::new(), lane: None, drawn: VecDeque::new(), more: None, writing: None, live_cards: Vec::new(), typing: None, held: Vec::new(),
            printed: HashMap::new(), changed: HashMap::new(), at_work: HashMap::new(), waiting: Vec::new(), auto_cancel: Rc::new(Cell::new(false)), last_ps: Vec::new(),
            later: Vec::new(), unsaved: false, kept: chat::Kept::default(), unseen: false,
        };
        self.swap(&mut t);
        if t.running.is_none() && t.later.is_empty() && t.saved.empty() {
            self.saved.plan_first = t.saved.plan_first;
            return; // nothing was said in it: what is typed comes along
        }
        self.ui.input.buffer().set_text("");
        let pics = std::mem::take(&mut self.pasted);
        if !pics.is_empty() {
            super::attach::clear_attach(self);
            self.unsent_pics.insert(t.saved.id.clone(), pics);
        }
        self.away.push(t);
        let idle: Vec<usize> = (0..self.away.len()).filter(|i| self.away[*i].running.is_none() && self.away[*i].later.is_empty() && !self.away[*i].unsaved).collect();
        if idle.len() > IDLE {
            self.away.remove(idle[0]);
        }
    }

    /// Open the conversation kept in `file`, which works in `folder`. -> it is open.
    pub(super) fn open_talk(&mut self, folder: PathBuf, file: PathBuf, shared: &Shared) -> bool {
        if file == self.file {
            return true;
        }
        // (another window may have deleted it since the list was made)
        let here = self.away.iter().any(|t| t.file == file);
        let read = if here { None } else { chat::load(&file) };
        if !here && read.is_none() {
            self.toast(if file.exists() { "That conversation is damaged and can't be read. A copy of it is kept" } else { "That conversation is gone: it was deleted" });
            refresh_chats(self, shared);
            return false;
        }
        self.step_aside();
        if let Some(i) = self.away.iter().position(|t| t.file == file) {
            let mut t = self.away.remove(i);
            self.swap(&mut t);
            self.catch_up();
        } else {
            self.folder = folder;
            let (saved, kept) = read.unwrap_or_default();
            (self.saved, self.kept, self.file) = (saved.known(), kept, file);
            let cut = self.saved.was_cut_off();
            self.redraw();
            self.panel.restore(&self.saved.progress);
            if cut {
                self.cut_off();
            } else if self.saved.elsewhere() {
                self.toast("Chuck is at work here, for another window");
            }
        }
        self.fill_box();
        if let Some(pics) = self.unsent_pics.remove(&self.saved.id) {
            let sh = shared.clone();
            crate::next(move || pics.into_iter().for_each(|p| super::attach::attach_file(&sh, p)));
        }
        self.show(shared);
        true
    }

    /// A new conversation in `folder`; the one that was open is kept in the
    /// list, and what works in it works on.
    pub(super) fn begin_in(&mut self, folder: PathBuf, shared: &Shared) {
        self.step_aside();
        self.folder = folder;
        (self.saved, self.kept) = (Saved::fresh(), chat::Kept::default());
        self.file = chat::file_for(&self.folder, &self.saved);
        self.redraw();
        self.panel.restore(&self.saved.progress);
        self.show(shared);
    }

    /// What was said and done as far as entry `at`, as a conversation of its own to go on in. This one stays as it is.
    pub(super) fn branch(&mut self, at: usize, shared: &Shared) {
        self.branch_to(Some(at), shared);
        self.toast(&format!("Go on here. The first one stays as it is: this is “{}”", self.saved.name));
        self.ui.input.grab_focus();
    }

    /// (None: nothing of it, only the folder.)
    pub(super) fn branch_to(&mut self, at: Option<usize>, shared: &Shared) {
        self.save();
        let mut new = Saved { folder: self.saved.folder.clone(), plan_first: self.saved.plan_first, ..Saved::fresh() };
        if let Some(at) = at {
            let taken: Vec<String> = chat::list(400).into_iter().map(|l| l.title).collect();
            new = self.saved.until(at);
            new.name = chat::another(&self.saved.title(), &taken);
        }
        self.step_aside();
        (self.saved, self.kept) = (new, chat::Kept::default());
        self.file = chat::file_for(&self.folder, &self.saved);
        self.unsaved = true;
        self.save();
        self.redraw();
        self.panel.restore(&self.saved.progress);
        self.show(shared);
        refresh_chats(self, shared);
        self.ui.input.grab_focus();
    }

    /// What is in the box, as part of what is kept.
    pub(super) fn keep_draft(&mut self) {
        let buf = self.ui.input.buffer();
        let typed = buf.text(&buf.start_iter(), &buf.end_iter(), false);
        if !self.behind && self.saved.draft().trim_end() != typed.trim_end() {
            self.saved.set_draft(&typed);
            self.unsaved |= !self.saved.empty();
        }
    }

    /// What is kept as unsent stands in the box.
    pub(super) fn fill_box(&self) {
        let (buf, draft) = (self.ui.input.buffer(), self.saved.draft());
        if !draft.is_empty() && buf.text(&buf.start_iter(), &buf.end_iter(), false).trim_end() != draft.trim_end() {
            buf.set_text(draft);
        }
    }

    /// Another window went on in this conversation: what was said there is
    /// here too (not while a job of this window writes in it).
    pub(super) fn catch_up(&mut self) {
        if self.running.is_some() {
            return;
        }
        if self.kept.more_in(&self.file) {
            self.read_again();
        }
        if self.saved.was_cut_off() {
            self.cut_off();
        }
    }

    fn read_again(&mut self) {
        self.save();
        let Some((saved, kept)) = chat::load(&self.file) else { return };
        let news = saved.entries != self.saved.entries;
        (self.saved, self.kept) = (saved.known(), kept);
        if !self.behind {
            self.fill_box();
        }
        if news {
            self.redraw();
            self.panel.restore(&self.saved.progress);
            self.follow.set(true);
        }
    }

    /// Put the conversation that was swapped in on the screen.
    fn show(&mut self, shared: &Shared) {
        self.ui.talk_view.gives_way();
        self.stage.set_child(Some(&self.ui.transcript));
        self.ui.split.set_sidebar(Some(&self.panel.root));
        self.follow.set(true);
        self.unseen = false;
        self.ui.stack.set_visible_child_name(if self.saved.entries.is_empty() { "welcome" } else { "chat" });
        self.ui.status.set_label("");
        self.mcp.set_roots(std::iter::once(&self.folder).chain(self.away.iter().filter(|t| t.running.is_some()).map(|t| &t.folder)).cloned().collect());
        self.set_running(self.running.is_some());
        self.refresh_header();
        // (what stood beside the last one may be nothing beside this one)
        self.leave_panel();
        if !self.saved.entries.is_empty() {
            self.show_panel();
        }
        refresh_checkpoints(self, shared);
        refresh_daemons(self, shared);
        refresh_devices(self, shared);
        refresh_chats(self, shared);
    }

    /// The window its job worked for was killed, or the computer went off: it says so, and can go on from there.
    fn cut_off(&mut self) {
        self.unsaved = true;
        let was = "Chuck was closed in the middle of this, or the computer went off.";
        let left = self.paused_here(false).map(|r| r.plan.into_iter().filter(|s| !s.1).map(|s| s.0).collect::<Vec<_>>());
        self.saved.history.push(("lead".into(), format!("[{was} It isn't finished.]")));
        self.add(match left {
            Some(l) => Entry::Paused { head: "Cut off".into(), text: if l.is_empty() { was.into() } else {
                format!("{was}\n\nStill to do:\n{}", l.iter().map(|s| format!("- {}", crate::sentence(s))).collect::<Vec<_>>().join("\n"))
            } },
            None => Entry::Card { kind: "Cut off".into(), class: "gap-card".into(), text: format!("{was} Nothing was done yet. Send your message again to get an answer."), opens: vec![] },
        });
        self.save();
    }

    /// A fresh conversation here.
    pub(super) fn new_chat(&mut self, shared: &Shared) {
        if self.running.is_some() || !self.saved.entries.is_empty() {
            self.begin_in(self.folder.clone(), shared);
        }
        self.ui.input.grab_focus();
    }

    /// Is a job at work in any conversation?
    pub(super) fn any_running(&self) -> bool {
        self.running.is_some() || self.away.iter().any(|t| t.running.is_some())
    }

    /// The conversations something goes on in, by their files.
    pub(super) fn marks(&self) -> Vec<(PathBuf, Mark)> {
        std::iter::once((&self.file, mark(self.running.is_some(), &self.waiting, false)))
            .chain(self.away.iter().map(|t| (&t.file, mark(t.running.is_some(), &t.waiting, t.unseen))))
            .filter_map(|(f, m)| Some((f.clone(), m?))).collect()
    }

    /// The job that was paused in this conversation. `any`: else the one
    /// paused last in this folder, if it is no other conversation's (in a
    /// terminal, or one that is gone).
    pub(super) fn paused_here(&self, any: bool) -> Option<chuck_runtime::resume::Resume> {
        use chuck_runtime::resume;
        if self.saved.elsewhere() {
            return None; // (it is at work, and only looks paused)
        }
        resume::load_of(&self.folder, &self.saved.id)
            // (as an older Chuck kept it)
            .or_else(|| resume::load_of(&self.folder, "").filter(|_| any || matches!(self.saved.entries.last(), Some(Entry::Paused { .. }))))
            .or_else(|| resume::load(&self.folder).filter(|r| any && !self.away.iter().any(|t| t.saved.id == r.thread) && chat::known_by(&r.thread).is_none()))
    }

    /// The conversation the job that was paused last in this folder belongs
    /// to, when nothing was said in this one yet.
    pub(super) fn paused_elsewhere(&self) -> Option<chat::Listed> {
        use chuck_runtime::resume;
        if !self.saved.entries.is_empty() {
            return None;
        }
        let r = resume::load(&self.folder).filter(|r| r.thread != self.saved.id && !self.away.iter().any(|t| t.running.is_some() && t.saved.id == r.thread))?;
        chat::known_by(&r.thread).filter(|l| !l.elsewhere())
    }

    /// Stop the job of the conversation kept in `file`.
    pub(super) fn stop_in(&self, file: &Path) {
        for (f, r, c) in std::iter::once((&self.file, &self.running, &self.auto_cancel)).chain(self.away.iter().map(|t| (&t.file, &t.running, &t.auto_cancel))) {
            if f == file {
                c.set(true);
                if let Some(r) = r {
                    r.stop.store(true, Ordering::SeqCst);
                }
            }
        }
    }
}

/// Do `f` in the conversation `id`, whether it is the open one or not.
/// None: it isn't here any more.
pub(super) fn within<R>(st: &mut State, id: &str, f: impl FnOnce(&mut State) -> R) -> Option<R> {
    if st.saved.id == id {
        return Some(f(st));
    }
    let i = st.away.iter().position(|t| t.saved.id == id)?;
    let mut t = st.away.remove(i);
    st.swap(&mut t);
    st.behind = true;
    let r = f(st);
    st.behind = false;
    st.swap(&mut t);
    st.away.insert(i, t);
    Some(r)
}
