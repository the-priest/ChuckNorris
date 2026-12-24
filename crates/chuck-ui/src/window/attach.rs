//! Pictures and files that go with the next message.

use super::*;

/// Open a file with the desktop's app for it.
pub(crate) fn launch(p: PathBuf) {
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

/// How many pictures go with one message.
const MOST: usize = 8;

/// A new name for a picture that has none.
fn new_name() -> PathBuf {
    let dir = pasted_dir();
    let _ = std::fs::create_dir_all(&dir);
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    dir.join(format!("paste-{}-{}.png", chuck_sandbox::now_secs() as u64, N.fetch_add(1, Ordering::SeqCst)))
}

/// A picture to go with the next message: shown above the box you type in at once, and kept as PNG (what the model is
/// sent) beside that. A message sent meanwhile waits for it.
pub(super) fn attach_texture(shared: &Shared, tex: &gdk::Texture) {
    attach_named(shared, tex, None);
}

fn attach_named(shared: &Shared, tex: &gdk::Texture, name: Option<String>) {
    let path = new_name();
    let coming = shared.borrow().coming.clone();
    attach(shared, path.clone(), Some(tex), name);
    coming.set(coming.get() + 1);
    let (sh, tex) = (shared.clone(), tex.clone());
    crate::beside(move || (tex.save_to_png(&path), path), move |(r, path)| {
        coming.set(coming.get() - 1);
        if let Err(e) = r {
            leave_out(&sh, &path);
            sh.borrow().toast(&chuck_runtime::words::unnumbered(&format!("Couldn't keep that picture: {e}")));
        }
    });
}

/// The picture isn't to go with the message.
fn leave_out(shared: &Shared, path: &Path) {
    let mut st = shared.borrow_mut();
    st.pasted.retain(|p| p != path);
    let chip = std::iter::successors(st.ui.attach.first_child(), |c| c.next_sibling()).find(|c| Path::new(c.widget_name().as_str()) == path);
    if let Some(c) = chip {
        st.ui.attach.remove(&c);
    }
    st.ui.attach.set_visible(!st.pasted.is_empty());
}

/// Is a picture on the clipboard, or are files?
pub(super) fn more_than_words(cb: &gdk::Clipboard) -> bool {
    let f = cb.formats();
    f.contains_type(gdk::Texture::static_type()) || f.contains_type(gdk::FileList::static_type())
}

/// What was copied elsewhere goes into the message: files as files, a picture as one, words as words.
pub(super) fn paste(shared: &Shared, cb: &gdk::Clipboard) {
    let (sh, cb) = (shared.clone(), cb.clone());
    glib::spawn_future_local(async move {
        let f = cb.formats();
        // (a file manager's copy says where the files are; so do links, which are no files)
        if f.contains_type(gdk::FileList::static_type()) {
            let files = cb.read_value_future(gdk::FileList::static_type(), glib::Priority::DEFAULT).await.ok().and_then(|v| v.get::<gdk::FileList>().ok());
            let paths: Vec<PathBuf> = files.map(|l| l.files().iter().filter_map(|f| f.path()).filter(|p| p.exists()).collect()).unwrap_or_default();
            if !paths.is_empty() {
                return void(add_files(&sh, &paths));
            }
        }
        // (cells of a spreadsheet come as words and as a picture of them: the words are meant. A picture from a web
        // page brings its address along)
        let words = if f.contains_type(String::static_type()) { cb.read_text_future().await.ok().flatten().unwrap_or_default() } else { Default::default() };
        let address = !words.trim().contains(char::is_whitespace) && ["http:", "https:", "file:", "data:", "blob:"].iter().any(|a| words.trim_start().starts_with(a));
        if f.contains_type(gdk::Texture::static_type()) && (words.trim().is_empty() || address) {
            match cb.read_texture_future().await {
                Ok(Some(tex)) => return attach_texture(&sh, &tex),
                Err(e) if words.is_empty() => return sh.borrow().toast(&chuck_runtime::words::unnumbered(&format!("That picture couldn't be pasted: {e}"))),
                _ => {}
            }
        }
        let input = sh.borrow().ui.input.clone();
        let buf = input.buffer();
        buf.begin_user_action();
        buf.delete_selection(true, true);
        buf.insert_interactive_at_cursor(&words, true);
        buf.end_user_action();
        input.scroll_mark_onscreen(&buf.get_insert());
    });
}

fn void<T>(_: T) {}

/// Pictures that went with a message: one as large as it is good to look at, several side by side. They are read
/// beside the window, and their room is there from the first moment on.
pub(super) fn sent(paths: &[String]) -> crate::wrap::Wrap {
    let all = crate::wrap::Wrap::new(6, true);
    all.add_css_class("user-row");
    let one = paths.len() == 1;
    for p in paths {
        let pic = gtk::Picture::new();
        let size = gtk::gdk_pixbuf::Pixbuf::file_info(p).map(|(_, w, h)| (w.max(1) as f64, h.max(1) as f64));
        let (w, h) = match size.filter(|_| one) {
            Some((w, h)) => {
                let k = (340.0 / w).min(260.0 / h).min(1.0);
                ((w * k).max(72.0) as i32, (h * k).max(48.0) as i32)
            }
            None => (168, 112),
        };
        pic.set_content_fit(gtk::ContentFit::Cover);
        pic.set_size_request(w, h);
        pic.add_css_class("pasted-shot");
        let b = gtk::Button::builder().child(&pic).build();
        b.add_css_class("flat");
        b.add_css_class("pasted-btn");
        let name = Path::new(p).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        // (one from the clipboard has a name nobody gave it)
        crate::viewer::opens(&b, crate::viewer::About { path: p.into(), title: if name.starts_with("paste-") { "A picture you added".into() } else { name }, page: None });
        let file = p.clone();
        crate::beside(move || gdk::Texture::from_filename(file).ok(), move |t| {
            match t {
                Some(t) => pic.set_paintable(Some(&t)),
                None => pic.set_alternative_text(Some("This picture is no longer there")),
            }
            pic.add_css_class("came");
        });
        all.append(&b);
    }
    all
}

/// A picture that is in a file already.
pub(super) fn attach_file(shared: &Shared, path: PathBuf) {
    attach(shared, path, None, None);
}

pub(super) fn attach(shared: &Shared, path: PathBuf, tex: Option<&gdk::Texture>, name: Option<String>) {
    let mut st = shared.borrow_mut();
    if st.pasted.contains(&path) {
        return;
    }
    if st.pasted.len() >= MOST {
        return st.toast(&format!("No more than {MOST} pictures go with one message"));
    }
    st.pasted.push(path.clone());
    let chip = gtk::Overlay::new();
    chip.set_widget_name(&path.to_string_lossy());
    let pic = match tex { Some(t) => gtk::Picture::for_paintable(t), None => gtk::Picture::for_filename(&path) };
    pic.set_content_fit(gtk::ContentFit::Cover);
    pic.set_size_request(104, 72);
    pic.add_css_class("attach-shot");
    let open = gtk::Button::builder().child(&pic).build();
    open.add_css_class("flat");
    open.add_css_class("pasted-btn");
    let name = name.or_else(|| path.file_name().map(|n| n.to_string_lossy().into_owned())).filter(|n| !n.starts_with("paste-")).unwrap_or_else(|| "From the clipboard".into());
    open.set_tooltip_text(Some(&format!("{name}: goes with your next message")));
    crate::viewer::opens(&open, crate::viewer::About { path: path.clone(), title: name, page: None });
    chip.set_child(Some(&open));
    let x = crate::icons::tile_button("close", 0.6);
    x.add_css_class("attach-x");
    x.set_halign(gtk::Align::End);
    x.set_valign(gtk::Align::Start);
    x.set_tooltip_text(Some("Leave it out"));
    chip.add_overlay(&x);
    let (sh, p2) = (shared.clone(), path.clone());
    x.connect_clicked(move |_| {
        leave_out(&sh, &p2);
        sh.borrow().ui.input.grab_focus();
    });
    st.ui.attach.append(&chip);
    st.ui.attach.set_visible(true);
    chip.add_css_class("just-in");
    st.ui.input.grab_focus();
}


/// Files chosen or dropped: a picture goes with the message as one; anything
/// else is named in it, and Chuck reads it where it is.
pub(super) fn add_files(shared: &Shared, paths: &[PathBuf]) -> bool {
    let (mut named, mut pics) = (Vec::new(), Vec::new());
    for p in paths {
        let ext = p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if ["png", "jpg", "jpeg", "webp", "gif", "bmp"].contains(&ext.as_str()) {
            pics.push(p.clone());
        } else {
            named.push(chuck_tools::named::called(&shared.borrow().folder, p));
        }
    }
    if !pics.is_empty() {
        // (a photo takes a moment to be read; more than fit aren't)
        let coming = shared.borrow().coming.clone();
        coming.set(coming.get() + 1);
        pics.truncate(MOST + 1);
        let sh = shared.clone();
        crate::beside(move || pics.into_iter().map(|p| (gdk::Texture::from_filename(&p), p)).collect::<Vec<_>>(), move |read| {
            coming.set(coming.get() - 1);
            for (r, p) in read {
                let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                match r {
                    Ok(tex) => attach_named(&sh, &tex, Some(name)),
                    Err(e) => sh.borrow().toast(&chuck_runtime::words::unnumbered(&format!("{name} couldn't be opened: {e}"))),
                }
            }
        });
    }
    if !named.is_empty() {
        let input = shared.borrow().ui.input.clone();
        let buf = input.buffer();
        // (where the cursor is, with a space on either side; Ctrl+Z takes it back)
        buf.begin_user_action();
        buf.delete_selection(true, true);
        let at = buf.iter_at_offset(buf.cursor_position());
        let mut left = at;
        let (left, right) = (left.backward_char() && !left.char().is_whitespace(), at.is_end() || !at.char().is_whitespace());
        buf.insert_at_cursor(&format!("{}{}{}", if left { " " } else { "" }, named.join(" "), if right { " " } else { "" }));
        buf.end_user_action();
        input.grab_focus();
    }
    !paths.is_empty()
}
