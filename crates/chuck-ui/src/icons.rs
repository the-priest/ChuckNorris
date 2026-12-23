//! Chuck's own icons. Every button's icon ships with the app, so the window
//! looks the same whatever icon theme the desktop uses (a theme without a
//! symbolic icon draws an empty square). They're symbolic: GTK recolours
//! them with the text colour. Each is one filled outline: what a newer GTK
//! draws of an icon made of lines is every shape filled in.

use crate::outlines::ICONS;
use gtk::{gdk, gio, glib};

/// Where they are, in the program itself.
const PLACE: &str = "/chucknorris/icons/";

/// Add the icons to the display's icon theme. Call once, after GTK is up.
/// They come from memory: a full disk has nothing to say about them.
pub fn install() {
    let folder = format!("{PLACE}scalable/actions/");
    let files: Vec<(String, String)> = ICONS.iter().map(|(name, outline)| (format!("{folder}chuck-{name}-symbolic.svg"),
        format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><path d="{outline}" fill="#bebebe"/></svg>"##))).collect();
    match gio::Resource::from_data(&glib::Bytes::from_owned(bundle(&files))) {
        Ok(r) => gio::resources_register(&r),
        Err(e) => eprintln!("chuck: no icons: {e}"),
    }
    if let Some(display) = gdk::Display::default() {
        gtk::IconTheme::for_display(&display).add_resource_path(PLACE);
    }
    // the arrows, marks and window buttons GTK adds itself: in its own shapes, not in those of each desktop's theme
    if let Some(all) = gtk::Settings::default() {
        all.set_gtk_icon_theme_name(Some("Adwaita"));
    }
}

/// Files as GLib's own resource bundle, what `glib-compile-resources` makes:
/// a hash table of paths, where a folder lists what is in it.
fn bundle(files: &[(String, String)]) -> Vec<u8> {
    // every path there is, a folder's with its slash, each after the one it is in
    let mut all: Vec<(String, Option<&str>)> = Vec::new();
    for (path, text) in files {
        for (i, _) in path.match_indices('/') {
            if !all.iter().any(|a| a.0 == path[..=i]) {
                all.push((path[..=i].to_string(), None));
            }
        }
        all.push((path.clone(), Some(text)));
    }
    let hash = |s: &str| s.bytes().fold(5381u32, |h, b| h.wrapping_mul(33).wrapping_add(b as i8 as u32));
    let n = all.len() as u32;
    all.sort_by_key(|a| hash(&a.0) % n);
    fn above(p: &str) -> Option<&str> {
        p.trim_end_matches('/').rfind('/').filter(|_| p != "/").map(|i| &p[..=i])
    }
    let at = |p: &str| all.iter().position(|a| a.0 == p).map_or(u32::MAX, |i| i as u32);
    // the head, the table (its buckets, then its items), then what they point at
    let table = 24;
    let items = table + 8 + 4 * all.len();
    let mut out: Vec<u8> = b"GVariant\0\0\0\0\0\0\0\0".to_vec();
    let put = |out: &mut Vec<u8>, v: usize| out.extend((v as u32).to_le_bytes());
    put(&mut out, table);
    put(&mut out, items + 24 * all.len());
    put(&mut out, 0);
    put(&mut out, all.len());
    for b in 0..n {
        put(&mut out, all.iter().take_while(|a| hash(&a.0) % n < b).count());
    }
    let mut rest: Vec<u8> = Vec::new();
    let begins = items + 24 * all.len();
    for (path, text) in &all {
        let up = above(path);
        let own = &path[up.map_or(0, str::len)..];
        let key = begins + rest.len();
        rest.extend(own.as_bytes());
        while !(begins + rest.len()).is_multiple_of(8) {
            rest.push(0);
        }
        let from = begins + rest.len();
        match text {
            // (its length, no flags, its bytes and a zero; then what kind of value that is)
            Some(t) => {
                rest.extend((t.len() as u32).to_le_bytes());
                rest.extend([0; 4]);
                rest.extend(t.as_bytes());
                rest.extend(b"\0\0(uuay)");
            }
            None => for a in all.iter().filter(|a| above(&a.0) == Some(path)) {
                rest.extend(at(&a.0).to_le_bytes());
            },
        }
        put(&mut out, hash(path) as usize);
        put(&mut out, up.map_or(u32::MAX, at) as usize);
        put(&mut out, key);
        out.extend((own.len() as u16).to_le_bytes());
        out.extend([if text.is_some() { b'v' } else { b'L' }, 0]);
        put(&mut out, from);
        put(&mut out, begins + rest.len());
    }
    out.extend(rest);
    out
}

#[cfg(test)]
mod tests {
    use gtk::{gio, glib};

    #[test]
    fn glib_finds_every_file_of_a_bundle() {
        let files: Vec<(String, String)> = (0..60).map(|i| (format!("/a/{}/f{i}.svg", if i % 2 == 0 { "b" } else { "c/d" }), "x".repeat(i))).collect();
        let r = gio::Resource::from_data(&glib::Bytes::from_owned(super::bundle(&files))).unwrap();
        for (p, t) in &files {
            assert_eq!(&*r.lookup_data(p, gio::ResourceLookupFlags::NONE).unwrap(), t.as_bytes(), "{p}");
        }
        let there = |p: &str| r.enumerate_children(p, gio::ResourceLookupFlags::NONE).map(|v| v.len()).unwrap_or(0);
        assert_eq!((there("/"), there("/a/"), there("/a/b/"), there("/a/c/d/")), (1, 2, 30, 30));
        assert!(r.lookup_data("/a/b/f1.svg", gio::ResourceLookupFlags::NONE).is_err());
    }

    /// (GTK reads them itself since 4.18: what it doesn't know of SVG, such as lines, it leaves out)
    #[test]
    fn every_icon_is_one_filled_outline_that_can_be_seen() {
        for (name, d) in super::ICONS {
            assert!(d.starts_with('M') && d.chars().all(|c| c.is_ascii_digit() || "MLHVQCZ .-".contains(c)), "{name}: {d}");
            // every shape in it is closed: by its end, or by coming back to where it began
            assert_eq!(d.matches('M').count(), d.matches('Z').count(), "{name}");
            // inside its 16 by 16, and not a sliver
            let at: Vec<f64> = d.replace(|c: char| c.is_ascii_uppercase(), " ").replace('-', " -").split_whitespace().map(|n| n.parse().unwrap()).collect();
            let (lo, hi) = at.iter().fold((f64::MAX, f64::MIN), |(l, h), n| (l.min(*n), h.max(*n)));
            assert!(lo >= 0.0 && hi <= 16.0 && hi - lo > 5.0, "{name}: {lo}..{hi}");
        }
    }

    /// An icon that isn't there is an empty square.
    #[test]
    fn every_icon_the_window_asks_for_is_there() {
        fn files(d: &std::path::Path, all: &mut String) {
            for e in std::fs::read_dir(d).unwrap().flatten() {
                match e.path() {
                    p if p.is_dir() => files(&p, all),
                    p => all.push_str(&std::fs::read_to_string(p).unwrap()),
                }
            }
        }
        let mut all = String::new();
        files(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut all);
        let named = regex::Regex::new(r"chuck-([a-z][a-z-]*)-symbolic").unwrap();
        let gone: Vec<&str> = named.captures_iter(&all).map(|c| c.get(1).unwrap().as_str()).filter(|n| !super::ICONS.iter().any(|i| i.0 == *n)).collect();
        assert!(gone.is_empty(), "{gone:?}");
    }
}
