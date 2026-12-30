//! Code in a sentence, with every sign there is in it, and every how-to that is built in: all of it can be laid out, at any
//! width; and so can thousands of answers thrown together out of all there is, with nothing of them left out. (With `yes|no` in an answer Pango 1.52 ended the whole program: it was told that no line may end in there.) Needs a
//! display (`xvfb-run`).

use gtk::glib;
use gtk::prelude::*;
use std::sync::atomic::{AtomicUsize, Ordering};

/// What an answer can have in it.
const BITS: &[&str] = &["word", "yes|no", "`a|b`", "`x`", "**", "*", "_", "~~", "`", "```", "```python\n", "\n", "\n\n", " ", "  ", "\t", "# ", "## ", "- ", "1. ", "> ", "| a | b |\n|---|---|\n| 1 | 2 |\n", "|", "---\n",
 "$x^2$", "$$\\frac{a}{b}$$", "\\(\\sqrt{x}\\)", "\\[\\sum_{i=0}^n i\\]", "$\\begin{matrix}a&b\\\\c&d\\end{matrix}$", "[link](https://a.org/x?y=1&z=2)", "https://example.org/a_b_c/d?e=f#g", "![p](x.png)", "<b>", "</b>", "<br>", "&amp;", "&", "<", ">", "\"",
 "مرحبا بالعالم", "שלום", "日本語のテキスト", "ไทยภาษา", "हिन्दी", "👨‍👩‍👧‍👦", "🇭🇷", "e\u{301}\u{302}\u{303}", "\u{200d}", "\u{200b}", "\u{ad}", "\u{202e}", "\u{2066}", "\u{2028}", "\u{2029}", "\u{feff}", "\u{0}", "\u{1b}[31m", "\u{fffd}", "\u{e000}", "\u{e001}", "\r", "\r\n", "\u{b}", "\u{c}",
 "a-very-long-word-with-many-hyphens-in-it", "/usr/lib/x86_64-linux-gnu/libgtk-4.so.1", "`--flag=value|other`", "`/a/b|c d`", "`日本|語`", "`مر|حبا`", "**`a|b`**", "*`a`b*", "- [ ] todo\n", "- [x] done\n", "[^1]", "<details><summary>s</summary>t</details>", "```diff\n+a\n-b\n```\n", "```json\n{\"a\": [1, 2]}\n```\n", "1,234.56 €", "(a|b)", "x|", "|x", "…", "—", "\u{a0}", "`\u{a0}`", "``a`b``", "\\*", "\\`", "\\|", "    code\n", "Term\n: meaning\n", "@src/main.rs"];

/// How often GTK said that it can't read what a label was given: then none of it is seen.
static UNREAD: AtomicUsize = AtomicUsize::new(0);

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
    // (an address with `&` right behind it, half an emoji after a word in Arabic: nobody thinks of writing those down)
    glib::log_set_writer_func(|_, fields| {
        if fields.iter().any(|f| f.key() == "MESSAGE" && f.value_str().is_some_and(|t| t.contains("Failed to set text"))) { UNREAD.fetch_add(1, Ordering::Relaxed); }
        glib::LogWriterOutput::Handled
    });
    let every: Vec<i32> = (0..60).map(|i| i * 12).collect();
    for t in ["\u{5dd}\u{1f1ed}\u{1f1f7} \u{200d}\u{1f1ed}\u{1f1f7}", "\u{e32}\u{645} \u{200d}\u{1f466}", "p\u{627} \u{200d}\\(q", "`\u{645}`\u{e32} \u{200d}&amp;`\u{645}`"] {
        laid_out("half an emoji after Arabic", t, &every);
    }
    let number = |k: &str, or: u64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(or);
    let (many, from) = (number("CHUCK_CODES", 3000), number("CHUCK_CODES_FROM", 1));
    for seed in from..from + many {
        let mut d = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut roll = |n: usize| { d ^= d << 13; d ^= d >> 7; d ^= d << 17; (d % n as u64) as usize };
        let mut t = String::new();
        for _ in 0..1 + roll(26) {
            t.push_str(BITS[roll(BITS.len())]);
            if roll(3) == 0 { t.push(' ') }
        }
        let x = 340 + roll(700) as i32;
        let w = chuck_ui::drawn(&[&t]);
        let win = gtk::Window::builder().child(&w).build();
        // (`CHUCK_CODES=1 CHUCK_CODES_FROM=<seed>` is that one again)
        eprintln!("seed {seed}");
        assert!(w.measure(gtk::Orientation::Horizontal, -1).0 <= 340, "seed {seed} doesn't fit a narrow window: {t:?}");
        w.measure(gtk::Orientation::Vertical, x);
        assert_eq!(UNREAD.load(Ordering::Relaxed), 0, "seed {seed}: words that can't be seen: {t:?}");
        win.destroy();
    }
    let _ = std::fs::remove_dir_all(&home);
    println!("all of it can be looked at: ok");
}
