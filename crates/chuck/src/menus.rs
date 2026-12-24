//! "Ask Chuck" on the right mouse button of a file manager, each in the way it has for that. Every one is a file of
//! Chuck's own: nobody else's settings are touched, and taking the files away takes the entries away. They are put
//! there for the file managers there are; the installer asks for it each time.

use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

const ICON: &str = "org.thepriest.chucknorris";
const NAME: &str = "Ask Chuck";

struct Entry {
    /// The programs that read it.
    of: &'static [&'static str],
    /// Below ~/.local/share, or ~/.config.
    at: (Base, &'static str),
    text: fn(&str) -> String,
    runs: bool,
}

#[derive(Clone, Copy)]
enum Base {
    Data,
    Config,
}

const ENTRIES: &[Entry] = &[
    Entry { of: &["dolphin", "konqueror", "krusader"], at: (Base::Data, "kio/servicemenus/chuck.desktop"), text: kde, runs: true },
    Entry { of: &["nemo"], at: (Base::Data, "nemo/actions/chuck.nemo_action"), text: nemo, runs: false },
    Entry { of: &["nautilus"], at: (Base::Data, "nautilus/scripts/Ask Chuck"), text: script, runs: true },
    Entry { of: &["caja"], at: (Base::Config, "caja/scripts/Ask Chuck"), text: script, runs: true },
    Entry { of: &["thunar"], at: (Base::Data, "Thunar/sendto/chuck.desktop"), text: send_to, runs: false },
    Entry { of: &["pcmanfm", "pcmanfm-qt"], at: (Base::Data, "file-manager/actions/chuck.desktop"), text: action, runs: false },
];

/// A path as an `Exec=` line wants it.
fn exec(launch: &str) -> String {
    if launch.chars().all(|c| c.is_ascii_alphanumeric() || "/._-".contains(c)) {
        return launch.to_string();
    }
    let mut t = String::from("\"");
    for c in launch.chars() {
        match c {
            '\\' => t.push_str("\\\\\\\\"),
            '"' | '`' | '$' => { t.push_str("\\\\"); t.push(c); }
            '%' => t.push_str("%%"),
            c => t.push(c),
        }
    }
    t + "\""
}

fn kde(l: &str) -> String {
    format!("[Desktop Entry]\nType=Service\nMimeType=all/all;\nActions=ask;\nX-KDE-ServiceTypes=KonqPopupMenu/Plugin\nX-KDE-Priority=TopLevel\n\n\
        [Desktop Action ask]\nName={NAME}\nIcon={ICON}\nExec={} open %F\n", exec(l))
}

fn nemo(l: &str) -> String {
    format!("[Nemo Action]\nName={NAME}\nComment=Open Chuck with these files\nExec={} open %F\nIcon-Name={ICON}\nSelection=notnone\nExtensions=any;\nQuote=double\n", exec(l))
}

fn send_to(l: &str) -> String {
    format!("[Desktop Entry]\nType=Application\nName={NAME}\nIcon={ICON}\nExec={} open %F\nTerminal=false\n", exec(l))
}

fn action(l: &str) -> String {
    format!("[Desktop Entry]\nType=Action\nName={NAME}\nIcon={ICON}\nProfiles=all;\n\n[X-Action-Profile all]\nMimeTypes=all/all;\nExec={} open %F\n", exec(l))
}

fn script(l: &str) -> String {
    format!("#!/bin/sh\n# Chuck put this here (\"{NAME}\", on the right mouse button).\nexec '{}' open \"$@\"\n", l.replace('\'', "'\\''"))
}

fn place(e: &Entry) -> Option<PathBuf> {
    let home = chuck_sandbox::jail::home();
    let of = |v: &str, or: &str| std::env::var_os(v).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| home.join(or));
    (home != Path::new("/")).then(|| match e.at.0 { Base::Data => of("XDG_DATA_HOME", ".local/share"), Base::Config => of("XDG_CONFIG_HOME", ".config") }.join(e.at.1))
}

fn there(prog: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|p| std::env::split_paths(&p).any(|d| d.join(prog).is_file()))
}

/// Put them where they belong. -> how many there are now
pub fn put(launch: &str) -> io::Result<usize> {
    let mut n = 0;
    for e in ENTRIES.iter().filter(|e| e.of.iter().any(|p| there(p))) {
        let Some(at) = place(e) else { continue };
        let text = (e.text)(launch);
        if std::fs::read_to_string(&at).ok().as_deref() != Some(&text) {
            std::fs::create_dir_all(at.parent().unwrap_or(&at))?;
            std::fs::write(&at, text)?;
        }
        if e.runs {
            std::fs::set_permissions(&at, std::fs::Permissions::from_mode(0o755))?;
        }
        n += 1;
    }
    Ok(n)
}
