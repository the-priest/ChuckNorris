//! Windows gives a program no screen of its own that nobody sees: it is tried out in its own window, on the user's desktop.
//! (On Linux this is `stage.rs`.)

use super::Desk;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub struct Stage {
    pub display: String,
    pub ticket: PathBuf,
    pub size: (u32, u32),
    pub seen: bool,
    pub fast: bool,
    pub desk: Mutex<Desk>,
    pub beat: Option<Beat>,
}

/// How often it is drawn: Windows doesn't tell.
pub struct Beat;

impl Beat {
    pub fn since(&self, _: std::time::Instant) -> super::Pace {
        super::Pace::default()
    }

    pub fn count(&self, _: std::time::Instant) -> usize {
        0
    }
}

pub fn possible() -> Result<(), String> {
    Err("Windows gives a program no screen of its own: it is tried out on the user's desktop".into())
}

impl Stage {
    pub fn open(_: &Path, _: (u32, u32), _: bool) -> Result<Stage, String> {
        possible().and(Err(String::new()))
    }

    pub fn env(&self) -> Vec<(String, String)> {
        Vec::new()
    }

    pub fn up(&self) -> bool {
        false
    }

    pub fn close(&self) {}
}
