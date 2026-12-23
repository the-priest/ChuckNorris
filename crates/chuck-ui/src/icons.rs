//! Chuck's own icons. Every button's icon ships with the app, so the window
//! looks the same whatever icon theme the desktop uses (a theme without a
//! symbolic icon draws an empty square). They're symbolic: GTK recolours
//! them with the text colour.

use gtk::{gdk, gio, glib};

const ICONS: &[(&str, &str)] = &[
    ("plus", r##"<path d="M8 3v10M3 8h10" fill="none" stroke="#bebebe" stroke-width="1.6" stroke-linecap="round"/>"##),
    ("minus", r##"<path d="M3 8h10" fill="none" stroke="#bebebe" stroke-width="1.6" stroke-linecap="round"/>"##),
    ("chats", r##"<rect x="1.5" y="2.5" width="13" height="11" rx="2" fill="none" stroke="#bebebe" stroke-width="1.5"/><rect x="2" y="3" width="4" height="10" fill="#bebebe"/>"##),
    ("panel", r##"<rect x="1.5" y="2.5" width="13" height="11" rx="2" fill="none" stroke="#bebebe" stroke-width="1.5"/><rect x="10" y="3" width="4" height="10" fill="#bebebe"/>"##),
    ("new", r##"<path d="M7 2.75H4A1.25 1.25 0 0 0 2.75 4v8A1.25 1.25 0 0 0 4 13.25h8A1.25 1.25 0 0 0 13.25 12V9" fill="none" stroke="#bebebe" stroke-width="1.5" stroke-linecap="round"/><path d="M12.2 1.8a1.3 1.3 0 0 1 1.9 1.9L8.5 9.3 6 10l.7-2.5z" fill="#bebebe"/>"##),
    ("settings", r##"<path d="M6.6 1h2.8l.4 1.9a5.2 5.2 0 0 1 1.3.75l1.85-.6 1.4 2.4-1.45 1.3a5.3 5.3 0 0 1 0 1.5l1.45 1.3-1.4 2.4-1.85-.6a5.2 5.2 0 0 1-1.3.75L9.4 15H6.6l-.4-1.9a5.2 5.2 0 0 1-1.3-.75l-1.85.6-1.4-2.4 1.45-1.3a5.3 5.3 0 0 1 0-1.5L1.65 6.45l1.4-2.4 1.85.6a5.2 5.2 0 0 1 1.3-.75zM8 5.6A2.4 2.4 0 1 0 8 10.4 2.4 2.4 0 1 0 8 5.6z" fill="#bebebe" fill-rule="evenodd"/>"##),
    ("speaker", r##"<path d="M2 6h2.5L8 3v10L4.5 10H2z" fill="#bebebe"/><path d="M10.5 5.5a3.5 3.5 0 0 1 0 5M12.2 3.6a6 6 0 0 1 0 8.8" fill="none" stroke="#bebebe" stroke-width="1.4" stroke-linecap="round"/>"##),
    ("speaker-off", r##"<path d="M2 6h2.5L8 3v10L4.5 10H2z" fill="#bebebe"/><path d="M10.5 6l4 4m0-4l-4 4" stroke="#bebebe" stroke-width="1.4" stroke-linecap="round"/>"##),
    ("mic", r##"<rect x="5.5" y="1.5" width="5" height="8.5" rx="2.5" fill="#bebebe"/><path d="M3.5 7.5a4.5 4.5 0 0 0 9 0M8 12v2.5M5.5 14.5h5" fill="none" stroke="#bebebe" stroke-width="1.4" stroke-linecap="round"/>"##),
    ("talk", r##"<path d="M2.5 6.700v2.600M5.250 4.300v7.400M8 1.900v12.200M10.750 4.900v6.200M13.500 6.700v2.600" fill="none" stroke="#bebebe" stroke-width="1.5" stroke-linecap="round"/>"##),
    ("send", r##"<path d="M8 13.5V3M3.5 7.5L8 3l4.5 4.5" fill="none" stroke="#bebebe" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/>"##),
    ("fresh", r##"<path d="M8 2v7.500M4.500 6.500L8 10l3.500-3.500M3 13.250h10" fill="none" stroke="#bebebe" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"/>"##),
    ("stop", r##"<rect x="3.5" y="3.5" width="9" height="9" rx="1.5" fill="#bebebe"/>"##),
    ("play", r##"<path d="M4.5 2.5v11l9-5.5z" fill="#bebebe"/>"##),
    ("pause", r##"<rect x="3.5" y="2.5" width="3" height="11" rx="1" fill="#bebebe"/><rect x="9.5" y="2.5" width="3" height="11" rx="1" fill="#bebebe"/>"##),
    ("down", r##"<path d="M4 6l4 4 4-4" fill="none" stroke="#bebebe" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>"##),
    ("right", r##"<path d="M6 4l4 4-4 4" fill="none" stroke="#bebebe" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>"##),
    ("trash", r##"<path d="M2.5 4h11M6 4V2.5h4V4M4 4l.7 9.3a1 1 0 0 0 1 .9h4.6a1 1 0 0 0 1-.9L12 4" fill="none" stroke="#bebebe" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/>"##),
    ("search", r##"<circle cx="6.8" cy="6.8" r="4.3" fill="none" stroke="#bebebe" stroke-width="1.6"/><path d="M10 10l4 4" stroke="#bebebe" stroke-width="1.8" stroke-linecap="round"/>"##),
    ("image", r##"<rect x="1.75" y="2.75" width="12.5" height="10.5" rx="1.5" fill="none" stroke="#bebebe" stroke-width="1.5"/><path d="M3 12l3.5-4 2.5 2.7 1.8-1.9L13 12z" fill="#bebebe"/><circle cx="10.8" cy="5.8" r="1.2" fill="#bebebe"/>"##),
    ("video", r##"<rect x="1.5" y="3.5" width="9" height="9" rx="1.5" fill="none" stroke="#bebebe" stroke-width="1.5"/><path d="M11 7l3.5-2.2v6.4L11 9z" fill="#bebebe"/>"##),
    ("close", r##"<path d="M4 4l8 8m0-8l-8 8" fill="none" stroke="#bebebe" stroke-width="1.8" stroke-linecap="round"/>"##),
    ("page", r##"<path d="M3.75 1.75h5.5l3 3v9.5h-8.5z" fill="none" stroke="#bebebe" stroke-width="1.5" stroke-linejoin="round"/><path d="M6 8h4M6 10.5h4" stroke="#bebebe" stroke-width="1.3" stroke-linecap="round"/>"##),
    ("pulse", r##"<path d="M1.5 8.5h3l1.8-5 3 9.5 1.9-4.5h3.3" fill="none" stroke="#bebebe" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/>"##),
    ("phone", r##"<rect x="4.25" y="1.25" width="7.5" height="13.5" rx="1.75" fill="none" stroke="#bebebe" stroke-width="1.5"/><path d="M7 12.4h2" stroke="#bebebe" stroke-width="1.4" stroke-linecap="round"/>"##),
    ("computer", r##"<rect x="1.75" y="2.75" width="12.5" height="8.5" rx="1.5" fill="none" stroke="#bebebe" stroke-width="1.5"/><path d="M8 11.5v2M5 13.75h6" stroke="#bebebe" stroke-width="1.5" stroke-linecap="round"/>"##),
    ("wrench", r##"<path d="M13.6 4.4a3.6 3.6 0 0 1-4.9 4.3l-4.6 4.7a1.35 1.35 0 0 1-1.9-1.9l4.7-4.6a3.6 3.6 0 0 1 4.3-4.9L9.3 3.9l.4 2.4 2.4.4z" fill="none" stroke="#bebebe" stroke-width="1.4" stroke-linejoin="round"/>"##),
    ("code", r##"<path d="M5.2 4.5L1.8 8l3.4 3.5M10.8 4.5L14.2 8l-3.4 3.5M9.2 3l-2.4 10" fill="none" stroke="#bebebe" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>"##),
    ("folder", r##"<path d="M1.75 12.25v-8a1 1 0 0 1 1-1h3.3l1.5 1.6h5.7a1 1 0 0 1 1 1v6.4a1 1 0 0 1-1 1H2.75a1 1 0 0 1-1-1z" fill="none" stroke="#bebebe" stroke-width="1.5" stroke-linejoin="round"/>"##),
    ("shield", r##"<path d="M8 1.6l5.2 1.9v4c0 3.3-2.2 5.7-5.2 6.9-3-1.2-5.2-3.6-5.2-6.9v-4z" fill="none" stroke="#bebebe" stroke-width="1.5" stroke-linejoin="round"/><path d="M5.7 7.9l1.7 1.7 3-3.2" fill="none" stroke="#bebebe" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/>"##),
    ("spark", r##"<path d="M8 1.5l1.6 4.9L14.5 8l-4.9 1.6L8 14.5 6.4 9.6 1.5 8l4.9-1.6z" fill="none" stroke="#bebebe" stroke-width="1.4" stroke-linejoin="round"/>"##),
    ("clip", r##"<path d="M12.8 7.2l-5.1 5.1a3 3 0 0 1-4.3-4.3l5.5-5.4a2 2 0 0 1 2.9 2.8l-5.4 5.4a1 1 0 0 1-1.5-1.4l4.6-4.6" fill="none" stroke="#bebebe" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/>"##),
    ("plug", r##"<path d="M5.5 1.75v3M10.5 1.75v3M3.75 4.75h8.5v2.5a4.25 4.25 0 0 1-8.5 0zM8 11.5v3" fill="none" stroke="#bebebe" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>"##),
    ("info", r##"<circle cx="8" cy="8" r="6.25" fill="none" stroke="#bebebe" stroke-width="1.5"/><path d="M8 7.3v3.9" stroke="#bebebe" stroke-width="1.6" stroke-linecap="round"/><circle cx="8" cy="4.9" r="0.95" fill="#bebebe"/>"##),
    ("ok", r##"<path d="M3 8.5l3.2 3.2L13 4.8" fill="none" stroke="#bebebe" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/>"##),
    ("terminal", r##"<rect x="1.5" y="2.5" width="13" height="11" rx="2" fill="none" stroke="#bebebe" stroke-width="1.5"/><path d="M4.5 6l2.2 2-2.2 2M8.3 10.3h3" fill="none" stroke="#bebebe" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/>"##),
    ("pencil", r##"<path d="M10.9 2.6l2.5 2.5-7.6 7.6-3.2.7.7-3.2zM9.2 4.3l2.5 2.5" fill="none" stroke="#bebebe" stroke-width="1.4" stroke-linejoin="round"/>"##),
    ("check", r##"<circle cx="8" cy="8" r="6.25" fill="none" stroke="#bebebe" stroke-width="1.5"/><path d="M5.3 8.2l1.9 1.9 3.6-4" fill="none" stroke="#bebebe" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>"##),
    ("circle", r##"<circle cx="8" cy="8" r="5.75" fill="none" stroke="#bebebe" stroke-width="1.4"/>"##),
    ("now", r##"<circle cx="8" cy="8" r="5.75" fill="none" stroke="#bebebe" stroke-width="1.4"/><circle cx="8" cy="8" r="2.6" fill="#bebebe"/>"##),
    ("list", r##"<path d="M6 4h7.5M6 8h7.5M6 12h7.5" fill="none" stroke="#bebebe" stroke-width="1.5" stroke-linecap="round"/><circle cx="2.8" cy="4" r="1" fill="#bebebe"/><circle cx="2.8" cy="8" r="1" fill="#bebebe"/><circle cx="2.8" cy="12" r="1" fill="#bebebe"/>"##),
    ("globe", r##"<circle cx="8" cy="8" r="6.25" fill="none" stroke="#bebebe" stroke-width="1.4"/><path d="M1.9 8h12.2M8 1.8c2.2 1.7 3.1 3.8 3.1 6.2S10.200 12.500 8 14.200C5.800 12.500 4.900 10.400 4.900 8S5.800 3.500 8 1.800z" fill="none" stroke="#bebebe" stroke-width="1.3" stroke-linejoin="round"/>"##),
    ("mail", r##"<rect x="1.750" y="3.250" width="12.500" height="9.500" rx="1.750" fill="none" stroke="#bebebe" stroke-width="1.4"/><path d="M2.300 4.300L8 8.800l5.700-4.500" fill="none" stroke="#bebebe" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/>"##),
    ("calendar", r##"<rect x="2" y="3" width="12" height="11" rx="1.750" fill="none" stroke="#bebebe" stroke-width="1.4"/><path d="M2.300 6.500h11.400M5.200 1.600v2.700M10.800 1.600v2.700" fill="none" stroke="#bebebe" stroke-width="1.4" stroke-linecap="round"/><circle cx="5.400" cy="9" r="0.900" fill="#bebebe"/><circle cx="8" cy="9" r="0.900" fill="#bebebe"/><circle cx="10.600" cy="9" r="0.900" fill="#bebebe"/><circle cx="5.400" cy="11.600" r="0.900" fill="#bebebe"/>"##),
    ("clock", r##"<circle cx="8" cy="8" r="6.25" fill="none" stroke="#bebebe" stroke-width="1.5"/><path d="M8 4.5V8l2.300 1.500" fill="none" stroke="#bebebe" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>"##),
    ("flag", r##"<path d="M3.500 14V2.500M3.500 3h8.700l-2 2.900 2 2.900H3.500" fill="none" stroke="#bebebe" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>"##),
    ("people", r##"<circle cx="6" cy="5.300" r="2.500" fill="none" stroke="#bebebe" stroke-width="1.4"/><path d="M1.700 13.300c.2-2.600 1.900-4 4.300-4s4.100 1.400 4.300 4" fill="none" stroke="#bebebe" stroke-width="1.4" stroke-linecap="round"/><path d="M10.500 3.100a2.400 2.400 0 0 1 0 4.500M12.200 9.900c1.300.6 2 1.800 2.100 3.400" fill="none" stroke="#bebebe" stroke-width="1.4" stroke-linecap="round"/>"##),
    ("eye", r##"<path d="M1.500 8S4 3.700 8 3.700 14.500 8 14.500 8 12 12.300 8 12.300 1.500 8 1.500 8z" fill="none" stroke="#bebebe" stroke-width="1.4" stroke-linejoin="round"/><circle cx="8" cy="8" r="2" fill="#bebebe"/>"##),
    ("book", r##"<path d="M8 4.200C6.600 3.100 4.600 2.800 2 3v9.500c2.600-.2 4.600.1 6 1.200 1.400-1.100 3.400-1.400 6-1.200V3c-2.600-.2-4.600.1-6 1.200zM8 4.200v9.500" fill="none" stroke="#bebebe" stroke-width="1.4" stroke-linejoin="round"/>"##),
    ("brush", r##"<path d="M13.700 2.300c-2.600.7-5.300 3-6.500 5.300l1.400 1.400c2.300-1.200 4.500-4.100 5.100-6.700z" fill="none" stroke="#bebebe" stroke-width="1.400" stroke-linejoin="round"/><path d="M6.400 8.800c-1.700 0-2.500 1-2.600 2.300-.1 1-.6 1.700-1.600 2.100 2.600.9 5.700.1 5.700-2.900z" fill="#bebebe"/>"##),
    ("key", r##"<circle cx="5" cy="11" r="3" fill="none" stroke="#bebebe" stroke-width="1.5"/><path d="M7.200 8.800L13.500 2.500M11 5l2 2" fill="none" stroke="#bebebe" stroke-width="1.5" stroke-linecap="round"/>"##),
    ("history", r##"<path d="M2.600 5.200A6 6 0 1 1 2 8.500M2.300 2.300v3.100h3.100" fill="none" stroke="#bebebe" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/><path d="M8 5v3.200l2.200 1.300" fill="none" stroke="#bebebe" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/>"##),
    ("undo", r##"<path d="M5.500 2.500L2.500 5.500l3 3M2.800 5.500h6.400a4 4 0 0 1 0 8H5.500" fill="none" stroke="#bebebe" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"/>"##),
    ("bookmark", r##"<path d="M4 2.250h8v11.500l-4-3-4 3z" fill="none" stroke="#bebebe" stroke-width="1.5" stroke-linejoin="round"/>"##),
    ("bell", r##"<path d="M3 11.500c1-1 1.200-2 1.200-4.200a3.800 3.800 0 0 1 7.600 0c0 2.200.2 3.200 1.200 4.200zM6.500 13.700a1.700 1.700 0 0 0 3 0" fill="none" stroke="#bebebe" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/>"##),
    ("question", r##"<path d="M5.300 5.600A2.700 2.700 0 0 1 8 3.200c1.600 0 2.700 1 2.700 2.400 0 2-2.600 2.100-2.600 4" fill="none" stroke="#bebebe" stroke-width="1.700" stroke-linecap="round"/><circle cx="8.100" cy="12.400" r="1.100" fill="#bebebe"/>"##),
    ("warn", r##"<path d="M8 2.200l6.300 11.100H1.700z" fill="none" stroke="#bebebe" stroke-width="1.4" stroke-linejoin="round"/><path d="M8 6.500v3" stroke="#bebebe" stroke-width="1.500" stroke-linecap="round"/><circle cx="8" cy="11.300" r="0.900" fill="#bebebe"/>"##),
    ("copy", r##"<rect x="5.250" y="5.250" width="8.500" height="8.500" rx="1.750" fill="none" stroke="#bebebe" stroke-width="1.4"/><path d="M3.300 10.500A1.500 1.500 0 0 1 2.250 9V3.750a1.500 1.500 0 0 1 1.500-1.500H9a1.500 1.500 0 0 1 1.400 1" fill="none" stroke="#bebebe" stroke-width="1.4" stroke-linecap="round"/>"##),
    ("palette", r##"<path d="M8 1.900a6.100 6.100 0 1 0 0 12.200c1.200 0 1.600-.7 1.400-1.500-.3-1.200.3-2 1.500-2h1.300c1.200 0 1.900-1 1.900-2.300C14.100 4.700 11.500 1.900 8 1.900z" fill="none" stroke="#bebebe" stroke-width="1.4"/><circle cx="5" cy="7.500" r="1" fill="#bebebe"/><circle cx="7.500" cy="4.900" r="1" fill="#bebebe"/><circle cx="10.800" cy="6.200" r="1" fill="#bebebe"/>"##),
];

/// Where they are, in the program itself.
const PLACE: &str = "/chucknorris/icons/";

/// Add the icons to the display's icon theme. Call once, after GTK is up.
/// They come from memory: a full disk has nothing to say about them.
pub fn install() {
    let folder = format!("{PLACE}scalable/actions/");
    let files: Vec<(String, String)> = ICONS.iter().map(|(name, body)| (format!("{folder}chuck-{name}-symbolic.svg"),
        format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16">{body}</svg>"##))).collect();
    match gio::Resource::from_data(&glib::Bytes::from_owned(bundle(&files))) {
        Ok(r) => gio::resources_register(&r),
        Err(e) => eprintln!("chuck: no icons: {e}"),
    }
    if let Some(display) = gdk::Display::default() {
        gtk::IconTheme::for_display(&display).add_resource_path(PLACE);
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

    #[test]
    fn every_icon_is_well_formed_svg() {
        for (name, body) in super::ICONS {
            let svg = format!(r#"<svg xmlns="http://www.w3.org/2000/svg">{body}</svg>"#);
            // balanced tags: each element is self-closed
            assert_eq!(svg.matches('<').count(), svg.matches('>').count(), "{name}");
            assert!(body.matches("/>").count() >= 1, "{name}");
        }
    }
}
