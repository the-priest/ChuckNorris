//! A daemon's run: woken by its trigger, an agent LOOKS and REPORTS. It
//! reads, searches, and runs commands that only look — each one checked by
//! the daemon's read-only rules and run with the whole system read-only —
//! and changes nothing. Its report goes to the inbox; what it proposes, the
//! user decides.

use crate::agent::Ctx;
use crate::events::Event;
use crate::Runtime;
use chuck_core::{Caps, Quota, Role, SpawnSpec};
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
        let (status, report) = crate::scout::scout(&ctx, id, &root, chuck_daemon::PROMPT, &first, d.steps);
        let report = if report.trim().is_empty() { "(an empty report)".to_string() } else { report };
        self.kernel.exit(id, status, Some(report.lines().next().unwrap_or("").to_string()));
        self.events.emit(Event::AgentEnded { id, status: if status == 0 { "reported".into() } else { "stopped".into() } });
        let (tokens, usd) = self.kernel.info(id).map(|p| (p.tokens, p.usd)).unwrap_or_default();
        DaemonReport { status, report, tokens, usd }
    }
}
