//! Programs that are started, and how they end.

use std::process::{Command, ExitStatus};
use windows_sys::Win32::System::Threading;

pub trait ExitStatusExt {
    fn signal(&self) -> Option<i32>;
}

impl ExitStatusExt for ExitStatus {
    /// (Nothing is ended by a signal here: one that crashed has a number that says why, from 0xC0000000 on.)
    fn signal(&self) -> Option<i32> {
        None
    }
}

pub trait CommandExt {
    /// With no window of its own: every program for the terminal would open one, if who starts it has none.
    fn unseen(&mut self) -> &mut Command;
    /// As that, and it goes on when this program ends (see `running::session`).
    fn to_stay(&mut self) -> &mut Command;
    /// As the first, and Ctrl+C in ours isn't one in its.
    fn on_its_own(&mut self) -> &mut Command;
}

impl CommandExt for Command {
    fn unseen(&mut self) -> &mut Command {
        std::os::windows::process::CommandExt::creation_flags(self, Threading::CREATE_NO_WINDOW)
    }

    fn to_stay(&mut self) -> &mut Command {
        std::os::windows::process::CommandExt::creation_flags(self, Threading::CREATE_NO_WINDOW | Threading::CREATE_BREAKAWAY_FROM_JOB)
    }

    fn on_its_own(&mut self) -> &mut Command {
        std::os::windows::process::CommandExt::creation_flags(self, Threading::CREATE_NO_WINDOW | Threading::CREATE_NEW_PROCESS_GROUP)
    }
}
