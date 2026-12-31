//! The letters Chuck is written in — Inter, and JetBrains Mono for code — come
//! with it, so it looks the same on every computer. They are for Chuck alone:
//! no other program sees them. (What they don't have, like Chinese or emoji,
//! comes from the computer's own fonts.)

#[cfg(unix)]
use std::{ffi::{c_char, c_int, c_void, CString}, os::unix::ffi::OsStrExt};
use std::path::Path;

const FILES: [(&str, &[u8]); 3] = [
    ("InterVariable.ttf", include_bytes!("../fonts/InterVariable.ttf")),
    ("InterVariable-Italic.ttf", include_bytes!("../fonts/InterVariable-Italic.ttf")),
    ("JetBrainsMono.ttf", include_bytes!("../fonts/JetBrainsMono.ttf")),
];

/// Before the first word is drawn. Without them (a full disk) the computer's
/// own fonts have to do.
pub fn bring() {
    let dir = chuck_store::ledger::data_dir().join("fonts");
    if put(&dir).is_err() {
        return;
    }
    // (there Windows draws the letters, and takes these for this program alone)
    #[cfg(windows)]
    for (name, _) in FILES {
        add(&dir.join(name));
    }
    #[cfg(unix)]
    let Ok(at) = CString::new(dir.as_os_str().as_bytes()) else { return };
    // (fontconfig is there with every GTK; asked for by name, it is nothing more to have when Chuck is built)
    #[cfg(unix)]
    unsafe {
        let add = libc::dlsym(libc::RTLD_DEFAULT, c"FcConfigAppFontAddDir".as_ptr());
        if !add.is_null() {
            let add: extern "C" fn(*mut c_void, *const c_char) -> c_int = std::mem::transmute(add);
            add(std::ptr::null_mut(), at.as_ptr());
        }
    }
}

#[cfg(windows)]
fn add(p: &Path) {
    use std::ffi::{c_char, c_int, c_void, CString};
    // (Pango is there with every GTK, and the one for Windows is as new as this)
    extern "C" {
        fn pango_cairo_font_map_get_default() -> *mut c_void;
        fn pango_font_map_add_font_file(map: *mut c_void, name: *const c_char, error: *mut *mut c_void) -> c_int;
    }
    if let Some(name) = p.to_str().and_then(|p| CString::new(p).ok()) {
        // SAFETY: the map is Pango's own, for as long as this program runs; the name ends with a 0; nobody wants to know why not
        unsafe { pango_font_map_add_font_file(pango_cairo_font_map_get_default(), name.as_ptr(), std::ptr::null_mut()) };
    }
}

fn put(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for (name, bytes) in FILES {
        let f = dir.join(name);
        if std::fs::metadata(&f).is_ok_and(|m| m.len() == bytes.len() as u64) {
            continue;
        }
        let half = dir.join(format!(".{name}.{}", std::process::id()));
        if let Err(e) = std::fs::write(&half, bytes).and_then(|()| std::fs::rename(&half, &f)) {
            let _ = std::fs::remove_file(&half);
            return Err(e);
        }
    }
    Ok(())
}
