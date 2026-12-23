//! Pictures and files that go with the next message.

use super::*;

/// Open a file with the desktop's app for it.
pub(super) fn launch(p: PathBuf) {
    let f = gtk::gio::File::for_path(&p);
    gtk::FileLauncher::new(Some(&f)).launch(None::<&gtk::Window>, gtk::gio::Cancellable::NONE, move |r| {
        let Err(e) = r else { return };
        // (the window that asks which program was closed)
        if e.matches(gtk::DialogError::Dismissed) || e.matches(gtk::gio::IOErrorEnum::Cancelled) {
            return;
        }
        let name = p.file_name().unwrap_or(p.as_os_str()).to_string_lossy().into_owned();
        let why = if p.exists() { format!("{}.\n\nThere may be no program for it here. Ask Chuck to put one on.", e.message().trim_end_matches('.')) } else { "It isn't there any more.".to_string() };
        let d = adw::AlertDialog::new(Some(&format!("{name} couldn't be opened")), Some(&why));
        d.add_response("ok", "OK");
        d.present(gtk::gio::Application::default().and_downcast::<gtk::Application>().and_then(|a| a.active_window()).as_ref());
    });
}

/// Where pasted screenshots are kept (outside every project).
pub(super) fn pasted_dir() -> PathBuf {
    std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir).join("chuck").join("pasted")
}

pub(super) fn clear_attach(st: &State) {
    while let Some(c) = st.ui.attach.first_child() {
        st.ui.attach.remove(&c);
    }
    st.ui.attach.set_visible(false);
}

/// A picture to go with the next message: saved as PNG, shown above the box you type in.
pub(super) fn attach_texture(shared: &Shared, tex: &gdk::Texture) {
    let dir = pasted_dir();
    let _ = std::fs::create_dir_all(&dir);
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let path = dir.join(format!("paste-{}-{}.png", chuck_sandbox::now_secs() as u64, N.fetch_add(1, Ordering::SeqCst)));
    if let Err(e) = tex.save_to_png(&path) {
        shared.borrow().ui.status.set_label(&chuck_runtime::words::unnumbered(&format!("Couldn't keep that picture: {e}")));
        return;
    }
    attach_file(shared, path);
}

pub(super) fn attach_file(shared: &Shared, path: PathBuf) {
    let mut st = shared.borrow_mut();
    if st.pasted.contains(&path) || st.pasted.len() >= 6 {
        return;
    }
    st.pasted.push(path.clone());
    let chip = gtk::Overlay::new();
    let pic = gtk::Picture::for_filename(&path);
    pic.set_content_fit(gtk::ContentFit::Cover);
    pic.set_size_request(88, 56);
    pic.add_css_class("attach-shot");
    pic.set_tooltip_text(Some(&format!("{} goes with your next message", path.display())));
    chip.set_child(Some(&pic));
    let x = gtk::Button::from_icon_name("chuck-close-symbolic");
    x.add_css_class("attach-x");
    x.set_halign(gtk::Align::End);
    x.set_valign(gtk::Align::Start);
    x.set_tooltip_text(Some("Leave it out"));
    chip.add_overlay(&x);
    let (sh, c2, p2) = (shared.clone(), chip.clone(), path.clone());
    x.connect_clicked(move |_| {
        let mut st = sh.borrow_mut();
        st.pasted.retain(|p| *p != p2);
        st.ui.attach.remove(&c2);
        st.ui.attach.set_visible(!st.pasted.is_empty());
    });
    st.ui.attach.append(&chip);
    st.ui.attach.set_visible(true);
    st.ui.input.grab_focus();
}


/// Files chosen or dropped: a picture goes with the message as one; anything
/// else is named in it, and Chuck reads it where it is.
pub(super) fn add_files(shared: &Shared, paths: &[PathBuf]) -> bool {
    let mut named = Vec::new();
    for p in paths {
        let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if ["png", "jpg", "jpeg", "webp", "gif", "bmp"].contains(&ext.as_str()) {
            // kept as PNG (what the model is sent), whatever it was
            match gdk::Texture::from_filename(p) {
                Ok(tex) => attach_texture(shared, &tex),
                Err(e) => shared.borrow().ui.status.set_label(&chuck_runtime::words::unnumbered(&format!("Couldn't open {}: {e}", p.display()))),
            }
        } else {
            let t = p.display().to_string();
            named.push(if t.contains(' ') { format!("\"{t}\"") } else { t });
        }
    }
    if !named.is_empty() {
        let input = shared.borrow().ui.input.clone();
        let buf = input.buffer();
        let before = buf.text(&buf.start_iter(), &buf.end_iter(), false).trim_end().to_string();
        buf.set_text(&format!("{before}{}{} ", if before.is_empty() { "" } else { " " }, named.join(" ")));
        buf.place_cursor(&buf.end_iter());
        input.grab_focus();
    }
    !paths.is_empty()
}
