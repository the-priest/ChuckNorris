//! Chuck's voice: replies read aloud (Kokoro, else Piper, else espeak-ng)
//! and talking to Chuck (Moonshine, on this machine); and what is said in a
//! recording, written down ([`hear`]). The engines are the ones `chuck voice
//! install` sets up (those for recordings come when first needed); nothing
//! leaves the machine.

pub mod clean;
pub mod hear;
pub mod install;
pub mod listen;
mod other;
pub mod speak;
pub mod tongue;
pub mod voices;

pub use listen::{Ears, Heard};
pub use speak::{Prefs, Voice};
