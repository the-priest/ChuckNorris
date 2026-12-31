//! What the runtime tells the outside world (the window, `chuck run`, logs).

use chuck_core::{AgentId, Role};
use std::sync::mpsc::Sender;

#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    /// Through every gate.
    Done { summary: String },
    /// A plain answer to a question: nothing was changed, nothing claimed done.
    Answered { text: String },
    /// Out of budget, stopped, or out of steps: what is still missing.
    Paused { gaps: Vec<String> },
    Failed { error: String },
}

/// One way to go that the Lead offers the user.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub label: String,
    /// Why one would pick it, in a line.
    pub why: String,
    /// The Lead's own pick: what it does when nobody answers.
    pub recommended: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    AgentStarted { id: AgentId, role: Role, name: String, model: String, task: Option<String> },
    /// A file being written, as the model writes it: its path, the lines so
    /// far, the newest of them; `done` once the reply is complete.
    Writing { id: AgentId, path: String, lines: usize, tail: String, done: bool },
    /// The words of a reply as the model writes them: all of them so far.
    /// (`Said` brings the whole, once the reply is in. None at all: what
    /// was written doesn't count, it goes away.)
    Typing { id: AgentId, text: String },
    /// The words it means to close the job with, as it writes them: not shown (it isn't done before the checks say so), but
    /// a voice can get ready for them.
    /// (`whole`: that is all of it)
    Closing { id: AgentId, text: String, whole: bool },
    /// What it thinks, as it thinks it: for how long by now, and the newest of it. `done`: it is over, and `text` is as
    /// much of it as is worth reading again.
    Thinking { id: AgentId, secs: u64, text: String, done: bool },
    /// The prose of a reply (tool blocks removed).
    Said { id: AgentId, text: String },
    Action { id: AgentId, tool: String, arg: String, ok: bool, summary: String },
    Output { id: AgentId, chunk: String },
    Gate { id: AgentId, task: Option<String>, phase: String, unmet: Vec<String> },
    /// The job's criteria as they stand: (id, text, verify, evidence labels).
    Board { criteria: Vec<(String, String, Option<String>, Vec<String>)> },
    /// Something the user should know: it went wrong, or waits.
    Notice { id: AgentId, text: String },
    /// What it turns to now, in the ordinary course of things ("checking the
    /// answer…"). What it was writing before is dropped: it isn't said.
    Step { id: AgentId, text: String },
    /// A question for the user, and the ways to go the Lead offers (none:
    /// an open question).
    Ask { id: AgentId, question: String, options: Vec<Choice> },
    /// Something waits for the user's yes. `outside`: the places outside the
    /// project it reaches. `critical`: nothing brings back what it can
    /// destroy — only a typed `yes`. `always`: what `always` would allow for
    /// the rest of the job ("": not offered).
    Confirm { id: AgentId, command: String, why: String, outside: Vec<String>, critical: bool, always: String },
    /// A password is needed (sudo's): typed hidden, answered like a question,
    /// never shown, logged or sent to the model.
    /// (`key`: the name of the key or token it is, else a password for sudo.)
    Secret { id: AgentId, prompt: String, key: Option<String> },
    /// What the next Action of this agent changed in a file, as a diff.
    Changed { id: AgentId, diff: String },
    /// The job works in this project from now on.
    Folder { path: std::path::PathBuf },
    /// The steps the agent means to take, and which are done.
    Plan { steps: Vec<(String, bool)> },
    /// A device's health check.
    Health { report: chuck_device::health::Report },
    /// One model call's bill: all tokens, the prompt part of them, and how
    /// much of the prompt the API's cache served (billed at a fraction).
    Usage { id: AgentId, tokens: u64, usd: f64, prompt: u64, cached: u64 },
    AgentEnded { id: AgentId, status: String },
    /// Something got in an agent's way (debug: see `chuck_store::snags`).
    Snag { id: AgentId, who: String, kind: String, text: String },
    /// A command started (it ends with an Action for the same agent).
    Running { id: AgentId, tool: String, cmd: String },
    /// A reminder ("remind"), a daemon ("report") or a scheduled job ("job") to keep —
    /// already checked, for whoever holds the daemons to add. `waits`: it needs the
    /// user's yes and nobody was there, so it is kept paused.
    Schedule { kind: String, when: serde_json::Value, what: String, waits: bool },
    /// The lead looked at a page in the browser.
    Browsed { id: AgentId, url: String, title: String, size: (u32, u32), ms: u64, engine: String, errors: Vec<String>,
              failed: Vec<String>, warnings: Vec<String>, steps: Vec<String>, refused: Vec<String>,
              /// The screenshot, saved.
              shot: Option<std::path::PathBuf>,
              /// What the vision model saw in it.
              look: Option<String> },
    /// Pictures found for the user (downloaded and checked).
    Gallery { query: String, items: Vec<Picture> },
    /// Videos found for the user.
    Videos { query: String, items: Vec<Video> },
    Finished(Outcome),
}

/// A picture on disk, and where it came from.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub path: std::path::PathBuf,
    pub src: String,
    pub page: String,
    pub title: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Video {
    pub title: String,
    pub url: String,
    /// Its poster, downloaded.
    pub thumb: Option<std::path::PathBuf>,
    pub length: Option<String>,
}

#[derive(Clone)]
pub struct Events(pub Option<Sender<Event>>);

impl Events {
    /// The goals, as they stand now.
    pub fn goals(&self, id: AgentId, g: &chuck_core::DoneGate) {
        self.emit(Event::Gate { id, task: None, phase: g.phase.label().into(), unmet: g.check().iter().map(chuck_core::Unmet::describe).collect() });
        self.emit(Event::Board { criteria: g.board().into_iter().map(|(c, ev)| (c.id.to_string(), c.text, c.verify, ev)).collect() });
    }
    pub fn none() -> Events {
        Events(None)
    }
    pub fn emit(&self, e: Event) {
        if let Some(tx) = &self.0 {
            let _ = tx.send(e);
        }
    }
}
