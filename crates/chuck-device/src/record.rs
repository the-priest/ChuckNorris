//! A film of this desktop. It is written so that a power cut leaves what was filmed until then (`.mkv`), and made an
//! ordinary `.mp4` when it is over.

use crate::reach::quote;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// What is heard on it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sound {
    /// What the computer plays: music, a video, Chuck's own voice.
    pub computer: bool,
    /// Whoever speaks into the microphone.
    pub voice: bool,
}

fn asked(program: &str, args: &[&str]) -> Option<String> {
    let o = Command::new(program).args(args).stdin(Stdio::null()).stderr(Stdio::null()).output().ok()?;
    Some(String::from_utf8_lossy(&o.stdout).trim().to_string()).filter(|s| o.status.success() && !s.is_empty())
}

/// Where the user's films are kept.
pub fn films() -> PathBuf {
    let home = chuck_sandbox::jail::home();
    asked("xdg-user-dir", &["VIDEOS"]).map(PathBuf::from).filter(|p| p.is_dir() && *p != home).unwrap_or_else(|| home.join("Videos"))
}

/// The way this desktop is filmed: a program that is here, else what is missing.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Way {
    /// Straight from the X server.
    X11,
    /// Sway, Hyprland and their kind.
    Wlr,
    /// The desktop asks the user which screen (GNOME, KDE and the rest on Wayland).
    Portal,
}

fn way(wayland: bool, desk: &str, here: impl Fn(&str) -> bool) -> Result<Way, String> {
    let desk = desk.to_lowercase();
    if !wayland {
        return if here("ffmpeg") { Ok(Way::X11) } else { Err(format!("to film the screen, ffmpeg is needed: {}", chuck_tools::packages::how("ffmpeg"))) };
    }
    let wlr = !["gnome", "kde", "cinnamon", "budgie", "pantheon", "cosmic"].iter().any(|d| desk.contains(d));
    if wlr && here("wf-recorder") {
        return Ok(Way::Wlr);
    }
    if here("gpu-screen-recorder") {
        return Ok(Way::Portal);
    }
    let what = if wlr { "wf-recorder" } else { "gpu-screen-recorder" };
    Err(format!("to film the screen on Wayland, {what} is needed: {}", chuck_tools::packages::how(what)))
}

/// The command that films this desktop into `to` until it is told to end.
pub fn command(to: &Path, sound: Sound) -> Result<String, String> {
    if !crate::screen::has_display() {
        return Err("there is no desktop here (no graphical session)".into());
    }
    // (a Mac films by itself, with its microphone if that is wanted; what the computer plays it gives to nobody)
    if cfg!(target_os = "macos") {
        // (it films until a key is pressed, or until nobody could press one any more; told to end like the others, it would lose
        // its film. So there is somebody who holds its keys, and presses one when they are told to end)
        const KEEPS: &str = r#"pipe(my $r, my $w); my $p = fork; if (!$p) { close $w; open STDIN, "<&", $r; $SIG{TERM} = "IGNORE"; exec @ARGV } close $r; $SIG{TERM} = $SIG{INT} = sub { syswrite $w, "\n" }; 1 while waitpid($p, 0) == -1 && $!{EINTR}; exit($? >> 8)"#;
        return Ok(format!("exec perl -e {} /usr/sbin/screencapture -v{} {}", quote(KEEPS), if sound.voice { " -g" } else { "" }, quote(&to.with_extension("mov").display().to_string())));
    }
    let on = |k: &str| std::env::var(k).unwrap_or_default();
    let way = way(!on("WAYLAND_DISPLAY").is_empty(), &on("XDG_CURRENT_DESKTOP"), crate::screen::here)?;
    let speaker = sound.computer.then(|| asked("pactl", &["get-default-sink"]).map(|s| format!("{s}.monitor"))).flatten();
    let mic = sound.voice.then(|| asked("pactl", &["get-default-source"])).flatten().filter(|m| !m.ends_with(".monitor"));
    Ok(line(way, &on("DISPLAY"), to, speaker.as_deref(), mic.as_deref()))
}

fn line(way: Way, display: &str, to: &Path, speaker: Option<&str>, mic: Option<&str>) -> String {
    let to = quote(&to.display().to_string());
    let sounds: Vec<&str> = [speaker, mic].into_iter().flatten().collect();
    match way {
        Way::X11 => {
            let of: String = sounds.iter().map(|s| format!(" -f pulse -thread_queue_size 1024 -i {}", quote(s))).collect();
            let (mix, out) = match sounds.len() {
                0 => ("", ""),
                1 => (" -map 0:v -map 1:a", " -c:a aac -b:a 160k"),
                _ => (" -filter_complex '[1:a][2:a]amix=inputs=2:normalize=0[a]' -map 0:v -map '[a]'", " -c:a aac -b:a 160k"),
            };
            // (an odd number of dots is more than the usual format can hold)
            format!("exec ffmpeg -hide_banner -loglevel error -nostdin -y -f x11grab -thread_queue_size 512 -framerate 30 -i {}{of}{mix} -vf 'crop=trunc(iw/2)*2:trunc(ih/2)*2' \
                -c:v libx264 -preset veryfast -crf 23 -pix_fmt yuv420p{out} {to}", quote(display))
        }
        // (it takes one sound: the computer's, or the microphone alone)
        Way::Wlr => format!("exec wf-recorder -y -f {to}{}", sounds.first().map(|s| format!(" --audio={}", quote(s))).unwrap_or_default()),
        Way::Portal => {
            let of = match (speaker, mic) {
                (Some(_), Some(_)) => " -a 'default_output|default_input'",
                (Some(_), None) => " -a default_output",
                (None, Some(_)) => " -a default_input",
                (None, None) => "",
            };
            format!("exec gpu-screen-recorder -w portal -restore-portal-session yes -f 30 -c mkv{of} -o {to}")
        }
    }
}

/// How long a film is, in seconds.
pub fn length(film: &Path) -> Option<f64> {
    let f = film.display().to_string();
    asked("ffprobe", &["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0", &f])?.parse().ok()
}

/// It is over: an `.mp4` that plays everywhere takes the place of the `.mkv` (which stays, if that can't be made).
pub fn finish(film: &Path) -> Result<PathBuf, String> {
    if cfg!(target_os = "macos") {
        let film = film.with_extension("mov");
        // (it puts the film together once it is told to end)
        let there = || std::fs::metadata(&film).is_ok_and(|m| m.len() > 1000);
        for _ in 0..100 {
            if there() { return Ok(film) }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        return Err("nothing was filmed. macOS lets Chuck see the screen once he is switched on under System Settings › Privacy & Security › Screen & System Audio Recording".into());
    }
    if !std::fs::metadata(film).is_ok_and(|m| m.len() > 1000) {
        let _ = std::fs::remove_file(film);
        return Err("nothing was filmed".into());
    }
    let to = film.with_extension("mp4");
    let done = Command::new("ffmpeg").args(["-hide_banner", "-loglevel", "error", "-nostdin", "-y", "-i"]).arg(film).args(["-c", "copy", "-movflags", "+faststart"]).arg(&to)
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
    if done && std::fs::metadata(&to).is_ok_and(|m| m.len() > 1000) {
        let _ = std::fs::remove_file(film);
        return Ok(to);
    }
    let _ = std::fs::remove_file(&to);
    Ok(film.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On a real one, with a screen: `--ignored`.
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore]
    fn a_mac_is_filmed() {
        let at = std::env::temp_dir().join(format!("chuck-film-{}.mkv", std::process::id()));
        let cmd = command(&at, Sound { computer: false, voice: false }).unwrap();
        let mut c = std::os::unix::process::CommandExt::process_group(Command::new("sh").args(["-c", &cmd]).stdin(Stdio::null()), 0).spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_secs(4));
        assert!(c.try_wait().unwrap().is_none(), "it ended by itself");
        let _ = Command::new("kill").args(["-TERM", &format!("-{}", c.id())]).status();
        let film = finish(&at).unwrap();
        let b = std::fs::read(&film).unwrap();
        assert!(b.len() > 10_000 && b[4..8] == *b"ftyp", "{} bytes", b.len());
        let _ = (c.kill(), c.wait(), std::fs::remove_file(film));
    }

    #[test]
    fn each_desktop_is_filmed_its_own_way() {
        let has = |all: &'static [&'static str]| move |b: &str| all.contains(&b);
        assert_eq!(way(false, "KDE", has(&["ffmpeg"])), Ok(Way::X11));
        assert!(way(false, "XFCE", has(&[])).unwrap_err().contains("ffmpeg"));
        assert_eq!(way(true, "Hyprland", has(&["wf-recorder", "gpu-screen-recorder"])), Ok(Way::Wlr));
        assert_eq!(way(true, "sway", has(&["gpu-screen-recorder"])), Ok(Way::Portal));
        assert_eq!(way(true, "KDE", has(&["wf-recorder", "gpu-screen-recorder"])), Ok(Way::Portal), "KDE has nothing for wf-recorder");
        assert!(way(true, "GNOME", has(&["ffmpeg"])).unwrap_err().contains("gpu-screen-recorder"));
        assert!(way(true, "river", has(&[])).unwrap_err().contains("wf-recorder"));
        let l = line(Way::X11, ":0", Path::new("/a/it's.mkv"), Some("speaker.monitor"), Some("mic"));
        assert!(l.contains("-i ':0' -f pulse") && l.contains("amix") && l.ends_with(r"'/a/it'\''s.mkv'"), "{l}");
        assert!(!line(Way::X11, ":0", Path::new("a.mkv"), None, None).contains("-c:a"));
        assert!(line(Way::Portal, "", Path::new("a.mkv"), Some("x"), None).contains("-a default_output "));
    }
}
