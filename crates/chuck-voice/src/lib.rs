//! Chuck's voice: replies read aloud (Kokoro, else Piper, else espeak-ng)
//! and talking to Chuck (a model for your language, on this machine); and what is said in a
//! recording, written down ([`hear`]). The engines are the ones `chuck voice
//! install` sets up (those for recordings come when first needed); nothing
//! leaves the machine.

mod cited;
pub mod echo;
pub mod clean;
pub mod hear;
pub mod install;
pub mod listen;
mod other;
pub mod record;
pub mod script;
pub mod speak;
mod tables;
pub mod tongue;
pub mod veteran;
pub mod voices;

pub use listen::{Ear, Ears, Heard};
pub use speak::{Prefs, Voice};
