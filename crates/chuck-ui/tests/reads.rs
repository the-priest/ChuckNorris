//! The real window with replies read aloud, by a voice that writes down what it is given. While he works he is silent, whatever
//! he writes on the way. What is heard is what is meant for you: a question he waits with, and the answer, to its last word, with
//! a table and a letter in it. Needs a display (`xvfb-run`); without one it says so and passes.

use chuck_model::Scripted;
use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;

fn main() {
    if std::env::var_os("DISPLAY").is_none() && std::env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("skipped: no display (run it under xvfb-run)");
        return;
    }
    let home = std::env::temp_dir().join(format!("chuck-reads-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let (proj, bin) = (home.join("code/demo"), home.join("bin"));
    for d in [&proj, &bin, &home.join(".config/chucknorris")] {
        std::fs::create_dir_all(d).unwrap();
    }
    std::fs::write(home.join(".config/chucknorris/settings.json"), r#"{"tts": true, "voice_engine": "espeak"}"#).unwrap();
    let exe = |n: &str, body: &str| {
        std::fs::write(bin.join(n), body).unwrap();
        std::fs::set_permissions(bin.join(n), std::fs::Permissions::from_mode(0o755)).unwrap();
    };
    exe("espeak-ng", "#!/bin/sh\nwhile [ $# -gt 1 ]; do [ \"$1\" = -w ] && out=\"$2\"; shift; done\n\
        { cat; echo; } >> \"$HOME/heard.log\"; head -c 200 /dev/zero > \"$out\"\n");
    // (somebody takes a moment to say it: the work is quicker than that)
    exe("paplay", "#!/bin/sh\n[ \"$1\" = --raw ] && exec cat > /dev/null\nsleep 0.25\n");
    std::env::set_var("PATH", format!("{}:{}", bin.display(), std::env::var("PATH").unwrap_or_default()));
    for (k, v) in [("HOME", home.clone()), ("XDG_CONFIG_HOME", home.join(".config")), ("XDG_DATA_HOME", home.join(".local/share")),
                   ("XDG_CACHE_HOME", home.join(".cache")), ("XDG_RUNTIME_DIR", home.clone())] {
        std::env::set_var(k, v);
    }
    let model = Scripted::new().replies([
        "The lamp file comes first. It has two parts, and I begin with the shorter one.\n\nThen comes the longer one.\n```bash\necho lamp > lamp.txt\n```",
        "Now the shelf, which is quick.\n```bash\necho shelf > shelf.txt\n```",
        "```ask\nWhich colour shall the chair have?\n- red\n- blue\n```",
        "The chair is painted. Here is what there is now:\n\n| Thing | Colour | Price | Place | State | Weight |\n|---|---|---|---|---|---|\n| Lamp | white | 20 | hall | new | 1 |\n\
         | Shelf | brown | 30 | attic | old | 9 |\n| Chair | blue | 40 | garden | painted | 4 |\n\nAnd this is the note for Ana:\n\n```\nDear Ana,\nthe chair is ready. You can fetch it on Friday.\n```\n\n\
         1. Bring the van\n2. Mind the paint\n\nThat was the last of it.",
    ]);
    let then = [(1500, "till Which colour"), (1600, "say blue"), (2500, "idle"), (9000, "till last of it")].map(|(ms, s)| (ms, s.to_string())).to_vec();
    let code = chuck_ui::run(chuck_ui::Options { model: Some(Arc::new(model)), folder: Some(proj.clone()), send: Some("tidy up the shop files".into()),
                                                 shot: Some((home.join("end.png"), 24_000)), width: 1280, height: 860, then, ..Default::default() });
    let heard = std::fs::read_to_string(home.join("heard.log")).unwrap_or_default();
    let flat = heard.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut from = 0;
    for t in ["lamp file", "two parts", "the longer one", "Now the shelf"] {
        assert!(!flat.contains(t), "he talks at work: {t}\n{heard}");
    }
    for t in ["Which colour shall the chair have?",
              "The chair is painted.", "Lamp: colour, white; price 20; place, hall", "Shelf: colour, brown", "Chair: colour, blue; price 40; place, garden; state, painted", "Dear Ana,",
              "You can fetch it on Friday.", "Bring the van.", "Mind the paint.", "That was the last of it."] {
        let at = flat[from..].find(t).unwrap_or_else(|| panic!("not read, or not in its turn: {t:?}\n{heard}"));
        from += at + t.len();
        assert_eq!(flat.matches(t).count(), 1, "read once: {t}\n{heard}");
    }
    assert_eq!(code, 0);
    let _ = std::fs::remove_dir_all(home);
    println!("he is silent at work, and all of the answer is read: ok");
}
