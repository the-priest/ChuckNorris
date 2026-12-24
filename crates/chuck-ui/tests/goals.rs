//! The goals at the side: whatever the AI writes there, and however long, a row is as tall as its words. Nothing stands
//! open around them, at any width, while goals come, are reached and are opened. Needs a display (`xvfb-run`).

mod hands;

use adw::prelude::*;
use chuck_model::Scripted;
use gtk::glib;
use hands::{complaints, on_screen, root};
use std::cell::Cell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// More room than this over or under the words of a row is a hole.
const LOOSE: i32 = 14;

fn goals() -> String {
    // (said over and over, it would be taken for an AI that goes round in circles)
    let mut dice = hands::Dice(7);
    let mut some = |all: &[&str], n: usize, by: &str| (0..n).map(|_| *dice.of(all)).collect::<Vec<_>>().join(by);
    let story = some(&["the angler", "walks", "casts the line", "waits", "for a bite", "to the far side", "of the lake", "and", "sets the hook", "drags", "the fish", "tension", "between the marks", "slowly", "a cork"], 150, " ");
    let key = some(&["Zk3", "p9", "Qv", "7", "xR", "d", "M2", "wL", "0", "tt"], 900, "");
    let script = some(&["print(1);", "go();", "x=2;", "y=x*3;", "stop();", "look(4);"], 300, " ");
    let list = [
        "It starts :: verify: test -d .".to_string(),
        format!("{story} :: verify: test -d ."),
        format!("{} :: verify: test -d .", &story[..590]),
        format!("The page at https://example.org/{} opens :: verify: test -d .", &key[..300]),
        format!("The key {key} is kept :: verify: test -d ."),
        "`src/maps.rs`, `src/cast.rs` and `src/fight.rs` build without a warning (**all** of them) :: verify: test -d .".into(),
        "釣り人は湖のどこへでも歩いて行けて、糸を投げ、当たりを待ち、魚を引き寄せることができる。それから別の岸へ移り、もう一度静かに待つ。夕方には家へ帰る。".into(),
        "Unit tests (maps, cast, bite, fight incl. drag regression) still pass :: verify: test -d .".into(),
        format!("The old saves open :: verify: python3 -c '{script}'"),
    ];
    format!("```criteria\n{}\n```", list.map(|g| format!("- {g}")).join("\n"))
}

/// Every label at the side that is taller than what is in it.
fn loose() -> Vec<String> {
    let Some((_, on)) = on_screen() else { return vec![] };
    on.iter().filter(|w| w.has_css_class("panel-row") && w.is_mapped()).flat_map(|row| {
        let mut in_it = Vec::new();
        hands::all(row, &mut in_it);
        in_it.into_iter().filter(|w| w.is_mapped() && w.height() > 0).filter_map(|w| w.downcast::<gtk::Label>().ok()).filter_map(|l| {
            let words = l.layout().pixel_size().1;
            let what: String = l.text().chars().take(40).collect();
            (l.height() - words > LOOSE).then(|| format!("«{what}» is {words} px of words in {} px, {} wide", l.height(), l.width()))
        }).collect::<Vec<_>>()
    }).collect()
}

fn heads() -> Vec<gtk::Button> {
    on_screen().map(|(_, on)| on.into_iter().filter(|w| w.has_css_class("unfold-head") && w.is_mapped() && w.parent().is_some_and(|p| p.has_css_class("panel-row") && p.widget_name().starts_with('c')))
        .filter_map(|w| w.downcast::<gtk::Button>().ok()).collect()).unwrap_or_default()
}

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-goals-{}", std::process::id()));
    let proj = home.join("code/lake");
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::create_dir_all(home.join(".config/chucknorris")).unwrap();
    std::fs::write(home.join(".config/chucknorris/settings.json"), r#"{"tts": false, "side_panel": true}"#).unwrap();
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    let now = Arc::new(Mutex::new("the start".to_string()));
    let wrong = complaints(&now);
    let model = Scripted::new().respond(move |r| match r.messages.iter().filter(|m| m["role"] == "assistant").count() {
        0 => format!("{}\n```write a.txt\n1\n```", goals()),
        n if n < 40 => format!("```test for c{}\ntest -d . && sleep 0.4 && echo {n}\n```\n```edit a.txt\n<<<<<<< SEARCH\n{n}\n=======\n{}\n>>>>>>> REPLACE\n```", n % 9 + 1, n + 1),
        _ => "It stops here.".into(),
    });
    let found = Rc::new(std::cell::RefCell::new(Vec::<String>::new()));
    let (done, looks) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(0)));
    let (mut step, mut tick, mut before) = (0, 0, Vec::<String>::new());
    let (d2, l2, f2, n2) = (done.clone(), looks.clone(), found.clone(), now.clone());
    let widths = [1280, 1100, 1700, 900, 1000, 1400, 1180];
    glib::timeout_add_local(Duration::from_millis(50), move || {
        let (Some(win), rows) = (root(), heads()) else { return glib::ControlFlow::Continue };
        if rows.len() < 9 && step == 0 {
            tick += 1;
            assert!(tick < 600, "the goals never came: {}", on_screen().map(|(w, _)| { let mut a = vec![]; hands::all(w.upcast_ref(), &mut a); a.iter().filter_map(|w| w.downcast_ref::<gtk::Label>()).map(|l| l.text().chars().take(60).collect::<String>()).collect::<Vec<_>>().join(" | ") }).unwrap_or_default());
            return glib::ControlFlow::Continue;
        }
        l2.set(l2.get() + 1);
        *n2.lock().unwrap() = format!("step {step}");
        // (one that is gone a moment later was between a change and its layout)
        let l = loose();
        for x in l.iter().filter(|x| before.contains(x)) {
            if !f2.borrow().contains(x) {
                f2.borrow_mut().push(x.clone());
            }
        }
        before = l;
        step += 1;
        if step % 12 == 0 {
            win.set_default_size(widths[step / 12 % widths.len()], 860);
        } else if step % 5 == 0 && !rows.is_empty() {
            rows[step / 5 % rows.len()].emit_clicked();
        }
        if step == 160 {
            if let Some(to) = std::env::var_os("CHUCK_GOALS_WAIT") {
                std::thread::sleep(Duration::from_secs(to.to_string_lossy().parse().unwrap_or(1)));
            }
            d2.set(true);
            hands::close(win.upcast_ref());
            return glib::ControlFlow::Break;
        }
        glib::ControlFlow::Continue
    });
    chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(model)), folder: Some(proj), send: Some("make the fishing game".into()), width: 1280, height: 860, ..Default::default() });
    let _ = std::fs::remove_dir_all(home);
    assert!(done.get() && looks.get() > 100, "looked {} times", looks.get());
    assert!(found.borrow().is_empty(), "{} loose rows:\n{}", found.borrow().len(), found.borrow().join("\n"));
    assert!(wrong.lock().unwrap().is_empty(), "{:?}", wrong.lock().unwrap());
    println!("every goal is as tall as its words, seen {} times: ok", looks.get());
}
