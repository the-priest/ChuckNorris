//! Chuck's own icons. Every button's icon ships with the app, so the window
//! looks the same whatever icon theme the desktop uses (a theme without a
//! symbolic icon draws an empty square). Each is one filled outline, drawn
//! by the window itself in the colour of the text around it: no file, no
//! icon theme. GTK's theme loads icons on another thread and keeps the last
//! hundred it was asked for; when one is let go of there while the window
//! asks for it again, the program ends (up to 4.24 at least).
//!
//! An icon may stand on a tile: a squircle, whose edge bends all the way
//! round, where a style sheet only knows squares with quarter circles for
//! corners. The style sheet gives the tile its colour under the name
//! "success" (`-gtk-icon-palette`).

use crate::outlines::ICONS;
use gtk::subclass::prelude::*;
use gtk::{gdk, gio, glib, graphene, gsk, prelude::*};
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;

mod drawn {
    use super::*;

    /// One outline, filled, and how much of its tile it takes (0: no tile).
    #[derive(Default)]
    pub struct Outline(pub OnceCell<gsk::Path>, pub Cell<f32>);

    #[glib::object_subclass]
    impl ObjectSubclass for Outline {
        const NAME: &'static str = "ChuckOutline";
        type Type = super::Outline;
        type Interfaces = (gdk::Paintable, gtk::SymbolicPaintable);
    }

    impl ObjectImpl for Outline {}

    impl PaintableImpl for Outline {
        fn flags(&self) -> gdk::PaintableFlags {
            gdk::PaintableFlags::SIZE | gdk::PaintableFlags::CONTENTS
        }

        fn intrinsic_width(&self) -> i32 {
            16
        }

        fn intrinsic_height(&self) -> i32 {
            16
        }

        fn snapshot(&self, snapshot: &gdk::Snapshot, width: f64, height: f64) {
            self.snapshot_symbolic(snapshot, width, height, &[gdk::RGBA::new(0.5, 0.5, 0.5, 1.0)]);
        }
    }

    impl SymbolicPaintableImpl for Outline {
        fn snapshot_symbolic(&self, snapshot: &gdk::Snapshot, width: f64, height: f64, colors: &[gdk::RGBA]) {
            let (Some(path), Some(color), Some(s)) = (self.0.get(), colors.first(), snapshot.downcast_ref::<gtk::Snapshot>()) else { return };
            let (side, part) = (width.min(height) as f32, self.1.get());
            if let Some(tile) = colors.get(3).filter(|c| part > 0.0 && c.alpha() > 0.0) {
                s.save();
                s.translate(&graphene::Point::new(width as f32 / 2.0, height as f32 / 2.0));
                s.scale(side / 2.0, side / 2.0);
                s.push_fill(&super::squircle(), gsk::FillRule::Winding);
                // (a touch of light from above)
                let lit = |by: f32| gdk::RGBA::new((tile.red() + by).clamp(0.0, 1.0), (tile.green() + by).clamp(0.0, 1.0), (tile.blue() + by).clamp(0.0, 1.0), tile.alpha());
                let by = if tile.alpha() < 1.0 { 0.0 } else { 0.045 };
                s.append_linear_gradient(&graphene::Rect::new(-1.0, -1.0, 2.0, 2.0), &graphene::Point::new(0.0, -1.0), &graphene::Point::new(0.0, 1.0),
                                         &[gsk::ColorStop::new(0.0, lit(by)), gsk::ColorStop::new(1.0, lit(-by))]);
                s.pop();
                s.restore();
            }
            s.save();
            // (as large as fits, in the middle)
            let by = side * if part > 0.0 { part } else { 1.0 } / 16.0;
            s.translate(&graphene::Point::new((width as f32 - 16.0 * by) / 2.0, (height as f32 - 16.0 * by) / 2.0));
            s.scale(by, by);
            s.append_fill(path, gsk::FillRule::Winding, color);
            s.restore();
        }
    }
}

glib::wrapper! {
    pub struct Outline(ObjectSubclass<drawn::Outline>) @implements gdk::Paintable, gtk::SymbolicPaintable;
}

/// The icon of that name ("trash"), one for every place it is in.
/// `part`: how much of its tile it takes, 0 when it has none.
fn outline(name: &str, part: f32) -> Outline {
    thread_local!(static MADE: RefCell<HashMap<(&'static str, u32), Outline>> = RefCell::default());
    let (name, d) = ICONS.iter().find(|i| i.0 == name).unwrap_or(&ICONS[0]);
    MADE.with_borrow_mut(|m| m.entry((name, part.to_bits())).or_insert_with(|| {
        let o: Outline = glib::Object::new();
        let _ = o.imp().0.set(gsk::Path::parse(d).expect("an outline that can be read"));
        o.imp().1.set(part);
        o
    }).clone())
}

/// A squircle about the middle, from -1 to 1: x⁴ + y⁴ = 1.
fn squircle() -> gsk::Path {
    thread_local!(static MADE: gsk::Path = {
        let b = gsk::PathBuilder::new();
        for i in 0..160 {
            let (sin, cos) = (i as f32 / 160.0 * std::f32::consts::TAU).sin_cos();
            let on = |v: f32| v.signum() * v.abs().sqrt();
            if i == 0 { b.move_to(on(cos), on(sin)) } else { b.line_to(on(cos), on(sin)) }
        }
        b.close();
        b.to_path()
    });
    MADE.with(Clone::clone)
}

/// A picture of the icon of that name.
pub fn image(name: &str) -> gtk::Image {
    // (GTK 4.14 draws it as large as the room it is given)
    let i = gtk::Image::builder().halign(gtk::Align::Center).valign(gtk::Align::Center).build();
    show(&i, name);
    i
}

/// The same on a tile, of which it takes that `part`: 16 of 36 pixels, say.
pub fn tile(name: &str, part: f32) -> gtk::Image {
    let i = image(name);
    i.set_paintable(Some(&outline(name, part)));
    i
}

/// This picture shows that icon from now on.
pub fn show(i: &gtk::Image, name: &str) {
    // (its name is for whoever has to find it: a test)
    let named = format!("chuck-{name}");
    if i.widget_name() != named {
        // (on its tile, if it is on one)
        let part = i.paintable().and_downcast::<Outline>().map_or(0.0, |o| o.imp().1.get());
        i.set_paintable(Some(&outline(name, part)));
        i.set_widget_name(&named);
    }
}

/// What GTK calls its own icons in rows, fields and lists, and which of these stands there instead.
const THEIRS: &[(&str, &str)] = &[
    ("pan-down-symbolic", "down"), ("go-down-symbolic", "down"), ("adw-expander-arrow-symbolic", "up"), ("go-next-symbolic", "right"),
    ("document-edit-symbolic", "pencil"), ("adw-entry-apply-symbolic", "ok"), ("object-select-symbolic", "ok"),
    ("view-reveal-symbolic", "eye"), ("view-conceal-symbolic", "eye-off"), ("adw-external-link-symbolic", "right"),
    ("system-search-symbolic", "search"), ("edit-find-symbolic", "search"), ("edit-clear-symbolic", "close"),
    ("value-increase-symbolic", "plus"), ("list-add-symbolic", "plus"), ("value-decrease-symbolic", "minus"), ("list-remove-symbolic", "minus"),
];

/// GTK's own icons give way to these wherever one is about to be seen: all are drawn by one hand then. It sets them again
/// as it likes (the eye of a password, open and shut): that is seen to as well.
fn own_all() {
    use glib::{ffi, gobject_ffi, translate::*};
    fn ours(i: &gtk::Image) {
        if let Some((_, name)) = i.icon_name().and_then(|n| THEIRS.iter().find(|t| t.0 == n)) {
            i.set_widget_name("");
            show(i, name);
            // (GTK 4.14 draws it as large as the room it is given)
            if i.halign() == gtk::Align::Fill {
                i.set_halign(gtk::Align::Center);
            }
            if i.valign() == gtk::Align::Fill {
                i.set_valign(gtk::Align::Center);
            }
        }
    }
    unsafe extern "C" fn shown(_: *mut gobject_ffi::GSignalInvocationHint, n: u32, v: *const gobject_ffi::GValue, _: ffi::gpointer) -> ffi::gboolean {
        // SAFETY: the first value of a signal is what it came from, and it lives until the signal is through
        let of = (n > 0).then(|| unsafe { &*(v as *const glib::Value) }.get::<gtk::Widget>().ok()).flatten();
        if let Some(i) = of.and_downcast::<gtk::Image>().filter(|i| i.icon_name().is_some_and(|n| THEIRS.iter().any(|t| t.0 == n))) {
            ours(&i);
            i.connect_icon_name_notify(ours);
        }
        true.into_glib()
    }
    // (its signals are known once there was one)
    let _ = gtk::Image::new();
    // SAFETY: "map" is a signal of every widget, and the hook is a plain function
    unsafe {
        let map = gobject_ffi::g_signal_lookup(c"map".as_ptr(), gtk::Widget::static_type().into_glib());
        gobject_ffi::g_signal_add_emission_hook(map, 0, Some(shown), std::ptr::null_mut(), None);
    }
}

/// A button with nothing but an icon on it.
pub fn button(name: &str) -> gtk::Button {
    let b = gtk::Button::new();
    on(&b, name);
    b
}

/// The same on a tile.
pub fn tile_button(name: &str, part: f32) -> gtk::Button {
    let b = gtk::Button::builder().child(&tile(name, part)).build();
    b.add_css_class("image-button");
    b.add_css_class("tile");
    b
}

/// The button has this icon on it from now on.
pub fn on(b: &(impl IsA<gtk::Button> + IsA<gtk::Widget>), name: &str) {
    match b.child().and_downcast::<gtk::Image>() {
        Some(i) => show(&i, name),
        None => {
            b.set_child(Some(&image(name)));
            b.add_css_class("image-button");
        }
    }
}

/// Where those are that the style sheet names, in the program itself.
const PLACE: &str = "/chucknorris/icons/";
const IN_STYLE: &[&str] = &["right", "down"];

/// Give the style sheet its icons (the arrows of what folds and of what opens
/// a menu are GTK's own widgets). Call once, after GTK is up.
/// They come from memory: a full disk has nothing to say about them.
pub fn install() {
    let folder = format!("{PLACE}scalable/actions/");
    let files: Vec<(String, String)> = ICONS.iter().filter(|i| IN_STYLE.contains(&i.0)).map(|(name, outline)| (format!("{folder}chuck-{name}-symbolic.svg"),
        format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><path d="{outline}" fill="#bebebe"/></svg>"##))).collect();
    match gio::Resource::from_data(&glib::Bytes::from_owned(bundle(&files))) {
        Ok(r) => gio::resources_register(&r),
        Err(e) => chuck_store::crashlog::record("icons", &format!("no icons: {e}")),
    }
    if let Some(display) = gdk::Display::default() {
        gtk::IconTheme::for_display(&display).add_resource_path(PLACE);
    }
    // the arrows, marks and window buttons GTK adds itself: in its own shapes, not in those of each desktop's theme
    if let Some(all) = gtk::Settings::default() {
        all.set_gtk_icon_theme_name(Some("Adwaita"));
    }
    own_all();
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

    /// An icon that isn't there would be another one.
    #[test]
    fn every_icon_the_window_asks_for_is_there() {
        fn files(d: &std::path::Path, all: &mut String) {
            for e in std::fs::read_dir(d).unwrap().flatten() {
                match e.path() {
                    p if p.is_dir() => files(&p, all),
                    p if p.extension().is_some_and(|x| x == "rs") => all.push_str(&std::fs::read_to_string(p).unwrap()),
                    _ => {}
                }
            }
        }
        let mut all = String::new();
        files(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut all);
        let named = regex::Regex::new(r#"icons::(?:image|button|tile|tile_button)\("([a-z-]+)"|icons::(?:show|on)\([^;\n"]*"([a-z-]+)"(?: \} else \{ "([a-z-]+)")?|icons::(?:image|button)\(if [^;\n"]*"([a-z-]+)" \} else \{ "([a-z-]+)""#).unwrap();
        let asked: Vec<&str> = named.captures_iter(&all).flat_map(|c| c.iter().skip(1).flatten().map(|m| m.as_str()).collect::<Vec<_>>()).collect();
        let gone: Vec<&&str> = asked.iter().filter(|n| !super::ICONS.iter().any(|i| i.0 == **n)).collect();
        assert!(asked.len() > 35 && gone.is_empty(), "{} {gone:?}", asked.len());
        let style = regex::Regex::new(r#"icontheme\("([a-z-]+)"\)"#).unwrap();
        for c in style.captures_iter(&all) {
            assert!(super::IN_STYLE.iter().any(|n| c[1] == format!("chuck-{n}-symbolic")), "{}", &c[1]);
        }
        assert!(!all.replace("from_icon_name\\", "").contains(concat!("from_icon", "_name")), "GTK's icon theme isn't asked for icons");
    }
}
