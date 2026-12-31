//! chuck-runtime — one request becomes a job: the Lead (a kernel process,
//! one model) answers it or does it, on the computer or in a project, and
//! finishes only when the work is done and checked.

use chuck_win::names::Real;
pub mod doctor;
pub mod update;
pub mod account;
pub mod agent;
pub mod browse;
pub mod command;
pub mod daemon;
pub mod events;
pub mod front;
pub mod order;
pub mod exec;
pub mod extras;
pub mod facts;
pub mod guard;
pub mod guess;
pub mod hands;
mod hear;
mod say;
mod hints;
pub mod lead;
pub mod loops;
pub mod musing;
pub mod mail;
mod make;
pub mod apps;
pub mod backup;
pub mod bench;
pub mod papers;
pub mod plan;
pub mod moving;
mod proof;
pub mod programs;
pub mod prompts;
pub mod resume;
mod root;
pub mod schemas;
pub mod scout;
mod takes;
mod second;
mod given;
mod unread;
pub mod used;
pub(crate) mod trial;
pub mod skills;
mod few;
mod waits;
pub mod words;

/// Write a snag down and tell whoever watches (the panel's DEBUG section).
pub fn snag(events: &events::Events, id: chuck_core::AgentId, who: &str, kind: &str, text: &str) {
    let text = chuck_core::evidence::clip(text.trim(), 400);
    chuck_store::snags::record(who, kind, &text);
    events.emit(events::Event::Snag { id, who: who.to_string(), kind: kind.to_string(), text });
}
pub mod setup;

pub use agent::{Ctx, Halt};
pub use events::{Choice, Event, Events, Outcome, Picture, Video};

use chuck_core::{AgentId, DoneGate, Kernel, Models, Quota, Role, SpawnSpec};
use chuck_model::{ChatModel, Reasoning};
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Receiver;
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone)]
pub struct RuntimeConfig {
    pub models: Models,
    pub reasoning: Reasoning,
    /// How long the Lead waits for an answer to its question before going on.
    pub ask_wait: Duration,
    /// Offer agents their tools as functions the API parses (see `schemas`);
    /// off, they write every call as a fenced block.
    pub native_tools: bool,
    /// Debug mode: the agents are asked to note whatever slows them down,
    /// limits them or goes wrong (```snag```), for it to be fixed.
    pub debug: bool,
    /// A reply's ceiling (not its size: only what's written is billed). A
    /// reply cut short is continued.
    pub max_tokens: u32,
    pub lead_steps: usize,
    pub cmd_timeout: Duration,
    /// How long an agent waits out an API or network outage (retrying with
    /// backoff) before the job pauses.
    pub outage_wait: Duration,
    /// A conversation is trimmed past this many characters.
    pub context_chars: usize,
    /// The whole job.
    pub job_quota: Quota,
    /// The project folder's access (settings `folder_access`): the Lead's
    /// commands follow it.
    pub access: chuck_sandbox::Access,
    /// Use bubblewrap (where it works).
    pub bwrap: bool,
    /// Where a job keeps its scratch files (the folder's starting snapshot).
    pub store: PathBuf,
    /// Where what is kept for good is: the conversations, and the browser Chuck
    /// is signed in with (which no jailed command sees).
    pub data: PathBuf,
    /// Model calls in flight at once.
    pub slots: usize,
    /// The evidence ledger every command is recorded in (the window's).
    pub audit: Option<Arc<chuck_store::Ledger>>,
    /// The day/month spend every model call is booked in, and its limits
    /// (0 = none): over a limit, no agent gets another call.
    pub spend: Option<Arc<chuck_store::Spend>>,
    pub day_limit: f64,
    pub month_limit: f64,
    /// Read the day/month limits from the settings before every model call
    /// (the window's and `chuck`'s jobs), not once when the job starts.
    pub live_limits: bool,
    /// Where the folder's checkpoints go (the window's store): the lead
    /// snapshots before every step that acts. None: no checkpoints.
    pub checkpoints: Option<PathBuf>,
    /// Web search and page reads for every agent (None: no web this run).
    pub web: Option<Arc<chuck_web::Web>>,
    /// Results per search.
    pub sources: usize,
    /// MCP servers (the app's, running for as long as it does).
    pub mcp: Option<Arc<chuck_mcp::Manager>>,
    /// Language servers for def/refs/rename (the lead's folder only).
    pub lsp: Option<Arc<chuck_code::Manager>>,
    /// Long-term memory: recalled into the lead's and Chat's prompts, kept
    /// with ```remember``` / ```forget```.
    pub memory: Option<Arc<chuck_store::memory::Memory>>,
    /// The lead's ```browse``` drives this browser ("auto", "brave",
    /// "chromium", "chrome" or a path; None: no browse this run).
    pub browser: Option<String>,
    /// Where a paused job is kept so it can carry on later (None: not kept).
    pub resume_dir: Option<PathBuf>,
    /// Stuck, or given up in words, a job starts over from what is known
    /// with another approach, instead of pausing.
    pub persist: bool,
    /// Another AI, to go on with when the first can't answer and to ask when it is stuck.
    pub second: Option<Arc<backup::Second>>,
    /// The model that draws (None: the best the account lists).
    pub image_model: Option<String>,
    /// With thinking off otherwise: think a job through at its start when it
    /// is one that gains from it (see `lead::worth_a_thought`).
    pub think_to_plan: bool,
    /// Think before every step, not only the first and after a failure. (Always the same depth: a service that
    /// remembers the conversation forgets it when that changes.)
    pub think_each_step: bool,
    /// Tokens of thinking for a turn after something went wrong, even with
    /// thinking off otherwise (0: none).
    pub think_when_stuck: u32,
    /// Hold what an answer says against what was seen before the user gets
    /// it (see [`facts`]).
    pub check_facts: bool,
    /// What was made has to have been used before it is called done, and the goals are looked at as the work goes on
    /// (see [`used`]).
    pub prove: bool,
    /// Changes that didn't help make the next one wait for its cause (see
    /// [`guess`]).
    pub find_cause: bool,
    /// Chuck talks, and thinks about politics, as a conservative does (see [`prompts::CONSERVATIVE`]).
    pub conservative: bool,
    /// The how-to a job is plainly about is put before it without its asking (see [`skills`]).
    pub skills_auto: bool,
    /// What the user says is read piece by piece before anything is done, where it calls for that (see [`order`]).
    pub read_orders: bool,
    /// A command that has run for that long is thought about: is it still worth waiting for? (None: it has all its time.)
    pub look_after: Option<Duration>,
    /// Where new packages are asked about (None: PyPI, npm, crates.io and RubyGems themselves; see [`guard`]).
    pub registry: Option<String>,
}

pub fn default_store() -> PathBuf {
    let cache = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir);
    cache.join("chuck").join("work")
}

/// What Chuck keeps is its user's alone: conversations, copies of projects to
/// go back to, what commands printed. Closed to everyone else on the computer,
/// also where an earlier Chuck left it open.
pub fn keep_private() {
    #[cfg(windows)]
    use chuck_win::fs::PermissionsExt;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    let cache = default_store();
    for d in [Some(chuck_store::ledger::data_dir()), cache.parent().map(PathBuf::from)].into_iter().flatten() {
        if std::fs::create_dir_all(&d).is_ok() {
            let _ = std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o700));
        }
    }
}

impl Default for RuntimeConfig {
    fn default() -> RuntimeConfig {
        RuntimeConfig {
            models: Models::default(),
            // DeepSeek's Flash models think by default, and in a tool loop that is where a job's time goes
            // (and, at worst, a whole budget thought through with nothing said): off unless asked for
            reasoning: Reasoning { budget: 0 },
            ask_wait: crate::lead::ASK_WAIT,
            // calls written as fenced blocks: a file goes out as itself, not JSON-escaped (fewer tokens),
            // and a reply cut mid-file continues as text. Function calls stay an option (Settings)
            native_tools: false,
            debug: false,
            // a reply's ceiling, not its size (only what's written is billed). What is longer goes on over several (see `agent`)
            max_tokens: 32768,
            // no real cap: work ends when it's done, out of budget or stuck — never on a step count
            lead_steps: 1_000_000,
            // long builds and test suites take time; Stop ends any command at once
            cmd_timeout: Duration::from_secs(1800),
            outage_wait: Duration::from_secs(6 * 3600),
            context_chars: 360_000,
            // money is the job's limit (the user sets it)
            job_quota: Quota { tokens: None, usd: Some(2.0), seconds: None },
            access: chuck_sandbox::Access::Full,
            bwrap: chuck_sandbox::bwrap().is_some(),
            store: default_store(),
            data: chuck_store::ledger::data_dir(),
            slots: 16, // the Lead, its helpers, the eyes, a daemon
            audit: None,
            spend: None,
            day_limit: 0.0,
            month_limit: 0.0,
            live_limits: false,
            checkpoints: None,
            web: None,
            sources: 6,
            mcp: None,
            lsp: None,
            memory: None,
            browser: None,
            resume_dir: None,
            persist: false,
            second: None,
            image_model: None,
            think_to_plan: false,
            think_each_step: false,
            think_when_stuck: 0,
            check_facts: false,
            prove: false,
            find_cause: false,
            conservative: false,
            skills_auto: false,
            read_orders: false,
            look_after: None,
            registry: None,
        }
    }
}

/// One request from the user.
pub struct Job {
    pub ask: String,
    pub folder: PathBuf,
    /// The conversation it is part of: a paused job is kept for that one
    /// (empty: the folder's own).
    pub thread: String,
    /// Earlier turns of this chat, (role, text), oldest first.
    pub history: Vec<(String, String)>,
    /// Answers to the Lead's ```ask``` (None: nobody is there to answer).
    pub answers: Option<Receiver<String>>,
    /// What the user types while Chuck works: the Lead reads it before its
    /// next step.
    pub steer: Option<Receiver<String>>,
    pub stop: Arc<AtomicBool>,
    /// Carry on a paused job (`ask` is then what the user adds, if anything).
    pub resume: Option<resume::Resume>,
    /// Screenshots the user pasted with the request (PNG files): the vision
    /// model describes each before the work starts.
    pub images: Vec<PathBuf>,
    /// It was said out loud, and the answer is read out loud: a talk.
    pub spoken: bool,
    /// Only say how it would be done, and change nothing ([`plan`]).
    pub planning: bool,
    /// Where the programs it leaves running are kept ([`programs::Programs::kept`]:
    /// past this job).
    pub programs: programs::Programs,
}

/// What goes with words that were said out loud.
const SPOKEN: &str = "(Said out loud: a word that doesn't fit was misheard, so take what they most likely meant. Your answer is read out to them, all of it, \
    from the first word to the last, and they may not be looking at the screen. So answer the way a person talks on the phone: what came of it first, then the rest \
    of what they need to know, in whole, plain sentences of different lengths; as short as the question allows, and as long as it needs. No headings, lists, \
    tables, lines across, links, footnotes or sources, unless they ask for them. Only what has to be copied letter by letter, a command or some code, goes into a \
    block of code: that is shown, not read out, so say what it does. \
    With something to do, you are on the phone while you do it: say in one short sentence what you will do when it begins (\"It's a five letter word, I'll begin with crane.\"), in the same \
    reply as the calls that do it. They hear that one. After it you work in silence: nothing you write on the way is read out to them, and they ask when they want to know how it goes. \
    So your answer at the end has everything in it that they should know, also what you found on the way. \
    What they say while you work is answered for you, and comes to you with what they were told: take it into the work, exactly as they said it, and don't answer it a second time.)";

impl Job {
    pub fn new(ask: impl Into<String>, folder: impl AsRef<Path>) -> Job {
        Job { ask: ask.into(), folder: folder.as_ref().to_path_buf(), thread: String::new(), history: Vec::new(), answers: None, steer: None,
              stop: Arc::new(AtomicBool::new(false)), resume: None, images: Vec::new(), spoken: false, planning: false, programs: Default::default() }
    }
}

#[derive(Clone, Debug)]
pub struct JobReport {
    pub outcome: Outcome,
    /// The job's gate: criteria, evidence, verdicts (what the UI shows).
    pub gate: DoneGate,
    pub lead: AgentId,
    /// Where it worked: the folder it was given, or the project it opened.
    pub folder: PathBuf,
    pub tokens: u64,
    pub usd: f64,
    /// The checkpoint taken before the job touched anything: `rewind` to it
    /// undoes the whole job.
    pub checkpoint: Option<String>,
    /// A paused job's state: run it again with `Job::resume` to carry on.
    pub resume: Option<resume::Resume>,
    /// What the user said to it that came too late to be read (a paused job keeps it instead).
    pub unheard: Option<String>,
}

pub struct Runtime {
    pub kernel: Arc<Kernel>,
    pub model: Arc<dyn ChatModel>,
    pub cfg: RuntimeConfig,
    pub events: Events,
}

/// The chat before this request as real turns (true: the user's), newest
/// kept within a budget, each clipped; consecutive turns of one side are
/// joined so the roles alternate, starting with the user and ending with
/// Chuck, so the request is the next user turn.
pub(crate) fn turns(history: &[(String, String)]) -> Vec<(bool, String)> {
    let mut kept: Vec<(bool, String)> = Vec::new();
    let mut size = 0;
    for (role, text) in history.iter().rev() {
        let text = text.trim();
        if text.is_empty() {
            continue;
        }
        let text = chuck_core::evidence::clip(text, 3000);
        if size + text.len() > 24_000 {
            break;
        }
        size += text.len();
        kept.push((matches!(role.as_str(), "user" | "you"), text));
    }
    kept.reverse();
    let mut out: Vec<(bool, String)> = Vec::new();
    for (user, text) in kept {
        match out.last_mut() {
            Some((u, t)) if *u == user => {
                t.push_str("\n\n");
                t.push_str(&text);
            }
            _ => out.push((user, text)),
        }
    }
    while out.first().is_some_and(|(u, _)| !u) {
        out.remove(0);
    }
    if out.last().is_some_and(|(u, _)| *u) {
        // the user spoke and got no answer (stopped, or it failed)
        out.push((false, "(no answer: that turn was stopped before Chuck replied)".into()));
    }
    out
}

pub(crate) fn running(pid: u32) -> bool {
    #[cfg(windows)]
    return chuck_win::running::alive(pid);
    #[cfg(unix)]
    Path::new(&format!("/proc/{pid}")).exists()
}

/// Scratch left behind by a job whose process is gone (a crash, a power
/// cut): nothing will ever use it, so it only takes space.
fn sweep_stale(store: &Path) {
    let Ok(rd) = std::fs::read_dir(store) else { return };
    let me = std::process::id();
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let Some(pid) = name.strip_prefix("job-").and_then(|r| r.split('-').next()).and_then(|p| p.parse::<u32>().ok())
        else { continue };
        if pid != me && !running(pid) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// Language servers run as the folder's commands do (some run project code).
pub(crate) fn wrap_lsp(cfg: &RuntimeConfig, folder: &Path) {
    use chuck_sandbox::{Access, Jail};
    let Some(lsp) = &cfg.lsp else { return };
    let wrap: Option<chuck_code::lsp::Wrap> = match cfg.access {
        Access::Full | Access::NoLimits => None,
        Access::Guarded if !cfg.bwrap => None,
        Access::Guarded => Some(Jail::new(folder).guarded().wrap()),
        _ if !cfg.bwrap => Some(Arc::new(|_| None)),
        Access::SandboxNet => Some(Jail::new(folder).wrap()),
        Access::Sandbox => Some(Jail::new(folder).offline().wrap()),
        Access::ReadOnly => Some(Jail::new(folder).read_only().offline().wrap()),
    };
    lsp.set_wrap(&format!("{}\0{}", folder.display(), cfg.access.label()), wrap);
}

impl Runtime {
    pub fn new(model: Arc<dyn ChatModel>, cfg: RuntimeConfig, events: Events) -> Runtime {
        let kernel = Arc::new(Kernel::new(cfg.slots));
        chuck_tools::fs::also_reads(mail::in_file);
        Runtime { kernel, model, cfg, events }
    }

    /// Run one job to its end: done, answered, paused (with what's missing)
    /// or failed. Blocks; call it from its own thread in a UI.
    pub fn run(&self, job: Job) -> JobReport {
        let folder = match job.folder.real() {
            Ok(f) if f.is_dir() => f,
            _ => {
                let outcome = Outcome::Failed { error: format!("no such folder: {}", job.folder.display()) };
                self.events.emit(Event::Finished(outcome.clone()));
                return JobReport { outcome, gate: DoneGate::new(job.ask, chuck_core::Scale::Small), lead: AgentId(0),
                                   folder: job.folder, tokens: 0, usd: 0.0, checkpoint: None, resume: None, unheard: None };
            }
        };
        sweep_stale(&self.cfg.store);
        // (a plan that was cut off is still only a plan when it goes on)
        let planning = job.planning || job.resume.as_ref().is_some_and(|r| r.planning);
        let cfg = if planning { RuntimeConfig { access: chuck_sandbox::Access::ReadOnly, ..self.cfg.clone() } } else { self.cfg.clone() };
        if !chuck_sandbox::whole_computer(&folder) {
            wrap_lsp(&cfg, &folder);
        }
        let ctx = Ctx { kernel: self.kernel.clone(), model: self.model.clone(), cfg,
                        events: self.events.clone(), stop: job.stop.clone() };
        let lead = self.kernel.spawn(SpawnSpec::new("lead", Role::Lead).quota(self.cfg.job_quota)
            .brief(chuck_core::evidence::clip(&job.ask, 160)));
        self.events.emit(Event::AgentStarted { id: lead, role: Role::Lead, name: "lead".into(),
                                               model: self.cfg.models.main.clone(), task: None });
        // a job carried on in another conversation is that one's from now on
        let mut job = job;
        match &mut job.resume {
            Some(r) if job.thread.is_empty() => job.thread = r.thread.clone(),
            Some(r) if r.thread != job.thread => {
                let old = std::mem::replace(&mut r.thread, job.thread.clone());
                if let Some(d) = &self.cfg.resume_dir {
                    resume::save_in(d, r);
                    resume::clear_in(d, &folder, &old);
                }
            }
            _ => {}
        }
        let resumed = job.resume.clone();
        // carrying on: the user's words are only what they add now (and what they pasted)
        let pasted = if job.images.is_empty() { String::new() } else { browse::pasted(&ctx, lead, &job.images) };
        let first = format!("{}\n\n{pasted}", job.ask).trim_end().to_string();
        let first = if job.spoken { format!("{first}\n\n{SPOKEN}") } else { first };
        let first = if job.planning { format!("{first}\n\n{}", plan::NOTE) } else { first };
        let history = if resumed.is_some() { Vec::new() } else { turns(&job.history) };
        // (what it hears when it starts over is that it is only a plan, too)
        let ask = resumed.as_ref().map_or_else(|| if planning { format!("{}\n\n{}", job.ask, plan::NOTE) } else { job.ask.clone() }, |r| r.ask.clone());
        let mut run = lead::LeadRun::new(&ctx, lead, &folder, &ask, job.answers);
        run.steer = job.steer;
        run.planning = planning;
        run.on_the_phone = job.spoken;
        run.thread = job.thread;
        run.programs = job.programs;
        run.resume = job.resume;
        run.first = first.clone();
        // (starting over, it is told these again)
        run.words.extend(resumed.iter().flat_map(|r| r.said.iter().cloned().chain(Some(job.ask.clone()))).chain(Some(pasted)).filter(|w| !w.trim().is_empty()));
        run.before = resumed.as_ref().map_or((0.0, 0), |r| (r.spent_usd, r.runs + 1));
        let outcome = run.run(&first, &history);
        run.tried_enough();
        run.keep_known();
        let status = match &outcome {
            Outcome::Done { .. } | Outcome::Answered { .. } => 0,
            _ => 1,
        };
        let label = match &outcome {
            Outcome::Done { .. } => "done",
            Outcome::Answered { .. } => "answered",
            Outcome::Paused { .. } => "INCOMPLETE",
            Outcome::Failed { .. } => "failed",
        };
        self.kernel.exit(lead, status, Some(label.into()));
        self.events.emit(Event::AgentEnded { id: lead, status: label.into() });
        let (tokens, usd) = self.kernel.info(lead).map(|p| (p.tokens, p.usd)).unwrap_or_default();
        let gate = run.gate.lock().unwrap().clone();
        let checkpoint = run.to_go_back_to();
        let mut unheard = run.unheard();
        // a paused job can carry on later, even after Chuck was closed; a finished one is done with
        let resume = match &outcome {
            Outcome::Paused { gaps } if run.worth_keeping() => {
                let why = run.paused_why.clone().unwrap_or_else(|| gaps.first().cloned().unwrap_or_default());
                let mut r = run.state(&why, gaps, usd);
                if let Some(said) = unheard.take() {
                    r.hears(&lead::spoken(&said));
                }
                if let Some(d) = &self.cfg.resume_dir {
                    resume::save_in(d, &r);
                }
                Some(r)
            }
            Outcome::Done { .. } => {
                if let Some(d) = &self.cfg.resume_dir {
                    resume::clear_in(d, &folder, &run.thread);
                }
                None
            }
            // what this job kept along the way isn't needed; an earlier paused job stays as it was, unless this was it
            Outcome::Answered { .. } if run.saved || resumed.is_some() => {
                if let Some(d) = &self.cfg.resume_dir {
                    resume::clear_in(d, &folder, &run.thread);
                }
                None
            }
            _ => None,
        };
        // (it was in a conversation that nobody goes on with, and the AI never got it: stopped at once, say. What it did get is told
        // it with the next thing they ask)
        if resume.is_none() && !run.unsent.is_empty() {
            unheard = Some(std::mem::take(&mut run.unsent).into_iter().chain(unheard).collect::<Vec<_>>().join("\n\n"));
        }
        self.events.emit(Event::Finished(outcome.clone()));
        run.tidy();
        JobReport { outcome, gate, lead, folder: run.root.clone(), tokens, usd, checkpoint, resume, unheard }
    }
}
