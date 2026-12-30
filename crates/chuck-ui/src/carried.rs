//! Where a computer has no GTK, one that is too old, or another C library, Chuck comes with its own
//! (tools/portable.sh): a folder with GTK and everything it needs. This says so to GTK, and to nobody else: what
//! Chuck starts finds the computer as it is.

use std::ffi::{c_void, CStr, OsStr, OsString};
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;

/// What was set before, by name.
pub struct Before(Vec<(&'static str, Option<OsString>)>);

/// The folder GTK came from, if it is one that came with Chuck.
pub fn lib() -> Option<PathBuf> {
    // SAFETY: a name asked for, and where it is from; both answer with something that stays.
    let of = unsafe {
        let at = libc::dlsym(libc::RTLD_DEFAULT, c"gtk_init_check".as_ptr());
        let mut i: libc::Dl_info = std::mem::zeroed();
        if at.is_null() || libc::dladdr(at.cast::<c_void>(), &mut i) == 0 || i.dli_fname.is_null() {
            return None;
        }
        PathBuf::from(OsStr::from_bytes(CStr::from_ptr(i.dli_fname).to_bytes()))
    };
    of.parent().filter(|d| d.join("loaders.cache").is_file()).map(PathBuf::from)
}

/// Before anything of GTK is used.
pub fn begin() -> Before {
    // (through the graphics card, which is what GTK takes by itself on a Mac, the window opened and stayed black where that was
    // tried: `GSK_RENDERER=gl` has it that way all the same)
    #[cfg(target_os = "macos")]
    if std::env::var_os("GSK_RENDERER").is_none() { std::env::set_var("GSK_RENDERER", "cairo") }
    let Some(lib) = lib() else { return Before(Vec::new()) };
    let none = lib.join("none");
    #[cfg(target_os = "macos")]
    if let Some(set) = in_an_app(&lib) {
        return Before(set.into_iter().map(|(k, v)| (k, put(k, v))).collect());
    }
    let mut set: Vec<(&'static str, Option<OsString>)> = vec![
        ("GDK_PIXBUF_MODULE_FILE", Some(lib.join("loaders.cache").into())),
        ("GSETTINGS_SCHEMA_DIR", Some(lib.join("schemas").into())),
        ("GTK_PATH", Some(lib.join("gtk").into())),
        // (modules that are the computer's own were made for another GTK)
        ("GTK_EXE_PREFIX", Some(none.clone().into())),
        ("GIO_MODULE_DIR", Some(none.into())),
        ("GIO_EXTRA_MODULES", None),
        ("GTK_MODULES", None),
    ];
    // (the drivers of the graphics card were made for the computer's own C library: drawn without them)
    if std::env::var_os("GSK_RENDERER").is_none() {
        set.push(("GSK_RENDERER", Some("cairo".into())));
    }
    if !["/etc/fonts/fonts.conf", "/run/current-system/sw/etc/fonts/fonts.conf"].iter().any(|f| std::path::Path::new(f).exists()) && std::env::var_os("FONTCONFIG_FILE").is_none() {
        set.push(("FONTCONFIG_FILE", Some(lib.join("fonts.conf").into())));
    }
    // (a language this C library finds no files for)
    // SAFETY: nothing else runs yet.
    if unsafe { libc::setlocale(libc::LC_ALL, c"".as_ptr()) }.is_null() {
        set.extend([("LC_ALL", Some("C.UTF-8".into())), ("LOCPATH", Some(lib.join("locale").into()))]);
    }
    Before(set.into_iter().map(|(k, v)| (k, put(k, v))).collect())
}

/// In Chuck.app: the same, without what is only so on Linux.
#[cfg(target_os = "macos")]
fn in_an_app(lib: &std::path::Path) -> Option<Vec<(&'static str, Option<OsString>)>> {
    let none = lib.join("none");
    // (where the app is now, it says itself: it can be moved)
    let cache = std::fs::read_to_string(lib.join("loaders.cache")).ok()?.replace("@LIB@", &lib.to_string_lossy());
    let at = chuck_store::ledger::data_dir().join("loaders.cache");
    let _ = std::fs::create_dir_all(at.parent()?);
    if std::fs::read_to_string(&at).ok().as_deref() != Some(&cache) { std::fs::write(&at, cache).ok()?; }
    let share = lib.parent()?.join("Resources/share");
    Some(vec![("GDK_PIXBUF_MODULE_FILE", Some(at.into())), ("GSETTINGS_SCHEMA_DIR", Some(lib.join("schemas").into())), ("GTK_EXE_PREFIX", Some(none.clone().into())),
        ("GTK_DATA_PREFIX", Some(share.parent()?.into())), ("XDG_DATA_DIRS", Some(share.into())), ("GIO_MODULE_DIR", Some(none.into())), ("GIO_EXTRA_MODULES", None), ("GTK_MODULES", None), ("GTK_PATH", None), ("FONTCONFIG_FILE", Some(lib.join("fonts.conf").into()))])
}

fn put(k: &str, v: Option<OsString>) -> Option<OsString> {
    let old = std::env::var_os(k);
    match v {
        Some(v) => std::env::set_var(k, v),
        None => std::env::remove_var(k),
    }
    old
}

/// GTK is up: it has looked at all of it once, and doesn't again. Then it is as it was.
pub fn end(b: Before) {
    use gtk::{glib, prelude::*};
    if b.0.is_empty() {
        return;
    }
    // (which file is what kind of thing: the computer's own list first, where it has one)
    if let Some(own) = lib() {
        let all = std::iter::once(glib::user_data_dir()).chain(glib::system_data_dirs()).map(|d| d.join("mime")).chain([own.join("mime")]);
        let all: Vec<String> = all.map(|d| d.to_string_lossy().into_owned()).collect();
        gtk::gio::functions::content_type_set_mime_dirs(&all.iter().map(String::as_str).collect::<Vec<_>>());
    }
    let _ = gtk::gdk_pixbuf::Pixbuf::formats();
    let _ = gtk::gio::SettingsSchemaSource::default();
    // (how a window is drawn is settled when there is the first one)
    let w = gtk::Window::new();
    WidgetExt::realize(&w);
    w.destroy();
    for (k, v) in b.0 {
        put(k, v);
    }
}
