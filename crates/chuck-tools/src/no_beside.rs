//! Windows has no terminal beside a command's input and output, and no `sudo` that would ask there: what needs an administrator
//! asks in a window of Windows' own. (On Linux this is `beside.rs`.)

pub(crate) struct Beside;

impl Beside {
    pub(crate) fn new() -> Option<Beside> {
        None
    }

    pub(crate) fn watch(&mut self, _: i32, _: Option<String>) {}

    pub(crate) fn stop(&self, _: i32) {}

    pub(crate) fn unanswered(&self) -> Option<String> {
        None
    }
}
