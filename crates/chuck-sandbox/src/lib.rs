//! chuck-sandbox — what keeps agents from hurting the machine: the
//! destructive-command classifier, what a command is about (the folder or the
//! computer), and bubblewrap jails.

pub mod jail;
pub mod outside;
pub mod safety;
pub mod system;

pub use jail::{bwrap, git_disarm, holds_secret, jail_here, NoJail, now_secs, secret_path, Access, Jail};
pub use outside::{free_to_reach, mount_point, outside_paths, resolve, jewels_named, secrets_named, without_data_heredocs};
pub use safety::{add_noconfirm, careful, classify_code, classify_command, critical_why, enforce_syu, goes_down, made_again, only_off_the_web, prepare, Level};
pub use system::{about_the_computer, keeps_settings, root_word, whole_computer};
