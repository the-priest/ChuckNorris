//! chuck-tools — what agents do on the machine: read their blocks, change
//! files safely, run commands, and keep the folder as a job found it.

#[cfg(unix)]
mod beside;
#[cfg(windows)]
#[path = "no_beside.rs"]
mod beside;
pub mod blocks;
pub mod columns;
pub mod kinds;
mod foreign;
pub mod letters;
pub mod markers;
pub mod named;
pub mod native;
pub mod snapshot;
pub mod fs;
pub mod patch;
pub mod packages;
pub mod path;
pub mod run;
pub mod search;
pub mod sql;
pub mod torn;
pub mod vt;
pub use chuck_office::scratch;

pub use markers::{defang, refang};
pub use foreign::{from_first_call, strange, without_thoughts, words_so_far, Strange};
pub use native::{bare_command, normalize_calls};
pub use blocks::{close_up, for_the_user, written_from, with_password, written_like, clean_head, edit_pairs, file_blocks, prose, native_tool_markup, tool_blocks, unclosed, unknown_calls, without_made_up_turns, FileBlock, ToolBlock};
pub use snapshot::{changes_between, diff_between, ChangeKind, Snapshot};
pub use fs::{append_file, read_keep, delete_file, edit_file, edit_office, edit_pdf, read_page, safe, unified, write_file, Change, FsError};
pub use run::{bash, end_all_of, helper, call_myself, close, open, end_leftovers, kill_all, kill_env, kill_session, pids_with_env, readable, running, session, session_pids, tag, RunOpts, RunResult, Service, Wrap,
    SESSION_VAR};
pub use search::{fingerprint, glob, glob_in, glob_spec, grep, grep_in, grep_ask, grep_over, listing};
