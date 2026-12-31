//! What Windows does another way than Linux. Everywhere else there is nothing in it but `names`, which changes nothing there.
//!
//! `fs`, `ffi` and `process` have the names of `std::os::unix`, for what Windows can do as well. What it can't do in the
//! same way (who owns a file, whether two names are one file) isn't there on purpose: whoever needs it has to say how.
pub mod names;
#[cfg(windows)]
pub mod audio;
#[cfg(windows)]
pub mod clock;
#[cfg(windows)]
pub mod desk;
#[cfg(windows)]
pub mod ffi;
#[cfg(windows)]
pub mod fs;
#[cfg(windows)]
pub mod process;
#[cfg(windows)]
pub mod pty;
#[cfg(windows)]
pub mod read;
#[cfg(windows)]
pub mod running;
#[cfg(windows)]
pub mod term;
#[cfg(windows)]
mod system;
#[cfg(windows)]
pub use system::*;
