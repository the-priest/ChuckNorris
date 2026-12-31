//! A newer Chuck: a row on the left that says there is one, puts it in with
//! one click, and opens it with the next.

use super::*;
use chuck_runtime::update;

#[derive(Clone, Copy, PartialEq)]
enum Stage {
    /// This is the newest, as far as anyone knows.
    None,
    Out,
    Coming,
    /// It is in: the next start opens it.
    In,
}

#[derive(Clone)]
pub(super) struct Fresh {
    pub root: gtk::Button,
    icon: gtk::Image,
    spin: gtk::Spinner,
    name: gtk::Label,
    sub: gtk::Label,
    stage: Rc<Cell<Stage>>,
    /// The build this window was opened from.
    mine: Option<String>,
}

impl Fresh {
    pub fn new() -> Fresh {
        let line = gtk::Box::new(gtk::Orientation::Horizontal, 10);
        let icon = crate::icons::image("fresh");
        icon.add_css_class("fresh-icon");
        let spin = gtk::Spinner::new();
        spin.set_visible(false);
        line.append(&icon);
        line.append(&spin);
        let col = gtk::Box::new(gtk::Orientation::Vertical, 0);
        let (name, sub) = (label("", &["fresh-name"]), label("", &["fresh-sub"]));
        for l in [&name, &sub] {
            l.set_wrap(false);
            l.set_ellipsize(pango::EllipsizeMode::End);
            col.append(l);
        }
        line.append(&col);
        let root = gtk::Button::builder().child(&line).build();
        root.add_css_class("fresh");
        let f = Fresh { root, icon, spin, name, sub, stage: Rc::new(Cell::new(Stage::None)), mine: update::installed() };
        f.stage(Stage::None);
        f
    }

    fn stage(&self, s: Stage) {
        self.stage.set(s);
        let (name, sub) = match s {
            Stage::None => (String::new(), ""),
            Stage::Out => (format!("{} is ready", update::waiting().unwrap_or_default().name()), "Click to update"),
            Stage::Coming => ("Updating".into(), "This takes a few seconds"),
            Stage::In => ("Updated".into(), "Click to open the new one"),
        };
        self.name.set_label(&name);
        self.sub.set_label(sub);
        self.root.set_visible(s != Stage::None);
        self.root.set_tooltip_text(match s {
            Stage::Out => Some("Tested and ready made. Your conversations and settings stay as they are"),
            Stage::In => Some("Chuck closes and opens again, right here"),
            _ => None,
        });
        self.spin.set_visible(s == Stage::Coming);
        self.spin.set_spinning(s == Stage::Coming);
        crate::icons::show(&self.icon, if s == Stage::In { "ok" } else { "fresh" });
        self.icon.set_visible(s != Stage::Coming);
    }
}

/// Is there a newer one? What the last check found is shown at once; another
/// is made when it's time, now and while the window stays open.
pub(super) fn watch(shared: &Shared) {
    let sh = shared.clone();
    let look = move || {
        show(&sh);
        if !update::due() {
            return;
        }
        let (tx, rx) = channel();
        std::thread::Builder::new().name("update-check".into()).spawn(move || {
            update::look();
            let _ = tx.send(());
        }).ok();
        let sh = sh.clone();
        glib::timeout_add_local(Duration::from_millis(500), move || match rx.try_recv() {
            Err(std::sync::mpsc::TryRecvError::Empty) => glib::ControlFlow::Continue,
            _ => {
                show(&sh);
                glib::ControlFlow::Break
            }
        });
    };
    look();
    glib::timeout_add_seconds_local(20, move || {
        look();
        glib::ControlFlow::Continue
    });
}

fn show(shared: &Shared) {
    let Ok(st) = shared.try_borrow() else { return };
    let f = &st.ui.fresh;
    match f.stage.get() {
        // (a terminal put a newer one in meanwhile)
        Stage::None | Stage::Out if f.mine.is_some() && update::installed().is_some_and(|i| Some(i) != f.mine) => f.stage(Stage::In),
        Stage::None if update::waiting().is_some() => f.stage(Stage::Out),
        _ => {}
    }
}

/// The row was clicked.
pub(super) fn clicked(shared: &Shared) {
    let Ok(st) = shared.try_borrow() else { return };
    let stage = st.ui.fresh.stage.get();
    if stage != Stage::Coming && busy(&st) {
        st.toast("A job is still running. Update when it's done");
        return;
    }
    match stage {
        Stage::Out => bring(&st, None),
        Stage::In => restart(shared),
        _ => {}
    }
}

pub(super) fn busy(st: &State) -> bool {
    st.any_running() || st.behind
}

/// Get the newest Chuck and put it in. Said on the row, and to `tell` (what
/// `/update` was typed in) if there is one.
pub(super) fn bring(st: &State, tell: Option<Sender<Entry>>) {
    enum Said {
        Line(String),
        /// (true: it is in; false: there is none newer, and what is on its way)
        End(Result<bool, String>, Option<update::Coming>),
    }
    let f = &st.ui.fresh;
    let before = f.stage.get();
    if before == Stage::Coming {
        return;
    }
    if tell.is_none() {
        f.stage(Stage::Coming);
    }
    let (tx, rx) = channel();
    std::thread::Builder::new().name("update".into()).spawn(move || {
        let end = match update::check() {
            Err(e) => Err(format!("Couldn't ask GitHub: {e}")),
            Ok(update::Found::UpToDate(_)) => Ok(false),
            Ok(_) => update::run(&mut |l| { let _ = tx.send(Said::Line(l.trim_start_matches(['▸', '✓', ' ']).chars().take(140).collect())); }).map(|_| true),
        };
        let coming = if matches!(end, Ok(false)) { update::coming() } else { None };
        if let Some(c) = &coming {
            update::expect(c);
        }
        let _ = tx.send(Said::End(end, coming));
    }).ok();
    let (row, win) = (f.clone(), st.ui.window.clone());
    glib::timeout_add_local(Duration::from_millis(150), move || {
        for said in rx.try_iter() {
            match said {
                Said::Line(l) => {
                    if row.stage.get() != Stage::Coming {
                        row.stage(Stage::Coming);
                    }
                    // (the first letter as a line of its own has it, and no commit: that says nothing to anyone)
                    let mut c = l.split(" (").next().unwrap_or("").chars();
                    row.sub.set_label(&c.next().map_or(String::new(), |a| a.to_uppercase().chain(c).collect()));
                }
                Said::End(end, coming) => {
                    row.stage(match &end { Ok(true) => Stage::In, Ok(false) if before == Stage::Out => Stage::None, _ => before });
                    let card = |kind: &str, class: &str, text: String| Entry::Card { kind: kind.into(), class: class.into(), text, opens: vec![] };
                    let e = match end {
                        Ok(true) => card("UPDATED", "done-card", "The newest Chuck is in. Type `/restart` to open it, or click **Updated** on the left. Your conversations stay.".into()),
                        Ok(false) => card("UP TO DATE", "done-card", format!("This is the newest Chuck that is ready ({}).{}", env!("CARGO_PKG_VERSION"),
                                                                                     coming.map_or(String::new(), |c| format!(" {}. It shows on the left then, and one click puts it in.", c.said())))),
                        Err(e) => card("UPDATE FAILED", "gap-card", format!("{e}\n\nNothing changed: this Chuck still works. \
                            The full installer is: `curl -fsSL https://raw.githubusercontent.com/{}/{}/install.sh | bash`", update::REPO, update::BRANCH)),
                    };
                    match (&tell, e) {
                        (Some(tx), e) => { let _ = tx.send(e); }
                        (None, Entry::Card { class, text, .. }) if class == "gap-card" => {
                            let d = adw::AlertDialog::new(Some("Chuck couldn't update itself"), Some(&text.replace('`', "")));
                            d.add_response("ok", "OK");
                            d.present(Some(&win));
                        }
                        _ => {}
                    }
                    return glib::ControlFlow::Break;
                }
            }
        }
        glib::ControlFlow::Continue
    });
}

/// Close, and open the Chuck that is installed now, in the same conversation.
pub(super) fn restart(shared: &Shared) {
    #[cfg(windows)]
    use chuck_win::process::CommandExt;
    #[cfg(unix)]
    use std::os::unix::process::CommandExt;
    let sh = shared.clone();
    crate::next(move || {
        sh.borrow_mut().save_all();
        #[cfg(windows)]
        let exe = chuck_win::with_a_window().or_else(|| std::env::current_exe().ok());
        #[cfg(unix)]
        let exe = std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/bin/chuck")).filter(|p| p.exists())
            .or_else(|| std::env::current_exe().ok());
        let Some(exe) = exe else { return };
        let mut c = std::process::Command::new(exe);
        // the new Chuck is not this one's: it must outlive the quit below
        c.env_remove(chuck_tools::SESSION_VAR).env(crate::BACK, &sh.borrow().file);
        // SAFETY: a call that may be made between fork and exec
        #[cfg(unix)]
        unsafe {
            c.pre_exec(|| {
                libc::setsid();
                Ok(())
            });
        }
        #[cfg(windows)]
        let begun = c.start_to_stay();
        #[cfg(unix)]
        let begun = c.spawn();
        if begun.is_ok() {
            let w = sh.borrow().ui.window.clone();
            quit(&w, &sh);
        }
    });
}
