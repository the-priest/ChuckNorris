//! This computer's vital signs, at the foot of the left side: room on the
//! disk, memory in use, the battery, and what the last check said. Read from
//! the kernel every few seconds while the window is open: no program runs.

use gtk::prelude::*;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Signs {
    /// How full, 0 to 1, and what's left.
    pub disk: Option<(f64, u64)>,
    pub memory: Option<(f64, u64)>,
    /// How charged, 0 to 1, and whether it's plugged in.
    pub battery: Option<(f64, bool)>,
}

#[cfg_attr(windows, allow(dead_code))]
fn memory(meminfo: &str) -> Option<(f64, u64)> {
    let kb = |name: &str| meminfo.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix(':')?.split_whitespace().next()?.parse::<u64>().ok());
    let (all, free) = (kb("MemTotal")?, kb("MemAvailable")?);
    (all > 0).then(|| (1.0 - free as f64 / all as f64, free * 1024))
}

#[cfg(windows)]
fn disk(path: &std::path::Path) -> Option<(f64, u64)> {
    chuck_win::fs::room(path).filter(|r| r.1 > 0).map(|(free, all)| (1.0 - free as f64 / all as f64, free))
}

#[cfg(unix)]
fn disk(path: &std::path::Path) -> Option<(f64, u64)> {
    use std::os::unix::ffi::OsStrExt;
    let c = std::ffi::CString::new(path.as_os_str().as_bytes()).ok()?;
    // SAFETY: `c` ends in a NUL, and `s` is written by the call before it's read
    let s = unsafe {
        let mut s: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(c.as_ptr(), &mut s) != 0 {
            return None;
        }
        s
    };
    let (all, left, mine) = (s.f_blocks as f64, s.f_bfree as f64, s.f_bavail as f64);
    // as df counts it: what's reserved for root is neither used nor free
    let used = all - left;
    (used + mine > 0.0).then(|| (used / (used + mine), (mine * s.f_frsize as f64) as u64))
}

#[cfg_attr(windows, allow(dead_code))]
fn battery(dir: &std::path::Path) -> Option<(f64, bool)> {
    chuck_daemon::battery(dir).map(|(full, charging)| (full / 100.0, charging))
}

#[cfg(windows)]
pub fn read() -> Signs {
    Signs { disk: disk(&chuck_sandbox::jail::home()), memory: chuck_win::memory(), battery: chuck_win::battery() }
}

#[cfg(unix)]
pub fn read() -> Signs {
    Signs { disk: disk(&chuck_sandbox::jail::home()),
            memory: std::fs::read_to_string("/proc/meminfo").ok().and_then(|m| memory(&m)),
            battery: battery(std::path::Path::new("/sys/class/power_supply")) }
}

fn size(bytes: u64) -> String {
    let gb = bytes as f64 / 1e9;
    if gb >= 1000.0 { format!("{:.1} TB", gb / 1000.0) } else if gb >= 10.0 { format!("{gb:.0} GB") } else if gb >= 1.0 { format!("{gb:.1} GB") }
        else { format!("{:.0} MB", bytes as f64 / 1e6) }
}

/// So full that it matters: a big disk that is nearly full has room for years.
fn little(full: f64, left: u64) -> bool {
    full > 0.92 && left < 15_000_000_000 || full > 0.5 && left < 1_000_000_000
}

struct Row {
    root: gtk::Box,
    bar: gtk::ProgressBar,
    value: gtk::Label,
}

pub struct Vitals {
    pub root: gtk::Button,
    said: gtk::Label,
    dot: gtk::Box,
    rows: [Row; 3],
}

impl Vitals {
    pub fn new() -> Vitals {
        let col = gtk::Box::new(gtk::Orientation::Vertical, 5);
        let head = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let dot = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        dot.add_css_class("dot");
        dot.set_valign(gtk::Align::Center);
        head.append(&dot);
        let name = gtk::Label::builder().label("This computer").xalign(0.0).build();
        name.add_css_class("vitals-name");
        head.append(&name);
        let said = gtk::Label::builder().xalign(1.0).hexpand(true).ellipsize(gtk::pango::EllipsizeMode::End).build();
        said.add_css_class("vitals-said");
        head.append(&said);
        head.set_margin_bottom(3);
        col.append(&head);
        let row = |name: &str| {
            let r = gtk::Box::new(gtk::Orientation::Horizontal, 8);
            let n = gtk::Label::builder().label(name).xalign(0.0).width_chars(7).build();
            n.add_css_class("vital-name");
            r.append(&n);
            let bar = gtk::ProgressBar::builder().hexpand(true).valign(gtk::Align::Center).build();
            bar.add_css_class("belt");
            r.append(&bar);
            let v = gtk::Label::builder().xalign(1.0).width_chars(11).build();
            v.add_css_class("vital-value");
            r.append(&v);
            col.append(&r);
            Row { root: r, bar, value: v }
        };
        let rows = [row("Disk"), row("Memory"), row("Battery")];
        let root = gtk::Button::builder().child(&col).build();
        root.add_css_class("vitals");
        root.set_tooltip_text(Some("Check this computer: what's wrong and what's fine. Free, and it changes nothing"));
        let v = Vitals { root, said, dot, rows };
        v.show(&read());
        v.last(None, false);
        v
    }

    pub fn show(&self, s: &Signs) {
        let put = |r: &Row, at: Option<(f64, String, bool)>| {
            r.root.set_visible(at.is_some());
            if let Some((f, text, full)) = at {
                crate::motion::fills(&r.bar, f);
                r.value.set_label(&text);
                if full { r.bar.add_css_class("full") } else { r.bar.remove_css_class("full") }
            }
        };
        put(&self.rows[0], s.disk.map(|(f, left)| (f, format!("{} free", size(left)), little(f, left))));
        put(&self.rows[1], s.memory.map(|(f, left)| (f, format!("{} free", size(left)), f > 0.92)));
        put(&self.rows[2], s.battery.map(|(f, on)| (f, format!("{:.0}%{}", f * 100.0, if on { " · in" } else { "" }), f < 0.15 && !on)));
    }

    /// What the last check found (None: not checked yet): (problems, warnings).
    pub fn last(&self, found: Option<(usize, usize)>, checking: bool) {
        for c in ["dot-done", "dot-warn", "dot-fail"] {
            self.dot.remove_css_class(c);
        }
        for c in ["said-bad", "said-warn"] {
            self.said.remove_css_class(c);
        }
        let n = |n: usize, w: &str| format!("{n} {w}{}", if n == 1 { "" } else { "s" });
        let (text, dot, said) = match found {
            _ if checking => ("checking…".to_string(), "", ""),
            None => ("check it".to_string(), "", ""),
            Some((0, 0)) => ("all fine".to_string(), "dot-done", ""),
            Some((0, w)) => (n(w, "warning"), "dot-warn", "said-warn"),
            Some((b, _)) => (n(b, "problem"), "dot-fail", "said-bad"),
        };
        self.said.set_label(&text);
        if !dot.is_empty() {
            self.dot.add_css_class(dot);
        }
        if !said.is_empty() {
            self.said.add_css_class(said);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_disk_is_one_with_little_left() {
        assert!(little(0.95, 3_000_000_000) && little(0.7, 500_000_000) && little(1.0, 0));
        assert!(!little(0.95, 100_000_000_000) && !little(0.6, 3_000_000_000) && !little(0.1, 900_000_000));
    }

    #[test]
    fn the_signs_are_read_right() {
        let (used, left) = memory("MemTotal:       16000000 kB\nMemFree:  100 kB\nMemAvailable:    4000000 kB\n").unwrap();
        assert!((used - 0.75).abs() < 1e-9 && left == 4_096_000_000, "{used} {left}");
        assert_eq!(memory("nonsense"), None);
        let d = disk(std::path::Path::new("/")).unwrap();
        assert!((0.0..=1.0).contains(&d.0));
        assert_eq!(disk(std::path::Path::new("/no/such/place")), None);
        let dir = std::env::temp_dir().join(format!("chuck-vitals-{}", std::process::id()));
        for (n, files) in [("AC", vec![("type", "Mains")]), ("hidpp", vec![("type", "Battery"), ("scope", "Device"), ("capacity", "5")]),
                           ("BAT0", vec![("type", "Battery"), ("capacity", "84"), ("status", "Discharging")])] {
            std::fs::create_dir_all(dir.join(n)).unwrap();
            for (f, v) in files {
                std::fs::write(dir.join(n).join(f), format!("{v}\n")).unwrap();
            }
        }
        assert_eq!(battery(&dir), Some((0.84, false)), "the laptop's own, not the mouse's");
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!((size(1_500_000_000_000), size(42_000_000_000), size(1_500_000_000), size(300_000_000)),
                   ("1.5 TB".into(), "42 GB".into(), "1.5 GB".into(), "300 MB".into()));
    }
}
