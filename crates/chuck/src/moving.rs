//! `chuck export` and `chuck import`: Chuck as you made it, in one file, from one computer to another.

use crate::look;
use crate::tty::{self, fail};
use chuck_runtime::moving::{self, Inside, No, Places};
use std::io::IsTerminal;
use std::path::{Path, PathBuf};

/// `chuck export [FILE] [--keys]`: what it was asked for, unless more was said (`chuck export my notes as a PDF` is a job).
pub fn export_args(args: &[String]) -> Option<(Option<String>, bool)> {
    let (keys, rest): (Vec<&String>, Vec<&String>) = args.iter().partition(|a| *a == "--keys");
    match rest.as_slice() {
        [] => Some((None, !keys.is_empty())),
        [f] if !f.starts_with('-') && !f.contains(' ') => Some((Some(f.to_string()), !keys.is_empty())),
        _ => None,
    }
}

/// `chuck import FILE [--yes]`
pub fn import_args(args: &[String]) -> Option<(&str, bool)> {
    let (yes, rest): (Vec<&String>, Vec<&String>) = args.iter().partition(|a| *a == "--yes");
    match rest.as_slice() {
        [] => Some(("", false)),
        [f] if !f.starts_with('-') && (!f.contains(' ') || Path::new(f).exists()) => Some((f, !yes.is_empty())),
        _ => None,
    }
}

fn list(i: &Inside) {
    for l in i.lines() {
        look::say(&format!("  {l}"));
    }
}

fn notes(i: &Inside) {
    if !i.notes.is_empty() {
        println!();
    }
    i.notes.iter().for_each(|n| look::say(n));
}

/// Where it goes: a name of its own in the home folder, unless one was given; never over a file that is there.
fn place(said: Option<&str>) -> Result<PathBuf, String> {
    let p = match said {
        None => crate::home().join(moving::file_name()),
        Some(f) if Path::new(f).is_dir() => Path::new(f).join(moving::file_name()),
        Some(f) => return if Path::new(f).symlink_metadata().is_ok() { Err(format!("{f} is there already: say another name")) } else { Ok(f.into()) },
    };
    Ok(moving::free(&p))
}

pub fn export(said: Option<&str>, keys: bool) -> i32 {
    let to = place(said).unwrap_or_else(|e| fail(&e));
    let password = keys.then(|| {
        if !std::io::stdin().is_terminal() {
            fail("--keys asks for a password: run it in a terminal");
        }
        look::say("Your API keys go along, so the file is closed with a password. Nobody opens it without that, not even you.");
        let one = tty::secret("A password for it (it won't show): ").unwrap_or_default();
        moving::password_ok(&one).unwrap_or_else(|e| fail(&e));
        if tty::secret("Once more: ").unwrap_or_default() != one {
            fail("Those were two different ones: nothing was written.");
        }
        one
    });
    let (b, held) = moving::pack(&Places::here(), password.as_deref()).unwrap_or_else(|e| fail(&e));
    if held.is_empty() {
        fail("There is nothing to take along yet.");
    }
    moving::write(&to, &b).unwrap_or_else(|e| fail(&e));
    println!("{}", look::style().good(&format!("Packed: {}  ({})", look::tilde(&to), chuck_store::kept::room(b.len() as u64))));
    list(&held);
    notes(&held);
    println!();
    look::say(&format!("On the other computer: chuck import {}", look::typed(Path::new(to.file_name().unwrap_or_default()))));
    look::say(&look::style().dim(if keys { "Your conversations and keys are in it: it is as safe as its password." } else { "Your conversations are in it: keep it to yourself. API keys aren't; --keys takes them along, behind a password." }));
    0
}

pub fn import(file: &str, yes: bool) -> i32 {
    if file.is_empty() {
        fail("chuck import FILE brings in what chuck export packed");
    }
    let b = moving::read(Path::new(file)).unwrap_or_else(|e| fail(&e));
    let mut o = moving::open(&b, None);
    for again in [false, true, true] {
        match o {
            Err(No::Locked | No::Wrong) => {}
            _ => break,
        }
        if again {
            eprintln!("That isn't its password, or the file is damaged.");
        }
        let w = tty::secret("Its password (it won't show): ").filter(|w| !w.is_empty()).unwrap_or_else(|| fail("Nothing was brought in."));
        o = moving::open(&b, Some(&w));
    }
    let o = o.unwrap_or_else(|e| fail(&format!("{file}: {e}")));
    look::say(&format!("{}:", o.inside.origin()));
    list(&o.inside);
    println!();
    look::say(moving::WHAT_HAPPENS);
    if !yes && !tty::line("Bring it in? [y/N] ").is_some_and(|l| matches!(l.trim().to_lowercase().as_str(), "y" | "yes" | "j" | "ja" | "d" | "da")) {
        fail("Nothing was brought in.");
    }
    let came = moving::take(&Places::here(), &o).unwrap_or_else(|e| fail(&e));
    println!();
    if came.is_empty() {
        look::say("All of it was here already.");
    } else {
        println!("{}", look::style().good("Brought in:"));
        list(&came);
    }
    notes(&came);
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_or_a_job() {
        let a = |l: &str| l.split(' ').filter(|w| !w.is_empty()).map(String::from).collect::<Vec<_>>();
        assert_eq!((export_args(&a("")), export_args(&a("--keys /tmp/x.chuck")), export_args(&a("my notes as pdf"))), (Some((None, false)), Some((Some("/tmp/x.chuck".into()), true)), None));
        assert_eq!((import_args(&a("x.chuck --yes")), import_args(&a("my contacts")), import_args(&a(""))), (Some(("x.chuck", true)), None, Some(("", false))));
    }
}
