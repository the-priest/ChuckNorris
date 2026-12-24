//! A daemon's run: woken by its trigger, an agent LOOKS and REPORTS. It
//! reads, searches, and runs commands that only look — each one checked by
//! the daemon's read-only rules and run with the whole system read-only —
//! and changes nothing. Its report goes to the inbox; what it proposes, the
//! user decides. A scheduled job is a job like any other, with nobody there
//! to answer: what needs a yes isn't done, and its report says so.

use crate::agent::Ctx;
use crate::events::Event;
use crate::Runtime;
use crate::{Job, Outcome};
use chuck_core::{Caps, Quota, Role, SpawnSpec};
use chuck_daemon::{Daemon, Inbox};
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

pub struct DaemonRun {
    pub name: String,
    pub brief: String,
    /// Why it was woken (the trigger's words).
    pub why: String,
    /// What the trigger saw (a command's output, the failed units).
    pub detail: String,
    pub folder: PathBuf,
    pub tokens: u64,
    pub minutes: u64,
    pub steps: usize,
    pub stop: Arc<AtomicBool>,
    /// It does its task (else it only looks).
    pub acts: bool,
}

impl DaemonRun {
    /// What `d` is woken to do, with the limits in the settings.
    pub fn of(d: &Daemon, why: &str, s: &chuck_store::Settings) -> DaemonRun {
        let (folder, acts) = (PathBuf::from(d.folder()), d.kind() == "job");
        // (what only looks can look around from home; a job is never done in another folder than its own)
        let folder = if folder.is_dir() || acts && !d.folder().is_empty() { folder } else { std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| "/".into()) };
        DaemonRun { name: d.name().into(), brief: d.brief().into(), why: why.into(), detail: chuck_daemon::detail(d.when(), d.state()),
                    folder, tokens: d.quota(), minutes: s.num("daemon_minutes", 15.0, 1.0, 240.0) as u64,
                    steps: s.num("daemon_steps", 30.0, 3.0, 200.0) as usize, stop: Arc::new(AtomicBool::new(false)),
                    acts }
    }
}

/// File a report. -> its headline, when it's worth telling the user about.
pub fn filed(inbox: &mut Inbox, d: &Daemon, why: &str, r: &DaemonReport) -> Option<String> {
    let quiet = r.status == 0 && chuck_daemon::quiet(&r.report);
    inbox.file(d, why, &r.report, serde_json::json!({"status": r.status, "tokens": r.tokens, "usd": r.usd}), quiet);
    (!quiet).then(|| crate::words::plain(r.report.trim().lines().next().unwrap_or("(no report)").trim_start_matches(['#', ' '])).chars().take(160).collect())
}

/// How a daemon's run ended: 0 a report, 1 stopped or failed.
pub struct DaemonReport {
    pub status: i32,
    pub report: String,
    pub tokens: u64,
    pub usd: f64,
}

impl Runtime {
    /// Wake a daemon: blocks until its report (run it on its own thread).
    pub fn daemon(&self, d: DaemonRun) -> DaemonReport {
        if d.acts && !d.folder.is_dir() {
            return DaemonReport { status: 1, report: format!("Not done: its folder {} isn't there.\nDeleted, renamed, or on a disk that isn't plugged in? \
                Nothing was run or changed. It is tried again at its next time; if the folder has moved, delete this one and schedule it from the new place.", d.folder.display()), tokens: 0, usd: 0.0 };
        }
        if d.acts {
            let mut job = Job::new(format!("{}\n\n(A job the user scheduled; it's due now: {}. Nobody is watching or can answer. Finish it, \
                then say what you did.)", d.brief.trim(), d.why), &d.folder);
            job.stop = d.stop;
            let r = self.run(job);
            let (status, report) = match r.outcome {
                Outcome::Done { summary } => (0, summary),
                Outcome::Answered { text } => (0, text),
                Outcome::Paused { gaps } => (1, format!("not finished; still missing:\n{}", gaps.iter().map(|g| format!("- {g}")).collect::<Vec<_>>().join("\n"))),
                Outcome::Failed { error } => (1, format!("it failed: {error}")),
            };
            return DaemonReport { status, report, tokens: r.tokens, usd: r.usd };
        }
        let ctx = Ctx { kernel: self.kernel.clone(), model: self.model.clone(), cfg: self.cfg.clone(),
                        events: self.events.clone(), stop: d.stop.clone() };
        let model = self.cfg.models.main.clone();
        let quota = Quota { tokens: Some(d.tokens), usd: self.cfg.job_quota.usd, seconds: Some(d.minutes as f64 * 60.0) };
        let id = self.kernel.spawn(SpawnSpec::new(format!("daemon: {}", d.name).chars().take(60).collect::<String>(),
                                                  Role::Daemon).quota(quota).caps(Caps::READ | Caps::EXEC | Caps::NET)
                                       .nice(5).brief(d.brief.chars().take(160).collect::<String>()));
        self.events.emit(Event::AgentStarted { id, role: Role::Daemon, name: format!("daemon: {}", d.name), model: model.clone(),
                                               task: None });
        let root = if d.folder.is_dir() { d.folder.clone() } else {
            std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| "/".into())
        };
        let first = format!("{}\n\n(You were woken because: {}.){}\n\nNow: {}. Your working directory: {}.",
                            d.brief.trim(), d.why,
                            if d.detail.is_empty() { String::new() } else { format!("\n{}", d.detail) },
                            chuck_store::ledger::local_stamp("%A %d %B %Y, %H:%M"), root.display());
        let (status, report) = crate::scout::scout(&ctx, id, &root, chuck_daemon::PROMPT, &first, d.steps, 0);
        let report = if report.trim().is_empty() { "(an empty report)".to_string() } else { report };
        self.kernel.exit(id, status, Some(report.lines().next().unwrap_or("").to_string()));
        self.events.emit(Event::AgentEnded { id, status: if status == 0 { "reported".into() } else { "stopped".into() } });
        let (tokens, usd) = self.kernel.info(id).map(|p| (p.tokens, p.usd)).unwrap_or_default();
        DaemonReport { status, report, tokens, usd }
    }
}
