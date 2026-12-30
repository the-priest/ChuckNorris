//! What Chuck writes flows onto the screen, and what comes in at the end moves the rest of the conversation up in a
//! glide. Every single picture is looked at: nothing jumps, no half mark (`**`) flashes by, and the end is never out of
//! sight. Needs a display (`xvfb-run`).

use adw::prelude::*;
use chuck_model::{ChatModel, ChatRequest, ModelError, Outcome, Sink};
use gtk::glib;
use serde_json::json;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

const REPLY: &str = "Here is **what I found** in `src/main.rs`, and it is *not* what you'd expect, see [the notes](https://a.org/x) on it.\n\n\
    ## The **short** version\n\n- the first `thing` is **bold and long enough to be cut** somewhere\n- the second one has 3 * 4 * 5 in it\n- the third is plain\n\n\
    | Part | Size |\n|---|---|\n| **Window** | 12 |\n| `Engine` | 34 |\n\nThen a block:\n\n```python\nx = a ** b\nfor i in range(10):\n    print(i, '`')\n```\n\n\
    And then a good deal of text that goes on and on, with **several bold words** in it, so that there are lines enough to push the rest up. \
    It says the same thing in other words, and `again` in others, and *once more* after that. The end of **it all**.";

/// How many pictures were painted.
static PAINTED: AtomicUsize = AtomicUsize::new(0);

/// Writes in lots, as a busy service does: nothing for a while, and then many words at once. (On a computer that paints
/// four pictures a second it takes its time: there has to be something to look at.)
struct Lots(AtomicUsize);
impl ChatModel for Lots {
    fn chat(&self, _: &ChatRequest, sink: &mut dyn Sink) -> Result<Outcome, ModelError> {
        let n = self.0.fetch_add(1, Ordering::SeqCst);
        let said = if n < 3 { format!("{REPLY}\n\n```bash\necho round {n}\n```") } else { "All of it is said.".to_string() };
        let all: Vec<char> = said.chars().collect();
        for (i, piece) in all.chunks(110).enumerate() {
            if sink.should_stop() {
                return Err(ModelError::Stopped);
            }
            let (seen, since) = (PAINTED.load(Ordering::SeqCst), std::time::Instant::now());
            sink.delta(&piece.iter().collect::<String>());
            std::thread::sleep(Duration::from_millis([260, 90, 420, 160][i % 4]));
            while PAINTED.load(Ordering::SeqCst) < seen + 3 && since.elapsed() < Duration::from_secs(2) {
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        Ok(Outcome { text: said, ..Default::default() })
    }
}

fn all(w: &gtk::Widget, is: &dyn Fn(&gtk::Widget) -> bool, out: &mut Vec<gtk::Widget>) {
    if is(w) {
        out.push(w.clone());
    }
    std::iter::successors(w.first_child(), |c| c.next_sibling()).for_each(|c| all(&c, is, out));
}

fn one(w: &gtk::Widget, is: &dyn Fn(&gtk::Widget) -> bool) -> Option<gtk::Widget> {
    let mut v = vec![];
    all(w, is, &mut v);
    v.into_iter().next()
}

/// One painted picture.
#[derive(Clone, Debug)]
struct Picture {
    /// When it was really there.
    painted: std::time::Instant,
    at: i64,
    value: f64,
    below: f64,
    off: f64,
    page: f64,
    /// Where the last things of the conversation are painted, the lowest first.
    rows: Vec<(gtk::Widget, f64, bool)>,
    /// What stands in the last reply of the conversation.
    words: String,
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-smooth-{}", std::process::id()));
    std::fs::create_dir_all(home.join("demo")).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    adw::init().unwrap();
    let entries: Vec<_> = (0..30).map(|i| match i % 2 {
        0 => json!({"k": "user", "text": format!("message {i} from you")}),
        _ => json!({"k": "lead", "text": format!("message {i} from me\n\n- a\n- b\n- c"), "model": "m"}),
    }).collect();
    let data = home.join(".local/share/chucknorris/fleet-chats");
    std::fs::create_dir_all(&data).unwrap();
    let back = data.join(format!("{}.json", &chuck_store::checkpoint::sha1_hex(home.join("demo").to_string_lossy().as_bytes())[..16]));
    std::fs::write(&back, json!({"folder": home.join("demo"), "history": [], "entries": entries}).to_string()).unwrap();

    let pictures: Rc<RefCell<Vec<Picture>>> = Rc::default();
    let (seen, looks) = (pictures.clone(), Cell::new(0));
    let watched = Cell::new(false);
    glib::timeout_add_local(Duration::from_millis(50), move || {
        let win = gtk::Window::list_toplevels().into_iter().filter_map(|w| w.downcast::<adw::ApplicationWindow>().ok()).find(|w| w.is_visible());
        let Some(win) = win else { return glib::ControlFlow::Continue };
        let root: gtk::Widget = win.clone().upcast();
        let chat = one(&root, &|w| w.has_css_class("chat-scroll")).and_downcast::<gtk::ScrolledWindow>().unwrap();
        if !watched.replace(true) {
            let glide = one(&root, &|w| w.type_().name() == "ChuckGlide").expect("the part that glides");
            let (bar, seen, talk) = (chat.vadjustment(), seen.clone(), chat.clone());
            win.frame_clock().unwrap().connect_after_paint(move |c| {
                PAINTED.fetch_add(1, Ordering::SeqCst);
                let mut rows = vec![];
                all(talk.upcast_ref(), &|w| w.has_css_class("bot-row"), &mut rows);
                let mut parts = vec![];
                if let Some(r) = rows.last() {
                    all(r, &|w| w.is::<gtk::Label>() && w.is_visible() && !w.has_css_class("code-lang"), &mut parts);
                }
                let words = parts.iter().map(|l| l.downcast_ref::<gtk::Label>().unwrap().text().to_string()).collect::<Vec<_>>().join("\n");
                let talk_box = rows.last().and_then(|r| r.parent());
                let lowest = std::iter::successors(talk_box.and_then(|b| b.last_child()), |c| c.prev_sibling()).filter(|c| c.is_visible() && c.height() > 0).take(8)
                    .filter_map(|c| c.compute_point(&talk, &gtk::graphene::Point::zero()).map(|p| (c.clone(), p.y() as f64 + glide.property::<f64>("off"), c.has_css_class("arrives-a") || c.has_css_class("arrives-b")))).collect();
                seen.borrow_mut().push(Picture { rows: lowest, painted: std::time::Instant::now(), at: c.frame_time(), value: bar.value(), below: bar.upper() - bar.page_size() - bar.value(),
                                                 off: glide.property("off"), page: bar.page_size(), words });
            });
        }
        looks.set(looks.get() + 1);
        assert!(looks.get() < 1100, "it never gets to the end");
        let says = |what: &str| one(chat.upcast_ref(), &|w| w.downcast_ref::<gtk::Label>().is_some_and(|l| l.is_mapped() && l.text().starts_with(what))).is_some();
        // (the work folds away once it is over)
        if !says("Worked for") {
            return glib::ControlFlow::Continue;
        }
        assert!(says("All of it is said."), "the answer went away with the work");
        // (and it has to come to rest by itself)
        if one(&root, &|w| w.type_().name() == "ChuckGlide").is_some_and(|g| g.property::<f64>("off") != 0.0) {
            return glib::ControlFlow::Continue;
        }
        win.close();
        glib::ControlFlow::Break
    });
    chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(Lots(AtomicUsize::new(0)))), folder: Some(home.join("demo")), send: Some("write it".into()),
                                      shot: Some((home.join("end.png"), 120_000)), width: 1100, height: 760, back: Some(back), ..Default::default() });
    let _ = std::fs::remove_dir_all(&home);

    let p = pictures.borrow();
    let from = p.iter().position(|p| p.words.starts_with("Here is")).expect("it was seen while it was written");
    let p = &p[from..];
    // (a busy computer paints few: each of them has to be right all the same, and more comes in between two)
    assert!(p.len() > 24, "{} pictures are too few to tell", p.len());
    let (mut grew, mut most, mut odd) = (0, 0, vec![]);
    for (i, w) in p.windows(2).enumerate() {
        let (a, b) = (&w[0], &w[1]);
        let when = |what: String| format!("picture {i}, {} ms after the last: {what}", (b.at - a.at) / 1000);
        if b.below > 1.5 {
            odd.push(when(format!("the end is {} px out of sight", b.below)));
        }
        // what is painted moves on from where it was: by no more than it was behind, however much came in
        // (it is never behind by more than most of a page: then the end would be out of sight for too long)
        // (what is painted: the lowest thing that is in both pictures)
        let Some((was, is)) = b.rows.iter().find_map(|r| a.rows.iter().find(|x| x.0 == r.0).map(|x| (x.1, r.1))) else { continue };
        let moved = was - is;
        let too_far = ((was - (is - b.off)).abs() - b.page * 0.7).max(0.0);
        // (one that is on its way in comes up those few pixels by itself)
        let rise = b.rows.iter().find(|r| a.rows.iter().any(|x| x.0 == r.0)).filter(|r| r.2).map_or(0.0, |_| 9.0);
        if moved.abs() > a.off.abs().max(too_far) + 2.0 + rise {
            odd.push(when(format!("it jumped by {moved:.0} px, {:?} after {:?}", (b.value, b.off), (a.value, a.off))));
        }
        if b.value != a.value {
            grew += 1;
        }
        // (inside of the code a star is a star)
        let bare = b.words.replace("x = a ** b", "").replace("x = a **", "").replace("print(i, '`')", "").replace("(i, '`", "").replace("3 * 4 * 5", "").replace("3 * 4 *", "").replace("3 *", "").replace("3 * 4", "");
        if bare.contains(['*', '`', '|', '#']) || bare.contains("[the") {
            let end = b.words.chars().count().saturating_sub(60);
            odd.push(when(format!("a half mark is seen: {:?}", b.words.chars().skip(end).collect::<String>())));
        }
        if b.words.starts_with(&a.words) && !a.words.is_empty() {
            let more = b.words.chars().count() - a.words.chars().count();
            most = most.max(more);
            // (what comes in lots of 110 characters is seen in small ones; a slow computer has fewer pictures for them)
            // (the clock of the pictures says when one was due, and not that it came late)
            let ms = (((b.at - a.at) / 1000).max(16) as usize).max(b.painted.duration_since(a.painted).as_millis() as usize);
            if more > 45 + ms * 2 {
                odd.push(when(format!("{more} characters at once")));
            }
        }
    }
    assert!(odd.is_empty(), "{} of {} pictures are wrong, the first of them:\n{}", odd.len(), p.len(), odd[..odd.len().min(12)].join("\n"));
    assert!(grew > 10, "it had to make room only {grew} times");
    assert_eq!(p.last().unwrap().off, 0.0, "it came to rest");
    let mut every: Vec<i64> = p.windows(2).map(|w| (w[1].at - w[0].at) / 1000).collect();
    every.sort_unstable();
    println!("smooth: ok, {} pictures, half of them within {} ms, {most} characters at most, room was made {grew} times", p.len(), every[every.len() / 2]);
}
