//! How software comes onto this computer: which program puts it there, and what the package is called with that one.

use std::path::{Path, PathBuf};

/// The programs that install software, and the command (`#` is the package). What stands earlier is asked first.
const MANAGERS: &[(&str, &str)] = &[
    ("rpm-ostree", "rpm-ostree install #` and a restart"), ("transactional-update", "sudo transactional-update pkg install #` and a restart"),
    ("pacman", "sudo pacman -Syu #`"), ("apt-get", "sudo apt install #`"), ("dnf", "sudo dnf install #`"), ("yum", "sudo yum install #`"), ("zypper", "sudo zypper install #`"),
    ("apk", "sudo apk add #`"), ("xbps-install", "sudo xbps-install -S #`"), ("eopkg", "sudo eopkg install #`"), ("emerge", "sudo emerge #`"), ("urpmi", "sudo urpmi #`"),
    ("swupd", "sudo swupd bundle-add #`"), ("slackpkg", "sudo slackpkg install #`"), ("pkgin", "sudo pkgin install #`"), ("cards", "sudo cards install #`"), ("nix", "nix profile install nixpkgs##`"),
    ("guix", "guix install #`"), ("brew", "brew install #`"), ("winget", "winget install #`"),
];

/// Where a package has another name than its program. (program, manager, package)
const NAMES: &[(&str, &str, &str)] = &[
    ("ffmpeg", "winget", "Gyan.FFmpeg"), ("yt-dlp", "winget", "yt-dlp.yt-dlp"), ("git", "winget", "Git.Git"), ("python3", "winget", "Python.Python.3.12"), ("chromium", "winget", "Google.Chrome"),
    ("pdftotext", "winget", "oschwartz10612.Poppler"), ("adb", "winget", "Google.PlatformTools"), ("tesseract", "winget", "UB-Mannheim.TesseractOCR"),
    ("pdftotext", "pacman", "poppler"), ("pdftotext", "zypper", "poppler-tools"), ("pdftotext", "emerge", "app-text/poppler"), ("pdftotext", "nix", "poppler_utils"), ("pdftotext", "", "poppler-utils"),
    ("tesseract", "apt-get", "tesseract-ocr"), ("tesseract", "apk", "tesseract-ocr"), ("tesseract", "zypper", "tesseract-ocr"), ("tesseract", "xbps-install", "tesseract-ocr"), ("tesseract", "", "tesseract"),
    ("ssh-server", "apt-get", "openssh-server"), ("ssh-server", "dnf", "openssh-server"), ("ssh-server", "yum", "openssh-server"), ("ssh-server", "", "openssh"),
    ("adb", "pacman", "android-tools"), ("adb", "dnf", "android-tools"), ("adb", "zypper", "android-tools"), ("adb", "apk", "android-tools"), ("adb", "xbps-install", "android-tools"),
];

fn on_path(p: &str) -> bool {
    std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).chain([PathBuf::from("/usr/sbin"), PathBuf::from("/sbin")]).any(|d| d.join(p).is_file())
}

/// Which of them this computer uses.
pub fn manager() -> Option<&'static str> {
    // (it comes with Windows)
    if cfg!(windows) {
        return Some("winget");
    }
    // (rpm-ostree is on some systems that aren't put together with it)
    MANAGERS.iter().map(|m| m.0).find(|m| on_path(m) && (*m != "rpm-ostree" || Path::new("/run/ostree-booted").exists()))
}

fn line(what: &str, m: &str) -> String {
    let name = NAMES.iter().find(|(p, by, _)| *p == what && (*by == m || by.is_empty())).map_or(what, |n| n.2);
    let how = MANAGERS.iter().find(|x| x.0 == m).map_or("#`", |x| x.1);
    // (nix writes a `#` of its own)
    let cmd = match how.split_once("##") { Some((a, b)) => format!("{a}#{name}{b}"), None => how.replace('#', name) };
    // SAFETY: asks who this program runs as
    #[cfg(unix)]
    let root = unsafe { libc::geteuid() } == 0;
    #[cfg(windows)]
    let root = false;
    match cmd.strip_prefix("sudo ") {
        Some(c) if !on_path("sudo") => if root { c.to_string() } else if on_path("doas") { format!("doas {c}") } else { format!("su -c '{}", c.replacen('`', "'`", 1)) },
        _ => cmd,
    }
}

/// "install it with `sudo apt install bubblewrap`", as this computer does it.
pub fn how(what: &str) -> String {
    match manager() {
        Some(m) => format!("install it with `{}", line(what, m)),
        None => format!("install `{what}` the way this system installs software"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_system_has_its_own_words() {
        let l = |w: &str, m: &str| {
            let l = line(w, m);
            let c = l.trim_start_matches("doas ").trim_start_matches("su -c '").replace("'`", "`");
            if on_path("sudo") || m == "nix" || m == "rpm-ostree" { l } else { format!("sudo {c}") }
        };
        for (what, m, cmd) in [("bubblewrap", "pacman", "sudo pacman -Syu bubblewrap`"), ("bubblewrap", "apk", "sudo apk add bubblewrap`"), ("chromium", "xbps-install", "sudo xbps-install -S chromium`"),
                               ("pdftotext", "pacman", "sudo pacman -Syu poppler`"), ("pdftotext", "dnf", "sudo dnf install poppler-utils`"), ("tesseract", "apt-get", "sudo apt install tesseract-ocr`"),
                               ("yt-dlp", "nix", "nix profile install nixpkgs#yt-dlp`"), ("git", "rpm-ostree", "rpm-ostree install git` and a restart")] {
            assert_eq!(l(what, m), cmd);
        }
        assert!(how("bubblewrap").contains("bubblewrap") && how("bubblewrap").matches('`').count() == 2, "{}", how("bubblewrap"));
        // every one of them is whole: one command, closed
        assert!(MANAGERS.iter().all(|m| m.1.matches('`').count() == 1 && m.1.contains('#')));
    }
}
