//! chuck-core — the agent OS without I/O: who agents are, what they may do
//! and spend, the kernel that schedules them, the models, and the Genuine Done
//! gate that decides when work is finished.

pub mod donegate;
pub mod escapes;
pub mod evidence;
pub mod kernel;
pub mod lean;
pub mod models;
pub mod tags;
pub mod tex;
pub mod types;

pub use donegate::{DoneGate, Phase, Progress, Scale, Stall, Unmet};
pub use evidence::{Criterion, CriterionId, Evidence, EvidenceKind, Verdict};
pub use models::{Models, MAIN_MODEL, VISION_MODEL};
pub use lean::{leans, Lean};
pub use kernel::{Kernel, ProcInfo, ProcState, Signal, SpawnSpec};
pub use types::{tool_cap, AgentId, Caps, Quota, Role, Spend};
