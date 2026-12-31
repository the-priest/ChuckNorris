//! What's plugged in now: Android phones (adb) and iPhones (libimobiledevice).

use crate::{as_name, Device, Link, Os, Trust};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// Nothing a command could read as an option or a shell as syntax.
pub fn valid_serial(s: &str) -> bool {
    static RX: OnceLock<regex::Regex> = OnceLock::new();
    RX.get_or_init(|| regex::Regex::new(r"^[A-Za-z0-9][A-Za-z0-9._:\-]{2,127}$").unwrap()).is_match(s)
}

/// The adb in use (tests put their own in its place).
pub fn adb() -> String {
    std::env::var("CHUCK_ADB").ok().filter(|p| !p.is_empty()).unwrap_or_else(|| "adb".into())
}

/// A program's output, or None: it isn't there, failed, or took too long.
pub(crate) fn quick(bin: &str, args: &[&str], within: Duration) -> Option<String> {
    let mut c = Command::new(bin).args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut out = c.stdout.take()?;
    let t = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = std::io::Read::read_to_string(&mut out, &mut s);
        s
    });
    let t0 = Instant::now();
    loop {
        match c.try_wait() {
            Ok(Some(st)) => return if st.success() { t.join().ok() } else { None },
            Ok(None) if t0.elapsed() < within => std::thread::sleep(Duration::from_millis(15)),
            _ => {
                let _ = c.kill();
                let _ = c.wait();
                return None;
            }
        }
    }
}

/// `adb devices -l` read: the phones ready to use, and those that aren't
/// (serial, what they wait for).
pub fn parse_adb(out: &str) -> (Vec<Device>, Vec<(String, String)>) {
    let (mut ready, mut waiting) = (Vec::new(), Vec::new());
    for l in out.lines().skip_while(|l| !l.starts_with("List of devices")).skip(1) {
        let mut w = l.split_whitespace();
        let (Some(serial), Some(state)) = (w.next(), w.next()) else { continue };
        if !valid_serial(serial) {
            continue;
        }
        let model = w.find_map(|x| x.strip_prefix("model:")).unwrap_or("").replace('_', " ");
        match state {
            "device" => {
                let name = if model.is_empty() { "phone".to_string() } else { as_name(&model) };
                ready.push(Device { name, link: Link::Adb { serial: serial.into() }, os: Os::Android, trust: Trust::Same,
                                    about: model, shell: "sh".into(), fish: false });
            }
            "unauthorized" => waiting.push((serial.into(), "unlock it and accept the USB debugging prompt on its screen".into())),
            "offline" => waiting.push((serial.into(), "it's offline: unplug it and plug it back in".into())),
            _ => {}
        }
    }
    (ready, waiting)
}

/// Phones that are ready, and those waiting for something.
pub fn phones() -> (Vec<Device>, Vec<(String, String)>) {
    let wait = Duration::from_secs(6);
    std::thread::scope(|s| {
        let a = s.spawn(|| quick(&adb(), &["devices", "-l"], wait).map(|o| parse_adb(&o)).unwrap_or_default());
        let i = s.spawn(|| quick("idevice_id", &["-l"], wait).unwrap_or_default().split_whitespace().filter(|u| valid_serial(u))
            .map(|u| {
                let name = quick("ideviceinfo", &["-u", u, "-k", "ProductType"], wait).unwrap_or_default().trim().to_string();
                Device { name: "iphone".into(), link: Link::Ios { udid: u.into() }, os: Os::Ios, trust: Trust::Look, about: name,
                         shell: "sh".into(), fish: false }
            }).collect::<Vec<_>>());
        let (mut ready, waiting) = a.join().unwrap_or_default();
        ready.extend(i.join().unwrap_or_default());
        (ready, waiting)
    })
}

pub fn plugged_in() -> Vec<Device> {
    phones().0
}

/// A phone on the USB cable, as the kernel sees it: no program is started
/// to know this, so it can be looked at every few seconds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Usb {
    pub name: String,
    /// Can it be asked anything yet? An Android phone can once "USB
    /// debugging" is on.
    pub ready: bool,
}

/// Phones on USB now. `sys`: /sys/bus/usb/devices.
pub fn usb_in(sys: &std::path::Path) -> Vec<Usb> {
    let mut found = Vec::new();
    for e in std::fs::read_dir(sys).into_iter().flatten().flatten() {
        let id = e.file_name().to_string_lossy().into_owned();
        // a device ("1-4.2"), not one of its interfaces ("1-4.2:1.0") or a hub's root ("usb1")
        if id.contains(':') || id.starts_with("usb") {
            continue;
        }
        let read = |p: std::path::PathBuf| std::fs::read_to_string(p).unwrap_or_default().trim().to_string();
        let of = |f: &str| read(e.path().join(f));
        let mut kinds = Vec::new();
        for i in std::fs::read_dir(e.path()).into_iter().flatten().flatten().filter(|i| i.file_name().to_string_lossy().contains(':')) {
            let k = |f: &str| read(i.path().join(f));
            kinds.push((format!("{} {} {}", k("bInterfaceClass"), k("bInterfaceSubClass"), k("bInterfaceProtocol")), k("interface")));
        }
        let adb = kinds.iter().any(|(k, _)| k == "ff 42 01");
        // a camera speaks picture transfer too: a phone calls its own MTP, or comes from a phone maker
        let maker = of("idVendor");
        let phone = ["18d1", "04e8", "2717", "22b8", "12d1", "0fce", "0bb4", "2a70", "22d9", "2d95", "1004", "19d2", "0e8d", "2ae5", "1ebf", "29a9"]
            .contains(&maker.as_str());
        let mtp = kinds.iter().any(|(k, n)| k == "06 01 01" || n == "MTP") && phone;
        let apple = maker == "05ac" && of("product").starts_with("iPhone");
        if adb || mtp || apple {
            let name: String = of("product").chars().filter(|c| !c.is_control()).take(40).collect();
            found.push(Usb { name: if name.is_empty() { "a phone".into() } else { name.replace('_', " ") }, ready: adb || apple });
        }
    }
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found
}

pub fn usb() -> Vec<Usb> {
    usb_in(std::path::Path::new("/sys/bus/usb/devices"))
}

#[cfg(test)]
mod tests {
    use super::*;

    // (what Linux says of its cables, in names that no folder on Windows can have)
    #[cfg(unix)]
    #[test]
    fn a_phone_on_the_cable_is_seen_without_asking_it_anything() {
        let sys = std::env::temp_dir().join(format!("chuck-usb-{}", std::process::id()));
        let put = |dev: &str, vendor: &str, product: &str, kinds: &[&str]| {
            let d = sys.join(dev);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("idVendor"), format!("{vendor}\n")).unwrap();
            std::fs::write(d.join("product"), format!("{product}\n")).unwrap();
            for (n, k) in kinds.iter().enumerate() {
                let i = d.join(format!("{dev}:1.{n}"));
                std::fs::create_dir_all(&i).unwrap();
                for (f, v) in ["bInterfaceClass", "bInterfaceSubClass", "bInterfaceProtocol"].iter().zip(k.split(' ')) {
                    std::fs::write(i.join(f), format!("{v}\n")).unwrap();
                }
            }
        };
        put("1-1", "18d1", "Pixel 8", &["06 01 01", "ff 42 01"]);
        put("1-2", "04e8", "SAMSUNG_Android", &["06 01 01"]);
        put("1-3", "04a9", "Canon Digital Camera", &["06 01 01"]);
        put("1-4", "046d", "USB Receiver", &["03 01 01"]);
        put("1-5", "05ac", "iPhone", &["06 01 01"]);
        let got: Vec<(String, bool)> = usb_in(&sys).into_iter().map(|u| (u.name, u.ready)).collect();
        let _ = std::fs::remove_dir_all(&sys);
        assert_eq!(got, vec![("Pixel 8".into(), true), ("SAMSUNG Android".into(), false), ("iPhone".into(), true)]);
    }

    #[test]
    fn phones_are_read_from_adb_and_one_not_allowed_yet_says_what_to_do() {
        let (r, w) = parse_adb("* daemon started successfully\nList of devices attached\n\
            1A2B3C4D       device usb:1-1 product:shiba model:Pixel_8 device:shiba transport_id:1\n\
            R58N           unauthorized usb:1-2 transport_id:2\n-oops device\n\n");
        assert_eq!(r.len(), 1);
        assert_eq!((r[0].name.as_str(), r[0].about.as_str(), &r[0].link), ("pixel-8", "Pixel 8", &Link::Adb { serial: "1A2B3C4D".into() }));
        assert_eq!(w.len(), 1);
        assert!(w[0].1.contains("accept"));
        assert!(!valid_serial("-s") && !valid_serial("a;id") && valid_serial("192.168.1.5:5555"));
    }
}
