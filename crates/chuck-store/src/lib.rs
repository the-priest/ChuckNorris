//! chuck-store — what Chuck keeps on disk, in the window's own files:
//! settings, the evidence ledger, the day/month spend, and checkpoints.

pub mod budget;
pub mod chats;
pub mod checkpoint;
pub mod crashlog;
pub mod kept;
pub mod ledger;
pub mod memory;
pub mod settings;
pub mod snags;
pub mod whole;

pub use budget::{Over, Spend};
pub use checkpoint::{CheckpointError, Point, Shadow};
pub use ledger::{redact, Ledger, Verified};
pub use settings::{config_dir, write_private, Settings, SettingsError};
pub use whole::{hold, read_json, write_whole};

/// Wait for a lock on `f` that every Chuck on this computer respects, at
/// most `most`. -> got it. It is let go when the file is closed.
pub fn wait_lock(f: &std::fs::File, most: std::time::Duration) -> bool {
    #[cfg(unix)]
    use std::os::fd::AsRawFd;
    let t0 = std::time::Instant::now();
    loop {
        #[cfg(windows)]
        let got = chuck_win::fs::hold(f);
        // SAFETY: a file that is open
        #[cfg(unix)]
        let got = unsafe { libc::flock(f.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0;
        if got {
            return true;
        }
        if t0.elapsed() > most {
            return false;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
