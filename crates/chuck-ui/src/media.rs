//! Pictures and videos Chat found: a gallery of thumbnails that open their
//! page, and video cards that open in the browser or download with yt-dlp
//! (one video, at most 1080p and 2 GB, into Downloads — and ended with
//! Chuck if it is still going when the window closes).

use crate::chat::{Picture, Video};
use gtk::prelude::*;
use gtk::{gio, glib, pango};
use std::io::{BufRead, BufReader};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub(crate) fn open_uri(uri: &str, w: &impl IsA<gtk::Widget>) {
    let win = w.root().and_downcast::<gtk::Window>();
    gtk::UriLauncher::new(uri).launch(win.as_ref(), None::<&gio::Cancellable>, |_| {});
}

fn caption(text: &str) -> gtk::Label {
    let l = gtk::Label::builder().label(chuck_core::evidence::clip(text, 200)).xalign(0.0).ellipsize(pango::EllipsizeMode::End).max_width_chars(28).build();
    l.add_css_class("gal-cap");
    l
}

/// One alone is worth more room, and is shown whole.
fn whole(path: &Path, w: i32, h: i32) -> gtk::Widget {
    let t = thumb(path, w, h);
    if let Some(p) = t.downcast_ref::<gtk::Picture>().and_then(|t| t.paintable()) {
        let (pw, ph) = (p.intrinsic_width().max(1) as f64, p.intrinsic_height().max(1) as f64);
        // (a small one isn't blown up more than twice)
        let k = (w as f64 / pw).min(h as f64 / ph).min(2.0);
        let (pw, ph) = ((pw * k).max(48.0) as i32, (ph * k).max(48.0) as i32);
        // (a large one gets narrower with a narrow window)
        t.set_size_request(pw.min(300), ph);
        if let Some(p) = t.downcast_ref::<gtk::Picture>() {
            p.set_content_fit(gtk::ContentFit::Contain);
        }
        return adw::Clamp::builder().maximum_size(pw).tightening_threshold(pw).child(&t).build().upcast();
    }
    t.set_size_request(-1, -1);
    t
}

fn thumb(path: &Path, w: i32, h: i32) -> gtk::Widget {
    if path.is_file() {
        let pic = gtk::Picture::for_filename(path);
        pic.set_content_fit(gtk::ContentFit::Cover);
        pic.set_can_shrink(true);
        pic.set_size_request(w, h);
        pic.add_css_class("gal-pic");
        pic.upcast()
    } else {
        let l = gtk::Label::new(Some("picture no longer on disk"));
        l.add_css_class("panel-dim");
        l.set_size_request(w, h);
        l.upcast()
    }
}

/// Keep a copy of a picture where you say. `then` hears where it is now, or why not (nothing when you changed your mind).
pub(crate) fn save_as(from: &Path, name: &str, win: &gtk::Window, then: impl FnOnce(Result<PathBuf, String>) + 'static) {
    let dialog = gtk::FileDialog::builder().title("Save the picture").initial_name(name).modal(true).build();
    if let Some(d) = glib::user_special_dir(glib::UserDirectory::Pictures).filter(|d| d.is_dir()) {
        dialog.set_initial_folder(Some(&gio::File::for_path(d)));
    }
    let from = from.to_path_buf();
    dialog.save(Some(win), gio::Cancellable::NONE, move |to| {
        let Some(p) = to.ok().and_then(|f| f.path()) else { return };
        // (over itself it would be emptied)
        let same = std::fs::canonicalize(&p).is_ok_and(|a| std::fs::canonicalize(&from).is_ok_and(|b| a == b));
        then(if same { Ok(p) } else { std::fs::copy(&from, &p).map(|_| p).map_err(|e| chuck_runtime::words::unnumbered(&e.to_string())) });
    });
}

/// The pictures, side by side; a click shows one as large as the screen.
pub fn gallery(body: &gtk::Box, items: &[Picture]) {
    let one = items.len() == 1;
    let flow = gtk::FlowBox::builder().selection_mode(gtk::SelectionMode::None).homogeneous(true).halign(if one { gtk::Align::Start } else { gtk::Align::Fill })
        .column_spacing(10).row_spacing(10).max_children_per_line(3).min_children_per_line(1).build();
    for it in items {
        let cell = gtk::Box::new(gtk::Orientation::Vertical, 4);
        let btn = gtk::Button::new();
        btn.add_css_class("flat");
        btn.add_css_class("thumb-btn");
        btn.set_child(Some(&if items.len() == 1 { whole(Path::new(&it.path), 420, 320) } else { thumb(Path::new(&it.path), 190, 140) }));
        // a picture Chuck drew has no page it came from
        let own = it.page.is_empty() || it.page.starts_with('/');
        let said = if own {
            Path::new(if it.page.is_empty() { &it.path } else { &it.page }).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()
        } else if it.title.is_empty() { chuck_web::domain(&it.page) } else {
            format!("{} · {}", it.title, chuck_web::domain(&it.page)) };
        crate::viewer::opens(&btn, crate::viewer::About { path: if own && !it.page.is_empty() { &it.page } else { &it.path }.into(), title: said.clone(), page: (!own).then(|| it.page.clone()) });
        if one {
            btn.set_halign(gtk::Align::Start);
        }
        cell.append(&btn);
        cell.append(&caption(&said));
        flow.insert(&cell, -1);
    }
    body.append(&flow);
}

/// Where downloads go: the user's Downloads folder.
pub fn downloads() -> PathBuf {
    glib::user_special_dir(glib::UserDirectory::Downloads)
        .unwrap_or_else(|| glib::home_dir().join("Downloads"))
}

pub fn ytdlp() -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|p| std::env::split_paths(&p).map(|d| d.join("yt-dlp")).find(|p| p.is_file()))
}

/// Download one video with yt-dlp, on its own thread; progress lines and
/// the end come back through `tx` (Ok(path) or Err(why)).
pub fn download(url: &str, proxy: Option<String>, tx: std::sync::mpsc::Sender<Result<String, String>>, progress: std::sync::mpsc::Sender<String>) {
    let Some(bin) = ytdlp() else {
        let _ = tx.send(Err(format!("yt-dlp isn't installed: {}", chuck_tools::packages::how("yt-dlp"))));
        return;
    };
    let dir = downloads();
    let url = url.to_string();
    std::thread::Builder::new().name("yt-dlp".into()).spawn(move || {
        let _ = std::fs::create_dir_all(&dir);
        let mut c = Command::new(bin);
        chuck_tools::tag(&mut c);
        c.args(["--no-playlist", "--max-filesize", "2G", "-f", "bv*[height<=1080]+ba/b[height<=1080]/b", "--trim-filenames",
                "150", "--newline", "--print", "after_move:filepath", "-o"])
            .arg(dir.join("%(title)s.%(ext)s"));
        if let Some(p) = proxy.filter(|p| !p.trim().is_empty()) {
            c.args(["--proxy", p.trim()]);
        }
        c.arg("--").arg(&url).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        unsafe {
            c.pre_exec(|| {
                libc::setsid();
                #[cfg(target_os = "linux")]
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                Ok(())
            });
        }
        let mut child = match c.spawn() {
            Ok(ch) => ch,
            Err(e) => {
                let _ = tx.send(Err(e.to_string()));
                return;
            }
        };
        let _guard = chuck_tools::Service::register(child.id() as i32);
        let err = child.stderr.take();
        let errs = std::thread::spawn(move || err.map(|e| BufReader::new(e).lines().map_while(Result::ok).collect::<Vec<_>>())
            .unwrap_or_default());
        let mut saved = None;
        if let Some(out) = child.stdout.take() {
            for l in BufReader::new(out).lines().map_while(Result::ok) {
                if l.starts_with('/') && Path::new(&l).is_file() {
                    saved = Some(l);
                } else if l.contains("[download]") && l.contains('%') {
                    let _ = progress.send(l.trim_start_matches("[download]").trim().to_string());
                }
            }
        }
        let ok = child.wait().is_ok_and(|s| s.success());
        let errs = errs.join().unwrap_or_default();
        let _ = tx.send(match (ok, saved) {
            (true, Some(p)) => Ok(p),
            (true, None) => Ok(dir.display().to_string()),
            _ => Err(errs.iter().rev().find(|l| l.contains("ERROR")).cloned()
                .unwrap_or_else(|| errs.last().cloned().unwrap_or_else(|| "yt-dlp failed".into()))),
        });
    }).ok();
}

/// One card per video: its poster, title and length, Open and Download.
pub fn videos(body: &gtk::Box, items: &[Video], proxy: Option<String>) {
    for v in items {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        row.add_css_class("video-row");
        if let Some(t) = &v.thumb {
            row.append(&thumb(Path::new(t), 160, 90));
        }
        let col = gtk::Box::new(gtk::Orientation::Vertical, 4);
        col.set_hexpand(true);
        col.append(&crate::label(&chuck_core::evidence::clip(if v.title.is_empty() { &v.url } else { &v.title }, 200), &["video-title"]));
        let meta = gtk::Label::builder().label(chuck_core::evidence::clip(&format!("{}{}", chuck_web::domain(&v.url),
                                                       v.length.as_ref().map(|l| format!(" · {l}")).unwrap_or_default()), 200))
            .xalign(0.0).ellipsize(pango::EllipsizeMode::End).build();
        meta.add_css_class("panel-dim");
        col.append(&meta);
        let btns = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        let open = gtk::Button::with_label("Open");
        open.add_css_class("pill-sm");
        let u = v.url.clone();
        open.connect_clicked(move |b| open_uri(&u, b));
        btns.append(&open);
        let dl = gtk::Button::with_label("Download");
        dl.add_css_class("pill-sm");
        let status = gtk::Label::new(None);
        status.add_css_class("panel-dim");
        status.set_ellipsize(pango::EllipsizeMode::Middle);
        if ytdlp().is_none() {
            // (asked to download it, Chuck gets yt-dlp itself)
            dl.set_visible(false);
        } else {
            dl.set_tooltip_text(Some(&format!("One video, at most 1080p and 2 GB, into {}", downloads().display())));
        }
        let (u, st, p) = (v.url.clone(), status.clone(), proxy.clone());
        dl.connect_clicked(move |b| {
            b.set_sensitive(false);
            st.set_label("starting…");
            let (tx, rx) = std::sync::mpsc::channel();
            let (ptx, prx) = std::sync::mpsc::channel();
            download(&u, p.clone(), tx, ptx);
            let (st, b) = (st.clone(), b.clone());
            glib::timeout_add_local(std::time::Duration::from_millis(250), move || {
                if let Some(last) = prx.try_iter().last() {
                    st.set_label(&last);
                }
                match rx.try_recv() {
                    Ok(Ok(path)) => {
                        st.set_label(&format!("saved: {path}"));
                        st.set_tooltip_text(Some(&path));
                        glib::ControlFlow::Break
                    }
                    Ok(Err(e)) => {
                        st.set_label(&format!("failed: {e}"));
                        b.set_sensitive(true);
                        glib::ControlFlow::Break
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
                    Err(_) => glib::ControlFlow::Break,
                }
            });
        });
        btns.append(&dl);
        btns.append(&status);
        col.append(&btns);
        row.append(&col);
        body.append(&row);
    }
}
