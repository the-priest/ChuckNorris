//! Code in a sentence, with every sign there is in it, and every how-to that is built in: all of it can be laid out, at any
//! width. (With `yes|no` in an answer Pango 1.52 ended the whole program: it was told that no line may end in there.) Needs a
//! display (`xvfb-run`).

use gtk::prelude::*;

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-codes-{}", std::process::id()));
    std::fs::create_dir_all(&home).unwrap();
    std::env::set_var("HOME", &home);
    adw::init().unwrap();
    // (what dies here takes the test with it: the last that was begun is said)
    let laid_out = |what: &str, text: &str, widths: &[i32]| {
        let w = chuck_ui::drawn(&[text]);
        let win = gtk::Window::builder().child(&w).build();
        eprintln!("{what}");
        for x in widths {
            assert!(w.measure(gtk::Orientation::Vertical, (*x).max(w.measure(gtk::Orientation::Horizontal, -1).0)).0 > 0, "{what} is nothing");
        }
        win.destroy();
    };
    let signs: Vec<char> = (33u8..127).map(char::from).filter(|c| *c != '`').chain("–—…→·×“”é中🎉\u{ad}\u{200b}\u{a0}\u{2028}".chars()).collect();
    for c in signs {
        // (between letters, more than once, at both ends, by itself; and what may stand behind it)
        let all: Vec<String> = [format!("a{c}b"), format!("yes{c}no{c}all"), format!("{c}x"), format!("x{c}"), format!("{c}{c}"), c.to_string()].iter()
            .flat_map(|t| [",", ".", ")", " and", "", ":"].map(|n| format!("Say `{t}`{n}"))).collect();
        laid_out(&format!("{c:?}"), &all.join("\n\n"), &[0, 90, 400]);
        // and in a list, a heading, a table and something bold
        laid_out(&format!("{c:?} elsewhere"), &format!("## The `a{c}b` way\n\n- **`a{c}b`**, or *`c{c}d`*.\n\n| What | How |\n|---|---|\n| one | `a{}b`, so |\n", if c == '|' { "\\|".to_string() } else { c.to_string() }), &[0, 300]);
    }
    let shelf = chuck_runtime::skills::Shelf::open(None);
    assert!(shelf.skills.len() > 200, "{}", shelf.skills.len());
    for k in &shelf.skills {
        laid_out(&k.name, &k.text().unwrap(), &[340, 760]);
    }
    let _ = std::fs::remove_dir_all(&home);
    println!("all of it can be looked at: ok");
}
