//! Back to before something you asked: a conversation that ends there, what you asked in the message box to be said
//! differently, and the files as they were then, if you like. The conversation it came from stays as it is.

use super::side::{files_back, refresh_chats};
use super::*;

/// What the jobs from entry `at` on found when they began: each folder they changed, and the point to go back to.
pub(super) fn found(entries: &[Entry], at: usize) -> Vec<(PathBuf, String)> {
    let mut o: Vec<(PathBuf, String)> = Vec::new();
    for e in entries.iter().skip(at) {
        if let Entry::Before { folder, sha } = e {
            if !o.iter().any(|(d, _)| d.as_os_str() == folder.as_str()) {
                o.push((folder.into(), sha.clone()));
            }
        }
    }
    o
}

/// Asked for at the message that is entry `at`.
pub(super) fn ask(shared: &Shared, at: usize) {
    let (win, dirs, id) = {
        let st = shared.borrow();
        if st.running.is_some() || st.putting_back || !matches!(st.saved.entries.get(at), Some(Entry::User { .. })) {
            return;
        }
        (st.ui.window.clone(), found(&st.saved.entries, at), st.saved.id.clone())
    };
    let sh = shared.clone();
    let go = move |files: bool| {
        // (another one may have come meanwhile)
        let there = { let st = sh.borrow(); st.saved.id == id && st.running.is_none() && !st.putting_back };
        if there {
            back(&sh, at, if files { found(&sh.borrow().saved.entries, at) } else { vec![] });
        }
    };
    if dirs.is_empty() {
        return go(false);
    }
    let names = dirs.iter().map(|(d, _)| tilde(d)).collect::<Vec<_>>().join(" and ");
    let d = adw::AlertDialog::new(Some("Put the files back, too?"), Some(&format!("After that message Chuck worked in {names}. The files there can be as they were before it, \
        without what you changed there yourself since. How they are now is kept, too: it is the newest point under “Go back to”, on the right.\n\nThis conversation stays as it is, and you go on in a new one.")));
    d.add_responses(&[("no", "Cancel"), ("talk", "Only the conversation"), ("files", "The files, too")]);
    d.set_response_appearance("files", adw::ResponseAppearance::Suggested);
    d.set_default_response(Some("files"));
    d.set_close_response("no");
    d.connect_response(None, move |_, r| if r != "no" {
        let (go, files) = (go.clone(), r == "files");
        crate::next(move || go(files));
    });
    d.present(Some(&win));
}

fn back(shared: &Shared, at: usize, files: Vec<(PathBuf, String)>) {
    let pictures = {
        let mut st = shared.borrow_mut();
        let Some(Entry::User { text }) = st.saved.entries.get(at).cloned() else { return };
        let pictures = match st.saved.entries.get(at + 1) {
            Some(Entry::Pasted { paths }) => paths.clone(),
            _ => vec![],
        };
        // (what it did to the computer itself is in no folder)
        let elsewhere = files.is_empty() && found(&st.saved.entries, at).is_empty() && st.saved.entries[at..].iter().any(|e| matches!(e, Entry::Did { .. }));
        st.branch_to(at.checked_sub(1), shared);
        st.saved.set_draft(&text);
        st.unsaved = true;
        st.ui.input.buffer().set_text(&text);
        st.save();
        st.toast(if elsewhere { "Say it differently, and it begins again from here. What Chuck did on the computer meanwhile stays done" } else { "Say it differently, and it begins again from here" });
        refresh_chats(&st, shared);
        pictures
    };
    for p in pictures.into_iter().map(PathBuf::from).filter(|p| p.is_file()) {
        attach::attach(shared, p, None, None);
    }
    if !files.is_empty() {
        let mut st = shared.borrow_mut();
        if let Some(d) = files.iter().map(|(d, _)| d).find(|d| st.worked_in(d)) {
            let text = format!("Another conversation is working in `{}`: putting files back would take its changes with it. The files stay as they are.", tilde(d));
            st.add(Entry::Card { kind: "Not now".into(), class: "gap-card".into(), text, opens: vec![] });
            return;
        }
        files_back(&mut st, shared, move || side::restored(&files));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_folder_goes_back_to_where_the_first_of_the_jobs_found_it() {
        let user = || Entry::User { text: "x".into() };
        let before = |d: &str, s: &str| Entry::Before { folder: d.into(), sha: s.into() };
        let l = [user(), before("/a", "1"), user(), Entry::Worked { secs: 1, usd: 0.0 }, user(), before("/a", "2"), user(), before("/b", "3"), user(), before("/a", "4")];
        let is = |at: usize, want: &[(&str, &str)]| assert_eq!(found(&l, at), want.iter().map(|(d, s)| (PathBuf::from(d), s.to_string())).collect::<Vec<_>>(), "{at}");
        is(0, &[("/a", "1"), ("/b", "3")]);
        is(2, &[("/a", "2"), ("/b", "3")]);
        is(6, &[("/b", "3"), ("/a", "4")]);
        is(9, &[("/a", "4")]);
        is(10, &[]);
    }
}
