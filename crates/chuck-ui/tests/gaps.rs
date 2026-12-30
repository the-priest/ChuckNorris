//! No empty stretches in a conversation: the real window with everything a
//! chat can hold, at several widths, measured piece by piece. Between one
//! thing you can see and the next there is never more than a line or two of
//! nothing, and nothing runs off the side. Needs a display (`xvfb-run`).

use gtk::prelude::*;
use gtk::{glib, graphene};
use serde_json::{json, Value};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// More nothing than this, one above the other, is a hole.
const HOLE: f32 = 52.0;

struct Ink { top: f32, bottom: f32, right: f32, what: String }

/// What can be seen in `w` and below it: lines of words, pictures, buttons.
fn ink(w: &gtk::Widget, root: &gtk::Widget, out: &mut Vec<Ink>) {
    if !w.is_visible() || !w.is_child_visible() || w.opacity() == 0.0 {
        return;
    }
    let at = |x: f32, y: f32| w.compute_point(root, &graphene::Point::new(x, y)).map_or((0.0, 0.0), |p| (p.x(), p.y()));
    let mut seen = |top: f32, bottom: f32, right: f32, what: String| {
        let ((_, t), (r, b)) = (at(0.0, top), at(right, bottom));
        out.push(Ink { top: t, bottom: b, right: r, what });
    };
    if let Some(l) = w.downcast_ref::<gtk::Label>() {
        let (layout, (_, oy)) = (l.layout(), l.layout_offsets());
        let text = layout.text();
        let mut it = layout.iter();
        loop {
            if let Some(line) = it.line_readonly() {
                let from = line.start_index() as usize;
                let words = text.get(from..from + line.length() as usize).unwrap_or("");
                if words.chars().any(|c| !c.is_whitespace() && !matches!(c, '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{feff}' | '\u{2800}' | '\u{3164}' | '\u{ad}')) {
                    let (_, r) = it.line_extents();
                    let k = gtk::pango::SCALE as f32;
                    seen(oy as f32 + r.y() as f32 / k, oy as f32 + (r.y() + r.height()) as f32 / k, w.width() as f32, words.chars().take(50).collect());
                }
            }
            if !it.next_line() {
                break;
            }
        }
        return;
    }
    let solid = ["GtkImage", "GtkPicture", "GtkProgressBar", "GtkSpinner", "GtkDrawingArea", "GtkCheckButton"];
    if solid.contains(&w.type_().name()) || w.has_css_class("md-rule") {
        seen(0.0, w.height() as f32, w.width() as f32, w.type_().name().to_string());
        return;
    }
    let (before, edge) = (out.len(), at(w.width() as f32, 0.0).0);
    let mut c = w.first_child();
    while let Some(x) = c {
        ink(&x, root, out);
        c = x.next_sibling();
    }
    // (what moves sideways in there is cut off at its edge)
    if w.is::<gtk::ScrolledWindow>() {
        out[before..].iter_mut().for_each(|i| i.right = i.right.min(edge));
    }
}

fn all(w: &gtk::Widget, class: &str, out: &mut Vec<gtk::Widget>) {
    if w.has_css_class(class) {
        out.push(w.clone());
    }
    let mut c = w.first_child();
    while let Some(x) = c {
        all(&x, class, out);
        c = x.next_sibling();
    }
}

/// Words of a table that are broken in the middle, and room under a table that nothing is in.
fn tables(root: &gtk::Widget) -> Vec<String> {
    let (mut out, mut frames) = (vec![], vec![]);
    all(root, "md-table-frame", &mut frames);
    for f in &frames {
        let mut cells = vec![];
        all(f, "md-cell", &mut cells);
        let low = cells.iter().filter_map(|c| c.compute_point(f, &graphene::Point::new(0.0, c.height() as f32))).map(|p| p.y()).fold(0.0, f32::max);
        // (8 is the room below the words of a cell)
        if (f.height() as f32 - low - 8.0).abs() > 3.0 {
            let what = cells.iter().filter_map(|c| c.downcast_ref::<gtk::Label>()).map(|l| l.text()).find(|t| !t.is_empty()).unwrap_or_default();
            out.push(format!("the table of «{what}» is {} high, and what is in it {:.0}", f.height(), low + 8.0));
        }
        for l in cells.iter().filter_map(|c| c.downcast_ref::<gtk::Label>()) {
            let (layout, text) = (l.layout(), l.text());
            for n in 1..layout.line_count() {
                let cut = layout.line_readonly(n).map_or(0, |x| x.start_index() as usize);
                let (a, b) = text.split_at(cut);
                let word = [a.rsplit(char::is_whitespace).next().unwrap_or(""), b.split(char::is_whitespace).next().unwrap_or("")];
                if word.iter().all(|w| !w.is_empty() && w.chars().all(char::is_alphanumeric)) && word.concat().chars().count() <= 14 {
                    out.push(format!("a word is broken in a table: {}-{}", word[0], word[1]));
                }
            }
        }
    }
    out
}

fn find(w: &gtk::Widget, class: &str) -> Option<gtk::Widget> {
    if w.has_css_class(class) {
        return Some(w.clone());
    }
    let mut c = w.first_child();
    while let Some(x) = c {
        if let Some(f) = find(&x, class) {
            return Some(f);
        }
        c = x.next_sibling();
    }
    None
}

/// What is said stands exactly over the message box, and the right side fills its place.
fn lines_up(win: &gtk::Window) -> Vec<String> {
    let mut out = Vec::new();
    let place = |w: &gtk::Widget| w.compute_bounds(win).map(|b| (b.x(), b.x() + b.width()));
    let mut boxes = vec![];
    all(win.upcast_ref(), "composer", &mut boxes);
    // (yours stand at the right, what Chuck says goes from the left)
    let said: Vec<(f32, f32)> = find(win.upcast_ref(), "a-talk").map(|t| std::iter::successors(t.first_child(), |c| c.next_sibling()).filter(|c| c.is_mapped())
        .filter_map(|c| place(&c)).collect()).unwrap_or_default();
    let both = said.iter().copied().reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))).filter(|_| said.len() > 1);
    if let (Some(b), Some(s)) = (boxes.iter().find(|b| b.is_mapped()).and_then(place), both) {
        if (b.0 - s.0).abs() > 1.5 || (b.1 - s.1).abs() > 1.5 {
            out.push(format!("the message box goes from {:.0} to {:.0}, and what is said over it from {:.0} to {:.0}", b.0, b.1, s.0, s.1));
        }
    }
    let mut sides = vec![];
    all(win.upcast_ref(), "side-pane", &mut sides);
    for s in sides {
        let Some((p, b)) = s.parent().and_then(|p| s.compute_bounds(&p).map(|b| (p, b))) else { continue };
        if b.x().abs() > 0.5 || b.y().abs() > 0.5 || (b.width() - p.width() as f32).abs() > 0.5 || (b.height() - p.height() as f32).abs() > 0.5 {
            out.push(format!("the right side has a frame around it: {b:?} in {} by {}", p.width(), p.height()));
        }
    }
    out
}

/// The holes in the conversation on screen, in words.
fn holes(win: &gtk::Window, least: usize) -> Vec<String> {
    let Some(sc) = find(win.upcast_ref(), "chat-scroll").and_downcast::<gtk::ScrolledWindow>() else { return vec!["no conversation on screen".into()] };
    let root = sc.child().and_then(|v| v.first_child()).expect("the conversation");
    let mut all = Vec::new();
    ink(&root, &root, &mut all);
    all.sort_by(|a, b| a.top.total_cmp(&b.top));
    let mut out = Vec::new();
    out.extend(lines_up(win));
    let (mut low, mut last) = (0.0f32, String::from("the top"));
    for i in &all {
        if i.top - low > HOLE {
            out.push(format!("{:.0} px of nothing between «{last}» and «{}»", i.top - low, i.what));
        }
        if i.bottom > low {
            (low, last) = (i.bottom, i.what.clone());
        }
        if i.right > sc.width() as f32 + 1.0 {
            out.push(format!("«{}» runs {:.0} px off the side", i.what, i.right - sc.width() as f32));
        }
    }
    if !out.is_empty() && std::env::var_os("CHUCK_GAPS_TELL").is_some() {
        let mut c = root.first_child().and_then(|t| t.first_child());
        while let Some(x) = c {
            eprintln!("  {:?} {} high, visible {}", x.css_classes(), x.height(), x.is_visible());
            c = x.next_sibling();
        }
        eprintln!("  --");
    }
    out.extend(tables(&root));
    let end = root.height() as f32 - low;
    // (a conversation shorter than the window leaves the rest of it free)
    if end > HOLE + 40.0 && root.height() > sc.height() + 1 {
        out.push(format!("{end:.0} px of nothing after the last thing, «{last}»"));
    }
    if all.len() < least {
        out.push(format!("only {} things on screen", all.len()));
    }
    out
}

/// A conversation with everything in it, the way models really write.
fn conversation(folder: &str, pics: &[String]) -> Value {
    let user = |t: &str| json!({"k": "user", "text": t});
    let lead = |t: &str| json!({"k": "lead", "text": t, "model": "DeepSeek-V4.1-Flash"});
    let did = |tool: &str, arg: &str, ok: bool, s: &str| json!({"k": "did", "tool": tool, "arg": arg, "ok": ok, "summary": s, "out": ""});
    let url = "https://news.example.org/2026/12/22/world/europe/a-very-long-address-that-has-no-place-to-break-in-it-anywhere?utm_source=feed&utm_medium=rss&id=8842017";
    let gallery = |n: usize| json!({"k": "gallery", "query": "the storm", "items": (0..n).map(|i| json!({"path": pics[i % pics.len()], "src": url, "page": url,
        "title": "A headline that is a good deal longer than the picture is wide, as they are"})).collect::<Vec<_>>()});
    let mut e = vec![
        user("whats the news today"),
        did("search", "world news 22 December 2026", true, "8 results"), did("fetch", url, true, "12k characters"), did("fetch", url, false, "403"),
        lead("Here is what happened today.\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n**1. The storm.** It reached the coast this morning.\n\n\n\n\n\n\n\n\n\nThat is all.\n\n\n\n\n\n\n\n\n\n"),
        user("thanks, and sport?"),
        // lines that look empty and aren't
        lead("Sport:\n\u{200b}\n\u{200b}\n\u{200b}\n\u{200b}\n\u{200b}\n\u{200b}\n&nbsp;\n&nbsp;\n&nbsp;\n&nbsp;\n&nbsp;\n<br>\n<br>\n<br>\n<br/>\n<br>\n \u{a0}\n \u{a0}\n \u{a0}\n \u{a0}\n \u{a0}\nTwo matches were played.\n\u{feff}\n\u{2800}\n\u{2800}\n\u{2800}\n\u{2800}\n\u{2800}\n\u{200b}\n\u{200b}\n\u{200b}\n\u{200b}\n\u{200b}\n\u{200b}"),
        user("and the money?"),
        lead(&format!("## Markets\n\n| What | Today | Why | Source |\n|---|---|---|---|\n| Shares in the large companies of the country | −1.2 % | Worries about energy prices after the storm closed two ports and a refinery | [News]({url}) |\n| Gold | +0.4 % | A safe place, people say | {url} |\n\n---\n\n### Sources\n- {url}\n- [The same]({url})\n\n1. one\n2. two\n\n> Quoted words that go on for a while, so that they need more than one line even in a wide window, which this one is not always.\n\n```\na very long line of code {}\n```", "x".repeat(300))),
        lead("| | Qwen3.5 9B | Qwen3.5 4B | Gemma 4 E4B | Phi-4-mini |\n|---|---|---|---|---:|\n| Download | 6.6–7.6GB | 3.3–4.0GB | 9.6GB | ~2.2GB |\n| Parameters | 9B | 4B | ~4.5B eff. | 3.8B |\n| Context | **256K** | 256K | — | 128K |\n| Input | **Text + image** | Text + image | Text | Text |\n\nAnd in short:\n\n| a | b |\n|---|---|\n| 1 | 2 |\n\nMany: \n\n| Monday | Tuesday | Wednesday | Thursday | Friday | Saturday | Sunday | Every day of the week |\n|---|---|---|---|---|---|---|---|\n| swimming | running | nothing at all, for once | weights | climbing with the others | a long walk | sleeping | water |"),
        did("images", "the storm", true, "6 pictures"), gallery(6), gallery(1), gallery(2), gallery(4),
        json!({"k": "videos", "query": "the storm", "items": [{"title": "The storm, from the air, and everything that was said about it on the evening news", "url": url, "thumb": pics[0], "length": "3:12"},
               {"title": "No picture", "url": url, "thumb": null, "length": null}]}),
        lead("Above are the pictures."),
        user(&format!("{url}\n\n\n\n\n\n\n\n\n\n\n\n\nwhat about this one?\n\n\n\n\n\n\n\n")),
        lead(""), lead("\n\n\n"), lead("A short one."), user("ok"),
        json!({"k": "card", "kind": "Done · 12 s · $0.01", "class": "done-card", "text": "It is done.\n\n\n\n\n\n\n\n\n\n\nReally.\n\n\n\n\n\n\n\n\n\n"}),
        json!({"k": "card", "kind": "Question", "class": "ask-card", "text": "Which one?\n\nYou: the first"}),
        json!({"k": "paused", "head": "Not finished yet", "text": "It stopped.\n\n\n\n\n\n\n\n\n\n- this is missing"}),
        json!({"k": "steer", "text": "be quick\n\n\n\n\n\n\n\n\n\n"}), json!({"k": "note", "kind": "warn", "text": "\n\n\n\n\n\nThe model was slow.\n\n\n\n\n\n\n"}),
        json!({"k": "pasted", "paths": [pics[1], pics[0]]}),
        json!({"k": "browser", "url": url, "title": "The news", "size": [1280, 9000], "ms": 900, "engine": "Chrome", "errors": [], "failed": [], "warnings": [], "steps": ["open"], "refused": [], "shot": pics[1], "look": "A page.\n\n\n\n\n\n\n\n\n\n\nWith news."}),
        json!({"k": "browser", "url": url, "title": "", "size": [1280, 800], "ms": 900, "engine": "Chrome", "errors": ["x is not defined"], "failed": [url], "warnings": [url], "steps": [], "refused": [], "shot": pics[0], "look": null}),
    ];
    for i in 0..14 {
        e.push(did("bash", &format!("step {i}"), i % 5 != 0, "exit 0"));
    }
    e.push(lead("The end."));
    e.push(user("bye"));
    json!({"folder": folder, "id": "gaps", "history": [], "entries": e})
}

fn main() {
    let began = std::time::Instant::now();
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-gaps-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let proj = home.join("code/demo");
    std::fs::create_dir_all(&proj).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    // a wide picture, and a very tall one
    let pics: Vec<String> = [(1600, 700), (500, 4000)].iter().enumerate().map(|(i, (w, h))| {
        let p = home.join(format!("{i}.ppm"));
        let mut b = format!("P6\n{w} {h}\n255\n").into_bytes();
        b.resize(b.len() + w * h * 3, 120);
        std::fs::write(&p, b).unwrap();
        p.display().to_string()
    }).collect();
    let chats = home.join(".local/share/chucknorris/fleet-chats");
    std::fs::create_dir_all(&chats).unwrap();
    let key = chuck_store::checkpoint::sha1_hex(proj.to_string_lossy().as_bytes());
    let back = chats.join(format!("{}.json", &key[..16]));
    std::fs::write(&back, conversation(&proj.display().to_string(), &pics).to_string()).unwrap();

    let found: Rc<RefCell<Vec<String>>> = Rc::default();
    let widths = [1280, 1000, 760, 480];
    // each width is measured once the window has it and has stopped moving, however slow the machine
    let (f, mut at, mut same, mut was, mut waited) = (found.clone(), 0, 0, (0, 0), 0);
    let measured = Rc::new(std::cell::Cell::new(0));
    let done = measured.clone();
    glib::timeout_add_local(Duration::from_millis(60), move || {
        let win = gtk::Window::list_toplevels().into_iter().filter_map(|w| w.downcast::<gtk::Window>().ok()).find(|w| w.is_visible());
        let (Some(x), Some(w)) = (win, widths.get(at).copied()) else { return glib::ControlFlow::Continue };
        let Some(tall) = find(x.upcast_ref(), "user-bubble").and_then(|b| b.parent()).and_then(|p| p.parent()).map(|r| r.height()) else { return glib::ControlFlow::Continue };
        if waited == 0 {
            x.set_default_size(w, 860);
        }
        waited += 1;
        let now = (x.width(), tall);
        same = if now == was && (now.0 - w).abs() <= 60 { same + 1 } else { 0 };
        was = now;
        let late = waited > 250;
        if same < 6 && !late {
            return glib::ControlFlow::Continue;
        }
        let mut h = holes(&x, 30);
        if late {
            h.push(format!("the window never came to rest: {} wide", x.width()));
        }
        f.borrow_mut().extend(h.into_iter().map(|h| format!("{w} wide: {h}")));
        (at, same, waited) = (at + 1, 0, 0);
        done.set(at);
        if at == widths.len() && std::env::var_os("CHUCK_GAPS_SHOT").is_none() {
            x.close();
            return glib::ControlFlow::Break;
        }
        glib::ControlFlow::Continue
    });
    let model = chuck_model::Scripted::new().replies(["ok"]);
    chuck_ui::run(chuck_ui::Options { model: Some(std::sync::Arc::new(model)), folder: Some(proj), shot: Some((home.join("end.png"), if std::env::var_os("CHUCK_GAPS_SHOT").is_none() { 60_000 } else { 8_000 })),
                                      width: 1280, height: 860, back: Some(back), ..Default::default() });
    assert_eq!(measured.get(), widths.len(), "measured at every width");
    if let Some(keep) = std::env::var_os("CHUCK_GAPS_SHOT") {
        let _ = std::fs::copy(home.join("end.png"), keep);
    }

    // the same while it happens: words as they come, files as they are written, commands, results, a question, an end
    let proj = home.join("code/live");
    std::fs::create_dir_all(&proj).unwrap();
    let gap = "\n \n\n\u{200b}\n&nbsp;\n<br>\n\n\t\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n\n";
    let model = chuck_model::Scripted::new().respond(move |r| {
        let said = r.messages.iter().filter(|m| m["role"] == "user").map(|m| m["content"].to_string()).collect::<String>();
        let turns = r.messages.iter().rev().take_while(|m| m["role"] != "user" || m["content"].to_string().contains("tool_result")).filter(|m| m["role"] == "assistant").count();
        match (said.contains("and sport"), turns) {
            (false, 0) => format!("I'll look.{gap}```bash\nfor i in 1 2 3; do echo $i; sleep 0.2; done\n```{gap}```write notes.md\n# Notes\n{}```{gap}Then more.{gap}", "a line\n".repeat(60)),
            (false, _) => format!("**The storm** reached the coast.{gap}Two ports are closed.{gap}"),
            (true, 0) => format!("{gap}```criteria\n- there :: verify: test -s notes.md\n```{gap}```test test -s notes.md```{gap}```done\nAll is well.{gap}Really.{gap}\n```{gap}"),
            _ => "ok".into(),
        }
    });
    let live = found.clone();
    let n = Rc::new(std::cell::Cell::new(0));
    let counted = n.clone();
    let (mut before, mut drawn) = (Vec::<String>::new(), 0);
    glib::timeout_add_local(Duration::from_millis(110), move || {
        let win = gtk::Window::list_toplevels().into_iter().filter_map(|w| w.downcast::<gtk::Window>().ok()).find(|w| w.is_visible());
        let Some(x) = win.filter(|x| find(x.upcast_ref(), "user-bubble").is_some_and(|b| b.height() > 0)) else { return glib::ControlFlow::Continue };
        counted.set(counted.get() + 1);
        // (one that is gone some pictures later was between a change and its layout, never on the screen. A busy computer draws
        // few of them)
        let at = x.frame_clock().map_or(0, |c| c.frame_counter());
        if at < drawn + 4 {
            x.queue_draw();
            return glib::ControlFlow::Continue;
        }
        drawn = at;
        let now = holes(&x, 1);
        for h in now.iter().filter(|h| before.contains(h)).map(|h| format!("live: {h}")) {
            if !live.borrow().contains(&h) {
                live.borrow_mut().push(h);
            }
        }
        before = now;
        glib::ControlFlow::Continue
    });
    chuck_ui::run(chuck_ui::Options { model: Some(std::sync::Arc::new(model)), folder: Some(proj), send: Some("whats the news".into()), shot: Some((home.join("live.png"), 6000)),
                                      then: vec![(3000, "say and sport?".to_string())], width: 1100, height: 860, ..Default::default() });
    if let Some(keep) = std::env::var_os("CHUCK_GAPS_LIVE") {
        let _ = std::fs::copy(home.join("live.png"), keep);
    }
    assert!(n.get() > 20, "looked {} times", n.get());
    let _ = std::fs::remove_dir_all(home);
    let found = found.borrow();
    assert!(found.is_empty(), "{} holes:\n{}", found.len(), found.join("\n"));
    println!("no holes in the conversation, at {} widths: ok ({} s)", widths.len(), began.elapsed().as_secs());
}
